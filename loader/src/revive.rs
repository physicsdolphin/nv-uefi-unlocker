//! SLOT-REVIVE (marker-gated): revive a downstream slot that reads vendor
//! 0xffff at enumeration while the card itself is demonstrably alive -
//! issue #276: its own GOP drives the console, no ACPI resource gates the
//! rail, and Windows later trains it at a different bus number. The
//! host-reversible candidates all live on the ROOT PORT (a D3hot park, a
//! Link Control "Link Disable", a stuck L2/L3-Ready - a PME_Turn_Off
//! handshake whose power-removal step never came), so the ladder acts on
//! the port's own config space, never on the GPU: PMCSR -> D0, clear Link
//! Disable, then the Secondary Bus Reset hammer (which also clears Link
//! Disable and kicks the LTSSM out of a stuck L2/L3-Ready).
//!
//! Constitution mapping: zero GPU writes happen here (the first GPU touch
//! remains behind the confirm/transaction machinery); every lever is a
//! port-side config write verified by readback; a claimed recovery is only
//! believed after the dead function's vendor ID reads back clean; one
//! ladder pass per port, no loops (the "STOP/异常后同会话绝不重试" clause
//! does not bite - nothing failed ON the GPU yet - but the one-pass rule
//! still holds as deliberate design).
//!
//! An SBR resets the device: its config space goes to defaults, BARs are
//! unassigned, and this loader has no BAR re-assignment capability - so an
//! SBR revival deliberately SKIPS the transaction this boot (Windows
//! re-assigns and re-trains; the stick is re-run afterwards). A no-reset
//! revival (PMCSR/Link Disable) leaves the device untouched and the boot
//! continues normally with the revived card in the target list. Note the
//! asymmetry: on a live device (GPU-SBR bench experiment) the BARs can be
//! SAVED before the reset and restored after - on a slot that already
//! reads 0xffff there is no state to save, and the only future source is
//! the firmware's stale PciIo bookkeeping (GetBarAttributes).
//!
//! The console caveat: on a #276-shaped machine the console IS the card's
//! GOP - a lever that disturbs the display pipeline (the SBR) takes the
//! screen down mid-run; loader.log is the only readback from that point on,
//! and the warning line prints BEFORE the SBR while the console still lives.

use crate::pci::{self, FoundGpu, PciIo, ReviveLever};
use core::sync::atomic::{AtomicBool, Ordering};
use core::time::Duration;
use log::info;
use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams, SearchType};
use uefi::proto::console::gop::GraphicsOutput;
use uefi::{Handle, Identify};

/// Set when the revival ladder disconnected console GOP handles that
/// belonged to a dead slot it went on to revive. The transaction's detach
/// then finds no target-owned GOP and would skip the NATIVE-GOP rebuild
/// (issue #261 logic) - but the slot WAS the console owner and is alive
/// again post-revival, so the rebuild must run. Consumed by tx_detach.
static REVIVE_GOP_SEEN: AtomicBool = AtomicBool::new(false);

/// True when the revival arm disconnected a dead slot's console GOP this
/// boot (so the transaction's NATIVE-GOP rebuild must not be skipped).
pub(crate) fn revive_disconnected_gop() -> bool {
    REVIVE_GOP_SEEN.load(Ordering::Relaxed)
}

/// Identify a (possibly config-dead) device from its firmware-cached option
/// ROM: the shadow is host-side state captured at POST, so it survives the
/// device's config space going dead. Parses the first image's PCIR
/// structure (signature "PCIR" at the offset in the ROM header's 0x18
/// word; VendorID/DeviceID at +4/+6) and returns (vendor, device).
/// `None` = no shadowed ROM or the structure did not parse.
fn rom_identity(handle: Handle) -> Option<(u16, u16)> {
    // Safety: GetProtocol performs no driver binding (same as enumerate()).
    let Ok(g) = (unsafe {
        boot::open_protocol::<PciIo>(
            OpenProtocolParams { handle, agent: boot::image_handle(), controller: None },
            OpenProtocolAttributes::GetProtocol,
        )
    }) else {
        return None;
    };
    let rom = g.rom_image()?;
    if rom.len() < 0x1a || rom[0] != 0x55 || rom[1] != 0xAA {
        return None;
    }
    let pcir = u16::from_le_bytes([rom[0x18], rom[0x19]]) as usize;
    if pcir + 8 > rom.len() {
        return None;
    }
    if &rom[pcir..pcir + 4] != b"PCIR" {
        return None;
    }
    let vendor = u16::from_le_bytes([rom[pcir + 4], rom[pcir + 5]]);
    let device = u16::from_le_bytes([rom[pcir + 6], rom[pcir + 7]]);
    Some((vendor, device))
}

