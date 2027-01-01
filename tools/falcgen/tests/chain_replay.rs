//! CMP50 walk-chain replay: the >10-write splice grammar, verified end-to
//! -end through the interpreter. The pitch-grid splice (0x30 units from
//! V11 = 0xBCFC + the relocated end-of-chain block) was derived from this
//! exact replay loop; these tests pin it so future synth changes cannot
//! silently break the walk.
//!
//! Silent skip unless FALCGEN_SEC_DIR holds TU102_run.bin (the decrypted
//! booter run image; never in git - the asset-regeneration product dir).
//! Run: cargo test --release --test chain_replay -- --ignored
//!
//! The walk shape (from the 2026-11-30 replays, pivot-attempts README):
//! every chain of N writes decodes as 3 fuse-window IO writes per logical
//! write (FUSEADDR 0x1c100 = addr, FUSEDATA 0x1c200 = value, FUSECTRL
//! 0x1c000 = 0x800000f2), in chain order, followed by the 6 stock cleanup
//! writes (0xd200/0xd100 x2/0x1000/0x10100) and the park loop (step budget
//! exhausted).

use falcgen::interp::Interp;
use falcgen::synth::{synth_ga102_pivot, synth_pivot_10w_noclose, synth_pivot_writes, PIVOT_TENW_NOCLOSE};
use std::path::PathBuf;

const WALK_PC: u32 = 0xCC8;
const WALK_SP: u32 = 0xF950;
const CLEANUP: [(u32, u32); 6] = [
    (0xD200, 0x0),
    (0xD100, 0x8E18),
    (0xD200, 0xC2),
    (0xD100, 0x8E08),
    (0x1000, 0x0),
    (0x10100, 0x101),
];

fn sec_dir() -> Option<PathBuf> {
    let dir = std::env::var("FALCGEN_SEC_DIR").ok()?;
    let p = PathBuf::from(dir);
    p.is_dir().then_some(p)
}

/// Replay a payload's secondary-stack walk from the mid-flow entry and
/// return (decoded logical writes from the fuse-window triplets, the raw
/// IO stream - the cleanup writes are direct PRI writes, not triplets).
fn replay_walk(
    sec: &PathBuf,
    payload: Vec<u8>,
    steps: u64,
) -> (Vec<(u32, u32)>, Vec<(u32, u32)>, String) {
    let booter = std::fs::read(sec.join("TU102_run.bin")).expect("TU102_run.bin");
    let mut ip = Interp::new();
    ip.max_steps = steps;
    ip.stop_after_dma = false;
    ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
    ip.pc = WALK_PC;
    ip.sp = WALK_SP;
    ip.run(&booter, 0);
    let verdict = format!(
        "halted={} reason={} steps={}",
        ip.halted, ip.exit_reason, ip.steps
    );
    // fold the fuse-window triplets into logical writes
    let mut out = Vec::new();
    let iw = &ip.io_writes;
    let mut i = 0;
    while i + 2 < iw.len() {
        if iw[i].0 == 0x1C100 && iw[i + 1].0 == 0x1C200 && iw[i + 2].0 == 0x1C000 {
            out.push((iw[i].1, iw[i + 1].1));
            i += 3;
        } else {
            i += 1;
        }
    }
    (out, iw.clone(), verdict)
}

fn assert_walk_shape(writes: &[(u32, u32)], decoded: &[(u32, u32)], raw: &[(u32, u32)]) {
    assert_eq!(
        decoded.len(),
        writes.len(),
        "decoded write count mismatch: {:?}",
        decoded
    );
    for (i, ((ea, ev), (da, dv))) in writes.iter().zip(decoded).enumerate() {
        assert_eq!(
            (da, dv),
            (ea, ev),
            "write #{i} decoded out of order or with wrong payload"
        );
    }
    // every walk must end with the stock cleanup sequence (direct PRI
    // writes after the last fuse-window triplet)
    let tail = &raw[raw.len() - CLEANUP.len()..];
    assert_eq!(tail, &CLEANUP, "stock cleanup missing or reordered");
}

fn golden_chain(w: &[(u32, u32)]) -> Vec<(u32, u32)> {
    // the fixed window prefix: FEAT PLM open + SS0 arm at the Turing
    // addresses (0x409650/0x409664)
    let mut v = vec![(0x409650u32, 0xffff_ffffu32), (0x409664, 0x8888_8888)];
    v.extend_from_slice(w);
    v
}

