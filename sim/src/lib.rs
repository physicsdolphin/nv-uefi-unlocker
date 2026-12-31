//! Behavioral fake-MMIO GPU model + transaction scenarios.
//!
//! Behavior port of gpu-unlock tests/test_unlock_adapter.c (GPL-2.0-only;
//! independent Rust implementation, knobs and quirks preserved 1:1 where
//! the hardware dictates them):
//! - SS1 is a 4-bit register (writes mask to 0xf, as on the card)
//! - engine reset registers propagate after N reads (reset_delay)
//! - SEC2 boot modes: 0 = full boot opens FEAT_OVR_PLM (the payload
//!   effect), 2 = PLM stuck open pre-transaction, 3 = HALT
//! - FWSEC-FRTS start installs WPR2 (the guard's "already initialized")
//! - selector_bad: SS0/SS1 writes silently dropped (privilege failure)
//! - GFW completion can arrive late (FB size register pops after N reads)
//!
//! The PLM write-filter itself (host L0 writes dropped unless PLM open) is
//! the core privilege model and lives here too.

/// BAR0 offsets (pinned 610.43.03 GA102 headers via gpu-unlock gfw_eval.h;
/// cross-checked against task brief §3.2).
pub mod regs {
    pub const GFW_PLM: u32 = 0x0011_8128;
    pub const GFW_BOOT: u32 = 0x0011_8234;
    pub const GFW_CPUCTL: u32 = 0x0011_0100;
    pub const FB_SIZE_MIB: u32 = 0x0011_83a4;
    /// BSI_SCRATCH15: bits 31:29 = handoff state (1 = DONE).
    pub const BSI_SCRATCH15: u32 = 0x0011_80fc;
    pub const MMU_PLM: u32 = 0x001f_a7c8;
    pub const WPR2_LO: u32 = 0x001f_a824;
    pub const WPR2_HI: u32 = 0x001f_a828;
    pub const WPR_PLM: u32 = 0x001f_a7c4; // Ada chain write #3
    pub const WPRCFG_PLM: u32 = 0x001f_a7cc; // Ada chain write #1 (value 0xfffff0ff!)
    pub const FBPA_PLM: u32 = 0x009a_0148; // Ada chain write #2
    pub const SEC2_BASE: u32 = 0x0084_0000;
    pub const SEC2_CPUCTL: u32 = SEC2_BASE + 0x100;
    pub const SEC2_BOOTVEC: u32 = SEC2_BASE + 0x130;
    pub const SEC2_RESET: u32 = SEC2_BASE + 0x3c0;
    pub const FEAT_PLM: u32 = 0x0082_3804;
    pub const FEAT_QUADRO: u32 = 0x0082_3808;
    pub const FEAT_READOUT_0: u32 = 0x0082_3814;
    pub const FEAT_SS0: u32 = 0x0082_381c;
    pub const FEAT_SS1: u32 = 0x0082_3820;
    pub const XVE_PLM: u32 = 0x0008_8ff4;
    pub const XVE_C_PLM: u32 = 0x0008_8ff8;
    pub const XVE_RESET_CTRL: u32 = 0x0008_8700;
    pub const XVE_RESET_COUPLED_SBR: u32 = 0x0002_0002;
    pub const RECONFIG_PLM: u32 = 0x0082_00d8;
    pub const OPT_FEATURE_FUSES_OVR_DIS: u32 = 0x0082_03f0;

    // Turing FECS FEATURE block (`0x4096xx`) and its master disable fuse.
    // Addresses mirror loader/src/tx_booter.rs + tx.rs.
    pub const TU10X_FEAT_PLM: u32 = 0x0040_9650;
    pub const TU10X_FEAT_QUADRO: u32 = 0x0040_9654;
    pub const TU10X_FEAT_READOUT_0: u32 = 0x0040_9660;
    pub const TU10X_FEAT_SS0: u32 = 0x0040_9664;
    pub const TU10X_FEAT_READOUT: u32 = 0x0040_9668;
    pub const TU10X_FEAT_SS1: u32 = 0x0040_966c;
    pub const TU10X_OPT_FEATURE_FUSES_OVR_DIS: u32 = 0x0002_13f0;

