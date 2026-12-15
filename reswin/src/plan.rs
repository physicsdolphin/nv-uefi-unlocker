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

/// `enforce == false` (the default `rebar_fit = log`) always returns the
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
}
