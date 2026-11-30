//! Regression pin (2026-11-30): the gpu-unlock recipes.c Petri Krohn
//! six-write chains replayed on our interpreter against the SAME booter
//! build (image_size 60416 / patch_loc 0x8a10 both match our pinned
//! 610.x assets).
//!
//! VERDICTS:
//! - ga102_v67: REAL. All six writes fire in chain order through the fuse
//!   window and the walk exits CLEAN (reason=exit, stock d100/d400
//!   cleanup). Mechanism: entry = a stock \-form epilogue pop at
//!   sp=0xff3c (this build: 0x1156; the published 0x686 does not decode
//!   here - likely a different build label), write body = the stock
//!   writer re-entered mid-body at 0x1110 (args in r0=addr/r1=val, the
//!   0x1fce shuffle skipped), tail 0x1156 pops the next frame whose
//!   r1/r0 slots carry V/A - a self-delivering 0x18-stride chain, no
//!   popper/token/form gadgets. Capacity exactly 6 (frame 7 needs
//!   0x1000c > DMEM top). Canary = uniformity: r3 -> 0x6140, r9 must
//!   equal [r3] (fill-constant class).
//! - ad102_v67 (the fwmap port): BROKEN as published. Entry 0x1e02 in
//!   this build is a \-form popper (pc@[sp+0x20]); the unchanged
//!   frame layout does not fit - pc lands in a planted value word and
//!   the walk dies 0-decoded at step 2.
//!
//! Run: FALCGEN_SEC_DIR=D:/git-repo/nv-uefi-re cargo test --release
//!   --test recipes6_probe -- --ignored --nocapture

use falcgen::interp::Interp;
use std::path::PathBuf;

fn put(p: &mut [u8], off: u32, v: u32) {
    let o = off as usize;
    p[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

/// recipes.c ga102_v67 shape: fill 0x19c + the words table + the six
/// (V@+8, A@+C) slot plants derived from the entry register contract
/// (r0=address, r1=value) and the 0x1156 pop order (r3..r0).
fn synth_recipes_ga102(writes: &[(u32, u32); 6]) -> Vec<u8> {
    let mut p = vec![0u8; 0xFA00];
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&0x19Cu32.to_le_bytes());
    }
    put(&mut p, 0x1100, 7);
    put(&mut p, 0xF93C, 0x6140);
    put(&mut p, 0xF950, 0x1110);
    for k in 0..5u32 {
        let base = 0xF954 + 0x18 * k;
        put(&mut p, base, 0x6140); // frame k: r3 for the next write
        put(&mut p, base + 0x14, 0x1110); // frame k: ret -> next write
    }
    put(&mut p, 0xF9CC, 0x6140); // frame 6: r3 (unused by cleanup)
    put(&mut p, 0xF9D8, 3); // frame 6: r0 = 3 for 0xd52
    put(&mut p, 0xF9E0, 0x576B); // frame 6: ret -> SE/CSB handshake
    put(&mut p, 0xF9E4, 0x84C8); // cleanup: r10 = r0 = 3, ret 0xd52
    put(&mut p, 0xF9F0, 0x0D52); // cleanup: final pass
    put(&mut p, 0xF9F4, 0x81EE); // HS clean exit
    // slots: write-1 rides the entry pop (r1@+8 = V1, r0@+C = A1); frames
    // 1..5 carry writes 2..6 in their popped r1/r0 slots
    put(&mut p, 0xF944, writes[0].1);
    put(&mut p, 0xF948, writes[0].0);
    for k in 1..6usize {
        let base = 0xF954 + 0x18 * (k as u32 - 1);
        put(&mut p, base + 8, writes[k].1); // r1 = V_{k+1}
        put(&mut p, base + 0xC, writes[k].0); // r0 = A_{k+1}
    }
    p
}