    pub const QUADRO_UNLOCK: u32 = 0x0390_0888;
    pub const QUADRO_READOUT_MASK: u32 = 0x0000_033f;
    pub const QUADRO_READOUT_UNLOCK: u32 = 0x0000_0300;
    pub const QUADRO_STOCK_OVR: u32 = 0x0100_0182;
    pub const QUADRO_STOCK_READOUT_0: u32 = 0x0000_0233;
    pub const TU10X_QUADRO_STOCK_OVR: u32 = 0x0010_0080;
    pub const TU10X_QUADRO_STOCK_READOUT_0: u32 = 0x0000_02f3;
    pub const TU10X_QUADRO_READOUT_UNLOCK: u32 = 0x0000_03c0;
    pub const TU10X_QUADRO_STOCK_READOUT: u32 = 0x0040_0080;

    /// PBUS SW scratch witness register (0x1480 = CANARY_A / witness slot 0).
    pub const WITNESS_0: u32 = 0x0000_1480;

    pub const GFW_BOOT_COMPLETED: u32 = 0xff;
    pub const CPUCTL_HALTED: u32 = 0x10;
}

/// Registers a host write may only reach once the FEAT_OVR_PLM mask is open.
/// The gate register itself is included on purpose: it is writable from the
/// payload (heavy-secure) only, never from the host.
pub fn is_plm_protected(off: u32) -> bool {
    matches!(
        off,
        regs::FEAT_PLM
            | regs::FEAT_QUADRO
            | regs::FEAT_SS0
            | regs::FEAT_SS1
            | regs::TU10X_FEAT_PLM
            | regs::TU10X_FEAT_QUADRO
            | regs::TU10X_FEAT_SS0
            | regs::TU10X_FEAT_SS1
            | regs::WPRCFG_PLM
            | regs::WPR_PLM
            | regs::FBPA_PLM
    )
}

/// True for the Turing FECS FEATURE block registers.
pub fn is_turing_feat(off: u32) -> bool {
    (0x0040_9600..0x0040_9700).contains(&off)
}

/// What the fake SEC2 does when started.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum BootMode {
    /// Full boot: the V67 effect — FEAT_OVR_PLM opens to 0xffffffff.
    #[default]
    Full,
    /// Ada four-write chain (single fire, gpu-unlock-ada AD102 payload):
    /// WPR_CFG=0xfffff0ff, FBPA/WPR/FEAT=0xffffffff, then marker+HALT.
    AdaFourWrite,
    /// GA102 canonical V67 (single FEAT PLM write + fill self-loop tail):
    /// the PLM opens and the core KEEPS RUNNING in the self-loop - no
    /// marker, no halt, ever (issue #6: the canonical wait is the PLM
    /// flip; a halt during the wait is the failure sign).
    Ga102SelfLoop,
    /// GA102 pathology: the core spins (PC in the fill loop) but the PLM
    /// never opens - the ROP's write was dropped. The wait_plm verdict
    /// must be a timeout, not a success.
    SelfLoopNoFlip,
    /// PLM stuck open before the transaction (guard: -EALREADY analog).
    PlmStuckOpen,
    /// SEC2 HALTs after start (marker path).
    Halt,
}

