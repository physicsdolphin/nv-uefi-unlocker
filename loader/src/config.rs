//! `\tx.ini` consolidated stick configuration (issue #290): an OPTIONAL
//! aggregation layer over the marker-file arms. Marker files remain the
//! authority when no ini exists - every fielded stick behaves exactly as
//! before - and an arm set in BOTH places is a boot refusal (no silent
//! precedence). Parse/value errors refuse; unknown keys warn (the bench
//! knobs stay marker-file only on purpose). The grammar and the arm
//! schema live in the `txini` crate, host-tested; this module owns the
//! UEFI side: tri-state file read (absent vs present-but-broken stays
//! distinct - a damaged ini must not silently downgrade to defaults),
//! marker conflict probing, and the fallback accessors every call site
//! switches to.
//!
//! `init()` runs at the very top of `main`, before the logger exists:
//! several arms (log-commit, no-log, console mode, ultrafast) must be known
//! before `logging::init`. Nothing in here logs; refusals and warnings
//! are collected as strings and replayed by `log_diagnostics()` once the
//! logger is up. A refused config stops the boot BEFORE any GPU touch:
//! log, hand the machine back to the firmware boot manager.

use core::cell::UnsafeCell;
use log::info;
use txini::{LogCommit, Output, Resolved};
#[cfg(feature = "diag")]
use txini::{AgitateStage, RebarRoute, RebarSetting, Reconnect};
use uefi::proto::media::file::{File, FileAttribute, FileMode};
use uefi::{boot, cstr16, CStr16, CString16, Status};

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

const INI: &CStr16 = cstr16!(r"\tx.ini");

struct State {
    resolved: Option<Resolved>,
    refusals: Vec<String>,
    warnings: Vec<String>,
    present: bool,
}

// Safety: UEFI applications are single-threaded during boot services (the
// ASSET_CACHE pattern in tx.rs); the cell is written once by init() before
// any reader exists.
struct StateCell(UnsafeCell<Option<State>>);
unsafe impl Sync for StateCell {}
unsafe impl Send for StateCell {}

static STATE: StateCell = StateCell(UnsafeCell::new(None));

fn state() -> &'static Option<State> {
    unsafe { &*STATE.0.get() }
}

fn ini() -> Option<&'static Resolved> {
    state().as_ref().and_then(|s| s.resolved.as_ref())
}

// ---------------------------------------------------------------------------
// Tri-state ini read: Absent / Failed(why) / Content(bytes)
// ---------------------------------------------------------------------------

enum IniRead {
    Absent,
    Failed(String),
    Content(Vec<u8>),
}

fn read_ini() -> IniRead {
    let Ok(mut fs) = boot::get_image_file_system(boot::image_handle()) else {
        // No filesystem surface at all: every marker path is equally dead,
        // and the loader has its own no-stick story. Not an ini problem.
        return IniRead::Absent;
    };
    let Ok(mut dir) = fs.open_volume() else {
        return IniRead::Absent;
    };
    let file = match dir.open(INI, FileMode::Read, FileAttribute::empty()) {
        Ok(f) => f,
        Err(e) if e.status() == Status::NOT_FOUND => return IniRead::Absent,
        Err(e) => {
            return IniRead::Failed(format!("\\tx.ini open failed: {:?}", e.status()));
        }
    };
    let Some(mut file) = file.into_regular_file() else {
        return IniRead::Failed("\\tx.ini is a directory, not a file".to_string());
    };
    let mut out = Vec::new();
    let mut chunk = [0u8; 512];
    loop {
        match file.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                out.extend_from_slice(&chunk[..n]);
                if out.len() > txini::MAX_RAW_BYTES {
                    return IniRead::Failed(format!(
                        "\\tx.ini is over {} bytes - not a config file",
                        txini::MAX_RAW_BYTES
                    ));
                }
            }
            Err(e) => {
                return IniRead::Failed(format!("\\tx.ini read failed: {:?}", e.status()));
            }
        }
    }
    IniRead::Content(out)
}

/// Open-only presence probe (same shape as `tx::probe_file`, kept here so
/// this module stays ungated like its callers in read-only builds — the
/// D#297 chain-phase ablation knobs in main/chainload use it too).
pub(crate) fn probe(path: &str) -> bool {
    let Ok(path_c) = CString16::try_from(path) else {
        return false;
    };
    let Ok(mut fs) = boot::get_image_file_system(boot::image_handle()) else {
        return false;
    };
    let Ok(mut dir) = fs.open_volume() else {
        return false;
    };
    dir.open(&path_c, FileMode::Read, FileAttribute::empty())
        .is_ok()
}

/// Marker content read for the legacy fallback paths (same reader semantics
/// as the pre-ini call sites: `chainload::boot_volume_read`).
fn read_marker(path: &str) -> Option<Vec<u8>> {
    let Ok(p) = CString16::try_from(path) else {
        return None;
    };
    crate::chainload::boot_volume_read(&p)
}

/// Public read-only marker bytes for marker files whose optional key=value
/// content matters (e.g. `	x-tpc-probe.txt` `sm=18`). `None` means the file
/// could not be read (absent or filesystem error).
#[cfg(feature = "diag")]
pub(crate) fn marker_bytes(path: &str) -> Option<Vec<u8>> {
    read_marker(path)
}

// ---------------------------------------------------------------------------
// init + diagnostics
// ---------------------------------------------------------------------------

