//! Regression pin (2026-11-30): the gpu-unlock recipes.c Petri Krohn
//! six-write chains replayed on our interpreter against the pinned 610.x
//! assets.
//!
//! VERDICTS:
//! - ga102_v67: REAL (this build). Entry = a stock $r3-form epilogue pop
//!   at sp=0xff3c (0x1156 here; the published 0x686 does not decode in
//!   this build), write body = the stock writer re-entered mid-body at
//!   0x1110 (A/V in r0/r1, the 0x1fce shuffle skipped), tail 0x1156
//!   self-delivers the next frame's A/V at a 0x18 stride; capacity
//!   exactly 6; canary = uniformity (r3 -> 0x6140, r9 == [r3]); clean
//!   HS exit with the stock d100/d400 cleanup.
//! - tu102_v67: REAL (this build). Entry = the writer tail 0x10ff at
//!   sp=0xff38 (the entry frame: r1@+8=V, r0@+C=A, pc@+0x14=0x10b9),
//!   write body re-entered at 0x10b9 (mov $r2 $sp; contract r0=addr,
//!   r1=val, r9=canary - the body sets r3 itself and checks [sp+0x10]
//!   vs [0x6140], so r9 must carry the fill constant), tail 0x10ff,
//!   frames 0xff50+0x18k, cleanup 0x6521/0x7f27/0xccb, exit 0x7ea4.
//! - ad102_v67 (the fwmap port): the write-entry mapping 0x1110->0x257e
//!   is CORRECT (instruction-level 1:1 with the GA102 body), but the
//!   published ENTRY gadget 0x1e02 is a $r6-form popper in this build
//!   (pc@[sp+0x20]) and the walk dies 0-decoded at step 2. With the
//!   entry gadget swapped to the writer tail 0x25c4 (the GA102 pattern)
//!   the chain walks: entry sp=0xff3c, canary ptr 0x5f50, frames
//!   0xff54+0x18k, marker completion 0x7a02/0x31b5/0x771e.
//!
//! Run: FALCGEN_SEC_DIR=D:/git-repo/nv-uefi-re cargo test --release
//!   --test recipes6_probe -- --ignored --nocapture

use falcgen::interp::Interp;
use std::path::PathBuf;

fn put(p: &mut [u8], off: u32, v: u32) {
    let o = off as usize;
    p[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

fn fill(p: &mut [u8], word: u32) {
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&word.to_le_bytes());
    }
}

/// Shared six-frame slot plant: write-1 rides the entry pop (V1@-0x10,
/// A1@-0xC, the recipes slot tables), frames 1..5 carry writes 2..6 in
/// their popped r1/r0 slots (+8/+0xC).
fn plant_slots(p: &mut [u8], frame1: u32, writes: &[(u32, u32); 6]) {
    put(p, frame1 - 0x10, writes[0].1); // entry r1 = V1
    put(p, frame1 - 0xC, writes[0].0); // entry r0 = A1
    for k in 1..6usize {
        let base = frame1 + 0x18 * (k as u32 - 1);
        put(p, base + 8, writes[k].1); // r1 = V_{k+1}
        put(p, base + 0xC, writes[k].0); // r0 = A_{k+1}
    }
}

fn synth_recipes_ga102(writes: &[(u32, u32); 6]) -> Vec<u8> {
    let mut p = vec![0u8; 0xFA00];
    fill(&mut p, 0x19C);
    put(&mut p, 0x1100, 7);
    put(&mut p, 0xF93C, 0x6140); // entry r3 = canary ptr
    put(&mut p, 0xF950, 0x1110); // entry pc -> write body
    for k in 0..5u32 {
        let base = 0xF954 + 0x18 * k;
        put(&mut p, base, 0x6140);
        put(&mut p, base + 0x14, 0x1110);
    }
    put(&mut p, 0xF9CC, 0x6140); // frame 6: r3 (unused by cleanup)
    put(&mut p, 0xF9D8, 3); // frame 6: r0 = 3 for 0xd52
    put(&mut p, 0xF9E0, 0x576B); // frame 6: ret -> SE/CSB handshake
    put(&mut p, 0xF9E4, 0x84C8); // cleanup: r10 = r0 = 3, ret 0xd52
    put(&mut p, 0xF9F0, 0x0D52); // cleanup: final pass
    put(&mut p, 0xF9F4, 0x81EE); // HS clean exit
    plant_slots(&mut p, 0xF954, writes);
    p
}

fn synth_recipes_tu102(writes: &[(u32, u32); 6]) -> Vec<u8> {
    let mut p = vec![0u8; 0xFA00];
    fill(&mut p, 0x4A7);
    put(&mut p, 0x1100, 7);
    put(&mut p, 0xF938, 0x6140); // entry r3 = canary ptr
    put(&mut p, 0xF94C, 0x10B9); // entry pc -> write body
    for k in 0..5u32 {
        let base = 0xF950 + 0x18 * k;
        put(&mut p, base, 0x6140);
        put(&mut p, base + 0x14, 0x10B9);
    }
    put(&mut p, 0xF9C8, 0x6140); // frame 6: r3
    put(&mut p, 0xF9D4, 3); // frame 6: r0 = 3 for 0xccb
    put(&mut p, 0xF9DC, 0x6521); // frame 6: ret -> SE/CSB handshake
    put(&mut p, 0xF9E0, 0x7F27); // cleanup gadget
    put(&mut p, 0xF9EC, 0x0CCB); // cleanup: final pass
    put(&mut p, 0xF9F0, 0x7EA4); // HS clean handoff exit
    plant_slots(&mut p, 0xF950, writes);
    p
}

fn synth_recipes_ad102(writes: &[(u32, u32); 6]) -> Vec<u8> {
    let mut p = vec![0u8; 0xFA00];
    fill(&mut p, 0x19C);
    put(&mut p, 0x1100, 7);
    put(&mut p, 0xF93C, 0x5F50); // entry r3 = canary ptr
    put(&mut p, 0xF950, 0x257E); // entry pc -> write body
    for k in 0..5u32 {
        let base = 0xF954 + 0x18 * k;
        put(&mut p, base, 0x5F50);
        put(&mut p, base + 0x14, 0x257E);
    }
    put(&mut p, 0xF9CC, 0x5F50); // frame 6: r3
    put(&mut p, 0xF9D8, 0x67B0_0001); // frame 6: r0 = completion marker
    put(&mut p, 0xF9E0, 0x7A02); // frame 6: ret -> marker gadget
    put(&mut p, 0xF9EC, 0x31B5); // marker gadget: publish I[0x1000]
    put(&mut p, 0xF9F0, 0x771E); // HS clean exit
    plant_slots(&mut p, 0xF954, writes);
    p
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

/// The three families share the interpreter harness shape: (SEC/run file,
/// whether to splice the NS stub 0x100 in front, entry pc/sp, r9 seed).
fn run_six(
    image_file: &str,
    sec_file: Option<&str>,
    payload: Vec<u8>,
    pc: u32,
    sp: u32,
    r9: u32,
    steps: u64,
) -> Interp {
    run_six_regs(image_file, sec_file, payload, pc, sp, r9, 0, 0, steps)
}

/// Variant with r0/r1 seeded (the v3 TU102 contract replays from a
/// post-entry-pop state: the body entered with r0=A1/r1=V1 already in).
fn run_six_regs(
    image_file: &str,
    sec_file: Option<&str>,
    payload: Vec<u8>,
    pc: u32,
    sp: u32,
    r9: u32,
    r0: u32,
    r1: u32,
    steps: u64,
) -> Interp {
    let dir = PathBuf::from(std::env::var("FALCGEN_SEC_DIR").expect("FALCGEN_SEC_DIR"));
    let booter = match sec_file {
        // GA/AD: the NS stub 0x100 + the decrypted SEC segment
        Some(sec) => {
            let img = std::fs::read(dir.join(image_file)).unwrap();
            let secseg = std::fs::read(dir.join(sec)).unwrap();
            let mut b = img[..0x100].to_vec();
            b.extend_from_slice(&secseg);
            b
        }
        // TU: the decrypted run image is the whole booter
        None => std::fs::read(dir.join(image_file)).unwrap(),
    };
    let mut ip = Interp::new();
    ip.max_steps = steps;
    ip.stop_after_dma = false;
    if std::env::var("FALCGEN_TRACE").is_ok() {
        ip.trace = true;
    }
    ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
    ip.regs[0] = r0;
    ip.regs[1] = r1;
    ip.regs[3] = 0x6140; // the body's canary check dereferences [r3]
    ip.regs[9] = r9; // the stock flow leaves r9 = the canary at dispatch
    ip.pc = pc;
    ip.sp = sp;
    ip.run(&booter, 0);
    ip
}

#[test]
#[ignore = "six-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn ga102_six_write() {
    let w = [
        (0x823804u32, 0xffff_ffffu32),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
        (0x1480, 0xC0DE_0003),
        (0x1484, 0xC0DE_0004),
        (0x1480, 0xC0DE_0005),
    ];
    let ip = run_six(
        "GA102_image_dbg.bin",
        Some("GA102_sec_plain.bin"),
        synth_recipes_ga102(&w),
        0x1156,
        0xFF3C,
        0x19C,
        2_000_000,
    );
    eprintln!("  ga102 raw head: {:?}", &ip.io_writes[..ip.io_writes.len().min(14)]);
    assert_eq!(ip.exit_reason, "exit", "recipes6-ga102 must end in the clean HS exit");
    let decoded = fold(&ip.io_writes);
    assert_eq!(decoded, w.to_vec(), "recipes6-ga102: six writes in chain order");
    assert!(
        !ip.io_writes.iter().any(|&(a, v)| a == 0x1000 && v == 0x47),
        "recipes6-ga102: canary check fired"
    );
}

