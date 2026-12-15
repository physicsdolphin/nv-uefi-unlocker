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
}