/// Marker-gated dead-slot revival. Returns the candidate list to use for
/// target selection: the input unchanged when the marker is absent or
/// nothing revived, a fresh [`pci::enumerate`] when a no-reset revival
/// brought a card back, and that list minus the SBR-reset slots otherwise
/// (their config space was reset - the transaction is skipped this boot).
pub fn revive_dead_slots(gpus: &[FoundGpu]) -> alloc::vec::Vec<FoundGpu> {
    let force_sbr = crate::tx::probe_file("\\tx-revive-force-sbr.txt");
    if !crate::tx::probe_file("\\tx-revive-dead-slot.txt") && !force_sbr {
        return gpus.to_vec();
    }
    info!(
        "SLOT-REVIVE: armed (\\tx-revive-dead-slot.txt or \\tx-revive-force-sbr.txt{}) - scanning for dead downstream slots",
        if force_sbr { ", FORCE-SBR override on" } else { "" }
    );
    let handles = match boot::locate_handle_buffer(SearchType::ByProtocol(&PciIo::GUID)) {
        Ok(h) => h,
        Err(e) => {
            info!("SLOT-REVIVE: locate_handle_buffer failed: {:?}", e.status());
            return gpus.to_vec();
        }
    };

    struct DeadFn {
        handle: Handle,
        loc: (usize, usize, usize, usize),
    }
    struct Port {
        handle: Handle,
        loc: (usize, usize, usize, usize),
        sec: u8,
        sub: u8,
        /// Firmware device path of the port (for numbering-independent
        /// parent matching — the #276 renumbering family zeroes the port's
        /// bus registers, so bus-range containment cannot find the parent).
        path: Option<alloc::vec::Vec<u8>>,
    }
    let mut dead: alloc::vec::Vec<DeadFn> = alloc::vec::Vec::new();
    let mut ports: alloc::vec::Vec<Port> = alloc::vec::Vec::new();
    for handle in handles.iter() {
        // Safety: GetProtocol performs no driver binding (same as enumerate()).
        let Ok(pci) = (unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams { handle: *handle, agent: boot::image_handle(), controller: None },
                OpenProtocolAttributes::GetProtocol,
            )
        }) else {
            continue;
        };
        let Some(loc) = pci.get_location() else { continue };
        let vendor = pci.config_read_u16(0x00);
        if vendor == 0xffff || vendor == 0x0000 {
            dead.push(DeadFn { handle: *handle, loc });
        } else if pci.config_read_u8(0x0e) & 0x7f == 0x01 {
            // Alive PCI-to-PCI bridge (header type 1, same filter as
            // log_dma_path/BridgeMaster).
            let buses = pci.config_read_u32(0x18);
            ports.push(Port {
                handle: *handle,
                loc,
                sec: ((buses >> 8) & 0xff) as u8,
                sub: ((buses >> 16) & 0xff) as u8,
                path: crate::tx_detach::device_path_bytes(*handle),
            });
        }
    }
    info!("SLOT-REVIVE: {} dead function(s), {} alive bridge(s)", dead.len(), ports.len());

    let mut sbr_slots: alloc::vec::Vec<(usize, usize, usize, usize)> = alloc::vec::Vec::new();
    let mut revived_no_reset = false;

    for d in dead.iter() {
        // Parent matching, numbering-independent first: the #276 family
        // ZEROES the port's bus registers (bench-confirmed in the field:
        // PEG port sec/sub read 0/0 while the dead function's handle was
        // created under bus 2), so bus-range containment cannot find the
        // parent. The firmware device path is stable - a port whose path
        // is a prefix of the dead function's path IS the parent, whatever
        // its current bus numbering says. Bus containment is the fallback
        // for handles without readable paths.
        let (p, _renumbered) = {
            let mut path_best: Option<(&Port, bool, usize)> = None;
            let mut bus_best: Option<&Port> = None;
            for p in ports.iter() {
                // Same segment only: bus numbers and device-path prefixes
                // are per-segment and can collide across host bridges.
                if p.loc.0 != d.loc.0 {
                    continue;
                }
                let path_match = match (&p.path, crate::tx_detach::device_path_bytes(d.handle)) {
                    (Some(pp), Some(dp)) => crate::tx_detach::path_belongs_to(pp, &dp),
                    _ => false,
                };
                let bus_match =
                    d.loc.1 >= p.sec as usize && d.loc.1 <= p.sub as usize;
                if path_match {
                    // Multi-hop topologies: both a root port and a deeper
                    // bridge can prefix the dead function's path. The
                    // IMMEDIATE parent is the longest matching path (same
                    // rule as gop_order::parent_pci_of); first-match would
                    // act on the outer ancestor instead.
                    let plen = p.path.as_ref().map(|v| v.len()).unwrap_or(0);
                    if path_best.is_none_or(|(_, _, best)| plen > best) {
                        path_best = Some((p, !bus_match, plen));
                    }
                }
                if bus_match {
                    // Nested bridge ranges: the deepest covering bridge has
                    // the highest secondary bus number.
                    let better = bus_best.is_none_or(|b| {
                        (p.sec, core::cmp::Reverse(p.sub))
                            > (b.sec, core::cmp::Reverse(b.sub))
                    });
                    if better {
                        bus_best = Some(p);
                    }
                }
            }
            match path_best
                .map(|(p, rev, _)| (p, rev))
                .or_else(|| bus_best.map(|p| (p, false)))
            {
                Some(pair) => pair,
                None => {
                    info!(
                        "SLOT-REVIVE: {:04x}:{:02x}:{:02x}.{} dead but no alive parent port (path or bus containment) - nothing to act on",
                        d.loc.0, d.loc.1, d.loc.2, d.loc.3
                    );
                    continue;
                }
            }
        };
        // Safety: GetProtocol performs no driver binding (same as enumerate()).
        let Ok(port) = (unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams { handle: p.handle, agent: boot::image_handle(), controller: None },
                OpenProtocolAttributes::GetProtocol,
            )
        }) else {
            continue;
        };
        let diag = pci::read_port_diag(&port);
        let mut st = pci::decode_port_state(
            diag.pmcsr,
            diag.lnkctl,
            diag.lnksta,
            diag.lnkcap,
            p.sec,
            Some(d.loc.1 as u8),
        );
        info!(
            "SLOT-REVIVE: {:04x}:{:02x}:{:02x}.{} dead under port {:04x}:{:02x}:{:02x}.{} (sec=0x{:02x} sub=0x{:02x}) - pmcsr={:?} lnkctl={:?} lnksta={:?} bcr={:?} | D{} ldis={} LA={} spd=x{} w=x{} lever={:?}",
            d.loc.0, d.loc.1, d.loc.2, d.loc.3,
            p.loc.0, p.loc.1, p.loc.2, p.loc.3, p.sec, p.sub,
            diag.pmcsr, diag.lnkctl, diag.lnksta, diag.bcr,
            st.d_state, st.link_disable as u8, st.link_active as u8, st.speed, st.width, st.lever,
        );
        // The N-card gate: identify the dead slot from its firmware-cached
        // option ROM (config space is dead; the ROM shadow is host-side POST
        // state and survives). The ladder only disconnects consoles and
        // resets slots it can name as ours - and the ROM identity doubles
        // as the device identity of a slot whose config cannot be read.
        match rom_identity(d.handle) {
            Some((v, dev)) => {
                info!(
                    "SLOT-REVIVE: dead slot ROM identity: vendor={v:#06x} device={dev:#06x}{}",
                    if v == crate::pci::NVIDIA_VENDOR_ID {
                        " (NVIDIA)"
                    } else {
                        " - NOT an NVIDIA card"
                    }
                );
                if v != crate::pci::NVIDIA_VENDOR_ID {
                    info!("SLOT-REVIVE: ladder declines - the dead slot is not ours to reset");
                    continue;
                }
            }
            None => {
                info!(
                    "SLOT-REVIVE: dead slot has no readable ROM identity - ladder declines (never reset an unidentifiable device)"
                );
                continue;
            }
        }
        if st.lever == ReviveLever::NoneHealthy {
            if force_sbr {
                info!(
                    "SLOT-REVIVE: FORCE-SBR: paradoxical port (port reads healthy, child reads 0xffff) - \\tx-revive-force-sbr.txt overrides the decline and forces the SBR lever"
                );
                st.lever = ReviveLever::SecondaryBusReset;
            } else {
                info!("SLOT-REVIVE: port looks healthy and the recorded bus matches - anomalous capture, no lever (\\tx-revive-force-sbr.txt overrides)");
                continue;
            }
        }
        if st.lever == ReviveLever::NoneRelocated {
            // The #276 family, upgraded from decline to action (field
            // round 2026-11-22: the PEG port read sec/sub = 0/0 with the
            // link trained Gen3 x16 - the firmware ZEROED the bus
            // registers as a config-isolation gate; the device itself was
            // never dead, its memory windows kept routing (the console
            // kept painting), and its config space content - BARs
            // included - survived intact behind the routing break).
            // Restore = write the dead function's recorded bus back into
            // the port's secondary/subordinate registers, readback, then
            // reprobe. No reset is needed if the device was only
            // routing-isolated; the SBR ladder below remains as the next
            // lever when the reprobe still reads 0xffff.
            info!(
                "SLOT-REVIVE: LINK IS UP and the port's current secondary bus (0x{:02x}) does not match the recorded location bus (0x{:02x}) - the config-isolation family (firmware zeroed/reassigned the port's bus routing; memory windows still route, which is why the console kept updating). Restoring the recorded bus numbering",
                p.sec, d.loc.1
            );
            let cur = port.config_read_u32(0x18);
            let want = (cur & 0x0000_00ff)
                | ((d.loc.1 as u32 & 0xff) << 8)
                | ((d.loc.1 as u32 & 0xff) << 16);
            port.cfg_write_u32(0x18, want);
            let rb = port.config_read_u32(0x18);
            info!(
                "SLOT-REVIVE: bus registers restored {cur:#010x} -> {want:#010x} (readback {rb:#010x}){}",
                if rb == want { "" } else { " MISMATCH" }
            );
            if rb != want {
                info!("SLOT-REVIVE: bus restore did not stick - falling to the lever ladder");
            } else {
                let vendor = open_dead_vendor(d.handle);
                if vendor != 0xffff && vendor != 0x0000 {
                    info!(
                        "SLOT-REVIVE: {:04x}:{:02x}:{:02x}.{} vendor reads {vendor:#06x} after the bus restore - the device was ROUTING-ISOLATED, never dead: its config space (BARs included) survived intact, no reset and no BAR restore needed. The slot stays in the candidate list and the transaction proceeds this boot.",
                        d.loc.0, d.loc.1, d.loc.2, d.loc.3, vendor = vendor
                    );
                    revived_no_reset = true;
                    continue;
                }
                info!(
                    "SLOT-REVIVE: still 0xffff after the bus restore - the device needs a reset too; falling to the lever ladder (levers now reachable: config TLPs route again)"
                );
                // Re-decode with the restored numbering so the ladder sees
                // the truthful port state (bus containment now holds).
                let diag = pci::read_port_diag(&port);
                st = pci::decode_port_state(
                    diag.pmcsr,
                    diag.lnkctl,
                    diag.lnksta,
                    diag.lnkcap,
                    ((diag.buses >> 8) & 0xff) as u8,
                    Some(d.loc.1 as u8),
                );
            }
        }

        // The escalation ladder. Each lever: act on the port, verify the
        // write by readback, wait, reprobe the dead function's vendor ID.
        let mut sbr = false;
        for _round in 0..3u8 {
            match st.lever {
                ReviveLever::PmcsrD0 => {
                    match port.pm_cap() {
                        Some(cap) => {
                            let ok = port.pmcsr_force_d0(cap);
                            info!("SLOT-REVIVE: lever 1 PMCSR->D0 (cap@{cap:#04x}) readback_verified={ok}");
                        }
                        None => info!("SLOT-REVIVE: lever 1 skipped - no PM capability on the port"),
                    }
                    boot::stall(Duration::from_millis(100));
                }
                ReviveLever::ClearLinkDisable => {
                    match port.pcie_cap() {
                        Some(cap) => {
                            let before = port.config_read_u16(cap as u32 + 0x10);
                            port.cfg_write_u16(cap as u32 + 0x10, before & !0x10);
                            let after = port.config_read_u16(cap as u32 + 0x10);
                            info!("SLOT-REVIVE: lever 2 Link Disable clear (lnkctl {before:#06x} -> {after:#06x})");
                        }
                        None => info!("SLOT-REVIVE: lever 2 skipped - no PCIe capability on the port"),
                    }
                    boot::stall(Duration::from_millis(100));
                }
                ReviveLever::SecondaryBusReset => {
                    sbr = true;
                    // GOP disconnect BEFORE the reset. Bench lesson
                    // (2026-11-22): an SBR on a card whose GOP is still
                    // bound soft-locks the machine - the GPU SBR runs only
                    // after the GOP is disconnected. A dead slot can still
                    // own the console (#276: its GOP drives the display
                    // while config reads 0xffff), and this slot is ours
                    // (the ROM gate passed), so its console must go first.
                    let owned: alloc::vec::Vec<Handle> =
                        match boot::locate_handle_buffer(SearchType::ByProtocol(
                            &GraphicsOutput::GUID,
                        )) {
                            Ok(h) => h
                                .iter()
                                .filter(|g| {
                                    crate::tx_detach::gop_belongs_to_target(**g, d.handle)
                                })
                                .copied()
                                .collect(),
                            Err(_) => alloc::vec::Vec::new(),
                        };
                    if !owned.is_empty() {
                        info!(
                            "SLOT-REVIVE: {} console GOP handle(s) belong to the dead slot - disconnecting before the reset (the console dies here; loader.log is the only readback this boot)",
                            owned.len()
                        );
                        crate::logging::mute_console();
                        for gop in owned.iter() {
                            let st = boot::disconnect_controller(*gop, None, None);
                            info!(
                                "SLOT-REVIVE: console GOP disconnect status {:?}",
                                st.map(|_| ())
                            );
                        }
                        REVIVE_GOP_SEEN.store(true, Ordering::Relaxed);
                    }
                    info!(
                        "SLOT-REVIVE: lever 3 SECONDARY BUS RESET - the transaction proceeds this boot only if the BAR bookkeeping restores (see below)"
                    );
                    if !sbr_cycle(&port) {
                        info!(
                            "SLOT-REVIVE: SBR BCR readback UNVERIFIED - excluding the slot from this boot's transaction and stopping the ladder for it"
                        );
                        sbr_slots.push(d.loc);
                        break;
                    }
                }
                ReviveLever::NoneHealthy | ReviveLever::NoneRelocated => break,
            }
            // Reprobe the dead function through its own handle: the vendor ID
            // is the only "it came back" evidence (readback is the only
            // success criterion).
            let vendor = open_dead_vendor(d.handle);
            if vendor != 0xffff && vendor != 0x0000 {
                info!(
                    "SLOT-REVIVE: {:04x}:{:02x}:{:02x}.{} vendor read back {:#06x} - slot is ALIVE{}",
                    d.loc.0,
                    d.loc.1,
                    d.loc.2,
                    d.loc.3,
                    vendor,
                    if sbr {
                        " (via SBR - its config space was reset, BARs unassigned)"
                    } else {
                        " (no reset - device state intact)"
                    },
                );
                if sbr {
                    // Upgrade attempt: the firmware's BAR bookkeeping
                    // (GetBarAttributes on this handle - host-side state
                    // built at POST enumeration, survives the device reset)
                    // may let us re-arm MMIO, which would keep a revived GPU
                    // candidate in this boot's transaction instead of the
                    // skip. Non-candidates (bridges, other functions) gain
                    // nothing but the evidence is free.
                    let bars_ok = restore_bars_from_bookkeeping(d.handle);
                    if bars_ok {
                        info!(
                            "SLOT-REVIVE: BARs restored from firmware bookkeeping - staying in the candidate list (transaction proceeds this boot)"
                        );
                        revived_no_reset = true;
                    } else {
                        sbr_slots.push(d.loc);
                        info!(
                            "SLOT-REVIVE: BAR bookkeeping unavailable or failed - excluding from this boot's transaction (chain-load Windows, re-run the stick afterwards)"
                        );
                    }
                } else {
                    revived_no_reset = true;
                }
                break;
            }
            let diag2 = pci::read_port_diag(&port);
            st = pci::decode_port_state(
                diag2.pmcsr,
                diag2.lnkctl,
                diag2.lnksta,
                diag2.lnkcap,
                p.sec,
                Some(d.loc.1 as u8),
            );
            info!(
                "SLOT-REVIVE: still 0xffff after this lever - next: {:?} (D{} ldis={} LA={})",
                st.lever, st.d_state, st.link_disable as u8, st.link_active as u8
            );
        }
    }

    if revived_no_reset || !sbr_slots.is_empty() {
        let mut out = pci::enumerate();
        if !sbr_slots.is_empty() {
            out.retain(|g| {
                !sbr_slots
                    .iter()
                    .any(|(s, b, dd, f)| g.seg == *s && g.bus == *b && g.dev == *dd && g.fun == *f)
            });
            info!(
                "SLOT-REVIVE: SBR-reset slot(s) excluded from this boot's transaction (their config space was reset and the loader does not re-assign BARs) - chain-loading Windows, which re-assigns and re-trains; re-run the stick afterwards"
            );
        }
        return out;
    }
    gpus.to_vec()
}

