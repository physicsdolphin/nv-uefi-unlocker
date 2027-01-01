//! M3-class transaction machinery - behavioral port of unlock_610.c
//! (falcon_reset / poll_us / falcon_dma_unblock / authority_scan, plus the
//! tx_portal register-portal placement that replaced falcon_hs) to the
//! uefi-rs PciIo BAR0 window. Compiled ONLY with `--features tx`;
//! the default shipped binary carries zero GPU-write paths (constitution 1.7).

use core::cell::UnsafeCell;
use core::time::Duration;
use uefi::boot;
use log::info;
use uefi::boot::stall;

use crate::pci::PciIo;
use uefi::Identify;
use uefi::proto::console::gop::GraphicsOutput;

/// Falcon engine bases (BAR0 offsets).
pub mod eng {
    pub const GSP: u32 = 0x0011_0000;
    pub const SEC2: u32 = 0x0084_0000;
    /// SEC2 fbif / falcon2 sub-bases (unlock_610.c falcon_eng for SEC2).
    pub const SEC2_FBIF: u32 = 0x0084_0600;
    pub const SEC2_FALCON2: u32 = 0x0084_1000;
}

pub mod regs {
    pub const GFW_BOOT: u32 = 0x0011_8234;
    pub const GFW_CPUCTL: u32 = 0x0011_0100;
    /// BSI_SCRATCH15: bits 31:29 = scrubber/handoff state (1 = DONE, the
    /// firmware-window state the community chains enter through).
    pub const BSI_SCRATCH15: u32 = 0x0011_80fc;
    pub const WPR2_LO: u32 = 0x001f_a824;
    pub const WPR2_HI: u32 = 0x001f_a828;
    pub const FEAT_PLM: u32 = 0x0082_3804;
    /// FEAT row-0 PLM gating ECC/extended overrides (`0x82380c/10/2c/30/38`).
    #[cfg(feature = "tx")]
    pub const FEAT_PLM_0: u32 = 0x0082_3800;
    /// Quadro hardware-graphics feature override (behind `FEAT_PLM` 0x823804).
    #[cfg(feature = "tx")]
    pub const FEAT_QUADRO: u32 = 0x0082_3808;
    /// Ampere/Ada ECC feature overrides (behind `FEAT_PLM_0` 0x823800).
    #[cfg(feature = "tx")]
    pub const FEAT_OVR_ECC: u32 = 0x0082_380c;
    #[cfg(feature = "tx")]
    pub const FEAT_OVR_ECC_1: u32 = 0x0082_3810;
    /// Effective Quadro/ECC feature readout (`NV_FUSE_FEATURE_READOUT`).
    #[cfg(feature = "tx")]
    pub const FEAT_READOUT_0: u32 = 0x0082_3814;
    #[cfg(feature = "tx")]
    pub const FEAT_READOUT_2: u32 = 0x0082_3828;
    #[cfg(feature = "tx")]
    pub const FEAT_OVR_ECC_2: u32 = 0x0082_382c;
    /// Local memory range (`NV_PFB_PRI_MMU_LOCAL_MEMORY_RANGE`), programmed by GFW DevInit.
    #[cfg(feature = "tx")]
    pub const LOCAL_MEMORY_RANGE: u32 = 0x0010_0ce0;
    /// FBHUB top-of-memory register, programmed by GFW DevInit.
    #[cfg(feature = "tx")]
    pub const FBHUB_TOP_0: u32 = 0x0010_0b18;
    /// FBPA CSTATUS (effective FB partition size, reflects 1/16 in-band DRAM ECC).
    #[cfg(feature = "tx")]
    pub const FBPA_CSTATUS: u32 = 0x009a_020c;
    /// PCIe vendor-specific cap header (`cfg 0xb4`; `[15:8]` = next cap, `0xc8` when MSI-X linked).
    #[cfg(feature = "tx")]
    pub const XVE_CAP_VNDR: u32 = 0x0008_80b4;
    /// PCIe MSI-X cap header (`cfg 0xc8`; `[7:0]` = `0x11` ID, `[26:16]` = TableSize-1).
    #[cfg(feature = "tx")]
    pub const XVE_CAP_MSIX: u32 = 0x0008_80c8;
    /// `NV_XVE_PRIV_MISC_1` (`0x08841c`): bit 29 = `CYA_HIDE_MSIX_CAP` (`1` hides `0xc8`, `0` exposes it).
    #[cfg(feature = "tx")]
    pub const XVE_PRIV_MISC_1: u32 = 0x0008_841c;
    /// `NV_XVE_PRIV_XV_0 / CYA_SRIOV` (`0x08871c`): bit 0 hides SR-IOV ext cap `0x0010` at `0x088bcc` (behind `XVE_D4_PLM`).
    #[cfg(feature = "tx")]
    pub const XVE_71C: u32 = 0x0008_871c;
    /// PCIe Resizable BAR ext cap header (`cfg 0xbb0`; `[15:0]=0x0015`, `[31:20]` next cap = `0xbcc` when SR-IOV linked).
    #[cfg(feature = "tx")]
    pub const XVE_REBAR_HDR: u32 = 0x0008_8bb0;
    /// PCIe Resizable BAR capability bitmap (`cfg 0xbbc`; bit `n+4` = `2^n MiB`).
    #[cfg(feature = "tx")]
    pub const XVE_REBAR_CAP: u32 = 0x0008_8bbc;
    /// PCIe SR-IOV ext cap header (`cfg 0xbcc`; `[15:0]=0x0010` when visible).
    #[cfg(feature = "tx")]
    pub const XVE_SRIOV_HDR: u32 = 0x0008_8bcc;
    /// PCIe SR-IOV `InitialVFs` `[15:0]` / `TotalVFs` `[31:16]` (`cfg 0xbd8`).
    #[cfg(feature = "tx")]
    pub const XVE_SRIOV_VFS: u32 = 0x0008_8bd8;
    /// `NV_XVE_SRIOV_TOTAL_VFS` override (`0x088ce4`, behind `XVE_D0_PLM 0x088fe8`).
    #[cfg(feature = "tx")]
    pub const XVE_CE4: u32 = 0x0008_8ce4;
    /// `NV_XVE_REBAR_CFG` (`0x088dcc`, `[3:0]` selector + bit 31 enable, behind `XVE_ED0_PLM 0x088ed0`).
    #[cfg(feature = "tx")]
    pub const XVE_CFG_DCC: u32 = 0x0008_8dcc;
    /// XVE AON PLMs gating `XVE_CFG_DCC` (`0x088ed0`), `XVE_CE4` (`0x088fe8`), and `XVE_71C` (`0x088fec`).
    #[cfg(feature = "tx")]
    pub const XVE_ED0_PLM: u32 = 0x0008_8ed0;
    #[cfg(feature = "tx")]
    pub const XVE_D0_PLM: u32 = 0x0008_8fe8;
    #[cfg(feature = "tx")]
    pub const XVE_D4_PLM: u32 = 0x0008_8fec;
    pub const FEAT_SS0: u32 = 0x0082_381c;
    pub const FEAT_SS1: u32 = 0x0082_3820;
    /// Effective-speed readout (nine 3-bit fields; all 0 = full rate).
    pub const FEAT_READOUT_1: u32 = 0x0082_3818;
    /// Ada default payload gates: XVE PLM (ReBAR/XVE page write access) and
    /// RECONFIG PLM (OVR race). Both stay open across the post-unlock SBR.
    #[cfg(feature = "tx")]
    pub const XVE_PLM: u32 = 0x0008_8ff4;
    /// XVE Group C PLM (`0x088ff8`): gates `NV_XVE_RESET_CTRL` (`0x088700`)
    /// for L3 XVE-coupled SBR full AON cold reset.
    #[cfg(feature = "tx")]
    pub const XVE_C_PLM: u32 = 0x0008_8ff8;
    /// `NV_XVE_RESET_CTRL` (`0x088700`): bit 17 `RESET_COUPLED_TO_SBR` +
    /// lower-16-bit counter (`0x0002_0002` arms full AON cold reset on SBR).
    #[cfg(feature = "tx")]
    pub const XVE_RESET_CTRL: u32 = 0x0008_8700;
    #[cfg(feature = "tx")]
    pub const XVE_RESET_COUPLED_SBR: u32 = 0x0002_0002;
    #[cfg(feature = "tx")]
    pub const RECONFIG_PLM: u32 = 0x0082_00d8;
    /// Master disable fuse for the `0x8238xx` AON feature-override island.
    #[cfg(feature = "tx")]
    pub const OPT_FEATURE_FUSES_OVR_DIS: u32 = 0x0082_03f0;
    /// Turing's live copy of the same master disable fuse (`0x8203f0` is
    /// PLM-blocked on TU10x; the fuse bank sits at `-0x7ff000` and TU106/TU104
    /// cold reads `0x000213f0 = 0`).
    #[cfg(feature = "tx")]
    pub const TU10X_OPT_FEATURE_FUSES_OVR_DIS: u32 = 0x0002_13f0;
    /// PBUS software-scratch words, indexed by `NV_PBUS_SW_SCRATCH(i) =
    /// 0x1400 + i*4` (dev_bus.h, same formula on every family Turing..Ada).
    /// The open driver only ever writes index 0x1E
    /// (`NV_PBUS_SW_RESET_BITS_SCRATCH_REG`, g_gpu_nvoc.h:914, in the
    /// drain/reset-recommended path); every other `gpuWritePBusScratch`
    /// caller is the VBIOS/devinit. Indices 0x20/0x21 (= 0x1480/0x1484) sit
    /// clear of 0x1E and of the Blackwell named 0x2D/0x37. Reset-domain
    /// registers: any FLR, SBR or rail-off clears them, which is exactly the
    /// witness we want.
    pub const CANARY_A: u32 = 0x0000_1480;
    pub const CANARY_B: u32 = 0x0000_1484;
    /// Arbitrary constants carrying the issue numbers, so a value found in a
    /// report is unmistakably ours and not a VBIOS leftover.
    pub const CANARY_MAGIC_A: u32 = 0x0164_c0de;
    pub const CANARY_MAGIC_B: u32 = 0x0165_cafe;
    /// Always-readable boot-strap word (chip id): control for the read path.
    pub const PMC_BOOT_0: u32 = 0x0000_0000;
    // Ada four-write chain
    pub const WPR_PLM: u32 = 0x001f_a7c4;
    pub const WPRCFG_PLM: u32 = 0x001f_a7cc;
    pub const FBPA_PLM: u32 = 0x009a_0148;

    pub const GFW_BOOT_COMPLETED: u32 = 0xff;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TxError {
    /// Register read came back inaccessible (0xffffffff / 0xbadf****).
    EIO,
    ENodev,
    /// Poll budget exhausted; `tolerated` marks the HW-bug-3419321 path.
    ETimeout { tolerated: bool },
    EInval,
    ERange,
    EBusy,
    EAlready,
    /// FEAT PLM transport read failed during claim; do not reset over an
    /// unknown pre-existing state in the generic failure handler.
    EClaimUnreadable,
    /// Warm (non-D0) entry: aborted before any GPU write, nothing to undo.
    EWarm,
    /// Detach/exclusive claim failed before the transaction could start.
    /// Skip-class: no FLR and no native-GOP recovery may run (the card may
    /// still be firmware/driver bound, and the claim never succeeded).
    EClaimFailed,
    /// The booter wedged on a starved read-type service doorbell (issue #286:
    /// the stock-completion terminal's D66/CCB release reads have no responder
    /// in BOOT_DIRECT) but the pre-FLR readback shows the payload's PLM write
    /// landed - and the sel-3 release rides ahead of the wedged read. Operator
    /// opted in via \tx-tolerate-spin.txt: skip the emergency FLR so the unlock
    /// + release survive into the OS. The wedged booter is left for the driver
    /// to reset (it re-runs its own FWSEC anyway).
    ESpinTolerated,
    /// CMP 40HX volatile fuse-shadow host phase failed (PLM gates stay open,
    /// project keep-open shape; canonical failure unwind follows - no
    /// same-session retry).
    ECmpFuse,
    /// Local TU106 1f07 reverse TPC fuse-shadow probe failed (target shadows
    /// and EN_SW_OVERRIDE restored best-effort; PLM gates stay open; canonical
    /// failure unwind follows - no same-session retry).
    ETpcProbe,
    /// TPC unlock / lock-back fuse-shadow stage failed with an unverified
    /// rollback (target/EN_SW/ring state not safe to hand off). An isolated
    /// failure is skipped so the base unlock continues; only this fatal class
    /// takes the canonical failure unwind - no same-session retry.
    ETpcEdit,
    /// WDATA_WR_SECURE shadow probe failed (0x2148c restore/readback or
    /// shadow safety verification; PLM gates stay open; canonical failure
    /// unwind follows - no same-session retry).
    EWdataProbe,
    /// TU11x (GTX 16 / CMP 30HX) volatile fuse-shadow Gen3 host stage failed.
    /// The host stage keeps the four PLM gates OPEN on both success and error
    /// (project keep-open shape) and restores EN_SW_OVERRIDE best-effort;
    /// canonical failure unwind follows (no same-session retry).
    ETu11xFuse,
    /// TU11x post-FLR read-back failed (fuse shadows/gates/Gen3 capability or
    /// policy re-apply); canonical failure unwind follows - no retry.
    ETu11xPostFlr,
}

/// Handoff hygiene: clear endpoint bus-master enable while preserving
/// IO|MEM decode and every other COMMAND bit, then read back. Called on
/// every handoff path regardless of whether the native-GOP recovery ran
/// (reconnect=off, no target GOP, recover error, skip-class).
#[cfg(feature = "diag")]
pub fn clear_bme_for_handoff(pci: &PciIo, label: &str) {
    let cmd = pci.config_read_u16(0x04);
    if cmd & 0x0004 == 0 {
        info!("{label}: BME already clear at handoff (cmd={cmd:#06x})");
        return;
    }
    pci.cfg_write_u16(0x04, cmd & !0x0004);
    let after = pci.config_read_u16(0x04);
    info!("{label}: BME cleared for handoff ({cmd:#06x} -> {after:#06x})");
    if after & 0x0004 != 0 {
        info!("{label}: WARNING BME clear did not stick (cmd={after:#06x})");
    }
}

pub fn inaccessible(value: u32) -> bool {
    value == !0u32 || (value & 0xffff_0000) == 0xbadf_0000
}

/// Canary verdict from a pair of scratch reads: "intact", "cleared",
/// "mixed" (one of the two survived - a narrow-domain reset), "unreadable"
/// (both poison) or "other" (rewritten to a third value, e.g. devinit).
pub fn canary_verdict(a: u32, b: u32) -> &'static str {
    let ia = inaccessible(a);
    let ib = inaccessible(b);
    if ia && ib {
        return "unreadable";
    }
    match (a == regs::CANARY_MAGIC_A, b == regs::CANARY_MAGIC_B) {
        (true, true) => "intact",
        (false, false) if a == 0 && b == 0 => "cleared",
        (false, false) => "other",
        _ => "mixed",
    }
}

/// Arm the reset canary (issues #164/#165): write two magic words into the
/// PBUS software-scratch block and read them straight back. Must run AFTER
/// the last reset the chain performs on purpose (the FLR) and BEFORE the
/// console rebuild, so the POST-GOP and in-OS readbacks measure the actors
/// we did not perform ourselves. Read-only diagnostics never touch these.
///
/// Call direction: AON (FEAT) dying says "rail-off / full-chip reset",
/// scratch dying while the AON values are intact says "FLR/SBR-class reset",
/// both intact says "no reset - the writer was a plain register write".
#[cfg(feature = "tx")]
pub fn canary_arm(gpu: &TxGpu) {
    let (pre_a, pre_b) = (gpu.read32_raw(regs::CANARY_A), gpu.read32_raw(regs::CANARY_B));
    let ctrl = gpu.read32_raw(regs::PMC_BOOT_0);
    info!(
        "CANARY-PRE: a={pre_a:#010x} b={pre_b:#010x} ctrl_pmc_boot_0={ctrl:#010x} (as found before any write)"
    );
    if probe_file("\\tx-no-canary.txt") {
        info!("CANARY: \\tx-no-canary.txt present - arm skipped");
        return;
    }
    gpu.write32(regs::CANARY_A, regs::CANARY_MAGIC_A);
    gpu.write32(regs::CANARY_B, regs::CANARY_MAGIC_B);
    let (a, b) = (gpu.read32_raw(regs::CANARY_A), gpu.read32_raw(regs::CANARY_B));
    if canary_verdict(a, b) == "intact" {
        info!("CANARY-SET: a={a:#010x} b={b:#010x} readback ok (armed after the last reset in the chain)");
    } else {
        info!(
            "CANARY-SET: a={a:#010x} b={b:#010x} readback FAILED (verdict {}) - treats the block as not writable on this chip",
            canary_verdict(a, b)
        );
    }
}

/// BAR0-backed engine view.
pub struct TxGpu<'a> {
    pub pci: &'a PciIo,
    pub bar: u8,
}

impl TxGpu<'_> {
    pub fn read32(&self, off: u32) -> Result<u32, TxError> {
        let v = self.pci.bar_read_u32(self.bar, off as u64);
        if inaccessible(v) {
            return Err(TxError::EIO);
        }
        Ok(v)
    }

    /// Raw BAR0 read: the poison word is returned, not turned into an error.
    /// For registers where a BADF value is tolerable and the caller has to
    /// classify it (layout's VGA workspace: only bit3 matters, upstream only
    /// rejects ~0 there).
    pub fn read32_raw(&self, off: u32) -> u32 {
        self.pci.bar_read_u32(self.bar, off as u64)
    }

    /// THE write path of the whole project — exists only in `tx` builds.
    pub fn write32(&self, off: u32, v: u32) {
        self.pci.bar_write_u32(self.bar, off as u64, v);
    }

    /// poll_us port: mask/expect/budget semantics identical to the reference,
    /// including the tolerated-timeout distinction (log wording kept apart).
    pub fn poll_us(
        &self,
        off: u32,
        mask: u32,
        expect: u32,
        budget_us: u32,
        timeout_is_failure: bool,
    ) -> Result<(), TxError> {
        let step_us = 75u32; // usleep_range(50, 100) midpoint
        let max_iters = budget_us / step_us + 1;
        for _ in 0..max_iters {
            let value = self.pci.bar_read_u32(self.bar, off as u64);
            if inaccessible(value) {
                info!("poll inaccessible: reg={off:#x} last={value:#x} mask={mask:#x} expected={expect:#x} budget_us={budget_us}");
                return Err(TxError::EIO);
            }
            if value & mask == expect {
                return Ok(());
            }
            stall(Duration::from_micros(step_us as u64));
        }
        info!(
            "poll timeout{}: reg={off:#x} mask={mask:#x} expected={expect:#x} budget_us={budget_us}",
            if timeout_is_failure { "" } else { " tolerated" }
        );
        Err(TxError::ETimeout { tolerated: !timeout_is_failure })
    }
}

/// Falcon engine reset (unlock_610.c falcon_reset, 1:1):
/// pre-reset HWCFG2 wait (timeout tolerated, HW bug 3419321) -> reset
/// pulse with 10 propagation reads each way -> HWCFG2 scrub wait ->
/// optional RISC-V<->Falcon BCR switch -> DMACTL scrub poll (post-switch,
/// issue #329) -> chip id into the boot vector (+0x84).
#[cfg(feature = "tx")]
pub fn falcon_reset(gpu: &TxGpu, base: u32, _fbif: u32, falcon2: u32, switch_to_falcon: bool) -> Result<(), TxError> {
    if !crate::ultrafast() {
        info!("Falcon reset begin: base={base:#x} switch_to_falcon={switch_to_falcon}");
    }
    // Pre-reset wait; ETIMEDOUT tolerated.
    if let Err(e) = gpu.poll_us(base + 0xf4, 1 << 31, 1 << 31, 1000, false) {
        match e {
            TxError::ETimeout { tolerated: true } => {
                if !crate::ultrafast() {
                    info!("Falcon pre-reset timeout tolerated per HW bug 3419321");
                }
            }
            other => return Err(other),
        }
    }
    let engine = gpu.read32(base + 0x3c0)?;
    gpu.write32(base + 0x3c0, engine | 1);
    for _ in 0..10 {
        let _ = gpu.pci.bar_read_u32(gpu.bar, (base + 0x3c0) as u64);
    }
    gpu.write32(base + 0x3c0, engine & !1u32);
    for _ in 0..10 {
        let _ = gpu.pci.bar_read_u32(gpu.bar, (base + 0x3c0) as u64);
    }
    // Scrub wait (must complete).
    gpu.poll_us(base + 0xf4, 1 << 12, 0, 1_000_000, true)?;
    let hwcfg = gpu.read32(base + 0xf4)?;
    if hwcfg & (1 << 10) != 0 {
        if !switch_to_falcon {
            // Turing: NO explicit core switch exists - kflcnSwitchToFalcon_
            // TU102 is a soft status only, the BCR VALID bit never asserts,
            // and a readback stuck at 0x0 is NORMAL (cmp50hx v66 measured;
            // third TU106 fire timed out right here waiting for it). Park
            // BCR at Falcon and move on.
            gpu.write32(falcon2 + 0x668, 0);
            for _ in 0..16 {
                let _ = gpu.read32(falcon2 + 0x668)?;
            }
            boot::stall(core::time::Duration::from_millis(10));
        } else {
            // RISC-V-capable GSP: force the Falcon core explicitly (kernel
            // kflcnResetIntoFalcon_GA102 semantics - BCR_CTRL bit4 CORE_SELECT
            // 0=Falcon/1=RISCV, bit0 VALID reports the switch completed). The
            // GFW leaves the RISC-V side after boot; a bare "bit4 reads 0"
            // does NOT prove a completed Falcon selection, and a stale RISC-V
            // selection stalls the Falcon-compat DMA queue (observed: 32-slot
            // XFER queue never drains).
            let bcr = gpu.read32(falcon2 + 0x668)?;
            if !crate::ultrafast() {
                info!("Falcon reset: BCR before = {bcr:#010x} (valid={} core_select={})",
                    bcr & 1, bcr >> 4 & 1);
            }
            let falcon_confirmed = (bcr & 1) != 0 && (bcr >> 4 & 1) == 0;
            if !falcon_confirmed {
                gpu.write32(falcon2 + 0x668, 0);
                gpu.poll_us(falcon2 + 0x668, 1, 1, 1_000_000, true)?;
                let bcr2 = gpu.read32(falcon2 + 0x668)?;
                if !crate::ultrafast() {
                    info!("Falcon reset: BCR after switch = {bcr2:#010x}");
                }
                // NOTE: a second engine reset cycle here was tried (2026-10-26)
                // and REVERTED: the reset wiped the BCR switch back to 0x110 AND
                // hung the HWCFG bit12 scrub wait on both engines (EIO). The
                // switch-after-reset order matches unlock_610.c exactly.
            }
        }
    }
    // Turing scrub wait (gpu-unlock PR #294, silicon 10/10 vs 3/10 before):
    // the HWCFG2 bit12 wait above is a NO-OP on TU10x - field-measured on a
    // TU104, right after the reset DMACTL reads 0x7 (IMEM/DMEM scrub still
    // running) while bit12 already reads 0, and DMACTL & 0x6 clears ~20 us
    // later. A loader written mid-scrub never halts (TU106 bench 2026-12-01;
    // an earlier revision polled the WRONG register 0x110 = DMATRFBASE and
    // passed instantly = inert). The kernel's kflcnWaitForResetToFinish_TU102
    // polls the DMACTL scrub bits instead (DMACTL = base + 0x10c; bits 1:2 =
    // IMEM/DMEM scrubbing, bit 0 = DMA_RESET stays out of the mask).
    // MUST run AFTER the BCR switch (issue #329): on GA107 the reset leaves
    // BCR at 0x110 (RISC-V selected) with the Falcon PRI block priv-locked -
    // DMACTL reads 0xbadf5620, poll_us turns that into a hard EIO, and the
    // reset aborted before the switch that releases the lockdown
    // (kflcnSwitchToFalcon_GA102: "Releases priv lockdown", bug 200586493).
    // GA102 does not lock post-reset, which is why the pre-switch order
    // survived #323. On Turing the BCR park's 10 ms stall already covers the
    // ~20 us scrub window. Tolerated timeout for a wedge with stuck bits.
    if let Err(e) = gpu.poll_us(base + 0x10c, 0x6, 0, 1_000, false) {
        match e {
            TxError::ETimeout { tolerated: true } => {
                if !crate::ultrafast() {
                    info!(
                        "Falcon DMACTL scrub poll timed out (tolerated): base={base:#x} - continuing (the HWCFG2 wait governs GA10x)"
                    );
                }
            }
            other => return Err(other),
        }
    }
    let chip = gpu.read32(0)?;
    gpu.write32(base + 0x84, chip);
    if !crate::ultrafast() {
        info!("Falcon reset done: base={base:#x} hwcfg={hwcfg:#x} chip={chip:#x}");
    }
    Ok(())
}

/// Open the engine's FBIF/DMA path for physical, ctx-less access
/// (unlock_610.c falcon_dma_load trio + kernel kflcnDisableCtxReq):
/// FBIF_CTL.ALLOW_PHYS_NO_CTX, DMACTL.REQUIRE_CTX=0, TRANSCFG(0)=
/// COHERENT_SYSMEM|PHYSICAL. The scrubber/ucode's own runtime DMA dies
/// behind REQUIRE_CTX=1 (requests queue but are never serviced - the
/// "2x32-slot stall" signature). Every portaled image still needs this
/// because the ucode itself DMA-translates through the same FBIF.
#[cfg(feature = "tx")]
pub fn falcon_dma_unblock(gpu: &TxGpu, base: u32, fbif: u32) -> Result<(), TxError> {
    let mut ctl = gpu.read32(fbif + 0x24)?;
    ctl |= 1 << 7;
    gpu.write32(fbif + 0x24, ctl);
    gpu.write32(base + 0x10c, 0);
    let mut trans = gpu.read32(fbif)?;
    trans = (trans & !7) | 5;
    gpu.write32(fbif, trans);
    // Read-back (constitution 1.1): a gated FBIF domain drops these
    // silently and every later DMA fetch dies at translation.
    let (ctl_rb, trans_rb, dmactl_rb) =
        (gpu.read32(fbif + 0x24)?, gpu.read32(fbif)?, gpu.read32(base + 0x10c)?);
    let ok = ctl_rb & (1 << 7) != 0 && trans_rb & 7 == 5 && dmactl_rb == 0;
    if !crate::ultrafast() || !ok {
        info!(
            "FALCON-UNBLOCK: FBIF_CTL={ctl_rb:#010x} TRANSCFG0={trans_rb:#010x} DMACTL={dmactl_rb:#010x} (want ctl bit7=1, trans&7=5, dmactl=0)"
        );
    }
    if !ok {
        return Err(TxError::EIO);
    }
    Ok(())
}

/// Differential authority scan (candidate C): read the same falcon PRI
/// offsets on BOTH engines and log them side by side with poison bucketing.
/// Motivation (probe-proven 2026-10-26): SEC2 CPUCTL START writes are
/// dropped while GSP accepts the identical write, and SEC2 CPUCTL reads
/// badf5620 while GSP reads 0x10 - mapping the read-gate pattern across the
/// block localizes the authority gate. +0x3c4 is TOTORONG's reset-PLM
/// candidate. Data ports (IMEMD/DMEMD) are skipped to avoid side effects.
#[cfg(feature = "tx")]
pub fn authority_scan(gpu: &TxGpu) {
    if crate::ultrafast() {
        info!("AUTH-SCAN: ultrafast - skipped (pre-ignition differential probe is diagnostic-only)");
        return;
    }
    const GSP: u32 = 0x0011_0000;
    const SEC2: u32 = 0x0084_0000;
    const GSP2: u32 = 0x0011_1000;
    const SEC22: u32 = 0x0084_1000;
    const OFFS: &[(&str, u32)] = &[
        ("ENG", 0x000),
        ("MBOX0", 0x040),
        ("MBOX1", 0x044),
        ("EXCI", 0x0d0),
        ("HWCFG", 0x0f4),
        ("CPUCTL", 0x100),
        ("BOOTVEC", 0x104),
        ("CAPS", 0x108),
        ("DMACTL", 0x10c),
        ("DMATRFBASE", 0x110),
        ("DMATRFCMD", 0x118),
        ("DMATRFFBOFFS", 0x11c),
        ("DMATRFBASE1", 0x120),
        ("CPUCTL_ALIAS", 0x130),
        ("TRACEPC", 0x14c),
        ("IMEMC", 0x180),
        ("IMEMT", 0x188),
        ("DMEMC", 0x1c0),
        ("UNK300", 0x300),
        ("ENG_RESET", 0x3c0),
        ("RESET_PLM?", 0x3c4),
        ("UNK440", 0x440),
        ("UNK4E4", 0x4e4),
        ("UNK4F4", 0x4f4),
        ("UNK520", 0x520),
        ("UNK524", 0x524),
    ];
    const OFFS2: &[(&str, u32)] = &[
        ("MOD_SEL", 0x180),
        ("UCODE_ID", 0x198),
        ("ENGIDMASK", 0x19c),
        ("PARAADDR", 0x210),
        ("RISCV388", 0x388),
        ("BCR", 0x668),
    ];
    let bucket = |v: u32| match v {
        0xffff_ffff => "FFFF",
        v if v & 0xbadf_0000 == 0xbadf_0000 => "BADF",
        _ => "ok",
    };
    info!("AUTH-SCAN begin (differential GSP vs SEC2)");
    for (name, off) in OFFS {
        let g = gpu.pci.bar_read_u32(gpu.bar, (GSP + off) as u64);
        let s = gpu.pci.bar_read_u32(gpu.bar, (SEC2 + off) as u64);
        info!("AUTH-SCAN falcon +{off:#05x} {name:13} gsp={g:#010x}[{}] sec2={s:#010x}[{}]", bucket(g), bucket(s));
    }
    for (name, off) in OFFS2 {
        let g = gpu.pci.bar_read_u32(gpu.bar, (GSP2 + off) as u64);
        let s = gpu.pci.bar_read_u32(gpu.bar, (SEC22 + off) as u64);
        info!("AUTH-SCAN falcon2 +{off:#05x} {name:13} gsp={g:#010x}[{}] sec2={s:#010x}[{}]", bucket(g), bucket(s));
    }
    info!("AUTH-SCAN end");
}

/// Post-reset authority probe for one falcon: mini-scan the registers that
/// matter for start, then a SAFE write-stickiness test on CPUCTL - write
/// ALIAS_EN (bit6) WITHOUT START (bit0) and read back. If bit6 sticks,
/// CPUCTL writes work and the START bit itself is gated/broken (retry via
/// alias); if it does not stick, the register is write-protected entirely.
/// Returns the post-probe CPUCTL value.
#[cfg(feature = "tx")]
pub fn falcon_authority_probe(gpu: &TxGpu, base: u32, name: &str) -> u32 {
    const OFFS: &[(&str, u32)] = &[
        ("CPUCTL", 0x100),
        ("CPUCTL_ALIAS", 0x130),
        ("DMACTL", 0x10c),
        ("BOOTVEC", 0x104),
        ("EXCI", 0x0d0),
        ("HWCFG", 0x0f4),
        ("ENG_RESET", 0x3c0),
        ("RESET_PLM?", 0x3c4),
    ];
    for (n, off) in OFFS {
        let v = gpu.pci.bar_read_u32(gpu.bar, (base + off) as u64);
        info!("AUTH-POST {name} +{off:#05x} {n:13} = {v:#010x}{}", {
            if v & 0xbadf_0000 == 0xbadf_0000 { "[BADF]" } else if v == 0xffff_ffff { "[FFFF]" } else { "" }
        });
    }
    let pre = gpu.pci.bar_read_u32(gpu.bar, (base + 0x100) as u64);
    if pre & 0xbadf_0000 == 0xbadf_0000 {
        info!("AUTH-POST {name}: CPUCTL unreadable, write probe skipped");
        return pre;
    }
    // SAFE probe: ALIAS_EN without START.
    gpu.write32(base + 0x100, pre | 0x40);
    let stuck = gpu.pci.bar_read_u32(gpu.bar, (base + 0x100) as u64);
    info!("AUTH-POST {name}: CPUCTL write-probe {pre:#010x} -> {stuck:#010x} ({})", 
        if stuck & 0x40 != 0 { "bit6 STUCK - writes work" } else { "bit6 dropped - write-protected" });
    if stuck & 0x40 == 0 {
        // restore; leave the register as found
        gpu.write32(base + 0x100, pre);
    }
    stuck
}

/// Cold-state guards (task brief 9.6 semantics).
/// `post_flr`: we just FLR'd the function ourselves - the GPU's own re-boot
/// re-provisions WPR2 (measured 0xe00), which is NOT the "already used"
/// dirty state the guard exists to catch. PLM check stays.
/// Turing + WPR2-up without a self-FLR (issue #4.2): WPR2-up at entry is the
/// mainline provisioned state there, but WPR2 alone cannot tell a firmware
/// window from "a driver used this card this power cycle". The old code
/// blanket-accepted the whole family; the accept is now evidence-based:
/// GFW_BOOT completed + GSP not started (a dormant card in a boot-firmware
/// window) accepts with the evidence logged; a still-started GSP or an
/// in-progress GFW refuses (-EBUSY). The \tx-accept-warm-wpr2.txt operator
/// escape was retired 2026-11-25 - the constitution-correct recovery is
/// always a full power cycle. The BSI handoff is LOGGED but not gated: it
/// is the scrubber FSM (OpenRM kgspExecuteScrubberIfNeeded_AD102, DONE=3),
/// not a WPR2-provenance discriminator - the TU106 firmware-window entry
/// measures handoff=1 there (evidence/tu106-triage-regression), so
/// anchoring the accept on any handoff value would mis-refuse legitimate
/// entries.

/// Turing transaction families (issue #151 route split): "tu10x" =
/// TU102/104/106, "tu11x" = TU116/117. Same booter archive family shape,
/// but the unlock paths differ: tu10x is the FEAT/AON selector flow (no FLR
/// semantics), while standard tu11x uses the four-gate payload + volatile
/// fuse-shadow Gen3 host stage + clean post-Gen3 FLR (30-series-isomorphic
/// acceptance). Geometry, patch signature and payload are die-specific.
pub(crate) fn family_is_turing(family: &str) -> bool {
    family == "tu10x" || family == "tu11x"
}

#[cfg(feature = "tx")]
pub fn claim_guards(gpu: &TxGpu, family: &str) -> Result<(), TxError> {
    // Preflight: is BAR0 decoding at all? Right after the MEM enable a powered
    // dGPU answers; one parked by the EC in D3cold (iGPU-only boot: no GOP on
    // the dGPU) returns all-ones forever. Without this check the failure would
    // surface later as a confusing Turing-PLM "unreadable".
    let chip = gpu.read32_raw(0x0000_0000);
    if chip == !0u32 {
        info!("claim: BAR0 all-ones after MEM enable - the dGPU is powered off (D3cold); boot with the dGPU as console (hybrid shutdown with both GPUs awake, or MUX in dGPU-only) and re-run");
        return Err(TxError::ENodev);
    }
    // FEAT_PLM EALREADY: family-specific. GA10x/Ada: 0x823804 (AON - the
    // unlock survives FLR there). Turing: 0x409650, and the unlock does NOT
    // survive FLR (13th fire) - so a live Turing unlock must be detected and
    // SKIPPED, never reset over.
    let feat_plm_addr = if family_is_turing(family) { 0x0040_9650 } else { regs::FEAT_PLM };
    // Same-block corroboration BEFORE the PLM is consulted (Catnip review,
    // PR #65): a dead block answers all-ones for every address, so PLM=
    // all-ones alone cannot distinguish "open" from "not answering". The
    // corroborator must traverse the SAME register block as the PLM — the
    // cluster's SS0 (0x82381c GA10x / 0x409664 Turing). PMC_BOOT_0 lives in
    // a different block and proves nothing about this one; it is logged by
    // the chip preflight above and nothing more. Semantics: transport
    // failure or all-ones on the corroborator = dead block ->
    // EClaimUnreadable (the PLM is never consulted); ANY other value,
    // INCLUDING BADF, is an answered transaction and proves the block alive
    // (the Turing locked cluster answers badf5040 on every register at PL0).
    let corroborator_addr = if family_is_turing(family) { 0x0040_9664 } else { regs::FEAT_SS0 };
    match gpu.pci.bar_try_read_u32(gpu.bar, corroborator_addr as u64) {
        None => {}
        Some(v) if v == !0u32 => {
            info!(
                "claim: FEAT block corroborator (SS0 at {corroborator_addr:#010x}) dead (all-ones/transport fail) - the PLM is never consulted"
            );
            return Err(TxError::EClaimUnreadable);
        }
        _ => {}
    }
    // read32() rejects all ones, which is precisely the OPEN value here —
    // the EALREADY branch was dead for open PLMs (PR #65). The transport
    // failure case is preserved separately from valid register contents.
    use crate::claim_plm::{classify, ClaimPlm};
    match classify(gpu.pci.bar_try_read_u32(gpu.bar, feat_plm_addr as u64)) {
        ClaimPlm::Open => {
            info!("claim: EALREADY (FEAT PLM open at {feat_plm_addr:#010x}) - already unlocked, skip (da96e3f)");
            return Err(TxError::EAlready);
        }
        ClaimPlm::Inaccessible => info!("claim: FEAT PLM BADF response - EALREADY check skipped"),
        ClaimPlm::ReadFailed => return Err(TxError::EClaimUnreadable),
        ClaimPlm::NotOpen => {}
    }
    let hi = gpu.read32(regs::WPR2_HI)?;
    if hi != 0 {
        if !family_is_turing(family) {
            info!("claim: EBUSY (WPR2 hi={hi:#x})");
            return Err(TxError::EBusy);
        }
        // Turing triage (issue #4.2): gather the evidence, log it, decide.
        let lo = gpu.read32(regs::WPR2_LO)?;
        let gfw = gpu.read32(regs::GFW_BOOT)?;
        let bsi = gpu.read32(regs::BSI_SCRATCH15)?;
        let handoff = bsi >> 29 & 7;
        let cpuctl = gpu.read32(regs::GFW_CPUCTL)?;
        info!(
            "claim: Turing WPR2-up triage: lo={lo:#x} hi={hi:#x} GFW_BOOT={gfw:#x} BSI handoff={handoff} GSP CPUCTL={cpuctl:#010x}"
        );
        // START bits (bit0 canonical, bit1 the TU106-measured alias path) -
        // either still set means a GSP image is executing on this card.
        if cpuctl & 0x3 != 0 {
            info!("claim: EBUSY (GSP CPUCTL shows a started GSP session, CPUCTL={cpuctl:#x}) - a driver-era GSP may still hold the card; power off first");
            return Err(TxError::EBusy);
        }
        if gfw == regs::GFW_BOOT_COMPLETED {
            info!("claim: WPR2 up at entry, firmware-window state (GFW completed, GSP idle; BSI handoff={handoff}/DONE=3, logged not gated) - accepted");
        } else {
            info!("claim: EBUSY (Turing WPR2-up but GFW_BOOT={gfw:#x} not completed - warm/FLR residue, e.g. the measured stuck 0x101; BSI handoff={handoff}) - power-cycle the machine first");
            return Err(TxError::EBusy);
        }
    }
    Ok(())
}

/// C-reference host probe writes (issue #17/#62 matrix, \tx-host-probe.txt).
/// The reference's own log proves these writes change some writable bits in
/// the FEAT PLM/SS block, so it cannot be reduced to a read-only check; the
/// side effects are the experiment. PLM ends at 0xfffffffe (not
/// 0xffffffff), so the upstream Turing EALREADY guard cannot false-trigger
/// on a later run; SS0 ends at the probe pattern, not the unlock value.
#[cfg(feature = "tx")]
fn host_probe_reference(gpu: &TxGpu) {
    const PLM: u32 = 0x0040_9650;
    const SS0: u32 = 0x0040_9664;
    const SS1: u32 = 0x0040_966c;
    info!("HOST-PROBE: \\tx-host-probe.txt present - replaying the reference write sequence (write-surface probe, side effects intended)");
    for (name, reg, v) in [("PLM", PLM, u32::MAX), ("SS0", SS0, 0x8888_8888), ("SS1", SS1, 8)] {
        gpu.write32(reg, v);
        let rb = gpu.read32(reg).unwrap_or(0xbadf_0000);
        info!("HOST-PROBE: open pass {name} <- {v:#010x} readback={rb:#010x}");
    }
    let (s0, s1) = (gpu.read32(SS0).unwrap_or(0), gpu.read32(SS1).unwrap_or(0));
    if s0 == 0x8888_8888 && s1 == 8 {
        info!("HOST-PROBE: SS already at unlock values after the open pass - write surface reachable");
    }
    for (name, reg, v) in [
        ("PLM", PLM, 0u32),
        ("PLM", PLM, 0xffff_fffe),
        ("SS0", SS0, 0x1111_1111),
        ("SS1", SS1, 0),
    ] {
        gpu.write32(reg, v);
        let rb = gpu.read32(reg).unwrap_or(0xbadf_0000);
        info!("HOST-PROBE: settle pass {name} <- {v:#010x} readback={rb:#010x}");
    }
}

/// C-reference PTIMER seed (issue #17/#62 matrix, \tx-ptimer-seed.txt). PLM
/// anti-replay validation needs sane GPU time; the reference seeds from the
/// RTC but OMITS the day-of-month field ("month start + h:m:s"). The quirk
/// is preserved verbatim to reproduce the proven run - this is a reference
/// replay, not a precise wall clock.
#[cfg(feature = "tx")]
fn ptimer_seed_reference(gpu: &TxGpu) {
    let Some(t) = uefi::runtime::get_time().ok() else {
        info!("PTIMER-SEED: RTC unavailable - skipped");
        return;
    };
    let year = u64::from(t.year().max(1970));
    let month = u64::from(t.month().clamp(1, 12));
    let leap = |y: u64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let mut days = 0u64;
    for y in 1970..year {
        days += 365 + u64::from(leap(y));
    }
    for m in 1..month {
        days += [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(m - 1) as usize];
        if m == 2 && leap(year) {
            days += 1;
        }
    }
    let ns = (days * 86400
        + u64::from(t.hour()) * 3600
        + u64::from(t.minute()) * 60
        + u64::from(t.second()))
        * 1_000_000_000;
    gpu.write32(0x0000_9410, (ns >> 32) as u32);
    gpu.write32(0x0000_9400, ns as u32);
    info!("PTIMER-SEED: reference seed={ns:#x} (month-start + h:m:s, day field omitted per the reference)");
}

/// List every entry in the boot-volume root: names + sizes as the FIRMWARE
/// sees them (kills hidden-extension / rename / placement hypotheses in
/// one log).
pub fn list_root_entries() {
    if crate::ultrafast() {
        info!("TX-ROOT-DIR: ultrafast - skipped (stick-content dump is diagnostic-only)");
        return;
    }

    // Directory = FileHandle; read entries RAW (RegularFile::read) and parse
    // the EFI_FILE_INFO layout ourselves: size/file_size/physical_size
    // (3x u64 = 24), 3x Time (16B each = 48), attribute u64 = 72, name
    // UCS-2 from offset 80. This bypasses uefi's entry API, whose error
    // path instantiates CStr16 helpers that reference wcslen under LTO.
    let Ok(mut fs) = boot::get_image_file_system(boot::image_handle()) else {
        info!("TX-ASSET-DIAG: get_image_file_system FAILED");
        return;
    };
    let Ok(mut dir) = fs.open_volume() else {
        info!("TX-ASSET-DIAG: open_volume FAILED");
        return;
    };
    // Directory is a newtype over RegularFile; transmute the reference to
    // reach RegularFile::read directly (same layout, repr(transparent)),
    // bypassing the entry API whose error path references wcslen under LTO.
    // Safety: Directory(RegularFile) is repr(transparent) over the same
    // FileProtocolV1 handle; read is valid on directory handles per UEFI.
    #[allow(unused_imports)]
    use uefi::proto::media::file::RegularFile;
    let raw: &mut RegularFile = unsafe { core::mem::transmute(&mut dir) };
    loop {
        let mut buf = [0u8; 512];
        let n = match raw.read(&mut buf) {
            Ok(n) => n,
            Err(e) => { info!("TX-ROOT-DIR: raw read err {:?}", e.status()); break; }
        };
        if n == 0 {
            break; // end of directory
        }
        // EFI_FILE_INFO fixed part = 80 bytes: Size(8) + FileSize(8) +
        // PhysicalSize(8) + 3x EFI_TIME(48) + Attribute(8); FileName[] is the
        // CHAR16 array that starts at 80, not at 72 (reading 72 lands on the
        // Attribute field: 0x20 = archive -> one space, then the name's NUL is
        // never reached because the byte after Attribute is the first UCS-2
        // character, so every entry logged a blank name).
        const INFO_FIXED_LEN: usize = 80;
        if n < INFO_FIXED_LEN + 2 {
            info!("TX-ROOT-DIR: short entry {n}");
            continue;
        }
        let file_size = u64::from_le_bytes(buf[8..16].try_into().unwrap());
        let mut name = [0u8; 96];
        let mut m = 0usize;
        let mut chars = 0usize;
        while INFO_FIXED_LEN + chars + 1 < n && m + 1 < name.len() {
            let u = u16::from_le_bytes([buf[INFO_FIXED_LEN + chars], buf[INFO_FIXED_LEN + chars + 1]]);
            if u == 0 { break; }
            name[m] = if (0x20..0x7f).contains(&u) { u as u8 } else { b'?' };
            m += 1;
            chars += 2;
        }
        let name = core::str::from_utf8(&name[..m]).unwrap_or("?");
        info!("TX-ROOT-DIR: {name} size={file_size}");
    }
}

// The pre-transaction FLR experiment (pre_flr_experiment + \pre-flr-on.txt)
// was REMOVED 2026-11-25: the experiment concluded long ago and the
// kernel-matching flow (NO pre-FLR) is the shipped default that won. Its
// one consumer, the `post_flr` input of claim_guards' WPR2 cold-state
// guard, collapsed with it - WPR2-up at entry is now always triaged on
// firmware-window evidence (issue #4.2).



/// Does this path exist as a readable regular file? No size gate and no
/// content: the UI switches are zero-byte marker files by design, so
/// anything that treats "size 0" as "absent" silently disables them.
pub fn probe_file(path: &str) -> bool {
    let Ok(path_c) = uefi::CString16::try_from(path) else {
        return false;
    };
    use uefi::proto::media::file::{File, FileMode};
    let Ok(mut fs) = boot::get_image_file_system(boot::image_handle()) else {
        return false;
    };
    let Ok(mut dir) = fs.open_volume() else {
        return false;
    };
    dir.open(&path_c, FileMode::Read, uefi::proto::media::file::FileAttribute::empty())
        .is_ok()
}

/// Read one ASSET (never a marker) with the three states kept apart:
/// `Ok(None)` = not on the stick (the caller may legitimately run without it),
/// `Err(())` = present but unusable (empty, over the cap, short read, media
/// pulled). Collapsing that second state into `None` is how a damaged `v67-*.bin`
/// silently downgrades an unlock run to chain-replay instead of refusing.
pub fn read_asset(path: &str) -> Result<Option<alloc::vec::Vec<u8>>, ()> {
    match read_boot_file_inner(path) {
        Inner::Absent => Ok(None),
        Inner::Failed => Err(()),
        Inner::Content(v) => Ok(Some(v)),
    }
}

/// Formatted variant of [`read_asset`].
pub fn read_asset_fmt(pattern: &str, family: &str) -> Result<Option<alloc::vec::Vec<u8>>, ()> {
    let path = alloc::format!("{}", pattern.replacen("{}", family, 1));
    read_asset(&path)
}

#[derive(Clone)]
enum Inner {
    Absent,
    Failed,
    Content(alloc::vec::Vec<u8>),
}

/// Read-through cache over the boot volume's asset reads (issue #38
/// follow-up): the armed-countdown prep warms the family's files into RAM
/// while the wait window still has time to give, so the post-countdown
/// transaction pays memory speed instead of USB. Keyed by path, written
/// once per path, hits return a clone (a 29 MB fwimage memcpy is single
/// digit milliseconds). Deliberately NOT covering `probe_file` - UI
/// switches are zero-byte markers whose presence checks keep their own
/// live-open semantics.
struct AssetCacheCell(UnsafeCell<alloc::vec::Vec<(alloc::string::String, Inner)>>);

// Safety: UEFI applications are single-threaded during boot services.
unsafe impl Sync for AssetCacheCell {}
unsafe impl Send for AssetCacheCell {}

static ASSET_CACHE: AssetCacheCell = AssetCacheCell(UnsafeCell::new(alloc::vec::Vec::new()));

/// `\tx-no-asset-cache.txt` (issue #146): when present, the read-through
/// cache is disabled - every asset read goes to the stick at use time and
/// nothing asset-sized stays resident across the chain. Diagnostic knob:
/// splits "resident asset bytes at handoff" from "the transaction itself".
static ASSET_CACHE_OFF: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static ASSET_CACHE_OFF_PROBED: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

/// Probe the disable marker once (memoized): the stick cannot change
/// mid-boot, so the result is sticky for the session.
fn asset_cache_disabled() -> bool {
    use core::sync::atomic::Ordering;
    if ASSET_CACHE_OFF_PROBED.swap(true, Ordering::Relaxed) {
        return ASSET_CACHE_OFF.load(Ordering::Relaxed);
    }
    let off = crate::config::flag(crate::config::FlagArm::NoAssetCache);
    ASSET_CACHE_OFF.store(off, Ordering::Relaxed);
    if off {
        info!("TX-ASSET-CACHE: \\tx-no-asset-cache.txt present - read-through cache disabled (nothing asset-sized stays resident)");
    }
    off
}

/// Hand the read-through cache back to the firmware allocator before the
/// chain (issue #146). **Default since v2.1.11**: past this point nothing
/// re-reads an asset, and the ~84 MiB pool allocation sits in the middle of
/// the one large conventional run below 4 GiB that a Windows OS loader
/// allocates its boot block from. winload does not stitch descriptors
/// together, so the carve-out alone is enough to fail that reservation
/// (0xc000009a) on a 32 GiB machine with 2.4 GiB still free - see
/// docs/handoff-lowmem.en.md.
///
/// Runs on every path that reaches the chain (transaction, abort control and
/// `\tx-dry-run.txt` alike); freeing is idempotent and unconditional since
/// 2026-11-25 (the `\tx-keep-assets.txt` opt-out was retired - zero field
/// uptake, and the carve-out below is why). Pool backing pages are returned
/// on drop, so this genuinely
/// shrinks the handoff map; CHAIN-MEMMAP right after is the read-back
/// (constitution §1.1).
pub fn handoff_free_assets() {
    clear_asset_cache();
}

fn clear_asset_cache() {
    // Safety: single-threaded boot services; pointer use confined here.
    let cache = unsafe { &mut *ASSET_CACHE.0.get() };
    let (n, bytes) = cache.iter().fold((0usize, 0usize), |(n, b), (_, e)| {
        (n + 1, b + match e { Inner::Content(v) => v.len(), _ => 0 })
    });
    cache.clear();
    cache.shrink_to_fit();
    info!("TX-ASSET-CACHE: cleared {n} entries, {bytes} bytes handed back to the firmware allocator");
}

/// Warm the read-through cache with one family's whole asset set, exactly
/// the files tx_one_card will ask for next (each surfaces its own
/// TX-ASSET-DIAG line; failures are cached too, so "present but unreadable"
/// still aborts at use time, never degrades). All read-only; safe to call
/// before any GPU interaction.
pub fn prefetch_family_assets(family: &str) {
    let _ = read_asset_fmt("\\booter_load_{}.bin", family);
    let _ = read_asset_fmt("\\gsp_boot_desc_{}.bin", family);
    let _ = read_asset_fmt("\\gsp_boot_{}.bin", family);
    let _ = read_asset_fmt("\\fwimage_{}.bin", family);
    let _ = read_asset_fmt("\\fwsignature_{}.bin", family);
    let _ = read_asset("\\v67-direct-ss.bin");
    let _ = read_asset_fmt("\\v67-{}-four-plm.bin", family);
    if family_is_turing(family) {
        let _ = read_asset_fmt("\\sec2_bl_{}.bin", family);
    }
}

/// Read one file from the boot volume with per-step diagnostics.
pub fn read_boot_file(path: &str) -> Option<alloc::vec::Vec<u8>> {
    match read_boot_file_inner(path) {
        Inner::Content(v) => Some(v),
        _ => None,
    }
}

fn read_boot_file_inner(path: &str) -> Inner {
    // Diagnostic bypass (issue #146): the knob is probed once, memoized.
    if asset_cache_disabled() {
        return read_boot_file_uncached(path);
    }
    // Read-through cache first (armed prep warms it; see AssetCacheCell).
    // Safety: single-threaded boot services; pointer use confined here.
    let cache = unsafe { &mut *ASSET_CACHE.0.get() };
    if let Some((_, hit)) = cache.iter().find(|(p, _)| p == path) {
        return hit.clone();
    }
    let fresh = read_boot_file_uncached(path);
    cache.push((alloc::string::String::from(path), fresh.clone()));
    fresh
}

fn read_boot_file_uncached(path: &str) -> Inner {
    // Runtime path: CString16::try_from (cstr16! only takes literals).
    let path_c = match uefi::CString16::try_from(path) {
        Ok(p) => p,
        Err(_) => { info!("TX-ASSET-DIAG: {path} not UCS-2 convertible"); return Inner::Failed; }
    };
    // Shadow to the CStr16 the file protocol takes; the TX-ASSET-DIAG
    // lines print the same path through CStr16's Display.
    let path: &uefi::CStr16 = &path_c;
    use alloc::vec::Vec;
    use uefi::proto::media::file::{File, FileInfo, FileMode, FileAttribute};

    let mut fs = match boot::get_image_file_system(boot::image_handle()) {
        Ok(fs) => fs,
        Err(e) => { info!("TX-ASSET-DIAG: {path} fs open failed {:?}", e.status()); return Inner::Failed; }
    };
    let mut dir = match fs.open_volume() {
        Ok(d) => d,
        Err(e) => { info!("TX-ASSET-DIAG: {path} open_volume failed {:?}", e.status()); return Inner::Failed; }
    };
    let file = match dir.open(path, FileMode::Read, FileAttribute::empty()) {
        Ok(f) => f,
        Err(e) => {
            // NOT_FOUND is the one error that means "the stick does not carry it".
            if e.status() == uefi::Status::NOT_FOUND {
                // Issue #139's `\usbroot\` subfolder retry is retired: the
                // maker's catalog/one-key flow plus the FAQ's "copy the
                // CONTENTS" guidance cover the misplacement class, and the
                // retry could never succeed as written (it re-entered the
                // reader while the outer exclusive volume open was still
                // held, so its first open returned ACCESS_DENIED). A stick
                // that still carries the folder one level down is named by
                // the family-asset precheck in main.rs before the loop.
                info!("TX-ASSET-DIAG: {path} absent");
                return Inner::Absent;
            }
            info!("TX-ASSET-DIAG: {path} OPEN failed {:?}", e.status());
            return Inner::Failed;
        }
    };
    let mut file = match file.into_regular_file() {
        Some(f) => f,
        None => { info!("TX-ASSET-DIAG: {path} not a regular file"); return Inner::Failed; }
    };
    let size = match file.get_boxed_info::<FileInfo>() {
        Ok(info) => info.file_size() as usize,
        Err(e) => { info!("TX-ASSET-DIAG: {path} get_info failed {:?}", e.status()); return Inner::Failed; }
    };
    // An asset is never empty: the DMA copies use fixed windows, and a FAT entry
    // that reports 0 or an absurd size is a damaged stick, not a flag file.
    const MAX_ASSET_BYTES: usize = 192 << 20;
    if size == 0 || size > MAX_ASSET_BYTES {
        info!("TX-ASSET-DIAG: {path} size {size} outside 1..={MAX_ASSET_BYTES} - refusing");
        return Inner::Failed;
    }
    let mut out = Vec::with_capacity(size);
    let mut chunk = [0u8; 65536];
    let mut got = 0usize;
    while got < size {
        let want = (size - got).min(chunk.len());
        match file.read(&mut chunk[..want]) {
            Ok(0) => { info!("TX-ASSET-DIAG: {path} EOF at {got}/{size}"); break; }
            Ok(n) => { out.extend_from_slice(&chunk[..n]); got += n; }
            Err(e) => { info!("TX-ASSET-DIAG: {path} read err at {got}/{size}: {:?}", e.status()); return Inner::Failed; }
        }
    }
    if got != size {
        info!("TX-ASSET-DIAG: {path} short read {got}/{size} - refusing (damaged stick or pulled media)");
        return Inner::Failed;
    }
    if !crate::ultrafast() {
        info!("TX-ASSET-DIAG: {path} loaded {}/{} bytes", out.len(), size);
    }
    Inner::Content(out)
}

/// Assets for the transaction, loaded from the boot volume (tx builds
/// carry their bundles next to the app; assets pipeline produces them).
pub struct TxAssets {
    /// PCI device-id family key ('ad102' | 'ga102' | 'tu10x').
    pub family: &'static str,
    /// Booter bundle (BTL1), e.g. booter_load_ad102.bin.
    pub booter: alloc::vec::Vec<u8>,
    /// GSP boot descriptor (gsp_boot_desc_ad102.bin, 84 bytes).
    pub boot_desc: Option<alloc::vec::Vec<u8>>,
    /// GSP bootloader image (gsp_boot_ad102.bin) — the boot image.
    pub gsp_boot: alloc::vec::Vec<u8>,
    /// GSP-RM firmware image (.fwimage of gsp_ga10x.bin) — the radix payload.
    pub gsp_image: alloc::vec::Vec<u8>,
    /// Stock signature section (.fwsignature_ad10x, 4096 bytes).
    pub stock_sig: alloc::vec::Vec<u8>,
    /// Optional V67 payload (present = four-write unlock; absent = chain replay).
    pub v67: Option<alloc::vec::Vec<u8>>,
    /// Generic falcon BL (sec2_bl_tu10x.bin, 768B) - Turing FWSEC
    /// BOOT_WITH_LOADER only; the GA10x/Ada HS path ignores it.
    pub bl: Option<alloc::vec::Vec<u8>>,
    /// CMP 40HX volatile fuse-shadow plan (`cmp_gen3` armed, identity gate
    /// passed). `None` = stage inert; the default path is byte-for-byte
    /// unchanged. `Some` requires the pinned falcgen six-write full-unlock
    /// (SS+Gen3) payload
    /// (`\v67-cmp40hx-gen3.bin`) in `v67`.
    #[cfg_attr(not(feature = "tx"), allow(dead_code))]
    pub cmp_fuse: Option<crate::cmp_fuse_core::RunOptions>,
    /// Local TU106 1f07 reverse TPC shadow probe (`\tx-tpc-probe.txt`
    /// armed, identity gate passed). `None` = inert; the default path is
    /// unchanged.
    #[cfg_attr(not(feature = "tx"), allow(dead_code))]
    pub tpc_probe: Option<crate::cmp_fuse_core::TpcProbeOptions>,
    /// TPC unlock / lock-back plan (`tpc_unlock`/`tpc_lock` in tx.ini or
    /// the legacy `\tx-tpc-unlock.txt`/`\tx-tpc-lock.txt` markers). No PCI
    /// ID gate; the pure stage keys off PMC_BOOT_0's die layout and the
    /// live TPC registers. `None` = inert.
    #[cfg_attr(not(feature = "tx"), allow(dead_code))]
    pub tpc_edit: Option<crate::cmp_fuse_core::TpcEditOptions>,
    /// Digital-only `OPT_SECURE_FUSE_WDATA_WR_SECURE` probe marker
    /// (`\tx-wdata-probe.txt`). Never writes FUSE_WDATA / CMD_WRITE.
    #[cfg_attr(not(feature = "tx"), allow(dead_code))]
    pub wdata_probe: bool,
    /// Optional Pass 2 V67 payload for bounded 2-pass GA10x/Ada smoke
    /// (`\v67-{family}-pass2.bin`, exact V67_SIZE). `None` = inert.
    #[cfg_attr(not(feature = "tx"), allow(dead_code))]
    pub v67_pass2: Option<alloc::vec::Vec<u8>>,
    /// Bounded 2-pass GA10x/Ada smoke test markers (`multipass_smoke`).
    /// `None` = inert (default path unchanged).
    #[cfg_attr(not(feature = "tx"), allow(dead_code))]
    pub multipass_smoke: Option<txini::MultipassSmoke>,
}

/// Asset size validation BEFORE any GPU interaction (issue #4.3): the DMA
/// copies use fixed windows (V67_SIZE into sig_dma, 4096-byte stock_dma),
/// so a damaged stick must be refused here, not over/under-copied on the
/// device. Runs before pm_preflight/detach - a validation failure means
/// nothing was touched and there is nothing to unwind.
pub fn validate_asset_sizes(assets: &TxAssets) -> Result<(), TxError> {
    use crate::tx_booter as tb;
    if let Some(v67) = &assets.v67 {
        if v67.len() != tb::V67_SIZE {
            info!(
                "TX: v67 payload is {} bytes, want exactly {} (0xfa00) - refusing to run (truncated or damaged stick?)",
                v67.len(),
                tb::V67_SIZE
            );
            return Err(TxError::EInval);
        }
    }
    if let Some(v67_pass2) = &assets.v67_pass2 {
        if v67_pass2.len() != tb::V67_SIZE {
            info!(
                "TX: v67_pass2 payload is {} bytes, want exactly {} (0xfa00) - refusing to run (truncated or damaged stick?)",
                v67_pass2.len(),
                tb::V67_SIZE
            );
            return Err(TxError::EInval);
        }
    }
    if let Some(mp) = assets.multipass_smoke {
        if family_is_turing(assets.family) {
            info!(
                "TX: multipass_smoke refused - family '{}' is Turing; bounded 2-pass smoke targets GA10x/Ada only",
                assets.family
            );
            return Err(TxError::EInval);
        }
        if assets.v67.is_none() || assets.v67_pass2.is_none() {
            info!(
                "TX: multipass_smoke refused - Pass 1 (v67) and Pass 2 (v67_pass2) payloads are both required"
            );
            return Err(TxError::EInval);
        }
        if mp.marker_a == 0 || mp.marker_b == 0 || mp.marker_a == mp.marker_b {
            info!(
                "TX: multipass_smoke refused - witness markers must be non-zero and distinct (marker_a={:#010x} marker_b={:#010x})",
                mp.marker_a, mp.marker_b
            );
            return Err(TxError::EInval);
        }
        if assets.v67.as_deref() == assets.v67_pass2.as_deref() {
            info!(
                "TX: multipass_smoke refused - Pass 1 and Pass 2 payloads are identical; distinct payloads are required to write distinct markers"
            );
            return Err(TxError::EInval);
        }
        if !(2..=txini::MULTIPASS_MAX_PASSES).contains(&mp.passes) {
            info!(
                "TX: multipass_smoke refused - multipass_passes={} out of range 2..={}",
                mp.passes,
                txini::MULTIPASS_MAX_PASSES
            );
            return Err(TxError::EInval);
        }
    }
    if assets.stock_sig.is_empty() || assets.stock_sig.len() > 4096 {
        info!(
            "TX: fwsignature_{}.bin is {} bytes, want 1..=4096 (the stock_dma window) - refusing to run (damaged stick?)",
            assets.family,
            assets.stock_sig.len()
        );
        return Err(TxError::EInval);
    }
    Ok(())
}

/// Deferred ReBAR arm for 40-series (AD10x): the default Ada payload opens
/// XVE_PLM only inside the V67 transaction, so the XVE pair cannot be written
/// before unlock. `tx_one_card` passes the resolved pair here; the
/// transaction runs this stage after its post-unlock FLR while the claim
/// (GOP disconnected) is still held, then the normal tail rebuilds the
/// console and probes post-GOP state before handoff.
#[cfg(feature = "tx")]
#[derive(Clone, Copy)]
pub struct PostUnlockRebar<'a> {
    pub g: &'a crate::pci::FoundGpu,
    pub select: u32,
    pub advertise: u32,
    pub route: txini::RebarRoute,
}

/// 40-series post-unlock ReBAR stage: SBR (XVE page reset-gate) -> unlock
/// survival readback (AON FEAT/SS/Quadro + XVE_PLM/RECONFIG_PLM gates) ->
/// Stage B placement -> XVE pair -> unlock recheck. Runs inside the TX
/// claim after FLR, before canary_arm and native-GOP reconnect. Any SBR
/// failure halts; an unlock-loss readback skips all ReBAR writes and returns
/// false so the canonical failure unwind runs (zero ReBAR writes). Stage B
/// refusal/rollback is the same saved-config transaction used by the pre-TX
/// arm.
#[cfg(feature = "tx")]
fn run_ada_post_unlock_rebar(
    gpu: &TxGpu,
    post: PostUnlockRebar<'_>,
    claim: &crate::tx_detach::Claim,
    quadro_applied: bool,
    payload_mode: bool,
    tx_relock: bool,
) -> bool {
    if !payload_mode {
        info!(
            "POST-REBAR: skipped - chain-replay mode has no default unlock payload to open \
             XVE_PLM/RECONFIG_PLM on 40-series; zero ReBAR writes"
        );
        return true;
    }
    if tx_relock {
        info!(
            "POST-REBAR: skipped - \\tx-relock.txt closed FEAT_PLM; ReBAR pair skipped so the \
             relock shape stays unpolluted; zero ReBAR writes"
        );
        return true;
    }
    if post.route != txini::RebarRoute::XvePair {
        info!(
            "POST-REBAR: CRITICAL - 40-series deferred arm only supports rebar_route = xve_pair (got {:?}); refusing all ReBAR writes and returning an error to the canonical unwind",
            post.route
        );
        return false;
    }
    info!(
        "POST-REBAR: 40-series unlock-first ReBAR stage (default payload opened \
         FEAT_PLM/XVE_PLM/RECONFIG_PLM and the post-unlock FLR completed; claim/GOP still held \
         off): SBR -> unlock survival readback -> Stage B placement + XVE pair (select={}, \
         advertise={}, route {:?})",
        post.select, post.advertise, post.route
    );
    use crate::tx_booter as tb;
    match crate::revive::sbr_gpu_after_unlock(gpu, &claim.baseline) {
        crate::revive::SbrOutcome::Verified => info!(
            "POST-REBAR: SBR complete, device verified alive, config restored from claim baseline"
        ),
        crate::revive::SbrOutcome::Skipped => info!(
            "POST-REBAR: SBR skipped (no parent bridge/topology) - continuing inside the \
             post-FLR reset state"
        ),
        crate::revive::SbrOutcome::Failed => {
            info!(
                "POST-REBAR: SBR left the device unverifiable - halting without chain-load \
                 (power off completely, remove the stick, boot normally)"
            );
            crate::logging::finish();
            loop {
                boot::stall(Duration::from_millis(500));
            }
        }
    }
    let rd = |off: u32| gpu.pci.bar_read_u32(gpu.bar, off as u64);
    let feat_plm = rd(regs::FEAT_PLM);
    let ss0 = rd(regs::FEAT_SS0);
    let ss1 = rd(regs::FEAT_SS1);
    let readout1 = rd(regs::FEAT_READOUT_1);
    let feat_quadro = rd(regs::FEAT_QUADRO);
    let readout0 = rd(regs::FEAT_READOUT_0);
    let xve_plm = rd(regs::XVE_PLM);
    let reconf_plm = rd(regs::RECONFIG_PLM);
    info!(
        "POST-REBAR: unlock survival after SBR: FEAT_PLM={feat_plm:#010x} \
         SS0={ss0:#010x} SS1={ss1:#010x} FEAT_QUADRO={feat_quadro:#010x} \
         FEAT_READOUT_0={readout0:#010x} FEAT_READOUT_1={readout1:#010x} \
         XVE_PLM(0x88ff4)={xve_plm:#010x} RECONFIG_PLM(0x8200d8)={reconf_plm:#010x}"
    );
    let quadro_ok = !quadro_applied
        || (feat_quadro == tb::QUADRO_UNLOCK
            && (readout0 & tb::QUADRO_READOUT_MASK) == tb::QUADRO_READOUT_UNLOCK);
    let aon_ok = feat_plm == 0xffff_ffff
        && ss0 == tb::SS0_UNLOCK
        && ss1 == tb::SS1_UNLOCK
        && quadro_ok;
    let gates_ok = xve_plm == 0xffff_ffff && reconf_plm == 0xffff_ffff;
    if !aon_ok || !gates_ok {
        info!(
            "POST-REBAR: CRITICAL - 40-series unlock state did not survive the post-unlock SBR \
             (aon_ok={aon_ok} gates_ok={gates_ok}; readback above: FEAT_PLM/SS0/SS1/QUADRO/\
             XVE_PLM/RECONFIG_PLM); skipping Stage B and XVE pair writes - zero ReBAR writes, \
             returning an error to the canonical unwind; power off to retry, do NOT retry in \
             this session"
        );
        return false;
    }
    info!(
        "POST-REBAR: unlock survived SBR intact (AON FEAT/SS/Quadro + XVE_PLM/RECONFIG_PLM \
         readback verified) - proceeding to Stage B placement and XVE pair"
    );
    let rebar_force = crate::config::flag(crate::config::FlagArm::RebarForce);
    let mut pair_result: Result<(), TxError> = Ok(());
    let mut pair_skipped = false;
    let mut refused_before_write = false;
    let mut rolled_back = false;
    let mut placed_info: Option<(u64, bool)> = None;
    if rebar_force {
        info!(
            "REBAR: FORCE - Stage B placement/expand bypassed (rebar_force ignores all rebar \
             risk checks and forces the plain Stage A XVE pair write on the current BAR1 config)"
        );
        pair_result = run_rebar_with_route(gpu, gpu.pci, post.select, post.advertise, post.route);
    } else if post.select != 0
        && (crate::config::rebar_realloc().is_some()
            || crate::config::rebar_place_at_for(post.g).is_some())
    {
        let realloc_mode = crate::config::rebar_realloc()
            .unwrap_or(txini::RebarRealloc::BestEffort);
        let arm = crate::rebar_place::run_arm(
            gpu,
            post.g,
            post.select as u8,
            post.advertise as u8,
            realloc_mode,
            post.route.requires_sbr(),
            || run_rebar_with_route(gpu, gpu.pci, post.select, post.advertise, post.route),
        );
        match arm.outcome {
            crate::rebar_place::Outcome::InPlace => match arm.pair {
                Some(Ok(())) => pair_result = Ok(()),
                Some(Err(e)) => pair_result = Err(e),
                None => {
                    info!("REBAR: Stage B in-place arm did not invoke the pair - skipping (zero Stage B writes)");
                    pair_skipped = true;
                }
            },
            crate::rebar_place::Outcome::Placed { base, expanded } => {
                info!(
                    "REBAR: Stage B placed the aperture (base {base:#x}, expanded={expanded}) - \
                     pair ran inside the saved placement transaction"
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
            crate::rebar_place::Outcome::Refused => {
                refused_before_write = true;
                pair_skipped = true;
                info!(
                    "REBAR: Stage B placement refused this geometry - skipping the pair (the \
                     unplaced select would decode outside the parent window and hard-hang the \
                     handoff, issue #335); zero rebar writes this boot"
                );
            }
            crate::rebar_place::Outcome::RolledBack => {
                rolled_back = true;
                pair_skipped = true;
                match arm.pair {
                    Some(Err(e)) => {
                        info!(
                            "REBAR: pair failed ({e:?}) after Stage B placement - the placement \
                             transaction was rolled back and verified; handing off on the restored \
                             pre-dance config (no reset on this path, power-off clears any partial \
                             pair write)"
                        );
                        info!(
                            "SELECTOR RESULT: rebar pair FAILED - Stage B placement rolled back \
                             and verified after the pair error"
                        );
                    }
                    _ => {
                        info!(
                            "REBAR: Stage B placement failed after a write (dance/witness) - the \
                             placement transaction was rolled back and verified; pair skipped, \
                             handing off on the restored pre-dance config"
                        );
                        info!(
                            "SELECTOR RESULT: rebar pair SKIPPED - Stage B placement rolled back \
                             and verified (handoff on restored pre-dance config)"
                        );
                    }
                }
            }
        }
    } else {
        if post.select >= 16 && !crate::ultrafast() {
            info!(
                "POST-REBAR: NOTE - size_idx {} ({} MiB) pair without Stage B placement armed; \
                 ensure the current BAR1 base/window already hosts the aperture (set \
                 rebar_realloc = best-effort to place/expand it transactionally)",
                post.select,
                1u64 << post.select.min(30)
            );
        }
        pair_result = run_rebar_with_route(gpu, gpu.pci, post.select, post.advertise, post.route);
    }
    match pair_result {
        Ok(()) => {
            if refused_before_write {
                info!(
                    "SELECTOR RESULT: rebar pair SKIPPED - Stage B placement refused the \
                     geometry (zero rebar writes this boot; handoff unchanged)"
                );
            } else if pair_skipped || rolled_back {
                // Logged in the arm match above; never claim a verified pair
                // write or zero-write on rollback.
            } else {
                info!(
                    "SELECTOR RESULT: rebar pair written and readback-verified - 40-series \
                     post-unlock order (SBR + Stage B placement + XVE pair after the TX FLR)"
                );
            }
        }
        Err(e) => {
            if placed_info.is_some() {
                info!(
                    "REBAR: pair failed ({e:?}) after Stage B placement - the placement \
                     transaction was already rolled back and verified; handing off on the \
                     restored pre-dance config"
                );
            } else {
                info!(
                    "REBAR: pair failed ({e:?}) - no Stage B config write to roll back; handing \
                     off with only the pair's own restore path (no reset on this path, power-off \
                     clears any partial write)"
                );
            }
        }
    }
    let (plm2, ss0_2, ss1_2, xve2, reconf2) = (
        rd(regs::FEAT_PLM),
        rd(regs::FEAT_SS0),
        rd(regs::FEAT_SS1),
        rd(regs::XVE_PLM),
        rd(regs::RECONFIG_PLM),
    );
    let fb_rb = rd(0x0008_8610);
    let cap_rb = rd(0x0008_8bbc);
    let ctl_rb = rd(0x0008_8bc0);
    let intact2 = plm2 == 0xffff_ffff
        && ss0_2 == tb::SS0_UNLOCK
        && ss1_2 == tb::SS1_UNLOCK
        && xve2 == 0xffff_ffff
        && reconf2 == 0xffff_ffff;
    info!(
        "POST-REBAR: unlock recheck after pair attempt: FEAT_PLM={plm2:#010x} \
         SS0={ss0_2:#010x} SS1={ss1_2:#010x} XVE_PLM={xve2:#010x} \
         RECONFIG_PLM={reconf2:#010x} XVE(0x88610={fb_rb:#010x} 0x88bbc={cap_rb:#010x} \
         0x88bc0={ctl_rb:#010x}) {}",
        if intact2 {
            "intact"
        } else {
            "CHANGED - FAIL-CLOSED"
        }
    );
    if !intact2 {
        info!(
            "POST-REBAR: CRITICAL - 40-series unlock/PLM state changed across the post-pair attempt; failing closed and returning an error to the canonical unwind (no chain-load on this state); power off completely to retry, do NOT retry in this session"
        );
        return false;
    }
    true
}

/// Ampere post-FLR ReBAR stage paired with `rebar_cap`: runs after the
/// POST-FLR `REBAR_CAP` expansion has opened/verified `XVE_CFG_DCC` so the
/// active XVE pair can select the expanded capability. The XVE page is
/// already proven accessible by the successful REBAR_CAP write/readback;
/// Stage B placement uses the same saved-config transaction as the pre-TX
/// arm. Returns false on a route/write failure so the canonical unwind runs.
#[cfg(feature = "tx")]
fn run_ampere_post_cap_rebar(
    gpu: &TxGpu,
    post: PostUnlockRebar<'_>,
    payload_mode: bool,
    booter_ok: bool,
    tx_relock: bool,
    cap_applied: bool,
) -> bool {
    if !payload_mode || !booter_ok {
        info!(
            "POST-REBAR: Ampere pair arm skipped - payload_mode={payload_mode} booter_ok={booter_ok} (no post-FLR cap expansion); zero ReBAR writes"
        );
        return true;
    }
    if post.route != txini::RebarRoute::XvePair {
        info!(
            "POST-REBAR: CRITICAL - Ampere deferred arm only supports rebar_route = xve_pair (got {:?}); refusing all ReBAR writes and returning an error to the canonical unwind",
            post.route
        );
        return false;
    }
    if tx_relock {
        info!(
            "POST-REBAR: Ampere pair arm skipped - \\tx-relock.txt closed FEAT_PLM; zero ReBAR writes"
        );
        return true;
    }
    if !cap_applied {
        info!(
            "POST-REBAR: Ampere pair arm skipped - POST-FLR REBAR_CAP expansion did not apply (PLM/mask/readback); zero ReBAR writes"
        );
        return true;
    }
    info!(
        "POST-REBAR: Ampere post-FLR ordering (REBAR_CAP expansion verified, XVE page accessible): Stage B placement + XVE pair (select={}, advertise={}, route {:?})",
        post.select, post.advertise, post.route
    );
    let rebar_force = crate::config::flag(crate::config::FlagArm::RebarForce);
    let mut pair_result: Result<(), TxError> = Ok(());
    let mut pair_skipped = false;
    let mut refused_before_write = false;
    let mut rolled_back = false;
    if rebar_force {
        info!(
            "REBAR: FORCE - Stage B placement/expand bypassed (rebar_force ignores all rebar risk checks and forces the plain Stage A XVE pair write on the current BAR1 config)"
        );
        pair_result = run_rebar_with_route(gpu, gpu.pci, post.select, post.advertise, post.route);
    } else if post.select != 0
        && (crate::config::rebar_realloc().is_some()
            || crate::config::rebar_place_at_for(post.g).is_some())
    {
        let realloc_mode = crate::config::rebar_realloc()
            .unwrap_or(txini::RebarRealloc::BestEffort);
        let arm = crate::rebar_place::run_arm(
            gpu,
            post.g,
            post.select as u8,
            post.advertise as u8,
            realloc_mode,
            post.route.requires_sbr(),
            || run_rebar_with_route(gpu, gpu.pci, post.select, post.advertise, post.route),
        );
        match arm.outcome {
            crate::rebar_place::Outcome::InPlace => match arm.pair {
                Some(Ok(())) => pair_result = Ok(()),
                Some(Err(e)) => pair_result = Err(e),
                None => {
                    info!("REBAR: Stage B in-place arm did not invoke the pair - skipping (zero Stage B writes)");
                    pair_skipped = true;
                }
            },
            crate::rebar_place::Outcome::Placed { base, expanded } => {
                info!(
                    "REBAR: Stage B placed the aperture (base {base:#x}, expanded={expanded}) - pair ran inside the saved placement transaction"
                );
                match arm.pair {
                    Some(Ok(())) => pair_result = Ok(()),
                    Some(Err(e)) => pair_result = Err(e),
                    None => {
                        info!("REBAR: Stage B placed but returned no pair result - treating as failure");
                        pair_skipped = true;
                    }
                }
            }
            crate::rebar_place::Outcome::Refused => {
                refused_before_write = true;
                pair_skipped = true;
                info!(
                    "REBAR: Stage B placement refused this geometry - skipping the pair; zero rebar writes this boot"
                );
            }
            crate::rebar_place::Outcome::RolledBack => {
                rolled_back = true;
                pair_skipped = true;
                match arm.pair {
                    Some(Err(e)) => info!(
                        "REBAR: pair failed ({e:?}) after Stage B placement - the placement transaction was rolled back and verified"
                    ),
                    _ => info!(
                        "REBAR: Stage B placement failed after a write (dance/witness) - the placement transaction was rolled back and verified; pair skipped"
                    ),
                }
            }
        }
    } else {
        if post.select >= 16 && !crate::ultrafast() {
            info!(
                "POST-REBAR: NOTE - size_idx {} ({} MiB) pair without Stage B placement armed; ensure the current BAR1 base/window already hosts the aperture",
                post.select,
                1u64 << post.select.min(30)
            );
        }
        pair_result = run_rebar_with_route(gpu, gpu.pci, post.select, post.advertise, post.route);
    }
    let cap_rb = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_REBAR_CAP as u64);
    let ctl_rb = gpu.pci.bar_read_u32(gpu.bar, 0x0008_8bc0u64);
    match pair_result {
        Ok(()) => {
            if pair_skipped || rolled_back || refused_before_write {
                info!(
                    "SELECTOR RESULT: Ampere rebar_cap+pair arm skipped/rolled back - no verified pair write (cap/ctl readback 0x88bbc={cap_rb:#010x} 0x88bc0={ctl_rb:#010x})"
                );
            } else {
                info!(
                    "SELECTOR RESULT: rebar pair written and readback-verified - Ampere post-FLR cap-expansion order (REBAR_CAP -> Stage B -> XVE pair; cap/ctl readback 0x88bbc={cap_rb:#010x} 0x88bc0={ctl_rb:#010x})"
                );
            }
            true
        }
        Err(e) => {
            info!(
                "REBAR: Ampere pair failed ({e:?}); returning an error to the canonical unwind (no chain-load on this state); readback 0x88bbc={cap_rb:#010x} 0x88bc0={ctl_rb:#010x}"
            );
            false
        }
    }
}

/// Post-FLR whole-GPC verification (issue #415 path). Reads the fuse-shadow
/// state, `STATUS_OPT_GPC`, per-GPC TPC/PES status, `GR_TOPO` and
/// `RING_ENUM_GPC`; only when every shadow/topology check passes does it read
/// the last enabled GPC's `GR_GPC_UNIT` word (reading GR_UNIT across a
/// status/topology mismatch stalls the PRI ring, 0xbad00100).
#[cfg(feature = "tx")]
fn turing_gpc_post_flr_verify(
    gpu: &TxGpu,
    layout: crate::cmp_fuse_core::TpcDieLayout,
    report: &crate::cmp_fuse_core::TpcEditReport,
    label: &str,
) -> Result<(), &'static str> {
    use crate::cmp_fuse_core as cf;
    let bank = cf::tpc_bank(layout.bank);
    let rd = |off: u32| gpu.read32_raw(off);
    let mut regs = cf::TpcPostFlrRegs {
        en_sw: rd(bank.fuse_en_sw_override),
        stat_gpc: rd(bank.status_opt_gpc),
        opt_gpc: rd(cf::FUSE_OPT_GPC_DISABLE),
        opt_gpc_cp: rd(cf::FUSE_OPT_GPC_DISABLE_CP),
        opt_gpc_def: rd(cf::FUSE_OPT_GPC_DEFECTIVE),
        ctrl_gpc: rd(cf::FUSE_CTRL_OPT_GPC),
        gr_topo: rd(cf::GR_TOPO_STATUS),
        ring_enum_gpc: rd(cf::RING_ENUM_GPC),
        status_tpc: [0; cf::TPC_EDIT_MAX_GPC],
        pes_opt: rd(cf::FUSE_OPT_PES_DISABLE),
        pes_opt_cp: rd(cf::FUSE_OPT_PES_DISABLE_CP),
        pes_ctrl: [0; cf::TPC_EDIT_MAX_GPC],
        pes_status: [0; cf::TPC_EDIT_MAX_GPC],
    };
    for gpc in 0..layout.gpcs {
        let (_, _, _, _, status_off) = cf::tpc_edit_regs_for(layout, gpc);
        regs.status_tpc[gpc] = rd(status_off);
        let off = 4 * gpc as u32;
        regs.pes_ctrl[gpc] = rd(cf::FUSE_CTRL_OPT_PES_GPC0 + off);
        regs.pes_status[gpc] = rd(cf::FUSE_STATUS_OPT_PES_GPC0 + off);
    }
    info!(
        "{label}: GPC-TPO EN_SW={:#x} STAT_GPC={:#x} OPT_GPC={:#x} CP={:#x} DEF={:#x} CTRL={:#x} GR_TOPO={:#x} RING_ENUM_GPC={:#x} expected_gpcs={} STATUS_TPC=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] PES_OPT={:#x} PES_CP={:#x} PES_CTRL=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] PES_STATUS=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}]",
        regs.en_sw,
        regs.stat_gpc,
        regs.opt_gpc,
        regs.opt_gpc_cp,
        regs.opt_gpc_def,
        regs.ctrl_gpc,
        regs.gr_topo,
        regs.ring_enum_gpc,
        report.ring_expected_active_gpcs,
        regs.status_tpc[0], regs.status_tpc[1], regs.status_tpc[2],
        regs.status_tpc[3], regs.status_tpc[4], regs.status_tpc[5], regs.status_tpc[6],
        regs.pes_opt, regs.pes_opt_cp,
        regs.pes_ctrl[0], regs.pes_ctrl[1], regs.pes_ctrl[2],
        regs.pes_ctrl[3], regs.pes_ctrl[4], regs.pes_ctrl[5], regs.pes_ctrl[6],
        regs.pes_status[0], regs.pes_status[1], regs.pes_status[2],
        regs.pes_status[3], regs.pes_status[4], regs.pes_status[5], regs.pes_status[6]
    );
    if let Err(reason) = cf::turing_post_flr_check(layout, report, &regs) {
        info!(
            "{label}: GPC-TPO MISMATCH reason={reason} (STAT_GPC={:#x} GR_TOPO_GPC={} RING_ENUM_GPC={} expected_gpcs={}); GR_GPC_UNIT NOT read (PRI ring stall guard)",
            regs.stat_gpc,
            cf::gr_topo_gpc_count(regs.gr_topo),
            regs.ring_enum_gpc & 0x1f,
            report.ring_expected_active_gpcs
        );
        return Err(reason);
    }
    let expected = report.ring_expected_active_gpcs;
    let idx = expected - 1;
    let last_off = cf::GR_GPC_UNIT_BASE + idx * cf::GR_GPC_UNIT_STRIDE;
    let last = rd(last_off);
    let present = cf::turing_last_gpc_unit_present(last);
    info!(
        "{label}: GPC-TPO GR_GPC_UNIT[{idx}]@{last_off:#010x}={last:#010x} present={present} (0xbadf1200 IN_RESET accepted pre-OS; 0xbadf2025 rejected)"
    );
    if !present {
        return Err("last-gpc-unit");
    }
    info!(
        "{label}: GPC-TPO VERIFIED active_gpcs={expected} (GR_TOPO={:#x} RING_ENUM_GPC={:#x} STAT_GPC={:#x} shadows preserved across reset)",
        regs.gr_topo, regs.ring_enum_gpc, regs.stat_gpc
    );
    Ok(())
}

/// Restore the pre-edit GPC/PES/TPC fuse-shadow values after a failed
/// post-FLR topology verification. Requires the payload-opened PLM gates to
/// still be open; every write is read back and the caller gets false on any
/// mismatch. Never touches FUSE_WDATA / CMD_WRITE.
#[cfg(feature = "tx")]
fn restore_tpc_edit_shadows_after_flr(
    gpu: &TxGpu,
    layout: crate::cmp_fuse_core::TpcDieLayout,
    report: &crate::cmp_fuse_core::TpcEditReport,
    label: &str,
) -> bool {
    use crate::cmp_fuse_core as cf;
    let rd = |off: u32| gpu.read32_raw(off);
    let mut failures = 0u32;
    let mut writes = 0u32;
    let restore = |off: u32, pre: u32, failures: &mut u32, writes: &mut u32| {
        if cf::bad(pre) {
            *failures += 1;
            return;
        }
        if rd(off) != pre {
            gpu.write32(off, pre);
            *writes += 1;
        }
        if rd(off) != pre {
            *failures += 1;
        }
    };
    for (off, pre) in [
        (cf::FUSE_OPT_GPC_DISABLE, report.gpc_disable_before),
        (cf::FUSE_OPT_GPC_DISABLE_CP, report.gpc_disable_cp_before),
        (cf::FUSE_OPT_GPC_DEFECTIVE, report.gpc_defective_before),
        (cf::FUSE_CTRL_OPT_GPC, report.gpc_ctrl_before),
    ] {
        restore(off, pre, &mut failures, &mut writes);
    }
    if report.pes_touched {
        for (off, pre) in [
            (cf::FUSE_OPT_PES_DISABLE, report.pes_opt_before),
            (cf::FUSE_OPT_PES_DISABLE_CP, report.pes_opt_cp_before),
        ] {
            restore(off, pre, &mut failures, &mut writes);
        }
        for gpc in 0..layout.gpcs {
            restore(
                cf::FUSE_CTRL_OPT_PES_GPC0 + 4 * gpc as u32,
                report.pes_ctrl_before[gpc],
                &mut failures,
                &mut writes,
            );
        }
    }
    for gpc in 0..layout.gpcs {
        let (opt_off, def_off, cp_off, ctrl_off, _) = cf::tpc_edit_regs_for(layout, gpc);
        for (off, pre) in [
            (opt_off, report.opt_before[gpc]),
            (def_off, report.def_before[gpc]),
            (cp_off, report.cp_before[gpc]),
            (ctrl_off, report.ctrl_before[gpc]),
        ] {
            restore(off, pre, &mut failures, &mut writes);
        }
    }
    let ok = failures == 0;
    info!(
        "{label}: ROLLBACK shadow restore writes={writes} failures={failures} ok={ok} (GPC/PES/TPC pre-edit values; no FUSE_WDATA/CMD_WRITE)"
    );
    ok
}

/// Fail-closed rollback after a failed post-FLR whole-GPC verification or
/// Pass 2: restore the pre-edit shadows, issue one corrective FLR so DevInit
/// re-latches the factory topology, and verify the active-GPC count returned
/// to the pre-edit value. Never reads GR_GPC_UNIT across a mismatch.
#[cfg(feature = "tx")]
fn tpc_edit_fail_closed_rollback(
    gpu: &TxGpu,
    assets: &TxAssets,
    layout: crate::cmp_fuse_core::TpcDieLayout,
    report: &crate::cmp_fuse_core::TpcEditReport,
    label: &str,
    tu11x_post_flr: bool,
) -> bool {
    use crate::cmp_fuse_core as cf;
    use crate::tx_booter as tb;
    let pre_active = (0..layout.gpcs)
        .filter(|&gpc| ((report.stat_gpc_before >> gpc) & 1) == 0)
        .count() as u32;
    info!(
        "{label}: FAIL-CLOSED ROLLBACK begin pre_edit_active_gpcs={pre_active} (restoring shadows -> corrective FLR -> topology readback)"
    );
    let restored = restore_tpc_edit_shadows_after_flr(gpu, layout, report, label);
    if !restored {
        info!(
            "{label}: ROLLBACK shadow restore incomplete (PLM gates may be closed) - a corrective FLR cannot relatch the pre-edit topology; canonical failure unwind follows"
        );
        return false;
    }
    let flr_res = tb::flr_phase(gpu, &assets.family, false);
    if let Err(e) = flr_res {
        info!("{label}: ROLLBACK corrective FLR failed ({e:?})");
        return false;
    }
    if tu11x_post_flr {
        if let Err(e) = crate::tu11x_fuse_host::post_flr_verify(gpu) {
            info!("{label}: ROLLBACK TU11X post-FLR verify failed ({e:?}) - continuing rollback readback");
        }
    }
    let gr_topo = gpu.read32_raw(cf::GR_TOPO_STATUS);
    let ring_gpc = gpu.read32_raw(cf::RING_ENUM_GPC);
    let stat_gpc = gpu.read32_raw(cf::FUSE_STATUS_OPT_GPC);
    let gr_count = cf::gr_topo_gpc_count(gr_topo);
    let ring_count = ring_gpc & 0x1f;
    let ok = gr_count == pre_active
        && ring_count == pre_active
        && stat_gpc == report.stat_gpc_before;
    info!(
        "{label}: ROLLBACK readback GR_TOPO={gr_topo:#x} ({gr_count} GPC) RING_ENUM_GPC={ring_gpc:#x} ({ring_count}) STAT_GPC={stat_gpc:#x} want pre_active={pre_active}/STAT_GPC={:#x} relatched={ok}",
        report.stat_gpc_before
    );
    ok
}

/// Turing Pass 2 after FLR: re-arm GPU BME, re-ignite FWSEC when the FLR
/// wiped WPR2, re-publish WprMeta on fresh DMA buffers, fire the same
/// booter/V67 payload, verify execution, optionally write SS0/SS1 (TU10x
/// FEAT path only; TU11x reopens its four fuse-shadow PLM gates and leaves
/// the FEAT block untouched), and restore the stock signature on the host
/// meta page before releasing.
#[cfg(feature = "tx")]
fn turing_pass2_reignite(
    gpu: &TxGpu,
    assets: &TxAssets,
    layout: &crate::tx_fwsec::LayoutOut,
    hdr: &crate::tx_booter::BooterHdr,
    booter_view: &[u8],
    boot: &crate::tx_booter::BootDesc,
    sig_size: usize,
    stock_dev: u64,
    label: &str,
    restore_selectors: bool,
) -> bool {
    use crate::tx_booter as tb;
    let cmd_pre = gpu.pci.config_read_u16(0x04);
    gpu.pci.cfg_write_u16(0x04, cmd_pre | 0x0004);
    let cmd_rb = gpu.pci.config_read_u16(0x04);
    info!("{label}: GPU BME re-armed (cmd={cmd_pre:#06x} -> {cmd_rb:#06x})");
    if cmd_rb & 0x0004 == 0 {
        info!("{label}: BME did not stick - aborting before FWSEC/Booter");
        return false;
    }
    let wpr_hi = gpu.read32_raw(crate::tx::regs::WPR2_HI);
    if (wpr_hi >> 4) == 0 {
        let Some(bl) = assets.bl.as_ref() else {
            info!("{label}: sec2_bl asset missing - cannot re-ignite FWSEC");
            return false;
        };
        if let Err(e) = crate::tx_fwsec::fwsec_ignite_tu10x(gpu, layout, bl, false) {
            info!("{label}: FWSEC re-ignition failed ({e:?})");
            return false;
        }
        info!("{label}: FWSEC re-ignited, WPR2 up");
    } else {
        info!("{label}: WPR2 already up (hi={wpr_hi:#x}) - skipping FWSEC");
    }
    let sig2 = gpu.pci.dma_alloc(sig_size.max(4096));
    let meta2 = gpu.pci.dma_alloc(tb::WPR_META_SIZE);
    let boot2 = gpu.pci.dma_alloc(assets.gsp_boot.len());
    let radix2 = tb::radix_build(gpu, &assets.gsp_image);
    let (mut sig2, mut meta2, mut boot2, mut radix2) = match (sig2, meta2, boot2, radix2) {
        (Ok(s), Ok(m), Ok(b), Ok(r)) => (s, m, b, r),
        (s, m, b, r) => {
            info!(
                "{label}: DMA alloc failed (sig={:?} meta={:?} boot={:?} radix={:?})",
                s.as_ref().err(),
                m.as_ref().err(),
                b.as_ref().err(),
                r.as_ref().err()
            );
            if let Ok(mut x) = s {
                if !x.release(gpu.pci) {
                    info!("MULTIPASS-P2: sig2.release failed on alloc unwind");
                }
            }
            if let Ok(mut x) = m {
                if !x.release(gpu.pci) {
                    info!("MULTIPASS-P2: meta2.release failed on alloc unwind");
                }
            }
            if let Ok(mut x) = b {
                if !x.release(gpu.pci) {
                    info!("MULTIPASS-P2: boot2.release failed on alloc unwind");
                }
            }
            if let Ok(mut x) = r {
                if !x.dma.release(gpu.pci) {
                    info!("MULTIPASS-P2: radix2.release failed on alloc unwind");
                }
            }
            return false;
        }
    };
    unsafe {
        match &assets.v67 {
            Some(v67) => {
                core::ptr::copy_nonoverlapping(v67.as_ptr(), sig2.host, tb::V67_SIZE)
            }
            None => core::ptr::copy_nonoverlapping(
                assets.stock_sig.as_ptr(),
                sig2.host,
                assets.stock_sig.len(),
            ),
        }
        core::ptr::copy_nonoverlapping(
            assets.gsp_boot.as_ptr(),
            boot2.host,
            assets.gsp_boot.len(),
        );
    }
    let packed = unsafe {
        let m = core::slice::from_raw_parts_mut(meta2.host, tb::WPR_META_SIZE);
        tb::wpr_meta_pack(
            m,
            layout,
            assets.family,
            1 << 20,
            sig2.dev,
            sig_size as u64,
            radix2.level0,
            assets.gsp_image.len() as u64,
            boot2.dev,
            boot,
        )
        .is_ok()
    };
    let mut ok = false;
    if packed {
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        match tb::booter_fire_direct(gpu, hdr, booter_view, meta2.dev) {
            Ok(()) => {
                let mv2 = unsafe { core::slice::from_raw_parts(meta2.host, tb::WPR_META_SIZE) };
                ok = tb::verify_execution_tu10x(gpu, &assets.family, true, mv2).is_ok();
                if ok {
                    info!("{label}: Booter verified");
                    if restore_selectors {
                        if let Err(e) =
                            tb::write_selector(gpu, "SS0", tb::TU10X_FEAT_SS0, tb::SS0_UNLOCK)
                        {
                            info!("{label}: SS0 write failed ({e:?})");
                            ok = false;
                        }
                        if let Err(e) =
                            tb::write_selector(gpu, "SS1", tb::TU10X_FEAT_SS1, tb::SS1_UNLOCK)
                        {
                            info!("{label}: SS1 write failed ({e:?})");
                            ok = false;
                        }
                    }
                } else {
                    info!("{label}: Booter verification failed");
                }
            }
            Err(e) => info!("{label}: booter fire failed ({e:?})"),
        }
        unsafe {
            let m = core::slice::from_raw_parts_mut(meta2.host, tb::WPR_META_SIZE);
            tb::signature_restore(m, stock_dev, assets.stock_sig.len() as u64);
        }
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    } else {
        info!("{label}: meta repack failed");
    }
    let _ = sig2.release(gpu.pci);
    let _ = meta2.release(gpu.pci);
    let _ = boot2.release(gpu.pci);
    let _ = radix2.dma.release(gpu.pci);
    if ok {
        if restore_selectors {
            let plm = gpu.read32_raw(tb::TU10X_FEAT_PLM);
            let ss0 = gpu.read32_raw(tb::TU10X_FEAT_SS0);
            let ss1 = gpu.read32_raw(tb::TU10X_FEAT_SS1);
            info!(
                "{label}: POST-PASS2 FEAT_PLM={plm:#010x} SS0={ss0:#010x} SS1={ss1:#010x} (Booter verified & SS0/SS1 restored; stock signature restored on the Pass 2 meta page)"
            );
        } else {
            info!(
                "{label}: POST-PASS2 Booter verified and PLM gates re-opened; stock signature restored on the Pass 2 meta page"
            );
        }
    }
    ok
}

/// Bounded GA10x/Ada multi-pass harness (L0/L1/L3, 2..=16 passes): after
/// Pass 1 has been verified and its stock signature restored, run passes
/// `2..=mp.passes` with the configured inter-pass reset tier (L0 SEC2-only
/// re-fire, L1 PCIe FLR, or L3 XVE-coupled SBR), re-igniting FWSEC when
/// WPR2 is down, firing a fresh per-pass booter with a distinct witness
/// marker in `regs::CANARY_A (0x1480)`, and verifying the readback.
///
/// Witness-slot ordering invariant: `0x1480` is `regs::CANARY_A`, which
/// `canary_arm` intentionally overwrites after the final FLR. Every pass's
/// witness check completes inside this loop before the final FLR and before
/// `canary_arm` runs; future changes must never read the witness after
/// `canary_arm`.
///
/// Wall-clock budget: `MULTIPASS_BUDGET_MS` (60 s) is enforced at the top of
/// each pass (so an in-flight pass may finish slightly past 60 s, then the
/// loop stops). Stock signature is restored on `meta2` and all per-pass DMA
/// buffers are released on every exit path, with no same-session retry.
#[cfg(feature = "tx")]
fn run_ga10x_multipass_smoke(
    gpu: &TxGpu,
    assets: &TxAssets,
    layout: &crate::tx_fwsec::LayoutOut,
    hdr: &crate::tx_booter::BooterHdr,
    booter_view: &[u8],
    boot: &crate::tx_booter::BootDesc,
    config_baseline: &[u32],
    sig_size: usize,
    stock_dev: u64,
    mp: txini::MultipassSmoke,
    quadro_applied: bool,
) -> Result<(), TxError> {
    use crate::tx_booter as tb;
    const MULTIPASS_BUDGET_MS: u64 = 60_000;
    let v67_pass1 = assets.v67.as_ref().ok_or(TxError::EInval)?;
    let v67_pass2 = assets.v67_pass2.as_ref().ok_or(TxError::EInval)?;
    if v67_pass1.len() != tb::V67_SIZE || v67_pass2.len() != tb::V67_SIZE {
        info!(
            "MULTIPASS: payload length mismatch (p1={} p2={} want {}) - refusing",
            v67_pass1.len(),
            v67_pass2.len(),
            tb::V67_SIZE
        );
        return Err(TxError::EInval);
    }
    let loop_t0 = crate::timing::sample();
    let mut min_pass_ms: u64 = u64::MAX;
    let mut max_pass_ms: u64 = 0;
    for pass_idx in 2..=mp.passes {
        if let Some(el) = crate::timing::elapsed_ms(loop_t0) {
            if el >= MULTIPASS_BUDGET_MS {
                info!(
                    "MULTIPASS: wall-clock budget {MULTIPASS_BUDGET_MS} ms exhausted before pass {pass_idx}/{} (elapsed={el} ms) - stopping",
                    mp.passes
                );
                return Err(TxError::ETimeout { tolerated: false });
            }
        }
        let pass_t0 = crate::timing::sample();
        let (pass_v67, want_marker) = if pass_idx % 2 == 0 {
            (v67_pass2, mp.marker_b)
        } else {
            (v67_pass1, mp.marker_a)
        };
        let reset_t0 = crate::timing::sample();
        let mut fwsec_ms: u64 = 0;
        match mp.reset {
            txini::MultipassReset::L0 | txini::MultipassReset::L0Fwsec => {
                let cpuctl = gpu.pci.bar_read_u32(gpu.bar, (eng::SEC2 + 0x100) as u64);
                let mbox0 = gpu.pci.bar_read_u32(gpu.bar, (eng::SEC2 + 0x40) as u64);
                let exci = gpu.pci.bar_read_u32(gpu.bar, (eng::SEC2 + 0xd0) as u64);
                let dmactl = gpu.pci.bar_read_u32(gpu.bar, (eng::SEC2 + 0x10c) as u64);
                let trans0 = gpu.pci.bar_read_u32(gpu.bar, eng::SEC2_FBIF as u64);
                let fbif_ctl = gpu.pci.bar_read_u32(gpu.bar, (eng::SEC2_FBIF + 0x24) as u64);
                let wpr_lo = gpu.read32_raw(regs::WPR2_LO);
                let wpr_hi = gpu.read32_raw(regs::WPR2_HI);
                info!(
                    "MULTIPASS[{pass_idx}/{}] {:?} pre-refire: SEC2 CPUCTL={cpuctl:#010x} MBOX0={mbox0:#010x} EXCI={exci:#010x} DMACTL={dmactl:#010x} TRANSCFG0={trans0:#010x} FBIF_CTL={fbif_ctl:#010x} WPR2={wpr_lo:#010x}/{wpr_hi:#010x}",
                    mp.passes, mp.reset
                );
                if mp.reset == txini::MultipassReset::L0 && (wpr_hi >> 4) == 0 {
                    info!(
                        "MULTIPASS[{pass_idx}/{}] L0 refused: WPR2 is down (hi={wpr_hi:#010x}); L0 skips fwsec_ignite (use l0_fwsec to rebuild WPR2 without FLR)",
                        mp.passes
                    );
                    return Err(TxError::EIO);
                }
                if (cpuctl & 0x10) == 0 {
                    gpu.write32(eng::SEC2 + 0x100, 0x0000_0000);
                    gpu.write32(eng::SEC2 + 0x40, 0);
                    gpu.write32(eng::SEC2 + 0x44, 0);
                    let cpuctl_post = gpu.pci.bar_read_u32(gpu.bar, (eng::SEC2 + 0x100) as u64);
                    let mbox0_post = gpu.pci.bar_read_u32(gpu.bar, (eng::SEC2 + 0x40) as u64);
                    info!(
                        "MULTIPASS[{pass_idx}/{}] {:?} SEC2 halted pre-reset: CPUCTL={cpuctl_post:#010x} MBOX0={mbox0_post:#010x} (no FLR)",
                        mp.passes, mp.reset
                    );
                }
            }
            txini::MultipassReset::L1 => {
                info!("MULTIPASS[{pass_idx}/{}]: L1 - issuing inter-pass PCIe FLR", mp.passes);
                tb::flr_phase(gpu, assets.family, true)?;
                let feat_plm = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_PLM as u64);
                let ss0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_SS0 as u64);
                let ss1 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_SS1 as u64);
                let wpr2_lo = gpu.pci.bar_read_u32(gpu.bar, regs::WPR2_LO as u64);
                let wpr2_hi = gpu.pci.bar_read_u32(gpu.bar, regs::WPR2_HI as u64);
                let wit_post_flr = gpu.pci.bar_read_u32(gpu.bar, regs::CANARY_A as u64);
                info!(
                    "MULTIPASS[{pass_idx}/{}]: post-FLR AON FEAT_PLM={feat_plm:#010x} SS0={ss0:#010x} SS1={ss1:#010x} WPR2_LO={wpr2_lo:#010x} WPR2_HI={wpr2_hi:#010x} witness 0x1480={wit_post_flr:#010x}",
                    mp.passes
                );
                if feat_plm != 0xffff_ffff || ss0 != tb::SS0_UNLOCK || ss1 != tb::SS1_UNLOCK {
                    info!(
                        "MULTIPASS[{pass_idx}/{}]: L1 AON survival LOST across inter-pass FLR (FEAT_PLM={feat_plm:#010x} SS0={ss0:#010x} SS1={ss1:#010x}; want 0xffffffff/{:#010x}/{:#010x}) - aborting",
                        mp.passes,
                        tb::SS0_UNLOCK,
                        tb::SS1_UNLOCK
                    );
                    return Err(TxError::EIO);
                }
                let cmd_pre = gpu.pci.config_read_u16(0x04);
                gpu.pci.cfg_write_u16(0x04, cmd_pre | 0x0004);
                let cmd_rb = gpu.pci.config_read_u16(0x04);
                info!("MULTIPASS[{pass_idx}/{}]: GPU BME re-armed (cmd={cmd_pre:#06x} -> {cmd_rb:#06x})", mp.passes);
                if cmd_rb & 0x0004 == 0 {
                    info!("MULTIPASS[{pass_idx}/{}]: GPU BME did not stick - aborting", mp.passes);
                    return Err(TxError::EIO);
                }
            }
            txini::MultipassReset::L3 => {
                info!("MULTIPASS[{pass_idx}/{}]: L3 - XVE-coupled SBR full AON cold reset", mp.passes);
                let xve_c_plm = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_C_PLM as u64);
                info!("MULTIPASS[{pass_idx}/{}]: L3 pre-arm XVE_C_PLM(0x88ff8)={xve_c_plm:#010x}", mp.passes);
                if xve_c_plm != 0xffff_ffff {
                    info!("MULTIPASS[{pass_idx}/{}]: L3 REFUSED before SBR: XVE_C_PLM={xve_c_plm:#010x} != 0xffffffff", mp.passes);
                    return Err(TxError::EIO);
                }
                gpu.pci.bar_write_u32(gpu.bar, regs::XVE_RESET_CTRL as u64, regs::XVE_RESET_COUPLED_SBR);
                let x700_rb = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_RESET_CTRL as u64);
                info!("MULTIPASS[{pass_idx}/{}]: L3 armed XVE_RESET_CTRL(0x88700)={x700_rb:#010x} (want {:#010x})", mp.passes, regs::XVE_RESET_COUPLED_SBR);
                if x700_rb != regs::XVE_RESET_COUPLED_SBR {
                    info!("MULTIPASS[{pass_idx}/{}]: L3 REFUSED before SBR: XVE_RESET_CTRL readback mismatch ({x700_rb:#010x} != {:#010x})", mp.passes, regs::XVE_RESET_COUPLED_SBR);
                    return Err(TxError::EIO);
                }
                let sbr = crate::revive::sbr_gpu_in_transaction(gpu, config_baseline);
                info!("MULTIPASS[{pass_idx}/{}]: L3 parent-port SBR outcome={sbr:?}", mp.passes);
                if sbr != crate::revive::SbrOutcome::Verified {
                    info!("MULTIPASS[{pass_idx}/{}]: L3 SBR did not verify ({sbr:?}) - stopping", mp.passes);
                    return Err(TxError::EIO);
                }
                let gfw_boot_ok = gpu.poll_us(regs::GFW_BOOT, 0xff, 0xff, 5_000_000, false).is_ok();
                let gfw_halt_ok = gpu.poll_us(regs::GFW_CPUCTL, 0x10, 0x10, 10_000_000, false).is_ok();
                let gfw_boot = gpu.pci.bar_read_u32(gpu.bar, regs::GFW_BOOT as u64);
                let gfw_cpuctl = gpu.pci.bar_read_u32(gpu.bar, regs::GFW_CPUCTL as u64);
                let feat_plm = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_PLM as u64);
                let xve_c_post = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_C_PLM as u64);
                let x700_post = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_RESET_CTRL as u64);
                let ss0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_SS0 as u64);
                let ss1 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_SS1 as u64);
                let wpr2_lo = gpu.pci.bar_read_u32(gpu.bar, regs::WPR2_LO as u64);
                let wpr2_hi = gpu.pci.bar_read_u32(gpu.bar, regs::WPR2_HI as u64);
                let wit_post = gpu.pci.bar_read_u32(gpu.bar, regs::CANARY_A as u64);
                info!(
                    "MULTIPASS[{pass_idx}/{}] L3 post-SBR AON-CHECK: GFW_BOOT={gfw_boot:#x}(ok={gfw_boot_ok}) GFW_CPUCTL={gfw_cpuctl:#x}(ok={gfw_halt_ok}) FEAT_PLM={feat_plm:#010x} XVE_C_PLM={xve_c_post:#010x} XVE700={x700_post:#010x} SS0={ss0:#010x} SS1={ss1:#010x} WPR2={wpr2_lo:#010x}/{wpr2_hi:#010x} witness={wit_post:#010x}",
                    mp.passes
                );
                if !gfw_boot_ok || !gfw_halt_ok || (gfw_boot & 0xff) != 0xff || (gfw_cpuctl & 0x10) == 0 {
                    info!(
                        "MULTIPASS[{pass_idx}/{}] L3 post-SBR GFW verification FAILED (boot_ok={gfw_boot_ok} halt_ok={gfw_halt_ok} GFW_BOOT={gfw_boot:#x} GFW_CPUCTL={gfw_cpuctl:#x}) - refusing before FWSEC",
                        mp.passes
                    );
                    return Err(TxError::EIO);
                }
                if feat_plm == 0xffff_ffff || (wpr2_hi >> 4) != 0 || wit_post != 0 {
                    info!(
                        "MULTIPASS[{pass_idx}/{}] L3 AON cold-reset verification FAILED (want FEAT_PLM relocked, WPR2_HI==0, witness==0)",
                        mp.passes
                    );
                    return Err(TxError::EIO);
                }
                let cmd_pre = gpu.pci.config_read_u16(0x04);
                gpu.pci.cfg_write_u16(0x04, cmd_pre | 0x0004);
                let cmd_rb = gpu.pci.config_read_u16(0x04);
                info!(
                    "MULTIPASS[{pass_idx}/{}] L3 GPU BME re-armed (cmd={cmd_pre:#06x} -> {cmd_rb:#06x})",
                    mp.passes
                );
                if cmd_rb & 0x0004 == 0 {
                    info!("MULTIPASS[{pass_idx}/{}] L3 GPU BME did not stick - aborting", mp.passes);
                    return Err(TxError::EIO);
                }
            }
        }
        let reset_ms = crate::timing::elapsed_ms(reset_t0).unwrap_or(0);
        let v67_pass2 = pass_v67;

    // (d) Second fwsec_ignite when WPR2 is down (residual WPR2_LO check).
    let wpr_lo = gpu.read32_raw(regs::WPR2_LO);
    let wpr_hi = gpu.read32_raw(regs::WPR2_HI);
    info!(
        "MULTIPASS-P2: pre-fwsec WPR2_LO={wpr_lo:#010x} WPR2_HI={wpr_hi:#010x} (hi>>4={:#x}; testing fwsec_ignite with post-FLR residual WPR2_LO)",
        wpr_hi >> 4
    );
    if (wpr_hi >> 4) == 0 {
        let fwsec_t0 = crate::timing::sample();
        if let Err(e) = crate::tx_fwsec::fwsec_ignite(gpu, layout) {
            info!("MULTIPASS-P2: second fwsec_ignite FAILED ({e:?}) - stopping, no same-session retry");
            return Err(e);
        }
        fwsec_ms = crate::timing::elapsed_ms(fwsec_t0).unwrap_or(0);
        let wpr_lo2 = gpu.read32_raw(regs::WPR2_LO);
        let wpr_hi2 = gpu.read32_raw(regs::WPR2_HI);
        info!("MULTIPASS-P2: post-FWSEC WPR2_LO={wpr_lo2:#010x} WPR2_HI={wpr_hi2:#010x}");
    } else {
        info!("MULTIPASS-P2: WPR2 already up (hi={wpr_hi:#010x}) - skipping second fwsec_ignite");
    }

    // (e) Fresh Pass 2 DMA buffers.
    let sig2 = gpu.pci.dma_alloc(v67_pass2.len());
    let meta2 = gpu.pci.dma_alloc(tb::WPR_META_SIZE);
    let boot2 = gpu.pci.dma_alloc(assets.gsp_boot.len());
    let radix2 = tb::radix_build(gpu, &assets.gsp_image);
    let (mut sig2, mut meta2, mut boot2, mut radix2) = match (sig2, meta2, boot2, radix2) {
        (Ok(s), Ok(m), Ok(b), Ok(r)) => (s, m, b, r),
        (s, m, b, r) => {
            info!(
                "MULTIPASS-P2: DMA alloc failed (sig={:?} meta={:?} boot={:?} radix={:?})",
                s.as_ref().err(),
                m.as_ref().err(),
                b.as_ref().err(),
                r.as_ref().err()
            );
            if let Ok(mut x) = s {
                if !x.release(gpu.pci) {
                    info!("MULTIPASS-P2: sig2.release failed on alloc unwind");
                }
            }
            if let Ok(mut x) = m {
                if !x.release(gpu.pci) {
                    info!("MULTIPASS-P2: meta2.release failed on alloc unwind");
                }
            }
            if let Ok(mut x) = b {
                if !x.release(gpu.pci) {
                    info!("MULTIPASS-P2: boot2.release failed on alloc unwind");
                }
            }
            if let Ok(mut x) = r {
                if !x.dma.release(gpu.pci) {
                    info!("MULTIPASS-P2: radix2.release failed on alloc unwind");
                }
            }
            return Err(TxError::EIO);
        }
    };
    unsafe {
        core::ptr::copy_nonoverlapping(v67_pass2.as_ptr(), sig2.host, tb::V67_SIZE);
        core::ptr::copy_nonoverlapping(assets.gsp_boot.as_ptr(), boot2.host, assets.gsp_boot.len());
    }
    let packed = unsafe {
        let m = core::slice::from_raw_parts_mut(meta2.host, tb::WPR_META_SIZE);
        tb::wpr_meta_pack(
            m,
            layout,
            assets.family,
            1 << 20,
            sig2.dev,
            sig_size as u64,
            radix2.level0,
            assets.gsp_image.len() as u64,
            boot2.dev,
            boot,
        )
        .is_ok()
    };
    if !packed {
        info!("MULTIPASS-P2: wpr_meta_pack failed - aborting before fire");
        if !sig2.release(gpu.pci) {
            info!("MULTIPASS-P2: sig2.release failed after meta_pack error");
        }
        if !meta2.release(gpu.pci) {
            info!("MULTIPASS-P2: meta2.release failed after meta_pack error");
        }
        if !boot2.release(gpu.pci) {
            info!("MULTIPASS-P2: boot2.release failed after meta_pack error");
        }
        if !radix2.dma.release(gpu.pci) {
            info!("MULTIPASS-P2: radix2.release failed after meta_pack error");
        }
        return Err(TxError::EInval);
    }
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);

    // (f) Clear witness & fire per-pass booter (NEVER PlmFlip). Every exit
    // path below restores the stock signature on meta2 and releases the
    // per-pass DMA buffers.
    let booter_t0 = crate::timing::sample();
    let verdict: Result<(), TxError> = (|| {
        if let Err(e) = tb::clear_witness(gpu, regs::CANARY_A, "MULTIPASS") {
            return Err(e);
        }
        let wait2 = if assets.family == "ga102" {
            tb::BooterWait::Witness {
                addr: regs::CANARY_A,
                want: want_marker,
            }
        } else {
            tb::BooterWait::Halt
        };
        if let Err(e) = tb::booter_fire(gpu, hdr, booter_view, meta2.dev, wait2) {
            let w0 = gpu.pci.bar_read_u32(gpu.bar, regs::CANARY_A as u64);
            let w1 = gpu.pci.bar_read_u32(gpu.bar, (regs::CANARY_A + 4) as u64);
            let w2 = gpu.pci.bar_read_u32(gpu.bar, (regs::CANARY_A + 8) as u64);
            let w3 = gpu.pci.bar_read_u32(gpu.bar, (regs::CANARY_A + 12) as u64);
            let sc = gpu.pci.bar_read_u32(gpu.bar, (eng::SEC2 + 0x100) as u64);
            let sm = gpu.pci.bar_read_u32(gpu.bar, (eng::SEC2 + 0x40) as u64);
            let se = gpu.pci.bar_read_u32(gpu.bar, (eng::SEC2 + 0xd0) as u64);
            let sd = gpu.pci.bar_read_u32(gpu.bar, (eng::SEC2 + 0x10c) as u64);
            let fc = gpu.pci.bar_read_u32(gpu.bar, (eng::SEC2_FBIF + 0x24) as u64);
            let ft = gpu.pci.bar_read_u32(gpu.bar, eng::SEC2_FBIF as u64);
            info!(
                "MULTIPASS[{pass_idx}/{}]: BOOTER-FAIL-FORENSICS 0x1480={w0:#010x} 0x1484={w1:#010x} 0x1488={w2:#010x} 0x148c={w3:#010x} SEC2 CPUCTL={sc:#010x} MBOX0={sm:#010x} EXCI={se:#010x} DMACTL={sd:#010x} FBIF_CTL={fc:#010x} TRANSCFG0={ft:#010x}",
                mp.passes
            );
            return Err(e);
        }

        // (g) Pass 2 readback verdict.
        let wit0 = gpu.pci.bar_read_u32(gpu.bar, regs::CANARY_A as u64);
        let wit1 = gpu.pci.bar_read_u32(gpu.bar, (regs::CANARY_A + 4) as u64);
        let wit2 = gpu.pci.bar_read_u32(gpu.bar, (regs::CANARY_A + 8) as u64);
        let wit3 = gpu.pci.bar_read_u32(gpu.bar, (regs::CANARY_A + 12) as u64);
        let plm = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_PLM as u64);
        let ss0_rb = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_SS0 as u64);
        let ss1_rb = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_SS1 as u64);
        let readout1 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_READOUT_1 as u64);
        let mbox0 = gpu.pci.bar_read_u32(gpu.bar, (crate::tx::eng::SEC2 + 0x40) as u64);
        let wpr2_hi_rb = gpu.pci.bar_read_u32(gpu.bar, regs::WPR2_HI as u64);
        info!(
            "MULTIPASS-P2: readback 0x1480={wit0:#010x} 0x1484={wit1:#010x} 0x1488={wit2:#010x} 0x148c={wit3:#010x} FEAT_PLM={plm:#010x} SS0={ss0_rb:#010x} SS1={ss1_rb:#010x} FEAT_READOUT_1={readout1:#010x} SEC2_MBOX0={mbox0:#010x} WPR2_HI={wpr2_hi_rb:#010x}"
        );
        let mut ok = wit0 == want_marker && plm == 0xffff_ffff;
        if assets.family == "ad102" {
            let xve_plm = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_PLM as u64);
            let reconf_plm = gpu.pci.bar_read_u32(gpu.bar, regs::RECONFIG_PLM as u64);
            info!(
                "MULTIPASS-P2: ad102 readback XVE_PLM={xve_plm:#010x} RECONFIG_PLM={reconf_plm:#010x}"
            );
            ok &= mbox0 == 0x67b0_0001 && xve_plm == 0xffff_ffff && reconf_plm == 0xffff_ffff;
        }
        if !ok {
            info!(
                "MULTIPASS[{pass_idx}/{}]: readback verdict FAILED (wit0={wit0:#010x} want {want_marker:#010x} plm={plm:#010x}) - aborting without retry",
                mp.passes
            );
            return Err(TxError::EIO);
        }
        if mp.reset == txini::MultipassReset::L3 {
            tb::write_selector(gpu, "SS0", regs::FEAT_SS0, tb::SS0_UNLOCK)?;
            tb::write_selector(gpu, "SS1", regs::FEAT_SS1, tb::SS1_UNLOCK)?;
            if quadro_applied {
                let _ = apply_quadro_override(gpu, false)?;
            }
            info!(
                "MULTIPASS[{pass_idx}/{}] L3: post-pass AON unlock restored (SS0/SS1{})",
                mp.passes,
                if quadro_applied { "+QUADRO" } else { "" }
            );
        } else if quadro_applied {
            let quadro_rb = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_QUADRO as u64);
            let readout0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_READOUT_0 as u64);
            info!(
                "MULTIPASS[{pass_idx}/{}]: quadro readback FEAT_QUADRO={quadro_rb:#010x} FEAT_READOUT_0={readout0:#010x}",
                mp.passes
            );
            if quadro_rb != tb::QUADRO_UNLOCK
                || (readout0 & tb::QUADRO_READOUT_MASK) != tb::QUADRO_READOUT_UNLOCK
            {
                return Err(TxError::EIO);
            }
        }
        Ok(())
    })();
    let booter_ms = crate::timing::elapsed_ms(booter_t0).unwrap_or(0);

    // Restore stock signature on meta2 + release Pass 2 buffers on EVERY path.
    unsafe {
        let m2 = core::slice::from_raw_parts_mut(meta2.host, tb::WPR_META_SIZE);
        tb::signature_restore(m2, stock_dev, assets.stock_sig.len() as u64);
    }
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    let mut release_errs: u8 = 0;
    if !sig2.release(gpu.pci) {
        release_errs += 1;
        info!("MULTIPASS[{pass_idx}/{}]: sig2.release failed", mp.passes);
    }
    if !meta2.release(gpu.pci) {
        release_errs += 1;
        info!("MULTIPASS[{pass_idx}/{}]: meta2.release failed", mp.passes);
    }
    if !boot2.release(gpu.pci) {
        release_errs += 1;
        info!("MULTIPASS[{pass_idx}/{}]: boot2.release failed", mp.passes);
    }
    if !radix2.dma.release(gpu.pci) {
        release_errs += 1;
        info!("MULTIPASS[{pass_idx}/{}]: radix2.release failed", mp.passes);
    }
    if release_errs > 0 {
        info!(
            "MULTIPASS[{pass_idx}/{}]: WARNING - {release_errs}/4 per-pass DMA release(s) returned false",
            mp.passes
        );
    }

    match verdict {
        Ok(()) => {
            let pass_ms = crate::timing::elapsed_ms(pass_t0).unwrap_or(0);
            if pass_ms < min_pass_ms {
                min_pass_ms = pass_ms;
            }
            if pass_ms > max_pass_ms {
                max_pass_ms = pass_ms;
            }
            info!(
                "MULTIPASS-PASS[{pass_idx}/{}]: OK tier={:?} marker={want_marker:#010x} reset_ms={reset_ms} fwsec_ms={fwsec_ms} booter_ms={booter_ms} total_ms={pass_ms}",
                mp.passes, mp.reset
            );
            continue;
        }
        Err(e) => return Err(e),
    }
    }
    let loop_ms = crate::timing::elapsed_ms(loop_t0).unwrap_or(0);
    info!(
        "MULTIPASS-SUMMARY: tier={:?} passes={}/{} loop_ms={loop_ms} min_pass_ms={min_pass_ms} max_pass_ms={max_pass_ms} (stock signature restored; proceeding to final FLR/handoff)",
        mp.reset, mp.passes, mp.passes
    );
    Ok(())
}

/// Whole-GPC two-pass driver (issue #415, TU10x): post-edit FLR (fuse
/// shadows + EN_SW_OVERRIDE survive, DevInit re-latches topology) -> verify
/// the requested active-GPC count and shadows -> Pass 2 FWSEC+Booter
/// re-ignition to restore Turing FEAT_PLM/SS0/SS1 -> optional Quadro
/// re-apply. Any miss runs the fail-closed rollback before returning Err.
#[cfg(feature = "tx")]
fn run_tu10x_gpc_two_pass(
    gpu: &TxGpu,
    assets: &TxAssets,
    booter_layout: &crate::tx_fwsec::LayoutOut,
    tpc_layout: crate::cmp_fuse_core::TpcDieLayout,
    hdr: &crate::tx_booter::BooterHdr,
    booter_view: &[u8],
    boot: &crate::tx_booter::BootDesc,
    report: &crate::cmp_fuse_core::TpcEditReport,
    config_baseline: &[u32],
    sig_size: usize,
    stock_dev: u64,
    tx_quadro: bool,
    rebar_pair: Option<(u32, u32, txini::RebarRoute)>,
) -> Result<bool, TxError> {
    use crate::tx_booter as tb;
    let sbr_test = crate::tx::probe_file("\\tx-gpc-sbr-test.txt");
    let post_reset_label = if sbr_test { "POST-SBR-TU10X" } else { "POST-FLR-TU10X" };
    let reset_kind = if sbr_test { "SBR" } else { "FLR" };
    if sbr_test {
        info!(
            "GPC-SBR-TEST: \\tx-gpc-sbr-test.txt present - replacing the post-edit PCIe FLR with a parent-port Secondary Bus Reset (experimental: SBR is not FLR and may not re-run VBIOS GFW/DevInit)"
        );
    }
    info!(
        "GPC-FLR: TPC-EDIT pending (expected active GPCs={} on {}); restoring stock signature done, issuing {} (EN_SW_OVERRIDE + fuse shadows survive, DevInit re-latches RING_ENUM_GPC/GR_TOPO)",
        report.ring_expected_active_gpcs,
        report.die_name,
        if sbr_test { "parent-port SBR test" } else { "PCIe FLR" }
    );
    if sbr_test {
        let outcome = crate::revive::sbr_gpu_in_transaction(gpu, config_baseline);
        info!("GPC-SBR-TEST: parent-port SBR outcome={outcome:?}");
        if outcome != crate::revive::SbrOutcome::Verified {
            info!(
                "GPC-SBR-TEST: SBR did not verify ({outcome:?}) - fail-closed shadow rollback follows"
            );
            let _ = tpc_edit_fail_closed_rollback(
                gpu,
                assets,
                tpc_layout,
                report,
                "GPC-SBR-TEST",
                false,
            );
            return Err(TxError::ETpcEdit);
        }
        let feat_plm = gpu.read32_raw(tb::TU10X_FEAT_PLM);
        let ss0 = gpu.read32_raw(tb::TU10X_FEAT_SS0);
        let ss1 = gpu.read32_raw(tb::TU10X_FEAT_SS1);
        let wpr_lo = gpu.read32_raw(regs::WPR2_LO);
        let wpr_hi = gpu.read32_raw(regs::WPR2_HI);
        info!(
            "GPC-SBR-TEST: POST-SBR state FEAT_PLM={feat_plm:#010x} SS0={ss0:#010x} SS1={ss1:#010x} WPR2={wpr_lo:#x}/{wpr_hi:#x} (read before post-reset verification/Pass 2)"
        );
    } else if let Err(e) = tb::flr_phase(gpu, &assets.family, false) {
        info!(
            "GPC-FLR: FLR refused/failed ({e:?}) before the reset was issued - fail-closed shadow rollback follows"
        );
        let _ = tpc_edit_fail_closed_rollback(
            gpu,
            assets,
            tpc_layout,
            report,
            "GPC-FLR-PRE",
            false,
        );
        return Err(e);
    }
    let post_flr = turing_gpc_post_flr_verify(gpu, tpc_layout, report, post_reset_label);
    match &post_flr {
        Ok(()) => info!(
            "GPC-FLR: post-reset topology verified under {post_reset_label} - Pass 2 FWSEC+Booter re-ignition required because the reset cleared FEAT_PLM/SS0/SS1"
        ),
        Err(reason) => info!(
            "GPC-FLR: post-reset topology verification FAILED under {post_reset_label} ({reason}) - Pass 2 still runs to re-open the PLM gates so fail-closed shadow rollback can land"
        ),
    }
    // Always run Pass 2 before the verdict (issue #415 order): FLR closes the
    // fuse PLM gates too, so Pass 2 is what re-opens FEAT/DEBUG/FLOORSWEEP
    // for selectors AND for the fail-closed shadow-restore rollback.
    let pass2_ok = turing_pass2_reignite(
        gpu,
        assets,
        booter_layout,
        hdr,
        booter_view,
        boot,
        sig_size,
        stock_dev,
        "TU10X-PASS2",
        true,
    );
    if post_flr.is_err() || !pass2_ok {
        info!(
            "GPC-FLR: two-pass verification failed (post_flr_ok={} pass2_ok={}) - fail-closed rollback follows",
            post_flr.is_ok(),
            pass2_ok
        );
        let _ = tpc_edit_fail_closed_rollback(
            gpu,
            assets,
            tpc_layout,
            report,
            "GPC-FLR",
            false,
        );
        return Err(TxError::ETpcEdit);
    }
    if let Some((select, advertise, route)) = rebar_pair {
        // Combined rebar_then_tx on TU10x two-pass: the register pair ran
        // before the transaction under the old "Turing skips FLR" assumption.
        // The two-pass reset leaves the XVE ReBAR advertisement state reset
        // (TU106 log: CFG/CAP back to stock, CTL retained), so restore the
        // ReBAR-related registers and verify by read-back (same routine as
        // TU11x post-FLR; Stage B placement is preserved, not a flow re-run).
        info!(
            "GPC-FLR: re-applying the combined ReBAR pair after the two-pass FLR (select={select}, advertise={advertise})"
        );
        if let Err(e) = crate::tx::run_rebar_with_route(gpu, gpu.pci, select, advertise, route) {
            info!("GPC-FLR: ReBAR re-apply after Pass 2 failed ({e:?}) - fail-closed rollback follows");
            let _ = tpc_edit_fail_closed_rollback(
                gpu,
                assets,
                tpc_layout,
                report,
                "GPC-FLR-REBAR",
                false,
            );
            return Err(e);
        }
        info!("GPC-FLR: ReBAR pair re-applied and readback-verified after the two-pass FLR");
    }
    let mut quadro_now = false;
    if tx_quadro {
        match apply_quadro_override(gpu, true) {
            Ok(v) => {
                quadro_now = v;
                if v {
                    let q_ovr = gpu.read32_raw(tb::TU10X_FEAT_QUADRO);
                    let q_ro0 = gpu.read32_raw(tb::TU10X_FEAT_READOUT_0);
                    let q_ok = q_ovr == tb::QUADRO_UNLOCK
                        && (q_ro0 & tb::QUADRO_READOUT_MASK) == tb::QUADRO_READOUT_UNLOCK;
                    info!(
                        "POST-PASS2: QUADRO={q_ovr:#010x} READOUT_0={q_ro0:#010x} ok={q_ok} (Turing FEAT block 0x409654/0x409660 re-applied after FLR)"
                    );
                    if !q_ok {
                        info!("GPC-FLR: Pass 2 Quadro readback mismatch - fail-closed rollback follows");
                        let _ = tpc_edit_fail_closed_rollback(
                            gpu,
                            assets,
                            tpc_layout,
                            report,
                            "GPC-FLR-QUADRO",
                            false,
                        );
                        return Err(TxError::EIO);
                    }
                }
            }
            Err(e) => {
                info!("GPC-FLR: Pass 2 Quadro re-apply failed ({e:?}) - fail-closed rollback follows");
                let _ = tpc_edit_fail_closed_rollback(
                    gpu,
                    assets,
                    tpc_layout,
                    report,
                    "GPC-FLR-QUADRO",
                    false,
                );
                return Err(e);
            }
        }
    }
    info!(
        "GPC-FLR: two-pass whole-GPC commit complete (active GPCs={} verified after {reset_kind}; FEAT selectors restored by Pass 2; stock signature restored)",
        report.ring_expected_active_gpcs
    );
    Ok(quadro_now)
}

/// Transaction, phases mirror sim::transaction and the C reference:
/// guards -> gfw -> layout -> FWSEC ignition (WPR2) -> [booter fire ->
/// triad -> selectors -> signature restore -> FLR + post-FLR].
/// The bracketed tail lands with the booter-publication tranche.
///
/// `_identity` is `None` when the opt-in identity gate is not configured
/// (`\tx-prom-sha256.txt` absent - field-proven default, unchanged), `Some`
/// when it is configured and `identity::authorize` verified this card. The
/// call site (`tx_one_card`) cannot reach this function at all without
/// going through `authorize()` first and handling its `Refused` case, so
/// the gate - when an operator opts into it - cannot be bypassed by a
/// missed call site.
///
/// `bridge_slot` is the caller-owned BridgeMaster guard (None = never armed
/// yet). This
/// function arms it mid-transaction and releases it ONLY on the clean
/// success tail; on an error return the guard comes back armed and the
/// caller must release it AFTER its `emergency_flr` (post-reset nothing can
/// be in flight through the bridges) - releasing earlier would clear
/// bus-master under possibly-live DMA (booter 0x89 family), never releasing
/// would carry our bus-master bits across the handoff into Windows (dirty
/// BME shape, known-pit #3/#9). Skip-class errors (EALREADY/EWarm/EBusy/
/// EClaimUnreadable) all return before the arm point, so their slot stays
/// None.
#[cfg(feature = "tx")]
pub fn run_transaction(
    gpu: &TxGpu,
    assets: &TxAssets,
    pci_handle: Option<uefi::Handle>,
    _identity: Option<crate::identity::VerifiedIdentity<'_>>,
    bridge_slot: &mut Option<crate::pci::BridgeMaster>,
    prior_target_gop_seen: bool,
    prior_initial_attrs: Option<Option<u64>>,
    tu11x_rebar: Option<(u32, u32, txini::RebarRoute)>,
    post_unlock_rebar: Option<PostUnlockRebar<'_>>,
) -> Result<(), TxError> {
    info!("TX: BEGIN (phases: detach claim pre-flr scrub gfw layout fwsec booter verify selectors restore flr)");

    // Experimental override (\tx-force-continue.txt): on a booter-stage
    // failure, continue the unwind with a selector probe instead of
    // aborting. Default OFF; see the FORCE-CONTINUE banner at the failure
    // site for what the experiment can and cannot show.
    let force_continue = crate::config::flag(crate::config::FlagArm::ForceContinue);
    if force_continue {
        info!("TX: force-continue arm present - booter-stage failures fall through to the selector probe");
    }
    if probe_file("\\tx-gpc-sbr-test.txt") {
        info!(
            "TX: \\tx-gpc-sbr-test.txt present - TU10x whole-GPC two-pass will replace the post-edit FLR with a parent-port SBR (experimental; requires gpc_unlock; SBR is not FLR)"
        );
    }

    // Above-4GB staging gate (issues #14/#16): Turing booters exit 0x91 on
    // some cards when the WprMeta lands below 4GB; the high path is the
    // driver-exact configuration. Gated to 'tu10x' so GA10x/Ada keep the
    // allocation path they were field-verified with. \tx-low-staging.txt
    // reverts even tu10x to the legacy path (A/B testing).
    let high_staging = family_is_turing(assets.family);
    crate::pci::set_high_staging(high_staging);
    if !crate::ultrafast() {
        info!("TX: >4GB staging gate: {high_staging} (family {})", assets.family);
    }
    let tu11x_standard = assets.family == "tu11x" && assets.v67.is_some();
    if tu11x_standard {
        info!(
            "TX-TU11X: standard unlock flow (same policy level as 20-series): four-gate golden payload -> volatile fuse-shadow Gen3 host stage (four PLM gates kept OPEN) -> stock signature restore -> clean post-Gen3 FLR (acceptance mechanism, 30-series-isomorphic) -> post-FLR read-back; NO FEAT/SS selector writes, NO gate-close writes, NO FEAT relock"
        );
    }

    // FEAT gate at handoff. DEFAULT (all families): the gate stays OPEN -
    // the SS override values are the payload and they are AON, so the open
    // gate buys the in-OS write surface (ssdiag --reapply) at no cost to
    // the unlock. The 2026-11-08 TU106 bench closed the old Run A/B
    // question: PLM open at handoff is healthy end-to-end on the GSP-mode
    // driver stack (loader -> card's own GOP rebuild -> Windows driver ->
    // in-OS readback, canary intact, PLM still 0xffffffff in Windows); the
    // fires-13/14 negative ("PLM open kills the Windows Turing driver")
    // predates the GSP-mode driver being the only supported Turing path and
    // did not reproduce (docs/evidence/tu106-1f07/keep-open-2026-11-08/).
    // GA10x/Ada always shipped gate-open; Turing now joins them.
    // \tx-relock.txt restores the legacy closing write for all three
    // families - the GA10x/Ada arm of that marker has never been benched.
    let tx_relock = crate::config::flag(crate::config::FlagArm::Relock);
    if tx_relock {
        info!("TX: relock arm present - the FEAT gate gets RELOCKED at handoff (legacy shape)");
    } else if family_is_turing(assets.family) && !crate::ultrafast() {
        info!("TX: FEAT gate stays OPEN at handoff (default since 2026-11-08; the relock arm restores the legacy relock)");
    }
    let tx_quadro = crate::config::quadro();
    if !tu11x_standard {
        if tx_quadro {
            if family_is_turing(assets.family) {
                info!(
                    "TX: Quadro override enabled (default ON; opt out with quadro = false or \\tx-no-quadro.txt) - will write Turing FEAT_OVR_QUADRO (0x409654={:#010x}) behind FEAT_PLM (0x409650) and verify FECS_FEATURE_READOUT (0x409660)",
                    tb::QUADRO_UNLOCK
                );
            } else {
                info!(
                    "TX: Quadro override enabled (default ON; opt out with quadro = false or \\tx-no-quadro.txt) - will write NV_FUSE_FEATURE_OVERRIDE_QUADRO (0x823808={:#010x}) behind FEAT_PLM and verify FEAT_READOUT_0 (0x823814)",
                    tb::QUADRO_UNLOCK
                );
            }
        } else {
            info!("TX: Quadro override disabled (quadro = false or \\tx-no-quadro.txt) - no override write");
        }
    }
    let tx_ecc = crate::config::ecc();
    if let Some(mode) = tx_ecc {
        if family_is_turing(assets.family) {
            info!("TX: ecc arm ({mode:?}) ignored on Turing (no 0x823800 FEAT_PLM_0 cluster)");
        } else if assets.family != "ga102" {
            info!(
                "TX: ecc arm ({mode:?}) deferred on family '{}' - the AD10x default 6-write payload cannot open FEAT_PLM_0 (0x823800); Ampere GA10x only until multi-pass FLR/payload capacity work",
                assets.family
            );
        } else {
            info!(
                "TX: ecc arm present (ecc = {:?}) - will write 0x82380c/10/2c in pre-DevInit FLR window behind FEAT_PLM_0 (0x823800) on all GA10x (Ampere) dies; readback is the verdict",
                mode
            );
        }
    }
    let tx_msix = crate::config::msix();
    if tx_msix {
        info!(
            "TX: msix arm present - will clear NV_XVE_PRIV_MISC_1 (0x08841c) bit29 POST-FLR after DevInit and verify CAP_VNDR (0x0880b4) -> 0xc8"
        );
    }
    let tx_rebar_cap = crate::config::rebar_cap();
    if let Some(sel) = tx_rebar_cap {
        let top_mb = 1u64 << (sel + 6);
        if assets.family == "ga102" {
            info!(
                "TX: rebar_cap arm present (sel={sel}, top={top_mb} MiB) - will write XVE_CFG_DCC (0x088dcc) POST-FLR behind XVE_ED0_PLM (0x088ed0)"
            );
        } else {
            info!(
                "TX: rebar_cap arm (sel={sel}, top={top_mb} MiB) deferred on family '{}' - needs an Ampere all-AON payload opening XVE_ED0_PLM (0x088ed0); Ada 6-write payload deferred",
                assets.family
            );
        }
    }
    let tx_sriov = crate::config::sriov();
    if let Some(mode) = tx_sriov {
        if assets.family == "ga102" {
            info!(
                "TX: sriov arm present (sriov = {mode:?}) - will clear XVE_71C (0x08871c) bit0 POST-FLR behind XVE_D4_PLM (0x088fec) and verify REBAR_HDR -> 0xbcc"
            );
        } else {
            info!(
                "TX: sriov arm (sriov = {mode:?}) deferred on family '{}' - needs an Ampere all-AON payload opening XVE_D4/D0_PLM; Turing lacks the XVE D0/D4/C PLMs and Ada 6-write payload is deferred",
                assets.family
            );
        }
    }

    // Resume-entry preflight FIRST, before anything is detached or written:
    // a non-D0 entry means the firmware did not POST this card (sleep/resume
    // or fast-startup handoff), which changes what the Windows driver will
    // do with the state we leave behind.
    // \tx-no-pm-preflight.txt skips it for the #17/#62 ablation axis: the
    // guarded C-parity build compiled it out (travis overlay T2, Phase B) -
    // one PMCSR force-D0 config write is the only behavioral difference on a
    // cold D0 entry.
    if probe_file("\\tx-no-pm-preflight.txt") {
        info!("TX: \\tx-no-pm-preflight.txt present - PM preflight skipped (guarded-overlay parity, one PMCSR write)");
    } else {
        crate::tx_detach::pm_preflight(gpu.pci).map_err(|e| {
            info!("TX: PM preflight: {e}");
            TxError::EWarm
        })?;
    }

    // TOTORONG craft: all console + vendor drivers off the device, PciIo
    // exclusively claimed, IO|MEM|BME enabled, config baseline captured.
    // (Black screen starts here by design; the log file keeps recording.)
    let claim_opts = crate::tx_detach::ClaimOpts {
        prior_target_gop_seen,
        prior_initial_attrs,
        ..Default::default()
    };
    let claim_res = match pci_handle {
        Some(handle) => crate::tx_detach::detach_and_claim_opts(handle, claim_opts),
        None => crate::tx_detach::detach_and_claim_raw(gpu.pci, &claim_opts),
    };
    let claim = match claim_res {
        Ok(c) => c,
        Err(e) => {
            info!("TX: detach+claim FAILED: {e}");
            return Err(TxError::EClaimFailed);
        }
    };
    info!("TX: detach+claim ok");

    // TPC-EDIT early gate (issues #395/#400/#430): validate an unsupported die
    // or an illegal tpc_unlock/tpc_lock/gpc_unlock/ring_enum request BEFORE
    // claim_guards / authority_scan / scrubber / layout / FWSEC / booter /
    // selectors / SS. BAR0 is claimed and the card is in D0 here
    // (detach_and_claim ran), so the raw PMC_BOOT_0 read is safe. An
    // unreadable/poison PMC_BOOT_0 is deferred to the normal stage preflight
    // instead of being misclassified as an unsupported die. A refusal issues
    // zero MMIO writes and no FLR, disables only the optional TPC stage, and
    // lets the base SS/Quadro unlock transaction continue (#554).
    let mut tpc_edit = assets.tpc_edit;
    if let Some(options) = tpc_edit {
        let boot0 = gpu.read32_raw(0);
        if crate::cmp_fuse_core::bad(boot0) {
            info!(
                "TPC-EDIT: early validation deferred - PMC_BOOT_0 raw read {boot0:#010x} is unreadable/poison; leaving the decision to the normal TPC-EDIT preflight"
            );
        } else {
            match crate::cmp_fuse_core::validate_tpc_edit_for_boot0(boot0, &options.config) {
                Ok(layout) => info!(
                    "TPC-EDIT: early validation ok - die {} (die_id=0x{:03x} PMC_BOOT_0={boot0:#010x}) bank {:?}; continuing transaction",
                    layout.name, layout.die_id, layout.bank
                ),
                Err(error) => {
                    let die_id = (boot0 >> 20) & 0xfff;
                    let cfg_id = gpu.pci.config_read_u32(0);
                    info!(
                        "TPC-EDIT: EARLY REFUSED - device 10de:{:04x} (family {}, cfg={cfg_id:#010x}) PMC_BOOT_0={boot0:#010x} die_id=0x{die_id:03x}: {error:?} ({})",
                        cfg_id & 0xffff,
                        assets.family,
                        error.checkpoint()
                    );
                    info!(
                        "TPC-EDIT: early refusal hint - {}; zero TPC MMIO writes, no FLR; TPC stage disabled, base unlock continues",
                        crate::cmp_fuse_core::tpc_edit_refusal_hint(error)
                    );
                    tpc_edit = None;
                }
            }
        }
    }

    // (The in-transaction SBR experiment arm retired 2026-11-25 together
    // with its \tx-sbr-gpu.txt marker: SBR is now BUILT INTO the rebar
    // arms - the XVE page is reset-gated - and a transaction-side SBR has
    // no role on a pure unlock boot. Its old rebar_then_tx skip branch
    // (a second SBR re-latches ReBAR config away from the written pair)
    // retired with the arm it guarded.)

    // WPR2 cold-state guard (issue #4.2): WPR2-up at entry is triaged
    // inside claim_guards on firmware-window evidence (GFW/BSI proof
    // accepts, warm-driver residue refuses). The pre-FLR "self-induced"
    // input retired with the pre-flr experiment (2026-11-25).
    claim_guards(gpu, assets.family)?;

    // CMP 40HX fuse-shadow stage (armed only): the falcgen six-write payload
    // opens FEAT_PLM and the three Gen3 gates; no gate-close snapshot or
    // recovery writes are performed (all gates stay open at handoff).
    // Default (None) adds zero reads/writes.

    // Differential authority map while both engines sit in the as-booted
    // state: localizes the SEC2 start-authority gate before any reset.
    authority_scan(gpu);

    // Issue #17/#62 matrix (Turing, marker-gated, default OFF): two
    // environment steps the C reference performs and the plain path never
    // does. \tx-host-probe.txt replays its host probe writes (its own log
    // proves they change some PLM/SS writable bits - NOT a read-only
    // diagnostic); \tx-ptimer-seed.txt seeds PTIMER from the RTC (PLM
    // anti-replay validation needs sane GPU time; the reference omits the
    // day-of-month field - preserved verbatim, not a precise wall clock).
    if family_is_turing(assets.family) {
        // probe_file, not read_boot_file: these are UI switches (zero-byte
        // files by design); read_boot_file refuses size==0, so a dropped
        // EMPTY marker was silently ignored (issue #106).
        if crate::config::flag(crate::config::FlagArm::HostProbe) {
            host_probe_reference(gpu);
        }
        if probe_file("\\tx-ptimer-seed.txt") {
            ptimer_seed_reference(gpu);
        }
    }

    // The kernel AD102 driver runs the SEC2 scrubber before FWSEC, but the
    // community unlock chains (unlock_610.c "GA102 has no scrubber" + every
    // gpu-unlock-ada card through 28e1) boot FWSEC/booter WITHOUT one - and
    // their entry state equals ours (GFW done, BSI handoff=1). Attempt it,
    // log the verdict, proceed either way: whether the chain crosses the
    // gated state decides the next fix round. Turing: the proven cmp50hx
    // chain has NO scrubber step and the AD10x ucode EIO'd on TU106
    // (first fire 2026-10-27) - don't fire a foreign binary at it.
    if family_is_turing(assets.family) {
        if !crate::ultrafast() {
            info!("TX-{}: scrubber step skipped (not part of the proven Turing chain; BSI handoff state logged above)", assets.family);
        }
    } else if let Err(e) = crate::tx_fwsec::scrubber_if_needed(gpu) {
        info!(
            "TX: scrubber did not complete ({e:?}) - proceeding without it (community chain shape)"
        );
    }

    let boot_size = assets.gsp_boot.len() as u64;
    // layout_610.c in.image_size = the GSP ELF payload (the radix image,
    // 84 MB on AD10x), NOT the boot loader. Passing the boot size here
    // sized the gsp region for 36 KiB and wpr_meta_pack then (correctly)
    // refused: 84 MB > boot_offset - gsp_offset (EInval, 2026-10-26 log).
    let gsp_image_size = assets.gsp_image.len() as u64;
    let layout = crate::tx_fwsec::layout_from_registers(gpu, assets.family, gsp_image_size, boot_size)?;
    info!("TX: layout ok (frts={:#x})", layout.frts_offset);

    if family_is_turing(assets.family) {
        // Turing has no AD10x scrubber step in the proven chain (cmp50hx
        // runs FWSEC/booter without one), and the AD10x scrubber ucode is a
        // different binary that EIO'd on TU106 (first fire, 2026-10-27).
        // WPR2-up entry is the MAINLINE path there (POST or FLR reboot
        // provisions it): skip the fire instead of refusing.
        // Entry state is logged in full (matrix A4 gap 5): the ran/skipped
        // split and the cold/warm cycle are per-machine constants and every
        // failing-machine log needs this line for the cross-machine table.
        let wpr_hi = gpu.read32(regs::WPR2_HI)?;
        let wpr_lo = gpu.read32(regs::WPR2_LO)?;
        if wpr_hi >> 4 != 0 {
            info!(
                "TX-{}: entry WPR2 lo={wpr_lo:#x} hi={wpr_hi:#x} (already up, POST/FLR provisioned) - FWSEC fire SKIPPED (cmp50hx mainline path) [fwsec=skipped]", assets.family
            );
        } else {
            info!(
                "TX-{}: entry WPR2 lo={wpr_lo:#x} hi={wpr_hi:#x} (cold) - FWSEC will be fired by the loader [fwsec=ran]", assets.family
            );
            let bl = match &assets.bl {
                Some(b) => b,
                None => {
                    info!("TX: tu10x requires \\sec2_bl_tu10x.bin (generic falcon BL) for the WITH_LOADER FWSEC fire");
                    return Err(TxError::ENodev);
                }
            };
            if let Err(e) = crate::tx_fwsec::fwsec_ignite_tu10x(gpu, &layout, bl, false) {
                // FWSEC-FALLBACK (issues #89/#275): the WPR2-never residue
                // with the 0x3ff error cluster pins the "GSP Falcon FBIF ->
                // sysmem aperture does not deliver" class - BOTH staging
                // bands are dead there (#89: high 0x00a003ff, low
                // 0x009003ff), so no band retry can help; the field vehicle
                // is VRAM staging (BAR1 + TRANSCFG4 -> LOCAL_FB, v2.1.9;
                // #89 marker round green, #275 marker round green
                // 2026-11-21). One function-level FLR - nothing is unlocked
                // at the FWSEC stage, the selectors are still at factory,
                // so payload_mode=false on the flr mechanics - + the BME
                // re-arm (issue #156 rc2 field: flr_phase restores command
                // WITHOUT BME and the BL fetch needs bus master) + a single
                // VRAM-staged re-ignition. A retry that fails again takes
                // the canonical failure path: single shot, no loop.
                if crate::tx_fwsec::fwsec_aperture_dead_signature(gpu) {
                    info!(
                        "FWSEC-FALLBACK: WPR2-never + empty-window + EXCI 0x3ff signature = the FBIF->sysmem aperture class (issues #89/#275) - one VRAM-staged retry after a function-level FLR"
                    );
                    if let Err(e2) = crate::tx_booter::flr_phase(gpu, &assets.family, false) {
                        info!("FWSEC-FALLBACK: FLR failed ({e2:?}) - canonical failure path follows");
                        return Err(e2);
                    }
                    let cmd_pre = gpu.pci.config_read_u16(0x04);
                    gpu.pci.cfg_write_u16(0x04, cmd_pre | 0x0004);
                    let cmd_rb = gpu.pci.config_read_u16(0x04);
                    info!(
                        "FWSEC-FALLBACK: GPU BME re-armed (cmd={cmd_pre:#06x} -> {cmd_rb:#06x}) - the re-ignition's sysmem side needs bus master"
                    );
                    crate::tx_fwsec::fwsec_ignite_tu10x(gpu, &layout, bl, true)?;
                    info!("FWSEC-FALLBACK: VRAM-staged re-ignition verified - continuing the chain");
                } else {
                    return Err(e);
                }
            }
        }
    } else {
        crate::tx_fwsec::fwsec_ignite(gpu, &layout)?;
    }
    info!("TX: fwsec ok (WPR2 verified)");

    // \tx-fwsec-only.txt (issue #286 residue bracket, 2026-11-23): hand off
    // right after the FWSEC stage - no booter, no selectors, no canary, no
    // FLR (and the failure path below does not emergency-FLR either, so a
    // refusal leaves the state untouched). The residue bracket this closes:
    // everything up to and including FWSEC is stock firmware behavior; the
    // driver then re-runs its own FWSEC (it rebuilds WPR2 - measured on the
    // #286 bench) and inits. Driver accepts -> the SEC2/booter residue is
    // the trigger (and a payload-side SEC2 self-clean becomes the
    // deliverable fix); driver still refuses -> the GSP-FWSEC residue alone
    // is the trigger, and with the TU117 one-way gate that is a structural
    // dead end for in-OS recovery. Everything AFTER this line (booter DMA,
    // radix, WprMeta, fires, selectors) is what the driver would NOT have
    // seen on a stock boot - exactly the delta under test.
    if crate::config::fwsec_only() {
        info!("TX-FWSEC-ONLY: arm present - handing off after the FWSEC stage (no booter, no selectors, no canary, NO FLR anywhere including the failure path)");
        crate::tx_detach::restore_vga(gpu.pci, claim.initial_attrs);
        if let Some(handle) = pci_handle {
            if let Err(e) = crate::gop_native::recover(handle, gpu.pci, claim.initial_attrs) {
                info!("TX-FWSEC-ONLY: native-GOP recovery failed: {e} - console left to bootmgfw (a wrong reconnect is worse than none)");
            }
        } else {
            info!("TX-FWSEC-ONLY: raw target has no PciIo handle - native-GOP rebuild skipped (console lives on another GPU)");
        }
        clear_bme_for_handoff(gpu.pci, "TX-FWSEC-ONLY");
        crate::logging::unmute_console();
        info!("TX-FWSEC-ONLY: FINAL: FWSEC-stage handoff complete - the driver's own init is the experiment");
        return Ok(());
    }

    use crate::tx_booter as tb;

    // Boot descriptor + booter bundle validation (per-family pinned
    // geometry; family comes from the PCI device-id mapping in tx_phase).
    let boot_image_len = assets.gsp_boot.len() as u32;
    let desc = assets.boot_desc.as_ref().ok_or(TxError::EInval)?;
    let mut boot = tb::boot_desc_parse(desc, boot_image_len)?;
    if family_is_turing(assets.family) {
        // cmp50hx-proven BL topology (live-driver WPR meta dump 2026-08-21 +
        // their proven runs): first 0x6000 bytes of the GspRmBoot image with
        // code@0x1800 / data@0x800 / manifest@0x0. Our v4-desc 4KB image has
        // never been consumed by a booter - use the proven input set.
        if boot_image_len < 0x6000 {
            info!("TX: tu10x gsp_boot must be the 0x6000-byte proven GspRmBoot image");
            return Err(TxError::EInval);
        }
        boot.image_size = 0x6000;
        boot.code_offset = 0x1800;
        boot.data_offset = 0x800;
        boot.manifest_offset = 0x0;
        if !crate::ultrafast() {
            info!("TX: tu10x BL topology pinned: size 0x6000 code@0x1800 data@0x800 manifest@0x0");
        }
    }
    let (hdr, booter_image, booter_sigs) = tb::load_booter(&assets.booter, assets.family)?;
    if !crate::ultrafast() {
        info!("TX: booter bundle ok (image {} sigs {})", booter_image.len(), booter_sigs.len());
    }

    // DMA allocations: booter image, v67-or-stock signature, meta, stock, boot image.
    let payload_mode = assets.v67.is_some();
    let sig_size = if payload_mode { tb::V67_SIZE } else { assets.stock_sig.len() };
    let booter_len = booter_image.len();
    let mut booter_dma = gpu.pci.dma_alloc(booter_len).map_err(|_| TxError::ENodev)?;
    let mut sig_dma = gpu.pci.dma_alloc(sig_size.max(4096)).map_err(|_| TxError::ENodev)?;
    let mut meta_dma = gpu.pci.dma_alloc(tb::WPR_META_SIZE).map_err(|_| TxError::ENodev)?;
    let mut stock_dma = gpu.pci.dma_alloc(4096).map_err(|_| TxError::ENodev)?;
    let mut boot_dma = gpu.pci.dma_alloc(assets.gsp_boot.len()).map_err(|_| TxError::ENodev)?;

    unsafe {
        // The IMAGE always carries the STOCK signature: the BROM validates
        // the booter before it runs. Payload mode aims the WprMeta
        // signature DMA at the V67 blob instead - the booter's own
        // (unbounded) signature copy overflows its DMEM stack: that IS the
        // exploit (patching the image with V67 is impossible anyway -
        // 0xFA00 > any booter image, EInval).
        core::ptr::copy_nonoverlapping(booter_image.as_ptr(), booter_dma.host, booter_len);
        {
            // Turing FUSE registers are PLM-locked at PL0 (badf5040) - and
            // the Turing BOOT_DIRECT bundle carries exactly ONE signature
            // (SIG_PROD, 16B AES at patch_loc), so the per-fuse slot
            // selection is moot; index 0 is the only choice (the community
            // path patches the literal SIG_PROD bytes likewise). Fourth
            // TU106 fire failed exactly on this read (2026-10-27). Kernel
            // cross-check (2026-11-01): Turing's fuse register block carries NO
            // FPF_SEC2/FPF_GSP ucode-version registers at all and
            // kernel_sec2_tu102.c has no ksec2ReadUcodeFuseVersion - the
            // kernel never walks a fuse table for the Turing BOOT_DIRECT
            // booter, which is what those badf5040 reads were telling us.
            let fuse_ver = if hdr.num_sigs == 1 {
                0
            } else {
                let fuse_raw = gpu.read32(0x0082_4140 + (hdr.ucode_id - 1) * 4)?;
                crate::tx_fwsec::fuse_version(fuse_raw)
            };
            if !crate::ultrafast() {
                info!("TX: booter sig fuse_ver={fuse_ver} (payload_mode={payload_mode})");
            }
            let image = core::slice::from_raw_parts_mut(booter_dma.host, booter_len);
            tb::booter_patch_stock(image, &hdr, booter_sigs, fuse_ver)?;
        }
        match &assets.v67 {
            Some(v67) => core::ptr::copy_nonoverlapping(v67.as_ptr(), sig_dma.host, tb::V67_SIZE),
            None => core::ptr::copy_nonoverlapping(assets.stock_sig.as_ptr(), sig_dma.host, assets.stock_sig.len()),
        }
        core::ptr::copy_nonoverlapping(assets.stock_sig.as_ptr(), stock_dma.host, assets.stock_sig.len());
        core::ptr::copy_nonoverlapping(assets.gsp_boot.as_ptr(), boot_dma.host, assets.gsp_boot.len());
    }

    // Radix over the GSP-RM image (84 MiB) — one big contiguous DMA block.
    // mut: the STAGING-FALLBACK retry rebinds it to a LOW-band rebuild.
    let mut radix = tb::radix_build(gpu, &assets.gsp_image)?;

    // WprMeta publication (first signature call) then fire.
    {
        let meta = unsafe { core::slice::from_raw_parts_mut(meta_dma.host, tb::WPR_META_SIZE) };
        tb::wpr_meta_pack(meta, &layout, assets.family, 1 << 20,
                          sig_dma.dev, sig_size as u64, radix.level0,
                          assets.gsp_image.len() as u64, boot_dma.dev, &boot)?;
    }
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    if !crate::ultrafast() {
        info!("TX: WprMeta published (payload_mode={payload_mode})");
    }

    // Bus master on the bridges above the GPU, with the DMA path logged before
    // and after.
    // The guard lives in the CALLER's slot (see run_transaction's doc
    // comment): armed here, released on the clean success tail below, and on
    // any error return handed back to the caller - which releases it only
    // after its emergency FLR. Release is explicit (see BridgeMaster's doc
    // comment): nothing implicitly clears it on the way out any more, so
    // both exit paths restore instead of one abandoning the write.
    // (Unconditional since 2026-11-25 - the tx-no-bridge-master skip arm was
    // retired: BME on the DMA path is mandatory, and the before/after
    // DMA-PATH log lines already name any bridge that was missing it.)
    if !crate::ultrafast() {
        crate::pci::log_dma_path("before-bridge-bme", gpu.pci);
    }
    *bridge_slot = Some(crate::pci::BridgeMaster::enable(gpu.pci));
    if !crate::ultrafast() {
        crate::pci::log_dma_path("after-bridge-bme", gpu.pci);
    }

    // (The \tx-meta-in-vram.txt VRAM-staging axis was removed 2026-11-25:
    // #89 measured VRAM-resident meta reading back as garbage and exiting
    // 0x89 - the meta MUST stay in sysmem, the axis was falsified at the
    // hypothesis level. Everything the booter DMA-reads stays in the sysmem
    // stagings above.)

    // Portal placement needs the HOST pointer to the patched image.
    let booter_view = unsafe { core::slice::from_raw_parts(booter_dma.host, booter_len) };
    // Turing boots the booter DIRECT (BOOT_DIRECT, bBootFromHs=FALSE): the
    // whole image is port-loaded NS+SEC+DMEM with BOOTVEC=0; the GA10x/Ada
    // BootFromHs path loads only the secure segment through BROM params.
    if family_is_turing(assets.family) {
        // (The \tx-sec2-c-load.txt C-reference fire variant - no reset,
        // CTL-bit7, 3s quiet window, the #17/#62 matrix arm - was retired
        // 2026-11-25 with its marker; the field-proven default fire is the
        // only path.)
        if let Err(e) = tb::booter_fire_direct(gpu, &hdr, booter_view, meta_dma.dev) {
            // Constitution §9.5: never leave a V67-published meta page
            // behind. The fire's internal polls (HALT/PLM wait) unwind
            // THROUGH here on timeout - restore before propagating (the
            // booter_ok block below only covers non-propagating paths;
            // first observed on the AD107 dive40/457 shots 2026-11-30,
            // docs/evidence/ad107-28e0/dive-verdict-FIRSTHOP-DEAD.md).
            // Failure-path WITNESS dump (2026-12-02, round #5 lesson): the
            // success path reads 0x1480-0x148c only after a halt, but a
            // walk that completes its writes and then spins in the
            // completion cascade (the FF38 0x6521 SE/CSB shape - no mailbox
            // write, no halt) dies HERE, and the failure FLR wipes the
            // scratch. Read the multi-write witness registers BEFORE the
            // unwind: planted 0xC0DE00xx values = the walk reached that
            // slot (the A/V slot map), 0/badf = it never got there.
            let wit = [
                gpu.pci.bar_read_u32(gpu.bar, 0x0000_1480),
                gpu.pci.bar_read_u32(gpu.bar, 0x0000_1484),
                gpu.pci.bar_read_u32(gpu.bar, 0x0000_1488),
                gpu.pci.bar_read_u32(gpu.bar, 0x0000_148c),
            ];
            info!(
                "BOOTER-FAIL-WITNESS: 0x1480={:#010x} 0x1484={:#010x} 0x1488={:#010x} 0x148c={:#010x} (pre-FLR, pre-restore - the walk's slot map on the failure path)",
                wit[0], wit[1], wit[2], wit[3]
            );
            // ss-policy-target readback (issue #286). The six-write witness
            // above only covers the 0x1480-0x148c scratch slots; the ss gate
            // payload's own targets decide the one question the post-FLR
            // handoff CANNOT answer - "write 1 landed, then the terminal
            // stalled in the service release" (plm=0xffffffff here) vs "the
            // chain never fired write 1" (plm=0xffffff8f here). The emergency
            // FLR below wipes FEAT (AON-uncertain on TU11x) and the host-side
            // SS0/SS1 selector write only runs after a halt, so this pre-FLR,
            // pre-restore snapshot is the only window. Read-only; no behavior
            // change to the unwind itself.
            let ss_wit = [
                ("plm", 0x0040_9650u64),
                ("ss0", 0x0040_9664),
                ("ss1", 0x0040_966c),
                ("wpr2_hi", 0x001f_a828),
            ];
            let (plm_rb, ss0_rb, ss1_rb, wpr2hi_rb) = (
                gpu.pci.bar_read_u32(gpu.bar, ss_wit[0].1),
                gpu.pci.bar_read_u32(gpu.bar, ss_wit[1].1),
                gpu.pci.bar_read_u32(gpu.bar, ss_wit[2].1),
                gpu.pci.bar_read_u32(gpu.bar, ss_wit[3].1),
            );
            info!(
                "BOOTER-FAIL-WITNESS(ss): {}={:#010x} {}={:#010x} {}={:#010x} {}={:#010x} (pre-FLR - plm=0xffffffff => write 1 landed before the stall; plm=0xffffff8f => the chain never fired)",
                ss_wit[0].0, plm_rb, ss_wit[1].0, ss0_rb, ss_wit[2].0, ss1_rb, ss_wit[3].0, wpr2hi_rb
            );
            // CMP fuse-shadow error path: PLM gates stay open (keep-open
            // shape, no gate-close writes).
            let meta = unsafe { core::slice::from_raw_parts_mut(meta_dma.host, tb::WPR_META_SIZE) };
            tb::signature_restore(meta, stock_dma.dev, assets.stock_sig.len() as u64);
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            info!("TX: stock signature restored (booter-wait unwind)");
            // \tx-tolerate-spin.txt (issue #286 tail fix). The stock-completion
            // terminal performs the sel-3 service release BEFORE it wedges on a
            // starved read-type doorbell poll (sim --stall-reads-after: release
            // write at step ~1088, spin at read #5; silicon answers >=4 reads
            // per the park terminal, so the release lands first). If the pre-FLR
            // readback shows the payload's PLM write landed, tolerate the spin:
            // write the SS selectors under the now-open gate and hand off
            // WITHOUT the emergency FLR that would wipe the unlock + release.
            // Opt-in + gated; the wedged booter is left for the OS driver to
            // reset (it re-runs its own FWSEC, rebuilding WPR2).
            if plm_rb == 0xffff_ffff && probe_file("\\tx-tolerate-spin.txt") {
                let _ = tb::write_selector(gpu, "SS0", tb::TU10X_FEAT_SS0, tb::SS0_UNLOCK);
                let _ = tb::write_selector(gpu, "SS1", tb::TU10X_FEAT_SS1, tb::SS1_UNLOCK);
                info!("TX: booter spin TOLERATED (\\tx-tolerate-spin.txt + FEAT PLM open at the pre-FLR readback) - SS selectors written under the open gate; handing off WITHOUT the emergency FLR so the unlock + sel-3 release survive");
                return Err(TxError::ESpinTolerated);
            }
            return Err(e);
        }
    } else {
        // Canonical wait split (unlock_610.c falcon_hs): the GA102 V67's
        // tail is the fill self-loop - the booter never halts and writes no
        // marker, so payload mode there waits on the PLM flip (HALT during
        // the wait = failure). Ada payload halts with its marker (M4);
        // replay always halts. Issue #6: the GA106M run flipped the PLM but
        // died on this poll when it waited for HALT unconditionally.
        let wait = if let Some(mp) = assets.multipass_smoke {
            if let Err(e) = tb::clear_witness(gpu, regs::CANARY_A, "MULTIPASS-P1") {
                let meta =
                    unsafe { core::slice::from_raw_parts_mut(meta_dma.host, tb::WPR_META_SIZE) };
                tb::signature_restore(meta, stock_dma.dev, assets.stock_sig.len() as u64);
                core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                info!("TX: stock signature restored (multipass-P1 witness-clear unwind)");
                return Err(e);
            }
            if payload_mode && assets.family == "ga102" {
                tb::BooterWait::Witness {
                    addr: regs::CANARY_A,
                    want: mp.marker_a,
                }
            } else {
                tb::BooterWait::Halt
            }
        } else if payload_mode && assets.family == "ga102" {
            tb::BooterWait::PlmFlip
        } else {
            tb::BooterWait::Halt
        };
        if let Err(e) = tb::booter_fire(gpu, &hdr, booter_view, meta_dma.dev, wait) {
            if assets.multipass_smoke.is_some() {
                let w0 = gpu.pci.bar_read_u32(gpu.bar, regs::CANARY_A as u64);
                let w1 = gpu.pci.bar_read_u32(gpu.bar, (regs::CANARY_A + 4) as u64);
                let w2 = gpu.pci.bar_read_u32(gpu.bar, (regs::CANARY_A + 8) as u64);
                let w3 = gpu.pci.bar_read_u32(gpu.bar, (regs::CANARY_A + 12) as u64);
                info!(
                    "MULTIPASS-P1: BOOTER-FAIL-WITNESS 0x1480={w0:#010x} 0x1484={w1:#010x} 0x1488={w2:#010x} 0x148c={w3:#010x}"
                );
            }
            // Constitution §9.5 on the propagated-timeout path (see the
            // turing branch above for the full note).
            let meta = unsafe { core::slice::from_raw_parts_mut(meta_dma.host, tb::WPR_META_SIZE) };
            tb::signature_restore(meta, stock_dma.dev, assets.stock_sig.len() as u64);
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            info!("TX: stock signature restored (booter-wait unwind)");
            return Err(e);
        }
    }
    info!("TX: booter fired");

    let meta_view = unsafe { core::slice::from_raw_parts(meta_dma.host, tb::WPR_META_SIZE) };
    let mut booter_ok = if family_is_turing(assets.family) {
        tb::verify_execution_tu10x(gpu, &assets.family, payload_mode, meta_view).is_ok()
    } else {
        tb::verify_execution(gpu, assets.family, payload_mode, meta_view).is_ok()
    };

    if booter_ok {
        if let Some(mp) = assets.multipass_smoke {
            let wit_p1 = gpu.pci.bar_read_u32(gpu.bar, regs::CANARY_A as u64);
            if wit_p1 != mp.marker_a {
                info!(
                    "MULTIPASS-P1: witness readback mismatch (0x1480={wit_p1:#010x} want {:#010x}) - aborting without retry",
                    mp.marker_a
                );
                booter_ok = false;
            } else {
                info!(
                    "MULTIPASS-P1: VERIFIED (0x1480={wit_p1:#010x} matched marker_a)"
                );
            }
        }
    }

    // STAGING-FALLBACK (issues #74/#156/#191): a Turing payload run that dies
    // on SEC2 mailbox0 == 0x89 while the HOST view of the published meta page
    // still carries the intact magic has exactly one meaning on the GA
    // plaintext code table (0x2784 = second magic compare failed): our write
    // landed in DRAM and SEC2's >=4GiB DMA read of it did not deliver - the
    // unreachable-high staging band.
    //
    // Retry vehicle (1e93 field falsification, 2026-11-09, issues #156): the
    // original vehicle - same-run LOW re-stage + a plain re-fire through
    // booter_fire_direct's engine reset - is DEAD on the machines this gate
    // exists for. After one completed booter run (halt + sanitize) the engine
    // reset no longer hands the FBIF write surface back: falcon_dma_unblock
    // writes TRANSCFG0=0x115/DMACTL=0x0 and reads back 0x114/0x80 -
    // deterministic EIO at the unblock, before the portal reload is reached
    // (the reporter's three-row FBIF table). The retry is therefore a
    // FUNCTION-LEVEL FLR (cold engine, cold FBIF) + a full FWSEC
    // re-ignition (the FLR wipes WPR2) + the LOW-band re-stage + the fire.
    // Nothing is unlocked at this point - the PLM never opened and zero
    // payload writes happened - so the FLR has no state to destroy (the
    // Turing FEAT PLM sits at factory and FLR resets it to the same).
    // payload_mode=false on the flr mechanics: the selectors are still at
    // factory and flr_phase's payload verdicts (SS==unlock) must not fire.
    // Everything the booter DMA-reads moves (meta, signature, radix+RM
    // image, boot image); the booter IMAGE is portal-copied and stays. The
    // mirror class never enters here: the sub-4GB read lock fails a
    // different status (0x91, issues #16/#57) or succeeds outright, and a
    // corrupt host page is a buffer-side bug no retry can fix.
    if !booter_ok && !force_continue
        && family_is_turing(assets.family) && payload_mode
    {
        if crate::pci::high_staging() {
            let mbox0 = gpu.pci.bar_read_u32(gpu.bar, (crate::tx::eng::SEC2 + 0x40) as u64);
            let magic_ok = u64::from_le_bytes(meta_view[0..8].try_into().expect("meta is 256B"))
                == tb::WPR_META_MAGIC;
            if mbox0 == 0x89 && magic_ok {
                info!("STAGING-FALLBACK: booter 0x89 with host meta magic intact = the >=4GiB staging read did not deliver (issues #74/#156/#191 class) - one retry after a function-level FLR + FWSEC re-ignition, LOW band");
                crate::pci::set_high_staging(false);
                // FLR first: the whole function back to power-on defaults -
                // that includes the FBIF domain the first run left write-dead.
                if let Err(e) = tb::flr_phase(gpu, &assets.family, false) {
                    info!("STAGING-FALLBACK: FLR failed ({e:?}) - canonical failure path follows");
                    return Err(TxError::EIO);
                }
                info!("STAGING-FALLBACK: FLR done (cold engine, WPR2 wiped) - FWSEC re-ignition follows");
                // Re-arm the GPU's bus-master bit before the re-ignition
                // (1e93 rc2 field, issue #156): flr_phase restores command
                // WITHOUT BME by design - correct for the main chain's
                // handoff, fatal for a retry, because the FWSEC BL fetches
                // its staged image through sysmem DMA. First fire works
                // (claim set cmd=0x0007), retry wedges: core launches
                // (CPUCTL leaves HALTED, reads 0x0) but the DMA fetch never
                // completes - no EXCI, no mailbox, WPR2 never up.
                let cmd_pre = gpu.pci.config_read_u16(0x04);
                gpu.pci.cfg_write_u16(0x04, cmd_pre | 0x0004);
                let cmd_rb = gpu.pci.config_read_u16(0x04);
                info!(
                    "STAGING-FALLBACK: GPU BME re-armed (cmd={cmd_pre:#06x} -> {cmd_rb:#06x}) - the FWSEC BL sysmem DMA fetch needs bus master"
                );
                if cmd_rb & 0x0004 == 0 {
                    info!("STAGING-FALLBACK: BME did not stick - the re-ignition below will wedge at the BL DMA fetch");
                }
                // The FLR tore WPR2 down; the booter stage needs it back.
                let bl = match assets.bl.as_ref() {
                    Some(b) => b,
                    None => {
                        info!("STAGING-FALLBACK: \\sec2_bl_tu10x.bin unavailable - cannot re-ignite FWSEC");
                        return Err(TxError::ENodev);
                    }
                };
                if let Err(e) = crate::tx_fwsec::fwsec_ignite_tu10x(gpu, &layout, bl, false) {
                    info!("STAGING-FALLBACK: FWSEC re-ignition failed ({e:?}) - canonical failure path follows");
                    return Err(TxError::EIO);
                }
                info!("STAGING-FALLBACK: FWSEC re-ignited, WPR2 re-verified - re-staging in the LOW band");
                let sig2 = gpu.pci.dma_alloc(sig_size.max(4096));
                let meta2 = gpu.pci.dma_alloc(tb::WPR_META_SIZE);
                let boot2 = gpu.pci.dma_alloc(assets.gsp_boot.len());
                let radix2 = tb::radix_build(gpu, &assets.gsp_image);
                match (sig2, meta2, boot2, radix2) {
                    (Ok(mut sig2), Ok(mut meta2), Ok(mut boot2), Ok(mut radix2)) => {
                        unsafe {
                            match &assets.v67 {
                                Some(v67) => core::ptr::copy_nonoverlapping(
                                    v67.as_ptr(), sig2.host, tb::V67_SIZE),
                                None => core::ptr::copy_nonoverlapping(
                                    assets.stock_sig.as_ptr(), sig2.host, assets.stock_sig.len()),
                            }
                            core::ptr::copy_nonoverlapping(
                                assets.gsp_boot.as_ptr(), boot2.host, assets.gsp_boot.len());
                        }
                        let packed = unsafe {
                            let m = core::slice::from_raw_parts_mut(meta2.host, tb::WPR_META_SIZE);
                            tb::wpr_meta_pack(m, &layout, assets.family, 1 << 20,
                                sig2.dev, sig_size as u64, radix2.level0,
                                assets.gsp_image.len() as u64, boot2.dev, &boot).is_ok()
                        };
                        if packed {
                            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                            let fired = tb::booter_fire_direct(gpu, &hdr, booter_view, meta2.dev);
                            match fired {
                                Ok(()) => {
                                    let mv2 = unsafe {
                                        core::slice::from_raw_parts(meta2.host, tb::WPR_META_SIZE)
                                    };
                                    booter_ok =
                                        tb::verify_execution_tu10x(gpu, &assets.family, payload_mode, mv2).is_ok();
                                    if booter_ok {
                                        info!("STAGING-FALLBACK: LOW-band retry verified - staging rebound to the LOW buffers (staging=low(fallback))");
                                        // Hygiene (#146 class): the dead high-band
                                        // staging does not ride through the handoff.
                                        let _ = sig_dma.release(gpu.pci);
                                        let _ = meta_dma.release(gpu.pci);
                                        let _ = boot_dma.release(gpu.pci);
                                        let _ = radix.dma.release(gpu.pci);
                                        sig_dma = sig2;
                                        meta_dma = meta2;
                                        boot_dma = boot2;
                                        radix = radix2;
                                    } else {
                                        info!("STAGING-FALLBACK: LOW-band retry failed as well - a band alone is not the whole story; canonical failure path follows (VT-d ON blocks both bands - check BIOS; also the DMA-PATH BME lines)");
                                        unsafe {
                                            let m = core::slice::from_raw_parts_mut(
                                                meta2.host, tb::WPR_META_SIZE);
                                            tb::signature_restore(
                                                m, stock_dma.dev, assets.stock_sig.len() as u64);
                                        }
                                        let _ = sig2.release(gpu.pci);
                                        let _ = meta2.release(gpu.pci);
                                        let _ = boot2.release(gpu.pci);
                                        let _ = radix2.dma.release(gpu.pci);
                                    }
                                }
                                Err(e) => {
                                    info!("STAGING-FALLBACK: retry fire failed ({e:?}) - canonical failure path follows");
                                    let _ = sig2.release(gpu.pci);
                                    let _ = meta2.release(gpu.pci);
                                    let _ = boot2.release(gpu.pci);
                                    let _ = radix2.dma.release(gpu.pci);
                                }
                            }
                        } else {
                            info!("STAGING-FALLBACK: meta repack failed on the LOW buffers - canonical failure path follows");
                            let _ = sig2.release(gpu.pci);
                            let _ = meta2.release(gpu.pci);
                            let _ = boot2.release(gpu.pci);
                            let _ = radix2.dma.release(gpu.pci);
                        }
                    }
                    (s, m, b, r) => {
                        // Partial allocation failure: release whatever landed,
                        // never abort the unwind on the fallback's own budget.
                        info!("STAGING-FALLBACK: LOW-band realloc incomplete (sig={:?} meta={:?} boot={:?} radix={:?}) - canonical failure path follows",
                            s.as_ref().err(), m.as_ref().err(), b.as_ref().err(), r.as_ref().err());
                        if let Ok(mut x) = s { let _ = x.release(gpu.pci); }
                        if let Ok(mut x) = m { let _ = x.release(gpu.pci); }
                        if let Ok(mut x) = b { let _ = x.release(gpu.pci); }
                        if let Ok(mut x) = r { let _ = x.dma.release(gpu.pci); }
                    }
                }
            } else {
                info!("STAGING-FALLBACK: not attempted - the signature does not match the band class (mbox0={mbox0:#x}, meta magic {})",
                    if magic_ok { "intact" } else { "CORRUPT (buffer-side)" });
            }
        } else {
            info!("STAGING-FALLBACK: not attempted - staging already in the LOW band (non-Turing gate)");
        }
    }

    if !booter_ok && !force_continue {
        // Canonical failure-path invariant (unlock_610.c restores the stock
        // signature before the unwind; -EPROTO otherwise): never leave a
        // V67-published meta page behind. Host-memory hygiene - the FLR in
        // the main.rs unwind kills the only consumer - but keep the shape.
        let meta = unsafe { core::slice::from_raw_parts_mut(meta_dma.host, tb::WPR_META_SIZE) };
        tb::signature_restore(meta, stock_dma.dev, assets.stock_sig.len() as u64);
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        info!("TX: stock signature restored (failure-path unwind)");
        return Err(TxError::EIO);
    }
    if booter_ok {
        info!("TX: execution verified");
    } else {
        // CMP fuse-shadow error path: PLM gates stay open (keep-open shape).
        // FORCE-CONTINUE theory of the experiment: the payload ROP sits
        // strictly downstream of wpr_desc_validate (validate meta -> THEN
        // signature DMA -> stack smash -> four writes), so a 0x89 means the
        // V67 blob was never DMA'd and no unlock is reachable on this run.
        // What continues is pure observation: two selector writes under a
        // locked PLM, expected to be silently dropped (readback = fuse
        // values), then the same FLR + handoff unwind as a plain failure.
        info!("TX: FORCE-CONTINUE: booter failed but the marker file demands the unwind - selector probe under locked PLM follows (expected readback: fuse values unchanged; the payload ROP never ran)");
    }

    let mut quadro_applied = false;
    let mut ecc_applied = false;
    let mut msix_applied = false;
    let mut rebar_cap_applied = false;
    let mut sriov_applied = false;
    let mut turing_gpc_flr_done = false;
    let mut tpc_edit_report: Option<crate::cmp_fuse_core::TpcEditReport> = None;
    if payload_mode {
        if booter_ok {
            if tu11x_standard {
                // TU11x standard flow (GTX 16 series / CMP 30HX): downstream
                // cmp30hx-unlocker order - restore the stock signature first,
                // then run the volatile fuse-shadow host stage (fuse row
                // re-sense, EN_SW_OVERRIDE, restore/clear shadows, XVE/XP
                // Gen3 policy + TLS; all four PLM gates stay OPEN, project
                // keep-open shape). No FEAT/SS selector writes, no FEAT
                // sweep, no relock.
                info!("TX-TU11X: selector/Quadro/FEAT stages skipped (standard four-gate fuse-shadow flow; FEAT block is not the carrier)");
                if tx_quadro {
                    info!(
                        "TX-TU11X: default-on Quadro override skipped - FEAT gate is not opened by the standard TU11X flow (no fuse-shadow-row equivalent)"
                    );
                }
                let meta = unsafe {
                    core::slice::from_raw_parts_mut(meta_dma.host, tb::WPR_META_SIZE)
                };
                tb::signature_restore(meta, stock_dma.dev, assets.stock_sig.len() as u64);
                core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                info!("TX: stock signature restored (TU11X-GEN3)");
                if let Err(e) = crate::tu11x_fuse_host::run(gpu) {
                    info!(
                        "TU11X-GEN3: host fuse-shadow stage failed ({e:?}) - canonical failure unwind follows (no same-session retry)"
                    );
                    return Err(e);
                }
                info!("TU11X-GEN3: host fuse-shadow stage verified; four PLM gates left OPEN (keep-open shape)");
                // TPC unlock / lock-back follows the 20-series standard
                // `run_tpc_edit` stage (same parser, same volatile shadow
                // semantics, same re-sense). The TU11x four-gate payload
                // keeps DEBUGCTRL_PLM + FLOORSWEEP_PLM open, which is all the
                // Turing TPC stage consumes; FEAT_PLM is not required.
                if let Some(options) = tpc_edit {
                    info!("TU11X-GEN3: running TPC-EDIT stage (20-series standard TPC unlock/lock-back on the volatile fuse shadows)");
                    let report = crate::cmp_fuse_host::run_tpc_edit(gpu, options);
                    match report.result {
                        Ok(()) => {
                            tpc_edit_report = Some(report);
                            info!("TU11X-GEN3: TPC-EDIT stage verified (target TPC shadows active; four PLM gates stay open)");
                        }
                        Err(error) => {
                            if crate::cmp_fuse_core::tpc_edit_failure_is_isolated(&report) {
                                info!("TU11X-GEN3: TPC-EDIT FAILED {error:?} - pre-edit TPC state verified; skipping TPC stage, base unlock continues");
                                tpc_edit = None;
                            } else {
                                info!("TU11X-GEN3: TPC-EDIT FAILED {error:?} - rollback/EN_SW state not verified; aborting transaction");
                                return Err(TxError::ETpcEdit);
                            }
                        }
                    }
                }
            } else {
            // Isolation experiment (\tu10x-no-ss.txt): PLM open ONLY, no SS
            // writes - separates "PLM open" from "the 0x88888888/0x8 values"
            // as the Code-43 variable. Turing SS0/SS1 live at 0x409664/6c,
            // NOT the GA10x/Ada 0x82381c/820 (cmp50hx lines 294-296).
            let no_ss = family_is_turing(assets.family)
                && crate::tx::probe_file("\\tu10x-no-ss.txt");
            let (ss0_at, ss1_at) = if family_is_turing(assets.family) {
                (tb::TU10X_FEAT_SS0, tb::TU10X_FEAT_SS1)
            } else {
                (0x0082_381c, 0x0082_3820)
            };
            if no_ss {
                info!("SELECTOR RESULT: SS writes SKIPPED (tu10x-no-ss isolation marker) - PLM open only");
            }
            if !no_ss {
                let selectors = tb::write_selector(gpu, "SS0", ss0_at, tb::SS0_UNLOCK)
                    .and_then(|_| tb::write_selector(gpu, "SS1", ss1_at, tb::SS1_UNLOCK));
                if let Err(e) = selectors {
                    // CMP fuse-shadow error path: PLM gates stay open;
                    // restore the stock signature slot before the canonical
                    // failure unwind when the stage is armed.
                    if assets.cmp_fuse.is_some()
                        || assets.tpc_probe.is_some()
                        || tpc_edit.is_some()
                        || assets.wdata_probe
                    {
                        let meta = unsafe {
                            core::slice::from_raw_parts_mut(meta_dma.host, tb::WPR_META_SIZE)
                        };
                        tb::signature_restore(meta, stock_dma.dev, assets.stock_sig.len() as u64);
                        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                        info!("TX: stock signature restored (FUSE-STAGE selector-fail unwind)");
                    }
                    return Err(e);
                }
                info!("SELECTOR RESULT: SS0={:#x} SS1={:#x}", tb::SS0_UNLOCK, tb::SS1_UNLOCK);

                // Default-on Quadro hardware-graphics override behind the exact
                // same open FEAT gate: Ampere/Ada 0x823808 / readout 0x823814,
                // Turing 0x409654 / readout 0x409660 (same field layout; the
                // existing Turing SS block already opens 0x409650 and keeps
                // it open). `quadro = false` / \tx-no-quadro.txt opts out.
                // Pre-checks the family's master disable fuse, writes and
                // verifies the override latch and masked readout, and restores
                // the prior value + stock signature on mismatch.
                if tx_quadro {
                    match apply_quadro_override(gpu, family_is_turing(assets.family)) {
                        Ok(true) => quadro_applied = true,
                        Ok(false) => {}
                        Err(e) => {
                            let meta = unsafe {
                                core::slice::from_raw_parts_mut(meta_dma.host, tb::WPR_META_SIZE)
                            };
                            tb::signature_restore(meta, stock_dma.dev, assets.stock_sig.len() as u64);
                            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                            info!("TX: stock signature restored (QUADRO-fail unwind)");
                            return Err(e);
                        }
                    }
                }
            }
            // Turing: with the payload's PLM open, sweep the real FEAT block
            // - the factory clamp state (open question #10) is readable here
            // for the first time, BEFORE the FLR wipes the override inputs.
            // The four decisive values (PLM/SS0/SS1/READOUT) reappear in
            // HANDOFF-OUT either way, so ultrafast skips the per-dword flood.
            if family_is_turing(assets.family) {
                if crate::ultrafast() {
                    info!("TU10X FEAT sweep: ultrafast - skipped (quadruple still in HANDOFF-OUT)");
                } else {
                    for off in (0x0040_9600..0x0040_9700).step_by(4) {
                        let v = gpu.pci.bar_read_u32(gpu.bar, off as u64);
                        if v != 0 {
                            info!("TU10X FEAT sweep 0x{off:06x} = {v:#010x}");
                        }
                    }
                }
            }
            // CMP 40HX volatile fuse-shadow host phase (armed only): after
            // Booter/selector verification, before signature restore /
            // relock / handoff. The six-write payload leaves FEAT_PLM and the
            // three Gen3 gates open (0xffffffff); this project keeps all PLM
            // gates open at handoff (2026-11-08 keep-open bench; #99 showed
            // the old FEAT relock induced a driver-init PF FLR). The host
            // phase's native FULL check expects the open FEAT read-back and
            // performs no gate-close writes; failure restores the stock
            // signature and returns ECmpFuse for the canonical failure unwind.
            if let Some(options) = assets.cmp_fuse {
                if let Err(e) = crate::cmp_fuse_host::run(gpu, options) {
                    let meta = unsafe {
                        core::slice::from_raw_parts_mut(meta_dma.host, tb::WPR_META_SIZE)
                    };
                    tb::signature_restore(meta, stock_dma.dev, assets.stock_sig.len() as u64);
                    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                    info!("TX: stock signature restored (CMP-FUSE failure unwind)");
                    return Err(e);
                }
            }
            // Local TU106 1f07 reverse TPC probe (armed only): same phase
            // placement as the CMP stage. All 8 PLM gates stay open; failure
            // restores the target shadow + EN_SW_OVERRIDE inside the stage,
            // restores the stock signature here, then takes the canonical
            // failure unwind (no same-session retry).
            if let Some(options) = assets.tpc_probe {
                if let Err(e) = crate::cmp_fuse_host::run_tpc_probe(gpu, options) {
                    let meta = unsafe {
                        core::slice::from_raw_parts_mut(meta_dma.host, tb::WPR_META_SIZE)
                    };
                    tb::signature_restore(meta, stock_dma.dev, assets.stock_sig.len() as u64);
                    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                    info!("TX: stock signature restored (TPC-PROBE failure unwind)");
                    return Err(e);
                }
            }
            // TPC unlock / lock-back stage (armed only): same phase placement
            // as the probe/CMP stages. No PCI ID gate; required PLM gates stay
            // open. The core restores the target shadows + EN_SW state on
            // failure. If that rollback is verified intact
            // (tpc_edit_failure_is_isolated), skip only the optional TPC stage
            // and continue the base SS/Quadro unlock; an unverified rollback
            // stays fatal and takes the canonical failure unwind.
            if let Some(options) = tpc_edit {
                let report = crate::cmp_fuse_host::run_tpc_edit(gpu, options);
                match report.result {
                    Ok(()) => {
                        tpc_edit_report = Some(report);
                    }
                    Err(error) => {
                        if crate::cmp_fuse_core::tpc_edit_failure_is_isolated(&report) {
                            info!("TPC-EDIT: FAILED {error:?} - pre-edit TPC state verified; skipping TPC stage, base unlock continues");
                            tpc_edit = None;
                        } else {
                            let meta = unsafe {
                                core::slice::from_raw_parts_mut(meta_dma.host, tb::WPR_META_SIZE)
                            };
                            tb::signature_restore(meta, stock_dma.dev, assets.stock_sig.len() as u64);
                            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                            info!("TX: stock signature restored (TPC-EDIT fatal unwind)");
                            info!("TPC-EDIT: FAILED {error:?} - rollback/EN_SW state not verified; aborting transaction");
                            return Err(TxError::ETpcEdit);
                        }
                    }
                }
            }
            // Digital-only fuse write-gate probe (armed only): re-sense,
            // write 0 to OPT_SECURE_FUSE_WDATA_WR_SECURE, read back, restore.
            // Never writes FUSE_WDATA or issues CMD_WRITE.
            if assets.wdata_probe {
                if let Err(e) = crate::cmp_fuse_host::run_wdata_probe(gpu) {
                    let meta = unsafe {
                        core::slice::from_raw_parts_mut(meta_dma.host, tb::WPR_META_SIZE)
                    };
                    tb::signature_restore(meta, stock_dma.dev, assets.stock_sig.len() as u64);
                    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                    info!("TX: stock signature restored (WDATA-PROBE failure unwind)");
                    return Err(e);
                }
            }
            // Stock signature restore BEFORE FLR.
            let meta = unsafe { core::slice::from_raw_parts_mut(meta_dma.host, tb::WPR_META_SIZE) };
            {
                tb::signature_restore(meta, stock_dma.dev, assets.stock_sig.len() as u64);
                core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                info!("TX: stock signature restored");
                // Bounded 2-pass GA10x/Ada smoke test (multipass_smoke):
                // Pass 1 is verified and its stock signature restored;
                // run Pass 2 (inter-pass FLR + FWSEC re-ignite + fresh
                // booter with a distinct witness marker) before the
                // final FLR / handoff. Turing is excluded.
                if let Some(mp) = assets.multipass_smoke {
                    if !family_is_turing(assets.family) {
                        run_ga10x_multipass_smoke(
                            gpu,
                            assets,
                            &layout,
                            &hdr,
                            booter_view,
                            &boot,
                            &claim.baseline,
                            sig_size,
                            stock_dma.dev,
                            mp,
                            quadro_applied,
                        )?;
                    }
                }
                if assets.multipass_smoke.is_some() && probe_file("\\tx-no-flr.txt") {
                    info!("MULTIPASS: \\tx-no-flr.txt present - ignored for bounded 2-pass smoke; final FLR + native-GOP rebuild + handoff still run");
                }
                // Issue #415 whole-GPC two-pass path: the fuse-shadow edit
                // cleared the GPC/PES/TPC latches, but in-place GR/RING
                // topology writes do not land. Issue one PCIe FLR (EN_SW +
                // shadows survive, DevInit re-latches the topology), verify
                // the expected active-GPC count, then run Pass 2 because the
                // FLR wipes Turing FEAT_PLM/SS0/SS1. Any miss rolls back to
                // the pre-edit shadows + corrective FLR before returning Err.
                if let Some(report) = tpc_edit_report.as_ref() {
                    if report.topology_refresh_pending {
                        let tpc_layout = crate::cmp_fuse_core::tpc_die_layout(gpu.read32_raw(0))
                            .ok_or(TxError::ETpcEdit)?;
                        let applied = run_tu10x_gpc_two_pass(
                            gpu,
                            assets,
                            &layout,
                            tpc_layout,
                            &hdr,
                            booter_view,
                            &boot,
                            report,
                            &claim.baseline,
                            sig_size,
                            stock_dma.dev,
                            tx_quadro,
                            tu11x_rebar,
                        )?;
                        quadro_applied = applied;
                        turing_gpc_flr_done = true;
                    } else if report.requested_gpc_unlock.iter().any(|&v| v) {
                        info!("GPC-EDIT: topology already followed in-place (ring_ran={}) - standard Turing no-FLR path unchanged", report.ring_ran);
                    }
                }
    // Legacy FEAT relock, Turing arm, now marker-gated (\tx-relock.txt) -
    // the default since the 2026-11-08 keep-open bench is to hand the gate
    // OPEN (see the gate note at the top of this function). The
    // fires-13/14 history: Run A/B read the open gate as the Code-43
    // variable on the then-default non-GSP driver stack; the 2026-11-08
    // bench did not reproduce it end-to-end on the GSP-mode stack, so the
    // closing write ships only behind the marker. Turing FEAT lives at
    // 0x4096xx (cmp50hx lines 294-296). The GA10x/Ada arm of the marker
    // fires post-FLR instead (see the FLR else-branch below) - never
    // benched either way, so its readback line is the record.
    // CMP armed keeps FEAT_PLM open end-to-end (same keep-open default), so
    // the legacy relock marker is intentionally ignored on that path.
    if booter_ok
        && tx_relock
        && family_is_turing(assets.family)
        && assets.cmp_fuse.is_none()
        && assets.tpc_probe.is_none()
        && tpc_edit.is_none()
    {
        gpu.pci.bar_write_u32(0, 0x0040_9650 as u64, 0xffff_ff8f);
        let plm_rb = gpu.pci.bar_read_u32(0, 0x0040_9650 as u64);
        let ss0_rb = gpu.pci.bar_read_u32(0, 0x0040_9664 as u64);
        let ss1_rb = gpu.pci.bar_read_u32(0, 0x0040_966c as u64);
        // Once the payload opened the block, bits 5:6 resist host clears:
        // 0xffffffef is the proven relock end state there (TU106 and TU104
        // identical); a full 0xffffff8f readback would be the surprise
        // (and has been seen on a TU102 22G, SS still unlocked).
        let plm_note = match plm_rb {
            0xffff_ffef => "known-good (bits 5:6 sticky-open)",
            0xffff_ff8f => "fully closed",
            _ => "UNEXPECTED",
        };
        info!(
            "FEAT PLM relock [tu10x]: plm={plm_rb:#010x} {plm_note} SS0={ss0_rb:#010x} SS1={ss1_rb:#010x} unlock_persist={}",
            ss0_rb == 0x8888_8888 && ss1_rb == 0x8
        );
    }
            }
            }
        } else {
            // Probe: the same two writes, but a readback mismatch is the
            // EXPECTED verdict under a locked PLM and must not abort the
            // unwind. No signature restore - the booter never consumed the
            // meta page.
            let (ss0_at, ss1_at) = if family_is_turing(assets.family) {
                (tb::TU10X_FEAT_SS0, tb::TU10X_FEAT_SS1)
            } else {
                (0x0082_381c, 0x0082_3820)
            };
            let _ = tb::write_selector(gpu, "SS0", ss0_at, tb::SS0_UNLOCK);
            let _ = tb::write_selector(gpu, "SS1", ss1_at, tb::SS1_UNLOCK);
            info!("FORCE-SELECTOR probe done (the selector read lines above carry the verdict)");
        }
    }

    if family_is_turing(assets.family) && !tu11x_standard && turing_gpc_flr_done {
        // The two-pass whole-GPC path already ran the post-edit FLR and
        // verified the topology + Pass 2 FEAT selectors. Do NOT fall into
        // the no-FLR or force-FLR branches (a second reset would wipe the
        // Pass 2 FEAT_PLM/SS0/SS1 again).
        info!("TX-tu10x: two-pass whole-GPC FLR already completed - skipping the no-FLR/force-FLR branches (Pass 2 restored FEAT_PLM/SS0/SS1)");
        if quadro_applied {
            let q_ovr = gpu.pci.bar_read_u32(gpu.bar, tb::TU10X_FEAT_QUADRO as u64);
            let q_ro0 = gpu.pci.bar_read_u32(gpu.bar, tb::TU10X_FEAT_READOUT_0 as u64);
            info!("NO-FLR: QUADRO={q_ovr:#010x} READOUT_0={q_ro0:#010x} (pre-handoff, Turing FEAT block 0x409654/0x409660; re-applied after Pass 2)");
            if q_ovr != tb::QUADRO_UNLOCK
                || (q_ro0 & tb::QUADRO_READOUT_MASK) != tb::QUADRO_READOUT_UNLOCK
            {
                info!(
                    "NO-FLR: QUADRO FAILED pre-handoff readback (ovr={q_ovr:#010x} want {:#010x}, readout0={q_ro0:#010x} masked {:#010x} want {:#010x})",
                    tb::QUADRO_UNLOCK,
                    q_ro0 & tb::QUADRO_READOUT_MASK,
                    tb::QUADRO_READOUT_UNLOCK
                );
                return Err(TxError::EIO);
            }
        }
    } else if family_is_turing(assets.family) && !tu11x_standard && !crate::tx::probe_file("\\tx-force-flr.txt") {
        // NO FLR on Turing: the FEAT PLM does NOT survive FLR there (13th
        // fire 2026-10-27: post-FLR plm relocked to 0xffffff8f, unlike Ada
        // where the AON island holds the unlock across FLR). The booter's
        // own sanitize (0xdead5ec2) is the cleanup - exactly the cmp50hx
        // chain shape, which hands the pre-OS state to the OS with zero
        // Xid and no reset.
        info!("TX-tu10x: FLR skipped (Turing FEAT PLM does not survive FLR - the unlock ships as-is; booter sanitize was the cleanup)");
        if quadro_applied {
            // No post-FLR survival assertion on Turing (the FEAT block is
            // wiped/relocked by FLR); read the override and readout back
            // here immediately before handoff instead.
            let q_ovr = gpu.pci.bar_read_u32(gpu.bar, tb::TU10X_FEAT_QUADRO as u64);
            let q_ro0 = gpu.pci.bar_read_u32(gpu.bar, tb::TU10X_FEAT_READOUT_0 as u64);
            info!("NO-FLR: QUADRO={q_ovr:#010x} READOUT_0={q_ro0:#010x} (pre-handoff, Turing FEAT block 0x409654/0x409660)");
            if q_ovr != tb::QUADRO_UNLOCK
                || (q_ro0 & tb::QUADRO_READOUT_MASK) != tb::QUADRO_READOUT_UNLOCK
            {
                info!(
                    "NO-FLR: QUADRO FAILED pre-handoff readback (ovr={q_ovr:#010x} want {:#010x}, readout0={q_ro0:#010x} masked {:#010x} want {:#010x})",
                    tb::QUADRO_UNLOCK,
                    q_ro0 & tb::QUADRO_READOUT_MASK,
                    tb::QUADRO_READOUT_UNLOCK
                );
                return Err(TxError::EIO);
            }
        }
    } else if family_is_turing(assets.family) && !tu11x_standard {
        // \tx-force-flr.txt: force-FLR control arm (#286 TU116 bench).
        // DXGKRNL 457/549 on both park and completion no-FLR handoffs matches
        // the GA10x B7 no-FLR shape. Tests whether the driver accepts the
        // clean post-FLR state even with the unlock lost. payload_mode=false
        // skips the AON-survival assertion - the readback is the record.
        info!("TX-tu10x: \\tx-force-flr.txt - FORCE FLR on Turing (control arm: unlock survival NOT asserted; driver acceptance is the verdict)");
        tb::flr_phase(gpu, assets.family, false)?;
        let plm_rb = gpu.pci.bar_read_u32(gpu.bar, tb::TU10X_FEAT_PLM as u64);
        let ss0_rb = gpu.pci.bar_read_u32(gpu.bar, tb::TU10X_FEAT_SS0 as u64);
        let ss1_rb = gpu.pci.bar_read_u32(gpu.bar, tb::TU10X_FEAT_SS1 as u64);
        info!("FORCE-FLR Turing survival: plm={plm_rb:#010x} ss0={ss0_rb:#010x} ss1={ss1_rb:#010x} (0xffffffff => AON holds on this chip; 0xffffff8f => relocked, unlock lost - Windows driver verdict decides either way)");
        if quadro_applied {
            let q_ovr = gpu.pci.bar_read_u32(gpu.bar, tb::TU10X_FEAT_QUADRO as u64);
            let q_ro0 = gpu.pci.bar_read_u32(gpu.bar, tb::TU10X_FEAT_READOUT_0 as u64);
            info!("FORCE-FLR Turing survival: quadro={q_ovr:#010x} readout0={q_ro0:#010x} (Turing FEAT block does not survive FLR - wiped/relocked expected; control arm does not assert)");
        }
    } else if !tu11x_standard && assets.multipass_smoke.is_none() && crate::tx::probe_file("\\tx-no-flr.txt") {
        // \tx-no-flr.txt: hand the unlocked Ada/GA10x device to the OS
        // WITHOUT the FLR. Per-family semantics settled 2026-12-01: Turing
        // skips the FLR unconditionally in the branch above (the FEAT PLM
        // does not survive an FLR there, so this marker is meaningless on
        // a 20-series stick); GA10x must FLR (B7: no-FLR is architecturally
        // unreachable - a fired heavy-secure SEC2 can only be stopped by
        // FLR or power loss - so on ga10x this marker is forensics/ablation
        // only and the handoff fails); Ada takes both (without the FLR the
        // Windows driver FLRs the function itself during init and the AON
        // unlock survives that driver-initiated reset, #99 field record).
        // Origin: issue #242 ablation. The unlock itself is
        // already in and read back above; on these families the AON island
        // holds it across any reset, so the FLR here is state cleanup, not
        // part of the unlock - upstream wording: FLR "disposes of the old
        // GSP execution" and stock RM "reject[s] preexisting WPR2" on the
        // cold path. Skipping it therefore leaves WPR2/GFW live ON PURPOSE:
        // that live state is the residue this diagnostic isolates from the
        // post-FLR device state (issue #242: Round A zero-write boots, any
        // transaction hangs, Hybrid/Discrete alike). The OS driver brings
        // up over the live state and - per the #99 field record - will FLR
        // the function itself during init; the AON unlock survives that.
        info!("TX: \\tx-no-flr.txt present - FLR skipped on {} (unlock ships as-is; WPR2/GFW left live on purpose - issue #242 ablation)", assets.family);
        // Read-only handoff record in place of the POST-FLR lines: the OS
        // inherits this exact live shape.
        let wpr_lo = gpu.pci.bar_read_u32(0, crate::tx::regs::WPR2_LO as u64);
        let wpr_hi = gpu.pci.bar_read_u32(0, crate::tx::regs::WPR2_HI as u64);
        let ss0_rb = gpu.pci.bar_read_u32(0, crate::tx::regs::FEAT_SS0 as u64);
        let ss1_rb = gpu.pci.bar_read_u32(0, crate::tx::regs::FEAT_SS1 as u64);
        info!(
            "NO-FLR: WPR2={wpr_lo:#x}/{wpr_hi:#x} (left live) SS0={ss0_rb:#x} SS1={ss1_rb:#x}"
        );
        if quadro_applied {
            let q_ovr = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_QUADRO as u64);
            let q_ro0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_READOUT_0 as u64);
            info!("NO-FLR: QUADRO={q_ovr:#010x} READOUT_0={q_ro0:#010x}");
        }
        // Host-side falcon cleanup, synthesizing the FLR's falcon-cleanup
        // effect without the FLR itself. The payload cannot clear its own
        // falcon remnants (the SEC2 fuse window cannot reach its own
        // engine block - the B3/B5/B6 mailbox clears and ENG_RESET pulses
        // never landed, bench-verified), so the host does it: ENG_RESET
        // assert/deassert on both falcons + explicit mailbox clears. The
        // GSP stays on the light path (it is FWSEC-halted already, only
        // the mailbox/exci residue to clear); the SEC2 gets the full
        // reset (the booter IMEM/DMEM/stage-code remnant is the big one).
        // The AON unlock is untouched by all of this.
        info!("NO-FLR cleanup: host-side SEC2 halt + ENG_RESET + mailbox clears (synthesize the FLR falcon cleanup)");
        // THE MISSING STEP from the last round: the SEC2 core was still
        // RUNNING its stage-code loop - it re-wrote MBOX0=0x15 within
        // microseconds of every mailbox clear, and the ENG_RESET bit0
        // never stopped it (the pre-reset poll has timed out on this
        // state all along - HW bug 3419321 - so the reset-ready never
        // asserts). The host CAN write SEC2_CPUCTL (the fire-path
        // write-probe proved it), so halt the core FIRST, then the
        // mailbox clears have no re-writer left.
        gpu.write32(crate::tx::eng::SEC2 + 0x100, 0x0000_0000); // CPUCTL: clear START, halt the SEC2
        let eng = gpu.read32(crate::tx::eng::SEC2 + 0x3c0)?;
        gpu.write32(crate::tx::eng::SEC2 + 0x3c0, eng | 1);
        for _ in 0..10 {
            let _ = gpu.pci.bar_read_u32(gpu.bar, (crate::tx::eng::SEC2 + 0x3c0) as u64);
        }
        gpu.write32(crate::tx::eng::SEC2 + 0x3c0, eng & !1u32);
        for _ in 0..10 {
            let _ = gpu.pci.bar_read_u32(gpu.bar, (crate::tx::eng::SEC2 + 0x3c0) as u64);
        }
        gpu.write32(crate::tx::eng::SEC2 + 0x40, 0);
        gpu.write32(crate::tx::eng::SEC2 + 0x44, 0);
        gpu.write32(crate::tx::eng::SEC2 + 0x100, 0x0000_0010); // CPUCTL back to the cold idle shape
        // GSP: the light path - it is FWSEC-halted already (CPUCTL=0x10),
        // only the mailbox/exci residue to clear.
        gpu.write32(crate::tx::eng::GSP + 0x40, 0);
        gpu.write32(crate::tx::eng::GSP + 0x44, 0);
        let (sec2_rb, mbox_rb) = (
            gpu.pci.bar_read_u32(gpu.bar, (crate::tx::eng::SEC2 + 0x100) as u64),
            gpu.pci.bar_read_u32(gpu.bar, (crate::tx::eng::SEC2 + 0x40) as u64),
        );
        info!("NO-FLR cleanup done: SEC2 CPUCTL={sec2_rb:#x} MBOX0={mbox_rb:#x} (want 0x10/0x0)");
    } else if tu11x_standard {
        // TU11x standard flow (GTX 16 / CMP 30HX): the clean post-Gen3 FLR is
        // part of the unlock contract (the fuse-shadow overrides live across
        // FLR, the old WPR2/FWSEC/booter residue does not). Mirrors the
        // downstream cmp30hx-unlocker path.
        if crate::tx::probe_file("\\tx-force-flr.txt") {
            info!("TX-TU11X: \\tx-force-flr.txt present - redundant, the standard flow always runs the clean post-Gen3 FLR");
        }
        if crate::tx::probe_file("\\tx-no-flr.txt") {
            info!("TX-TU11X: \\tx-no-flr.txt IGNORED - the standard TU11X unlock requires the clean post-Gen3 FLR before Windows handoff");
        }
        if tx_relock {
            info!("TX-TU11X: \\tx-relock.txt IGNORED - the standard flow keeps all four PLM gates OPEN (no gate-close writes)");
        }
        info!("TU11X-GEN3: running clean post-Gen3 FLR to wipe FWSEC/Booter/WPR2 residue before Windows handoff (the FLR + persistent volatile fuse shadows are the acceptance path, 30-series-isomorphic)");
        tb::flr_phase(gpu, assets.family, false)?;
        crate::tu11x_fuse_host::post_flr_verify(gpu)?;
        info!("POST-FLR: verified (clean FLR + TU11X-GEN3 fuse shadows active, Gen3 capability present; four PLM gates kept open)");
        if let Some(report) = tpc_edit_report.as_ref() {
            if report.topology_refresh_pending {
                let tpc_layout = crate::cmp_fuse_core::tpc_die_layout(gpu.read32_raw(0))
                    .ok_or(TxError::ETpcEdit)?;
                info!(
                    "TU11X-GEN3: whole-GPC topology refresh pending (expected active GPCs={} on {}) - verifying post-FLR topology",
                    report.ring_expected_active_gpcs, report.die_name
                );
                if let Err(reason) = turing_gpc_post_flr_verify(gpu, tpc_layout, report, "POST-FLR-TU11X") {
                    info!("TU11X-GEN3: post-FLR topology verification FAILED ({reason}) - fail-closed rollback follows");
                    // The clean post-Gen3 FLR closes FLOORSWEEP_PLM while
                    // preserving the fuse shadows; without reopening the
                    // four gates every rollback shadow write is dropped by
                    // PLM (issue #536: 5/6 writes failed, the corrective FLR
                    // was skipped and Windows received a half-edited card).
                    // Re-ignite the same four-gate payload through a Turing
                    // Pass 2 (FWSEC + Booter/V67) before restoring shadows.
                    if crate::tu11x_fuse_host::four_gates_open(gpu) {
                        info!("TU11X-GEN3: rollback PLM gates still open - restoring pre-edit shadows directly");
                    } else {
                        info!("TU11X-GEN3: post-FLR PLM gates closed - re-igniting the four-gate payload to reopen the shadow write window");
                        let reopened = turing_pass2_reignite(
                            gpu,
                            assets,
                            &layout,
                            &hdr,
                            booter_view,
                            &boot,
                            sig_size,
                            stock_dma.dev,
                            "TU11X-ROLLBACK-GATE",
                            false,
                        );
                        info!(
                            "TU11X-GEN3: rollback gate reopen {} (four_plm_gates_open={})",
                            if reopened { "verified" } else { "FAILED" },
                            crate::tu11x_fuse_host::four_gates_open(gpu)
                        );
                    }
                    let _ = tpc_edit_fail_closed_rollback(
                        gpu,
                        assets,
                        tpc_layout,
                        report,
                        "TU11X-GEN3",
                        true,
                    );
                    return Err(TxError::ETpcEdit);
                }
                info!("TU11X-GEN3: post-FLR whole-GPC topology verified; no Pass 2 needed (standard four-gate Gen3 flow has no FEAT selector restore)");
            }
        }
        if let Some((select, advertise, route)) = tu11x_rebar {
            // Combined rebar_then_tx on TU11x: the ReBAR pair ran before the
            // transaction (claim + SBR + Stage B placement); the transaction's
            // clean FLR resets the function-level XVE advertisement/selection
            // state, so re-apply the same pair now and verify it by read-back.
            // The Stage B BAR/bridge placement is preserved by flr_phase's
            // config save/restore.
            info!("TU11X-GEN3: re-applying the combined ReBAR pair after the clean FLR (select={select}, advertise={advertise})");
            crate::tx::run_rebar_with_route(gpu, gpu.pci, select, advertise, route)?;
            info!("TU11X-GEN3: ReBAR pair re-applied and readback-verified after FLR");
        }
    } else {
        let flr_expect_unlock = payload_mode && booter_ok;
        let flr_ecc = if flr_expect_unlock && assets.family == "ga102" {
            tx_ecc
        } else {
            None
        };
        ecc_applied = tb::flr_phase_with_ecc(gpu, assets.family, flr_expect_unlock, flr_ecc)?;
        if quadro_applied {
            let q_ovr = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_QUADRO as u64);
            let q_ro0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_READOUT_0 as u64);
            info!("POST-FLR: QUADRO ovr={q_ovr:#010x} readout0={q_ro0:#010x}");
            if q_ovr != tb::QUADRO_UNLOCK
                || (q_ro0 & tb::QUADRO_READOUT_MASK) != tb::QUADRO_READOUT_UNLOCK
            {
                info!(
                    "POST-FLR: QUADRO FAILED AON survival (ovr={q_ovr:#010x} want {:#010x}, readout0={q_ro0:#010x} masked {:#010x} want {:#010x})",
                    tb::QUADRO_UNLOCK,
                    q_ro0 & tb::QUADRO_READOUT_MASK,
                    tb::QUADRO_READOUT_UNLOCK
                );
                return Err(TxError::EIO);
            }
        }
        info!("POST-FLR: verified{}", if flr_expect_unlock { " (selectors survive AON)" } else { "" });
        if tpc_edit.is_some() && !family_is_turing(assets.family) {
            let mut status = [0u32; 7];
            let mut ctrl = [0u32; 7];
            let mut opt = [0u32; 7];
            for gpc in 0..7 {
                let off = (gpc as u64) * 4;
                status[gpc] = gpu.pci.bar_read_u32(gpu.bar, 0x0082_0c38 + off);
                ctrl[gpc] = gpu.pci.bar_read_u32(gpu.bar, 0x0082_0838 + off);
                opt[gpc] = gpu.pci.bar_read_u32(gpu.bar, 0x0082_0760 + off);
            }
            let d0_plm = gpu.pci.bar_read_u32(gpu.bar, 0x0082_00d0);
            let d8_plm = gpu.pci.bar_read_u32(gpu.bar, 0x0082_00d8);
            let dc_plm = gpu.pci.bar_read_u32(gpu.bar, 0x0082_00dc);
            let e0_plm = gpu.pci.bar_read_u32(gpu.bar, 0x0082_00e0);
            let resense = gpu.pci.bar_read_u32(gpu.bar, 0x0082_1058);
            info!(
                "POST-FLR: TPC STATUS GPC0..6=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] CTRL0..6=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] OPT0..6=[{:#x},{:#x},{:#x},{:#x},{:#x},{:#x},{:#x}] OPTB_D0={d0_plm:#010x} OPTB_D8={d8_plm:#010x} OPTB_DC={dc_plm:#010x} OPTB_E0={e0_plm:#010x} RESENSE_DISABLE(0x821058)={resense:#010x} (non-Turing TPC survival readback: STATUS low bits set = TPC disabled; CTRL/OPT/RESENSE show which payload/host-launched state survived the FLR)",
                status[0], status[1], status[2], status[3], status[4], status[5], status[6],
                ctrl[0], ctrl[1], ctrl[2], ctrl[3], ctrl[4], ctrl[5], ctrl[6],
                opt[0], opt[1], opt[2], opt[3], opt[4], opt[5], opt[6]
            );
        }
        if payload_mode && booter_ok && tx_relock {
            // GA10x/Ada arm of \tx-relock.txt: close the gate AFTER the FLR
            // verdict so the unbenched read-gating question (do SS reads
            // survive a re-close on these families?) cannot pollute the
            // AON-survival check above. AON holds across FLR either way;
            // the readback is the record, shape never benched.
            gpu.pci.bar_write_u32(0, crate::tx::regs::FEAT_PLM as u64, 0xffff_ff8f);
            let plm_rb = gpu.pci.bar_read_u32(0, crate::tx::regs::FEAT_PLM as u64);
            let ss0_rb = gpu.pci.bar_read_u32(0, crate::tx::regs::FEAT_SS0 as u64);
            let ss1_rb = gpu.pci.bar_read_u32(0, crate::tx::regs::FEAT_SS1 as u64);
            info!(
                "FEAT PLM relock [ga10x/ada, post-FLR, shape never benched]: plm={plm_rb:#010x} SS0={ss0_rb:#010x} SS1={ss1_rb:#010x}"
            );
        }
    }

    // 40-series unlock-first ReBAR stage: the deferred arm runs here, after
    // the payload opened XVE_PLM/RECONFIG_PLM and the FLR completed, while
    // the claim still holds the GOP disconnected. It performs its own SBR
    // and unlock-survival readback, then Stage B + the XVE pair. The normal
    // tail below rebuilds the console once and probes the post-GOP state.
    if let Some(post) = post_unlock_rebar {
        if assets.family == "ad102" {
            if !run_ada_post_unlock_rebar(
                gpu,
                post,
                &claim,
                quadro_applied,
                payload_mode,
                tx_relock,
            ) {
                return Err(TxError::EIO);
            }
        } else if assets.family == "ga102" {
            info!(
                "POST-REBAR: Ampere deferred rebar_cap+pair arm - waiting for POST-FLR REBAR_CAP expansion below, then Stage B + XVE pair (zero ReBAR writes yet)"
            );
        } else {
            info!(
                "POST-REBAR: skipped - deferred ReBAR arm configured for unsupported family \
                 '{}'; zero ReBAR writes",
                assets.family
            );
        }
    }

    // Opt-in PCIe MSI-X unhide MUST run AFTER the chain's last reset / DevInit
    // (including any post-unlock Ada ReBAR SBR above, since DevInit re-sets
    // NV_XVE_PRIV_MISC_1 bit 29 during reset on consumer SKUs per
    // kern_gpu_tu102.c:506), and BEFORE HANDOFF-PCI / OS PCI enumeration.
    if tx_msix && payload_mode && booter_ok {
        msix_applied = apply_msix_unhide_post_flr(gpu);
    }
    if let Some(sel) = tx_rebar_cap {
        if assets.family == "ga102" && payload_mode && booter_ok {
            rebar_cap_applied = apply_rebar_cap_post_flr(gpu, sel);
        }
    }
    if let Some(post) = post_unlock_rebar {
        if assets.family == "ga102" {
            if !run_ampere_post_cap_rebar(
                gpu,
                post,
                payload_mode,
                booter_ok,
                tx_relock,
                rebar_cap_applied,
            ) {
                return Err(TxError::EIO);
            }
        }
    }
    if let Some(mode) = tx_sriov {
        if assets.family == "ga102" && payload_mode && booter_ok {
            sriov_applied = apply_sriov_post_flr(gpu, mode);
        }
    }

    // Arm the reset canary here: after the chain's own last reset (the FLR
    // above, or its Turing skip) and before the console rebuild, so every
    // later readback attributes a change to someone other than us.
    canary_arm(gpu);

    // Read-only handoff PCI snapshot (issue #61 ask #2): the config state
    // Windows will inherit, logged before the reconnect touches anything.
    if !crate::ultrafast() {
        crate::pci::diag_handoff_pci(gpu.pci);
    }

    // Restore the display path before handing off (TOTORONG craft): the
    // FLR-rebooted function re-binds its vendor GOP/driver stack. Non-fatal
    // - bootmgfw self-establishes a console regardless.
    //
    // DEFAULT since the native-GOP merge: rebuild the console with the
    // card's OWN GOP driver from its shadowed ROM ("however the console
    // came up, that is how it continues"). Rationale (issues #106/#107/
    // #133/#134/#157): the firmware ConnectController hard-hangs on CSM
    // boards, and a wrong reconnect is worse than none - on ANY failure
    // the console stays however boot left it and bootmgfw self-establishes
    // (field-proven across four Z170 rounds: both native-GOP outcomes and
    // the zero-reconnect path all reached Windows). A wrong reconnect
    // being worse than none is the design axiom here. The legacy
    // recursive-reconnect escape hatch was retired with its marker family
    // (2026-11-25); the skip for a misbehaving rebuild is
    // `\tx-no-reconnect.txt` / `reconnect = off` (dark handoff).
    // Issue #261: if the target owned no GOP child at detach, the console
    // lived on another GPU (hybrid display) or nowhere - there is nothing
    // to rebuild, and loading the card's ROM GOP driver in that state just
    // returns SUCCESS without publishing a child. Skip the ~2 s attempt
    // and say so, instead of reporting a rebuild "failure".
    if crate::config::reconnect_off() {
        info!("TX-tu10x: reconnect skipped (reconnect = off: explicit ini value or tx-no-reconnect marker)");
    } else if !claim.target_gop_seen {
        info!("TX: native-GOP rebuild skipped - the target had no GOP child at detach (console lives on another GPU, or none was bound); nothing to rebuild, console left as firmware established it");
    } else if let Some(handle) = pci_handle {
        if let Err(e) = crate::gop_native::recover(handle, gpu.pci, claim.initial_attrs) {
            info!("TX: native-GOP recovery failed: {e} - console left to bootmgfw (a wrong reconnect is worse than none)");
        }
    } else {
        info!("TX: raw target has no PciIo handle - native-GOP rebuild skipped");
    }
    // Chain-2 code-12 fix (issue #109, unconditional): whatever the
    // reconnect decision was, the boot-VGA owner must hold legacy VGA at
    // handoff. Idempotent, read back, BME untouched.
    crate::tx_detach::restore_vga(gpu.pci, claim.initial_attrs);
    clear_bme_for_handoff(gpu.pci, "TX");
    // The HANDOFF-PCI snapshot above runs before this restore, so its
    // bridge lines are the detach-time intermediate state, not the state
    // Windows inherits (issue #165: the only recorded bridgectl for the
    // VGA-owning root port was 0x0010 with no FINAL counterpart). Re-dump
    // the routing bits now, after the console rebuild and the VGA restore.
    if !crate::ultrafast() {
        crate::pci::diag_bridge_routing("HANDOFF-VGA-FINAL");
    }

    // #170 diag (D): the console stack is either rebuilt or deliberately
    // left alone - re-enable the mirror. This first post-detach console
    // write is the H1 probe: a hang here (screen frozen, log line absent)
    // says the console OBJECT kills, not the disconnect's Stop() calls.
    crate::logging::unmute_console();
    if crate::logging::auto_console_muted() {
        info!("CONSOLE: mirror stays off after reconnect (CONSOLE-AUTO latched; log continues on disk)");
    } else {
        info!("CONSOLE: mirror re-enabled after reconnect");
    }

    // POST-GOP readback (issue #164): the reconnect/native-GOP rebuild above
    // StartImage'd the card's own driver AFTER the POST-FLR verify (the
    // legacy path reconnects the vendor stack instead), so the
    // last state readback before this point predates a driver load. Cheap,
    // read-only, and the only way to tell "the console rebuild re-derived
    // the FEAT block" apart from "the Windows driver pass did".
    if !crate::ultrafast() {
        tb::probe_post_console(gpu, &assets.family, payload_mode, tx_relock);
    }
    if ecc_applied {
        let plm0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_PLM_0 as u64);
        let e0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_OVR_ECC as u64);
        let e1 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_OVR_ECC_1 as u64);
        let e2 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_OVR_ECC_2 as u64);
        let r0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_READOUT_0 as u64);
        let r2 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_READOUT_2 as u64);
        let lmr = gpu.pci.bar_read_u32(gpu.bar, regs::LOCAL_MEMORY_RANGE as u64);
        let fbpa = gpu.pci.bar_read_u32(gpu.bar, regs::FBPA_CSTATUS as u64);
        let fbhub = gpu.pci.bar_read_u32(gpu.bar, regs::FBHUB_TOP_0 as u64);
        info!(
            "POST-GOP: ECC plm0={plm0:#010x} ecc0={e0:#010x} ecc1={e1:#010x} ecc2={e2:#010x} readout0={r0:#010x} (dram_b16={}) readout2={r2:#010x} LMR={lmr:#010x} FBPA_CS={fbpa:#010x} FBHUB={fbhub:#010x}",
            (r0 >> 16) & 1
        );
    }
    if msix_applied {
        let misc1 = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_PRIV_MISC_1 as u64);
        let vndr = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_CAP_VNDR as u64);
        let msix = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_CAP_MSIX as u64);
        let linked = ((vndr >> 8) & 0xff) == 0xc8;
        let vecs = ((msix >> 16) & 0x7ff) + 1;
        info!(
            "POST-GOP: MSIX misc1={misc1:#010x} (b29={}) cap_vndr={vndr:#010x} (linked={linked}) cap_msix={msix:#010x} (vecs={vecs})",
            (misc1 >> 29) & 1
        );
    }
    if rebar_cap_applied {
        let dcc = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_CFG_DCC as u64);
        let cap = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_REBAR_CAP as u64);
        info!(
            "POST-GOP: REBAR_CAP dcc={dcc:#010x} (sel={}) rebar_cap={cap:#010x}",
            dcc & txini::REBAR_CFG_SEL_MASK
        );
    }
    if sriov_applied {
        let x71c = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_71C as u64);
        let ce4 = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_CE4 as u64);
        let hdr = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_REBAR_HDR as u64);
        let sriov_hdr = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_SRIOV_HDR as u64);
        let vfs = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_SRIOV_VFS as u64);
        let linked = (hdr >> 20) == 0xbcc && (sriov_hdr & 0xffff) == 0x0010;
        info!(
            "POST-GOP: SRIOV 71c={x71c:#010x} (b0={}) ce4={ce4:#010x} rebar_hdr={hdr:#010x} sriov_hdr={sriov_hdr:#010x} (linked={linked}) vfs={vfs:#010x} (total={})",
            x71c & 1,
            (vfs >> 16) & 0xffff
        );
    }

    // Unwind: release every DMA buffer.
    let _ = booter_dma.release(gpu.pci);
    let _ = sig_dma.release(gpu.pci);
    let _ = meta_dma.release(gpu.pci);
    let _ = stock_dma.release(gpu.pci);
    let _ = boot_dma.release(gpu.pci);
    let mut radix = radix;
    let _ = radix.dma.release(gpu.pci);
    // Clear bridge bus-master only here, on the clean success tail (see
    // BridgeMaster's doc comment). Every `?` between the arm point and
    // this line returns Err without reaching it - the guard goes back to the
    // caller still armed, and the caller releases it after its emergency FLR.
    if let Some(bm) = bridge_slot.as_mut() {
        bm.release();
        info!("TX: bridge BME restored (clean success tail)");
    }
    info!("FINAL: transaction complete, all DMA released, bridge BME restored");
    Ok(())
}

/// Apply the default-on Quadro hardware-graphics override behind the family's
/// already-open FEAT gate (`quadro = false` / \tx-no-quadro.txt opts out).
/// Returns `Ok(true)` when the override was written and verified, `Ok(false)`
/// when the master disable fuse made it skip with zero writes. Mismatch/read
/// failure restores the prior override value and returns `Err` (the caller
/// restores the stock signature and unwinds).
///
/// Ampere/Ada: `FEAT_OVR_QUADRO` 0x823808, `FEAT_READOUT_0` 0x823814,
/// master disable 0x8203f0. Turing: `FEAT_OVR_QUADRO` 0x409654,
/// `FECS_FEATURE_READOUT` 0x409660, master disable 0x213f0 (the 0x8203f0
/// address is PLM-blocked on TU10x). The readout mask/expected value is
/// identical across the two blocks (bits 6/7 on Turing are outside the mask
/// and preserved).
#[cfg(feature = "tx")]
fn apply_quadro_override(gpu: &TxGpu, turing: bool) -> Result<bool, TxError> {
    use crate::tx_booter as tb;
    let (ovr_at, ro_at, ffdo_at, ffdo_name, ovr_name, ro_name) = if turing {
        (
            tb::TU10X_FEAT_QUADRO,
            tb::TU10X_FEAT_READOUT_0,
            regs::TU10X_OPT_FEATURE_FUSES_OVR_DIS,
            "0x213f0",
            "0x409654",
            "0x409660",
        )
    } else {
        (
            regs::FEAT_QUADRO,
            regs::FEAT_READOUT_0,
            regs::OPT_FEATURE_FUSES_OVR_DIS,
            "0x8203f0",
            "0x823808",
            "0x823814",
        )
    };
    let ffdo = gpu.pci.bar_read_u32(gpu.bar, ffdo_at as u64);
    if ffdo != 0 {
        info!(
            "SELECTOR RESULT: QUADRO skipped - OPT_FEATURE_FUSES_OVERRIDE_DISABLE ({ffdo_name})={ffdo:#010x} != 0"
        );
        return Ok(false);
    }
    let (orig_ovr, orig_ro0) = match (gpu.read32(ovr_at), gpu.read32(ro_at)) {
        (Ok(o), Ok(r)) => (o, r),
        _ => {
            info!("SELECTOR RESULT: QUADRO FAILED pre-read of {ovr_name}/{ro_name}");
            return Err(TxError::EIO);
        }
    };
    let q_res = tb::write_selector(gpu, "QUADRO", ovr_at, tb::QUADRO_UNLOCK)
        .and_then(|_| {
            let after_ro0 = gpu.read32(ro_at)?;
            if (after_ro0 & tb::QUADRO_READOUT_MASK) == tb::QUADRO_READOUT_UNLOCK {
                info!(
                    "SELECTOR RESULT: QUADRO {ovr_name}={:#010x} (was {orig_ovr:#010x}) READOUT_0 {ro_name}={orig_ro0:#010x}->{after_ro0:#010x}",
                    tb::QUADRO_UNLOCK
                );
                Ok(())
            } else {
                info!(
                    "SELECTOR RESULT: QUADRO FAILED readout0 mismatch ({ro_name}): got {after_ro0:#010x} (masked {:#010x}, want {:#010x}) - restoring {orig_ovr:#010x}",
                    after_ro0 & tb::QUADRO_READOUT_MASK,
                    tb::QUADRO_READOUT_UNLOCK
                );
                gpu.write32(ovr_at, orig_ovr);
                let rb = gpu.pci.bar_read_u32(gpu.bar, ovr_at as u64);
                info!("SELECTOR RESULT: QUADRO restore readback={rb:#010x}");
                Err(TxError::EIO)
            }
        })
        .map_err(|e| {
            let cur = gpu.pci.bar_read_u32(gpu.bar, ovr_at as u64);
            if cur != orig_ovr {
                gpu.write32(ovr_at, orig_ovr);
                let rb = gpu.pci.bar_read_u32(gpu.bar, ovr_at as u64);
                info!("SELECTOR RESULT: QUADRO error restore readback={rb:#010x}");
            }
            e
        });
    match q_res {
        Ok(()) => Ok(true),
        Err(e) => Err(e),
    }
}

/// Armed pre-DevInit ECC override state, verified again after GFW halts.
#[cfg(feature = "tx")]
pub struct EccArmState {
    pub label: &'static str,
    pub want_e0: u32,
    pub want_e1: u32,
    pub want_e2: u32,
    pub expect_dram: u32,
}

/// Apply optional `tx.ini` ECC override (`ecc = sram|full`) inside the post-FLR
/// pre-DevInit window (after PCI state restore, before GFW DevInit programs
/// `LOCAL_MEMORY_RANGE` 0x100ce0 and `FBHUB` 0x100b18).
///
/// Silicon evidence (GA102 10de:2208): writing `full` (`dram_b16=1`) after
/// `GFW_BOOT==0xff` leaves `LMR=0x308` / `FBHUB=0x2effff` (12288 MiB) mismatched
/// against `FBPA_CS=0x780` (11520 MiB), causing `kbusVerifyBar2_GM107: L2 evict
/// failed` during OS driver init. Writing at `GFW_BOOT=0x101` (`LMR=0x0`, ~127ms
/// post-FLR; ~338ms before `GFW_BOOT=0x303` programs `LMR`) survives GFW DevInit
/// and yields consistent `LMR=0x2d8` / `FBHUB=0x2bffff` / `FBPA_CS=0x780`.
#[cfg(feature = "tx")]
pub fn apply_ecc_override_pre_gfw(gpu: &TxGpu, mode: txini::EccMode) -> Option<EccArmState> {
    let (label, want_e0, want_e1, want_e2, expect_dram) = match mode {
        // GA102 (10de:2208) FLR-isolated bisect: FEAT_OVR_ECC_1 (0x823810) pair 4
        // (bits 9:8 -> READOUT_0[25]) alone locks the GPU in P0 (~148 W, idle=Not Active)
        // until FLR. Keeping pair 4 at stock 0b10 (0x00ff_feff) enables all 17 P8-safe
        // SRAM ECC bits (R0=0xed8e_f300, R2=0x0f) with clean P8 (~8 W) idle.
        txini::EccMode::Sram => ("sram", 0x0098_9999u32, 0x00ff_feffu32, 0x0000_000fu32, 0u32),
        txini::EccMode::Full => ("full", 0x0099_9999u32, 0x00ff_feffu32, 0x0000_000fu32, 1u32),
    };
    // Wait briefly (up to 150ms) for GFW_BOOT to advance past 0x001 (hits 0x101
    // at ~127ms on GA102 while LMR is still 0x0).
    let mut gfw = gpu.pci.bar_read_u32(gpu.bar, regs::GFW_BOOT as u64);
    for _ in 0..250 {
        gfw = gpu.pci.bar_read_u32(gpu.bar, regs::GFW_BOOT as u64);
        if inaccessible(gfw) || (gfw & 0xff) == 0xff {
            break;
        }
        let lmr_now = gpu.pci.bar_read_u32(gpu.bar, regs::LOCAL_MEMORY_RANGE as u64);
        if !inaccessible(lmr_now) && lmr_now != 0 {
            break;
        }
        if gfw > 0x001 && gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_PLM_0 as u64) == u32::MAX {
            break;
        }
        stall(Duration::from_millis(1));
    }
    let ffdo = gpu
        .pci
        .bar_read_u32(gpu.bar, regs::OPT_FEATURE_FUSES_OVR_DIS as u64);
    if ffdo != 0 {
        info!(
            "PRE-GFW ECC [{label}]: skipped - OPT_FEATURE_FUSES_OVERRIDE_DISABLE (0x8203f0)={ffdo:#010x} != 0"
        );
        return None;
    }
    let plm0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_PLM_0 as u64);
    if plm0 != u32::MAX {
        info!(
            "PRE-GFW ECC [{label}]: skipped - FEAT_PLM_0 (0x823800)={plm0:#010x} CLOSED (need payload opening 0x823800=0xffffffff)"
        );
        return None;
    }
    let lmr = gpu.pci.bar_read_u32(gpu.bar, regs::LOCAL_MEMORY_RANGE as u64);
    if mode == txini::EccMode::Full && lmr != 0 {
        info!(
            "PRE-GFW ECC [full]: skipped - LMR (0x100ce0)={lmr:#010x} already programmed (GFW_BOOT={gfw:#x}); writing full post-DevInit causes L2 evict timeout"
        );
        return None;
    }
    let orig_e0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_OVR_ECC as u64);
    let orig_e1 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_OVR_ECC_1 as u64);
    let orig_e2 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_OVR_ECC_2 as u64);
    let orig_r0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_READOUT_0 as u64);
    let orig_r2 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_READOUT_2 as u64);
    gpu.write32(regs::FEAT_OVR_ECC, want_e0);
    gpu.write32(regs::FEAT_OVR_ECC_1, want_e1);
    gpu.write32(regs::FEAT_OVR_ECC_2, want_e2);
    let rb0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_OVR_ECC as u64);
    let rb1 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_OVR_ECC_1 as u64);
    let rb2 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_OVR_ECC_2 as u64);
    let r0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_READOUT_0 as u64);
    let r2 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_READOUT_2 as u64);
    let dram_b16 = (r0 >> 16) & 1;
    let ok = rb0 == want_e0
        && rb1 == want_e1
        && rb2 == want_e2
        && dram_b16 == expect_dram
        && (r2 & 0x0000_000e) == 0x0000_000e;
    if ok {
        info!(
            "PRE-GFW ECC [{label}]: armed at GFW_BOOT={gfw:#x} LMR={lmr:#010x} ecc0={rb0:#010x} ecc1={rb1:#010x} ecc2={rb2:#010x} readout0={orig_r0:#010x}->{r0:#010x} (dram_b16={dram_b16}) readout2={orig_r2:#010x}->{r2:#010x}"
        );
        Some(EccArmState {
            label,
            want_e0,
            want_e1,
            want_e2,
            expect_dram,
        })
    } else {
        info!(
            "PRE-GFW ECC [{label}]: FAILED readback mismatch (ecc0={rb0:#010x}/{want_e0:#010x} ecc1={rb1:#010x}/{want_e1:#010x} ecc2={rb2:#010x}/{want_e2:#010x} r0={r0:#010x} r2={r2:#010x}) - restoring originals"
        );
        gpu.write32(regs::FEAT_OVR_ECC, orig_e0);
        gpu.write32(regs::FEAT_OVR_ECC_1, orig_e1);
        gpu.write32(regs::FEAT_OVR_ECC_2, orig_e2);
        None
    }
}

/// Post-GFW readback check after DevInit finishes: confirms the pre-DevInit ECC
/// override survived GFW boot and logs the resulting `LMR`/`FBPA_CS`/`FBHUB`.
#[cfg(feature = "tx")]
pub fn verify_ecc_override_post_gfw(gpu: &TxGpu, armed: &EccArmState) -> bool {
    let rb0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_OVR_ECC as u64);
    let rb1 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_OVR_ECC_1 as u64);
    let rb2 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_OVR_ECC_2 as u64);
    let r0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_READOUT_0 as u64);
    let r2 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_READOUT_2 as u64);
    let lmr = gpu.pci.bar_read_u32(gpu.bar, regs::LOCAL_MEMORY_RANGE as u64);
    let fbpa = gpu.pci.bar_read_u32(gpu.bar, regs::FBPA_CSTATUS as u64);
    let fbhub = gpu.pci.bar_read_u32(gpu.bar, regs::FBHUB_TOP_0 as u64);
    let dram_b16 = (r0 >> 16) & 1;
    let ok = rb0 == armed.want_e0
        && rb1 == armed.want_e1
        && rb2 == armed.want_e2
        && dram_b16 == armed.expect_dram
        && (r2 & 0x0000_000e) == 0x0000_000e;
    let label = armed.label;
    info!(
        "POST-FLR ECC [{label}]: {} ecc0={rb0:#010x} ecc1={rb1:#010x} ecc2={rb2:#010x} readout0={r0:#010x} (dram_b16={dram_b16}) readout2={r2:#010x} LMR={lmr:#010x} FBPA_CS={fbpa:#010x} FBHUB={fbhub:#010x}",
        if ok { "OK" } else { "FAILED (post-GFW mismatch)" }
    );
    ok
}

/// Apply optional `tx.ini` MSI-X unhide (`msix = true`) POST-FLR after GFW
/// DevInit has finished. Clears `NV_XVE_PRIV_MISC_1` (`0x08841c`) bit 29
/// (`CYA_HIDE_MSIX_CAP`) and readback-verifies that `CAP_VNDR` (`0x0880b4`)
/// re-links its next-capability pointer to `0xc8` (PCIe MSI-X cap ID `0x11`).
/// Restores the original register value on any mismatch.
#[cfg(feature = "tx")]
fn apply_msix_unhide_post_flr(gpu: &TxGpu) -> bool {
    let cap_msix = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_CAP_MSIX as u64);
    if inaccessible(cap_msix) || (cap_msix & 0xff) != 0x11 {
        info!(
            "POST-FLR MSIX: skipped - CAP_MSIX (0x0880c8)={cap_msix:#010x} has no MSI-X Cap ID 0x11"
        );
        return false;
    }
    let orig_misc = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_PRIV_MISC_1 as u64);
    let orig_vndr = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_CAP_VNDR as u64);
    if inaccessible(orig_misc) || inaccessible(orig_vndr) {
        info!(
            "POST-FLR MSIX: skipped - BAR0 unreadable (misc1={orig_misc:#010x} cap_vndr={orig_vndr:#010x})"
        );
        return false;
    }
    let vecs = ((cap_msix >> 16) & 0x7ff) + 1;
    if (orig_misc & (1u32 << 29)) == 0 && ((orig_vndr >> 8) & 0xff) == 0xc8 {
        info!(
            "POST-FLR MSIX: already visible (misc1={orig_misc:#010x} cap_vndr={orig_vndr:#010x} cap_msix={cap_msix:#010x} vecs={vecs})"
        );
        return true;
    }
    let want_misc = orig_misc & !(1u32 << 29);
    gpu.write32(regs::XVE_PRIV_MISC_1, want_misc);
    let rb_misc = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_PRIV_MISC_1 as u64);
    let rb_vndr = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_CAP_VNDR as u64);
    let ok = (rb_misc & (1u32 << 29)) == 0 && ((rb_vndr >> 8) & 0xff) == 0xc8;
    if ok {
        info!(
            "POST-FLR MSIX: OK misc1={orig_misc:#010x}->{rb_misc:#010x} cap_vndr={orig_vndr:#010x}->{rb_vndr:#010x} cap_msix={cap_msix:#010x} (vecs={vecs})"
        );
        true
    } else {
        info!(
            "POST-FLR MSIX: FAILED readback mismatch (misc1={rb_misc:#010x} want={want_misc:#010x} cap_vndr={rb_vndr:#010x}) - restoring original"
        );
        gpu.write32(regs::XVE_PRIV_MISC_1, orig_misc);
        false
    }
}

/// Apply optional `tx.ini` POST-FLR ReBAR capability ceiling expansion
/// (`rebar_cap = 128MB..2TB | 1..15`). Writes `XVE_CFG_DCC (0x088dcc)` behind
/// `XVE_ED0_PLM (0x088ed0)` and verifies `REBAR_CAP (0x088bbc)` advertises the
/// expected supported-size bitmap; restores the original value on any mismatch.
#[cfg(feature = "tx")]
fn apply_rebar_cap_post_flr(gpu: &TxGpu, selector: u32) -> bool {
    let hdr = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_REBAR_HDR as u64);
    if inaccessible(hdr) || (hdr & 0xffff) != 0x0015 {
        info!(
            "POST-FLR REBAR_CAP: skipped - REBAR_HDR (0x088bb0)={hdr:#010x} has no ReBAR Cap ID 0x0015"
        );
        return false;
    }
    let ed0 = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_ED0_PLM as u64);
    if ed0 != u32::MAX {
        info!(
            "POST-FLR REBAR_CAP: skipped - XVE_ED0_PLM (0x088ed0)={ed0:#010x} CLOSED (need payload opening 0x88ed0=0xffffffff)"
        );
        return false;
    }
    let orig_dcc = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_CFG_DCC as u64);
    let orig_cap = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_REBAR_CAP as u64);
    if inaccessible(orig_dcc) || inaccessible(orig_cap) {
        info!(
            "POST-FLR REBAR_CAP: skipped - BAR0 unreadable (dcc={orig_dcc:#010x} cap={orig_cap:#010x})"
        );
        return false;
    }
    let (Some(want_dcc), Some(want_mask)) = (
        txini::rebar_cfg_value(orig_dcc, selector),
        txini::rebar_mask_for_selector(selector),
    ) else {
        info!("POST-FLR REBAR_CAP: skipped - invalid selector {selector}");
        return false;
    };
    gpu.write32(regs::XVE_CFG_DCC, want_dcc);
    let rb_dcc = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_CFG_DCC as u64);
    let rb_cap = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_REBAR_CAP as u64);
    let ok = rb_dcc == want_dcc && (rb_cap & want_mask) == want_mask;
    let top_mb = 1u64 << (selector + 6);
    if ok {
        info!(
            "POST-FLR REBAR_CAP: OK sel={selector} (top={top_mb} MiB) dcc={orig_dcc:#010x}->{rb_dcc:#010x} cap={orig_cap:#010x}->{rb_cap:#010x}"
        );
        true
    } else {
        info!(
            "POST-FLR REBAR_CAP: FAILED readback mismatch (dcc={rb_dcc:#010x} want={want_dcc:#010x} cap={rb_cap:#010x} want_mask={want_mask:#010x}) - restoring original"
        );
        gpu.write32(regs::XVE_CFG_DCC, orig_dcc);
        let restored_dcc = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_CFG_DCC as u64);
        let restored_cap = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_REBAR_CAP as u64);
        let restored_ok = restored_dcc == orig_dcc && restored_cap == orig_cap;
        info!(
            "POST-FLR REBAR_CAP: restore XVE_CFG_DCC={restored_dcc:#010x} (want {orig_dcc:#010x}) REBAR_CAP={restored_cap:#010x} (want {orig_cap:#010x}) - {}",
            if restored_ok { "verified" } else { "MISMATCH" }
        );
        if !restored_ok {
            info!(
                "POST-FLR REBAR_CAP: CRITICAL - original XVE_CFG_DCC/REBAR_CAP restore could not be verified; halting without chain-load (power off completely, boot normally without the stick; do NOT retry this session)"
            );
            crate::rebar_place::halt_unrecoverable();
        }
        false
    }
}

/// Apply optional `tx.ini` POST-FLR PCIe SR-IOV unhide and optional VF count
/// override (`sriov = true | 1..16`). Clears `XVE_71C (0x08871c)` bit 0 behind
/// `XVE_D4_PLM (0x088fec)` (and sets `XVE_CE4 (0x088ce4)` behind `XVE_D0_PLM
/// (0x088fe8)` when a VF count is requested), verifying `REBAR_HDR` links to
/// `0xbcc` (Cap ID `0x0010`) and `SRIOV_VFS` matches. Restores originals on
/// any mismatch.
#[cfg(feature = "tx")]
fn apply_sriov_post_flr(gpu: &TxGpu, mode: txini::SriovMode) -> bool {
    let hdr = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_REBAR_HDR as u64);
    if inaccessible(hdr) || (hdr & 0xffff) != 0x0015 {
        info!(
            "POST-FLR SRIOV: skipped - REBAR_HDR (0x088bb0)={hdr:#010x} has no ReBAR Cap ID 0x0015"
        );
        return false;
    }
    let d4 = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_D4_PLM as u64);
    if d4 != u32::MAX {
        info!(
            "POST-FLR SRIOV: skipped - XVE_D4_PLM (0x088fec)={d4:#010x} CLOSED (need payload opening 0x88fec=0xffffffff)"
        );
        return false;
    }
    let want_vfs = match mode {
        txini::SriovMode::Unhide => None,
        txini::SriovMode::Vfs(n) => {
            let d0 = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_D0_PLM as u64);
            if d0 != u32::MAX {
                info!(
                    "POST-FLR SRIOV: skipped - XVE_D0_PLM (0x088fe8)={d0:#010x} CLOSED for sriov={n} (need payload opening 0x88fe8=0xffffffff)"
                );
                return false;
            }
            Some(n)
        }
    };
    let orig_71c = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_71C as u64);
    let orig_ce4 = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_CE4 as u64);
    if inaccessible(orig_71c) || (want_vfs.is_some() && inaccessible(orig_ce4)) {
        info!(
            "POST-FLR SRIOV: skipped - BAR0 unreadable (71c={orig_71c:#010x} ce4={orig_ce4:#010x})"
        );
        return false;
    }
    if let Some(n) = want_vfs {
        gpu.write32(regs::XVE_CE4, n);
    }
    let want_71c = orig_71c & !1u32;
    gpu.write32(regs::XVE_71C, want_71c);

    let rb_71c = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_71C as u64);
    let rb_ce4 = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_CE4 as u64);
    let rb_hdr = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_REBAR_HDR as u64);
    let rb_sriov_hdr = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_SRIOV_HDR as u64);
    let rb_vfs = gpu.pci.bar_read_u32(gpu.bar, regs::XVE_SRIOV_VFS as u64);
    let linked = (rb_hdr >> 20) == 0xbcc && (rb_sriov_hdr & 0xffff) == 0x0010;
    let vfs_ok = match want_vfs {
        None => true,
        Some(n) => rb_ce4 == n && rb_vfs == ((n << 16) | n),
    };
    let ok = (rb_71c & 1) == 0 && linked && vfs_ok;
    if ok {
        info!(
            "POST-FLR SRIOV: OK 71c={orig_71c:#010x}->{rb_71c:#010x} ce4={orig_ce4:#010x}->{rb_ce4:#010x} rebar_hdr={hdr:#010x}->{rb_hdr:#010x} sriov_hdr={rb_sriov_hdr:#010x} vfs={rb_vfs:#010x} (total={})",
            (rb_vfs >> 16) & 0xffff
        );
        true
    } else {
        info!(
            "POST-FLR SRIOV: FAILED readback mismatch (71c={rb_71c:#010x} ce4={rb_ce4:#010x} rebar_hdr={rb_hdr:#010x} sriov_hdr={rb_sriov_hdr:#010x} vfs={rb_vfs:#010x}) - restoring originals"
        );
        gpu.write32(regs::XVE_71C, orig_71c);
        if want_vfs.is_some() {
            gpu.write32(regs::XVE_CE4, orig_ce4);
        }
        false
    }
}

/// Full-surgery ZERO-GPU-write negative control (`\tx-agitate-only.txt`,
/// soft-lock family cross-review 2026-11-22, issues #242/#278/#279).
///
/// Why it exists: every "zero-write" control the field has measured so far
/// (readonly build, ESC abort, `\tx-dry-run.txt`) skips the whole surgical
/// flow - detach, EXCLUSIVE claim, COMMAND writes, DMA alloc/free, bridge
/// BME, native-GOP rebuild, reconnect. The surviving "zero-write" rounds
/// therefore cannot separate "the unlocked GPU's live state poisons the
/// handoff" from "our UEFI-side surgery poisons it" - and the latter is the
/// only suspect that is identical across three unrelated boards. This
/// control exercises the ENTIRE surgery (same order, same sizes, same
/// console dance) while touching nothing on the GPU itself:
///
/// - no BAR0 MMIO write of any kind (reads stay legal and are logged);
/// - no falcon reset, no FWSEC, no booter, no selectors, no canary;
/// - no FLR, no pre-FLR experiment, no claim guards (guards only classify);
/// - NO emergency FLR on the error path either - an FLR here would violate
///   the control's own contract (config-space surgery still runs: that is
///   the point, it is part of the surgery).
///
/// Readbacks at handoff (`handoff_out`) close it out. A freeze under this
/// marker indicts the loader's UEFI surgery; a clean boot under it leaves
/// the live unlocked GPU state as the remaining suspect.
pub fn run_agitate_only(
    gpu: &TxGpu,
    assets: &TxAssets,
    pci_handle: Option<uefi::Handle>,
    bridge_slot: &mut Option<crate::pci::BridgeMaster>,
    stage: Option<txini::AgitateStage>,
) -> Result<(), TxError> {
    let stage = stage.unwrap_or(txini::AgitateStage::Full);
    info!("TX-AGITATE: BEGIN stage={stage:?} (surgery stages: preflight detach claim layout-read dma bridge handoff-dump gop-rebuild vga unwind; ZERO BAR0 writes by contract; the stage name names the element held OUT)");

    // Staging-band parity: make the same allocation-band decision the real
    // transaction makes (the DMA allocations below must land in the same
    // band the transaction would use).
    let high_staging = family_is_turing(assets.family);
    crate::pci::set_high_staging(high_staging);
    info!("TX-AGITATE: >4GB staging gate: {high_staging} (allocation-band parity)");

    // PM preflight parity (read-only on a cold POST; a warm entry may get a
    // PMCSR force-D0 config write - config space is part of the surgery).
    if probe_file("\\tx-no-pm-preflight.txt") {
        info!("TX-AGITATE: PM preflight skipped (marker)");
    } else {
        crate::tx_detach::pm_preflight(gpu.pci).map_err(|e| {
            info!("TX-AGITATE: PM preflight: {e}");
            TxError::EWarm
        })?;
    }

    // The surgery proper: console + vendor drivers off the device, EXCLUSIVE
    // claim, IO|MEM|BME via COMMAND, config baseline captured.
    // NoEndpointCommand/DisconnectOnly hold the endpoint COMMAND writes out
    // (the D#297 ablation axis): the claim stays EXCLUSIVE, the baseline is
    // still captured (config reads need no decode), and every downstream
    // BAR read is expected garbage - labeled in the log.
    // DisconnectOnly: the minimal arm - the disconnects ONLY, then back to
    // the caller. No EXCLUSIVE claim, no COMMAND, no DMA, no BME, no
    // rebuild; the console mirror unmutes on the way out (bootmgfw
    // self-establishes). This is the H2 test: is the DisconnectController
    // event itself the wedge?
    if stage == txini::AgitateStage::DisconnectOnly {
        let Some(pci_handle) = pci_handle else {
            info!("TX-AGITATE: stage=DisconnectOnly skipped - raw target has no PciIo handle to disconnect; zero writes");
            return Ok(());
        };
        info!("TX-AGITATE: stage=DisconnectOnly - running the disconnects ONLY");
        // D#297 readout (the arm's diagnostic payload): full
        // reference-count inventory around EVERY disconnect - the
        // per-driver delta is the Stop() casualty list (H-CM vs H-Stop
        // discriminator); the PRE dump is the binding state at wedge time
        // if the machine dies inside a call.
        let gop_handles = uefi::boot::locate_handle_buffer(
            uefi::boot::SearchType::ByProtocol(&<GraphicsOutput as Identify>::GUID),
        );
        let mut disconnected = 0usize;
        if let Ok(handles) = gop_handles {
            for h in handles.iter() {
                if crate::tx_detach::gop_belongs_to_target(*h, pci_handle) {
                    crate::tx_detach::log_handle_inventory("DISCONNECT-ONLY-PRE-GOP", *h);
                    info!("TX-AGITATE: DisconnectOnly - disconnecting target GOP {:?}", h);
                    let _ = uefi::boot::disconnect_controller(*h, None, None);
                    crate::tx_detach::log_handle_inventory("DISCONNECT-ONLY-POST-GOP", *h);
                    disconnected += 1;
                }
            }
        }
        info!("TX-AGITATE: DisconnectOnly - disconnecting the PCI handle");
        crate::tx_detach::log_handle_inventory("DISCONNECT-ONLY-PRE-PCI", pci_handle);
        let _ = uefi::boot::disconnect_controller(pci_handle, None, None);
        crate::tx_detach::log_handle_inventory("DISCONNECT-ONLY-POST-PCI", pci_handle);
        info!("TX-AGITATE: DisconnectOnly - {disconnected} GOP handle(s) + PCI handle disconnected; zero writes performed");
        crate::logging::unmute_console();
        info!("TX-AGITATE: DisconnectOnly complete - handing back via the configured exit path");
        return Ok(());
    }
    let endpoint_command_off =
        matches!(stage, txini::AgitateStage::NoEndpointCommand | txini::AgitateStage::DisconnectOnly);
    if endpoint_command_off {
        info!("TX-AGITATE: endpoint COMMAND writes held OUT this round (stage={stage:?}) - BAR reads downstream will be garbage by design");
    }
    let claim_opts = crate::tx_detach::ClaimOpts {
        enable_command: !endpoint_command_off,
        disconnect: stage != txini::AgitateStage::NoDisconnect,
        prior_target_gop_seen: false,
        prior_initial_attrs: None,
    };
    let claim_res = match pci_handle {
        Some(handle) => crate::tx_detach::detach_and_claim_opts(handle, claim_opts),
        None => crate::tx_detach::detach_and_claim_raw(gpu.pci, &claim_opts),
    };
    let claim = match claim_res {
        Ok(c) => c,
        Err(e) => {
            info!("TX-AGITATE: detach+claim FAILED: {e}");
            return Err(TxError::ENodev);
        }
    };
    if stage == txini::AgitateStage::NoDisconnect {
        info!("TX-AGITATE: detach+claim ok (claim-first: EXCLUSIVE claim + COMMAND IO|MEM|BME on the UNTOUCHED driver stack, ZERO DisconnectController calls; screen alive - the console was never torn down; native-GOP rebuild held OUT with the disconnects)");
    } else {
        info!("TX-AGITATE: detach+claim ok (DisconnectController + EXCLUSIVE claim exercised{}; screen dark by design)",
            if endpoint_command_off { ", COMMAND IO|MEM|BME held OUT" } else { " + COMMAND IO|MEM|BME" });
    }

    let mut live: alloc::vec::Vec<crate::pci::DmaBuffer> = alloc::vec![];
    let inner = agitate_stages(gpu, assets, pci_handle, bridge_slot, &claim, &mut live, stage);

    // Unconditional cleanup, success or not. No FLR in either arm.
    for mut b in live {
        let _ = b.release(gpu.pci);
    }
    if let Some(bm) = bridge_slot.as_mut() {
        bm.release();
        info!("TX-AGITATE: bridge BME restored");
    }
    crate::logging::unmute_console();
    match inner {
        Ok(()) => {
            info!("TX-AGITATE: FINAL: surgery complete, all DMA released, bridge BME restored - ZERO BAR0 writes performed (contract)");
            Ok(())
        }
        Err(e) => {
            info!("TX-AGITATE: aborted ({e:?}) - DMA released, bridge restored, NO FLR (an FLR here would violate the zero-write contract)");
            Err(e)
        }
    }
}

/// The post-claim stages, mirroring `run_transaction`'s order and read/write
/// surface. GPU MMIO reads stay legal (read-back is evidence, not state
/// change); every write below is config space (surgery) or host memory.
fn agitate_stages(
    gpu: &TxGpu,
    assets: &TxAssets,
    pci_handle: Option<uefi::Handle>,
    bridge_slot: &mut Option<crate::pci::BridgeMaster>,
    claim: &crate::tx_detach::Claim,
    live: &mut alloc::vec::Vec<crate::pci::DmaBuffer>,
    stage: txini::AgitateStage,
) -> Result<(), TxError> {
    // DisconnectOnly never reaches here (run_agitate_only returns early);
    // the gates below peel the remaining elements out of the full pass.
    let dma_off = stage == txini::AgitateStage::NoDma;
    let bridge_off = stage == txini::AgitateStage::NoBridgeBme;
    // Entry-state record (read-only).
    let gfw = gpu.read32_raw(regs::GFW_BOOT);
    let wpr_hi = gpu.read32_raw(regs::WPR2_HI);
    info!("TX-AGITATE: entry readback GFW_BOOT={gfw:#x} WPR2_HI={wpr_hi:#x} (read-only, not classified - guards are out of the control's scope)");

    // Layout-read parity: the same register reads the transaction does for
    // its layout calculation. Read-only, best effort - a read failure is a
    // finding to log, never a reason to abort the control.
    match crate::tx_fwsec::layout_from_registers(
        gpu,
        assets.family,
        assets.gsp_image.len() as u64,
        assets.gsp_boot.len() as u64,
    ) {
        Ok(l) => info!("TX-AGITATE: layout reads ok (frts={:#x}) - read-only parity", l.frts_offset),
        Err(e) => info!("TX-AGITATE: layout reads failed ({e:?}) - read-only, control continues"),
    }

    // DMA parity: the same five allocations at the transaction's sizes (from
    // the asset files; the parsed booter geometry differs but the alloc
    // machinery is what is under test), plus the radix block (the largest
    // allocation). All released unwritten.
    let alloc_one = |live: &mut alloc::vec::Vec<crate::pci::DmaBuffer>,
                     len: usize,
                     what: &str|
     -> Result<(), TxError> {
        match gpu.pci.dma_alloc(len) {
            Ok(b) => {
                info!("TX-AGITATE: DMA alloc {what} ({len} B) ok");
                live.push(b);
                Ok(())
            }
            Err(s) => {
                info!("TX-AGITATE: DMA alloc {what} ({len} B) FAILED {s:?}");
                Err(TxError::ENodev)
            }
        }
    };
    if dma_off {
        info!("TX-AGITATE: DMA allocations held OUT this round (stage=NoDma) - the TBT-DMA-remap candidate is peeled");
    } else {
    alloc_one(live, assets.booter.len(), "booter")?;
    alloc_one(live, assets.stock_sig.len().max(4096), "sig")?;
    alloc_one(live, crate::tx_booter::WPR_META_SIZE, "meta")?;
    alloc_one(live, 4096, "stock")?;
    alloc_one(live, assets.gsp_boot.len(), "boot")?;
    match crate::tx_booter::radix_build(gpu, &assets.gsp_image) {
        Ok(r) => {
            info!("TX-AGITATE: radix block allocated ({} pages)", r.pages);
            live.push(r.dma);
        }
        Err(e) => {
            info!("TX-AGITATE: radix alloc failed ({e:?})");
            return Err(TxError::ENodev);
        }
    }
    }

    // Bridge bus-master parity (config-space writes on the bridges - part of
    // the surgery; the NoBridgeBme stage peels them - the rc7-falsified arm,
    // kept as a reproduction anchor in the ladder).
    if bridge_off {
        info!("TX-AGITATE: bridge BME held OUT this round (stage=NoBridgeBme) - the falsified arm, reproduction anchor");
        *bridge_slot = None;
    } else {
        if !crate::ultrafast() {
            crate::pci::log_dma_path("before-bridge-bme", gpu.pci);
        }
        *bridge_slot = Some(crate::pci::BridgeMaster::enable(gpu.pci));
        if !crate::ultrafast() {
            crate::pci::log_dma_path("after-bridge-bme", gpu.pci);
        }
    }

    // Read-only handoff PCI snapshot (same gate as the transaction).
    if !crate::ultrafast() {
        crate::pci::diag_handoff_pci(gpu.pci);
    }

    // Console rebuild parity: the exact block from run_transaction
    // (default native-GOP rebuild from the card's own shadowed ROM; the
    // legacy reconnect and the Turing skip keep their markers).
    // Claim-first (NoDisconnect) holds the rebuild OUT: the console was
    // never disconnected, and a rebuild StartImage would tear driver
    // bindings back down - silently reintroducing the call path the arm
    // holds out. The invariant is zero DisconnectController calls.
    if !claim.rebuild_allowed {
        info!("TX-AGITATE: native-GOP rebuild held OUT (stage=NoDisconnect) - the console was never disconnected; a rebuild would tear bindings back down");
    } else if crate::config::reconnect_off() {
        info!("TX-AGITATE: reconnect skipped (reconnect = off: explicit ini value or tx-no-reconnect marker)");
    } else if !claim.target_gop_seen {
        info!("TX-AGITATE: native-GOP rebuild skipped - the target had no GOP child at detach (console lives on another GPU, or none was bound)");
    } else if let Some(handle) = pci_handle {
        if let Err(e) = crate::gop_native::recover(handle, gpu.pci, claim.initial_attrs) {
            info!("TX-AGITATE: native-GOP recovery failed: {e} - console left to bootmgfw (a wrong reconnect is worse than none)");
        }
    } else {
        info!("TX-AGITATE: raw target has no PciIo handle - native-GOP rebuild skipped");
    }
    crate::tx_detach::restore_vga(gpu.pci, claim.initial_attrs);
    if !crate::ultrafast() {
        crate::pci::diag_bridge_routing("HANDOFF-VGA-FINAL");
    }
    crate::logging::unmute_console();
    if crate::logging::auto_console_muted() {
        info!("CONSOLE: mirror stays off after reconnect (CONSOLE-AUTO latched; log continues on disk; agitate)");
    } else {
        info!("CONSOLE: mirror re-enabled after reconnect (agitate)");
    }
    Ok(())
}

/// Save PMCSR and pin the function to D0 before an FLR (PCIe: FLR is only
/// defined in D0; Linux's pci_reset_function also forces D0 first).
#[cfg(feature = "tx")]
pub fn pm_flr_pre(pci: &crate::pci::PciIo) -> Option<(u8, u16)> {
    let cap = pci.pm_cap()?;
    let saved = pci.pmcsr(cap);
    if saved & 0x3 != 0 {
        info!("PM: pre-FLR state was D{} (PMCSR={saved:#06x}) - forcing D0 for the reset", saved & 0x3);
        let _ = pci.pmcsr_force_d0(cap);
    }
    Some((cap, saved))
}

/// Restore the pre-FLR PMCSR with the state field pinned to D0 and verify.
#[cfg(feature = "tx")]
pub fn pm_flr_post(pci: &crate::pci::PciIo, saved: Option<(u8, u16)>) {
    let Some((cap, pmcsr)) = saved else { return };
    pci.pmcsr_write(cap, pmcsr & !0x3);
    stall(Duration::from_millis(10));
    let rb = pci.pmcsr(cap);
    info!("PM: post-FLR PMCSR={rb:#06x} state=D{} (entry {pmcsr:#06x})", rb & 0x3);
}

/// One Function-Level Reset with spec timing, command restore and readback
/// verification. Returns true only when the reset is observed: identity
/// intact after return, FLR bit self-cleared, config/BAR restore read back,
/// and WPR2 readback clear (not 0xffffffff/dead). No blind 0x78 fallback:
/// a missing/unsupported PCIe FLR capability refuses the reset and returns
/// false rather than claiming a reset that could not be issued.
#[cfg(feature = "tx")]
pub fn flr_once(pci: &crate::pci::PciIo) -> bool {
    let id_before = pci.config_read_u32(0x00);
    if id_before == 0xffff_ffff || id_before == 0 || id_before & 0xffff != 0x10de {
        info!("FLR: GPU identity unreadable before reset ({id_before:#010x}) - refusing");
        return false;
    }
    let pcie = match crate::pci::flr_pcie_cap(pci) {
        Ok(p) => p,
        Err(why) => {
            info!("FLR: REFUSED - {why} (no blind 0x78 fallback)");
            return false;
        }
    };
    let pm = pm_flr_pre(pci);
    // pci_save_state analog: command + BAR0-5 config dwords (0x04..0x28).
    // PCIe FLR resets these to defaults - WITHOUT restore, the device no
    // longer decodes its BARs and every memory read master-aborts to 0xff
    // (measured: gfw_boot=0xffffffff after FLR). This is the concrete
    // content of the Linux dev's "PCI re-discovery" point.
    let mut saved = [0u32; 10]; // 0x04 command, 0x08..0x0c, 0x10..0x24 BARs
    for (i, slot) in saved.iter_mut().enumerate() {
        *slot = pci.config_read_u32(0x04 + i as u32 * 4);
    }
    // TOTORONG craft (port.c GuFlr): save Device Control (our old code wrote
    // 0x0000 over it, wiping MPS/MRR), wait Transactions Pending clear,
    // set the FLR bit preserving the rest of the register, then 100 ms of
    // NO access at all (PCI spec: the function need not respond).
    let devctl = pci.config_read_u16(pcie as u32 + 0x08);
    let mut pending_clear = false;
    for _ in 0..1000 {
        let devsta = pci.config_read_u16(pcie as u32 + 0x0a);
        if devsta != 0xffff && devsta & 0x20 == 0 {
            pending_clear = true;
            break;
        }
        boot::stall(core::time::Duration::from_millis(1));
    }
    if !pending_clear {
        info!("FLR: transactions-pending did not clear (devsta unreadable or busy) - reset NOT issued");
        pm_flr_post(pci, pm);
        return false;
    }
    pci.cfg_write_u16(0x04, 0x0003); // decode on for the restore, BME off
    pci.cfg_write_u16(pcie as u32 + 0x08, devctl | 0x8000);
    boot::stall(core::time::Duration::from_millis(100)); // spec FLR time, silence
    pci.cfg_write_u16(pcie as u32 + 0x08, devctl); // restore MPS/MRR, clear FLR bit
    // Wait for the function to answer config again before touching BARs.
    let mut id_after = 0u32;
    for _ in 0..1000 {
        id_after = pci.config_read_u32(0x00);
        if id_after == id_before {
            break;
        }
        boot::stall(core::time::Duration::from_millis(1));
    }
    // pci_restore_state analog, TOTORONG order: decode OFF while BARs move,
    // high BAR dwords BEFORE low dwords, command (never BME) last + verify.
    pci.cfg_write_u16(0x04, 0x0000);
    for i in (2..10).rev() {
        pci.cfg_write_u32(0x04 + i as u32 * 4, saved[i]);
    }
    pci.cfg_write_u16(0x04, (saved[0] as u16) & !0x0004);
    let mut ok = true;
    if id_after != id_before {
        info!("FLR: post-reset identity {id_after:#010x} != pre-reset {id_before:#010x}");
        ok = false;
    }
    let devctl_rb = pci.config_read_u16(pcie as u32 + 0x08);
    if devctl_rb & 0x8000 != 0 {
        info!("FLR: DevCtl FLR bit remained set after reset ({devctl_rb:#06x})");
        ok = false;
    }
    let expected_cmd = (saved[0] as u16) & !0x0004;
    let cmd = pci.config_read_u16(0x04);
    if cmd != expected_cmd {
        info!("FLR: command restore mismatch (got {cmd:#06x}, expected {expected_cmd:#06x})");
        ok = false;
    }
    for i in 3..9 {
        let off = 0x04 + i as u32 * 4;
        let rb = pci.config_read_u32(off);
        if rb != saved[i] {
            info!("FLR: config restore mismatch at {off:#04x}: {rb:#010x} != saved {:#010x}", saved[i]);
            ok = false;
        }
    }
    let sta = pci.config_read_u16(pcie as u32 + 0x0a);
    let (gfw, wpr_lo, wpr_hi) = match (
        pci.bar_try_read_u32(0, 0x0011_8234),
        pci.bar_try_read_u32(0, 0x001f_a824),
        pci.bar_try_read_u32(0, 0x001f_a828),
    ) {
        (Some(g), Some(lo), Some(hi)) => (g, lo, hi),
        _ => {
            info!("FLR: post-reset BAR0 readback failed (GFW/WPR2 unreadable)");
            ok = false;
            (0xffff_ffff, 0xffff_ffff, 0xffff_ffff)
        }
    };
    if wpr_hi != 0xffff_ffff && wpr_hi >> 4 != 0 {
        info!("FLR: WPR2_HI={wpr_hi:#010x} not cleared by the reset");
        ok = false;
    }
    info!(
        "FLR: {} cmd={cmd:#06x} devsta={sta:#06x} (pending={}) gfw_boot={gfw:#x} wpr2={wpr_lo:#x}/{wpr_hi:#x}",
        if ok { "VERIFIED" } else { "UNVERIFIED" },
        sta & 0x200 != 0,
    );
    pm_flr_post(pci, pm);
    ok
}

/// \tx-rebar-read.txt rung 0 (2026-11-24 bench line): read-only rebar-face
/// probe at the EFI stage. Config-space reads first - PORT-DIAG reads config
/// with firmware drivers bound on every boot, proven safe. The XVE MMIO
/// mirrors go second, one access per log line: the 2026-11-22 pre-transaction
/// SBR soft-lock taught "nothing touches the card while firmware drivers are
/// bound", and the first \tx-rebar.txt run (size_idx 13 and 10 alike) hung
/// right at what this probe will isolate - the first XVE-page access. If the
/// MMIO reads hang, the config values are already in the log and the answer
/// (XVE page inaccessible at EFI while firmware-bound) is delivered.
pub fn probe_rebar_reads(pci: &crate::pci::PciIo, gpu: &TxGpu) {
    info!("REBAR-READ: config side first (proven at EFI by PORT-DIAG)");
    for (off, name) in
        [(0x88u32, "LnkCtl/LnkSta"), (0x610, "FB override"), (0xbbc, "BAR1 cap mask"), (0xbc0, "BAR1 control")]
    {
        info!("REBAR-READ: cfg {off:#04x} ({name}) = {:#010x}", pci.config_read_u32(off));
    }
    info!("REBAR-READ: config done - now XVE MMIO mirrors, EXPERIMENTAL (firmware-bound state, the 11-22 soft-lock class; hang here = the answer)");
    for (off, name) in
        [(0x0008_8088u32, "LnkCtl/LnkSta"), (0x0008_8610, "FB override"), (0x0008_8bbc, "BAR1 cap"), (0x0008_8bc0, "BAR1 ctl")]
    {
        let v = pci.bar_read_u32(gpu.bar, off as u64);
        info!("REBAR-READ: mmio {off:#08x} ({name}) = {v:#010x}");
    }
    info!("REBAR-READ: complete - every access survived");
}

/// Pre-write alignment guard for the tx-rebar target (D#324, 2026-12-06,
/// rule revised 2026-12-10). BAR sizing is a power-of-two negotiation:
/// selecting size_idx n makes the hardware decode `1 MiB << n` at the BAR1
/// base, and base bits below that size are not decodable - the window
/// collapses to its aligned floor `base & !(size-1)`. At D#324 the
/// firmware had placed BAR1 at `0x50000000` (a 256M allocation); the 2G
/// request floored the base to 0 and the handoff hung before Windows
/// painted (`HANDOFF-PCI cfg14=0000000c cfg18=0`). The old code only
/// verified the size-select register, so the "readback-verified" pass was
/// meaningless for the window that actually broke.
///
/// The rule is now field-calibrated rather than "must divide the base":
/// only a **zero** floor is fatal. The TU106 bench is the counterexample -
/// base `0xc0000000` + 11/9 floors to `0x80000000` (non-zero) and Windows
/// delivered 32G; base `0xc0000000` + 10/9 needs no floor at all. A
/// non-zero floor is therefore allowed, even when the floored window
/// encloses this function's own BAR0/BAR3 (the round-20 11/9 geometry).
/// This is a guard, not a rebalancer - moving the base is VBIOS/BIOS work,
/// never a boot-app BAR relocation (see docs/evidence/d324-2080ti-22g/).
fn rebar_check_target(
    base: u64,
    size_idx: u32,
    own_bars: &[(u64, u64)],
) -> Result<(), TxError> {
    if size_idx == 0 {
        return Ok(()); // that side is not written (ini "0 = don't touch")
    }
    // CTRL[12:8] is a five-bit field; anything above 31 would spill into
    // reserved bits and the readback compare would hide it. This sanity
    // check runs BEFORE the force bypass: no arm can encode size_idx > 31.
    if size_idx > 31 {
        info!("REBAR: REFUSED before write - size_idx {size_idx} exceeds the 5-bit CTRL[12:8] field (max 31)");
        return Err(TxError::EInval);
    }
    let force = crate::config::flag(crate::config::FlagArm::RebarForce);
    if force {
        let size_note = alloc::format!("{} MiB", 1u64 << size_idx);
        info!(
            "REBAR: FORCE arm armed (tx-rebar-force / rebar_force) - ignoring ALL rebar risk \
             guards (supported mask, floor==0, own-BAR overlap) for target size_idx {size_idx} \
             ({size_note}, base {base:#x}); forcing the pure Stage A XVE pair write. Diagnostic \
             only - a hang means power off; do not retry in the same session"
        );
        return Ok(());
    }
    if base == 0 {
        // Unassigned BAR1: there is no firmware-placed window to preserve,
        // so Windows will place the advertised demand itself. Do not let
        // this slip through the alignment test silently (0 & mask == 0):
        // say that placement is deferred and that the demand must fit the
        // platform pool (the PLATFORM-FIT preflight line says whether it
        // does).
        info!(
            "REBAR: note - BAR1 base is 0 (unassigned); placement is deferred to \
             Windows boot enumeration. The advertised demand must fit the platform \
             pool (see the PLATFORM-FIT line)"
        );
        return Ok(());
    }
    let size = 1u64 << (size_idx + 20); // 1 MiB << size_idx
    // The hardware floors the window to `base & !(size-1)`, not to a
    // truncated base. Only a zero floor is fatal (D#324: 0x50000000 + 2G
    // -> base 0 vanishes and the handoff hangs). A non-zero floor is the
    // field-proven 11/9 shape (round 20: 0xc0000000 -> 0x80000000, Windows
    // delivered 32G) - proceed even when the floored window encloses this
    // function's own BAR0/BAR3, which is exactly that geometry (BAR0
    // 0xde000000 sits inside [0x80000000, 0xffffffff]); a shadowed BAR0
    // would be caught by the transaction's first readback, so a refusal
    // here would kill a proven recipe on a guess.
    let floor = base & !(size - 1);
    if floor == 0 {
        info!(
            "REBAR: REFUSED before write - BAR1 base {base:#x} with size_idx {size_idx} \
             ({} MiB) floors to 0: the BAR becomes unassigned and the handoff hangs \
             (D#324 field: 0x50000000 + 2G -> cfg14=0xc cfg18=0). No write performed \
             (advertisement and control both untouched); pick a smaller target or move \
             the base at the VBIOS/BIOS layer",
            1u64 << size_idx
        );
        return Err(TxError::EInval);
    }
    let floor_end = floor.saturating_add(size - 1);
    let mut overlap: Option<(u64, u64)> = None;
    for &(b, len) in own_bars {
        if len == 0 {
            continue;
        }
        let Some(end) = b.checked_add(len - 1) else { continue };
        if floor <= end && b <= floor_end {
            overlap = Some((b, end));
            break;
        }
    }
    if let Some((b, end)) = overlap {
        info!(
            "REBAR: note - {size:#x} at base {base:#x} floors to {floor:#x}-{floor_end:#x}, \
             which encloses this function's own BAR {b:#x}-{end:#x}. Field-proven shape \
             (round 20: 0xc0000000 + 11/9 with BAR0 at 0xde000000, Windows 32G and the SS \
             transaction green in the same boot); proceeding - the transaction readbacks \
             gate every write that follows"
        );
    } else if floor != base {
        info!(
            "REBAR: note - BAR1 base {base:#x} is not {size:#x}-aligned; the hardware \
             floors the window to {floor:#x}. Field-proven shape (round 20: 0xc0000000 + \
             11/9 floored to 0x80000000, Windows delivered 32G); proceeding"
        );
    }
    Ok(())
}

/// This function's live BAR0/BAR3 ranges (base, length), used by the
/// floor-overlap guard. Read-only bookkeeping via GetBarAttributes; BAR1
/// (the target) is excluded.
fn rebar_guard_bars(pci: &PciIo) -> alloc::vec::Vec<(u64, u64)> {
    let mut out = alloc::vec::Vec::new();
    for idx in [0u8, 3u8] {
        if let Some((res_type, base, len, _)) = pci.get_bar_attributes(idx) {
            if res_type == 0 && len != 0 {
                out.push((base, len));
            }
        }
    }
    out
}

/// Read-only preflight of the pair's config guards for a planned BAR1
/// base: Stage B calls this BEFORE the dance so a 0-floor / own-BAR
/// (and the 5-bit size_idx field) conflict refuses with zero writes
/// instead of failing after placement. Uses the exact same checks as the
/// pair write sites (force is handled by the size sanity check inside
/// `rebar_check_target`; rebar_force bypasses Stage B in main anyway).
/// The supported-mask guard stays pair-time because the mask reflects the
/// advertised field that the pair writes first; a mask refusal restores
/// the advertisement and Stage B rolls the placement transaction back.
pub(crate) fn precheck_rebar_target(
    pci: &PciIo,
    base: u64,
    size_idx: u32,
) -> Result<(), TxError> {
    let guard = rebar_guard_bars(pci);
    rebar_check_target(base, size_idx, &guard)
}

/// CAP bitmap convention (ReBarUEFI/Linux field-proven): bit (n+4) = 2^n
/// MiB is advertised. False when n pushes the bit out of the 32-bit
/// register.
fn rebar_mask_supports(mask: u32, size_idx: u32) -> bool {
    size_idx + 4 < 32 && mask & (1u32 << (size_idx + 4)) != 0
}

/// \tx-rebar rung 1/2 pair - MMIO route (2026-11-24 bench line): the
/// GA102 FB-size override (config 0x610 = BAR0 0x88610 through the XVE PRI
/// page; mask 0xF80 value 0xC80 - proven on TU106, one write opens the
/// ReBAR advertisement from 3 sizes to 10) then the ReBAR control (config
/// 0xBC0 = BAR0 0x88bc0) selecting the BAR1 size. The PciIo config route is
/// OUT on this firmware (extended offsets >0x100 answer UNSUPPORTED - the
/// rung-2 round proved it fail-closed), so the pair goes through the XVE
/// mirror - and the caller gates it behind claim(+SBR): the disciplined
/// window where BAR0 MMIO is proven alive (the SBR sanity read) and the
/// 11-22 "never touch the card while firmware drivers are bound" discipline
/// is satisfied. Read-back after every write (constitution #1); the value is
/// logged BEFORE each write (a hang leaves the pre-state in the log). NO
/// reset / NO FLR may follow: the pair must survive into Windows' boot
/// enumeration.
pub fn run_rebar_mmio(gpu: &TxGpu, size_idx: u32, adv_field: u32) -> Result<(), TxError> {
    const FB_OFF: u32 = 0x0008_8610;
    const CAP_OFF: u32 = 0x0008_8bbc;
    const CTL_OFF: u32 = 0x0008_8bc0;
    const FB_MASK: u32 = 0x0000_0f80;
    // CTRL[12:8] is five bits; mask 0x1f00 only (the old 0x3f00 also
    // cleared reserved bit 13).
    const SZ_MASK: u32 = 0x0000_1f00;
    let write_adv = adv_field != 0;
    let write_sel = size_idx != 0;
    let fb_val = 0x0000_0800 | (adv_field << 7); // bit11=enable, bits[10:7]=field

    info!(
        "REBAR: BEGIN (MMIO-mirror pair via XVE, readback each; advertise field {} {}, select {})",
        adv_field,
        if write_adv { alloc::format!("(top size_idx {})", adv_field + 6) } else { alloc::string::String::from("SKIPPED (0)") },
        if write_sel { alloc::format!("size_idx {size_idx} = {} MiB aperture", 1u32 << size_idx) } else { alloc::string::String::from("size_idx SKIPPED (0)") }
    );
    let bar1_lo = gpu.pci.config_read_u32(0x14);
    let bar1_hi = gpu.pci.config_read_u32(0x18);
    let bar1_base = ((bar1_hi as u64) << 32) | u64::from(bar1_lo & 0xffff_fff0);
    if !crate::ultrafast() {
        info!("REBAR: BAR1 base {bar1_base:#x} (cfg 0x14={bar1_lo:#010x} 0x18={bar1_hi:#010x})");
    }
    let guard = rebar_guard_bars(gpu.pci);
    rebar_check_target(bar1_base, size_idx, &guard)?;

    let old_fb = gpu.read32(FB_OFF)?;
    if !crate::ultrafast() {
        info!("REBAR: mmio 0x88610 read {old_fb:#010x} (pre-write)");
    }
    let old_ctl = if write_sel { Some(gpu.read32(CTL_OFF)?) } else { None };
    let new_fb = if write_adv { (old_fb & !FB_MASK) | fb_val } else { old_fb };
    if write_adv {
        gpu.write32(FB_OFF, new_fb);
    }
    let rb_fb = match gpu.read32(FB_OFF) {
        Ok(v) => v,
        Err(e) => {
            restore_rebar_mmio_or_halt(gpu, write_adv, old_fb, false, 0, "advertisement readback error");
            return Err(e);
        }
    };
    let fb_ok = rb_fb == new_fb;
    if !crate::ultrafast() {
        info!("REBAR: mmio 0x88610 {} -> readback {rb_fb:#010x} {}", if write_adv { alloc::format!("wrote {new_fb:#010x}") } else { alloc::string::String::from("left untouched (adv=0)") }, if write_adv { if fb_ok { "OK" } else { "MISMATCH" } } else { "n/a" });
    }
    if write_adv && !fb_ok {
        restore_rebar_mmio_or_halt(gpu, true, old_fb, false, 0, "advertisement readback mismatch");
        return Err(TxError::EIO);
    }

    let mask = match gpu.read32(CAP_OFF) {
        Ok(v) => v,
        Err(e) => {
            restore_rebar_mmio_or_halt(gpu, write_adv, old_fb, false, 0, "supported-mask read error");
            return Err(e);
        }
    };
    if !crate::ultrafast() {
        info!("REBAR: mmio 0x88bbc BAR1 supported mask {mask:#010x} ({} sizes advertised)", mask.count_ones());
    }

    // Supported-mask guard (bit raw n = 2^(n-4) MiB, so size_idx n is bit
    // n+4). Selecting a size the mask does not advertise is exactly the
    // readback-green/handoff-dead shape #315/D#324 punished: the control
    // readback matches, the decode does not honor it.
    if write_sel && !rebar_mask_supports(mask, size_idx) {
        if crate::config::flag(crate::config::FlagArm::RebarForce) {
            info!(
                "REBAR: FORCE - supported-mask guard bypassed: size_idx {size_idx} ({} MiB) \
                 is not advertised in mask {mask:#010x} (bit {} clear); forcing the control \
                 write anyway (readback-green/handoff-dead risk accepted)",
                1u64 << size_idx.min(43),
                size_idx + 4
            );
        } else {
            info!(
                "REBAR: REFUSED before the control write - size_idx {size_idx} ({} MiB) is not \
                 advertised in the BAR1 mask {mask:#010x} (bit {} clear). Control left untouched",
                1u64 << size_idx.min(43),
                size_idx + 4
            );
            restore_rebar_mmio_or_halt(gpu, write_adv, old_fb, false, 0, "supported-mask refusal");
            return Err(TxError::EInval);
        }
    }

    let new_ctl = if write_sel { (old_ctl.unwrap_or(0) & !SZ_MASK) | (size_idx << 8) } else { old_ctl.unwrap_or(0) };
    if write_sel {
        if !crate::ultrafast() {
            info!("REBAR: mmio 0x88bc0 read {:#010x} (pre-write)", old_ctl.unwrap_or(0));
        }
        gpu.write32(CTL_OFF, new_ctl);
    }
    let rb_ctl = match gpu.read32(CTL_OFF) {
        Ok(v) => v,
        Err(e) => {
            restore_rebar_mmio_or_halt(
                gpu,
                write_adv,
                old_fb,
                write_sel,
                old_ctl.unwrap_or(0),
                "control readback error",
            );
            return Err(e);
        }
    };
    let ctl_ok = rb_ctl == new_ctl;
    if !crate::ultrafast() {
        info!("REBAR: mmio 0x88bc0 {} (BAR1, size_idx {size_idx}) -> readback {rb_ctl:#010x} {}", if write_sel { alloc::format!("wrote {new_ctl:#010x}") } else { alloc::string::String::from("left untouched (target=0)") }, if write_sel { if ctl_ok { "OK" } else { "MISMATCH" } } else { "n/a" });
    }
    if write_sel && !ctl_ok {
        restore_rebar_mmio_or_halt(
            gpu,
            write_adv,
            old_fb,
            true,
            old_ctl.unwrap_or(0),
            "control readback mismatch",
        );
        return Err(TxError::EIO);
    }

    let mask2 = match gpu.read32(CAP_OFF) {
        Ok(v) => v,
        Err(e) => {
            restore_rebar_mmio_or_halt(
                gpu,
                write_adv,
                old_fb,
                write_sel,
                old_ctl.unwrap_or(0),
                "final supported-mask read error",
            );
            return Err(e);
        }
    };
    info!("REBAR: FINAL mask {mask:#010x} -> {mask2:#010x}, ctl {rb_ctl:#010x} - live override+selection handed to Windows boot enumeration");
    Ok(())
}

/// Restore the XVE advertisement/selection pair after a partial pair write.
/// Any restore whose readback cannot be verified halts the machine before
/// Windows: never hand off a dirty half-programmed ReBAR page.
fn restore_rebar_mmio_or_halt(
    gpu: &TxGpu,
    wrote_fb: bool,
    old_fb: u32,
    wrote_ctl: bool,
    old_ctl: u32,
    why: &str,
) {
    const FB_OFF: u32 = 0x0008_8610;
    const CTL_OFF: u32 = 0x0008_8bc0;
    let mut ok = true;
    if wrote_ctl {
        // Control first, then advertisement: never leave a new size select
        // paired with an old/expanded advertisement.
        gpu.write32(CTL_OFF, old_ctl);
        let rb = gpu.read32(CTL_OFF).unwrap_or(0xffff_ffff);
        let ctl_ok = rb == old_ctl;
        info!(
            "REBAR: restored 0x88bc0={old_ctl:#010x} after {why} (readback {rb:#010x}) {}",
            if ctl_ok { "OK" } else { "MISMATCH" }
        );
        ok &= ctl_ok;
    }
    if wrote_fb {
        gpu.write32(FB_OFF, old_fb);
        let rb = gpu.read32(FB_OFF).unwrap_or(0xffff_ffff);
        let fb_ok = rb == old_fb;
        info!(
            "REBAR: restored 0x88610={old_fb:#010x} after {why} (readback {rb:#010x}) {}",
            if fb_ok { "OK" } else { "MISMATCH" }
        );
        ok &= fb_ok;
    }
    if !ok {
        info!(
            "REBAR: CRITICAL - XVE restore verification failed after {why}; halting without chain-load \
             (power off completely, boot normally without the stick; do NOT retry this session)"
        );
        crate::rebar_place::halt_unrecoverable();
    }
}

/// Select the active ReBAR activation route (`rebar_route` in tx.ini).
/// `XvePair` is the default 0x88610 advertisement + 0x88bc0 selection pair;
/// `CyaCfg` is the Cyridd/cmpunlocker XVE activation-register route; `Ecam`
/// keeps the legacy ECAM-direct XVE pair route.
pub fn run_rebar_with_route(
    gpu: &TxGpu,
    pci: &PciIo,
    size_idx: u32,
    adv_field: u32,
    route: txini::RebarRoute,
) -> Result<(), TxError> {
    match route {
        txini::RebarRoute::XvePair => run_rebar_mmio(gpu, size_idx, adv_field),
        txini::RebarRoute::CyaCfg => run_rebar_cya_cfg(gpu, size_idx, adv_field),
        txini::RebarRoute::Ecam => run_rebar_ecam(pci, size_idx, adv_field),
        txini::RebarRoute::Config => run_rebar_config(pci, size_idx, adv_field),
        txini::RebarRoute::Sec2Cfg => {
            info!(
                "REBAR-SEC2CFG: REFUSED - Ada SEC2 CYA/CFG payload backend requires an explicit pinned falcgen bar1 payload asset and hardware-gated SEC2 execution; not enabled in this build (host CYA/CFG writes would be ignored on Ada); zero writes"
            );
            Err(TxError::ENodev)
        }
    }
}

/// CFG activation route on the XVE MMIO page (Cyridd/cmpunlocker route,
/// name kept): CYA 0x88724 is read for the log only and never written
/// (1f07 bench: host write 0x30 reads back stock 0x08); CFG 0x88dcc is the
/// advertisement/construction write, so its selector comes from the
/// right-hand advertise field: top size_idx = advertise + 6, selector =
/// top - 6 = advertise. Then the standard ReBAR control 0x88bc0 selects the
/// left-hand `size_idx` aperture. No SKU allowlist: every card is attempted,
/// every write is read back, and any mismatch restores the stock values (or
/// halts when restore verification fails).
pub fn run_rebar_cya_cfg(gpu: &TxGpu, size_idx: u32, adv_field: u32) -> Result<(), TxError> {
    const CYA_OFF: u32 = 0x0008_8724;
    const CFG_OFF: u32 = 0x0008_8dcc;
    const CAP_OFF: u32 = 0x0008_8bbc;
    const CTL_OFF: u32 = 0x0008_8bc0;
    // CTRL[12:8] is five bits; mask 0x1f00 only (bit13 is reserved).
    const SZ_MASK: u32 = 0x0000_1f00;

    let write_sel = size_idx != 0;
    let write_cfg = adv_field != 0;
    if write_sel && !(6..=21).contains(&size_idx) {
        info!(
            "REBAR: REFUSED before write - cya_cfg route needs select size_idx 6..=21; \
             got {size_idx}; zero writes"
        );
        return Err(TxError::EInval);
    }
    if !write_cfg && !write_sel {
        info!("REBAR: REFUSED before write - cya_cfg route has neither select nor advertise (0/0); zero writes");
        return Err(TxError::EInval);
    }
    // CFG is the advertisement write: derive its selector from the right-hand
    // advertise field. advertise field v means top size_idx v+6, and the CFG
    // selector is top-6 = v; a zero advertise side means "do not write CFG".
    let (selector, top_size_idx) = if write_cfg {
        let Some(top) = adv_field.checked_add(6) else {
            info!("REBAR: REFUSED before write - advertise field {adv_field} overflows size_idx; zero writes");
            return Err(TxError::EInval);
        };
        let Some(sel) = txini::rebar_cfg_selector(top) else {
            info!(
                "REBAR: REFUSED before write - advertise field {adv_field} (top size_idx {top}) \
                 is outside CFG's 4-bit selector domain (1..=15); zero writes"
            );
            return Err(TxError::EInval);
        };
        (sel, top)
    } else {
        (0, 0)
    };

    // The CFG value preserves the stock non-selector bits: read old CFG before
    // computing the write value.
    let size_note = if write_sel {
        alloc::format!("select size_idx {size_idx} = {} MiB", 1u32 << size_idx)
    } else {
        alloc::string::String::from("select SKIPPED (0)")
    };
    let cfg_note = if write_cfg {
        alloc::format!(
            "advertise field {adv_field} -> top size_idx {top_size_idx} = {} MiB, CFG selector {selector}",
            1u32 << top_size_idx
        )
    } else {
        alloc::string::String::from("advertise 0 -> CFG SKIPPED")
    };
    info!(
        "REBAR: BEGIN (CFG activation via XVE, CYA left untouched, {size_note}, {cfg_note}; \
         no SKU allowlist; readback each write)"
    );

    let bar1_lo = gpu.pci.config_read_u32(0x14);
    let bar1_hi = gpu.pci.config_read_u32(0x18);
    let bar1_base = ((bar1_hi as u64) << 32) | u64::from(bar1_lo & 0xffff_fff0);
    info!("REBAR: BAR1 base {bar1_base:#x} (cfg 0x14={bar1_lo:#010x} 0x18={bar1_hi:#010x})");
    let guard = rebar_guard_bars(gpu.pci);
    rebar_check_target(bar1_base, size_idx, &guard)?;

    // CYA is read for the log only and never written: the 1f07 bench
    // showed CYA 0x88724 write 0x30 reads back stock 0x08, while the
    // following CFG write alone widened CAP and selected CTL; the
    // CMP40/CMP50 reference routes likewise never assert CYA readback.
    let old_cya = gpu.read32(CYA_OFF).unwrap_or(0xffff_ffff);
    let old_cfg = gpu.read32(CFG_OFF)?;
    let old_ctl = gpu.read32(CTL_OFF)?;
    let old_cap = gpu.read32(CAP_OFF)?;
    let new_cfg = if write_cfg {
        match txini::rebar_cfg_value(old_cfg, selector) {
            Some(v) => Some(v),
            None => {
                info!("REBAR: REFUSED before write - CFG selector {selector} is outside 0..=15; zero writes");
                return Err(TxError::EInval);
            }
        }
    } else {
        None
    };
    info!(
        "REBAR: pre-write CYA 0x88724={old_cya:#010x} CFG 0x88dcc={old_cfg:#010x} \
         CAP 0x88bbc={old_cap:#010x} CTL 0x88bc0={old_ctl:#010x}"
    );

    // 1. CYA is intentionally NOT written: on 1f07 the host write is a
    //    no-op (reads back stock 0x08) and CFG+CAP+CTL completed the
    //    activation; skipping it removes an ineffective GPU write.
    info!(
        "REBAR: CYA 0x88724={old_cya:#010x} left untouched (1f07 host write is a no-op; \
         CFG/CAP/CTL readback is the verdict)"
    );

    // 2. CFG enable + selector (from the right-hand advertise field), read
    //    back enable|selector (reserved bits may be strap-dependent, so
    //    compare the architected key field). advertise=0 leaves CFG alone.
    if let Some(new_cfg) = new_cfg {
        gpu.write32(CFG_OFF, new_cfg);
        let rb_cfg = match gpu.read32(CFG_OFF) {
            Ok(v) => v,
            Err(e) => {
                restore_rebar_cfg_or_halt(gpu, false, 0, true, old_cfg, "CFG readback error");
                return Err(e);
            }
        };
        let cfg_key = txini::REBAR_CFG_ENABLE | selector;
        let cfg_ok = rb_cfg & (txini::REBAR_CFG_ENABLE | txini::REBAR_CFG_SEL_MASK) == cfg_key;
        info!(
            "REBAR: CFG 0x88dcc wrote {new_cfg:#010x} -> readback {rb_cfg:#010x} {}",
            if cfg_ok { "OK" } else { "MISMATCH" }
        );
        if !cfg_ok {
            restore_rebar_cfg_or_halt(gpu, false, 0, true, old_cfg, "CFG readback mismatch");
            return Err(TxError::EIO);
        }
    } else {
        info!("REBAR: CFG 0x88dcc left untouched (advertise field 0: that side is NOT written)");
    }

    // 3. Supported-mask guard after CFG has widened the offered list.
    let mask = match gpu.read32(CAP_OFF) {
        Ok(v) => v,
        Err(e) => {
            restore_rebar_cfg_or_halt(gpu, false, 0, write_cfg, old_cfg, "supported-mask read error");
            return Err(e);
        }
    };
    info!("REBAR: CAP 0x88bbc BAR1 supported mask {mask:#010x} ({} sizes advertised)", mask.count_ones());
    if write_sel && !rebar_mask_supports(mask, size_idx) {
        if crate::config::flag(crate::config::FlagArm::RebarForce) {
            info!(
                "REBAR: FORCE - supported-mask guard bypassed: size_idx {size_idx} ({} MiB) \
                 is not advertised in mask {mask:#010x} (bit {} clear); forcing the control \
                 write anyway (readback-green/handoff-dead risk accepted)",
                1u32 << size_idx,
                size_idx + 4
            );
        } else {
            info!(
                "REBAR: REFUSED before the control write - size_idx {size_idx} ({} MiB) is not \
                 advertised in the BAR1 mask {mask:#010x} (bit {} clear); CFG {}",
                1u32 << size_idx,
                size_idx + 4,
                if write_cfg { "restored" } else { "was untouched" }
            );
            restore_rebar_cfg_or_halt(gpu, false, 0, write_cfg, old_cfg, "supported-mask refusal");
            return Err(TxError::EInval);
        }
    }

    // 4. Control size select (same register/field as the XVE pair route).
    let mut rb_ctl = old_ctl;
    if write_sel {
        let new_ctl = (old_ctl & !SZ_MASK) | (size_idx << 8);
        info!("REBAR: CTL 0x88bc0 read {old_ctl:#010x} (pre-write)");
        gpu.write32(CTL_OFF, new_ctl);
        rb_ctl = match gpu.read32(CTL_OFF) {
            Ok(v) => v,
            Err(e) => {
                restore_rebar_cfg_or_halt(gpu, true, old_ctl, write_cfg, old_cfg, "control readback error");
                return Err(e);
            }
        };
        let ctl_ok = rb_ctl == new_ctl;
        info!(
            "REBAR: CTL 0x88bc0 wrote {new_ctl:#010x} (BAR1, size_idx {size_idx}) -> readback {rb_ctl:#010x} {}",
            if ctl_ok { "OK" } else { "MISMATCH" }
        );
        if !ctl_ok {
            restore_rebar_cfg_or_halt(gpu, true, old_ctl, write_cfg, old_cfg, "control readback mismatch");
            return Err(TxError::EIO);
        }
    } else {
        info!("REBAR: CTL 0x88bc0 left untouched (select 0: that side is NOT written)");
    }

    let mask2 = match gpu.read32(CAP_OFF) {
        Ok(v) => v,
        Err(e) => {
            restore_rebar_cfg_or_halt(gpu, write_sel, old_ctl, write_cfg, old_cfg, "final supported-mask read error");
            return Err(e);
        }
    };
    let final_note = if write_sel {
        alloc::format!("ctl {rb_ctl:#010x}")
    } else {
        alloc::format!("ctl untouched {old_ctl:#010x}")
    };
    info!(
        "REBAR: FINAL mask {mask:#010x} -> {mask2:#010x}, {final_note} \
         (cya_cfg route: CFG_selector={selector}, CYA left {old_cya:#010x}) - live \
         activation+selection handed to Windows boot enumeration"
    );
    Ok(())
}

/// Restore CFG/CONTROL after a partial CFG activation write. Restore order is
/// control -> CFG (reverse of the write order); CYA is never written on this
/// route. Any restore whose readback cannot be verified halts before Windows.
fn restore_rebar_cfg_or_halt(
    gpu: &TxGpu,
    wrote_ctl: bool,
    old_ctl: u32,
    wrote_cfg: bool,
    old_cfg: u32,
    why: &str,
) {
    const CFG_OFF: u32 = 0x0008_8dcc;
    const CTL_OFF: u32 = 0x0008_8bc0;
    let mut ok = true;
    if wrote_ctl {
        gpu.write32(CTL_OFF, old_ctl);
        let rb = gpu.read32(CTL_OFF).unwrap_or(0xffff_ffff);
        let ctl_ok = rb == old_ctl;
        info!(
            "REBAR: restored 0x88bc0={old_ctl:#010x} after {why} (readback {rb:#010x}) {}",
            if ctl_ok { "OK" } else { "MISMATCH" }
        );
        ok &= ctl_ok;
    }
    if wrote_cfg {
        gpu.write32(CFG_OFF, old_cfg);
        let rb = gpu.read32(CFG_OFF).unwrap_or(0xffff_ffff);
        let cfg_ok = rb == old_cfg;
        info!(
            "REBAR: restored 0x88dcc={old_cfg:#010x} after {why} (readback {rb:#010x}) {}",
            if cfg_ok { "OK" } else { "MISMATCH" }
        );
        ok &= cfg_ok;
    }
    if !ok {
        info!(
            "REBAR: CRITICAL - XVE CFG restore verification failed after {why}; halting without chain-load \
             (power off completely, boot normally without the stick; do NOT retry this session)"
        );
        crate::rebar_place::halt_unrecoverable();
    }
}

/// \tx-rebar rung with \\tx-rebar-ecam.txt - ECAM-direct route: the same
/// config registers through the memory-mapped ECAM region (MCFG, found by
/// walking RSDP->XSDT), bypassing BOTH the PciIo extended-config refusal and
/// the XVE MMIO page. Boot services are identity-mapped, so the ECAM
/// physical address is directly readable once located. NV_30_DXE's native
/// route is config space; this is that route without the PciIo filter.
/// Every access logged before the next; hang leaves the trail in the log.
pub fn run_rebar_ecam(pci: &PciIo, size_idx: u32, adv_field: u32) -> Result<(), TxError> {
    use uefi::table::cfg::ConfigTableEntry;
    let Some((seg, bus, dev, fun)) = pci.get_location() else {
        info!("REBAR-ECAM: target PciIo has no location - route unavailable");
        return Err(TxError::ENodev);
    };
    const FB_MASK: u32 = 0x0000_0f80;
    // CTRL[12:8] is five bits; mask 0x1f00 only (0x3f00 also cleared a
    // reserved bit).
    const SZ_MASK: u32 = 0x0000_1f00;
    let write_adv = adv_field != 0;
    let write_sel = size_idx != 0;
    let fb_val = 0x0000_0800 | (adv_field << 7); // bit11=enable, [10:7]=field

    info!("REBAR-ECAM: BEGIN (ECAM-direct config pair; size_idx {size_idx}, advertise field {adv_field})");
    // Legacy ECAM-direct route now performs the strict RSDP/XSDT/MCFG,
    // page-table and common-dword validation before its existing raw
    // ECAM implementation. Any mismatch refuses with zero writes.
    if let Err(why) = crate::config_access::ConfigAccess::open_ecam(pci) {
        info!("REBAR-ECAM: REFUSED before write - strict ECAM validation failed ({why}); zero writes");
        return Err(TxError::ENodev);
    }
    let mut rsdp: Option<u64> = None;
    uefi::system::with_config_table(|entries| {
        for entry in entries {
            if entry.guid == ConfigTableEntry::ACPI2_GUID {
                rsdp = Some(entry.address as u64);
            }
        }
    });
    let Some(rsdp) = rsdp else {
        info!("REBAR-ECAM: no ACPI2.0 config-table entry - no RSDP, route unavailable");
        return Err(TxError::ENodev);
    };
    if !crate::ultrafast() {
        info!("REBAR-ECAM: RSDP at {rsdp:#x}");
    }
    // RSDP v2: +24 XSDT address (u64). Check the pointer/length before
    // walking: a malformed table tree must fail closed, not fault firmware.
    if rsdp < 0x1000 || rsdp & 0xf != 0 {
        info!("REBAR-ECAM: implausible RSDP address {rsdp:#x} - route unavailable");
        return Err(TxError::ENodev);
    }
    let xsdt = unsafe { core::ptr::read_volatile((rsdp + 24) as *const u64) };
    if xsdt < 0x1000 || xsdt & 7 != 0 {
        info!("REBAR-ECAM: implausible XSDT address {xsdt:#x} - route unavailable");
        return Err(TxError::ENodev);
    }
    if !crate::ultrafast() {
        info!("REBAR-ECAM: XSDT at {xsdt:#x}");
    }
    // XSDT header: +4 length (u32), entries are u64 table pointers from +0x24.
    let xsdt_len = unsafe { core::ptr::read_volatile((xsdt + 4) as *const u32) } as usize;
    if !(36..=1024 * 1024).contains(&xsdt_len) {
        info!("REBAR-ECAM: implausible XSDT length {xsdt_len:#x} - route unavailable");
        return Err(TxError::ENodev);
    }
    let mut mcfg: Option<u64> = None;
    for i in 0..(xsdt_len - 36) / 8 {
        let addr = xsdt + 36 + (i as u64) * 8;
        let tbl = unsafe { core::ptr::read_volatile(addr as *const u64) };
        if tbl == 0 || tbl < 0x1000 || tbl & 3 != 0 {
            continue;
        }
        let sig = unsafe { core::ptr::read_volatile(tbl as *const [u8; 4]) };
        if &sig == b"MCFG" {
            mcfg = Some(tbl);
            if !crate::ultrafast() {
                info!("REBAR-ECAM: MCFG found at {tbl:#x}");
            }
            break;
        }
    }
    let Some(mcfg) = mcfg else {
        info!("REBAR-ECAM: no MCFG table in XSDT - route unavailable");
        return Err(TxError::ENodev);
    };
    // ACPI MCFG: 36-byte header, 8-byte reserved field, then 16-byte
    // allocation entries starting at +44. Entry layout: base_address u64
    // @+0, segment u16 @+8, start_bus u8 @+10, end_bus u8 @+11, reserved
    // u32 @+12. The previous +36 read the reserved field as an entry.
    let mcfg_len = unsafe { core::ptr::read_volatile((mcfg + 4) as *const u32) } as usize;
    if !(44..=1024 * 1024).contains(&mcfg_len) {
        info!("REBAR-ECAM: implausible MCFG length {mcfg_len:#x} - route unavailable");
        return Err(TxError::ENodev);
    }
    if bus > 255 || dev > 31 || fun > 7 {
        info!("REBAR-ECAM: invalid PCI location bus {bus} dev {dev} fn {fun} - route unavailable");
        return Err(TxError::ENodev);
    }
    let mut ecam: Option<(u64, u8)> = None;
    for i in 0..(mcfg_len - 44) / 16 {
        let e = mcfg + 44 + (i as u64) * 16;
        let base = unsafe { core::ptr::read_volatile(e as *const u64) };
        let eseg = unsafe { core::ptr::read_volatile((e + 8) as *const u16) };
        let sb = unsafe { core::ptr::read_volatile((e + 10) as *const u8) };
        let eb = unsafe { core::ptr::read_volatile((e + 11) as *const u8) };
        if !crate::ultrafast() {
            info!("REBAR-ECAM: MCFG entry {i}: base {base:#x}, segment {eseg}, bus {sb:02x}-{eb:02x}");
        }
        if ecam.is_none()
            && eseg as usize == seg
            && sb <= eb
            && (bus as u8) >= sb
            && (bus as u8) <= eb
            && base >= 0x1000
            && base & 0xf_ffff == 0
        {
            ecam = Some((base, sb));
        }
    }
    let Some((ecam, start_bus)) = ecam else {
        info!("REBAR-ECAM: no valid MCFG entry covers segment {seg} bus {bus} - route unavailable");
        return Err(TxError::ENodev);
    };
    if !crate::ultrafast() {
        info!("REBAR-ECAM: ECAM base {ecam:#x}, start_bus {start_bus:#04x}");
    }
    let dev_base = ecam
        + (((bus as u8 - start_bus) as u64) << 20)
        + ((dev as u64) << 15)
        + ((fun as u64) << 12);
    if !crate::ultrafast() {
        info!("REBAR-ECAM: device config at {dev_base:#x} (bus {bus} dev {dev} fn {fun})");
    }
    // Verify the target ECAM page really is this NVIDIA function before any
    // write: a wrong MCFG base must not turn the pair into a RAM write.
    let expected_id = pci.config_read_u32(0);
    let ecam_id = unsafe { core::ptr::read_volatile(dev_base as *const u32) };
    if expected_id & 0xffff != 0x10de || expected_id & 0xffff == 0xffff {
        info!("REBAR-ECAM: config-space vendor/device {expected_id:#010x} is not a valid NVIDIA function - route unavailable");
        return Err(TxError::ENodev);
    }
    if ecam_id != expected_id {
        info!("REBAR-ECAM: ECAM VID/DID mismatch at {dev_base:#x}: ECAM {ecam_id:#010x} vs PciIo {expected_id:#010x} - refusing to write");
        return Err(TxError::ENodev);
    }
    if !crate::ultrafast() {
        info!("REBAR-ECAM: ECAM VID/DID verified ({ecam_id:#010x})");
    }
    let rd = |off: u32| unsafe { core::ptr::read_volatile((dev_base + off as u64) as *const u32) };
    let wr = |off: u32, v: u32| unsafe { core::ptr::write_volatile((dev_base + off as u64) as *mut u32, v) };

    let bar1_lo = rd(0x14);
    let bar1_hi = rd(0x18);
    let bar1_base = ((bar1_hi as u64) << 32) | u64::from(bar1_lo & 0xffff_fff0);
    if !crate::ultrafast() {
        info!("REBAR-ECAM: BAR1 base {bar1_base:#x} (cfg 0x14={bar1_lo:#010x} 0x18={bar1_hi:#010x})");
    }
    let guard = rebar_guard_bars(pci);
    rebar_check_target(bar1_base, size_idx, &guard)?;

    let old_fb = rd(0x610);
    if !crate::ultrafast() {
        info!("REBAR-ECAM: cfg 0x610 read {old_fb:#010x} (pre-write)");
    }
    let new_fb = if write_adv { (old_fb & !FB_MASK) | fb_val } else { old_fb };
    if write_adv {
        wr(0x610, new_fb);
    }
    let rb_fb = rd(0x610);
    let fb_ok = rb_fb == new_fb;
    if !crate::ultrafast() {
        info!(
            "REBAR-ECAM: cfg 0x610 {} -> readback {rb_fb:#010x} {}",
            if write_adv { alloc::format!("wrote {new_fb:#010x}") } else { alloc::string::String::from("left untouched (adv=0)") },
            if write_adv { if fb_ok { "OK" } else { "MISMATCH" } } else { "n/a" }
        );
    }
    if write_adv && !fb_ok {
        restore_rebar_ecam_or_halt(dev_base, true, old_fb, false, 0, "advertisement readback mismatch");
        return Err(TxError::EIO);
    }
    let mask = rd(0xbbc);
    if !crate::ultrafast() {
        info!("REBAR-ECAM: cfg 0xbbc BAR1 supported mask {mask:#010x} ({} sizes)", mask.count_ones());
    }
    // Supported-mask guard before the control write (see the MMIO route):
    // a size the mask does not advertise cannot be decoded even though the
    // control readback would look green.
    if write_sel && !rebar_mask_supports(mask, size_idx) {
        if crate::config::flag(crate::config::FlagArm::RebarForce) {
            info!(
                "REBAR-ECAM: FORCE - supported-mask guard bypassed: size_idx {size_idx} ({} MiB) \
                 is not advertised in mask {mask:#010x} (bit {} clear); forcing the control \
                 write anyway (readback-green/handoff-dead risk accepted)",
                1u64 << size_idx.min(43),
                size_idx + 4
            );
        } else {
            info!(
                "REBAR-ECAM: REFUSED before the control write - size_idx {size_idx} ({} MiB) is \
                 not advertised in mask {mask:#010x} (bit {} clear); control left untouched",
                1u64 << size_idx.min(43),
                size_idx + 4
            );
            restore_rebar_ecam_or_halt(dev_base, write_adv, old_fb, false, 0, "supported-mask refusal");
            return Err(TxError::EInval);
        }
    }
    // target=0 (the ini "don't write the control side" spelling) makes the
    // ECAM route a claim+SBR-only round trip: the config 0xBC0 control is
    // the only write this route carries, so skipping it means verify-only.
    if !write_sel {
        info!("REBAR-ECAM: target=0 - cfg 0xbc0 control write SKIPPED (advertising still re-armed above; this route is verify-only for the control side)");
        let mask2 = rd(0xbbc);
        info!("REBAR-ECAM: FINAL mask {mask:#010x} -> {mask2:#010x}, ctl untouched");
        return Ok(());
    }
    let old_ctl = rd(0xbc0);
    if !crate::ultrafast() {
        info!("REBAR-ECAM: cfg 0xbc0 read {old_ctl:#010x} (pre-write)");
    }
    let new_ctl = (old_ctl & !SZ_MASK) | (size_idx << 8);
    wr(0xbc0, new_ctl);
    let rb_ctl = rd(0xbc0);
    let ctl_ok = rb_ctl == new_ctl;
    if !crate::ultrafast() {
        info!("REBAR-ECAM: cfg 0xbc0 wrote {new_ctl:#010x} (BAR1, size_idx {size_idx}) -> readback {rb_ctl:#010x} {}", if ctl_ok { "OK" } else { "MISMATCH" });
    }
    if !ctl_ok {
        restore_rebar_ecam_or_halt(dev_base, write_adv, old_fb, true, old_ctl, "control readback mismatch");
        return Err(TxError::EIO);
    }
    let mask2 = rd(0xbbc);
    info!("REBAR-ECAM: FINAL mask {mask:#010x} -> {mask2:#010x}, ctl {rb_ctl:#010x}");
    Ok(())
}

/// Turing config-space ReBAR override (`rebar_route = config`): config
/// `0x610` (FB size override) + `0xbbc` mask guard + `0xbc0` control through
/// `ConfigAccess` (PciIo extended config first, strict ECAM fallback). This
/// route never touches the BAR0 XVE page and is called without SBR.
pub fn run_rebar_config(pci: &PciIo, size_idx: u32, adv_field: u32) -> Result<(), TxError> {
    use crate::config_access::ConfigAccess;
    const FB_MASK: u32 = 0x0000_0f80;
    const SZ_MASK: u32 = 0x0000_1f00;
    let write_adv = adv_field != 0;
    let write_sel = size_idx != 0;
    let fb_val = 0x0000_0800 | (adv_field << 7);
    if adv_field > 15 {
        info!("REBAR-CONFIG: REFUSED before write - advertise field {adv_field} exceeds 4 bits; zero writes");
        return Err(TxError::EInval);
    }
    let access = match ConfigAccess::open(pci) {
        Ok(a) => a,
        Err(why) => {
            info!("REBAR-CONFIG: REFUSED before write - config transport unavailable ({why}); zero writes");
            return Err(TxError::ENodev);
        }
    };
    info!(
        "REBAR-CONFIG: BEGIN (config-space override route, transport {}; size_idx {}, advertise field {}; no BAR0 XVE, no SBR)",
        access.kind(),
        size_idx,
        adv_field
    );
    let Some(bar1_lo) = access.read_u32(0x14) else {
        info!("REBAR-CONFIG: REFUSED - BAR1 low config unreadable; zero writes");
        return Err(TxError::ENodev);
    };
    let Some(bar1_hi) = access.read_u32(0x18) else {
        info!("REBAR-CONFIG: REFUSED - BAR1 high config unreadable; zero writes");
        return Err(TxError::ENodev);
    };
    let bar1_base = (u64::from(bar1_hi) << 32) | u64::from(bar1_lo & 0xffff_fff0);
    if !crate::ultrafast() {
        info!("REBAR-CONFIG: BAR1 base {bar1_base:#x} (cfg 0x14={bar1_lo:#010x} 0x18={bar1_hi:#010x})");
    }
    let guard = rebar_guard_bars(pci);
    rebar_check_target(bar1_base, size_idx, &guard)?;

    let Some(old_fb) = access.read_u32(0x610) else {
        info!("REBAR-CONFIG: REFUSED - cfg 0x610 unreadable; zero writes");
        return Err(TxError::ENodev);
    };
    if !crate::ultrafast() {
        info!("REBAR-CONFIG: cfg 0x610 read {old_fb:#010x} (pre-write)");
    }
    let new_fb = if write_adv { (old_fb & !FB_MASK) | fb_val } else { old_fb };
    if write_adv {
        if !access.write_u32(0x610, new_fb) {
            info!("REBAR-CONFIG: cfg 0x610 write rejected");
            restore_rebar_config_or_halt(&access, true, old_fb, false, 0, "0x610 write rejected");
            return Err(TxError::EIO);
        }
    }
    let rb_fb = match access.read_u32(0x610) {
        Some(v) => v,
        None => {
            restore_rebar_config_or_halt(&access, write_adv, old_fb, false, 0, "0x610 readback error");
            return Err(TxError::EIO);
        }
    };
    let fb_ok = rb_fb == new_fb;
    if !crate::ultrafast() {
        info!(
            "REBAR-CONFIG: cfg 0x610 {} -> readback {rb_fb:#010x} {}",
            if write_adv { alloc::format!("wrote {new_fb:#010x}") } else { alloc::string::String::from("left untouched (adv=0)") },
            if write_adv { if fb_ok { "OK" } else { "MISMATCH" } } else { "n/a" }
        );
    }
    if write_adv && !fb_ok {
        restore_rebar_config_or_halt(&access, true, old_fb, false, 0, "advertisement readback mismatch");
        return Err(TxError::EIO);
    }
    let mask = match access.read_u32(0xbbc) {
        Some(v) => v,
        None => {
            restore_rebar_config_or_halt(&access, write_adv, old_fb, false, 0, "0xbbc read error");
            return Err(TxError::EIO);
        }
    };
    if !crate::ultrafast() {
        info!("REBAR-CONFIG: cfg 0xbbc BAR1 supported mask {mask:#010x} ({} sizes)", mask.count_ones());
    }
    if write_sel && !rebar_mask_supports(mask, size_idx) {
        if crate::config::flag(crate::config::FlagArm::RebarForce) {
            info!(
                "REBAR-CONFIG: FORCE - supported-mask guard bypassed: size_idx {size_idx} ({} MiB) is not advertised in mask {mask:#010x} (bit {} clear)",
                1u64 << size_idx.min(43),
                size_idx + 4
            );
        } else {
            info!(
                "REBAR-CONFIG: REFUSED before the control write - size_idx {size_idx} ({} MiB) is not advertised in mask {mask:#010x} (bit {} clear); control left untouched",
                1u64 << size_idx.min(43),
                size_idx + 4
            );
            restore_rebar_config_or_halt(&access, write_adv, old_fb, false, 0, "supported-mask refusal");
            return Err(TxError::EInval);
        }
    }
    if !write_sel {
        info!("REBAR-CONFIG: target=0 - cfg 0xbc0 control write skipped (advertise-only verify)");
        return Ok(());
    }
    let Some(old_ctl) = access.read_u32(0xbc0) else {
        restore_rebar_config_or_halt(&access, write_adv, old_fb, false, 0, "0xbc0 pre-read error");
        return Err(TxError::EIO);
    };
    if !crate::ultrafast() {
        info!("REBAR-CONFIG: cfg 0xbc0 read {old_ctl:#010x} (pre-write)");
    }
    let new_ctl = (old_ctl & !SZ_MASK) | (size_idx << 8);
    if !access.write_u32(0xbc0, new_ctl) {
        info!("REBAR-CONFIG: cfg 0xbc0 write rejected");
        restore_rebar_config_or_halt(&access, write_adv, old_fb, true, old_ctl, "0xbc0 write rejected");
        return Err(TxError::EIO);
    }
    let rb_ctl = match access.read_u32(0xbc0) {
        Some(v) => v,
        None => {
            restore_rebar_config_or_halt(&access, write_adv, old_fb, true, old_ctl, "0xbc0 readback error");
            return Err(TxError::EIO);
        }
    };
    let ctl_ok = rb_ctl == new_ctl;
    if !crate::ultrafast() {
        info!(
            "REBAR-CONFIG: cfg 0xbc0 wrote {new_ctl:#010x} (BAR1, size_idx {size_idx}) -> readback {rb_ctl:#010x} {}",
            if ctl_ok { "OK" } else { "MISMATCH" }
        );
    }
    if !ctl_ok {
        restore_rebar_config_or_halt(&access, write_adv, old_fb, true, old_ctl, "control readback mismatch");
        return Err(TxError::EIO);
    }
    let mask2 = match access.read_u32(0xbbc) {
        Some(v) => v,
        None => {
            restore_rebar_config_or_halt(&access, write_adv, old_fb, true, old_ctl, "final 0xbbc read error");
            return Err(TxError::EIO);
        }
    };
    if write_sel
        && !crate::config::flag(crate::config::FlagArm::RebarForce)
        && !rebar_mask_supports(mask2, size_idx)
    {
        info!(
            "REBAR-CONFIG: post-write mask {mask2:#010x} does not advertise size_idx {size_idx} (bit {} clear) - rolling back config override",
            size_idx + 4
        );
        restore_rebar_config_or_halt(
            &access,
            write_adv,
            old_fb,
            true,
            old_ctl,
            "post-write supported-mask mismatch",
        );
        return Err(TxError::EIO);
    }
    info!(
        "REBAR-CONFIG: FINAL mask {mask:#010x} -> {mask2:#010x}, ctl {rb_ctl:#010x} - config-space override verified"
    );
    if write_sel {
        let aperture = 1u64 << (size_idx + 20);
        if bar1_base != 0 {
            if let Some(far) = bar1_base
                .checked_add(aperture)
                .and_then(|end| end.checked_sub(4))
            {
                match crate::rebar_place::identity_mapped_writable(far) {
                    Ok(()) => info!(
                        "REBAR-CONFIG: post-pair far boundary {far:#x} page-table identity+writable OK (no MMIO write beyond VRAM issued; oversized BAR1 apertures can exceed VRAM)"
                    ),
                    Err(why) => info!(
                        "REBAR-CONFIG: note - post-pair far boundary {far:#x} page-table check: {why}; far MMIO not touched (ADR={bar1_base:#x} aperture={aperture:#x})"
                    ),
                }
            }
            if !crate::rebar_place::witness_vram_marker(bar1_base) {
                info!(
                    "REBAR-CONFIG: post-pair base marker verification FAILED at {bar1_base:#x} - restoring config override"
                );
                restore_rebar_config_or_halt(
                    &access,
                    write_adv,
                    old_fb,
                    true,
                    old_ctl,
                    "post-pair base marker verification failed",
                );
                return Err(TxError::EIO);
            }
            info!("REBAR-CONFIG: post-pair base marker verification PASS at {bar1_base:#x} (aperture {aperture:#x})");
        } else {
            info!(
                "REBAR-CONFIG: post-pair base marker skipped - BAR1 base is 0 (unassigned; Windows will place the advertised aperture)"
            );
        }
    }
    Ok(())
}

fn restore_rebar_config_or_halt(
    access: &crate::config_access::ConfigAccess<'_>,
    wrote_fb: bool,
    old_fb: u32,
    wrote_ctl: bool,
    old_ctl: u32,
    why: &str,
) {
    let mut ok = true;
    if wrote_ctl {
        if !access.write_u32(0xbc0, old_ctl) {
            ok = false;
        }
        let rb = access.read_u32(0xbc0);
        let ctl_ok = rb == Some(old_ctl);
        info!(
            "REBAR-CONFIG: restored cfg 0xbc0={old_ctl:#010x} after {why} (readback {}) {}",
            match rb { Some(v) => alloc::format!("{v:#010x}"), None => alloc::string::String::from("unreadable") },
            if ctl_ok { "OK" } else { "MISMATCH" }
        );
        ok &= ctl_ok;
    }
    if wrote_fb {
        if !access.write_u32(0x610, old_fb) {
            ok = false;
        }
        let rb = access.read_u32(0x610);
        let fb_ok = rb == Some(old_fb);
        info!(
            "REBAR-CONFIG: restored cfg 0x610={old_fb:#010x} after {why} (readback {}) {}",
            match rb { Some(v) => alloc::format!("{v:#010x}"), None => alloc::string::String::from("unreadable") },
            if fb_ok { "OK" } else { "MISMATCH" }
        );
        ok &= fb_ok;
    }
    if !ok {
        info!(
            "REBAR-CONFIG: CRITICAL - config restore verification failed after {why}; halting without chain-load (power off completely, boot normally without the stick; do NOT retry this session)"
        );
        crate::rebar_place::halt_unrecoverable();
    }
}

/// ECAM twin of `restore_rebar_mmio_or_halt`: restore the config-space XVE
/// pair after a partial write and halt when the restore readback cannot be
/// verified.
fn restore_rebar_ecam_or_halt(
    dev_base: u64,
    wrote_fb: bool,
    old_fb: u32,
    wrote_ctl: bool,
    old_ctl: u32,
    why: &str,
) {
    let rd = |off: u32| unsafe { core::ptr::read_volatile((dev_base + off as u64) as *const u32) };
    let wr = |off: u32, v: u32| unsafe { core::ptr::write_volatile((dev_base + off as u64) as *mut u32, v) };
    let mut ok = true;
    if wrote_ctl {
        wr(0xbc0, old_ctl);
        let rb = rd(0xbc0);
        let ctl_ok = rb == old_ctl;
        info!(
            "REBAR-ECAM: restored cfg 0xbc0={old_ctl:#010x} after {why} (readback {rb:#010x}) {}",
            if ctl_ok { "OK" } else { "MISMATCH" }
        );
        ok &= ctl_ok;
    }
    if wrote_fb {
        wr(0x610, old_fb);
        let rb = rd(0x610);
        let fb_ok = rb == old_fb;
        info!(
            "REBAR-ECAM: restored cfg 0x610={old_fb:#010x} after {why} (readback {rb:#010x}) {}",
            if fb_ok { "OK" } else { "MISMATCH" }
        );
        ok &= fb_ok;
    }
    if !ok {
        info!(
            "REBAR-ECAM: CRITICAL - XVE restore verification failed after {why}; halting without chain-load              (power off completely, boot normally without the stick; do NOT retry this session)"
        );
        crate::rebar_place::halt_unrecoverable();
    }
}

/// \tx-rebar-scan.txt (2026-11-24 bench question: "can the advertisement go
/// past 32G? 4090-48G wants >=64G"): map the 0x610 FB-override field encoding
/// and probe whether the ReBAR supported-mask register itself is host
/// writable, both inside the claim(+SBR) window. The field at bits[10:7] is
/// 4 bits wide; value 9 (=0xC80) is the NV_30_DXE constant that opens 10
/// sizes topping at idx15=32G. Values 0..15 swept with the mask read after
/// each - if any value opens bits >=20 (64G+), the advertisement extends.
/// The cap-mirror (0x88bbc) has only ever been read - one write probe tells
/// whether the advertisement is directly host-controllable (in which case
/// the size ceiling is the cap format's bit23=512G, not the field's).
/// Read-only wrt the BAR assignment; everything washes at the next reset.
pub fn run_rebar_fieldscan(gpu: &TxGpu) -> bool {
    const FB_OFF: u32 = 0x0008_8610;
    const CAP_OFF: u32 = 0x0008_8bbc;
    let old_fb = match gpu.read32(FB_OFF) {
        Ok(v) => v,
        Err(e) => {
            info!("REBAR-SCAN: pre-read 0x88610 failed ({e:?}) - aborting sweep with zero writes");
            return false;
        }
    };
    let old_mask = match gpu.read32(CAP_OFF) {
        Ok(v) => v,
        Err(e) => {
            info!("REBAR-SCAN: pre-read 0x88bbc failed ({e:?}) - aborting sweep with zero writes");
            return false;
        }
    };
    info!("REBAR-SCAN: pre-state 0x88610={old_fb:#010x} 0x88bbc={old_mask:#010x} (saved for restore)");
    info!("REBAR-SCAN: 0x610 field[10:7] sweep (bit11=enable), mask read after each value");
    for v in 0..16u32 {
        let val = 0x800 | (v << 7);
        gpu.write32(FB_OFF, val);
        let fb = gpu.read32(FB_OFF).unwrap_or(0xffff_ffff);
        let mask = gpu.read32(CAP_OFF).unwrap_or(0xffff_ffff);
        let max_idx = 31i32 - mask.leading_zeros() as i32 - 4;
        info!(
            "REBAR-SCAN: field {v:2} -> 0x88610 {fb:#010x}, mask {mask:#010x} ({} sizes, top size_idx {max_idx})",
            mask.count_ones()
        );
    }
    let m0 = gpu.read32(CAP_OFF).unwrap_or(0xffff_ffff);
    gpu.write32(CAP_OFF, m0 | 0x0030_0000);
    let m1 = gpu.read32(CAP_OFF).unwrap_or(0xffff_ffff);
    info!(
        "REBAR-SCAN: cap-mirror write probe {m0:#010x} -> |0x300000 (bits 20/21 = 64G/128G) -> readback {m1:#010x} {}",
        if m1 == m0 | 0x0030_0000 { "WRITABLE - advertisement is host-controllable" } else { "read-only (dropped)" }
    );
    // Restore both registers to the pre-scan values and verify. A restore
    // that cannot be verified halts before chain-load.
    gpu.write32(CAP_OFF, old_mask);
    let mask_rb = gpu.read32(CAP_OFF).unwrap_or(0xffff_ffff);
    let mask_ok = mask_rb == old_mask;
    info!(
        "REBAR-SCAN: restored 0x88bbc={old_mask:#010x} (readback {mask_rb:#010x}) {}",
        if mask_ok { "OK" } else { "MISMATCH" }
    );
    gpu.write32(FB_OFF, old_fb);
    let fb_rb = gpu.read32(FB_OFF).unwrap_or(0xffff_ffff);
    let fb_ok = fb_rb == old_fb;
    info!(
        "REBAR-SCAN: restored 0x88610={old_fb:#010x} (readback {fb_rb:#010x}) {}",
        if fb_ok { "OK" } else { "MISMATCH" }
    );
    if !mask_ok || !fb_ok {
        info!(
            "REBAR-SCAN: CRITICAL - restore verification failed; halting without chain-load \
             (power off completely, boot normally without the stick; do NOT retry this session)"
        );
        crate::rebar_place::halt_unrecoverable();
    }
    true
}

/// Last observable state before the chain-load, in one line. Everything the
/// Windows side will later read back is logged here so the two records can be
/// compared directly (a mismatch after boot localizes the consumer that undid
/// the writes - driver reinit, rail cut, or nothing at all).
pub fn handoff_out(pci: &crate::pci::PciIo) {
    // #170 diag (D): every error/abort path lands here with the mirror still
    // muted from the detach; re-enable before the verdict lines so the
    // failure is visible (the probe line is the unmute site's own report).
    if crate::logging::console_muted() {
        crate::logging::unmute_console();
        if crate::logging::auto_console_muted() {
            info!("CONSOLE: mirror stays off at handoff (CONSOLE-AUTO latched; log continues on disk)");
        } else {
            info!("CONSOLE: mirror re-enabled at handoff (detach path did not reconnect)");
        }
    }
    let rd = |off: u32| pci.bar_read_u32(0, off as u64);
    let (ss0, ss1) = (rd(regs::FEAT_SS0), rd(regs::FEAT_SS1));
    let readout = rd(regs::FEAT_READOUT_1);
    let plm = rd(regs::FEAT_PLM);
    // Turing's FEAT block lives at 0x4096xx - the GA10x/Ada reads above hit
    // a different block there, so log the Turing quadruple too (readout at
    // 0x409668, issue #42: ssdiag prints this from Windows; the EFI side
    // needs the same value for the before/after comparison).
    let (tss0, tss1, tplm, treadout) = (
        rd(crate::tx_booter::TU10X_FEAT_SS0),
        rd(crate::tx_booter::TU10X_FEAT_SS1),
        rd(crate::tx_booter::TU10X_FEAT_PLM),
        rd(crate::tx_booter::TU10X_FEAT_READOUT),
    );
    let wpr_hi = rd(regs::WPR2_HI);
    // Canary pair (issue #164 triage): WPR2 is the one register the booter
    // itself wrote this boot (the staging window). If WPR2_LO still carries
    // the booter's window base in the OS while the FEAT block reverted, the
    // chip was never reset and the FEAT change was a *write*; if both are
    // gone, a reset/power-removal happened. Read-only, logged next to the
    // FEAT values so the two always travel together in the report.
    let wpr_lo = rd(regs::WPR2_LO);
    // Reset canary: armed after the FLR, so a cleared scratch pair here (with
    // the FEAT values still right) is a reset we did not perform - the case
    // that points at the platform, not the Windows driver pass. The canary
    // rides in EVERY profile now (ultrafast included - the pair costs two
    // writes and two reads); an operator who genuinely wants it gone uses
    // the explicit \tx-no-canary.txt opt-out.
    let (a, b) = (rd(regs::CANARY_A), rd(regs::CANARY_B));
    let can_field = alloc::format!("{}({a:#010x}/{b:#010x})", canary_verdict(a, b));
    let (pmcsr, dstate) = match pci.pm_cap() {
        Some(cap) => {
            let v = pci.pmcsr(cap);
            (v, v & 0x3)
        }
        None => (0u16, 0xffu16),
    };
    // Family-tagged booleans (Catnip's #120 audit): tu10x_unlock reads the
    // Turing cluster, the other three read the GA10x/Ada block - on a
    // Turing card the 0x823xxx reads are structurally badf5040, so the
    // untagged booleans read as a verdict they cannot express (issue #102
    // chased a nonexistent EFI-side failure on exactly this shape).
    let (ga_prefix, tu_prefix) = ("ga/ada:", "tu10x:");
    info!(
        "HANDOFF-OUT: ss0={ss0:#010x} ss1={ss1:#x} readout1={readout:#010x} feat_plm={plm:#010x} wpr2_lo={wpr_lo:#010x} wpr2_hi={wpr_hi:#x} canary={can_field} pmcsr={pmcsr:#06x} dstate=D{dstate} | tu10x: plm={tplm:#010x} ss0={tss0:#010x} ss1={tss1:#010x} readout={treadout:#010x} | {tu_prefix}unlock={} {ga_prefix}ss0_unlock={} ss1_unlock={} plm_open={}",
        // Relock-aware (issues #12/#14): the shipped tu10x chain closes the
        // PLM gate after the SS writes (open -> write -> close), so the
        // success shape is the SS override persisted behind a closed gate -
        // plm_open is reported separately, and a still-open PLM (0xffffffff)
        // is covered here too since the SS reads are the same predicate.
        tss0 == crate::tx_booter::SS0_UNLOCK && tss1 == crate::tx_booter::SS1_UNLOCK,
        ss0 == crate::tx_booter::SS0_UNLOCK,
        ss1 == crate::tx_booter::SS1_UNLOCK,
        plm == 0xffff_ffff,
    );
}

/// Emergency FLR on any transaction failure: wipes every half-state we may
/// have left (engine resets, BCR switches, full DMA queues, SEC bit state)
/// so the Windows driver receives a cold-boot-equivalent card. TOTORONG's
/// unconditional end-of-transaction FLR serves the same purpose.
#[cfg(feature = "tx")]
pub fn emergency_flr(pci: &crate::pci::PciIo) -> bool {
    let ok = flr_once(pci);
    if !ok {
        info!("EMERGENCY-FLR: UNVERIFIED - treat this card as not reset; a full power cycle is required before the next attempt");
    }
    ok
}
