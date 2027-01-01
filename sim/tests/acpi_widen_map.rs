//! Host-side tests for the #495 direct page-table mapping core
//! (`loader/src/pagetable_core.rs`): 4-level identity map install, 2 MiB/4 KiB
//! granularity, huge-page split flag preservation (U/S, NX, PAT), conflict
//! rejection, full-window verification and journaled rollback.

extern crate alloc;

#[path = "../../loader/src/pagetable_core.rs"]
mod pagetable_core;
use pagetable_core as pc;

use std::collections::HashMap;

const PML4: u64 = 0x1000;
const PDPT: u64 = 0x2000;
const PD: u64 = 0x3000;
const FIRST_ALLOC: u64 = 0x10_0000;

struct FakeMem {
    words: HashMap<u64, u64>,
    next_page: u64,
    allocs: Vec<u64>,
}

impl FakeMem {
    fn new() -> Self {
        Self {
            words: HashMap::new(),
            next_page: FIRST_ALLOC,
            allocs: Vec::new(),
        }
    }

    fn set(&mut self, table: u64, idx: u64, value: u64) {
        self.words.insert(table + idx * 8, value);
    }

    fn read(&self, addr: u64) -> u64 {
        self.words.get(&addr).copied().unwrap_or(0)
    }
}

impl pc::TableMem for FakeMem {
    fn read_u64(&mut self, addr: u64) -> u64 {
        self.read(addr)
    }

    fn write_u64(&mut self, addr: u64, value: u64) {
        self.words.insert(addr, value);
    }

    fn alloc_page(&mut self) -> Option<u64> {
        let p = self.next_page;
        self.next_page += 0x1000;
        self.allocs.push(p);
        Some(p)
    }
}

fn entry_index(at: u64) -> [u64; 4] {
    [
        (at >> 39) & 0x1ff,
        (at >> 30) & 0x1ff,
        (at >> 21) & 0x1ff,
        (at >> 12) & 0x1ff,
    ]
}

fn tables_for(base: u64) -> FakeMem {
    let mut m = FakeMem::new();
    let idx = entry_index(base);
    m.set(PML4, idx[0], PDPT | pc::PTE_PRESENT | pc::PTE_WRITABLE);
    m.set(PDPT, idx[1], PD | pc::PTE_PRESENT | pc::PTE_WRITABLE);
    m
}

fn mapped_writable(m: &FakeMem, cr3: u64, at: u64) -> bool {
    pc::identity_mapped_writable(cr3, at, |a| m.read(a))
}

fn verify(m: &FakeMem, cr3: u64, base: u64, len: u64) -> Result<u64, &'static str> {
    pc::verify_identity_range(cr3, base, len, true, |a| m.read(a))
}

#[test]
fn empty_tables_map_aligned_interior_with_2m_leaves_and_rollback() {
    let base = 0x40_0000_0000u64;
    let mut m = tables_for(base);
    assert!(!mapped_writable(&m, PML4, base));
    let txn = pc::map_identity_range(&mut m, PML4, base, 4 << 20).expect("map");
    assert_eq!(txn.mapped_2m, 2);
    assert_eq!(txn.split_1g, 0);
    assert_eq!(txn.split_2m, 0);
    // PML4->PDPT/PD already existed in this fixture; allocation is none.
    assert!(mapped_writable(&m, PML4, base));
    assert!(mapped_writable(&m, PML4, base + (4 << 20) - 0x1000));
    let checks = verify(&m, PML4, base, 4 << 20).expect("verify");
    assert!(checks >= 2);
    let leaf = pc::walk_leaf(PML4, base + 0x1234, |a| m.read(a)).unwrap();
    assert_eq!(leaf.page_size, 1 << 21);
    assert!(leaf.identity && leaf.writable);
    assert_eq!(pc::first_unmapped(PML4, base, 4 << 20, true, |a| m.read(a)), None);

    let mut txn = txn;
    assert!(pc::rollback(&mut m, &mut txn));
    assert!(!mapped_writable(&m, PML4, base));
    assert_eq!(pc::first_unmapped(PML4, base, 4 << 20, true, |a| m.read(a)), Some(base));
}

