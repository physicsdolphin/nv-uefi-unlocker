//! Stage C: no-A4G runtime `_CRS` widening arm (`acpi_widen = <base>/<len> |
//! auto | 0/0`, ini-only, tx builds; docs/platform-window-preflight.md §9).
//! Absent defaults to `auto` (full auto best-effort); `0/0` disables.
//!
//! NVIDIA-only scope: every selected target GPU must be `10de` and pass the
//! per-card identity/PROM gate. Multiple NVIDIA GPUs are supported when
//! they share the single ACPI PCI root bus device under `\_SB`; one widened
//! root-bus window covers all of them. Auto sizing packs each active
//! target's actual ReBAR aperture demand (usable FB -> rung for
//! `rebar = auto`; explicit `<select>/<advertise>` pair otherwise) plus
//! Stage B sibling-relocation headroom, with the window base aligned to the
//! largest aperture rather than to the whole window length (no fixed
//! 64 GiB/GPU multiplier). A board with multiple `\_SB.PCIx` root bus
//! devices is still refused with `MultiplePciBuses`. Auto skips with zero
//! writes when no selected GPU has an active ReBAR pair/auto arm or when
//! the platform already exposes a >4 GiB window (A4G-capable, detected from
//! the existing `_CRS` / host-pool facts), so no board-specific flag is
//! needed.
//!
//! Research arm, simulation/host-test-only core: the loader tells Windows
//! about a >4 GiB PCI window by patching the in-RAM ACPI tables:
//!
//! 1. validate CPU routing and caching before ANY write: Intel TOUUD from
//!    root 00:00.0 config 0xA8/0xAC; AMD TOP_MEM2 MSR 0xC001001D + data
//!    fabric 00:18.0 routing registers 0x200+0x10*n via the MSR 0xC0010058
//!    memory-mapped config base (refused unless positively verified against
//!    the GPU's current window anchor); mobile (FADT preferred PM profile)
//!    refused; physical bits from CPUID 0x80000008; CR3/CR4 4-level
//!    identity+writable page-table walk over sampled window addresses.
//! 2. MTRR classification over the sampled addresses: all UC/WC -> no
//!    action; all WB -> PI DXE Services AddMemorySpace(MMIO) +
//!    SetMemorySpaceAttributes(UC) (verified on BSP and all APs through
//!    EFI_MP_SERVICES_PROTOCOL) with SetMemorySpaceAttributes(WB) +
//!    RemoveMemorySpace rollback; mixed/unsupported -> refuse.
//! 3. install the generated SSDT via EFI_ACPI_TABLE_PROTOCOL (readback by
//!    re-walking RSDP/XSDT), then rename the DSDT `_CRS` NameSeg to the
//!    private `WCRS` name and fix the DSDT checksum (readback by full-table
//!    SHA-256 after recomputing the expected table). Any failure rolls
//!    back every write in reverse order with readback verification; a
//!    rollback that cannot be verified halts without chain-load.
//!
//! The widened window is visible to Stage B through the normal
//! `platform.rs` evaluated-`_CRS` path once this arm has run before
//! `tx_phase`: Stage B can then use it as an automatic ceiling
//! (`rebar_realloc = best-effort`) or as the containment window of a
//! `rebar_place_at` pin. This module does not itself move BARs or make
//! claim/SBR; no hardware validation is claimed for this arm.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::mem;
use core::ptr::{null_mut, read_volatile, write_volatile};
use core::sync::atomic::{AtomicUsize, Ordering};
use log::info;
use uefi::boot::{self, AllocateType, OpenProtocolAttributes, OpenProtocolParams, SearchType};
use uefi::mem::memory_map::{MemoryMap as _, MemoryType};
use uefi::table::cfg::ConfigTableEntry;
use uefi::{system, Identify, Status};

use crate::acpi_crs_core::{self, CrsHost};
use crate::acpi_dump::{
    find_rsdp, parse_rsdp_strict, read_u32, read_u64, validate_facp, validate_table_tree,
    AcpiMemMap, FacpInfo,
};
use crate::acpi_widen_core as wc;
use crate::pci::{FoundGpu, PciIo};
use reswin::gcd::{GcdDescriptor, MEMORY_MAPPED_IO};
use reswin::FOUR_GIB;

const ACPI_CRS_OSYS_WINDOWS: u64 = 0x07DF;
const EFI_MEMORY_UC: u64 = 0x1;
const EFI_MEMORY_WB: u64 = 0x8;
const MAX_SAMPLES: usize = 66;
const MAX_MEMMAP_DESCRIPTORS: usize = 65_536;
const MAX_SYSTEM_READ_BYTES: usize = 64 * 1024;
const AP_TIMEOUT_US: usize = 5_000_000;

pub(crate) const ACPI_TABLE_PROTOCOL_GUID: uefi::Guid = uefi::guid!("ffe06bdd-6107-46a6-7bb2-5a9c7ec5275c");
const MP_SERVICES_GUID: uefi::Guid = uefi::guid!("3fdda605-a76e-4f46-ad29-12f4531b3d08");

// ---------------------------------------------------------------------------
// Raw firmware protocol layouts (UEFI / PI specification)
// ---------------------------------------------------------------------------

#[repr(C)]
pub(crate) struct AcpiTableProto {
    pub(crate) install: unsafe extern "efiapi" fn(
        *mut AcpiTableProto,
        *const c_void,
        usize,
        *mut usize,
    ) -> Status,
    pub(crate) uninstall: unsafe extern "efiapi" fn(*mut AcpiTableProto, usize) -> Status,
}

type ApProcedure = unsafe extern "efiapi" fn(*mut c_void);

#[repr(C)]
struct MpServicesProto {
    get_number_of_processors:
        unsafe extern "efiapi" fn(*mut MpServicesProto, *mut usize, *mut usize) -> Status,
    get_processor_info: usize,
    startup_all_aps: unsafe extern "efiapi" fn(
        *mut MpServicesProto,
        ApProcedure,
        u8, // BOOLEAN SingleThread
        *mut c_void,
        usize,
        *mut c_void,
        *mut *mut usize,
    ) -> Status,
}

type DxeAdd = unsafe extern "efiapi" fn(u32, u64, u64, u64) -> Status;
type DxeRemove = unsafe extern "efiapi" fn(u64, u64) -> Status;
type DxeDescribe = unsafe extern "efiapi" fn(u64, *mut GcdDescriptor) -> Status;
type DxeSetAttributes = unsafe extern "efiapi" fn(u64, u64, u64) -> Status;

/// Prefix of PI `EFI_DXE_SERVICES` through `GetMemorySpaceMap` (all slots
/// after SetMemorySpaceAttributes stay opaque pointers).
#[repr(C)]
struct DxeServices {
    header: uefi_raw::table::Header,
    add_memory_space: Option<DxeAdd>,
    allocate_memory_space: usize,
    free_memory_space: usize,
    remove_memory_space: Option<DxeRemove>,
    describe: Option<DxeDescribe>,
    set_memory_space_attributes: Option<DxeSetAttributes>,
    get_memory_space_map: usize,
}

const _: () = assert!(mem::size_of::<uefi_raw::table::Header>() == 24);
const _: () = assert!(mem::offset_of!(DxeServices, add_memory_space) == 24);
const _: () = assert!(mem::offset_of!(DxeServices, allocate_memory_space) == 32);
const _: () = assert!(mem::offset_of!(DxeServices, free_memory_space) == 40);
const _: () = assert!(mem::offset_of!(DxeServices, remove_memory_space) == 48);
const _: () = assert!(mem::offset_of!(DxeServices, describe) == 56);
const _: () = assert!(mem::offset_of!(DxeServices, set_memory_space_attributes) == 64);
const _: () = assert!(mem::offset_of!(DxeServices, get_memory_space_map) == 72);
const _: () = assert!(mem::size_of::<DxeServices>() == 80);

pub(crate) fn locate_protocol_raw<T>(guid: &uefi::Guid) -> Option<*mut T> {
    let st = uefi::table::system_table_raw()?;
    // SAFETY: boot services are live during the loader's pre-handoff run.
    let bt = unsafe { st.as_ref().boot_services };
    if bt.is_null() {
        return None;
    }
    let mut p: *mut c_void = null_mut();
    // SAFETY: LocateProtocol is a read-only boot-services lookup.
    let status = unsafe { ((*bt).locate_protocol)(guid, null_mut(), &mut p) };
    if status == Status::SUCCESS && !p.is_null() {
        Some(p.cast())
    } else {
        None
    }
}

fn dxe_services_ptr() -> Option<*const DxeServices> {
    system::with_config_table(|tables| -> Option<*const DxeServices> {
        let entry = tables
            .iter()
            .find(|e| e.guid == ConfigTableEntry::DXE_SERVICES_GUID)?;
        let address = entry.address;
        if address.is_null() || !address.cast::<DxeServices>().is_aligned() {
            return None;
        }
        // SAFETY: configuration-table entry points at firmware memory;
        // validate the PI table header before trusting the service table.
        let header = unsafe { &*address.cast::<uefi_raw::table::Header>() };
        if header.signature != u64::from_le_bytes(*b"DXE_SERV")
            || (header.size as usize) < mem::size_of::<DxeServices>()
        {
            return None;
        }
        Some(address.cast())
    })
}

// ---------------------------------------------------------------------------
// x86 helpers: CPUID / MSR / CR3-CR4 walk / MTRR / AMD config-space MMIO
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct CpuInfo {
    vendor: wc::CpuRouteVendor,
    family: u32,
    physical_bits: u32,
    mtrr_supported: bool,
}

/// CPUID leaf with rbx preserved around the instruction and copied into a
/// non-rbx output register (rbx is LLVM-reserved on some targets).
unsafe fn cpuid(eax_in: u32, ecx_in: u32) -> [u32; 4] {
    let (a, c, d, b64): (u32, u32, u32, u64);
    // SAFETY: CPUID exists on every x86-64 CPU; push/pop rbx preserves the
    // compiler's rbx (UEFI runs on the firmware stack, no red zone).
    unsafe {
        core::arch::asm!(
            "push rbx",
            "cpuid",
            "mov r8d, ebx",
            "pop rbx",
            inout("eax") eax_in => a,
            inout("ecx") ecx_in => c,
            out("edx") d,
            out("r8") b64,
            options(preserves_flags),
        );
    }
    [a, b64 as u32, c, d]
}

fn cpu_info() -> Option<CpuInfo> {
    let leaf0 = unsafe { cpuid(0, 0) };
    let (ebx, ecx, edx) = (leaf0[1], leaf0[2], leaf0[3]);
    let vendor = if ebx == u32::from_le_bytes(*b"Genu")
        && edx == u32::from_le_bytes(*b"ineI")
        && ecx == u32::from_le_bytes(*b"ntel")
    {
        wc::CpuRouteVendor::Intel
    } else if ebx == u32::from_le_bytes(*b"Auth")
        && edx == u32::from_le_bytes(*b"enti")
        && ecx == u32::from_le_bytes(*b"cAMD")
    {
        wc::CpuRouteVendor::Amd
    } else {
        wc::CpuRouteVendor::Other
    };
    let leaf1 = unsafe { cpuid(1, 0) };
    let base_family = (leaf1[0] >> 8) & 0x0F;
    let ext_family = (leaf1[0] >> 20) & 0xFF;
    let family = if base_family == 0x0F {
        base_family + ext_family
    } else {
        base_family
    };
    let mtrr_supported = (leaf1[3] & (1 << 12)) != 0;
    // The physical-address-width leaf lives in the extended CPUID space;
    // compare against the extended maximum leaf (0x8000_0000 EAX), not the
    // basic maximum leaf.
    let ext = unsafe { cpuid(0x8000_0000, 0) };
    let physical_bits = if ext[0] >= 0x8000_0008 {
        let leaf8 = unsafe { cpuid(0x8000_0008, 0) };
        leaf8[0] & 0xFF
    } else {
        0
    };
    Some(CpuInfo {
        vendor,
        family,
        physical_bits,
        mtrr_supported,
    })
}

