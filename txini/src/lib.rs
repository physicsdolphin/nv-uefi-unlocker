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
pub const REPEATABLE_KEYS: &[&str] = &["ignore_key", "input_reset", "gop_hide", "rebar", "rebar_place_at"];

/// Upper bound the loader enforces on the raw file before parsing: a real
/// config is under 1 KiB, so anything near this is the wrong file.
pub const MAX_RAW_BYTES: usize = 64 * 1024;

/// `console_auto_ms` bounds/default (issue #360 slow-GOP auto-mute): the
/// 16-line median console mirror duration threshold in milliseconds. The
/// documented range is 20..=5000 (normal consoles measure ~1-10 ms/line,
/// #360's slow iGPU GOP measured a 422 ms/line median after the panel
/// filled); values outside the range are refusals in the ini.
pub const CONSOLE_AUTO_MS_DEFAULT: u64 = 100;
pub const CONSOLE_AUTO_MS_MIN: u64 = 20;
pub const CONSOLE_AUTO_MS_MAX: u64 = 5000;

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
    let mut line = 1u32;
    let mut i = 0usize;
    while i <= body.len() {
        let mut j = i;
        while j < body.len() && body[j] != b'\n' && body[j] != b'\r' {
            j += 1;
        }
        parse_line(&body[i..j], line, &mut out)?;
        if j >= body.len() {
            break;
        }
        // CRLF is ONE line break; lone CR / lone LF also terminate a line.
        if body[j] == b'\r' && body.get(j + 1) == Some(&b'\n') {
            j += 1;
        }
        i = j + 1;
        line += 1;
    }
    Ok(out)
}

fn parse_line(raw_line: &[u8], line: u32, out: &mut Vec<Entry>) -> Result<(), ParseError> {
    let Ok(text) = core::str::from_utf8(raw_line) else {
        return Err(ParseError::InvalidUtf8 { line });
    };
    let t = trim_ascii_ws(text);
    if t.is_empty() || t.starts_with('#') || t.starts_with(';') {
        return Ok(());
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
    Ok(())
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

/// Console mirror policy (issue #360): replaces the boolean `no_console`
/// arm with one family. `On` = always mirror (auto slow-GOP detection
/// disabled); `Auto` (default) = mirror on, a 16-line median above the
/// threshold (`console_auto_ms`, default 100 ms) switches the mirror off
/// for the rest of the run while the file log continues; `Off` = never
/// mirror from boot (the old `no_console = true` / `\tx-no-console.txt`).
/// Legacy `no_console` folds into this family in [`resolve`] (`true` ->
/// `Off`, `false` -> `On`); setting both keys is a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleMode {
    On,
    Auto,
    Off,
}

/// Reconnect family: `On` = native-GOP rebuild, `Off` = dark handoff.
/// Default is `On` for every boot including rebar arms (the combined
/// rebar_then_tx flow rebuilds once at the TX tail; the intermediate
/// rebuild is skipped; `reconnect = off` opts out globally, and the
/// rebar-only arm also honors `rebar_gop = false`).
/// The legacy recursive-reconnect path and its marker trio were retired
/// 2026-11-25.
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
    /// Default: the XVE ReBAR pair (0x88610 advertisement override +
    /// 0x88bc0 size select) through the XVE MMIO mirror. The legacy
    /// spelling `mmio` maps to this variant.
    XvePair,
    /// Cyridd/cmpunlocker activation-register route on the XVE MMIO page:
    /// CFG 0x88dcc is the advertisement write, so its selector comes from
    /// the right-hand `advertise` field (top size_idx = advertise + 6,
    /// selector = top - 6 = advertise); the same 0x88bc0 control selects
    /// the left-hand `size_idx`. CYA 0x88724 is read for the log only (1f07
    /// bench: host CYA write 0x30 reads back stock 0x08; CFG alone widened
    /// CAP). A zero advertise side skips CFG; a zero select side skips CTL.
    /// No SKU allowlist: every SKU is attempted and every CFG/CTL write is
    /// read back; any mismatch restores and refuses.
    CyaCfg,
    /// Legacy ECAM-direct XVE pair route (kept for existing sticks and the
    /// `\tx-rebar-ecam.txt` marker). Not combinable with `CyaCfg`.
    /// Turing config-space ReBAR override (`0x610` + `0xbbc` + `0xbc0`)
    /// reached through PciIo extended config when the firmware permits it,
    /// otherwise through strictly validated ECAM. This route never touches
    /// the BAR0 XVE page and therefore does not require SBR.
    Config,
    /// Ada SEC2 CYA/CFG payload backend (explicit opt-in; requires a pinned
    /// falcgen `--gate bar1` payload asset and hardware gating). Host CYA/CFG
    /// writes are never attempted on Ada.
    Sec2Cfg,
    /// Legacy ECAM-direct XVE pair route (kept for existing sticks and the
    /// `\tx-rebar-ecam.txt` marker). Not combinable with `CyaCfg`.
    Ecam,
    /// INI-only automatic activation ladder. Family-filtered candidates:
    /// Turing `config -> xve_pair -> cya_cfg`; Ampere `xve_pair -> cya_cfg`
    /// (with `rebar_cap` only `xve_pair`); Ada default payload `xve_pair`
    /// only; unknown family `xve_pair`. Legacy `ecam` and the `sec2_cfg`
    /// placeholder are never auto-selected.
    Auto,
}

impl RebarRoute {
    /// 40-series (AD10x) default payload compatibility: the rc6 default
    /// FEAT_PLM+XVE_PLM+RECONFIG_PLM+FEAT_PLM_0+XVE_D4_PLM+XVE_D0_PLM payload only opens gates and leaves
    /// CYA/CFG stock; Ada ignores host CYA/CFG writes (gpu-unlock-bar1
    /// eight-card evidence), so `cya_cfg` is refused before any ReBAR write.
    /// The XVE pair route is the supported host-write path.
    pub fn supported_by_ada_default_payload(self) -> bool {
        matches!(self, Self::XvePair)
    }

    /// Reset policy metadata: only the legacy BAR0/XVE routes need the
    /// Secondary Bus Reset that wakes the reset-gated XVE page. The
    /// config-space override touches PCI config only and must not SBR.
    /// `Auto` is unresolved and conservatively reports true; callers must
    /// resolve it to a concrete route before using this method.
    pub fn requires_sbr(self) -> bool {
        !matches!(self, Self::Config)
    }

    /// True for the unresolved INI `auto` selector.
    pub fn is_auto(self) -> bool {
        matches!(self, Self::Auto)
    }

    /// Whether the loader's ReBAR engine supports this TX asset-family key.
    /// ReBAR is implemented only for Turing / Ampere / Ada
    /// (`tu10x`/`tu11x`/`ga102`/`ad102`): Pascal/Volta/Maxwell and any
    /// unmapped device (`None`) lack the PCIe ReBAR capability or the NVIDIA
    /// ReBAR/XVE register map, so all ReBAR arms are refused with zero
    /// writes before claim/SBR.
    pub fn family_supported(family: Option<&str>) -> bool {
        matches!(
            family,
            Some("tu10x") | Some("tu11x") | Some("ga102") | Some("ad102")
        )
    }

    /// Candidate activation routes for `rebar_route = auto`, filtered by
    /// the TX asset-family string used by the loader (`tu10x`/`tu11x`/
    /// `ga102`/`ad102`; `None` for an unknown/non-TX card). `rebar_cap_armed`
    /// restricts Ampere to `xve_pair` because the deferred post-FLR cap+pair
    /// path only supports that route. The order is safety-significant:
    /// `config` is the no-SBR candidate and is considered first on Turing;
    /// `xve_pair` precedes `cya_cfg` within the reset-gated XVE family.
    /// Unknown families retain this legacy fallback for callers/tests, but
    /// the loader rejects them at the `family_supported` gate before route
    /// resolution or any ReBAR I/O.
    pub fn auto_candidates(
        family: Option<&str>,
        rebar_cap_armed: bool,
    ) -> &'static [RebarRoute] {
        match family {
            Some("tu10x") | Some("tu11x") => &[
                RebarRoute::Config,
                RebarRoute::XvePair,
                RebarRoute::CyaCfg,
            ],
            Some("ga102") if rebar_cap_armed => &[RebarRoute::XvePair],
            Some("ga102") => &[RebarRoute::XvePair, RebarRoute::CyaCfg],
            Some("ad102") => &[RebarRoute::XvePair],
            _ => &[RebarRoute::XvePair],
        }
    }

    /// Pure auto-resolution result: `(selected, same_reset_fallbacks)`.
    /// `config_probe_ok` is the loader's read-only pre-claim probe result and
    /// only matters when the family candidate ladder offers `Config` (Turing).
    /// A refused probe skips `Config` with zero writes and selects the next
    /// candidate; the returned fallback slice contains only same-reset-domain
    /// routes after the selected one (never `Config`/`Ecam`/`Sec2Cfg`/`Auto`).
    pub fn auto_plan(
        family: Option<&str>,
        rebar_cap_armed: bool,
        config_probe_ok: bool,
    ) -> (RebarRoute, &'static [RebarRoute]) {
        let candidates = Self::auto_candidates(family, rebar_cap_armed);
        let mut idx = 0usize;
        while idx < candidates.len() {
            if candidates[idx] == Self::Config {
                if config_probe_ok {
                    // Config never carries a fallback: the next XVE routes
                    // require a different reset policy (SBR) and must not be
                    // attempted after config has been selected/claimed.
                    return (Self::Config, &[]);
                }
                idx += 1;
                continue;
            }
            return (candidates[idx], &candidates[idx + 1..]);
        }
        (Self::XvePair, &[])
    }
}

/// `CYA/CFG` activation-route field definitions (Cyridd/cmpunlocker, TU106
/// 40HX evidence; read from the XVE page / extended config mirror).
pub const REBAR_CFG_ENABLE: u32 = 0x8000_0000;
pub const REBAR_CFG_SEL_MASK: u32 = 0x0000_000f;
pub const REBAR_CYA_UNLOCK: u32 = 0x30;

/// CFG selector for a ReBAR top `size_idx`: CFG offers sizes `64 MiB << s`
/// (top rung = `size_idx = s + 6`), and the selector is a 4-bit field, so
/// the usable domain is size_idx 6..=21. `cya_cfg` calls this with
/// `advertise + 6` (the right-hand field's top rung), so selector = advertise.
pub fn rebar_cfg_selector(size_idx: u32) -> Option<u32> {
    if (6..=21).contains(&size_idx) {
        Some(size_idx - 6)
    } else {
        None
    }
}

/// New CFG value preserving the stock reserved/high bits: bit31 enable plus
/// the low-nibble selector. `old_cfg` may carry other strap bits (e.g. the
/// TU106 1f07 stock `0x02`).
pub fn rebar_cfg_value(old_cfg: u32, selector: u32) -> Option<u32> {
    if selector <= REBAR_CFG_SEL_MASK {
        Some((old_cfg & !REBAR_CFG_SEL_MASK) | REBAR_CFG_ENABLE | selector)
    } else {
        None
    }
}

/// CAP supported-size bitmap a selector is expected to open: bit (n+4) =
/// 2^n MiB. selector 7 -> 0x3fc00 (64 MiB..8 GiB), selector 8 -> 0x7fc00
/// (..16 GiB), selector 9 -> 0xffc00 (..32 GiB), selector 10 -> 0x1ffc00
/// (..64 GiB). Note Cyridd's C comment/model writes 0x7fc00 for selector 7;
/// the loader never trusts a computed mask, it reads CAP back.
pub fn rebar_mask_for_selector(selector: u32) -> Option<u32> {
    if selector <= REBAR_CFG_SEL_MASK {
        Some(((1u32 << (selector + 1)) - 1) << 10)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebarSetting {
    Read,
    Scan,
    /// Ini-only automatic pair: the loader reads this card's usable FB
    /// size and picks the smallest power-of-two ReBAR rung covering it
    /// (select = advertise top = that rung). Resolution failure is a
    /// zero-write refusal, never a guessed default.
    Auto,
    Pair { select: u32, advertise: u32 },
}

/// Stage C runtime `_CRS` widening request (`acpi_widen`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcpiWiden {
    /// Operator-specified `<base>/<len>` window.
    Manual { base: u64, len: u64 },
    /// Loader-selected window: packed from each active ReBAR target's
    /// actual aperture demand (usable FB -> ReBAR rung for `rebar = auto`;
    /// explicit `<select>/<advertise>` pair otherwise) plus sibling-
    /// relocation headroom and alignment gaps, placed in the first free
    /// slot whose base is aligned to the largest aperture (not the whole
    /// window length), above the CPU/memory floor and below the physical
    /// ceiling. Still validated by the full Stage C
    /// route/page-table/MTRR/occupancy checks before any write. This is
    /// the default when `acpi_widen` is not specified (full auto /
    /// best-effort: no-op with zero writes on A4G-capable boards, widens
    /// only when the platform lacks a >4 GiB window and every layer passes).
    Auto,
    /// `0/0`: explicitly disable the arm (zero reads/writes).
    Off,
}

impl Default for AcpiWiden {
    fn default() -> Self {
        Self::Auto
    }
}

/// Stage C page-table mapping policy (`acpi_widen_map = off|direct`, ini-only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcpiWidenMap {
    /// Default: require the firmware page tables to already identity-map the
    /// selected window; refuse with zero writes when they do not.
    Off,
    /// Explicit opt-in research arm: after standard firmware interfaces fail
    /// to establish the mapping, install the identity+writable mapping in the
    /// live page tables with full journal/rollback and AP TLB shootdown.
    Direct,
}

impl Default for AcpiWidenMap {
    fn default() -> Self {
        Self::Off
    }
}

/// Experimental ACPI S3 wake recovery table (`acpi_wake = off|auto`,
/// ini-only). `auto` opts in to installing an in-memory SSDT whose `_PS0`
/// replays this boot's verified Turing ReBAR advertisement/selection pair
/// through ECAM config space after resume; `off` is the default (no table,
/// no writes). ReBAR only: it cannot restore V67/PLM/TPC unlock state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcpiWake {
    /// Default: inactive, no wake SSDT is built or installed.
    Off,
    /// Explicit opt-in: install one wake SSDT for each verified Turing
    /// desktop target whose ACPI path and ECAM block pass fail-closed
    /// validation.
    Auto,
}

impl Default for AcpiWake {
    fn default() -> Self {
        Self::Off
    }
}