#[test]
#[ignore = "six-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn tu102_six_write() {
    let w = [
        (0x409650u32, 0xffff_ffffu32),
        (0x409664, 0x8888_8888),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
        (0x1480, 0xC0DE_0003),
        (0x1484, 0xC0DE_0004),
    ];
    let ip = run_six(
        "TU102_run.bin",
        None,
        synth_recipes_tu102(&w),
        0x10FF,
        0xFF38,
        0x4A7,
        2_000_000,
    );
    eprintln!(
        "recipes6-tu102: halted={} reason={} steps={} io_w={}",
        ip.halted, ip.exit_reason, ip.steps, ip.io_writes.len()
    );
    let decoded = fold(&ip.io_writes);
    eprintln!("  decoded ({}): {:?}", decoded.len(), decoded);
    assert_eq!(decoded, w.to_vec(), "recipes6-tu102: six writes in chain order");
}

#[test]
#[ignore = "six-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn ad102_six_write() {
    let w = [
        (0x1fa7ccu32, 0xffff_f0ffu32),
        (0x9a0148, 0xffff_ffff),
        (0x1fa7c4, 0xffff_ffff),
        (0x823804, 0xffff_ffff),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
    ];
    // the published entry 0x1e02 stays dead in this build ($r6 popper);
    // the derived entry = the writer tail 0x25c4 at sp=0xff3c
    let ip = run_six(
        "AD102_image_dbg.bin",
        Some("AD102_sec_plain.bin"),
        synth_recipes_ad102(&w),
        0x25C4,
        0xFF3C,
        0x19C,
        2_000_000,
    );
    eprintln!(
        "recipes6-ad102: halted={} reason={} steps={} io_w={}",
        ip.halted, ip.exit_reason, ip.steps, ip.io_writes.len()
    );
    let decoded = fold(&ip.io_writes);
    eprintln!("  decoded ({}): {:?}", decoded.len(), decoded);
    assert_eq!(decoded, w.to_vec(), "recipes6-ad102: six writes in chain order");
}

// keep the published-port death pinned: entry 0x1e02 is a $r6 popper here
#[test]
#[ignore = "six-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn ad102_published_port_stays_dead() {
    let w = [
        (0x1fa7ccu32, 0xffff_f0ffu32),
        (0x9a0148, 0xffff_ffff),
        (0x1fa7c4, 0xffff_ffff),
        (0x823804, 0xffff_ffff),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
    ];
    let ip = run_six(
        "AD102_image_dbg.bin",
        Some("AD102_sec_plain.bin"),
        synth_recipes_ad102(&w),
        0x1E02,
        0xFF3C,
        0x19C,
        100_000,
    );
    assert_eq!(ip.steps, 2, "published port: expected the step-2 geometry death");
    assert!(fold(&ip.io_writes).is_empty(), "published port: no writes may fire");
}

// ---- synth-path pins: the shipped generator's bytes must replay green
// too (the probe payloads above are hand-built reproductions; these call
// the production synth_six_* functions - the TU102 variant is the v3
// dispatch contract, fill 0x4a7 with r9 mirroring the fill at dispatch). ----

#[test]
#[ignore = "six-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn synth_six_ga102_replays_green() {
    let w = [
        (0x823804u32, 0xffff_ffffu32),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
        (0x1480, 0xC0DE_0003),
        (0x1484, 0xC0DE_0004),
        (0x1480, 0xC0DE_0005),
    ];
    let payload = falcgen::synth::synth_six_ga102(&w);
    assert_eq!(payload.len(), falcgen::synth::V67_SIZE);
    let ip = run_six("GA102_image_dbg.bin", Some("GA102_sec_plain.bin"), payload, 0x1156, 0xFF3C, 0x19C, 2_000_000);
    assert_eq!(ip.exit_reason, "exit");
    assert_eq!(fold(&ip.io_writes), w.to_vec());
}

#[test]
#[ignore = "six-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn synth_six_ga102_releases_mutex3_via_d52_readback() {
    // Fixed GA102 chain: frame 6 pivots to free DMEM 0xeca4, where a
    // 0x860 frame reads the live 0x8e18 holder via 0x0d52's 0xd03
    // helper (r5=0xff forces the 0x0da9 mismatch) and runs 0x0dae's
    // release body. All six writes land, 0x8e18 is read, both release
    // writes fire, and the chain exits cleanly at 0x81ee.
    let w = [
        (0x823804u32, 0xffff_ffffu32),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
        (0x1480, 0xC0DE_0001),
    ];
    let payload = falcgen::synth::synth_six_ga102(&w);
    let ip = run_six(
        "GA102_image_dbg.bin",
        Some("GA102_sec_plain.bin"),
        payload,
        0x1156,
        0xFF3C,
        0x19C,
        2_000_000,
    );
    assert_eq!(ip.exit_reason, "exit", "clean HS exit at 0x81ee");
    assert_eq!(fold(&ip.io_writes), w.to_vec(), "six writes, chain order");
    // 0x8e18 was read through the 0xd03 helper.
    assert!(
        ip.io_writes.contains(&(0xD100u32, 0x18E18u32)),
        "0x8e18 holder read missing"
    );
    // Release writes fired: 0x8e18 <- 0 then 0x8e08 <- T (live token,
    // 0x1 in the non-strict default model).
    for pair in [
        (0xD200u32, 0x0u32),
        (0xD100, 0x8E18),
        (0xD200, 0x1),
        (0xD100, 0x8E08),
    ] {
        assert!(
            ip.io_writes.contains(&pair),
            "mutex-3 release traffic missing {pair:?}"
        );
    }
    // Ordering: each 0xd200 value precedes its 0xd100 id submit.
    let pos = |pair: (u32, u32)| ip.io_writes.iter().position(|&p| p == pair).unwrap();
    assert!(pos((0xD200, 0)) < pos((0xD100, 0x8E18)), "0x8e18 clear ordering");
    assert!(pos((0xD200, 0x1)) < pos((0xD100, 0x8E08)), "0x8e08 return ordering");
    // Clean 0x81ee terminal marker, no canary 0x47.
    assert_eq!(
        ip.io_writes.last(),
        Some(&(0xF100, 0x70)),
        "0x81ee terminal marker"
    );
    assert!(
        !ip.io_writes.iter().any(|&(a, v)| a == 0x1000 && v == 0x47),
        "canary 0x47 must not fire"
    );
}

