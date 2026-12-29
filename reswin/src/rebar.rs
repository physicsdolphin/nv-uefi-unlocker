//! ReBAR auto-rung sizing shared by the UEFI loader and host tests.
//!
//! `rebar = auto` asks the loader to cover the GPU's full usable
//! framebuffer with an aperture. PCIe resizable BAR sizes are powers of
//! two, so the target is the smallest power-of-two rung at or above the
//! usable FB size; the advertised top is set to the same rung so
//! `pci.sys` does not see a needlessly larger demand window.

/// Decode the GP102/Turing `NV_PFB_PRI_MMU_LOCAL_MEMORY_RANGE` register
/// (`0x0010_0ce0`): LOWER_MAG[9:4], LOWER_SCALE[3:0], ECC_MODE[30].
///
/// The result is the usable framebuffer in MiB (15/16 of the raw size
/// when ECC is on) plus the ECC flag. `None` when the decoded value falls
/// outside the field-proven plausibility window (256 MiB..=64 GiB), which
/// keeps poison reads such as `0xbadf5040` from looking like VRAM.
pub fn decode_turing_local_memory_range(lmr: u32) -> Option<(u32, bool)> {
    let mag = (lmr >> 4) & 0x3f;
    let scale = lmr & 0xf;
    let raw_bytes = (mag as u64) << (scale + 20);
    let ecc = lmr & (1 << 30) != 0;
    let bytes = if ecc { raw_bytes / 16 * 15 } else { raw_bytes };
    let mib = (bytes >> 20) as u32;
    (mib >= 256 && mib <= 64 * 1024).then_some((mib, ecc))
}

/// Smallest ReBAR rung that covers `fb_mib` usable framebuffer, returned
/// as `(select_idx, advertise_field)`.
///
/// Both sides describe the same aperture: `aperture_from_idx(select)` ==
/// `aperture_from_idx(top_idx_from_adv(advertise))`. The minimum rung is
/// 128 MiB (advertise field 1; field 0 is the loader's "do not write"
/// sentinel), and values beyond the 5-bit select domain (512 GiB) are
/// rejected rather than truncated.
pub fn pair_for_vram_mib(fb_mib: u32) -> Option<(u8, u8)> {
    const MAX_IDX: u8 = 19; // 1 MiB << 19 = 512 GiB
    if fb_mib == 0 || fb_mib > (1u32 << MAX_IDX) {
        return None;
    }
    let mut idx = 0u8;
    let mut cap = 1u32;
    while cap < fb_mib {
        cap <<= 1;
        idx += 1;
    }
    let idx = idx.max(7);
    Some((idx, idx - 6))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{aperture_from_idx, top_idx_from_adv};

    #[test]
    fn decodes_measured_turing_local_memory_range_values() {
        // TU106 8G (#62): 0x208 -> 8192 MiB.
        assert_eq!(decode_turing_local_memory_range(0x208), Some((8192, false)));
        // 22G boards (#17, #84): 0x2c9 -> 22528 MiB.
        assert_eq!(decode_turing_local_memory_range(0x2c9), Some((22528, false)));
        // TU106 6G: 0x307 -> 6144 MiB.
        assert_eq!(decode_turing_local_memory_range(0x307), Some((6144, false)));
        // 12G: 0x308 -> 12288 MiB.
        assert_eq!(decode_turing_local_memory_range(0x308), Some((12288, false)));
        // ECC_MODE bit30 on an 8G raw layout -> usable 15/16 = 7680 MiB.
        assert_eq!(
            decode_turing_local_memory_range(0x4000_0208),
            Some((7680, true))
        );
        // Poison / zero / implausible values are not VRAM.
        assert_eq!(decode_turing_local_memory_range(0xbadf_5040), None);
        assert_eq!(decode_turing_local_memory_range(0), None);
    }

    #[test]
    fn maps_vram_to_smallest_covering_power_of_two_rung() {
        // (usable FB MiB, select idx, advertise field)
        let cases = [
            (256, 8, 2),
            (4096, 12, 6),
            (6144, 13, 7),
            (8192, 13, 7),
            (12288, 14, 8),
            (16384, 14, 8),
            (20480, 15, 9),
            (22528, 15, 9),
            (24576, 15, 9),
            (32768, 15, 9),
            // 48 GiB modded RTX 4090 reports 46068 MiB usable FB (#370).
            (46068, 16, 10),
            (49152, 16, 10),
            (65536, 16, 10),
        ];
        for (fb, sel, adv) in cases {
            assert_eq!(pair_for_vram_mib(fb), Some((sel, adv)), "fb {fb}");
            assert!(aperture_from_idx(sel) >= (fb as u64) << 20);
            assert_eq!(top_idx_from_adv(adv), sel);
        }
        assert_eq!(pair_for_vram_mib(0), None);
        assert_eq!(pair_for_vram_mib((1u32 << 19) + 1), None);
    }

    #[test]
    fn tiny_vram_still_gets_a_representable_advertise_field() {
        // Below 128 MiB the select can stay small, but the advertised top
        // must use field >= 1 (field 0 means "skip write" in the loader).
        assert_eq!(pair_for_vram_mib(1), Some((7, 1)));
        assert_eq!(pair_for_vram_mib(64), Some((7, 1)));
        assert_eq!(pair_for_vram_mib(128), Some((7, 1)));
        assert_eq!(pair_for_vram_mib(129), Some((8, 2)));
    }
}
