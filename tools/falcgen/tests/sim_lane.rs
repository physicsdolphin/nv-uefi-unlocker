//! `sim` lane-detection pins (asset-free) + one env-gated walk check.
//!
//! The detection tests synthesize each family/grammar's payload and assert
//! detect_lane recovers the exact entry contract the pinned replay
//! harnesses use (tests/chain_replay.rs, tests/recipes6_probe.rs) - no
//! booter fixture needed. The walk test (FALCGEN_SEC_DIR-gated, #[ignore])
//! runs the detected lane through the interpreter to confirm it is green,
//! i.e. detection == the hardcoded contract end to end.

use falcgen::sim::{detect_lane, family_of};
use falcgen::synth::*;

const W6: [(u32, u32); 6] = [
    (0x409650, 0xffff_ffff),
    (0x409664, 0x8888_8888),
    (0x40966C, 0x8),
    (0x1FA828, 0x0),
    (0x1FA824, 0x1FFF_FE00),
    (0x1488, 0xC0DE_0001),
];

/// The standard TU11x four-gate write set (DEBUGCTRL_PLM, FLOORSWEEP_PLM,
/// XVE_B_PLM, XP3G_PLM0) on the `$r3` entry + write-only D27 terminal
/// (`56e5addb…`). Replaces the EFI-green two-d27 golden `a09fd699…`; the
/// host fuse-shadow stage + clean post-Gen3 FLR consume these gates.
const SS_TU11X: [(u32, u32); 4] = [
    (0x0002_10E0, 0xffff_ffff),
    (0x0002_10DC, 0xffff_ffff),
    (0x0008_8AB4, 0xffff_ffff),
    (0x0008_E1B0, 0xffff_ffff),
];

#[test]
fn family_of_maps_series_and_names() {
    assert_eq!(family_of("16"), Some("tu11x"));
    assert_eq!(family_of("20"), Some("tu102"));
    assert_eq!(family_of("30"), Some("ga102"));
    assert_eq!(family_of("40"), Some("ad102"));
    assert_eq!(family_of("tu106"), Some("tu102"));
    assert_eq!(family_of("ga106"), Some("ga102"));
    assert_eq!(family_of("ad107"), Some("ad102"));
    assert_eq!(family_of("TU116"), Some("tu11x"));
    assert_eq!(family_of("99"), None);
}

#[test]
fn tu102_pivot_lane() {
    let p = synth_pivot_10w_noclose();
    let l = detect_lane("tu102", &p);
    assert_eq!((l.pc, l.sp), (0xCC8, 0xF950));
    assert_eq!((l.r0, l.r1, l.r3, l.r9), (0, 0, 0, 0));
}

#[test]
fn tu102_six_ff38_lane_reads_entry_av() {
    // FF38-$r3: entry r3 @0xF938 = 0x6140, V1@0xF940, A1@0xF944
    for p in [
        synth_six_tu102_r3_stocktail(&W6),
        synth_six_tu102_r3_hop(&W6),
        synth_six_tu102_r3_stackpivot(&W6),
        synth_six_tu102(&W6),
    ] {
        let l = detect_lane("tu102", &p);
        assert_eq!((l.pc, l.sp), (0x10B9, 0xFF50));
        assert_eq!((l.r3, l.r9), (0x6140, 0x4A7));
        assert_eq!((l.r0, l.r1), (W6[0].0, W6[0].1), "FF38 A1/V1 from the entry frame");
    }
}

#[test]
fn tu102_four_uses_ff38_lane() {
    let p = synth_four_tu102_r3_golden(&W6[..4]);
    let l = detect_lane("tu102", &p);
    assert_eq!((l.pc, l.sp), (0x10B9, 0xFF50));
    assert_eq!((l.r0, l.r1), (W6[0].0, W6[0].1));
}

