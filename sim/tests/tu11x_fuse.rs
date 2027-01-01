//! Host-side tests for the standard TU116/TU117 (GTX 16 series / CMP 30HX)
//! volatile fuse-shadow + PCIe Gen3 host stage.
//!
//! `loader` only builds for `x86_64-unknown-uefi` and has no test harness,
//! so this test includes the real pure module `loader/src/tu11x_fuse_core.rs`
//! verbatim via the `#[path]` pattern. FakeHardware models the downstream
//! cmp30hx-unlocker behavior: pre-payload closed gates, the four-gate payload
//! opening them, Row-0/1 re-sense mutating shadows, masked registers being
//! cleared by the host stage, capability persisting only when the shadow and
//! policy state is valid, FLR resetting function-level policy state while
//! preserving the volatile fuse-shadow override, and TLS control writes on
//! the GPU and upstream port.

extern crate alloc;

#[path = "../../loader/src/tu11x_fuse_core.rs"]
mod tu11x_fuse_core;

use std::collections::BTreeMap;
use tu11x_fuse_core as tf;

const FUSE_CTRL_CMD_WRITE: u32 = 2;
const NONMASKED_A: u32 = 0x0002_1100;
const NONMASKED_B: u32 = 0x0002_1104;
const BAD_SHADOW: u32 = 0x0002_1108;
const DEFERRED_SHADOW: u32 = 0x0002_1168;
const SEC2_DISABLE_SHADOW: u32 = 0x0002_163c;

struct FakeHardware {
    mmio: BTreeMap<u32, u32>,
    gpu_cfg: BTreeMap<u8, u32>,
    port_cfg: BTreeMap<u8, u32>,
    sense_polls_left: u32,
    sense_timeout: bool,
    sense_bad: bool,
    force_debug_bit: bool,
    persist_lcap: bool,
    policy_unreadable: bool,
    shadow_restore_reject: Option<u32>,
    tls_write_reject: bool,
    tls_write_stale: bool,
    wrote_wdata: bool,
    wrote_cmd_write: bool,
    debugctrl_sense_seen: bool,
    writes: Vec<(u32, u32)>,
    cfg_writes: Vec<(tf::PciTarget, u8, u16)>,
    delays_us: Vec<u32>,
}

impl FakeHardware {
    fn new(die: u32) -> Self {
        let mut mmio = BTreeMap::new();
        mmio.insert(0, (die << 20) | 0x000a1);
        // Gates start closed BEFORE the payload. `arm_payload` simulates
        // the four-gate golden firing; they must stay open afterwards.
        for gate in tf::GATES {
            mmio.insert(gate.addr, tf::GATE_CANONICAL_CLOSED);
        }
        mmio.insert(tf::FUSE_CTRL, tf::FUSE_CTRL_STATE_IDLE);
        mmio.insert(tf::FUSE_WDATA, 0);
        mmio.insert(tf::FUSE_EN_SW_OVERRIDE, 0);
        mmio.insert(tf::FUSE_DEBUGCTRL, 0);

        // Representative pre-sense shadows. Masked offsets start non-zero so
        // the host stage must clear every one; non-masked values must be
        // restored after the sense mutates them.
        mmio.insert(NONMASKED_A, 0x1234_5678);
        mmio.insert(NONMASKED_B, 0x55aa_55aa);
        mmio.insert(BAD_SHADOW, 0xbadf_5040);
        mmio.insert(DEFERRED_SHADOW, 0x7);
        mmio.insert(tf::FUSE_OPT_PRIV_SEC_EN, 1);
        mmio.insert(SEC2_DISABLE_SHADOW, 1);
        mmio.insert(tf::FUSE_OPT_GSP_DEBUG_DIS, 1);
        mmio.insert(tf::FUSE_OPT_DISABLE_GEN3_SPEED, 1);
        mmio.insert(tf::FUSE_OPT_PCIE_BOOT_GEN23_DIS, 1);
        mmio.insert(tf::FUSE_OPT_PCIE_BOOT_GEN3_DIS, 1);
        for index in 0..tf::FUSE_OPT_SM_SPEED_SELECT_COUNT as u32 {
            mmio.insert(tf::FUSE_OPT_SM_SPEED_SELECT_START + index * 4, 6);
        }
        // Every remaining shadow is initialized to a quiet non-zero marker
        // so the restore loop has a defined value for all 960 words.
        for index in 0..tf::FUSE_SHADOW_COUNT as u32 {
            let offset = tf::FUSE_SHADOW_START + index * 4;
            mmio.entry(offset).or_insert(0);
        }
        // Non-zero pre value for an arbitrary later shadow to catch a
        // restore loop that only touches the head of the range.
        mmio.insert(0x0002_1fc0, 0x0000_00aa);

        // Security engine status starts in production mode (debug bit clear).
        mmio.insert(tf::SEC2_SCP_CTL_STAT, 0x2);
        mmio.insert(tf::GSP_SCP_CTL_STAT, 0x2);

        // XVE/XP policy pre-values.
        mmio.insert(tf::XVE_VSEC_HIERARCHY, 0x0000_1000);
        mmio.insert(tf::XVE_PRIV_MISC1, 0);
        mmio.insert(tf::XP3G_VAL0, 1);
        mmio.insert(tf::XP3G_OVR0, 0);
        mmio.insert(tf::XP_PL_CYA0, 0x0000_000f);
        mmio.insert(tf::XP_LINK_CFG0, 0x0004_0000);
        mmio.insert(tf::XP_PL_LINK_RATE, 0x0002_0000);
        // Cold Gen1 capability before the shadow/policy state becomes valid.
        mmio.insert(tf::XVE_LINK_CAP, 0x0045_3d01);
        mmio.insert(tf::XVE_LINK_CAP2, 0x0000_0002);
        mmio.insert(tf::XVE_VSEC_DEVICE, 0);
        mmio.insert(tf::XP3G_STATUS0, 0);

        let mut gpu_cfg = BTreeMap::new();
        gpu_cfg.insert(0x00, 0x10de_2189);
        gpu_cfg.insert(0x34, 0x78);
        gpu_cfg.insert(0x78, 0x0002_0010); // PCIe cap v2 endpoint
        gpu_cfg.insert(0x78 + 0x0c, 0x0045_3d03);
        gpu_cfg.insert(0x78 + 0x2c, 0x0000_000e);
        gpu_cfg.insert(0x78 + 0x30, 0x0000_0001); // LnkCtl2 TLS=1

        let mut port_cfg = BTreeMap::new();
        port_cfg.insert(0x00, 0x1022_1483);
        port_cfg.insert(0x34, 0x58);
        port_cfg.insert(0x58, 0x0042_0010); // PCIe cap v2 root port
        port_cfg.insert(0x58 + 0x0c, 0x0045_3d03);
        port_cfg.insert(0x58 + 0x2c, 0x0000_000e);
        port_cfg.insert(0x58 + 0x30, 0x0000_0001);

        Self {
            mmio,
            gpu_cfg,
            port_cfg,
            sense_polls_left: 0,
            sense_timeout: false,
            sense_bad: false,
            force_debug_bit: false,
            persist_lcap: true,
            policy_unreadable: false,
            shadow_restore_reject: None,
            tls_write_reject: false,
            tls_write_stale: false,
            wrote_wdata: false,
            wrote_cmd_write: false,
            debugctrl_sense_seen: false,
            writes: Vec::new(),
            cfg_writes: Vec::new(),
            delays_us: Vec::new(),
        }
    }