/// Parse `\tx.ini` and conflict-check it against the marker files. Must be
/// the first config call of the boot; silent by design (pre-logger).
pub fn init() {
    let (resolved, mut refusals, warnings, present) = match read_ini() {
        IniRead::Absent => (None, Vec::new(), Vec::new(), false),
        IniRead::Failed(why) => (None, alloc::vec![why], Vec::new(), true),
        IniRead::Content(raw) => match txini::parse(&raw) {
            Err(e) => (None, alloc::vec![e.message()], Vec::new(), true),
            Ok(entries) => {
                let mut warnings = Vec::new();
                match txini::resolve(&entries, &mut |p| probe(p), &mut warnings) {
                    Ok(r) => (Some(r), Vec::new(), warnings, true),
                    Err(errs) => (None, errs, warnings, true),
                }
            }
        },
    };
    // marker-vs-marker ambiguity (outside the ini conflict machinery): the
    // two WPR geometry arms are mutually exclusive - small is the Turing
    // default override, big is the escape hatch; both on one stick is a
    // config error, not a precedence question.
    if probe(FlagArm::SmallWpr.marker()) && probe(FlagArm::BigWpr.marker()) {
        refusals.push(format!(
            "\\tx-small-wpr.txt and \\tx-big-wpr.txt both present - the WPR geometry arms are mutually exclusive; remove one of the two"
        ));
    }
    // Same marker-vs-marker rule for the combined ReBAR arm: the default
    // rebar+tx arm pair and the explicit rebar-only control marker are
    // mutually exclusive; both present is a config error.
    if probe("\\tx-rebar-then-tx.txt") && probe("\\tx-rebar-only.txt") {
        refusals.push(String::from(
            "\\tx-rebar-then-tx.txt and \\tx-rebar-only.txt both present - the combined rebar+tx arm and the rebar-only control arm are mutually exclusive; remove one of the two",
        ));
    }
    // Quadro override (default ON since rc6, reverse gating): the legacy
    // explicit-on marker and the opt-out marker are contradictory; both on
    // one stick is a config error, not a precedence question.
    if probe("\\tx-quadro.txt") && probe("\\tx-no-quadro.txt") {
        refusals.push(String::from(
            "\\tx-quadro.txt and \\tx-no-quadro.txt both present - the Quadro override arm is both enabled and disabled; remove one of the two",
        ));
    }
    // Safety: single-threaded boot services; init runs before all readers.
    unsafe {
        *STATE.0.get() = Some(State {
            resolved,
            refusals,
            warnings,
            present,
        });
    }
}

pub fn refused() -> bool {
    state().as_ref().is_some_and(|s| !s.refusals.is_empty())
}

/// Replay the collected ini lines through the logger. Call after
/// `logging::init`; the refused branch of `main` force-enables the console
/// mirror first so a refusal can never be silenced by no-console.
pub fn log_diagnostics() {
    let Some(s) = state().as_ref() else { return };
    if s.present && s.resolved.is_some() {
        info!(
            "INI: \\tx.ini present and honored; marker files remain valid for every arm not set here (docs/tx-ini.md)"
        );
    }
    for w in &s.warnings {
        info!("INI-WARNING: {w}");
    }
    for r in &s.refusals {
        info!("INI-REFUSED: {r}");
    }
}

// ---------------------------------------------------------------------------
// Family accessors (ini value, else the preserved marker ladder)
// ---------------------------------------------------------------------------

/// Log-commit ladder: 2 = create-commit, 1 = commit-once-per-N-lines,
/// 0 = default. Marker ladder order preserved.
pub fn log_commit() -> u8 {
    if let Some(c) = ini().and_then(|r| r.log_commit) {
        return match c {
            LogCommit::Full => 2,
            LogCommit::Lines => 1,
            LogCommit::Off => 0,
        };
    }
    if probe("\\tx-log-commit.txt") {
        2
    } else if probe("\\tx-log-commit-lines.txt") {
        1
    } else {
        0
    }
}

pub fn ultrafast() -> bool {
    ini().is_some_and(|r| r.output == Some(Output::Ultrafast)) || probe("\\tx-ultrafast.txt")
}

/// Quiet console profile: explicit quiet, ultrafast (which folds quiet),
/// or the marker.
pub fn quiet() -> bool {
    ini().is_some_and(|r| matches!(r.output, Some(Output::Quiet) | Some(Output::Ultrafast)))
        || probe("\\tx-quiet.txt")
        || ultrafast()
}

/// Console mirror policy (issue #360): `console = on|auto|off` in tx.ini,
/// legacy `no_console` folded into `Resolved::console` by txini, or the
/// legacy `\tx-no-console.txt` marker (`off`). Default is `Auto` (mirror on,
/// slow-GOP auto-mute armed). Marker-vs-ini combinations are refused by
/// `txini::resolve` before this is consulted.
pub fn console_mode() -> crate::console_auto_core::ConsoleMode {
    use crate::console_auto_core::ConsoleMode;
    if let Some(m) = ini().and_then(|r| r.console) {
        return match m {
            txini::ConsoleMode::On => ConsoleMode::On,
            txini::ConsoleMode::Auto => ConsoleMode::Auto,
            txini::ConsoleMode::Off => ConsoleMode::Off,
        };
    }
    if probe("\\tx-no-console.txt") {
        return ConsoleMode::Off;
    }
    ConsoleMode::Auto
}

/// Slow-GOP auto-mute threshold in ms/line (`console_auto_ms`, ini-only,
/// range 20..=5000 enforced by txini); default 100 ms.
pub fn console_auto_ms() -> u64 {
    ini()
        .and_then(|r| r.console_auto_ms)
        .unwrap_or(crate::console_auto_core::DEFAULT_THRESHOLD_MS)
}

/// Reconnect family, reduced to the one question the sites ask: skip the
/// native-GOP rebuild (dark handoff - bootmgfw self-establishes its
/// console) or run it. Precedence: explicit ini value, then the
/// tx-no-reconnect marker, then the default ON for every boot (rebar arms
/// now default to bright handoff too; `reconnect = off` opts out globally,
/// and on the rebar-only arm `rebar_gop = false` opts out too). The legacy recursive-reconnect path and
/// its marker trio were retired 2026-11-25 - see the removal note in
/// tx_detach.rs.
#[cfg(feature = "diag")]
pub fn reconnect_off() -> bool {
    if let Some(v) = ini().and_then(|r| r.reconnect) {
        return v == Reconnect::Off;
    }
    probe("\\tx-no-reconnect.txt")
}

