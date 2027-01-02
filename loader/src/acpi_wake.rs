//! Experimental ACPI S3 wake recovery wrapper (`acpi_wake = auto`, ini-only,
//! tx builds; docs/tx-ini*.md).
//!
//! Runs after the TX phase and after the ACPI-PATCH arm, before chain-load.
//! It only acts for Turing desktop targets whose ReBAR pair was actually
//! written and read-back verified this boot (`record_verified` call sites
//! in `main.rs`). For each such target it:
//!
//! 1. validates the live state is still the verified pair (config-space
//!    `0xbc0` select and `0x610` advertise override through the validated
//!    ECAM block),
//! 2. resolves the single upstream root port from the PCI bridge scan,
//! 3. runs the pure `acpi_wake_core::plan_wake` fail-closed plan (exact
//!    slot `_ADR`, existing GPU child vs `Device(SRBR)`, no conflicting
//!    power/private names, ECAM below 4 GiB),
//! 4. stages the generated SSDT in ACPI_RECLAIM pages and installs it via
//!    `EFI_ACPI_TABLE_PROTOCOL`, verifying exact read-back in XSDT/RSDT.
//!
//! Refusals are zero-table/no-write and leave the boot on the existing
//! path. An uninstall/read-back rollback that cannot be verified halts
//! without chain-load (an unverified wake table must not reach Windows).
//!
//! Scope boundary: this restores only the Turing ReBAR config-space pair
//! across S3. It cannot restore V67/PLM/TPC/SS unlock state (volatile, lost
//! at S3), and the table is in RAM only: gone on restart/S4/cold boot.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ptr::read_volatile;
use log::info;
use uefi::boot::{self, AllocateType, OpenProtocolAttributes, OpenProtocolParams};
use uefi::mem::memory_map::MemoryType;
use uefi::Status;

use crate::acpi_wake_core as wc;
use crate::acpi_widen::{
    acpi_set_has_exact, acpi_set_slices, collect_acpi_set, locate_protocol_raw, AcpiTableProto,
    ACPI_TABLE_PROTOCOL_GUID,
};
use crate::pci::{FoundGpu, PciIo};

#[derive(Clone, Copy)]
struct WakeRecord {
    handle: Option<uefi::Handle>,
    device_id: u16,
    seg: usize,
    bus: usize,
    dev: usize,
    fun: usize,
    family: Option<&'static str>,
    select: u32,
    advertise: u32,
    route: txini::RebarRoute,
}

struct RecordCell(UnsafeCell<Vec<WakeRecord>>);
// SAFETY: UEFI applications are single-threaded during boot services; the
// vector is only pushed/read on the main boot thread.
unsafe impl Sync for RecordCell {}
unsafe impl Send for RecordCell {}

static RECORDS: RecordCell = RecordCell(UnsafeCell::new(Vec::new()));

/// Record one ReBAR target whose pair was written and read-back verified
/// this boot. Only these records are candidates for a wake SSDT; a ReBAR
/// refusal/rollback/failed transaction never records.
pub fn record_verified(
    g: &FoundGpu,
    family: Option<&'static str>,
    select: u32,
    advertise: u32,
    route: txini::RebarRoute,
) {
    let rec = WakeRecord {
        handle: g.handle,
        device_id: g.device_id,
        seg: g.seg,
        bus: g.bus,
        dev: g.dev,
        fun: g.fun,
        family,
        select,
        advertise,
        route,
    };
    // SAFETY: single-threaded boot-services execution.
    let records = unsafe { &mut *RECORDS.0.get() };
    if let Some(slot) = records
        .iter_mut()
        .find(|r| (r.seg, r.bus, r.dev, r.fun) == (g.seg, g.bus, g.dev, g.fun))
    {
        *slot = rec;
    } else {
        records.push(rec);
    }
    info!(
        "ACPI-WAKE: noted verified ReBAR pair {:04x}:{:02x}:{:02x}.{} 10de:{:04x} select {} advertise {} route {:?} family {:?}",
        rec.seg, rec.bus, rec.dev, rec.fun, rec.device_id, rec.select, rec.advertise, rec.route, rec.family
    );
}

fn open_pciio(handle: uefi::Handle) -> Option<boot::ScopedProtocol<PciIo>> {
    // SAFETY: GetProtocol performs no driver binding.
    unsafe {
        boot::open_protocol::<PciIo>(
            OpenProtocolParams {
                handle,
                agent: boot::image_handle(),
                controller: None,
            },
            OpenProtocolAttributes::GetProtocol,
        )
        .ok()
    }
}

