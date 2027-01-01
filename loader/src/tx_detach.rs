//! TOTORONG-lineage staged driver detach + exclusive claim (msi_release.c
//! semantics): the transaction only works after ALL console and vendor
//! drivers are off the GPU and the PciIo is EXCLUSIVELY owned. Three stages
//! (console agents on GOP, then the vendor driver on PCI), each verified by
//! an open-protocol count delta; then exclusive claim + IO|MEM|BME enable +
//! config snapshot baseline. Reconnect is NOT performed: after FLR the
//! firmware BDS re-discovers the device (TOTORONG never reconnects either).
#![allow(dead_code)]

use alloc::vec;
use log::info;
use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams};
use uefi::proto::console::gop::GraphicsOutput;
use uefi::proto::device_path::DevicePath;
use uefi::proto::loaded_image::LoadedImage;
use uefi::{guid, Handle, Identify};

use crate::pci::PciIo;

fn open_count(handle: Handle) -> usize {
    match boot::protocols_per_handle(handle) {
        Ok(per) => per.iter().count(),
        Err(_) => 0,
    }
}

/// Raw device-path bytes of a handle (same technique as the chainload
/// self-volume fingerprint).
pub(crate) fn device_path_bytes(handle: Handle) -> Option<alloc::vec::Vec<u8>> {
    let dp = unsafe {
        boot::open_protocol::<DevicePath>(
            OpenProtocolParams { handle, agent: boot::image_handle(), controller: None },
            OpenProtocolAttributes::GetProtocol,
        )
    }
    .ok()?;
    Some(dp.as_bytes().to_vec())
}

/// Node-aligned device-path ownership: `child` belongs to `parent` when the
/// parent's node sequence (its END node excluded) appears byte-exact at the
/// same offsets in `child`.
///
/// The raw byte-prefix compare this replaces failed on every NVIDIA GOP so
/// far seen: the child path replaces the parent's trailing END node with
/// extra nodes (an AcpiAdr display node) before its own END, so the compare
/// tripped over the parent's END bytes and the target's own GOP read as
/// "foreign". Instances: the issue #14 flip board, the ASUS Z790 2803
/// report (stage 1 never ran there), and the TU106 1f07 regression log of
/// 2026-10-28 (GOP-TOPOLOGY: 36 B present, gone after the GPU PCI
/// disconnect, back after reconnect - the dGPU's own GOP, judged foreign).
/// Reference implementation + shape tests: sim/src/devpath.rs.
pub fn path_belongs_to(parent: &[u8], child: &[u8]) -> bool {
    // Byte offset where the parent's END node (type 0x7f) begins; a
    // malformed node (length < 4 or past the buffer) ends the walk.
    let mut body = 0usize;
    let mut nodes = 0usize;
    let mut i = 0usize;
    while i + 4 <= parent.len() {
        let len = u16::from_le_bytes([parent[i + 2], parent[i + 3]]) as usize;
        if len < 4 || i + len > parent.len() || parent[i] == 0x7f {
            break;
        }
        body = i + len;
        nodes += 1;
        i += len;
    }
    if nodes == 0 {
        return false;
    }
    child.len() >= body && child[..body] == parent[..body]
}

/// Strict byte length of a device path's complete nodes before its END
/// node; 0 for empty, END-only, missing-END or malformed paths.
/// Reference implementation + shape tests: sim/src/devpath.rs.
fn dp_body_len(path: &[u8]) -> usize {
    let mut i = 0usize;
    while i + 4 <= path.len() {
        let len = u16::from_le_bytes([path[i + 2], path[i + 3]]) as usize;
        if len < 4 || i + len > path.len() {
            return 0;
        }
        if path[i] == 0x7f {
            return i;
        }
        i += len;
    }
    0
}

/// Validate an END_ENTIRE node (type 0x7f, subtype 0xff, length 4) at `off`.
fn is_end_node_at(path: &[u8], off: usize) -> bool {
    off + 4 <= path.len()
        && path[off] == 0x7f
        && path[off + 1] == 0xff
        && u16::from_le_bytes([path[off + 2], path[off + 3]]) as usize == 4
}

/// Validate a RelativeOffsetRange node (media type 0x04 / subtype 0x08,
/// fixed length 24 bytes) at `off`.
fn relative_offset_node_at(path: &[u8], off: usize) -> bool {
    off + 24 <= path.len()
        && path[off] == 0x04
        && path[off + 1] == 0x08
        && u16::from_le_bytes([path[off + 2], path[off + 3]]) as usize == 24
}