unsafe fn rdmsr(msr: u32) -> u64 {
    let (lo, hi): (u32, u32);
    // SAFETY: caller guarantees the MSR exists on this CPU; boot services
    // run in ring 0.
    unsafe {
        core::arch::asm!(
            "rdmsr",
            in("ecx") msr,
            out("eax") lo,
            out("edx") hi,
            options(nomem, nostack, preserves_flags),
        );
    }
    ((hi as u64) << 32) | lo as u64
}

/// Effective MTRR memory type at `at` (0 UC, 1 WC, 4 WT, 5 WP, 6 WB).
/// None = unreadable/conflicting variable ranges (fail-closed).
fn mtrr_type_at(at: u64) -> Option<u8> {
    const FRAME: u64 = 0x000f_ffff_ffff_f000;
    // SAFETY: caller checked the CPUID MTRR feature bit.
    unsafe {
        let def = rdmsr(0x2FF);
        let default_type = (def & 0xFF) as u8;
        if (def >> 11) & 1 == 0 {
            // MTRR enable bit clear: variable/fixed ranges disabled -> UC.
            return Some(0);
        }
        let vcnt = (rdmsr(0xFE) & 0xFF) as u32;
        if vcnt > 64 {
            return None;
        }
        let mut found: Option<u8> = None;
        for i in 0..vcnt {
            let base = rdmsr(0x200 + 2 * i);
            let mask = rdmsr(0x201 + 2 * i);
            if (mask >> 11) & 1 == 1 && (at & mask & FRAME) == (base & mask & FRAME) {
                let ty = (base & 0xFF) as u8;
                if ty == 0 {
                    // UC wins where ranges overlap (Intel SDM).
                    found = Some(0);
                } else {
                    match found {
                        None => found = Some(ty),
                        Some(0) => {}
                        Some(prev) if prev == ty => {}
                        Some(_) => return None,
                    }
                }
            }
        }
        Some(found.unwrap_or(default_type))
    }
}

/// Whether the CPU's 4-level page tables identity-map `at` writable.
fn mapped(at: u64) -> bool {
    const FRAME: u64 = 0x000f_ffff_ffff_f000;
    let (cr0, cr3, cr4): (u64, u64, u64);
    // SAFETY: control-register reads in ring 0.
    unsafe {
        core::arch::asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack));
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
        core::arch::asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack));
    }
    if (cr0 >> 31) & 1 == 0 {
        return false;
    }
    // 5-level paging (LA57) is refused; addresses >= 2^48 are not candidates.
    if (cr4 >> 12) & 1 == 1 || at >> 48 != 0 {
        return false;
    }
    let mut table = cr3 & FRAME;
    for shift in [39u32, 30, 21, 12] {
        if table == 0 {
            return false;
        }
        let entry_addr = table + ((at >> shift) & 0x1ff) * 8;
        // SAFETY: the firmware identity-maps its own page tables.
        let entry = unsafe { read_volatile(entry_addr as *const u64) };
        if entry & 3 != 3 {
            return false;
        }
        if shift == 12 {
            return (entry & FRAME) == (at & FRAME);
        }
        if shift < 39 && (entry >> 7) & 1 == 1 {
            let off = (1u64 << shift) - 1;
            return (entry & FRAME & !off) == (at & !off);
        }
        table = entry & FRAME;
    }
    false
}

/// Read a dword from AMD memory-mapped PCI configuration space (MSR
/// 0xC0010058 base, bit 0 enable, bits 47:20 base).
fn amd_config_dword(base_msr: u64, dev: u32, func: u32, offset: u32) -> Option<u32> {
    if base_msr & 1 == 0 {
        return None;
    }
    let base = base_msr & 0x0000_ffff_fff0_0000;
    let addr = base
        .checked_add((dev as u64) << 15)
        .and_then(|a| a.checked_add((func as u64) << 12))
        .and_then(|a| a.checked_add(offset as u64))?;
    if !mapped(addr) {
        return None;
    }
    // SAFETY: mapped MMIO configuration space; read-only.
    Some(unsafe { read_volatile(addr as *const u32) })
}

// ---------------------------------------------------------------------------
// PCI / memory helpers
// ---------------------------------------------------------------------------

fn open_pciio(handle: uefi::Handle) -> Option<uefi::boot::ScopedProtocol<PciIo>> {
    // SAFETY: GetProtocol performs no driver binding; handle stays valid.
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

fn find_pci_handle(seg: usize, bus: usize, dev: usize, fun: usize) -> Option<uefi::Handle> {
    let handles =
        boot::locate_handle_buffer(SearchType::ByProtocol(&PciIo::GUID)).ok()?;
    for h in handles.iter() {
        let Some(pci) = open_pciio(*h) else { continue };
        if pci.get_location() == Some((seg, bus, dev, fun)) {
            return Some(*h);
        }
    }
    None
}

fn gpu_identity_and_anchor(
    g: &FoundGpu,
) -> Result<(u16, Option<(u64, u64)>), &'static str> {
    let Some(handle) = g.handle else {
        return Err("raw-config target has no PciIo handle (ACPI widen unsupported)");
    };
    let pci = open_pciio(handle).ok_or("target PciIo unreadable")?;
    let vendor = pci.config_read_u16(0x00);
    let device = pci.config_read_u16(0x02);
    info!(
        "ACPI-WIDEN: target {:04x}:{:02x}:{:02x}.{} vendor {vendor:#06x} device {device:#06x}",
        g.seg, g.bus, g.dev, g.fun
    );
    if vendor != 0x10de {
        return Ok((vendor, None));
    }
    // Per-card identity pin (constitution 1.5): if the operator enrolled a
    // PROM hash, enforce it before any ACPI write - acpi_widen runs before
    // tx_phase, so tx_phase's own authorize() call would otherwise be too late.
    match crate::identity::authorize(&pci) {
        crate::identity::IdentityOutcome::Refused => {
            return Err("PROM identity gate refused (\\tx-prom-sha256.txt present)")
        }
        crate::identity::IdentityOutcome::Verified(_) => {
            info!("ACPI-WIDEN: PROM identity gate verified")
        }
        crate::identity::IdentityOutcome::NotConfigured => {
            info!("ACPI-WIDEN: PROM identity gate not configured (\\tx-prom-sha256.txt absent)")
        }
    }
    let lo = pci.config_read_u32(0x14);
    let hi = pci.config_read_u32(0x18);
    let base = ((hi as u64) << 32) | u64::from(lo & 0xffff_fff0);
    let len = pci
        .get_bar_attributes(1)
        .map(|(_, _, l, _)| l)
        .unwrap_or(0);
    let anchor = if base != 0 && len != 0 {
        base.checked_add(len).map(|end| (base, end))
    } else {
        None
    };
    Ok((vendor, anchor))
}

fn merge_ranges(mut ranges: Vec<(u64, u64)>) -> Vec<(u64, u64)> {
    ranges.sort_unstable();
    let mut out: Vec<(u64, u64)> = Vec::new();
    for (s, e) in ranges {
        if s >= e {
            continue;
        }
        if let Some(last) = out.last_mut() {
            if s <= last.1 {
                if e > last.1 {
                    last.1 = e;
                }
                continue;
            }
        }
        out.push((s, e));
    }
    out
}

fn range_covered(ranges: &[(u64, u64)], start: u64, end: u64) -> bool {
    if start >= end {
        return true;
    }
    let idx = ranges.partition_point(|&(s, _)| s <= start);
    if idx == 0 {
        return false;
    }
    let mut covered = ranges[idx - 1].1;
    if covered >= end {
        return true;
    }
    for &(s, e) in &ranges[idx..] {
        if s > covered {
            break;
        }
        if e > covered {
            covered = e;
        }
        if covered >= end {
            return true;
        }
    }
    false
}

struct MemFacts {
    readable: Vec<(u64, u64)>,
    mmio: Vec<(u64, u64)>,
    reserved_occupied: Vec<(u64, u64)>,
    memory_end: u64,
}

fn snapshot_mem_facts() -> Option<MemFacts> {
    let Ok(mmap) = boot::memory_map(MemoryType::BOOT_SERVICES_DATA) else {
        return None;
    };
    let mut readable = Vec::new();
    let mut mmio = Vec::new();
    let mut reserved_occupied = Vec::new();
    let mut memory_end = 0u64;
    let mut count = 0usize;
    for d in mmap.entries() {
        count += 1;
        if count > MAX_MEMMAP_DESCRIPTORS {
            return None;
        }
        let len = (d.page_count as u64).checked_mul(4096)?;
        if len == 0 {
            continue;
        }
        let end = d.phys_start.checked_add(len)?;
        match d.ty {
            MemoryType::MMIO | MemoryType::MMIO_PORT_SPACE => mmio.push((d.phys_start, end)),
            MemoryType::RESERVED | MemoryType::UNUSABLE => {
                reserved_occupied.push((d.phys_start, end))
            }
            _ => memory_end = memory_end.max(end),
        }
        let is_readable = matches!(
            d.ty,
            MemoryType::CONVENTIONAL
                | MemoryType::ACPI_RECLAIM
                | MemoryType::ACPI_NON_VOLATILE
                | MemoryType::RUNTIME_SERVICES_CODE
                | MemoryType::RUNTIME_SERVICES_DATA
                | MemoryType::LOADER_CODE
                | MemoryType::LOADER_DATA
                | MemoryType::BOOT_SERVICES_CODE
                | MemoryType::BOOT_SERVICES_DATA
        );
        if is_readable {
            readable.push((d.phys_start, end));
        }
    }
    Some(MemFacts {
        readable: merge_ranges(readable),
        mmio: merge_ranges(mmio),
        reserved_occupied: merge_ranges(reserved_occupied),
        memory_end,
    })
}

// ---------------------------------------------------------------------------
// Strict ACPI table collection (pointers + validated headers)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) struct TableRef {
    pub(crate) ptr: *mut u8,
    pub(crate) len: usize,
    pub(crate) sig: [u8; 4],
}

pub(crate) struct AcpiSet {
    pub(crate) tables: Vec<TableRef>,
    pub(crate) dsdt_index: usize,
    pub(crate) facp: Option<(*const u8, FacpInfo)>,
}