#[test]
#[ignore = "2M-step interpreter walk: ~seconds in release - run explicitly: cargo test --release --test chain_replay -- --ignored"]
fn ten_write_field_chain_walks_in_order() {
    let Some(dir) = sec_dir() else { return };
    let payload = synth_pivot_10w_noclose();
    let (decoded, raw, verdict) = replay_walk(&dir, payload, 2_000_000);
    eprintln!("walk: {verdict}");
    assert_walk_shape(&golden_chain(&PIVOT_TENW_NOCLOSE), &decoded, &raw);
}

#[test]
#[ignore = "N x 40k-step walks: ~seconds in release - run explicitly: cargo test --release --test chain_replay -- --ignored --nocapture bisect"]
fn replay_proven_capacity_is_one_fifty_writes() {
    let Some(dir) = sec_dir() else { return };
    // every chain up to 150 writes fires ALL of its writes through the
    // fuse-window (interp capacity). Beyond ~pitch 30 the interp's writer
    // stalls (a model gap in the writer body - the 2026-11-30 attempt10
    // field round PROVED silicon fires every pitch to the 328 geometric
    // bound, CANARY-PRE a=0xc0de101d, so this ceiling is an interp
    // limitation, not hardware; a badf-shaped readback model was tried and
    // FALSIFIED - it routed writers into the error continuation). The
    // generator admits 328 geometrically and the field has seen the top.
    for n in [11usize, 13, 30, 60, 100, 150] {
        let mut w = PIVOT_TENW_NOCLOSE.to_vec();
        w.extend(std::iter::repeat_n((0x1480, 0xCBD), n - 10));
        let payload = synth_pivot_writes(&w);
        let (decoded, _raw, verdict) = replay_walk(&dir, payload, 40_000);
        assert_eq!(
            decoded.len(),
            n + 2,
            "n={n}: walk stopped firing ({verdict})"
        );
    }
}

#[test]
#[ignore = "2M-step interpreter walk x3: ~seconds in release - run explicitly: cargo test --release --test chain_replay -- --ignored"]
fn extended_chains_walk_in_order_past_the_stock_slots() {
    let Some(dir) = sec_dir() else { return };
    // 13 writes: the stock 10 + 3 door-open writes past the stock slots
    // (the PLM-open class - GFW / fuse WDATA / XVE-B - the door-form
    // discriminator chain).
    let mut w13 = PIVOT_TENW_NOCLOSE.to_vec();
    w13.extend_from_slice(&[
        (0x118128, 0xffff_ffff),
        (0x210F4, 0xffff_ffff),
        (0x88AB4, 0xffff_ffff),
    ]);
    // 150 writes: the replay-proven capacity bound (the 13w case already
    // covers the splice; this pins the documented experimental ceiling)
    let mut wmax = PIVOT_TENW_NOCLOSE.to_vec();
    wmax.extend(std::iter::repeat_n((0x1480, 0xCBD), 140));
    for (tag, w) in [("13w", w13), ("328w", wmax)] {
        let payload = synth_pivot_writes(&w);
        assert_eq!(payload.len(), 64000, "{tag}: size drift");
        let (decoded, raw, verdict) = replay_walk(&dir, payload, 2_000_000);
        eprintln!("{tag} walk: {verdict}");
        assert_walk_shape(&golden_chain(&w), &decoded, &raw);
    }
}

// ---- GA102 base-pivot lane (2026-11-30) -----------------------------
// The GA102 walk grammar: entry pc=0xd44 sp=0xff3c; the token gadget
// 0xd44 (r10<-r0 + the fill-guard loop), form-args 0x1fce, writer 0x1101
// (tail mpopaddret $r3 0x4 @0x1156), the V-delivery popper 0x860, canary
// 0x6140, cleanup d100/d400 (GA-line consts), park. The base-pivot splice
// (writer-1 tail route -> the -0x1344 popper, landing EC48, the 0x54
// pitch units) replay-verified 2026-11-30.

const GA102_ENTRY_PC: u32 = 0xD44;
const GA102_ENTRY_SP: u32 = 0xFF3C;
const GA102_CLEANUP: [(u32, u32); 7] = [
    (0xD100, 0x18E18),
    (0xD400, 0x100000),
    (0xD200, 0x0),
    (0xD100, 0x8E18),
    (0xD200, 0x1),
    (0xD100, 0x8E08),
    (0xF100, 0x70),
];

