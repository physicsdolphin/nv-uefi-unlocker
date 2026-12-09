use pe_sbat::{hash, pe};
use std::fs;

/// Optional external check: point PE_SBAT_UNSIGNED and PE_SBAT_SIGNED at the
/// same image before/after Authenticode signing. The image hash must not
/// change; the file hash must.
#[test]
fn image_hash_is_stable_across_signing() {
    let (Ok(unsigned), Ok(signed)) = (
        std::env::var("PE_SBAT_UNSIGNED"),
        std::env::var("PE_SBAT_SIGNED"),
    ) else {
        eprintln!("PE_SBAT_UNSIGNED/PE_SBAT_SIGNED not set; skipping");
        return;
    };
    let unsigned = fs::read(&unsigned).expect("read unsigned fixture");
    let signed = fs::read(&signed).expect("read signed fixture");
    let unsigned_info = pe::parse(&unsigned).expect("parse unsigned");
    let signed_info = pe::parse(&signed).expect("parse signed");
    assert!(!unsigned_info.is_signed());
    assert!(signed_info.is_signed());
    assert_eq!(
        hash::image_hash(&unsigned, &unsigned_info).unwrap(),
        hash::image_hash(&signed, &signed_info).unwrap()
    );
    assert_ne!(
        hash::sha256_hex(&unsigned),
        hash::sha256_hex(&signed),
        "signing should change the whole-file hash"
    );
}
