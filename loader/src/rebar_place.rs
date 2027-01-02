//! Stage B reallocation executor (`rebar_realloc = shift-only|best-effort|best-effort-with-reclaim|auto`
//! / `rebar_place_at`, docs/platform-window-preflight.md §8).
//!
//! Issue #335 established the containment rule: when the hardware floors
//! the BAR1 decode below the parent bridge's prefetchable window start,
//! the CHAIN reconnect / early-Windows handoff hard-hangs (Caps Lock
//! dead) - and the only floor-free target (select 8) is the GSP-RM
//! tamper shape (Code 43). The fix is to PLACE the aperture before the
//! XVE pair ever changes the size:
//!
//! 1. keep the base when it already hosts the aperture (InPlace);
//! 2. else move BAR1 to a size-aligned hole INSIDE the current parent
//!    window (zero bridge writes - the #335 board's 2 GiB tail hole);
//! 3. else (expand tier) grow the parent window within a validated
//!    host-decode ceiling, RELOCATING every prefetchable BAR the old
//!    window served (the two bench field rounds: BAR3 on fn0 and the
//!    USB fn's 64K pair behind the same root port - the host decodes
//!    below-4G and above-4G as disjoint regions, so "keep them where
//!    they are" is never an option when the aperture moves up).
//!
//! The dance runs INSIDE the claim+SBR window, AFTER the SBR restore and
//! BEFORE the XVE pair: the pair then reads the already-aligned base and
//! the size-select write never creates an out-of-window decode, not even
//! transiently. Order template GpuMMIOFix/barfix (Linux
//! `pci_bridge_write_mmio_pref` disables the window by clearing the
//! limit-upper dword first; endpoint BAR moves run with the function's
//! MEM decode off). Every write is logged with its pre-value and read
//! back (constitution #1); any failure rolls every register back and
//! verifies the rollback; a rollback that cannot be verified halts the
//! machine before Windows (power off; never retry in the same session).
//!
//! Multi-level chains (PCIe switch hierarchies): the chain is ordered
//! innermost parent first (DSP -> USP -> ... -> root port). Move works
//! against the intersection of all live chain windows (zero bridge
//! writes). Expand grows only the levels that do not already contain
//! the new child window, preserving peer bridge windows/occupants at
//! every level and never exceeding the validated ceiling. All modified
//! bridge windows are saved/disabled/written/read back/restored as one
//! transaction and rollback restores every level.

use alloc::vec::Vec;
use core::mem;
use log::info;
use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams};
use uefi::table::cfg::ConfigTableEntry;
use uefi::{system, Status};
use uefi_raw::table::Header;

use crate::pci::{FoundGpu, PciIo};
use reswin::bridge::{encode_prefetch_window, prefetch_window};
use reswin::gcd::GcdDescriptor;

/// Per-step dance detail (saved state, every write/readback, rollback
/// internals) is file-only in the normal profile and skipped entirely in
/// ultrafast; verdict/refusal/rollback-verified/placed lines stay always.
macro_rules! detail_log {
    ($($arg:tt)*) => {
        if !crate::ultrafast() {
            info!($($arg)*);
        }
    };
}
use reswin::map::Window;
use reswin::plan::{bar_base_fits_width, plan_placement_chain, ChainPlacement};
use reswin::{aperture_from_idx, top_idx_from_adv};

/// Outcome of the placement arm; the caller decides what flows on.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Outcome {
    /// The current base already hosts the demand: nothing was written,
    /// the plain pair is safe.
    InPlace,
    /// BAR1 was moved to `base`; `expanded` = at least one bridge
    /// prefetchable window was reprogrammed around it (siblings
    /// relocated). All readbacks verified.
    Placed { base: u64, expanded: bool },
    /// Refused before any write; the reason is in the log. Zero config
    /// registers touched and the pair callback was not invoked.
    Refused,
    /// Stage B committed register writes, then the witness or the pair
    /// callback failed; the same saved transaction was rolled back and
    /// every register readback-verified. The pre-dance config state is
    /// restored (the pair error, when it was the trigger, is returned in
    /// `ArmResult::pair`).
    RolledBack,
}

/// Result of the whole Stage B arm, including the pair callback result
/// when that callback ran inside the saved transaction scope.
pub(crate) struct ArmResult {
    pub(crate) outcome: Outcome,
    /// `Some(result)` when the pair callback was invoked; `None` when the
    /// arm refused before the pair or the witness failed first.
    pub(crate) pair: Option<Result<(), crate::tx::TxError>>,
}

/// One bridge chain level in the transaction.
#[derive(Clone, Copy)]
struct BridgeSpec {
    /// Index into the shared protocol table (bridge protocols come first
    /// in chain order, sibling endpoint functions after them).
    proto_idx: usize,
    loc: (usize, usize, usize, usize),
    /// Live PF window expected from the planning snapshot (None when the
    /// snapshot could not decode/enable one).
    old: Option<Window>,
    /// Planned final PF window; None for non-expansion moves.
    new: Option<Window>,
    /// This level's PF window register image must be rewritten.
    changed: bool,
}

/// One sibling BAR the expansion relocates. `owns_cmd` marks the first
/// spec of each NON-target function: that function's command register
/// gets its own save/clear-MEM/restore in the dance (the target
/// function's register is handled once as the GPU command).
#[derive(Clone, Copy)]
struct SibSpec {
    proto_idx: usize,
    off_lo: u32,
    g64: bool,
    new_base: u64,
    old: Window,
    owns_cmd: bool,
}

/// Saved bridge state for one chain level.
struct SavedBridge {
    proto_idx: usize,
    loc: (usize, usize, usize, usize),
    changed: bool,
    cmd: u16,
    /// dword @0x24: prefetchable base[15:0] | limit[15:0].
    pf_lo: u32,
    pf_base_hi: u32,
    pf_limit_hi: u32,
    live: Option<Window>,
}

/// One non-chain sibling root-port window rewrite (opt-in
/// `rebar_realloc = best-effort-with-reclaim`). `old` must still be live
/// before the dance; `new = None` disables the prefetchable window.
#[derive(Clone, Copy)]
struct ReclaimSpec {
    proto_idx: usize,
    loc: (usize, usize, usize, usize),
    old: Window,
    new: Option<Window>,
}

/// Saved state of one reclaim bridge (restored by the same rollback that
/// restores the target chain, BAR1 and sibling BARs).
struct SavedReclaim {
    proto_idx: usize,
    loc: (usize, usize, usize, usize),
    cmd: u16,
    pf_lo: u32,
    pf_base_hi: u32,
    pf_limit_hi: u32,
    live: Option<Window>,
}

/// Everything the dance must be able to put back, in save order.
struct Saved {
    gpu_cmd: u16,
    bar1_lo: u32,
    bar1_hi: u32,
    bridges: Vec<SavedBridge>,
    /// (spec, saved BAR low dword, saved BAR high dword, saved command
    /// when `owns_cmd`).
    sib: Vec<(SibSpec, u32, u32, Option<u16>)>,
    reclaim: Vec<SavedReclaim>,
}

fn pci_at<'a>(protos: &'a [uefi::boot::ScopedProtocol<PciIo>], idx: usize) -> &'a PciIo {
    &protos[idx]
}

fn decoded_prefetch(pf_lo: u32, pf_base_hi: u32, pf_limit_hi: u32) -> Option<Window> {
    prefetch_window(
        (pf_lo & 0xffff) as u16,
        (pf_lo >> 16) as u16,
        pf_base_hi,
        pf_limit_hi,
    )
}

fn read_saved(
    gpu_pci: &PciIo,
    protos: &[uefi::boot::ScopedProtocol<PciIo>],
    levels: &[BridgeSpec],
    sibs: &[SibSpec],
    reclaim: &[ReclaimSpec],
) -> Option<Saved> {
    let gpu_cmd = gpu_pci.config_read_u16(0x04);
    let bar1_lo = gpu_pci.config_read_u32(0x14);
    let bar1_hi = gpu_pci.config_read_u32(0x18);

    let mut bridges = Vec::with_capacity(levels.len());
    for lvl in levels {
        let p = pci_at(protos, lvl.proto_idx);
        let cmd = p.config_read_u16(0x04);
        let pf_lo = p.config_read_u32(0x24);
        let pf_base_hi = p.config_read_u32(0x28);
        let pf_limit_hi = p.config_read_u32(0x2c);
        bridges.push(SavedBridge {
            proto_idx: lvl.proto_idx,
            loc: lvl.loc,
            changed: lvl.changed,
            cmd,
            pf_lo,
            pf_base_hi,
            pf_limit_hi,
            live: decoded_prefetch(pf_lo, pf_base_hi, pf_limit_hi),
        });
    }

    let mut sib = Vec::new();
    for s in sibs {
        let p = pci_at(protos, s.proto_idx);
        let lo = p.config_read_u32(s.off_lo);
        let hi = if s.g64 {
            p.config_read_u32(s.off_lo + 4)
        } else {
            0
        };
        let cmd = s.owns_cmd.then(|| p.config_read_u16(0x04));
        sib.push((*s, lo, hi, cmd));
    }

    let mut saved_reclaim = Vec::with_capacity(reclaim.len());
    for r in reclaim {
        let p = pci_at(protos, r.proto_idx);
        let cmd = p.config_read_u16(0x04);
        let pf_lo = p.config_read_u32(0x24);
        let pf_base_hi = p.config_read_u32(0x28);
        let pf_limit_hi = p.config_read_u32(0x2c);
        saved_reclaim.push(SavedReclaim {
            proto_idx: r.proto_idx,
            loc: r.loc,
            cmd,
            pf_lo,
            pf_base_hi,
            pf_limit_hi,
            live: decoded_prefetch(pf_lo, pf_base_hi, pf_limit_hi),
        });
    }

    // Save stability cross-read: the same value twice means the register
    // is not moving under us (a post-SBR settling artifact would fail
    // here, before anything is written).
    let stable = gpu_cmd == gpu_pci.config_read_u16(0x04)
        && bar1_lo == gpu_pci.config_read_u32(0x14)
        && bar1_hi == gpu_pci.config_read_u32(0x18)
        && bridges.iter().all(|sb| {
            let p = pci_at(protos, sb.proto_idx);
            sb.cmd == p.config_read_u16(0x04)
                && sb.pf_lo == p.config_read_u32(0x24)
                && sb.pf_base_hi == p.config_read_u32(0x28)
                && sb.pf_limit_hi == p.config_read_u32(0x2c)
        })
        && sib.iter().all(|(sp, lo, hi, cmd)| {
            let p = pci_at(protos, sp.proto_idx);
            p.config_read_u32(sp.off_lo) == *lo
                && (!sp.g64 || p.config_read_u32(sp.off_lo + 4) == *hi)
                && cmd.is_none_or(|c| p.config_read_u16(0x04) == c)
        })
        && saved_reclaim.iter().all(|sr| {
            let p = pci_at(protos, sr.proto_idx);
            sr.cmd == p.config_read_u16(0x04)
                && sr.pf_lo == p.config_read_u32(0x24)
                && sr.pf_base_hi == p.config_read_u32(0x28)
                && sr.pf_limit_hi == p.config_read_u32(0x2c)
        });
    if !stable {
        return None;
    }
    Some(Saved {
        gpu_cmd,
        bar1_lo,
        bar1_hi,
        bridges,
        sib,
        reclaim: saved_reclaim,
    })
}

