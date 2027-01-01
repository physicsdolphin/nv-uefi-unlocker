//! Turing TU116/TU117 (GTX 16 series + CMP 30HX) standard volatile
//! PCIe Gen3 / SM-speed fuse-shadow host phase — pure logic, no UEFI calls.
//! Kept host-testable: `sim/tests/tu11x_fuse.rs` includes this file verbatim
//! via `#[path]`.
//!
//! Behavior port of the downstream `cmp30hx-unlocker` (`loader/src/gen3_tu116.rs`,
//! 2026-12-29 analysis) and `Cyridd/cmpunlocker` `core/src/gen3.rs` to
//! GPL-2.0-only, independent Rust implementation. The standard TU11x payload
//! (`56e5addb…`, falcgen `--gate four-d27`) opens four PLM gates:
//! DEBUGCTRL_PLM (0x0210e0), FLOORSWEEP_PLM (0x0210dc), XVE_B_PLM (0x088ab4)
//! and XP3G_PLM0 (0x08e1b0). This host stage then:
//!   - snapshots the 960 fuse shadows (0x021100..0x021fff);
//!   - re-senses Row 0/1 with DEBUGCTRL.SENSE_ZERO (0x20) and
//!     CMD_SENSE_CTRL (FUSE_CTRL=3);
//!   - sets EN_SW_OVERRIDE=1 and restores every non-masked readable shadow;
//!   - clears the three Gen3 disable shadows and the seven
//!     OPT_SM_SPEED_SELECT_* shadows;
//!   - verifies EN_SW_OVERRIDE / Gen3 disables / SM speed / PRIV_SEC_EN /
//!     GSP_DEBUG_DIS / SCP production mode / FUSE_WDATA=0 by read-back;
//!   - applies the XVE/XP Gen3 policy and GPU + upstream-port LnkCtl2 TLS=3;
//!   - leaves all four PLM gates OPEN (project keep-open default, like the
//!     20-series/30-series chains; no gate-close writes are issued) and
//!     verifies Gen3 capability (LCAP/LCAP2) by read-back.
//!
//! Post-FLR (`post_flr_verify`): the clean post-Gen3 FLR is the acceptance
//! mechanism (same shape as 30-series: it wipes FWSEC/Booter/WPR2 residue
//! before Windows while the volatile fuse-shadow override persists). Reads
//! the shadow state, gate values, policy and Gen3 capability after the FLR;
//! re-applies the XVE/XP policy + TLS (FLR resets those non-fuse latches) and
//! verifies capability. Gate state is logged, not required to be closed.
//!
//! Safety invariants (project constitution):
//! - `FUSE_WDATA` (0x02100c) is never written and `CMD_WRITE` is never
//!   issued; all fuse changes are volatile software-shadow overrides.
//! - Every write is followed by a read-back; read-back is the only verdict.
//! - No OTP/NVRAM/VBIOS writes; no DEVID swap; no TPC/TTU/media changes in
//!   this standard cut.
#![allow(dead_code)]

pub const PAYLOAD_BYTES: usize = 0xFA00;

/// TU116/TU117 die IDs accepted by the preflight (`PMC_BOOT_0[31:20]`):
/// TU116 = 0x168 (CMP 30HX, GTX 1660/1660 SUPER), TU117 = 0x167
/// (GTX 1650/1650 SUPER). Covers the full tu11x family routed by the loader.
pub const TU116_DIE_ID: u32 = 0x168;
pub const TU117_DIE_ID: u32 = 0x167;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Gate {
    pub addr: u32,
    pub name: &'static str,
}

/// The four gates opened by the standard `56e5addb…` payload. Order matches
/// the downstream preflight/post-booter logging order.
pub const GATE_COUNT: usize = 4;
pub const GATES: [Gate; GATE_COUNT] = [
    Gate {
        addr: 0x0002_10e0,
        name: "DEBUGCTRL_PLM",
    },
    Gate {
        addr: 0x0002_10dc,
        name: "FLOORSWEEP_PLM",
    },
    Gate {
        addr: 0x0008_8ab4,
        name: "XVE_B_PLM",
    },
    Gate {
        addr: 0x0008_e1b0,
        name: "XP3G_PLM0",
    },
];