/// `full` = a complete PCI device path's nodes + END, with the END replaced
/// by exactly one 24-byte RelativeOffsetRange node followed by END_ENTIRE.
/// PciBus uses this shape for an option-ROM image's LoadedImageDevicePath.
/// Reference implementation + shape tests: sim/src/devpath.rs.
pub fn rom_node_follows(pci_path: &[u8], full: &[u8]) -> bool {
    let body = dp_body_len(pci_path);
    body > 0
        && path_belongs_to(pci_path, full)
        && relative_offset_node_at(full, body)
        && full.len() == body + 24 + 4
        && is_end_node_at(full, body + 24)
}

/// Validate the `LoadedImage.file_path` fallback shape for an option-ROM
/// driver: exactly one 24-byte RelativeOffsetRange node followed by
/// END_ENTIRE. Reference implementation + shape tests: sim/src/devpath.rs.
pub fn rom_file_path_matches(file_path: &[u8]) -> bool {
    file_path.len() == 24 + 4
        && relative_offset_node_at(file_path, 0)
        && is_end_node_at(file_path, 24)
}

/// Does this GOP handle belong to the target GPU? The vendor GOP child
/// handle's device path extends the PCI device path, so a node-aligned
/// prefix match identifies ownership. A false "no" is safe: the stage-3
/// recursive disconnect tears the target's own stack regardless - the
/// check only decides whether we ALSO tear down other cards' GOPs.
pub(crate) fn gop_belongs_to_target(gop: Handle, pci_handle: Handle) -> bool {
    match (device_path_bytes(pci_handle), device_path_bytes(gop)) {
        (Some(p), Some(g)) => path_belongs_to(&p, &g),
        _ => false,
    }
}

/// EFI_OPEN_PROTOCOL_INFORMATION_ENTRY (UEFI spec 7.3).
#[repr(C)]
struct OpenInfo {
    agent: *mut core::ffi::c_void,
    controller: *mut core::ffi::c_void,
    attributes: u32,
    open_count: u32,
}

/// Read-only: log every open of `guid` on `handle` (agent, controller,
/// attributes) via OpenProtocolInformation. Attributes: 0x8 BY_CHILD,
/// 0x10 BY_DRIVER, 0x20 EXCLUSIVE. Maps which drivers sit on which display
/// handle before anything is disconnected.
fn log_openers(label: &str, handle: Handle, guid: &uefi::Guid) {
    let Some(st) = uefi::table::system_table_raw() else {
        return;
    };
    // Safety: boot services are live; the table pointer comes from the
    // firmware and the returned buffer is freed with FreePool below.
    unsafe {
        let bt = st.as_ref().boot_services;
        if bt.is_null() {
            return;
        }
        let mut buf: *mut OpenInfo = core::ptr::null_mut();
        let mut n: usize = 0;
        let s = ((*bt).open_protocol_information)(
            handle.as_ptr(),
            guid,
            (&mut buf as *mut *mut OpenInfo).cast(),
            &mut n,
        );
        if s != uefi::Status::SUCCESS || buf.is_null() {
            info!("DIAG {label}: {:?} OpenProtocolInformation {:?}", handle, s);
            return;
        }
        for i in 0..n {
            let e = &*buf.add(i);
            // Issue #107 logging ask: identify the DRIVING IMAGE behind each
            // opener (BiosVideo vs the vendor GOP driver build), not just the
            // opaque agent pointer. Image base+size is a stable per-build
            // fingerprint; a recursive ConnectController hang log then shows
            // exactly which display driver was being (re)selected.
            let image_note = match boot::open_protocol::<LoadedImage>(
                OpenProtocolParams {
                    handle: Handle::from_ptr(e.agent.cast()).unwrap_or(handle),
                    agent: boot::image_handle(),
                    controller: None,
                },
                OpenProtocolAttributes::GetProtocol,
            ) {
                Ok(li) => alloc::format!(" image={:p}+{:#x}", (li.info().0).cast::<u8>(), li.info().1),
                Err(_) => alloc::string::String::new(),
            };
            info!(
                "DIAG {label}: {:?} agent={:p} controller={:p} attr={:#x} count={}{}",
                handle, e.agent, e.controller, e.attributes, e.open_count, image_note
            );
        }
        if let Some(p) = core::ptr::NonNull::new(buf.cast::<u8>()) {
            let _ = boot::free_pool(p);
        }
    }
}

