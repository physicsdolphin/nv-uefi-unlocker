//! Host-side tests for the pure core of the `\tx-acpi-patch.txt` arm
//! (`loader/src/acpi_patch_core.rs`). `loader` only builds for
//! `x86_64-unknown-uefi` and has no test harness of its own, so - same
//! `#[path]` trick as `identity.rs` / `claim_plm.rs` - this test includes
//! the real, unmodified source file verbatim.
//!
//! What these tests pin down, in constitution order: the descriptor is
//! refused (never partially applied) on any malformed line; a table is
//! only matched through its full SHA-256 pin; every edit is verified
//! against the live bytes BEFORE any write; the read-back after the
//! write is the success criterion; a failed read-back rolls back to a
//! checksum-valid original; the checksum byte and the header are never
//! editable; edits are same-length by construction.

extern crate alloc;
#[path = "../../loader/src/acpi_patch_core.rs"]
#[allow(dead_code)]
mod acpi_patch_core;
use acpi_patch_core::*;

/// Extract offset edits from a parsed descriptor (tests use offset form).
fn offset_edits(d: &Desc) -> Vec<Edit> {
    d.edits
        .iter()
        .map(|e| match e {
            EditSpec::Offset(x) => *x,
            _ => panic!("test uses offset edits only"),
        })
        .collect()
}

/// Build a checksum-valid fake table: 36-byte ACPI header + body.
fn fake_table(sig: &[u8; 4], tid: &[u8; 8], body: &[u8]) -> Vec<u8> {
    let mut t = Vec::with_capacity(36 + body.len());
    t.extend_from_slice(sig);
    t.extend_from_slice(&((36 + body.len()) as u32).to_le_bytes());
    t.push(2); // revision
    t.push(0); // checksum, fixed below
    t.extend_from_slice(b"TESTW ");
    t.extend_from_slice(tid);
    t.extend_from_slice(&1u32.to_le_bytes()); // OEM revision
    t.extend_from_slice(b"INTL");
    t.extend_from_slice(&0x20260408u32.to_le_bytes());
    t.extend_from_slice(body);
    let mut tbl = t;
    fix_checksum(&mut tbl);
    tbl
}

fn hex(h: &[u8]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join("")
}

/// A descriptor for `tbl` replacing `old` at table offset `off`.
fn descriptor_for(tbl: &[u8], sig: &str, tid_name: &str, off: usize, old: &str, new: &str) -> String {
    format!(
        "# generated\n table {sig} {tid_name}\n sha256 {}\n edit {off:#x} {old} {new}\n",
        hex(&sha256_of(tbl))
    )
}

fn body_with_method() -> Vec<u8> {
    // A4 03 04 00 : a fake "method body" four bytes; the patch turns it
    // into Return(Zero) + NoOp + NoOp (a4 00 a3 a3), same length.
    let mut b = vec![0x8cu8, 0x50, 0x58, 0x50]; // some leading AML-ish noise
    b.extend_from_slice(&[0xa4, 0x03, 0x04, 0x00]);
    b.extend_from_slice(&[0xaa, 0xbb, 0xcc]);
    b
}

#[test]
fn parse_apply_readback_roundtrip() {
    let tbl = fake_table(b"SSDT", b"AdlP_2MR", &body_with_method());
    let off = 36 + 4; // the method body inside the table
    let desc_text = descriptor_for(&tbl, "SSDT", "AdlP_2MR", off, "a4030400", "a400a3a3");
    let descs = parse(desc_text.as_bytes()).expect("descriptor parses");
    assert_eq!(descs.len(), 1);
    let d = &descs[0];
    assert_eq!(d.sig, *b"SSDT");
    assert_eq!(&d.oem_table_id[..7], b"AdlP_2M");

    assert!(table_matches(&tbl, d), "hash pin must match the table it was generated from");
    verify_edits(&tbl, &offset_edits(d)).expect("old bytes verified before write");

    let mut patched = tbl.clone();
    apply(&mut patched, &offset_edits(d));
    verify_applied(&patched, &d.sig, &offset_edits(d)).expect("read-back verifies the new bytes");
    assert!(checksum_ok(&patched), "whole-table checksum stays zero");
    assert_eq!(&patched[off..off + 4], &[0xa4, 0x00, 0xa3, 0xa3]);
    assert_eq!(patched.len(), tbl.len(), "same-length invariant");
    assert_eq!(&patched[..4], b"SSDT", "signature untouched");

    rollback(&mut patched, &offset_edits(d));
    assert_eq!(patched, tbl, "rollback restores the original table bit-for-bit");
    assert!(checksum_ok(&patched));
}