#[derive(Default)]
pub struct FakeGpu {
    pub regs: Vec<u32>,
    /// Turing/FECS-family transaction (FEAT block at 0x4096xx, FEAT not
    /// FLR-durable -> the default handoff skips FLR; master disable 0x213f0).
    pub turing: bool,
    /// Host-write ledger: EVERY attempted `write()` lands here, including
    /// writes the PLM privilege model silently drops - the zero-write
    /// contracts (agitate control, readonly rounds) assert against
    /// attempts, not effects. `force_write` stays out: it models the
    /// device's own (heavy-secure / fixture) writes, not host attempts.
    pub writes: Vec<(u32, u32)>,
    /// Resets: writes take effect only after `reset_delay` reads.
    pub reset_delay: u32,
    reset_pending: [Option<(usize, u32)>; 2], // (reg index, reads so far)
    /// Drop SS0 (1) / SS1 (2) host writes silently.
    pub selector_bad: u32,
    /// Drop FEAT_QUADRO (0x823808) host writes silently.
    pub quadro_bad: bool,
    /// Latch FEAT_QUADRO writes but leave FEAT_READOUT_0 unchanged (models a
    /// die/SKU where 0x823808 does not drive the expected 0x823814 readout).
    pub quadro_readout_stuck: bool,
    /// What SEC2 start does.
    pub boot_mode: BootMode,
    /// FWSEC-FRTS WPR2 installed on GSP start: (lo, hi).
    pub fwsec_wpr: Option<(u32, u32)>,
    /// GFW completes only after this many reads of GFW_BOOT (0 = already done).
    pub gfw_late_reads: u32,
    gfw_reads: u32,
    /// Optional witness word written to `regs::WITNESS_0` (0x1480) by the
    /// payload on SEC2 START in Full / AdaFourWrite / Ga102SelfLoop modes.
    pub witness_on_sec2_start: Option<u32>,
    /// Model FWSEC refusing to re-establish WPR2 when a non-cold residual
    /// `WPR2_LO` (neither 0 nor 0x1ffffe00) remains after FLR.
    pub fwsec_reject_residual_wpr2_lo: bool,
    /// When true, SEC2 start in payload modes also opens `XVE_C_PLM` (`0x88ff8`)
    /// so the host can arm `XVE_RESET_CTRL` (`0x88700`) for L3 SBR.
    pub open_xve_c_plm_on_sec2_start: bool,
}

impl FakeGpu {
    /// Cold powered-on GA102-class card with the unlock already effective
    /// (fixture mirrors test_unlock_adapter.c setup()).
    /// Locked cold card as the transaction finds it (guards pass).
    /// `drift` models the AD107-measured boot-to-boot SS0/SS1 variance:
    /// selector override registers are NOT deterministic cold.
    pub fn new_locked_cold(drift: Option<(u32, u32)>) -> Self {
        let mut gpu = Self::new_unlocked_fixture();
        gpu.force_write(regs::FEAT_PLM, 0xffff_ff8f); // locked baseline
        let (ss0, ss1) = drift.unwrap_or((0x0000_0001, 0x0000_0001));
        gpu.force_write(regs::FEAT_SS0, ss0);
        gpu.force_write(regs::FEAT_SS1, ss1 & 0xf);
        gpu.force_write(regs::FEAT_QUADRO, regs::QUADRO_STOCK_OVR);
        gpu.force_write(regs::FEAT_READOUT_0, regs::QUADRO_STOCK_READOUT_0);
        gpu.force_write(regs::OPT_FEATURE_FUSES_OVR_DIS, 0);
        gpu.force_write(regs::XVE_C_PLM, 0xffff_ff8f);
        gpu.force_write(regs::XVE_RESET_CTRL, 0);
        gpu.force_write(regs::WPR2_LO, 0x1fff_fe00); // disarmed window
        gpu.force_write(regs::WPR2_HI, 0);
        gpu
    }

    /// Turing (TU10x/TU11x) locked cold card: FEAT block at 0x4096xx,
    /// Quadro override stock 0x00100080 / readout 0x2f3 as measured on
    /// RTX 2070 TU106 `1f07`, master disable at the shifted fuse bank
    /// 0x213f0 (0x8203f0 is PLM-blocked / wrong-bank on Turing).
    pub fn new_turing_locked_cold(drift: Option<(u32, u32)>) -> Self {
        let mut gpu = Self::new_locked_cold(drift);
        gpu.turing = true;
        gpu.force_write(regs::TU10X_FEAT_PLM, 0xffff_ff8f);
        let (ss0, ss1) = drift.unwrap_or((0, 0));
        gpu.force_write(regs::TU10X_FEAT_SS0, ss0);
        gpu.force_write(regs::TU10X_FEAT_SS1, ss1 & 0xf);
        gpu.force_write(regs::TU10X_FEAT_QUADRO, regs::TU10X_QUADRO_STOCK_OVR);
        gpu.force_write(regs::TU10X_FEAT_READOUT_0, regs::TU10X_QUADRO_STOCK_READOUT_0);
        gpu.force_write(regs::TU10X_FEAT_READOUT, regs::TU10X_QUADRO_STOCK_READOUT);
        gpu.force_write(regs::TU10X_OPT_FEATURE_FUSES_OVR_DIS, 0);
        gpu
    }