#[test]
#[ignore = "strict two-pass SE mutex-3 state machine - run explicitly with FALCGEN_SEC_DIR"]
fn synth_six_ga102_strict_two_pass_acquire_synth_acquire() {
    // Strict SE mutex-3 (0x8e18) across two passes without FLR/SBR:
    //   pass 1 acquires mutex 3 via 0x0ded (token T1),
    //   synth_six_ga102 releases it via the 0x0dae readback path,
    //   pass 2 acquires again via 0x0ded (fresh token T2).
    // Exercised for T1 = 1 and for a non-1 token T1 = 0x42.
    let dir = std::path::PathBuf::from(
        std::env::var("FALCGEN_SEC_DIR").expect("FALCGEN_SEC_DIR"),
    );
    let ns = std::fs::read(dir.join("GA102_image_dbg.bin")).expect("GA102_image_dbg.bin");
    let sec = std::fs::read(dir.join("GA102_sec_plain.bin")).expect("GA102_sec_plain.bin");
    let mut booter = ns[..0x100].to_vec();
    booter.extend_from_slice(&sec);

    let w = [
        (0x823804u32, 0xffff_ffffu32),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
        (0x1480, 0xC0DE_0001),
    ];
    let payload = falcgen::synth::synth_six_ga102(&w);
    let sentinel_ret: u32 = 0x81ee;

    let run_call = |ip: &mut Interp, pc: u32, r10: u32, r11: u32, max_steps: u64| {
        ip.halted = false;
        ip.exit_reason.clear();
        ip.steps = 0;
        ip.max_steps = max_steps;
        ip.sp = 0xFF00;
        ip.dmem[0x6140..0x6144].copy_from_slice(&0x19Cu32.to_le_bytes());
        ip.dmem[0xFF00..0xFF04].copy_from_slice(&sentinel_ret.to_le_bytes());
        ip.break_pc = Some(sentinel_ret);
        ip.regs[10] = r10;
        ip.regs[11] = r11;
        ip.pc = pc;
        ip.run(&booter, 0);
    };

    let run_synth = |ip: &mut Interp, payload: &[u8]| {
        ip.halted = false;
        ip.exit_reason.clear();
        ip.steps = 0;
        ip.max_steps = 2_000_000;
        ip.stop_after_dma = false;
        ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(payload);
        ip.dmem[0x6140..0x6144].copy_from_slice(&0x19Cu32.to_le_bytes());
        ip.regs[0] = 0;
        ip.regs[1] = 0;
        ip.regs[3] = 0x6140;
        ip.regs[9] = 0x19C;
        ip.pc = 0x1156;
        ip.sp = 0xFF3C;
        ip.break_pc = None;
        ip.run(&booter, 0);
    };

    for (label, first_token) in [("T=1", 1u32), ("T=0x42", 0x42u32)] {
        let mut ip = Interp::new();
        ip.se_mutex_strict = true;
        ip.se_mutex_next_id = first_token;

        // Pass 1: acquire mutex 3.
        run_call(&mut ip, 0x0ded, 3, 0xFFF7, 5_000);
        assert_eq!(ip.regs[10], 0, "{label}: pass 1 acquire must succeed");
        let t1 = ip.dmem[0xFFF7] as u32;
        assert_eq!(t1, first_token, "{label}: pass 1 token must be {first_token:#x}");
        assert!(
            ip.param_values.contains(&(0x8e18, t1)),
            "{label}: mutex 3 must be held by T1 after pass 1"
        );

        // Synth pass: must release mutex 3 via the 0x0dae readback.
        let io_start = ip.io_writes.len();
        run_synth(&mut ip, &payload);
        assert_eq!(ip.exit_reason, "exit", "{label}: synth pass must exit cleanly");
        assert_eq!(
            fold(&ip.io_writes[io_start..]),
            w.to_vec(),
            "{label}: six writes, chain order"
        );
        let synth_io = &ip.io_writes[io_start..];
        assert!(
            synth_io.contains(&(0xD100u32, 0x18E18u32)),
            "{label}: synth must read 0x8e18"
        );
        assert!(
            synth_io.contains(&(0xD200u32, 0u32)),
            "{label}: synth must clear 0x8e18"
        );
        assert!(
            synth_io.contains(&(0xD100, 0x8E18)),
            "{label}: synth must write 0x8e18"
        );
        assert!(
            synth_io.contains(&(0xD200, t1)),
            "{label}: synth must return live token T1"
        );
        assert!(
            synth_io.contains(&(0xD100, 0x8E08)),
            "{label}: synth must write 0x8e08"
        );
        let pos = |pair: (u32, u32)| synth_io.iter().position(|&p| p == pair).unwrap();
        assert!(pos((0xD200, 0)) < pos((0xD100, 0x8E18)), "{label}: 0x8e18 clear ordering");
        assert!(pos((0xD200, t1)) < pos((0xD100, 0x8E08)), "{label}: 0x8e08 return ordering");
        assert!(
            ip.param_values.contains(&(0x8e18, 0)),
            "{label}: mutex 3 must be cleared to 0 after synth"
        );
        assert!(
            ip.param_values.contains(&(0x8e08, t1)),
            "{label}: 0x8e08 must receive live token T1"
        );

        // Pass 2 (no FLR): acquire must succeed with a fresh token.
        run_call(&mut ip, 0x0ded, 3, 0xFFF7, 5_000);
        assert_eq!(
            ip.regs[10], 0,
            "{label}: pass 2 acquire must succeed after synth release (no FLR)"
        );
        let t2 = ip.dmem[0xFFF7] as u32;
        let expected_t2 = if first_token >= 0xfe { 1 } else { first_token + 1 };
        assert_eq!(t2, expected_t2, "{label}: pass 2 must acquire fresh token");
    }
}

