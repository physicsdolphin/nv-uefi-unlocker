//! Host-side tests for `loader/src/acpi_scan_core.rs` via `#[path]`
//! (same trick as acpi_patch.rs). Synthetic tables cover the structural
//! rules; the tracked TU106 dump pins the real-machine ground truth
//! (docs/evidence/tu106-1f07-acpi-dump, PG00._OFF @0x5df..0x5f8).

extern crate alloc;

#[path = "../../loader/src/acpi_scan_core.rs"]
#[allow(dead_code, unused_imports)]
mod acpi_scan_core;
#[path = "../../loader/src/acpi_patch_core.rs"]
#[allow(dead_code)]
mod acpi_patch_core;
#[path = "../../loader/src/acpi_auto_core.rs"]
#[allow(dead_code)]
mod acpi_auto_core;
use acpi_scan_core::{classify, ScanError, TableScan};

/// Concatenate byte-slice parts (arrays of Vec don't concat directly).
fn cat(parts: &[&[u8]]) -> Vec<u8> {
    let mut v = Vec::new();
    for p in parts {
        v.extend_from_slice(p);
    }
    v
}

/// Y9000K 19-table corpus: prefer the local working copy when present,
/// else fall back to the tracked evidence snapshot (same table bytes,
/// sha256-pinned) so tests never silently skip on a clean checkout.
fn y9000k_corpus_dir() -> std::path::PathBuf {
    let local = std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../.y9000k-acpi-hybrid/acpi"
    ));
    if local.is_dir() {
        return local;
    }
    let tracked = std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/evidence/acpi-patch-y9000k-331/round3-success-20261215/acpi"
    ));
    assert!(tracked.is_dir(), "tracked Y9000K corpus missing: {tracked:?}");
    tracked
}

fn load_y9000k_tables() -> Vec<TableScan> {
    let base = y9000k_corpus_dir();
    let mut files: Vec<_> = std::fs::read_dir(&base)
        .unwrap_or_else(|e| panic!("Y9000K corpus dir read failed: {base:?}: {e:?}"))
        .map(|e| e.unwrap().path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
            n.ends_with(".aml") && (n.starts_with("dsdt") || n.starts_with("ssdt"))
        })
        .collect();
    files.sort();
    assert_eq!(files.len(), 19, "Y9000K corpus table count");
    files
        .iter()
        .map(|f| TableScan::new(std::fs::read(f).expect("read aml")).expect("table ok"))
        .collect()
}

// ---------------------------------------------------------------------------
// Synthetic table builder
// ---------------------------------------------------------------------------

