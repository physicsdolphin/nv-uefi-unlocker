//! `\tx-acpi-patch.txt` (content arm) - the FOUR-TIER gate:
//!
//! - no file: arm inert;
//! - `mode scan`: READ-ONLY tier - classify the live (runtime-selected)
//!   table set with the GPU-BDF anchor and write `\acpi-scan.txt` (a
//!   report the host tool turns into a v2 descriptor mechanically). No
//!   table writes, no GPU writes;
//! - `mode patch` / absent mode: WRITE tier - pinned in-memory ACPI
//!   table patches applied AFTER the confirm gate and BEFORE the OS
//!   chain; the OS consumes the patched tables (acpi.sys walks the EFI
//!   configuration table's RSDP; nothing re-reads flash). Two edit
//!   forms: byte-offset edits (original) and v2 locator edits
//!   (`edit method NAME [parent PR] [pick N]` - the loader resolves the
//!   method body with the same structural rules as the scan tier);
//! - `mode all` (or tx.ini `acpi_patch = all` without a descriptor):
//!   descriptor-free WRITE tier - same-boot scan + classify + no-op
//!   patch of all live targets (the v2.2.3-acpi.6 baseline; the old
//!   `auto` tier name was removed in v2.2.3-acpi.9), strong `_ADR`
//!   anchor only, every edit verified against live bytes before
//!   writing, read-back verified and rolled back on failure. No table
//!   hash pin (the machine is new); the scan-tier report/log lines are
//!   still emitted so the boot log is the audit record.
//! - `mode d3` / `mode gc6` (or tx.ini `acpi_patch = D3|GC6`): the same
//!   descriptor-free write engine restricted to one ablation path:
//!   `d3` = rule-a/b D3/rail-cut targets only (`_OFF`/rail-cut helpers),
//!   `gc6` = rule-c `GC6I` only (D3/rail-cut/`_OFF` path untouched).
//!
//! Not a persistent firmware change: tables rebuild from flash every
//! boot - volatile, replay-per-boot, the opposite of gsetupmod's
//! persistent setup-variable write.
//!
//! Discipline (constitution §1.1/§1.5/§1.7):
//! - WRITE tiers only run post-CONFIRM (main.rs calls it from the
//!   confirmed branch); scan tier is read-only but still gated by the
//!   marker file itself;
//! - the descriptor pins each target table by full-table SHA-256 and
//!   every offset edit by its old bytes; locator edits are pinned by the
//!   table hash alone plus the structural locator (fail-closed on
//!   ambiguity); any mismatch refuses before writing; the descriptor-free
//!   tier refuses weak/no anchor, caps, duplicates and invalid bodies
//!   before writing;
//! - success is the read-back: new bytes in place, signature intact,
//!   whole-table checksum zero; a failed read-back is rolled back
//!   (descriptor-free: every table touched in the boot) and logged as
//!   FAIL.
//!
//! Design + corpus validation: docs/acpi-autoscan-study.md (#331 hybrid
//! D3 relock research).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use log::info;

use alloc::string::ToString as _;
use uefi::proto::media::file::File as _;

use crate::acpi_dump::{
    checksum, find_rsdp, parse_rsdp_strict, read_u32, read_u64, validate_facp,
    validate_table_tree, AcpiMemMap, FacpInfo,
};
use crate::acpi_patch_core::{self as pc, ArmMode};
#[cfg(feature = "tx")]
use crate::acpi_patch_core::{Desc, Edit, EditSpec, PatchError};
#[cfg(feature = "tx")]
use uefi::boot::{allocate_pages, free_pages, AllocateType};
#[cfg(feature = "tx")]
use uefi::mem::memory_map::MemoryType;
use crate::acpi_scan_core::{classify_checked_buses, ScanError, TableScan};
use crate::pci::FoundGpu;

/// Mirrors acpi_dump's caps; candidates are collected into a Vec after a
/// fixed-cap tree walk.
const MAX_TABLES: usize = 256;
const MAX_TABLE: usize = 16 * 1024 * 1024;

struct Candidate {
    ptr: *mut u8,
    len: usize,
    /// Q64: Some(reason) = candidate kept as a report placeholder only;
    /// never sliced, scanned or patched.
    refused: Option<&'static str>,
    /// Table signature (best-effort; "????" for an unreadable tree node).
    sig: [u8; 4],
    /// Address of the XSDT/RSDT entry that points at this candidate, or
    /// None for the FACP DSDT fallback / malformed placeholders. L2 guard
    /// host-table redirection uses this to repoint one SSDT entry.
    #[allow(dead_code)] // read-only builds carry no XSDT repoint path
    tree_entry: Option<usize>,
}

/// ACPI table-of-tables metadata validated by collect_candidates.
#[cfg(feature = "tx")]
#[derive(Clone, Copy)]
struct AcpiTreeInfo {
    ptr: *mut u8,
    width: usize,
    len: usize,
}

/// Q94A: candidate walk result including tree-level truncation (a partial
/// table set must be visible to the scan report and refused by auto writes).
struct CandidateWalk {
    cands: Vec<Candidate>,
    tree_truncated: bool,
    #[cfg(feature = "tx")]
    tree: Option<AcpiTreeInfo>,
}

/// Per-candidate scan metadata, in candidate (TABLE report) order.
struct CandInfo {
    len: usize,
    sha_hex: String,
    /// index into `ScanSet::scans`, or None when TableScan refused it
    scan: Option<usize>,
    /// Q64 refusal reason for placeholder rows.
    refused: Option<&'static str>,
    /// Signature for refused TABLE placeholder rows.
    sig: [u8; 4],
}

/// Shared scan result: `scans` indexes the successfully parsed tables,
/// `scan_cand` maps each scan index back to the candidate index (the
/// report/TABLE order), `cands` keeps every candidate's metadata.
struct ScanSet {
    scans: Vec<TableScan>,
    scan_cand: Vec<usize>,
    cands: Vec<CandInfo>,
    degraded: usize,
}

fn scan_refusal_reason(e: ScanError) -> &'static str {
    match e {
        ScanError::Degrade(s) => s,
        ScanError::Ambiguous => "ambiguous or out-of-range locator match",
        ScanError::NotFound => "locator target not found",
        ScanError::Caps => "scanner cap reached",
        ScanError::Call(s) => s,
    }
}

fn build_scan_set(cands: &[Candidate]) -> ScanSet {
    let mut scans = Vec::new();
    let mut scan_cand = Vec::new();
    let mut infos = Vec::new();
    let mut degraded = 0usize;
    for (ci, c) in cands.iter().enumerate() {
        if let Some(reason) = c.refused {
            infos.push(CandInfo {
                len: c.len,
                sha_hex: String::from("SCAN-REFUSED"),
                scan: None,
                refused: Some(reason),
                sig: c.sig,
            });
            continue;
        }
        let bytes = unsafe { tbl_slice(c.ptr, c.len) };
        match TableScan::new(bytes.to_vec()) {
            Ok(t) => {
                if t.degraded {
                    degraded += 1;
                }
                let h = pc::sha256_of(bytes);
                let hex: String = h.iter().fold(String::new(), |a, b| format!("{a}{b:02x}"));
                let si = scans.len();
                scans.push(t);
                scan_cand.push(ci);
                infos.push(CandInfo {
                    len: c.len,
                    sha_hex: hex,
                    scan: Some(si),
                    refused: None,
                    sig: c.sig,
                });
            }
            Err(e) => infos.push(CandInfo {
                len: c.len,
                sha_hex: String::from("SCAN-REFUSED"),
                scan: None,
                refused: Some(scan_refusal_reason(e)),
                sig: c.sig,
            }),
        }
    }
    ScanSet {
        scans,
        scan_cand,
        cands: infos,
        degraded,
    }
}

#[cfg(feature = "tx")]
fn hash_hex(h: &[u8; 32]) -> String {
    h.iter().fold(String::new(), |a, b| format!("{a}{b:02x}"))
}

fn sanitized_trimmed_tid(raw: &[u8]) -> (String, bool) {
    let mut end = raw.len();
    while end > 0 && matches!(raw[end - 1], 0 | b' ') {
        end -= 1;
    }
    crate::acpi_patch_core::sanitize_meta_ascii(&raw[..end])
}

fn sanitized_table_ident(t: &TableScan) -> (String, bool) {
    let (sig, sig_changed) = crate::acpi_patch_core::sanitize_meta_ascii(&t.buf[..4]);
    let (tid, tid_changed) = sanitized_trimmed_tid(&t.buf[16..24]);
    (format!("{sig}/{tid}"), sig_changed || tid_changed)
}

#[cfg(feature = "tx")]
fn table_ident(t: &TableScan) -> String {
    sanitized_table_ident(t).0
}

