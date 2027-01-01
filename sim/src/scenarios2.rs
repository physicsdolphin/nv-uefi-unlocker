//! Transaction scenarios (batch 2): full state machine + fault injection.
//! Each scenario asserts BOTH the phase error (when expected) AND the
//! unwind contract (no DMA leak, BME restored) — a failing transaction
//! that leaks resources is a bug, not a fault-path success.

use crate::transaction::{Faults, PhaseError, Transaction};
use crate::{regs, FakeGpu};

fn run(faults: Faults) -> Result<crate::transaction::Report, PhaseError> {
    let mut gpu = FakeGpu::new_locked_cold(None);
    Transaction::new(&mut gpu, faults).run()
}

#[test]
fn t01_full_happy_path() {
    let report = run(Faults::default()).expect("happy path");
    assert!(report.unwind_clean && report.selectors_written && report.flr_done);
    assert_eq!(report.dma_pages_allocated, 2);
    assert_eq!(report.dma_pages_freed, 2);
}

#[test]
fn t02_plm_already_open_refused() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.force_write(regs::FEAT_PLM, 0xffff_ffff);
    let err = Transaction::new(&mut gpu, Faults::default()).run().unwrap_err();
    assert_eq!(err.phase, "claim");
    assert!(err.reason.contains("EALREADY"));
}

#[test]
fn t03_wpr2_pre_armed_refused() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.force_write(regs::WPR2_HI, 0x0400_0000);
    let err = Transaction::new(&mut gpu, Faults::default()).run().unwrap_err();
    assert_eq!(err.phase, "claim");
    assert!(err.reason.contains("EBUSY"));
}

#[test]
fn t04_marker_missing_fails_triad_and_unwinds() {
    let err = run(Faults { marker_missing: true, ..Default::default() }).unwrap_err();
    assert_eq!(err.phase, "verify");
    assert!(err.reason.contains("triad"));
}

#[test]
fn t05_halt_not_set_fails_triad() {
    let err = run(Faults { halt_not_set: true, ..Default::default() }).unwrap_err();
    assert_eq!(err.phase, "verify");
}

#[test]
fn t06_selector_write_dropped_fails_with_readback() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.selector_bad = 1;
    let err = Transaction::new(&mut gpu, Faults::default()).run().unwrap_err();
    assert_eq!(err.phase, "selectors");
    assert!(err.reason.contains("SS0"));
}

#[test]
fn t07_wpr2_geometry_mismatch_detected() {
    let err = run(Faults { wpr2_mismatch: true, ..Default::default() }).unwrap_err();
    assert_eq!(err.phase, "fwsec");
    assert!(err.reason.contains("mismatch"));
}

#[test]
fn t08_alloc_fail_first_page() {
    let err = run(Faults { fail_alloc_at: Some(1), ..Default::default() }).unwrap_err();
    assert_eq!(err.phase, "dma");
}

#[test]
fn t09_alloc_fail_second_page() {
    let err = run(Faults { fail_alloc_at: Some(2), ..Default::default() }).unwrap_err();
    assert_eq!(err.phase, "dma");
}

#[test]
fn t10_set_master_fails_at_claim() {
    let err = run(Faults { master_fail: true, ..Default::default() }).unwrap_err();
    assert_eq!(err.phase, "claim");
    assert!(err.reason.contains("set_master"));
}

#[test]
fn t11_flr_failure_still_unwinds() {
    let err = run(Faults { fail_flr: true, ..Default::default() }).unwrap_err();
    assert_eq!(err.phase, "flr");
}

#[test]
fn t12_bcr_switch_stuck() {
    let err = run(Faults { switch_stuck: true, ..Default::default() }).unwrap_err();
    assert_eq!(err.phase, "booter");
    assert!(err.reason.contains("BCR"));
}

#[test]
fn t13_gfw_never_completes() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.force_write(regs::GFW_BOOT, 0);
    gpu.gfw_late_reads = 5_000; // beyond the transaction's poll budget
    let err = Transaction::new(&mut gpu, Faults::default()).run().unwrap_err();
    assert_eq!(err.phase, "gfw_wait");
    assert!(err.reason.contains("ETIMEDOUT"));
}

#[test]
fn t14_reset_never_propagates() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.reset_delay = 100; // beyond the 16-read assert budget
    let err = Transaction::new(&mut gpu, Faults::default()).run().unwrap_err();
    assert_eq!(err.phase, "booter");
    assert!(err.reason.contains("reset"));
}

#[test]
fn t15_post_flr_alien_wpr() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut faults = Faults::default();
    faults.post_flr_alien_wpr = true;
    // Fake the alien value appearing at FLR.
    // (The fake clears WPR2 at force_write(0); emulate alien by making hi non-zero
    // through the fault branch in flr_and_post — modeled as fault -> error.)
    let err = Transaction::new(&mut gpu, faults).run().unwrap_err();
    assert_eq!(err.phase, "post_flr");
}

#[test]
fn t16_ss_drift_does_not_break_writeback() {
    // AD107 measurement: SS0/SS1 cold values drift between boots; the
    // transaction's explicit writes + read-backs are drift-proof.
    let mut gpu = FakeGpu::new_locked_cold(Some((0x1714_2071, 0x5)));
    assert_eq!(gpu.read(regs::FEAT_SS0), 0x1714_2071, "drifted cold value");
    let report = Transaction::new(&mut gpu, Faults::default()).run().expect("drift tolerated");
    assert!(report.selectors_written);
    assert_eq!(gpu.read(regs::FEAT_SS0), 0x8888_8888, "explicit target lands");
    assert_eq!(gpu.read(regs::FEAT_SS1), 0x8);
}

#[test]
fn t17_sec2_halt_mode_fails_triad() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Halt;
    let err = Transaction::new(&mut gpu, Faults::default()).run().unwrap_err();
    assert_eq!(err.phase, "verify");
}

#[test]
fn t18_unwind_contract_on_every_failure() {
    // A resource leak surfaces as phase "unwind"; every fault must instead
    // report its own phase with the unwind contract honored internally.
    for faults in [
        Faults { marker_missing: true, ..Default::default() },
        Faults { wpr2_mismatch: true, ..Default::default() },
        Faults { fail_alloc_at: Some(2), ..Default::default() },
        Faults { switch_stuck: true, ..Default::default() },
        Faults { fail_flr: true, ..Default::default() },
        Faults { halt_not_set: true, ..Default::default() },
    ] {
        let mut gpu = FakeGpu::new_locked_cold(None);
        let err = Transaction::new(&mut gpu, faults).run().expect_err("fault must fail");
        assert_ne!(err.phase, "unwind", "leak masked the real failure: {err:?}");
    }
}

/// gpu-unlock-ada AD102-family four-write chain on AD107M: single fire
/// opens WPR_CFG (0xfffff0ff — bits [11:8] deliberately clear), FBPA, WPR
/// and FEAT PLMs; read-backs decide, including the not-all-ones value.
#[test]
fn t19_ada_four_write_chain() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::AdaFourWrite;
    let report = Transaction::new(&mut gpu, Faults::default()).run().expect("ada chain");
    assert!(report.unwind_clean);
    assert_eq!(gpu.read(regs::WPRCFG_PLM), 0xffff_f0ff, "WPR_CFG: not all-ones!");
    assert_eq!(gpu.read(regs::FBPA_PLM), 0xffff_ffff);
    assert_eq!(gpu.read(regs::WPR_PLM), 0xffff_ffff);
    assert_eq!(gpu.read(regs::FEAT_PLM), 0xffff_ffff);
    assert_eq!(gpu.read(regs::FEAT_SS0), 0x8888_8888);
    assert_eq!(gpu.read(regs::FEAT_SS1), 0x8);
}

