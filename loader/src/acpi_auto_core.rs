//! Pure, host-testable core of the experimental descriptor-free `auto`
//! tier of the `\tx-acpi-patch.txt` arm: one boot scans the live table
//! set, classifies with the exact scan-tier rules, and turns targets into
//! same-length edits - no descriptor file, no host round trip, no second
//! boot. GC6-capable root ports (`_OFF` containing `GC6I`) use the
//! capability gate (`_PR3` -> `XPR3`, `_S0W` -> Return(0)) instead of
//! lying no-ops on `_OFF`/`GC6I`, which would break driver-initiated
//! GCOFF with a TDR; other targets keep Return(0)+NoOp.
//!
//! Safety boundary (constitution §1.1/§1.5/§1.7): auto has no external
//! table-hash pin (the machine is new), so the gates moved into the
//! boot path:
//! - a STRONG `_ADR == bus<<16` anchor is required (weak PEGx names
//!   never write - that stays scan-tier read-only);
//! - caps are refusals: `MAX_TARGETS`/`MAX_EDITS`, duplicate table
//!   bytes, invalid body bounds, bodies shorter than Return(0) or over
//!   `MAX_EDIT_BYTES`, overlapping bodies;
//! - the caller verifies every edit against live bytes before any
//!   write, applies one table at a time, read-back verifies (new
//!   bytes + signature + checksum) and rolls back all tables on any
//!   failure. The UEFI wrapper in `acpi_patch.rs` owns those writes;
//!   this module only builds the plan.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::acpi_patch_core::{self as pc, Edit};
use crate::acpi_scan_core::{
    chain_exact_anchor, classify, find_anchors, path_str, Anchors, TableScan, Target, MAX_TARGETS,
};

/// Edits planned for one scanned table (index into the `TableScan`
/// slice handed to `plan_auto`).
#[derive(Debug, Clone)]
pub struct AutoTablePlan {
    pub table: usize,
    pub edits: Vec<Edit>,
}

/// Result of the pure auto plan. `refusal = Some(why)` means ZERO
/// table writes are allowed; `tables` is empty in that case.
#[derive(Debug, Clone)]
pub struct AutoPlan {
    pub targets: Vec<Target>,
    pub notes: Vec<String>,
    pub tables: Vec<AutoTablePlan>,
    pub refusal: Option<String>,
}

/// Strategy selected by the descriptor-free arm:
/// - `Auto`: smart full tier (capability gate when a GC6-capable root
///   port exposes anchored `_PR3`; otherwise legacy rule a/b/c no-ops);
/// - `D3`: ablation tier, capability gate only (`_PR3` + `_S0W`), never
///   `_OFF`/GC6I/GC6 path methods;
/// - `Gc6`: ablation tier, `GC6I` no-op only, leaving D3 admission
///   (`_PR3`/`_S0W`) and `_OFF`/rail-cut path untouched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanMode {
    Auto,
    D3,
    Gc6,
}

fn refused(targets: Vec<Target>, notes: Vec<String>, why: String) -> AutoPlan {
    AutoPlan {
        targets,
        notes,
        tables: Vec::new(),
        refusal: Some(why),
    }
}

