//! Host-side tests for `loader/src/acpi_scan_core.rs` via `#[path]`
//! (same trick as acpi_patch.rs). Synthetic tables cover the structural
//! rules; the tracked TU106 dump pins the real-machine ground truth
//! (docs/evidence/tu106-1f07-acpi-dump, PG00._OFF @0x5df..0x5f8).

extern crate alloc;

#[path = "../../loader/src/acpi_scan_core.rs"]
mod acpi_scan_core;
#[path = "../../loader/src/acpi_patch_core.rs"]
mod acpi_patch_core;
#[path = "../../loader/src/acpi_auto_core.rs"]
mod acpi_auto_core;
use acpi_scan_core::{classify, TableScan};

/// Concatenate byte-slice parts (arrays of Vec don't concat directly).
fn cat(parts: &[&[u8]]) -> Vec<u8> {
    let mut v = Vec::new();
    for p in parts {
        v.extend_from_slice(p);
    }
    v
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

fn name_dword(name: &str, v: u32) -> Vec<u8> {
    let mut n = vec![0x08];
    n.extend_from_slice(&seg(name));
    n.extend_from_slice(&[0x0C]);
    n.extend_from_slice(&v.to_le_bytes());
    n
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

/// G614JV-shaped synthetic: root port with `_PR3`/`_S0W`, and a GC6-capable
/// `PXP_._OFF` body carrying GC6I/DL23/POFF call names. The auto tier must
/// prefer the capability gate (rename `_PR3`, neutralize `_S0W`) instead of
/// no-oping `_OFF`/`GC6I`.
fn build_gc6_gate_table() -> Vec<u8> {
    let off_body = {
        let mut b = vec![0x70, 0x0A, 0x01, 0x60]; // Store(1, Local0)
        b.extend_from_slice(&seg("GC6I"));
        b.extend_from_slice(&seg("DL23"));
        b.extend_from_slice(&seg("POFF"));
        b
    };
    let off_m = method("_OFF", &off_body);
    let pr = power_res("PXP_", &off_m);
    let adr = name_dword("_ADR", 0x0001_0000);
    let pr3 = method("_PR3", &[0xA4, 0x12, 0x06, 0x01, 0x50, 0x58, 0x50, 0x5F]);
    let s0w = method("_S0W", &[0xA4, 0x0A, 0x04]);
    let gc6i = method("GC6I", &[0xA4, 0x0A, 0x00]);
    // Keep each Scope package under the one-byte PkgLength helper's
    // 63-byte payload cap; both scopes resolve to the same anchored path.
    let body = cat(&[
        &scope_abs(&["_SB_", "PCI0", "PEG1"], &pr),
        &scope_abs(&["_SB_", "PCI0", "PEG1"], &cat(&[&adr, &pr3, &s0w, &gc6i])),
    ]);
    let mut t = header(b"SSDT", body.len());
    t.extend_from_slice(&body);
    t
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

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
    let mut t = TableScan::new(t).expect("table ok");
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
    let mut t = TableScan::new(t).expect("table ok");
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
    let mut t = TableScan::new(t).expect("table ok");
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
    let mut t = TableScan::new(t).expect("table ok");
    let (targets, notes) = classify(&mut [t], 1);
    assert!(targets.is_empty());
    assert!(notes.iter().any(|n| n.contains("no GPU anchor")));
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
    let mut t = TableScan::new(t).expect("table ok");
    let (targets, notes) = classify(&mut [t], 1);
    let poffs: Vec<_> = targets.iter().filter(|r| r.name == "POFF").collect();
    assert_eq!(poffs.len(), 1, "targets: {targets:?}");
    assert_eq!(poffs[0].rule, b'b');
    assert!(targets.iter().all(|r| r.name != "DL23"));
    assert!(notes.iter().any(|n| n.contains("DL23")), "notes: {notes:?}");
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
    let mut t = TableScan::new(t).expect("table ok");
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
    let mut t = TableScan::new(t).expect("table ok");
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
    let mut t = TableScan::new(bytes).expect("table ok");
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
fn auto_gate_gc6_off_hides_pr3_and_s0w_not_off_gc6i() {
    let mut tables = vec![TableScan::new(build_gc6_gate_table()).expect("table ok")];
    let plan = acpi_auto_core::plan_auto(&mut tables, 1);
    assert!(plan.refusal.is_none(), "refusal: {:?}", plan.refusal);
    let got: Vec<(u8, String)> = plan
        .targets
        .iter()
        .map(|t| (t.rule, t.name.clone()))
        .collect();
    assert_eq!(
        got,
        vec![(b'd', String::from("_PR3")), (b'e', String::from("_S0W"))],
        "notes: {:?}",
        plan.notes
    );
    assert!(plan.notes.iter().any(|n| n.contains("SKIP rule-a") || n.contains("capability gate")));
    assert_eq!(plan.tables.len(), 1);
    let tp = &plan.tables[0];
    assert_eq!(tp.edits.len(), 2);
    let rename = tp.edits.iter().find(|e| e.len == 4).expect("rename edit");
    assert_eq!(&rename.old[..4], b"_PR3");
    assert_eq!(&rename.new[..4], b"XPR3");
    acpi_patch_core::verify_edits(&tables[0].buf, &tp.edits).unwrap();
    let sig: [u8; 4] = tables[0].buf[..4].try_into().unwrap();
    acpi_patch_core::apply(&mut tables[0].buf, &tp.edits);
    acpi_patch_core::verify_applied(&tables[0].buf, &sig, &tp.edits).unwrap();
    assert!(acpi_patch_core::checksum_ok(&tables[0].buf));
    // Idempotent replay: XPR3 is present in the anchored scope, GC6I in
    // the real _OFF body is still present but the gate skips legacy edits.
    let plan2 = acpi_auto_core::plan_auto(&mut tables, 1);
    assert!(plan2.refusal.is_none(), "refusal: {:?}", plan2.refusal);
    assert!(plan2.targets.is_empty(), "targets: {:?}", plan2.targets);
    assert!(plan2.tables.is_empty());
    assert!(
        plan2.notes.iter().any(|n| n.contains("gate already applied")),
        "notes: {:?}",
        plan2.notes
    );
}

#[test]
fn auto_modes_d3_and_gc6_are_isolated() {
    // D3-only: capability gate (`_PR3` + `_S0W`) only; no _OFF/GC6I edit.
    let mut t = vec![TableScan::new(build_gc6_gate_table()).expect("table ok")];
    let d3 = acpi_auto_core::plan_auto_with_mode(&mut t, 1, acpi_auto_core::PlanMode::D3);
    assert!(d3.refusal.is_none(), "refusal: {:?}", d3.refusal);
    assert_eq!(
        d3.targets.iter().map(|x| (x.rule, x.name.as_str())).collect::<Vec<_>>(),
        vec![(b'd', "_PR3"), (b'e', "_S0W")],
        "notes: {:?}",
        d3.notes
    );
    assert!(d3.notes.iter().any(|n| n.contains("D3-only tier")));
    assert!(d3.tables.len() == 1 && d3.tables[0].edits.len() == 2);

    // GC6-only: one GC6I no-op target; `_PR3`/`_S0W`/`_OFF` untouched.
    let mut t = vec![TableScan::new(build_gc6_gate_table()).expect("table ok")];
    let gc6 = acpi_auto_core::plan_auto_with_mode(&mut t, 1, acpi_auto_core::PlanMode::Gc6);
    assert!(gc6.refusal.is_none(), "refusal: {:?}", gc6.refusal);
    assert_eq!(
        gc6.targets.iter().map(|x| (x.rule, x.name.as_str())).collect::<Vec<_>>(),
        vec![(b'c', "GC6I")],
        "notes: {:?}",
        gc6.notes
    );
    assert!(gc6.notes.iter().any(|n| n.contains("GC6-only tier")));
    assert!(gc6.tables.len() == 1 && gc6.tables[0].edits.len() == 1);
    let e = &gc6.tables[0].edits[0];
    assert_eq!((e.off, e.off + e.len), gc6.targets[0].body);
    assert_eq!(&e.new[..3], &[0xa4, 0x00, 0xa3]);
}

#[test]
fn auto_gate_real_g614jv_pr3_s0w_offsets() {
    // Tracked G614JV 19-table dump (taken on an auto-patch boot, so the
    // real _OFF/GC6I bytes are already neutralized). Mark the _OFF body
    // with a GC6I token in-memory to exercise the pristine-table gate
    // path, and verify the anchored root-port _PR3/_S0W sites resolve to
    // the exact ssdt6 offsets.
    let base = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/evidence/ad107-28e0-hotswitch-acpi-1215/raw"
    );
    let entries = std::fs::read_dir(base).unwrap_or_else(|e| panic!("raw dir: {e:?}"));
    let mut files: Vec<_> = entries
        .map(|e| e.unwrap().path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
            n.ends_with(".dat") && (n.starts_with("dsdt") || n.starts_with("ssdt"))
        })
        .collect();
    files.sort();
    let mut tables: Vec<TableScan> = files
        .iter()
        .map(|f| TableScan::new(std::fs::read(f).expect("read aml")).expect("table ok"))
        .collect();
    assert_eq!(tables.len(), 19);
    let rpl = tables
        .iter()
        .position(|t| &t.buf[16..24] == b"RplSBTbt")
        .expect("RplSBTbt table");
    // 0x74fe..0x7663 is the neutralized PXP_._OFF body in the tracked
    // dump; inject a token so classify sees the GC6-capable shape.
    assert_eq!(&tables[rpl].buf[0x74fe..0x7506], &[0xa4, 0x00, 0xa3, 0xa3, 0xa3, 0xa3, 0xa3, 0xa3]);
    tables[rpl].buf[0x7506..0x750a].copy_from_slice(b"GC6I");
    let plan = acpi_auto_core::plan_auto(&mut tables, 1);
    assert!(plan.refusal.is_none(), "refusal: {:?}", plan.refusal);
    let pr3 = plan.targets.iter().find(|t| t.rule == b'd').expect("_PR3 target");
    let s0w = plan.targets.iter().find(|t| t.rule == b'e').expect("_S0W target");
    assert_eq!(pr3.name, "_PR3");
    assert_eq!(pr3.table, rpl);
    assert_eq!(pr3.body, (0x79C3, 0x79C7));
    assert_eq!(s0w.name, "_S0W");
    assert_eq!(s0w.table, rpl);
    assert_eq!(s0w.body, (0x70CB, 0x70E2));
    let tp = &plan.tables[0];
    assert_eq!(tp.table, rpl);
    assert_eq!(tp.edits.len(), 2);
    acpi_patch_core::verify_edits(&tables[rpl].buf, &tp.edits).unwrap();
}

#[test]
fn real_y9000k_hybrid_parity() {
    // Cross-validation against the Python classifier's 3/3 ground truth
    // (untracked local dir; skipped on machines without it).
    let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../.y9000k-acpi-hybrid/acpi");
    let mut tables = Vec::new();
    let mut entries = match std::fs::read_dir(base) {
        Ok(e) => e,
        Err(_) => return, // not on this machine - skip
    };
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
    assert!(tables.len() >= 19);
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
}

