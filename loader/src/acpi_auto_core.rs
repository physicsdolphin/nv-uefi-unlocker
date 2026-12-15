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
/// all|D3|GC6` tiers).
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

    // Synthesize one same-length Return(0)+NoOp edit per target.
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
