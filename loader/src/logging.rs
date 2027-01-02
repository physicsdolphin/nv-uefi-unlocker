//! Dual logger: console + `\loader.log` on the boot volume (USB).
//!
//! The UEFI Shell's `> file` redirection proved unreliable on the target
//! firmware (empty capture), so we own the file ourselves. This also
//! pre-implements M1's "write samples to USB FAT" requirement.
//!
//! Constitution note: the log file lives on OUR boot volume and is the only
//! thing this app ever writes; the ESP stays untouched.

use alloc::format;
use core::cell::UnsafeCell;
use core::sync::atomic::AtomicBool;
use log::{Level, Log};
use uefi::boot;
use uefi::proto::media::file::{
    Directory, File, FileAttribute, FileHandle, FileInfo, FileMode, RegularFile,
};
use uefi::runtime::Time;
use uefi::{cstr16, system, CStr16, CString16};

use crate::console_auto_core::{
    mirror_enabled, should_mirror, ConsoleAuto, ConsoleMode, WINDOW_LINES,
};

pub const LOG_PATH: &CStr16 = cstr16!(r"\loader.log");

/// Close-and-reopen every marker line, Flush() on the count cadence.
///
/// Why not Flush() for the markers: `FatIFileAccess` deliberately skips the
/// cache flush on the success path and `FatFlush` is the only path that
/// writes the directory entry (size included). Firmware that treats Flush
/// as a no-op therefore leaves a 0-byte file no matter how often it is
/// called - measured on both 8-series boards of #122/#170: >40 lines,
/// `DETACH` markers among them (marker lines are flushed), file still 0
/// bytes, while the graceful read-only round on the same stick wrote 13 KB
/// at Close. `EFI_FILE_PROTOCOL.Close` is defined to release the handle and
/// the EDK2 FAT driver flushes the dirent on the way out, so marker lines
/// now write -> close -> reopen(ReadWrite, seek END). A hang after the
/// marker then leaves a readable file instead of an empty one.
///
/// Cost: one open + seek + close per marker (~50 markers/run, the same
/// 0.3-0.5 s envelope the old flush budget assumed). The count cadence
/// stays a plain Flush() - it is cheap and now only a nicety.
///
/// 2026-10-27 background (why markers exist at all): FAT only commits
/// size/dirent on Flush, so the markers are what survives a
/// hang or mid-call reset - exactly what the 2026-10-27 Z790 diagnosis
/// needed (the log ended at "POST-FLR: verified"). A Flush per line is
/// visible on slow USB media (the TU106 run of 2026-10-28 spent noticeable
/// seconds on ~415 flushed lines); the 2026-11-01 TU106 run measured four
/// ~1.2 s stalls all aligned to flush events (USB flash GC shape), so the
/// count cadence is a knob: `\tx-flush-lines.txt` on the stick root sets it
/// (0 = marker lines only). Raising it trades forensics resolution for
/// fewer flush stalls - the marker lines below always flush regardless.
///
/// Boundary coverage (P1-6, nv_unlock_win 0.2.14 discipline): every
/// transaction verdict/phase line flushes via the markers below, so a
/// mid-call reset always leaves the last boundary on the stick. Mapping:
/// claim verdicts -> "claim:", FWSEC ignition return -> "FWSEC:" (colon
/// form only - FWSEC-TU*/FWSEC-TRACE diagnostics stay on the count
/// cadence), booter START/staging -> "BOOTER:", selectors -> "SELECTOR",
/// FLR -> "FLR" + "POST-", StartImage -> "CHAIN" + the finish() close.
/// Deliberately NOT added: FWSEC-TU/FWSEC-TRACE/BOOTER-AUDIT/
/// TX-ASSET-DIAG/SCRUB progress streams (issue #38 budget: per-line flush
/// ~5-10 ms on USB BOT; the marker set adds <=~50 flushed lines =
/// ~0.3-0.5 s worst case - the real-machine ablation round must confirm
/// no new 1.25 s BOT stalls appear, else revert).
const FLUSH_EVERY_LINES_DEFAULT: usize = 16;
static FLUSH_EVERY_LINES: core::sync::atomic::AtomicUsize =
    core::sync::atomic::AtomicUsize::new(FLUSH_EVERY_LINES_DEFAULT);

/// Set the count-based flush cadence (caller clamps; 0 disables
/// count-based flushes, marker lines still flush). Default 16.
pub fn set_flush_every_lines(n: usize) {
    FLUSH_EVERY_LINES.store(n, core::sync::atomic::Ordering::Relaxed);
}

/// Close-based commit ladder (#122 diag6). The diag3-5 builds always did
/// `Close` (create-commit and per-marker commit); v2.1.9 and diag2 never
/// did. On the Z97 board every diag4/5 run died inside the window that
/// opens with the create-commit and never left a single log line, while
/// the old builds sedimented 157-239 lines per run - so the ladder is now
/// a stick switch and the OLD behaviour is the default:
///
///   0 (default)            write + cadence Flush, one long-lived handle
///                          (v2.1.9/diag2 semantics - the sedimentation
///                          baseline)
///   1 (`tx-log-commit-lines`)  + Close/reopen on marker lines
///   2 (`tx-log-commit`)        + the create-commit as well (diag3-5)
///
/// The dirent is then only committed on Close, so with 0/1 the "0 bytes
/// with a stale dirent" shape comes back - the cluster carve is the reader.
static LOG_COMMIT: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

