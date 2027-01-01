//! Platform resource-window preflight (Stage A, zero GPU writes).
//!
//! The ReBAR feature historically wrote only the GPU-side
//! capability/advertise/select registers and let Windows place the BAR.
//! The field evidence (TU106 rounds 15/16/19, B550I #315, D#324) shows
//! the binding constraints are:
//!
//! - the platform pool (root bridge / parent bridge 64-bit prefetchable
//!   window) and its occupancy/alignment;
//! - the demand the *advertisement* creates (pci.sys places the largest
//!   advertised size, aligned - not the selected size);
//! - the BAR1 base: a sub-4G base is not moved by Windows when only the
//!   advertisement grows.
//!
//! This module is read-only: it opens every PciIo handle, reads config
//! space + `GetBarAttributes` bookkeeping, parses the ACPI `_CRS` as a
//! *hint*, and runs `reswin::plan_rung`. Writes stay in the existing
//! claim/SBR/pair path; the preflight runs BEFORE `detach_and_claim` so a
//! refusal costs neither the reset nor the black screen.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use log::info;
use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams, SearchType};
use uefi::Identify;

use crate::pci::{FoundGpu, PciIo};
use crate::acpi_crs_core::{self, CrsHost};
use reswin::bridge::{
    bridge_chain_indices, chain_root_reachable as reswin_chain_root_reachable,
    chain_topology_valid as reswin_chain_topology_valid, match_root_bridge_bus,
    root_bridge_match_allowed, BridgeNode, RootBridgeBusMatch,
};
use reswin::crs::{prefetch64_windows, Confidence};
use reswin::map::{merge_windows, Window};
use reswin::plan::{plan_rung, Limit, PlanInput, RungPlan};
use reswin::{best_static_crs, FOUR_GIB};

#[derive(Clone, Copy)]
pub(crate) struct Bridge {
    pub(crate) seg: usize,
    pub(crate) bus: usize,
    pub(crate) dev: usize,
    pub(crate) fun: usize,
    pub(crate) handle: uefi::Handle,
    pub(crate) primary: u8,
    pub(crate) secondary: u8,
    pub(crate) subordinate: u8,
    pub(crate) is_root_port: bool,
    pub(crate) prefetch: Option<Window>,
    pub(crate) mem: Option<Window>,
}

/// Walk standard PCI capability list (cycle-guarded, range-checked via
/// `pci_cap_core`) and return true when the PCI Express Capability (ID 0x10)
/// reports Device/Port Type == 0x4 (Root Port of PCIe Root Complex). Used to
/// recognize multi-root server root ports whose primary bus is non-zero
/// (e.g., Xeon Scalable / EPYC).
fn pcie_is_root_port(pci: &PciIo) -> bool {
    crate::pci_cap_core::pcie_is_root_port(|off| pci.config_try_read_u32(u32::from(off)))
}

impl Bridge {
    fn as_node(&self) -> BridgeNode {
        BridgeNode {
            seg: self.seg,
            bus: self.bus,
            dev: self.dev,
            fun: self.fun,
            primary: self.primary,
            secondary: self.secondary,
            subordinate: self.subordinate,
            is_root_port: self.is_root_port,
        }
    }

    /// Same device (segment/bus/dev/fun) - used to keep the placement's
    /// avoid-set from containing the parent itself.
    fn same_loc(&self, other: &Bridge) -> bool {
        self.seg == other.seg && self.bus == other.bus && self.dev == other.dev && self.fun == other.fun
    }
}

fn mem_window(pci: &PciIo) -> Option<Window> {
    // PCI-to-PCI bridge memory base/limit (0x20/0x22), 1 MiB granularity.
    reswin::bridge::mem_window(
        pci.config_read_u16(0x20),
        pci.config_read_u16(0x22),
    )
}

fn prefetch_window(pci: &PciIo) -> Option<Window> {
    // Prefetchable memory base/limit (0x24/0x26) + upper 32 (0x28/0x2C).
    // The 0x24/0x26 low nibble is the 64-bit-support flag, not address -
    // see reswin::bridge.
    reswin::bridge::prefetch_window(
        pci.config_read_u16(0x24),
        pci.config_read_u16(0x26),
        pci.config_read_u32(0x28),
        pci.config_read_u32(0x2C),
    )
}

pub(crate) struct Scan {
    pub(crate) used: Vec<Window>,
    pub(crate) bridges: Vec<Bridge>,
    /// Every endpoint memory BAR with its owner (for the Stage B sibling
    /// relocation: the dance needs the config offset + width + PciIo of
    /// each behind-the-parent BAR it moves).
    pub(crate) bars: Vec<BarEntry>,
    /// False when any bookkeeping BAR failed the live config class-bit
    /// cross-check. Read-only diagnostics may still use the booked
    /// ranges conservatively, but Stage B must refuse with zero writes:
    /// a misaligned walk would derive a wrong sibling config offset and
    /// write to the wrong register.
    pub(crate) bar_map_trusted: bool,
}

/// One endpoint memory BAR as the scan saw it.
#[derive(Clone, Copy)]
pub(crate) struct BarEntry {
    pub(crate) seg: usize,
    pub(crate) bus: usize,
    pub(crate) dev: usize,
    pub(crate) fun: usize,
    pub(crate) handle: uefi::Handle,
    /// Config offset of the address-low register (0x10..0x24), resolved
    /// against the LIVE config dwords - the EFI bookkeeping index is NOT
    /// the config dword index on every firmware (Z170-A round 3: fn2's
    /// second BAR was booked at idx2 -> naive 0x18, the live register is
    /// 0x1c; the dance wrote an empty slot and the readback refused).
    pub(crate) off_lo: u32,
    /// 64-bit BAR (the dword at +4 is the address high half).
    pub(crate) g64: bool,
    pub(crate) win: Window,
}

