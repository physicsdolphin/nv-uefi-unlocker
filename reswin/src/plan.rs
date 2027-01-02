//! ReBAR rung planning over the platform window model.
//!
//! The field rule (TU106 rounds 15/16/19): `pci.sys` places the
//! **largest advertised size, aligned** - not the selected size. A
//! 64 GiB advertisement on a 64 GiB pool therefore demands the whole
//! pool and fails with Code 12, while a 32 GiB advertisement fits.
//!
//! `plan_rung` takes the requested `(select, advertise)` pair, the
//! device's current top, the 64-bit prefetchable pools, occupancy
//! (target BAR1 excluded), and the current BAR1 base. It returns the
//! largest fitting `(select, advertise)` plan plus the binding limit.
//!
//! `Confidence::Low` never authorizes an enforcement: the loader logs
//! the plan and leaves the requested values untouched.

use crate::crs::Confidence;
use crate::map::{align_up, aligned_hole, free_holes, largest_pow2_factor, Window};
use crate::{aperture_from_idx, adv_from_top_idx, top_idx_from_adv, FOUR_GIB};

/// Why the requested plan could not be met (binding constraint).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Limit {
    /// The request fits as-is.
    None,
    /// The pool is shorter than the demand.
    WindowTooSmall,
    /// Total free space is enough but no aligned hole is.
    Fragmented,
    /// The demand is at or above 4 GiB and no pool lives above 4 GiB.
    NoAbove4G,
    /// BAR1 base is 0 or the 64-bit decode was downgraded.
    BarDowngraded,
    /// The base's power-of-two factor is smaller than the demand.
    Alignment,
    /// The chosen window is not contained in a parent window.
    BridgeNotContained,
    /// Turing: advertise beyond the factory domain with select at factory.
    Tamper,
    /// The target size is not in the advertised set.
    Unsupported,
    /// Low-confidence platform model (`_CRS` Method / no pools).
    Unknown,
}

#[derive(Clone, Copy, Debug)]
pub struct PlanInput<'a> {
    /// Requested ReBAR control size_idx (0 = do not write).
    pub requested_select: u8,
    /// Requested advertise field (0 = do not write; field v -> top v+6).
    pub requested_adv: u8,
    /// Current BAR1 base from config 0x14/0x18.
    pub bar1_base: u64,
    /// Current advertised top size_idx (from the cap mask); 0 = unknown.
    pub current_top_idx: u8,
    /// 64-bit prefetchable pools (root bridge / parent windows).
    pub pools: &'a [Window],
    /// Occupancy intervals; the target BAR1's current range is excluded.
    pub used: &'a [Window],
    /// Factory select (8 = 256 MiB on Turing/Ampere).
    pub factory_select: u8,
    /// Factory advertise field (2 = 256 MiB top on Turing/Ampere).
    pub factory_adv: u8,
    /// Turing tamper rule applies.
    pub turing: bool,
    /// The platform model's confidence.
    pub confidence: Confidence,
    /// Stage B: allow moving the base to an aligned hole.
    pub allow_relocate: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct RungPlan {
    pub select_idx: u8,
    pub adv_field: u8,
    /// Selected aperture in bytes (0 when select is not written).
    pub aperture: u64,
    /// Planned base when `allow_relocate` found a hole.
    pub place_base: Option<u64>,
    /// A fitting plan exists (possibly smaller than requested).
    pub fits: bool,
    /// The loader may enforce this plan (confidence not Low).
    pub enforceable: bool,
    /// Binding constraint (None when the requested plan fits).
    pub limit: Limit,
    pub adv_clamped: bool,
    pub select_clamped: bool,
}

fn fits_at(input: &PlanInput<'_>, idx: u8) -> Option<u64> {
    let size = aperture_from_idx(idx);
    if size == 0 {
        return None;
    }
    if input.allow_relocate {
        input
            .pools
            .iter()
            .find_map(|p| aligned_hole(*p, input.used, size, size))
    } else {
        let base = input.bar1_base;
        if base == 0 || size > largest_pow2_factor(base) {
            return None;
        }
        let win = Window::from_start_len(base, size)?;
        if !input.pools.iter().any(|p| p.contains_window(&win)) {
            return None;
        }
        if input.used.iter().any(|u| u.overlaps(&win)) {
            return None;
        }
        Some(base)
    }
}

fn largest_pool_len(pools: &[Window]) -> u64 {
    pools.iter().map(|p| p.len()).max().unwrap_or(0)
}

fn total_free(pool: Window, used: &[Window]) -> u64 {
    free_holes(pool, used).iter().map(|h| h.len()).sum()
}

/// Classify why `top_idx` did not fit. `fits_top` is the largest fitting
/// index (0 when none). This is used for the binding-limit line even when
/// a smaller plan exists.
fn binding(input: &PlanInput<'_>, top_idx: u8, fits_top: u8) -> Limit {
    if fits_top >= top_idx {
        return Limit::None;
    }
    if input.pools.is_empty() {
        return Limit::Unknown;
    }
    let demand = aperture_from_idx(top_idx);
    if demand >= FOUR_GIB && input.pools.iter().all(|p| p.end < FOUR_GIB) {
        return Limit::NoAbove4G;
    }
    if input.bar1_base == 0 {
        return Limit::BarDowngraded;
    }
    if !input.allow_relocate && input.bar1_base < FOUR_GIB && demand >= FOUR_GIB {
        // A sub-4G base cannot host a >= 4 GiB aperture; Windows will not
        // move it when only the advertisement grows (D#324, #580).
        return Limit::NoAbove4G;
    }
    let pool_len = largest_pool_len(input.pools);
    if pool_len < demand {
        return Limit::WindowTooSmall;
    }
    if !input.allow_relocate && largest_pow2_factor(input.bar1_base) < demand {
        return Limit::Alignment;
    }
    // Free bytes after occupancy decide between "the pool is too small"
    // (occupancy consumed the capacity) and "fragmented" (enough total
    // bytes, but no aligned hole).
    let best_free = input
        .pools
        .iter()
        .map(|p| total_free(*p, input.used))
        .max()
        .unwrap_or(0);
    if best_free < demand {
        return Limit::WindowTooSmall;
    }
    Limit::Fragmented
}

/// Plan the largest fitting rung.
pub fn plan_rung(input: &PlanInput<'_>) -> RungPlan {
    let low_confidence = input.confidence == Confidence::Low || input.pools.is_empty();
    let top_idx = if input.requested_adv > 0 {
        top_idx_from_adv(input.requested_adv).min(63)
    } else {
        input.current_top_idx.max(input.factory_adv.saturating_add(6))
    };

    if low_confidence {
        return RungPlan {
            select_idx: input.requested_select,
            adv_field: input.requested_adv,
            aperture: aperture_from_idx(input.requested_select),
            place_base: None,
            fits: false,
            enforceable: false,
            limit: Limit::Unknown,
            adv_clamped: false,
            select_clamped: false,
        };
    }

    // Largest fitting size, descending from the demand top. The placement
    // base is recomputed for the selected rung below (only a relocating
    // caller needs it).
    let mut fits_top: u8 = 0;
    let mut idx = top_idx;
    loop {
        if idx >= 6 {
            if fits_at(input, idx).is_some() {
                fits_top = idx;
                break;
            }
        }
        if idx == 6 {
            break;
        }
        idx -= 1;
    }

    if fits_top == 0 {
        return RungPlan {
            select_idx: input.requested_select,
            adv_field: input.requested_adv,
            aperture: aperture_from_idx(input.requested_select),
            place_base: None,
            fits: false,
            enforceable: true,
            limit: binding(input, top_idx, 0),
            adv_clamped: false,
            select_clamped: false,
        };
    }

    let select_idx = if input.requested_select > 0 {
        input.requested_select.min(fits_top)
    } else {
        0
    };
    let adv_field = if input.requested_adv > 0 {
        if fits_top >= top_idx {
            input.requested_adv
        } else {
            adv_from_top_idx(fits_top).min(15)
        }
    } else {
        0
    };
    let demand_idx = if adv_field > 0 {
        top_idx_from_adv(adv_field).max(select_idx)
    } else {
        select_idx
    };
    let place_base = if input.allow_relocate && select_idx > 0 {
        fits_at(input, demand_idx)
    } else {
        None
    };
    let aperture = if select_idx > 0 {
        aperture_from_idx(select_idx)
    } else {
        aperture_from_idx(fits_top)
    };
    let mut limit = binding(input, top_idx, fits_top);
    let mut fits = true;
    if input.turing && adv_field > input.factory_adv {
        // GSP-RM tamper rule: an expanded advertisement with the select at
        // the factory value is refused (D#324 8/9 -> Code 43).
        if select_idx == 0 || select_idx == input.factory_select {
            limit = Limit::Tamper;
            fits = false;
        }
    }

    RungPlan {
        select_idx,
        adv_field,
        aperture,
        place_base,
        fits,
        enforceable: input.confidence != Confidence::Low,
        limit,
        adv_clamped: input.requested_adv > 0 && fits_top < top_idx,
        select_clamped: input.requested_select > 0 && select_idx < input.requested_select,
    }
}

/// The arm decision shared by the loader (enforcement) and the sim
/// (scenario tests): either the pair to write, or `None` = skip the whole
/// rebar arm (zero writes).
#[derive(Clone, Copy, Debug)]
pub struct ArmDecision {
    /// `(select_idx, adv_field)` to write; `None` = no rebar writes.
    pub pair: Option<(u8, u8)>,
    /// True when enforcement refused the arm.
    pub skip: bool,
    /// The full plan, for logging.
    pub plan: RungPlan,
}

/// `enforce == false` (the loader's always-read-only Stage A path) always returns the
/// requested pair untouched: Stage A only observes. `enforce == true`
/// writes the largest fitting rung, or nothing at all when no rung fits or
/// the model's confidence is too low to authorize it (fail-closed: the
/// rebar arm is skipped, not guessed).
pub fn decide_arm(input: &PlanInput<'_>, enforce: bool) -> ArmDecision {
    let plan = plan_rung(input);
    if !enforce {
        return ArmDecision {
            pair: Some((input.requested_select, input.requested_adv)),
            skip: false,
            plan,
        };
    }
    if plan.enforceable && plan.fits {
        ArmDecision {
            pair: Some((plan.select_idx, plan.adv_field)),
            skip: false,
            plan,
        }
    } else {
        ArmDecision {
            pair: None,
            skip: true,
            plan,
        }
    }
}

/// Pre-claim skip decision for the ReBAR arm (issue #495).
///
/// Stage A's `PLATFORM-FIT-OS` plan is the read-only host-aperture forecast:
/// when its binding limit is `NoAbove4G` (the advertised top rung is above
/// 4 GiB and every EFI/_CRS pool ends below 4 GiB), Stage B's requested-
/// demand planner cannot place the aperture either. A clamped smaller rung
/// (`fits=true`, `limit=NoAbove4G`) does not help: Stage B plans for the
/// requested `max(select, advertise-top)` demand, and the Stage A log-only
/// path never rewrites the pair to the clamped rung. Claiming the GPU and
/// running SBR only to refuse afterwards leaves sibling functions reset (the
/// #495 chain-reconnect hang), so the arm is skipped before claim/SBR.
///
/// Conservative exceptions:
/// - an operator pin (`rebar_place_at`) is respected (explicit override);
/// - a DXE GCD free-MMIO descriptor may extend above 4 GiB beyond the
///   ACPI/EFI root-bridge pools; when `gcd_escape_possible` is true the
///   arm proceeds so Stage B's full planner can evaluate it.
pub fn preclaim_skip(
    os_plan: Option<&RungPlan>,
    pinned: bool,
    gcd_escape_possible: bool,
) -> bool {
    !pinned
        && !gcd_escape_possible
        && matches!(os_plan, Some(p) if p.limit == Limit::NoAbove4G)
}

