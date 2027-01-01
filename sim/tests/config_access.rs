//! Host-side tests for the pure PCI config-space validation helpers
//! (`loader/src/config_access_core.rs`): ACPI checksum/length checks, MCFG
//! entry parsing/selection and ECAM device-base math. No UEFI and no writes.

extern crate alloc;

#[path = "../../loader/src/config_access_core.rs"]
#[allow(dead_code)]
mod config_access_core;
use config_access_core as cc;

fn le16(v: u16) -> [u8; 2] {
    v.to_le_bytes()
}
fn le64(v: u64) -> [u8; 8] {
    v.to_le_bytes()
}

fn entry_bytes(base: u64, seg: u16, sb: u8, eb: u8) -> [u8; 16] {
    let mut b = [0u8; 16];
    b[0..8].copy_from_slice(&le64(base));
    b[8..10].copy_from_slice(&le16(seg));
    b[10] = sb;
    b[11] = eb;
    b
}

#[test]
fn checksum_accepts_zero_sum_and_rejects_bad_image() {
    let mut t = vec![0x41, 0x42, 0x43, 0x00];
    let sum = t.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    t[3] = 0u8.wrapping_sub(sum);
    assert!(cc::acpi_checksum_ok(&t));
    t[1] ^= 1;
    assert!(!cc::acpi_checksum_ok(&t));
    assert!(!cc::acpi_checksum_ok(&[]));
}

#[test]
fn table_length_shapes() {
    assert!(!cc::xsdt_len_ok(35));
    assert!(cc::xsdt_len_ok(36));
    assert!(cc::xsdt_len_ok(36 + 8));
    assert!(!cc::xsdt_len_ok(36 + 4));
    assert!(!cc::xsdt_len_ok(1024 * 1024 + 1));
    assert!(!cc::mcfg_len_ok(43));
    assert!(cc::mcfg_len_ok(44));
    assert!(cc::mcfg_len_ok(44 + 16));
    assert!(!cc::mcfg_len_ok(44 + 8));
}

#[test]
fn parse_and_select_mcfg_entries() {
    let e0 = entry_bytes(0xb000_0000, 0, 0, 0xff);
    let e1 = entry_bytes(0xc000_0000, 1, 0x10, 0x1f);
    let a = cc::parse_mcfg_entry(&e0).unwrap();
    let b = cc::parse_mcfg_entry(&e1).unwrap();
    assert_eq!(a.base, 0xb000_0000);
    assert_eq!(a.segment, 0);
    assert_eq!((a.start_bus, a.end_bus), (0, 0xff));
    assert_eq!(b.segment, 1);
    assert_eq!((b.start_bus, b.end_bus), (0x10, 0x1f));
    assert!(cc::select_mcfg_entry(&[a, b], 0, 0x01).is_some());
    assert_eq!(cc::select_mcfg_entry(&[a, b], 1, 0x17).unwrap().base, 0xc000_0000);
    assert!(cc::select_mcfg_entry(&[a, b], 1, 0x20).is_none());
    assert!(cc::select_mcfg_entry(&[a, b], 2, 0).is_none());
}

#[test]
fn bad_mcfg_entries_are_rejected() {
    // Misaligned base, zero/small base, and inverted bus range.
    assert!(cc::parse_mcfg_entry(&entry_bytes(0xb000_1234, 0, 0, 0xff)).is_none());
    assert!(cc::parse_mcfg_entry(&entry_bytes(0x0, 0, 0, 0xff)).is_none());
    assert!(cc::parse_mcfg_entry(&entry_bytes(0xb000_0000, 0, 0x20, 0x10)).is_none());
    assert!(cc::parse_mcfg_entry(&[0u8; 15]).is_none());
}

#[test]
fn ecam_device_base_math_and_bounds() {
    let e = cc::parse_mcfg_entry(&entry_bytes(0xb000_0000, 0, 0x10, 0x1f)).unwrap();
    // bus 0x17 = start_bus 0x10 + 7 -> (7 << 20) + dev 3 << 15 + fn 2 << 12.
    let base = cc::ecam_device_base(&e, 0x17, 3, 2).unwrap();
    assert_eq!(base, 0xb000_0000 + (7 << 20) + (3 << 15) + (2 << 12));
    assert!(cc::ecam_device_base(&e, 0x0f, 0, 0).is_none());
    assert!(cc::ecam_device_base(&e, 0x20, 0, 0).is_none());
    assert!(cc::ecam_device_base(&e, 0x17, 32, 0).is_none());
    assert!(cc::ecam_device_base(&e, 0x17, 0, 8).is_none());
}

#[test]
fn common_dword_views_must_match() {
    let a = [0x10de_1f07, 0x0300_00a1, 0, 0, 0, 0, 0];
    let mut b = a;
    assert!(cc::common_dwords_match(&a, &b));
    b[4] ^= 1;
    assert!(!cc::common_dwords_match(&a, &b));
    assert!(!cc::common_dwords_match(&a, &b[..6]));
}

#[test]
fn extended_config_0x100_sanity() {
    assert!(!cc::extended_config_present(0));
    assert!(!cc::extended_config_present(0xffff_ffff));
    assert!(cc::extended_config_present(0x0000_0010));
    assert!(cc::extended_config_present(0x8000_0001));
}