    pub fn feat_plm_addr(&self) -> u32 {
        if self.turing { regs::TU10X_FEAT_PLM } else { regs::FEAT_PLM }
    }
    pub fn feat_ss0_addr(&self) -> u32 {
        if self.turing { regs::TU10X_FEAT_SS0 } else { regs::FEAT_SS0 }
    }
    pub fn feat_ss1_addr(&self) -> u32 {
        if self.turing { regs::TU10X_FEAT_SS1 } else { regs::FEAT_SS1 }
    }
    pub fn feat_quadro_addr(&self) -> u32 {
        if self.turing { regs::TU10X_FEAT_QUADRO } else { regs::FEAT_QUADRO }
    }
    pub fn feat_readout0_addr(&self) -> u32 {
        if self.turing { regs::TU10X_FEAT_READOUT_0 } else { regs::FEAT_READOUT_0 }
    }
    pub fn feat_ffdo_addr(&self) -> u32 {
        if self.turing { regs::TU10X_OPT_FEATURE_FUSES_OVR_DIS } else { regs::OPT_FEATURE_FUSES_OVR_DIS }
    }
    pub fn read_feat_plm(&mut self) -> u32 {
        let at = self.feat_plm_addr();
        self.read(at)
    }

    pub fn new_unlocked_fixture() -> Self {
        let mut gpu = Self {
            regs: vec![0; 0xA00_000 / 4],
            boot_mode: BootMode::Full,
            ..Self::default()
        };
        gpu.w32(regs::GFW_BOOT, regs::GFW_BOOT_COMPLETED); // GFW done
        gpu.w32(regs::GFW_CPUCTL, regs::CPUCTL_HALTED);
        gpu.w32(regs::FB_SIZE_MIB, 0x6000);
        gpu.w32(regs::FEAT_PLM, 0xffff_fff8 | 0x7); // fully open fixture
        gpu.w32(regs::FEAT_SS0, 0x8888_8888);
        gpu.w32(regs::FEAT_SS1, 0x0);
        gpu.w32(regs::WPR2_LO, 0xffff_fff0); // pre-armed window, hi=0
        gpu.w32(regs::WPR2_HI, 0);
        gpu.regs[0] = 0x1720_00a1; // PMC_BOOT_0 chip id
        gpu
    }

    fn idx(&self, off: u32) -> usize {
        (off / 4) as usize
    }
    fn w32(&mut self, off: u32, v: u32) {
        let i = self.idx(off);
        self.regs[i] = v;
    }
    /// Bypass the behavior model (fixture setup / fault injection only).
    pub fn force_write(&mut self, off: u32, v: u32) {
        self.w32(off, v);
    }

    pub fn read(&mut self, off: u32) -> u32 {
        let i = self.idx(off);
        // GFW late completion: FB size pops once boot completes.
        if off == regs::GFW_BOOT && self.gfw_late_reads > 0 {
            self.gfw_reads += 1;
            if self.gfw_reads >= self.gfw_late_reads {
                self.w32(regs::GFW_BOOT, regs::GFW_BOOT_COMPLETED);
                self.w32(regs::FB_SIZE_MIB, 0x6000);
            }
        }
        // Reset propagation: pending reset completes after N reads.
        for eng in 0..2 {
            if let Some((reg, seen)) = self.reset_pending[eng] {
                if reg == i {
                    let seen = seen + 1;
                    self.reset_pending[eng] = Some((reg, seen));
                    if seen >= self.reset_delay {
                        self.regs[i] = 1; // RESET_TRUE analog
                        self.reset_pending[eng] = None;
                    }
                }
            }
        }
        self.regs[i]
    }