pub fn set_log_commit(level: usize) {
    LOG_COMMIT.store(level.min(2), core::sync::atomic::Ordering::Relaxed);
}

pub fn log_commit() -> usize {
    LOG_COMMIT.load(core::sync::atomic::Ordering::Relaxed)
}

const FLUSH_MARKERS: &[&str] = &[
    "PHASE", "RESULT", "POST-", "FINAL", "RECONNECT", "DETACH", "CHAIN",
    "SELECTOR", "HANDOFF", "WATCHDOG", "AUTH-SCAN end",
    "claim:", "FLR", "BOOTER:", "FWSEC:",
    // Issue #128 run 11: a freeze inside the native-GOP recovery block
    // left the log blind at the 16-line cadence - run 10's post-block
    // lines only reached the stick because the graceful path ran on to
    // FINAL (marker flush + close). The whole recovery sequence is ~25
    // lines, so per-line flush costs ~0.1-0.25 s worst case on USB BOT
    // and turns any future hang into a between-two-lines answer.
    "NATIVE-GOP", "VGA-RESTORE",
    // Issue #122 (2026-11-05): the reporter's self-built TX binaries hang
    // with a created-but-0-byte log and a screen that never lights up, in
    // the thin strip between the file existing and the first marker line.
    // These entries make the strip itself readable: "log file" is line 1,
    // the version banner line 2, BOOT/DIAG/EARLY cover the probes behind
    // them, and PREP/CONFIRM cover the armed countdown where the first
    // TX-only runtime work (enumeration/GOP probe/sample/asset reads)
    // actually runs.
    "log file", "nv-uefi-unlocker", "BOOT", "DIAG", "EARLY", "PREP", "CONFIRM",
    // Issue #170 diag5: the recovered v2.1.10 logs end at "TX: layout ok",
    // but "layout ok" and the next log call are adjacent statements - the
    // evidence pipeline stopped, not necessarily the execution. "TX:" and
    // "layout" commit every segment boundary and the FWSEC-section step
    // lines (all "FWSEC:"-prefixed) so the ignition stretch is line-resolved.
    "TX:", "layout",
    // #276 dead-slot diagnostics: PORT-DIAG is the per-bridge discriminator
    // (D-state / Link Disable / Link Active / current secondary bus) and
    // SLOT-REVIVE is the marker-gated revival ladder - both must survive a
    // mid-run freeze with their evidence on the stick.
    "PORT-DIAG", "SLOT-REVIVE", "GPU-SBR",
    // #360 slow-console auto-mute: the durable record of why the console
    // mirror went dark must reach the stick even on a default-cadence run
    // (it is written directly at the trigger, this list is defense-in-depth
    // for any marker-based path).
    "CONSOLE-AUTO",
    // #687: ReBAR Stage B hung on a default-cadence run and stopped at the
    // 16-line boundary right on "REBAR-PLACE: planning demand ...", leaving
    // subsequent AUTO-ladder / RECLAIM / expand / dance / rollback lines
    // unflushed (while ULTRAFAST_FLUSH_MARKERS already flushed REBAR-PLACE
    // verdicts). Stage B emits ~15-25 lines per run, well within #128's budget.
    "REBAR-PLACE:",
];

/// Ultrafast speed profile (`\tx-ultrafast.txt`): marker flushes are the
/// per-line USB BOT cost driver (~0.1-0.25 s each, worse when flash GC
/// kicks), and the shared marker set matches ~70-80 lines per run. The
/// verified-machine profile flushes only on transaction anchors - phase
/// boundaries, the FWSEC ignition result, the booter halt, the verdicts
/// and the chain handoff. Trade: a hang between anchors leaves the log
/// blind since the last anchor; that is the documented ultrafast bargain
/// (multi-round-verified machines only).
/// ACPI patch/dump markers shared by the normal file-flush profile, the
/// ultrafast file-flush profile and the quiet console whitelist. One table
/// so the three profiles cannot drift; mirrored in sim/src/log_gate.rs.
const ACPI_MARKERS: &[&str] = &[
    "ACPI-PATCH: REFUSED", "ACPI-PATCH: INI-REFUSED",
    "ACPI-PATCH: descriptor REFUSED", "ACPI-PATCH: FAIL", "ACPI-PATCH: WRITE arm",
    "ACPI-PATCH: PASS", "ACPI-PATCH: FINAL", "ACPI-PATCH: WARNING",
    "ACPI-AUTO: REFUSED", "ACPI-AUTO: FAIL", "ACPI-AUTO: tier armed",
    "ACPI-AUTO: PASS", "ACPI-AUTO: FINAL", "ACPI-AUTO: WARNING",
    "ACPI-SCAN: READ-ONLY tier armed", "ACPI-SCAN: WARNING",
    "ACPI-SCAN: hash summary", "ACPI-SCAN: report written",
    "ACPI-SCAN: report write FAILED", "ACPI-DUMP: done", "ACPI-DUMP: no RSDP",
    "ACPI-DUMP: RSDP signature mismatch", "ACPI-DUMP: FACP has no DSDT",
    "ACPI-WAKE:",
];

