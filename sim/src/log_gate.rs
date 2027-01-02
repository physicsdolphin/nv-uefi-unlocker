//! Quiet-mode console gate (issue #38): reference matcher + shape tests.
//!
//! `loader/src/logging.rs`'s `CONSOLE_QUIET_MARKERS`, `console_visible` and
//! `quiet_effective` must stay textually identical to the copies here
//! (loader is UEFI-target-only and cannot run host tests; sim is the test
//! bench).
//!
//! The screen budget this buys: a TU106 tx run logs 415+ flushed lines and
//! slow iGPU GOPs render ~1 line/s - the whitelist keeps the operator-
//! facing verdicts (banner, confirm, per-card target/RESULT/HANDOFF,
//! FINAL, CHAIN) and drops the DETACH/topology/RECONNECT chatter that only
//! the evidence file needs.

pub const ACPI_MARKERS: &[&str] = &[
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

pub const CONSOLE_QUIET_MARKERS: &[&str] = &[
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

pub const HARD_STOP_MARKERS: &[&str] = &[
    "CRITICAL", "REFUSED", "FAILED", "FAIL ", "TX-FAIL", "IDENTITY",
    "MISMATCH", "claim failed", "SBR left", "halting", "no GOP child",
];

pub fn hard_stop_visible(line: &str) -> bool {
    HARD_STOP_MARKERS.iter().any(|m| line.contains(m))
}

pub fn console_visible(line: &str) -> bool {
    hard_stop_visible(line)
        || ACPI_MARKERS.iter().any(|m| line.contains(m))
        || CONSOLE_QUIET_MARKERS.iter().any(|m| line.contains(m))
}

pub fn quiet_effective(request: bool, file_open: bool) -> bool {
    request && file_open
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_and_interaction_stay_visible() {
        assert!(console_visible(
            "[     0ms] INFO : nv-uefi-unlocker v2.1.9 (built 2026-11-01)"
        ));
        assert!(console_visible(
            "[     1ms] INFO :  ** TX BUILD: CONTAINS GPU-WRITE PATHS **"
        ));
        assert!(console_visible(
            "[     2ms] INFO : PROMPT: PRESS SPACE or ENTER to CONTINUE; other key / 30s no-key = ABORT (unlocks NOTHING)"
        ));
        assert!(console_visible(
            "[  3012ms] INFO : CONFIRM: Enter pressed, proceeding"
        ));
        assert!(console_visible("[  3013ms] INFO : PHASE: CONFIRM"));
    }

    #[test]
    fn verdicts_stay_visible() {
        // Per-card verdicts - the quiet screen must answer "did it work".
        assert!(console_visible(
            "[ 45123ms] INFO : TX: ===== target 1/1: 10de:1f07 @ 0000:01:00.0 ====="
        ));
        assert!(console_visible(
            "[ 45124ms] INFO : TX: device 10de:1f07 -> asset family 'tu10x'"
        ));
        assert!(console_visible(
            "[ 45125ms] INFO : TX: aborted on warm/resume entry before any GPU write"
        ));
        assert!(console_visible(
            "[ 45126ms] INFO : TX: transaction failed: EBusy - NOT retrying this session"
        ));
        assert!(console_visible(
            "[ 98000ms] INFO : SELECTOR RESULT: transaction complete"
        ));
        assert!(console_visible("[ 98001ms] INFO : FINAL: read-only run complete"));
        assert!(console_visible(
            "[ 98002ms] INFO : CHAIN: failed: NotFound (no bootmgfw on this stick)"
        ));
    }

    #[test]
    fn chatter_is_suppressed() {
        // The lines the evidence file keeps but the quiet screen drops.
        assert!(!console_visible(
            "[ 10000ms] INFO : DETACH: stage GOP handle Handle(7f12) protocols 5"
        ));
        assert!(!console_visible(
            "[ 10001ms] INFO : DIAG GOP-TOPOLOGY: Handle(7f12) devpath_len=36 on_target=true protocols=3"
        ));
        assert!(!console_visible(
            "[ 10002ms] INFO : DETACH: config baseline (vendor=0x10de dev=0x1f07 cmd=0x0007 - MEM=true BME=false)"
        ));
        assert!(!console_visible(
            "[ 10003ms] INFO : RECONNECT: ConnectController ok (recursive=true)"
        ));
        assert!(!console_visible(
            "[     4ms] INFO : WATCHDOG: disabled"
        ));
        assert!(!console_visible(
            "[ 10004ms] INFO : PM: entry PMCSR=0x0000 state=D0 (cap@0x78)"
        ));
    }

    #[test]
    fn timestamp_prefix_never_affects_matching() {
        // The markers live in the message; a missing or differently padded
        // stamp must not flip any decision.
        assert!(console_visible("SELECTOR RESULT: transaction complete"));
        assert!(!console_visible("DIAG GOP-TOPOLOGY: no GOP handles"));
        assert!(console_visible(
            "[9999999ms] INFO : PHASE: CONFIRM"
        ));
    }

    #[test]
    fn slot_revive_lines_stay_visible() {
        // #276 revival ladder: the lever and verdict lines are operator-
        // facing (the console may be the card's own GOP and goes dark at
        // the SBR - everything before it must print).
        assert!(console_visible(
            "[  6100ms] INFO : SLOT-REVIVE: 0000:02:00.0 dead under port 0000:00:01.0 (sec=0x02 sub=0x02) - pmcsr=Ok(0x0000) lever=SecondaryBusReset"
        ));
        assert!(console_visible(
            "[  6900ms] INFO : SLOT-REVIVE: vendor read back 0x10de - slot is ALIVE (via SBR - its config space was reset, BARs unassigned)"
        ));
    }

    #[test]
    fn gpu_sbr_lines_stay_visible() {
        // The bench experiment's lines are operator-facing too: the screen
        // is already down during the reset, so the log is the only channel.
        assert!(console_visible(
            "[  1100ms] INFO : GPU-SBR: saved command=0x0007 bars=[...]] rom=0xffe00000"
        ));
        assert!(console_visible(
            "[  3400ms] INFO : GPU-SBR: BAR0[0] read 0x166000a1 (PMC_BOOT_0 chip identity) - MMIO alive"
        ));
    }

    #[test]
    fn rebar_and_acpi_verdicts_stay_visible() {
        // New combined ReBAR+TX default and ACPI patch arms: resolution,
        // stage boundary, verdict and refusal lines stay on the quiet
        // console; per-step dance/readback detail remains file-only.
        assert!(console_visible(
            "[   889ms] INFO : loader: REBAR-AUTO: usable FB 8192 MiB (LOCAL_MEMORY_RANGE) -> select size_idx 13"
        ));
        assert!(console_visible(
            "[  3170ms] INFO : loader::rebar_place: REBAR-PLACE: REFUSED - no legal placement for demand 0x200000000"
        ));
        assert!(console_visible(
            "[  3229ms] INFO : loader::rebar_place: REBAR-PLACE: placed base=0x2000000000 aperture=0x200000000"
        ));
        assert!(console_visible(
            "[  3238ms] INFO : loader::tx: REBAR: FINAL mask 0x0003fc00 -> 0x0003fc00, ctl 0x00000d01"
        ));
        assert!(console_visible(
            "[  3242ms] INFO : loader: REBAR: Stage B placed the aperture (base 0x2000000000, expanded=true)"
        ));
        assert!(console_visible(
            "[  3400ms] INFO : loader: REBAR: SBR complete, device verified alive, config restored from claim baseline"
        ));
        assert!(console_visible(
            "[  3100ms] INFO : loader: REBAR-DEFERRED: 40-series unlock-first ordering (XVE_PLM is PLM-locked until the default payload runs)"
        ));
        assert!(console_visible(
            "[  6800ms] INFO : loader::tx: POST-REBAR: unlock survival after SBR: FEAT_PLM=0xffffffff SS0=0x88888888"
        ));
        assert!(console_visible(
            "[  5000ms] INFO : loader::acpi_patch: ACPI-AUTO: tier armed (tx.ini acpi_patch = D3 / mode d3: D3-only)"
        ));
        assert!(console_visible(
            "[  5100ms] INFO : loader::acpi_patch: ACPI-AUTO: PASS DSDT/BIOSX sha256 deadbeef..->cafebabe.., 1 edit(s), verified by read-back"
        ));
        assert!(console_visible(
            "[  5200ms] INFO : loader::acpi_patch: ACPI-PATCH: FINAL 1/1 table(s) patched and verified by read-back"
        ));
        assert!(console_visible(
            "[  5300ms] INFO : loader::acpi_patch: ACPI-PATCH: FAIL DSDT/X: Readback mismatch - all-or-nothing transaction refused"
        ));
        assert!(console_visible(
            "[  5400ms] INFO : loader::acpi_patch: ACPI-SCAN: READ-ONLY tier armed (\\tx-acpi-patch.txt mode scan and/or tx.ini acpi_patch = scan)"
        ));
        assert!(console_visible(
            "[  5500ms] INFO : loader::acpi_patch: ACPI-SCAN: report written, \\acpi-scan.txt (1234 bytes)"
        ));
        assert!(console_visible(
            "[  5501ms] INFO : loader::acpi_patch: ACPI-SCAN: hash summary T[0] DSDT/BIOSX sha256 00.. len=123"
        ));
        assert!(!console_visible(
            "[  3230ms] INFO : loader::rebar_place: REBAR-PLACE: BAR1 wrote 0x2000000000 (cfg 0x14=0x0000000c 0x18=0x00000020, readback 0x0000000c/0x00000020) OK"
        ));
        assert!(!console_visible(
            "[  3231ms] INFO : loader::tx: REBAR: mmio 0x88bc0 wrote 0x00000d01 (BAR1, size_idx 13) -> readback 0x00000d01 OK"
        ));
        assert!(!console_visible(
            "[  5100ms] INFO : loader::acpi_patch: ACPI-AUTO: CAND rule=a table 0 method _OFF pick 1 body 0x100..0x110 path \\_SB.PCI0"
        ));
    }

    #[test]
    fn hard_stop_lines_are_never_quiet_hidden() {
        for line in [
            "[ 10ms] INFO : loader::tx: REBAR: CRITICAL - XVE restore verification failed",
            "[ 11ms] INFO : loader::tx: REBAR-MARKER: REFUSED",
            "[ 12ms] INFO : loader: IDENTITY: gate refused",
            "[ 13ms] INFO : loader::tx: TX-FAIL: native-GOP recovery failed",
            "[ 14ms] INFO : loader::tx_booter: selector FAILED readback: SS0=0x0",
        ] {
            assert!(console_visible(line), "hard-stop line hidden: {line}");
        }
    }

    #[test]
    fn quiet_requires_a_live_log_file() {
        // set_quiet's contract: the request is refused (console stays
        // complete) when the file could not be opened.
        assert!(quiet_effective(true, true));
        assert!(!quiet_effective(true, false));
        assert!(!quiet_effective(false, true));
        assert!(!quiet_effective(false, false));
    }
}
