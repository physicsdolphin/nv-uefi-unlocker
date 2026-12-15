//! Stage A platform-window scenarios through the shared `reswin` planner
//! (`decide_arm`), i.e. the exact code the loader's preflight calls.
//!
//! Each scenario names its field evidence:
//! - TU106 rounds 15/16/19 (Z170-A 64 GiB pool): the demand is the
//!   *largest advertised* size, aligned - 64 GiB advertisement = Code 12,
//!   32 GiB fits;
//! - B550I #315: 16 GiB works, 32 GiB dies before the kernel;
//! - D#324: a sub-4G BAR1 base is never moved by Windows (8/9 -> Code 43);
//!   opening `Above 4GB MMIO BIOS assignment` moves the base and 11/9 works;
//! - 4090 48G: a 64 GiB request over a 32 GiB pool clamps to 32 GiB;
//! - Turing tamper: advertise beyond the factory domain with the select at
//!   the factory value is refused by GSP-RM (Code 43).
//!
//! The write journal encodes the constitution: a refused arm performs
//! ZERO BAR writes (the preflight runs before claim/SBR).

use reswin::crs::Confidence;
use reswin::map::Window;
use reswin::plan::{decide_arm, ArmDecision, Limit, PlanInput};

const FB_OFF: u32 = 0x0008_8610;
const CTL_OFF: u32 = 0x0008_8bc0;

fn w(start: u64, len: u64) -> Window {
    Window::from_start_len(start, len).unwrap()
}

struct Case<'a> {
    select: u8,
    adv: u8,
    base: u64,
    turing: bool,
    pools: &'a [Window],
    used: &'a [Window],
    confidence: Confidence,
}

fn input<'a>(c: &'a Case<'a>) -> PlanInput<'a> {
    PlanInput {
        requested_select: c.select,
        requested_adv: c.adv,
        bar1_base: c.base,
        current_top_idx: 15,
        pools: c.pools,
        used: c.used,
        factory_select: 8,
        factory_adv: 2,
        turing: c.turing,
        confidence: c.confidence,
        allow_relocate: false,
    }
}

/// Model of the loader's arm flow: the preflight decides, then the write
/// journal records exactly the writes the pair would issue (one for the
/// 0x610 advertise field, one for the 0xBC0 select; 0 on a side = that
/// write is skipped).
#[derive(Default)]
struct Journal {
    writes: Vec<(u32, u32)>,
}

fn run_arm(decision: &ArmDecision) -> Journal {
    let mut j = Journal::default();
    let Some((select, adv)) = decision.pair else {
        return j; // refusal: zero writes
    };
    if adv != 0 {
        j.writes.push((FB_OFF, 0x800 | (u32::from(adv) << 7)));
    }
    if select != 0 {
        j.writes.push((CTL_OFF, u32::from(select) << 8));
    }
    j
}

#[test]
fn tu106_z170a_64g_pool_log_mode_keeps_the_code12_shape() {
    // Rounds 15/16: the 64 GiB Above-4G pool carries other devices /
    // reservations, so the largest aligned hole is 32 GiB; advertise 64 GiB
    // (field 10) demands 64 GiB aligned -> Code 12. Log mode must NOT
    // silently fix it (Stage A is observe-only); it reports the limit.
    let pools = [w(0x20_0000_0000, 64 << 30)];
    let used = [w(0x28_0000_0000, 32 << 30)]; // leaves 32 GiB at the base
    let c = Case {
        select: 15,
        adv: 10,
        base: 0x20_0000_0000,
        turing: true,
        pools: &pools,
        used: &used,
        confidence: Confidence::High,
    };
    let d = decide_arm(&input(&c), false);
    assert_eq!(d.pair, Some((15, 10)), "log mode keeps the requested pair");
    assert!(d.plan.adv_clamped, "the plan names 32 GiB as the fit");
    assert_eq!(run_arm(&d).writes.len(), 2);
}

#[test]
fn tu106_z170a_64g_pool_enforce_clamps_advertise_to_32g() {
    let pools = [w(0x20_0000_0000, 64 << 30)];
    let used = [w(0x28_0000_0000, 32 << 30)];
    let c = Case {
        select: 15,
        adv: 10,
        base: 0x20_0000_0000,
        turing: true,
        pools: &pools,
        used: &used,
        confidence: Confidence::High,
    };
    let d = decide_arm(&input(&c), true);
    assert_eq!(d.pair, Some((15, 9)), "32 GiB select, 32 GiB advertise");
    assert_eq!(d.plan.limit, Limit::WindowTooSmall);
    let j = run_arm(&d);
    assert_eq!(j.writes, vec![(FB_OFF, 0xC80), (CTL_OFF, 15 << 8)]);
}

#[test]
fn b550i_16g_pool_enforce_drops_both_sides_to_16g() {
    // #315: 16 GiB enters Windows, 32 GiB dies before the kernel.
    let pools = [w(0x78_0000_0000, 16 << 30)];
    let c = Case {
        select: 15,
        adv: 9,
        base: 0x78_0000_0000,
        turing: true,
        pools: &pools,
        used: &[],
        confidence: Confidence::High,
    };
    let d = decide_arm(&input(&c), true);
    assert_eq!(d.pair, Some((14, 8)));
    assert_eq!(d.plan.limit, Limit::WindowTooSmall);
    assert_eq!(run_arm(&d).writes.len(), 2);
}

#[test]
fn z170a_1g_pool_enforce_clamps_to_1g_and_names_no_above_4g() {
    let pools = [w(0x4000_0000, 1 << 30)];
    let c = Case {
        select: 11,
        adv: 9,
        base: 0x4000_0000,
        turing: true,
        pools: &pools,
        used: &[],
        confidence: Confidence::High,
    };
    let d = decide_arm(&input(&c), true);
    assert_eq!(d.pair, Some((10, 4)));
    assert_eq!(d.plan.limit, Limit::NoAbove4G);
}

