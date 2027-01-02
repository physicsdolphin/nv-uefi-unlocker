//! Host-side tests for `loader/src/acpi_wake_core.rs` via `#[path]`.
//!
//! Synthetic DSDT/SSDT cases cover root-port _ADR resolution, existing GPU
//! child extension vs Device(SRBR) creation, power/private-name conflicts,
//! request/ECAM validation and the exact AML encodings emitted for the
//! `_PS0` replay. The tracked Z170-A DSDT is a real-table gold scan for the
//! `\_SB.PCI0.PEG0.PEGP` existing-child path.

extern crate alloc;

#[path = "../../loader/src/acpi_scan_core.rs"]
#[allow(dead_code, unused_imports)]
mod acpi_scan_core;
#[path = "../../loader/src/acpi_wake_core.rs"]
#[allow(dead_code)]
mod acpi_wake_core;

use acpi_wake_core::*;

fn pkg_len(content_len: usize) -> Vec<u8> {
    for k in 1..=4usize {
        let total = content_len + k;
        let limit = match k {
            1 => 63usize,
            2 => (1usize << 12) - 1,
            3 => (1usize << 20) - 1,
            _ => (1usize << 28) - 1,
        };
        if total <= limit {
            let mut out = Vec::new();
            if k == 1 {
                out.push((total as u8) & 0x3F);
            } else {
                out.push((((k - 1) as u8) << 6) | (total & 0x0F) as u8);
                for i in 1..k {
                    out.push(((total >> (4 + 8 * (i - 1))) & 0xFF) as u8);
                }
            }
            return out;
        }
    }
    panic!("content too large");
}

fn wrap(op: &[u8], content: &[u8]) -> Vec<u8> {
    let mut o = op.to_vec();
    o.extend_from_slice(&pkg_len(content.len()));
    o.extend_from_slice(content);
    o
}

fn enc_int(v: u64) -> Vec<u8> {
    if v == 0 {
        vec![0x00]
    } else if v == 1 {
        vec![0x01]
    } else if v <= 0xFF {
        vec![0x0A, v as u8]
    } else if v <= 0xFFFF {
        let mut o = vec![0x0B];
        o.extend_from_slice(&(v as u16).to_le_bytes());
        o
    } else if v <= 0xFFFF_FFFF {
        let mut o = vec![0x0C];
        o.extend_from_slice(&(v as u32).to_le_bytes());
        o
    } else {
        let mut o = vec![0x0E];
        o.extend_from_slice(&v.to_le_bytes());
        o
    }
}

fn abs_name(segs: &[&str]) -> Vec<u8> {
    let mut o = vec![b'\\'];
    if segs.len() == 2 {
        o.push(0x2E);
    } else {
        o.push(0x2F);
        o.push(segs.len() as u8);
    }
    for s in segs {
        assert_eq!(s.len(), 4);
        o.extend_from_slice(s.as_bytes());
    }
    o
}

fn name_num(name: &str, v: u64) -> Vec<u8> {
    let mut o = vec![0x08];
    o.extend_from_slice(name.as_bytes());
    o.extend_from_slice(&enc_int(v));
    o
}

fn device(name: &str, body: &[u8]) -> Vec<u8> {
    let mut content = name.as_bytes().to_vec();
    content.extend_from_slice(body);
    wrap(&[0x5B, 0x82], &content)
}

fn scope(segs: &[&str], body: &[u8]) -> Vec<u8> {
    let mut content = abs_name(segs);
    content.extend_from_slice(body);
    wrap(&[0x10], &content)
}

fn method(name: &str, body: &[u8]) -> Vec<u8> {
    let mut content = name.as_bytes().to_vec();
    content.push(0x08); // 0 args, Serialized
    content.extend_from_slice(body);
    wrap(&[0x14], &content)
}