/// PCI function selector for per-GPU ReBAR entries. Syntax matches
/// `\tx-select-bdf.txt`: `bb:dd.f` (segment 0) or `dddd:bb:dd.f`, hex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PciBdf {
    pub seg: u16,
    pub bus: u8,
    pub dev: u8,
    pub fun: u8,
}

impl PciBdf {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let s = trim_ascii_ws(raw);
        let mut it = s.split(':');
        let a = it.next().unwrap_or("");
        let b = it.next();
        let c = it.next();
        if it.next().is_some() {
            return Err(format!("expected 'bb:dd.f' or 'dddd:bb:dd.f', got '{raw}'"));
        }
        let (seg_s, bus_s, devfun) = match (a, b, c) {
            (seg, Some(bus), Some(df)) => (seg, bus, df),
            (bus, Some(df), None) => ("0", bus, df),
            _ => return Err(format!("expected 'bb:dd.f' or 'dddd:bb:dd.f', got '{raw}'")),
        };
        let Some((dev_s, fun_s)) = devfun.split_once('.') else {
            return Err(format!("missing '.function' in '{raw}'"));
        };
        let hex = |t: &str, what: &str| -> Result<u32, String> {
            if t.is_empty() || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!("{what} '{t}' is not hex digits"));
            }
            u32::from_str_radix(t, 16).map_err(|_| format!("{what} '{t}' is out of range"))
        };
        let seg = hex(seg_s, "segment")?;
        let bus = hex(bus_s, "bus")?;
        let dev = hex(dev_s, "device")?;
        let fun = hex(fun_s, "function")?;
        if seg > 0xffff || bus > 0xff || dev > 0x1f || fun > 0x7 {
            return Err(format!(
                "BDF '{raw}' out of range (segment<=0xffff, bus<=0xff, device<=0x1f, function<=0x7)"
            ));
        }
        Ok(PciBdf {
            seg: seg as u16,
            bus: bus as u8,
            dev: dev as u8,
            fun: fun as u8,
        })
    }

    pub fn matches(&self, seg: u16, bus: u8, dev: u8, fun: u8) -> bool {
        self.seg == seg && self.bus == bus && self.dev == dev && self.fun == fun
    }
}

/// Parsed `chain_target_disk` selector: a GPT partition GUID (the UEFI HD
/// node's partition signature, NOT a whole-disk GUID) with an optional
/// partition number from the `hd(partN,sigGUID)` form. `sig` is stored in
/// UEFI HD-node byte order so it compares byte-for-byte with a live
/// volume device path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainTargetDisk {
    /// `Some(partN)` for `hd(partN,sigGUID)`; a bare GUID leaves it `None`
    /// and matches the partition GUID on any partition number.
    pub part: Option<u32>,
    /// 16-byte GPT partition GUID in UEFI HD-node byte order.
    pub sig: [u8; 16],
}

impl ChainTargetDisk {
    /// Render in the same shape the loader logs use (`hd(partN,sigGUID)`
    /// or a bare `GUID`) for selection log lines.
    pub fn describe(&self) -> String {
        let b = &self.sig;
        let guid = format!(
            "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            b[3], b[2], b[1], b[0], b[5], b[4], b[7], b[6], b[8], b[9],
            b[10], b[11], b[12], b[13], b[14], b[15]
        );
        match self.part {
            Some(part) => format!("hd(part{part},sig{guid})"),
            None => guid,
        }
    }
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn starts_with_ascii_ci(s: &str, prefix: &str) -> bool {
    let sb = s.as_bytes();
    let pb = prefix.as_bytes();
    sb.len() >= pb.len()
        && sb[..pb.len()]
            .iter()
            .zip(pb.iter())
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
}

/// Parse a GUID string into UEFI HD-node byte order (the inverse of
/// `uefi::Guid::from_bytes(...).to_string()`): textual groups 1/2/3 are
/// little-endian, groups 4/5 are byte-exact. Braces are optional.
fn parse_guid_text(s: &str) -> Option<[u8; 16]> {
    let s = s
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .unwrap_or(s);
    let b = s.as_bytes();
    if b.len() != 36
        || b[8] != b'-'
        || b[13] != b'-'
        || b[18] != b'-'
        || b[23] != b'-'
    {
        return None;
    }
    let byte_at = |i: usize| -> Option<u8> {
        Some((hex_nibble(b[i])? << 4) | hex_nibble(b[i + 1])?)
    };
    Some([
        byte_at(6)?,
        byte_at(4)?,
        byte_at(2)?,
        byte_at(0)?,
        byte_at(11)?,
        byte_at(9)?,
        byte_at(16)?,
        byte_at(14)?,
        byte_at(19)?,
        byte_at(21)?,
        byte_at(24)?,
        byte_at(26)?,
        byte_at(28)?,
        byte_at(30)?,
        byte_at(32)?,
        byte_at(34)?,
    ])
}

/// Parse a `chain_target_disk` value: a GPT partition GUID (optionally
/// wrapped in `{}`) or the `hd(partN,sigGUID)` shape copied from the
/// loader's volume tags. `partN` is decimal; GUID hex is case-insensitive.
/// A whole-disk GUID is not accepted because UEFI HD nodes only carry the
/// partition signature.
pub fn parse_chain_target_disk(raw: &str) -> Result<ChainTargetDisk, String> {
    let s = trim_ascii_ws(raw);
    if s.is_empty() {
        return Err(String::from("empty selector"));
    }
    if starts_with_ascii_ci(s, "hd(") {
        if !s.ends_with(')') {
            return Err(format!(
                "hd(...) selector '{raw}' is missing its closing ')'"
            ));
        }
        // First three bytes are ASCII "hd(" (checked above); last byte is
        // ASCII ')' - both slicing bounds are UTF-8 boundaries.
        let inner = &s[3..s.len() - 1];
        let Some((part_s, sig_s)) = inner.split_once(',') else {
            return Err(format!(
                "hd(...) selector '{raw}' needs 'hd(partN,sigGUID)'"
            ));
        };
        let part_s = trim_ascii_ws(part_s);
        let sig_s = trim_ascii_ws(sig_s);
        if !starts_with_ascii_ci(part_s, "part") || part_s.len() <= 4 {
            return Err(format!(
                "hd(...) selector '{raw}' needs 'partN' as its first field"
            ));
        }
        let digits = &part_s[4..];
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!(
                "hd(...) partition number '{digits}' is not decimal digits"
            ));
        }
        let part: u32 = digits
            .parse()
            .map_err(|_| format!("hd(...) partition number '{digits}' is out of range"))?;
        if !starts_with_ascii_ci(sig_s, "sig") || sig_s.len() <= 3 {
            return Err(format!(
                "hd(...) selector '{raw}' needs 'sigGUID' as its second field"
            ));
        }
        let Some(sig) = parse_guid_text(&sig_s[3..]) else {
            return Err(format!(
                "hd(...) selector '{raw}' does not carry a GPT partition GUID after 'sig'"
            ));
        };
        return Ok(ChainTargetDisk { part: Some(part), sig });
    }
    match parse_guid_text(s) {
        Some(sig) => Ok(ChainTargetDisk { part: None, sig }),
        None => Err(format!(
            "selector '{raw}' is neither a GPT partition GUID (xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx, braces optional) nor hd(partN,sigGUID)"
        )),
    }
}

/// One per-GPU ReBAR map entry. `pair == None` is an explicit `0/0`
/// skip override (useful when a default pair is configured for the rest
/// of the cards).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RebarBdfEntry {
    pub bdf: PciBdf,
    pub pair: Option<(u32, u32)>,
}

/// One per-GPU `rebar_place_at` map entry. `pin == None` is an explicit
/// `0/0` no-pin override (drop the default ceiling for this BDF, falling
/// back to automatic ceilings / no Stage B pin).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RebarPlaceBdfEntry {
    pub bdf: PciBdf,
    pub pin: Option<(u64, u64)>,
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
/// - `Guard`: L2 public-body gate + static explicit-path allowlist
///   (`guard`; legacy config value `arm_seg+pr3` is accepted as a
///   compatibility alias): public target bodies become `Return(0)+NoOp`
///   while `_PR0.._PR3` and `_ON` stay factory-intact; targets crossed by
///   the GPU-anchored `_EJ*` explicit-eject closure get private copies of
///   their original bodies appended to a copied host SSDT, and only the
///   explicit closure's call sites are redirected to those copies. No
///   runtime token, no `_PRx` rewrite, no caller list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AcpiPatchMethod {
    #[default]
    FullNop,
    ArmSeg,
    Guard,
}

/// Stage B reallocation policy (`rebar_realloc = <mode>`, ini-only):
/// - `ShiftOnly` (legacy/manual): only InPlace / Move inside the live parent
///   window (find a size-aligned hole, zero bridge-window writes); refuse if
///   the demand cannot fit without expanding any parent window. Never
///   selected by `Auto`.
/// - `BestEffort`: full automatic ladder: InPlace -> Move -> Expand with
///   the validated host-decode ceiling (EFI prefetchable descriptors or
///   evaluated `_CRS` High/Medium pool, or a validated `rebar_place_at`
///   pin), relocating siblings and growing parent windows as needed.
/// - `BestEffortWithReclaim`: `best-effort` plus the sibling root-port
///   reclaim fallback when the normal ladder has no legal placement.
/// - `Auto`: the automatic ladder: run the full `BestEffort` planning first;
///   only when it refuses with no legal placement, escalate to the
///   `BestEffortWithReclaim` sibling-shrink planning pass. Both stages run
///   read-only before any Stage B write. `ShiftOnly` is not in the ladder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebarRealloc {
    ShiftOnly,
    BestEffort,
    /// `best-effort` plus the opt-in sibling root-port reclaim fallback:
    /// when the normal plan has no legal placement, shrink a non-chain
    /// sibling root port's prefetch window to the minimal 1 MiB envelope
    /// covering its visible downstream resources (or disable an unused
    /// window), then re-plan. Every sibling rewrite is snapshot/readback/
    /// rollback verified inside the same Stage B transaction.
    BestEffortWithReclaim,
    /// Full automatic ladder: `best-effort` -> `best-effort-with-reclaim`.
    Auto,
}

impl RebarRealloc {
    /// True when parent-window expansion (including reclaim) is allowed.
    pub const fn allows_expand(self) -> bool {
        matches!(
            self,
            Self::BestEffort | Self::BestEffortWithReclaim | Self::Auto
        )
    }

    /// True when the sibling root-port reclaim fallback is armed.
    pub const fn reclaims_siblings(self) -> bool {
        matches!(self, Self::BestEffortWithReclaim | Self::Auto)
    }
}

/// Ampere/Ada 常开岛 ECC 覆写模式 (`ecc = sram|full|off|stock`, 仅 tx.ini, 默认关闭):
/// 在 POST-FLR 后经由 UEFI SEC2 载荷已打开的 FEAT_PLM_0 (0x823800=0xffffffff)
/// 写入 FEAT_OVR_ECC/ECC_1/ECC_2 (0x82380c/10/2c)。
/// - `Sram`: dram_b16=0, 17 个 P8 安全 SRAM ECC 位置 1 (排除 0x823810[9:8]->R0[25] P0 锁频位, 0 显存/带宽损失);
/// - `Full`: dram_b16=1, 1/16 带内 DRAM + 17 P8 安全 SRAM ECC (GA102 实测 12288->11520 MiB);
/// - `off` / `stock`: 显式关闭覆写 (等同不设该键)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EccMode {
    Sram,
    Full,
}

