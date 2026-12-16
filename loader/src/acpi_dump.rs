//! Raw firmware ACPI table dump helper (DSDT + every SSDT to `\acpi\`
//! on the stick, plus a keyword index). Called by the scan tier
//! (`acpi_patch::run_scan`) after CONFIRM=Proceed; there is no separate
//! control arm/marker for it since 2026-12-16.
//!
//! Why this exists: the relock family ends in arguments about who owns the
//! dGPU's power. The concrete answer lives in the platform AML - does the
//! root port's device have a `_PR3` power resource, are `_ON`/`_OFF`
//! idempotent, which GPIO carries PERST# (FAQ chapter `#relock`, section
//! "who actually cuts the power"). Reading AML needs a decompiler, which a
//! UEFI app has no business embedding: this dumps raw bytes and marks the
//! offsets where the interesting names occur, so `iasl -d` on a dev box
//! gives the answer.
//!
//! Purely read-only: no GPU, no writes outside `\acpi\`, no effect on the
//! transaction. Absent marker = one log line and return.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use log::info;
use uefi::proto::media::file::{Directory, File, FileAttribute, FileMode};
use uefi::table::cfg::ConfigTableEntry;
use uefi::{cstr16, CStr16};

const OUT_DIR: &CStr16 = cstr16!(r"\acpi");

/// Per-table and total caps: AML tables are a few hundred KiB at most;
/// anything bigger is a broken header, and the stick is FAT32.
const MAX_TOTAL: usize = 8 * 1024 * 1024;
const MAX_TABLES: usize = 256;
/// Memory-map descriptor cap for physical-range validation (same order as
/// platform.rs's snapshot cap).
const MAX_MEMMAP_DESCRIPTORS: usize = 65_536;

/// Q93A follow-up: snapshot of readable RAM ranges from the UEFI memory map.
/// Every firmware pointer we dereference (RSDP, XSDT/RSDT, tree entries,
/// FACP DSDT pointer, table bodies) must lie wholly inside one of these
/// ranges before any byte is read. Unavailable map => all checks refuse
/// (fail-closed).
pub(crate) struct AcpiMemMap {
    readable: Vec<(u64, u64)>,
    pub(crate) available: bool,
}

impl AcpiMemMap {
    pub(crate) fn snapshot() -> Self {
        use uefi::mem::memory_map::{MemoryMap as _, MemoryType};
        let Ok(mmap) = uefi::boot::memory_map(MemoryType::BOOT_SERVICES_DATA) else {
            return Self {
                readable: Vec::new(),
                available: false,
            };
        };
        let mut ranges: Vec<(u64, u64)> = Vec::new();
        let mut count = 0usize;
        for d in mmap.entries() {
            count += 1;
            if count > MAX_MEMMAP_DESCRIPTORS {
                return Self {
                    readable: Vec::new(),
                    available: false,
                };
            }
            let Some(len) = (d.page_count as u64).checked_mul(4096) else {
                continue;
            };
            if len == 0 {
                continue;
            }
            let Some(end) = d.phys_start.checked_add(len) else {
                continue;
            };
            let is_readable = matches!(
                d.ty,
                MemoryType::CONVENTIONAL
                    | MemoryType::ACPI_RECLAIM
                    | MemoryType::ACPI_NON_VOLATILE
                    | MemoryType::RUNTIME_SERVICES_CODE
                    | MemoryType::RUNTIME_SERVICES_DATA
                    | MemoryType::LOADER_CODE
                    | MemoryType::LOADER_DATA
                    | MemoryType::BOOT_SERVICES_CODE
                    | MemoryType::BOOT_SERVICES_DATA
            );
            if is_readable {
                ranges.push((d.phys_start, end));
            }
        }
        if count == 0 {
            return Self {
                readable: Vec::new(),
                available: false,
            };
        }
        ranges.sort_unstable();
        let mut merged: Vec<(u64, u64)> = Vec::new();
        for (s, e) in ranges {
            if let Some(last) = merged.last_mut() {
                if s <= last.1 {
                    if e > last.1 {
                        last.1 = e;
                    }
                    continue;
                }
            }
            merged.push((s, e));
        }
        Self {
            readable: merged,
            available: true,
        }
    }