/// True when the ReBAR setting will write a pair (explicit pair or the
/// per-card `auto` resolution). Read/scan probes are not pair arms. Stage C
/// auto uses the same predicate to decide whether any selected NVIDIA GPU
/// actually needs the widened root-bus `_CRS` window.
#[cfg(feature = "diag")]
pub(crate) fn rebar_pair_armed(setting: Option<RebarSetting>) -> bool {
    match setting {
        Some(RebarSetting::Auto) => true,
        Some(RebarSetting::Pair { select, advertise }) => select != 0 || advertise != 0,
        _ => false,
    }
}

/// `rebar_then_tx` tri-state: explicit ini/marker wins, else ON for an
/// active ReBAR pair/auto arm (the combined rebar+tx default) and OFF for
/// read/scan probes. Bare marker/key = true; `rebar_then_tx = false` or
/// the explicit rebar-only control marker `\tx-rebar-only.txt` opts out
/// back to the rebar-only flow (same ReBAR pair/Stage B/GOP path, then
/// handoff - no unlock transaction; the control arm for TX).
#[cfg(feature = "diag")]
pub fn rebar_then_tx(setting: Option<RebarSetting>) -> bool {
    if let Some(v) = ini().and_then(|r| r.rebar_then_tx) {
        return v;
    }
    if probe("\\tx-rebar-only.txt") {
        return false;
    }
    if probe("\\tx-rebar-then-tx.txt") {
        return true;
    }
    rebar_pair_armed(setting)
}

/// `rebar_gop` tri-state: controls the rebar-only bright handoff after the
/// pair readback (explicit ini/marker wins, else ON for an active ReBAR
/// pair/auto arm and OFF for read/scan probes). In the combined default
/// `rebar_then_tx` flow the intermediate rebuild is skipped - the ReBAR
/// arm's target-GOP observation is seeded into the transaction claim and
/// the TX tail rebuild follows `reconnect` (default ON) instead.
/// `reconnect = off` / `\tx-no-reconnect.txt` suppresses the native-GOP
/// rebuild globally, so it wins over a rebar_gop request too.
#[cfg(feature = "diag")]
pub fn rebar_gop(setting: Option<RebarSetting>) -> bool {
    if reconnect_off() {
        return false;
    }
    if let Some(v) = ini().and_then(|r| r.rebar_gop) {
        return v;
    }
    if probe("\\tx-rebar-gop.txt") {
        return true;
    }
    rebar_pair_armed(setting)
}

// ---------------------------------------------------------------------------
// Early-exit arms - deliberately NOT a merged `mode` family: in the marker
// world they are independent booleans and combinations (dry-run +
// exit-fw) are legal field shapes, so collapsing them would change
// behavior (see the txini module docs).
// ---------------------------------------------------------------------------

#[cfg(feature = "diag")]
pub fn dry_run() -> bool {
    ini().is_some_and(|r| r.dry_run) || probe("\\tx-dry-run.txt")
}

#[cfg(feature = "diag")]
pub fn agitate_only() -> bool {
    ini().is_some_and(|r| r.agitate_only) || probe("\\tx-agitate-only.txt")
}

/// The agitate ablation level: `Some` = the agitate control runs with
/// this surgery-element stage (ini-only; the ladder is a diag-profile
/// instrument, so it deliberately has no marker twin). `None` = key not
/// set - the loader then falls back to the plain `agitate_only` arm.
#[cfg(feature = "diag")]
pub fn agitate_stage() -> Option<AgitateStage> {
    ini().and_then(|r| r.agitate_stage)
}

#[cfg(feature = "diag")]
pub fn fwsec_only() -> bool {
    ini().is_some_and(|r| r.fwsec_only) || probe("\\tx-fwsec-only.txt")
}

pub fn exit_fw() -> bool {
    ini().is_some_and(|r| r.exit_fw) || probe("\\tx-exit-fw.txt")
}

// ---------------------------------------------------------------------------
// Boolean arms (ini flag, else marker presence)
// ---------------------------------------------------------------------------

/// Several variants are constructed only by diag/tx-gated call sites, so a
/// read-only build sees them as dead - same treatment as keywait.rs:408.
#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum FlagArm {
    NoLog,
    PreserveLog,
    Relock,
    ForceContinue,
    Preload,
    EbsWatch,
    EbsSelftest,
    HostProbe,
    GopNoReorder,
    GopNoMirror,
    RebarForce,
    NoAssetCache,
    SmallWpr,
    BigWpr,
    CmpGen3,
}

impl FlagArm {
    fn marker(self) -> &'static str {
        match self {
            Self::NoLog => "\\tx-no-log.txt",
            Self::PreserveLog => "\\tx-preserve-log.txt",
            Self::Relock => "\\tx-relock.txt",
            Self::ForceContinue => "\\tx-force-continue.txt",
            Self::Preload => "\\tx-preload.txt",
            Self::EbsWatch => "\\tx-ebs-watch.txt",
            Self::EbsSelftest => "\\tx-ebs-selftest.txt",
            Self::HostProbe => "\\tx-host-probe.txt",
            Self::GopNoReorder => "\\tx-gop-no-reorder.txt",
            Self::GopNoMirror => "\\tx-gop-no-mirror.txt",
            Self::RebarForce => "\\tx-rebar-force.txt",
            Self::NoAssetCache => "\\tx-no-asset-cache.txt",
            Self::SmallWpr => "\\tx-small-wpr.txt",
            Self::BigWpr => "\\tx-big-wpr.txt",
            Self::CmpGen3 => "\\tx-cmp-gen3.txt",
        }
    }

    fn from_ini(self, r: &Resolved) -> bool {
        match self {
            Self::NoLog => r.no_log,
            Self::PreserveLog => r.preserve_log,
            Self::Relock => r.relock,
            Self::ForceContinue => r.force_continue,
            Self::Preload => r.preload,
            Self::EbsWatch => r.ebs_watch,
            Self::EbsSelftest => r.ebs_selftest,
            Self::HostProbe => r.host_probe,
            Self::GopNoReorder => r.gop_no_reorder,
            Self::GopNoMirror => r.gop_no_mirror,
            Self::RebarForce => r.rebar_force,
            Self::NoAssetCache => r.no_asset_cache,
            // the wpr ini key fights BOTH markers (txini::markers_for), so
            // from_ini here can never contradict a marker on the stick.
            Self::SmallWpr => matches!(r.wpr, Some(txini::Wpr::Small)),
            Self::BigWpr => matches!(r.wpr, Some(txini::Wpr::Big)),
            Self::CmpGen3 => r.cmp_gen3,
        }
    }
}