#[test]
#[ignore = "two-pass SE mutex-3 state machine - run explicitly with FALCGEN_SEC_DIR"]
fn ga102_se_mutex3_two_pass_state_machine() {
    // Models SE mutex 3 (0x8e18) across two passes without FLR/SBR using
    // strict hardware lock-on-zero semantics in Interp:
    //   - Pass 1 acquires mutex 3 via 0x0ded (token T1 = 1).
    //   - Case A (synth_six_ga102 mismatch, r11 = 0x00100000): 0x0d52 returns
    //     0x35 and skips release -> pass 2's 0x0ded (T2 = 2) spins forever
    //     in 0x0e64..0x0e84 (fails closed on step limit).
    //   - Case B (live token propagated, r11 = T1): 0x0d52 releases 0x8e18
    //     and returns 0 -> pass 2's 0x0ded acquires with T2 = 2 cleanly.
    let dir = PathBuf::from(std::env::var("FALCGEN_SEC_DIR").expect("FALCGEN_SEC_DIR"));
    let ns = std::fs::read(dir.join("GA102_image_dbg.bin")).expect("GA102_image_dbg.bin");
    let sec = std::fs::read(dir.join("GA102_sec_plain.bin")).expect("GA102_sec_plain.bin");
    let mut booter = ns[..0x100].to_vec();
    booter.extend_from_slice(&sec);

    let sentinel_ret: u32 = 0x81ee; // break right on return from 0x0ded / 0x0d52

    let run_call = |ip: &mut Interp, pc: u32, r10: u32, r11: u32, max_steps: u64| {
        ip.halted = false;
        ip.exit_reason.clear();
        ip.steps = 0;
        ip.max_steps = max_steps;
        ip.sp = 0xFF00;
        ip.dmem[0x6140..0x6144].copy_from_slice(&0x19Cu32.to_le_bytes());
        ip.dmem[0xFF00..0xFF04].copy_from_slice(&sentinel_ret.to_le_bytes());
        ip.break_pc = Some(sentinel_ret);
        ip.regs[10] = r10;
        ip.regs[11] = r11;
        ip.pc = pc;
        ip.run(&booter, 0);
    };

    // --- Case A: mismatched token (r11 = 0x00100000) -> pass 2 fails closed ---
    let mut a = Interp::new();
    a.se_mutex_strict = true;

    run_call(&mut a, 0x0ded, 3, 0xFFF7, 5_000);
    assert_eq!(a.regs[10], 0, "Case A pass 1 acquire must succeed");
    let t1 = a.dmem[0xFFF7] as u32;
    assert_eq!(t1, 1, "Case A pass 1 token must be 1");

    run_call(&mut a, 0x0d52, 3, 0x0010_0000, 5_000);
    assert_eq!(a.regs[10], 0x35, "Case A mismatch release must return 0x35");
    assert!(
        a.param_values.contains(&(0x8e18, t1)),
        "Case A mutex 3 must remain held by T1"
    );

    run_call(&mut a, 0x0ded, 3, 0xFFF7, 5_000);
    assert_eq!(
        a.exit_reason, "step budget exhausted",
        "Case A pass 2 acquire must fail closed (spin in 0x0e64..0x0e84)"
    );

    // --- Case B: live token propagated (r11 = T1) -> pass 2 succeeds ---
    let mut b = Interp::new();
    b.se_mutex_strict = true;

    run_call(&mut b, 0x0ded, 3, 0xFFF7, 5_000);
    assert_eq!(b.regs[10], 0, "Case B pass 1 acquire must succeed");
    let t1 = b.dmem[0xFFF7] as u32;
    assert_eq!(t1, 1, "Case B pass 1 token must be 1");

    run_call(&mut b, 0x0d52, 3, t1, 5_000);
    assert_eq!(b.regs[10], 0, "Case B live-token release must return 0");
    assert!(
        b.param_values.contains(&(0x8e18, 0)),
        "Case B mutex 3 must be cleared to 0"
    );

    run_call(&mut b, 0x0ded, 3, 0xFFF7, 5_000);
    assert_eq!(b.regs[10], 0, "Case B pass 2 acquire must succeed");
    assert_eq!(b.dmem[0xFFF7], 2, "Case B pass 2 must acquire fresh token T2=2");
}

#[test]
fn synth_six_tu102_defaults_to_stackpivot() {
    // 2026-12-03: the TU102 six-write payload IS the stackpivot
    // construction - the only six-write terminal the Windows GSP accepted
    // on the TU106 bench (docs/evidence/tu106-six-stackpivot-1203/).
    // The old 0x6521 cascade (synth_six_tu102_r3) is retired; this pins
    // the default contract without needing the secure-dir assets.
    let w = [
        (0x409650u32, 0xffff_ffffu32),
        (0x409664, 0x8888_8888),
        (0x40966C, 0x8),
        (0x1FA828, 0x0),
        (0x1FA824, 0x1FFF_FE00),
        (0x1488, 0xC0DE_0001),
    ];
    let sp = falcgen::synth::synth_six_tu102_r3_stackpivot(&w);
    assert_eq!(sp.len(), falcgen::synth::V67_SIZE);
    assert_eq!(falcgen::synth::synth_six_tu102(&w), sp, "synth_six_tu102 must emit the stackpivot");
    assert_eq!(falcgen::synth::synth_six("tu102", &w), sp, "synth_six(tu102) must emit the stackpivot");
}

/// The pivot-graft variant (2026-12-02): the FF38 six-write chain with
/// frame 6 routed into the CMP50 stockflow's PROVEN terminal pair
/// (0x1CDD mailbox publish -> 0x7C43 terminal ladder) instead of the
/// 0x6521 SE/CSB cascade that spun on silicon in round #6. Interp
/// acceptance mirrors chain_replay's stock-tail shape: six writes in
/// chain order, then mbox0 = 0 (the loader's halt witness) and the
/// 0x10100 = 0x101 marker.
///
/// Terminal mapping: 0x7C43 is the stock 0x7c43..0x7d34 ladder - it
/// polls the 0x9100/0x10100 handshake, clears the register file and
/// reaches `exit` at 0x7D34 (CPUCTL HALT, exactly what the loader's
/// Turing BooterWait::Halt wants). The interpreter only stubs I/O
/// reads, so the handshake never completes there and the walk stops in
/// the ladder's self-loop (pc 0x7c43..0x7c8b); on silicon the same walk
/// proceeds to the HALT. The test therefore asserts the ladder entry,
/// not an interp `exit`.
#[test]
#[ignore = "six-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn synth_six_tu102_stocktail_replays_green() {
    let w = [
        (0x409650u32, 0xffff_ffffu32),
        (0x409664, 0x8888_8888),
        (0x40966C, 0x8),
        (0x1FA828, 0x0),
        (0x1FA824, 0x1FFF_FE00),
        (0x1488, 0xC0DE_0001),
    ];
    let payload = falcgen::synth::synth_six_tu102_r3_stocktail(&w);
    assert_eq!(payload.len(), falcgen::synth::V67_SIZE);
    // same post-entry-pop replay state as the cascade variant
    let ip = run_six_regs("TU102_run.bin", None, payload, 0x10B9, 0xFF50, 0x4A7, w[0].0, w[0].1, 2_000_000);
    assert_eq!(fold(&ip.io_writes), w.to_vec(), "six writes, chain order");
    // The stock tail owns payload 0xF9E0..0xF9FC (DMEM 0xFFE0..0xFFFC):
    // [0xFFE0] = 0x7C43 is 0x1CDD's return pc; nothing may be read above
    // DMEM top.
    assert!(
        !ip.io_writes.iter().any(|&(a, v)| a == 0x1000 && v == 0x47),
        "the 0x7ba6 canary-fail path must not fire"
    );
    let tail: Vec<(u32, u32)> = ip
        .io_writes
        .iter()
        .copied()
        .filter(|&(a, _)| a == 0x1000 || a == 0x10100)
        .collect();
    assert_eq!(
        tail,
        vec![(0x1000, 0), (0x10100, 0x101)],
        "stock terminal: mailbox 0 = 0 then the park marker"
    );
    assert!(
        (0x7C43..=0x7D34).contains(&ip.pc),
        "must enter the stock 0x7c43 terminal ladder, pc={:#x} reason={}",
        ip.pc,
        ip.exit_reason
    );
    // The ladder self-loops in the interp (stubbed I/O handshake); it must
    // not have wandered back into the booter or spun at 0x6521.
    assert_eq!(
        ip.exit_reason, "step budget exhausted",
        "interp stops inside the stock handshake loop, not elsewhere"
    );
}

/// The plain-ret hop grafted on the FF38-$r3 base (2026-12-02): frame 6
/// routes to the stock `ret` @0x802F and the planted word @0xF9E0 is
/// 0x7EA4 - the stock handoff terminal (0xCCB selector-3 PRI cleanup ->
/// 0x1CDD mailbox publish -> 0x7C43 park). This is the terminal the
/// pinned golden b0ec9029 uses (its tail enters 0x7EA4 at sp=0xFFF0,
/// [sp+0xF] = the fill high byte = 0); here the entry is sp=0xFFE4 and
/// the same [sp+0xF] byte comes from the planted 0xFFF0 word.
#[test]
#[ignore = "six-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn synth_six_tu102_hop_replays_green() {
    let w = [
        (0x409650u32, 0xffff_ffffu32),
        (0x409664, 0x8888_8888),
        (0x40966C, 0x8),
        (0x1FA828, 0x0),
        (0x1FA824, 0x1FFF_FE00),
        (0x1488, 0xC0DE_0001),
    ];
    let payload = falcgen::synth::synth_six_tu102_r3_hop(&w);
    assert_eq!(payload.len(), falcgen::synth::V67_SIZE);
    let ip = run_six_regs("TU102_run.bin", None, payload, 0x10B9, 0xFF50, 0x4A7, w[0].0, w[0].1, 2_000_000);
    eprintln!(
        "recipes6-hop: halted={} reason={} steps={} pc={:#x} sp={:#x} io_w={}",
        ip.halted, ip.exit_reason, ip.steps, ip.pc, ip.sp, ip.io_writes.len()
    );
    for (a, v) in &ip.io_writes {
        eprintln!("  io[{a:#x}] = {v:#x}");
    }
    let mut six = fold(&ip.io_writes);
    six.truncate(6);
    assert_eq!(six, w.to_vec(), "six writes, chain order");
}