    pub(crate) fn range_ok(&self, addr: u64, len: usize) -> bool {
        if !self.available {
            return false;
        }
        if len == 0 {
            return true;
        }
        let Ok(len) = u64::try_from(len) else {
            return false;
        };
        let Some(end) = addr.checked_add(len) else {
            return false;
        };
        self.readable
            .iter()
            .any(|&(s, e)| addr >= s && end <= e)
    }

    pub(crate) fn ptr_ok(&self, p: *const u8, len: usize) -> bool {
        self.range_ok(p as usize as u64, len)
    }
}

/// Names that decide the power-ownership question. AML pads short names
/// with `_`, so `_ON` really is on disk as `_ON_`.
const NEEDLES: [&[u8]; 14] = [
    b"_PR3", b"_ON_", b"_OFF", b"PRST", b"_ADR", b"_HID", b"_CID", b"GPIO", b"_DSM", b"_STA",
    b"_PS0", b"_PS3", b"_PXM", b"_DOD",
];

/// Q91A: invalidate a previous boot's dump index when this boot cannot
/// produce a complete one. Does not delete old AML (FAT delete-hostile);
/// overwrites index.txt with a marker host tooling rejects.
fn write_dump_failed(reason: &str) {
    let mut msg = String::from("# DUMP-FAILED: ");
    msg.push_str(reason);
    msg.push('\n');
    let mut fs = match uefi::boot::get_image_file_system(uefi::boot::image_handle()) {
        Ok(fs) => fs,
        Err(_) => {
            info!("ACPI-DUMP: WARNING: failed to write DUMP-FAILED marker (fs unavailable)");
            return;
        }
    };
    let mut root = match fs.open_volume() {
        Ok(r) => r,
        Err(_) => {
            info!("ACPI-DUMP: WARNING: failed to write DUMP-FAILED marker (open_volume failed)");
            return;
        }
    };
    let mut dir = match root.open(
        OUT_DIR,
        FileMode::CreateReadWrite,
        FileAttribute::DIRECTORY,
    ) {
        Ok(h) => match h.into_directory() {
            Some(d) => d,
            None => {
                info!("ACPI-DUMP: WARNING: failed to write DUMP-FAILED marker (not a directory)");
                return;
            }
        },
        Err(_) => {
            info!("ACPI-DUMP: WARNING: failed to write DUMP-FAILED marker (acpi dir unavailable)");
            return;
        }
    };
    if write_file(&mut dir, cstr16!("index.txt"), msg.as_bytes()).is_err() {
        info!("ACPI-DUMP: WARNING: failed to write DUMP-FAILED marker");
    }
}

/// Dump every DSDT/SSDT reachable from the ACPI config table into
/// `\acpi\` with `index.txt`. Best-effort and read-only (no ACPI table
/// writes); the scan tier calls this as part of its read-only pass.
pub fn dump_tables() {
    info!("ACPI-DUMP: dumping firmware ACPI tables to \\acpi\\ (read-only, scan tier)");

    let Some(rsdp) = find_rsdp() else {
        info!("ACPI-DUMP: no RSDP in the config table - nothing to dump");
        write_dump_failed("no RSDP in the config table");
        return;
    };
    let mem = AcpiMemMap::snapshot();
    if !mem.available {
        info!("ACPI-DUMP: WARNING: UEFI memory map unavailable - pointer validation refused");
        write_dump_failed("UEFI memory map unavailable");
        return;
    }
    // Q93A: strict RSDP validation before trusting any tree pointer:
    // signature + legacy checksum + (rev>=2) extended checksum/length.
    let rsdp_info = match parse_rsdp_strict(rsdp, &mem) {
        Ok(i) => i,
        Err(e) => {
            info!("ACPI-DUMP: WARNING: RSDP refused: {e} - dump aborted");
            write_dump_failed(e);
            return;
        }
    };
    let RsdpInfo { rev, rsdt, xsdt } = rsdp_info;
    if !crate::ultrafast() {
        info!("ACPI-DUMP: RSDP strict validation ok (rev={rev} rsdt={rsdt:#x} xsdt={xsdt:#x})");
    }
    if xsdt != 0 {
        if let Err(e) = dump_tree(xsdt as *const u8, 8, &mem) {
            info!("ACPI-DUMP: XSDT walk stopped: {e}");
            write_dump_failed(e);
        }
    } else if rsdt != 0 {
        if let Err(e) = dump_tree(rsdt as *const u8, 4, &mem) {
            info!("ACPI-DUMP: RSDT walk stopped: {e}");
            write_dump_failed(e);
        }
    } else {
        info!("ACPI-DUMP: both RSDT and XSDT are null");
        write_dump_failed("both RSDT and XSDT are null");
    }
}