/// Boolean arm: ini flag or marker presence. An explicit `key = false`
/// plus its marker is already a refused boot (conflict check), so the
/// fall-through probe can never contradict an ini value.
pub fn flag(arm: FlagArm) -> bool {
    ini().is_some_and(|r| arm.from_ini(r)) || probe(arm.marker())
}

/// Opt-in CMP mining-card volatile fuse-shadow Gen3 stage (`cmp_gen3` /
/// `\tx-cmp-gen3.txt`). Default OFF; the identity gate admits CMP 40HX
/// (`1f0b`) and CMP 50HX (`1e09`) on the shared TU10x six-write payload/host
/// path and CMP 30HX (`2189`) via the standard TU11x four-gate flow. Any
/// other card is refused with zero writes even when armed.
#[cfg(feature = "diag")]
pub fn cmp_gen3() -> bool {
    flag(FlagArm::CmpGen3)
}

/// Volatile Quadro hardware-graphics override (Ampere/Ada `0x823808` behind
/// `FEAT_OVR_PLM`; Turing `0x409654` behind `FEAT_PLM`). Default ON since rc6
/// (reverse gating: the previous opt-in grading is inverted). `quadro = false`
/// in tx.ini or the `\tx-no-quadro.txt` marker opts out; the legacy
/// `\tx-quadro.txt` marker remains an explicit-on alias. An ini key and
/// either marker together, or both markers together, are refused at init.
/// The standard TU11x (GTX 16 / CMP 30HX) flow skips the override because it
/// does not open FEAT_PLM and has no fuse-shadow-row equivalent.
#[cfg(feature = "tx")]
pub fn quadro() -> bool {
    if let Some(v) = ini().and_then(|r| r.quadro) {
        return v;
    }
    !probe("\\tx-no-quadro.txt")
}

/// Stage B reallocation policy (`rebar_realloc = shift-only|best-effort|best-effort-with-reclaim|auto`,
/// ini-only by design): `auto` runs the `best-effort` InPlace -> Move ->
/// Expand ladder and, when that has no legal placement, escalates to the
/// read-only `best-effort-with-reclaim` sibling-shrink re-plan; `shift-only`
/// is the legacy/manual InPlace/Move-only mode (never selected by auto). No
/// marker-file fast path.
#[cfg(feature = "diag")]
pub fn rebar_realloc() -> Option<txini::RebarRealloc> {
    ini().and_then(|r| r.rebar_realloc)
}

/// Opt-in Ampere/Ada POST-FLR ECC override (`ecc = sram|full`, ini-only).
#[cfg(feature = "tx")]
pub fn ecc() -> Option<txini::EccMode> {
    ini().and_then(|r| r.ecc)
}

/// Opt-in POST-FLR PCIe MSI-X capability unhide (`msix = true|false`, ini-only).
#[cfg(feature = "tx")]
pub fn msix() -> bool {
    ini().is_some_and(|r| r.msix)
}

/// Opt-in POST-FLR ReBAR capability ceiling expansion (`rebar_cap = 128MB..2TB|1..15`, ini-only).
#[cfg(feature = "tx")]
pub fn rebar_cap() -> Option<u32> {
    ini().and_then(|r| r.rebar_cap)
}

/// Opt-in POST-FLR PCIe SR-IOV unhide and optional VF count (`sriov = true|1..16`, ini-only).
#[cfg(feature = "tx")]
pub fn sriov() -> Option<txini::SriovMode> {
    ini().and_then(|r| r.sriov)
}

/// Operator-asserted Stage B ceiling pool (`rebar_place_at =
/// <base>/<len>`; each side `0x` hex bytes or `<n>GB`/`<n>MB`, ini-only):
/// the host-decode window the expansion
/// may grow into, pinned from field-proven evidence
/// (default `ssdiag` PLATFORM-* output) because the EFI-readable root-bridge
/// descriptors are allocations, not capacity (Z170-A 289 MiB lesson).
/// Setting it implies `best-effort` Stage B. Asserting a window the
/// hardware does not decode places BAR1 into a black hole.
#[cfg(feature = "diag")]
fn gpu_bdf(g: &crate::pci::FoundGpu) -> txini::PciBdf {
    txini::PciBdf {
        seg: u16::try_from(g.seg).unwrap_or(u16::MAX),
        bus: u8::try_from(g.bus).unwrap_or(u8::MAX),
        dev: u8::try_from(g.dev).unwrap_or(u8::MAX),
        fun: u8::try_from(g.fun).unwrap_or(u8::MAX),
    }
}

#[cfg(feature = "diag")]
pub fn rebar_place_at_for(g: &crate::pci::FoundGpu) -> Option<(u64, u64)> {
    ini().and_then(|r| r.rebar_place_at_for(gpu_bdf(g)))
}

/// Stage C research arm (`acpi_widen = <base>/<len> | auto | 0/0`, ini-only,
/// tx builds): the ACPI in-RAM `_CRS` widening window requested by the
/// operator, `auto` for the runtime-selected free slot sized from each
/// active ReBAR target's actual aperture demand (usable FB -> ReBAR rung
/// for `rebar = auto`; explicit pair aperture otherwise) plus sibling-
/// relocation headroom, or `0/0` to disable. Absent defaults to `auto`
/// (full auto best-effort: zero writes without an active ReBAR arm, on
/// A4G-capable platforms, or on any failed validation layer). The widening
/// arm still validates every selected NVIDIA target's identity, CPU
/// routing, page-table mapping, MTRR caching and occupancy before any
/// write (zero-write refusal on any doubt).
#[cfg(feature = "tx")]
pub fn acpi_widen() -> txini::AcpiWiden {
    ini().map(|r| r.acpi_widen).unwrap_or_default()
}

