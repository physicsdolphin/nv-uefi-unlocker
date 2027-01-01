//! Sibling root-port reclaim scenarios for `rebar_realloc =
//! best-effort-with-reclaim` (issue #535 geometry).
//!
//! #535: the EFI root-bridge prefetchable host aperture was
//! `[0xb800000000, 0xf8120fffff]` (256 GiB + 288 MiB). A sibling root
//! port (`00:02.2`) held `[0xb800000000, 0xf7ffffffff]` (256 GiB), leaving
//! the GPU parent port only its 288 MiB window `[0xf800000000,
//! 0xf8120fffff]`. An 8 GiB ReBAR demand found no legal placement and was
//! correctly refused. The reclaim fallback shrinks the sibling window to
//! the minimal envelope covering its real downstream resources, then the
//! planner expands the GPU parent port into the freed space.

use reswin::map::Window;
use reswin::plan::{plan_placement_chain, ChainPlacement};
use reswin::reclaim::{
    sibling_shrink_candidates, BridgeWindow, EndpointBarWindow, ShrinkPlan,
};

fn w(start: u64, len: u64) -> Window {
    Window::from_start_len(start, len).unwrap()
}

fn bridge(
    bus: usize,
    dev: usize,
    fun: usize,
    primary: u8,
    secondary: u8,
    subordinate: u8,
    prefetch: Option<Window>,
) -> BridgeWindow {
    BridgeWindow {
        seg: 0,
        bus,
        dev,
        fun,
        primary,
        secondary,
        subordinate,
        is_root_port: true,
        prefetch,
        mem: None,
    }
}

fn replace_occ(v: &[Window], old: Window, new: Option<Window>) -> Vec<Window> {
    let mut out = Vec::new();
    for w in v {
        if *w == old {
            if let Some(n) = new {
                out.push(n);
            }
        } else {
            out.push(*w);
        }
    }
    out
}

#[test]
fn issue_535_shrink_sibling_root_port_to_tiny_downstream_enables_8g() {
    let ceiling = w(0xb800_0000_00, (256u64 << 30) + (288u64 << 20));
    let gpu_pf = w(0xf800_0000_00, 288u64 << 20);
    let sibling_old = w(0xb800_0000_00, 256u64 << 30);
    let chain = bridge(0, 1, 1, 0, 1, 1, Some(gpu_pf));
    let sibling = bridge(0, 2, 2, 0, 2, 2, Some(sibling_old));
    // Downstream device behind 00:02.2 is tiny (e.g. the USB4 host
    // controller's BARs), well inside the absurd 256 GiB reservation.
    let tiny = EndpointBarWindow {
        seg: 0,
        bus: 2,
        win: w(0xb800_0010_00, 0x1000),
    };
    // Target GPU sibling BARs currently inside the 288 MiB parent window.
    let gpu_bar3 = w(0xf810_0000_00, 32u64 << 20);
    let gpu_fn2_bar0 = w(0xf80e_0000_00, 0x4000);
    let gpu_fn2_bar1 = w(0xf80e_4000_00, 0x1000);

    let bar1 = Some(w(0xf800_0000_00, 256u64 << 20));
    let chain_windows = [Some(gpu_pf)];
    let reloc = [gpu_bar3, gpu_fn2_bar0, gpu_fn2_bar1];
    let mut used = vec![sibling_old, tiny.win, gpu_bar3, gpu_fn2_bar0, gpu_fn2_bar1];
    let mut avoid = vec![sibling_old];

    // Baseline: old 256 GiB sibling window leaves only the 288 MiB tail.
    assert!(
        plan_placement_chain(
            bar1,
            8u64 << 30,
            &chain_windows,
            &used,
            Some(ceiling),
            &avoid,
            &reloc,
        )
        .is_none(),
        "baseline must refuse before reclaim (matches #535 REBAR-PLACE: REFUSED)"
    );

    let candidates =
        sibling_shrink_candidates(&[chain], &[chain, sibling], &[tiny], ceiling);
    assert_eq!(candidates.len(), 1);
    let plan: ShrinkPlan = candidates[0];
    assert_eq!(plan.bridge_index, 1);
    assert_eq!(plan.old, sibling_old);
    assert_eq!(plan.new, Some(w(0xb800_0000_00, 1 << 20)));

    used = replace_occ(&used, plan.old, plan.new);
    avoid = replace_occ(&avoid, plan.old, plan.new);
    let placement = plan_placement_chain(
        bar1,
        8u64 << 30,
        &chain_windows,
        &used,
        Some(ceiling),
        &avoid,
        &reloc,
    )
    .expect("shrink must enable a legal 8 GiB placement");
    match placement {
        ChainPlacement::Expand(p) => {
            assert_eq!(p.base & ((8u64 << 30) - 1), 0, "8 GiB aligned base");
            assert!(p.levels[0].new.contains_window(&w(p.base, 8u64 << 30)));
            assert!(!p.levels[0].new.overlaps(&w(0xb800_0000_00, 1 << 20)));
            assert!(ceiling.contains_window(&p.levels[0].new));
        }
        other => panic!("unexpected placement {other:?}"),
    }
}