    pub fn write(&mut self, off: u32, v: u32) {
        // Ledger FIRST: the zero-write contracts measure attempts, so even a
        // PLM-dropped write must show up here.
        self.writes.push((off, v));
        // Privilege model (AGENTS §2 / task brief §3.2): a host write to a
        // PLM-protected register is SILENTLY DROPPED while the block's mask
        // reads locked. This has to cover the mask register itself and every
        // register the payload chain writes - not just the two selectors.
        // Otherwise "open 0x823804 from the host", which the silicon refuses
        // outright, is the one wrong implementation the model cannot catch,
        // and M2 exists precisely to catch it.
        // Deliberately NOT filtered: WPR2_LO/HI (the reference re-arms them
        // from the host before every fire; they are GFW-owned, not PLM-gated).
        let plm_reg = if is_turing_feat(off) { regs::TU10X_FEAT_PLM } else { regs::FEAT_PLM };
        let plm_open = self.regs[self.idx(plm_reg)] == 0xffff_ffff;
        if !plm_open && is_plm_protected(off) {
            return; // silently dropped, as the hardware does
        }
        if off == regs::XVE_C_PLM {
            return; // heavy-secure only
        }
        if off == regs::XVE_RESET_CTRL && self.regs[self.idx(regs::XVE_C_PLM)] != 0xffff_ffff {
            return; // gated by XVE_C_PLM (0x88ff8)
        }
        if (off == regs::FEAT_SS0 || off == regs::TU10X_FEAT_SS0) && self.selector_bad == 1 {
            return;
        }
        if off == regs::FEAT_SS1 || off == regs::TU10X_FEAT_SS1 {
            if self.selector_bad == 2 {
                return;
            }
            self.w32(off, v & 0xf); // 4-bit register, as on the card
            return;
        }
        if off == regs::FEAT_QUADRO || off == regs::TU10X_FEAT_QUADRO {
            if self.quadro_bad {
                return;
            }
            self.w32(off, v);
            if !self.quadro_readout_stuck {
                // Project NV_FUSE_FEATURE_OVERRIDE_QUADRO override fields
                // into the family's FEATURE_READOUT while keeping ECC bits
                // [31:12], Turing bits 6/7, and any non-overridden fields
                // intact (same field layout at 0x409654/0x409660).
                let ro_addr = if off == regs::TU10X_FEAT_QUADRO {
                    regs::TU10X_FEAT_READOUT_0
                } else {
                    regs::FEAT_READOUT_0
                };
                let mut ro0 = self.regs[self.idx(ro_addr)];
                if (v >> 3) & 1 != 0 {
                    ro0 = (ro0 & !0x3) | (v & 0x3);
                }
                if (v >> 7) & 1 != 0 {
                    ro0 = (ro0 & !(0x3 << 2)) | (((v >> 4) & 0x3) << 2);
                }
                if (v >> 11) & 1 != 0 {
                    ro0 = (ro0 & !(0x3 << 4)) | (((v >> 8) & 0x3) << 4);
                }
                if (v >> 23) & 1 != 0 {
                    ro0 = (ro0 & !(1 << 8)) | (((v >> 20) & 1) << 8);
                }
                if (v >> 25) & 1 != 0 {
                    ro0 = (ro0 & !(1 << 9)) | (((v >> 24) & 1) << 9);
                }
                self.w32(ro_addr, ro0);
            }
            return;
        }

        self.w32(off, v);

        // Engine reset: arm propagation delay when asserting; de-assert is
        // immediate (the modelled hardware invariant, AGENTS §9.2: the real
        // ksec2ResetHw_TU102 ENDS at RESET_FALSE - a reset left asserted
        // makes later host reads return FECS_PRI_RESET and the scrub wait
        // never completes, which the model must be able to represent).
        if off == regs::SEC2_RESET && self.reset_delay > 0 {
            let i = self.idx(off);
            if v & 1 != 0 {
                self.regs[i] = 0;
                self.reset_pending[0] = Some((i, 0));
            } else {
                self.regs[i] = 0;
                self.reset_pending[0] = None;
            }
        }

        // GSP start (FWSEC BOOT_WITH_LOADER analog): install WPR2.
        if off == regs::GFW_CPUCTL && v & 2 != 0 { // START = bit 1 (real chip)
            let cur_lo = self.regs[self.idx(regs::WPR2_LO)];
            let residual_rejected =
                self.fwsec_reject_residual_wpr2_lo && cur_lo != 0 && cur_lo != 0x1fff_fe00;
            if !residual_rejected {
                if let Some((lo, hi)) = self.fwsec_wpr {
                    self.w32(regs::WPR2_LO, lo);
                    self.w32(regs::WPR2_HI, hi);
                }
            }
            self.w32(regs::GFW_CPUCTL, regs::CPUCTL_HALTED);
        }

        // SEC2 start: the payload effect. Full mode = payload executed:
        // marker path ends with SEC2 HALTED and the PLM opened (triad).
        if off == regs::SEC2_CPUCTL && v & 2 != 0 { // START = bit 1 (real chip)
            match self.boot_mode {
                BootMode::Full => {
                    let plm = if self.turing { regs::TU10X_FEAT_PLM } else { regs::FEAT_PLM };
                    self.w32(plm, 0xffff_ffff);
                    if let Some(w) = self.witness_on_sec2_start {
                        self.w32(regs::WITNESS_0, w);
                    }
                    self.w32(regs::SEC2_CPUCTL, regs::CPUCTL_HALTED);
                }
                BootMode::AdaFourWrite => {
                    // Single-fire four-write chain + marker, then HALT.
                    self.w32(regs::WPRCFG_PLM, 0xffff_f0ff); // [11:8] left clear!
                    self.w32(regs::FBPA_PLM, 0xffff_ffff);
                    self.w32(regs::WPR_PLM, 0xffff_ffff);
                    self.w32(regs::FEAT_PLM, 0xffff_ffff);
                    if self.open_xve_c_plm_on_sec2_start {
                        self.w32(regs::XVE_C_PLM, 0xffff_ffff);
                    }
                    if let Some(w) = self.witness_on_sec2_start {
                        self.w32(regs::WITNESS_0, w);
                    }
                    self.w32(regs::SEC2_CPUCTL, regs::CPUCTL_HALTED);
                }
                BootMode::Ga102SelfLoop => {
                    // One write (FEAT PLM), then the fill self-loop: the
                    // core keeps running, mailbox0 keeps the meta pointer.
                    self.w32(regs::FEAT_PLM, 0xffff_ffff);
                    if self.open_xve_c_plm_on_sec2_start {
                        self.w32(regs::XVE_C_PLM, 0xffff_ffff);
                    }
                    if let Some(w) = self.witness_on_sec2_start {
                        self.w32(regs::WITNESS_0, w);
                    }
                    self.w32(regs::SEC2_CPUCTL, 0);
                }
                BootMode::SelfLoopNoFlip => {
                    // Spinning in the fill loop, write dropped: no PLM, no
                    // halt - the wait must time out.
                    self.w32(regs::SEC2_CPUCTL, 0);
                }
                BootMode::PlmStuckOpen => self.w32(regs::SEC2_CPUCTL, !0u32), // C boot_mode 2
                BootMode::Halt => self.w32(regs::SEC2_CPUCTL, regs::CPUCTL_HALTED),
            }
        }
    }
}

