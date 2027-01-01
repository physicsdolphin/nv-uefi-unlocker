//! Loader-side adapter for the standard TU116/TU117 (GTX 16 / CMP 30HX)
//! volatile fuse-shadow stage.
//!
//! The pure logic lives in `loader/src/tu11x_fuse_core.rs` (host-tested via
//! `sim/tests/tu11x_fuse.rs` with the `#[path]` include pattern); this module
//! only supplies the UEFI wiring: BAR0 MMIO through `TxGpu`, GPU/upstream-port
//! PCI config access through `PciIo`, `boot::stall` delays, readback logging
//! and the English runtime log lines. All four PLM gates are left OPEN
//! (keep-open shape; no gate-close writes). Compiled only in `--features tx`
//! builds.
#![allow(dead_code)]

use crate::tu11x_fuse_core as tf;
use core::time::Duration;
use log::info;
use uefi::boot::{
    self, OpenProtocolAttributes, OpenProtocolParams, ScopedProtocol, SearchType,
};
use uefi::Identify;

use crate::pci::PciIo;
use crate::tx::TxGpu;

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

fn cfg_word(pci: &PciIo, offset: u32) -> Option<u32> {
    match pci.config_try_read_u32(offset) {
        Some(v) if v != u32::MAX => Some(v),
        _ => None,
    }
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

/// Locate and open the GPU's immediate upstream PCI-to-PCI bridge. Failure is
/// non-fatal: the host phase simply skips the port-side LnkCtl2.TLS seed.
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
        "TU11X-GEN3: upstream port {:04x}:{:02x}:{:02x}.{} id={id:#010x} (parent bridge of GPU bus {gpu_bus:02x})",
        loc.0, loc.1, loc.2, loc.3
    );
    Ok((proto, loc))
}

struct PciBackend<'a, 'b> {
    gpu: &'a TxGpu<'b>,
    port: Option<ScopedProtocol<PciIo>>,
}

impl<'a, 'b> PciBackend<'a, 'b> {
    fn new(gpu: &'a TxGpu<'b>) -> Self {
        let port = match find_upstream_port(gpu.pci) {
            Ok((proto, _loc)) => Some(proto),
            Err(why) => {
                info!(
                    "TU11X-GEN3: upstream port unavailable ({why}) - port LnkCtl2.TLS seed skipped"
                );
                None
            }
        };
        Self { gpu, port }
    }

    fn pci_for(&self, target: tf::PciTarget) -> Option<&PciIo> {
        match target {
            tf::PciTarget::Gpu => Some(self.gpu.pci),
            tf::PciTarget::UpstreamPort => self.port.as_deref(),
        }
    }
}

impl tf::MmioIo for PciBackend<'_, '_> {
    fn read32(&mut self, offset: u32) -> u32 {
        self.gpu.read32_raw(offset)
    }

    fn write32(&mut self, offset: u32, value: u32) {
        self.gpu.write32(offset, value);
    }
}

impl tf::HostIo for PciBackend<'_, '_> {
    fn config_read(&mut self, target: tf::PciTarget, offset: u8) -> u32 {
        let Some(pci) = self.pci_for(target) else {
            return u32::MAX;
        };
        match pci.config_try_read_u32(u32::from(offset)) {
            Some(v) if v != u32::MAX => v,
            _ => u32::MAX,
        }
    }

    fn config_write16(&mut self, target: tf::PciTarget, offset: u8, value: u16) -> bool {
        let Some(pci) = self.pci_for(target) else {
            return false;
        };
        pci.cfg_write_u16_checked(u32::from(offset), value)
    }

    fn delay_us(&mut self, microseconds: u32) {
        boot::stall(Duration::from_micros(u64::from(microseconds)));
    }
}

fn log_report(report: &tf::Report) {
    info!(
        "TU11X-GEN3: SHADOWS restored={} failed={} changed={} en={:#x} g3={:#x} g23={:#x} bg3={:#x} sm_speed_or={:#x} priv_sec={:#x} gsp_dbg={:#x} scp_sec2={:#010x} scp_gsp={:#010x} wdata={:#x}",
        report.shadows_restored,
        report.shadow_restore_failed,
        report.changed_shadows,
        report.en_sw,
        report.disable_gen3,
        report.boot_gen23_dis,
        report.boot_gen3_dis,
        report.sm_speed_select_or,
        report.priv_sec_en,
        report.gsp_dbg_dis,
        report.sec2_scp,
        report.gsp_scp,
        report.wdata
    );
    info!(
        "TU11X-GEN3: RESULT {:?} LCAP={:#010x} LCAP2={:#010x} VSEC={:#010x} XP0={:#010x} gpu_tls={} port_tls={} en_sw_error_restore={:?}",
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
            "TU11X-GEN3: CHECK FAILED {} ({error:?})",
            error.checkpoint()
        );
    }
}