#[test]
#[ignore = "six-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn synth_six_tu102_stackpivot_replays_green() {
    let w = [
        (0x409650u32, 0xffff_ffffu32),
        (0x409664, 0x8888_8888),
        (0x40966C, 0x8),
        (0x1FA828, 0x0),
        (0x1FA824, 0x1FFF_FE00),
        (0x1488, 0xC0DE_0001),
    ];
    let payload = falcgen::synth::synth_six_tu102_r3_stackpivot(&w);
    assert_eq!(payload.len(), falcgen::synth::V67_SIZE);
    let ip = run_six_regs("TU102_run.bin", None, payload, 0x10B9, 0xFF50, 0x4A7, w[0].0, w[0].1, 2_000_000);
    eprintln!(
        "recipes6-stackpivot: halted={} reason={} steps={} pc={:#x} sp={:#x} io_w={}",
        ip.halted, ip.exit_reason, ip.steps, ip.pc, ip.sp, ip.io_writes.len()
    );
    for (a, v) in &ip.io_writes {
        eprintln!("  io[{a:#x}] = {v:#x}");
    }
    // 1. The six recipe writes, in chain order (writes 1..5 in-window,
    //    write 6 through the secondary CMP50 unit).
    assert_eq!(fold(&ip.io_writes), w.to_vec(), "six writes, chain order");
    // 2. The 0xD27 PRI cleanup - the reason this variant exists.
    let service: Vec<(u32, u32)> = ip
        .io_writes
        .iter()
        .copied()
        .filter(|&(a, _)| a == 0xD200 || a == 0xD100)
        .collect();
    assert_eq!(
        service,
        vec![
            (0xD200, 0),
            (0xD100, 0x8E18),
            (0xD200, 0xC2),
            (0xD100, 0x8E08),
        ],
        "0xD27's two 0xB9C service writes (PRI cleanup)"
    );
    // 3. The proven terminal pair: mbox0 = 0, then the park marker.
    let tail: Vec<(u32, u32)> = ip
        .io_writes
        .iter()
        .copied()
        .filter(|&(a, _)| a == 0x1000 || a == 0x10100)
        .collect();
    assert_eq!(
        tail,
        vec![(0x1000, 0), (0x10100, 0x101)],
        "publisher + park terminal"
    );
    assert!(
        !ip.io_writes.iter().any(|&(a, v)| a == 0x1000 && v == 0x47),
        "the 0x7ba6 canary-fail path must not fire"
    );
    assert!(
        (0x7C43..=0x7D34).contains(&ip.pc),
        "must enter the stock 0x7c43 terminal ladder, pc={:#x} reason={}",
        ip.pc,
        ip.exit_reason
    );
    assert_eq!(
        ip.exit_reason, "step budget exhausted",
        "interp stops inside the park handshake loop"
    );
}

/// CMP 40HX full unlock (SS + Gen3) six-write payload (`--gate cmp40hx`,
/// aliases `40hx`/`cmp-gen3`): six-write stackpivot grammar. Verifies the
/// six writes in order (no SS0/SS1, no FEAT close, no FLOORSWEEP) and that
/// the D27/1CDD/7C43 terminal cleanup does not touch FEAT_PLM or any of the
/// three gates.
#[test]
#[ignore = "six-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn cmp40hx_six_write_replays_and_leaves_feat_and_gates_open() {
    let w = falcgen::synth::CMP40HX_WRITES;
    let payload = falcgen::synth::synth_cmp40hx();
    assert_eq!(payload.len(), falcgen::synth::V67_SIZE);
    let ip = run_six_regs(
        "TU102_run.bin",
        None,
        payload,
        0x10B9,
        0xFF50,
        0x4A7,
        w[0].0,
        w[0].1,
        2_000_000,
    );
    eprintln!(
        "cmp40hx-six: halted={} reason={} steps={} pc={:#x} sp={:#x} io_w={}",
        ip.halted, ip.exit_reason, ip.steps, ip.pc, ip.sp, ip.io_writes.len()
    );
    let decoded = fold(&ip.io_writes);
    assert_eq!(decoded, w.to_vec(), "six CMP writes in chain order");
    assert!(
        !decoded.iter().any(|&(a, _)| a == 0x409664 || a == 0x40966c),
        "SS0/SS1 are host-side writes in the loader selector phase"
    );
    assert!(
        !decoded.iter().any(|&(a, v)| a == 0x409650 && v == 0xffff_ff8f),
        "the FEAT stock close is host-side after the selector phase"
    );
    assert!(
        !decoded.iter().any(|&(a, _)| a == 0x210dc),
        "FLOORSWEEP_PLM is not opened in the minimal Gen3 cut"
    );
    let service: Vec<(u32, u32)> = ip
        .io_writes
        .iter()
        .copied()
        .filter(|&(a, _)| a == 0xD200 || a == 0xD100)
        .collect();
    assert_eq!(
        service,
        vec![
            (0xD200, 0),
            (0xD100, 0x8E18),
            (0xD200, 0xC2),
            (0xD100, 0x8E08),
        ],
        "0xD27 PRI cleanup"
    );
    let tail: Vec<(u32, u32)> = ip
        .io_writes
        .iter()
        .copied()
        .filter(|&(a, _)| a == 0x1000 || a == 0x10100)
        .collect();
    assert_eq!(tail, vec![(0x1000, 0), (0x10100, 0x101)]);
    let touched = [0x409650u32, 0x210e0, 0x88ab4, 0x8e1b0];
    for &(a, v) in &ip.io_writes {
        if a == 0x1C100 || a == 0x1C200 || a == 0x1C000 {
            continue;
        }
        assert!(
            !touched.contains(&a) && !touched.contains(&v),
            "terminal cleanup touched FEAT/gate: ({a:#x}, {v:#x})"
        );
    }
    assert_eq!(
        ip.exit_reason, "step budget exhausted",
        "interp stops inside the park handshake loop"
    );
}

/// Pin the six-stackpivot payload for the M3 write set (TU106 six-PLM
/// recipe). Payloads never enter git; the digest pins the layout so any
/// drift in the secondary-stack block or the frame-5 link is caught
/// without the booter fixture. Mirrors the bench artifact
/// `.tu-bench/v67-tu102-six-stackpivot-plm.bin`.
#[test]
fn six_stackpivot_m3_payload_digest_is_pinned() {
    let w = [
        (0x409650u32, 0xffff_ffffu32),
        (0x409664, 0x8888_8888),
        (0x40966C, 0x8),
        (0x1FA828, 0x0),
        (0x1FA824, 0x1FFF_FE00),
        (0x1488, 0xC0DE_0001),
    ];
    let payload = falcgen::synth::synth_six_tu102_r3_stackpivot(&w);
    assert_eq!(
        falcgen::synth::sha256_hex(&payload),
        "d662cc05926ae3133152a63bdd462053655361525894b6c0396dfb9fa9bd47e4"
    );
}