fn open_dead_vendor(handle: Handle) -> u16 {
    // Safety: GetProtocol performs no driver binding (same as enumerate()).
    match unsafe {
        boot::open_protocol::<PciIo>(
            OpenProtocolParams { handle, agent: boot::image_handle(), controller: None },
            OpenProtocolAttributes::GetProtocol,
        )
    } {
        Ok(pci) => pci.config_read_u16(0x00),
        Err(_) => 0xffff,
    }
}

/// Restore a revived device's BARs from the firmware's own bookkeeping
/// (GetBarAttributes on the handle - host-side state built at POST
/// enumeration, untouched by the device-side reset). Writes each returned
/// base address back into the device's config space with readback, then
/// arms command = IO|MEM|BME (the claim's own value). True only when at
/// least one BAR was restored with verified readbacks AND the command
/// stuck; false means no bookkeeping was available or nothing verified -
/// the caller keeps its skip-transaction behavior in that case.
fn restore_bars_from_bookkeeping(handle: Handle) -> bool {
    // Safety: GetProtocol performs no driver binding (same as enumerate()).
    let Ok(g) = (unsafe {
        boot::open_protocol::<PciIo>(
            OpenProtocolParams { handle, agent: boot::image_handle(), controller: None },
            OpenProtocolAttributes::GetProtocol,
        )
    }) else {
        info!("SLOT-REVIVE: BAR restore: open PciIo failed");
        return false;
    };
    let mut restored = 0usize;
    let mut cfg_off = 0x10u32; // config dword of the current logical BAR
    for i in 0u8..6 {
        let Some((res_type, base, len, gran)) = g.get_bar_attributes(i) else {
            let live = g.config_read_u32(cfg_off);
            let is_io = live & 1 == 1;
            let is_64 = !is_io && (live & 0x6) == 0x4;
            info!(
                "SLOT-REVIVE: BAR{i}: no bookkeeping at cfg {cfg_off:#x} (live={live:#010x}, {})",
                if is_64 { "64-bit slot" } else { "32-bit slot" }
            );
            cfg_off += if is_64 { 8 } else { 4 };
            continue;
        };
        if base == 0 {
            // Unassigned logical BAR still occupies its config dword(s).
            let live = g.config_read_u32(cfg_off);
            let is_io = res_type == 1 || live & 1 == 1;
            let is_64 = !is_io && (gran == 64 || (live & 0x6) == 0x4);
            cfg_off += if is_64 { 8 } else { 4 };
            continue;
        }
        let live = g.config_read_u32(cfg_off);
        let is_io = res_type == 1 || live & 1 == 1;
        // Preserve the hardwired type nibble where config still exposes it;
        // after an SBR the low type bits may be the only readable residue.
        let mut flags = live & 0xf;
        if is_io {
            flags = (flags & !0x3) | 0x1;
        } else {
            flags &= !0x1;
            if gran == 64 || (live & 0x6) == 0x4 {
                flags = (flags & !0x6) | 0x4;
            }
        }
        let is_64 = !is_io && (gran == 64 || (live & 0x6) == 0x4);
        let lo = (base as u32 & !0xf) | flags;
        if is_64 {
            let hi = (base >> 32) as u32;
            g.cfg_write_u32(cfg_off + 4, hi);
            let rb_hi = g.config_read_u32(cfg_off + 4);
            info!(
                "SLOT-REVIVE: BAR{i} upper half at cfg {:#x} wrote {hi:#010x} (readback {rb_hi:#010x}){}",
                cfg_off + 4,
                if rb_hi == hi { "" } else { " MISMATCH" }
            );
            if rb_hi != hi {
                return false;
            }
        }
        g.cfg_write_u32(cfg_off, lo);
        let rb = g.config_read_u32(cfg_off);
        // Compare the base bits and width/IO class, not the hardwired
        // prefetch/type nibble (writing bit3 is ignored by the device).
        let base_ok = (rb & 0xffff_fff0) == (base as u32 & 0xffff_fff0);
        let type_ok = if is_io { rb & 1 == 1 } else { rb & 1 == 0 };
        let ok = base_ok && type_ok;
        info!(
            "SLOT-REVIVE: BAR{i} restored at cfg {:#x} base={base:#x} len={len:#x} type={res_type} gran={gran} wrote={lo:#010x} (readback {rb:#010x}){}",
            cfg_off,
            if ok { "" } else { " MISMATCH" }
        );
        if !ok {
            return false;
        }
        restored += 1;
        cfg_off += if is_64 { 8 } else { 4 };
    }
    if restored == 0 {
        info!("SLOT-REVIVE: BAR restore: bookkeeping returned nothing usable");
        return false;
    }
    let cmd = g.config_read_u16(0x04);
    g.cfg_write_u16(0x04, cmd | 0x0007); // IO|MEM|BME - the claim's own value
    let cmd_rb = g.config_read_u16(0x04);
    info!("SLOT-REVIVE: command armed {:#06x} (readback {cmd_rb:#06x})", cmd | 0x0007);
    cmd_rb & 0x0007 == 0x0007 && restored > 0
}

/// One Secondary Bus Reset cycle on `port`: assert Bridge Control bit 6,
/// verify by readback, hold 100 ms, de-assert, wait 2 s for the retrain
/// (PCIe/CEM convention). The LTSSM restarts from Detect - which also
/// clears a Link Disable and kicks a stuck L2/L3-Ready.
fn sbr_cycle(port: &PciIo) -> bool {
    let before = port.config_read_u16(0x3e);
    port.cfg_write_u16(0x3e, before | 0x40);
    let mid = port.config_read_u16(0x3e);
    let asserted = mid != 0xffff && (mid & 0x40) != 0;
    info!(
        "SLOT-REVIVE: SBR assert bcr {before:#06x} -> {mid:#06x}{}",
        if asserted { "" } else { " READBACK MISMATCH (bit6 not set)" }
    );
    if asserted {
        boot::stall(Duration::from_millis(100));
    }
    port.cfg_write_u16(0x3e, before & !0x40);
    let after = port.config_read_u16(0x3e);
    let deasserted = after != 0xffff && (after & 0x40) == 0;
    info!(
        "SLOT-REVIVE: SBR de-assert bcr -> {after:#06x}{}; waiting 2 s for the link to retrain",
        if deasserted { "" } else { " READBACK MISMATCH (bit6 still set)" }
    );
    if asserted && deasserted {
        boot::stall(Duration::from_millis(2000));
    }
    asserted && deasserted
}

// ---------------------------------------------------------------------------
// #445 GPU-SBR post-reset grace + parent-port snapshot
// ---------------------------------------------------------------------------
//
// Issue #445 (RTX 2080 Ti 22G on Intel HM570 root port 8086:9a01): after
// SBR de-assert the GPU needed longer than the fixed 2 s settle before its
// vendor ID answered (the old code did one read at exactly +2 s and got
// 0xffff). The GPU-SBR path therefore polls the vendor ID every 100 ms over
// a 10 s grace window instead of assuming the port is dead at 2 s, and logs
// the parent-port state (including PCIe Slot registers) for every meaningful
// transition. The fixed 2 s `sbr_cycle` above remains untouched for
// SLOT-REVIVE's dead-slot ladder.
//
// Safety: polling only reads GPU config space and parent-port config space
// until the NVIDIA vendor ID is verified. The single parent-port write before
// verification is the #276-style bus-number fallback (config 0x18, readback
// verified); the single link action is one LnkCtl bit5 Link Retrain after the
// grace window expires with the link down. No GPU register is written before
// the vendor check passes; final failure returns SbrOutcome::Failed through
// the existing fail-closed branch (callers halt without chain-load).