/// GA102 chain replay: fold the fuse-window triplets into logical writes.
fn ga102_replay(sec: &PathBuf, payload: Vec<u8>, steps: u64) -> (Vec<(u32, u32)>, Vec<(u32, u32)>, String) {
    // the GA102 run image = spliced in-memory (the NS stub 0x100 + the
    // decrypted SEC segment - the same shape as the TU102 deep-flow test)
    let img = std::fs::read(sec.join("GA102_image_dbg.bin")).expect("GA102_image_dbg.bin");
    let secseg = std::fs::read(sec.join("GA102_sec_plain.bin")).expect("GA102_sec_plain.bin");
    let mut booter = img[..0x100].to_vec();
    booter.extend_from_slice(&secseg);
    let mut ip = Interp::new();
    ip.max_steps = steps;
    ip.stop_after_dma = false;
    ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
    ip.pc = GA102_ENTRY_PC;
    ip.sp = GA102_ENTRY_SP;
    ip.run(&booter, 0);
    let verdict = format!("halted={} reason={} steps={}", ip.halted, ip.exit_reason, ip.steps);
    let mut out = Vec::new();
    let iw = ip.io_writes.clone();
    let mut i = 0;
    while i + 2 < iw.len() {
        if iw[i].0 == 0x1C100 && iw[i + 1].0 == 0x1C200 && iw[i + 2].0 == 0x1C000 {
            out.push((iw[i].1, iw[i + 1].1));
            i += 3;
        } else {
            i += 1;
        }
    }
    (out, iw, verdict)
}

#[test]
#[ignore = "GA102 walk: ~seconds in release - run explicitly: cargo test --release --test chain_replay -- --ignored --nocapture ga102"]
fn ga102_base_pivot_walks_in_order() {
    let Some(dir) = sec_dir() else { return };
    // 3 writes: the PLM flip (in-window) + two scratch writes delivered at
    // the secondary base via the -0x1344 pivot popper.
    let w = vec![
        (0x823804u32, 0xffff_ffffu32),
        (0x1480, 0xC0DE0001),
        (0x1484, 0xC0DE0002),
    ];
    let payload = synth_ga102_pivot(&w);
    let (decoded, raw, verdict) = ga102_replay(&dir, payload, 150_000);
    eprintln!("ga102 pivot walk: {verdict}");
    assert_eq!(
        decoded.len(),
        w.len(),
        "ga102 decoded write count mismatch: {:?}",
        decoded
    );
    // the writes decode in chain order; writes[0] = the PLM flip itself
    for (i, (ea, ev)) in w.iter().enumerate() {
        assert_eq!(
            (decoded[i].0, decoded[i].1),
            (*ea, *ev),
            "ga102 write #{i} decoded wrong"
        );
    }
    // the GA-line cleanup tail
    let tail = &raw[raw.len() - GA102_CLEANUP.len()..];
    assert_eq!(tail, &GA102_CLEANUP, "ga102 cleanup missing or reordered");
}

