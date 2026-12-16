//! Stage B placement scenarios (issue #335) through the shared `reswin`
//! planner (`plan_placement` + `encode_prefetch_window`), with a write
//! journal that mirrors the loader's arm flow exactly:
//!
//!   placement (dance: BAR1 move [+ parent window expand])
//!   -> XVE pair (0x88610 advertise + 0x88bc0 select)
//!
//! The invariant under test is the containment rule the issue
//! established: **at every step of the journal the BAR1 decode window
//! stays inside the parent bridge's prefetchable window** - the
//! floor-out-of-window decode is the #335 hard-hang shape (Caps Lock
//! dead), and a placement refusal must leave ZERO writes behind
//! (constitution: a refused arm writes nothing).
//!
//! Field evidence pinned here:
//! - #335 (ASUS Z390-A + RTX 2070): parent PF [0x4050000000, 0x40ffffffff],
//!   BAR1 256M at 0x4050000000, BAR3/fn2 in-window; targets >= 9 floor
//!   below the window start and hang; 8/x is the GSP-RM tamper shape.
//! - Z170-A bench: BAR1 0xc0000000, parent PF [0xc0000000, 0xd20fffff]
//!   (289 MiB), Windows-side pool 64 GiB at 0x2000000000 (ssdiag); the
//!   pinned-ceiling expansion lands the 32 GiB final state at EFI time.
//! - D#324 (2080Ti): BAR1 0x50000000 below 4G with no window - the
//!   refusal boundary stays.

use reswin::bridge::{encode_prefetch_window, prefetch_window};
use reswin::map::Window;
use reswin::plan::{plan_placement, Placement};

/// One journaled config write: (offset, value).
type Write = (u32, u32);
const GPU_BAR1_LO: u32 = 0x14;
const GPU_BAR1_HI: u32 = 0x18;
const BRIDGE_PF_LO: u32 = 0x24;
const BRIDGE_PF_BASE_HI: u32 = 0x28;
const BRIDGE_PF_LIMIT_HI: u32 = 0x2c;
const XVE_ADVERTISE: u32 = 0x0008_8610;
const XVE_SELECT: u32 = 0x0008_8bc0;

fn w(start: u64, len: u64) -> Window {
    Window::from_start_len(start, len).unwrap()
}

/// Fake post-SBR config state: the GPU BAR1 pair (+ BAR3 for the
/// relocation scenarios) + the parent PF window register image, plus the
/// decode the hardware applies after a size select (floor to the aligned
/// base of the selected size).
struct FakeCard {
    bar1_base: u64,
    /// The GPU's own BAR3 (cfg 0x1c/0x20) - None when absent.
    bar3: Option<(u64, u64)>, // (base, len)
    /// Selected size_idx the XVE pair writes (the aperture then decodes
    /// at `bar1_base & !(size-1)`).
    size_idx: u8,
    /// Parent PF window (decoded form).
    pf: Window,
    /// Parent PF upper dwords (the 0x28/0x2c register image).
    pf_uppers: (u32, u32),
    writes: Vec<Write>,
}

const GPU_BAR3_LO: u32 = 0x1c;
const GPU_BAR3_HI: u32 = 0x20;

impl FakeCard {
    fn new(bar1_base: u64, pf: Window) -> Self {
        Self {
            bar1_base,
            bar3: None,
            size_idx: 8, // factory 256 MiB select
            pf,
            pf_uppers: ((pf.start >> 32) as u32, (pf.end >> 32) as u32),
            writes: Vec::new(),
        }
    }

    fn write(&mut self, off: u32, v: u32) {
        self.writes.push((off, v));
        match off {
            GPU_BAR1_LO => {
                self.bar1_base =
                    (self.bar1_base & 0xffff_ffff_0000_0000) | u64::from(v & 0xffff_fff0);
            }
            GPU_BAR1_HI => {
                self.bar1_base = (self.bar1_base & 0xffff_ffff) | (u64::from(v) << 32);
            }
            GPU_BAR3_LO => {
                if let Some((base, len)) = self.bar3 {
                    self.bar3 = Some((
                        (base & 0xffff_ffff_0000_0000) | u64::from(v & 0xffff_fff0),
                        len,
                    ));
                }
            }
            GPU_BAR3_HI => {
                if let Some((base, len)) = self.bar3 {
                    self.bar3 = Some(((base & 0xffff_ffff) | (u64::from(v) << 32), len));
                }
            }
            BRIDGE_PF_LO => self.redecode_pf((v & 0xffff) as u16, (v >> 16) as u16),
            BRIDGE_PF_BASE_HI => self.pf_uppers.0 = v,
            BRIDGE_PF_LIMIT_HI => self.pf_uppers.1 = v,
            XVE_SELECT => self.size_idx = ((v >> 8) & 0x1f) as u8,
            _ => {}
        }
    }