/// Roll back to `saved`; every restore readback-verified. Returns false
/// when the rollback itself could not be verified (the caller halts).
fn rollback(
    gpu_pci: &PciIo,
    protos: &[uefi::boot::ScopedProtocol<PciIo>],
    saved: &Saved,
    bridges_touched: bool,
) -> bool {
    if saved.bridges.len() == 1 {
        let sb = &saved.bridges[0];
        detail_log!(
            "REBAR-PLACE: rolling back (restore gpu cmd {:#06x}, BAR1 {:#010x}/{:#010x}, {} sibling(s), bridge cmd {:#06x}, pf {:#010x} hi {:#010x}/{:#010x})",
            saved.gpu_cmd,
            saved.bar1_lo,
            saved.bar1_hi,
            saved.sib.len(),
            sb.cmd,
            sb.pf_lo,
            sb.pf_base_hi,
            sb.pf_limit_hi
        );
    } else {
        detail_log!(
            "REBAR-PLACE: rolling back (restore gpu cmd {:#06x}, BAR1 {:#010x}/{:#010x}, {} sibling(s), {} bridge level(s), touched={})",
            saved.gpu_cmd,
            saved.bar1_lo,
            saved.bar1_hi,
            saved.sib.len(),
            saved.bridges.len(),
            bridges_touched
        );
    }
    let mut ok = true;

    // Reverse order of the dance: bridge MSE off (nothing behind
    // forwards), windows back, sibling BARs back, BAR1 back, commands
    // back (command-last on setup = command-LAST on undo, after the
    // address space is whole again - the NvStrapsReBar template).
    if bridges_touched {
        // Quiesce every modified bridge before restoring any window.
        for sb in saved.bridges.iter().filter(|b| b.changed) {
            let p = pci_at(protos, sb.proto_idx);
            p.cfg_write_u16(0x04, sb.cmd & !0x0002);
        }
        // Restore windows inner -> outer (reverse of the outer -> inner
        // write order).
        for sb in saved.bridges.iter().filter(|b| b.changed) {
            let p = pci_at(protos, sb.proto_idx);
            p.cfg_write_u32(0x2c, 0);
            p.cfg_write_u32(0x24, sb.pf_lo);
            p.cfg_write_u32(0x28, sb.pf_base_hi);
            p.cfg_write_u32(0x2c, sb.pf_limit_hi);
            let rb = prefetch_window(
                p.config_read_u16(0x24),
                p.config_read_u16(0x26),
                p.config_read_u32(0x28),
                p.config_read_u32(0x2c),
            );
            let want = decoded_prefetch(sb.pf_lo, sb.pf_base_hi, sb.pf_limit_hi);
            let win_ok = rb == want;
            if saved.bridges.len() == 1 {
                detail_log!(
                    "REBAR-PLACE: rollback window readback {:?} (want {:?}) {}",
                    rb,
                    want,
                    if win_ok { "OK" } else { "MISMATCH" }
                );
            } else {
                detail_log!(
                    "REBAR-PLACE: rollback chain {:04x}:{:02x}:{:02x}.{} window readback {:?} (want {:?}) {}",
                    sb.loc.0,
                    sb.loc.1,
                    sb.loc.2,
                    sb.loc.3,
                    rb,
                    want,
                    if win_ok { "OK" } else { "MISMATCH" }
                );
            }
            ok &= win_ok;
        }
    }
    if !saved.reclaim.is_empty() {
        // Quiesce every reclaimed sibling port, restore its original PF
        // window (disable-first decode order), verify the decode, then
        // restore its command bits. The target chain is already restored
        // above, so the original sibling window cannot overlap it.
        for sb in &saved.reclaim {
            let p = pci_at(protos, sb.proto_idx);
            p.cfg_write_u16(0x04, sb.cmd & !0x0002);
        }
        for sb in &saved.reclaim {
            let p = pci_at(protos, sb.proto_idx);
            p.cfg_write_u32(0x2c, 0);
            p.cfg_write_u32(0x24, sb.pf_lo);
            p.cfg_write_u32(0x28, sb.pf_base_hi);
            p.cfg_write_u32(0x2c, sb.pf_limit_hi);
            let rb = prefetch_window(
                p.config_read_u16(0x24),
                p.config_read_u16(0x26),
                p.config_read_u32(0x28),
                p.config_read_u32(0x2c),
            );
            let want = decoded_prefetch(sb.pf_lo, sb.pf_base_hi, sb.pf_limit_hi);
            let win_ok = rb == want;
            detail_log!(
                "REBAR-PLACE: rollback reclaim {:04x}:{:02x}:{:02x}.{} window readback {:?} (want {:?}) {}",
                sb.loc.0,
                sb.loc.1,
                sb.loc.2,
                sb.loc.3,
                rb,
                want,
                if win_ok { "OK" } else { "MISMATCH" }
            );
            ok &= win_ok;
        }
        for sb in saved.reclaim.iter().rev() {
            let p = pci_at(protos, sb.proto_idx);
            p.cfg_write_u16(0x04, sb.cmd);
            let rb = p.config_read_u16(0x04);
            let mse_ok = rb & 0x0002 == sb.cmd & 0x0002;
            let full_ok = rb & 0x0007 == sb.cmd & 0x0007;
            detail_log!(
                "REBAR-PLACE: rollback reclaim {:04x}:{:02x}:{:02x}.{} cmd readback {rb:#06x} mse={} full(0x7)={}",
                sb.loc.0,
                sb.loc.1,
                sb.loc.2,
                sb.loc.3,
                if mse_ok { "OK" } else { "MISMATCH" },
                if full_ok { "OK" } else { "MISMATCH" }
            );
            if !full_ok {
                info!(
                    "REBAR-PLACE: WARNING: rollback reclaim {:04x}:{:02x}:{:02x}.{} cmd readback {rb:#06x} differs from saved {:#06x} in IO/MEM/BME bits (mask 0x7) - continuing without halt",
                    sb.loc.0, sb.loc.1, sb.loc.2, sb.loc.3, sb.cmd
                );
            }
            ok &= mse_ok;
        }
    }
    for (sp, lo, hi, _) in saved.sib.iter().rev() {
        let p = pci_at(protos, sp.proto_idx);
        if sp.g64 {
            p.cfg_write_u32(sp.off_lo + 4, *hi);
        }
        p.cfg_write_u32(sp.off_lo, *lo);
        let rb_lo = p.config_read_u32(sp.off_lo);
        // 64-bit BAR: compare the high dword. 32-bit BAR: no high dword
        // exists (the next register belongs to the neighbor BAR); the
        // saved full-width low dword is the complete compare.
        let rb_hi_ok = if sp.g64 {
            p.config_read_u32(sp.off_lo + 4) == *hi
        } else {
            *hi == 0
        };
        let sib_ok = rb_lo == *lo && rb_hi_ok;
        detail_log!(
            "REBAR-PLACE: rollback sibling {:#x} readback {rb_lo:#010x} {}",
            sp.off_lo,
            if sib_ok { "OK" } else { "MISMATCH" }
        );
        ok &= sib_ok;
    }
    gpu_pci.cfg_write_u32(0x18, saved.bar1_hi);
    gpu_pci.cfg_write_u32(0x14, saved.bar1_lo);
    let rb_lo = gpu_pci.config_read_u32(0x14);
    let rb_hi = gpu_pci.config_read_u32(0x18);
    let bar_ok = rb_lo == saved.bar1_lo && rb_hi == saved.bar1_hi;
    detail_log!(
        "REBAR-PLACE: rollback BAR1 readback {rb_lo:#010x}/{rb_hi:#010x} {}",
        if bar_ok { "OK" } else { "MISMATCH" }
    );
    ok &= bar_ok;
    for (sp, _, _, cmd) in saved.sib.iter().rev() {
        if let Some(c) = cmd {
            let p = pci_at(protos, sp.proto_idx);
            p.cfg_write_u16(0x04, *c);
            let rb = p.config_read_u16(0x04);
            // Sibling functions are quiesced with MEM|BME cleared; verify
            // both bits are restored (not just MSE).
            let cmd_ok = rb & 0x0006 == c & 0x0006;
            detail_log!(
                "REBAR-PLACE: rollback sibling-fn cmd at {:#x} readback {rb:#06x} {}",
                sp.off_lo,
                if cmd_ok { "OK" } else { "MISMATCH" }
            );
            ok &= cmd_ok;
        }
    }
    if bridges_touched {
        for sb in saved.bridges.iter().rev().filter(|b| b.changed) {
            let p = pci_at(protos, sb.proto_idx);
            p.cfg_write_u16(0x04, sb.cmd);
            let rb = p.config_read_u16(0x04);
            let mse_ok = rb & 0x0002 == sb.cmd & 0x0002;
            // Q58: also compare the full writable IO/MEM/BME command bits
            // for visibility, but keep the historical MSE gate for halt
            // decisions (mismatch is logged, not fatal).
            let full_ok = rb & 0x0007 == sb.cmd & 0x0007;
            if saved.bridges.len() == 1 {
                detail_log!(
                    "REBAR-PLACE: rollback bridge cmd readback {rb:#06x} mse={} full(0x7)={}",
                    if mse_ok { "OK" } else { "MISMATCH" },
                    if full_ok { "OK" } else { "MISMATCH" }
                );
            } else {
                detail_log!(
                    "REBAR-PLACE: rollback chain {:04x}:{:02x}:{:02x}.{} cmd readback {rb:#06x} mse={} full(0x7)={}",
                    sb.loc.0,
                    sb.loc.1,
                    sb.loc.2,
                    sb.loc.3,
                    if mse_ok { "OK" } else { "MISMATCH" },
                    if full_ok { "OK" } else { "MISMATCH" }
                );
            }
            if !full_ok {
                info!(
                    "REBAR-PLACE: WARNING: rollback bridge cmd readback {rb:#06x} differs from saved {:#06x} in IO/MEM/BME bits (mask 0x7) - continuing without halt",
                    sb.cmd
                );
            }
            ok &= mse_ok;
        }
    }
    gpu_pci.cfg_write_u16(0x04, saved.gpu_cmd);
    let rb = gpu_pci.config_read_u16(0x04);
    let cmd_ok = rb & 0x0007 == saved.gpu_cmd & 0x0007;
    detail_log!(
        "REBAR-PLACE: rollback gpu cmd readback {rb:#06x} {}",
        if cmd_ok { "OK" } else { "MISMATCH" }
    );
    ok &= cmd_ok;
    ok
}

/// Unrecoverable: a write landed and the rollback cannot be verified.
/// Halting beats handing Windows a half-programmed PCI tree (§8: 停机
/// 不进 Windows). Power off to recover.
pub(crate) fn halt_unrecoverable() -> ! {
    info!(
        "REBAR-PLACE: CRITICAL - rollback verification failed; halting without chain-load \
         (power off completely, boot normally without the stick; do NOT retry this session)"
    );
    crate::logging::finish();
    loop {
        boot::stall(core::time::Duration::from_millis(500));
    }
}

/// The dance: save -> decode off (GPU + each sibling function + changed
/// bridge levels) -> window rewrite (disable-first, outer -> inner) ->
/// bridge decode restore -> sibling BARs -> BAR1 -> readbacks -> decode
/// back. Returns the saved transaction state on success (so the caller
/// can still roll it back after a post-dance witness/pair failure).
enum DanceFail {
    /// Refused before the first config write; zero registers touched.
    ZeroWrite,
    /// Writes landed and every register was rolled back with verified
    /// readback (the pre-dance config state is restored).
    RolledBack,
}