pub(crate) fn collect_acpi_set() -> Result<AcpiSet, &'static str> {
    const MAX_TABLES: usize = wc::MAX_TABLES;
    let rsdp = find_rsdp().ok_or("no RSDP in configuration table")?;
    let mem = AcpiMemMap::snapshot();
    if !mem.available {
        return Err("UEFI memory map unavailable");
    }
    let info = parse_rsdp_strict(rsdp, &mem)?;
    let (tree, width) = if info.rev >= 2 && info.xsdt != 0 {
        (info.xsdt as *const u8, 8usize)
    } else if info.rsdt != 0 {
        (info.rsdt as *const u8, 4usize)
    } else {
        return Err("both XSDT and RSDT are null");
    };
    let len = validate_table_tree(tree, width, &mem)?;
    let total_entries = (len - 36) / width;
    if total_entries > MAX_TABLES {
        return Err("table tree exceeds 256 entries (truncated walk refused)");
    }
    let mut tables: Vec<TableRef> = Vec::new();
    let mut facp: Option<(*const u8, FacpInfo)> = None;
    let mut dsdt_seen = 0usize;
    for i in 0..total_entries {
        let entry = unsafe {
            let p = tree.add(36 + i * width);
            if width == 8 {
                read_u64(p)
            } else {
                read_u32(p) as u64
            }
        };
        if entry == 0 {
            continue;
        }
        let t = entry as *mut u8;
        if !mem.ptr_ok(t as *const u8, 36) {
            return Err("table tree entry outside readable memory map");
        }
        let sig = unsafe { core::slice::from_raw_parts(t as *const u8, 4) };
        if sig == b"FACP" {
            let fi = validate_facp(t as *const u8, &mem)?;
            facp = Some((t as *const u8, fi));
            continue;
        }
        if sig != b"DSDT" && sig != b"SSDT" {
            continue;
        }
        let tlen = read_u32(unsafe { t.add(4) }) as usize;
        if !(wc::ACPI_HDR..=wc::MAX_TABLE).contains(&tlen) {
            return Err("DSDT/SSDT length outside ACPI range");
        }
        if !mem.ptr_ok(t as *const u8, tlen) {
            return Err("DSDT/SSDT range outside readable memory map");
        }
        let s = unsafe { core::slice::from_raw_parts(t as *const u8, tlen) };
        if !wc::checksum_ok(s) {
            return Err("DSDT/SSDT checksum bad");
        }
        let mut sig4 = [0u8; 4];
        sig4.copy_from_slice(sig);
        if &sig4 == b"DSDT" {
            dsdt_seen += 1;
        }
        tables.push(TableRef {
            ptr: t,
            len: tlen,
            sig: sig4,
        });
    }
    if dsdt_seen == 0 {
        let (fp, fi) = match facp.as_ref() {
            Some((p, f)) => (*p, f),
            None => return Err("no DSDT and no FACP"),
        };
        let d = if fi.x_dsdt != 0 {
            fi.x_dsdt
        } else {
            fi.dsdt32 as u64
        };
        if d == 0 || !mem.range_ok(d, 36) {
            return Err("FACP DSDT pointer outside readable memory map");
        }
        let t = d as *mut u8;
        let sig = unsafe { core::slice::from_raw_parts(t as *const u8, 4) };
        if sig != b"DSDT" {
            return Err("FACP DSDT pointer signature mismatch");
        }
        let tlen = read_u32(unsafe { t.add(4) }) as usize;
        if !(wc::ACPI_HDR..=wc::MAX_TABLE).contains(&tlen) || !mem.ptr_ok(t as *const u8, tlen) {
            return Err("FACP DSDT length/range invalid");
        }
        let s = unsafe { core::slice::from_raw_parts(t as *const u8, tlen) };
        if !wc::checksum_ok(s) {
            return Err("FACP DSDT checksum bad");
        }
        let _ = fp;
        tables.push(TableRef {
            ptr: t,
            len: tlen,
            sig: *b"DSDT",
        });
        dsdt_seen = 1;
    }
    if dsdt_seen != 1 {
        return Err("multiple DSDTs in the table set");
    }
    let dsdt_index = tables
        .iter()
        .position(|t| &t.sig == b"DSDT")
        .ok_or("DSDT missing after collection")?;
    Ok(AcpiSet {
        tables,
        dsdt_index,
        facp,
    })
}

pub(crate) fn table_slice<'a>(t: &TableRef) -> &'a [u8] {
    // SAFETY: table pointers come from the validated firmware table tree and
    // stay valid during boot services.
    unsafe { core::slice::from_raw_parts(t.ptr as *const u8, t.len) }
}

pub(crate) fn acpi_set_slices<'a>(set: &'a AcpiSet) -> Vec<&'a [u8]> {
    set.tables.iter().map(table_slice).collect()
}

pub(crate) fn acpi_set_has_exact(set: &AcpiSet, bytes: &[u8]) -> Option<*const u8> {
    let mut found: Option<*const u8> = None;
    for t in &set.tables {
        if t.len == bytes.len() && table_slice(t) == bytes {
            if found.is_some() {
                return None; // duplicate: readback ambiguous
            }
            found = Some(t.ptr as *const u8);
        }
    }
    found
}

// ---------------------------------------------------------------------------
// Read-only ACPI `_CRS` host (existing-window check before widening)
// ---------------------------------------------------------------------------

struct EfiCrsHost {
    seg: usize,
    readable: Vec<(u64, u64)>,
    mmio: Vec<(u64, u64)>,
    cfgs: alloc::collections::BTreeMap<(u8, u8, u8), Option<[u8; 256]>>,
    bytes_read: usize,
}

impl EfiCrsHost {
    fn new(seg: usize, mem: &MemFacts) -> Self {
        let mut readable = mem.readable.clone();
        readable.extend_from_slice(&mem.mmio);
        Self {
            seg,
            readable: merge_ranges(readable),
            mmio: Vec::new(),
            cfgs: alloc::collections::BTreeMap::new(),
            bytes_read: 0,
        }
    }
}

impl CrsHost for EfiCrsHost {
    fn read_system_memory(&mut self, addr: u64, out: &mut [u8]) -> Result<(), ()> {
        if out.is_empty() {
            return Ok(());
        }
        let n = out.len();
        if n > MAX_SYSTEM_READ_BYTES {
            return Err(());
        }
        let total = self.bytes_read.checked_add(n).ok_or(())?;
        if total > MAX_SYSTEM_READ_BYTES {
            return Err(());
        }
        let end = addr.checked_add(n as u64).ok_or(())?;
        if addr < 0x1000 {
            return Err(());
        }
        if !range_covered(&self.readable, addr, end) && !range_covered(&self.mmio, addr, end) {
            return Err(());
        }
        for (i, slot) in out.iter_mut().enumerate() {
            // SAFETY: range validated against the firmware memory map.
            *slot = unsafe { read_volatile((addr + i as u64) as *const u8) };
        }
        self.bytes_read = total;
        Ok(())
    }