pub(crate) fn scan(target: &FoundGpu, target_bar1: Option<Window>) -> Scan {
    let mut used = Vec::new();
    let mut bridges = Vec::new();
    let mut bars = Vec::new();
    let mut bar_map_trusted = true;
    let handles = match boot::locate_handle_buffer(SearchType::ByProtocol(&PciIo::GUID)) {
        Ok(h) => h,
        Err(e) => {
            info!("PLATFORM-SCAN: locate_handle_buffer failed: {:?}", e.status());
            return Scan { used, bridges, bars, bar_map_trusted };
        }
    };
    for handle in handles.iter() {
        let proto = unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams {
                    handle: *handle,
                    agent: boot::image_handle(),
                    controller: None,
                },
                OpenProtocolAttributes::GetProtocol,
            )
        };
        let Ok(pci) = proto else { continue };
        let Some((seg, bus, dev, fun)) = pci.get_location() else {
            continue;
        };
        let vendor = pci.config_read_u16(0x00);
        if vendor == 0xFFFF || vendor == 0 {
            continue;
        }
        let hdr = pci.config_read_u8(0x0E);
        if hdr & 0x7F == 0x01 {
            let buses = pci.config_read_u32(0x18);
            let primary = (buses & 0xFF) as u8;
            let secondary = ((buses >> 8) & 0xFF) as u8;
            let subordinate = ((buses >> 16) & 0xFF) as u8;
            if secondary == 0 || secondary > subordinate {
                continue;
            }
            let prefetch = prefetch_window(&pci);
            if let Some(w) = prefetch {
                used.push(w);
            }
            let mem = mem_window(&pci);
            if let Some(w) = mem {
                used.push(w);
            }
            let is_root_port = pcie_is_root_port(&pci);
            bridges.push(Bridge {
                seg,
                bus,
                dev,
                fun,
                handle: *handle,
                primary,
                secondary,
                subordinate,
                is_root_port,
                prefetch,
                mem,
            });
            continue;
        }
        // Endpoint: the BAR map from the firmware's GetBarAttributes
        // bookkeeping (host-side POST state, read-only; survives a reset
        // device's dead config). The bookkeeping is LOGICAL-BAR indexed
        // exactly like EDK2's PciParseBar loop (one probed index per
        // logical BAR; 64-bit pair consumes 2 config dwords, an empty
        // slot 1) - so derive the config offset by walking the same
        // way, starting at 0x10. Do NOT use the index as an offset
        // (round-3 field: fn2's second BAR is logical idx 2 = config
        // 0x1c, not 0x18) and do NOT match against the live base: the
        // SBR resets the sibling functions' BARs to base 0 and only the
        // target function is restored from the claim baseline (round-4
        // field: base matching failed for fn1..fn3, behind-BARs 1).
        // Every logical index is probed: the old "skip the high dword"
        // walk dropped the GPU's own BAR3 (logical idx 2 right behind
        // the 64-bit BAR1).
        let mut off = 0x10u32;
        let mut i = 0u8;
        while i < 6 && off <= 0x24 {
            let mut advance = 4u32;
            if let Some((res_type, base, len, gran)) = pci.get_bar_attributes(i) {
                if gran == 64 {
                    advance = 8;
                }
                if res_type == 0 && base != 0 && len != 0 {
                    if let Some(w) = Window::from_start_len(base, len) {
                        // Soft sanity: the live register at the derived
                        // offset must at least carry the right BAR class
                        // bits (SBR zeroes the base but keeps type bits).
                        let live = pci.config_read_u32(off);
                        let type_ok = if gran == 64 {
                            live & 1 == 0 && (live >> 1) & 3 == 2
                        } else {
                            live & 1 == 0
                        };
                        if !type_ok {
                            bar_map_trusted = false;
                            info!(
                                "PLATFORM-SCAN: BAR [{:#x},{:#x}] at {:02x}:{:02x}.{} -> off \
                                 {off:#x} live dword {live:#010x} has an unexpected type - \
                                 walk/bookkeeping mismatch (Stage B will refuse; read-only \
                                 placement keeps the booked range conservative)",
                                w.start, w.end, bus, dev, fun
                            );
                        }
                        // The target BAR1 is being replaced by the plan; its
                        // current range must not make the new aperture look
                        // occupied. Window equality against the claim range,
                        // or the resolved 0x14 register on the target
                        // function (belt and suspenders for bookkeeping
                        // length mismatches).
                        let on_target = seg == target.seg
                            && bus == target.bus
                            && dev == target.dev
                            && fun == target.fun;
                        let is_target = on_target && (target_bar1 == Some(w) || off == 0x14);
                        if !is_target {
                            used.push(w);
                            if !crate::ultrafast() {
                                info!(
                                    "PLATFORM-SCAN: BAR [{:#x},{:#x}] at {:02x}:{:02x}.{} -> cfg off \
                                     {:#x} ({} bit)",
                                    w.start,
                                    w.end,
                                    bus,
                                    dev,
                                    fun,
                                    off,
                                    if gran == 64 { "64" } else { "32" }
                                );
                            }
                            bars.push(BarEntry {
                                seg,
                                bus,
                                dev,
                                fun,
                                handle: *handle,
                                off_lo: off,
                                g64: gran == 64,
                                win: w,
                            });
                        }
                    }
                }
            }
            off += advance;
            i += 1;
        }
    }
    Scan { used, bridges, bars, bar_map_trusted }
}

pub(crate) fn chain_for(bridges: &[Bridge], seg: usize, bus: u8) -> Vec<Bridge> {
    let nodes: Vec<BridgeNode> = bridges.iter().map(Bridge::as_node).collect();
    bridge_chain_indices(&nodes, seg, bus)
        .into_iter()
        .map(|i| bridges[i])
        .collect()
}

/// Validate that `chain` (immediate parent first) is a real nested
/// ancestor chain for a device on `bus`: every bridge's config bus
/// matches its primary bus number, every parent covers its child's
/// bus/primary, the chain stays in one PCI segment, and each parent is
/// strictly upstream of its child.
pub(crate) fn chain_topology_valid(chain: &[Bridge], seg: usize, bus: u8) -> bool {
    let nodes: Vec<BridgeNode> = chain.iter().map(Bridge::as_node).collect();
    reswin_chain_topology_valid(&nodes, seg, bus)
}

/// Validate that `chain` is topologically valid AND anchored at a real root
/// port (`primary == 0` on single-root hosts or PCIe Root Port `is_root_port`
/// on multi-root server platforms).
pub(crate) fn chain_root_reachable(chain: &[Bridge], seg: usize, bus: u8) -> bool {
    let nodes: Vec<BridgeNode> = chain.iter().map(Bridge::as_node).collect();
    reswin_chain_root_reachable(&nodes, seg, bus)
}

pub(crate) fn effective_pool(chain: &[Bridge]) -> Option<Window> {
    let mut pool: Option<Window> = None;
    for b in chain {
        let Some(w) = b.prefetch else {
            return None;
        };
        pool = Some(match pool {
            None => w,
            Some(p) => {
                let start = p.start.max(w.start);
                let end = p.end.min(w.end);
                Window::new(start, end)?
            }
        });
    }
    pool
}

const ACPI_CRS_OSYS_WINDOWS: u64 = 0x07DF;

