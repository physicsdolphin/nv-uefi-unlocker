//! Loader-side adapter for the Turing CMP 40HX volatile fuse-shadow stage.
//!
//! The pure logic lives in `loader/src/cmp_fuse_core.rs` (host-tested via
//! `sim/tests/cmp_fuse.rs` with the `#[path]` include pattern); this module
//! only supplies the UEFI wiring: BAR0 MMIO through `TxGpu`,
//! GPU/upstream-port PCI config access through `PciIo`, `boot::stall`
//! delays, readback logging and the English runtime log lines. No PLM gate
//! is closed (FEAT_PLM and the three Gen3 gates stay open at handoff).
//! Compiled only in `--features tx` builds.
#![allow(dead_code)]

use crate::cmp_fuse_core as cf;
use core::time::Duration;
use log::info;
use uefi::boot::{
    self, OpenProtocolAttributes, OpenProtocolParams, ScopedProtocol, SearchType,
};
use uefi::Identify;

use crate::pci::PciIo;
use crate::tx::TxGpu;

/// Raw BAR0 view (no PCI config, no logging of every read: the 960-shadow
/// scan stays quiet).
struct DirectMmio<'a, 'b>(&'a TxGpu<'b>);

impl cf::MmioIo for DirectMmio<'_, '_> {
    fn read32(&mut self, offset: u32) -> u32 {
        self.0.read32_raw(offset)
    }

    fn write32(&mut self, offset: u32, value: u32) {
        self.0.write32(offset, value);
    }
}

impl cf::CmpIo for DirectMmio<'_, '_> {
    fn config_read(&mut self, _target: cf::PciTarget, _offset: u8) -> u32 {
        u32::MAX
    }

    fn config_write16(&mut self, _target: cf::PciTarget, _offset: u8, _value: u16) -> bool {
        false
    }

    fn delay_us(&mut self, microseconds: u32) {
        boot::stall(Duration::from_micros(u64::from(microseconds)));
    }
}

fn open_proto(handle: uefi::Handle) -> Option<ScopedProtocol<PciIo>> {
    let proto = unsafe {
        boot::open_protocol::<PciIo>(
            OpenProtocolParams {
                handle,
                agent: boot::image_handle(),
                controller: None,
            },
            OpenProtocolAttributes::GetProtocol,
        )
    };
    proto.ok()
}

/// Read a DWORD config word, treating firmware failure or the all-ones
/// sentinel as unavailable (matches the pure module's `u32::MAX` contract).
fn cfg_word(pci: &PciIo, offset: u32) -> Option<u32> {
    pci.config_try_read_u32(offset).filter(|&v| v != u32::MAX)
}

/// Walk the legacy capability list and return `(offset, port_type)` for the
/// PCI Express capability (ID 0x10, version >= 2, offset <= 0xcc, cycle
/// guarded). Mirrors the pure module's walk; used only to validate that the
/// bridge is a root port (type 4) or root complex event collector (type 6).
fn pcie_cap_with_type(pci: &PciIo) -> Option<(u8, u8)> {
    crate::pci_cap_core::pcie_cap_v2_info_unchecked_status(|off| cfg_word(pci, u32::from(off)))
        .map(|info| (info.offset, info.port_type))
}

/// Upstream bridge discovery guard: only the target GPU and its own functions
/// may sit on the GPU's leaf bus (upstream `gen2::leaf_bus` semantics).
fn leaf_bus_ok(gpu_loc: (usize, usize, usize, usize)) -> Result<(), &'static str> {
    let (seg, bus, dev, fun) = gpu_loc;
    let handles = boot::locate_handle_buffer(SearchType::ByProtocol(&PciIo::GUID))
        .map_err(|_| "PciIo handle enumeration failed")?;
    for handle in handles.iter() {
        let Some(pci) = open_proto(*handle) else {
            continue;
        };
        let Some(loc) = pci.get_location() else {
            continue;
        };
        if loc.0 != seg || loc.1 != bus {
            continue;
        }
        let vendor = pci.config_read_u16(0);
        if vendor == 0xffff || vendor == 0x0000 {
            continue;
        }
        if vendor != 0x10de || loc.2 != dev {
            return Err("another device shares the GPU leaf bus");
        }
        let header = pci.config_read_u32(0x0c);
        if (header >> 16) & 0x7f != 0 {
            return Err("non-endpoint function on the GPU leaf bus");
        }
        let class = pci.config_read_u32(0x08) >> 24;
        if loc.3 != fun && (class == 1 || class == 6) {
            return Err("bridge/legacy function on the GPU leaf bus");
        }
    }
    Ok(())
}

/// Locate and open the GPU's immediate upstream PCI-to-PCI bridge. Returns the
/// opened PciIo and its location. Failure is non-fatal: the host phase simply
/// skips the port-side LnkCtl2.TLS seed (upstream semantics).
fn find_upstream_port(
    gpu: &PciIo,
) -> Result<(ScopedProtocol<PciIo>, (usize, usize, usize, usize)), &'static str> {
    let Some(gpu_loc) = gpu.get_location() else {
        return Err("GPU location unavailable");
    };
    let (seg, gpu_bus, _, _) = gpu_loc;
    if gpu_bus == 0 {
        return Err("GPU on bus 0 (no immediate upstream port)");
    }
    leaf_bus_ok(gpu_loc)?;
    let handles = boot::locate_handle_buffer(SearchType::ByProtocol(&PciIo::GUID))
        .map_err(|_| "PciIo handle enumeration failed")?;
    let mut chosen: Option<((usize, usize, usize, usize), uefi::Handle, u32)> = None;
    for handle in handles.iter() {
        let Some(pci) = open_proto(*handle) else {
            continue;
        };
        let Some(loc) = pci.get_location() else {
            continue;
        };
        if loc.0 != seg {
            continue;
        }
        let vendor = pci.config_read_u16(0);
        if vendor == 0xffff || vendor == 0x0000 {
            continue;
        }
        if pci.config_read_u8(0x0e) & 0x7f != 1 {
            continue;
        }
        let class = (pci.config_read_u32(0x08) >> 16) & 0xffff;
        if class != 0x0604 {
            continue;
        }
        let buses = pci.config_read_u32(0x18);
        let pri = buses & 0xff;
        let sec = (buses >> 8) & 0xff;
        let sub = (buses >> 16) & 0xff;
        if pri != loc.1 as u32 || sec != gpu_bus as u32 || sub != gpu_bus as u32 {
            continue;
        }
        // Root port / root complex event collector only (upstream gen2::discover).
        let Some((_cap, port_type)) = pcie_cap_with_type(&pci) else {
            continue;
        };
        if port_type != 4 && port_type != 6 {
            continue;
        }
        let id = pci.config_read_u32(0);
        match chosen {
            Some((old_loc, _, old_id)) => {
                if old_loc != loc || old_id != id {
                    return Err("multiple upstream bridge candidates");
                }
            }
            None => chosen = Some((loc, *handle, id)),
        }
    }
    let Some((loc, handle, id)) = chosen else {
        return Err("no upstream port found");
    };
    let proto = open_proto(handle).ok_or("upstream port reopen failed")?;
    info!(
        "CMP-FUSE: upstream port {:04x}:{:02x}:{:02x}.{} id={id:#010x} (parent bridge of GPU bus {gpu_bus:02x})",
        loc.0, loc.1, loc.2, loc.3
    );
    Ok((proto, loc))
}