#[test]
fn wrong_hash_pin_never_matches() {
    let tbl = fake_table(b"SSDT", b"AdlP_2MR", &body_with_method());
    let mut text = descriptor_for(&tbl, "SSDT", "AdlP_2MR", 40, "a4030400", "a400a3a3");
    // Deterministically mangle the pinned hash: flip the first hex digit.
    let good = hex(&sha256_of(&tbl));
    let flip = if good.starts_with('0') { '1' } else { '0' };
    text = text.replace(&good, &format!("{flip}{}", &good[1..]));
    let descs = parse(text.as_bytes()).expect("descriptor still parses");
    assert!(!table_matches(&tbl, &descs[0]), "a hash pin for different bytes must not match");
    // The wrapper refuses the whole descriptor on TableNotFound; nothing
    // to assert on the core side beyond the non-match.
}

#[test]
fn old_bytes_mismatch_refuses_before_any_write() {
    let tbl = fake_table(b"SSDT", b"AdlP_2MR", &body_with_method());
    let off = 36 + 4;
    let text = descriptor_for(&tbl, "SSDT", "AdlP_2MR", off, "deadbeef", "a400a3a3");
    let descs = parse(text.as_bytes()).expect("parses");
    match verify_edits(&tbl, &offset_edits(&descs[0])) {
        Err(PatchError::EditMismatch { idx: 0, off: o }) => assert_eq!(o, off),
        other => panic!("expected EditMismatch, got {other:?}"),
    }
    // And the table itself was never touched:
    assert!(checksum_ok(&tbl));
    assert_eq!(&tbl[off..off + 4], &[0xa4, 0x03, 0x04, 0x00]);
}

#[test]
fn length_change_is_refused_at_parse() {
    let tbl = fake_table(b"SSDT", b"AdlP_2MR", &body_with_method());
    let text = descriptor_for(&tbl, "SSDT", "AdlP_2MR", 40, "a40304", "a400a3a3");
    assert!(matches!(parse(text.as_bytes()), Err(PatchError::Parse(_))));
}

#[test]
fn checksum_byte_and_header_are_not_editable() {
    let tbl = fake_table(b"SSDT", b"AdlP_2MR", &body_with_method());
    for off in [9usize, 0, 4, 20] {
        let text = descriptor_for(&tbl, "SSDT", "AdlP_2MR", off, "00", "01");
        let descs = parse(text.as_bytes()).expect("parses");
        assert!(
            matches!(verify_edits(&tbl, &offset_edits(&descs[0])), Err(PatchError::OutOfBounds { .. })),
            "offset {off} must be refused (header/checksum)"
        );
    }
    // Out-of-table tail:
    let text = descriptor_for(&tbl, "SSDT", "AdlP_2MR", tbl.len(), "00", "01");
    let descs = parse(text.as_bytes()).expect("parses");
    assert!(matches!(verify_edits(&tbl, &offset_edits(&descs[0])), Err(PatchError::OutOfBounds { .. })));
}

#[test]
fn malformed_descriptors_fail_closed() {
    let tbl = fake_table(b"SSDT", b"AdlP_2MR", &body_with_method());
    let good = descriptor_for(&tbl, "SSDT", "AdlP_2MR", 40, "a4030400", "a400a3a3");
    for mut_text in [
        String::from("# only a comment\n"),
        String::from("table DSDT X\nedit 40 a4 a5\n"),                       // no sha256
        String::from("table DSDT X\nsha256 ").clone() + &"0".repeat(64) + "\n", // no edits
        String::from("table DSDT X\nsha256 zz\nedit 40 a4 a5\n"),            // bad hash
        String::from("frobnicate 1\n"),                                       // unknown keyword
        String::from("table DSDT\nsha256 ").clone() + &"0".repeat(64) + "\nedit 40 a4 a5\n", // missing tid
        String::from("edit 40 a4 a5\n"),                                      // edit before table
        String::from("sha256 ").clone() + &"0".repeat(64) + "\n",             // sha256 before table
        good.replace("edit 0x28", "edit NaN"),                                  // bad offset
    ] {
        assert!(matches!(parse(mut_text.as_bytes()), Err(PatchError::Parse(_))), "refused: {mut_text:?}");
    }
}