    /// Simulate the standard `56e5addb...` four-gate payload opening all
    /// four PLM gates (they stay open; no gate-close writes are issued).
    fn arm_payload(&mut self) {
        for gate in tf::GATES {
            self.mmio.insert(gate.addr, 0xffff_ffff);
        }
    }

    fn sm_speed_or(&self) -> u32 {
        let mut out = 0u32;
        for index in 0..tf::FUSE_OPT_SM_SPEED_SELECT_COUNT as u32 {
            out |= *self
                .mmio
                .get(&(tf::FUSE_OPT_SM_SPEED_SELECT_START + index * 4))
                .unwrap_or(&0);
        }
        out
    }

    fn update_scp(&mut self) {
        let debug = tf::SCP_CTL_STAT_DEBUG_MODE | 2;
        let sec2_debug = self.force_debug_bit
            || *self.mmio.get(&SEC2_DISABLE_SHADOW).unwrap_or(&1) != 1;
        let gsp_debug = self.force_debug_bit
            || *self.mmio.get(&tf::FUSE_OPT_GSP_DEBUG_DIS).unwrap_or(&1) != 1;
        self.mmio.insert(
            tf::SEC2_SCP_CTL_STAT,
            if sec2_debug { debug } else { 2 },
        );
        self.mmio.insert(
            tf::GSP_SCP_CTL_STAT,
            if gsp_debug { debug } else { 2 },
        );
    }

    fn update_link_caps(&mut self) {
        if !self.persist_lcap {
            return;
        }
        let en = *self.mmio.get(&tf::FUSE_EN_SW_OVERRIDE).unwrap_or(&0);
        let g3 = *self
            .mmio
            .get(&tf::FUSE_OPT_DISABLE_GEN3_SPEED)
            .unwrap_or(&1);
        let g23 = *self
            .mmio
            .get(&tf::FUSE_OPT_PCIE_BOOT_GEN23_DIS)
            .unwrap_or(&1);
        let bg3 = *self
            .mmio
            .get(&tf::FUSE_OPT_PCIE_BOOT_GEN3_DIS)
            .unwrap_or(&1);
        let misc = *self.mmio.get(&tf::XVE_PRIV_MISC1).unwrap_or(&0);
        let hier = *self.mmio.get(&tf::XVE_VSEC_HIERARCHY).unwrap_or(&0);
        let cfg = *self.mmio.get(&tf::XP_LINK_CFG0).unwrap_or(&0);
        let pl = *self.mmio.get(&tf::XP_PL_LINK_RATE).unwrap_or(&0);
        let policy_ok = misc == 0x60b4_ad00
            && hier & 0x1 != 0
            && cfg & 0x000c_0000 == 0x000c_0000
            && pl & 0x0016_0000 == 0x0016_0000;
        if en == 1
            && g3 == 0
            && g23 == 0
            && bg3 == 0
            && self.sm_speed_or() == 0
            && *self.mmio.get(&tf::FUSE_OPT_PRIV_SEC_EN).unwrap_or(&0) == 1
            && *self.mmio.get(&tf::FUSE_OPT_GSP_DEBUG_DIS).unwrap_or(&0) == 1
            && policy_ok
        {
            self.mmio.insert(tf::XVE_LINK_CAP, 0x0045_3d03);
            self.mmio.insert(tf::XVE_LINK_CAP2, 0x0000_000e);
        }
    }

