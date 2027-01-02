//! M0 skeleton: banner -> single-key confirm (30s timeout) -> PCI enumeration
//! (read-only) -> chain-load Windows Boot Manager. Zero GPU writes by design.

#![no_main]
#![no_std]

extern crate alloc;
extern crate log;

use log::info;
use uefi::prelude::*;

mod acpi_dump;
#[cfg(feature = "diag")]
mod acpi_crs_core;
mod acpi_patch;
#[cfg_attr(not(feature = "tx"), allow(dead_code))]
mod acpi_patch_core;
#[cfg_attr(not(feature = "tx"), allow(dead_code))]
mod acpi_scan_core;
#[cfg_attr(not(feature = "tx"), allow(dead_code))]
mod acpi_auto_core;
#[cfg(feature = "tx")]
mod acpi_wake;
#[cfg(feature = "tx")]
mod acpi_wake_core;
#[cfg(feature = "tx")]
mod acpi_widen;
#[cfg(feature = "tx")]
mod acpi_widen_core;
#[cfg(feature = "tx")]
mod pagetable;
#[cfg(feature = "tx")]
mod pagetable_core;
mod banner;
mod chainload;
mod config;
mod console_auto_core;
mod ebswatch;
mod file_verified;
mod gop;
mod keywait;
mod logging;
mod pci;
mod pci_cap_core;
#[cfg(feature = "diag")]
mod platform;
#[cfg(feature = "diag")]
mod platform_bar_core;
#[cfg(feature = "diag")]
mod rebar_place;
#[cfg(feature = "diag")]
mod config_access;
#[cfg(feature = "diag")]
mod config_access_core;
mod preflight;
mod raw_pci;
#[cfg(feature = "diag")]
mod revive;
mod sample;
mod identity;
mod identity_core;
mod timing;
mod usbreset;
#[cfg(feature = "diag")]
mod tx;
#[cfg(feature = "diag")]
mod gop_native;
#[cfg(feature = "diag")]
mod gop_order;
#[cfg(feature = "tx")]
mod claim_plm;
#[cfg(feature = "diag")]
mod cmp_fuse_core;
#[cfg(feature = "tx")]
mod cmp_fuse_host;
#[cfg(feature = "diag")]
mod tu11x_fuse_core;
#[cfg(feature = "tx")]
mod tu11x_fuse_host;
#[cfg(feature = "diag")]
mod devid_core;
#[cfg(feature = "tx")]
mod devid_host;
#[cfg(feature = "diag")]
mod tx_fwsec;
#[cfg(feature = "diag")]
mod tx_booter;
#[cfg(feature = "diag")]
mod tx_detach;
#[cfg(feature = "tx")]
mod tx_portal;
#[cfg(feature = "diag")]
mod tx_prep;

const VERSION: &str = env!("CARGO_PKG_VERSION");

// The marker consts that used to live here (armed / ignore-key /
// input-reset / quiet / flush-lines) moved into config:: content and flag
// accessors - each arm reads the ini first, then falls back to the same
// marker file, with double-set refused at boot (issue #290).

const CONFIRM_WAIT: u64 = 30;

/// \tx-ultrafast.txt: verified-machine speed profile. Skips every purely
/// diagnostic pre/post probe (M1 sample, GOP probe, AUTH-SCAN, ROOT-DIR
/// dump, opener/topology dumps, post-payload FEAT sweep, HANDOFF-PCI /
/// HANDOFF-VGA-FINAL dumps, POST-GOP probe, CHAIN-MEMMAP) and folds in
/// quiet + no-canary + stage-marker-only flush (an explicit
/// \tx-flush-lines.txt still wins). NOT skippable and always kept: the
/// verdict readbacks - selector write/readback, WPR2/POST-BOOT verdicts,
/// booter load audit - because readback is the only success criterion
/// (constitution #1).
static ULTRAFAST: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Read by every diagnostic-probe site across the crate; set once in
/// `main` before the logger exists (plain marker probe, same shape as the
/// log-commit ladder above).
pub fn ultrafast() -> bool {
    ULTRAFAST.load(core::sync::atomic::Ordering::Relaxed)
}

fn set_ultrafast(v: bool) {
    ULTRAFAST.store(v, core::sync::atomic::Ordering::Relaxed);
}

#[entry]
fn main() -> Status {
    timing::init();
    // \tx.ini (issue #290): parse the optional consolidated config before
    // anything else - several arms (log-commit, no-log, no-console,
    // ultrafast) must be known before the logger exists. Silent by design;
    // refusals/warnings are collected and replayed right after logger init.
    config::init();
    // diag6 (#122): the log-commit ladder is read from the stick BEFORE the
    // log exists, because the create-commit is itself a suspect. Both paths
    // are read-only file opens; if a run dies inside them there is no
    // fresh dirent at all - that is the discriminator against a death after
    // the create.
    let commit = config::log_commit();
    set_ultrafast(config::ultrafast());
    logging::set_log_disabled(config::flag(config::FlagArm::NoLog));
    logging::set_console_mode(config::console_mode());
    logging::set_console_auto_threshold_ms(config::console_auto_ms());
    logging::set_preserve_log(config::flag(config::FlagArm::PreserveLog));
    logging::set_log_commit(commit as usize);
    logging::init(VERSION);
    // Durable (marker) line: separates a completed logger init from the
    // quiet-probe/watchdog strip that follows (#122).
    info!("BOOT: logger init returned, main continuing");
    if ultrafast() {
        info!("ULTRAFAST: \\tx-ultrafast.txt present - diagnostic probes skipped; quiet + no-canary + marker-only flush folded in; verdict readbacks unchanged");
    }
    // A refused \tx.ini stops the boot HERE: before the watchdog work, the
    // banner, any enumeration or GPU touch. Console mirror forced on so
    // no-console cannot silence a refusal; quiet is not active yet at this
    // point (it is enabled later, after this check).
    if config::refused() {
        logging::force_console_on();
        config::log_diagnostics();
        info!(
            "FINAL: \\tx.ini refused - nothing was written to the GPU; fix the lines above and reboot. Handing the machine back to the firmware boot manager."
        );
        logging::finish();
        return Status::SUCCESS;
    }
    config::log_diagnostics();
    info!(
        "BOOT: diag7 log-commit={} (0=v2.1.9 default, 1=+marker Close, 2=+create Close; auto-degrades to 0 if the reopen chain refuses)",
        logging::log_commit()
    );
    // Issue #360 console policy: armed boots never show an interactive
    // prompt, so a slow-GOP auto-mute trigger may mute from the start;
    // interactive boots stay deferred until Confirm::Proceed below so the
    // prompt remains visible.
    let armed_secs = config::armed();
    if armed_secs.is_some() {
        logging::allow_console_auto_mute();
    }
    // Phase: QUIET gate (issue #38). The stick opts in via the marker;
    // refused when the log file could not be opened (console = only
    // record, it must stay complete).
    if config::quiet() {
        if logging::set_quiet(true) {
            info!(
                "QUIET: quiet profile on (\\tx-quiet.txt or \\tx-ultrafast.txt) - console shows verdict lines only; every line still lands in \\loader.log"
            );
        } else {
            info!(
                "QUIET: quiet profile requested but the log file is unavailable - console stays complete (it is the only record)"
            );
        }
    }
    // The boot manager arms a 5-minute watchdog before StartImage; a slow
    // or stalled transaction must not be cut short by a firmware reset.
    match uefi::boot::set_watchdog_timer(0, 0x10000, None) {
        Ok(()) => info!("WATCHDOG: disabled"),
        Err(e) => info!("WATCHDOG: disable failed: {:?}", e.status()),
    }
    banner::print(VERSION);

    // Phase: DIAG identity dumps (#122/#170). Read-only, before anything can
    // hang: names the console's anchor device (GPU-GOP vs VGA/UART) and the
    // USB controller hosting this stick (xHCI vs EHCI) so a hang stays
    // attributable even when the screen freezes.
    if !ultrafast() {
        pci::diag_console_identity();
        pci::diag_boot_volume_controller();
    }
    // Same recursive connect pass the chain phase runs, moved ahead of every
    // enumeration: firmware with a lazy Fast Boot connect policy may only
    // have bound the filesystem surface partially, and #122's 14% early
    // hang logs nothing after the banner - a failed SFS path would look
    // exactly like that. Idempotent; NVIDIA display handles stay skipped.
    // D#297 ablation knob: the EARLY pass is one of the two pre-surgery
    // actions v2.1.5 never ran (the wedge machine boots fine through L7's
    // abort round WITH the pass, so the pass alone is innocent - the
    // arm x EARLY interaction is the suspect). \tx-no-early-reconnect.txt
    // skips it for one boot; the CHAIN pass still runs its half.
    if config::probe("\\tx-no-early-reconnect.txt") {
        info!("EARLY: \\tx-no-early-reconnect.txt present - reconnect pass SKIPPED this boot (D#297 ablation; the CHAIN pass still runs, bootmgfw chain may see partially bound volumes)");
    } else {
        chainload::reconnect_block_devices("EARLY");
    }

    // Raw ACPI table dumping is no longer a separate pre-confirm arm: the
    // acpi_patch scan tier (`acpi_patch::run_scan`) performs the dump into
    // \acpi\ after CONFIRM=Proceed along with its read-only classification.

    // Phase: FLUSH knob (issue #38 follow-up). Optional per-stick cadence
    // for the count-based log flushes; stage-marker flushes are unaffected.
    if let Some(n) = config::flush_lines() {
        logging::set_flush_every_lines(n as usize);
        if n == 0 {
            info!("FLUSH: flush-lines arm - count-based flush off (stage-marker lines only)");
        } else {
            info!("FLUSH: flush-lines arm - every {n} lines");
        }
    } else if ultrafast() {
        // Explicit cadence marker wins; ultrafast only supplies a default.
        logging::set_flush_every_lines(0);
        info!("FLUSH: ultrafast - count-based flush off (stage-marker lines only)");
    }

    // Phase: CONFIRM. TX builds: ONLY Space or Enter proceeds - timeout or
    // any other key aborts into chain-load with zero GPU writes (issue #4.1:
    // the old code proceeded on any key AND on timeout, so a stick left in a
    // machine could run the transaction unattended). Read-only builds keep
    // the M0 semantics. Armed mode (marker file on the stick root) inverts
    // this: an N-second countdown auto-proceeds (first marker line sets N,
    // 1..=30, default 5), any key aborts - the file is the operator's
    // explicit declaration of intent, so unattended runs are opt-in per
    // stick, never a default. TX builds run the countdown WITH the read-only
    // prep interleaved (enumerate / GOP probe / sample / select / asset
    // reads into the tx.rs read-through cache): the first GPU touch still
    // happens only after PROCEED, and aborting mid-prep writes nothing.
    // Optional phantom-key ignore list; loaded before any key is read so the
    // settle below and every later wait already honour it. Esc stays usable.
    if let Some(content) = config::content(config::ContentArm::IgnoreKey) {
        keywait::load_ignore_keys(&content);
    }
    // CONFIRM 之前一次性处理输入:复位/排空/(可选)USB 端口复位/安静窗口。
    // 此时还没有中止窗口,被持续上报的键(如鼠标的键盘接口)不会中止倒计时。
    // D#297 ablation knob: the ConIn reset is the second pre-surgery action
    // v2.1.5 never ran (\tx-no-input-settle.txt skips it). WARNING on that
    // path: the ghost-Esc suppression is skipped too - on machines with a
    // phantoming keyboard/EC the armed countdown can be aborted mid-count
    // by a ghost Esc (CONFIRM: ... ABORT, zero GPU writes); just rerun.
    let usb_list = config::content(config::ContentArm::InputReset).map(|c| usbreset::parse(&c));
    if let Some(l) = &usb_list {
        info!("USB-RESET: input-reset.txt present - {} device(s) listed", l.len());
    }
    if config::probe("\\tx-no-input-settle.txt") {
        info!("INPUT-SETTLE: \\tx-no-input-settle.txt present - ConIn reset/drain/settle SKIPPED this boot (D#297 ablation; ghost-Esc suppression is OFF - an armed round may abort on a phantom Esc, rerun if so)");
    } else {
        keywait::settle_input_once(|| {
            if let Some(l) = &usb_list {
                usbreset::reset_listed(l);
            }
        });
    }
    // Preflight (pre-confirm, pure UEFI services - zero hardware touch):
    // CSM presence via EFI_LEGACY_BIOS_PROTOCOL. Borrowed UX from
    // universal-gpu-unlock's live menu checks; see preflight.rs.
    preflight::csm_line();
    let confirmed = if let Some(secs) = armed_secs {
        info!(
            "CONFIRM: armed mode (i_know_what_i_am_doing, marker or tx.ini) - {secs}s countdown auto-runs, ANY key aborts"
        );
        #[cfg(feature = "diag")]
        {
            tx_prep::armed_confirm_with_prep(secs)
        }
        #[cfg(not(feature = "diag"))]
        {
            keywait::wait_confirm_armed(secs)
        }
    } else {
        info!("CONFIRM: no armed marker - Space/Enter/{CONFIRM_WAIT}s confirm semantics");
        keywait::wait_confirm(CONFIRM_WAIT)
    };

    // Issue #360: the interactive confirm prompt has now been answered.
    // Release a deferred slow-console auto-mute trigger (if one accumulated
    // while the prompt was on screen) before any further work logs.
    if matches!(confirmed, keywait::Confirm::Proceed) {
        logging::allow_console_auto_mute();
    }

    // Phase: ENUMERATE (read-only). ALL NVIDIA display adapters, in
    // firmware enumeration order. The armed prep (TX builds) already ran
    // this, the GOP probe and the sample inside the countdown window.
    #[cfg(feature = "diag")]
    let (gpus, prep_ran) = if let keywait::Confirm::Proceed = confirmed {
        match tx_prep::take_gpus() {
            Some(g) => (g, true),
            None => (pci::enumerate(), false),
        }
    } else {
        (pci::enumerate(), false)
    };
    #[cfg(not(feature = "diag"))]
    let gpus = pci::enumerate();
    #[cfg(not(feature = "diag"))]
    let prep_ran = false;

    // Phase: GOP-PROBE (read-only; which console driver owns which GPU).
    if !prep_ran {
        if ultrafast() {
            info!("GOP-PROBE: ultrafast - skipped");
        } else {
            gop::enumerate_gop();
        }
    }

    // ReBAR verdict (borrowed UX): the cap details already printed per GPU
    // during enumerate (describe_nvidia); state the non-prerequisite once.
    preflight::rebar_note(!gpus.is_empty());

    // Phase: SAMPLE (M1: read-only cold-state register sweep). Bug fix:
    // this used to always run gpus.first(), ignoring tx-select-bdf.txt - on
    // a multi-GPU box the read-only sweep could silently sample a different
    // card than the one the TX phase pins. select_sample_targets mirrors
    // select_tx_targets' marker semantics so both phases agree.
    if !prep_ran {
        if ultrafast() {
            info!("SAMPLE: ultrafast - skipped");
        } else {
            let targets = pci::select_sample_targets(&gpus);
            if targets.is_empty() {
                info!("SAMPLE: no NVIDIA GPU selected or present, skipped (negative control path)");
            } else {
                for (idx, gpu) in targets.iter().enumerate() {
                    if targets.len() > 1 {
                        info!(
                            "SAMPLE: target {}/{} (10de:{:04x} @ {:04x}:{:02x}:{:02x}.{})",
                            idx + 1,
                            targets.len(),
                            gpu.device_id,
                            gpu.seg,
                            gpu.bus,
                            gpu.dev,
                            gpu.fun
                        );
                    }
                    sample::run(gpu);
                }
            }
        }
    }

    // The ACPI-PATCH phase below reads the confirm verdict once here;
    // `confirmed` itself is consumed by the TX phase's drop arms.
    let confirmed_proceed = matches!(confirmed, keywait::Confirm::Proceed);

    // Phase: TX (feature-gated transaction; only in explicit tx builds).
    // NOTE: inside tx_phase each card's console drivers are detached
    // (TOTORONG craft) - the screen goes dark from that card's transaction
    // until Windows boots. The log file keeps recording and is the
    // evidence record. Multi-GPU: every supported card runs in order.
    // P2-7: LoadImage the OS loader before the transaction touches the GPU.
    // OPT-IN since #198 (see chainload::preload_os_loader): the preloaded
    // image is the one variable that separates every post-handoff freeze
    // report from the surviving runs, so the default is the legacy
    // post-transaction chain. The opt-in path keeps the PE header probe and
    // falls back to the legacy chain on any doubt. Pure chain-side behavior
    // (no GPU writes), so it exists in every build.
    let preloaded = if let keywait::Confirm::Proceed = confirmed {
        // PR #209 follow-up: with the exit-fw arm the StartImage never runs,
        // so the pre-transaction USB read would buy nothing - skip it.
        if config::exit_fw() {
            None
        } else {
            chainload::preload_os_loader()
        }
    } else {
        None
    };

    #[cfg(feature = "diag")]
    let mut tx_attempted = 0usize;
    #[cfg(not(feature = "diag"))]
    let tx_attempted = 0usize;

    #[cfg(feature = "diag")]
    if let keywait::Confirm::Proceed = confirmed {
        // \tx-dry-run.txt (issue #146): skip the transaction entirely. Since
        // preload went opt-in (#198) the residency control is the PAIR
        // \tx-dry-run.txt + \tx-preload.txt: the loader is resident, but this
        // path never reaches an asset read, so the cache stays EMPTY - "preload
        // residency, zero GPU writes, no detach, no reconnect", not "full
        // residency". (Measured: the dry-run log has no TX-ASSET-DIAG line.)
        // Stage C research arm (tx builds only): widen the in-RAM ACPI _CRS
        // high window BEFORE tx_phase so Stage B / platform preflight can
        // evaluate the new window in the same boot. Absent key / `auto` =
        // full auto best-effort (detects an A4G-less platform itself; zero
        // writes on A4G-capable or any failed layer); explicit `<base>/<len>`
        // overrides; `0/0` disables. All writes read-back-verified with
        // verified rollback (halt on unverified rollback).
        #[cfg(feature = "tx")]
        if !matches!(config::acpi_widen(), txini::AcpiWiden::Off) {
            let blocked = config::dry_run()
                || config::agitate_only()
                || config::agitate_stage().is_some()
                || identity::refused_this_boot();
            crate::acpi_widen::run_if_armed(&gpus, blocked);
        }
        if config::dry_run() {
            info!("TX-DRY-RUN: dry-run arm present (marker or tx.ini) - the GPU transaction is SKIPPED this boot (zero writes, no detach; preload residency control - assets are NOT read on this path, issue #146)");
        } else {
            tx_attempted = tx_phase(&gpus);
        }
    } else {
        drop(confirmed);
    }
    #[cfg(not(feature = "diag"))]
    {
        drop(confirmed);
    }

    // The opt-in STOP-on-hard-failure halt (tx-stop-on-failure.txt) was
    // retired 2026-11-25: the unwind path is now unconditional
    // (emergency FLR + handoff + next card), so there is no post-phase
    // halt branch here anymore.

    // Phase: ACPI-PATCH (\tx-acpi-patch.txt descriptor / tx.ini
    // acpi_patch; scan also dumps raw tables to \acpi\ - #331 hybrid
    // relock research). Lives past the confirm gate: after the
    // transaction, before any OS loader starts. Pins target ACPI tables
    // by full-table SHA-256 and applies same-length byte edits with
    // read-back verification; volatile (tables rebuild from flash each
    // boot), the opposite of a persistent setup write. An absent
    // descriptor/arm leaves it inert. See acpi_patch.rs.
    if confirmed_proceed {
        let acpi_write_blocked = {
            #[cfg(feature = "diag")]
            {
                config::dry_run()
                    || config::agitate_only()
                    || config::agitate_stage().is_some()
                    || identity::refused_this_boot()
            }
            #[cfg(not(feature = "diag"))]
            {
                identity::refused_this_boot()
            }
        };
        acpi_patch::run_if_descriptor(&gpus, acpi_write_blocked);
        #[cfg(feature = "tx")]
        if config::acpi_wake() == txini::AcpiWake::Auto {
            crate::acpi_wake::run_if_armed(acpi_write_blocked);
        }
    }

    // Phase: EBS-WATCH (soft-lock family cross-review 2026-11-22, issues
    // #242/#278/#279): with \tx-ebs-watch.txt on the stick, wrap
    // gBS->ExitBootServices + GetMemoryMap and arm the BeforeEBS/EBS-notify
    // fanout checkpoints before any OS loader is started, so the handoff
    // that has so far only been reconstructed statically gets OBSERVED at
    // runtime (enter / fanout stages / return, MapKey counters, committed
    // \ebs-watch.log + framebuffer rows + POST/UART channels). Inert probe
    // without the marker. \tx-ebs-selftest.txt turns the chain point into a
    // self-call of the wrapped EBS (validates the instrument without
    // booting Windows; parks on success).
    ebswatch::install_if_marker();
    if ebswatch::selftest_if_marker() {
        // Getting here means the self-test's own EBS call FAILED (success
        // parks forever inside selftest): boot services are still alive,
        // so the session continues into the normal chain instead of being
        // wasted.
        info!("CHAIN: ebs-selftest fell through (EBS did not succeed) - continuing into the normal chain");
    }

    // Phase: CHAIN. Read-only LoadImage/StartImage of the ESP bootmgfw.efi.
    // The verdict lines above are in \loader.log; no pause before handing
    // off (the log file is the evidence record, not the screen).
    match chainload::chain_load_bootmgfw(preloaded) {
        Ok(()) => {
            // PR #209 follow-up: the exit-to-fw arm also returns Ok -
            // distinguish it from a genuine bootmgfw return so the evidence
            // log does not record an anomaly on every marker run.
            if config::exit_fw() {
                info!("CHAIN: exit-to-fw marker - handed back to the firmware boot manager (expected)");
            } else {
                info!("CHAIN: bootmgfw returned unexpectedly");
            }
        }
        Err(e) => info!("CHAIN: failed: {:?}", e.status()),
    }

    if tx_attempted > 0 {
        info!(
            "FINAL: transaction phase ran ({tx_attempted} card(s) attempted; includes skip-class outcomes that may not write BAR0) - inspect the TX verdict lines above; this was not a read-only run. If any card failed or faulted, fully power off before retrying; otherwise reboot."
        );
    } else {
        info!("FINAL: read-only run complete; nothing was written to the GPU, nothing to restore. Safe to reboot.");
    }
    logging::finish();
    Status::SUCCESS
}