#[test]
fn offsets_accept_decimal_and_hex() {
    let tbl = fake_table(b"SSDT", b"AdlP_2MR", &body_with_method());
    let off = 36 + 4;
    let by_hex = descriptor_for(&tbl, "SSDT", "AdlP_2MR", off, "a4030400", "a400a3a3");
    let mut by_dec = by_hex.clone();
    by_dec = by_dec.replace(&format!("edit {off:#x}"), &format!("edit {off}"));
    let a = parse(by_hex.as_bytes()).unwrap();
    let b = parse(by_dec.as_bytes()).unwrap();
    let (ea, eb) = (offset_edits(&a[0]), offset_edits(&b[0]));
    assert_eq!(ea[0].off, eb[0].off);
    assert_eq!(ea[0].len, 4);
}

#[test]
fn multiple_tables_and_edits_apply_independently() {
    let t1 = fake_table(b"SSDT", b"AdlP_2MR", &body_with_method());
    let t2 = fake_table(b"DSDT", b"SKL\0\0\0\0\0", &body_with_method());
    let text = format!(
        "{}\n{}",
        descriptor_for(&t1, "SSDT", "AdlP_2MR", 40, "a4030400", "a400a3a3"),
        descriptor_for(&t2, "DSDT", "SKL", 40, "a4030400", "a400a3a3")
    );
    let descs = parse(text.as_bytes()).expect("two descriptors parse");
    assert_eq!(descs.len(), 2);
    assert!(table_matches(&t1, &descs[0]));
    assert!(table_matches(&t2, &descs[1]));
    assert!(!table_matches(&t1, &descs[1]), "pins must not cross-match tables");
    let mut m1 = t1.clone();
    let mut m2 = t2.clone();
    verify_edits(&m1, &offset_edits(&descs[0])).unwrap();
    verify_edits(&m2, &offset_edits(&descs[1])).unwrap();
    apply(&mut m1, &offset_edits(&descs[0]));
    apply(&mut m2, &offset_edits(&descs[1]));
    verify_applied(&m1, &descs[0].sig, &offset_edits(&descs[0])).unwrap();
    verify_applied(&m2, &descs[1].sig, &offset_edits(&descs[1])).unwrap();
    // Exactly the three changed body bytes (the leading 0xa4 is identical
    // in old/new) plus the recomputed checksum byte moved:
    let diff: Vec<usize> = (0..t2.len()).filter(|&i| m2[i] != t2[i]).collect();
    assert_eq!(diff, vec![CKSUM_OFF, 41, 42, 43]);
}

#[test]
fn token_matches_acpi_padding() {
    assert!(token_matches_field(b"AdlP_2MR ", b"AdlP_2MR"));
    assert!(token_matches_field(b"SKL\0\0\0\0\0", b"SKL"));
    assert!(!token_matches_field(b"AdlP_2MR ", b"AdlM_2aB"));
    assert!(!token_matches_field(b"SKL", b""));
    // TU106 first-run shape: header NUL-padded, descriptor token
    // space-padded (parser side) - must still match.
    assert!(token_matches_field(b"PegSsdt\0", b"PegSsdt "));
    assert!(token_matches_field(b"PegSsdt ", b"PegSsdt\0"));
}