const ULTRAFAST_FLUSH_MARKERS: &[&str] = &[
    "log file", "PHASE", "BEGIN", "WPR2 UP", "halted", "FLR",
    "SELECTOR RESULT", "FINAL", "HANDOFF-OUT", "CHAIN-PRE",
    // ReBAR / ACPI-patch feature verdicts: keyed lines survive a hang with
    // the ultrafast anchor-only flush; per-step detail is skipped in
    // ultrafast at the call sites instead of flooding the log.
    "REBAR-AUTO", "REBAR: REFUSED", "REBAR: FORCE", "REBAR: Stage B",
    "REBAR: pair failed", "REBAR: BEGIN", "REBAR: FINAL", "REBAR: claimed",
    "REBAR: SBR complete", "REBAR: warm-entry gate",
    "REBAR-DEFERRED", "POST-REBAR",
    "REBAR-ECAM: BEGIN", "REBAR-ECAM: FINAL", "REBAR-ECAM: REFUSED",
    "REBAR-ECAM: FORCE", "REBAR-ECAM: CRITICAL",
    "REBAR-SCAN: SBR complete", "REBAR-PLACE: REFUSED", "REBAR-PLACE: FAILED",
    "REBAR-PLACE: CRITICAL", "REBAR-PLACE: rollback verified",
    "REBAR-PLACE: placed", "REBAR-PLACE: RECLAIM",
    // #360 slow-console auto-mute durable record (see FLUSH_MARKERS).
    "CONSOLE-AUTO",
];

/// Console whitelist for quiet mode (issue #38): with `\tx-quiet.txt` on
/// the stick root, only lines carrying one of these substrings are mirrored
/// to the screen; every line still goes to the file first. Deliberately
/// tighter than FLUSH_MARKERS - the file keeps its full evidence cadence,
/// the screen only keeps operator-facing verdicts (on an iGPU GOP that
/// renders ~1 line/s the full mirror cost minutes per run; the TU106 stick
/// logged 415+ flushed lines). Textually mirrored in sim/src/log_gate.rs
/// for shape tests.
const CONSOLE_QUIET_MARKERS: &[&str] = &[
    "nv-uefi-unlocker", "TX BUILD", // version + build-class banner
    "PROMPT", "CONFIRM", // interaction
    "PHASE", "SELECTOR", "HANDOFF", // stage boundaries
    "RESULT", "FINAL", "TX:", "CHAIN", "QUIET", // verdicts
    "INPUT-SETTLE", // phantom-key suppression notice (stuck-key class)
    "KEYS:", // \tx-ignore-key.txt load result (phantom-key ignore list)
    "SLOT-REVIVE", // #276 revival ladder: operator-facing lever/verdict lines
    "GPU-SBR", // bench experiment: pre-transaction forced SBR with BAR restore
    // ReBAR / ACPI-patch: keep operator-facing resolution/verdict/refusal
    // lines on the quiet console; per-step detail stays file-only.
    "REBAR-AUTO", "REBAR: REFUSED", "REBAR: FORCE", "REBAR: Stage B",
    "REBAR: pair failed", "REBAR: BEGIN", "REBAR: FINAL", "REBAR: claimed",
    "REBAR: SBR complete", "REBAR: warm-entry gate",
    "REBAR-DEFERRED", "POST-REBAR",
    "REBAR-ECAM: BEGIN", "REBAR-ECAM: FINAL", "REBAR-ECAM: REFUSED",
    "REBAR-ECAM: FORCE", "REBAR-ECAM: CRITICAL",
    "REBAR-SCAN: SBR complete", "REBAR-PLACE: REFUSED", "REBAR-PLACE: FAILED",
    "REBAR-PLACE: CRITICAL", "REBAR-PLACE: rollback verified",
    "REBAR-PLACE: placed", "REBAR-PLACE: RECLAIM",
];

/// Hard-stop / refusal / critical markers: these must never be hidden by
/// quiet or ultrafast, and they always flush. Mirrored in sim/src/log_gate.rs.
const HARD_STOP_MARKERS: &[&str] = &[
    "CRITICAL", "REFUSED", "FAILED", "FAIL ", "TX-FAIL", "IDENTITY",
    "MISMATCH", "claim failed", "SBR left", "halting", "no GOP child",
];

/// Pure hard-stop matcher; mirrored in sim/src/log_gate.rs.
fn hard_stop_visible(line: &str) -> bool {
    HARD_STOP_MARKERS.iter().any(|m| line.contains(m))
}

/// Pure matcher for [`CONSOLE_QUIET_MARKERS`]; the sim mirror
/// (sim/src/log_gate.rs) must stay textually identical. Hard-stop lines
/// are always visible regardless of the quiet whitelist.
fn acpi_marker(line: &str) -> bool {
    ACPI_MARKERS.iter().any(|m| line.contains(m))
}

fn console_visible(line: &str) -> bool {
    hard_stop_visible(line)
        || acpi_marker(line)
        || CONSOLE_QUIET_MARKERS.iter().any(|m| line.contains(m))
}

/// Quiet only takes effect while the file log is alive: when the file
/// could not be opened the console is the only record and must stay
/// complete. Pure decision, mirrored in sim/src/log_gate.rs.
fn quiet_effective(request: bool, file_open: bool) -> bool {
    request && file_open
}

/// Notice printed when the file log dies mid-run (the console becomes the
/// only record; quiet is cleared). Not a mirrored log line - never timed.
fn console_notice(notice: &str) {
    if let Ok(s) = CString16::try_from(notice) {
        system::with_stdout(|out| {
            let _ = out.output_string_lossy(&s);
        });
    }
}