/// Entry point from main.rs (confirmed branch only). Absent descriptor
/// file AND no tx.ini `acpi_patch` key = silent return - the arm is
/// inert. The ini key gates the file semantically at this site:
/// - `scan` + no file: the scan tier runs (a scan needs no content);
/// - `patch` + no file: refused (the write tier demands its descriptor);
/// - key tier vs file `mode` line disagreement: refused, zero writes.
pub fn run_if_descriptor(gpus: &[FoundGpu], write_blocked: bool) {
    let ini_tier = crate::config::acpi_patch_tier();
    let buf = crate::config::content(crate::config::ContentArm::AcpiPatch);
    let (mode, descs) = match (ini_tier, buf) {
        (None, None) => return,
        (Some(tier), None) => {
            if tier == ArmMode::Patch {
                info!("ACPI-PATCH: INI-REFUSED: tx.ini acpi_patch = patch needs \\tx-acpi-patch.txt (descriptor) - no file on this volume, arm skipped");
                return;
            }
            (tier, Vec::new())
        }
        (None, Some(buf)) => match pc::parse_full(&buf) {
            Ok(x) => x,
            Err(e) => {
                info!("ACPI-PATCH: descriptor REFUSED ({e:?}) - no table touched");
                return;
            }
        },
        (Some(tier), Some(buf)) => match pc::parse_full(&buf) {
            Ok((file_mode, descs)) => {
                if file_mode != tier {
                    info!("ACPI-PATCH: INI-REFUSED: tx.ini acpi_patch tier {:?} vs file mode line {:?} disagree - arm skipped, no table touched", tier, file_mode);
                    return;
                }
                (file_mode, descs)
            }
            Err(e) => {
                info!("ACPI-PATCH: descriptor REFUSED ({e:?}) - no table touched");
                return;
            }
        },
    };
    if !matches!(mode, ArmMode::Scan) {
        #[cfg(not(feature = "tx"))]
        {
            let _ = (descs, write_blocked);
            info!("ACPI-PATCH: REFUSED - write tiers (patch/all/d3/gc6) require a tx build; this read-only binary supports scan only - no table touched");
            return;
        }
        #[cfg(feature = "tx")]
        if write_blocked {
            info!("ACPI-PATCH: REFUSED - write tier blocked by dry_run/agitate/identity refusal - no table touched");
            return;
        }
    }
    #[cfg(feature = "tx")]
    let (patch_method, arm_seg) = crate::config::acpi_patch_method();
    match mode {
        ArmMode::Scan => run_scan(gpus),
        #[cfg(feature = "tx")]
        ArmMode::Patch => run_patch(descs),
        #[cfg(feature = "tx")]
        ArmMode::All => run_auto(
            gpus,
            crate::acpi_auto_core::PlanMode::All,
            patch_method,
            &arm_seg,
        ),
        #[cfg(feature = "tx")]
        ArmMode::D3 => run_auto(
            gpus,
            crate::acpi_auto_core::PlanMode::D3,
            patch_method,
            &arm_seg,
        ),
        #[cfg(feature = "tx")]
        ArmMode::Gc6 => run_auto(
            gpus,
            crate::acpi_auto_core::PlanMode::Gc6,
            patch_method,
            &arm_seg,
        ),
        #[cfg(not(feature = "tx"))]
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// READ-ONLY tier (mode scan)
// ---------------------------------------------------------------------------

fn run_scan(gpus: &[FoundGpu]) {
    info!("ACPI-SCAN: READ-ONLY tier armed (\\tx-acpi-patch.txt mode scan and/or tx.ini acpi_patch = scan): dump raw DSDT/SSDT to \\acpi\\, classify the live table set, write \\acpi-scan.txt (zero writes to tables or GPU)");
    // Merged acpi-dump behavior: every scan run also dumps the raw AML
    // tables + keyword index to \acpi\ for offline iasl analysis.
    crate::acpi_dump::dump_tables();
    let mut gpu_buses: Vec<u16> = Vec::new();
    let gpu_note = if gpus.is_empty() {
        String::from("none enumerated - anchor classification skipped (no bus-0 _ADR fallback)")
    } else {
        let mut parts: Vec<String> = Vec::new();
        for g in gpus {
            parts.push(format!(
                "{}:{:02x}:{:02x}.{} 10de:{:04x}",
                g.seg, g.bus, g.dev, g.fun, g.device_id
            ));
            let bus = g.bus as u16;
            if !gpu_buses.contains(&bus) {
                gpu_buses.push(bus);
            }
        }
        parts.join("; ")
    };

    let Some(walk) = collect_candidates() else {
        info!("ACPI-SCAN: no valid RSDP/table tree - nothing to scan");
        return;
    };
    let CandidateWalk {
        cands,
        tree_truncated,
        ..
    } = walk;
    if !crate::ultrafast() {
        info!("ACPI-SCAN: {} candidate DSDT/SSDT table(s) walked", cands.len());
    }

    let mut ss = build_scan_set(&cands);
    if ss.degraded > 0 && !crate::ultrafast() {
        // Strict walk hit an unresolvable region (conditional-body
        // predicates are the usual case on Insyde tables) and the lenient
        // tail resync covered the rest - anchor data lives in the DSDT's
        // tail on these platforms, so this is informational, not an error.
        info!(
            "ACPI-SCAN: {}/{} table(s) degraded - lenient tail resync used (conditional-body regions)",
            ss.degraded,
            cands.len()
        );
    }

    let (targets, mut notes) = if gpu_buses.is_empty() {
        // No GPU: do NOT pass gpu_bus = 0 into anchoring - any _ADR==0
        // device would otherwise satisfy the strong anchor.
        let mut n = Vec::new();
        n.push(String::from(
            "no NVIDIA GPU enumerated - anchor classification skipped (no bus-0 _ADR fallback)",
        ));
        (Vec::new(), n)
    } else {
        let cls = classify_checked_buses(&mut ss.scans, &gpu_buses);
        if let Some(w) = cls.notes.iter().find(|n| n.contains("MAX_ANCHORS")) {
            info!("ACPI-SCAN: {w}");
        }
        if cls.truncated {
            info!(
                "ACPI-SCAN: WARNING: classification truncated (MAX_METHODS/MAX_TARGETS cap reached) - report is incomplete and write tiers refuse truncated plans"
            );
        }
        (cls.targets, cls.notes)
    };
    let refused_cands = ss.cands.iter().filter(|c| c.scan.is_none()).count();
    if refused_cands > 0 {
        let msg = format!(
            "WARNING: {refused_cands} candidate table(s) refused/skipped by scanner (SCAN-REFUSED) - classification may be incomplete"
        );
        info!("ACPI-SCAN: {msg}");
        notes.push(msg);
        for (ci, info) in ss.cands.iter().enumerate() {
            if info.scan.is_none() {
                let why = info.refused.unwrap_or("scan refused");
                let m = format!(
                    "candidate table {ci} refused: {why} (len={})",
                    info.len
                );
                info!("ACPI-SCAN: WARNING: {m}");
                notes.push(m);
            }
        }
    }
    if tree_truncated {
        let msg = format!(
            "candidate table tree truncated at MAX_TABLES ({MAX_TABLES}) - later tables omitted; classification incomplete, targeting refused"
        );
        info!("ACPI-SCAN: WARNING: {msg}");
        notes.push(msg);
    }
    info!(
        "ACPI-SCAN: {} target(s) proposed, {} note(s)",
        targets.len(),
        notes.len()
    );

    // S0 warning arm (read-only): build the GPU-anchored explicit `_EJ*`
    // call graph, classify every target caller as explicit vs ambient,
    // and report whether the explicit path crosses each rail-cut target.
    // Crossing targets are flagged WARN (hot-switch to iGPU may fail
    // under the default full_nop baseline); bypass is reported explicitly.
    let anchors = if gpu_buses.is_empty() {
        crate::acpi_scan_core::Anchors {
            strong_paths: Vec::new(),
            weak_names: Vec::new(),
            strong: false,
            warning: None,
        }
    } else {
        crate::acpi_scan_core::find_anchors_buses(&ss.scans, &gpu_buses)
    };
    let mut explicit_unavailable: Option<String> = None;
    let graph = if anchors.strong {
        match crate::acpi_auto_core::explicit_graph(&ss.scans, &anchors.strong_paths) {
            Ok(g) => g,
            Err(e) => {
                notes.push(format!(
                    "HOTSWITCH warning arm: explicit call-graph unavailable: {e}"
                ));
                explicit_unavailable = Some(e);
                crate::acpi_auto_core::ExplicitGraph::default()
            }
        }
    } else {
        crate::acpi_auto_core::ExplicitGraph::default()
    };
    let mut target_paths: Vec<Vec<String>> = Vec::new();
    let mut caller_lines: Vec<String> = Vec::new();
    let mut extra_warn_lines: Vec<String> = Vec::new();
    for t in &targets {
        match ss.scans[t.table].method_path_at(t.op_off) {
            Ok(path) => {
                let tdisp = path.join(".");
                match crate::acpi_auto_core::target_callers(&ss.scans, &path, &graph.reachable) {
                    Ok(callers) => {
                        for (caller, is_explicit) in callers {
                            caller_lines.push(format!(
                                "CALLER target \\{tdisp} caller \\{} class={}",
                                caller.join("."),
                                if is_explicit { "explicit" } else { "ambient" }
                            ));
                        }
                    }
                    Err(e) => notes.push(format!(
                        "HOTSWITCH warning arm: caller classification unavailable for {}: {e}",
                        t.name
                    )),
                }
                // Expression/argument calls are invisible to standalone
                // call-site patching: report them explicitly and WARN when
                // an ambient expression call reaches a rail-cut target.
                match crate::acpi_auto_core::target_expression_sites(&ss.scans, &path) {
                    Ok(sites) => {
                        for (caller, start, end) in sites {
                            let is_explicit =
                                graph.reachable.iter().any(|p| p == &caller);
                            caller_lines.push(format!(
                                "EXPR CALL target \\{tdisp} caller \\{} explicit={} @{:#x}..{:#x}",
                                caller.join("."),
                                if is_explicit { "true" } else { "false" },
                                start,
                                end
                            ));
                            if !is_explicit {
                                extra_warn_lines.push(format!(
                                    "WARN EXPRESSION CALL: ambient expression/argument call to \\{tdisp} in \\{} @{start:#x}..{end:#x} cannot be removed by arm_seg call-edge NoOp - use full_nop or component surgery",
                                    caller.join(".")
                                ));
                            }
                        }
                    }
                    Err(e) => notes.push(format!(
                        "HOTSWITCH warning arm: expression-call scan unavailable for {}: {e}",
                        t.name
                    )),
                }
                if let Some(w) =
                    crate::acpi_auto_core::implicit_entry_warning(t.rule, &t.name, &path)
                {
                    notes.push(w.clone());
                    extra_warn_lines.push(format!("WARN {w}"));
                }
                target_paths.push(path);
            }
            Err(e) => notes.push(format!(
                "HOTSWITCH warning arm: target {} path unavailable: {e}",
                t.name
            )),
        }
    }
    let explicit_lines = if let Some(e) = &explicit_unavailable {
        let mut lines = Vec::new();
        lines.push(format!(
            "WARN {}",
            crate::acpi_auto_core::explicit_unavailable_warning(e)
        ));
        lines.push(format!(
            "EXPLICIT RESULT: BLOCKED - explicit call-graph unavailable: {e}"
        ));
        lines
    } else {
        crate::acpi_auto_core::explicit_report_lines(&graph, &target_paths)
    };
    for line in explicit_lines.iter().chain(extra_warn_lines.iter()) {
        if let Some(w) = line.strip_prefix("WARN ") {
            info!("ACPI-SCAN: WARNING: {w}");
        }
    }
    // Table hashes into the LOG too: the log is the evidence record, and
    // the vvfat/QEMU writeback of the report file is unreliable. Ultrafast
    // keeps the report file + a compact one-line hash summary and drops the
    // per-table flood.
    let mut meta_warned = false;
    if crate::ultrafast() {
        let mut summary = String::from("ACPI-SCAN: hash summary");
        if ss.scans.is_empty() {
            summary.push_str(" none");
        }
        for (i, t) in ss.scans.iter().enumerate() {
            let h = crate::acpi_patch_core::sha256_of(&t.buf);
            let hex: String = h.iter().fold(String::new(), |a, b| format!("{a}{b:02x}"));
            let (ident, changed) = sanitized_table_ident(t);
            if changed && !meta_warned {
                info!("ACPI-SCAN: WARNING: table metadata contains non-printable bytes - sanitized in log/report");
                meta_warned = true;
            }
            summary.push_str(&format!(
                " T[{i}] {ident} sha256 {hex} len={}",
                t.buf.len()
            ));
        }
        info!("{summary}");
    } else {
        for (i, t) in ss.scans.iter().enumerate() {
            let h = crate::acpi_patch_core::sha256_of(&t.buf);
            let hex: String = h.iter().fold(String::new(), |a, b| format!("{a}{b:02x}"));
            let (sig, sig_changed) =
                crate::acpi_patch_core::sanitize_meta_ascii(&t.buf[..4]);
            let (tid, tid_changed) = sanitized_trimmed_tid(&t.buf[16..24]);
            if (sig_changed || tid_changed) && !meta_warned {
                info!("ACPI-SCAN: WARNING: table metadata contains non-printable bytes - sanitized in log/report");
                meta_warned = true;
            }
            info!("ACPI-SCAN: TABLE[{i}] {sig} {tid} sha256 {hex} len={}", t.buf.len());
        }
    }

    // Report: machine-parseable; the host tool turns CAND lines into a
    // v2 descriptor with --from-scan.
    let mut rep = String::new();
    rep.push_str("# ACPI-SCAN read-only report (scan tier; volatile, replay-per-boot)\n");
    rep.push_str(&format!("# gpu {gpu_note}\n"));
    rep.push_str(&format!("# tables {} scanned\n", cands.len()));
    for info in &ss.cands {
        let (sig, tid) = match info.scan.and_then(|si| ss.scans.get(si)) {
            Some(t) => {
                let (sig, sig_changed) =
                    crate::acpi_patch_core::sanitize_meta_ascii(&t.buf[..4]);
                let (tid, tid_changed) = sanitized_trimmed_tid(&t.buf[16..24]);
                if (sig_changed || tid_changed) && !meta_warned {
                    info!("ACPI-SCAN: WARNING: table metadata contains non-printable bytes - sanitized in log/report");
                    meta_warned = true;
                }
                (sig, tid)
            }
            None => {
                let (sig_s, changed) =
                    crate::acpi_patch_core::sanitize_meta_ascii(&info.sig);
                if changed && !meta_warned {
                    info!("ACPI-SCAN: WARNING: table metadata contains non-printable bytes - sanitized in log/report");
                    meta_warned = true;
                }
                let sig = if info.sig.iter().all(|b| b.is_ascii_graphic()) {
                    sig_s
                } else {
                    String::from("????")
                };
                (sig, String::new())
            }
        };
        rep.push_str(&format!("TABLE {sig} {tid} sha256 {} len={}\n", info.sha_hex, info.len));
    }
    for t in &targets {
        let parent = t
            .parent
            .as_ref()
            .map(|p| format!(" parent {p}"))
            .unwrap_or_default();
        let ev = t
            .evidence
            .iter()
            .fold(String::new(), |a, b| format!("{a}{b},"));
        let ev = ev.trim_end_matches(',').to_string();
        // `table N` indexes the TABLE lines (candidate order, including
        // any SCAN-REFUSED placeholder), so map the scan index back
        // through scan_cand. In the normal all-scanned case it equals
        // the scan index, keeping every existing report byte-identical.
        let table_idx = ss.scan_cand.get(t.table).copied().unwrap_or(t.table);
        rep.push_str(&format!(
            "CAND rule={} table {} method {}{} pick {} body {:#x}..{:#x} path {} ev={}\n",
            char::from(t.rule),
            table_idx,
            t.name,
            parent,
            t.pick,
            t.body.0,
            t.body.1,
            t.chain_path,
            ev
        ));
    }
    for line in &caller_lines {
        rep.push_str(&format!("{line}\n"));
    }
    for line in &explicit_lines {
        rep.push_str(&format!("{line}\n"));
    }
    for line in &extra_warn_lines {
        rep.push_str(&format!("{line}\n"));
    }
    for n in &notes {
        rep.push_str(&format!("NOTE {n}\n"));
    }
    // Q97A: explicit final trailer so the host can detect truncated copies.
    rep.push_str(&format!(
        "# END tables {} cands {}\n",
        cands.len(),
        targets.len()
    ));
    // Persistence ladder, most durable first: (1) the report LINES go
    // into loader.log (flush_lines + preserve_log make it the evidence
    // record - boot-1's report file did not survive the stick round-trip
    // but the log did); (2) the root copy; (3) a second copy inside
    // \acpi\ when the operator pre-created it (skip silently otherwise -
    // vvfat chokes on GUEST-created subdirs, pre-created ones are fine).
    if crate::ultrafast() {
        info!("ACPI-SCAN: report {} line(s) omitted from ultrafast log (report file still written)", rep.lines().count());
    } else {
        for line in rep.lines() {
            info!("ACPI-SCAN: REPORT {line}");
        }
    }
    let Ok(mut fs) = uefi::boot::get_image_file_system(uefi::boot::image_handle()) else {
        info!("ACPI-SCAN: report file copies skipped (boot volume unavailable) - report lines are in the log");
        return;
    };
    let Ok(mut root) = fs.open_volume() else {
        info!("ACPI-SCAN: report file copies skipped (open_volume failed) - report lines are in the log");
        return;
    };
    let name = uefi::cstr16!("acpi-scan.txt");
    let bytes = rep.as_bytes();
    // CreateReadWrite never truncates, so stale reports must be zeroed
    // first via SetInfo(size=0), then the written FileInfo size is read
    // back and must equal bytes.len(). Apply to BOTH report paths: a
    // shorter second boot must not leave stale tail bytes in either
    // \acpi-scan.txt or \acpi\scan.txt. Normal path never deletes
    // (vvfat is delete-hostile); when truncation or size verification
    // fails, Q49-B deletes the stale file and retries the write once.
    if crate::file_verified::write_verified(&mut root, name, bytes, "ACPI-SCAN").is_ok() {
        info!(
            "ACPI-SCAN: report written, \\acpi-scan.txt ({} bytes) - send it back for the v2 descriptor",
            bytes.len()
        );
    }
    // second copy in a pre-created \acpi\ dir (best effort)
    let dir = uefi::cstr16!("acpi");
    let copy = uefi::cstr16!("acpi\\scan.txt");
    if let Ok(h) = root.open(dir, uefi::proto::media::file::FileMode::Read, uefi::proto::media::file::FileAttribute::empty()) {
        let _ = h; // dir handle merely proves the directory exists
        if crate::file_verified::write_verified(&mut root, copy, bytes, "ACPI-SCAN").is_ok() {
            info!("ACPI-SCAN: report copy written, \\acpi\\scan.txt");
        }
    } else {
        info!("ACPI-SCAN: report copy skipped (\\acpi directory unavailable)");
    }
    if !crate::ultrafast() {
        for t in &targets {
            info!(
                "ACPI-SCAN: CAND rule={} {}{} pick {} body {:#x}..{:#x} ev={}",
                char::from(t.rule),
                t.name,
                t.parent
                    .as_ref()
                    .map(|p| format!("@PR {p}"))
                    .unwrap_or_default(),
                t.pick,
                t.body.0,
                t.body.1,
                t.evidence.iter().fold(String::new(), |a, b| format!("{a}{b},"))
            );
        }
    }
}

// ---------------------------------------------------------------------------
// descriptor-free WRITE tier (mode all / D3 / GC6 and tx.ini all / D3 / GC6)
// ---------------------------------------------------------------------------

/// Same-boot scan -> classify -> no-op patch. No descriptor file and no
/// table hash pin (the machine is new); the safety boundary is the
/// strong `_ADR` anchor gate + auto_core caps + verify-all-before-write
/// + read-back + rollback of every table touched in this boot.
#[cfg(feature = "tx")]
fn run_auto(
    gpus: &[FoundGpu],
    plan_mode: crate::acpi_auto_core::PlanMode,
    patch_method: crate::acpi_auto_core::PatchMethod,
    arm_seg: &[String],
) {
    let mode_note = match plan_mode {
        crate::acpi_auto_core::PlanMode::All => {
            "tx.ini acpi_patch = all / mode all: all live classify targets"
        }
        crate::acpi_auto_core::PlanMode::D3 => {
            "tx.ini acpi_patch = D3 / mode d3: D3-only ablation (rule-a/b _OFF/rail-cut targets; GC6I untouched)"
        }
        crate::acpi_auto_core::PlanMode::Gc6 => {
            "tx.ini acpi_patch = GC6 / mode gc6: GC6-only ablation (rule-c GC6I; D3/_OFF/rail-cut untouched)"
        }
    };
    let method_note = match patch_method {
        crate::acpi_auto_core::PatchMethod::FullNop => {
            String::from("method full_nop (whole target method Return(0)+NoOp)")
        }
        crate::acpi_auto_core::PatchMethod::ArmSeg => {
            if arm_seg.is_empty() {
                String::from("method arm_seg (auto call-graph ambient call-edge NoOp; _EJ* explicit path preserved)")
            } else {
                format!(
                    "method arm_seg (explicit caller list {:?}; target call-edge NoOp)",
                    arm_seg
                )
            }
        }
        crate::acpi_auto_core::PatchMethod::Guard => {
            String::from("method guard (L2 public target body Return(0)+NoOp; _PR0.._PR3/_ON factory-intact; explicit _EJ* roots redirected to private copies of target/intermediate path methods)")
        }
    };
    info!("ACPI-AUTO: tier armed ({mode_note}; {method_note}): descriptor-free same-boot scan + classify + patch (volatile, replay-per-boot)");
    if gpus.is_empty() {
        info!("ACPI-AUTO: REFUSED: no NVIDIA GPU enumerated - no BDF anchor, zero table writes");
        return;
    }
    let mut gpu_buses: Vec<u16> = Vec::new();
    for g in gpus {
        let bus = g.bus as u16;
        if !gpu_buses.contains(&bus) {
            gpu_buses.push(bus);
        }
    }
    info!(
        "ACPI-AUTO: GPU bus anchor(s) {gpu_buses:?} from {} enumerated NVIDIA GPU(s)",
        gpus.len()
    );
    let Some(walk) = collect_candidates() else {
        info!("ACPI-AUTO: no valid RSDP/table tree - nothing to patch");
        return;
    };
    let CandidateWalk {
        cands,
        tree_truncated,
        tree,
    } = walk;
    if !crate::ultrafast() {
        info!("ACPI-AUTO: {} candidate DSDT/SSDT table(s) walked", cands.len());
    }
    if tree_truncated {
        info!(
            "ACPI-AUTO: REFUSED: candidate table tree truncated at MAX_TABLES ({MAX_TABLES}) - classification incomplete, zero table writes"
        );
        return;
    }

    let mut ss = build_scan_set(&cands);
    if ss.degraded > 0 && !crate::ultrafast() {
        info!(
            "ACPI-AUTO: {}/{} table(s) degraded - lenient tail resync used (conditional-body regions)",
            ss.degraded,
            cands.len()
        );
    }
    let refused_cands = ss.cands.iter().filter(|c| c.scan.is_none()).count();
    if refused_cands > 0 {
        info!(
            "ACPI-AUTO: REFUSED: {refused_cands} candidate table(s) refused/skipped by scanner (SCAN-REFUSED) - classification incomplete, zero table writes"
        );
        for (ci, info) in ss.cands.iter().enumerate() {
            if info.scan.is_none() {
                info!(
                    "ACPI-AUTO: REFUSED candidate table {ci}: {} (len={})",
                    info.refused.unwrap_or("scan refused"),
                    info.len
                );
            }
        }
        return;
    }
    // Table hashes into the log (evidence record) - same data as scan tier.
    if !crate::ultrafast() {
        let mut meta_warned = false;
        for (i, t) in ss.scans.iter().enumerate() {
            let hex = hash_hex(&pc::sha256_of(&t.buf));
            let (ident, changed) = sanitized_table_ident(t);
            if changed && !meta_warned {
                info!("ACPI-AUTO: WARNING: table metadata contains non-printable bytes - sanitized in log");
                meta_warned = true;
            }
            info!(
                "ACPI-AUTO: TABLE[{i}] {ident} sha256 {hex} len={}",
                t.buf.len()
            );
        }
    }

    let plan = crate::acpi_auto_core::plan_auto_with_method_buses(
        &mut ss.scans,
        &gpu_buses,
        plan_mode,
        patch_method,
        arm_seg,
    );
    info!(
        "ACPI-AUTO: {} target(s) proposed, {} note(s)",
        plan.targets.len(),
        plan.notes.len()
    );
    if !crate::ultrafast() {
        for t in &plan.targets {
            let parent = t
                .parent
                .as_ref()
                .map(|p| format!(" parent {p}"))
                .unwrap_or_default();
            let ev = t
                .evidence
                .iter()
                .fold(String::new(), |a, b| format!("{a}{b},"));
            let ev = ev.trim_end_matches(',').to_string();
            info!(
                "ACPI-AUTO: CAND rule={} table {} method {}{} pick {} body {:#x}..{:#x} path {} ev={}",
                char::from(t.rule),
                t.table,
                t.name,
                parent,
                t.pick,
                t.body.0,
                t.body.1,
                t.chain_path,
                ev
            );
        }
        for n in &plan.notes {
            info!("ACPI-AUTO: NOTE {n}");
        }
    }
    for w in &plan.warnings {
        info!("ACPI-AUTO: WARNING: {w}");
    }
    if let Some(why) = &plan.refusal {
        info!("ACPI-AUTO: REFUSED: {why} - zero table writes");
        return;
    }
    if plan.tables.is_empty() {
        info!("ACPI-AUTO: no targets to patch - zero table writes");
        return;
    }

    // Pre-verify every planned edit against live bytes BEFORE any write.
    for tp in &plan.tables {
        let ti = tp.table;
        let Some(&ci) = ss.scan_cand.get(ti) else {
            info!("ACPI-AUTO: REFUSED: table index {ti} has no candidate - zero table writes");
            return;
        };
        let c = &cands[ci];
        let live = unsafe { tbl_slice(c.ptr, c.len) };
        if let Err(e) = pc::verify_edits(live, &tp.edits) {
            info!("ACPI-AUTO: REFUSED: pre-write verification failed on table {ti} ({e:?}) - zero table writes");
            return;
        }
    }

    if !crate::ultrafast() {
        for tp in &plan.tables {
            let ident = table_ident(&ss.scans[tp.table]);
            for e in &tp.edits {
                info!(
                    "ACPI-AUTO:   edit on {ident} @{:#x}: {} -> {} ({} bytes)",
                    e.off,
                    hex_preview(&e.old[..e.len.min(8)]),
                    hex_preview(&e.new[..e.len.min(8)]),
                    e.len
                );
            }
        }
    }

    // L2 guard helper injection: one SSDT is copied to ACPI reclaim
    // memory with its own same-length edits plus the generated private
    // helper Scope/Method terms appended; its XSDT entry is repointed
    // last. The original host SSDT is never mutated; all other in-place
    // edits remain in their original tables and use the same read-back /
    // cross-table rollback discipline as the non-guard path.
    if let Some(g) = &plan.guard {
        if g.helper_aml.is_empty() || g.helpers.is_empty() {
            info!("ACPI-AUTO: REFUSED: guard plan has no helper AML - zero table writes");
            return;
        }
        if !crate::ultrafast() {
            for h in &g.helpers {
                info!(
                    "ACPI-AUTO: GUARD HELPER \\{}.{} method \\{} body={} internal_redirects={}",
                    h.scope_path.join("."),
                    h.private_seg,
                    h.method_path.join("."),
                    h.body_len,
                    h.internal_redirects
                );
            }
        }
        let Some(tree_info) = tree else {
            info!("ACPI-AUTO: REFUSED: guard helper injection needs an ACPI table tree - zero table writes");
            return;
        };
        if tree_info.width != 8 {
            info!(
                "ACPI-AUTO: REFUSED: guard helper injection requires XSDT (RSDT-only tree width={}) - zero table writes",
                tree_info.width
            );
            return;
        }
        let tree_live = unsafe { tbl_slice(tree_info.ptr, tree_info.len) };
        if tree_live.len() < pc::HDR || &tree_live[..4] != b"XSDT" {
            info!("ACPI-AUTO: REFUSED: guard helper injection table tree is not a validated XSDT - zero table writes");
            return;
        }

        // Pick the last scanned SSDT that lives in the XSDT (tree order
        // is load order, so appended Scope terms can extend earlier
        // scopes; the DSDT is normally reached through FACP, not XSDT).
        let mut host: Option<(usize, usize, usize)> = None;
        for (ti, &ci) in ss.scan_cand.iter().enumerate() {
            let c = &cands[ci];
            if c.refused.is_some() || c.sig != *b"SSDT" {
                continue;
            }
            let Some(entry) = c.tree_entry else {
                continue;
            };
            let base = tree_info.ptr as usize;
            if entry < base {
                continue;
            }
            let off = entry - base;
            if off + 8 > tree_info.len {
                continue;
            }
            host = Some((ti, ci, off));
        }
        let Some((host_ti, host_ci, entry_off)) = host else {
            info!("ACPI-AUTO: REFUSED: guard helper injection found no XSDT-referenced SSDT host table - zero table writes");
            return;
        };
        let hc = &cands[host_ci];
        let old_entry =
            unsafe { read_u64(tree_info.ptr.add(entry_off) as *const u8) };
        if old_entry != hc.ptr as usize as u64 {
            info!(
                "ACPI-AUTO: REFUSED: XSDT entry @{entry_off:#x} points to {old_entry:#x}, not host SSDT {:#p} - zero table writes",
                hc.ptr
            );
            return;
        }
        let host_old = unsafe { tbl_slice(hc.ptr, hc.len) };
        let host_edits: &[Edit] = plan
            .tables
            .iter()
            .find(|tp| tp.table == host_ti)
            .map(|tp| tp.edits.as_slice())
            .unwrap_or(&[]);
        let new_host = match pc::build_appended_table(host_old, host_edits, &g.helper_aml) {
            Ok(v) => v,
            Err(e) => {
                info!("ACPI-AUTO: REFUSED: host SSDT helper build failed: {e} - zero table writes");
                return;
            }
        };
        let pages = (new_host.len() + 4095) / 4096;
        if pages == 0 {
            info!("ACPI-AUTO: REFUSED: host SSDT copy length is zero - zero table writes");
            return;
        }
        // Prefer below 4 GiB for maximum ACPI consumer compatibility;
        // fall back to any page if firmware cannot satisfy MaxAddress.
        let alloc = allocate_pages(
            AllocateType::MaxAddress(0xFFFF_FFFF),
            MemoryType::ACPI_RECLAIM,
            pages,
        )
        .or_else(|_| {
            allocate_pages(
                AllocateType::AnyPages,
                MemoryType::ACPI_RECLAIM,
                pages,
            )
        });
        let alloc = match alloc {
            Ok(p) => p,
            Err(e) => {
                info!("ACPI-AUTO: REFUSED: ACPI_RECLAIM helper copy allocation ({pages} page(s)) failed: {e:?} - zero table writes");
                return;
            }
        };
        let new_ptr = alloc.as_ptr();
        unsafe {
            core::ptr::copy_nonoverlapping(new_host.as_ptr(), new_ptr, new_host.len());
        }
        let rb = unsafe { core::slice::from_raw_parts(new_ptr, new_host.len()) };
        if rb != new_host.as_slice()
            || !pc::checksum_ok(rb)
            || rb.len() < pc::HDR
            || &rb[..4] != b"SSDT"
            || u32::from_le_bytes([rb[4], rb[5], rb[6], rb[7]]) as usize != rb.len()
        {
            unsafe {
                let _ = free_pages(alloc, pages);
            }
            info!("ACPI-AUTO: FAIL host SSDT copy read-back verification failed - allocation freed, zero table writes");
            return;
        }
        let host_ident = table_ident(&ss.scans[host_ti]);
        let old_host_hash = hash_str(&pc::sha256_of(host_old));
        let new_host_hash = hash_str(&pc::sha256_of(rb));
        info!(
            "ACPI-AUTO: PASS {host_ident} copied to ACPI_RECLAIM @{new_ptr:p} len {}->{} helper(s) {} sha256 {old_host_hash}->{new_host_hash}, {} host edit(s) + {} helper AML byte(s), verified by read-back",
            host_old.len(),
            new_host.len(),
            g.helpers.len(),
            host_edits.len(),
            g.helper_aml.len()
        );

        let tree_edit = match pc::tree_entry_edit(
            tree_live,
            entry_off,
            tree_info.width,
            new_ptr as usize as u64,
        ) {
            Ok(e) => e,
            Err(e) => {
                unsafe {
                    let _ = free_pages(alloc, pages);
                }
                info!("ACPI-AUTO: REFUSED: XSDT entry edit build failed: {e} - zero table writes");
                return;
            }
        };
        if let Err(e) = pc::verify_edits(tree_live, &[tree_edit]) {
            unsafe {
                let _ = free_pages(alloc, pages);
            }
            info!("ACPI-AUTO: REFUSED: XSDT entry pre-verify failed ({e:?}) - zero table writes");
            return;
        }
        let tree_old_sha = pc::sha256_of(tree_live);
        let tree_entry_idx = (entry_off - pc::HDR) / tree_info.width;

        // Save in-place originals (host table is only modified in its copy).
        let in_place: Vec<usize> = (0..plan.tables.len())
            .filter(|&pi| plan.tables[pi].table != host_ti)
            .collect();
        let originals: Vec<[u8; 32]> = in_place
            .iter()
            .map(|&pi| {
                let ti = plan.tables[pi].table;
                let ci = ss.scan_cand[ti];
                let c = &cands[ci];
                pc::sha256_of(unsafe { tbl_slice(c.ptr, c.len) })
            })
            .collect();
        let mut applied: Vec<usize> = Vec::new(); // indexes into in_place
        for (k, &pi) in in_place.iter().enumerate() {
            let tp = &plan.tables[pi];
            let ti = tp.table;
            let ci = ss.scan_cand[ti];
            let c = &cands[ci];
            let ident = table_ident(&ss.scans[ti]);
            let old_sha = originals[k];
            let old_hash = hash_str(&old_sha);
            let sig: [u8; 4] = unsafe { core::ptr::read(c.ptr as *const [u8; 4]) };
            pc::apply(unsafe { tbl_slice_mut(c.ptr, c.len) }, &tp.edits);
            let live = unsafe { tbl_slice(c.ptr, c.len) };
            if let Err(e) = pc::verify_applied(live, &sig, &tp.edits) {
                let mut rb_ok = true;
                pc::rollback(unsafe { tbl_slice_mut(c.ptr, c.len) }, &tp.edits);
                let restored = unsafe { tbl_slice(c.ptr, c.len) };
                if !pc::restore_matches_original(&old_sha, restored, &tp.edits) {
                    rb_ok = false;
                    info!(
                        "ACPI-AUTO: rollback verify FAILED {ident}: restored full-table SHA does not match pre-apply original"
                    );
                }
                for &ak in applied.iter().rev() {
                    let ptp = &plan.tables[in_place[ak]];
                    let pti = ptp.table;
                    let pci = ss.scan_cand[pti];
                    let pcnd = &cands[pci];
                    pc::rollback(unsafe { tbl_slice_mut(pcnd.ptr, pcnd.len) }, &ptp.edits);
                    let prest = unsafe { tbl_slice(pcnd.ptr, pcnd.len) };
                    if !pc::restore_matches_original(&originals[ak], prest, &ptp.edits) {
                        rb_ok = false;
                        info!(
                            "ACPI-AUTO: rollback verify FAILED table {pti}: restored full-table SHA does not match pre-apply original"
                        );
                    }
                }
                unsafe {
                    let _ = free_pages(alloc, pages);
                }
                let n = applied.len() + 1;
                if rb_ok {
                    info!("ACPI-AUTO: FAIL {ident}: {e:?} read-back failed - rolled back all {n} in-place table(s) (rollback verified), host copy freed (XSDT untouched) - this boot is NOT patched");
                } else {
                    info!("ACPI-AUTO: FAIL {ident}: {e:?} read-back failed AND rollback did not verify - table state unknown; halting without chain-load");
                    halt_unrecoverable("ACPI-AUTO guard rollback verification failed");
                }
                return;
            }
            applied.push(k);
            let new_hash = hash_str(&pc::sha256_of(live));
            info!(
                "ACPI-AUTO: PASS {ident} sha256 {old_hash}->{new_hash}, {} edit(s), verified by read-back",
                tp.edits.len()
            );
        }

        // Commit point: repoint XSDT to the helper copy. Any read-back
        // failure restores the tree and every in-place table.
        pc::apply(
            unsafe { tbl_slice_mut(tree_info.ptr, tree_info.len) },
            &[tree_edit],
        );
        let tree_now = unsafe { tbl_slice(tree_info.ptr, tree_info.len) };
        if let Err(e) = pc::verify_applied(tree_now, b"XSDT", &[tree_edit]) {
            pc::rollback(
                unsafe { tbl_slice_mut(tree_info.ptr, tree_info.len) },
                &[tree_edit],
            );
            let restored_tree = unsafe { tbl_slice(tree_info.ptr, tree_info.len) };
            let mut rb_ok = pc::restore_matches_original(
                &tree_old_sha,
                restored_tree,
                &[tree_edit],
            );
            if !rb_ok {
                info!("ACPI-AUTO: rollback verify FAILED XSDT: restored tree SHA does not match pre-apply original");
            }
            for &ak in applied.iter().rev() {
                let ptp = &plan.tables[in_place[ak]];
                let pti = ptp.table;
                let pci = ss.scan_cand[pti];
                let pcnd = &cands[pci];
                pc::rollback(unsafe { tbl_slice_mut(pcnd.ptr, pcnd.len) }, &ptp.edits);
                let prest = unsafe { tbl_slice(pcnd.ptr, pcnd.len) };
                if !pc::restore_matches_original(&originals[ak], prest, &ptp.edits) {
                    rb_ok = false;
                    info!(
                        "ACPI-AUTO: rollback verify FAILED table {pti}: restored full-table SHA does not match pre-apply original"
                    );
                }
            }
            if rb_ok {
                unsafe {
                    let _ = free_pages(alloc, pages);
                }
                info!("ACPI-AUTO: FAIL XSDT@{entry_off:#x}: {e:?} read-back failed - restored XSDT and rolled back all {} in-place table(s) (rollback verified), host copy freed - this boot is NOT patched", applied.len());
            } else {
                info!("ACPI-AUTO: FAIL XSDT@{entry_off:#x}: {e:?} read-back failed AND rollback did not verify - table state unknown; halting without chain-load");
                halt_unrecoverable("ACPI-AUTO guard XSDT rollback verification failed");
            }
            return;
        }
        let new_tree_hash = hash_str(&pc::sha256_of(tree_now));
        info!(
            "ACPI-AUTO: PASS XSDT entry[{tree_entry_idx}] @{entry_off:#x} -> @{new_ptr:p}, sha256 {}->{new_tree_hash}, verified by read-back",
            hash_str(&tree_old_sha),
        );
        info!(
            "ACPI-AUTO: FINAL {} in-place table(s) + 1 host SSDT helper copy + 1 XSDT repoint patched and verified by read-back",
            applied.len()
        );
        return;
    }

    // Q71: save every table's full-table SHA before any write so rollback
    // verification compares the complete restored bytes, not only the
    // edited ranges + checksum.
    let originals: Vec<[u8; 32]> = plan
        .tables
        .iter()
        .map(|tp| {
            let ci = ss.scan_cand[tp.table];
            let c = &cands[ci];
            pc::sha256_of(unsafe { tbl_slice(c.ptr, c.len) })
        })
        .collect();
    // Apply one table at a time; any read-back failure rolls back EVERY
    // table touched in this boot (cross-table transaction).
    let mut applied: Vec<usize> = Vec::new();
    for (pi, tp) in plan.tables.iter().enumerate() {
        let ti = tp.table;
        let ci = ss.scan_cand[ti];
        let c = &cands[ci];
        let ident = table_ident(&ss.scans[ti]);
        let old_sha = originals[pi];
        let old_hash = hash_str(&old_sha);
        let sig: [u8; 4] = unsafe { core::ptr::read(c.ptr as *const [u8; 4]) };
        pc::apply(unsafe { tbl_slice_mut(c.ptr, c.len) }, &tp.edits);
        let live = unsafe { tbl_slice(c.ptr, c.len) };
        if let Err(e) = pc::verify_applied(live, &sig, &tp.edits) {
            let mut rb_ok = true;
            pc::rollback(unsafe { tbl_slice_mut(c.ptr, c.len) }, &tp.edits);
            let restored = unsafe { tbl_slice(c.ptr, c.len) };
            if !pc::restore_matches_original(&old_sha, restored, &tp.edits) {
                rb_ok = false;
                info!(
                    "ACPI-AUTO: rollback verify FAILED {ident}: restored full-table SHA does not match pre-apply original"
                );
            }
            for &api in applied.iter().rev() {
                let ptp = &plan.tables[api];
                let pti = ptp.table;
                let pci = ss.scan_cand[pti];
                let pcnd = &cands[pci];
                pc::rollback(unsafe { tbl_slice_mut(pcnd.ptr, pcnd.len) }, &ptp.edits);
                let prest = unsafe { tbl_slice(pcnd.ptr, pcnd.len) };
                if !pc::restore_matches_original(&originals[api], prest, &ptp.edits) {
                    rb_ok = false;
                    info!(
                        "ACPI-AUTO: rollback verify FAILED table {pti}: restored full-table SHA does not match pre-apply original"
                    );
                }
            }
            let n = applied.len() + 1;
            if rb_ok {
                info!("ACPI-AUTO: FAIL {ident}: {e:?} read-back failed - rolled back all {n} table(s) (rollback verified) - this boot is NOT patched");
            } else {
                info!("ACPI-AUTO: FAIL {ident}: {e:?} read-back failed AND rollback did not verify - table state unknown; halting without chain-load");
                halt_unrecoverable("ACPI-AUTO rollback verification failed");
            }
            return;
        }
        applied.push(pi);
        let new_hash = hash_str(&pc::sha256_of(live));
        info!(
            "ACPI-AUTO: PASS {ident} sha256 {old_hash}->{new_hash}, {} edit(s), verified by read-back",
            tp.edits.len()
        );
    }
    info!(
        "ACPI-AUTO: FINAL {}/{} table(s) patched and verified by read-back",
        applied.len(),
        plan.tables.len()
    );
}

// ---------------------------------------------------------------------------
// WRITE tier (mode patch / absent)
// ---------------------------------------------------------------------------

#[cfg(feature = "tx")]
fn run_patch(descs: Vec<Desc>) {
    info!("ACPI-PATCH: WRITE arm: pinned in-memory ACPI table patches before the OS chain (volatile, replay-per-boot)");
    if !crate::ultrafast() {
        info!(
            "ACPI-PATCH: {} descriptor(s) parsed, {} edit(s) total",
            descs.len(),
            descs.iter().map(|d| d.edits.len()).sum::<usize>()
        );
    }

    let Some(walk) = collect_candidates() else {
        info!("ACPI-PATCH: no valid RSDP/table tree - nothing to patch");
        return;
    };
    let CandidateWalk {
        cands,
        tree_truncated,
        ..
    } = walk;
    if !crate::ultrafast() {
        info!("ACPI-PATCH: {} candidate DSDT/SSDT table(s) walked", cands.len());
    }
    if tree_truncated {
        info!(
            "ACPI-PATCH: WARNING: candidate table tree truncated at MAX_TABLES ({MAX_TABLES}) - later tables omitted; descriptor target must still resolve by SHA-256"
        );
    }
    for (ci, c) in cands.iter().enumerate() {
        if let Some(reason) = c.refused {
            info!(
                "ACPI-PATCH: WARNING: candidate table {ci} refused: {reason} (len={}) - skipped",
                c.len
            );
        }
    }

    // Pass 1: resolve and verify EVERY descriptor/locator/edit against the
    // live bytes before ANY write. Multi-table all-or-nothing: a failure
    // here leaves every table untouched.
    let mut prepared: Vec<PreparedPatch> = Vec::new();
    for d in &descs {
        let (sig_s, _) = crate::acpi_patch_core::sanitize_meta_ascii(&d.sig);
        let (tid_s, _) = crate::acpi_patch_core::sanitize_meta_ascii(&d.oem_table_id);
        let ident = format!("{sig_s}/{tid_s}");
        match prepare_one(&cands, d, &ident) {
            Ok(p) => prepared.push(p),
            Err(e) => {
                info!(
                    "ACPI-PATCH: FAIL {ident}: {e:?} - all-or-nothing transaction refused BEFORE any write (0/{} table(s) patched)",
                    descs.len()
                );
                return;
            }
        }
    }
    // Two descriptors resolving to the same live table would make the
    // second edit's old-byte check stale after the first write: refuse.
    for i in 0..prepared.len() {
        for j in 0..i {
            if prepared[i].cand_idx == prepared[j].cand_idx {
                info!(
                    "ACPI-PATCH: FAIL {}: duplicate descriptor target (same live table as {}) - all-or-nothing transaction refused BEFORE any write (0/{} table(s) patched)",
                    prepared[i].ident, prepared[j].ident, prepared.len()
                );
                return;
            }
        }
    }
    if !crate::ultrafast() {
        for p in &prepared {
            for e in &p.edits {
                info!(
                    "ACPI-PATCH:   edit on {} @{:#x}: {} -> {} ({} bytes), pre-write verified",
                    p.ident,
                    e.off,
                    hex_preview(&e.old[..e.len.min(8)]),
                    hex_preview(&e.new[..e.len.min(8)]),
                    e.len
                );
            }
        }
    }

    // Pass 2: apply + read-back verify all tables as one transaction; any
    // failure rolls back ALL mutated tables and verifies rollback.
    let mut table_slices: Vec<&mut [u8]> = Vec::new();
    for p in &prepared {
        let c = &cands[p.cand_idx];
        table_slices.push(unsafe { tbl_slice_mut(c.ptr, c.len) });
    }
    let sigs: Vec<[u8; 4]> = prepared.iter().map(|p| p.sig).collect();
    let edits: Vec<Vec<Edit>> = prepared.iter().map(|p| p.edits.clone()).collect();
    match pc::apply_transaction(&mut table_slices, &sigs, &edits) {
        Ok(()) => {
            let mut pass = 0usize;
            for p in &prepared {
                let c = &cands[p.cand_idx];
                let new_hash = hash_str(&pc::sha256_of(unsafe { tbl_slice(c.ptr, c.len) }));
                pass += 1;
                info!(
                    "ACPI-PATCH: PASS {} sha256 {}->{}, {} edit(s), verified by read-back",
                    p.ident,
                    p.old_hash,
                    new_hash,
                    p.edits.len()
                );
            }
            info!(
                "ACPI-PATCH: FINAL {pass}/{} table(s) patched and verified by read-back",
                prepared.len()
            );
        }
        Err(f) => {
            let fail_ident = prepared
                .get(f.index)
                .map(|p| p.ident.clone())
                .unwrap_or_else(|| format!("table #{}", f.index));
            if f.mutated == 0 {
                info!(
                    "ACPI-PATCH: FAIL {fail_ident}: {:?} pre-write verification failed - zero tables touched (FINAL 0/{} table(s) patched)",
                    f.error,
                    prepared.len()
                );
            } else if f.rollback_ok {
                info!(
                    "ACPI-PATCH: FAIL {fail_ident}: {:?} read-back failed after {} table(s) applied - rolled back ALL {} mutated table(s), rollback verified (FINAL 0/{} table(s) patched) - this boot is NOT patched",
                    f.error,
                    f.mutated,
                    f.mutated,
                    prepared.len()
                );
            } else {
                info!(
                    "ACPI-PATCH: FAIL {fail_ident}: {:?} read-back failed AND rollback of {} mutated table(s) did NOT verify - table state unknown; halting without chain-load (FINAL 0/{} table(s) verified)",
                    f.error,
                    f.mutated,
                    prepared.len()
                );
                halt_unrecoverable("ACPI-PATCH rollback verification failed");
            }
        }
    }
}

/// Unrecoverable ACPI table state: rollback could not be verified. Halting
/// before chain-load prevents Windows from consuming a table in unknown
/// state; power off completely, boot normally without the stick, and do
/// not retry in this session.
#[cfg(feature = "tx")]
fn halt_unrecoverable(reason: &str) -> ! {
    info!(
        "ACPI: CRITICAL - {reason}; halting without chain-load (power off completely, boot normally without the stick; do NOT retry this session)"
    );
    crate::logging::finish();
    loop {
        uefi::boot::stall(core::time::Duration::from_millis(500));
    }
}

#[cfg(feature = "tx")]
fn hex_preview(b: &[u8]) -> String {
    let mut s = String::new();
    for (i, v) in b.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(&format!("{v:02x}"));
    }
    if !s.is_empty() {
        s.push_str("..");
    }
    s
}

#[cfg(feature = "tx")]
fn hash_str(h: &[u8; 32]) -> String {
    let mut s = String::new();
    for b in h.iter().take(6) {
        s.push_str(&format!("{b:02x}"));
    }
    s.push_str("..");
    s
}

#[cfg(feature = "tx")]
fn locator_why(e: ScanError) -> &'static str {
    match e {
        ScanError::Degrade(s) => s,
        ScanError::Ambiguous => "ambiguous or out-of-range locator match",
        ScanError::NotFound => "locator target not found",
        ScanError::Caps => "scanner cap reached",
        ScanError::Call(s) => s,
    }
}