pub(crate) struct RsdpInfo {
    pub rev: u8,
    pub rsdt: u32,
    pub xsdt: u64,
}

pub(crate) struct FacpInfo {
    pub len: usize,
    pub dsdt32: u32,
    pub x_dsdt: u64,
}

/// Q93A: strict RSDP validation shared by acpi_dump and acpi_patch.
/// Checks signature, legacy checksum over 20 bytes, and for rev>=2 the
/// length field + extended checksum over the full RSDP. No tree pointer
/// is returned unless every applicable check passed.
pub(crate) fn parse_rsdp_strict(rsdp: *const u8, mem: &AcpiMemMap) -> Result<RsdpInfo, &'static str> {
    if !mem.ptr_ok(rsdp, 20) {
        return Err("RSDP pointer outside readable memory map");
    }
    let sig = read::<8>(rsdp);
    if &sig[..] != b"RSD PTR " {
        return Err("RSDP signature mismatch");
    }
    let rev = unsafe { *rsdp.add(15) };
    if rev >= 2 {
        if !mem.ptr_ok(rsdp, 36) {
            return Err("RSDP extended header outside readable memory map");
        }
        let len = read_u32(unsafe { rsdp.add(20) }) as usize;
        if !(36..=64).contains(&len) {
            return Err("RSDP extended checksum/length bad");
        }
        if !mem.ptr_ok(rsdp, len) {
            return Err("RSDP range outside readable memory map");
        }
    }
    let (legacy_ok, ext_ok, _len) = rsdp_checksum_status(rsdp, rev);
    if !legacy_ok {
        return Err("RSDP legacy checksum bad");
    }
    if rev >= 2 && ext_ok != Some(true) {
        return Err("RSDP extended checksum/length bad");
    }
    let rsdt = read_u32(unsafe { rsdp.add(16) });
    let xsdt = if rev >= 2 {
        read_u64(unsafe { rsdp.add(24) })
    } else {
        0
    };
    Ok(RsdpInfo { rev, rsdt, xsdt })
}

/// Q93A: strict table-of-tables validation (signature, length, entry-width
/// alignment, checksum) before any entry is dereferenced. Physical range
/// checks run against the UEFI memory map before every read.
pub(crate) fn validate_table_tree(
    tree: *const u8,
    width: usize,
    mem: &AcpiMemMap,
) -> Result<usize, &'static str> {
    if width != 4 && width != 8 {
        return Err("table tree width invalid");
    }
    if !mem.ptr_ok(tree, 36) {
        return Err("table tree pointer outside readable memory map");
    }
    let expected: &[u8] = if width == 8 { b"XSDT" } else { b"RSDT" };
    let sig = read::<4>(tree);
    if &sig[..] != expected {
        return Err("table tree signature mismatch");
    }
    let len = read_u32(unsafe { tree.add(4) }) as usize;
    if !crate::acpi_patch_core::valid_table_len(len) {
        return Err("table tree header length out of range");
    }
    if (len - crate::acpi_patch_core::HDR) % width != 0 {
        return Err("table tree length not a multiple of entry width");
    }
    if !mem.ptr_ok(tree, len) {
        return Err("table tree range outside readable memory map");
    }
    if checksum(tree, len) != 0 {
        return Err("table tree checksum bad");
    }
    Ok(len)
}

