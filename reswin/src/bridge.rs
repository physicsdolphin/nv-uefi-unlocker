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

use crate::map::Window;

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
    if (base_reg & 0xfff0) == 0xfff0 {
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
    // An all-ones low dword is the disabled encoding - never program it
    // as a "window".
    if (base_lo & 0xfff0) == 0xfff0 {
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
}