#[test]
fn d324_low_base_refuses_the_pair_even_with_a_64g_pool() {
    // D#324: firmware placed BAR1 at 0x50000000 (256 MiB factor); Windows
    // does not move it when only the advertisement grows. Enforcement must
    // write nothing, not merely clamp the advertisement.
    let pools = [w(0x60_0000_0000, 64 << 30)];
    let c = Case {
        select: 11,
        adv: 9,
        base: 0x5000_0000,
        turing: true,
        pools: &pools,
        used: &[],
        confidence: Confidence::High,
    };
    let d = decide_arm(&input(&c), true);
    assert_eq!(d.pair, None);
    assert!(d.skip);
    assert_eq!(d.plan.limit, Limit::NoAbove4G);
    assert!(run_arm(&d).writes.is_empty(), "refusal performs zero writes");
}

#[test]
fn d324_high_base_after_bios_option_places_32g() {
    // The reporter's `Above 4GB MMIO BIOS assignment` moved the base to
    // 0x6000000000; 11/9 then works and the Windows arbiter grows to 32 GiB.
    let pools = [w(0x60_0000_0000, 64 << 30)];
    let c = Case {
        select: 11,
        adv: 9,
        base: 0x60_0000_0000,
        turing: true,
        pools: &pools,
        used: &[],
        confidence: Confidence::High,
    };
    let d = decide_arm(&input(&c), true);
    assert_eq!(d.pair, Some((11, 9)));
    assert!(!d.skip);
}

#[test]
fn no_64bit_pool_clamps_into_the_low_pool_and_names_no_above_4g() {
    // Below-4G pool only: the above-4G demand is refused, but a 2 GiB rung
    // that is legal below 4G is still offered (a 2G BAR under 4G is a
    // valid placement, not a downgrade).
    let pools = [w(0x8000_0000, 2 << 30)]; // below 4G only
    let c = Case {
        select: 11,
        adv: 9,
        base: 0x8000_0000,
        turing: true,
        pools: &pools,
        used: &[],
        confidence: Confidence::Medium,
    };
    let d = decide_arm(&input(&c), true);
    assert_eq!(d.pair, Some((11, 5)), "2 GiB rung, advertise top 2 GiB");
    assert_eq!(d.plan.limit, Limit::NoAbove4G);
    assert_eq!(run_arm(&d).writes.len(), 2);
}

#[test]
fn fragmentation_clamps_to_a_small_aligned_hole() {
    // 64 GiB pool, alternating 1 GiB used ranges: 32 GiB free in total but
    // no 32 GiB aligned hole.
    let pools = [w(0x20_0000_0000, 64 << 30)];
    let mut used = Vec::new();
    for i in 0..32u64 {
        used.push(w(0x20_0000_0000 + (2 * i + 1) * (1 << 30), 1 << 30));
    }
    let c = Case {
        select: 11,
        adv: 9,
        base: 0x20_0000_0000,
        turing: true,
        pools: &pools,
        used: &used,
        confidence: Confidence::High,
    };
    let d = decide_arm(&input(&c), true);
    assert_eq!(d.plan.limit, Limit::Fragmented);
    assert_eq!(d.pair, Some((10, 4)), "1 GiB rung");
}

#[test]
fn turing_tamper_enforce_skips_with_zero_writes() {
    // D#324: advertise 32 GiB with select at the factory value -> Code 43.
    let pools = [w(0x20_0000_0000, 64 << 30)];
    let c = Case {
        select: 8,
        adv: 9,
        base: 0x20_0000_0000,
        turing: true,
        pools: &pools,
        used: &[],
        confidence: Confidence::High,
    };
    let d = decide_arm(&input(&c), true);
    assert_eq!(d.pair, None);
    assert_eq!(d.plan.limit, Limit::Tamper);
    assert!(run_arm(&d).writes.is_empty());
}

#[test]
fn ada_4090_64g_request_over_32g_pool_clamps_to_32g() {
    let pools = [w(0x60_0000_0000, 32 << 30)];
    let c = Case {
        select: 16,
        adv: 10,
        base: 0x60_0000_0000,
        turing: false,
        pools: &pools,
        used: &[],
        confidence: Confidence::High,
    };
    let d = decide_arm(&input(&c), true);
    assert_eq!(d.pair, Some((15, 9)));
    assert_eq!(d.plan.limit, Limit::WindowTooSmall);
}

#[test]
fn low_confidence_enforce_skips_instead_of_guessing() {
    let c = Case {
        select: 11,
        adv: 9,
        base: 0x20_0000_0000,
        turing: true,
        pools: &[],
        used: &[],
        confidence: Confidence::Low,
    };
    let d = decide_arm(&input(&c), true);
    assert_eq!(d.pair, None);
    assert_eq!(d.plan.limit, Limit::Unknown);
    assert!(run_arm(&d).writes.is_empty());
    // Log mode still passes the request (it is the operator's bench arm).
    let d = decide_arm(&input(&c), false);
    assert_eq!(d.pair, Some((11, 9)));
}

#[test]
fn zero_side_requests_issue_no_write_for_that_side() {
    // The ini "0 = don't touch" spelling: 11/0 writes only the control.
    let pools = [w(0x60_0000_0000, 64 << 30)];
    let c = Case {
        select: 11,
        adv: 0,
        base: 0x60_0000_0000,
        turing: true,
        pools: &pools,
        used: &[],
        confidence: Confidence::High,
    };
    let d = decide_arm(&input(&c), false);
    let j = run_arm(&d);
    assert_eq!(j.writes, vec![(CTL_OFF, 11 << 8)]);
}