/// Q93A: validate FACP header/length/checksum and only then read its DSDT
/// pointers. Requires len >= 44 before reading the 32-bit DSDT field and
/// len >= 148 before reading X_DSDT.
pub(crate) fn validate_facp(
    f: *const u8,
    mem: &AcpiMemMap,
) -> Result<FacpInfo, &'static str> {
    if !mem.ptr_ok(f, 36) {
        return Err("FACP pointer outside readable memory map");
    }
    let sig = read::<4>(f);
    if &sig[..] != b"FACP" {
        return Err("FACP signature mismatch");
    }
    let len = read_u32(unsafe { f.add(4) }) as usize;
    if !crate::acpi_patch_core::valid_table_len(len) {
        return Err("FACP header length out of range");
    }
    if !mem.ptr_ok(f, len) {
        return Err("FACP range outside readable memory map");
    }
    if checksum(f, len) != 0 {
        return Err("FACP checksum bad");
    }
    if len < 44 {
        return Err("FACP too short for DSDT pointer");
    }
    let dsdt32 = read_u32(unsafe { f.add(40) });
    let x_dsdt = if len >= 148 {
        read_u64(unsafe { f.add(140) })
    } else {
        0
    };
    Ok(FacpInfo {
        len,
        dsdt32,
        x_dsdt,
    })
}

pub(crate) fn find_rsdp() -> Option<*const u8> {
    let mut r: *const u8 = core::ptr::null();
    // Two passes so the ACPI 2 RSDP (with XSDT) always wins.
    uefi::system::with_config_table(|entries| {
        for guid in [ConfigTableEntry::ACPI2_GUID, ConfigTableEntry::ACPI_GUID] {
            if !r.is_null() {
                break;
            }
            for e in entries {
                if e.guid == guid && !e.address.is_null() {
                    r = e.address as *const u8;
                    break;
                }
            }
        }
    });
    if r.is_null() { None } else { Some(r) }
}