/// Convenience: is `idx` inside the advertised top?
pub fn within_top(idx: u8, top: u8) -> bool {
    idx <= top
}

/// Convenience: aligned floor of `base` for `size` (0 when the floor is 0).
pub fn aligned_floor(base: u64, size: u64) -> u64 {
    if size == 0 {
        return 0;
    }
    let f = largest_pow2_factor(base);
    if f == 0 || f < size {
        0
    } else {
        align_up(base, size).unwrap_or(0)
    }
}

/// Width guard for moving a BAR: a 32-bit BAR only carries the low dword,
/// so a relocated base above 4 GiB would silently truncate; a 64-bit BAR
/// takes the full address. Callers must refuse (`zero writes`) rather than
/// program a truncated 32-bit BAR.
pub const fn bar_base_fits_width(g64: bool, base: u64) -> bool {
    g64 || base <= u32::MAX as u64
}

/// Operator-pinned ceiling cross-check against the evaluated
/// High-confidence `_CRS` pool. `None` pool = unverified (caller keeps the
/// pin but logs loudly); `Some(pool)` requires the pin range to be fully
/// contained in that pool (the 96GB/64GB pin starts below the 128 GiB
/// host decode pool -> black hole after config readbacks all look green).
pub fn pinned_ceiling_ok(pinned: Window, high_crs_pool: Option<Window>) -> bool {
    high_crs_pool.is_none_or(|p| p.contains_window(&pinned))
}

/// Stage B expansion plan: the loader's rebar_place arm programs all of
/// this BEFORE the XVE pair, so the size-select write never creates an
/// out-of-window decode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpandPlan {
    /// New BAR1 base (size-aligned inside the ceiling).
    pub base: u64,
    /// New parent prefetchable window (1 MiB granular, inside the
    /// ceiling, covering every placement below).
    pub window: Window,
    /// Prefetchable sibling BARs behind the same parent that must move
    /// with the aperture: `(old range, new base)` pairs. The Z170-A
    /// bench field case: BAR1 goes to 0x2000000000 (32G) while the GPU's
    /// BAR3 (32M at 0xd0000000, below 4G in the old window) relocates to
    /// 0x2800000000 - the host decodes the below-4G and above-4G ranges
    /// as DISJOINT regions, so one window cannot span them and "keep
    /// BAR3 where it is" is not an option (first bench round 2026-12-16:
    /// REFUSED with exactly that hull shape).
    pub reloc: alloc::vec::Vec<(Window, u64)>,
}

/// Stage B placement decision (issue #335): what the loader's rebar_place
/// arm must program BEFORE the XVE pair, so the size-select write never
/// creates an out-of-window decode. On the reporting board the BAR1 base
/// `0x4050000000` (256M-aligned only) made every target >= 9 floor below
/// the parent window start and hard-hang the handoff; the fix hierarchy
/// is: keep the base when it already hosts the aperture, else move it to
/// an aligned hole INSIDE the current parent window (zero bridge writes),
/// else expand the parent window within a validated host-decode ceiling -
/// relocating the parent's other prefetchable BARs when the host decode
/// is disjoint around the move (below-4G pool -> above-4G ceiling).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Placement {
    /// The current base already hosts the aperture (aligned, inside the
    /// parent window, no overlap): the plain pair is safe as-is.
    InPlace,
    /// Move BAR1 to `base`: the aperture fits a size-aligned hole inside
    /// the CURRENT parent window, so no bridge register changes.
    Move { base: u64 },
    /// Reprogram the parent prefetchable window (and relocate the
    /// siblings it currently serves when they cannot stay). The caller
    /// must only pass a `ceiling` that is real host decode - never a
    /// guess (CSMWrap A5/BSOD evidence: Windows keeps placements inside
    /// `_CRS` and dies on the ones outside real decode).
    Expand(ExpandPlan),
}

/// Which occupancy windows a single-level expansion may relocate.
enum RelocSet<'a> {
    /// Legacy `plan_placement`: every `used` window overlapping the current
    /// pool is part of the keep/reloc set (the public API has no endpoint
    /// provenance; callers from the loader pass `plan_placement_chain`
    /// with the whitelist instead).
    AllUsedInPool,
    /// Chain semantics: only the listed endpoint BARs may be relocated;
    /// every other occupancy (peer bridge windows, foreign allocations,
    /// `avoid` windows) is fixed and must be preserved or refuse.
    Only(&'a [Window]),
}

/// Every occupancy overlapping `new_w` must be either contained whole
/// (preserved at its address), explicitly relocated (its old slot is
/// vacated while decode is off), or - never - a foreign range that did
/// not overlap the old window (must not be swallowed even if contained).
/// The old blanket "overlaps the old window" exemption accepted partial
/// cuts/straddlers; now an old-overlapping occupancy must ALSO be
/// contained whole unless it is explicitly relocated.
fn occ_ok_after_resize(
    new_w: &Window,
    old_w: Option<Window>,
    occ: &[Window],
    relocated_old: &[Window],
) -> bool {
    occ.iter().all(|o| {
        if !o.overlaps(new_w) {
            return true;
        }
        if relocated_old.iter().any(|r| r == o) {
            return true;
        }
        old_w.is_some_and(|w| o.overlaps(&w)) && new_w.contains_window(o)
    })
}

#[derive(Clone, Copy)]
enum PackOrder {
    After,
    Before,
}

fn fixed_blockers(occ: &[Window], keep0: &[Window], movers: &[Window]) -> alloc::vec::Vec<Window> {
    let mut fixed = alloc::vec::Vec::new();
    for o in occ.iter().chain(keep0.iter()) {
        if !movers.iter().any(|m| m == o) {
            push_unique(&mut fixed, *o);
        }
    }
    fixed
}

/// Pack every relocatable sibling next to `want` inside `ceiling`.
/// `After` preserves the historical layout (movers ascending after the
/// aperture). `Before` mirrors it descending below the aperture: the
/// issue #446 top-slot case needs the 32 MiB sibling at 0x77FE000000
/// because the 32 GiB aperture ends exactly at the ceiling. `fixed` is
/// every occupancy that must not be overlapped (all occ entries except
/// the movers' own vacated slots, plus keep0).
fn pack_movers(
    want: Window,
    movers: &[Window],
    fixed: &[Window],
    order: PackOrder,
    ceiling: Window,
) -> Option<(alloc::vec::Vec<(Window, u64)>, alloc::vec::Vec<Window>)> {
    let mut reloc = alloc::vec::Vec::with_capacity(movers.len());
    let mut placed: alloc::vec::Vec<Window> = alloc::vec::Vec::with_capacity(movers.len());
    match order {
        PackOrder::After => {
            let mut cursor = want.end.checked_add(1)?;
            for m in movers {
                let len = m.len();
                if len == 0 {
                    return None;
                }
                let mut at = align_up(cursor, len)?;
                let mut tries = 0usize;
                loop {
                    let me = window_at(at, len)?;
                    if !ceiling.contains_window(&me) {
                        return None;
                    }
                    if let Some(block) = fixed.iter().chain(placed.iter()).find(|b| b.overlaps(&me)) {
                        cursor = block.end.checked_add(1)?;
                        at = align_up(cursor, len)?;
                        tries += 1;
                        if tries > 256 {
                            return None;
                        }
                    } else {
                        reloc.push((*m, at));
                        placed.push(me);
                        break;
                    }
                }
            }
        }
        PackOrder::Before => {
            let mut limit_end = want.start.checked_sub(1)?;
            let last = movers.len().saturating_sub(1);
            for (i, m) in movers.iter().enumerate() {
                let len = m.len();
                if len == 0 {
                    return None;
                }
                let mut tries = 0usize;
                loop {
                    let end_excl = limit_end.checked_add(1)?;
                    let aligned_excl = end_excl - (end_excl % len);
                    let at = aligned_excl.checked_sub(len)?;
                    let me = window_at(at, len)?;
                    if !ceiling.contains_window(&me) {
                        return None;
                    }
                    if let Some(block) = fixed.iter().chain(placed.iter()).find(|b| b.overlaps(&me)) {
                        limit_end = block.start.checked_sub(1)?;
                        tries += 1;
                        if tries > 256 {
                            return None;
                        }
                    } else {
                        reloc.push((*m, at));
                        placed.push(me);
                        if i < last {
                            limit_end = me.start.checked_sub(1)?;
                        }
                        break;
                    }
                }
            }
        }
    }
    Some((reloc, placed))
}

#[allow(clippy::too_many_arguments)]
fn build_single_plan_packed(
    base: u64,
    want: Window,
    old0: Option<Window>,
    occ: &[Window],
    keep0: &[Window],
    movers: &[Window],
    reloc: &[(Window, u64)],
    placed: &[Window],
    relocate: bool,
    ceiling: Window,
) -> Option<ChainPlan> {
    let mut cover0: alloc::vec::Vec<Window> = keep0.to_vec();
    cover0.extend_from_slice(placed);
    let mut start = want.start;
    let mut end = want.end;
    for c in &cover0 {
        start = start.min(c.start);
        end = end.max(c.end);
    }
    let n0 = round_out(start, end)?;
    if !ceiling.contains_window(&n0) || crate::bridge::encode_prefetch_window(n0).is_none() {
        return None;
    }
    let relocated_old: &[Window] = if relocate { movers } else { &[] };
    if !occ_ok_after_resize(&n0, old0, occ, relocated_old) {
        return None;
    }
    if old0 == Some(n0) {
        return None;
    }
    Some(ChainPlan {
        base,
        levels: alloc::vec![LevelPlan { old: old0, new: n0 }],
        reloc: reloc.to_vec(),
    })
}

#[allow(clippy::too_many_arguments)]
fn build_single_plan(
    base: u64,
    want: Window,
    old0: Option<Window>,
    occ: &[Window],
    keep0: &[Window],
    movers: &[Window],
    relocate: bool,
    ceiling: Window,
) -> Option<ChainPlan> {
    if !relocate {
        return build_single_plan_packed(
            base, want, old0, occ, keep0, movers, &[], &[], false, ceiling,
        );
    }
    let fixed = fixed_blockers(occ, keep0, movers);
    let orders = [PackOrder::After, PackOrder::Before];
    let n_orders = if movers.is_empty() { 1 } else { 2 };
    for &order in &orders[..n_orders] {
        let Some((reloc, placed)) = pack_movers(want, movers, &fixed, order, ceiling) else {
            continue;
        };
        if let Some(plan) = build_single_plan_packed(
            base, want, old0, occ, keep0, movers, &reloc, &placed, true, ceiling,
        ) {
            return Some(plan);
        }
    }
    None
}

