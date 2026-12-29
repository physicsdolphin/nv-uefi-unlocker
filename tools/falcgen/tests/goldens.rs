//! Golden self-test: synth is a pure function, so the pinned payload
//! digests pin the preset outputs without the golden files entering git
//! (asset discipline: payloads/goldens/plaintexts never commit).
//! Pin sources: assets/src/manifest.rs (V67_*_PAYLOAD_SHA256) and the
//! gpu-unlock-bar1 eight-card artifact (docs; PR #95).

use falcgen::synth::{
    preset_bar1, preset_cmp40hx, preset_cmp_gen3, preset_ss, preset_tu10x_default, sha256_hex,
    synth, synth_ad102, synth_cmp40hx, synth_cmp_gen3, synth_four_tu11x_d27, synth_ga102,
    synth_six_ad102, synth_tu10x_default, Geometry, MARKER_AD102, MARKER_AD102_BAR1,
};

const TU102: &str = "b0ec90294d1de3c67e024631c0a11000f281470d76eed806fc24c66b7fd1ef41";
/// 20-series default payload (2026-12-25): the 12-write all-gates pivot
/// image promoted from the verified 8-gate TPC bench payload (same bytes as
/// the stick's `v67-tu10x-four-plm.bin`). Mirrored in assets/manifest.rs
/// (`V67_TU10X_PAYLOAD_SHA256`) and loader/src/main.rs (FNV 0xa3e49685).
const TU10X_DEFAULT: &str =
    "91065d9543d3f35b41a9dfef78ed6afcf7599d2c0aa19bfd2feb9aedb388b123";
/// Standard TU11x golden: `$r3` entry + write-only 0xD27 terminal over the
/// four-gate write set (DEBUGCTRL/FLOORSWEEP/XVE_B/XP3G), matching the
/// downstream cmp30hx-unlocker 64 KB payload (host fuse-shadow + clean FLR).
/// Supersedes the read-starved stock-completion golden e33c2c23 and the
/// two-d27 EFI-green golden a09fd699.
const TU11X: &str = "56e5addb843e5562db9fa7b6dade7b2badea08b4d03822bccabcd09c26ced9d8";
const GA102: &str = "2a0aa1f86d0b6afff5214d641d87d46dc98ef06ed908ff05d0ddbad5ffb7e197";
/// Default Ada payload (2026-12-29): FEAT_PLM + XVE_PLM + RECONFIG_PLM on
/// the six-write grammar (three unique writes padded by repeating RECONFIG_PLM).
const AD102: &str = "4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994";
/// Legacy Ada four-write chain (WPR_CFG/FBPA/WPR/FEAT), retained as the
/// synth_ad102 golden reference and the gpu-unlock-ada historical artifact.
const AD102_LEGACY_FOUR: &str =
    "44c36b2d6b3424e53e18f3e55db85c833655de071ce66ce42749588a4a7dc8cb";
/// gpu-unlock-bar1 eight-card 64G artifact (bar1-64g-report.md).
const AD102_BAR1_64G: &str =
    "cf3566d0887d3d31e8cb3611bf0a1b3fafcd9584ea7a73306f75f8d0eafb1284";
/// CMP 40HX full unlock (SS + Gen3) six-write payload (`--gate cmp40hx`;
/// aliases `40hx`, `cmp-gen3`): the TU102 six-write stackpivot payload with
/// FEAT_PLM open + three gate opens + WPR2 down (no SS0/SS1, no FEAT close
/// in the payload). Mirrored in assets/src/manifest.rs
/// (`V67_CMP40_GEN3_PAYLOAD_SHA256`) and loader/src/cmp_fuse_core.rs
/// (`CMP_GEN3_PAYLOAD_SHA256`).
const CMP40HX: &str = "237cb5b014412080036bcdddde85d81ee09855bd801a9f1e5840f41e887640fa";