/// #445 poll cadence after SBR de-assert.
const SBR_POLL_MS: u64 = 100;
/// #445 default post-SBR grace window (10 s).
const SBR_GRACE_MS: u64 = 10_000;
/// #445 bounded vendor/link re-poll window after the one-shot Link Retrain.
const SBR_RETRAIN_GRACE_MS: u64 = 2_000;
/// #445 bounded extension when the parent bus-number fallback is applied.
const SBR_BUS_RESTORE_GRACE_MS: u64 = 2_000;
/// Post-SBR internal boot settle. The vendor ID only proves PCIe/config-space
/// life; the GPU's own reboot after SBR still re-provisions WPR2/GFW. TU106
/// (2027-01-01) answered the vendor ID 100 ms after de-assert, but at the TX
/// claim ~330 ms later WPR2 still read up with GFW_BOOT=0x101, producing a
/// false EBUSY; once the boot settled (~1 s after de-assert, as after
/// native-GOP recovery) WPR2_HI was back to 0. Poll for that settled state
/// with a bounded timeout instead of a fixed sleep so slower machines are not
/// under-waited and normal machines do not pay the full old 2 s wait.
const SBR_SETTLE_POLL_MS: u64 = 100;
const SBR_SETTLE_TIMEOUT_MS: u64 = 10_000;
/// Do not accept a cold sample before this much time has passed since SBR
/// de-assert (the GPU's reboot may set WPR2 after an initially low read).
const SBR_SETTLE_MIN_MS: u64 = 500;
/// Require two consecutive cold samples 100 ms apart before declaring the
/// empty-window state stable.
const SBR_SETTLE_COLD_SAMPLES: u32 = 2;
/// #445 normal-mode heartbeat cadence (polls * 100 ms = 2 s). GPU-SBR lines
/// are flush markers, so flushing every poll would stretch the window on USB;
/// state transitions still log immediately and ultrafast skips heartbeats.
const SBR_HEARTBEAT_POLLS: u32 = 20;

fn opt_hex16(v: Option<u16>) -> alloc::string::String {
    match v {
        Some(x) => alloc::format!("0x{x:04x}"),
        None => alloc::string::String::from("none"),
    }
}

fn opt_hex32(v: Option<u32>) -> alloc::string::String {
    match v {
        Some(x) => alloc::format!("0x{x:08x}"),
        None => alloc::string::String::from("none"),
    }
}

/// Decode a parent-port snapshot for the #445 diagnostics. Keeps
/// `decode_port_state` semantics untouched (sim/src/port_diag.rs mirror).
fn decode_snapshot(diag: &pci::PortDiagRaw, gpu_bus: u8) -> pci::PortState {
    pci::decode_port_state(
        diag.pmcsr,
        diag.lnkctl,
        diag.lnksta,
        diag.lnkcap,
        ((diag.buses >> 8) & 0xff) as u8,
        Some(gpu_bus),
    )
}

/// #445 full parent-port snapshot line: buses raw + primary/sec/sub, PMCSR,
/// LnkCtl, LnkSta raw + decoded DLLLA (bit13 via decode_port_state / raw bit),
/// Link Training (bit11), speed, width, LnkCap, BCR, Slot Cap/Control/Status
/// when present. Every line is `GPU-SBR:`-prefixed for the log gate.
fn log_port_snapshot(prefix: &str, diag: &pci::PortDiagRaw, gpu_bus: u8) {
    let st = decode_snapshot(diag, gpu_bus);
    let dllla = diag.lnksta.map(|v| v & 0x2000 != 0).unwrap_or(false);
    let training = pci::link_training(diag.lnksta);
    let pri = diag.buses & 0xff;
    let sec = (diag.buses >> 8) & 0xff;
    let sub = (diag.buses >> 16) & 0xff;
    let cover = pci::bus_range_covers(diag.buses, gpu_bus);
    info!(
        "{prefix}: parent port buses={:#010x} pri=0x{:02x} sec=0x{:02x} sub=0x{:02x} gpu_bus=0x{gpu_bus:02x} cover={} pmcsr={} lnkctl={} lnksta={} (D{} ldis={} LA={} DLLLA={} LT={} spd=x{} w=x{}) lnkcap={} bcr={} slot_cap={} slot_ctl={} slot_sta={}",
        diag.buses,
        pri,
        sec,
        sub,
        cover,
        opt_hex16(diag.pmcsr),
        opt_hex16(diag.lnkctl),
        opt_hex16(diag.lnksta),
        st.d_state,
        st.link_disable as u8,
        st.link_active as u8,
        dllla as u8,
        training as u8,
        st.speed,
        st.width,
        opt_hex32(diag.lnkcap),
        opt_hex16(diag.bcr),
        opt_hex32(diag.slot_cap),
        opt_hex16(diag.slot_ctl),
        opt_hex16(diag.slot_sta),
    );
}

/// #445 GPU-SBR reset pulse: same assert -> 100 ms hold -> de-assert with
/// readback verification as `sbr_cycle`, but WITHOUT the fixed 2 s settle -
/// the GPU-SBR path polls the GPU vendor/port state instead (SLOT-REVIVE
/// keeps `sbr_cycle`'s 2 s ladder wait untouched).
fn sbr_gpu_pulse(port: &PciIo) -> bool {
    let before = port.config_read_u16(0x3e);
    port.cfg_write_u16(0x3e, before | 0x40);
    let mid = port.config_read_u16(0x3e);
    let asserted = mid != 0xffff && (mid & 0x40) != 0;
    info!(
        "GPU-SBR: SBR assert bcr {before:#06x} -> {mid:#06x}{}",
        if asserted { "" } else { " READBACK MISMATCH (bit6 not set)" }
    );
    if asserted {
        boot::stall(Duration::from_millis(100));
    }
    port.cfg_write_u16(0x3e, before & !0x40);
    let after = port.config_read_u16(0x3e);
    let deasserted = after != 0xffff && (after & 0x40) == 0;
    info!(
        "GPU-SBR: SBR de-assert bcr -> {after:#06x}{}",
        if deasserted { "" } else { " READBACK MISMATCH (bit6 still set)" }
    );
    asserted && deasserted
}

struct SbrPollResult {
    recovered: bool,
    vendor: u16,
    polls: u32,
    elapsed_ms: u64,
}

/// #445 post-SBR vendor/port poll loop. Every 100 ms: read the GPU vendor ID
/// (the only success criterion), snapshot the parent port, and apply the
/// bounded fallbacks:
/// - vendor still not NVIDIA + link verifiably up + parent sec/sub no longer
///   cover the recorded gpu_bus -> restore the recorded pre-SBR bus numbering
///   (config 0x18 only, readback verified; #276 routing-isolation pattern)
///   and extend the window once by `SBR_BUS_RESTORE_GRACE_MS`;
/// - otherwise keep polling until `window_ms` expires.
/// No GPU config writes happen here. Recovery/timeouts are logged with the
/// full parent-port snapshot; ultrafast logs transitions + failure but skips
/// heartbeats so the USB log does not flood.
#[allow(clippy::too_many_arguments)]
fn sbr_poll_vendor(
    gpu: &crate::tx::TxGpu,
    port: &PciIo,
    pre_buses: u32,
    gpu_bus: u8,
    window_ms: u64,
    phase: &str,
    bus_restore_attempted: &mut bool,
    sbr_t0: Option<u64>,
    prior_ms: u64,
) -> SbrPollResult {
    let phase_start = crate::timing::sample();
    let mut effective_window_ms = window_ms;
    let mut polls = 0u32;
    let mut last_sig: Option<(u32, Option<u16>, Option<u16>, bool, bool, u8, u8, bool)> = None;
    let mut first_poll = true;
    let (last_vendor, elapsed_ms) = loop {
        polls += 1;
        let vendor = gpu.pci.config_read_u16(0x00);
        let elapsed = crate::timing::elapsed_ms(phase_start)
            .unwrap_or((polls as u64).saturating_sub(1) * SBR_POLL_MS);
        let mut diag = pci::read_port_diag(port);
        if vendor == crate::pci::NVIDIA_VENDOR_ID {
            let total = crate::timing::elapsed_ms(sbr_t0)
                .unwrap_or(prior_ms.saturating_add(elapsed));
            info!(
                "GPU-SBR: post-SBR vendor recovered 0x10de after {total} ms ({phase}: {polls} poll(s), {elapsed} ms; poll cadence {SBR_POLL_MS} ms, window {effective_window_ms} ms)"
            );
            log_port_snapshot(
                &alloc::format!(
                    "GPU-SBR: post-SBR recovery snapshot ({phase}, poll {polls}, vendor 0x10de, latency {total} ms)"
                ),
                &diag,
                gpu_bus,
            );
            return SbrPollResult { recovered: true, vendor, polls, elapsed_ms: elapsed };
        }
        let st0 = decode_snapshot(&diag, gpu_bus);
        if !*bus_restore_attempted
            && diag.lnksta.is_some()
            && st0.link_active
            && !pci::bus_range_covers(diag.buses, gpu_bus)
        {
            *bus_restore_attempted = true;
            let cur = diag.buses;
            let want = pci::restore_bus_range(cur, pre_buses);
            info!(
                "GPU-SBR: post-SBR link is UP (LA=1) but parent buses {cur:#010x} (sec=0x{:02x} sub=0x{:02x}) no longer cover gpu_bus 0x{gpu_bus:02x} - restoring the pre-SBR recorded bus numbering (issue #445/#276 routing-isolation pattern; parent config only, no GPU writes)",
                (cur >> 8) & 0xff,
                (cur >> 16) & 0xff,
            );
            if want == cur {
                info!(
                    "GPU-SBR: bus restore no-op - recorded sec/sub already match current buses {cur:#010x}"
                );
            } else {
                port.cfg_write_u32(0x18, want);
                let rb = port.config_read_u32(0x18);
                let ok = rb == want;
                info!(
                    "GPU-SBR: parent bus registers restored {cur:#010x} -> {want:#010x} (readback {rb:#010x}){}",
                    if ok { "" } else { " MISMATCH" }
                );
                if ok {
                    let extended = elapsed.saturating_add(SBR_BUS_RESTORE_GRACE_MS);
                    if extended > effective_window_ms {
                        effective_window_ms = extended;
                        info!(
                            "GPU-SBR: bus restore verified - extending vendor re-poll window to {effective_window_ms} ms (+{SBR_BUS_RESTORE_GRACE_MS} ms bounded)"
                        );
                    }
                } else {
                    info!(
                        "GPU-SBR: bus restore readback MISMATCH - not retrying (parent config only; fail closed)"
                    );
                }
            }
            diag = pci::read_port_diag(port);
        }
        let st = decode_snapshot(&diag, gpu_bus);
        let training = pci::link_training(diag.lnksta);
        let sig = (
            diag.buses & 0x00ff_ff00,
            diag.lnkctl,
            diag.lnksta,
            st.link_active,
            training,
            st.speed,
            st.width,
            pci::bus_range_covers(diag.buses, gpu_bus),
        );
        let changed = last_sig.is_none_or(|prev| prev != sig);
        let heartbeat = !crate::ultrafast() && polls % SBR_HEARTBEAT_POLLS == 0;
        if first_poll {
            log_port_snapshot(
                &alloc::format!(
                    "GPU-SBR: post-SBR poll {polls} ({phase}, vendor {vendor:#06x}, {elapsed} ms)"
                ),
                &diag,
                gpu_bus,
            );
            first_poll = false;
        } else if changed {
            log_port_snapshot(
                &alloc::format!(
                    "GPU-SBR: post-SBR transition poll {polls} ({phase}, vendor {vendor:#06x}, {elapsed} ms)"
                ),
                &diag,
                gpu_bus,
            );
        } else if heartbeat {
            log_port_snapshot(
                &alloc::format!(
                    "GPU-SBR: post-SBR heartbeat poll {polls} ({phase}, vendor {vendor:#06x}, {elapsed} ms)"
                ),
                &diag,
                gpu_bus,
            );
        }
        last_sig = Some(sig);
        let max_polls = (effective_window_ms / SBR_POLL_MS) as u32 + 2;
        if elapsed >= effective_window_ms || polls >= max_polls {
            break (vendor, elapsed);
        }
        boot::stall(Duration::from_millis(SBR_POLL_MS));
    };
    SbrPollResult { recovered: false, vendor: last_vendor, polls, elapsed_ms }
}