struct PciCmpBackend<'a, 'b> {
    gpu: &'a TxGpu<'b>,
    port: Option<ScopedProtocol<PciIo>>,
}

impl<'a, 'b> PciCmpBackend<'a, 'b> {
    fn new(gpu: &'a TxGpu<'b>) -> Self {
        let port = match find_upstream_port(gpu.pci) {
            Ok((proto, _loc)) => Some(proto),
            Err(why) => {
                info!(
                    "CMP-FUSE: upstream port unavailable ({why}) - port LnkCtl2.TLS seed skipped"
                );
                None
            }
        };
        Self { gpu, port }
    }

    fn pci_for(&self, target: cf::PciTarget) -> Option<&PciIo> {
        match target {
            cf::PciTarget::Gpu => Some(self.gpu.pci),
            cf::PciTarget::UpstreamPort => self.port.as_deref(),
        }
    }
}

impl cf::MmioIo for PciCmpBackend<'_, '_> {
    fn read32(&mut self, offset: u32) -> u32 {
        self.gpu.read32_raw(offset)
    }

    fn write32(&mut self, offset: u32, value: u32) {
        self.gpu.write32(offset, value);
    }
}

impl cf::CmpIo for PciCmpBackend<'_, '_> {
    fn config_read(&mut self, target: cf::PciTarget, offset: u8) -> u32 {
        let Some(pci) = self.pci_for(target) else {
            return u32::MAX;
        };
        match pci.config_try_read_u32(u32::from(offset)) {
            Some(v) if v != u32::MAX => v,
            _ => u32::MAX,
        }
    }

    fn config_write16(&mut self, target: cf::PciTarget, offset: u8, value: u16) -> bool {
        let Some(pci) = self.pci_for(target) else {
            return false;
        };
        pci.cfg_write_u16_checked(u32::from(offset), value)
    }

    fn delay_us(&mut self, microseconds: u32) {
        boot::stall(Duration::from_micros(u64::from(microseconds)));
    }
}

fn log_gates_open(gpu: &TxGpu) {
    for gate in cf::GATES {
        let value = gpu.read32_raw(gate.addr);
        info!(
            "CMP-FUSE: GATE_KEEP_OPEN {} addr={:#010x} value={:#010x}",
            gate.name, gate.addr, value
        );
    }
}

fn log_report(report: &cf::Report) {
    info!(
        "CMP-FUSE: SHADOWS restored={} failed={} en={:#x} g3={:#x} g23={:#x} bg3={:#x} priv_sec={:#x} gsp_dbg={:#x} scp_sec2={:#010x} scp_gsp={:#010x} wdata={:#x}",
        report.shadows_restored,
        report.shadow_restore_failed,
        report.en_sw,
        report.disable_gen3,
        report.boot_gen23_dis,
        report.boot_gen3_dis,
        report.priv_sec_en,
        report.gsp_dbg_dis,
        report.sec2_scp,
        report.gsp_scp,
        report.wdata
    );
    info!(
        "CMP-FUSE: RESULT {:?} LCAP={:#010x} LCAP2={:#010x} VSEC={:#010x} XP0={:#010x} gpu_tls={} port_tls={} en_sw_error_restore={:?}",
        report.result,
        report.lcap,
        report.lcap2,
        report.vsec,
        report.xp0,
        report.gpu_tls_set,
        report.port_tls_set,
        report.en_sw_error_restored
    );
    if let Err(error) = report.result {
        info!(
            "CMP-FUSE: CHECK FAILED {} ({error:?})",
            error.checkpoint()
        );
    }
}

fn log_all_gates(gpu: &TxGpu, prefix: &str) {
    for gate in cf::ALL_GATES {
        let value = gpu.read32_raw(gate.addr);
        info!(
            "{prefix}: GATE_KEEP_OPEN {} addr={:#010x} value={:#010x} open_bit={}",
            gate.name,
            gate.addr,
            value,
            cf::gate_open(value)
        );
    }
}

fn log_ada_gates(gpu: &TxGpu, prefix: &str) {
    for gate in cf::ADA_OPTB_PLM_WORDS {
        let value = gpu.read32_raw(gate.addr);
        info!(
            "{prefix}: ADA_GATE {} addr={:#010x} value={:#010x} open_bit={}",
            gate.name,
            gate.addr,
            value,
            cf::gate_open(value)
        );
    }
    let feat = gpu.read32_raw(0x0082_3804);
    info!(
        "{prefix}: ADA_GATE FEAT_OVR_PLM addr=0x00823804 value={feat:#010x} open_bit={}",
        cf::gate_open(feat)
    );
}

/// Read-only PLM-candidate scan over the fuse-controller and resense/OPT_SECURE
/// windows (`0x820000..0x8200ff` and `0x821000..0x8210ff`). The 0x8210xx block
/// hosts SECURE_FUSE_RESENSE_DISABLE (0x821058) and XV2CLK_RETIME_DISABLE
/// (0x821064), which sit outside the 960-shadow window; a PLM-like word there
/// may be the still-unidentified gate rejecting writes to the resense latch.
/// Candidate hits and per-range read/badf counts are logged; nothing is written.
fn log_resense_plm_scan(gpu: &TxGpu, prefix: &str) {
    let ranges: [(&str, u32, usize); 2] = [
        ("FUSE", 0x0082_0000, 64),
        ("RESENSE", 0x0082_1000, 64),
    ];
    for (label, start, words) in ranges {
        let end = start + (words as u32) * 4;
        let mut hits = 0u32;
        let mut readable = 0u32;
        let mut priv_badf = 0u32;
        let mut undecoded = 0u32;
        let mut offset = start;
        while offset < end {
            let value = gpu.read32_raw(offset);
            if cf::poison(value) {
                if value == 0xbadf_5040 {
                    priv_badf += 1;
                } else if value == 0xbadf_1100 {
                    undecoded += 1;
                }
            } else {
                readable += 1;
                if cf::plm_candidate(value) {
                    hits += 1;
                    info!(
                        "{prefix}: PLMSCAN {label} off={:#010x} value={:#010x}",
                        offset, value
                    );
                }
            }
            offset += 4;
        }
        info!(
            "{prefix}: PLMSCAN {label} range={:#010x}..{:#010x} readable={} plm_candidates={} badf5040={} badf1100={} (read-only)",
            start, end - 4, readable, hits, priv_badf, undecoded
        );
    }
    info!(
        "{prefix}: RESENSE-REGS SECURE_FUSE_RESENSE_DISABLE(0x821058)={:#010x} XV2CLK_RETIME_DISABLE(0x821064)={:#010x}",
        gpu.read32_raw(0x0082_1058),
        gpu.read32_raw(0x0082_1064)
    );
}