fn seg(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

fn pkg1(payload: &[u8]) -> Vec<u8> {
    assert!(payload.len() + 1 <= 0x3F);
    let mut v = vec![(payload.len() + 1) as u8];
    v.extend_from_slice(payload);
    v
}

/// Header: sig(4) len(4) rev(1) cksum(1) oemid(6) oemtid(8) oemrev(4)
/// creator(4) creatorrev(4) = 36; checksum fixed so the table is valid.
fn header(sig: &[u8; 4], body_len: usize) -> Vec<u8> {
    let mut h = Vec::new();
    h.extend_from_slice(sig);
    h.extend_from_slice(&((36 + body_len) as u32).to_le_bytes());
    h.push(2); // revision
    h.push(0); // checksum placeholder
    h.extend_from_slice(b"TEST  "); // OEMID (6)
    h.extend_from_slice(b"TB01    "); // OEM table id (8)
    h.extend_from_slice(&1u32.to_le_bytes());
    h.extend_from_slice(b"INTL");
    h.extend_from_slice(&0u32.to_le_bytes());
    let sum = h.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    h[9] = sum.wrapping_neg();
    h
}

fn method(name: &str, body: &[u8]) -> Vec<u8> {
    let mut m = vec![0x14];
    m.extend_from_slice(&pkg1(&[name.as_bytes(), &[0x00], body].concat()));
    m
}

fn power_res(name: &str, body: &[u8]) -> Vec<u8> {
    let mut pr = vec![0x5B, 0x84];
    pr.extend_from_slice(&pkg1(&[name.as_bytes(), &[0x00], &[0x00, 0x00], body].concat()));
    pr
}

/// Multi-seg scope with a trailing absolute name (\_SB.PCI0.PEGx form).
fn scope_abs(path_segs: &[&str], body: &[u8]) -> Vec<u8> {
    // Multi-seg scopes carry RootChar+MultiName (absolute); single-seg
    // scopes are relative NameSegs, as nested scopes are in real tables.
    let mut name = Vec::new();
    if path_segs.len() == 1 {
        name.extend_from_slice(&seg(path_segs[0]));
    } else {
        name.extend_from_slice(&[0x5C, 0x2F, path_segs.len() as u8]);
        for s in path_segs {
            name.extend_from_slice(&seg(s));
        }
    }
    let mut sc = vec![0x10];
    sc.extend_from_slice(&pkg1(&cat(&[&name, body])));
    sc
}

// Helpers for L1 call-edge synthetic tables.
fn call_name(parents: usize, segs: &[&str]) -> Vec<u8> {
    let mut v = vec![0x5E; parents];
    if segs.len() == 1 {
        v.extend_from_slice(segs[0].as_bytes());
    } else if segs.len() == 2 {
        v.push(0x2E);
        for s in segs {
            v.extend_from_slice(s.as_bytes());
        }
    } else {
        v.push(0x2F);
        v.push(segs.len() as u8);
        for s in segs {
            v.extend_from_slice(s.as_bytes());
        }
    }
    v
}

fn call_name_abs(segs: &[&str]) -> Vec<u8> {
    let mut v = vec![0x5C];
    if segs.len() == 1 {
        v.extend_from_slice(segs[0].as_bytes());
    } else if segs.len() == 2 {
        v.push(0x2E);
        for s in segs {
            v.extend_from_slice(s.as_bytes());
        }
    } else {
        v.push(0x2F);
        v.push(segs.len() as u8);
        for s in segs {
            v.extend_from_slice(s.as_bytes());
        }
    }
    v
}

fn external_method(segs: &[&str], argc: u8) -> Vec<u8> {
    let mut v = vec![0x15, 0x5C, 0x2F, segs.len() as u8];
    for s in segs {
        v.extend_from_slice(s.as_bytes());
    }
    v.push(8); // MethodObj
    v.push(argc);
    v
}

fn device(name: &str, body: &[u8]) -> Vec<u8> {
    let mut d = vec![0x5B, 0x82];
    d.extend_from_slice(&pkg1(&cat(&[name.as_bytes(), body])));
    d
}

/// Method with a raw NameString (rooted / parent-prefixed / qualified).
fn method_raw_name(name_bytes: &[u8], body: &[u8]) -> Vec<u8> {
    let mut payload = name_bytes.to_vec();
    payload.push(0x00);
    payload.extend_from_slice(body);
    let mut m = vec![0x14];
    m.extend_from_slice(&pkg1(&payload));
    m
}

/// Scope with a raw NameString (used for Scope(\) and ^ prefixes).
fn scope_raw(name_bytes: &[u8], body: &[u8]) -> Vec<u8> {
    let mut sc = vec![0x10];
    sc.extend_from_slice(&pkg1(&cat(&[name_bytes, body])));
    sc
}

/// Rooted multi-seg NameString (\_SB_.PC00 etc).
fn rooted_name(segs: &[&str]) -> Vec<u8> {
    let mut v = vec![0x5C, 0x2F, segs.len() as u8];
    for s in segs {
        v.extend_from_slice(s.as_bytes());
    }
    v
}

fn external_obj(segs: &[&str], typ: u8, argc: u8) -> Vec<u8> {
    let mut v = vec![0x15];
    v.extend_from_slice(&rooted_name(segs));
    v.push(typ);
    v.push(argc);
    v
}

fn if_zero(body: &[u8]) -> Vec<u8> {
    let mut v = vec![0xA0];
    v.extend_from_slice(&pkg1(&cat(&[&[0x00u8], body])));
    v
}

fn name_dword(name: &str, v: u32) -> Vec<u8> {
    let mut n = vec![0x08];
    n.extend_from_slice(&seg(name));
    n.extend_from_slice(&[0x0C]);
    n.extend_from_slice(&v.to_le_bytes());
    n
}

fn name_value(name: &str, value: &[u8]) -> Vec<u8> {
    let mut n = vec![0x08];
    n.extend_from_slice(&seg(name));
    n.extend_from_slice(value);
    n
}

/// Q65: fake Name(_ADR, Dword) bytes inside a Buffer, String, Method body or
/// a Package's Buffer element must not create a GPU anchor.
fn build_fake_named_table() -> Vec<u8> {
    let fake = name_dword("_ADR", 0x0001_0000);
    let mut buf = vec![0x11u8];
    buf.extend_from_slice(&pkg1(&fake));
    let buf_name = name_value("BUF0", &buf);
    let mut strv = vec![0x0Du8];
    strv.extend_from_slice(&fake);
    strv.push(0x00);
    let str_name = name_value("STR0", &strv);
    let fake_method = method("METH", &fake);
    let inner_buf = {
        let mut v = vec![0x11u8];
        v.extend_from_slice(&pkg1(&[0x0C, 0x00, 0x00, 0x01, 0x00]));
        v
    };
    let mut pkg_payload = vec![1u8];
    pkg_payload.extend_from_slice(&inner_buf);
    let mut pkg_op = vec![0x12u8];
    pkg_op.extend_from_slice(&pkg1(&pkg_payload));
    let pkg_name = name_value("_ADR", &pkg_op);
    let body = cat(&[
        &scope_abs(&["_SB_", "PCI0", "DEV0"], &buf_name),
        &scope_abs(&["_SB_", "PCI0", "DEV1"], &str_name),
        &scope_abs(&["_SB_", "PCI0", "DEV2"], &fake_method),
        &scope_abs(&["_SB_", "PCI0", "DEV3"], &pkg_name),
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    acpi_patch_core::fix_checksum(&mut t);
    t
}

fn build_multi_adr_scopes(prefix: u8, count: usize, off_in_last: bool) -> Vec<u8> {
    let mut body = Vec::new();
    for i in 0..count {
        let name = format!("{}{:03X}", char::from(prefix), i);
        let mut content = name_dword("_ADR", 0x0001_0000);
        if off_in_last && i + 1 == count {
            content.extend_from_slice(&power_res("PXP_", &method("_OFF", &[0xA4, 0x01])));
        }
        body.extend_from_slice(&scope_abs(&["_SB_", "PCI0", &name], &content));
    }
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    acpi_patch_core::fix_checksum(&mut t);
    t
}

fn method_adr_const(v: u32) -> Vec<u8> {
    // Method(_ADR) { Local0 = const; Return(Local0) } - Insyde form:
    // body = 70 0C <v> 60   (Store(DwordConst, Local0)) + A4 60 (Return Local0)
    let mut body = vec![0x70, 0x0C];
    body.extend_from_slice(&v.to_le_bytes());
    body.push(0x60); // Local0
    body.extend_from_slice(&[0xA4, 0x60]);
    method("_ADR", &body)
}

/// The canonical synthetic: Scope(\_SB.PCI0.PEG1) with _ADR 0x10000,
/// PowerResource(PXP_) containing Method(_OFF) with PGOF evidence.
fn build_gpu_table() -> Vec<u8> {
    let off_body = {
        let mut b = vec![0x74, 0x0A, 0x02]; // If (..) 2-byte lead - evidence target
        b.extend_from_slice(&seg("PGOF"));
        b.extend_from_slice(&[0x0A, 0x00]);
        b
    };
    let off_m = method("_OFF", &off_body);
    let pr = power_res("PXP_", &off_m);
    let adr = name_dword("_ADR", 0x0001_0000);
    let scope = scope_abs(&["_SB_", "PCI0", "PEG1"], &cat(&[&pr, &adr]));
    let body = scope;
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    t
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn table_scan_refuses_header_length_mismatch() {
    let mut t = build_gpu_table();
    let len = u32::from_le_bytes(t[4..8].try_into().unwrap());
    t[4..8].copy_from_slice(&(len + 4).to_le_bytes());
    assert!(matches!(
        TableScan::new(t),
        Err(ScanError::Degrade("table header length != buffer length"))
    ));
}

#[test]
fn raw_named_scan_cap_flags_table_truncated() {
    let mut body = Vec::with_capacity(16385 * 10);
    for _ in 0..16385 {
        body.push(0x08);
        body.extend_from_slice(b"AAAA");
        body.push(0x0C);
        body.extend_from_slice(&1u32.to_le_bytes());
    }
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let scan = TableScan::new(t).expect("capped table parses");
    assert!(scan.adr_truncated, "raw named scan must flag MAX_NAMED_NAMES");
}

#[test]
fn raw_fake_name_in_opaque_payloads_does_not_anchor() {
    let t = TableScan::new(build_fake_named_table()).expect("table ok");
    assert!(t.adr_map().is_empty(), "fake Name(_ADR) entered adr_map: {:?}", t.adr_map());
    let mut tables = vec![t];
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(cls.targets.is_empty(), "targets: {:?}", cls.targets);
    assert!(
        cls.notes.iter().any(|n| n.contains("no GPU anchor")),
        "notes: {:?}",
        cls.notes
    );
}

#[test]
fn adr_map_cap_sets_truncation_and_classification_refuses() {
    // 257 distinct scopes -> MAX_ADR_ENTRIES=256 drops the last key.
    let mut body = Vec::new();
    for i in 0..257usize {
        let name = format!("S{i:03X}");
        let val = if i == 1 { 0x0001_0000 } else { ((i as u32) + 2) << 16 };
        body.extend_from_slice(&scope_abs(
            &["_SB_", "PCI0", &name],
            &name_dword("_ADR", val),
        ));
    }
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    acpi_patch_core::fix_checksum(&mut t);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    // Q76: truncation is precomputed by TableScan::new, before any
    // adr_map()/classification caller runs.
    assert!(tables[0].adr_map_truncated(), "precomputed adr_map cap flag");
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(cls.truncated, "adr_map cap must refuse: {:?}", cls.notes);
    assert!(cls.targets.is_empty());
    assert!(tables[0].adr_map_truncated());
    assert!(
        cls.notes.iter().any(|n| n.contains("MAX_ADR_ENTRIES")),
        "notes: {:?}",
        cls.notes
    );
}

#[test]
fn anchor_cap_is_raised_and_warns_without_refusing() {
    // 40 anchors (> old MAX_TARGETS 32) + 230 more = 270 > MAX_ANCHORS 256.
    let t1 = TableScan::new(build_multi_adr_scopes(b'S', 40, true)).expect("t1 ok");
    let t2 = TableScan::new(build_multi_adr_scopes(b'T', 230, false)).expect("t2 ok");
    let mut tables = vec![t1, t2];
    let anchors = acpi_scan_core::find_anchors_buses(&tables, &[1]);
    assert_eq!(anchors.strong_paths.len(), acpi_scan_core::MAX_ANCHORS);
    assert!(anchors.warning.as_deref().unwrap_or("").contains("MAX_ANCHORS"));
    // The 40th S-scope (old cap would have dropped it) is retained.
    assert!(anchors
        .strong_paths
        .iter()
        .any(|p| p.last().map(|x| x.as_str()) == Some("S027")),
        "paths sample: {:?}", anchors.strong_paths.iter().take(50).collect::<Vec<_>>());
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(!cls.truncated, "anchor cap must warn, not refuse: {:?}", cls.notes);
    assert_eq!(cls.targets.len(), 1, "classification continues: {:?}", cls.notes);
    assert!(
        cls.notes.iter().any(|n| n.contains("MAX_ANCHORS")),
        "notes: {:?}",
        cls.notes
    );
}

#[test]
fn multi_gpu_anchor_classifies_each_enumerated_bus() {
    let off_body = {
        let mut b = vec![0x74, 0x0A, 0x02];
        b.extend_from_slice(&seg("PGOF"));
        b.extend_from_slice(&[0x0A, 0x00]);
        b
    };
    let s1 = scope_abs(
        &["_SB_", "PCI0", "PEG1"],
        &cat(&[
            &power_res("PXP_", &method("_OFF", &off_body)),
            &name_dword("_ADR", 0x0001_0000),
        ]),
    );
    let s2 = scope_abs(
        &["_SB_", "PCI0", "PEG2"],
        &cat(&[
            &power_res("PXQ_", &method("_OFF", &off_body)),
            &name_dword("_ADR", 0x0002_0000),
        ]),
    );
    let body = cat(&[&s1, &s2]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let mut t = TableScan::new(t).expect("table ok");
    let one = acpi_scan_core::classify_checked_buses(std::slice::from_mut(&mut t), &[1]);
    assert_eq!(one.targets.len(), 1, "one bus anchors one GPU: {:?}", one.notes);
    let both = acpi_scan_core::classify_checked_buses(std::slice::from_mut(&mut t), &[1, 2]);
    assert_eq!(both.targets.len(), 2, "two buses anchor both GPUs: {:?}", both.notes);
    assert!(both.targets.iter().any(|x| x.parent.as_deref() == Some("PXP_")));
    assert!(both.targets.iter().any(|x| x.parent.as_deref() == Some("PXQ_")));
}

#[test]
fn synthetic_walk_anchor_classify() {
    let t = TableScan::new(build_gpu_table()).expect("table ok");
    assert_eq!(t.container_of(0), None);
    let adr = t.adr_map();
    let want_key: Vec<String> = vec![
        String::from("_SB_"),
        String::from("PCI0"),
        String::from("PEG1"),
    ];
    assert!(
        adr.iter().any(|(k, v)| *k == want_key && v == &vec![0x10000u64]),
        "adr_map: {adr:?}"
    );
    let (targets, notes) = classify(&mut [t], 1);
    eprintln!("TARGETS: {targets:?}");
    eprintln!("NOTES: {notes:?}");
    assert_eq!(targets.len(), 1, "targets: {targets:?} notes: {notes:?}");
    let r = &targets[0];
    assert_eq!(r.rule, b'a');
    assert_eq!(r.name, "_OFF");
    assert_eq!(r.parent.as_deref(), Some("PXP_"));
    assert_eq!(r.pick, 1);
    assert!(r.evidence.contains(&"PGOF"), "evidence: {r:?}");
}

#[test]
fn synthetic_method_adr_form_anchors() {
    // PEG1 declared with Method(_ADR) returning a single const - the
    // Insyde default-port form (Y9000K dsdt 5452/5471).
    let off_body = {
        let mut b = vec![0x74, 0x0A, 0x02];
        b.extend_from_slice(&seg("PGOF"));
        b.extend_from_slice(&[0x0A, 0x00]);
        b
    };
    let pr = power_res("PXP_", &method("_OFF", &off_body));
    let adr = method_adr_const(0x0001_0000);
    let scope = scope_abs(&["_SB_", "PCI0", "PEG1"], &cat(&[&pr, &adr]));
    let mut t = header(b"SSDT", scope.len());
    t.extend_from_slice(&scope);
    let t = TableScan::new(t).expect("table ok");
    let adr = t.adr_map();
    let want_key: Vec<String> = vec![
        String::from("_SB_"),
        String::from("PCI0"),
        String::from("PEG1"),
    ];
    assert!(
        adr.iter().any(|(k, v)| *k == want_key && v == &vec![0x10000u64]),
        "method-adr form not extracted: {adr:?}"
    );
    let (targets, _) = classify(&mut [t], 1);
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].pick, 1);
}

#[test]
fn synthetic_vmd_port_collision_refused() {
    // Two scopes named ...PEG1: the real root port (with the matching
    // _ADR) and a VMD-remapped NVMe port (no _ADR). Only the real one's
    // PowerResource may be targeted.
    let off_body = {
        let mut b = vec![0x74, 0x0A, 0x02];
        b.extend_from_slice(&seg("PGOF"));
        b.extend_from_slice(&[0x0A, 0x00]);
        b
    };
    let pr = power_res("PXP_", &method("_OFF", &off_body));
    let adr = name_dword("_ADR", 0x0001_0000);
    let real = scope_abs(&["_SB_", "PC00", "PEG1"], &cat(&[&pr, &adr]));
    // VMD subtree: Scope(\_SB.PC00.VMD0.PEG1) with an NVMe-ish PR (NVPR)
    let nvpr = power_res(
        "NVPR",
        &method("_OFF", &[0x74, 0x0A, 0x02, b'V', b'G', b'C', b'6', 0x0A, 0x00]),
    );
    let vmd_inner = scope_abs(&["PEG1"], &nvpr);
    let vmd = scope_abs(&["_SB_", "PC00", "VMD0"], &vmd_inner);
    let body = [real, vmd].concat();
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let t = TableScan::new(t).expect("table ok");
    let (targets, notes) = classify(&mut [t], 1);
    assert_eq!(targets.len(), 1, "targets: {targets:?}");
    assert_eq!(targets[0].parent.as_deref(), Some("PXP_"));
    // the NVPR refusal is logged
    assert!(
        notes.iter().any(|n| n.contains("NVPR")),
        "notes: {notes:?}"
    );
}

#[test]
fn synthetic_weak_anchor_ambiguity_refused() {
    // No _ADR anywhere: two PEG scopes each holding a PXP_._OFF - weak
    // anchors must refuse BOTH (ambiguous without the address).
    let off_body = {
        let mut b = vec![0x74, 0x0A, 0x02];
        b.extend_from_slice(&seg("PGOF"));
        b.extend_from_slice(&[0x0A, 0x00]);
        b
    };
    let pr = power_res("PXP_", &method("_OFF", &off_body));
    let s1 = scope_abs(&["_SB_", "PC00", "PEG1"], &pr);
    let s2 = scope_abs(&["_SB_", "PC00", "PEG2"], &pr);
    let body = [s1, s2].concat();
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let t = TableScan::new(t).expect("table ok");
    let (targets, notes) = classify(&mut [t], 1);
    assert!(targets.is_empty(), "weak ambiguity must refuse: {targets:?}");
    assert!(notes.iter().any(|n| n.contains("ambiguous")), "notes: {notes:?}");
}

#[test]
fn synthetic_no_anchor_refused() {
    // A table with no PEGx scope at all: fail-closed.
    let off_body = {
        let mut b = vec![0x74, 0x0A, 0x02];
        b.extend_from_slice(&seg("PGOF"));
        b.extend_from_slice(&[0x0A, 0x00]);
        b
    };
    let pr = power_res("PXP_", &method("_OFF", &off_body));
    let s = scope_abs(&["_SB_", "PC00", "RP01"], &pr);
    let mut t = header(b"SSDT", s.len());
    t.extend_from_slice(&s);
    let t = TableScan::new(t).expect("table ok");
    let (targets, notes) = classify(&mut [t], 1);
    assert!(targets.is_empty());
    assert!(notes.iter().any(|n| n.contains("no GPU anchor")));
}

fn off_method_ev(ev: &[u8; 4]) -> Vec<u8> {
    let mut b = vec![0x74, 0x0A, 0x02];
    b.extend_from_slice(ev);
    b.extend_from_slice(&[0x0A, 0x00]);
    b
}

fn pegp_gpu_device() -> Vec<u8> {
    // HP Victus: Device(PEGP) { Name(_ADR, Zero); Method(_DOD) {...} }
    device(
        "PEGP",
        &cat(&[
            &name_value("_ADR", &[0x00]),
            &method("_DOD", &[0xA4, 0x00]),
        ]),
    )
}

fn root_pr_scope(port: &str, pr: &str, ev: &[u8; 4]) -> Vec<u8> {
    scope_abs(
        &["_SB_", "PCI0", port],
        &power_res(pr, &method("_OFF", &off_method_ev(ev))),
    )
}

// ---------------------------------------------------------------------------
// Issue #409: root ports whose _ADR is device N / function != 0.
// HP Victus: _SB.PCI0.GPP0._ADR = 0x00010001 for the GPU at bus 1, while
// GPP1..GPP4 are functions 2..5 of the same composite device 1. The
// device-number fallback must anchor only GPP0 (GPU marker PEGP) and must
// fail closed on ambiguity / markerless / multi-_ADR composite scopes.
// ---------------------------------------------------------------------------

#[test]
fn root_port_device_number_fallback_anchors_function1() {
    let body = cat(&[
        &scope_abs(
            &["_SB_", "PCI0", "GPP0"],
            &cat(&[&name_dword("_ADR", 0x0001_0001), &pegp_gpu_device()]),
        ),
        &root_pr_scope("GPP0", "PG00", b"DL23"),
    ]);
    let mut body = body;
    for (port, func, prn) in [
        ("GPP1", 2u32, "P1PR"),
        ("GPP2", 3u32, "P2PR"),
        ("GPP3", 4u32, "P3PR"),
        ("GPP4", 5u32, "P4PR"),
    ] {
        body.extend_from_slice(&scope_abs(
            &["_SB_", "PCI0", port],
            &name_dword("_ADR", 0x0001_0000 | func),
        ));
        body.extend_from_slice(&root_pr_scope(port, prn, b"DL23"));
    }
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let anchors = acpi_scan_core::find_anchors_buses(&tables, &[1]);
    assert!(anchors.strong, "anchors: {anchors:?}");
    assert_eq!(
        anchors.strong_paths,
        vec![vec![
            String::from("_SB_"),
            String::from("PCI0"),
            String::from("GPP0")
        ]]
    );
    assert!(anchors.warning.is_none(), "warning: {:?}", anchors.warning);
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(!cls.truncated, "notes: {:?}", cls.notes);
    assert_eq!(
        cls.targets
            .iter()
            .map(|x| (x.rule, x.parent.as_deref(), x.name.as_str()))
            .collect::<Vec<_>>(),
        vec![(b'a', Some("PG00"), "_OFF")],
        "notes: {:?}",
        cls.notes
    );
}

#[test]
fn root_port_exact_match_wins_over_device_number_fallback() {
    let body = cat(&[
        &scope_abs(
            &["_SB_", "PCI0", "PEG0"],
            &cat(&[&name_dword("_ADR", 0x0001_0000), &power_res("PXP0", &method("_OFF", &off_method_ev(b"PGOF")))]),
        ),
        &scope_abs(
            &["_SB_", "PCI0", "GPP0"],
            &cat(&[&name_dword("_ADR", 0x0001_0001), &pegp_gpu_device()]),
        ),
        &root_pr_scope("GPP0", "PG00", b"DL23"),
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let anchors = acpi_scan_core::find_anchors_buses(&tables, &[1]);
    assert!(anchors.strong, "anchors: {anchors:?}");
    assert_eq!(
        anchors.strong_paths,
        vec![vec![
            String::from("_SB_"),
            String::from("PCI0"),
            String::from("PEG0")
        ]]
    );
    assert!(anchors.warning.is_none(), "warning: {:?}", anchors.warning);
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(!cls.truncated, "notes: {:?}", cls.notes);
    assert_eq!(cls.targets.len(), 1, "targets: {:?} notes: {:?}", cls.targets, cls.notes);
    assert_eq!(cls.targets[0].parent.as_deref(), Some("PXP0"));
}

#[test]
fn root_port_device_number_ambiguous_candidates_refuse() {
    let body = cat(&[
        &scope_abs(
            &["_SB_", "PCI0", "GPP0"],
            &cat(&[&name_dword("_ADR", 0x0001_0001), &pegp_gpu_device()]),
        ),
        &root_pr_scope("GPP0", "PG00", b"DL23"),
        &scope_abs(
            &["_SB_", "PCI0", "GPP1"],
            &cat(&[&name_dword("_ADR", 0x0001_0002), &pegp_gpu_device()]),
        ),
        &root_pr_scope("GPP1", "PG01", b"DL23"),
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let anchors = acpi_scan_core::find_anchors_buses(&tables, &[1]);
    assert!(!anchors.strong, "anchors: {anchors:?}");
    assert!(anchors.strong_paths.is_empty());
    let w = anchors.warning.as_deref().unwrap_or("");
    assert!(w.contains("ambiguous"), "warning: {w}");
    assert!(w.contains("fail-closed"), "warning: {w}");
    assert!(w.contains("GPP0") && w.contains("GPP1"), "warning: {w}");
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(!cls.truncated, "notes: {:?}", cls.notes);
    assert!(cls.targets.is_empty(), "targets: {:?}", cls.targets);
    assert!(
        cls.notes.iter().any(|n| n.contains("WARNING:") && n.contains("ambiguous")),
        "notes: {:?}",
        cls.notes
    );
    assert!(cls.notes.iter().any(|n| n.contains("no GPU anchor")), "notes: {:?}", cls.notes);
}

#[test]
fn root_port_device_number_markerless_candidates_refuse() {
    let body = cat(&[
        &scope_abs(
            &["_SB_", "PCI0", "GPP0"],
            &name_dword("_ADR", 0x0001_0001),
        ),
        &root_pr_scope("GPP0", "PG00", b"DL23"),
        &scope_abs(
            &["_SB_", "PCI0", "GPP1"],
            &name_dword("_ADR", 0x0001_0002),
        ),
        &root_pr_scope("GPP1", "PG01", b"DL23"),
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let anchors = acpi_scan_core::find_anchors_buses(&tables, &[1]);
    assert!(!anchors.strong, "anchors: {anchors:?}");
    let w = anchors.warning.as_deref().unwrap_or("");
    assert!(w.contains("none carries a GPU marker"), "warning: {w}");
    assert!(w.contains("fail-closed"), "warning: {w}");
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(!cls.truncated, "notes: {:?}", cls.notes);
    assert!(cls.targets.is_empty(), "targets: {:?}", cls.targets);
    assert!(
        cls.notes.iter().any(|n| n.contains("WARNING:") && n.contains("GPU marker")),
        "notes: {:?}",
        cls.notes
    );
    assert!(cls.notes.iter().any(|n| n.contains("no GPU anchor")), "notes: {:?}", cls.notes);
}

#[test]
fn root_port_multi_adr_scope_never_anchors() {
    // Y9000K PC00 pattern: a composite scope carrying two _ADR values,
    // even with a PEGP descendant, must not be device-number anchored.
    let body = cat(&[
        &scope_abs(
            &["_SB_", "PC00"],
            &cat(&[
                &name_dword("_ADR", 0x0001_0002),
                &name_dword("_ADR", 0x0002_0000),
                &device("PEGP", &name_value("_ADR", &[0x00])),
            ]),
        ),
        &scope_abs(
            &["_SB_", "PC00"],
            &power_res("PX00", &method("_OFF", &off_method_ev(b"DL23"))),
        ),
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let anchors = acpi_scan_core::find_anchors_buses(&tables, &[1]);
    assert!(!anchors.strong, "anchors: {anchors:?}");
    let w = anchors.warning.as_deref().unwrap_or("");
    assert!(w.contains("multiple _ADR values"), "warning: {w}");
    assert!(w.contains("fail-closed"), "warning: {w}");
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(!cls.truncated, "notes: {:?}", cls.notes);
    assert!(cls.targets.is_empty(), "targets: {:?}", cls.targets);
    assert!(
        cls.notes.iter().any(|n| n.contains("multiple _ADR values")),
        "notes: {:?}",
        cls.notes
    );
}

#[test]
fn root_port_method_adr_function1_and_dod_marker_anchor() {
    let body = cat(&[
        &scope_abs(
            &["_SB_", "PCI0", "GPP0"],
            &cat(&[
                &method_adr_const(0x0001_0001),
                &method("_DOD", &[0xA4, 0x00]),
            ]),
        ),
        &root_pr_scope("GPP0", "PG00", b"DL23"),
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let anchors = acpi_scan_core::find_anchors_buses(&tables, &[1]);
    assert!(anchors.strong, "anchors: {anchors:?}");
    assert_eq!(
        anchors.strong_paths,
        vec![vec![
            String::from("_SB_"),
            String::from("PCI0"),
            String::from("GPP0")
        ]]
    );
    assert!(anchors.warning.is_none(), "warning: {:?}", anchors.warning);
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(!cls.truncated, "notes: {:?}", cls.notes);
    assert_eq!(cls.targets.len(), 1, "targets: {:?} notes: {:?}", cls.targets, cls.notes);
    assert_eq!(cls.targets[0].parent.as_deref(), Some("PG00"));
}

#[test]
fn synthetic_rule_b_signature_gate() {
    // Two per-port POFF copies (PEG0/PEG1 with PEG1 anchored via _ADR):
    // POFF passes on name; a DL23-like copy with no signature refuses.
    let poff_body = {
        let mut b = vec![0x74, 0x0A, 0x02];
        b.extend_from_slice(&seg("PWRG")); // rail-cut signature
        b.extend_from_slice(&[0x0A, 0x00]);
        b
    };
    let poff1 = method("POFF", &poff_body);
    let poff0 = method("POFF", &poff_body);
    let dl_body = {
        let mut b = vec![0x74, 0x0A, 0x02];
        b.extend_from_slice(&seg("LNRD"));
        b.extend_from_slice(&[0x0A, 0x00]);
        b
    };
    let dl1 = method("DL23", &dl_body);
    let dl0 = method("DL23", &dl_body);
    let adr = name_dword("_ADR", 0x0001_0000);
    let s1 = scope_abs(&["_SB_", "PC00", "PEG1"], &cat(&[&adr, &poff1, &dl1]));
    let s0 = scope_abs(&["_SB_", "PC00", "PEG0"], &cat(&[&poff0, &dl0]));
    let body = [s1, s0].concat();
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let t = TableScan::new(t).expect("table ok");
    let (targets, notes) = classify(&mut [t], 1);
    let poffs: Vec<_> = targets.iter().filter(|r| r.name == "POFF").collect();
    assert_eq!(poffs.len(), 1, "targets: {targets:?}");
    assert_eq!(poffs[0].rule, b'b');
    assert!(targets.iter().all(|r| r.name != "DL23"));
    assert!(notes.iter().any(|n| n.contains("DL23")), "notes: {notes:?}");
}

/// Synthetic table carrying both a D3/rail-cut target (rule-a
/// PowerResource._OFF) and a GC6 target (rule-c GC6I called from an
/// anchored scope), used by the all/D3/GC6 mode tests.
fn build_d3_gc6_table() -> Vec<u8> {
    let off_body = vec![0xA4, 0x0A, 0x00];
    let pr = power_res("PXP_", &method("_OFF", &off_body));
    let gc6i = method("GC6I", &[0x74, 0x0A, 0x02, b'V', b'G', b'C', b'6', 0x0A, 0x00]);
    let caller = method("NVJT", &cat(&[&seg("GC6I"), &[0x0A, 0x00]]));
    let pegp = scope_abs(&["PEGP"], &caller);
    let adr = name_dword("_ADR", 0x0001_0000);
    // Split the anchored PEG1 scopes to stay under the 63-byte pkg1 cap.
    let body = cat(&[
        &scope_abs(&["_SB_", "PC00", "PEG1"], &cat(&[&adr, &pegp])),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &pr),
        &scope_abs(&["_SB_", "PC00"], &gc6i),
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    t
}

#[test]
fn plan_modes_all_d3_gc6_are_isolated() {
    // All = acpi.6 baseline: both D3 (_OFF) and GC6 (GC6I) targets.
    let mut t = vec![TableScan::new(build_d3_gc6_table()).expect("table ok")];
    let all = acpi_auto_core::plan_auto(&mut t, 1);
    assert!(all.refusal.is_none(), "refusal: {:?}", all.refusal);
    let mut names: Vec<String> = all.targets.iter().map(|x| x.name.clone()).collect();
    names.sort();
    assert_eq!(names, vec![String::from("GC6I"), String::from("_OFF")]);
    assert!(all.tables.iter().all(|tp| !tp.edits.is_empty()));
    let mut t = vec![TableScan::new(build_d3_gc6_table()).expect("table ok")];
    let all_explicit =
        acpi_auto_core::plan_auto_with_mode(&mut t, 1, acpi_auto_core::PlanMode::All);
    assert_eq!(all_explicit.targets.len(), 2);

    // D3-only: rule-a _OFF only; GC6I untouched.
    let mut t = vec![TableScan::new(build_d3_gc6_table()).expect("table ok")];
    let d3 = acpi_auto_core::plan_auto_with_mode(&mut t, 1, acpi_auto_core::PlanMode::D3);
    assert!(d3.refusal.is_none(), "refusal: {:?}", d3.refusal);
    assert_eq!(
        d3.targets.iter().map(|x| (x.rule, x.name.as_str())).collect::<Vec<_>>(),
        vec![(b'a', "_OFF")],
        "notes: {:?}",
        d3.notes
    );
    assert!(d3.notes.iter().any(|n| n.contains("D3-only tier")));
    assert_eq!(d3.tables.iter().map(|tp| tp.edits.len()).sum::<usize>(), 1);

    // GC6-only: rule-c GC6I only; _OFF untouched.
    let mut t = vec![TableScan::new(build_d3_gc6_table()).expect("table ok")];
    let gc6 = acpi_auto_core::plan_auto_with_mode(&mut t, 1, acpi_auto_core::PlanMode::Gc6);
    assert!(gc6.refusal.is_none(), "refusal: {:?}", gc6.refusal);
    assert_eq!(
        gc6.targets.iter().map(|x| (x.rule, x.name.as_str())).collect::<Vec<_>>(),
        vec![(b'c', "GC6I")],
        "notes: {:?}",
        gc6.notes
    );
    assert!(gc6.notes.iter().any(|n| n.contains("GC6-only tier")));
    assert_eq!(gc6.tables.iter().map(|tp| tp.edits.len()).sum::<usize>(), 1);
}

#[test]
fn synthetic_rule_c_anchored_caller() {
    // GC6I defined OUTSIDE the GPU scope, invoked from inside it.
    let gc6i = method("GC6I", &[0x74, 0x0A, 0x02, b'V', b'G', b'C', b'6', 0x0A, 0x00]);
    let caller = method("NVJT", &cat(&[&seg("GC6I"), &[0x0A, 0x00]]));
    let pegp = scope_abs(&["PEGP"], &caller);
    let adr = name_dword("_ADR", 0x0001_0000);
    let peg1 = scope_abs(&["_SB_", "PC00", "PEG1"], &cat(&[&adr, &pegp]));
    let root_gc6i = scope_abs(&["_SB_", "PC00"], &gc6i);
    let body = [peg1, root_gc6i].concat();
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let t = TableScan::new(t).expect("table ok");
    // debug: what does the caller chain look like?
    for m in &t.methods {
        let chain = t.chain_for(m.op_off);
        eprintln!("method {} op@{:#x} chain={} segs={:?}", m.name, m.op_off,
                  chain.iter().map(|c| format!("{}:{}", c.kind, c.name)).collect::<Vec<_>>().join(">"),
                  TableScan::chain_segs(&chain));
    }
    let adr = t.adr_map();
    eprintln!("adr_map: {adr:?}");
    let (targets, notes) = classify(&mut [t], 1);
    assert!(
        targets.iter().any(|r| r.rule == b'c' && r.name == "GC6I"),
        "targets: {targets:?} notes: {notes:?}"
    );
}

#[test]
fn synthetic_neutralized_skipped() {
    // A prior round's patch: body already Return(0)+NoOp - skipped.
    let off_body = {
        let mut b = vec![0xA4, 0x00];
        b.extend(std::vec![0xA3u8; 7]);
        b
    };
    let pr = power_res("PXP_", &method("_OFF", &off_body));
    let adr = name_dword("_ADR", 0x0001_0000);
    let scope = scope_abs(&["_SB_", "PCI0", "PEG1"], &cat(&[&pr, &adr]));
    let mut t = header(b"SSDT", scope.len());
    t.extend_from_slice(&scope);
    let t = TableScan::new(t).expect("table ok");
    let (targets, notes) = classify(&mut [t], 1);
    assert!(targets.is_empty(), "neutralized must skip: {targets:?}");
    assert!(notes.iter().any(|n| n.contains("SKIP neutralized")));
}

#[test]
fn locate_method_generator_semantics() {
    // Six PXP_ PRs; the PEG1 one (with the matching _ADR) must resolve
    // with pick 6 - the exact #331 round-2 descriptor locator.
    let mut body = Vec::new();
    for (k, port) in ["PEG0", "PEG1", "PEG2", "PEG3", "PEG4", "PEG5"]
        .iter()
        .enumerate()
    {
        let off_body = {
            let mut b = vec![0x74, 0x0A, 0x02];
            b.extend_from_slice(&seg("PGOF"));
            b.extend_from_slice(&[0x0A, 0x00]);
            b
        };
        let pr = power_res("PXP_", &method("_OFF", &off_body));
        if *port == "PEG1" {
            body.extend_from_slice(&scope_abs(
                &["_SB_", "PC00", "PEG1"],
                &cat(&[&pr, &name_dword("_ADR", 0x0001_0000)]),
            ));
        } else {
            let pad = k + 1; // distinct sizes so bodies land at distinct offsets
            body.extend_from_slice(&scope_abs(
                &["_SB_", "PC00", *port],
                &cat(&[&pr, &vec![0xA3; pad]]),
            ));
        }
    }
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let t = TableScan::new(t).expect("table ok");
    // pick 6 must resolve to a _OFF body inside the PEG1-scoped PXP_.
    let (bs, be) = t
        .locate_method("_OFF", Some("PXP_"), 6)
        .expect("pick 6 resolves");
    assert!(be > bs);
    // out-of-range pick refuses
    assert!(t.locate_method("_OFF", Some("PXP_"), 7).is_err());
    assert!(t.locate_method("_OFF", Some("NOPE"), 1).is_err());
}

#[test]
fn locate_method_omitted_pick_requires_unique_match() {
    let off_body = vec![0xA4, 0x0A, 0x00];
    let pr = power_res("PXP_", &method("_OFF", &off_body));
    let adr = name_dword("_ADR", 0x0001_0000);
    let dup_body = vec![0x74, 0x0A, 0x00];
    let s0 = scope_abs(&["_SB_", "PC00", "S0__"], &method("DUP_", &dup_body));
    let s1 = scope_abs(&["_SB_", "PC00", "S1__"], &method("DUP_", &dup_body));
    let peg1 = scope_abs(&["_SB_", "PC00", "PEG1"], &cat(&[&pr, &adr]));
    let body = cat(&[&s0, &s1, &peg1]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let t = TableScan::new(t).expect("table ok");
    // Unique match: omitted pick resolves to the single candidate.
    let unique = t
        .locate_method_pick("_OFF", Some("PXP_"), None)
        .expect("unique _OFF without pick");
    let explicit = t.locate_method("_OFF", Some("PXP_"), 1).unwrap();
    assert_eq!(unique, explicit);
    // Multiple same-name non-PR methods: omitted pick must refuse, never
    // silently select the first match.
    assert!(matches!(
        t.locate_method_pick("DUP_", None, None),
        Err(ScanError::Ambiguous)
    ));
    let a = t.locate_method_pick("DUP_", None, Some(1)).unwrap();
    let b = t.locate_method_pick("DUP_", None, Some(2)).unwrap();
    assert_ne!(a, b);
    assert!(matches!(
        t.locate_method_pick("NOPE", None, None),
        Err(ScanError::NotFound)
    ));
    assert!(t.locate_method_pick("DUP_", None, Some(3)).is_err());
}

#[test]
fn real_tu106_ground_truth() {
    // Tracked evidence: docs/evidence/tu106-1f07-acpi-dump/ssdt-02.aml
    // PG00._OFF body @0x5df..0x5f9 - the 2026-12-13 real-machine pin
    // (PkgLength includes its lead bytes: package [0x5d9, 0x5f9)).
    // On ssdt-02 ALONE there is no _ADR anywhere, so anchoring falls back
    // to weak PEGx names and rule-a proposes all three PGxx (parity with
    // the Python classifier; the strong anchor only exists in the DSDT -
    // see real_tu106_full_set_ground_truth).
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/evidence/tu106-1f07-acpi-dump/ssdt-02.aml"
    );
    let bytes = std::fs::read(path)
        .unwrap_or_else(|e| panic!("tracked evidence table must be readable: {path:?} err={e:?}"));
    let bytes2 = bytes.clone();
    let t = TableScan::new(bytes).expect("table ok");
    let (targets, notes) = classify(&mut [t], 1);
    assert_eq!(targets.len(), 3, "weak-anchor parity: {targets:?} notes: {notes:?}");
    for r in &targets {
        assert_eq!(r.rule, b'a');
        assert_eq!(r.pick, 1);
    }
    let pg00 = targets.iter().find(|r| r.parent.as_deref() == Some("PG00")).expect("PG00");
    assert_eq!(pg00.name, "_OFF");
    assert_eq!(pg00.body, (0x5df, 0x5f9), "PG00._OFF body range");
    assert!(notes.iter().any(|n| n.starts_with("weak name-only anchors")));
    // locator round-trip must land on the same bytes (fresh scan)
    let t2 = TableScan::new(bytes2).expect("table ok");
    let (bs, be) = t2.locate_method("_OFF", Some("PG00"), 1).expect("locates");
    assert_eq!((bs, be), (0x5df, 0x5f9));
}

#[test]
fn real_tu106_full_set_ground_truth() {
    // The FIELD bug reproduced: all 9 tables (DSDT included) as one set -
    // the strong anchor lives in the DSDT (raw-fallback region), the PR
    // lives in ssdt-02. Expect exactly PG00._OFF, strong-anchored.
    let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/evidence/tu106-1f07-acpi-dump");
    let mut tables = Vec::new();
    let entries = std::fs::read_dir(&base)
        .unwrap_or_else(|e| panic!("evidence dir read failed: base={base:?} err={e:?}"));
    let mut files: Vec<_> = entries
        .map(|e| e.unwrap().path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
            n.ends_with(".aml") && (n.starts_with("dsdt") || n.starts_with("ssdt"))
        })
        .collect();
    files.sort();
    for f in files {
        let bytes = std::fs::read(f).expect("read aml");
        tables.push(TableScan::new(bytes).expect("table ok"));
    }
    assert_eq!(tables.len(), 9);
    let (targets, notes) = classify(&mut tables, 1);
    // The DSDT's strong anchor (\_SB_.PCI0.PEG0, _ADR == 1<<16) collapses
    // the weak ambiguity: exactly PG00._OFF survives; PG01/PG02 refuse as
    // not GPU-anchored (the FIELD 0-target bug is fixed by the chain_for
    // innermost-parent fix).
    let pg: Vec<_> = targets.iter().filter(|r| r.parent.as_deref() == Some("PG00")).collect();
    assert_eq!(pg.len(), 1, "targets: {targets:?} notes: {notes:?}");
    assert_eq!(pg[0].rule, b'a');
    assert_eq!(pg[0].pick, 1);
    assert_eq!(pg[0].op_off, 0x5d8);
    assert_eq!(pg[0].body, (0x5df, 0x5f9));
    assert_eq!(targets.len(), 1, "no other target may fire: {targets:?}");
    assert!(notes.iter().any(|n| n.contains("PG01._OFF") && n.contains("not GPU-anchored")));
    assert!(notes.iter().any(|n| n.contains("PG02._OFF") && n.contains("not GPU-anchored")));
}

#[test]
fn auto_plan_synthetic_applies_and_is_idempotent() {
    let mut tables = vec![TableScan::new(build_gpu_table()).expect("table ok")];
    let plan = acpi_auto_core::plan_auto(&mut tables, 1);
    assert!(plan.refusal.is_none(), "unexpected refusal: {:?}", plan.refusal);
    assert_eq!(plan.targets.len(), 1);
    assert_eq!(plan.tables.len(), 1);
    let tp = &plan.tables[0];
    assert_eq!(tp.edits.len(), 1);
    let target = &plan.targets[0];
    assert_eq!(target.rule, b'a');
    assert_eq!(target.name, "_OFF");
    let e = &tp.edits[0];
    assert_eq!((e.off, e.off + e.len), target.body);
    assert_eq!(&e.old[..e.len], &tables[target.table].buf[e.off..e.off + e.len]);
    assert_eq!(&e.new[..4], &[0xa4, 0x00, 0xa3, 0xa3]);
    assert!(e.new[2..e.len].iter().all(|&b| b == 0xa3));
    acpi_patch_core::verify_edits(&tables[target.table].buf, &tp.edits).unwrap();
    let sig: [u8; 4] = tables[target.table].buf[..4].try_into().unwrap();
    acpi_patch_core::apply(&mut tables[target.table].buf, &tp.edits);
    acpi_patch_core::verify_applied(&tables[target.table].buf, &sig, &tp.edits).unwrap();
    assert!(acpi_patch_core::checksum_ok(&tables[target.table].buf));
    // Second planning pass on the patched set: classify skips the now
    // neutralized body; auto has nothing left to write.
    let plan2 = acpi_auto_core::plan_auto(&mut tables, 1);
    assert!(plan2.refusal.is_none(), "unexpected refusal: {:?}", plan2.refusal);
    assert!(plan2.targets.is_empty(), "targets: {:?}", plan2.targets);
    assert!(plan2.tables.is_empty());
    assert!(
        plan2.notes.iter().any(|n| n.contains("SKIP neutralized")),
        "notes: {:?}",
        plan2.notes
    );
}

#[test]
fn auto_plan_weak_or_missing_anchor_refused() {
    // Weak anchor only: PEG1 scope name without any _ADR - scan reports
    // it read-only, auto must refuse to write.
    let off_body = vec![0x74, 0x0A, 0x02, 0xA4, 0x00];
    let pr = power_res("PXP_", &method("_OFF", &off_body));
    let scope = scope_abs(&["_SB_", "PCI0", "PEG1"], &pr);
    let mut t = header(b"SSDT", scope.len());
    t.extend_from_slice(&scope);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let plan = acpi_auto_core::plan_auto(&mut tables, 1);
    assert!(plan.tables.is_empty());
    assert!(
        plan.refusal.as_deref().unwrap_or("").contains("strong _ADR anchor"),
        "refusal: {:?}",
        plan.refusal
    );

    // No anchor at all: same refusal, zero edits.
    let scope = scope_abs(&["_SB_", "PCI0"], &pr);
    let mut t = header(b"SSDT", scope.len());
    t.extend_from_slice(&scope);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let plan = acpi_auto_core::plan_auto(&mut tables, 1);
    assert!(plan.tables.is_empty());
    assert!(plan.refusal.is_some());
}

#[test]
fn auto_plan_tu106_real_golden() {
    let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/evidence/tu106-1f07-acpi-dump");
    let entries = std::fs::read_dir(base).unwrap_or_else(|e| panic!("evidence dir: {e:?}"));
    let mut files: Vec<_> = entries
        .map(|e| e.unwrap().path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
            n.ends_with(".aml") && (n.starts_with("dsdt") || n.starts_with("ssdt"))
        })
        .collect();
    files.sort();
    let mut tables: Vec<TableScan> = files
        .iter()
        .map(|f| TableScan::new(std::fs::read(f).expect("read aml")).expect("table ok"))
        .collect();
    assert_eq!(tables.len(), 9);
    let plan = acpi_auto_core::plan_auto(&mut tables, 1);
    assert!(plan.refusal.is_none(), "unexpected refusal: {:?}", plan.refusal);
    assert_eq!(plan.targets.len(), 1, "targets: {:?} notes: {:?}", plan.targets, plan.notes);
    let target = &plan.targets[0];
    assert_eq!(target.name, "_OFF");
    assert_eq!(target.parent.as_deref(), Some("PG00"));
    assert_eq!(target.body, (0x5df, 0x5f9));
    assert_eq!(plan.tables.len(), 1);
    let tp = &plan.tables[0];
    assert_eq!(tp.table, target.table);
    assert_eq!(tp.edits.len(), 1);
    let e = &tp.edits[0];
    assert_eq!((e.off, e.len), (0x5df, 26));
    let mut want = vec![0xa4u8, 0x00];
    want.extend(std::iter::repeat(0xa3).take(24));
    assert_eq!(&e.new[..e.len], &want[..]);
    let ti = tp.table;
    let sig: [u8; 4] = tables[ti].buf[..4].try_into().unwrap();
    acpi_patch_core::verify_edits(&tables[ti].buf, &tp.edits).unwrap();
    acpi_patch_core::apply(&mut tables[ti].buf, &tp.edits);
    acpi_patch_core::verify_applied(&tables[ti].buf, &sig, &tp.edits).unwrap();
    assert!(acpi_patch_core::checksum_ok(&tables[ti].buf));
    let plan2 = acpi_auto_core::plan_auto(&mut tables, 1);
    assert!(plan2.refusal.is_none(), "unexpected refusal: {:?}", plan2.refusal);
    assert!(plan2.targets.is_empty(), "targets: {:?}", plan2.targets);
    assert!(plan2.tables.is_empty());
    assert!(plan2.notes.iter().any(|n| n.contains("SKIP neutralized")));
}

#[test]
fn real_y9000k_hybrid_parity() {
    // Cross-validation against the Python classifier's 3/3 ground truth
    // (tracked evidence snapshot; same bytes as the local working copy).
    let mut tables = load_y9000k_tables();
    let (targets, notes) = classify(&mut tables, 1);
    let mut got: Vec<(String, String, (usize, usize))> = targets
        .iter()
        .map(|r| {
            (
                r.name.clone(),
                r.parent.clone().unwrap_or_default(),
                r.body,
            )
        })
        .collect();
    got.sort();
    let want = vec![
        // Body = [start, PkgLength-end): ends match the corrected Python
        // classifier (2026-12-15 window fix, both sides agree byte-wise).
        (String::from("_OFF"), String::from("PXP_"), (0x7739, 0x790c)),
        (String::from("POFF"), String::new(), (0x7c02, 0x7d12)),
        (String::from("GC6I"), String::new(), (0xe00, 0xe8a)),
    ];
    let mut want = want;
    want.sort();
    assert_eq!(got, want, "targets: {targets:?} notes: {notes:?}");
    // picks match the shipped round-2 descriptor
    let pxp = targets.iter().find(|r| r.name == "_OFF").expect("pxp");
    assert_eq!(pxp.pick, 6, "PXP._OFF pick must be 6");

    // L1 call-edge locator on the real DSDT:
    // - platform _OSC (caller-parent _SB_) calls ^PC00.PEG1.PEGP._OFF();
    // - VDOF calls ^^PEG1.POFF() among many per-port POFF calls.
    let dsdt = tables
        .iter()
        .find(|t| &t.buf[..4] == b"DSDT")
        .expect("DSDT present");
    let site = dsdt
        .locate_call("_OFF", "_OSC", Some("PEGP"), Some("_SB_"), None, None)
        .expect("platform _OSC -> PEGP._OFF call site");
    assert_eq!(site.segs, vec!["PC00", "PEG1", "PEGP", "_OFF"]);
    assert_eq!(site.parents, 1);
    assert_eq!((site.start, site.end), (0x21f28, 0x21f3b));
    assert_eq!(site.end - site.start, 19);
    assert_eq!(
        &dsdt.buf[site.start..site.end],
        b"\x5e\x2f\x04PC00PEG1PEGP_OFF"
    );
    let poff = match dsdt.locate_call("POFF", "VDOF", Some("PEG1"), None, None, None) {
        Ok(s) => s,
        Err(e) => {
            let detail = dsdt.calls_in_named_method("VDOF", None, None);
            panic!("VDOF -> PEG1.POFF call site failed: {e:?}; detail={detail:?}");
        }
    };
    assert_eq!(poff.segs, vec!["PEG1", "POFF"]);
    assert_eq!(poff.parents, 2);
    assert_eq!((poff.start, poff.end), (0x67391, 0x6739c));
    assert_eq!(poff.end - poff.start, 11);
    assert_eq!(
        &dsdt.buf[poff.start..poff.end],
        b"\x5e\x5e\x2ePEG1POFF"
    );
}

#[test]
fn classify_targets_roundtrip_through_locator() {
    // P0-1 regression: every classify target (rules a, b and c) must
    // resolve through the shipped v2 locator (name + parent + pick) to
    // exactly the classified body. On Y9000K this catches the parentless
    // pick mismatch that resolved POFF to 0x47d4 instead of the anchored
    // 0x7bf0 body.
    let mut corpora: Vec<(&str, Vec<TableScan>)> = Vec::new();
    corpora.push(("y9000k", load_y9000k_tables()));
    let tu = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/evidence/tu106-1f07-acpi-dump");
    let mut tu_files: Vec<_> = std::fs::read_dir(tu)
        .unwrap_or_else(|e| panic!("tu106 evidence dir: {e:?}"))
        .map(|e| e.unwrap().path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
            n.ends_with(".aml") && (n.starts_with("dsdt") || n.starts_with("ssdt"))
        })
        .collect();
    tu_files.sort();
    corpora.push((
        "tu106",
        tu_files
            .iter()
            .map(|f| TableScan::new(std::fs::read(f).expect("read aml")).expect("table ok"))
            .collect(),
    ));

    let mut saw_rules = [false; 3];
    for (name, mut tables) in corpora {
        let (targets, notes) = classify(&mut tables, 1);
        assert!(!targets.is_empty(), "{name}: no targets; notes={notes:?}");
        for r in &targets {
            let t = &tables[r.table];
            let (bs, be) = t
                .locate_method(&r.name, r.parent.as_deref(), r.pick)
                .unwrap_or_else(|e| {
                    panic!(
                        "{name}: target rule={} {} parent={:?} pick={} did not locate: {e:?}",
                        char::from(r.rule),
                        r.name,
                        r.parent,
                        r.pick
                    )
                });
            assert_eq!(
                (bs, be),
                r.body,
                "{name}: rule={} {} parent={:?} pick={} resolved wrong body",
                char::from(r.rule),
                r.name,
                r.parent,
                r.pick
            );
            saw_rules[(r.rule - b'a') as usize] = true;
        }
        if name == "y9000k" {
            let poff = targets
                .iter()
                .find(|r| r.name == "POFF" && r.rule == b'b')
                .expect("Y9000K POFF target");
            assert_eq!(poff.body, (0x7c02, 0x7d12));
            assert_ne!(poff.body.0, 0x47d4, "wrong pre-fix POFF pick target");
        }
    }
    assert_eq!(saw_rules, [true, true, true], "all three rules exercised");
}

#[test]
fn synthetic_call_locator_and_via() {
    let call1 = call_name(2, &["PEG1", "POFF"]);
    let call2 = call_name(2, &["PEG2", "POFF"]);
    let calls = cat(&[&if_zero(&call1), &if_zero(&call2)]);
    let caller = method("CALL", &calls);
    let scope = scope_abs(&["_SB_", "PCI0", "VMD0"], &caller);
    let body = cat(&[
        &external_method(&["_SB_", "PCI0", "PEG1", "POFF"], 0),
        &external_method(&["_SB_", "PCI0", "PEG2", "POFF"], 0),
        &scope,
    ]);
    let mut tbl = header(b"SSDT", body.len());
    tbl.extend_from_slice(&body);
    let t = TableScan::new(tbl).expect("table ok");

    let all = t
        .calls_in_named_method("CALL", None, None)
        .expect("caller parses");
    assert_eq!(all.len(), 2, "calls: {all:?}");
    assert_eq!(all[0].segs, vec!["PEG1", "POFF"]);
    assert_eq!(all[1].segs, vec!["PEG2", "POFF"]);

    let s1 = t
        .locate_call("POFF", "CALL", Some("PEG1"), None, None, None)
        .expect("via PEG1 unique");
    assert_eq!(&t.buf[s1.start..s1.end], &call1[..]);
    assert_eq!(s1.parents, 2);
    assert_eq!(s1.end - s1.start, 11);

    assert!(
        matches!(
            t.locate_call("POFF", "CALL", None, None, None, None),
            Err(ScanError::Call("ambiguous call; use via or pick"))
        ),
        "two POFF calls without via/pick must refuse with the detailed reason"
    );
    let s2 = t
        .locate_call("POFF", "CALL", None, None, None, Some(2))
        .expect("pick 2 selects PEG2");
    assert_eq!(&t.buf[s2.start..s2.end], &call2[..]);
    assert!(matches!(
        t.locate_call("POFF", "CALL", Some("PEG9"), None, None, None),
        Err(ScanError::Call("no matching call"))
    ));
    assert!(matches!(
        t.locate_call("POFF", "CALL", None, None, None, Some(9)),
        Err(ScanError::Call("call pick out of range"))
    ));
    assert!(matches!(
        t.locate_call("POFF", "NOPE", None, None, None, None),
        Err(ScanError::Call("caller method not found"))
    ));
    assert!(matches!(
        t.locate_call("POFF", "CALL", None, None, Some(5), None),
        Err(ScanError::Call("caller-pick out of range"))
    ));
}

#[test]
fn synthetic_call_rejects_non_statement_and_unknown() {
    // Return(PEG1.POFF()) is an expression, not a standalone statement.
    let mut expr_body = vec![0xA4];
    expr_body.extend_from_slice(&call_name(2, &["PEG1", "POFF"]));
    let expr = method("EXPR", &expr_body);

    // FOO_ takes one argument: standalone invocation consumes Zero and is
    // not a zero-arg call site.
    let mut args_body = call_name(2, &["PEG1", "FOO_"]);
    args_body.push(0x00); // Zero argument
    let args = method("ARGS", &args_body);

    // Unknown standalone NameString cannot be proven zero-arg.
    let unkn = method("UNKN", &call_name(0, &["NOPE"]));

    let scope_expr = scope_abs(&["_SB_", "PCI0", "VMD0"], &expr);
    let scope_args = scope_abs(&["_SB_", "PCI0", "VMD0"], &args);
    let scope_unkn = scope_abs(&["_SB_", "PCI0", "VMD0"], &unkn);
    for (scope, name, callee) in [
        (scope_expr, "EXPR", "POFF"),
        (scope_args, "ARGS", "FOO_"),
        (scope_unkn, "UNKN", "NOPE"),
    ] {
        let body = cat(&[
            &external_method(&["_SB_", "PCI0", "PEG1", "POFF"], 0),
            &external_method(&["_SB_", "PCI0", "PEG1", "FOO_"], 1),
            &scope,
        ]);
        let mut tbl = header(b"SSDT", body.len());
        tbl.extend_from_slice(&body);
        let t = TableScan::new(tbl).expect("table ok");
        if name == "UNKN" {
            assert!(t.calls_in_named_method("UNKN", None, None).is_err());
        } else {
            let calls = t
                .calls_in_named_method(name, None, None)
                .unwrap_or_else(|e| panic!("{name} parse failed: {e}"));
            assert!(calls.is_empty(), "{name} should not record calls: {calls:?}");
            assert!(
                t.locate_call(callee, name, None, None, None, None).is_err(),
                "{name} call must not resolve"
            );
        }
    }
}

#[test]
fn synthetic_call_edge_noop_preserves_rest_of_method() {
    let call1 = call_name(2, &["PEG1", "POFF"]);
    let call2 = call_name(2, &["PEG2", "POFF"]);
    let calls = cat(&[&if_zero(&call1), &if_zero(&call2)]);
    let caller = method("CALL", &calls);
    let scope = scope_abs(&["_SB_", "PCI0", "VMD0"], &caller);
    let body = cat(&[
        &external_method(&["_SB_", "PCI0", "PEG1", "POFF"], 0),
        &external_method(&["_SB_", "PCI0", "PEG2", "POFF"], 0),
        &scope,
    ]);
    let mut tbl = header(b"SSDT", body.len());
    tbl.extend_from_slice(&body);
    acpi_patch_core::fix_checksum(&mut tbl);
    let t = TableScan::new(tbl.clone()).expect("table ok");
    let site = t
        .locate_call("POFF", "CALL", Some("PEG1"), None, None, None)
        .expect("call site");
    let edit = acpi_patch_core::synth_call_noop_edit(&tbl, site.start, site.end)
        .expect("call edit");
    acpi_patch_core::verify_edits(&tbl, &[edit]).unwrap();
    let mut patched = tbl.clone();
    acpi_patch_core::apply(&mut patched, &[edit]);
    acpi_patch_core::verify_applied(&patched, b"SSDT", &[edit]).unwrap();
    assert!(acpi_patch_core::checksum_ok(&patched));
    assert_eq!(&patched[site.start..site.end], &vec![0xA3u8; call1.len()][..]);
    // The second call and the enclosing If/NoOp bytes were not touched.
    let t2 = TableScan::new(patched.clone()).expect("patched table parses");
    let remaining = t2
        .calls_in_named_method("CALL", None, None)
        .expect("patched caller still parses");
    assert_eq!(remaining.len(), 1, "only PEG2.POFF remains: {remaining:?}");
    assert_eq!(remaining[0].segs, vec!["PEG2", "POFF"]);
    acpi_patch_core::rollback(&mut patched, &[edit]);
    assert_eq!(patched, tbl, "rollback restores original bytes exactly");
}

#[test]
fn synthetic_call_caller_parent_disambiguates() {
    let inner_call = call_name_abs(&["_SB_", "PC00", "PEG1", "POFF"]);
    let inner_osc = method("_OSC", &inner_call);
    let pc00 = device("PC00", &inner_osc);
    let outer_osc = method("_OSC", &[]);
    let scope = scope_abs(&["_SB_"], &cat(&[&pc00, &outer_osc]));
    let body = cat(&[
        &external_method(&["_SB_", "PC00", "PEG1", "POFF"], 0),
        &scope,
    ]);
    let mut tbl = header(b"SSDT", body.len());
    tbl.extend_from_slice(&body);
    let t = TableScan::new(tbl).expect("table ok");

    assert!(t.calls_in_named_method("_OSC", None, None).is_err());
    let inner = t
        .calls_in_named_method("_OSC", Some("PC00"), None)
        .expect("PC00 _OSC");
    assert_eq!(inner.len(), 1);
    let outer = t
        .calls_in_named_method("_OSC", Some("_SB_"), None)
        .expect("_SB _OSC");
    assert!(outer.is_empty());
    assert!(t
        .calls_in_named_method("_OSC", None, Some(1))
        .is_ok());
}


#[test]
fn synthetic_scope_root_and_parent_prefix_paths() {
    let meth = method_raw_name(b"^METH", &[0xA4, 0x00]);
    let s_meth = scope_raw(&rooted_name(&["_SB_", "PC00"]), &meth);
    let sibl_meth = method("SIBL", &[0xA4, 0x00]);
    let inner_sibl = scope_raw(b"^SBL_", &sibl_meth);
    let s_sibl = scope_raw(&rooted_name(&["_SB_", "PC00"]), &inner_sibl);
    let root_meth = method("ROOT", &[0xA4, 0x00]);
    let root_inner = scope_raw(&[0x5C, 0x00], &root_meth);
    let s_root = scope_raw(&rooted_name(&["_SB_", "PC00"]), &root_inner);
    let mut pcnm_name = vec![0x5C];
    pcnm_name.extend_from_slice(b"PCNM");
    let pcnm = method_raw_name(&pcnm_name, &[0xA4, 0x00]);
    let s_pcnm = scope_raw(&rooted_name(&["_SB_", "PC00"]), &pcnm);
    let body = [s_meth, s_sibl, s_root, s_pcnm].concat();
    let mut tbl = header(b"SSDT", body.len());
    tbl.extend_from_slice(&body);
    let t = TableScan::new(tbl).expect("table ok");
    let path_of = |final_seg: &str| -> Vec<String> {
        let m = t
            .methods
            .iter()
            .find(|m| {
                m.name.trim_start_matches(['\\', '^']).rsplit('.').next()
                    == Some(final_seg)
            })
            .unwrap_or_else(|| panic!("method {final_seg} not found: {:?}", t.methods));
        t.method_path_at(m.op_off).expect("path")
    };
    assert_eq!(path_of("METH"), vec!["_SB_", "METH"]);
    assert_eq!(path_of("SIBL"), vec!["_SB_", "SBL_", "SIBL"]);
    assert_eq!(path_of("ROOT"), vec!["ROOT"]);
    assert_eq!(path_of("PCNM"), vec!["PCNM"]);
}

#[test]
fn synthetic_caller_identity_rooted_and_relative() {
    let tgt_call = call_name_abs(&["_SB_", "TGT_"]);
    let m1 = method("PR00", &tgt_call);
    let m2 = method("PR00", &tgt_call);
    let s1 = scope_abs(&["_SB_", "PC00"], &m1);
    let s2 = scope_abs(&["_SB_", "PC01"], &m2);
    // Rooted qualified Method definition: \_SB_.PC02.PR00.
    let rooted = rooted_name(&["_SB_", "PC02", "PR00"]);
    let m3 = method_raw_name(&rooted, &tgt_call);
    let body = cat(&[
        &external_method(&["_SB_", "TGT_"], 0),
        &s1,
        &s2,
        &m3,
    ]);
    let mut tbl = header(b"SSDT", body.len());
    tbl.extend_from_slice(&body);
    let t = TableScan::new(tbl).expect("table ok");
    assert!(t.calls_in_named_method("PR00", None, None).is_err());
    let c = t
        .calls_in_named_method("PR00", Some("PC00"), None)
        .expect("parent selector");
    assert_eq!(c.len(), 1);
    let c3 = t
        .calls_in_named_method("PR00", None, Some(3))
        .expect("rooted method matches final NameSeg at pick 3");
    assert_eq!(c3.len(), 1);
    let site = t
        .locate_call("TGT_", "PR00", None, None, Some(3), None)
        .expect("rooted caller locator");
    assert_eq!(&t.buf[site.start..site.end], &tgt_call[..]);
}

#[test]
fn synthetic_false_methodop_in_buffer_and_body_skipped() {
    let fake = {
        let mut payload = b"EVIL".to_vec();
        payload.push(0x00);
        payload.extend_from_slice(&[0xA4, 0x00]);
        let mut m = vec![0x14];
        m.extend_from_slice(&pkg1(&payload));
        m
    };
    let mut bp = vec![fake.len() as u8];
    bp.extend_from_slice(&fake);
    let mut buf_op = vec![0x11];
    buf_op.extend_from_slice(&pkg1(&bp));
    let mut name_payload = b"BUF0".to_vec();
    name_payload.extend_from_slice(&buf_op);
    let mut name_op = vec![0x08];
    name_op.extend_from_slice(&name_payload);
    // False MethodOp bytes nested inside a real Method body.
    let fake2 = {
        let mut payload = b"EVL2".to_vec();
        payload.push(0x00);
        payload.extend_from_slice(&[0xA4, 0x00]);
        let mut m = vec![0x14];
        m.extend_from_slice(&pkg1(&payload));
        m
    };
    let outr = method("OUTR", &fake2);
    let real = method("REAL", &[0xA3]);
    let body = cat(&[&name_op, &outr, &real]);
    let mut tbl = header(b"SSDT", body.len());
    tbl.extend_from_slice(&body);
    let t = TableScan::new(tbl).expect("table ok");
    let names: Vec<&str> = t.methods.iter().map(|m| m.name.as_str()).collect();
    assert!(names.contains(&"REAL"), "methods: {names:?}");
    assert!(names.contains(&"OUTR"), "methods: {names:?}");
    assert!(!names.contains(&"EVIL"), "buffer fake entered methods: {names:?}");
    assert!(!names.contains(&"EVL2"), "body fake entered methods: {names:?}");
    assert!(t.calls_in_named_method("EVIL", None, None).is_err());
}

#[test]
fn synthetic_shadow_nonmethod_external_filtered() {
    let tgt_call = call_name_abs(&["_SB_", "TGT_"]);
    let m = method("RD3C", &tgt_call);
    let scope = scope_abs(&["_SB_"], &m);
    let body = cat(&[
        &external_obj(&["_SB_", "RD3C"], 1, 0), // IntObj, not MethodObj
        &external_method(&["_SB_", "TGT_"], 0),
        &scope,
    ]);
    let mut tbl = header(b"SSDT", body.len());
    tbl.extend_from_slice(&body);
    let t = TableScan::new(tbl).expect("table ok");
    let op = t
        .methods
        .iter()
        .find(|m| m.name == "RD3C")
        .expect("raw method scanned")
        .op_off;
    assert!(
        t.method_path_at(op).is_err(),
        "shadowed method must not resolve a canonical path"
    );
    assert!(
        t.calls_in_named_method("RD3C", None, None).is_err(),
        "shadowed method must not qualify as a caller"
    );
    let paths = t.all_method_paths().expect("paths");
    assert!(
        !paths.iter().any(|p| p.last().map(|s| s.as_str()) == Some("RD3C")),
        "shadowed method must not enter all_method_paths: {paths:?}"
    );
}

/// Synthetic table for arm_seg call-edge planning: anchored PEG1 with a
/// PowerResource PXP_._OFF target, an ambient `_PS3` caller and an
/// explicit `_EJ0` caller. Both call PXP_._OFF via a relative DualName.
fn build_arm_seg_table() -> Vec<u8> {
    let call = call_name(0, &["PXP_", "_OFF"]);
    let ps3 = method("_PS3", &call);
    let ej0 = method("_EJ0", &call);
    let adr = name_dword("_ADR", 0x0001_0000);
    let callers = scope_abs(
        &["_SB_", "PC00", "PEG1"],
        &cat(&[&adr, &ps3, &ej0]),
    );
    let target = power_res("PXP_", &method("_OFF", &[0xA3]));
    let pr_scope = scope_abs(&["_SB_", "PC00", "PEG1"], &target);
    let body = [callers, pr_scope].concat();
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    acpi_patch_core::fix_checksum(&mut t);
    t
}

#[test]
fn auto_arm_seg_auto_and_explicit_caller_modes() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};

    // Auto call graph: _EJ0 is explicit reachable (and PXP_._OFF is its
    // callee); only the ambient _PS3 -> PXP_._OFF edge is patched.
    let mut tables = vec![TableScan::new(build_arm_seg_table()).expect("table ok")];
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::D3,
        PatchMethod::ArmSeg,
        &[],
    );
    assert!(plan.refusal.is_none(), "refusal: {:?} notes: {:?}", plan.refusal, plan.notes);
    assert_eq!(plan.targets.len(), 1);
    assert_eq!(plan.targets[0].name, "_OFF");
    let edits: Vec<_> = plan.tables.iter().flat_map(|tp| tp.edits.iter()).collect();
    assert_eq!(edits.len(), 1, "edits: {edits:?} notes: {:?}", plan.notes);
    let e = edits[0];
    assert!(e.new[..e.len].iter().all(|&b| b == 0xA3));
    assert_eq!(e.len, 9, "PXP_._OFF DualName is 9 bytes");
    assert!(plan.notes.iter().any(|n| n.contains("arm_seg auto call-graph")));
    assert!(plan.notes.iter().any(|n| n.contains("1 call edge(s) patchable")));

    // Apply the single call-edge edit; target body remains untouched and
    // verify_applied/checksum/rollback all work through the same engine.
    let ti = plan.tables[0].table;
    let target_body = plan.targets[0].body;
    let patched = tables[ti].buf.clone();
    acpi_patch_core::verify_edits(&patched, &plan.tables[0].edits).unwrap();
    acpi_patch_core::apply(&mut tables[ti].buf, &plan.tables[0].edits);
    acpi_patch_core::verify_applied(&tables[ti].buf, b"SSDT", &plan.tables[0].edits)
        .unwrap();
    assert!(acpi_patch_core::checksum_ok(&tables[ti].buf));
    assert_eq!(
        &tables[ti].buf[target_body.0..target_body.1],
        &patched[target_body.0..target_body.1],
        "target method body unchanged"
    );
    acpi_patch_core::rollback(&mut tables[ti].buf, &plan.tables[0].edits);
    assert_eq!(tables[ti].buf, patched);

    // Explicit caller list: only listed caller NameSegs are patched.
    let mut tables = vec![TableScan::new(build_arm_seg_table()).expect("table ok")];
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::D3,
        PatchMethod::ArmSeg,
        &[String::from("_PS3")],
    );
    assert!(plan.refusal.is_none(), "refusal: {:?}", plan.refusal);
    assert_eq!(plan.tables.iter().map(|tp| tp.edits.len()).sum::<usize>(), 1);
    assert!(plan.notes.iter().any(|n| n.contains("explicit caller list")));

    // Listing an unknown caller = no patchable site -> fail-closed refusal.
    let mut tables = vec![TableScan::new(build_arm_seg_table()).expect("table ok")];
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::D3,
        PatchMethod::ArmSeg,
        &[String::from("NOPE")],
    );
    assert!(plan.refusal.is_some(), "unknown caller must refuse");
    assert!(plan.tables.is_empty(), "refusal must plan zero writes");
}

#[test]
fn auto_arm_seg_requires_ej_root_in_auto_mode() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    // Table with target + ambient caller but no _EJ0/_EJ* explicit root:
    // auto call-graph cannot classify explicit paths, so it refuses.
    let call = call_name(0, &["PXP_", "_OFF"]);
    let ps3 = method("_PS3", &call);
    let adr = name_dword("_ADR", 0x0001_0000);
    let callers = scope_abs(&["_SB_", "PC00", "PEG1"], &cat(&[&adr, &ps3]));
    let target = power_res("PXP_", &method("_OFF", &[0xA3]));
    let pr_scope = scope_abs(&["_SB_", "PC00", "PEG1"], &target);
    let body = [callers, pr_scope].concat();
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let plan = plan_auto_with_method(&mut tables, 1, PlanMode::D3, PatchMethod::ArmSeg, &[]);
    assert!(plan.refusal.as_deref().unwrap_or("").contains("_EJ*"));
    assert!(plan.tables.is_empty());
}

#[test]
fn auto_arm_seg_expression_call_fails_closed() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    let tgt_call = call_name(0, &["PXP_", "_OFF"]);
    let mut ps3_body = tgt_call.clone();
    ps3_body.push(0x70); // Store(target(), Local0) expression invocation
    ps3_body.extend_from_slice(&tgt_call);
    ps3_body.push(0x60);
    let ps3 = method("_PS3", &ps3_body);
    let ej0 = method("_EJ0", &tgt_call);
    let adr = name_dword("_ADR", 0x0001_0000);
    let callers1 = scope_abs(&["_SB_", "PC00", "PEG1"], &cat(&[&adr, &ej0]));
    let callers2 = scope_abs(&["_SB_", "PC00", "PEG1"], &ps3);
    let target = power_res("PXP_", &method("_OFF", &[0xA3]));
    let pr_scope = scope_abs(&["_SB_", "PC00", "PEG1"], &target);
    let body = [callers1, callers2, pr_scope].concat();
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let plan = plan_auto_with_method(&mut tables, 1, PlanMode::D3, PatchMethod::ArmSeg, &[]);
    assert!(
        plan.refusal
            .as_deref()
            .unwrap_or("")
            .contains("unpatchable expression/argument call"),
        "refusal: {:?}", plan.refusal
    );
    assert!(plan.tables.is_empty(), "refusal must plan zero writes");
    assert!(
        plan.notes.iter().any(|n| n.contains("IMPLICIT ENTRY")),
        "implicit entry note expected: {:?}", plan.notes
    );
}

#[test]
fn auto_arm_seg_preserves_explicit_expression_call() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    let tgt_call = call_name(0, &["PXP_", "_OFF"]);
    let mut ej0_body = vec![0xA4]; // Return(PXP_._OFF())
    ej0_body.extend_from_slice(&tgt_call);
    let ej0 = method("_EJ0", &ej0_body);
    let ps3 = method("_PS3", &tgt_call);
    let adr = name_dword("_ADR", 0x0001_0000);
    let callers1 = scope_abs(&["_SB_", "PC00", "PEG1"], &cat(&[&adr, &ej0]));
    let callers2 = scope_abs(&["_SB_", "PC00", "PEG1"], &ps3);
    let target = power_res("PXP_", &method("_OFF", &[0xA3]));
    let pr_scope = scope_abs(&["_SB_", "PC00", "PEG1"], &target);
    let body = [callers1, callers2, pr_scope].concat();
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let plan = plan_auto_with_method(&mut tables, 1, PlanMode::D3, PatchMethod::ArmSeg, &[]);
    assert!(plan.refusal.is_none(), "refusal: {:?} notes: {:?}", plan.refusal, plan.notes);
    assert_eq!(plan.tables.iter().map(|tp| tp.edits.len()).sum::<usize>(), 1);
    assert!(
        plan.warnings.iter().any(|w| w.contains("IMPLICIT ENTRY")),
        "implicit entry warning expected: {:?}", plan.warnings
    );
}

#[test]
fn auto_arm_seg_shared_wrapper_residual_ambient_path_refused() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    let tgt_call = call_name(0, &["PXP_", "_OFF"]);
    let wrap = method("WRAP", &tgt_call);
    let ej0 = method("_EJ0", &call_name(0, &["WRAP"]));
    // _PS3 directly calls the target (patchable edge) AND the shared
    // explicit wrapper (ambient path that survives the direct cut).
    let ps3_body = cat(&[&tgt_call, &call_name(0, &["WRAP"])]);
    let ps3 = method("_PS3", &ps3_body);
    let adr = name_dword("_ADR", 0x0001_0000);
    let callers1 = scope_abs(
        &["_SB_", "PC00", "PEG1"],
        &cat(&[&adr, &wrap, &ej0]),
    );
    let callers2 = scope_abs(&["_SB_", "PC00", "PEG1"], &ps3);
    let target = power_res("PXP_", &method("_OFF", &[0xA3]));
    let pr_scope = scope_abs(&["_SB_", "PC00", "PEG1"], &target);
    let body = [callers1, callers2, pr_scope].concat();
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let plan = plan_auto_with_method(&mut tables, 1, PlanMode::D3, PatchMethod::ArmSeg, &[]);
    let refusal = plan.refusal.clone().unwrap_or_default();
    assert!(
        refusal.contains("residual ambient path remains") && refusal.contains("WRAP"),
        "shared-wrapper residual path must refuse: refusal={:?} notes={:?}",
        plan.refusal,
        plan.notes
    );
    assert!(plan.tables.is_empty(), "refusal must plan zero writes");
}

#[test]
fn auto_arm_seg_pinned_caller_typo_refused_and_scope_ambiguity_warned() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    // Two same-named callers in different scopes both call the target;
    // pinning the NameSeg matches both (full paths reported) - and a typo
    // entry refuses the whole plan.
    let tgt_call = call_name(0, &["PXP_", "_OFF"]);
    let ps3 = method("_PS3", &tgt_call);
    let adr = name_dword("_ADR", 0x0001_0000);
    let s1 = scope_abs(&["_SB_", "PC00", "PEG1"], &cat(&[&adr, &ps3]));
    let abs_call = call_name_abs(&["_SB_", "PC00", "PEG1", "PXP_", "_OFF"]);
    let s2 = scope_abs(&["_SB_", "PC00", "PEG2"], &method("_PS3", &abs_call));
    let target = power_res("PXP_", &method("_OFF", &[0xA3]));
    let pr_scope = scope_abs(&["_SB_", "PC00", "PEG1"], &target);
    let body = [s1, s2, pr_scope].concat();
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::D3,
        PatchMethod::ArmSeg,
        &[String::from("_PS3")],
    );
    assert!(plan.refusal.is_none(), "refusal: {:?}", plan.refusal);
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.contains("distinct caller paths") && w.contains("PC00.PEG2._PS3")),
        "scope ambiguity warning with full paths expected: {:?}", plan.warnings
    );
    assert!(
        plan.notes.iter().any(|n| n.contains("\\_SB_.PC00.PEG2._PS3")),
        "notes must report full caller paths: {:?}", plan.notes
    );

    let mut t2 = header(b"SSDT", body.len());
    t2.extend_from_slice(&body);
    let mut tables = vec![TableScan::new(t2).expect("table ok")];
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::D3,
        PatchMethod::ArmSeg,
        &[String::from("_PS3"), String::from("TYPO")],
    );
    assert!(
        plan.refusal
            .as_deref()
            .unwrap_or("")
            .contains("matched no call site"),
        "typo entry must refuse: {:?}", plan.refusal
    );
    assert!(plan.tables.is_empty());
}