/// Shared single-level planner. `plan_placement` (legacy public API) and
/// `plan_placement_chain` (single-level chain with a relocatable
/// whitelist) both route through here so avoid-hole search and
/// straddling-occupancy rules are identical.
#[allow(clippy::too_many_arguments)]
fn plan_single_level(
    bar1: Option<Window>,
    size: u64,
    pool: Option<Window>,
    used: &[Window],
    ceiling: Option<Window>,
    avoid: &[Window],
    reloc: RelocSet<'_>,
) -> Option<ChainPlacement> {
    if size == 0 || size.count_ones() != 1 {
        return None;
    }
    let mut occ: alloc::vec::Vec<Window> = alloc::vec::Vec::new();
    for u in used.iter().chain(avoid.iter()) {
        push_unique(&mut occ, *u);
    }
    if let RelocSet::Only(list) = &reloc {
        for r in list.iter() {
            push_unique(&mut occ, *r);
        }
    }

    // 1. In place: the live base already decodes the aperture legally.
    if let Some(w) = bar1 {
        if w.start & (size - 1) == 0 {
            if let Some(a) = window_at(w.start, size) {
                let contained = pool.is_some_and(|p| p.contains_window(&a));
                let clear = !occ.iter().any(|u| u.overlaps(&a));
                if contained && clear {
                    return Some(ChainPlacement::InPlace);
                }
            }
        }
    }

    // 2. Move inside the current window: zero bridge writes. The #335
    // shape lands here (2 GiB at 0x4080000000 inside the existing
    // [0x4050000000, 0x40ffffffff]).
    if let Some(p) = pool {
        if let Some(base) = aligned_hole(p, &occ, size, size) {
            return Some(ChainPlacement::Move { base });
        }
    }

    // 3. Expand: place inside the ceiling, then grow the parent window to
    // cover the new aperture AND the keep-set. Entries inside the current
    // pool that are not explicitly relocatable are fixed peers; entries
    // outside it are foreign and must not be swallowed. `avoid` joins the
    // blocked set so the hole search skips past sibling windows instead
    // of selecting a colliding base and refusing after the fact.
    let c = ceiling?;
    let old0 = pool;
    let mut old0_occ: alloc::vec::Vec<Window> = alloc::vec::Vec::new();
    if let Some(old) = old0 {
        for o in &occ {
            if o.overlaps(&old) {
                push_unique(&mut old0_occ, *o);
            }
        }
    }
    let (fixed0, movers): (alloc::vec::Vec<Window>, alloc::vec::Vec<Window>) = match &reloc {
        RelocSet::Only(list) => {
            let mut fixed = alloc::vec::Vec::new();
            for o in &old0_occ {
                if !list.iter().any(|r| r == o) {
                    push_unique(&mut fixed, *o);
                }
            }
            let mut mv = alloc::vec::Vec::new();
            for r in list.iter() {
                if old0.is_some_and(|w| r.overlaps(&w)) {
                    push_unique(&mut mv, *r);
                }
            }
            (fixed, mv)
        }
        RelocSet::AllUsedInPool => {
            let mut mv = alloc::vec::Vec::new();
            if let Some(old) = old0 {
                for u in used.iter() {
                    if u.overlaps(&old) {
                        push_unique(&mut mv, *u);
                    }
                }
            }
            let mut fixed = alloc::vec::Vec::new();
            for o in &old0_occ {
                if !mv.iter().any(|m| m == o) {
                    push_unique(&mut fixed, *o);
                }
            }
            (fixed, mv)
        }
    };
    let mut movers = movers;
    movers.sort_by_key(|u| (core::cmp::Reverse(u.len()), u.start));

    let mut candidates: alloc::vec::Vec<u64> = alloc::vec::Vec::new();
    'holes: for h in free_holes(c, &occ) {
        if h.len() < size {
            continue;
        }
        let Some(mut base) = align_up(h.start, size) else {
            continue;
        };
        loop {
            let Some(a) = window_at(base, size) else {
                break;
            };
            if a.end > h.end {
                break;
            }
            candidates.push(base);
            if candidates.len() >= 2048 {
                break 'holes;
            }
            let Some(next) = base.checked_add(size) else {
                break;
            };
            base = next;
        }
    }
    for base in candidates {
        let Some(want) = window_at(base, size) else {
            continue;
        };
        if let Some(plan) =
            build_single_plan(base, want, old0, &occ, &old0_occ, &movers, false, c)
        {
            return Some(ChainPlacement::Expand(plan));
        }
        if !movers.is_empty() || !fixed0.is_empty() {
            if let Some(plan) =
                build_single_plan(base, want, old0, &occ, &fixed0, &movers, true, c)
            {
                return Some(ChainPlacement::Expand(plan));
            }
        }
    }
    None
}

/// Plan the Stage B placement for a `size`-byte BAR1 aperture.
///
/// - `bar1`: the target's current range (None = unassigned).
/// - `pool`: the current parent prefetchable window (the placement pool;
///   None = unreadable/disabled).
/// - `used`: occupancy EXCLUDING the target BAR1 (endpoint BARs plus
///   sibling bridge windows; entries outside `pool` are foreign
///   allocations the expansion must not swallow).
/// - `ceiling`: the validated host-decode bound for window expansion
///   (operator-pinned or EFI-read). `None` refuses expansion -
///   fail-closed, the Z170-A "289 MiB EFI descriptors are allocations,
///   not capacity" lesson.
/// - `avoid`: sibling bridge windows the expanded window must not
///   overlap (their PF/NP windows are other roots' allocations).
///
/// Returns `None` when no placement exists; the caller refuses the whole
/// rebar arm (zero writes) rather than writing a pair whose decode would
/// fall outside the parent window.
pub fn plan_placement(
    bar1: Option<Window>,
    size: u64,
    pool: Option<Window>,
    used: &[Window],
    ceiling: Option<Window>,
    avoid: &[Window],
) -> Option<Placement> {
    match plan_single_level(
        bar1,
        size,
        pool,
        used,
        ceiling,
        avoid,
        RelocSet::AllUsedInPool,
    )? {
        ChainPlacement::InPlace => Some(Placement::InPlace),
        ChainPlacement::Move { base } => Some(Placement::Move { base }),
        ChainPlacement::Expand(p) => Some(Placement::Expand(ExpandPlan {
            base: p.base,
            window: p.levels[0].new,
            reloc: p.reloc,
        })),
    }
}

/// One bridge level in a multi-level chain plan. `old` is the live
/// PF window (None when disabled/unreadable before expansion); `new`
/// is the final window for this level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelPlan {
    pub old: Option<Window>,
    pub new: Window,
}

/// Multi-level Stage B expansion plan. `levels` is ordered innermost
/// parent first (GPU parent -> ... -> root port). A level whose
/// `new == old` needs no register write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainPlan {
    pub base: u64,
    pub levels: alloc::vec::Vec<LevelPlan>,
    pub reloc: alloc::vec::Vec<(Window, u64)>,
}

/// Result of multi-level placement planning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChainPlacement {
    InPlace,
    Move { base: u64 },
    Expand(ChainPlan),
}

fn window_at(base: u64, size: u64) -> Option<Window> {
    Window::from_start_len(base, size)
}

fn round_out(start: u64, end: u64) -> Option<Window> {
    Window::new(start & !0xf_ffff, end | 0xf_ffff)
}

fn push_unique(out: &mut alloc::vec::Vec<Window>, w: Window) {
    if !out.iter().any(|x| *x == w) {
        out.push(w);
    }
}

/// Build one candidate full-chain expansion plan. `keep0` are the
/// windows level 0 must cover at their current positions (keep mode:
/// every window over the old innermost window; relocate mode: only the
/// non-relocatable fixed occupants). In relocate mode `movers` are
/// packed next to the new aperture, after first then before (issue #446:
/// the top-slot aperture ends at the ceiling, so the sibling must sit
/// below it).
#[allow(clippy::too_many_arguments)]
fn build_chain_plan_packed(
    base: u64,
    want: Window,
    wins: &[Window],
    occ: &[Window],
    keep0: &[Window],
    movers: &[Window],
    reloc: &[(Window, u64)],
    placed: &[Window],
    relocate: bool,
    ceiling: Window,
) -> Option<ChainPlan> {
    let old0 = wins[0];
    let relocated_old: &[Window] = if relocate { movers } else { &[] };
    let mut levels = alloc::vec::Vec::with_capacity(wins.len());
    let mut cover0: alloc::vec::Vec<Window> = keep0.to_vec();
    cover0.extend_from_slice(placed);
    let mut start = want.start;
    let mut end = want.end;
    for c in &cover0 {
        start = start.min(c.start);
        end = end.max(c.end);
    }
    let n0 = round_out(start, end)?;
    if !ceiling.contains_window(&n0) || crate::bridge::encode_prefetch_window(n0).is_none() {
        return None;
    }
    // Every occupancy overlapping the new innermost window must be
    // contained whole or explicitly relocated; anything else (foreign
    // allocations, or an occupancy straddling the new edge) is refused.
    if !occ_ok_after_resize(&n0, Some(old0), occ, relocated_old) {
        return None;
    }
    levels.push(LevelPlan { old: Some(wins[0]), new: n0 });
    let mut child = n0;

    for i in 1..wins.len() {
        let w_old = wins[i];
        if w_old.contains_window(&child) {
            // The child still fits the current window: no write at this
            // level, and the parent sees the unchanged window. The
            // overlap rule still applies (a straddling occupant is not
            // silently accepted).
            if !occ_ok_after_resize(&w_old, Some(w_old), occ, relocated_old) {
                return None;
            }
            levels.push(LevelPlan { old: Some(w_old), new: w_old });
            child = w_old;
            continue;
        }
        let prev = wins[i - 1];
        let mut start = child.start;
        let mut end = child.end;
        // Preserve all existing occupants of this bridge window that do
        // not belong to the target child subtree (peer switch ports,
        // endpoints on this bridge's secondary bus, etc.).
        for o in occ {
            if o.overlaps(&w_old) && !o.overlaps(&prev) {
                start = start.min(o.start);
                end = end.max(o.end);
            }
        }
        let new_w = round_out(start, end)?;
        if !ceiling.contains_window(&new_w) || crate::bridge::encode_prefetch_window(new_w).is_none() {
            return None;
        }
        // No occupancy overlapping the new parent window may be cut or
        // swallowed unless it is contained whole or was explicitly
        // relocated at the innermost level.
        if !occ_ok_after_resize(&new_w, Some(w_old), occ, relocated_old) {
            return None;
        }
        levels.push(LevelPlan { old: Some(w_old), new: new_w });
        child = new_w;
    }

    if levels.iter().all(|l| l.old == Some(l.new)) {
        return None;
    }
    Some(ChainPlan {
        base,
        levels,
        reloc: reloc.to_vec(),
    })
}

#[allow(clippy::too_many_arguments)]
fn build_chain_plan(
    base: u64,
    want: Window,
    wins: &[Window],
    occ: &[Window],
    keep0: &[Window],
    movers: &[Window],
    relocate: bool,
    ceiling: Window,
) -> Option<ChainPlan> {
    if !relocate {
        return build_chain_plan_packed(
            base, want, wins, occ, keep0, movers, &[], &[], false, ceiling,
        );
    }
    let fixed = fixed_blockers(occ, keep0, movers);
    let orders = [PackOrder::After, PackOrder::Before];
    let n_orders = if movers.is_empty() { 1 } else { 2 };
    for &order in &orders[..n_orders] {
        let Some((reloc, placed)) = pack_movers(want, movers, &fixed, order, ceiling) else {
            continue;
        };
        if let Some(plan) = build_chain_plan_packed(
            base, want, wins, occ, keep0, movers, &reloc, &placed, true, ceiling,
        ) {
            return Some(plan);
        }
    }
    None
}