#[test]
fn missing_pml4_and_pdpt_create_tables_from_scratch() {
    let mut m = FakeMem::new();
    let base = 0x60_0000_0000u64;
    let txn = pc::map_identity_range(&mut m, PML4, base, 2 << 20).expect("map");
    assert_eq!(txn.mapped_2m, 1);
    // PML4 -> PDPT alloc, PDPT -> PD alloc.
    assert_eq!(txn.allocs.len(), 2);
    assert!(mapped_writable(&m, PML4, base));
    let mut txn = txn;
    assert!(pc::rollback(&mut m, &mut txn));
    assert!(!mapped_writable(&m, PML4, base));
    assert_eq!(m.read(PML4 + entry_index(base)[0] * 8), 0);
}

#[test]
fn unaligned_window_edges_use_4k_leaves() {
    let base = 0x40_0010_0000u64;
    let mut m = tables_for(base); // 1 MiB aligned, not 2 MiB aligned
    let len = 2 << 20;
    let txn = pc::map_identity_range(&mut m, PML4, base, len).expect("map");
    assert_eq!(txn.mapped_2m, 0);
    assert_eq!(txn.mapped_4k, 512);
    // Two PD entries (the 2 MiB window crosses a PD boundary).
    assert_eq!(txn.allocs.len(), 2);
    assert!(mapped_writable(&m, PML4, base));
    assert!(mapped_writable(&m, PML4, base + len - 0x1000));
    verify(&m, PML4, base, len).expect("verify");
    let leaf = pc::walk_leaf(PML4, base + 0x1000, |a| m.read(a)).unwrap();
    assert_eq!(leaf.page_size, 1 << 12);
    assert!(leaf.identity && leaf.writable);
    let mut txn = txn;
    assert!(pc::rollback(&mut m, &mut txn));
    assert!(!mapped_writable(&m, PML4, base));
}

#[test]
fn splitting_readonly_2m_leaf_preserves_flags_and_pat() {
    let base_2m = 0x40_0020_0000u64;
    let mut m = tables_for(base_2m);
    let idx = entry_index(base_2m);
    // Identity 2 MiB leaf, present but read-only, user+NX+PAT+NX.
    let old_flags = pc::PTE_PRESENT
        | pc::PTE_USER
        | pc::PTE_PS
        | pc::PTE_PAT_LARGE
        | pc::PTE_NX
        | pc::PTE_ACCESSED;
    let old_leaf = base_2m | old_flags;
    m.set(PD, idx[2], old_leaf);

    let target = base_2m + 0x3000;
    let txn = pc::map_identity_range(&mut m, PML4, target, 0x1000).expect("map");
    assert_eq!(txn.split_2m, 1);
    assert_eq!(txn.mapped_4k, 1);
    assert!(mapped_writable(&m, PML4, target));
    // Sibling page in the same 2 MiB range stays read-only.
    assert!(!mapped_writable(&m, PML4, base_2m + 0x9000));
    // PD entry is now a writable PT pointer preserving USER/NX and clearing PAT bit12.
    let pd_entry = m.read(PD + idx[2] * 8);
    assert_eq!(pd_entry & pc::PTE_PS, 0);
    assert_ne!(pd_entry & pc::PHYS_MASK, 0);
    assert_eq!(pd_entry & (pc::PTE_USER | pc::PTE_NX), pc::PTE_USER | pc::PTE_NX);
    assert_ne!(pd_entry & pc::PTE_WRITABLE, 0);
    assert_eq!(pd_entry & pc::PTE_PAT_LARGE, 0);
    // Target 4 KiB leaf preserves USER/NX and translates PAT bit12 -> bit7.
    let pt = pd_entry & pc::PHYS_MASK;
    let target_idx = (target >> 12) & 0x1ff;
    let leaf = m.read(pt + target_idx * 8);
    assert_eq!(leaf & pc::PHYS_MASK, target);
    assert_ne!(leaf & pc::PTE_WRITABLE, 0);
    assert_eq!(leaf & (pc::PTE_USER | pc::PTE_NX), pc::PTE_USER | pc::PTE_NX);
    assert_ne!(leaf & pc::PTE_PAT_4K, 0);
    // A sibling PTE keeps the original read-only flag shape.
    let sib = m.read(pt + ((target >> 12) + 4 & 0x1ff) * 8);
    assert_eq!(sib & pc::PTE_WRITABLE, 0);
    assert_ne!(sib & pc::PTE_PAT_4K, 0);
    assert!(verify(&m, PML4, base_2m, 2 << 20).is_err()); // siblings remain read-only

    let mut txn = txn;
    assert!(pc::rollback(&mut m, &mut txn));
    assert_eq!(m.read(PD + idx[2] * 8), old_leaf);
    assert!(!mapped_writable(&m, PML4, target));
}