/// Walk one table-of-tables. `width` is 8 for XSDT, 4 for RSDT.
fn dump_tree(tree: *const u8, width: usize, mem: &AcpiMemMap) -> Result<(), &'static str> {
    let len = validate_table_tree(tree, width, mem)?;
    let total_entries = (len - 36) / width;
    let n = total_entries.min(MAX_TABLES);
    let tree_truncated = total_entries > MAX_TABLES;
    if tree_truncated {
        info!(
            "ACPI-DUMP: WARNING: table tree has {total_entries} entries; only first {MAX_TABLES} processed - later tables omitted"
        );
    }
    if !crate::ultrafast() {
        info!("ACPI-DUMP: tree len={len} entries={n}");
    }

    let mut fs = uefi::boot::get_image_file_system(uefi::boot::image_handle())
        .map_err(|_| "image filesystem unavailable")?;
    let mut root = fs.open_volume().map_err(|_| "open_volume failed")?;
    // CreateReadWrite + DIRECTORY on open == mkdir; an existing directory
    // opens the same way, so the marker can be run repeatedly.
    let mut dir = root
        .open(OUT_DIR, FileMode::CreateReadWrite, FileAttribute::DIRECTORY)
        .map_err(|_| "acpi directory unavailable")?
        .into_directory()
        .ok_or("acpi path is not a directory")?;
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut total_truncated = false;
    let mut written: Vec<String> = Vec::new();
    let mut markers: Vec<String> = Vec::new();

    let mut facp: Option<FacpInfo> = None;
    let mut saw_facp = false;
    let mut saw_dsdt = false;

    for i in 0..n {
        let entry = unsafe {
            let p = tree.add(36 + i * width);
            if width == 8 { read_u64(p) } else { read_u32(p) as u64 }
        };
        if entry == 0 {
            continue;
        }
        if !mem.range_ok(entry, 36) {
            info!("ACPI-DUMP: WARNING: entry[{i}]={entry:#x} pointer outside readable memory map - skipped");
            markers.push(format!(
                "# SKIPPED entry[{i}] @{entry:#x} (pointer outside readable memory map)"
            ));
            continue;
        }
        let t = entry as *const u8;
        let sig = read::<4>(t);
        let (sig_s, sig_changed) =
            crate::acpi_patch_core::sanitize_meta_ascii(&sig);
        if !crate::ultrafast() {
            info!("ACPI-DUMP: entry[{i}]={entry:#x} sig={sig_s}");
        }
        if sig_changed {
            info!("ACPI-DUMP: WARNING: entry[{i}] signature has non-printable bytes - sanitized in index/log");
        }
        if &sig[..] == b"FACP" {
            match validate_facp(t, mem) {
                Ok(fi) => {
                    facp = Some(fi);
                    saw_facp = true;
                }
                Err(e) => {
                    info!("ACPI-DUMP: WARNING: FACP refused: {e} - dump aborted");
                    return Err(e);
                }
            }
        }
        if &sig[..] != b"DSDT" && &sig[..] != b"SSDT" {
            continue;
        }
        if &sig[..] == b"DSDT" {
            saw_dsdt = true;
        }
        dump_table(
            &mut dir,
            t,
            sig,
            &mut out,
            &mut total,
            &mut total_truncated,
            &mut written,
            &mut markers,
            mem,
        );
    }

    // The DSDT is normally NOT an XSDT entry: the FACP carries its address
    // in the DSDT (offset 140, 32-bit) / X_DSDT (148, 64-bit) fields. Follow
    // it when the tree did not hand us one.
    if !saw_dsdt {
        match facp {
            None => {
                info!("ACPI-DUMP: no FACP in the tree - DSDT address unknown");
                markers.push(String::from(
                    "# MISSING-DSDT: no DSDT in the table tree and no FACP",
                ));
            }
            Some(fi) => {
                let flen = fi.len;
                let d32 = fi.dsdt32;
                let xd = fi.x_dsdt;
                let d = if xd != 0 { xd } else { d32 as u64 };
                if !crate::ultrafast() {
                    info!("ACPI-DUMP: FACP len={flen} dsdt32={d32:#x} x_dsdt={xd:#x}");
                }
                if d == 0 {
                    info!("ACPI-DUMP: FACP has no DSDT pointer (firmware may build it later)");
                    markers.push(String::from(
                        "# MISSING-DSDT: FACP has no DSDT pointer",
                    ));
                } else if !mem.range_ok(d, 36) {
                    info!("ACPI-DUMP: WARNING: FACP DSDT pointer {d:#x} outside readable memory map");
                    markers.push(format!(
                        "# MISSING-DSDT: FACP DSDT pointer {d:#x} outside readable memory map"
                    ));
                } else {
                    let t = d as *const u8;
                    let sig = read::<4>(t);
                    if &sig[..] == b"DSDT" {
                        dump_table(
                            &mut dir,
                            t,
                            sig,
                            &mut out,
                            &mut total,
                            &mut total_truncated,
                            &mut written,
                            &mut markers,
                            mem,
                        );
                    } else {
                        let (sig_s, _) =
                            crate::acpi_patch_core::sanitize_meta_ascii(&sig);
                        info!("ACPI-DUMP: FACP DSDT pointer {d:#x} holds {sig_s}, not DSDT");
                        markers.push(format!(
                            "# MISSING-DSDT: FACP DSDT pointer {d:#x} holds {sig_s}, not DSDT"
                        ));
                    }
                }
            }
        }
    }
    if !saw_facp {
        info!("ACPI-DUMP: WARNING: no FACP in the table tree - dump lacks firmware power metadata");
        markers.push(String::from(
            "# MISSING-FACP: no FACP in the table tree",
        ));
    }

    // Q61/Q100A: remove stale dsdt.aml and ssdt-XX.aml files from an older
    // dump, and record a boot-local manifest in index.txt. Files that cannot
    // be deleted stay listed as STALE so host tooling can refuse a blind
    // directory glob.
    let (stale_failed, enum_ok) = cleanup_stale_tables(&mut dir, &written);
    let mut index = Vec::new();
    index.extend_from_slice(
        b"# ACPI table dump (scan tier). Raw AML; decompile on a dev box:\n\
          #   iasl -d dsdt.aml ssdt-*.aml\n\
          # Index lines: <SIG> len=.. checksum=ok|BAD <file> creator=.. then\n\
          # NAME=hits@offset for every keyword found. _PR3 on the root port's\n\
          # device means a power resource exists; check whether _ON/_OFF are idempotent.\n\
          # BOOT-LOCAL manifest (only listed table files belong to this dump):\n",
    );
    for name in &written {
        index.extend_from_slice(b"# manifest: ");
        index.extend_from_slice(name.as_bytes());
        index.push(b'\n');
    }
    if !enum_ok {
        index.extend_from_slice(
            b"# STALE-UNKNOWN: directory enumeration failed - non-manifest files may remain\n",
        );
    }
    for name in &stale_failed {
        index.extend_from_slice(b"# STALE ");
        index.extend_from_slice(name.as_bytes());
        index.extend_from_slice(b" (delete failed - do not use)\n");
    }
    for m in &markers {
        index.extend_from_slice(m.as_bytes());
        index.push(b'\n');
    }
    if total_truncated {
        index.extend_from_slice(
            b"# TRUNCATED: total cap MAX_TOTAL (8 MiB) reached - later tables omitted\n",
        );
        info!("ACPI-DUMP: WARNING: total cap MAX_TOTAL (8 MiB) reached - later tables omitted (dump truncated)");
    }
    if tree_truncated {
        index.extend_from_slice(
            format!(
                "# TRUNCATED: table tree has {total_entries} entries; only first {MAX_TABLES} processed - later tables omitted\n"
            )
            .as_bytes(),
        );
        info!(
            "ACPI-DUMP: WARNING: table tree truncated at MAX_TABLES ({MAX_TABLES}) - later tables omitted (dump truncated)"
        );
    }
    let no_tables = written.is_empty();
    if no_tables {
        index.extend_from_slice(b"# DUMP-FAILED: no tables written\n");
        info!("ACPI-DUMP: WARNING: no tables written - index marked DUMP-FAILED");
    }
    index.extend_from_slice(&out);
    write_file(&mut dir, cstr16!("index.txt"), &index).map_err(|_| "index write failed")?;
    let suffix = if no_tables {
        " (FAILED: no tables)"
    } else if total_truncated || tree_truncated {
        " (truncated)"
    } else {
        ""
    };
    info!(
        "ACPI-DUMP: done, {} bytes of AML written to \\acpi\\{suffix}",
        total
    );
    Ok(())
}

