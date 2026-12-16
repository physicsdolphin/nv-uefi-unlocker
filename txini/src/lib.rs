//! `\tx.ini` - the optional consolidated stick configuration (issue #290).
//!
//! Why this crate exists: the marker-file UI grew to ~60 zero-byte/content
//! switches and issue #290 asked for one file. The parser and the arm
//! schema live here once (the romcore pattern: no_std + alloc,
//! host-testable, consumed by the loader), so the host tests exercise the
//! exact code the stick runs.
//!
//! Design contract (docs/tx-ini.md carries the operator-facing copy):
//! - markers stay authoritative when no `\tx.ini` exists - zero behavior
//!   change for every fielded stick;
//! - an arm set BOTH in the ini and by its marker file is a refusal - no
//!   silent precedence, the operator removes one of the two;
//! - parse and value errors are refusals; unknown keys are warnings (the
//!   bench knobs deliberately stay marker-file only);
//! - bare `key` lines mean true - a switch must never depend on file
//!   size, only on presence and syntax (the issue #106 zero-byte lesson);
//! - UTF-8 only: a UTF-16 BOM is refused with a re-save instruction
//!   (Notepad's other default); CRLF, LF and CR line endings all work.
//!
//! What the ini deliberately does NOT model: the four early-exit arms
//! (dry-run / agitate-only / fwsec-only / exit-fw) were merged into a
//! `mode` key in the first sketch and un-merged again - in the marker
//! world they are independent booleans and field combinations
//! (dry-run + exit-fw) are legal, so collapsing them would change
//! behavior. The staging axis is not a key at all: the automatic retry
//! ladders (STAGING-FALLBACK / FWSEC-FALLBACK) own band selection
//! end-to-end and the manual VRAM preset was retired 2026-11-25 - its
//! only saving (one failed attempt + one function-level FLR) happens
//! behind the already-dark detached screen, imperceptible to the
//! operator.

#![no_std]

#[cfg(test)]
extern crate std;

extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// The consolidated config file (boot-volume root), parsed by [`parse`].
pub const INI_PATH: &str = "\\tx.ini";

/// Keys that may legitimately appear on more than one line: each line is
/// one list entry (the loader joins them with `\n` before the existing
/// per-site content parsers see them, so those parsers stay untouched).
/// Every other duplicate key is a refusal.
pub const REPEATABLE_KEYS: &[&str] = &["ignore_key", "input_reset", "gop_hide"];

/// Upper bound the loader enforces on the raw file before parsing: a real
/// config is under 1 KiB, so anything near this is the wrong file.
pub const MAX_RAW_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    pub value: Option<String>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// FF FE / FE FF prefix: Notepad's UTF-16 default. Silently ignoring
    /// the whole file would turn "configured" into "defaults", so refuse.
    Utf16Bom,
    InvalidUtf8 { line: u32 },
    BadSyntax { line: u32, why: String },
    DuplicateKey { line: u32, key: String },
}

impl ParseError {
    /// Runtime output (loader log), therefore English-only.
    pub fn message(&self) -> String {
        match self {
            ParseError::Utf16Bom => format!(
                "{INI_PATH} starts with a UTF-16 BOM - re-save it as UTF-8 (BOM is fine) or ANSI"
            ),
            ParseError::InvalidUtf8 { line } => {
                format!("{INI_PATH} line {line}: not valid UTF-8")
            }
            ParseError::BadSyntax { line, why } => format!("{INI_PATH} line {line}: {why}"),
            ParseError::DuplicateKey { line, key } => format!(
                "{INI_PATH} line {line}: key '{key}' set twice - only {REPEATABLE_KEYS:?} may repeat"
            ),
        }
    }
}

fn trim_ascii_ws(s: &str) -> &str {
    s.trim_matches(|c| c == ' ' || c == '\t')
}

/// Parse the raw file into ordered [`Entry`] lines. Comments (`#`, `;`),
/// blank lines and all three line-ending styles are accepted; a UTF-8 BOM
/// is stripped. Everything syntactically dubious is a [`ParseError`] -
/// the loader refuses to run on it instead of guessing.
pub fn parse(raw: &[u8]) -> Result<Vec<Entry>, ParseError> {
    if raw.starts_with(&[0xff, 0xfe]) || raw.starts_with(&[0xfe, 0xff]) {
        return Err(ParseError::Utf16Bom);
    }
    let body = raw.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(raw);
    let mut out: Vec<Entry> = Vec::new();
    for (idx, raw_line) in body
        .split(|&b| b == b'\n' || b == b'\r')
        .enumerate()
    {
        let line = idx as u32 + 1;
        let Ok(text) = core::str::from_utf8(raw_line) else {
            return Err(ParseError::InvalidUtf8 { line });
        };
        let t = trim_ascii_ws(text);
        if t.is_empty() || t.starts_with('#') || t.starts_with(';') {
            continue;
        }
        let (key, value) = match t.split_once('=') {
            Some((k, v)) => (
                trim_ascii_ws(k),
                Some(trim_ascii_ws(v).to_string()),
            ),
            None => (t, None),
        };
        if key.is_empty() {
            return Err(ParseError::BadSyntax {
                line,
                why: "empty key".to_string(),
            });
        }
        if !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(ParseError::BadSyntax {
                line,
                why: format!(
                    "bad key syntax '{key}' (allowed: A-Z a-z 0-9 _ -)"
                ),
            });
        }
        if !REPEATABLE_KEYS.contains(&key) && out.iter().any(|e| e.key == key) {
            return Err(ParseError::DuplicateKey {
                line,
                key: key.to_string(),
            });
        }
        out.push(Entry {
            key: key.to_string(),
            value,
            line,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Resolved arm schema
// ---------------------------------------------------------------------------

/// Output profile family (replaces `\tx-quiet.txt` + `\tx-ultrafast.txt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Normal,
    Quiet,
    Ultrafast,
}

/// Log-commit family - the marker pair was already a three-state ladder
/// in the loader (`\tx-log-commit.txt` = 2, `\tx-log-commit-lines.txt` = 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogCommit {
    Full,
    Lines,
    Off,
}

/// Reconnect family: `On` = native-GOP rebuild, `Off` = dark handoff.
/// Default is `On` EXCEPT when a rebar arm is active (the pair + any GOP
/// reconnect is the proven Code 12 family - the loader then defaults to
/// the dark handoff without asking; rebar_gop remains the explicit
/// opt-in for that ablation shape). The legacy recursive-reconnect path
/// and its marker trio were retired 2026-11-25.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reconnect {
    /// Native-GOP rebuild on the gates the loader already applies.
    On,
    /// No reconnect at all - dark handoff, bootmgfw self-establishes.
    Off,
}

/// WPR-geometry family (replaces `\tx-small-wpr.txt`; `\tx-big-wpr.txt` is
/// the explicit big-heap escape hatch now that small-WPR is the Turing
/// default). The loader folds this with the family: small is the Turing
/// default (the Cyridd CPU-RM placement recipe), big everywhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wpr {
    /// 960 KiB heap, WPR start 1 MiB below the image (Cyridd 40HX recipe).
    Small,
    /// The driver-exact heap formula (88/105 MiB per FB size).
    Big,
}