#[test]
fn scan_reports_expression_callers_and_implicit_entry_warning() {
    use acpi_auto_core::{
        implicit_entry_warning, target_callers, target_expression_sites,
    };
    let tgt_call = call_name(0, &["PXP_", "_OFF"]);
    let ps3 = method("_PS3", &tgt_call);
    let mut osc_body = vec![0xA4]; // Return(PXP_._OFF())
    osc_body.extend_from_slice(&tgt_call);
    let osc = method("_OSC", &osc_body);
    let adr = name_dword("_ADR", 0x0001_0000);
    let callers = scope_abs(&["_SB_", "PC00", "PEG1"], &cat(&[&adr, &ps3, &osc]));
    let target = power_res("PXP_", &method("_OFF", &[0xA3]));
    let pr_scope = scope_abs(&["_SB_", "PC00", "PEG1"], &target);
    let body = [callers, pr_scope].concat();
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let t = TableScan::new(t).expect("table ok");
    let tables = [t];
    let target_path = vec![
        String::from("_SB_"),
        String::from("PC00"),
        String::from("PEG1"),
        String::from("PXP_"),
        String::from("_OFF"),
    ];
    let callers = target_callers(&tables, &target_path, &[]).expect("callers");
    let names: Vec<Vec<String>> = callers.iter().map(|(p, _)| p.clone()).collect();
    assert!(
        names.iter().any(|p| p.last().map(|s| s.as_str()) == Some("_OSC")),
        "expression caller must be included: {callers:?}"
    );
    assert!(names.iter().any(|p| p.last().map(|s| s.as_str()) == Some("_PS3")));
    let expr = target_expression_sites(&tables, &target_path).expect("expr sites");
    assert_eq!(expr.len(), 1, "one expression site: {expr:?}");
    assert_eq!(expr[0].0.last().map(|s| s.as_str()), Some("_OSC"));
    assert_eq!(&tables[0].buf[expr[0].1..expr[0].2], &tgt_call[..]);
    let w = implicit_entry_warning(b'a', "_OFF", &target_path).expect("rule-a warning");
    assert!(w.contains("IMPLICIT ENTRY") && w.contains("AML call sites only"));
    assert!(implicit_entry_warning(b'c', "GC6I", &target_path).is_some());
    assert!(implicit_entry_warning(b'b', "POFF", &target_path).is_none());
}

