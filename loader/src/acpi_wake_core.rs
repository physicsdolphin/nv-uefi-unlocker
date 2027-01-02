//! Pure, host-testable core of the experimental ACPI S3 wake recovery arm
//! (`acpi_wake = off|auto`, ini-only, tx builds).
//!
//! Background: on some Turing desktop boards Windows loses the ReBAR
//! advertisement/selection pair across an ACPI S3 suspend/resume cycle, so
//! the resume path cannot map the large BAR1 window and the display never
//! comes back. This arm installs a volatile in-memory SSDT whose `_PS0`
//! method (invoked by Windows when the GPU comes back to D0) re-applies the
//! exact pair this boot already verified: it waits for the function to
//! answer, disables memory decode briefly, restores the config-space
//! advertisement override (`0x610`) when one was written, and selects the
//! BAR1 size in `0xbc0` only if the capability mask (`0xbbc` low dword)
//! advertises that size. `_PS3` is an empty paired method.
//!
//! The ARM reads/writes the GPU's ECAM config block through ACPI
//! `OperationRegion (SystemMemory)` fields. That requires the ECAM block to
//! live below 4 GiB (the generated AML encodes 32-bit addresses) and to be
//! validated against the live PciIo view by the UEFI wrapper before any
//! table is built or installed.
//!
//! Safety gates (all fail-closed; a refusal produces no table and no write):
//! - Turing desktop scope is enforced by the caller; this core validates the
//!   request values (size index, advertisement field, ECAM alignment/range,
//!   PCI device/function);
//! - the GPU's upstream root-port ACPI scope is resolved by exact `_ADR`
//!   match (device<<16 | function) in the DSDT/SSDT namespace; zero or
//!   ambiguous matches refuse;
//! - an existing board ACPI device for the GPU (direct child of the slot
//!   scope with matching `_ADR`) is extended only when it has no existing
//!   power methods (`_PS0.._PS3/_PSC/_PR0/_PR2/_PR3/_ON_/_OFF`) or private
//!   names in its subtree; otherwise a new `Device (SRBR)` is added under
//!   the slot scope;
//! - every private name used by the generated table must be absent from all
//!   supplied tables, and all table headers/checksums and scanner truncation
//!   flags must be clean.
//!
//! Nothing here touches UEFI: `sim/tests/acpi_wake.rs` includes this file
//! verbatim via `#[path]`. The UEFI wrapper (`acpi_wake.rs`) owns ECAM
//! validation, table installation, read-back verification and rollback.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::acpi_scan_core::{is_name_seg, TableScan};

pub const ACPI_HDR: usize = 36;
pub const ACPI_CKSUM_OFF: usize = 9;
pub const MAX_TABLES: usize = 256;
pub const MAX_TABLE: usize = 16 * 1024 * 1024;
pub const FOUR_GIB: u64 = 1 << 32;
pub const MAX_PATH_SEGS: usize = 8;

/// ACPI device added under the root-port slot scope when the board has no
/// own device object for the GPU.
pub const WAKE_DEVICE: [u8; 4] = *b"SRBR";
/// Names declared by the generated SSDT (OperationRegions, fields, device).
pub const PRIVATE_NAMES: [[u8; 4]; 9] = [
    *b"RCRD", *b"RIDS", *b"RCMD", *b"RCOM", *b"RSTR", *b"ROVR", *b"RBAR",
    *b"RSIZ", *b"RCTL",
];
/// Power-related names that must not already exist on an extended GPU
/// device node (adding `_PS0`/`_PS3` there could collide with board AML).
pub const POWER_NAMES: [&str; 10] = [
    "_PS0", "_PS1", "_PS2", "_PS3", "_PSC", "_PR0", "_PR2", "_PR3", "_ON_",
    "_OFF",
];

const CFG_VID_DID: u32 = 0x000;
const CFG_COMMAND: u32 = 0x004;
const CFG_REBAR_OVERRIDE: u32 = 0x610;
const CFG_REBAR_CAP: u32 = 0xbbc;
const CFG_REBAR_CTL: u32 = 0xbc0;