/// Durable CONSOLE-AUTO record line (issue #360). Carries the
/// `CONSOLE-AUTO:` marker so it flushes via the marker lists; callers write
/// it straight to the file handle so no log macro re-enters `log()`.
fn console_auto_note(median_ms: u64, threshold_ms: u64) -> alloc::string::String {
    let body = format!(
        "CONSOLE-AUTO: slow console detected - median {median_ms} ms/line over {WINDOW_LINES} mirrored console lines (threshold {threshold_ms} ms); console mirror disabled for the rest of this run (same effect as console = off); \\loader.log continues on disk"
    );
    match crate::timing::ms_since_entry() {
        Some(ms) => format!(
            "[{ms:>7}ms] {:5}: loader::logging: {body}\r\n",
            Level::Info
        ),
        None => format!("[{:5}] loader::logging: {body}\r\n", Level::Info),
    }
}

struct DualLogger {
    file: UnsafeCell<Option<RegularFile>>,
    // set after a failed open so we log the reason exactly once
    file_error_reported: UnsafeCell<bool>,
    lines: UnsafeCell<usize>,
    // issue #38: skip the console mirror for non-verdict lines
    quiet: UnsafeCell<bool>,
    // #122/#170 diag: stop mirroring while the console stack is torn down
    console_enabled: UnsafeCell<bool>,
    // \tx-no-log.txt: no \loader.log this boot - console is the only output
    log_disabled: UnsafeCell<bool>,
    // #360 console mirror policy: on / auto / off (tx.ini `console`,
    // legacy `no_console`, legacy \tx-no-console.txt marker). Default auto.
    console_mode: UnsafeCell<ConsoleMode>,
    // #360 slow-console sliding-window detector (pure core logic)
    console_auto: UnsafeCell<ConsoleAuto>,
    // #360 latched CONSOLE-AUTO mute: once set, never cleared and never
    // undone by unmute_console (the console is not probed again).
    auto_muted: UnsafeCell<bool>,
    // #360 trigger observed while muting was deferred for the interactive
    // confirm prompt (median ms/line); applied by allow_console_auto_mute.
    auto_pending: UnsafeCell<Option<u64>>,
    // #360 whether a trigger may mute now: true from early main for armed
    // boots, only after Confirm::Proceed for interactive boots.
    auto_mute_allowed: UnsafeCell<bool>,
}

static LOGGER: DualLogger = DualLogger {
    file: UnsafeCell::new(None),
    file_error_reported: UnsafeCell::new(false),
    lines: UnsafeCell::new(0),
    quiet: UnsafeCell::new(false),
    console_enabled: UnsafeCell::new(true),
    log_disabled: UnsafeCell::new(false),
    console_mode: UnsafeCell::new(ConsoleMode::Auto),
    console_auto: UnsafeCell::new(ConsoleAuto::new()),
    auto_muted: UnsafeCell::new(false),
    auto_pending: UnsafeCell::new(None),
    auto_mute_allowed: UnsafeCell::new(false),
};

// Safety: UEFI applications are single-threaded during boot services.
unsafe impl Sync for DualLogger {}
unsafe impl Send for DualLogger {}

impl DualLogger {
    /// Write a durable line straight to `\loader.log` and commit it:
    /// write + Flush, plus the marker close/reopen dirent commit when
    /// `log_commit >= 1`. Used for the CONSOLE-AUTO record so no log macro
    /// re-enters `log()`. Returns false when the handle is absent or the
    /// write/flush/reopen failed (caller marks the file lost).
    unsafe fn write_durable_note(&self, note: &str) -> bool {
        let Some(f) = (*self.file.get()).as_mut() else {
            return false;
        };
        if f.write(note.as_bytes()).is_err() {
            return false;
        }
        if f.flush().is_err() {
            return false;
        }
        *self.lines.get() += 1;
        if log_commit() >= 1 {
            let _ = (*self.file.get()).take();
            match reopen_log() {
                Some(f) => *self.file.get() = Some(f),
                None => {
                    *self.file.get() = None;
                    return false;
                }
            }
        }
        true
    }
}

