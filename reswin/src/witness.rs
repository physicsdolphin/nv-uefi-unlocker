//! Pure verdict logic and page-table gate for the Stage B
//! new-BAR1-address VRAM marker witness (`docs/evidence/rebar-place-96g-hang-1216/`).
//!
//! Why this exists: after the Stage B dance every config-space write and
//! readback can be green while the new BAR1 base sits in a hole the host
//! root complex does not decode (the 96 GiB pin hang). The loader's
//! witness therefore touches the new BAR1 aperture directly: save the
//! original u32 at BAR1 offset 0, write a marker, read it back, restore
//! the saved word, and verify the restore readback. The I/O lives in
//! `loader/src/rebar_place.rs`; this module is the host-testable decision
//! (the `tx`/sim side exercises the exact same function).
//!
//! The loader reaches the new base through CPU identity-mapped MMIO
//! (`read_volatile`/`write_volatile`), not through PciIo: EDK2's per-BAR
//! PciIo path translates through the firmware-cached BAR base (stale
//! after a config-space move) and the PciIo pass-through BAR is rejected
//! by `RootBridgeIoCheckParameter` whenever the new base lies outside the
//! firmware-allocated root-bridge apertures (Z170-A's verified Stage B
//! bench places BAR1 at 0x2000000000 while its EFI root-bridge windows
//! stop at 0x2fefffffff). Before touching the address the loader walks
//! the live 4-level page tables (LA57 off) with
//! [`identity_mapped_writable_with`] so an unmapped base fails closed
//! instead of faulting.

/// Marker written at BAR1 offset 0. Choice:
/// - not `0x0000_0000` / `0xffff_ffff`: dead/unmapped PCIe reads and
///   unprogrammed memory commonly return all-zero or all-ones, so those
///   values could not distinguish a real store from a stale readback;
/// - not a `0xBADExxxx` / `0xBADFxxxx` NVIDIA poison signature (those
///   classify PRIV/UNDEC/floor-swept register reads, not framebuffer);
/// - patterned, non-symmetric halves (`A5C3_5A3C`): a byte-swapped,
///   truncated, or bit-stuck path fails the equality test instead of
///   accidentally matching a plausible pixel/register default.
pub const MARKER: u32 = 0xA5C3_5A3C;

/// Marker to write given the original word at BAR1 offset 0. If the
/// pre-existing value already equals [`MARKER`], writing the same value
/// would make the readback match whether or not the store landed; use
/// the bitwise complement instead (guaranteed different from `saved`,
/// same non-zero/non-ALL-ONES/patterned properties).
pub const fn marker_for(saved: u32) -> u32 {
    if saved == MARKER {
        !MARKER
    } else {
        MARKER
    }
}

/// Outcome of the marker protocol's pure decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Saved read, marker write/readback, and restore readback all
    /// verified. The new BAR1 address decoded the store.
    Pass,
    /// Initial checked read of BAR1 offset 0 failed; nothing was written.
    ReadFailed,
    /// The marker equals the saved value (the caller bypassed
    /// [`marker_for`]): the readback cannot prove the store landed.
    /// Fail closed.
    MarkerUninformative { saved: u32, marker: u32 },
    /// Marker readback was unreadable or differed from the marker, but
    /// the original word was restored and verified.
    MarkerMismatch {
        saved: u32,
        marker: u32,
        readback: Option<u32>,
    },
    /// Restore readback was unreadable or differed from the saved value:
    /// the marker may remain in VRAM. Highest-priority failure (the
    /// caller must log loudly and still reject so placement rolls back).
    RestoreMismatch {
        saved: u32,
        marker: u32,
        marker_readback: Option<u32>,
        restored: Option<u32>,
    },
}

impl Verdict {
    /// True only when the witness proves the marker store and restore.
    pub const fn passed(self) -> bool {
        matches!(self, Verdict::Pass)
    }
}

/// 52-bit physical / page-table address mask (`0x000f_ffff_ffff_f000`),
/// stripping flag bits and the 12-bit page offset.
pub const PHYS_ADDR_MASK: u64 = 0x000f_ffff_ffff_f000;