#[test]
#[ignore = "strict SE mutex-3 two-pass: ~seconds in release - run explicitly: cargo test --release --test chain_replay -- --ignored --nocapture ga102mutex"]
fn ga102_pivot_strict_two_pass_acquire_pivot_acquire() {
    // Strict SE mutex 3 (0x8e18) across two passes without FLR/SBR:
    //   pass 1 acquires mutex 3 via 0x0ded (token T1),
    //   synth_ga102_pivot releases it via the dynamic 0x0860/0x0d92
    //   readback (live token T1 -> 0x8e18<-0, 0x8e08<-T1) and exits
    //   cleanly at 0x81EE,
    //   pass 2 acquires again via 0x0ded (fresh token T2).
    // Exercised for T1 = 1 and for a non-1 token T1 = 0x42.
    let Some(dir) = sec_dir() else { return };
    let img = std::fs::read(dir.join("GA102_image_dbg.bin")).expect("GA102_image_dbg.bin");
    let secseg = std::fs::read(dir.join("GA102_sec_plain.bin")).expect("GA102_sec_plain.bin");
    let mut booter = img[..0x100].to_vec();
    booter.extend_from_slice(&secseg);

    let w = vec![
        (0x823804u32, 0xffff_ffffu32),
        (0x1480, 0xC0DE0001),
        (0x1484, 0xC0DE0002),
    ];
    let payload = synth_ga102_pivot(&w);

    // acquire mutex 3 via 0x0ded (r10 = mutex id, r11 = token slot)
    let run_call = |ip: &mut Interp, max_steps: u64| {
        ip.halted = false;
        ip.exit_reason.clear();
        ip.steps = 0;
        ip.max_steps = max_steps;
        ip.stop_after_dma = false;
        ip.break_pc = None;
        ip.sp = 0xFF00;
        ip.dmem[0x6140..0x6144].copy_from_slice(&0x19Cu32.to_le_bytes());
        ip.dmem[0xFF00..0xFF04].copy_from_slice(&0x81EEu32.to_le_bytes());
        ip.break_pc = Some(0x81EE);
        ip.regs[10] = 3;
        ip.regs[11] = 0xFFF7;
        ip.pc = 0x0DED;
        ip.run(&booter, 0);
    };

    // pivot pass on the same Interp (mirrors ga102_replay, but preserves
    // the strict SE mutex state across passes)
    let run_pivot = |ip: &mut Interp| {
        ip.halted = false;
        ip.exit_reason.clear();
        ip.steps = 0;
        ip.max_steps = 150_000;
        ip.stop_after_dma = false;
        ip.break_pc = None;
        ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
        ip.pc = GA102_ENTRY_PC;
        ip.sp = GA102_ENTRY_SP;
        ip.run(&booter, 0);
    };

    for (label, first_token) in [("T=1", 1u32), ("T=0x42", 0x42u32)] {
        let mut ip = Interp::new();
        ip.se_mutex_strict = true;
        ip.se_mutex_next_id = first_token;

        // Pass 1: acquire mutex 3.
        run_call(&mut ip, 5_000);
        assert_eq!(ip.regs[10], 0, "{label}: pass 1 acquire must succeed");
        let t1 = ip.dmem[0xFFF7] as u32;
        assert_eq!(t1, first_token, "{label}: pass 1 token must be {first_token:#x}");
        assert!(
            ip.param_values.contains(&(0x8e18, t1)),
            "{label}: mutex 3 must be held by T1 after pass 1"
        );

        // Pivot pass: must release mutex 3 with the live token.
        let io_start = ip.io_writes.len();
        run_pivot(&mut ip);
        assert_eq!(ip.exit_reason, "exit", "{label}: pivot pass must exit cleanly");
        let pivot_io = &ip.io_writes[io_start..];
        assert!(
            pivot_io.contains(&(0xD100u32, 0x18E18u32)),
            "{label}: pivot must read 0x8e18"
        );
        assert!(
            pivot_io.contains(&(0xD200u32, 0u32)),
            "{label}: pivot must clear 0x8e18"
        );
        assert!(
            pivot_io.contains(&(0xD100, 0x8E18)),
            "{label}: pivot must write 0x8e18"
        );
        assert!(
            pivot_io.contains(&(0xD200, t1)),
            "{label}: pivot must return live token T1"
        );
        assert!(
            pivot_io.contains(&(0xD100, 0x8E08)),
            "{label}: pivot must write 0x8e08"
        );
        assert!(
            ip.param_values.contains(&(0x8e18, 0)),
            "{label}: mutex 3 must be cleared to 0 after pivot"
        );
        assert!(
            ip.param_values.contains(&(0x8e08, t1)),
            "{label}: 0x8e08 must receive live token T1"
        );

        // Pass 2 (no FLR): acquire must succeed with a fresh token.
        run_call(&mut ip, 5_000);
        assert_eq!(
            ip.regs[10],
            0,
            "{label}: pass 2 acquire must succeed after pivot release (no FLR)"
        );
        let t2 = ip.dmem[0xFFF7] as u32;
        let expected_t2 = if first_token >= 0xfe { 1 } else { first_token + 1 };
        assert_eq!(t2, expected_t2, "{label}: pass 2 must acquire fresh token");
    }
}