    /// Simulate the post-Gen3 function-level FLR: function policy/TLS state
    /// resets to cold defaults; the volatile fuse-shadow override and the
    /// closed gate values persist.
    fn simulate_flr(&mut self) {
        self.mmio.insert(tf::XVE_PRIV_MISC1, 0);
        self.mmio.insert(tf::XVE_VSEC_HIERARCHY, 0x0000_1000);
        self.mmio.insert(tf::XP3G_VAL0, 1);
        self.mmio.insert(tf::XP3G_OVR0, 0);
        self.mmio.insert(tf::XP_PL_CYA0, 0x0000_000f);
        self.mmio.insert(tf::XP_LINK_CFG0, 0x0004_0000);
        self.mmio.insert(tf::XP_PL_LINK_RATE, 0x0002_0000);
        self.mmio.insert(tf::XVE_LINK_CAP, 0x0045_3d01);
        self.mmio.insert(tf::XVE_LINK_CAP2, 0x0000_0002);
        self.mmio.insert(tf::XP3G_STATUS0, 0);
        self.gpu_cfg.insert(0x78 + 0x30, 0x1);
        self.port_cfg.insert(0x58 + 0x30, 0x1);
    }

    fn mmio_read(&mut self, offset: u32) -> u32 {
        if self.policy_unreadable
            && matches!(
                offset,
                tf::XVE_VSEC_HIERARCHY
                    | tf::XP_PL_CYA0
                    | tf::XP_LINK_CFG0
                    | tf::XP_PL_LINK_RATE
            )
        {
            return 0xbadf_5040;
        }
        if offset == tf::FUSE_CTRL && self.sense_polls_left > 0 {
            if self.sense_bad {
                return 0xbadf_5040;
            }
            self.sense_polls_left -= 1;
            if self.sense_polls_left == 0 {
                self.mmio.insert(tf::FUSE_CTRL, tf::FUSE_CTRL_STATE_IDLE);
            }
        }
        *self.mmio.get(&offset).unwrap_or(&0)
    }

    fn mmio_write(&mut self, offset: u32, value: u32) {
        self.writes.push((offset, value));
        if offset == tf::FUSE_WDATA {
            self.wrote_wdata = true;
        }
        if offset == tf::FUSE_CTRL && (value & tf::FUSE_CTRL_CMD_MASK) == FUSE_CTRL_CMD_WRITE {
            self.wrote_cmd_write = true;
        }
        if self.shadow_restore_reject == Some(offset) {
            return;
        }
        if offset == tf::FUSE_CTRL && value == tf::FUSE_CTRL_CMD_SENSE_CTRL {
            let dbg = *self.mmio.get(&tf::FUSE_DEBUGCTRL).unwrap_or(&0);
            if dbg & tf::FUSE_DEBUGCTRL_SENSE_ZERO != 0 {
                self.debugctrl_sense_seen = true;
                // Re-sense overwrites shadows with the true fuse values;
                // safety shadows drop to zero, masked Gen3 disables expose
                // values, and an unrelated shadow changes too.
                self.mmio.insert(NONMASKED_A, 0xdead_beef);
                self.mmio.insert(NONMASKED_B, 0x0bad_f00d);
                self.mmio.insert(DEFERRED_SHADOW, 0);
                self.mmio.insert(0x0002_1fc0, 0);
                self.mmio.insert(tf::FUSE_OPT_PRIV_SEC_EN, 0);
                self.mmio.insert(SEC2_DISABLE_SHADOW, 0);
                self.mmio.insert(tf::FUSE_OPT_GSP_DEBUG_DIS, 0);
                self.mmio.insert(tf::FUSE_OPT_DISABLE_GEN3_SPEED, 0x1100);
                self.mmio.insert(tf::FUSE_OPT_PCIE_BOOT_GEN23_DIS, 0x2200);
                self.mmio.insert(tf::FUSE_OPT_PCIE_BOOT_GEN3_DIS, 0x3300);
                for index in 0..tf::FUSE_OPT_SM_SPEED_SELECT_COUNT as u32 {
                    self.mmio
                        .insert(tf::FUSE_OPT_SM_SPEED_SELECT_START + index * 4, 0x1);
                }
                self.update_scp();
            }
            self.sense_polls_left = if self.sense_timeout { 6000 } else { 8 };
            self.mmio.insert(tf::FUSE_CTRL, 0x0001_0003);
            return;
        }
        self.mmio.insert(offset, value);
        self.update_scp();
        self.update_link_caps();
    }
}

impl tf::MmioIo for FakeHardware {
    fn read32(&mut self, offset: u32) -> u32 {
        self.mmio_read(offset)
    }
    fn write32(&mut self, offset: u32, value: u32) {
        self.mmio_write(offset, value)
    }
}