/// Plan placement across a bridge chain (`windows` ordered innermost
/// parent first, up to the root port). For a single-level chain this
/// preserves `plan_placement` exactly. For deeper chains:
///
/// - `InPlace` / `Move` only use the intersection of all current
///   windows (zero bridge writes);
/// - `Expand` searches `size`-aligned holes in `ceiling` clear of
///   `used`/`avoid`, then grows only the levels that do not already
///   contain the child window. `relocatable` lists endpoint BARs behind
///   the innermost parent that may be relocated with it; outer levels
///   never relocate anything, preserving peer bridge windows and their
///   endpoints wherever they are.
pub fn plan_placement_chain(
    bar1: Option<Window>,
    size: u64,
    windows: &[Option<Window>],
    used: &[Window],
    ceiling: Option<Window>,
    avoid: &[Window],
    relocatable: &[Window],
) -> Option<ChainPlacement> {
    if size == 0 || size.count_ones() != 1 || windows.is_empty() {
        return None;
    }
    // Single-level chains keep the exact same fixed0/movers whitelist as
    // deeper chains: relay only `relocatable` endpoint BARs, preserve
    // peer bridge windows/other occupants. (The old delegation to
    // `plan_placement` dropped the whitelist and treated every used
    // window in the pool as a mover.)
    if windows.len() == 1 {
        return plan_single_level(
            bar1,
            size,
            windows[0],
            used,
            ceiling,
            avoid,
            RelocSet::Only(relocatable),
        );
    }
    // Deeper chains require live windows at every level; a disabled
    // intermediate window is not guessed.
    let mut wins: alloc::vec::Vec<Window> = alloc::vec::Vec::with_capacity(windows.len());
    for w in windows {
        wins.push((*w)?);
    }
    for i in 0..wins.len() - 1 {
        if !wins[i + 1].contains_window(&wins[i]) {
            return None;
        }
    }

    let mut occ: alloc::vec::Vec<Window> = alloc::vec::Vec::new();
    for u in used.iter().chain(avoid.iter()) {
        push_unique(&mut occ, *u);
    }
    // A relocatable endpoint BAR is still occupied until the relocation
    // runs: never place the aperture on top of it by accident.
    for r in relocatable {
        push_unique(&mut occ, *r);
    }

    // 1. In place: all current chain windows contain it and it is clear.
    if let Some(w) = bar1 {
        if w.start & (size - 1) == 0 {
            if let Some(a) = window_at(w.start, size) {
                let contained = wins.iter().all(|win| win.contains_window(&a));
                let clear = !occ.iter().any(|u| u.overlaps(&a));
                if contained && clear {
                    return Some(ChainPlacement::InPlace);
                }
            }
        }
    }

    // 2. Move inside the intersection of all live chain windows.
    let mut pool = wins[0];
    for w in &wins[1..] {
        let start = pool.start.max(w.start);
        let end = pool.end.min(w.end);
        pool = Window::new(start, end)?;
    }
    if let Some(base) = aligned_hole(pool, &occ, size, size) {
        return Some(ChainPlacement::Move { base });
    }

    // 3. Expand: search aligned holes in the ceiling clear of every
    // current occupancy/avoid window; try inner keep then relocate.
    let c = ceiling?;
    let mut blocked = occ.clone();
    // Target BAR1 is already excluded from `used` by the caller; keep
    // its old slot available as a normal hole candidate.
    if let Some(w) = bar1 {
        blocked.retain(|u| *u != w);
    }
    let mut candidates: alloc::vec::Vec<u64> = alloc::vec::Vec::new();
    'holes: for h in free_holes(c, &blocked) {
        if h.len() < size {
            continue;
        }
        let Some(mut base) = align_up(h.start, size) else {
            continue;
        };
        loop {
            let Some(a) = window_at(base, size) else {
                break;
            };
            if a.end > h.end {
                break;
            }
            candidates.push(base);
            if candidates.len() >= 2048 {
                break 'holes;
            }
            let Some(next) = base.checked_add(size) else {
                break;
            };
            base = next;
        }
    }

    let old0 = wins[0];
    let mut old0_occ: alloc::vec::Vec<Window> = alloc::vec::Vec::new();
    for o in &occ {
        if o.overlaps(&old0) {
            push_unique(&mut old0_occ, *o);
        }
    }
    let mut fixed0: alloc::vec::Vec<Window> = alloc::vec::Vec::new();
    for o in &old0_occ {
        if !relocatable.iter().any(|r| r == o) {
            fixed0.push(*o);
        }
    }
    let mut movers: alloc::vec::Vec<Window> = alloc::vec::Vec::new();
    for r in relocatable {
        if r.overlaps(&old0) {
            push_unique(&mut movers, *r);
        }
    }
    movers.sort_by_key(|u| (core::cmp::Reverse(u.len()), u.start));

    for base in candidates {
        let Some(want) = window_at(base, size) else {
            continue;
        };
        if let Some(plan) = build_chain_plan(
            base, want, &wins, &occ, &old0_occ, &movers, false, c,
        ) {
            return Some(ChainPlacement::Expand(plan));
        }
        if !movers.is_empty() || !fixed0.is_empty() {
            if let Some(plan) = build_chain_plan(
                base, want, &wins, &occ, &fixed0, &movers, true, c,
            ) {
                return Some(ChainPlacement::Expand(plan));
            }
        }
    }
    None
}


