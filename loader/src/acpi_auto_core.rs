//! Pure, host-testable core of the descriptor-free `all` tier of the
//! `\tx-acpi-patch.txt` arm: one boot scans the live table set,
//! classifies with the exact scan-tier rules, and turns every live
//! target into a same-length Return(0)+NoOp edit - no descriptor file,
//! no host round trip, no second boot.
//!
//! Safety boundary (constitution §1.1/§1.5/§1.7): the descriptor-free tier has no external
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
use alloc::vec::Vec;

use crate::acpi_patch_core::{self as pc, Edit};
use crate::acpi_scan_core::{classify, find_anchors, TableScan, Target, MAX_TARGETS};

/// Edits planned for one scanned table (index into the `TableScan`
/// slice handed to `plan_auto`).
#[derive(Debug, Clone)]
pub struct AutoTablePlan {
    pub table: usize,
    pub edits: Vec<Edit>,
}

/// Result of the pure descriptor-free plan. `refusal = Some(why)` means
/// ZERO table writes are allowed; `tables` is empty in that case.
#[derive(Debug, Clone)]
pub struct AutoPlan {
    pub targets: Vec<Target>,
    pub notes: Vec<String>,
    pub tables: Vec<AutoTablePlan>,
    pub refusal: Option<String>,
}

/// Strategy selected by the descriptor-free arm:
/// - `All`: all live classify targets (the v2.2.3-acpi.6 behavior);
/// - `D3`: only D3/rail-cut targets (rule-a `_OFF` + rule-b rail-cut
///   helpers), skipping rule-c `GC6I`;
/// - `Gc6`: only the GC6 target (rule-c `GC6I`), skipping rule-a/b
///   D3/rail-cut targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanMode {
    All,
    D3,
    Gc6,
}

/// Patch strategy for the descriptor-free tiers (`all`/`d3`/`gc6`):
/// - `FullNop` (default): whole target method body -> `Return(0)+NoOp`;
/// - `ArmSeg`: L1 call-edge surgery - leave target method bodies intact
///   and replace standalone zero-arg target call sites in selected
///   callers with NoOp. Empty `arm_seg` list = automatic call-graph
///   ambient selection (`_EJ*` explicit-eject reachable methods are
///   preserved); non-empty list = developer-pinned caller NameSegs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchMethod {
    FullNop,
    ArmSeg,
}

const MAX_EXPLICIT_METHODS: usize = 256;

fn refused(targets: Vec<Target>, notes: Vec<String>, why: String) -> AutoPlan {
    AutoPlan {
        targets,
        notes,
        tables: Vec::new(),
        refusal: Some(why),
    }
}

/// Scan -> strong-anchor gate -> classify -> per-table no-op edits.
/// Pure: does not touch any table bytes.
#[allow(dead_code)] // test-host compatibility wrapper; loader calls plan_auto_with_mode
pub fn plan_auto(tables: &mut [TableScan], gpu_bus: u16) -> AutoPlan {
    plan_auto_with_mode(tables, gpu_bus, PlanMode::All)
}

/// Same as [`plan_auto`] with an explicit mode (tx.ini `acpi_patch =
/// all|D3|GC6` tiers). Uses the default `FullNop` patch method.
pub fn plan_auto_with_mode(
    tables: &mut [TableScan],
    gpu_bus: u16,
    mode: PlanMode,
) -> AutoPlan {
    plan_auto_with_method(tables, gpu_bus, mode, PatchMethod::FullNop, &[])
}

