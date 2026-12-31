//! Loader-side adapter for the opt-in volatile PCI Device ID swap.
//!
//! The pure logic lives in `loader/src/devid_core.rs` (host-tested via
//! `sim/tests/devid.rs` with the `#[path]` include pattern); this module
//! only supplies the UEFI wiring: BAR0 MMIO through `TxGpu`, GPU PCI config
//! reads through `PciIo`, `boot::stall` delays, readback logging and the
//! English runtime log lines. No PLM gate is closed/written, FUSE_WDATA is
//! never written, and CMD_WRITE is never issued. Compiled only in
//! `--features tx` builds.
#![allow(dead_code)]

use crate::devid_core as dc;
use crate::devid_core::Io as _;
use core::time::Duration;
use log::info;
use uefi::boot;

use crate::pci::PciIo;
use crate::tx::{TxError, TxGpu};

struct Backend<'a, 'b> {
    gpu: &'a TxGpu<'b>,
}

impl dc::Io for Backend<'_, '_> {
    fn read32(&mut self, offset: u32) -> u32 {
        self.gpu.read32_raw(offset)
    }

    fn write32(&mut self, offset: u32, value: u32) {
        self.gpu.write32(offset, value);
    }

    fn config_read(&mut self, offset: u8) -> u32 {
        config_word(self.gpu.pci, u32::from(offset))
    }

    fn delay_us(&mut self, microseconds: u32) {
        boot::stall(Duration::from_micros(u64::from(microseconds)));
    }
}

fn config_word(pci: &PciIo, offset: u32) -> u32 {
    match pci.config_try_read_u32(offset) {
        Some(v) if v != u32::MAX => v,
        _ => u32::MAX,
    }
}

fn log_config(config: dc::Config) {
    match config {
        dc::Config::Auto => info!(
            "DEVID: CONFIG auto (CMP 40HX 1f0b 8G: >=36 SM -> 1f07/1f47 else 1f06/1f46; CMP 30HX 2189 6G: 24 SM -> 2182/21c2, 22 SM -> 21c4/2204; CMP 50HX 1e09 10G: >=68 SM -> 1e07/1e47; 30HX/50HX mappings pending field validation)"
        ),
        dc::Config::Explicit { a, b } => info!(
            "DEVID: CONFIG explicit target={a:#06x}/{b:#06x} (research target; volatile fuse-shadow override)"
        ),
    }
}

fn log_report(report: &dc::Report) {
    info!(
        "DEVID: PRE die_id=0x{:03x} vendor={:#06x} orig_devid={:#06x} pre_shadows ovr_dis={:#010x} devid_a={:#010x} devid_b={:#010x} wdata={:#010x}",
        report.die_id,
        report.orig_vendor,
        report.orig_devid,
        report.pre_ovr_dis,
        report.pre_devid_a,
        report.pre_devid_b,
        report.wdata
    );
    info!(
        "DEVID: RESULT {:?} target={:#06x}/{:#06x} active_sms={} vram_mib={} restored={} restore_failed={} en_sw={:#x} post_shadows ovr_dis={:#010x} devid_a={:#010x} devid_b={:#010x} XVE_ID={:#010x} XVE_REV_ID={:#010x} cfg00={:#010x} rollback={:?} en_sw_error_restore={:?}",
        report.result,
        report.target_a,
        report.target_b,
        report.active_sms,
        report.vram_mib,
        report.shadows_restored,
        report.shadow_restore_failed,
        report.en_sw,
        report.ovr_dis_after,
        report.devid_a_after,
        report.devid_b_after,
        report.xve_id,
        report.xve_rev_id,
        report.cfg_id,
        report.rollback_ok,
        report.en_sw_error_restored
    );
    if let Err(error) = report.result {
        info!(
            "DEVID: CHECK FAILED {} ({error:?})",
            error.checkpoint()
        );
    }
}

/// Run the volatile DEVID-shadow stage. Returns the applied handle used for
/// post-FLR verification and rollback. On any error the core has already
/// attempted to restore the three DEVID shadows and the entry
/// `EN_SW_OVERRIDE` value.
pub fn run(gpu: &TxGpu, config: dc::Config) -> Result<dc::Applied, TxError> {
    info!(
        "DEVID: BEGIN volatile PCI Device ID shadow swap (Row-0/1 re-sense -> EN_SW_OVERRIDE=1 -> DEVIDA/B/OVR_DIS write -> NV_XVE_ID + config 0x00 readback; FUSE_WDATA=0, no CMD_WRITE, no OTP write, PLM gates untouched)"
    );
    log_config(config);
    let mut backend = Backend { gpu };
    let mut shadows = [0u32; dc::FUSE_SHADOW_COUNT];
    let report = dc::run(&mut backend, &mut shadows, config);
    log_report(&report);
    match report.applied() {
        Some(applied) => {
            info!(
                "DEVID: SUCCESS - card now reports 10de:{:04x} (B={:04x}) via volatile fuse-shadow override; EN_SW_OVERRIDE stays 1, PLM gates untouched, power loss restores the stock ID",
                applied.target.a, applied.target.b
            );
            Ok(applied)
        }
        None => Err(TxError::EDevid),
    }
}

/// Read-only post-FLR check: the DEVID shadow override must survive the
/// clean FLR and still match the target in the shadows, NV_XVE_ID and PCI
/// config 0x00.
pub fn post_flr_verify(gpu: &TxGpu, applied: &dc::Applied) -> Result<(), TxError> {
    let mut backend = Backend { gpu };
    let report = dc::post_flr_verify(&mut backend, applied.target);
    info!(
        "POST-FLR: DEVID target={:#06x}/{:#06x} en_sw={:#x} shadow ovr_dis={:#010x} devid_a={:#010x} devid_b={:#010x} XVE_ID={:#010x} XVE_REV_ID={:#010x} cfg00={:#010x} result={:?}",
        applied.target.a,
        applied.target.b,
        report.en_sw,
        report.ovr_dis,
        report.devid_a,
        report.devid_b,
        report.xve_id,
        report.xve_rev_id,
        report.cfg_id,
        report.result
    );
    match report.result {
        Ok(()) => Ok(()),
        Err(error) => {
            info!(
                "POST-FLR: DEVID CHECK FAILED {} ({error:?})",
                error.checkpoint()
            );
            Err(TxError::EDevidPostFlr)
        }
    }
}

/// Fail-closed rollback helper for a failed post-FLR check or whole-GPC
/// rollback: restore the three DEVID shadows captured before the stage and
/// verify the shadow readback (and hardware config mirror when readable).
pub fn restore_pre(gpu: &TxGpu, applied: &dc::Applied) -> bool {
    let mut backend = Backend { gpu };
    let ok = dc::restore_pre(
        &mut backend,
        applied.pre_ovr_dis,
        applied.pre_devid_a,
        applied.pre_devid_b,
    );
    let xve_id = backend.read32(dc::XVE_ID);
    let cfg00 = backend.config_read(0);
    info!(
        "DEVID: ROLLBACK restore pre_shadows ovr_dis={:#010x} devid_a={:#010x} devid_b={:#010x} ok={ok} post XVE_ID={xve_id:#010x} cfg00={cfg00:#010x}",
        applied.pre_ovr_dis, applied.pre_devid_a, applied.pre_devid_b
    );
    ok
}