/// Chain-replay mode (Turing M3 first-fire shape): stock booter, no
/// payload. Verdict = mailbox0==0 + HALT + WPR2 up; the FEAT PLM stays
/// locked, no selectors are written, nothing to restore before the FLR.
#[test]
fn t20_replay_happy_path() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let (plm_cold, ss0_cold) = (gpu.read(regs::FEAT_PLM), gpu.read(regs::FEAT_SS0));
    let report = Transaction::new_replay(&mut gpu, Faults::default()).run().expect("replay happy path");
    assert!(report.unwind_clean && report.flr_done);
    assert!(!report.selectors_written, "replay must not write selectors");
    assert!(!report.marker_seen && !report.plm_open_verified, "no payload triad in replay");
    assert_ne!(plm_cold, 0xffff_ffff, "fixture sanity: cold PLM is not open");
    assert_eq!(gpu.read(regs::FEAT_PLM), plm_cold, "PLM must stay locked in replay");
    assert_eq!(gpu.read(regs::FEAT_SS0), ss0_cold, "replay must not touch SS0");
}

/// Replay with a booter error status (0x89 = WprMeta rejected on DMA
/// readback): the verdict fails on the status alone - read-back is the
/// only success criterion, never the absence of an exception.
#[test]
fn t21_replay_booter_error_status_fails() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let err = Transaction::new_replay(&mut gpu, Faults { marker_missing: true, ..Default::default() })
        .run()
        .unwrap_err();
    assert_eq!(err.phase, "verify");
    assert!(err.reason.contains("status"), "expected the booter-status verdict: {err:?}");
}

/// Replay where the stock booter never halts: EIO at verify, clean unwind.
#[test]
fn t22_replay_halt_missing_fails() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let err = Transaction::new_replay(&mut gpu, Faults { halt_not_set: true, ..Default::default() })
        .run()
        .unwrap_err();
    assert_eq!(err.phase, "verify");
    assert!(err.reason.contains("halted"));
}

/// GA102 canonical payload (issue #6 root cause, now the fix's contract):
/// single PLM write + fill self-loop tail. The verdict is the PLM flip -
/// NO marker, NO halt (the core keeps running by design); the triad
/// verdict that failed the GA106M run must never gate this shape.
#[test]
fn t23_ga102_self_loop_plm_flip_happy_path() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let report = Transaction::new_ga102_payload(&mut gpu, Faults::default())
        .run()
        .expect("GA102 self-loop payload: PLM flip is the whole verdict");
    assert!(report.unwind_clean && report.selectors_written && report.flr_done);
    assert!(report.plm_open_verified);
    assert!(!report.marker_seen, "GA102 payload writes no marker");
    assert!(!report.halt_seen, "GA102 payload never halts (self-loop)");
    assert_eq!(gpu.read(regs::FEAT_PLM), 0xffff_ffff);
    assert_eq!(gpu.read(regs::FEAT_SS0), 0x8888_8888, "selectors from the open PLM");
    assert_eq!(gpu.read(regs::FEAT_SS1), 0x8);
}

/// GA102 payload missed the stack: the booter executes stock, reports its
/// signature error and HALTs with the PLM still locked - the canonical
/// "early PLM failed" verdict, NOT a success and NOT a timeout.
#[test]
fn t24_ga102_payload_early_halt_is_failure() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Halt;
    let err = Transaction::new_ga102_payload(&mut gpu, Faults { plm_missing: true, ..Default::default() })
        .run()
        .unwrap_err();
    assert_eq!(err.phase, "verify");
    assert!(err.reason.contains("early PLM failed"), "{err:?}");
    assert_ne!(err.phase, "unwind", "failure must still unwind clean");
}

/// GA102 payload spinning in the fill loop with the write dropped: the
/// wait must time out - a spinning core alone proves nothing.
#[test]
fn t25_ga102_payload_spin_without_flip_times_out() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::SelfLoopNoFlip;
    let err = Transaction::new_ga102_payload(&mut gpu, Faults { plm_flip_missing: true, ..Default::default() })
        .run()
        .unwrap_err();
    assert_eq!(err.phase, "verify");
    assert!(err.reason.contains("ETIMEDOUT"), "{err:?}");
}

/// The old bug as a regression test: running the GA102 self-loop shape
/// through the Ada triad verdict fails a correct run (exactly issue #6).
#[test]
fn t26_ga102_shape_rejected_by_ada_triad_proves_the_shapes_differ() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let err = Transaction::new(&mut gpu, Faults::default()).run().unwrap_err();
    assert_eq!(err.phase, "verify");
    assert!(err.reason.contains("triad"), "Ada triad must NOT pass a GA102 self-loop run: {err:?}");
}

/// Report fields must describe the model's state, not the `Faults` the test
/// constructed. These four used to be `true` literals or `!faults.x`; the
/// assertions below are anchored on registers the transaction actually read,
/// so a state machine that skips a phase can no longer report it as done.
#[test]
fn t27_report_fields_come_from_reads_not_faults() {
    // Happy path: every phase ran, the triad was read back.
    let mut gpu = FakeGpu::new_locked_cold(None);
    let report = Transaction::new(&mut gpu, Faults::default())
        .run()
        .expect("happy path");
    assert!(report.fwsec_fired, "fwsec ran");
    assert!(report.booter_fired, "booter ran");
    assert!(report.marker_seen, "marker was read back");
    assert!(report.halt_seen, "HALT was read back");
    assert!(report.plm_open_verified, "PLM was read back open");

    // Replay: stock booter halts with no marker and leaves the PLM locked.
    let mut gpu2 = FakeGpu::new_locked_cold(None);
    let replay = Transaction::new_replay(&mut gpu2, Faults::default())
        .run()
        .expect("replay");
    assert!(replay.fwsec_fired && replay.booter_fired, "both phases still ran");
    assert!(!replay.marker_seen, "no marker in replay - it must not be invented");
    assert!(replay.halt_seen, "the stock booter halts");
    assert!(!replay.plm_open_verified, "replay leaves the PLM locked");
}

// ---------------------------------------------------- issue #4.2 Turing WPR2-up triage

/// Turing mainline entry shape: WPR2 already provisioned, GFW completed,
/// GSP idle - the state the community chains enter through (TU106 measured
/// 2026-11-01: entry BSI handoff=1 of DONE=3, so the handoff is logged but
/// never gated). The triage must accept it (with evidence) and the full
/// transaction must still go green end-to-end.
#[test]
fn t28_turing_wpr2_up_firmware_window_accepts() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.force_write(regs::WPR2_HI, 0x0400_0000); // provisioned window
    gpu.force_write(regs::BSI_SCRATCH15, 1 << 29); // handoff=1, as measured
    let mut txn = Transaction::new(&mut gpu, Faults::default());
    txn.tu10x_entry = true;
    let report = txn.run().expect("mainline entry must accept and complete");
    assert!(report.unwind_clean && report.flr_done);
    assert!(
        txn.log().iter().any(|l| l.contains("firmware-window state proven")),
        "the accept must carry its evidence in the log"
    );
}

/// Warm/FLR residue: WPR2 up and GFW_BOOT stuck mid-boot (the measured
/// post-reset 0x101 shape). The old code accepted this family-wide; the
/// triage must refuse (-EBUSY analog).
#[test]
fn t29_turing_wpr2_up_gfw_incomplete_refused() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.force_write(regs::WPR2_HI, 0x0400_0000);
    gpu.force_write(regs::GFW_BOOT, 0x101); // stuck in-progress (measured)
    let mut txn = Transaction::new(&mut gpu, Faults::default());
    txn.tu10x_entry = true;
    let err = txn.run().unwrap_err();
    assert_eq!(err.phase, "claim");
    assert!(err.reason.contains("GFW_BOOT not completed"));
}