/// Collect the raw ACPI DSDT + all SSDT bytes. The DSDT is reached
/// through the FACP when the table tree does not carry it directly.
/// Q70: checksum status is logged per table; bad checksum tables are kept
/// but the returned `all_checksum_ok` flag forces _CRS confidence Low.
fn collect_acpi_tables() -> Result<(Vec<Vec<u8>>, bool), &'static str> {
    use crate::acpi_dump::{find_rsdp, read_u32, read_u64, AcpiMemMap};
    let Some(rsdp) = find_rsdp() else {
        return Err("no RSDP");
    };
    let mem = AcpiMemMap::snapshot();
    if !mem.available {
        info!("PLATFORM-ACPI: WARNING: UEFI memory map unavailable - ACPI pointer validation refused");
        return Err("memory map unavailable");
    }
    if !mem.ptr_ok(rsdp, 20) {
        info!("PLATFORM-ACPI: WARNING: RSDP pointer outside readable memory map");
        return Err("RSDP pointer out of range");
    }
    let rev = unsafe { *rsdp.add(15) };
    if rev >= 2 {
        if !mem.ptr_ok(rsdp, 36) {
            info!("PLATFORM-ACPI: WARNING: RSDP extended header outside readable memory map");
            return Err("RSDP range out of bounds");
        }
        let rlen = read_u32(unsafe { rsdp.add(20) }) as usize;
        if !(36..=64).contains(&rlen) || !mem.ptr_ok(rsdp, rlen) {
            info!("PLATFORM-ACPI: WARNING: RSDP extended length/range outside readable memory map");
            return Err("RSDP range out of bounds");
        }
    }
    let (legacy_ok, ext_ok, rsdp_len) =
        crate::acpi_dump::rsdp_checksum_status(rsdp, rev);
    if !legacy_ok {
        info!(
            "PLATFORM-ACPI: WARNING: RSDP legacy checksum BAD (20 bytes, rev={rev}) - log-only, _CRS policy unchanged"
        );
    } else if !crate::ultrafast() {
        info!("PLATFORM-ACPI: RSDP legacy checksum=ok (rev={rev})");
    }
    match ext_ok {
        Some(true) => {
            if !crate::ultrafast() {
                info!(
                    "PLATFORM-ACPI: RSDP extended checksum=ok (rev={rev} len={rsdp_len})"
                );
            }
        }
        Some(false) => {
            info!(
                "PLATFORM-ACPI: WARNING: RSDP extended checksum/length BAD (rev={rev} len={rsdp_len}) - log-only, _CRS policy unchanged"
            );
        }
        None => {}
    }
    let rsdt = read_u32(unsafe { rsdp.add(16) }) as u64;
    let xsdt = if rev >= 2 {
        read_u64(unsafe { rsdp.add(24) })
    } else {
        0
    };
    let (tree, width) = if xsdt != 0 {
        (xsdt, 8usize)
    } else if rsdt != 0 {
        (rsdt, 4usize)
    } else {
        return Err("no XSDT/RSDT");
    };
    if !mem.range_ok(tree, 36) {
        info!(
            "PLATFORM-ACPI: WARNING: table-of-tables @{tree:#x} outside readable memory map"
        );
        return Err("tree pointer out of range");
    }
    let len = read_u32(unsafe { (tree as *const u8).add(4) }) as usize;
    if !(36..=16 * 1024 * 1024).contains(&len) {
        info!(
            "PLATFORM-ACPI: WARNING: table-of-tables length BAD (len={len}) - log-only, _CRS policy unchanged"
        );
        return Err("tree length bad");
    }
    if !mem.range_ok(tree, len) {
        info!(
            "PLATFORM-ACPI: WARNING: table-of-tables range {len} bytes outside readable memory map"
        );
        return Err("tree range out of range");
    }
    let tree_name = if width == 8 { "XSDT" } else { "RSDT" };
    let tree_ck = crate::acpi_patch_core::checksum_ok(unsafe {
        core::slice::from_raw_parts(tree as *const u8, len)
    });
    if !tree_ck {
        info!(
            "PLATFORM-ACPI: WARNING: {tree_name} checksum BAD (len={len}) - log-only, _CRS policy unchanged"
        );
    } else if !crate::ultrafast() {
        info!("PLATFORM-ACPI: {tree_name} len={len} checksum=ok");
    }
    let total_entries = (len - 36) / width;
    const MAX_TABLES: usize = 256;
    const MAX_TABLE: usize = 16 * 1024 * 1024;
    let n = total_entries.min(MAX_TABLES);
    if total_entries > MAX_TABLES {
        info!(
            "PLATFORM-ACPI: WARNING: table tree has {total_entries} entries; only first {MAX_TABLES} used - later tables omitted"
        );
    }
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut all_checksum_ok = true;
    let mut facp: Option<u64> = None;
    let mut saw_dsdt = false;
    for i in 0..n {
        let p = unsafe { (tree as *const u8).add(36 + i * width) };
        let addr = if width == 8 {
            read_u64(p)
        } else {
            read_u32(p) as u64
        };
        if addr < 0x1000 {
            continue;
        }
        if !mem.range_ok(addr, 36) {
            info!(
                "PLATFORM-ACPI: WARNING: table tree entry[{i}]={addr:#x} outside readable memory map - skipped"
            );
            continue;
        }
        let t = addr as *const u8;
        let sig = unsafe { core::slice::from_raw_parts(t, 4) };
        if sig == b"FACP" {
            facp = Some(addr);
            let flen = read_u32(unsafe { t.add(4) }) as usize;
            let in_range = mem.range_ok(addr, 36)
                && (36..=MAX_TABLE).contains(&flen)
                && mem.range_ok(addr, flen);
            let facp_ck = in_range
                && crate::acpi_patch_core::checksum_ok(unsafe {
                    core::slice::from_raw_parts(t, flen)
                });
            if !facp_ck {
                info!(
                    "PLATFORM-ACPI: WARNING: FACP checksum/length BAD (len={flen}) - log-only, _CRS policy unchanged"
                );
            } else if !crate::ultrafast() {
                info!("PLATFORM-ACPI: FACP len={flen} checksum=ok");
            }
            continue;
        }
        if sig != b"DSDT" && sig != b"SSDT" {
            continue;
        }
        let tlen = read_u32(unsafe { t.add(4) }) as usize;
        if !(36..=MAX_TABLE).contains(&tlen) || !mem.range_ok(addr, tlen) {
            continue;
        }
        if out.len() >= MAX_TABLES {
            break;
        }
        let table = unsafe { core::slice::from_raw_parts(t, tlen) }.to_vec();
        let ck_ok = crate::acpi_patch_core::checksum_ok(&table);
        if !ck_ok {
            all_checksum_ok = false;
            info!(
                "PLATFORM-ACPI: table[{}] {} len={tlen} checksum=BAD - kept, _CRS confidence will be forced Low",
                out.len(),
                core::str::from_utf8(sig).unwrap_or("????")
            );
        } else if !crate::ultrafast() {
            info!(
                "PLATFORM-ACPI: table[{}] {} len={tlen} checksum=ok",
                out.len(),
                core::str::from_utf8(sig).unwrap_or("????")
            );
        }
        if sig == b"DSDT" {
            saw_dsdt = true;
        }
        out.push(table);
    }
    if !saw_dsdt {
        if let Some(f) = facp {
            if !mem.range_ok(f, 44) {
                info!("PLATFORM-ACPI: WARNING: FACP pointer outside readable memory map - DSDT fallback skipped");
                facp = None;
            }
        }
        if let Some(f) = facp {
            let flen = read_u32(unsafe { (f as *const u8).add(4) }) as usize;
            let flen_ok = (44..=MAX_TABLE).contains(&flen) && mem.range_ok(f, flen);
            let d32 = read_u32(unsafe { (f as *const u8).add(40) }) as u64;
            let xd = if flen_ok && flen >= 148 {
                read_u64(unsafe { (f as *const u8).add(140) })
            } else {
                0
            };
            let d = if xd != 0 { xd } else { d32 };
            if d >= 0x1000 && mem.range_ok(d, 36) {
                let t = d as *const u8;
                let sig = unsafe { core::slice::from_raw_parts(t, 4) };
                if sig == b"DSDT" {
                    let tlen = read_u32(unsafe { t.add(4) }) as usize;
                    if (36..=MAX_TABLE).contains(&tlen)
                        && mem.range_ok(d, tlen)
                        && out.len() < MAX_TABLES
                    {
                        let table = unsafe { core::slice::from_raw_parts(t, tlen) }.to_vec();
                        let ck_ok = crate::acpi_patch_core::checksum_ok(&table);
                        if !ck_ok {
                            all_checksum_ok = false;
                            info!(
                                "PLATFORM-ACPI: table[FACP-DSDT] DSDT len={tlen} checksum=BAD - kept, _CRS confidence will be forced Low"
                            );
                        } else if !crate::ultrafast() {
                            info!(
                                "PLATFORM-ACPI: table[FACP-DSDT] DSDT len={tlen} checksum=ok"
                            );
                        }
                        out.insert(0, table);
                    }
                }
            }
        }
    }
    if out.is_empty() {
        Err("no DSDT/SSDT")
    } else {
        info!(
            "PLATFORM-ACPI: checksum status: {} DSDT/SSDT table(s), all_ok={all_checksum_ok}",
            out.len()
        );
        Ok((out, all_checksum_ok))
    }
}

const MAX_SYSTEM_READ_BYTES: usize = 64 * 1024;
const MAX_MEMMAP_DESCRIPTORS: usize = 65_536;
const CRS_TRUST_ALIGN: u64 = 4096; // page granularity; planner aligns placement to demand