/// recipes.c ad102_v67 shape: the fwmap-mapped gadgets (0x686->0x1e02,
/// 0x1110->0x257e, canary 0x6140->0x5f50) and the TOTORONG marker exit
/// (0x7a02 r10<-r0, 0x31b5 publish I[0x1000], 0x771e HS exit).
fn synth_recipes_ad102(writes: &[(u32, u32); 6]) -> Vec<u8> {
    let mut p = vec![0u8; 0xFA00];
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&0x19Cu32.to_le_bytes());
    }
    put(&mut p, 0x1100, 7);
    put(&mut p, 0xF93C, 0x5F50);
    put(&mut p, 0xF950, 0x257E);
    for k in 0..5u32 {
        let base = 0xF954 + 0x18 * k;
        put(&mut p, base, 0x5F50);
        put(&mut p, base + 0x14, 0x257E);
    }
    put(&mut p, 0xF9CC, 0x5F50);
    put(&mut p, 0xF9D8, 0x67B0_0001); // frame 6: r0 = completion marker
    put(&mut p, 0xF9E0, 0x7A02); // frame 6: ret -> marker gadget
    put(&mut p, 0xF9EC, 0x31B5); // marker gadget: publish I[0x1000]
    put(&mut p, 0xF9F0, 0x771E); // HS clean exit
    put(&mut p, 0xF944, writes[0].1);
    put(&mut p, 0xF948, writes[0].0);
    for k in 1..6usize {
        let base = 0xF954 + 0x18 * (k as u32 - 1);
        put(&mut p, base + 8, writes[k].1);
        put(&mut p, base + 0xC, writes[k].0);
    }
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

fn run_ga102(payload: Vec<u8>, steps: u64, pc: u32, sp: u32) -> Interp {
    let dir = PathBuf::from(std::env::var("FALCGEN_SEC_DIR").expect("FALCGEN_SEC_DIR"));
    let img = std::fs::read(dir.join("GA102_image_dbg.bin")).unwrap();
    let secseg = std::fs::read(dir.join("GA102_sec_plain.bin")).unwrap();
    let mut booter = img[..0x100].to_vec();
    booter.extend_from_slice(&secseg);
    let mut ip = Interp::new();
    ip.max_steps = steps;
    ip.stop_after_dma = false;
    ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
    // the stock booter leaves r9 = the canary value when it dispatches the
    // signature epilogue (the 0x20e3 check compares [r3] vs r9); in replay
    // the "canary" global at DMEM 0x6140 = payload offset 0x5b40 = the fill
    // word 0x19c, so seed r9 to match - self-consistent.
    ip.regs[9] = 0x19C;
    ip.pc = pc;
    ip.sp = sp;
    ip.run(&booter, 0);
    ip
}

#[test]
#[ignore]
fn ga102_six_write() {
    let w = [
        (0x823804u32, 0xffff_ffffu32),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
        (0x1480, 0xC0DE_0003),
        (0x1484, 0xC0DE_0004),
        (0x1480, 0xC0DE_0005),
    ];
    let payload = synth_recipes_ga102(&w);
    let ip = run_ga102(payload, 2_000_000, 0x1156, 0xFF3C);
    assert_eq!(ip.exit_reason, "exit", "recipes6-ga102 must end in the clean HS exit");
    let decoded = fold(&ip.io_writes);
    let want: Vec<(u32, u32)> = w.to_vec();
    assert_eq!(
        decoded, want,
        "recipes6-ga102: the six writes must decode in chain order"
    );
    // no canary-fail poison (0x811b stores 0x47 to I[0x1000])
    assert!(
        !ip.io_writes.iter().any(|&(a, v)| a == 0x1000 && v == 0x47),
        "recipes6-ga102: canary check fired"
    );
}

#[test]
#[ignore]
fn ad102_six_write_port() {
    let dir = PathBuf::from(std::env::var("FALCGEN_SEC_DIR").expect("FALCGEN_SEC_DIR"));
    let img = std::fs::read(dir.join("AD102_image_dbg.bin")).unwrap();
    let secseg = std::fs::read(dir.join("AD102_sec_plain.bin")).unwrap();
    let mut booter = img[..0x100].to_vec();
    booter.extend_from_slice(&secseg);
    let w = [
        (0x1fa7ccu32, 0xffff_f0ffu32),
        (0x9a0148, 0xffff_ffff),
        (0x1fa7c4, 0xffff_ffff),
        (0x823804, 0xffff_ffff),
        (0x1480, 0xC0DE_0001),
        (0x1484, 0xC0DE_0002),
    ];
    let payload = synth_recipes_ad102(&w);
    let mut ip = Interp::new();
    ip.max_steps = 2_000_000;
    ip.stop_after_dma = false;
    ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
    ip.pc = 0x1E02;
    ip.sp = 0xFF3C;
    ip.run(&booter, 0);
    // the published port must stay dead in this build: 0x1e02 is a
    // $r6-form popper here, so the walk dies 0-decoded within steps
    assert_eq!(ip.steps, 2, "recipes6-ad102: expected the step-2 geometry death");
    assert!(
        fold(&ip.io_writes).is_empty(),
        "recipes6-ad102: no writes may fire"
    );
}