/// Stage C page-table mapping policy (`acpi_widen_map = off|direct`, ini-only,
/// tx builds): default `Off` keeps the fail-closed page-table check.
#[cfg(feature = "tx")]
pub fn acpi_widen_map() -> txini::AcpiWidenMap {
    ini().map(|r| r.acpi_widen_map).unwrap_or_default()
}

/// Experimental ACPI S3 wake recovery opt-in (`acpi_wake = off|auto`,
/// ini-only, tx builds): default `Off` installs no wake table.
#[cfg(feature = "tx")]
pub fn acpi_wake() -> txini::AcpiWake {
    ini().map(|r| r.acpi_wake).unwrap_or_default()
}

/// The effective WPR-geometry decision, folded with the family: small-WPR
/// is the TURING DEFAULT since attempt7/8 (2026-11-30 - the Cyridd CPU-RM
/// placement recipe, docs/turing-cpu-rm-gsp-off-2026-11-30.md; attempt8
/// accepted it in-system under the legacy stack, attempt7's GSP-ON run was
/// handoff-only - 2026-12-02 correction; the first in-system small-WPR x GSP
/// test was rejected, docs/evidence/tu106-six-plm-m3-1202/); GA10x/AD10x keep
/// the driver-exact big heap. Explicit arms: `\tx-small-wpr.txt` / `wpr = small`
/// force small on ANY family; `\tx-big-wpr.txt` / `wpr = big` restore the
/// big heap on Turing. Both explicit arms set = refused boot (ambiguous).
#[cfg(feature = "diag")]
pub fn small_wpr_effective(turing: bool) -> bool {
    if flag(FlagArm::BigWpr) {
        return false;
    }
    if flag(FlagArm::SmallWpr) {
        return true;
    }
    turing
}

// ---------------------------------------------------------------------------
// Content arms (ini value(s) as content bytes, else the legacy marker read)
// ---------------------------------------------------------------------------

/// FbGb is constructed only by diag-gated sites (select_bdf has its own
/// bespoke accessors keeping the read_asset/boot_volume_read reader split,
/// so it is not a variant here at all; sec_base went back to marker-only).
#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum ContentArm {
    ChainTarget,
    ChainTargetDisk,
    PromSha256,
    FbGb,
    IgnoreKey,
    InputReset,
    AcpiPatch,
}

impl ContentArm {
    fn marker(self) -> &'static str {
        match self {
            Self::ChainTarget => "\\chain-target.txt",
            Self::ChainTargetDisk => "\\chain-target-disk.txt",
            Self::PromSha256 => "\\tx-prom-sha256.txt",
            Self::FbGb => "\\tu10x-fb-gb.txt",
            Self::IgnoreKey => "\\tx-ignore-key.txt",
            Self::InputReset => "\\input-reset.txt",
            Self::AcpiPatch => "\\tx-acpi-patch.txt",
        }
    }

    fn from_ini(self, r: &Resolved) -> Option<Vec<u8>> {
        // List arms join their lines with '\n' so the per-line site parsers
        // (usbreset::parse, keywait ignore-key loader) stay untouched.
        let joined = |l: &Vec<String>| l.join("\n").into_bytes();
        match self {
            Self::ChainTarget => r.chain_target.clone().map(String::into_bytes),
            Self::ChainTargetDisk => r.chain_target_disk.clone().map(String::into_bytes),
            Self::PromSha256 => r.prom_sha256.clone().map(String::into_bytes),
            Self::FbGb => r.fb_gb.map(|g| g.to_string().into_bytes()),
            Self::IgnoreKey => (!r.ignore_key.is_empty()).then(|| joined(&r.ignore_key)),
            Self::InputReset => (!r.input_reset.is_empty()).then(|| joined(&r.input_reset)),
            // Marker-only like sec_base: the descriptor is a multi-line
            // pin file, not a reasonable ini value.
            Self::AcpiPatch => None,
        }
    }
}

pub fn content(arm: ContentArm) -> Option<Vec<u8>> {
    if let Some(b) = ini().and_then(|r| arm.from_ini(r)) {
        return Some(b);
    }
    read_marker(arm.marker())
}

/// Tri-state TPC config source: `Ok(Some(bytes))` from tx.ini or a readable
/// legacy marker, `Ok(None)` when neither is configured, `Err(())` when a
/// marker exists but cannot be read (the caller refuses the card, zero
/// writes). The ini-vs-marker conflict is already enforced by txini::resolve.
#[cfg(feature = "diag")]
fn tpc_config_source(ini_value: Option<&String>, marker_path: &str) -> Result<Option<Vec<u8>>, ()> {
    if let Some(v) = ini_value {
        return Ok(Some(v.as_bytes().to_vec()));
    }
    if probe(marker_path) {
        return match read_marker(marker_path) {
            Some(b) => Ok(Some(b)),
            None => Err(()),
        };
    }
    Ok(None)
}

#[cfg(feature = "diag")]
pub(crate) fn tpc_unlock_bytes() -> Result<Option<Vec<u8>>, ()> {
    tpc_config_source(
        ini().and_then(|r| r.tpc_unlock.as_ref()),
        "\\tx-tpc-unlock.txt",
    )
}

#[cfg(feature = "diag")]
pub(crate) fn tpc_lock_bytes() -> Result<Option<Vec<u8>>, ()> {
    tpc_config_source(
        ini().and_then(|r| r.tpc_lock.as_ref()),
        "\\tx-tpc-lock.txt",
    )
}

#[cfg(feature = "diag")]
pub(crate) fn gpc_unlock_bytes() -> Result<Option<Vec<u8>>, ()> {
    tpc_config_source(
        ini().and_then(|r| r.gpc_unlock.as_ref()),
        "\\tx-gpc-unlock.txt",
    )
}