/// #445 one-shot Link Retrain fallback: set LnkCtl bit 5 (Retrain Link) on
/// the parent port when the post-SBR grace window expires with the link
/// still down. Preserves every other LnkCtl bit and verifies conservatively
/// (bit 5 may read back set or self-clear; every other bit must match).
/// Logs before/after parent-port snapshots. Returns true only when the write
/// was actually issued (PCIe cap present + pre-write LnkCtl readable), so the
/// caller re-polls for a bounded window; retrains are never looped.
fn sbr_link_retrain_once(port: &PciIo, gpu_bus: u8) -> bool {
    let Some(cap) = port.pcie_cap() else {
        info!("GPU-SBR: Link Retrain skipped - parent port has no PCIe capability");
        return false;
    };
    let lnkctl_off = cap as u32 + 0x10;
    let before_ctl = port.config_read_u16(lnkctl_off);
    if before_ctl == 0xffff {
        info!(
            "GPU-SBR: Link Retrain REFUSED - LnkCtl at cap@{cap:#04x}+0x10 reads 0xffff (no verified value to preserve)"
        );
        return false;
    }
    log_port_snapshot(
        &alloc::format!(
            "GPU-SBR: pre-retrain snapshot (cap@{cap:#04x}, LnkCtl {before_ctl:#06x})"
        ),
        &pci::read_port_diag(port),
        gpu_bus,
    );
    let want = before_ctl | 0x0020;
    port.cfg_write_u16(lnkctl_off, want);
    let after_ctl = port.config_read_u16(lnkctl_off);
    let ok = after_ctl != 0xffff && (after_ctl & !0x0020) == (before_ctl & !0x0020);
    info!(
        "GPU-SBR: Link Retrain one-shot LnkCtl (cap@{cap:#04x}+0x10) {before_ctl:#06x} -> {after_ctl:#06x}{} (bit5 Retrain Link; no retrain loop)",
        if ok { "" } else { " MISMATCH" }
    );
    log_port_snapshot(
        &alloc::format!(
            "GPU-SBR: post-retrain snapshot (cap@{cap:#04x}, LnkCtl {after_ctl:#06x}, verify={ok})"
        ),
        &pci::read_port_diag(port),
        gpu_bus,
    );
    true
}

/// GPU-SBR (built into every rebar arm since 2026-11-25; the opt-in
/// `\tx-sbr-gpu.txt` arm retired with the merge): a forced Secondary Bus
/// Reset on the TARGET GPU's own parent port, executed INSIDE the
/// disciplined window - after detach+claim (no firmware drivers bound, the
/// console mirror is muted, the card is exclusively claimed) and before
/// anything touches the reset-gated XVE page.
///
/// The first attempt (bench 2026-11-22) ran PRE-transaction - firmware GOP
/// still bound, console still printing through the card - and soft-locked
/// the machine between "TX: BEGIN" and the next flush line (keyboard alive,
/// CAD rebootable, screen black; the transaction's first GPU write was
/// never reached, so the pre-flush forensics point at the firmware layer,
/// not at a GPU write). Pre-transaction position REMOVED: nothing else in
/// the codebase touches a card while firmware drivers are bound to it -
/// the DETACH-first discipline exists precisely because that state is
/// unexplored. The reset + config save/restore itself was proven sound in
/// that round: the card answered config after the reset, the BAR restore
/// read back clean, and BAR0 read the chip identity (MMIO alive) - the
/// wedge was in the firmware-driver layer, which is what this placement
/// avoids.
///
/// BAR restore comes from the claim's config baseline (captured while the
/// device was alive pre-claim) - the asymmetry recorded on the SBR-skip
/// still holds for DEAD slots: a #276-class slot that reads 0xffff has no
/// readable state, and its only future source is GetBarAttributes on the
/// stale handle (implemented in `restore_bars_from_bookkeeping`).
///
/// Outcome of the in-transaction GPU SBR. `Skipped` means no reset was
/// attempted (no parent bridge / topology unavailable - chain may
/// continue); `Verified` means reset + restore + MMIO sanity all read
/// back clean; `Failed` means the device was reset or the reset state
/// could not be verified and the caller must halt without handoff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SbrOutcome {
    Skipped,
    Verified,
    Failed,
}

pub fn sbr_gpu_in_transaction(gpu: &crate::tx::TxGpu, baseline: &[u32]) -> SbrOutcome {
    sbr_gpu_impl(gpu, baseline, false)
}

/// 40-series post-unlock SBR: same disciplined reset/restore as the
/// pre-TX ReBAR arm, but the FEAT/XVE/RECONFIG unlock is already written
/// and survives on the AON/PLM island. The caller MUST read the unlock
/// state back after this returns before writing the XVE pair.
pub fn sbr_gpu_after_unlock(gpu: &crate::tx::TxGpu, baseline: &[u32]) -> SbrOutcome {
    sbr_gpu_impl(gpu, baseline, true)
}

/// One sibling PCI function sharing the target GPU's `(seg, bus, dev)`
/// device. SBR resets every function on the secondary bus, not just the
/// target function: without a pre-SBR snapshot the sibling's BARs/ROM BAR/
/// COMMAND come back as zero (only the target is restored from the claim
/// baseline), and a later UEFI reconnect attempt binds a firmware driver
/// against an unassigned BAR - the #495 chain-reconnect freeze shape.
#[derive(Clone, Copy)]
struct SbrSibling {
    handle: Handle,
    loc: (usize, usize, usize, usize),
    class: u32,
    id: u32,
    cmd: u16,
    bars: [u32; 6],
    rom: u32,
}