/// Agitate surgery-element ablation ladder (D#297: the USB4-eGPU form
/// hangs under the zero-write surgery; bridge BME was falsified as the
/// wedge by the reporter's own rc7 round, so the ladder peels the
/// remaining surgery elements one at a time). Every value is a
/// leave-one-out variant of the full surgery EXCEPT `DisconnectOnly`,
/// which is a minimal-only arm (just the disconnects). All values are
/// zero-GPU-write by the agitate contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgitateStage {
    /// The full surgery as-is (same shape `agitate_only = true` gets).
    Full,
    /// Full surgery minus the bridge bus-master enables (the rc7
    /// falsified arm, kept as a reproduction anchor).
    NoBridgeBme,
    /// Full surgery minus the GPU endpoint COMMAND enable (IO|MEM|BME
    /// stay off on the card; BAR reads downstream return garbage by
    /// design and the log labels them).
    NoEndpointCommand,
    /// Full surgery minus the host-side DMA allocations (the ~100 MB
    /// churn; tests the TBT-DMA-remap `_DSM` candidate).
    NoDma,
    /// Minimal arm: the disconnects only (GOP handles if target-owned +
    /// the PCI handle); no claim, no COMMAND, no DMA, no BME, no
    /// rebuild. Tests the DisconnectController event itself.
    DisconnectOnly,
    /// Leave-one-out: the DisconnectController calls are the element held
    /// OUT (claim-first, D#297 ladder round 2). The EXCLUSIVE claim is
    /// attempted straight on the untouched driver stack - if a driver
    /// blocks it the arm logs the per-driver open inventory (each blocker
    /// resolved to its owning image) and aborts; a fallback to
    /// disconnecting would reintroduce the call path under test. The
    /// native-GOP rebuild is held out with it: the console was never torn
    /// down, and a rebuild StartImage would tear bindings back down.
    /// Boot under this arm = disconnect falsified as necessary for claim.
    NoDisconnect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebarRoute {
    Mmio,
    Ecam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebarSetting {
    Read,
    Scan,
    Pair { select: u32, advertise: u32 },
}

/// `\tx.ini` `acpi_patch` tier gate over the `\tx-acpi-patch.txt` arm
/// (2026-12-15): `scan` = the read-only classification tier (the arm
/// runs even without the marker file - a scan needs no content), `patch`
/// = the write tier (demands the descriptor file), `all` = the
/// descriptor-free write tier (same-boot scan + classify + no-op patch
/// of all live targets, v2.2.3-acpi.6 baseline; strong `_ADR` anchor
/// only, read-back/rollback; the old `auto` name was removed in
/// v2.2.3-acpi.9), `d3` = ablation tier patching only D3/rail-cut
/// targets (rule-a/b: PowerResource._OFF and rail-cut helpers; GC6I
/// untouched), `gc6` = ablation tier patching only the GC6 target
/// (rule-c `GC6I`; D3/rail-cut targets untouched). The key GATES the
/// file rather than replacing it, so unlike the merge-family keys it is
/// NOT in the marker-conflict map: the loader checks tier-vs-file-mode
/// semantically at the arm site instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcpiTier {
    Scan,
    Patch,
    All,
    D3,
    Gc6,
}

/// Descriptor-free (`all`/`d3`/`gc6`) patch strategy (`acpi_patch_method`):
/// - `FullNop` (default): whole-method `Return(0)+NoOp` body replacement
///   for every classified target (v2.2.3-acpi.6 behavior);
/// - `ArmSeg`: L1 call-edge surgery - leave the rail-cut methods intact
///   and replace only standalone zero-arg call statements in selected
///   caller arms with NoOp. With no caller list (`arm_seg` unset or
///   `acpi_patch_method = arm_seg`), the loader automatically derives the
///   ambient callers from the AML call graph (methods reachable from
///   `_EJ*` explicit-eject roots are preserved); developers can pin an
///   explicit caller NameSeg list with `acpi_patch_method =
///   arm_seg:_OSC,VDOF,...` or the separate `arm_seg = ...` key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AcpiPatchMethod {
    #[default]
    FullNop,
    ArmSeg,
}

/// Everything the ini said, in typed form. `None`/`false`/empty means
/// "key not set" - the loader then falls back to the marker file, and the
/// conflict check has already guaranteed the two never overlap.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resolved {
    // families
    pub output: Option<Output>,
    pub log_commit: Option<LogCommit>,
    pub reconnect: Option<Reconnect>,
    // early-exit arms (independent booleans by design - see module docs)
    pub dry_run: bool,
    pub agitate_only: bool,
    /// `Some` = the agitate control runs with this surgery-element
    /// ablation level. Mutually exclusive with `agitate_only` (a
    /// double-set is an INI refusal - ambiguous by construction).
    pub agitate_stage: Option<AgitateStage>,
    pub fwsec_only: bool,
    pub exit_fw: bool,
    // booleans
    pub no_log: bool,
    pub no_console: bool,
    pub preserve_log: bool,
    pub relock: bool,
    pub force_continue: bool,
    pub preload: bool,
    pub ebs_watch: bool,
    pub ebs_selftest: bool,
    pub host_probe: bool,
    pub gop_no_reorder: bool,
    pub rebar_gop: bool,
    pub rebar_then_tx: bool,
    pub no_asset_cache: bool,
    /// `Some` = armed; the WPR-geometry family (small/big).
    pub wpr: Option<Wpr>,
    // single-value arms
    /// `Some` = armed; the value is the countdown in seconds (0..=30).
    pub i_know: Option<u64>,
    /// Count-based log-flush cadence, 0..=4096 lines (0 = marker lines
    /// only).
    pub flush_lines: Option<u64>,
    /// FB-size override in GiB, 1..=64 (`\tu10x-fb-gb.txt` semantics).
    pub fb_gb: Option<u64>,
    pub chain_target: Option<String>,
    pub prom_sha256: Option<String>,
    pub select_bdf: Option<String>,
    pub native_gop: Option<String>,
    pub rebar: Option<RebarSetting>,
    pub rebar_route: Option<RebarRoute>,
    /// `Some` = the ACPI-PATCH arm tier is pinned from ini (`scan`/
    /// `patch`); the loader folds this with the descriptor file's own
    /// `mode` line at the arm site (disagreement = arm refusal).
    pub acpi_patch: Option<AcpiTier>,
    /// Descriptor-free patch strategy; default `FullNop`.
    pub acpi_patch_method: AcpiPatchMethod,
    /// Optional 4-char caller NameSeg list for `acpi_patch_method =
    /// arm_seg`. Empty = automatic call-graph caller selection.
    pub arm_seg: Vec<String>,
    /// Stage B experimental arm: allow in-window BAR/bridge placement.
    pub rebar_place: bool,
    /// Stage B expansion tier (ini-only by design: the parent-bridge
    /// window write is a bigger surface than the `\tx-rebar-place.txt`
    /// move tier, so it stays off the marker-file fast path).
    pub rebar_expand: bool,
    /// Operator-asserted Stage B ceiling pool `<hexbase>/<hexlen>`
    /// (ini-only; implies the place+expand arms). Only pin a window
    /// proven in-system (`ssdiag --platform-window`) - asserting decode
    /// the hardware does not have places BAR1 into a black hole.
    pub rebar_place_at: Option<(u64, u64)>,
    /// Diagnostic: force-skip the tx-rebar divisibility/floor guard
    /// (`\tx-rebar-force.txt`). This includes the D#324 floor==0 shape;
    /// a hang means power-off, never a same-session retry.
    pub rebar_force: bool,
    // list arms (one entry per repeated key line)
    pub ignore_key: Vec<String>,
    pub input_reset: Vec<String>,
    pub gop_hide: Vec<String>,
}