impl tf::HostIo for FakeHardware {
    fn config_read(&mut self, target: tf::PciTarget, offset: u8) -> u32 {
        let map = match target {
            tf::PciTarget::Gpu => &self.gpu_cfg,
            tf::PciTarget::UpstreamPort => &self.port_cfg,
        };
        let aligned = offset & !3;
        let word = map.get(&aligned).copied().unwrap_or(0);
        match offset & 3 {
            0 => word,
            1 => (word >> 8) | (word << 24),
            2 => {
                let extra = map.get(&(aligned + 4)).copied().unwrap_or(0);
                (word >> 16) | (extra << 16)
            }
            _ => {
                let extra = map.get(&(aligned + 4)).copied().unwrap_or(0);
                (word >> 24) | (extra << 8)
            }
        }
    }

    fn config_write16(&mut self, target: tf::PciTarget, offset: u8, value: u16) -> bool {
        self.cfg_writes.push((target, offset, value));
        if self.tls_write_reject {
            return false;
        }
        if self.tls_write_stale {
            return true;
        }
        let map = match target {
            tf::PciTarget::Gpu => &mut self.gpu_cfg,
            tf::PciTarget::UpstreamPort => &mut self.port_cfg,
        };
        let aligned = offset & !3;
        let cur = map.get(&aligned).copied().unwrap_or(0);
        let updated = if offset & 2 == 0 {
            (cur & 0xffff_0000) | u32::from(value)
        } else {
            (cur & 0x0000_ffff) | (u32::from(value) << 16)
        };
        map.insert(aligned, updated);
        true
    }

    fn delay_us(&mut self, microseconds: u32) {
        self.delays_us.push(microseconds);
    }
}

fn run_stage(hw: &mut FakeHardware) -> (tf::Report, [u32; tf::FUSE_SHADOW_COUNT]) {
    hw.arm_payload();
    let mut shadows = [0u32; tf::FUSE_SHADOW_COUNT];
    let report = tf::run(hw, &mut shadows);
    (report, shadows)
}

fn all_gates_open(hw: &FakeHardware) -> bool {
    gate_values(hw).iter().all(|&v| tf::gate_open(v))
}

fn gate_values(hw: &FakeHardware) -> [u32; tf::GATE_COUNT] {
    let mut out = [0u32; tf::GATE_COUNT];
    for (index, gate) in tf::GATES.iter().enumerate() {
        out[index] = *hw.mmio.get(&gate.addr).unwrap_or(&0);
    }
    out
}

// ---- preflight / identity -------------------------------------------------

#[test]
fn die_and_gate_helpers_match_the_four_gate_payload() {
    assert!(tf::die_ok(0x1680_00a1), "TU116 (CMP 30HX) accepted");
    assert!(tf::die_ok(0x1670_00a1), "TU117 accepted");
    assert!(!tf::die_ok(0x1660_00a1), "TU106 is not a TU11x die");
    assert!(!tf::die_ok(0x1640_00a1), "TU104 is not a TU11x die");
    assert!(!tf::die_ok(0xbadf_5040));
    assert!(!tf::die_ok(0xffff_ffff));

    assert!(tf::gate_open(0xffff_ffff));
    assert!(tf::gate_open(0xffff_ff90));
    assert!(!tf::gate_open(tf::GATE_CANONICAL_CLOSED));
    assert!(!tf::gate_open(0xbadf_5040));
    assert!(tf::gate_closed(tf::GATE_CANONICAL_CLOSED));
    assert!(!tf::gate_closed(0xffff_ffff));
    assert!(!tf::gate_closed(0xbadf_5040));
    assert!(!tf::gate_closed(u32::MAX));

    assert_eq!(tf::GATES[0].addr, 0x0002_10e0);
    assert_eq!(tf::GATES[1].addr, 0x0002_10dc);
    assert_eq!(tf::GATES[2].addr, 0x0008_8ab4);
    assert_eq!(tf::GATES[3].addr, 0x0008_e1b0);
    assert_eq!(tf::FUSE_SHADOW_COUNT, 960);

    for offset in [
        tf::FUSE_OPT_DISABLE_GEN3_SPEED,
        tf::FUSE_OPT_PCIE_BOOT_GEN23_DIS,
        tf::FUSE_OPT_PCIE_BOOT_GEN3_DIS,
    ] {
        assert!(tf::is_masked_shadow(offset));
    }
    for index in 0..tf::FUSE_OPT_SM_SPEED_SELECT_COUNT as u32 {
        assert!(tf::is_masked_shadow(
            tf::FUSE_OPT_SM_SPEED_SELECT_START + index * 4
        ));
    }
    assert!(!tf::is_masked_shadow(tf::FUSE_OPT_SM_SPEED_SELECT_START + 7 * 4));
    assert!(!tf::is_masked_shadow(NONMASKED_A));
}