pub const GATE_CANONICAL_CLOSED: u32 = 0xffff_ff8f;

pub const FUSE_SHADOW_START: u32 = 0x0002_1100;
pub const FUSE_SHADOW_COUNT: usize = (0x0002_2000usize - FUSE_SHADOW_START as usize) / 4;

pub const FUSE_CTRL: u32 = 0x0002_1000;
pub const FUSE_WDATA: u32 = 0x0002_100c;
pub const FUSE_EN_SW_OVERRIDE: u32 = 0x0002_1040;
pub const FUSE_DEBUGCTRL: u32 = 0x0002_1060;
pub const FUSE_OPT_DISABLE_GEN3_SPEED: u32 = 0x0002_1250;
pub const FUSE_OPT_PRIV_SEC_EN: u32 = 0x0002_1434;
pub const FUSE_OPT_PCIE_BOOT_GEN23_DIS: u32 = 0x0002_157c;
pub const FUSE_OPT_PCIE_BOOT_GEN3_DIS: u32 = 0x0002_1580;
pub const FUSE_OPT_GSP_DEBUG_DIS: u32 = 0x0002_174c;
pub const FUSE_OPT_SM_SPEED_SELECT_START: u32 = 0x0002_17d4;
pub const FUSE_OPT_SM_SPEED_SELECT_COUNT: usize = 7;

pub const XVE_LINK_CAP: u32 = 0x0008_8084;
pub const XVE_LINK_CAP2: u32 = 0x0008_80a4;
pub const XVE_PRIV_MISC1: u32 = 0x0008_841c;
pub const XVE_VSEC_DEVICE: u32 = 0x0008_860c;
pub const XVE_VSEC_HIERARCHY: u32 = 0x0008_8610;
pub const XP_LINK_CFG0: u32 = 0x0008_c040;
pub const XP_PL_LINK_RATE: u32 = 0x0008_c1c0;
pub const XP_PL_CYA0: u32 = 0x0008_c2c0;
pub const XP3G_STATUS0: u32 = 0x0008_e100;
pub const XP3G_OVR0: u32 = 0x0008_e110;
pub const XP3G_VAL0: u32 = 0x0008_e120;

pub const SEC2_SCP_CTL_STAT: u32 = 0x0084_0408;
pub const GSP_SCP_CTL_STAT: u32 = 0x0011_0408;
pub const SCP_CTL_STAT_DEBUG_MODE: u32 = 1 << 20;

pub const FUSE_DEBUGCTRL_SENSE_ZERO: u32 = 0x20;
pub const FUSE_CTRL_CMD_SENSE_CTRL: u32 = 3;
pub const FUSE_CTRL_CMD_MASK: u32 = 3;
pub const FUSE_CTRL_STATE_MASK: u32 = 0x1f << 16;
pub const FUSE_CTRL_STATE_IDLE: u32 = 4 << 16;

pub fn poison(v: u32) -> bool {
    (v & 0xffff_0000) == 0xbadf_0000
}

pub fn bad(v: u32) -> bool {
    v == u32::MAX || poison(v)
}

pub fn gate_open(v: u32) -> bool {
    !poison(v) && (v & 0x10) != 0
}

pub fn gate_closed(v: u32) -> bool {
    v != u32::MAX && !poison(v) && (v & 0x10) == 0
}

pub fn all_gates_open(values: &[u32; GATE_COUNT]) -> bool {
    values.iter().all(|&v| gate_open(v))
}

pub fn die_ok(boot0: u32) -> bool {
    if bad(boot0) {
        return false;
    }
    matches!((boot0 >> 20) & 0x1ff, TU116_DIE_ID | TU117_DIE_ID)
}

// ---------------------------------------------------------------------------
// IO traits (implemented by the loader adapter and the host test fake)
// ---------------------------------------------------------------------------