#[test]
fn cmp40hx_preset_reproduces_the_pinned_payload_and_chain() {
    let payload = synth_cmp40hx();
    assert_eq!(payload.len(), 0xFA00);
    assert_eq!(sha256_hex(&payload), CMP40HX);
    // Both compatibility names must emit byte-identical output.
    assert_eq!(synth_cmp_gen3(), payload);
    let chain = preset_cmp40hx();
    assert_eq!(preset_cmp_gen3(), chain);
    assert_eq!(chain.len(), 6, "TU102 six-write stackpivot grammar");
    assert_eq!(
        chain,
        [
            (0x0040_9650, 0xffff_ffff), // FEAT_PLM open (host writes SS0/SS1)
            (0x0002_10e0, 0xffff_ffff), // DEBUGCTRL_PLM
            (0x0008_8ab4, 0xffff_ffff), // XVE_B_PLM
            (0x0008_e1b0, 0xffff_ffff), // XP3G_PLM0
            (0x001f_a828, 0x0000_0000), // WPR2_HI down
            (0x001f_a824, 0x1fff_fe00), // WPR2_LO down
        ]
    );
    for gate in [0x0002_10e0u32, 0x0008_8ab4, 0x0008_e1b0] {
        assert_eq!(
            chain.iter().filter(|&&(a, _)| a == gate).count(),
            1,
            "gate {gate:#x} opened exactly once"
        );
    }
    assert!(
        !chain.iter().any(|&(a, _)| a == 0x0002_10dc),
        "FLOORSWEEP_PLM is intentionally not opened in the minimal Gen3 cut"
    );
    // SS0/SS1 and the FEAT stock close are host-side in this cut.
    assert!(!chain.iter().any(|&(a, v)| a == 0x0040_9664
        || a == 0x0040_966c
        || (a == 0x0040_9650 && v == 0xffff_ff8f)));
}

#[test]
fn tu10x_default_preset_reproduces_the_pinned_all_gates_payload_and_chain() {
    let payload = synth_tu10x_default();
    assert_eq!(payload.len(), 0xFA00);
    assert_eq!(sha256_hex(&payload), TU10X_DEFAULT);
    let chain = preset_tu10x_default();
    assert_eq!(chain.len(), 12, "2 fixed window writes + 10 secondary slots");
    assert_eq!(
        &chain[..2],
        &[
            (0x0040_9650, 0xffff_ffff),
            (0x0040_9664, 0x8888_8888),
        ]
    );
    for addr in [
        0x0040_966c_u32,
        0x0002_10e0,
        0x0008_8ab4,
        0x0008_e1b0,
        0x0002_10dc,
        0x0000_e5c4,
        0x0000_e2b0,
        0x0000_e2b4,
        0x001f_a828,
        0x001f_a824,
    ] {
        assert_eq!(
            chain.iter().filter(|&&(a, _)| a == addr).count(),
            1,
            "chain must hit {addr:#x} exactly once"
        );
    }
}

#[test]
fn ss_preset_reproduces_the_pinned_tables() {
    let got = sha256_hex(&synth(&preset_ss("tu102").unwrap(), &Geometry::tu102()));
    assert_eq!(got, TU102);
    let got = sha256_hex(&synth_four_tu11x_d27(&preset_ss("tu11x").unwrap()));
    assert_eq!(got, TU11X);
    let got = sha256_hex(&synth_ga102(&preset_ss("ga102").unwrap()));
    assert_eq!(got, GA102);
    let got = sha256_hex(&synth_six_ad102(&preset_ss("ad102").unwrap()));
    assert_eq!(got, AD102);
    let legacy = [
        (0x001f_a7cc, 0xffff_f0ff),
        (0x009a_0148, 0xffff_ffff),
        (0x001f_a7c4, 0xffff_ffff),
        (0x0082_3804, 0xffff_ffff),
    ];
    let got = sha256_hex(&synth_ad102(&legacy, MARKER_AD102));
    assert_eq!(got, AD102_LEGACY_FOUR);
}

#[test]
fn bar1_64g_preset_reproduces_the_bar1_artifact() {
    let (writes, proven) = preset_bar1(64).unwrap();
    assert!(proven);
    let got = sha256_hex(&synth_ad102(&writes, MARKER_AD102_BAR1));
    assert_eq!(got, AD102_BAR1_64G);
}