/// Prefer downward expansion that preserves the existing parent
/// window and all sibling BAR addresses.
#[allow(clippy::too_many_arguments)]
pub fn plan_preserve_downward(
    bar1: Window,
    size: u64,
    old: Window,
    gcd: Window,
    crs: Window,
    used: &[Window],
    avoid: &[Window],
    siblings: &[Window],
) -> Option<ChainPlacement> {
    if !size.is_power_of_two()
        || !old.contains_window(&bar1)
    {
        return None;
    }

    let base = old.start.checked_sub(size)? & !(size - 1);

    if base < FOUR_GIB {
        return None;
    }

    let aperture = Window::from_start_len(base, size)?;
    let added = Window::new(base, old.start.checked_sub(1)?)?;
    let candidate = Window::new(base, old.end)?;

    if !added.contains_window(&aperture)
        || !gcd.contains_window(&added)
        || !crs.contains_window(&candidate)
    {
        return None;
    }

    let mut fixed = used.to_vec();
    fixed.extend_from_slice(siblings);

    if fixed.iter().chain(avoid.iter())
        .any(|w| w.overlaps(&added))
    {
        return None;
    }

    let trial = plan_placement_chain(
        Some(bar1),
        size,
        &[Some(old)],
        &fixed,
        Some(candidate),
        avoid,
        &[],
    )?;

    match &trial {
        ChainPlacement::Expand(plan)
            if plan.base == base
                && plan.levels.len() == 1
                && plan.levels[0].old == Some(old)
                && plan.levels[0].new == candidate
                && plan.reloc.is_empty() =>
        {
            Some(trial)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Window;

    fn w(start: u64, len: u64) -> Window {
        Window::from_start_len(start, len).unwrap()
    }


    #[test]
    fn b450_preservation_regression() {
        let old = Window::new(
            0x7fe0000000, 0x7ff20fffff
        ).unwrap();

        let gcd = Window::new(
            0x840000000, 0x7fdfffffff
        ).unwrap();

        let crs = Window::new(
            0x840000000, 0x7fffffffff
        ).unwrap();

        let bar1 = w(old.start, 256 << 20);
        let demand = 8u64 << 30;

        let siblings = [
            w(0x7ff0000000, 32 << 20),
            w(0x7ff2000000, 256 << 10),
            w(0x7ff2040000, 64 << 10),
        ];

        let stock = plan_placement_chain(
            Some(bar1), demand, &[Some(old)],
            &[], Some(gcd), &[], &siblings,
        ).unwrap();

        match stock {
            ChainPlacement::Expand(p) =>
                assert_eq!(p.reloc.len(), 3),
            _ => panic!("expected stock relocation"),
        }

        let preserved = plan_preserve_downward(
            bar1, demand, old, gcd, crs,
            &[], &[], &siblings,
        ).unwrap();

        match preserved {
            ChainPlacement::Expand(p) => {
                assert_eq!(p.base, 0x7c00000000);
                assert_eq!(p.levels[0].new.end, old.end);
                assert!(p.reloc.is_empty());
            }
            _ => panic!("expected preserved expansion"),
        }

        // Reject a foreign allocation in the added range.
        let occupied = [w(0x7c00000000, 1 << 20)];

        assert!(plan_preserve_downward(
            bar1, demand, old, gcd, crs,
            &occupied, &[], &siblings,
        ).is_none());

        // Reject incomplete GCD coverage.
        let short_gcd = Window::new(
            0x7c10000000, gcd.end
        ).unwrap();

        assert!(plan_preserve_downward(
            bar1, demand, old, short_gcd, crs,
            &[], &[], &siblings,
        ).is_none());

        // Reject incomplete CRS coverage.
        let short_crs = Window::new(
            crs.start, old.end - 0x100000
        ).unwrap();

        assert!(plan_preserve_downward(
            bar1, demand, old, gcd, short_crs,
            &[], &[], &siblings,
        ).is_none());
    }


    #[test]
    fn z390_preservation_outside_crs_rejected() {
        let old = Window::new(
            0x4000000000, 0x40120fffff
        ).unwrap();

        let crs = Window::new(
            0x4000000000, 0x7fffffffff
        ).unwrap();

        let bar1 = w(old.start, 256 << 20);
        let demand = 8u64 << 30;

        let siblings = [
            w(0x4010000000, 32 << 20),
            w(0x4012000000, 256 << 10),
            w(0x4012040000, 64 << 10),
        ];

        // Downward placement falls below the Z390 host aperture.
        assert!(plan_preserve_downward(
            bar1, demand, old, crs, crs,
            &[], &[], &siblings,
        ).is_none());

        // Even hypothetical wider GCD coverage cannot override CRS.
        let wider_gcd = Window::new(
            0x3e00000000, crs.end
        ).unwrap();

        assert!(plan_preserve_downward(
            bar1, demand, old, wider_gcd, crs,
            &[], &[], &siblings,
        ).is_none());
    }

    fn base_input<'a>(pools: &'a [Window], used: &'a [Window]) -> PlanInput<'a> {
        PlanInput {
            requested_select: 11,
            requested_adv: 9,
            bar1_base: 0x20_0000_0000,
            current_top_idx: 15,
            pools,
            used,
            factory_select: 8,
            factory_adv: 2,
            turing: true,
            confidence: Confidence::High,
            allow_relocate: false,
        }
    }

    #[test]
    fn tu106_64g_pool_plans_32g_advertise_and_2g_select() {
        let pools = [w(0x20_0000_0000, 64 << 30)];
        let used = [w(0x30_0000_0000, 1 << 20)];
        let p = plan_rung(&base_input(&pools, &used));
        assert!(p.fits);
        assert_eq!(p.select_idx, 11);
        assert_eq!(p.adv_field, 9);
        assert_eq!(p.aperture, 2 << 30);
        assert_eq!(p.limit, Limit::None);
        assert!(!p.adv_clamped && !p.select_clamped);
    }

    #[test]
    fn preclaim_skip_only_when_no_above_4g_and_no_escape() {
        let low = [w(0xd000_0000, 0x1210_0000)];
        let mut os_input = base_input(&low, &[]);
        os_input.bar1_base = 0xd000_0000;
        os_input.requested_select = 13;
        os_input.requested_adv = 7;
        os_input.allow_relocate = true;
        let os_plan = plan_rung(&os_input);
        // A low pool may still fit a clamped sub-4G rung (fits=true) while
        // the requested 8G top remains NoAbove4G; Stage B plans the requested
        // demand, so the pre-claim gate must still skip.
        assert_eq!(os_plan.limit, Limit::NoAbove4G);
        assert!(preclaim_skip(Some(&os_plan), false, false));
        // Fully occupied low pool: fits=false + NoAbove4G (#495 exact shape).
        let used = [w(0xd000_0000, 0x1210_0000)];
        let mut blocked = base_input(&low, &used);
        blocked.bar1_base = 0xd000_0000;
        blocked.requested_select = 13;
        blocked.requested_adv = 7;
        blocked.allow_relocate = true;
        let blocked_plan = plan_rung(&blocked);
        assert!(!blocked_plan.fits);
        assert_eq!(blocked_plan.limit, Limit::NoAbove4G);
        assert!(preclaim_skip(Some(&blocked_plan), false, false));
        // Operator pin or a GCD descriptor reaching above 4G keeps the arm alive.
        assert!(!preclaim_skip(Some(&os_plan), true, false));
        assert!(!preclaim_skip(Some(&os_plan), false, true));
        // A fitting OS plan is never skipped.
        let high = [w(0x20_0000_0000, 64 << 30)];
        let mut fit_input = base_input(&high, &[]);
        fit_input.requested_select = 13;
        fit_input.requested_adv = 7;
        fit_input.allow_relocate = true;
        let fit_plan = plan_rung(&fit_input);
        assert!(fit_plan.fits);
        assert_eq!(fit_plan.limit, Limit::None);
        assert!(!preclaim_skip(Some(&fit_plan), false, false));
        // Unknown host model is not treated as provably impossible.
        assert!(!preclaim_skip(None, false, false));
    }

    #[test]
    fn exact_4g_demand_without_above_4g_pool_triggers_no_above_4g_and_preclaim_skip() {
        // #580 shape: 4 GiB VRAM (select=12, adv=6) on a board with only a
        // sub-4G pool; a 4 GiB-aligned non-zero base cannot fit below 4 GiB.
        let low = [w(0x4000_0000, 1 << 30)];
        let mut input = base_input(&low, &[]);
        input.bar1_base = 0x4000_0000;
        input.requested_select = 12;
        input.requested_adv = 6;
        input.allow_relocate = true;
        let p = plan_rung(&input);
        assert_eq!(p.limit, Limit::NoAbove4G);
        assert!(preclaim_skip(Some(&p), false, false));
        assert!(!preclaim_skip(Some(&p), true, false));
        assert!(!preclaim_skip(Some(&p), false, true));

        // Fully occupied sub-4G pool: fits=false + NoAbove4G.
        let used = [w(0x4000_0000, 1 << 30)];
        let mut blocked = base_input(&low, &used);
        blocked.bar1_base = 0x4000_0000;
        blocked.requested_select = 12;
        blocked.requested_adv = 6;
        blocked.allow_relocate = true;
        let blocked_plan = plan_rung(&blocked);
        assert!(!blocked_plan.fits);
        assert_eq!(blocked_plan.limit, Limit::NoAbove4G);
        assert!(preclaim_skip(Some(&blocked_plan), false, false));
    }

    #[test]
    fn exact_4g_demand_low_base_without_relocate_is_no_above_4g() {
        let high = [w(0x20_0000_0000, 64 << 30)];
        let mut input = base_input(&high, &[]);
        input.bar1_base = 0x5000_0000;
        input.requested_select = 12;
        input.requested_adv = 6;
        input.allow_relocate = false;
        let p = plan_rung(&input);
        assert!(!p.fits);
        assert_eq!(p.limit, Limit::NoAbove4G);
    }

    #[test]
    fn z170a_1g_pool_clamps_to_1g_and_names_no_above_4g() {
        let pools = [w(0x4000_0000, 1 << 30)];
        let mut input = base_input(&pools, &[]);
        input.bar1_base = 0x4000_0000;
        input.current_top_idx = 10;
        let p = plan_rung(&input);
        assert!(p.fits);
        assert_eq!(p.select_idx, 10);
        assert_eq!(p.adv_field, 4);
        assert_eq!(p.limit, Limit::NoAbove4G);
        assert!(p.adv_clamped && p.select_clamped);
    }

    #[test]
    fn b550i_16g_pool_clamps_32g_to_16g() {
        let pools = [w(0x78_0000_0000, 16 << 30)];
        let mut input = base_input(&pools, &[]);
        input.bar1_base = 0x78_0000_0000;
        input.requested_select = 15;
        let p = plan_rung(&input);
        assert!(p.fits);
        assert_eq!(p.select_idx, 14);
        assert_eq!(p.adv_field, 8);
        assert_eq!(p.limit, Limit::WindowTooSmall);
    }

    #[test]
    fn fragmentation_is_reported_even_when_a_smaller_rung_fits() {
        // 64 GiB pool; 32 used 1 GiB ranges at odd GiB offsets -> 32 GiB
        // free in 1 GiB holes (the target's own range is excluded).
        let pools = [w(0x20_0000_0000, 64 << 30)];
        let mut used = alloc::vec::Vec::new();
        for i in 0..32u64 {
            used.push(w(
                0x20_0000_0000 + (2 * i + 1) * (1 << 30),
                1 << 30,
            ));
        }
        let p = plan_rung(&base_input(&pools, &used));
        assert!(p.fits);
        assert_eq!(p.select_idx, 10); // 1 GiB
        assert_eq!(p.limit, Limit::Fragmented);
    }

    #[test]
    fn d324_low_base_is_no_above_4g_without_relocation() {
        let pools = [w(0x20_0000_0000, 64 << 30)];
        let mut input = base_input(&pools, &[]);
        input.bar1_base = 0x5000_0000;
        let p = plan_rung(&input);
        assert!(!p.fits);
        assert_eq!(p.limit, Limit::NoAbove4G);
    }

    #[test]
    fn place_base_aligns_to_advertised_demand_not_selected_size() {
        // Pool starts 2 GiB-aligned but not 32 GiB-aligned. select=11 (2 GiB),
        // advertise top=32 GiB: the relocation hole must be 32 GiB-aligned.
        let pools = [w(0x20_8000_0000, 64 << 30)];
        let mut input = base_input(&pools, &[]);
        input.bar1_base = 0x20_8000_0000;
        input.allow_relocate = true;
        let p = plan_rung(&input);
        assert!(p.fits);
        assert_eq!(p.select_idx, 11);
        assert_eq!(p.adv_field, 9);
        assert_eq!(p.place_base, Some(0x28_0000_0000));
    }

    #[test]
    fn d324_low_base_relocates_when_the_window_exists() {
        let pools = [w(0x20_0000_0000, 64 << 30)];
        let mut input = base_input(&pools, &[]);
        input.bar1_base = 0x5000_0000;
        input.allow_relocate = true;
        let p = plan_rung(&input);
        assert!(p.fits);
        assert_eq!(p.select_idx, 11);
        assert_eq!(p.adv_field, 9);
        assert_eq!(p.place_base, Some(0x20_0000_0000));
    }

    #[test]
    fn ada_64g_request_over_32g_pool_clamps_and_names_window() {
        let pools = [w(0x60_0000_0000, 32 << 30)];
        let mut input = base_input(&pools, &[]);
        input.bar1_base = 0x60_0000_0000;
        input.requested_select = 16;
        input.requested_adv = 10;
        input.turing = false;
        let p = plan_rung(&input);
        assert!(p.fits);
        assert_eq!(p.select_idx, 15);
        assert_eq!(p.adv_field, 9);
        assert_eq!(p.limit, Limit::WindowTooSmall);
    }

    #[test]
    fn turing_tamper_rejects_advertise_beyond_factory_with_factory_select() {
        let pools = [w(0x20_0000_0000, 64 << 30)];
        let mut input = base_input(&pools, &[]);
        input.requested_select = 8;
        let p = plan_rung(&input);
        assert!(!p.fits);
        assert_eq!(p.limit, Limit::Tamper);
    }

    #[test]
    fn low_confidence_never_enforces() {
        let pools = [w(0x20_0000_0000, 64 << 30)];
        let mut input = base_input(&pools, &[]);
        input.confidence = Confidence::Low;
        let p = plan_rung(&input);
        assert!(!p.enforceable);
        assert!(!p.fits);
        assert_eq!(p.limit, Limit::Unknown);
    }

    #[test]
    fn advertised_top_is_the_demand_not_the_select() {
        // A 2 GiB select with a 32 GiB advertisement on a 16 GiB pool:
        // the demand is 32 GiB, so the plan must lower the advertisement.
        let pools = [w(0x78_0000_0000, 16 << 30)];
        let mut input = base_input(&pools, &[]);
        input.bar1_base = 0x78_0000_0000;
        let p = plan_rung(&input);
        assert!(p.fits);
        assert_eq!(p.select_idx, 11);
        assert_eq!(p.adv_field, 8);
        assert!(p.adv_clamped);
        assert_eq!(p.limit, Limit::WindowTooSmall);
    }

    #[test]
    fn occupancy_limited_pool_is_window_too_small() {
        // TU106 round 16: the 64 GiB Above-4G pool carries other devices /
        // reservations; the free capacity (32 GiB) is what bounds the
        // advertisement, so 64 GiB is WindowTooSmall, not Fragmented.
        let pools = [w(0x20_0000_0000, 64 << 30)];
        let used = [w(0x28_0000_0000, 32 << 30)];
        let mut input = base_input(&pools, &used);
        input.requested_select = 15;
        input.requested_adv = 10;
        let p = plan_rung(&input);
        assert!(p.fits);
        assert_eq!(p.select_idx, 15);
        assert_eq!(p.adv_field, 9);
        assert_eq!(p.limit, Limit::WindowTooSmall);
    }

    #[test]
    fn decide_log_keeps_the_requested_pair_untouched() {
        // Even when the plan would clamp (1 GiB pool, 32 GiB request),
        // log mode passes the requested pair through unmodified: Stage A
        // observes only.
        let pools = [w(0x4000_0000, 1 << 30)];
        let mut input = base_input(&pools, &[]);
        input.bar1_base = 0x4000_0000;
        input.requested_select = 15;
        input.requested_adv = 10;
        let d = decide_arm(&input, false);
        assert_eq!(d.pair, Some((15, 10)));
        assert!(!d.skip);
        assert!(d.plan.adv_clamped);
    }

    #[test]
    fn decide_enforce_clamps_to_the_fitting_rung() {
        let pools = [w(0x78_0000_0000, 16 << 30)];
        let mut input = base_input(&pools, &[]);
        input.bar1_base = 0x78_0000_0000;
        input.requested_select = 15;
        let d = decide_arm(&input, true);
        assert_eq!(d.pair, Some((14, 8)));
        assert!(!d.skip);
        assert!(d.plan.adv_clamped);
    }

    #[test]
    fn decide_enforce_skips_when_no_rung_fits() {
        // Turing tamper shape: advertise 32 GiB with the select at the
        // factory value is refused; enforcement must write nothing.
        let pools = [w(0x20_0000_0000, 64 << 30)];
        let mut input = base_input(&pools, &[]);
        input.requested_select = 8;
        let d = decide_arm(&input, true);
        assert_eq!(d.pair, None);
        assert!(d.skip);
        assert_eq!(d.plan.limit, Limit::Tamper);
    }

    #[test]
    fn decide_enforce_skips_low_confidence_rather_than_guessing() {
        let pools = [w(0x20_0000_0000, 64 << 30)];
        let mut input = base_input(&pools, &[]);
        input.confidence = Confidence::Low;
        let d = decide_arm(&input, true);
        assert_eq!(d.pair, None);
        assert!(d.skip);
        assert_eq!(d.plan.limit, Limit::Unknown);
    }

    // ---- Stage B placement (plan_placement; issue #335 geometry) ----

    use super::Placement;

    /// Issue #335 (ASUS Z390-A, RTX 2070): parent PF window
    /// [0x4050000000, 0x40ffffffff]; behind it: BAR1 256M at
    /// 0x4050000000 (the target), BAR3 32M at 0x4060000000, USB fn
    /// 64-bit BARs at 0x4062000000/0x4062040000. BAR0 (0x6f000000) and
    /// the audio fn live in the NP window below 4G - outside the pool.
    fn p335_used() -> alloc::vec::Vec<Window> {
        alloc::vec![
            w(0x4060_0000_00, 32 << 20),
            w(0x4062_0000_00, 0x1_0000),
            w(0x4062_0400_00, 0x1_0000),
            w(0x6f00_0000, 16 << 20),
            w(0x7008_0000, 0x4000),
        ]
    }

    const P335_POOL: Window = Window {
        start: 0x4050_0000_00,
        end: 0x40ff_ffff_ff,
    };

    #[test]
    fn p335_2g_target_moves_to_the_tail_hole_no_bridge_write() {
        // select 11 (2 GiB): no 2G-aligned hole at the current base, but
        // the window tail hosts exactly [0x4080000000, 0x40ffffffff].
        let got = plan_placement(
            Some(w(0x4050_0000_00, 256 << 20)),
            2 << 30,
            Some(P335_POOL),
            &p335_used(),
            Some(w(0x4000_0000_00, 32 << 30)),
            &[],
        );
        assert_eq!(got, Some(Placement::Move { base: 0x4080_0000_00 }));
    }

    #[test]
    fn p335_1g_and_512m_targets_move_too_and_an_aligned_base_stays() {
        let used = p335_used();
        for (size, expect) in [
            (512 << 20, 0x4080_0000_00u64),
            (1 << 30, 0x4080_0000_00),
        ] {
            let got = plan_placement(
                Some(w(0x4050_0000_00, 256 << 20)),
                size,
                Some(P335_POOL),
                &used,
                None,
                &[],
            );
            assert_eq!(got, Some(Placement::Move { base: expect }), "{size:#x}");
        }
        // Already aligned+contained: the plain pair is safe (this is the
        // 8/x stock-select shape and every healthy platform).
        let got = plan_placement(
            Some(w(0x4080_0000_00, 256 << 20)),
            1 << 30,
            Some(P335_POOL),
            &used,
            None,
                &[],
        );
        assert_eq!(got, Some(Placement::InPlace));
    }

    #[test]
    fn p335_8g_target_expands_the_window_within_the_ceiling() {
        // select 13 (8 GiB): the 2.75 GiB window cannot host it; with a
        // validated ceiling the aperture lands at the first 8G-aligned
        // free base (0x4200000000 - below it only a 96 MiB hole before
        // BAR3) and the window grows to the hull that keeps BAR3/fn2
        // covered in place: [0x4060000000, 0x43ffffffff] (keep-in-place:
        // the pool and the ceiling are contiguous above 4G).
        let got = plan_placement(
            Some(w(0x4050_0000_00, 256 << 20)),
            8 << 30,
            Some(P335_POOL),
            &p335_used(),
            Some(w(0x4000_0000_00, 32 << 30)),
            &[],
        );
        assert_eq!(
            got,
            Some(Placement::Expand(ExpandPlan {
                base: 0x4200_0000_00,
                window: Window::new(0x4060_0000_00, 0x43ff_ffff_ff).unwrap(),
                reloc: alloc::vec::Vec::new(),
            }))
        );
    }

    #[test]
    fn p335_8g_without_a_ceiling_is_refused_fail_closed() {
        // The EFI-readable host descriptors are allocations, not capacity
        // (Z170-A 289 MiB lesson): no validated ceiling -> no expansion.
        let got = plan_placement(
            Some(w(0x4050_0000_00, 256 << 20)),
            8 << 30,
            Some(P335_POOL),
            &p335_used(),
            None,
            &[],
        );
        assert_eq!(got, None);
    }

    #[test]
    fn z170a_bench_32g_relocates_the_whole_pool_behind_the_aperture() {
        // Bench rounds 1-3 (2026-12-16 field), round-3 truth: the walk
        // probes every bookkeeping index (this firmware does NOT consume
        // an index for a 64-bit BAR's high dword), so the GPU's own BAR3
        // (32M at 0xd0000000, config 0x1c) is IN the behind set. The
        // USB fn pair is booked with a 256K phantom length for fn2a
        // (0xd2000000..0xd203ffff; live size 64K) and 64K for fn2b
        // (0xd2040000). BAR0 0xde000000 is outside the pool; foreign
        // above-4G allocations (0x2fe...) sit inside the pinned ceiling.
        // Keep-in-place hull spans the disjoint below/above-4G host
        // decode -> RELOCATE every behind-BAR after the new aperture,
        // sizes descending: BAR3 32M at 0x2800000000, fn2a 256K at
        // 0x2802000000, fn2b 64K at 0x2802040000, window
        // [0x2000000000, 0x28020fffff] (1 MiB outward rounding).
        let pf = Window::new(0xc000_0000, 0xd20f_ffff).unwrap();
        let used = [
            w(0xd000_0000, 32 << 20),     // GPU BAR3 (in pool, target fn)
            w(0xde00_0000, 16 << 20),     // BAR0 (outside the pool)
            w(0xd200_0000, 0x4_0000),     // USB fn BAR0 (256K phantom)
            w(0xd204_0000, 0x1_0000),     // USB fn BAR3 (in pool, cross-fn)
            w(0x2fe0_0000_00, 256 << 20), // foreign above 4G
            w(0x2ffe0_0000_0, 0x102_5000), // foreign above 4G
        ];
        let got = plan_placement(
            Some(w(0xc000_0000, 256 << 20)),
            32 << 30,
            Some(pf),
            &used,
            Some(w(0x20_0000_0000, 64 << 30)),
            &[],
        );
        assert_eq!(
            got,
            Some(Placement::Expand(ExpandPlan {
                base: 0x20_0000_0000,
                window: Window::new(0x20_0000_0000, 0x28_020f_ffff).unwrap(),
                reloc: alloc::vec![
                    (w(0xd000_0000, 32 << 20), 0x28_0000_0000),
                    (w(0xd200_0000, 0x4_0000), 0x28_0200_0000),
                    (w(0xd204_0000, 0x1_0000), 0x28_0204_0000),
                ],
            }))
        );
    }

    #[test]
    fn ceiling_does_not_have_to_be_a_power_of_two() {
        // rebar_place_at is a host-decode RANGE, not a BAR aperture: a
        // 48 GiB (non-power-of-two) ceiling starting at 128 GiB hosts the
        // same 32G relocation plan as the Z170-A 64G pool. Only the
        // aperture's size/alignment is power-of-two; the bridge window
        // registers are 1 MiB granular, not power-of-two sized.
        let pf = Window::new(0xc000_0000, 0xd20f_ffff).unwrap();
        let used = [
            w(0xd000_0000, 32 << 20),
            w(0xde00_0000, 16 << 20),
            w(0xd200_0000, 0x4_0000),
            w(0xd204_0000, 0x1_0000),
            w(0x2fe0_0000_00, 256 << 20),
            w(0x2ffe0_0000_0, 0x102_5000),
        ];
        let got = plan_placement(
            Some(w(0xc000_0000, 256 << 20)),
            32 << 30,
            Some(pf),
            &used,
            Some(Window::from_start_len(0x20_0000_0000, 48u64 << 30).unwrap()),
            &[],
        );
        assert_eq!(
            got,
            Some(Placement::Expand(ExpandPlan {
                base: 0x20_0000_0000,
                window: Window::new(0x20_0000_0000, 0x28_020f_ffff).unwrap(),
                reloc: alloc::vec![
                    (w(0xd000_0000, 32 << 20), 0x28_0000_0000),
                    (w(0xd200_0000, 0x4_0000), 0x28_0200_0000),
                    (w(0xd204_0000, 0x1_0000), 0x28_0204_0000),
                ],
            }))
        );
    }

    #[test]
    fn expansion_routes_around_a_foreign_allocation() {
        // A foreign BAR inside the ceiling kills the keep-in-place hull
        // (it would swallow it); the relocation branch packs the
        // keep-set after the aperture and the window never touches the
        // foreign range.
        let mut used = p335_used();
        used.push(w(0x4100_0000_00, 1 << 20));
        let got = plan_placement(
            Some(w(0x4050_0000_00, 256 << 20)),
            8 << 30,
            Some(P335_POOL),
            &used,
            Some(w(0x4000_0000_00, 32 << 30)),
            &[],
        );
        let Some(Placement::Expand(p)) = got else {
            panic!("relocation must route around the foreign BAR");
        };
        assert_eq!(p.base, 0x4200_0000_00);
        assert!(!used.iter().any(|u| p.window.overlaps(u) && u.start != p.base
            && u.start != 0x4050_0000_00));
        // BAR3/fn2 moved after the aperture, sizes descending.
        assert_eq!(p.reloc[0].1, 0x4400_0000_00);
        assert!(p.window.contains_window(&w(p.reloc[0].1, 32 << 20)));
    }

    #[test]
    fn expansion_skips_avoid_window_and_finds_the_next_aligned_hole() {
        // P2: avoid is part of the blocked set during the hole search. An
        // avoid window over the first 8G-aligned hole (0x4200000000) must
        // not make the planner pick it and fail the post-check - it must
        // skip to the next 8G-aligned hole (0x4400000000, 272 GiB) and
        // relocate the keep-set after it.
        let avoid = w(0x4300_0000_00, 8 << 20);
        let got = plan_placement(
            Some(w(0x4050_0000_00, 256 << 20)),
            8 << 30,
            Some(P335_POOL),
            &p335_used(),
            Some(w(0x4000_0000_00, 32 << 30)),
            &[avoid],
        );
        let Some(Placement::Expand(p)) = got else {
            panic!("expected Expand at the next aligned hole, got {got:?}");
        };
        assert_eq!(p.base, 0x4400_0000_00);
        assert!(!p.window.overlaps(&avoid));
        assert_eq!(p.window, Window::new(0x4400_0000_00, 0x4602_0f_ffff).unwrap());
        assert_eq!(p.reloc.len(), 3);
        assert_eq!(p.reloc[0].1, 0x4600_0000_00);
    }

    #[test]
    fn expansion_refuses_when_avoid_blocks_the_whole_ceiling() {
        // Genuine no-hole case: a pinned ceiling host range that is itself
        // too small for the hull still refuses (avoid present or not).
        let got = plan_placement(
            Some(w(0x4050_0000_00, 256 << 20)),
            8 << 30,
            Some(P335_POOL),
            &p335_used(),
            Some(w(0x4000_0000_00, 8 << 30)),
            &[],
        );
        assert_eq!(got, None);
    }

    #[test]
    fn expansion_never_leaves_the_ceiling_or_loses_the_keep_set() {
        // Ceiling too small for the hull -> refuse.
        let got = plan_placement(
            Some(w(0x4050_0000_00, 256 << 20)),
            8 << 30,
            Some(P335_POOL),
            &p335_used(),
            Some(w(0x4000_0000_00, 8 << 30)),
            &[],
        );
        assert_eq!(got, None);
        // Unassigned BAR1 (base 0): the D#324 low-base refusal stays at
        // the pair guard; placement still computes a legal Expand.
        let got = plan_placement(
            None,
            2 << 30,
            Some(P335_POOL),
            &p335_used(),
            Some(w(0x4000_0000_00, 32 << 30)),
            &[],
        );
        assert_eq!(got, Some(Placement::Move { base: 0x4080_0000_00 }));
    }

    #[test]
    fn non_pow2_size_is_rejected() {
        let got = plan_placement(
            Some(w(0x4050_0000_00, 256 << 20)),
            3 << 20,
            Some(P335_POOL),
            &p335_used(),
            None,
            &[],
        );
        assert_eq!(got, None);
    }

    #[test]
    fn low_window_move_searches_below_four_g() {
        // No Above-4G decoding: the live parent PF window itself is below
        // 4 GiB. Placement is address-agnostic - a 512M target moves into
        // the aligned hole [0xa0000000, 0xbfffffff] with zero bridge
        // writes; no special high-window is required for Move.
        let pool = Window::new(0x9000_0000, 0xbfff_ffff).unwrap();
        let used = [w(0x9800_0000, 128 << 20)];
        let got = plan_placement(
            Some(w(0x9000_0000, 256 << 20)),
            512 << 20,
            Some(pool),
            &used,
            None,
            &[],
        );
        assert_eq!(got, Some(Placement::Move { base: 0xa000_0000 }));
    }

    #[test]
    fn low_window_refuses_an_aperture_that_cannot_fit_below_four_g() {
        // A 2 GiB target on a sub-4G pool with no ceiling: refuse
        // (zero-write arm skip); the host decode gate is hardware, not
        // something placement can conjure.
        let pool = Window::new(0x9000_0000, 0xbfff_ffff).unwrap();
        let got = plan_placement(
            Some(w(0x9000_0000, 256 << 20)),
            2 << 30,
            Some(pool),
            &[],
            None,
            &[],
        );
        assert_eq!(got, None);
    }

    // ---- multi-level chain planner (PCIe switch topology) ----

    use super::{
        plan_placement_chain, ChainPlacement,
    };

    fn w32(start: u64, len_mib: u64) -> Window {
        Window::from_start_len(start, len_mib << 20).unwrap()
    }

    fn g(gib: u64) -> u64 {
        gib << 30
    }

    #[test]
    fn chain_single_level_matches_plan_placement_geometry() {
        let pf = Window::new(0x4050_0000_00, 0x40ff_ffff_ff).unwrap();
        let used = [
            w(0x4060_0000_00, 32 << 20),
            w(0x4062_0000_00, 0x1_0000),
            w(0x4062_0400_00, 0x1_0000),
        ];
        let ceiling = w(0x40_0000_0000, 32 << 30);
        let chain = plan_placement_chain(
            Some(w(0x4050_0000_00, 256 << 20)),
            8 << 30,
            &[Some(pf)],
            &used,
            Some(ceiling),
            &[],
            &used,
        )
        .unwrap();
        match chain {
            ChainPlacement::Expand(p) => {
                assert_eq!(p.base, 0x4200_0000_00);
                assert_eq!(p.levels.len(), 1);
                assert_eq!(p.levels[0].old, Some(pf));
                assert_eq!(p.levels[0].new, Window::new(0x4060_0000_00, 0x43ff_ffff_ff).unwrap());
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn chain_single_level_preserves_peer_bridge_window_in_pool() {
        // P2: a peer bridge window inside the pool is NOT an endpoint BAR;
        // the single-level chain planner keeps it fixed (never relocates
        // it) and grows the window hull to contain it whole.
        let pf = Window::new(0x4050_0000_00, 0x40ff_ffff_ff).unwrap();
        let peer = w(0x4090_0000_00, 8 << 20);
        let endpoint = [w(0x4060_0000_00, 32 << 20), w(0x4062_0000_00, 0x1_0000)];
        let mut used = endpoint.to_vec();
        used.push(peer);
        let ceiling = w(0x40_0000_0000, 32 << 30);
        let got = plan_placement_chain(
            Some(w(0x4050_0000_00, 256 << 20)),
            8 << 30,
            &[Some(pf)],
            &used,
            Some(ceiling),
            &[peer],
            &endpoint,
        )
        .expect("peer must be preserved, not relocated");
        match got {
            ChainPlacement::Expand(p) => {
                assert_eq!(p.base, 0x4200_0000_00);
                assert!(p.levels[0].new.contains_window(&peer));
                assert!(p.reloc.is_empty(), "peer bridge window must not relocate: {:?}", p.reloc);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn chain_single_level_refuses_when_fixed_peer_cannot_fit_ceiling() {
        // Same Z170-A disjoint below-4G/above-4G geometry but with a peer
        // bridge window inside the old pool: the fixed peer forces the
        // hull to span the disjoint host decode, so the expansion is
        // refused instead of treating the peer as a relocatable mover.
        let pf = Window::new(0xc000_0000, 0xd20f_ffff).unwrap();
        let peer = w(0xd208_0000, 0x1_0000);
        let endpoints = [
            w(0xd000_0000, 32 << 20),
            w(0xd200_0000, 0x4_0000),
            w(0xd204_0000, 0x1_0000),
        ];
        let mut used = endpoints.to_vec();
        used.push(peer);
        used.push(w(0xde00_0000, 16 << 20));
        let ceiling = w(0x20_0000_0000, 64 << 30);
        let got = plan_placement_chain(
            Some(w(0xc000_0000, 256 << 20)),
            32 << 30,
            &[Some(pf)],
            &used,
            Some(ceiling),
            &[peer],
            &endpoints,
        );
        assert_eq!(got, None, "fixed peer cannot be relocated or spanned to the ceiling");
    }

    #[test]
    fn chain_single_level_straddling_peer_is_contained_whole() {
        // P2 straddling occupancy: a peer window that starts inside the
        // old pool and extends past its end must be contained whole in
        // the new window (no partial cut).
        let old = Window::from_start_len(0x10_0000_0000, 4 << 30).unwrap();
        let peer = Window::new(0x10_f000_0000, 0x11_1000_0000).unwrap();
        let ceiling = Window::from_start_len(0x10_0000_0000, 16 << 30).unwrap();
        let got = plan_placement_chain(
            Some(w(0x10_0000_0000, 256 << 20)),
            8 << 30,
            &[Some(old)],
            &[peer],
            Some(ceiling),
            &[peer],
            &[],
        )
        .expect("straddling peer fits the ceiling when contained");
        match got {
            ChainPlacement::Expand(p) => {
                assert_eq!(p.base, 0x12_0000_0000);
                assert!(p.levels[0].new.contains_window(&peer));
                assert!(p.reloc.is_empty());
            }
            other => panic!("unexpected {other:?}"),
        }
        // An occupancy overlapping the new window that is neither
        // contained whole nor explicitly relocated must be refused by the
        // tightened overlap rule (the old `overlaps(old)` blanket
        // exemption accepted partial cuts).
        let new_w = Window::new(0x12_0000_0000, 0x13_ffff_ffff).unwrap();
        // Spans across old (ends 0x10_ffff_ffff) into new (starts
        // 0x12_0000_0000): overlaps both, not contained in new, not
        // relocated -> a partial cut the old `overlaps(old)` exemption
        // would have allowed.
        let straddler = Window::new(0x10_f000_0000, 0x12_1fff_ffff).unwrap();
        assert!(straddler.overlaps(&old));
        assert!(straddler.overlaps(&new_w));
        assert!(!new_w.contains_window(&straddler));
        assert!(!occ_ok_after_resize(&new_w, Some(old), &[straddler], &[]));
        let contained = Window::new(0x12_0000_0000, 0x12_00ff_ffff).unwrap();
        // Contained occupancy that overlaps the old window remains legal.
        let old_overlap = Window::new(0x11_f000_0000, 0x12_0fff_ffff).unwrap();
        assert!(occ_ok_after_resize(
            &new_w,
            Some(old_overlap),
            &[contained],
            &[]
        ));
        assert!(occ_ok_after_resize(&new_w, Some(old), &[straddler], &[straddler]));
        let foreign = Window::new(0x13_f000_0000, 0x14_0fff_ffff).unwrap();
        assert!(!occ_ok_after_resize(&new_w, Some(old), &[foreign], &[]));
    }

    #[test]
    fn width_and_pin_helpers() {
        // P1.3 width guard: 32-bit BARs cannot carry an above-4G base.
        assert!(bar_base_fits_width(false, 0xffff_ffff));
        assert!(!bar_base_fits_width(false, 0x1_0000_0000));
        assert!(bar_base_fits_width(true, 0x1_0000_0000));
        // P1.1 pin cross-check against High _CRS pool.
        let crs = w(0x20_0000_0000, 64 << 30);
        assert!(pinned_ceiling_ok(w(0x20_0000_0000, 64 << 30), Some(crs)));
        assert!(!pinned_ceiling_ok(w(0x18_0000_0000, 64 << 30), Some(crs)));
        assert!(pinned_ceiling_ok(w(0x18_0000_0000, 64 << 30), None));
    }

    #[test]
    fn chain_inplace_and_move_use_the_intersection() {
        let w1 = Window::from_start_len(0x10_0000_0000, 8 * g(1)).unwrap();
        let w0 = Window::from_start_len(0x10_0000_0000, 4 * g(1)).unwrap();
        let windows = [Some(w0), Some(w1)];
        // In place.
        let got = plan_placement_chain(
            Some(w(0x10_0000_0000, 256 << 20)),
            256 << 20,
            &windows,
            &[],
            Some(w1),
            &[],
            &[],
        )
        .unwrap();
        assert!(matches!(got, ChainPlacement::InPlace));

        // Move inside the intersection (intersection is w0, 4G).
        let used = [w(0x10_0000_0000, g(1))];
        let got = plan_placement_chain(
            Some(w(0x10_0000_0000, 256 << 20)),
            g(1),
            &windows,
            &used,
            Some(w1),
            &[],
            &[],
        )
        .unwrap();
        assert_eq!(got, ChainPlacement::Move { base: 0x10_4000_0000 });
    }

    #[test]
    fn chain_expands_only_innermost_when_upstream_already_contains_it() {
        let ceiling = Window::from_start_len(0x10_0000_0000, 16 * g(1)).unwrap();
        let w1 = Window::from_start_len(0x10_0000_0000, 8 * g(1)).unwrap();
        let w0 = Window::from_start_len(0x10_0000_0000, 4 * g(1)).unwrap();
        let windows = [Some(w0), Some(w1)];
        let got = plan_placement_chain(
            Some(w(0x10_0000_0000, 256 << 20)),
            8 * g(1),
            &windows,
            &[],
            Some(ceiling),
            &[],
            &[],
        )
        .unwrap();
        match got {
            ChainPlacement::Expand(p) => {
                assert_eq!(p.base, 0x10_0000_0000);
                assert_eq!(p.levels.len(), 2);
                assert_eq!(p.levels[0].new, Window::from_start_len(0x10_0000_0000, 8 * g(1)).unwrap());
                assert_eq!(p.levels[1].new, w1, "upstream window unchanged");
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn chain_expands_upstream_and_preserves_peer_window() {
        let ceiling = Window::from_start_len(0x10_0000_0000, 16 * g(1)).unwrap();
        // W0: [0x10_0000_0000, 0x10_ffff_ffff] (4 GiB)
        // W1: [0x10_0000_0000, 0x11_ffff_ffff] (8 GiB)
        // peer DSP window inside W1 but outside W0: [0x11_0000_0000, 0x11_ffff_ffff]
        let w0 = Window::from_start_len(0x10_0000_0000, 4 * g(1)).unwrap();
        let w1 = Window::from_start_len(0x10_0000_0000, 8 * g(1)).unwrap();
        let peer = Window::from_start_len(0x11_0000_0000, 4 * g(1)).unwrap();
        let windows = [Some(w0), Some(w1)];
        let used = [peer];
        let avoid = [peer];
        let got = plan_placement_chain(
            Some(w(0x10_0000_0000, 256 << 20)),
            8 * g(1),
            &windows,
            &used,
            Some(ceiling),
            &avoid,
            &[],
        )
        .unwrap();
        match got {
            ChainPlacement::Expand(p) => {
                assert_eq!(p.base, 0x12_0000_0000);
                // W0 new covers [0x12..0x13ffffffff].
                assert_eq!(p.levels[0].new, Window::from_start_len(0x12_0000_0000, 8 * g(1)).unwrap());
                // W1 new must cover the peer at 0x11.. and the new child.
                let n1 = p.levels[1].new;
                assert!(n1.contains_window(&peer));
                assert!(n1.contains_window(&p.levels[0].new));
                assert_eq!(n1.start, 0x11_0000_0000);
                assert_eq!(n1.end, 0x13_ffff_ffff);
                assert!(p.reloc.is_empty());
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn chain_relocates_inner_bars_and_expands_outer_around_peer() {
        let ceiling = Window::from_start_len(0x10_0000_0000, 32 * g(1)).unwrap();
        let w0 = Window::from_start_len(0x10_0000_0000, 4 * g(1)).unwrap();
        let w1 = Window::from_start_len(0x10_0000_0000, 8 * g(1)).unwrap();
        let peer = Window::from_start_len(0x11_0000_0000, 4 * g(1)).unwrap();
        let bar0 = w32(0x10_1000_0000, 1); // 1 MiB endpoint BAR inside W0
        let windows = [Some(w0), Some(w1)];
        let used = [peer, bar0];
        let avoid = [peer];
        let relocatable = [bar0];
        let got = plan_placement_chain(
            Some(w(0x10_0000_0000, 256 << 20)),
            8 * g(1),
            &windows,
            &used,
            Some(ceiling),
            &avoid,
            &relocatable,
        )
        .unwrap();
        match got {
            ChainPlacement::Expand(p) => {
                assert_eq!(p.base, 0x12_0000_0000);
                assert_eq!(p.reloc, alloc::vec![(bar0, 0x14_0000_0000)]);
                assert_eq!(
                    p.levels[0].new,
                    Window::new(0x12_0000_0000, 0x14_000f_ffff).unwrap()
                );
                let n1 = p.levels[1].new;
                assert!(n1.contains_window(&peer));
                assert!(n1.contains_window(&p.levels[0].new));
                assert_eq!(n1.start, 0x11_0000_0000);
                assert_eq!(n1.end, 0x14_000f_ffff);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn chain_refuses_when_ceiling_has_no_room_for_outer_hull() {
        // 12 GiB ceiling; W1 8G with peer occupying its upper half; the
        // 8G target only fits at 0x12_0000_0000 but that leaves < 8G
        // and no room for a 0x12-aligned target in this ceiling.
        let ceiling = Window::from_start_len(0x10_0000_0000, 12 * g(1)).unwrap();
        let w0 = Window::from_start_len(0x10_0000_0000, 4 * g(1)).unwrap();
        let w1 = Window::from_start_len(0x10_0000_0000, 8 * g(1)).unwrap();
        let peer = Window::from_start_len(0x11_0000_0000, 4 * g(1)).unwrap();
        let got = plan_placement_chain(
            Some(w(0x10_0000_0000, 256 << 20)),
            8 * g(1),
            &[Some(w0), Some(w1)],
            &[peer],
            Some(ceiling),
            &[peer],
            &[],
        );
        assert!(got.is_none());
    }

    #[test]
    fn chain_outer_hull_stops_before_foreign_window() {
        // 16 GiB ceiling; W0 4G inside W1 8G; a peer window occupies
        // W1's upper half; a foreign fixed window starts at 0x14.. so
        // the only 8G-aligned hole is 0x12..0x13. The outer hull spans
        // from the peer's 0x11.. start to 0x13.. and must stop before
        // the foreign window.
        let ceiling = Window::from_start_len(0x10_0000_0000, 16 * g(1)).unwrap();
        let w0 = Window::from_start_len(0x10_0000_0000, 4 * g(1)).unwrap();
        let w1 = Window::from_start_len(0x10_0000_0000, 8 * g(1)).unwrap();
        let peer = Window::from_start_len(0x11_0000_0000, 4 * g(1)).unwrap();
        let foreign = Window::new(0x14_0000_0000, 0x1f_ffff_ffff).unwrap();
        let used = [peer, foreign];
        let avoid = [peer, foreign];
        let got = plan_placement_chain(
            Some(w(0x10_0000_0000, 256 << 20)),
            8 * g(1),
            &[Some(w0), Some(w1)],
            &used,
            Some(ceiling),
            &avoid,
            &[],
        );
        let p = match got.expect("feasible") {
            ChainPlacement::Expand(p) => p,
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(p.base, 0x12_0000_0000);
        assert_eq!(p.levels[1].new, Window::new(0x11_0000_0000, 0x13_ffff_ffff).unwrap());
        assert!(!p.levels[1].new.overlaps(&foreign));
    }

    #[test]
    fn chain_refuses_non_nested_and_disabled_windows() {
        let lo = Window::from_start_len(0x10_0000_0000, 4 * g(1)).unwrap();
        let hi = Window::from_start_len(0x20_0000_0000, 4 * g(1)).unwrap();
        assert!(plan_placement_chain(
            Some(w(0x10_0000_0000, 256 << 20)),
            g(1),
            &[Some(lo), Some(hi)],
            &[],
            Some(hi),
            &[],
            &[],
        )
        .is_none());
        assert!(plan_placement_chain(
            Some(w(0x10_0000_0000, 256 << 20)),
            g(1),
            &[Some(lo), None],
            &[],
            Some(lo),
            &[],
            &[],
        )
        .is_none());
    }

    #[test]
    fn chain_refuses_when_outer_window_is_32bit_ceiling_limited() {
        // target 8G cannot fit below 4G and ceiling is 4G: no candidate.
        let ceiling = Window::from_start_len(0x8000_0000, 2 * g(1)).unwrap();
        let w0 = Window::from_start_len(0x8000_0000, 256u64 << 20).unwrap();
        let w1 = Window::from_start_len(0x8000_0000, 2 * g(1)).unwrap();
        let got = plan_placement_chain(
            Some(w(0x8000_0000, 256 << 20)),
            8 * g(1),
            &[Some(w0), Some(w1)],
            &[],
            Some(ceiling),
            &[],
            &[],
        );
        assert!(got.is_none());
    }

    #[test]
    fn issue446_top_slot_relocates_sibling_before_the_aperture() {
        // Issue #446 (MSI B660M MORTAR + 2x modded RTX 3080 20GB):
        // host _CRS 256 GiB [0x40_0000_0000, 0x7f_ffff_ffff]; iGPU BAR2
        // occupies the lower 128 GiB; all 32G-aligned slots except the
        // top one are occupied. The top slot's 32G aperture ends exactly
        // at the ceiling, so the target's own 32M BAR3 (old 0x60_1000_0000,
        // in the target's 288M parent PF window) must be relocated BELOW
        // the aperture to 0x77_fe00_0000. This used to be refused because
        // sibling packing only searched after want.end.
        let ceiling = Window::new(0x40_0000_0000, 0x7f_ffff_ffff).unwrap();
        let pf = Window::new(0x60_0000_0000, 0x60_11ff_ffff).unwrap(); // 288M
        let igpu_bar2 = Window::new(0x40_0000_0000, 0x5f_ffff_ffff).unwrap();
        let igpu_bar0 = w(0x60_3300_0000, 256 << 20);
        let cluster = Window::new(0x60_3410_0000, 0x60_3412_bfff).unwrap();
        let gpu0_win = Window::new(0x68_0000_0000, 0x70_01ff_ffff).unwrap();
        let gpu0_bar1 = w(0x68_0000_0000, 32 << 30);
        let gpu0_bar3 = w(0x70_0000_0000, 32 << 20);
        let gpu1_bar3 = w(0x60_1000_0000, 32 << 20);
        let used = [
            igpu_bar2,
            igpu_bar0,
            cluster,
            gpu0_win,
            gpu0_bar1,
            gpu0_bar3,
            gpu1_bar3,
        ];
        let got = plan_placement_chain(
            Some(w(0x60_0000_0000, 256 << 20)),
            32 << 30,
            &[Some(pf)],
            &used,
            Some(ceiling),
            &[gpu0_win],
            &[gpu1_bar3],
        )
        .expect("top slot must host GPU1 with its BAR3 below");
        let ChainPlacement::Expand(p) = got else {
            panic!("expected Expand, got {got:?}");
        };
        assert_eq!(p.base, 0x78_0000_0000);
        assert_eq!(p.levels.len(), 1);
        assert_eq!(p.levels[0].old, Some(pf));
        assert_eq!(
            p.levels[0].new,
            Window::new(0x77_fe00_0000, 0x7f_ffff_ffff).unwrap()
        );
        assert_eq!(p.reloc, alloc::vec![(gpu1_bar3, 0x77_fe00_0000)]);
        assert!(p.levels[0].new.contains_window(&Window::from_start_len(0x78_0000_0000, 32 << 30).unwrap()));
        assert!(p.levels[0].new.contains_window(&w(0x77_fe00_0000, 32 << 20)));
    }

}