/// Spec GUIDs the inventory names by hand (no wrapper type in this uefi
/// crate for these). DriverBinding is the one that matters for the D#297
/// readout: every driver bound to the handle carries it, and it is the
/// binding a DisconnectController Stop() pass tears down.
const GUID_DRIVER_BINDING: uefi::Guid = guid!("ce345171-ba0b-11d2-8e4f-00a0c9697239");
const GUID_COMPONENT_NAME: uefi::Guid = guid!("107a772c-d5e1-11d4-9a46-0090273fc14d");
const GUID_COMPONENT_NAME2: uefi::Guid = guid!("6a7a5cff-e8d9-4f70-bada-75ab3025ce14");
const GUID_BUS_OVERRIDE: uefi::Guid = guid!("3bc1b285-8a15-4a3a-8ae8-a4ac028f685d");

/// Full reference-count inventory of a handle: every installed protocol
/// (named where known, GUID bytes otherwise) plus, for each, the
/// OpenProtocolInformation entries - agent/controller/attributes/count with
/// the agent resolved to its image base+size. This is the D#297 H-CM vs
/// H-Stop readout: the per-driver delta around a DisconnectController call
/// IS the Stop() casualty list, and the PRE dump is the binding state at
/// wedge time if the machine dies inside the call. Read-only by
/// construction.
pub fn log_handle_inventory(label: &str, handle: Handle) {
    let per = match boot::protocols_per_handle(handle) {
        Ok(per) => per,
        Err(e) => {
            info!("DIAG {label}: {handle:?} protocols_per_handle failed {e:?}");
            return;
        }
    };
    info!(
        "DIAG {label}: {handle:?} {} protocol(s) installed (reference-count inventory, read-only)",
        per.len()
    );
    for g in per.iter() {
        let guid: &uefi::Guid = g;
        let name = if *guid == PciIo::GUID {
            "PciIo"
        } else if *guid == GraphicsOutput::GUID {
            "GraphicsOutput"
        } else if *guid == <DevicePath as Identify>::GUID {
            "DevicePath"
        } else if *guid == <LoadedImage as Identify>::GUID {
            "LoadedImage"
        } else if *guid == GUID_DRIVER_BINDING {
            "DriverBinding"
        } else if *guid == GUID_COMPONENT_NAME {
            "ComponentName"
        } else if *guid == GUID_COMPONENT_NAME2 {
            "ComponentName2"
        } else if *guid == GUID_BUS_OVERRIDE {
            "BusSpecificDriverOverride"
        } else {
            ""
        };
        let shown = if name.is_empty() {
            alloc::format!("{guid}")
        } else {
            alloc::format!("{name} {guid}")
        };
        info!("DIAG {label}:   protocol {shown}");
        log_openers(&alloc::format!("{label}/openers"), handle, guid);
    }
}

/// Read-only display topology: every GOP handle with its device-path
/// length, target ownership and GOP openers, plus the PciIo openers on the
/// GPU. Pathless GOPs (firmware splitters / ConSplitter) are skipped by the
/// detach below; this records what stays alive on top of the target.
fn log_display_topology(pci_handle: Handle) {
    if crate::ultrafast() {
        info!("DIAG topology: ultrafast - skipped (opener/openers dumps are diagnostic-only)");
        return;
    }
    log_openers("PCIIO-OPENERS", pci_handle, &PciIo::GUID);
    let Ok(h) = boot::locate_handle_buffer(boot::SearchType::ByProtocol(&GraphicsOutput::GUID)) else {
        info!("DIAG GOP-TOPOLOGY: no GOP handles");
        return;
    };
    for i in 0..h.len() {
        let gop = h[i];
        info!(
            "DIAG GOP-TOPOLOGY: {:?} devpath_len={:?} on_target={} protocols={}",
            gop,
            device_path_bytes(gop).map(|b| b.len()),
            gop_belongs_to_target(gop, pci_handle),
            open_count(gop)
        );
        log_openers("GOP-OPENERS", gop, &GraphicsOutput::GUID);
    }
}

pub(crate) fn config_snapshot(pci: &PciIo) -> alloc::vec::Vec<u32> {
    let mut c = vec![0u32; 16];
    for (i, slot) in c.iter_mut().enumerate() {
        *slot = pci.config_read_u32((i * 4) as u32);
    }
    c
}