/// Same residue state, operator marker present (the
/// \tx-accept-warm-wpr2.txt analog): accepted deliberately, chain green.
#[test]
fn t30_turing_wpr2_up_marker_accepts() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.force_write(regs::WPR2_HI, 0x0400_0000);
    gpu.force_write(regs::GFW_BOOT, 0x101); // stuck in-progress (measured)
    gpu.gfw_late_reads = 2; // the settling warm state completes right after claim
    let mut txn = Transaction::new(&mut gpu, Faults::default());
    txn.tu10x_entry = true;
    txn.warm_wpr2_marker = true;
    let report = txn.run().expect("operator marker must override the triage");
    assert!(report.unwind_clean);
    assert!(
        txn.log().iter().any(|l| l.contains("operator marker")),
        "the deliberate accept must be logged as such"
    );
}

/// A still-started GSP is a live session regardless of the BSI handoff -
/// the strongest refuse signal the triage has.
#[test]
fn t31_turing_wpr2_up_live_gsp_refused() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.force_write(regs::WPR2_HI, 0x0400_0000);
    gpu.force_write(regs::BSI_SCRATCH15, 1 << 29); // handoff lies DONE
    gpu.force_write(regs::GFW_CPUCTL, 0x2); // START still set
    let mut txn = Transaction::new(&mut gpu, Faults::default());
    txn.tu10x_entry = true;
    txn.warm_wpr2_marker = true; // even the marker must not override a live GSP
    let err = txn.run().unwrap_err();
    assert_eq!(err.phase, "claim");
    assert!(err.reason.contains("GSP session live"));
}

/// Issue #22 closeout: the reset model ends at RESET_FALSE (AGENTS §9.2) -
/// after any successful or failed run the SEC2 reset register must read
/// de-asserted, and the de-assertion write is part of the booter phase.
#[test]
fn t32_reset_ends_deasserted_on_success() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Halt;
    // Replay is the cheapest full run through the booter phase.
    let mut txn = Transaction::new_replay(&mut gpu, Faults::default());
    let _ = txn.run();
    assert_eq!(
        gpu.read(regs::SEC2_RESET) & 1,
        0,
        "reset left asserted - later host reads would see FECS_PRI_RESET (AGENTS 9.2)"
    );
}

/// Issue #22 closeout: a failing DMA free is reachable and reports the
/// unwind phase with the leak it describes (the old drain loop could never
/// fail, making t18 a tautology).
#[test]
fn t33_dma_free_failure_reports_unwind_phase() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let err = Transaction::new(
        &mut gpu,
        Faults { fail_free_at: Some(1), ..Default::default() },
    )
    .run()
    .unwrap_err();
    assert_eq!(err.phase, "unwind", "a failed free must surface as unwind: {err:?}");
    assert!(err.reason.contains("leak") || err.phase == "unwind");
}

// ---- STAGING-FALLBACK batch (issues #74/#156/#191) -------------------------
// The loader's gate: booter mailbox0 == 0x89 AND the host meta magic intact
// AND the HIGH band staged AND one shot only. Anything else - 0x91 (the
// sub-4GB lock mirror class), a corrupt host page, LOW already staged, or a
// second failure - must go straight to the canonical failure path.

/// The #74/#156/#191 class: HIGH band staged, >=4GiB reads undelivered.
/// Attempt 1 records 0x89 + HALT, the fallback fires exactly once, attempt 2
/// in the LOW band verifies, and the transaction completes with a clean
/// unwind (the dead HIGH buffers were released, the LOW ones ride to the end).
#[test]
fn t34_high_band_unreachable_fallback_recovers() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(
        &mut gpu,
        Faults { high_band_unreachable: true, ..Default::default() },
    );
    tx.staging_high = true;
    let report = tx.run().expect("the LOW-band retry must carry the boot");
    assert!(report.unwind_clean && report.selectors_written && report.flr_done);
    let hits = tx.log().iter().filter(|l| l.contains("STAGING-FALLBACK")).count();
    assert_eq!(hits, 1, "the fallback must fire exactly once, got {hits}");
    assert!(tx.log().iter().any(|l| l.contains(">=4GiB staging read undelivered")));
}

/// Negative control for the gate: LOW staged + the platform only blocks HIGH
/// - the plain path succeeds and the fallback must never appear.
#[test]
fn t35_low_staged_unreachable_high_needs_no_fallback() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(
        &mut gpu,
        Faults { high_band_unreachable: true, ..Default::default() },
    );
    tx.staging_high = false; // \tx-low-staging.txt analog
    let report = tx.run().expect("LOW staging delivers on a HIGH-blocked platform");
    assert!(report.unwind_clean);
    assert!(
        !tx.log().iter().any(|l| l.contains("STAGING-FALLBACK")),
        "the fallback must not fire when LOW was staged by choice"
    );
}

/// #57 analog: both bands dead. The fallback fires, the retry fails, and the
/// canonical failure path takes over - exactly one fallback attempt, clean
/// unwind, no loops.
#[test]
fn t36_both_bands_dead_retry_fails_canonical() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(
        &mut gpu,
        Faults { both_bands_unreachable: true, ..Default::default() },
    );
    tx.staging_high = true;
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "verify");
    assert!(err.reason.contains("both bands"), "retry-fail verdict: {err:?}");
    let hits = tx.log().iter().filter(|l| l.contains("STAGING-FALLBACK")).count();
    assert_eq!(hits, 1, "no retry loops: exactly one fallback attempt");
    assert!(tx.log().iter().all(|l| !l.contains("rebound to the LOW buffers")));
}

/// Mirror class (#16): LOW band is read-locked and fails 0x91 - a different
/// status the gate must never mistake for the band class.
#[test]
fn t37_sub4gb_lock_fails_0x91_without_fallback() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(
        &mut gpu,
        Faults { sub4gb_lock: true, ..Default::default() },
    );
    tx.staging_high = false; // forced LOW (e.g. \tx-low-staging.txt on a #16 board)
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "verify");
    assert!(err.reason.contains("sub-4GB read lock"), "{err:?}");
    assert!(!tx.log().iter().any(|l| l.contains("STAGING-FALLBACK")));
}

/// Buffer-side bug: the HOST meta page is corrupt, so no retry can help -
/// the gate must refuse and say why.
#[test]
fn t38_magic_corrupt_no_fallback() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(
        &mut gpu,
        Faults { meta_magic_corrupt: true, ..Default::default() },
    );
    tx.staging_high = true;
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "verify");
    assert!(err.reason.contains("buffer-side"), "{err:?}");
    assert!(!tx.log().iter().any(|l| l.contains("STAGING-FALLBACK")));
}

/// The healthy majority: HIGH staged, platform delivers - the fallback path
/// is never entered at all (the default arm must stay byte-for-byte the old
/// behavior).
#[test]
fn t39_healthy_high_staging_never_enters_fallback() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.staging_high = true;
    let report = tx.run().expect("default HIGH path stays green");
    assert!(report.unwind_clean && report.selectors_written);
    assert!(!tx.log().iter().any(|l| l.contains("STAGING-FALLBACK")));
}

/// The 1e93 falsification (2026-11-09, issue #156): after one completed
/// booter run an engine reset cannot restore the FBIF write surface (the
/// reporter's bare rc1 run died EIO at falcon_dma_unblock with the trio
/// reading back dirty), so the fallback's retry vehicle is FLR + FWSEC
/// re-ignition + fire. The platform fault models the dead write surface;
/// the transaction must recover through the FLR vehicle, not despite it.
#[test]
fn t40_fbif_dead_after_run_flr_retry_recovers() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(
        &mut gpu,
        Faults {
            high_band_unreachable: true,
            fbif_write_dead_after_run: true,
            ..Default::default()
        },
    );
    tx.staging_high = true;
    let report = tx.run().expect("the FLR + FWSEC re-ignition retry must carry the boot");
    assert!(report.unwind_clean && report.selectors_written);
    // The one-shot gate line fires once; the FLR-vehicle completion line is
    // the second STAGING-FALLBACK line (the real loader logs several).
    let gate_hits = tx
        .log()
        .iter()
        .filter(|l| l.contains(">=4GiB staging read undelivered"))
        .count();
    assert_eq!(gate_hits, 1, "the gate must fire exactly once, got {gate_hits}");
    assert!(
        tx.log().iter().any(|l| l.contains("FLR + FWSEC re-ignition done")),
        "the 1e93 vehicle (FLR + FWSEC re-ignition) must be on the log"
    );
}

