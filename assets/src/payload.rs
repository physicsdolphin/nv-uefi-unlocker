//! V67 signature-image payload generator (data-only; the words are ROP
//! gadget operands, semantics per gpu-unlock docs + cmp170hx rop-chain).
//!
//! Reference target: GA102 / 610.43.03 rejoin15 (pinned SHA-256 in
//! manifest). TU106 payloads, if ever built, come from a Turing-pinned
//! asset audit — never by editing these constants (task brief §9.1).

use crate::manifest::ga102_610::{V67_GA102_AON_PAYLOAD_SHA256, V67_PAYLOAD_SHA256};
use crate::manifest::sha256_hex;

pub const PAYLOAD_SIZE: usize = 0xFA00;
pub const FILL_DWORD: u32 = 0x0000_019C; // self-loop instruction (observable stop)

/// (offset, value) — offset in BYTES within the payload image.
pub const PATCHED_WORDS_GA102: &[(usize, u32)] = &[
    (0x1100, 0x00000007),
    (0xF948, 0xFFFFFFFF), // write value
    (0xF950, 0x00000D44),
    (0xF960, 0x00823804), // FEAT_OVR_PLM address
    (0xF968, 0x00001FCE),
    (0xF974, 0x00000000),
    (0xF97C, 0x00001101),
    (0xF980, 0x000084C8),
    (0xF984, 0x00008E18),
    (0xF98C, 0x000084C8),
    (0xF990, 0x00000000),
    (0xF998, 0x00001FCE),
    (0xF9A4, 0x0000FFBC),
    (0xF9AC, 0x00005789),
    (0xF9BC, 0x00000D44),
    (0xF9CC, 0x00000003),
    (0xF9D4, 0x00001FCE),
    (0xF9E8, 0x00000D52),
    (0xF9EC, 0x000081EE), // terminator
];

pub fn build_payload(fill: u32, size: usize, patched: &[(usize, u32)]) -> Vec<u8> {
    assert_eq!(size % 4, 0, "payload size must be dword-aligned");
    let mut out = vec![0u8; size];
    for chunk in out.as_chunks_mut::<4>().0 {
        chunk.copy_from_slice(&fill.to_le_bytes());
    }
    for &(off, value) in patched {
        assert!(off + 4 <= size, "patch word outside payload");
        out[off..off + 4].copy_from_slice(&value.to_le_bytes());
    }
    out
}

/// Build the pinned GA102 rejoin15 payload and verify its SHA-256.
pub fn build_pinned_ga102() -> Result<Vec<u8>, String> {
    let payload = build_payload(FILL_DWORD, PAYLOAD_SIZE, PATCHED_WORDS_GA102);
    let digest = sha256_hex(&payload);
    if digest != V67_PAYLOAD_SHA256 {
        return Err(format!("generated V67 image differs from pinned SHA-256 ({digest})"));
    }
    Ok(payload)
}

/// Default GA102 44-write all-AON PLM-only golden write chain (2026-12-31;
/// promoted after #660 silicon verification 2027-01-02; fixed after #686 to
/// drop the hardcoded Quadro/SS0/SS1 values and the PBUS witness). Mirrors
/// tools/falcgen/src/synth.rs GA102_AON_WRITES: 10 core PLM gates
/// (FEAT_PLM/FEAT_PLM_0, XVE C/D4/ED0/D0, XVE_B/fe4/D8/ff4) + 34 AON
/// completeness/research PLM gates (including the FEAT 0x823b00..1c tail set). SS0/SS1 and Quadro are host-written
/// behind the opened FEAT_PLM, so `quadro = false` stays authoritative. The
/// historical 1-write 2a0aa1f8 image remains available through
/// build_pinned_ga102 (`--golden default`).
pub const GA102_AON_WRITES: [(u32, u32); 44] = [
    (0x0082_3804, 0xffff_ffff), // FEAT_OVR_PLM
    (0x0082_3800, 0xffff_ffff), // FEAT_PLM_0 (ECC overrides)
    (0x0008_8ff8, 0xffff_ffff), // XVE_C_PLM
    (0x0008_8fec, 0xffff_ffff), // XVE_D4_PLM
    (0x0008_8ed0, 0xffff_ffff), // XVE_ED0_PLM
    (0x0008_8fe8, 0xffff_ffff), // XVE_D0_PLM
    (0x0008_8ab4, 0xffff_ffff), // XVE_B_PLM
    (0x0008_8fe4, 0xffff_ffff), // XVE AON PLM
    (0x0008_8ff0, 0xffff_ffff), // XVE_D8_PLM
    (0x0008_8ff4, 0xffff_ffff), // XVE / AD1X_XVE_PLM
    (0x0082_3b00, 0xffff_ffff), // FEAT SEC2-only ROW_REMAP gate
    (0x0082_3b04, 0xffff_ffff), // FEAT GFX_SPEED_SELECT_PLM (0x823830 override gate)
    (0x0082_3b08, 0xffff_ffff), // FEAT KFUSE_PLM
    (0x0082_3b0c, 0xffff_ffff), // FEAT RESHIFT_GPC_RAIL_PLM
    (0x0082_3b10, 0xffff_ffff), // FEAT RESHIFT_GPC_CTRL_CYA_PLM
    (0x0082_3b18, 0xffff_ffff), // FEAT MEMQUAL_PLM
    (0x0082_3b1c, 0xffff_ffff), // FEAT SECURITY_MONITOR_PLM
    (0x0008_e1b0, 0xffff_ffff),
    (0x0008_e1b4, 0xffff_ffff),
    (0x0008_e1b8, 0xffff_ffff),
    (0x0008_e1bc, 0xffff_ffff),
    (0x0008_e1c0, 0xffff_ffff),
    (0x0008_e1c4, 0xffff_ffff),
    (0x0008_e1c8, 0xffff_ffff),
    (0x0008_e1cc, 0xffff_ffff),
    (0x0008_e1d0, 0xffff_ffff),
    (0x0008_e1d4, 0xffff_ffff),
    (0x0008_e1d8, 0xffff_ffff),
    (0x0008_e1dc, 0xffff_ffff),
    (0x0008_e1e0, 0xffff_ffff),
    (0x0008_e1e4, 0xffff_ffff),
    (0x0008_e1e8, 0xffff_ffff),
    (0x0008_e1ec, 0xffff_ffff),
    (0x0013_7c94, 0xffff_ffff),
    (0x0013_7cd4, 0xffff_ffff),
    (0x0013_7f34, 0xffff_ffff),
    (0x0013_7f3c, 0xffff_ffff),
    (0x0013_7f58, 0xffff_ffff),
    (0x0013_7f68, 0xffff_ffff),
    (0x0013_7f7c, 0xffff_ffff),
    (0x0013_7f80, 0xffff_ffff),
    (0x0013_affc, 0xffff_ffff),
    (0x0013_6ff0, 0xffff_ffff),
    (0x0000_e5c4, 0xffff_ffff),
];

