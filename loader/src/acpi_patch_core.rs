//! Pure, host-testable core of the `\tx-acpi-patch.txt` arm: parse a
//! pinned patch descriptor, match one ACPI table by SHA-256, verify,
//! apply and read back same-length byte edits, then recompute the ACPI
//! table checksum. No UEFI types in here - `loader` only builds for
//! `x86_64-unknown-uefi` and has no test harness of its own, so the sim
//! test suite includes this file verbatim via `#[path]` (same trick as
//! `identity_core.rs` / `claim_plm.rs`).
//!
//! Constitution mapping: the table hash pin is the identity gate (§1.5
//! spirit - "a changed constant is not a verified port": a descriptor
//! generated against another firmware/BIOS refuses to run); verify-all-
//! edits-before-any-write plus read-back-after-write is the only success
//! criterion (§1.1); same-length edits keep every table pointer, length
//! and XSDT/FACP checksum valid, so no other firmware structure moves.
//!
//! Descriptor file format (ASCII, line based; `#` comments):
//!
//! ```text
//! table SSDT AdlP_2MR
//! sha256 <64 hex chars>
//! edit <offset: 0x.. or decimal> <old hex bytes> <new hex bytes>
//! ```
//!
//! A `table` line starts a new descriptor. Edits belong to the current
//! descriptor and must reference the table BODY (offset >= 36); offset 9
//! (the checksum byte) belongs to the loader and may never be edited.
//! Old and new must be the same non-zero length (AML is length-prefixed:
//! a length change would corrupt every following object).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use sha2::{Digest, Sha256};

/// Descriptor-file caps. A real per-machine pin is 1-3 tables with a
/// handful of edits; anything past these caps is a file error, not a
/// firmware problem. Edit cap sized for full AML method bodies - the
/// Y9000K PXP._OFF body is 466 bytes (#331), so 64 was too small. The
/// table/edit ceilings are sized for 8-GPU servers (8 GPU SSDTs + shared
/// tables; up to 16 edits/GPU with arm_seg multi-site surgery).
pub const MAX_DESCS: usize = 16;
pub const MAX_EDITS: usize = 128;
pub const MAX_EDIT_BYTES: usize = 1024;

/// ACPI table header is 36 bytes; the checksum lives at +9, the length
/// (u32 LE) at +4, OEM id at +10 (6 bytes), OEM table id at +16 (8 bytes).
pub const HDR: usize = 36;
pub const CKSUM_OFF: usize = 9;
/// Shared ACPI table length ceiling (acpi_dump / acpi_patch candidates).
pub const MAX_TABLE_LEN: usize = 16 * 1024 * 1024;

/// Validate an ACPI table header length BEFORE any checksum/body read.
pub fn valid_table_len(len: usize) -> bool {
    (HDR..=MAX_TABLE_LEN).contains(&len)
}