fn merge_addr_ranges(mut ranges: Vec<(u64, u64)>) -> Vec<(u64, u64)> {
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

/// Snapshot of the UEFI memory map at `_CRS` evaluation time.
///
/// - `readable`: [start,end) RAM / ACPI NVS / ACPI reclaim / runtime and
///   boot services ranges that host SystemMemory field reads may touch.
/// - `mmio`: [start,end) firmware-described MMIO ranges; read-only AML
///   OperationRegion(SystemMemory) fields also cover ECAM/PCIe config
///   windows on servers (e.g. Dell R7515 PCIE at 0x80000000), so reads are
///   allowed there too. Writes never occur.
/// - `occupied`: every non-MMIO memory-map range (RAM/reserved/firmware
///   data) that a `_CRS` high MMIO window must not overlap.
#[derive(Default)]
struct MemMapSnapshot {
    readable: Vec<(u64, u64)>,
    mmio: Vec<(u64, u64)>,
    occupied: Vec<(u64, u64)>,
    available: bool,
}

fn snapshot_memmap() -> MemMapSnapshot {
    use uefi::mem::memory_map::{MemoryMap as _, MemoryType};
    let Ok(mmap) = boot::memory_map(MemoryType::BOOT_SERVICES_DATA) else {
        return MemMapSnapshot::default();
    };
    let mut readable = Vec::new();
    let mut mmio = Vec::new();
    let mut occupied = Vec::new();
    let mut count = 0usize;
    for d in mmap.entries() {
        count += 1;
        if count > MAX_MEMMAP_DESCRIPTORS {
            return MemMapSnapshot::default();
        }
        let Some(len) = (d.page_count as u64).checked_mul(4096) else {
            continue;
        };
        if len == 0 {
            continue;
        }
        let Some(end) = d.phys_start.checked_add(len) else {
            continue;
        };
        let is_mmio = matches!(d.ty, MemoryType::MMIO | MemoryType::MMIO_PORT_SPACE);
        if is_mmio {
            mmio.push((d.phys_start, end));
        } else {
            occupied.push((d.phys_start, end));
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
    if count == 0 {
        return MemMapSnapshot::default();
    }
    MemMapSnapshot {
        readable: merge_addr_ranges(readable),
        mmio: merge_addr_ranges(mmio),
        occupied: merge_addr_ranges(occupied),
        available: true,
    }
}

struct EfiCrsHost<'a> {
    seg: usize,
    /// Per-BDF 256-byte config snapshots, read-only, cached for the
    /// evaluation pass. `None` caches a failed probe.
    pci_cfgs: BTreeMap<(u8, u8, u8), Option<[u8; 256]>>,
    readable: &'a [(u64, u64)],
    mmio: &'a [(u64, u64)],
    bytes_read: usize,
}

impl CrsHost for EfiCrsHost<'_> {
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
        let covered = acpi_crs_core::range_is_covered(self.readable, addr, end)
            || acpi_crs_core::range_is_covered(self.mmio, addr, end);
        if !covered {
            return Err(());
        }
        for (i, slot) in out.iter_mut().enumerate() {
            let p = (addr + i as u64) as *const u8;
            *slot = unsafe { core::ptr::read_volatile(p) };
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
        let bdf = (bus, dev, fun);
        if !self.pci_cfgs.contains_key(&bdf) {
            if self.pci_cfgs.len() >= 128 {
                return Err(());
            }
            let seg = self.seg;
            let snap = read_pci_config_snapshot(seg, bus, dev, fun);
            self.pci_cfgs.insert(bdf, snap);
        }
        let cfg = self.pci_cfgs.get(&bdf).and_then(|c| c.as_ref()).ok_or(())?;
        out.copy_from_slice(&cfg[start..end]);
        Ok(())
    }
}

fn rb_bus_match(
    rb: &uefi::proto::pci::root_bridge::PciRootBridgeIo,
    target_bus: u8,
) -> RootBridgeBusMatch {
    use uefi::proto::pci::configuration::ResourceRangeType;
    let Ok(descs) = rb.configuration() else {
        return RootBridgeBusMatch::NoBusDescriptors;
    };
    let bus_ranges: Vec<(u64, u64, u64)> = descs
        .into_iter()
        .filter(|d| d.resource_range_type == ResourceRangeType::Bus)
        .map(|d| (d.address_min, d.address_max, d.address_length))
        .collect();
    match_root_bridge_bus(&bus_ranges, target_bus)
}

fn count_segment_root_bridges(handles: &[uefi::Handle], seg: usize) -> usize {
    use uefi::proto::pci::root_bridge::PciRootBridgeIo;
    let mut count = 0usize;
    for handle in handles {
        let proto = unsafe {
            boot::open_protocol::<PciRootBridgeIo>(
                OpenProtocolParams {
                    handle: *handle,
                    agent: boot::image_handle(),
                    controller: None,
                },
                OpenProtocolAttributes::GetProtocol,
            )
        };
        if let Ok(rb) = proto {
            if rb.segment_nr() as usize == seg {
                count += 1;
            }
        }
    }
    count
}

/// Find the base bus (`_BBN`) of the `PciRootBridgeIo` handle covering
/// `target_bus` on segment `seg`, if declared via `ResourceRangeType::Bus`.
fn covering_root_bridge_base_bus(seg: usize, target_bus: u8) -> Option<u8> {
    use uefi::proto::pci::root_bridge::PciRootBridgeIo;
    let handles = boot::locate_handle_buffer(SearchType::ByProtocol(&PciRootBridgeIo::GUID)).ok()?;
    for handle in handles.iter() {
        let proto = unsafe {
            boot::open_protocol::<PciRootBridgeIo>(
                OpenProtocolParams {
                    handle: *handle,
                    agent: boot::image_handle(),
                    controller: None,
                },
                OpenProtocolAttributes::GetProtocol,
            )
        };
        let Ok(rb) = proto else { continue };
        if rb.segment_nr() as usize != seg {
            continue;
        }
        if let RootBridgeBusMatch::Covered { base_bus } = rb_bus_match(&rb, target_bus) {
            return Some(base_bus);
        }
    }
    None
}

/// Snapshot a 256-byte PCI config space through the `PciRootBridgeIo`
/// covering `bus` on segment `seg` (bus-scoped on multi-root platforms so
/// requests never go through a sibling root complex).
fn read_pci_config_rb(seg: usize, bus: u8, dev: u8, fun: u8) -> Option<[u8; 256]> {
    use uefi::proto::pci::root_bridge::PciRootBridgeIo;
    use uefi::proto::pci::PciIoAddress;
    let handles = match boot::locate_handle_buffer(SearchType::ByProtocol(&PciRootBridgeIo::GUID))
    {
        Ok(h) => h,
        Err(_) => return None,
    };
    let multi_root = count_segment_root_bridges(&handles, seg) > 1;
    for handle in handles.iter() {
        let proto = unsafe {
            boot::open_protocol::<PciRootBridgeIo>(
                OpenProtocolParams {
                    handle: *handle,
                    agent: boot::image_handle(),
                    controller: None,
                },
                OpenProtocolAttributes::GetProtocol,
            )
        };
        let Ok(mut rb) = proto else { continue };
        if rb.segment_nr() as usize != seg {
            continue;
        }
        if !root_bridge_match_allowed(rb_bus_match(&rb, bus), multi_root) {
            continue;
        }
        let mut cfg = [0u8; 256];
        let mut ok = true;
        {
            let pci = rb.pci();
            let mut off = 0usize;
            while off < 256 {
                let addr = PciIoAddress::new(bus, dev, fun).with_register(off as u8);
                match pci.read_one::<u32>(addr) {
                    Ok(v) => {
                        cfg[off..off + 4].copy_from_slice(&v.to_le_bytes());
                        off += 4;
                    }
                    Err(_) => {
                        ok = false;
                        break;
                    }
                }
            }
        }
        if ok && u32::from_le_bytes([cfg[0], cfg[1], cfg[2], cfg[3]]) != u32::MAX {
            return Some(cfg);
        }
    }
    None
}

/// Direct PciIo fallback for one BDF (used when PciRootBridgeIo is absent
/// or rejects the access).
fn read_pci_config_pciio(seg: usize, bus: u8, dev: u8, fun: u8) -> Option<[u8; 256]> {
    let handles = match boot::locate_handle_buffer(SearchType::ByProtocol(&PciIo::GUID)) {
        Ok(h) => h,
        Err(_) => return None,
    };
    for handle in handles.iter() {
        let proto = unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams {
                    handle: *handle,
                    agent: boot::image_handle(),
                    controller: None,
                },
                OpenProtocolAttributes::GetProtocol,
            )
        };
        let Ok(pci) = proto else { continue };
        if pci.get_location() != Some((seg, bus as usize, dev as usize, fun as usize)) {
            continue;
        }
        let mut cfg = [0u8; 256];
        let mut off = 0u32;
        while off < 256 {
            let v = pci.config_read_u32(off);
            cfg[off as usize..off as usize + 4].copy_from_slice(&v.to_le_bytes());
            off += 4;
        }
        if u32::from_le_bytes([cfg[0], cfg[1], cfg[2], cfg[3]]) != u32::MAX {
            return Some(cfg);
        }
    }
    None
}

fn read_pci_config_snapshot(seg: usize, bus: u8, dev: u8, fun: u8) -> Option<[u8; 256]> {
    read_pci_config_rb(seg, bus, dev, fun)
        .or_else(|| read_pci_config_pciio(seg, bus, dev, fun))
}

/// Snapshot the covering root bridge's 256-byte PCI config space.
///
/// On single-root hosts (`root_bus == 0`), preloads `00:00.0` (so `_CRS`
/// AML methods reading `PXSZ/PM*` on `PCI0` hit the snapshot). On multi-root
/// servers, resolves the covering root bridge's base bus (`_BBN` from
/// `PciRootBridgeIo` Bus descriptors, falling back to `root_bdf_hint.0`) and
/// reads `(root_bus, 0, 0)` (falling back to `root_bdf_hint` if `:00.0` is
/// unpopulated), caching the snapshot at its exact BDF rather than mislabeling
/// a sibling root complex as `00:00.0`.
fn read_root_bridge_config(
    seg: usize,
    target_bus: u8,
    root_bdf_hint: (u8, u8, u8),
) -> Option<((u8, u8, u8), [u8; 256])> {
    let root_bus = covering_root_bridge_base_bus(seg, target_bus).unwrap_or(root_bdf_hint.0);
    let primary_bdf = (root_bus, 0, 0);
    let probe = |(b, d, f): (u8, u8, u8)| -> Option<((u8, u8, u8), [u8; 256], &'static str)> {
        if let Some(cfg) = read_pci_config_rb(seg, b, d, f) {
            Some(((b, d, f), cfg, "PciRootBridgeIo"))
        } else if let Some(cfg) = read_pci_config_pciio(seg, b, d, f) {
            Some(((b, d, f), cfg, "PciIo"))
        } else {
            None
        }
    };
    let (bdf, cfg, via) = probe(primary_bdf).or_else(|| {
        if root_bus != 0 && root_bdf_hint != primary_bdf {
            probe(root_bdf_hint)
        } else {
            None
        }
    })?;
    let d60 = u32::from_le_bytes([cfg[0x60], cfg[0x61], cfg[0x62], cfg[0x63]]);
    if !crate::ultrafast() {
        info!(
            "PLATFORM-ACPI: root bridge {:02x}:{:02x}.{} config preloaded via {via} (0x60={:#010x}, PXSZ={})",
            bdf.0,
            bdf.1,
            bdf.2,
            d60,
            (d60 >> 1) & 0x3
        );
    }
    Some((bdf, cfg))
}