#[test]
fn preflight_refuses_wrong_die_closed_gate_bad_ctrl_and_nonzero_wdata() {
    // Wrong die: TU106 must fail before any shadow/policy write. Gates stay
    // open (no gate-close writes).
    let mut hw = FakeHardware::new(0x166);
    hw.arm_payload();
    let mut shadows = [0u32; tf::FUSE_SHADOW_COUNT];
    let report = tf::run(&mut hw, &mut shadows);
    assert_eq!(report.result, Err(tf::Error::Preflight));
    assert!(all_gates_open(&hw));
    assert!(!hw.wrote_wdata && !hw.wrote_cmd_write);
    assert!(hw.writes.is_empty(), "preflight failure issues zero writes");

    // Closed gate after the payload: preflight fails; no gate-close write is
    // issued and the gate stays as found.
    let mut hw = FakeHardware::new(0x168);
    hw.arm_payload();
    hw.mmio.insert(tf::GATES[2].addr, tf::GATE_CANONICAL_CLOSED);
    let report = tf::run(&mut hw, &mut shadows);
    assert_eq!(report.result, Err(tf::Error::Preflight));
    assert_eq!(hw.mmio.get(&tf::GATES[2].addr), Some(&tf::GATE_CANONICAL_CLOSED));
    assert!(!hw.writes.iter().any(|&(off, _)| off == tf::GATES[2].addr));

    // Non-idle FUSE_CTRL / pending command.
    let mut hw = FakeHardware::new(0x168);
    hw.arm_payload();
    hw.mmio.insert(tf::FUSE_CTRL, 0x0001_0003);
    let report = tf::run(&mut hw, &mut shadows);
    assert_eq!(report.result, Err(tf::Error::Preflight));

    // Poisoned DEBUGCTRL (readable failure).
    let mut hw = FakeHardware::new(0x168);
    hw.arm_payload();
    hw.mmio.insert(tf::FUSE_DEBUGCTRL, 0xbadf_5040);
    let report = tf::run(&mut hw, &mut shadows);
    assert_eq!(report.result, Err(tf::Error::Preflight));

    // Non-zero FUSE_WDATA refuses before sense.
    let mut hw = FakeHardware::new(0x168);
    hw.arm_payload();
    hw.mmio.insert(tf::FUSE_WDATA, 1);
    let report = tf::run(&mut hw, &mut shadows);
    assert_eq!(report.result, Err(tf::Error::WdataNonZero));
    assert!(all_gates_open(&hw), "gates stay open on error (no gate-close writes)");
    assert!(!hw.debugctrl_sense_seen);
}

// ---- happy path -----------------------------------------------------------

#[test]
fn standard_stage_restores_shadows_clears_masked_policy_tls_keeps_gates_open() {
    let mut hw = FakeHardware::new(0x168);
    let (report, shadows) = run_stage(&mut hw);

    assert_eq!(report.result, Ok(()));
    assert_eq!(report.shadow_restore_failed, 0);
    assert!(report.shadows_restored >= 4);
    assert!(report.changed_shadows >= 4);
    assert_eq!(report.en_sw, 1);
    assert_eq!(report.disable_gen3, 0);
    assert_eq!(report.boot_gen23_dis, 0);
    assert_eq!(report.boot_gen3_dis, 0);
    assert_eq!(report.sm_speed_select_or, 0);
    assert_eq!(report.priv_sec_en, 1);
    assert_eq!(report.gsp_dbg_dis, 1);
    assert_eq!(report.wdata, 0);
    assert!(report.gpu_tls_set);
    assert!(report.port_tls_set);
    assert_eq!(report.en_sw_error_restored, None);

    // Safety invariants: never write FUSE_WDATA, never issue CMD_WRITE, no
    // 0xffffffff shadow writes.
    assert!(!hw.wrote_wdata, "FUSE_WDATA must never be written");
    assert!(!hw.wrote_cmd_write, "CMD_WRITE must never be issued");
    assert!(!hw.writes.iter().any(|&(_, value)| value == u32::MAX));

    // DEBUGCTRL sense bit set during re-sense and restored afterwards.
    assert!(hw.debugctrl_sense_seen);
    assert_eq!(*hw.mmio.get(&tf::FUSE_DEBUGCTRL).unwrap(), 0);

    // All four PLM gates remain OPEN: no gate-close write was issued.
    assert_eq!(gate_values(&hw), [0xffff_ffff; 4]);
    assert!(all_gates_open(&hw));
    assert!(hw.writes.iter().all(|&(off, _)| !tf::GATES.iter().any(|g| g.addr == off)));

    // Snapshot array kept the pre-sense values; readable non-masked shadows
    // are restored; masked shadows are cleared; poisoned shadow untouched.
    assert_eq!(shadows[0], 0x1234_5678);
    assert_eq!(*hw.mmio.get(&NONMASKED_A).unwrap(), 0x1234_5678);
    assert_eq!(*hw.mmio.get(&NONMASKED_B).unwrap(), 0x55aa_55aa);
    assert_eq!(*hw.mmio.get(&DEFERRED_SHADOW).unwrap(), 0x7);
    assert_eq!(*hw.mmio.get(&0x0002_1fc0).unwrap(), 0x00aa);
    assert_eq!(*hw.mmio.get(&BAD_SHADOW).unwrap(), 0xbadf_5040);
    assert!(!hw.writes.iter().any(|&(off, _)| off == BAD_SHADOW));
    assert_eq!(*hw.mmio.get(&tf::FUSE_OPT_PRIV_SEC_EN).unwrap(), 1);
    assert_eq!(*hw.mmio.get(&tf::FUSE_OPT_GSP_DEBUG_DIS).unwrap(), 1);

    // Policy values.
    assert_eq!(
        *hw.mmio.get(&tf::XVE_VSEC_HIERARCHY).unwrap(),
        0x0000_1001
    );
    assert_eq!(*hw.mmio.get(&tf::XVE_PRIV_MISC1).unwrap(), 0x60b4_ad00);
    assert_eq!(*hw.mmio.get(&tf::XP3G_VAL0).unwrap(), 0);
    assert_eq!(*hw.mmio.get(&tf::XP3G_OVR0).unwrap(), 1);
    assert_eq!(*hw.mmio.get(&tf::XP_PL_CYA0).unwrap(), 0x3);
    assert_eq!(*hw.mmio.get(&tf::XP_LINK_CFG0).unwrap(), 0x000c_0000);
    assert_eq!(*hw.mmio.get(&tf::XP_PL_LINK_RATE).unwrap(), 0x0016_0000);

    // Policy order: XP3G_VAL0 before OVR0; advertisement before control.
    let pos = |off: u32| hw.writes.iter().position(|&(o, _)| o == off).unwrap();
    assert!(pos(tf::XP3G_VAL0) < pos(tf::XP3G_OVR0));
    // Delays: 100 ms after clears, 200 ms after policy.
    assert!(hw.delays_us.contains(&100_000));
    assert!(hw.delays_us.contains(&200_000));

    // TLS=3 written on both GPU and upstream port and read back.
    assert_eq!(*hw.gpu_cfg.get(&(0x78 + 0x30)).unwrap() & 0xf, 3);
    assert_eq!(*hw.port_cfg.get(&(0x58 + 0x30)).unwrap() & 0xf, 3);
    assert!(hw.cfg_writes.iter().any(|&(t, o, v)| t == tf::PciTarget::Gpu && o == 0x78 + 0x30 && v == 3));
    assert!(hw.cfg_writes.iter().any(|&(t, o, v)| t == tf::PciTarget::UpstreamPort && o == 0x58 + 0x30 && v == 3));

    // Capability readback is Gen3 x16-capable after policy.
    assert_eq!(report.lcap & 0xf, 3);
    assert_ne!(report.lcap2 & 0x8, 0);
}