/// Validate and write one table. Failures are recorded in the index and do
/// not abort the walk - a broken SSDT must not cost us the DSDT.
fn dump_table(
    dir: &mut Directory,
    t: *const u8,
    sig: [u8; 4],
    out: &mut Vec<u8>,
    total: &mut usize,
    total_truncated: &mut bool,
    written: &mut Vec<String>,
    markers: &mut Vec<String>,
    mem: &AcpiMemMap,
) {
    let (sig_s, sig_changed) = crate::acpi_patch_core::sanitize_meta_ascii(&sig);
    if sig_changed {
        info!("ACPI-DUMP: WARNING: table signature contains non-printable bytes - sanitized in index");
    }
    if !mem.ptr_ok(t, 36) {
        let mut l = line_head(&sig, 0, "BAD");
        l.push_fmt(format_args!(" SKIPPED (pointer outside readable memory map)"));
        push_line(out, &l);
        markers.push(format!(
            "# SKIPPED {sig_s} (pointer outside readable memory map)"
        ));
        return;
    }
    let len = read_u32(unsafe { t.add(4) }) as usize;
    // Length validation MUST precede any body read or checksum walk:
    // checksum(t, len) with an out-of-range header length would read past
    // the table / overflow before the SKIPPED branch could run.
    if !crate::acpi_patch_core::valid_table_len(len) {
        let mut l = line_head(&sig, len, "BAD");
        l.push_fmt(format_args!(" SKIPPED (length out of range)"));
        push_line(out, &l);
        markers.push(format!(
            "# SKIPPED {sig_s} len={len} (length out of range)"
        ));
        return;
    }
    if !mem.ptr_ok(t, len) {
        let mut l = line_head(&sig, len, "BAD");
        l.push_fmt(format_args!(" SKIPPED (range outside readable memory map)"));
        push_line(out, &l);
        markers.push(format!(
            "# SKIPPED {sig_s} len={len} (range outside readable memory map)"
        ));
        return;
    }
    let ok = if checksum(t, len) == 0 { "ok" } else { "BAD" };
    let mut l = line_head(&sig, len, ok);
    let (name, idx) = if &sig[..] == b"DSDT" {
        (cstr16!("dsdt.aml"), usize::MAX)
    } else {
        ssdt_name()
    };
    let file_name = if idx == usize::MAX {
        String::from("dsdt.aml")
    } else {
        format!("ssdt-{idx:02x}.aml")
    };
    l.push_fmt(format_args!(" {file_name}"));
    // Creator id at +28 ("INTL" and friends) tells us whose AML this is;
    // the body starts at +36.
    let creator = read::<4>(unsafe { t.add(28) });
    if creator.iter().all(|b| b.is_ascii_graphic()) {
        l.push_fmt(format_args!(" creator={}", core::str::from_utf8(&creator).unwrap_or("")));
    }
    if *total + len > MAX_TOTAL {
        *total_truncated = true;
        l.push_fmt(format_args!(" SKIPPED (total cap reached)"));
        push_line(out, &l);
        markers.push(format!(
            "# SKIPPED {sig_s} len={len} {file_name} (total cap reached)"
        ));
        return;
    }
    let hay = unsafe { core::slice::from_raw_parts(t, len) };
    // Header is 36 bytes; only the body can carry names.
    for n in NEEDLES {
        let (hits, first) = scan(&hay[36..], n);
        if hits > 0 {
            l.push_fmt(format_args!(
                " {}={hits}@{:#x}",
                core::str::from_utf8(n).unwrap_or("?"),
                first + 36
            ));
        }
    }
    match write_file(dir, name, hay) {
        Ok(()) => {
            *total += len;
            l.push_fmt(format_args!(" written"));
            written.push(file_name);
        }
        Err(e) => {
            l.push_fmt(format_args!(" WRITE FAILED ({e})"));
            markers.push(format!("# WRITE-FAILED {file_name} ({e})"));
        }
    }
    push_line(out, &l);
}