fn log_tpc_report(report: &cf::TpcProbeReport) {
    info!(
        "TPC-PROBE: TARGET sms={} disabled_tpcs={} masks=[{:#x},{:#x},{:#x}]",
        report.target_sms,
        report.target_disabled_tpcs,
        report.target_masks[0],
        report.target_masks[1],
        report.target_masks[2]
    );
    info!(
        "TPC-PROBE: SHADOWS restored={} failed={} non_overridable_dropped={} non_overridable_after=[{:#x},{:#x}] EN_SW {:#x} -> {:#x} (forced={})",
        report.shadows_restored,
        report.shadow_restore_failed,
        report.non_overridable_dropped,
        report.non_overridable_after[0],
        report.non_overridable_after[1],
        report.en_sw_before,
        report.en_sw,
        report.en_sw_forced
    );
    info!(
        "TPC-PROBE: TARGET REGS OPT before=[{:#x},{:#x},{:#x}] after=[{:#x},{:#x},{:#x}] CTRL before=[{:#x},{:#x},{:#x}] after=[{:#x},{:#x},{:#x}]",
        report.opt_before[0],
        report.opt_before[1],
        report.opt_before[2],
        report.opt_after[0],
        report.opt_after[1],
        report.opt_after[2],
        report.ctrl_before[0],
        report.ctrl_before[1],
        report.ctrl_before[2],
        report.ctrl_after[0],
        report.ctrl_after[1],
        report.ctrl_after[2]
    );
    let logged = core::cmp::min(
        report.restore_failure_count,
        cf::TPC_MAX_LOGGED_RESTORE_FAILURES as u32,
    );
    for i in 0..logged {
        let failure = report.restore_failures[i as usize];
        info!(
            "TPC-PROBE: SHADOW-FAIL [{}] offset={:#010x} pre={:#010x} after={:#010x}",
            i, failure.offset, failure.pre, failure.after
        );
    }
    if report.restore_failure_count > logged {
        info!(
            "TPC-PROBE: SHADOW-FAIL ... +{} more",
            report.restore_failure_count - logged
        );
    }
    info!(
        "TPC-PROBE: TPC STATUS before GPC0={:#x} GPC1={:#x} GPC2={:#x} active_tpcs={} active_sms={} | after GPC0={:#x} GPC1={:#x} GPC2={:#x} active_tpcs={} active_sms={} (target {} SM)",
        report.status_before[0],
        report.status_before[1],
        report.status_before[2],
        report.active_tpcs_before,
        report.active_sms_before,
        report.status_after[0],
        report.status_after[1],
        report.status_after[2],
        report.active_tpcs_after,
        report.active_sms_after,
        report.target_sms
    );
    info!(
        "TPC-PROBE: SECURITY priv_sec={:#x} gsp_dbg={:#x} sec2_scp={:#010x} gsp_scp={:#010x} wdata={:#x} en_sw_error_safe={:?} target_error_restore={:?}",
        report.priv_sec_en,
        report.gsp_dbg_dis,
        report.sec2_scp,
        report.gsp_scp,
        report.wdata,
        report.en_sw_error_safe,
        report.target_error_restored
    );
    match report.result {
        Ok(()) => info!(
            "TPC-PROBE: RESULT OK - target {} SM ({} TPC disabled) in volatile fuse shadow: active TPC {} -> {}, SM {} -> {}; EN_SW_OVERRIDE=1 and all 8 PLM gates stay open for OS handoff",
            report.target_sms,
            report.target_disabled_tpcs,
            report.active_tpcs_before,
            report.active_tpcs_after,
            report.active_sms_before,
            report.active_sms_after
        ),
        Err(error) => info!(
            "TPC-PROBE: CHECK FAILED {} ({error:?})",
            error.checkpoint()
        ),
    }
}

/// Run the opt-in local RTX 2070 (10de:1f07) reverse TPC probe after the
/// payload/selector verification, before signature restore and handoff.
/// Success leaves the requested per-GPC masks in the volatile fuse shadow
/// with EN_SW_OVERRIDE=1 and all 8 PLM gates open; never writes FUSE_WDATA
/// and never issues CMD_WRITE. Failure restores the target OPT/CTRL shadows;
/// after the Row-0/1 sense it keeps EN_SW_OVERRIDE=1 so the restored security
/// shadows stay active, otherwise restores the entry value. Returns ETpcProbe
/// for the canonical failure unwind.
pub fn run_tpc_probe(
    gpu: &TxGpu,
    options: cf::TpcProbeOptions,
) -> Result<(), crate::tx::TxError> {
    let masks = options.masks;
    info!(
        "TPC-PROBE: BEGIN local TU106 10de:1f07 reverse TPC shadow test (target {} SM, masks=[{:#x},{:#x},{:#x}]; FUSE_WDATA=0, no OTP write; all 8 PLM gates stay open)",
        options.target_sms, masks[0], masks[1], masks[2]
    );
    let mut io = DirectMmio(gpu);
    let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
    let report = cf::run_tpc_probe(&mut io, &mut shadows, options);
    log_tpc_report(&report);
    log_all_gates(gpu, "TPC-PROBE");
    match report.result {
        Ok(()) => Ok(()),
        Err(_) => Err(crate::tx::TxError::ETpcProbe),
    }
}

