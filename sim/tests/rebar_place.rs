//! Stage B placement scenarios (issue #335) through the shared `reswin`
//! planner (`plan_placement` + `encode_prefetch_window`), with a write
//! journal that mirrors the loader's arm flow exactly:
//!
//!   placement (dance: BAR1 move [+ parent window expand + sibling moves])
//!   -> XVE pair (0x88610 advertise + 0x88bc0 select)
//!
//! The invariant under test is the containment rule the issue
//! established: **at every step of the journal the BAR1 decode window
//! stays inside the parent bridge's prefetchable window** - the
//! floor-out-of-window decode is the #335 hard-hang shape (Caps Lock
//! dead), and a placement refusal must leave ZERO writes behind
//! (constitution: a refused arm writes nothing).
//!
//! Demand model (P0-2): Stage A/Windows places the **largest advertised
//! size, aligned**, not the selected size. The loader's Stage B planner
//! therefore plans/witnesses `max(select aperture, advertise-top
//! aperture)` while the XVE pair still writes the requested
//! select/advertise pair (`11/9` = 2 GiB select + 32 GiB top demand).
//!
//! Field evidence pinned here:
//! - #335 (ASUS Z390-A + RTX 2070): parent PF [0x4050000000, 0x40ffffffff],
//!   BAR1 256M at 0x4050000000, BAR3/fn2 in-window; targets >= 9 floor
//!   below the window start and hang; 8/x is the GSP-RM tamper shape.
//!   A select-sized pair (e.g. 11/5 = 2 GiB top demand) moves to the
//!   tail hole with zero bridge writes; 11/9 needs a 32 GiB-contained
//!   ceiling/placement or refuses.
//! - Z170-A bench: BAR1 0xc0000000, parent PF [0xc0000000, 0xd20fffff]
//!   (289 MiB), Windows-side pool 64 GiB at 0x2000000000 (ssdiag); the
//!   pinned-ceiling expansion lands the 32 GiB final state at EFI time.
//! - D#324 (2080Ti): BAR1 0x50000000 below 4G with no window - the
//!   refusal boundary stays.

use reswin::bridge::{encode_prefetch_window, prefetch_window};
use reswin::map::Window;
use reswin::plan::{bar_base_fits_width, pinned_ceiling_ok, plan_placement, Placement};

/// One journaled config write: (offset, value).
type Write = (u32, u32);
const GPU_BAR1_LO: u32 = 0x14;
const GPU_BAR1_HI: u32 = 0x18;
const GPU_BAR3_LO: u32 = 0x1c;
const GPU_BAR3_HI: u32 = 0x20;
const BRIDGE_PF_LO: u32 = 0x24;
const BRIDGE_PF_BASE_HI: u32 = 0x28;
const BRIDGE_PF_LIMIT_HI: u32 = 0x2c;
const XVE_ADVERTISE: u32 = 0x0008_8610;
const XVE_SELECT: u32 = 0x0008_8bc0;
/// Pseudo offsets for the non-target sibling function (fn2): command
/// register (0x04 in its own config space) and its BAR pairs.
const FN2_CMD: u32 = 0x104;
const FN2_BAR0: u32 = 0x110;
const FN2_BAR3: u32 = 0x118;

fn w(start: u64, len: u64) -> Window {
    Window::from_start_len(start, len).unwrap()
}

/// Fake post-SBR config state: the GPU BAR1 pair (+ BAR3 for the
/// relocation scenarios), a non-target sibling function's command
/// register, and the parent PF window register image. The XVE pair
/// updates the selected size and advertised top field so `contained()`
/// checks the full OS demand, not just the selected aperture.
struct FakeCard {
    bar1_base: u64,
    /// The GPU's own BAR3 (cfg 0x1c/0x20) - None when absent.
    bar3: Option<(u64, u64)>, // (base, len)
    /// Selected size_idx the XVE pair writes (the hardware aperture
    /// decodes at `bar1_base & !(size-1)`).
    size_idx: u8,
    /// Advertised top field (XVE 0x88610 bits[10:7]); the factory value
    /// 2 = top size_idx 8 (256 MiB).
    adv_field: u8,
    /// Non-target sibling function command register (starts MEM|BME).
    fn2_cmd: u16,
    /// Parent PF window (decoded form).
    pf: Window,
    /// Parent PF upper dwords (the 0x28/0x2c register image).
    pf_uppers: (u32, u32),
    writes: Vec<Write>,
}