    /// Re-decode the PF window from a new low dword + the current uppers.
    fn redecode_pf(&mut self, bl: u16, ll: u16) {
        if bl & 0xfff0 == 0xfff0 {
            return; // disabled encoding: the model keeps the last window
        }
        if let Some(nw) = prefetch_window(bl, ll, self.pf_uppers.0, self.pf_uppers.1) {
            self.pf = nw;
        }
    }

    fn aperture(&self) -> u64 {
        1u64 << (20 + self.size_idx)
    }

    /// The decode the hardware applies once the size is selected.
    fn decode(&self) -> Window {
        let size = self.aperture();
        let floor = self.bar1_base & !(size - 1);
        w(floor, size)
    }

    fn contained(&self) -> bool {
        let bar1_ok = self.pf.contains_window(&self.decode());
        let bar3_ok = self.bar3.is_none_or(|(b, l)| {
            self.pf.contains_window(&w(b, l))
        });
        bar1_ok && bar3_ok
    }
}

/// Mirror of the loader arm flow: plan -> dance writes (BAR1 move, plus
/// window registers and same-function sibling relocations for Expand in
/// the disable-first order) -> XVE pair. Returns only the writes this
/// arm issued.
fn run_arm(
    card: &mut FakeCard,
    used: &[Window],
    ceiling: Option<Window>,
    avoid: &[Window],
    select: u8,
    adv: u8,
) -> Vec<Write> {
    let before = card.writes.len();
    let bar1 = w(card.bar1_base, 256 << 20);
    match plan_placement(
        Some(bar1),
        1u64 << (20 + select),
        Some(card.pf),
        used,
        ceiling,
        avoid,
    ) {
        None => return card.writes[before..].to_vec(), // refusal: zero writes
        Some(Placement::InPlace) => {}
        Some(Placement::Move { base }) => {
            card.write(GPU_BAR1_HI, (base >> 32) as u32);
            card.write(GPU_BAR1_LO, base as u32 | 0xc);
        }
        Some(Placement::Expand(plan)) => {
            let (bl, ll, bh, lh) = encode_prefetch_window(plan.window).unwrap();
            // Disable-first order (Linux pci_bridge_write_mmio_pref):
            // limit-upper clear, low dword, uppers. The disable write is
            // journaled raw (the model must not lose the window).
            card.writes.push((BRIDGE_PF_LIMIT_HI, 0));
            card.write(BRIDGE_PF_LO, (u32::from(ll) << 16) | u32::from(bl));
            card.write(BRIDGE_PF_BASE_HI, bh);
            card.write(BRIDGE_PF_LIMIT_HI, lh);
            card.redecode_pf(bl, ll);
            // Sibling relocations: entries matching the model's BAR3 use
            // its registers; other functions (the USB fn pair) are
            // journaled through their own pseudo-offsets.
            const FN2_BAR0: u32 = 0x110;
            const FN2_BAR3: u32 = 0x118;
            for (old, new_base) in &plan.reloc {
                if card.bar3.is_some_and(|(b, l)| w(b, l) == *old) {
                    card.write(GPU_BAR3_HI, (*new_base >> 32) as u32);
                    card.write(GPU_BAR3_LO, *new_base as u32 | 0xc);
                } else {
                    let off = if old.start == 0xd200_0000 { FN2_BAR0 } else { FN2_BAR3 };
                    card.write(off + 4, (*new_base >> 32) as u32);
                    card.write(off, *new_base as u32 | 0xc);
                }
            }
            card.write(GPU_BAR1_HI, (plan.base >> 32) as u32);
            card.write(GPU_BAR1_LO, plan.base as u32 | 0xc);
        }
    }
    if adv != 0 {
        card.write(XVE_ADVERTISE, 0x800 | (u32::from(adv) << 7));
    }
    if select != 0 {
        card.write(XVE_SELECT, u32::from(select) << 8);
    }
    card.writes[before..].to_vec()
}