const PTE_PRESENT: u64 = 1 << 0;
const PTE_WRITABLE: u64 = 1 << 1;
const PTE_PS: u64 = 1 << 7;

fn leaf_identity(entry: u64, at: u64, page_size: u64) -> bool {
    // Identity means the leaf's physical page base equals the virtual
    // page base; strip the within-page offset from the virtual address.
    (entry & PHYS_ADDR_MASK) == (at & !(page_size - 1))
}

/// True iff the low-half virtual address `at` is identity-mapped and
/// writable by a 4-level (LA57-off) x86_64 page table rooted at `cr3`.
///
/// `read_entry` receives the physical address of a page-table entry and
/// returns its raw u64 value (the loader binds it to volatile reads; host
/// tests bind it to a fake table). CR3 low flag/PCID bits and high bits
/// are masked with [`PHYS_ADDR_MASK`].
///
/// The caller must have verified CR4.LA57 == 0: this walker assumes
/// 4-level paging (PML4 -> PDPT -> PD -> PT). At every level the entry
/// must be present and writable (`bits 1:0 == 0b11`); large pages are
/// recognized by PS (bit 7) at the PDPT (1 GiB) and PD (2 MiB) levels,
/// and the leaf's physical base must equal its virtual page base. A
/// PML4 entry with PS set is rejected (reserved there). Addresses outside
/// the low canonical half (`at >> 48 != 0`) are rejected before any
/// table read.
pub fn identity_mapped_writable_with(
    cr3: u64,
    at: u64,
    read_entry: impl FnMut(u64) -> u64,
) -> bool {
    identity_mapped_with(cr3, at, true, read_entry)
}

/// Like [`identity_mapped_writable_with`], but `require_writable = false`
/// accepts read-only present identity mappings (used for ECAM/ACPI table
/// probes where the caller only reads). The identity leaf requirement and
/// the 4-level/LA57-off contract are unchanged.
pub fn identity_mapped_with(
    cr3: u64,
    at: u64,
    require_writable: bool,
    mut read_entry: impl FnMut(u64) -> u64,
) -> bool {
    if at >> 48 != 0 {
        return false;
    }
    let need = if require_writable {
        PTE_PRESENT | PTE_WRITABLE
    } else {
        PTE_PRESENT
    };
    let mut table = cr3 & PHYS_ADDR_MASK;
    // PML4: bit 7 is reserved (no 512 GiB page).
    let e4 = read_entry(table + (((at >> 39) & 0x1ff) << 3));
    if e4 & need != need || e4 & PTE_PS != 0 {
        return false;
    }
    table = e4 & PHYS_ADDR_MASK;
    // PDPT: PS=1 is a 1 GiB leaf.
    let e3 = read_entry(table + (((at >> 30) & 0x1ff) << 3));
    if e3 & need != need {
        return false;
    }
    if e3 & PTE_PS != 0 {
        return leaf_identity(e3, at, 1 << 30);
    }
    table = e3 & PHYS_ADDR_MASK;
    // PD: PS=1 is a 2 MiB leaf.
    let e2 = read_entry(table + (((at >> 21) & 0x1ff) << 3));
    if e2 & need != need {
        return false;
    }
    if e2 & PTE_PS != 0 {
        return leaf_identity(e2, at, 1 << 21);
    }
    table = e2 & PHYS_ADDR_MASK;
    // PT: 4 KiB leaf (bit 7 there is PAT, not PS).
    let e1 = read_entry(table + (((at >> 12) & 0x1ff) << 3));
    if e1 & need != need {
        return false;
    }
    leaf_identity(e1, at, 1 << 12)
}