// ---------------------------------------------------------------------------
// Request / plan
// ---------------------------------------------------------------------------

/// Inputs to one wake-table build (all values are for one verified GPU).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WakeRequest {
    /// ECAM config-space base of the GPU function (must be 4 KiB aligned
    /// and keep the whole 0x000..0xbc3 block below 4 GiB).
    pub ecam_dev_base: u64,
    /// PCI device/function of the upstream root port (bus 0 slot).
    pub slot_dev: u8,
    pub slot_fun: u8,
    /// GPU PCI device/function (relative to the root port's secondary bus).
    pub gpu_dev: u8,
    pub gpu_fun: u8,
    pub vendor: u16,
    pub device: u16,
    /// Verified BAR1 size index (`1 MiB << select`, 1..=19) and the
    /// advertisement override field (0..=15; 0 = no 0x610 write was made).
    pub select: u32,
    pub advertise: u32,
}

/// A validated, generated wake table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WakePlan {
    pub ssdt: Vec<u8>,
    /// Scope path the SSDT extends (slot path or existing GPU child).
    pub scope_path: Vec<String>,
    /// Slot/root-port ACPI path (`\_SB...` bare NameSegs).
    pub slot_path: Vec<String>,
    /// True when the board already had a GPU device node and the SSDT
    /// extends it; false when a `Device (SRBR)` is created under the slot.
    pub extends_existing: bool,
    pub ecam_dev_base: u64,
    pub gpu_adr: u32,
    pub select: u32,
    pub advertise: u32,
    pub vendor: u16,
    pub device: u16,
}

fn acpi_sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |a, &b| a.wrapping_add(b))
}

fn checksum_ok(tbl: &[u8]) -> bool {
    tbl.len() >= ACPI_HDR && acpi_sum(tbl) == 0
}

fn fix_checksum(tbl: &mut [u8]) {
    if tbl.len() > ACPI_CKSUM_OFF {
        tbl[ACPI_CKSUM_OFF] = 0;
        let s = acpi_sum(tbl);
        tbl[ACPI_CKSUM_OFF] = s.wrapping_neg();
    }
}

fn valid_seg(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 4
        && is_name_seg(b)
        && (b[0].is_ascii_uppercase() || b[0] == b'_')
}

fn path_starts_with(path: &[String], prefix: &[String]) -> bool {
    path.len() >= prefix.len() && path[..prefix.len()] == *prefix
}

fn fmt_path(path: &[String]) -> String {
    let mut s = String::from("\\");
    for (i, seg) in path.iter().enumerate() {
        if i > 0 {
            s.push('.');
        }
        s.push_str(seg);
    }
    s
}

fn container_path(scan: &TableScan, c: &crate::acpi_scan_core::Container) -> Vec<String> {
    let chain = scan.chain_for(c.start);
    TableScan::chain_segs(&chain)
}

fn has_device_at(scans: &[TableScan], path: &[String]) -> bool {
    scans.iter().any(|s| {
        s.containers
            .iter()
            .any(|c| c.kind == "Device" && container_path(s, c) == path)
    })
}

fn container_at_path<'a>(
    scan: &'a TableScan,
    path: &[String],
) -> Option<&'a crate::acpi_scan_core::Container> {
    scan.containers
        .iter()
        .find(|c| c.kind == "Device" && container_path(scan, c) == path)
}