pub trait MmioIo {
    fn read32(&mut self, offset: u32) -> u32;
    fn write32(&mut self, offset: u32, value: u32);
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PciTarget {
    Gpu,
    UpstreamPort,
}

pub trait HostIo: MmioIo {
    /// One DWORD config-space read; `u32::MAX` means unavailable/unreadable.
    fn config_read(&mut self, target: PciTarget, offset: u8) -> u32;
    /// True control WORD write (never touches the adjacent W1C status WORD).
    fn config_write16(&mut self, target: PciTarget, offset: u8, value: u16) -> bool;
    fn delay_us(&mut self, microseconds: u32);
}

// ---------------------------------------------------------------------------
// Fuse-controller command helper
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
pub struct SenseTrace {
    pub ctrl_after_cmd: u32,
    pub ctrl_at_idle: u32,
    pub saw_nonidle: bool,
    pub polls: u32,
    pub exit_wdata: u32,
}

fn fuse_sense_ctrl_at(
    io: &mut impl HostIo,
    fuse_ctrl: u32,
    fuse_wdata: u32,
) -> (Result<(), Error>, SenseTrace) {
    let mut trace = SenseTrace::default();
    if io.read32(fuse_wdata) != 0 {
        return (Err(Error::WdataNonZero), trace);
    }
    io.write32(fuse_ctrl, FUSE_CTRL_CMD_SENSE_CTRL);
    for i in 0..5000u32 {
        let ctrl = io.read32(fuse_ctrl);
        trace.polls = i + 1;
        if i == 0 {
            trace.ctrl_after_cmd = ctrl;
        }
        if bad(ctrl) {
            io.write32(fuse_ctrl, 0);
            return (Err(Error::SenseFailed), trace);
        }
        let idle = (ctrl & FUSE_CTRL_STATE_MASK) == FUSE_CTRL_STATE_IDLE
            && (ctrl & FUSE_CTRL_CMD_MASK) == 0;
        if !idle {
            trace.saw_nonidle = true;
        }
        // Six-poll grace: never accept the stale pre-command IDLE read.
        if i >= 5 && idle {
            trace.ctrl_at_idle = ctrl;
            io.write32(fuse_ctrl, 0);
            let w = io.read32(fuse_wdata);
            trace.exit_wdata = w;
            if w != 0 {
                return (Err(Error::WdataNonZero), trace);
            }
            return (Ok(()), trace);
        }
        io.delay_us(10);
    }
    io.write32(fuse_ctrl, 0);
    (Err(Error::SenseTimeout), trace)
}

// ---------------------------------------------------------------------------
// PCIe capability / TLS helpers
// ---------------------------------------------------------------------------

fn pcie_cap_offset(io: &mut impl HostIo, target: PciTarget) -> Option<u8> {
    let cap_ptr = io.config_read(target, 0x34);
    if cap_ptr == u32::MAX {
        return None;
    }
    let mut offset = (cap_ptr & 0xff) as u8;
    let mut seen = 0u64;
    for _ in 0..48 {
        if offset == 0 {
            break;
        }
        if !(0x40..=0xfc).contains(&offset) || offset & 3 != 0 {
            return None;
        }
        let bit = 1u64 << (offset / 4);
        if seen & bit != 0 {
            return None;
        }
        seen |= bit;
        let header = io.config_read(target, offset);
        if header == u32::MAX {
            return None;
        }
        if header & 0xff == 0x10 {
            if offset > 0xcc || ((header >> 16) & 0xf) < 2 {
                return None;
            }
            return Some(offset);
        }
        offset = ((header >> 8) & 0xff) as u8;
    }
    None
}

fn seed_tls_gen3(
    io: &mut impl HostIo,
    target: PciTarget,
    cap: u8,
    require_port_gen3: bool,
) -> bool {
    if require_port_gen3 {
        let lcap = io.config_read(target, cap + 0x0c);
        let lcap2 = io.config_read(target, cap + 0x2c);
        if lcap == u32::MAX
            || lcap2 == u32::MAX
            || (lcap & 0xf) < 3
            || (lcap2 & 0x8) == 0
        {
            return false;
        }
    }
    let ctl2_dw = io.config_read(target, cap + 0x30);
    if ctl2_dw == u32::MAX {
        return false;
    }
    let old = ctl2_dw as u16;
    if old & 0x410 != 0 {
        return false;
    }
    if old & 0xf == 3 {
        return true;
    }
    let wanted = (old & !0xf) | 3;
    if !io.config_write16(target, cap + 0x30, wanted) {
        return false;
    }
    // Read-back is the verdict (constitution §1).
    let back = io.config_read(target, cap + 0x30);
    back != u32::MAX && ((back as u16) & 0xf) == 3
}

fn seed_tls_both(io: &mut impl HostIo, gpu_tls: &mut bool, port_tls: &mut bool) {
    *gpu_tls = match pcie_cap_offset(io, PciTarget::Gpu) {
        Some(cap) => seed_tls_gen3(io, PciTarget::Gpu, cap, false),
        None => false,
    };
    *port_tls = match pcie_cap_offset(io, PciTarget::UpstreamPort) {
        Some(cap) => seed_tls_gen3(io, PciTarget::UpstreamPort, cap, true),
        None => false,
    };
}

// ---------------------------------------------------------------------------
// Error / report types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Preflight,
    WdataNonZero,
    SenseFailed,
    SenseTimeout,
    ShadowVerify,
    PolicyUnreadable,
    CapabilityNotPersistent,
    PostFlrState,
}