/// Die-family-pure asset mapping by PCI device ID (constitution 5: no
/// cross-family payloads — a GA102 payload on AD102 HALTs and opens
/// nothing). Names on the boot volume: <asset>_<family>.bin.
///
/// 2026-10-28: the whitelist is OPEN for the full NVIDIA driver list
/// of the three transaction families (pinned open-gpu-kernel-modules
/// README "Compatible GPUs" table, 217 IDs, cross-checked against
/// upstream's supported_ids[]). The blocks are die-family-pure:
///   0x1e02..0x1f80 = Turing tu10x (TU102/104/106: 20-series, TITAN/
///     Quadro RTX, CMP 40/50HX), 0x1f81..0x1fff + 0x2182..0x21d1 = Turing
///     tu11x (TU116/117: GTX 16 series + CMP 30HX — die-keyed booter
///     archive, issue #151 route);
///   0x2200..=0x223f, 0x2400..=0x25ff = Ampere GA10x (GA102 3090/3080/
///     CMP 90HX/A6000-class, GA103 2414, GA104 3070s/3070Ti/CMP 70HX/A4500,
///     GA106/107 3060/3050 lines + mobile; 0x23xx = Hopper, absent
///     on purpose). The 0x2240..=0x22ff tail was carved out (2026-11-02,
///     pci.ids-verified): it holds no GA102 cores - only GA104/GA106/GA107
///     HD-audio functions (228b/228e/2291), Ada/Blackwell audio functions
///     (22ba..=be/22e8..=ec), Tegra/Orin/THOR/GB10 ARM blocks
///     (2296..=9e/22ce..=d1/22d8/22e6) and GH100 H100 NVSwitch (22a3 -
///     Hopper, the same cross-family class as the removed 20c2/20f1).
///     The class-03/function-0 enumeration filter already skips every
///     one of these; the cap is defense-in-depth;
///   0x2600..0x28ff = Ada AD10x (GeForce 40-series desktop+mobile,
///     RTX-workstation/L-class, the AD107M "RTX 3050 A" (10de:28e3), and
///     upstream-unlisted IDs such as the 4070M modded-card 2820).
///   0x2bxx+ = Blackwell, out of scope. GA100 (0x20b0 A100, 0x20c2,
///     0x20f1 A30 per cmp170hx p2p inventory) is NOT GA10x and stays
///     outside the Ampere ranges - the 20c2/20f1 arms that previously
///     routed to ga102 were a cross-family hazard and are removed.
/// Key naming (why "102" names a whole generation): the Ampere/Ada keys
/// are the PROVENANCE chip of the pinned asset chain - booter_load_ga102.bin
/// is the GA102 driver archive's BINDATA, ad102 likewise - while the SCOPE
/// is the entire ID span routed to the key above. NVIDIA's own GSP ELF
/// signature sections are generation-scoped instead (fwimage_ga10x /
/// fwsignature_ad10x), so the makers bridge 10x->102 when staging the
/// stick; the two schemes name two different objects (byte origin vs
/// signature scope) and greppable provenance wins for the chain binaries.
/// Turing keeps generation keys (tu10x/tu11x) split per die archive.
/// Unverified IDs now run instead of being refused: per-ID evidence
/// tiers live in the README matrix, and a first-silicon report
/// upgrades the row (issue #8 process). Shared by tx_one_card and the
/// armed-prep asset step.
#[cfg(feature = "diag")]
fn asset_family(dev: u16) -> Option<&'static str> {
    match dev {
        0x2600..=0x28ff => Some("ad102"),
        0x2200..=0x223f | 0x2400..=0x25ff => Some("ga102"),
        // Turing splits per die-keyed booter archive (issue #151): the
        // driver ships TU102 (tu10x: TU102/104/106) and TU116 (tu11x:
        // TU116/117, GTX 16 series + CMP 30HX) BooterLoadUcode archives;
        // 1f81 is the first TU117 ID, so the 1exx span splits there.
        0x1e02..=0x1f80 => Some("tu10x"),
        0x1f81..=0x1fff | 0x2182..=0x21d1 => Some("tu11x"),
        _ => None,
    }
}

/// Outcome of one card's transaction attempt (see `tx_one_card`).
#[cfg(feature = "diag")]
enum CardOutcome {
    /// Gated out before any GPU touch - no assets, no family mapping, PciIo
    /// open failure, or the (opt-in) identity gate refused it.
    NotAttempted,
    /// Reached `run_transaction`, whatever its outcome - upstream's existing
    /// "attempted" telemetry (issue #139).
    Attempted,
}

#[cfg(feature = "diag")]
fn tx_phase(gpus: &[pci::FoundGpu]) -> usize {
    // SLOT-REVIVE pre-pass (marker-gated, see revive.rs): revive dead
    // downstream slots through their root ports before target selection.
    // Inert without \tx-revive-dead-slot.txt (returns the input unchanged).
    let gpus = revive::revive_dead_slots(gpus);
    let targets = pci::select_tx_targets(&gpus);
    if targets.is_empty() {
        info!("TX: no transaction target (selection marker refused, or no supported GPU) - chain-loading unchanged Windows");
        return 0;
    }
    tx::list_root_entries();
    let mut attempted = 0usize;
    for (i, g) in targets.iter().enumerate() {
        info!(
            "TX: ===== target {}/{}: 10de:{:04x} @ {:04x}:{:02x}:{:02x}.{} =====",
            i + 1,
            targets.len(),
            g.device_id,
            g.seg,
            g.bus,
            g.dev,
            g.fun
        );
        match tx_one_card(g) {
            CardOutcome::NotAttempted => {}
            CardOutcome::Attempted => attempted += 1,
        }
    }
    let skipped = targets.len() - attempted;
    // "processed" used to mean "walked past", which read as success in a report
    // where no transaction ran at all (issue #139). Say what actually happened.
    info!(
        "TX: multi-GPU pass complete ({} target(s): {attempted} attempted, {skipped} skipped - per-card verdicts above)",
        targets.len()
    );
    if attempted == 0 {
        info!(
            "TX: FINAL: 0 card(s) unlocked - no transaction was attempted (reason(s) above); \
nothing was written, nothing was detached"
        );
    }
    // The asset cache is freed on the way into the chain, not here
    // (chainload::chain_load_bootmgfw -> tx::handoff_free_assets, default
    // since v2.1.11): the abort path and \tx-dry-run.txt need the same
    // hygiene, and CHAIN-MEMMAP logs the map after the free.
    attempted
}