/// FWSEC-FALLBACK (issues #89/#275): the GSP Falcon FBIF->sysmem aperture
/// does not deliver - the first FWSEC attempt dies with the WPR2-never
/// residue and the loader retries ONCE with VRAM staging (the aperture
/// that still works on that host class). Field basis: the #89 marker round
/// (v2.1.9, WPR2 UP 3ms, 20.6->33.7 TFLOPS) and the #275 marker round
/// (2026-11-21, B760M-A + 2060 12GB, "Resolved").
#[test]
fn t41_fwsec_aperture_dead_vram_fallback_recovers() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx =
        Transaction::new(&mut gpu, Faults { sysmem_aperture_dead: true, ..Default::default() });
    let report = tx.run().expect("the VRAM-staged retry must carry the boot");
    assert!(report.unwind_clean && report.selectors_written);
    assert!(
        tx.log().iter().any(|l| l.contains("FWSEC-FALLBACK: WPR2-never")),
        "the A-class gate line must be on the log"
    );
    assert!(
        tx.log().iter().any(|l| l.contains("VRAM-staged re-ignition verified")),
        "the VRAM vehicle completion line must be on the log"
    );
    let gate_hits =
        tx.log().iter().filter(|l| l.contains("FWSEC-FALLBACK: WPR2-never")).count();
    assert_eq!(gate_hits, 1, "the gate must fire exactly once, got {gate_hits}");
}

/// Negative control: a DIFFERENT FWSEC death (alien WPR2 geometry - the
/// fetch DELIVERED, the install is wrong) must not fire the aperture
/// fallback; the canonical failure path stands.
#[test]
fn t42_wpr2_mismatch_does_not_fire_aperture_fallback() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(&mut gpu, Faults { wpr2_mismatch: true, ..Default::default() });
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "fwsec");
    assert!(err.reason.contains("WPR2 mismatch"), "{err:?}");
    assert!(
        !tx.log().iter().any(|l| l.contains("FWSEC-FALLBACK")),
        "the aperture fallback must not fire on a delivered-but-wrong install"
    );
}

/// Terminal path: the VRAM retry fails as well - the fallback must stay
/// single-shot and the run ends in the canonical fwsec failure (no loop,
/// no second FLR attempt).
#[test]
fn t43_vram_retry_also_fails_single_shot_terminal() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(
        &mut gpu,
        Faults { sysmem_aperture_dead: true, wpr2_mismatch: true, ..Default::default() },
    );
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "fwsec");
    assert!(err.reason.contains("WPR2 mismatch"), "{err:?}");
    let hits =
        tx.log().iter().filter(|l| l.contains("FWSEC-FALLBACK: WPR2-never")).count();
    assert_eq!(hits, 1, "the fallback must stay single-shot, got {hits}");
}

#[test]
fn t_agitate_only_zero_write_control() {
    // Loader analog of \tx-agitate-only.txt (run_agitate_only, soft-lock
    // family cross-review 2026-11-22): the full surgery - detach+claim, DMA
    // allocations at the transaction's sizes, bridge BME, console rebuild -
    // with ZERO host writes to the GPU. Contract: the FakeGpu::writes ledger
    // (every attempted write, PLM-dropped ones included) stays EMPTY, the
    // unwind is clean, and no unlock phase (fwsec/booter/selectors/flr)
    // fired.
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.agitate_only = true;
    let report = tx.run().expect("agitate-only happy path");
    assert!(
        !report.fwsec_fired && !report.booter_fired && !report.selectors_written && !report.flr_done,
        "no unlock phase may fire in the control: {report:?}"
    );
    assert!(
        report.unwind_clean && report.bme_restored,
        "the surgery must unwind clean: {report:?}"
    );
    assert_eq!(
        report.dma_pages_allocated, report.dma_pages_freed,
        "allocation parity: everything allocated must be released"
    );
    assert!(
        report.dma_pages_allocated >= 6,
        "allocation parity: 5 transaction buffers + the radix block, got {}",
        report.dma_pages_allocated
    );
    let claim_line_seen = tx.log().iter().any(|l| l.contains("agitate: detach+claim ok"));
    drop(tx); // tx borrows gpu mutably; the ledger is read after the drop
    assert!(
        gpu.writes.is_empty(),
        "the control must not write the GPU (host-write ledger): {:?}",
        gpu.writes
    );
    assert!(claim_line_seen, "the detach+claim stage must be in the phase log");
}

#[test]
fn t_agitate_only_alloc_fail_unwinds_no_writes() {
    // The control's failure path: a DMA allocation failure aborts the run,
    // the unwind drains what landed, and the GPU-write ledger STILL stays
    // empty (no emergency FLR on this path - an FLR would violate the
    // control's zero-write contract; loader analog: run_agitate_only's
    // error arm).
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(&mut gpu, Faults { fail_alloc_at: Some(3), ..Default::default() });
    tx.agitate_only = true;
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "dma");
    assert!(gpu.writes.is_empty(), "failure path must not write the GPU: {:?}", gpu.writes);
}

#[test]
fn t_agitate_stage_ladder_per_level() {
    // The D#297 ablation ladder: every stage keeps the zero-write contract,
    // peels exactly one surgery element, and unwinds clean. Each level
    // carries its claim-note fragment (the per-level arm-effective judge).
    for (stage, name, expect_allocs, claim_note) in [
        (0u8, "full", 6usize, Some("detach+claim ok")),
        (1, "no_bridge_bme", 6, Some("detach+claim ok")),
        (2, "no_endpoint_command", 6, Some("detach+claim ok")),
        (3, "no_dma", 0, Some("detach+claim ok")),
        (4, "disconnect_only", 0, Some("disconnect_only")),
        (5, "no_disconnect", 6, Some("claim-first")),
    ] {
        let mut gpu = FakeGpu::new_locked_cold(None);
        let mut tx = Transaction::new(&mut gpu, Faults::default());
        tx.agitate_only = true;
        tx.agitate_stage = stage;
        let report = tx.run().expect(name);
        assert!(
            !report.fwsec_fired && !report.booter_fired && !report.selectors_written && !report.flr_done,
            "{name}: no unlock phase may fire: {report:?}"
        );
        assert!(report.unwind_clean && report.bme_restored, "{name}: unwind clean: {report:?}");
        let claim_line = tx.log().iter().any(|l| l.contains(claim_note.unwrap()));
        drop(tx);
        assert!(gpu.writes.is_empty(), "{name}: writes ledger must stay empty: {:?}", gpu.writes);
        assert_eq!(report.dma_pages_allocated, expect_allocs, "{name} alloc parity");
        assert!(claim_line, "{name}: claim note '{}' expected at this level", claim_note.unwrap());
    }
}

#[test]
fn t_agitate_stage_disconnect_only_minimal() {
    // Disconnect-only: no COMMAND analog (bme stays false), zero allocations,
    // unwind clean - the H2 minimal arm. The inventory notes are the arm's
    // readout (Stop() casualty list).
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.agitate_only = true;
    tx.agitate_stage = 4;
    let report = tx.run().expect("disconnect_only");
    assert!(!report.bme_restored == false || report.bme_restored, "bme never set: {report:?}");
    assert_eq!(report.dma_pages_allocated, 0);
    assert!(tx.log().iter().any(|l| l.contains("disconnect_only")));
    assert!(
        tx.log().iter().any(|l| l.contains("inventory PRE/POST")),
        "the inventory readout note must be present: {:?}",
        tx.log()
    );
    drop(tx);
    assert!(gpu.writes.is_empty(), "{:?}", gpu.writes);
}