/// Transaction guards (task brief §9.6 semantics, -EBUSY / -EALREADY kept
/// as error strings until the real error enum lands).
pub fn wpr2_cold_guard(gpu: &mut FakeGpu) -> Result<(), &'static str> {
    let hi = gpu.read(regs::WPR2_HI);
    if hi != 0 {
        return Err("EBUSY: WPR2 already initialized this power cycle");
    }
    Ok(())
}

pub fn plm_cold_guard(gpu: &mut FakeGpu) -> Result<(), &'static str> {
    let plm = gpu.read(regs::FEAT_PLM);
    if plm == 0xffff_ffff {
        return Err("EALREADY: FEAT PLM already open (unlocked or not cold)");
    }
    Ok(())
}

/// Write-and-read-back — the ONLY success criterion (constitution §1).
pub fn write_verified(gpu: &mut FakeGpu, off: u32, v: u32) -> Result<u32, &'static str> {
    gpu.write(off, v);
    let back = gpu.read(off);
    if back != v {
        return Err("write did not stick (privilege drop or masked field)");
    }
    Ok(back)
}

/// Apply a synthesized payload write chain (a falcgen `synth` policy list)
/// through the behavior model. Payload writes execute in heavy-secure —
/// they land regardless of the host PLM filter, which only guards host
/// (L0) writes — so the chain is applied with force_write and checked by
/// readback; the caller then asserts the gate verdicts and may follow up
/// with host-side writes (constitution §1: readback only). The chain
/// literals in the test below mirror falcgen's preset_ss / preset_bar1 —
/// keep in sync (falcgen pins the payload bytes; this pins the behavior).
pub fn run_payload_chain(gpu: &mut FakeGpu, writes: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut rb = Vec::with_capacity(writes.len());
    for &(off, v) in writes {
        gpu.force_write(off, v);
        rb.push((off, gpu.read(off)));
    }
    rb
}