/// Resolve `rebar = auto` for one card: strict read-only usable-FB probe
/// (no SKU-default guess) -> smallest power-of-two rung covering it, with
/// select and advertise top on the same rung. Returns `None` after a
/// zero-write refusal log when no source is available.
#[cfg(feature = "diag")]
fn resolve_rebar_auto(gpu: &tx::TxGpu, g: &pci::FoundGpu) -> Option<(u32, u32)> {
    let family = asset_family(g.device_id).unwrap_or("");
    let Some((fb_mib, source)) = crate::tx_fwsec::probe_usable_fb_mib(gpu, family) else {
        info!(
            "REBAR-AUTO: REFUSED before write - no strict usable-FB source on 10de:{:04x} \
             (FB_SIZE_MIB unreadable/implausible, Turing LOCAL_MEMORY_RANGE unavailable, \
             fb_gb unset); zero rebar writes (set fb_gb=<GiB> or an explicit \
             rebar=<target>/<advertise>)",
            g.device_id
        );
        return None;
    };
    let Some((select, adv)) = reswin::pair_for_vram_mib(fb_mib) else {
        info!(
            "REBAR-AUTO: REFUSED before write - usable FB {fb_mib} MiB ({source}) on 10de:{:04x} \
             exceeds the ReBAR rung domain (max 512 GiB); zero rebar writes",
            g.device_id
        );
        return None;
    };
    let aperture_mib = 1u64 << select;
    let top_mib = 1u64 << (adv + 6);
    info!(
        "REBAR-AUTO: usable FB {fb_mib} MiB ({source}) -> select size_idx {select}, \
         advertise field {adv} (aperture {aperture_mib} MiB, advertised top {top_mib} MiB; \
         demand = max(select, advertise-top))"
    );
    let stage_b_armed =
        config::rebar_realloc().is_some() || config::rebar_place_at_for(g).is_some();
    if select >= 16 && !stage_b_armed {
        info!(
            "REBAR-AUTO: NOTE - {aperture_mib} MiB demand with no Stage B placement armed; set \
             rebar_realloc = best-effort (or rebar_place_at = <base>/<len>) so Stage B can move \
             BAR1 into a size-aligned hole / expand the parent prefetch window inside the claim \
             window. Without it the plain Stage A pair requires the current BAR1 base/window to \
             already host the aperture"
        );
    }
    Some((select as u32, adv as u32))
}

/// Human-readable label for the resolved/requested ReBAR activation route.
#[cfg(feature = "diag")]
fn rebar_route_label(route: txini::RebarRoute) -> &'static str {
    match route {
        txini::RebarRoute::Ecam => "ECAM-direct legacy (SBR-gated)",
        txini::RebarRoute::CyaCfg => "XVE-MMIO CFG activate (CYA untouched)",
        txini::RebarRoute::XvePair => "XVE-MMIO pair",
        txini::RebarRoute::Config => "config-space override (PciIo/ECAM, no SBR)",
        txini::RebarRoute::Sec2Cfg => {
            "Ada SEC2 CYA/CFG payload backend (explicit, hardware-gated)"
        }
        txini::RebarRoute::Auto => "auto (unresolved candidate ladder)",
    }
}

/// Resolve `rebar_route = auto` into a concrete route plus the optional
/// same-reset fallback chain. Explicit routes are returned unchanged with no
/// fallback. Auto candidates come from the txini family table; only the
/// config candidate needs a read-only probe (and if that probe refuses, the
/// fallback happens with zero writes before claim/SBR). Config never carries
/// a post-write fallback because the next XVE routes require a different
/// reset policy (SBR). All other returned fallbacks are same-reset XVE-page
/// routes (`xve_pair -> cya_cfg`) and run inside the same Stage B saved
/// transaction after the failed route has restored/verified the baseline.
#[cfg(feature = "diag")]
fn resolve_rebar_route_auto(
    requested: txini::RebarRoute,
    family: Option<&str>,
    rebar_cap_armed: bool,
    pci: &pci::PciIo,
) -> (txini::RebarRoute, &'static [txini::RebarRoute]) {
    if !requested.is_auto() {
        return (requested, &[]);
    }
    let candidates = txini::RebarRoute::auto_candidates(family, rebar_cap_armed);
    info!(
        "REBAR-ROUTE-AUTO: requested auto - family {:?} candidates {:?} (legacy ecam/sec2_cfg never auto; family filtering applied)",
        family.unwrap_or("unknown"),
        candidates
    );
    let config_probe_ok = if candidates.contains(&txini::RebarRoute::Config) {
        match crate::tx::probe_rebar_config_route(pci) {
            Ok(()) => {
                info!(
                    "REBAR-ROUTE-AUTO: config read-only probe OK - zero writes; config eligible (no SBR; no post-write SBR-route retry)"
                );
                true
            }
            Err(why) => {
                info!(
                    "REBAR-ROUTE-AUTO: config read-only probe refused ({why}) - zero writes; skipping to next candidate"
                );
                false
            }
        }
    } else {
        false
    };
    let (selected, fallbacks) =
        txini::RebarRoute::auto_plan(family, rebar_cap_armed, config_probe_ok);
    info!(
        "REBAR-ROUTE-AUTO: selected {:?} (same-reset fallback chain {:?})",
        selected, fallbacks
    );
    (selected, fallbacks)
}

