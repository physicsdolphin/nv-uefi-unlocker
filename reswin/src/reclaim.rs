//! Sibling root-port prefetch-window reclaim planning.
//!
//! Stage B normally treats every non-chain bridge window as an invariant
//! (`avoid`): a sibling root port's prefetch window is owned by another
//! subtree and must not be swallowed by the target GPU's expanded window.
//! Some firmware assigns absurd reservations to an otherwise idle/tiny
//! sibling root port (issue #535: a 256 GiB prefetch window on `00:02.2`
//! consumed all but 288 MiB of the host aperture, blocking an 8 GiB GPU
//! ReBAR even though its downstream resources are tiny or absent).
//!
//! This module computes the *minimal* prefetch window that still covers
//! every downstream resource currently inside the sibling's old window
//! (endpoint memory BARs and descendant-bridge prefetch windows, all of
//! which must be wholly contained in the old window). The loader may then
//! rewrite that sibling window (opt-in, rollback-verified) before Stage B
//! planning. A disabled old window with no downstream resources becomes
//! `None` (the bridge window is disabled).
//!
//! Pure and host-testable; no hardware access here.

use alloc::vec::Vec;

use crate::bridge::encode_prefetch_window;
use crate::map::Window;

/// Minimal bridge geometry needed for sibling-reclaim analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BridgeWindow {
    pub seg: usize,
    pub bus: usize,
    pub dev: usize,
    pub fun: usize,
    pub primary: u8,
    pub secondary: u8,
    pub subordinate: u8,
    pub is_root_port: bool,
    pub prefetch: Option<Window>,
    pub mem: Option<Window>,
}

impl BridgeWindow {
    pub fn same_loc(&self, other: &BridgeWindow) -> bool {
        self.seg == other.seg
            && self.bus == other.bus
            && self.dev == other.dev
            && self.fun == other.fun
    }

    fn covers_bus(&self, seg: usize, bus: usize) -> bool {
        self.seg == seg
            && self.secondary != 0
            && self.secondary <= self.subordinate
            && bus >= usize::from(self.secondary)
            && bus <= usize::from(self.subordinate)
    }

    fn is_root_anchor(&self) -> bool {
        self.is_root_port || self.primary == 0
    }
}

/// One endpoint memory BAR visible in the platform scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndpointBarWindow {
    pub seg: usize,
    pub bus: usize,
    pub win: Window,
}

/// One candidate sibling-window shrink: `old` is the live window,
/// `new = None` disables the window (no downstream resource used it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShrinkPlan {
    /// Index into the `bridges` slice passed to `sibling_shrink_candidates`.
    pub bridge_index: usize,
    pub seg: usize,
    pub bus: usize,
    pub dev: usize,
    pub fun: usize,
    pub old: Window,
    pub new: Option<Window>,
}

const MIB_MASK: u64 = 0xf_ffff;