fn begin_dance(
    gpu_pci: &PciIo,
    protos: &[uefi::boot::ScopedProtocol<PciIo>],
    levels: &[BridgeSpec],
    base: u64,
    sibs: &[SibSpec],
    reclaim: &[ReclaimSpec],
) -> Result<Saved, DanceFail> {
    // Width guard must fail before any config write: a 32-bit sibling BAR
    // cannot carry an above-4G base (the high dword does not exist; the
    // low-dword masked readback would hide the truncation).
    for s in sibs {
        if !bar_base_fits_width(s.g64, s.new_base) {
            info!(
                "REBAR-PLACE: REFUSED - 32-bit sibling BAR at cfg {:#x} cannot hold relocation \
                 base {:#x} (above 32-bit); zero writes",
                s.off_lo, s.new_base
            );
            return Err(DanceFail::ZeroWrite);
        }
    }
    let Some(saved) = read_saved(gpu_pci, protos, levels, sibs, reclaim) else {
        info!("REBAR-PLACE: REFUSED - config registers not stable on double read (post-SBR settling?); zero writes");
        return Err(DanceFail::ZeroWrite);
    };

    // Live geometry check before any write: the planning snapshot was
    // taken inside the claim window, but the bridges must still show the
    // exact windows the planner assumed (especially for multi-level
    // chains).
    for (lvl, sb) in levels.iter().zip(saved.bridges.iter()) {
        if sb.live != lvl.old {
            info!(
                "REBAR-PLACE: REFUSED - live bridge window {:?} at {:04x}:{:02x}:{:02x}.{} \
                 does not match the planning snapshot {:?}; zero writes",
                sb.live, lvl.loc.0, lvl.loc.1, lvl.loc.2, lvl.loc.3, lvl.old
            );
            return Err(DanceFail::ZeroWrite);
        }
    }

    if saved.bridges.len() == 1 {
        let sb = &saved.bridges[0];
        detail_log!(
            "REBAR-PLACE: saved gpu cmd {:#06x} BAR1 {:#010x}/{:#010x} {} sibling(s) bridge cmd {:#06x} pf {:#010x} hi {:#010x}/{:#010x}",
            saved.gpu_cmd,
            saved.bar1_lo,
            saved.bar1_hi,
            saved.sib.len(),
            sb.cmd,
            sb.pf_lo,
            sb.pf_base_hi,
            sb.pf_limit_hi
        );
    } else {
        detail_log!(
            "REBAR-PLACE: saved gpu cmd {:#06x} BAR1 {:#010x}/{:#010x} {} sibling(s) {} bridge level(s)",
            saved.gpu_cmd,
            saved.bar1_lo,
            saved.bar1_hi,
            saved.sib.len(),
            saved.bridges.len()
        );
        for (i, sb) in saved.bridges.iter().enumerate() {
            detail_log!(
                "REBAR-PLACE: saved chain[{i}] {:04x}:{:02x}:{:02x}.{} changed={} cmd {:#06x} pf {:#010x} hi {:#010x}/{:#010x} live {:?}",
                sb.loc.0,
                sb.loc.1,
                sb.loc.2,
                sb.loc.3,
                sb.changed,
                sb.cmd,
                sb.pf_lo,
                sb.pf_base_hi,
                sb.pf_limit_hi,
                sb.live
            );
        }
    }

    let fail = |stage: &str, bridges_touched: bool| -> () {
        info!("REBAR-PLACE: FAILED at {stage} - rolling back every register");
        if !rollback(gpu_pci, protos, &saved, bridges_touched) {
            halt_unrecoverable();
        }
        info!("REBAR-PLACE: rollback verified - pre-dance config state restored");
    };

    for (spec, sb) in reclaim.iter().zip(saved.reclaim.iter()) {
        if sb.live != Some(spec.old) {
            info!(
                "REBAR-PLACE: REFUSED - live sibling root-port window {:?} at {:04x}:{:02x}:{:02x}.{} does not match the reclaim planning snapshot {:?}; zero writes",
                sb.live, sb.loc.0, sb.loc.1, sb.loc.2, sb.loc.3, spec.old
            );
            return Err(DanceFail::ZeroWrite);
        }
        if spec.new == Some(spec.old) {
            info!(
                "REBAR-PLACE: REFUSED - reclaim window at {:04x}:{:02x}:{:02x}.{} is unchanged; zero writes",
                spec.loc.0, spec.loc.1, spec.loc.2, spec.loc.3
            );
            return Err(DanceFail::ZeroWrite);
        }
    }

    // 1. Target-function decode off (MEM|BME clear; config accesses stay
    //    available; covers BAR1 and any sibling BAR on the same fn).
    gpu_pci.cfg_write_u16(0x04, saved.gpu_cmd & !0x0006);
    let rb = gpu_pci.config_read_u16(0x04);
    let ok = rb & 0x0006 == 0;
    detail_log!(
        "REBAR-PLACE: gpu cmd -> {:#06x} (readback {rb:#06x}) {}",
        saved.gpu_cmd & !0x0006,
        if ok { "OK" } else { "MISMATCH" }
    );
    if !ok {
        fail("gpu decode off", false);
        return Err(DanceFail::RolledBack);
    }

    // 2. Each additional sibling function's MEM|BME decode off (same
    //    quiesce as the target function: their BAR moves need MEM decode
    //    off and their own bus-mastering quiet; the bridge MSE clear below
    //    would block forwarding anyway, but the BAR write itself must not
    //    transiently decode/master through a live window). The saved
    //    command is restored bit-for-bit afterwards.
    for (sp, _, _, cmd) in &saved.sib {
        if let Some(c) = cmd {
            let p = pci_at(protos, sp.proto_idx);
            p.cfg_write_u16(0x04, c & !0x0006);
            let rb = p.config_read_u16(0x04);
            let ok = rb & 0x0006 == 0;
            detail_log!(
                "REBAR-PLACE: sibling-fn cmd at {:#x} -> {:#06x} (readback {rb:#06x}) {}",
                sp.off_lo,
                c & !0x0006,
                if ok { "OK" } else { "MISMATCH" }
            );
            if !ok {
                fail("sibling decode off", false);
                return Err(DanceFail::RolledBack);
            }
        }
    }

    // 2b. Sibling root-port reclaim (opt-in best-effort-with-reclaim):
    //     quiesce each sibling bridge's MSE, rewrite its prefetchable
    //     window (or disable it when no downstream resource uses it),
    //     read back the exact decode, then restore its command bits.
    //     The shrink is part of the same saved transaction; any later
    //     failure rolls it back together with the target placement.
    for (spec, sb) in reclaim.iter().zip(saved.reclaim.iter()) {
        let p = pci_at(protos, spec.proto_idx);
        p.cfg_write_u16(0x04, sb.cmd & !0x0002);
        let rb = p.config_read_u16(0x04);
        let ok = rb & 0x0002 == 0;
        detail_log!(
            "REBAR-PLACE: reclaim {:04x}:{:02x}:{:02x}.{} cmd -> {:#06x} (readback {rb:#06x}) {}",
            spec.loc.0, spec.loc.1, spec.loc.2, spec.loc.3, sb.cmd & !0x0002,
            if ok { "OK" } else { "MISMATCH" }
        );
        if !ok {
            fail("reclaim MSE off", false);
            return Err(DanceFail::RolledBack);
        }
        let write_ok = match spec.new {
            Some(w) => {
                let Some((base_lo, limit_lo, base_hi, limit_hi)) = encode_prefetch_window(w) else {
                    info!(
                        "REBAR-PLACE: REFUSED - reclaim window {w:#?} not 1MiB-granular; rolling back"
                    );
                    fail("reclaim window encode", false);
                    return Err(DanceFail::RolledBack);
                };
                p.cfg_write_u32(0x2c, 0);
                p.cfg_write_u32(0x24, (u32::from(limit_lo) << 16) | u32::from(base_lo));
                p.cfg_write_u32(0x28, base_hi);
                p.cfg_write_u32(0x2c, limit_hi);
                prefetch_window(
                    p.config_read_u16(0x24),
                    p.config_read_u16(0x26),
                    p.config_read_u32(0x28),
                    p.config_read_u32(0x2c),
                ) == Some(w)
            }
            None => {
                p.cfg_write_u32(0x2c, 0);
                p.cfg_write_u32(0x24, 0x0000_fff0);
                p.cfg_write_u32(0x28, 0);
                p.cfg_write_u32(0x2c, 0);
                prefetch_window(
                    p.config_read_u16(0x24),
                    p.config_read_u16(0x26),
                    p.config_read_u32(0x28),
                    p.config_read_u32(0x2c),
                )
                .is_none()
            }
        };
        let rb = prefetch_window(
            p.config_read_u16(0x24),
            p.config_read_u16(0x26),
            p.config_read_u32(0x28),
            p.config_read_u32(0x2c),
        );
        detail_log!(
            "REBAR-PLACE: reclaim {:04x}:{:02x}:{:02x}.{} window {:?} -> {:?} readback {:?} {}",
            spec.loc.0, spec.loc.1, spec.loc.2, spec.loc.3,
            Some(spec.old), spec.new, rb,
            if write_ok { "OK" } else { "MISMATCH" }
        );
        if !write_ok {
            fail("reclaim window write", false);
            return Err(DanceFail::RolledBack);
        }
        p.cfg_write_u16(0x04, sb.cmd);
        let rb = p.config_read_u16(0x04);
        let ok = rb & 0x0002 == sb.cmd & 0x0002;
        detail_log!(
            "REBAR-PLACE: reclaim {:04x}:{:02x}:{:02x}.{} cmd restored {:#06x} (readback {rb:#06x}) {}",
            spec.loc.0, spec.loc.1, spec.loc.2, spec.loc.3, sb.cmd,
            if ok { "OK" } else { "MISMATCH" }
        );
        if !ok {
            fail("reclaim MSE restore", false);
            return Err(DanceFail::RolledBack);
        }
    }

    // 3. Bridge chain phase (expand tier only): disable MSE on every
    //    changed level first, write windows disable-first outer -> inner,
    //    read back decode each, restore bridge command registers.
    if levels.iter().any(|l| l.changed) {
        // From here on bridge state is dirty: every failure path restores
        // all changed bridge registers.
        let bridges_touched = true;

        // Quiesce changed bridges outermost first (root port -> leaf).
        for (i, lvl) in levels
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, l)| l.changed)
        {
            let sb = &saved.bridges[i];
            let p = pci_at(protos, lvl.proto_idx);
            p.cfg_write_u16(0x04, sb.cmd & !0x0002);
            let rb = p.config_read_u16(0x04);
            let ok = rb & 0x0002 == 0;
            if levels.len() == 1 {
                detail_log!(
                    "REBAR-PLACE: bridge cmd -> {:#06x} (readback {rb:#06x}) {}",
                    sb.cmd & !0x0002,
                    if ok { "OK" } else { "MISMATCH" }
                );
            } else {
                detail_log!(
                    "REBAR-PLACE: chain[{}] {:04x}:{:02x}:{:02x}.{} cmd -> {:#06x} (readback {rb:#06x}) {}",
                    i,
                    lvl.loc.0,
                    lvl.loc.1,
                    lvl.loc.2,
                    lvl.loc.3,
                    sb.cmd & !0x0002,
                    if ok { "OK" } else { "MISMATCH" }
                );
            }
            if !ok {
                // The MSE-off write may or may not have landed - roll the
                // bridge state back either way.
                fail("bridge MSE off", bridges_touched);
                return Err(DanceFail::RolledBack);
            }
        }

        // Program the new windows outermost first (all changed bridges
        // have MSE off, so no endpoint traffic forwards during the
        // rewrite). Per bridge: clear limit-upper (decodes nothing), then
        // base/limit low dword, base-upper, limit-upper.
        for (i, lvl) in levels
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, l)| l.changed)
        {
            let p = pci_at(protos, lvl.proto_idx);
            let Some(w) = lvl.new else {
                info!("REBAR-PLACE: REFUSED - changed chain level has no planned window; rolling back");
                fail("window encode", bridges_touched);
                return Err(DanceFail::RolledBack);
            };
            let Some((base_lo, limit_lo, base_hi, limit_hi)) = encode_prefetch_window(w) else {
                // The planner only produces 1 MiB-granular windows; this
                // arm is unreachable for anything else.
                info!("REBAR-PLACE: REFUSED - window {w:#?} not 1MiB-granular (planner invariant broken); zero window writes");
                fail("window encode", bridges_touched);
                return Err(DanceFail::RolledBack);
            };
            p.cfg_write_u32(0x2c, 0);
            if levels.len() == 1 {
                detail_log!("REBAR-PLACE: pf limit-upper cleared (window disabled for the move)");
            } else {
                detail_log!(
                    "REBAR-PLACE: chain[{}] pf limit-upper cleared (window disabled for the move)",
                    i
                );
            }
            p.cfg_write_u32(0x24, (u32::from(limit_lo) << 16) | u32::from(base_lo));
            p.cfg_write_u32(0x28, base_hi);
            p.cfg_write_u32(0x2c, limit_hi);
            let rb = prefetch_window(
                p.config_read_u16(0x24),
                p.config_read_u16(0x26),
                p.config_read_u32(0x28),
                p.config_read_u32(0x2c),
            );
            let ok = rb == Some(w);
            if levels.len() == 1 {
                detail_log!(
                    "REBAR-PLACE: pf window wrote [{:#x},{:#x}] -> readback {:?} {}",
                    w.start,
                    w.end,
                    rb,
                    if ok { "OK" } else { "MISMATCH" }
                );
            } else {
                detail_log!(
                    "REBAR-PLACE: chain[{}] {:04x}:{:02x}:{:02x}.{} pf window wrote [{:#x},{:#x}] -> readback {:?} {}",
                    i,
                    lvl.loc.0,
                    lvl.loc.1,
                    lvl.loc.2,
                    lvl.loc.3,
                    w.start,
                    w.end,
                    rb,
                    if ok { "OK" } else { "MISMATCH" }
                );
            }
            if !ok {
                fail("window write", bridges_touched);
                return Err(DanceFail::RolledBack);
            }
        }

        // Restore bridge decode after every window is in place and before
        // any endpoint BAR move (same position as the single-level
        // dance; outer -> inner).
        for (i, lvl) in levels
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, l)| l.changed)
        {
            let sb = &saved.bridges[i];
            let p = pci_at(protos, lvl.proto_idx);
            p.cfg_write_u16(0x04, sb.cmd);
            let rb = p.config_read_u16(0x04);
            let ok = rb & 0x0002 == sb.cmd & 0x0002;
            if levels.len() == 1 {
                detail_log!(
                    "REBAR-PLACE: bridge cmd restored {:#06x} (readback {rb:#06x}) {}",
                    sb.cmd,
                    if ok { "OK" } else { "MISMATCH" }
                );
            } else {
                detail_log!(
                    "REBAR-PLACE: chain[{}] {:04x}:{:02x}:{:02x}.{} cmd restored {:#06x} (readback {rb:#06x}) {}",
                    i,
                    lvl.loc.0,
                    lvl.loc.1,
                    lvl.loc.2,
                    lvl.loc.3,
                    sb.cmd,
                    if ok { "OK" } else { "MISMATCH" }
                );
            }
            if !ok {
                fail("bridge MSE restore", bridges_touched);
                return Err(DanceFail::RolledBack);
            }
        }
    }

    // 4. Sibling BARs to their relocated bases (windows live again, but
    //    each function's own MEM decode is still off).
    for (sp, lo, _, _) in &saved.sib {
        if !bar_base_fits_width(sp.g64, sp.new_base) {
            info!(
                "REBAR-PLACE: REFUSED - 32-bit sibling BAR at cfg {:#x} cannot hold relocation \
                 base {:#x}; rolling back",
                sp.off_lo, sp.new_base
            );
            fail("sibling BAR width", levels.iter().any(|l| l.changed));
            return Err(DanceFail::RolledBack);
        }
        let p = pci_at(protos, sp.proto_idx);
        let flags = lo & 0xf;
        if sp.g64 {
            p.cfg_write_u32(sp.off_lo + 4, (sp.new_base >> 32) as u32);
        }
        p.cfg_write_u32(sp.off_lo, (sp.new_base as u32) | flags);
        let rb_lo = p.config_read_u32(sp.off_lo);
        let low_ok = rb_lo & 0xffff_fff0 == (sp.new_base as u32) & 0xffff_fff0;
        // 64-bit BAR: read back the high dword, full 64-bit compare.
        // 32-bit BAR: there is no high dword (the next dword belongs to
        // the neighboring BAR) - the width guard already proved the high
        // half is zero, so the full-width readback is the low dword.
        let hi_ok = if sp.g64 {
            p.config_read_u32(sp.off_lo + 4) == (sp.new_base >> 32) as u32
        } else {
            (sp.new_base >> 32) == 0
        };
        let ok = low_ok && hi_ok;
        detail_log!(
            "REBAR-PLACE: sibling BAR {:#x} [{:#x},{:#x}] -> {:#x} ({} bit, readback {rb_lo:#010x}) {}",
            sp.off_lo,
            sp.old.start,
            sp.old.end,
            sp.new_base,
            if sp.g64 { 64 } else { 32 },
            if ok { "OK" } else { "MISMATCH" }
        );
        if !ok {
            fail("sibling BAR write", levels.iter().any(|l| l.changed));
            return Err(DanceFail::RolledBack);
        }
    }

    // 5. BAR1 to the aligned base: high dword first (TOTORONG restore
    //    order), low dword keeps the saved type/flags nibble.
    let flags = saved.bar1_lo & 0xf;
    detail_log!(
        "REBAR-PLACE: BAR1 write begin base={base:#x} (write cfg 0x18={:#010x} then 0x14={:#010x})",
        (base >> 32) as u32,
        (base as u32) | flags
    );
    gpu_pci.cfg_write_u32(0x18, (base >> 32) as u32);
    gpu_pci.cfg_write_u32(0x14, (base as u32) | flags);
    detail_log!("REBAR-PLACE: BAR1 writes issued; readback begin cfg 0x14/0x18");
    let rb_lo = gpu_pci.config_read_u32(0x14);
    let rb_hi = gpu_pci.config_read_u32(0x18);
    let ok = rb_hi == (base >> 32) as u32 && rb_lo & 0xffff_fff0 == (base as u32) & 0xffff_fff0;
    detail_log!(
        "REBAR-PLACE: BAR1 wrote {base:#x} (cfg 0x14={:#010x} 0x18={:#010x}, readback {rb_lo:#010x}/{rb_hi:#010x}) {}",
        (base as u32) | flags,
        (base >> 32) as u32,
        if ok { "OK" } else { "MISMATCH" }
    );
    if !ok {
        fail("BAR1 write", levels.iter().any(|l| l.changed));
        return Err(DanceFail::RolledBack);
    }

    // 6. Decode back: sibling functions first, then the target.
    for (sp, _, _, cmd) in saved.sib.iter().rev() {
        if let Some(c) = cmd {
            let p = pci_at(protos, sp.proto_idx);
            detail_log!(
                "REBAR-PLACE: sibling-fn cmd restore begin at {:#x} (write {:#06x})",
                sp.off_lo,
                c
            );
            p.cfg_write_u16(0x04, *c);
            detail_log!(
                "REBAR-PLACE: sibling-fn cmd write issued at {:#x}; readback begin",
                sp.off_lo
            );
            let rb = p.config_read_u16(0x04);
            // Verify both quiesced bits (MEM|BME) came back as saved.
            let ok = rb & 0x0006 == c & 0x0006;
            detail_log!(
                "REBAR-PLACE: sibling-fn cmd at {:#x} restored {:#06x} (readback {rb:#06x}) {}",
                sp.off_lo,
                c,
                if ok { "OK" } else { "MISMATCH" }
            );
            if !ok {
                fail(
                    "sibling decode restore",
                    levels.iter().any(|l| l.changed),
                );
                return Err(DanceFail::RolledBack);
            }
        }
    }
    detail_log!(
        "REBAR-PLACE: gpu cmd restore begin (write {:#06x})",
        saved.gpu_cmd
    );
    gpu_pci.cfg_write_u16(0x04, saved.gpu_cmd);
    detail_log!("REBAR-PLACE: gpu cmd write issued; readback begin");
    let rb = gpu_pci.config_read_u16(0x04);
    let ok = rb & 0x0007 == saved.gpu_cmd & 0x0007;
    detail_log!(
        "REBAR-PLACE: gpu cmd restored {:#06x} (readback {rb:#06x}) {}",
        saved.gpu_cmd,
        if ok { "OK" } else { "MISMATCH" }
    );
    if !ok {
        fail("gpu decode restore", levels.iter().any(|l| l.changed));
        return Err(DanceFail::RolledBack);
    }
    detail_log!("REBAR-PLACE: decode restore complete; returning saved placement transaction");
    Ok(saved)
}