/// The 4-write paradigm on TU102 (2026-12-02): the N-stop six-grammar
/// stopped after four writes with the pinned golden b0ec9029's own stock
/// handoff terminal (0x802F plain ret -> 0x7EA4). This is the no-pivot
/// reference for the 16/40-series design: four writes, then the golden's
/// selector-3 PRI cleanup.
///
/// FIELD-RED 2026-12-02 (TU106 1f07, payload sha256 3b0efd47...): all
/// four writes landed (FEAT_PLM=0xffffffff + the three WITNESS markers)
/// but the cleanup's readback compare mismatched: mbox0=0x35 and the
/// 0xD27 release writes never ran. The golden's token prefix (which
/// releases/quiesces the held service slot) is part of that handoff;
/// the 0x7EA4 terminal alone is not transplantable. The interpreter now
/// models the held ACR/PRI slots (service ids 0x8E0C..0x8E18 read
/// nonzero until a write-type call releases them), so this replay
/// reports the field-consistent 0x35 instead of the old false-green
/// 0x1A.
#[test]
#[ignore = "four-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn synth_four_tu102_golden_stock_tail_hits_held_service() {
    let w = [
        (0x409650u32, 0xffff_ffffu32),
        (0x409664, 0x8888_8888),
        (0x40966C, 0x8),
        (0x1FA828, 0x0),
    ];
    let payload = falcgen::synth::synth_four_tu102_r3_golden(&w);
    assert_eq!(payload.len(), falcgen::synth::V67_SIZE);
    let ip = run_six_regs(
        "TU102_run.bin",
        None,
        payload,
        0x10B9,
        0xFF50,
        0x4A7,
        w[0].0,
        w[0].1,
        2_000_000,
    );
    eprintln!(
        "four-tu102: halted={} reason={} steps={} pc={:#x} sp={:#x} io_w={}",
        ip.halted, ip.exit_reason, ip.steps, ip.pc, ip.sp, ip.io_writes.len()
    );
    assert_eq!(fold(&ip.io_writes), w.to_vec(), "four writes, chain order");
    // The golden terminal's PRI cleanup reaches the selector-3 read
    // (0x8E18); the held slot answers nonzero, the compare against the
    // planted 0x00 fails, and the 0xD27 release writes (D200=0 /
    // D100=0x8E18 and D200=0xC2 / D100=0x8E08) never execute.
    let svc: Vec<(u32, u32)> = ip
        .io_writes
        .iter()
        .copied()
        .filter(|&(a, _)| a == 0xD100 || a == 0xD200 || a == 0xD400)
        .collect();
    assert_eq!(
        svc,
        vec![
            (0xD100, 0x18E18),
            (0xD400, 0x100000),
            (0xD100, 0x18E04),
            (0xD400, 0x100000),
        ],
        "selector-3 read + the 0x1BDC formatter query; no release writes"
    );
    assert!(
        !svc.contains(&(0xD200, 0x0)) && !svc.contains(&(0xD100, 0x8E18)),
        "the held selector-3 slot must NOT be released after the mismatch"
    );
    assert_eq!(
        ip.io_writes
            .iter()
            .copied()
            .filter(|&(a, _)| a == 0x1000)
            .collect::<Vec<_>>(),
        vec![(0x1000, 0x35)],
        "field-consistent mailbox publish (the 0xCCB readback mismatch)"
    );
    assert!(
        !ip.io_writes.iter().any(|&(a, v)| a == 0x1000 && v == 0x47),
        "the 0x7ba6 canary-fail path must not fire"
    );
    assert_eq!(ip.exit_reason, "exit", "the failure path exits at 0x7EE4");
}

/// The 4-write paradigm on TU116 (2026-12-02): the N-stop six-grammar
/// stopped after four writes with the TU116 stock handoff twin (the
/// six-write Cascade's 0x1F89 -> 0x7E9A terminal translated two 0x18
/// frames down). The 16-series has neither a stack-pivot carrier nor a
/// reverse jump, and this construction needs neither.
#[test]
#[ignore = "four-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn synth_four_tu11x_replays_green() {
    let w = [
        (0x409650u32, 0xffff_ffffu32),
        (0x409664, 0x8888_8888),
        (0x40966C, 0x8),
        (0x1FA828, 0x0),
    ];
    let payload = falcgen::synth::synth_four_tu11x(&w);
    assert_eq!(payload.len(), falcgen::synth::V67_SIZE);
    let ip = run_six_regs(
        "TU116_image_dbg.bin",
        Some("TU116_sec_plain.bin"),
        payload,
        0x10B9,
        0xFF50,
        0x4A7,
        w[0].0,
        w[0].1,
        2_000_000,
    );
    eprintln!(
        "four-tu11x: halted={} reason={} steps={} pc={:#x} sp={:#x} io_w={}",
        ip.halted, ip.exit_reason, ip.steps, ip.pc, ip.sp, ip.io_writes.len()
    );
    assert_eq!(fold(&ip.io_writes), w.to_vec(), "four writes, chain order");
    let svc: Vec<(u32, u32)> = ip
        .io_writes
        .iter()
        .copied()
        .filter(|&(a, _)| a == 0xD100 || a == 0xD200 || a == 0xD400)
        .collect();
    assert_eq!(
        svc,
        vec![(0xD100, 0x18E04), (0xD400, 0x100000)],
        "TU116 stock terminal cleanup"
    );
    assert_eq!(
        ip.io_writes
            .iter()
            .copied()
            .filter(|&(a, _)| a == 0x1000)
            .collect::<Vec<_>>(),
        vec![(0x1000, 1)],
        "TU116 mailbox witness"
    );
    assert!(
        !ip.io_writes.iter().any(|&(a, v)| a == 0x1000 && v == 0x47),
        "the 0x7ba6 canary-fail path must not fire"
    );
    assert_eq!(ip.exit_reason, "exit", "the TU116 stock terminal halts cleanly");
}

/// The 4-write paradigm on AD102 (2026-12-02): the N-stop six-grammar
/// stopped after four writes with the Ada stock handoff terminal
/// (0x7A02 -> 0x31B5 -> 0x771E, marker 0x67B00001). The 40-series has no
/// reverse jump and no pivot ending either; the terminal frame sits at
/// DMEM 0xFF9C (the Ada sequence starts at 0xFF54, two 0x18 frames up
/// from the TU layout) with 0x40 of headroom (the last planted word at
/// 0xFFC0; the exit sp reads 0xFFC4).
#[test]
#[ignore = "four-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn synth_four_ad102_replays_green() {
    let w = [
        (0x1FA7CCu32, 0xFFFF_F0FFu32),
        (0x9A0148, 0xFFFF_FFFF),
        (0x1FA7C4, 0xFFFF_FFFF),
        (0x823804, 0xFFFF_FFFF),
    ];
    let payload = falcgen::synth::synth_four_ad102(&w);
    assert_eq!(payload.len(), falcgen::synth::V67_SIZE);
    let ip = run_six(
        "AD102_image_dbg.bin",
        Some("AD102_sec_plain.bin"),
        payload,
        0x25C4,
        0xFF3C,
        0x19C,
        2_000_000,
    );
    eprintln!(
        "four-ad102: halted={} reason={} steps={} pc={:#x} sp={:#x} io_w={}",
        ip.halted, ip.exit_reason, ip.steps, ip.pc, ip.sp, ip.io_writes.len()
    );
    assert_eq!(fold(&ip.io_writes), w.to_vec(), "four writes, chain order");
    assert_eq!(
        ip.io_writes
            .iter()
            .copied()
            .filter(|&(a, _)| a == 0x1000)
            .collect::<Vec<_>>(),
        vec![(0x1000, 0x67B0_0001)],
        "Ada stock terminal marker publish"
    );
    assert!(
        !ip.io_writes.iter().any(|&(a, v)| a == 0x1000 && v == 0x47),
        "the canary-fail path must not fire"
    );
    assert_eq!(ip.exit_reason, "exit", "the Ada stock terminal halts cleanly");
}