#[test]
fn call_walker_fails_closed_on_unknown_expression_name() {
    // Old behavior assumed any unresolved expression NameString was
    // zero-argument data, silently misaligning the TermList. Unknown
    // names now fail closed; known NameOp locals still parse as data.
    let mut bad_body = vec![0xA4]; // Return(NOPE)
    bad_body.extend_from_slice(b"NOPE");
    let bad = method("BAD_", &bad_body);
    let body = scope_abs(&["_SB_", "PC00"], &bad);
    let mut tbl = header(b"SSDT", body.len());
    tbl.extend_from_slice(&body);
    let t = TableScan::new(tbl).expect("table ok");
    let err = t
        .calls_in_named_method("BAD_", None, None)
        .expect_err("unknown expression NameString must fail closed");
    assert!(
        err.contains("unresolved expression NameString"),
        "unexpected error: {err}"
    );

    // Name(AAAA, Zero) then Return(AAAA): AAAA is a known local data
    // name and must parse without error.
    let mut ok_body = vec![0x08, b'A', b'A', b'A', b'A', 0x00, 0xA4];
    ok_body.extend_from_slice(b"AAAA");
    let ok = method("OKAY", &ok_body);
    let body = scope_abs(&["_SB_", "PC00"], &ok);
    let mut tbl = header(b"SSDT", body.len());
    tbl.extend_from_slice(&body);
    let t = TableScan::new(tbl).expect("table ok");
    let calls = t
        .calls_in_named_method("OKAY", None, None)
        .expect("known local data NameString must parse");
    assert!(calls.is_empty());
}