#[test]
fn mode_all_parses_descriptor_free_and_refuses_tables() {
    let (mode, descs) = parse_full(b"mode all\n# comment only\n").expect("mode all parses");
    assert_eq!(mode, ArmMode::All);
    assert!(descs.is_empty());
    // all takes no table descriptor lines (fail closed)
    assert!(matches!(
        parse_full(b"mode all\ntable SSDT Foo\n"),
        Err(PatchError::Parse(_))
    ));
    assert!(matches!(
        parse_full(b"mode all\ntable SSDT Foo\nsha256 00\n"),
        Err(PatchError::Parse(_))
    ));
    // removed tier name `auto` (and its uppercase) is refused fail-closed
    assert!(matches!(parse_full(b"mode auto\n"), Err(PatchError::Parse(_))));
    assert!(matches!(parse_full(b"mode AUTO\n"), Err(PatchError::Parse(_))));
    assert!(matches!(parse_full(b"mode bogus\n"), Err(PatchError::Parse(_))));
    // existing modes still parse unchanged
    assert!(matches!(parse_full(b"mode scan\n"), Ok((ArmMode::Scan, _))));
    assert!(matches!(parse_full(b"mode patch\n"), Err(PatchError::Parse(_))));
    // descriptor-free tiers: case-tolerant spelling
    for (text, want) in [
        (&b"mode ALL\n"[..], ArmMode::All),
        (&b"mode d3\n"[..], ArmMode::D3),
        (&b"mode D3\n"[..], ArmMode::D3),
        (&b"mode gc6\n"[..], ArmMode::Gc6),
        (&b"mode GC6\n"[..], ArmMode::Gc6),
    ] {
        let (m, d) = parse_full(text).expect("descriptor-free mode parses");
        assert_eq!(m, want);
        assert!(d.is_empty());
    }
    assert!(matches!(
        parse_full(b"mode d3\ntable SSDT Foo\n"),
        Err(PatchError::Parse(_))
    ));
    assert!(matches!(
        parse_full(b"mode gc6\ntable SSDT Foo\n"),
        Err(PatchError::Parse(_))
    ));
}

#[test]
fn synth_noop_edit_bytes_and_guards() {
    let tbl = fake_table(b"SSDT", b"AutoTst ", &body_with_method());
    let off = 36 + 4;
    let e = synth_noop_edit(&tbl, off, off + 4).expect("4-byte body is valid");
    assert_eq!((e.off, e.len), (off, 4));
    assert_eq!(&e.old[..4], &tbl[off..off + 4]);
    assert_eq!(&e.new[..4], &[0xa4, 0x00, 0xa3, 0xa3]);
    verify_edits(&tbl, &[e]).unwrap();
    let mut patched = tbl.clone();
    apply(&mut patched, &[e]);
    verify_applied(&patched, b"SSDT", &[e]).unwrap();
    assert!(checksum_ok(&patched));
    assert_eq!(patched.len(), tbl.len());

    // 1-byte body cannot hold Return(0) (off >= HDR+1 enforced first)
    let one = fake_table(b"SSDT", b"OneByte ", &[0xaa, 0xbb]);
    assert!(matches!(
        synth_noop_edit(&one, 37, 38),
        Err(PatchError::InvalidBody { len: 1 })
    ));
    // empty / reversed / checksum / header / out-of-bounds refused
    assert!(synth_noop_edit(&one, 36, 36).is_err());
    assert!(synth_noop_edit(&one, 37, 36).is_err());
    assert!(synth_noop_edit(&one, 9, 12).is_err());
    assert!(synth_noop_edit(&one, 35, 37).is_err());
    assert!(synth_noop_edit(&one, 36, 99).is_err());
    // over MAX_EDIT_BYTES refused (bounds valid, length too large)
    let big = fake_table(b"SSDT", b"BigBody ", &vec![0xaa; MAX_EDIT_BYTES + 8]);
    assert!(matches!(
        synth_noop_edit(&big, 37, 37 + MAX_EDIT_BYTES + 1),
        Err(PatchError::InvalidBody { .. })
    ));
    assert!(synth_noop_edit(&big, 37, 37 + MAX_EDIT_BYTES).is_ok());
    // keep the helper table live for the compiler
    assert!(!one.is_empty());
}

#[test]
fn overlapping_edits_refused_before_any_write() {
    let tbl = fake_table(b"SSDT", b"Overlap ", &body_with_method());
    let hash = hex(&sha256_of(&tbl));
    let text = format!(
        "table SSDT Overlap\nsha256 {hash}\n\
         edit 40 a4030400 a400a3a3\nedit 42 0400 a3a3\n"
    );
    let descs = parse(text.as_bytes()).expect("overlapping descriptor parses");
    let edits = offset_edits(&descs[0]);
    assert_eq!(
        verify_edits(&tbl, &edits),
        Err(PatchError::Overlap { first: 0, second: 1 })
    );
    let mut m = tbl.clone();
    let mut slices: [&mut [u8]; 1] = [&mut m[..]];
    let fail = apply_transaction(&mut slices, &[*b"SSDT"], &[edits])
        .expect_err("overlap must refuse in pre-verify");
    assert_eq!(fail.mutated, 0);
    assert!(fail.rollback_ok);
    assert_eq!(fail.error, PatchError::Overlap { first: 0, second: 1 });
    assert_eq!(m, tbl, "table untouched on overlap refusal");
}