impl Log for DualLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= Level::Info
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        // Stage timing (issue #38): a calibrated stamp per line separates
        // slow-GOP echo cost from real transaction waits in the record.
        let line = match crate::timing::ms_since_entry() {
            Some(ms) => format!(
                "[{ms:>7}ms] {:5}: {}\r\n",
                record.level(),
                format_args!("{}: {}", record.target(), record.args())
            ),
            None => format!(
                "[{:5}] {}: {}\r\n",
                record.level(),
                record.target(),
                record.args()
            ),
        };

        // File mirror FIRST, then console: a dangling console chain is
        // itself a suspected crash site, so the stick must already hold the
        // line before it is mirrored. Durability policy: see the marker
        // comment above (close+reopen on markers, Flush on the cadence).
        // Safety: single-threaded boot services; pointer use is confined here.
        let mut file_lost = false;
        unsafe {
            let n = *self.lines.get() + 1;
            *self.lines.get() = n;
            let fe = FLUSH_EVERY_LINES.load(core::sync::atomic::Ordering::Relaxed);
            let count_flush = fe > 0 && n % fe == 0;
            // Marker lines always Flush (v2.1.9 semantics at every level);
            // the Close half of the durability path is the diag6 knob.
            let marker = hard_stop_visible(&line)
                || acpi_marker(&line)
                || if crate::ultrafast() {
                    ULTRAFAST_FLUSH_MARKERS.iter().any(|m| line.contains(m))
                } else {
                    FLUSH_MARKERS.iter().any(|m| line.contains(m))
                };
            let flush = count_flush || marker;
            let durable = marker && log_commit() >= 1;
            if (*self.file.get()).is_some() {
                let mut ok;
                {
                    let f = (*self.file.get()).as_mut().unwrap();
                    ok = f.write(line.as_bytes()).is_ok();
                    if ok && flush {
                        ok = f.flush().is_ok();
                    }
                }
                if ok && durable {
                    // Close (drops the handle: that is what commits the
                    // dirent on firmware where Flush is a no-op), then
                    // reopen at EOF so logging continues.
                    let _ = (*self.file.get()).take();
                    match reopen_log() {
                        Some(f) => *self.file.get() = Some(f),
                        None => {
                            *self.file.get() = None;
                            ok = false;
                        }
                    }
                }
                if !ok {
                    // Media pulled / reopen refused: console keeps the run
                    // diagnosable, the file log stops here. Quiet must not
                    // stay latched with no file record behind it.
                    *self.file.get() = None;
                    *self.quiet.get() = false;
                    file_lost = true;
                }
            }
        }

        // Console mirror. Quiet mode (issue #38) keeps verdict-class lines
        // only; the console-detached gate (#170 diag) suppresses the mirror
        // entirely between detach and reconnect; console mode (#360) gates
        // on/auto/off and the latched CONSOLE-AUTO mute. The file mirror
        // ran first.
        let quiet = unsafe { *self.quiet.get() };
        let console_enabled = unsafe { *self.console_enabled.get() };
        let mode = unsafe { *self.console_mode.get() };
        let auto_muted = unsafe { *self.auto_muted.get() };
        let detach_muted = !console_enabled;
        if file_lost && mirror_enabled(mode, detach_muted, auto_muted) {
            console_notice(
                "LOG: file log lost during run - quiet cleared; console now carries the complete record\r\n",
            );
        }
        let mut console_ms: Option<u64> = None;
        if should_mirror(mode, detach_muted, auto_muted, quiet, console_visible(&line)) {
            if let Ok(s) = CString16::try_from(line.as_str()) {
                // Issue #360: time ONLY the console mirror call. File
                // write/flush, formatting and quiet-suppressed lines are
                // not samples; an uncalibrated rdtsc clock yields None and
                // disables detection.
                let t0 = crate::timing::sample();
                system::with_stdout(|out| {
                    let _ = out.output_string_lossy(&s);
                });
                console_ms = crate::timing::elapsed_ms(t0);
            }
        }
        // Issue #360 slow-console auto detection: only actually-mirrored
        // lines while the file log is healthy are fed to the 16-sample
        // window. Mode Off never mirrors; On skips detection entirely; Auto
        // latches the trigger once the median exceeds the threshold. The
        // durable record is written straight to the file handle (no log
        // macro -> no reentrant log), then the console is muted for the
        // rest of the run (never re-enabled).
        if mode == ConsoleMode::Auto && !auto_muted && !file_lost {
            if let Some(ms) = console_ms {
                let file_ok = unsafe { (*self.file.get()).is_some() };
                if file_ok {
                    let triggered = unsafe { (*self.console_auto.get()).record(ms) };
                    if let Some(median) = triggered {
                        let threshold = unsafe { (*self.console_auto.get()).threshold_ms() };
                        let mute_allowed = unsafe { *self.auto_mute_allowed.get() };
                        if mute_allowed {
                            let note = console_auto_note(median, threshold);
                            // Safety: single-threaded boot services.
                            let ok = unsafe { self.write_durable_note(&note) };
                            if ok {
                                unsafe { *self.auto_muted.get() = true; }
                            } else {
                                unsafe {
                                    *self.file.get() = None;
                                    *self.quiet.get() = false;
                                }
                                if mirror_enabled(mode, detach_muted, false) {
                                    console_notice(
                                        "LOG: file log lost during run - quiet cleared; console now carries the complete record\r\n",
                                    );
                                }
                            }
                        } else {
                            // Interactive boot: the confirm prompt must stay
                            // visible. Hold the trigger; main calls
                            // allow_console_auto_mute() after Proceed.
                            unsafe { *self.auto_pending.get() = Some(median); }
                        }
                    }
                }
            }
        }
    }

    fn flush(&self) {}
}

/// Install the dual logger and open a fresh `\loader.log` on the boot volume.
/// Replaces `uefi::helpers::init()` (which only installs uefi's own
/// console-only logger; allocator and panic handler need no init call).
pub fn init(version: &str) {
    // \tx-no-log.txt: skip the file entirely - console becomes the only
    // output, which also structurally refuses quiet (see quiet_effective).
    let (file, preserve_note) = if log_disabled() {
        (None, None)
    } else {
        open_fresh_log()
    };
    if file.is_none() {
        *unsafe { &mut *LOGGER.file_error_reported.get() } = true;
    }
    // Safety: called once, before any logging.
    unsafe {
        *LOGGER.file.get() = file;
    }
    log::set_logger(&LOGGER).unwrap();
    log::set_max_level(log::LevelFilter::Info);

    if log_disabled() {
        log::info!("LOG: \\tx-no-log.txt present - no file logging this boot (console only; hang forensics are ON THE OPERATOR)");
    } else if file_open() {
        log::info!("log file {} opened on boot volume", LOG_PATH);
    } else {
        log::info!("log file unavailable (console-only); open failed");
    }
    if let Some(note) = preserve_note {
        log::info!("{note}");
    }
    log::info!("nv-uefi-unlocker v{version} (tx builds carry the gated transaction; readonly = console output only)");
    let mode = unsafe { *LOGGER.console_mode.get() };
    match mode {
        ConsoleMode::Off => log::info!(
            "CONSOLE: console = off (tx.ini console = off or legacy \\tx-no-console.txt) - console mirror off from boot (fully silent run; combine with the armed marker)"
        ),
        ConsoleMode::On => log::info!(
            "CONSOLE: console = on - console mirror always on (slow-GOP auto detection disabled)"
        ),
        ConsoleMode::Auto => {
            let threshold = unsafe { (*LOGGER.console_auto.get()).threshold_ms() };
            log::info!(
                "CONSOLE: console = auto - slow-GOP auto detection armed (median > {threshold} ms/line over {WINDOW_LINES} mirrored console lines switches the mirror off; file log continues)"
            );
            if !file_open() {
                log::info!(
                    "CONSOLE: console = auto detection disabled - no file log (console is the only record)"
                );
            }
        }
    }
}