#[test]
fn splitting_readonly_1g_leaf_preserves_flags_and_maps_target_2m() {
    let base_1g = 0x80_0000_0000u64;
    let mut m = tables_for(base_1g);
    let idx = entry_index(base_1g);
    let old_flags = pc::PTE_PRESENT
        | pc::PTE_USER
        | pc::PTE_PS
        | pc::PTE_PAT_LARGE
        | pc::PTE_NX;
    let old_leaf = base_1g | old_flags;
    m.set(PDPT, idx[1], old_leaf);

    let target = base_1g + (3 << 21);
    let txn = pc::map_identity_range(&mut m, PML4, target, 2 << 20).expect("map");
    assert_eq!(txn.split_1g, 1);
    assert_eq!(txn.mapped_2m, 1);
    assert!(mapped_writable(&m, PML4, target));
    // Another 2 MiB inside the split 1 GiB remains read-only.
    assert!(!mapped_writable(&m, PML4, base_1g + (4 << 21)));
    let pdpt_entry = m.read(PDPT + idx[1] * 8);
    assert_eq!(pdpt_entry & pc::PTE_PS, 0);
    assert_eq!(pdpt_entry & (pc::PTE_USER | pc::PTE_NX), pc::PTE_USER | pc::PTE_NX);
    assert_ne!(pdpt_entry & pc::PTE_WRITABLE, 0);
    let pd = pdpt_entry & pc::PHYS_MASK;
    let target_pd = m.read(pd + 3 * 8);
    assert_ne!(target_pd & pc::PTE_PS, 0);
    assert_ne!(target_pd & pc::PTE_WRITABLE, 0);
    assert_eq!(target_pd & (pc::PTE_USER | pc::PTE_NX), pc::PTE_USER | pc::PTE_NX);
    assert_ne!(target_pd & pc::PTE_PAT_LARGE, 0);
    assert_eq!(target_pd & pc::ADDR_MASK_2M, target);
    let sibling_pd = m.read(pd + 4 * 8);
    assert_ne!(sibling_pd & pc::PTE_PS, 0);
    assert_eq!(sibling_pd & pc::PTE_WRITABLE, 0);
    assert_eq!(sibling_pd & pc::ADDR_MASK_2M, base_1g + (4 << 21));

    let mut txn = txn;
    assert!(pc::rollback(&mut m, &mut txn));
    assert_eq!(m.read(PDPT + idx[1] * 8), old_leaf);
    assert!(!mapped_writable(&m, PML4, target));
}

#[test]
fn already_mapped_writable_leaf_is_a_noop() {
    let base = 0x40_0040_0000u64;
    let mut m = tables_for(base);
    let idx = entry_index(base);
    let leaf = base | pc::PTE_PRESENT | pc::PTE_WRITABLE | pc::PTE_PS;
    m.set(PD, idx[2], leaf);
    let txn = pc::map_identity_range(&mut m, PML4, base, 2 << 20).expect("map");
    assert_eq!(txn.already_mapped, 1);
    assert_eq!(txn.changes.len(), 0);
    assert_eq!(txn.allocs.len(), 0);
    assert_eq!(m.read(PD + idx[2] * 8), leaf);
}

#[test]
fn non_identity_conflict_fails_closed_and_rolls_back_partial_changes() {
    let base = 0x40_0060_0000u64;
    let mut m = tables_for(base);
    let idx = entry_index(base);
    // First 2 MiB missing (mapped), second 2 MiB identity-writable? Make
    // second non-identity present.
    let bad = base + (2 << 20);
    let bad_idx = entry_index(bad);
    m.set(PD, idx[2], 0);
    m.set(
        PD,
        bad_idx[2],
        (bad + (2 << 20)) | pc::PTE_PRESENT | pc::PTE_PS,
    );
    let err = pc::map_identity_range(&mut m, PML4, base, 4 << 20).unwrap_err();
    assert_eq!(err.error, pc::MapError::NonIdentityConflict);
    assert!(!err.txn.changes.is_empty());
    let mut txn = err.txn;
    assert!(pc::rollback(&mut m, &mut txn));
    assert!(!mapped_writable(&m, PML4, base));
    assert_eq!(m.read(PD + idx[2] * 8), 0);
}