/// One card's full transaction. EALREADY/EWarm/EBusy/EClaimUnreadable are
/// skip-class: nothing was torn down, the multi-GPU loop continues. A
/// generic (hard) failure runs the field-proven unwind (emergency FLR,
/// bridge-BME release, handoff, next card) - the opt-in STOP variant was
/// retired with \tx-stop-on-failure.txt on 2026-11-25.
///
/// Returns `CardOutcome::Attempted` when the transaction was actually
/// ATTEMPTED (the card was eligible, its asset set reached
/// `run_transaction`, and - if the opt-in identity gate is configured - it
/// was verified), `CardOutcome::NotAttempted` when the card was gated out
/// before any GPU touch (no assets / no family mapping / PciIo open
/// failure / identity gate refusal).
/// `tx_phase` turns `Attempted`/`NotAttempted` into the summary and the
/// `FINAL: 0 card(s) unlocked` verdict (issue #139).
#[cfg(feature = "diag")]
fn tx_one_card(g: &pci::FoundGpu) -> CardOutcome {
    if g.handle.is_none() {
        info!(
            "TX: target 10de:{:04x} @ {:04x}:{:02x}:{:02x}.{} is a RAW-config fallback target (no PciIo handle; PciRootBridgeIo config + BAR path)",
            g.device_id, g.seg, g.bus, g.dev, g.fun
        );
    }
    // Turing CMP mining-card volatile fuse-shadow stage: configuration +
    // identity gate runs BEFORE any GPU interaction (including ReBAR arms).
    // Default OFF => `ArmPlan::Off`, no I/O, unchanged path. Armed on a
    // supported CMP mining card (40HX 1f0b, 50HX 1e09, 30HX 2189) is admitted;
    // anything else refuses with zero writes. 40HX/50HX share the TU10x
    // six-write payload + host stage; 30HX is TU116/tu11x and is dispatched
    // to the standard TU11x four-gate Gen3 flow (the generalized 40HX
    // pattern), which is already active for that card.
    let cmp_fuse_plan = {
        let armed = config::cmp_gen3();
        match cmp_fuse_core::plan(armed, g.device_id) {
            cmp_fuse_core::ArmPlan::Off => None,
            cmp_fuse_core::ArmPlan::Refused(cmp_fuse_core::Refuse::UnsupportedDevice(id)) => {
                info!(
                    "CMP-FUSE: REFUSED - cmp_gen3 is armed but 10de:{id:04x} is not a supported CMP mining card (40HX 1f0b / 50HX 1e09 / 30HX 2189); zero writes, card skipped"
                );
                return CardOutcome::NotAttempted;
            }
            cmp_fuse_core::ArmPlan::Allowed { device_id } => {
                if !cfg!(feature = "tx") {
                    info!("CMP-FUSE: REFUSED - cmp_gen3 requires the tx build (this diag build carries no fuse-shadow host phase); zero writes, card skipped");
                    return CardOutcome::NotAttempted;
                }
                if device_id == cmp_fuse_core::CMP30_DEVICE_ID {
                    info!(
                        "CMP-FUSE: ACCEPTED for 10de:{device_id:04x} (CMP 30HX, TU116) - standard TU11x four-gate Gen3 flow already implements the generalized 40HX pattern; TU10x CMP-FUSE host stage not used"
                    );
                    None
                } else {
                    if asset_family(device_id) != Some("tu10x") {
                        info!(
                            "CMP-FUSE: REFUSED - 10de:{device_id:04x} is not on the tu10x asset family; zero writes, card skipped"
                        );
                        return CardOutcome::NotAttempted;
                    }
                    let card_name = if device_id == cmp_fuse_core::CMP50_DEVICE_ID {
                        "CMP 50HX, TU102"
                    } else {
                        "CMP 40HX, TU106"
                    };
                    info!(
                        "CMP-FUSE: ARMED for 10de:{device_id:04x} ({card_name}); requires \\v67-cmp40hx-gen3.bin (falcgen --gate cmp40hx six-write full-unlock payload; TU10x family shared with CMP 50HX)"
                    );
                    Some(cmp_fuse_core::RunOptions { device_id })
                }
            }
        }
    };
    // Local RTX 2070 (`10de:1f07`) reverse TPC probe: marker-gated and
    // strictly 1f07-only; default OFF = unchanged path. Armed on any other
    // card refuses with zero writes before any GPU interaction.
    let tpc_probe_plan = {
        let armed = config::probe("\\tx-tpc-probe.txt");
        if armed {
            let content = match config::marker_bytes("\\tx-tpc-probe.txt") {
                Some(bytes) => bytes,
                None => {
                    info!("TPC-PROBE: REFUSED - \\tx-tpc-probe.txt is present but unreadable; zero writes, card skipped");
                    return CardOutcome::NotAttempted;
                }
            };
            let tpc_cfg = match cmp_fuse_core::parse_tpc_probe_marker(&content) {
                Ok(v) => v,
                Err(e) => {
                    info!(
                        "TPC-PROBE: REFUSED - \\tx-tpc-probe.txt invalid config ({e:?}); need even sm=N in 18..=34, or cut=GPCx.TPCy,... / mask=GPCn:0x...; zero writes, card skipped"
                    );
                    return CardOutcome::NotAttempted;
                }
            };
            match cmp_fuse_core::plan_tpc_probe(true, g.device_id) {
                cmp_fuse_core::TpcArmPlan::Off => None,
                cmp_fuse_core::TpcArmPlan::Refused(cmp_fuse_core::Refuse::UnsupportedDevice(id)) => {
                    info!(
                        "TPC-PROBE: REFUSED - \\tx-tpc-probe.txt is armed but 10de:{id:04x} is not the local RTX 2070 target (10de:1f07); zero writes, card skipped"
                    );
                    return CardOutcome::NotAttempted;
                }
                cmp_fuse_core::TpcArmPlan::Allowed { device_id } => {
                    if !cfg!(feature = "tx") {
                        info!("TPC-PROBE: REFUSED - \\tx-tpc-probe.txt requires the tx build (this diag build carries no fuse-shadow host phase); zero writes, card skipped");
                        return CardOutcome::NotAttempted;
                    }
                    if asset_family(device_id) != Some("tu10x") {
                        info!(
                            "TPC-PROBE: REFUSED - 10de:{device_id:04x} is not on the tu10x asset family; zero writes, card skipped"
                        );
                        return CardOutcome::NotAttempted;
                    }
                    info!(
                        "TPC-PROBE: ARMED for 10de:{device_id:04x} (local RTX 2070 TU106, marker \\tx-tpc-probe.txt): reverse TPC shadow probe 36 -> {} SM masks=[{:#x},{:#x},{:#x}]; requires the all-gates 12-write \\v67-tu10x-four-plm.bin golden (ss 2-write refused before transaction)",
                        tpc_cfg.target_sms,
                        tpc_cfg.masks[0],
                        tpc_cfg.masks[1],
                        tpc_cfg.masks[2]
                    );
                    Some(cmp_fuse_core::TpcProbeOptions {
                        device_id,
                        target_sms: tpc_cfg.target_sms,
                        masks: tpc_cfg.masks,
                    })
                }
            }
        } else {
            None
        }
    };
    // TPC unlock / lock-back configuration (tx.ini `tpc_unlock` / `tpc_lock`
    // or legacy markers `\tx-tpc-unlock.txt` / `\tx-tpc-lock.txt`). No PCI
    // ID gate: the host stage identifies the die from PMC_BOOT_0 and the
    // live TPC registers. TU10x needs the all-gates 12-write golden (the
    // historical tu10x ss 2-write golden is refused before any GPU
    // transaction); TU11x uses the standard four-gate golden whose
    // DEBUGCTRL_PLM + FLOORSWEEP_PLM gates are all the Turing TPC stage
    // consumes (20-series standard `run_tpc_edit`); Ada AD107 round 6 needs
    // the six-write payload that
    // writes WPRCFG/WPR/FEAT plus `CTRL_OPT_TPC_GPC0/1` (heavy-secure) and
    // a heavy-secure `SECURE_FUSE_RESENSE_DISABLE=0` probe (0x821058).
    // Round 4 proved host L0 target writes are DSOV-blocked and CMD_SENSE_CTRL
    // is a no-op on Ada, so the host stage is verify-only for Ada and only
    // reads the resense-gate probe back. Mutually exclusive with the legacy
    // reverse probe and with the CMP 40HX fuse-shadow stage.
    let mut tpc_edit_plan = 'plan: {
        let unlock = config::tpc_unlock_bytes();
        let lock = config::tpc_lock_bytes();
        let gpc_unlock = config::gpc_unlock_bytes();
        let ring_enum = config::ring_enum_bytes();
        match (unlock, lock, gpc_unlock, ring_enum) {
            (Err(()), _, _, _) | (_, Err(()), _, _) | (_, _, Err(()), _) | (_, _, _, Err(())) => {
                info!("TPC-EDIT: REFUSED - a TPC/GPC/ring marker is present but unreadable; zero TPC MMIO writes, TPC stage disabled, base unlock continues");
                break 'plan None;
            }
            (Ok(None), Ok(None), Ok(None), Ok(None)) => None,
            (Ok(unlock), Ok(lock), Ok(gpc_unlock), Ok(ring_enum)) => {
                let cfg = match cmp_fuse_core::parse_tpc_edit_config_with_gpc_ring(
                    unlock.as_deref(),
                    lock.as_deref(),
                    gpc_unlock.as_deref(),
                    ring_enum.as_deref(),
                ) {
                    Ok(c) => c,
                    Err(e) => {
                        info!(
                            "TPC-EDIT: REFUSED - invalid TPC/GPC/ring unlock config ({e:?}); unlock accepts all-off | all-off-def | all | GPCx.TPCy list, lock accepts GPCx.TPCy list, gpc_unlock accepts explicit GPCx list or all-off (all STATUS_OPT_GPC-disabled GPC rows with at least one healthy non-DEF TPC; GPC layer only, TPC layer is orthogonal via tpc_unlock/tpc_lock; target must be STATUS_OPT_GPC-disabled), ring_enum accepts named tokens gpc3|gpc3_notag|all3|start4|all4|gpc5|all5 (requires gpc_unlock on Turing); zero TPC MMIO writes, TPC stage disabled, base unlock continues"
                        );
                        break 'plan None;
                    }
                };
                if tpc_probe_plan.is_some() {
                    info!("TPC-EDIT: REFUSED - \\tx-tpc-probe.txt and TPC/GPC unlock config are mutually exclusive; zero writes, card skipped");
                    return CardOutcome::NotAttempted;
                }
                if cmp_fuse_plan.is_some() {
                    info!("TPC-EDIT: REFUSED - cmp_gen3 and TPC/GPC unlock config are mutually exclusive; zero writes, card skipped");
                    return CardOutcome::NotAttempted;
                }
                if !cfg!(feature = "tx") {
                    info!("TPC-EDIT: REFUSED - TPC/GPC unlock requires the tx build (this diag build carries no fuse-shadow host phase); zero writes, card skipped");
                    return CardOutcome::NotAttempted;
                }
                info!(
                    "TPC-EDIT: ARMED for 10de:{:04x}: auto={:?} unlock=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] lock=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] gpc=[{},{},{},{},{},{},{}] ring_steps={} ring_cmds=[{:#x},{:#x},{:#x},{:#x}] (no PCI ID gate; die from PMC_BOOT_0; Turing needs the all-gates 12-write golden - the historical tu10x ss 2-write golden disables the TPC stage so base SS unlock continues; gpc_unlock is the GPC layer of the formal two-pass unlock: explicit GPCx or all-off (all STATUS_OPT_GPC-disabled rows with at least one healthy non-DEF TPC) clears the resolved GPC-level disable/CP/DEFECTIVE/CTRL latches and PES shadows; the orthogonal TPC layer is then resolved via tpc_unlock/tpc_lock (pair gpc_unlock=all-off with tpc_unlock=all-off for the full all-OFF unlock); every Turing whole-GPC edit commits through the loader's post-edit FLR + post-FLR topology verification (TU10x runs FLR then Pass 2 FWSEC/Booter to restore FEAT/SS; TU11x standard flow verifies after its clean post-Gen3 FLR; fail-closed shadow restore + corrective FLR on miss); ring_enum is bounded/one-shot PRI RING_COMMAND probe only after gpc_unlock; AD107 round 6 lock-back + resense probe needs the six-write payload with CTRL_OPT_TPC_GPC0/1=0x4 and SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x0; GA10x experimental (GA102/GA103/GA104/GA106/GA107) explicit tpc_unlock/tpc_lock needs the six-write GA102 payload opening FEAT/D0/D8/E0 and attempting 0x821058=0 + GPC0.TPC0=0)",
                    g.device_id,
                    cfg.auto.map(|a| a.label()),
                    cfg.unlock[0],
                    cfg.unlock[1],
                    cfg.unlock[2],
                    cfg.unlock[3],
                    cfg.unlock[4],
                    cfg.unlock[5],
                    cfg.unlock[6],
                    cfg.lock[0],
                    cfg.lock[1],
                    cfg.lock[2],
                    cfg.lock[3],
                    cfg.lock[4],
                    cfg.lock[5],
                    cfg.lock[6],
                    cfg.gpc_unlock[0],
                    cfg.gpc_unlock[1],
                    cfg.gpc_unlock[2],
                    cfg.gpc_unlock[3],
                    cfg.gpc_unlock[4],
                    cfg.gpc_unlock[5],
                    cfg.gpc_unlock[6],
                    cfg.ring_enum.count,
                    cfg.ring_enum.commands[0],
                    cfg.ring_enum.commands[1],
                    cfg.ring_enum.commands[2],
                    cfg.ring_enum.commands[3]
                );
                Some(cmp_fuse_core::TpcEditOptions { config: cfg })
            }
        }
    };
    // Opt-in volatile PCI Device ID swap (`devid_swap` / `\tx-devid-swap.txt`).
    // Default OFF => None, zero I/O, existing paths unchanged. Turing-only
    // (TU10x 20-series + CMP 40/50HX, TU11x 16-series + CMP 30HX); auto
    // supports the three CMP SKUs (40HX/30HX/50HX) and rejects every other
    // card before any write, while retail Turing cards use an explicit
    // research target. Requires a payload that opens DEBUGCTRL_PLM; the
    // pre-transaction payload checks below enforce the known all-gates /
    // four-gate images.
    let devid_plan = match config::devid_swap_bytes() {
        Err(()) => {
            info!("DEVID: REFUSED - devid_swap/\\tx-devid-swap.txt is present but unreadable; zero writes, card skipped");
            return CardOutcome::NotAttempted;
        }
        Ok(None) => None,
        Ok(Some(raw)) => {
            let cfg = match devid_core::parse_config(&raw) {
                Ok(c) => c,
                Err(e) => {
                    info!(
                        "DEVID: REFUSED - invalid devid_swap config ({e:?}); use auto (CMP 40HX/30HX/50HX only), 0xXXXX (B=A+0x40), or 0xXXXX/0xYYYY; zero writes, card skipped"
                    );
                    return CardOutcome::NotAttempted;
                }
            };
            if !cfg!(feature = "tx") {
                info!("DEVID: REFUSED - devid_swap requires the tx build (this diag build carries no fuse-shadow host phase); zero writes, card skipped");
                return CardOutcome::NotAttempted;
            }
            let Some(fam) = asset_family(g.device_id) else {
                info!(
                    "DEVID: REFUSED - 10de:{:04x} has no Turing asset family; devid_swap supports TU10x (20-series/CMP 40/50HX) and TU11x (16-series/CMP 30HX) only; zero writes, card skipped",
                    g.device_id
                );
                return CardOutcome::NotAttempted;
            };
            if fam != "tu10x" && fam != "tu11x" {
                info!(
                    "DEVID: REFUSED - 10de:{:04x} is family '{fam}'; devid_swap supports Turing TU10x/TU11x only (fuse-shadow Row-0/1 re-sense layer); zero writes, card skipped",
                    g.device_id
                );
                return CardOutcome::NotAttempted;
            }
            match cfg {
                devid_core::Config::Auto => {
                    if !devid_core::auto_devid_supported(g.device_id) {
                        info!(
                            "DEVID: REFUSED - devid_swap=auto supports only CMP 40HX (10de:1f0b), CMP 30HX (10de:2189), and CMP 50HX (10de:1e09); 10de:{:04x} requires an explicit target (devid_swap = 0xXXXX or 0xXXXX/0xYYYY); zero writes, card skipped",
                            g.device_id
                        );
                        return CardOutcome::NotAttempted;
                    }
                    info!(
                        "DEVID: ARMED for 10de:{:04x}: auto (CMP 40HX 8G >=36 SM -> 1f07/1f47 else 1f06/1f46; CMP 30HX 6G 24 SM -> 2182/21c2, 22 SM -> 21c4/2204; CMP 50HX 10G >=68 SM -> 1e07/1e47; stage verifies die + active SM + usable VRAM; 30HX/50HX mappings pending field validation; volatile fuse-shadow layer, Row-0/1 re-sense + EN_SW_OVERRIDE; no FUSE_WDATA/CMD_WRITE/OTP)",
                        g.device_id
                    );
                }
                devid_core::Config::Explicit { a, b } => {
                    info!(
                        "DEVID: ARMED for 10de:{:04x}: explicit research target {a:#06x}/{b:#06x} (volatile fuse-shadow layer, Row-0/1 re-sense + EN_SW_OVERRIDE; no FUSE_WDATA/CMD_WRITE/OTP)",
                        g.device_id
                    );
                }
            }
            Some(cfg)
        }
    };
    // Digital-only fuse write-gate probe (\tx-wdata-probe.txt): Row-0/1
    // re-sense, write 0 to OPT_SECURE_FUSE_WDATA_WR_SECURE (0x2148c), read
    // back, restore 1. Never writes FUSE_WDATA or issues CMD_WRITE.
    let wdata_probe_plan = if config::probe("\\tx-wdata-probe.txt") {
        if !cfg!(feature = "tx") {
            info!("WDATA-PROBE: REFUSED - requires the tx build (this diag build carries no fuse-shadow host phase); zero writes, card skipped");
            return CardOutcome::NotAttempted;
        }
        let Some(family) = asset_family(g.device_id) else {
            info!("WDATA-PROBE: REFUSED - 10de:{:04x} has no asset family; zero writes, card skipped", g.device_id);
            return CardOutcome::NotAttempted;
        };
        if family != "tu10x" {
            info!("WDATA-PROBE: REFUSED - 10de:{:04x} is family '{family}', probe currently supports only the 20-series tu10x all-gates path; zero writes, card skipped", g.device_id);
            return CardOutcome::NotAttempted;
        }
        if cmp_fuse_plan.is_some() || tpc_probe_plan.is_some() || tpc_edit_plan.is_some() {
            info!("WDATA-PROBE: REFUSED - mutually exclusive with cmp_gen3 / TPC probe / TPC edit arms; zero writes, card skipped");
            return CardOutcome::NotAttempted;
        }
        info!(
            "WDATA-PROBE: ARMED for 10de:{:04x} (Turing digital-only preflight: Row-0/1 re-sense -> OPT_SECURE_FUSE_WDATA_WR_SECURE 0x2148c=0 -> readback -> restore 1; FUSE_WDATA=0, no CMD_WRITE, no OTP; requires all-gates 12-write v67-tu10x-four-plm.bin)",
            g.device_id
        );
        true
    } else {
        false
    };
    use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams};
    let raw_backend = if g.handle.is_none() {
        match crate::raw_pci::RawPci::open(g.seg, g.bus, g.dev, g.fun) {
            Ok(r) => Some(r),
            Err(e) => {
                info!("TX: raw PciRootBridgeIo backend open failed: {e}");
                return CardOutcome::NotAttempted;
            }
        }
    } else {
        None
    };
    let proto = if let Some(handle) = g.handle {
        let proto = unsafe {
            boot::open_protocol::<pci::PciIo>(
                OpenProtocolParams { handle, agent: boot::image_handle(), controller: None },
                OpenProtocolAttributes::GetProtocol,
            )
        };
        match proto {
            Ok(p) => Some(p),
            Err(e) => {
                info!("TX: open PciIo failed: {:?}", e.status());
                return CardOutcome::NotAttempted;
            }
        }
    } else {
        None
    };
    let pci: &pci::PciIo = match (&raw_backend, &proto) {
        (Some(r), _) => r.as_pci(),
        (_, Some(p)) => &**p,
        _ => {
            info!("TX: open PciIo failed");
            return CardOutcome::NotAttempted;
        }
    };
    let gpu = tx::TxGpu { pci, bar: 0 };

    // ---- \tx-rebar ladder (2026-11-24 bench line) --------------------------
    // Rung 0 \tx-rebar-read.txt: read-only probe (config first, then the XVE
    //   MMIO mirrors one log line each - isolates the first-run EFI hang).
    // ReBAR arms - \tx-rebar.txt family or the tx.ini `rebar` key
    //   (read | scan | <select>/<advertise>): claim first (the 11-22
    //   discipline: never touch the card with firmware drivers bound - the
    //   first run hung there), then the NV_30_DXE pair with the route from
    //   config::rebar_route():
    //     default/xve_pair: XVE MMIO mirrors (PciIo extended config is
    //                    UNSUPPORTED on this firmware - rung-2 round proved
    //                    it fail-closed)
    //     cya_cfg:       XVE MMIO CYA/CFG activation route (0x88724/0x88dcc
    //                    + 0x88bc0 select; no SKU allowlist, readback-gated)
    //     ecam:          ECAM-direct config access (RSDP->XSDT->MCFG)
    //   SBR is BUILT-IN (2026-11-25): disciplined Secondary Bus Reset inside
    //   the claimed window before anything touches the XVE page (display
    //   engine reset, straps re-latched, BAR/command restored from the claim
    //   baseline). The XVE page is reset-gated - no SBR = hard hang at the
    //   first register touch (11-22 lesson), so this is a precondition, not
    //   a knob.
    // Every flow: NO FLR, no post-write reset - the pair must survive into
    // Windows' boot enumeration; recovery = power-off.
    // select = the ReBAR control write (advisory; Windows re-arbitrates),
    // advertise = the 0x610 field[10:7] value (the real ceiling; 9 = 32G,
    // 13 = 512G per the 2026-11-24 field map).
    // Per-GPU map entries match this card's PCI BDF before the ReBAR family
    // gate below; only ReBAR-capable asset families (Turing/Ampere/Ada)
    // proceed. Pascal/Volta/Maxwell and unmapped IDs are refused zero-write
    // before any read/scan/pair/auto arm or claim/SBR.
    let rebar_configured = config::rebar_for(g);
    if g.handle.is_none() && rebar_configured.is_some() {
        info!("REBAR: raw-config target has no PciIo handle - ReBAR arm refused (zero ReBAR writes); the unlock transaction continues");
    }
    let mut rebar_setting = if g.handle.is_none() { None } else { rebar_configured };
    // `rebar_then_tx` is default-ON for active pair/auto arms (explicit
    // `rebar_then_tx = false` opts out; read/scan stay probe-only unless
    // explicitly enabled). Legacy marker still forces ON.
    let rebar_then_tx = if g.handle.is_none() { false } else { config::rebar_then_tx(rebar_setting) };
    let rebar_force = config::flag(config::FlagArm::RebarForce);
    // Pascal (GP10x) has no PCIe Resizable BAR capability, and Pascal/
    // Volta/Maxwell/unknown IDs lack the Turing+ ReBAR/XVE register map.
    // Refuse the WHOLE ReBAR ladder (read/scan/pair/auto, even rebar_force)
    // before claim/SBR or any config/MMIO access so a stray tx.ini cannot
    // touch Turing-only XVE offsets on another architecture.
    if rebar_setting.is_some() && !txini::RebarRoute::family_supported(asset_family(g.device_id)) {
        info!(
            "REBAR: REFUSED before write - 10de:{:04x} has no ReBAR-capable asset family \
             (Turing/Ampere/Ada only; Pascal/Volta/Maxwell and unknown families lack the \
             PCIe ReBAR capability / NVIDIA ReBAR register map); zero ReBAR writes",
            g.device_id
        );
        if !rebar_then_tx {
            tx::handoff_out(&pci);
            return CardOutcome::Attempted;
        }
        info!("REBAR: zero ReBAR writes; continuing without the ReBAR arm (normal TX family checks still apply)");
        rebar_setting = None;
    }
    let mut rebar_gop_seen = false;
    let mut rebar_initial_attrs: Option<Option<u64>> = None;

    if matches!(rebar_setting, Some(txini::RebarSetting::Read)) {
        info!("TX: rebar read arm - rung 0: read-only rebar-face probe (config side proven, MMIO side experimental; hang there = the isolation answer)");
        tx::probe_rebar_reads(&pci, &gpu);
        if !rebar_then_tx {
            tx::handoff_out(&pci);
            return CardOutcome::Attempted;
        }
        info!(
            "REBAR-READ: probe complete with ZERO rebar writes; rebar_then_tx armed - \
             falling through to the unchanged unlock transaction (fresh claim inside)"
        );
    }

    if matches!(rebar_setting, Some(txini::RebarSetting::Scan)) {
        // No non-D0 entry refusal here: on Z170-A the S4 resume boot must
        // replay the same BAR configuration to start Windows; the scan arm
        // restores the pre-scan register values before falling through.
        let Some(rebar_handle) = g.handle else {
            info!("REBAR-SCAN: raw-config target has no PciIo handle - arm refused (zero writes)");
            return CardOutcome::NotAttempted;
        };
        info!("TX: rebar scan arm - 0x610 field-encoding sweep + cap-mirror write probe (claim+SBR window, zero BAR-assignment writes; recovery = power-off)");
        match crate::tx_detach::detach_and_claim(rebar_handle) {
            Ok(claim) => {
                rebar_gop_seen = claim.target_gop_seen;
                rebar_initial_attrs = Some(claim.initial_attrs);
                info!("REBAR-SCAN: claimed (GOP off, screen dark by design)");
                // SBR is BUILT INTO every rebar arm since 2026-11-25: the
                // XVE page is reset-gated, so the claim window without the
                // reset is not a usable shape (11-22 lesson). The old
                // claim-only ablation rung retired with the sbr_gpu arm.
                let baseline = claim.baseline.clone();
                let sbr_outcome = revive::sbr_gpu_in_transaction(&gpu, &baseline);
                let sbr_ok = sbr_outcome != revive::SbrOutcome::Failed;
                if sbr_ok {
                    match sbr_outcome {
                        revive::SbrOutcome::Verified => {
                            info!("REBAR-SCAN: SBR complete, device verified alive")
                        }
                        revive::SbrOutcome::Skipped => {
                            info!("REBAR-SCAN: SBR skipped (no parent bridge/topology) - device untouched, continuing")
                        }
                        revive::SbrOutcome::Failed => unreachable!(),
                    }
                    if tx::run_rebar_fieldscan(&gpu) {
                        info!("SELECTOR RESULT: field sweep complete - see REBAR-SCAN lines above");
                    } else {
                        info!("REBAR-SCAN: field sweep aborted before any write - no scan result");
                        drop(claim);
                        tx::handoff_out(&pci);
                        return CardOutcome::Attempted;
                    }
                } else {
                    info!("REBAR-SCAN: SBR left the device unverifiable - halting without chain-load (power off completely, remove the stick, boot normally)");
                    logging::finish();
                    loop {
                        boot::stall(core::time::Duration::from_millis(500));
                    }
                }
                drop(claim);
                if rebar_then_tx {
                    info!("REBAR-SCAN: rebar_then_tx armed - scan state restored, falling through to the unlock transaction (fresh claim inside)");
                } else {
                    tx::handoff_out(&pci);
                    return CardOutcome::Attempted;
                }
            }
            Err(e) => {
                info!("REBAR-SCAN: claim failed ({e:?}) - refusing to touch a firmware-bound card; handing off untouched");
                tx::handoff_out(&pci);
                return CardOutcome::Attempted;
            }
        }
        if !rebar_then_tx {
            return CardOutcome::Attempted;
        }
    }

    // Stage A platform preflight (2026-12): read-only, BEFORE claim/SBR.
    // It parses the config-space bridge windows (authoritative) plus the
    // ACPI _CRS (hint), computes the demand the advertisement creates and
    // the fitting rung, and logs PLATFORM-* lines. It never changes the
    // requested pair (rebar_fit/its enforce arm were removed 2026-12-16;
    // fit detection is always on and read-only). rebar_force is the
    // separate master override: ignore all rebar risk guards and force
    // the plain Stage A XVE pair write on the current config.
    let auto_rebar = matches!(rebar_setting, Some(txini::RebarSetting::Auto));
    let mut rebar_pair = match rebar_setting {
        Some(txini::RebarSetting::Pair { select, advertise }) => Some((select, advertise)),
        _ => None,
    };

    // No non-D0 entry refusal on the ReBAR arm: on Z170-A the S4 resume
    // boot (and any fast-startup handoff) must end with the same BAR
    // configuration the hibernated Windows expects, otherwise Windows
    // cannot boot. The pair/placement therefore always runs; the unlock
    // transaction's own PM preflight still forces D0 when it is armed.
    //
    // `rebar = auto`: resolution is read-only; failure drops the arm with
    // zero writes (explicit pair/fb_gb stays manual).
    if auto_rebar {
        rebar_pair = resolve_rebar_auto(&gpu, g);
        if rebar_pair.is_none() && !rebar_then_tx {
            info!("REBAR-AUTO: skipping the rebar-only arm - handing off without GPU writes");
            tx::handoff_out(&pci);
            return CardOutcome::Attempted;
        }
    }

    // 0/0 is the ini spelling for "skip the whole arm" - there is no pair
    // to plan, so let the existing no-write arm run unchanged.
    let mut rebar_preflight: Option<platform::PreflightVerdict> = None;
    if let Some((select, advertise)) = rebar_pair.filter(|&(s, a)| s != 0 || a != 0) {
        let turing = asset_family(g.device_id).map(tx::family_is_turing).unwrap_or(false);
        rebar_preflight = Some(platform::preflight(&pci, g, select as u8, advertise as u8, turing));
    }

    // rebar_then_tx (2026-11-24): run the rebar pair AND the full unlock
    // transaction in one boot. The pair lands inside the claim+SBR window
    // (same as the rebar-only flow), the claim is released, and control
    // FALLS THROUGH the rebar if-block to the transaction below - which
    // re-claims fresh. Turing's unlock chain skips FLR (FEAT PLM does not
    // survive it), so nothing in the transaction resets the pair away; the
    // SS selectors + the 32G window land together at the handoff.
    // Declared here so the flag survives past the rebar if-block's match
    // scope (the fall-through must cross it).
    // Seed for the TX claim: the combined rebar_then_tx flow detaches for
    // the pair and (as of 2026-12-16) skips the intermediate native-GOP
    // rebuild, so the transaction claim must still remember that the target
    // owned a console child - otherwise issue #261's guard skips the TX
    // tail rebuild and the handoff stays dark.
    // Verified pair for a post-FLR re-apply on TU11x: that standard flow
    // runs a clean FLR which resets the XVE ReBAR advertisement/selection,
    // unlike the tu10x no-FLR chain.
    let mut rebar_verified_pair: Option<(u32, u32, txini::RebarRoute)> = None;
    let requested_route = config::rebar_route();
    let mut rebar_route = requested_route;
    let mut route_fallbacks: &'static [txini::RebarRoute] = &[];
    let mut route_label = rebar_route_label(requested_route);
    // 40-series (AD10x) reverse ordering and route guard: the default Ada
    // payload opens FEAT_PLM + XVE_PLM + RECONFIG_PLM + FEAT_PLM_0 + XVE_D4/D0_PLM inside the
    // V67 transaction, so the XVE pair cannot be written before the unlock
    // (host writes are PLM-gated until XVE_PLM opens); host CYA/CFG writes
    // are ignored on Ada and the default payload leaves CYA/CFG stock.
    // Defer the active arm into the transaction's post-FLR tail instead of
    // running the 16-30-series pre-TX ReBAR arm here.
    let rebar_ada40 = asset_family(g.device_id) == Some("ad102");
    let mut ada_post_unlock_rebar: Option<(u32, u32, txini::RebarRoute)> = None;
    let mut rebar_pre_arm_skipped = false;
    if let Some((select, advertise)) = rebar_pair.filter(|&(s, a)| s != 0 || a != 0) {
        // Issue #495 pre-claim gate: when Stage A's host-aperture plan is
        // fits=false with limit=NoAbove4G (all EFI/_CRS pools end below 4G,
        // demand is above 4G), Stage B cannot place the aperture either.
        // Claiming + SBR only to refuse afterwards still resets/disconnects
        // the sibling functions and can wedge the final chain reconnect.
        // Skip the whole ReBAR arm before any GPU touch instead. Conservative
        // exceptions: rebar_force, operator rebar_place_at pins, and a DXE
        // GCD free-MMIO descriptor reaching above 4G (gcd_escape_possible).
        if !rebar_force {
            let pinned = config::rebar_place_at_for(g).is_some();
            if let Some(v) = rebar_preflight {
                if reswin::plan::preclaim_skip(v.os_plan.as_ref(), pinned, v.gcd_escape_possible) {
                    info!(
                        "REBAR: SKIPPED before claim - host aperture cannot host demand {} MiB \
                         (fits=false limit=NoAbove4G, no GCD escape, no pin); zero claim/SBR/rebar \
                         writes (issue #495: Stage B refusal after SBR would still reset siblings)",
                        v.demand >> 20
                    );
                    if !rebar_then_tx {
                        info!("REBAR: pre-claim skip - rebar-only arm hands off with zero GPU surgery");
                        tx::handoff_out(&pci);
                        return CardOutcome::Attempted;
                    }
                    info!("REBAR: zero ReBAR writes; continuing the combined run with the unlock transaction only");
                    rebar_pre_arm_skipped = true;
                }
            }
        }
        if !rebar_pre_arm_skipped {
            #[cfg(feature = "tx")]
            let rebar_cap_armed = config::rebar_cap().is_some();
            #[cfg(not(feature = "tx"))]
            let rebar_cap_armed = false;
            let (resolved_route, resolved_fallbacks) = resolve_rebar_route_auto(
                requested_route,
                asset_family(g.device_id),
                rebar_cap_armed,
                &pci,
            );
            rebar_route = resolved_route;
            route_fallbacks = resolved_fallbacks;
            route_label = rebar_route_label(resolved_route);
        }
        if !rebar_pre_arm_skipped
            && rebar_route == txini::RebarRoute::Config
            && !asset_family(g.device_id).map(tx::family_is_turing).unwrap_or(false)
        {
            info!(
                "REBAR: REFUSED before write - rebar_route = config (Turing config-space 0x610/0xbbc/0xbc0 override) requires a Turing family; zero writes"
            );
            if !rebar_then_tx {
                tx::handoff_out(&pci);
                return CardOutcome::Attempted;
            }
            info!("REBAR: zero ReBAR writes; continuing the combined run with the unlock transaction only");
            rebar_pre_arm_skipped = true;
        }
        if !rebar_pre_arm_skipped && rebar_route == txini::RebarRoute::Sec2Cfg {
            info!(
                "REBAR: REFUSED before write - rebar_route = sec2_cfg (Ada SEC2 CYA/CFG payload backend) is not enabled in this build: it requires a pinned SHA-256 falcgen bar1 payload asset plus explicit hardware gating; host CYA/CFG writes are never attempted; zero writes"
            );
            if !rebar_then_tx {
                tx::handoff_out(&pci);
                return CardOutcome::Attempted;
            }
            info!("REBAR: zero ReBAR writes; continuing the combined run with the unlock transaction only");
            rebar_pre_arm_skipped = true;
        }
        if !rebar_pre_arm_skipped && rebar_ada40 {
            if !rebar_route.supported_by_ada_default_payload() {
                info!(
                    "REBAR: REFUSED before write - rebar_route = {} is unsupported on \
                     40-series (AD10x) with the default FEAT_PLM+XVE_PLM+RECONFIG_PLM+FEAT_PLM_0+XVE_D4_PLM+XVE_D0_PLM payload: \
                     only the XVE pair route is validated after Ada unlock (host CYA/CFG \
                     writes are ignored; config/ECAM not validated there); use rebar_route = \
                     xve_pair (the default). Zero ReBAR writes",
                    route_label
                );
                if !rebar_then_tx {
                    tx::handoff_out(&pci);
                    return CardOutcome::Attempted;
                }
                info!(
                    "REBAR: zero ReBAR writes; continuing the combined run with the 40-series \
                     unlock transaction only (set rebar_route = xve_pair to enable ReBAR)"
                );
                rebar_pre_arm_skipped = true;
            } else if !rebar_then_tx {
                info!(
                    "REBAR: REFUSED before write - 40-series rebar-only (rebar_then_tx = false) \
                     cannot write the XVE pair: XVE_PLM is opened only by the default unlock \
                     payload, so the unlock-first combined flow is required; enable \
                     rebar_then_tx (default for active pair/auto arms). Zero ReBAR writes"
                );
                tx::handoff_out(&pci);
                return CardOutcome::Attempted;
            } else {
                info!(
                    "REBAR-DEFERRED: 40-series unlock-first ordering (XVE_PLM is PLM-locked \
                     until the default payload runs): deferring ReBAR to the transaction tail - \
                     unlock payload + FLR first, then claim-held SBR, unlock-survival readback, \
                     Stage B placement + XVE pair, native-GOP reconnect, unlock recheck, handoff \
                     (select={select}, advertise={advertise}, route {route_label})"
                );
                ada_post_unlock_rebar = Some((select, advertise, rebar_route));
                rebar_pre_arm_skipped = true;
            }
        }
        #[cfg(feature = "tx")]
        if !rebar_pre_arm_skipped
            && asset_family(g.device_id) == Some("ga102")
            && config::rebar_cap().is_some()
        {
            if rebar_route != txini::RebarRoute::XvePair || !rebar_then_tx {
                info!(
                    "REBAR: REFUSED before write - Ampere rebar_cap + active ReBAR pair requires \
                     rebar_route = xve_pair and rebar_then_tx (post-FLR ordering: FLR + \
                     REBAR_CAP expansion must run before the pair); zero writes"
                );
                if !rebar_then_tx {
                    tx::handoff_out(&pci);
                    return CardOutcome::Attempted;
                }
                info!("REBAR: zero ReBAR writes; continuing the combined unlock transaction without the pair");
                rebar_pre_arm_skipped = true;
            } else {
                info!(
                    "REBAR-DEFERRED: Ampere rebar_cap + pair ordering (XVE_CFG_DCC cap expansion runs \
                     POST-FLR before the pair can select the expanded capability): deferring ReBAR to \
                     the transaction tail - FLR first, then POST-FLR REBAR_CAP expansion, then Stage B \
                     placement + XVE pair (select={select}, advertise={advertise}, route {route_label})"
                );
                ada_post_unlock_rebar = Some((select, advertise, rebar_route));
                rebar_pre_arm_skipped = true;
            }
        }
    }
    if let Some((rebar_idx, rebar_adv)) = rebar_pair.filter(|_| !rebar_pre_arm_skipped) {
        let Some(rebar_handle) = g.handle else {
            info!("REBAR: raw-config target has no PciIo handle - pair arm refused (zero writes)");
            return CardOutcome::NotAttempted;
        };
        info!(
            "TX: rebar pair arm (target size_idx {}, advertise field {}, route {}, SBR {}) - claiming first (11-22 discipline), NO FLR, NO post-write reset; recovery = power-off (0 = that side is NOT written)",
            rebar_idx, rebar_adv, route_label,
            if rebar_route.requires_sbr() { "built-in (legacy XVE route)" } else { "skipped (config-space route)" }
        );
        match crate::tx_detach::detach_and_claim(rebar_handle) {
            Ok(claim) => {
                rebar_gop_seen = claim.target_gop_seen;
                rebar_initial_attrs = Some(claim.initial_attrs);
                info!("REBAR: claimed (GOP off, screen dark by design from here to the Windows driver)");
                // Route reset policy: legacy BAR0/XVE routes need SBR because
                // the XVE page is reset-gated (11-22/11-25 lesson). The
                // config-space route never touches that page, so it must not
                // pulse SBR (MSI Z690/X299 GPU-SBR hangs, issue #558).
                let baseline = claim.baseline.clone();
                let sbr_ok = if rebar_route.requires_sbr() {
                    let sbr_outcome = revive::sbr_gpu_in_transaction(&gpu, &baseline);
                    let ok = sbr_outcome != revive::SbrOutcome::Failed;
                    if ok {
                        match sbr_outcome {
                            revive::SbrOutcome::Verified => info!(
                                "REBAR: SBR complete, device verified alive, config restored from claim baseline"
                            ),
                            revive::SbrOutcome::Skipped => info!(
                                "REBAR: SBR skipped (no parent bridge/topology) - device untouched, continuing"
                            ),
                            revive::SbrOutcome::Failed => unreachable!(),
                        }
                    } else {
                        info!("REBAR: SBR left the device unverifiable - halting without chain-load (power off completely, remove the stick, boot normally)");
                    }
                    ok
                } else {
                    info!(
                        "REBAR: SBR skipped by route policy (config-space route does not touch the reset-gated BAR0 XVE page)"
                    );
                    true
                };
                if sbr_ok {
                    // Stage B placement (2026-12-16, issue #335): BEFORE the
                    // pair, so the size-select write never creates an
                    // out-of-window decode - not even transiently. The pair
                    // runs INSIDE the saved placement transaction scope:
                    // witness or pair failure rolls the same saved config
                    // transaction back with verified readback (halt if the
                    // rollback cannot be verified), while a refusal before
                    // any write stays zero-write. Opt-in:
                    // `rebar_realloc = shift-only|best-effort|best-effort-with-reclaim|auto` or
                    // `rebar_place_at = <hex>/<hex>` (operator-pinned
                    // host-decode ceiling, implies best-effort).
                    // The arm plans/witnesses the OS demand = max(select,
                    // advertise-top); the pair still writes the requested
                    // select/advertise values.
                    let mut pair_result: Result<(), tx::TxError> = Ok(());
                    let mut route_used: Option<txini::RebarRoute> = None;
                    let mut pair_skipped = false;
                    let mut refused_before_write = false;
                    let mut rolled_back = false;
                    let mut placed_info: Option<(u64, bool)> = None;
                    if rebar_force {
                        info!(
                            "REBAR: FORCE - Stage B placement/expand bypassed (rebar_force \
                             ignores all rebar risk checks and forces the plain Stage A XVE \
                             pair write on the current BAR1 config)"
                        );
                        // rebar_force keeps its diagnostic semantics: force the
                        // selected route only, no post-write route fallback.
                        pair_result = tx::run_rebar_route_chain(
                            &gpu,
                            &pci,
                            rebar_idx,
                            rebar_adv,
                            rebar_route,
                            &[],
                            &mut route_used,
                        );
                    } else if rebar_idx != 0
                        && (config::rebar_realloc().is_some()
                            || config::rebar_place_at_for(g).is_some())
                    {
                        let realloc_mode = config::rebar_realloc()
                            .unwrap_or(txini::RebarRealloc::BestEffort);
                        let arm = rebar_place::run_arm(
                            &gpu,
                            g,
                            rebar_idx as u8,
                            rebar_adv as u8,
                            realloc_mode,
                            rebar_route.requires_sbr(),
                            || {
                                tx::run_rebar_route_chain(
                                    &gpu,
                                    &pci,
                                    rebar_idx,
                                    rebar_adv,
                                    rebar_route,
                                    route_fallbacks,
                                    &mut route_used,
                                )
                            },
                        );
                        match arm.outcome {
                            rebar_place::Outcome::InPlace => match arm.pair {
                                Some(Ok(())) => pair_result = Ok(()),
                                Some(Err(e)) => pair_result = Err(e),
                                None => {
                                    info!("REBAR: Stage B in-place arm did not invoke the pair - skipping (zero Stage B writes)");
                                    pair_skipped = true;
                                }
                            },
                            rebar_place::Outcome::Placed { base, expanded } => {
                                info!(
                                    "REBAR: Stage B placed the aperture (base {base:#x}, \
                                     expanded={expanded}) - pair ran inside the saved placement \
                                     transaction"
                                );
                                placed_info = Some((base, expanded));
                                match arm.pair {
                                    Some(Ok(())) => pair_result = Ok(()),
                                    Some(Err(e)) => pair_result = Err(e),
                                    None => {
                                        info!("REBAR: Stage B placed but returned no pair result - treating as failure");
                                        pair_skipped = true;
                                    }
                                }
                            }
                            rebar_place::Outcome::Refused => {
                                refused_before_write = true;
                                pair_skipped = true;
                                info!(
                                    "REBAR: Stage B placement refused this geometry - skipping the pair (the \
                                     unplaced select would decode outside the parent window and hard-hang \
                                     the handoff, issue #335); zero rebar writes this boot"
                                );
                            }
                            rebar_place::Outcome::RolledBack => {
                                rolled_back = true;
                                pair_skipped = true;
                                match arm.pair {
                                    Some(Err(e)) => {
                                        info!(
                                            "REBAR: pair failed ({e:?}) after Stage B placement - the \
                                             placement transaction was rolled back and verified; handing \
                                             off on the restored pre-dance config (no reset on this \
                                             path, power-off clears any partial pair write)"
                                        );
                                        info!(
                                            "SELECTOR RESULT: rebar pair FAILED - Stage B placement \
                                             rolled back and verified after the pair error"
                                        );
                                    }
                                    _ => {
                                        info!(
                                            "REBAR: Stage B placement failed after a write \
                                             (dance/witness) - the placement transaction was rolled \
                                             back and verified; pair skipped, handing off on the \
                                             restored pre-dance config"
                                        );
                                        info!(
                                            "SELECTOR RESULT: rebar pair SKIPPED - Stage B placement \
                                             rolled back and verified (handoff on restored pre-dance \
                                             config)"
                                        );
                                    }
                                }
                            }
                        }
                    } else {
                        // No Stage B arm: the plain Stage A pair writes on the
                        // current BAR1 config (0 on a side = that write is
                        // skipped; the ECAM route never carried an advertise
                        // field, so target=0 degrades to claim+SBR-only).
                        pair_result = tx::run_rebar_route_chain(
                            &gpu,
                            &pci,
                            rebar_idx,
                            rebar_adv,
                            rebar_route,
                            route_fallbacks,
                            &mut route_used,
                        );
                    }
                    match pair_result {
                        Ok(()) => {
                            if refused_before_write {
                                info!(
                                    "SELECTOR RESULT: rebar pair SKIPPED - Stage B placement refused the \
                                     geometry (zero rebar writes this boot; handoff unchanged)"
                                );
                            } else if pair_skipped || rolled_back {
                                // Logged in the arm match above; never claim a
                                // verified pair write or zero-write on rollback.
                            } else if rebar_then_tx {
                                // Combined default: the TX transaction follows
                                // and rebuilds the console at its tail. Do NOT
                                // rebuild here in between - rebar_gop_seen is
                                // seeded into the TX claim so the #261 guard
                                // still runs that tail rebuild (default
                                // reconnect = on; `reconnect = off` opts out).
                                let effective_route = route_used.unwrap_or(rebar_route);
                                if effective_route != rebar_route {
                                    info!(
                                        "REBAR-ROUTE-AUTO: effective route {:?} (fallback verified) recorded for any post-FLR re-apply",
                                        effective_route
                                    );
                                }
                                rebar_verified_pair = Some((rebar_idx, rebar_adv, effective_route));
                                let note = if config::reconnect_off() {
                                    "combined rebar_then_tx: intermediate console rebuild skipped; TX tail rebuild disabled (reconnect = off) - dark handoff"
                                } else {
                                    "combined rebar_then_tx: intermediate console rebuild skipped - the TX tail rebuilds the console after the transaction (reconnect default ON)"
                                };
                                info!("SELECTOR RESULT: rebar pair written and readback-verified - {note}");
                            } else {
                                // Rebar-only arm: `rebar_gop` is default-ON for
                                // active pair/auto arms (bright handoff);
                                // `rebar_gop = false` opts out.
                                let gop_reconnect = config::rebar_gop(rebar_setting);
                                info!(
                                    "SELECTOR RESULT: rebar pair written and readback-verified - {} before chaining",
                                    if gop_reconnect { "rebuilding the console GOP (bright handoff)" } else { "dark handoff" }
                                );
                                if gop_reconnect {
                                    if let Err(e) =
                                        crate::gop_native::recover(rebar_handle, gpu.pci, claim.initial_attrs)
                                    {
                                        info!("REBAR: native-GOP recovery failed ({e}) - chaining dark (Windows driver will re-enable the display)");
                                    }
                                }
                                #[cfg(feature = "tx")]
                                {
                                    let effective_route = route_used.unwrap_or(rebar_route);
                                    crate::acpi_wake::record_verified(
                                        g,
                                        asset_family(g.device_id),
                                        rebar_idx,
                                        rebar_adv,
                                        effective_route,
                                    );
                                }
                            }
                        }
                        Err(e) => {
                            if placed_info.is_some() {
                                info!(
                                    "REBAR: pair failed ({e:?}) after Stage B placement - the \
                                     placement transaction was already rolled back and verified; \
                                     handing off on the restored pre-dance config"
                                );
                            } else {
                                info!(
                                    "REBAR: pair failed ({e:?}) - no Stage B config write to roll \
                                     back; handing off with only the pair's own restore path (no \
                                     reset on this path, power-off clears any partial write)"
                                );
                            }
                        }
                    }
                } else {
                    logging::finish();
                    loop {
                        boot::stall(core::time::Duration::from_millis(500));
                    }
                }
                drop(claim);
                if rebar_then_tx {
                    info!("REBAR: rebar_then_tx arm - claim released, FALLING THROUGH to the full unlock transaction (fresh claim inside; tu10x skips FLR so the pair survives the chain, TU11x re-applies the pair after its clean post-Gen3 FLR)");
                    // Fall through: no handoff_out, and NOT the match-tail
                    // return below - control must leave this whole if-block
                    // to reach the transaction code. The flag escapes the
                    // match scope, so it is re-derived at the function level.
                } else {
                    tx::handoff_out(&pci);
                    return CardOutcome::Attempted;
                }
            }
            Err(e) => {
                info!("REBAR: claim failed ({e:?}) - refusing to write against a firmware-bound card (the 11-22 soft-lock class); handing off untouched");
                tx::handoff_out(&pci);
            }
        }
        if !rebar_then_tx {
            return CardOutcome::Attempted;
        }
        // rebar_then_tx: control reaches here having released the claim -
        // continue below into the asset prechecks and run_transaction.
    }

    // Per-family asset selection by PCI device ID - see asset_family.
    let dev = g.device_id;
    let Some(family) = asset_family(dev) else {
        info!("TX: device 10de:{dev:04x} has no asset family mapping - skipping");
        return CardOutcome::NotAttempted;
    };
    info!("TX: device 10de:{dev:04x} -> asset family '{family}'");

    // Stick-completeness precheck (field case: a localhost-built stick made
    // on a 40-series-only machine carries no ga10x assets, so a 30-series
    // card in a multi-GPU target machine is silently skipped with no
    // diagnosis). Name the missing family and the fix before the per-asset
    // loop turns Ok(None) into an unexplained skip.
    let booter_probe = tx::read_asset_fmt("\\booter_load_{}.bin", family);
    if matches!(booter_probe, Ok(None)) {
        info!(
            "TX: family '{family}' assets are NOT at this stick's volume root - this card \
would be skipped. Rebuild with: .\\make-usbroot.ps1 -Family all, then copy the CONTENTS of \
.\\usbroot (the maker's default -Out) to the stick root and keep EFI/BOOT/BOOTX64.EFI: a \
folder one level down is invisible to the loader (issues #139/#142)"
        );
        info!(
            "TX: card 10de:{dev:04x} NOT touched - asset set for family '{family}' absent, \
so no transaction was attempted and nothing was written"
        );
        return CardOutcome::NotAttempted;
    }

    // Assets: `Ok(None)` = the stick does not carry it (skip this card);
    // `Err` = present but unusable (empty / over the size cap / short read /
    // media pulled) - that must abort BEFORE anything is detached, never
    // degrade the run to the other write mode.
    macro_rules! must_asset {
        ($what:literal, $e:expr) => {
            match $e {
                Ok(v) => v,
                Err(()) => {
                    info!(concat!(
                        "TX: ", $what, " is present but unreadable (damaged stick or pulled media)",
                        " - aborting before any GPU interaction"
                    ));
                    return CardOutcome::NotAttempted;
                }
            }
        };
    }
    let booter = must_asset!("booter_load", tx::read_asset_fmt("\\booter_load_{}.bin", family));
    let boot_desc = must_asset!("gsp_boot_desc", tx::read_asset_fmt("\\gsp_boot_desc_{}.bin", family));
    let gsp_boot = must_asset!("gsp_boot", tx::read_asset_fmt("\\gsp_boot_{}.bin", family));
    let gsp_image = must_asset!("fwimage", tx::read_asset_fmt("\\fwimage_{}.bin", family));
    let stock_sig = must_asset!("fwsignature", tx::read_asset_fmt("\\fwsignature_{}.bin", family));
    // \v67-direct-ss.bin override (issues #17/#62): the family-pinned default
    // payload (TU10x: 12-write all-gates 91065d95… default, or the maker's
    // conservative historical 2-write ss golden b0ec9029…; both are pinned
    // below) and the CMP-lineage direct-SS payload (de7288bc…, xrip
    // cmp50hx-unlock blobs/v67_payload.bin — the SAME word table the C
    // reference ran and PR #49's compat path verified on the #17 card)
    // differ byte-wise; everything else in the two chains is hash-identical
    // (booter image, gsp_boot slice, sec2_bl - issue #62 comment
    // 6514938280). This marker swaps ONLY the payload. Same strict
    // semantics as every other asset: present-but-unreadable aborts, it
    // never degrades to the family-pinned payload.
    // Pinned payload fnv1a32 per family (issue #341, 2026-12-14): the payload
    // is generated host-side by the assets tool and until now the loader could
    // not tell an official image from a foreign or corrupted one - #341's
    // stick shipped fnv 0x1e1ac00f where the pinned ga102 image is 0x0fe485ba
    // and the booter canary-rejected it (mbox0=0x47, EXCI INV_INS). Warn-only
    // by policy: custom payloads stay a supported debug path (falcgen lanes,
    // witness runs), so a mismatch logs loudly and the unlock continues -
    // read-back remains the only verdict. Pins mirror assets/src/manifest.rs
    // (update together with the payload patch tables).
    const FNV_GA102: u32 = 0x0fe4_85ba; // sha256 2a0aa1f8... (historical 1-write GA102 golden)
    const FNV_GA102_AON: u32 = 0x9601_0201; // sha256 632b6828... (default 44-write PLM-only all-AON golden)
    const FNV_AD102: u32 = 0xbb73_66d9; // sha256 703f922c... (FEAT_PLM+XVE_PLM+RECONFIG_PLM+FEAT_PLM_0+XVE_D4_PLM+XVE_D0_PLM default)
    const FNV_TU10X: u32 = 0xa3e4_9685; // sha256 91065d95... (12-write all-gates default)
    const FNV_TU10X_SS: u32 = 0xeaaa_cf5a; // sha256 b0ec9029... (historical 2-write ss-only)
    const FNV_TU11X: u32 = 0xe85c_5bef; // sha256 56e5addb... (standard four-gate golden: DEBUGCTRL/FLOORSWEEP/XVE_B/XP3G)
    const FNV_DIRECT_SS: u32 = 0xa672_ccc5; // sha256 de7288bc... (cmp50hx lineage)
    const FNV_CMP_GEN3: u32 = 0xab0614e5; // sha256 237cb5b0... (falcgen --gate cmp40hx)
    #[derive(Clone, Copy)]
    enum PayloadPin {
        Single { label: &'static str, fnv: u32 },
        Ga102,
        Tu10x,
    }
    let (v67, v67_pinned) = if cmp_fuse_plan.is_some() {
        // CMP 40HX default: use the falcgen TU10x six-write --gate cmp40hx full-unlock (SS+gen3) payload. It is a
        // separate asset from both the family payload and \v67-direct-ss.bin
        // so the default path stays byte-for-byte untouched. Missing,
        // unreadable or hash-mismatched payloads refuse before any GPU touch.
        if family != "tu10x" {
            info!("CMP-FUSE: REFUSED - family '{family}' is not tu10x; zero writes, card skipped");
            return CardOutcome::NotAttempted;
        }
        match tx::read_asset("\\v67-cmp40hx-gen3.bin") {
            Ok(Some(v)) => {
                if !cmp_fuse_core::payload_sha256_matches(&v) {
                    info!(
                        "CMP-FUSE: REFUSED - \\v67-cmp40hx-gen3.bin is {} bytes but does not match the pinned SHA-256 237cb5b0... (falcgen synth --gate cmp40hx; alias cmp-gen3); zero writes, card skipped",
                        v.len()
                    );
                    return CardOutcome::NotAttempted;
                }
                info!(
                    "CMP-FUSE: PAYLOAD \\v67-cmp40hx-gen3.bin sha256=237cb5b0... bytes={} fnv1a32={:#010x} (falcgen --gate cmp40hx full-unlock SS+gen3 six-write payload: FEAT_PLM open + DEBUGCTRL_PLM/XVE_B_PLM/XP3G_PLM0 open + WPR2 down; loader writes SS0/SS1 under FEAT_PLM and leaves it open for keep-open handoff; FLOORSWEEP_PLM not opened)",
                    v.len(),
                    FNV_CMP_GEN3
                );
                (Some(v), Some(PayloadPin::Single { label: "cmp40hx-gen3", fnv: FNV_CMP_GEN3 }))
            }
            Ok(None) => {
                info!("CMP-FUSE: REFUSED - cmp_gen3 requires \\v67-cmp40hx-gen3.bin (falcgen --gate cmp40hx six-write full-unlock payload); missing on this stick - zero writes, card skipped");
                return CardOutcome::NotAttempted;
            }
            Err(()) => {
                info!("CMP-FUSE: REFUSED - \\v67-cmp40hx-gen3.bin is present but unreadable (damaged stick or pulled media) - aborting before any GPU interaction");
                return CardOutcome::NotAttempted;
            }
        }
    } else {
        match tx::read_asset("\\v67-direct-ss.bin") {
            Ok(Some(v)) => {
                // The direct-SS payload is the TU10x-lineage word table (xrip
                // cmp50hx-unlock). On any other family it is material
                // mismatch by construction - issue #151's lesson: refusing is
                // the only safe behavior, never feed it across die lines.
                if family != "tu10x" {
                    info!("TX: \\v67-direct-ss.bin is TU10x-only (family {family}) - refusing to mix die-keyed material, remove the marker");
                    return CardOutcome::NotAttempted;
                }
                (Some(v), Some(PayloadPin::Single { label: "direct-ss", fnv: FNV_DIRECT_SS }))
            }
            Ok(None) => {
                let pinned = match family {
                    "ga102" => Some(PayloadPin::Ga102),
                    "ad102" => Some(PayloadPin::Single { label: "ad102", fnv: FNV_AD102 }),
                    "tu10x" => Some(PayloadPin::Tu10x),
                    "tu11x" => Some(PayloadPin::Single { label: "tu11x", fnv: FNV_TU11X }),
                    _ => None,
                };
                let loaded = must_asset!("v67 payload", tx::read_asset_fmt("\\v67-{}-four-plm.bin", family));
                (loaded, pinned)
            }
            Err(()) => {
                info!("TX: \\v67-direct-ss.bin is present but unreadable (damaged stick or pulled media) - aborting before any GPU interaction");
                return CardOutcome::NotAttempted;
            }
        }
    };
    let bl = if tx::family_is_turing(family) {
        must_asset!("sec2_bl", tx::read_asset_fmt("\\sec2_bl_{}.bin", family))
    } else {
        None
    };
    let (Some(booter), Some(gsp_boot), Some(gsp_image), Some(stock_sig)) =
        (booter, gsp_boot, gsp_image, stock_sig) else {
        info!("TX: assets missing for family '{family}' (booter_load_*/gsp_boot_*/fwimage_*/fwsignature_*) - skipping");
        return CardOutcome::NotAttempted;
    };
    if let Some(v) = &v67 {
        // Payload identity in the log (2026-12-02): neither the round #6 nor
        // the round #7 log named which V67 bytes actually ran (round #6's
        // "mbox live sample" wording even came from an older loader build),
        // so a payload/deploy mix-up could not be ruled out after the fact.
        // Byte-wise FNV-1a 32 (0x811c9dc5 / 0x01000193), recomputable
        // host-side:
        //   python -c "h=0x811c9dc5
        //   for b in open('f','rb').read(): h=((h^b)*0x1000193)&0xffffffff
        //   print(hex(h))"
        let mut h: u32 = 0x811c_9dc5;
        for &b in v.iter() {
            h ^= b as u32;
            h = h.wrapping_mul(0x0100_0193);
        }
        info!(
            "TX: V67 present - unlock mode (family-specific write chain), payload {} bytes fnv1a32={:#010x}",
            v.len(),
            h
        );
        // The historical TU10x `ss` golden only opens FEAT_PLM/WPR2_HI and
        // leaves the 8-gate fuse-shadow block closed. TPC unlock/lock-back
        // (and the legacy reverse probe) require the all-gates 12-write
        // golden. The optional TPC-EDIT stage is the failure here: disable
        // only that stage and let the base SS unlock proceed on the legacy
        // payload. The probe arms still refuse before any GPU transaction
        // rather than firing the booter and failing at the post-boot gate
        // preflight.
        if family == "tu10x"
            && h == FNV_TU10X_SS
            && (tpc_edit_plan.is_some()
                || tpc_probe_plan.is_some()
                || wdata_probe_plan
                || devid_plan.is_some())
        {
            if tpc_edit_plan.is_some()
                && tpc_probe_plan.is_none()
                && !wdata_probe_plan
                && devid_plan.is_none()
            {
                info!(
                    "TX: TPC-EDIT disabled - payload is the historical TU10x ss 2-write golden (fnv1a32={h:#010x}, sha256 b0ec9029...) without the 8-gate fuse-shadow block; zero TPC MMIO writes, base SS unlock continues"
                );
                tpc_edit_plan = None;
            } else {
                info!(
                    "TX: REFUSED - payload is the historical TU10x ss 2-write golden (fnv1a32={h:#010x}, sha256 b0ec9029...); tpc_unlock/tpc_lock/tx-tpc-probe/tx-wdata-probe/devid_swap require the all-gates 12-write golden (fnv1a32={FNV_TU10X:#010x}, sha256 91065d95...); rebuild the stick with -Tu10xPayload all-gates / --tu10x-payload all-gates - zero GPU transaction, card skipped"
                );
                return CardOutcome::NotAttempted;
            }
        }
        match v67_pinned {
            Some(PayloadPin::Single { label, fnv }) if fnv == h => {
                info!("TX: payload fnv1a32={h:#010x} matches the pinned image ({label})");
            }
            Some(PayloadPin::Ga102) if h == FNV_GA102_AON => {
                info!("TX: payload fnv1a32={h:#010x} matches the pinned image (ga102 default 44-write PLM-only all-AON; sha256 632b6828...; #686 fix - readback is the per-boot verdict)");
            }
            Some(PayloadPin::Ga102) if h == FNV_GA102 => {
                info!("TX: payload fnv1a32={h:#010x} matches the pinned image (ga102 historical 1-write; sha256 2a0aa1f8...)");
            }
            Some(PayloadPin::Tu10x) if h == FNV_TU10X => {
                info!("TX: payload fnv1a32={h:#010x} matches the pinned image (tu10x all-gates 12-write)");
            }
            Some(PayloadPin::Tu10x) if h == FNV_TU10X_SS => {
                info!("TX: payload fnv1a32={h:#010x} matches the pinned image (tu10x ss 2-write historical; legacy FEAT_PLM+WPR2 unlock)");
            }
            Some(PayloadPin::Single { label, fnv }) => {
                log::warn!(
                    "TX: payload fnv1a32={h:#010x} != pinned image {fnv:#010x} ({label}) - PROVENANCE MISMATCH (foreign, corrupted or hand-edited payload; issue #341 shape) - continuing for debug, read-back is the only verdict"
                );
            }
            Some(PayloadPin::Ga102) => {
                log::warn!(
                    "TX: payload fnv1a32={h:#010x} != pinned GA102 images {FNV_GA102_AON:#010x} (default aon-all 44-write PLM-only) / {FNV_GA102:#010x} (historical 1-write) - PROVENANCE MISMATCH (foreign, corrupted or hand-edited payload; issue #341 shape) - continuing for debug, read-back is the only verdict"
                );
            }
            Some(PayloadPin::Tu10x) => {
                log::warn!(
                    "TX: payload fnv1a32={h:#010x} != pinned TU10x images {FNV_TU10X:#010x} (all-gates 12-write) / {FNV_TU10X_SS:#010x} (ss 2-write historical) - PROVENANCE MISMATCH (foreign, corrupted or hand-edited payload; issue #341 shape) - continuing for debug, read-back is the only verdict"
                );
            }
            None => {}
        }
    } else {
        info!("TX: NO V67 file - chain-replay mode (no unlock writes)");
    }
    if devid_plan.is_some() && v67.is_none() {
        info!("DEVID: REFUSED - devid_swap requires a V67 payload to open the fuse-shadow PLM gates (DEBUGCTRL_PLM/FUSE_OPT_PLM); chain-replay has no write chain; zero writes, card skipped");
        return CardOutcome::NotAttempted;
    }
    if tx::family_is_turing(family) && bl.is_none() {
        info!("TX: {} missing \\sec2_bl_{}.bin (WITH_LOADER FWSEC needs the generic falcon BL) - skipping", family, family);
        return CardOutcome::NotAttempted;
    }
    // Turing track enabled 2026-10-27 (user M3 go): the chain is the
    // cmp50hx-proven TU106 recipe - FWSEC BOOT_WITH_LOADER via the generic
    // falcon BL, BOOT_DIRECT booter fire, replay verdict mbox0==0 + WPR2.
    // First fire = chain-replay (no V67 at root) unless the payload file is
    // staged deliberately.
    let assets = tx::TxAssets {
        family,
        device_id: dev,
        booter,
        boot_desc,
        gsp_boot,
        gsp_image,
        stock_sig,
        v67,
        bl,
        cmp_fuse: cmp_fuse_plan,
        tpc_probe: tpc_probe_plan,
        tpc_edit: tpc_edit_plan,
        wdata_probe: wdata_probe_plan,
        devid: devid_plan,
    };
    // Size validation before ANY GPU interaction (issue #4.3): a damaged
    // stick must be refused here - the DMA copies use fixed windows.
    if let Err(e) = tx::validate_asset_sizes(&assets) {
        info!("TX: asset validation failed ({e:?}) - nothing was touched, chain-loading Windows");
        return CardOutcome::NotAttempted;
    }

    // Opt-in pre-transaction identity gate (see identity.rs). Absent
    // \tx-prom-sha256.txt = not configured, proceed exactly as before
    // (field-proven default). Present-but-refused = refuse here, before any
    // GPU interaction - this is NOT skip-class, the operator asked for a
    // check and it failed, so it is reported as not-attempted rather than
    // silently treated the same as "no supported assets".
    let identity = match identity::authorize(&pci) {
        identity::IdentityOutcome::NotConfigured => None,
        identity::IdentityOutcome::Verified(v) => Some(v),
        identity::IdentityOutcome::Refused => {
            info!("IDENTITY: gate configured (\\tx-prom-sha256.txt present) but refused (see above) - transaction skipped before any GPU interaction");
            return CardOutcome::NotAttempted;
        }
    };

    // \tx-agitate-only.txt (soft-lock family cross-review 2026-11-22,
    // issues #242/#278/#279): the full-surgery ZERO-GPU-write negative
    // control - detach + EXCLUSIVE claim + COMMAND writes + the DMA
    // allocations at the transaction's sizes + bridge BME + native-GOP
    // rebuild + reconnect all run; NOTHING touches BAR0 (no reset, no
    // FWSEC, no booter, no selectors, no canary, no FLR - and no emergency
    // FLR on the error path either). This is the control the field matrix
    // was missing: every earlier zero-write arm skipped the whole surgery,
    // so "zero-write boots / transaction freezes" could not separate
    // "the unlocked GPU's live state poisons the handoff" from "our UEFI
    // surgery poisons it". A freeze under this marker indicts the surgery;
    // a clean boot leaves the live GPU state as the remaining suspect.
    if config::fwsec_only() {
        info!("TX: fwsec-only arm present (marker or tx.ini) - the transaction stops after the FWSEC stage (no booter, no selectors, no FLR; issue #286 residue bracket)");
    }
    let agitate_stage = config::agitate_stage();
    if config::agitate_only() || agitate_stage.is_some() {
        match agitate_stage {
            Some(stage) => info!("TX: agitate stage arm present (tx.ini 'agitate_stage') - surgery-element ablation level {stage:?} instead of the transaction"),
            None => info!("TX: agitate-only arm present (marker or tx.ini) - full-surgery zero-write control instead of the transaction (see run_agitate_only's contract)"),
        }
        let mut agitate_bridge = None;
        let outcome = tx::run_agitate_only(&gpu, &assets, g.handle, &mut agitate_bridge, agitate_stage);
        match outcome {
            Ok(()) => {
                info!("SELECTOR RESULT: agitate-only control complete (zero GPU writes by contract)");
            }
            Err(e) => {
                info!("TX-AGITATE: control outcome: {e:?} (no emergency FLR - zero-write contract)");
            }
        }
        tx::handoff_out(&pci);
        return CardOutcome::Attempted;
    }

    #[cfg(not(feature = "tx"))]
    {
        // DIAG build: the payload/transaction machinery is not compiled in.
        // The agitate control above was the only GPU-touching branch this
        // binary carries, and it writes nothing to BAR0 by contract.
        info!("DIAG BUILD: transaction code is not compiled in - no unlock, no replay; the agitate control above was the only action this binary can take");
        tx::handoff_out(&pci);
        return CardOutcome::Attempted;
    }

    #[cfg(feature = "tx")]
    {
    // BridgeMaster guard slot: run_transaction fills it mid-transaction (after
    // WprMeta publication) and releases it on the clean success tail. On a
    // failure return the guard comes back still armed and THIS caller releases
    // it - but only after emergency_flr (post-reset, nothing can be in flight
    // through the bridges). Skip-class errors never reach the enable point, so
    // the slot is None there and the arms below do nothing.
    let mut bridge_master = None;
    let post_unlock_rebar = ada_post_unlock_rebar.map(|(select, advertise, route)| {
        tx::PostUnlockRebar {
            g,
            select,
            advertise,
            route,
        }
    });
    // Skip-class TX refusals return before the transaction's success-tail
    // console rebuild. In the combined rebar_then_tx flow the ReBAR pre-arm
    // has already detached the console and deliberately skipped its
    // intermediate native-GOP rebuild, so an early refusal must rebuild the
    // console here when that pre-arm actually saw a target GOP child;
    // otherwise the chain-load runs with no GOP handle (dark handoff,
    // observed 2027-01-01 on TU106 EBUSY after the ReBAR pair landed).
    // Non-ReBAR skip paths keep the historical dark-by-design handoff.
    fn recover_early_console(
        label: &str,
        pci_handle: Option<uefi::Handle>,
        pci: &pci::PciIo,
        rebar_gop_seen: bool,
        rebar_initial_attrs: Option<Option<u64>>,
    ) {
        if !rebar_gop_seen || config::reconnect_off() {
            return;
        }
        let Some(pci_handle) = pci_handle else {
            info!("{label}: raw-config target has no PciIo handle - native-GOP rebuild skipped");
            return;
        };
        info!("{label}: ReBAR pre-arm had detached the console and the TX transaction refused early - rebuilding native GOP before handoff");
        if let Err(e) = crate::gop_native::recover(pci_handle, pci, rebar_initial_attrs.flatten()) {
            info!("{label}: native-GOP recovery failed: {e} - console left to bootmgfw (a wrong reconnect is worse than none)");
        }
    }
    match tx::run_transaction(&gpu, &assets, g.handle, identity, &mut bridge_master, rebar_gop_seen, rebar_initial_attrs, rebar_verified_pair, post_unlock_rebar) {
        Ok(()) => {
            info!("SELECTOR RESULT: transaction complete");
            #[cfg(feature = "tx")]
            if let Some((s, a, r)) = rebar_verified_pair {
                crate::acpi_wake::record_verified(g, asset_family(g.device_id), s, a, r);
            }
            tx::handoff_out(&pci);
            CardOutcome::Attempted
        }
        // Already-open PLM = already unlocked or not cold: skip (success
        // class, gpu-unlock-ada da96e3f), definitely no FLR - it would wipe
        // a live unlock.
        Err(tx::TxError::EAlready) => {
            info!("TX: already unlocked / not cold (EALREADY) - skipped, nothing to unwind");
            recover_early_console("TX-EALREADY", g.handle, &pci, rebar_gop_seen, rebar_initial_attrs);
            tx::clear_bme_for_handoff(&pci, "TX-EALREADY");
            tx::handoff_out(&pci);
            CardOutcome::Attempted
        }
        // Detach / exclusive claim failed. This is skip-class: the card may
        // still be firmware- or driver-bound and no transaction started, so
        // no emergency FLR and no native-GOP rebind are permitted.
        Err(tx::TxError::EClaimFailed) => {
            info!("TX: detach/claim failed - transaction skipped, no failure FLR and no native-GOP recovery");
            tx::handoff_out(&pci);
            CardOutcome::Attempted
        }
        // The claim read cannot establish whether an unlock is already
        // present. Detach/claim and an optional pre-FLR may have happened;
        // do not add a failure reset merely because this read failed.
        Err(tx::TxError::EClaimUnreadable) => {
            info!("TX: claim PLM transport read failed - transaction skipped, no additional failure reset");
            recover_early_console("TX-CLAIM-UNREADABLE", g.handle, &pci, rebar_gop_seen, rebar_initial_attrs);
            tx::clear_bme_for_handoff(&pci, "TX-CLAIM-UNREADABLE");
            tx::handoff_out(&pci);
            CardOutcome::Attempted
        }
        // Warm entry with the require-D0 switch: nothing was written, the
        // card was not even reset - the clean "come back after a Restart"
        // outcome. No emergency FLR (FLR from a non-D0 state is exactly the
        // undefined case).
        Err(tx::TxError::EWarm) => {
            info!("TX: aborted on warm/resume entry before any GPU write - chain-loading unchanged Windows (use a Restart or cold boot)");
            recover_early_console("TX-EWARM", g.handle, &pci, rebar_gop_seen, rebar_initial_attrs);
            tx::handoff_out(&pci);
            CardOutcome::Attempted
        }
        // The cold-state guard refused: WPR2 was already initialized this power
        // cycle, i.e. a driver owned this card before we did. By here the card
        // has already been touched in CONFIG space - detach_and_claim ran first
        // (console drivers disconnected, IO|MEM|BME enabled through the COMMAND
        // register, config baseline captured) - but no MMIO register was
        // written and nothing was reset. No FLR: WPR2-up means a driver
        // initialized the card, and resetting it would be a state change we
        // would then have to reconstruct. The captured baseline is not restored
        // either; the handoff leaves it to the OS driver, which re-initialises
        // the function anyway. When the combined ReBAR pre-arm already detached
        // the console, rebuild native GOP anyway so the refusal is not a dark
        // handoff.
        Err(tx::TxError::EBusy) => {
            info!("TX: refused (EBUSY: WPR2 already initialized this power cycle) - config space touched + console detached by the claim, no MMIO write, no reset, baseline not restored");
            recover_early_console("TX-EBUSY", g.handle, &pci, rebar_gop_seen, rebar_initial_attrs);
            tx::clear_bme_for_handoff(&pci, "TX-EBUSY");
            tx::handoff_out(&pci);
            CardOutcome::Attempted
        }
        // The booter wedged on a starved read-type service doorbell, but the
        // payload's PLM write + the sel-3 release landed first (issue #286 tail
        // fix, \tx-tolerate-spin.txt). NO emergency FLR - it would wipe exactly
        // the unlock + release we are trying to hand to the OS. The booter sits
        // in a doorbell poll (no DMA in flight), so releasing BME is safe; the
        // OS driver resets SEC2 and re-runs its own FWSEC. Console rebuild as
        // on the failure path (the transaction disconnected GOP).
        Err(tx::TxError::ESpinTolerated) => {
            info!("TX: booter spin tolerated (\\tx-tolerate-spin.txt) - skipping the emergency FLR so the unlock + sel-3 service release survive into the OS; the wedged booter is left for the driver to reset");
            if let Some(bm) = bridge_master.as_mut() {
                bm.release();
                info!("TX: bridge BME restored (tolerated-spin handoff, no FLR)");
            }
            if !config::reconnect_off() {
                if let Some(handle) = g.handle {
                    if let Err(e) = crate::gop_native::recover(handle, pci, None) {
                        info!("TX-TOLERATE: native-GOP recovery failed: {e} - console left to bootmgfw (a wrong reconnect is worse than none)");
                    }
                } else {
                    info!("TX-TOLERATE: raw-config target has no PciIo handle - native-GOP rebuild skipped");
                }
            }
            tx::clear_bme_for_handoff(&pci, "TX-TOLERATE");
            tx::handoff_out(&pci);
            CardOutcome::Attempted
        }
        // Generic/hard failure: the field-proven path, now unconditional
        // (the opt-in \tx-stop-on-failure.txt STOP variant was retired
        // 2026-11-25 - zero field uptake across its lifetime): run
        // emergency_flr on this card, hand off, continue to the next card.
        Err(e) => {
            info!("TX: transaction failed: {e:?} - NOT retrying this session");
            // Field report (issue #74): on a TB4/USB4 eGPU the unwind FLR can
            // leave the function off the bus afterwards - Windows then shows
            // CM_PROB_PHANTOM, fans stop, and the only recovery measured on
            // that seat is an AC cycle of the enclosure. Say so, or the first
            // person to see it concludes the card is dead.
            info!("TX: recovery note: if this card sits in an eGPU enclosure and disappears from the bus after this failure, power-cycle the enclosure (PSU off ~30 s); an internal card needs a normal power cycle");
            // Failure unwind: FLR wipes our half-states (engine resets,
            // BCR, DMA queues) so the Windows driver gets a cold-boot card.
            // Bridge release only AFTER the FLR - post-reset nothing can be
            // in flight through the bridges, so clearing is exactly as safe
            // as on the success tail; clearing earlier would be an
            // uncontrolled write under possibly-live DMA (booter 0x89
            // family), and never clearing would carry our bus-master bits
            // into Windows (dirty-BME handoff shape, #3/#9). The old
            // tx_policy module pinned this ordering; it retired with the
            // STOP variant (single-decision enums with one value left).
            let flr_ok = tx::emergency_flr(pci);
            info!(
                "TX: emergency FLR readback {} (bridge release follows)",
                if flr_ok { "VERIFIED" } else { "UNVERIFIED - manual power cycle recommended" }
            );
            if let Some(bm) = bridge_master.as_mut() {
                bm.release();
                info!("TX: bridge BME restored after the failure FLR");
            }
            // Native-GOP rebuild on the failure path too (the 2026-11-30
            // operator question "emergency stop then no native-gop
            // recovery?"): the rebuild block inside tx runs only on the
            // success handoff, so every failure boot before this change
            // walked a dark handoff - on MUX laptops the measured cost is
            // the 100%-brightness lock (ad107-28e0/brightness-gop-skip-
            // OBSERVATION.md), and on CSM boards the rebuild IS the only
            // CSM-safe recovery (the generic ConnectController hangs,
            // #107 - never called here). The card is post-emergency-FLR =
            // the fresh-reset state GOP init expects, so this is the
            // native-like ordering. The rebuild's own axiom bounds it:
            // any internal failure keeps boot state and bootmgfw
            // self-establishes; `reconnect = off` still wins. The claim's
            // gop_seen/attrs context is gone here, so a hybrid-display
            // box pays the ~2s no-child attempt (issue #261: harmless
            // SUCCESS-without-child) - accepted over leaving the class
            // unrecovered. A non-ReBAR EBUSY refusal path stays dark on
            // purpose: no FLR, no MMIO write, the display engine never left
            // the boot-GOP state. (Combined rebar_then_tx early refusals
            // recover above through recover_early_console when the ReBAR
            // pre-arm detached the console.)
            if !config::reconnect_off() {
                if let Some(handle) = g.handle {
                    if let Err(e) = crate::gop_native::recover(handle, pci, None) {
                        info!("TX-FAIL: native-GOP recovery failed: {e} - console left to bootmgfw (a wrong reconnect is worse than none)");
                    }
                } else {
                    info!("TX-FAIL: raw-config target has no PciIo handle - native-GOP rebuild skipped");
                }
            }
            tx::clear_bme_for_handoff(&pci, "TX-FAIL");
            tx::handoff_out(&pci);
            CardOutcome::Attempted
        }
    }
    }
}