#[test]
fn expression_known_named_object_kinds_parse_and_unknown_still_fails() {
    let mut defs: Vec<(&str, Vec<u8>, &str)> = Vec::new();
    // Name(\NM01, Zero)
    let mut name = vec![0x08];
    name.extend(rooted_name(&["NM01"]));
    name.push(0x00);
    defs.push(("Name", name, "NM01"));
    // Alias(\NM01, \AL01)
    let mut alias = vec![0x06];
    alias.extend(rooted_name(&["NM01"]));
    alias.extend(rooted_name(&["AL01"]));
    defs.push(("Alias", alias, "AL01"));
    // OperationRegion(\RP01, SystemMemory, 0, 4)
    let mut opreg = vec![0x5B, 0x80];
    opreg.extend(rooted_name(&["RP01"]));
    opreg.extend_from_slice(&[0x00, 0x00, 0x0A, 0x04]);
    defs.push(("OpRegion", opreg, "RP01"));
    // DataRegion(\DR01, 0, 0, 0)
    let mut datareg = vec![0x5B, 0x88];
    datareg.extend(rooted_name(&["DR01"]));
    datareg.extend_from_slice(&[0x00, 0x00, 0x00]);
    defs.push(("DataRegion", datareg, "DR01"));
    // Field(\RP01, ByteAcc, NoLock, Preserve) { FLD1, 8 }
    let mut field_payload = rooted_name(&["RP01"]);
    field_payload.extend_from_slice(b"FLD1\x08");
    let mut field = vec![0x5B, 0x81];
    field.extend(pkg1(&field_payload));
    defs.push(("Field", field, "FLD1"));
    // Mutex(\MTX1, 0) / Event(\EVT1)
    let mut mutex = vec![0x5B, 0x01];
    mutex.extend(rooted_name(&["MTX1"]));
    mutex.push(0x00);
    defs.push(("Mutex", mutex, "MTX1"));
    let mut event = vec![0x5B, 0x02];
    event.extend(rooted_name(&["EVT1"]));
    defs.push(("Event", event, "EVT1"));
    // Containers: Device, Processor, PowerRes, ThermalZone, Scope.
    let mut dev = vec![0x5B, 0x82];
    dev.extend(pkg1(&rooted_name(&["DV01"])));
    defs.push(("Device", dev, "DV01"));
    let mut proc_payload = rooted_name(&["PR01"]);
    proc_payload.extend_from_slice(&[0u8; 6]);
    let mut proc = vec![0x5B, 0x83];
    proc.extend(pkg1(&proc_payload));
    defs.push(("Processor", proc, "PR01"));
    let mut pwr_payload = rooted_name(&["PW01"]);
    pwr_payload.extend_from_slice(&[0u8; 3]);
    let mut pwr = vec![0x5B, 0x84];
    pwr.extend(pkg1(&pwr_payload));
    defs.push(("PowerRes", pwr, "PW01"));
    let mut tz = vec![0x5B, 0x85];
    tz.extend(pkg1(&rooted_name(&["TZ01"])));
    defs.push(("ThermalZone", tz, "TZ01"));
    let mut sc = vec![0x10];
    sc.extend(pkg1(&rooted_name(&["SC01"])));
    defs.push(("Scope", sc, "SC01"));
    // External non-method object.
    defs.push(("External", external_obj(&["EX01"], 1, 0), "EX01"));

    for (kind, def, data_name) in defs {
        let mut body_bytes = vec![0xA4]; // Return(data_name)
        body_bytes.extend_from_slice(data_name.as_bytes());
        let m = method("USER", &body_bytes);
        let scoped = scope_abs(&["_SB_", "PC00"], &m);
        let body = cat(&[&def, &scoped]);
        let mut tbl = header(b"SSDT", body.len());
        tbl.extend_from_slice(&body);
        let t = TableScan::new(tbl).expect("table ok");
        let calls = t
            .calls_in_named_method("USER", None, None)
            .unwrap_or_else(|e| panic!("{kind} expression data must parse: {e}"));
        assert!(calls.is_empty(), "{kind} produced unexpected calls: {calls:?}");
    }

    // Adversarial alignment: an unresolved call-looking NameString with an
    // argument byte after it must still fail closed (never assume zero args).
    let mut bad_body = vec![0xA4]; // Return(NOPE(0))
    bad_body.extend_from_slice(b"NOPE");
    bad_body.push(0x00);
    let bad = method("BAD2", &bad_body);
    let scoped = scope_abs(&["_SB_", "PC00"], &bad);
    let mut tbl = header(b"SSDT", scoped.len());
    tbl.extend_from_slice(&scoped);
    let t = TableScan::new(tbl).expect("table ok");
    let err = t
        .calls_in_named_method("BAD2", None, None)
        .expect_err("unknown expression call must fail closed");
    assert!(
        err.contains("unresolved expression NameString"),
        "unexpected error: {err}"
    );
}

#[test]
fn real_y9000k_arm_seg_auto_call_graph() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    let load = || -> Vec<TableScan> { load_y9000k_tables() };
    let mut tables = load();
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::All,
        PatchMethod::ArmSeg,
        &[],
    );
    assert!(
        plan.refusal.is_none(),
        "refusal: {:?}; notes: {:?}",
        plan.refusal,
        plan.notes
    );
    let mut names: Vec<_> = plan.targets.iter().map(|t| t.name.clone()).collect();
    names.sort();
    assert_eq!(names, vec!["GC6I", "POFF", "_OFF"]);
    assert!(plan.notes.iter().any(|n| n.contains("arm_seg auto call-graph")));
    let mut edits: Vec<(usize, usize, usize)> = plan
        .tables
        .iter()
        .flat_map(|tp| tp.edits.iter().map(move |e| (tp.table, e.off, e.len)))
        .collect();
    edits.sort();
    assert_eq!(
        edits,
        vec![
            // VDOF -> PEG1.POFF (DSDT)
            (0, 0x67391, 11),
            // ambient calls to GC6I in other-port PXP_._OFF methods (ssdt-0a)
            (11, 0x441a, 15),
            (11, 0x4436, 15),
            (11, 0x4da5, 15),
            (11, 0x4dc1, 15),
            (11, 0x60c9, 15),
            (11, 0x60e5, 15),
            (11, 0x6d04, 15),
            (11, 0x6d20, 15),
            // _PS3 -> PXP._OFF and NVJT -> GC6I (ssdt-0c)
            (13, 0x86c, 23),
            (13, 0x12a1, 15),
            (13, 0x12ca, 15),
            // PEGP._OFF wrapper -> PEG1.POFF (ssdt-10)
            (17, 0xd7, 19),
        ]
    );
    // Explicit path call edges must remain factory-intact:
    // _EJ0 -> PXP._OFF @ssdt-0c 0x2c89, PXP._OFF -> POFF @ssdt-0a
    // 0x789d/0x7908, and PXP._OFF -> GC6I @ssdt-0a 0x7840/0x785c.
    for forbidden in [
        (13usize, 0x2c89usize),
        (11, 0x789d),
        (11, 0x7908),
        (11, 0x7840),
        (11, 0x785c),
    ] {
        assert!(
            !edits.iter().any(|&(t, off, _)| (t, off) == forbidden),
            "explicit edge {forbidden:?} was patched; edits={edits:?}"
        );
    }
    // Apply every planned edit and verify through the real patch engine.
    for tp in &plan.tables {
        let ti = tp.table;
        for e in &tp.edits {
            assert!(
                e.new[..e.len].iter().all(|&b| b == 0xA3),
                "call edit must be all NoOp"
            );
            assert_eq!(&e.old[..e.len], &tables[ti].buf[e.off..e.off + e.len]);
        }
        acpi_patch_core::verify_edits(&tables[ti].buf, &tp.edits).unwrap();
        let sig: [u8; 4] = tables[ti].buf[..4].try_into().unwrap();
        acpi_patch_core::apply(&mut tables[ti].buf, &tp.edits);
        acpi_patch_core::verify_applied(&tables[ti].buf, &sig, &tp.edits).unwrap();
        assert!(acpi_patch_core::checksum_ok(&tables[ti].buf));
    }

    // Developer-pinned caller list: _PS3 + VDOF + NVJT patches only those
    // arms; other ambient callers and all explicit callers stay untouched.
    let mut tables = load();
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::All,
        PatchMethod::ArmSeg,
        &[
            String::from("_PS3"),
            String::from("VDOF"),
            String::from("NVJT"),
        ],
    );
    assert!(
        plan.refusal.is_none(),
        "refusal: {:?}; notes: {:?}",
        plan.refusal,
        plan.notes
    );
    assert!(plan.notes.iter().any(|n| n.contains("explicit caller list")));
    let mut edits: Vec<(usize, usize, usize)> = plan
        .tables
        .iter()
        .flat_map(|tp| tp.edits.iter().map(move |e| (tp.table, e.off, e.len)))
        .collect();
    edits.sort();
    assert_eq!(
        edits,
        vec![
            (0, 0x67391, 11),
            (13, 0x86c, 23),
            (13, 0x12a1, 15),
            (13, 0x12ca, 15),
        ]
    );
}

#[test]
fn real_y9000k_guard() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    let mut tables = load_y9000k_tables();
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::All,
        PatchMethod::Guard,
        &[],
    );
    assert!(
        plan.refusal.is_none(),
        "refusal: {:?}; notes: {:?}",
        plan.refusal,
        plan.notes
    );
    let mut names: Vec<_> = plan.targets.iter().map(|t| t.name.clone()).collect();
    names.sort();
    assert_eq!(names, vec!["GC6I", "POFF", "_OFF"]);

    // Public target gate + one explicit redirect; _PR0/_PR3 are untouched.
    let mut edits: Vec<(usize, usize, usize)> = plan
        .tables
        .iter()
        .flat_map(|tp| tp.edits.iter().map(move |e| (tp.table, e.off, e.len)))
        .collect();
    edits.sort();
    assert_eq!(
        edits,
        vec![
            // PXP_._OFF (@0x7739, 467 B) and PEG1.POFF (@0x7c02, 272 B)
            (11, 0x7739, 467),
            (11, 0x7c02, 272),
            // GC6I (@0xe00, 138 B) and _EJ0 -> PXP_._OFF final NameSeg
            (13, 0xe00, 138),
            (13, 0x2c9c, 4),
        ]
    );
    for forbidden in [0x7d19usize, 0x7d28] {
        assert!(
            !plan
                .tables
                .iter()
                .flat_map(|tp| tp.edits.iter())
                .any(|e| e.off == forbidden),
            "_PRx list @{forbidden:#x} must remain factory-intact under guard"
        );
    }
    for tp in &plan.tables {
        let ti = tp.table;
        for e in &tp.edits {
            if e.len == 4 && ti == 13 && e.off == 0x2c9c {
                assert_eq!(&e.old[..4], b"_OFF");
                assert_eq!(&e.new[..4], b"G000");
            } else {
                assert_eq!(&e.new[..2], &[0xA4, 0x00]);
                assert!(e.new[2..e.len].iter().all(|&b| b == 0xA3));
                assert_eq!(&e.old[..e.len], &tables[ti].buf[e.off..e.off + e.len]);
            }
        }
    }

    let g = plan.guard.as_ref().expect("Y9000K guard helpers");
    assert_eq!(g.helpers.len(), 3);
    let got: Vec<_> = g
        .helpers
        .iter()
        .map(|h| {
            (
                h.method_path.join("."),
                h.scope_path.join("."),
                h.private_seg.clone(),
                h.body_len,
                h.internal_redirects,
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            (
                String::from("_SB_.PC00.PEG1.PXP_._OFF"),
                String::from("_SB_.PC00.PEG1.PXP_"),
                String::from("G000"),
                467,
                4
            ),
            (
                String::from("_SB_.PC00.PEG1.POFF"),
                String::from("_SB_.PC00.PEG1"),
                String::from("G001"),
                272,
                0
            ),
            (
                String::from("_SB_.PC00.GC6I"),
                String::from("_SB_.PC00"),
                String::from("G002"),
                138,
                0
            ),
        ]
    );

    // Apply every planned edit through the real patch engine.
    for tp in &plan.tables {
        let ti = tp.table;
        acpi_patch_core::verify_edits(&tables[ti].buf, &tp.edits).unwrap();
        let sig: [u8; 4] = tables[ti].buf[..4].try_into().unwrap();
        acpi_patch_core::apply(&mut tables[ti].buf, &tp.edits);
        acpi_patch_core::verify_applied(&tables[ti].buf, &sig, &tp.edits).unwrap();
        assert!(acpi_patch_core::checksum_ok(&tables[ti].buf));
    }
    for range in [0x7739..0x7739 + 467, 0x7c02..0x7c02 + 272] {
        assert_eq!(&tables[11].buf[range.start..range.start + 2], &[0xA4, 0x00]);
        assert!(tables[11].buf[range.start + 2..range.end]
            .iter()
            .all(|&b| b == 0xA3));
    }
    // _PR0/_PR3 survive untouched byte-for-byte.
    for range in [0x7d19..0x7d21, 0x7d28..0x7d30] {
        assert_eq!(
            &tables[11].buf[range],
            &[0xA4, 0x12, 0x06, 0x01, 0x50, 0x58, 0x50, 0x5F]
        );
    }

    // Append the helper AML to the last SSDT copy and verify the generated
    // ACPI table parses and carries the private copies with their original
    // body lengths and redirected internal calls.
    let host_ti = tables.len() - 1;
    let host_edits: Vec<_> = plan
        .tables
        .iter()
        .filter(|tp| tp.table == host_ti)
        .flat_map(|tp| tp.edits.iter().cloned())
        .collect();
    let new_host = acpi_patch_core::build_appended_table(
        &tables[host_ti].buf,
        &host_edits,
        &g.helper_aml,
    )
    .expect("host table with helpers builds");
    assert!(acpi_patch_core::checksum_ok(&new_host));
    let scan = TableScan::new(new_host).expect("appended helper table scans");
    let paths = scan.all_method_paths().expect("helper paths");
    let want_paths = vec![
        vec!["_SB_", "PC00", "PEG1", "PXP_", "G000"],
        vec!["_SB_", "PC00", "PEG1", "G001"],
        vec!["_SB_", "PC00", "G002"],
    ];
    for want in &want_paths {
        let want: Vec<String> = want.iter().map(|s| s.to_string()).collect();
        assert!(paths.iter().any(|p| p == &want), "missing helper {want:?}: {paths:?}");
    }
    let g000_path: Vec<String> = want_paths[0].iter().map(|s| s.to_string()).collect();
    let g000 = scan
        .methods
        .iter()
        .find_map(|m| {
            (scan.method_path_at(m.op_off).ok().as_deref()
                == Some(g000_path.as_slice()))
            .then_some(m)
        })
        .expect("private G000 method");
    assert_eq!(g000.body_end - g000.body_start, 467);
    let hb = &scan.buf[g000.body_start..g000.body_end];
    assert_eq!(hb.windows(4).filter(|w| *w == b"G001").count(), 2);
    assert_eq!(hb.windows(4).filter(|w| *w == b"G002").count(), 2);
    assert!(
        g.helper_aml.len() < 2048,
        "helper AML should stay compact: {}",
        g.helper_aml.len()
    );
}