/// Marker files an ini key fights with. Empty for unknown keys (they get
/// a warning instead - the bench knobs stay marker-file only on purpose).
fn markers_for(key: &str) -> &'static [&'static str] {
    match key {
        "i_know_what_i_am_doing" => &["\\i_know_what_i_am_doing.txt"],
        "chain_target" => &["\\chain-target.txt"],
        "prom_sha256" => &["\\tx-prom-sha256.txt"],
        "select_bdf" => &["\\tx-select-bdf.txt"],
        "output" => &["\\tx-quiet.txt", "\\tx-ultrafast.txt"],
        "log_commit" => &["\\tx-log-commit.txt", "\\tx-log-commit-lines.txt"],
        "reconnect" => &["\\tx-no-reconnect.txt"],
        "dry_run" => &["\\tx-dry-run.txt"],
        "agitate_only" => &["\\tx-agitate-only.txt"],
        "agitate_stage" => &[],
        "fwsec_only" => &["\\tx-fwsec-only.txt"],
        "exit_fw" => &["\\tx-exit-fw.txt"],
        "no_log" => &["\\tx-no-log.txt"],
        "no_console" => &["\\tx-no-console.txt"],
        "preserve_log" => &["\\tx-preserve-log.txt"],
        "relock" => &["\\tx-relock.txt"],
        "force_continue" => &["\\tx-force-continue.txt"],
        "preload" => &["\\tx-preload.txt"],
        "ebs_watch" => &["\\tx-ebs-watch.txt"],
        "ebs_selftest" => &["\\tx-ebs-selftest.txt"],
        "host_probe" => &["\\tx-host-probe.txt"],
        "gop_no_reorder" => &["\\tx-gop-no-reorder.txt"],
        "rebar" => &["\\tx-rebar.txt", "\\tx-rebar-read.txt", "\\tx-rebar-scan.txt"],
        "rebar_route" => &["\\tx-rebar-ecam.txt"],
        "rebar_gop" => &["\\tx-rebar-gop.txt"],
        "rebar_then_tx" => &["\\tx-rebar-then-tx.txt"],
        "rebar_place" => &["\\tx-rebar-place.txt"],
        // Ini-only arms on purpose (the agitate_stage precedent): no
        // marker-file fast path for the expansion surface.
        "rebar_expand" => &[],
        "rebar_place_at" => &[],
        "rebar_force" => &["\\tx-rebar-force.txt"],
        "no_asset_cache" => &["\\tx-no-asset-cache.txt"],
        "wpr" => &["\\tx-small-wpr.txt", "\\tx-big-wpr.txt"],
        "ignore_key" => &["\\tx-ignore-key.txt"],
        "input_reset" => &["\\input-reset.txt"],
        "gop_hide" => &["\\tx-gop-hide.txt"],
        "native_gop" => &["\\tx-native-gop.txt"],
        "fb_gb" => &["\\tu10x-fb-gb.txt"],
        "flush_lines" => &["\\tx-flush-lines.txt"],
        _ => &[],
    }
}

fn need_value<'a>(e: &'a Entry, errs: &mut Vec<String>) -> Option<&'a str> {
    match e.value.as_deref() {
        Some(v) if !v.is_empty() => Some(v),
        _ => {
            errs.push(format!(
                "{INI_PATH} line {}: key '{}' needs a value",
                e.line, e.key
            ));
            None
        }
    }
}

fn enum_value<'a>(
    e: &'a Entry,
    allowed: &[&str],
    errs: &mut Vec<String>,
) -> Option<&'a str> {
    let v = need_value(e, errs)?;
    if allowed.contains(&v) {
        Some(v)
    } else {
        errs.push(format!(
            "{INI_PATH} line {}: key '{}' wants one of {allowed:?}, got '{v}'",
            e.line, e.key
        ));
        None
    }
}

fn flag_value(e: &Entry, errs: &mut Vec<String>) -> Option<bool> {
    match e.value.as_deref() {
        None => Some(true),
        Some(v) if v.eq_ignore_ascii_case("true") => Some(true),
        Some(v) if v.eq_ignore_ascii_case("false") => Some(false),
        Some(v) => {
            errs.push(format!(
                "{INI_PATH} line {}: key '{}' wants true/false or nothing, got '{v}'",
                e.line, e.key
            ));
            None
        }
    }
}

fn num_value(e: &Entry, min: u64, max: u64, errs: &mut Vec<String>) -> Option<u64> {
    let v = need_value(e, errs)?;
    match v.parse::<u64>() {
        Ok(n) if n >= min && n <= max => Some(n),
        Ok(n) => {
            errs.push(format!(
                "{INI_PATH} line {}: key '{}' value {n} out of range {min}..={max}",
                e.line, e.key
            ));
            None
        }
        Err(_) => {
            errs.push(format!(
                "{INI_PATH} line {}: key '{}' wants a plain decimal number {min}..={max}, got '{v}'",
                e.line, e.key
            ));
            None
        }
    }
}

/// Parse one byte-size token used by the human-friendly ReBAR inputs:
/// `0x<hex>` (bytes), or a decimal number with an `MB`/`GB` suffix
/// (case-insensitive; binary units: 1 MB = 2^20, 1 GB = 2^30 bytes - the
/// Windows/address-space convention, e.g. 128GB = 0x2000000000).
fn parse_byte_size(s: &str) -> Option<u64> {
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        if h.is_empty() {
            return None;
        }
        return u64::from_str_radix(h, 16).ok();
    }
    let up = s.to_ascii_uppercase();
    let (digits, mult) = if let Some(d) = up.strip_suffix("GB") {
        (d, 1u64 << 30)
    } else if let Some(d) = up.strip_suffix("MB") {
        (d, 1u64 << 20)
    } else {
        return None;
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u64>().ok()?.checked_mul(mult)
}

/// Exact power-of-two MiB size -> ReBAR size_idx (`1 MiB << idx`).
fn size_token_to_idx(bytes: u64) -> Option<u32> {
    if bytes < (1 << 20) || !bytes.is_power_of_two() {
        return None;
    }
    let idx = bytes.trailing_zeros() - 20;
    (idx <= 63).then_some(idx)
}

/// `rebar_place_at = <base>/<len>` (each side bytes): a host-decode pool
/// that bounds Stage B expansion when the EFI-readable descriptors are
/// allocations, not capacity (the Z170-A 289 MiB lesson). Each side takes
/// `0x<hex>` bytes or a human-friendly `<n>GB` / `<n>MB` (binary units,
/// e.g. `128GB/64GB` == `0x2000000000/0x1000000000`).
fn parse_place_at(v: &str, line: u32, errs: &mut Vec<String>) -> Option<(u64, u64)> {
    let mut bad = |why: &str| {
        errs.push(format!(
            "{INI_PATH} line {line}: rebar_place_at wants '<base>/<len>' where each side is 0x<hex> bytes or <n>GB / <n>MB (1GB = 2^30 bytes, e.g. 128GB/64GB or 0x2000000000/0x1000000000), got '{v}' - {why}"
        ));
    };
    let Some((b, l)) = v.split_once('/') else {
        bad("no '/' separator");
        return None;
    };
    let (Some(base), Some(len)) = (parse_byte_size(b), parse_byte_size(l)) else {
        bad("size parse failed");
        return None;
    };
    if base == 0 || len == 0 || base.checked_add(len.saturating_sub(1)).is_none() {
        bad("zero or overflowing range");
        return None;
    }
    Some((base, len))
}