/// Entry power state, read before anything else touches the device.
pub struct PmEntry {
    pub cap: Option<u8>,
    /// PMCSR as found (before the D0 request).
    pub pmcsr: u16,
    /// Entry was NOT D0 - a sleep/resume or fast-startup handoff, not a POST.
    pub warm: bool,
}

/// Resume-entry preflight. A sleep/resume hands the dGPU over in D3hot: the
/// firmware did not POST it, the previous OS session's device context is
/// still in the function, and everything the transaction relies on (BAR
/// decode, claim guards, FLR) is only defined in D0. Read PMCSR first, say
/// so loudly, then bring the function to D0 with a verified readback.
/// (The \tx-require-d0.txt abort variant was retired 2026-11-25 - the loud
/// log line plus the forced, readback-verified D0 IS the field triage.)
pub fn pm_preflight(pci: &PciIo) -> Result<PmEntry, &'static str> {
    let Some(cap) = pci.pm_cap() else {
        info!("PM: no power-management capability - D-state not evaluable");
        return Ok(PmEntry { cap: None, pmcsr: 0, warm: false });
    };
    let before = pci.pmcsr(cap);
    let warm = before & 0x3 != 0;
    info!("PM: entry PMCSR={before:#06x} state=D{} (cap@{cap:#04x})", before & 0x3);
    if warm {
        info!("PM: WARM ENTRY (resume/fast-startup handoff, not a POST): the previous session's device context is still in this function; the unlock may not survive the Windows handoff");
    }
    let after_cur = pci.pmcsr(cap);
    if !pci.pmcsr_force_d0(cap) {
        let rb = pci.pmcsr(cap);
        info!("PM: D0 request did NOT stick (PMCSR {after_cur:#06x} -> {rb:#06x}, state=D{})", rb & 0x3);
        return Err("device refuses D0");
    }
    info!("PM: D0 verified (PMCSR={:#06x})", pci.pmcsr(cap));
    Ok(PmEntry { cap: Some(cap), pmcsr: before, warm })
}

/// What `detach_and_claim` hands to the transaction: the config-space
/// baseline (drift reference for the post-transaction check) and the
/// firmware-tracked PciIo attributes captured BEFORE the claim's
/// Set(0x0007) rewrote them - the handoff restores the VGA forwarding
/// subset from here (issue #109 chain-2 code-12 class: the boot-VGA
/// owner must hold legacy VGA at handoff).
pub struct Claim {
    pub baseline: alloc::vec::Vec<u32>,
    pub initial_attrs: Option<u64>,
    /// True when at least one GOP handle belonged to the target during the
    /// detach (and was therefore disconnected), or the forced
    /// `\gop-disconnect-all.txt` path tore down every GOP handle. False means
    /// the target never owned a console child this boot, so the native-GOP
    /// rebuild has nothing to restore (issue #261: hybrid-display laptops
    /// where the firmware console lives on the iGPU).
    pub target_gop_seen: bool,
    /// False only under the claim-first ablation (`ClaimOpts::disconnect`
    /// = false, the D#297 `no_disconnect` ladder level): the console was
    /// never torn down, so the native-GOP rebuild must also stay out - a
    /// rebuild StartImage would tear driver bindings back down, silently
    /// reintroducing the DisconnectController path the arm holds out.
    pub rebuild_allowed: bool,
}

/// Options for [`detach_and_claim`]. `enable_command = false` (the D#297
/// `no_endpoint_command` ablation) keeps the EXCLUSIVE claim and the
/// config baseline but holds the endpoint COMMAND writes out: the card's
/// IO|MEM|BME stay off, every downstream BAR read returns garbage, and
/// the MEM-decode abort below is skipped by design. `disconnect = false`
/// (the `no_disconnect` claim-first ablation) holds ALL DisconnectController
/// calls out instead: console and vendor drivers stay bound, the console
/// mirror is never muted, and the EXCLUSIVE claim is attempted straight on
/// the untouched stack (on ACCESS_DENIED the blocker inventory is dumped).
/// `prior_target_gop_seen` seeds this claim from an earlier detach in the
/// same boot: the combined rebar_then_tx flow detaches once for the ReBAR
/// pair and skips the intermediate native-GOP rebuild, so the fresh TX
/// claim must still remember the target owned a console child - otherwise
/// issue #261's guard would skip the TX tail rebuild and leave the screen
/// dark.
pub struct ClaimOpts {
    pub enable_command: bool,
    pub disconnect: bool,
    pub prior_target_gop_seen: bool,
    /// Carried PciIo attribute capture from an earlier claim in the same
    /// boot (combined rebar_then_tx flow). `Some(attrs)` means "use this
    /// capture, do not re-read after the first claim already changed it".
    pub prior_initial_attrs: Option<Option<u64>>,
}