#[test]
fn table_line_accepts_internal_spaces_in_oem_table_id() {
    let hash = "ab".repeat(32);
    let text = format!("table DSDT A M I\nsha256 {hash}\nedit 40 aa bb\n");
    let (_, descs) = parse_full(text.as_bytes()).expect("spaced OEM id parses");
    assert_eq!(&descs[0].oem_table_id[..5], b"A M I");
    assert_eq!(&descs[0].oem_table_id[5..], b"   ");
    // An actually over-long trailing field still fails the 8-char cap.
    let too_long = format!("table DSDT CB-01 extra\nsha256 {hash}\nedit 40 aa bb\n");
    assert!(matches!(parse_full(too_long.as_bytes()), Err(PatchError::Parse(_))));
}

#[test]
fn parse_method_locator_pick_is_optional() {
    let hash = hex(&[0xabu8; 32]);
    let minimal = format!("table SSDT CB-01\nsha256 {hash}\nedit method _OFF\n");
    let (mode, descs) = parse_full(minimal.as_bytes()).expect("method locator parses");
    assert_eq!(mode, ArmMode::Patch);
    match &descs[0].edits[0] {
        EditSpec::Locator { name, parent, pick } => {
            assert_eq!(name, "_OFF");
            assert!(parent.is_none());
            assert_eq!(*pick, None);
        }
        other => panic!("wrong edit spec: {other:?}"),
    }
    let explicit = format!(
        "table SSDT CB-01\nsha256 {hash}\nedit method _OFF parent PXP_ pick 6\n"
    );
    let (_, descs) = parse_full(explicit.as_bytes()).expect("explicit pick parses");
    match &descs[0].edits[0] {
        EditSpec::Locator { parent, pick, .. } => {
            assert_eq!(parent.as_deref(), Some("PXP_"));
            assert_eq!(*pick, Some(6));
        }
        other => panic!("wrong edit spec: {other:?}"),
    }
    let zero = format!("table SSDT CB-01\nsha256 {hash}\nedit method _OFF pick 0\n");
    assert!(matches!(parse_full(zero.as_bytes()), Err(PatchError::Parse(_))));
}

#[test]
fn parse_call_locator_forms_and_refusals() {
    let hash = hex(&[0xabu8; 32]);
    let full = format!(
        "table DSDT CB-01\nsha256 {hash}\n\
         edit call _OFF in _OSC via PEGP caller-parent _SB_ caller-pick 2 pick 3\n"
    );
    let (mode, descs) = parse_full(full.as_bytes()).expect("call locator parses");
    assert_eq!(mode, ArmMode::Patch);
    assert_eq!(descs.len(), 1);
    match &descs[0].edits[0] {
        EditSpec::Call {
            callee,
            caller,
            via,
            caller_parent,
            caller_pick,
            pick,
        } => {
            assert_eq!(callee, "_OFF");
            assert_eq!(caller, "_OSC");
            assert_eq!(via.as_deref(), Some("PEGP"));
            assert_eq!(caller_parent.as_deref(), Some("_SB_"));
            assert_eq!(*caller_pick, Some(2));
            assert_eq!(*pick, Some(3));
        }
        other => panic!("wrong edit spec: {other:?}"),
    }
    let minimal = format!("table SSDT Foo\nsha256 {hash}\nedit call POFF in VDOF\n");
    let (_, descs) = parse_full(minimal.as_bytes()).expect("minimal call locator parses");
    match &descs[0].edits[0] {
        EditSpec::Call {
            via,
            caller_parent,
            caller_pick,
            pick,
            ..
        } => {
            assert!(via.is_none());
            assert!(caller_parent.is_none());
            assert!(caller_pick.is_none());
            assert!(pick.is_none());
        }
        other => panic!("wrong edit spec: {other:?}"),
    }
    for bad in [
        "edit call _OFF _OSC",
        "edit call _OFF in",
        "edit call OFF in _OSC",
        "edit call _OFF in OSC",
        "edit call _OFF in _OSC via PEG",
        "edit call _OFF in _OSC caller-parent PC0",
        "edit call _OFF in _OSC caller-pick 0",
        "edit call _OFF in _OSC pick 0",
        "edit call _OFF in _OSC via PEGP via PEGP",
        "edit call _OFF in _OSC caller-pick 1 caller-pick 2",
        "edit call _OFF in _OSC pick 1 pick 2",
        "edit call _OFF in _OSC bogus 1",
    ] {
        let text = format!("table DSDT CB-01\nsha256 {hash}\n{bad}\n");
        assert!(
            matches!(parse_full(text.as_bytes()), Err(PatchError::Parse(_))),
            "must refuse: {bad}"
        );
    }
}

