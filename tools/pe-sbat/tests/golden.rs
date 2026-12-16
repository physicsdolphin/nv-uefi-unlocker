mod common;

use common::*;
use pe_sbat::{hash, patch, pe};
use std::fs;
use std::path::PathBuf;

// SHA-256 of patch::apply(synthetic_pe(true, 5), SBAT_CSV). The fixture's
// .data carries realistic MEM_WRITE so GNU objcopy parity stays green.
const SYNTHETIC_SHA: &str = "c5245f40885a36aa324a7fa35ab6ec359eea53d09173135046ff7619bca45bc5";

#[test]
fn synthetic_append_is_deterministic_and_pinned() {
    assert_eq!(SBAT_CSV.len(), 0xac);
    let input = synthetic_pe(true, 5);
    let (out, plan) = patch::apply(&input, SBAT_CSV).unwrap();
    assert_eq!(plan.old_sections, 5);
    assert_eq!(plan.new_sections, 6);
    assert_eq!(plan.new_va, 0x6000);
    assert_eq!(plan.new_vma, 0x1_4000_6000);
    assert_eq!(plan.old_size_of_image, 0x6000);
    assert_eq!(plan.new_size_of_image, 0x7000);
    assert_eq!(plan.new_raw_ptr, 0xe00);
    assert_eq!(plan.new_raw_size, 0x200);
    assert_eq!(plan.output_len, 0x1000);
    assert_eq!(hash::sha256_hex(&out), SYNTHETIC_SHA);

    let (out2, plan2) = patch::apply(&input, SBAT_CSV).unwrap();
    assert_eq!(out, out2);
    assert_eq!(plan.output_len, plan2.output_len);

    patch::verify_semantic(&input, &out, SBAT_CSV).unwrap();
    patch::verify_strict(&input, &out, SBAT_CSV).unwrap();
}

#[test]
fn every_truncated_prefix_is_handled_without_panic() {
    let input = synthetic_pe(true, 5);
    for n in 0..input.len() {
        let _ = pe::parse(&input[..n]);
    }
    assert!(pe::parse(&input).is_ok());
}

#[test]
fn unaligned_size_of_image_is_aligned_up() {
    let mut input = synthetic_pe(true, 5);
    put32(&mut input, 0x80 + 24 + 56, 0x5fff);
    let (out, plan) = patch::apply(&input, SBAT_CSV).unwrap();
    assert_eq!(plan.new_va, 0x6000);
    assert_eq!(plan.new_size_of_image, 0x7000);
    patch::verify_strict(&input, &out, SBAT_CSV).unwrap();
}

#[test]
fn pe32_is_supported() {
    let input = synthetic_pe(false, 5);
    let (out, plan) = patch::apply(&input, SBAT_CSV).unwrap();
    assert_eq!(plan.new_va, 0x6000);
    assert_eq!(plan.new_vma, 0x0040_6000);
    assert_eq!(plan.new_size_of_image, 0x7000);
    patch::verify_strict(&input, &out, SBAT_CSV).unwrap();
}

#[test]
fn real_release_fixtures() {
    let Ok(dir) = std::env::var("PE_SBAT_GOLDEN_DIR") else {
        eprintln!("PE_SBAT_GOLDEN_DIR not set; skipping real fixtures");
        return;
    };
    let dir = PathBuf::from(dir);
    let cases = [
        ("v2.1.10.efi", 0x68000u32, 0x69000u32, None),
        ("v2.1.11.efi", 0x72000, 0x73000, Some(0x1_4007_2000u64)),
        ("v2.1.12-rc6.efi", 0x93000, 0x94000, Some(0x1_4009_3000u64)),
        ("v2.2.1.efi", 0xa4000, 0xa5000, Some(0x1_400a_4000u64)),
    ];
    for (name, old_size, new_size, expected_vma) in cases {
        let path = dir.join(name);
        if !path.is_file() {
            eprintln!("missing fixture {name}; skipping");
            continue;
        }
        let input = fs::read(&path).unwrap();
        let info = pe::parse(&input).unwrap();
        assert_eq!(info.size_of_image, old_size, "{name}: SizeOfImage");
        assert_eq!(info.section_alignment, 0x1000, "{name}: SectionAlignment");
        assert_eq!(info.file_alignment, 0x200, "{name}: FileAlignment");
        assert!(!info.has_sbat(), "{name}: already has .sbat");

        let (out, plan) = patch::apply(&input, SBAT_CSV).unwrap();
        assert_eq!(plan.new_va, old_size, "{name}: new VA");
        assert_eq!(
            plan.new_size_of_image, new_size,
            "{name}: patched SizeOfImage"
        );
        assert_eq!(plan.new_vma, info.image_base + old_size as u64);
        if let Some(vma) = expected_vma {
            assert_eq!(plan.new_vma, vma, "{name}: absolute VMA");
        }
        assert_eq!(plan.new_raw_size, 0x200, "{name}: raw size");
        assert_eq!(out.len(), plan.output_len as usize, "{name}: length");
        patch::verify_strict(&input, &out, SBAT_CSV).unwrap();

        if name == "v2.2.1.efi" {
            assert_eq!(info.image_base, 0x1_4000_0000);
            assert_eq!(plan.new_raw_ptr, 0xa0400);
            assert_eq!(plan.output_len, 0xa0600);
            assert_eq!(
                hash::sha256_hex(&input),
                "3aa2b2c36b2bcc51af8053718df68d5c696b4e7dcad472bd661d72e83deba976"
            );
        }
    }
}