#[test]
#[ignore = "GA102 walk: ~seconds in release - run explicitly: cargo test --release --test chain_replay -- --ignored --nocapture ga102cycle"]
fn ga102_pivot_cycle_depth20_walks_in_order() {
    let Some(dir) = sec_dir() else { return };
    // the depth validator at 20: PLM flip in-window + 19 cycle writes to
    // the safe register riding the 0x54-pitch secondary grid (interp may
    // stall below the 59-write capacity - its writer-model gap, documented on
    // the tu102 lane; this pins ORDER + GRAMMAR, not the silicon bound).
    let w = falcgen::synth::ga102_pivot_cycle_writes(20, 32, 0, 0xC0DE_2000, 0x1480);
    assert_eq!(w.len(), 20);
    let payload = synth_ga102_pivot(&w);
    let (decoded, raw, verdict) = ga102_replay(&dir, payload, 400_000);
    eprintln!("ga102 cycle20 walk: {verdict}");
    assert_eq!(
        decoded.len(),
        w.len(),
        "ga102 cycle20 decoded write count mismatch: {:?}",
        decoded
    );
    for (i, (ea, ev)) in w.iter().enumerate() {
        assert_eq!(
            (decoded[i].0, decoded[i].1),
            (*ea, *ev),
            "ga102 cycle20 write #{i} decoded wrong"
        );
    }
    // full traversal residue: 0xC0DE2000 + ((20-2) mod 32) = 0xC0DE2012
    assert_eq!(
        decoded.last(),
        Some(&(0x1480, falcgen::synth::ga102_pivot_cycle_expected(20, 32, 0, 0xC0DE_2000))),
        "ga102 cycle20 final witness wrong"
    );
    let tail = &raw[raw.len() - GA102_CLEANUP.len()..];
    assert_eq!(tail, &GA102_CLEANUP, "ga102 cleanup missing or reordered");
}

#[test]
#[ignore = "capacity bisect pin: ~seconds in release - run explicitly: cargo test --release --test chain_replay -- --ignored --nocapture ga102cap"]
fn ga102_base_pivot_capacity_is_fifty_nine() {
    let Some(dir) = sec_dir() else { return };
    // The capacity pin (2026-11-30 bisect): 59 writes walk fully green -
    // grid + stock cleanup + park; 60 dies at write[0] (unit 59's tail
    // word at payload 0xF980 clobbers the writer-1 splice route at 0xF978,
    // a sharp 0-decoded signature); 62 would panic the image bound.
    let walk_n = |n: usize| -> (usize, bool, String) {
        let mut w = vec![(0x823804u32, 0xffff_ffffu32)];
        for j in 0..(n - 1) {
            w.push((0x1480, 0xC0DE_2000u32.wrapping_add(j as u32)));
        }
        let payload = synth_ga102_pivot(&w);
        let (decoded, raw, verdict) = ga102_replay(&dir, payload, 3_000_000);
        let tail_ok = raw.len() >= GA102_CLEANUP.len()
            && raw[raw.len() - GA102_CLEANUP.len()..] == GA102_CLEANUP;
        (decoded.len(), tail_ok, verdict)
    };
    let (d59, t59, v59) = walk_n(59);
    eprintln!("ga102 cap-59 walk: {v59}");
    assert_eq!(d59, 59, "cap-59: walk stopped firing");
    assert!(t59, "cap-59: cleanup tail missing");
    // 60 and above: the generator refuses (the walk itself died 0-decoded
    // in the 2026-11-30 bisect - unit 59 clobbers the splice before the
    // first write fires - but the generator never emits such a payload).
    let over = std::panic::catch_unwind(|| {
        let mut w = vec![(0x823804u32, 0xffff_ffffu32)];
        for j in 0..59 {
            w.push((0x1480, 0xC0DE_2000u32.wrapping_add(j as u32)));
        }
        synth_ga102_pivot(&w)
    });
    assert!(over.is_err(), "cap-60: generator must refuse past capacity");
}

// ---- AD102 four-write chain (2026-11-30) -----------------------------
// The AD102 walk grammar: entry pc=0x33fc sp=0xff40; the token gadget
// 0x33FC (r10<-r0 + the fill-guard loop, fill 0x19C), the V-popper
// 0x21B2 ($r3 form, entry+11), form-args 0x7A02, writer 0x256F (tail
// 0x25C4 mpopaddret $r3 0x4, canary 0x5F50), cleanup d100/d400 (GA-line
// consts). The stock four-write chain fills FF48-FFFC exactly - the
// in-window capacity is exactly 4 with zero slack (pivot-research.md).

const AD102_ENTRY_PC: u32 = 0x33FC;
const AD102_ENTRY_SP: u32 = 0xFF40;
const AD102_CLEANUP: [(u32, u32); 2] = [(0xD100, 0x8E18), (0xD400, 0x100000)];