#[test]
fn synth_call_noop_edit_bytes_and_guards() {
    let tbl = fake_table(b"DSDT", b"CallTst ", &vec![0xaa; 40]);
    let off = 36 + 4;
    let e = synth_call_noop_edit(&tbl, off, off + 11).expect("11-byte NameString valid");
    assert_eq!((e.off, e.len), (off, 11));
    assert_eq!(&e.old[..11], &tbl[off..off + 11]);
    assert_eq!(&e.new[..11], &[0xa3; 11]);
    verify_edits(&tbl, &[e]).unwrap();
    let mut patched = tbl.clone();
    apply(&mut patched, &[e]);
    verify_applied(&patched, b"DSDT", &[e]).unwrap();
    assert!(checksum_ok(&patched));
    assert_eq!(&patched[off..off + 11], &[0xa3; 11]);
    rollback(&mut patched, &[e]);
    assert_eq!(patched, tbl);

    assert!(matches!(
        synth_call_noop_edit(&tbl, off, off + 3),
        Err(PatchError::InvalidBody { len: 3 })
    ));
    assert!(synth_call_noop_edit(&tbl, 9, 13).is_err());
    assert!(synth_call_noop_edit(&tbl, 35, 39).is_err());
    assert!(synth_call_noop_edit(&tbl, off, off).is_err());
    assert!(synth_call_noop_edit(&tbl, off, tbl.len() + 1).is_err());

    let big = fake_table(b"SSDT", b"BigCall ", &vec![0xaa; MAX_EDIT_BYTES + 8]);
    assert!(matches!(
        synth_call_noop_edit(&big, 37, 37 + MAX_EDIT_BYTES + 1),
        Err(PatchError::InvalidBody { .. })
    ));
    assert!(synth_call_noop_edit(&big, 37, 37 + MAX_EDIT_BYTES).is_ok());
}

#[test]
fn verify_edits_rejects_zero_len_and_offset_overflow() {
    let tbl = fake_table(b"SSDT", b"Verify  ", &body_with_method());
    let old = [0u8; MAX_EDIT_BYTES];
    let new = [0u8; MAX_EDIT_BYTES];
    assert!(matches!(
        verify_edits(&tbl, &[Edit { off: 40, old, new, len: 0 }]),
        Err(PatchError::OutOfBounds { idx: 0 })
    ));
    assert!(matches!(
        verify_edits(
            &tbl,
            &[Edit {
                off: usize::MAX - 1,
                old,
                new,
                len: 4,
            }]
        ),
        Err(PatchError::OutOfBounds { idx: 0 })
    ));
}

#[test]
fn valid_table_len_accepts_header_range_and_rejects_bad_lengths() {
    assert!(valid_table_len(HDR));
    assert!(valid_table_len(MAX_TABLE_LEN));
    assert!(!valid_table_len(0));
    assert!(!valid_table_len(HDR - 1));
    assert!(!valid_table_len(MAX_TABLE_LEN + 1));
    assert!(!valid_table_len(usize::MAX));
}