#[test]
fn empty_sibling_window_is_disabled_and_frees_the_whole_aperture() {
    let ceiling = w(0xb800_0000_00, (256u64 << 30) + (288u64 << 20));
    let gpu_pf = w(0xf800_0000_00, 288u64 << 20);
    let sibling_old = w(0xb800_0000_00, 256u64 << 30);
    let chain = bridge(0, 1, 1, 0, 1, 1, Some(gpu_pf));
    let sibling = bridge(0, 2, 2, 0, 2, 2, Some(sibling_old));
    let candidates = sibling_shrink_candidates(&[chain], &[chain, sibling], &[], ceiling);
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].new, None);

    let used = replace_occ(&[sibling_old], sibling_old, None);
    let avoid = replace_occ(&[sibling_old], sibling_old, None);
    let placement = plan_placement_chain(
        Some(w(0xf800_0000_00, 256u64 << 20)),
        8u64 << 30,
        &[Some(gpu_pf)],
        &used,
        Some(ceiling),
        &avoid,
        &[],
    );
    assert!(matches!(placement, Some(ChainPlacement::Expand(_))));
}

#[test]
fn non_root_or_no_overlap_siblings_are_not_candidates() {
    let ceiling = w(0xb800_0000_00, (256u64 << 30) + (288u64 << 20));
    let chain = bridge(0, 1, 1, 0, 1, 1, Some(w(0xf800_0000_00, 288u64 << 20)));
    let sibling = bridge(0, 2, 2, 0, 2, 2, Some(w(0xb800_0000_00, 256u64 << 30)));
    let expected =
        sibling_shrink_candidates(&[chain], &[chain, sibling], &[], ceiling);
    assert_eq!(expected.len(), 1);
    // Window lies outside the ceiling: nothing to reclaim.
    let far = bridge(0, 3, 3, 0, 3, 3, Some(w(0x2000_0000_00, 256u64 << 30)));
    let got = sibling_shrink_candidates(&[chain], &[chain, sibling, far], &[], ceiling);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].bridge_index, 1);
}

#[test]
fn issue_446_igpu_endpoint_bar_is_not_a_sibling_root_port_candidate() {
    // #446: the 128 GiB iGPU BAR2 is an endpoint BAR on bus 0, not a
    // root-port bridge PF window. Reclaim only shrinks non-chain bridge
    // PF windows; endpoint BARs stay fixed occupancy (the PackOrder::Before
    // fix places the second GPU around it without touching the iGPU).
    let ceiling = w(0x4000_0000_00, 256u64 << 30);
    let chain = bridge(0, 1, 1, 0, 1, 1, Some(w(0x6000_0000_00, 288 << 20)));
    let igpu_bar2 = EndpointBarWindow {
        seg: 0,
        bus: 0,
        win: w(0x4000_0000_00, 128u64 << 30),
    };
    let got = sibling_shrink_candidates(&[chain], &[chain], &[igpu_bar2], ceiling);
    assert!(got.is_empty());
}