fn halt_unrecoverable(reason: &str) -> ! {
    info!(
        "ACPI-WAKE: CRITICAL - {reason}; halting without chain-load (power off completely, boot normally without the stick; do NOT retry this session)"
    );
    crate::logging::finish();
    loop {
        uefi::boot::stall(core::time::Duration::from_millis(500));
    }
}

fn fmt_path(path: &[String]) -> String {
    let mut s = String::from("\\");
    for (i, seg) in path.iter().enumerate() {
        if i > 0 {
            s.push('.');
        }
        s.push_str(seg);
    }
    s
}

fn hex8(h: &[u8; 32]) -> String {
    let mut s = String::new();
    for b in h.iter().take(8) {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn table_checksum_ok(t: &[u8]) -> bool {
    !t.is_empty() && t.iter().fold(0u8, |a, &b| a.wrapping_add(b)) == 0
}

/// Uninstall a just-installed table and prove it is gone from XSDT/RSDT.
/// Returns true only when the rollback is verified; otherwise halts.
fn rollback_or_halt(
    proto: *mut AcpiTableProto,
    key: usize,
    ssdt: &[u8],
    alloc: core::ptr::NonNull<u8>,
    pages: usize,
    why: &str,
) -> bool {
    // SAFETY: proto/key came from a successful InstallAcpiTable call.
    let status = unsafe { ((*proto).uninstall)(proto, key) };
    let mut gone = false;
    let mut walk_ok = false;
    if status == Status::SUCCESS {
        if let Ok(set) = collect_acpi_set() {
            walk_ok = true;
            gone = acpi_set_has_exact(&set, ssdt).is_none();
        }
    }
    if status == Status::SUCCESS && walk_ok && gone {
        // SAFETY: allocation came from boot::allocate_pages and the
        // firmware no longer references the table.
        unsafe {
            let _ = boot::free_pages(alloc, pages);
        }
        info!("ACPI-WAKE: rollback uninstalled key {key}; table absent from XSDT/RSDT - verified ({why})");
        true
    } else {
        info!(
            "ACPI-WAKE: rollback uninstall/verify FAILED for key {key} (status {status:?}, walk_ok={walk_ok}, gone={gone}, why={why})"
        );
        halt_unrecoverable("ACPI-WAKE rollback verification failed; a wake SSDT may remain installed")
    }
}

fn install_target(
    proto: *mut AcpiTableProto,
    slices: &[&[u8]],
    r: &WakeRecord,
) -> Result<bool, String> {
    match r.route {
        txini::RebarRoute::Config
        | txini::RebarRoute::XvePair
        | txini::RebarRoute::Ecam => {}
        other => {
            return Err(format!(
                "route {other:?} is not replayable by the wake table (only config-space 0x610/0xbc0 routes config/xve_pair/ecam; cya_cfg/sec2_cfg alter XVE/CFG state the table does not touch)"
            ));
        }
    }
    if !r
        .family
        .map(crate::tx::family_is_turing)
        .unwrap_or(false)
    {
        return Err(format!(
            "not a Turing family target (family {:?}); wake table is Turing-desktop only",
            r.family
        ));
    }
    if r.select == 0 {
        return Err(String::from(
            "verified pair has no selected aperture (select=0); nothing to replay",
        ));
    }
    let Some(handle) = r.handle else {
        return Err(String::from("raw-config target has no PciIo handle"));
    };
    let Some(pci) = open_pciio(handle) else {
        return Err(String::from("PciIo open failed"));
    };
    if pci.get_location() != Some((r.seg, r.bus, r.dev, r.fun)) {
        return Err(String::from("PciIo location does not match recorded target"));
    }
    let vid_did = pci.config_read_u32(0x00);
    let want_id = ((r.device_id as u32) << 16) | 0x10de;
    if vid_did != want_id {
        return Err(format!(
            "live vendor/device {vid_did:#010x} != recorded {want_id:#010x}"
        ));
    }

    // Strict ECAM validation (RSDP/XSDT/MCFG/identity mapping/PciIo view
    // agreement); also yields the exact function base under 4 GiB.
    let ecam_base = crate::config_access::ecam_probe(&pci)
        .map_err(|e| format!("ECAM validation refused: {e}"))?;
    if ecam_base >= wc::FOUR_GIB {
        return Err(format!(
            "ECAM base {ecam_base:#x} is at/above 4 GiB; wake AML uses 32-bit SystemMemory addresses"
        ));
    }
    // Confirm the verified pair is still live in config space at handoff:
    // never install a wake table that would replay a state the card no
    // longer carries (for example a later reset or rollback).
    let rd = |off: u32| -> u32 {
        // SAFETY: ecam_probe validated the whole 4 KiB function block as
        // identity-mapped+writable.
        unsafe { read_volatile((ecam_base + off as u64) as *const u32) }
    };
    let ctl = rd(0xbc0);
    let live_select = (ctl & 0x1f00) >> 8;
    if live_select != r.select {
        return Err(format!(
            "live 0xbc0 select {live_select} != recorded verified select {}; pair is not live at handoff",
            r.select
        ));
    }
    if r.advertise != 0 {
        let want_fb = 0x800u32 | (r.advertise << 7);
        let fb = rd(0x610);
        if (fb & 0xf80) != want_fb {
            return Err(format!(
                "live 0x610 field {:#x} != recorded verified override {want_fb:#x}; pair is not live at handoff",
                fb & 0xf80
            ));
        }
    }

    // Single upstream root port: refuse switches/cards with their own
    // bridges, and require a topologically valid chain from the root.
    let g = FoundGpu {
        handle: Some(handle),
        device_id: r.device_id,
        seg: r.seg,
        bus: r.bus,
        dev: r.dev,
        fun: r.fun,
    };
    let scan = crate::platform::scan(&g, None);
    let chain = crate::platform::chain_for(&scan.bridges, r.seg, r.bus as u8);
    if chain.len() != 1 {
        return Err(format!(
            "upstream bridge chain has {} bridge(s), need exactly one root port (switches/card bridges unsupported)",
            chain.len()
        ));
    }
    if !crate::platform::chain_topology_valid(&chain, r.seg, r.bus as u8)
        || !crate::platform::chain_root_reachable(&chain, r.seg, r.bus as u8)
    {
        return Err(String::from("upstream root-port chain topology/root check failed"));
    }
    let bridge = chain[0];
    if bridge.seg != r.seg {
        return Err(String::from("upstream bridge segment mismatch"));
    }
    let slot_dev = u8::try_from(bridge.dev).map_err(|_| String::from("bridge dev out of range"))?;
    let slot_fun = u8::try_from(bridge.fun).map_err(|_| String::from("bridge fun out of range"))?;
    let gpu_dev = u8::try_from(r.dev).map_err(|_| String::from("GPU dev out of range"))?;
    let gpu_fun = u8::try_from(r.fun).map_err(|_| String::from("GPU fun out of range"))?;

    let req = wc::WakeRequest {
        ecam_dev_base: ecam_base,
        slot_dev,
        slot_fun,
        gpu_dev,
        gpu_fun,
        vendor: 0x10de,
        device: r.device_id,
        select: r.select,
        advertise: r.advertise,
    };
    let plan = wc::plan_wake(slices, &req)
        .map_err(|e| format!("fail-closed ACPI path/table plan refused: {e}"))?;
    info!(
        "ACPI-WAKE: plan OK for {:04x}:{:02x}:{:02x}.{}: scope {} ({}) slot {} ecam {:#x} select {} advertise {} ssdt {} bytes",
        r.seg,
        r.bus,
        r.dev,
        r.fun,
        fmt_path(&plan.scope_path),
        if plan.extends_existing {
            "extends existing GPU device"
        } else {
            "adds Device(SRBR) under slot"
        },
        fmt_path(&plan.slot_path),
        plan.ecam_dev_base,
        plan.select,
        plan.advertise,
        plan.ssdt.len()
    );

    let pages = (plan.ssdt.len() + 4095) / 4096;
    if pages == 0 {
        return Err(String::from("generated SSDT is empty"));
    }
    let alloc = match boot::allocate_pages(
        AllocateType::MaxAddress(0xFFFF_FFFF),
        MemoryType::ACPI_RECLAIM,
        pages,
    )
    .or_else(|_| boot::allocate_pages(AllocateType::AnyPages, MemoryType::ACPI_RECLAIM, pages)) {
        Ok(p) => p,
        Err(e) => return Err(format!("ACPI_RECLAIM allocation ({pages} page(s)) failed: {e:?}")),
    };
    // SAFETY: allocation is `pages * 4096 >= ssdt.len()` bytes.
    unsafe {
        core::ptr::copy_nonoverlapping(plan.ssdt.as_ptr(), alloc.as_ptr(), plan.ssdt.len());
    }
    let staged = unsafe { core::slice::from_raw_parts(alloc.as_ptr(), plan.ssdt.len()) };
    if staged != plan.ssdt.as_slice() || !table_checksum_ok(staged) {
        // SAFETY: we own the allocation and have not handed it to firmware.
        unsafe {
            let _ = boot::free_pages(alloc, pages);
        }
        return Err(String::from("staged SSDT read-back/checksum verification failed"));
    }

    let mut key = 0usize;
    let st_install = unsafe {
        ((*proto).install)(
            proto,
            alloc.as_ptr().cast(),
            plan.ssdt.len(),
            &mut key,
        )
    };
    if st_install != Status::SUCCESS {
        // SAFETY: install failed; firmware does not own the staged copy.
        unsafe {
            let _ = boot::free_pages(alloc, pages);
        }
        return Err(format!("InstallAcpiTable status {st_install:?}"));
    }
    info!("ACPI-WAKE: InstallAcpiTable status SUCCESS key {key}");

    let set_after = match collect_acpi_set() {
        Ok(s) => s,
        Err(e) => {
            rollback_or_halt(
                proto,
                key,
                &plan.ssdt,
                alloc,
                pages,
                &format!("post-install table walk failed: {e}"),
            );
            return Ok(false);
        }
    };
    match acpi_set_has_exact(&set_after, &plan.ssdt) {
        Some(addr) => {
            let hash = crate::acpi_patch_core::sha256_of(&plan.ssdt);
            info!(
                "ACPI-WAKE: PASS wake SSDT installed and read-back verified @{addr:p} len={} sha256 {} scope {} ecam {:#x} select {} advertise {} (in-RAM only; volatile; S3 _PS0 replays 0x610/0xbc0; cannot restore V67/PLM/TPC state)",
                plan.ssdt.len(),
                hex8(&hash),
                fmt_path(&plan.scope_path),
                plan.ecam_dev_base,
                plan.select,
                plan.advertise
            );
            Ok(true)
        }
        None => {
            rollback_or_halt(
                proto,
                key,
                &plan.ssdt,
                alloc,
                pages,
                "installed SSDT not found (or duplicated) in XSDT/RSDT read-back",
            );
            Ok(false)
        }
    }
}

/// Install wake tables for all verified ReBAR targets this boot. Called
/// after TX and ACPI-PATCH, before chain-load, only when `acpi_wake = auto`.
pub fn run_if_armed(write_blocked: bool) {
    info!("ACPI-WAKE: BEGIN (acpi_wake = auto explicit opt-in; Turing desktop ReBAR S3 recovery SSDT)");
    if write_blocked {
        info!("ACPI-WAKE: REFUSED - write blocked by dry-run/agitate/identity refusal - zero table writes");
        return;
    }
    // SAFETY: single-threaded boot-services execution.
    let records = unsafe { &*RECORDS.0.get() };
    if records.is_empty() {
        info!("ACPI-WAKE: AUTO skipped - no verified ReBAR pair recorded this boot - zero table writes");
        return;
    }
    let set = match collect_acpi_set() {
        Ok(s) => s,
        Err(e) => {
            info!("ACPI-WAKE: REFUSED - ACPI table tree refused ({e}) - zero table writes");
            return;
        }
    };
    let Some((facp_ptr, facp_info)) = set.facp.as_ref() else {
        info!("ACPI-WAKE: REFUSED - no FACP table (cannot prove desktop PM profile) - zero table writes");
        return;
    };
    if facp_info.len < 46 {
        info!(
            "ACPI-WAKE: REFUSED - FACP len {} too short for preferred PM profile - zero table writes",
            facp_info.len
        );
        return;
    }
    let pm_profile = unsafe { read_volatile(facp_ptr.add(45)) };
    if matches!(pm_profile, 2 | 8) {
        info!(
            "ACPI-WAKE: REFUSED - FACP preferred PM profile {pm_profile} is mobile (laptop) - wake table not validated on laptops - zero table writes"
        );
        return;
    }
    info!("ACPI-WAKE: FACP preferred PM profile {pm_profile} (desktop/unspecified)");

    let Some(proto) = locate_protocol_raw::<AcpiTableProto>(&ACPI_TABLE_PROTOCOL_GUID) else {
        info!("ACPI-WAKE: REFUSED - EFI_ACPI_TABLE_PROTOCOL unavailable - zero table writes");
        return;
    };
    let slices = acpi_set_slices(&set);
    let mut installed = 0usize;
    let mut considered = 0usize;
    for r in records.iter() {
        considered += 1;
        let label = format!(
            "{:04x}:{:02x}:{:02x}.{} 10de:{:04x}",
            r.seg, r.bus, r.dev, r.fun, r.device_id
        );
        match install_target(proto, &slices, r) {
            Ok(true) => installed += 1,
            Ok(false) => info!("ACPI-WAKE: target {label}: no table installed (logged above)"),
            Err(why) => info!(
                "ACPI-WAKE: target {label}: SKIPPED - {why} (no table, no GPU writes)"
            ),
        }
    }
    info!(
        "ACPI-WAKE: FINAL {installed} wake SSDT(s) installed for {considered} verified target(s); volatile in-RAM tables only, removed by restart; S4/cold boot still uses the loader replay path"
    );
}