/// Compute shrink candidates for non-chain root-port bridges whose
/// prefetchable window overlaps `ceiling`. A candidate is only produced
/// when every downstream resource currently inside `old` is wholly
/// contained in `old` (a straddling/foreign resource makes the bridge
/// ineligible) and the recomputed window is strictly smaller.
pub fn sibling_shrink_candidates(
    chain: &[BridgeWindow],
    bridges: &[BridgeWindow],
    bars: &[EndpointBarWindow],
    ceiling: Window,
) -> Vec<ShrinkPlan> {
    let mut out = Vec::new();
    let target_seg = chain.first().map(|c| c.seg);
    for (idx, b) in bridges.iter().enumerate() {
        if target_seg.is_some_and(|s| b.seg != s) {
            continue;
        }
        if !b.is_root_anchor() || b.secondary == 0 || b.secondary > b.subordinate {
            continue;
        }
        if chain.iter().any(|c| c.same_loc(b)) {
            continue;
        }
        let Some(old) = b.prefetch else {
            continue;
        };
        if !old.overlaps(&ceiling) {
            continue;
        }

        let mut min = u64::MAX;
        let mut max = 0u64;
        let mut any = false;
        let mut ok = true;

        // Endpoint BARs behind this root port that currently live in its
        // prefetchable window must keep decoding after the shrink.
        for bar in bars {
            if !b.covers_bus(bar.seg, bar.bus) || !bar.win.overlaps(&old) {
                continue;
            }
            if !old.contains_window(&bar.win) {
                ok = false;
                break;
            }
            any = true;
            min = min.min(bar.win.start);
            max = max.max(bar.win.end);
        }
        if !ok {
            continue;
        }

        // Descendant bridges' own prefetchable windows are containers
        // too: keep them covered (do not try to relocate sub-bridges).
        for other in bridges {
            if other.same_loc(b) || !b.covers_bus(other.seg, other.bus) {
                continue;
            }
            let Some(pf) = other.prefetch else {
                continue;
            };
            if !pf.overlaps(&old) {
                continue;
            }
            if !old.contains_window(&pf) {
                ok = false;
                break;
            }
            any = true;
            min = min.min(pf.start);
            max = max.max(pf.end);
        }
        if !ok {
            continue;
        }

        let new = if !any {
            None
        } else {
            let start = min & !MIB_MASK;
            let end = max | MIB_MASK;
            let Some(w) = Window::new(start, end) else {
                continue;
            };
            if !old.contains_window(&w) || encode_prefetch_window(w).is_none() {
                continue;
            }
            Some(w)
        };
        if let Some(n) = new {
            if n == old || n.len() >= old.len() {
                continue;
            }
        }
        out.push(ShrinkPlan {
            bridge_index: idx,
            seg: b.seg,
            bus: b.bus,
            dev: b.dev,
            fun: b.fun,
            old,
            new,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn empty_sibling_window_can_be_disabled() {
        let target = bridge(0, 1, 1, 0, 1, 1, Some(w(0xf800_0000_00, 288 << 20)));
        let sibling = bridge(0, 2, 2, 0, 2, 2, Some(w(0xb800_0000_00, 256 << 30)));
        let ceiling = w(0xb800_0000_00, (256 << 30) + (288 << 20));
        let got = sibling_shrink_candidates(&[target], &[target, sibling], &[], ceiling);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].bridge_index, 1);
        assert_eq!(got[0].old, sibling.prefetch.unwrap());
        assert_eq!(got[0].new, None);
    }

    #[test]
    fn tiny_downstream_bar_keeps_a_minimal_window() {
        let target = bridge(0, 1, 1, 0, 1, 1, Some(w(0xf800_0000_00, 288 << 20)));
        let sibling = bridge(0, 2, 2, 0, 2, 2, Some(w(0xb800_0000_00, 256 << 30)));
        let bar = EndpointBarWindow {
            seg: 0,
            bus: 2,
            win: w(0xb800_0010_00, 0x1000),
        };
        let ceiling = w(0xb800_0000_00, (256 << 30) + (288 << 20));
        let got = sibling_shrink_candidates(&[target], &[target, sibling], &[bar], ceiling);
        assert_eq!(got.len(), 1);
        // 1 MiB granular bridge window covers the BAR at the old base.
        assert_eq!(got[0].new, Some(w(0xb800_0000_00, 1 << 20)));
    }

    #[test]
    fn descendant_bridge_window_is_covered() {
        let target = bridge(0, 1, 1, 0, 1, 1, Some(w(0xf800_0000_00, 288 << 20)));
        let sibling = bridge(0, 2, 2, 0, 2, 5, Some(w(0xb800_0000_00, 256 << 30)));
        let mut child = bridge(2, 0, 0, 2, 3, 5, Some(w(0xc000_0000_00, 2 << 20)));
        child.is_root_port = false;
        let ceiling = w(0xb800_0000_00, (256 << 30) + (288 << 20));
        let got = sibling_shrink_candidates(&[target], &[target, sibling, child], &[], ceiling);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].new, Some(w(0xc000_0000_00, 2 << 20)));
    }

    #[test]
    fn straddling_downstream_resource_makes_candidate_ineligible() {
        let target = bridge(0, 1, 1, 0, 1, 1, Some(w(0xf800_0000_00, 288 << 20)));
        let sibling = bridge(0, 2, 2, 0, 2, 2, Some(w(0xb800_0000_00, 256 << 30)));
        // Starts inside the old window but ends beyond it.
        let bar = EndpointBarWindow {
            seg: 0,
            bus: 2,
            win: w(0xf7ff_fff0_00, 0x20_0000),
        };
        let ceiling = w(0xb800_0000_00, (256 << 30) + (288 << 20));
        let got = sibling_shrink_candidates(&[target], &[target, sibling], &[bar], ceiling);
        assert!(got.is_empty());
    }

    #[test]
    fn target_chain_bridge_is_never_a_candidate() {
        let target = bridge(0, 1, 1, 0, 1, 1, Some(w(0xf800_0000_00, 288 << 20)));
        let sibling = bridge(0, 2, 2, 0, 2, 2, Some(w(0xb800_0000_00, 256 << 30)));
        let ceiling = w(0xb800_0000_00, (256 << 30) + (288 << 20));
        let got = sibling_shrink_candidates(&[target], &[target, sibling], &[], ceiling);
        // Only the non-chain root port is eligible.
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].bridge_index, 1);
    }
}