#[test]
fn tu102_six_direct_uses_ff40_lane() {
    // FF40-$r2: 0xF938 = fill, V1@0xF944, A1@0xF948. The dispatch pop reads
    // r3 from 0xF938, so r3 = fill (0x4A7), NOT 0x6140: the write body's
    // canary check fails (silicon mbox0=0x47, no writes, no halt). The old
    // hardcoded r3=0x6140 was the sim blind spot behind the #286 field miss.
    let p = synth_six_tu102_direct(&W6);
    let l = detect_lane("tu102", &p);
    assert_eq!((l.pc, l.sp), (0x10B9, 0xFF50));
    assert_eq!((l.r3, l.r9), (0x4A7, 0x4A7), "the r3 slot is unplanted fill");
    assert!(l.name.contains("canary-fail"), "lane: {}", l.name);
    assert_eq!((l.r0, l.r1), (W6[0].0, W6[0].1), "FF40 A1/V1 from the entry frame");
}

#[test]
fn tu11x_six_and_four_use_r3_entry() {
    // After the 2026-12-09 #286 field rollback both tu11x lanes plant the
    // field-proven $r3 entry (r3@0xF938, V1@0xF940, A1@0xF944), the same
    // contract as the V67 fill-sled ss golden.
    for p in [synth_six_tu11x(&W6), synth_four_tu11x(&W6[..4])] {
        let l = detect_lane("tu11x", &p);
        assert_eq!((l.pc, l.sp), (0x10B9, 0xFF50));
        assert_eq!((l.r3, l.r9), (0x6140, 0x4A7));
        assert!(l.name.contains("$r3"), "lane: {}", l.name);
        assert_eq!((l.r0, l.r1), (W6[0].0, W6[0].1));
    }
}

#[test]
fn tu11x_ff40_layout_reports_the_canary_fail_lane() {
    // Patch the field-fixed two-d27 payload back to the FF40-$r2 layout:
    // 0xF938/0xF940 fill, V1@0xF944, A1@0xF948. detect_lane must return
    // r3 = fill (not 0x6140) and label the lane canary-fail - this is the
    // exact entry state the #286 silicon round hit (mbox0=0x47).
    let mut p = synth_four_tu11x_d27(&SS_TU11X);
    let put = |p: &mut [u8], off: usize, v: u32| p[off..off + 4].copy_from_slice(&v.to_le_bytes());
    put(&mut p, 0xF938, 0x4A7);
    put(&mut p, 0xF940, 0x4A7);
    put(&mut p, 0xF944, SS_TU11X[0].1);
    put(&mut p, 0xF948, SS_TU11X[0].0);
    let l = detect_lane("tu11x", &p);
    assert_eq!((l.r3, l.r9), (0x4A7, 0x4A7));
    assert!(l.name.contains("canary-fail"), "lane: {}", l.name);
    assert_eq!((l.r0, l.r1), (SS_TU11X[0].0, SS_TU11X[0].1));
}