/// The exact TU106 bench curl (2026-12-02): one FEAT PLM door write plus
/// three ascending WITNESS markers on the PBUS scratch block. On silicon
/// the loader's pre-FLR `POST-BOOT: WITNESS-TU10X` line read
/// 0x1480/0x1484/0x1488 = 0xc0de0001/2/3 and FEAT_PLM=0xffffffff - all
/// four writes accounted for - but the stock 0x7EA4 terminal then hit
/// the held selector-3 service slot (mbox0=0x35, D27 release skipped).
/// This test keeps the field payload identity and asserts the
/// field-consistent 0x35 end state (the write-landing half stays green;
/// the stock handoff half is red by construction).
#[test]
#[ignore = "four-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn synth_four_tu10x_bench_witness_hits_held_service() {
    let w = [
        (0x409650u32, 0xffff_ffffu32),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
        (0x1488, 0xC0DE_0003),
    ];
    let payload = falcgen::synth::synth_four_tu102_r3_golden(&w);
    assert_eq!(payload.len(), falcgen::synth::V67_SIZE);
    let ip = run_six_regs(
        "TU102_run.bin",
        None,
        payload,
        0x10B9,
        0xFF50,
        0x4A7,
        w[0].0,
        w[0].1,
        2_000_000,
    );
    eprintln!(
        "four-tu10x-witness: halted={} reason={} steps={} pc={:#x} sp={:#x} io_w={}",
        ip.halted, ip.exit_reason, ip.steps, ip.pc, ip.sp, ip.io_writes.len()
    );
    assert_eq!(fold(&ip.io_writes), w.to_vec(), "door + three markers, chain order");
    let svc: Vec<(u32, u32)> = ip
        .io_writes
        .iter()
        .copied()
        .filter(|&(a, _)| a == 0xD100 || a == 0xD200 || a == 0xD400)
        .collect();
    assert_eq!(
        svc,
        vec![
            (0xD100, 0x18E18),
            (0xD400, 0x100000),
            (0xD100, 0x18E04),
            (0xD400, 0x100000),
        ],
        "selector-3 read + the 0x1BDC formatter query; no release writes"
    );
    assert!(
        !svc.contains(&(0xD200, 0x0)) && !svc.contains(&(0xD100, 0x8E18)),
        "the held selector-3 slot must NOT be released after the mismatch"
    );
    assert_eq!(
        ip.io_writes
            .iter()
            .copied()
            .filter(|&(a, _)| a == 0x1000)
            .collect::<Vec<_>>(),
        vec![(0x1000, 0x35)],
        "field-consistent mailbox publish (the 0xCCB readback mismatch)"
    );
    assert!(
        !ip.io_writes.iter().any(|&(a, v)| a == 0x1000 && v == 0x47),
        "the 0x7ba6 canary-fail path must not fire"
    );
    assert_eq!(ip.exit_reason, "exit", "the failure path exits at 0x7EE4");
}

/// Payload digests: pin the N-stop layout for the 4-write research set
/// (door + SS0 + SS1 + WPR2_HI) on both families. Payloads never enter
/// git; the digest catches drift without the booter fixture.
#[test]
fn four_payload_digests_are_pinned() {
    let w = [
        (0x409650u32, 0xffff_ffffu32),
        (0x409664, 0x8888_8888),
        (0x40966C, 0x8),
        (0x1FA828, 0x0),
    ];
    assert_eq!(
        falcgen::synth::sha256_hex(&falcgen::synth::synth_four_tu102_r3_golden(&w)),
        "3ba1c84150b9715bd0ec14ec40df7ca83eb253623e8671425aa9c9b443774fe5"
    );
    assert_eq!(
        falcgen::synth::sha256_hex(&falcgen::synth::synth_four_tu11x(&w)),
        // 0.3.3: entry re-anchored from FF40-$r2 to the field-proven $r3
        // layout (r3@0xF938, V1@0xF940, A1@0xF944) after #286 round 2
        // falsified FF40 on TU117 silicon (mbox0=0x47 canary fail).
        "fc07f1028eb6dc6413f2bbc6edafea11d9e92e52a59f01d7e1d3d1099aff9114"
    );
    let w_ad = [
        (0x1FA7CCu32, 0xFFFF_F0FFu32),
        (0x9A0148, 0xFFFF_FFFF),
        (0x1FA7C4, 0xFFFF_FFFF),
        (0x823804, 0xFFFF_FFFF),
    ];
    assert_eq!(
        falcgen::synth::sha256_hex(&falcgen::synth::synth_four_ad102(&w_ad)),
        "bc28cf805308e0cb82ec303e384394414206894e06912f92e4d76fdf7e2b71a6"
    );
    // The TU106 bench witness curl (door + 0x1480/0x1484/0x1488 markers).
    let w_wit = [
        (0x409650u32, 0xffff_ffffu32),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
        (0x1488, 0xC0DE_0003),
    ];
    assert_eq!(
        falcgen::synth::sha256_hex(&falcgen::synth::synth_four_tu102_r3_golden(&w_wit)),
        "3b0efd477fb91e48a1d92ba028ebe17a5e53564dfd1406126ff846ee48cb3de6"
    );
}

#[test]
#[ignore = "six-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn synth_six_tu11x_replays_green() {
    // TU116: the TU102 v3 dispatch contract with the TERMINAL swapped to
    // the booter's own completion block at 0x7e62 (2026-12-03). The block
    // starts with `r10 = 3; r11 = sp+0xf; lcall 0xd66`; the lcall lowers
    // sp by 4 so D66's 0x24-byte frame fits under the DMEM top, then the
    // stock protocol runs 0x8e04/0x8e14/0x8e18/0x8e08, the 0xccb
    // selector/D27 fall-through, 0x1bdc and 0x1cdd to `exit`.
    //
    // The chain-replay lane does not run seed_full_flow, so the 0x8e04
    // secure-service table header must be seeded here (1 = one entry, the
    // same constant the full-flow lane uses); without it D66 rejects the
    // read with status 0x1a and the interp exits before the release.
    let w = [
        (0x409650u32, 0xffff_ffffu32),
        (0x409664, 0x8888_8888),
        (0x40966C, 0x8),
        (0x1FA828, 0x0),
        (0x1FA824, 0x1FFF_FE00),
        (0x1488, 0xC0DE_0001),
    ];
    let payload = falcgen::synth::synth_six_tu11x(&w);
    assert_eq!(payload.len(), falcgen::synth::V67_SIZE);
    let dir = PathBuf::from(std::env::var("FALCGEN_SEC_DIR").expect("FALCGEN_SEC_DIR"));
    let img = std::fs::read(dir.join("TU116_image_dbg.bin")).unwrap();
    let sec = std::fs::read(dir.join("TU116_sec_plain.bin")).unwrap();
    let mut booter = img[..0x100].to_vec();
    booter.extend_from_slice(&sec);
    let mut ip = Interp::new();
    ip.max_steps = 2_000_000;
    ip.stop_after_dma = false;
    ip.trace = std::env::var("FALCGEN_TRACE").is_ok();
    ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
    ip.regs[0] = w[0].0; // entry: r0 = A1 (post-entry-pop contract)
    ip.regs[1] = w[0].1; // entry: r1 = V1
    ip.regs[3] = 0x6140; // the body's canary check dereferences [r3]
    ip.regs[9] = 0x4A7; // the stock flow leaves r9 = the canary at dispatch
    ip.pc = 0x10B9;
    ip.sp = 0xFF50;
    ip.param_values.push((0x8E04, 1));
    ip.run(&booter, 0);
    eprintln!(
        "recipes6-tu11x: halted={} reason={} steps={} io_w={}",
        ip.halted, ip.exit_reason, ip.steps, ip.io_writes.len()
    );
    if std::env::var("FALCGEN_IO_DUMP").is_ok() {
        for (a, v) in &ip.io_writes {
            eprintln!("  io_w 0x{a:06x} = 0x{v:08x}");
        }
    }
    // The FF38 chain owns the first 18 raw writes (six fuse-window
    // triplets); the stock completion's service traffic follows.
    let chain_end = ip
        .io_writes
        .iter()
        .position(|(a, _)| *a == 0xD100)
        .expect("stock completion issued no service traffic");
    assert_eq!(chain_end, 18, "six triplets before the terminal");
    assert_eq!(
        fold(&ip.io_writes[..chain_end]),
        w.to_vec(),
        "recipes6-tu11x: six writes in chain order"
    );
    // The native release sequence: table header read, slot 0x8e18
    // release, and the 0x8e08 value write (the same addresses the TU102
    // pivot's D27 graft owns).
    assert!(
        ip.io_writes.contains(&(0xD100, 0x18E04)),
        "0x8e04 table-header read missing"
    );
    assert!(
        ip.io_writes.contains(&(0xD100, 0x8E18)),
        "0x8e18 PRI release missing"
    );
    assert!(
        ip.io_writes.contains(&(0xD100, 0x8E08)),
        "0x8e08 release write missing"
    );
    assert_eq!(ip.exit_reason, "exit", "reason={}", ip.exit_reason);
    // The completion's own mailbox status (the loader's TU10x verdict
    // does not gate on it: SS0/SS1 or PLM-open decide there).
    let mbox0 = ip
        .io_writes
        .iter()
        .rev()
        .find(|(a, _)| *a == 0x1000)
        .map(|(_, v)| *v)
        .expect("no mbox0 publish");
    assert_eq!(mbox0, 5, "stock completion status");
}