/// Locate the exact slot scope by `_ADR == slot_dev<<16 | slot_fun`.
fn resolve_slot_path(scans: &[TableScan], slot_adr: u32) -> Result<Vec<String>, String> {
    let mut found: Option<Vec<String>> = None;
    for s in scans {
        for (path, vals) in s.adr_map() {
            if vals.contains(&(slot_adr as u64)) {
                if vals.len() != 1 {
                    return Err(format!(
                        "slot _ADR {slot_adr:#010x} shares scope {} with multiple _ADR values - ambiguous",
                        fmt_path(&path)
                    ));
                }
                if let Some(prev) = &found {
                    if prev != &path {
                        return Err(format!(
                            "slot _ADR {slot_adr:#010x} matches multiple ACPI scopes: {} and {} - ambiguous",
                            fmt_path(prev),
                            fmt_path(&path)
                        ));
                    }
                } else {
                    found = Some(path);
                }
            }
        }
    }
    let Some(path) = found else {
        return Err(format!(
            "no ACPI device scope with _ADR {slot_adr:#010x} (slot root port) found"
        ));
    };
    if path.len() < 2 || path[0] != "_SB_" {
        return Err(format!(
            "slot ACPI path {} is not a \\_SB descendant",
            fmt_path(&path)
        ));
    }
    if path.len() > MAX_PATH_SEGS {
        return Err(format!(
            "slot ACPI path {} exceeds {MAX_PATH_SEGS} segments",
            fmt_path(&path)
        ));
    }
    if path.iter().any(|s| !valid_seg(s)) {
        return Err(format!(
            "slot ACPI path {} has an invalid NameSeg",
            fmt_path(&path)
        ));
    }
    if !has_device_at(scans, &path) {
        return Err(format!(
            "slot ACPI path {} is not a Device container",
            fmt_path(&path)
        ));
    }
    Ok(path)
}

fn const_at(b: &[u8], off: usize) -> Option<(u64, usize)> {
    let x = *b.get(off)?;
    match x {
        0x00 => Some((0, 1)),
        0x01 => Some((1, 1)),
        0x0A => Some((*b.get(off + 1)? as u64, 2)),
        0x0B => {
            let v = u16::from_le_bytes(b.get(off + 1..off + 3)?.try_into().ok()?);
            Some((v as u64, 3))
        }
        0x0C => {
            let v = u32::from_le_bytes(b.get(off + 1..off + 5)?.try_into().ok()?);
            Some((v as u64, 5))
        }
        0x0E => {
            let v = u64::from_le_bytes(b.get(off + 1..off + 9)?.try_into().ok()?);
            Some((v, 9))
        }
        _ => None,
    }
}

/// `_ADR` values attached to one Device container. `TableScan::adr_map`
/// captures only Byte/Word/Dword constants (the `Name(_ADR, Zero)` form
/// used by board GPU nodes is not in it), so this also reads the container
/// body's `Name (_ADR, const)` entries including Zero/One and a simple
/// `Method (_ADR) { Return (const) }` body.
fn container_adr_values(scan: &TableScan, c: &crate::acpi_scan_core::Container) -> Vec<u64> {
    let mut vals: Vec<u64> = Vec::new();
    let mut add = |v: u64| {
        if !vals.contains(&v) {
            vals.push(v);
        }
    };
    let path = container_path(scan, c);
    for (p, vs) in scan.adr_map() {
        if p == path {
            for v in vs {
                add(v);
            }
        }
    }
    let end = c.end.min(scan.buf.len());
    let mut off = c.start;
    while off + 5 <= end {
        if scan.buf[off] == 0x08 && &scan.buf[off + 1..off + 5] == b"_ADR" {
            if let Some((v, _)) = const_at(&scan.buf, off + 5) {
                add(v);
            }
        }
        off += 1;
    }
    for m in &scan.methods {
        if m.name != "_ADR" || scan.scope_path_at(m.op_off) != path {
            continue;
        }
        let body = &scan.buf[m.body_start.min(scan.buf.len())..m.body_end.min(scan.buf.len())];
        if body.first() == Some(&0xA4) {
            if let Some((v, _)) = const_at(body, 1) {
                add(v);
            }
        }
    }
    vals
}

