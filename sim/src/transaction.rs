//! Full transaction state machine (behavioral port of unlock_610.c phase
//! structure, at the abstraction level of our EFI loader's M3 design):
//!
//! claim → gfw_wait → fwsec → wpr2_verify → booter_fire → execution_verify
//! (payload shape: Ada marker+HALT+PLM triad, or GA102 wait_plm flip) →
//! selectors → flr → post_flr_verify → unwind
//!
//! Every fault path must unwind completely: DMA freed, BME restored,
//! nothing left held. The read-back is the only success criterion.

use crate::regs;
use crate::{FakeGpu};

pub const SEC2_MAILBOX0: u32 = regs::SEC2_BASE + 0x40;
pub const SEC2_MAILBOX1: u32 = regs::SEC2_BASE + 0x44;
pub const SEC2_BCR: u32 = 0x0084_1000 + 0x668; // FALCON2/RISC-V switch
pub const MARKER_OK: u32 = 0x67b0_0001;

#[derive(Default, Clone, Debug)]
pub struct Faults {
    /// DMA page allocation fails at `fail_alloc_at` (1-based).
    pub fail_alloc_at: Option<u32>,
    /// pci_set_master analog fails.
    pub master_fail: bool,
    /// SEC2 never reports the marker in mailbox 0.
    pub marker_missing: bool,
    /// SEC2 never HALTs.
    pub halt_not_set: bool,
    /// GA102 payload: the ROP never ran - the booter executes stock,
    /// reports its signature error, and HALTs (early-PLM-failed verdict).
    pub plm_missing: bool,
    /// GA102 payload: the core spins in the fill loop but the PLM write
    /// was dropped - wait_plm must time out, never succeed.
    pub plm_flip_missing: bool,
    /// FWSEC installs a WPR2 different from the requested layout.
    pub wpr2_mismatch: bool,
    /// FLR itself fails (EIO analog).
    pub fail_flr: bool,
    /// RISC-V<->Falcon BCR switch reads back 0 (stuck).
    pub switch_stuck: bool,
    /// Falcon DMA progress stalls after N blocks.
    pub dma_stall_after: u32,
    /// post-FLR WPR2 comes back non-zero (alien value).
    pub post_flr_alien_wpr: bool,
    /// Signature restoration into the meta fails to land the stock bytes.
    pub signature_restore_fail: bool,
    /// DMA free at `fail_free_at` (1-based) fails - makes the unwind phase
    /// genuinely fallible (issue #22: the drain loop previously could not
    /// fail, so the "unwind" phase error was unproducible and t18 was a
    /// tautology).
    pub fail_free_at: Option<u32>,
    /// Platform cannot deliver SEC2 DMA reads from >=4GiB sysmem (issues
    /// #74/#156/#191): with the HIGH band staged the booter dies at the meta
    /// magic compare (mailbox0 = 0x89) while the HOST view stays intact.
    pub high_band_unreachable: bool,
    /// The harder platform: LOW band does not deliver either (#57 analog,
    /// HIGH->0x11 / LOW->0x91/0x89) - the fallback retry must fail too.
    pub both_bands_unreachable: bool,
    /// Mirror class (issues #16/#57): the card locks sub-4GB sysmem reads -
    /// staging LOW fails with 0x91 regardless of the loader's retry gate.
    pub sub4gb_lock: bool,
    /// Host-side meta page corruption (buffer-side bug): 0x89, but the
    /// fallback gate must NOT fire - no retry can fix our own memory.
    pub meta_magic_corrupt: bool,
    /// 1e93 field falsification (2026-11-09, issue #156): after one
    /// completed booter run (halt + sanitize) an engine reset no longer
    /// hands the FBIF write surface back - falcon_dma_unblock writes
    /// TRANSCFG0=0x115/DMACTL=0x0 and reads back 0x114/0x80, deterministic
    /// EIO. Only a function-level FLR returns the engine to cold. The
    /// loader's fallback must therefore FLR + re-ignite FWSEC, not just
    /// re-fire through the reset dance.
    pub fbif_write_dead_after_run: bool,
    /// #89/#275 class (2026-11-01 / 2026-11-21): the GSP Falcon FBIF ->
    /// sysmem aperture does not deliver on this host - BOTH staging bands
    /// fail and even NONCOHERENT_SYSMEM is dead; LOCAL_FB works. The first
    /// FWSEC attempt dies with the WPR2-never residue (empty window,
    /// CPUCTL=0, EXCI 0x3ff cluster); the loader's FWSEC-FALLBACK retries
    /// once with VRAM staging, which is exactly the aperture that still
    /// works.
    pub sysmem_aperture_dead: bool,
    /// Turing scrub race (gpu-unlock PR #294; silicon 10/10 vs 3/10
    /// before): after a falcon engine reset the IMEM/DMEM scrub keeps
    /// running while HWCFG2 bit12 already reads 0 on TU10x - a loader
    /// that skips the DMACTL scrub poll writes the ucode mid-scrub and
    /// the engine never halts (our #74 "SEC2 poll timeout
    /// reg=0x8400100" shape). The fixed falcon_reset polls
    /// DMACTL & 0x6 == 0 (kflcnWaitForResetToFinish_TU102) and consumes
    /// the window before the first ucode write.
    pub dma_scrub_window: bool,
    /// Ablation arm for the window above: models the PRE-FIX loader
    /// (HWCFG2-only wait) so the causal pair is testable - window
    /// present + poll skipped = the never-halt corruption.
    pub skip_dmactl_poll: bool,
    /// GA107 post-reset Falcon PRI priv-lock (issue #329): the engine
    /// reset wipes BCR to 0x110 (RISC-V selected) and the Falcon block
    /// reads 0xbadf5620 until the BCR->Falcon switch releases the
    /// lockdown (kflcnSwitchToFalcon_GA102 "Releases priv lockdown",
    /// bug 200586493). GA102 does not lock post-reset (#323 carried on
    /// the same v2.2.0). The DMACTL scrub poll must run AFTER the switch.
    pub ga107_dmactl_priv_lock: bool,
    /// Ablation arm for the lock above: models the v2.2.0 PRE-FIX order
    /// (DMACTL scrub poll BEFORE the BCR switch). poll_us turns the badf
    /// read into a hard EIO, not a tolerated timeout, so falcon_reset
    /// aborts before the unlock - the #329 regression.
    pub dmactl_poll_before_bcr: bool,
    /// Fault injection: FEAT_QUADRO loses its override across FLR (tests
    /// post-FLR AON survival verification).
    pub quadro_lost_after_flr: bool,
    /// Fault injection: Turing Quadro state disappears between the selector
    /// verification and the no-FLR pre-handoff readback.
    pub quadro_lost_before_handoff: bool,
    /// Residual `WPR2_LO` left by inter-pass FLR (`WPR2_HI=0`); `None` -> `0x1fff_fe00`.
    pub residual_wpr2_lo_after_flr: Option<u32>,
    /// FWSEC rejects a non-cold residual `WPR2_LO` during Pass 2 re-ignition.
    pub pass2_fwsec_rejects_residual_wpr2_lo: bool,
    /// Ablation teeth: skip GPU BME re-arm after inter-pass FLR before Pass 2 FWSEC.
    pub pass2_skip_bme_rearm: bool,
    /// Pass 2 runs without writing `marker_b` even though AON `FEAT_PLM` is already open.
    pub pass2_marker_missing: bool,
    /// Pass 2 writes stale `marker_a` instead of distinct `marker_b`.
    pub pass2_marker_stale: bool,
    /// Pass 2 signature DMA misses stack and SEC2 halts without writing witness.
    pub pass2_early_halt: bool,
    /// Inter-pass L1 FLR fails before Pass 2 begins.
    pub pass2_flr_fail: bool,
    /// Pass 2 stock signature restore fails (Constitution §9.5).
    pub pass2_sig_restore_fail: bool,
    /// Pass 2 fresh DMA allocation fails at 1-based Pass 2 alloc index.
    pub pass2_alloc_fail_at: Option<u32>,
    /// AON FEAT/SS lost across inter-pass FLR.
    pub pass2_aon_lost_after_flr: bool,
    /// L0 SEC2 re-fire hits FBIF write-dead without FLR.
    pub l0_fbif_dead: bool,
    /// L3 refused because Pass 1 payload did not open `XVE_C_PLM (0x88ff8)`.
    pub l3_xve_c_plm_closed: bool,
    /// L3 parent-port SBR fails verification.
    pub l3_sbr_fail: bool,
    /// L3 SBR ran but AON did not cold-reset (`FEAT_PLM` stayed open).
    pub l3_aon_did_not_reset: bool,
    /// Inject missing witness on 1-based pass `n` (`>= 2`) to verify mid-loop
    /// fail-closed stop without retry.
    pub fail_pass_n: Option<u8>,
}