/// Open a PciIo from a scan handle (GetProtocol, the BridgeMaster/SBR
/// pattern - config offsets only).
fn open_proto(
    handle: uefi::Handle,
) -> Option<uefi::boot::ScopedProtocol<PciIo>> {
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

/// After a committed dance, roll the same saved transaction back and
/// halt if the rollback cannot be verified (never hand Windows a
/// half-programmed PCI tree; power off to recover - constitution #2).
fn rollback_after_commit(
    gpu_pci: &PciIo,
    protos: &[uefi::boot::ScopedProtocol<PciIo>],
    saved: &Saved,
    bridges_touched: bool,
) {
    if !rollback(gpu_pci, protos, saved, bridges_touched) {
        halt_unrecoverable();
    }
    info!("REBAR-PLACE: rollback verified - pre-dance config state restored");
}

type GcdDescribe = unsafe extern "efiapi" fn(u64, *mut GcdDescriptor) -> Status;

/// Prefix of PI `EFI_DXE_SERVICES` through `GetMemorySpaceDescriptor`.
/// Only the read-only `describe` slot is called; the other slots stay
/// opaque pointers so the layout is checked below.
#[repr(C)]
struct DxeServicesPrefix {
    header: Header,
    _add_memory_space: usize,
    _allocate_memory_space: usize,
    _free_memory_space: usize,
    _remove_memory_space: usize,
    describe: Option<GcdDescribe>,
}

const _: () = assert!(mem::size_of::<Header>() == 24);
const _: () = assert!(mem::size_of::<DxeServicesPrefix>() == 64);
const _: () = assert!(mem::offset_of!(DxeServicesPrefix, describe) == 56);
const _: () = assert!(mem::offset_of!(GcdDescriptor, image) == 40);
const _: () = assert!(mem::size_of::<GcdDescriptor>() == 56);

fn gcd_describe_service() -> Option<GcdDescribe> {
    system::with_config_table(|tables| {
        let entry = tables
            .iter()
            .find(|entry| entry.guid == ConfigTableEntry::DXE_SERVICES_GUID)?;
        let address = entry.address;
        if address.is_null() || !address.cast::<DxeServicesPrefix>().is_aligned() {
            return None;
        }
        // SAFETY: configuration-table entry points at firmware memory;
        // validate the common header before trusting the service table.
        let header = unsafe { &*address.cast::<Header>() };
        if header.signature != u64::from_le_bytes(*b"DXE_SERV")
            || (header.size as usize) < mem::size_of::<DxeServicesPrefix>()
        {
            return None;
        }
        // SAFETY: signature/header size match the PI DXE Services prefix;
        // copy only the optional function pointer out.
        let table = unsafe { &*address.cast::<DxeServicesPrefix>() };
        table.describe
    })
}

fn gcd_read_descriptor(describe: GcdDescribe, base: u64) -> Result<GcdDescriptor, Status> {
    let mut desc = GcdDescriptor::default();
    // SAFETY: live DXE Services entry point; `desc` is writable and sized
    // for EFI_GCD_MEMORY_SPACE_DESCRIPTOR.
    let status = unsafe { describe(base, &mut desc) };
    if status == Status::SUCCESS {
        Ok(desc)
    } else {
        Err(status)
    }
}

/// Read-only query of the unallocated MMIO GCD descriptor containing
/// `base`. Never calls Add/Allocate/FreeMemorySpace.
fn gcd_free_at(base: u64) -> Option<(GcdDescriptor, Window)> {
    let describe = gcd_describe_service()?;
    let desc = gcd_read_descriptor(describe, base).ok()?;
    let free = desc.free_mmio_window()?;
    free.contains(base).then_some((desc, free))
}

/// Pre-claim gate helper (issue #495): true when a DXE GCD free-MMIO
/// descriptor anchored at a host-pool/_CRS-pool base extends above 4 GiB
/// and is large enough to host `demand`, so Stage B might still expand
/// through GCD even though the ACPI/EFI pools all ended below 4 GiB.
/// Read-only (`gcd_free_at` never allocates); `false` on any read failure,
/// matching Stage B's own `gcd_unavailable` fallback.
pub(crate) fn gcd_may_escape_low_pools(
    host_pools: &[Window],
    crs_pool: Option<Window>,
    demand: u64,
) -> bool {
    if demand < reswin::FOUR_GIB {
        return false;
    }
    for pool in host_pools.iter().copied().chain(crs_pool) {
        if let Some((_, free)) = gcd_free_at(pool.start) {
            if free.end >= reswin::FOUR_GIB && free.len() >= demand {
                return true;
            }
        }
    }
    false
}

fn window_intersection(a: Window, b: Window) -> Option<Window> {
    Window::new(a.start.max(b.start), a.end.min(b.end))
}

/// Short byte count for placement diagnostics (MiB granular bridge
/// windows stay exact; sub-MiB endpoint BARs print bytes).
fn diag_len(len: u64) -> alloc::string::String {
    if len >= reswin::MIB {
        alloc::format!("{} MiB", len / reswin::MIB)
    } else {
        alloc::format!("{len} B")
    }
}

/// Render one blocker with its avoid-set owner when known.
fn diag_blocker(scan: &crate::platform::PlacementScan, w: &Window) -> alloc::string::String {
    if let Some(a) = scan.avoid_detail.iter().find(|a| a.win == *w) {
        alloc::format!(
            "avoid {:04x}:{:02x}:{:02x}.{} {} [{:#x},{:#x}] {}",
            a.seg,
            a.bus,
            a.dev,
            a.fun,
            if a.prefetch { "PF" } else { "NP" },
            w.start,
            w.end,
            diag_len(w.len())
        )
    } else if scan.avoid.iter().any(|x| *x == *w) {
        alloc::format!("avoid [{:#x},{:#x}] {}", w.start, w.end, diag_len(w.len()))
    } else {
        alloc::format!("used [{:#x},{:#x}] {}", w.start, w.end, diag_len(w.len()))
    }
}

/// Replace every occurrence of one occupancy window with its reclaim
/// replacement (or remove it when the sibling window is disabled).
fn replace_occ_window(v: &[Window], old: Window, new: Option<Window>) -> Vec<Window> {
    let mut out = Vec::with_capacity(v.len() + usize::from(new.is_some()));
    for w in v {
        if *w == old {
            if let Some(n) = new {
                out.push(n);
            }
        } else {
            out.push(*w);
        }
    }
    out
}

/// One self-contained line explaining why the planner returned None:
/// demand, ceiling capacity, largest free hole, and the top occupancy
/// blockers inside the ceiling (named by bridge when from `avoid`). This
/// keeps `#535`-style reports from blaming the `_CRS` trust check when a
/// sibling root port's window is what consumed the host aperture.
fn log_refusal_diag(
    scan: &crate::platform::PlacementScan,
    ceiling: Option<Window>,
    demand: u64,
) {
    let mut occ: Vec<Window> = Vec::new();
    for w in scan.used.iter().chain(scan.avoid.iter()) {
        if !occ.iter().any(|x| x == w) {
            occ.push(*w);
        }
    }
    match ceiling {
        Some(c) => {
            let largest = reswin::largest_hole(c, &occ, 0);
            let mut blockers: Vec<Window> =
                occ.iter().copied().filter(|w| w.overlaps(&c)).collect();
            blockers.sort_by_key(|w| (core::cmp::Reverse(w.len()), w.start));
            let total = blockers.len();
            let mut list = alloc::string::String::new();
            for w in blockers.iter().take(4) {
                if !list.is_empty() {
                    list.push_str("; ");
                }
                list.push_str(&diag_blocker(scan, w));
            }
            if total > 4 {
                list.push_str(&alloc::format!("; (+{} more)", total - 4));
            }
            if list.is_empty() {
                list.push_str("none");
            }
            info!(
                "REBAR-PLACE: REFUSED-DIAG - demand {demand:#x} ({} MiB); ceiling \
                 [{:#x},{:#x}] ({}); largest ceiling free hole {}; top blockers in \
                 ceiling: {list}",
                demand / reswin::MIB,
                c.start,
                c.end,
                diag_len(c.len()),
                match largest {
                    Some(h) => alloc::format!(
                        "[{:#x},{:#x}] ({})",
                        h.start,
                        h.end,
                        diag_len(h.len())
                    ),
                    None => alloc::string::String::from("none"),
                }
            );
        }
        None => {
            info!(
                "REBAR-PLACE: REFUSED-DIAG - demand {demand:#x} ({} MiB); no expansion \
                 ceiling available (pool-only move/in-place); occupancy {} window(s)",
                demand / reswin::MIB,
                occ.len()
            );
        }
    }
}

struct GcdTarget {
    window: Window,
    descriptor: GcdDescriptor,
    source: &'static str,
}

/// Stage B arm: plan/execute the placement, then run `pair` while the
/// saved placement transaction is still held. Any failure after the
/// committed dance (witness or pair callback) rolls back that same saved
/// transaction with verified readback; a refusal before any write remains
/// zero-write. The planning/witness demand is the OS demand = max(select
/// aperture, advertise-top aperture when adv_field > 0); the pair callback
/// still writes the requested select/advertise values.
pub(crate) fn run_arm<F>(
    gpu: &crate::tx::TxGpu,
    g: &FoundGpu,
    size_idx: u8,
    adv_field: u8,
    mode: txini::RebarRealloc,
    probe_bar0: bool,
    pair: F,
) -> ArmResult
where
    F: FnOnce() -> Result<(), crate::tx::TxError>,
{
    let refused = || ArmResult {
        outcome: Outcome::Refused,
        pair: None,
    };

    detail_log!(
        "REBAR-PLACE: mode {mode:?} (auto = best-effort InPlace -> Move -> Expand, then \
         best-effort-with-reclaim sibling shrink if still unplaced; shift-only = legacy/manual \
         InPlace/Move only; best-effort = InPlace -> Move -> Expand with the validated ceiling)"
    );

    if adv_field > 15 {
        info!(
            "REBAR-PLACE: REFUSED - advertise field {adv_field} exceeds the 4-bit field (0..=15); zero writes"
        );
        return refused();
    }
    if size_idx > 43 {
        info!("REBAR-PLACE: REFUSED - select size_idx {size_idx} is not an aperture; zero writes");
        return refused();
    }
    let select_size = aperture_from_idx(size_idx);
    if select_size == 0 {
        info!("REBAR-PLACE: REFUSED - size_idx {size_idx} is not an aperture; zero writes");
        return refused();
    }
    let demand = if adv_field > 0 {
        let top_idx = top_idx_from_adv(adv_field);
        if top_idx > 43 {
            info!(
                "REBAR-PLACE: REFUSED - advertise field {adv_field} top size_idx {top_idx} is not an aperture; zero writes"
            );
            return refused();
        }
        select_size.max(aperture_from_idx(top_idx))
    } else {
        select_size
    };

    let pinned = crate::config::rebar_place_at_for(g);
    if mode == txini::RebarRealloc::ShiftOnly && pinned.is_some() {
        info!(
            "REBAR-PLACE: REFUSED - rebar_place_at is an expansion ceiling but \
             rebar_realloc = shift-only forbids parent-window expansion; zero writes"
        );
        return refused();
    }
    let expand_armed = mode.allows_expand();
    let reclaim_armed = mode.reclaims_siblings();

    // Live geometry (inside the claim, post-SBR-restore).
    let bar1_lo = gpu.pci.config_read_u32(0x14);
    let bar1_hi = gpu.pci.config_read_u32(0x18);
    let base_now = ((bar1_hi as u64) << 32) | u64::from(bar1_lo & 0xffff_fff0);
    let len_now = gpu
        .pci
        .get_bar_attributes(1)
        .map(|(_, _, len, _)| len)
        .unwrap_or(0);
    let bar1 = Window::from_start_len(base_now, len_now.max(1));
    let scan = crate::platform::placement_scan(g, bar1);
    let pool = crate::platform::effective_pool(&scan.chain);
    if !scan.bar_map_trusted {
        info!(
            "REBAR-PLACE: REFUSED - BAR bookkeeping/config walk cross-check failed (unexpected \
             live type bits); the sibling relocation offset is untrusted; zero writes"
        );
        return refused();
    }
    if scan.chain.is_empty() {
        info!(
            "REBAR-PLACE: REFUSED - no parent bridge in the live scan (topology changed inside \
             the claim window); zero writes"
        );
        return refused();
    }
    // Validate topology/root reachability for ALL chain lengths (a lone
    // non-root DSP bridge must refuse too - every length reaches a root
    // port: either primary bus 0 on single-root hosts or a PCIe Root Port
    // on multi-root server platforms such as Xeon Scalable / EPYC).
    if !crate::platform::chain_root_reachable(&scan.chain, g.seg, g.bus as u8) {
        info!(
            "REBAR-PLACE: REFUSED - bridge chain ({} level(s)) is not a valid root-reachable \
             nested chain; zero writes",
            scan.chain.len()
        );
        return refused();
    }
    let chain_windows: Vec<Option<Window>> = scan.chain.iter().map(|b| b.prefetch).collect();

    // Open every bridge level's PciIo first (protocols vector must not
    // move while any borrowed PciIo is live; we only keep indices).
    let mut protos = Vec::with_capacity(scan.chain.len());
    for (i, b) in scan.chain.iter().enumerate() {
        let Some(p) = open_proto(b.handle) else {
            if scan.chain.len() == 1 {
                info!("REBAR-PLACE: REFUSED - cannot open the parent port PciIo; zero writes");
            } else {
                info!(
                    "REBAR-PLACE: REFUSED - cannot open chain bridge {}/{} PciIo at \
                     {:04x}:{:02x}:{:02x}.{}; zero writes",
                    i + 1,
                    scan.chain.len(),
                    b.seg,
                    b.bus,
                    b.dev,
                    b.fun
                );
            }
            return refused();
        };
        protos.push(p);
    }

    // Evaluated _CRS ceiling candidate: prefetchable = High confidence,
    // non-prefetchable shape/RAM/OSYS-validated = Medium confidence (the
    // Z170-A high MMIO aperture is declared non-prefetchable). Both are
    // accepted; the pin cross-check below rejects a pin outside it (the
    // 96GB/64GB black-hole shape), and planned apertures/windows must
    // stay inside it.
    let crs_ceiling: Option<Window> = if scan.crs_conf >= reswin::crs::Confidence::Medium {
        scan.crs_pool
    } else {
        None
    };

    // GCD free MMIO is the High-confidence Stage B expansion target
    // criterion (read-only GetMemorySpaceDescriptor; never an allocation).
    // - pinned ceiling: intersect with the free descriptor at the pin base;
    // - validated _CRS pool: intersect with the free descriptor at its base
    //   (Z170-A: _CRS 64 GiB vs GCD 63.5 GiB -> last 512 MiB excluded);
    // - otherwise an EFI host pool whose base is free MMIO contributes the
    //   full GCD descriptor as the High-confidence host-decode target.
    let mut gcd_target: Option<GcdTarget> = None;
    if expand_armed {
        if let Some((b, l)) = pinned {
            if let Some(pin) = Window::from_start_len(b, l) {
                if let Some((desc, gcd_win)) = gcd_free_at(pin.start) {
                    if let Some(window) = window_intersection(pin, gcd_win) {
                        gcd_target = Some(GcdTarget {
                            window,
                            descriptor: desc,
                            source: "pinned ceiling",
                        });
                    }
                }
            }
        }
        if gcd_target.is_none() && pinned.is_none() {
            if let Some(crs) = crs_ceiling {
                if let Some((desc, gcd_win)) = gcd_free_at(crs.start) {
                    if let Some(window) = window_intersection(crs, gcd_win) {
                        gcd_target = Some(GcdTarget {
                            window,
                            descriptor: desc,
                            source: "evaluated _CRS",
                        });
                    }
                }
            }
            if gcd_target.is_none() {
                for pool in &scan.host_pools {
                    if let Some((desc, gcd_win)) = gcd_free_at(pool.start) {
                        if gcd_target
                            .as_ref()
                            .is_none_or(|t| gcd_win.len() > t.window.len())
                        {
                            gcd_target = Some(GcdTarget {
                                window: gcd_win,
                                descriptor: desc,
                                source: "EFI host pool",
                            });
                        }
                    }
                }
            }
        }
    }
    if let Some(t) = &gcd_target {
        info!(
            "REBAR-PLACE: GCD free MMIO [{:#x},{:#x}] (confidence High, source {}) \
             desc=[{:#x}+{:#x}] caps={:#x} attrs={:#x} - Stage B expansion target criterion{}",
            t.window.start,
            t.window.end,
            t.source,
            t.descriptor.base,
            t.descriptor.length,
            t.descriptor.capabilities,
            t.descriptor.attributes,
            if t.window.len() < t.descriptor.length {
                " (intersected with source ceiling)"
            } else {
                ""
            }
        );
    }

    // Legacy ceiling: the operator-pinned pool first (field-proven decode),
    // else the EFI root-bridge descriptors / an evaluated _CRS candidate
    // (High or Medium confidence). These are ALLOCATIONS, not capacity -
    // using them only ever under-expands, which is the safe direction.
    let legacy_ceiling: Option<Window> = if !expand_armed {
        None
    } else if let Some((b, l)) = pinned {
        match Window::from_start_len(b, l) {
            None => {
                info!(
                    "REBAR-PLACE: REFUSED - rebar_place_at = {b:#x}/{l:#x} is not a valid window \
                     (zero length or overflow); zero writes"
                );
                return refused();
            }
            Some(w) => {
                if let Some(pool_crs) = crs_ceiling {
                    if !reswin::plan::pinned_ceiling_ok(w, Some(pool_crs)) {
                        info!(
                            "REBAR-PLACE: REFUSED - pinned ceiling {w:?} (rebar_place_at = \
                             {b:#x}/{l:#x}) is not contained in the evaluated _CRS pool \
                             {pool_crs:?} (confidence {:?}) - the 96GB/64GB black-hole shape; \
                             zero writes",
                            scan.crs_conf
                        );
                        return refused();
                    }
                    detail_log!(
                        "REBAR-PLACE: ceiling pinned by rebar_place_at = {w:?} (contained in \
                         evaluated _CRS pool {pool_crs:?}, confidence {:?})",
                        scan.crs_conf
                    );
                } else if !scan.crs_declared_pools.is_empty() {
                    // Evaluated pool rejected by trust checks, but the
                    // evaluator produced shape-valid 64-bit memory windows.
                    // An operator pin that contradicts them is refused:
                    // the Z170-A 96GB/64GB shape sits below the declared
                    // 128GiB pool start.
                    let containing = scan
                        .crs_declared_pools
                        .iter()
                        .copied()
                        .find(|p| reswin::plan::pinned_ceiling_ok(w, Some(*p)));
                    match containing {
                        Some(pool_crs) => {
                            detail_log!(
                                "REBAR-PLACE: ceiling pinned by rebar_place_at = {w:?} \
                                 (contained in evaluated _CRS declared window {pool_crs:?}; \
                                 confidence {:?}, declared window not trusted for auto expansion)",
                                scan.crs_conf
                            );
                        }
                        None => {
                            info!(
                                "REBAR-PLACE: REFUSED - pinned ceiling {w:?} (rebar_place_at = \
                                 {b:#x}/{l:#x}) is not contained in any evaluated _CRS 64-bit \
                                 memory window {:?} (confidence {:?}, contradicts the pin) - \
                                 the 96GB/64GB black-hole shape; zero writes",
                                scan.crs_declared_pools, scan.crs_conf
                            );
                            return refused();
                        }
                    }
                } else if let Some(why) = scan.crs_declared_error {
                    info!(
                        "REBAR-PLACE: REFUSED - pinned ceiling {w:?} (rebar_place_at = \
                         {b:#x}/{l:#x}) cannot be checked because _CRS declared windows \
                         are malformed/untrusted ({why}) - zero writes"
                    );
                    return refused();
                } else {
                    info!(
                        "REBAR-PLACE: WARNING - ceiling pinned by rebar_place_at = {w:?}; \
                         evaluated _CRS has no trusted high pool (confidence {:?}, pool {:?}) \
                         - pin is UNVERIFIED against evaluated _CRS (only pin pools proven \
                         with the default ssdiag PLATFORM-* output)",
                        scan.crs_conf, scan.crs_pool
                    );
                }
                Some(w)
            }
        }
    } else {
        let mut best: Option<Window> = None;
        let mut best_src = "none";
        let mut consider = |cand: Window, src: &'static str| {
            if best.is_none_or(|b| cand.len() > b.len()) {
                best = Some(cand);
                best_src = src;
            }
        };
        for p in &scan.host_pools {
            consider(*p, "EFI descriptors");
        }
        if let Some(p) = crs_ceiling {
            consider(p, "evaluated _CRS");
            detail_log!(
                "REBAR-PLACE: evaluated _CRS ceiling candidate {p:?} (confidence {:?})",
                scan.crs_conf
            );
        }
        if let Some(b) = best {
            detail_log!(
                "REBAR-PLACE: ceiling from {best_src} = {b:?} (allocations, not capacity - expansion stays conservative)"
            );
        } else {
            detail_log!("REBAR-PLACE: no expansion ceiling readable (rebar_place_at unset, EFI descriptors empty, no evaluated _CRS ceiling) - best-effort expansion fail-closed, move-only");
        }
        best
    };

    // Preferred GCD free-MMIO ceiling (High confidence). The legacy
    // ceiling above stays as the validated fallback: GCD is firmware
    // bookkeeping and may be conservative/incomplete (Z170-A: GCD ends
    // at 191.5 GiB while _CRS and field history cover 192 GiB). If the
    // GCD target cannot host the demand/window, retry against the
    // validated _CRS/legacy ceiling before refusing.
    let mut fallback_ceiling: Option<Window> = None;
    let mut gcd_active = false;
    let mut ceiling = legacy_ceiling;
    if expand_armed {
        if let Some(t) = &gcd_target {
            fallback_ceiling = legacy_ceiling;
            ceiling = Some(t.window);
            gcd_active = true;
            detail_log!(
                "REBAR-PLACE: ceiling prioritized from GCD free MMIO (High) = {:?} (source {}); fallback {:?}",
                t.window,
                t.source,
                fallback_ceiling
            );
        }
    }
    if mode == txini::RebarRealloc::ShiftOnly {
        detail_log!("REBAR-PLACE: shift-only mode - ceiling disabled, only InPlace/Move inside the live parent window allowed");
    }

    let adv_top_size = if adv_field > 0 {
        aperture_from_idx(top_idx_from_adv(adv_field))
    } else {
        0
    };
    detail_log!(
        "REBAR-PLACE: planning demand {:#x} (select {:#x} size_idx {size_idx}, advertise top {:#x} field {adv_field}) at live base {base_now:#x} (len {len_now:#x}); pool {:?}; chain {} bridge(s); occupancy {} window(s); avoid {} window(s); behind-BARs {}",
        demand,
        select_size,
        adv_top_size,
        pool,
        scan.chain.len(),
        scan.used.len(),
        scan.avoid.len(),
        scan.behind_bars.len()
    );

    let reloc_windows: Vec<Window> = scan.behind_bars.iter().map(|b| b.win).collect();
    let mut placement = plan_placement_chain(
        bar1,
        demand,
        &chain_windows,
        &scan.used,
        ceiling,
        &scan.avoid,
        &reloc_windows,
    );
    if placement.is_none() && gcd_active {
        if let Some(fb) = fallback_ceiling {
            let retry = plan_placement_chain(
                bar1,
                demand,
                &chain_windows,
                &scan.used,
                Some(fb),
                &scan.avoid,
                &reloc_windows,
            );
            if let Some(t) = &gcd_target {
                if retry.is_some() {
                    info!(
                        "REBAR-PLACE: WARNING - GCD free MMIO target {:?} (confidence High, source {}) \
                         cannot host demand {demand:#x}; falling back to validated _CRS/legacy ceiling \
                         {fb:?} and re-checking",
                        t.window, t.source
                    );
                } else {
                    info!(
                        "REBAR-PLACE: WARNING - GCD free MMIO target {:?} (confidence High, source {}) \
                         cannot host demand {demand:#x}; fallback ceiling {fb:?} also cannot host it",
                        t.window, t.source
                    );
                }
            }
            placement = retry;
            ceiling = Some(fb);
            gcd_active = false;
        }
    }

    // Opt-in sibling root-port reclaim fallback (rebar_realloc =
    // best-effort-with-reclaim): when the normal / GCD-fallback planning
    // left no legal placement, try shrinking non-chain sibling root-port
    // prefetch windows to the minimal envelope covering their visible
    // downstream resources (or disable unused ones), then re-plan. Only
    // expanded placements are accepted; any opened reclaim bridge becomes
    // part of the same Stage B saved/rollback dance.
    let mut reclaim_specs: Vec<ReclaimSpec> = Vec::new();
    if placement.is_none() && expand_armed && reclaim_armed {
        if mode == txini::RebarRealloc::Auto {
            info!(
                "REBAR-PLACE: AUTO ladder - best-effort planning found no legal placement \
                 (zero writes so far); escalating to best-effort-with-reclaim sibling-shrink \
                 re-plan inside the same read-only planning phase"
            );
        }
        if let Some(c) = ceiling {
            let to_geom = |b: &crate::platform::Bridge| reswin::reclaim::BridgeWindow {
                seg: b.seg,
                bus: b.bus,
                dev: b.dev,
                fun: b.fun,
                primary: b.primary,
                secondary: b.secondary,
                subordinate: b.subordinate,
                is_root_port: b.is_root_port,
                prefetch: b.prefetch,
                mem: b.mem,
            };
            let chain_geom: Vec<reswin::reclaim::BridgeWindow> =
                scan.chain.iter().map(&to_geom).collect();
            let all_geom: Vec<reswin::reclaim::BridgeWindow> =
                scan.all_bridges.iter().map(&to_geom).collect();
            let bars: Vec<reswin::reclaim::EndpointBarWindow> = scan
                .all_bars
                .iter()
                .map(|b| reswin::reclaim::EndpointBarWindow {
                    seg: b.seg,
                    bus: b.bus,
                    win: b.win,
                })
                .collect();
            let mut candidates = reswin::reclaim::sibling_shrink_candidates(
                &chain_geom,
                &all_geom,
                &bars,
                c,
            );
            candidates.sort_by_key(|s| {
                core::cmp::Reverse(s.old.len().saturating_sub(s.new.map_or(0, |w| w.len())))
            });
            if candidates.is_empty() {
                detail_log!(
                    "REBAR-PLACE: RECLAIM - no eligible sibling root-port prefetch window overlapping the ceiling"
                );
            } else {
                let try_with = |shrinks: &[reswin::reclaim::ShrinkPlan]| -> Option<ChainPlacement> {
                    let mut used = scan.used.clone();
                    let mut avoid = scan.avoid.clone();
                    for s in shrinks {
                        used = replace_occ_window(&used, s.old, s.new);
                        avoid = replace_occ_window(&avoid, s.old, s.new);
                    }
                    plan_placement_chain(
                        bar1,
                        demand,
                        &chain_windows,
                        &used,
                        Some(c),
                        &avoid,
                        &reloc_windows,
                    )
                    .filter(|p| matches!(p, ChainPlacement::Expand(_)))
                };
                let mut chosen: Vec<reswin::reclaim::ShrinkPlan> = Vec::new();
                let mut found: Option<ChainPlacement> = None;
                for cand in &candidates {
                    if let Some(p) = try_with(core::slice::from_ref(cand)) {
                        chosen.push(*cand);
                        found = Some(p);
                        break;
                    }
                }
                if found.is_none() && candidates.len() > 1 {
                    if let Some(p) = try_with(&candidates) {
                        chosen = candidates.clone();
                        found = Some(p);
                    }
                }
                match found {
                    Some(p) => {
                        let mut specs = Vec::with_capacity(chosen.len());
                        let mut open_ok = true;
                        for s in &chosen {
                            let Some(b) = scan.all_bridges.get(s.bridge_index) else {
                                open_ok = false;
                                info!(
                                    "REBAR-PLACE: REFUSED - reclaim candidate bridge index {} out of scan range; zero writes",
                                    s.bridge_index
                                );
                                break;
                            };
                            let Some(proto) = open_proto(b.handle) else {
                                open_ok = false;
                                info!(
                                    "REBAR-PLACE: REFUSED - cannot open sibling root port {:04x}:{:02x}:{:02x}.{} PciIo for reclaim; zero writes",
                                    s.seg, s.bus, s.dev, s.fun
                                );
                                break;
                            };
                            protos.push(proto);
                            specs.push(ReclaimSpec {
                                proto_idx: protos.len() - 1,
                                loc: (s.seg, s.bus, s.dev, s.fun),
                                old: s.old,
                                new: s.new,
                            });
                        }
                        if !open_ok {
                            return refused();
                        }
                        let mut list = alloc::string::String::new();
                        for s in &chosen {
                            if !list.is_empty() {
                                list.push_str("; ");
                            }
                            let loc = alloc::format!(
                                "{:04x}:{:02x}:{:02x}.{}",
                                s.seg, s.bus, s.dev, s.fun
                            );
                            match s.new {
                                Some(w) => list.push_str(&alloc::format!(
                                    "{loc} [{:#x},{:#x}] -> [{:#x},{:#x}]",
                                    s.old.start, s.old.end, w.start, w.end
                                )),
                                None => list.push_str(&alloc::format!(
                                    "{loc} [{:#x},{:#x}] -> disabled",
                                    s.old.start, s.old.end
                                )),
                            }
                        }
                        info!(
                            "REBAR-PLACE: RECLAIM - shrinking sibling root port(s) to enable placement: {list}"
                        );
                        placement = Some(p);
                        reclaim_specs = specs;
                    }
                    None => detail_log!(
                        "REBAR-PLACE: RECLAIM - {} sibling candidate(s) did not enable a legal placement; zero writes",
                        candidates.len()
                    ),
                }
            }
        } else {
            detail_log!("REBAR-PLACE: RECLAIM - no expansion ceiling available; skip");
        }
    }
    if mode == txini::RebarRealloc::Auto {
        if placement.is_some() {
            if reclaim_specs.is_empty() {
                detail_log!("REBAR-PLACE: AUTO ladder - best-effort planning succeeded; reclaim tier not needed");
            } else {
                detail_log!("REBAR-PLACE: AUTO ladder - best-effort planning found no legal placement; reclaim tier succeeded");
            }
        } else {
            detail_log!("REBAR-PLACE: AUTO ladder - best-effort and reclaim planning found no legal placement; zero writes");
        }
    }

    // Prefer preserving existing sibling BAR addresses when the
    // ordinary GCD-backed expansion would relocate them. Applies to every
    // expansion-armed mode (best-effort, best-effort-with-reclaim, auto)
    // unless a reclaim shrink plan was already selected: that plan owns
    // its saved bridge transaction and must not be swapped underneath it.
    let mut preserved_window: Option<Window> = None;

    if gcd_active
        && expand_armed
        && reclaim_specs.is_empty()
        && pinned.is_none()
        && scan.chain.len() == 1
        && len_now != 0
        && matches!(
            &placement,
            Some(ChainPlacement::Expand(plan))
                if !plan.reloc.is_empty()
        )
    {
        if let (Some(current), Some(old), Some(gcd), Some(crs)) =
            (bar1, chain_windows[0], gcd_target.as_ref(), crs_ceiling)
        {
            if let Some(ChainPlacement::Expand(plan)) =
                reswin::plan::plan_preserve_downward(
                    current,
                    demand,
                    old,
                    gcd.window,
                    crs,
                    &scan.used,
                    &scan.avoid,
                    &reloc_windows,
                )
            {
                preserved_window = Some(plan.levels[0].new);

                info!(
                    "REBAR-PLACE: PRESERVE-SELECT: validated downward \
                     expansion base={:#x} window={:?}, zero sibling relocations",
                    plan.base, plan.levels[0].new
                );

                placement = Some(ChainPlacement::Expand(plan));
            } else {
                info!(
                    "REBAR-PLACE: PRESERVE-SELECT: no validated \
                     downward expansion; retaining stock plan"
                );
            }
        }
    }

    match placement {
        Some(ChainPlacement::InPlace) => {
            if let Some(pool_crs) = crs_ceiling {
                let Some(a) = Window::from_start_len(base_now, demand) else {
                    info!(
                        "REBAR-PLACE: REFUSED - current aperture at {base_now:#x} + {demand:#x} \
                         overflows the address space; zero writes"
                    );
                    return refused();
                };
                if !pool_crs.contains_window(&a) {
                    info!(
                        "REBAR-PLACE: REFUSED - in-place aperture {a:?} is not contained in the \
                         evaluated _CRS pool {pool_crs:?} (confidence {:?}); zero writes",
                        scan.crs_conf
                    );
                    return refused();
                }
            }
            if let Err(e) = crate::tx::precheck_rebar_target(gpu.pci, base_now, size_idx as u32) {
                info!(
                    "REBAR-PLACE: REFUSED - pair guard precheck failed for in-place base \
                     {base_now:#x} (size_idx {size_idx}): {e:?}; zero writes"
                );
                return refused();
            }
            info!(
                "REBAR-PLACE: base {base_now:#x} already hosts demand {demand:#x} aligned+contained - the plain pair is safe, nothing written"
            );
            let pair_res = pair();
            return ArmResult {
                outcome: Outcome::InPlace,
                pair: Some(pair_res),
            };
        }
        Some(ChainPlacement::Move { base }) => {
            if let Some(pool_crs) = crs_ceiling {
                let Some(a) = Window::from_start_len(base, demand) else {
                    info!(
                        "REBAR-PLACE: REFUSED - planned aperture at {base:#x} + {demand:#x} \
                         overflows the address space; zero writes"
                    );
                    return refused();
                };
                if !pool_crs.contains_window(&a) {
                    info!(
                        "REBAR-PLACE: REFUSED - planned aperture {a:?} is not contained in the \
                         evaluated _CRS pool {pool_crs:?} (confidence {:?}); zero writes",
                        scan.crs_conf
                    );
                    return refused();
                }
            }
            if gcd_active {
                if let Some(gcd) = &gcd_target {
                    let Some(a) = Window::from_start_len(base, demand) else {
                        info!(
                            "REBAR-PLACE: REFUSED - planned aperture at {base:#x} + {demand:#x} \
                             overflows the address space; zero writes"
                        );
                        return refused();
                    };
                    if !gcd.window.contains_window(&a) {
                        let fallback_ok =
                            fallback_ceiling.is_some_and(|fb| fb.contains_window(&a));
                        if fallback_ok {
                            info!(
                                "REBAR-PLACE: WARNING - planned move aperture {a:?} is outside \
                                 GCD free MMIO target {:?} (confidence High, source {}); falling \
                                 back to validated _CRS/legacy ceiling {fallback_ceiling:?}",
                                gcd.window, gcd.source
                            );
                        } else {
                            info!(
                                "REBAR-PLACE: REFUSED - planned aperture {a:?} is not contained \
                                 in the GCD free MMIO target {:?} (confidence High, source {}) \
                                 nor the fallback ceiling {fallback_ceiling:?}; zero writes",
                                gcd.window, gcd.source
                            );
                            return refused();
                        }
                    }
                }
            }
            if let Err(e) = crate::tx::precheck_rebar_target(gpu.pci, base, size_idx as u32) {
                info!(
                    "REBAR-PLACE: REFUSED - pair guard precheck failed for planned base \
                     {base:#x} (size_idx {size_idx}): {e:?}; zero writes"
                );
                return refused();
            }
            if scan.chain.len() == 1 {
                info!(
                    "REBAR-PLACE: moving BAR1 {base_now:#x} -> {base:#x} for demand {demand:#x} \
                     (aligned hole inside the current window; no bridge writes)"
                );
            } else {
                info!(
                    "REBAR-PLACE: moving BAR1 {base_now:#x} -> {base:#x} for demand {demand:#x} \
                     (aligned hole inside the intersection of {} live chain windows; no bridge writes)",
                    scan.chain.len()
                );
            }
            let levels: Vec<BridgeSpec> = scan
                .chain
                .iter()
                .enumerate()
                .map(|(i, b)| BridgeSpec {
                    proto_idx: i,
                    loc: (b.seg, b.bus, b.dev, b.fun),
                    old: b.prefetch,
                    new: b.prefetch,
                    changed: false,
                })
                .collect();
            match begin_dance(gpu.pci, &protos, &levels, base, &[], &[]) {
                Err(DanceFail::ZeroWrite) => refused(),
                Err(DanceFail::RolledBack) => ArmResult {
                    outcome: Outcome::RolledBack,
                    pair: None,
                },
                Ok(saved) => {
                    if !witness(gpu, &protos, scan.chain.len(), base, demand, false, probe_bar0) {
                        rollback_after_commit(gpu.pci, &protos, &saved, false);
                        return ArmResult {
                            outcome: Outcome::RolledBack,
                            pair: None,
                        };
                    }
                    let pair_res = pair();
                    match pair_res {
                        Ok(()) => ArmResult {
                            outcome: Outcome::Placed {
                                base,
                                expanded: false,
                            },
                            pair: Some(Ok(())),
                        },
                        Err(e) => {
                            rollback_after_commit(gpu.pci, &protos, &saved, false);
                            ArmResult {
                                outcome: Outcome::RolledBack,
                                pair: Some(Err(e)),
                            }
                        }
                    }
                }
            }
        }
        Some(ChainPlacement::Expand(plan)) => {
            if plan.levels.len() != scan.chain.len() {
                info!(
                    "REBAR-PLACE: REFUSED - planner returned {} chain level(s) for {} live bridge(s) (invariant broken); zero writes",
                    plan.levels.len(),
                    scan.chain.len()
                );
                return refused();
            }
            // Build the per-level transaction descriptors; verify the
            // planner's old window equals the live scan snapshot.
            let mut levels: Vec<BridgeSpec> = Vec::with_capacity(plan.levels.len());
            for (i, (lp, b)) in plan.levels.iter().zip(scan.chain.iter()).enumerate() {
                if lp.old != b.prefetch {
                    info!(
                        "REBAR-PLACE: REFUSED - chain level {i} planner old {:?} != scan prefetch {:?}; zero writes",
                        lp.old, b.prefetch
                    );
                    return refused();
                }
                levels.push(BridgeSpec {
                    proto_idx: i,
                    loc: (b.seg, b.bus, b.dev, b.fun),
                    old: lp.old,
                    new: Some(lp.new),
                    changed: lp.old != Some(lp.new),
                });
            }
            if !levels.iter().any(|l| l.changed) {
                info!(
                    "REBAR-PLACE: REFUSED - planner expansion produced no changed bridge level (invariant broken); zero writes"
                );
                return refused();
            }
            if let Some(pool_crs) = crs_ceiling {
                let aperture_ok = Window::from_start_len(plan.base, demand)
                    .is_some_and(|a| pool_crs.contains_window(&a));
                // Changed/new windows must stay inside the evaluated _CRS
                // pool; unchanged chain windows were already live and are
                // not newly placed by this plan.
                let windows_ok = plan
                    .levels
                    .iter()
                    .filter(|l| l.old != Some(l.new))
                    .all(|l| pool_crs.contains_window(&l.new));
                if !aperture_ok || !windows_ok {
                    info!(
                        "REBAR-PLACE: REFUSED - planned aperture/window at base {:#x} demand \
                         {demand:#x} is not contained in the evaluated _CRS pool {pool_crs:?} \
                         (confidence {:?}); zero writes",
                        plan.base, scan.crs_conf
                    );
                    return refused();
                }
            }
            if gcd_active {
                if let Some(gcd) = &gcd_target {
                    let aperture_ok = Window::from_start_len(plan.base, demand)
                        .is_some_and(|a| gcd.window.contains_window(&a));
                    let windows_ok = plan
                        .levels
                        .iter()
                        .filter(|l| l.old != Some(l.new))
                        .all(|l| {
                            gcd.window.contains_window(&l.new)
                                || (
                                    preserved_window == Some(l.new)
                                    && plan.reloc.is_empty()
                                    && l.old.is_some_and(|old| {
                                        l.new.contains_window(&old)
                                            && l.new.end == old.end
                                            && l.new.start < old.start
                                            && Window::new(
                                                l.new.start,
                                                old.start - 1,
                                            ).is_some_and(|added| {
                                                gcd.window.contains_window(&added)
                                            })
                                    })
                                )
                        });
                    if !aperture_ok || !windows_ok {
                        info!(
                            "REBAR-PLACE: REFUSED - planned aperture/window at base {:#x} demand \
                             {demand:#x} is not contained in the GCD free MMIO target {:?} \
                             (confidence High, source {}); zero writes",
                            plan.base, gcd.window, gcd.source
                        );
                        return refused();
                    }
                }
            }
            if let Err(e) = crate::tx::precheck_rebar_target(gpu.pci, plan.base, size_idx as u32) {
                info!(
                    "REBAR-PLACE: REFUSED - pair guard precheck failed for planned base \
                     {:#x} (size_idx {size_idx}): {e:?}; zero writes",
                    plan.base
                );
                return refused();
            }

            // Resolve the planner's relocation set against the live BAR
            // entries and append their function protocols to the table.
            let gpu_loc = (g.seg, g.bus, g.dev, g.fun);
            let mut sibs: Vec<SibSpec> = Vec::new();
            let mut seen_fns: Vec<(usize, usize, usize, usize)> = Vec::new();
            for (old, new_base) in &plan.reloc {
                let Some(b) = scan.behind_bars.iter().find(|b| b.win == *old) else {
                    info!(
                        "REBAR-PLACE: REFUSED - reloc entry [{:#x},{:#x}] has no endpoint \
                         BAR provenance (a bridge window behind the parent?); zero writes",
                        old.start, old.end
                    );
                    return refused();
                };
                if !bar_base_fits_width(b.g64, *new_base) {
                    info!(
                        "REBAR-PLACE: REFUSED - 32-bit sibling BAR at cfg {:#x} ({:04x}:{:02x}:{:02x}.{}) \
                         cannot hold relocation base {:#x} (above 32-bit); zero writes",
                        b.off_lo, b.seg, b.bus, b.dev, b.fun, new_base
                    );
                    return refused();
                }
                let Some(p) = open_proto(b.handle) else {
                    info!(
                        "REBAR-PLACE: REFUSED - cannot open the PciIo for the reloc entry \
                         [{:#x},{:#x}] ({:04x}:{:02x}:{:02x}.{}); zero writes",
                        old.start, old.end, b.seg, b.bus, b.dev, b.fun
                    );
                    return refused();
                };
                protos.push(p);
                let loc = (b.seg, b.bus, b.dev, b.fun);
                let first = !seen_fns.contains(&loc);
                if first {
                    seen_fns.push(loc);
                }
                sibs.push(SibSpec {
                    proto_idx: protos.len() - 1,
                    off_lo: b.off_lo,
                    g64: b.g64,
                    new_base: *new_base,
                    old: *old,
                    // owns_cmd: the first spec of each NON-target function
                    // (the target function's command is the GPU command,
                    // saved once).
                    owns_cmd: first && loc != gpu_loc,
                });
            }

            if levels.len() == 1 {
                let w = plan.levels[0].new;
                info!(
                    "REBAR-PLACE: expanding parent pf [{:?}] -> [{:#x},{:#x}], moving BAR1 {base_now:#x} -> {:#x} for demand {demand:#x}, relocating {} sibling BAR(s){}",
                    pool,
                    w.start,
                    w.end,
                    plan.base,
                    sibs.len(),
                    sibs.iter().map(|s| alloc::format!(" {:#x}->{:#x}", s.old.start, s.new_base)).collect::<alloc::string::String>()
                );
            } else {
                info!(
                    "REBAR-PLACE: expanding bridge chain ({} level(s)), moving BAR1 {base_now:#x} -> {:#x} for demand {demand:#x}, relocating {} sibling BAR(s){}",
                    levels.len(),
                    plan.base,
                    sibs.len(),
                    sibs.iter().map(|s| alloc::format!(" {:#x}->{:#x}", s.old.start, s.new_base)).collect::<alloc::string::String>()
                );
                for (i, (lvl, lp)) in levels.iter().zip(plan.levels.iter()).enumerate() {
                    detail_log!(
                        "REBAR-PLACE: chain level {i} {:04x}:{:02x}:{:02x}.{} changed={} pf {:?} -> [{:#x},{:#x}]",
                        lvl.loc.0,
                        lvl.loc.1,
                        lvl.loc.2,
                        lvl.loc.3,
                        lvl.changed,
                        lp.old,
                        lp.new.start,
                        lp.new.end
                    );
                }
            }
            let bridges_changed = levels.iter().any(|l| l.changed);
            match begin_dance(gpu.pci, &protos, &levels, plan.base, &sibs, &reclaim_specs) {
                Err(DanceFail::ZeroWrite) => refused(),
                Err(DanceFail::RolledBack) => ArmResult {
                    outcome: Outcome::RolledBack,
                    pair: None,
                },
                Ok(saved) => {
                    if !witness(gpu, &protos, scan.chain.len(), plan.base, demand, true, probe_bar0) {
                        rollback_after_commit(gpu.pci, &protos, &saved, bridges_changed);
                        return ArmResult {
                            outcome: Outcome::RolledBack,
                            pair: None,
                        };
                    }
                    let pair_res = pair();
                    match pair_res {
                        Ok(()) => ArmResult {
                            outcome: Outcome::Placed {
                                base: plan.base,
                                expanded: true,
                            },
                            pair: Some(Ok(())),
                        },
                        Err(e) => {
                            rollback_after_commit(gpu.pci, &protos, &saved, bridges_changed);
                            ArmResult {
                                outcome: Outcome::RolledBack,
                                pair: Some(Err(e)),
                            }
                        }
                    }
                }
            }
        }
        None => {
            info!(
                "REBAR-PLACE: REFUSED - no legal placement for demand {demand:#x} (select \
                 {select_size:#x}, advertise top {adv_top_size:#x}; pool {:?}, ceiling {:?}); the \
                 unplaced pair would decode outside the parent window (#335 hard-hang shape) - \
                 zero XVE writes; power state untouched",
                pool, ceiling
            );
            log_refusal_diag(&scan, ceiling, demand);
            refused()
        }
    }
}

