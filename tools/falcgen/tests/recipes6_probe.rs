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
fn synth_six_tu102_replays_green() {
    let w = [
        (0x409650u32, 0xffff_ffffu32),
        (0x409664, 0x8888_8888),
        (0x40966C, 0x8),
        (0x1FA828, 0x0),
        (0x1FA824, 0x1FFF_FE00),
        (0x1488, 0xC0DE_0001),
    ];
    let payload = falcgen::synth::synth_six_tu102(&w);
    assert_eq!(payload.len(), falcgen::synth::V67_SIZE);
    // v3 contract replay: post-entry-pop state - the body entered with
    // r0=A1/r1=V1, sp at frame 1 (0xff50), r9 = the fill constant 0x4a7
    let ip = run_six_regs("TU102_run.bin", None, payload, 0x10B9, 0xFF50, 0x4A7, w[0].0, w[0].1, 2_000_000);
    assert_eq!(ip.exit_reason, "exit", "reason={}", ip.exit_reason);
    assert_eq!(fold(&ip.io_writes), w.to_vec());
}

#[test]
#[ignore = "six-write replay: ~seconds in release - run explicitly with FALCGEN_SEC_DIR"]
fn synth_six_tu11x_replays_green() {
    // TU116: the TU102 v3 dispatch contract with the exit twin 0x7e9a
    // (cleanup argument read from the planted stack word [sp+8]=3).
    // The booter image = TU116_image_dbg[..0x100] + TU116_sec_plain.bin
    // (the same splice recipe byte-verified on TU102: run == img[:0x100]+sec).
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
        "recipes6-tu11x: halted={} reason={} steps={} io_w={}",
        ip.halted, ip.exit_reason, ip.steps, ip.io_writes.len()
    );
    assert_eq!(ip.exit_reason, "exit", "reason={}", ip.exit_reason);
    assert_eq!(fold(&ip.io_writes), w.to_vec(), "recipes6-tu11x: six writes in chain order");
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