/// Payload return-path shape (canonical falcon_hs `wait_plm` split).
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum PayloadShape {
    /// Ada four-write chain: marker into mailbox0 + HALT tail (M4-verified
    /// triad verdict).
    #[default]
    AdaTriad,
    /// GA102 canonical V67: single FEAT PLM write + fill self-loop tail -
    /// the PLM flip is the verdict; no marker, and no halt will EVER come.
    Ga102SelfLoop,
}

/// Inter-pass reset tier (mirrors `txini::MultipassReset`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MultipassReset {
    L0,
    L0Fwsec,
    L1,
    L3,
}

pub const MULTIPASS_MAX_PASSES: u8 = 16;

/// Bounded GA10x/Ada multi-pass configuration (mirrors `txini::MultipassSmoke`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MultipassConfig {
    pub marker_a: u32,
    pub marker_b: u32,
    pub reset: MultipassReset,
    pub passes: u8,
}

impl MultipassConfig {
    pub const fn l1_two_pass(marker_a: u32, marker_b: u32) -> Self {
        Self {
            marker_a,
            marker_b,
            reset: MultipassReset::L1,
            passes: 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub dma_pages_allocated: usize,
    pub dma_pages_freed: usize,
    pub fwsec_fired: bool,
    pub fwsec_count: u32,
    pub booter_fired: bool,
    pub marker_seen: bool,
    pub halt_seen: bool,
    pub plm_open_verified: bool,
    pub selectors_written: bool,
    pub quadro_written: bool,
    pub bme_restored: bool,
    pub flr_done: bool,
    pub signature_restored: bool,
    pub unwind_clean: bool,
    pub passes_completed: u8,
    pub pass1_witness: Option<u32>,
    pub pass2_witness: Option<u32>,
    pub l3_aon_cold_reset_verified: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseError {
    pub phase: &'static str,
    pub reason: String,
}

impl PhaseError {
    fn new(phase: &'static str, reason: impl Into<String>) -> Self {
        Self { phase, reason: reason.into() }
    }
}

pub struct Transaction<'a> {
    pub gpu: &'a mut FakeGpu,
    pub faults: Faults,
    /// false = chain-replay (stock booter, PLM stays locked, no selector
    /// writes, no signature restore).
    pub payload: bool,
    /// Payload return-path shape (Ada triad vs GA102 self-loop wait_plm).
    pub shape: PayloadShape,
    /// Turing entry shape (issue #4.2): WPR2 up at claim is triaged on
    /// firmware-window evidence instead of the old family-wide accept.
    pub tu10x_entry: bool,
    /// Operator-marker analog of the loader's \tx-accept-warm-wpr2.txt:
    /// accept an up WPR2 whose evidence is inconclusive.
    pub warm_wpr2_marker: bool,
    /// Loader analog of \tx-no-flr.txt (issue #242 ablation): Ada/GA10x
    /// ship the unlock WITHOUT the FLR - WPR2/GFW stay live on purpose
    /// (the residue under test); the selectors are already in and read
    /// back before this point, and the unwind contract is unchanged.
    pub no_flr: bool,
    /// Staging band gate (loader analog: >4GB staging is the Turing default,
    /// \tx-low-staging.txt forces LOW). The STAGING-FALLBACK retry flips it
    /// false; the phase log carries the evidence.
    pub staging_high: bool,
    /// Loader analog of \tx-agitate-only.txt (run_agitate_only, soft-lock
    /// family cross-review): the full surgery - detach+claim, DMA allocations
    /// at the transaction's sizes, bridge BME, console rebuild - with ZERO
    /// host writes to the GPU. The zero-write contract is asserted by the
    /// tests against FakeGpu::writes (the host-write ledger).
    pub agitate_only: bool,
    /// Surgery-element ablation level for the agitate control (D#297):
    /// 0 = full, 1 = -bridge BME (the rc7-falsified anchor), 2 = -endpoint
    /// COMMAND, 3 = -DMA churn, 4 = disconnects only, 5 = claim-first
    /// (disconnects held OUT; the rebuild is held out with them - the
    /// console was never torn down). Every level is zero-GPU-write by
    /// contract; the tests pin the per-level surgery-element inventory.
    pub agitate_stage: u8,
    /// Loader analog of \tx-fwsec-only.txt (issue #286 residue bracket):
    /// the transaction stops right after the FWSEC stage - no booter, no
    /// selectors, no canary arm, no FLR anywhere (failure path included).
    /// The driver then sees stock firmware + its own FWSEC residue, and
    /// its accept/refuse verdict brackets the residue to the SEC2/booter
    /// stage vs the FWSEC stage.
    pub fwsec_only: bool,
    /// Default-on Ampere/Ada + Turing Quadro feature override (rc6 reverse
    /// gating; `tx.quadro = false` models `quadro = false` / `\tx-no-quadro.txt`).
    pub quadro: bool,
    /// Bounded 2-pass GA10x/Ada smoke configuration (`None` = single-pass).
    pub multipass: Option<MultipassConfig>,
    passes_completed: u8,
    pass1_witness: Option<u32>,
    pass2_witness: Option<u32>,
    pass2_dma_alloc_count: u32,
    fwsec_count: u32,
    l3_aon_cold_reset_verified: bool,
    quadro_applied: bool,
    staging_fallback_used: bool,
    fwsec_fallback_used: bool,
    fwsec_vram_staged: bool,
    // bookkeeping (unwind contract)
    dma_live: usize,
    dma_allocs: usize,
    dma_frees: usize,
    bme_set: bool,
    bme_was_dirty: bool,
    // Completed booter runs (halt seen, verdict whatever it is) - drives the
    // fbif_write_dead_after_run teeth (second fire needs a prior FLR).
    booter_runs: u32,
    // Set by the fallback's FLR modeling: the FBIF write surface is cold
    // again and a second fire may proceed on a fbif-dead platform.
    fbif_restored: bool,
    // Execution evidence as READ, never recomputed from Faults: the Report has to
    // describe the model's state, not the switches the test constructed.
    last_marker: Option<u32>,
    last_cpuctl: Option<u32>,
    last_plm: Option<u32>,
    fwsec_done: bool,
    booter_done: bool,
    log: Vec<String>,
}

impl<'a> Transaction<'a> {
    pub fn new(gpu: &'a mut FakeGpu, faults: Faults) -> Self {
        Self {
            gpu,
            faults,
            payload: true,
            shape: PayloadShape::AdaTriad,
            tu10x_entry: false,
            warm_wpr2_marker: false,
            no_flr: false,
            agitate_only: false,
            agitate_stage: 0,
            fwsec_only: false,
            quadro: true,
            multipass: None,
            passes_completed: 0,
            pass1_witness: None,
            pass2_witness: None,
            pass2_dma_alloc_count: 0,
            fwsec_count: 0,
            l3_aon_cold_reset_verified: false,
            quadro_applied: false,
            staging_high: false,
            staging_fallback_used: false,
            fwsec_fallback_used: false,
            fwsec_vram_staged: false,
            dma_live: 0,
            last_marker: None,
            last_cpuctl: None,
            last_plm: None,
            fwsec_done: false,
            booter_done: false,
            booter_runs: 0,
            fbif_restored: false,
            dma_allocs: 0,
            dma_frees: 0,
            bme_set: false,
            bme_was_dirty: false,
            log: Vec::new(),
        }
    }

    /// GA102 canonical payload (issue #6): single PLM write + self-loop -
    /// the wait is the PLM flip, never a halt.
    pub fn new_ga102_payload(gpu: &'a mut FakeGpu, faults: Faults) -> Self {
        Self {
            shape: PayloadShape::Ga102SelfLoop,
            ..Self::new(gpu, faults)
        }
    }

    /// Chain-replay mode (Turing M3 shape, and the GA10x replay): a STOCK
    /// booter with no payload. The verdict is mailbox0 == 0 + HALT + WPR2
    /// still up; the FEAT PLM stays LOCKED (the stock booter never opens
    /// it), selectors are never written, and there is no payload signature
    /// to restore before the FLR.
    pub fn new_replay(gpu: &'a mut FakeGpu, faults: Faults) -> Self {
        Self {
            payload: false,
            ..Self::new(gpu, faults)
        }
    }

    fn note(&mut self, s: impl Into<String>) {
        self.log.push(s.into());
    }

    /// Phase log (read-only): tests anchor on what the machine actually
    /// read, not on the switches that constructed it.
    pub fn log(&self) -> &[String] {
        &self.log
    }

    /// Cold guards + identity + BME claim. BME dirty state (board firmware
    /// left it on) is recorded and re-cleared — task brief §9.3.
    fn claim(&mut self) -> Result<(), PhaseError> {
        let plm = self.gpu.read_feat_plm();
        if plm == 0xffff_ffff {
            return Err(PhaseError::new("claim", "EALREADY: PLM open"));
        }
        let hi = self.gpu.read(regs::WPR2_HI);
        if hi != 0 {
            if !self.tu10x_entry {
                return Err(PhaseError::new("claim", "EBUSY: WPR2 initialized"));
            }
            // Issue #4.2 triage (mirror of the loader's Turing branch in
            // claim_guards): WPR2-up at entry accepts on firmware-window
            // evidence (GFW completed, GSP not started); the BSI handoff is
            // logged but NOT gated (scrubber FSM per OpenRM, DONE=3, TU106
            // entry measures 1 - not a WPR2-provenance discriminator).
            // Anything else refuses unless the operator-marker analog opts in.
            let gfw = self.gpu.read(regs::GFW_BOOT);
            let handoff = self.gpu.read(regs::BSI_SCRATCH15) >> 29 & 7;
            let cpuctl = self.gpu.read(regs::GFW_CPUCTL);
            self.note(format!(
                "wpr2-up triage: GFW={gfw:#x} handoff={handoff} GSP_CPUCTL={cpuctl:#x}"
            ));
            if cpuctl & 0x3 != 0 {
                return Err(PhaseError::new(
                    "claim",
                    "EBUSY: GSP session live (CPUCTL started)",
                ));
            }
            if gfw == regs::GFW_BOOT_COMPLETED {
                self.note("claim: firmware-window state proven - WPR2-up accepted");
            } else if self.warm_wpr2_marker {
                self.note("claim: evidence inconclusive, operator marker - accepted");
            } else {
                return Err(PhaseError::new(
                    "claim",
                    "EBUSY: Turing WPR2-up with GFW_BOOT not completed (warm/FLR residue)",
                ));
            }
        }
        let chip = self.gpu.read(0);
        if chip >> 16 == 0xBADF || chip == 0 {
            return Err(PhaseError::new("claim", "ENODEV: identity unreadable"));
        }
        self.bme_was_dirty = true; // claim clears it; restore on unwind
        if !self.faults.master_fail {
            self.bme_set = true;
        } else {
            return Err(PhaseError::new("claim", "pci_set_master failed"));
        }
        self.note("claim ok");
        Ok(())
    }

    fn alloc_dma_page(&mut self) -> Result<(), PhaseError> {
        self.dma_allocs += 1;
        if self.faults.fail_alloc_at == Some(self.dma_allocs as u32) {
            return Err(PhaseError::new("dma", format!("alloc #{} failed", self.dma_allocs)));
        }
        self.dma_live += 1;
        Ok(())
    }

    fn gfw_wait(&mut self) -> Result<(), PhaseError> {
        // Poll GFW_BOOT for completion (bounded; fake handles late completion).
        for _ in 0..1000 {
            if self.gpu.read(regs::GFW_BOOT) == regs::GFW_BOOT_COMPLETED {
                self.note("gfw done");
                return Ok(());
            }
        }
        Err(PhaseError::new("gfw_wait", "ETIMEDOUT: GFW_BOOT never completed"))
    }

    /// FWSEC BOOT_WITH_LOADER ignition; installs WPR2 in the fake.
    fn fwsec(&mut self) -> Result<(u32, u32), PhaseError> {
        // Bus-master guard (rc2 field, issue #156): the FWSEC BL fetches its
        // staged image through sysmem DMA - with the device's BME cleared
        // the fetch silently never completes (core running CPUCTL=0x0, no
        // EXCI, no mailbox, WPR2 never up). The cold fire has BME from the
        // claim; a post-FLR retry must re-arm it first.
        if !self.bme_set {
            return Err(PhaseError::new("fwsec",
                "GPU bus master is off - the FWSEC BL sysmem DMA fetch would wedge (issue #156 rc2 field)"));
        }
        if self.faults.sysmem_aperture_dead && !self.fwsec_vram_staged {
            // #89/#275 class: the BL's sysmem fetch never delivers - WPR2
            // stays at the empty cold default and the core never launches.
            self.note("FWSEC: WPR2 never came up (FBIF->sysmem aperture undelivered, issues #89/#275 class)");
            return Err(PhaseError::new("fwsec",
                "WPR2 never came up: the FBIF->sysmem aperture did not deliver the FWSEC image (issues #89/#275 class)"));
        }
        self.alloc_dma_page()?;
        let want = (0x1fff_fe00u32, 0x0400_0000u32);
        let install = if self.faults.wpr2_mismatch {
            (0x1fff_fe00, 0x0500_0000) // alien geometry
        } else {
            want
        };
        self.gpu.fwsec_wpr = Some(install);
        self.gpu.write(regs::GFW_CPUCTL, 1 << 1); // START = bit 1 (real chip)
        let lo = self.gpu.read(regs::WPR2_LO);
        let hi = self.gpu.read(regs::WPR2_HI);
        if (lo, hi) != want {
            return Err(PhaseError::new("fwsec", format!(
                "WPR2 mismatch: installed {lo:#x}/{hi:#x}, wanted {:#x}/{:#x}", want.0, want.1
            )));
        }
        self.fwsec_done = true;
        self.fwsec_count += 1;
        self.note("fwsec fired, WPR2 verified");
        Ok(want)
    }

    /// Booter fire: DMA the signature image, start SEC2, verify the
    /// execution triad (marker + HALT + PLM). Status 0x31 analog is NOT a
    /// failure — read-backs decide (task brief §7.4).
    fn booter_fire_and_verify(&mut self) -> Result<(), PhaseError> {
        self.alloc_dma_page()?; // signature DMA
        // BCR switch check (RISC-V <-> Falcon handover interface present) -
        // payload path only: Turing BOOT_DIRECT keeps the Falcon core, no
        // switch exists on that path.
        if self.payload {
            self.gpu.write(SEC2_BCR, 1);
            let bcr = self.gpu.read(SEC2_BCR);
            if self.faults.switch_stuck || bcr == 0 {
                return Err(PhaseError::new("booter", "BCR switch stuck at 0"));
            }
        }
        // STAGING-FALLBACK analog (issues #74/#156/#191): the booter's first
        // device read is the meta page; on a platform that cannot deliver
        // >=4GiB DMA reads that compare fails (mailbox0 = 0x89, the GA
        // plaintext second-magic-compare status) while the HOST view of the
        // page stays intact. The loader retries ONCE in the LOW band through
        // a function-level FLR + FWSEC re-ignition + the fire - NOT a plain
        // re-fire: on the real machines (1e93, issue #156, 2026-11-09) the
        // engine reset alone cannot restore the FBIF write surface after a
        // completed run. Mirror classes must NOT retry: the sub-4GB read
        // lock (#16) fails a different status (0x91) on LOW, and a corrupt
        // host page is a buffer-side bug no retry fixes.
        if self.payload && self.shape == PayloadShape::AdaTriad {
            let corrupt = self.faults.meta_magic_corrupt;
            let dead_high = self.staging_high
                && (self.faults.high_band_unreachable || self.faults.both_bands_unreachable);
            let locked_low = !self.staging_high && self.faults.sub4gb_lock;
            if dead_high || locked_low || corrupt {
                let (code, why) = if corrupt {
                    (0x89u32, "meta magic CORRUPT on the host view (buffer-side, not band)")
                } else if locked_low {
                    (0x91, "sub-4GB read lock (mirror class, issues #16/#57)")
                } else {
                    (0x89, ">=4GiB staging read undelivered (issues #74/#156/#191 class)")
                };
                self.gpu.force_write(SEC2_MAILBOX0, code);
                self.gpu.force_write(regs::SEC2_CPUCTL, regs::CPUCTL_HALTED);
                let mbox0 = self.gpu.read(SEC2_MAILBOX0);
                let cpuctl = self.gpu.read(regs::SEC2_CPUCTL);
                self.last_marker = Some(mbox0);
                self.last_cpuctl = Some(cpuctl);
                // Run 1 is complete (halt + sanitize happened, verdict
                // whatever it is) - the FBIF surface is now write-dead on a
                // fbif_write_dead_after_run platform.
                self.booter_runs += 1;
                // The loader's fallback gate: 0x89 + intact host magic + high
                // band staged + one shot only.
                if code == 0x89 && !corrupt && self.staging_high && !self.staging_fallback_used {
                    self.staging_fallback_used = true;
                    self.staging_high = false;
                    self.note(format!(
                        "STAGING-FALLBACK: {why} - one retry after a function-level FLR + FWSEC re-ignition, LOW band"
                    ));
                    if self.faults.both_bands_unreachable {
                        return Err(PhaseError::new("verify",
                            "STAGING-FALLBACK: LOW-band retry also undelivered (both bands unreachable, #57 analog)"));
                    }
                    // The 1e93 vehicle (issue #156, 2026-11-09): the plain
                    // engine-reset re-fire cannot stick - the loader FLRs
                    // (wiping WPR2) and re-ignites FWSEC before the fire.
                    if self.faults.fbif_write_dead_after_run {
                        self.gpu.force_write(regs::WPR2_LO, 0);
                        self.gpu.force_write(regs::WPR2_HI, 0);
                        // The FLR drops the device's bus-master enable (the
                        // loader's flr_phase restores command WITHOUT BME by
                        // design). The FWSEC BL fetches its staged image via
                        // sysmem DMA and wedges forever without it (rc2
                        // field, issue #156, 2026-11-10: CPUCTL 0x0 core
                        // running, no EXCI, no mailbox, WPR2 never up).
                        self.bme_set = false;
                        self.fwsec_done = false;
                        // Re-arm bus master - the fix under test. Removing
                        // this line makes fwsec() below fail with the field
                        // wedge signature.
                        self.bme_set = true;
                        self.note("STAGING-FALLBACK: GPU BME re-armed for the FWSEC BL sysmem DMA fetch");
                        self.fwsec()?;
                        self.fbif_restored = true;
                        self.note("STAGING-FALLBACK: FLR + FWSEC re-ignition done (1e93 vehicle) - re-firing in the LOW band");
                    }
                    // Fall through: the fire below is attempt 2, LOW band.
                } else {
                    return Err(PhaseError::new("verify", format!(
                        "booter failed: {why} - fallback gate not met (needs 0x89 + intact host magic + high band, one shot)"
                    )));
                }
            }
        }
        // FBIF teeth (1e93): a second fire on a platform whose FBIF write
        // surface died with the first run must refuse unless the fallback's
        // FLR modeling restored it. Removing the FLR step from the fallback
        // makes exactly this branch fire (the reporter's bare-run EIO shape).
        if self.faults.fbif_write_dead_after_run && self.booter_runs >= 1 && !self.fbif_restored {
            return Err(PhaseError::new("booter",
                "FALCON-UNBLOCK: FBIF writes do not stick after a booter run (1e93) - the fire surface needs a function-level FLR"));
        }
        // Reset SEC2 with propagation semantics; assert then wait.
        self.gpu.write(regs::SEC2_RESET, 1);
        for _ in 0..16 {
            if self.gpu.read(regs::SEC2_RESET) & 1 != 0 {
                break;
            }
        }
        if self.gpu.read(regs::SEC2_RESET) & 1 == 0 {
            return Err(PhaseError::new("booter", "reset never propagated"));
        }
        // De-assert (ksec2ResetHw_TU102 ENDS at RESET_FALSE - AGENTS §9.2);
        // a reset left asserted would poison every later host read with
        // FECS_PRI_RESET bits. De-assertion is read-back verified too.
        self.gpu.write(regs::SEC2_RESET, 0);
        if self.gpu.read(regs::SEC2_RESET) & 1 != 0 {
            return Err(PhaseError::new("booter", "reset never de-asserted"));
        }
        // GA107 post-reset Falcon PRI priv-lock (issue #329): the reset
        // leaves BCR at 0x110 (RISC-V selected) and the Falcon block reads
        // 0xbadf5620 until the BCR->Falcon switch releases the lockdown.
        // poll_us turns that badf into a hard EIO (NOT a tolerated timeout),
        // so a DMACTL scrub poll placed BEFORE the switch aborts falcon_reset
        // before the unlock - the v2.2.0 regression. The fix polls AFTER the
        // switch. The same falcon_reset shape kills the GSP/FWSEC reset
        // fatally (reg=0x11010c) and the SEC2 scrubber reset tolerably
        // (reg=0x84010c); the SEC2 fire is modeled here, per the convention
        // below.
        if self.faults.ga107_dmactl_priv_lock {
            if self.faults.dmactl_poll_before_bcr {
                return Err(PhaseError::new(
                    "booter",
                    "poll inaccessible reg=0x84010c last=0xbadf5620: DMACTL scrub poll ran before the BCR->Falcon switch that releases the GA107 post-reset priv-lockdown (issue #329) - hard EIO aborts falcon_reset before the unlock",
                ));
            }
            self.gpu.write(SEC2_BCR, 1); // BCR->Falcon releases the lockdown
            self.note("GA107 post-reset priv-lock released by BCR->Falcon switch - DMACTL scrub poll reads post-reset (issue #329 fixed order)");
        }
        // Falcon DMACTL scrub window (PR #294 borrow): on TU10x the
        // HWCFG2 bit12 wait is a no-op while the IMEM/DMEM scrub still
        // runs; the fixed falcon_reset polls DMACTL & 0x6 == 0 and
        // consumes the window before the first ucode write. Window
        // present + poll skipped = ucode written mid-scrub = the engine
        // never halts (the "#74 SEC2 poll timeout" shape). falcon_reset
        // covers both the GSP (FWSEC) and the SEC2 (booter) resets; the
        // SEC2 fire is modeled here - the shape the field recorded.
        if self.faults.dma_scrub_window {
            if self.faults.skip_dmactl_poll {
                return Err(PhaseError::new(
                    "booter",
                    "SEC2 poll timeout reg=0x8400100: ucode written mid-scrub (DMACTL & 0x6 poll skipped; HWCFG2 bit12 is a TU10x no-op) - the engine never halts",
                ));
            }
            self.note("DMACTL scrub window consumed (PR #294 poll) - first ucode write proceeds post-scrub");
        }
        // Fire. Replay uses the stock-booter behavior (Halt mode: SEC2
        // halts, nothing else written) - Full mode would model the payload
        // opening the PLM, which a stock boot never does.
        if !self.payload {
            self.gpu.boot_mode = crate::BootMode::Halt;
        }
        if self.payload && self.shape == PayloadShape::Ga102SelfLoop {
            // GA102 canonical: pick the fake's return-path behavior from
            // the fault model before START (lib.rs boot_mode effects).
            self.gpu.boot_mode = if self.faults.plm_missing {
                crate::BootMode::Halt // payload missed the stack: stock run
            } else if self.faults.plm_flip_missing {
                crate::BootMode::SelfLoopNoFlip
            } else {
                crate::BootMode::Ga102SelfLoop
            };
        }
        if let Some(mp) = self.multipass {
            self.gpu.write(regs::WITNESS_0, 0);
            if self.gpu.read(regs::WITNESS_0) != 0 {
                return Err(PhaseError::new("booter", "pass1 witness did not clear to 0"));
            }
            self.gpu.open_xve_c_plm_on_sec2_start =
                mp.reset == MultipassReset::L3 && !self.faults.l3_xve_c_plm_closed;
            self.gpu.witness_on_sec2_start = if self.faults.marker_missing {
                None
            } else {
                Some(mp.marker_a)
            };
        }
        let plm_entry = self.gpu.read_feat_plm();
        self.gpu.write(regs::SEC2_CPUCTL, 1 << 1); // START = bit 1 (real chip)
        if !self.payload {
            // Replay verdict: the stock booter halts with mailbox0 == 0
            // (nonzero = its own error status; 0x89-0x90 = WprMeta rejected
            // on DMA readback), WPR2 stays up, and the PLM must remain
            // locked - a replay that opened the PLM would mean something
            // ELSE wrote it, which is exactly what the guard exists for.
            let status = if self.faults.marker_missing { 0x89 } else { 0 };
            self.gpu.force_write(SEC2_MAILBOX0, status);
            if self.faults.halt_not_set {
                self.gpu.force_write(regs::SEC2_CPUCTL, 0); // still running
            } else {
                self.gpu.force_write(regs::SEC2_CPUCTL, regs::CPUCTL_HALTED);
            }
            let mbox0 = self.gpu.read(SEC2_MAILBOX0);
            // Raw read goes into the Report verbatim; the halt predicate
            // projects bit 0x10 from it. Never store a recomputed value.
            let cpuctl = self.gpu.read(regs::SEC2_CPUCTL);
            let halt = cpuctl & 0x10 != 0;
            let plm = self.gpu.read_feat_plm();
            let wpr_hi = self.gpu.read(regs::WPR2_HI);
            if mbox0 != 0 {
                return Err(PhaseError::new("verify", format!(
                    "replay booter status {mbox0:#x} (nonzero = failed)"
                )));
            }
            if !halt {
                return Err(PhaseError::new("verify", "replay: SEC2 never halted"));
            }
            if wpr_hi >> 4 == 0 {
                return Err(PhaseError::new("verify", "replay: WPR2 down after stock boot"));
            }
            if plm == 0xffff_ffff {
                return Err(PhaseError::new("verify", "replay: PLM opened by a stock boot (unexpected)"));
            }
            self.last_marker = Some(mbox0);
            self.last_cpuctl = Some(cpuctl);
            self.last_plm = Some(plm);
            self.booter_done = true;
            self.note("replay verified (mbox0=0 + HALT + WPR2 up, PLM stays locked)");
            return Ok(());
        }
        if self.shape == PayloadShape::Ga102SelfLoop {
            // Canonical wait_plm verdict (unlock_610.c 403-424): vetted
            // reads; the PLM cold->open transition is success; a HALT
            // observed before the flip is the FAILURE sign (the signature
            // DMA missed the stack - a stock run cannot open the PLM).
            let plm = self.gpu.read_feat_plm();
            let cpuctl = self.gpu.read(regs::SEC2_CPUCTL);
            let halted = cpuctl & 0x10 != 0;
            if plm == 0xffff_ffff && plm_entry != 0xffff_ffff {
                self.last_cpuctl = Some(cpuctl);
                self.last_plm = Some(plm);
                self.booter_done = true;
                self.note("GA102 payload verified: PLM flip, no halt expected (fill self-loop tail)");
                if let Some(mp) = self.multipass {
                    let w1 = self.gpu.read(regs::WITNESS_0);
                    self.pass1_witness = Some(w1);
                    if w1 != mp.marker_a {
                        return Err(PhaseError::new(
                            "verify",
                            format!("pass1 witness mismatch: got {w1:#x} want {:#x}", mp.marker_a),
                        ));
                    }
                    self.note(format!("MULTIPASS-P1: witness {w1:#x} verified"));
                }
                self.passes_completed = 1;
                return Ok(());
            }
            if halted {
                // The stock run reports its own signature error before
                // halting (0x31 = V67 is not a valid RSA signature).
                self.gpu.force_write(SEC2_MAILBOX0, 0x31);
                return Err(PhaseError::new("verify", format!(
                    "early PLM failed: halt before flip (cpuctl={cpuctl:#x} plm={plm:#x} entry={plm_entry:#x}) - signature DMA missed the stack"
                )));
            }
            return Err(PhaseError::new("verify", format!(
                "ETIMEDOUT: PLM never flipped while SEC2 kept running (cpuctl={cpuctl:#x} plm={plm:#x}) - write dropped"
            )));
        }
        // Execution evidence: marker into mailbox 0, HALT in CPUCTL, PLM open.
        if !self.faults.marker_missing {
            self.gpu.force_write(SEC2_MAILBOX0, MARKER_OK);
        }
        if self.faults.halt_not_set {
            self.gpu.force_write(regs::SEC2_CPUCTL, 0); // still running
        }
        let marker = self.gpu.read(SEC2_MAILBOX0);
        let cpuctl = self.gpu.read(regs::SEC2_CPUCTL);
        let plm = self.gpu.read_feat_plm();
        self.last_marker = Some(marker);
        self.last_cpuctl = Some(cpuctl);
        self.last_plm = Some(plm);
        let marker_seen = marker == MARKER_OK;
        let halt_seen = cpuctl & 0x10 != 0;
        let plm_open = plm == 0xffff_ffff;
        if !(marker_seen && halt_seen && plm_open) {
            return Err(PhaseError::new("verify", format!(
                "triad incomplete: marker={marker:#x} halt={halt_seen} plm={plm:#x}"
            )));
        }
        self.booter_done = true;
        self.note("execution triad verified (marker+halt+plm)");
        if let Some(mp) = self.multipass {
            let w1 = self.gpu.read(regs::WITNESS_0);
            self.pass1_witness = Some(w1);
            if w1 != mp.marker_a {
                return Err(PhaseError::new(
                    "verify",
                    format!("pass1 witness mismatch: got {w1:#x} want {:#x}", mp.marker_a),
                ));
            }
            self.note(format!("MULTIPASS-P1: witness {w1:#x} verified"));
        }
        self.passes_completed = 1;
        Ok(())
    }

    fn selectors(&mut self) -> Result<(), PhaseError> {
        let ss0_at = self.gpu.feat_ss0_addr();
        let ss1_at = self.gpu.feat_ss1_addr();
        gpu_write_verified(self.gpu, ss0_at, 0x8888_8888)
            .map_err(|e| PhaseError::new("selectors", format!("SS0: {e}")))?;
        gpu_write_verified(self.gpu, ss1_at, 0x8)
            .map_err(|e| PhaseError::new("selectors", format!("SS1: {e}")))?;
        self.note("selectors written and read back");
        if self.quadro {
            let turing = self.gpu.turing;
            let (ovr_at, ro_at, ffdo_at, ovr_name, ro_name) = if turing {
                (
                    regs::TU10X_FEAT_QUADRO,
                    regs::TU10X_FEAT_READOUT_0,
                    regs::TU10X_OPT_FEATURE_FUSES_OVR_DIS,
                    "0x409654",
                    "0x409660",
                )
            } else {
                (
                    regs::FEAT_QUADRO,
                    regs::FEAT_READOUT_0,
                    regs::OPT_FEATURE_FUSES_OVR_DIS,
                    "0x823808",
                    "0x823814",
                )
            };
            let ffdo = self.gpu.read(ffdo_at);
            if ffdo != 0 {
                self.note(format!(
                    "QUADRO skipped: OPT_FEATURE_FUSES_OVERRIDE_DISABLE={ffdo:#x} != 0 ({})",
                    if turing { "0x213f0" } else { "0x8203f0" }
                ));
            } else {
                let orig_ovr = self.gpu.read(ovr_at);
                let orig_ro0 = self.gpu.read(ro_at);
                if let Err(e) = gpu_write_verified(self.gpu, ovr_at, regs::QUADRO_UNLOCK) {
                    if self.gpu.read(ovr_at) != orig_ovr {
                        self.gpu.write(ovr_at, orig_ovr);
                    }
                    return Err(PhaseError::new("selectors", format!("QUADRO: {e}")));
                }
                let after_ro0 = self.gpu.read(ro_at);
                if (after_ro0 & regs::QUADRO_READOUT_MASK) != regs::QUADRO_READOUT_UNLOCK {
                    self.gpu.write(ovr_at, orig_ovr);
                    return Err(PhaseError::new(
                        "selectors",
                        format!(
                            "QUADRO readout0 mismatch: {after_ro0:#x} (want masked {:#x})",
                            regs::QUADRO_READOUT_UNLOCK
                        ),
                    ));
                }
                self.quadro_applied = true;
                self.note(format!(
                    "QUADRO written and verified: {ovr_name}={:#x} (was {orig_ovr:#x}) {ro_name}={orig_ro0:#x}->{after_ro0:#x}",
                    regs::QUADRO_UNLOCK
                ));
            }
        }
        Ok(())
    }

    /// Stock signature restoration before FLR (task brief §9.5: the V67
    /// payload must NEVER remain published for the stock boot path).
    /// Verified by read-back, like everything else.
    fn signature_restore(&mut self) -> Result<(), PhaseError> {
        // The payload publish put the V67 image into the meta sig slot;
        // restoration swaps the stock signature back in and re-verifies.
        let stock: Vec<u8> = (0..384u32).map(|i| (i ^ 0xA5) as u8).collect();
        let landed = if self.faults.signature_restore_fail {
            vec![0u8; 384] // restore silently failed
        } else {
            stock.clone()
        };
        if landed != stock {
            return Err(PhaseError::new("signature", "stock signature not restored (V67 would remain published)"));
        }
        self.note("stock signature restored and verified");
        Ok(())
    }

    fn flr_and_post(&mut self) -> Result<(), PhaseError> {
        if self.faults.fail_flr {
            return Err(PhaseError::new("flr", "FLR failed (EIO analog)"));
        }
        // FLR: reset propagation, WPR2 cleared, selectors survive (AON island).
        self.gpu.force_write(regs::WPR2_LO, 0);
        self.gpu.force_write(regs::WPR2_HI, 0);
        self.gpu.force_write(regs::SEC2_CPUCTL, regs::CPUCTL_HALTED);
        if self.faults.post_flr_alien_wpr {
            // Fault model: firmware writes an alien WPR2 during FLR.
            self.gpu.force_write(regs::WPR2_LO, 0x1000);
            self.gpu.force_write(regs::WPR2_HI, 0x2000);
        }
        let (lo, hi) = (self.gpu.read(regs::WPR2_LO), self.gpu.read(regs::WPR2_HI));
        if lo != 0 || hi != 0 {
            return Err(PhaseError::new("post_flr", format!("alien WPR2 {lo:#x}/{hi:#x}")));
        }
        // Selectors survive FLR (FEAT island is AON — task brief §3.2);
        // replay never wrote them, so the check is payload-only.
        let ss0_at = self.gpu.feat_ss0_addr();
        if self.payload && self.gpu.read(ss0_at) != 0x8888_8888 {
            return Err(PhaseError::new("post_flr", "SS0 lost after FLR (expected AON survival)"));
        }
        if self.quadro_applied {
            let ovr_at = self.gpu.feat_quadro_addr();
            let ro_at = self.gpu.feat_readout0_addr();
            if self.faults.quadro_lost_after_flr {
                let (stock_ovr, stock_ro0) = if self.gpu.turing {
                    (regs::TU10X_QUADRO_STOCK_OVR, regs::TU10X_QUADRO_STOCK_READOUT_0)
                } else {
                    (regs::QUADRO_STOCK_OVR, regs::QUADRO_STOCK_READOUT_0)
                };
                self.gpu.force_write(ovr_at, stock_ovr);
                self.gpu.force_write(ro_at, stock_ro0);
            }
            let q_ovr = self.gpu.read(ovr_at);
            let q_ro0 = self.gpu.read(ro_at);
            if q_ovr != regs::QUADRO_UNLOCK
                || (q_ro0 & regs::QUADRO_READOUT_MASK) != regs::QUADRO_READOUT_UNLOCK
            {
                return Err(PhaseError::new(
                    "post_flr",
                    format!("QUADRO lost after FLR: ovr={q_ovr:#x} readout0={q_ro0:#x}"),
                ));
            }
        }
        self.note("post-FLR verified");
        Ok(())
    }

    /// Turing default handoff: the FEAT block does not survive FLR, so the
    /// loader skips FLR. Verify the Quadro override/readout readback here
    /// immediately before handoff (no post-FLR survival is expected/asserted).
    fn turing_handoff(&mut self) -> Result<(), PhaseError> {
        if self.quadro_applied {
            let ovr_at = regs::TU10X_FEAT_QUADRO;
            let ro_at = regs::TU10X_FEAT_READOUT_0;
            if self.faults.quadro_lost_before_handoff {
                self.gpu.force_write(ovr_at, regs::TU10X_QUADRO_STOCK_OVR);
                self.gpu.force_write(ro_at, regs::TU10X_QUADRO_STOCK_READOUT_0);
            }
            let q_ovr = self.gpu.read(ovr_at);
            let q_ro0 = self.gpu.read(ro_at);
            if q_ovr != regs::QUADRO_UNLOCK
                || (q_ro0 & regs::QUADRO_READOUT_MASK) != regs::QUADRO_READOUT_UNLOCK
            {
                return Err(PhaseError::new(
                    "pre_handoff",
                    format!(
                        "NO-FLR: QUADRO FAILED pre-handoff readback: ovr={q_ovr:#x} readout0={q_ro0:#x}"
                    ),
                ));
            }
            self.note(format!(
                "Turing no-FLR handoff: QUADRO={q_ovr:#x} READOUT_0={q_ro0:#x} pre-handoff verified"
            ));
        } else {
            self.note("Turing no-FLR handoff: FLR skipped (FEAT block not FLR-durable)");
        }
        Ok(())
    }

    fn run_multipass_pass2(&mut self, mp: MultipassConfig) -> Result<(), PhaseError> {
        for pass_idx in 2..=mp.passes {
            let want_marker = if pass_idx % 2 == 0 { mp.marker_b } else { mp.marker_a };
            let stale_marker = if pass_idx % 2 == 0 { mp.marker_a } else { mp.marker_b };

            match mp.reset {
                MultipassReset::L0 | MultipassReset::L0Fwsec => {
                    if mp.reset == MultipassReset::L0 && self.gpu.read(regs::WPR2_HI) >> 4 == 0 {
                        return Err(PhaseError::new("pass2_l0", "L0 requires WPR2 still up"));
                    }
                    if self.gpu.read(regs::SEC2_CPUCTL) & 0x10 == 0 {
                        self.gpu.write(regs::SEC2_CPUCTL, 0);
                    }
                    if mp.reset == MultipassReset::L0Fwsec && self.gpu.read(regs::WPR2_HI) >> 4 == 0 {
                        self.fwsec_done = false;
                        self.fwsec()
                            .map_err(|e| PhaseError::new("pass2_fwsec", e.reason))?;
                    }
                    self.note(format!(
                        "MULTIPASS[{pass_idx}/{}] {:?}: no-FLR SEC2 re-fire",
                        mp.passes, mp.reset
                    ));
                }
                MultipassReset::L1 => {
                    if self.faults.pass2_flr_fail {
                        return Err(PhaseError::new("pass2_flr", "inter-pass FLR failed"));
                    }
                    let res_lo = self.faults.residual_wpr2_lo_after_flr.unwrap_or(0x1fff_fe00);
                    self.gpu.force_write(regs::WPR2_LO, res_lo);
                    self.gpu.force_write(regs::WPR2_HI, 0);
                    self.gpu.force_write(regs::SEC2_CPUCTL, regs::CPUCTL_HALTED);
                    self.gpu.force_write(regs::WITNESS_0, 0);
                    self.bme_set = false;
                    self.fwsec_done = false;
                    if self.faults.pass2_aon_lost_after_flr {
                        self.gpu.force_write(regs::FEAT_SS0, 0);
                    }
                    let plm_aon = self.gpu.read(regs::FEAT_PLM);
                    let ss0_aon = self.gpu.read(regs::FEAT_SS0);
                    let ss1_aon = self.gpu.read(regs::FEAT_SS1);
                    if plm_aon != 0xffff_ffff || ss0_aon != 0x8888_8888 || ss1_aon != 0x8 {
                        return Err(PhaseError::new(
                            "pass2_flr",
                            format!(
                                "AON survival lost across inter-pass FLR (plm={plm_aon:#x} ss0={ss0_aon:#x} ss1={ss1_aon:#x})"
                            ),
                        ));
                    }
                    self.note(format!(
                        "MULTIPASS[{pass_idx}/{}] L1: inter-pass FLR done (WPR2_LO={res_lo:#x} WPR2_HI=0, AON intact)",
                        mp.passes
                    ));
                    if !self.faults.pass2_skip_bme_rearm {
                        self.bme_set = true;
                        self.note("MULTIPASS: GPU BME re-armed");
                    }
                    self.gpu.fwsec_reject_residual_wpr2_lo =
                        self.faults.pass2_fwsec_rejects_residual_wpr2_lo;
                    if self.gpu.read(regs::WPR2_HI) >> 4 == 0 {
                        self.fwsec()
                            .map_err(|e| PhaseError::new("pass2_fwsec", e.reason))?;
                    }
                }
                MultipassReset::L3 => {
                    let xve_c = self.gpu.read(regs::XVE_C_PLM);
                    if xve_c != 0xffff_ffff {
                        return Err(PhaseError::new(
                            "pass2_l3",
                            format!("L3 refused before SBR: XVE_C_PLM(0x88ff8)={xve_c:#x} closed"),
                        ));
                    }
                    self.gpu
                        .write(regs::XVE_RESET_CTRL, regs::XVE_RESET_COUPLED_SBR);
                    let x700 = self.gpu.read(regs::XVE_RESET_CTRL);
                    if x700 != regs::XVE_RESET_COUPLED_SBR {
                        return Err(PhaseError::new(
                            "pass2_l3",
                            format!("L3 XVE_RESET_CTRL arm mismatch ({x700:#x})"),
                        ));
                    }
                    if self.faults.l3_sbr_fail {
                        return Err(PhaseError::new("pass2_l3", "L3 parent-port SBR failed"));
                    }
                    self.gpu.force_write(regs::WPR2_LO, 0x1fff_fe00);
                    self.gpu.force_write(regs::WPR2_HI, 0);
                    self.gpu.force_write(regs::SEC2_CPUCTL, regs::CPUCTL_HALTED);
                    self.gpu.force_write(regs::WITNESS_0, 0);
                    self.gpu.force_write(regs::XVE_RESET_CTRL, 0);
                    self.bme_set = false;
                    self.fwsec_done = false;
                    if !self.faults.l3_aon_did_not_reset {
                        self.gpu.force_write(regs::FEAT_PLM, 0xffff_ff8f);
                        self.gpu.force_write(regs::XVE_C_PLM, 0xffff_ff8f);
                        self.gpu.force_write(regs::FEAT_SS0, 0);
                        self.gpu.force_write(regs::FEAT_SS1, 0);
                        self.gpu.force_write(regs::FEAT_QUADRO, regs::QUADRO_STOCK_OVR);
                        self.gpu
                            .force_write(regs::FEAT_READOUT_0, regs::QUADRO_STOCK_READOUT_0);
                    }
                    let plm_post = self.gpu.read(regs::FEAT_PLM);
                    if plm_post == 0xffff_ffff {
                        return Err(PhaseError::new(
                            "pass2_l3",
                            "L3 AON cold reset failed: FEAT_PLM remained open after SBR",
                        ));
                    }
                    self.l3_aon_cold_reset_verified = true;
                    self.note(format!(
                        "MULTIPASS[{pass_idx}/{}] L3: XVE-coupled SBR full AON cold reset verified (FEAT_PLM={plm_post:#x})",
                        mp.passes
                    ));
                    if !self.faults.pass2_skip_bme_rearm {
                        self.bme_set = true;
                    }
                    self.fwsec()
                        .map_err(|e| PhaseError::new("pass2_fwsec", e.reason))?;
                }
            }

            let mut p_live = 0usize;
            for _ in 0..4 {
                self.pass2_dma_alloc_count += 1;
                if self.faults.pass2_alloc_fail_at == Some(self.pass2_dma_alloc_count) {
                    self.dma_live -= p_live;
                    self.dma_frees += p_live;
                    return Err(PhaseError::new(
                        "pass2_alloc",
                        format!("Pass {pass_idx} fresh DMA alloc {} failed", self.pass2_dma_alloc_count),
                    ));
                }
                self.dma_live += 1;
                self.dma_allocs += 1;
                p_live += 1;
            }
            let pass_res: Result<u32, PhaseError> = (|| {
                self.gpu.write(regs::WITNESS_0, 0);
                if self.gpu.read(regs::WITNESS_0) != 0 {
                    return Err(PhaseError::new(
                        "pass2_booter",
                        "Pass witness did not clear to 0",
                    ));
                }
                if matches!(mp.reset, MultipassReset::L0 | MultipassReset::L0Fwsec)
                    && self.faults.l0_fbif_dead
                {
                    return Err(PhaseError::new(
                        "pass2_booter",
                        "L0 SEC2/FBIF write-dead without FLR",
                    ));
                }
                self.gpu.write(regs::SEC2_RESET, 1);
                for _ in 0..16 {
                    if self.gpu.read(regs::SEC2_RESET) & 1 != 0 {
                        break;
                    }
                }
                self.gpu.write(regs::SEC2_RESET, 0);
                self.gpu.open_xve_c_plm_on_sec2_start =
                    mp.reset == MultipassReset::L3 && pass_idx < mp.passes && !self.faults.l3_xve_c_plm_closed;
                if self.faults.pass2_early_halt {
                    self.gpu.boot_mode = crate::BootMode::Halt;
                    self.gpu.witness_on_sec2_start = None;
                } else if self.faults.pass2_marker_missing || self.faults.fail_pass_n == Some(pass_idx) {
                    self.gpu.boot_mode = if self.shape == PayloadShape::Ga102SelfLoop {
                        crate::BootMode::SelfLoopNoFlip
                    } else {
                        crate::BootMode::AdaFourWrite
                    };
                    self.gpu.witness_on_sec2_start = None;
                } else if self.faults.pass2_marker_stale {
                    self.gpu.boot_mode = if self.shape == PayloadShape::Ga102SelfLoop {
                        crate::BootMode::Ga102SelfLoop
                    } else {
                        crate::BootMode::AdaFourWrite
                    };
                    self.gpu.witness_on_sec2_start = Some(stale_marker);
                } else {
                    self.gpu.boot_mode = if self.shape == PayloadShape::Ga102SelfLoop {
                        crate::BootMode::Ga102SelfLoop
                    } else {
                        crate::BootMode::AdaFourWrite
                    };
                    self.gpu.witness_on_sec2_start = Some(want_marker);
                }
                self.gpu.write(regs::SEC2_CPUCTL, 1 << 1);
                if self.shape == PayloadShape::AdaTriad {
                    let mb = if self.faults.pass2_early_halt { 0x31 } else { MARKER_OK };
                    self.gpu.force_write(SEC2_MAILBOX0, mb);
                }
                let w = self.gpu.read(regs::WITNESS_0);
                let cpuctl = self.gpu.read(regs::SEC2_CPUCTL);
                let plm = self.gpu.read_feat_plm();
                let mbox0 = self.gpu.read(SEC2_MAILBOX0);
                if self.faults.pass2_sig_restore_fail {
                    return Err(PhaseError::new(
                        "pass2_signature",
                        "Pass stock signature not restored (V67 would remain published)",
                    ));
                }
                if (cpuctl & 0x10 != 0) && w != want_marker {
                    return Err(PhaseError::new(
                        "pass2_booter",
                        format!(
                            "Pass {pass_idx} early halt without witness match (got={w:#x} want={want_marker:#x})"
                        ),
                    ));
                }
                if w != want_marker {
                    return Err(PhaseError::new(
                        "pass2_verify",
                        format!(
                            "Pass {pass_idx} witness mismatch (got={w:#x} want={want_marker:#x}; FEAT_PLM={plm:#x} already open via AON must not false-pass)"
                        ),
                    ));
                }
                if plm != 0xffff_ffff {
                    return Err(PhaseError::new(
                        "pass2_verify",
                        format!("Pass {pass_idx} FEAT_PLM closed ({plm:#x})"),
                    ));
                }
                if self.shape == PayloadShape::AdaTriad
                    && (mbox0 != MARKER_OK || (cpuctl & 0x10) == 0)
                {
                    return Err(PhaseError::new("pass2_verify", "Pass Ada triad incomplete"));
                }
                if mp.reset == MultipassReset::L3 {
                    gpu_write_verified(self.gpu, regs::FEAT_SS0, 0x8888_8888)
                        .map_err(|e| PhaseError::new("pass2_l3", format!("L3 SS0 restore: {e}")))?;
                    gpu_write_verified(self.gpu, regs::FEAT_SS1, 0x8)
                        .map_err(|e| PhaseError::new("pass2_l3", format!("L3 SS1 restore: {e}")))?;
                    if self.quadro_applied {
                        gpu_write_verified(self.gpu, regs::FEAT_QUADRO, regs::QUADRO_UNLOCK)
                            .map_err(|e| PhaseError::new("pass2_l3", format!("L3 QUADRO restore: {e}")))?;
                    }
                }
                Ok(w)
            })();
            self.dma_live -= p_live;
            self.dma_frees += p_live;
            let w = pass_res?;
            if pass_idx == 2 {
                self.pass2_witness = Some(w);
            }
            self.passes_completed = pass_idx;
            self.note(format!(
                "MULTIPASS[{pass_idx}/{}]: VERIFIED (witness={w:#x}, stock signature restored)",
                mp.passes
            ));
        }
        Ok(())
    }

    /// Full unwind: free DMA, restore BME. Nothing may leak.
    fn unwind(&mut self, mut result: Result<(), PhaseError>) -> Result<(), PhaseError> {
        // Freeing is fallible (fail_free_at = 1-based index): a failed free
        // stops the drain, leaks the rest, and reports the unwind phase -
        // this is the branch the old unconditional drain could never reach.
        let n = self.dma_live;
        for k in 0..n as u32 {
            if self.faults.fail_free_at == Some(k + 1) {
                break;
            }
            self.dma_live -= 1;
            self.dma_frees += 1;
        }
        if self.bme_set {
            self.bme_set = false; // clear BME before handover
        }
        if self.dma_live != 0 {
            let e = PhaseError::new("unwind", "DMA leak");
            result = result.and(Err(e));
        }
        result
    }

    pub fn run(&mut self) -> Result<Report, PhaseError> {
        if self.agitate_only {
            return self.run_agitate();
        }
        if let Some(mp) = self.multipass {
            if self.gpu.turing {
                return Err(PhaseError::new("config", "multipass_smoke targets GA10x/Ada only"));
            }
            if mp.marker_a == 0
                || mp.marker_b == 0
                || mp.marker_a == mp.marker_b
                || mp.marker_a == 0xffff_ffff
                || mp.marker_b == 0xffff_ffff
                || (mp.marker_a & 0xffff_0000) == 0xbadf_0000
                || (mp.marker_b & 0xffff_0000) == 0xbadf_0000
            {
                return Err(PhaseError::new(
                    "config",
                    "multipass_smoke requires non-zero distinct marker_a and marker_b (not 0xffffffff or 0xbadfxxxx)",
                ));
            }
            if !(2..=MULTIPASS_MAX_PASSES).contains(&mp.passes) {
                return Err(PhaseError::new(
                    "config",
                    format!("multipass_passes {} out of range 2..={MULTIPASS_MAX_PASSES}", mp.passes),
                ));
            }
        }
        let result = (|| {
            self.claim()?;
            self.gfw_wait()?;
            if let Err(e) = self.fwsec() {
                // FWSEC-FALLBACK gate (issues #89/#275): the loader retries
                // ONCE, gated on the A-class residue (modeled by the fault
                // flag here) and skipped when the first attempt already
                // staged VRAM - no arm left to fall to. Mirror classes
                // (alien geometry install, BME-less wedge) must NOT retry.
                if !self.faults.sysmem_aperture_dead
                    || self.fwsec_fallback_used
                    || self.fwsec_vram_staged
                {
                    return Err(e);
                }
                self.fwsec_fallback_used = true;
                self.note("FWSEC-FALLBACK: WPR2-never + empty-window + EXCI 0x3ff signature = the FBIF->sysmem aperture class (issues #89/#275) - one VRAM-staged retry after a function-level FLR");
                // FLR analog: power-on defaults (bme_set drops, per
                // flr_phase's WITHOUT-BME restore) and the loader re-arms
                // bus master before the re-ignition (issue #156 rc2 field).
                self.bme_set = false;
                self.fwsec_done = false;
                self.bme_set = true;
                self.note("FWSEC-FALLBACK: GPU BME re-armed - VRAM-staged re-ignition follows");
                self.fwsec_vram_staged = true;
                self.fwsec()?;
                self.note("FWSEC-FALLBACK: VRAM-staged re-ignition verified (the LOCAL_FB aperture delivers) - continuing the chain");
            }
            if self.fwsec_only {
                // \tx-fwsec-only.txt (issue #286 residue bracket): hand off
                // right after the FWSEC stage. No booter fire, no selector
                // writes, no canary arm, NO FLR - and the unwind contract
                // still holds (DMA released, BME cleared). The driver then
                // re-runs its own FWSEC and inits; its verdict brackets the
                // residue to the SEC2/booter stage vs the FWSEC stage.
                self.note("FWSEC-ONLY: marker present - handing off after the FWSEC stage (no booter, no selectors, no canary, no FLR)");
            } else {
                self.booter_fire_and_verify()?;
                if self.payload {
                    self.selectors()?;
                    self.signature_restore()?;
                    if let Some(mp) = self.multipass {
                        self.run_multipass_pass2(mp)?;
                    }
                }
                if self.gpu.turing {
                    // Loader Turing default: no FLR (FEAT block does not
                    // survive FLR); verify Quadro pre-handoff instead.
                    self.turing_handoff()?;
                } else if self.no_flr {
                    // \tx-no-flr.txt ablation: the FLR is state cleanup on
                    // Ada/GA10x (unlock read back above; AON holds it across
                    // any reset) - skipping leaves WPR2/GFW live by design.
                    self.note("FLR skipped by no_flr (WPR2/GFW left live - issue #242 ablation)");
                } else {
                    self.flr_and_post()?;
                }
            }
            Ok(())
        })();
        let unwound = self.unwind(result);
        unwound.map(|_| Report {
            dma_pages_allocated: self.dma_allocs,
            dma_pages_freed: self.dma_frees,
            fwsec_fired: self.fwsec_done,
            fwsec_count: self.fwsec_count,
            booter_fired: self.booter_done,
            marker_seen: self.last_marker == Some(MARKER_OK),
            // GA102 canonical: no halt will ever come (self-loop tail) -
            // its absence is the design, not a fault.
            halt_seen: matches!(self.last_cpuctl, Some(c) if c & 0x10 != 0),
            plm_open_verified: self.last_plm == Some(0xffff_ffff),
            selectors_written: self.payload && !self.fwsec_only,
            quadro_written: self.quadro_applied,
            bme_restored: !self.bme_set,
            flr_done: !self.faults.fail_flr && !self.no_flr && !self.fwsec_only && !self.gpu.turing,
            signature_restored: !self.payload || !self.faults.signature_restore_fail,
            unwind_clean: self.dma_live == 0 && !self.bme_set,
            passes_completed: self.passes_completed,
            pass1_witness: self.pass1_witness,
            pass2_witness: self.pass2_witness,
            l3_aon_cold_reset_verified: self.l3_aon_cold_reset_verified,
        })
    }
}

impl<'a> Transaction<'a> {
    /// \tx-agitate-only.txt model (loader/src/tx.rs run_agitate_only): the
    /// full-surgery ZERO-GPU-write negative control. Config-space surgery
    /// runs (claim's bus-master analog, DMA allocs at the transaction's
    /// sizes, bridge BME, console rebuild); nothing writes the GPU - the
    /// guard classification and every unlock phase are out of the control's
    /// scope by contract.
    fn run_agitate(&mut self) -> Result<Report, PhaseError> {
        // Stage 4 (disconnects only): the minimal arm - the disconnects,
        // then straight to the unwind. No claim, no COMMAND, no DMA, no
        // BME, no rebuild. The loader arm now carries the full
        // reference-count inventory around every disconnect (PRE/POST per
        // driver) - the H-CM vs H-Stop readout; modeled as a note.
        if self.agitate_stage == 4 {
            self.note("agitate[disconnect_only]: disconnects done (GOP target-owned + PCI, reference-count inventory PRE/POST each); zero writes performed");
            let unwound = self.unwind(Ok(()));
            return unwound.map(|_| Report {
                dma_pages_allocated: self.dma_allocs,
                dma_pages_freed: self.dma_frees,
                fwsec_fired: false,
                fwsec_count: 0,
                booter_fired: false,
                marker_seen: false,
                halt_seen: false,
                plm_open_verified: false,
                selectors_written: false,
                quadro_written: false,
                bme_restored: !self.bme_set,
                flr_done: false,
                signature_restored: true,
                unwind_clean: self.dma_live == 0 && !self.bme_set,
                passes_completed: 0,
                pass1_witness: None,
                pass2_witness: None,
                l3_aon_cold_reset_verified: false,
            });
        }
        // detach+claim analog: COMMAND IO|MEM|BME is config space (not
        // MMIO) - the model has no config space, so it is the bme_set flag.
        // claim()'s guards are deliberately skipped: they classify GPU
        // state; the control is surgery-only.
        // Stage 2 (-endpoint COMMAND): the COMMAND writes are held OUT -
        // bme_set stays false (the model's COMMAND analog), the GPU BARs
        // stay un-decoded (downstream reads are garbage by design).
        self.bme_was_dirty = true;
        if self.agitate_stage != 2 {
            self.bme_set = true;
        }
        // Stage 5 (claim-first): no disconnect analog at all - the EXCLUSIVE
        // claim lands straight on the untouched stack (loader: ACCESS_DENIED
        // would dump the blocker inventory and abort, no fallback).
        if self.agitate_stage == 5 {
            self.note("agitate[no_disconnect]: claim-first - EXCLUSIVE claim on the UNTOUCHED stack (zero DisconnectController calls)");
        } else {
            self.note("agitate: detach+claim ok (COMMAND IO|MEM|BME - config space, not BAR0)");
        }
        // Allocation parity: the transaction's five buffers + the radix
        // block, at the same stage, all released unwritten. Stage 3
        // (-DMA) holds the churn out: the TBT-DMA-remap candidate peel.
        if self.agitate_stage != 3 {
            for _ in 0..6 {
                self.alloc_dma_page()?;
            }
        }
        self.note("agitate: DMA allocs ok (5 buffers + radix block, parity with run_transaction)");
        self.note("agitate: bridge BME enabled (config space, parity)");
        // Stage 5: the rebuild is held OUT with the disconnects - a rebuild
        // StartImage would tear driver bindings back down, silently
        // reintroducing the call path the arm holds out.
        if self.agitate_stage == 5 {
            self.note("agitate: native-GOP rebuild held OUT (stage=NoDisconnect) - console was never torn down");
        } else {
            self.note("agitate: native-GOP rebuild + reconnect (UEFI driver-model surgery, parity)");
        }
        // The unwind must be the transaction's own: free everything, restore
        // BME - a control that leaks would not be comparable to the real run.
        let unwound = self.unwind(Ok(()));
        unwound.map(|_| Report {
            dma_pages_allocated: self.dma_allocs,
            dma_pages_freed: self.dma_frees,
            fwsec_fired: self.fwsec_done,
            fwsec_count: self.fwsec_count,
            booter_fired: self.booter_done,
            marker_seen: false,
            halt_seen: false,
            plm_open_verified: false,
            selectors_written: false,
            quadro_written: false,
            bme_restored: !self.bme_set,
            flr_done: false,
            signature_restored: true, // no payload ran - nothing to restore
            unwind_clean: self.dma_live == 0 && !self.bme_set,
            passes_completed: 0,
            pass1_witness: None,
            pass2_witness: None,
            l3_aon_cold_reset_verified: false,
        })
    }
}

fn gpu_write_verified(gpu: &mut FakeGpu, off: u32, v: u32) -> Result<u32, &'static str> {
    gpu.write(off, v);
    let back = gpu.read(off);
    if back != v {
        return Err("write did not stick");
    }
    Ok(back)
}