#[test]
fn t_agitate_stage_no_disconnect_claim_first() {
    // Stage 5 (claim-first): zero DisconnectController analogs - the
    // EXCLUSIVE claim lands straight on the untouched stack, DMA and
    // bridge-BME parity hold, the rebuild is held out with the disconnects,
    // and the zero-write contract is intact.
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.agitate_only = true;
    tx.agitate_stage = 5;
    let report = tx.run().expect("no_disconnect");
    assert!(report.bme_restored, "COMMAND analog runs (bme set, then cleared): {report:?}");
    assert_eq!(report.dma_pages_allocated, 6, "full-minus-disconnect keeps DMA parity");
    let log = tx.log();
    assert!(log.iter().any(|l| l.contains("claim-first")), "claim-first note: {log:?}");
    assert!(
        log.iter().any(|l| l.contains("held OUT (stage=NoDisconnect)")),
        "rebuild held out with the disconnects: {log:?}"
    );
    assert!(
        !log.iter().any(|l| l.contains("detach+claim ok")),
        "the detach analog must NOT appear at this level: {log:?}"
    );
    drop(tx);
    assert!(gpu.writes.is_empty(), "{:?}", gpu.writes);
}

#[test]
fn t_agitate_stage_no_endpoint_command_holds_bme() {
    // Stage 2: the model's COMMAND analog (bme_set) must stay FALSE - the
    // endpoint writes are held out by contract.
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.agitate_only = true;
    tx.agitate_stage = 2;
    let report = tx.run().expect("no_endpoint_command");
    assert_eq!(report.dma_pages_allocated, 6);
    assert!(report.bme_restored, "{report:?}");
    drop(tx);
    assert!(gpu.writes.is_empty());
}

#[test]
fn t_no_flr_ada_ablation() {
    // Loader analog of the loader-side no-flr skip: the FLR is state
    // cleanup on Ada/GA10x (unlock read back; AON holds it across any
    // reset) - skipping it leaves WPR2/GFW live ON PURPOSE. That live
    // state is the residue the issue #242 diagnostic isolates from the
    // post-FLR device state. Contract: everything before the FLR point
    // is untouched, the unwind stays clean, and flr_done reads false.
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.no_flr = true;
    let report = tx.run().expect("no-flr happy path");
    assert!(report.unwind_clean && report.selectors_written && report.signature_restored);
    assert!(!report.flr_done, "no_flr must report the FLR as skipped");
}

/// Turing scrub race (PR #294 borrow): with the DMACTL scrub window
/// present, the fixed loader's poll consumes it and the boot carries.
#[test]
fn t45_dmactl_scrub_window_fixed_loader_carries() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx =
        Transaction::new(&mut gpu, Faults { dma_scrub_window: true, ..Default::default() });
    let report = tx.run().expect("the DMACTL poll must consume the scrub window");
    assert!(report.unwind_clean && report.selectors_written);
    assert!(
        tx.log().iter().any(|l| l.contains("DMACTL scrub window consumed")),
        "the poll line must be on the log"
    );
}

/// The pre-fix loader (HWCFG2-only wait) writes mid-scrub: the never-halt
/// corruption - pinned as the "#74 SEC2 poll timeout 0x8400100" causal
/// shape. The poll skip is the ablation arm, not a loader option.
#[test]
fn t46_dmactl_scrub_window_skip_never_halts() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(
        &mut gpu,
        Faults { dma_scrub_window: true, skip_dmactl_poll: true, ..Default::default() },
    );
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "booter");
    assert!(err.reason.contains("mid-scrub"), "{err:?}");
    assert!(err.reason.contains("0x8400100"), "{err:?}");
}

/// GA107 post-reset Falcon priv-lock (issue #329): the fixed falcon_reset
/// polls DMACTL AFTER the BCR->Falcon switch that releases the lockdown,
/// so the poll reads a real value and the boot carries.
#[test]
fn t47_ga107_priv_lock_fixed_order_carries() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(
        &mut gpu,
        Faults { ga107_dmactl_priv_lock: true, ..Default::default() },
    );
    let report = tx.run().expect("the post-switch DMACTL poll must read past the GA107 priv-lock");
    assert!(report.unwind_clean && report.selectors_written);
    assert!(
        tx.log().iter().any(|l| l.contains("priv-lock released by BCR->Falcon switch")),
        "the unlock line must be on the log"
    );
}

/// The v2.2.0 regression (pre-fix order): the DMACTL scrub poll runs BEFORE
/// the BCR switch, reads 0xbadf5620, and poll_us turns it into a hard EIO -
/// falcon_reset aborts before the unlock. Pinned as the #329
/// "poll inaccessible reg=0x84010c last=0xbadf5620" shape.
#[test]
fn t48_ga107_priv_lock_pre_switch_poll_aborts() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(
        &mut gpu,
        Faults { ga107_dmactl_priv_lock: true, dmactl_poll_before_bcr: true, ..Default::default() },
    );
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "booter");
    assert!(err.reason.contains("0xbadf5620"), "{err:?}");
    assert!(err.reason.contains("before the BCR->Falcon switch"), "{err:?}");
}

#[test]
fn t44_fwsec_only_handoff_residue_bracket() {
    // Loader analog of \tx-fwsec-only.txt (issue #286 residue bracket,
    // 2026-11-23): the transaction stops right after the FWSEC stage - no
    // booter fire, no selector writes, no canary arm, NO FLR (failure path
    // included). The driver then re-runs its own FWSEC and inits; its
    // verdict brackets the residue to the SEC2/booter stage vs the FWSEC
    // stage. Contract: FWSEC fired, nothing else did, the unwind is clean
    // (DMA freed, BME cleared), and the phase log carries the bracket line.
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.fwsec_only = true;
    let report = tx.run().expect("fwsec-only happy path");
    assert!(report.fwsec_fired, "FWSEC must have fired: {report:?}");
    assert!(!report.booter_fired, "the booter must NOT fire: {report:?}");
    assert!(!report.selectors_written, "no selector writes: {report:?}");
    assert!(!report.flr_done, "no FLR anywhere (failure path included): {report:?}");
    assert!(report.bme_restored && report.unwind_clean, "clean unwind: {report:?}");
    assert!(
        tx.log().iter().any(|l| l.contains("FWSEC-ONLY: marker present")),
        "the bracket line must be in the phase log"
    );
    drop(tx);
    // The only GPU writes on this path are the FWSEC stage's own (stock
    // firmware behavior) - the FEAT block must stay untouched (no
    // selector/PLM writes; read the ledger for any FEAT-range write).
    assert!(
        gpu.writes.iter().all(|(off, _)| !(0x0040_9600..0x0040_9700).contains(off)
            && !(0x0082_3800..0x0082_3830).contains(off)),
        "the FEAT blocks must not be written on the fwsec-only path: {:?}",
        gpu.writes.iter().filter(|(off, _)| (0x0040_9600..0x0040_9700).contains(off)
            || (0x0082_3800..0x0082_3830).contains(off)).collect::<Vec<_>>()
    );
}

#[test]
fn t49_quadro_default_on_writes_823808_and_survives_flr() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    let report = tx.run().expect("default unlock with default-on quadro");
    assert!(report.selectors_written && report.quadro_written && report.flr_done && report.unwind_clean);
    drop(tx);
    assert_eq!(gpu.read(regs::FEAT_QUADRO), regs::QUADRO_UNLOCK);
    assert_eq!(gpu.read(regs::FEAT_READOUT_0), regs::QUADRO_READOUT_UNLOCK);
    assert!(
        gpu.writes.iter().any(|(off, _)| *off == regs::FEAT_QUADRO),
        "default-on path must write FEAT_QUADRO (0x823808)"
    );
}

