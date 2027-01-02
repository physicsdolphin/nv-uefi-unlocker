//! PCI-to-PCI bridge window register decode (config `0x18`, `0x20/0x22`,
//! `0x24/0x26/0x28/0x2c`).
//!
//! The low four bits of the prefetchable base/limit registers are the
//! **64-bit address support** flag (read-only; writes ignore it), not
//! address bits. Linux (`pci_bridge_read_base`) and barfix both mask the
//! register with `0xfff0`; decoding bits 3:0 as address bits shifts every
//! 64-bit window up by 4 GiB. Field-found on the Z170-A/RDX2070 bench:
//! the root port's real `[0x2000000000, 0x2fffffffff]` window printed as
//! `[0x2100000000, ...]`, and the boot-time `[0xc0000000, 0xd1ffffff]`
//! printed as `[0x1c0000000, ...]` - which made the preflight believe the
//! assigned window did not contain the BAR it was sized for.

use alloc::vec::Vec;
use crate::map::Window;

/// Pure topology descriptor for one PCI-to-PCI bridge, used to walk and
/// validate ancestor chains on both single-root and multi-root platforms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BridgeNode {
    pub seg: usize,
    pub bus: usize,
    pub dev: usize,
    pub fun: usize,
    pub primary: u8,
    pub secondary: u8,
    pub subordinate: u8,
    /// `true` when PCIe Capability (`ID 0x10`) reports Device/Port Type `0x4`
    /// (Root Port of a PCIe Root Complex). Allows recognizing non-bus-0 Root
    /// Ports on multi-root server platforms (Xeon Scalable, EPYC) without
    /// admitting orphaned Switch Downstream Ports (`0x6`) or legacy bridges.
    pub is_root_port: bool,
}

impl BridgeNode {
    pub const fn covers(&self, bus: u8) -> bool {
        bus >= self.secondary && bus <= self.subordinate
    }

    pub const fn is_root_anchor(&self) -> bool {
        self.primary == 0 || self.is_root_port
    }
}

/// Walk the ancestor bridge chain for a device on `(seg, bus)` (immediate
/// parent first, deepest `secondary` wins at each step). Stops at a root
/// anchor (`primary == 0 || is_root_port`), a self-loop, or 16 hops.
pub fn bridge_chain_indices(nodes: &[BridgeNode], seg: usize, bus: u8) -> Vec<usize> {
    let mut out = Vec::new();
    let mut cur = bus;
    for _ in 0..16 {
        let next = nodes
            .iter()
            .enumerate()
            .filter(|(_, b)| b.seg == seg && b.covers(cur))
            .max_by_key(|(_, b)| b.secondary);
        let Some((idx, b)) = next else { break };
        out.push(idx);
        if b.is_root_anchor() || b.primary == cur {
            break;
        }
        cur = b.primary;
    }
    out
}

/// Validate that `chain` (immediate parent first) is a real nested ancestor
/// chain for `(seg, bus)`: every bridge's config bus matches its primary bus
/// number, every parent covers its child's bus/primary, the chain stays in
/// one segment, and each parent is strictly upstream of its child.
pub fn chain_topology_valid(chain: &[BridgeNode], seg: usize, bus: u8) -> bool {
    if chain.is_empty() || chain[0].seg != seg || !chain[0].covers(bus) {
        return false;
    }
    for (i, b) in chain.iter().enumerate() {
        if b.seg != seg || b.bus != b.primary as usize || b.bus > 255 {
            return false;
        }
        if let Some(parent) = chain.get(i + 1) {
            if parent.seg != b.seg {
                return false;
            }
            if !parent.covers(b.bus as u8) || !parent.covers(b.primary) {
                return false;
            }
            if parent.secondary >= b.secondary {
                return false;
            }
        }
    }
    true
}

/// Validate that `chain` is both topologically nested and anchored at a real
/// root port: either `primary == 0` (single-root / legacy bus-0 root bridge)
/// or `is_root_port == true` (PCIe Root Port on a multi-root server).
///
/// Lone or orphaned Switch Downstream/Upstream Ports (`primary != 0` and
/// `!is_root_port`) are refused.
pub fn chain_root_reachable(chain: &[BridgeNode], seg: usize, bus: u8) -> bool {
    chain_topology_valid(chain, seg, bus)
        && chain.last().is_some_and(BridgeNode::is_root_anchor)
}