fn static_crs_from_tables(
    tables: &[Vec<u8>],
    bus: u8,
) -> (Confidence, Option<Window>, alloc::string::String, Option<&'static str>) {
    let mut best: Option<reswin::CrsFind> = None;
    for table in tables {
        if let Some(c) = best_static_crs(table, Some(bus)) {
            let better = match &best {
                None => true,
                Some(b) => (c.confidence, c.score) > (b.confidence, b.score),
            };
            if better {
                best = Some(c);
            }
        }
    }
    match best {
        None => (
            Confidence::Low,
            None,
            alloc::string::String::from("no _CRS"),
            None,
        ),
        Some(c) => {
            let mut note = alloc::string::String::new();
            note.push_str(if c.method { "method" } else { "name" });
            let mem_total = c
                .resources
                .iter()
                .filter(|r| matches!(r.res_type, reswin::desc::ResType::Memory))
                .count();
            let pref_total = c
                .resources
                .iter()
                .filter(|r| {
                    matches!(r.res_type, reswin::desc::ResType::Memory)
                        && matches!(r.mem, reswin::desc::MemKind::Prefetch)
                })
                .count();
            note.push_str(&alloc::format!(
                ", {mem_total} mem / {pref_total} prefetchable descriptor(s)"
            ));
            let mut declared_error = None;
            let conf = if !c.template_clean {
                note.push_str(", resource template incomplete/unclean (prefix retained, confidence Low)");
                declared_error = Some("resource template incomplete/truncated");
                Confidence::Low
            } else {
                // The static template walker is a heuristic (no AML eval,
                // no memory-map/OSYS validation): cap it at Medium so it
                // can never authorize a Stage B ceiling.
                match c.confidence {
                    Confidence::High => Confidence::Medium,
                    other => other,
                }
            };
            let pool = if conf >= Confidence::Medium {
                let wins = prefetch64_windows(&c);
                wins.into_iter().max_by_key(|w| w.len())
            } else {
                None
            };
            (conf, pool, note, declared_error)
        }
    }
}

struct CrsHint {
    conf: Confidence,
    /// Best validated evaluated high-memory window: prefetchable = High,
    /// non-prefetchable = Medium (both are automatic Stage B ceiling
    /// candidates after the trust checks pass). Static-template fallback
    /// results never carry a pool into Stage B.
    pool: Option<Window>,
    /// Shape-validated evaluated 64-bit memory windows (prefetchable or
    /// not). Also used as declaration evidence for pin-contradiction
    /// rejection.
    declared_pools: Vec<Window>,
    /// Set when `_CRS` declared windows could not be decoded/validated
    /// (malformed template or rejected qword descriptor). The pin path
    /// refuses rather than treating the missing list as "no declaration".
    declared_error: Option<&'static str>,
    /// True when the result came from the AML evaluator (not the legacy
    /// static template fallback). PlacementScan exposes validated
    /// evaluated results only.
    evaluated: bool,
    note: alloc::string::String,
}

fn force_low_for_bad_checksum(mut hint: CrsHint, tables_checksum_ok: bool) -> CrsHint {
    if !tables_checksum_ok {
        hint.conf = Confidence::Low;
        hint.pool = None;
        hint.declared_pools.clear();
        hint.declared_error = Some("ACPI table checksum invalid");
        hint.note.push_str(
            "; ACPI table checksum BAD - confidence forced Low (not usable for Stage B)",
        );
    }
    hint
}

fn crs_hint_detail(seg: usize, bus: u8, root_bdf_hint: (u8, u8, u8)) -> CrsHint {
    let (tables, tables_checksum_ok) = match collect_acpi_tables() {
        Ok(t) => t,
        Err(e) => {
            return CrsHint {
                conf: Confidence::Low,
                pool: None,
                declared_pools: Vec::new(),
                declared_error: None,
                evaluated: false,
                note: alloc::format!("tables unavailable ({e})"),
            }
        }
    };
    let memmap = snapshot_memmap();
    let cfg = read_root_bridge_config(seg, bus, root_bdf_hint);
    let have_cfg = cfg.is_some();
    let mut pci_cfgs: BTreeMap<(u8, u8, u8), Option<[u8; 256]>> = BTreeMap::new();
    if let Some((bdf, c)) = cfg {
        pci_cfgs.insert(bdf, Some(c));
    }
    let mut host = EfiCrsHost {
        seg,
        pci_cfgs,
        readable: &memmap.readable,
        mmio: &memmap.mmio,
        bytes_read: 0,
    };
    let refs: Vec<&[u8]> = tables.iter().map(|t| t.as_slice()).collect();
    let seg_u16 = u16::try_from(seg).unwrap_or(u16::MAX);
    let mut hint = match acpi_crs_core::evaluate_root_crs_seg(&refs, seg_u16, bus, &mut host, Some(ACPI_CRS_OSYS_WINDOWS)) {
        Ok(eval) => {
            let mut note = acpi_crs_core::describe(&eval);
            if !have_cfg {
                note.push_str("; root config snapshot unavailable");
            }
            if !eval.template_clean {
                note.push_str(
                    "; resource template incomplete/truncated \
                     (prefix retained, confidence Low - not usable for Stage B)",
                );
                return force_low_for_bad_checksum(
                    CrsHint {
                        conf: Confidence::Low,
                        pool: None,
                        declared_pools: Vec::new(),
                        declared_error: Some("resource template incomplete/truncated"),
                        evaluated: true,
                        note,
                    },
                    tables_checksum_ok,
                );
            }
            let mut declared_error: Option<&'static str> = None;
            let declared_pools =
                match acpi_crs_core::declared_qword_memory_windows(&eval.resources) {
                    Ok(v) => v,
                    Err(why) => {
                        note.push_str(&alloc::format!(
                            "; declared qword memory scan rejected ({why})"
                        ));
                        declared_error = Some(why);
                        Vec::new()
                    }
                };
            let validated = acpi_crs_core::validated_high_memory_window(&eval.resources);
            match validated {
                Ok(Some(win)) => {
                    let w = win.window;
                    let mut reject: Option<&str> = None;
                    if let Err(why) = acpi_crs_core::validate_trusted_pool(
                        w,
                        &memmap.occupied,
                        CRS_TRUST_ALIGN,
                    ) {
                        reject = Some(why);
                    } else if !memmap.available {
                        reject = Some("UEFI memory map unavailable");
                    } else if !have_cfg {
                        reject = Some("root bridge config snapshot unavailable");
                    } else if eval.osys_override_used
                        && eval.osys_override != Some(ACPI_CRS_OSYS_WINDOWS)
                    {
                        reject = Some("unexpected OSYS override provenance");
                    }
                    match reject {
                        None => {
                            let conf = if win.prefetchable {
                                Confidence::High
                            } else {
                                Confidence::Medium
                            };
                            if win.prefetchable {
                                note.push_str(
                                    "; validated prefetchable 64-bit high pool (OSYS/branch ok)",
                                );
                            } else {
                                note.push_str(
                                    "; validated non-prefetchable 64-bit high pool \
                                     (shape/RAM/OSYS ok; Medium-confidence auto ceiling candidate)",
                                );
                            }
                            CrsHint {
                                conf,
                                pool: Some(w),
                                declared_pools,
                                declared_error,
                                evaluated: true,
                                note,
                            }
                        }
                        Some(why) => {
                            note.push_str(&alloc::format!(
                                "; high window rejected for trust: {why} \
                                 (window {:#x}-{:#x}, {} MiB, log-only)",
                                w.start,
                                w.end,
                                w.len() / reswin::MIB
                            ));
                            CrsHint {
                                conf: Confidence::Medium,
                                pool: None,
                                declared_pools,
                                declared_error,
                                evaluated: true,
                                note,
                            }
                        }
                    }
                }
                Ok(None) => {
                    let qword_mem = eval
                        .resources
                        .iter()
                        .filter(|r| r.is_memory() && r.bits64 && r.len > 0)
                        .count();
                    if qword_mem > 0 {
                        note.push_str(
                            "; qword memory descriptor(s) not a shape-valid high window (log-only)",
                        );
                    } else {
                        note.push_str("; no qword high memory window (log-only)");
                    }
                    CrsHint {
                        conf: Confidence::Medium,
                        pool: None,
                        declared_pools,
                        declared_error,
                        evaluated: true,
                        note,
                    }
                }
                Err(why) => {
                    note.push_str(&alloc::format!(
                        "; qword high window rejected ({why}) (log-only)"
                    ));
                    CrsHint {
                        conf: Confidence::Medium,
                        pool: None,
                        declared_pools,
                        declared_error,
                        evaluated: true,
                        note,
                    }
                }
            }
        }
        Err(e) => {
            let (conf, pool, note, declared_error) = static_crs_from_tables(&tables, bus);
            let conf = match conf {
                Confidence::High => Confidence::Medium,
                other => other,
            };
            CrsHint {
                conf,
                pool,
                declared_pools: Vec::new(),
                declared_error,
                evaluated: false,
                note: alloc::format!("eval failed ({e}); static fallback: {note}"),
            }
        }
    };
    if !tables_checksum_ok {
        hint = force_low_for_bad_checksum(hint, false);
    }
    hint
}