#[cfg(feature = "diag")]
pub(crate) fn ring_enum_bytes() -> Result<Option<Vec<u8>>, ()> {
    tpc_config_source(
        ini().and_then(|r| r.ring_enum.as_ref()),
        "\\tx-ring-enum.txt",
    )
}

/// Opt-in volatile PCI Device ID swap (`devid_swap` in tx.ini or
/// `\tx-devid-swap.txt`). Returns the raw bytes; `devid_core::parse_config`
/// validates the syntax before any GPU interaction.
#[cfg(feature = "diag")]
pub(crate) fn devid_swap_bytes() -> Result<Option<Vec<u8>>, ()> {
    tpc_config_source(
        ini().and_then(|r| r.devid_swap.as_ref()),
        "\\tx-devid-swap.txt",
    )
}

/// tx.ini `acpi_patch` tier gate (`scan` = read-only tier, `patch` =
/// pinned-descriptor write tier, `all` = descriptor-free all-target
/// write tier, `d3`/`gc6` = single-path ablation tiers). The key GATES
/// the `\tx-acpi-patch.txt` descriptor file instead of replacing it, so
/// the tier-vs-file-mode fold happens at the arm site
/// (acpi_patch::run_if_descriptor), not here.
pub fn acpi_patch_tier() -> Option<crate::acpi_patch_core::ArmMode> {
    ini().and_then(|r| {
        r.acpi_patch.map(|t| match t {
            txini::AcpiTier::Scan => crate::acpi_patch_core::ArmMode::Scan,
            txini::AcpiTier::Patch => crate::acpi_patch_core::ArmMode::Patch,
            txini::AcpiTier::All => crate::acpi_patch_core::ArmMode::All,
            txini::AcpiTier::D3 => crate::acpi_patch_core::ArmMode::D3,
            txini::AcpiTier::Gc6 => crate::acpi_patch_core::ArmMode::Gc6,
        })
    })
}

/// Descriptor-free (`all`/`d3`/`gc6`) patch strategy and optional
/// developer-pinned caller list. Absent key = `FullNop` (whole-method
/// Return(0)+NoOp) with no list; `arm_seg` with no list selects automatic
/// call-graph ambient-caller edge patching; `guard` selects the L2 public
/// body gate plus static explicit-path private-helper allowlist.
#[cfg(feature = "tx")]
pub fn acpi_patch_method() -> (crate::acpi_auto_core::PatchMethod, Vec<String>) {
    ini()
        .map(|r| {
            let method = match r.acpi_patch_method {
                txini::AcpiPatchMethod::FullNop => crate::acpi_auto_core::PatchMethod::FullNop,
                txini::AcpiPatchMethod::ArmSeg => crate::acpi_auto_core::PatchMethod::ArmSeg,
                txini::AcpiPatchMethod::Guard => crate::acpi_auto_core::PatchMethod::Guard,
            };
            (method, r.arm_seg.clone())
        })
        .unwrap_or((crate::acpi_auto_core::PatchMethod::FullNop, Vec::new()))
}

/// `tx-native-gop.txt` names a volume file; the ini key carries that name
/// as a string value. Fallback reader is the cached `read_boot_file` the
/// site used (diag-gated module, diag-gated accessor).
#[cfg(feature = "diag")]
pub fn native_gop_name() -> Option<Vec<u8>> {
    ini()
        .and_then(|r| r.native_gop.clone().map(String::into_bytes))
        .or_else(|| crate::tx::read_boot_file("\\tx-native-gop.txt"))
}

/// `tx-gop-hide.txt` is a hide-list (one BDF or VID:DID per line).
#[cfg(feature = "diag")]
pub fn gop_hide_list() -> Option<Vec<u8>> {
    if let Some(b) = ini().and_then(|r| {
        (!r.gop_hide.is_empty()).then(|| r.gop_hide.join("\n").into_bytes())
    }) {
        return Some(b);
    }
    crate::tx::read_boot_file("\\tx-gop-hide.txt")
}

/// TX-side BDF pin keeps its three-state reader semantics (issue #106:
/// present-but-broken must refuse, not fall through to "no pin").
#[cfg(feature = "diag")]
pub fn select_bdf_tx() -> Result<Option<Vec<u8>>, ()> {
    if let Some(b) = ini().and_then(|r| r.select_bdf.clone().map(String::into_bytes)) {
        return Ok(Some(b));
    }
    crate::tx::read_asset("\\tx-select-bdf.txt")
}

/// SAMPLE-side BDF pin (read-only phase, two-state reader by design).
pub fn select_bdf_sample() -> Option<Vec<u8>> {
    if let Some(b) = ini().and_then(|r| r.select_bdf.clone().map(String::into_bytes)) {
        return Some(b);
    }
    read_marker("\\tx-select-bdf.txt")
}

// ---------------------------------------------------------------------------
// Typed arms
// ---------------------------------------------------------------------------

/// Armed mode: `Some(secs)` = auto-run countdown. Ini strictness (0..=30
/// refused outside) lives in txini; the marker path keeps its lenient
/// clamp semantics untouched.
pub fn armed() -> Option<u64> {
    if let Some(secs) = ini().and_then(|r| r.i_know) {
        return Some(secs);
    }
    read_marker("\\i_know_what_i_am_doing.txt")
        .map(|c| crate::chainload::parse_armed_seconds(&c))
}

pub fn flush_lines() -> Option<u64> {
    if let Some(n) = ini().and_then(|r| r.flush_lines) {
        return Some(n);
    }
    read_marker("\\tx-flush-lines.txt")
        .map(|c| crate::chainload::parse_flush_lines(&c))
}