/// POST-FLR PCIe SR-IOV 能力显露与 VF 数量配置 (`sriov = true|false|off|1..16`, 仅 tx.ini, 默认关闭):
/// - `Unhide` (`sriov` / `true` / `on`): 清除 `XVE_71C (0x08871c)` bit0 (需载荷已开 `XVE_D4_PLM 0x088fec`), 保留原生 VF 数;
/// - `Vfs(n)` (`1..=16`): 在显露 SR-IOV 的同时将 `XVE_CE4 (0x088ce4)` 设为 `n` (需载荷同时打开 `XVE_D0_PLM 0x088fe8`), 更新 `SRIOV_VFS (0x088bd8)`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SriovMode {
    Unhide,
    Vfs(u32),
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
    /// Legacy `no_console` key only: it folds into [`Resolved::console`]
    /// (`true` -> `Off`, `false` -> `On`); kept for callers/tests that
    /// still inspect the legacy field.
    pub no_console: bool,
    pub preserve_log: bool,
    pub relock: bool,
    pub force_continue: bool,
    pub preload: bool,
    pub ebs_watch: bool,
    pub ebs_selftest: bool,
    pub host_probe: bool,
    pub gop_no_reorder: bool,
    /// Opt-out of the native-GOP console mirror onto further lit outputs
    /// of the target card (several monitors on one card).
    pub gop_no_mirror: bool,
    /// Tri-state (`None` = key absent, `Some(true/false)` = explicit):
    /// the loader defaults both ON for an active ReBAR pair/auto arm and
    /// OFF for read/scan; explicit `= false` opts out.
    pub rebar_gop: Option<bool>,
    pub rebar_then_tx: Option<bool>,
    pub no_asset_cache: bool,
    /// Opt-in Turing CMP 40HX minimal volatile PCIe Gen3 fuse-shadow stage
    /// (default off; only `10de:1f0b` admitted, refused with zero writes on
    /// any other ID).
    pub cmp_gen3: bool,
    /// Volatile Quadro hardware-graphics feature override: Ampere/Ada
    /// `NV_FUSE_FEATURE_OVERRIDE_QUADRO` 0x823808 = 0x03900888 behind the
    /// already-open FEAT_OVR_PLM 0x823804; Turing `FEAT_OVR_QUADRO` 0x409654
    /// = 0x03900888 behind FEAT_PLM 0x409650. Default ON since rc6 (reverse
    /// gating): `None` = key absent (loader applies the default true),
    /// `Some(false)` opts out, `Some(true)` is explicit on. The standard
    /// TU11x (GTX 16 / CMP 30HX) flow skips it (FEAT_PLM is not opened and
    /// there is no fuse-shadow-row equivalent). Skipped with zero writes when
    /// the family's master disable fuse is non-zero (`0x8203f0` Ampere/Ada,
    /// `0x213f0` Turing).
    pub quadro: Option<bool>,
    /// Opt-in Ampere/Ada POST-FLR ECC override (`ecc = sram|full`, ini-only,
    /// default off). Requires a payload that opens FEAT_PLM_0 (0x823800).
    pub ecc: Option<EccMode>,
    /// Opt-in POST-FLR PCIe MSI-X capability unhide (`msix = true|false`,
    /// ini-only, default off). Clears `NV_XVE_PRIV_MISC_1` (0x08841c) bit 29
    /// (`CYA_HIDE_MSIX_CAP`) after DevInit completes so the OS discovers
    /// `cfg 0xc8` (6-vector MSI-X on GA102) natively at boot without rescan.
    pub msix: bool,
    /// Opt-in POST-FLR ReBAR capability ceiling expansion (`rebar_cap =
    /// 128MB..2TB | 1..15 | off`, ini-only, default off). Writes
    /// `XVE_CFG_DCC (0x088dcc)` behind `XVE_ED0_PLM (0x088ed0)` after FLR
    /// so `REBAR_CAP (0x088bbc)` advertises up to the requested top size.
    pub rebar_cap: Option<u32>,
    /// Opt-in POST-FLR PCIe SR-IOV capability unhide and optional TotalVFs
    /// count (`sriov = true|on|false|off|1..16`, ini-only, default off).
    pub sriov: Option<SriovMode>,
    /// Opt-in Turing TPC unlock selection (`tpc_unlock` /
    /// `\tx-tpc-unlock.txt`): `all-off`, `all-off-def`/`all`, or explicit
    /// `GPCx.TPCy` positions. Stored raw; the loader's shared parser
    /// (`cmp_fuse_core::parse_tpc_edit_config`) validates it before any GPU
    /// write. Bare `tpc_unlock` means the safe `all-off` mode.
    pub tpc_unlock: Option<String>,
    /// Opt-in TPC lock-back selection (`tpc_lock` / `\tx-tpc-lock.txt`):
    /// explicit `GPCx.TPCy` positions to disable. Stored raw.
    pub tpc_lock: Option<String>,
    /// Explicit experimental whole-GPC availability arm (`gpc_unlock` /
    /// `\tx-gpc-unlock.txt`): `GPCx` for GPCs flagged disabled by
    /// `STATUS_OPT_GPC`. Clears GPC-level availability latches only and
    /// never touches TPC shadows; TPCs are enabled separately via
    /// `tpc_unlock`. Stored raw; the loader validates it and treats it as a
    /// separate, risky arm. Empty/bare key refused.
    pub gpc_unlock: Option<String>,
    /// Optional bounded PRI-ring re-enumeration sequence (`ring_enum` /
    /// `\tx-ring-enum.txt`) issued after a `gpc_unlock` shadow edit.
    /// Named tokens only (`gpc3`, `gpc3_notag`, `all3`, `start4`, `gpc5`,
    /// `all5`); empty/bare key refused. Stored raw for the shared parser.
    pub ring_enum: Option<String>,
    /// Opt-in volatile PCI Device ID swap (`devid_swap` /
    /// `\tx-devid-swap.txt`): `auto` (CMP 40HX/30HX/50HX mapping by SM
    /// count + usable VRAM) or an explicit target `0xXXXX` /
    /// `0xXXXX/0xYYYY`. Bare key/empty value means `auto`. Stored raw; the
    /// loader's `devid_core::parse_config` validates it before any GPU write.
    pub devid_swap: Option<String>,
    /// `Some` = armed; the WPR-geometry family (small/big).
    pub wpr: Option<Wpr>,
    // single-value arms
    /// `Some` = armed; the value is the countdown in seconds (0..=30).
    pub i_know: Option<u64>,
    /// Console mirror policy (`console = on|auto|off` or legacy
    /// `no_console`). `None` = neither key set -> loader defaults to
    /// [`ConsoleMode::Auto`] (or the legacy `\tx-no-console.txt` marker ->
    /// `Off`).
    pub console: Option<ConsoleMode>,
    /// Slow-console auto-mute threshold in ms/line, 20..=5000 (ini-only,
    /// `console_auto_ms`); `None` = default
    /// [`CONSOLE_AUTO_MS_DEFAULT`] (100).
    pub console_auto_ms: Option<u64>,
    /// Count-based log-flush cadence, 0..=4096 lines (0 = marker lines
    /// only).
    pub flush_lines: Option<u64>,
    /// FB-size override in GiB, 1..=64 (`\tu10x-fb-gb.txt` semantics).
    pub fb_gb: Option<u64>,
    pub chain_target: Option<String>,
    /// `chain_target_disk` volume selector (validated by
    /// `parse_chain_target_disk`, stored raw for the loader's site parser).
    pub chain_target_disk: Option<String>,
    pub prom_sha256: Option<String>,
    pub select_bdf: Option<String>,
    pub native_gop: Option<String>,
    /// Unqualified default / global ReBAR setting. When `rebar_bdf` is
    /// non-empty this is either the default `Pair` for unlisted GPUs or
    /// `None` (no ReBAR arm for unlisted GPUs).
    pub rebar: Option<RebarSetting>,
    /// Per-GPU `rebar = <bdf>=<target>/<advertise>` entries (same key,
    /// comma-separated or repeated lines). Matched against every
    /// enumerated NVIDIA display adapter before any TX-family check.
    pub rebar_bdf: Vec<RebarBdfEntry>,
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
    /// Stage B reallocation policy (ini-only by design): `shift-only` or
    /// `best-effort` (see `RebarRealloc`).
    pub rebar_realloc: Option<RebarRealloc>,
    /// Operator-asserted Stage B ceiling pool `<hexbase>/<hexlen>`
    /// (ini-only; implies best-effort Stage B). Unqualified default for
    /// all GPUs; per-GPU overrides live in `rebar_place_bdf`. Only pin a
    /// window proven in-system (default `ssdiag` PLATFORM-* output) - asserting
    /// decode the hardware does not have places BAR1 into a black hole.
    /// Incompatible with `rebar_realloc = shift-only` when any pin is set
    /// (a ceiling only matters when expansion is allowed).
    pub rebar_place_at: Option<(u64, u64)>,
    /// Stage C research arm: ACPI in-RAM `_CRS` widening window.
    /// `<base>/<len>` (same byte parsing as `rebar_place_at`: 0x hex or
    /// `<n>GB`/`<n>MB`), `auto` (loader sizes the window from each active
    /// ReBAR target's actual aperture demand - usable FB -> ReBAR rung for
    /// `rebar = auto`, explicit pair aperture otherwise - plus sibling-
    /// relocation headroom and picks the first free slot whose base is
    /// aligned to the largest aperture from runtime route/occupancy facts),
    /// or `0/0` = explicitly disabled. Ini-only; absent defaults
    /// to `Auto` (best-effort, zero-write no-op when the platform already
    /// exposes a >4 GiB window or any layer fails). The loader still
    /// refuses mobile platforms, unverified routing, unmapped page tables,
    /// MTRR mismatch, occupied ranges and platforms that already expose a
    /// >4 GiB window (zero writes on refusal).
    pub acpi_widen: AcpiWiden,
    /// Stage C page-table mapping opt-in (`acpi_widen_map = off|direct`,
    /// ini-only, default off): `direct` allows the loader to install the
    /// missing identity mapping in the live page tables after standard
    /// interfaces fail, with full journal/rollback; `off` keeps the existing
    /// fail-closed page-table gate.
    pub acpi_widen_map: AcpiWidenMap,
    /// Experimental ACPI S3 wake recovery opt-in (`acpi_wake = off|auto`,
    /// ini-only, default off). See [`AcpiWake`].
    pub acpi_wake: AcpiWake,
    /// Per-GPU `rebar_place_at = <bdf>=<base>/<len>` entries (same map
    /// grammar as `rebar`). Matched against every enumerated NVIDIA
    /// display adapter, independent of the TX unlock generation family.
    pub rebar_place_bdf: Vec<RebarPlaceBdfEntry>,
    /// Diagnostic: force-skip the tx-rebar divisibility/floor guard
    /// (`\tx-rebar-force.txt`). This includes the D#324 floor==0 shape;
    /// a hang means power-off, never a same-session retry.
    pub rebar_force: bool,
    // list arms (one entry per repeated key line)
    pub ignore_key: Vec<String>,
    pub input_reset: Vec<String>,
    pub gop_hide: Vec<String>,
}

impl Resolved {
    /// Resolve the effective `rebar_place_at` ceiling pin for one PCI
    /// function: per-BDF entry wins over the unqualified default; a
    /// `bdf=0/0` entry returns None for that card (no pin; automatic
    /// ceilings may still apply when Stage B is armed).
    pub fn rebar_place_at_for(&self, bdf: PciBdf) -> Option<(u64, u64)> {
        if self.rebar_place_bdf.is_empty() {
            return self.rebar_place_at;
        }
        if let Some(e) = self.rebar_place_bdf.iter().find(|e| e.bdf == bdf) {
            return e.pin;
        }
        self.rebar_place_at
    }

    /// True when at least one card has a pinned ceiling (default or a
    /// non-skip per-BDF entry); used for the shift-only conflict check.
    pub fn rebar_place_any(&self) -> bool {
        self.rebar_place_at.is_some()
            || self.rebar_place_bdf.iter().any(|e| e.pin.is_some())
    }

    /// Resolve the effective ReBAR setting for one PCI function. Per-GPU
    /// entries win over the unqualified default pair; an entry with
    /// `pair = None` (`bdf=0/0`) explicitly skips that card. Global
    /// read/scan/auto arms pass through unchanged. This is independent of
    /// the TX unlock generation table: any enumerated NVIDIA display
    /// adapter can be a ReBAR target.
    pub fn rebar_for(&self, bdf: PciBdf) -> Option<RebarSetting> {
        if self.rebar_bdf.is_empty() {
            return self.rebar;
        }
        if let Some(e) = self.rebar_bdf.iter().find(|e| e.bdf == bdf) {
            return e.pair.map(|(select, advertise)| RebarSetting::Pair {
                select,
                advertise,
            });
        }
        match self.rebar {
            Some(RebarSetting::Pair { select, advertise }) => {
                Some(RebarSetting::Pair { select, advertise })
            }
            _ => None,
        }
    }
}