#[test]
fn apply_transaction_commits_two_tables() {
    let t1 = fake_table(b"SSDT", b"TxOne   ", &body_with_method());
    let t2 = fake_table(b"DSDT", b"TxTwo   ", &body_with_method());
    let d1 = parse(descriptor_for(&t1, "SSDT", "TxOne", 40, "a4030400", "a400a3a3").as_bytes())
        .unwrap();
    let d2 = parse(descriptor_for(&t2, "DSDT", "TxTwo", 40, "a4030400", "a400a3a3").as_bytes())
        .unwrap();
    let e1 = offset_edits(&d1[0]);
    let e2 = offset_edits(&d2[0]);
    let mut m1 = t1.clone();
    let mut m2 = t2.clone();
    let mut tables: [&mut [u8]; 2] = [&mut m1[..], &mut m2[..]];
    let sigs = [*b"SSDT", *b"DSDT"];
    apply_transaction(&mut tables, &sigs, &[e1, e2]).expect("both tables apply");
    assert_ne!(m1, t1);
    assert_ne!(m2, t2);
    assert!(checksum_ok(&m1));
    assert!(checksum_ok(&m2));
    assert_eq!(&m1[40..44], &[0xa4, 0x00, 0xa3, 0xa3]);
    assert_eq!(&m2[40..44], &[0xa4, 0x00, 0xa3, 0xa3]);
}

#[test]
fn apply_transaction_second_table_failure_rolls_back_first_and_second() {
    let t1 = fake_table(b"SSDT", b"TxOne   ", &body_with_method());
    let t2 = fake_table(b"DSDT", b"TxTwo   ", &body_with_method());
    let d1 = parse(descriptor_for(&t1, "SSDT", "TxOne", 40, "a4030400", "a400a3a3").as_bytes())
        .unwrap();
    let d2 = parse(descriptor_for(&t2, "DSDT", "TxTwo", 40, "a4030400", "a400a3a3").as_bytes())
        .unwrap();
    let e1 = offset_edits(&d1[0]);
    let e2 = offset_edits(&d2[0]);
    let mut m1 = t1.clone();
    let mut m2 = t2.clone();
    let mut tables: [&mut [u8]; 2] = [&mut m1[..], &mut m2[..]];
    // Wrong expected signature for table 2: table 1 applies cleanly, then
    // table 2's read-back fails. Both must be restored bit-for-bit.
    let sigs = [*b"SSDT", *b"XXXX"];
    let fail = apply_transaction(&mut tables, &sigs, &[e1, e2]).expect_err("second table fails");
    assert_eq!(fail.index, 1);
    assert_eq!(fail.error, PatchError::VerifyFailed);
    assert_eq!(fail.mutated, 2);
    assert!(fail.rollback_ok);
    assert_eq!(m1, t1);
    assert_eq!(m2, t2);
    assert!(checksum_ok(&m1));
    assert!(checksum_ok(&m2));
}

#[test]
fn apply_transaction_preverify_failure_mutates_nothing() {
    let t1 = fake_table(b"SSDT", b"TxOne   ", &body_with_method());
    let t2 = fake_table(b"DSDT", b"TxTwo   ", &body_with_method());
    let d1 = parse(descriptor_for(&t1, "SSDT", "TxOne", 40, "a4030400", "a400a3a3").as_bytes())
        .unwrap();
    // Mismatching old bytes in table 2 must be caught in pass 1 before
    // table 1 is touched.
    let d2_bad = parse(descriptor_for(&t2, "DSDT", "TxTwo", 40, "deadbeef", "a400a3a3").as_bytes())
        .unwrap();
    let e1 = offset_edits(&d1[0]);
    let e2 = offset_edits(&d2_bad[0]);
    let mut m1 = t1.clone();
    let mut m2 = t2.clone();
    let mut tables: [&mut [u8]; 2] = [&mut m1[..], &mut m2[..]];
    let sigs = [*b"SSDT", *b"DSDT"];
    let fail = apply_transaction(&mut tables, &sigs, &[e1, e2]).expect_err("preverify refuses");
    assert_eq!(fail.index, 1);
    assert_eq!(fail.error, PatchError::EditMismatch { idx: 0, off: 40 });
    assert_eq!(fail.mutated, 0);
    assert!(fail.rollback_ok);
    assert_eq!(m1, t1);
    assert_eq!(m2, t2);
}