/// Find a direct child Device of the slot whose `_ADR` equals the GPU's.
fn resolve_gpu_child(
    scans: &[TableScan],
    slot_path: &[String],
    gpu_adr: u32,
) -> Result<Option<Vec<String>>, String> {
    let mut found: Option<Vec<String>> = None;
    for s in scans {
        for c in &s.containers {
            if c.kind != "Device" {
                continue;
            }
            let path = container_path(s, c);
            if path.len() != slot_path.len() + 1 || !path_starts_with(&path, slot_path) {
                continue;
            }
            let vals = container_adr_values(s, c);
            if !vals.contains(&(gpu_adr as u64)) {
                continue;
            }
            if vals.len() != 1 {
                return Err(format!(
                    "GPU child {} has multiple _ADR values - ambiguous",
                    fmt_path(&path)
                ));
            }
            if let Some(prev) = &found {
                if prev != &path {
                    return Err(format!(
                        "GPU _ADR {gpu_adr:#010x} matches multiple child scopes: {} and {} - ambiguous",
                        fmt_path(prev),
                        fmt_path(&path)
                    ));
                }
            } else {
                found = Some(path);
            }
        }
    }
    Ok(found)
}

fn check_private_names(tables: &[&[u8]], creating_srbr: bool) -> Result<(), String> {
    for name in PRIVATE_NAMES {
        for t in tables {
            if t.len() >= 4 && t.windows(4).any(|w| w == name) {
                return Err(format!(
                    "private name {} already present in firmware ACPI tables",
                    core::str::from_utf8(&name).unwrap_or("????")
                ));
            }
        }
    }
    if creating_srbr {
        for t in tables {
            if t.len() >= 4 && t.windows(4).any(|w| w == WAKE_DEVICE) {
                return Err(String::from(
                    "private name SRBR already present in firmware ACPI tables",
                ));
            }
        }
    }
    Ok(())
}

