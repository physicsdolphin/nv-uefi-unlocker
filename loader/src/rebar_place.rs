//! Stage B placement executor (`rebar_place` / `rebar_expand` /
//! `rebar_place_at`, docs/platform-window-preflight.md §8).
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
//! Multi-level chains: Move works against the intersection pool; Expand
//! is refused unless the immediate parent is the only bridge in the
//! chain (a root port) - growing a window under an unchanged grandparent
//! would just move the containment breach one level up.

use alloc::vec::Vec;
use log::info;
use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams};

use crate::pci::{FoundGpu, PciIo};
use reswin::bridge::{encode_prefetch_window, prefetch_window};
use reswin::map::Window;
use reswin::plan::{plan_placement, Placement};

/// Outcome of the placement arm; the caller decides what flows on.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Outcome {
    /// The current base already hosts the aperture: nothing was written,
    /// the plain pair is safe.
    InPlace,
    /// BAR1 was moved to `base`; `expanded` = the parent prefetchable
    /// window was reprogrammed around it (siblings relocated). All
    /// readbacks verified.
    Placed { base: u64, expanded: bool },
    /// Refused before any write; the reason is in the log. Zero config
    /// registers touched.
    Refused,
}

/// One sibling BAR the expansion relocates. `owns_cmd` marks the first
/// spec of each NON-target function: that function's command register
/// gets its own save/clear-MEM/restore in the dance (the target
/// function's register is handled once as the GPU command).
#[derive(Clone, Copy)]
struct SibSpec<'a> {
    pci: &'a PciIo,
    off_lo: u32,
    g64: bool,
    new_base: u64,
    old: Window,
    owns_cmd: bool,
}

/// Everything the dance must be able to put back, in save order.
struct Saved<'a> {
    gpu_cmd: u16,
    bar1_lo: u32,
    bar1_hi: u32,
    bridge_cmd: u16,
    /// dword @0x24: prefetchable base[15:0] | limit[15:0].
    pf_lo: u32,
    pf_base_hi: u32,
    pf_limit_hi: u32,
    /// (spec, saved BAR low dword, saved BAR high dword, saved command
    /// when `owns_cmd`).
    sib: Vec<(SibSpec<'a>, u32, u32, Option<u16>)>,
}

fn read_saved<'a>(gpu_pci: &PciIo, port: &PciIo, sibs: &[SibSpec<'a>]) -> Option<Saved<'a>> {
    let mut sib = Vec::new();
    for s in sibs {
        let lo = s.pci.config_read_u32(s.off_lo);
        let hi = if s.g64 {
            s.pci.config_read_u32(s.off_lo + 4)
        } else {
            0
        };
        let cmd = s.owns_cmd.then(|| s.pci.config_read_u16(0x04));
        sib.push((*s, lo, hi, cmd));
    }
    let s = Saved {
        gpu_cmd: gpu_pci.config_read_u16(0x04),
        bar1_lo: gpu_pci.config_read_u32(0x14),
        bar1_hi: gpu_pci.config_read_u32(0x18),
        bridge_cmd: port.config_read_u16(0x04),
        pf_lo: port.config_read_u32(0x24),
        pf_base_hi: port.config_read_u32(0x28),
        pf_limit_hi: port.config_read_u32(0x2c),
        sib,
    };
    // Save stability cross-read: the same value twice means the register
    // is not moving under us (a post-SBR settling artifact would fail
    // here, before anything is written).
    let stable = s.gpu_cmd == gpu_pci.config_read_u16(0x04)
        && s.bar1_lo == gpu_pci.config_read_u32(0x14)
        && s.bar1_hi == gpu_pci.config_read_u32(0x18)
        && s.pf_lo == port.config_read_u32(0x24)
        && s.pf_limit_hi == port.config_read_u32(0x2c)
        && s.sib.iter().all(|(sp, lo, hi, cmd)| {
            sp.pci.config_read_u32(sp.off_lo) == *lo
                && (!sp.g64 || sp.pci.config_read_u32(sp.off_lo + 4) == *hi)
                && cmd.is_none_or(|c| sp.pci.config_read_u16(0x04) == c)
        });
    Some(s).filter(|_| stable)
}

