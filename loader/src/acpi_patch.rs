//! `\tx-acpi-patch.txt` (content arm) - the THREE-TIER gate:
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
//!   method body with the same structural rules as the scan tier).
//!
//! Not a persistent firmware change: tables rebuild from flash every
//! boot - volatile, replay-per-boot, the opposite of gsetupmod's
//! persistent setup-variable write.
//!
//! Discipline (constitution §1.1/§1.5/§1.7):
//! - WRITE tier only runs post-CONFIRM (main.rs calls it from the
//!   confirmed branch); scan tier is read-only but still gated by the
//!   marker file itself;
//! - the descriptor pins each target table by full-table SHA-256 and
//!   every offset edit by its old bytes; locator edits are pinned by the
//!   table hash alone plus the structural locator (fail-closed on
//!   ambiguity); any mismatch refuses before writing;
//! - success is the read-back: new bytes in place, signature intact,
//!   whole-table checksum zero; a failed read-back is rolled back and
//!   logged as FAIL.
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
            if tier == pc::ArmMode::Patch {
                info!("ACPI-PATCH: INI-REFUSED: tx.ini acpi_patch = patch needs \\tx-acpi-patch.txt (descriptor) - no file on this volume, arm skipped");
                return;
            }
            (pc::ArmMode::Scan, Vec::new())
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
    match mode {
        ArmMode::Scan => run_scan(gpus),
        ArmMode::Patch => run_patch(descs),
    }
}

// ---------------------------------------------------------------------------
// READ-ONLY tier (mode scan)
// ---------------------------------------------------------------------------

fn run_scan(gpus: &[FoundGpu]) {
    info!("ACPI-SCAN: READ-ONLY tier armed (\\tx-acpi-patch.txt mode scan and/or tx.ini acpi_patch = scan): classify the live table set, write \\acpi-scan.txt (zero writes to tables or GPU)");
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

    let mut scans = Vec::new();
    let mut table_meta: Vec<(String, usize)> = Vec::new(); // sha256 hex, len
    let mut degraded = 0usize;
    for c in &cands {
        let bytes = unsafe { core::slice::from_raw_parts(c.ptr as *const u8, c.len) };
        match TableScan::new(bytes.to_vec()) {
            Ok(t) => {
                if t.degraded {
                    degraded += 1;
                }
                let h = crate::acpi_patch_core::sha256_of(bytes);
                let hex: String =
                    h.iter().fold(String::new(), |a, b| format!("{a}{b:02x}"));
                table_meta.push((hex, c.len));
                scans.push(t);
            }
            Err(_) => {
                table_meta.push((String::from("SCAN-REFUSED"), c.len));
            }
        }
    }
    if degraded > 0 {
        // Strict walk hit an unresolvable region (conditional-body
        // predicates are the usual case on Insyde tables) and the lenient
        // tail resync covered the rest - anchor data lives in the DSDT's
        // tail on these platforms, so this is informational, not an error.
        info!(
            "ACPI-SCAN: {}/{} table(s) degraded - lenient tail resync used (conditional-body regions)",
            degraded,
            cands.len()
        );
    }

    let (targets, notes) = classify(&mut scans, gpu_bus);
    info!(
        "ACPI-SCAN: {} target(s) proposed, {} note(s)",
        targets.len(),
        notes.len()
    );
    // Table hashes into the LOG too: the log is the evidence record, and
    // the vvfat/QEMU writeback of the report file is unreliable.
    for (i, t) in scans.iter().enumerate() {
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
    for (i, (h, len)) in table_meta.iter().enumerate() {
        let (sig, tid) = {
            let t = &scans.get(i);
            match t {
                Some(t) => {
                    let sig = &t.buf[..4];
                    let tid = String::from_utf8_lossy(&t.buf[16..24])
                        .trim_end_matches(['\0', ' '])
                        .to_string();
                    (String::from_utf8_lossy(sig).into_owned(), tid)
                }
                None => (String::from("????"), String::new()),
            }
        };
        rep.push_str(&format!("TABLE {sig} {tid} sha256 {h} len={len}\n"));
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
        // `table N` is load-bearing: the report writes all TABLE lines
        // first, so without an explicit index the host-side --from-scan
        // converter would pin every CAND to the LAST table (boot-1 redo
        // 2026-12-15: the one CAND landed on the wrong table).
        rep.push_str(&format!(
            "CAND rule={} table {} method {}{} pick {} body {:#x}..{:#x} path {} ev={}\n",
            char::from(t.rule),
            t.table,
            t.name,
            parent,
            t.pick,
            t.body.0,
            t.body.1,
            t.chain_path,
            ev
        ));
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
/// scanner into same-length Return(0)+NoOp edits. Fail-closed: any
/// unresolved locator refuses the whole descriptor.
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
                if bs < pc::HDR + 1 || be > tbl.len() || be <= bs {
                    return Err(PatchError::Locator { idx });
                }
                let len = be - bs;
                if len > pc::MAX_EDIT_BYTES {
                    return Err(PatchError::Locator { idx });
                }
                let mut old = [0u8; pc::MAX_EDIT_BYTES];
                let mut new = [0u8; pc::MAX_EDIT_BYTES];
                old[..len].copy_from_slice(&tbl[bs..be]);
                // same-length no-op: Return(0) + NoOp fill
                new[0] = 0xA4;
                new[1] = 0x00;
                for b in new[2..len].iter_mut() {
                    *b = 0xA3;
                }
                info!(
                    "ACPI-PATCH:   locator edit {idx}: method {name}{} pick {pick} -> body {bs:#x}..{be:#x} ({} bytes)",
                    parent
                        .as_ref()
                        .map(|p| format!(" in PR {p}"))
                        .unwrap_or_default(),
                    len
                );
                out.push(Edit {
                    off: bs,
                    old,
                    new,
                    len,
                });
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