/// Left side of `rebar = <target>/<advertise>`: `0` (do not write the
/// select), a decimal size_idx 1..=19, or a size token (`512MB`, `2GB`,
/// `32GB`) converted to its exact `1 MiB << idx` index.
fn parse_rebar_select(text: &str) -> Result<u32, String> {
    if text == "0" {
        return Ok(0);
    }
    if let Ok(n) = text.parse::<u32>() {
        return if (1..=19).contains(&n) {
            Ok(n)
        } else {
            Err(format!(
                "rebar target '{text}' out of range: size_idx wants 0..=19 (0 = don't write)"
            ))
        };
    }
    if let Some(bytes) = parse_byte_size(text) {
        return match size_token_to_idx(bytes) {
            Some(idx) if (1..=19).contains(&idx) => Ok(idx),
            Some(_) => Err(format!(
                "rebar target '{text}' out of range: aperture size_idx must be 1..=19 (2MB..=512GB)"
            )),
            None => Err(format!(
                "rebar target '{text}' is not a power-of-two MB/GB size (e.g. 512MB, 2GB)"
            )),
        };
    }
    Err(format!(
        "rebar target '{text}' is neither a size_idx (0..=19) nor a size like 2GB/512MB"
    ))
}

/// Right side of `rebar = <target>/<advertise>`: `0` (do not write the
/// advertise field), a decimal field 1..=15, or the advertised top size
/// (`128MB`..=`2TB`, e.g. `32GB` -> field 9, `2GB` -> field 5).
fn parse_rebar_advertise(text: &str) -> Result<u32, String> {
    if text == "0" {
        return Ok(0);
    }
    if let Ok(n) = text.parse::<u32>() {
        return if n <= 15 {
            Ok(n)
        } else {
            Err(format!(
                "rebar advertise '{text}' out of range: field wants 0..=15 (0 = don't write)"
            ))
        };
    }
    if let Some(bytes) = parse_byte_size(text) {
        return match size_token_to_idx(bytes) {
            Some(top) if (7..=21).contains(&top) => Ok(top - 6),
            Some(_) => Err(format!(
                "rebar advertise '{text}' out of range: advertised top must be 128MB..=2TB"
            )),
            None => Err(format!(
                "rebar advertise '{text}' is not a power-of-two MB/GB size (e.g. 32GB, 2GB)"
            )),
        };
    }
    Err(format!(
        "rebar advertise '{text}' is neither a field (0..=15) nor a size like 32GB/2GB"
    ))
}

/// A 4-character ACPI NameSeg (first byte `_` or A-Z; rest A-Z/0-9/_).
fn is_name_seg4(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 4 {
        return false;
    }
    let lead = b[0] == b'_' || b[0].is_ascii_uppercase();
    lead && b[1..]
        .iter()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'_')
}

/// Parse a comma-separated list of 4-char caller NameSegs (`arm_seg`).
/// Empty entries, duplicates and non-NameSeg tokens are refusals.
fn parse_arm_seg_list(v: &str, line: u32, errs: &mut Vec<String>) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for raw in v.split(',') {
        let s = trim_ascii_ws(raw);
        if !is_name_seg4(s) {
            errs.push(format!(
                "{INI_PATH} line {line}: arm_seg entry '{s}' is not a 4-char ACPI NameSeg (A-Z/0-9/_, first char A-Z or _)"
            ));
            return None;
        }
        if out.iter().any(|x| x == s) {
            errs.push(format!(
                "{INI_PATH} line {line}: arm_seg entry '{s}' listed twice"
            ));
            return None;
        }
        out.push(s.to_string());
    }
    if out.is_empty() {
        errs.push(format!(
            "{INI_PATH} line {line}: arm_seg needs at least one 4-char caller NameSeg"
        ));
        return None;
    }
    Some(out)
}