/// Resolve one descriptor's edits against the LIVE table bytes: Offset
/// specs copy through; Locator specs resolve through the structural
/// scanner into same-length Return(0)+NoOp edits; Call locators resolve
/// an AML standalone zero-arg call statement into a same-length NoOp
/// edit. Fail-closed: any unresolved locator refuses the whole
/// descriptor.
#[cfg(feature = "tx")]
fn resolve_edits(tbl: &[u8], d: &Desc) -> Result<Vec<Edit>, PatchError> {
    let mut out: Vec<Edit> = Vec::new();
    let mut scan_cache: Option<TableScan> = None;
    for (idx, spec) in d.edits.iter().enumerate() {
        match spec {
            EditSpec::Offset(e) => out.push(*e),
            EditSpec::Locator { name, parent, pick } => {
                if scan_cache.is_none() {
                    let scan = TableScan::new(tbl.to_vec()).map_err(|e| {
                        PatchError::Locator {
                            idx,
                            why: locator_why(e),
                        }
                    })?;
                    if scan.methods_truncated
                        || scan.opaque_truncated
                        || scan.path_truncated
                        || scan.adr_truncated
                    {
                        return Err(PatchError::Locator {
                            idx,
                            why: "scanner cap reached (method/opaque/path/name scan truncated)",
                        });
                    }
                    scan_cache = Some(scan);
                }
                let t = scan_cache.as_ref().expect("cached scan");
                let (bs, be) = t
                    .locate_method_pick(name, parent.as_deref(), *pick)
                    .map_err(|e| PatchError::Locator {
                        idx,
                        why: locator_why(e),
                    })?;
                let edit = pc::synth_noop_edit(tbl, bs, be).map_err(|_| PatchError::Locator {
                    idx,
                    why: "method body cannot be synthesized as a no-op",
                })?;
                let len = edit.len;
                if !crate::ultrafast() {
                    let pick_note = match pick {
                        Some(n) => format!(" pick {n}"),
                        None => String::from(" pick auto (unique)"),
                    };
                    info!(
                        "ACPI-PATCH:   locator edit {idx}: method {name}{}{} -> body {bs:#x}..{be:#x} ({} bytes)",
                        parent
                            .as_ref()
                            .map(|p| format!(" in PR {p}"))
                            .unwrap_or_default(),
                        pick_note,
                        len
                    );
                }
                out.push(edit);
            }
            EditSpec::Call {
                callee,
                caller,
                via,
                caller_parent,
                caller_pick,
                pick,
            } => {
                if scan_cache.is_none() {
                    let scan = TableScan::new(tbl.to_vec()).map_err(|e| {
                        PatchError::Locator {
                            idx,
                            why: locator_why(e),
                        }
                    })?;
                    if scan.methods_truncated
                        || scan.opaque_truncated
                        || scan.path_truncated
                        || scan.adr_truncated
                    {
                        return Err(PatchError::Locator {
                            idx,
                            why: "scanner cap reached (method/opaque/path/name scan truncated)",
                        });
                    }
                    scan_cache = Some(scan);
                }
                let t = scan_cache.as_ref().expect("cached scan");
                let site = t
                    .locate_call(
                        callee,
                        caller,
                        via.as_deref(),
                        caller_parent.as_deref(),
                        *caller_pick,
                        *pick,
                    )
                    .map_err(|e| PatchError::Locator {
                        idx,
                        why: locator_why(e),
                    })?;
                let bs = site.start;
                let be = site.end;
                let edit = pc::synth_call_noop_edit(tbl, bs, be).map_err(|_| PatchError::Locator {
                    idx,
                    why: "call NameString cannot be synthesized as a no-op",
                })?;
                let len = edit.len;
                if !crate::ultrafast() {
                    info!(
                        "ACPI-PATCH:   call edit {idx}: {callee}() in {caller}{}{}{} pick {:?} -> @{bs:#x}..{be:#x} ({len} bytes, NoOp)",
                        via.as_ref()
                            .map(|v| format!(" via {v}"))
                            .unwrap_or_default(),
                        caller_parent
                            .as_ref()
                            .map(|p| format!(" caller-parent {p}"))
                            .unwrap_or_default(),
                        caller_pick
                            .map(|n| format!(" caller-pick {n}"))
                            .unwrap_or_default(),
                        pick.unwrap_or(1),
                    );
                }
                out.push(edit);
            }
        }
    }
    Ok(out)
}