impl Default for ClaimOpts {
    fn default() -> Self {
        Self {
            enable_command: true,
            disconnect: true,
            prior_target_gop_seen: false,
            prior_initial_attrs: None,
        }
    }
}

/// Staged detach + exclusive claim. Returns the config-space baseline
/// taken while exclusively owned (drift reference for the
/// post-transaction check).
pub fn detach_and_claim(pci_handle: Handle) -> Result<Claim, &'static str> {
    detach_and_claim_opts(pci_handle, ClaimOpts::default())
}

/// Raw-config fallback claim (issue #541): the target has no PciIo handle,
/// so there is no UEFI GOP/PCI driver path bound to it to disconnect and no
/// exclusive protocol to open. The synthetic raw backend still carries the
/// exact config-command claim: enable IO|MEM|BME with readback verification
/// and capture the same config baseline the normal claim uses.
pub fn detach_and_claim_raw(pci: &PciIo, opts: &ClaimOpts) -> Result<Claim, &'static str> {
    info!(
        "DETACH-RAW: target has no PciIo handle - no UEFI GOP/driver path to disconnect; exercising the raw-config claim (IO|MEM|BME + baseline)"
    );
    let initial_attrs = match opts.prior_initial_attrs {
        Some(attrs) => attrs,
        None => pci.attributes_get(),
    };
    info!(
        "DETACH-RAW: pre-claim attributes raw={:#x} (VGA legacy subset {:#x} = 0x001C mask)",
        initial_attrs.unwrap_or(0),
        initial_attrs.unwrap_or(0) & 0x001C
    );
    if opts.enable_command {
        let st = pci.attributes_enable(0x0700); // IO|MEM|BME
        let cmd = pci.config_read_u16(0x04);
        info!("DETACH-RAW: Attributes(Enable 0x0700) status={st:?} cmd={cmd:#06x}");
        if cmd & 0x7 != 0x7 {
            info!("DETACH-RAW: Attributes(Enable) no-op (cmd={cmd:#06x}) - raw COMMAND write");
            pci.cfg_write_u16(0x04, cmd | 0x0007);
            let cmd2 = pci.config_read_u16(0x04);
            info!("DETACH-RAW: raw COMMAND write result cmd={cmd2:#06x}");
        }
    } else {
        let cmd = pci.config_read_u16(0x04);
        info!("DETACH-RAW: endpoint COMMAND writes held OUT (ablation) - cmd stays {cmd:#06x}");
    }
    let baseline = config_snapshot(pci);
    info!(
        "DETACH-RAW: config baseline (vendor={:#06x} dev={:#06x} cmd={:#06x} - MEM={} BME={})",
        baseline[0] & 0xffff,
        baseline[0] >> 16,
        baseline[1] & 0xffff,
        baseline[1] & 0x2 != 0,
        baseline[1] & 0x4 != 0
    );
    if opts.enable_command && baseline[1] & 0x2 == 0 {
        return Err("raw PCI command MEMORY bit did not stick");
    }
    Ok(Claim {
        baseline,
        initial_attrs,
        target_gop_seen: false,
        rebuild_allowed: false,
    })
}