/// Close the log file (flush) before chain-loading. Idempotent.
/// Call right before handing control away; later lines go to console only.
pub fn finish() {
    // Safety: single-threaded; take() drops (close = flush per spec).
    let taken = unsafe { (*LOGGER.file.get()).take() };
    drop(taken);
}

/// Console-suppression gate (issue #38): `\tx-quiet.txt` opts the run into
/// verdict-lines-only console output. The file always records everything;
/// quiet only gates the mirror. Refused while the log file is closed - the
/// console is then the only record and must stay complete. Returns whether
/// quiet took effect.
pub fn set_quiet(quiet: bool) -> bool {
    let effective = quiet_effective(quiet, file_open());
    // Safety: single-threaded boot services; pointer use confined here.
    unsafe {
        *LOGGER.quiet.get() = effective;
    }
    effective
}

/// Current quiet state (banner slimming reads it; the only caller is
/// tx-build-only, so read-only builds carry it unused).
#[cfg_attr(not(feature = "tx"), allow(dead_code))]
pub fn is_quiet() -> bool {
    // Safety: single-threaded boot services.
    unsafe { *LOGGER.quiet.get() }
}

fn file_open() -> bool {
    unsafe { (*LOGGER.file.get()).is_some() }
}

/// `\tx-no-log.txt` speed/privacy knob: never open `\loader.log` this boot.
/// Set once from main before [`init`]; console becomes the only output and
/// quiet is structurally refused (its guard sees the file as closed).
pub fn set_log_disabled(v: bool) {
    // Safety: single-threaded boot services; called before any logging.
    unsafe {
        *LOGGER.log_disabled.get() = v;
    }
}

fn log_disabled() -> bool {
    unsafe { *LOGGER.log_disabled.get() }
}

/// `\tx-preserve-log.txt` / ini `preserve_log` (debug arm): before this
/// boot creates a fresh `\loader.log`, rename the previous boot's file to
/// `\loader-YYYYMMDD-HHMM.log`.
///
/// Timing rationale: start-of-boot, before the log is opened. (a) A hang
/// during the transaction never reaches an end-of-run hook, so a finishing
/// rename would lose exactly the log it exists to keep. (b) At start the
/// volume is freshly mounted and no handle to the file is open or dirty;
/// the rename is one `SetInfo(FileName)` directory-entry update, then the
/// handle is closed to commit it (the same EDK2 close-commits-dirent
/// behaviour the log itself relies on). (c) A rename moves no file data -
/// far smaller than copying the log, and it cannot leave a half-written
/// copy. The old log is deleted as before when the arm is absent or the
/// rename fails, so a Rename-hostile firmware degrades to the status quo.
static PRESERVE_LOG: AtomicBool = AtomicBool::new(false);

/// Set once from main before [`init`].
pub fn set_preserve_log(v: bool) {
    PRESERVE_LOG.store(v, core::sync::atomic::Ordering::Relaxed);
}

fn preserve_log() -> bool {
    PRESERVE_LOG.load(core::sync::atomic::Ordering::Relaxed)
}

/// `FileInfo` needs 8-byte alignment; a plain `[u8; N]` does not provide it.
#[repr(align(8))]
struct FileInfoBuf([u8; 256]);

