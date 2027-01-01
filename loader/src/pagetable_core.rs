//! Pure 4-level x86_64 page-table planner/mutator for the #495
//! `acpi_widen_map = direct` arm, plus a host-testable verifier.
//!
//! The loader binds [`TableMem`] to real boot-services pages and volatile
//! page-table reads; `sim/tests/acpi_widen_map.rs` binds it to a fake
//! physical memory. Contract: LA57 is off (4-level paging), all addresses
//! are in the low canonical half, and every installed leaf is an identity
//! mapping (`physical == virtual`) with present+writable at every level.
//!
//! Splitting a 1 GiB or 2 MiB leaf preserves its permission/cache/NX/PAT
//! flags. Large-page PAT lives in bit 12; when a 2 MiB leaf is split to
//! 4 KiB PTEs that bit is translated to the 4 KiB PAT bit (bit 7), never
//! left in the physical-address field.

use alloc::vec::Vec;

pub const PTE_PRESENT: u64 = 1 << 0;
pub const PTE_WRITABLE: u64 = 1 << 1;
pub const PTE_USER: u64 = 1 << 2;
pub const PTE_PWT: u64 = 1 << 3;
pub const PTE_PCD: u64 = 1 << 4;
pub const PTE_ACCESSED: u64 = 1 << 5;
pub const PTE_DIRTY: u64 = 1 << 6;
pub const PTE_PS: u64 = 1 << 7;
pub const PTE_PAT_4K: u64 = 1 << 7;
pub const PTE_GLOBAL: u64 = 1 << 8;
pub const PTE_PAT_LARGE: u64 = 1 << 12;
pub const PTE_NX: u64 = 1 << 63;

/// 52-bit physical address mask (`0x000f_ffff_ffff_f000`).
pub const PHYS_MASK: u64 = 0x000f_ffff_ffff_f000;
/// 2 MiB leaf base mask (`bits 51:21`).
pub const ADDR_MASK_2M: u64 = 0x000f_ffff_ffe0_0000;
/// 1 GiB leaf base mask (`bits 51:30`).
pub const ADDR_MASK_1G: u64 = 0x000f_ffff_c000_0000;

const PAGE_4K: u64 = 1 << 12;
const PAGE_2M: u64 = 1 << 21;
const PAGE_1G: u64 = 1 << 30;
const LOW_CANON_LIMIT: u64 = 1 << 48;

const LEAF_FLAGS_4K: u64 = PTE_PRESENT
    | PTE_WRITABLE
    | PTE_USER
    | PTE_PWT
    | PTE_PCD
    | PTE_ACCESSED
    | PTE_DIRTY
    | PTE_PAT_4K
    | PTE_GLOBAL
    | PTE_NX;
const LEAF_FLAGS_2M: u64 = PTE_PRESENT
    | PTE_WRITABLE
    | PTE_USER
    | PTE_PWT
    | PTE_PCD
    | PTE_ACCESSED
    | PTE_DIRTY
    | PTE_PS
    | PTE_PAT_LARGE
    | PTE_GLOBAL
    | PTE_NX;
const LEAF_FLAGS_1G: u64 = LEAF_FLAGS_2M;
const PTR_FLAGS: u64 = PTE_PRESENT
    | PTE_WRITABLE
    | PTE_USER
    | PTE_PWT
    | PTE_PCD
    | PTE_ACCESSED
    | PTE_DIRTY
    | PTE_NX;