/// Roll back to `saved`; every restore readback-verified. Returns false
/// when the rollback itself could not be verified (the caller halts).
fn rollback(gpu_pci: &PciIo, port: &PciIo, saved: &Saved<'_>, window_written: bool) -> bool {
    info!(
        "REBAR-PLACE: rolling back (restore gpu cmd {:#06x}, BAR1 {:#010x}/{:#010x}, {} sibling(s), bridge cmd {:#06x}, pf {:#010x} hi {:#010x}/{:#010x})",
        saved.gpu_cmd, saved.bar1_lo, saved.bar1_hi, saved.sib.len(), saved.bridge_cmd,
        saved.pf_lo, saved.pf_base_hi, saved.pf_limit_hi
    );
    let mut ok = true;
    // Reverse order of the dance: bridge MSE off (nothing behind
    // forwards), window back, sibling BARs back, BAR1 back, commands
    // back (command-last on setup = command-first... here command-LAST
    // on undo, after the address space is whole again - the NvStrapsReBar
    // template).
    if window_written {
        port.cfg_write_u16(0x04, saved.bridge_cmd & !0x0002);
        port.cfg_write_u32(0x2c, 0);
        port.cfg_write_u32(0x24, saved.pf_lo);
        port.cfg_write_u32(0x28, saved.pf_base_hi);
        port.cfg_write_u32(0x2c, saved.pf_limit_hi);
        let rb = prefetch_window(
            port.config_read_u16(0x24),
            port.config_read_u16(0x26),
            port.config_read_u32(0x28),
            port.config_read_u32(0x2c),
        );
        let want = prefetch_window(
            (saved.pf_lo & 0xffff) as u16,
            (saved.pf_lo >> 16) as u16,
            saved.pf_base_hi,
            saved.pf_limit_hi,
        );
        let win_ok = rb == want;
        info!(
            "REBAR-PLACE: rollback window readback {:?} (want {:?}) {}",
            rb,
            want,
            if win_ok { "OK" } else { "MISMATCH" }
        );
        ok &= win_ok;
    }
    for (sp, lo, hi, _) in saved.sib.iter().rev() {
        if sp.g64 {
            sp.pci.cfg_write_u32(sp.off_lo + 4, *hi);
        }
        sp.pci.cfg_write_u32(sp.off_lo, *lo);
        let rb_lo = sp.pci.config_read_u32(sp.off_lo);
        let sib_ok = rb_lo == *lo;
        info!(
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
    info!(
        "REBAR-PLACE: rollback BAR1 readback {rb_lo:#010x}/{rb_hi:#010x} {}",
        if bar_ok { "OK" } else { "MISMATCH" }
    );
    ok &= bar_ok;
    for (sp, _, _, cmd) in saved.sib.iter().rev() {
        if let Some(c) = cmd {
            sp.pci.cfg_write_u16(0x04, *c);
            let rb = sp.pci.config_read_u16(0x04);
            let cmd_ok = rb & 0x0002 == c & 0x0002;
            info!(
                "REBAR-PLACE: rollback sibling-fn cmd at {:#x} readback {rb:#06x} {}",
                sp.off_lo,
                if cmd_ok { "OK" } else { "MISMATCH" }
            );
            ok &= cmd_ok;
        }
    }
    if window_written {
        port.cfg_write_u16(0x04, saved.bridge_cmd);
        let rb = port.config_read_u16(0x04);
        let cmd_ok = rb & 0x0002 == saved.bridge_cmd & 0x0002;
        info!(
            "REBAR-PLACE: rollback bridge cmd readback {rb:#06x} {}",
            if cmd_ok { "OK" } else { "MISMATCH" }
        );
        ok &= cmd_ok;
    }
    gpu_pci.cfg_write_u16(0x04, saved.gpu_cmd);
    let rb = gpu_pci.config_read_u16(0x04);
    let cmd_ok = rb & 0x0007 == saved.gpu_cmd & 0x0007;
    info!(
        "REBAR-PLACE: rollback gpu cmd readback {rb:#06x} {}",
        if cmd_ok { "OK" } else { "MISMATCH" }
    );
    ok &= cmd_ok;
    ok
}

/// Unrecoverable: a write landed and the rollback cannot be verified.
/// Halting beats handing Windows a half-programmed PCI tree (§8: 停机
/// 不进 Windows). Power off to recover.
fn halt_unrecoverable() -> ! {
    info!(
        "REBAR-PLACE: CRITICAL - rollback verification failed; halting without chain-load \
         (power off completely, boot normally without the stick; do NOT retry this session)"
    );
    crate::logging::finish();
    loop {
        boot::stall(core::time::Duration::from_millis(500));
    }
}

/// The dance: save -> decode off (GPU + each sibling function + bridge)
/// -> window rewrite (disable-first) -> sibling BARs -> BAR1 -> readbacks
/// -> decode back. Returns Ok(()) with every step verified, or Err(())
/// after a VERIFIED rollback (the caller proceeds with the refused
/// path).
fn dance(
    gpu_pci: &PciIo,
    port: &PciIo,
    base: u64,
    window: Option<Window>,
    sibs: &[SibSpec<'_>],
) -> Result<(), ()> {
    let Some(saved) = read_saved(gpu_pci, port, sibs) else {
        info!("REBAR-PLACE: REFUSED - config registers not stable on double read (post-SBR settling?); zero writes");
        return Err(());
    };
    info!(
        "REBAR-PLACE: saved gpu cmd {:#06x} BAR1 {:#010x}/{:#010x} {} sibling(s) bridge cmd {:#06x} pf {:#010x} hi {:#010x}/{:#010x}",
        saved.gpu_cmd, saved.bar1_lo, saved.bar1_hi, saved.sib.len(), saved.bridge_cmd,
        saved.pf_lo, saved.pf_base_hi, saved.pf_limit_hi
    );
    let fail = |stage: &str, window_written: bool| -> () {
        info!("REBAR-PLACE: FAILED at {stage} - rolling back every register");
        if !rollback(gpu_pci, port, &saved, window_written) {
            halt_unrecoverable();
        }
    };

    // 1. Target-function decode off (MEM|BME clear; config accesses stay
    //    available; covers BAR1 and any sibling BAR on the same fn).
    gpu_pci.cfg_write_u16(0x04, saved.gpu_cmd & !0x0006);
    let rb = gpu_pci.config_read_u16(0x04);
    let ok = rb & 0x0006 == 0;
    info!(
        "REBAR-PLACE: gpu cmd -> {:#06x} (readback {rb:#06x}) {}",
        saved.gpu_cmd & !0x0006,
        if ok { "OK" } else { "MISMATCH" }
    );
    if !ok {
        fail("gpu decode off", false);
        return Err(());
    }

    // 2. Each additional sibling function's MEM decode off (their BAR
    //    moves need the same quiesce; the bridge MSE clear below would
    //    block forwarding anyway, but the BAR write itself must not
    //    transiently decode through a live window).
    for (sp, _, _, cmd) in &saved.sib {
        if let Some(c) = cmd {
            sp.pci.cfg_write_u16(0x04, c & !0x0002);
            let rb = sp.pci.config_read_u16(0x04);
            let ok = rb & 0x0002 == 0;
            info!(
                "REBAR-PLACE: sibling-fn cmd at {:#x} -> {:#06x} (readback {rb:#06x}) {}",
                sp.off_lo,
                c & !0x0002,
                if ok { "OK" } else { "MISMATCH" }
            );
            if !ok {
                fail("sibling decode off", false);
                return Err(());
            }
        }
    }

    // 3. Parent window (expand tier only): disable-first write order -
    //    clear the limit-upper dword (decodes nothing), then base/limit
    //    low dword, base-upper, limit-upper.
    let mut window_written = false;
    if let Some(w) = window {
        port.cfg_write_u16(0x04, saved.bridge_cmd & !0x0002);
        let rb = port.config_read_u16(0x04);
        let ok = rb & 0x0002 == 0;
        info!(
            "REBAR-PLACE: bridge cmd -> {:#06x} (readback {rb:#06x}) {}",
            saved.bridge_cmd & !0x0002,
            if ok { "OK" } else { "MISMATCH" }
        );
        if !ok {
            // The MSE-off write may or may not have landed - roll the
            // bridge state back either way.
            fail("bridge MSE off", true);
            return Err(());
        }
        // From here the bridge state is dirty: every failure path must
        // restore cmd + window registers.
        window_written = true;
        let Some((base_lo, limit_lo, base_hi, limit_hi)) = encode_prefetch_window(w) else {
            // plan_placement only produces 1 MiB-granular windows; this
            // arm is unreachable for anything else.
            info!("REBAR-PLACE: REFUSED - window {w:#?} not 1MiB-granular (planner invariant broken); zero window writes");
            fail("window encode", true);
            return Err(());
        };
        port.cfg_write_u32(0x2c, 0);
        info!("REBAR-PLACE: pf limit-upper cleared (window disabled for the move)");
        port.cfg_write_u32(0x24, (u32::from(limit_lo) << 16) | u32::from(base_lo));
        port.cfg_write_u32(0x28, base_hi);
        port.cfg_write_u32(0x2c, limit_hi);
        let rb = prefetch_window(
            port.config_read_u16(0x24),
            port.config_read_u16(0x26),
            port.config_read_u32(0x28),
            port.config_read_u32(0x2c),
        );
        let ok = rb == Some(w);
        info!(
            "REBAR-PLACE: pf window wrote [{:#x},{:#x}] -> readback {:?} {}",
            w.start,
            w.end,
            rb,
            if ok { "OK" } else { "MISMATCH" }
        );
        if !ok {
            fail("window write", true);
            return Err(());
        }
        port.cfg_write_u16(0x04, saved.bridge_cmd);
        let rb = port.config_read_u16(0x04);
        let ok = rb & 0x0002 == saved.bridge_cmd & 0x0002;
        info!(
            "REBAR-PLACE: bridge cmd restored {:#06x} (readback {rb:#06x}) {}",
            saved.bridge_cmd,
            if ok { "OK" } else { "MISMATCH" }
        );
        if !ok {
            fail("bridge MSE restore", true);
            return Err(());
        }
    }

    // 4. Sibling BARs to their relocated bases (window live again, but
    //    each function's own MEM decode is still off).
    for (sp, lo, _, _) in &saved.sib {
        let flags = lo & 0xf;
        if sp.g64 {
            sp.pci.cfg_write_u32(sp.off_lo + 4, (sp.new_base >> 32) as u32);
        }
        sp.pci.cfg_write_u32(sp.off_lo, (sp.new_base as u32) | flags);
        let rb_lo = sp.pci.config_read_u32(sp.off_lo);
        let ok = rb_lo & 0xffff_fff0 == (sp.new_base as u32) & 0xffff_fff0;
        info!(
            "REBAR-PLACE: sibling BAR {:#x} [{:#x},{:#x}] -> {:#x} (readback {rb_lo:#010x}) {}",
            sp.off_lo,
            sp.old.start,
            sp.old.end,
            sp.new_base,
            if ok { "OK" } else { "MISMATCH" }
        );
        if !ok {
            fail("sibling BAR write", window_written);
            return Err(());
        }
    }

    // 5. BAR1 to the aligned base: high dword first (TOTORONG restore
    //    order), low dword keeps the saved type/flags nibble.
    let flags = saved.bar1_lo & 0xf;
    gpu_pci.cfg_write_u32(0x18, (base >> 32) as u32);
    gpu_pci.cfg_write_u32(0x14, (base as u32) | flags);
    let rb_lo = gpu_pci.config_read_u32(0x14);
    let rb_hi = gpu_pci.config_read_u32(0x18);
    let ok = rb_hi == (base >> 32) as u32 && rb_lo & 0xffff_fff0 == (base as u32) & 0xffff_fff0;
    info!(
        "REBAR-PLACE: BAR1 wrote {base:#x} (cfg 0x14={:#010x} 0x18={:#010x}, readback {rb_lo:#010x}/{rb_hi:#010x}) {}",
        (base as u32) | flags,
        (base >> 32) as u32,
        if ok { "OK" } else { "MISMATCH" }
    );
    if !ok {
        fail("BAR1 write", window_written);
        return Err(());
    }

    // 6. Decode back: sibling functions first, then the target.
    for (sp, _, _, cmd) in saved.sib.iter().rev() {
        if let Some(c) = cmd {
            sp.pci.cfg_write_u16(0x04, *c);
            let rb = sp.pci.config_read_u16(0x04);
            let ok = rb & 0x0002 == c & 0x0002;
            info!(
                "REBAR-PLACE: sibling-fn cmd at {:#x} restored {:#06x} (readback {rb:#06x}) {}",
                sp.off_lo,
                c,
                if ok { "OK" } else { "MISMATCH" }
            );
            if !ok {
                fail("sibling decode restore", window_written);
                return Err(());
            }
        }
    }
    gpu_pci.cfg_write_u16(0x04, saved.gpu_cmd);
    let rb = gpu_pci.config_read_u16(0x04);
    let ok = rb & 0x0007 == saved.gpu_cmd & 0x0007;
    info!(
        "REBAR-PLACE: gpu cmd restored {:#06x} (readback {rb:#06x}) {}",
        saved.gpu_cmd,
        if ok { "OK" } else { "MISMATCH" }
    );
    if !ok {
        fail("gpu decode restore", window_written);
        return Err(());
    }
    Ok(())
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

/// Run the Stage B placement for a `size_idx` target. `gpu` supplies the
/// MMIO witness path (BAR0); `g` identifies the card for the live scan.
pub(crate) fn run(gpu: &crate::tx::TxGpu, g: &FoundGpu, size_idx: u8) -> Outcome {
    let pinned = crate::config::rebar_place_at();
    let expand_armed = crate::config::rebar_expand() || pinned.is_some();
    let size = reswin::aperture_from_idx(size_idx);
    if size == 0 {
        info!("REBAR-PLACE: REFUSED - size_idx {size_idx} is not an aperture");
        return Outcome::Refused;
    }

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
    let Some(parent) = scan.chain.first().copied() else {
        info!(
            "REBAR-PLACE: REFUSED - no parent bridge in the live scan (topology changed inside \
             the claim window); zero writes"
        );
        return Outcome::Refused;
    };
    let Some(port) = open_proto(parent.handle) else {
        info!("REBAR-PLACE: REFUSED - cannot open the parent port PciIo; zero writes");
        return Outcome::Refused;
    };

    // The expansion ceiling: the operator-pinned pool first (field-proven
    // decode), else the EFI root-bridge descriptors / a High-confidence
    // _CRS pool. These are ALLOCATIONS, not capacity - using them only
    // ever under-expands, which is the safe direction.
    let ceiling: Option<Window> = if !expand_armed {
        None
    } else if let Some((b, l)) = pinned {
        let w = Window::from_start_len(b, l);
        info!("REBAR-PLACE: ceiling pinned by rebar_place_at = {w:?} (operator-asserted host decode; only pin pools proven with ssdiag --platform-window)");
        w
    } else {
        let mut best: Option<Window> = None;
        for p in &scan.host_pools {
            if best.is_none_or(|b| p.len() > b.len()) {
                best = Some(*p);
            }
        }
        if best.is_none() && scan.crs_conf == reswin::crs::Confidence::High {
            best = scan.crs_pool;
        }
        if let Some(b) = best {
            info!(
                "REBAR-PLACE: ceiling from EFI descriptors/_CRS = {b:?} (allocations, not capacity - expansion stays conservative)"
            );
        } else {
            info!("REBAR-PLACE: no expansion ceiling readable (rebar_place_at unset, EFI descriptors empty, _CRS not High) - expansion fail-closed, move-only");
        }
        best
    };

    info!(
        "REBAR-PLACE: planning size {:#x} at live base {base_now:#x} (len {len_now:#x}); pool {:?}; chain {} bridge(s); occupancy {} window(s); avoid {} window(s); behind-BARs {}",
        size,
        pool,
        scan.chain.len(),
        scan.used.len(),
        scan.avoid.len(),
        scan.behind_bars.len()
    );

    let placement = plan_placement(bar1, size, pool, &scan.used, ceiling, &scan.avoid);
    match placement {
        Some(Placement::InPlace) => {
            info!(
                "REBAR-PLACE: base {base_now:#x} already hosts {size:#x} aligned+contained - the plain pair is safe, nothing written"
            );
            Outcome::InPlace
        }
        Some(Placement::Move { base }) => {
            info!(
                "REBAR-PLACE: moving BAR1 {base_now:#x} -> {base:#x} (aligned hole inside the current window; no bridge writes)"
            );
            match dance(gpu.pci, &port, base, None, &[]) {
                Ok(()) => witness(gpu, &port, base, size, false),
                Err(()) => Outcome::Refused,
            }
        }
        Some(Placement::Expand(plan)) => {
            if scan.chain.len() != 1 {
                info!(
                    "REBAR-PLACE: REFUSED - expansion needs the parent to be the only bridge in \
                     the chain ({} levels; the grandparent would not cover the grown window); \
                     zero writes",
                    scan.chain.len()
                );
                return Outcome::Refused;
            }
            // Resolve the planner's relocation set against the live BAR
            // entries and open their functions. Protocols are opened
            // FIRST (the vec must not move under the borrowed specs).
            let gpu_loc = (g.seg, g.bus, g.dev, g.fun);
            let mut protos = Vec::new();
            let mut resolved: Vec<(usize, u32, bool, u64, Window)> = Vec::new();
            for (old, new_base) in &plan.reloc {
                let Some(b) = scan.behind_bars.iter().find(|b| b.win == *old) else {
                    info!(
                        "REBAR-PLACE: REFUSED - reloc entry [{:#x},{:#x}] has no endpoint \
                         BAR provenance (a bridge window behind the parent?); zero writes",
                        old.start, old.end
                    );
                    return Outcome::Refused;
                };
                let Some(p) = open_proto(b.handle) else {
                    info!(
                        "REBAR-PLACE: REFUSED - cannot open the PciIo for the reloc entry \
                         [{:#x},{:#x}] ({:#x}:{:02x}:{:02x}.{}); zero writes",
                        old.start, old.end, b.seg, b.bus, b.dev, b.fun
                    );
                    return Outcome::Refused;
                };
                protos.push(p);
                resolved.push((protos.len() - 1, b.off_lo, b.g64, *new_base, *old));
            }
            // owns_cmd: the first spec of each NON-target function (the
            // target function's command is the GPU command, saved once).
            let mut sibs: Vec<SibSpec<'_>> = Vec::new();
            let mut seen_fns: Vec<(usize, usize, usize, usize)> = Vec::new();
            let mut cmd_owner: Vec<bool> = Vec::new();
            for (old, _) in plan.reloc.iter() {
                let b = scan
                    .behind_bars
                    .iter()
                    .find(|b| b.win == *old)
                    .expect("resolved above");
                let loc = (b.seg, b.bus, b.dev, b.fun);
                let first = !seen_fns.contains(&loc);
                seen_fns.push(loc);
                cmd_owner.push(first && loc != gpu_loc);
            }
            for (i, (proto_idx, off_lo, g64, new_base, old)) in resolved.iter().enumerate() {
                sibs.push(SibSpec {
                    pci: &protos[*proto_idx],
                    off_lo: *off_lo,
                    g64: *g64,
                    new_base: *new_base,
                    old: *old,
                    owns_cmd: cmd_owner[i],
                });
            }
            info!(
                "REBAR-PLACE: expanding parent pf [{:?}] -> [{:#x},{:#x}], moving BAR1 {base_now:#x} -> {:#x}, relocating {} sibling BAR(s){}",
                pool,
                plan.window.start,
                plan.window.end,
                plan.base,
                sibs.len(),
                sibs.iter().map(|s| alloc::format!(" {:#x}->{:#x}", s.old.start, s.new_base)).collect::<alloc::string::String>()
            );
            match dance(gpu.pci, &port, plan.base, Some(plan.window), &sibs) {
                Ok(()) => witness(gpu, &port, plan.base, size, true),
                Err(()) => Outcome::Refused,
            }
        }
        None => {
            info!(
                "REBAR-PLACE: REFUSED - no legal placement for {size:#x} (pool {:?}, ceiling {:?}); \
                 the unplaced pair would decode outside the parent window (#335 hard-hang shape) \
                 - zero XVE writes; power state untouched",
                pool, ceiling
            );
            Outcome::Refused
        }
    }
}

/// Post-dance verification: MMIO witness through BAR0 (the chip identity
/// is the constitution's decode proof), the containment math re-read
/// from the live parent window, and the final log line the field reads.
fn witness(
    gpu: &crate::tx::TxGpu,
    port: &PciIo,
    base: u64,
    size: u64,
    expanded: bool,
) -> Outcome {
    let boot0 = gpu.read32(0);
    let mmio_ok = matches!(boot0, Ok(v) if v != 0xffff_ffff && v != 0);
    info!(
        "REBAR-PLACE: BAR0[0] read {:#010x} (PMC_BOOT_0 chip identity) - MMIO {}",
        boot0.unwrap_or(0xffff_ffff),
        if mmio_ok { "alive" } else { "NOT DECODING" }
    );
    if !mmio_ok {
        // BAR0 is untouched by the dance; a dead BAR0 here means the
        // platform moved under us. Nothing more to roll back (all
        // readbacks passed) - refuse the pair and let the handoff run on
        // the restored state.
        return Outcome::Refused;
    }
    let live_window = prefetch_window(
        port.config_read_u16(0x24),
        port.config_read_u16(0x26),
        port.config_read_u32(0x28),
        port.config_read_u32(0x2c),
    );
    let contained = Window::from_start_len(base, size)
        .is_some_and(|a| live_window.is_some_and(|w| w.contains_window(&a)));
    info!(
        "REBAR-PLACE: placed base={base:#x} aperture={size:#x} live window={live_window:?} \
         expanded={expanded} contained={contained} - the XVE pair may now select the size \
         without flooring out of the window",
    );
    if !contained {
        // Every register change was readback-verified; a false here means
        // the live window cannot cover the aperture the way the plan
        // said (planner/live disagreement). Refuse the pair rather than
        // argue with the hardware.
        info!(
            "REBAR-PLACE: REFUSED after placement - live window does not contain the aperture \
             (planner/live disagreement); zero XVE writes"
        );
        return Outcome::Refused;
    }
    Outcome::Placed { base, expanded }
}
