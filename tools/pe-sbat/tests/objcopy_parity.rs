mod common;

use common::*;
use pe_sbat::{patch, pe};
use std::fs;
use std::process::Command;

#[test]
fn objcopy_semantic_parity_if_available() {
    let objcopy = std::env::var("PE_SBAT_OBJCOPY").unwrap_or_else(|_| "objcopy".to_string());
    if Command::new(&objcopy).arg("--version").output().is_err() {
        eprintln!("objcopy not available; skipping parity check");
        return;
    }

    let dir = TestDir::new("objcopy");
    let input = dir.join("input.efi");
    let input_bytes = synthetic_pe(true, 5);
    fs::write(&input, &input_bytes).unwrap();
    let sbat = dir.join("sbat.csv");
    fs::write(&sbat, SBAT_CSV).unwrap();

    let info = pe::parse(&input_bytes).unwrap();
    let new_va = patch::align_up(info.size_of_image, info.section_alignment).unwrap();
    let vma = info.image_base + new_va as u64;
    let output = dir.join("objcopy.efi");
    let status = Command::new(&objcopy)
        .arg("--add-section")
        .arg(format!(".sbat={}", sbat.display()))
        .arg("--change-section-vma")
        .arg(format!(".sbat=0x{vma:x}"))
        .arg(&input)
        .arg(&output)
        .status()
        .expect("run objcopy");
    assert!(status.success(), "objcopy failed");

    let output_bytes = fs::read(&output).unwrap();
    patch::verify_semantic(&input_bytes, &output_bytes, SBAT_CSV)
        .expect("native semantic verification of objcopy output");
}