/// Capability-gate strategy for root ports whose `_OFF` carries the
/// deferred GC6 (`TDGC`/`DGCX` -> `GC6I`) path: instead of turning
/// `_OFF`/`GC6I` into lying no-ops (which leaves the driver's GCOFF
/// state machine expecting a transition the hardware never performed ->
/// unresponsive GPU / UCodeReset TDR), hide the root port's `_PR3`
/// (`_PR3` -> `XPR3`, same 4 bytes) and optionally neutralize `_S0W` to
/// `Return(0)`. The OS then never negotiates D3cold/GCOFF for this port,
/// while the real `_OFF`/`_ON`/`GC6I` and the direct GHelper `POFF`
/// hot-switch path remain intact.
fn capability_gate_targets(
    tables: &[TableScan],
    anchors: &Anchors,
    old_targets: &[Target],
    notes: &mut Vec<String>,
    require_gc6_off: bool,
) -> GateOutcome {
    if require_gc6_off
        && !old_targets.iter().any(|t| {
            t.rule == b'a'
                && t.name == "_OFF"
                && tables
                    .get(t.table)
                    .map(|tbl| tbl.body_has_name(t.body.0, t.body.1, b"GC6I"))
                    .unwrap_or(false)
        })
    {
        return GateOutcome::NotApplicable;
    }

    let mut pr3: Vec<(usize, usize, usize, String)> = Vec::new(); // (table, op_off, name_off, chain_path)
    for (ti, t) in tables.iter().enumerate() {
        for m in &t.methods {
            if m.name == "_PR3" {
                // Reused TableScan after an in-place gate apply can carry
                // a stale method name; treat the renamed bytes as already
                // hidden rather than refusing.
                if t.buf.get(m.name_off..m.name_off + 4) == Some(&b"XPR3"[..]) {
                    continue;
                }
                let chain = t.chain_for(m.op_off);
                if chain_exact_anchor(anchors, &chain) {
                    pr3.push((ti, m.op_off, m.name_off, path_str(&chain)));
                }
            }
        }
        for (op_off, name_off, _end) in t.find_name_op_sites("_PR3") {
            if t.inside_method_body(op_off) {
                continue;
            }
            let chain = t.chain_for(op_off);
            if chain_exact_anchor(anchors, &chain) {
                pr3.push((ti, op_off, name_off, path_str(&chain)));
            }
        }
    }
    pr3.sort();
    pr3.dedup();

    if pr3.is_empty() {
        // Already gated (idempotent replay): `_PR3` renamed to `XPR3`.
        let mut xpr3 = Vec::new();
        for (ti, t) in tables.iter().enumerate() {
            for m in &t.methods {
                let hidden = t.buf.get(m.name_off..m.name_off + 4) == Some(&b"XPR3"[..]);
                if hidden {
                    let chain = t.chain_for(m.op_off);
                    if chain_exact_anchor(anchors, &chain) {
                        xpr3.push((ti, m.op_off));
                    }
                }
            }
            for (op_off, _, _end) in t.find_name_op_sites("XPR3") {
                if t.inside_method_body(op_off) {
                    continue;
                }
                let chain = t.chain_for(op_off);
                if chain_exact_anchor(anchors, &chain) {
                    xpr3.push((ti, op_off));
                }
            }
        }
        xpr3.sort();
        xpr3.dedup();
        if !xpr3.is_empty() {
            notes.push(format!(
                "SKIP capability gate already applied (XPR3 present in anchored root-port scope; {} legacy target(s) untouched)",
                old_targets.len()
            ));
            return GateOutcome::AlreadyApplied;
        }
        notes.push(String::from(
            "capability gate unavailable: no anchored _PR3 in root-port scope",
        ));
        return GateOutcome::NotApplicable;
    }
    if pr3.len() != 1 {
        return GateOutcome::Refuse(format!(
            "ambiguous anchored _PR3 sites ({}) - refusing capability gate/legacy fallback",
            pr3.len()
        ));
    }
    let (pr3_ti, pr3_op, pr3_name_off, pr3_path) = &pr3[0];
    if tables[*pr3_ti].buf.get(*pr3_name_off..*pr3_name_off + 4) != Some(&b"_PR3"[..]) {
        return GateOutcome::Refuse(format!(
            "anchored _PR3 site at table {} offset {:#x} does not hold `_PR3` bytes",
            pr3_ti, pr3_name_off
        ));
    }

    // Optional `_S0W` direct child of the same exact anchor scope.
    let mut s0w: Vec<(usize, usize, usize, usize, String)> = Vec::new(); // table, op, bs, be, path
    for (ti, t) in tables.iter().enumerate() {
        for m in &t.methods {
            if m.name != "_S0W" {
                continue;
            }
            let chain = t.chain_for(m.op_off);
            if chain_exact_anchor(anchors, &chain) {
                s0w.push((ti, m.op_off, m.body_start, m.body_end, path_str(&chain)));
            }
        }
    }
    s0w.sort();
    s0w.dedup();
    if s0w.len() > 1 {
        notes.push(format!(
            "capability gate: {} anchored _S0W sites - leaving _S0W untouched, gating _PR3 only",
            s0w.len()
        ));
        s0w.clear();
    }

    for t in old_targets {
        if t.rule == b'a' || t.rule == b'c' {
            let parent = t
                .parent
                .as_ref()
                .map(|p| format!("@PR {p}"))
                .unwrap_or_default();
            notes.push(format!(
                "SKIP rule-{} {}{}: capability gate preferred (hide anchored _PR3{}; real _OFF/_ON/GC6I stay intact, avoids GCOFF state mismatch/TDR)",
                char::from(t.rule),
                t.name,
                parent,
                if s0w.is_empty() { String::new() } else { String::from(" + _S0W Return(0)") }
            ));
        }
    }

    let mut out = Vec::new();
    out.push(Target {
        rule: b'd',
        table: *pr3_ti,
        name: String::from("_PR3"),
        parent: None,
        pick: 1,
        op_off: *pr3_op,
        body: (*pr3_name_off, *pr3_name_off + 4),
        chain_path: pr3_path.clone(),
        evidence: vec!["_PR3"],
    });
    if let Some((ti, op, bs, be, cp)) = s0w.first() {
        out.push(Target {
            rule: b'e',
            table: *ti,
            name: String::from("_S0W"),
            parent: None,
            pick: 1,
            op_off: *op,
            body: (*bs, *be),
            chain_path: cp.clone(),
            evidence: tables[*ti].body_evidence(*bs, *be),
        });
    }
    GateOutcome::Targets(out)
}

