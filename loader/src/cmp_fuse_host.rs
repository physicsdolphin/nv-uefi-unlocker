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
    let cap_ptr = cfg_word(pci, 0x34)?;
    let mut offset = (cap_ptr & 0xff) as u8;
    let mut seen = 0u64;
    for _ in 0..48 {
        if offset == 0 {
            break;
        }
        if !(0x40..=0xfc).contains(&offset) || offset & 3 != 0 {
            return None;
        }
        let bit = 1u64 << (offset / 4);
        if seen & bit != 0 {
            return None;
        }
        seen |= bit;
        let header = cfg_word(pci, u32::from(offset))?;
        if header & 0xff == 0x10 {
            if offset > 0xcc || ((header >> 16) & 0xf) < 2 {
                return None;
            }
            return Some((offset, ((header >> 20) & 0xf) as u8));
        }
        offset = ((header >> 8) & 0xff) as u8;
    }
    None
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

fn log_tpc_edit_report(report: &cf::TpcEditReport) {
    let auto = report.auto_unlock.map(|a| a.label()).unwrap_or("none");
    info!(
        "TPC-EDIT: DIE {} (die_id=0x{:03x}) {} GPC x {} TPC = {} TPC / {} SM full-die",
        report.die_name,
        report.die_id,
        report.gpcs,
        report.width,
        report.gpcs as u32 * report.width,
        report.gpcs as u32 * report.width * 2
    );
    info!(
        "TPC-EDIT: PLAN auto={} requested_unlock=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] requested_lock=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] resolved_unlock=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] resolved_lock=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] changed={}",
        auto,
        report.requested_unlock[0],
        report.requested_unlock[1],
        report.requested_unlock[2],
        report.requested_unlock[3],
        report.requested_unlock[4],
        report.requested_unlock[5],
        report.requested_lock[0],
        report.requested_lock[1],
        report.requested_lock[2],
        report.requested_lock[3],
        report.requested_lock[4],
        report.requested_lock[5],
        report.resolved_unlock[0],
        report.resolved_unlock[1],
        report.resolved_unlock[2],
        report.resolved_unlock[3],
        report.resolved_unlock[4],
        report.resolved_unlock[5],
        report.resolved_lock[0],
        report.resolved_lock[1],
        report.resolved_lock[2],
        report.resolved_lock[3],
        report.resolved_lock[4],
        report.resolved_lock[5],
        report.changed
    );
    info!(
        "TPC-EDIT: STATUS before=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] after=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] active_tpcs={}->{} active_sms={}->{}",
        report.status_before[0],
        report.status_before[1],
        report.status_before[2],
        report.status_before[3],
        report.status_before[4],
        report.status_before[5],
        report.status_after[0],
        report.status_after[1],
        report.status_after[2],
        report.status_after[3],
        report.status_after[4],
        report.status_after[5],
        report.active_tpcs_before,
        report.active_tpcs_after,
        report.active_sms_before,
        report.active_sms_after
    );
    info!(
        "TPC-EDIT: REGS OPT before=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] after=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] CTRL before=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] after=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}]",
        report.opt_before[0],
        report.opt_before[1],
        report.opt_before[2],
        report.opt_before[3],
        report.opt_before[4],
        report.opt_before[5],
        report.opt_after[0],
        report.opt_after[1],
        report.opt_after[2],
        report.opt_after[3],
        report.opt_after[4],
        report.opt_after[5],
        report.ctrl_before[0],
        report.ctrl_before[1],
        report.ctrl_before[2],
        report.ctrl_before[3],
        report.ctrl_before[4],
        report.ctrl_before[5],
        report.ctrl_after[0],
        report.ctrl_after[1],
        report.ctrl_after[2],
        report.ctrl_after[3],
        report.ctrl_after[4],
        report.ctrl_after[5]
    );
    info!(
        "TPC-EDIT: DEFECTIVE before=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] after=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] DISABLE_CP before=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] after=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}]",
        report.def_before[0],
        report.def_before[1],
        report.def_before[2],
        report.def_before[3],
        report.def_before[4],
        report.def_before[5],
        report.def_after[0],
        report.def_after[1],
        report.def_after[2],
        report.def_after[3],
        report.def_after[4],
        report.def_after[5],
        report.cp_before[0],
        report.cp_before[1],
        report.cp_before[2],
        report.cp_before[3],
        report.cp_before[4],
        report.cp_before[5],
        report.cp_after[0],
        report.cp_after[1],
        report.cp_after[2],
        report.cp_after[3],
        report.cp_after[4],
        report.cp_after[5]
    );
    info!(
        "TPC-EDIT: SHADOWS restored={} failed={} non_overridable_dropped={} non_overridable_after=[{:#x},{:#x}] EN_SW {:#x} -> {:#x} (forced={}) SECURITY priv_sec={:#x} gsp_dbg={:#x} sec2_scp={:#010x} gsp_scp={:#010x} wdata={:#x} en_sw_error_safe={:?} target_error_restore={:?}",
        report.shadows_restored,
        report.shadow_restore_failed,
        report.non_overridable_dropped,
        report.non_overridable_after[0],
        report.non_overridable_after[1],
        report.en_sw_before,
        report.en_sw,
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
            "TPC-EDIT: RESULT OK - active TPC {} -> {}, SM {} -> {}; EN_SW_OVERRIDE=1 and all 8 PLM gates stay open for OS handoff",
            report.active_tpcs_before,
            report.active_tpcs_after,
            report.active_sms_before,
            report.active_sms_after
        ),
        Err(error) => info!(
            "TPC-EDIT: CHECK FAILED {} ({error:?})",
            error.checkpoint()
        ),
    }
}

/// Run the opt-in Turing TPC unlock / lock-back host stage after the
/// payload/selector verification, before signature restore and handoff.
/// No PCI ID gate: the pure logic selects the die layout from PMC_BOOT_0
/// and reads every GPC register up to that die's physical width. Success
/// leaves the requested state in the volatile fuse shadow with
/// EN_SW_OVERRIDE=1 and all 8 PLM gates open; never writes FUSE_WDATA and
/// never issues CMD_WRITE. Failure restores the target OPT/CTRL/DEFECTIVE/
/// DISABLE_CP shadows; after Row-0/1 sense it keeps EN_SW_OVERRIDE=1.
pub fn run_tpc_edit(
    gpu: &TxGpu,
    options: cf::TpcEditOptions,
) -> Result<(), crate::tx::TxError> {
    info!(
        "TPC-EDIT: BEGIN Turing TPC unlock/lock-back (no PCI ID gate; die from PMC_BOOT_0; FUSE_WDATA=0, no OTP write; all 8 PLM gates stay open)"
    );
    let mut io = DirectMmio(gpu);
    let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
    let report = cf::run_tpc_edit(&mut io, &mut shadows, options);
    log_tpc_edit_report(&report);
    log_all_gates(gpu, "TPC-EDIT");
    match report.result {
        Ok(()) => Ok(()),
        Err(_) => Err(crate::tx::TxError::ETpcEdit),
    }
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