/// Outcome of matching a `PciRootBridgeIo` handle's Bus-number descriptors
/// against a target PCI bus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootBridgeBusMatch {
    /// Handle declared at least one valid Bus range and `target_bus` falls
    /// inside one of them; carries the covering descriptor's base bus (`_BBN`).
    Covered { base_bus: u8 },
    /// Handle declared valid Bus range(s) and none cover `target_bus`.
    NotCovered,
    /// Handle declared no valid Bus descriptor (ownership cannot be proven).
    NoBusDescriptors,
}

/// Check whether a root bridge's `(address_min, address_max, address_length)`
/// Bus descriptors cover `target_bus`.
pub fn match_root_bridge_bus(
    bus_ranges: &[(u64, u64, u64)],
    target_bus: u8,
) -> RootBridgeBusMatch {
    let mut saw_valid = false;
    let t = u64::from(target_bus);
    for &(min, max, len) in bus_ranges {
        if len == 0 || min > 0xff || min > max {
            continue;
        }
        let end = min.saturating_add(len - 1).min(max).min(0xff);
        if end < min {
            continue;
        }
        saw_valid = true;
        if t >= min && t <= end {
            return RootBridgeBusMatch::Covered { base_bus: min as u8 };
        }
    }
    if saw_valid {
        RootBridgeBusMatch::NotCovered
    } else {
        RootBridgeBusMatch::NoBusDescriptors
    }
}

/// Decide whether a `PciRootBridgeIo` handle may supply pools or config reads
/// for `target_bus`.
///
/// - `Covered`: always allowed (proven owner of `target_bus`).
/// - `NotCovered`: never allowed (belongs to a sibling root complex in the
///   same segment).
/// - `NoBusDescriptors`: allowed only on single-root segments (`!multi_root`);
///   on multi-root segments, fail closed so pools/config from another root
///   complex cannot be substituted.
pub const fn root_bridge_match_allowed(m: RootBridgeBusMatch, multi_root: bool) -> bool {
    match m {
        RootBridgeBusMatch::Covered { .. } => true,
        RootBridgeBusMatch::NotCovered => false,
        RootBridgeBusMatch::NoBusDescriptors => !multi_root,
    }
}

/// Lowest plausible PCI MMIO window base. The all-zero / 0xfff0
/// encodings of a disabled window collapse into sub-1MiB ranges.
const MIN_WINDOW_BASE: u64 = 0x10_0000;

fn usable(base: u64, limit: u64) -> Option<Window> {
    if base < MIN_WINDOW_BASE || base > limit {
        return None;
    }
    Window::new(base, limit)
}

/// Non-prefetchable memory window (`0x20` base / `0x22` limit, 1 MiB
/// granularity).
pub fn mem_window(base_reg: u16, limit_reg: u16) -> Option<Window> {
    if (base_reg & 0xfff0) == 0xfff0 {
        return None;
    }
    let base = ((base_reg & 0xfff0) as u64) << 16;
    let limit = (((limit_reg & 0xfff0) as u64) << 16) | 0xf_ffff;
    usable(base, limit)
}

/// Prefetchable memory window (`0x24` base / `0x26` limit, `0x28`/`0x2c`
/// upper 32 bits for 64-bit windows). The low nibble of both 16-bit
/// registers is the 64-bit-support flag and is never address.
pub fn prefetch_window(
    base_reg: u16,
    limit_reg: u16,
    base_hi: u32,
    limit_hi: u32,
) -> Option<Window> {
    if base_reg == 0xffff || (base_hi == 0 && (base_reg & 0xfff0) == 0xfff0) {
        return None;
    }
    let base = (((base_reg & 0xfff0) as u64) << 16) | ((base_hi as u64) << 32);
    let limit =
        (((limit_reg & 0xfff0) as u64) << 16) | ((limit_hi as u64) << 32) | 0xf_ffff;
    usable(base, limit)
}