/// Synthetic table modeling the L2 guard class: anchored PEG1 with rule-a
/// PXP_._OFF (calls PEG1.POFF + PC00.GC6I), rule-b PEG1.POFF (duplicate in
/// PEG2), rule-c PC00.GC6I called from the anchored PXP_._OFF, an explicit
/// `_EJ0` calling PXP_._OFF, and an ambient `_PS3` also calling it.
fn build_guard_table() -> Vec<u8> {
    let call_poff = call_name(0, &["POFF"]);
    let call_gc6 = call_name_abs(&["_SB_", "PC00", "GC6I"]);
    let mut pxp_off_body = Vec::new();
    pxp_off_body.extend_from_slice(&call_poff);
    pxp_off_body.extend_from_slice(&call_gc6);
    let pxp = power_res("PXP_", &method("_OFF", &pxp_off_body));
    let call_pxp = call_name(0, &["PXP_", "_OFF"]);
    let ej0 = method("_EJ0", &call_pxp);
    let ps3 = method("_PS3", &call_pxp);
    let poff = method("POFF", &[0xA3, 0xA3]);
    let poff_other = method("POFF", &[0xA3, 0xA3]);
    let gc6 = method("GC6I", &[0xA3, 0xA3]);
    // One top-level term per pkg1 packet so every synthetic package stays
    // within the test helper's one-byte PkgLength limit; repeated Scope
    // blocks extend the same ACPI scopes.
    let body = cat(&[
        &scope_abs(&["_SB_", "PC00", "PEG1"], &name_dword("_ADR", 0x0001_0000)),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &ej0),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &ps3),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &poff),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &pxp),
        &scope_abs(&["_SB_", "PC00", "PEG2"], &poff_other),
        &scope_abs(&["_SB_", "PC00"], &gc6),
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    acpi_patch_core::fix_checksum(&mut t);
    t
}

#[test]
fn auto_guard_public_gate_private_helpers_and_explicit_redirect() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    let mut tables = vec![TableScan::new(build_guard_table()).expect("table ok")];
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::All,
        PatchMethod::Guard,
        &[],
    );
    assert!(
        plan.refusal.is_none(),
        "refusal: {:?}; notes: {:?}",
        plan.refusal,
        plan.notes
    );
    let mut names: Vec<_> = plan.targets.iter().map(|t| t.name.clone()).collect();
    names.sort();
    assert_eq!(names, vec!["GC6I", "POFF", "_OFF"]);

    let edits: Vec<_> = plan
        .tables
        .iter()
        .flat_map(|tp| tp.edits.iter())
        .collect();
    assert_eq!(edits.len(), 4, "3 public gate edits + 1 explicit rename: {:?}", plan.notes);
    let g = plan.guard.as_ref().expect("guard helpers");
    assert_eq!(g.helpers.len(), 3);
    assert_eq!(g.helpers[0].private_seg, "G000");
    assert_eq!(g.helpers[0].internal_redirects, 2);
    assert_eq!(g.helpers[1].private_seg, "G001");
    assert_eq!(g.helpers[2].private_seg, "G002");

    // Ambient _PS3 call stays pointed at public no-op target; only the
    // explicit _EJ0 call gets the 4-byte final-NameSeg rename.
    let renames: Vec<_> = edits
        .iter()
        .filter(|e| e.len == 4)
        .map(|e| (e.old[..4].to_vec(), e.new[..4].to_vec()))
        .collect();
    assert_eq!(renames, vec![(b"_OFF".to_vec(), b"G000".to_vec())]);

    // Apply all edits to a fresh copy and build the appended helper table.
    let mut tables2 = vec![TableScan::new(build_guard_table()).expect("table2 ok")];
    for tp in &plan.tables {
        let ti = tp.table;
        acpi_patch_core::verify_edits(&tables2[ti].buf, &tp.edits).unwrap();
        acpi_patch_core::apply(&mut tables2[ti].buf, &tp.edits);
        let sig: [u8; 4] = tables2[ti].buf[..4].try_into().unwrap();
        acpi_patch_core::verify_applied(&tables2[ti].buf, &sig, &tp.edits).unwrap();
    }
    let new_host = acpi_patch_core::build_appended_table(
        &tables2[0].buf,
        &[],
        &g.helper_aml,
    )
    .expect("guard host append builds");
    let scan = TableScan::new(new_host).expect("helper table scans");
    let paths = scan.all_method_paths().expect("helper paths");
    let want_paths = vec![
        vec!["_SB_", "PC00", "PEG1", "PXP_", "G000"],
        vec!["_SB_", "PC00", "PEG1", "G001"],
        vec!["_SB_", "PC00", "G002"],
    ];
    for want in &want_paths {
        let want: Vec<String> = want.iter().map(|s| s.to_string()).collect();
        assert!(paths.iter().any(|p| p == &want), "missing {want:?}: {paths:?}");
    }
    let g000_path: Vec<String> = want_paths[0].iter().map(|s| s.to_string()).collect();
    let g000 = scan
        .methods
        .iter()
        .find_map(|m| {
            (scan.method_path_at(m.op_off).ok().as_deref()
                == Some(g000_path.as_slice()))
            .then_some(m)
        })
        .expect("G000 helper");
    let body = &scan.buf[g000.body_start..g000.body_end];
    assert_eq!(body.windows(4).filter(|w| *w == b"G001").count(), 1);
    assert_eq!(body.windows(4).filter(|w| *w == b"G002").count(), 1);
    // Structural resolution inside the generated table: the private
    // copy's internal calls resolve to the sibling helpers, and the
    // explicit _EJ0 call resolves to G000 (ambient _PS3 stays on public).
    let g000_calls = scan
        .calls_in_named_method("G000", None, None)
        .expect("G000 internal calls parse");
    let g000_resolved: Vec<String> = g000_calls
        .iter()
        .map(|c| c.resolved_path.join("."))
        .collect();
    assert!(
        g000_resolved.iter().any(|p| p == "_SB_.PC00.PEG1.G001"),
        "G000 -> G001 unresolved: {g000_resolved:?}"
    );
    assert!(
        g000_resolved.iter().any(|p| p == "_SB_.PC00.G002"),
        "G000 -> G002 unresolved: {g000_resolved:?}"
    );
    let ej_calls = scan
        .calls_in_named_method("_EJ0", None, None)
        .expect("_EJ0 call parses");
    assert_eq!(ej_calls.len(), 1);
    assert_eq!(
        ej_calls[0].resolved_path.join("."),
        "_SB_.PC00.PEG1.PXP_.G000"
    );
    let ps3_calls = scan
        .calls_in_named_method("_PS3", None, None)
        .expect("_PS3 call parses");
    assert_eq!(ps3_calls.len(), 1);
    assert_eq!(
        ps3_calls[0].resolved_path.join("."),
        "_SB_.PC00.PEG1.PXP_._OFF"
    );
}

#[test]
fn auto_guard_redirects_expression_call_in_explicit_closure() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    // _EJ0 calls the target inside Return(...) (expression position, not
    // a standalone zero-arg call statement). Guard's final-NameSeg rename
    // works in both positions.
    let call_pxp = call_name(0, &["PXP_", "_OFF"]);
    let mut ej_body = vec![0xA4]; // Return(PXP_._OFF())
    ej_body.extend_from_slice(&call_pxp);
    let ej0 = method("_EJ0", &ej_body);
    let pxp = power_res("PXP_", &method("_OFF", &[0xA3, 0xA3]));
    let body = cat(&[
        &scope_abs(&["_SB_", "PC00", "PEG1"], &name_dword("_ADR", 0x0001_0000)),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &ej0),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &pxp),
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    acpi_patch_core::fix_checksum(&mut t);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::All,
        PatchMethod::Guard,
        &[],
    );
    assert!(plan.refusal.is_none(), "refusal: {:?}", plan.refusal);
    let g = plan.guard.as_ref().expect("explicit expression path crossed target");
    assert_eq!(g.helpers.len(), 1);
    assert_eq!(g.helpers[0].private_seg, "G000");
    let edits: Vec<_> = plan
        .tables
        .iter()
        .flat_map(|tp| tp.edits.iter())
        .collect();
    assert_eq!(edits.len(), 2, "public body gate + explicit rename");
    let rename = edits.iter().find(|e| e.len == 4).expect("rename edit");
    assert_eq!(&rename.old[..4], b"_OFF");
    assert_eq!(&rename.new[..4], b"G000");
}

#[test]
fn auto_guard_without_explicit_root_is_full_nop_equivalent() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    // Same class but no _EJ0 root: guard warns and gates public bodies,
    // with no helper table copy needed.
    let call_pxp = call_name(0, &["PXP_", "_OFF"]);
    let ps3 = method("_PS3", &call_pxp);
    let pxp = power_res("PXP_", &method("_OFF", &call_pxp));
    let body = cat(&[
        &scope_abs(&["_SB_", "PC00", "PEG1"], &name_dword("_ADR", 0x0001_0000)),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &ps3),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &pxp),
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    acpi_patch_core::fix_checksum(&mut t);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::All,
        PatchMethod::Guard,
        &[],
    );
    assert!(plan.refusal.is_none(), "refusal: {:?}", plan.refusal);
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.contains("no GPU-anchored _EJ* explicit path")),
        "missing no-root guard warning: {:?}",
        plan.warnings
    );
    assert!(plan.guard.is_none(), "no explicit path => no private helpers");
    assert_eq!(
        plan.tables
            .iter()
            .flat_map(|tp| tp.edits.iter())
            .count(),
        1
    );
    let e = &plan.tables[0].edits[0];
    assert_eq!(&e.new[..2], &[0xA4, 0x00]);
}

#[test]
fn auto_guard_explicit_path_bypass_needs_no_helpers() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    // ASUS G614JV-like topology: _EJ0 calls PEG1.POFF directly and never
    // reaches the classified PXP_._OFF / GC6I targets. Guard must public-
    // gate both targets and need no private helper copy (no table copy).
    let call_gc6 = call_name_abs(&["_SB_", "PC00", "GC6I"]);
    let pxp = power_res("PXP_", &method("_OFF", &call_gc6));
    let poff = method("POFF", &[0xA3, 0xA3]);
    let ej0 = method("_EJ0", &call_name(0, &["POFF"]));
    let gc6 = scope_abs(&["_SB_", "PC00"], &method("GC6I", &[0xA3, 0xA3]));
    let body = cat(&[
        &scope_abs(&["_SB_", "PC00", "PEG1"], &name_dword("_ADR", 0x0001_0000)),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &poff),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &ej0),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &pxp),
        &gc6,
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    acpi_patch_core::fix_checksum(&mut t);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::All,
        PatchMethod::Guard,
        &[],
    );
    assert!(plan.refusal.is_none(), "refusal: {:?}", plan.refusal);
    let mut names: Vec<_> = plan.targets.iter().map(|t| t.name.clone()).collect();
    names.sort();
    assert_eq!(names, vec!["GC6I", "_OFF"]);
    assert!(
        plan.guard.is_none(),
        "explicit path bypasses targets => no helper table injection needed"
    );
    assert_eq!(
        plan.tables
            .iter()
            .flat_map(|tp| tp.edits.iter())
            .count(),
        2,
        "only two public target body gates"
    );
    assert!(
        plan.notes
            .iter()
            .any(|n| n.contains("no target crossed") && n.contains("no private helper")),
        "missing bypass note: {:?}",
        plan.notes
    );
    // Explicit _EJ0 -> POFF call stays untouched (POFF is not a target and
    // is not renamed).
    assert!(
        !plan
            .tables
            .iter()
            .flat_map(|tp| tp.edits.iter())
            .any(|e| e.len == 4),
        "no explicit rename expected"
    );
}

#[test]
fn auto_guard_skips_colliding_helper_names() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    let call_pxp = call_name(0, &["PXP_", "_OFF"]);
    let ej0 = method("_EJ0", &call_pxp);
    let pxp = power_res("PXP_", &method("_OFF", &[0xA3, 0xA3]));
    // Existing non-method name G000 in the target scope must force the
    // helper allocator to pick the next free NameSeg (G001).
    let existing = name_value("G000", &[0x00]);
    let body = cat(&[
        &scope_abs(&["_SB_", "PC00", "PEG1"], &name_dword("_ADR", 0x0001_0000)),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &existing),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &ej0),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &pxp),
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    acpi_patch_core::fix_checksum(&mut t);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::All,
        PatchMethod::Guard,
        &[],
    );
    assert!(plan.refusal.is_none(), "refusal: {:?}", plan.refusal);
    let g = plan.guard.as_ref().expect("helpers");
    assert_eq!(g.helpers[0].private_seg, "G001");
    let rename = plan
        .tables
        .iter()
        .flat_map(|tp| tp.edits.iter())
        .find(|e| e.len == 4)
        .expect("explicit rename");
    assert_eq!(&rename.old[..4], b"_OFF");
    assert_eq!(&rename.new[..4], b"G001");
}

#[test]
fn auto_guard_shared_intermediate_method_stays_ambient_safe_in_gc6_mode() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    // Explicit _EJ0 -> WRAP -> GC6I, while ambient _PS3 -> WRAP also calls
    // WRAP. In GC6-only mode PXP_._OFF is not selected; copied methods are
    // GC6I (target) and WRAP (shared intermediate). WRAP's original body
    // must stay untouched so ambient _PS3 -> WRAP still reaches public
    // GC6I no-op; only the explicit root redirects to private copies.
    let wrap = method("WRAP", &call_name(0, &["GC6I"]));
    let ej0 = method("_EJ0", &call_name(0, &["WRAP"]));
    let ps3 = method("_PS3", &call_name(0, &["WRAP"]));
    let gc6 = method("GC6I", &[0xA3, 0xA3]);
    let body = cat(&[
        &scope_abs(&["_SB_", "PC00", "PEG1"], &name_dword("_ADR", 0x0001_0000)),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &wrap),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &ej0),
        &scope_abs(&["_SB_", "PC00", "PEG1"], &ps3),
        &scope_abs(&["_SB_", "PC00"], &gc6),
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    acpi_patch_core::fix_checksum(&mut t);
    let mut tables = vec![TableScan::new(t).expect("table ok")];
    let wrap_body_before = {
        let w = tables[0].methods.iter().find(|m| m.name == "WRAP").unwrap();
        tables[0].buf[w.body_start..w.body_end].to_vec()
    };
    let plan = plan_auto_with_method(
        &mut tables,
        1,
        PlanMode::Gc6,
        PatchMethod::Guard,
        &[],
    );
    assert!(
        plan.refusal.is_none(),
        "refusal: {:?}; notes: {:?}",
        plan.refusal,
        plan.notes
    );
    let names: Vec<_> = plan.targets.iter().map(|t| t.name.clone()).collect();
    assert_eq!(names, vec!["GC6I"]);
    let g = plan.guard.as_ref().expect("helpers");
    let helpers: Vec<_> = g
        .helpers
        .iter()
        .map(|h| (h.method_path.join("."), h.private_seg.clone()))
        .collect();
    assert_eq!(
        helpers,
        vec![
            (String::from("_SB_.PC00.GC6I"), String::from("G000")),
            (String::from("_SB_.PC00.PEG1.WRAP"), String::from("G001")),
        ],
        "target copy first, intermediate copy second: {:?}",
        plan.notes
    );
    let edits: Vec<_> = plan
        .tables
        .iter()
        .flat_map(|tp| tp.edits.iter())
        .collect();
    assert_eq!(edits.len(), 2, "public GC6I gate + root _EJ0 -> WRAP redirect");
    let rename = edits.iter().find(|e| e.len == 4).expect("root redirect");
    assert_eq!(&rename.old[..4], b"WRAP");
    assert_eq!(&rename.new[..4], b"G001");

    // Apply source edits; WRAP's original body must stay byte-identical.
    let mut tables2 = vec![TableScan::new({
        let mut t = header(b"SSDT", body.len());
        t.extend_from_slice(&body);
        acpi_patch_core::fix_checksum(&mut t);
        t
    })
    .expect("table2 ok")];
    for tp in &plan.tables {
        let ti = tp.table;
        acpi_patch_core::verify_edits(&tables2[ti].buf, &tp.edits).unwrap();
        acpi_patch_core::apply(&mut tables2[ti].buf, &tp.edits);
        let sig: [u8; 4] = tables2[ti].buf[..4].try_into().unwrap();
        acpi_patch_core::verify_applied(&tables2[ti].buf, &sig, &tp.edits).unwrap();
    }
    let w = tables2[0].methods.iter().find(|m| m.name == "WRAP").unwrap();
    assert_eq!(
        &tables2[0].buf[w.body_start..w.body_end],
        wrap_body_before.as_slice(),
        "shared intermediate original body must remain untouched"
    );

    let new_host =
        acpi_patch_core::build_appended_table(&tables2[0].buf, &[], &g.helper_aml)
            .expect("append helpers");
    let scan = TableScan::new(new_host).expect("helper table scans");
    // Ambient _PS3 -> WRAP -> public GC6I stays on the public path.
    let ps3_calls = scan
        .calls_in_named_method("_PS3", None, None)
        .expect("_PS3 calls");
    assert_eq!(ps3_calls[0].resolved_path.join("."), "_SB_.PC00.PEG1.WRAP");
    let wrap_calls = scan
        .calls_in_named_method("WRAP", None, None)
        .expect("WRAP calls");
    assert_eq!(wrap_calls[0].resolved_path.join("."), "_SB_.PC00.GC6I");
    // Explicit _EJ0 -> private WRAP copy -> private GC6I copy.
    let ej_calls = scan
        .calls_in_named_method("_EJ0", None, None)
        .expect("_EJ0 calls");
    assert_eq!(ej_calls[0].resolved_path.join("."), "_SB_.PC00.PEG1.G001");
    let g001_calls = scan
        .calls_in_named_method("G001", None, None)
        .expect("G001 calls");
    assert_eq!(g001_calls[0].resolved_path.join("."), "_SB_.PC00.G000");
}

#[test]
fn guard_table_copy_and_xsdt_entry_edit_roundtrip() {
    // Synthetic host SSDT with one public target; build_appended_table
    // appends AML, updates length/checksum; tree_entry_edit updates an
    // XSDT entry in place and rollback restores the exact tree bytes.
    let mut tables = vec![TableScan::new(build_guard_table()).expect("table ok")];
    let plan = acpi_auto_core::plan_auto_with_method(
        &mut tables,
        1,
        acpi_auto_core::PlanMode::All,
        acpi_auto_core::PatchMethod::Guard,
        &[],
    );
    let g = plan.guard.as_ref().expect("guard helpers");
    let host_edits: Vec<_> = plan
        .tables
        .iter()
        .filter(|tp| tp.table == 0)
        .flat_map(|tp| tp.edits.iter().cloned())
        .collect();
    let original = tables[0].buf.clone();
    let new_host = acpi_patch_core::build_appended_table(
        &original,
        &host_edits,
        &g.helper_aml,
    )
    .expect("append builds");
    assert_eq!(
        u32::from_le_bytes(new_host[4..8].try_into().unwrap()) as usize,
        new_host.len()
    );
    assert!(acpi_patch_core::checksum_ok(&new_host));
    assert_eq!(&new_host[..4], b"SSDT");

    // Synthetic XSDT: 36-byte header + one 8-byte entry.
    let mut xsdt = header(b"XSDT", 8);
    let old_ptr = 0x1234_5000u64;
    xsdt.extend_from_slice(&old_ptr.to_le_bytes());
    acpi_patch_core::fix_checksum(&mut xsdt);
    let before = xsdt.clone();
    let new_ptr = new_host.as_ptr() as usize as u64;
    let edit = acpi_patch_core::tree_entry_edit(&xsdt, 36, 8, new_ptr).expect("tree edit");
    acpi_patch_core::verify_edits(&xsdt, &[edit]).unwrap();
    acpi_patch_core::apply(&mut xsdt, &[edit]);
    acpi_patch_core::verify_applied(&xsdt, b"XSDT", &[edit]).unwrap();
    assert_eq!(
        u64::from_le_bytes(xsdt[36..44].try_into().unwrap()),
        new_ptr
    );
    acpi_patch_core::rollback(&mut xsdt, &[edit]);
    assert_eq!(xsdt, before);
    // Mismatched old pointer / bad alignment refuses.
    let mut bad = before.clone();
    bad[36..44].copy_from_slice(&0x9999u64.to_le_bytes());
    acpi_patch_core::fix_checksum(&mut bad);
    assert!(acpi_patch_core::verify_edits(&bad, &[edit]).is_err());
    assert!(acpi_patch_core::tree_entry_edit(&xsdt, 37, 8, new_ptr).is_err());
}