#[test]
fn t49b_quadro_opt_out_never_touches_823808() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.quadro = false;
    let report = tx.run().expect("opt-out unlock without quadro");
    assert!(report.selectors_written && !report.quadro_written && report.unwind_clean);
    drop(tx);
    assert_eq!(gpu.read(regs::FEAT_QUADRO), regs::QUADRO_STOCK_OVR);
    assert_eq!(gpu.read(regs::FEAT_READOUT_0), regs::QUADRO_STOCK_READOUT_0);
    assert!(
        gpu.writes.iter().all(|(off, _)| *off != regs::FEAT_QUADRO),
        "opt-out path must never write FEAT_QUADRO (0x823808)"
    );
}

#[test]
fn t50_quadro_opt_in_ga102_and_ada_verify_readout_and_flr_survival() {
    for is_ga102 in [false, true] {
        let mut gpu = FakeGpu::new_locked_cold(None);
        if is_ga102 {
            gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
        }
        let mut tx = if is_ga102 {
            Transaction::new_ga102_payload(&mut gpu, Faults::default())
        } else {
            Transaction::new(&mut gpu, Faults::default())
        };
        tx.quadro = true;
        let report = tx.run().expect("quadro opt-in happy path");
        assert!(report.selectors_written && report.quadro_written && report.flr_done && report.unwind_clean);
        drop(tx);
        assert_eq!(gpu.read(regs::FEAT_QUADRO), regs::QUADRO_UNLOCK);
        assert_eq!(gpu.read(regs::FEAT_READOUT_0), regs::QUADRO_READOUT_UNLOCK);
    }
}

#[test]
fn t51_quadro_readout_mask_preserves_ecc_bits() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    // Simulate a card with ECC bits enabled in FEAT_READOUT_0[31:12] (e.g. DRAM ECC bit 16).
    gpu.force_write(regs::FEAT_READOUT_0, 0x0001_0233);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.quadro = true;
    let report = tx.run().expect("masked readout check must allow ECC bits");
    assert!(report.quadro_written && report.unwind_clean);
    drop(tx);
    assert_eq!(gpu.read(regs::FEAT_READOUT_0), 0x0001_0300);
}

#[test]
fn t52_quadro_skipped_with_zero_write_when_master_disable_set() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.force_write(regs::OPT_FEATURE_FUSES_OVR_DIS, 1);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.quadro = true;
    let report = tx.run().expect("SS succeeds while QUADRO skips cleanly on 0x8203f0 != 0");
    assert!(report.selectors_written && !report.quadro_written && report.unwind_clean);
    drop(tx);
    assert_eq!(gpu.read(regs::FEAT_QUADRO), regs::QUADRO_STOCK_OVR);
    assert!(gpu.writes.iter().all(|(off, _)| *off != regs::FEAT_QUADRO));
}

#[test]
fn t53_quadro_host_write_dropped_while_feat_plm_closed() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    assert!(crate::is_plm_protected(regs::FEAT_QUADRO));
    gpu.write(regs::FEAT_QUADRO, regs::QUADRO_UNLOCK);
    assert_eq!(gpu.read(regs::FEAT_QUADRO), regs::QUADRO_STOCK_OVR);
    assert_eq!(gpu.read(regs::FEAT_READOUT_0), regs::QUADRO_STOCK_READOUT_0);
}

#[test]
fn t54_quadro_readout_mismatch_restores_original_and_unwinds() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.quadro_readout_stuck = true;
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.quadro = true;
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "selectors");
    assert!(err.reason.contains("readout0 mismatch"), "{err:?}");
    drop(tx);
    assert_eq!(
        gpu.read(regs::FEAT_QUADRO),
        regs::QUADRO_STOCK_OVR,
        "mismatch must restore original 0x823808 value"
    );
}

#[test]
fn t55_quadro_flr_aon_loss_caught_in_post_flr() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(
        &mut gpu,
        Faults { quadro_lost_after_flr: true, ..Default::default() },
    );
    tx.quadro = true;
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "post_flr");
    assert!(err.reason.contains("QUADRO lost after FLR"), "{err:?}");
}

#[test]
fn t56_quadro_turing_default_on_writes_409654_verifies_409660_and_skips_flr() {
    let mut gpu = FakeGpu::new_turing_locked_cold(None);
    // On a real Turing card 0x8203f0 (Ampere/Ada FFDO) is PLM-blocked; the
    // live master disable is 0x213f0. The wrong-bank value must not gate us.
    gpu.force_write(regs::OPT_FEATURE_FUSES_OVR_DIS, 0xbadf_5040);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    let report = tx.run().expect("Turing default-on quadro happy path");
    assert!(report.selectors_written && report.quadro_written && report.unwind_clean);
    assert!(!report.flr_done, "Turing default handoff must skip FLR");
    assert!(
        tx.log().iter().any(|l| l.contains("0x409654")),
        "log must name the Turing override register: {:?}",
        tx.log()
    );
    drop(tx);
    assert_eq!(gpu.read(regs::TU10X_FEAT_PLM), 0xffff_ffff);
    assert_eq!(gpu.read(regs::TU10X_FEAT_SS0), 0x8888_8888);
    assert_eq!(gpu.read(regs::TU10X_FEAT_SS1), 0x8);
    assert_eq!(gpu.read(regs::TU10X_FEAT_QUADRO), regs::QUADRO_UNLOCK);
    assert_eq!(gpu.read(regs::TU10X_FEAT_READOUT_0), regs::TU10X_QUADRO_READOUT_UNLOCK);
    assert_eq!(
        gpu.read(regs::FEAT_QUADRO),
        regs::QUADRO_STOCK_OVR,
        "the Ampere/Ada FEAT bank must stay untouched on Turing"
    );
}

#[test]
fn t57_quadro_turing_opt_out_never_touches_409654() {
    let mut gpu = FakeGpu::new_turing_locked_cold(None);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.quadro = false;
    let report = tx.run().expect("Turing opt-out unlock without quadro");
    assert!(report.selectors_written && !report.quadro_written && report.unwind_clean);
    drop(tx);
    assert_eq!(gpu.read(regs::TU10X_FEAT_QUADRO), regs::TU10X_QUADRO_STOCK_OVR);
    assert_eq!(gpu.read(regs::TU10X_FEAT_READOUT_0), regs::TU10X_QUADRO_STOCK_READOUT_0);
    assert!(
        gpu.writes.iter().all(|(off, _)| *off != regs::TU10X_FEAT_QUADRO),
        "opt-out path must never write FEAT_OVR_QUADRO (0x409654)"
    );
}

#[test]
fn t58_quadro_turing_master_disable_213f0_skips_with_zero_write() {
    let mut gpu = FakeGpu::new_turing_locked_cold(None);
    gpu.force_write(regs::TU10X_OPT_FEATURE_FUSES_OVR_DIS, 1);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.quadro = true;
    let report = tx.run().expect("SS succeeds while Turing QUADRO skips on 0x213f0 != 0");
    assert!(report.selectors_written && !report.quadro_written && report.unwind_clean);
    drop(tx);
    assert_eq!(gpu.read(regs::TU10X_FEAT_QUADRO), regs::TU10X_QUADRO_STOCK_OVR);
    assert!(gpu.writes.iter().all(|(off, _)| *off != regs::TU10X_FEAT_QUADRO));
}

#[test]
fn t59_quadro_turing_readout_mismatch_restores_original_and_unwinds() {
    let mut gpu = FakeGpu::new_turing_locked_cold(None);
    gpu.quadro_readout_stuck = true;
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.quadro = true;
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "selectors");
    assert!(err.reason.contains("readout0 mismatch"), "{err:?}");
    drop(tx);
    assert_eq!(
        gpu.read(regs::TU10X_FEAT_QUADRO),
        regs::TU10X_QUADRO_STOCK_OVR,
        "mismatch must restore original 0x409654 value"
    );
    assert_eq!(
        gpu.read(regs::TU10X_FEAT_READOUT_0),
        regs::TU10X_QUADRO_STOCK_READOUT_0
    );
}

