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
    /// The demand is above 4 GiB and no pool lives there.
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
    if demand > FOUR_GIB && input.pools.iter().all(|p| p.end < FOUR_GIB) {
        return Limit::NoAbove4G;
    }
    if input.bar1_base == 0 {
        return Limit::BarDowngraded;
    }
    if !input.allow_relocate && input.bar1_base < FOUR_GIB && demand > FOUR_GIB {
        // A sub-4G base cannot host an above-4G aperture; Windows will not
        // move it when only the advertisement grows (D#324).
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
    let place_base = if input.allow_relocate && select_idx > 0 {
        fits_at(input, select_idx)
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
    if size == 0 || size.count_ones() != 1 {
        return None;
    }

    // 1. In place: the live base already decodes the aperture legally.
    if let Some(w) = bar1 {
        if w.start & (size - 1) == 0 {
            if let Some(win) = Window::from_start_len(w.start, size) {
                let contained = pool.is_some_and(|p| p.contains_window(&win));
                let clear = !used.iter().any(|u| u.overlaps(&win));
                if contained && clear {
                    return Some(Placement::InPlace);
                }
            }
        }
    }

    // 2. Move inside the current window: zero bridge writes. The #335
    // shape lands here (2 GiB at 0x4080000000 inside the existing
    // [0x4050000000, 0x40ffffffff]).
    if let Some(p) = pool {
        if let Some(base) = aligned_hole(p, used, size, size) {
            return Some(Placement::Move { base });
        }
    }

    // 3. Expand: place inside the ceiling, then grow the parent window to
    // cover the new aperture AND everything the current window serves.
    // Entries inside the current pool are necessarily behind this bridge
    // (a PF window only serves its own secondary bus) - the keep-set;
    // entries outside it are foreign and must not be swallowed.
    let c = ceiling?;
    let base = aligned_hole(c, used, size, size)?;
    let want = Window::from_start_len(base, size)?;
    let behind: alloc::vec::Vec<Window> = used
        .iter()
        .copied()
        .filter(|u| pool.is_some_and(|p| u.overlaps(&p)))
        .collect();
    let foreign_overlap = |win: &Window| {
        used.iter()
            .any(|u| !pool.is_some_and(|p| u.overlaps(&p)) && u.overlaps(win))
            || avoid.iter().any(|a| a.overlaps(win))
    };

    // 3a. Keep-in-place: the hull of {keep-set + aperture} fits the
    // ceiling whole (the #335 shape - BAR3/fn2 above 4G already inside
    // the pool's region).
    let mut start = want.start;
    let mut end = want.end;
    for u in &behind {
        start = start.min(u.start);
        end = end.max(u.end);
    }
    // Window registers are 1 MiB granular: round the hull outward.
    let hull = Window::new(start & !0xf_ffff, end | 0xf_ffff)?;
    if c.contains_window(&hull)
        && !foreign_overlap(&hull)
        && behind.iter().all(|u| hull.contains_window(u))
    {
        return Some(Placement::Expand(ExpandPlan {
            base,
            window: hull,
            reloc: alloc::vec::Vec::new(),
        }));
    }

    // 3b. Relocate: the host decode is disjoint around the move (the
    // bench field case - the old pool sits below 4G, the ceiling above,
    // one window cannot span both). Pack the keep-set AFTER the new
    // aperture, each entry at its natural (size) alignment, largest
    // first - the classic allocator order. Everything the old window
    // served ends up inside the new one; nothing foreign is touched.
    let mut movers = behind.clone();
    movers.sort_by_key(|u| core::cmp::Reverse(u.len()));
    let mut reloc = alloc::vec::Vec::new();
    let mut cursor = want.end.checked_add(1)?;
    for u in &movers {
        let at = align_up(cursor, u.len())?;
        let end = at.checked_add(u.len())?.checked_sub(1)?;
        reloc.push((*u, at));
        cursor = match end.checked_add(1) {
            Some(e) => e,
            None => return None,
        };
    }
    let window = Window::new(want.start & !0xf_ffff, cursor.checked_sub(1)? | 0xf_ffff)?;
    if !c.contains_window(&window) || foreign_overlap(&window) {
        return None;
    }
    Some(Placement::Expand(ExpandPlan { base, window, reloc }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Window;

    fn w(start: u64, len: u64) -> Window {
        Window::from_start_len(start, len).unwrap()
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
    fn expansion_refuses_when_both_branches_collide() {
        // A sibling bridge window covering the hull span AND the
        // relocation packing region refuses both branches.
        let got = plan_placement(
            Some(w(0x4050_0000_00, 256 << 20)),
            8 << 30,
            Some(P335_POOL),
            &p335_used(),
            Some(w(0x4000_0000_00, 32 << 30)),
            &[w(0x4300_0000_00, 8 << 20)],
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
}