fn acpi_table(sig: &[u8; 4], aml: &[u8]) -> Vec<u8> {
    let total = 36 + aml.len();
    let mut t = Vec::with_capacity(total);
    t.extend_from_slice(sig);
    t.extend_from_slice(&(total as u32).to_le_bytes());
    t.push(2);
    t.push(0);
    t.extend_from_slice(b"TESTID");
    t.extend_from_slice(b"TESTTBL1");
    t.extend_from_slice(&1u32.to_le_bytes());
    t.extend_from_slice(b"TEST");
    t.extend_from_slice(&1u32.to_le_bytes());
    assert_eq!(t.len(), 36);
    t.extend_from_slice(aml);
    t[9] = 0;
    let sum = t.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    t[9] = sum.wrapping_neg();
    assert_eq!(t.iter().fold(0u8, |a, &b| a.wrapping_add(b)), 0);
    t
}

fn dsdt(aml: &[u8]) -> Vec<u8> {
    acpi_table(b"DSDT", aml)
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

fn base_req() -> WakeRequest {
    WakeRequest {
        ecam_dev_base: 0xF000_0000,
        slot_dev: 3,
        slot_fun: 1,
        gpu_dev: 0,
        gpu_fun: 0,
        vendor: 0x10de,
        device: 0x1e84,
        select: 13, // 8 GiB (1 MiB << 13)
        advertise: 7, // top size_idx 13
    }
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    let mut v = Vec::new();
    for p in parts {
        v.extend_from_slice(p);
    }
    v
}

fn plan_with(tables: &[Vec<u8>], req: &WakeRequest) -> Result<WakePlan, String> {
    let slices: Vec<&[u8]> = tables.iter().map(|v| v.as_slice()).collect();
    plan_wake(&slices, req)
}

fn plan_dsdt(t: &[u8], req: &WakeRequest) -> Result<WakePlan, String> {
    plan_with(&[t.to_vec()], req)
}

#[test]
fn creates_srbr_under_amd_style_slot_and_encodes_pair() {
    // Board has the root port GPP8 but no own GPU child object: the SSDT
    // adds Device(SRBR) with _ADR Zero.
    let gpp8 = device("GPP8", &name_num("_ADR", 0x0003_0001));
    let t = dsdt(&scope(&["_SB_", "PCI0"], &gpp8));
    let req = base_req();
    let p = plan_dsdt(&t, &req).expect("plan");
    assert!(!p.extends_existing);
    assert_eq!(
        p.slot_path,
        vec![String::from("_SB_"), String::from("PCI0"), String::from("GPP8")]
    );
    assert_eq!(p.scope_path, p.slot_path);
    assert_eq!(p.gpu_adr, 0);
    assert_eq!(p.ecam_dev_base, 0xF000_0000);
    assert_eq!(&p.ssdt[..4], b"SSDT");
    assert_eq!(u32::from_le_bytes(p.ssdt[4..8].try_into().unwrap()) as usize, p.ssdt.len());
    assert_eq!(p.ssdt.iter().fold(0u8, |a, &b| a.wrapping_add(b)), 0);
    assert_eq!(&p.ssdt[16..24], b"NVUFWAKE");
    // Scope (\_SB_.PCI0.GPP8) + Device(SRBR)
    assert!(contains(&p.ssdt, &[b'\\', 0x2F, 3, b'_', b'S', b'B', b'_', b'P', b'C', b'I', b'0', b'G', b'P', b'P', b'8']));
    assert!(contains(&p.ssdt, b"SRBR"));
    assert!(contains(&p.ssdt, b"_ADR\x00"));
    // RCRD @ base, 4 bytes; RCMD @ base+4, 2 bytes; RSTR @ base+0x610, 4;
    // RBAR @ base+0xbbc, 8.
    assert!(contains(&p.ssdt, &[0x5B, 0x80, b'R', b'C', b'R', b'D', 0x00, 0x0C, 0x00, 0x00, 0x00, 0xF0, 0x0A, 4]));
    assert!(contains(&p.ssdt, &[0x5B, 0x80, b'R', b'C', b'M', b'D', 0x00, 0x0C, 0x04, 0x00, 0x00, 0xF0, 0x0A, 2]));
    assert!(contains(&p.ssdt, &[0x5B, 0x80, b'R', b'S', b'T', b'R', 0x00, 0x0C, 0x10, 0x06, 0x00, 0xF0, 0x0A, 4]));
    assert!(contains(&p.ssdt, &[0x5B, 0x80, b'R', b'B', b'A', b'R', 0x00, 0x0C, 0xBC, 0x0B, 0x00, 0xF0, 0x0A, 8]));
    // Fields: DWord/Word access + bit widths 32/16/32.
    assert!(contains(&p.ssdt, b"RCRD\x03RIDS\x20"));
    assert!(contains(&p.ssdt, b"RCMD\x02RCOM\x10"));
    assert!(contains(&p.ssdt, b"RSTR\x03ROVR\x20"));
    assert!(contains(&p.ssdt, b"RBAR\x03RSIZ\x20RCTL\x20"));
    // ID = 0x1e84_10de, select field 0x0d00, override 0x0b80, size bit
    // 1<<(13+4)=0x00020000, RCTL mask 0x1f00, override mask !0xF80.
    assert!(contains(&p.ssdt, &[0x0C, 0xDE, 0x10, 0x84, 0x1E]));
    assert!(contains(&p.ssdt, &enc_int(0x0D00)));
    assert!(contains(&p.ssdt, &enc_int(0x0B80)));
    assert!(contains(&p.ssdt, &enc_int(0x20000)));
    assert!(contains(&p.ssdt, &enc_int(0x1F00)));
    assert!(contains(&p.ssdt, &enc_int((!0xF80u32) as u64)));
    assert!(contains(&p.ssdt, &cat(&[b"RCOM", &enc_int(0xFFFD)])));
    // _PS0 serialized + empty paired _PS3.
    assert!(contains(&p.ssdt, b"_PS0"));
    assert!(contains(&p.ssdt, &[0x14, 0x06, b'_', b'P', b'S', b'3', 0x08]));
}

#[test]
fn extends_existing_gpu_child_without_creating_srbr() {
    let peg0 = device(
        "PEG0",
        &cat(&[
            &name_num("_ADR", 0x0001_0000),
            &device("PEGP", &name_num("_ADR", 0)),
        ]),
    );
    let peg1 = device(
        "PEG1",
        &cat(&[
            &name_num("_ADR", 0x0001_0001),
            &device("PEGP", &name_num("_ADR", 0)),
        ]),
    );
    let t = dsdt(&scope(&["_SB_", "PCI0"], &cat(&[&peg0, &peg1])));
    let mut req = base_req();
    req.slot_dev = 1;
    req.slot_fun = 0;
    let p = plan_dsdt(&t, &req).expect("plan");
    assert!(p.extends_existing);
    assert_eq!(
        p.scope_path,
        vec![
            String::from("_SB_"),
            String::from("PCI0"),
            String::from("PEG0"),
            String::from("PEGP")
        ]
    );
    assert!(!contains(&p.ssdt, b"SRBR"));
    assert!(contains(&p.ssdt, &[b'\\', 0x2F, 4, b'_', b'S', b'B', b'_', b'P', b'C', b'I', b'0', b'P', b'E', b'G', b'0', b'P', b'E', b'G', b'P']));
    // No _ADR name object is added when extending the board's device.
    assert!(!contains(&p.ssdt, b"_ADR\x00"));
}

#[test]
fn existing_child_power_methods_refuse() {
    let child = device("PEGP", &name_num("_ADR", 0));
    let peg0 = device(
        "PEG0",
        &cat(&[
            &name_num("_ADR", 0x0001_0000),
            &child,
            &method("_PR3", &[0xA4, 0x00]),
        ]),
    );
    // _PR3 placed on PEG0 is outside the PEGP subtree: still allowed.
    let t = dsdt(&scope(&["_SB_", "PCI0"], &peg0));
    let mut req = base_req();
    req.slot_dev = 1;
    req.slot_fun = 0;
    let p = plan_dsdt(&t, &req).expect("PEG0 _PR3 does not conflict with PEGP");
    assert!(p.extends_existing);

    // A method inside the extended GPU device refuses.
    let pegp = device(
        "PEGP",
        &cat(&[&name_num("_ADR", 0), &method("_PS0", &[0xA4, 0x00])]),
    );
    let peg0 = device(
        "PEG0",
        &cat(&[&name_num("_ADR", 0x0001_0000), &pegp]),
    );
    let t = dsdt(&scope(&["_SB_", "PCI0"], &peg0));
    let e = plan_dsdt(&t, &req).expect_err("_PS0 conflict");
    assert!(e.contains("_PS0"), "err: {e}");

    // A Name (non-method) power token in the existing child body refuses too.
    let pegp = device(
        "PEGP",
        &cat(&[&name_num("_ADR", 0), &name_num("_OFF", 0)]),
    );
    let peg0 = device(
        "PEG0",
        &cat(&[&name_num("_ADR", 0x0001_0000), &pegp]),
    );
    let t = dsdt(&scope(&["_SB_", "PCI0"], &peg0));
    let e = plan_dsdt(&t, &req).expect_err("_OFF conflict");
    assert!(e.contains("_OFF"), "err: {e}");
}

#[test]
fn private_name_conflicts_refuse() {
    let gpp8 = device(
        "GPP8",
        &cat(&[&name_num("_ADR", 0x0003_0001), &name_num("RCRD", 0)]),
    );
    let t = dsdt(&scope(&["_SB_", "PCI0"], &gpp8));
    let e = plan_dsdt(&t, &base_req()).expect_err("RCRD conflict");
    assert!(e.contains("RCRD"), "err: {e}");

    // Device SRBR already present elsewhere is refused when we must create one.
    let gpp8 = device("GPP8", &name_num("_ADR", 0x0003_0001));
    let other = device("SRBR", &name_num("_ADR", 0));
    let t = dsdt(&scope(&["_SB_", "PCI0"], &cat(&[&gpp8, &other])));
    let e = plan_dsdt(&t, &base_req()).expect_err("SRBR conflict");
    assert!(e.contains("SRBR"), "err: {e}");
}

#[test]
fn slot_resolution_missing_ambiguous_and_non_sb_refuse() {
    // Missing slot _ADR.
    let t = dsdt(&scope(&["_SB_", "PCI0"], &device("GPP8", &name_num("_ADR", 0x0003_0000))));
    let e = plan_dsdt(&t, &base_req()).expect_err("missing slot");
    assert!(e.contains("no ACPI device scope"), "err: {e}");

    // Two scopes with the same _ADR.
    let a = device("GPP8", &name_num("_ADR", 0x0003_0001));
    let b = device("GPP9", &name_num("_ADR", 0x0003_0001));
    let t = dsdt(&scope(&["_SB_", "PCI0"], &cat(&[&a, &b])));
    let e = plan_dsdt(&t, &base_req()).expect_err("ambiguous");
    assert!(e.contains("multiple ACPI scopes"), "err: {e}");

    // Path outside \_SB.
    let t = dsdt(&scope(&["_GPE"], &device("GPP8", &name_num("_ADR", 0x0003_0001))));
    let e = plan_dsdt(&t, &base_req()).expect_err("non-SB");
    assert!(e.contains("\\_SB descendant"), "err: {e}");

    // Two children matching the GPU _ADR under the same slot.
    let gpp8 = device(
        "GPP8",
        &cat(&[
            &name_num("_ADR", 0x0003_0001),
            &device("PEGP", &name_num("_ADR", 0)),
            &device("NVGP", &name_num("_ADR", 0)),
        ]),
    );
    let t = dsdt(&scope(&["_SB_", "PCI0"], &gpp8));
    let e = plan_dsdt(&t, &base_req()).expect_err("ambiguous child");
    assert!(e.contains("multiple child scopes"), "err: {e}");
}

#[test]
fn request_and_table_validation() {
    let gpp8 = device("GPP8", &name_num("_ADR", 0x0003_0001));
    let t = dsdt(&scope(&["_SB_", "PCI0"], &gpp8));

    let mut r = base_req();
    r.ecam_dev_base = 0xF000_0001;
    assert!(plan_dsdt(&t, &r).expect_err("unaligned").contains("not 4 KiB aligned"));

    r = base_req();
    r.ecam_dev_base = 0x1_0000_0000;
    assert!(plan_dsdt(&t, &r).expect_err(">=4G").contains("4 GiB"));

    r = base_req();
    r.select = 0;
    assert!(plan_dsdt(&t, &r).expect_err("select0").contains("outside wake-table domain"));

    r = base_req();
    r.select = 20;
    assert!(plan_dsdt(&t, &r).expect_err("select20").contains("outside wake-table domain"));

    r = base_req();
    r.advertise = 16;
    assert!(plan_dsdt(&t, &r).expect_err("adv16").contains("outside 0..=15"));

    r = base_req();
    r.select = 13;
    r.advertise = 6; // top 12 < select 13
    assert!(plan_dsdt(&t, &r).expect_err("inconsistent").contains("exceeds advertised top"));

    r = base_req();
    r.vendor = 0;
    assert!(plan_dsdt(&t, &r).expect_err("vendor").contains("vendor/device"));

    // Bad table checksum / length refused.
    let mut bad = t.clone();
    bad[9] ^= 1;
    assert!(plan_dsdt(&bad, &base_req()).expect_err("checksum").contains("checksum bad"));
    let mut badlen = t.clone();
    badlen[4] = badlen[4].wrapping_add(1);
    assert!(plan_dsdt(&badlen, &base_req()).expect_err("length").contains("header length"));

    // No DSDT / multiple DSDT.
    let ssdt = acpi_table(b"SSDT", &scope(&["_SB_", "PCI0"], &gpp8));
    let e = plan_with(&[ssdt.clone()], &base_req()).expect_err("no dsdt");
    assert!(e.contains("no DSDT"), "err: {e}");
    let e = plan_with(&[t.clone(), t.clone()], &base_req()).expect_err("two dsdt");
    assert!(e.contains("multiple DSDTs"), "err: {e}");
    // One DSDT + unrelated SSDT is accepted.
    assert!(plan_with(&[t, ssdt], &base_req()).is_ok());
}

#[test]
fn advertise_zero_skips_override_region_and_custom_override_encodes() {
    let gpp8 = device("GPP8", &name_num("_ADR", 0x0003_0001));
    let t = dsdt(&scope(&["_SB_", "PCI0"], &gpp8));

    let mut r = base_req();
    r.advertise = 0;
    let p = plan_dsdt(&t, &r).expect("adv0 plan");
    assert!(!contains(&p.ssdt, b"RSTR"));
    assert!(!contains(&p.ssdt, b"ROVR"));
    assert!(contains(&p.ssdt, b"RBAR\x03RSIZ\x20RCTL\x20"));

    // select 11 (2 GiB), advertise 9 (top 15 = 32 GiB): 0x610 override 0xC80.
    r = base_req();
    r.select = 11;
    r.advertise = 9;
    let p = plan_dsdt(&t, &r).expect("adv9 plan");
    assert!(contains(&p.ssdt, &enc_int(0xC80)));
    assert!(contains(&p.ssdt, &enc_int(0xB00)));
    assert!(contains(&p.ssdt, &enc_int(0x8000))); // 1<<(11+4)
}

#[test]
fn gold_z170_dsdt_resolves_peg0_pegp() {
    let raw = include_bytes!("../../docs/evidence/tu106-1f07-acpi-dump/dsdt.aml");
    let mut req = base_req();
    req.slot_dev = 1;
    req.slot_fun = 0;
    req.device = 0x1f07;
    let p = plan_with(&[raw.to_vec()], &req).expect("Z170-A PEG0 plan");
    assert!(p.extends_existing);
    assert_eq!(
        p.scope_path,
        vec![
            String::from("_SB_"),
            String::from("PCI0"),
            String::from("PEG0"),
            String::from("PEGP")
        ]
    );
    assert!(!contains(&p.ssdt, b"SRBR"));
}