/// Run the standard TU11x fuse-shadow stage after the four-gate payload and
/// booter verification. All four PLM gates stay OPEN (no gate-close writes).
pub fn run(gpu: &TxGpu) -> Result<(), crate::tx::TxError> {
    info!(
        "TU11X-GEN3: BEGIN standard volatile fuse-shadow unlock (TU116/TU117); FUSE_WDATA=0; no OTP write; no TTU write; four PLM gates stay OPEN"
    );
    let mut backend = PciBackend::new(gpu);
    let mut shadows = [0u32; tf::FUSE_SHADOW_COUNT];
    let report = tf::run(&mut backend, &mut shadows);
    log_report(&report);
    for (index, gate) in tf::GATES.iter().enumerate() {
        info!(
            "TU11X-GEN3: gate {} addr={:#010x} value={:#010x} open={} (kept open; no gate-close write)",
            gate.name,
            gate.addr,
            report.gates[index],
            tf::gate_open(report.gates[index])
        );
    }
    match report.result {
        Ok(()) => {
            info!(
                "TU11X-GEN3: SUCCESS - volatile PCIe Gen3 x16 capability active, four PLM gates open (ready for clean FLR handoff)"
            );
            Ok(())
        }
        Err(_) => Err(crate::tx::TxError::ETu11xFuse),
    }
}

/// Read-only gate snapshot: true when all four TU11x PLM gates are open.
/// Used by the fail-closed rollback path to decide whether the post-FLR
/// four-gate payload must be re-ignited before shadow restore writes land.
pub fn four_gates_open(gpu: &TxGpu) -> bool {
    let mut gates = [0u32; tf::GATE_COUNT];
    for (index, gate) in tf::GATES.iter().enumerate() {
        gates[index] = gpu.read32_raw(gate.addr);
    }
    tf::all_gates_open(&gates)
}

/// Post-FLR verification: shadows/gates must survive the clean post-Gen3 FLR;
/// the XVE/XP policy + TLS are re-applied and the Gen3 capability is read
/// back. Read-back is the verdict; mismatch fails the transaction.
pub fn post_flr_verify(gpu: &TxGpu) -> Result<(), crate::tx::TxError> {
    let mut backend = PciBackend::new(gpu);
    let report = tf::post_flr_verify(&mut backend);
    info!(
        "POST-FLR: TU11X-GEN3 SHADOWS en={:#x} g23={:#x} bg3={:#x} sm_speed_or={:#x} priv_sec={:#x} gsp_dbg={:#x} scp_sec2={:#010x} scp_gsp={:#010x} wdata={:#x} gates=[{:#010x},{:#010x},{:#010x},{:#010x}] open={} (gate state informational; clean FLR + shadow/Gen3 readback is the verdict)",
        report.en_sw,
        report.boot_gen23_dis,
        report.boot_gen3_dis,
        report.sm_speed_select_or,
        report.priv_sec_en,
        report.gsp_dbg_dis,
        report.sec2_scp,
        report.gsp_scp,
        report.wdata,
        report.gates[0],
        report.gates[1],
        report.gates[2],
        report.gates[3],
        report.gates_open
    );
    info!(
        "POST-FLR: TU11X-GEN3 PCIE LCAP_BEFORE={:#010x} LCAP2_BEFORE={:#010x} LCAP={:#010x} LCAP2={:#010x} VSEC={:#010x} XP0={:#010x} gpu_tls={} port_tls={} result={:?}",
        report.lcap_before,
        report.lcap2_before,
        report.lcap_after,
        report.lcap2_after,
        report.vsec,
        report.xp0,
        report.gpu_tls_set,
        report.port_tls_set,
        report.result
    );
    if let Err(error) = report.result {
        info!(
            "POST-FLR: TU11X-GEN3 CHECK FAILED {} ({error:?})",
            error.checkpoint()
        );
        return Err(crate::tx::TxError::ETu11xPostFlr);
    }
    Ok(())
}