pub fn detach_and_claim_opts(
    pci_handle: Handle,
    opts: ClaimOpts,
) -> Result<Claim, &'static str> {
    if !crate::ultrafast() {
        info!("DETACH: staged console/driver detach begin (TOTORONG craft)");
        log_display_topology(pci_handle);
    }
    // Attributes BEFORE the claim rewrites them - read on the still-bound
    // device through a non-exclusive GetProtocol open. In the combined
    // rebar_then_tx flow the first claim already rewrote the attribute word;
    // carry its pre-claim capture forward instead of re-sampling.
    let initial_attrs = match opts.prior_initial_attrs {
        Some(attrs) => {
            if !crate::ultrafast() {
                info!(
                    "DETACH: pre-claim attributes carried from the ReBAR claim raw={:#x} (VGA legacy subset {:#x})",
                    attrs.unwrap_or(0),
                    attrs.unwrap_or(0) & 0x001C
                );
            }
            attrs
        }
        None => {
            // Safety: GetProtocol open, read-only call into the protocol.
            match unsafe {
                boot::open_protocol::<PciIo>(
                    OpenProtocolParams { handle: pci_handle, agent: boot::image_handle(), controller: None },
                    OpenProtocolAttributes::GetProtocol,
                )
            } {
                Ok(pci) => {
                    let attrs = pci.attributes_get();
                    if !crate::ultrafast() {
                        info!(
                            "DETACH: pre-claim attributes raw={:#x} (VGA legacy subset {:#x} = 0x001C mask; 0x0300 alone means IO|MEM decode with no legacy VGA routing)",
                            attrs.unwrap_or(0),
                            attrs.unwrap_or(0) & 0x001C
                        );
                    }
                    attrs
                }
                Err(e) => {
                    info!("DETACH: pre-claim attribute capture failed {:?}", e.status());
                    None
                }
            }
        }
    };

    // Stage 1+2: disconnect every driver bound to the TARGET GPU's GOP
    // handle (ConSplitter TextOut agent + GraphicsConsole; the UEFI
    // disconnect walks children, TOTORONG splits them only for failure
    // attribution). Multi-GPU (2026-10-27): GOPs belonging to OTHER cards
    // are left untouched - disconnecting them bought nothing, killed the
    // console when it lived on another GPU, and reconnect_all (target
    // handle only) never restored them. The stage-3 recursive disconnect
    // still guarantees the target's own stack comes off.
    let gop_handles =
        boot::locate_handle_buffer(boot::SearchType::ByProtocol(&GraphicsOutput::GUID));
    // A/B isolation (issue #14 flip): the prefix check misclassified the
    // target's own GOP on at least one single-GPU board (the board had no
    // Intel VGA in PCI enumeration, yet the GOP was declared "not on the
    // target GPU"), so v2.1.0-pre..v2.1.2 left the console connected where
    // v0.2.0 disconnected it - the only transaction-path delta on the
    // machine that flipped 0x91 -> unlocked. \gop-disconnect-all.txt (renamed
    // from tx-gop-disconnect 2026-11-25 - the name never said ALL) forces
    // the v0.2.0 behavior (disconnect every GOP handle) so the GOP variable
    // can be tested one boot per side on otherwise identical code.
    let force_gop_disconnect =
        crate::tx::probe_file("\\gop-disconnect-all.txt");
    if force_gop_disconnect {
        info!("DETACH: \\gop-disconnect-all.txt present - disconnecting every GOP handle (v0.2.0 behavior)");
    }
    // The SLOT-REVIVE arm may have disconnected a dead slot's console GOP
    // before its own SBR (revive.rs): seed the flag from it so the
    // transaction's NATIVE-GOP rebuild still runs for a slot the arm
    // revived - without the seed the #261 skip logic would see "no console
    // child this boot" and leave the revived card's console unrebuilt.
    // Claim-first ablation (D#297 ladder `no_disconnect`): zero
    // DisconnectController calls anywhere - the GOP stages and the stage-3
    // PCI disconnect below are all held out, the console mirror is never
    // muted, and the EXCLUSIVE claim below is attempted straight on the
    // untouched stack. The PRE inventory is the binding state the claim
    // meets; on ACCESS_DENIED the blocker dump names each holder.
    let mut target_gop_seen = if opts.disconnect {
        crate::revive::revive_disconnected_gop() || opts.prior_target_gop_seen
    } else {
        info!(
            "DETACH: disconnect = off (claim-first ablation) - zero DisconnectController calls this round; console and vendor drivers stay bound, console mirror stays live"
        );
        if !crate::ultrafast() {
            log_handle_inventory("CLAIM-FIRST-PRE", pci_handle);
        }
        true
    };
    if opts.disconnect {
    if let Ok(h) = gop_handles {
        for i in 0..h.len() {
            let gop = h[i];
            if !force_gop_disconnect && !gop_belongs_to_target(gop, pci_handle) {
                info!("DETACH: GOP handle {:?} is not on the target GPU (multi-GPU) - left untouched, its console stays alive", gop);
                continue;
            }
            // Issue #261: record that a target-owned (or forced-everything)
            // console child existed. tx's console rebuild uses this to skip
            // the native-GOP attempt when the firmware console lived on
            // another GPU - there is nothing to restore, and the target's
            // ROM GOP driver would only no-op (Start=SUCCESS, no child).
            target_gop_seen = true;
            let before = open_count(gop);
            if !crate::ultrafast() {
                info!("DETACH: stage GOP handle {:?} protocols {}", gop, before);
            }
            // #170 diag (D): from here until the reconnect the console stack
            // is being torn down; any mirror write now goes through a
            // half-dead stack. Muting BEFORE the disconnect splits the hang:
            // survives = killed by a Stop() (H2), still hangs = killed by
            // writing to the detached console (H1).
            info!("DETACH: console mirror MUTED until reconnect");
            crate::logging::mute_console();
            let st = boot::disconnect_controller(gop, None, None);
            let after = open_count(gop);
            if !crate::ultrafast() || st.is_err() {
                info!(
                    "DETACH: GOP disconnect status {:?} protocols {} -> {}",
                    st.map(|_| ()),
                    before,
                    after
                );
            }
        }
    } else {
        info!("DETACH: no GOP handles (headless?) - console stages skipped");
    }

    // Stage 3: the vendor GPU driver (nvgop) on the PCI handle.
    // D#297 readout: full reference-count inventory around the disconnect -
    // the per-driver delta IS the Stop() casualty list (the H-CM vs H-Stop
    // discriminator); the PRE dump is the binding state at wedge time if
    // the machine dies inside the call.
    if !crate::ultrafast() {
        log_handle_inventory("PRE-DISCONNECT", pci_handle);
    }
    let before = open_count(pci_handle);
    let st = boot::disconnect_controller(pci_handle, None, None);
    let after = open_count(pci_handle);
    if !crate::ultrafast() || st.is_err() {
        info!(
            "DETACH: PCI disconnect status {:?} protocols {} -> {}",
            st.map(|_| ()),
            before,
            after
        );
    }
    if !crate::ultrafast() {
        log_handle_inventory("POST-DISCONNECT", pci_handle);
        log_display_topology(pci_handle);
    }
    }

    // Exclusive claim: re-open EXCLUSIVE (this fails while any other driver
    // still holds the PCI I/O protocol - the TOTORONG acceptance gate).
    let pci = {
        // Safety: exclusive claim; all other drivers detached by now.
        unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams {
                    handle: pci_handle,
                    agent: boot::image_handle(),
                    controller: None,
                },
                OpenProtocolAttributes::Exclusive,
            )
        }
    };
    let pci = match pci {
        Ok(p) => p,
        Err(e) => {
            info!("DETACH: EXCLUSIVE claim failed {:?} (a driver still holds the device?)", e.status());
            if !opts.disconnect {
                // The claim-first verdict branch: the untouched stack DOES
                // block the claim. The dump below names every holder
                // (attributes 0x10 BY_DRIVER / 0x20 EXCLUSIVE, agent
                // resolved to its image) - the fix surface is unbinding
                // THAT driver, not the blanket DisconnectController the
                // ladder just falsified.
                log_handle_inventory("CLAIM-BLOCKERS", pci_handle);
                info!("DETACH: claim-first verdict: the untouched stack BLOCKS the claim - blockers above; disconnecting was the legacy workaround for exactly these holders");
            }
            return Err("exclusive claim failed");
        }
    };
    info!("DETACH: PciIo EXCLUSIVE claimed");
    if !opts.disconnect {
        info!("DETACH: claim-first verdict: the untouched stack did NOT block the claim - DisconnectController was NOT required to claim (D#297 finding; disconnect falsified as a claim prerequisite on this boot)");
    }

    // Restore IO|MEM|BME: try the Attributes API first (ClaimRestore),
    // then fall back to a raw PCI_COMMAND write - the driver's stop path
    // cleared MEMORY/BME, and this firmware's Attributes(Enable) is a
    // no-op while detached (observed: MEM=false after enable).
    // The no_endpoint_command ablation holds ALL of this out (D#297):
    // the card keeps whatever COMMAND state the firmware left, its BARs
    // stay un-decoded, and every later BAR read returns garbage - logged
    // as expected, never as a failure.
    if opts.enable_command {
        let st = pci.attributes_enable(0x0700); // IO|MEM|BME
        let cmd = pci.config_read_u16(0x04);
        if !crate::ultrafast() || st != uefi::Status::SUCCESS {
            info!("DETACH: Attributes(Enable 0x0700) status={st:?} cmd={cmd:#06x}");
        }
        if cmd & 0x7 != 0x7 {
            if !crate::ultrafast() {
                info!("DETACH: Attributes(Enable) no-op (cmd={cmd:#06x}) - raw COMMAND write");
            }
            pci.cfg_write_u16(0x04, cmd | 0x0007);
            let cmd2 = pci.config_read_u16(0x04);
            if !crate::ultrafast() || cmd2 & 0x7 != 0x7 {
                info!("DETACH: raw COMMAND write result cmd={cmd2:#06x}");
            }
        }
    } else {
        let cmd = pci.config_read_u16(0x04);
        info!("DETACH: endpoint COMMAND writes held OUT (ablation) - cmd stays {cmd:#06x}");
    }
    let baseline = config_snapshot(&pci);
    if !crate::ultrafast() {
        info!(
            "DETACH: config baseline (vendor={:#06x} dev={:#06x} cmd={:#06x} - MEM={} BME={})",
            baseline[0] & 0xffff,
            baseline[0] >> 16,
            baseline[1] & 0xffff,
            baseline[1] & 0x2 != 0,
            baseline[1] & 0x4 != 0
        );
    }
    // BAR0 reads return garbage until MEMORY decode is back. Verify - 1.1.
    // (Skipped under the no_endpoint_command ablation: the garbage BARs
    // ARE the experiment.)
    if opts.enable_command && baseline[1] & 0x2 == 0 {
        return Err("PCI command MEMORY bit did not stick after both enable paths");
    }
    Ok(Claim { baseline, initial_attrs, target_gop_seen, rebuild_allowed: opts.disconnect })

}