/// Same as [`plan_auto_with_mode`] plus the `acpi_patch_method` strategy
/// (`full_nop` default or `arm_seg` call-edge surgery) and optional
/// developer-pinned caller list.
pub fn plan_auto_with_method(
    tables: &mut [TableScan],
    gpu_bus: u16,
    mode: PlanMode,
    method: PatchMethod,
    arm_seg: &[String],
) -> AutoPlan {
    let anchors = find_anchors(tables, gpu_bus);
    if !anchors.strong {
        let mut notes = Vec::new();
        if !anchors.weak_names.is_empty() {
            notes.push(format!(
                "weak name-only anchors {:?} - descriptor-free tier refuses weak anchors",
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
        PlanMode::All => classified,
        PlanMode::D3 => {
            let mut out = Vec::new();
            let mut skipped = 0usize;
            for t in classified {
                if t.rule == b'c' {
                    skipped += 1;
                } else {
                    out.push(t);
                }
            }
            if skipped > 0 {
                notes.push(format!(
                    "D3-only tier: skipped {skipped} GC6 target(s); rule-a/b D3/rail-cut targets only"
                ));
            }
            if out.is_empty() {
                notes.push(String::from(
                    "D3-only tier: no live D3/rail-cut target - zero table writes",
                ));
            }
            out
        }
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
                    "GC6-only tier: skipped {skipped} non-GC6 target(s); rule-c GC6I only"
                ));
            }
            if out.is_empty() {
                notes.push(String::from(
                    "GC6-only tier: no live GC6I target - zero table writes",
                ));
            }
            out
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
    // descriptor tier refuses the ambiguous pin, the descriptor-free tier
    // refuses to guess which copy the OS consumes.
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

    // Synthesize edits: whole-method Return(0)+NoOp (default full_nop) or
    // L1 call-edge NoOp statements (arm_seg).
    let per: Vec<Vec<Edit>> = match method {
        PatchMethod::FullNop => {
            let mut per: Vec<Vec<Edit>> = (0..tables.len()).map(|_| Vec::new()).collect();
            'synth: for tgt in &targets {
                let ti = tgt.table;
                let (bs, be) = tgt.body;
                match pc::synth_noop_edit(&tables[ti].buf, bs, be) {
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
            per
        }
        PatchMethod::ArmSeg => match plan_arm_seg(
            tables,
            &targets,
            arm_seg,
            &anchors.strong_paths,
            &mut notes,
        ) {
            Ok(p) => p,
            Err(why) => return refused(targets, notes, why),
        },
    };
    let total_edits: usize = per.iter().map(Vec::len).sum();
    if total_edits > pc::MAX_EDITS {
        return refused(
            targets,
            notes,
            format!(
                "planned {total_edits} edits exceed MAX_EDITS ({}) - refusing all",
                pc::MAX_EDITS
            ),
        );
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

/// Methods reachable from GPU-anchored explicit eject roots (`_EJ0`..
/// `_EJ9` under the strong `_ADR` anchor) via the AML call graph. arm_seg
/// auto preserves every call edge whose caller is in this set (so
/// `_EJ0 -> PXP._OFF -> POFF` stays factory-intact). Unrelated devices'
/// eject methods (e.g. a dock's `_EJ0`) are excluded by the anchor filter.
fn explicit_reachable_paths(
    tables: &[TableScan],
    anchor_prefixes: &[Vec<String>],
) -> Result<Vec<Vec<String>>, String> {
    let mut defined: Vec<Vec<String>> = Vec::new();
    let mut by_table: Vec<(usize, Vec<Vec<String>>)> = Vec::new();
    for (ti, t) in tables.iter().enumerate() {
        let paths = t.all_method_paths()?;
        for p in &paths {
            if !defined.contains(p) {
                defined.push(p.clone());
            }
        }
        by_table.push((ti, paths));
    }
    let mut queue: Vec<Vec<String>> = Vec::new();
    for p in &defined {
        if let Some(last) = p.last() {
            let b = last.as_bytes();
            if b.len() == 4
                && b[0] == b'_'
                && b[1] == b'E'
                && b[2] == b'J'
                && b[3].is_ascii_digit()
                && p.len() >= 2
                && anchor_prefixes
                    .iter()
                    .any(|a| !a.is_empty() && p[..p.len() - 1].starts_with(a.as_slice()))
                && !queue.contains(p)
            {
                queue.push(p.clone());
            }
        }
    }
    if queue.is_empty() {
        return Err(String::from(
            "arm_seg auto: no GPU-anchored _EJ* explicit-eject method found - cannot distinguish explicit from ambient callers (use full_nop or pin arm_seg:<callers>)",
        ));
    }
    let mut reachable: Vec<Vec<String>> = Vec::new();
    let mut qi = 0usize;
    while qi < queue.len() {
        let path = queue[qi].clone();
        qi += 1;
        if reachable.contains(&path) {
            continue;
        }
        if reachable.len() >= MAX_EXPLICIT_METHODS {
            return Err(format!(
                "arm_seg auto: explicit call graph exceeded cap ({MAX_EXPLICIT_METHODS} methods)"
            ));
        }
        reachable.push(path.clone());
        for (ti, paths) in &by_table {
            if !paths.iter().any(|p| p == &path) {
                continue;
            }
            if let Some(scan) = tables[*ti].method_call_scan_by_path(&path)? {
                for edge in scan.edges {
                    if defined.contains(&edge)
                        && !reachable.contains(&edge)
                        && !queue.contains(&edge)
                    {
                        if queue.len() >= MAX_EXPLICIT_METHODS * 2 {
                            return Err(format!(
                                "arm_seg auto: explicit worklist exceeded cap ({} methods)",
                                MAX_EXPLICIT_METHODS * 2
                            ));
                        }
                        queue.push(edge);
                    }
                }
            }
        }
    }
    Ok(reachable)
}

/// Build L1 call-edge edits for every selected target. Fails closed if a
/// target has no patchable call site after filtering (zero writes).
fn plan_arm_seg(
    tables: &[TableScan],
    targets: &[Target],
    arm_seg: &[String],
    anchor_prefixes: &[Vec<String>],
    notes: &mut Vec<String>,
) -> Result<Vec<Vec<Edit>>, String> {
    let explicit = if arm_seg.is_empty() {
        let ex = explicit_reachable_paths(tables, anchor_prefixes)?;
        notes.push(format!(
            "arm_seg auto call-graph: {} explicit _EJ* reachable method(s) preserved",
            ex.len()
        ));
        ex
    } else {
        notes.push(format!(
            "arm_seg explicit caller list: {arm_seg:?} (auto call-graph disabled)"
        ));
        Vec::new()
    };

    let mut per: Vec<Vec<Edit>> = (0..tables.len()).map(|_| Vec::new()).collect();
    for tgt in targets {
        if tgt.table >= tables.len() {
            return Err(format!("arm_seg target table {} out of range", tgt.table));
        }
        let target_path = tables[tgt.table]
            .method_path_at(tgt.op_off)
            .map_err(|e| format!("arm_seg target {}: {e}", tgt.name))?;
        let target_disp = target_path.join(".");

        let mut sites: Vec<(usize, crate::acpi_scan_core::MethodCallSite)> = Vec::new();
        let mut skipped_explicit = 0usize;
        let mut skipped_list = 0usize;
        for (ti, t) in tables.iter().enumerate() {
            let found = t.call_sites_to_path(&target_path).map_err(|e| {
                format!("arm_seg target {} (\\{target_disp}) table {ti}: {e}", tgt.name)
            })?;
            for s in found {
                if !arm_seg.is_empty() {
                    if arm_seg.iter().any(|x| x == &s.caller_name) {
                        sites.push((ti, s));
                    } else {
                        skipped_list += 1;
                    }
                } else if explicit.iter().any(|p| p == &s.caller_path) {
                    skipped_explicit += 1;
                } else {
                    sites.push((ti, s));
                }
            }
        }
        sites.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.call.start.cmp(&b.1.call.start))
                .then(a.1.call.end.cmp(&b.1.call.end))
        });
        sites.dedup_by(|a, b| {
            a.0 == b.0 && a.1.call.start == b.1.call.start && a.1.call.end == b.1.call.end
        });
        if sites.is_empty() {
            return Err(format!(
                "arm_seg target {} (table {} path \\{}) has no patchable call site ({skipped_explicit} explicit preserved, {skipped_list} non-listed skipped) - refusing all zero writes (use full_nop baseline)",
                tgt.name, tgt.table, target_disp
            ));
        }
        for (ti, s) in &sites {
            let edit = pc::synth_call_noop_edit(&tables[*ti].buf, s.call.start, s.call.end)
                .map_err(|e| {
                    format!(
                        "arm_seg target {} call {}() in {} table {ti} @{:#x}..{:#x}: {e:?}",
                        tgt.name,
                        s.call.callee,
                        s.caller_path.join("."),
                        s.call.start,
                        s.call.end
                    )
                })?;
            per[*ti].push(edit);
        }
        notes.push(format!(
            "arm_seg target {} (path \\{}): {} call edge(s) patchable, {} explicit preserved, {} non-listed skipped",
            tgt.name,
            target_disp,
            sites.len(),
            skipped_explicit,
            skipped_list
        ));
    }
    Ok(per)
}