fn log_wdata_probe_report(report: &cf::WdataProbeReport) {
    info!(
        "WDATA-PROBE: DIE id=0x{:03x} | PRE CTRL={:#010x} DEBUGCTRL={:#010x} EN_SW={:#010x} WDATA={:#010x}",
        report.die_id,
        report.fuse_ctrl_before,
        report.debugctrl_before,
        report.en_sw_before,
        report.wdata
    );
    info!(
        "WDATA-PROBE: TARGET 0x2148c before={:#010x} write0_rb={:#010x} (accepted={}) restored={:#010x} (restored_ok={})",
        report.wdata_wr_secure_before,
        report.wdata_wr_secure_write0_rb,
        report.write0_accepted,
        report.wdata_wr_secure_restored,
        report.restored
    );
    info!(
        "WDATA-PROBE: PLM FUSEWDATA_PLM(0x210f4) before={:#010x} after_write0={:#010x} after_restore={:#010x} | FUSECTRL_PLM={:#010x} FUSEOPT_PLM={:#010x}",
        report.wdata_plm_before,
        report.wdata_plm_after_write0,
        report.wdata_plm_after_restore,
        report.ctrl_plm,
        report.opt_plm
    );
    info!(
        "WDATA-PROBE: STATE CTRL_WR_SECURE={:#010x} CRC={:#010x} EFP={:#010x} DFP={:#010x} DSOV={:#010x} | CTRL after={:#010x} DEBUGCTRL after={:#010x} EN_SW after={:#010x} WDATA after={:#010x}",
        report.ctrl_wr_secure,
        report.crc_status,
        report.efp_status,
        report.dfp_status,
        report.dsov_status,
        report.fuse_ctrl_after,
        report.debugctrl_after,
        report.en_sw,
        report.wdata
    );
    // Read-only 0x210c0..0x210ff PLM-band scan, before and immediately after
    // the write0. Bit i of the masks maps to register 0x210c0 + 4*i.
    info!(
        "WDATA-PROBE: PLMSCAN before [0x210c0..0x210ff] = {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} | {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} {:#010x}",
        report.plm_band_before[0],
        report.plm_band_before[1],
        report.plm_band_before[2],
        report.plm_band_before[3],
        report.plm_band_before[4],
        report.plm_band_before[5],
        report.plm_band_before[6],
        report.plm_band_before[7],
        report.plm_band_before[8],
        report.plm_band_before[9],
        report.plm_band_before[10],
        report.plm_band_before[11],
        report.plm_band_before[12],
        report.plm_band_before[13],
        report.plm_band_before[14],
        report.plm_band_before[15]
    );
    info!(
        "WDATA-PROBE: PLMSCAN after_write0 = {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} | {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} {:#010x} {:#010x}",
        report.plm_band_after_write0[0],
        report.plm_band_after_write0[1],
        report.plm_band_after_write0[2],
        report.plm_band_after_write0[3],
        report.plm_band_after_write0[4],
        report.plm_band_after_write0[5],
        report.plm_band_after_write0[6],
        report.plm_band_after_write0[7],
        report.plm_band_after_write0[8],
        report.plm_band_after_write0[9],
        report.plm_band_after_write0[10],
        report.plm_band_after_write0[11],
        report.plm_band_after_write0[12],
        report.plm_band_after_write0[13],
        report.plm_band_after_write0[14],
        report.plm_band_after_write0[15]
    );
    let mut plm_like_mask = 0u16;
    let mut changed_mask = 0u16;
    for index in 0..cf::FUSE_PLM_BAND_WORDS {
        if cf::plm_like(report.plm_band_before[index]) {
            plm_like_mask |= 1 << index;
        }
        if report.plm_band_before[index] != report.plm_band_after_write0[index] {
            changed_mask |= 1 << index;
        }
    }
    info!(
        "WDATA-PROBE: PLMSCAN plm_like_mask={:#06x} changed_after_write0_mask={:#06x} (bit i = word 0x210c0+4*i, band never written)",
        plm_like_mask, changed_mask
    );
    info!(
        "WDATA-PROBE: SHADOWS restored={} failed={} first_failure=[off={:#010x} pre={:#010x} after={:#010x}] en_sw_error_safe={:?} target_error_restored={:?}",
        report.shadows_restored,
        report.shadow_restore_failed,
        report.restore_failure_offset,
        report.restore_failure_pre,
        report.restore_failure_after,
        report.en_sw_error_safe,
        report.target_error_restored
    );
    match report.result {
        Ok(()) => info!(
            "WDATA-PROBE: RESULT OK (write0_accepted={}) - FUSE_WDATA was never written, CMD_WRITE was never issued, 0x2148c restored to stock 1 and all targets are volatile shadow only",
            report.write0_accepted
        ),
        Err(error) => info!(
            "WDATA-PROBE: CHECK FAILED {} ({error:?})",
            error.checkpoint()
        ),
    }
}

/// Scan the fuse block's non-band halves for any further PLM template word:
/// low bank 0x21000..0x210bf and the 0x820xxx mirror 0x820000..0x8200ff.
/// No write is issued here.
fn log_plm_candidates(gpu: &TxGpu) {
    let ranges: [(&str, u32, u32); 2] = [
        ("LOW", 0x0002_1000, 0x0002_10c0),
        ("HIGH", 0x0082_0000, 0x0082_0100),
    ];
    for (label, start, end) in ranges {
        let mut hits = 0u32;
        let mut readable = 0u32;
        let mut priv_badf = 0u32;
        let mut undecoded = 0u32;
        let mut offset = start;
        while offset < end {
            let value = gpu.read32_raw(offset);
            if cf::poison(value) {
                if value == 0xbadf_5040 {
                    priv_badf += 1;
                } else if value == 0xbadf_1100 {
                    undecoded += 1;
                }
            } else {
                readable += 1;
                if cf::plm_candidate(value) {
                    hits += 1;
                    info!(
                        "WDATA-PROBE: PLMCAND {} off={:#010x} value={:#010x}",
                        label, offset, value
                    );
                }
            }
            offset += 4;
        }
        info!(
            "WDATA-PROBE: PLMCAND_SUMMARY {} range={:#010x}..{:#010x} readable={} plm_candidates={} badf5040={} badf1100={} (read-only)",
            label, start, end - 4, readable, hits, priv_badf, undecoded
        );
    }
    info!(
        "WDATA-PROBE: PLMCAND_TARGET 0x210d0_after_payload={:#010x}",
        gpu.read32_raw(0x0002_10d0)
    );
}

/// Run the opt-in Turing-only `OPT_SECURE_FUSE_WDATA_WR_SECURE` probe:
/// re-sense Row-0/1, write 0 to 0x2148c, read it back and observe
/// `FUSEWDATA_PLM`, then restore 0x2148c=1. Never writes `FUSE_WDATA` and
/// never issues `CMD_WRITE`; all changes are volatile shadows.
pub fn run_wdata_probe(gpu: &TxGpu) -> Result<(), crate::tx::TxError> {
    info!(
        "WDATA-PROBE: BEGIN Turing fuse-shadow preflight (Row-0/1 re-sense -> 0x2148c=0 readback -> restore 1; FUSE_WDATA=0, no CMD_WRITE, no OTP write, all PLM gates stay open)"
    );
    let mut io = DirectMmio(gpu);
    let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
    let report = cf::run_wdata_probe(&mut io, &mut shadows);
    log_wdata_probe_report(&report);
    log_plm_candidates(gpu);
    log_all_gates(gpu, "WDATA-PROBE");
    match report.result {
        Ok(()) => Ok(()),
        Err(_) => Err(crate::tx::TxError::EWdataProbe),
    }
}