/// Q98: sanitize an ACPI header string (signature / OEM table id) for
/// line-oriented artifacts. Printable ASCII (0x20..=0x7E) is kept; any
/// control/non-ASCII byte becomes '?' so it cannot inject newlines or
/// forged report/index/descriptor lines. Returns (sanitized, changed).
pub fn sanitize_meta_ascii(bytes: &[u8]) -> (String, bool) {
    let mut out = String::with_capacity(bytes.len());
    let mut changed = false;
    for &b in bytes {
        if (0x20..=0x7e).contains(&b) {
            out.push(b as char);
        } else {
            out.push('?');
            changed = true;
        }
    }
    (out, changed)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edit {
    pub off: usize,
    pub old: [u8; MAX_EDIT_BYTES],
    pub new: [u8; MAX_EDIT_BYTES],
    pub len: usize,
}

/// One edit line in the descriptor. Three forms:
/// - Offset: the original byte-addressed edit (hash-pinned, old bytes
///   verified pre-write) - fully self-contained.
/// - Locator: `edit method NAME [parent PR] [pick N]` - the loader
///   resolves the method body from the matched table at boot (same
///   structural rules as the scan tier) and builds a same-length
///   Return(0)+NoOp edit. The table hash pin still gates everything;
///   the locator only removes the offset arithmetic from the artifact.
///   `pick` is optional: when omitted the match must be unique (zero or
///   multiple matching methods refuse the whole descriptor as Locator).
/// - Call locator: `edit call CALLEE in CALLER [via SEG]
///   [caller-parent SEG] [caller-pick N] [pick N]` - L1 call-edge
///   surgery. The loader parses CALLER's AML method body, resolves one
///   standalone zero-argument call statement to CALLEE, and replaces
///   only that call's NameString bytes with same-length NoOp bytes; the
///   original method body stays live for explicit paths.
#[derive(Debug, Clone)]
pub enum EditSpec {
    Offset(Edit),
    Locator {
        name: String,
        parent: Option<String>,
        /// 1-based match index; None requires exactly one matching method.
        pick: Option<usize>,
    },
    Call {
        callee: String,
        caller: String,
        via: Option<String>,
        caller_parent: Option<String>,
        caller_pick: Option<usize>,
        pick: Option<usize>,
    },
}

#[derive(Debug, Clone)]
pub struct Desc {
    pub sig: [u8; 4],
    pub oem_table_id: [u8; 8],
    pub sha256: [u8; 32],
    pub edits: Vec<EditSpec>,
}

/// The arm mode from the optional `mode` line. Absent = Patch (every
/// descriptor shipped before the three-tier gate, incl. the #331
/// round-2 v2, keeps working unchanged).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmMode {
    /// read-only tier: classify the live table set, write the report
    Scan,
    /// write tier: pinned in-memory patches, then the normal OS chain
    Patch,
    /// descriptor-free all-target write tier: same-boot scan +
    /// classify + no-op patch (strong `_ADR` anchor only, read-back and
    /// rollback). `mode all` files carry no table descriptor lines; the
    /// old `auto` mode name was removed in v2.2.3-acpi.9.
    All,
    /// ablation tier: descriptor-free D3-only no-op patch (rule-a/b
    /// D3 / rail-cut targets; GC6I left untouched).
    D3,
    /// ablation tier: descriptor-free GC6-only no-op patch (rule-c
    /// GC6I; D3 / rail-cut targets left untouched).
    Gc6,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchError {
    /// Descriptor file is malformed; nothing was touched.
    Parse(&'static str),
    /// No table in the firmware matched the pinned hash - wrong machine,
    /// BIOS update, or non-matching SKU table variant. Refused.
    TableNotFound,
    /// A pinned edit's old bytes do not match this table. Refused before
    /// any write (identity discipline: the pin was built against a
    /// different table).
    EditMismatch { idx: usize, off: usize },
    /// Edit reaches outside the table body or touches the checksum byte.
    OutOfBounds { idx: usize },
    /// Post-write read-back mismatch - rolled back.
    VerifyFailed,
    /// A v2 locator edit did not resolve against the matched table
    /// (unknown method / parent mismatch / ambiguous without pick).
    Locator { idx: usize, why: &'static str },
    /// Two edits in one descriptor overlap the same table bytes.
    Overlap { first: usize, second: usize },
    /// A no-op method body is shorter than Return(0) or longer than
    /// `MAX_EDIT_BYTES` - refuse instead of synthesizing a truncated edit.
    InvalidBody { len: usize },
}

/// SHA-256 over the full table bytes (header included).
pub fn sha256_of(bytes: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().into()
}

/// Sum of all bytes as the ACPI checksum computes it.
fn sum(bytes: &[u8]) -> u8 {
    let mut s = 0u8;
    for &b in bytes {
        s = s.wrapping_add(b);
    }
    s
}

/// Fix the checksum byte (+9) so the whole table sums to zero. Valid for
/// DSDT/SSDT (header checksum covers the entire table, ACPI 6.x 5.2.6).
pub fn fix_checksum(tbl: &mut [u8]) {
    tbl[CKSUM_OFF] = 0;
    let s = sum(tbl);
    tbl[CKSUM_OFF] = s.wrapping_neg();
}

/// Whole-table checksum predicate (what acpi.sys validates).
pub fn checksum_ok(tbl: &[u8]) -> bool {
    sum(tbl) == 0
}

/// Q71 rollback criterion: the restored table must not only pass the edit
/// old-bytes check and the checksum predicate, it must be bit-for-bit the
/// exact original table (full SHA-256). Catches rollback damage outside the
/// edit ranges (other bytes/header) that the old checks would miss.
pub fn restore_matches_original(
    original_sha: &[u8; 32],
    restored: &[u8],
    edits: &[Edit],
) -> bool {
    verify_edits(restored, edits).is_ok()
        && checksum_ok(restored)
        && sha256_of(restored) == *original_sha
}

/// Does this table satisfy the descriptor's pin? The hash is the
/// definitive match; signature and OEM table id ride along for the log.
pub fn table_matches(tbl: &[u8], d: &Desc) -> bool {
    tbl.len() >= HDR && sha256_of(tbl) == d.sha256
}

/// Reject edits whose byte ranges overlap. Sequential apply/verify/rollback
/// is only order-independent when every edit owns a disjoint byte range.
pub fn verify_no_overlap(edits: &[Edit]) -> Result<(), PatchError> {
    let mut ranges: Vec<(usize, usize, usize)> = edits
        .iter()
        .enumerate()
        .map(|(idx, e)| (e.off, e.off.saturating_add(e.len), idx))
        .collect();
    ranges.sort_unstable_by_key(|&(start, _, _)| start);
    for pair in ranges.windows(2) {
        if pair[0].1 > pair[1].0 {
            return Err(PatchError::Overlap {
                first: pair[0].2,
                second: pair[1].2,
            });
        }
    }
    Ok(())
}

/// Verify every edit's bounds and old bytes BEFORE any write, so a
/// mismatching pin cannot leave a half-patched table behind.
pub fn verify_edits(tbl: &[u8], edits: &[Edit]) -> Result<(), PatchError> {
    for (idx, e) in edits.iter().enumerate() {
        let Some(end) = e.off.checked_add(e.len) else {
            return Err(PatchError::OutOfBounds { idx });
        };
        if e.len == 0
            || e.len > MAX_EDIT_BYTES
            || e.off < HDR
            || e.off == CKSUM_OFF
            || end > tbl.len()
        {
            return Err(PatchError::OutOfBounds { idx });
        }
        if tbl[e.off..end] != e.old[..e.len] {
            return Err(PatchError::EditMismatch { idx, off: e.off });
        }
    }
    verify_no_overlap(edits)
}

/// Build the same-length Return(0)+NoOp edit for one method body. Shared
/// by the descriptor locator path and the descriptor-free tier so both synthesize
/// byte-identical edits and enforce the same guards: the body must lie
/// inside the table body (`off >= HDR + 1`, checksum byte excluded), be
/// long enough for `Return(0)` (2 bytes) and fit `MAX_EDIT_BYTES`.
pub fn synth_noop_edit(tbl: &[u8], off: usize, end: usize) -> Result<Edit, PatchError> {
    if off < HDR + 1 || off == CKSUM_OFF || end > tbl.len() || end <= off {
        return Err(PatchError::OutOfBounds { idx: 0 });
    }
    let len = end - off;
    if len < 2 || len > MAX_EDIT_BYTES {
        return Err(PatchError::InvalidBody { len });
    }
    let mut old = [0u8; MAX_EDIT_BYTES];
    let mut new = [0u8; MAX_EDIT_BYTES];
    old[..len].copy_from_slice(&tbl[off..end]);
    // same-length no-op: Return(0) + NoOp fill
    new[0] = 0xA4;
    new[1] = 0x00;
    for b in new[2..len].iter_mut() {
        *b = 0xA3;
    }
    Ok(Edit { off, old, new, len })
}

/// Build a same-length rename of the final 4-byte NameSeg of a method
/// invocation NameString (L2 guard explicit-path redirect): only the
/// last four bytes at `name_end - 4 .. name_end` change, so every root /
/// parent / multi-name prefix and all call arguments stay intact. The
/// helper method lives in the target's parent scope, so the same prefix
/// resolves to the private copy.
pub fn synth_seg_rename_edit(
    tbl: &[u8],
    name_end: usize,
    new_seg: &[u8; 4],
) -> Result<Edit, PatchError> {
    let off = name_end
        .checked_sub(4)
        .ok_or(PatchError::OutOfBounds { idx: 0 })?;
    let end = off + 4;
    if off < HDR + 1 || off == CKSUM_OFF || end > tbl.len() {
        return Err(PatchError::OutOfBounds { idx: 0 });
    }
    let mut old = [0u8; MAX_EDIT_BYTES];
    let mut new = [0u8; MAX_EDIT_BYTES];
    old[..4].copy_from_slice(&tbl[off..end]);
    new[..4].copy_from_slice(new_seg);
    Ok(Edit {
        off,
        old,
        new,
        len: 4,
    })
}

/// Build the replacement table bytes for L2 guard helper injection:
/// apply the host table's same-length edits to a copy, append the
/// generated helper AML, update the header length and recompute the
/// checksum. The original table bytes are never mutated. Caps mirror the
/// candidate walker (`valid_table_len`, `MAX_TABLE_LEN`).
pub fn build_appended_table(
    original: &[u8],
    edits: &[Edit],
    appended: &[u8],
) -> Result<Vec<u8>, String> {
    if original.len() < HDR || original.len() > MAX_TABLE_LEN {
        return Err(String::from("host table length outside ACPI range"));
    }
    let declared = u32::from_le_bytes([original[4], original[5], original[6], original[7]]) as usize;
    if declared != original.len() {
        return Err(format!(
            "host table header length {declared} != buffer length {}",
            original.len()
        ));
    }
    verify_edits(original, edits).map_err(|e| format!("host table edit verify failed: {e:?}"))?;
    let new_len = original
        .len()
        .checked_add(appended.len())
        .ok_or_else(|| String::from("host table length overflow"))?;
    if !valid_table_len(new_len) || new_len > u32::MAX as usize {
        return Err(format!(
            "host table appended length {new_len} outside ACPI table cap"
        ));
    }
    let mut out = Vec::with_capacity(new_len);
    out.extend_from_slice(original);
    apply(&mut out, edits);
    out.extend_from_slice(appended);
    out[4..8].copy_from_slice(&(new_len as u32).to_le_bytes());
    fix_checksum(&mut out);
    if !checksum_ok(&out) {
        return Err(String::from("host table checksum failed after append"));
    }
    Ok(out)
}

/// Build one same-length edit for a table-tree entry (XSDT/RSDT), used
/// by L2 guard host-table redirection. `apply` updates the tree checksum
/// in place; the caller verifies/read-backs/rolls back through the same
/// transaction primitives as table edits.
pub fn tree_entry_edit(
    tree: &[u8],
    entry_off: usize,
    width: usize,
    new_ptr: u64,
) -> Result<Edit, String> {
    if tree.len() < HDR || !valid_table_len(tree.len()) {
        return Err(String::from("table tree length outside ACPI range"));
    }
    if width != 4 && width != 8 {
        return Err(String::from("table tree entry width invalid"));
    }
    let expected: &[u8; 4] = if width == 8 { b"XSDT" } else { b"RSDT" };
    if &tree[..4] != expected {
        return Err(format!(
            "table tree signature mismatch (want {}, got {:?})",
            core::str::from_utf8(expected).unwrap_or("?"),
            &tree[..4]
        ));
    }
    if entry_off < HDR || (entry_off - HDR) % width != 0 {
        return Err(String::from("table tree entry offset misaligned"));
    }
    let end = entry_off
        .checked_add(width)
        .ok_or_else(|| String::from("table tree entry offset overflow"))?;
    if end > tree.len() {
        return Err(String::from("table tree entry past end"));
    }
    if width == 4 && new_ptr > u32::MAX as u64 {
        return Err(String::from("new table pointer does not fit RSDT entry"));
    }
    let mut old = [0u8; MAX_EDIT_BYTES];
    let mut new = [0u8; MAX_EDIT_BYTES];
    old[..width].copy_from_slice(&tree[entry_off..end]);
    if width == 4 {
        new[..4].copy_from_slice(&(new_ptr as u32).to_le_bytes());
    } else {
        new[..8].copy_from_slice(&new_ptr.to_le_bytes());
    }
    Ok(Edit {
        off: entry_off,
        old,
        new,
        len: width,
    })
}

/// Build the same-length NoOp-only edit for a standalone zero-argument
/// call statement: the call's entire NameString window becomes `0xA3`
/// fill, removing the call term while leaving the rest of the method
/// body (and every other call site) untouched. Minimum NameString is a
/// 4-byte NameSeg; anything shorter or longer than `MAX_EDIT_BYTES` is
/// refused.
pub fn synth_call_noop_edit(tbl: &[u8], off: usize, end: usize) -> Result<Edit, PatchError> {
    if off < HDR + 1 || off == CKSUM_OFF || end > tbl.len() || end <= off {
        return Err(PatchError::OutOfBounds { idx: 0 });
    }
    let len = end - off;
    if len < 4 || len > MAX_EDIT_BYTES {
        return Err(PatchError::InvalidBody { len });
    }
    let mut old = [0u8; MAX_EDIT_BYTES];
    let mut new = [0u8; MAX_EDIT_BYTES];
    old[..len].copy_from_slice(&tbl[off..end]);
    for b in new[..len].iter_mut() {
        *b = 0xA3;
    }
    Ok(Edit { off, old, new, len })
}

/// Apply the edits and recompute the checksum (single place that writes).
pub fn apply(tbl: &mut [u8], edits: &[Edit]) {
    for e in edits {
        tbl[e.off..e.off + e.len].copy_from_slice(&e.new[..e.len]);
    }
    fix_checksum(tbl);
}

/// Read-back criterion: every new byte sequence in place, header
/// signature untouched, whole-table checksum zero.
pub fn verify_applied(tbl: &[u8], sig: &[u8; 4], edits: &[Edit]) -> Result<(), PatchError> {
    for e in edits {
        if tbl[e.off..e.off + e.len] != e.new[..e.len] {
            return Err(PatchError::VerifyFailed);
        }
    }
    if tbl.len() < 4 || tbl[..4] != *sig || !checksum_ok(tbl) {
        return Err(PatchError::VerifyFailed);
    }
    Ok(())
}

/// Best-effort undo after a failed read-back: restore the old bytes and
/// re-fix the checksum. The caller logs the outcome either way - success
/// of the patch is never assumed from the write alone.
pub fn rollback(tbl: &mut [u8], edits: &[Edit]) {
    for e in edits {
        tbl[e.off..e.off + e.len].copy_from_slice(&e.old[..e.len]);
    }
    fix_checksum(tbl);
}

/// Outcome of a failed all-or-nothing multi-table transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxFailure {
    /// Index of the table whose pre-verify / apply read-back failed.
    pub index: usize,
    pub error: PatchError,
    /// Number of tables whose bytes were mutated and then rolled back
    /// (0 when pre-verification refused before any write).
    pub mutated: usize,
    /// True when every rollback verified (old bytes restored and table
    /// checksum zero again).
    pub rollback_ok: bool,
}

/// All-or-nothing multi-table transaction used by descriptor `mode patch`:
/// 1. verify ALL tables' edits against live bytes before any write;
/// 2. apply + read-back-verify one table at a time;
/// 3. on any read-back failure, roll back the failing table and every
///    previously applied table in reverse order, verifying each rollback.
/// Success is only returned after every table passed read-back.
pub fn apply_transaction(
    tables: &mut [&mut [u8]],
    sigs: &[[u8; 4]],
    edits: &[Vec<Edit>],
) -> Result<(), TxFailure> {
    let n = tables.len();
    if sigs.len() != n || edits.len() != n {
        return Err(TxFailure {
            index: n.min(sigs.len()).min(edits.len()),
            error: PatchError::OutOfBounds { idx: 0 },
            mutated: 0,
            rollback_ok: true,
        });
    }
    // Pass 1: resolve/verify every edit against live bytes (no writes).
    for i in 0..n {
        if let Err(error) = verify_edits(&*tables[i], &edits[i]) {
            return Err(TxFailure {
                index: i,
                error,
                mutated: 0,
                rollback_ok: true,
            });
        }
    }
    // Pass 2: apply + read-back verify; rollback everything on failure.
    // Q71: save every table's full-table SHA before any mutation so the
    // rollback criterion is exact-original equality, not only old-edit bytes
    // plus checksum.
    let originals: alloc::vec::Vec<[u8; 32]> = tables
        .iter()
        .map(|t| sha256_of(&**t))
        .collect();
    let mut applied: alloc::vec::Vec<usize> = alloc::vec::Vec::new();
    for i in 0..n {
        apply(tables[i], &edits[i]);
        if let Err(error) = verify_applied(&*tables[i], &sigs[i], &edits[i]) {
            let mut rollback_ok = true;
            rollback(tables[i], &edits[i]);
            let restored = &*tables[i];
            if !restore_matches_original(&originals[i], restored, &edits[i]) {
                rollback_ok = false;
            }
            for &j in applied.iter().rev() {
                rollback(tables[j], &edits[j]);
                let restored = &*tables[j];
                if !restore_matches_original(&originals[j], restored, &edits[j]) {
                    rollback_ok = false;
                }
            }
            return Err(TxFailure {
                index: i,
                error,
                mutated: applied.len() + 1,
                rollback_ok,
            });
        }
        applied.push(i);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Descriptor parsing
// ---------------------------------------------------------------------------

fn is_space(b: u8) -> bool {
    b == b' ' || b == b'\t' || b == b'\r'
}

fn hex_nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

fn parse_hex_bytes(s: &[u8]) -> Option<([u8; MAX_EDIT_BYTES], usize)> {
    if s.is_empty() || s.len() % 2 != 0 || s.len() / 2 > MAX_EDIT_BYTES {
        return None;
    }
    let mut out = [0u8; MAX_EDIT_BYTES];
    for i in (0..s.len()).step_by(2) {
        let hi = hex_nibble(s[i])?;
        let lo = hex_nibble(s[i + 1])?;
        out[i / 2] = (hi << 4) | lo;
    }
    Some((out, s.len() / 2))
}

fn parse_u64(s: &[u8]) -> Option<u64> {
    let (radix, digits) = if s.len() > 2 && (s[0] == b'0' && (s[1] == b'x' || s[1] == b'X')) {
        (16, &s[2..])
    } else {
        (10, s)
    };
    if digits.is_empty() || digits.len() > 16 {
        return None;
    }
    let mut v: u64 = 0;
    for &c in digits {
        let n = match radix {
            16 => hex_nibble(c)?,
            _ => c.checked_sub(b'0').filter(|d| *d <= 9)?,
        };
        v = v.checked_mul(radix)?.checked_add(n as u64)?;
    }
    Some(v)
}

fn trim(line: &[u8]) -> &[u8] {
    let mut s = line;
    while let Some((&f, rest)) = s.split_first() {
        if is_space(f) {
            s = rest;
        } else {
            break;
        }
    }
    let mut e = s.len();
    while e > 0 && is_space(s[e - 1]) {
        e -= 1;
    }
    &s[..e]
}

fn valid_nameseg(tok: &[u8]) -> bool {
    tok.len() == 4
        && (tok[0].is_ascii_uppercase() || tok[0] == b'_')
        && tok[1..]
            .iter()
            .all(|&c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
}

fn parse_nameseg(tok: &[u8], what: &'static str) -> Result<String, PatchError> {
    // Q67: ACPI NameSeg grammar (first char A-Z/_, rest A-Z/0-9/_).
    if !valid_nameseg(tok) {
        return Err(PatchError::Parse(what));
    }
    Ok(String::from_utf8_lossy(tok).into_owned())
}

/// Parse the whole descriptor file. Fail closed: any malformed line
/// refuses the entire arm (no partial descriptor sets). Returns the arm
/// mode (optional `mode scan|patch|all|d3|gc6` line; absent = Patch for
/// backward compatibility) plus the per-table descriptors. `mode all`
/// is descriptor-free: any `table`/`sha256`/`edit` line is refused.
pub fn parse_full(buf: &[u8]) -> Result<(ArmMode, Vec<Desc>), PatchError> {
    use alloc::vec;
    let mut mode = ArmMode::Patch;
    let mut mode_seen = false;
    let mut cur_has_sha = false;
    let mut out: Vec<Desc> = vec![];
    let mut cur: Option<Desc> = None;
    for raw in buf.split(|&b| b == b'\n') {
        let line = trim(raw);
        if line.is_empty() || line[0] == b'#' {
            continue;
        }
        let mut tok = line.split(|&b| is_space(b)).filter(|t| !t.is_empty());
        let kw = tok.next().ok_or(PatchError::Parse("empty line"))?;
        match kw {
            b"mode" => {
                if mode_seen {
                    return Err(PatchError::Parse("duplicate mode line"));
                }
                mode_seen = true;
                let v = tok.next().ok_or(PatchError::Parse("mode needs a value"))?;
                mode = match v {
                    b"scan" => ArmMode::Scan,
                    b"patch" => ArmMode::Patch,
                    b"all" | b"ALL" => ArmMode::All,
                    b"d3" | b"D3" => ArmMode::D3,
                    b"gc6" | b"GC6" => ArmMode::Gc6,
                    _ => return Err(PatchError::Parse("mode must be scan, patch, all, d3 or gc6")),
                };
                if tok.next().is_some() {
                    return Err(PatchError::Parse("mode line takes one value"));
                }
            }
            b"table" => {
                if let Some(d) = cur.take() {
                    push_done(&mut out, d, mode)?;
                }
                let sig = tok.next().ok_or(PatchError::Parse("table needs a signature"))?;
                let first_tid = tok.next().ok_or(PatchError::Parse("table needs an OEM table id"))?;
                // OEM Table ID is an 8-byte ACPI field and real firmware
                // uses internal spaces (e.g. `A M I   `). Rejoin the
                // remaining tokens with single spaces; the length cap
                // still rejects stray trailing fields while preserving
                // the field verbatim enough for the cross-check.
                let mut tid = alloc::string::String::from_utf8_lossy(first_tid).into_owned();
                for t in tok {
                    tid.push(' ');
                    tid.push_str(&alloc::string::String::from_utf8_lossy(t));
                }
                if sig.len() != 4 || tid.is_empty() || tid.len() > 8 {
                    return Err(PatchError::Parse("signature must be 4 chars, OEM table id at most 8"));
                }
                let mut d = Desc {
                    sig: [b' '; 4],
                    oem_table_id: [b' '; 8],
                    sha256: [0; 32],
                    edits: Vec::new(),
                };
                d.sig.copy_from_slice(sig);
                d.oem_table_id[..tid.len()].copy_from_slice(tid.as_bytes());
                cur = Some(d);
                cur_has_sha = false;
            }
            b"sha256" => {
                let h = tok.next().ok_or(PatchError::Parse("sha256 needs a value"))?;
                if h.len() != 64 {
                    return Err(PatchError::Parse("sha256 must be 64 hex chars"));
                }
                if tok.next().is_some() {
                    return Err(PatchError::Parse("sha256 takes one hex value"));
                }
                if cur_has_sha {
                    return Err(PatchError::Parse("duplicate sha256 line in one descriptor"));
                }
                let d = cur.as_mut().ok_or(PatchError::Parse("sha256 before any table"))?;
                for i in 0..32 {
                    let hi = hex_nibble(h[2 * i]).ok_or(PatchError::Parse("sha256 has a non-hex char"))?;
                    let lo = hex_nibble(h[2 * i + 1]).ok_or(PatchError::Parse("sha256 has a non-hex char"))?;
                    d.sha256[i] = (hi << 4) | lo;
                }
                cur_has_sha = true;
            }
            b"edit" => {
                let d = cur.as_mut().ok_or(PatchError::Parse("edit before any table"))?;
                if d.edits.len() >= MAX_EDITS {
                    return Err(PatchError::Parse("too many edits in one table"));
                }
                let second = tok.next().ok_or(PatchError::Parse("edit needs a target"))?;
                if second == b"method" {
                    // Locator form: edit method NAME [parent PR] [pick N]
                    let name = tok.next().ok_or(PatchError::Parse("edit method needs a name"))?;
                    let name = parse_nameseg(
                        name,
                        "edit method name must be a 4-char ACPI NameSeg",
                    )?;
                    let mut parent: Option<alloc::string::String> = None;
                    let mut pick: Option<usize> = None;
                    loop {
                        match tok.next() {
                            None => break,
                            Some(b"parent") => {
                                if parent.is_some() {
                                    return Err(PatchError::Parse("duplicate parent"));
                                }
                                let p =
                                    tok.next().ok_or(PatchError::Parse("parent needs a value"))?;
                                parent = Some(parse_nameseg(
                                    p,
                                    "parent must be a 4-char ACPI NameSeg",
                                )?);
                            }
                            Some(b"pick") => {
                                if pick.is_some() {
                                    return Err(PatchError::Parse("duplicate pick"));
                                }
                                let v =
                                    tok.next().ok_or(PatchError::Parse("pick needs a value"))?;
                                let n = parse_u64(v)
                                    .ok_or(PatchError::Parse("pick is not a number"))?
                                    as usize;
                                if n == 0 {
                                    return Err(PatchError::Parse("pick is 1-based"));
                                }
                                pick = Some(n);
                            }
                            Some(_) => {
                                return Err(PatchError::Parse(
                                    "edit method takes name/parent/pick only",
                                ));
                            }
                        }
                    }
                    d.edits.push(EditSpec::Locator {
                        name,
                        parent,
                        pick,
                    });
                } else if second == b"call" {
                    // Call locator form:
                    // edit call CALLEE in CALLER [via SEG]
                    //     [caller-parent SEG] [caller-pick N] [pick N]
                    let callee_tok =
                        tok.next().ok_or(PatchError::Parse("edit call needs a callee"))?;
                    let callee = parse_nameseg(
                        callee_tok,
                        "edit call callee must be a 4-char NameSeg",
                    )?;
                    let in_tok = tok
                        .next()
                        .ok_or(PatchError::Parse("edit call needs `in CALLER`"))?;
                    if in_tok != b"in" {
                        return Err(PatchError::Parse("edit call syntax: CALLEE in CALLER"));
                    }
                    let caller_tok =
                        tok.next().ok_or(PatchError::Parse("edit call needs a caller"))?;
                    let caller = parse_nameseg(
                        caller_tok,
                        "edit call caller must be a 4-char NameSeg",
                    )?;
                    let mut via: Option<String> = None;
                    let mut caller_parent: Option<String> = None;
                    let mut caller_pick: Option<usize> = None;
                    let mut pick: Option<usize> = None;
                    loop {
                        match tok.next() {
                            None => break,
                            Some(b"via") => {
                                if via.is_some() {
                                    return Err(PatchError::Parse("duplicate via"));
                                }
                                let v =
                                    tok.next().ok_or(PatchError::Parse("via needs a value"))?;
                                via = Some(parse_nameseg(
                                    v,
                                    "via must be a 4-char NameSeg",
                                )?);
                            }
                            Some(b"caller-parent") => {
                                if caller_parent.is_some() {
                                    return Err(PatchError::Parse("duplicate caller-parent"));
                                }
                                let v = tok.next().ok_or(PatchError::Parse(
                                    "caller-parent needs a value",
                                ))?;
                                caller_parent = Some(parse_nameseg(
                                    v,
                                    "caller-parent must be a 4-char NameSeg",
                                )?);
                            }
                            Some(b"caller-pick") => {
                                if caller_pick.is_some() {
                                    return Err(PatchError::Parse("duplicate caller-pick"));
                                }
                                let v = tok.next().ok_or(PatchError::Parse(
                                    "caller-pick needs a value",
                                ))?;
                                let n = parse_u64(v)
                                    .ok_or(PatchError::Parse("caller-pick is not a number"))?
                                    as usize;
                                if n == 0 {
                                    return Err(PatchError::Parse("caller-pick is 1-based"));
                                }
                                caller_pick = Some(n);
                            }
                            Some(b"pick") => {
                                if pick.is_some() {
                                    return Err(PatchError::Parse("duplicate pick"));
                                }
                                let v =
                                    tok.next().ok_or(PatchError::Parse("pick needs a value"))?;
                                let n = parse_u64(v)
                                    .ok_or(PatchError::Parse("pick is not a number"))?
                                    as usize;
                                if n == 0 {
                                    return Err(PatchError::Parse("pick is 1-based"));
                                }
                                pick = Some(n);
                            }
                            Some(_) => {
                                return Err(PatchError::Parse(
                                    "edit call takes callee/in/caller/via/caller-parent/caller-pick/pick only",
                                ));
                            }
                        }
                    }
                    d.edits.push(EditSpec::Call {
                        callee,
                        caller,
                        via,
                        caller_parent,
                        caller_pick,
                        pick,
                    });
                } else {
                    // Offset form: edit <off> <old hex> <new hex>
                    let old = tok.next().ok_or(PatchError::Parse("edit needs old bytes"))?;
                    let new = tok.next().ok_or(PatchError::Parse("edit needs new bytes"))?;
                    if tok.next().is_some() {
                        return Err(PatchError::Parse("edit takes exactly 3 fields"));
                    }
                    let off = parse_u64(second)
                        .ok_or(PatchError::Parse("edit offset is not a number"))?
                        as usize;
                    let (ob, ol) = parse_hex_bytes(old)
                        .ok_or(PatchError::Parse("old bytes are not valid hex (max 1024 bytes)"))?;
                    let (nb, nl) = parse_hex_bytes(new)
                        .ok_or(PatchError::Parse("new bytes are not valid hex (max 1024 bytes)"))?;
                    if ol != nl {
                        return Err(PatchError::Parse("old and new must be the same length"));
                    }
                    let mut n = [0u8; MAX_EDIT_BYTES];
                    n[..nl].copy_from_slice(&nb[..nl]);
                    d.edits.push(EditSpec::Offset(Edit { off, old: ob, new: n, len: ol }));
                }
            }
            _ => return Err(PatchError::Parse("unknown keyword")),
        }
    }
    if let Some(d) = cur.take() {
        push_done(&mut out, d, mode)?;
    }
    if out.is_empty() && mode == ArmMode::Patch {
        return Err(PatchError::Parse("no descriptors"));
    }
    Ok((mode, out))
}

/// Backward-compatible byte-only parse (no mode line): offset-form
/// descriptors only. Host tests use this for the legacy grammar.
#[allow(dead_code)]
pub fn parse(buf: &[u8]) -> Result<Vec<Desc>, PatchError> {
    parse_full(buf).map(|(_, d)| d)
}

fn push_done(out: &mut Vec<Desc>, d: Desc, mode: ArmMode) -> Result<(), PatchError> {
    if matches!(mode, ArmMode::Scan | ArmMode::All | ArmMode::D3 | ArmMode::Gc6) {
        return Err(PatchError::Parse(
            "mode scan/all/d3/gc6 takes no table descriptor lines",
        ));
    }
    if mode == ArmMode::Patch {
        if d.sha256 == [0u8; 32] {
            return Err(PatchError::Parse("descriptor without sha256"));
        }
        if d.edits.is_empty() {
            return Err(PatchError::Parse("descriptor without edits"));
        }
    }
    if out.len() >= MAX_DESCS {
        return Err(PatchError::Parse("too many tables"));
    }
    out.push(d);
    Ok(())
}

/// Descriptor token vs. header OEM-string comparison. ACPI pads OEM
/// strings with spaces OR NULs, and the parser pads the token with
/// spaces, so both sides are trimmed of `0x20`/`0x00` before the token
/// must match the field's leading bytes. (TU106 first run: the runtime
/// header carried `PegSsdt\0` while the descriptor token was
/// `PegSsdt<space>` - hash-authorized but NOTE'd; trim both.)
fn trim_pad(mut s: &[u8]) -> &[u8] {
    while let Some((&f, rest)) = s.split_last() {
        if f == b' ' || f == 0 {
            s = rest;
        } else {
            break;
        }
    }
    while let Some((&f, rest)) = s.split_first() {
        if f == b' ' || f == 0 {
            s = rest;
        } else {
            break;
        }
    }
    s
}

pub fn token_matches_field(field: &[u8], tok: &[u8]) -> bool {
    let (f, t) = (trim_pad(field), trim_pad(tok));
    !t.is_empty() && f.len() >= t.len() && &f[..t.len()] == t
}