#[test]
fn tu11x_four_d27_pins_write_only_terminal() {
    // The write-only 0xD27 terminal (2026-12-09): the FF38-$r3 entry (the
    // field-proven fill-sled pop: r3@0xF938, V1@0xF940, A1@0xF944) plus the
    // 0xD27 two 0xB9C fire-and-forget service submits and the
    // 0xCBD -> 0x1CDD -> 0x7EC6 exit - no D66 header read, no CCB ack wait.
    // The first 2026-12-09 field round used the FF40-$r2 entry (r3=fill) and
    // died in the canary-fail spin (mbox0=0x47, PLM 0xffffff8f, no halt);
    // #286 comment-13 is that round, and the honest detect_lane now models it.
    // two-d27 (2 writes) is the cleanest contrast to the retired e33c2c23
    // stock-completion golden: same PLM + WPR2_HI write set, only the
    // terminal (and entry contract).
    for (writes, sha) in [
        (&SS_TU11X[..], "56e5addb843e5562db9fa7b6dade7b2badea08b4d03822bccabcd09c26ced9d8"),
        (&W6[..4], "65688370240f5a19b9612acf06183f611744ea244a93943d48eb96bf0d7b9064"),
    ] {
        let p = synth_four_tu11x_d27(writes);
        assert_eq!(sha256_hex(&p), sha);
        let l = detect_lane("tu11x", &p);
        assert_eq!((l.pc, l.sp), (0x10B9, 0xFF50));
        assert_eq!((l.r3, l.r9), (0x6140, 0x4A7), "FF40-$r2 entry contract");
        assert_eq!((l.r0, l.r1), (writes[0].0, writes[0].1));
        // Terminal frame: n writes -> s = 0xF950 + 0x18*(n-1).
        let s = 0xF950 + 0x18 * (writes.len() as u32 - 1) as usize;
        let w = |o: usize| u32::from_le_bytes(p[o..o + 4].try_into().unwrap());
        assert_eq!(w(s), 0x8E18, "r3 = first service id");
        assert_eq!(w(s + 4), 0xC2, "r2 = release value");
        assert_eq!(w(s + 8), 0, "r1 = second-id <<6 term");
        assert_eq!(w(s + 0x14), 0xD27, "pc -> write-only PRI cleanup");
        assert_eq!(w(s + 0x38), 0xCBD, "0xD27 epilogue -> token");
        assert_eq!(w(s + 0x50), 0x1CDD, "token -> mailbox publisher");
        assert_eq!(w(s + 0x54), 0x7EC6, "publisher -> exit");
    }
}

#[test]
fn ga102_six_vs_token_lanes() {
    let six = detect_lane("ga102", &synth_six_ga102(&W6));
    assert_eq!((six.pc, six.sp), (0x1156, 0xFF3C));
    assert_eq!((six.r3, six.r9), (0x6140, 0x19C));
    let w = [(0x823804, 0xffff_ffff), (0x1480, 0xC0DE_0001), (0x1484, 0xC0DE_0002)];
    let tok = detect_lane("ga102", &synth_ga102_pivot(&w));
    assert_eq!((tok.pc, tok.sp), (0xD44, 0xFF3C));
    assert_eq!((tok.r0, tok.r1, tok.r3, tok.r9), (0, 0, 0, 0));
}

#[test]
fn ad102_six_four_vs_token_lanes() {
    let ad6 = [(0x1fa7cc, 0xffff_f0ff), (0x9a0148, 0xffff_ffff), (0x1fa7c4, 0xffff_ffff), (0x823804, 0xffff_ffff), (0x1480, 0xC0DE_0001), (0x1484, 0xC0DE_0002)];
    for p in [synth_six_ad102(&ad6), synth_four_ad102(&ad6[..4])] {
        let l = detect_lane("ad102", &p);
        assert_eq!((l.pc, l.sp), (0x25C4, 0xFF3C));
        assert_eq!((l.r3, l.r9), (0x6140, 0x19C));
    }
    let tok = detect_lane("ad102", &synth_ad102(&ad6[..4], 0x67B0_0001));
    assert_eq!((tok.pc, tok.sp), (0x33FC, 0xFF40));
    assert_eq!((tok.r0, tok.r1, tok.r3, tok.r9), (0, 0, 0, 0));
}

// ---- env-gated walk: detection == the hardcoded contract end to end ----

fn sec_dir() -> Option<std::path::PathBuf> {
    let p = std::path::PathBuf::from(std::env::var("FALCGEN_SEC_DIR").ok()?);
    p.is_dir().then_some(p)
}

fn fold(iw: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 2 < iw.len() {
        if iw[i].0 == 0x1C100 && iw[i + 1].0 == 0x1C200 && iw[i + 2].0 == 0x1C000 {
            out.push((iw[i].1, iw[i + 1].1));
            i += 3;
        } else {
            i += 1;
        }
    }
    out
}