fn classify_hint(plan: &RungPlan) {
    match plan.limit {
        Limit::None => {}
        Limit::NoAbove4G | Limit::BarDowngraded => info!(
            "PLATFORM-LIMIT: {:?} - BAR1 is below 4G or no 64-bit window exists. Enable the BIOS \
             'Above 4GB MMIO BIOS assignment' (separate from Above 4G Decoding) / Above 4G \
             Decoding; if the board has neither, a firmware/DSDT patch (ReBarUEFI/UEFIPatch) is \
             the correct layer - the loader cannot create the window.",
            plan.limit
        ),
        Limit::WindowTooSmall => info!(
            "PLATFORM-LIMIT: WindowTooSmall - the pool cannot host the advertised demand; lower \
             the advertise field or use a board with a larger 64-bit MMIO window."
        ),
        Limit::Fragmented => info!(
            "PLATFORM-LIMIT: Fragmented - total free bytes exist but no size-aligned hole; a \
             resource re-layout (Stage B experiment / BIOS) is required."
        ),
        Limit::Alignment => info!(
            "PLATFORM-LIMIT: Alignment - the BAR1 base's power-of-two factor caps the aperture; \
             move the base at the firmware/BIOS layer (or Stage B relocation when a hole exists)."
        ),
        Limit::Tamper => info!(
            "PLATFORM-LIMIT: Tamper - advertising beyond the factory domain while the select \
             stays at the factory value is refused by GSP-RM (Code 43); set select 10/11."
        ),
        Limit::BridgeNotContained => info!(
            "PLATFORM-LIMIT: BridgeNotContained - a parent window does not cover the child pool."
        ),
        Limit::Unsupported => info!(
            "PLATFORM-LIMIT: Unsupported - the target size is not advertised by this device."
        ),
        Limit::Unknown => info!(
            "PLATFORM-LIMIT: Unknown - low-confidence platform model; preflight is log-only."
        ),
    }
}

/// Host aperture from the PCI Root Bridge IO protocol's resource
/// descriptors, scoped to the root bridge covering `target_bus`.
///
/// A child bridge's programmed window is an *allocation*; these descriptors
/// are the ranges the host bridge decodes - the pool the OS arbiter can grow
/// into. Only prefetchable memory descriptors (ACPI memory type-specific
/// bits [2:1] == 3, i.e. `type_specific_flags & 0x6 == 0x6`) are returned:
/// Stage B's PF-window ceiling must never be built from non-prefetchable
/// MMIO descriptors.
///
/// Multi-root safety: when more than one `PciRootBridgeIo` exists in segment
/// `seg` or the target chain originates on a non-zero primary bus
/// (`multi_root_hint`), only handles whose `ResourceRangeType::Bus`
/// descriptors cover `target_bus` contribute to `host_pools`; sibling root
/// complexes are skipped and handles lacking Bus descriptors are refused
/// fail-closed so Stage B never borrows a pool from another root complex.
pub(crate) fn root_bridge_pools(
    seg: usize,
    target_bus: u8,
    multi_root_hint: bool,
) -> Vec<Window> {
    use uefi::proto::pci::configuration::ResourceRangeType;
    use uefi::proto::pci::root_bridge::PciRootBridgeIo;

    let mut pref = Vec::new();
    let handles = match boot::locate_handle_buffer(SearchType::ByProtocol(&PciRootBridgeIo::GUID)) {
        Ok(h) => h,
        Err(e) => {
            info!("PLATFORM-ROOTBRIDGE: locate_handle_buffer failed: {:?}", e.status());
            return Vec::new();
        }
    };
    let seg_rb_count = count_segment_root_bridges(&handles, seg);
    let multi_root = seg_rb_count > 1 || multi_root_hint;
    for handle in handles.iter() {
        let proto = unsafe {
            boot::open_protocol::<PciRootBridgeIo>(
                OpenProtocolParams {
                    handle: *handle,
                    agent: boot::image_handle(),
                    controller: None,
                },
                OpenProtocolAttributes::GetProtocol,
            )
        };
        let Ok(rb) = proto else { continue };
        if rb.segment_nr() as usize != seg {
            continue;
        }
        let Ok(descs) = rb.configuration() else { continue };
        let bus_ranges: Vec<(u64, u64, u64)> = descs
            .iter()
            .filter(|d| d.resource_range_type == ResourceRangeType::Bus)
            .map(|d| (d.address_min, d.address_max, d.address_length))
            .collect();
        let bus_match = match_root_bridge_bus(&bus_ranges, target_bus);
        if !root_bridge_match_allowed(bus_match, multi_root) {
            if !crate::ultrafast() {
                match bus_match {
                    RootBridgeBusMatch::NotCovered => info!(
                        "PLATFORM-ROOTBRIDGE: segment {seg} handle skipped for bus {target_bus:#04x} \
                         (sibling root complex bus range)"
                    ),
                    RootBridgeBusMatch::NoBusDescriptors => info!(
                        "PLATFORM-ROOTBRIDGE: segment {seg} handle excluded for bus {target_bus:#04x} \
                         (multi-root layout with no Bus descriptor - fail-closed)"
                    ),
                    RootBridgeBusMatch::Covered { .. } => unreachable!(),
                }
            }
            continue;
        }
        for d in descs {
            if d.resource_range_type != ResourceRangeType::Memory || d.address_length == 0 {
                continue;
            }
            let Some(end) = d.address_min.checked_add(d.address_length - 1) else {
                continue;
            };
            let Some(w) = Window::new(d.address_min, end) else { continue };
            let is_pref = d.type_specific_flags & 0x6 == 0x6;
            if !crate::ultrafast() {
                info!(
                    "PLATFORM-ROOTBRIDGE: segment {seg} bus {target_bus:#04x} memory {:#x}-{:#x} \
                     ({:#x} MiB) type_flags {:#04x}{}",
                    d.address_min,
                    end,
                    d.address_length >> 20,
                    d.type_specific_flags,
                    if is_pref {
                        " prefetchable"
                    } else {
                        " non-prefetchable (excluded from host_pools)"
                    }
                );
            }
            if is_pref {
                pref.push(w);
            }
        }
    }
    merge_windows(&pref)
}

/// One non-chain bridge window in the placement avoid-set, with the
/// owning bridge location for diagnostic logging.
#[derive(Clone, Copy)]
pub(crate) struct AvoidWindow {
    pub(crate) seg: usize,
    pub(crate) bus: usize,
    pub(crate) dev: usize,
    pub(crate) fun: usize,
    pub(crate) prefetch: bool,
    pub(crate) win: Window,
}

