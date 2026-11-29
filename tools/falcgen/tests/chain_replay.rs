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
use falcgen::synth::{synth_cmp50_10w_noclose, synth_cmp50_writes, CMP50_TENW_NOCLOSE};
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
    let payload = synth_cmp50_10w_noclose();
    let (decoded, raw, verdict) = replay_walk(&dir, payload, 2_000_000);
    eprintln!("walk: {verdict}");
    assert_walk_shape(&golden_chain(&CMP50_TENW_NOCLOSE), &decoded, &raw);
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
        let mut w = CMP50_TENW_NOCLOSE.to_vec();
        w.extend(std::iter::repeat_n((0x1480, 0xCBD), n - 10));
        let payload = synth_cmp50_writes(&w);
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
    let mut w13 = CMP50_TENW_NOCLOSE.to_vec();
    w13.extend_from_slice(&[
        (0x118128, 0xffff_ffff),
        (0x210F4, 0xffff_ffff),
        (0x88AB4, 0xffff_ffff),
    ]);
    // 150 writes: the replay-proven capacity bound (the 13w case already
    // covers the splice; this pins the documented experimental ceiling)
    let mut wmax = CMP50_TENW_NOCLOSE.to_vec();
    wmax.extend(std::iter::repeat_n((0x1480, 0xCBD), 140));
    for (tag, w) in [("13w", w13), ("328w", wmax)] {
        let payload = synth_cmp50_writes(&w);
        assert_eq!(payload.len(), 64000, "{tag}: size drift");
        let (decoded, raw, verdict) = replay_walk(&dir, payload, 2_000_000);
        eprintln!("{tag} walk: {verdict}");
        assert_walk_shape(&golden_chain(&w), &decoded, &raw);
    }
}