const CR4_LA57: u64 = 1 << 12;

fn read_cr3() -> u64 {
    let v: u64;
    // Safety: reads the current x86_64 CR3 (PML4 physical base + flags).
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) v, options(nostack, preserves_flags));
    }
    v
}

fn read_cr4() -> u64 {
    let v: u64;
    // Safety: reads the current x86_64 CR4 (LA57 lives at bit 12).
    unsafe {
        core::arch::asm!("mov {}, cr4", out(reg) v, options(nostack, preserves_flags));
    }
    v
}

/// Identity-map gate for the new BAR1 base: walk the live 4-level page
/// tables (LA57 off) with volatile entry reads before touching the base
/// itself. Uses CPU identity-mapped MMIO - the same mechanism that
/// actually exercises host decode - instead of PciIo: EDK2's per-BAR
/// PciIo path translates through the firmware-cached BAR base (stale
/// after a config-space BAR move), and the PciIo pass-through BAR is
/// rejected by `RootBridgeIoCheckParameter` wherever the new base lies
/// outside the firmware-allocated root-bridge apertures (Z170-A's
/// verified Stage B bench places BAR1 at 0x2000000000 while its EFI
/// root-bridge windows stop at 0x2fefffffff). Never reads `base`
/// itself; returns the refusal reason on any failure.
pub(crate) fn identity_mapped_writable(base: u64) -> Result<(), &'static str> {
    if base & 3 != 0 {
        return Err("address is not 4-byte aligned");
    }
    let cr4 = read_cr4();
    if cr4 & CR4_LA57 != 0 {
        return Err("CR4.LA57 set (5-level paging) - refusing 4-level walk");
    }
    let cr3 = read_cr3();
    // Page tables are in UEFI identity-mapped RAM; a volatile 64-bit read
    // of each entry by physical address is safe. Walking only reads
    // entries - `base` is not accessed unless the walk passes.
    let ok = reswin::witness::identity_mapped_writable_with(cr3, base, |entry| unsafe {
        core::ptr::read_volatile(entry as *const u64)
    });
    if ok {
        Ok(())
    } else {
        Err("page tables do not identity-map the base present+writable")
    }
}