#[cfg(feature = "tx")]
struct PreparedPatch {
    cand_idx: usize,
    ident: String,
    sig: [u8; 4],
    old_hash: String,
    edits: Vec<Edit>,
}

/// Resolve one descriptor's edits against live bytes and verify every edit
/// WITHOUT writing. Returns everything needed for the multi-table
/// transaction pass.
#[cfg(feature = "tx")]
fn prepare_one(cands: &[Candidate], d: &Desc, ident: &str) -> Result<PreparedPatch, PatchError> {
    // Locate the pinned table. The hash is definitive; the descriptor's
    // sig/OEM-table-id strings are cross-checks for the log only.
    let mut found: Option<usize> = None;
    for (ci, c) in cands.iter().enumerate() {
        if c.refused.is_some() {
            continue;
        }
        if pc::table_matches(unsafe { tbl_slice(c.ptr, c.len) }, d) {
            if found.is_some() {
                // Two byte-identical tables is a firmware anomaly; refuse
                // rather than guess which one the OS will consume.
                return Err(PatchError::TableNotFound);
            }
            found = Some(ci);
        }
    }
    let Some(ci) = found else {
        return Err(PatchError::TableNotFound);
    };
    let c = &cands[ci];
    // Cross-check the descriptor's human-written names against the matched
    // table's header. The hash pin is authoritative; a name mismatch just
    // means the descriptor was mislabeled at generation time.
    let hdr_tid = {
        let mut id = [b' '; 8];
        for i in 0..8 {
            id[i] = unsafe { *c.ptr.add(16 + i) };
        }
        id
    };
    let hdr_sig = unsafe { core::ptr::read(c.ptr as *const [u8; 4]) };
    if hdr_sig != d.sig || !pc::token_matches_field(&hdr_tid, &d.oem_table_id) {
        info!(
            "ACPI-PATCH: NOTE {ident}: hash pin matched but header sig/OEM-id differ from the descriptor names - the pin stays authoritative"
        );
    }
    let old_hash = hash_str(&pc::sha256_of(unsafe { tbl_slice(c.ptr, c.len) }));

    // Resolve locators against the live bytes, then verify-before-write.
    let edits = resolve_edits(unsafe { tbl_slice(c.ptr, c.len) }, d)?;
    pc::verify_edits(unsafe { tbl_slice(c.ptr, c.len) }, &edits)?;
    Ok(PreparedPatch {
        cand_idx: ci,
        ident: alloc::string::ToString::to_string(ident),
        sig: hdr_sig,
        old_hash,
        edits,
    })
}