fn log_ring_snapshot(prefix: &str, snap: &cf::RingSnapshot) {
    info!(
        "TPC-EDIT: {prefix} RING_COMMAND={:#x} CMD={:#x} BC_GRP={:#x} DATA={:#x} START={:#x} INTR0={:#x} INTR1={:#x} GCTL={:#x} DEBUG={:#x} rs_map_state={} rs_map_timeout={} rs_map_status={:#x} ENUM_GPC={:#x} ENUM_FBP={:#x} ENUM_LTC={:#x} ENUM_SYS={:#x} RING_PLM={:#x} RING_RESET_PLM={:#x} GR_TOPO={:#x}",
        snap.command,
        cf::ring_command_cmd(snap.command),
        cf::ring_command_group(snap.command),
        snap.command_data,
        snap.start_results,
        snap.interrupt_status0,
        snap.interrupt_status1,
        snap.global_ctl,
        snap.debug,
        (snap.debug >> 28) & 0x7,
        (snap.debug >> 24) & 0xf,
        snap.debug & 0xfff,
        snap.enum_gpc,
        snap.enum_fbp,
        snap.enum_ltc,
        snap.enum_sys,
        snap.priv_level_mask,
        snap.reset_priv_level_mask,
        snap.gr_topo
    );
    info!(
        "TPC-EDIT: {prefix} GPC_RS_MAP=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}]",
        snap.gpc_rs_map[0],
        snap.gpc_rs_map[1],
        snap.gpc_rs_map[2],
        snap.gpc_rs_map[3],
        snap.gpc_rs_map[4],
        snap.gpc_rs_map[5],
        snap.gpc_rs_map[6],
        snap.gpc_rs_map[7],
        snap.gpc_rs_map[8],
        snap.gpc_rs_map[9],
        snap.gpc_rs_map[10],
        snap.gpc_rs_map[11]
    );
}