    fn read_pci_config(
        &mut self,
        bus: u8,
        dev: u8,
        fun: u8,
        offset: u16,
        out: &mut [u8],
    ) -> Result<(), ()> {
        let start = offset as usize;
        let end = start.checked_add(out.len()).ok_or(())?;
        if end > 256 {
            return Err(());
        }
        if out.is_empty() {
            return Ok(());
        }
        if self.cfgs.len() >= 128 {
            return Err(());
        }
        let key = (bus, dev, fun);
        let snap = self.cfgs.entry(key).or_insert_with(|| {
            let handle = find_pci_handle(self.seg, bus as usize, dev as usize, fun as usize)?;
            let pci = open_pciio(handle)?;
            let mut buf = [0u8; 256];
            for i in 0..64usize {
                let v = pci.config_read_u32((i * 4) as u32);
                buf[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
            Some(buf)
        });
        let cfg = snap.as_ref().ok_or(())?;
        out.copy_from_slice(&cfg[start..end]);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Route probes (read-only)
// ---------------------------------------------------------------------------

fn probe_intel_route() -> (bool, Option<u64>) {
    let Some(handle) = find_pci_handle(0, 0, 0, 0) else {
        return (false, None);
    };
    let Some(pci) = open_pciio(handle) else {
        return (false, None);
    };
    let vendor = pci.config_read_u16(0x00);
    if vendor != 0x8086 {
        return (false, None);
    }
    let lo = pci.config_read_u32(0xA8);
    let hi = pci.config_read_u32(0xAC);
    let raw = ((hi as u64) << 32) | lo as u64;
    (true, Some(raw))
}

fn probe_amd_route(family: u32) -> (Option<u64>, Option<wc::AmdFabricRoute>) {
    // Refuse without touching MSRs on CPUs older than AMD64 (family 0x10
    // is the first x86-64 family with these architectural MSRs).
    if family < 0x10 {
        return (None, None);
    }
    // SAFETY: called only when CPUID reports AuthenticAMD and family >= 0x10;
    // TOP_MEM2 (0xC001001D) is architectural on AMD64.
    let top_mem2 = Some(unsafe { rdmsr(0xC001_001D) });
    // The data-fabric configuration-base MSR only exists on modern AMD
    // families; refuse before reading it on older parts instead of risking
    // a #GP in ring 0.
    if family < 0x17 {
        return (top_mem2, None);
    }
    let base_msr = unsafe { rdmsr(0xC001_0058) };
    let pci_id = find_pci_handle(0, 0, 0x18, 0)
        .and_then(open_pciio)
        .map(|p| p.config_read_u32(0));
    let mmio_id = amd_config_dword(base_msr, 0x18, 0, 0);
    let id_matched = matches!((pci_id, mmio_id), (Some(a), Some(b)) if a == b);
    let mut rw_ranges: Vec<(u64, u64)> = Vec::new();
    if base_msr & 1 != 0 && id_matched {
        for i in 0..16u32 {
            let at = 0x200 + 0x10 * i;
            let (Some(b), Some(l), Some(c)) = (
                amd_config_dword(base_msr, 0x18, 0, at),
                amd_config_dword(base_msr, 0x18, 0, at + 4),
                amd_config_dword(base_msr, 0x18, 0, at + 8),
            ) else {
                break;
            };
            let start = (b as u64) << 16;
            let limit_excl = ((l as u64) + 1) << 16;
            if c & 3 == 3 && start < limit_excl {
                rw_ranges.push((start, limit_excl));
            }
        }
    }
    (
        top_mem2,
        Some(wc::AmdFabricRoute {
            id_matched,
            rw_ranges,
        }),
    )
}

// ---------------------------------------------------------------------------
// MP Services per-core MTRR verification
// ---------------------------------------------------------------------------

struct ApCheckCtx {
    samples: [u64; MAX_SAMPLES],
    expected: [u8; MAX_SAMPLES],
    n: usize,
    asked: AtomicUsize,
    ok: AtomicUsize,
}

/// Static (loader-image) AP check context: if StartupAllAPs times out while
/// an AP is still executing, the AP keeps reading valid memory after this
/// frame returns instead of a popped stack frame.
struct ApCtxCell(UnsafeCell<ApCheckCtx>);
// SAFETY: the loader runs single-threaded; APs only read samples/expected
// and update the two atomics.
unsafe impl Sync for ApCtxCell {}
static AP_CTX: ApCtxCell = ApCtxCell(UnsafeCell::new(ApCheckCtx {
    samples: [0; MAX_SAMPLES],
    expected: [0; MAX_SAMPLES],
    n: 0,
    asked: AtomicUsize::new(0),
    ok: AtomicUsize::new(0),
}));

unsafe extern "efiapi" fn ap_check_mtrr(arg: *mut c_void) {
    // SAFETY: `arg` points at the BSP's ApCheckCtx, alive until the
    // synchronous StartupAllAPs call returns; only atomics are mutated.
    let ctx = unsafe { &*(arg as *const ApCheckCtx) };
    let mut good = true;
    for i in 0..ctx.n {
        match mtrr_type_at(ctx.samples[i]) {
            Some(t) if t == ctx.expected[i] => {}
            _ => {
                good = false;
                break;
            }
        }
    }
    if good {
        ctx.ok.fetch_add(1, Ordering::SeqCst);
    }
    ctx.asked.fetch_add(1, Ordering::SeqCst);
}

fn mp_counts(mp: *mut MpServicesProto) -> Option<(usize, usize)> {
    let (mut total, mut enabled) = (0usize, 0usize);
    // SAFETY: protocol pointer located by GUID; boot services live.
    let status = unsafe { ((*mp).get_number_of_processors)(mp, &mut total, &mut enabled) };
    if status == Status::SUCCESS && total > 0 && enabled > 0 && enabled <= total {
        Some((total, enabled))
    } else {
        None
    }
}

/// Verify every enabled processor reports the expected MTRR type at every
/// sample address (BSP inline, APs through EFI_MP_SERVICES_PROTOCOL).
fn verify_cores(
    mp: *mut MpServicesProto,
    samples: &[u64],
    expected: &[u8],
) -> Result<usize, &'static str> {
    if samples.is_empty() || samples.len() != expected.len() || samples.len() > MAX_SAMPLES {
        return Err("invalid sample set");
    }
    let (total, enabled) = mp_counts(mp).ok_or("GetNumberOfProcessors failed")?;
    for i in 0..samples.len() {
        if mtrr_type_at(samples[i]) != Some(expected[i]) {
            return Err("BSP MTRR sample mismatch");
        }
    }
    if enabled <= 1 {
        return Ok(1);
    }
    let base = AP_CTX.0.get();
    // SAFETY: single-threaded BSP; no AP is running before StartupAllAPs.
    unsafe {
        core::ptr::addr_of_mut!((*base).n).write(samples.len());
        core::ptr::addr_of!((*base).asked).as_ref().unwrap().store(0, Ordering::SeqCst);
        core::ptr::addr_of!((*base).ok).as_ref().unwrap().store(0, Ordering::SeqCst);
        (&mut (*base).samples)[..samples.len()].copy_from_slice(samples);
        (&mut (*base).expected)[..expected.len()].copy_from_slice(expected);
    }
    // SAFETY: StartupAllAPs is synchronous with a null WaitEvent; the context
    // lives in static storage even if the call returns on timeout while an AP
    // is still winding down.
    let status = unsafe {
        ((*mp).startup_all_aps)(
            mp,
            ap_check_mtrr,
            1, // SingleThread
            null_mut(),
            AP_TIMEOUT_US,
            base.cast::<c_void>(),
            null_mut(),
        )
    };
    if status != Status::SUCCESS {
        return Err("StartupAllAPs failed/timeout");
    }
    // SAFETY: static cell; only atomic loads after the synchronous call.
    let (asked, ok) = unsafe {
        (
            core::ptr::addr_of!((*base).asked).as_ref().unwrap().load(Ordering::SeqCst),
            core::ptr::addr_of!((*base).ok).as_ref().unwrap().load(Ordering::SeqCst),
        )
    };
    if asked != enabled - 1 || ok != enabled - 1 {
        return Err("not all APs reported expected MTRR types");
    }
    let _ = total;
    Ok(enabled)
}

// ---------------------------------------------------------------------------
// Rollback state
// ---------------------------------------------------------------------------

struct DsdtWr {
    ptr: *mut u8,
    len: usize,
    edit: wc::RenameEdit,
    orig_checksum: u8,
    orig_hash: [u8; 32],
}

struct MtrrWr {
    base: u64,
    len: u64,
    dxe: *const DxeServices,
    mp: *mut MpServicesProto,
    samples: Vec<u64>,
}

struct Rollback<'a> {
    acpi_proto: *mut AcpiTableProto,
    ssdt: &'a [u8],
    table_key: Option<usize>,
    table_pages: Option<(core::ptr::NonNull<u8>, usize)>,
    dsdt: Option<DsdtWr>,
    mtrr: Option<MtrrWr>,
    mapping: Option<crate::pagetable::DirectMapping>,
}

impl<'a> Rollback<'a> {
    fn new(acpi_proto: *mut AcpiTableProto, ssdt: &'a [u8]) -> Self {
        Self {
            acpi_proto,
            ssdt,
            table_key: None,
            table_pages: None,
            dsdt: None,
            mtrr: None,
            mapping: None,
        }
    }

    fn restore_all(&mut self) -> bool {
        let mut ok = true;
        // 1. DSDT rename back (restore 4 bytes + saved checksum byte).
        if let Some(d) = self.dsdt.take() {
            // SAFETY: d.ptr/len came from the validated DSDT table; writes
            // are limited to the 4 rename bytes and the checksum byte.
            unsafe {
                for i in 0..4 {
                    write_volatile(d.ptr.add(d.edit.off + i), d.edit.old[i]);
                }
                write_volatile(d.ptr.add(wc::ACPI_CKSUM_OFF), d.orig_checksum);
            }
            let restored = unsafe { core::slice::from_raw_parts(d.ptr as *const u8, d.len) };
            let good = &restored[d.edit.off..d.edit.off + 4] == &d.edit.old
                && wc::checksum_ok(restored)
                && crate::acpi_patch_core::sha256_of(restored) == d.orig_hash;
            if good {
                info!(
                    "ACPI-WIDEN: rollback DSDT _CRS name + checksum byte restored, full-table sha256 matches original - verified"
                );
            } else {
                ok = false;
                info!("ACPI-WIDEN: rollback DSDT verify FAILED (bytes/checksum/hash mismatch)");
            }
        }
        // 2. Uninstall the SSDT and prove it is gone from the table tree.
        if let Some(key) = self.table_key.take() {
            let status = unsafe { ((*self.acpi_proto).uninstall)(self.acpi_proto, key) };
            let mut gone = false;
            let mut walk_ok = false;
            if status == Status::SUCCESS {
                if let Ok(set) = collect_acpi_set() {
                    walk_ok = true;
                    gone = acpi_set_has_exact(&set, self.ssdt).is_none();
                }
            }
            if status == Status::SUCCESS && walk_ok && gone {
                info!(
                    "ACPI-WIDEN: rollback SSDT uninstalled key {key}; table absent from XSDT/RSDT - verified"
                );
                if let Some((pages, n)) = self.table_pages.take() {
                    unsafe {
                        let _ = boot::free_pages(pages, n);
                    }
                }
            } else {
                ok = false;
                info!(
                    "ACPI-WIDEN: rollback SSDT uninstall/verify FAILED (status {status:?}, walk_ok={walk_ok}, gone={gone})"
                );
            }
        }
        // 3. MTRR back to WB + remove GCD MS memory.
        if let Some(m) = self.mtrr.take() {
            if rollback_mtrr(m.dxe, m.mp, m.base, m.len, &m.samples) {
                info!("ACPI-WIDEN: rollback MTRR SetMemorySpaceAttributes(WB) + RemoveMemorySpace verified (BSP+AP+GCD)");
            } else {
                ok = false;
                info!("ACPI-WIDEN: rollback MTRR verification FAILED");
            }
        }
        // 4. Direct page-table mapping: restore PTEs, flush BSP+AP, free
        // page-table pages. Runs last (reverse order of installation).
        if let Some(mut map) = self.mapping.take() {
            if map.rollback() {
                info!("ACPI-WIDEN: rollback direct page-table mapping restored + verified (TLB flushed, table pages freed)");
            } else {
                ok = false;
                info!("ACPI-WIDEN: rollback direct page-table mapping FAILED");
            }
        }
        ok
    }
}

fn rollback_mtrr(
    dxe: *const DxeServices,
    mp: *mut MpServicesProto,
    base: u64,
    len: u64,
    samples: &[u64],
) -> bool {
    let t = unsafe { &*dxe };
    let (Some(remove), Some(set), Some(describe)) = (
        t.remove_memory_space,
        t.set_memory_space_attributes,
        t.describe,
    ) else {
        return false;
    };
    let status_set = unsafe { set(base, len, EFI_MEMORY_WB) };
    let status_remove = unsafe { remove(base, len) };
    info!(
        "ACPI-WIDEN: rollback calls: SetMemorySpaceAttributes(WB) status {status_set:?}, RemoveMemorySpace status {status_remove:?}"
    );
    if status_set != Status::SUCCESS || status_remove != Status::SUCCESS {
        return false;
    }
    let mut desc = GcdDescriptor::default();
    let status_desc = unsafe { describe(base, &mut desc) };
    let gcd_ok = status_desc == Status::SUCCESS && desc.kind == 0;
    if !gcd_ok {
        info!(
            "ACPI-WIDEN: rollback GCD descriptor verify failed (status {status_desc:?}, kind {}, base {:#x}, len {:#x})",
            desc.kind, desc.base, desc.length
        );
        return false;
    }
    let wb = vec![6u8; samples.len()];
    verify_cores(mp, samples, &wb).is_ok()
}

fn halt_unrecoverable(reason: &str) -> ! {
    info!(
        "ACPI-WIDEN: CRITICAL - {reason}; halting without chain-load (power off completely, boot normally without the stick; do NOT retry this session)"
    );
    crate::logging::finish();
    loop {
        uefi::boot::stall(core::time::Duration::from_millis(500));
    }
}

fn hex8(h: &[u8; 32]) -> alloc::string::String {
    let mut s = alloc::string::String::new();
    for b in h.iter().take(8) {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

// ---------------------------------------------------------------------------
// MTRR / DXE apply step
// ---------------------------------------------------------------------------

fn apply_mtrr(
    dxe: Option<*const DxeServices>,
    mp: *mut MpServicesProto,
    plan: &wc::WindowPlan,
    samples: &[u64],
    bsp_types: &[u8],
) -> Result<Option<MtrrWr>, &'static str> {
    match plan.mtrr {
        wc::MtrrPlan::UncachedOrWc => {
            match verify_cores(mp, samples, bsp_types) {
                Ok(n) => {
                    info!(
                        "ACPI-WIDEN: MTRR samples are all UC/WC on all {n} enabled processor(s) ({} sample(s)); no DXE MTRR change needed",
                        samples.len()
                    );
                    Ok(None)
                }
                Err(e) => {
                    info!("ACPI-WIDEN: MTRR per-core verification failed ({e}) - zero writes");
                    Err(e)
                }
            }
        }
        wc::MtrrPlan::DxeSetUncached => {
            let dxe_ptr = dxe.ok_or("DXE services unavailable for MTRR UC")?;
            let t = unsafe { &*dxe_ptr };
            let (Some(add), Some(remove), Some(describe), Some(set)) = (
                t.add_memory_space,
                t.remove_memory_space,
                t.describe,
                t.set_memory_space_attributes,
            ) else {
                return Err("DXE services missing Add/Remove/Get/Set slots");
            };
            let end_excl = plan
                .base
                .checked_add(plan.len)
                .ok_or("window overflow")?;
            let mut desc = GcdDescriptor::default();
            let st = unsafe { describe(plan.base, &mut desc) };
            let covered = desc.base <= plan.base
                && desc
                    .base
                    .checked_add(desc.length)
                    .is_some_and(|e| e >= end_excl);
            if st != Status::SUCCESS || desc.kind != 0 || !covered {
                info!(
                    "ACPI-WIDEN: GCD descriptor at {:#x} is not free/non-existent covering the window (status {st:?}, kind {}, base {:#x}, len {:#x}) - zero writes",
                    plan.base, desc.kind, desc.base, desc.length
                );
                return Err("GCD range not free");
            }
            info!(
                "ACPI-WIDEN: GCD precheck: kind=non-existent base={:#x} len={:#x} covers window; calling AddMemorySpace(MMIO, {:#x}, {:#x}, UC|WB)",
                desc.base, desc.length, plan.base, plan.len
            );
            let st_add = unsafe { add(MEMORY_MAPPED_IO, plan.base, plan.len, EFI_MEMORY_UC | EFI_MEMORY_WB) };
            if st_add != Status::SUCCESS {
                info!("ACPI-WIDEN: AddMemorySpace failed status {st_add:?} - zero writes");
                return Err("AddMemorySpace failed");
            }
            let st_set = unsafe { set(plan.base, plan.len, EFI_MEMORY_UC) };
            if st_set != Status::SUCCESS {
                info!(
                    "ACPI-WIDEN: SetMemorySpaceAttributes(UC) failed status {st_set:?} - rolling back AddMemorySpace"
                );
                let st_rm = unsafe { remove(plan.base, plan.len) };
                let mut rb_ok = st_rm == Status::SUCCESS;
                if rb_ok {
                    let mut d2 = GcdDescriptor::default();
                    let s2 = unsafe { describe(plan.base, &mut d2) };
                    rb_ok = s2 == Status::SUCCESS && d2.kind == 0;
                    info!(
                        "ACPI-WIDEN: rollback GCD AddMemorySpace: Remove status {st_rm:?}, descriptor kind {} status {s2:?} - {}",
                        d2.kind,
                        if rb_ok { "verified" } else { "NOT verified" }
                    );
                } else {
                    info!(
                        "ACPI-WIDEN: rollback RemoveMemorySpace failed status {st_rm:?} - GCD state unknown"
                    );
                }
                if !rb_ok {
                    halt_unrecoverable("ACPI-WIDEN GCD rollback verification failed");
                }
                return Err("SetMemorySpaceAttributes failed");
            }
            let uc = vec![0u8; samples.len()];
            let bsp_ok = samples.iter().all(|&a| mtrr_type_at(a) == Some(0));
            let all = if bsp_ok {
                verify_cores(mp, samples, &uc)
            } else {
                Err("BSP still not UC")
            };
            match all {
                Ok(n) => {
                    info!(
                        "ACPI-WIDEN: DXE AddMemorySpace(MMIO)+SetMemorySpaceAttributes(UC) verified on all {n} enabled processor(s) ({} sample(s))",
                        samples.len()
                    );
                    Ok(Some(MtrrWr {
                        base: plan.base,
                        len: plan.len,
                        dxe: dxe_ptr,
                        mp,
                        samples: samples.to_vec(),
                    }))
                }
                Err(e) => {
                    info!(
                        "ACPI-WIDEN: MTRR UC verification failed after DXE set ({e}) - rolling back"
                    );
                    if rollback_mtrr(dxe_ptr, mp, plan.base, plan.len, samples) {
                        info!("ACPI-WIDEN: MTRR rollback verified - zero net MTRR changes");
                        Err("MTRR verification failed")
                    } else {
                        halt_unrecoverable("ACPI-WIDEN MTRR rollback verification failed");
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

struct TargetSpec {
    gpu: FoundGpu,
    /// ReBAR aperture demand in bytes (auto sizing only; 0 for manual).
    demand: u64,
    /// Sibling BAR relocation headroom in bytes (auto sizing only).
    headroom: u64,
}

/// Resolve one active ReBAR target's actual aperture demand. `rebar = auto`
/// reads the same strict usable-FB source as `resolve_rebar_auto` in
/// tx_phase (read-only BAR0 registers / `fb_gb` override) and maps it to
/// the ReBAR rung; explicit pairs use their configured aperture. A card
/// whose demand cannot be resolved is excluded with a log line (tx_phase's
/// auto resolver would skip it too); no guessed size enters the window.
fn auto_target_demand(g: &FoundGpu, setting: txini::RebarSetting) -> Option<u64> {
    match setting {
        txini::RebarSetting::Pair { select, advertise } => match wc::pair_demand_bytes(select, advertise) {
            Some(d) => {
                info!(
                    "ACPI-WIDEN: AUTO target {:04x}:{:02x}:{:02x}.{} explicit pair {select}/{advertise} -> demand {d:#x} ({} MiB)",
                    g.seg, g.bus, g.dev, g.fun, d >> 20
                );
                Some(d)
            }
            None => {
                info!(
                    "ACPI-WIDEN: AUTO target {:04x}:{:02x}:{:02x}.{} explicit pair {select}/{advertise} is outside the aperture domain - excluded from window sizing",
                    g.seg, g.bus, g.dev, g.fun
                );
                None
            }
        },
        txini::RebarSetting::Auto => {
            let Some(handle) = g.handle else {
                info!(
                    "ACPI-WIDEN: AUTO target {:04x}:{:02x}:{:02x}.{} raw-config target has no PciIo handle - excluded from window sizing",
                    g.seg, g.bus, g.dev, g.fun
                );
                return None;
            };
            let Some(pci) = open_pciio(handle) else {
                info!(
                    "ACPI-WIDEN: AUTO target {:04x}:{:02x}:{:02x}.{} PciIo unreadable for usable-FB probe - excluded from window sizing",
                    g.seg, g.bus, g.dev, g.fun
                );
                return None;
            };
            let txgpu = crate::tx::TxGpu { pci: &pci, bar: 0 };
            let family = crate::asset_family(g.device_id).unwrap_or("");
            let Some((fb_mib, source)) = crate::tx_fwsec::probe_usable_fb_mib(&txgpu, family) else {
                info!(
                    "ACPI-WIDEN: AUTO target {:04x}:{:02x}:{:02x}.{} usable FB unreadable on 10de:{:04x} ({family}) - tx rebar=auto would skip this card; excluded from window sizing",
                    g.seg, g.bus, g.dev, g.fun, g.device_id
                );
                return None;
            };
            let Some((sel, adv)) = reswin::pair_for_vram_mib(fb_mib) else {
                info!(
                    "ACPI-WIDEN: AUTO target {:04x}:{:02x}:{:02x}.{} usable FB {fb_mib} MiB exceeds the ReBAR rung domain - excluded from window sizing",
                    g.seg, g.bus, g.dev, g.fun
                );
                return None;
            };
            let demand = reswin::aperture_from_idx(sel);
            info!(
                "ACPI-WIDEN: AUTO target {:04x}:{:02x}:{:02x}.{} usable FB {fb_mib} MiB ({source}) -> ReBAR rung {sel}/{adv} demand {demand:#x} ({} MiB)",
                g.seg, g.bus, g.dev, g.fun, demand >> 20
            );
            Some(demand)
        }
        _ => None,
    }
}

pub fn run_if_armed(gpus: &[FoundGpu], write_blocked: bool) {
    let widen = crate::config::acpi_widen();
    match widen {
        txini::AcpiWiden::Off => return,
        txini::AcpiWiden::Manual { base, len } => info!(
            "ACPI-WIDEN: armed - requested window [{base:#x}, +{len:#x}) (Stage C research arm; volatile, replay-per-boot)"
        ),
        txini::AcpiWiden::Auto => info!(
            "ACPI-WIDEN: armed - auto window (Stage C research arm; actual active NVIDIA ReBAR demand per GPU + sibling-relocation headroom; first naturally aligned free slot from runtime route/occupancy facts; volatile, replay-per-boot)"
        ),
    }
    let map_policy = crate::config::acpi_widen_map();
    match map_policy {
        txini::AcpiWidenMap::Off => info!(
            "ACPI-WIDEN: page-table policy = off (require firmware identity+writable mapping over the window; zero writes otherwise)"
        ),
        txini::AcpiWidenMap::Direct => info!(
            "ACPI-WIDEN: page-table policy = direct (explicit opt-in: after plan prechecks try standard CPU Arch attributes, then journaled direct PTE install + AP TLB shootdown + full-window verification)"
        ),
    }
    if write_blocked {
        info!("ACPI-WIDEN: REFUSED - write blocked by dry-run/agitate/identity refusal - zero writes");
        return;
    }

    // Same target selection as tx_phase (pci::select_tx_targets): default =
    // every enumerated NVIDIA display adapter; \tx-select-bdf.txt / select_bdf
    // pins exactly one. Auto only widens for cards that actually carry an
    // active ReBAR pair/auto arm; manual is an explicit operator override and
    // validates every selected NVIDIA target.
    let selected = crate::pci::select_tx_targets(gpus);
    let candidates: Vec<(FoundGpu, Option<txini::RebarSetting>)> = match widen {
        txini::AcpiWiden::Auto => {
            if selected.is_empty() {
                info!("ACPI-WIDEN: AUTO skipped - no selected NVIDIA GPU target - zero writes");
                return;
            }
            let active: Vec<(FoundGpu, Option<txini::RebarSetting>)> = selected
                .into_iter()
                .filter_map(|g| {
                    let setting = crate::config::rebar_for(&g);
                    if g.handle.is_none() {
                        if crate::config::rebar_pair_armed(setting) {
                            info!(
                                "ACPI-WIDEN: AUTO target {:04x}:{:02x}:{:02x}.{} raw-config target has no PciIo handle - excluded from window sizing (ReBAR refused on raw path)",
                                g.seg, g.bus, g.dev, g.fun
                            );
                        }
                        return None;
                    }
                    crate::config::rebar_pair_armed(setting).then_some((g, setting))
                })
                .collect();
            if active.is_empty() {
                info!(
                    "ACPI-WIDEN: AUTO skipped - no selected NVIDIA GPU has an active ReBAR pair/auto arm - zero writes"
                );
                return;
            }
            active
        }
        txini::AcpiWiden::Manual { .. } => {
            if selected.is_empty() {
                info!("ACPI-WIDEN: REFUSED - no selected NVIDIA GPU target - zero writes");
                return;
            }
            selected
                .into_iter()
                .filter_map(|g| {
                    if g.handle.is_none() {
                        info!(
                            "ACPI-WIDEN: target {:04x}:{:02x}:{:02x}.{} raw-config target has no PciIo handle - excluded from ACPI widen (ReBAR path requires PciIo handle)",
                            g.seg, g.bus, g.dev, g.fun
                        );
                        return None;
                    }
                    Some((g, None))
                })
                .collect()
        }
        txini::AcpiWiden::Off => unreachable!(),
    };
    let mut targets: Vec<TargetSpec> = Vec::with_capacity(candidates.len());
    let mut anchors: Vec<Option<(u64, u64)>> = Vec::with_capacity(candidates.len());
    for (g, setting) in candidates {
        let (gpu_vendor, target_anchor) = match gpu_identity_and_anchor(&g) {
            Ok(v) => v,
            Err(e) => {
                info!("ACPI-WIDEN: REFUSED - {e} - zero writes");
                return;
            }
        };
        if gpu_vendor != 0x10de {
            info!(
                "ACPI-WIDEN: REFUSED - target {:04x}:{:02x}:{:02x}.{} vendor {gpu_vendor:#06x} is not NVIDIA (10de) - zero writes",
                g.seg, g.bus, g.dev, g.fun
            );
            return;
        }
        let demand = match (widen, setting) {
            (txini::AcpiWiden::Auto, Some(setting)) => match auto_target_demand(&g, setting) {
                Some(d) => d,
                None => continue,
            },
            _ => 0,
        };
        anchors.push(target_anchor);
        targets.push(TargetSpec {
            gpu: g,
            demand,
            headroom: 0,
        });
    }
    if targets.is_empty() {
        info!(
            "ACPI-WIDEN: AUTO skipped - no active NVIDIA ReBAR target with a resolvable window demand - zero writes"
        );
        return;
    }
    if targets.len() > 1 {
        info!(
            "ACPI-WIDEN: multi-GPU: validating {} selected NVIDIA target(s) against one root-bus _CRS window (single ACPI PCI bus device required)",
            targets.len()
        );
    }
    // RouteFacts carries one positive anchor; with multiple NVIDIA GPUs the
    // first resolved BAR1 window is enough to prove the AMD fabric reading
    // against real hardware (each remaining target is still validated by its
    // own identity/PROM gate and Stage B scan below).
    let anchor = anchors.into_iter().flatten().next();

    // ---- ACPI table collection + DSDT/SSDT scan (read-only) ----
    let acpi = match collect_acpi_set() {
        Ok(a) => a,
        Err(e) => {
            info!("ACPI-WIDEN: REFUSED - ACPI table tree refused ({e}) - zero writes");
            return;
        }
    };
    let slices = acpi_set_slices(&acpi);
    let bus_plan = match wc::plan_bus_crs(&slices) {
        Ok(p) => p,
        Err(e) => {
            info!("ACPI-WIDEN: REFUSED - {e} - zero writes");
            return;
        }
    };
    let dsdt_ref = &acpi.tables[bus_plan.dsdt_index];
    let dsdt_slice = table_slice(dsdt_ref);
    let orig_dsdt_hash = crate::acpi_patch_core::sha256_of(dsdt_slice);
    let dsdt_ident = core::str::from_utf8(&dsdt_ref.sig).unwrap_or("????");
    info!(
        "ACPI-WIDEN: DSDT {dsdt_ident} #{} len={} sha256 {}; bus {} _CRS is a {} at offset {:#x}; private names free; rename _CRS -> WCRS",
        bus_plan.dsdt_index,
        dsdt_ref.len,
        hex8(&orig_dsdt_hash),
        bus_plan.bus_path_string(),
        if bus_plan.old_is_method { "zero-arg Method" } else { "Name" },
        bus_plan.rename_off
    );

    // ---- FACP (mobile profile) ----
    let Some((facp_ptr_ref, facp_info)) = acpi.facp.as_ref() else {
        info!("ACPI-WIDEN: REFUSED - no FACP table (mobile/route profile unavailable) - zero writes");
        return;
    };
    let facp_ptr = *facp_ptr_ref;
    if facp_info.len < 46 {
        info!(
            "ACPI-WIDEN: REFUSED - FACP len {} too short for preferred PM profile - zero writes",
            facp_info.len
        );
        return;
    }
    let pm_profile = unsafe { read_volatile(facp_ptr.add(45)) };
    let mobile = matches!(pm_profile, 2 | 8);
    info!(
        "ACPI-WIDEN: FACP preferred PM profile {pm_profile} -> {}",
        if mobile { "mobile (refused)" } else { "desktop/unspecified" }
    );

    // ---- memory map facts ----
    let Some(memfacts) = snapshot_mem_facts() else {
        info!("ACPI-WIDEN: REFUSED - UEFI memory map unavailable/invalid - zero writes");
        return;
    };
    info!(
        "ACPI-WIDEN: memory map memory_end={:#x} reserved/unusable ranges={} mmio ranges={}",
        memfacts.memory_end.max(FOUR_GIB),
        memfacts.reserved_occupied.len(),
        memfacts.mmio.len()
    );

    // ---- existing _CRS evaluation (must prove no existing >4G window) ----
    // Evaluate once per distinct (segment, bus) the selected targets live
    // under; every covering root bridge must prove the A4G-less case.
    let mut checked_buses: Vec<(usize, usize)> = Vec::new();
    let existing_high: Option<(u64, u64)> = loop {
        let Some((seg, bus)) = targets
            .iter()
            .map(|t| (t.gpu.seg, t.gpu.bus))
            .find(|key| !checked_buses.contains(key))
        else {
            break None;
        };
        checked_buses.push((seg, bus));
        let mut host = EfiCrsHost::new(seg, &memfacts);
        match acpi_crs_core::evaluate_root_crs_seg(
            &slices,
            seg as u16,
            bus as u8,
            &mut host,
            Some(ACPI_CRS_OSYS_WINDOWS),
        ) {
            Ok(eval) => {
                info!(
                    "ACPI-WIDEN: existing _CRS (target bus {:04x}:{:02x}) {}",
                    seg, bus,
                    acpi_crs_core::describe(&eval)
                );
                if !eval.template_clean {
                    info!("ACPI-WIDEN: REFUSED - existing _CRS resource template incomplete/truncated - zero writes");
                    return;
                }
                match acpi_crs_core::validated_high_memory_window(&eval.resources) {
                    Ok(Some(w)) => {
                        info!(
                            "ACPI-WIDEN: REFUSED - platform already exposes a validated >4 GiB _CRS window [{:#x},{:#x}] (prefetchable={}) - not the A4G-less case; zero writes",
                            w.window.start, w.window.end, w.prefetchable
                        );
                        return;
                    }
                    Err(why) => {
                        info!("ACPI-WIDEN: REFUSED - existing _CRS high-memory descriptors malformed ({why}) - zero writes");
                        return;
                    }
                    Ok(None) => {}
                }
                match acpi_crs_core::declared_qword_memory_windows(&eval.resources) {
                    Ok(v) if !v.is_empty() => {
                        info!(
                            "ACPI-WIDEN: REFUSED - existing _CRS declares high 64-bit window(s) {:?} - not the A4G-less case; zero writes",
                            v
                        );
                        return;
                    }
                    Err(why) => {
                        info!("ACPI-WIDEN: REFUSED - existing _CRS declared window scan failed ({why}) - zero writes");
                        return;
                    }
                    Ok(_) => {}
                }
            }
            Err(e) => {
                info!(
                    "ACPI-WIDEN: REFUSED - existing _CRS evaluation failed ({e}); cannot prove absence of a >4 GiB window - zero writes"
                );
                return;
            }
        }
    };

    // ---- platform occupancy / host pool checks (read-only, all targets) ----
    let mut occupied: Vec<(u64, u64)> = memfacts.reserved_occupied.clone();
    occupied.extend_from_slice(&memfacts.mmio);
    let mut total_used = 0usize;
    let mut total_avoid = 0usize;
    let mut total_chain = 0usize;
    let mut total_host_pools = 0usize;
    for t in targets.iter_mut() {
        let g = t.gpu;
        let pscan = crate::platform::placement_scan(&g, None);
        if pscan.crs_pool.is_some()
            || !pscan.crs_declared_pools.is_empty()
            || pscan.crs_declared_error.is_some()
        {
            info!(
                "ACPI-WIDEN: REFUSED - platform preflight (target {:04x}:{:02x}:{:02x}.{}) reports existing/malformed _CRS high windows (pool {:?}, declared {:?}, error {:?}) - zero writes",
                g.seg, g.bus, g.dev, g.fun,
                pscan.crs_pool, pscan.crs_declared_pools, pscan.crs_declared_error
            );
            return;
        }
        if pscan.host_pools.iter().any(|w| w.end >= FOUR_GIB) {
            info!(
                "ACPI-WIDEN: REFUSED - EFI root-bridge host pool (target {:04x}:{:02x}:{:02x}.{}) already exposes a >4 GiB window {:?} - zero writes",
                g.seg, g.bus, g.dev, g.fun,
                pscan.host_pools
            );
            return;
        }
        total_used += pscan.used.len();
        total_avoid += pscan.avoid.len();
        total_chain += pscan.chain.len();
        total_host_pools += pscan.host_pools.len();
        if matches!(widen, txini::AcpiWiden::Auto) {
            let sibling_sum = pscan
                .behind_bars
                .iter()
                .fold(0u64, |acc, b| acc.saturating_add(b.win.len()));
            // Stage B packs relocatable sibling BARs next to the aperture
            // (align_up per mover, 1 MiB rounded parent window). 2x the
            // observed sibling bytes plus 1 MiB bounds the alignment slack;
            // auto_layout() adds this to the target's demand.
            let headroom = sibling_sum
                .saturating_mul(2)
                .saturating_add(wc::WINDOW_ALIGN);
            t.headroom = headroom;
            info!(
                "ACPI-WIDEN: AUTO target {:04x}:{:02x}:{:02x}.{} demand {:#x} ({} MiB), sibling headroom {:#x} ({} behind-BAR(s), sum {:#x})",
                g.seg, g.bus, g.dev, g.fun, t.demand, t.demand >> 20, headroom,
                pscan.behind_bars.len(), sibling_sum
            );
        }
        for w in pscan
            .used
            .iter()
            .chain(pscan.avoid.iter())
            .chain(pscan.host_pools.iter())
            .chain(
                pscan
                    .chain
                    .iter()
                    .flat_map(|b| [b.prefetch.as_ref(), b.mem.as_ref()].into_iter().flatten()),
            )
        {
            if let Some(end) = w.end.checked_add(1) {
                occupied.push((w.start, end));
            }
        }
    }
    let occupied = merge_ranges(occupied);
    info!(
        "ACPI-WIDEN: occupancy: {} merged occupied range(s) from memory map + PCI scan of {} target(s) (used {} avoid {} chain {} host_pools {})",
        occupied.len(),
        targets.len(),
        total_used,
        total_avoid,
        total_chain,
        total_host_pools
    );

    // ---- CPU identity / routing facts ----
    let Some(cpu) = cpu_info() else {
        info!("ACPI-WIDEN: REFUSED - CPUID failed - zero writes");
        return;
    };
    info!(
        "ACPI-WIDEN: CPU vendor {:?} family {:#x} physical_bits {} MTRR_supported {}",
        cpu.vendor, cpu.family, cpu.physical_bits, cpu.mtrr_supported
    );
    if !cpu.mtrr_supported {
        info!("ACPI-WIDEN: REFUSED - CPUID reports no MTRR support - zero writes");
        return;
    }
    let (intel_host_bridge, intel_touud) = if matches!(cpu.vendor, wc::CpuRouteVendor::Intel) {
        let (present, raw) = probe_intel_route();
        info!(
            "ACPI-WIDEN: Intel root 00:00.0 present={} TOUUD raw={}",
            present,
            match raw {
                Some(v) => format!("{v:#x}"),
                None => alloc::string::String::from("unreadable"),
            }
        );
        (present, raw)
    } else {
        (false, None)
    };
    let (amd_top_mem2, amd_fabric) = if matches!(cpu.vendor, wc::CpuRouteVendor::Amd) {
        let (top, fabric) = probe_amd_route(cpu.family);
        info!(
            "ACPI-WIDEN: AMD TOP_MEM2 raw={} fabric id_matched={} rw_ranges={:?} (AMD route is hardware-unverified; positive verification required)",
            match top {
                Some(v) => format!("{v:#x}"),
                None => alloc::string::String::from("unreadable"),
            },
            fabric.as_ref().is_some_and(|f| f.id_matched),
            fabric.as_ref().map(|f| &f.rw_ranges),
        );
        (top, fabric)
    } else {
        (None, None)
    };

    // ---- window selection (manual or auto) ----
    let facts = wc::RouteFacts {
        vendor: cpu.vendor,
        physical_bits: cpu.physical_bits,
        mobile,
        memory_end: memfacts.memory_end,
        occupied,
        intel_host_bridge,
        intel_touud,
        amd_top_mem2,
        amd_anchor: anchor,
        amd_fabric,
        existing_high_window: existing_high,
    };
    let (req_base, req_len) = match widen {
        txini::AcpiWiden::Manual { base, len } => (base, len),
        txini::AcpiWiden::Auto => {
            let layout_input: Vec<(u64, u64)> =
                targets.iter().map(|t| (t.demand, t.headroom)).collect();
            let layout = match wc::auto_layout(&layout_input) {
                Ok(l) => l,
                Err(e) => {
                    info!("ACPI-WIDEN: REFUSED - auto layout: {e} - zero writes");
                    return;
                }
            };
            info!(
                "ACPI-WIDEN: AUTO layout: {} active ReBAR GPU(s), window len {:#x} ({} MiB), base alignment {:#x}, demand/headroom pairs {:?}",
                targets.len(),
                layout.len,
                layout.len >> 20,
                layout.base_align,
                layout_input
            );
            match wc::auto_window_with_len_align(&facts, layout.len, layout.base_align) {
                Ok((base, len)) => {
                    info!(
                        "ACPI-WIDEN: AUTO selected window [{base:#x}, +{len:#x}) - first free slot with base alignment {:#x} above floor and below physical ceiling for {} active ReBAR GPU(s) (full validation follows)",
                        layout.base_align, targets.len()
                    );
                    (base, len)
                }
                Err(e) => {
                    info!("ACPI-WIDEN: REFUSED - auto window: {e} - zero writes");
                    return;
                }
            }
        }
        txini::AcpiWiden::Off => unreachable!(),
    };

    // ---- page-table + MTRR samples over the requested window ----
    let samples = wc::sample_addresses(req_base, req_len);
    let (mapped_all, mtrr_types) = if samples.is_empty() {
        (None, Vec::new())
    } else {
        let mut mapped_ok = true;
        for &a in &samples {
            if !mapped(a) {
                mapped_ok = false;
                break;
            }
        }
        let mut types: Vec<u8> = Vec::with_capacity(samples.len());
        let mut mtrr_ok = true;
        for &a in &samples {
            match mtrr_type_at(a) {
                Some(t) => types.push(t),
                None => {
                    mtrr_ok = false;
                    break;
                }
            }
        }
        if !mtrr_ok {
            types.clear();
        }
        (Some(mapped_ok), types)
    };
    // In direct mode, defer the missing page-table gate until after the
    // pure route/occupancy/MTRR plan validates: plan_window is called with
    // Some(true) to validate everything else, then the mapping arm runs
    // only after all read-only prechecks and SSDT staging succeed.
    let page_tables = if map_policy == txini::AcpiWidenMap::Direct && mapped_all == Some(false) {
        Some(true)
    } else {
        mapped_all
    };
    info!(
        "ACPI-WIDEN: samples={} page_tables_identity_writable={:?} (policy {:?}, plan gate {:?}) mtrr_types={:?}",
        samples.len(),
        mapped_all,
        map_policy,
        page_tables,
        mtrr_types
    );

    let plan = match wc::plan_window(req_base, req_len, &facts, &mtrr_types, page_tables) {
        Ok(p) => p,
        Err(e) => {
            info!("ACPI-WIDEN: REFUSED - {e} - zero writes");
            return;
        }
    };
    if map_policy == txini::AcpiWidenMap::Direct && mapped_all == Some(false) {
        info!(
            "ACPI-WIDEN: DIRECT policy - route/occupancy/MTRR plan validated, but sampled window addresses are not yet identity-mapped writable; mapping arm will run after all pre-write prerequisites and SSDT staging"
        );
    }
    let end_excl = plan.base + plan.len;
    info!(
        "ACPI-WIDEN: plan window [{:#x},{:#x}) len {:#x} floor {:#x} ceiling {:#x} route {:?} mtrr {:?}",
        plan.base, end_excl, plan.len, plan.floor, plan.ceiling, plan.route, plan.mtrr
    );

    // ---- SSDT generation (pure) ----
    let ssdt = match wc::build_ssdt(bus_plan.bus_name, plan.base, plan.len) {
        Ok(s) => s,
        Err(e) => {
            info!("ACPI-WIDEN: REFUSED - {e} - zero writes");
            return;
        }
    };
    let ssdt_hash = crate::acpi_patch_core::sha256_of(&ssdt);
    info!(
        "ACPI-WIDEN: SSDT generated len={} sha256 {} Scope=\\_SB.{} QWordMemory [{:#x},{:#x}) len={:#x} (46-byte descriptor, EndTag checksum computed, header checksum ok)",
        ssdt.len(),
        hex8(&ssdt_hash),
        core::str::from_utf8(&bus_plan.bus_name).unwrap_or("????"),
        plan.base,
        end_excl - 1,
        plan.len
    );

    // ---- pre-write prerequisites ----
    let edit = wc::rename_edit(&bus_plan);
    if let Err(e) = wc::verify_dsdt_for_rename(dsdt_slice, &edit) {
        info!("ACPI-WIDEN: REFUSED - {e} - zero writes");
        return;
    }
    let orig_checksum = dsdt_slice[wc::ACPI_CKSUM_OFF];
    let mut expected_dsdt = dsdt_slice.to_vec();
    if let Err(e) = wc::apply_rename(&mut expected_dsdt, &edit) {
        info!("ACPI-WIDEN: REFUSED - expected DSDT build failed ({e}) - zero writes");
        return;
    }
    let expected_dsdt_hash = crate::acpi_patch_core::sha256_of(&expected_dsdt);
    let dsdt_addr = dsdt_slice.as_ptr() as u64;
    if !mapped(dsdt_addr + edit.off as u64)
        || !mapped(dsdt_addr + edit.off as u64 + 3)
        || !mapped(dsdt_addr + wc::ACPI_CKSUM_OFF as u64)
    {
        info!("ACPI-WIDEN: REFUSED - DSDT rename/checksum pages are not identity-mapped writable (no 4-level translation) - zero writes");
        return;
    }
    info!(
        "ACPI-WIDEN: DSDT rename pre-verified: _CRS @{:#x} -> WCRS, checksum byte {orig_checksum:#04x} -> {:#04x}, expected full-table sha256 {}",
        edit.off, expected_dsdt[wc::ACPI_CKSUM_OFF], hex8(&expected_dsdt_hash)
    );

    let Some(acpi_proto) = locate_protocol_raw::<AcpiTableProto>(&ACPI_TABLE_PROTOCOL_GUID) else {
        info!("ACPI-WIDEN: REFUSED - EFI_ACPI_TABLE_PROTOCOL unavailable - zero writes");
        return;
    };
    let Some(mp) = locate_protocol_raw::<MpServicesProto>(&MP_SERVICES_GUID) else {
        info!("ACPI-WIDEN: REFUSED - EFI_MP_SERVICES_PROTOCOL unavailable (per-core MTRR verification impossible) - zero writes");
        return;
    };
    let (total_cpus, enabled_cpus) = match mp_counts(mp) {
        Some(c) => c,
        None => {
            info!("ACPI-WIDEN: REFUSED - MP GetNumberOfProcessors failed - zero writes");
            return;
        }
    };
    info!("ACPI-WIDEN: MP services: {total_cpus} total / {enabled_cpus} enabled processor(s)");
    let dxe = if matches!(plan.mtrr, wc::MtrrPlan::DxeSetUncached) {
        match dxe_services_ptr() {
            Some(p) => {
                let t = unsafe { &*p };
                if t.add_memory_space.is_none()
                    || t.remove_memory_space.is_none()
                    || t.describe.is_none()
                    || t.set_memory_space_attributes.is_none()
                {
                    info!("ACPI-WIDEN: REFUSED - EFI_DXE_SERVICES table missing required service slots - zero writes");
                    return;
                }
                info!("ACPI-WIDEN: EFI_DXE_SERVICES located (Add@24 Remove@48 Get@56 Set@64 layout verified)");
                Some(p)
            }
            None => {
                info!("ACPI-WIDEN: REFUSED - EFI_DXE_SERVICES unavailable for MTRR UC change - zero writes");
                return;
            }
        }
    } else {
        None
    };

    // Stage the SSDT in ACPI_RECLAIM memory and verify the staged copy.
    let pages = (ssdt.len() + 4095) / 4096;
    if pages == 0 {
        info!("ACPI-WIDEN: REFUSED - SSDT length zero - zero writes");
        return;
    }
    let alloc = match boot::allocate_pages(
        AllocateType::MaxAddress(0xFFFF_FFFF),
        MemoryType::ACPI_RECLAIM,
        pages,
    )
    .or_else(|_| boot::allocate_pages(AllocateType::AnyPages, MemoryType::ACPI_RECLAIM, pages))
    {
        Ok(p) => p,
        Err(e) => {
            info!("ACPI-WIDEN: REFUSED - ACPI_RECLAIM allocation ({pages} page(s)) failed: {e:?} - zero writes");
            return;
        }
    };
    unsafe {
        core::ptr::copy_nonoverlapping(ssdt.as_ptr(), alloc.as_ptr(), ssdt.len());
    }
    let staged = unsafe { core::slice::from_raw_parts(alloc.as_ptr(), ssdt.len()) };
    if staged != ssdt.as_slice() || !wc::checksum_ok(staged) {
        unsafe {
            let _ = boot::free_pages(alloc, pages);
        }
        info!("ACPI-WIDEN: REFUSED - staged SSDT copy read-back verification failed - zero writes");
        return;
    }
    info!(
        "ACPI-WIDEN: SSDT staged in ACPI_RECLAIM @{:p} ({} bytes, {pages} page(s)), read-back verified",
        alloc.as_ptr(),
        ssdt.len()
    );

    // ---- write transaction ----
    let mut rb = Rollback::new(acpi_proto, &ssdt);
    let mut mapping_source: &'static str = "firmware-existing";
    if map_policy == txini::AcpiWidenMap::Direct {
        if mapped_all == Some(false) {
            // Fail-closed environment gate BEFORE any standard interface
            // attempt or direct PTE write (CR0/CR4, LA57, SME/SEV/TDX, range).
            if let Err(e) = crate::pagetable::preflight_direct(plan.base, plan.len) {
                match e {
                    crate::pagetable::DirectError::Refused(why) => {
                        info!(
                            "ACPI-WIDEN-MAP: REFUSED - direct mapping preflight failed: {why}; freeing staged SSDT; zero page-table/MTRR/ACPI writes"
                        );
                        unsafe {
                            let _ = boot::free_pages(alloc, pages);
                        }
                        return;
                    }
                    crate::pagetable::DirectError::Fatal(why) => halt_unrecoverable(why),
                }
            }
            // Standard interface first: EFI_CPU_ARCH_PROTOCOL attributes.
            // Only use it when a full-window re-walk proves every page is
            // identity-mapped writable afterward; otherwise install directly.
            let standard_called = crate::pagetable::try_standard_cpu_arch_map(plan.base, plan.len);
            let standard_verified = if standard_called {
                match crate::pagetable::verify_window_writable(plan.base, plan.len) {
                    Ok(n) => {
                        info!(
                            "ACPI-WIDEN-MAP: standard CPU Arch interface full-window verification PASS ({n} leaf checks) - using firmware-established mapping; no direct PTE writes"
                        );
                        true
                    }
                    Err(e) => {
                        info!(
                            "ACPI-WIDEN-MAP: standard CPU Arch interface did not establish writable identity mappings (full-window walk: {e}) - proceeding to direct PTE install"
                        );
                        false
                    }
                }
            } else {
                info!(
                    "ACPI-WIDEN-MAP: standard CPU Arch interface unavailable/unsuccessful - proceeding to direct PTE install"
                );
                false
            };
            if standard_verified {
                mapping_source = "cpu-arch-standard";
            } else {
                match crate::pagetable::install_direct_mapping(
                    plan.base,
                    plan.len,
                    mp.cast::<c_void>(),
                ) {
                    Ok(d) => {
                        info!("ACPI-WIDEN-MAP: DIRECT mapping active: {}", d.stats_line());
                        rb.mapping = Some(d);
                        mapping_source = "direct-pte";
                    }
                    Err(crate::pagetable::DirectError::Refused(why)) => {
                        info!(
                            "ACPI-WIDEN-MAP: REFUSED - {why}; freeing staged SSDT; zero net page-table/MTRR/ACPI writes"
                        );
                        unsafe {
                            let _ = boot::free_pages(alloc, pages);
                        }
                        return;
                    }
                    Err(crate::pagetable::DirectError::Fatal(why)) => {
                        halt_unrecoverable(why);
                    }
                }
            }
        } else {
            info!(
                "ACPI-WIDEN-MAP: DIRECT policy armed but all sampled window addresses are already identity-mapped writable; no mapping change needed"
            );
        }
    }
    match apply_mtrr(dxe, mp, &plan, &samples, &mtrr_types) {
        Ok(m) => {
            if let Some(m) = m {
                rb.mtrr = Some(m);
            }
        }
        Err(e) => {
            info!("ACPI-WIDEN: REFUSED - {e} - MTRR/GCD change rolled back or not applied; no table writes");
            let ok = rb.restore_all();
            unsafe {
                let _ = boot::free_pages(alloc, pages);
            }
            if ok {
                info!("ACPI-WIDEN: REFUSED - staged mapping/table state rolled back (verified); this boot is NOT widened");
            } else {
                halt_unrecoverable("ACPI-WIDEN rollback verification failed after MTRR failure");
            }
            return;
        }
    }
    if mapping_source != "firmware-existing" {
        match crate::pagetable::verify_window_writable(plan.base, plan.len) {
            Ok(n) => info!(
                "ACPI-WIDEN-MAP: post-MTRR full-window verification PASS ({n} leaf checks) - mapping still identity+writable"
            ),
            Err(e) => {
                info!(
                    "ACPI-WIDEN-MAP: post-MTRR full-window verification FAILED ({e}) - rolling back all writes"
                );
                let ok = rb.restore_all();
                unsafe {
                    let _ = boot::free_pages(alloc, pages);
                }
                if ok {
                    info!(
                        "ACPI-WIDEN: REFUSED - post-MTRR mapping verification failed; rolled back all writes (verified) - this boot is NOT widened"
                    );
                } else {
                    halt_unrecoverable(
                        "ACPI-WIDEN rollback verification failed after post-MTRR mapping check",
                    );
                }
                return;
            }
        }
    }

    // Install the SSDT and verify it appears in the firmware table tree.
    let mut key = 0usize;
    let st_install = unsafe {
        ((*acpi_proto).install)(acpi_proto, alloc.as_ptr().cast(), ssdt.len(), &mut key)
    };
    if st_install != Status::SUCCESS {
        info!("ACPI-WIDEN: FAIL - InstallAcpiTable status {st_install:?}; freeing staged copy");
        unsafe {
            let _ = boot::free_pages(alloc, pages);
        }
        let ok = rb.restore_all();
        if ok {
            info!("ACPI-WIDEN: FAIL - SSDT install refused; rolled back MTRR (verified) - this boot is NOT widened");
        } else {
            halt_unrecoverable("ACPI-WIDEN rollback verification failed after install refusal");
        }
        return;
    }
    rb.table_key = Some(key);
    rb.table_pages = Some((alloc, pages));
    info!("ACPI-WIDEN: InstallAcpiTable status SUCCESS key {key}");

    let set_after_install = match collect_acpi_set() {
        Ok(s) => s,
        Err(e) => {
            info!("ACPI-WIDEN: FAIL - post-install table walk failed ({e}) - rolling back");
            let ok = rb.restore_all();
            if ok {
                info!("ACPI-WIDEN: FAIL - install read-back unverifiable; rolled back all writes (verified) - this boot is NOT widened");
                return;
            }
            halt_unrecoverable("ACPI-WIDEN rollback verification failed after install read-back failure");
        }
    };
    match acpi_set_has_exact(&set_after_install, &ssdt) {
        Some(addr) => info!(
            "ACPI-WIDEN: PASS SSDT read-back found in table tree @{addr:p} len={} sha256 {}",
            ssdt.len(),
            hex8(&ssdt_hash)
        ),
        None => {
            info!("ACPI-WIDEN: FAIL - installed SSDT not found (or duplicated) in XSDT/RSDT read-back - rolling back");
            let ok = rb.restore_all();
            if ok {
                info!("ACPI-WIDEN: FAIL - install read-back verification failed; rolled back all writes (verified) - this boot is NOT widened");
                return;
            }
            halt_unrecoverable("ACPI-WIDEN rollback verification failed after install read-back mismatch");
        }
    }

    // Re-locate the DSDT (install may have caused the firmware to rebuild
    // XSDT/RSDP) and confirm its content hash is unchanged before writing.
    let dsdt_post = &set_after_install.tables[set_after_install.dsdt_index];
    let dsdt_post_slice = table_slice(dsdt_post);
    if crate::acpi_patch_core::sha256_of(dsdt_post_slice) != orig_dsdt_hash {
        info!("ACPI-WIDEN: FAIL - DSDT content changed after table install - rolling back");
        let ok = rb.restore_all();
        if ok {
            info!("ACPI-WIDEN: FAIL - DSDT changed across install; rolled back all writes (verified) - this boot is NOT widened");
            return;
        }
        halt_unrecoverable("ACPI-WIDEN rollback verification failed after DSDT change");
    }
    if let Err(e) = wc::verify_dsdt_for_rename(dsdt_post_slice, &edit) {
        info!("ACPI-WIDEN: FAIL - post-install DSDT rename precheck failed ({e}) - rolling back");
        let ok = rb.restore_all();
        if ok {
            info!("ACPI-WIDEN: FAIL - post-install DSDT precheck failed; rolled back all writes (verified) - this boot is NOT widened");
            return;
        }
        halt_unrecoverable("ACPI-WIDEN rollback verification failed after DSDT precheck");
    }
    let post_ptr = dsdt_post.ptr;
    let post_len = dsdt_post.len;
    let post_addr = dsdt_post_slice.as_ptr() as u64;
    if !mapped(post_addr + edit.off as u64)
        || !mapped(post_addr + edit.off as u64 + 3)
        || !mapped(post_addr + wc::ACPI_CKSUM_OFF as u64)
    {
        info!("ACPI-WIDEN: FAIL - post-install DSDT rename pages not identity-mapped writable - rolling back");
        let ok = rb.restore_all();
        if ok {
            info!("ACPI-WIDEN: FAIL - DSDT mapping check failed; rolled back all writes (verified) - this boot is NOT widened");
            return;
        }
        halt_unrecoverable("ACPI-WIDEN rollback verification failed after DSDT mapping check");
    }
    rb.dsdt = Some(DsdtWr {
        ptr: post_ptr,
        len: post_len,
        edit,
        orig_checksum,
        orig_hash: orig_dsdt_hash,
    });
    let new_checksum = expected_dsdt[wc::ACPI_CKSUM_OFF];
    info!(
        "ACPI-WIDEN: writing DSDT _CRS -> WCRS @{:#x} (4 bytes) and checksum {:#04x} -> {:#04x}",
        edit.off, orig_checksum, new_checksum
    );
    // SAFETY: post_ptr/len validated above; page-table walk verified the
    // rename and checksum pages are identity-mapped writable.
    unsafe {
        for i in 0..4 {
            write_volatile(post_ptr.add(edit.off + i), edit.new[i]);
        }
        write_volatile(post_ptr.add(wc::ACPI_CKSUM_OFF), new_checksum);
    }
    let live = unsafe { core::slice::from_raw_parts(post_ptr as *const u8, post_len) };
    let live_hash = crate::acpi_patch_core::sha256_of(live);
    let readback_ok = &live[edit.off..edit.off + 4] == &edit.new
        && live[wc::ACPI_CKSUM_OFF] == new_checksum
        && wc::checksum_ok(live)
        && live_hash == expected_dsdt_hash
        && wc::verify_renamed(live, &edit);
    if !readback_ok {
        info!("ACPI-WIDEN: FAIL - DSDT rename read-back mismatch (bytes/checksum/full-table sha256) - rolling back");
        let ok = rb.restore_all();
        if ok {
            info!("ACPI-WIDEN: FAIL - DSDT read-back failed; rolled back all writes (verified) - this boot is NOT widened");
            return;
        }
        halt_unrecoverable("ACPI-WIDEN rollback verification failed after DSDT read-back failure");
    }
    info!(
        "ACPI-WIDEN: PASS DSDT _CRS renamed to WCRS @{:#x}, checksum {new_checksum:#04x}, full-table sha256 {} -> {} verified by read-back",
        edit.off,
        hex8(&orig_dsdt_hash),
        hex8(&live_hash)
    );

    // Final table-tree read-back: DSDT now has the expected hash, SSDT still
    // present, all table checksums valid.
    match collect_acpi_set() {
        Ok(set_final) => {
            let dsdt_final = table_slice(&set_final.tables[set_final.dsdt_index]);
            let dsdt_final_hash = crate::acpi_patch_core::sha256_of(dsdt_final);
            let ssdt_final = acpi_set_has_exact(&set_final, &ssdt).is_some();
            if dsdt_final_hash == expected_dsdt_hash
                && ssdt_final
                && &dsdt_final[edit.off..edit.off + 4] == &edit.new
                && wc::checksum_ok(dsdt_final)
            {
                info!(
                    "ACPI-WIDEN: PASS final table-tree read-back: DSDT sha256 {}, SSDT present, both checksums ok",
                    hex8(&dsdt_final_hash)
                );
            } else {
                info!(
                    "ACPI-WIDEN: FAIL - final table-tree read-back mismatch (dsdt_hash_match={}, ssdt_present={}) - rolling back",
                    dsdt_final_hash == expected_dsdt_hash,
                    ssdt_final
                );
                let ok = rb.restore_all();
                if ok {
                    info!("ACPI-WIDEN: FAIL - final read-back failed; rolled back all writes (verified) - this boot is NOT widened");
                    return;
                }
                halt_unrecoverable("ACPI-WIDEN rollback verification failed after final read-back");
            }
        }
        Err(e) => {
            info!("ACPI-WIDEN: FAIL - final table walk failed ({e}) - rolling back");
            let ok = rb.restore_all();
            if ok {
                info!("ACPI-WIDEN: FAIL - final table walk failed; rolled back all writes (verified) - this boot is NOT widened");
                return;
            }
            halt_unrecoverable("ACPI-WIDEN rollback verification failed after final walk failure");
        }
    }

    info!(
        "ACPI-WIDEN: FINAL window [{:#x},{:#x}) len {:#x} advertised in _CRS via SSDT for {} NVIDIA target(s); DSDT _CRS renamed WCRS; route {:?}; mtrr {:?}; mapping {}; all writes verified by read-back (volatile, replay-per-boot). Stage B / platform preflight can now see the widened _CRS high window for rebar_realloc = best-effort or a rebar_place_at pin.",
        plan.base, end_excl, plan.len, targets.len(), plan.route, plan.mtrr, mapping_source
    );
}