unsafe fn tbl_slice<'a>(p: *mut u8, len: usize) -> &'a [u8] {
    core::slice::from_raw_parts(p as *const u8, len)
}

#[cfg(feature = "tx")]
unsafe fn tbl_slice_mut<'a>(p: *mut u8, len: usize) -> &'a mut [u8] {
    core::slice::from_raw_parts_mut(p, len)
}

/// Walk RSDP -> XSDT/RSDT collecting DSDT/SSDT entries, plus the
/// FACP->DSDT fallback (the DSDT is normally not a tree entry - see
/// acpi_dump::dump_tree for the field offsets).
/// Q93A: RSDP, table tree and FACP are strictly validated before any tree
/// entry/DSDT pointer is dereferenced; any failure logs a WARNING and
/// returns None (fail-closed).
fn collect_candidates() -> Option<CandidateWalk> {
    let rsdp = find_rsdp()?;
    let mem = AcpiMemMap::snapshot();
    if !mem.available {
        info!("ACPI-PATCH: WARNING: UEFI memory map unavailable - no table candidates");
        return None;
    }
    let rsdp_info = match parse_rsdp_strict(rsdp, &mem) {
        Ok(i) => i,
        Err(e) => {
            info!("ACPI-PATCH: WARNING: RSDP refused: {e} - no table candidates");
            return None;
        }
    };
    let rev = rsdp_info.rev;
    let rsdt = rsdp_info.rsdt;
    let xsdt = rsdp_info.xsdt;
    let (tree, width) = if rev >= 2 && xsdt != 0 {
        (xsdt as *const u8, 8usize)
    } else if rsdt != 0 {
        (rsdt as *const u8, 4usize)
    } else {
        info!("ACPI-PATCH: WARNING: both RSDT and XSDT are null - no table candidates");
        return None;
    };
    let len = match validate_table_tree(tree, width, &mem) {
        Ok(l) => l,
        Err(e) => {
            info!("ACPI-PATCH: WARNING: candidate table tree refused: {e}");
            return None;
        }
    };
    let total_entries = (len - 36) / width;
    let n = total_entries.min(MAX_TABLES);
    let tree_truncated = total_entries > MAX_TABLES;
    if tree_truncated {
        info!(
            "ACPI-PATCH: WARNING: table tree has {total_entries} entries; only first {MAX_TABLES} processed - later tables omitted"
        );
    }

    let mut out = Vec::new();
    let mut facp: Option<FacpInfo> = None;
    let mut saw_dsdt = false;
    for i in 0..n {
        let entry = unsafe {
            let p = tree.add(36 + i * width);
            if width == 8 {
                read_u64(p)
            } else {
                read_u32(p) as u64
            }
        };
        if entry == 0 {
            continue;
        }
        if !mem.range_ok(entry, 4) {
            info!(
                "ACPI-PATCH: WARNING: tree entry[{i}]={entry:#x} outside readable memory map - refused placeholder"
            );
            out.push(Candidate {
                ptr: entry as *mut u8,
                len: 0,
                refused: Some("pointer outside readable memory map"),
                sig: *b"????",
                tree_entry: None,
            });
            continue;
        }
        let t = entry as *mut u8;
        let s = unsafe { tbl_slice(t, 4) };
        if s == b"FACP" {
            match validate_facp(t as *const u8, &mem) {
                Ok(fi) => facp = Some(fi),
                Err(e) => {
                    info!("ACPI-PATCH: WARNING: FACP refused: {e} - no table candidates");
                    return None;
                }
            }
        }
        if s != b"DSDT" && s != b"SSDT" {
            continue;
        }
        if s == b"DSDT" {
            saw_dsdt = true;
        }
        let sig4 = [s[0], s[1], s[2], s[3]];
        let entry_addr = unsafe { tree.add(36 + i * width) } as usize;
        push_candidate(&mut out, t, sig4, &mem, Some(entry_addr));
    }

    if !saw_dsdt {
        if let Some(fi) = facp {
            let d = if fi.x_dsdt != 0 {
                fi.x_dsdt
            } else {
                fi.dsdt32 as u64
            };
            if d != 0 {
                if !mem.range_ok(d, 4) {
                    info!(
                        "ACPI-PATCH: WARNING: FACP DSDT pointer {d:#x} outside readable memory map - refused placeholder"
                    );
                    out.push(Candidate {
                        ptr: d as *mut u8,
                        len: 0,
                        refused: Some("DSDT pointer outside readable memory map"),
                        sig: *b"DSDT",
                        tree_entry: None,
                    });
                } else {
                    let t = d as *mut u8;
                    if unsafe { tbl_slice(t, 4) } == b"DSDT" {
                        push_candidate(&mut out, t, *b"DSDT", &mem, None);
                    }
                }
            }
        }
    }
    Some(CandidateWalk {
        cands: out,
        tree_truncated,
        #[cfg(feature = "tx")]
        tree: Some(AcpiTreeInfo {
            ptr: tree as *mut u8,
            width,
            len,
        }),
    })
}