#[test]
#[ignore = "sim walk: ~seconds in release - run with FALCGEN_SEC_DIR: cargo test --release --test sim_lane -- --ignored"]
fn detected_tu102_six_stocktail_walks_green() {
    let Some(dir) = sec_dir() else { return };
    let booter = std::fs::read(dir.join("TU102_run.bin")).expect("TU102_run.bin");
    let payload = synth_six_tu102_r3_stocktail(&W6);
    let l = detect_lane("tu102", &payload);
    let mut ip = falcgen::interp::Interp::new();
    ip.max_steps = 2_000_000;
    ip.stop_after_dma = false;
    ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
    ip.pc = l.pc;
    ip.sp = l.sp;
    ip.regs[0] = l.r0;
    ip.regs[1] = l.r1;
    ip.regs[3] = l.r3;
    ip.regs[9] = l.r9;
    ip.run(&booter, 0);
    assert_eq!(fold(&ip.io_writes), W6.to_vec(), "detected lane delivers the six writes in order");
    let tail: Vec<(u32, u32)> = ip.io_writes.iter().copied().filter(|&(a, _)| a == 0x1000 || a == 0x10100).collect();
    assert_eq!(tail, vec![(0x1000, 0), (0x10100, 0x101)], "stock terminal pair");
}

#[test]
#[ignore = "sim walk: ~seconds in release - run with FALCGEN_SEC_DIR"]
fn detected_ga102_pivot59_walks_green() {
    let Some(dir) = sec_dir() else { return };
    let img = std::fs::read(dir.join("GA102_image_dbg.bin")).expect("img");
    let sec = std::fs::read(dir.join("GA102_sec_plain.bin")).expect("sec");
    let mut booter = img[..0x100].to_vec();
    booter.extend_from_slice(&sec);
    let w = ga102_pivot_cycle_writes(59, 32, 0, 0xC0DE_1000, 0x1480);
    let payload = synth_ga102_pivot(&w);
    let l = detect_lane("ga102", &payload);
    assert_eq!((l.pc, l.sp), (0xD44, 0xFF3C));
    let mut ip = falcgen::interp::Interp::new();
    ip.max_steps = 3_000_000;
    ip.stop_after_dma = false;
    ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
    ip.pc = l.pc;
    ip.sp = l.sp;
    ip.run(&booter, 0);
    let decoded = fold(&ip.io_writes);
    assert_eq!(decoded.len(), 59, "GA102 59-write pivot fully traverses in the interp");
    assert_eq!(decoded.last(), Some(&(0x1480, ga102_pivot_cycle_expected(59, 32, 0, 0xC0DE_1000))), "full-traversal residue");
}

#[test]
#[ignore = "sim walk: ~seconds in release - run with FALCGEN_SEC_DIR"]
fn detected_tu11x_d27_walks_green_under_read_starvation() {
    // The write-only 0xD27 terminal must be independent of every booter read:
    // the 0x8E04 table header and the 0xCCB/0xD27 read polls are exactly what
    // starved on TU117 silicon (the e33c2c23 5 s CPUCTL timeout, #286).
    // Stall every read (stall_reads_after=0) and the two 0xB9C submits still
    // land and the booter still exits cleanly at 0x7EC6.
    let Some(dir) = sec_dir() else { return };
    let img = std::fs::read(dir.join("TU116_image_dbg.bin")).expect("TU116_image_dbg.bin");
    let sec = std::fs::read(dir.join("TU116_sec_plain.bin")).expect("TU116_sec_plain.bin");
    let mut booter = img[..0x100].to_vec();
    booter.extend_from_slice(&sec);
    for (writes, label) in [(&SS_TU11X[..], "standard-4gate"), (&W6[..4], "four-d27")] {
        let payload = synth_four_tu11x_d27(writes);
        let l = detect_lane("tu11x", &payload);
        let mut ip = falcgen::interp::Interp::new();
        ip.max_steps = 2_000_000;
        ip.stop_after_dma = false;
        ip.stall_reads_after = 0; // total read starvation
        ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
        ip.pc = l.pc;
        ip.sp = l.sp;
        ip.regs[0] = l.r0;
        ip.regs[1] = l.r1;
        ip.regs[3] = l.r3;
        ip.regs[9] = l.r9;
        ip.run(&booter, 0);
        assert!(ip.halted, "{label}: must halt under total read starvation");
        assert_eq!(ip.exit_reason, "exit", "{label}");
        assert_eq!(ip.pc, 0x7EC6, "{label}: clean stock exit");
        assert_eq!(fold(&ip.io_writes), writes.to_vec(), "{label}: policy writes in chain order");
        assert!(ip.io_writes.contains(&(0xD100, 0x8E18)), "{label}: 0x8e18 PRI release missing");
        assert!(ip.io_writes.contains(&(0xD100, 0x8E08)), "{label}: 0x8e08 release write missing");
        let mbox0 = ip.io_writes.iter().rev().find(|(a, _)| *a == 0x1000).map(|(_, v)| *v);
        assert_eq!(mbox0, Some(0), "{label}: 0x1CDD publishes mbox0=0");
    }
}