impl FakeCard {
    fn new(bar1_base: u64, pf: Window) -> Self {
        Self {
            bar1_base,
            bar3: None,
            size_idx: 8, // factory 256 MiB select
            adv_field: 2,
            fn2_cmd: 0x0006,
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
            FN2_CMD => self.fn2_cmd = v as u16,
            FN2_BAR0 | 0x114 | FN2_BAR3 | 0x11c => {
                // Sibling fn BAR image is journal-only in this model.
            }
            BRIDGE_PF_LO => self.redecode_pf((v & 0xffff) as u16, (v >> 16) as u16),
            BRIDGE_PF_BASE_HI => self.pf_uppers.0 = v,
            BRIDGE_PF_LIMIT_HI => self.pf_uppers.1 = v,
            XVE_ADVERTISE => self.adv_field = ((v >> 7) & 0xf) as u8,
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

    fn select_aperture(&self) -> u64 {
        1u64 << (20 + self.size_idx)
    }

    /// OS demand: largest advertised top aperture, aligned (max with the
    /// selected aperture so a malformed top below select is still bounded
    /// by the select decode).
    fn demand_size(&self) -> u64 {
        let sel = self.select_aperture();
        if self.adv_field > 0 {
            let top = u64::from(self.adv_field) + 6;
            sel.max(1u64 << (20 + top))
        } else {
            sel
        }
    }

    /// The decode the hardware applies once the size is selected.
    fn decode(&self) -> Window {
        let size = self.select_aperture();
        let floor = self.bar1_base & !(size - 1);
        w(floor, size)
    }

    fn contained(&self) -> bool {
        // Stage B witness/planning requirement: the demand aperture must
        // be size-aligned at BAR1's base and contained in the parent
        // window; the selected aperture decode and sibling BAR3 must also
        // stay contained.
        let demand = self.demand_size();
        let demand_ok = self.bar1_base & (demand - 1) == 0
            && Window::from_start_len(self.bar1_base, demand)
                .is_some_and(|d| self.pf.contains_window(&d));
        let select_ok = self.pf.contains_window(&self.decode());
        let bar3_ok = self
            .bar3
            .is_none_or(|(b, l)| self.pf.contains_window(&w(b, l)));
        demand_ok && select_ok && bar3_ok
    }
}

/// Mirror of the loader arm flow: plan for the OS demand -> dance writes
/// (BAR1 move, plus window registers, sibling function MEM|BME quiesce,
/// sibling relocations and restore for Expand in the disable-first order)
/// -> XVE pair (tagged with the raw 0x04/0x14/0x18 offsets the loader
/// uses; the pseudo fn2 offsets are journal-only). Returns only the writes
/// this arm issued.
fn run_arm(
    card: &mut FakeCard,
    used: &[Window],
    ceiling: Option<Window>,
    avoid: &[Window],
    select: u8,
    adv: u8,
) -> Vec<Write> {
    let before = card.writes.len();
    let select_size = 1u64 << (20 + select);
    let demand = if adv > 0 {
        select_size.max(1u64 << (20 + u32::from(adv) + 6))
    } else {
        select_size
    };
    let bar1 = w(card.bar1_base, 256 << 20);
    match plan_placement(
        Some(bar1),
        demand,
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
            let has_fn2 = plan
                .reloc
                .iter()
                .any(|(old, _)| !card.bar3.is_some_and(|(b, l)| w(b, l) == *old));
            let saved_fn2_cmd = card.fn2_cmd;
            if has_fn2 {
                // Loader step 2: sibling function MEM|BME off before any
                // window/BAR move (same quiesce as the target function).
                card.write(FN2_CMD, u32::from(saved_fn2_cmd & !0x0006));
            }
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
            if has_fn2 {
                // Loader step 6: sibling function command restored both
                // bits (MEM|BME) from the saved value.
                card.write(FN2_CMD, u32::from(saved_fn2_cmd));
            }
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
fn p335_11_5_moves_bar1_to_the_tail_hole_and_stays_contained() {
    // Select 11 (2 GiB) with advertise field 5 (top size_idx 11 = 2 GiB):
    // the OS demand is 2 GiB, so the existing 2.75 GiB window's tail hole
    // hosts it with zero bridge writes.
    let mut card = FakeCard::new(0x4050_0000_00, P335_PF);
    let journal = run_arm(&mut card, &p335_used(), None, &[], 11, 5);
    // The move happened (BAR1 writes) and NO bridge registers moved.
    assert!(journal.iter().any(|&(o, _)| o == GPU_BAR1_LO));
    assert!(!journal.iter().any(|&(o, _)| o == BRIDGE_PF_LO));
    // Final state: aligned 2 GiB decode inside the existing window.
    assert!(card.contained());
    assert_eq!(card.bar1_base, 0x4080_0000_00);
    assert_eq!(card.decode(), w(0x4080_0000_00, 2 << 30));
    // The pre-fix behavior on the same geometry: the plain 11/5 pair
    // floors the old base below the window start = the hard hang.
    let mut unfixed = FakeCard::new(0x4050_0000_00, P335_PF);
    unfixed.size_idx = 11;
    unfixed.adv_field = 5;
    assert!(!unfixed.contained(), "the unplaced 11/5 is the #335 hang shape");
}

#[test]
fn p335_11_9_without_sufficient_ceiling_refuses_with_zero_writes() {
    // 11/9 = 2 GiB select + 32 GiB advertised top: demand is 32 GiB.
    // The #335 parent window is only 2.75 GiB and there is no ceiling -
    // planning must refuse, not place a 2 GiB-aligned base whose 32 GiB
    // demand floors out of the window.
    let mut card = FakeCard::new(0x4050_0000_00, P335_PF);
    let journal = run_arm(&mut card, &p335_used(), None, &[], 11, 9);
    assert!(journal.is_empty(), "demand 32 GiB cannot fit - zero writes");
    assert_eq!(card.bar1_base, 0x4050_0000_00, "BAR1 untouched");
    assert_eq!(card.size_idx, 8, "pair untouched");
    assert_eq!(card.adv_field, 2, "advertise untouched");

    // Even a 32 GiB ceiling at 0x4000000000 is insufficient on this
    // geometry: the old pool occupants leave no 32 GiB-aligned hole that
    // is clear of them inside the ceiling.
    let mut card = FakeCard::new(0x4050_0000_00, P335_PF);
    let ceiling = w(0x4000_0000_00, 32 << 30);
    let journal = run_arm(&mut card, &p335_used(), Some(ceiling), &[], 11, 9);
    assert!(journal.is_empty(), "insufficient 32G ceiling -> zero writes");
    assert_eq!(card.bar1_base, 0x4050_0000_00);
}

#[test]
fn p335_11_9_with_large_ceiling_requires_32g_containment() {
    // A 64 GiB ceiling from 0x4000000000 (256 GiB) hosts the 32 GiB
    // demand at the first 32 GiB-aligned hole (0x4800000000 = 288 GiB),
    // and the grown window contains the whole 32 GiB demand. The XVE pair
    // still writes the requested 11/9 (select 2 GiB, advertise top 32G).
    let mut card = FakeCard::new(0x4050_0000_00, P335_PF);
    let ceiling = w(0x4000_0000_00, 64 << 30);
    let journal = run_arm(&mut card, &p335_used(), Some(ceiling), &[], 11, 9);
    assert!(journal.iter().any(|&(o, _)| o == BRIDGE_PF_LO), "window expanded");
    assert_eq!(card.bar1_base, 0x4800_0000_00);
    assert_eq!(card.bar1_base & ((32u64 << 30) - 1), 0, "32G-aligned base");
    assert!(card.pf.contains_window(&w(card.bar1_base, 32 << 30)));
    assert_eq!(card.size_idx, 11);
    assert_eq!(card.adv_field, 9);
    assert!(card.contained());
    // The pair values written are the requested select/advertise, not the
    // planning demand's size_idx.
    assert!(journal.contains(&(XVE_ADVERTISE, 0x800 | (9 << 7))));
    assert!(journal.contains(&(XVE_SELECT, 11 << 8)));
}

#[test]
fn p335_every_rung_9_10_11_stays_contained_through_the_journal() {
    // Select-sized pairs (top size_idx == select size_idx): 9/3, 10/4,
    // 11/5. Each moves BAR1 into the 2 GiB tail hole (no bridge writes)
    // and stays contained at every journal step.
    for (select, adv) in [(9u8, 3u8), (10, 4), (11, 5)] {
        let mut card = FakeCard::new(0x4050_0000_00, P335_PF);
        let journal = run_arm(&mut card, &p335_used(), None, &[], select, adv);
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
fn p335_adv_top_demand_without_ceiling_refuses_with_zero_writes() {
    // 13/10 = 8 GiB select with a 64 GiB advertised top: demand is 64 GiB.
    // No ceiling on the 2.75 GiB window -> fail-closed, zero writes.
    let mut card = FakeCard::new(0x4050_0000_00, P335_PF);
    let journal = run_arm(&mut card, &p335_used(), None, &[], 13, 10);
    assert!(journal.is_empty(), "no ceiling -> fail-closed, zero writes");
    assert_eq!(card.bar1_base, 0x4050_0000_00, "untouched");
}

#[test]
fn p335_8g_with_pinned_ceiling_expands_in_disable_first_order() {
    let mut card = FakeCard::new(0x4050_0000_00, P335_PF);
    let ceiling = w(0x4000_0000_00, 32 << 30);
    // 13/7 = 8 GiB select + 8 GiB top demand (consistent pair).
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
    // 15/9 = 32 GiB select + 32 GiB top demand (consistent pair).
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
    // Sibling fn command is quiesced (MEM|BME cleared) before any sibling
    // BAR move and restored (both bits) after BAR1.
    let i_fn2_off = journal
        .iter()
        .position(|&(o, v)| o == FN2_CMD && v & 0x0006 == 0)
        .expect("sibling fn MEM|BME clear");
    let i_fn2_on = journal
        .iter()
        .rposition(|&(o, v)| o == FN2_CMD && v & 0x0006 == 0x0006)
        .expect("sibling fn restore");
    assert!(i_fn2_off < i_bar3, "sibling fn quiesced before sibling BAR moves");
    assert!(i_fn2_on > i_bar1, "sibling fn restored after BAR1 write");
    assert_eq!(card.fn2_cmd & 0x0006, 0x0006, "both bits restored");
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
    old.adv_field = 9;
    assert!(!old.contained(), "the 11/9 floor shape is out-of-window on the bench");
}

#[test]
fn d324_low_base_without_a_window_stays_refused() {
    // D#324: BAR1 0x50000000 below 4G, the parent window below 4G too,
    // no ceiling -> no placement; the boundary did not move.
    let mut card = FakeCard::new(0x5000_0000, w(0x5000_0000, 0x1000_0000));
    let journal = run_arm(&mut card, &[], None, &[], 11, 5);
    assert!(journal.is_empty());
    assert_eq!(card.bar1_base, 0x5000_0000);
}

#[test]
fn inplace_shapes_write_only_the_pair() {
    // An aligned, contained base for the select-sized demand (11/5):
    // the dance writes nothing, only the pair lands.
    let mut card = FakeCard::new(0x4080_0000_00, P335_PF);
    let journal = run_arm(&mut card, &p335_used(), None, &[], 11, 5);
    assert_eq!(
        journal,
        vec![
            (XVE_ADVERTISE, 0x800 | (5 << 7)),
            (XVE_SELECT, 11 << 8),
        ]
    );
    assert!(card.contained());
}

#[test]
fn inplace_requires_the_advertise_top_demand_at_the_base() {
    // 11/9 at a 32 GiB-aligned base inside a 64 GiB pool: the 32 GiB
    // advertised demand is aligned+contained, so InPlace is legal and the
    // pair still writes 11/9 (not 15/9).
    let pool = w(0x20_0000_0000, 64 << 30);
    let mut card = FakeCard::new(0x20_0000_0000, pool);
    let journal = run_arm(&mut card, &[], None, &[], 11, 9);
    assert_eq!(
        journal,
        vec![
            (XVE_ADVERTISE, 0x800 | (9 << 7)),
            (XVE_SELECT, 11 << 8),
        ]
    );
    assert!(card.contained());
    assert_eq!(card.demand_size(), 32 << 30);
}

#[test]
fn pinned_ceiling_cross_check_matches_high_crs_pool() {
    // P1.1 pure guard: the Z170-A pin [128 GiB, 192 GiB) is contained in
    // the High-confidence evaluated _CRS pool and succeeds; the 96GB/64GB
    // pin starts below the 128 GiB host decode pool and must be refused.
    let host_pool = w(0x20_0000_0000, 64 << 30); // [0x2000000000, 0x2fffffffff]
    let good_pin = w(0x20_0000_0000, 64 << 30);
    let bad_pin = w(0x18_0000_0000, 64 << 30); // 96 GiB..160 GiB
    assert!(pinned_ceiling_ok(good_pin, Some(host_pool)));
    assert!(!pinned_ceiling_ok(bad_pin, Some(host_pool)));
    // No High-confidence pool = unverified pin kept (loud warning).
    assert!(pinned_ceiling_ok(bad_pin, None));
}

#[test]
fn sibling_32bit_bar_above_4g_is_refused_by_the_width_guard() {
    // A 32-bit sibling BAR behind a below-4G pool would be relocated
    // above 4G by the disjoint-decode expansion. The loader must refuse
    // zero-write before the dance (a write would truncate the base and a
    // masked readback would hide it).
    let pf = w(0xc000_0000, 0x1210_0000);
    let bar32 = w(0xd000_0000, 32 << 20);
    let used = [bar32, w(0xde00_0000, 16 << 20)];
    let ceiling = w(0x20_0000_0000, 64 << 30);
    let got = plan_placement(
        Some(w(0xc000_0000, 256 << 20)),
        32 << 30,
        Some(pf),
        &used,
        Some(ceiling),
        &[],
    )
    .expect("planner produces the above-4G relocation");
    let Placement::Expand(plan) = got else {
        panic!("expected Expand, got {got:?}");
    };
    let (_, new_base) = plan
        .reloc
        .iter()
        .find(|(old, _)| *old == bar32)
        .expect("32-bit sibling relocation entry");
    assert!(*new_base > u64::from(u32::MAX));
    assert!(!bar_base_fits_width(false, *new_base));
    assert!(bar_base_fits_width(true, *new_base));
}