#[test]
fn tu117_die_is_accepted_too() {
    let mut hw = FakeHardware::new(0x167);
    let (report, _shadows) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert_eq!(gate_values(&hw), [0xffff_ffff; 4]);
}

// ---- sense / shadow fault matrix -----------------------------------------

#[test]
fn sense_timeout_restores_debugctrl_and_entry_en_sw_gates_stay_open() {
    let mut hw = FakeHardware::new(0x168);
    hw.sense_timeout = true;
    let (report, _shadows) = run_stage(&mut hw);
    assert_eq!(report.result, Err(tf::Error::SenseTimeout));
    assert!(hw.debugctrl_sense_seen);
    assert_eq!(*hw.mmio.get(&tf::FUSE_DEBUGCTRL).unwrap(), 0);
    assert_eq!(*hw.mmio.get(&tf::FUSE_CTRL).unwrap(), 0);
    assert_eq!(report.en_sw_error_restored, Some(true));
    assert_eq!(*hw.mmio.get(&tf::FUSE_EN_SW_OVERRIDE).unwrap(), 0);
    assert!(all_gates_open(&hw));
    assert!(hw.writes.iter().all(|&(off, _)| !tf::GATES.iter().any(|g| g.addr == off)));
}

#[test]
fn sense_badf_fails_and_restores_debugctrl() {
    let mut hw = FakeHardware::new(0x168);
    hw.sense_bad = true;
    let (report, _shadows) = run_stage(&mut hw);
    assert_eq!(report.result, Err(tf::Error::SenseFailed));
    assert_eq!(*hw.mmio.get(&tf::FUSE_DEBUGCTRL).unwrap(), 0);
    assert_eq!(*hw.mmio.get(&tf::FUSE_CTRL).unwrap(), 0);
    assert!(all_gates_open(&hw));
}

#[test]
fn shadow_verify_failure_restores_en_sw_gates_stay_open() {
    let mut hw = FakeHardware::new(0x168);
    hw.force_debug_bit = true;
    let (report, _shadows) = run_stage(&mut hw);
    assert_eq!(report.result, Err(tf::Error::ShadowVerify));
    assert_ne!(report.sec2_scp & tf::SCP_CTL_STAT_DEBUG_MODE, 0);
    assert_ne!(report.gsp_scp & tf::SCP_CTL_STAT_DEBUG_MODE, 0);
    assert_eq!(report.en_sw_error_restored, Some(true));
    assert_eq!(*hw.mmio.get(&tf::FUSE_EN_SW_OVERRIDE).unwrap(), 0);
    assert!(all_gates_open(&hw));
    assert!(!hw.wrote_wdata && !hw.wrote_cmd_write);
}