// The legacy recursive-reconnect path (reconnect_all + stale_pathless_gop)
// was REMOVED with its marker family (tx-reconnect-legacy.txt /
// tx-reconnect-nonrecursive.txt / no-reconnect.txt, retired 2026-11-25):
// it predated the native-GOP rebuild default, carried the #35/#61
// recursive-rebind deadlock family and the R7000 DDC-CI untrained-panel
// shape, and its field evidence (#52 / D#131 nonrecursive fixes) all
// predates that default. The escape hatch for a misbehaving rebuild is
// reconnect = off (dark handoff - bootmgfw self-establishes its console,
// Z170-A control-proven).

/// VGA forwarding bits (EDK2 PciIo.h): VGA_PALETTE_IO | VGA_MEMORY |
/// VGA_IO. The 16-bit-decode variants are excluded - no board in the
/// compatibility matrix reports them on the GPU function.
pub const VGA_ATTR_MASK: u64 = 0x001C;

/// Chain-2 code-12 fix (issue #109, the #35 refined law): at handoff the
/// boot-VGA owner must hold the legacy VGA resources. POST decides that
/// owner (the board with the monitor), but the detach/console-stop/FLR
/// sequence can drop our own VGA attributes on the floor - Windows
/// arbitration then finds no anchored owner and refuses the legacy ranges
/// (pnputil signature: 3B0-3DF / A0000-BFFFF missing). Unconditional,
/// idempotent, read back: re-Enable the pre-claim VGA subset captured at
/// [`detach_and_claim`]. BME is deliberately untouched - each handoff
/// path owns its own bus-master semantics.
pub fn restore_vga(gpu: &PciIo, initial_attrs: Option<u64>) {
    let vga = initial_attrs.unwrap_or(0) & VGA_ATTR_MASK;
    if vga == 0 {
        // A fact, not a shrug: an empty subset means the firmware granted no
        // VGA bit at all, so chain-2 cannot engage on this board by
        // construction (#128, #109). It is NOT evidence that no legacy-VGA
        // conflict exists - the common raw form is 0x300 (IO|MEMORY only).
        info!(
            "VGA-RESTORE: pre-claim VGA subset empty (raw={:#x}) - chain-2 cannot engage on this board; IO|MEMORY-only (0x300) is the usual shape, not proof of no legacy-VGA conflict",
            initial_attrs.unwrap_or(0)
        );
        return;
    }
    let st = gpu.attributes_enable_op(vga);
    info!("VGA-RESTORE: VGA attributes {vga:#x} Enable={st:?}");
    let cmd = gpu.config_read_u16(0x04);
    if cmd & 0x2 == 0 {
        // MEM decode is required for the vendor GOP to work at all; the
        // reconnect paths leave it on, but refuse to hand over without it.
        info!("VGA-RESTORE: WARNING command={cmd:#06x} - MEMORY decode off");
    }
}