/// Inverse of [`prefetch_window`]: the register image (base/limit low
/// dwords at `0x24`, uppers at `0x28`/`0x2c`) that programs `win`.
///
/// Window registers are 1 MiB granular in both directions: the base must
/// be 1 MiB aligned and the limit must end at `..f_ffff` - anything else
/// is not representable and returns `None` (the caller refuses rather
/// than silently moving the window it was asked for). The 64-bit support
/// flag in the low nibble is read-only, so the encoder writes zeros
/// there; the decode masks the nibble, making the round-trip exact.
pub fn encode_prefetch_window(win: Window) -> Option<(u16, u16, u32, u32)> {
    if win.start < MIN_WINDOW_BASE
        || win.start & 0xf_ffff != 0
        || win.end & 0xf_ffff != 0xf_ffff
    {
        return None;
    }
    let base_lo = ((win.start >> 16) as u16) & 0xfff0;
    let limit_lo = ((win.end >> 16) as u16) & 0xfff0;
    let base_hi = (win.start >> 32) as u32;
    let limit_hi = (win.end >> 32) as u32;
    // An all-ones low dword with base_hi == 0 is the 32-bit disabled
    // encoding - never program it as a window. Above 4 GiB (base_hi != 0),
    // 0xNN_fff0_0000 is a legitimate 1 MiB-aligned base.
    if base_hi == 0 && (base_lo & 0xfff0) == 0xfff0 {
        return None;
    }
    Some((base_lo, limit_lo, base_hi, limit_hi))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixty_four_bit_window_ignores_the_support_flag() {
        // Real Z170-A root port after Windows arbitration:
        // [0x2000000000, 0x2fffffffff]. 0x24/0x26 read 0x0001/0xfff1 -
        // the low nibble is the 64-bit flag.
        let w = prefetch_window(0x0001, 0xfff1, 0x20, 0x2f).unwrap();
        assert_eq!(w.start, 0x20_0000_0000);
        assert_eq!(w.end, 0x2f_ffff_ffff);
        // The flag value must not change the decode.
        assert_eq!(prefetch_window(0x0000, 0xfff1, 0x20, 0x2f).unwrap(), w);
    }

    #[test]
    fn cold_boot_assigned_window_decodes_below_four_g() {
        // Boot-time parent window covering BAR1 at 0xc0000000:
        // real [0xc0000000, 0xd1ffffff] (registers 0xc001/0xd1f1, upper 0/0).
        // The old decode printed 0x1c0000000 (a +4 GiB shift).
        let w = prefetch_window(0xc001, 0xd1f1, 0x0, 0x0).unwrap();
        assert_eq!(w.start, 0xc000_0000);
        assert_eq!(w.end, 0xd1ff_ffff);
        assert_ne!(w.start, 0x1_c000_0000);
    }

    #[test]
    fn thirty_two_bit_window_is_unchanged() {
        let w = prefetch_window(0xe000, 0xeff0, 0, 0).unwrap();
        assert_eq!(w.start, 0xe000_0000);
        assert_eq!(w.end, 0xefff_ffff);
    }

    #[test]
    fn disabled_prefetch_window_is_none() {
        assert!(prefetch_window(0xfff0, 0x0000, 0, 0).is_none());
        assert!(prefetch_window(0x0000, 0x0000, 0, 0).is_none());
        assert!(prefetch_window(0xffff, 0x7ff1, 0x3f, 0x40).is_none());
    }

    #[test]
    fn sixty_four_bit_window_starting_at_fff0_low_round_trips() {
        let w = Window::new(0x3f_fff0_0000, 0x40_7fff_ffff).unwrap();
        let (bl, ll, bh, lh) = encode_prefetch_window(w).unwrap();
        assert_eq!((bl, ll, bh, lh), (0xfff0, 0x7ff0, 0x3f, 0x40));
        assert_eq!(prefetch_window(bl, ll, bh, lh).unwrap(), w);
        // Same decode with the read-only 64-bit capability flag bit set.
        assert_eq!(prefetch_window(0xfff1, 0x7ff1, 0x3f, 0x40).unwrap(), w);
    }

    #[test]
    fn non_prefetch_window() {
        // [0xde000000, 0xffffffff]: base 0xde00, limit 0xfff0.
        let w = mem_window(0xde00, 0xfff0).unwrap();
        assert_eq!(w.start, 0xde00_0000);
        assert_eq!(w.end, 0xffff_ffff);
        assert!(mem_window(0xfff0, 0x0000).is_none());
    }

    #[test]
    fn encode_round_trips_the_335_root_port_window() {
        // Issue #335 (Z390-A 00:01.0): [0x4050000000, 0x40ffffffff] -
        // 2.75 GiB, the window whose tail hosts the aligned 2 GiB hole.
        let w = Window::new(0x4050_0000_00, 0x40ff_ffff_ff).unwrap();
        let (bl, ll, bh, lh) = encode_prefetch_window(w).unwrap();
        assert_eq!((bl, ll, bh, lh), (0x5000, 0xfff0, 0x40, 0x40));
        assert_eq!(prefetch_window(bl, ll, bh, lh).unwrap(), w);
    }

    #[test]
    fn encode_round_trips_the_windows_state_window() {
        // Z170-A after Windows arbitration: [0x2000000000, 0x2fffffffff]
        // (the 64 GiB pool ssdiag read back in-system).
        let w = Window::new(0x20_0000_0000, 0x2f_ffff_ffff).unwrap();
        let (bl, ll, bh, lh) = encode_prefetch_window(w).unwrap();
        assert_eq!((bl, ll, bh, lh), (0x0000, 0xfff0, 0x20, 0x2f));
        assert_eq!(prefetch_window(bl, ll, bh, lh).unwrap(), w);
    }

    #[test]
    fn encode_round_trips_below_four_g_and_expanded_335_window() {
        let cold = Window::new(0xc000_0000, 0xd1ff_ffff).unwrap();
        let (bl, ll, bh, lh) = encode_prefetch_window(cold).unwrap();
        assert_eq!((bl, ll, bh, lh), (0xc000, 0xd1f0, 0, 0));
        assert_eq!(prefetch_window(bl, ll, bh, lh).unwrap(), cold);

        // The #335 expansion outcome: host an 8 GiB aperture at
        // 0x4080000000 while keeping BAR3/fn2 below -> hull window.
        let exp = Window::new(0x4060_0000_00, 0x427f_ffff_ff).unwrap();
        let (bl, ll, bh, lh) = encode_prefetch_window(exp).unwrap();
        assert_eq!(prefetch_window(bl, ll, bh, lh).unwrap(), exp);
    }

    #[test]
    fn encode_refuses_non_representable_windows() {
        // Sub-1 MiB base, misaligned base, limit not ending at ..fffff.
        assert!(encode_prefetch_window(Window::new(0, 0xfffff).unwrap()).is_none());
        assert!(encode_prefetch_window(Window::new(0x4050_0001_00, 0x40ff_ffff_ff).unwrap()).is_none());
        assert!(encode_prefetch_window(Window::new(0x4050_0000_00, 0x40ff_ffff_fe).unwrap()).is_none());
        // The disabled encoding itself is not a window.
        assert!(encode_prefetch_window(Window::new(0xfff0_0000, 0xffff_ffff).unwrap()).is_none());
    }

    fn node(
        seg: usize,
        bus: u8,
        dev: usize,
        primary: u8,
        secondary: u8,
        subordinate: u8,
        is_root_port: bool,
    ) -> BridgeNode {
        BridgeNode {
            seg,
            bus: bus as usize,
            dev,
            fun: 0,
            primary,
            secondary,
            subordinate,
            is_root_port,
        }
    }

    #[test]
    fn multiroot_nonzero_primary_root_port_accepted() {
        // Supermicro SYS-7049GP-TRT Xeon Scalable multi-root layout:
        // 4 CPU Root Ports at primary buses 0x17, 0x3a, 0x85, 0xae.
        let bridges = [
            node(0, 0x17, 0, 0x17, 0x18, 0x18, true),
            node(0, 0x3a, 0, 0x3a, 0x3b, 0x3b, true),
            node(0, 0x85, 0, 0x85, 0x86, 0x86, true),
            node(0, 0xae, 0, 0xae, 0xaf, 0xaf, true),
        ];
        for (i, gpu_bus) in [0x18u8, 0x3b, 0x86, 0xaf].into_iter().enumerate() {
            let idx = bridge_chain_indices(&bridges, 0, gpu_bus);
            assert_eq!(idx, alloc::vec![i]);
            let chain: Vec<BridgeNode> = idx.into_iter().map(|k| bridges[k]).collect();
            assert!(chain_topology_valid(&chain, 0, gpu_bus));
            assert!(chain_root_reachable(&chain, 0, gpu_bus));
        }
    }

    #[test]
    fn multiroot_pcie_switch_three_level_chain_stops_at_root_port() {
        // Multi-root CPU Root Port (64:01.0, Type 4) -> Switch USP (65:00.0,
        // Type 5) -> Switch DSP (66:01.0, Type 6) -> GPU on bus 0x67, plus a
        // peer DSP (66:02.0) covering bus 0x68.
        let bridges = [
            node(0, 0x64, 1, 0x64, 0x65, 0x6f, true),  // RP
            node(0, 0x65, 0, 0x65, 0x66, 0x6f, false), // Switch USP
            node(0, 0x66, 1, 0x66, 0x67, 0x67, false), // Switch DSP (target)
            node(0, 0x66, 2, 0x66, 0x68, 0x68, false), // Switch DSP (peer)
        ];
        let idx = bridge_chain_indices(&bridges, 0, 0x67);
        assert_eq!(idx, alloc::vec![2, 1, 0]);
        let chain: Vec<BridgeNode> = idx.into_iter().map(|k| bridges[k]).collect();
        assert!(chain_topology_valid(&chain, 0, 0x67));
        assert!(chain_root_reachable(&chain, 0, 0x67));
    }

    #[test]
    fn single_root_legacy_bus0_bridge_remains_accepted() {
        // Bus-0 legacy bridge without PCIe capability (is_root_port = false)
        // stays accepted via primary == 0.
        let bridges = [node(0, 0x00, 1, 0x00, 0x01, 0x01, false)];
        let idx = bridge_chain_indices(&bridges, 0, 0x01);
        assert_eq!(idx, alloc::vec![0]);
        let chain: Vec<BridgeNode> = idx.into_iter().map(|k| bridges[k]).collect();
        assert!(chain_root_reachable(&chain, 0, 0x01));
    }

    #[test]
    fn lone_nonroot_switch_dsp_and_orphaned_usp_are_refused() {
        // Lone Switch DSP on non-zero bus (is_root_port = false) must refuse.
        let lone_dsp = [node(0, 0x66, 1, 0x66, 0x67, 0x67, false)];
        let idx = bridge_chain_indices(&lone_dsp, 0, 0x67);
        let chain: Vec<BridgeNode> = idx.into_iter().map(|k| lone_dsp[k]).collect();
        assert!(chain_topology_valid(&chain, 0, 0x67));
        assert!(!chain_root_reachable(&chain, 0, 0x67));

        // Orphaned DSP -> USP without an upstream Root Port must also refuse.
        let orphaned_switch = [
            node(0, 0x65, 0, 0x65, 0x66, 0x6f, false), // USP
            node(0, 0x66, 1, 0x66, 0x67, 0x67, false), // DSP
        ];
        let idx = bridge_chain_indices(&orphaned_switch, 0, 0x67);
        assert_eq!(idx, alloc::vec![1, 0]);
        let chain: Vec<BridgeNode> = idx.into_iter().map(|k| orphaned_switch[k]).collect();
        assert!(chain_topology_valid(&chain, 0, 0x67));
        assert!(!chain_root_reachable(&chain, 0, 0x67));

        // Empty chain must refuse.
        assert!(!chain_root_reachable(&[], 0, 0x18));
    }

    #[test]
    fn root_bridge_bus_scoping_isolates_sibling_roots_and_fails_closed() {
        // 4-root segment: [00..16], [17..39], [3a..5c], [85..ad]
        let rb0 = [(0x00, 0x16, 0x17)];
        let rb1 = [(0x17, 0x39, 0x23)];
        let rb2 = [(0x3a, 0x5c, 0x23)];
        let rb3 = [(0x85, 0xad, 0x29)];

        assert_eq!(match_root_bridge_bus(&rb0, 0x18), RootBridgeBusMatch::NotCovered);
        assert_eq!(
            match_root_bridge_bus(&rb1, 0x18),
            RootBridgeBusMatch::Covered { base_bus: 0x17 }
        );
        assert_eq!(match_root_bridge_bus(&rb2, 0x18), RootBridgeBusMatch::NotCovered);
        assert_eq!(match_root_bridge_bus(&rb3, 0x18), RootBridgeBusMatch::NotCovered);

        assert!(!root_bridge_match_allowed(match_root_bridge_bus(&rb0, 0x18), true));
        assert!(root_bridge_match_allowed(match_root_bridge_bus(&rb1, 0x18), true));

        // Missing or invalid Bus descriptors: allowed on single-root legacy
        // desktop, refused fail-closed on multi-root segment.
        assert_eq!(match_root_bridge_bus(&[], 0x18), RootBridgeBusMatch::NoBusDescriptors);
        assert_eq!(
            match_root_bridge_bus(&[(0x17, 0x16, 1), (0x17, 0x39, 0)], 0x18),
            RootBridgeBusMatch::NoBusDescriptors
        );
        assert!(root_bridge_match_allowed(RootBridgeBusMatch::NoBusDescriptors, false));
        assert!(!root_bridge_match_allowed(RootBridgeBusMatch::NoBusDescriptors, true));
    }
}