#[test]
fn unaligned_and_high_ranges_are_rejected() {
    let mut m = tables_for(0x40_0000_0000);
    let err = pc::map_identity_range(&mut m, PML4, 0x40_0000_0123, 0x1000).unwrap_err();
    assert_eq!(err.error, pc::MapError::BadRange);
    assert!(err.txn.changes.is_empty());
    let err = pc::map_identity_range(&mut m, PML4, 1u64 << 48, 0x1000).unwrap_err();
    assert_eq!(err.error, pc::MapError::BadRange);
    // Mapping that crosses the low-canonical limit is refused before writes.
    let err = pc::map_identity_range(&mut m, PML4, (1u64 << 48) - 0x2000, 0x4000).unwrap_err();
    assert_eq!(err.error, pc::MapError::BadRange);
    assert!(err.txn.changes.is_empty());
}

#[test]
fn verify_window_catches_readonly_and_unmapped() {
    let base = 0x40_0080_0000u64;
    let mut m = tables_for(base);
    let idx = entry_index(base);
    let leaf = base | pc::PTE_PRESENT | pc::PTE_PS; // read-only identity
    m.set(PD, idx[2], leaf);
    let err = verify(&m, PML4, base, 2 << 20).unwrap_err();
    assert!(err.contains("read-only") || err.contains("non-writable"));
    let leaf = base | pc::PTE_PRESENT | pc::PTE_WRITABLE | pc::PTE_PS;
    m.set(PD, idx[2], leaf);
    assert!(verify(&m, PML4, base, 2 << 20).is_ok());
    assert_eq!(
        pc::first_unmapped(PML4, base, 2 << 20, true, |a| m.read(a)),
        None
    );
    // Non-identity leaf is flagged.
    m.set(
        PD,
        idx[2],
        (base + (2 << 20)) | pc::PTE_PRESENT | pc::PTE_WRITABLE | pc::PTE_PS,
    );
    assert!(verify(&m, PML4, base, 2 << 20).is_err());
}

struct LimitedMem {
    inner: FakeMem,
    remaining_allocs: usize,
}

impl pc::TableMem for LimitedMem {
    fn read_u64(&mut self, addr: u64) -> u64 {
        self.inner.read_u64(addr)
    }

    fn write_u64(&mut self, addr: u64, value: u64) {
        self.inner.write_u64(addr, value);
    }

    fn alloc_page(&mut self) -> Option<u64> {
        if self.remaining_allocs == 0 {
            return None;
        }
        self.remaining_allocs -= 1;
        self.inner.alloc_page()
    }
}

#[test]
fn out_of_pages_fails_closed_and_rolls_back() {
    let base = 0x60_0000_0000u64;
    let idx = entry_index(base);
    let mut m = LimitedMem {
        inner: FakeMem::new(),
        remaining_allocs: 1, // PML4->PDPT succeeds; PDPT->PD runs out of pages.
    };
    let err = pc::map_identity_range(&mut m, PML4, base, 2 << 20).unwrap_err();
    assert_eq!(err.error, pc::MapError::OutOfPages);
    assert_eq!(err.txn.allocs.len(), 1);
    assert_eq!(err.txn.changes.len(), 1);
    let mut txn = err.txn;
    assert!(pc::rollback(&mut m, &mut txn));
    assert_eq!(m.inner.read(PML4 + idx[0] * 8), 0);
    assert!(!mapped_writable(&m.inner, PML4, base));
}

#[test]
fn reserved_pml4_ps_and_corrupt_table_are_rejected() {
    let base = 0x40_0000_0000u64;
    let idx = entry_index(base);
    let mut m = FakeMem::new();
    m.set(PML4, idx[0], base | pc::PTE_PRESENT | pc::PTE_PS);
    let err = pc::map_identity_range(&mut m, PML4, base, 2 << 20).unwrap_err();
    assert_eq!(err.error, pc::MapError::ReservedPml4Ps);
    assert!(err.txn.changes.is_empty());

    let mut clean = FakeMem::new();
    for bad_cr3 in [0u64, 1u64 << 48] {
        let err = pc::map_identity_range(&mut clean, bad_cr3, base, 2 << 20).unwrap_err();
        assert_eq!(err.error, pc::MapError::CorruptTable);
        assert!(err.txn.changes.is_empty());
    }
}