#[test]
fn warning_arm_y9000k_flags_explicit_hotswitch_path() {
    use acpi_auto_core::{
        explicit_conflict_targets, explicit_graph, explicit_report_lines,
        plan_auto_with_method, plan_auto_with_mode, target_callers, PatchMethod, PlanMode,
    };
    let load = || -> Vec<TableScan> { load_y9000k_tables() };

    let mut tables = load();
    let anchors = acpi_scan_core::find_anchors(&tables, 1);
    assert!(anchors.strong);
    let (targets, _) = classify(&mut tables, 1);
    assert_eq!(targets.len(), 3);
    let conflicts = explicit_conflict_targets(&tables, &anchors.strong_paths, &targets)
        .expect("explicit conflict scan");
    let got: Vec<String> = conflicts.iter().map(|p| p.join(".")).collect();
    assert_eq!(
        got,
        vec![
            "_SB_.PC00.PEG1.PXP_._OFF",
            "_SB_.PC00.PEG1.POFF",
            "_SB_.PC00.GC6I"
        ],
        "Y9000K explicit _EJ0 path must cross all three rail-cut targets"
    );

    // Scan S0 report: call graph edges + explicit crossing + WARN line.
    let graph = explicit_graph(&tables, &anchors.strong_paths).expect("explicit graph");
    let target_paths: Vec<Vec<String>> = targets
        .iter()
        .map(|t| tables[t.table].method_path_at(t.op_off).unwrap())
        .collect();
    let lines = explicit_report_lines(&graph, &target_paths);
    let joined = lines.join("\n");
    for want in [
        "EXPLICIT EDGE \\_SB_.PC00.PEG1.PEGP._EJ0 -> \\_SB_.PC00.PEG1.PXP_._OFF target=true",
        "EXPLICIT EDGE \\_SB_.PC00.PEG1.PXP_._OFF -> \\_SB_.PC00.PEG1.POFF target=true",
        "EXPLICIT CHECK target \\_SB_.PC00.PEG1.PXP_._OFF crossed=true",
        "EXPLICIT CHECK target \\_SB_.PC00.PEG1.POFF crossed=true",
        "EXPLICIT RESULT: conflict - explicit _EJ* path crosses 3 rail-cut target(s)",
    ] {
        assert!(joined.contains(want), "missing {want:?} in report lines:\n{joined}");
    }
    assert!(
        lines.iter().any(|l| l.starts_with("WARN HOTSWITCH:")),
        "missing WARN line: {lines:?}"
    );

    // Caller annotation: PXP_._OFF has one explicit caller (_EJ0) and
    // an ambient caller (_PS3).
    let pxp = targets.iter().find(|t| t.name == "_OFF").expect("PXP_._OFF");
    let pxp_path = tables[pxp.table].method_path_at(pxp.op_off).unwrap();
    let callers = target_callers(&tables, &pxp_path, &graph.reachable).expect("callers");
    assert!(
        callers.iter().any(|(p, ex)| p.last().map(|s| s.as_str()) == Some("_EJ0") && *ex),
        "callers: {callers:?}"
    );
    assert!(
        callers.iter().any(|(p, ex)| p.last().map(|s| s.as_str()) == Some("_PS3") && !*ex),
        "callers: {callers:?}"
    );

    // Default full_nop all-tier plan emits the hot-switch warning.
    let mut tables = load();
    let plan = plan_auto_with_mode(&mut tables, 1, PlanMode::All);
    assert!(plan.refusal.is_none(), "refusal: {:?}", plan.refusal);
    let w = plan.warnings.join(" ");
    assert!(
        w.contains("HOTSWITCH")
            && w.contains("hot-switch to iGPU")
            && w.contains("PXP_._OFF")
            && w.contains("POFF")
            && w.contains("GC6I"),
        "warnings: {:?}",
        plan.warnings
    );

    // D3-only tier warns about its selected D3/rail-cut targets, not GC6I.
    let mut tables = load();
    let d3 = plan_auto_with_mode(&mut tables, 1, PlanMode::D3);
    assert!(d3.refusal.is_none(), "refusal: {:?}", d3.refusal);
    let wd3 = d3.warnings.join(" ");
    assert!(
        wd3.contains("HOTSWITCH")
            && wd3.contains("PXP_._OFF")
            && wd3.contains("POFF")
            && !wd3.contains("GC6I"),
        "d3 warnings: {:?}",
        d3.warnings
    );

    // arm_seg auto preserves the explicit _EJ* closure -> no conflict warning.
    let mut tables = load();
    let seg = plan_auto_with_method(&mut tables, 1, PlanMode::All, PatchMethod::ArmSeg, &[]);
    assert!(seg.refusal.is_none(), "refusal: {:?}", seg.refusal);
    assert!(
        !seg.warnings.iter().any(|w| w.contains("HOTSWITCH")),
        "arm_seg auto must preserve explicit path without warning: {:?}",
        seg.warnings
    );

    // Developer-pinned ambient callers only -> also no warning.
    let list = [
        String::from("_PS3"),
        String::from("VDOF"),
        String::from("NVJT"),
    ];
    let seg_list = plan_auto_with_method(&mut tables, 1, PlanMode::All, PatchMethod::ArmSeg, &list);
    assert!(seg_list.refusal.is_none(), "refusal: {:?}", seg_list.refusal);
    assert!(
        !seg_list.warnings.iter().any(|w| w.contains("HOTSWITCH")),
        "ambient-only caller list must not cut explicit path: {:?}",
        seg_list.warnings
    );
}

#[test]
fn g614jv_patched_acpi_set_idempotence_and_locator_pins() {
    // Tracked G614JV 19-table dump (ad107-28e0): RplSBTbt/Opt2Tabl are the
    // post-patch runtime tables (bodies already Return(0)+NoOp). The scan
    // classifier must skip them idempotently, while the shipped v2 locator
    // metadata must still resolve to the exact recorded body windows.
    let base = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/evidence/ad107-28e0-hotswitch-acpi-1215/raw"
    );
    let mut files: Vec<_> = std::fs::read_dir(base)
        .expect("tracked G614JV raw dump")
        .map(|e| e.unwrap().path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
            n.ends_with(".dat") && (n.starts_with("dsdt") || n.starts_with("ssdt"))
        })
        .collect();
    files.sort();
    assert_eq!(files.len(), 19);
    let mut tables: Vec<TableScan> = files
        .iter()
        .map(|f| TableScan::new(std::fs::read(f).expect("read dat")).expect("table ok"))
        .collect();
    let anchors = acpi_scan_core::find_anchors(&tables, 1);
    assert!(anchors.strong, "G614JV strong anchor");
    assert!(
        anchors
            .strong_paths
            .iter()
            .any(|p| p == &vec![String::from("_SB_"), String::from("PC00"), String::from("PEG1")]),
        "G614JV anchor path: {:?}",
        anchors.strong_paths
    );
    let (targets, notes) = classify(&mut tables, 1);
    assert!(
        targets.is_empty(),
        "already-neutralized G614JV targets must be skipped: {targets:?}"
    );
    assert!(
        notes.iter().any(|n| n.contains("SKIP neutralized") && n.contains("_OFF") && n.contains("0x74fe")),
        "missing neutralized PXP_._OFF note: {notes:?}"
    );
    assert!(
        notes.iter().any(|n| n.contains("SKIP neutralized") && n.contains("GC6I") && n.contains("0x5ce1")),
        "missing neutralized GC6I note: {notes:?}"
    );

    // Shipped v2 locator metadata resolves to the recorded body windows
    // even on the post-patch tables (locator is structural, not old-byte).
    let mut off_found = false;
    let mut gc6_found = false;
    for t in &tables {
        if let Ok((bs, be)) = t.locate_method_pick("_OFF", Some("PXP_"), Some(8)) {
            if (bs, be) == (0x74fe, 0x7663) {
                off_found = true;
            }
        }
        if let Ok((bs, be)) = t.locate_method_pick("GC6I", None, Some(1)) {
            if (bs, be) == (0x5ce1, 0x5d66) {
                gc6_found = true;
            }
        }
    }
    assert!(off_found, "RplSBTbt PXP_._OFF pick 8 did not resolve to 0x74fe..0x7663");
    assert!(gc6_found, "Opt2Tabl GC6I pick 1 did not resolve to 0x5ce1..0x5d66");

    // The tracked scan -> descriptor artifact parses and carries the two
    // exact locator records (hash pins remain the original pre-patch SHA).
    let desc_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/evidence/ad107-28e0-hibernate-acpi-1215/tx-acpi-patch.txt"
    );
    let desc = std::fs::read(desc_path).expect("tracked G614JV descriptor");
    let (mode, descs) = acpi_patch_core::parse_full(&desc).expect("G614JV descriptor parses");
    assert_eq!(mode, acpi_patch_core::ArmMode::Patch);
    assert_eq!(descs.len(), 2);
    assert_eq!(&descs[0].sig, b"SSDT");
    assert_eq!(&descs[0].oem_table_id[..8], b"RplSBTbt");
    assert_eq!(
        descs[0].sha256[..4],
        [0x57, 0x6a, 0xbc, 0xde],
        "RplSBTbt original hash pin prefix"
    );
    match &descs[0].edits[0] {
        acpi_patch_core::EditSpec::Locator { name, parent, pick } => {
            assert_eq!(name, "_OFF");
            assert_eq!(parent.as_deref(), Some("PXP_"));
            assert_eq!(*pick, Some(8));
        }
        other => panic!("unexpected RplSBTbt edit: {other:?}"),
    }
    assert_eq!(&descs[1].sig, b"SSDT");
    assert_eq!(&descs[1].oem_table_id[..8], b"Opt2Tabl");
    match &descs[1].edits[0] {
        acpi_patch_core::EditSpec::Locator { name, parent, pick } => {
            assert_eq!(name, "GC6I");
            assert!(parent.is_none());
            assert_eq!(*pick, Some(1));
        }
        other => panic!("unexpected Opt2Tabl edit: {other:?}"),
    }
}

#[test]
fn warning_arm_g614jv_does_not_flag_explicit_bypass() {
    use acpi_auto_core::{
        explicit_conflict_paths, explicit_graph, explicit_report_lines,
    };
    let base = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/evidence/ad107-28e0-hotswitch-acpi-1215/raw"
    );
    let mut files: Vec<_> = std::fs::read_dir(base)
        .expect("tracked G614JV raw dump")
        .map(|e| e.unwrap().path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
            n.ends_with(".dat") && (n.starts_with("dsdt") || n.starts_with("ssdt"))
        })
        .collect();
    files.sort();
    assert_eq!(files.len(), 19);
    let tables: Vec<TableScan> = files
        .iter()
        .map(|f| TableScan::new(std::fs::read(f).expect("read dat")).expect("table ok"))
        .collect();
    let anchors = acpi_scan_core::find_anchors(&tables, 1);
    assert!(anchors.strong, "G614JV strong anchor");
    let graph = explicit_graph(&tables, &anchors.strong_paths)
        .expect("G614JV explicit call-graph");
    let names: Vec<String> = graph.reachable.iter().map(|p| p.join(".")).collect();
    assert!(
        names.iter().any(|n| n == "_SB_.PC00.PEG1.PEGP._EJ0"),
        "explicit: {names:?}"
    );
    assert!(
        names.iter().any(|n| n == "_SB_.PC00.PEG1.POFF"),
        "G614JV _EJ0 must call PEG1.POFF directly: {names:?}"
    );
    // Target paths from the pre-patch scan report (`RplSBTbt`
    // PXP_._OFF + `Opt2Tabl` GC6I): neither is on the explicit path.
    assert!(
        !names.iter().any(|n| n == "_SB_.PC00.PEG1.PXP_._OFF"),
        "G614JV explicit path must bypass PXP_._OFF: {names:?}"
    );
    assert!(
        !names.iter().any(|n| n == "_SB_.PC00.PEG1.PEGP.GC6I"),
        "G614JV explicit path must bypass GC6I: {names:?}"
    );
    let target_paths = vec![
        vec![
            String::from("_SB_"),
            String::from("PC00"),
            String::from("PEG1"),
            String::from("PXP_"),
            String::from("_OFF"),
        ],
        vec![
            String::from("_SB_"),
            String::from("PC00"),
            String::from("PEG1"),
            String::from("PEGP"),
            String::from("GC6I"),
        ],
    ];
    let conflicts = explicit_conflict_paths(&tables, &anchors.strong_paths, &target_paths)
        .expect("G614JV conflict scan");
    assert!(
        conflicts.is_empty(),
        "G614JV must NOT emit hot-switch warning; conflicts={conflicts:?}"
    );

    // Scan S0 report: _EJ0 -> PEG1.POFF direct bypass, no WARN line.
    let lines = explicit_report_lines(&graph, &target_paths);
    let joined = lines.join("\n");
    assert!(
        joined.contains(
            "EXPLICIT EDGE \\_SB_.PC00.PEG1.PEGP._EJ0 -> \\_SB_.PC00.PEG1.POFF target=false"
        ),
        "missing direct _EJ0 -> PEG1.POFF edge: {joined}"
    );
    assert!(
        joined.contains(
            "EXPLICIT CHECK target \\_SB_.PC00.PEG1.PXP_._OFF crossed=false"
        ),
        "missing PXP_._OFF bypass check: {joined}"
    );
    assert!(
        joined.contains("EXPLICIT RESULT: no conflict - explicit _EJ* path bypasses rail-cut target(s)"),
        "missing bypass result: {joined}"
    );
    assert!(
        !lines.iter().any(|l| l.starts_with("WARN ")),
        "G614JV must not emit WARN: {lines:?}"
    );
}


#[test]
fn method_adr_fake_dword_in_buffer_and_string_does_not_anchor() {
    // Q74: fake DwordOp bytes inside Name(BUF0, Buffer(...)) and
    // Name(STR0, String(...)) in a Method(_ADR) body must not become an
    // anchor (the old raw byte scan accepted them). The executable Return
    // is Zero, so the structural walker sees zero Dword constants.
    let fake = [0x0Cu8, 0x00, 0x00, 0x01, 0x00];
    let mut buf_payload = vec![0x0A, 0x05]; // BufferSize = ByteConst 5
    buf_payload.extend_from_slice(&fake);
    let mut buf_op = vec![0x11];
    buf_op.extend_from_slice(&pkg1(&buf_payload));
    let mut str_op = vec![0x0D];
    str_op.extend_from_slice(&fake);
    str_op.push(0x00);
    let mut body = Vec::new();
    body.push(0x08);
    body.extend_from_slice(&seg("BUF0"));
    body.extend_from_slice(&buf_op);
    body.push(0x08);
    body.extend_from_slice(&seg("STR0"));
    body.extend_from_slice(&str_op);
    body.extend_from_slice(&[0xA4, 0x00]); // Return(Zero)
    let adr = method("_ADR", &body);
    let scope = scope_abs(&["_SB_", "PCI0", "PEG1"], &adr);
    let mut t = header(b"SSDT", scope.len());
    t.extend_from_slice(&scope);
    let t = TableScan::new(t).expect("table ok");
    assert!(
        t.adr_map().is_empty(),
        "fake Dword in Method(_ADR) data payload anchored: {:?}",
        t.adr_map()
    );
    let mut tables = vec![t];
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(cls.targets.is_empty(), "targets: {:?}", cls.targets);
    assert!(
        cls.notes.iter().any(|n| n.contains("weak name-only") || n.contains("no GPU anchor")),
        "notes: {:?}",
        cls.notes
    );
}

#[test]
fn adr_map_is_immutable_and_repeatable() {
    let t = TableScan::new(build_gpu_table()).expect("table ok");
    let a = t.adr_map();
    let b = t.adr_map();
    assert_eq!(a.len(), b.len());
    assert!(a.iter().zip(b.iter()).all(|(x, y)| x.0 == y.0 && x.1 == y.1));
    assert!(!t.adr_map_truncated());
}


#[test]
fn method_adr_unresolved_call_false_anchor_fails_closed_with_warning() {
    // Q83A/Q84B: Return(UNKN(0x00010000)) with UNKN unresolved must not
    // collect the leftover top-level Dword as an _ADR constant; the parse
    // failure is recorded as an advisory note, not a classification refusal.
    let mut body = vec![0xA4];
    body.extend_from_slice(&seg("UNKN"));
    body.push(0x0C);
    body.extend_from_slice(&0x0001_0000u32.to_le_bytes());
    let adr = method("_ADR", &body);
    let scope = scope_abs(&["_SB_", "PCI0", "PEG1"], &adr);
    let mut t = header(b"SSDT", scope.len());
    t.extend_from_slice(&scope);
    let t = TableScan::new(t).expect("table ok");
    assert!(
        t.adr_map().is_empty(),
        "unresolved call arg leaked into _ADR: {:?}",
        t.adr_map()
    );
    assert_eq!(t.adr_method_failure_count(), 1);
    assert!(t
        .adr_method_failure_first()
        .map(|(_, why)| why.contains("Dword"))
        .unwrap_or(false));
    let cls = acpi_scan_core::classify_checked_buses(&mut [t], &[1]);
    assert!(!cls.truncated, "Q84B must not refuse: {:?}", cls.notes);
    assert!(cls.targets.is_empty());
    assert!(
        cls.notes
            .iter()
            .any(|n| n.contains("Method(_ADR) body parse failure")),
        "notes: {:?}",
        cls.notes
    );
}

#[test]
fn method_adr_resolved_call_argument_anchors_with_shared_namespace() {
    // Q85A: a resolved 1-arg method call consumes its Dword argument as an
    // expression constant (shared namespace resolves Counter as argc=1).
    let mut calm = vec![0x14];
    let calm_body = [0xA4, 0x68]; // Return(Arg0)
    calm.extend_from_slice(&pkg1(&[b"CALM".as_slice(), &[0x01], &calm_body].concat()));
    let mut adr_body = vec![0xA4];
    adr_body.extend_from_slice(&seg("CALM"));
    adr_body.push(0x0C);
    adr_body.extend_from_slice(&0x0001_0000u32.to_le_bytes());
    let adr = method("_ADR", &adr_body);
    let scope = scope_abs(&["_SB_", "PCI0", "PEG1"], &cat(&[&calm, &adr]));
    let mut t = header(b"SSDT", scope.len());
    t.extend_from_slice(&scope);
    let t = TableScan::new(t).expect("table ok");
    let want_key: Vec<String> = vec![
        String::from("_SB_"),
        String::from("PCI0"),
        String::from("PEG1"),
    ];
    let m = t.adr_map();
    assert!(
        m.iter().any(|(k, v)| *k == want_key && v == &vec![0x10000u64]),
        "resolved call arg anchor missing: {m:?} failures={}",
        t.adr_method_failure_count()
    );
    assert_eq!(t.adr_method_failure_count(), 0);
}

#[test]
fn method_adr_structural_buffer_and_varpackage_consts_do_not_anchor() {
    // Q96: BufferSize / VarPackage NumElements Dword constants are
    // structural expression headers, not _ADR values.
    let buffer_body = {
        let mut payload = vec![0x0C];
        payload.extend_from_slice(&0x0001_0000u32.to_le_bytes());
        payload.push(0x00); // one ByteList byte
        let mut b = vec![0xA4, 0x11]; // Return(Buffer(...))
        b.extend_from_slice(&pkg1(&payload));
        b
    };
    let varpackage_body = {
        let mut payload = vec![0x0C];
        payload.extend_from_slice(&0x0001_0000u32.to_le_bytes());
        let mut b = vec![0xA4, 0x13]; // Return(VarPackage(...))
        b.extend_from_slice(&pkg1(&payload));
        b
    };
    for (label, body) in [
        ("buffer-size", buffer_body),
        ("varpackage-count", varpackage_body),
    ] {
        let adr = method("_ADR", &body);
        let scope = scope_abs(&["_SB_", "PCI0", "PEG1"], &adr);
        let mut t = header(b"SSDT", scope.len());
        t.extend_from_slice(&scope);
        let t = TableScan::new(t).expect("table ok");
        assert_eq!(t.adr_method_failure_count(), 0, "{label}: parse failed");
        assert!(
            !t.adr_map().iter().any(|(_, vals)| vals.contains(&0x10000u64)),
            "{label}: structural Dword leaked into adr_map: {:?}",
            t.adr_map()
        );
        let mut tables = vec![t];
        let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
        assert!(!cls.truncated, "{label}: notes {:?}", cls.notes);
        assert!(cls.targets.is_empty(), "{label}: targets {:?}", cls.targets);
    }

    // A real Return(Dword) constant still anchors.
    let mut real_body = vec![0xA4, 0x0C];
    real_body.extend_from_slice(&0x0001_0000u32.to_le_bytes());
    let adr = method("_ADR", &real_body);
    let scope = scope_abs(&["_SB_", "PCI0", "PEG1"], &adr);
    let mut t = header(b"SSDT", scope.len());
    t.extend_from_slice(&scope);
    let t = TableScan::new(t).expect("table ok");
    assert!(
        t.adr_map()
            .iter()
            .any(|(_, vals)| vals.contains(&0x10000u64)),
        "real Return(Dword) anchor missing: {:?}",
        t.adr_map()
    );
}

