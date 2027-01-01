//! CLI coverage for the two pinned GA102 V67 goldens:
//! `generate-ga102` defaults to the field-proven 1-write image;
//! `--golden aon-all` selects the optional 42-write AON candidate.
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::process::Command;

const DEFAULT: &str = "2a0aa1f86d0b6afff5214d641d87d46dc98ef06ed908ff05d0ddbad5ffb7e197";
const AON_ALL: &str = "136f4a1dc2e52aa314c1ddc99865258c540fae9fdc9faaf281dd2525b14e61ae";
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
fn generate_ga102_defaults_to_default_and_accepts_aon_all() {
    let default_out = temp_out("default");
    let explicit_out = temp_out("default-explicit");
    let aon_out = temp_out("aon-all");
    for p in [&default_out, &explicit_out, &aon_out] {
        let _ = std::fs::remove_file(p);
    }

    let r = run(&["generate-ga102", default_out.to_str().unwrap()]);
    assert!(r.status.success(), "default failed: {}", String::from_utf8_lossy(&r.stderr));
    assert_eq!(sha256_hex(&default_out), DEFAULT);

    let r = run(&["generate-ga102", "--golden=default", explicit_out.to_str().unwrap()]);
    assert!(r.status.success(), "explicit default failed: {}", String::from_utf8_lossy(&r.stderr));
    assert_eq!(sha256_hex(&explicit_out), DEFAULT);

    let r = run(&["generate-ga102", "--golden", "aon-all", aon_out.to_str().unwrap()]);
    assert!(r.status.success(), "aon-all failed: {}", String::from_utf8_lossy(&r.stderr));
    assert_eq!(sha256_hex(&aon_out), AON_ALL);

    for p in [&default_out, &explicit_out, &aon_out] {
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