/// Refuse extending an existing GPU device that already owns any power
/// method/name or private name in its subtree.
fn check_existing_device_safe(
    scans: &[TableScan],
    tables: &[&[u8]],
    target: &[String],
) -> Result<(), String> {
    for s in scans {
        for m in &s.methods {
            if POWER_NAMES.contains(&m.name.as_str())
                && path_starts_with(&s.scope_path_at(m.op_off), target)
            {
                return Err(format!(
                    "existing GPU device {} already has power method {} - refusing to extend it",
                    fmt_path(target),
                    m.name
                ));
            }
        }
    }
    // Non-method power/side-effect names (Name/Field/Mutex/etc.) and any
    // private helper under the board's GPU device are also refusals: the
    // raw body slice of the Device container is the conservative check.
    for (ti, s) in scans.iter().enumerate() {
        if let Some(c) = container_at_path(s, target) {
            if let Some(t) = tables.get(ti) {
                let body = &t[c.start.min(t.len())..c.end.min(t.len())];
                for name in POWER_NAMES {
                    if body.windows(4).any(|w| w == name.as_bytes()) {
                        return Err(format!(
                            "existing GPU device {} body mentions {} - refusing to extend it",
                            fmt_path(target),
                            name
                        ));
                    }
                }
                for name in PRIVATE_NAMES {
                    if body.windows(4).any(|w| w == &name) {
                        return Err(format!(
                            "existing GPU device {} body uses private name {} - refusing to extend it",
                            fmt_path(target),
                            core::str::from_utf8(&name).unwrap_or("????")
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// AML generation
// ---------------------------------------------------------------------------

fn encode_pkg_length(content_len: usize) -> Vec<u8> {
    for k in 1..=4usize {
        let total = content_len + k;
        let limit = match k {
            1 => 63usize,
            2 => (1usize << 12) - 1,
            3 => (1usize << 20) - 1,
            _ => (1usize << 28) - 1,
        };
        if total <= limit {
            let mut out = Vec::with_capacity(k);
            if k == 1 {
                out.push((total as u8) & 0x3F);
            } else {
                out.push((((k - 1) as u8) << 6) | ((total & 0x0F) as u8));
                for i in 1..k {
                    out.push(((total >> (4 + 8 * (i - 1))) & 0xFF) as u8);
                }
            }
            return out;
        }
    }
    Vec::new()
}

fn wrap_pkg(opcode: &[u8], content: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(opcode.len() + 4 + content.len());
    out.extend_from_slice(opcode);
    out.extend_from_slice(&encode_pkg_length(content.len()));
    out.extend_from_slice(content);
    out
}

fn enc_int(v: u64) -> Vec<u8> {
    if v == 0 {
        return vec![0x00];
    }
    if v == 1 {
        return vec![0x01];
    }
    if v == u64::MAX {
        return vec![0xFF];
    }
    if v <= 0xFF {
        vec![0x0A, v as u8]
    } else if v <= 0xFFFF {
        let mut o = vec![0x0B];
        o.extend_from_slice(&(v as u16).to_le_bytes());
        o
    } else if v <= 0xFFFF_FFFF {
        let mut o = vec![0x0C];
        o.extend_from_slice(&(v as u32).to_le_bytes());
        o
    } else {
        let mut o = vec![0x0E];
        o.extend_from_slice(&v.to_le_bytes());
        o
    }
}

fn encode_abs_name(path: &[String]) -> Result<Vec<u8>, String> {
    if path.len() < 2 || path.len() > MAX_PATH_SEGS {
        return Err(format!("invalid ACPI scope path length {}", path.len()));
    }
    for seg in path {
        if !valid_seg(seg) {
            return Err(format!("invalid ACPI NameSeg '{seg}'"));
        }
    }
    let mut out = Vec::with_capacity(2 + path.len() * 4);
    out.push(b'\\');
    if path.len() == 2 {
        out.push(0x2E);
    } else {
        out.push(0x2F);
        out.push(path.len() as u8);
    }
    for seg in path {
        out.extend_from_slice(seg.as_bytes());
    }
    Ok(out)
}

fn local0() -> Vec<u8> {
    vec![0x60]
}
fn null_tgt() -> Vec<u8> {
    vec![0x00]
}
fn binop(op: u8, a: Vec<u8>, b: Vec<u8>, t: Vec<u8>) -> Vec<u8> {
    let mut o = vec![op];
    o.extend_from_slice(&a);
    o.extend_from_slice(&b);
    o.extend_from_slice(&t);
    o
}
fn and_op(a: Vec<u8>, b: Vec<u8>, t: Vec<u8>) -> Vec<u8> {
    binop(0x7B, a, b, t)
}
fn or_op(a: Vec<u8>, b: Vec<u8>, t: Vec<u8>) -> Vec<u8> {
    binop(0x7D, a, b, t)
}
fn lequal(a: Vec<u8>, b: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x93];
    o.extend_from_slice(&a);
    o.extend_from_slice(&b);
    o
}
fn lnot(a: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x92];
    o.extend_from_slice(&a);
    o
}
fn land(a: Vec<u8>, b: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x90];
    o.extend_from_slice(&a);
    o.extend_from_slice(&b);
    o
}
fn store(src: Vec<u8>, dst: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x70];
    o.extend_from_slice(&src);
    o.extend_from_slice(&dst);
    o
}
fn sleep(ms: u8) -> Vec<u8> {
    let mut o = vec![0x5B, 0x22];
    o.extend_from_slice(&enc_int(ms as u64));
    o
}
fn decrement(local: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x76];
    o.extend_from_slice(&local);
    o
}
fn while_stmt(pred: Vec<u8>, body: Vec<u8>) -> Vec<u8> {
    let mut content = pred;
    content.extend_from_slice(&body);
    wrap_pkg(&[0xA2], &content)
}
fn if_stmt(pred: Vec<u8>, body: Vec<u8>) -> Vec<u8> {
    let mut content = pred;
    content.extend_from_slice(&body);
    wrap_pkg(&[0xA0], &content)
}
fn method_obj(name: &[u8; 4], flags: u8, body: &[u8]) -> Vec<u8> {
    let mut content = Vec::with_capacity(5 + body.len());
    content.extend_from_slice(name);
    content.push(flags);
    content.extend_from_slice(body);
    wrap_pkg(&[0x14], &content)
}
fn name_obj(name: &[u8; 4], value: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x08];
    o.extend_from_slice(name);
    o.extend_from_slice(&value);
    o
}
fn op_region(name: &[u8; 4], offset: u32, len: u32) -> Vec<u8> {
    let mut o = vec![0x5B, 0x80];
    o.extend_from_slice(name);
    o.push(0x00); // SystemMemory
    o.extend_from_slice(&enc_int(offset as u64));
    o.extend_from_slice(&enc_int(len as u64));
    o
}
fn field_obj(region: &[u8; 4], access: u8, fields: &[(&[u8; 4], u8)]) -> Vec<u8> {
    let mut content = Vec::new();
    content.extend_from_slice(region);
    content.push(access);
    for (name, bits) in fields {
        content.extend_from_slice(*name);
        // Field bit widths here are 16 or 32 (< 64): one-byte PkgLength.
        content.push(*bits);
    }
    wrap_pkg(&[0x5B, 0x81], &content)
}
fn device_obj(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut content = Vec::new();
    content.extend_from_slice(name);
    content.extend_from_slice(body);
    wrap_pkg(&[0x5B, 0x82], &content)
}

fn build_ps0(id: u32, select: u32, advertise: u32) -> Vec<u8> {
    let id_bytes = enc_int(id as u64);
    let size_idx_mask: u32 = 0x1F00;
    let select_field = select << 8;
    let size_bit: u32 = 1u32 << (select + 4);

    let mut body = Vec::new();
    // Wait up to ~1 s for the GPU function to answer after power-up.
    body.extend_from_slice(&store(enc_int(100), local0()));
    let wait_pred = land(
        local0(),
        lnot(lequal(b"RIDS".to_vec(), id_bytes.clone())),
    );
    let mut wait_body = sleep(10);
    wait_body.extend_from_slice(&decrement(local0()));
    body.extend_from_slice(&while_stmt(wait_pred, wait_body));

    // Wait up to ~0.5 s for the function to settle, replaying the pair
    // while the ID still matches and the selected size is not yet active.
    body.extend_from_slice(&store(enc_int(10), local0()));
    let selected_now = and_op(b"RCTL".to_vec(), enc_int(size_idx_mask as u64), null_tgt());
    let size_ok = lequal(selected_now, enc_int(select_field as u64));
    let id_ok = lequal(b"RIDS".to_vec(), id_bytes);
    let retry = land(land(local0(), id_ok), lnot(size_ok));
    let mut retry_body = Vec::new();
    retry_body.extend_from_slice(&sleep(50));
    // Disable memory decode briefly while the aperture changes.
    retry_body.extend_from_slice(&binop(
        0x7B,
        b"RCOM".to_vec(),
        enc_int(0xFFFD),
        b"RCOM".to_vec(),
    ));
    if advertise != 0 {
        let override_val = 0x800u32 | (advertise << 7);
        let cleared = and_op(b"ROVR".to_vec(), enc_int((!0xF80u32) as u64), null_tgt());
        let new_val = or_op(cleared, enc_int(override_val as u64), null_tgt());
        retry_body.extend_from_slice(&store(new_val, b"ROVR".to_vec()));
    }
    // Select only when the card's capability mask advertises this size.
    let cap_pred = and_op(b"RSIZ".to_vec(), enc_int(size_bit as u64), null_tgt());
    let mut sel_body = Vec::new();
    let cleared_ctl = and_op(
        b"RCTL".to_vec(),
        enc_int((!size_idx_mask) as u64),
        null_tgt(),
    );
    let new_ctl = or_op(cleared_ctl, enc_int(select_field as u64), null_tgt());
    sel_body.extend_from_slice(&store(new_ctl, b"RCTL".to_vec()));
    retry_body.extend_from_slice(&if_stmt(cap_pred, sel_body));
    retry_body.extend_from_slice(&sleep(50));
    retry_body.extend_from_slice(&decrement(local0()));
    body.extend_from_slice(&while_stmt(retry, retry_body));
    method_obj(b"_PS0", 0x08, &body)
}

fn build_scope_body(req: &WakeRequest) -> Vec<u8> {
    let base = req.ecam_dev_base as u32;
    let id = ((req.device as u32) << 16) | req.vendor as u32;
    let mut out = Vec::new();
    out.extend_from_slice(&op_region(b"RCRD", base + CFG_VID_DID, 4));
    out.extend_from_slice(&field_obj(b"RCRD", 0x03, &[(b"RIDS", 32)]));
    out.extend_from_slice(&op_region(b"RCMD", base + CFG_COMMAND, 2));
    out.extend_from_slice(&field_obj(b"RCMD", 0x02, &[(b"RCOM", 16)]));
    if req.advertise != 0 {
        out.extend_from_slice(&op_region(b"RSTR", base + CFG_REBAR_OVERRIDE, 4));
        out.extend_from_slice(&field_obj(b"RSTR", 0x03, &[(b"ROVR", 32)]));
    }
    out.extend_from_slice(&op_region(b"RBAR", base + CFG_REBAR_CAP, 8));
    out.extend_from_slice(&field_obj(
        b"RBAR",
        0x03,
        &[(b"RSIZ", 32), (b"RCTL", 32)],
    ));
    out.extend_from_slice(&build_ps0(id, req.select, req.advertise));
    out.extend_from_slice(&method_obj(b"_PS3", 0x08, &[]));
    out
}

/// Validate tables + request and build the wake SSDT. Pure: no writes.
pub fn plan_wake(tables: &[&[u8]], req: &WakeRequest) -> Result<WakePlan, String> {
    if tables.is_empty() {
        return Err(String::from("no ACPI tables supplied"));
    }
    if tables.len() > MAX_TABLES {
        return Err(format!("too many ACPI tables ({})", tables.len()));
    }
    let mut dsdt_count = 0usize;
    for (i, t) in tables.iter().enumerate() {
        if t.len() < ACPI_HDR {
            return Err(format!("table {i} shorter than ACPI header"));
        }
        if t.len() > MAX_TABLE {
            return Err(format!("table {i} exceeds MAX_TABLE"));
        }
        let len = u32::from_le_bytes([t[4], t[5], t[6], t[7]]) as usize;
        if len != t.len() {
            return Err(format!(
                "table {i} header length {len} != buffer length {}",
                t.len()
            ));
        }
        if &t[..4] != b"DSDT" && &t[..4] != b"SSDT" {
            return Err(format!("table {i} is not DSDT/SSDT"));
        }
        if !checksum_ok(t) {
            return Err(format!("table {i} checksum bad"));
        }
        if &t[..4] == b"DSDT" {
            dsdt_count += 1;
        }
    }
    if dsdt_count == 0 {
        return Err(String::from("no DSDT among supplied tables"));
    }
    if dsdt_count != 1 {
        return Err(String::from("multiple DSDTs among supplied tables"));
    }

    // Request shape validation.
    if req.vendor == 0 || req.vendor == 0xffff || req.device == 0 || req.device == 0xffff {
        return Err(String::from("invalid GPU vendor/device ID"));
    }
    if req.slot_dev > 31 || req.gpu_dev > 31 || req.slot_fun > 7 || req.gpu_fun > 7 {
        return Err(String::from("invalid PCI device/function in wake request"));
    }
    if !(1..=19).contains(&req.select) {
        return Err(format!(
            "select size_idx {} outside wake-table domain 1..=19",
            req.select
        ));
    }
    if req.select + 4 >= 32 {
        return Err(format!(
            "select size_idx {} overflows the 32-bit capability mask",
            req.select
        ));
    }
    if req.advertise > 15 {
        return Err(format!("advertise field {} outside 0..=15", req.advertise));
    }
    if req.advertise != 0 && req.select > req.advertise + 6 {
        return Err(format!(
            "select size_idx {} exceeds advertised top size_idx {}",
            req.select,
            req.advertise + 6
        ));
    }
    if req.ecam_dev_base == 0 || req.ecam_dev_base & 0xfff != 0 {
        return Err(format!(
            "ECAM config base {:#x} is not 4 KiB aligned",
            req.ecam_dev_base
        ));
    }
    let end = req
        .ecam_dev_base
        .checked_add((CFG_REBAR_CTL as u64) + 4)
        .ok_or_else(|| String::from("ECAM address overflow"))?;
    if end > FOUR_GIB {
        return Err(format!(
            "ECAM config block [.., {end:#x}) reaches or exceeds 4 GiB; generated AML uses 32-bit SystemMemory addresses"
        ));
    }

    let mut scans: Vec<TableScan> = Vec::with_capacity(tables.len());
    for (i, t) in tables.iter().enumerate() {
        let scan = TableScan::new(t.to_vec())
            .map_err(|e| format!("table {i} scan refused: {e:?}"))?;
        if scan.methods_truncated
            || scan.opaque_truncated
            || scan.path_truncated
            || scan.adr_truncated
            || scan.adr_map_truncated()
        {
            return Err(format!(
                "table {i} scanner truncation flag set - refusing path validation"
            ));
        }
        scans.push(scan);
    }

    let slot_adr = ((req.slot_dev as u32) << 16) | req.slot_fun as u32;
    let gpu_adr = ((req.gpu_dev as u32) << 16) | req.gpu_fun as u32;
    let slot_path = resolve_slot_path(&scans, slot_adr)?;
    let existing = resolve_gpu_child(&scans, &slot_path, gpu_adr)?;
    let extends_existing = existing.is_some();
    let scope_path = existing.clone().unwrap_or_else(|| slot_path.clone());
    let creating_srbr = !extends_existing;
    check_private_names(tables, creating_srbr)?;
    if extends_existing {
        check_existing_device_safe(&scans, tables, &scope_path)?;
    }

    let scope_body = build_scope_body(req);
    let inside = if extends_existing {
        scope_body
    } else {
        let mut dev_body = Vec::new();
        dev_body.extend_from_slice(&name_obj(b"_ADR", enc_int(gpu_adr as u64)));
        dev_body.extend_from_slice(&scope_body);
        device_obj(&WAKE_DEVICE, &dev_body)
    };
    let mut scope_content = encode_abs_name(&scope_path)?;
    scope_content.extend_from_slice(&inside);
    let aml = wrap_pkg(&[0x10], &scope_content);

    let total = ACPI_HDR + aml.len();
    if total > MAX_TABLE {
        return Err(String::from("generated wake SSDT exceeds MAX_TABLE"));
    }
    let mut ssdt = Vec::with_capacity(total);
    ssdt.extend_from_slice(b"SSDT");
    ssdt.extend_from_slice(&(total as u32).to_le_bytes());
    ssdt.push(2); // ACPI revision
    ssdt.push(0); // checksum filled below
    ssdt.extend_from_slice(b"NVUEFI"); // OEM ID (6)
    ssdt.extend_from_slice(b"NVUFWAKE"); // OEM Table ID (8)
    ssdt.extend_from_slice(&1u32.to_le_bytes()); // OEM revision
    ssdt.extend_from_slice(b"NVUF"); // creator ID
    ssdt.extend_from_slice(&1u32.to_le_bytes()); // creator revision
    debug_assert_eq!(ssdt.len(), ACPI_HDR);
    ssdt.extend_from_slice(&aml);
    fix_checksum(&mut ssdt);
    if !checksum_ok(&ssdt) {
        return Err(String::from("generated wake SSDT checksum failed"));
    }

    Ok(WakePlan {
        ssdt,
        scope_path,
        slot_path,
        extends_existing,
        ecam_dev_base: req.ecam_dev_base,
        gpu_adr,
        select: req.select,
        advertise: req.advertise,
        vendor: req.vendor,
        device: req.device,
    })
}