#[test]
fn empty_gpu_buses_weak_anchor_observation_parity() {
    // Q88A: no GPU bus supplied still reports weak PEGx observation in Rust.
    let off_body = {
        let mut b = vec![0x74, 0x0A, 0x02];
        b.extend_from_slice(&seg("PGOF"));
        b.extend_from_slice(&[0x0A, 0x00]);
        b
    };
    let pr = power_res("PXP_", &method("_OFF", &off_body));
    let scope = scope_abs(&["_SB_", "PC00", "PEG0"], &pr);
    let body = scope;
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let t = TableScan::new(t).expect("table ok");
    let anchors = acpi_scan_core::find_anchors_buses(std::slice::from_ref(&t), &[]);
    assert!(!anchors.strong);
    assert!(
        anchors.weak_names.iter().any(|w| w == "PEG0"),
        "weak names: {:?}",
        anchors.weak_names
    );
    let cls = acpi_scan_core::classify_checked_buses(&mut [t], &[]);
    assert!(!cls.truncated, "notes: {:?}", cls.notes);
    assert_eq!(cls.targets.len(), 1, "notes: {:?}", cls.notes);
    assert!(
        cls.notes
            .iter()
            .any(|n| n.contains("no GPU BDF supplied") && n.contains("observation only")),
        "notes: {:?}",
        cls.notes
    );
}

#[test]
fn rule_c_tolerates_caller_parse_failure_when_anchored_caller_resolves() {
    let gc6i = method("GC6I", &[0x74, 0x0A, 0x02, b'V', b'G', b'C', b'6', 0x0A, 0x00]);
    let caller = method("NVJT", &cat(&[&seg("GC6I"), &[0x0A, 0x00]]));
    // Contains the raw bytes GC6I inside a string literal followed by an
    // unsupported opcode: CallWalker must fail on BADX, but the resolved
    // anchored NVJT caller keeps rule-c usable.
    let bad = method("BADX", &[0x0D, b'G', b'C', b'6', b'I', 0x00, 0x02]);
    let pegp = scope_abs(&["PEGP"], &caller);
    let bad_scope = scope_abs(&["_SB_", "PC00", "PEG1"], &bad);
    let adr = name_dword("_ADR", 0x0001_0000);
    let peg1 = scope_abs(&["_SB_", "PC00", "PEG1"], &cat(&[&adr, &pegp]));
    let root_gc6i = scope_abs(&["_SB_", "PC00"], &gc6i);
    let body = cat(&[&peg1, &bad_scope, &root_gc6i]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let t = TableScan::new(t).expect("table ok");
    let (targets, notes) = classify(&mut [t], 1);
    assert!(
        targets.iter().any(|r| r.rule == b'c' && r.name == "GC6I"),
        "targets: {targets:?} notes: {notes:?}"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("rule-c WARNING") && n.contains("parse failure")),
        "missing tolerated-failure warning: {notes:?}"
    );
    assert!(
        !notes.iter().any(|n| n.contains("rule-c REFUSE GC6I")),
        "GC6I must not be refused when an anchored caller resolved: {notes:?}"
    );
}

#[test]
fn rule_c_refuses_when_no_caller_resolves_and_parse_failed() {
    let gc6i = method("GC6I", &[0x74, 0x0A, 0x02, b'V', b'G', b'C', b'6', 0x0A, 0x00]);
    let bad = method("BADX", &[0x0D, b'G', b'C', b'6', b'I', 0x00, 0x02]);
    let adr = name_dword("_ADR", 0x0001_0000);
    let bad_scope = scope_abs(&["_SB_", "PC00", "PEG1"], &bad);
    let peg1 = scope_abs(&["_SB_", "PC00", "PEG1"], &adr);
    let root_gc6i = scope_abs(&["_SB_", "PC00"], &gc6i);
    let body = cat(&[&peg1, &bad_scope, &root_gc6i]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    let t = TableScan::new(t).expect("table ok");
    let (targets, notes) = classify(&mut [t], 1);
    assert!(
        !targets.iter().any(|r| r.rule == b'c' && r.name == "GC6I"),
        "unresolved GC6I must stay refused: {targets:?} {notes:?}"
    );
    assert!(
        notes.iter().any(|n| {
            n.contains("rule-c REFUSE GC6I") && n.contains("structural call graph unavailable")
        }),
        "missing fail-closed refusal: {notes:?}"
    );
}

#[test]
fn caps_have_16x_headroom_for_large_servers() {
    assert_eq!(acpi_scan_core::MAX_TABLE, 16 * 1024 * 1024);
    assert_eq!(acpi_scan_core::MAX_RAW_CONTAINERS, 65536);
    assert_eq!(acpi_scan_core::MAX_METHODS, 65536);
    assert_eq!(acpi_patch_core::MAX_TABLE_LEN, 16 * 1024 * 1024);
}

#[test]
fn gpu_scaled_caps_cover_8_gpu_servers() {
    assert_eq!(acpi_scan_core::MAX_TARGETS, 64);
    assert_eq!(acpi_scan_core::MAX_ANCHORS, 256);
    assert_eq!(acpi_patch_core::MAX_DESCS, 16);
    assert_eq!(acpi_patch_core::MAX_EDITS, 128);
}

fn pkg_any(payload: &[u8]) -> Vec<u8> {
    if payload.len() + 1 <= 0x3F {
        let mut v = vec![(payload.len() + 1) as u8];
        v.extend_from_slice(payload);
        v
    } else {
        let total = payload.len() + 2;
        assert!(total <= 0xFFF);
        let mut v = vec![0x40 | ((total & 0x0F) as u8), (total >> 4) as u8];
        v.extend_from_slice(payload);
        v
    }
}

fn scope_abs_any(path_segs: &[&str], body: &[u8]) -> Vec<u8> {
    let mut name = Vec::new();
    if path_segs.len() == 1 {
        name.push(0x5C);
        name.extend_from_slice(&seg(path_segs[0]));
    } else {
        name.extend_from_slice(&[0x5C, 0x2F, path_segs.len() as u8]);
        for s in path_segs {
            name.extend_from_slice(&seg(s));
        }
    }
    let mut sc = vec![0x10];
    sc.extend_from_slice(&pkg_any(&cat(&[&name, body])));
    sc
}

#[test]
fn amd_optimus_opregion_arithmetic_offset_parses_strictly_and_classifies_pg00_off() {
    // 来自 #464 实机 AMD Optimus SSDT/Opt2Tabl 的真实 OperationRegion(RPCX) 字节序列。
    let rpcx_opregion: &[u8] = &[
        0x5b, 0x80, 0x52, 0x50, 0x43, 0x58, 0x00, 0x72, 0x72, 0x5c, 0x50, 0x45, 0x42, 0x53, 0x79,
        0x7a, 0x7b, 0x5c, 0x2f, 0x04, 0x5f, 0x53, 0x42, 0x5f, 0x50, 0x43, 0x49, 0x30, 0x47, 0x50,
        0x50, 0x30, 0x5f, 0x41, 0x44, 0x52, 0x0c, 0x00, 0x00, 0xff, 0x00, 0x00, 0x0a, 0x10, 0x00,
        0x0a, 0x0f, 0x00, 0x00, 0x79, 0x7b, 0x5c, 0x2f, 0x04, 0x5f, 0x53, 0x42, 0x5f, 0x50, 0x43,
        0x49, 0x30, 0x47, 0x50, 0x50, 0x30, 0x5f, 0x41, 0x44, 0x52, 0x0a, 0xff, 0x00, 0x0a, 0x0c,
        0x00, 0x00, 0x0b, 0x00, 0x10,
    ];
    let mut field = vec![0x5B, 0x81];
    field.extend_from_slice(&pkg_any(b"RPCX\x03RVID\x10"));

    // DSDT 锚点：\_SB_.PCI0.GPP0 (_ADR = 0x00010001) + PEGP。
    let gpp0_dsdt = device(
        "GPP0",
        &cat(&[&name_dword("_ADR", 0x0001_0001), &pegp_gpu_device()]),
    );
    let dsdt_body = scope_abs_any(&["_SB_", "PCI0"], &gpp0_dsdt);
    let mut dsdt_buf = header(b"DSDT", dsdt_body.len());
    dsdt_buf.extend_from_slice(&dsdt_body);

    // SSDT：Scope(\_SB_.PCI0.GPP0) 内 OperationRegion(RPCX) + Field + PowerResource(PG00)
    // 后接兄弟 Scope(\_SB_) 直达表尾。
    let pg00 = power_res(
        "PG00",
        &cat(&[
            &method("_STA", &[0xA4, 0x01]),
            &method("_OFF", &off_method_ev(b"DL23")),
        ]),
    );
    let gpp0_ssdt = scope_abs_any(
        &["_SB_", "PCI0", "GPP0"],
        &cat(&[rpcx_opregion, &field, &pg00]),
    );
    let trailing_sb = scope_abs_any(&["_SB_"], &name_value("DUMY", &[0x00]));
    let ssdt_body = cat(&[&gpp0_ssdt, &trailing_sb]);
    let mut ssdt_buf = header(b"SSDT", ssdt_body.len());
    ssdt_buf.extend_from_slice(&ssdt_body);

    let dsdt = TableScan::new(dsdt_buf).expect("dsdt ok");
    let ssdt = TableScan::new(ssdt_buf).expect("ssdt ok");
    assert!(
        !ssdt.degraded,
        "AMD Optimus arithmetic OpRegion must parse strictly without degrading"
    );
    let off_m = ssdt
        .methods
        .iter()
        .find(|m| m.name == "_OFF")
        .expect("_OFF method discovered");
    let cont = ssdt.container_of(off_m.op_off).expect("PG00 container");
    assert_eq!((cont.kind, cont.name.as_str()), ("PowerRes", "PG00"));
    assert_eq!(cont.grade, acpi_scan_core::Grade::Strict);

    let (targets, notes) = classify(&mut [dsdt, ssdt], 1);
    assert!(
        targets
            .iter()
            .any(|r| r.rule == b'a' && r.parent.as_deref() == Some("PG00") && r.name == "_OFF"),
        "expected PG00._OFF rule-a target, got targets={targets:?} notes={notes:?}"
    );
}

#[test]
fn malformed_or_deep_arithmetic_term_arg_degrades_without_crossing_container() {
    // 负控 1：Add 的 Target 为 ByteConst(0x0A) 必须判定畸形并降级，同时不越过外层 Scope，
    // 且后续真实 Method 不能被半截表达式误标为 opaque 而漏扫。
    // Concatenate("STR0", <非法 opcode 0xFE>, NullName) 后紧跟合法 Method(REAL)。
    let bad_opregion: &[u8] = &[
        0x5B, 0x80, b'B', b'A', b'D', b'R', 0x00, 0x73, 0x0D, b'S', b'T', b'R', b'0', 0x00, 0xFE,
        0x00, 0x0A, 0x04,
    ];
    let bad_target_name = name_value("BADN", &[0x72, 0x00, 0x01, 0x0A, 0x04]);
    let real_m = method("REAL", &[0xA4, 0x00]);
    let sc1 = scope_abs_any(&["_SB_", "SC01"], &cat(&[bad_opregion, &real_m]));
    let sc2 = scope_abs_any(&["_SB_", "SC02"], &bad_target_name);
    let body = cat(&[&sc1, &sc2]);
    let mut tbl = header(b"SSDT", body.len());
    tbl.extend_from_slice(&body);
    let scan = TableScan::new(tbl).expect("table ok");
    assert!(scan.degraded, "malformed arithmetic TermArg must degrade");
    assert!(
        scan.methods.iter().any(|m| m.name == "REAL"),
        "REAL method after failed expression must remain discoverable"
    );

    // 负控 2：超过 TERM_ARG_DEPTH(32) 层的 LNot 嵌套必须降级而非栈溢出。
    let mut deep_expr = vec![0x92u8; 33];
    deep_expr.push(0x00);
    let deep_name = name_value("DEEP", &deep_expr);
    let sc3 = scope_abs_any(&["_SB_", "SC03"], &deep_name);
    let mut tbl2 = header(b"SSDT", sc3.len());
    tbl2.extend_from_slice(&sc3);
    let scan2 = TableScan::new(tbl2).expect("deep table ok");
    assert!(scan2.degraded, "over-deep TermArg must fail closed and degrade");

    // 负控 3：DerefOf(0x83) 操作数必须是 SuperName；ByteConst 必须降级。
    let bad_deref = name_value("DERF", &[0x83, 0x0A, 0x01]);
    let sc4 = scope_abs_any(&["_SB_", "SC04"], &bad_deref);
    let mut tbl3 = header(b"SSDT", sc4.len());
    tbl3.extend_from_slice(&sc4);
    let scan3 = TableScan::new(tbl3).expect("deref table ok");
    assert!(scan3.degraded, "non-SuperName DerefOf operand must degrade");
}

fn build_rule_c_cross_table_corpus(
    helper_name: &str,
    helper_def: bool,
    extra_ext_arity: Option<u8>,
    shadow_helper_in_caller_table: bool,
    inject_bad_root_parent_table: bool,
) -> Vec<TableScan> {
    // DSDT: _SB_.PCI0.GPP0 (_ADR=0x00010001) + PEGP GPU anchor.
    let gpp0_dsdt = device(
        "GPP0",
        &cat(&[&name_dword("_ADR", 0x0001_0001), &pegp_gpu_device()]),
    );
    let dsdt_body = scope_abs_any(&["_SB_", "PCI0"], &gpp0_dsdt);
    let mut dsdt_buf = header(b"DSDT", dsdt_body.len());
    dsdt_buf.extend_from_slice(&dsdt_body);

    // SSDT-04: PG00._OFF calls \_SB_.PCI0.<helper_name>(0x7e) then \_SB_.PCI0.GC6I().
    let mut off_body = Vec::new();
    off_body.extend_from_slice(&[0x5C, 0x2F, 0x03]);
    off_body.extend_from_slice(b"_SB_PCI0");
    off_body.extend_from_slice(helper_name.as_bytes());
    off_body.extend_from_slice(&[0x0A, 0x7E]);
    off_body.extend_from_slice(&[0x5C, 0x2F, 0x03]);
    off_body.extend_from_slice(b"_SB_PCI0GC6I");
    let pg00 = power_res("PG00", &method("_OFF", &off_body));
    let gc6i = method("GC6I", &[0x74, 0x0A, 0x02, b'V', b'G', b'C', b'6', 0x0A, 0x00]);
    let mut ssdt4_parts = vec![
        scope_abs_any(&["_SB_", "PCI0", "GPP0"], &pg00),
        scope_abs_any(&["_SB_", "PCI0"], &gc6i),
    ];
    if shadow_helper_in_caller_table {
        // External(\_SB_.PCI0.M000, IntObj, 0) in caller table must shadow M000
        // even when a sibling SSDT defines Method(\_SB_.PCI0.M000, 1).
        let mut ext = vec![0x15, 0x5C, 0x2F, 0x03];
        ext.extend_from_slice(b"_SB_PCI0M000");
        ext.extend_from_slice(&[0x01, 0x00]);
        ssdt4_parts.push(ext);
    }
    let ssdt4_body = ssdt4_parts.concat();
    let mut ssdt4_buf = header(b"SSDT", ssdt4_body.len());
    ssdt4_buf.extend_from_slice(&ssdt4_body);

    let mut tables = vec![
        TableScan::new(dsdt_buf).expect("dsdt ok"),
        TableScan::new(ssdt4_buf).expect("ssdt4 ok"),
    ];

    if helper_def {
        // Sibling table defining \_SB_.PCI0.M000(1) -> Return(Zero).
        let mut helper_m = vec![0x14];
        helper_m.extend_from_slice(&pkg_any(b"M000\x01\xA4\x00"));
        let helper_body = scope_abs_any(&["_SB_", "PCI0"], &helper_m);
        let mut helper_buf = header(b"SSDT", helper_body.len());
        helper_buf.extend_from_slice(&helper_body);
        tables.push(TableScan::new(helper_buf).expect("helper ok"));
    }
    if let Some(arity) = extra_ext_arity {
        // Conflicting External(\_SB_.PCI0.M000, MethodObj, <arity>).
        let mut ext = vec![0x15, 0x5C, 0x2F, 0x03];
        ext.extend_from_slice(b"_SB_PCI0M000");
        ext.extend_from_slice(&[0x08, arity]);
        let mut ext_buf = header(b"SSDT", ext.len());
        ext_buf.extend_from_slice(&ext);
        tables.push(TableScan::new(ext_buf).expect("ext ok"));
    }
    if inject_bad_root_parent_table {
        // Root-level Method(^BADM, 0, Return(0)) passes TableScan::new but fails
        // build_corpus_namespace with "parent prefix above root".
        let mut bad_m = vec![0x14];
        bad_m.extend_from_slice(&pkg_any(b"^BADM\x00\xA4\x00"));
        let mut bad_buf = header(b"SSDT", bad_m.len());
        bad_buf.extend_from_slice(&bad_m);
        tables.push(TableScan::new(bad_buf).expect("bad table scans ok"));
    }
    tables
}

#[test]
fn rule_c_cross_table_helper_resolves_gc6i_caller() {
    let mut tables = build_rule_c_cross_table_corpus("M000", true, None, false, false);
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(!cls.truncated, "notes: {:?}", cls.notes);
    assert!(
        cls.targets.iter().any(|r| r.rule == b'c' && r.name == "GC6I"),
        "expected rule-c GC6I target, targets={:?} notes={:?}",
        cls.targets,
        cls.notes
    );
    assert!(
        !cls.notes.iter().any(|n| n.contains("rule-c REFUSE GC6I")),
        "unexpected refusal: {:?}",
        cls.notes
    );
}

#[test]
fn rule_c_missing_helper_still_refused_fail_closed() {
    let mut tables = build_rule_c_cross_table_corpus("NOPE", false, None, false, false);
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(!cls.truncated, "notes: {:?}", cls.notes);
    assert!(
        !cls.targets.iter().any(|r| r.rule == b'c' && r.name == "GC6I"),
        "missing helper must refuse GC6I: {:?}",
        cls.targets
    );
    assert!(
        cls.notes
            .iter()
            .any(|n| n.contains("rule-c REFUSE GC6I") && n.contains("unresolved standalone call")),
        "notes: {:?}",
        cls.notes
    );
}

#[test]
fn rule_c_conflicting_cross_table_arity_refused() {
    let mut tables = build_rule_c_cross_table_corpus("M000", true, Some(2), false, false);
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(!cls.truncated, "notes: {:?}", cls.notes);
    assert!(
        !cls.targets.iter().any(|r| r.rule == b'c' && r.name == "GC6I"),
        "conflicting arity must refuse GC6I: {:?}",
        cls.targets
    );
    assert!(
        cls.notes
            .iter()
            .any(|n| n.contains("rule-c REFUSE GC6I") && n.contains("conflicting method arity")),
        "notes: {:?}",
        cls.notes
    );
}

#[test]
fn rule_c_current_table_shadow_blocks_cross_table_entry() {
    let mut tables = build_rule_c_cross_table_corpus("M000", true, None, true, false);
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(!cls.truncated, "notes: {:?}", cls.notes);
    assert!(
        !cls.targets.iter().any(|r| r.rule == b'c' && r.name == "GC6I"),
        "caller-table shadow must block sibling M000: {:?}",
        cls.targets
    );
    assert!(
        cls.notes
            .iter()
            .any(|n| n.contains("rule-c REFUSE GC6I") && n.contains("unresolved standalone call")),
        "notes: {:?}",
        cls.notes
    );
}

#[test]
fn rule_c_single_table_corpus_ns_failure_refuses_gc6i() {
    let mut tables = build_rule_c_cross_table_corpus("M000", true, None, false, true);
    let cls = acpi_scan_core::classify_checked_buses(&mut tables, &[1]);
    assert!(!cls.truncated, "notes: {:?}", cls.notes);
    assert!(
        !cls.targets.iter().any(|r| r.rule == b'c' && r.name == "GC6I"),
        "corpus build failure must abort rule-c fail-closed: {:?}",
        cls.targets
    );
    assert!(
        cls.notes
            .iter()
            .any(|n| n.contains("rule-c REFUSE GC6I") && n.contains("corpus call index")),
        "notes: {:?}",
        cls.notes
    );
}