/// GA102 base-pivot synth, byte-identical to falcgen `synth_ga102_pivot`
/// (tools/falcgen/src/synth.rs): single-write window payload first, then the
/// -0x1344 popper pivot onto the 0x54-pitch secondary grid, 2..=59 writes.
fn synth_ga102_pivot(writes: &[(u32, u32)]) -> Vec<u8> {
    assert!(
        (2..=59).contains(&writes.len()),
        "ga102 base-pivot capacity is 2..=59 writes"
    );
    assert_eq!(
        writes[0],
        (0x0082_3804, 0xffff_ffff),
        "ga102 pivot writes[0] must be the PLM flip 0x823804=0xffffffff"
    );
    // Base put-list (same 19 words as falcgen synth_ga102; dmem-0x600 maps
    // to payload offset).
    let mut p = build_payload(
        FILL_DWORD,
        PAYLOAD_SIZE,
        &[
            (0x1100, 0x0000_0007),
            (0xF948, writes[0].1),
            (0xF950, 0x0000_0D44),
            (0xF960, writes[0].0),
            (0xF968, 0x0000_1FCE),
            (0xF974, 0x0000_0000),
            (0xF97C, 0x0000_1101),
            (0xF980, 0x0000_84C8),
            (0xF984, 0x0000_8E18),
            (0xF98C, 0x0000_84C8),
            (0xF990, 0x0000_0000),
            (0xF998, 0x0000_1FCE),
            (0xF9A4, 0x0000_FFBC),
            (0xF9AC, 0x0000_5789),
            (0xF9BC, 0x0000_0D44),
            (0xF9CC, 0x0000_0003),
            (0xF9D4, 0x0000_1FCE),
            (0xF9E8, 0x0000_0D52),
            (0xF9EC, 0x0000_81EE),
        ],
    );
    let mut put = |off: u32, v: u32| {
        let o = off as usize;
        assert!(o + 4 <= PAYLOAD_SIZE, "ga102 pivot word {off:#x} outside the image");
        p[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    // Writer-1 tail splice -> -0x1344 popper; landing at DMEM EC48 (payload
    // E648) delivers writes[1], then walks the 0x54-pitch grid.
    put(0xF978, 0);
    put(0xF980, 0x699E);
    put(0xF984, writes[1].1);
    put(0xE644, 0x0D44);
    put(0xE654, writes[1].0);
    put(0xE65C, 0x1FCE);
    put(0xE670, 0x1101);
    put(0xE674, 0x0860);
    for k in 2..=writes.len() {
        let rk = (0xE674u64 + 0x54 * (k as u64 - 2)) as u32;
        let is_last = k == writes.len();
        if is_last {
            // Dynamic SE mutex 3 release + 0x81EE clean HS exit (PR #479
            // tail fix, byte-identical to falcgen synth_ga102_pivot).
            let r = if rk as u64 + 0x78 < 0xF974 {
                rk
            } else {
                put(rk, 0x699E);
                put(0xE5EC, 0x699E);
                0xD2B0
            };
            let dmem_r2_slot = r + 0x634;
            put(r, 0x0860);
            put(r + 0x04, 0);
            put(r + 0x08, 0xFF);
            put(r + 0x0C, 0);
            put(r + 0x10, 0x8E18);
            put(r + 0x14, dmem_r2_slot);
            put(r + 0x18, 0);
            put(r + 0x1C, 0);
            put(r + 0x24, 0x0D92);
            put(r + 0x28, 0);
            put(r + 0x2C, 0);
            put(r + 0x30, 0x8E18);
            put(r + 0x38, 0);
            put(r + 0x3C, 0);
            put(r + 0x48, 0x84C8);
            put(r + 0x54, 0x0DAE);
            put(r + 0x78, 0x81EE);
            continue;
        }
        put(rk, 0x860);
        put(rk + 0x04, 0);
        put(rk + 0x08, 0);
        put(rk + 0x0C, 0);
        put(rk + 0x10, 0);
        put(rk + 0x14, 0);
        put(rk + 0x18, 0);
        put(rk + 0x1C, writes[k].1);
        put(rk + 0x20, 0);
        put(rk + 0x24, 0x0D44);
        put(rk + 0x28, 0);
        put(rk + 0x2C, 0);
        put(rk + 0x30, 0);
        put(rk + 0x34, writes[k].0);
        put(rk + 0x38, 0);
        put(rk + 0x3C, 0x1FCE);
        put(rk + 0x40, 0);
        put(rk + 0x44, 0);
        put(rk + 0x48, 0);
        put(rk + 0x4C, 0);
        put(rk + 0x50, 0x1101);
    }
    p
}

/// Build the default GA102 44-write PLM-only all-AON payload and verify its
/// pinned SHA-256 (632b6828...). The historical 1-write fallback is
/// `build_pinned_ga102`.
pub fn build_pinned_ga102_aon() -> Result<Vec<u8>, String> {
    let payload = synth_ga102_pivot(&GA102_AON_WRITES);
    let digest = sha256_hex(&payload);
    if digest != V67_GA102_AON_PAYLOAD_SHA256 {
        return Err(format!(
            "GA102 AON payload differs from pinned SHA-256 ({digest})"
        ));
    }
    Ok(payload)
}

/// AD102 / RTX 40-series default payload (2026-12-29; 2027-01-02 ECC +
/// SRIOV gates): the six-write AD10x grammar carrying six unique gate
/// writes - FEAT_PLM (0x823804), XVE_PLM (0x88ff4), RECONFIG_PLM
/// (0x8200d8), FEAT_PLM_0 (0x823800, ECC), XVE_D4_PLM (0x88fec, SR-IOV
/// unhide / BAR1 override) and XVE_D0_PLM (0x88fe8, TotalVFs) - all opened
/// to 0xFFFFFFFF, plus the stock mailbox marker 0x67B00001. This replaces
/// the legacy WPR_CFG/FBPA/WPR/FEAT four-write chain (44c36b2d...) so the
/// single default payload serves SS, the 40-series OVR race (RECONFIG_PLM),
/// the XVE/ReBAR paths (XVE_PLM), the host-side ECC override window
/// (FEAT_PLM_0), and opt-in SR-IOV (`sriov` host arm; MSI-X unhide needs no
/// payload gate) without the former 	x-ada-feat-only.txt marker. WPRCFG/
/// FBPA/WPR stay at their stock values.
pub const PATCHED_WORDS_AD102: &[(usize, u32)] = &[
    (0x1100, 0x00000007),
    (0xF93C, 0x00005F50), // entry r3 = canary ptr
    (0xF944, 0xFFFFFFFF), // write value #1 (FEAT_PLM)
    (0xF948, 0x00823804), // addr #1 FEAT_PLM
    (0xF950, 0x0000257E), // entry pc -> write body
    (0xF954, 0x00005F50), // frame 1 r3
    (0xF95C, 0xFFFFFFFF), // write value #2 (XVE_PLM)
    (0xF960, 0x00088FF4), // addr #2 XVE_PLM
    (0xF968, 0x0000257E), // frame 1 ret -> write body
    (0xF96C, 0x00005F50), // frame 2 r3
    (0xF974, 0xFFFFFFFF), // write value #3 (RECONFIG_PLM)
    (0xF978, 0x008200D8), // addr #3 RECONFIG_PLM
    (0xF980, 0x0000257E), // frame 2 ret -> write body
    (0xF984, 0x00005F50), // frame 3 r3
    (0xF98C, 0xFFFFFFFF), // write value #4 (FEAT_PLM_0 / ECC gate)
    (0xF990, 0x00823800), // addr #4 FEAT_PLM_0
    (0xF998, 0x0000257E),
    (0xF99C, 0x00005F50), // frame 4 r3
    (0xF9A4, 0xFFFFFFFF), // write value #5 (XVE_D4_PLM / SRIOV unhide)
    (0xF9A8, 0x00088FEC), // addr #5 XVE_D4_PLM
    (0xF9B0, 0x0000257E),
    (0xF9B4, 0x00005F50), // frame 5 r3
    (0xF9BC, 0xFFFFFFFF), // write value #6 (XVE_D0_PLM / TotalVFs)
    (0xF9C0, 0x00088FE8), // addr #6 XVE_D0_PLM
    (0xF9C8, 0x0000257E),
    (0xF9CC, 0x00005F50), // frame 6 r3
    (0xF9D8, 0x67B00001), // completion marker
    (0xF9E0, 0x00007A02), // marker gadget
    (0xF9EC, 0x000031B5), // publish I[0x1000]
    (0xF9F0, 0x0000771E), // HS clean exit
];

use crate::manifest::ad102_610::V67_AD102_PAYLOAD_SHA256;

pub fn build_pinned_ad102() -> Result<Vec<u8>, String> {
    let payload = build_payload(FILL_DWORD, PAYLOAD_SIZE, PATCHED_WORDS_AD102);
    let digest = sha256_hex(&payload);
    if digest != V67_AD102_PAYLOAD_SHA256 {
        return Err(format!("AD102 payload differs from pinned SHA-256 ({digest})"));
    }
    Ok(payload)
}

/// TU102 (Turing) V67 signature image — GPL-2.0-only behavioral port of
/// nlzy/turing-unlock firmware/generate_v67.py build_payload() (610.43.03,
/// mutex-free variant; the same image is live-proven by cmp50hx-unlock
/// efi-unlock, 2026-09-10). Chained writes: FEAT_PLM=0xffffffff then
/// WPR2_HI=0, chained through the booter's write mid-entry 0x10B9; the
/// tail frames bake the ACR mutex-3 release (guard 0x6140 canary, tokens
/// 0xCBD/0xC95/0xE85, main SP 0xFFF0 / token 0xFFFF) and land on the
/// secure teardown 0x7C43. Fill 0x4A7 (TU102; GA102's is 0x19C).
/// Reference offsets are dmem-0x600; ours are payload bytes.
/// The reference writes teardown 0x7C43 at 0xF97C in its frame loop and
/// then overwrites that dword with 0xCBD — the flat list records the
/// post-overwrite value, matching byte-for-byte.
pub const FILL_DWORD_TU102: u32 = 0x0000_04A7;
pub const PATCHED_WORDS_TU102: &[(usize, u32)] = &[
    (0x1100, 0x0000_0007), // f100 restore
    (0xF938, 0x0000_6140), // guard
    (0xF940, 0xFFFF_FFFF), // write value #1 (FEAT_PLM open)
    (0xF944, 0x0040_9650), // addr #1 FEAT_PLM
    (0xF94C, 0x0000_10B9), // write mid-entry
    (0xF950, 0x0000_6140), // guard (chained frame 0)
    (0xF958, 0x0000_0000), // write value #2 (WPR2_HI=0)
    (0xF95C, 0x001F_A828), // addr #2 WPR2_HI
    (0xF964, 0x0000_10B9), // write mid-entry
    (0xF968, 0x0000_6140), // guard (chained frame 1)
    (0xF974, 0x0000_0000),
    (0xF97C, 0x0000_0CBD), // mutex token (reference: 0x7C43 then overwritten)
    (0xF980, 0x0000_0001),
    (0xF984, 0x0000_0000),
    (0xF988, 0x0000_8E18),
    (0xF98C, 0x0000_0000),
    (0xF990, 0x0000_04A7), // fill
    (0xF994, 0x0000_0C95),
    (0xF998, 0x0000_6140),
    (0xF99C, 0x0000_0000),
    (0xF9A0, 0x0000_0000),
    (0xF9A4, 0x0000_0001),
    (0xF9A8, 0x0000_04A7), // fill
    (0xF9AC, 0x0000_1F89),
    (0xF9B0, 0x0000_6140),
    (0xF9B4, 0x0000_6140),
    (0xF9B8, 0x0000_FFFF), // token = main SP 0xFFF0 + 0xF
    (0xF9BC, 0x0000_04A7), // fill
    (0xF9C0, 0x0000_1F89),
    (0xF9C4, 0x0000_6140),
    (0xF9C8, 0x0000_6140),
    (0xF9CC, 0x0000_0000),
    (0xF9D0, 0x0000_04A7), // fill
    (0xF9D4, 0x0000_0E85),
    (0xF9D8, 0x0000_1F89),
    (0xF9DC, 0x0000_6140),
    (0xF9E0, 0x0000_6140),
    (0xF9E4, 0x0000_0000),
    (0xF9E8, 0x0000_04A7), // fill
    (0xF9EC, 0x0000_7EA4),
    (0xF9F8, 0x0000_0000), // main SP + 8
];

use crate::manifest::tu10x_610::{V67_TU10X_PAYLOAD_SHA256, V67_TU10X_SS_PAYLOAD_SHA256};

/// Historical TU102 `--gate ss` payload (sha256 b0ec9029…, FNV-1a32
/// 0xeaaacf5a, fill 0x4a7, two writes FEAT_PLM + WPR2_HI). Kept
/// byte-identical for the falcgen `--gate ss` golden, the maker's
/// conservative `-Tu10xPayload ss` / `--tu10x-payload ss` option, and
/// historical replay tests; the 20-series stick default is
/// `build_pinned_tu102()` below.
pub fn build_pinned_tu102_ss() -> Result<Vec<u8>, String> {
    let payload = build_payload(FILL_DWORD_TU102, PAYLOAD_SIZE, PATCHED_WORDS_TU102);
    let digest = sha256_hex(&payload);
    if digest != V67_TU10X_SS_PAYLOAD_SHA256 {
        return Err(format!("TU102 ss payload differs from pinned SHA-256 ({digest})"));
    }
    Ok(payload)
}

/// TU102/TU10x 20-series default payload (2026-12-25): the 12-write
/// all-gates pivot image (sha256 91065d95…, FNV-1a32 0xa3e49685, fill
/// 0xcbd). Fixed pivot prefix writes FEAT_PLM + SS0; the secondary stack
/// writes SS1, opens all five remaining gate blocks (DEBUGCTRL_PLM,
/// XVE_B_PLM, XP3G_PLM0, FLOORSWEEP_PLM, PMGR E5C8/E2B0/E2B4), and drops
/// WPR2 HI/LO. Table generated from the field-verified falcgen
/// `synth_tu10x_default()` output; twice-pinned in
/// tools/falcgen/tests/goldens.rs and manifest.rs.
pub const FILL_DWORD_TU102_ALL_GATES: u32 = 0x0000_0CBD;
pub const PATCHED_WORDS_TU102_ALL_GATES: &[(usize, u32)] = &[
    (0x0000, 0x00020001),
    (0x0880, 0x00000344),
    (0x0884, 0x00000001),
    (0x1100, 0x0000000F),
    (0xBB04, 0x000005FF),
    (0xBB08, 0x0000FF3C),
    (0xBB0C, 0x00000000),
    (0xBB10, 0x00000000),
    (0xBB14, 0x00000000),
    (0xBB18, 0x00000000),
    (0xBB1C, 0x00000000),
    (0xBB20, 0x00000008),
    (0xBB2C, 0x00000000),
    (0xBB30, 0x00000000),
    (0xBB34, 0x00000000),
    (0xBB38, 0x0040966C),
    (0xBB40, 0x00001F89),
    (0xBB44, 0x00000000),
    (0xBB48, 0x00000000),
    (0xBB4C, 0xFFFFFFFF),
    (0xBB54, 0x000010AA),
    (0xBB5C, 0x00000000),
    (0xBB60, 0x00000000),
    (0xBB64, 0x00000000),
    (0xBB68, 0x000210E0),
    (0xBB70, 0x00001F89),
    (0xBB74, 0x00000000),
    (0xBB78, 0x00000000),
    (0xBB7C, 0xFFFFFFFF),
    (0xBB84, 0x000010AA),
    (0xBB8C, 0x00000000),
    (0xBB90, 0x00000000),
    (0xBB94, 0x00000000),
    (0xBB98, 0x00088AB4),
    (0xBBA0, 0x00001F89),
    (0xBBA4, 0x00000000),
    (0xBBA8, 0x00000000),
    (0xBBAC, 0xFFFFFFFF),
    (0xBBB4, 0x000010AA),
    (0xBBBC, 0x00000000),
    (0xBBC0, 0x00000000),
    (0xBBC4, 0x00000000),
    (0xBBC8, 0x0008E1B0),
    (0xBBD0, 0x00001F89),
    (0xBBD4, 0x00000000),
    (0xBBD8, 0x00000000),
    (0xBBDC, 0xFFFFFFFF),
    (0xBBE4, 0x000010AA),
    (0xBBEC, 0x00000000),
    (0xBBF0, 0x00000000),
    (0xBBF4, 0x00000000),
    (0xBBF8, 0x000210DC),
    (0xBC00, 0x00001F89),
    (0xBC04, 0x00000000),
    (0xBC08, 0x00000000),
    (0xBC0C, 0xFFFFFFFF),
    (0xBC14, 0x000010AA),
    (0xBC1C, 0x00000000),
    (0xBC20, 0x00000000),
    (0xBC24, 0x00000000),
    (0xBC28, 0x0000E5C4),
    (0xBC30, 0x00001F89),
    (0xBC34, 0x00000000),
    (0xBC38, 0x00000000),
    (0xBC3C, 0xFFFFFFFF),
    (0xBC44, 0x000010AA),
    (0xBC4C, 0x00000000),
    (0xBC50, 0x00000000),
    (0xBC54, 0x00000000),
    (0xBC58, 0x0000E2B0),
    (0xBC60, 0x00001F89),
    (0xBC64, 0x00000000),
    (0xBC68, 0x00000000),
    (0xBC6C, 0xFFFFFFFF),
    (0xBC74, 0x000010AA),
    (0xBC7C, 0x00000000),
    (0xBC80, 0x00000000),
    (0xBC84, 0x00000000),
    (0xBC88, 0x0000E2B4),
    (0xBC90, 0x00001F89),
    (0xBC94, 0x00000000),
    (0xBC98, 0x00000000),
    (0xBC9C, 0x00000000),
    (0xBCA4, 0x000010AA),
    (0xBCAC, 0x00000000),
    (0xBCB0, 0x00000000),
    (0xBCB4, 0x00000000),
    (0xBCB8, 0x001FA828),
    (0xBCC0, 0x00001F89),
    (0xBCC4, 0x00000000),
    (0xBCC8, 0x00000000),
    (0xBCCC, 0x1FFFFE00),
    (0xBCD4, 0x000010AA),
    (0xBCDC, 0x00000000),
    (0xBCE0, 0x00000000),
    (0xBCE4, 0x00000000),
    (0xBCE8, 0x001FA824),
    (0xBCF0, 0x00001F89),
    (0xBCF4, 0x00000000),
    (0xBCF8, 0x00000000),
    (0xBCFC, 0x00000000),
    (0xBD04, 0x000010AA),
    (0xBD08, 0x000005FF),
    (0xBD0C, 0x00000000),
    (0xBD10, 0x00000000),
    (0xBD14, 0x00000000),
    (0xBD18, 0x00008E18),
    (0xBD1C, 0x000000C2),
    (0xBD20, 0x00000000),
    (0xBD24, 0x00000000),
    (0xBD2C, 0x00000D27),
    (0xBD30, 0x00000000),
    (0xBD34, 0x00000000),
    (0xBD38, 0x00000000),
    (0xBD3C, 0x00000000),
    (0xBD40, 0x00000000),
    (0xBD44, 0x00000000),
    (0xBD48, 0x00000000),
    (0xBD54, 0x00000000),
    (0xBD58, 0x00000000),
    (0xBD5C, 0x00000000),
    (0xBD60, 0x00000000),
    (0xBD68, 0x00001CDD),
    (0xBD6C, 0x00007C43),
    (0xF910, 0x00003988),
    (0xF940, 0x00001D62),
    (0xF944, 0x00000000),
    (0xF94C, 0x00000CC8),
    (0xF950, 0x00000000),
    (0xF954, 0x00000000),
    (0xF958, 0x00000000),
    (0xF95C, 0xFFFFFFFF),
    (0xF968, 0x00000000),
    (0xF96C, 0x00000000),
    (0xF970, 0x00000000),
    (0xF974, 0x00409650),
    (0xF97C, 0x00001F89),
    (0xF980, 0x00000000),
    (0xF984, 0x00000000),
    (0xF988, 0x88888888),
    (0xF990, 0x000010AA),
    (0xF998, 0x00007D34),
    (0xF99C, 0x00000000),
    (0xF9A0, 0x00000000),
    (0xF9A4, 0x00409664),
    (0xF9AC, 0x00001F89),
    (0xF9B0, 0x00000000),
    (0xF9B4, 0x00000000),
    (0xF9B8, 0x00000000),
    (0xF9C0, 0x000010AA),
    (0xF9C4, 0x000005FF),
    (0xF9C8, 0x0000C100),
    (0xF9CC, 0x00000000),
    (0xF9D0, 0x00000000),
    (0xF9D4, 0x00000000),
    (0xF9D8, 0x00000000),
    (0xF9DC, 0x00000000),
    (0xF9E0, 0x00000000),
    (0xF9E8, 0x000064EC),
];

pub fn build_pinned_tu102() -> Result<Vec<u8>, String> {
    let payload = build_payload(
        FILL_DWORD_TU102_ALL_GATES,
        PAYLOAD_SIZE,
        PATCHED_WORDS_TU102_ALL_GATES,
    );
    let digest = sha256_hex(&payload);
    if digest != V67_TU10X_PAYLOAD_SHA256 {
        return Err(format!("TU10x default payload differs from pinned SHA-256 ({digest})"));
    }
    Ok(payload)
}

/// TU116/TU117 (GTX 16 series / CMP 30HX) V67 signature image — the
/// standard four-gate golden (falcgen `--gate four-d27`, sha256 56e5addb…;
/// byte-identical to downstream cmp30hx-unlocker's v67-tu11x-four-plm.bin).
/// Four policy writes on the field-proven `$r3` fill-sled entry
/// (r3@0xF938=0x6140, V1@0xF940, A1@0xF944, pc@0xF94C) with the
/// WRITE-ONLY 0xD27 terminal:
///   DEBUGCTRL_PLM 0x0210e0 <- 0xffffffff
///   FLOORSWEEP_PLM 0x0210dc <- 0xffffffff
///   XVE_B_PLM 0x088ab4 <- 0xffffffff
///   XP3G_PLM0 0x08e1b0 <- 0xffffffff
///   0x8E18 <- 0, 0x8E08 <- 0xC2  (two 0xB9C fire-and-forget PRI submits)
///   -> 0xCBD token -> 0x1CDD mailbox publish -> exit @0x7EC6.
/// The terminal issues no read-type service query, so it halts under the
/// pre-driver read-doorbell starvation that killed the 0x7E62
/// stock-completion golden e33c2c23 (D66's first 0x8E04 read never answers
/// -> 5 s CPUCTL timeout -> loader ETimeout; TU117 1f83/1f95 + TU116 21c4).
/// The loader then runs the downstream-proven host volatile fuse-shadow
/// stage (restore shadows, clear 3 Gen3 disables + 7 SM_SPEED_SELECT,
/// XVE/XP policy, leave the four PLM gates OPEN), restores the stock
/// signature, and performs the clean post-Gen3 FLR before Windows handoff.
/// History: c79208ac = TU116 park terminal (skipped D27, OS-rejected);
/// e33c2c23 = 0x7E9A -> 0x7E62 single-word fix (read-starved);
/// a09fd699 = 0.3.3 two-d27 EFI-green golden (FEAT_PLM+WPR2_HI; OS RED).
pub const PATCHED_WORDS_TU11X: &[(usize, u32)] = &[
    (0x1100, 0x0000_0007), // f100 restore
    (0xF938, 0x0000_6140), // $r3 entry: canary pointer (guard)
    (0xF940, 0xFFFF_FFFF), // entry r1 = V1 (DEBUGCTRL_PLM open)
    (0xF944, 0x0002_10E0), // entry r0 = A1 (DEBUGCTRL_PLM)
    (0xF94C, 0x0000_10B9), // entry pc -> write body
    (0xF950, 0x0000_6140), // frame 1 r3 (guard)
    (0xF958, 0xFFFF_FFFF), // V2 (FLOORSWEEP_PLM open)
    (0xF95C, 0x0002_10DC), // A2 = FLOORSWEEP_PLM
    (0xF964, 0x0000_10B9), // pc -> write body
    (0xF968, 0x0000_6140), // frame 2 r3 (guard)
    (0xF970, 0xFFFF_FFFF), // V3 (XVE_B_PLM open)
    (0xF974, 0x0008_8AB4), // A3 = XVE_B_PLM
    (0xF97C, 0x0000_10B9), // pc -> write body
    (0xF980, 0x0000_6140), // frame 3 r3 (guard)
    (0xF988, 0xFFFF_FFFF), // V4 (XP3G_PLM0 open)
    (0xF98C, 0x0008_E1B0), // A4 = XP3G_PLM0
    (0xF994, 0x0000_10B9), // pc -> write body
    (0xF998, 0x0000_8E18), // terminal r3 = first service id (0xD27)
    (0xF99C, 0x0000_00C2), // terminal r2 = release value (0x8E08 <- 0xC2)
    (0xF9A0, 0x0000_0000), // terminal r1 = second-id << 6 term
    (0xF9A4, 0x0000_0000), // terminal r0 (0xD27 overwrites it; dead)
    (0xF9AC, 0x0000_0D27), // pc -> write-only PRI cleanup
    (0xF9C4, 0x0000_0000), // 0xD27 epilogue r0 pop -> 0xCBD r10 = mbox0 value 0
    (0xF9D0, 0x0000_0CBD), // 0xD27 epilogue pc -> token
    (0xF9E8, 0x0000_1CDD), // 0xCBD pop4 pc -> publisher
    (0xF9EC, 0x0000_7EC6), // 0x1CDD return pc -> exit
];

use crate::manifest::tu11x_610::V67_TU11X_PAYLOAD_SHA256;

pub fn build_pinned_tu116() -> Result<Vec<u8>, String> {
    let payload = build_payload(FILL_DWORD_TU102, PAYLOAD_SIZE, PATCHED_WORDS_TU11X);
    let digest = sha256_hex(&payload);
    if digest != V67_TU11X_PAYLOAD_SHA256 {
        return Err(format!("TU116 payload differs from pinned SHA-256 ({digest})"));
    }
    Ok(payload)
}


/// CMP 40HX (`10de:1f0b`) full-unlock (SS+Gen3) six-write payload
/// (falcgen `--gate cmp40hx`, aliases `40hx`/`cmp-gen3`; TU102 six-write
/// stackpivot grammar): differential words over the 0x4A7 fill, generated
/// from the falcgen preset output and pinned in
/// manifest::tu10x_610::V67_CMP40_GEN3_PAYLOAD_SHA256. Writes FEAT_PLM open
/// (0x409650), the three Gen3 PLM gates DEBUGCTRL_PLM (0x0210e0), XVE_B_PLM
/// (0x088ab4), XP3G_PLM0 (0x08e1b0), and WPR2_HI/LO down. No SS0/SS1 and no
/// FEAT close live in the payload (host selector phase + host FEAT close);
/// FLOORSWEEP_PLM is intentionally not opened in this cut. The stackpivot
/// terminal (D27/1CDD/7C43) leaves FEAT + the three gates open for the host.
/// Keep in sync with tools/falcgen/src/synth.rs `CMP_GEN3_WRITES`.
pub const FILL_DWORD_CMP40_GEN3: u32 = 0x0000_04A7;
pub const PATCHED_WORDS_CMP40_GEN3: &[(usize, u32)] = &[
(0x1100, 0x00000007), // 0x1100
(0xBB04, 0x000005FF), // 0xbb04
(0xBB20, 0x1FFFFE00), // 0xbb20
(0xBB28, 0x00000CBD), // 0xbb28
(0xBB38, 0x001FA824), // 0xbb38
(0xBB40, 0x00001F89), // 0xbb40
(0xBB54, 0x000010AA), // 0xbb54
(0xBB58, 0x000005FF), // 0xbb58
(0xBB64, 0x00000000), // 0xbb64
(0xBB68, 0x00008E18), // 0xbb68
(0xBB6C, 0x000000C2), // 0xbb6c
(0xBB70, 0x00000000), // 0xbb70
(0xBB7C, 0x00000D27), // 0xbb7c
(0xBB80, 0x00000000), // 0xbb80
(0xBB84, 0x00000000), // 0xbb84
(0xBB88, 0x00000000), // 0xbb88
(0xBB8C, 0x00000000), // 0xbb8c
(0xBB90, 0x00000000), // 0xbb90
(0xBB94, 0x00000000), // 0xbb94
(0xBBA0, 0x00000CBD), // 0xbba0
(0xBBA4, 0x00000000), // 0xbba4
(0xBBA8, 0x00000000), // 0xbba8
(0xBBAC, 0x00000000), // 0xbbac
(0xBBB0, 0x00000000), // 0xbbb0
(0xBBB8, 0x00001CDD), // 0xbbb8
(0xBBBC, 0x00007C43), // 0xbbbc
(0xF938, 0x00006140), // 0xf938
(0xF940, 0xFFFFFFFF), // 0xf940
(0xF944, 0x00409650), // 0xf944
(0xF94C, 0x000010B9), // 0xf94c
(0xF950, 0x00006140), // 0xf950
(0xF958, 0xFFFFFFFF), // 0xf958
(0xF95C, 0x000210E0), // 0xf95c
(0xF964, 0x000010B9), // 0xf964
(0xF968, 0x00006140), // 0xf968
(0xF970, 0xFFFFFFFF), // 0xf970
(0xF974, 0x00088AB4), // 0xf974
(0xF97C, 0x000010B9), // 0xf97c
(0xF980, 0x00006140), // 0xf980
(0xF988, 0xFFFFFFFF), // 0xf988
(0xF98C, 0x0008E1B0), // 0xf98c
(0xF994, 0x000010B9), // 0xf994
(0xF998, 0x00006140), // 0xf998
(0xF9A0, 0x00000000), // 0xf9a0
(0xF9A4, 0x001FA828), // 0xf9a4
(0xF9AC, 0x000010B9), // 0xf9ac
(0xF9B0, 0x00006140), // 0xf9b0
(0xF9C4, 0x000005FF), // 0xf9c4
(0xF9C8, 0x0000C100), // 0xf9c8
(0xF9E8, 0x000064EC), // 0xf9e8
];

use crate::manifest::tu10x_610::V67_CMP40_GEN3_PAYLOAD_SHA256;

pub fn build_pinned_cmp40_gen3() -> Result<Vec<u8>, String> {
    let payload = build_payload(FILL_DWORD_CMP40_GEN3, PAYLOAD_SIZE, PATCHED_WORDS_CMP40_GEN3);
    let digest = sha256_hex(&payload);
    if digest != V67_CMP40_GEN3_PAYLOAD_SHA256 {
        return Err(format!("CMP 40HX gen3 payload differs from pinned SHA-256 ({digest})"));
    }
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fnv1a32(data: &[u8]) -> u32 {
        let mut h: u32 = 0x811c_9dc5;
        for &b in data {
            h ^= b as u32;
            h = h.wrapping_mul(0x0100_0193);
        }
        h
    }

    #[test]
    fn cmp40_gen3_payload_reproduces_pinned_sha256() {
        let payload = build_pinned_cmp40_gen3().expect("pinned CMP six-write payload must reproduce");
        assert_eq!(payload.len(), 0xFA00);
        // In-window six-write frames carry writes 1..5:
        // FEAT_PLM open, DEBUGCTRL_PLM, XVE_B_PLM, XP3G_PLM0, WPR2_HI.
        assert_eq!(&payload[0xF940..0xF944], &0xFFFF_FFFF_u32.to_le_bytes());
        assert_eq!(&payload[0xF944..0xF948], &0x0040_9650_u32.to_le_bytes());
        assert_eq!(&payload[0xF958..0xF95C], &0xFFFF_FFFF_u32.to_le_bytes());
        assert_eq!(&payload[0xF95C..0xF960], &0x0002_10E0_u32.to_le_bytes());
        assert_eq!(&payload[0xF970..0xF974], &0xFFFF_FFFF_u32.to_le_bytes());
        assert_eq!(&payload[0xF974..0xF978], &0x0008_8AB4_u32.to_le_bytes());
        assert_eq!(&payload[0xF988..0xF98C], &0xFFFF_FFFF_u32.to_le_bytes());
        assert_eq!(&payload[0xF98C..0xF990], &0x0008_E1B0_u32.to_le_bytes());
        assert_eq!(&payload[0xF9A0..0xF9A4], &0x0000_0000_u32.to_le_bytes());
        assert_eq!(&payload[0xF9A4..0xF9A8], &0x001F_A828_u32.to_le_bytes());
        // Write 6 on the CMP50 secondary stack: WPR2_LO down.
        assert_eq!(&payload[0xBB20..0xBB24], &0x1FFF_FE00_u32.to_le_bytes());
        assert_eq!(&payload[0xBB38..0xBB3C], &0x001F_A824_u32.to_le_bytes());
        // No SS0/SS1, no FEAT close, no FLOORSWEEP in the payload.
        for absent in [0x0002_10DC_u32, 0x0040_9664, 0x0040_966C] {
            assert!(
                !payload.windows(4).any(|w| w == absent.to_le_bytes()),
                "unexpected word {absent:#x}"
            );
        }
        assert!(!payload
            .windows(8)
            .any(|w| w[..4] == 0x0040_9650_u32.to_le_bytes()
                && w[4..] == 0xFFFF_FF8F_u32.to_le_bytes()));
    }

    #[test]
    fn ga102_reference_payload_reproduces_pinned_sha256() {
        // GPL-2.0-only behavioral port check: identical bytes to the
        // reference generator output.
        let payload = build_pinned_ga102().expect("pinned payload must reproduce");
        assert_eq!(payload.len(), 0xFA00);
        assert_eq!(&payload[0..4], &0x19C_u32.to_le_bytes());
        assert_eq!(&payload[0xF9EC..0xF9F0], &0x81EE_u32.to_le_bytes());
    }

    #[test]
    fn ga102_aon_default_payload_is_plm_only_and_reproduces_pinned_sha256() {
        assert_eq!(GA102_AON_WRITES.len(), 44);
        for &(addr, val) in &GA102_AON_WRITES {
            assert_eq!(val, 0xffff_ffff, "PLM {addr:#010x} must open to all-ones");
            assert!(
                !matches!(addr, 0x0082_3808 | 0x0082_381c | 0x0082_3820 | 0x0000_1480),
                "non-PLM write {addr:#010x} leaked into the default payload (#686)"
            );
        }
        let payload = build_pinned_ga102_aon().expect("pinned AON payload must reproduce");
        assert_eq!(payload.len(), 0xFA00);
        assert!(
            !payload
                .windows(4)
                .any(|w| w == 0x0390_0888_u32.to_le_bytes()),
            "hardcoded Quadro value must not be in the payload (#686)"
        );
        for addr in [0x0082_3b04, 0x0082_3b08, 0x0082_3b0c, 0x0082_3b10, 0x0082_3b18, 0x0082_3b1c] {
            assert!(
                GA102_AON_WRITES.iter().any(|&(a, v)| a == addr && v == 0xffff_ffff),
                "FEAT tail PLM {addr:#010x} missing from default payload"
            );
        }
        // Mirrors loader/src/main.rs FNV_GA102_AON.
        assert_eq!(fnv1a32(&payload), 0x9601_0201);
    }

    #[test]
    fn tu102_ss_reference_payload_reproduces_pinned_sha256() {
        // nlzy/turing-unlock generate_v67.py ground truth (historical
        // `--gate ss` golden) — validates the hand-transcribed patch table.
        let payload = build_pinned_tu102_ss().expect("pinned ss payload must reproduce");
        assert_eq!(payload.len(), 0xFA00);
        assert_eq!(&payload[0..4], &0x4A7_u32.to_le_bytes());
        assert_eq!(&payload[0xF940..0xF944], &0xFFFF_FFFF_u32.to_le_bytes());
        assert_eq!(&payload[0xF944..0xF948], &0x0040_9650_u32.to_le_bytes());
        assert_eq!(&payload[0xF95C..0xF960], &0x001F_A828_u32.to_le_bytes());
        assert_eq!(&payload[0xF97C..0xF980], &0x0CBD_u32.to_le_bytes());
        // Mirrors loader/src/main.rs FNV_TU10X_SS.
        assert_eq!(fnv1a32(&payload), 0xeaaa_cf5a);
    }

    #[test]
    fn tu102_all_gates_default_payload_reproduces_pinned_sha256() {
        let payload = build_pinned_tu102().expect("pinned 20-series default must reproduce");
        assert_eq!(payload.len(), 0xFA00);
        assert_eq!(&payload[0..4], &0x0002_0001_u32.to_le_bytes());
        assert_eq!(&payload[0x1100..0x1104], &0x0000_000Fu32.to_le_bytes());
        assert_eq!(PATCHED_WORDS_TU102_ALL_GATES.len(), 159);
        // All eight PLM gates + SS0/SS1 + WPR2 values are present in the
        // generated bytes (adversarial hand-edit check is the SHA above).
        for word in [
            0x0040_9650u32,
            0x0040_9664,
            0x0040_966c,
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
            assert!(
                payload.windows(4).any(|w| w == word.to_le_bytes()),
                "missing chain address {word:#x}"
            );
        }
        assert!(payload
            .windows(4)
            .any(|w| w == 0x8888_8888u32.to_le_bytes()));
        // Mirrors loader/src/main.rs FNV_TU10X.
        assert_eq!(fnv1a32(&payload), 0xa3e4_9685);
    }

    #[test]
    fn tu116_payload_reproduces_pinned_sha256() {
        // Standard four-gate golden (56e5addb…): $r3 entry + write-only 0xD27
        // terminal; sha pinned in manifest::tu11x_610.
        let payload = build_pinned_tu116().expect("pinned payload must reproduce");
        assert_eq!(payload.len(), 0xFA00);
        assert_eq!(&payload[0..4], &0x4A7_u32.to_le_bytes());
        assert_eq!(&payload[0xF938..0xF93C], &0x6140_u32.to_le_bytes());
        assert_eq!(&payload[0xF944..0xF948], &0x0002_10E0_u32.to_le_bytes());
        assert_eq!(&payload[0xF9AC..0xF9B0], &0x0D27_u32.to_le_bytes());
        assert_eq!(&payload[0xF9D0..0xF9D4], &0x0CBD_u32.to_le_bytes());
        assert_eq!(&payload[0xF9EC..0xF9F0], &0x7EC6_u32.to_le_bytes());
        // Mirrors loader/src/main.rs FNV_TU11X.
        assert_eq!(fnv1a32(&payload), 0xe85c_5bef);
    }

    #[test]
    fn tu11x_table_is_the_d27_four_gate_golden() {
        // $r3 entry ($r3 guard at 0xF938) + four PLM gates + the 0xD27
        // write-only terminal (0x8E18<-0, 0x8E08<-0xC2 -> 0xCBD -> 0x1CDD -> exit).
        assert_eq!(PATCHED_WORDS_TU11X.len(), 26);
        for &(off, v) in &[
            (0xF938, 0x0000_6140u32),
            (0xF944, 0x0002_10E0),
            (0xF958, 0xFFFF_FFFF),
            (0xF95C, 0x0002_10DC),
            (0xF970, 0xFFFF_FFFF),
            (0xF974, 0x0008_8AB4),
            (0xF988, 0xFFFF_FFFF),
            (0xF98C, 0x0008_E1B0),
            (0xF998, 0x0000_8E18),
            (0xF99C, 0x0000_00C2),
            (0xF9AC, 0x0000_0D27),
            (0xF9E8, 0x0000_1CDD),
            (0xF9EC, 0x0000_7EC6),
        ] {
            assert!(PATCHED_WORDS_TU11X.contains(&(off, v)), "missing {off:#x}={v:#x}");
        }
    }

    #[test]
    fn small_generator_semantics() {
        let p = build_payload(0xAA, 16, &[(4, 0x11223344)]);
        assert_eq!(&p[0..4], &0xAA_u32.to_le_bytes());
        assert_eq!(&p[4..8], &0x11223344_u32.to_le_bytes());
        assert_eq!(&p[12..16], &0xAA_u32.to_le_bytes());
    }

    #[test]
    #[should_panic]
    fn out_of_range_patch_rejected() {
        build_payload(0, 8, &[(6, 1)]);
    }
}