#[test]
fn policy_unreadable_fails_after_shadow_verify_and_restores_entry_state() {
    let mut hw = FakeHardware::new(0x168);
    hw.policy_unreadable = true;
    let (report, _shadows) = run_stage(&mut hw);
    assert_eq!(report.result, Err(tf::Error::PolicyUnreadable));
    assert_eq!(report.en_sw_error_restored, Some(true));
    assert_eq!(*hw.mmio.get(&tf::FUSE_EN_SW_OVERRIDE).unwrap(), 0);
    assert!(all_gates_open(&hw));
}

#[test]
fn capability_not_persistent_fails_with_gates_still_open() {
    let mut hw = FakeHardware::new(0x168);
    hw.persist_lcap = false;
    let (report, _shadows) = run_stage(&mut hw);
    assert_eq!(report.result, Err(tf::Error::CapabilityNotPersistent));
    assert!(all_gates_open(&hw));
    assert!(hw.writes.iter().all(|&(off, _)| !tf::GATES.iter().any(|g| g.addr == off)));
    // EN_SW stays active on capability failure (body itself succeeded).
    assert_eq!(*hw.mmio.get(&tf::FUSE_EN_SW_OVERRIDE).unwrap(), 1);
}

// ---- TLS config edge cases -------------------------------------------------

#[test]
fn tls_edge_cases_do_not_fake_success() {
    // Port not Gen3-capable -> port TLS skipped, GPU TLS still set.
    let mut hw = FakeHardware::new(0x168);
    hw.port_cfg.insert(0x58 + 0x0c, 0x0045_3d01);
    let (report, _sh) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert!(report.gpu_tls_set);
    assert!(!report.port_tls_set);
    assert_eq!(*hw.gpu_cfg.get(&(0x78 + 0x30)).unwrap() & 0xf, 3);

    // TLS write rejected by config access -> false verdict.
    let mut hw = FakeHardware::new(0x168);
    hw.tls_write_reject = true;
    let (report, _sh) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert!(!report.gpu_tls_set && !report.port_tls_set);

    // Write claims success but read-back stays stale -> false verdict.
    let mut hw = FakeHardware::new(0x168);
    hw.tls_write_stale = true;
    let (report, _sh) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert!(!report.gpu_tls_set && !report.port_tls_set);

    // Already TLS=3 -> true without a write.
    let mut hw = FakeHardware::new(0x168);
    hw.gpu_cfg.insert(0x78 + 0x30, 0x3);
    let (report, _sh) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert!(report.gpu_tls_set);
    assert!(hw.cfg_writes.iter().all(|&(t, _, _)| t != tf::PciTarget::Gpu));
}

#[test]
fn tls_frozen_field_prevents_write() {
    let mut hw = FakeHardware::new(0x168);
    // LnkCtl2 frozen bit 0x400 set -> TLS must not be written.
    hw.gpu_cfg.insert(0x78 + 0x30, 0x0000_0401);
    let (report, _sh) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert!(!report.gpu_tls_set);
    assert!(hw.cfg_writes.iter().all(|&(t, o, _)| !(t == tf::PciTarget::Gpu && o == 0x78 + 0x30)));
}

// ---- post-FLR verification -------------------------------------------------

#[test]
fn post_flr_verifies_persisting_shadows_open_gates_and_reapplies_policy_tls() {
    let mut hw = FakeHardware::new(0x168);
    let (report, _shadows) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert_eq!(gate_values(&hw), [0xffff_ffff; 4]);

    hw.simulate_flr();
    // Before re-apply the function-level policy is reset and capability is
    // back to cold Gen1, while the volatile shadows persist.
    assert_eq!(*hw.mmio.get(&tf::XVE_PRIV_MISC1).unwrap(), 0);
    let post = tf::post_flr_verify(&mut hw);
    assert_eq!(post.result, Ok(()));
    assert!(post.gates_open);
    assert_eq!(post.en_sw, 1);
    assert_eq!(post.disable_gen3, 0);
    assert_eq!(post.boot_gen23_dis, 0);
    assert_eq!(post.boot_gen3_dis, 0);
    assert_eq!(post.sm_speed_select_or, 0);
    assert_eq!(post.priv_sec_en, 1);
    assert_eq!(post.gsp_dbg_dis, 1);
    assert_eq!(post.wdata, 0);
    assert_eq!(post.lcap_before & 0xf, 1);
    assert_eq!(post.lcap_after & 0xf, 3);
    assert_ne!(post.lcap_after & 0xf, 0);
    assert_ne!(post.lcap2_after & 0x8, 0);
    assert!(post.gpu_tls_set && post.port_tls_set);
    assert_eq!(*hw.mmio.get(&tf::XVE_PRIV_MISC1).unwrap(), 0x60b4_ad00);
    assert_eq!(*hw.mmio.get(&tf::XP3G_VAL0).unwrap(), 0);
    assert_eq!(*hw.mmio.get(&tf::XP3G_OVR0).unwrap(), 1);
    assert_eq!(*hw.mmio.get(&tf::XVE_VSEC_HIERARCHY).unwrap(), 0x0000_1001);
    assert_eq!(*hw.gpu_cfg.get(&(0x78 + 0x30)).unwrap() & 0xf, 3);
    assert_eq!(*hw.port_cfg.get(&(0x58 + 0x30)).unwrap() & 0xf, 3);
}