/// Issue #335 occupancy: BAR3 32M + USB fn 64-bit BARs in-window; BAR0
/// and the audio fn below 4G (outside the pool).
fn p335_used() -> Vec<Window> {
    vec![
        w(0x4060_0000_00, 32 << 20),
        w(0x4062_0000_00, 0x1_0000),
        w(0x4062_0400_00, 0x1_0000),
        w(0x6f00_0000, 16 << 20),
        w(0x7008_0000, 0x4000),
    ]
}

const P335_PF: Window = Window { start: 0x4050_0000_00, end: 0x40ff_ffff_ff };

#[test]
fn p335_11_9_moves_bar1_to_the_tail_hole_and_stays_contained() {
    let mut card = FakeCard::new(0x4050_0000_00, P335_PF);
    let journal = run_arm(&mut card, &p335_used(), None, &[], 11, 9);
    // The move happened (BAR1 writes) and NO bridge registers moved.
    assert!(journal.iter().any(|&(o, _)| o == GPU_BAR1_LO));
    assert!(!journal.iter().any(|&(o, _)| o == BRIDGE_PF_LO));
    // Final state: aligned 2 GiB decode inside the existing window.
    assert!(card.contained());
    assert_eq!(card.bar1_base, 0x4080_0000_00);
    assert_eq!(card.decode(), w(0x4080_0000_00, 2 << 30));
    // The pre-fix behavior on the same geometry: the plain 11/9 pair
    // floors the old base below the window start = the hard hang.
    let mut unfixed = FakeCard::new(0x4050_0000_00, P335_PF);
    unfixed.size_idx = 11;
    assert!(!unfixed.contained(), "the unplaced 11/9 is the #335 hang shape");
}

#[test]
fn p335_every_rung_9_10_11_stays_contained_through_the_journal() {
    for select in [9u8, 10, 11] {
        let mut card = FakeCard::new(0x4050_0000_00, P335_PF);
        let journal = run_arm(&mut card, &p335_used(), None, &[], select, 9);
        assert!(card.contained(), "select {select} must end contained");
        // Invariant at every step: replay the journal from the stock
        // state and check containment after each write (the Move path
        // journal is BAR1hi, BAR1lo, pair, pair - no window writes).
        let mut replay = FakeCard::new(0x4050_0000_00, P335_PF);
        for &(off, v) in &journal {
            replay.write(off, v);
            assert!(
                replay.contained(),
                "journal step {off:#x} broke containment at select {select}"
            );
        }
    }
}

#[test]
fn p335_64g_demand_without_ceiling_refuses_with_zero_writes() {
    let mut card = FakeCard::new(0x4050_0000_00, P335_PF);
    let journal = run_arm(&mut card, &p335_used(), None, &[], 16, 10);
    assert!(journal.is_empty(), "no ceiling -> fail-closed, zero writes");
    assert_eq!(card.bar1_base, 0x4050_0000_00, "untouched");
}

#[test]
fn p335_8g_with_pinned_ceiling_expands_in_disable_first_order() {
    let mut card = FakeCard::new(0x4050_0000_00, P335_PF);
    let ceiling = w(0x4000_0000_00, 32 << 30);
    let journal = run_arm(&mut card, &p335_used(), Some(ceiling), &[], 13, 7);
    // The window registers moved, in the disable-first order: a 0x2c=0
    // write must precede the 0x24 low dword.
    let i_disable = journal
        .iter()
        .position(|&(o, v)| o == BRIDGE_PF_LIMIT_HI && v == 0);
    let i_low = journal.iter().position(|&(o, _)| o == BRIDGE_PF_LO);
    assert!(i_disable.is_some() && i_low.is_some());
    assert!(i_disable.unwrap() < i_low.unwrap(), "limit-upper clears first");
    // Final state: aperture 8G at the aligned base, inside the grown
    // window, keep-set (BAR3/fn2) still covered.
    assert!(card.contained());
    assert_eq!(card.bar1_base, 0x4200_0000_00);
    assert!(card.pf.contains_window(&w(0x4060_0000_00, 32 << 20)));
    assert!(card.pf.contains_window(&w(0x4062_0000_00, 0x1_0000)));
}

