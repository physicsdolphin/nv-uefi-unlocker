//! Interp full-flow regression against the decrypted TU102 plaintext —
//! the first execution-path test for the interpreter (everything before
//! 2026-11-30 tested decode/synth/oracle only, which is why the xbit /
//! $flags / PTIMER / XDMA-meta bugs survived three GA-era rounds).
//!
//! Silent skip unless FALCGEN_SEC_DIR holds the asset-regeneration
//! products (never in git):
//!   TU102_image_dbg.bin   the raw IMAGE_DBG inflate (NS prefix source)
//!   TU102_sec_plain.bin   the decrypted SEC segment
//! The combined run image is spliced in-memory: image[..0x100] (NS stub)
//! + plaintext (SEC entry at VA 0x100). The payload is synthesized via
//! the pinned tu102 preset — byte-identity is goldens.rs's job; here it
//! is just the DMA input.
//!
//! Assertions pin the deep-flow envelope (2026-11-30 state):
//! 1. the run passes meta validation (the pre-fix flow died at 55k steps
//!    with mailbox code 0x89) and reaches the expected-values stage —
//!    >1M steps;
//! 2. the final mailbox status write (I[0x1000]) is 1 — the known
//!    boundary (secure-service responses are constants; the real service
//!    returns meta-derived values). Advancing the model changes this pin
//!    deliberately.

use falcgen::interp::Interp;
use falcgen::synth::{preset_ss, Geometry};
use std::path::PathBuf;

fn sec_dir() -> Option<PathBuf> {
    let dir = std::env::var("FALCGEN_SEC_DIR").ok()?;
    let p = PathBuf::from(dir);
    p.is_dir().then_some(p)
}

#[test]
#[ignore = "13.8M-step interpreter flow: minutes in release, hours in debug - run explicitly: cargo test --release --test replay -- --ignored"]
fn tu102_deep_flow_reaches_the_expected_values_stage() {
    let Some(dir) = sec_dir() else { return };
    let img = std::fs::read(dir.join("TU102_image_dbg.bin")).expect("image_dbg");
    let sec = std::fs::read(dir.join("TU102_sec_plain.bin")).expect("sec_plain");
    assert!(img.len() > 0x100 && sec.len() > 0x100);
    let mut buf = img[..0x100].to_vec();
    buf.extend_from_slice(&sec);

    let payload = falcgen::synth::synth(&preset_ss("tu102").unwrap(), &Geometry::tu102());
    let mut ip = Interp::new();
    ip.max_steps = 50_000_000;
    ip.stop_after_dma = false;
    ip.seed_meta_sig_len(64000);
    ip.host_buffers.push(payload);
    ip.run(&buf, 0);

    // 1. deep flow: past meta validation into the staging region
    assert!(
        ip.steps > 1_000_000,
        "flow ended early at {} steps: {} (meta validation or decode regression)",
        ip.steps,
        ip.exit_reason
    );
    // 2. the boundary pin: exit status via the mailbox status write
    let status = ip
        .io_writes
        .iter()
        .rev()
        .find(|(a, _)| *a == 0x1000)
        .map(|(_, v)| *v)
        .expect("no mailbox status write");
    assert_eq!(status, 1, "expected-values stage status changed - update the pin deliberately");
}