#[test]
#[ignore = "V67 replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn synth_ss_tu11x_d27_golden_replays_green() {
    // The standard TU11x golden (56e5addb): the field-proven `$r3` entry +
    // the WRITE-ONLY 0xD27 terminal over the four-gate write set. It replaces
    // the 0x7E62 stock-completion golden e33c2c23, whose first D66 0x8E04
    // read starved on the pre-driver read doorbell (TU117/TU116 5 s CPUCTL
    // timeout -> loader ETimeout; #286/#348), and the two-d27 EFI-green golden
    // a09fd699. The D27 terminal issues no read-type service query, so it
    // halts cleanly at 0x7EC6 under total read starvation (stall_reads_after=0).
    let w = falcgen::synth::preset_ss("tu11x").unwrap();
    assert_eq!(w.len(), 4);
    let payload = falcgen::synth::synth_four_tu11x_d27(&w);
    assert_eq!(payload.len(), falcgen::synth::V67_SIZE);
    assert_eq!(
        falcgen::synth::sha256_hex(&payload),
        "56e5addb843e5562db9fa7b6dade7b2badea08b4d03822bccabcd09c26ced9d8"
    );
    // $r3 entry at 0xF938=0x6140; N=4 terminal at s=0xF998: D27 at 0xF9AC,
    // exit at 0xF9EC.
    assert_eq!(&payload[0xF938..0xF93C], &0x6140u32.to_le_bytes());
    assert_eq!(&payload[0xF9AC..0xF9B0], &0x0D27u32.to_le_bytes());
    assert_eq!(&payload[0xF9EC..0xF9F0], &0x7EC6u32.to_le_bytes());

    let dir = PathBuf::from(std::env::var("FALCGEN_SEC_DIR").expect("FALCGEN_SEC_DIR"));
    let img = std::fs::read(dir.join("TU116_image_dbg.bin")).unwrap();
    let sec = std::fs::read(dir.join("TU116_sec_plain.bin")).unwrap();
    let mut booter = img[..0x100].to_vec();
    booter.extend_from_slice(&sec);
    let mut ip = Interp::new();
    ip.max_steps = 2_000_000;
    ip.stop_after_dma = false;
    ip.trace = std::env::var("FALCGEN_TRACE").is_ok();
    ip.stall_reads_after = 0; // total read starvation: the D27 lane must not care
    ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
    // $r3 entry, post-pop at the write body: r0 = A1, r1 = V1, r3 = 0x6140.
    ip.regs[0] = w[0].0;
    ip.regs[1] = w[0].1;
    ip.regs[3] = 0x6140;
    ip.regs[9] = 0x4A7;
    ip.pc = 0x10B9;
    ip.sp = 0xFF50;
    ip.run(&booter, 0);
    eprintln!(
        "recipes6-tu11x-ss: halted={} reason={} steps={} io_w={}",
        ip.halted, ip.exit_reason, ip.steps, ip.io_writes.len()
    );
    // Four policy writes in chain order, then the two write-only D27 submits.
    assert_eq!(fold(&ip.io_writes), w, "four policy writes in chain order");
    assert!(ip.io_writes.contains(&(0xD200, 0)), "D27 first submit value missing");
    assert!(ip.io_writes.contains(&(0xD100, 0x8E18)), "0x8e18 PRI release missing");
    assert!(ip.io_writes.contains(&(0xD200, 0xC2)), "D27 second submit value missing");
    assert!(ip.io_writes.contains(&(0xD100, 0x8E08)), "0x8e08 release write missing");
    assert!(
        !ip.io_writes.contains(&(0xD100, 0x18E04)),
        "the stock-completion 0x8e04 read must not run on the D27 lane"
    );
    assert_eq!(ip.exit_reason, "exit", "reason={}", ip.exit_reason);
    assert!(ip.halted, "D27 terminal must halt at 0x7EC6");
    let mbox0 = ip
        .io_writes
        .iter()
        .rev()
        .find(|(a, _)| *a == 0x1000)
        .map(|(_, v)| *v)
        .expect("no mbox0 publish");
    assert_eq!(mbox0, 0, "0x1CDD publishes mbox0=0");
}

#[test]
#[ignore = "six-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn synth_six_ad102_replays_green() {
    let w = [
        (0x1fa7ccu32, 0xffff_f0ffu32),
        (0x9a0148, 0xffff_ffff),
        (0x1fa7c4, 0xffff_ffff),
        (0x823804, 0xffff_ffff),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
    ];
    let payload = falcgen::synth::synth_six_ad102(&w);
    assert_eq!(payload.len(), falcgen::synth::V67_SIZE);
    let ip = run_six("AD102_image_dbg.bin", Some("AD102_sec_plain.bin"), payload, 0x25C4, 0xFF3C, 0x19C, 2_000_000);
    assert_eq!(ip.exit_reason, "exit");
    assert_eq!(fold(&ip.io_writes), w.to_vec());
}

/// MERGED candidate (2026-12-01): the v3 $r2@FF40 dispatch contract
/// (silicon-anchored by the green stockflow 10w) with the gpu-unlock
/// 3.0.0-beta plain-ret exit hop swapped in (frame 6 pc = 0x802F plain
/// ret; planted word @0xF9E0 = 0x7EA4; sp lands 0xFFE4). Seeded
/// POST-ENTRY-POP at the write body: r0/r1 carry writes[0], sp = 0xFF50
/// (the entry frame @FF40 consumed, stride 0x10), r3/r9 per the body
/// contract. PASS = six writes in chain order via the fuse-window
/// triplets + the merged hop delivering the clean HS exit.
#[test]
#[ignore = "seeded interp walk - run explicitly: cargo test --release --test recipes6_probe tu102_six_direct -- --ignored --nocapture"]
fn tu102_six_direct_walks_at_ff40() {
    let w = [
        (0x409650u32, 0xffff_ffffu32),
        (0x409664, 0x8888_8888),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
        (0x1480, 0xC0DE_0003),
        (0x1484, 0xC0DE_0004),
    ];
    let ip = run_six_regs(
        "TU102_run.bin",
        None,
        falcgen::synth::synth_six_tu102_direct(&w),
        0x10B9,
        0xFF50,
        0x4A7,
        w[0].0,
        w[0].1,
        2_000_000,
    );
    eprintln!(
        "six-direct walk: halted={} reason={} steps={} sp={:#x} io_w={}",
        ip.halted, ip.exit_reason, ip.steps, ip.sp, ip.io_writes.len()
    );
    let decoded = fold(&ip.io_writes);
    eprintln!("  decoded ({}): {:?}", decoded.len(), decoded);
    assert_eq!(decoded, w.to_vec(), "six-direct: six writes in chain order");
    assert_eq!(ip.exit_reason, "exit", "six-direct must end in the clean HS exit");
}