fn witness_value(v: Option<u32>) -> alloc::string::String {
    match v {
        Some(x) => alloc::format!("{x:#010x}"),
        None => alloc::string::String::from("unreadable/rejected"),
    }
}

/// New-BAR1-address VRAM marker witness: save BAR1[0] at `base`, write a
/// marker, read back, restore the saved word and verify the restore. The
/// base is reached via CPU identity-mapped volatile accesses after the
/// page-table gate passes; if the gate fails the address is never
/// touched. Restore is ALWAYS attempted once the marker store was issued
/// (never leave the marker in VRAM on a handoff-able path). Returns false
/// with clear `REBAR-PLACE:` logs on any failure; the caller rolls back
/// the saved placement transaction and skips the pair.
pub(crate) fn witness_vram_marker(base: u64) -> bool {
    use reswin::witness::{judge, marker_for, Verdict};

    detail_log!("REBAR-PLACE: witness page-table gate begin base={base:#x}");
    if let Err(why) = identity_mapped_writable(base) {
        info!(
            "REBAR-PLACE: witness FAILED - new BAR1 base {base:#x} failed the identity-map \
             page-table check ({why}); no VRAM access attempted - rolling back the placement \
             transaction and skipping the pair"
        );
        return false;
    }
    detail_log!("REBAR-PLACE: witness page-table gate passed; direct MMIO read begin base={base:#x}");
    let saved = unsafe { core::ptr::read_volatile(base as *const u32) };
    info!(
        "REBAR-PLACE: witness BAR1[0] pre-state at new base {base:#x}: saved {saved:#010x} \
         (identity-mapped 4-level page tables, writable)"
    );
    let marker = marker_for(saved);
    unsafe {
        core::ptr::write_volatile(base as *mut u32, marker);
        // Serialize before the readback: x86 UC MMIO is strongly ordered,
        // but an explicit fence keeps the store/load pair unambiguous if a
        // platform mapped the window WB/WC (Stage C guards that case; for
        // Stage B's firmware-mapped window this is belt-and-braces).
        core::arch::asm!("mfence", options(nostack, preserves_flags));
    }
    let marker_readback = unsafe { core::ptr::read_volatile(base as *const u32) };
    // Unconditional restore, even if the marker readback differed.
    unsafe {
        core::ptr::write_volatile(base as *mut u32, saved);
        core::arch::asm!("mfence", options(nostack, preserves_flags));
    }
    let restored = unsafe { core::ptr::read_volatile(base as *const u32) };
    let verdict = judge(Some(saved), marker, Some(marker_readback), Some(restored));
    info!(
        "REBAR-PLACE: witness BAR1[0] at new base {base:#x}: saved {saved:#010x} marker \
         {marker:#010x} marker_readback {marker_readback:#010x} restored {restored:#010x} \
         verdict {verdict:?}"
    );
    match verdict {
        Verdict::Pass => {
            info!(
                "REBAR-PLACE: witness OK - new BAR1 base {base:#x} decoded marker {marker:#010x} \
                 and restored saved {saved:#010x} via identity-mapped MMIO"
            );
            true
        }
        // Unreachable here (all reads are volatile); handled for the pure verdict.
        Verdict::ReadFailed => false,
        Verdict::MarkerUninformative {
            saved: s,
            marker: m,
        } => {
            info!(
                "REBAR-PLACE: witness FAILED - marker {m:#010x} equals saved pre-state {s:#010x}; \
                 the readback cannot prove the store landed; rolling back the placement \
                 transaction and skipping the pair"
            );
            false
        }
        Verdict::MarkerMismatch {
            saved: s,
            marker: m,
            readback,
        } => {
            info!(
                "REBAR-PLACE: witness FAILED - marker {m:#010x} at new BAR1[0] {base:#x} read back \
                 {} (saved {s:#010x}); the new base is not decoding the host store (decode-dead \
                 or stale); saved value restored and verified - rolling back the placement \
                 transaction and skipping the pair",
                witness_value(readback),
            );
            false
        }
        Verdict::RestoreMismatch {
            saved: s,
            marker: m,
            marker_readback: mr,
            restored: r,
        } => {
            info!(
                "REBAR-PLACE: CRITICAL - witness restore MISMATCH at new BAR1[0] {base:#x}: saved \
                 {s:#010x} marker {m:#010x} marker_readback {} restored {} - the VRAM marker may \
                 remain in framebuffer memory; rolling back the placement transaction and \
                 skipping the pair (do not hand off; power off completely if this repeats)",
                witness_value(mr),
                witness_value(r),
            );
            false
        }
    }
}