impl Error {
    pub const fn checkpoint(self) -> &'static str {
        match self {
            Error::Preflight => {
                "preflight: TU116/TU117 PMC_BOOT_0 die, four gates open, FUSE_CTRL IDLE+CMD=0, DEBUGCTRL readable, FUSE_WDATA=0"
            }
            Error::WdataNonZero => "FUSE_WDATA(0x02100c) nonzero - refusing (no OTP writes)",
            Error::SenseFailed => "FUSE_CTRL read badf during CMD_SENSE_CTRL",
            Error::SenseTimeout => "FUSE_CTRL did not return to IDLE within 5000 polls",
            Error::ShadowVerify => {
                "shadow read-back: EN_SW_OVERRIDE/Gen3 disables/SM_SPEED_SELECT/PRIV_SEC_EN/GSP_DEBUG_DIS/SCP mode"
            }
            Error::PolicyUnreadable => "Gen3 XVE/XP policy register unreadable (badf/all-ones)",
            Error::CapabilityNotPersistent => "XVE LCAP/LCAP2 not Gen3-capable",
            Error::PostFlrState => {
                "post-FLR fuse-shadow/Gen3 capability state verification failed"
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Report {
    pub result: Result<(), Error>,
    pub shadows_restored: u32,
    pub shadow_restore_failed: u32,
    pub changed_shadows: u32,
    pub en_sw: u32,
    pub disable_gen3: u32,
    pub boot_gen23_dis: u32,
    pub boot_gen3_dis: u32,
    pub sm_speed_select_or: u32,
    pub priv_sec_en: u32,
    pub gsp_dbg_dis: u32,
    pub sec2_scp: u32,
    pub gsp_scp: u32,
    pub wdata: u32,
    pub lcap: u32,
    pub lcap2: u32,
    pub vsec: u32,
    pub xp0: u32,
    pub gpu_tls_set: bool,
    pub port_tls_set: bool,
    pub gates: [u32; GATE_COUNT],
    pub en_sw_error_restored: Option<bool>,
}

const REPORT_INIT: Report = Report {
    result: Ok(()),
    shadows_restored: 0,
    shadow_restore_failed: 0,
    changed_shadows: 0,
    en_sw: 0,
    disable_gen3: 0,
    boot_gen23_dis: 0,
    boot_gen3_dis: 0,
    sm_speed_select_or: 0,
    priv_sec_en: 0,
    gsp_dbg_dis: 0,
    sec2_scp: 0,
    gsp_scp: 0,
    wdata: 0,
    lcap: 0,
    lcap2: 0,
    vsec: 0,
    xp0: 0,
    gpu_tls_set: false,
    port_tls_set: false,
    gates: [0; GATE_COUNT],
    en_sw_error_restored: None,
};

/// One masked shadow offset: restored loop skips it, then writes 0.
pub fn is_masked_shadow(offset: u32) -> bool {
    offset == FUSE_OPT_DISABLE_GEN3_SPEED
        || offset == FUSE_OPT_PCIE_BOOT_GEN23_DIS
        || offset == FUSE_OPT_PCIE_BOOT_GEN3_DIS
        || (offset >= FUSE_OPT_SM_SPEED_SELECT_START
            && offset
                < FUSE_OPT_SM_SPEED_SELECT_START
                    + (FUSE_OPT_SM_SPEED_SELECT_COUNT as u32) * 4)
}

fn read_sm_speed_or(io: &mut impl MmioIo) -> u32 {
    let mut or = 0u32;
    for index in 0..FUSE_OPT_SM_SPEED_SELECT_COUNT as u32 {
        or |= io.read32(FUSE_OPT_SM_SPEED_SELECT_START + index * 4);
    }
    or
}

fn shadows_ok_values(
    en_sw: u32,
    disable_gen3: u32,
    boot_gen23_dis: u32,
    boot_gen3_dis: u32,
    sm_speed_select_or: u32,
    priv_sec_en: u32,
    gsp_dbg_dis: u32,
    sec2_scp: u32,
    gsp_scp: u32,
    wdata: u32,
) -> bool {
    wdata == 0
        && en_sw == 1
        && disable_gen3 == 0
        && boot_gen23_dis == 0
        && boot_gen3_dis == 0
        && sm_speed_select_or == 0
        && priv_sec_en == 1
        && gsp_dbg_dis == 1
        && !bad(sec2_scp)
        && !bad(gsp_scp)
        && (sec2_scp & SCP_CTL_STAT_DEBUG_MODE) == 0
        && (gsp_scp & SCP_CTL_STAT_DEBUG_MODE) == 0
}

fn shadows_ok(report: &Report) -> bool {
    shadows_ok_values(
        report.en_sw,
        report.disable_gen3,
        report.boot_gen23_dis,
        report.boot_gen3_dis,
        report.sm_speed_select_or,
        report.priv_sec_en,
        report.gsp_dbg_dis,
        report.sec2_scp,
        report.gsp_scp,
        report.wdata,
    )
}

fn shadows_ok_post(report: &PostFlrReport) -> bool {
    shadows_ok_values(
        report.en_sw,
        report.disable_gen3,
        report.boot_gen23_dis,
        report.boot_gen3_dis,
        report.sm_speed_select_or,
        report.priv_sec_en,
        report.gsp_dbg_dis,
        report.sec2_scp,
        report.gsp_scp,
        report.wdata,
    )
}

fn capability_ok(lcap: u32, lcap2: u32) -> bool {
    !bad(lcap) && !bad(lcap2) && (lcap & 0xf) >= 3 && (lcap2 & 0x8) != 0
}

fn read_shadow_state(io: &mut impl MmioIo, report: &mut Report) {
    report.en_sw = io.read32(FUSE_EN_SW_OVERRIDE);
    report.disable_gen3 = io.read32(FUSE_OPT_DISABLE_GEN3_SPEED);
    report.boot_gen23_dis = io.read32(FUSE_OPT_PCIE_BOOT_GEN23_DIS);
    report.boot_gen3_dis = io.read32(FUSE_OPT_PCIE_BOOT_GEN3_DIS);
    report.sm_speed_select_or = read_sm_speed_or(io);
    report.priv_sec_en = io.read32(FUSE_OPT_PRIV_SEC_EN);
    report.gsp_dbg_dis = io.read32(FUSE_OPT_GSP_DEBUG_DIS);
    report.sec2_scp = io.read32(SEC2_SCP_CTL_STAT);
    report.gsp_scp = io.read32(GSP_SCP_CTL_STAT);
    report.wdata = io.read32(FUSE_WDATA);
}

fn read_shadow_state_post(io: &mut impl MmioIo, report: &mut PostFlrReport) {
    report.en_sw = io.read32(FUSE_EN_SW_OVERRIDE);
    report.disable_gen3 = io.read32(FUSE_OPT_DISABLE_GEN3_SPEED);
    report.boot_gen23_dis = io.read32(FUSE_OPT_PCIE_BOOT_GEN23_DIS);
    report.boot_gen3_dis = io.read32(FUSE_OPT_PCIE_BOOT_GEN3_DIS);
    report.sm_speed_select_or = read_sm_speed_or(io);
    report.priv_sec_en = io.read32(FUSE_OPT_PRIV_SEC_EN);
    report.gsp_dbg_dis = io.read32(FUSE_OPT_GSP_DEBUG_DIS);
    report.sec2_scp = io.read32(SEC2_SCP_CTL_STAT);
    report.gsp_scp = io.read32(GSP_SCP_CTL_STAT);
    report.wdata = io.read32(FUSE_WDATA);
}

fn read_caps(io: &mut impl MmioIo, report: &mut Report) {
    report.lcap = io.read32(XVE_LINK_CAP);
    report.lcap2 = io.read32(XVE_LINK_CAP2);
    report.vsec = io.read32(XVE_VSEC_DEVICE);
    report.xp0 = io.read32(XP3G_STATUS0);
}

fn read_caps_post(io: &mut impl MmioIo, report: &mut PostFlrReport) {
    report.lcap_after = io.read32(XVE_LINK_CAP);
    report.lcap2_after = io.read32(XVE_LINK_CAP2);
    report.vsec = io.read32(XVE_VSEC_DEVICE);
    report.xp0 = io.read32(XP3G_STATUS0);
}

/// Apply the XVE/XP Gen3 policy registers. Every target is pre-read and must
/// be readable; the writes are unconditional in the reference downstream
/// implementation (the values are idempotent OR/mask forms). Returns false
/// when any required pre-read is unreadable.
fn apply_policy(io: &mut impl MmioIo) -> Result<(), Error> {
    let hier = io.read32(XVE_VSEC_HIERARCHY);
    let cya = io.read32(XP_PL_CYA0);
    let cfg = io.read32(XP_LINK_CFG0);
    let pl = io.read32(XP_PL_LINK_RATE);
    let ovr0 = io.read32(XP3G_OVR0);
    let val0 = io.read32(XP3G_VAL0);
    if bad(hier) || bad(cya) || bad(cfg) || bad(pl) {
        return Err(Error::PolicyUnreadable);
    }

    io.write32(XVE_VSEC_HIERARCHY, hier | 0x0000_1001);
    io.write32(XVE_PRIV_MISC1, 0x60b4_ad00);
    if !bad(ovr0) && !bad(val0) {
        io.write32(XP3G_VAL0, 0);
        io.write32(XP3G_OVR0, 1);
    }
    io.write32(XP_PL_CYA0, cya & 0xffff_fff3);
    io.write32(XP_LINK_CFG0, cfg | 0x000c_0000);
    io.write32(XP_PL_LINK_RATE, (pl & 0xff09_ffff) | 0x0016_0000);
    Ok(())
}

// ---------------------------------------------------------------------------
// Host stage
// ---------------------------------------------------------------------------

/// Execute the standard volatile fuse-shadow stage after the four-gate
/// payload. Leaves all four PLM gates OPEN (keep-open shape; no gate-close
/// writes) and restores EN_SW_OVERRIDE on the error path when it changed.
pub fn run(io: &mut impl HostIo, shadows: &mut [u32; FUSE_SHADOW_COUNT]) -> Report {
    let mut report = REPORT_INIT;
    let en_sw_before = io.read32(FUSE_EN_SW_OVERRIDE);
    let work = execute_body(io, shadows, &mut report);
    for (index, gate) in GATES.iter().enumerate() {
        report.gates[index] = io.read32(gate.addr);
    }

    if let Err(err) = work {
        // Best-effort error-path recovery: EN_SW_OVERRIDE back to its entry
        // value. PLM gates stay open (keep-open shape, no gate-close writes).
        if !bad(en_sw_before) {
            let current = io.read32(FUSE_EN_SW_OVERRIDE);
            if current != en_sw_before {
                io.write32(FUSE_EN_SW_OVERRIDE, en_sw_before);
                let after = io.read32(FUSE_EN_SW_OVERRIDE);
                report.en_sw_error_restored = Some(after == en_sw_before);
            } else {
                report.en_sw_error_restored = Some(true);
            }
        } else {
            report.en_sw_error_restored = Some(false);
        }
        report.result = Err(err);
        return report;
    }
    read_caps(io, &mut report);
    if !capability_ok(report.lcap, report.lcap2) {
        report.result = Err(Error::CapabilityNotPersistent);
        return report;
    }
    report.result = Ok(());
    report
}

fn execute_body(
    io: &mut impl HostIo,
    shadows: &mut [u32; FUSE_SHADOW_COUNT],
    report: &mut Report,
) -> Result<(), Error> {
    let boot0 = io.read32(0);
    let ctrl = io.read32(FUSE_CTRL);
    let orig_dbg = io.read32(FUSE_DEBUGCTRL);
    let wdata = io.read32(FUSE_WDATA);
    report.wdata = wdata;

    if !die_ok(boot0)
        || !GATES.iter().all(|g| gate_open(io.read32(g.addr)))
        || bad(ctrl)
        || (ctrl & FUSE_CTRL_STATE_MASK) != FUSE_CTRL_STATE_IDLE
        || (ctrl & FUSE_CTRL_CMD_MASK) != 0
        || poison(orig_dbg)
    {
        return Err(Error::Preflight);
    }
    if wdata != 0 {
        return Err(Error::WdataNonZero);
    }

    // Snapshot all 960 shadows before the Row-0/1 re-sense.
    for (index, slot) in shadows.iter_mut().enumerate() {
        *slot = io.read32(FUSE_SHADOW_START + (index as u32) * 4);
    }

    // Row-0/1 re-sense with DEBUGCTRL.SENSE_ZERO set; restore DEBUGCTRL
    // afterwards on both success and failure.
    io.write32(FUSE_DEBUGCTRL, orig_dbg | FUSE_DEBUGCTRL_SENSE_ZERO);
    let (sense_result, _trace) = fuse_sense_ctrl_at(io, FUSE_CTRL, FUSE_WDATA);
    io.write32(FUSE_DEBUGCTRL, orig_dbg);
    sense_result?;

    // Enable software shadow override before restoring/clearing shadows.
    io.write32(FUSE_EN_SW_OVERRIDE, 1);

    let mut restored = 0u32;
    let mut restore_failed = 0u32;
    let mut changed = 0u32;
    for (index, &pre) in shadows.iter().enumerate() {
        let offset = FUSE_SHADOW_START + (index as u32) * 4;
        let current = io.read32(offset);
        if current != pre {
            changed += 1;
        }
        if is_masked_shadow(offset) {
            continue;
        }
        if bad(pre) {
            continue;
        }
        if current != pre {
            io.write32(offset, pre);
            if io.read32(offset) == pre {
                restored += 1;
            } else {
                restore_failed += 1;
            }
        }
    }
    report.shadows_restored = restored;
    report.shadow_restore_failed = restore_failed;
    report.changed_shadows = changed;

    // Clear the three Gen3 disable shadows and all seven SM speed-select
    // shadows (no TTU/media/TPC writes in this standard cut).
    io.write32(FUSE_OPT_DISABLE_GEN3_SPEED, 0);
    io.write32(FUSE_OPT_PCIE_BOOT_GEN23_DIS, 0);
    io.write32(FUSE_OPT_PCIE_BOOT_GEN3_DIS, 0);
    for index in 0..FUSE_OPT_SM_SPEED_SELECT_COUNT as u32 {
        io.write32(FUSE_OPT_SM_SPEED_SELECT_START + index * 4, 0);
    }
    io.delay_us(100_000);

    read_shadow_state(io, report);
    if report.wdata != 0 {
        return Err(Error::WdataNonZero);
    }
    if !shadows_ok(report) {
        return Err(Error::ShadowVerify);
    }

    // XVE/XP Gen3 policy + LnkCtl2.TLS=3 on both endpoints.
    apply_policy(io)?;
    io.delay_us(200_000);
    let mut gpu_tls = false;
    let mut port_tls = false;
    seed_tls_both(io, &mut gpu_tls, &mut port_tls);
    report.gpu_tls_set = gpu_tls;
    report.port_tls_set = port_tls;
    Ok(())
}

// ---------------------------------------------------------------------------
// Post-FLR verification / policy re-apply
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PostFlrReport {
    pub result: Result<(), Error>,
    pub en_sw: u32,
    pub disable_gen3: u32,
    pub boot_gen23_dis: u32,
    pub boot_gen3_dis: u32,
    pub sm_speed_select_or: u32,
    pub priv_sec_en: u32,
    pub gsp_dbg_dis: u32,
    pub sec2_scp: u32,
    pub gsp_scp: u32,
    pub wdata: u32,
    pub gates: [u32; GATE_COUNT],
    pub gates_open: bool,
    pub lcap_before: u32,
    pub lcap2_before: u32,
    pub lcap_after: u32,
    pub lcap2_after: u32,
    pub vsec: u32,
    pub xp0: u32,
    pub gpu_tls_set: bool,
    pub port_tls_set: bool,
}

const POST_INIT: PostFlrReport = PostFlrReport {
    result: Ok(()),
    en_sw: 0,
    disable_gen3: 0,
    boot_gen23_dis: 0,
    boot_gen3_dis: 0,
    sm_speed_select_or: 0,
    priv_sec_en: 0,
    gsp_dbg_dis: 0,
    sec2_scp: 0,
    gsp_scp: 0,
    wdata: 0,
    gates: [0; GATE_COUNT],
    gates_open: false,
    lcap_before: 0,
    lcap2_before: 0,
    lcap_after: 0,
    lcap2_after: 0,
    vsec: 0,
    xp0: 0,
    gpu_tls_set: false,
    port_tls_set: false,
};

/// Post-FLR check: the clean post-Gen3 FLR is the acceptance mechanism
/// (same shape as 30-series); the volatile fuse shadows must persist across
/// it, policy/TLS are re-applied (FLR resets the non-fuse XVE/XP latches),
/// and the Gen3 capability must read back after the re-apply. Gate values are
/// recorded for the log; no gate-close state is required or written.
pub fn post_flr_verify(io: &mut impl HostIo) -> PostFlrReport {
    let mut report = POST_INIT;
    read_shadow_state_post(io, &mut report);
    for (index, gate) in GATES.iter().enumerate() {
        report.gates[index] = io.read32(gate.addr);
    }
    report.gates_open = all_gates_open(&report.gates);
    report.lcap_before = io.read32(XVE_LINK_CAP);
    report.lcap2_before = io.read32(XVE_LINK_CAP2);
    read_caps_post(io, &mut report);

    if report.wdata != 0 {
        report.result = Err(Error::WdataNonZero);
        return report;
    }
    if !shadows_ok_post(&report) {
        report.result = Err(Error::PostFlrState);
        return report;
    }

    if let Err(err) = apply_policy(io) {
        report.result = Err(err);
        return report;
    }
    io.delay_us(200_000);
    let mut gpu_tls = false;
    let mut port_tls = false;
    seed_tls_both(io, &mut gpu_tls, &mut port_tls);
    report.gpu_tls_set = gpu_tls;
    report.port_tls_set = port_tls;
    read_caps_post(io, &mut report);
    report.wdata = io.read32(FUSE_WDATA);

    if report.wdata != 0 {
        report.result = Err(Error::WdataNonZero);
        return report;
    }
    if !capability_ok(report.lcap_after, report.lcap2_after) {
        report.result = Err(Error::CapabilityNotPersistent);
        return report;
    }
    report.result = Ok(());
    report
}
