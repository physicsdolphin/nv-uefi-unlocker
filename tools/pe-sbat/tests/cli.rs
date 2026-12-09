mod common;

use common::*;
use std::fs;
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_pe-sbat");

fn run(args: &[String]) -> Output {
    Command::new(BIN).args(args).output().expect("run pe-sbat")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn path_str(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}

fn write_input(dir: &TestDir, pe32plus: bool) -> String {
    let path = dir.join("input.efi");
    fs::write(&path, synthetic_pe(pe32plus, 5)).unwrap();
    path_str(&path)
}

fn write_sbat(dir: &TestDir) -> String {
    let path = dir.join("sbat.csv");
    fs::write(&path, SBAT_CSV).unwrap();
    path_str(&path)
}

#[test]
fn info_is_read_only_and_reports_sections() {
    let dir = TestDir::new("info");
    let input = write_input(&dir, true);
    let before: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    let out = run(&["info".into(), input.clone()]);
    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("format: PE32+"), "{text}");
    assert!(text.contains("sections: 5"), "{text}");
    assert!(text.contains(".text"), "{text}");
    let after: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(before.len(), after.len(), "info created a file");
}

#[test]
fn add_and_verify_round_trip() {
    let dir = TestDir::new("roundtrip");
    let input = write_input(&dir, true);
    let sbat = write_sbat(&dir);
    let output = path_str(&dir.join("output.efi"));

    let out = run(&[
        "add-sbat".into(),
        "--input".into(),
        input.clone(),
        "--output".into(),
        output.clone(),
        "--sbat".into(),
        sbat.clone(),
    ]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stdout(&out).contains("sections: 5 -> 6"));

    for strict in [false, true] {
        let mut args = vec![
            "verify".into(),
            "--input".into(),
            input.clone(),
            "--output".into(),
            output.clone(),
            "--sbat".into(),
            sbat.clone(),
        ];
        if strict {
            args.push("--strict".into());
        }
        let out = run(&args);
        assert!(out.status.success(), "verify: {}", stderr(&out));
    }
}