/// Validate the parsed entries against the arm schema and detect
/// ini-vs-marker conflicts. `marker` answers "is this marker file present
/// on the stick" (the loader wires `probe_file` in; tests wire a set).
/// Returns the typed config, or every refusal line at once - the loader
/// logs them all so one fix-up round trip is enough.
pub fn resolve(
    entries: &[Entry],
    marker: &mut dyn FnMut(&str) -> bool,
    warnings: &mut Vec<String>,
) -> Result<Resolved, Vec<String>> {
    let mut r = Resolved::default();
    let mut errs: Vec<String> = Vec::new();
    let mut method_key_seen = false;
    let mut arm_seg_key_seen = false;
    let mut inline_arm_seg_seen = false;
    for e in entries {
        // Conflict first: every governed key fights its whole marker set,
        // independently of value validity - a double-set arm is refused
        // even when the ini value itself is also broken.
        for m in markers_for(&e.key) {
            if marker(m) {
                errs.push(format!(
                    "{INI_PATH} key '{}' and marker {m} both set the same arm - remove one of the two",
                    e.key
                ));
            }
        }
        match e.key.as_str() {
            "output" => {
                r.output = enum_value(e, &["normal", "quiet", "ultrafast"], &mut errs).map(
                    |s| match s {
                        "quiet" => Output::Quiet,
                        "ultrafast" => Output::Ultrafast,
                        _ => Output::Normal,
                    },
                );
            }
            "log_commit" => {
                r.log_commit = enum_value(e, &["full", "lines", "off"], &mut errs).map(
                    |s| match s {
                        "lines" => LogCommit::Lines,
                        "off" => LogCommit::Off,
                        _ => LogCommit::Full,
                    },
                );
            }
            "reconnect" => {
                r.reconnect = enum_value(e, &["on", "off"], &mut errs).map(|s| match s {
                    "off" => Reconnect::Off,
                    _ => Reconnect::On,
                });
            }
            "dry_run" => r.dry_run = flag_value(e, &mut errs).unwrap_or(false),
            "agitate_only" => {
                r.agitate_only = flag_value(e, &mut errs).unwrap_or(false);
                if r.agitate_only && r.agitate_stage.is_some() {
                    errs.push(format!(
                        "{} line {}: 'agitate_only' and 'agitate_stage' set the same arm - keep 'agitate_stage' only",
                        INI_PATH, e.line
                    ));
                }
            }
            "agitate_stage" => {
                r.agitate_stage = enum_value(
                    e,
                    &[
                        "full",
                        "no_bridge_bme",
                        "no_endpoint_command",
                        "no_dma",
                        "disconnect_only",
                        "no_disconnect",
                    ],
                    &mut errs,
                )
                .map(|s| match s {
                    "no_bridge_bme" => AgitateStage::NoBridgeBme,
                    "no_endpoint_command" => AgitateStage::NoEndpointCommand,
                    "no_dma" => AgitateStage::NoDma,
                    "disconnect_only" => AgitateStage::DisconnectOnly,
                    "no_disconnect" => AgitateStage::NoDisconnect,
                    _ => AgitateStage::Full,
                });
                if r.agitate_stage.is_some() && r.agitate_only {
                    errs.push(format!(
                        "{} line {}: 'agitate_stage' and 'agitate_only' set the same arm - keep 'agitate_stage' only",
                        INI_PATH, e.line
                    ));
                }
            }
            "fwsec_only" => r.fwsec_only = flag_value(e, &mut errs).unwrap_or(false),
            "exit_fw" => r.exit_fw = flag_value(e, &mut errs).unwrap_or(false),
            "no_log" => r.no_log = flag_value(e, &mut errs).unwrap_or(false),
            "no_console" => r.no_console = flag_value(e, &mut errs).unwrap_or(false),
            "preserve_log" => r.preserve_log = flag_value(e, &mut errs).unwrap_or(false),
            "relock" => r.relock = flag_value(e, &mut errs).unwrap_or(false),
            "force_continue" => r.force_continue = flag_value(e, &mut errs).unwrap_or(false),
            "preload" => r.preload = flag_value(e, &mut errs).unwrap_or(false),
            "ebs_watch" => r.ebs_watch = flag_value(e, &mut errs).unwrap_or(false),
            "ebs_selftest" => r.ebs_selftest = flag_value(e, &mut errs).unwrap_or(false),
            "host_probe" => r.host_probe = flag_value(e, &mut errs).unwrap_or(false),
            "gop_no_reorder" => r.gop_no_reorder = flag_value(e, &mut errs).unwrap_or(false),
            "rebar_gop" => r.rebar_gop = flag_value(e, &mut errs).unwrap_or(false),
            "rebar_then_tx" => r.rebar_then_tx = flag_value(e, &mut errs).unwrap_or(false),
            "rebar_place" => r.rebar_place = flag_value(e, &mut errs).unwrap_or(false),
            "rebar_expand" => r.rebar_expand = flag_value(e, &mut errs).unwrap_or(false),
            "rebar_place_at" => {
                r.rebar_place_at = need_value(e, &mut errs)
                    .and_then(|v| parse_place_at(v, e.line, &mut errs));
            }
            "rebar_force" => r.rebar_force = flag_value(e, &mut errs).unwrap_or(false),
            "acpi_patch" => {
                // Gate over \tx-acpi-patch.txt (scan = read-only tier,
                // patch = pinned-descriptor write tier, all = descriptor-
                // free all-target write tier, d3/gc6 = single-path
                // ablation tiers); no marker-conflict pair - the loader
                // folds it with the file's mode line at the arm. Accept
                // D3/GC6 uppercase too (operator-facing names in the
                // manual); `auto` was removed in v2.2.3-acpi.9.
                r.acpi_patch = enum_value(
                    e,
                    &["scan", "patch", "all", "ALL", "d3", "gc6", "D3", "GC6"],
                    &mut errs,
                )
                .map(|s| match s {
                    "scan" => AcpiTier::Scan,
                    "patch" => AcpiTier::Patch,
                    "all" | "ALL" => AcpiTier::All,
                    "d3" | "D3" => AcpiTier::D3,
                    "gc6" | "GC6" => AcpiTier::Gc6,
                    _ => unreachable!("enum_value only returns listed values"),
                });
            }
            "acpi_patch_method" => {
                method_key_seen = true;
                if let Some(v) = need_value(e, &mut errs) {
                    if v == "full_nop" {
                        r.acpi_patch_method = AcpiPatchMethod::FullNop;
                    } else if v == "arm_seg" {
                        r.acpi_patch_method = AcpiPatchMethod::ArmSeg;
                    } else if let Some(list) = v.strip_prefix("arm_seg:") {
                        inline_arm_seg_seen = true;
                        r.acpi_patch_method = AcpiPatchMethod::ArmSeg;
                        if arm_seg_key_seen {
                            errs.push(format!(
                                "{INI_PATH} line {}: caller list given both inline (arm_seg:<list>) and via the separate 'arm_seg' key - keep one",
                                e.line
                            ));
                        }
                        if let Some(segs) = parse_arm_seg_list(list, e.line, &mut errs) {
                            r.arm_seg = segs;
                        }
                    } else {
                        errs.push(format!(
                            "{INI_PATH} line {}: acpi_patch_method wants 'full_nop', 'arm_seg', or 'arm_seg:<SEG>[,<SEG>...]', got '{v}'",
                            e.line
                        ));
                    }
                }
            }
            "arm_seg" => {
                arm_seg_key_seen = true;
                if inline_arm_seg_seen {
                    errs.push(format!(
                        "{INI_PATH} line {}: caller list given both via the separate 'arm_seg' key and inline (arm_seg:<list>) - keep one",
                        e.line
                    ));
                }
                if let Some(v) = need_value(e, &mut errs) {
                    if let Some(segs) = parse_arm_seg_list(v, e.line, &mut errs) {
                        r.arm_seg = segs;
                    }
                }
            }
            "no_asset_cache" => r.no_asset_cache = flag_value(e, &mut errs).unwrap_or(false),
            "wpr" => {
                r.wpr = enum_value(e, &["small", "big"], &mut errs).map(|s| match s {
                    "big" => Wpr::Big,
                    _ => Wpr::Small,
                });
            }
            "i_know_what_i_am_doing" => {
                // Bare key (or `key =`) = armed with the default countdown;
                // otherwise a strict 0..=30 (the marker parser clamps, the
                // ini refuses - a typo'd countdown must not boot as 5).
                r.i_know = match e.value.as_deref() {
                    None | Some("") => Some(5),
                    Some(v) => match v.parse::<u64>() {
                        Ok(n) if n <= 30 => Some(n),
                        Ok(n) => {
                            errs.push(format!(
                                "{INI_PATH} line {}: i_know_what_i_am_doing value {n} out of range 0..=30",
                                e.line
                            ));
                            None
                        }
                        Err(_) => {
                            errs.push(format!(
                                "{INI_PATH} line {}: i_know_what_i_am_doing wants seconds 0..=30 (or nothing for the default 5), got '{v}'",
                                e.line
                            ));
                            None
                        }
                    },
                };
            }
            "flush_lines" => r.flush_lines = num_value(e, 0, 4096, &mut errs),
            "fb_gb" => r.fb_gb = num_value(e, 1, 64, &mut errs),
            "chain_target" => r.chain_target = need_value(e, &mut errs).map(str::to_string),
            "prom_sha256" => r.prom_sha256 = need_value(e, &mut errs).map(str::to_string),
            "select_bdf" => r.select_bdf = need_value(e, &mut errs).map(str::to_string),
            "native_gop" => r.native_gop = need_value(e, &mut errs).map(str::to_string),
            "rebar_route" => {
                r.rebar_route =
                    enum_value(e, &["mmio", "ecam"], &mut errs).map(|s| match s {
                        "ecam" => RebarRoute::Ecam,
                        _ => RebarRoute::Mmio,
                    });
            }
            "rebar" => {
                let v = need_value(e, &mut errs);
                r.rebar = v.and_then(|v| match v {
                    "read" => Some(RebarSetting::Read),
                    "scan" => Some(RebarSetting::Scan),
                    _ => {
                        // Grammar is ALWAYS "<target>/<advertise>"; each
                        // side is either a size_idx (target 0..=19,
                        // advertise field 0..=15) or a human-sized token
                        // (left = selected aperture, right = advertised
                        // top; e.g. 2GB/32GB == 11/9, 32GB/32GB == 15/9).
                        // 0 on a side = do not write that side, "0/0" =
                        // skip the whole arm. Bare ("11") and half-slash
                        // ("9/", "/9") forms are refused.
                        let Some((s, a)) = v.split_once('/') else {
                            errs.push(format!(
                                "{INI_PATH} line {}: rebar wants 'read', 'scan' or '<target>/<advertise>' (size_idx or sizes like 2GB/32GB; 0 = don't write that side, e.g. '{v}/0' or '0/0'), got '{v}'",
                                e.line
                            ));
                            return None;
                        };
                        let sel = match parse_rebar_select(s) {
                            Ok(x) => x,
                            Err(why) => {
                                errs.push(format!("{INI_PATH} line {}: {why}", e.line));
                                return None;
                            }
                        };
                        let adv = match parse_rebar_advertise(a) {
                            Ok(x) => x,
                            Err(why) => {
                                errs.push(format!("{INI_PATH} line {}: {why}", e.line));
                                return None;
                            }
                        };
                        if sel == 0 && adv == 0 {
                            // "0/0" = the whole rebar arm is skipped: no
                            // claim, no SBR, no write. Represented as None
                            // so the loader treats it exactly like absence.
                            None
                        } else {
                            Some(RebarSetting::Pair {
                                select: sel,
                                advertise: adv,
                            })
                        }
                    }
                });
            }
            "ignore_key" | "input_reset" | "gop_hide" => {
                let list = match e.key.as_str() {
                    "ignore_key" => &mut r.ignore_key,
                    "input_reset" => &mut r.input_reset,
                    _ => &mut r.gop_hide,
                };
                if let Some(v) = need_value(e, &mut errs) {
                    list.push(v.to_string());
                }
            }
            _ => warnings.push(format!(
                "{INI_PATH} line {}: unknown key '{}' ignored - bench knobs stay marker-file only (docs/tx-ini.md)",
                e.line, e.key
            )),
        }
    }
    // A separate `arm_seg` list implies arm_seg mode when the method key
    // is absent; pairing it with an explicit `full_nop` is a refusal.
    if arm_seg_key_seen && !method_key_seen {
        r.acpi_patch_method = AcpiPatchMethod::ArmSeg;
    }
    if arm_seg_key_seen
        && method_key_seen
        && r.acpi_patch_method == AcpiPatchMethod::FullNop
    {
        errs.push(format!(
            "{INI_PATH}: 'arm_seg' conflicts with acpi_patch_method = full_nop - remove arm_seg or set acpi_patch_method = arm_seg"
        ));
    }
    if errs.is_empty() {
        Ok(r)
    } else {
        Err(errs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec as StdVec;

    fn entries(raw: &str) -> StdVec<Entry> {
        parse(raw.as_bytes()).expect("parse")
    }
    fn no_markers(_: &str) -> bool {
        false
    }
    fn resolve_ok(raw: &str) -> Resolved {
        let mut w = StdVec::new();
        resolve(&entries(raw), &mut no_markers, &mut w).expect("resolve")
    }
    fn resolve_err(raw: &str) -> StdVec<String> {
        let mut w = StdVec::new();
        resolve(&entries(raw), &mut no_markers, &mut w).expect_err("resolve")
    }

    // ---- parser ------------------------------------------------------

    #[test]
    fn utf16_bom_refused() {
        assert_eq!(parse(&[0xff, 0xfe, b'a']), Err(ParseError::Utf16Bom));
        assert_eq!(parse(&[0xfe, 0xff, b'a']), Err(ParseError::Utf16Bom));
        // a lone 0xFF is not a BOM - it surfaces as invalid UTF-8 instead
        assert!(matches!(parse(&[0xff]), Err(ParseError::InvalidUtf8 { line: 1 })));
    }

    #[test]
    fn utf8_bom_stripped() {
        let es = parse(b"\xEF\xBB\xBFrelock\n").expect("parse");
        assert_eq!(es.len(), 1);
        assert_eq!(es[0].key, "relock");
        assert_eq!(es[0].line, 1);
    }

    #[test]
    fn line_endings_and_comments() {
        let es = entries("# c1\r\n; c2\r\n\r\nrelock\n\rno_log\r dry_run = true \r\n");
        let keys: StdVec<&str> = es.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, ["relock", "no_log", "dry_run"]);
        assert!(es.iter().all(|e| e.value.is_none() || e.value.as_deref() == Some("true")));
    }

    #[test]
    fn values_trim_and_keep_inner_equals() {
        let es = entries("chain_target = \\EFI\\Microsoft\\Boot\\bootmgfw.efi\nx = a=b\n");
        assert_eq!(es[0].value.as_deref(), Some("\\EFI\\Microsoft\\Boot\\bootmgfw.efi"));
        assert_eq!(es[1].value.as_deref(), Some("a=b"));
    }

    #[test]
    fn bad_syntax_refused() {
        assert!(matches!(
            parse(b"= 5\n"),
            Err(ParseError::BadSyntax { why, .. }) if why.contains("empty key")
        ));
        assert!(matches!(
            parse(b"bad key = 1\n"),
            Err(ParseError::BadSyntax { line: 1, .. })
        ));
        assert!(matches!(
            parse(b"ok\n\xff\xfe bad\n"),
            Err(ParseError::InvalidUtf8 { line: 2 })
        ));
    }

    #[test]
    fn duplicate_refused_repeatable_not() {
        assert!(matches!(
            parse(b"relock\nrelock\n"),
            Err(ParseError::DuplicateKey { key, .. }) if key == "relock"
        ));
        assert_eq!(entries("ignore_key = 1\nignore_key = 2\n").len(), 2);
    }

    // ---- resolver: booleans ------------------------------------------

    #[test]
    fn flags_bare_true_false() {
        let r = resolve_ok("relock\nno_log = true\npreload = FALSE\n");
        assert!(r.relock && r.no_log);
        assert!(!r.preload);
        assert!(resolve_err("relock = yes").len() == 1);
    }

    #[test]
    fn preserve_log_flag() {
        let r = resolve_ok("preserve_log\n");
        assert!(r.preserve_log);
        assert!(!r.no_log && !r.no_console);
    }

    // ---- resolver: families ------------------------------------------

    #[test]
    fn families_happy_and_typo() {
        let r = resolve_ok("output = ultrafast\nlog_commit = lines\nreconnect = off\n");
        assert_eq!(r.output, Some(Output::Ultrafast));
        assert_eq!(r.log_commit, Some(LogCommit::Lines));
        assert_eq!(r.reconnect, Some(Reconnect::Off));
        let errs = resolve_err("output = fast\nlog_commit = always\nreconnect = legacy\n");
        assert_eq!(errs.len(), 3);
        assert!(errs[2].contains("legacy")); // retired value names are refusals now
    }

    #[test]
    fn family_bare_key_needs_value() {
        assert!(resolve_err("reconnect").len() == 1);
    }

    // ---- resolver: numbers -------------------------------------------

    #[test]
    fn i_know_bare_and_strict() {
        assert_eq!(resolve_ok("i_know_what_i_am_doing").i_know, Some(5));
        assert_eq!(resolve_ok("i_know_what_i_am_doing = 0").i_know, Some(0));
        assert_eq!(resolve_ok("i_know_what_i_am_doing = 30").i_know, Some(30));
        assert!(!resolve_err("i_know_what_i_am_doing = 31").is_empty());
        assert!(!resolve_err("i_know_what_i_am_doing = 5s").is_empty());
        assert_eq!(resolve_ok("i_know_what_i_am_doing =").i_know, Some(5));
    }

    #[test]
    fn flush_lines_and_fb_gb_ranges() {
        assert_eq!(resolve_ok("flush_lines = 4096").flush_lines, Some(4096));
        assert_eq!(resolve_ok("flush_lines = 0").flush_lines, Some(0));
        assert!(!resolve_err("flush_lines = 4097").is_empty());
        assert_eq!(resolve_ok("fb_gb = 8").fb_gb, Some(8));
        assert!(!resolve_err("fb_gb = 0").is_empty());
        assert!(!resolve_err("fb_gb = 65").is_empty());
    }

    // ---- resolver: rebar ---------------------------------------------

    #[test]
    fn rebar_shapes() {
        assert_eq!(resolve_ok("rebar = read").rebar, Some(RebarSetting::Read));
        assert_eq!(resolve_ok("rebar = scan").rebar, Some(RebarSetting::Scan));
        assert_eq!(
            resolve_ok("rebar = 11/9").rebar,
            Some(RebarSetting::Pair { select: 11, advertise: 9 })
        );
        assert_eq!(
            resolve_ok("rebar = 10/7").rebar,
            Some(RebarSetting::Pair { select: 10, advertise: 7 })
        );
        // 0 = don't write that side; 0/0 = skip the whole arm (None)
        assert_eq!(
            resolve_ok("rebar = 11/0").rebar,
            Some(RebarSetting::Pair { select: 11, advertise: 0 })
        );
        assert_eq!(
            resolve_ok("rebar = 0/9").rebar,
            Some(RebarSetting::Pair { select: 0, advertise: 9 })
        );
        assert_eq!(resolve_ok("rebar = 0/0").rebar, None);
        assert_eq!(resolve_ok("rebar_route = ecam").rebar_route, Some(RebarRoute::Ecam));
        // bare / half-slash forms are refusals now (spell 0 explicitly)
        assert!(!resolve_err("rebar = 11").is_empty());
        assert!(!resolve_err("rebar = 9/").is_empty());
        assert!(!resolve_err("rebar = /9").is_empty());
        assert!(!resolve_err("rebar = 11/16").is_empty());
        assert!(!resolve_err("rebar = 20/9").is_empty());
        assert!(!resolve_err("rebar = a/b").is_empty());
    }

    #[test]
    fn rebar_accepts_human_size_inputs() {
        // Left = selected aperture size; right = advertised top size.
        assert_eq!(
            resolve_ok("rebar = 32GB/32GB").rebar,
            Some(RebarSetting::Pair { select: 15, advertise: 9 })
        );
        assert_eq!(
            resolve_ok("rebar = 2GB/32GB").rebar,
            Some(RebarSetting::Pair { select: 11, advertise: 9 })
        );
        assert_eq!(
            resolve_ok("rebar = 512MB/32GB").rebar,
            Some(RebarSetting::Pair { select: 9, advertise: 9 })
        );
        assert_eq!(
            resolve_ok("rebar = 32GB/2GB").rebar,
            Some(RebarSetting::Pair { select: 15, advertise: 5 })
        );
        assert_eq!(
            resolve_ok("rebar = 0/32GB").rebar,
            Some(RebarSetting::Pair { select: 0, advertise: 9 })
        );
        assert_eq!(
            resolve_ok("rebar = 2GB/0").rebar,
            Some(RebarSetting::Pair { select: 11, advertise: 0 })
        );
        assert_eq!(
            resolve_ok("rebar = 32gb/32gb").rebar,
            Some(RebarSetting::Pair { select: 15, advertise: 9 })
        );
        // non-power-of-two / below the smallest representable rung / bare:
        assert!(!resolve_err("rebar = 3GB/32GB").is_empty());
        assert!(!resolve_err("rebar = 1MB/32GB").is_empty());
        assert!(!resolve_err("rebar = 2GB/64MB").is_empty());
        assert!(!resolve_err("rebar = 2GB").is_empty());
    }

    #[test]
    fn rebar_place_and_force_shapes() {
        assert!(resolve_ok("rebar_place").rebar_place);
        assert!(resolve_ok("rebar_place = true").rebar_place);
        assert!(!resolve_ok("rebar_place = false").rebar_place);
        assert!(resolve_ok("rebar_force").rebar_force);
        assert!(resolve_ok("rebar_force = true").rebar_force);
        assert!(!resolve_ok("rebar_force = false").rebar_force);
        // unknown values are refusals, not silent defaults
        assert!(!resolve_err("rebar_place = perhaps").is_empty());
        assert!(!resolve_err("rebar_force = perhaps").is_empty());
        // rebar_fit was removed: the key is now an unsupported-key warning
        // (no effect) and its marker no longer conflicts with anything.
        assert_eq!(markers_for("rebar_fit"), &[] as &[&str]);
    }

    #[test]
    fn rebar_expand_and_place_at_shapes() {
        // rebar_expand: ini-only boolean tier (no marker fast path).
        assert!(resolve_ok("rebar_expand").rebar_expand);
        assert!(resolve_ok("rebar_expand = true").rebar_expand);
        assert!(!resolve_ok("rebar_expand = false").rebar_expand);
        assert!(!resolve_err("rebar_expand = perhaps").is_empty());
        assert_eq!(markers_for("rebar_expand"), &[] as &[&str]);
        // rebar_place_at: pinned ceiling pool, 0x hex bytes or human GB/MB.
        assert_eq!(
            resolve_ok("rebar_place_at = 0x2000000000/0x800000000").rebar_place_at,
            Some((0x2000_0000_00, 0x8_0000_0000))
        );
        assert_eq!(
            resolve_ok("rebar_place_at = 0x4000000000/0x100000000").rebar_place_at,
            Some((0x4000_0000_00, 0x1_0000_0000))
        );
        assert_eq!(
            resolve_ok("rebar_place_at = 128GB/64GB").rebar_place_at,
            Some((0x2000_0000_00, 0x1000_0000_00))
        );
        assert_eq!(
            resolve_ok("rebar_place_at = 128gb/64gb").rebar_place_at,
            Some((0x2000_0000_00, 0x1000_0000_00))
        );
        assert_eq!(
            resolve_ok("rebar_place_at = 0x2000000000/64GB").rebar_place_at,
            Some((0x2000_0000_00, 0x1000_0000_00))
        );
        assert_eq!(
            resolve_ok("rebar_place_at = 512MB/2GB").rebar_place_at,
            Some((0x2000_0000, 0x8000_0000))
        );
        assert_eq!(resolve_ok("rebar = read").rebar_place_at, None);
        assert_eq!(markers_for("rebar_place_at"), &[] as &[&str]);
        // decimal without unit / missing side / zero / overflow: refusals
        assert!(!resolve_err("rebar_place_at = 2000000000/800000000").is_empty());
        assert!(!resolve_err("rebar_place_at = 0GB/64GB").is_empty());
        assert!(!resolve_err("rebar_place_at = 128GB/0").is_empty());
        assert!(!resolve_err("rebar_place_at = 1.5GB/2GB").is_empty());
        assert!(!resolve_err("rebar_place_at = 999999999999GB/2GB").is_empty());
        assert!(!resolve_err("rebar_place_at = 0x2000000000").is_empty());
        assert!(!resolve_err("rebar_place_at = 0x0/0x1000").is_empty());
        assert!(!resolve_err("rebar_place_at = 0xffffffffffffffff/0x10").is_empty());
        assert!(!resolve_err("rebar_place_at").is_empty());
    }

    #[test]
    fn acpi_patch_tier_shapes() {
        assert_eq!(resolve_ok("acpi_patch = scan").acpi_patch, Some(AcpiTier::Scan));
        assert_eq!(resolve_ok("acpi_patch = patch").acpi_patch, Some(AcpiTier::Patch));
        assert_eq!(resolve_ok("acpi_patch = all").acpi_patch, Some(AcpiTier::All));
        assert_eq!(resolve_ok("acpi_patch = ALL").acpi_patch, Some(AcpiTier::All));
        assert_eq!(resolve_ok("acpi_patch = d3").acpi_patch, Some(AcpiTier::D3));
        assert_eq!(resolve_ok("acpi_patch = D3").acpi_patch, Some(AcpiTier::D3));
        assert_eq!(resolve_ok("acpi_patch = gc6").acpi_patch, Some(AcpiTier::Gc6));
        assert_eq!(resolve_ok("acpi_patch = GC6").acpi_patch, Some(AcpiTier::Gc6));
        // unknown tier / removed `auto` alias / bare key = refusals
        assert!(!resolve_err("acpi_patch = auto").is_empty());
        assert!(!resolve_err("acpi_patch = maybe").is_empty());
        assert!(!resolve_err("acpi_patch").is_empty());
        // default stays None (arm governed by the marker file alone)
        assert_eq!(resolve_ok("output = quiet").acpi_patch, None);
        // deliberately NOT in the marker-conflict map: the key gates the
        // descriptor file, the loader folds them at the arm site
        assert_eq!(markers_for("acpi_patch"), &[] as &[&str]);
    }

    #[test]
    fn acpi_patch_method_shapes() {
        // Default is full_nop with no arm_seg list.
        let r = resolve_ok("output = quiet");
        assert_eq!(r.acpi_patch_method, AcpiPatchMethod::FullNop);
        assert!(r.arm_seg.is_empty());

        let r = resolve_ok("acpi_patch_method = full_nop");
        assert_eq!(r.acpi_patch_method, AcpiPatchMethod::FullNop);
        assert!(r.arm_seg.is_empty());

        // Bare arm_seg = automatic call-graph selection (empty list).
        let r = resolve_ok("acpi_patch_method = arm_seg");
        assert_eq!(r.acpi_patch_method, AcpiPatchMethod::ArmSeg);
        assert!(r.arm_seg.is_empty());

        // Inline developer list (option 2 form) and separate key (option 1).
        let r = resolve_ok("acpi_patch_method = arm_seg:_OSC,VDOF,_PS3,NVJT");
        assert_eq!(r.acpi_patch_method, AcpiPatchMethod::ArmSeg);
        assert_eq!(r.arm_seg, ["_OSC", "VDOF", "_PS3", "NVJT"]);
        let r = resolve_ok("arm_seg = _OSC,VDOF\nacpi_patch_method = arm_seg");
        assert_eq!(r.acpi_patch_method, AcpiPatchMethod::ArmSeg);
        assert_eq!(r.arm_seg, ["_OSC", "VDOF"]);
        // Separate key alone implies arm_seg mode.
        let r = resolve_ok("arm_seg = _PS3");
        assert_eq!(r.acpi_patch_method, AcpiPatchMethod::ArmSeg);
        assert_eq!(r.arm_seg, ["_PS3"]);

        // Refusals: bare/unknown method value, malformed list, duplicate
        // entry, conflicting full_nop + arm_seg, double list definition.
        assert!(!resolve_err("acpi_patch_method").is_empty());
        assert!(!resolve_err("acpi_patch_method = auto").is_empty());
        assert!(!resolve_err("acpi_patch_method = arm_seg:").is_empty());
        assert!(!resolve_err("acpi_patch_method = arm_seg:OSC").is_empty());
        assert!(!resolve_err("acpi_patch_method = arm_seg:osc").is_empty());
        assert!(!resolve_err("acpi_patch_method = arm_seg:_OSC,").is_empty());
        assert!(!resolve_err("arm_seg = _OSC,_OSC").is_empty());
        assert!(!resolve_err("acpi_patch_method = full_nop\narm_seg = _OSC").is_empty());
        assert!(!resolve_err(
            "acpi_patch_method = arm_seg:_OSC\narm_seg = VDOF"
        )
        .is_empty());
        assert_eq!(markers_for("acpi_patch_method"), &[] as &[&str]);
        assert_eq!(markers_for("arm_seg"), &[] as &[&str]);
    }

    #[test]
    fn acpi_dump_arm_removed() {
        // The old tx.ini key is now an unknown key (warning, ignored);
        // its marker is no longer in any conflict map; scan carries the
        // raw dump behavior.
        assert_eq!(markers_for("acpi_dump"), &[] as &[&str]);
        let es = entries("acpi_dump = true\n");
        let mut w = StdVec::new();
        let mut no = |_: &str| false;
        let r = resolve(&es, &mut no, &mut w).expect("unknown key only warns");
        assert_eq!(r, Resolved::default());
        assert!(w.iter().any(|s| s.contains("unknown key 'acpi_dump'")));
    }

    // ---- resolver: conflicts -----------------------------------------

    #[test]
    fn rebar_force_conflicts_with_marker() {
        let es = entries("rebar_force\n");
        let mut w = StdVec::new();
        let mut set = |p: &str| p == "\\tx-rebar-force.txt";
        let errs = resolve(&es, &mut set, &mut w).expect_err("conflict");
        assert!(errs.iter().any(|e| e.contains("\\tx-rebar-force.txt")));
    }

    #[test]
    fn conflicts_refuse_with_marker_named() {
        let es = entries("relock\noutput = quiet\n");
        let mut w = StdVec::new();
        let mut set = |p: &str| p == "\\tx-relock.txt" || p == "\\tx-ultrafast.txt";
        let errs = resolve(&es, &mut set, &mut w).expect_err("conflict");
        assert_eq!(errs.len(), 2);
        assert!(errs[0].contains("\\tx-relock.txt"));
        assert!(errs[1].contains("\\tx-ultrafast.txt"));
        assert!(errs.iter().all(|e| e.contains("remove one of the two")));
    }

    #[test]
    fn conflict_beats_bad_value() {
        // double-set arm is reported even when the ini value is also junk
        let es = entries("reconnect = wat\n");
        let mut w = StdVec::new();
        let mut set = |p: &str| p == "\\tx-no-reconnect.txt";
        let errs = resolve(&es, &mut set, &mut w).expect_err("both");
        assert!(errs.iter().any(|e| e.contains("both set the same arm")));
        assert!(errs.iter().any(|e| e.contains("off"))); // enum error lists the allowed set
    }

    // ---- resolver: the wpr geometry family ----------------------------

    #[test]
    fn wpr_key_resolves_both_values() {
        assert_eq!(resolve_ok("wpr = small").wpr, Some(Wpr::Small));
        assert_eq!(resolve_ok("wpr = big").wpr, Some(Wpr::Big));
        // enum-key convention: the bare form is a refusal (same as
        // `reconnect` without a value) - spell the geometry explicitly
        assert!(!resolve_err("wpr").is_empty());
        assert!(!resolve_err("wpr = medium").is_empty());
    }

    #[test]
    fn wpr_key_fights_both_geometry_markers() {
        // the ini key governs BOTH marker files - either combination is a
        // refusal (the marker-vs-marker pair itself is refused in the
        // loader's init, outside the ini machinery)
        let es = entries("wpr = small\n");
        let mut w = StdVec::new();
        let mut set = |p: &str| p == "\\tx-big-wpr.txt";
        let errs = resolve(&es, &mut set, &mut w).expect_err("conflict");
        assert!(errs[0].contains("\\tx-big-wpr.txt"));
        let es = entries("wpr = big\n");
        let mut w = StdVec::new();
        let mut set = |p: &str| p == "\\tx-small-wpr.txt";
        let errs = resolve(&es, &mut set, &mut w).expect_err("conflict");
        assert!(errs[0].contains("\\tx-small-wpr.txt"));
    }

    // ---- resolver: lists and unknowns ---------------------------------

    #[test]
    fn lists_accumulate_in_order() {
        let r = resolve_ok("ignore_key = 4242\nignore_key = 13\ninput_reset = usb 10de:2684\n");
        assert_eq!(r.ignore_key, ["4242", "13"]);
        assert_eq!(r.input_reset, ["usb 10de:2684"]);
    }

    #[test]
    fn unknown_key_warns_but_resolves() {
        let mut w = StdVec::new();
        let r = resolve(&entries("tx-no-canary\n"), &mut no_markers, &mut w).expect("ok");
        assert!(!r.no_log);
        assert_eq!(w.len(), 1);
        assert!(w[0].contains("unknown key 'tx-no-canary'"));
    }

    #[test]
    fn marker_only_knobs_are_unknown_keys() {
        // spot-check the bench set stays out of the schema (sec_base went
        // back to marker-only with the 2026-11-25 schema trim)
        for k in [
            "tx-no-canary",
            "tx-ptimer-seed",
            "tx-no-flr",
            "tu10x-no-ss",
            "pre-flr-on",
            "sec_base",
        ] {
            let mut w = StdVec::new();
            let raw = format!("{k}\n");
            resolve(&entries(&raw), &mut no_markers, &mut w).expect("resolve");
            assert_eq!(w.len(), 1, "{k} should be unknown");
        }
    }
}