fn log_tpc_edit_report(report: &cf::TpcEditReport) {
    let auto = report.auto_unlock.map(|a| a.label()).unwrap_or("none");
    if report.die_name == "unknown" {
        info!(
            "TPC-EDIT: DIE unknown (die_id=0x{:03x} PMC_BOOT_0={:#010x}) - unsupported/unknown die: PMC_BOOT_0 die_id has no registered TPC-EDIT layout (supported: TU102/TU104/TU106/TU116/TU117, AD107, GA102/GA103/GA104/GA106/GA107)",
            report.die_id, report.pmc_boot_0
        );
        if let Err(error) = report.result {
            info!(
                "TPC-EDIT: CHECK FAILED {} ({error:?})",
                error.checkpoint()
            );
        }
        return;
    }
    info!(
        "TPC-EDIT: DIE {} (die_id=0x{:03x} PMC_BOOT_0={:#010x}) {} GPC x {} TPC = {} TPC / {} SM full-die",
        report.die_name,
        report.die_id,
        report.pmc_boot_0,
        report.gpcs,
        report.width,
        report.gpcs as u32 * report.width,
        report.gpcs as u32 * report.width * 2
    );
    info!(
        "TPC-EDIT: PLAN auto={} requested_unlock=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] requested_lock=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] resolved_unlock=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] resolved_lock=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] changed={}",
        auto,
        report.requested_unlock[0],
        report.requested_unlock[1],
        report.requested_unlock[2],
        report.requested_unlock[3],
        report.requested_unlock[4],
        report.requested_unlock[5],
        report.requested_unlock[6],
        report.requested_lock[0],
        report.requested_lock[1],
        report.requested_lock[2],
        report.requested_lock[3],
        report.requested_lock[4],
        report.requested_lock[5],
        report.requested_lock[6],
        report.resolved_unlock[0],
        report.resolved_unlock[1],
        report.resolved_unlock[2],
        report.resolved_unlock[3],
        report.resolved_unlock[4],
        report.resolved_unlock[5],
        report.resolved_unlock[6],
        report.resolved_lock[0],
        report.resolved_lock[1],
        report.resolved_lock[2],
        report.resolved_lock[3],
        report.resolved_lock[4],
        report.resolved_lock[5],
        report.resolved_lock[6],
        report.changed
    );
    info!(
        "TPC-EDIT: GPC-UNLOCK requested=[{},{},{},{},{},{},{}] all_off={} resolved=[{},{},{},{},{},{},{}] (GPC layer: clear selected GPC-level + PES latches; TPC layer is orthogonal and resolved afterwards)",
        report.requested_gpc_unlock[0],
        report.requested_gpc_unlock[1],
        report.requested_gpc_unlock[2],
        report.requested_gpc_unlock[3],
        report.requested_gpc_unlock[4],
        report.requested_gpc_unlock[5],
        report.requested_gpc_unlock[6],
        report.gpc_unlock_all_off,
        report.resolved_gpc_unlock[0],
        report.resolved_gpc_unlock[1],
        report.resolved_gpc_unlock[2],
        report.resolved_gpc_unlock[3],
        report.resolved_gpc_unlock[4],
        report.resolved_gpc_unlock[5],
        report.resolved_gpc_unlock[6]
    );
    if report.lock_emptied_gpcs != 0 {
        info!(
            "TPC-EDIT: LOCK-EMPTY GPC mask={:#x} expected_active_gpcs={} refresh_pending={} (tpc_lock left whole live GPC(s) with zero live TPCs; Turing commits through two-pass FLR + post-FLR topology verification)",
            report.lock_emptied_gpcs,
            report.ring_expected_active_gpcs,
            report.topology_refresh_pending
        );
    }
    info!(
        "TPC-EDIT: GPC-LEVEL DISABLE before={:#x} after={:#x} CP before={:#x} after={:#x} DEF before={:#x} after={:#x} CTRL before={:#x} after={:#x} touched={}",
        report.gpc_disable_before,
        report.gpc_disable_after,
        report.gpc_disable_cp_before,
        report.gpc_disable_cp_after,
        report.gpc_defective_before,
        report.gpc_defective_after,
        report.gpc_ctrl_before,
        report.gpc_ctrl_after,
        report.gpc_level_touched
    );
    if report.resolved_gpc_unlock.iter().any(|&v| v) {
        info!(
            "TPC-EDIT: PES OPT before={:#x} after={:#x} CP before={:#x} after={:#x} CTRL0..6=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}]->[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] STATUS0..6=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}]->[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] touched={}",
            report.pes_opt_before,
            report.pes_opt_after,
            report.pes_opt_cp_before,
            report.pes_opt_cp_after,
            report.pes_ctrl_before[0],
            report.pes_ctrl_before[1],
            report.pes_ctrl_before[2],
            report.pes_ctrl_before[3],
            report.pes_ctrl_before[4],
            report.pes_ctrl_before[5],
            report.pes_ctrl_before[6],
            report.pes_ctrl_after[0],
            report.pes_ctrl_after[1],
            report.pes_ctrl_after[2],
            report.pes_ctrl_after[3],
            report.pes_ctrl_after[4],
            report.pes_ctrl_after[5],
            report.pes_ctrl_after[6],
            report.pes_status_before[0],
            report.pes_status_before[1],
            report.pes_status_before[2],
            report.pes_status_before[3],
            report.pes_status_before[4],
            report.pes_status_before[5],
            report.pes_status_before[6],
            report.pes_status_after[0],
            report.pes_status_after[1],
            report.pes_status_after[2],
            report.pes_status_after[3],
            report.pes_status_after[4],
            report.pes_status_after[5],
            report.pes_status_after[6],
            report.pes_touched
        );
    }
    if report.resolved_gpc_unlock.iter().any(|&v| v) || report.lock_emptied_gpcs != 0 {
        info!(
            "TPC-EDIT: TOPOLOGY expected_active_gpcs={} lock_emptied_gpcs={:#x} GR_TOPO={:#x} RING_ENUM_GPC={:#x} ring_ran={} refresh_pending={} (pending => loader must FLR, re-latch and verify; TU10x Pass 2 required, TU11x standard FLR suffices)",
            report.ring_expected_active_gpcs,
            report.lock_emptied_gpcs,
            report.readback_gr_topo,
            report.readback_ring_enum_gpc,
            report.ring_ran,
            report.topology_refresh_pending
        );
    }
    info!(
        "TPC-EDIT: STATUS before=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] after=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] active_tpcs={}->{} active_sms={}->{} STAT_GPC before={:#x} after={:#x} PTOP_FS before={:#x} after={:#x}",
        report.status_before[0],
        report.status_before[1],
        report.status_before[2],
        report.status_before[3],
        report.status_before[4],
        report.status_before[5],
        report.status_before[6],
        report.status_after[0],
        report.status_after[1],
        report.status_after[2],
        report.status_after[3],
        report.status_after[4],
        report.status_after[5],
        report.status_after[6],
        report.active_tpcs_before,
        report.active_tpcs_after,
        report.active_sms_before,
        report.active_sms_after,
        report.stat_gpc_before,
        report.stat_gpc_after,
        report.ptop_fs_before,
        report.ptop_fs_after
    );
    info!(
        "TPC-EDIT: GR-TOPO 0x409604 before={:#x} after={:#x} RING_ENUM_GPC before={:#x} after={:#x} GPC_UNIT_TPC before=[{},{},{},{},{},{},{}] after=[{},{},{},{},{},{},{}] readback_topo={:#x}",
        report.gr_topo_before,
        report.gr_topo_after,
        report.ring_enum_gpc_before,
        report.ring_enum_gpc_after,
        report.gr_tpc_before[0] & 0x1f,
        report.gr_tpc_before[1] & 0x1f,
        report.gr_tpc_before[2] & 0x1f,
        report.gr_tpc_before[3] & 0x1f,
        report.gr_tpc_before[4] & 0x1f,
        report.gr_tpc_before[5] & 0x1f,
        report.gr_tpc_before[6] & 0x1f,
        report.gr_tpc_after[0] & 0x1f,
        report.gr_tpc_after[1] & 0x1f,
        report.gr_tpc_after[2] & 0x1f,
        report.gr_tpc_after[3] & 0x1f,
        report.gr_tpc_after[4] & 0x1f,
        report.gr_tpc_after[5] & 0x1f,
        report.gr_tpc_after[6] & 0x1f,
        report.readback_gr_topo
    );
    if report.ring_before.command != 0
        || report.ring_before.gr_topo != 0
        || report.ring_requested.has_steps()
        || report.ring_ran
    {
        log_ring_snapshot("RING-BEFORE", &report.ring_before);
        if report.ring_ran || report.ring_skipped_already || report.ring_after_edit.gr_topo != 0 {
            log_ring_snapshot("RING-AFTER-EDIT", &report.ring_after_edit);
        }
        for step in 0..usize::from(report.ring_steps_run) {
            let s = &report.ring_steps[step];
            info!(
                "TPC-EDIT: RING-STEP {} cmd={:#x} write_rb={:#x} accepted={} polls={} timeout={} START={:#x} INTR0={:#x} INTR1={:#x} ENUM_GPC={:#x} ENUM_FBP={:#x} GR_TOPO={:#x} selector_rb={:#x} selector_ok={}",
                step + 1,
                s.cmd,
                s.write_readback,
                s.accepted,
                s.polls,
                s.timeout,
                s.start_results,
                s.interrupt_status0,
                s.interrupt_status1,
                s.enum_gpc,
                s.enum_fbp,
                s.gr_topo,
                s.selector_restore_rb,
                s.selector_restore_ok
            );
        }
        log_ring_snapshot("RING-FINAL", &report.ring_final);
        info!(
            "TPC-EDIT: RING-RESULT expected_active_gpcs={} requested_steps={} ran={} skipped_already={} steps_run={} selector_restored={} final_gr_topo={:#x} final_enum_gpc={:#x} final_gr_gpc_count={} final_enum_gpc_count={}",
            report.ring_expected_active_gpcs,
            report.ring_requested.count,
            report.ring_ran,
            report.ring_skipped_already,
            report.ring_steps_run,
            report.ring_selector_restored,
            report.readback_gr_topo,
            report.readback_ring_enum_gpc,
            cf::gr_topo_gpc_count(report.readback_gr_topo),
            cf::ring_enum_count(report.readback_ring_enum_gpc)
        );
    }
    if report.readback_valid {
        info!(
            "TPC-EDIT: READBACK pre-rollback status=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] STAT_GPC={:#x} PTOP_FS={:#x} GR_TOPO={:#x} RING_ENUM_GPC={:#x} GPC_DISABLE={:#x} GPC_CP={:#x} GPC_DEF={:#x} GPC_CTRL={:#x}",
            report.readback_status[0],
            report.readback_status[1],
            report.readback_status[2],
            report.readback_status[3],
            report.readback_status[4],
            report.readback_status[5],
            report.readback_status[6],
            report.readback_stat_gpc,
            report.readback_ptop_fs,
            report.readback_gr_topo,
            report.readback_ring_enum_gpc,
            report.readback_gpc_disable,
            report.readback_gpc_disable_cp,
            report.readback_gpc_defective,
            report.readback_gpc_ctrl
        );
    }
    info!(
        "TPC-EDIT: REGS OPT before=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] after=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] CTRL before=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] after=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}]",
        report.opt_before[0],
        report.opt_before[1],
        report.opt_before[2],
        report.opt_before[3],
        report.opt_before[4],
        report.opt_before[5],
        report.opt_before[6],
        report.opt_after[0],
        report.opt_after[1],
        report.opt_after[2],
        report.opt_after[3],
        report.opt_after[4],
        report.opt_after[5],
        report.opt_after[6],
        report.ctrl_before[0],
        report.ctrl_before[1],
        report.ctrl_before[2],
        report.ctrl_before[3],
        report.ctrl_before[4],
        report.ctrl_before[5],
        report.ctrl_before[6],
        report.ctrl_after[0],
        report.ctrl_after[1],
        report.ctrl_after[2],
        report.ctrl_after[3],
        report.ctrl_after[4],
        report.ctrl_after[5],
        report.ctrl_after[6]
    );
    info!(
        "TPC-EDIT: DEFECTIVE before=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] after=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] DISABLE_CP before=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] after=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}]",
        report.def_before[0],
        report.def_before[1],
        report.def_before[2],
        report.def_before[3],
        report.def_before[4],
        report.def_before[5],
        report.def_before[6],
        report.def_after[0],
        report.def_after[1],
        report.def_after[2],
        report.def_after[3],
        report.def_after[4],
        report.def_after[5],
        report.def_after[6],
        report.cp_before[0],
        report.cp_before[1],
        report.cp_before[2],
        report.cp_before[3],
        report.cp_before[4],
        report.cp_before[5],
        report.cp_before[6],
        report.cp_after[0],
        report.cp_after[1],
        report.cp_after[2],
        report.cp_after[3],
        report.cp_after[4],
        report.cp_after[5],
        report.cp_after[6]
    );
    if report.debugctrl_armed != 0
        || report.debugctrl_after != 0
        || report.fuse_ctrl_sense_polls != 0
    {
        info!(
            "TPC-EDIT: SENSE DEBUGCTRL before={:#010x} armed_rb={:#010x} used={:#010x} after_rb={:#010x} FUSE_CTRL after_cmd={:#010x} at_idle={:#010x} nonidle={} polls={} shadows_changed={} resense_cleared={} resense_restore_ok={:?}",
            report.debugctrl_before,
            report.debugctrl_armed,
            report.debugctrl_sense_used,
            report.debugctrl_after,
            report.fuse_ctrl_after_cmd,
            report.fuse_ctrl_at_idle,
            report.fuse_ctrl_sense_saw_nonidle,
            report.fuse_ctrl_sense_polls,
            report.shadows_changed_by_sense,
            report.resense_cleared_for_sense,
            report.resense_restore_ok
        );
    }
    if report.ada_probe.ran {
        let p = &report.ada_probe;
        info!(
            "TPC-EDIT: ADA-PROBE CTRL={:#010x} ADDR saved={:#010x} wr_rb={:#010x} row0_rb={:#010x} restored={:#010x} DATA before={:#010x} read0={:#010x} zero0={:#010x} zero_min0={:#010x} zero_rb={:#010x} bit22_rb={:#010x} debugctrl_restored={:#010x} resense0_read0={:#010x} resense0_probed={}",
            p.fuse_ctrl_before,
            p.fuse_addr_before,
            p.fuse_addr_write_rb,
            p.fuse_addr_row0_rb,
            p.fuse_addr_restored,
            p.fuse_data_before,
            p.read_data,
            p.zero_read_data,
            p.zero_min_read_data,
            p.zero_debugctrl_rb,
            p.bit22_clear_rb,
            p.debugctrl_restored,
            p.resense0_zero_read_data,
            p.resense0_probed
        );
        info!(
            "TPC-EDIT: ADA-PROBE REGS rd1={:#010x} rd2={:#010x} priv2intfc={:#010x} iff={:#010x} crc={:#010x} efp={:#010x} dsov={:#010x} feat_ovr_dis={:#010x} wsec_wdata={:#010x} wsec_ctrl={:#010x} wsec_dbg={:#010x} resense={:#010x} resense_wr0_rb={:#010x} resense_restored={:#010x} dbg_feat_ovr={:#010x} dbg_ovr={:#010x}",
            p.fuse_time_rd1,
            p.fuse_time_rd2,
            p.priv2intfc,
            p.iff_record,
            p.crc_status,
            p.enable_fuse_prog,
            p.disable_sw_override,
            p.feature_ovr_dis,
            p.wdata_wr_secure,
            p.ctrl_wr_secure,
            p.debugctrl_wr_secure,
            p.resense_disable,
            p.resense_write0_rb,
            p.resense_restored,
            p.debug_feat_sw_ovr_en,
            p.debug_sw_ovr_en
        );
        info!(
            "TPC-EDIT: ADA-PROBE CMD read_after={:#010x} read_idle={:#010x} read_nonidle={} read_polls={}",
            p.read_ctrl_after_cmd,
            p.read_ctrl_at_idle,
            p.read_saw_nonidle,
            p.read_polls
        );
    }
    if report.ada_payload_lock {
        info!(
            "TPC-EDIT: ADA-PAYLOAD verify-only lock pre-applied by the six-write SEC2 payload (no host Row-0 sense and no host target writes); STATUS=[{:#x},{:#x},{:#x}] OPT=[{:#x},{:#x},{:#x}] CTRL=[{:#x},{:#x},{:#x}]",
            report.status_before[0],
            report.status_before[1],
            report.status_before[2],
            report.opt_before[0],
            report.opt_before[1],
            report.opt_before[2],
            report.ctrl_before[0],
            report.ctrl_before[1],
            report.ctrl_before[2]
        );
        info!(
            "TPC-EDIT: ADA-RESENSE SECURE_FUSE_RESENSE_DISABLE(0x821058)={:#010x} (payload heavy-secure clear probe: 0=gate cleared, 1=still locked) FUSE_CTRL={:#010x} DEBUGCTRL={:#010x}",
            report.ada_resense_disable, report.ada_fuse_ctrl, report.ada_debugctrl
        );
    }
    if matches!(cf::tpc_die_layout(report.pmc_boot_0).map(|l| l.bank), Some(cf::TpcBankKind::Ga10x)) {
        info!(
            "TPC-EDIT: GA10X-RESENSE SECURE_FUSE_RESENSE_DISABLE(0x821058)={:#010x} (payload heavy-secure clear probe: 0=gate cleared, 1=still locked) FUSE_CTRL={:#010x} DEBUGCTRL={:#010x} DSOV={:#010x} (host Row-0/1 sense runs only when the gate reads 0 and a target shadow change is requested)",
            report.ada_resense_disable,
            report.ada_fuse_ctrl,
            report.ada_debugctrl,
            report.dis_sw_override
        );
    }
    info!(
        "TPC-EDIT: SHADOWS restored={} failed={} non_overridable_dropped={} non_overridable_after=[{:#x},{:#x}] EN_SW {:#x} -> {:#x} DSOV={:#x} (forced={}) SECURITY priv_sec={:#x} gsp_dbg={:#x} sec2_scp={:#010x} gsp_scp={:#010x} wdata={:#x} en_sw_error_safe={:?} target_error_restore={:?}",
        report.shadows_restored,
        report.shadow_restore_failed,
        report.non_overridable_dropped,
        report.non_overridable_after[0],
        report.non_overridable_after[1],
        report.en_sw_before,
        report.en_sw,
        report.dis_sw_override,
        report.en_sw_forced,
        report.priv_sec_en,
        report.gsp_dbg_dis,
        report.sec2_scp,
        report.gsp_scp,
        report.wdata,
        report.en_sw_error_safe,
        report.target_error_restored
    );
    let logged = core::cmp::min(
        report.restore_failure_count,
        cf::TPC_MAX_LOGGED_RESTORE_FAILURES as u32,
    );
    for i in 0..logged {
        let failure = report.restore_failures[i as usize];
        info!(
            "TPC-EDIT: SHADOW-FAIL [{}] offset={:#010x} pre={:#010x} after={:#010x}",
            i, failure.offset, failure.pre, failure.after
        );
    }
    if report.restore_failure_count > logged {
        info!(
            "TPC-EDIT: SHADOW-FAIL ... +{} more",
            report.restore_failure_count - logged
        );
    }
    match report.result {
        Ok(()) => info!(
            "TPC-EDIT: RESULT OK - active TPC {} -> {}, SM {} -> {}, expected_active_gpcs={} lock_emptied_gpcs={:#x} refresh_pending={}; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff",
            report.active_tpcs_before,
            report.active_tpcs_after,
            report.active_sms_before,
            report.active_sms_after,
            report.ring_expected_active_gpcs,
            report.lock_emptied_gpcs,
            report.topology_refresh_pending
        ),
        Err(error) => info!(
            "TPC-EDIT: CHECK FAILED {} ({error:?})",
            error.checkpoint()
        ),
    }
}