/// Decide the witness outcome from the checked readback values.
///
/// `saved` is the pre-write read (`None` = checked read failed, nothing
/// written). `marker` is the value the loader wrote ([`marker_for`] of
/// `saved`). `marker_readback` is the checked read after the marker
/// store (`None` = write rejected or read failed). `restored` is the
/// checked read after restoring the saved word (`None` = restore
/// rejected or read failed).
///
/// Restore failure outranks marker mismatch: even when the marker never
/// read back, a failed restore means the framebuffer may still hold the
/// marker on a path that could hand off to Windows.
pub fn judge(
    saved: Option<u32>,
    marker: u32,
    marker_readback: Option<u32>,
    restored: Option<u32>,
) -> Verdict {
    let Some(saved) = saved else {
        return Verdict::ReadFailed;
    };
    if marker == saved {
        return Verdict::MarkerUninformative { saved, marker };
    }
    if restored != Some(saved) {
        return Verdict::RestoreMismatch {
            saved,
            marker,
            marker_readback,
            restored,
        };
    }
    if marker_readback != Some(marker) {
        return Verdict::MarkerMismatch {
            saved,
            marker,
            readback: marker_readback,
        };
    }
    Verdict::Pass
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    const PML4: u64 = 0x1000;
    const PDPT: u64 = 0x2000;
    const PD: u64 = 0x3000;
    const PT: u64 = 0x4000;

    struct FakeTables {
        entries: Vec<(u64, u64)>,
    }

    impl FakeTables {
        fn new() -> Self {
            Self {
                entries: Vec::new(),
            }
        }

        fn set_entry(&mut self, table: u64, index: u64, value: u64) {
            let addr = table + index * 8;
            if let Some(e) = self.entries.iter_mut().find(|(a, _)| *a == addr) {
                e.1 = value;
            } else {
                self.entries.push((addr, value));
            }
        }

        fn read(&self, addr: u64) -> u64 {
            self.entries
                .iter()
                .find_map(|&(a, v)| (a == addr).then_some(v))
                .unwrap_or(0)
        }

        fn check(&self, cr3: u64, at: u64) -> bool {
            identity_mapped_writable_with(cr3, at, |addr| self.read(addr))
        }
    }

    fn level_slots(at: u64) -> [(u64, u64); 4] {
        [
            (PML4, (at >> 39) & 0x1ff),
            (PDPT, (at >> 30) & 0x1ff),
            (PD, (at >> 21) & 0x1ff),
            (PT, (at >> 12) & 0x1ff),
        ]
    }

    /// Build a 4-level identity mapping for the 4 KiB page containing `at`.
    fn four_level_tables(at: u64) -> FakeTables {
        let mut t = FakeTables::new();
        let slots = level_slots(at);
        t.set_entry(slots[0].0, slots[0].1, PDPT | 0x3);
        t.set_entry(slots[1].0, slots[1].1, PD | 0x3);
        t.set_entry(slots[2].0, slots[2].1, PT | 0x3);
        t.set_entry(slots[3].0, slots[3].1, (at & !0xfff) | 0x3);
        t
    }

    const AT: u64 = 0x0000_4000_1234_5678;

    #[test]
    fn four_level_identity_walk_passes_with_page_offset_and_cr3_flags() {
        let tables = four_level_tables(AT);
        assert!(tables.check(PML4, AT));
        // Any 4 KiB offset inside the mapped page passes.
        assert!(tables.check(PML4, AT + 0x123));
        assert!(tables.check(PML4, AT | 0xfff));
        // CR3 PCID flags and the no-flush bit are masked off.
        assert!(tables.check(PML4 | 0x123, AT));
        assert!(tables.check(PML4 | (1u64 << 63) | 0xff, AT));
    }

    #[test]
    fn missing_or_read_only_at_each_level_rejects() {
        for (level, &(table, index)) in level_slots(AT).iter().enumerate() {
            let mut tables = four_level_tables(AT);
            let addr = table + index * 8;
            let original = tables.read(addr);
            assert_eq!(original & 0x3, 0x3, "level {level} baseline entry");

            // Missing (entry reads 0).
            tables.set_entry(table, index, 0);
            assert!(!tables.check(PML4, AT), "level {level}: missing entry");

            // Present but not present+writable (present bit clear).
            tables.set_entry(table, index, original & !0x3);
            assert!(!tables.check(PML4, AT), "level {level}: P/W clear");

            // Present but read-only.
            tables.set_entry(table, index, (original & !0x2) | 0x1);
            assert!(!tables.check(PML4, AT), "level {level}: read-only");

            // Restored entry still walks.
            tables.set_entry(table, index, original);
            assert!(tables.check(PML4, AT), "level {level}: restored");
        }
    }

    #[test]
    fn large_pages_use_ps_bit_and_require_identity() {
        // 2 MiB page: PDPT -> PD leaf with PS=1.
        let at2 = AT & !((1u64 << 21) - 1);
        let mut t2 = FakeTables::new();
        let s2 = level_slots(at2);
        t2.set_entry(s2[0].0, s2[0].1, PDPT | 0x3);
        t2.set_entry(s2[1].0, s2[1].1, PD | 0x3);
        t2.set_entry(s2[2].0, s2[2].1, at2 | 0x3 | 0x80);
        assert!(t2.check(PML4, at2));
        assert!(t2.check(PML4, at2 + 0x1ff_000));
        // Non-identity physical base.
        t2.set_entry(s2[2].0, s2[2].1, (at2 + (1u64 << 21)) | 0x3 | 0x80);
        assert!(!t2.check(PML4, at2));
        // Present but read-only leaf.
        t2.set_entry(s2[2].0, s2[2].1, at2 | 0x1 | 0x80);
        assert!(!t2.check(PML4, at2));

        // 1 GiB page: PDPT leaf with PS=1.
        let at1 = AT & !((1u64 << 30) - 1);
        let mut t1 = FakeTables::new();
        let s1 = level_slots(at1);
        t1.set_entry(s1[0].0, s1[0].1, PDPT | 0x3);
        t1.set_entry(s1[1].0, s1[1].1, at1 | 0x3 | 0x80);
        assert!(t1.check(PML4, at1));
        assert!(t1.check(PML4, at1 + 0x3fff_ffff));
        t1.set_entry(s1[1].0, s1[1].1, (at1 + (1u64 << 30)) | 0x3 | 0x80);
        assert!(!t1.check(PML4, at1));
        t1.set_entry(s1[1].0, s1[1].1, at1 | 0x1 | 0x80);
        assert!(!t1.check(PML4, at1));
    }

    #[test]
    fn read_only_identity_mapping_is_accepted_only_when_not_requiring_write() {
        let mut t = four_level_tables(AT);
        let (pt, idx) = (PT, (AT >> 12) & 0x1ff);
        let leaf = t.read(pt + idx * 8);
        t.set_entry(pt, idx, leaf & !PTE_WRITABLE);
        assert!(!t.check(PML4, AT));
        assert!(!identity_mapped_with(PML4, AT, true, |a| t.read(a)));
        assert!(identity_mapped_with(PML4, AT, false, |a| t.read(a)));
    }

    #[test]
    fn non_identity_leaf_and_pml4_ps_are_rejected() {
        // 4 KiB leaf pointing at a different physical page.
        let tables = four_level_tables(AT);
        let mut bad = FakeTables::new();
        bad.entries = tables.entries.clone();
        let (pt, pt_idx) = (PT, (AT >> 12) & 0x1ff);
        bad.set_entry(pt, pt_idx, ((AT & !0xfff) + 0x1000) | 0x3);
        assert!(!bad.check(PML4, AT));

        // PS at PML4 (reserved there; no 512 GiB pages) fails closed.
        let mut bad_pml4 = FakeTables::new();
        bad_pml4.entries = tables.entries.clone();
        let (pml4_idx, pml4_entry) = {
            let (t, i) = level_slots(AT)[0];
            (i, bad_pml4.read(t + i * 8))
        };
        bad_pml4.set_entry(PML4, pml4_idx, pml4_entry | 0x80);
        assert!(!bad_pml4.check(PML4, AT));
    }

    #[test]
    fn high_bit_addresses_rejected_before_any_table_read() {
        for at in [
            1u64 << 48,
            (1u64 << 48) | AT,
            0xffff_8000_0000_0000,
            u64::MAX,
        ] {
            assert!(
                !identity_mapped_writable_with(PML4, at, |_| panic!(
                    "walker must reject {at:#x} before reading entries"
                )),
                "high/non-canonical address {at:#x}"
            );
        }
    }

    #[test]
    fn passes_when_marker_and_restore_read_back() {
        let saved = 0x1234_5678;
        let marker = marker_for(saved);
        assert_eq!(marker, MARKER);
        let v = judge(Some(saved), marker, Some(marker), Some(saved));
        assert_eq!(v, Verdict::Pass);
        assert!(v.passed());
    }

    #[test]
    fn checked_read_failure_is_read_failed_no_write() {
        let v = judge(None, MARKER, None, None);
        assert_eq!(v, Verdict::ReadFailed);
        assert!(!v.passed());
        // Even a (hypothetical) restore readback cannot rescue a failed
        // pre-read: the loader never wrote, so there is nothing to judge.
        assert_eq!(judge(None, MARKER, None, Some(0)), Verdict::ReadFailed);
    }

    #[test]
    fn marker_mismatch_rejects_even_when_restore_verified() {
        let saved = 0xc0de_f00d;
        let marker = marker_for(saved);
        // Stale/cached readback: write ignored, old word comes back.
        let v = judge(Some(saved), marker, Some(saved), Some(saved));
        assert_eq!(
            v,
            Verdict::MarkerMismatch {
                saved,
                marker,
                readback: Some(saved),
            }
        );
        assert!(!v.passed());
        // Read-back failure after the marker write.
        let v = judge(Some(saved), marker, None, Some(saved));
        assert_eq!(
            v,
            Verdict::MarkerMismatch {
                saved,
                marker,
                readback: None,
            }
        );
        assert!(!v.passed());
    }

    #[test]
    fn restore_mismatch_rejects_and_outranks_marker_mismatch() {
        let saved = 0x1111_2222;
        let marker = marker_for(saved);
        // Marker landed, but restore did not (marker left in VRAM).
        let v = judge(Some(saved), marker, Some(marker), Some(marker));
        assert_eq!(
            v,
            Verdict::RestoreMismatch {
                saved,
                marker,
                marker_readback: Some(marker),
                restored: Some(marker),
            }
        );
        assert!(!v.passed());
        // Restore readback unreadable.
        let v = judge(Some(saved), marker, Some(marker), None);
        assert!(matches!(v, Verdict::RestoreMismatch { restored: None, .. }));
        // Both marker readback and restore failed: restore failure is the
        // one that must be logged loudly (marker may remain in VRAM).
        let v = judge(Some(saved), marker, None, Some(0));
        assert!(matches!(
            v,
            Verdict::RestoreMismatch {
                marker_readback: None,
                restored: Some(0),
                ..
            }
        ));
        assert!(!v.passed());
    }

    #[test]
    fn marker_equals_saved_is_uninformative_and_marker_for_avoids_it() {
        // If the original word is already the marker, writing MARKER proves
        // nothing: fail closed in the pure verdict.
        let v = judge(Some(MARKER), MARKER, Some(MARKER), Some(MARKER));
        assert_eq!(
            v,
            Verdict::MarkerUninformative {
                saved: MARKER,
                marker: MARKER,
            }
        );
        assert!(!v.passed());

        // marker_for picks the complement, which can never equal saved and
        // still satisfies the witness protocol.
        let marker = marker_for(MARKER);
        assert_eq!(marker, !MARKER);
        assert_ne!(marker, MARKER);
        assert_eq!(judge(Some(MARKER), marker, Some(marker), Some(MARKER)), Verdict::Pass);
    }

    #[test]
    fn marker_constant_has_witness_properties() {
        assert_ne!(MARKER, 0);
        assert_ne!(MARKER, u32::MAX);
        assert_ne!(MARKER & 0xffff_0000, 0xBADF_0000);
        assert_ne!(MARKER & 0xffff_0000, 0xBADE_0000);
        assert_ne!(!MARKER, MARKER);
        assert_eq!(marker_for(0xdead_beef), MARKER);
    }
}