/// Everything the Stage B executor (Stage B arm) needs from one live
/// scan, taken inside the claimed window so the values are what the
/// hardware shows NOW (the Stage A preflight snapshot is pre-claim).
pub(crate) struct PlacementScan {
    /// Upstream bridge chain, immediate parent first (chain_for order).
    pub(crate) chain: Vec<Bridge>,
    /// Occupancy for placement: every endpoint BAR and bridge window
    /// (target BAR1 excluded, ancestor-chain windows excluded - the pool
    /// is not an occupant of itself), merged.
    pub(crate) used: Vec<Window>,
    /// Non-chain bridge windows (prefetch + mem) the expansion must not
    /// overlap; every target-chain ancestor is excluded because its
    /// window is a container, not an obstacle.
    pub(crate) avoid: Vec<Window>,
    /// Same entries as `avoid`, with the owning bridge and window kind so
    /// a placement refusal can name the exact blocker in the log.
    pub(crate) avoid_detail: Vec<AvoidWindow>,
    /// Endpoint BARs currently inside the innermost parent PF window (the
    /// planner's keep/reloc set): the entries `plan_placement_chain` may
    /// relocate when the host decode is disjoint around the move.
    pub(crate) behind_bars: Vec<BarEntry>,
    /// Full bridge scan (chain + non-chain) for sibling-reclaim planning.
    pub(crate) all_bridges: Vec<Bridge>,
    /// Full endpoint BAR scan (target BAR1 excluded) for descendant
    /// resource containment checks in sibling-reclaim planning.
    pub(crate) all_bars: Vec<BarEntry>,
    /// EFI root-bridge descriptors (allocations, not capacity).
    pub(crate) host_pools: Vec<Window>,
    /// `_CRS` hint (confidence + best prefetchable pool).
    pub(crate) crs_conf: Confidence,
    pub(crate) crs_pool: Option<Window>,
    /// Shape-validated evaluated 64-bit memory windows (prefetchable or
    /// not). Pin-contradiction evidence only; auto ceiling uses crs_pool.
    pub(crate) crs_declared_pools: Vec<Window>,
    /// Set when `_CRS` declared windows were malformed/untrusted to decode;
    /// the operator pin path refuses instead of skipping the check.
    pub(crate) crs_declared_error: Option<&'static str>,
    /// Live BAR walk cross-check passed (false -> Stage B refuses).
    pub(crate) bar_map_trusted: bool,
}

/// One live scan for the Stage B placement. `target_bar1` is the range
/// the placement replaces (excluded from occupancy, exactly like the
/// Stage A planner input).
pub(crate) fn placement_scan(gpu: &FoundGpu, target_bar1: Option<Window>) -> PlacementScan {
    let scan = scan(gpu, target_bar1);
    let chain = chain_for(&scan.bridges, gpu.seg, gpu.bus as u8);
    // Validate the live ancestor chain before planning; a malformed
    // multi-level chain makes the executor refuse with zero writes. The
    // ancestor windows themselves must NOT count as occupancy inside the
    // pool - free_holes would subtract the pool from itself and report no
    // space at all.
    if !chain_topology_valid(&chain, gpu.seg, gpu.bus as u8) {
        info!(
            "PLATFORM-CHAIN: topology validation failed for chain of {} bridge(s) at bus {:02x} \
             - multi-level expansion will fail closed",
            chain.len(),
            gpu.bus
        );
    }
    let used: Vec<Window> = {
        // Every target-chain ancestor PF window is a container, not an
        // occupant of itself. Chain mem (NP) windows stay in `used` as
        // obstacles; peer/non-chain bridge windows also stay.
        let ancestor: Vec<Option<Window>> = chain.iter().map(|b| b.prefetch).collect();
        scan.used
            .iter()
            .copied()
            .filter(|w| !ancestor.iter().flatten().any(|a| a == w))
            .collect()
    };
    // Avoid-set: windows owned by bridges OUTSIDE the target chain. The
    // whole chain is excluded (not just the immediate parent), otherwise
    // a grandparent's own PF window would be treated as a foreign window
    // the expansion must not swallow.
    let mut avoid: Vec<Window> = Vec::new();
    let mut avoid_detail: Vec<AvoidWindow> = Vec::new();
    for b in scan
        .bridges
        .iter()
        .filter(|b| !chain.iter().any(|c| c.same_loc(b)))
    {
        for (prefetch, win) in [(true, b.prefetch), (false, b.mem)] {
            if let Some(w) = win {
                avoid.push(w);
                avoid_detail.push(AvoidWindow {
                    seg: b.seg,
                    bus: b.bus,
                    dev: b.dev,
                    fun: b.fun,
                    prefetch,
                    win: w,
                });
            }
        }
    }
    // The behind set: endpoint BARs inside the innermost parent PF
    // window. A PF window only serves its own secondary bus, so anything
    // decoding inside it lives behind this parent - exactly the entries
    // the planner may relocate into the new innermost window.
    let behind_pool = chain.first().and_then(|b| b.prefetch);
    let behind_bars: Vec<BarEntry> = scan
        .bars
        .iter()
        .filter(|b| behind_pool.is_some_and(|p| b.win.overlaps(&p)))
        .copied()
        .collect();
    let multi_root_chain = chain.last().is_some_and(|b| b.primary != 0);
    let root_bdf_hint = chain
        .last()
        .map(|b| (b.primary, b.dev as u8, b.fun as u8))
        .unwrap_or((0, 0, 0));
    let host_pools = root_bridge_pools(gpu.seg, gpu.bus as u8, multi_root_chain);
    let hint = crs_hint_detail(gpu.seg, gpu.bus as u8, root_bdf_hint);
    // PlacementScan carries validated evaluated `_CRS` results only: the
    // static fallback and unvalidated evaluated windows never reach Stage B.
    // An evaluated pool is exposed with its confidence (prefetchable High,
    // non-prefetchable Medium); both are accepted as automatic ceiling
    // candidates after the shape/RAM/OSYS trust checks in crs_hint_detail.
    let (crs_conf, crs_pool) = if hint.evaluated {
        (hint.conf, hint.pool)
    } else {
        (Confidence::Low, None)
    };
    let crs_declared_pools = if hint.evaluated { hint.declared_pools } else { Vec::new() };
    let crs_declared_error = hint.declared_error;
    PlacementScan {
        chain,
        used,
        avoid,
        avoid_detail,
        behind_bars,
        all_bridges: scan.bridges.clone(),
        all_bars: scan.bars.clone(),
        host_pools,
        crs_conf,
        crs_pool,
        crs_declared_pools,
        crs_declared_error,
        bar_map_trusted: scan.bar_map_trusted,
    }
}

/// Pre-claim outcome of Stage A for the ReBAR arm (issue #495).
/// `preflight` stays read-only; the caller uses this verdict to skip the
/// claim+SBR+pair surgery entirely when the host-aperture plan says the
/// advertised demand cannot fit above 4 GiB.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PreflightVerdict {
    pub(crate) os_plan: Option<RungPlan>,
    /// OS demand in bytes = max(select aperture, advertise-top aperture).
    pub(crate) demand: u64,
    /// True when a DXE GCD free-MMIO descriptor at a known pool base could
    /// still reach above 4 GiB and host `demand` (Stage B gets to evaluate it).
    pub(crate) gcd_escape_possible: bool,
}