/// Marker files an ini key fights with. Empty for unknown keys (they get
/// a warning instead - the bench knobs stay marker-file only on purpose).
fn markers_for(key: &str) -> &'static [&'static str] {
    match key {
        "i_know_what_i_am_doing" => &["\\i_know_what_i_am_doing.txt"],
        "chain_target" => &["\\chain-target.txt"],
        "chain_target_disk" => &["\\chain-target-disk.txt"],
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
        "console" => &["\\tx-no-console.txt"],
        "console_auto_ms" => &[],
        "no_console" => &["\\tx-no-console.txt"],
        "preserve_log" => &["\\tx-preserve-log.txt"],
        "relock" => &["\\tx-relock.txt"],
        "force_continue" => &["\\tx-force-continue.txt"],
        "preload" => &["\\tx-preload.txt"],
        "ebs_watch" => &["\\tx-ebs-watch.txt"],
        "ebs_selftest" => &["\\tx-ebs-selftest.txt"],
        "host_probe" => &["\\tx-host-probe.txt"],
        "gop_no_reorder" => &["\\tx-gop-no-reorder.txt"],
        "gop_no_mirror" => &["\\tx-gop-no-mirror.txt"],
        "rebar" => &["\\tx-rebar.txt", "\\tx-rebar-read.txt", "\\tx-rebar-scan.txt"],
        "rebar_route" => &["\\tx-rebar-ecam.txt"],
        "rebar_gop" => &["\\tx-rebar-gop.txt"],
        "rebar_then_tx" => &["\\tx-rebar-then-tx.txt", "\\tx-rebar-only.txt"],
        // Ini-only arms on purpose (the agitate_stage precedent): no
        // marker-file fast path for the Stage B reallocation policy.
        "rebar_realloc" => &[],
        "rebar_place_at" => &[],
        "acpi_widen" => &[],
        "acpi_widen_map" => &[],
        "acpi_wake" => &[],
        "rebar_force" => &["\\tx-rebar-force.txt"],
        "no_asset_cache" => &["\\tx-no-asset-cache.txt"],
        "cmp_gen3" => &["\\tx-cmp-gen3.txt"],
        "quadro" => &["\\tx-quadro.txt", "\\tx-no-quadro.txt"],
        "ecc" => &[],
        "msix" => &[],
        "rebar_cap" => &[],
        "sriov" => &[],
        "tpc_unlock" => &["\\tx-tpc-unlock.txt"],
        "tpc_lock" => &["\\tx-tpc-lock.txt"],
        "gpc_unlock" => &["\\tx-gpc-unlock.txt"],
        "ring_enum" => &["\\tx-ring-enum.txt"],
        "devid_swap" => &["\\tx-devid-swap.txt"],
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

/// Parse a `<base>/<len>` window token shared by `rebar_place_at` and
/// `acpi_widen`: each side is bytes (`0x<hex>` or `<n>GB`/`<n>MB`, binary
/// units, e.g. `128GB/64GB` == `0x2000000000/0x1000000000`). The exact
/// token `0/0` is the skip/disable spelling (None). Returns the reason
/// string on failure so each key can report its own name.
fn parse_base_len_token(v: &str) -> Result<Option<(u64, u64)>, &'static str> {
    let v = trim_ascii_ws(v);
    if v == "0/0" {
        return Ok(None);
    }
    let Some((b, l)) = v.split_once('/') else {
        return Err("no '/' separator");
    };
    let (Some(base), Some(len)) = (
        parse_byte_size(trim_ascii_ws(b)),
        parse_byte_size(trim_ascii_ws(l)),
    ) else {
        return Err("size parse failed");
    };
    if base == 0 || len == 0 || base.checked_add(len.saturating_sub(1)).is_none() {
        return Err("zero or overflowing range");
    }
    Ok(Some((base, len)))
}

/// Parse one `rebar_place_at` value token: `<base>/<len>` (each side
/// bytes: `0x<hex>` or human-friendly `<n>GB` / `<n>MB`, binary units,
/// e.g. `128GB/64GB` == `0x2000000000/0x1000000000`). The exact token
/// `0/0` is the skip/no-pin spelling (None), consistent with `rebar`.
fn parse_place_at_value(v: &str) -> Result<Option<(u64, u64)>, String> {
    let v = trim_ascii_ws(v);
    parse_base_len_token(v).map_err(|why| {
        format!(
            "rebar_place_at wants '<base>/<len>' where each side is 0x<hex> bytes or <n>GB / <n>MB (1GB = 2^30 bytes, e.g. 128GB/64GB or 0x2000000000/0x1000000000), or '0/0' for no pin, got '{v}' - {why}"
        )
    })
}

/// Parse one `acpi_widen` value token: `auto` (loader-selected free slot
/// sized from active ReBAR aperture demands/VRAM + relocation headroom),
/// `<base>/<len>` with the same grammar as `rebar_place_at`, or `0/0` to
/// explicitly disable.
fn parse_acpi_widen_value(v: &str) -> Result<AcpiWiden, String> {
    let v = trim_ascii_ws(v);
    if v.eq_ignore_ascii_case("auto") {
        return Ok(AcpiWiden::Auto);
    }
    if v == "0/0" {
        return Ok(AcpiWiden::Off);
    }
    parse_base_len_token(v)
        .map(|opt| match opt {
            Some((base, len)) => AcpiWiden::Manual { base, len },
            None => AcpiWiden::Off,
        })
        .map_err(|why| {
            format!(
                "acpi_widen wants 'auto', or '<base>/<len>' where each side is 0x<hex> bytes or <n>GB / <n>MB (1GB = 2^30 bytes, e.g. 128GB/64GB or 0x2000000000/0x1000000000), or '0/0' to disable the arm, got '{v}' - {why}"
            )
        })
}

/// Parse all `rebar_place_at` entries (default + per-BDF map) with the
/// same multi-GPU grammar as `rebar`:
///   rebar_place_at = <base>/<len>                 (default ceiling)
///   rebar_place_at = <bdf>=<base>/<len>           (per-GPU ceiling)
///   rebar_place_at = <bdf1>=<pool>, <bdf2>=<pool> (comma / repeated lines)
fn resolve_rebar_place_entries(entries: &[&Entry], r: &mut Resolved, errs: &mut Vec<String>) {
    if entries.is_empty() {
        return;
    }
    let mut tokens: Vec<(u32, &str)> = Vec::new();
    for e in entries {
        let Some(v) = need_value(e, errs) else {
            continue;
        };
        for raw in v.split(',') {
            let t = trim_ascii_ws(raw);
            if t.is_empty() {
                errs.push(format!(
                    "{INI_PATH} line {}: empty rebar_place_at entry (stray ',')",
                    e.line
                ));
                continue;
            }
            tokens.push((e.line, t));
        }
    }
    let mut default_tok: Option<(u32, &str)> = None;
    let mut bdf_entries: Vec<RebarPlaceBdfEntry> = Vec::new();
    for (line, tok) in tokens {
        if let Some((lhs, rhs)) = tok.split_once('=') {
            let bdf_s = trim_ascii_ws(lhs);
            let val_s = trim_ascii_ws(rhs);
            let bdf = match PciBdf::parse(bdf_s) {
                Ok(b) => b,
                Err(why) => {
                    errs.push(format!(
                        "{INI_PATH} line {line}: rebar_place_at BDF '{bdf_s}': {why}"
                    ));
                    continue;
                }
            };
            let pin = match parse_place_at_value(val_s) {
                Ok(p) => p,
                Err(why) => {
                    errs.push(format!("{INI_PATH} line {line}: {why}"));
                    continue;
                }
            };
            if bdf_entries.iter().any(|x| x.bdf == bdf) {
                errs.push(format!(
                    "{INI_PATH} line {line}: rebar_place_at BDF {:04x}:{:02x}:{:02x}.{} listed twice",
                    bdf.seg, bdf.bus, bdf.dev, bdf.fun
                ));
                continue;
            }
            bdf_entries.push(RebarPlaceBdfEntry { bdf, pin });
        } else {
            if default_tok.is_some() {
                errs.push(format!(
                    "{INI_PATH} line {line}: rebar_place_at default pool given more than once (one unqualified '<base>/<len>' is allowed as the default for unlisted GPUs)"
                ));
                continue;
            }
            default_tok = Some((line, tok));
        }
    }
    if let Some((line, tok)) = default_tok {
        match parse_place_at_value(tok) {
            Ok(Some(p)) => r.rebar_place_at = Some(p),
            Ok(None) => {} // 0/0 = no default pin
            Err(why) => errs.push(format!("{INI_PATH} line {line}: {why}")),
        }
    }
    r.rebar_place_bdf = bdf_entries;
}

/// Left side of `rebar = <target>/<advertise>`: `0` (do not write the
/// select), a decimal size_idx 1..=19, or a size token (`512MB`, `2GB`,
/// `32GB`) converted to its exact `1 MiB << idx` size index (`2^idx MiB`).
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
/// advertise field), a decimal hardware field 1..=15, or the advertised
/// top size (`128MB`..=`2TB`, e.g. `32GB` -> field 9, `2GB` -> field 5).
/// The hardware field `n` maps to top size `2^(n+6) MiB` (`top_idx =
/// n + 6`); a human-readable token is the already-converted top size,
/// so `15/9` == `32GB/32GB` - do NOT convert field 9 via the select-side
/// `2^idx MiB` rule into `512MB` (`2^9 MiB` is select idx 9; writing
/// `32GB/512MB` would mean advertise field 3, a 512 MiB top).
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

/// Parse one `<target>/<advertise>` token (or 0/0 -> None), with human
/// size tokens allowed (the ini path).
fn parse_rebar_pair_value(v: &str) -> Result<Option<(u32, u32)>, String> {
    let Some((s, a)) = v.split_once('/') else {
        return Err(format!(
            "rebar wants 'read', 'scan', 'auto' or '<target>/<advertise>' (size_idx or sizes like 2GB/32GB; 0 = don't write that side, e.g. '{v}/0' or '0/0'), got '{v}'"
        ));
    };
    let sel = parse_rebar_select(trim_ascii_ws(s))?;
    let adv = parse_rebar_advertise(trim_ascii_ws(a))?;
    Ok(if sel == 0 && adv == 0 {
        None
    } else {
        Some((sel, adv))
    })
}

fn resolve_rebar_entries(entries: &[&Entry], r: &mut Resolved, errs: &mut Vec<String>) {
    if entries.is_empty() {
        return;
    }
    let mut tokens: Vec<(u32, &str)> = Vec::new();
    for e in entries {
        let Some(v) = need_value(e, errs) else {
            continue;
        };
        for raw in v.split(',') {
            let t = trim_ascii_ws(raw);
            if t.is_empty() {
                errs.push(format!(
                    "{INI_PATH} line {}: empty rebar entry (stray ',')",
                    e.line
                ));
                continue;
            }
            tokens.push((e.line, t));
        }
    }
    let globals: Vec<(u32, &str)> = tokens
        .iter()
        .copied()
        .filter(|(_, t)| matches!(*t, "read" | "scan" | "auto"))
        .collect();
    if !globals.is_empty() {
        if tokens.len() != 1 || entries.len() != 1 || globals.len() != 1 {
            errs.push(format!(
                "{INI_PATH} line {}: 'rebar = {}' is a global arm and cannot be combined with other rebar entries",
                globals[0].0, globals[0].1
            ));
            return;
        }
        r.rebar = Some(match globals[0].1 {
            "read" => RebarSetting::Read,
            "scan" => RebarSetting::Scan,
            _ => RebarSetting::Auto,
        });
        return;
    }
    let mut default_tok: Option<(u32, &str)> = None;
    let mut bdf_entries: Vec<RebarBdfEntry> = Vec::new();
    for (line, tok) in tokens {
        if let Some((lhs, rhs)) = tok.split_once('=') {
            let bdf_s = trim_ascii_ws(lhs);
            let val_s = trim_ascii_ws(rhs);
            let bdf = match PciBdf::parse(bdf_s) {
                Ok(b) => b,
                Err(why) => {
                    errs.push(format!("{INI_PATH} line {line}: rebar BDF '{bdf_s}': {why}"));
                    continue;
                }
            };
            if matches!(val_s, "read" | "scan" | "auto") {
                errs.push(format!(
                    "{INI_PATH} line {line}: rebar per-GPU entry '{bdf_s}={val_s}' is not allowed - per-GPU entries take '<target>/<advertise>' or '0/0'; use global 'rebar = auto' for automatic per-card sizing"
                ));
                continue;
            }
            let pair = match parse_rebar_pair_value(val_s) {
                Ok(p) => p,
                Err(why) => {
                    errs.push(format!("{INI_PATH} line {line}: {why}"));
                    continue;
                }
            };
            if bdf_entries.iter().any(|x| x.bdf == bdf) {
                errs.push(format!(
                    "{INI_PATH} line {line}: rebar BDF {:04x}:{:02x}:{:02x}.{} listed twice",
                    bdf.seg, bdf.bus, bdf.dev, bdf.fun
                ));
                continue;
            }
            bdf_entries.push(RebarBdfEntry { bdf, pair });
        } else {
            if default_tok.is_some() {
                errs.push(format!(
                    "{INI_PATH} line {line}: rebar default pair given more than once (one unqualified '<target>/<advertise>' is allowed as the default for unlisted GPUs)"
                ));
                continue;
            }
            default_tok = Some((line, tok));
        }
    }
    if let Some((line, tok)) = default_tok {
        match parse_rebar_pair_value(tok) {
            Ok(Some((s, a))) => {
                r.rebar = Some(RebarSetting::Pair {
                    select: s,
                    advertise: a,
                })
            }
            Ok(None) => {} // 0/0 = no default for unlisted GPUs
            Err(why) => errs.push(format!("{INI_PATH} line {line}: {why}")),
        }
    }
    r.rebar_bdf = bdf_entries;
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
    let mut console_key_line: Option<u32> = None;
    let mut no_console_key_line: Option<u32> = None;
    let mut rebar_entries: Vec<&Entry> = Vec::new();
    let mut rebar_place_entries: Vec<&Entry> = Vec::new();
    for e in entries {
        // Conflict first: every governed key fights its whole marker set,
        // independently of value validity - a double-set arm is refused
        // even when the ini value itself is also broken.
        for m in markers_for(&e.key) {
            if marker(m) {
                let msg = format!(
                    "{INI_PATH} key '{}' and marker {m} both set the same arm - remove one of the two",
                    e.key
                );
                if !errs.contains(&msg) {
                    errs.push(msg);
                }
            }
        }
        if matches!(e.key.as_str(), "rebar_place" | "rebar_expand") {
            errs.push(format!(
                "{INI_PATH} line {}: key '{}' was removed/renamed - use 'rebar_realloc = shift-only|best-effort' (old keys are refused, zero GPU writes)",
                e.line, e.key
            ));
            continue;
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
            "console" => {
                console_key_line = Some(e.line);
                r.console = enum_value(e, &["on", "auto", "off"], &mut errs).map(|s| match s {
                    "on" => ConsoleMode::On,
                    "auto" => ConsoleMode::Auto,
                    _ => ConsoleMode::Off,
                });
            }
            "console_auto_ms" => {
                r.console_auto_ms = num_value(
                    e,
                    CONSOLE_AUTO_MS_MIN,
                    CONSOLE_AUTO_MS_MAX,
                    &mut errs,
                );
            }
            "no_console" => {
                // Legacy key (issue #360 fielded sticks): folds into the
                // console family. `true` -> Off, `false` -> On (explicit
                // opt-out of the old suppression). Both keys set in the
                // same ini is a refusal below.
                no_console_key_line = Some(e.line);
                let v = flag_value(e, &mut errs);
                r.no_console = v.unwrap_or(false);
                if let Some(v) = v {
                    r.console = Some(if v {
                        ConsoleMode::Off
                    } else {
                        ConsoleMode::On
                    });
                }
            }
            "preserve_log" => r.preserve_log = flag_value(e, &mut errs).unwrap_or(false),
            "relock" => r.relock = flag_value(e, &mut errs).unwrap_or(false),
            "force_continue" => r.force_continue = flag_value(e, &mut errs).unwrap_or(false),
            "preload" => r.preload = flag_value(e, &mut errs).unwrap_or(false),
            "ebs_watch" => r.ebs_watch = flag_value(e, &mut errs).unwrap_or(false),
            "ebs_selftest" => r.ebs_selftest = flag_value(e, &mut errs).unwrap_or(false),
            "host_probe" => r.host_probe = flag_value(e, &mut errs).unwrap_or(false),
            "gop_no_reorder" => r.gop_no_reorder = flag_value(e, &mut errs).unwrap_or(false),
            "gop_no_mirror" => r.gop_no_mirror = flag_value(e, &mut errs).unwrap_or(false),
            "rebar_gop" => r.rebar_gop = flag_value(e, &mut errs),
            "rebar_then_tx" => r.rebar_then_tx = flag_value(e, &mut errs),
            "rebar_realloc" => {
                r.rebar_realloc = enum_value(
                    e,
                    &[
                        "shift-only",
                        "best-effort",
                        "best-effort-with-reclaim",
                        "auto",
                    ],
                    &mut errs,
                )
                .map(|s| match s {
                    "shift-only" => RebarRealloc::ShiftOnly,
                    "best-effort" => RebarRealloc::BestEffort,
                    "best-effort-with-reclaim" => RebarRealloc::BestEffortWithReclaim,
                    "auto" => RebarRealloc::Auto,
                    _ => unreachable!("enum_value only returns listed values"),
                });
            }
            "acpi_widen" => {
                if let Some(v) = need_value(e, &mut errs) {
                    match parse_acpi_widen_value(v) {
                        Ok(w) => r.acpi_widen = w,
                        Err(why) => errs.push(format!("{INI_PATH} line {}: {why}", e.line)),
                    }
                }
            }
            "acpi_widen_map" => {
                if let Some(v) = enum_value(e, &["off", "direct"], &mut errs) {
                    r.acpi_widen_map = match v {
                        "direct" => AcpiWidenMap::Direct,
                        _ => AcpiWidenMap::Off,
                    };
                }
            }
            "acpi_wake" => {
                if let Some(v) = enum_value(e, &["off", "auto"], &mut errs) {
                    r.acpi_wake = match v {
                        "auto" => AcpiWake::Auto,
                        _ => AcpiWake::Off,
                    };
                }
            }
            "rebar_place_at" => {
                // Accumulated after the loop (same multi-GPU map grammar
                // as `rebar`).
                rebar_place_entries.push(e);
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
                if method_key_seen {
                    errs.push(format!(
                        "{INI_PATH} line {}: key 'acpi_patch_method' set twice",
                        e.line
                    ));
                }
                method_key_seen = true;
                if let Some(v) = need_value(e, &mut errs) {
                    if v == "full_nop" {
                        r.acpi_patch_method = AcpiPatchMethod::FullNop;
                    } else if v == "arm_seg" {
                        r.acpi_patch_method = AcpiPatchMethod::ArmSeg;
                    } else if v == "guard" || v == "arm_seg+pr3" {
                        // arm_seg+pr3 is the frozen compatibility spelling
                        // from rc3/rc4; its broken _PRx rewrite is gone and
                        // the value now selects the L2 guard implementation.
                        r.acpi_patch_method = AcpiPatchMethod::Guard;
                    } else if v.starts_with("arm_seg+pr3:") {
                        errs.push(format!(
                            "{INI_PATH} line {}: 'arm_seg+pr3:<list>' is removed (the L1.5 _PRx gate was replaced by the L2 guard); use 'arm_seg:<list>' or plain 'guard'",
                            e.line
                        ));
                    } else if v.starts_with("guard:") {
                        errs.push(format!(
                            "{INI_PATH} line {}: 'guard' takes no caller list (it is a public-body gate plus static explicit-path allowlist); use plain 'guard' or 'arm_seg:<list>'",
                            e.line
                        ));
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
                            "{INI_PATH} line {}: acpi_patch_method wants 'full_nop', 'arm_seg', 'guard' (legacy alias 'arm_seg+pr3'), or 'arm_seg:<SEG>[,<SEG>...]', got '{v}'",
                            e.line
                        ));
                    }
                }
            }
            "arm_seg" => {
                if arm_seg_key_seen {
                    errs.push(format!(
                        "{INI_PATH} line {}: key 'arm_seg' set twice",
                        e.line
                    ));
                }
                arm_seg_key_seen = true;
                if inline_arm_seg_seen {
                    errs.push(format!(
                        "{INI_PATH} line {}: caller list given both via the separate 'arm_seg' key and inline (arm_seg[+pr3]:<list>) - keep one",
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
            "cmp_gen3" => r.cmp_gen3 = flag_value(e, &mut errs).unwrap_or(false),
            "quadro" => r.quadro = flag_value(e, &mut errs),
            "ecc" => {
                r.ecc = enum_value(e, &["sram", "full", "off", "stock"], &mut errs).and_then(|s| {
                    match s {
                        "full" => Some(EccMode::Full),
                        "sram" => Some(EccMode::Sram),
                        _ => None,
                    }
                });
            }
            "msix" => r.msix = flag_value(e, &mut errs).unwrap_or(false),
            "rebar_cap" => {
                match e.value.as_deref() {
                    Some(v) if !v.is_empty() => {
                        let low = v.to_ascii_lowercase();
                        if matches!(low.as_str(), "off" | "false" | "0") {
                            r.rebar_cap = None;
                        } else {
                            match parse_rebar_advertise(v) {
                                Ok(0) => r.rebar_cap = None,
                                Ok(sel) => r.rebar_cap = Some(sel),
                                Err(why) => errs.push(format!(
                                    "{INI_PATH} line {}: rebar_cap: {why}",
                                    e.line
                                )),
                            }
                        }
                    }
                    _ => errs.push(format!(
                        "{INI_PATH} line {}: key 'rebar_cap' wants 'off', 1..=15, or a power-of-two size (128MB..=2048GB, e.g. 32GB, 256GB)",
                        e.line
                    )),
                }
            }
            "sriov" => {
                match e.value.as_deref() {
                    None => r.sriov = Some(SriovMode::Unhide),
                    Some(v) if !v.is_empty() => {
                        let low = v.to_ascii_lowercase();
                        match low.as_str() {
                            "true" | "on" => r.sriov = Some(SriovMode::Unhide),
                            "false" | "off" => r.sriov = None,
                            _ => match low.parse::<u32>() {
                                Ok(n) if (1..=16).contains(&n) => {
                                    r.sriov = Some(SriovMode::Vfs(n));
                                }
                                _ => errs.push(format!(
                                    "{INI_PATH} line {}: key 'sriov' wants true/on, false/off, or a VF count 1..=16, got '{v}'",
                                    e.line
                                )),
                            },
                        }
                    }
                    Some(_) => errs.push(format!(
                        "{INI_PATH} line {}: key 'sriov' cannot be empty (use bare 'sriov', true/false/off, or 1..=16)",
                        e.line
                    )),
                }
            }
            "tpc_unlock" => {
                // Bare key / empty value = safe all-off default; explicit
                // value is parsed by the loader's shared TPC parser.
                r.tpc_unlock = Some(match e.value.as_deref() {
                    None | Some("") => "all-off".to_string(),
                    Some(v) => v.to_string(),
                });
            }
            "tpc_lock" => {
                r.tpc_lock = need_value(e, &mut errs).map(str::to_string);
            }
            "gpc_unlock" => {
                r.gpc_unlock = need_value(e, &mut errs).map(str::to_string);
            }
            "ring_enum" => {
                r.ring_enum = need_value(e, &mut errs).map(str::to_string);
            }
            "devid_swap" => {
                // Bare key / empty value = CMP 40HX/30HX/50HX auto mapping;
                // explicit values are parsed by the loader's devid parser.
                r.devid_swap = Some(match e.value.as_deref() {
                    None | Some("") => "auto".to_string(),
                    Some(v) => v.to_string(),
                });
            }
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
            "chain_target_disk" => {
                if let Some(v) = need_value(e, &mut errs) {
                    match parse_chain_target_disk(v) {
                        Ok(_) => r.chain_target_disk = Some(v.to_string()),
                        Err(why) => errs.push(format!(
                            "{INI_PATH} line {}: chain_target_disk: {why}",
                            e.line
                        )),
                    }
                }
            }
            "prom_sha256" => r.prom_sha256 = need_value(e, &mut errs).map(str::to_string),
            "select_bdf" => r.select_bdf = need_value(e, &mut errs).map(str::to_string),
            "native_gop" => r.native_gop = need_value(e, &mut errs).map(str::to_string),
            "rebar_route" => {
                r.rebar_route = enum_value(
                    e,
                    &[
                        "xve_pair",
                        "cya_cfg",
                        "ecam",
                        "mmio",
                        "config",
                        "sec2_cfg",
                        "auto",
                    ],
                    &mut errs,
                )
                .map(|s| match s {
                    "xve_pair" | "mmio" => RebarRoute::XvePair,
                    "cya_cfg" => RebarRoute::CyaCfg,
                    "ecam" => RebarRoute::Ecam,
                    "config" => RebarRoute::Config,
                    "sec2_cfg" => RebarRoute::Sec2Cfg,
                    "auto" => RebarRoute::Auto,
                    _ => unreachable!("enum_value only returns listed values"),
                });
            }
            "rebar" => {
                // Accumulated after the loop so comma-separated entries
                // and repeated `rebar = ...` lines share one grammar:
                //   rebar = <target>/<advertise>              (default pair)
                //   rebar = <bdf>=<target>/<advertise>        (per-GPU entry)
                //   rebar = <bdf1>=<pair>, <bdf2>=<pair>      (multi-GPU map)
                // A single unqualified pair is the default for unlisted
                // GPUs; per-GPU entries override it (or `bdf=0/0` skips
                // that card). Global read/scan/auto remain single-token.
                rebar_entries.push(e);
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
    if let (Some(console_line), Some(legacy_line)) = (console_key_line, no_console_key_line) {
        errs.push(format!(
            "{INI_PATH} lines {console_line} and {legacy_line}: 'console' and legacy 'no_console' both set the console arm - keep 'console' only (no silent precedence)"
        ));
    }
    resolve_rebar_entries(&rebar_entries, &mut r, &mut errs);
    resolve_rebar_place_entries(&rebar_place_entries, &mut r, &mut errs);
    // A separate `arm_seg` list implies arm_seg mode when the method key
    // is absent; pairing it with an explicit `full_nop` is a refusal.
    if arm_seg_key_seen && !method_key_seen {
        r.acpi_patch_method = AcpiPatchMethod::ArmSeg;
    }
    if arm_seg_key_seen
        && method_key_seen
        && matches!(
            r.acpi_patch_method,
            AcpiPatchMethod::FullNop | AcpiPatchMethod::Guard
        )
    {
        errs.push(format!(
            "{INI_PATH}: 'arm_seg' conflicts with acpi_patch_method = {:?} - 'guard' takes no caller list; remove arm_seg or use acpi_patch_method = arm_seg",
            r.acpi_patch_method
        ));
    }
    if (method_key_seen || arm_seg_key_seen)
        && matches!(r.acpi_patch, Some(AcpiTier::Scan) | Some(AcpiTier::Patch))
    {
        warnings.push(format!(
            "{INI_PATH}: acpi_patch_method/arm_seg only apply to descriptor-free all/d3/gc6 tiers - ignored for acpi_patch = {:?}",
            r.acpi_patch
        ));
    }
    if r.rebar_place_any() && r.rebar_realloc == Some(RebarRealloc::ShiftOnly) {
        errs.push(format!(
            "{INI_PATH}: 'rebar_place_at' supplies an expansion ceiling and conflicts with rebar_realloc = shift-only - use rebar_realloc = best-effort (or drop rebar_place_at)"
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
    fn gop_no_mirror_flag_and_marker() {
        assert!(resolve_ok("gop_no_mirror\n").gop_no_mirror);
        assert!(!resolve_ok("gop_no_mirror = false\n").gop_no_mirror);
        assert!(!resolve_ok("relock\n").gop_no_mirror);
        assert_eq!(markers_for("gop_no_mirror"), &["\\tx-gop-no-mirror.txt"]);
    }

    #[test]
    fn rebar_combined_arms_are_tri_state() {
        // Absent = None (loader applies the pair-arm default ON).
        let r = resolve_ok("rebar = auto\n");
        assert_eq!(r.rebar_gop, None);
        assert_eq!(r.rebar_then_tx, None);
        // Bare / true / false are all preserved distinctly.
        assert_eq!(resolve_ok("rebar_gop\n").rebar_gop, Some(true));
        assert_eq!(resolve_ok("rebar_gop = false\n").rebar_gop, Some(false));
        assert_eq!(resolve_ok("rebar_then_tx\n").rebar_then_tx, Some(true));
        assert_eq!(resolve_ok("rebar_then_tx = false\n").rebar_then_tx, Some(false));
        assert!(!resolve_err("rebar_gop = maybe").is_empty());
        assert!(!resolve_err("rebar_then_tx = maybe").is_empty());
    }

    #[test]
    fn preserve_log_flag() {
        let r = resolve_ok("preserve_log\n");
        assert!(r.preserve_log);
        assert!(!r.no_log && !r.no_console);
    }

    // ---- resolver: console family (#360) ------------------------------

    #[test]
    fn console_mode_family_and_threshold() {
        assert_eq!(resolve_ok("").console, None);
        assert_eq!(resolve_ok("console = on\n").console, Some(ConsoleMode::On));
        assert_eq!(resolve_ok("console = auto\n").console, Some(ConsoleMode::Auto));
        assert_eq!(resolve_ok("console = off\n").console, Some(ConsoleMode::Off));
        // Bare / unknown values are refusals.
        assert!(!resolve_err("console\n").is_empty());
        assert!(!resolve_err("console = ON\n").is_empty());
        assert!(!resolve_err("console = fast\n").is_empty());

        // Threshold is ini-only with strict 20..=5000 bounds.
        assert_eq!(resolve_ok("").console_auto_ms, None);
        assert_eq!(resolve_ok("console_auto_ms = 20\n").console_auto_ms, Some(20));
        assert_eq!(resolve_ok("console_auto_ms = 100\n").console_auto_ms, Some(100));
        assert_eq!(resolve_ok("console_auto_ms = 5000\n").console_auto_ms, Some(5000));
        assert_eq!(
            resolve_ok("console = auto\nconsole_auto_ms = 250\n").console,
            Some(ConsoleMode::Auto)
        );
        assert!(!resolve_err("console_auto_ms = 19\n").is_empty());
        assert!(!resolve_err("console_auto_ms = 5001\n").is_empty());
        assert!(!resolve_err("console_auto_ms = junk\n").is_empty());
        assert!(!resolve_err("console_auto_ms\n").is_empty());
        assert_eq!(markers_for("console"), &["\\tx-no-console.txt"]);
        assert!(markers_for("console_auto_ms").is_empty());
    }

    #[test]
    fn legacy_no_console_folds_into_console_mode() {
        let r = resolve_ok("no_console\n");
        assert!(r.no_console);
        assert_eq!(r.console, Some(ConsoleMode::Off));
        let r = resolve_ok("no_console = true\n");
        assert!(r.no_console);
        assert_eq!(r.console, Some(ConsoleMode::Off));
        let r = resolve_ok("no_console = false\n");
        assert!(!r.no_console);
        assert_eq!(r.console, Some(ConsoleMode::On));
        assert!(!resolve_err("no_console = maybe\n").is_empty());

        // Both the new key and the legacy key on one stick is a refusal
        // (no silent precedence), regardless of values.
        let errs = resolve_err("console = auto\nno_console = true\n");
        assert!(
            errs.iter().any(|e| e.contains("both set the console arm")),
            "{errs:?}"
        );
        let errs = resolve_err("console = off\nno_console = false\n");
        assert!(
            errs.iter().any(|e| e.contains("both set the console arm")),
            "{errs:?}"
        );
    }

    #[test]
    fn console_arm_fights_the_legacy_marker() {
        for raw in [
            "console = auto\n",
            "console = on\n",
            "no_console = false\n",
            "no_console = true\n",
        ] {
            let es = entries(raw);
            let mut w = StdVec::new();
            let mut set = |p: &str| p == "\\tx-no-console.txt";
            let errs = resolve(&es, &mut set, &mut w).expect_err("conflict");
            assert!(
                errs.iter().any(|e| e.contains("\\tx-no-console.txt")),
                "{raw}: {errs:?}"
            );
        }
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
        assert_eq!(resolve_ok("rebar = auto").rebar, Some(RebarSetting::Auto));
        assert!(!resolve_err("rebar = AUTO").is_empty());
        assert!(!resolve_err("rebar = auto/32GB").is_empty());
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
        assert_eq!(
            resolve_ok("rebar_route = xve_pair").rebar_route,
            Some(RebarRoute::XvePair)
        );
        assert_eq!(
            resolve_ok("rebar_route = cya_cfg").rebar_route,
            Some(RebarRoute::CyaCfg)
        );
        // Legacy spelling stays accepted and maps to the default pair route.
        assert_eq!(
            resolve_ok("rebar_route = mmio").rebar_route,
            Some(RebarRoute::XvePair)
        );
        assert_eq!(
            resolve_ok("rebar_route = config").rebar_route,
            Some(RebarRoute::Config)
        );
        assert_eq!(
            resolve_ok("rebar_route = sec2_cfg").rebar_route,
            Some(RebarRoute::Sec2Cfg)
        );
        assert_eq!(
            resolve_ok("rebar_route = auto").rebar_route,
            Some(RebarRoute::Auto)
        );
        assert!(RebarRoute::Auto.is_auto());
        assert!(!RebarRoute::XvePair.is_auto());
        assert_eq!(
            RebarRoute::auto_candidates(Some("tu10x"), false),
            &[RebarRoute::Config, RebarRoute::XvePair, RebarRoute::CyaCfg]
        );
        assert_eq!(
            RebarRoute::auto_candidates(Some("tu11x"), false),
            &[RebarRoute::Config, RebarRoute::XvePair, RebarRoute::CyaCfg]
        );
        assert_eq!(
            RebarRoute::auto_candidates(Some("ga102"), false),
            &[RebarRoute::XvePair, RebarRoute::CyaCfg]
        );
        assert_eq!(
            RebarRoute::auto_candidates(Some("ga102"), true),
            &[RebarRoute::XvePair]
        );
        assert_eq!(
            RebarRoute::auto_candidates(Some("ad102"), false),
            &[RebarRoute::XvePair]
        );
        assert_eq!(
            RebarRoute::auto_candidates(None, false),
            &[RebarRoute::XvePair]
        );
        // Auto plan: config probe gates only the no-SBR Config candidate;
        // fallbacks are strictly the remaining same-reset XVE routes.
        assert_eq!(
            RebarRoute::auto_plan(Some("tu10x"), false, true),
            (RebarRoute::Config, &[] as &[RebarRoute])
        );
        assert_eq!(
            RebarRoute::auto_plan(Some("tu10x"), false, false),
            (RebarRoute::XvePair, &[RebarRoute::CyaCfg] as &[RebarRoute])
        );
        assert_eq!(
            RebarRoute::auto_plan(Some("tu11x"), false, false),
            (RebarRoute::XvePair, &[RebarRoute::CyaCfg] as &[RebarRoute])
        );
        assert_eq!(
            RebarRoute::auto_plan(Some("ga102"), false, true),
            (RebarRoute::XvePair, &[RebarRoute::CyaCfg] as &[RebarRoute])
        );
        assert_eq!(
            RebarRoute::auto_plan(Some("ga102"), true, true),
            (RebarRoute::XvePair, &[] as &[RebarRoute])
        );
        assert_eq!(
            RebarRoute::auto_plan(Some("ad102"), false, true),
            (RebarRoute::XvePair, &[] as &[RebarRoute])
        );
        assert_eq!(
            RebarRoute::auto_plan(None, false, true),
            (RebarRoute::XvePair, &[] as &[RebarRoute])
        );
        for (plan, _) in [
            RebarRoute::auto_plan(Some("tu10x"), false, true),
            RebarRoute::auto_plan(Some("tu10x"), false, false),
            RebarRoute::auto_plan(Some("ga102"), false, true),
        ] {
            assert_ne!(plan, RebarRoute::Auto);
            assert_ne!(plan, RebarRoute::Ecam);
            assert_ne!(plan, RebarRoute::Sec2Cfg);
        }
        assert!(RebarRoute::XvePair.supported_by_ada_default_payload());
        assert!(!RebarRoute::Ecam.supported_by_ada_default_payload());
        assert!(!RebarRoute::Config.supported_by_ada_default_payload());
        assert!(!RebarRoute::CyaCfg.supported_by_ada_default_payload());
        assert!(!RebarRoute::Sec2Cfg.supported_by_ada_default_payload());
        assert!(!RebarRoute::Config.requires_sbr());
        assert!(RebarRoute::XvePair.requires_sbr());
        assert!(RebarRoute::CyaCfg.requires_sbr());
        assert!(RebarRoute::Ecam.requires_sbr());
        assert!(RebarRoute::Sec2Cfg.requires_sbr());
        assert!(!resolve_err("rebar_route = cya").is_empty());
        // bare / half-slash forms are refusals now (spell 0 explicitly)
        assert!(!resolve_err("rebar = 11").is_empty());
        assert!(!resolve_err("rebar = 9/").is_empty());
        assert!(!resolve_err("rebar = /9").is_empty());
        assert!(!resolve_err("rebar = 11/16").is_empty());
        assert!(!resolve_err("rebar = 20/9").is_empty());
        assert!(!resolve_err("rebar = a/b").is_empty());
    }

    #[test]
    fn rebar_family_gate_accepts_turing_ampere_ada_only() {
        // ReBAR engine family gate: only Turing/Ampere/Ada are supported;
        // Pascal/Volta/Maxwell and unknown IDs (None) are refused zero-write.
        for fam in [Some("tu10x"), Some("tu11x"), Some("ga102"), Some("ad102")] {
            assert!(RebarRoute::family_supported(fam), "{fam:?}");
        }
        for fam in [
            None,
            Some("pascal"),
            Some("volta"),
            Some("maxwell"),
            Some(""),
            Some("unknown"),
        ] {
            assert!(!RebarRoute::family_supported(fam), "{fam:?}");
        }
    }

    #[test]
    fn cya_cfg_route_encoding() {
        // size_idx -> CFG low-nibble selector = size_idx - 6 (64 MiB base).
        assert_eq!(rebar_cfg_selector(6), Some(0)); // 64 MiB
        assert_eq!(rebar_cfg_selector(8), Some(2)); // 256 MiB (1f07 stock)
        assert_eq!(rebar_cfg_selector(13), Some(7)); // 8 GiB (40HX target)
        assert_eq!(rebar_cfg_selector(14), Some(8)); // 16 GiB
        assert_eq!(rebar_cfg_selector(15), Some(9)); // 32 GiB
        assert_eq!(rebar_cfg_selector(16), Some(10)); // 64 GiB
        // cya_cfg derives the selector from the right-hand advertise field:
        // advertise 9 -> top size_idx 15 -> selector 9 (= advertise).
        assert_eq!(rebar_cfg_selector(9 + 6), Some(9));
        assert_eq!(rebar_cfg_selector(21), Some(15));
        assert_eq!(rebar_cfg_selector(5), None);
        assert_eq!(rebar_cfg_selector(22), None);

        // Preserve stock non-selector bits; set enable and selector.
        assert_eq!(rebar_cfg_value(0x0000_0002, 7), Some(0x8000_0007));
        assert_eq!(rebar_cfg_value(0x0000_0000, 7), Some(0x8000_0007));
        assert_eq!(rebar_cfg_value(0x8000_0009, 10), Some(0x8000_000a));
        assert_eq!(rebar_cfg_value(0x0000_0002, 16), None);

        // CAP bitmap: bit (n+4) = 2^n MiB.
        assert_eq!(rebar_mask_for_selector(0), Some(0x0000_0400)); // 64 MiB
        assert_eq!(rebar_mask_for_selector(2), Some(0x0000_1c00)); // ..256 MiB
        assert_eq!(rebar_mask_for_selector(7), Some(0x0003_fc00)); // ..8 GiB
        assert_eq!(rebar_mask_for_selector(8), Some(0x0007_fc00)); // ..16 GiB
        assert_eq!(rebar_mask_for_selector(9), Some(0x000f_fc00)); // ..32 GiB
        assert_eq!(rebar_mask_for_selector(10), Some(0x001f_fc00)); // ..64 GiB
        assert_eq!(rebar_mask_for_selector(16), None);
    }

    #[test]
    fn rebar_accepts_human_size_inputs() {
        // Left = selected aperture size; right = advertised top size.
        assert_eq!(
            resolve_ok("rebar = 32GB/32GB").rebar,
            Some(RebarSetting::Pair { select: 15, advertise: 9 })
        );
        // Advertise field conversion is top_idx - 6: field 9 is 32 GiB
        // (2^(9+6) MiB), not the select-side 2^9 MiB = 512 MiB. Writing
        // 512MB on the right is a different (wrong) shape: field 3.
        assert_eq!(
            resolve_ok("rebar = 32GB/512MB").rebar,
            Some(RebarSetting::Pair { select: 15, advertise: 3 })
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
    fn rebar_per_gpu_map_and_default_override() {
        let b1 = PciBdf::parse("01:00.0").expect("bdf");
        assert_eq!((b1.seg, b1.bus, b1.dev, b1.fun), (0, 1, 0, 0));
        let b2 = PciBdf::parse("0000:02:00.0").expect("bdf");
        assert_eq!((b2.seg, b2.bus, b2.dev, b2.fun), (0, 2, 0, 0));
        let b3 = PciBdf::parse("0002:03:1f.7").expect("bdf");
        assert_eq!((b3.seg, b3.bus, b3.dev, b3.fun), (2, 3, 0x1f, 7));
        assert!(PciBdf::parse("01:00").is_err());
        assert!(PciBdf::parse("10000:01:00.0").is_err());
        assert!(PciBdf::parse("01:20.0").is_err());
        assert!(PciBdf::parse("01:00.8").is_err());
        assert!(PciBdf::parse("01:00.0x1").is_err());

        // Single line comma-separated map, no default.
        let r = resolve_ok("rebar = 0000:01:00.0=13/7, 02:00.0=15/9
");
        assert_eq!(r.rebar, None);
        assert_eq!(r.rebar_bdf.len(), 2);
        assert_eq!(r.rebar_for(b1), Some(RebarSetting::Pair { select: 13, advertise: 7 }));
        assert_eq!(r.rebar_for(b2), Some(RebarSetting::Pair { select: 15, advertise: 9 }));
        let unknown = PciBdf::parse("04:00.0").unwrap();
        assert_eq!(r.rebar_for(unknown), None);

        // Repeated lines + default pair + explicit skip override.
        let r = resolve_ok(
            "rebar = 13/7
rebar = 0000:02:00.0=15/9
rebar = 03:00.0=0/0
",
        );
        assert_eq!(r.rebar, Some(RebarSetting::Pair { select: 13, advertise: 7 }));
        assert_eq!(r.rebar_bdf.len(), 2);
        assert_eq!(r.rebar_for(b2), Some(RebarSetting::Pair { select: 15, advertise: 9 }));
        let b3z = PciBdf::parse("03:00.0").unwrap();
        assert_eq!(r.rebar_for(b3z), None);
        assert_eq!(r.rebar_for(unknown), Some(RebarSetting::Pair { select: 13, advertise: 7 }));

        // Human sizes and 0/0 default are allowed in map entries.
        let r = resolve_ok("rebar = 0/0, 02:00.0=8GB/8GB
");
        assert_eq!(r.rebar, None);
        assert_eq!(r.rebar_for(b2), Some(RebarSetting::Pair { select: 13, advertise: 7 }));

        // Refusals: duplicate BDF, two defaults, per-GPU auto, global mixing.
        assert!(!resolve_err("rebar = 01:00.0=13/7, 01:00.0=15/9
").is_empty());
        assert!(!resolve_err("rebar = 13/7
rebar = 15/9
").is_empty());
        assert!(!resolve_err("rebar = 01:00.0=auto
").is_empty());
        assert!(!resolve_err("rebar = auto
rebar = 01:00.0=13/7
").is_empty());
        assert!(!resolve_err("rebar = 01:00.0=13/7,
").is_empty());
        assert!(!resolve_err("rebar = bad=13/7
").is_empty());
    }

    #[test]
    fn rebar_repeated_lines_conflict_deduplicated() {
        let es = entries("rebar = 01:00.0=13/7
rebar = 02:00.0=15/9
");
        let mut w = StdVec::new();
        let mut marker = |p: &str| p == "\\tx-rebar.txt";
        let errs = resolve(&es, &mut marker, &mut w).expect_err("marker conflict");
        assert_eq!(errs.len(), 1, "one conflict line for repeated rebar entries: {errs:?}");
        assert!(errs[0].contains("\\tx-rebar.txt"));
    }

    #[test]
    fn rebar_force_shapes_and_removed_keys() {
        assert!(resolve_ok("rebar_force").rebar_force);
        assert!(resolve_ok("rebar_force = true").rebar_force);
        assert!(!resolve_ok("rebar_force = false").rebar_force);
        // unknown values are refusals, not silent defaults
        assert!(!resolve_err("rebar_force = perhaps").is_empty());
        // rebar_place / rebar_expand were removed or renamed: explicit
        // refusals (never silently fall back to the bare Stage A pair).
        for old in ["rebar_place", "rebar_place = true", "rebar_expand", "rebar_expand = true"] {
            let errs = resolve_err(old);
            assert!(
                errs.iter().any(|s| s.contains("rebar_realloc")),
                "old key {old:?} must point at rebar_realloc: {errs:?}"
            );
        }
        assert_eq!(markers_for("rebar_place"), &[] as &[&str]);
        assert_eq!(markers_for("rebar_expand"), &[] as &[&str]);
        // rebar_fit was removed: the key is now an unsupported-key warning
        // (no effect) and its marker no longer conflicts with anything.
        assert_eq!(markers_for("rebar_fit"), &[] as &[&str]);
    }

    #[test]
    fn rebar_realloc_best_effort_with_reclaim_shape() {
        assert_eq!(
            resolve_ok("rebar_realloc = best-effort-with-reclaim").rebar_realloc,
            Some(RebarRealloc::BestEffortWithReclaim)
        );
        assert_eq!(
            resolve_ok("rebar_realloc = auto").rebar_realloc,
            Some(RebarRealloc::Auto)
        );
        assert!(RebarRealloc::BestEffortWithReclaim.allows_expand());
        assert!(RebarRealloc::BestEffortWithReclaim.reclaims_siblings());
        assert!(RebarRealloc::Auto.allows_expand());
        assert!(RebarRealloc::Auto.reclaims_siblings());
        assert!(RebarRealloc::BestEffort.allows_expand());
        assert!(!RebarRealloc::BestEffort.reclaims_siblings());
        assert!(!RebarRealloc::ShiftOnly.allows_expand());
        assert!(!RebarRealloc::ShiftOnly.reclaims_siblings());
        let ok = resolve_ok("rebar_realloc = best-effort-with-reclaim
rebar_place_at = 128GB/64GB
");
        assert_eq!(ok.rebar_realloc, Some(RebarRealloc::BestEffortWithReclaim));
        assert!(ok.rebar_place_at.is_some());
    }

    #[test]
    fn rebar_realloc_and_place_at_shapes() {
        // rebar_realloc: ini-only enum (no marker fast path).
        assert_eq!(
            resolve_ok("rebar_realloc = shift-only").rebar_realloc,
            Some(RebarRealloc::ShiftOnly)
        );
        assert_eq!(
            resolve_ok("rebar_realloc = best-effort").rebar_realloc,
            Some(RebarRealloc::BestEffort)
        );
        assert!(resolve_ok("rebar = 11/9").rebar_realloc.is_none());
        for bad in [
            "rebar_realloc",
            "rebar_realloc = true",
            "rebar_realloc = shift+expand",
            "rebar_realloc = perhaps",
        ] {
            assert!(!resolve_err(bad).is_empty(), "{bad:?} must be refused");
        }
        assert_eq!(markers_for("rebar_realloc"), &[] as &[&str]);
        // A pinned ceiling only matters when expansion is allowed.
        assert!(!resolve_err("rebar_realloc = shift-only\nrebar_place_at = 128GB/64GB\n").is_empty());
        let ok = resolve_ok("rebar_realloc = best-effort\nrebar_place_at = 128GB/64GB\n");
        assert_eq!(ok.rebar_realloc, Some(RebarRealloc::BestEffort));
        assert!(ok.rebar_place_at.is_some());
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
        // The ceiling is a range, not an aperture: non-power-of-two
        // lengths (48GB) are valid as long as a size-aligned hole fits.
        assert_eq!(
            resolve_ok("rebar_place_at = 128GB/48GB").rebar_place_at,
            Some((128u64 << 30, 48u64 << 30))
        );
        assert_eq!(
            resolve_ok("rebar_place_at = 0x2000000000/0xC00000000").rebar_place_at,
            Some((0x2000_0000_00, 0xc_0000_0000))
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
    fn rebar_place_at_per_gpu_map() {
        let b1 = PciBdf::parse("01:00.0").unwrap();
        let b2 = PciBdf::parse("0000:02:00.0").unwrap();
        let b3 = PciBdf::parse("03:00.0").unwrap();
        let b4 = PciBdf::parse("04:00.0").unwrap();

        // Comma-separated per-BDF map, no default.
        let r = resolve_ok("rebar_place_at = 01:00.0=128GB/64GB, 0000:02:00.0=0x2000000000/0x800000000");
        assert_eq!(r.rebar_place_at, None);
        assert_eq!(r.rebar_place_bdf.len(), 2);
        assert_eq!(r.rebar_place_at_for(b1), Some((128u64 << 30, 64u64 << 30)));
        assert_eq!(r.rebar_place_at_for(b2), Some((0x2000_0000_00, 0x8_0000_0000)));
        assert_eq!(r.rebar_place_at_for(b3), None);

        // Repeated lines + default + override + explicit 0/0 skip.
        let r = resolve_ok(r#"rebar_place_at = 128GB/64GB
rebar_place_at = 02:00.0=0x4000000000/64GB
rebar_place_at = 03:00.0=0/0
"#);
        assert_eq!(r.rebar_place_at, Some((128u64 << 30, 64u64 << 30)));
        assert_eq!(r.rebar_place_at_for(b2), Some((0x4000_0000_00, 64u64 << 30)));
        assert_eq!(r.rebar_place_at_for(b3), None);
        assert_eq!(r.rebar_place_at_for(b4), Some((128u64 << 30, 64u64 << 30)));

        // 0/0 default + map entries; scalar 0/0 = no pin.
        let r = resolve_ok("rebar_place_at = 0/0, 01:00.0=128GB/64GB");
        assert_eq!(r.rebar_place_at, None);
        assert_eq!(r.rebar_place_at_for(b1), Some((128u64 << 30, 64u64 << 30)));
        assert_eq!(r.rebar_place_at_for(b2), None);
        assert_eq!(resolve_ok("rebar_place_at = 0/0").rebar_place_at, None);

        // Duplicate BDF / twice default / malformed entries refused.
        for bad in [
            "rebar_place_at = 01:00.0=128GB/64GB, 01:00.0=128GB/64GB",
            "rebar_place_at = 128GB/64GB, 256GB/32GB",
            "rebar_place_at = 01:00.0=0x0/0x1000",
            "rebar_place_at = 01:00.0=0GB/64GB",
            "rebar_place_at = 01:00.0=128GB/0",
            "rebar_place_at = 01:00.0=128GB/64GB,",
            "rebar_place_at = bad=128GB/64GB",
            "rebar_place_at = 01:00.0",
        ] {
            assert!(!resolve_err(bad).is_empty(), "{bad:?} must be refused");
        }

        // shift-only conflicts with any real pin (including map entries),
        // but not with a map consisting only of 0/0 skips.
        assert!(!resolve_err("rebar_realloc = shift-only
rebar_place_at = 01:00.0=128GB/64GB").is_empty());
        assert!(resolve_ok("rebar_realloc = shift-only
rebar_place_at = 0/0, 01:00.0=0/0").rebar_place_bdf.len() == 1);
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

        // L2 guard: new spelling and frozen legacy arm_seg+pr3 alias
        // both select Guard (no caller list, no _PRx rewrite).
        let r = resolve_ok("acpi_patch_method = guard");
        assert_eq!(r.acpi_patch_method, AcpiPatchMethod::Guard);
        assert!(r.arm_seg.is_empty());
        let r = resolve_ok("acpi_patch_method = arm_seg+pr3");
        assert_eq!(r.acpi_patch_method, AcpiPatchMethod::Guard);
        assert!(r.arm_seg.is_empty());
        assert!(!resolve_err("acpi_patch_method = guard:_PS3").is_empty());
        assert!(!resolve_err("acpi_patch_method = arm_seg+pr3:_PS3,VDOF").is_empty());
        assert!(!resolve_err("arm_seg = _PS3\nacpi_patch_method = guard").is_empty());
        assert!(!resolve_err("arm_seg = _PS3\nacpi_patch_method = arm_seg+pr3").is_empty());

        // Refusals: bare/unknown method value, malformed list, duplicate
        // entry, conflicting full_nop + arm_seg, double list definition.
        assert!(!resolve_err("acpi_patch_method").is_empty());
        assert!(!resolve_err("acpi_patch_method = auto").is_empty());
        assert!(!resolve_err("acpi_patch_method = arm_seg:").is_empty());
        assert!(!resolve_err("acpi_patch_method = arm_seg:OSC").is_empty());
        assert!(!resolve_err("acpi_patch_method = arm_seg:osc").is_empty());
        assert!(!resolve_err("acpi_patch_method = arm_seg:_OSC,").is_empty());
        assert!(!resolve_err("acpi_patch_method = arm_seg+pr3:").is_empty());
        assert!(!resolve_err("acpi_patch_method = arm_seg+pr3:OSC").is_empty());
        assert!(!resolve_err("acpi_patch_method = arm_seg+pr3:_OSC,").is_empty());
        assert!(!resolve_err("acpi_patch_method = guard:").is_empty());
        assert!(!resolve_err("acpi_patch_method = l2_guard").is_empty());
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
    fn crlf_line_numbers_match_lf() {
        let es = entries("# c1\r\n; c2\r\n\r\nrelock\r\nno_log\r\n");
        assert_eq!(es.len(), 2);
        assert_eq!(es[0].key, "relock");
        assert_eq!(es[0].line, 4);
        assert_eq!(es[1].key, "no_log");
        assert_eq!(es[1].line, 5);
        assert!(matches!(
            parse(b"relock\r\nbad key\r\n"),
            Err(ParseError::BadSyntax { line: 2, .. })
        ));
        assert!(matches!(
            parse(b"relock\r\nrelock\r\n"),
            Err(ParseError::DuplicateKey { line: 2, key }) if key == "relock"
        ));
    }

    #[test]
    fn acpi_patch_method_duplicate_conflicts_and_tier_warnings() {
        // Duplicate lines are refused at parse with the real (CRLF-aware)
        // line number; resolve keeps the same guard for direct callers.
        assert!(matches!(
            parse(b"acpi_patch_method = full_nop\r\nacpi_patch_method = arm_seg\r\n"),
            Err(ParseError::DuplicateKey { line: 2, key }) if key == "acpi_patch_method"
        ));
        assert!(matches!(
            parse(b"arm_seg = _OSC\r\narm_seg = VDOF\r\n"),
            Err(ParseError::DuplicateKey { line: 2, key }) if key == "arm_seg"
        ));
        let direct = StdVec::from([
            Entry {
                key: "acpi_patch_method".to_string(),
                value: Some("full_nop".to_string()),
                line: 1,
            },
            Entry {
                key: "acpi_patch_method".to_string(),
                value: Some("arm_seg".to_string()),
                line: 2,
            },
        ]);
        let mut w = StdVec::new();
        let errs = resolve(&direct, &mut no_markers, &mut w).expect_err("duplicate refused");
        assert!(errs.iter().any(|e| e.contains("line 2") && e.contains("set twice")));

        // Conflicting shapes remain refusals.
        assert!(!resolve_err("acpi_patch_method = full_nop\narm_seg = _OSC").is_empty());
        assert!(!resolve_err(
            "acpi_patch_method = arm_seg:_OSC\narm_seg = VDOF"
        )
        .is_empty());
        assert!(!resolve_err(
            "arm_seg = VDOF\nacpi_patch_method = arm_seg:_OSC"
        )
        .is_empty());

        // Method/arm_seg keys only govern descriptor-free tiers: scan and
        // patch warn, all/d3/gc6 stay quiet.
        for raw in [
            "acpi_patch = scan\nacpi_patch_method = arm_seg\n",
            "acpi_patch = scan\narm_seg = _OSC\n",
            "acpi_patch = scan\nacpi_patch_method = arm_seg+pr3\n",
            "acpi_patch = patch\nacpi_patch_method = full_nop\n",
            "acpi_patch = patch\narm_seg = _OSC\n",
            "acpi_patch = patch\nacpi_patch_method = guard\n",
        ] {
            let mut ws = StdVec::new();
            let es = entries(raw);
            resolve(&es, &mut no_markers, &mut ws).expect("resolves with warning");
            assert!(
                ws.iter().any(|s| s.contains("only apply to descriptor-free")),
                "expected tier warning for {raw:?}, got {ws:?}"
            );
        }
        for raw in [
            "acpi_patch = all\nacpi_patch_method = arm_seg\n",
            "acpi_patch = all\nacpi_patch_method = arm_seg+pr3\n",
            "acpi_patch = d3\narm_seg = _OSC\n",
            "acpi_patch = d3\nacpi_patch_method = arm_seg+pr3\n",
            "acpi_patch = gc6\nacpi_patch_method = arm_seg\n",
            "acpi_patch = gc6\nacpi_patch_method = guard\n",
        ] {
            let mut ws = StdVec::new();
            let es = entries(raw);
            resolve(&es, &mut no_markers, &mut ws).expect("resolves quietly");
            assert!(
                !ws.iter().any(|s| s.contains("only apply to descriptor-free")),
                "unexpected tier warning for {raw:?}: {ws:?}"
            );
        }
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
    fn rebar_only_marker_conflicts_with_combined_key() {
        // \tx-rebar-only.txt is the marker spelling of rebar_then_tx = false
        // (the explicit rebar-only control arm); setting the ini key too is
        // a double-set refusal, same as the other marker twins.
        let es = entries("rebar_then_tx = false\n");
        let mut w = StdVec::new();
        let mut set = |p: &str| p == "\\tx-rebar-only.txt";
        let errs = resolve(&es, &mut set, &mut w).expect_err("conflict");
        assert!(errs.iter().any(|e| e.contains("\\tx-rebar-only.txt")));
    }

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

    // ---- chain_target_disk selector -----------------------------------

    #[test]
    fn chain_target_disk_parses_guid_and_hd_forms() {
        // UEFI HD-node order: groups 1..3 are little-endian inside the
        // stored signature; groups 4..5 are byte-exact (the inverse of
        // uefi::Guid::from_bytes(...).to_string()).
        let want = [
            0x78, 0x56, 0x34, 0x12, 0x34, 0x12, 0x78, 0x56, 0x9a, 0xbc, 0xde, 0xf0, 0x12, 0x34,
            0x56, 0x78,
        ];
        let guid = "12345678-1234-5678-9abc-def012345678";
        assert_eq!(
            parse_chain_target_disk(guid).unwrap(),
            ChainTargetDisk { part: None, sig: want }
        );
        assert_eq!(
            parse_chain_target_disk(&format!("{{{guid}}}")).unwrap(),
            ChainTargetDisk { part: None, sig: want }
        );
        assert_eq!(
            parse_chain_target_disk("  HD(PART2, SIG12345678-1234-5678-9ABC-DEF012345678)  ")
                .unwrap(),
            ChainTargetDisk { part: Some(2), sig: want }
        );
        let hd = parse_chain_target_disk(&format!("hd(part7,sig{guid})")).unwrap();
        assert_eq!(hd.describe(), format!("hd(part7,sig{guid})"));
        assert_eq!(
            parse_chain_target_disk(guid).unwrap().describe(),
            guid
        );
    }

    #[test]
    fn chain_target_disk_refuses_malformed_values() {
        for bad in [
            "",
            "12345678-1234-5678-9abc-def01234567",
            "12345678-1234-5678-9abc-def01234567g",
            "{12345678-1234-5678-9abc-def012345678",
            "hd(part1,sig12345678-1234-5678-9abc-def012345678",
            "hd(part,sig12345678-1234-5678-9abc-def012345678)",
            "hd(part1,sigdeadbeef)",
            "hd(part1,sig12345678-1234-5678-9abc-def012345678,extra)",
            "hd(partx,sig12345678-1234-5678-9abc-def012345678)",
            "hd(part1,12345678-1234-5678-9abc-def012345678)",
        ] {
            assert!(
                parse_chain_target_disk(bad).is_err(),
                "selector {bad:?} must be refused"
            );
        }
    }

    #[test]
    fn chain_target_disk_resolves_and_fights_marker() {
        let guid = "12345678-1234-5678-9abc-def012345678";
        let r = resolve_ok(&format!(
            "chain_target_disk = hd(part2,sig{guid})\nchain_target = \\EFI\\Microsoft\\Boot\\bootmgfw.efi\n"
        ));
        let expected = format!("hd(part2,sig{guid})");
        assert_eq!(r.chain_target_disk.as_deref(), Some(expected.as_str()));
        assert_eq!(
            r.chain_target.as_deref(),
            Some("\\EFI\\Microsoft\\Boot\\bootmgfw.efi")
        );

        let errs = resolve_err("chain_target_disk = not-a-guid\n");
        assert!(errs.iter().any(|e| e.contains("chain_target_disk")));

        let es = entries(&format!("chain_target_disk = {guid}\n"));
        let mut w = StdVec::new();
        let mut set = |p: &str| p == "\\chain-target-disk.txt";
        let errs = resolve(&es, &mut set, &mut w).expect_err("conflict");
        assert!(errs.iter().any(|e| e.contains("\\chain-target-disk.txt")));
        assert_eq!(markers_for("chain_target_disk"), &["\\chain-target-disk.txt"]);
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

    // ---- CMP 40HX volatile fuse-shadow keys ---------------------------

    #[test]
    fn cmp_fuse_key_default_off_and_fights_its_marker() {
        let r = resolve_ok("");
        assert!(!r.cmp_gen3);

        let r = resolve_ok("cmp_gen3\n");
        assert!(r.cmp_gen3);

        let r = resolve_ok("cmp_gen3 = true\n");
        assert!(r.cmp_gen3);

        let r = resolve_ok("cmp_gen3 = false\n");
        assert!(!r.cmp_gen3);

        assert_eq!(markers_for("cmp_gen3"), &["\\tx-cmp-gen3.txt"]);

        let es = entries("cmp_gen3\n");
        let mut w = StdVec::new();
        let mut set = |p: &str| p == "\\tx-cmp-gen3.txt";
        let errs = resolve(&es, &mut set, &mut w).expect_err("conflict");
        assert!(errs.iter().any(|e| e.contains("\\tx-cmp-gen3.txt")));
    }

    // ---- Ampere/Ada + Turing Quadro feature override (default ON) -----

    #[test]
    fn quadro_key_defaults_on_and_fights_both_markers() {
        // Absent = None; the loader folds None to default ON (reverse gate).
        let r = resolve_ok("");
        assert_eq!(r.quadro, None);

        let r = resolve_ok("quadro\n");
        assert_eq!(r.quadro, Some(true));

        let r = resolve_ok("quadro = true\n");
        assert_eq!(r.quadro, Some(true));

        let r = resolve_ok("quadro = false\n");
        assert_eq!(r.quadro, Some(false));

        assert!(!resolve_err("quadro = maybe\n").is_empty());
        assert_eq!(
            markers_for("quadro"),
            &["\\tx-quadro.txt", "\\tx-no-quadro.txt"]
        );

        for marker in ["\\tx-quadro.txt", "\\tx-no-quadro.txt"] {
            let es = entries("quadro\n");
            let mut w = StdVec::new();
            let mut set = |p: &str| p == marker;
            let errs = resolve(&es, &mut set, &mut w).expect_err("conflict");
            assert!(errs.iter().any(|e| e.contains(marker)), "errs={errs:?}");
        }
    }

    #[test]
    fn ecc_key_modes_and_rejections() {
        assert_eq!(resolve_ok("").ecc, None);
        assert_eq!(resolve_ok("ecc = off\n").ecc, None);
        assert_eq!(resolve_ok("ecc = stock\n").ecc, None);
        assert_eq!(resolve_ok("ecc = sram\n").ecc, Some(EccMode::Sram));
        assert_eq!(resolve_ok("ecc = full\n").ecc, Some(EccMode::Full));
        for bad in ["ecc", "ecc =", "ecc = true", "ecc = bogus"] {
            assert!(!resolve_err(bad).is_empty(), "expected refusal for {bad:?}");
        }
        assert_eq!(markers_for("ecc"), &[] as &[&str]);
    }

    #[test]
    fn msix_key_default_off_and_rejections() {
        assert!(!resolve_ok("").msix);
        assert!(resolve_ok("msix\n").msix);
        assert!(resolve_ok("msix = true\n").msix);
        assert!(!resolve_ok("msix = false\n").msix);
        for bad in ["msix = on", "msix = maybe", "msix = 1"] {
            assert!(!resolve_err(bad).is_empty(), "expected refusal for {bad:?}");
        }
        assert_eq!(markers_for("msix"), &[] as &[&str]);
    }

    #[test]
    fn rebar_cap_key_sizes_and_rejections() {
        assert_eq!(resolve_ok("").rebar_cap, None);
        assert_eq!(resolve_ok("rebar_cap = off\n").rebar_cap, None);
        assert_eq!(resolve_ok("rebar_cap = false\n").rebar_cap, None);
        assert_eq!(resolve_ok("rebar_cap = 0\n").rebar_cap, None);
        assert_eq!(resolve_ok("rebar_cap = 16GB\n").rebar_cap, Some(8));
        assert_eq!(resolve_ok("rebar_cap = 32GB\n").rebar_cap, Some(9));
        assert_eq!(resolve_ok("rebar_cap = 64GB\n").rebar_cap, Some(10));
        assert_eq!(resolve_ok("rebar_cap = 256GB\n").rebar_cap, Some(12));
        assert_eq!(resolve_ok("rebar_cap = 2048GB\n").rebar_cap, Some(15));
        assert_eq!(resolve_ok("rebar_cap = 9\n").rebar_cap, Some(9));
        for bad in [
            "rebar_cap",
            "rebar_cap =",
            "rebar_cap = 64MB",
            "rebar_cap = 4096GB",
            "rebar_cap = 24GB",
            "rebar_cap = 16",
            "rebar_cap = bogus",
        ] {
            assert!(!resolve_err(bad).is_empty(), "expected refusal for {bad:?}");
        }
        assert_eq!(markers_for("rebar_cap"), &[] as &[&str]);
    }

    #[test]
    fn sriov_key_modes_and_rejections() {
        assert_eq!(resolve_ok("").sriov, None);
        assert_eq!(resolve_ok("sriov = off\n").sriov, None);
        assert_eq!(resolve_ok("sriov = false\n").sriov, None);
        assert_eq!(resolve_ok("sriov\n").sriov, Some(SriovMode::Unhide));
        assert_eq!(resolve_ok("sriov = true\n").sriov, Some(SriovMode::Unhide));
        assert_eq!(resolve_ok("sriov = on\n").sriov, Some(SriovMode::Unhide));
        assert_eq!(resolve_ok("sriov = 1\n").sriov, Some(SriovMode::Vfs(1)));
        assert_eq!(resolve_ok("sriov = 4\n").sriov, Some(SriovMode::Vfs(4)));
        assert_eq!(resolve_ok("sriov = 16\n").sriov, Some(SriovMode::Vfs(16)));
        for bad in ["sriov =", "sriov = 0", "sriov = 17", "sriov = -1", "sriov = bogus"] {
            assert!(!resolve_err(bad).is_empty(), "expected refusal for {bad:?}");
        }
        assert_eq!(markers_for("sriov"), &[] as &[&str]);
    }

    // ---- TPC unlock / lock-back keys ----------------------------------

    #[test]
    fn tpc_unlock_and_lock_keys_resolve_and_fight_markers() {
        let r = resolve_ok("");
        assert_eq!(r.tpc_unlock, None);
        assert_eq!(r.tpc_lock, None);
        assert_eq!(r.gpc_unlock, None);
        assert_eq!(r.ring_enum, None);

        // Bare key / empty value => safe all-off default.
        assert_eq!(resolve_ok("tpc_unlock\n").tpc_unlock.as_deref(), Some("all-off"));
        assert_eq!(resolve_ok("tpc_unlock =\n").tpc_unlock.as_deref(), Some("all-off"));
        assert_eq!(
            resolve_ok("tpc_unlock = all-off-def\n").tpc_unlock.as_deref(),
            Some("all-off-def")
        );
        assert_eq!(
            resolve_ok("tpc_unlock = GPC1.TPC4,GPC2.TPC0\n").tpc_unlock.as_deref(),
            Some("GPC1.TPC4,GPC2.TPC0")
        );
        assert_eq!(
            resolve_ok("tpc_lock = GPC1.TPC4\n").tpc_lock.as_deref(),
            Some("GPC1.TPC4")
        );
        assert!(!resolve_err("tpc_lock\n").is_empty());
        assert_eq!(
            resolve_ok("gpc_unlock = GPC0,GPC1\n").gpc_unlock.as_deref(),
            Some("GPC0,GPC1")
        );
        assert!(!resolve_err("gpc_unlock\n").is_empty());
        assert_eq!(
            resolve_ok("ring_enum = gpc3,start4\n").ring_enum.as_deref(),
            Some("gpc3,start4")
        );
        assert!(!resolve_err("ring_enum\n").is_empty());

        assert_eq!(markers_for("tpc_unlock"), &["\\tx-tpc-unlock.txt"]);
        assert_eq!(markers_for("tpc_lock"), &["\\tx-tpc-lock.txt"]);
        assert_eq!(markers_for("gpc_unlock"), &["\\tx-gpc-unlock.txt"]);
        assert_eq!(markers_for("ring_enum"), &["\\tx-ring-enum.txt"]);

        let mut w = StdVec::new();
        let mut set = |p: &str| p == "\\tx-tpc-unlock.txt";
        let errs = resolve(&entries("tpc_unlock = all-off\n"), &mut set, &mut w)
            .expect_err("conflict");
        assert!(errs.iter().any(|e| e.contains("\\tx-tpc-unlock.txt")));

        let mut w = StdVec::new();
        let mut set = |p: &str| p == "\\tx-tpc-lock.txt";
        let errs = resolve(&entries("tpc_lock = GPC0.TPC0\n"), &mut set, &mut w)
            .expect_err("conflict");
        assert!(errs.iter().any(|e| e.contains("\\tx-tpc-lock.txt")));

        let mut w = StdVec::new();
        let mut set = |p: &str| p == "\\tx-gpc-unlock.txt";
        let errs = resolve(&entries("gpc_unlock = GPC0\n"), &mut set, &mut w)
            .expect_err("conflict");
        assert!(errs.iter().any(|e| e.contains("\\tx-gpc-unlock.txt")));

        let mut w = StdVec::new();
        let mut set = |p: &str| p == "\\tx-ring-enum.txt";
        let errs = resolve(&entries("ring_enum = gpc3\n"), &mut set, &mut w)
            .expect_err("conflict");
        assert!(errs.iter().any(|e| e.contains("\\tx-ring-enum.txt")));
    }

    #[test]
    fn devid_swap_key_resolves_and_fights_marker() {
        let r = resolve_ok("");
        assert_eq!(r.devid_swap, None);
        assert_eq!(resolve_ok("devid_swap\n").devid_swap.as_deref(), Some("auto"));
        assert_eq!(resolve_ok("devid_swap =\n").devid_swap.as_deref(), Some("auto"));
        assert_eq!(
            resolve_ok("devid_swap = 0x1f07\n").devid_swap.as_deref(),
            Some("0x1f07")
        );
        assert_eq!(
            resolve_ok("devid_swap = 0x1f07/0x1f47\n").devid_swap.as_deref(),
            Some("0x1f07/0x1f47")
        );
        assert_eq!(markers_for("devid_swap"), &["\\tx-devid-swap.txt"]);

        let mut w = StdVec::new();
        let mut set = |p: &str| p == "\\tx-devid-swap.txt";
        let errs = resolve(&entries("devid_swap = 0x1f07\n"), &mut set, &mut w)
            .expect_err("conflict");
        assert!(errs.iter().any(|e| e.contains("\\tx-devid-swap.txt")));
    }

    #[test]
    fn acpi_wake_key_parsing() {
        assert_eq!(resolve_ok("").acpi_wake, AcpiWake::Off);
        assert_eq!(resolve_ok("acpi_wake = off").acpi_wake, AcpiWake::Off);
        assert_eq!(resolve_ok("acpi_wake = auto").acpi_wake, AcpiWake::Auto);
        assert!(!resolve_err("acpi_wake = on").is_empty());
        assert!(!resolve_err("acpi_wake =").is_empty());
        assert!(markers_for("acpi_wake").is_empty());
    }

    #[test]
    fn acpi_widen_key_parsing() {
        // Unspecified = full auto best-effort (zero writes on A4G-capable boards).
        assert_eq!(resolve_ok("").acpi_widen, AcpiWiden::Auto);
        assert_eq!(resolve_ok("").acpi_widen_map, AcpiWidenMap::Off);
        assert_eq!(
            resolve_ok("acpi_widen_map = direct").acpi_widen_map,
            AcpiWidenMap::Direct
        );
        assert_eq!(
            resolve_ok("acpi_widen_map = off").acpi_widen_map,
            AcpiWidenMap::Off
        );
        assert!(!resolve_err("acpi_widen_map = auto").is_empty());
        assert!(!resolve_err("acpi_widen_map =").is_empty());
        assert!(markers_for("acpi_widen_map").is_empty());
        assert_eq!(resolve_ok("acpi_widen = auto").acpi_widen, AcpiWiden::Auto);
        assert_eq!(resolve_ok("acpi_widen = AUTO").acpi_widen, AcpiWiden::Auto);
        assert_eq!(
            resolve_ok("acpi_widen = 0x2000000000/0x1000000000").acpi_widen,
            AcpiWiden::Manual { base: 0x20_0000_0000, len: 0x10_0000_0000 }
        );
        assert_eq!(
            resolve_ok("acpi_widen = 128GB/64GB").acpi_widen,
            AcpiWiden::Manual { base: 128u64 << 30, len: 64u64 << 30 }
        );
        assert_eq!(
            resolve_ok("acpi_widen = 128gb/64gb").acpi_widen,
            AcpiWiden::Manual { base: 128u64 << 30, len: 64u64 << 30 }
        );
        assert_eq!(
            resolve_ok("acpi_widen = 0x2000000000/64GB").acpi_widen,
            AcpiWiden::Manual { base: 0x20_0000_0000, len: 64u64 << 30 }
        );
        assert_eq!(
            resolve_ok("acpi_widen = 512MB/2GB").acpi_widen,
            AcpiWiden::Manual { base: 512u64 << 20, len: 2u64 << 30 }
        );
        assert_eq!(resolve_ok("acpi_widen = 0/0").acpi_widen, AcpiWiden::Off);
        for bad in [
            "acpi_widen",
            "acpi_widen = 0x2000000000",
            "acpi_widen = 2000000000/800000000",
            "acpi_widen = 0x0/0x1000",
            "acpi_widen = 128GB/0",
            "acpi_widen = 0GB/64GB",
            "acpi_widen = 1.5GB/2GB",
            "acpi_widen = 0xffffffffffffffff/0x10",
            "acpi_widen = junk/64GB",
            "acpi_widen = auto/64GB",
        ] {
            assert!(!resolve_err(bad).is_empty(), "must refuse {bad:?}");
        }
        // Duplicate key is refused (not in REPEATABLE_KEYS).
        let dup = parse(b"acpi_widen = 128GB/64GB
acpi_widen = 128GB/64GB
");
        assert!(matches!(dup, Err(ParseError::DuplicateKey { .. })));
        assert!(markers_for("acpi_widen").is_empty());
        // Works with other arms without conflict.
        let r = resolve_ok("rebar_realloc = best-effort
acpi_widen = 128GB/64GB
");
        assert_eq!(
            r.acpi_widen,
            AcpiWiden::Manual { base: 128u64 << 30, len: 64u64 << 30 }
        );
        assert_eq!(r.rebar_realloc, Some(RebarRealloc::BestEffort));
    }

}
