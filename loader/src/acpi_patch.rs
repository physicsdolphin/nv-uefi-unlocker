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

use crate::acpi_dump::{checksum, find_rsdp, read_u32, read_u64};
use crate::acpi_patch_core::{self as pc, ArmMode, Desc, Edit, EditSpec, PatchError};
use crate::acpi_scan_core::{classify, TableScan};
use crate::pci::FoundGpu;

/// Mirrors acpi_dump's caps; candidates are collected into a Vec after a
/// fixed-cap tree walk.
const MAX_TABLES: usize = 64;
const MAX_TABLE: usize = 1024 * 1024;

struct Candidate {
    ptr: *mut u8,
    len: usize,
}

/// Per-candidate scan metadata, in candidate (TABLE report) order.
struct CandInfo {
    len: usize,
    sha_hex: String,
    /// index into `ScanSet::scans`, or None when TableScan refused it
    scan: Option<usize>,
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

fn build_scan_set(cands: &[Candidate]) -> ScanSet {
    let mut scans = Vec::new();
    let mut scan_cand = Vec::new();
    let mut infos = Vec::new();
    let mut degraded = 0usize;
    for (ci, c) in cands.iter().enumerate() {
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
                });
            }
            Err(_) => infos.push(CandInfo {
                len: c.len,
                sha_hex: String::from("SCAN-REFUSED"),
                scan: None,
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

fn hash_hex(h: &[u8; 32]) -> String {
    h.iter().fold(String::new(), |a, b| format!("{a}{b:02x}"))
}

fn table_ident(t: &TableScan) -> String {
    let sig = String::from_utf8_lossy(&t.buf[..4]).into_owned();
    let tid = String::from_utf8_lossy(&t.buf[16..24])
        .trim_end_matches(['\0', ' '])
        .to_string();
    format!("{sig}/{tid}")
}

/// Entry point from main.rs (confirmed branch only). Absent descriptor
/// file AND no tx.ini `acpi_patch` key = silent return - the arm is
/// inert. The ini key gates the file semantically at this site:
/// - `scan` + no file: the scan tier runs (a scan needs no content);
/// - `patch` + no file: refused (the write tier demands its descriptor);
/// - key tier vs file `mode` line disagreement: refused, zero writes.
pub fn run_if_descriptor(gpus: &[FoundGpu]) {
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
    let (patch_method, arm_seg) = crate::config::acpi_patch_method();
    match mode {
        ArmMode::Scan => run_scan(gpus),
        ArmMode::Patch => run_patch(descs),
        ArmMode::All => run_auto(
            gpus,
            crate::acpi_auto_core::PlanMode::All,
            patch_method,
            &arm_seg,
        ),
        ArmMode::D3 => run_auto(
            gpus,
            crate::acpi_auto_core::PlanMode::D3,
            patch_method,
            &arm_seg,
        ),
        ArmMode::Gc6 => run_auto(
            gpus,
            crate::acpi_auto_core::PlanMode::Gc6,
            patch_method,
            &arm_seg,
        ),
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
    let gpu = gpus.first();
    let (gpu_note, gpu_bus) = match gpu {
        Some(g) => (
            format!("{}:{:02x}:{:02x}.{} 10de:{:04x}", g.seg, g.bus, g.dev, g.fun, g.device_id),
            g.bus as u16,
        ),
        None => (String::from("none enumerated - scan runs unanchored (weak/none only)"), 0),
    };

    let Some(cands) = collect_candidates() else {
        info!("ACPI-SCAN: no RSDP/table tree - nothing to scan");
        return;
    };
    info!("ACPI-SCAN: {} candidate DSDT/SSDT table(s) walked", cands.len());

    let mut ss = build_scan_set(&cands);
    if ss.degraded > 0 {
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

    let (targets, mut notes) = classify(&mut ss.scans, gpu_bus);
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
    let anchors = crate::acpi_scan_core::find_anchors(&ss.scans, gpu_bus);
    let graph = if anchors.strong {
        match crate::acpi_auto_core::explicit_graph(&ss.scans, &anchors.strong_paths) {
            Ok(g) => g,
            Err(e) => {
                notes.push(format!(
                    "HOTSWITCH warning arm: explicit call-graph unavailable: {e}"
                ));
                crate::acpi_auto_core::ExplicitGraph::default()
            }
        }
    } else {
        crate::acpi_auto_core::ExplicitGraph::default()
    };
    let mut target_paths: Vec<Vec<String>> = Vec::new();
    let mut caller_lines: Vec<String> = Vec::new();
    for t in &targets {
        match ss.scans[t.table].method_path_at(t.op_off) {
            Ok(path) => {
                match crate::acpi_auto_core::target_callers(&ss.scans, &path, &graph.reachable) {
                    Ok(callers) => {
                        let tdisp = path.join(".");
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
                target_paths.push(path);
            }
            Err(e) => notes.push(format!(
                "HOTSWITCH warning arm: target {} path unavailable: {e}",
                t.name
            )),
        }
    }
    let explicit_lines =
        crate::acpi_auto_core::explicit_report_lines(&graph, &target_paths);
    for line in &explicit_lines {
        if let Some(w) = line.strip_prefix("WARN ") {
            info!("ACPI-SCAN: WARNING: {w}");
        }
    }
    // Table hashes into the LOG too: the log is the evidence record, and
    // the vvfat/QEMU writeback of the report file is unreliable.
    for (i, t) in ss.scans.iter().enumerate() {
        let h = crate::acpi_patch_core::sha256_of(&t.buf);
        let hex: String = h.iter().fold(String::new(), |a, b| format!("{a}{b:02x}"));
        let sig = String::from_utf8_lossy(&t.buf[..4]).into_owned();
        let tid: String = alloc::string::ToString::to_string(
            String::from_utf8_lossy(&t.buf[16..24]).trim_end_matches(['\0', ' ']),
        );
        info!("ACPI-SCAN: TABLE[{i}] {sig} {tid} sha256 {hex} len={}", t.buf.len());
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
                let sig = &t.buf[..4];
                let tid = String::from_utf8_lossy(&t.buf[16..24])
                    .trim_end_matches(['\0', ' '])
                    .to_string();
                (String::from_utf8_lossy(sig).into_owned(), tid)
            }
            None => (String::from("????"), String::new()),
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
    for n in &notes {
        rep.push_str(&format!("NOTE {n}\n"));
    }
    // Persistence ladder, most durable first: (1) the report LINES go
    // into loader.log (flush_lines + preserve_log make it the evidence
    // record - boot-1's report file did not survive the stick round-trip
    // but the log did); (2) the root copy; (3) a second copy inside
    // \acpi\ when the operator pre-created it (skip silently otherwise -
    // vvfat chokes on GUEST-created subdirs, pre-created ones are fine).
    for line in rep.lines() {
        info!("ACPI-SCAN: REPORT {line}");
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
    // CreateReadWrite never truncates, so a stale report must be zeroed
    // first - by SetInfo(size=0), NOT delete: a guest-side delete of a
    // host-visible file crashes QEMU vvfat outright
    // (get_cluster_count_for_direntry assertion, ini-scan smoke). Same
    // aligned-buffer + fresh-name pattern as logging.rs preserve-rename
    // (the FileInfo getters' CStr16 path drags in an unresolvable
    // wcslen on this target - keep away from it). Zero times are ignored
    // by SetInfo, so only file_size (0) and the attribute travel.
    if let Ok(h) = root.open(name, uefi::proto::media::file::FileMode::ReadWrite, uefi::proto::media::file::FileAttribute::empty()) {
        if let Some(mut f) = h.into_regular_file() {
            let mut read_buf = alloc::boxed::Box::new([0u8; 256]); // 8-byte aligned for FileInfo
            if let Ok(info) = f.get_info::<uefi::proto::media::file::FileInfo>(&mut read_buf[..]) {
                let attribute = info.attribute();
                if let Ok(new_name) = uefi::data_types::CString16::try_from("acpi-scan.txt") {
                    let mut info_buf = alloc::boxed::Box::new([0u8; 256]);
                    if let Ok(new_info) = uefi::proto::media::file::FileInfo::new(
                        info_buf.as_mut_slice(),
                        0,
                        0,
                        uefi::runtime::Time::invalid(),
                        uefi::runtime::Time::invalid(),
                        uefi::runtime::Time::invalid(),
                        attribute,
                        &new_name,
                    ) {
                        let _ = f.set_info(new_info);
                    }
                }
            }
        }
    }
    match root.open(name, uefi::proto::media::file::FileMode::CreateReadWrite, uefi::proto::media::file::FileAttribute::empty())
        .ok()
        .and_then(|h| h.into_regular_file())
    {
        Some(mut f) => {
            let bytes = rep.as_bytes();
            match f.write(bytes) {
                Ok(_) => {
                    let _ = f.flush();
                    info!("ACPI-SCAN: report written, \\acpi-scan.txt ({} bytes) - send it back for the v2 descriptor", bytes.len());
                }
                Err(e) => info!("ACPI-SCAN: report write FAILED: {:?}", e.status()),
            }
        }
        None => info!("ACPI-SCAN: report create failed"),
    }
    // second copy in a pre-created \acpi\ dir (best effort)
    let dir = uefi::cstr16!("acpi");
    let copy = uefi::cstr16!("acpi\\scan.txt");
    if let Ok(h) = root.open(dir, uefi::proto::media::file::FileMode::Read, uefi::proto::media::file::FileAttribute::empty()) {
        let _ = h; // dir handle merely proves the directory exists
        match root.open(copy, uefi::proto::media::file::FileMode::CreateReadWrite, uefi::proto::media::file::FileAttribute::empty())
            .ok()
            .and_then(|h| h.into_regular_file())
        {
            Some(mut f) => {
                if f.write(rep.as_bytes()).is_ok() {
                    let _ = f.flush();
                    info!("ACPI-SCAN: report copy written, \\acpi\\scan.txt");
                }
            }
            None => {}
        }
    }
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

// ---------------------------------------------------------------------------
// descriptor-free WRITE tier (mode all / D3 / GC6 and tx.ini all / D3 / GC6)
// ---------------------------------------------------------------------------

/// Same-boot scan -> classify -> no-op patch. No descriptor file and no
/// table hash pin (the machine is new); the safety boundary is the
/// strong `_ADR` anchor gate + auto_core caps + verify-all-before-write
/// + read-back + rollback of every table touched in this boot.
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
    };
    info!("ACPI-AUTO: tier armed ({mode_note}; {method_note}): descriptor-free same-boot scan + classify + patch (volatile, replay-per-boot)");
    let Some(gpu) = gpus.first() else {
        info!("ACPI-AUTO: REFUSED: no NVIDIA GPU enumerated - no BDF anchor, zero table writes");
        return;
    };
    let gpu_bus = gpu.bus as u16;
    let Some(cands) = collect_candidates() else {
        info!("ACPI-AUTO: no RSDP/table tree - nothing to patch");
        return;
    };
    info!("ACPI-AUTO: {} candidate DSDT/SSDT table(s) walked", cands.len());

    let mut ss = build_scan_set(&cands);
    if ss.degraded > 0 {
        info!(
            "ACPI-AUTO: {}/{} table(s) degraded - lenient tail resync used (conditional-body regions)",
            ss.degraded,
            cands.len()
        );
    }
    // Table hashes into the log (evidence record) - same data as scan tier.
    for (i, t) in ss.scans.iter().enumerate() {
        let hex = hash_hex(&pc::sha256_of(&t.buf));
        info!(
            "ACPI-AUTO: TABLE[{i}] {} sha256 {hex} len={}",
            table_ident(t),
            t.buf.len()
        );
    }

    let plan = crate::acpi_auto_core::plan_auto_with_method(
        &mut ss.scans,
        gpu_bus,
        plan_mode,
        patch_method,
        arm_seg,
    );
    info!(
        "ACPI-AUTO: {} target(s) proposed, {} note(s)",
        plan.targets.len(),
        plan.notes.len()
    );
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

    // Apply one table at a time; any read-back failure rolls back EVERY
    // table touched in this boot (cross-table transaction).
    let mut applied: Vec<usize> = Vec::new();
    for (pi, tp) in plan.tables.iter().enumerate() {
        let ti = tp.table;
        let ci = ss.scan_cand[ti];
        let c = &cands[ci];
        let ident = table_ident(&ss.scans[ti]);
        let old_hash = hash_str(&pc::sha256_of(unsafe { tbl_slice(c.ptr, c.len) }));
        let sig: [u8; 4] = unsafe { core::ptr::read(c.ptr as *const [u8; 4]) };
        pc::apply(unsafe { tbl_slice_mut(c.ptr, c.len) }, &tp.edits);
        let live = unsafe { tbl_slice(c.ptr, c.len) };
        if let Err(e) = pc::verify_applied(live, &sig, &tp.edits) {
            let mut rb_ok = true;
            pc::rollback(unsafe { tbl_slice_mut(c.ptr, c.len) }, &tp.edits);
            let restored = unsafe { tbl_slice(c.ptr, c.len) };
            if !(pc::verify_edits(restored, &tp.edits).is_ok() && pc::checksum_ok(restored)) {
                rb_ok = false;
            }
            for &api in applied.iter().rev() {
                let ptp = &plan.tables[api];
                let pti = ptp.table;
                let pci = ss.scan_cand[pti];
                let pcnd = &cands[pci];
                pc::rollback(unsafe { tbl_slice_mut(pcnd.ptr, pcnd.len) }, &ptp.edits);
                let prest = unsafe { tbl_slice(pcnd.ptr, pcnd.len) };
                if !(pc::verify_edits(prest, &ptp.edits).is_ok() && pc::checksum_ok(prest)) {
                    rb_ok = false;
                }
            }
            let n = applied.len() + 1;
            if rb_ok {
                info!("ACPI-AUTO: FAIL {ident}: {e:?} read-back failed - rolled back all {n} table(s) (rollback verified) - this boot is NOT patched");
            } else {
                info!("ACPI-AUTO: FAIL {ident}: {e:?} read-back failed AND rollback did not verify - the OS chain receives a table in unknown state");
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

fn run_patch(descs: Vec<Desc>) {
    info!("ACPI-PATCH: WRITE arm: pinned in-memory ACPI table patches before the OS chain (volatile, replay-per-boot)");
    info!(
        "ACPI-PATCH: {} descriptor(s) parsed, {} edit(s) total",
        descs.len(),
        descs.iter().map(|d| d.edits.len()).sum::<usize>()
    );

    let Some(cands) = collect_candidates() else {
        info!("ACPI-PATCH: no RSDP/table tree - nothing to patch");
        return;
    };
    info!("ACPI-PATCH: {} candidate DSDT/SSDT table(s) walked", cands.len());

    let mut pass = 0usize;
    let mut fail = 0usize;
    for d in &descs {
        let ident = format!(
            "{}/{}",
            String::from_utf8_lossy(&d.sig),
            String::from_utf8_lossy(&d.oem_table_id)
        );
        match apply_one(&cands, d, &ident) {
            Ok((old_hash, new_hash)) => {
                pass += 1;
                info!(
                    "ACPI-PATCH: PASS {ident} sha256 {old_hash}->{new_hash}, {} edit(s), verified by read-back",
                    d.edits.len()
                );
            }
            Err(e) => {
                fail += 1;
                info!("ACPI-PATCH: FAIL {ident}: {e:?} - this descriptor did NOT apply");
            }
        }
    }
    if fail == 0 {
        info!(
            "ACPI-PATCH: FINAL {pass}/{} table(s) patched and verified by read-back",
            descs.len()
        );
    } else {
        let total = pass + fail;
        info!("ACPI-PATCH: FINAL {pass}/{total} table(s) patched, {fail} refused/failed - this boot is NOT the fully patched state");
    }
}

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

fn hash_str(h: &[u8; 32]) -> String {
    let mut s = String::new();
    for b in h.iter().take(6) {
        s.push_str(&format!("{b:02x}"));
    }
    s.push_str("..");
    s
}

/// Resolve one descriptor's edits against the LIVE table bytes: Offset
/// specs copy through; Locator specs resolve through the structural
/// scanner into same-length Return(0)+NoOp edits; Call locators resolve
/// an AML standalone zero-arg call statement into a same-length NoOp
/// edit. Fail-closed: any unresolved locator refuses the whole
/// descriptor.
fn resolve_edits(tbl: &[u8], d: &Desc) -> Result<Vec<Edit>, PatchError> {
    let mut out: Vec<Edit> = Vec::new();
    let mut scan_cache: Option<TableScan> = None;
    for (idx, spec) in d.edits.iter().enumerate() {
        match spec {
            EditSpec::Offset(e) => out.push(*e),
            EditSpec::Locator { name, parent, pick } => {
                if scan_cache.is_none() {
                    scan_cache =
                        Some(TableScan::new(tbl.to_vec()).map_err(|_| PatchError::Ambiguous)?);
                }
                let t = scan_cache.as_ref().expect("cached scan");
                let (bs, be) = t
                    .locate_method(name, parent.as_deref(), *pick)
                    .map_err(|_| PatchError::Locator { idx })?;
                let edit = pc::synth_noop_edit(tbl, bs, be)
                    .map_err(|_| PatchError::Locator { idx })?;
                let len = edit.len;
                info!(
                    "ACPI-PATCH:   locator edit {idx}: method {name}{} pick {pick} -> body {bs:#x}..{be:#x} ({} bytes)",
                    parent
                        .as_ref()
                        .map(|p| format!(" in PR {p}"))
                        .unwrap_or_default(),
                    len
                );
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
                    scan_cache =
                        Some(TableScan::new(tbl.to_vec()).map_err(|_| PatchError::Ambiguous)?);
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
                    .map_err(|_| PatchError::Locator { idx })?;
                let bs = site.start;
                let be = site.end;
                let edit = pc::synth_call_noop_edit(tbl, bs, be)
                    .map_err(|_| PatchError::Locator { idx })?;
                let len = edit.len;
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
                out.push(edit);
            }
        }
    }
    Ok(out)
}

fn apply_one(cands: &[Candidate], d: &Desc, ident: &str) -> Result<(String, String), PatchError> {
    // Locate the pinned table. The hash is definitive; the descriptor's
    // sig/OEM-table-id strings are cross-checks for the log only.
    let mut found: Option<&Candidate> = None;
    for c in cands {
        if pc::table_matches(unsafe { tbl_slice(c.ptr, c.len) }, d) {
            if found.is_some() {
                // Two byte-identical tables is a firmware anomaly; refuse
                // rather than guess which one the OS will consume.
                return Err(PatchError::TableNotFound);
            }
            found = Some(c);
        }
    }
    let Some(c) = found else {
        return Err(PatchError::TableNotFound);
    };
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

    for e in &edits {
        info!(
            "ACPI-PATCH:   edit @{:#x}: {} -> {}, read-back ok",
            e.off,
            hex_preview(&e.old[..e.len.min(8)]),
            hex_preview(&e.new[..e.len.min(8)])
        );
    }

    // Apply, then re-read the SAME memory as the only success criterion.
    pc::apply(unsafe { tbl_slice_mut(c.ptr, c.len) }, &edits);
    let live = unsafe { tbl_slice(c.ptr, c.len) };
    if let Err(e) = pc::verify_applied(live, &d.sig, &edits) {
        pc::rollback(unsafe { tbl_slice_mut(c.ptr, c.len) }, &edits);
        let restored = unsafe { tbl_slice(c.ptr, c.len) };
        if pc::verify_edits(restored, &edits).is_ok() && pc::checksum_ok(restored) {
            info!("ACPI-PATCH: read-back FAILED on {ident} - rolled back to the original table (rollback itself verified)");
        } else {
            info!("ACPI-PATCH: read-back FAILED on {ident} AND rollback did not verify - the OS chain receives a table in unknown state");
        }
        return Err(e);
    }
    Ok((old_hash, hash_str(&pc::sha256_of(live))))
}

unsafe fn tbl_slice<'a>(p: *mut u8, len: usize) -> &'a [u8] {
    core::slice::from_raw_parts(p as *const u8, len)
}

unsafe fn tbl_slice_mut<'a>(p: *mut u8, len: usize) -> &'a mut [u8] {
    core::slice::from_raw_parts_mut(p, len)
}

/// Walk RSDP -> XSDT/RSDT collecting DSDT/SSDT entries, plus the
/// FACP->DSDT fallback (the DSDT is normally not a tree entry - see
/// acpi_dump::dump_tree for the field offsets).
fn collect_candidates() -> Option<Vec<Candidate>> {
    let rsdp = find_rsdp()?;
    let sig = unsafe { tbl_slice(rsdp as *mut u8, 8) };
    if sig != b"RSD PTR " {
        return None;
    }
    let rev = unsafe { *(rsdp as *const u8).add(15) };
    let rsdt = read_u32(unsafe { rsdp.add(16) });
    let (tree, width) = if rev >= 2 {
        let xsdt = read_u64(unsafe { rsdp.add(24) });
        if xsdt != 0 {
            (xsdt as *const u8, 8usize)
        } else if rsdt != 0 {
            (rsdt as *const u8, 4)
        } else {
            return None;
        }
    } else if rsdt != 0 {
        (rsdt as *const u8, 4)
    } else {
        return None;
    };

    let mut out = Vec::new();
    let len = read_u32(unsafe { tree.add(4) }) as usize;
    if !(36..=MAX_TABLE).contains(&len) {
        return Some(out);
    }
    let n = ((len - 36) / width).min(MAX_TABLES);

    let mut facp: Option<*const u8> = None;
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
        let t = entry as *mut u8;
        let s = unsafe { tbl_slice(t, 4) };
        if s == b"FACP" {
            facp = Some(t as *const u8);
        }
        if s != b"DSDT" && s != b"SSDT" {
            continue;
        }
        if s == b"DSDT" {
            saw_dsdt = true;
        }
        push_candidate(&mut out, t);
    }

    if !saw_dsdt {
        if let Some(f) = facp {
            let flen = read_u32(unsafe { f.add(4) }) as usize;
            let d32 = read_u32(unsafe { f.add(40) });
            let xd = if flen >= 148 { read_u64(unsafe { f.add(140) }) } else { 0 };
            let d = if xd != 0 { xd } else { d32 as u64 };
            if d != 0 {
                let t = d as *mut u8;
                if unsafe { tbl_slice(t, 4) } == b"DSDT" {
                    push_candidate(&mut out, t);
                }
            }
        }
    }
    Some(out)
}

fn push_candidate(out: &mut Vec<Candidate>, t: *mut u8) {
    let len = read_u32(unsafe { t.add(4) }) as usize;
    if !(36..=MAX_TABLE).contains(&len) {
        return;
    }
    if checksum(t as *const u8, len) != 0 {
        info!("ACPI-PATCH: candidate @{:p} len={len} has a BAD checksum - skipped", t);
        return;
    }
    out.push(Candidate { ptr: t, len });
}