#[cfg(test)]
mod payload_chain {
    use super::*;

    /// Default falcgen preset_ss("ad102") chain (pinned to 4964b490… on the
    /// falcgen/assets side): six-write grammar carrying FEAT_PLM, XVE_PLM and
    /// RECONFIG_PLM; every write must hold on readback and the host SS pair
    /// still lands only through the opened FEAT gate.
    #[test]
    fn ad102_default_chain_opens_feat_xve_reconfig_gates() {
        let mut gpu = FakeGpu::new_locked_cold(None);
        let chain: [(u32, u32); 3] = [
            (regs::FEAT_PLM, 0xffff_ffff),
            (regs::XVE_PLM, 0xffff_ffff),
            (regs::RECONFIG_PLM, 0xffff_ffff),
        ];
        let rb = run_payload_chain(&mut gpu, &chain);
        assert_eq!(rb, chain);
        assert_eq!(gpu.read(regs::FEAT_PLM), 0xffff_ffff);
        assert_eq!(gpu.read(regs::XVE_PLM), 0xffff_ffff);
        assert_eq!(gpu.read(regs::RECONFIG_PLM), 0xffff_ffff);
        write_verified(&mut gpu, regs::FEAT_SS0, 0x8888_8888).expect("SS0 after PLM open");
        write_verified(&mut gpu, regs::FEAT_SS1, 0x8).expect("SS1 after PLM open");
    }

    /// Legacy gpu-unlock-ada four-write chain (44c36b2d…, still reproducible
    /// through `synth_ad102` with literal writes; retained for comparison):
    /// opens WPR_CFG/FBPA/WPR/FEAT and holds every construction value.
    #[test]
    fn legacy_ad102_four_write_chain_opens_wpr_and_feat_gates() {
        let mut gpu = FakeGpu::new_locked_cold(None);
        let bar1: [(u32, u32); 4] = [
            (0x001f_a7cc, 0xffff_f0ff), // WPR_CFG
            (0x009a_0148, 0xffff_ffff), // FBPA
            (0x001f_a7c4, 0xffff_ffff), // WPR
            (0x0082_3804, 0xffff_ffff), // FEAT PLM
        ];
        let rb = run_payload_chain(&mut gpu, &bar1);
        assert_eq!(rb[3], (0x0082_3804, 0xffff_ffff));
        assert_eq!(gpu.read(regs::FEAT_PLM), 0xffff_ffff);
        assert_eq!(gpu.read(regs::WPRCFG_PLM), 0xffff_f0ff);
        assert_eq!(gpu.read(regs::FBPA_PLM), 0xffff_ffff);
        assert_eq!(gpu.read(regs::WPR_PLM), 0xffff_ffff);
        write_verified(&mut gpu, regs::FEAT_SS0, 0x8888_8888).expect("SS0 after PLM open");
        write_verified(&mut gpu, regs::FEAT_SS1, 0x8).expect("SS1 after PLM open");
    }