/// Rename the previous boot's `\loader.log` aside. Returns the line to log
/// once the new logger is alive (the rename happens before it exists).
fn preserve_previous(root: &mut Directory) -> alloc::string::String {
    let Ok(handle) = root.open(LOG_PATH, FileMode::ReadWrite, FileAttribute::empty()) else {
        return alloc::string::String::from(
            "PRESERVE-LOG: no previous \\loader.log - nothing to preserve",
        );
    };
    let Some(mut file) = handle.into_regular_file() else {
        return alloc::string::String::from(
            "PRESERVE-LOG: \\loader.log is not a regular file - left in place",
        );
    };
    // FileSize is meaningful in SetInfo(FileInfo): passing 0 would truncate
    // the very log we are preserving. If the size cannot be read, do not
    // guess - fall through to the historical delete.
    let mut read_buf = FileInfoBuf([0u8; 256]);
    let Ok(info) = file.get_info::<FileInfo>(&mut read_buf.0) else {
        return alloc::string::String::from(
            "PRESERVE-LOG: previous log FileInfo unreadable - old log will be deleted as before",
        );
    };
    let file_size = info.file_size();
    let attribute = info.attribute();

    let now = uefi::runtime::get_time().ok();
    let mut names: [Option<alloc::string::String>; 2] = [None, None];
    match now {
        Some(t) => {
            names[0] = Some(format!(
                "\\loader-{:04}{:02}{:02}-{:02}{:02}.log",
                t.year(),
                t.month(),
                t.day(),
                t.hour(),
                t.minute()
            ));
            // Same-minute collision (two boots after a hang): retry with
            // seconds rather than overwrite a preserved log.
            names[1] = Some(format!(
                "\\loader-{:04}{:02}{:02}-{:02}{:02}{:02}.log",
                t.year(),
                t.month(),
                t.day(),
                t.hour(),
                t.minute(),
                t.second()
            ));
        }
        None => {
            names[0] =
                Some(alloc::string::String::from("\\loader-preserved.log"));
        }
    }
    for name in names.iter().flatten() {
        let Ok(new_name) = CString16::try_from(name.as_str()) else {
            continue;
        };
        let mut info_buf = FileInfoBuf([0u8; 256]);
        let Ok(new_info) = FileInfo::new(
            &mut info_buf.0,
            file_size,
            0,
            Time::invalid(),
            Time::invalid(),
            Time::invalid(),
            attribute,
            &new_name,
        ) else {
            continue;
        };
        if file.set_info(new_info).is_ok() {
            // Close = commit the dirent (EDK2 FAT), and release the handle
            // before the fresh log is created under the old name.
            drop(file);
            return format!(
                "PRESERVE-LOG: previous log renamed to {name} ({file_size} bytes)",
            );
        }
    }
    alloc::string::String::from(
        "PRESERVE-LOG: rename failed - old log will be deleted as before",
    )
}

/// Set the console mirror policy once from main before [`init`] (#360):
/// `On` (always mirror, slow-GOP detection disabled), `Auto` (mirror on,
/// 16-line median auto-mute armed) or `Off` (old `no_console = true`
/// behavior: never mirror from boot). Source: tx.ini `console`/legacy
/// `no_console`, or the legacy `\tx-no-console.txt` marker.
pub fn set_console_mode(mode: ConsoleMode) {
    // Safety: single-threaded boot services; called before any logging.
    unsafe {
        *LOGGER.console_mode.get() = mode;
        (*LOGGER.console_auto.get()).set_mode(mode);
    }
}

/// Set the slow-GOP auto-mute threshold (ms/line, tx.ini `console_auto_ms`;
/// default 100). Called before [`init`].
pub fn set_console_auto_threshold_ms(threshold_ms: u64) {
    // Safety: single-threaded boot services; called before any logging.
    unsafe {
        (*LOGGER.console_auto.get()).set_threshold_ms(threshold_ms);
    }
}

/// Force the console mirror ON and auto detection OFF (tx.ini refusal path
/// in main): refusal output must be visible even when the ini asked for
/// `console = off`.
pub fn force_console_on() {
    // Safety: single-threaded boot services; called before any detach.
    unsafe {
        *LOGGER.console_mode.get() = ConsoleMode::On;
        (*LOGGER.console_auto.get()).set_mode(ConsoleMode::On);
        *LOGGER.auto_muted.get() = false;
        *LOGGER.auto_pending.get() = None;
        *LOGGER.auto_mute_allowed.get() = true;
    }
}

/// Permit a detected slow-console trigger to mute the console from now on.
/// Armed boots call this early in main (no interactive prompt); interactive
/// boots call it after `Confirm::Proceed`. A trigger observed while muting
/// was deferred is applied here with the durable `CONSOLE-AUTO:` line -
/// only while the file log is healthy, otherwise the console stays as the
/// only complete record.
pub fn allow_console_auto_mute() {
    // Safety: single-threaded boot services; main calls this between log
    // lines, never from inside DualLogger::log.
    unsafe {
        *LOGGER.auto_mute_allowed.get() = true;
    }
    apply_pending_console_auto();
}

/// True once a CONSOLE-AUTO trigger muted the mirror (sticky latch).
#[cfg_attr(not(feature = "tx"), allow(dead_code))]
pub fn auto_console_muted() -> bool {
    // Safety: single-threaded boot services.
    unsafe { *LOGGER.auto_muted.get() }
}

fn apply_pending_console_auto() {
    // Safety: single-threaded boot services; called from main context.
    let Some(median) = (unsafe { *LOGGER.auto_pending.get() }) else {
        return;
    };
    let mode = unsafe { *LOGGER.console_mode.get() };
    if mode != ConsoleMode::Auto {
        unsafe { *LOGGER.auto_pending.get() = None; }
        return;
    }
    if unsafe { *LOGGER.auto_muted.get() } {
        unsafe { *LOGGER.auto_pending.get() = None; }
        return;
    }
    if !file_open() {
        // Safety gate (#360): no file log - console is the only record, do
        // not auto-mute it.
        unsafe { *LOGGER.auto_pending.get() = None; }
        return;
    }
    let threshold = unsafe { (*LOGGER.console_auto.get()).threshold_ms() };
    let note = console_auto_note(median, threshold);
    // Safety: single-threaded boot services; direct file write (no log
    // macro -> no reentrancy; the note itself is not console-mirrored).
    let ok = unsafe { LOGGER.write_durable_note(&note) };
    if ok {
        unsafe {
            *LOGGER.auto_muted.get() = true;
            *LOGGER.auto_pending.get() = None;
        }
    } else {
        unsafe {
            *LOGGER.file.get() = None;
            *LOGGER.quiet.get() = false;
            *LOGGER.auto_pending.get() = None;
        }
        let detach_muted = unsafe { !*LOGGER.console_enabled.get() };
        if mirror_enabled(mode, detach_muted, false) {
            console_notice(
                "LOG: file log lost during run - quiet cleared; console now carries the complete record\r\n",
            );
        }
    }
}