/// Physical memory operations used by the mapper. `alloc_page` must return
/// a zero-filled, 4 KiB-aligned, low-canonical identity-mapped physical page
/// (the loader's boot-services allocation does; the test model does too).
pub trait TableMem {
    fn read_u64(&mut self, addr: u64) -> u64;
    fn write_u64(&mut self, addr: u64, value: u64);
    fn alloc_page(&mut self) -> Option<u64>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapError {
    BadRange,
    ReservedPml4Ps,
    CorruptTable,
    NonIdentityConflict,
    OutOfPages,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MappingChange {
    pub addr: u64,
    pub old: u64,
    pub new: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MappingTxn {
    pub cr3: u64,
    pub base: u64,
    pub len: u64,
    pub changes: Vec<MappingChange>,
    pub allocs: Vec<u64>,
    pub mapped_4k: u64,
    pub mapped_2m: u64,
    pub split_1g: u64,
    pub split_2m: u64,
    pub already_mapped: u64,
}

impl MappingTxn {
    fn new(cr3: u64, base: u64, len: u64) -> Self {
        Self {
            cr3,
            base,
            len,
            changes: Vec::new(),
            allocs: Vec::new(),
            mapped_4k: 0,
            mapped_2m: 0,
            split_1g: 0,
            split_2m: 0,
            already_mapped: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapFailure {
    pub error: MapError,
    pub txn: MappingTxn,
}

fn entry_addr(table: u64, idx: u64) -> u64 {
    table + (idx & 0x1ff) * 8
}

fn read_entry<M: TableMem>(mem: &mut M, table: u64, idx: u64) -> Result<u64, MapError> {
    if table == 0 || table & (PAGE_4K - 1) != 0 || table >> 48 != 0 {
        return Err(MapError::CorruptTable);
    }
    Ok(mem.read_u64(entry_addr(table, idx)))
}

fn record_write<M: TableMem>(
    mem: &mut M,
    txn: &mut MappingTxn,
    addr: u64,
    new: u64,
) {
    let old = mem.read_u64(addr);
    if old != new {
        mem.write_u64(addr, new);
        txn.changes.push(MappingChange { addr, old, new });
    }
}

fn alloc_table<M: TableMem>(mem: &mut M, txn: &mut MappingTxn) -> Result<u64, MapError> {
    let page = mem.alloc_page().ok_or(MapError::OutOfPages)?;
    txn.allocs.push(page);
    if page == 0 || page & (PAGE_4K - 1) != 0 || page >> 48 != 0 {
        return Err(MapError::CorruptTable);
    }
    for i in 0..512u64 {
        mem.write_u64(page + i * 8, 0);
    }
    Ok(page)
}

/// Ensure an existing non-leaf pointer has present+writable set (needed so
/// the final identity-writable walk passes at every level). Preserves all
/// other flags.
fn ensure_pointer_w<M: TableMem>(
    mem: &mut M,
    txn: &mut MappingTxn,
    addr: u64,
    entry: u64,
) -> u64 {
    if entry & PTE_PRESENT != 0 && entry & PTE_WRITABLE == 0 {
        let new = entry | PTE_WRITABLE;
        record_write(mem, txn, addr, new);
        new
    } else {
        entry
    }
}

/// Return the child table address from a present non-leaf entry, creating a
/// zeroed child when the entry is not present. Ensures the pointer entry is
/// present+writable.
fn child_or_alloc<M: TableMem>(
    mem: &mut M,
    txn: &mut MappingTxn,
    table: u64,
    idx: u64,
    create: bool,
) -> Result<u64, MapError> {
    let addr = entry_addr(table, idx);
    let entry = mem.read_u64(addr);
    if entry & PTE_PRESENT == 0 {
        if !create {
            return Err(MapError::CorruptTable);
        }
        let child = alloc_table(mem, txn)?;
        let new = child | PTE_PRESENT | PTE_WRITABLE;
        record_write(mem, txn, addr, new);
        return Ok(child);
    }
    if entry & PTE_PS != 0 {
        return Err(MapError::ReservedPml4Ps);
    }
    let entry = ensure_pointer_w(mem, txn, addr, entry);
    let child = entry & PHYS_MASK;
    if child == 0 || child & (PAGE_4K - 1) != 0 {
        return Err(MapError::CorruptTable);
    }
    Ok(child)
}

fn translate_2m_flags_to_4k(flags_2m: u64) -> u64 {
    let mut out = flags_2m & (LEAF_FLAGS_2M & !PTE_PS & !PTE_PAT_LARGE);
    if flags_2m & PTE_PAT_LARGE != 0 {
        out |= PTE_PAT_4K;
    }
    out & LEAF_FLAGS_4K
}

fn split_2m_leaf<M: TableMem>(
    mem: &mut M,
    txn: &mut MappingTxn,
    pd: u64,
    pd_idx: u64,
    old_leaf: u64,
    base_2m: u64,
) -> Result<u64, MapError> {
    let pt = alloc_table(mem, txn)?;
    let leaf_flags = translate_2m_flags_to_4k(old_leaf);
    let base = old_leaf & ADDR_MASK_2M;
    if base != base_2m {
        return Err(MapError::NonIdentityConflict);
    }
    for i in 0..512u64 {
        let phys = base + i * PAGE_4K;
        mem.write_u64(pt + i * 8, phys | leaf_flags);
    }
    let ptr = pt | (old_leaf & (PTR_FLAGS & !PTE_WRITABLE)) | PTE_PRESENT | PTE_WRITABLE;
    record_write(mem, txn, entry_addr(pd, pd_idx), ptr);
    txn.split_2m += 1;
    Ok(pt)
}

fn split_1g_leaf<M: TableMem>(
    mem: &mut M,
    txn: &mut MappingTxn,
    pdpt: u64,
    pdpt_idx: u64,
    old_leaf: u64,
    base_1g: u64,
) -> Result<u64, MapError> {
    let pd = alloc_table(mem, txn)?;
    let base = old_leaf & ADDR_MASK_1G;
    if base != base_1g {
        return Err(MapError::NonIdentityConflict);
    }
    let leaf_flags = old_leaf & LEAF_FLAGS_1G;
    for i in 0..512u64 {
        let phys = base + i * PAGE_2M;
        mem.write_u64(pd + i * 8, phys | leaf_flags);
    }
    let ptr = pd | (old_leaf & (PTR_FLAGS & !PTE_WRITABLE)) | PTE_PRESENT | PTE_WRITABLE;
    record_write(mem, txn, entry_addr(pdpt, pdpt_idx), ptr);
    txn.split_1g += 1;
    Ok(pd)
}

fn walk_to_pdpt<M: TableMem>(
    mem: &mut M,
    txn: &mut MappingTxn,
    cur: u64,
) -> Result<(u64, u64), MapError> {
    let pml4 = txn.cr3 & PHYS_MASK;
    let pml4_idx = (cur >> 39) & 0x1ff;
    let pml4_entry = read_entry(mem, pml4, pml4_idx)?;
    if pml4_entry & PTE_PRESENT != 0 && pml4_entry & PTE_PS != 0 {
        return Err(MapError::ReservedPml4Ps);
    }
    let pdpt = child_or_alloc(mem, txn, pml4, pml4_idx, true)?;
    let pdpt_idx = (cur >> 30) & 0x1ff;
    Ok((pdpt, pdpt_idx))
}

fn walk_pd<M: TableMem>(
    mem: &mut M,
    txn: &mut MappingTxn,
    cur: u64,
    create_pd_when_missing: bool,
) -> Result<Option<(u64, u64)>, MapError> {
    let (pdpt, pdpt_idx) = walk_to_pdpt(mem, txn, cur)?;
    let pdpt_addr = entry_addr(pdpt, pdpt_idx);
    let entry1 = mem.read_u64(pdpt_addr);
    let base_1g = cur & !(PAGE_1G - 1);
    if entry1 & PTE_PRESENT != 0 && entry1 & PTE_PS != 0 {
        if (entry1 & ADDR_MASK_1G) != base_1g {
            return Err(MapError::NonIdentityConflict);
        }
        if entry1 & PTE_WRITABLE != 0 {
            // Whole 1 GiB identity+writable: every page inside is covered.
            return Ok(None);
        }
        let pd = split_1g_leaf(mem, txn, pdpt, pdpt_idx, entry1, base_1g)?;
        return Ok(Some((pd, (cur >> 21) & 0x1ff)));
    }
    if entry1 & PTE_PRESENT == 0 {
        if !create_pd_when_missing {
            return Err(MapError::CorruptTable);
        }
        let pd = alloc_table(mem, txn)?;
        let new = pd | PTE_PRESENT | PTE_WRITABLE;
        record_write(mem, txn, pdpt_addr, new);
        return Ok(Some((pd, (cur >> 21) & 0x1ff)));
    }
    let entry1 = ensure_pointer_w(mem, txn, pdpt_addr, entry1);
    let pd = entry1 & PHYS_MASK;
    if pd == 0 || pd & (PAGE_4K - 1) != 0 {
        return Err(MapError::CorruptTable);
    }
    Ok(Some((pd, (cur >> 21) & 0x1ff)))
}

fn map_2m<M: TableMem>(mem: &mut M, txn: &mut MappingTxn, cur: u64) -> Result<(), MapError> {
    let Some((pd, pd_idx)) = walk_pd(mem, txn, cur, true)? else {
        txn.already_mapped += 1;
        return Ok(());
    };
    let pd_addr = entry_addr(pd, pd_idx);
    let entry = mem.read_u64(pd_addr);
    if entry & PTE_PRESENT == 0 {
        let new = (cur & ADDR_MASK_2M) | PTE_PRESENT | PTE_WRITABLE | PTE_PS;
        record_write(mem, txn, pd_addr, new);
        txn.mapped_2m += 1;
        return Ok(());
    }
    if entry & PTE_PS != 0 {
        if (entry & ADDR_MASK_2M) != (cur & !(PAGE_2M - 1)) {
            return Err(MapError::NonIdentityConflict);
        }
        if entry & PTE_WRITABLE != 0 {
            txn.already_mapped += 1;
            return Ok(());
        }
        record_write(mem, txn, pd_addr, entry | PTE_WRITABLE);
        txn.mapped_2m += 1;
        return Ok(());
    }
    // Existing PT pointer: map all 512 4 KiB entries inside this 2 MiB range.
    let entry = ensure_pointer_w(mem, txn, pd_addr, entry);
    let pt = entry & PHYS_MASK;
    if pt == 0 || pt & (PAGE_4K - 1) != 0 {
        return Err(MapError::CorruptTable);
    }
    let base_2m = cur & !(PAGE_2M - 1);
    for i in 0..512u64 {
        map_4k_leaf(mem, txn, pt, base_2m + i * PAGE_4K)?;
    }
    Ok(())
}

fn map_4k_leaf<M: TableMem>(
    mem: &mut M,
    txn: &mut MappingTxn,
    pt: u64,
    at: u64,
) -> Result<(), MapError> {
    let idx = (at >> 12) & 0x1ff;
    let addr = entry_addr(pt, idx);
    let entry = mem.read_u64(addr);
    let expected = at & PHYS_MASK;
    if entry & PTE_PRESENT == 0 {
        record_write(mem, txn, addr, expected | PTE_PRESENT | PTE_WRITABLE);
        txn.mapped_4k += 1;
        return Ok(());
    }
    if (entry & PHYS_MASK) != expected {
        return Err(MapError::NonIdentityConflict);
    }
    if entry & PTE_WRITABLE != 0 {
        txn.already_mapped += 1;
        return Ok(());
    }
    record_write(mem, txn, addr, entry | PTE_WRITABLE);
    txn.mapped_4k += 1;
    Ok(())
}

fn map_4k<M: TableMem>(mem: &mut M, txn: &mut MappingTxn, cur: u64) -> Result<(), MapError> {
    let Some((pd, pd_idx)) = walk_pd(mem, txn, cur, true)? else {
        txn.already_mapped += 1;
        return Ok(());
    };
    let pd_addr = entry_addr(pd, pd_idx);
    let entry = mem.read_u64(pd_addr);
    let base_2m = cur & !(PAGE_2M - 1);
    let pt = if entry & PTE_PRESENT == 0 {
        let pt = alloc_table(mem, txn)?;
        let new = pt | PTE_PRESENT | PTE_WRITABLE;
        record_write(mem, txn, pd_addr, new);
        pt
    } else if entry & PTE_PS != 0 {
        if (entry & ADDR_MASK_2M) != base_2m {
            return Err(MapError::NonIdentityConflict);
        }
        if entry & PTE_WRITABLE != 0 {
            txn.already_mapped += 1;
            return Ok(());
        }
        split_2m_leaf(mem, txn, pd, pd_idx, entry, base_2m)?
    } else {
        let entry = ensure_pointer_w(mem, txn, pd_addr, entry);
        let pt = entry & PHYS_MASK;
        if pt == 0 || pt & (PAGE_4K - 1) != 0 {
            return Err(MapError::CorruptTable);
        }
        pt
    };
    map_4k_leaf(mem, txn, pt, cur)
}

/// Install identity+writable 4-level mappings over `[base, base+len)`.
/// The interior is mapped with 2 MiB leaves where aligned and 4 KiB leaves
/// at the edges; existing identity read-only leaves are made writable or
/// split (preserving permission/cache/PAT/NX flags); non-identity conflict
/// leaves fail closed. On error the returned [`MapFailure::txn`] contains
/// every change made so far so the caller can call [`rollback`] and free
/// `txn.allocs`.
pub fn map_identity_range<M: TableMem>(
    mem: &mut M,
    cr3: u64,
    base: u64,
    len: u64,
) -> Result<MappingTxn, MapFailure> {
    let fail = |error, txn| MapFailure { error, txn };
    let mut txn = MappingTxn::new(cr3, base, len);
    if len == 0 {
        return Ok(txn);
    }
    if base & (PAGE_4K - 1) != 0 || len & (PAGE_4K - 1) != 0 {
        return Err(fail(MapError::BadRange, txn));
    }
    let Some(end) = base.checked_add(len) else {
        return Err(fail(MapError::BadRange, txn));
    };
    if base >= LOW_CANON_LIMIT || end > LOW_CANON_LIMIT {
        return Err(fail(MapError::BadRange, txn));
    }
    let mut cur = base;
    while cur < end {
        let remaining = end - cur;
        let res = if remaining >= PAGE_2M && cur & (PAGE_2M - 1) == 0 {
            map_2m(mem, &mut txn, cur).map(|_| PAGE_2M)
        } else {
            map_4k(mem, &mut txn, cur).map(|_| PAGE_4K)
        };
        match res {
            Ok(step) => cur += step,
            Err(error) => return Err(fail(error, txn)),
        }
    }
    Ok(txn)
}

/// Restore every recorded entry in reverse order and verify each readback.
/// Caller must flush TLB before freeing `txn.allocs`.
pub fn rollback<M: TableMem>(mem: &mut M, txn: &mut MappingTxn) -> bool {
    let mut ok = true;
    for ch in txn.changes.iter().rev() {
        mem.write_u64(ch.addr, ch.old);
    }
    for ch in txn.changes.iter().rev() {
        if mem.read_u64(ch.addr) != ch.old {
            ok = false;
        }
    }
    txn.changes.clear();
    ok
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WalkLeaf {
    pub page_size: u64,
    pub entry: u64,
    pub writable: bool,
    pub identity: bool,
}

/// Walk one low-canonical address through 4-level page tables and report the
/// leaf. Returns None for any missing/non-present level, reserved PML4 PS,
/// or high address. Does not reject read-only or non-identity leaves; the
/// caller decides via the returned flags.
pub fn walk_leaf(
    cr3: u64,
    at: u64,
    mut read_entry: impl FnMut(u64) -> u64,
) -> Option<WalkLeaf> {
    if at >> 48 != 0 {
        return None;
    }
    let pml4_phys = cr3 & PHYS_MASK;
    if pml4_phys == 0 || pml4_phys & (PAGE_4K - 1) != 0 {
        return None;
    }
    let e4 = read_entry(pml4_phys + (((at >> 39) & 0x1ff) << 3));
    if e4 & PTE_PRESENT == 0 || e4 & PTE_PS != 0 {
        return None;
    }
    let pdpt = e4 & PHYS_MASK;
    if pdpt == 0 || pdpt & (PAGE_4K - 1) != 0 {
        return None;
    }
    let e3 = read_entry(pdpt + (((at >> 30) & 0x1ff) << 3));
    if e3 & PTE_PRESENT == 0 {
        return None;
    }
    if e3 & PTE_PS != 0 {
        let flags = e3 & !ADDR_MASK_1G;
        let writable = flags & PTE_WRITABLE != 0;
        let identity = (e3 & ADDR_MASK_1G) == (at & !(PAGE_1G - 1));
        return Some(WalkLeaf {
            page_size: PAGE_1G,
            entry: e3,
            writable,
            identity,
        });
    }
    let pd = e3 & PHYS_MASK;
    if pd == 0 || pd & (PAGE_4K - 1) != 0 {
        return None;
    }
    let e2 = read_entry(pd + (((at >> 21) & 0x1ff) << 3));
    if e2 & PTE_PRESENT == 0 {
        return None;
    }
    if e2 & PTE_PS != 0 {
        let writable = e2 & PTE_WRITABLE != 0;
        let identity = (e2 & ADDR_MASK_2M) == (at & !(PAGE_2M - 1));
        return Some(WalkLeaf {
            page_size: PAGE_2M,
            entry: e2,
            writable,
            identity,
        });
    }
    let pt = e2 & PHYS_MASK;
    if pt == 0 || pt & (PAGE_4K - 1) != 0 {
        return None;
    }
    let e1 = read_entry(pt + (((at >> 12) & 0x1ff) << 3));
    if e1 & PTE_PRESENT == 0 {
        return None;
    }
    let writable = e1 & PTE_WRITABLE != 0;
    let identity = (e1 & PHYS_MASK) == (at & PHYS_MASK);
    Some(WalkLeaf {
        page_size: PAGE_4K,
        entry: e1,
        writable,
        identity,
    })
}

/// Identity+writable at every level for 4-level paging (LA57 must be off).
pub fn identity_mapped_writable(
    cr3: u64,
    at: u64,
    mut read_entry: impl FnMut(u64) -> u64,
) -> bool {
    let pml4_entry = {
        if at >> 48 != 0 {
            return false;
        }
        let pml4_phys = cr3 & PHYS_MASK;
        if pml4_phys == 0 || pml4_phys & (PAGE_4K - 1) != 0 {
            return false;
        }
        let e4 = read_entry(pml4_phys + (((at >> 39) & 0x1ff) << 3));
        if e4 & (PTE_PRESENT | PTE_WRITABLE) != (PTE_PRESENT | PTE_WRITABLE)
            || e4 & PTE_PS != 0
        {
            return false;
        }
        e4
    };
    let pdpt = pml4_entry & PHYS_MASK;
    if pdpt == 0 || pdpt & (PAGE_4K - 1) != 0 {
        return false;
    }
    let e3 = read_entry(pdpt + (((at >> 30) & 0x1ff) << 3));
    if e3 & (PTE_PRESENT | PTE_WRITABLE) != (PTE_PRESENT | PTE_WRITABLE) {
        return false;
    }
    if e3 & PTE_PS != 0 {
        return (e3 & ADDR_MASK_1G) == (at & !(PAGE_1G - 1));
    }
    let pd = e3 & PHYS_MASK;
    if pd == 0 || pd & (PAGE_4K - 1) != 0 {
        return false;
    }
    let e2 = read_entry(pd + (((at >> 21) & 0x1ff) << 3));
    if e2 & (PTE_PRESENT | PTE_WRITABLE) != (PTE_PRESENT | PTE_WRITABLE) {
        return false;
    }
    if e2 & PTE_PS != 0 {
        return (e2 & ADDR_MASK_2M) == (at & !(PAGE_2M - 1));
    }
    let pt = e2 & PHYS_MASK;
    if pt == 0 || pt & (PAGE_4K - 1) != 0 {
        return false;
    }
    let e1 = read_entry(pt + (((at >> 12) & 0x1ff) << 3));
    e1 & (PTE_PRESENT | PTE_WRITABLE) == (PTE_PRESENT | PTE_WRITABLE)
        && (e1 & PHYS_MASK) == (at & PHYS_MASK)
}

/// Full-window verification without touching MMIO: uses huge-page leaves to
/// check 2 MiB / 1 GiB chunks in one walk and falls back to per-4 KiB walks
/// when the leaf granularity is smaller. Returns the number of sampled leaf
/// checks performed.
pub fn verify_identity_range(
    cr3: u64,
    base: u64,
    len: u64,
    require_writable: bool,
    mut read_entry: impl FnMut(u64) -> u64,
) -> Result<u64, &'static str> {
    if len == 0 {
        return Ok(0);
    }
    if base & (PAGE_4K - 1) != 0 || len & (PAGE_4K - 1) != 0 {
        return Err("range not 4 KiB aligned");
    }
    let end = base.checked_add(len).ok_or("range overflow")?;
    let mut cur = base;
    let mut checks = 0u64;
    while cur < end {
        let leaf = walk_leaf(cr3, cur, &mut read_entry);
        let Some(leaf) = leaf else {
            return Err("unmapped or malformed page-table entry");
        };
        if !leaf.identity {
            return Err("non-identity leaf in window");
        }
        let writable_ok = !require_writable || leaf.writable;
        if !writable_ok {
            return Err("read-only leaf in window");
        }
        if require_writable {
            if !identity_mapped_writable(cr3, cur, &mut read_entry) {
                return Err("non-writable path at an upper level");
            }
        }
        checks += 1;
        let step = match leaf.page_size {
            PAGE_1G => {
                if cur & (PAGE_1G - 1) != 0 {
                    PAGE_4K
                } else {
                    PAGE_1G
                }
            }
            PAGE_2M => {
                if cur & (PAGE_2M - 1) != 0 {
                    PAGE_4K
                } else {
                    PAGE_2M
                }
            }
            _ => PAGE_4K,
        };
        let step = step.min(end - cur);
        cur += step;
    }
    Ok(checks)
}

/// Find the first non-identity or missing leaf in `[base, base+len)` and
/// return its address. Used for diagnostics/tests.
#[allow(dead_code)]
pub fn first_unmapped(
    cr3: u64,
    base: u64,
    len: u64,
    require_writable: bool,
    mut read_entry: impl FnMut(u64) -> u64,
) -> Option<u64> {
    if len == 0 || base & (PAGE_4K - 1) != 0 || len & (PAGE_4K - 1) != 0 {
        return Some(base);
    }
    let end = base.checked_add(len)?;
    let mut cur = base;
    while cur < end {
        let ok = walk_leaf(cr3, cur, &mut read_entry).is_some_and(|l| {
            l.identity
                && (!require_writable || l.writable)
                && (!require_writable
                    || identity_mapped_writable(cr3, cur, &mut read_entry))
        });
        if !ok {
            return Some(cur);
        }
        cur += PAGE_4K;
    }
    None
}