/// Run the read-only preflight for one GPU: prints the PLATFORM-*
/// diagnostics and never changes the requested pair (the old rebar_fit
/// enforce arm was removed 2026-12-16; fit detection is always on and
/// read-only). rebar_force is the separate master override that bypasses
/// all rebar risk guards and forces the plain Stage A XVE pair write.
pub(crate) fn preflight(
    pci: &PciIo,
    gpu: &FoundGpu,
    requested_select: u8,
    requested_adv: u8,
    turing: bool,
) -> PreflightVerdict {
    let no_verdict = PreflightVerdict {
        os_plan: None,
        demand: 0,
        gcd_escape_possible: false,
    };
    let Some((seg, bus, dev, fun)) = pci.get_location() else {
        info!("PLATFORM: target PciIo has no location - preflight skipped");
        return no_verdict;
    };
    let bar1_lo = pci.config_read_u32(0x14);
    let bar1_hi = pci.config_read_u32(0x18);
    let bar1_base = ((bar1_hi as u64) << 32) | u64::from(bar1_lo & 0xFFFF_FFF0);
    let bar1_len = pci
        .get_bar_attributes(1)
        .map(|(_, _, len, _)| len)
        .unwrap_or(0);
    let target_bar1 = Window::from_start_len(bar1_base, bar1_len);

    let scan = scan(gpu, target_bar1);
    let chain = chain_for(&scan.bridges, seg, bus as u8);
    let assigned = effective_pool(&chain);
    let multi_root_chain = chain.last().is_some_and(|b| b.primary != 0);
    let root_bdf_hint = chain
        .last()
        .map(|b| (b.primary, b.dev as u8, b.fun as u8))
        .unwrap_or((0, 0, 0));
    let hint = crs_hint_detail(seg, bus as u8, root_bdf_hint);
    let (crs_conf, crs_pool, crs_evaluated, crs_note) =
        (hint.conf, hint.pool, hint.evaluated, hint.note);

    // Two questions, two pools:
    //  - static: can the firmware-assigned parent window host the pair at
    //    the current base? (the assigned window is an allocation);
    //  - OS replacement: can the host aperture (root bridge descriptors)
    //    host an aligned aperture of the advertised demand? This is the
    //    question pci.sys answers during enumeration - the Z170-A field
    //    read showed a 288 MiB assigned window while Windows grew the
    //    pool to 64 GiB and delivered 32G.
    let static_pools: Vec<Window> = match assigned {
        Some(w) => alloc::vec![w],
        None => crs_pool.into_iter().collect(),
    };
    let static_conf = if assigned.is_some() {
        Confidence::High
    } else if crs_pool.is_some() {
        crs_conf
    } else {
        Confidence::Low
    };
    let efi_pools = root_bridge_pools(seg, bus as u8, multi_root_chain);
    let mut host_pools = efi_pools.clone();
    if crs_evaluated && crs_conf >= Confidence::Medium {
        if let Some(p) = crs_pool {
            info!(
                "PLATFORM-ACPI: {crs_conf:?}-confidence evaluated _CRS pool {p:?} joins the host aperture candidates"
            );
            host_pools.push(p);
            host_pools = merge_windows(&host_pools);
        }
    }
    let host_known = !host_pools.is_empty();
    let used = merge_windows(&scan.used);

    if !crate::ultrafast() {
        // Name the non-chain bridge windows sharing the host aperture: a
        // large sibling root-port reservation is the usual reason an
        // otherwise valid ReBAR demand cannot find an aligned hole.
        let mut blockers: Vec<(Window, &Bridge, bool)> = Vec::new();
        if host_known {
            for b in &scan.bridges {
                if chain.iter().any(|c| c.same_loc(b)) {
                    continue;
                }
                if let Some(w) = b.prefetch {
                    if host_pools.iter().any(|h| h.overlaps(&w)) {
                        blockers.push((w, b, true));
                    }
                }
                if let Some(w) = b.mem {
                    if host_pools.iter().any(|h| h.overlaps(&w)) {
                        blockers.push((w, b, false));
                    }
                }
            }
        }
        if !blockers.is_empty() {
            blockers.sort_by_key(|(w, _, _)| (core::cmp::Reverse(w.len()), w.start));
            let total = blockers.len();
            let mut list = alloc::string::String::new();
            for (w, b, prefetch) in blockers.iter().take(4) {
                if !list.is_empty() {
                    list.push_str("; ");
                }
                list.push_str(&alloc::format!(
                    "{:04x}:{:02x}:{:02x}.{} {} [{:#x},{:#x}] {} MiB",
                    b.seg,
                    b.bus,
                    b.dev,
                    b.fun,
                    if *prefetch { "PF" } else { "NP" },
                    w.start,
                    w.end,
                    w.len() / reswin::MIB
                ));
            }
            if total > 4 {
                list.push_str(&alloc::format!("; (+{} more)", total - 4));
            }
            info!("PLATFORM-BLOCKER: non-chain bridge window(s) inside host aperture: {list}");
        }
        for b in &chain {
            info!(
                "PLATFORM-BRIDGE: {:04x}:{:02x}:{:02x}.{} primary {:02x} covers {:02x}-{:02x} \
                 prefetch {:?}",
                b.seg, b.bus, b.dev, b.fun, b.primary, b.secondary, b.subordinate, b.prefetch
            );
        }
    }
    info!(
        "PLATFORM-WINDOW: GPU {seg:04x}:{bus:02x}:{dev:02x}.{fun} bus {bus} chain {} assigned pool {:?} \
         host aperture {:?} occupancy {} merged windows (target BAR1 {:?})",
        chain.len(),
        static_pools.first(),
        host_pools.first(),
        used.len(),
        target_bar1
    );
    info!(
        "PLATFORM-ACPI: _CRS confidence={crs_conf:?} ({crs_note}) pool {:?} - hint only; \
         config-space/root-bridge descriptors are authoritative",
        crs_pool
    );

    let pinned = crate::config::rebar_place_at_for(gpu).is_some();
    let placed = crate::config::rebar_realloc().is_some() || pinned;
    let static_input = PlanInput {
        requested_select,
        requested_adv,
        bar1_base,
        current_top_idx: 0,
        pools: &static_pools,
        used: &used,
        factory_select: 8,
        factory_adv: 2,
        turing,
        confidence: static_conf,
        allow_relocate: placed,
    };
    let static_plan = plan_rung(&static_input);

    let os_input = PlanInput {
        requested_select,
        requested_adv,
        bar1_base,
        current_top_idx: 0,
        pools: &host_pools,
        used: &used,
        factory_select: 8,
        factory_adv: 2,
        turing,
        confidence: if host_known { Confidence::High } else { Confidence::Low },
        allow_relocate: true,
    };
    let os_plan = if host_known { Some(plan_rung(&os_input)) } else { None };

    info!(
        "PLATFORM-FIT: requested select {requested_select} advertise {requested_adv} -> static \
         select {} advertise {} aperture {} MiB fits={} limit={:?} adv_clamped={} \
         select_clamped={} (base {bar1_base:#x} factor {:#x})",
        static_plan.select_idx,
        static_plan.adv_field,
        static_plan.aperture >> 20,
        static_plan.fits,
        static_plan.limit,
        static_plan.adv_clamped,
        static_plan.select_clamped,
        reswin::largest_pow2_factor(bar1_base)
    );
    match &os_plan {
        Some(p) => {
            info!(
                "PLATFORM-FIT-OS: host aperture (EFI-visible ranges; the OS arbiter may re-place - \
                 fits=false is NOT a final verdict) -> select {} advertise {} aperture {} MiB \
                 fits={} enforceable={} limit={:?} place_base={:?}",
                p.select_idx,
                p.adv_field,
                p.aperture >> 20,
                p.fits,
                p.enforceable,
                p.limit,
                p.place_base
            );
            classify_hint(p);
        }
        None => {
            info!(
                "PLATFORM-FIT-OS: host aperture unreadable (no PciRootBridgeIo descriptors) - \
                 OS re-placement unknown; the assigned window is not the capacity"
            );
            classify_hint(&static_plan);
        }
    }

    if bar1_base < FOUR_GIB && requested_adv > 2 {
        match &os_plan {
            Some(p) if p.fits => info!(
                "PLATFORM-NOTE: BAR1 base {bar1_base:#x} is below 4G, but the host aperture can \
                 host the advertised demand - Windows may re-place the BAR during enumeration \
                 (the static placement at this base is not the final placement; field: base \
                 0xc0000000 + 10/9 delivered 32G)"
            ),
            Some(p) => info!(
                "PLATFORM-NOTE: BAR1 base {bar1_base:#x} is below 4G and the host aperture cannot \
                 host the advertised demand (limit {:?}) - lower the advertise field",
                p.limit
            ),
            None => info!(
                "PLATFORM-NOTE: BAR1 base {bar1_base:#x} is below 4G; host aperture unreadable, so \
                 re-placement is unknown - check the PLATFORM-* block in the default ssdiag output in Windows"
            ),
        }
    }

    let select_size = reswin::aperture_from_idx(requested_select);
    let adv_top_size = if requested_adv > 0 && requested_adv <= 15 {
        reswin::aperture_from_idx(reswin::top_idx_from_adv(requested_adv))
    } else {
        0
    };
    let demand = select_size.max(adv_top_size);
    // Only query GCD when the pure gate candidate is already true: this is
    // the rare no-above-4G shape (#495), not the normal boot path.
    let gcd_escape_possible =
        if reswin::plan::preclaim_skip(os_plan.as_ref(), pinned, false) {
            crate::rebar_place::gcd_may_escape_low_pools(&host_pools, crs_pool, demand)
        } else {
            false
        };
    PreflightVerdict { os_plan, demand, gcd_escape_possible }
}