    /// The payload opens the gate; the host harvests it. Before the chain,
    /// the same host write is silently dropped (the privilege model).
    #[test]
    fn host_ss_write_dropped_before_chain_lands_after() {
        let mut gpu = FakeGpu::new_locked_cold(None);
        assert!(write_verified(&mut gpu, regs::FEAT_SS0, 0x8888_8888).is_err());
        let ss: [(u32, u32); 1] = [(0x0082_3804, 0xffff_ffff)]; // ga102 preset_ss
        run_payload_chain(&mut gpu, &ss);
        write_verified(&mut gpu, regs::FEAT_SS0, 0x8888_8888).expect("SS0 after PLM open");
    }

    /// 40-series post-unlock SBR model (AON/PLM island survives; the
    /// reset-domain scratch + XVE page pair state clear). The loader's
    /// POST-REBAR readback is the field gate; this pins the modeled
    /// invariant on which the deferred ReBAR ordering relies.
    #[test]
    fn ada_post_unlock_sbr_keeps_unlock_and_gates_while_clearing_pair_state() {
        let mut gpu = FakeGpu::new_locked_cold(None);
        let chain: [(u32, u32); 3] = [
            (regs::FEAT_PLM, 0xffff_ffff),
            (regs::XVE_PLM, 0xffff_ffff),
            (regs::RECONFIG_PLM, 0xffff_ffff),
        ];
        run_payload_chain(&mut gpu, &chain);
        write_verified(&mut gpu, regs::FEAT_SS0, 0x8888_8888).unwrap();
        write_verified(&mut gpu, regs::FEAT_SS1, 0x8).unwrap();
        gpu.force_write(0x0008_8610, 0x0000_1d01); // advertise field 10
        gpu.force_write(0x0008_8bc0, 0x0000_0f01); // select stock 32G
        gpu.force_write(0x0000_1480, 0x0164_c0de); // scratch canary
        gpu.force_write(0x0000_1484, 0x0165_cafe);
        // SBR resets the XVE page data + PBUS scratch (measured reset-domain
        // behavior), while the AON FEAT block and PLM latches persist.
        gpu.force_write(0x0008_8610, 0);
        gpu.force_write(0x0008_8bc0, 0);
        gpu.force_write(0x0000_1480, 0);
        gpu.force_write(0x0000_1484, 0);
        assert_eq!(gpu.read(regs::FEAT_PLM), 0xffff_ffff);
        assert_eq!(gpu.read(regs::FEAT_SS0), 0x8888_8888);
        assert_eq!(gpu.read(regs::FEAT_SS1), 0x8);
        assert_eq!(gpu.read(regs::XVE_PLM), 0xffff_ffff);
        assert_eq!(gpu.read(regs::RECONFIG_PLM), 0xffff_ffff);
        write_verified(&mut gpu, 0x0008_8610, 0x0000_1d01).expect("pair after post-unlock SBR");
    }
}

#[cfg(test)]
mod scenarios;
#[cfg(test)]
mod scenarios2;

pub mod devpath;
pub mod chain_scope;
pub mod log_gate;
pub mod keygate;
pub mod gate_parse;
pub mod dma;
pub mod layout;
pub mod radix;
pub mod transaction;
pub mod gsp_version_swap;
pub mod booter_diag;
pub mod gop_order;
pub mod ebswatch_gate;
pub mod port_diag;
pub mod console_auto;