#[test]
fn refuses_non_pe() {
    let dir = TestDir::new("notpe");
    let input = dir.join("input.bin");
    fs::write(&input, b"not a pe").unwrap();
    let sbat = write_sbat(&dir);
    let output = path_str(&dir.join("output.efi"));
    let out = run(&[
        "add-sbat".into(),
        "--input".into(),
        path_str(&input),
        "--output".into(),
        output,
        "--sbat".into(),
        sbat,
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("E_NOT_PE"), "{}", stderr(&out));
}

#[test]
fn refuses_truncated_pe() {
    let dir = TestDir::new("truncated");
    let pe = synthetic_pe(true, 5);
    let input = dir.join("input.efi");
    fs::write(&input, &pe[..0x100]).unwrap();
    let sbat = write_sbat(&dir);
    let output = path_str(&dir.join("output.efi"));
    let out = run(&[
        "add-sbat".into(),
        "--input".into(),
        path_str(&input),
        "--output".into(),
        output,
        "--sbat".into(),
        sbat,
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("E_TRUNCATED"), "{}", stderr(&out));
}

#[test]
fn refuses_signed_input() {
    let dir = TestDir::new("signed");
    let mut pe = synthetic_pe(true, 5);
    mark_signed(&mut pe, true);
    let input = dir.join("input.efi");
    fs::write(&input, pe).unwrap();
    let sbat = write_sbat(&dir);
    let output = path_str(&dir.join("output.efi"));
    let out = run(&[
        "add-sbat".into(),
        "--input".into(),
        path_str(&input),
        "--output".into(),
        output,
        "--sbat".into(),
        sbat,
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("E_SIGNED"), "{}", stderr(&out));
}

#[test]
fn refuses_existing_sbat() {
    let dir = TestDir::new("exists");
    let mut pe = synthetic_pe(true, 5);
    mark_existing_sbat(&mut pe);
    let input = dir.join("input.efi");
    fs::write(&input, pe).unwrap();
    let sbat = write_sbat(&dir);
    let output = path_str(&dir.join("output.efi"));
    let out = run(&[
        "add-sbat".into(),
        "--input".into(),
        path_str(&input),
        "--output".into(),
        output,
        "--sbat".into(),
        sbat,
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("E_EXISTS"), "{}", stderr(&out));
}

#[test]
fn refuses_missing_header_room() {
    let dir = TestDir::new("headroom");
    let mut pe = synthetic_pe(true, 5);
    mark_no_header_room(&mut pe);
    let input = dir.join("input.efi");
    fs::write(&input, pe).unwrap();
    let sbat = write_sbat(&dir);
    let output = path_str(&dir.join("output.efi"));
    let out = run(&[
        "add-sbat".into(),
        "--input".into(),
        path_str(&input),
        "--output".into(),
        output,
        "--sbat".into(),
        sbat,
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("E_NO_HEADER_ROOM"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn refuses_bad_alignment_magic_and_overflow() {
    let dir = TestDir::new("bad");
    let sbat = write_sbat(&dir);
    for (name, mutate, code) in [
        (
            "align",
            (|b: &mut [u8]| mark_bad_alignment(b)) as fn(&mut [u8]),
            "E_BAD_ALIGN",
        ),
        ("magic", mark_bad_magic as fn(&mut [u8]), "E_BAD_MAGIC"),
        ("overflow", mark_overflow as fn(&mut [u8]), "E_OVERFLOW"),
        (
            "sections",
            mark_zero_sections as fn(&mut [u8]),
            "E_BAD_SECTION_COUNT",
        ),
        ("image", mark_zero_image as fn(&mut [u8]), "E_BAD_LAYOUT"),
    ] {
        let mut pe = synthetic_pe(true, 5);
        mutate(&mut pe);
        let input = dir.join(format!("{name}.efi"));
        fs::write(&input, pe).unwrap();
        let output = path_str(&dir.join(format!("{name}.out.efi")));
        let out = run(&[
            "add-sbat".into(),
            "--input".into(),
            path_str(&input),
            "--output".into(),
            output,
            "--sbat".into(),
            sbat.clone(),
        ]);
        assert_eq!(out.status.code(), Some(1), "{name}");
        assert!(stderr(&out).contains(code), "{name}: {}", stderr(&out));
    }
}

#[test]
fn output_exists_needs_force() {
    let dir = TestDir::new("force");
    let input = write_input(&dir, true);
    let sbat = write_sbat(&dir);
    let output = path_str(&dir.join("output.efi"));
    let base = vec![
        "add-sbat".into(),
        "--input".into(),
        input,
        "--output".into(),
        output.clone(),
        "--sbat".into(),
        sbat,
    ];
    assert!(run(&base).status.success());
    let out = run(&base);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("E_OUTPUT_EXISTS"), "{}", stderr(&out));
    let mut forced = base;
    forced.push("--force".into());
    let out = run(&forced);
    assert!(out.status.success(), "{}", stderr(&out));
}

#[test]
fn refuses_non_regular_output_with_force() {
    let dir = TestDir::new("outdir");
    let input = write_input(&dir, true);
    let sbat = write_sbat(&dir);
    let output = dir.join("output-dir");
    fs::create_dir(&output).unwrap();
    let out = run(&[
        "add-sbat".into(),
        "--input".into(),
        input,
        "--output".into(),
        path_str(&output),
        "--sbat".into(),
        sbat,
        "--force".into(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("E_IO"), "{}", stderr(&out));
}

#[test]
fn refuses_same_path_and_empty_sbat() {
    let dir = TestDir::new("same");
    let input = write_input(&dir, true);
    let sbat = write_sbat(&dir);
    let out = run(&[
        "add-sbat".into(),
        "--input".into(),
        input.clone(),
        "--output".into(),
        input,
        "--sbat".into(),
        sbat,
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("E_SAME_PATH"), "{}", stderr(&out));

    let empty = dir.join("empty.csv");
    fs::write(&empty, b"").unwrap();
    let input = write_input(&dir, true);
    let output = path_str(&dir.join("empty.out.efi"));
    let out = run(&[
        "add-sbat".into(),
        "--input".into(),
        input,
        "--output".into(),
        output,
        "--sbat".into(),
        path_str(&empty),
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("E_BAD_SBAT"), "{}", stderr(&out));
}

#[test]
fn usage_and_version() {
    let out = run(&["--help".into()]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("Usage:"));
    let out = run(&["--version".into()]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("pe-sbat 0.1.0"));
    let out = run(&["nope".into()]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn verify_detects_tamper() {
    let dir = TestDir::new("tamper");
    let input = write_input(&dir, true);
    let sbat = write_sbat(&dir);
    let output = dir.join("output.efi");
    let out = run(&[
        "add-sbat".into(),
        "--input".into(),
        input.clone(),
        "--output".into(),
        path_str(&output),
        "--sbat".into(),
        sbat.clone(),
    ]);
    assert!(out.status.success(), "{}", stderr(&out));
    let mut bytes = fs::read(&output).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    fs::write(&output, bytes).unwrap();
    let out = run(&[
        "verify".into(),
        "--input".into(),
        input,
        "--output".into(),
        path_str(&output),
        "--sbat".into(),
        sbat,
        "--strict".into(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("E_VERIFY"), "{}", stderr(&out));
}

#[test]
fn hash_reports_both_digests() {
    let dir = TestDir::new("hash");
    let input = write_input(&dir, true);
    let out = run(&["hash".into(), input]);
    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("image-sha256:"), "{text}");
    assert!(text.contains("file-sha256:"), "{text}");
}