#[test]
fn restore_verification_checks_full_table_hash_not_only_edits_and_checksum() {
    let tbl = fake_table(b"SSDT", b"AdlP_2MR", &body_with_method());
    let off = 36 + 4;
    let text = descriptor_for(&tbl, "SSDT", "AdlP_2MR", off, "a4030400", "a400a3a3");
    let descs = parse(text.as_bytes()).expect("parses");
    let edits = offset_edits(&descs[0]);
    let orig = sha256_of(&tbl);
    assert!(restore_matches_original(&orig, &tbl, &edits));
    let mut patched = tbl.clone();
    apply(&mut patched, &edits);
    rollback(&mut patched, &edits);
    assert!(restore_matches_original(&orig, &patched, &edits));
    // Drift a byte outside the edited range and re-fix the checksum: old
    // edit-bytes + checksum predicates still pass, but full SHA-256 differs.
    let mut drifted = tbl.clone();
    let drift_off = tbl.len() - 1;
    drifted[drift_off] ^= 0x55;
    fix_checksum(&mut drifted);
    assert!(verify_edits(&drifted, &edits).is_ok());
    assert!(checksum_ok(&drifted));
    assert!(!restore_matches_original(&orig, &drifted, &edits));
}

#[test]
fn descriptor_parser_rejects_non_acpi_namesegs() {
    let hash = "ab".repeat(32);
    let header = format!("table DSDT CB-01\nsha256 {hash}\n");
    for (label, edit) in [
        ("lowercase method", "edit method _off pick 1"),
        ("digit-leading method", "edit method 1OFF pick 1"),
        ("lowercase parent", "edit method _OFF parent pxp_ pick 1"),
        ("digit-leading parent", "edit method _OFF parent 1ABC pick 1"),
        ("lowercase call callee", "edit call poff in VDOF pick 1"),
    ] {
        let text = format!("{header}{edit}\n");
        assert!(
            matches!(parse_full(text.as_bytes()), Err(PatchError::Parse(_))),
            "must refuse: {label}"
        );
    }
    let good = format!("{header}edit method _OFF parent PXP_ pick 1\n");
    assert!(parse_full(good.as_bytes()).is_ok());
}

#[test]
fn descriptor_parser_strictness_rejects_trailing_duplicates_and_scan_descriptors() {
    let hash = "ab".repeat(32);
    let header = format!("table DSDT CB-01\nsha256 {hash}\n");
    let good = format!("{header}edit 40 aa bb\n");
    assert!(parse_full(good.as_bytes()).is_ok());
    for (label, text) in [
        ("trailing table token", format!("table DSDT CB-01 extra\nsha256 {hash}\nedit 40 aa bb\n")),
        ("trailing sha256 token", format!("table DSDT CB-01\nsha256 {hash} extra\nedit 40 aa bb\n")),
        ("duplicate sha256", format!("{header}sha256 {hash}\nedit 40 aa bb\n")),
        ("trailing mode token", format!("mode patch extra\n{header}edit 40 aa bb\n")),
        (
            "duplicate method pick",
            format!("{header}edit method _OFF pick 1 pick 2\n"),
        ),
        (
            "duplicate call pick",
            format!("{header}edit call POFF in VDOF pick 1 pick 2\n"),
        ),
        (
            "scan mode descriptor",
            format!("mode scan\n{header}edit 40 aa bb\n"),
        ),
        (
            "scan mode second table",
            format!("mode scan\n{header}edit 40 aa bb\ntable SSDT CB-02\nsha256 {hash}\nedit 40 aa bb\n"),
        ),
        (
            "all mode descriptor",
            format!("mode all\n{header}edit 40 aa bb\n"),
        ),
        (
            "d3 mode descriptor",
            format!("mode d3\n{header}edit 40 aa bb\n"),
        ),
        (
            "gc6 mode descriptor",
            format!("mode gc6\n{header}edit 40 aa bb\n"),
        ),
    ] {
        assert!(
            matches!(parse_full(text.as_bytes()), Err(PatchError::Parse(_))),
            "must refuse: {label}"
        );
    }
    // mode scan on its own stays descriptor-free and valid.
    assert_eq!(parse_full(b"mode scan\n").expect("scan mode parses").0, ArmMode::Scan);
}

#[test]
fn sanitize_meta_ascii_blocks_line_injection_and_keeps_printables() {
    // Q98: control/non-ASCII bytes in ACPI header metadata become '?'.
    let (s, changed) = sanitize_meta_ascii(b"X\nNOTE  ");
    assert!(changed);
    assert_eq!(s, "X?NOTE  ");
    let (s2, changed2) = sanitize_meta_ascii(b"TB01");
    assert!(!changed2);
    assert_eq!(s2, "TB01");
    let (s3, changed3) = sanitize_meta_ascii(b"A\x00\x7f\xffB");
    assert!(changed3);
    assert_eq!(s3, "A???B");
}