/// Restore every sibling function's pre-SBR BARs, ROM BAR and COMMAND
/// after the target function has been restored. Every write is read back;
/// a mismatch returns false so `sbr_gpu_impl` fails closed before the
/// handoff. The sibling drivers remain disconnected here; the later
/// chain-load reconnect pass rebinds them against a valid config.
fn restore_sbr_siblings(siblings: &[SbrSibling]) -> bool {
    let mut all_ok = true;
    for s in siblings {
        let (hseg, hbus, hdev, hfun) = s.loc;
        // Safety: GetProtocol performs no driver binding.
        let Ok(pci) = (unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams { handle: s.handle, agent: boot::image_handle(), controller: None },
                OpenProtocolAttributes::GetProtocol,
            )
        }) else {
            info!(
                "GPU-SBR: sibling {:04x}:{:02x}:{:02x}.{} open failed after SBR - cannot restore \
                 pre-SBR BAR/ROM/COMMAND config",
                hseg, hbus, hdev, hfun
            );
            all_ok = false;
            continue;
        };
        if pci.get_location() != Some(s.loc) || pci.config_read_u32(0x00) != s.id {
            info!(
                "GPU-SBR: sibling {:04x}:{:02x}:{:02x}.{} identity/location changed after SBR \
                 (want id={:#010x}, got id={:#010x}, loc={:?}) - refusing to restore config",
                hseg, hbus, hdev, hfun, s.id, pci.config_read_u32(0x00), pci.get_location()
            );
            all_ok = false;
            continue;
        }
        let mut ok = true;
        for (i, &v) in s.bars.iter().enumerate() {
            let off = 0x10 + (i as u32) * 4;
            pci.cfg_write_u32(off, v);
            let rb = pci.config_read_u32(off);
            if rb != v {
                info!(
                    "GPU-SBR: sibling {:04x}:{:02x}:{:02x}.{} cfg[{off:#04x}] restore {v:#010x} \
                     readback {rb:#010x} MISMATCH",
                    hseg, hbus, hdev, hfun
                );
                ok = false;
            }
        }
        pci.cfg_write_u32(0x30, s.rom);
        let rom_rb = pci.config_read_u32(0x30);
        if rom_rb != s.rom {
            info!(
                "GPU-SBR: sibling {:04x}:{:02x}:{:02x}.{} ROM BAR restore {:#010x} readback \
                 {rom_rb:#010x} MISMATCH",
                hseg, hbus, hdev, hfun, s.rom
            );
            ok = false;
        }
        pci.cfg_write_u16(0x04, s.cmd);
        let cmd_rb = pci.config_read_u16(0x04);
        if cmd_rb != s.cmd {
            info!(
                "GPU-SBR: sibling {:04x}:{:02x}:{:02x}.{} command restore {:#06x} readback \
                 {cmd_rb:#06x} MISMATCH",
                hseg, hbus, hdev, hfun, s.cmd
            );
            ok = false;
        }
        if ok {
            info!(
                "GPU-SBR: sibling {:04x}:{:02x}:{:02x}.{} config restored (readback OK): cmd={:#06x} \
                 rom={:#010x} bars=[{:#010x},{:#010x},{:#010x},{:#010x},{:#010x},{:#010x}]",
                hseg, hbus, hdev, hfun, s.cmd, s.rom,
                s.bars[0], s.bars[1], s.bars[2], s.bars[3], s.bars[4], s.bars[5]
            );
        } else {
            all_ok = false;
        }
    }
    all_ok
}