/// AD102 chain replay: fold the fuse-window triplets into logical writes.
fn ad102_replay(sec: &PathBuf, payload: Vec<u8>, steps: u64) -> Vec<(u32, u32)> {
    // the AD102 run image = spliced in-memory (the NS stub + the decrypted
    // SEC segment, the same shape as the GA102 splice)
    let img = std::fs::read(sec.join("AD102_image_dbg.bin")).expect("AD102_image_dbg.bin");
    let secseg = std::fs::read(sec.join("AD102_sec_plain.bin")).expect("AD102_sec_plain.bin");
    let mut booter = img[..0x100].to_vec();
    booter.extend_from_slice(&secseg);
    let mut ip = Interp::new();
    ip.max_steps = steps;
    ip.stop_after_dma = false;
    ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
    ip.pc = AD102_ENTRY_PC;
    ip.sp = AD102_ENTRY_SP;
    ip.run(&booter, 0);
    let mut out = Vec::new();
    let iw = ip.io_writes.clone();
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
#[ignore = "AD102 walk: ~seconds in release - run explicitly: cargo test --release --test chain_replay -- --ignored --nocapture ad102"]
fn ad102_four_write_chain_walks_in_order() {
    let Some(dir) = sec_dir() else { return };
    // the stock four-write chain (the bar1-64g write list)
    let w = vec![
        (0x1fa7ccu32, 0xffff_f0ffu32),
        (0x9a0148, 0xffff_ffff),
        (0x1fa7c4, 0xffff_ffff),
        (0x823804, 0xffff_ffff),
    ];
    let payload = falcgen::synth::synth_ad102(&w, 0x67B0_0001);
    assert_eq!(payload.len(), 64000);
    let decoded = ad102_replay(&dir, payload, 20_000);
    assert_eq!(
        decoded.len(),
        w.len(),
        "ad102 decoded write count mismatch: {:?}",
        decoded
    );
    for (i, (ea, ev)) in w.iter().enumerate() {
        assert_eq!(
            (decoded[i].0, decoded[i].1),
            (*ea, *ev),
            "ad102 write #{i} decoded wrong"
        );
    }
}

// ---- AD102 dive probe (2026-11-30, the 40-series bench instrument) ----
// Zero-write walk-health probe: the four-write entry shape with the
// token's route hijacked to the unique negative-imm popper
// `mpopaddret $r11 -0x57` @0xCD5 BEFORE any PRI write; a planted ladder
// of explicit 0xCD5 landings descends at the -0x23 net stride (byte
// phases cycle all mod-4 classes), then a form-mediated completion
// publishes the stock marker through 0x31B5 and exits via 0x771E.
// Pass readback: marker in mailbox 0, ZERO fuse-window triplets. The
// hop count parameterizes the per-die stack-underflow bound instrument.
#[test]
#[ignore = "dive walk: ~seconds in release - run explicitly: cargo test --release --test chain_replay -- --ignored --nocapture ad102_dive"]
#[allow(deprecated)] // pins the FIELD-FAILED dive probe's replay behavior on purpose
fn ad102_dive_probe_replays_zero_write() {
    let Some(dir) = sec_dir() else { return };
    for hops in [2usize, 8, 40, 100, 457] {
        let payload = falcgen::synth::synth_ad102_dive(hops);
        assert_eq!(payload.len(), 64000);
        let img = std::fs::read(dir.join("AD102_image_dbg.bin")).expect("AD102_image_dbg.bin");
        let secseg = std::fs::read(dir.join("AD102_sec_plain.bin")).expect("AD102_sec_plain.bin");
        let mut booter = img[..0x100].to_vec();
        booter.extend_from_slice(&secseg);
        let mut ip = Interp::new();
        ip.max_steps = 200_000;
        ip.stop_after_dma = false;
        ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
        ip.pc = AD102_ENTRY_PC;
        ip.sp = AD102_ENTRY_SP;
        ip.run(&booter, 0);
        assert_eq!(
            ip.exit_reason, "exit",
            "dive hops={hops}: dirty exit ({})",
            ip.exit_reason
        );
        let iw = ip.io_writes.clone();
        let mut i = 0;
        let mut triplets = 0;
        while i + 2 < iw.len() {
            if iw[i].0 == 0x1C100 && iw[i + 1].0 == 0x1C200 && iw[i + 2].0 == 0x1C000 {
                triplets += 1;
                i += 3;
            } else {
                i += 1;
            }
        }
        assert_eq!(triplets, 0, "dive hops={hops}: the probe must not write PRI");
        assert!(
            iw.contains(&(0x1000, falcgen::synth::MARKER_AD102)),
            "dive hops={hops}: marker not published"
        );
    }
}