/// One legacy marker token (`<select>/<advertise>`), still decimal-only
/// for backward compatibility with the fielded `\tx-rebar.txt` format.
/// `0/0` returns `Ok(None)` (skip that side/whole arm).
#[cfg(feature = "diag")]
fn parse_rebar_marker_pair(text: &str) -> Result<Option<(u32, u32)>, String> {
    let text = text.trim();
    let mut parts = text.split('/');
    let left = parts.next().ok_or_else(|| String::from("missing select side"))?.trim();
    let right = parts.next().ok_or_else(|| String::from("missing advertise side"))?.trim();
    if parts.next().is_some() {
        return Err(String::from("too many '/' fields"));
    }
    if left.is_empty() || right.is_empty() {
        return Err(String::from("empty select or advertise field"));
    }
    if !left.bytes().all(|b| b.is_ascii_digit()) || !right.bytes().all(|b| b.is_ascii_digit()) {
        return Err(String::from("select/advertise fields must be decimal digits"));
    }
    let select: u32 = left
        .parse()
        .map_err(|_| String::from("select side is not a decimal integer"))?;
    let advertise: u32 = right
        .parse()
        .map_err(|_| String::from("advertise side is not a decimal integer"))?;
    if select > 19 {
        return Err(String::from("select size_idx out of range (0..=19)"));
    }
    if advertise > 15 {
        return Err(String::from("advertise field out of range (0..=15)"));
    }
    if select == 0 && advertise == 0 {
        return Ok(None);
    }
    Ok(Some((select, advertise)))
}

/// Parsed legacy `\tx-rebar.txt`: optional default pair for unlisted GPUs
/// plus per-BDF entries (`bb:dd.f=select/advertise` or
/// `dddd:bb:dd.f=select/advertise`). Entries are separated by commas
/// and/or line breaks; a bare pair in the file is the default (same rule
/// as tx.ini). `0/0` as sole content skips the arm; per-BDF `0/0` is an
/// explicit skip override.
#[cfg(feature = "diag")]
struct MarkerRebar {
    default: Option<(u32, u32)>,
    entries: Vec<txini::RebarBdfEntry>,
}

#[cfg(feature = "diag")]
impl MarkerRebar {
    fn resolve(&self, bdf: txini::PciBdf) -> Option<RebarSetting> {
        if let Some(e) = self.entries.iter().find(|e| e.bdf == bdf) {
            return e.pair.map(|(select, advertise)| RebarSetting::Pair {
                select,
                advertise,
            });
        }
        self.default.map(|(select, advertise)| RebarSetting::Pair {
            select,
            advertise,
        })
    }
}

/// Strict legacy `\tx-rebar.txt` parser. Supports the original single
/// decimal `<select>/<advertise>` form plus the multi-GPU map form
/// (`bdf=pair` entries, optional unqualified default). Malformed or
/// out-of-range input is an error so the caller logs loudly and skips
/// with zero writes.
#[cfg(feature = "diag")]
fn parse_rebar_marker(raw: &[u8]) -> Result<Option<MarkerRebar>, String> {
    let text = core::str::from_utf8(raw).map_err(|_| String::from("not UTF-8/ASCII text"))?;
    let mut default: Option<(u32, u32)> = None;
    let mut default_seen = false;
    let mut entries: Vec<txini::RebarBdfEntry> = Vec::new();
    let mut any_token = false;
    for line in text.split(|c| c == '\r' || c == '\n') {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        for raw_tok in line.split(',') {
            let tok = raw_tok.trim();
            if tok.is_empty() {
                return Err(String::from("empty entry (stray ',')"));
            }
            any_token = true;
            if let Some((bdf_s, val_s)) = tok.split_once('=') {
                let bdf = txini::PciBdf::parse(bdf_s.trim())?;
                let pair = parse_rebar_marker_pair(val_s.trim())?;
                if entries.iter().any(|e| e.bdf == bdf) {
                    return Err(format!(
                        "BDF {:04x}:{:02x}:{:02x}.{} listed twice",
                        bdf.seg, bdf.bus, bdf.dev, bdf.fun
                    ));
                }
                entries.push(txini::RebarBdfEntry { bdf, pair });
            } else {
                if default_seen {
                    return Err(String::from(
                        "default pair given more than once (one unqualified '<select>/<advertise>' is allowed as the default for unlisted GPUs)",
                    ));
                }
                default_seen = true;
                default = parse_rebar_marker_pair(tok)?;
            }
        }
    }
    if !any_token {
        return Err(String::from("empty file"));
    }
    if entries.is_empty() && default.is_none() {
        // Sole 0/0: existing marker spelling for "skip the whole arm".
        return Ok(None);
    }
    Ok(Some(MarkerRebar { default, entries }))
}

#[cfg(feature = "diag")]
fn rebar_setting_desc(v: Option<RebarSetting>) -> String {
    match v {
        Some(RebarSetting::Read) => String::from("read"),
        Some(RebarSetting::Scan) => String::from("scan"),
        Some(RebarSetting::Auto) => String::from("auto"),
        Some(RebarSetting::Pair { select, advertise }) => {
            format!("select {select}/advertise {advertise}")
        }
        None => String::from("no rebar arm (unlisted BDF or 0/0)"),
    }
}