fn sbr_gpu_impl(
    gpu: &crate::tx::TxGpu,
    baseline: &[u32],
    post_unlock: bool,
) -> SbrOutcome {
    if post_unlock {
        info!(
            "GPU-SBR: post-unlock 40-series ReBAR precondition - Secondary Bus Reset on this card's parent port (disciplined window: drivers detached, console muted, unlock already written; unlock-survival readback follows)"
        );
    } else {
        info!(
            "GPU-SBR: built-in rebar precondition - Secondary Bus Reset on this card's parent port (disciplined window: drivers detached, console muted, nothing unlocked)"
        );
    }
    let pre_wpr_lo = gpu.read32_raw(crate::tx::regs::WPR2_LO);
    let pre_wpr_hi = gpu.read32_raw(crate::tx::regs::WPR2_HI);
    let pre_gfw = gpu.read32_raw(crate::tx::regs::GFW_BOOT);
    info!(
        "GPU-SBR: pre-SBR GPU boot state WPR2 lo={pre_wpr_lo:#x} hi={pre_wpr_hi:#x} GFW_BOOT={pre_gfw:#x} (entry coldness check before our own SBR)"
    );
    // GetBarAttributes cross-check, taken while the device is alive: the
    // bookkeeping is host-side POST state, the claim baseline is the live
    // config. Element-wise agreement validates the bookkeeping as a BAR
    // source for the dead-slot restore path (the #276-class upgrade) - the
    // round that mattered, since a 0xffff slot cannot be read directly.
    // Note the bookkeeping is LOGICAL-BAR indexed: a 64-bit MEM pair is one
    // entry (gran=64) consuming two config dwords, and IO descriptors carry
    // no granularity (gran=0) - the config walk below mirrors both.
    {
        let mut cfg_entries: alloc::vec::Vec<(u64, u64)> = alloc::vec::Vec::new();
        let is_io = |v: u32| v & 0x1 == 0x1;
        let mut d = 4usize; // baseline dword 4 = config offset 0x10 (BAR0)
        while d <= 9 {
            let v = baseline[d];
            if v == 0 {
                d += 1;
                continue;
            }
            if v & 0x1 == 0x1 {
                cfg_entries.push(((v & 0xfffc) as u64, 0)); // IO: gran unset
                d += 1;
            } else if !is_io(v) && (v & 0x6) == 0x4 && d < 9 {
                // 64-bit MEM BAR: the type lives in bits[2:1] (10 = 64-bit),
                // NOT bit 1 - the first draft tested bit 1 and misread every
                // 64-bit prefetchable BAR (bits[2:1]=10, bit3=1) as 32-bit.
                // Field-caught in the bookkeeping cross-check (bench round:
                // BAR1/BAR2 gran=64 vs walk gran=32, bases matching).
                let hi = baseline[d + 1];
                cfg_entries.push((((hi as u64) << 32) | (v & 0xffff_fff0) as u64, 64));
                d += 2;
            } else {
                cfg_entries.push(((v & 0xffff_fff0) as u64, 32));
                d += 1;
            }
        }
        let mut bk_entries: alloc::vec::Vec<(u64, u64)> = alloc::vec::Vec::new();
        for i in 0..6u8 {
            if let Some((_, base, _len, gran)) = gpu.pci.get_bar_attributes(i) {
                if base != 0 {
                    bk_entries.push((base, gran));
                }
            }
        }
        if !crate::ultrafast() {
            info!(
                "GPU-SBR: bookkeeping cross-check - config {} logical BAR(s), bookkeeping {} entry(ies)",
                cfg_entries.len(),
                bk_entries.len()
            );
        }
        for (i, (cb, cg)) in cfg_entries.iter().enumerate() {
            match bk_entries.get(i) {
                Some((bb, bg)) => {
                    let ok = *bb == *cb && *bg == *cg;
                    if !crate::ultrafast() || !ok {
                        info!(
                            "GPU-SBR: bookkeeping BAR{i}: base={bb:#x} gran={bg} vs config base={cb:#x} gran={cg}{}",
                            if ok { " MATCH" } else { " MISMATCH" }
                        );
                    }
                }
                None => info!(
                    "GPU-SBR: bookkeeping BAR{i}: missing (config has base={cb:#x} gran={cg})"
                ),
            }
        }
        if !crate::ultrafast() {
            for (i, (bb, bg)) in bk_entries.iter().enumerate().skip(cfg_entries.len()) {
                info!("GPU-SBR: bookkeeping BAR{i}: extra entry base={bb:#x} gran={bg}");
            }
        }
    }
    // Location first (the card's PciIo is exclusively claimed here).
    let Some((seg, gpu_bus, gpu_dev, gpu_fun)) = gpu.pci.get_location() else {
        info!("GPU-SBR: card location unavailable - SBR skipped, chain continues");
        return SbrOutcome::Skipped;
    };
    // Find the parent port by secondary/subordinate containment (same walk
    // as BridgeMaster). All device-side access goes through `gpu`.
    let Ok(handles) = boot::locate_handle_buffer(SearchType::ByProtocol(&PciIo::GUID)) else {
        info!("GPU-SBR: locate_handle_buffer failed - SBR skipped, chain continues");
        return SbrOutcome::Skipped;
    };
    // Nested bridges can all cover the GPU bus; the IMMEDIATE parent is
    // the deepest one (highest secondary bus number, same selection rule
    // as platform::chain_for). First-match could pick an upstream root
    // complex whose reset does not reach the GPU port.
    let mut parent: Option<(Handle, usize, usize, u8)> = None;
    for handle in handles.iter() {
        // Safety: GetProtocol, same as enumerate().
        let Ok(p) = (unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams { handle: *handle, agent: boot::image_handle(), controller: None },
                OpenProtocolAttributes::GetProtocol,
            )
        }) else {
            continue;
        };
        if p.config_read_u16(0x00) == 0xffff || p.config_read_u8(0x0e) & 0x7f != 0x01 {
            continue;
        }
        let Some(loc) = p.get_location() else { continue };
        if loc.0 != seg {
            continue;
        }
        let buses = p.config_read_u32(0x18);
        let (sec, sub) = ((buses >> 8 & 0xff) as usize, (buses >> 16 & 0xff) as usize);
        if gpu_bus < sec || gpu_bus > sub {
            continue;
        }
        let better = parent.is_none_or(|(_, bsec, bsub, _)| {
            (sec, core::cmp::Reverse(sub)) > (bsec, core::cmp::Reverse(bsub))
        });
        if better {
            parent = Some((*handle, sec, sub, loc.1 as u8));
            info!(
                "GPU-SBR: parent port {:04x}:{:02x}:{:02x}.{} (sec=0x{sec:02x} sub=0x{sub:02x})",
                loc.0, loc.1, loc.2, loc.3
            );
        }
    }
    let Some((ph, _sec, _sub, _last_bus)) = parent else {
        info!("GPU-SBR: no parent bridge found - SBR skipped, chain continues");
        return SbrOutcome::Skipped;
    };
    // Open parent port BEFORE touching any sibling drivers so a skip/abort
    // on open failure leaves every sibling firmware driver untouched.
    // Safety: GetProtocol, same as enumerate().
    let Ok(port) = (unsafe {
        boot::open_protocol::<PciIo>(
            OpenProtocolParams { handle: ph, agent: boot::image_handle(), controller: None },
            OpenProtocolAttributes::GetProtocol,
        )
    }) else {
        info!("GPU-SBR: open parent port failed - SBR skipped, chain continues");
        return SbrOutcome::Skipped;
    };
    // Capture the pre-SBR parent-port snapshot unconditionally: #445 needs
    // the recorded bus-number dword for the post-SBR routing-isolation
    // fallback, and the failure summary prints the pre-SBR state even in
    // ultrafast mode.
    let pre_diag = pci::read_port_diag(&port);
    let pre_buses = pre_diag.buses;
    if !crate::ultrafast() {
        let st = pci::decode_port_state(
            pre_diag.pmcsr,
            pre_diag.lnkctl,
            pre_diag.lnksta,
            pre_diag.lnkcap,
            0,
            None,
        );
        info!(
            "GPU-SBR: pre-SBR port state - pmcsr={:?} lnkctl={:?} lnksta={:?} (D{} ldis={} LA={} spd=x{} w=x{})",
            pre_diag.pmcsr,
            pre_diag.lnkctl,
            pre_diag.lnksta,
            st.d_state,
            st.link_disable as u8,
            st.link_active as u8,
            st.speed,
            st.width,
        );
    }
    // Commit-point gate: snapshot + disconnect firmware drivers bound to
    // sibling PCI functions on the same multi-function GPU device
    // `(seg, gpu_bus, gpu_dev)` (e.g., Turing USB-C xHCI fn 2 `10de:1ad6`
    // owned by UEFI XhciDxe) right before `sbr_cycle(&port)` resets their
    // BARs/COMMAND; otherwise XhciDxe's ExitBootServices() callback hangs
    // polling a reset/unmapped BAR0 during OS bootloader handoff.
    //
    // The snapshot is taken BEFORE disconnect/SBR and restored after reset:
    // SBR resets every function on the bus, and only the target function
    // has the claim baseline restored. Leaving siblings at BAR/COMMAND=0
    // makes the later chain-load reconnect pass bind a driver against an
    // unassigned BAR (issue #495).
    //
    // Fail closed: require both a non-failing DisconnectController status
    // (SUCCESS or NOT_FOUND) AND positive detachment proof via a transient
    // Exclusive PciIo open probe. If any sibling driver remains bound, abort
    // SBR before resetting the bus.
    let target_loc = (seg, gpu_bus, gpu_dev, gpu_fun);
    let mut sbr_siblings: alloc::vec::Vec<SbrSibling> = alloc::vec::Vec::new();
    for handle in handles.iter() {
        // Safety: GetProtocol performs no driver binding (same as enumerate()).
        let Ok(pci) = (unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams { handle: *handle, agent: boot::image_handle(), controller: None },
                OpenProtocolAttributes::GetProtocol,
            )
        }) else {
            continue;
        };
        let Some(cand_loc) = pci.get_location() else {
            continue;
        };
        if !crate::pci_cap_core::is_sbr_sibling(target_loc, cand_loc) {
            continue;
        }
        let hdr = pci.config_read_u8(0x0e) & 0x7f;
        if hdr != 0 {
            info!(
                "GPU-SBR: REFUSED - sibling {:04x}:{:02x}:{:02x}.{} header type {hdr:#x} is not a \
                 normal endpoint; cannot snapshot/restore its BAR layout",
                cand_loc.0, cand_loc.1, cand_loc.2, cand_loc.3
            );
            return SbrOutcome::Failed;
        }
        let id = pci.config_read_u32(0x00);
        let class = pci.config_read_u32(0x08) >> 8;
        let cmd = pci.config_read_u16(0x04);
        let mut bars = [0u32; 6];
        for (i, slot) in bars.iter_mut().enumerate() {
            *slot = pci.config_read_u32(0x10 + (i as u32) * 4);
        }
        let rom = pci.config_read_u32(0x30);
        let sib = SbrSibling { handle: *handle, loc: cand_loc, class, id, cmd, bars, rom };
        info!(
            "GPU-SBR: pre-SBR sibling snapshot {:04x}:{:02x}:{:02x}.{} class={:#08x} \
             cmd={:#06x} rom={:#010x} bars=[{:#010x},{:#010x},{:#010x},{:#010x},{:#010x},{:#010x}]",
            sib.loc.0, sib.loc.1, sib.loc.2, sib.loc.3, sib.class, sib.cmd, sib.rom,
            sib.bars[0], sib.bars[1], sib.bars[2], sib.bars[3], sib.bars[4], sib.bars[5]
        );
        sbr_siblings.push(sib);
    }
    for sib in sbr_siblings.iter() {
        let (hseg, hbus, hdev, hfun) = sib.loc;
        let cls = sib.class;
        let cmd = sib.cmd;
        let st = boot::disconnect_controller(sib.handle, None, None);
        let dc_status = match &st {
            Ok(()) => crate::pci_cap_core::SiblingDisconnectStatus::Success,
            Err(e) if e.status() == uefi::Status::NOT_FOUND => {
                crate::pci_cap_core::SiblingDisconnectStatus::NotFound
            }
            Err(_) => crate::pci_cap_core::SiblingDisconnectStatus::Error,
        };
        let exclusive_probe = unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams {
                    handle: sib.handle,
                    agent: boot::image_handle(),
                    controller: None,
                },
                OpenProtocolAttributes::Exclusive,
            )
        };
        let exclusive_ok = exclusive_probe.is_ok();
        let exclusive_st = exclusive_probe.as_ref().map(|_| ()).map_err(|e| e.status());
        drop(exclusive_probe);
        info!(
            "GPU-SBR: pre-SBR sibling disconnect {:04x}:{:02x}:{:02x}.{} class={cls:#08x} pre_cmd={cmd:#06x} disconnect={:?} exclusive_probe={:?}",
            hseg,
            hbus,
            hdev,
            hfun,
            st.map(|_| ()),
            exclusive_st
        );
        if !crate::pci_cap_core::sbr_sibling_detached(dc_status, exclusive_ok) {
            info!(
                "GPU-SBR: REFUSED - sibling {:04x}:{:02x}:{:02x}.{} failed detachment verification \
                 (pre_cmd={cmd:#06x}, exclusive_ok={exclusive_ok}); aborting SBR before bus reset",
                hseg, hbus, hdev, hfun
            );
            return SbrOutcome::Failed;
        }
    }
    if !sbr_gpu_pulse(&port) {
        info!(
            "GPU-SBR: SBR BCR readback UNVERIFIED - aborting the chain (reset state uncertain, nothing written)"
        );
        return SbrOutcome::Failed;
    }
    // #445: replace the fixed 2 s settle + single vendor read with a polled
    // grace window. Latency starts at de-assert; every poll reads the GPU
    // vendor ID and the parent-port snapshot. No GPU config writes happen
    // until 0x10de is verified.
    let sbr_t0 = crate::timing::sample();
    let gpu_bus_u8 = gpu_bus as u8;
    let mut bus_restore_attempted = false;
    let grace = sbr_poll_vendor(
        gpu,
        &port,
        pre_buses,
        gpu_bus_u8,
        SBR_GRACE_MS,
        "grace",
        &mut bus_restore_attempted,
        sbr_t0,
        0,
    );
    let mut polls_total = grace.polls;
    let mut elapsed_total = grace.elapsed_ms;
    let mut final_vendor = grace.vendor;
    let mut vendor_recovered = grace.recovered;
    if !vendor_recovered {
        info!(
            "GPU-SBR: post-SBR grace window expired after {} ms / {} poll(s) (window {SBR_GRACE_MS} ms) - vendor still {:#06x} (issue #445)",
            grace.elapsed_ms, grace.polls, grace.vendor
        );
        let diag = pci::read_port_diag(&port);
        let st = decode_snapshot(&diag, gpu_bus_u8);
        let dllla = diag.lnksta.map(|v| v & 0x2000 != 0).unwrap_or(false);
        let training = pci::link_training(diag.lnksta);
        log_port_snapshot(
            &alloc::format!(
                "GPU-SBR: post-SBR grace-expiry snapshot (vendor {:#06x}, {} ms, {} poll(s))",
                grace.vendor,
                grace.elapsed_ms,
                grace.polls
            ),
            &diag,
            gpu_bus_u8,
        );
        if pci::link_needs_retrain(&st, diag.lnksta) {
            info!(
                "GPU-SBR: link still down after grace (LA={} DLLLA={} LT={} spd=x{} w=x{}) - attempting ONE Link Retrain (LnkCtl bit5) before final verdict",
                st.link_active as u8, dllla as u8, training as u8, st.speed, st.width
            );
            if sbr_link_retrain_once(&port, gpu_bus_u8) {
                let retrain = sbr_poll_vendor(
                    gpu,
                    &port,
                    pre_buses,
                    gpu_bus_u8,
                    SBR_RETRAIN_GRACE_MS,
                    "post-retrain",
                    &mut bus_restore_attempted,
                    sbr_t0,
                    grace.elapsed_ms,
                );
                polls_total += retrain.polls;
                elapsed_total += retrain.elapsed_ms;
                final_vendor = retrain.vendor;
                if retrain.recovered {
                    vendor_recovered = true;
                } else {
                    info!(
                        "GPU-SBR: post-retrain re-poll expired after {} ms / {} poll(s) (window {SBR_RETRAIN_GRACE_MS} ms) - vendor still {:#06x}",
                        retrain.elapsed_ms, retrain.polls, retrain.vendor
                    );
                }
            } else {
                info!(
                    "GPU-SBR: Link Retrain not issued - proceeding to the final failure snapshot"
                );
            }
        } else {
            info!(
                "GPU-SBR: grace expired with link active/not-training (LA=1 DLLLA={} LT={} spd=x{} w=x{}) - no Link Retrain fallback (parent config only; vendor never verified)",
                dllla as u8, training as u8, st.speed, st.width
            );
        }
    }
    if !vendor_recovered {
        let total_ms = crate::timing::elapsed_ms(sbr_t0).unwrap_or(elapsed_total);
        let final_diag = pci::read_port_diag(&port);
        log_port_snapshot(
            &alloc::format!(
                "GPU-SBR: final failure pre-SBR snapshot (recorded buses {pre_buses:#010x})"
            ),
            &pre_diag,
            gpu_bus_u8,
        );
        log_port_snapshot(
            &alloc::format!(
                "GPU-SBR: final failure post-SBR snapshot (vendor {final_vendor:#06x}, {polls_total} poll(s), {total_ms} ms)"
            ),
            &final_diag,
            gpu_bus_u8,
        );
        info!(
            "GPU-SBR: post-reset vendor read {final_vendor:#06x} (want 10de) after {total_ms} ms / {polls_total} poll(s) incl. grace/retrain - the device did not come back; aborting the chain (a reset device without verified life must not be transacted)"
        );
        return SbrOutcome::Failed;
    }
    let vendor_ms = crate::timing::elapsed_ms(sbr_t0).unwrap_or(elapsed_total);
    info!(
        "GPU-SBR: vendor read back 0x10de after {vendor_ms} ms - device is alive; restoring the claim-baseline config (post-SBR internal boot settle poll follows)"
    );
    // Restore BARs (baseline dwords 4..9 = offsets 0x10..0x24) + the ROM BAR
    // (baseline[12] = 0x30) + the command (baseline[1] = the claim's own
    // 0x0007). Every write readback-verified.
    for i in 4..10usize {
        let off = (i as u32) * 4;
        let v = baseline[i];
        gpu.pci.cfg_write_u32(off, v);
        let rb = gpu.pci.config_read_u32(off);
        if !crate::ultrafast() || rb != v {
            info!(
                "GPU-SBR: cfg[{off:#04x}] restored {v:#010x} (readback {rb:#010x}){}",
                if rb == v { "" } else { " MISMATCH" }
            );
        }
        if rb != v {
            return SbrOutcome::Failed;
        }
    }
    gpu.pci.cfg_write_u32(0x30, baseline[12]);
    let rom_rb = gpu.pci.config_read_u32(0x30);
    info!(
        "GPU-SBR: ROM BAR restored {:#010x} (readback {rom_rb:#010x}){}",
        baseline[12],
        if rom_rb == baseline[12] { "" } else { " MISMATCH" }
    );
    if rom_rb != baseline[12] {
        return SbrOutcome::Failed;
    }
    let want_cmd = baseline[1] as u16;
    gpu.pci.cfg_write_u16(0x04, want_cmd);
    let cmd_rb = gpu.pci.config_read_u16(0x04);
    info!(
        "GPU-SBR: command restored {want_cmd:#06x} (readback {cmd_rb:#06x}){}",
        if cmd_rb == want_cmd { "" } else { " MISMATCH" }
    );
    if cmd_rb != want_cmd {
        return SbrOutcome::Failed;
    }
    if !restore_sbr_siblings(&sbr_siblings) {
        info!(
            "GPU-SBR: sibling function config restore FAILED after SBR - aborting the chain \
             (do not hand a reset sibling with unassigned BARs to the reconnect pass)"
        );
        return SbrOutcome::Failed;
    }
    boot::stall(Duration::from_millis(100));
    // The MMIO proof: BAR0 offset 0 must read the chip identity.
    let boot0 = gpu.read32(0);
    let mmio_ok = matches!(boot0, Ok(v) if v != 0xffff_ffff && v != 0x0000_0000);
    info!(
        "GPU-SBR: BAR0[0] read {:#010x} (PMC_BOOT_0 chip identity) - MMIO {}",
        boot0.unwrap_or(0xffff_ffff),
        if mmio_ok { "alive" } else { "NOT DECODING" }
    );
    if mmio_ok {
        // Poll the GPU's own post-SBR reboot until the boot state is usable
        // for Stage B / the TX claim, with a bounded timeout for slow parts.
        let settle_start = crate::timing::sample();
        let mut polls = 0u32;
        let mut cold_streak = 0u32;
        let (mut last_lo, mut last_hi, mut last_gfw) = (0u32, 0u32, 0u32);
        let reason = loop {
            polls += 1;
            let wpr_lo = gpu.read32_raw(crate::tx::regs::WPR2_LO);
            let wpr_hi = gpu.read32_raw(crate::tx::regs::WPR2_HI);
            let gfw = gpu.read32_raw(crate::tx::regs::GFW_BOOT);
            let since_deassert = crate::timing::elapsed_ms(sbr_t0)
                .unwrap_or(elapsed_total + (polls as u64) * SBR_SETTLE_POLL_MS);
            let elapsed = crate::timing::elapsed_ms(settle_start)
                .unwrap_or((polls as u64).saturating_sub(1) * SBR_SETTLE_POLL_MS);
            let changed = (wpr_lo, wpr_hi, gfw) != (last_lo, last_hi, last_gfw);
            if polls == 1 || changed {
                info!(
                    "GPU-SBR: post-SBR settle poll {polls} (+{elapsed} ms; {since_deassert} ms since de-assert): WPR2 lo={wpr_lo:#x} hi={wpr_hi:#x} GFW_BOOT={gfw:#x}"
                );
            }
            last_lo = wpr_lo;
            last_hi = wpr_hi;
            last_gfw = gfw;
            if wpr_hi == 0 && since_deassert >= SBR_SETTLE_MIN_MS {
                cold_streak += 1;
            } else {
                cold_streak = 0;
            }
            if cold_streak >= SBR_SETTLE_COLD_SAMPLES {
                break "cold-empty-window";
            }
            if wpr_hi != 0 && gfw == crate::tx::regs::GFW_BOOT_COMPLETED {
                break "gfw-completed-firmware-window";
            }
            if elapsed >= SBR_SETTLE_TIMEOUT_MS {
                break "timeout";
            }
            boot::stall(Duration::from_millis(SBR_SETTLE_POLL_MS));
        };
        let since_deassert = crate::timing::elapsed_ms(sbr_t0).unwrap_or(elapsed_total);
        info!(
            "GPU-SBR: post-settle GPU boot state WPR2 lo={last_lo:#x} hi={last_hi:#x} GFW_BOOT={last_gfw:#x} after {polls} poll(s) ({reason}, {since_deassert} ms since de-assert)"
        );
        // Issue #518: on some platforms (e.g. X670E + RTX 2080) the first
        // active post-SBR link trains narrower (x16 -> x8) before GFW_BOOT
        // finishes settling. Issue at most ONE bounded Link Retrain after
        // settle, then re-verify both vendor ID and BAR0 MMIO fail-closed.
        let pre_st = decode_snapshot(&pre_diag, gpu_bus_u8);
        let post_settle_diag = pci::read_port_diag(&port);
        let post_settle_st = decode_snapshot(&post_settle_diag, gpu_bus_u8);
        if pci::link_width_downgraded(pre_st.width, &post_settle_st, post_settle_diag.lnksta) {
            info!(
                "GPU-SBR: post-settle link width downgraded x{} -> x{} (issue #518) - attempting ONE bounded Link Retrain (LnkCtl bit5)",
                pre_st.width, post_settle_st.width
            );
            log_port_snapshot(
                "GPU-SBR: pre-width-retrain snapshot",
                &post_settle_diag,
                gpu_bus_u8,
            );
            if sbr_link_retrain_once(&port, gpu_bus_u8) {
                let retrain_t0 = crate::timing::sample();
                let mut retrain_polls = 0u32;
                let max_polls = (SBR_RETRAIN_GRACE_MS / SBR_POLL_MS) as u32 + 2;
                let (d, s, vendor) = loop {
                    boot::stall(Duration::from_millis(SBR_POLL_MS));
                    retrain_polls += 1;
                    let d = pci::read_port_diag(&port);
                    let s = decode_snapshot(&d, gpu_bus_u8);
                    let lt = pci::link_training(d.lnksta);
                    let vendor = gpu.pci.config_read_u16(0x00);
                    let elapsed = crate::timing::elapsed_ms(retrain_t0)
                        .unwrap_or((retrain_polls as u64) * SBR_POLL_MS);
                    if (!lt && s.link_active && vendor == 0x10de)
                        || elapsed >= SBR_RETRAIN_GRACE_MS
                        || retrain_polls >= max_polls
                    {
                        break (d, s, vendor);
                    }
                };
                log_port_snapshot("GPU-SBR: post-width-retrain snapshot", &d, gpu_bus_u8);
                if vendor != 0x10de {
                    info!(
                        "GPU-SBR: post-width-retrain vendor read {vendor:#06x} (want 10de) - aborting fail-closed"
                    );
                    return SbrOutcome::Failed;
                }
                let boot0_after = gpu.read32(0);
                let mmio_after_ok =
                    matches!(boot0_after, Ok(v) if v != 0xffff_ffff && v != 0x0000_0000);
                if !mmio_after_ok {
                    info!(
                        "GPU-SBR: post-width-retrain BAR0[0] read {boot0_after:?} - MMIO NOT DECODING (or badf poison), aborting fail-closed"
                    );
                    return SbrOutcome::Failed;
                }
                let boot0_val = boot0_after.unwrap_or(0xffff_ffff);
                if s.width >= pre_st.width {
                    info!(
                        "GPU-SBR: post-width-retrain recovered link width x{} (pre-SBR x{}, spd=x{}, BAR0[0]={boot0_val:#010x})",
                        s.width, pre_st.width, s.speed
                    );
                } else {
                    let port_lnkctl2 = port.pcie_cap().map(|c| port.config_read_u16(c as u32 + 0x30));
                    let gpu_lnkctl2 = gpu
                        .pci
                        .pcie_cap()
                        .map(|c| gpu.pci.config_read_u16(c as u32 + 0x30));
                    let port_tls = port_lnkctl2.map(|v| v & 0xf);
                    let gpu_tls = gpu_lnkctl2.map(|v| v & 0xf);
                    info!(
                        "GPU-SBR: post-width-retrain link still x{} (pre-SBR x{}, spd=x{}, BAR0[0]={boot0_val:#010x}, port_lnkctl2={port_lnkctl2:#x?} tls={port_tls:?}, gpu_lnkctl2={gpu_lnkctl2:#x?} tls={gpu_tls:?}) - continuing safely (no retrain loop)",
                        s.width, pre_st.width, s.speed
                    );
                }
            }
        }
        SbrOutcome::Verified
    } else {
        SbrOutcome::Failed
    }
}

