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
        t.locate_call("POFF", "CALL", None, None, None, None).is_err(),
        "two POFF calls without via/pick must refuse"
    );
    let s2 = t
        .locate_call("POFF", "CALL", None, None, None, Some(2))
        .expect("pick 2 selects PEG2");
    assert_eq!(&t.buf[s2.start..s2.end], &call2[..]);
    assert!(
        t.locate_call("POFF", "CALL", Some("PEG9"), None, None, None).is_err(),
        "unknown via must refuse"
    );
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
fn real_y9000k_arm_seg_auto_call_graph() {
    use acpi_auto_core::{plan_auto_with_method, PatchMethod, PlanMode};
    let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../.y9000k-acpi-hybrid/acpi");
    let entries = match std::fs::read_dir(base) {
        Ok(e) => e,
        Err(_) => return, // local untracked corpus; skip elsewhere
    };
    let mut files: Vec<_> = entries
        .map(|e| e.unwrap().path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
            n.ends_with(".aml") && (n.starts_with("dsdt") || n.starts_with("ssdt"))
        })
        .collect();
    files.sort();
    let load = || -> Vec<TableScan> {
        files
            .iter()
            .map(|f| TableScan::new(std::fs::read(f).expect("read aml")).expect("table ok"))
            .collect()
    };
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
fn warning_arm_y9000k_flags_explicit_hotswitch_path() {
    use acpi_auto_core::{
        explicit_conflict_targets, explicit_graph, explicit_report_lines,
        plan_auto_with_method, plan_auto_with_mode, target_callers, PatchMethod, PlanMode,
    };
    let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../.y9000k-acpi-hybrid/acpi");
    let entries = match std::fs::read_dir(base) {
        Ok(e) => e,
        Err(_) => return, // local untracked corpus; skip elsewhere
    };
    let mut files: Vec<_> = entries
        .map(|e| e.unwrap().path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
            n.ends_with(".aml") && (n.starts_with("dsdt") || n.starts_with("ssdt"))
        })
        .collect();
    files.sort();
    let load = || -> Vec<TableScan> {
        files
            .iter()
            .map(|f| TableScan::new(std::fs::read(f).expect("read aml")).expect("table ok"))
            .collect()
    };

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