/// Run the opt-in TPC unlock / lock-back host stage after the
/// payload/selector verification, before signature restore and handoff.
/// No PCI ID gate: the pure logic selects the die layout from PMC_BOOT_0
/// and reads every GPC register up to that die's physical width. Turing
/// uses the 0x0002_xxxx fuse bank (unlock and lock-back, 8 gates); Ada
/// AD107 uses the 0x0082_xxxx bank (explicit lock-back only). Round 4
/// proved Ada host L0 writes are dropped under DSOV=1 and `CMD_SENSE_CTRL`
/// is a no-op with `SECURE_FUSE_RESENSE_DISABLE=1`; round 5 proved the
/// six-write SEC2 payload can write `CTRL_OPT_TPC_GPC0/1` at heavy-secure
/// privilege while the OPT plane write was dropped. Round 6 keeps the lock
/// writes and swaps the inert OPT write for a heavy-secure
/// `SECURE_FUSE_RESENSE_DISABLE` (0x821058) clear probe; this host stage
/// verifies the readback only (no sense, no target writes on Ada) and logs
/// the probe value. It still requires FEAT_OVR_PLM open, EN_SW_OVERRIDE=1
/// and FUSE_WDATA=0.
/// Success leaves the requested state in the volatile fuse shadow with
/// EN_SW_OVERRIDE=1 and the required PLM gates open; never writes
/// FUSE_WDATA and never issues CMD_WRITE. Failure restores the target
/// OPT/CTRL/DEFECTIVE/DISABLE_CP shadows; after Row-0/1 sense it keeps
/// EN_SW_OVERRIDE=1. The transaction layer inspects `report.result` and
/// `tpc_edit_failure_is_isolated`: an isolated failure skips the optional
/// TPC stage so the base SS/Quadro unlock continues, while an unverified
/// rollback stays fatal.
pub fn run_tpc_edit(gpu: &TxGpu, options: cf::TpcEditOptions) -> cf::TpcEditReport {
    info!(
        "TPC-EDIT: BEGIN TPC unlock/lock-back (no PCI ID gate; die from PMC_BOOT_0; FUSE_WDATA=0, no OTP write; required PLM gates stay open; GPC and TPC layers are orthogonal: gpc_unlock targets GPCx or all-off (all STATUS_OPT_GPC-disabled rows with at least one healthy non-DEF TPC), clears only GPC-level + PES latches, and the TPC layer afterwards resolves tpc_unlock/tpc_lock across active plus resolved GPC targets; requires STATUS_OPT_GPC to clear; every Turing whole-GPC edit commits through the loader's two-pass FLR + post-FLR topology verification (TU10x re-ignites FWSEC/Booter); ring_enum is a bounded opt-in PRI RING_COMMAND probe)"
    );
    let mut io = DirectMmio(gpu);
    let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
    let report = cf::run_tpc_edit(&mut io, &mut shadows, options);
    log_tpc_edit_report(&report);
    match cf::tpc_die_layout(report.pmc_boot_0) {
        Some(layout) => match layout.bank {
            cf::TpcBankKind::Turing => log_all_gates(gpu, "TPC-EDIT"),
            cf::TpcBankKind::Ada | cf::TpcBankKind::Ga10x => {
                log_ada_gates(gpu, "TPC-EDIT");
                log_resense_plm_scan(gpu, "TPC-EDIT");
            }
        },
        None => {
            info!(
                "TPC-EDIT: unknown/unsupported die: no gate table read (PMC_BOOT_0={:#010x} die_id=0x{:03x})",
                report.pmc_boot_0, report.die_id
            );
        }
    }
    report
}

/// Run the host fuse-shadow phase after Booter/selector verification. The
/// pure `cmp_fuse_core::run` leaves FEAT_PLM and the three Gen3 gates open
/// at handoff (no gate-close writes on success or error paths); the falcgen
/// `--gate cmp40hx` (aliases `40hx`/`cmp-gen3`) payload opened them.
pub fn run(gpu: &TxGpu, options: cf::RunOptions) -> Result<(), crate::tx::TxError> {
    info!(
        "CMP-FUSE: BEGIN minimal volatile Gen3 fuse-shadow stage (six-write full-unlock payload; FUSE_WDATA=0, no OTP write; all PLM gates stay open)"
    );
    let mut backend = PciCmpBackend::new(gpu);
    let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
    let report = cf::run(&mut backend, &mut shadows, options);
    log_report(&report);
    log_gates_open(gpu);
    match report.result {
        Ok(()) => Ok(()),
        Err(_) => Err(crate::tx::TxError::ECmpFuse),
    }
}