#[test]
fn post_flr_fails_when_shadow_override_lost_or_gen3_state_broken() {
    // Lost EN_SW_OVERRIDE -> PostFlrState, policy untouched.
    let mut hw = FakeHardware::new(0x168);
    let (report, _sh) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    hw.simulate_flr();
    hw.mmio.insert(tf::FUSE_EN_SW_OVERRIDE, 0);
    let post = tf::post_flr_verify(&mut hw);
    assert_eq!(post.result, Err(tf::Error::PostFlrState));
    assert_eq!(*hw.mmio.get(&tf::XVE_PRIV_MISC1).unwrap(), 0);

    // Gates closed by a reset are reported as such but do not fail post-FLR
    // (the clean FLR + persistent shadows are the acceptance key; gate state
    // is informational and no gate close is required).
    let mut hw = FakeHardware::new(0x168);
    let (report, _sh) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    hw.simulate_flr();
    for gate in tf::GATES {
        hw.mmio.insert(gate.addr, tf::GATE_CANONICAL_CLOSED);
    }
    let post = tf::post_flr_verify(&mut hw);
    assert_eq!(post.result, Ok(()));
    assert!(!post.gates_open);

    // Gen3 disable re-armed -> PostFlrState.
    let mut hw = FakeHardware::new(0x168);
    let (report, _sh) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    hw.simulate_flr();
    hw.mmio.insert(tf::FUSE_OPT_DISABLE_GEN3_SPEED, 1);
    let post = tf::post_flr_verify(&mut hw);
    assert_eq!(post.result, Err(tf::Error::PostFlrState));
    assert_eq!(post.disable_gen3, 1);

    // SM speed select re-armed -> PostFlrState.
    let mut hw = FakeHardware::new(0x168);
    let (report, _sh) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    hw.simulate_flr();
    hw.mmio.insert(tf::FUSE_OPT_SM_SPEED_SELECT_START + 3 * 4, 1);
    let post = tf::post_flr_verify(&mut hw);
    assert_eq!(post.result, Err(tf::Error::PostFlrState));
}

#[test]
fn post_flr_fails_on_policy_unreadable_nonzero_wdata_and_lost_capability() {
    let mut hw = FakeHardware::new(0x168);
    let (report, _sh) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    hw.simulate_flr();
    hw.policy_unreadable = true;
    let post = tf::post_flr_verify(&mut hw);
    assert_eq!(post.result, Err(tf::Error::PolicyUnreadable));

    let mut hw = FakeHardware::new(0x168);
    let (report, _sh) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    hw.simulate_flr();
    hw.persist_lcap = false;
    let post = tf::post_flr_verify(&mut hw);
    assert_eq!(post.result, Err(tf::Error::CapabilityNotPersistent));
    assert_eq!(post.lcap_after & 0xf, 1);

    let mut hw = FakeHardware::new(0x168);
    let (report, _sh) = run_stage(&mut hw);
    assert_eq!(report.result, Ok(()));
    hw.simulate_flr();
    // WDATA becomes non-zero during the post-FLR re-read window: policy/TLS
    // runs first, then WDATA is checked before the final capability verdict.
    hw.mmio.insert(tf::FUSE_WDATA, 1);
    let post = tf::post_flr_verify(&mut hw);
    assert_eq!(post.result, Err(tf::Error::WdataNonZero));
}

// ---- invariant: model never writes FUSE_WDATA / CMD_WRITE on any path -----

#[test]
fn no_fault_path_writes_fuse_wdata_or_cmd_write() {
    let cases: [fn(&mut FakeHardware); 5] = [
        |hw| hw.sense_timeout = true,
        |hw| hw.sense_bad = true,
        |hw| hw.force_debug_bit = true,
        |hw| hw.policy_unreadable = true,
        |hw| hw.persist_lcap = false,
    ];
    for (index, setup) in cases.iter().enumerate() {
        let mut hw = FakeHardware::new(0x168);
        setup(&mut hw);
        let (report, _sh) = run_stage(&mut hw);
        assert!(report.result.is_err(), "case {index} must fail");
        assert!(!hw.wrote_wdata, "case {index} wrote FUSE_WDATA");
        assert!(!hw.wrote_cmd_write, "case {index} issued CMD_WRITE");
        assert!(
            !hw.writes.iter().any(|&(_, value)| value == u32::MAX),
            "case {index} wrote 0xffffffff"
        );
        assert!(all_gates_open(&hw), "case {index} must leave gates open");
        assert!(
            hw.writes.iter().all(|&(off, _)| !tf::GATES.iter().any(|g| g.addr == off)),
            "case {index} issued a gate-close write"
        );
    }
}

#[test]
fn all_gates_open_helper_requires_all_four_tu11x_gates() {
    let mut gates = [0xffff_ffffu32; tf::GATE_COUNT];
    assert!(tf::all_gates_open(&gates));
    // The FLR state observed in issue #536: only FLOORSWEEP_PLM is closed.
    gates[1] = tf::GATE_CANONICAL_CLOSED;
    assert!(!tf::all_gates_open(&gates));
    gates[1] = 0xffff_ffff;
    gates[3] = 0xbadf_5040;
    assert!(!tf::all_gates_open(&gates));
}