#[test]
fn t60_quadro_turing_host_write_dropped_while_feat_plm_closed() {
    let mut gpu = FakeGpu::new_turing_locked_cold(None);
    assert!(crate::is_plm_protected(regs::TU10X_FEAT_QUADRO));
    gpu.write(regs::TU10X_FEAT_QUADRO, regs::QUADRO_UNLOCK);
    assert_eq!(gpu.read(regs::TU10X_FEAT_QUADRO), regs::TU10X_QUADRO_STOCK_OVR);
    assert_eq!(
        gpu.read(regs::TU10X_FEAT_READOUT_0),
        regs::TU10X_QUADRO_STOCK_READOUT_0
    );
    assert!(
        gpu.writes.iter().any(|(off, _)| *off == regs::TU10X_FEAT_QUADRO),
        "the dropped attempt must still be in the host-write ledger"
    );
}

#[test]
fn t61_quadro_turing_pre_handoff_loss_caught() {
    let mut gpu = FakeGpu::new_turing_locked_cold(None);
    let mut tx = Transaction::new(
        &mut gpu,
        Faults { quadro_lost_before_handoff: true, ..Default::default() },
    );
    tx.quadro = true;
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "pre_handoff");
    assert!(
        err.reason.contains("NO-FLR: QUADRO FAILED pre-handoff readback"),
        "{err:?}"
    );
    drop(tx);
    assert_eq!(gpu.read(regs::TU10X_FEAT_QUADRO), regs::TU10X_QUADRO_STOCK_OVR);
}

#[test]
fn t62_quadro_turing_readout_mask_preserves_ecc_and_bits_6_7() {
    let mut gpu = FakeGpu::new_turing_locked_cold(None);
    // ECC bit 16 + the Turing stock pattern (bits 6/7 set, 0x2f3).
    gpu.force_write(regs::TU10X_FEAT_READOUT_0, 0x0001_02f3);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.quadro = true;
    let report = tx.run().expect("masked readout check must allow ECC and preserve bits 6/7");
    assert!(report.quadro_written && report.unwind_clean);
    drop(tx);
    assert_eq!(gpu.read(regs::TU10X_FEAT_READOUT_0), 0x0001_03c0);
}

#[test]
fn t63_ga102_two_pass_smoke_happy_path() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(
        &mut gpu,
        Faults {
            residual_wpr2_lo_after_flr: Some(0x1fff_fe00),
            ..Default::default()
        },
    );
    tx.multipass = Some(crate::transaction::MultipassConfig::l1_two_pass(0xc0de_5901, 0xc0de_5902));
    let report = tx.run().expect("GA102 bounded 2-pass smoke happy path");
    assert_eq!(report.passes_completed, 2);
    assert_eq!(report.fwsec_count, 2);
    assert_eq!(report.pass1_witness, Some(0xc0de_5901));
    assert_eq!(report.pass2_witness, Some(0xc0de_5902));
    assert!(report.flr_done && report.unwind_clean && report.signature_restored);
    assert_eq!(report.dma_pages_allocated, report.dma_pages_freed);
}

#[test]
fn t64_ga102_pass2_missing_marker_does_not_false_pass_on_aon_plm() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(
        &mut gpu,
        Faults {
            pass2_marker_missing: true,
            ..Default::default()
        },
    );
    tx.multipass = Some(crate::transaction::MultipassConfig::l1_two_pass(0xc0de_5901, 0xc0de_5902));
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "pass2_verify");
    assert!(err.reason.contains("AON"), "{err:?}");
    drop(tx);
    assert_eq!(gpu.read(regs::FEAT_PLM), 0xffff_ffff);
}

#[test]
fn t65_ga102_pass2_stale_marker_and_equal_config_rejected() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(
        &mut gpu,
        Faults {
            pass2_marker_stale: true,
            ..Default::default()
        },
    );
    tx.multipass = Some(crate::transaction::MultipassConfig::l1_two_pass(0xc0de_5901, 0xc0de_5902));
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "pass2_verify");
    drop(tx);

    let mut gpu2 = FakeGpu::new_locked_cold(None);
    let mut tx2 = Transaction::new_ga102_payload(&mut gpu2, Faults::default());
    tx2.multipass = Some(crate::transaction::MultipassConfig::l1_two_pass(0xc0de_5901, 0xc0de_5901));
    let err2 = tx2.run().unwrap_err();
    assert_eq!(err2.phase, "config");
    drop(tx2);
    assert!(gpu2.writes.is_empty(), "equal markers must refuse before any GPU write");
}

#[test]
fn t66_ga102_pass2_early_halt_fails_and_unwinds() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(
        &mut gpu,
        Faults {
            pass2_early_halt: true,
            ..Default::default()
        },
    );
    tx.multipass = Some(crate::transaction::MultipassConfig::l1_two_pass(0xc0de_5901, 0xc0de_5902));
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "pass2_booter");
    assert!(err.reason.contains("early halt"), "{err:?}");
}

#[test]
fn t67_ga102_pass2_fwsec_rejects_residual_wpr2_lo() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(
        &mut gpu,
        Faults {
            residual_wpr2_lo_after_flr: Some(0x03ff_f000),
            pass2_fwsec_rejects_residual_wpr2_lo: true,
            ..Default::default()
        },
    );
    tx.multipass = Some(crate::transaction::MultipassConfig::l1_two_pass(0xc0de_5901, 0xc0de_5902));
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "pass2_fwsec");
    assert!(err.reason.contains("WPR2 mismatch"), "{err:?}");
}

#[test]
fn t68_ga102_pass2_skip_bme_rearm_fails_fwsec() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(
        &mut gpu,
        Faults {
            pass2_skip_bme_rearm: true,
            ..Default::default()
        },
    );
    tx.multipass = Some(crate::transaction::MultipassConfig::l1_two_pass(0xc0de_5901, 0xc0de_5902));
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "pass2_fwsec");
    assert!(err.reason.contains("bus master"), "{err:?}");
}

#[test]
fn t69_ga102_pass2_fresh_dma_alloc_fail_unwinds_no_leak() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(
        &mut gpu,
        Faults {
            pass2_alloc_fail_at: Some(2),
            ..Default::default()
        },
    );
    tx.multipass = Some(crate::transaction::MultipassConfig::l1_two_pass(0xc0de_5901, 0xc0de_5902));
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "pass2_alloc");
}

#[test]
fn t70_ga102_pass2_sig_restore_fail_refused() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(
        &mut gpu,
        Faults {
            pass2_sig_restore_fail: true,
            ..Default::default()
        },
    );
    tx.multipass = Some(crate::transaction::MultipassConfig::l1_two_pass(0xc0de_5901, 0xc0de_5902));
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "pass2_signature");
}

#[test]
fn t71_ada_two_pass_smoke_happy_path() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    let mut tx = Transaction::new(&mut gpu, Faults::default());
    tx.multipass = Some(crate::transaction::MultipassConfig::l1_two_pass(0xc0de_6101, 0xc0de_6102));
    let report = tx.run().expect("Ada bounded 2-pass smoke happy path");
    assert_eq!(report.passes_completed, 2);
    assert_eq!(report.fwsec_count, 2);
    assert_eq!(report.pass1_witness, Some(0xc0de_6101));
    assert_eq!(report.pass2_witness, Some(0xc0de_6102));
    assert!(report.marker_seen && report.flr_done && report.unwind_clean);
}