fn push_candidate(
    out: &mut Vec<Candidate>,
    t: *mut u8,
    sig: [u8; 4],
    mem: &AcpiMemMap,
    tree_entry: Option<usize>,
) {
    let (sig_s, _) = crate::acpi_patch_core::sanitize_meta_ascii(&sig);
    if !mem.ptr_ok(t as *const u8, 36) {
        info!(
            "ACPI-PATCH: WARNING: candidate {sig_s} @{:p} header outside readable memory map - refused (skipped)",
            t
        );
        out.push(Candidate {
            ptr: t,
            len: 0,
            refused: Some("pointer outside readable memory map"),
            sig,
            tree_entry,
        });
        return;
    }
    let len = read_u32(unsafe { t.add(4) }) as usize;
    if !(36..=MAX_TABLE).contains(&len) {
        info!(
            "ACPI-PATCH: WARNING: candidate {sig_s} @{:p} header len={len} outside 36..={MAX_TABLE} - refused (skipped)",
            t
        );
        out.push(Candidate {
            ptr: t,
            len,
            refused: Some("table length outside 36..=MAX_TABLE"),
            sig,
            tree_entry,
        });
        return;
    }
    if !mem.ptr_ok(t as *const u8, len) {
        info!(
            "ACPI-PATCH: WARNING: candidate {sig_s} @{:p} len={len} range outside readable memory map - refused (skipped)",
            t
        );
        out.push(Candidate {
            ptr: t,
            len,
            refused: Some("table range outside readable memory map"),
            sig,
            tree_entry,
        });
        return;
    }
    if checksum(t as *const u8, len) != 0 {
        info!(
            "ACPI-PATCH: WARNING: candidate {sig_s} @{:p} len={len} has a BAD checksum - refused (skipped)",
            t
        );
        out.push(Candidate {
            ptr: t,
            len,
            refused: Some("bad checksum"),
            sig,
            tree_entry,
        });
        return;
    }
    out.push(Candidate {
        ptr: t,
        len,
        refused: None,
        sig,
        tree_entry,
    });
}