enum GateOutcome {
    NotApplicable,
    AlreadyApplied,
    Targets(Vec<Target>),
    Refuse(String),
}

/// Scan -> strong-anchor gate -> classify -> per-table edits.
/// Pure: does not touch any table bytes.
#[allow(dead_code)] // test-host compatibility wrapper; loader calls plan_auto_with_mode
pub fn plan_auto(tables: &mut [TableScan], gpu_bus: u16) -> AutoPlan {
    plan_auto_with_mode(tables, gpu_bus, PlanMode::Auto)
}

/// Same as [`plan_auto`] with an explicit ablation strategy (used by the
/// tx.ini `acpi_patch = d3|gc6` tiers).
pub fn plan_auto_with_mode(
    tables: &mut [TableScan],
    gpu_bus: u16,
    mode: PlanMode,
) -> AutoPlan {
    let anchors = find_anchors(tables, gpu_bus);
    if !anchors.strong {
        let mut notes = Vec::new();
        if !anchors.weak_names.is_empty() {
            notes.push(format!(
                "weak name-only anchors {:?} - auto refuses weak anchors",
                anchors.weak_names
            ));
        }
        return AutoPlan {
            targets: Vec::new(),
            notes,
            tables: Vec::new(),
            refusal: Some(format!(
                "no strong _ADR anchor for GPU bus {gpu_bus} (weak/no anchor never writes)"
            )),
        };
    }

    let (classified, mut notes) = classify(tables, gpu_bus);
    let targets = match mode {
        PlanMode::D3 => match capability_gate_targets(tables, &anchors, &[], &mut notes, false) {
            GateOutcome::Targets(g) => {
                notes.push(format!(
                    "D3-only tier: {} capability-gate target(s); _OFF/GC6I/POFF methods untouched",
                    g.len()
                ));
                g
            }
            GateOutcome::AlreadyApplied => {
                return AutoPlan {
                    targets: Vec::new(),
                    notes,
                    tables: Vec::new(),
                    refusal: None,
                };
            }
            GateOutcome::Refuse(why) => return refused(Vec::new(), notes, why),
            GateOutcome::NotApplicable => {
                notes.push(String::from(
                    "D3-only tier: no anchored capability gate - zero table writes",
                ));
                Vec::new()
            }
        },
        PlanMode::Gc6 => {
            let mut out = Vec::new();
            let mut skipped = 0usize;
            for t in classified {
                if t.rule == b'c' {
                    out.push(t);
                } else {
                    skipped += 1;
                }
            }
            if skipped > 0 {
                notes.push(format!(
                    "GC6-only tier: skipped {skipped} non-GC6 target(s); _PR3/_S0W/_OFF/rail-cut path untouched"
                ));
            }
            if out.is_empty() {
                notes.push(String::from(
                    "GC6-only tier: no live GC6I target - zero table writes",
                ));
            }
            out
        }
        PlanMode::Auto => {
            let mut classified = classified;
            if classified.is_empty() {
                return AutoPlan {
                    targets: classified,
                    notes,
                    tables: Vec::new(),
                    refusal: None,
                };
            }
            match capability_gate_targets(tables, &anchors, &classified, &mut notes, true) {
                GateOutcome::Targets(g) => classified = g,
                GateOutcome::AlreadyApplied => {
                    return AutoPlan {
                        targets: Vec::new(),
                        notes,
                        tables: Vec::new(),
                        refusal: None,
                    };
                }
                GateOutcome::Refuse(why) => return refused(classified, notes, why),
                GateOutcome::NotApplicable => {}
            }
            classified
        }
    };
    if targets.is_empty() {
        return AutoPlan {
            targets,
            notes,
            tables: Vec::new(),
            refusal: None,
        };
    }
    if targets.len() >= MAX_TARGETS {
        return refused(
            targets,
            notes,
            format!(
                "target count reached MAX_TARGETS ({MAX_TARGETS}) - classify output may be truncated"
            ),
        );
    }
    if targets.len() > pc::MAX_EDITS {
        let n = targets.len();
        return refused(
            targets,
            notes,
            format!("{n} targets exceed MAX_EDITS ({}) - refusing all", pc::MAX_EDITS),
        );
    }

    // Two byte-identical candidate tables are a firmware anomaly: the
    // descriptor tier refuses the ambiguous pin, auto refuses to guess
    // which copy the OS consumes.
    let mut refusal: Option<String> = None;
    'dup: for tgt in &targets {
        let ti = tgt.table;
        if ti >= tables.len() {
            refusal = Some(format!("target table index {ti} out of range"));
            break 'dup;
        }
        for (j, other) in tables.iter().enumerate() {
            if j != ti && other.buf == tables[ti].buf {
                refusal = Some(format!(
                    "table {ti} has a byte-identical candidate table {j} - refusing ambiguous patch"
                ));
                break 'dup;
            }
        }
    }
    if let Some(why) = refusal {
        return refused(targets, notes, why);
    }

    // Synthesize one same-length edit per target: rule-d hides `_PR3`
    // by renaming the NameSeg, every other target gets Return(0)+NoOp.
    let mut per: Vec<Vec<Edit>> = (0..tables.len()).map(|_| Vec::new()).collect();
    'synth: for tgt in &targets {
        let ti = tgt.table;
        let (bs, be) = tgt.body;
        let res = if tgt.rule == b'd' {
            pc::synth_rename_edit(&tables[ti].buf, bs, b"_PR3", b"XPR3")
        } else {
            pc::synth_noop_edit(&tables[ti].buf, bs, be)
        };
        match res {
            Ok(e) => per[ti].push(e),
            Err(e) => {
                let parent = tgt
                    .parent
                    .as_ref()
                    .map(|p| format!(" parent {p}"))
                    .unwrap_or_default();
                refusal = Some(format!(
                    "target rule={} table {ti} method {}{} pick {} body {bs:#x}..{be:#x}: {e:?}",
                    char::from(tgt.rule),
                    tgt.name,
                    parent,
                    tgt.pick
                ));
                break 'synth;
            }
        }
    }
    if let Some(why) = refusal {
        return refused(targets, notes, why);
    }

    // Per-table ordering + overlap refusal (two bodies that overlap
    // cannot both be independently verified by old bytes).
    let mut plans: Vec<AutoTablePlan> = Vec::new();
    for (ti, mut edits) in per.into_iter().enumerate() {
        if edits.is_empty() {
            continue;
        }
        edits.sort_by(|a, b| a.off.cmp(&b.off));
        for pair in edits.windows(2) {
            let a = &pair[0];
            let b = &pair[1];
            if a.off + a.len > b.off {
                return refused(
                    targets,
                    notes,
                    format!(
                        "overlapping target bodies in table {ti}: {:#x}..{:#x} overlaps {:#x}..{:#x}",
                        a.off,
                        a.off + a.len,
                        b.off,
                        b.off + b.len
                    ),
                );
            }
        }
        plans.push(AutoTablePlan { table: ti, edits });
    }

    AutoPlan {
        targets,
        notes,
        tables: plans,
        refusal: None,
    }
}