#[test]
#[ignore = "sim walk: ~seconds in release - run with FALCGEN_SEC_DIR"]
fn detected_tu11x_ff40_entry_reproduces_the_canary_fail() {
    // #286 comment-13 (TU117 1f83): the FF40-$r2 two-d27 round left
    // r3 = fill at the dispatch pop, so write 1's canary check failed:
    // mbox0=0x47, PLM stayed 0xffffff8f, no halt. Reconstruct that entry
    // (0xF938/0xF940 fill, V1@0xF944, A1@0xF948) and require the honest
    // detect_lane + interp to reproduce the exact field signature.
    let Some(dir) = sec_dir() else { return };
    let img = std::fs::read(dir.join("TU116_image_dbg.bin")).expect("TU116_image_dbg.bin");
    let sec = std::fs::read(dir.join("TU116_sec_plain.bin")).expect("TU116_sec_plain.bin");
    let mut booter = img[..0x100].to_vec();
    booter.extend_from_slice(&sec);
    let mut payload = synth_four_tu11x_d27(&SS_TU11X);
    let put = |p: &mut [u8], off: usize, v: u32| p[off..off + 4].copy_from_slice(&v.to_le_bytes());
    put(&mut payload, 0xF938, 0x4A7);
    put(&mut payload, 0xF940, 0x4A7);
    put(&mut payload, 0xF944, SS_TU11X[0].1);
    put(&mut payload, 0xF948, SS_TU11X[0].0);
    let l = detect_lane("tu11x", &payload);
    assert_eq!(l.r3, 0x4A7, "the FF40 r3 slot is fill");
    let mut ip = falcgen::interp::Interp::new();
    ip.max_steps = 2_000;
    ip.stop_after_dma = false;
    ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
    ip.pc = l.pc;
    ip.sp = l.sp;
    ip.regs[0] = l.r0;
    ip.regs[1] = l.r1;
    ip.regs[3] = l.r3;
    ip.regs[9] = l.r9;
    ip.run(&booter, 0);
    // `halted` is set on step-budget exhaustion too; the honest signal is
    // that the run never reached a clean exit and sits in the 0x7B9E
    // __stack_chk_fail self-loop.
    assert_eq!(ip.exit_reason, "step budget exhausted");
    assert_eq!(ip.pc, 0x7B9E, "the __stack_chk_fail self-loop");
    let mbox0 = ip.io_writes.iter().rev().find(|(a, _)| *a == 0x1000).map(|(_, v)| *v);
    assert_eq!(mbox0, Some(0x47), "the 0x7BA6 __stack_chk_fail signature");
    // Note: the interp still records the write-1 triplet before the canary
    // readback, while the #286 silicon witness read PLM=0xffffff8f (the
    // service-side drop is not modeled). The mbox0=0x47 + spin is the
    // reproducible dispatch-failure signature; the PLM readback stays the
    // field verdict.
}