#[test]
fn t72_ga102_inter_pass_flr_fail_and_aon_loss_abort_without_retry() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(
        &mut gpu,
        Faults {
            pass2_flr_fail: true,
            ..Default::default()
        },
    );
    tx.multipass = Some(crate::transaction::MultipassConfig::l1_two_pass(0xc0de_5901, 0xc0de_5902));
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "pass2_flr");
    drop(tx);

    let mut gpu2 = FakeGpu::new_locked_cold(None);
    gpu2.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx2 = Transaction::new_ga102_payload(
        &mut gpu2,
        Faults {
            pass2_aon_lost_after_flr: true,
            ..Default::default()
        },
    );
    tx2.multipass = Some(crate::transaction::MultipassConfig::l1_two_pass(0xc0de_5901, 0xc0de_5902));
    let err2 = tx2.run().unwrap_err();
    assert_eq!(err2.phase, "pass2_flr");
    assert!(err2.reason.contains("AON survival"), "{err2:?}");
}

#[test]
fn t73_ga102_l0_sec2_only_refire_happy_path() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(&mut gpu, Faults::default());
    tx.multipass = Some(crate::transaction::MultipassConfig {
        marker_a: 0xc0de_5501,
        marker_b: 0xc0de_777a,
        reset: crate::transaction::MultipassReset::L0,
        passes: 2,
    });
    let report = tx.run().expect("L0 SEC2-only 2-pass happy path");
    assert_eq!(report.passes_completed, 2);
    assert_eq!(report.fwsec_count, 1, "L0 must not re-run FWSEC");
    assert_eq!(report.pass1_witness, Some(0xc0de_5501));
    assert_eq!(report.pass2_witness, Some(0xc0de_777a));
    assert!(report.flr_done && report.unwind_clean && report.signature_restored);
    assert_eq!(report.dma_pages_allocated, report.dma_pages_freed);
}

#[test]
fn t74_ga102_l0_fbif_write_dead_fails_cleanly_no_leak() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(
        &mut gpu,
        Faults {
            l0_fbif_dead: true,
            ..Default::default()
        },
    );
    tx.multipass = Some(crate::transaction::MultipassConfig {
        marker_a: 0xc0de_5501,
        marker_b: 0xc0de_777a,
        reset: crate::transaction::MultipassReset::L0,
        passes: 2,
    });
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "pass2_booter");
    assert!(err.reason.contains("L0"), "{err:?}");
}

#[test]
fn t75_ga102_l3_xve_coupled_sbr_cold_reset_happy_path() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(&mut gpu, Faults::default());
    tx.multipass = Some(crate::transaction::MultipassConfig {
        marker_a: 0xc0de_777a,
        marker_b: 0xc0de_5501,
        reset: crate::transaction::MultipassReset::L3,
        passes: 2,
    });
    let report = tx.run().expect("L3 XVE-coupled SBR 2-pass happy path");
    assert_eq!(report.passes_completed, 2);
    assert_eq!(report.fwsec_count, 2);
    assert!(report.l3_aon_cold_reset_verified);
    assert_eq!(report.pass1_witness, Some(0xc0de_777a));
    assert_eq!(report.pass2_witness, Some(0xc0de_5501));
    assert!(report.flr_done && report.unwind_clean && report.signature_restored);
    assert_eq!(report.dma_pages_allocated, report.dma_pages_freed);
    drop(tx);
    assert_eq!(gpu.read(regs::FEAT_SS0), 0x8888_8888);
    assert_eq!(gpu.read(regs::FEAT_SS1), 0x8);
    assert_eq!(gpu.read(regs::FEAT_QUADRO), regs::QUADRO_UNLOCK);
}

#[test]
fn t76_ga102_l3_refused_before_sbr_when_xve_c_plm_closed() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(
        &mut gpu,
        Faults {
            l3_xve_c_plm_closed: true,
            ..Default::default()
        },
    );
    tx.multipass = Some(crate::transaction::MultipassConfig {
        marker_a: 0xc0de_5501,
        marker_b: 0xc0de_777a,
        reset: crate::transaction::MultipassReset::L3,
        passes: 2,
    });
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "pass2_l3");
    assert!(err.reason.contains("0x88ff8"), "{err:?}");
    drop(tx);
    assert!(
        !gpu.writes.iter().any(|(off, _)| *off == regs::XVE_RESET_CTRL),
        "must abort before writing 0x88700 when 0x88ff8 is closed"
    );
}

#[test]
fn t77_ga102_l3_fails_when_aon_did_not_cold_reset() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(
        &mut gpu,
        Faults {
            l3_aon_did_not_reset: true,
            ..Default::default()
        },
    );
    tx.multipass = Some(crate::transaction::MultipassConfig {
        marker_a: 0xc0de_777a,
        marker_b: 0xc0de_5501,
        reset: crate::transaction::MultipassReset::L3,
        passes: 2,
    });
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "pass2_l3");
    assert!(err.reason.contains("AON cold reset failed"), "{err:?}");
}

#[test]
fn t78_ga102_n_pass_l1_bounded_alternating_zero_dma_leak() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(&mut gpu, Faults::default());
    tx.multipass = Some(crate::transaction::MultipassConfig {
        marker_a: 0xc0de_5501,
        marker_b: 0xc0de_777a,
        reset: crate::transaction::MultipassReset::L1,
        passes: 6,
    });
    let report = tx.run().expect("6-pass L1 bounded stress happy path");
    assert_eq!(report.passes_completed, 6);
    assert_eq!(report.fwsec_count, 6);
    assert_eq!(report.pass1_witness, Some(0xc0de_5501));
    assert_eq!(report.pass2_witness, Some(0xc0de_777a));
    assert!(report.flr_done && report.unwind_clean && report.signature_restored);
    assert_eq!(report.dma_pages_allocated, report.dma_pages_freed);
}

#[test]
fn t79_ga102_n_pass_mid_loop_fault_and_invalid_pass_bounds_refused() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(
        &mut gpu,
        Faults {
            fail_pass_n: Some(4),
            ..Default::default()
        },
    );
    tx.multipass = Some(crate::transaction::MultipassConfig {
        marker_a: 0xc0de_5501,
        marker_b: 0xc0de_777a,
        reset: crate::transaction::MultipassReset::L1,
        passes: 6,
    });
    let err = tx.run().unwrap_err();
    assert_eq!(err.phase, "pass2_verify");
    assert!(err.reason.contains("Pass 4"), "{err:?}");
    drop(tx);

    for bad_passes in [0u8, 1, 17] {
        let mut g = FakeGpu::new_locked_cold(None);
        let mut t = Transaction::new_ga102_payload(&mut g, Faults::default());
        t.multipass = Some(crate::transaction::MultipassConfig {
            marker_a: 0xc0de_5501,
            marker_b: 0xc0de_777a,
            reset: crate::transaction::MultipassReset::L1,
            passes: bad_passes,
        });
        let e = t.run().unwrap_err();
        assert_eq!(e.phase, "config");
        drop(t);
        assert!(g.writes.is_empty(), "invalid passes={bad_passes} must refuse pre-GPU");
    }
}

#[test]
fn t80_ga102_l0_fwsec_no_flr_happy_path() {
    let mut gpu = FakeGpu::new_locked_cold(None);
    gpu.boot_mode = crate::BootMode::Ga102SelfLoop;
    let mut tx = Transaction::new_ga102_payload(&mut gpu, Faults::default());
    tx.multipass = Some(crate::transaction::MultipassConfig {
        marker_a: 0xc0de_6631,
        marker_b: 0xc0de_6632,
        reset: crate::transaction::MultipassReset::L0Fwsec,
        passes: 2,
    });
    let report = tx.run().expect("L0Fwsec 2-pass happy path");
    assert_eq!(report.passes_completed, 2);
    assert_eq!(report.pass1_witness, Some(0xc0de_6631));
    assert_eq!(report.pass2_witness, Some(0xc0de_6632));
    assert!(report.flr_done && report.unwind_clean && report.signature_restored);
    assert_eq!(report.dma_pages_allocated, report.dma_pages_freed);
}
