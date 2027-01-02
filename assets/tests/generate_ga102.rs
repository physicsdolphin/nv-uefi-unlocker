//! CLI coverage for the two pinned GA102 V67 goldens:
//! `generate-ga102` defaults to the 44-write PLM-only all-AON image (#686 fix);
//! `--golden default` selects the historical 1-write image.
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::process::Command;

const DEFAULT: &str = "2a0aa1f86d0b6afff5214d641d87d46dc98ef06ed908ff05d0ddbad5ffb7e197";
const AON_ALL: &str = "632b6828420b20b39e421766ec731981746563c112d62058f3670d354d8f8844";
const BIN: &str = env!("CARGO_BIN_EXE_assets");

fn temp_out(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("nvuu-assets-ga102-{}-{tag}.bin", std::process::id()))
}

fn sha256_hex(path: &PathBuf) -> String {
    let data = std::fs::read(path).expect("read generated payload");
    let digest = Sha256::digest(&data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("run assets binary")
}

#[test]
fn generate_ga102_defaults_to_aon_all_and_accepts_legacy_one_write() {
    let default_out = temp_out("default");
    let explicit_out = temp_out("aon-all-explicit");
    let legacy_out = temp_out("legacy");
    for p in [&default_out, &explicit_out, &legacy_out] {
        let _ = std::fs::remove_file(p);
    }

    let r = run(&["generate-ga102", default_out.to_str().unwrap()]);
    assert!(r.status.success(), "default failed: {}", String::from_utf8_lossy(&r.stderr));
    assert_eq!(sha256_hex(&default_out), AON_ALL);

    let r = run(&["generate-ga102", "--golden=aon-all", explicit_out.to_str().unwrap()]);
    assert!(r.status.success(), "explicit aon-all failed: {}", String::from_utf8_lossy(&r.stderr));
    assert_eq!(sha256_hex(&explicit_out), AON_ALL);

    let r = run(&["generate-ga102", "--golden", "default", legacy_out.to_str().unwrap()]);
    assert!(r.status.success(), "legacy default failed: {}", String::from_utf8_lossy(&r.stderr));
    assert_eq!(sha256_hex(&legacy_out), DEFAULT);

    for p in [&default_out, &explicit_out, &legacy_out] {
        let _ = std::fs::remove_file(p);
    }
}

#[test]
fn generate_ga102_rejects_unknown_golden() {
    let out = temp_out("bad");
    let _ = std::fs::remove_file(&out);
    let r = run(&["generate-ga102", "--golden", "bogus", out.to_str().unwrap()]);
    assert!(!r.status.success(), "unknown golden must fail");
    assert!(!out.exists(), "no output may be written for an unknown golden");
}