/// ReBAR selector resolved per PCI function: read-probe / field-scan /
/// `<select>/<advertise>` pair, ini-only `auto` (resolved per card by the
/// loader from its strict usable-FB probe), or a multi-GPU map
/// (`bdf=target/advertise` entries with an optional unqualified default
/// in both `\tx.ini` and the legacy `\tx-rebar.txt`). Map matching uses
/// only the enumerated PCI BDF, never the TX unlock generation table: a
/// card without a TX asset family can still be a ReBAR target. A match
/// with `0/0`, or an unlisted card when no default is configured, returns
/// `None` for that card. Malformed/out-of-range marker input logs loudly
/// and skips with zero writes.
#[cfg(feature = "diag")]
pub fn rebar_for(g: &crate::pci::FoundGpu) -> Option<RebarSetting> {
    let bdf = gpu_bdf(g);
    let seg = bdf.seg;
    let bus = bdf.bus;
    let dev = bdf.dev;
    let fun = bdf.fun;
    if let Some(r) = ini() {
        if r.rebar.is_some() || !r.rebar_bdf.is_empty() {
            let v = r.rebar_for(bdf);
            if !r.rebar_bdf.is_empty() {
                info!(
                    "REBAR-MAP: \tx.ini {:04x}:{:02x}:{:02x}.{} -> {}",
                    seg, bus, dev, fun, rebar_setting_desc(v)
                );
            }
            return v;
        }
    }
    if probe("\\tx-rebar-read.txt") {
        return Some(RebarSetting::Read);
    }
    if probe("\\tx-rebar-scan.txt") {
        return Some(RebarSetting::Scan);
    }
    if probe("\\tx-rebar.txt") {
        let raw = match read_marker("\\tx-rebar.txt") {
            Some(r) => r,
            None => {
                info!(
                    "REBAR-MARKER: REFUSED - \\tx-rebar.txt is present but unreadable; \
                     zero rebar writes"
                );
                return None;
            }
        };
        match parse_rebar_marker(&raw) {
            Ok(Some(m)) => {
                let v = m.resolve(bdf);
                if !m.entries.is_empty() {
                    info!(
                        "REBAR-MAP: \tx-rebar.txt {:04x}:{:02x}:{:02x}.{} -> {}",
                        seg, bus, dev, fun, rebar_setting_desc(v)
                    );
                }
                return v;
            }
            Ok(None) => {
                info!(
                    "REBAR-MARKER: \tx-rebar.txt = 0/0 - whole rebar arm skipped (zero rebar \
                     writes)"
                );
                return None;
            }
            Err(why) => {
                info!(
                    "REBAR-MARKER: REFUSED - \tx-rebar.txt is malformed ({why}); expected \
                     '<select>/<advertise>' or per-GPU '<bdf>=<select>/<advertise>' entries \
                     (select 0..=19, advertise 0..=15, 0/0 skips); zero rebar writes"
                );
                return None;
            }
        }
    }
    None
}

#[cfg(all(test, feature = "diag"))]
mod rebar_marker_tests {
    use super::{parse_rebar_marker, MarkerRebar, RebarSetting};
    use txini::PciBdf;

    fn scalar(raw: &[u8]) -> Option<(u32, u32)> {
        parse_rebar_marker(raw)
            .expect("parse")
            .and_then(|m: MarkerRebar| m.default)
    }

    #[test]
    fn strict_marker_parse() {
        assert_eq!(scalar(b"11/9"), Some((11, 9)));
        assert_eq!(scalar(b" 11 / 9\r\n"), Some((11, 9)));
        assert_eq!(scalar(b"0/9"), Some((0, 9)));
        assert_eq!(scalar(b"11/0"), Some((11, 0)));
        assert_eq!(scalar(b"0/0"), None);
        assert!(parse_rebar_marker(b"0/0").unwrap().is_none());
        assert!(parse_rebar_marker(b"").is_err());
        assert!(parse_rebar_marker(b"11").is_err());
        assert!(parse_rebar_marker(b"11/").is_err());
        assert!(parse_rebar_marker(b"/9").is_err());
        assert!(parse_rebar_marker(b"11/9/1").is_err());
        assert!(parse_rebar_marker(b"20/9").is_err());
        assert!(parse_rebar_marker(b"11/16").is_err());
        assert!(parse_rebar_marker(b"a/b").is_err());
        assert!(parse_rebar_marker(b"2GB/32GB").is_err());
        assert!(parse_rebar_marker(b"+11/9").is_err());
        assert!(parse_rebar_marker(b"11/+9").is_err());
    }

    #[test]
    fn marker_bdf_map_and_default() {
        let m = parse_rebar_marker(
            b"13/7\n0000:02:00.0=15/9\n03:00.0=0/0\n",
        )
        .unwrap()
        .unwrap();
        assert_eq!(m.default, Some((13, 7)));
        assert_eq!(m.entries.len(), 2);
        let b2 = PciBdf::parse("0000:02:00.0").unwrap();
        assert_eq!(
            m.resolve(b2),
            Some(RebarSetting::Pair { select: 15, advertise: 9 })
        );
        let b3 = PciBdf::parse("03:00.0").unwrap();
        assert_eq!(m.resolve(b3), None);
        let b4 = PciBdf::parse("04:00.0").unwrap();
        assert_eq!(
            m.resolve(b4),
            Some(RebarSetting::Pair { select: 13, advertise: 7 })
        );

        // Comma-separated map with no default (unlisted cards get no arm).
        let m = parse_rebar_marker(b"01:00.0=13/7, 02:00.0=15/9").unwrap().unwrap();
        assert_eq!(m.default, None);
        assert_eq!(
            m.resolve(PciBdf::parse("01:00.0").unwrap()),
            Some(RebarSetting::Pair { select: 13, advertise: 7 })
        );
        assert_eq!(m.resolve(PciBdf::parse("03:00.0").unwrap()), None);
        // Legacy marker keeps the decimal-only contract.
        assert!(parse_rebar_marker(b"01:00.0=2GB/32GB").is_err());
        assert!(parse_rebar_marker(b"01:00.0=13/7, 01:00.0=15/9").is_err());
        assert!(parse_rebar_marker(b"13/7\n15/9").is_err());
        assert!(parse_rebar_marker(b"01:00.0=13/7,").is_err());
        assert!(parse_rebar_marker(b"bad=13/7").is_err());
    }
}

/// Requested ReBAR activation route (`rebar_route` ini key; default
/// `xve_pair`, legacy marker `\tx-rebar-ecam.txt` selects `ecam`). `auto` is
/// resolved per card/family by the caller before any SBR/claim decision.
#[cfg(feature = "diag")]
pub fn rebar_route() -> RebarRoute {
    if let Some(route) = ini().and_then(|r| r.rebar_route) {
        return route;
    }
    if probe("\\tx-rebar-ecam.txt") {
        RebarRoute::Ecam
    } else {
        // Default: the XVE ReBAR pair (0x88610 advertise + 0x88bc0 select).
        RebarRoute::XvePair
    }
}