/// True for the dump's generated SSDT filenames (`ssdt-XX.aml`).
fn is_ssdt_dump_name(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 11
        && b.starts_with(b"ssdt-")
        && b.ends_with(b".aml")
        && b[5].is_ascii_hexdigit()
        && b[6].is_ascii_hexdigit()
}

/// True for any filename owned by the dump (dsdt.aml or ssdt-XX.aml).
fn is_dump_table_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("dsdt.aml") || is_ssdt_dump_name(name)
}

/// Enumerate `\acpi\` and delete dump-owned table files (dsdt.aml and
/// ssdt-XX.aml) not written by this boot's dump. Returns
/// (failed-to-delete names, enumeration_ok).
fn cleanup_stale_tables(
    dir: &mut Directory,
    keep: &[String],
) -> (Vec<String>, bool) {
    if dir.reset_entry_readout().is_err() {
        return (Vec::new(), false);
    }
    let mut stale: Vec<String> = Vec::new();
    loop {
        match dir.read_entry_boxed() {
            Ok(Some(info)) => {
                let name = String::from_utf16_lossy(info.file_name().to_u16_slice());
                if is_dump_table_name(&name)
                    && !keep.iter().any(|k| k.eq_ignore_ascii_case(&name))
                    && !stale.iter().any(|s| s == &name)
                {
                    stale.push(name);
                }
            }
            Ok(None) => break,
            Err(_) => return (stale, false),
        }
    }
    let mut failed: Vec<String> = Vec::new();
    for name in stale {
        let Ok(cname) = uefi::CString16::try_from(name.as_str()) else {
            failed.push(name);
            continue;
        };
        let deleted = match dir.open(&cname, FileMode::ReadWrite, FileAttribute::empty()) {
            Ok(h) => match h.into_regular_file() {
                Some(f) => f.delete().is_ok(),
                None => false,
            },
            Err(_) => false,
        };
        if deleted {
            info!("ACPI-DUMP: removed stale {name}");
        } else {
            failed.push(name);
        }
    }
    (failed, true)
}

/// Index lines are newline-terminated; without it every entry ran together
/// on the first field run.
fn push_line(out: &mut Vec<u8>, l: &Line) {
    out.extend_from_slice(l.as_bytes());
    out.push(b'\n');
}