/// Post-dance verification: MMIO witness through BAR0 (the chip identity
/// is the constitution's decode proof), the containment math re-read
/// from every live chain window (all levels contain the aperture and
/// each outer window contains its child window), the new-BAR1-address
/// VRAM marker witness (save/write/readback/restore/verify), and the
/// final log line the field reads. Returns false when the caller must
/// roll the saved placement transaction back and skip the pair.
fn witness(
    gpu: &crate::tx::TxGpu,
    protos: &[uefi::boot::ScopedProtocol<PciIo>],
    bridge_count: usize,
    base: u64,
    size: u64,
    expanded: bool,
    probe_bar0: bool,
) -> bool {
    detail_log!(
        "REBAR-PLACE: witness begin base={base:#x} size={size:#x} expanded={expanded} probe_bar0={probe_bar0}"
    );
    let mmio_ok = if probe_bar0 {
        let boot0 = gpu.read32(0);
        let ok = matches!(boot0, Ok(v) if v != 0xffff_ffff && v != 0);
        info!(
            "REBAR-PLACE: BAR0[0] read {:#010x} (PMC_BOOT_0 chip identity) - MMIO {}",
            boot0.unwrap_or(0xffff_ffff),
            if ok { "alive" } else { "NOT DECODING" }
        );
        ok
    } else {
        // Config-space route policy: do not touch BAR0 MMIO (the XVE page
        // is the reset-gated region); verify the function identity through
        // config space, which was already validated by ConfigAccess.
        let id = gpu.pci.config_read_u32(0);
        let ok = id & 0xffff == 0x10de && id != 0xffff_ffff;
        info!(
            "REBAR-PLACE: BAR0 identity probe skipped by route policy (config-space route); config VID/DID {id:#010x} {}",
            if ok { "valid NVIDIA function" } else { "INVALID" }
        );
        ok
    };
    if !mmio_ok {
        // BAR0 is untouched by the dance; a dead BAR0 here means the
        // platform moved under us. The caller rolls back the committed
        // placement transaction and skips the pair.
        info!(
            "REBAR-PLACE: witness FAILED - BAR0 MMIO not decoding; rolling back the placement \
             transaction and skipping the pair"
        );
        return false;
    }
    let mut live_windows: Vec<Option<Window>> = Vec::with_capacity(bridge_count);
    for idx in 0..bridge_count {
        let p = pci_at(protos, idx);
        live_windows.push(prefetch_window(
            p.config_read_u16(0x24),
            p.config_read_u16(0x26),
            p.config_read_u32(0x28),
            p.config_read_u32(0x2c),
        ));
    }
    let aperture = Window::from_start_len(base, size);
    let contained = aperture.is_some_and(|a| {
        live_windows
            .iter()
            .all(|w| w.is_some_and(|w| w.contains_window(&a)))
            && live_windows.windows(2).all(|pair| match (pair[0], pair[1]) {
                (Some(inner), Some(outer)) => outer.contains_window(&inner),
                _ => false,
            })
    });
    let live_desc = if live_windows.len() == 1 {
        alloc::format!("{:?}", live_windows[0])
    } else {
        alloc::format!("{:?}", live_windows)
    };
    info!(
        "REBAR-PLACE: placed base={base:#x} aperture={size:#x} live window={live_desc} \
         expanded={expanded} contained={contained} - the XVE pair may now select the size \
         without flooring out of the window",
    );
    if !contained {
        // Every register change was readback-verified; a false here means
        // the live window cannot cover the demand aperture the way the
        // plan said (planner/live disagreement). The caller rolls the
        // committed transaction back and refuses the pair.
        info!(
            "REBAR-PLACE: witness FAILED - live window does not contain the demand aperture \
             (planner/live disagreement); rolling back the placement transaction and skipping \
             the pair"
        );
        return false;
    }

    // The dance restores the saved GPU command as its last step, so MEM
    // decode is normally on here; verify explicitly (a disabled function
    // would reject BAR1 cycles and turn the marker into an all-ones read
    // that masks the real cause).
    let gpu_cmd = gpu.pci.config_read_u16(0x04);
    if gpu_cmd & 0x0002 == 0 {
        info!(
            "REBAR-PLACE: witness FAILED - GPU command {gpu_cmd:#06x} has MEM decode clear at \
             witness time; cannot probe new BAR1 base {base:#x}; rolling back the placement \
             transaction and skipping the pair"
        );
        return false;
    }
    let live_lo = gpu.pci.config_read_u32(0x14);
    let live_hi = gpu.pci.config_read_u32(0x18);
    let live_base = (u64::from(live_hi) << 32) | u64::from(live_lo & 0xffff_fff0);
    if live_base != base {
        info!(
            "REBAR-PLACE: witness FAILED - live BAR1 config base {live_base:#x} \
             (cfg 0x14={live_lo:#010x} 0x18={live_hi:#010x}) differs from planned base \
             {base:#x}; rolling back the placement transaction and skipping the pair"
        );
        return false;
    }
    // Config-space readback is green at this point, but it only proves the
    // registers landed - not that the host root complex decodes the new
    // BAR1 window (the 96G pin hang shape). Probe the new base with the
    // VRAM marker protocol before the pair is allowed to run.
    detail_log!("REBAR-PLACE: witness VRAM marker begin base={base:#x}");
    if !witness_vram_marker(base) {
        return false;
    }
    true
}