#[test]
fn z170a_bench_pinned_32g_relocates_the_whole_old_window() {
    // Bench rounds 1-3 (2026-12-16 field), round-3 truth: the walk now
    // probes every bookkeeping index (this firmware books the GPU BAR3 at
    // idx2 immediately behind the 64-bit BAR1 - the skip-walk dropped it),
    // and resolves each BAR's config offset against the live dwords
    // (fn2's second BAR is booked at idx2 -> naive 0x18 hit an empty slot;
    // live register 0x1c, round-3 readback MISMATCH). Geometry: BAR1 256M
    // at 0xc0000000, BAR3 32M at 0xd0000000, USB fn pair booked at
    // 0xd2000000 (256K phantom length, live 64K) / 0xd2040000 (64K) - ALL
    // inside the parent PF window [0xc0000000, 0xd20fffff] (289 MiB);
    // BAR0 0xde000000 outside; foreign above-4G allocations (0x2fe...)
    // inside the pinned 64G ceiling. Keep-in-place is impossible (the
    // hull spans the disjoint below-4G/above-4G host decode) - the
    // planner relocates ALL three behind-BARs after the new aperture:
    // BAR1 32G at 0x2000000000, BAR3 32M at 0x2800000000, fn2a 256K at
    // 0x2802000000, fn2b 64K at 0x2802040000, window
    // [0x2000000000, 0x28020fffff] (1 MiB outward rounding).
    let pf = w(0xc000_0000, 0x1210_0000); // [0xc0000000, 0xd20fffff]
    let mut card = FakeCard::new(0xc000_0000, pf);
    card.bar3 = Some((0xd000_0000, 32 << 20));
    let used = [
        w(0xd000_0000, 32 << 20),     // BAR3 (in pool, target fn)
        w(0xde00_0000, 16 << 20),     // BAR0 (outside the pool)
        w(0xd200_0000, 0x4_0000),     // USB fn BAR0 (256K phantom length)
        w(0xd204_0000, 0x1_0000),     // USB fn BAR3 (in pool, cross-fn)
        w(0x2fe0_0000_00, 256 << 20), // foreign above 4G
        w(0x2ffe0_0000_0, 0x102_5000),
    ];
    let ceiling = w(0x20_0000_0000, 64 << 30);
    let journal = run_arm(&mut card, &used, Some(ceiling), &[], 15, 9);
    assert!(!journal.is_empty());
    assert!(journal.iter().any(|&(o, _)| o == BRIDGE_PF_LO));
    // Siblings move BEFORE BAR1 (dance order: window -> siblings -> BAR1).
    let i_bar3 = journal.iter().position(|&(o, _)| o == GPU_BAR3_LO).unwrap();
    let i_bar1 = journal.iter().position(|&(o, _)| o == GPU_BAR1_LO).unwrap();
    assert!(i_bar3 < i_bar1, "siblings move before BAR1");
    // Both USB-fn BARs were journaled to their packed bases (hi then lo;
    // the lo write carries the low dword of the new base | flags).
    assert!(journal.contains(&(0x110, 0x0200_0000 | 0xc)));
    assert!(journal.contains(&(0x118, 0x0204_0000 | 0xc)));
    assert_eq!(card.bar1_base, 0x20_0000_0000);
    assert_eq!(card.decode(), w(0x20_0000_0000, 32 << 30));
    assert_eq!(card.bar3, Some((0x2800_0000_00, 32 << 20)));
    assert_eq!(card.pf, w(0x20_0000_0000, 0x8_0210_0000)); // [.., 0x28020fffff]
    assert!(card.contained());
    // And the pre-fix bench recipe (11/9 from the 3G base) was never
    // contained either - it survived only because Windows re-arbitrated
    // before anything touched the out-of-window decode.
    let mut old = FakeCard::new(0xc000_0000, pf);
    old.size_idx = 11;
    assert!(!old.contained(), "the 11/9 floor shape is out-of-window on the bench");
}

#[test]
fn d324_low_base_without_a_window_stays_refused() {
    // D#324: BAR1 0x50000000 below 4G, the parent window below 4G too,
    // no ceiling -> no placement; the boundary did not move.
    let mut card = FakeCard::new(0x5000_0000, w(0x5000_0000, 0x1000_0000));
    let journal = run_arm(&mut card, &[], None, &[], 11, 9);
    assert!(journal.is_empty());
    assert_eq!(card.bar1_base, 0x5000_0000);
}

#[test]
fn inplace_shapes_write_only_the_pair() {
    // An aligned, contained base (the healthy-platform shape and every
    // stock 8/x run): the dance writes nothing, only the pair lands.
    let mut card = FakeCard::new(0x4080_0000_00, P335_PF);
    let journal = run_arm(&mut card, &p335_used(), None, &[], 11, 9);
    assert_eq!(
        journal,
        vec![
            (XVE_ADVERTISE, 0x800 | (9 << 7)),
            (XVE_SELECT, 11 << 8),
        ]
    );
    assert!(card.contained());
}