/// `ssdt-NN.aml` built at compile time is not possible per index, so render
/// into a static buffer per call. Also returns the index for the index line.
/// The name is RELATIVE to the open `\acpi` directory handle (a full
/// `\acpi\...` path does not resolve there) - that mistake made every SSDT
/// write fail on the first field run.
fn ssdt_name() -> (&'static CStr16, usize) {
    use core::sync::atomic::{AtomicU16, Ordering};
    static SLOT: AtomicU16 = AtomicU16::new(0);
    // One name slot per call site is enough for the sequential walk; the
    // write happens before the next call renders the next name.
    const HEX: &[u8; 16] = b"0123456789abcdef";
    // Safety: single-threaded boot services, and the buffer is only read
    // inside the same call chain before the next render.
    static mut BUF: [u16; 17] = [0; 17];
    let n = SLOT.fetch_add(1, Ordering::Relaxed) as usize;
    // 12 units = 11 chars + the NUL that `[0u16; 12]` leaves at the end.
    let mut b = [0u16; 12];
    let s = r"ssdt-";
    for (k, ch) in s.bytes().enumerate() {
        b[k] = ch as u16;
    }
    b[5] = HEX[(n >> 4) & 0xf] as u16;
    b[6] = HEX[n & 0xf] as u16;
    b[7] = b'.' as u16;
    b[8] = b'a' as u16;
    b[9] = b'm' as u16;
    b[10] = b'l' as u16;
    // Write through a raw pointer: no `static mut` reference is taken, so
    // the borrow cannot overlap with the next render.
    let sp = core::ptr::addr_of_mut!(BUF) as *mut u16;
    let cs = unsafe {
        for (k, v) in b.iter().enumerate() {
            core::ptr::write(sp.add(k), *v);
        }
        CStr16::from_u16_with_nul_unchecked(core::slice::from_raw_parts(sp, b.len()))
    };
    (cs, n)
}

fn write_file(dir: &mut Directory, name: &CStr16, data: &[u8]) -> Result<(), &'static str> {
    crate::file_verified::write_verified(dir, name, data, "ACPI-DUMP")
}

fn scan(hay: &[u8], needle: &[u8]) -> (usize, usize) {
    let mut hits = 0;
    let mut first = 0;
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        if &hay[i..i + needle.len()] == needle {
            if hits == 0 {
                first = i;
            }
            hits += 1;
        }
        i += 1;
    }
    (hits, first)
}

/// Q90A: RSDP has two checksums. The legacy byte (+8) covers the first
/// 20 bytes; ACPI 2+ adds an extended checksum (+32) covering the full
/// length field at +20. Returns (legacy_ok, extended_ok, length);
/// extended_ok is None for revision < 2.
pub(crate) fn rsdp_checksum_status(
    rsdp: *const u8,
    rev: u8,
) -> (bool, Option<bool>, usize) {
    let legacy_ok = checksum(rsdp, 20) == 0;
    if rev < 2 {
        return (legacy_ok, None, 20);
    }
    let len = read_u32(unsafe { rsdp.add(20) }) as usize;
    if !(36..=64).contains(&len) {
        return (legacy_ok, Some(false), len);
    }
    (legacy_ok, Some(checksum(rsdp, len) == 0), len)
}

pub(crate) fn checksum(p: *const u8, len: usize) -> u8 {
    let mut sum = 0u8;
    for i in 0..len {
        sum = sum.wrapping_add(unsafe { *p.add(i) });
    }
    sum
}

fn read<const N: usize>(p: *const u8) -> [u8; N] {
    let mut b = [0u8; N];
    for (i, slot) in b.iter_mut().enumerate() {
        *slot = unsafe { *p.add(i) };
    }
    b
}

pub(crate) fn read_u32(p: *const u8) -> u32 {
    u32::from_le_bytes(read::<4>(p))
}

pub(crate) fn read_u64(p: *const u8) -> u64 {
    let lo = read_u32(p) as u64;
    let hi = read_u32(unsafe { p.add(4) }) as u64;
    lo | (hi << 32)
}

/// Tiny append-only formatter (no `alloc::format!` in no_std without a
/// formatter allocation, and these lines are built in a loop).
struct Line {
    buf: [u8; 320],
    len: usize,
}

impl Line {
    fn push_fmt(&mut self, args: core::fmt::Arguments<'_>) {
        use core::fmt::Write;
        struct W<'a>(&'a mut Line);
        impl core::fmt::Write for W<'_> {
            fn write_str(&mut self, s: &str) -> core::fmt::Result {
                for &b in s.as_bytes() {
                    if self.0.len < self.0.buf.len() {
                        self.0.buf[self.0.len] = b;
                        self.0.len += 1;
                    }
                }
                Ok(())
            }
        }
        let _ = W(self).write_fmt(args);
    }
    fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }
}

fn line_head(sig: &[u8], len: usize, ok: &str) -> Line {
    let mut l = Line { buf: [0; 320], len: 0 };
    let (sig_s, _) = crate::acpi_patch_core::sanitize_meta_ascii(sig);
    l.push_fmt(format_args!(
        "{} len={len} checksum={ok}",
        sig_s
    ));
    l
}