/// Stop mirroring to the console (#122/#170 diag, issue #170).
///
/// The GOP handle we disconnect carries the console's TextOut instance, so
/// every call after `DisconnectController` runs against a console stack the
/// spec never promised would stay usable. This gate makes the next log call
/// touch nothing but the file, which splits the two candidate hang sites:
/// a run that survives the mute dies in a Stop() (H2), a run that still
/// hangs was killed by writing to the detached console (H1).
///
/// Read-only builds carry it unused.
#[cfg_attr(not(feature = "tx"), allow(dead_code))]
pub fn mute_console() {
    // Safety: single-threaded boot services.
    unsafe {
        *LOGGER.console_enabled.get() = false;
    }
}

/// Re-enable the console mirror. Idempotent and silent (a log line here is
/// the first post-detach console write, so callers decide when to spend it).
#[cfg_attr(not(feature = "tx"), allow(dead_code))]
pub fn unmute_console() {
    // Safety: single-threaded boot services.
    unsafe {
        *LOGGER.console_enabled.get() = true;
    }
}

#[cfg_attr(not(feature = "tx"), allow(dead_code))]
pub fn console_muted() -> bool {
    // Safety: single-threaded boot services.
    unsafe { !*LOGGER.console_enabled.get() }
}

/// Reopen `\loader.log` for writing with the position at EOF; used by the
/// marker-line durability path after the close that commits the dirent.
/// `FileMode::ReadWrite` on an existing file does not truncate (only
/// CreateReadWrite does), and `END_OF_FILE` seeks to the current end.
fn reopen_log() -> Option<RegularFile> {
    let mut fs = boot::get_image_file_system(boot::image_handle()).ok()?;
    let mut root: uefi::proto::media::file::Directory = fs.open_volume().ok()?;
    let handle: FileHandle = root
        .open(LOG_PATH, FileMode::ReadWrite, FileAttribute::empty())
        .ok()?;
    let mut file = handle.into_regular_file()?;
    file.set_position(RegularFile::END_OF_FILE).ok()?;
    Some(file)
}

fn open_fresh_log() -> (Option<RegularFile>, Option<alloc::string::String>) {
    let Some(mut fs) = boot::get_image_file_system(boot::image_handle()).ok() else {
        return (None, None);
    };
    let Ok(mut root) = fs.open_volume() else {
        return (None, None);
    };

    // Preserve-log arm: rename the previous boot's file BEFORE anything
    // truncates or deletes it. Failure degrades to the historical delete.
    let mut preserve_note = if preserve_log() {
        Some(preserve_previous(&mut root))
    } else {
        None
    };

    // Remove a stale log from a previous boot so each run starts clean.
    if let Ok(handle) = root.open(LOG_PATH, FileMode::ReadWrite, FileAttribute::empty()) {
        // A regular file handle only; directories cannot be deleted blindly.
        if let Some(reg) = handle.into_regular_file() {
            if reg.delete().is_err() {
                let msg = alloc::string::String::from(
                    "LOG: WARNING - stale \\loader.log delete failed; continuing (old content/tail may remain)",
                );
                match &mut preserve_note {
                    Some(n) => {
                        n.push_str("; ");
                        n.push_str(&msg);
                    }
                    None => preserve_note = Some(msg),
                }
            }
        }
    }

    let Ok(handle) = root.open(LOG_PATH, FileMode::CreateReadWrite, FileAttribute::empty())
    else {
        return (None, preserve_note);
    };
    let Some(file) = handle.into_regular_file() else {
        return (None, preserve_note);
    };
    // Commit the fresh (0-byte) dirent right away by closing and reopening
    // (issue #122): the reporter's hangs leave a created-but-empty file, and
    // on firmware where Flush is a no-op the creation itself is otherwise
    // uncommitted. With the empty dirent on disk, "file created, still 0
    // bytes" now means the run died between this point and the first log
    // line - a three-call strip (set_logger, first format, first write)
    // instead of an unknown one.
    if log_commit() >= 2 {
        // Create-commit: close the fresh (0-byte) dirent right away so a
        // hang leaves a created-but-empty file instead of a stale one.
        drop(file);
        if let Some(f) = reopen_log() {
            return (Some(f), preserve_note);
        }
        // Issue #198: on the Y9000P firmware the reopen chain refuses on
        // every boot - readonly runs completed with the console alive, the
        // file stayed 0 bytes and a full-cluster carve found nothing - a
        // second, cleaner failure mode of the same Close/reopen machinery
        // that wedges the Z97 init window. Nothing has been written yet at
        // this point, so recover: a fresh truncating handle plus the
        // flush-only path for the whole run (v2.1.9 semantics, which this
        // firmware demonstrably logs fine on).
        set_log_commit(0);
        let Some(mut fs) = boot::get_image_file_system(boot::image_handle()).ok() else {
            return (None, preserve_note);
        };
        let Ok(mut root) = fs.open_volume() else {
            return (None, preserve_note);
        };
        let Ok(handle) = root.open(LOG_PATH, FileMode::CreateReadWrite, FileAttribute::empty())
        else {
            return (None, preserve_note);
        };
        return (handle.into_regular_file(), preserve_note);
    }
    (Some(file), preserve_note)
}
