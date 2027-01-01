//! Host-side tests for the Turing CMP 40HX/50HX (`10de:1f0b` / `10de:1e09`)
//! minimal volatile PCIe Gen3 fuse-shadow stage (CMP 30HX `2189` routes to
//! the standard TU11x four-gate flow and is accepted by the identity gate).
//!
//! `loader` only builds for `x86_64-unknown-uefi` and has no test harness,
//! so - same `#[path]` pattern as `identity.rs` - this test includes the real
//! pure module `loader/src/cmp_fuse_core.rs` verbatim. The FakeHardware
//! behavior model mirrors the upstream `core/tests/gen3.rs` model (sense
//! Row-0 zeroing, masked registers exposing real values, SCP debug bit,
//! capability persistence, TLS control writes) with additional fault knobs.
//!
//! The payload chain test at the bottom uses the `sim` crate's privilege
//! model (`FakeGpu` + `run_payload_chain`) to pin that the falcgen
//! `--gate cmp40hx` (aliases `40hx`, `cmp-gen3`) six-write payload opens
//! FEAT_PLM + the three Gen3 gates
//! and brings WPR2 down, does not touch SS0/SS1/FLOORSWEEP, leaves FEAT_PLM
//! open for the host selector phase, and that the stackpivot terminal's
//! cleanup writes do not touch FEAT_PLM or the three gates. The host stage
//! never closes any gate (keep-open shape), tested below.
//!
//! Scope note: this cut intentionally covers only the minimal Gen3 stage.
//! +2 SM/TPC, RT/TTU, SM speed-select clearing, DEVID swap and driver-side
//! policy are deferred; tests assert those shadows are left alone.

extern crate alloc;

#[path = "../../loader/src/pci_cap_core.rs"]
mod pci_cap_core;

#[path = "../../loader/src/cmp_fuse_core.rs"]
mod cmp_fuse_core;

use cmp_fuse_core as cf;
use std::collections::BTreeMap;

const FUSE_CTRL_CMD_WRITE: u32 = 2;
const DEFERRED_TTU: u32 = 0x0002_1168;
const DEFERRED_SPEED_START: u32 = 0x0002_17d4;
const DEFERRED_SPEED_COUNT: u32 = 7;
const DEFERRED_TPC_DISABLE: u32 = 0x0002_1760;
const DEFERRED_DEVID_OVR_DIS: u32 = 0x0002_1584;
const DEFERRED_DEVIDA: u32 = 0x0002_14d8;
const DEFERRED_DEVIDB: u32 = 0x0002_156c;

struct FakeHardware {
    mmio: BTreeMap<u32, u32>,
    gpu_cfg: BTreeMap<u8, u32>,
    port_cfg: BTreeMap<u8, u32>,
    sense_polls: u32,
    sense_timeout: bool,
    sense_bad: bool,
    force_debug_stuck: bool,
    persist_lcap: bool,
    mutate_deferred: bool,
    stuck_shadow: Option<u32>,
    tls_write_reject: bool,
    tls_write_stale: bool,
    wrote_wdata: bool,
    wrote_cmd_write: bool,
    wrote_masked_ff: Vec<u32>,
    debugctrl_sense_seen: bool,
    writes: Vec<(u32, u32)>,
    cfg_writes: Vec<(cf::PciTarget, u8, u16)>,
    delays_us: Vec<u32>,
}

impl FakeHardware {
    fn new() -> Self {
        let mut mmio = BTreeMap::new();
        mmio.insert(0, 0x1660_00a1);
        mmio.insert(cf::TU10X_FEAT_SS0, cf::SS0_FULL);
        mmio.insert(cf::TU10X_FEAT_SS1, cf::SS1_FULL);
        mmio.insert(cf::WPR2_HI, 0);
        mmio.insert(cf::WPR2_LO, cf::WPR2_LO_DOWN);
        // Keep-open handoff: the loader selector phase writes SS0/SS1 under
        // the open FEAT_PLM and leaves the gate open (project default since
        // the 2026-11-08 bench).
        mmio.insert(cf::TU10X_FEAT_PLM, 0xffff_ffff);
        mmio.insert(cf::SEC2_CPU, 0x10);
        mmio.insert(cf::SEC2_MBOX0, 0);
        mmio.insert(cf::GSP_CPU, 0x10);

        // Gates initially open after the falcgen --gate cmp40hx Booter run.
        for gate in cf::GATES {
            mmio.insert(gate.addr, 0xffff_ffff);
        }

        // Fuse controller IDLE, FUSE_WDATA == 0, override off, debug off.
        mmio.insert(cf::FUSE_CTRL, cf::FUSE_CTRL_STATE_IDLE);
        mmio.insert(cf::FUSE_WDATA, 0);
        mmio.insert(cf::FUSE_EN_SW_OVERRIDE, 0);
        mmio.insert(cf::FUSE_DEBUGCTRL, 0);

        // Representative security shadows cleared by the Row-0 sense, one
        // PLM-poisoned read, and the three masked Gen3 disable shadows.
        mmio.insert(0x0002_1410, 1);
        mmio.insert(cf::FUSE_OPT_PRIV_SEC_EN, 1);
        mmio.insert(0x0002_163c, 1);
        mmio.insert(cf::FUSE_OPT_GSP_DEBUG_DIS, 1);
        mmio.insert(0x0002_1178, 0xbadf_510c);
        for off in [0x0002_1210u32, 0x0002_1214, 0x0002_121c, 0x0002_1238] {
            mmio.insert(off, 0xffff_ffff);
        }
        mmio.insert(cf::FUSE_OPT_DISABLE_GEN3_SPEED, 1);
        mmio.insert(cf::FUSE_OPT_PCIE_BOOT_GEN23_DIS, 1);
        mmio.insert(cf::FUSE_OPT_PCIE_BOOT_GEN3_DIS, 1);

        // Deferred-feature shadows: the host stage must restore these to
        // their captured values and must not repurpose them.
        mmio.insert(DEFERRED_TTU, 0);
        for index in 0..DEFERRED_SPEED_COUNT {
            mmio.insert(DEFERRED_SPEED_START + index * 4, 6);
        }
        mmio.insert(DEFERRED_TPC_DISABLE, 1);
        mmio.insert(DEFERRED_DEVID_OVR_DIS, 1);
        mmio.insert(DEFERRED_DEVIDA, 0x1f0b);
        mmio.insert(DEFERRED_DEVIDB, 0x1f4b);

        mmio.insert(cf::SEC2_SCP_CTL_STAT, 0x0000_0002);
        mmio.insert(cf::GSP_SCP_CTL_STAT, 0x0000_0002);

        mmio.insert(cf::XVE_VSEC_HIERARCHY, 0x0000_1000);
        mmio.insert(cf::XP3G_VAL0, 0x0000_0001);
        mmio.insert(cf::XP3G_OVR0, 0x0000_0000);
        mmio.insert(cf::XP_PL_CYA0, 0x0000_000c);
        mmio.insert(cf::XP_LINK_CFG0, 0x0004_0000);
        mmio.insert(cf::XP_PL_LINK_RATE, 0x0002_0000);
        mmio.insert(cf::XVE_LINK_CAP, 0x0045_3d01);
        mmio.insert(cf::XVE_LINK_CAP2, 0x0000_0002);
        mmio.insert(cf::XVE_VSEC_DEVICE, 0x0000_0000);
        mmio.insert(cf::XP3G_STATUS0, 0x0000_0001);

        let mut gpu_cfg = BTreeMap::new();
        gpu_cfg.insert(0x00, 0x1f0b_10de);
        gpu_cfg.insert(0x08, 0x0300_00a1);
        gpu_cfg.insert(0x0c, 0x0000_0000);
        gpu_cfg.insert(0x34, 0x0000_0078);
        gpu_cfg.insert(0x78, 0x0002_0010); // PCIe cap v2, endpoint (type 0)
        gpu_cfg.insert(0x78 + 0x0c, 0x0045_3d03);
        gpu_cfg.insert(0x78 + 0x10, 0x1101_0040);
        gpu_cfg.insert(0x78 + 0x2c, 0x0000_000e);
        gpu_cfg.insert(0x78 + 0x30, 0x0000_0001); // TLS=1

        let mut port_cfg = BTreeMap::new();
        port_cfg.insert(0x00, 0x1483_1022);
        port_cfg.insert(0x08, 0x0604_0000);
        port_cfg.insert(0x0c, 0x0001_0000); // bridge header type 1
        port_cfg.insert(0x18, 0x0010_1000); // pri=0, sec=0x10, sub=0x10
        port_cfg.insert(0x34, 0x0000_0058);
        port_cfg.insert(0x58, 0x0042_0010); // PCIe cap v2, root port (type 4)
        port_cfg.insert(0x58 + 0x0c, 0x0045_3d03);
        port_cfg.insert(0x58 + 0x10, 0x1101_0040);
        port_cfg.insert(0x58 + 0x2c, 0x0000_000e);
        port_cfg.insert(0x58 + 0x30, 0x0000_0001); // TLS=1

        Self {
            mmio,
            gpu_cfg,
            port_cfg,
            sense_polls: 0,
            sense_timeout: false,
            sense_bad: false,
            force_debug_stuck: false,
            persist_lcap: true,
            mutate_deferred: false,
            stuck_shadow: None,
            tls_write_reject: false,
            tls_write_stale: false,
            wrote_wdata: false,
            wrote_cmd_write: false,
            wrote_masked_ff: Vec::new(),
            debugctrl_sense_seen: false,
            writes: Vec::new(),
            cfg_writes: Vec::new(),
            delays_us: Vec::new(),
        }
    }

    fn update_scp(&mut self) {
        if self.force_debug_stuck {
            self.mmio
                .insert(cf::SEC2_SCP_CTL_STAT, cf::SCP_CTL_STAT_DEBUG_MODE | 2);
            self.mmio
                .insert(cf::GSP_SCP_CTL_STAT, cf::SCP_CTL_STAT_DEBUG_MODE | 2);
            return;
        }
        let sec2_dis = *self.mmio.get(&0x0002_163c).unwrap_or(&0);
        let gsp_dis = *self.mmio.get(&cf::FUSE_OPT_GSP_DEBUG_DIS).unwrap_or(&0);
        let debug = cf::SCP_CTL_STAT_DEBUG_MODE | 2;
        self.mmio
            .insert(cf::SEC2_SCP_CTL_STAT, if sec2_dis == 1 { 0x2 } else { debug });
        self.mmio
            .insert(cf::GSP_SCP_CTL_STAT, if gsp_dis == 1 { 0x2 } else { debug });
    }

    fn update_link_caps(&mut self) {
        if !self.persist_lcap {
            return;
        }
        let en = *self.mmio.get(&cf::FUSE_EN_SW_OVERRIDE).unwrap_or(&0);
        let g3 = *self
            .mmio
            .get(&cf::FUSE_OPT_DISABLE_GEN3_SPEED)
            .unwrap_or(&1);
        let g23 = *self
            .mmio
            .get(&cf::FUSE_OPT_PCIE_BOOT_GEN23_DIS)
            .unwrap_or(&1);
        let bg3 = *self
            .mmio
            .get(&cf::FUSE_OPT_PCIE_BOOT_GEN3_DIS)
            .unwrap_or(&1);
        let misc = *self.mmio.get(&cf::XVE_PRIV_MISC1).unwrap_or(&0);
        if en == 1 && g3 == 0 && g23 == 0 && bg3 == 0 && misc == 0x60b4_ad00 {
            self.mmio.insert(cf::XVE_LINK_CAP, 0x0045_3d03);
            self.mmio.insert(cf::XVE_LINK_CAP2, 0x0000_000e);
        }
    }

    fn mmio_read(&mut self, offset: u32) -> u32 {
        if offset == cf::FUSE_CTRL && self.sense_polls > 0 {
            if self.sense_bad {
                return 0xbadf_5040;
            }
            self.sense_polls -= 1;
            if self.sense_polls == 0 {
                self.mmio
                    .insert(cf::FUSE_CTRL, cf::FUSE_CTRL_STATE_IDLE);
            }
        }
        *self.mmio.get(&offset).unwrap_or(&0)
    }

    fn mmio_write(&mut self, offset: u32, value: u32) {
        self.writes.push((offset, value));
        if offset == cf::FUSE_WDATA {
            self.wrote_wdata = true;
        }
        if offset == cf::FUSE_CTRL && (value & cf::FUSE_CTRL_CMD_MASK) == FUSE_CTRL_CMD_WRITE {
            self.wrote_cmd_write = true;
        }
        if matches!(
            offset,
            cf::FUSE_OPT_DISABLE_GEN3_SPEED
                | cf::FUSE_OPT_PCIE_BOOT_GEN23_DIS
                | cf::FUSE_OPT_PCIE_BOOT_GEN3_DIS
                | DEFERRED_TTU
        ) && value == u32::MAX
        {
            self.wrote_masked_ff.push(offset);
        }
        if offset == cf::FUSE_CTRL && value == cf::FUSE_CTRL_CMD_SENSE_CTRL {
            let dbg = *self.mmio.get(&cf::FUSE_DEBUGCTRL).unwrap_or(&0);
            if dbg & cf::FUSE_DEBUGCTRL_SENSE_ZERO != 0 {
                self.debugctrl_sense_seen = true;
                // Row-0 zeroing clears the security shadows and exposes the
                // real masked values; the restore loop must write the
                // non-masked pre-values back and skip the masked set.
                self.mmio.insert(0x0002_1410, 0);
                self.mmio.insert(cf::FUSE_OPT_PRIV_SEC_EN, 0);
                self.mmio.insert(0x0002_163c, 0);
                self.mmio.insert(cf::FUSE_OPT_GSP_DEBUG_DIS, 0);
                self.mmio.insert(0x0002_1210, 0x1234_5678);
                self.mmio.insert(0x0002_1214, 0x9abc_def0);
                self.mmio.insert(0x0002_121c, 0x0000_0042);
                self.mmio.insert(0x0002_1238, 0x0000_0001);
                if self.mutate_deferred {
                    // Simulate sense touching deferred-feature shadows: the
                    // restore loop must bring every one back to its pre-value.
                    self.mmio.insert(DEFERRED_TTU, 1);
                    for index in 0..DEFERRED_SPEED_COUNT {
                        self.mmio
                            .insert(DEFERRED_SPEED_START + index * 4, 0);
                    }
                    self.mmio.insert(DEFERRED_TPC_DISABLE, 0);
                    self.mmio.insert(DEFERRED_DEVID_OVR_DIS, 0x1111);
                    self.mmio.insert(DEFERRED_DEVIDA, 0x2222);
                    self.mmio.insert(DEFERRED_DEVIDB, 0x3333);
                }
                self.update_scp();
            }
            self.sense_polls = if self.sense_timeout { 6000 } else { 8 };
            self.mmio.insert(cf::FUSE_CTRL, 0x0001_0003);
            return;
        }
        if self.stuck_shadow == Some(offset) {
            return;
        }
        self.mmio.insert(offset, value);
        self.update_scp();
        self.update_link_caps();
    }
}

impl cf::MmioIo for FakeHardware {
    fn read32(&mut self, offset: u32) -> u32 {
        self.mmio_read(offset)
    }
    fn write32(&mut self, offset: u32, value: u32) {
        self.mmio_write(offset, value)
    }
}

impl cf::CmpIo for FakeHardware {
    fn config_read(&mut self, target: cf::PciTarget, offset: u8) -> u32 {
        match target {
            cf::PciTarget::Gpu => *self.gpu_cfg.get(&offset).unwrap_or(&0),
            cf::PciTarget::UpstreamPort => *self.port_cfg.get(&offset).unwrap_or(&0),
        }
    }

    fn config_write16(&mut self, target: cf::PciTarget, offset: u8, value: u16) -> bool {
        self.cfg_writes.push((target, offset, value));
        if self.tls_write_reject {
            return false;
        }
        if self.tls_write_stale {
            return true;
        }
        let map = match target {
            cf::PciTarget::Gpu => &mut self.gpu_cfg,
            cf::PciTarget::UpstreamPort => &mut self.port_cfg,
        };
        let aligned = offset & !3;
        let cur = *map.get(&aligned).unwrap_or(&0);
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

fn run_hw(hw: &mut FakeHardware) -> cf::Report {
    run_hw_dev(hw, cf::CMP40_DEVICE_ID)
}

fn run_hw_dev(hw: &mut FakeHardware, device_id: u16) -> cf::Report {
    let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
    cf::run(hw, &mut shadows, cf::RunOptions { device_id })
}

fn gate_values(hw: &FakeHardware) -> [u32; cf::GATE_COUNT] {
    let mut out = [0u32; cf::GATE_COUNT];
    for (i, gate) in cf::GATES.iter().enumerate() {
        out[i] = *hw.mmio.get(&gate.addr).unwrap_or(&0);
    }
    out
}

// ---- config / identity gating -------------------------------------------

#[test]
fn plan_is_off_by_default_and_admits_the_three_cmp_mining_cards() {
    assert_eq!(cf::plan(false, cf::CMP40_DEVICE_ID), cf::ArmPlan::Off);
    assert_eq!(cf::plan(false, 0x1f07), cf::ArmPlan::Off);
    for allowed in [
        cf::CMP40_DEVICE_ID,
        cf::CMP50_DEVICE_ID,
        cf::CMP30_DEVICE_ID,
    ] {
        assert_eq!(
            cf::plan(true, allowed),
            cf::ArmPlan::Allowed { device_id: allowed },
            "CMP mining card {allowed:#06x} must be admitted"
        );
    }
    for other in [0x1f06u16, 0x1f07, 0x1e04, 0x2504, 0x1f0b ^ 1] {
        assert_eq!(
            cf::plan(true, other),
            cf::ArmPlan::Refused(cf::Refuse::UnsupportedDevice(other)),
            "non-CMP device {other:#06x} must be refused with zero writes"
        );
    }
}

#[test]
fn cmp50hx_tu102_runs_the_shared_cmp_gen3_host_stage() {
    // CMP 50HX is TU102 (die 0x162) and shares the TU10x six-write payload +
    // host stage with CMP 40HX. The preflight accepts die 0x162, the three
    // Gen3 gates, and the complete host flow succeeds with all checks.
    let mut hw = FakeHardware::new();
    hw.mmio.insert(0, 0x1620_00a1);
    hw.gpu_cfg.insert(0x00, 0x1e09_10de);
    hw.mmio.insert(DEFERRED_DEVIDA, 0x1e09);
    let report = run_hw_dev(&mut hw, cf::CMP50_DEVICE_ID);
    assert_eq!(report.result, Ok(()));
    assert_eq!(
        hw.mmio.get(&cf::FUSE_OPT_DISABLE_GEN3_SPEED).copied(),
        Some(0)
    );
    assert_eq!(
        hw.mmio.get(&cf::FUSE_OPT_PCIE_BOOT_GEN23_DIS).copied(),
        Some(0)
    );
    assert_eq!(
        hw.mmio.get(&cf::FUSE_OPT_PCIE_BOOT_GEN3_DIS).copied(),
        Some(0)
    );
    assert_eq!(hw.mmio.get(&cf::XP3G_OVR0).copied(), Some(1));
    assert_eq!(hw.mmio.get(&cf::XVE_LINK_CAP).copied(), Some(0x0045_3d03));
    assert_eq!(hw.mmio.get(&cf::XVE_LINK_CAP2).copied(), Some(0x0000_000e));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn payload_sha_gate_rejects_wrong_length_and_foreign_bytes() {
    assert!(!cf::payload_sha256_matches(&[]));
    assert!(!cf::payload_sha256_matches(&[0u8; cf::PAYLOAD_BYTES]));
    let mut fake = vec![0u8; cf::PAYLOAD_BYTES];
    fake[0] = 0xAA;
    assert!(!cf::payload_sha256_matches(&fake));
    assert_eq!(cf::PAYLOAD_BYTES, 0xFA00);
}

// ---- minimal Gen3 happy path --------------------------------------------

#[test]
fn happy_path_resenses_clears_three_gen3_disables_applies_policy_tls_and_leaves_gates_open() {
    let mut hw = FakeHardware::new();
    let report = run_hw(&mut hw);

    assert_eq!(report.result, Ok(()));
    assert!(!hw.wrote_wdata, "FUSE_WDATA must never be written");
    assert!(!hw.wrote_cmd_write, "CMD_WRITE must never be issued");
    assert!(hw.wrote_masked_ff.is_empty());
    assert!(
        !hw.writes.iter().any(|&(_, v)| v == u32::MAX),
        "no 0xffffffff register write may be issued"
    );
    assert!(hw.debugctrl_sense_seen, "DEBUGCTRL bit5 must be set for the sense");
    assert_eq!(*hw.mmio.get(&cf::FUSE_DEBUGCTRL).unwrap(), 0);
    assert!(
        hw.writes
            .iter()
            .any(|&(a, v)| a == cf::FUSE_CTRL && v == cf::FUSE_CTRL_CMD_SENSE_CTRL),
        "CMD_SENSE_CTRL must be issued"
    );
    assert_eq!(report.shadows_restored, 4);
    assert_eq!(report.shadow_restore_failed, 0);
    assert_eq!(report.en_sw, 1);
    assert_eq!(report.disable_gen3, 0);
    assert_eq!(report.boot_gen23_dis, 0);
    assert_eq!(report.boot_gen3_dis, 0);
    assert_eq!(report.priv_sec_en, 1);
    assert_eq!(report.gsp_dbg_dis, 1);
    assert_eq!(report.sec2_scp & cf::SCP_CTL_STAT_DEBUG_MODE, 0);
    assert_eq!(report.gsp_scp & cf::SCP_CTL_STAT_DEBUG_MODE, 0);
    assert!(report.gpu_tls_set);
    assert!(report.port_tls_set);
    assert!(hw.delays_us.contains(&10) && hw.delays_us.contains(&200));

    // Masked Gen3 disables got zero, not restored pre-values.
    assert_eq!(*hw.mmio.get(&cf::FUSE_OPT_DISABLE_GEN3_SPEED).unwrap(), 0);
    assert_eq!(*hw.mmio.get(&cf::FUSE_OPT_PCIE_BOOT_GEN23_DIS).unwrap(), 0);
    assert_eq!(*hw.mmio.get(&cf::FUSE_OPT_PCIE_BOOT_GEN3_DIS).unwrap(), 0);

    // Minimal scope: deferred feature shadows are never written at all on
    // the normal path (no TTU, no speed-select clear, no TPC, no DEVID swap).
    for &(addr, value) in &hw.writes {
        assert_ne!(addr, DEFERRED_TTU, "RT/TTU is deferred");
        assert!(
            !(DEFERRED_SPEED_START..DEFERRED_SPEED_START + DEFERRED_SPEED_COUNT * 4)
                .contains(&addr),
            "SM speed-select is deferred"
        );
        assert_ne!(addr, DEFERRED_TPC_DISABLE, "+2 SM/TPC is deferred");
        assert_ne!(addr, DEFERRED_DEVID_OVR_DIS, "DEVID swap is deferred");
        assert_ne!(addr, DEFERRED_DEVIDA, "DEVID swap is deferred");
        assert_ne!(addr, DEFERRED_DEVIDB, "DEVID swap is deferred");
        let _ = value;
    }
    assert_eq!(*hw.mmio.get(&DEFERRED_TTU).unwrap(), 0);

    // Policy writes.
    assert_eq!(*hw.mmio.get(&cf::XVE_VSEC_HIERARCHY).unwrap(), 0x0000_0001);
    assert_eq!(*hw.mmio.get(&cf::XVE_PRIV_MISC1).unwrap(), 0x60b4_ad00);
    assert_eq!(*hw.mmio.get(&cf::XP3G_VAL0).unwrap(), 0);
    assert_eq!(*hw.mmio.get(&cf::XP3G_OVR0).unwrap(), 1);
    assert_eq!(*hw.mmio.get(&cf::XP_PL_CYA0).unwrap(), 0x0000_0000);
    assert_eq!(*hw.mmio.get(&cf::XP_LINK_CFG0).unwrap(), 0x000c_0000);
    assert_eq!(*hw.mmio.get(&cf::XP_PL_LINK_RATE).unwrap(), 0x0006_0000);
    assert_eq!(*hw.gpu_cfg.get(&(0x78 + 0x30)).unwrap() & 0xf, 3);
    assert_eq!(*hw.port_cfg.get(&(0x58 + 0x30)).unwrap() & 0xf, 3);
    assert_eq!(report.lcap, 0x0045_3d03);
    assert_eq!(report.lcap2, 0x0000_000e);

    // All PLM gates stay open (keep-open shape; host stage writes none).
    assert_eq!(gate_values(&hw), [0xffff_ffff; cf::GATE_COUNT]);
    assert!(
        hw.writes
            .iter()
            .all(|&(a, _)| !cf::GATES.iter().any(|g| g.addr == a)),
        "host phase must not write any PLM gate: {:x?}",
        hw.writes
    );
    assert_eq!(*hw.mmio.get(&cf::TU10X_FEAT_PLM).unwrap(), 0xffff_ffff);
    assert_eq!(cf::GATE_COUNT, 3);
    assert!(!cf::GATES.iter().any(|g| g.addr == 0x0002_10dc));
}

#[test]
fn deferred_shadows_are_restored_to_pre_values_not_repurposed() {
    let mut hw = FakeHardware::new();
    hw.mutate_deferred = true;
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Ok(()));

    // Sense changed the deferred shadows; the restore loop brings them back
    // to their pre-values, and no feature write repurposes them.
    assert_eq!(*hw.mmio.get(&DEFERRED_TTU).unwrap(), 0);
    for index in 0..DEFERRED_SPEED_COUNT {
        assert_eq!(
            *hw.mmio
                .get(&(DEFERRED_SPEED_START + index * 4))
                .unwrap(),
            6
        );
    }
    assert_eq!(*hw.mmio.get(&DEFERRED_TPC_DISABLE).unwrap(), 1);
    assert_eq!(*hw.mmio.get(&DEFERRED_DEVID_OVR_DIS).unwrap(), 1);
    assert_eq!(*hw.mmio.get(&DEFERRED_DEVIDA).unwrap(), 0x1f0b);
    assert_eq!(*hw.mmio.get(&DEFERRED_DEVIDB).unwrap(), 0x1f4b);

    for &(addr, value) in &hw.writes {
        if addr == DEFERRED_TTU {
            assert_eq!(value, 0, "TTU must only be restored, never enabled");
        }
        if (DEFERRED_SPEED_START..DEFERRED_SPEED_START + DEFERRED_SPEED_COUNT * 4)
            .contains(&addr)
        {
            assert_eq!(value, 6, "speed-select must only be restored, never cleared");
        }
        if addr == DEFERRED_TPC_DISABLE {
            assert_eq!(value, 1, "TPC disable must only be restored, never cleared");
        }
        if addr == DEFERRED_DEVID_OVR_DIS {
            assert_eq!(value, 1, "DEVID control must only be restored");
        }
        if addr == DEFERRED_DEVIDA {
            assert_eq!(value, 0x1f0b, "DEVIDA must only be restored, never swapped");
        }
        if addr == DEFERRED_DEVIDB {
            assert_eq!(value, 0x1f4b, "DEVIDB must only be restored, never swapped");
        }
    }
}

#[test]
fn tls_gpu_and_port_success_and_unsupported_conditions() {
    // old & 0x410 != 0 on the GPU endpoint: no TLS write, endpoint false.
    let mut hw = FakeHardware::new();
    hw.gpu_cfg.insert(0x78 + 0x30, 0x0000_0011);
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert!(!report.gpu_tls_set);
    assert!(report.port_tls_set);
    assert_eq!(*hw.gpu_cfg.get(&(0x78 + 0x30)).unwrap(), 0x0000_0011);

    // write16 rejected by firmware: no read-back, endpoints false.
    let mut hw = FakeHardware::new();
    hw.tls_write_reject = true;
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert!(!report.gpu_tls_set);
    assert!(!report.port_tls_set);
    assert_eq!(*hw.gpu_cfg.get(&(0x78 + 0x30)).unwrap() & 0xf, 1);
    assert_eq!(*hw.port_cfg.get(&(0x58 + 0x30)).unwrap() & 0xf, 1);

    // stale read-back (write accepted but did not stick): endpoint false.
    let mut hw = FakeHardware::new();
    hw.tls_write_stale = true;
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert!(!report.gpu_tls_set);
    assert!(!report.port_tls_set);

    // Gen2-only upstream port: skipped/untouched, GPU endpoint still set.
    let mut hw = FakeHardware::new();
    hw.port_cfg.insert(0x58 + 0x0c, 0x0045_3d02);
    hw.port_cfg.insert(0x58 + 0x2c, 0x0000_0006);
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert!(report.gpu_tls_set);
    assert!(!report.port_tls_set);
    assert_eq!(*hw.port_cfg.get(&(0x58 + 0x30)).unwrap() & 0xf, 1);

    // No PCIe capability: flags stay false, result still Ok (upstream).
    let mut hw = FakeHardware::new();
    hw.gpu_cfg.insert(0x34, 0);
    hw.port_cfg.insert(0x34, 0);
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert!(!report.gpu_tls_set);
    assert!(!report.port_tls_set);
}

// ---- fault injection -----------------------------------------------------

#[test]
fn preflight_refuses_gates_not_all_open_and_unsupported_devices_without_fuse_writes() {
    // One gate still closed.
    let mut hw = FakeHardware::new();
    hw.mmio.insert(cf::GATES[2].addr, 0xffff_ff8f);
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Err(cf::Error::Preflight));
    assert!(
        hw.writes.iter().all(|&(a, _)| a != cf::GATES[2].addr),
        "closed gate must not be written by the refused preflight"
    );
    assert!(
        hw.writes.is_empty(),
        "preflight refusal must not write anything (no gate close): {:x?}",
        hw.writes
    );
    assert_eq!(*hw.mmio.get(&cf::GATES[2].addr).unwrap(), 0xffff_ff8f);
    assert!(!hw.debugctrl_sense_seen);

    // Unsupported device (GeForce TU106) and 30HX/TU116 direct-stage misuse
    // defense in depth: gates open, no fuse or gate writes.
    for refused in [0x1f07u16, cf::CMP30_DEVICE_ID] {
        let mut hw = FakeHardware::new();
        let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
        let report = cf::run(
            &mut hw,
            &mut shadows,
            cf::RunOptions { device_id: refused },
        );
        assert_eq!(report.result, Err(cf::Error::Preflight), "device {refused:#06x}");
        assert!(
            hw.writes
                .iter()
                .all(|&(a, _)| !(0x0002_1000..0x0002_2000).contains(&a)),
            "no fuse-window writes on a refused device: {:x?}",
            hw.writes
        );
        assert!(
            hw.writes
                .iter()
                .all(|&(a, _)| !cf::GATES.iter().any(|g| g.addr == a)),
            "no gate writes on a refused device: {:x?}",
            hw.writes
        );
    }

    // FUSE_CTRL busy / command nonzero refuses before any write.
    let mut hw = FakeHardware::new();
    hw.mmio.insert(cf::FUSE_CTRL, (4 << 16) | 1);
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Err(cf::Error::Preflight));
    assert!(!hw.debugctrl_sense_seen);
}

#[test]
fn wdata_nonzero_refuses_and_leaves_gates_open() {
    let mut hw = FakeHardware::new();
    hw.mmio.insert(cf::FUSE_WDATA, 1);
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Err(cf::Error::WdataNonZero));
    assert!(cf::Error::WdataNonZero.checkpoint().contains("FUSE_WDATA"));
    assert!(!hw.wrote_wdata);
    assert_eq!(gate_values(&hw), [0xffff_ffff; cf::GATE_COUNT]);
    assert_eq!(report.en_sw_error_restored, Some(true));
    assert!(!hw.debugctrl_sense_seen, "must refuse before any sense");
}

#[test]
fn sense_timeout_and_bad_ctrl_restore_debugctrl_and_leaves_gates_open() {
    let mut hw = FakeHardware::new();
    hw.sense_timeout = true;
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Err(cf::Error::SenseTimeout));
    assert_eq!(*hw.mmio.get(&cf::FUSE_DEBUGCTRL).unwrap(), 0);
    assert_eq!(gate_values(&hw), [0xffff_ffff; cf::GATE_COUNT]);
    assert_eq!(report.en_sw_error_restored, Some(true));

    let mut hw = FakeHardware::new();
    hw.sense_bad = true;
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Err(cf::Error::SenseFailed));
    assert_eq!(*hw.mmio.get(&cf::FUSE_DEBUGCTRL).unwrap(), 0);
    assert_eq!(gate_values(&hw), [0xffff_ffff; cf::GATE_COUNT]);
}

#[test]
fn shadow_restore_readback_mismatch_fails_and_restores_en_sw_and_leaves_gates_open() {
    let mut hw = FakeHardware::new();
    hw.stuck_shadow = Some(0x0002_1410);
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Err(cf::Error::ShadowRestore));
    assert_eq!(report.shadows_restored, 3);
    assert_eq!(report.shadow_restore_failed, 1);
    assert_eq!(*hw.mmio.get(&cf::FUSE_EN_SW_OVERRIDE).unwrap(), 0);
    assert_eq!(report.en_sw_error_restored, Some(true));
    assert_eq!(gate_values(&hw), [0xffff_ffff; cf::GATE_COUNT]);
}

#[test]
fn shadow_verify_failures_fail_after_restore_and_leave_gates_open() {
    // Security shadow stuck low at pre=0: restore skips it, verify catches it.
    let mut hw = FakeHardware::new();
    hw.mmio.insert(cf::FUSE_OPT_PRIV_SEC_EN, 0);
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Err(cf::Error::ShadowVerify));
    assert_eq!(report.priv_sec_en, 0);
    assert_eq!(gate_values(&hw), [0xffff_ffff; cf::GATE_COUNT]);

    let mut hw = FakeHardware::new();
    hw.mmio.insert(cf::FUSE_OPT_GSP_DEBUG_DIS, 0);
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Err(cf::Error::ShadowVerify));
    assert_eq!(report.gsp_dbg_dis, 0);
    assert_eq!(gate_values(&hw), [0xffff_ffff; cf::GATE_COUNT]);

    let mut hw = FakeHardware::new();
    hw.force_debug_stuck = true;
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Err(cf::Error::ShadowVerify));
    assert_ne!(report.sec2_scp & cf::SCP_CTL_STAT_DEBUG_MODE, 0);
    assert_eq!(gate_values(&hw), [0xffff_ffff; cf::GATE_COUNT]);
}

#[test]
fn policy_register_badf_fails_with_gates_open() {
    let mut hw = FakeHardware::new();
    hw.mmio.insert(cf::XVE_VSEC_HIERARCHY, 0xbadf_5040);
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Err(cf::Error::PolicyUnreadable));
    assert_eq!(gate_values(&hw), [0xffff_ffff; cf::GATE_COUNT]);
    assert_eq!(*hw.mmio.get(&cf::FUSE_EN_SW_OVERRIDE).unwrap(), 0);
}

#[test]
fn capability_not_persistent_fails_with_gates_open() {
    let mut hw = FakeHardware::new();
    hw.persist_lcap = false;
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Err(cf::Error::CapabilityNotPersistent));
    assert_eq!(report.lcap & 0xf, 1);
    assert_eq!(gate_values(&hw), [0xffff_ffff; cf::GATE_COUNT]);
}

#[test]
fn native_state_fails_when_feat_plm_not_open_or_wpr2_wrong() {
    // Keep-open handoff requires the open 0xffffffff read-back.
    let mut hw = FakeHardware::new();
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Ok(()));

    for closed in [0xffff_ff8f_u32, 0xffff_ffef] {
        let mut hw = FakeHardware::new();
        hw.mmio.insert(cf::TU10X_FEAT_PLM, closed);
        let report = run_hw(&mut hw);
        assert_eq!(report.result, Err(cf::Error::NativeState));
        assert_eq!(gate_values(&hw), [0xffff_ffff; cf::GATE_COUNT]);
    }

    let mut hw = FakeHardware::new();
    hw.mmio.insert(cf::WPR2_LO, 0x1111_0000);
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Err(cf::Error::NativeState));

    let mut hw = FakeHardware::new();
    hw.mmio.insert(cf::GSP_CPU, 0);
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Err(cf::Error::NativeState));
}

#[test]
fn handoff_keeps_feat_plm_open_and_host_phase_never_writes_it() {
    let mut hw = FakeHardware::new();
    let report = run_hw(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert_eq!(*hw.mmio.get(&cf::TU10X_FEAT_PLM).unwrap(), 0xffff_ffff);
    assert!(
        !hw.writes.iter().any(|&(a, _)| a == cf::TU10X_FEAT_PLM),
        "keep-open handoff: the fuse-shadow host phase must not close FEAT_PLM"
    );
}

// ---- register classification ---------------------------------------------

#[test]
fn bar_ready_classifies_expected_turing_boot0() {
    assert!(cf::bar_ready(0x1660_00a1));
    assert!(cf::bar_ready(0x1620_00a1));
    assert!(!cf::bar_ready(0x1720_00a1));
    assert!(!cf::bar_ready(0xffff_ffff));
    assert!(!cf::bar_ready(0xbadf_5040));
}

// ---- payload chain: gates stay open for the host phase -------------------

#[test]
fn falcgen_cmp40hx_six_write_chain_opens_feat_and_gates_and_terminal_leaves_them_open() {
    // Mirror of tools/falcgen --gate cmp40hx (aliases 40hx, cmp-gen3):
    // TU102 six-write stackpivot grammar with CMP40HX_WRITES. Keep in sync with
    // tools/falcgen/src/synth.rs (pinned by the 237cb5b0... golden test and
    // the ignored recipes6_probe six-write replay).
    let chain: [(u32, u32); 6] = [
        (0x0040_9650, 0xffff_ffff), // FEAT_PLM open (host writes SS0/SS1)
        (0x0002_10e0, 0xffff_ffff), // DEBUGCTRL_PLM
        (0x0008_8ab4, 0xffff_ffff), // XVE_B_PLM
        (0x0008_e1b0, 0xffff_ffff), // XP3G_PLM0
        (0x001f_a828, 0x0000_0000), // WPR2_HI down
        (0x001f_a824, 0x1fff_fe00), // WPR2_LO down
    ];
    assert!(!chain.iter().any(|&(a, _)| a == 0x0002_10dc));
    assert!(!chain.iter().any(|&(a, _)| a == 0x0040_9664 || a == 0x0040_966c));
    assert!(!chain
        .iter()
        .any(|&(a, v)| a == 0x0040_9650 && v == 0xffff_ff8f));
    let mut gpu = sim::FakeGpu::new_locked_cold(None);
    let rb = sim::run_payload_chain(&mut gpu, &chain);
    assert_eq!(rb, chain, "heavy-secure payload writes all land");
    assert_eq!(
        gpu.read(cf::TU10X_FEAT_PLM),
        0xffff_ffff,
        "FEAT_PLM stays open for the host selector phase"
    );
    for gate in cf::GATES {
        assert_eq!(gpu.read(gate.addr), 0xffff_ffff, "gate open for host phase");
    }
    assert_ne!(
        gpu.read(0x0002_10dc),
        0xffff_ffff,
        "FLOORSWEEP_PLM must not be opened in the minimal Gen3 cut"
    );
    assert_eq!(gpu.read(cf::WPR2_HI), 0);
    assert_eq!(gpu.read(cf::WPR2_LO), 0x1fff_fe00);

    // Stackpivot terminal cleanup (D27 PRI writes + mailbox park) does not
    // touch FEAT_PLM or the three gates.
    for &(off, val) in &[
        (0xD200u32, 0u32),
        (0xD100, 0x8E18),
        (0xD200, 0xC2),
        (0xD100, 0x8E08),
        (0x1000, 0),
        (0x10100, 0x101),
    ] {
        gpu.force_write(off, val);
    }
    assert_eq!(gpu.read(cf::TU10X_FEAT_PLM), 0xffff_ffff);
    for gate in cf::GATES {
        assert_eq!(
            gpu.read(gate.addr),
            0xffff_ffff,
            "terminal cleanup must not re-lock {}",
            gate.name
        );
    }
    assert_eq!(cf::plan(false, 0x1f0b), cf::ArmPlan::Off);
}


// ---- local TU106 1f07 reverse TPC probe --------------------------------

struct Fake2070 {
    mmio: BTreeMap<u32, u32>,
    sense_polls: u32,
    sense_timeout: bool,
    sense_bad: bool,
    stuck_status: bool,
    stuck_target: bool,
    stuck_shadow: Option<u32>,
    row0_zeroed: bool,
    wrote_wdata: bool,
    wrote_cmd_write: bool,
    writes: Vec<(u32, u32)>,
}

impl Fake2070 {
    fn new() -> Self {
        let mut mmio = BTreeMap::new();
        mmio.insert(0, 0x1660_00a1);
        for gate in cf::ALL_GATES {
            mmio.insert(gate.addr, 0xffff_ffff);
        }
        mmio.insert(cf::FUSE_CTRL, cf::FUSE_CTRL_STATE_IDLE);
        mmio.insert(cf::FUSE_WDATA, 0);
        mmio.insert(cf::FUSE_EN_SW_OVERRIDE, 0);
        mmio.insert(cf::FUSE_DEBUGCTRL, 0);
        // WDATA-probe baseline registers: stock WDATA gate closed, control
        // PLMs open, OPT_SECURE write-secure shadow = 1.
        mmio.insert(cf::FUSE_WDATA_PLM, 0xffff_ff8f);
        mmio.insert(cf::FUSE_CTRL_PLM, 0xffff_ffff);
        mmio.insert(cf::FUSE_OPT_PLM, 0xffff_ffff);
        mmio.insert(cf::FUSE_OPT_SECURE_WDATA_WR_SECURE, 1);
        mmio.insert(cf::FUSE_OPT_SECURE_CTRL_WR_SECURE, 0);
        mmio.insert(cf::FUSE_CRC_STATUS, 0x55);
        mmio.insert(cf::FUSE_ENABLE_PROGRAM_STATUS, 1);
        mmio.insert(cf::FUSE_DISABLE_PROGRAM_STATUS, 0);
        mmio.insert(cf::FUSE_DISABLE_SW_OVERRIDE_STATUS, 1);
        // Upstream PCIE_GEN3_CMP40HX_RESEARCH: the eight Row-0 security
        // shadows drop 1 -> 0 on sense and restore cleanly under EN_SW.
        for off in [
            0x0002_1410u32,
            cf::FUSE_OPT_PRIV_SEC_EN,
            0x0002_163c,
            0x0002_1640,
            0x0002_1644,
            0x0002_16fc,
            cf::FUSE_OPT_GSP_DEBUG_DIS,
            0x0002_1778,
        ] {
            mmio.insert(off, 1);
        }
        // Non-overridable Row-0 shadows (stock 0x4 / 0x1): sense-zero drops
        // them to 0 and EN_SW_OVERRIDE cannot write them back.
        mmio.insert(cf::FUSE_OPT_PRIVKEY_ACC_DIS, 4);
        mmio.insert(cf::FUSE_OPT_SFK_ACC_DIS, 1);
        // Upstream categories the restore loop must skip: PLM-blocked reads
        // and stock 0xffffffff values.
        mmio.insert(0x0002_1178, 0xbadf_510c);
        for off in [0x0002_1210u32, 0x0002_1214, 0x0002_121c, 0x0002_1238] {
            mmio.insert(off, 0xffff_ffff);
        }
        mmio.insert(cf::SEC2_SCP_CTL_STAT, 0x0000_0002);
        mmio.insert(cf::GSP_SCP_CTL_STAT, 0x0000_0002);
        // 36-SM stock bootstrap surface: GPC0..2 each 6 TPCs on.
        for gpc in 0..cf::TPC_GPC_COUNT {
            let (opt_dis, def, cp, ctrl, status) = cf::TPC_GPC_REGS[gpc];
            mmio.insert(opt_dis, 0);
            mmio.insert(def, 0);
            mmio.insert(cp, 0);
            mmio.insert(ctrl, 0);
            mmio.insert(status, 0);
        }
        Self {
            mmio,
            sense_polls: 0,
            sense_timeout: false,
            sense_bad: false,
            stuck_status: false,
            stuck_target: false,
            stuck_shadow: None,
            row0_zeroed: false,
            wrote_wdata: false,
            wrote_cmd_write: false,
            writes: Vec::new(),
        }
    }

    fn read(&mut self, offset: u32) -> u32 {
        if offset == cf::FUSE_CTRL && self.sense_polls > 0 {
            if self.sense_bad {
                return 0xbadf_5040;
            }
            self.sense_polls -= 1;
            if self.sense_polls == 0 {
                self.mmio.insert(cf::FUSE_CTRL, cf::FUSE_CTRL_STATE_IDLE);
            }
        }
        *self.mmio.get(&offset).unwrap_or(&0)
    }

    fn write(&mut self, offset: u32, value: u32) {
        self.writes.push((offset, value));
        if offset == cf::FUSE_WDATA {
            self.wrote_wdata = true;
        }
        if offset == cf::FUSE_CTRL && (value & cf::FUSE_CTRL_CMD_MASK) == FUSE_CTRL_CMD_WRITE {
            self.wrote_cmd_write = true;
        }
        if offset == cf::FUSE_CTRL && value == cf::FUSE_CTRL_CMD_SENSE_CTRL {
            let dbg = *self.mmio.get(&cf::FUSE_DEBUGCTRL).unwrap_or(&0);
            if dbg & cf::FUSE_DEBUGCTRL_SENSE_ZERO != 0 {
                // Row-0/1 sense clears the eight security shadows and drops
                // the two non-overridable Row-0 shadows to zero.
                for off in [
                    0x0002_1410u32,
                    cf::FUSE_OPT_PRIV_SEC_EN,
                    0x0002_163c,
                    0x0002_1640,
                    0x0002_1644,
                    0x0002_16fc,
                    cf::FUSE_OPT_GSP_DEBUG_DIS,
                    0x0002_1778,
                ] {
                    self.mmio.insert(off, 0);
                }
                self.mmio.insert(cf::FUSE_OPT_PRIVKEY_ACC_DIS, 0);
                self.mmio.insert(cf::FUSE_OPT_SFK_ACC_DIS, 0);
                self.row0_zeroed = true;
                self.mmio.insert(cf::SEC2_SCP_CTL_STAT, cf::SCP_CTL_STAT_DEBUG_MODE | 2);
                self.mmio.insert(cf::GSP_SCP_CTL_STAT, cf::SCP_CTL_STAT_DEBUG_MODE | 2);
            }
            self.sense_polls = if self.sense_timeout { 6000 } else { 8 };
            self.mmio.insert(cf::FUSE_CTRL, 0x0001_0003);
            return;
        }
        if self.row0_zeroed
            && matches!(
                offset,
                cf::FUSE_OPT_PRIVKEY_ACC_DIS | cf::FUSE_OPT_SFK_ACC_DIS
            )
        {
            return;
        }
        if self.stuck_shadow == Some(offset) {
            return;
        }
        let is_tpc_target = cf::TPC_GPC_REGS
            .iter()
            .any(|&(opt, _, _, ctrl, _)| offset == opt || offset == ctrl);
        if self.stuck_target && is_tpc_target {
            return;
        }
        self.mmio.insert(offset, value);
        if offset == cf::FUSE_OPT_SECURE_WDATA_WR_SECURE {
            // 2026-12-28 TU106 silicon (10de:1f07): an accepted write to the
            // secure WDATA shadow drives the paired FUSEWDATA_PLM write
            // nibble — 0 -> 0xffffffff, restore to 1 -> back to 0xffffff8f.
            let plm = self.mmio.get(&cf::FUSE_WDATA_PLM).copied().unwrap_or(0);
            if value == 0 {
                self.mmio.insert(cf::FUSE_WDATA_PLM, plm | 0x0000_0070);
            } else {
                self.mmio.insert(cf::FUSE_WDATA_PLM, plm & !0x0000_0070);
            }
        }
        if is_tpc_target && !self.stuck_status {
            for &(opt, _, _, ctrl, status) in &cf::TPC_GPC_REGS {
                let opt_v = *self.mmio.get(&opt).unwrap_or(&0);
                let ctrl_v = *self.mmio.get(&ctrl).unwrap_or(&0);
                self.mmio.insert(status, opt_v | ctrl_v);
            }
        }
        if self.mmio.get(&cf::FUSE_OPT_PRIV_SEC_EN).copied() == Some(1)
            && self.mmio.get(&cf::FUSE_OPT_GSP_DEBUG_DIS).copied() == Some(1)
        {
            self.mmio.insert(cf::SEC2_SCP_CTL_STAT, 0x0000_0002);
            self.mmio.insert(cf::GSP_SCP_CTL_STAT, 0x0000_0002);
        }
    }
}

impl cf::MmioIo for Fake2070 {
    fn read32(&mut self, offset: u32) -> u32 {
        self.read(offset)
    }
    fn write32(&mut self, offset: u32, value: u32) {
        self.write(offset, value);
    }
}

impl cf::CmpIo for Fake2070 {
    fn config_read(&mut self, _target: cf::PciTarget, _offset: u8) -> u32 {
        u32::MAX
    }
    fn config_write16(&mut self, _target: cf::PciTarget, _offset: u8, _value: u16) -> bool {
        false
    }
    fn delay_us(&mut self, _microseconds: u32) {}
}

fn run_tpc_masks(hw: &mut Fake2070, masks: [u32; cf::TPC_GPC_COUNT]) -> cf::TpcProbeReport {
    let (target_sms, _) = cf::tpc_mask_plan(masks).unwrap_or((0, 0));
    let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
    cf::run_tpc_probe(
        hw,
        &mut shadows,
        cf::TpcProbeOptions {
            device_id: cf::TU106_2070_DEVICE_ID,
            target_sms,
            masks,
        },
    )
}

fn run_tpc_target(hw: &mut Fake2070, target_sms: u32) -> cf::TpcProbeReport {
    let masks = cf::tpc_target_masks(target_sms)
        .map(|(m, _)| m)
        .unwrap_or([0; cf::TPC_GPC_COUNT]);
    let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
    cf::run_tpc_probe(
        hw,
        &mut shadows,
        cf::TpcProbeOptions {
            device_id: cf::TU106_2070_DEVICE_ID,
            target_sms,
            masks,
        },
    )
}

fn run_tpc(hw: &mut Fake2070) -> cf::TpcProbeReport {
    run_tpc_target(hw, 34)
}

fn run_wdata_probe(hw: &mut Fake2070) -> cf::WdataProbeReport {
    let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
    cf::run_wdata_probe(hw, &mut shadows)
}

#[test]
fn wdata_probe_zero_write_accepts_reads_back_restores_and_never_touches_otp() {
    let mut hw = Fake2070::new();
    let report = run_wdata_probe(&mut hw);

    assert_eq!(report.result, Ok(()));
    assert_eq!(report.wdata_wr_secure_before, 1);
    assert!(report.write0_attempted);
    assert_eq!(report.wdata_wr_secure_write0_rb, 0);
    assert!(report.write0_accepted, "0x2148c write 0 must read back 0");
    assert_eq!(report.wdata_wr_secure_restored, 1);
    assert!(report.restored);
    assert_eq!(report.wdata, 0);
    assert_eq!(report.en_sw, 1);
    assert!(!cf::poison(report.fuse_ctrl_after));
    assert_eq!(report.fuse_ctrl_after & cf::FUSE_CTRL_CMD_MASK, 0);
    assert!(!hw.wrote_wdata, "FUSE_WDATA must never be written");
    assert!(!hw.wrote_cmd_write, "CMD_WRITE must never be issued");
    assert!(hw
        .writes
        .contains(&(cf::FUSE_OPT_SECURE_WDATA_WR_SECURE, 0)));
    assert!(hw
        .writes
        .contains(&(cf::FUSE_OPT_SECURE_WDATA_WR_SECURE, 1)));
    assert_eq!(
        *hw.mmio.get(&cf::FUSE_OPT_SECURE_WDATA_WR_SECURE).unwrap(),
        1,
        "target shadow must be restored to stock 1"
    );
    assert_eq!(
        *hw.mmio.get(&cf::FUSE_DEBUGCTRL).unwrap(),
        0,
        "DEBUGCTRL must be restored after the Row-0/1 sense"
    );
    assert_eq!(
        report.wdata_plm_before, 0xffff_ff8f,
        "stock FUSEWDATA_PLM starts at 0xffffff8f"
    );
    assert_eq!(
        report.wdata_plm_after_write0, 0xffff_ffff,
        "silicon 2026-12-28: accepted 0-write auto-opens FUSEWDATA_PLM"
    );
    assert_eq!(
        *hw.mmio.get(&cf::FUSE_WDATA_PLM).unwrap(),
        0xffff_ff8f,
        "FUSEWDATA_PLM must snap back once 0x2148c is restored to 1"
    );
    // The 0x210c0..0x210ff PLM-band scan must have been read-only: no probe
    // write ever lands inside the band.
    let band_end = cf::plm_band_offset(cf::FUSE_PLM_BAND_WORDS);
    assert!(
        hw.writes
            .iter()
            .all(|(off, _)| *off < cf::FUSE_PLM_BAND_START || *off >= band_end),
        "the PLM band scan must never write"
    );
}

#[test]
fn wdata_probe_plm_band_scan_is_read_only_and_tracks_wdata_pairing() {
    let mut hw = Fake2070::new();
    let report = run_wdata_probe(&mut hw);

    assert_eq!(report.result, Ok(()));
    let idx = ((cf::FUSE_WDATA_PLM - cf::FUSE_PLM_BAND_START) / 4) as usize;
    assert_eq!(cf::plm_band_offset(idx), cf::FUSE_WDATA_PLM);
    assert_eq!(
        report.plm_band_before[idx],
        0xffff_ff8f,
        "stock band must show FUSEWDATA_PLM at 0xffffff8f"
    );
    assert!(cf::plm_like(report.plm_band_before[idx]));
    assert!(cf::plm_like(0xffff_fffc), "0xfffffffc is a PLM encoding (L2/L3-read class)");
    assert!(cf::plm_like(0xffff_ffef), "0xffffffef is a PLM encoding (L0 write closed)");
    assert!(cf::plm_like(0xffff_ffff), "0xffffffff is an opened PLM");
    assert!(!cf::plm_like(0xbadf_5040), "badf poison is not a PLM");
    assert!(!cf::plm_like(0), "zero is not a PLM");
    assert!(cf::plm_candidate(0xffff_ff8f));
    assert!(cf::plm_candidate(0xffff_fffc));
    assert!(cf::plm_candidate(0xffff_ffff));
    assert!(!cf::plm_candidate(0x0000_000f), "small ints are not PLM candidates");
    assert!(!cf::plm_candidate(0x1234_567f), "top byte must be 0xff");
    // The write0 delta must show up only on the FUSEWDATA_PLM word.
    assert_eq!(
        report.plm_band_after_write0[idx], 0xffff_ffff,
        "accepted 0-write must auto-open the paired PLM in the band"
    );
    for (index, before) in report.plm_band_before.iter().enumerate() {
        let expected = if index == idx {
            0xffff_ffff
        } else {
            *before
        };
        assert_eq!(
            report.plm_band_after_write0[index],
            expected,
            "band word {index} must not change beyond the pairing"
        );
    }
    let band_end = cf::plm_band_offset(cf::FUSE_PLM_BAND_WORDS);
    assert!(
        hw.writes
            .iter()
            .all(|(off, _)| *off < cf::FUSE_PLM_BAND_START || *off >= band_end),
        "the PLM band scan must never write"
    );
    assert!(!hw.wrote_wdata, "FUSE_WDATA must never be written");
    assert!(!hw.wrote_cmd_write, "CMD_WRITE must never be issued");
}

#[test]
fn wdata_probe_reports_rejected_zero_readback_without_otp_writes() {
    let mut hw = Fake2070::new();
    hw.stuck_shadow = Some(cf::FUSE_OPT_SECURE_WDATA_WR_SECURE);
    let report = run_wdata_probe(&mut hw);

    assert_eq!(report.result, Ok(()));
    assert_eq!(report.wdata_wr_secure_write0_rb, 1);
    assert!(!report.write0_accepted, "rejected 0 must be reported as not accepted");
    assert_eq!(report.wdata_wr_secure_restored, 1);
    assert!(report.restored);
    assert!(!hw.wrote_wdata, "FUSE_WDATA must never be written");
    assert!(!hw.wrote_cmd_write, "CMD_WRITE must never be issued");
    let idx = ((cf::FUSE_WDATA_PLM - cf::FUSE_PLM_BAND_START) / 4) as usize;
    assert_eq!(
        report.plm_band_after_write0[idx],
        0xffff_ff8f,
        "rejected write0 must not open the paired FUSEWDATA_PLM in the band"
    );
}

#[test]
fn wdata_probe_refuses_nonzero_wdata_before_any_write() {
    let mut hw = Fake2070::new();
    hw.mmio.insert(cf::FUSE_WDATA, 1);
    let report = run_wdata_probe(&mut hw);

    assert_eq!(report.result, Err(cf::WdataProbeError::WdataNonZero));
    assert!(hw.writes.is_empty(), "preflight refusal must perform zero writes");
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_probe_plan_is_off_by_default_and_only_allows_1f07() {
    assert_eq!(
        cf::plan_tpc_probe(false, cf::TU106_2070_DEVICE_ID),
        cf::TpcArmPlan::Off
    );
    assert_eq!(
        cf::plan_tpc_probe(true, cf::TU106_2070_DEVICE_ID),
        cf::TpcArmPlan::Allowed {
            device_id: cf::TU106_2070_DEVICE_ID
        }
    );
    for other in [0x1f0bu16, 0x1f06, 0x2189, 0x2504, 0x1f07 ^ 1] {
        assert_eq!(
            cf::plan_tpc_probe(true, other),
            cf::TpcArmPlan::Refused(cf::Refuse::UnsupportedDevice(other))
        );
    }
}

#[test]
fn tpc_reverse_probe_disables_one_tpc_36_to_34_and_keeps_all_gates_open() {
    let mut hw = Fake2070::new();
    let report = run_tpc(&mut hw);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.active_tpcs_before, 18);
    assert_eq!(report.active_sms_before, 36);
    assert_eq!(report.active_tpcs_after, 17);
    assert_eq!(report.active_sms_after, 34);
    assert_eq!(report.target_sms, 34);
    assert_eq!(report.target_disabled_tpcs, 1);
    assert_eq!(report.target_masks, [1, 0, 0]);
    assert_eq!(report.status_before, [0, 0, 0]);
    assert_eq!(report.status_after, [1, 0, 0]);
    assert_eq!(report.opt_before, [0, 0, 0]);
    assert_eq!(report.ctrl_before, [0, 0, 0]);
    assert_eq!(report.opt_after, [1, 0, 0]);
    assert_eq!(report.ctrl_after, [1, 0, 0]);
    assert_eq!(report.en_sw, 1);
    assert_eq!(report.wdata, 0);
    assert_eq!(report.priv_sec_en, 1);
    assert_eq!(report.gsp_dbg_dis, 1);
    assert_eq!(report.sec2_scp & cf::SCP_CTL_STAT_DEBUG_MODE, 0);
    assert_eq!(report.gsp_scp & cf::SCP_CTL_STAT_DEBUG_MODE, 0);
    assert!(report.target_changed);
    assert_eq!(report.shadow_restore_failed, 0);
    assert_eq!(report.restore_failure_count, 0);
    assert_eq!(report.shadows_restored, 8);
    assert_eq!(report.non_overridable_dropped, 2);
    assert_eq!(report.non_overridable_after, [0, 0]);
    assert!(report.en_sw_forced);
    assert_eq!(report.en_sw_error_safe, None);
    assert!(!hw.wrote_wdata, "FUSE_WDATA must never be written");
    assert!(!hw.wrote_cmd_write, "CMD_WRITE must never be issued");
    assert!(
        !hw.writes.iter().any(|&(_, v)| v == u32::MAX),
        "no all-ones fuse-shadow write"
    );
    assert!(
        hw.writes
            .iter()
            .any(|&(a, v)| a == cf::FUSE_DEBUGCTRL && v & cf::FUSE_DEBUGCTRL_SENSE_ZERO != 0),
        "DEBUGCTRL bit5 sense-zero must be armed"
    );
    // All 8 gates stay open; host probe never writes a gate.
    for gate in cf::ALL_GATES {
        assert_eq!(hw.mmio.get(&gate.addr).copied(), Some(0xffff_ffff));
        assert!(
            hw.writes.iter().all(|&(a, _)| a != gate.addr),
            "probe must not write {}",
            gate.name
        );
    }
    // The eight Row-0 security shadows restored to their pre-sense values.
    for off in [
        0x0002_1410u32,
        cf::FUSE_OPT_PRIV_SEC_EN,
        0x0002_163c,
        0x0002_1640,
        0x0002_1644,
        0x0002_16fc,
        cf::FUSE_OPT_GSP_DEBUG_DIS,
        0x0002_1778,
    ] {
        assert_eq!(hw.mmio.get(&off).copied(), Some(1), "shadow {off:#x}");
    }
    // The two non-overridable Row-0 shadows stay 0 and are not written.
    assert_eq!(
        hw.mmio.get(&cf::FUSE_OPT_PRIVKEY_ACC_DIS).copied(),
        Some(0)
    );
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_SFK_ACC_DIS).copied(), Some(0));
    for off in [
        cf::FUSE_OPT_PRIVKEY_ACC_DIS,
        cf::FUSE_OPT_SFK_ACC_DIS,
    ] {
        assert!(
            hw.writes.iter().all(|&(a, _)| a != off),
            "non-overridable shadow {off:#x} must not be written"
        );
    }
}

#[test]
fn tpc_reverse_probe_refusals_write_nothing() {
    // Wrong device ID: preflight refuses before any MMIO write.
    for dev in [0x1f0b, 0x1f06, 0x2189] {
        let mut hw = Fake2070::new();
        let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
        let report = cf::run_tpc_probe(
            &mut hw,
            &mut shadows,
            cf::TpcProbeOptions {
                device_id: dev,
                target_sms: 34,
                masks: [1, 0, 0],
            },
        );
        assert_eq!(report.result, Err(cf::TpcError::Preflight));
        assert!(hw.writes.is_empty(), "refusal must be zero-write for {dev:#06x}");
    }

    // Any one of the 8 gates closed -> zero-write preflight refusal.
    let mut hw = Fake2070::new();
    hw.mmio.insert(cf::ALL_GATES[4].addr, 0xffff_ff8f);
    let report = run_tpc(&mut hw);
    assert_eq!(report.result, Err(cf::TpcError::Preflight));
    assert!(hw.writes.is_empty());

    // Already 34 SM / target bit set -> baseline refusal, zero writes.
    let mut hw = Fake2070::new();
    hw.mmio.insert(cf::FUSE_STATUS_OPT_TPC_GPC0, 1);
    let report = run_tpc(&mut hw);
    assert_eq!(report.result, Err(cf::TpcError::BaselineNot36));
    assert!(hw.writes.is_empty());

    // Nonzero FUSE_WDATA refuses before any write.
    let mut hw = Fake2070::new();
    hw.mmio.insert(cf::FUSE_WDATA, 1);
    let report = run_tpc(&mut hw);
    assert_eq!(report.result, Err(cf::TpcError::WdataNonZero));
    assert!(hw.writes.is_empty());

    // Invalid/out-of-range target SM values refuse with zero writes.
    for bad in [0u32, 17, 19, 35, 36, 100] {
        let mut hw = Fake2070::new();
        let report = run_tpc_target(&mut hw, bad);
        assert_eq!(report.result, Err(cf::TpcError::Preflight), "target {bad}");
        assert!(hw.writes.is_empty(), "target {bad} must be zero-write");
    }
}

#[test]
fn tpc_reverse_probe_error_path_restores_target_and_keeps_en_override_after_sense() {
    // STATUS does not track the write -> WriteFailed, wrapper restores target
    // shadows to 0. EN_SW_OVERRIDE is forced after Row-0 sense, so the error
    // path keeps it at 1 to preserve the restored security shadows.
    let mut hw = Fake2070::new();
    hw.stuck_status = true;
    let report = run_tpc(&mut hw);
    assert_eq!(report.result, Err(cf::TpcError::WriteFailed));
    assert_eq!(report.target_error_restored, Some(true));
    assert_eq!(report.en_sw_error_safe, Some(true));
    assert_eq!(report.en_sw, 1);
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_TPC_GPC0_DISABLE).copied(), Some(0));
    assert_eq!(hw.mmio.get(&cf::FUSE_CTRL_OPT_TPC_GPC0).copied(), Some(0));
    assert_eq!(hw.mmio.get(&cf::FUSE_STATUS_OPT_TPC_GPC0).copied(), Some(0));
    assert_eq!(hw.mmio.get(&cf::FUSE_EN_SW_OVERRIDE).copied(), Some(1));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PRIV_SEC_EN).copied(), Some(1));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GSP_DEBUG_DIS).copied(), Some(1));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_reverse_probe_shadow_failure_reports_offset_and_keeps_en_sw() {
    let mut hw = Fake2070::new();
    hw.stuck_shadow = Some(0x0002_1410);
    let report = run_tpc(&mut hw);
    assert_eq!(report.result, Err(cf::TpcError::ShadowRestore));
    assert_eq!(report.shadow_restore_failed, 1);
    assert_eq!(report.shadows_restored, 7);
    assert_eq!(report.restore_failure_count, 1);
    assert_eq!(
        report.restore_failures[0],
        cf::TpcShadowFailure {
            offset: 0x0002_1410,
            pre: 1,
            after: 0,
        }
    );
    assert_eq!(report.non_overridable_dropped, 2);
    assert_eq!(report.non_overridable_after, [0, 0]);
    assert!(report.en_sw_forced);
    assert_eq!(report.en_sw_error_safe, Some(true));
    assert_eq!(hw.mmio.get(&cf::FUSE_EN_SW_OVERRIDE).copied(), Some(1));
    assert!(!report.target_changed);
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_TPC_GPC0_DISABLE).copied(), Some(0));
    assert_eq!(hw.mmio.get(&cf::FUSE_CTRL_OPT_TPC_GPC0).copied(), Some(0));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}


#[test]
fn tpc_probe_marker_parses_sm_and_explicit_gpc_tpc_selection() {
    let default = cf::parse_tpc_probe_marker(b"").unwrap();
    assert_eq!(default.target_sms, 34);
    assert_eq!(default.masks, [1, 0, 0]);
    assert_eq!(
        cf::parse_tpc_probe_marker(
            b"TPC reverse probe: GPC0.TPC0 36 -> 34 SM via volatile fuse shadow; remove to disable"
        )
        .unwrap(),
        default
    );

    let sm18 = cf::parse_tpc_probe_marker(b"sm=18\n").unwrap();
    assert_eq!(sm18.target_sms, 18);
    assert_eq!(sm18.masks, [0x15, 0x15, 0x15]);
    let sm18_comment = cf::parse_tpc_probe_marker(
        b"TPC reverse probe\r\nsm=18 # next boot\r\n",
    )
    .unwrap();
    assert_eq!(sm18_comment, sm18);
    assert_eq!(cf::parse_tpc_probe_marker(b"sm=34").unwrap(), default);

    let sm24 = cf::parse_tpc_probe_marker(b"sm=24\n").unwrap();
    assert_eq!(sm24.target_sms, 24);
    assert_eq!(sm24.masks, [0x5, 0x5, 0x5]);

    // Explicit GPC/TPC list: two cuts per GPC, none of them pair-mates.
    let cut = cf::parse_tpc_probe_marker(
        b"sm=24\r\ncut=GPC0.TPC0,GPC0.TPC2, GPC1.TPC0, GPC1.TPC2, GPC2.TPC0, GPC2.TPC2 # 24 SM\r\n",
    )
    .unwrap();
    assert_eq!(cut.target_sms, 24);
    assert_eq!(cut.masks, [0x5, 0x5, 0x5]);

    // Lowercase and numeric shorthand also work.
    let cut2 = cf::parse_tpc_probe_marker(b"cut=gpc0.tpc0,1.1,2.5\n").unwrap();
    assert_eq!(cut2.target_sms, 30);
    assert_eq!(cut2.masks, [0x1, 0x2, 0x20]);

    // Explicit masks equivalent to the cut list.
    let masked = cf::parse_tpc_probe_marker(
        b"mask=GPC0:0x5,GPC1:0x5,GPC2:0x5\n",
    )
    .unwrap();
    assert_eq!(masked, sm24);

    for bad in [
        &b"sm=17"[..],
        &b"sm=19"[..],
        &b"sm=36"[..],
        &b"sm=4"[..],
        &b"sm=abc"[..],
        &b"sm=18\nsm=34"[..],
    ] {
        assert!(
            matches!(cf::parse_tpc_probe_marker(bad), Err(cf::TpcMarkerError::InvalidTargetSms(_))),
            "marker {bad:?} must be refused"
        );
    }
    for bad in [
        &b"sm=18\ncut=GPC0.TPC0,GPC0.TPC2\n"[..], // conflict: cut implies 32 SM? (3 cuts? 2 cuts -> 32 SM)
        &b"cut=GPC0.TPC0,GPC0.TPC0\n"[..],      // duplicate
        &b"cut=GPC0.TPC6\n"[..],                // TPC out of range
        &b"cut=GPC3.TPC0\n"[..],                // GPC out of range
        &b"cut=\n"[..],
        &b"mask=GPC0:0x3f\n"[..],               // empties GPC0
        &b"mask=GPC0:0x40\n"[..],               // bit outside 6 TPCs
        &b"cut=GPC0.TPC0\nmask=GPC0:0x1\n"[..], // two selectors
    ] {
        assert!(
            matches!(
                cf::parse_tpc_probe_marker(bad),
                Err(cf::TpcMarkerError::InvalidSelection)
                    | Err(cf::TpcMarkerError::ConflictingTarget(_))
            ),
            "explicit marker {bad:?} must be refused"
        );
    }
    assert_eq!(cf::tpc_target_masks(34), Some(([1, 0, 0], 1)));
    assert_eq!(cf::tpc_target_masks(18), Some(([0x15, 0x15, 0x15], 9)));
    assert_eq!(cf::tpc_target_masks(20), Some(([0x15, 0x15, 0x5], 8)));
    assert_eq!(cf::tpc_target_masks(24), Some(([0x5, 0x5, 0x5], 6)));
    assert_eq!(cf::tpc_target_masks(36), None);
    assert_eq!(cf::tpc_target_masks(16), None);
}

#[test]
fn tpc_default_masks_never_empty_a_candidate_pes_pair() {
    // Every even target 18..=34: each 6-TPC GPC mask may cut at most one TPC
    // from any 2-TPC grouping under both candidate Turing PES layouts:
    // contiguous pairs {0,1}/{2,3}/{4,5} and modulo-3 {0,3}/{1,4}/{2,5}.
    for sm in (18..=34).step_by(2) {
        let (masks, _) = cf::tpc_target_masks(sm).unwrap();
        for mask in masks {
            assert_ne!(mask, 0x3f, "GPC must keep at least one active TPC");
            for pair in [
                [0u32, 1u32],
                [2, 3],
                [4, 5],
                [0, 3],
                [1, 4],
                [2, 5],
            ] {
                let bits = (1 << pair[0]) | (1 << pair[1]);
                assert_ne!(mask & bits, bits, "sm={sm} mask={mask:#x} empties pair {pair:?}");
            }
        }
    }
}

#[test]
fn tpc_reverse_probe_target_18_disables_nine_tpcs_across_three_gpcs() {
    let mut hw = Fake2070::new();
    let report = run_tpc_target(&mut hw, 18);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.target_sms, 18);
    assert_eq!(report.target_disabled_tpcs, 9);
    assert_eq!(report.target_masks, [0x15, 0x15, 0x15]);
    assert_eq!(report.active_tpcs_before, 18);
    assert_eq!(report.active_sms_before, 36);
    assert_eq!(report.active_tpcs_after, 9);
    assert_eq!(report.active_sms_after, 18);
    assert_eq!(report.status_before, [0, 0, 0]);
    assert_eq!(report.status_after, [0x15, 0x15, 0x15]);
    assert_eq!(report.opt_before, [0, 0, 0]);
    assert_eq!(report.ctrl_before, [0, 0, 0]);
    assert_eq!(report.opt_after, [0x15, 0x15, 0x15]);
    assert_eq!(report.ctrl_after, [0x15, 0x15, 0x15]);
    assert_eq!(report.en_sw, 1);
    assert_eq!(report.wdata, 0);
    assert_eq!(report.priv_sec_en, 1);
    assert_eq!(report.gsp_dbg_dis, 1);
    assert_eq!(report.sec2_scp & cf::SCP_CTL_STAT_DEBUG_MODE, 0);
    assert_eq!(report.gsp_scp & cf::SCP_CTL_STAT_DEBUG_MODE, 0);
    assert_eq!(report.shadows_restored, 8);
    assert_eq!(report.shadow_restore_failed, 0);
    assert_eq!(report.non_overridable_dropped, 2);
    assert_eq!(report.non_overridable_after, [0, 0]);
    assert!(report.en_sw_forced);
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
    assert!(!hw.writes.iter().any(|&(_, v)| v == u32::MAX));
    for gate in cf::ALL_GATES {
        assert_eq!(hw.mmio.get(&gate.addr).copied(), Some(0xffff_ffff));
        assert!(hw.writes.iter().all(|&(a, _)| a != gate.addr));
    }
}

#[test]
fn tpc_reverse_probe_target_24_cuts_two_per_gpc_without_emptying_a_pair() {
    let mut hw = Fake2070::new();
    let report = run_tpc_target(&mut hw, 24);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.target_sms, 24);
    assert_eq!(report.target_disabled_tpcs, 6);
    assert_eq!(report.target_masks, [0x5, 0x5, 0x5]);
    assert_eq!(report.active_tpcs_before, 18);
    assert_eq!(report.active_sms_before, 36);
    assert_eq!(report.active_tpcs_after, 12);
    assert_eq!(report.active_sms_after, 24);
    assert_eq!(report.status_after, [0x5, 0x5, 0x5]);
    assert_eq!(report.opt_after, [0x5, 0x5, 0x5]);
    assert_eq!(report.ctrl_after, [0x5, 0x5, 0x5]);
    assert_eq!(report.shadows_restored, 8);
    assert_eq!(report.shadow_restore_failed, 0);
    assert_eq!(report.en_sw, 1);
    assert_eq!(report.wdata, 0);
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_reverse_probe_accepts_explicit_gpc_tpc_masks() {
    // Explicit file selection: GPC0.TPC0, GPC1.TPC1, GPC2.TPC5 -> [0x1, 0x2, 0x20],
    // 3 TPC disabled => 15 active TPC = 30 SM.
    let mut hw = Fake2070::new();
    let report = run_tpc_masks(&mut hw, [0x1, 0x2, 0x20]);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.target_sms, 30);
    assert_eq!(report.target_disabled_tpcs, 3);
    assert_eq!(report.target_masks, [0x1, 0x2, 0x20]);
    assert_eq!(report.active_tpcs_after, 15);
    assert_eq!(report.active_sms_after, 30);
    assert_eq!(report.status_after, [0x1, 0x2, 0x20]);
    assert_eq!(report.opt_after, [0x1, 0x2, 0x20]);
    assert_eq!(report.ctrl_after, [0x1, 0x2, 0x20]);
    assert_eq!(report.shadows_restored, 8);
    assert_eq!(report.en_sw, 1);
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_reverse_probe_rejects_mask_target_mismatch_without_writes() {
    let mut hw = Fake2070::new();
    let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
    let report = cf::run_tpc_probe(
        &mut hw,
        &mut shadows,
        cf::TpcProbeOptions {
            device_id: cf::TU106_2070_DEVICE_ID,
            target_sms: 24,
            masks: [0, 0, 0],
        },
    );
    assert_eq!(report.result, Err(cf::TpcError::Preflight));
    assert!(hw.writes.is_empty());
}

// ---- 20-series TPC unlock / lock-back core ------------------------------

struct FakeTpcEdit {
    mmio: BTreeMap<u32, u32>,
    gpcs: usize,
    width: u32,
    high_status: u32,
    sense_polls: u32,
    sense_timeout: bool,
    sense_bad: bool,
    stuck_status: bool,
    stuck_reg: Option<u32>,
    row0_zeroed: bool,
    wrote_wdata: bool,
    wrote_cmd_write: bool,
    writes: Vec<(u32, u32)>,
    /// Simulate a hardware GPC latch that opens when no non-DEF TPC disable
    /// bits remain in a GPC that started disabled.
    gpc_openable: bool,
    initial_gpc_off: u32,
    /// Model the hypothesis that GR_TOPO/RING_ENUM_GPC follow the live GPC
    /// latch only when OPT_GPC_DEFECTIVE is also cleared.
    topo_follows_gpc_def: bool,
    /// PRI ring command simulation knobs.
    ring_drop_cmd: bool,
    ring_timeout_cmd: bool,
    ring_fault_cmd: bool,
    ring_update_gpc: bool,
    ring_update_topo: bool,
    ring_selector_sticky: bool,
    ring_commands: Vec<u32>,
}

impl FakeTpcEdit {
    fn new(die_id: u32, gpcs: usize, width: u32, high_status: u32) -> Self {
        let mut mmio = BTreeMap::new();
        mmio.insert(0, (die_id << 20) | 0xa1);
        for gate in cf::ALL_GATES {
            mmio.insert(gate.addr, 0xffff_ffff);
        }
        mmio.insert(cf::FUSE_CTRL, cf::FUSE_CTRL_STATE_IDLE);
        mmio.insert(cf::FUSE_WDATA, 0);
        mmio.insert(cf::FUSE_EN_SW_OVERRIDE, 0);
        mmio.insert(cf::FUSE_DEBUGCTRL, 0);
        mmio.insert(cf::FUSE_STATUS_OPT_GPC, 0);
        mmio.insert(cf::FUSE_OPT_GPC_DISABLE, 0);
        mmio.insert(cf::FUSE_OPT_GPC_DISABLE_CP, 0);
        mmio.insert(cf::FUSE_OPT_GPC_DEFECTIVE, 0);
        mmio.insert(cf::FUSE_CTRL_OPT_GPC, 0);
        mmio.insert(cf::FUSE_OPT_PES_DISABLE, 0);
        mmio.insert(cf::FUSE_OPT_PES_DISABLE_CP, 0);
        let pes_absent = if width == 4 { 0x4 } else { 0 };
        for gpc in 0..gpcs {
            mmio.insert(cf::FUSE_CTRL_OPT_PES_GPC0 + (gpc as u32) * 4, 0);
            mmio.insert(cf::FUSE_STATUS_OPT_PES_GPC0 + (gpc as u32) * 4, pes_absent);
        }
        for off in [
            0x0002_1410u32,
            cf::FUSE_OPT_PRIV_SEC_EN,
            0x0002_163c,
            0x0002_1640,
            0x0002_1644,
            0x0002_16fc,
            cf::FUSE_OPT_GSP_DEBUG_DIS,
            0x0002_1778,
        ] {
            mmio.insert(off, 1);
        }
        mmio.insert(cf::FUSE_OPT_PRIVKEY_ACC_DIS, 4);
        mmio.insert(cf::FUSE_OPT_SFK_ACC_DIS, 1);
        mmio.insert(0x0002_1178, 0xbadf_510c);
        for off in [0x0002_1210u32, 0x0002_1214, 0x0002_121c, 0x0002_1238] {
            mmio.insert(off, 0xffff_ffff);
        }
        mmio.insert(cf::SEC2_SCP_CTL_STAT, 0x0000_0002);
        mmio.insert(cf::GSP_SCP_CTL_STAT, 0x0000_0002);
        for gpc in 0..gpcs {
            let (opt, def, cp, ctrl, status) = cf::tpc_edit_regs(gpc);
            mmio.insert(opt, 0);
            mmio.insert(def, 0);
            mmio.insert(cp, 0);
            mmio.insert(ctrl, 0);
            mmio.insert(status, high_status & !((1u32 << width) - 1));
        }
        // PRI ringmaster / topology baseline (stock all-GPC shape; tests that
        // fuse off a GPC call set_gpc_off which updates the counts).
        mmio.insert(cf::RING_COMMAND_DATA, 0x53);
        mmio.insert(cf::RING_COMMAND, 0);
        mmio.insert(cf::RING_START_RESULTS, 1);
        mmio.insert(cf::RING_INTERRUPT_STATUS0, 0);
        mmio.insert(cf::RING_INTERRUPT_STATUS1, 0);
        mmio.insert(cf::RING_GLOBAL_CTL, 0);
        mmio.insert(cf::RING_DEBUG, 0);
        mmio.insert(cf::RING_ENUM_GPC, gpcs as u32);
        mmio.insert(cf::RING_ENUM_FBP, 4);
        mmio.insert(cf::RING_ENUM_LTC, 8);
        mmio.insert(cf::RING_ENUM_SYS, 1);
        mmio.insert(cf::RING_PRIV_LEVEL_MASK, 0xffff_ff8f);
        mmio.insert(cf::RING_RESET_PRIV_LEVEL_MASK, 0xffff_ff8f);
        mmio.insert(cf::GR_TOPO_STATUS, 0x0804_0000 | gpcs as u32);
        for index in 0..cf::RING_GPC_RS_MAP_COUNT {
            mmio.insert(cf::RING_GPC_RS_MAP_BASE + (index as u32) * 4, 0);
        }
        Self {
            mmio,
            gpcs,
            width,
            high_status,
            sense_polls: 0,
            sense_timeout: false,
            sense_bad: false,
            stuck_status: false,
            stuck_reg: None,
            row0_zeroed: false,
            wrote_wdata: false,
            wrote_cmd_write: false,
            writes: Vec::new(),
            gpc_openable: false,
            initial_gpc_off: 0,
            topo_follows_gpc_def: false,
            ring_drop_cmd: false,
            ring_timeout_cmd: false,
            ring_fault_cmd: false,
            ring_update_gpc: false,
            ring_update_topo: false,
            ring_selector_sticky: false,
            ring_commands: Vec::new(),
        }
    }

    fn tu106() -> Self {
        Self::new(0x166, 3, 6, 0)
    }
    fn tu104() -> Self {
        Self::new(0x164, 6, 4, 0x30)
    }
    fn tu102() -> Self {
        Self::new(0x162, 6, 6, 0)
    }
    fn tu116() -> Self {
        Self::new(0x168, 3, 4, 0x30)
    }

    fn refresh_status(&mut self, gpc: usize) {
        let (opt, def, cp, ctrl, status) = cf::tpc_edit_regs(gpc);
        if self.stuck_status {
            return;
        }
        let wmask = (1u32 << self.width) - 1;
        let o = *self.mmio.get(&opt).unwrap_or(&0);
        let c = *self.mmio.get(&ctrl).unwrap_or(&0);
        let d = *self.mmio.get(&def).unwrap_or(&0);
        let p = *self.mmio.get(&cp).unwrap_or(&0);
        let low = (o | c | d | p) & wmask;
        self.mmio.insert(status, (self.high_status & !wmask) | low);
    }

    fn refresh_gpc_status(&mut self) {
        if self.gpc_openable {
            let gd = *self.mmio.get(&cf::FUSE_OPT_GPC_DISABLE).unwrap_or(&0);
            let cp = *self.mmio.get(&cf::FUSE_OPT_GPC_DISABLE_CP).unwrap_or(&0);
            let def = *self.mmio.get(&cf::FUSE_OPT_GPC_DEFECTIVE).unwrap_or(&0);
            let mut sg = *self.mmio.get(&cf::FUSE_STATUS_OPT_GPC).unwrap_or(&0);
            for gpc in 0..cf::TPC_EDIT_MAX_GPC {
                if (self.initial_gpc_off >> gpc) & 1 != 0 {
                    if (gd | cp | def) & (1u32 << gpc) != 0 {
                        sg |= 1u32 << gpc;
                    } else {
                        sg &= !(1u32 << gpc);
                    }
                }
            }
            self.mmio.insert(cf::FUSE_STATUS_OPT_GPC, sg);
        }
        self.refresh_topology();
    }

    /// PES STATUS mirrors OPT/CP/CTRL low implemented bits; the 4-TPC die
    /// keeps bit 2 set as the absent slot (issue #415 TU104: 0x4).
    fn refresh_pes_status(&mut self) {
        let pes_mask = if self.width == 4 { 0x3 } else { 0x7 };
        let absent = if self.width == 4 { 0x4 } else { 0 };
        let po = *self.mmio.get(&cf::FUSE_OPT_PES_DISABLE).unwrap_or(&0);
        let pcp = *self.mmio.get(&cf::FUSE_OPT_PES_DISABLE_CP).unwrap_or(&0);
        for gpc in 0..self.gpcs {
            let shift = cf::turing_pes_opt_shift(gpc);
            let ctrl = *self
                .mmio
                .get(&(cf::FUSE_CTRL_OPT_PES_GPC0 + (gpc as u32) * 4))
                .unwrap_or(&0);
            let status = absent | (((po >> shift) | (pcp >> shift) | ctrl) & pes_mask);
            self.mmio
                .insert(cf::FUSE_STATUS_OPT_PES_GPC0 + (gpc as u32) * 4, status);
        }
    }

    /// Either keep the boot-latched topology frozen, or model automatic
    /// refresh when both STATUS_OPT_GPC and OPT_GPC_DEFECTIVE clear.
    fn refresh_topology(&mut self) {
        if !self.topo_follows_gpc_def {
            return;
        }
        let status = *self.mmio.get(&cf::FUSE_STATUS_OPT_GPC).unwrap_or(&0);
        let def = *self.mmio.get(&cf::FUSE_OPT_GPC_DEFECTIVE).unwrap_or(&0);
        let mask = (1u32 << self.gpcs) - 1;
        let absent = (status | def) & mask;
        let active = self.gpcs as u32 - absent.count_ones();
        let gr = (*self.mmio.get(&cf::GR_TOPO_STATUS).unwrap_or(&0x0804_0000))
            & !0x1f
            | active;
        self.mmio.insert(cf::GR_TOPO_STATUS, gr);
        let en = (*self.mmio.get(&cf::RING_ENUM_GPC).unwrap_or(&0) & !0x1f)
            | active;
        self.mmio.insert(cf::RING_ENUM_GPC, en);
    }

    /// Mark a GPC as wholly fused off (`STATUS_OPT_GPC` bit) with all TPC
    /// slots disabled and optional DEF/CP bits preserved.
    fn set_gpc_off(&mut self, gpc: usize, def_bits: u32) {
        let wmask = (1u32 << self.width) - 1;
        let (opt, def, cp, ctrl, _) = cf::tpc_edit_regs(gpc);
        self.mmio.insert(opt, wmask);
        self.mmio.insert(ctrl, 0);
        self.mmio.insert(def, def_bits & wmask);
        self.mmio.insert(cp, def_bits & wmask);
        // Model the whole-GPC PES disable that accompanies the GPC/TPC
        // whole-disable (issue #415: OPT_PES bits for the target GPC).
        let pes_mask = if self.width == 4 { 0x3 } else { 0x7 };
        let field = pes_mask << cf::turing_pes_opt_shift(gpc);
        let po = *self.mmio.get(&cf::FUSE_OPT_PES_DISABLE).unwrap_or(&0);
        let pcp = *self.mmio.get(&cf::FUSE_OPT_PES_DISABLE_CP).unwrap_or(&0);
        self.mmio.insert(cf::FUSE_OPT_PES_DISABLE, po | field);
        self.mmio.insert(cf::FUSE_OPT_PES_DISABLE_CP, pcp | field);
        self.refresh_pes_status();
        self.initial_gpc_off |= 1u32 << gpc;
        let gd = *self.mmio.get(&cf::FUSE_OPT_GPC_DISABLE).unwrap_or(&0);
        self.mmio.insert(cf::FUSE_OPT_GPC_DISABLE, gd | (1u32 << gpc));
        let gcp = *self.mmio.get(&cf::FUSE_OPT_GPC_DISABLE_CP).unwrap_or(&0);
        self.mmio.insert(cf::FUSE_OPT_GPC_DISABLE_CP, gcp | (1u32 << gpc));
        let sg = *self.mmio.get(&cf::FUSE_STATUS_OPT_GPC).unwrap_or(&0);
        self.mmio.insert(cf::FUSE_STATUS_OPT_GPC, sg | (1u32 << gpc));
        self.refresh_status(gpc);
        let gr = (*self.mmio.get(&cf::GR_TOPO_STATUS).unwrap_or(&0x0804_0000))
            & !0x1f
            | (self.gpcs as u32 - self.initial_gpc_off.count_ones());
        self.mmio.insert(cf::GR_TOPO_STATUS, gr);
        let en = (*self.mmio.get(&cf::RING_ENUM_GPC).unwrap_or(&0) & !0x1f)
            | (self.gpcs as u32 - self.initial_gpc_off.count_ones());
        self.mmio.insert(cf::RING_ENUM_GPC, en);
    }

    /// Mark `off_bits` as active/SKU-disabled and `def_bits` as defect-disabled.
    fn set_tpc_bits(&mut self, gpc: usize, off_bits: u32, def_bits: u32) {
        let (opt, def, cp, ctrl, _) = cf::tpc_edit_regs(gpc);
        let all = off_bits | def_bits;
        self.mmio.insert(opt, all);
        self.mmio.insert(ctrl, 0);
        self.mmio.insert(def, def_bits);
        self.mmio.insert(cp, def_bits);
        self.refresh_status(gpc);
    }

    fn read(&mut self, offset: u32) -> u32 {
        if offset == cf::FUSE_CTRL && self.sense_polls > 0 {
            if self.sense_bad {
                return 0xbadf_5040;
            }
            self.sense_polls -= 1;
            if self.sense_polls == 0 {
                self.mmio.insert(cf::FUSE_CTRL, cf::FUSE_CTRL_STATE_IDLE);
            }
        }
        *self.mmio.get(&offset).unwrap_or(&0)
    }

    fn write(&mut self, offset: u32, value: u32) {
        self.writes.push((offset, value));
        if offset == cf::FUSE_WDATA {
            self.wrote_wdata = true;
        }
        if offset == cf::FUSE_CTRL && (value & cf::FUSE_CTRL_CMD_MASK) == FUSE_CTRL_CMD_WRITE {
            self.wrote_cmd_write = true;
        }
        if offset == cf::FUSE_CTRL && value == cf::FUSE_CTRL_CMD_SENSE_CTRL {
            let dbg = *self.mmio.get(&cf::FUSE_DEBUGCTRL).unwrap_or(&0);
            if dbg & cf::FUSE_DEBUGCTRL_SENSE_ZERO != 0 {
                for off in [
                    0x0002_1410u32,
                    cf::FUSE_OPT_PRIV_SEC_EN,
                    0x0002_163c,
                    0x0002_1640,
                    0x0002_1644,
                    0x0002_16fc,
                    cf::FUSE_OPT_GSP_DEBUG_DIS,
                    0x0002_1778,
                ] {
                    self.mmio.insert(off, 0);
                }
                self.mmio.insert(cf::FUSE_OPT_PRIVKEY_ACC_DIS, 0);
                self.mmio.insert(cf::FUSE_OPT_SFK_ACC_DIS, 0);
                self.row0_zeroed = true;
                self.mmio.insert(cf::SEC2_SCP_CTL_STAT, cf::SCP_CTL_STAT_DEBUG_MODE | 2);
                self.mmio.insert(cf::GSP_SCP_CTL_STAT, cf::SCP_CTL_STAT_DEBUG_MODE | 2);
            }
            self.sense_polls = if self.sense_timeout { 6000 } else { 8 };
            self.mmio.insert(cf::FUSE_CTRL, 0x0001_0003);
            return;
        }
        if self.row0_zeroed
            && matches!(offset, cf::FUSE_OPT_PRIVKEY_ACC_DIS | cf::FUSE_OPT_SFK_ACC_DIS)
        {
            return;
        }
        if self.stuck_reg == Some(offset) {
            return;
        }
        if offset == cf::RING_COMMAND {
            let cmd = cf::ring_command_cmd(value);
            if value == 0 {
                if !self.ring_selector_sticky {
                    self.mmio.insert(offset, 0);
                }
                return;
            }
            if self.ring_drop_cmd {
                return;
            }
            if self.ring_timeout_cmd {
                self.mmio.insert(offset, value);
                self.ring_commands.push(value);
                return;
            }
            self.mmio.insert(offset, value & 0x3f0);
            self.ring_commands.push(value);
            if self.ring_fault_cmd {
                self.mmio.insert(cf::RING_INTERRUPT_STATUS0, 0x100);
            }
            if self.ring_update_gpc {
                self.mmio.insert(cf::RING_ENUM_GPC, self.gpcs as u32);
            }
            if self.ring_update_topo {
                let gr = *self.mmio.get(&cf::GR_TOPO_STATUS).unwrap_or(&0x0804_0000);
                self.mmio.insert(cf::GR_TOPO_STATUS, (gr & !0x1f) | self.gpcs as u32);
            }
            if cmd == cf::RING_CMD_ENUMERATE_AND_START_RING
                || cmd == cf::RING_CMD_NO_TAG_ENUMERATE_AND_START_RING
            {
                self.mmio.insert(cf::RING_START_RESULTS, 1);
            }
            return;
        }
        self.mmio.insert(offset, value);
        let mut edited_gpc = None;
        for gpc in 0..self.gpcs {
            let (opt, def, cp, ctrl, _) = cf::tpc_edit_regs(gpc);
            if offset == opt || offset == ctrl || offset == def || offset == cp {
                edited_gpc = Some(gpc);
            }
        }
        if let Some(gpc) = edited_gpc {
            self.refresh_status(gpc);
        }
        if matches!(
            offset,
            cf::FUSE_OPT_GPC_DISABLE
                | cf::FUSE_OPT_GPC_DISABLE_CP
                | cf::FUSE_OPT_GPC_DEFECTIVE
                | cf::FUSE_CTRL_OPT_GPC
        ) {
            self.refresh_gpc_status();
        }
        if offset == cf::FUSE_OPT_PES_DISABLE
            || offset == cf::FUSE_OPT_PES_DISABLE_CP
            || (cf::FUSE_CTRL_OPT_PES_GPC0
                ..cf::FUSE_CTRL_OPT_PES_GPC0 + (self.gpcs as u32) * 4)
                .contains(&offset)
        {
            self.refresh_pes_status();
        }
        if self.mmio.get(&cf::FUSE_OPT_PRIV_SEC_EN).copied() == Some(1)
            && self.mmio.get(&cf::FUSE_OPT_GSP_DEBUG_DIS).copied() == Some(1)
        {
            self.mmio.insert(cf::SEC2_SCP_CTL_STAT, 0x0000_0002);
            self.mmio.insert(cf::GSP_SCP_CTL_STAT, 0x0000_0002);
        }
    }
}

impl cf::MmioIo for FakeTpcEdit {
    fn read32(&mut self, offset: u32) -> u32 {
        self.read(offset)
    }
    fn write32(&mut self, offset: u32, value: u32) {
        self.write(offset, value);
    }
}

impl cf::CmpIo for FakeTpcEdit {
    fn config_read(&mut self, _target: cf::PciTarget, _offset: u8) -> u32 {
        u32::MAX
    }
    fn config_write16(&mut self, _target: cf::PciTarget, _offset: u8, _value: u16) -> bool {
        false
    }
    fn delay_us(&mut self, _microseconds: u32) {}
}

fn run_tpc_edit(hw: &mut FakeTpcEdit, config: cf::TpcEditConfig) -> cf::TpcEditReport {
    let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
    cf::run_tpc_edit(hw, &mut shadows, cf::TpcEditOptions { config })
}

#[test]
fn tpc_edit_config_parses_auto_modes_and_explicit_positions() {
    // Empty unlock source (zero-byte legacy marker) defaults to safe all-off.
    let cfg = cf::parse_tpc_edit_config(Some(b""), None).unwrap();
    assert_eq!(cfg.auto, Some(cf::TpcAutoUnlock::OffOnly));
    assert_eq!(cfg.unlock, [0; 7]);
    assert_eq!(cfg.lock, [0; 7]);

    let cfg = cf::parse_tpc_edit_config(Some(b"all-off\n"), None).unwrap();
    assert_eq!(cfg.auto, Some(cf::TpcAutoUnlock::OffOnly));
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off-def"), None).unwrap();
    assert_eq!(cfg.auto, Some(cf::TpcAutoUnlock::OffAndDef));
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off+def"), None).unwrap();
    assert_eq!(cfg.auto, Some(cf::TpcAutoUnlock::OffAndDef));
    let cfg = cf::parse_tpc_edit_config(Some(b"all"), None).unwrap();
    assert_eq!(cfg.auto, Some(cf::TpcAutoUnlock::OffAndDef));

    // Explicit single tokens, lowercase, numeric shorthand, comments, and
    // the operator-friendly "GPC1,TPC4" two-token form.
    let cfg = cf::parse_tpc_edit_config(
        Some(b"# unlock\nGPC1.TPC4\nGPC0.TPC1 # note\nGPC2,TPC5\n"),
        Some(b"gpc2:tpc0, 1/2\r\n"),
    )
    .unwrap();
    assert_eq!(cfg.auto, None);
    assert_eq!(cfg.unlock, [0x2, 0x10, 0x20, 0, 0, 0, 0]);
    assert_eq!(cfg.lock, [0, 0x4, 0x1, 0, 0, 0, 0]);

    let cfg = cf::parse_tpc_edit_config(Some(b"1.4"), None).unwrap();
    assert_eq!(cfg.unlock, [0, 0x10, 0, 0, 0, 0, 0]);
    // GA102 has a seventh GPC: GPC6.TPC5 is accepted (GPC7 above is refused).
    let cfg = cf::parse_tpc_edit_config(Some(b"GPC6.TPC5"), None).unwrap();
    assert_eq!(cfg.unlock, [0, 0, 0, 0, 0, 0, 0x20]);

    // Refusals: bad ranges, conflicting modes, overlap, modes in lock,
    // empty lock source.
    let _ = cf::parse_tpc_edit_config(Some(b""), Some(b"GPC0.TPC0")).unwrap();
    for bad in [
        &b"GPC7.TPC0"[..],
        &b"GPC0.TPC6"[..],
        &b"GPC0.TPCx"[..],
        &b"TPC4"[..],
        &b"all-off, GPC0.TPC0=on"[..],
    ] {
        assert_eq!(
            cf::parse_tpc_edit_config(Some(bad), None),
            Err(cf::TpcConfigError::InvalidSelection),
            "unlock {bad:?}"
        );
    }
    assert_eq!(
        cf::parse_tpc_edit_config(Some(b"all-off, all-off-def"), None),
        Err(cf::TpcConfigError::Conflict)
    );
    assert_eq!(
        cf::parse_tpc_edit_config(Some(b"GPC1.TPC4"), Some(b"GPC1.TPC4")),
        Err(cf::TpcConfigError::Conflict)
    );
    assert_eq!(
        cf::parse_tpc_edit_config(None, Some(b"all-off")),
        Err(cf::TpcConfigError::InvalidSelection)
    );
    assert_eq!(
        cf::parse_tpc_edit_config(None, Some(b"  \n# empty\n")),
        Err(cf::TpcConfigError::Empty)
    );
}

#[test]
fn tpc_edit_all_off_unlocks_active_disables_but_preserves_defects() {
    let mut hw = FakeTpcEdit::tu106();
    // GPC0.TPC0: SKU/OFF disable; GPC1.TPC2: protected DEF disable.
    hw.set_tpc_bits(0, 0x01, 0);
    hw.set_tpc_bits(1, 0, 0x04);
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.die_name, "TU106");
    assert_eq!(report.gpcs, 3);
    assert_eq!(report.width, 6);
    assert_eq!(report.active_tpcs_before, 16);
    assert_eq!(report.active_sms_before, 32);
    assert_eq!(report.resolved_unlock, [0x1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.resolved_lock, [0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.active_tpcs_after, 17);
    assert_eq!(report.active_sms_after, 34);
    assert!(report.changed);
    // GPC0.TPC0 cleared in OPT; GPC1.TPC2 DEF shadows untouched.
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_TPC_GPC0_DISABLE), Some(&0));
    assert_eq!(hw.mmio.get(&cf::FUSE_STATUS_OPT_TPC_GPC0), Some(&0));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_TPC_GPC1_DISABLE), Some(&0x04));
    assert_eq!(hw.mmio.get(&(cf::FUSE_STATUS_OPT_TPC_GPC0 + 4)), Some(&0x04));
    assert_eq!(hw.mmio.get(&cf::TPC_EDIT_DEFECTIVE[1]), Some(&0x04));
    assert_eq!(hw.mmio.get(&cf::TPC_EDIT_DISABLE_CP[1]), Some(&0x04));
    assert_eq!(report.status_before, [1, 4, 0, 0, 0, 0, 0]);
    assert_eq!(report.status_after, [0, 4, 0, 0, 0, 0, 0]);
    assert_eq!(report.en_sw, 1);
    assert_eq!(report.wdata, 0);
    assert_eq!(report.shadows_restored, 8);
    assert_eq!(report.shadow_restore_failed, 0);
    assert_eq!(report.non_overridable_dropped, 2);
    assert_eq!(report.non_overridable_after, [0, 0]);
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
    for gate in cf::ALL_GATES {
        assert_eq!(hw.mmio.get(&gate.addr), Some(&0xffff_ffff));
        assert!(hw.writes.iter().all(|&(a, _)| a != gate.addr));
    }
}

#[test]
fn tpc_edit_explicit_lock_overrides_auto_unlock_carve_out() {
    let mut hw = FakeTpcEdit::tu106();
    // GPC0.TPC0 and GPC0.TPC1 are SKU/OFF; GPC1.TPC2 is DEF.
    hw.set_tpc_bits(0, 0x03, 0);
    hw.set_tpc_bits(1, 0, 0x04);
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), Some(b"GPC0.TPC0")).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    // Explicit lock carves GPC0.TPC0 out of the auto all-off unlock; TPC1 is
    // still unlocked and the DEF bit stays protected.
    assert_eq!(report.resolved_unlock, [0x02, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.resolved_lock, [0x01, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.status_before, [0x03, 0x04, 0, 0, 0, 0, 0]);
    assert_eq!(report.status_after, [0x01, 0x04, 0, 0, 0, 0, 0]);
    assert_eq!(report.opt_after, [0x01, 0x04, 0, 0, 0, 0, 0]);
    assert_eq!(report.ctrl_after, [0x01, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.active_tpcs_before, 15);
    assert_eq!(report.active_tpcs_after, 16);
    assert_eq!(report.active_sms_after, 32);
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_lock_empties_live_gpc_defers_to_two_pass_flr() {
    // tpc_lock all six TPCs of live GPC0: allowed on Turing, sets the
    // two-pass pending contract, and expects one fewer active GPC in the
    // DevInit re-latched topology (FLR + post-FLR check). No GPC-level or
    // PES shadow is touched; no FUSE_WDATA/CMD_WRITE.
    let mut hw = FakeTpcEdit::tu106();
    let cfg = cf::parse_tpc_edit_config(
        None,
        Some(b"GPC0.TPC0,GPC0.TPC1,GPC0.TPC2,GPC0.TPC3,GPC0.TPC4,GPC0.TPC5"),
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert!(report.changed);
    assert!(report.topology_refresh_pending);
    assert_eq!(report.lock_emptied_gpcs, 0x1);
    assert_eq!(report.ring_expected_active_gpcs, 2);
    assert_eq!(report.resolved_lock, [0x3f, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.resolved_unlock, [0; 7]);
    assert_eq!(report.status_before, [0; 7]);
    assert_eq!(report.status_after[0], 0x3f);
    assert_eq!(report.opt_after[0], 0x3f);
    assert_eq!(report.ctrl_after[0], 0x3f);
    assert_eq!(report.def_after[0], 0);
    assert_eq!(report.cp_after[0], 0);
    assert_eq!(report.stat_gpc_before, 0);
    assert_eq!(report.stat_gpc_after, 0);
    assert_eq!(report.gpc_disable_after, 0);
    assert_eq!(report.gpc_disable_cp_after, 0);
    assert_eq!(report.gpc_defective_after, 0);
    assert_eq!(report.gpc_ctrl_after, 0);
    assert!(!report.gpc_level_touched);
    assert!(!report.pes_touched);
    assert_eq!(report.active_tpcs_before, 18);
    assert_eq!(report.active_tpcs_after, 12);
    assert_eq!(report.active_sms_after, 24);
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_TPC_GPC0_DISABLE), Some(&0x3f));
    assert_eq!(hw.mmio.get(&cf::FUSE_CTRL_OPT_TPC_GPC0), Some(&0x3f));
    assert_eq!(hw.mmio.get(&cf::FUSE_STATUS_OPT_TPC_GPC0), Some(&0x3f));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);

    // The post-FLR topology check expects the reduced active-GPC count and
    // keeps all other shadow checks strict.
    let tu106 = cf::tpc_die_layout(0x1660_0000).unwrap();
    let regs = cf::TpcPostFlrRegs {
        en_sw: 1,
        stat_gpc: report.stat_gpc_after,
        opt_gpc: report.gpc_disable_after,
        opt_gpc_cp: report.gpc_disable_cp_after,
        opt_gpc_def: report.gpc_defective_after,
        ctrl_gpc: report.gpc_ctrl_after,
        gr_topo: 0x0804_0002,
        ring_enum_gpc: 2,
        status_tpc: report.status_after,
        pes_opt: report.pes_opt_after,
        pes_opt_cp: report.pes_opt_cp_after,
        pes_ctrl: report.pes_ctrl_after,
        pes_status: report.pes_status_after,
    };
    assert_eq!(cf::turing_post_flr_check(tu106, &report, &regs), Ok(()));
    let mut stale = regs;
    stale.gr_topo = 0x0804_0003;
    assert_eq!(
        cf::turing_post_flr_check(tu106, &report, &stale),
        Err("gr-topo")
    );
    let mut stale = regs;
    stale.status_tpc[0] = 0x0;
    assert_eq!(
        cf::turing_post_flr_check(tu106, &report, &stale),
        Err("status-tpc")
    );
}

#[test]
fn tpc_edit_all_off_def_unlocks_defects_too() {
    let mut hw = FakeTpcEdit::tu106();
    hw.set_tpc_bits(0, 0x01, 0);
    hw.set_tpc_bits(1, 0, 0x04);
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off-def"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.active_tpcs_before, 16);
    assert_eq!(report.resolved_unlock, [0x1, 0x4, 0, 0, 0, 0, 0]);
    assert_eq!(report.active_tpcs_after, 18);
    assert_eq!(report.active_sms_after, 36);
    for gpc in 0..3 {
        assert_eq!(report.opt_after[gpc], 0);
        assert_eq!(report.ctrl_after[gpc], 0);
        assert_eq!(report.def_after[gpc], 0);
        assert_eq!(report.cp_after[gpc], 0);
        assert_eq!(report.status_after[gpc], 0);
    }
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_explicit_unlock_and_lock_toggle_specific_tpcs() {
    let mut hw = FakeTpcEdit::tu106();
    hw.set_tpc_bits(0, 0, 0x01); // GPC0.TPC0 DEF-disabled
    let cfg = cf::parse_tpc_edit_config(
        Some(b"GPC0.TPC0"),
        Some(b"GPC2.TPC5"),
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.resolved_unlock, [0x1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.resolved_lock, [0, 0, 0x20, 0, 0, 0, 0]);
    assert_eq!(report.status_before, [1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.status_after, [0, 0, 0x20, 0, 0, 0, 0]);
    assert_eq!(report.opt_after, [0, 0, 0x20, 0, 0, 0, 0]);
    assert_eq!(report.ctrl_after, [0, 0, 0x20, 0, 0, 0, 0]);
    assert_eq!(report.def_after, [0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.cp_after, [0, 0, 0, 0, 0, 0, 0]);
    // One defect unlocked and one active TPC locked: active count unchanged.
    assert_eq!(report.active_tpcs_before, 17);
    assert_eq!(report.active_tpcs_after, 17);
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_TPC_GPC2_DISABLE), Some(&0x20));
    assert_eq!(hw.mmio.get(&(cf::FUSE_CTRL_OPT_TPC_GPC0 + 8)), Some(&0x20));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}


#[test]
fn tpc_edit_tu104_six_gpcs_four_tpc_and_hardwired_status_high_bits() {
    let mut hw = FakeTpcEdit::tu104();
    // TU104 KO shape: GPC3 fused off (STATUS_OPT_GPC bit3), every live GPC
    // has GPC.TPC0 SKU-disabled (low STATUS bit0, bits [5:4] hardwired 1).
    hw.mmio.insert(cf::FUSE_STATUS_OPT_GPC, 0x8);
    for gpc in 0..6 {
        if gpc == 3 {
            let (opt, _, _, ctrl, status) = cf::tpc_edit_regs(gpc);
            hw.mmio.insert(opt, 0x0f);
            hw.mmio.insert(ctrl, 0);
            hw.mmio.insert(status, 0x3f);
        } else {
            hw.set_tpc_bits(gpc, 0x01, 0);
        }
    }
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.die_name, "TU104");
    assert_eq!(report.gpcs, 6);
    assert_eq!(report.width, 4);
    assert_eq!(report.active_tpcs_before, 3 * 5);
    assert_eq!(report.active_tpcs_after, 4 * 5);
    assert_eq!(report.active_sms_before, 30);
    assert_eq!(report.active_sms_after, 40);
    // GPC3 (disabled) was left untouched; live GPCs cleared low bit while
    // preserving STATUS bits [5:4] = 0x30.
    assert_eq!(report.resolved_unlock, [0x1, 0x1, 0x1, 0, 0x1, 0x1, 0]);
    assert_eq!(report.status_after, [0x30, 0x30, 0x30, 0x3f, 0x30, 0x30, 0]);
    for gpc in [0usize, 1, 2, 4, 5] {
        assert_eq!(report.opt_after[gpc], 0);
        assert_eq!(report.ctrl_after[gpc], 0);
    }
    assert_eq!(report.opt_after[3], 0x0f);
    assert_eq!(report.status_after[3], 0x3f);
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_tu102_uses_gpc5_register_geometry() {
    let mut hw = FakeTpcEdit::tu102();
    let cfg = cf::parse_tpc_edit_config(None, Some(b"GPC5.TPC5")).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.die_name, "TU102");
    assert_eq!(report.gpcs, 6);
    assert_eq!(report.width, 6);
    assert_eq!(report.active_tpcs_before, 36);
    assert_eq!(report.active_tpcs_after, 35);
    assert_eq!(report.active_sms_after, 70);
    assert_eq!(report.status_after[5], 0x20);
    let (opt, def, cp, ctrl, status) = cf::tpc_edit_regs(5);
    assert_eq!(opt, cf::FUSE_OPT_TPC_GPC0_DISABLE + 20);
    assert_eq!(def, 0x0002_15ac);
    assert_eq!(cp, 0x0002_14cc);
    assert_eq!(ctrl, cf::FUSE_CTRL_OPT_TPC_GPC0 + 20);
    assert_eq!(status, cf::FUSE_STATUS_OPT_TPC_GPC0 + 20);
    assert_eq!(hw.mmio.get(&opt), Some(&0x20));
    assert_eq!(hw.mmio.get(&ctrl), Some(&0x20));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_gpc_unlock_config_parses_and_refuses_empty_or_bad_tokens() {
    let cfg = cf::parse_tpc_edit_config_with_gpc(
        None,
        None,
        Some(b"# experimental\nGPC0\nGPC1, GPC2\n"),
    )
    .unwrap();
    assert_eq!(cfg.gpc_unlock, [true, true, true, false, false, false, false]);
    assert!(!cfg.gpc_unlock_all_off);
    // GPC and TPC layers are orthogonal: no implicit TPC unlock.
    assert_eq!(cfg.auto, None);

    let cfg = cf::parse_tpc_edit_config_with_gpc(None, None, Some(b"all-off")).unwrap();
    assert!(cfg.gpc_unlock_all_off);
    assert_eq!(cfg.gpc_unlock, [false; 7]);
    assert_eq!(cfg.auto, None);
    let cfg = cf::parse_tpc_edit_config_with_gpc(None, None, Some(b"GPC0, all-off")).unwrap();
    assert!(cfg.gpc_unlock_all_off);
    assert_eq!(cfg.gpc_unlock, [true, false, false, false, false, false, false]);

    assert_eq!(
        cf::parse_tpc_edit_config_with_gpc(None, None, Some(b"  \n# empty\n")),
        Err(cf::TpcConfigError::Empty)
    );
    for bad in [
        &b"GPC7"[..],
        &b"GPC0+def"[..],
        &b"GPC0:def"[..],
        &b"GPC0+foo"[..],
        &b"GPC0.TPC1"[..],
        &b"TPC0"[..],
        &b"all-off-def"[..],
        &b"all"[..],
    ] {
        assert_eq!(
            cf::parse_tpc_edit_config_with_gpc(None, None, Some(bad)),
            Err(cf::TpcConfigError::InvalidSelection),
            "gpc_unlock {bad:?}"
        );
    }
}

#[test]
fn tpc_edit_gpc_unlock_requires_the_target_gpc_to_be_status_off() {
    let mut hw = FakeTpcEdit::tu104();
    let cfg = cf::parse_tpc_edit_config_with_gpc(None, None, Some(b"GPC3")).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::InvalidSelection));
    assert!(hw.writes.is_empty());
}

#[test]
fn tpc_edit_gpc_unlock_fails_and_restores_if_status_opt_gpc_stays_off() {
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01); // TPC0 DEF, TPC1..5 SKU/OFF
    let cfg = cf::parse_tpc_edit_config_with_gpc(None, None, Some(b"GPC0")).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::GpcStillOff));
    // GPC layer only: no implicit TPC unlock.
    assert_eq!(report.resolved_unlock, [0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.status_before[0], 0x3f);
    assert_eq!(report.stat_gpc_before, 0x01);
    assert_eq!(report.stat_gpc_after, 0x01);
    assert!(report.readback_valid);
    assert_eq!(report.readback_status[0], 0x3f);
    assert_eq!(report.readback_stat_gpc, 0x01);
    assert_eq!(report.readback_gpc_disable, 0x00);
    assert_eq!(report.readback_gpc_disable_cp, 0x00);
    assert_eq!(report.active_tpcs_before, 30);
    assert_eq!(report.active_tpcs_after, 30);
    assert_eq!(report.gpc_disable_before, 0x01);
    assert_eq!(report.gpc_disable_after, 0x01);
    assert_eq!(report.gpc_disable_cp_after, 0x01);
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DISABLE), Some(&0x01));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DISABLE_CP), Some(&0x01));
    assert_eq!(report.target_error_restored, Some(true));
    // Rollback restored the pre-edit TPC shadows (including DEF/CP bits).
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_TPC_GPC0_DISABLE), Some(&0x3f));
    assert_eq!(hw.mmio.get(&cf::TPC_EDIT_DEFECTIVE[0]), Some(&0x01));
    assert_eq!(hw.mmio.get(&cf::TPC_EDIT_DISABLE_CP[0]), Some(&0x01));
    assert_eq!(hw.mmio.get(&cf::FUSE_STATUS_OPT_TPC_GPC0), Some(&0x3f));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
    // Pure GPC layer never writes any GPC0 TPC shadow.
    for off in [
        cf::FUSE_OPT_TPC_GPC0_DISABLE,
        cf::FUSE_CTRL_OPT_TPC_GPC0,
        cf::TPC_EDIT_DEFECTIVE[0],
        cf::TPC_EDIT_DISABLE_CP[0],
    ] {
        assert!(
            !hw.writes.iter().any(|&(a, _)| a == off),
            "pure gpc_unlock wrote TPC shadow {off:#x}"
        );
    }
}

#[test]
fn tpc_edit_gpc_unlock_pure_zero_tpc_is_refused() {
    // Paired all-off with every GPC0 TPC marked DEF/CP leaves zero live
    // TPCs; the GpcWithoutTpc guard refuses handoff/rolls back (T10 hang).
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x3f);
    hw.mmio.insert(cf::FUSE_OPT_GPC_DEFECTIVE, 0x01);
    hw.gpc_openable = true;
    hw.topo_follows_gpc_def = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc(None, None, Some(b"GPC0")).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::GpcWithoutTpc));
    assert!(cf::tpc_edit_failure_is_isolated(&report));
    assert_eq!(report.resolved_unlock, [0, 0, 0, 0, 0, 0, 0]);
    // Rollback restores GPC-level latches; TPC shadows were unchanged.
    assert_eq!(report.opt_after[0], 0x3f);
    assert_eq!(report.def_after[0], 0x3f);
    assert_eq!(report.cp_after[0], 0x3f);
    assert_eq!(report.status_after[0], 0x3f);
    assert_eq!(report.stat_gpc_before, 0x01);
    assert_eq!(report.stat_gpc_after, 0x01);
    assert_eq!(report.gpc_defective_before, 0x01);
    assert_eq!(report.gpc_defective_after, 0x01);
    assert_eq!(report.gpc_disable_before, 0x01);
    assert_eq!(report.gpc_disable_after, 0x01);
    assert_eq!(report.gpc_disable_cp_after, 0x01);
    assert_eq!(report.readback_stat_gpc, 0x00);
    assert_eq!(report.readback_status[0], 0x3f);
    assert_eq!(report.readback_gr_topo & 0x1f, 6);
    assert_eq!(report.readback_ring_enum_gpc & 0x1f, 6);
    assert_eq!(report.active_tpcs_before, 30);
    assert_eq!(report.active_tpcs_after, 30);
    assert_eq!(report.active_sms_after, 60);
    assert_eq!(report.target_error_restored, Some(true));
    // GPC-level CTRL is written to commit the GPC availability transition;
    // no GPC0 TPC shadow (OPT/CTRL/DEF/CP) may be written by this arm.
    assert!(hw
        .writes
        .iter()
        .any(|&(off, val)| off == cf::FUSE_CTRL_OPT_GPC && val == 0));
    for off in [
        cf::FUSE_OPT_TPC_GPC0_DISABLE,
        cf::FUSE_CTRL_OPT_TPC_GPC0,
        cf::TPC_EDIT_DEFECTIVE[0],
        cf::TPC_EDIT_DISABLE_CP[0],
    ] {
        assert!(
            !hw.writes.iter().any(|&(a, _)| a == off),
            "pure gpc_unlock wrote TPC shadow {off:#x}"
        );
    }
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DISABLE), Some(&0x01));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DISABLE_CP), Some(&0x01));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DEFECTIVE), Some(&0x01));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_TPC_GPC0_DISABLE), Some(&0x3f));
    assert_eq!(hw.mmio.get(&cf::FUSE_STATUS_OPT_TPC_GPC0), Some(&0x3f));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_gpc_unlock_all_off_selects_only_non_all_def_gpc_rows() {
    // Two whole-disabled GPC rows: GPC0 has TPC0 DEF + TPC1..5 healthy;
    // GPC1 is all-DEF (TPC0..5 DEF/CP). `gpc_unlock = all-off` must select
    // GPC0 only, and the orthogonal `tpc_unlock = all-off` unlocks GPC0's
    // healthy TPCs while leaving GPC1 completely closed and untouched.
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01);
    hw.set_gpc_off(1, 0x3f);
    hw.mmio.insert(cf::FUSE_OPT_GPC_DEFECTIVE, 0x03);
    hw.gpc_openable = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        Some(b"all-off"),
        None,
        Some(b"all-off"),
        None,
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert!(report.gpc_unlock_all_off);
    assert_eq!(report.requested_gpc_unlock, [false; 7]);
    assert_eq!(report.resolved_gpc_unlock, [true, false, false, false, false, false, false]);
    assert_eq!(report.stat_gpc_before, 0x03);
    assert_eq!(report.stat_gpc_after, 0x02);
    assert_eq!(report.gpc_disable_before, 0x03);
    assert_eq!(report.gpc_disable_after, 0x02);
    assert_eq!(report.gpc_disable_cp_after, 0x02);
    assert_eq!(report.gpc_defective_before, 0x03);
    assert_eq!(report.gpc_defective_after, 0x02);
    assert_eq!(report.resolved_unlock, [0x3e, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.status_after[0], 0x01);
    assert_eq!(report.status_after[1], 0x3f);
    assert_eq!(report.opt_after[1], 0x3f);
    assert_eq!(report.def_after[1], 0x3f);
    assert_eq!(report.cp_after[1], 0x3f);
    assert_eq!(report.pes_opt_before, 0x3f);
    assert_eq!(report.pes_opt_after, 0x38);
    assert_eq!(report.pes_opt_cp_after, 0x38);
    assert_eq!(report.pes_status_after[0], 0);
    assert_eq!(report.pes_status_after[1], 0x7);
    assert_eq!(report.active_tpcs_before, 24);
    assert_eq!(report.active_tpcs_after, 29);
    assert_eq!(report.active_sms_after, 58);
    assert_eq!(report.ring_expected_active_gpcs, 5);
    assert!(report.topology_refresh_pending);
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_gpc_unlock_all_off_without_tpc_layer_is_refused() {
    // Orthogonal layers: gpc_unlock=all-off opens GPC0 at the GPC/PES layer
    // but never writes TPC shadows. Without tpc_unlock all selected GPCs
    // have zero live TPCs -> GpcWithoutTpc rollback.
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01);
    hw.mmio.insert(cf::FUSE_OPT_GPC_DEFECTIVE, 0x01);
    hw.gpc_openable = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc(None, None, Some(b"all-off")).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::GpcWithoutTpc));
    assert!(report.gpc_unlock_all_off);
    assert_eq!(report.resolved_gpc_unlock, [true, false, false, false, false, false, false]);
    assert_eq!(report.resolved_unlock, [0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.target_error_restored, Some(true));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DISABLE), Some(&0x01));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PES_DISABLE), Some(&0x7));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_TPC_GPC0_DISABLE), Some(&0x3f));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_gpc_unlock_all_off_on_full_die_is_a_zero_write_noop() {
    // No STATUS_OPT_GPC-disabled row -> resolved GPC mask is empty; the
    // gpc layer does not arm the two-pass FLR/Pass 2 contract by itself.
    let mut hw = FakeTpcEdit::tu106();
    let cfg = cf::parse_tpc_edit_config_with_gpc(None, None, Some(b"all-off")).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert!(report.gpc_unlock_all_off);
    assert_eq!(report.resolved_gpc_unlock, [false; 7]);
    assert!(!report.target_changed);
    assert!(!report.topology_refresh_pending);
    assert!(hw.writes.is_empty());
}

#[test]
fn tpc_edit_gpc_unlock_requires_tpc_unlock_to_enable_tpc_units() {
    // Comparative arm: the same GPC0 availability unlock combined with
    // `tpc_unlock = all-off` opens the healthy TPC1..5 (33 TPC / 66 SM);
    // `all-off-def` also opens the DEF/CP-marked TPC0 (36 TPC / 72 SM).
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01);
    hw.mmio.insert(cf::FUSE_OPT_GPC_DEFECTIVE, 0x01);
    hw.gpc_openable = true;
    hw.topo_follows_gpc_def = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        Some(b"all-off"),
        None,
        Some(b"GPC0"),
        None,
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.resolved_unlock, [0x3e, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.opt_after[0], 0x01);
    assert_eq!(report.def_after[0], 0x01);
    assert_eq!(report.cp_after[0], 0x01);
    assert_eq!(report.status_after[0], 0x01);
    assert_eq!(report.stat_gpc_after, 0x00);
    assert_eq!(report.active_tpcs_before, 30);
    assert_eq!(report.active_tpcs_after, 35);
    assert_eq!(report.active_sms_after, 70);
    assert!(hw
        .writes
        .iter()
        .any(|&(off, val)| off == cf::FUSE_CTRL_OPT_TPC_GPC0 && val == 0));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);

    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01);
    hw.mmio.insert(cf::FUSE_OPT_GPC_DEFECTIVE, 0x01);
    hw.gpc_openable = true;
    hw.topo_follows_gpc_def = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        Some(b"all-off-def"),
        None,
        Some(b"GPC0"),
        None,
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.resolved_unlock, [0x3f, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.opt_after[0], 0);
    assert_eq!(report.def_after[0], 0);
    assert_eq!(report.cp_after[0], 0);
    assert_eq!(report.status_after[0], 0);
    assert_eq!(report.stat_gpc_after, 0);
    assert_eq!(report.gpc_defective_after, 0);
    assert_eq!(report.active_tpcs_after, 36);
    assert_eq!(report.active_sms_after, 72);
    assert_eq!(report.readback_ring_enum_gpc & 0x1f, 6);
    assert_eq!(report.readback_gr_topo & 0x1f, 6);
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);

    // Minimal positive case: one explicit healthy TPC keeps GPC0 non-empty.
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01);
    hw.mmio.insert(cf::FUSE_OPT_GPC_DEFECTIVE, 0x01);
    hw.gpc_openable = true;
    hw.topo_follows_gpc_def = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        Some(b"GPC0.TPC1"),
        None,
        Some(b"GPC0"),
        None,
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.resolved_unlock, [0x02, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.status_after[0], 0x3d);
    assert_eq!(report.active_tpcs_before, 30);
    assert_eq!(report.active_tpcs_after, 31);
    assert_eq!(report.active_sms_after, 62);
    assert_eq!(report.stat_gpc_after, 0);
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_gpc_unlock_defers_stale_topology_to_flr() {
    // The measured T10 / #415 shape: shadows + STATUS clear but the boot
    // latched GR/RING counts stay stale. With no ring_enum steps the core
    // returns Ok with topology_refresh_pending; the loader owns the
    // post-edit FLR and must re-read the topology (and roll back on a miss).
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01);
    hw.gpc_openable = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        Some(b"all-off"),
        None,
        Some(b"GPC0"),
        None,
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert!(report.topology_refresh_pending);
    assert!(report.readback_valid);
    assert_eq!(report.resolved_unlock[0], 0x3e);
    assert_eq!(report.gpc_defective_before, 0);
    assert_eq!(report.gpc_defective_after, 0);
    assert_eq!(report.readback_status[0], 0x01);
    assert_eq!(report.readback_stat_gpc, 0);
    assert_eq!(report.status_after[0], 0x01);
    assert_eq!(report.active_tpcs_before, 30);
    assert_eq!(report.active_tpcs_after, 35);
    assert_eq!(report.readback_gr_topo & 0x1f, 5);
    assert_eq!(report.readback_ring_enum_gpc & 0x1f, 5);
    assert_eq!(report.ring_expected_active_gpcs, 6);
    assert!(!report.ring_ran);
    assert!(hw
        .writes
        .iter()
        .all(|&(off, _)| off != cf::RING_COMMAND));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DISABLE), Some(&0x0));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DISABLE_CP), Some(&0x0));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DEFECTIVE), Some(&0));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_TPC_GPC0_DISABLE), Some(&0x01));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_gpc_unlock_clears_turing_pes_shadows_and_keeps_def() {
    // TU104 (4 TPC/GPC -> 2 implemented PES/GPC): GPC0 holds TPC0 [DEF],
    // TPC1..3 healthy OFF; the whole-GPC unlock clears OPT_PES/CP + CTRL
    // bits 0..1 (STAT_PES0 0x7 -> 0x4) while all-off recovers TPC1..3 and
    // preserves the factory DEF. Topology stays boot-latched -> pending FLR.
    let tu102 = cf::tpc_die_layout(0x1620_0000).unwrap();
    let tu104 = cf::tpc_die_layout(0x1640_0000).unwrap();
    assert_eq!(cf::turing_pes_per_gpc(tu102), 3);
    assert_eq!(cf::turing_pes_gpc_mask(tu102), 0x7);
    assert_eq!(cf::turing_pes_per_gpc(tu104), 2);
    assert_eq!(cf::turing_pes_gpc_mask(tu104), 0x3);
    let mut hw = FakeTpcEdit::tu104();
    hw.set_gpc_off(0, 0x01);
    hw.gpc_openable = true;
    hw.refresh_gpc_status();
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PES_DISABLE), Some(&0x3));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PES_DISABLE_CP), Some(&0x3));
    assert_eq!(hw.mmio.get(&cf::FUSE_STATUS_OPT_PES_GPC0), Some(&0x7));
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        Some(b"all-off"),
        None,
        Some(b"GPC0"),
        None,
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert!(report.topology_refresh_pending);
    assert_eq!(report.resolved_unlock[0], 0x0e);
    assert_eq!(report.status_after[0], 0x31); // high 0x30 + preserved DEF bit0
    assert_eq!(report.stat_gpc_after, 0);
    assert_eq!(report.active_tpcs_before, 20);
    assert_eq!(report.active_tpcs_after, 23);
    assert_eq!(report.active_sms_after, 46);
    assert_eq!(report.pes_opt_before, 0x3);
    assert_eq!(report.pes_opt_after, 0);
    assert_eq!(report.pes_opt_cp_before, 0x3);
    assert_eq!(report.pes_opt_cp_after, 0);
    assert_eq!(report.pes_ctrl_before[0], 0);
    assert_eq!(report.pes_ctrl_after[0], 0);
    assert_eq!(report.pes_status_before[0], 0x7);
    assert_eq!(report.pes_status_after[0], 0x4);
    assert!(report.pes_touched);
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PES_DISABLE), Some(&0));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PES_DISABLE_CP), Some(&0));
    assert_eq!(hw.mmio.get(&cf::FUSE_STATUS_OPT_PES_GPC0), Some(&0x4));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn turing_post_flr_check_accepts_relatched_topology_and_rejects_mismatches() {
    let mut hw = FakeTpcEdit::tu104();
    hw.set_gpc_off(0, 0x01);
    hw.gpc_openable = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        Some(b"all-off"),
        None,
        Some(b"GPC0"),
        None,
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert!(report.topology_refresh_pending);
    let tu104 = cf::tpc_die_layout(0x1640_0000).unwrap();

    let regs = cf::TpcPostFlrRegs {
        en_sw: 1,
        stat_gpc: report.stat_gpc_after,
        opt_gpc: report.gpc_disable_after,
        opt_gpc_cp: report.gpc_disable_cp_after,
        opt_gpc_def: report.gpc_defective_after,
        ctrl_gpc: report.gpc_ctrl_after,
        gr_topo: 0x0603_0006, // bits[4:0] = 6 active GPCs
        ring_enum_gpc: 6,
        status_tpc: report.status_after,
        pes_opt: report.pes_opt_after,
        pes_opt_cp: report.pes_opt_cp_after,
        pes_ctrl: report.pes_ctrl_after,
        pes_status: report.pes_status_after,
    };
    assert_eq!(cf::turing_post_flr_check(tu104, &report, &regs), Ok(()));
    assert!(cf::turing_last_gpc_unit_present(cf::GR_GPC_UNIT_IN_RESET));
    assert!(cf::turing_last_gpc_unit_present(0x0000_0006));
    assert!(!cf::turing_last_gpc_unit_present(cf::GR_GPC_UNIT_NOT_CONNECTED));
    assert!(!cf::turing_last_gpc_unit_present(0xbadf_1301));

    let mut bad = regs;
    bad.ring_enum_gpc = 5;
    assert_eq!(
        cf::turing_post_flr_check(tu104, &report, &bad),
        Err("ring-enum-gpc")
    );
    let mut bad = regs;
    bad.gr_topo = 0x0603_0005;
    assert_eq!(cf::turing_post_flr_check(tu104, &report, &bad), Err("gr-topo"));
    let mut bad = regs;
    bad.stat_gpc = 0x1;
    assert_eq!(cf::turing_post_flr_check(tu104, &report, &bad), Err("stat-gpc"));
    let mut bad = regs;
    bad.en_sw = 0;
    assert_eq!(
        cf::turing_post_flr_check(tu104, &report, &bad),
        Err("en-sw-override")
    );
    let mut bad = regs;
    bad.status_tpc[0] = 0x3f;
    assert_eq!(
        cf::turing_post_flr_check(tu104, &report, &bad),
        Err("status-tpc")
    );
    let mut bad = regs;
    bad.pes_status[0] = 0x7;
    assert_eq!(
        cf::turing_post_flr_check(tu104, &report, &bad),
        Err("pes-status")
    );
    let mut bad = regs;
    bad.pes_opt = 0x3;
    assert_eq!(
        cf::turing_post_flr_check(tu104, &report, &bad),
        Err("pes-shadow")
    );
    let mut bad = regs;
    bad.opt_gpc = 0x1;
    assert_eq!(
        cf::turing_post_flr_check(tu104, &report, &bad),
        Err("gpc-shadow")
    );
}

#[test]
fn tpc_edit_gpc_unlock_error_path_restores_gpc_pes_and_tpc_shadows() {
    let mut hw = FakeTpcEdit::tu104();
    hw.set_gpc_off(0, 0x01);
    hw.gpc_openable = true;
    hw.refresh_gpc_status();
    hw.stuck_status = true; // TPC STATUS never follows -> VerifyTarget rollback
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        Some(b"all-off"),
        None,
        Some(b"GPC0"),
        None,
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::VerifyTarget));
    assert!(!report.topology_refresh_pending);
    assert_eq!(report.target_error_restored, Some(true));
    assert!(cf::tpc_edit_failure_is_isolated(&report));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DISABLE), Some(&0x1));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DISABLE_CP), Some(&0x1));
    assert_eq!(hw.mmio.get(&cf::FUSE_STATUS_OPT_GPC), Some(&0x1));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PES_DISABLE), Some(&0x3));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PES_DISABLE_CP), Some(&0x3));
    assert_eq!(hw.mmio.get(&cf::FUSE_STATUS_OPT_PES_GPC0), Some(&0x7));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_TPC_GPC0_DISABLE), Some(&0x0f));
    assert_eq!(hw.mmio.get(&cf::FUSE_CTRL_OPT_TPC_GPC0), Some(&0));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_gpc_unlock_pure_zero_tpc_still_refused_with_stale_topology() {
    // GPC layer opening a healthy-row GPC without any TPC layer config
    // still hits GpcWithoutTpc even when the two-pass deferral is armed:
    // a present GPC with zero live TPCs is never a valid handoff state.
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01);
    hw.gpc_openable = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc(None, None, Some(b"GPC0")).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::GpcWithoutTpc));
    assert!(!report.topology_refresh_pending);
    assert_eq!(report.target_error_restored, Some(true));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DISABLE), Some(&0x01));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PES_DISABLE), Some(&0x7));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_ring_enum_gpc_command_refreshes_stale_topology() {
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01);
    hw.mmio.insert(cf::FUSE_OPT_GPC_DEFECTIVE, 0x01);
    hw.gpc_openable = true;
    hw.ring_update_gpc = true;
    hw.ring_update_topo = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        Some(b"all-off"),
        None,
        Some(b"GPC0"),
        Some(b"gpc3"),
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert!(report.topology_refresh_pending);
    assert!(report.ring_ran);
    assert!(!report.ring_skipped_already);
    assert_eq!(report.resolved_unlock, [0x3e, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.readback_status[0], 0x01);
    assert_eq!(report.readback_stat_gpc, 0);
    assert_eq!(report.status_after[0], 0x01);
    assert_eq!(report.stat_gpc_after, 0);
    assert_eq!(report.active_tpcs_before, 30);
    assert_eq!(report.active_tpcs_after, 35);
    assert_eq!(report.active_sms_after, 70);
    assert_eq!(report.ring_steps_run, 1);
    let step = report.ring_steps[0];
    assert_eq!(step.cmd, cf::RING_CMD_GPC_ENUMERATE);
    assert_eq!(step.cmd, 0x43);
    assert_eq!(step.write_readback, 0x40);
    assert!(step.accepted);
    assert!(!step.timeout);
    assert_eq!(step.polls, 1);
    assert!(step.selector_restore_ok);
    assert_eq!(step.selector_restore_rb, 0);
    assert_eq!(report.ring_final.enum_gpc & 0x1f, 6);
    assert_eq!(report.ring_final.gr_topo & 0x1f, 6);
    assert_eq!(report.readback_ring_enum_gpc & 0x1f, 6);
    assert_eq!(report.readback_gr_topo & 0x1f, 6);
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DISABLE), Some(&0x00));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DISABLE_CP), Some(&0x00));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GPC_DEFECTIVE), Some(&0x00));
    assert!(hw
        .writes
        .iter()
        .any(|&(off, val)| off == cf::RING_COMMAND && val == 0x43));
    assert!(hw
        .writes
        .iter()
        .any(|&(off, val)| off == cf::RING_COMMAND && val == 0));
    assert_eq!(hw.ring_commands, vec![0x43]);
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_ring_enum_is_skipped_when_topology_already_follows() {
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01);
    hw.mmio.insert(cf::FUSE_OPT_GPC_DEFECTIVE, 0x01);
    hw.gpc_openable = true;
    hw.topo_follows_gpc_def = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        Some(b"all-off"),
        None,
        Some(b"GPC0"),
        Some(b"gpc3,start4"),
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert!(report.topology_refresh_pending);
    assert!(!report.ring_ran);
    assert!(report.ring_skipped_already);
    assert_eq!(report.resolved_unlock, [0x3e, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.ring_steps_run, 0);
    assert!(hw.ring_commands.is_empty());
    assert!(!hw.writes.iter().any(|&(off, _)| off == cf::RING_COMMAND));
}

#[test]
fn tpc_edit_ring_enum_rejected_when_command_write_does_not_latch() {
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01);
    hw.mmio.insert(cf::FUSE_OPT_GPC_DEFECTIVE, 0x01);
    hw.gpc_openable = true;
    hw.ring_drop_cmd = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        None,
        None,
        Some(b"GPC0"),
        Some(b"gpc3"),
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::RingRejected));
    assert!(report.ring_ran);
    assert_eq!(report.ring_steps_run, 1);
    assert!(!report.ring_steps[0].accepted);
    assert_eq!(report.ring_steps[0].write_readback, 0);
    assert!(!report.ring_selector_restored);
    assert_eq!(report.target_error_restored, Some(true));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_ring_enum_fault_stops_sequence_without_retry() {
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01);
    hw.mmio.insert(cf::FUSE_OPT_GPC_DEFECTIVE, 0x01);
    hw.gpc_openable = true;
    hw.ring_fault_cmd = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        None,
        None,
        Some(b"GPC0"),
        Some(b"gpc3,start4"),
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::RingFault));
    assert!(report.ring_ran);
    assert_eq!(report.ring_steps_run, 1);
    assert_eq!(report.ring_steps[0].interrupt_status0, 0x100);
    assert!(report.ring_steps[0].selector_restore_ok);
    assert!(report.ring_selector_restored);
    assert_eq!(hw.ring_commands, vec![0x43]);
    assert_eq!(hw.mmio.get(&cf::RING_COMMAND), Some(&0));
    assert_eq!(report.target_error_restored, Some(true));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_ring_enum_timeout_leaves_busy_command_untouched() {
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01);
    hw.mmio.insert(cf::FUSE_OPT_GPC_DEFECTIVE, 0x01);
    hw.gpc_openable = true;
    hw.ring_timeout_cmd = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        None,
        None,
        Some(b"GPC0"),
        Some(b"gpc3"),
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::RingTimeout));
    assert!(report.ring_ran);
    assert_eq!(report.ring_steps_run, 1);
    assert!(report.ring_steps[0].timeout);
    assert_eq!(report.ring_steps[0].polls, cf::RING_COMMAND_POLLS);
    assert!(!report.ring_selector_restored);
    assert_eq!(hw.ring_commands, vec![0x43]);
    assert_eq!(hw.mmio.get(&cf::RING_COMMAND), Some(&0x43));
    assert!(!hw
        .writes
        .iter()
        .any(|&(off, val)| off == cf::RING_COMMAND && val == 0));
    assert_eq!(report.target_error_restored, Some(true));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_ring_enum_requires_gpc_unlock_and_parses_tokens() {
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        None,
        None,
        Some(b"GPC0"),
        Some(b"# order
GPC3, gpc3_notag, all3, start4, gpc5
"),
    );
    // Five distinct commands exceed the 4-step budget -> invalid.
    assert_eq!(cfg, Err(cf::TpcConfigError::InvalidSelection));
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        None,
        None,
        Some(b"GPC0"),
        Some(b"gpc3,start4"),
    )
    .unwrap();
    assert_eq!(cfg.ring_enum.count, 2);
    assert_eq!(
        cfg.ring_enum.commands,
        [0x43, 0x04, 0, 0]
    );
    assert_eq!(
        cf::parse_tpc_edit_config_with_gpc_ring(None, None, Some(b"GPC0"), Some(b"bogus")),
        Err(cf::TpcConfigError::InvalidSelection)
    );
    assert_eq!(
        cf::parse_tpc_edit_config_with_gpc_ring(
            None,
            None,
            Some(b"GPC0"),
            Some(b"gpc3,gpc3")
        ),
        Err(cf::TpcConfigError::Conflict)
    );
    assert_eq!(
        cf::parse_tpc_edit_config_with_gpc_ring(None, None, Some(b"GPC0"), Some(b"  # x
")),
        Err(cf::TpcConfigError::Empty)
    );

    // ring_enum without gpc_unlock is refused before any write.
    let mut hw = FakeTpcEdit::tu102();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(None, None, None, Some(b"gpc3")).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::RingUnsupported));
    assert!(hw.writes.is_empty());
}

#[test]
fn tpc_edit_has_no_pci_id_gate_tu116_die_also_works() {
    // Explicitly no device-ID gate: the stage keys off PMC_BOOT_0's die and
    // the register state, so a TU116 (16-series) die with open gates works.
    let mut hw = FakeTpcEdit::tu116();
    hw.set_tpc_bits(2, 0x02, 0);
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.die_name, "TU116");
    assert_eq!(report.gpcs, 3);
    assert_eq!(report.width, 4);
    assert_eq!(report.active_tpcs_before, 11);
    assert_eq!(report.active_tpcs_after, 12);
    assert_eq!(report.status_after[2], 0x30);
    assert_eq!(hw.mmio.get(&(cf::FUSE_OPT_TPC_GPC0_DISABLE + 8)), Some(&0));
}

#[test]
fn tpc_edit_tu116_four_gate_payload_shape_needs_only_debugctrl_and_floorsweep() {
    // Standard TU11x golden (56e5addb...) opens only DEBUGCTRL_PLM,
    // FLOORSWEEP_PLM, XVE_B_PLM and XP3G_PLM0. FEAT_PLM is NOT opened; the
    // TPC edit stage must still run (it consumes only DEBUGCTRL + FLOORSWEEP).
    let mut hw = FakeTpcEdit::tu116();
    for gate in cf::ALL_GATES {
        let open = matches!(gate.addr, 0x0002_10e0 | 0x0002_10dc | 0x0008_8ab4 | 0x0008_e1b0);
        hw.mmio.insert(gate.addr, if open { 0xffff_ffff } else { 0xffff_ff8f });
    }
    hw.set_tpc_bits(2, 0x02, 0);
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.die_name, "TU116");
    assert_eq!(report.active_tpcs_before, 11);
    assert_eq!(report.active_tpcs_after, 12);

    // Without the FLOORSWEEP gate the TPC stage must still refuse (zero target
    // writes); the relaxation is TU11x-specific and not a blanket gate drop.
    let mut hw = FakeTpcEdit::tu116();
    for gate in cf::ALL_GATES {
        let open = matches!(gate.addr, 0x0002_10e0 | 0x0008_8ab4 | 0x0008_e1b0);
        hw.mmio.insert(gate.addr, if open { 0xffff_ffff } else { 0xffff_ff8f });
    }
    hw.set_tpc_bits(2, 0x02, 0);
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::Preflight));
}

#[test]
fn tpc_edit_refusals_are_zero_write() {
    // Unknown die: explicit UnsupportedDie (not Preflight), the report keeps
    // the real PMC_BOOT_0 and die_id, and nothing is written.
    let mut hw = FakeTpcEdit::new(0x172, 3, 6, 0);
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::UnsupportedDie));
    assert_eq!(report.pmc_boot_0, 0x1720_00a1);
    assert_eq!(report.die_id, 0x172);
    assert_eq!(report.die_name, "unknown");
    assert!(cf::TpcEditError::UnsupportedDie
        .checkpoint()
        .contains("PMC_BOOT_0"));
    assert!(hw.writes.is_empty());

    // Required gate closed (FLOORSWEEP_PLM): zero writes.
    let mut hw = FakeTpcEdit::tu106();
    hw.mmio.insert(cf::ALL_GATES[4].addr, 0xffff_ff8f);
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::Preflight));
    assert!(hw.writes.is_empty());

    // Nonzero FUSE_WDATA: zero writes.
    let mut hw = FakeTpcEdit::tu106();
    hw.mmio.insert(cf::FUSE_WDATA, 1);
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::WdataNonZero));
    assert!(hw.writes.is_empty());

    // Selection beyond the die (GPC3 on TU106): zero writes.
    let mut hw = FakeTpcEdit::tu106();
    let cfg = cf::parse_tpc_edit_config(Some(b"GPC3.TPC0"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::InvalidSelection));
    assert!(hw.writes.is_empty());

    // Explicit target in a GPC-disabled group: zero writes.
    let mut hw = FakeTpcEdit::tu104();
    hw.mmio.insert(cf::FUSE_STATUS_OPT_GPC, 0x8);
    let cfg = cf::parse_tpc_edit_config(Some(b"GPC3.TPC0"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::InvalidSelection));
    assert!(hw.writes.is_empty());

    // Locking all active GPCs empty leaves no usable GPC: zero writes.
    let mut hw = FakeTpcEdit::tu106();
    let mut cfg = cf::TpcEditConfig::empty();
    cfg.lock[0] = 0x3f;
    cfg.lock[1] = 0x3f;
    cfg.lock[2] = 0x3f;
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::WouldEmptyGpc));
    assert!(hw.writes.is_empty());

    // Locking the only remaining live GPC empty is also refused zero-write.
    let mut hw = FakeTpcEdit::tu106();
    hw.set_gpc_off(1, 0x3f);
    hw.set_gpc_off(2, 0x3f);
    hw.refresh_gpc_status();
    let mut cfg = cf::TpcEditConfig::empty();
    cfg.lock[0] = 0x3f;
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::WouldEmptyGpc));
    assert!(hw.writes.is_empty());

    // No-op request on an already fully-active card: Ok, changed=false,
    // and no sense/MMIO writes at all.
    let mut hw = FakeTpcEdit::tu106();
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert!(!report.changed);
    assert!(hw.writes.is_empty());
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_unmapped_ad103_and_unknown_dies_report_real_identity_zero_write() {
    // AD103 (0x193), GA100 (0xb70) and TU117-adjacent unknown 0x172 are not
    // registered in the TPC-EDIT layout table: refuse with UnsupportedDie
    // (never call a Turing gate table / never write), preserving the real
    // PMC_BOOT_0 and die_id. Consumer GA10x dies are covered below.
    for (die_id, boot0) in [
        (0x193u32, 0x1930_00a1u32),
        (0xb70u32, 0xb700_00a1u32),
        (0x172u32, 0x1720_00a1u32),
    ] {
        let mut hw = FakeTpcEdit::new(die_id, 3, 6, 0);
        let cfg = cf::parse_tpc_edit_config(Some(b"GPC0.TPC0"), None).unwrap();
        let report = run_tpc_edit(&mut hw, cfg);
        assert_eq!(
            report.result,
            Err(cf::TpcEditError::UnsupportedDie),
            "die_id {die_id:#x}"
        );
        assert_eq!(report.pmc_boot_0, boot0, "die_id {die_id:#x}");
        assert_eq!(report.die_id, die_id, "die_id {die_id:#x}");
        assert_eq!(report.die_name, "unknown", "die_id {die_id:#x}");
        assert!(
            hw.writes.is_empty(),
            "unknown die {die_id:#x} must receive zero writes: {:x?}",
            hw.writes
        );
    }
}

#[test]
fn tpc_edit_validate_for_boot0_support_matrix() {
    // Shared pure validator (used by execute_tpc_edit and the tx early gate):
    // unknown dies first, then per-bank mode support/ring capabilities.
    let tu106 = 0x1660_00a1;
    let auto = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let explicit_unlock = cf::parse_tpc_edit_config(Some(b"GPC0.TPC0"), None).unwrap();
    let explicit_lock = cf::parse_tpc_edit_config(None, Some(b"GPC0.TPC0")).unwrap();
    let gpc = cf::parse_tpc_edit_config_with_gpc(None, None, Some(b"GPC0")).unwrap();
    let ring_only = cf::parse_tpc_edit_config_with_gpc_ring(
        None,
        Some(b"GPC0.TPC0"),
        None,
        Some(b"gpc3"),
    )
    .unwrap();
    let gpc_ring = cf::parse_tpc_edit_config_with_gpc_ring(
        Some(b"all-off"),
        None,
        Some(b"GPC0"),
        Some(b"gpc3"),
    )
    .unwrap();

    // Turing die: all modes + gpc_unlock + ring_enum work.
    let layout = cf::validate_tpc_edit_for_boot0(tu106, &auto).unwrap();
    assert_eq!(layout.name, "TU106");
    assert_eq!(cf::validate_tpc_edit_for_boot0(tu106, &explicit_lock).unwrap().die_id, 0x166);
    assert_eq!(cf::validate_tpc_edit_for_boot0(tu106, &gpc).unwrap().die_id, 0x166);
    assert_eq!(cf::validate_tpc_edit_for_boot0(tu106, &gpc_ring).unwrap().die_id, 0x166);
    assert_eq!(
        cf::validate_tpc_edit_for_boot0(tu106, &ring_only),
        Err(cf::TpcEditError::RingUnsupported),
        "ring_enum without gpc_unlock is refused on Turing"
    );
    assert_eq!(
        cf::validate_tpc_edit_for_boot0(0x1680_00a1, &auto).unwrap().name,
        "TU116"
    );

    // Ada: only AD107, and only explicit tpc_lock.
    let ad107 = 0x1970_00a1;
    assert_eq!(
        cf::validate_tpc_edit_for_boot0(ad107, &explicit_lock).unwrap().name,
        "AD107"
    );
    assert_eq!(
        cf::validate_tpc_edit_for_boot0(ad107, &auto),
        Err(cf::TpcEditError::UnlockUnsupported)
    );
    assert_eq!(
        cf::validate_tpc_edit_for_boot0(ad107, &explicit_unlock),
        Err(cf::TpcEditError::UnlockUnsupported)
    );
    assert_eq!(
        cf::validate_tpc_edit_for_boot0(ad107, &gpc),
        Err(cf::TpcEditError::UnlockUnsupported)
    );
    assert_eq!(
        cf::validate_tpc_edit_for_boot0(ad107, &ring_only),
        Err(cf::TpcEditError::RingUnsupported)
    );

    // GA10x consumer dies: explicit tpc_unlock/tpc_lock only; auto and
    // gpc_unlock stay refused.
    for (boot0, name) in [
        (0xb720_00a1u32, "GA102"),
        (0xb730_00a1, "GA103"),
        (0xb740_00a1, "GA104"),
        (0xb760_00a1, "GA106"),
        (0xb770_00a1, "GA107"),
    ] {
        assert_eq!(
            cf::validate_tpc_edit_for_boot0(boot0, &explicit_unlock).unwrap().name,
            name,
            "boot0={boot0:#010x}"
        );
        assert_eq!(
            cf::validate_tpc_edit_for_boot0(boot0, &explicit_lock).unwrap().name,
            name,
            "boot0={boot0:#010x}"
        );
        assert_eq!(
            cf::validate_tpc_edit_for_boot0(boot0, &auto),
            Err(cf::TpcEditError::UnlockUnsupported),
            "boot0={boot0:#010x}"
        );
        assert_eq!(
            cf::validate_tpc_edit_for_boot0(boot0, &gpc),
            Err(cf::TpcEditError::UnlockUnsupported),
            "boot0={boot0:#010x}"
        );
        assert_eq!(
            cf::validate_tpc_edit_for_boot0(boot0, &ring_only),
            Err(cf::TpcEditError::RingUnsupported),
            "boot0={boot0:#010x}"
        );
    }

    // Unknown/unmapped dies are refused before any mode check, including
    // unreadable/poison PMC_BOOT_0 values.
    for (boot0, die_id) in [
        (0x1930_00a1, 0x193),
        (0x1720_00a1, 0x172),
        (0xb700_00a1, 0xb70),
        (0xb750_00a1, 0xb75),
        (u32::MAX, 0xfff),
        (0xbadf_5040, 0xbad),
        (0xbadf_2025, 0xbad),
    ] {
        for cfg in [&auto, &explicit_unlock, &explicit_lock, &gpc, &gpc_ring] {
            assert_eq!(
                cf::validate_tpc_edit_for_boot0(boot0, cfg),
                Err(cf::TpcEditError::UnsupportedDie),
                "boot0={boot0:#010x} die_id={die_id:#x}"
            );
        }
    }
}

#[test]
fn tpc_edit_error_path_restores_target_shadows_and_keeps_en_sw() {
    let mut hw = FakeTpcEdit::tu106();
    hw.set_tpc_bits(0, 0x01, 0);
    hw.stuck_status = true; // STATUS never follows the write -> VerifyTarget
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::VerifyTarget));
    assert_eq!(report.target_error_restored, Some(true));
    assert_eq!(report.en_sw_error_safe, Some(true));
    assert_eq!(report.en_sw, 1);
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_TPC_GPC0_DISABLE), Some(&0x01));
    assert_eq!(hw.mmio.get(&cf::FUSE_CTRL_OPT_TPC_GPC0), Some(&0));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PRIV_SEC_EN), Some(&1));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_GSP_DEBUG_DIS), Some(&1));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_failure_isolation_accepts_verified_rollback_and_zero_write_refusal() {
    // Verified rollback after target writes: base unlock may continue.
    let mut hw = FakeTpcEdit::tu106();
    hw.set_tpc_bits(0, 0x01, 0);
    hw.stuck_status = true;
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::VerifyTarget));
    assert_eq!(report.target_error_restored, Some(true));
    assert!(cf::tpc_edit_failure_is_isolated(&report));

    // Unknown die refuses before any TPC register write: base unlock may continue.
    let mut hw = FakeTpcEdit::new(0x193, 3, 6, 0);
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::UnsupportedDie));
    assert!(cf::tpc_edit_failure_is_isolated(&report));

    // GA10x resense gate still locked: zero-write refusal, base unlock may continue.
    let mut hw = FakeGa102TpcEdit::new(false, false, false);
    let cfg = cf::parse_tpc_edit_config(Some(b"GPC0.TPC0"), None).unwrap();
    let report = run_tpc_edit_ga102(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::ResenseBlocked));
    assert!(cf::tpc_edit_failure_is_isolated(&report));
}

#[test]
fn tpc_edit_failure_isolation_rejects_unverified_restore_and_unsafe_en_sw() {
    // Row-0 sense zeroes PRIV_SEC_EN; a stuck restore leaves it zeroed -> ShadowRestore.
    let mut hw = FakeTpcEdit::tu106();
    hw.set_tpc_bits(0, 0x01, 0);
    hw.stuck_reg = Some(cf::FUSE_OPT_PRIV_SEC_EN);
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::ShadowRestore));
    assert!(!cf::tpc_edit_failure_is_isolated(&report));

    // EN_SW_OVERRIDE cannot be forced to 1: unverified EN_SW state stays fatal.
    let mut hw = FakeTpcEdit::tu106();
    hw.set_tpc_bits(0, 0x01, 0);
    hw.stuck_reg = Some(cf::FUSE_EN_SW_OVERRIDE);
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::ShadowVerify));
    assert_eq!(report.en_sw_error_safe, Some(false));
    assert!(!cf::tpc_edit_failure_is_isolated(&report));
}

#[test]
fn tpc_edit_failure_isolation_rejects_issued_ring_commands() {
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x01);
    hw.mmio.insert(cf::FUSE_OPT_GPC_DEFECTIVE, 0x01);
    hw.gpc_openable = true;
    hw.ring_fault_cmd = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        None,
        None,
        Some(b"GPC0"),
        Some(b"gpc3,start4"),
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::RingFault));
    assert!(report.ring_ran);
    assert!(!cf::tpc_edit_failure_is_isolated(&report));
}

#[test]
fn tpc_edit_failure_isolation_rejects_failed_fuse_sense_commands() {
    // Sense timeout: controller never returned IDLE, so pre-edit shadow state
    // is unverified even though target writes were never issued.
    let mut hw = FakeTpcEdit::tu106();
    hw.set_tpc_bits(0, 0x01, 0);
    hw.sense_timeout = true;
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::SenseTimeout));
    assert!(!report.target_changed);
    assert!(!cf::tpc_edit_failure_is_isolated(&report));

    // Sense badf: FUSE_CTRL readback was poison, same conservative verdict.
    let mut hw = FakeTpcEdit::tu106();
    hw.set_tpc_bits(0, 0x01, 0);
    hw.sense_bad = true;
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::SenseFailed));
    assert!(!cf::tpc_edit_failure_is_isolated(&report));
}

#[test]
fn tpc_edit_failure_isolation_rejects_shadow_changes_without_verified_restore() {
    let mut hw = FakeTpcEdit::tu106();
    hw.set_tpc_bits(0, 0x01, 0);
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let mut report = run_tpc_edit(&mut hw, cfg);
    // Simulate a failure after Row-0 sense changed shadows but before the
    // target-write rollback could verify restoration: must stay fatal.
    report.result = Err(cf::TpcEditError::ResenseNoEffect);
    report.shadows_changed_by_sense = 1;
    report.target_changed = false;
    report.target_error_restored = None;
    assert!(!cf::tpc_edit_failure_is_isolated(&report));
    // With zero observed shadow changes the same refusal was zero-write safe.
    report.shadows_changed_by_sense = 0;
    assert!(cf::tpc_edit_failure_is_isolated(&report));
}

#[test]
fn tpc_edit_parse_accepts_tx_ini_style_values_and_empty_unlock_default() {
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), Some(b"GPC1.TPC4,GPC2.TPC0")).unwrap();
    assert_eq!(cfg.auto, Some(cf::TpcAutoUnlock::OffOnly));
    assert_eq!(cfg.lock, [0, 0x10, 0x01, 0, 0, 0, 0]);
    // Explicit unlock combined with auto mode is allowed.
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off, GPC1.TPC4"), None).unwrap();
    assert_eq!(cfg.auto, Some(cf::TpcAutoUnlock::OffOnly));
    assert_eq!(cfg.unlock, [0, 0x10, 0, 0, 0, 0, 0]);
}

// ---- Ada AD107 TPC lock-back core (fuse-shadow mirror extends to 0x82xxxx) --

struct FakeAdaTpcEdit {
    layout: cf::TpcDieLayout,
    mmio: BTreeMap<u32, u32>,
    cmd_polls: u32,
    row0_zeroed: bool,
    sense_zero_works: bool,
    resense_readonly: bool,
    wrote_wdata: bool,
    wrote_cmd_write: bool,
    writes: Vec<(u32, u32)>,
}

impl FakeAdaTpcEdit {
    const SECURITY_SHADOWS: [u32; 7] = [
        0x0082_0410,
        0x0082_0434,
        0x0082_063c,
        0x0082_0640,
        0x0082_0644,
        0x0082_06fc,
        0x0082_074c,
    ];
    const RESTING_ADDR: u32 = 0x033f;
    const ROW0: u32 = 0x24d5_5e87;

    fn new() -> Self {
        let layout = cf::tpc_die_layout(0x1970_00a1).expect("AD107 layout");
        let mut mmio = BTreeMap::new();
        mmio.insert(0, 0x1970_00a1);
        for gate in cf::ADA_TPC_GATES {
            mmio.insert(gate.addr, 0xffff_ffff);
        }
        // Stock-open controller PLMs (not required gates; logged by loader).
        mmio.insert(0x0082_00f8, 0xffff_ffff);
        mmio.insert(0x0082_00fc, 0xffff_ffff);
        mmio.insert(cf::ADA_FUSE_CTRL, cf::FUSE_CTRL_STATE_IDLE);
        mmio.insert(cf::ADA_FUSE_ADDR, Self::RESTING_ADDR);
        mmio.insert(cf::ADA_FUSE_DATA, 0);
        mmio.insert(cf::ADA_FUSE_WDATA, 0);
        mmio.insert(cf::ADA_FUSE_FUSETIME_RD1, 0x0003_0303);
        mmio.insert(cf::ADA_FUSE_FUSETIME_RD2, 0x0000_001e);
        mmio.insert(cf::ADA_FUSE_PRIV2INTFC, 0);
        mmio.insert(cf::ADA_FUSE_IFF_RECORD, 0x033f_02ff);
        mmio.insert(cf::ADA_FUSE_CRC_STATUS, 0x0000_4555);
        mmio.insert(cf::ADA_FUSE_ENABLE_FUSE_PROG_STATUS, 1);
        mmio.insert(cf::ADA_FUSE_DISABLE_SW_OVERRIDE_STATUS, 1);
        mmio.insert(cf::ADA_FUSE_OPT_DEBUG_FEAT_SW_OVR_EN, 0);
        mmio.insert(cf::ADA_FUSE_OPT_FEATURE_FUSES_OVERRIDE_DISABLE, 0);
        mmio.insert(cf::ADA_FUSE_OPT_SECURE_WDATA_WR_SECURE, 1);
        mmio.insert(cf::ADA_FUSE_OPT_SECURE_CTRL_WR_SECURE, 0);
        mmio.insert(cf::ADA_FUSE_OPT_SECURE_DEBUGCTRL_WR_SECURE, 0);
        mmio.insert(cf::ADA_FUSE_OPT_DEBUG_SW_OVR_EN, 0);
        mmio.insert(cf::ADA_FUSE_OPT_SECURE_RESENSE_DISABLE, 1);
        mmio.insert(cf::ADA_FUSE_EN_SW_OVERRIDE, 1);
        mmio.insert(cf::ADA_FUSE_DEBUGCTRL, 0x0040_0000);
        mmio.insert(cf::ADA_FUSE_STATUS_OPT_GPC, 0xff8);
        for off in Self::SECURITY_SHADOWS {
            mmio.insert(off, 1);
        }
        mmio.insert(cf::ADA_FUSE_OPT_PRIVKEY_ACC_DIS, 4);
        mmio.insert(cf::ADA_FUSE_OPT_SFK_ACC_DIS, 1);
        mmio.insert(cf::SEC2_SCP_CTL_STAT, 0x0000_0002);
        mmio.insert(cf::GSP_SCP_CTL_STAT, 0x0000_0002);
        for gpc in 0..layout.gpcs {
            let (opt, def, cp, ctrl, status) = cf::tpc_edit_regs_for(layout, gpc);
            mmio.insert(opt, 0);
            mmio.insert(def, 0);
            mmio.insert(cp, 0);
            mmio.insert(ctrl, 0);
            // AD107 reports the 4-TPC sentinel bits [5:4] in every GPC.
            mmio.insert(status, 0x30);
        }
        Self {
            layout,
            mmio,
            cmd_polls: 0,
            row0_zeroed: false,
            sense_zero_works: true,
            resense_readonly: false,
            wrote_wdata: false,
            wrote_cmd_write: false,
            writes: Vec::new(),
        }
    }

    fn refresh_status(&mut self, gpc: usize) {
        let (opt, def, cp, ctrl, status) = cf::tpc_edit_regs_for(self.layout, gpc);
        let wmask = self.layout.width_mask();
        let o = *self.mmio.get(&opt).unwrap_or(&0);
        let c = *self.mmio.get(&ctrl).unwrap_or(&0);
        let d = *self.mmio.get(&def).unwrap_or(&0);
        let p = *self.mmio.get(&cp).unwrap_or(&0);
        let low = (o | c | d | p) & wmask;
        self.mmio.insert(status, (0x30 & !wmask) | low);
    }

    /// Model the six-write SEC2 payload's heavy-secure writes before the
    /// verify-only host stage: OPT_TPC_GPC0_DISABLE=opt0, CTRL_OPT GPC0/1.
    fn apply_payload_lock(&mut self, opt0: u32, ctrl0: u32, ctrl1: u32) {
        self.mmio.insert(cf::ADA_TPC_OPT_DISABLE_BASE, opt0);
        self.mmio.insert(cf::ADA_TPC_CTRL_OPT_BASE, ctrl0);
        self.mmio.insert(cf::ADA_TPC_CTRL_OPT_BASE + 4, ctrl1);
        self.refresh_status(0);
        self.refresh_status(1);
    }

    fn read(&mut self, offset: u32) -> u32 {
        if offset == cf::ADA_FUSE_CTRL && self.cmd_polls > 0 {
            self.cmd_polls -= 1;
            if self.cmd_polls == 0 {
                self.mmio.insert(cf::ADA_FUSE_CTRL, cf::FUSE_CTRL_STATE_IDLE);
            }
        }
        *self.mmio.get(&offset).unwrap_or(&0)
    }

    fn write(&mut self, offset: u32, value: u32) {
        self.writes.push((offset, value));
        if offset == cf::ADA_FUSE_WDATA {
            self.wrote_wdata = true;
        }
        if offset == cf::ADA_FUSE_CTRL && (value & cf::FUSE_CTRL_CMD_MASK) == FUSE_CTRL_CMD_WRITE {
            self.wrote_cmd_write = true;
        }
        if offset == cf::ADA_FUSE_CTRL {
            if value == 0 {
                self.cmd_polls = 0;
                self.mmio.insert(offset, cf::FUSE_CTRL_STATE_IDLE);
                return;
            }
            if value == cf::ADA_FUSE_CMD_READ {
                let addr = *self.mmio.get(&cf::ADA_FUSE_ADDR).unwrap_or(&0);
                let dbg = *self.mmio.get(&cf::ADA_FUSE_DEBUGCTRL).unwrap_or(&0);
                let data = if dbg & cf::FUSE_DEBUGCTRL_SENSE_ZERO != 0 {
                    0
                } else if addr == 0 {
                    Self::ROW0
                } else {
                    0x4000_0000 ^ addr
                };
                self.mmio.insert(cf::ADA_FUSE_DATA, data);
                self.cmd_polls = 8;
                self.mmio.insert(offset, 0x0001_0001);
                return;
            }
            if value == cf::FUSE_CTRL_CMD_SENSE_CTRL {
                let dbg = *self.mmio.get(&cf::ADA_FUSE_DEBUGCTRL).unwrap_or(&0);
                if self.sense_zero_works && dbg & cf::FUSE_DEBUGCTRL_SENSE_ZERO != 0 {
                    for off in Self::SECURITY_SHADOWS {
                        self.mmio.insert(off, 0);
                    }
                    self.mmio.insert(cf::ADA_FUSE_OPT_PRIVKEY_ACC_DIS, 0);
                    self.mmio.insert(cf::ADA_FUSE_OPT_SFK_ACC_DIS, 0);
                    self.mmio.insert(cf::ADA_FUSE_OPT_SECURE_RESENSE_DISABLE, 0);
                    self.mmio
                        .insert(cf::ADA_FUSE_DISABLE_SW_OVERRIDE_STATUS, 0);
                    self.row0_zeroed = true;
                    self.mmio
                        .insert(cf::SEC2_SCP_CTL_STAT, cf::SCP_CTL_STAT_DEBUG_MODE | 2);
                    self.mmio
                        .insert(cf::GSP_SCP_CTL_STAT, cf::SCP_CTL_STAT_DEBUG_MODE | 2);
                }
                self.cmd_polls = 8;
                self.mmio.insert(offset, 0x0001_0003);
                return;
            }
        }
        // Before the Row-0/1 sense (DSOV=1) a read-only resense shadow drops
        // the probe's write-0; after the sense the override is live, so the
        // loader's restore-to-1 is accepted.
        if offset == cf::ADA_FUSE_OPT_SECURE_RESENSE_DISABLE
            && self.resense_readonly
            && value == 0
        {
            return;
        }
        if self.row0_zeroed
            && matches!(
                offset,
                cf::ADA_FUSE_OPT_PRIVKEY_ACC_DIS | cf::ADA_FUSE_OPT_SFK_ACC_DIS
            )
        {
            return;
        }
        let mut edited_gpc = None;
        for gpc in 0..self.layout.gpcs {
            let (opt, def, cp, ctrl, _) = cf::tpc_edit_regs_for(self.layout, gpc);
            if offset == opt || offset == ctrl || offset == def || offset == cp {
                edited_gpc = Some(gpc);
            }
        }
        // DSOV=1 (no successful Row-0/1 sense) silently drops the TPC shadow
        // writes on silicon; model that so a failed sense cannot look green.
        if edited_gpc.is_some() && !self.row0_zeroed {
            return;
        }
        self.mmio.insert(offset, value);
        if let Some(gpc) = edited_gpc {
            self.refresh_status(gpc);
        }
        if self.mmio.get(&cf::ADA_FUSE_OPT_PRIV_SEC_EN).copied() == Some(1)
            && self.mmio.get(&cf::ADA_FUSE_OPT_GSP_DEBUG_DIS).copied() == Some(1)
        {
            self.mmio.insert(cf::SEC2_SCP_CTL_STAT, 0x0000_0002);
            self.mmio.insert(cf::GSP_SCP_CTL_STAT, 0x0000_0002);
        }
    }
}

impl cf::MmioIo for FakeAdaTpcEdit {
    fn read32(&mut self, offset: u32) -> u32 {
        self.read(offset)
    }
    fn write32(&mut self, offset: u32, value: u32) {
        self.write(offset, value);
    }
}

impl cf::CmpIo for FakeAdaTpcEdit {
    fn config_read(&mut self, _target: cf::PciTarget, _offset: u8) -> u32 {
        u32::MAX
    }
    fn config_write16(&mut self, _target: cf::PciTarget, _offset: u8, _value: u16) -> bool {
        false
    }
    fn delay_us(&mut self, _microseconds: u32) {}
}

fn run_tpc_edit_ada(hw: &mut FakeAdaTpcEdit, config: cf::TpcEditConfig) -> cf::TpcEditReport {
    let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
    cf::run_tpc_edit(
        hw,
        &mut shadows,
        cf::TpcEditOptions { config },
    )
}

#[test]
fn tpc_edit_ad107_accepts_payload_applied_ctrl_lock_verify_only() {
    let mut hw = FakeAdaTpcEdit::new();
    assert_eq!(cf::FUSE_SHADOW_COUNT, 960);
    assert_eq!(
        cf::tpc_edit_regs_for(hw.layout, 0),
        (
            cf::ADA_TPC_OPT_DISABLE_BASE,
            cf::ADA_TPC_DEFECTIVE[0],
            cf::ADA_TPC_DISABLE_CP[0],
            cf::ADA_TPC_CTRL_OPT_BASE,
            cf::ADA_TPC_STATUS_OPT_BASE,
        )
    );
    // Round-5 payload shape: GPC0 gets both OPT and CTRL bits, GPC1 gets
    // the CTRL_OPT bit. STATUS mirrors the OR of both planes.
    hw.apply_payload_lock(0x4, 0x4, 0x4);
    let cfg = cf::parse_tpc_edit_config(None, Some(b"GPC0.TPC2,GPC1.TPC2")).unwrap();
    let report = run_tpc_edit_ada(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.die_name, "AD107");
    assert_eq!(report.gpcs, 3);
    assert_eq!(report.width, 4);
    assert_eq!(report.resolved_unlock, [0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.resolved_lock, [0x4, 0x4, 0, 0, 0, 0, 0]);
    assert_eq!(report.status_before, [0x34, 0x34, 0x30, 0, 0, 0, 0]);
    assert_eq!(report.status_after, [0x34, 0x34, 0x30, 0, 0, 0, 0]);
    assert_eq!(report.opt_before, [0x4, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.ctrl_before, [0x4, 0x4, 0, 0, 0, 0, 0]);
    assert_eq!(report.active_tpcs_before, 10);
    assert_eq!(report.active_tpcs_after, 10);
    assert_eq!(report.active_sms_before, 20);
    assert_eq!(report.active_sms_after, 20);
    assert!(!report.changed);
    assert!(report.ada_payload_lock);
    assert_eq!(report.en_sw, 1);
    assert_eq!(report.wdata, 0);
    assert_eq!(report.priv_sec_en, 1);
    assert_eq!(report.gsp_dbg_dis, 1);
    assert_eq!(report.dis_sw_override, 1);
    assert_eq!(report.ada_resense_disable, 1);
    assert_eq!(report.ada_fuse_ctrl, cf::FUSE_CTRL_STATE_IDLE);
    assert_eq!(report.ada_debugctrl, 0x0040_0000);
    assert!(!report.ada_probe.ran);
    assert!(hw.writes.is_empty()); // verify-only: zero host writes
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
    assert_eq!(hw.mmio.get(&cf::ADA_FUSE_CTRL), Some(&cf::FUSE_CTRL_STATE_IDLE));
    assert_eq!(hw.mmio.get(&cf::ADA_FUSE_DEBUGCTRL), Some(&0x0040_0000));
    let gate_addrs: Vec<u32> = cf::ADA_TPC_GATES.iter().map(|g| g.addr).collect();
    assert_eq!(gate_addrs, vec![0x0082_3804]);
    for gate in cf::ADA_TPC_GATES {
        assert_eq!(hw.mmio.get(&gate.addr), Some(&0xffff_ffff));
        assert!(hw.writes.iter().all(|&(a, _)| a != gate.addr));
    }
}

#[test]
fn tpc_edit_ad107_accepts_ctrl_only_payload_write() {
    let mut hw = FakeAdaTpcEdit::new();
    // Without the OPT A/B write, the CTRL_OPT plane alone must satisfy the
    // proof and mirror into STATUS for both GPCs.
    hw.apply_payload_lock(0, 0x4, 0x4);
    let cfg = cf::parse_tpc_edit_config(None, Some(b"GPC0.TPC2,GPC1.TPC2")).unwrap();
    let report = run_tpc_edit_ada(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.status_before, [0x34, 0x34, 0x30, 0, 0, 0, 0]);
    assert_eq!(report.opt_before, [0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.ctrl_before, [0x4, 0x4, 0, 0, 0, 0, 0]);
    assert!(report.ada_payload_lock);
    assert!(hw.writes.is_empty());
}

#[test]
fn tpc_edit_ad107_reads_resense_disable_probe_without_gating() {
    // Round-6 payload adds a heavy-secure 0x821058=0 write in place of the
    // inert OPT A/B probe. The host stage only reads it back: a 0 or 1 must
    // neither satisfy nor fail the TPC lock proof, and no host writes occur.
    let mut hw = FakeAdaTpcEdit::new();
    hw.apply_payload_lock(0, 0x4, 0x4);
    hw.mmio.insert(cf::ADA_FUSE_OPT_SECURE_RESENSE_DISABLE, 0);
    let cfg = cf::parse_tpc_edit_config(None, Some(b"GPC0.TPC2,GPC1.TPC2")).unwrap();
    let report = run_tpc_edit_ada(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert!(report.ada_payload_lock);
    assert_eq!(report.ada_resense_disable, 0);
    assert_eq!(report.ada_fuse_ctrl, cf::FUSE_CTRL_STATE_IDLE);
    assert_eq!(report.ada_debugctrl, 0x0040_0000);
    assert!(hw.writes.is_empty());
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_ad107_rejects_partial_or_unproven_payload_lock() {
    // GPC1 never got the payload write: STATUS stays 0x30 and the host stage
    // must report AdaPayloadNotApplied without attempting a sense or write.
    let mut hw = FakeAdaTpcEdit::new();
    hw.apply_payload_lock(0x4, 0x4, 0);
    let cfg = cf::parse_tpc_edit_config(None, Some(b"GPC0.TPC2,GPC1.TPC2")).unwrap();
    let report = run_tpc_edit_ada(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::AdaPayloadNotApplied));
    assert_eq!(report.status_before, [0x34, 0x30, 0x30, 0, 0, 0, 0]);
    assert_eq!(report.status_after, [0x34, 0x30, 0x30, 0, 0, 0, 0]);
    assert_eq!(report.active_tpcs_after, 11);
    assert!(report.changed);
    assert!(!report.ada_payload_lock);
    assert!(!report.ada_probe.ran);
    assert!(hw.writes.is_empty());
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);

    // STATUS mirror set but neither CTRL nor OPT carries the lock bit: not
    // accepted as payload proof (readback is the only verdict).
    let mut hw = FakeAdaTpcEdit::new();
    hw.mmio.insert(cf::ADA_TPC_STATUS_OPT_BASE, 0x34);
    hw.mmio.insert(cf::ADA_TPC_STATUS_OPT_BASE + 4, 0x34);
    let cfg = cf::parse_tpc_edit_config(None, Some(b"GPC0.TPC2,GPC1.TPC2")).unwrap();
    let report = run_tpc_edit_ada(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::AdaPayloadNotApplied));
    assert!(hw.writes.is_empty());
}

#[test]
fn tpc_edit_ad107_zero_sense_noop_does_not_green_targets() {
    // Historical round-4 failure mode: DSOV=1 drops host target writes and
    // CMD_SENSE_CTRL is a no-op. The verify-only Ada stage must not write at
    // all and must refuse the missing payload lock.
    let mut hw = FakeAdaTpcEdit::new();
    hw.sense_zero_works = false;
    let cfg = cf::parse_tpc_edit_config(None, Some(b"GPC0.TPC2,GPC1.TPC2")).unwrap();
    let report = run_tpc_edit_ada(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::AdaPayloadNotApplied));
    assert_eq!(report.dis_sw_override, 1);
    assert_eq!(report.status_after, [0x30, 0x30, 0x30, 0, 0, 0, 0]);
    assert_eq!(report.active_tpcs_after, 12);
    assert_eq!(hw.mmio.get(&cf::ADA_TPC_OPT_DISABLE_BASE), Some(&0));
    assert_eq!(hw.mmio.get(&cf::ADA_TPC_CTRL_OPT_BASE), Some(&0));
    assert_eq!(hw.mmio.get(&cf::ADA_FUSE_CTRL), Some(&cf::FUSE_CTRL_STATE_IDLE));
    assert!(hw.writes.is_empty());
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_ad107_refuses_unlock_and_closed_gates_zero_write() {
    // Ada AD107: auto-unlock, explicit tpc_unlock and gpc_unlock are all
    // refused with UnlockUnsupported and zero writes (explicit tpc_lock is
    // the only supported Ada path). ring_enum without gpc_unlock is refused.
    let mut hw = FakeAdaTpcEdit::new();
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit_ada(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::UnlockUnsupported));
    assert_eq!(report.pmc_boot_0, 0x1970_00a1);
    assert_eq!(report.die_id, 0x197);
    assert!(hw.writes.is_empty());

    let mut hw = FakeAdaTpcEdit::new();
    let cfg = cf::parse_tpc_edit_config(Some(b"GPC0.TPC0"), None).unwrap();
    let report = run_tpc_edit_ada(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::UnlockUnsupported));
    assert!(hw.writes.is_empty());

    let mut hw = FakeAdaTpcEdit::new();
    let cfg = cf::parse_tpc_edit_config_with_gpc(None, None, Some(b"GPC0")).unwrap();
    let report = run_tpc_edit_ada(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::UnlockUnsupported));
    assert!(hw.writes.is_empty());

    let mut hw = FakeAdaTpcEdit::new();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        None,
        Some(b"GPC0.TPC2"),
        None,
        Some(b"gpc3"),
    )
    .unwrap();
    let report = run_tpc_edit_ada(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::RingUnsupported));
    assert!(hw.writes.is_empty());

    let cfg = cf::parse_tpc_edit_config(None, Some(b"GPC0.TPC2")).unwrap();
    for gate in cf::ADA_TPC_GATES {
        let mut hw = FakeAdaTpcEdit::new();
        hw.mmio.insert(gate.addr, 0xffff_ff8f); // required PLM stock-closed
        let report = run_tpc_edit_ada(&mut hw, cfg);
        assert_eq!(
            report.result,
            Err(cf::TpcEditError::Preflight),
            "gate {} {:#x}",
            gate.name,
            gate.addr
        );
        assert!(hw.writes.is_empty(), "gate {} {:#x}", gate.name, gate.addr);
    }
}


// ---- Experimental GA102 host TPC probe (issue #169, 10de:2208) -------------

struct FakeGa102TpcEdit {
    layout: cf::TpcDieLayout,
    mmio: BTreeMap<u32, u32>,
    cmd_polls: u32,
    row0_zeroed: bool,
    sense_effective: bool,
    wrote_wdata: bool,
    wrote_cmd_write: bool,
    writes: Vec<(u32, u32)>,
}

impl FakeGa102TpcEdit {
    fn new(payload_gpc0_cleared: bool, resense_cleared: bool, sense_effective: bool) -> Self {
        Self::with_boot0(0xb720_00a1, payload_gpc0_cleared, resense_cleared, sense_effective)
    }

    fn with_boot0(
        boot0: u32,
        payload_gpc0_cleared: bool,
        resense_cleared: bool,
        sense_effective: bool,
    ) -> Self {
        let layout = cf::tpc_die_layout(boot0).expect("GA10x layout");
        let mut mmio = BTreeMap::new();
        mmio.insert(0, boot0);
        for gate in cf::GA10X_TPC_GATES {
            mmio.insert(gate.addr, 0xffff_ffff);
        }
        mmio.insert(cf::ADA_FUSE_CTRL, 0xe004_0000);
        mmio.insert(cf::ADA_FUSE_ADDR, 0x33f);
        mmio.insert(cf::ADA_FUSE_DATA, 0);
        mmio.insert(cf::ADA_FUSE_WDATA, 0);
        mmio.insert(cf::ADA_FUSE_EN_SW_OVERRIDE, 1);
        mmio.insert(cf::ADA_FUSE_DEBUGCTRL, 0);
        mmio.insert(cf::ADA_FUSE_DISABLE_SW_OVERRIDE_STATUS, 1);
        mmio.insert(cf::ADA_FUSE_OPT_SECURE_RESENSE_DISABLE, if resense_cleared { 0 } else { 1 });
        mmio.insert(cf::ADA_FUSE_OPT_PRIV_SEC_EN, 1);
        mmio.insert(cf::ADA_FUSE_OPT_GSP_DEBUG_DIS, 1);
        mmio.insert(cf::ADA_FUSE_OPT_PRIVKEY_ACC_DIS, 4);
        mmio.insert(cf::ADA_FUSE_OPT_SFK_ACC_DIS, 1);
        mmio.insert(cf::ADA_FUSE_STATUS_OPT_GPC, 0);
        mmio.insert(cf::SEC2_SCP_CTL_STAT, 0x0000_0002);
        mmio.insert(cf::GSP_SCP_CTL_STAT, 0x0000_0002);
        for gpc in 0..layout.gpcs {
            let (opt, def, cp, ctrl, status) = cf::tpc_edit_regs_for(layout, gpc);
            let cut = match gpc {
                0 => if payload_gpc0_cleared { 0 } else { 1 },
                1 => 1,
                _ => 0,
            };
            mmio.insert(opt, cut);
            mmio.insert(def, 0);
            mmio.insert(cp, 0);
            mmio.insert(ctrl, 0);
            mmio.insert(status, cut);
        }
        Self {
            layout,
            mmio,
            cmd_polls: 0,
            row0_zeroed: false,
            sense_effective,
            wrote_wdata: false,
            wrote_cmd_write: false,
            writes: Vec::new(),
        }
    }

    fn refresh_status(&mut self, gpc: usize) {
        let (opt, def, cp, ctrl, status) = cf::tpc_edit_regs_for(self.layout, gpc);
        let wmask = self.layout.width_mask();
        let o = *self.mmio.get(&opt).unwrap_or(&0);
        let c = *self.mmio.get(&ctrl).unwrap_or(&0);
        let d = *self.mmio.get(&def).unwrap_or(&0);
        let p = *self.mmio.get(&cp).unwrap_or(&0);
        self.mmio.insert(status, (o | c | d | p) & wmask);
    }

    fn read(&mut self, offset: u32) -> u32 {
        if offset == cf::ADA_FUSE_CTRL && self.cmd_polls > 0 {
            self.cmd_polls -= 1;
            if self.cmd_polls == 0 {
                self.mmio.insert(cf::ADA_FUSE_CTRL, 0xe004_0000);
            }
        }
        *self.mmio.get(&offset).unwrap_or(&0)
    }

    fn write(&mut self, offset: u32, value: u32) {
        self.writes.push((offset, value));
        if offset == cf::ADA_FUSE_WDATA {
            self.wrote_wdata = true;
        }
        if offset == cf::ADA_FUSE_CTRL && (value & cf::FUSE_CTRL_CMD_MASK) == 2 {
            self.wrote_cmd_write = true;
        }
        if offset == cf::ADA_FUSE_CTRL {
            if value == cf::FUSE_CTRL_CMD_SENSE_CTRL {
                let dbg = *self.mmio.get(&cf::ADA_FUSE_DEBUGCTRL).unwrap_or(&0);
                let resense = *self.mmio.get(&cf::ADA_FUSE_OPT_SECURE_RESENSE_DISABLE).unwrap_or(&1);
                if self.sense_effective
                    && resense == 0
                    && (dbg & cf::FUSE_DEBUGCTRL_SENSE_ZERO) != 0
                {
                    // Row-0/1 sense clears the security shadows and DSOV;
                    // the loader must restore the shadows, then verify DSOV
                    // before touching any target shadow.
                    self.mmio.insert(cf::ADA_FUSE_OPT_PRIV_SEC_EN, 0);
                    self.mmio.insert(cf::ADA_FUSE_OPT_GSP_DEBUG_DIS, 0);
                    self.mmio.insert(cf::ADA_FUSE_DISABLE_SW_OVERRIDE_STATUS, 0);
                    self.row0_zeroed = true;
                    self.cmd_polls = 8;
                    self.mmio.insert(offset, 0x0001_0003);
                } else {
                    // FUSE_CTRL=3 is a no-op while the resense gate is
                    // closed (or the host sense path is ineffective).
                    self.mmio.insert(offset, 0xe004_0000);
                }
                return;
            }
            if self.cmd_polls == 0 {
                self.mmio.insert(offset, 0xe004_0000);
            }
            return;
        }
        if self.row0_zeroed
            && matches!(
                offset,
                cf::ADA_FUSE_OPT_PRIVKEY_ACC_DIS | cf::ADA_FUSE_OPT_SFK_ACC_DIS
            )
        {
            return;
        }
        let mut edited_gpc = None;
        for gpc in 0..self.layout.gpcs {
            let (opt, def, cp, ctrl, _) = cf::tpc_edit_regs_for(self.layout, gpc);
            if offset == opt || offset == ctrl || offset == def || offset == cp {
                edited_gpc = Some(gpc);
            }
        }
        if edited_gpc.is_some() && !self.row0_zeroed {
            // DSOV=1 silently drops target shadow writes on GA10x.
            return;
        }
        self.mmio.insert(offset, value);
        if let Some(gpc) = edited_gpc {
            self.refresh_status(gpc);
        }
    }
}

impl cf::MmioIo for FakeGa102TpcEdit {
    fn read32(&mut self, offset: u32) -> u32 {
        self.read(offset)
    }
    fn write32(&mut self, offset: u32, value: u32) {
        self.write(offset, value);
    }
}

impl cf::CmpIo for FakeGa102TpcEdit {
    fn config_read(&mut self, _target: cf::PciTarget, _offset: u8) -> u32 {
        u32::MAX
    }
    fn config_write16(&mut self, _target: cf::PciTarget, _offset: u8, _value: u16) -> bool {
        false
    }
    fn delay_us(&mut self, _microseconds: u32) {}
}

fn run_tpc_edit_ga102(hw: &mut FakeGa102TpcEdit, config: cf::TpcEditConfig) -> cf::TpcEditReport {
    let mut shadows = [0u32; cf::FUSE_SHADOW_COUNT];
    cf::run_tpc_edit(
        hw,
        &mut shadows,
        cf::TpcEditOptions { config },
    )
}

#[test]
fn tpc_edit_ga102_layout_and_payload_direct_target_noop() {
    let layout = cf::tpc_die_layout(0xb720_00a1).expect("GA102");
    assert_eq!(layout.name, "GA102");
    assert_eq!(layout.die_id, 0xb72);
    assert_eq!(layout.gpcs, 7);
    assert_eq!(layout.tpcs_per_gpc, 6);
    assert_eq!(layout.full_tpcs(), 42);
    assert_eq!(layout.full_sms(), 84);
    assert_eq!(
        cf::tpc_edit_regs_for(layout, 6),
        (
            0x0082_0778,
            cf::GA10X_TPC_DEFECTIVE[6],
            cf::GA10X_TPC_DISABLE_CP[6],
            0x0082_0850,
            0x0082_0c50,
        )
    );

    // Payload's heavy-secure GPC0.TPC0 write already landed: OPT GPC0=0 and
    // the effective STATUS shows 41 active TPCs; the host stage verifies
    // without issuing any write/sense.
    let mut hw = FakeGa102TpcEdit::new(true, false, false);
    let cfg = cf::parse_tpc_edit_config(Some(b"GPC0.TPC0"), None).unwrap();
    let report = run_tpc_edit_ga102(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.die_name, "GA102");
    assert_eq!(report.gpcs, 7);
    assert_eq!(report.width, 6);
    assert_eq!(report.status_before, [0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(report.opt_before, [0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(report.resolved_unlock, [1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.active_tpcs_before, 41);
    assert_eq!(report.active_tpcs_after, 41);
    assert_eq!(report.ada_resense_disable, 1);
    assert!(!report.changed);
    assert!(hw.writes.is_empty());
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_ga102_resense_blocked_when_payload_clear_rejected() {
    // Payload's 0x821058=0 was rejected (still 1): an explicit unlock must
    // stop at the readback gate with zero writes (no DEBUGCTRL/FUSE_CTRL,
    // no target writes).
    let mut hw = FakeGa102TpcEdit::new(false, false, false);
    let cfg = cf::parse_tpc_edit_config(Some(b"GPC0.TPC0"), None).unwrap();
    let report = run_tpc_edit_ga102(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::ResenseBlocked));
    assert_eq!(report.status_before, [1, 1, 0, 0, 0, 0, 0]);
    assert_eq!(report.ada_resense_disable, 1);
    assert_eq!(report.active_tpcs_before, 40);
    assert_eq!(report.active_tpcs_after, 40);
    assert!(hw.writes.is_empty());
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_ga102_resense_clears_dsov_then_unlocks_gpc0_tpc0() {
    // Payload cleared 0x821058 to 0 and left GPC0.TPC0 disabled; the host
    // Row-0/1 sense works, DSOV clears, and the target write lands.
    let mut hw = FakeGa102TpcEdit::new(false, true, true);
    let cfg = cf::parse_tpc_edit_config(Some(b"GPC0.TPC0"), None).unwrap();
    let report = run_tpc_edit_ga102(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.die_name, "GA102");
    assert_eq!(report.resolved_unlock, [1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.status_before, [1, 1, 0, 0, 0, 0, 0]);
    assert_eq!(report.status_after, [0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(report.opt_before, [1, 1, 0, 0, 0, 0, 0]);
    assert_eq!(report.opt_after, [0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(report.active_tpcs_before, 40);
    assert_eq!(report.active_tpcs_after, 41);
    assert_eq!(report.active_sms_before, 80);
    assert_eq!(report.active_sms_after, 82);
    assert!(report.changed);
    assert!(report.target_changed);
    assert!(report.en_sw_forced);
    assert_eq!(report.en_sw, 1);
    assert_eq!(report.dis_sw_override, 0);
    assert_eq!(report.ada_resense_disable, 0);
    assert_eq!(report.fuse_ctrl_sense_polls, 8);
    assert!(report.fuse_ctrl_sense_saw_nonidle);
    assert!(report.shadows_changed_by_sense >= 2);
    assert_eq!(hw.mmio.get(&cf::ADA_FUSE_OPT_PRIV_SEC_EN), Some(&1));
    assert_eq!(hw.mmio.get(&cf::ADA_FUSE_OPT_GSP_DEBUG_DIS), Some(&1));
    assert_eq!(hw.mmio.get(&cf::ADA_FUSE_OPT_SECURE_RESENSE_DISABLE), Some(&0));
    assert_eq!(hw.mmio.get(&cf::ADA_TPC_OPT_DISABLE_BASE), Some(&0));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
    assert!(hw
        .writes
        .iter()
        .any(|&(a, v)| a == cf::ADA_TPC_OPT_DISABLE_BASE && v == 0));
    assert!(hw
        .writes
        .iter()
        .any(|&(a, _)| a == cf::ADA_FUSE_DEBUGCTRL));
    assert!(hw
        .writes
        .iter()
        .any(|&(a, v)| a == cf::ADA_FUSE_CTRL && v == cf::FUSE_CTRL_CMD_SENSE_CTRL));
}

#[test]
fn tpc_edit_ga102_resense_unlocks_both_opt_cuts_with_whole_gpc4_cut() {
    // Matches both known RTX 3080/3080 Ti GA102 field states:
    // STATUS/OPT = [1,1,0,0,0x3f,0,0] (GPC0.TPC0 + GPC1.TPC0 OPT cuts and
    // whole-GPC4 disable). Resense clears DSOV, so both selected cuts unlock:
    // 34 -> 36 TPC / 68 -> 72 SM; GPC4's 6 disabled TPCs stay untouched.
    let mut hw = FakeGa102TpcEdit::new(false, true, true);
    let (opt4, _def4, _cp4, ctrl4, status4) = cf::tpc_edit_regs_for(hw.layout, 4);
    hw.mmio.insert(opt4, 0x3f);
    hw.mmio.insert(ctrl4, 0);
    hw.mmio.insert(status4, 0x3f);
    hw.mmio.insert(cf::ADA_FUSE_STATUS_OPT_GPC, 1 << 4);
    let cfg = cf::parse_tpc_edit_config(Some(b"GPC0.TPC0,GPC1.TPC0"), None).unwrap();
    let report = run_tpc_edit_ga102(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.resolved_unlock, [1, 1, 0, 0, 0, 0, 0]);
    assert_eq!(report.status_before, [1, 1, 0, 0, 0x3f, 0, 0]);
    assert_eq!(report.status_after, [0, 0, 0, 0, 0x3f, 0, 0]);
    assert_eq!(report.opt_before, [1, 1, 0, 0, 0x3f, 0, 0]);
    assert_eq!(report.opt_after, [0, 0, 0, 0, 0x3f, 0, 0]);
    assert_eq!(report.active_tpcs_before, 34);
    assert_eq!(report.active_tpcs_after, 36);
    assert_eq!(report.active_sms_before, 68);
    assert_eq!(report.active_sms_after, 72);
    assert_eq!(report.stat_gpc_before, 1 << 4);
    assert_eq!(report.stat_gpc_after, 1 << 4);
    assert_eq!(hw.mmio.get(&cf::ADA_TPC_OPT_DISABLE_BASE), Some(&0));
    assert_eq!(hw.mmio.get(&(cf::ADA_TPC_OPT_DISABLE_BASE + 4)), Some(&0));
    assert_eq!(hw.mmio.get(&opt4), Some(&0x3f));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_ga102_resense_noop_blocks_target_writes() {
    // 0x821058=0 but the host sense is a no-op (FUSE_CTRL stays IDLE, DSOV
    // stays 1): refuse before any target shadow write.
    let mut hw = FakeGa102TpcEdit::new(false, true, false);
    let cfg = cf::parse_tpc_edit_config(Some(b"GPC0.TPC0"), None).unwrap();
    let report = run_tpc_edit_ga102(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::ResenseNoEffect));
    assert_eq!(report.dis_sw_override, 1);
    assert!(!report.fuse_ctrl_sense_saw_nonidle);
    assert_eq!(report.shadows_changed_by_sense, 0);
    assert_eq!(report.status_after, [1, 1, 0, 0, 0, 0, 0]);
    assert_eq!(hw.mmio.get(&cf::ADA_TPC_OPT_DISABLE_BASE), Some(&1));
    assert!(hw
        .writes
        .iter()
        .all(|&(a, _)| a != cf::ADA_TPC_OPT_DISABLE_BASE
            && a != cf::ADA_TPC_CTRL_OPT_BASE));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_ga102_refuses_auto_and_closed_gate_zero_write() {
    let mut hw = FakeGa102TpcEdit::new(false, true, true);
    let cfg = cf::parse_tpc_edit_config(Some(b"all-off"), None).unwrap();
    let report = run_tpc_edit_ga102(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::UnlockUnsupported));
    assert_eq!(report.pmc_boot_0, 0xb720_00a1);
    assert_eq!(report.die_id, 0xb72);
    assert!(hw.writes.is_empty());

    let mut hw = FakeGa102TpcEdit::new(false, true, true);
    let cfg = cf::parse_tpc_edit_config_with_gpc(None, None, Some(b"GPC0")).unwrap();
    let report = run_tpc_edit_ga102(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::UnlockUnsupported));
    assert!(hw.writes.is_empty());

    let mut hw = FakeGa102TpcEdit::new(false, true, true);
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        None,
        Some(b"GPC0.TPC0"),
        None,
        Some(b"gpc3"),
    )
    .unwrap();
    let report = run_tpc_edit_ga102(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::RingUnsupported));
    assert!(hw.writes.is_empty());

    let cfg = cf::parse_tpc_edit_config(Some(b"GPC0.TPC0"), None).unwrap();
    for gate in cf::GA10X_TPC_GATES {
        let mut hw = FakeGa102TpcEdit::new(false, true, true);
        hw.mmio.insert(gate.addr, 0xffff_ff8f);
        let report = run_tpc_edit_ga102(&mut hw, cfg);
        assert_eq!(
            report.result,
            Err(cf::TpcEditError::Preflight),
            "gate {} {:#x}",
            gate.name,
            gate.addr
        );
        assert!(hw.writes.is_empty(), "gate {} {:#x}", gate.name, gate.addr);
    }
}

#[test]
fn tpc_edit_ga10x_all_consumer_layouts_and_ga104_resense_blocked() {
    // Every consumer GA10x die is mapped with its ssdiag geometry; the shared
    // GPC0..6 DEF/CP tables cover each die's physical GPC count.
    for (boot0, name, gpcs, width) in [
        (0xb720_00a1u32, "GA102", 7usize, 6u32),
        (0xb730_00a1, "GA103", 6, 5),
        (0xb740_00a1, "GA104", 6, 4),
        (0xb760_00a1, "GA106", 3, 5),
        (0xb770_00a1, "GA107", 2, 5),
    ] {
        let layout = cf::tpc_die_layout(boot0).expect("GA10x layout");
        assert_eq!(layout.name, name);
        assert_eq!(layout.bank, cf::TpcBankKind::Ga10x);
        assert_eq!(layout.gpcs, gpcs, "{name}");
        assert_eq!(layout.tpcs_per_gpc, width, "{name}");
        assert_eq!(layout.full_tpcs(), gpcs as u32 * width, "{name}");
        assert_eq!(layout.full_sms(), layout.full_tpcs() * 2, "{name}");
        let last = gpcs - 1;
        let (opt, def, cp, ctrl, status) = cf::tpc_edit_regs_for(layout, last);
        assert_eq!(opt, cf::ADA_TPC_OPT_DISABLE_BASE + 4 * last as u32, "{name}");
        assert_eq!(def, cf::GA10X_TPC_DEFECTIVE[last], "{name}");
        assert_eq!(cp, cf::GA10X_TPC_DISABLE_CP[last], "{name}");
        assert_eq!(ctrl, cf::ADA_TPC_CTRL_OPT_BASE + 4 * last as u32, "{name}");
        assert_eq!(status, cf::ADA_TPC_STATUS_OPT_BASE + 4 * last as u32, "{name}");
    }

    // GA104 (RTX 3060 12 GB / 3070 class) reaches the fail-closed probe:
    // stock 0x821058=1 returns ResenseBlocked with zero writes (no host
    // sense, no target shadow write).
    let mut hw = FakeGa102TpcEdit::with_boot0(0xb740_00a1, false, false, false);
    let cfg = cf::parse_tpc_edit_config(Some(b"GPC0.TPC0"), None).unwrap();
    let report = run_tpc_edit_ga102(&mut hw, cfg);
    assert_eq!(report.result, Err(cf::TpcEditError::ResenseBlocked));
    assert_eq!(report.die_name, "GA104");
    assert_eq!(report.gpcs, 6);
    assert_eq!(report.width, 4);
    assert_eq!(report.status_before, [1, 1, 0, 0, 0, 0, 0]);
    assert_eq!(report.active_tpcs_before, 22);
    assert_eq!(report.active_tpcs_after, 22);
    assert!(hw.writes.is_empty());
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_ga102_explicit_lock_still_works() {
    // GA102 explicit tpc_lock remains supported: payload cleared GPC0.TPC0
    // (OPT=0), resense gate is clear, the host Row-0/1 sense works and the
    // lock write lands (GPC0 status 0 -> 1, 41 -> 40 active TPC).
    let mut hw = FakeGa102TpcEdit::new(true, true, true);
    let cfg = cf::parse_tpc_edit_config(None, Some(b"GPC0.TPC0")).unwrap();
    let report = run_tpc_edit_ga102(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.die_name, "GA102");
    assert_eq!(report.resolved_lock, [1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(report.status_before, [0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(report.status_after, [1, 1, 0, 0, 0, 0, 0]);
    assert_eq!(report.opt_before, [0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(report.opt_after, [1, 1, 0, 0, 0, 0, 0]);
    assert_eq!(report.active_tpcs_before, 41);
    assert_eq!(report.active_tpcs_after, 40);
    assert_eq!(report.active_sms_after, 80);
    assert!(report.changed);
    assert!(report.target_changed);
    assert!(hw
        .writes
        .iter()
        .any(|&(a, v)| a == cf::ADA_TPC_OPT_DISABLE_BASE && v == 1));
    assert!(!hw.wrote_wdata);
    assert!(!hw.wrote_cmd_write);
}

#[test]
fn tpc_edit_gpc_unlock_keeps_all_def_pes_disabled_tu116() {
    // Issue #536 topology: TU116 (4 TPC/GPC -> 2 PES/GPC, contiguous pairs).
    // GPC0.TPC0 [OFF]; GPC1 whole-row disabled with TPC0/1 [DEF] and TPC2/3
    // healthy [OFF]; GPC2 full. Unlocking GPC1 must clear only PES1
    // (TPC2/3), leaving PES0's disable/CP shadows intact because both of its
    // TPCs stay off. After FLR DevInit may still self-disable the empty PES0
    // (PES_CTRL bit0=1, PES_STATUS 0x5) and the post-FLR check must accept
    // that while rejecting any disabled PES that holds an active TPC.
    let tu116 = cf::tpc_die_layout(0x1680_0000).unwrap();
    assert_eq!(cf::turing_pes_per_gpc(tu116), 2);
    assert_eq!(cf::turing_pes_tpc_mask(tu116, 0), 0x3);
    assert_eq!(cf::turing_pes_tpc_mask(tu116, 1), 0xc);
    assert_eq!(cf::turing_pes_enable_mask(tu116, 0x0), 0);
    assert_eq!(cf::turing_pes_enable_mask(tu116, 0x8), 0x2);
    assert_eq!(cf::turing_pes_enable_mask(tu116, 0xc), 0x2);

    for (unlock, want_status, want_active) in [
        (&b"GPC1.TPC3"[..], 0x37u32, 0x8u32),
        (&b"GPC1.TPC2,GPC1.TPC3"[..], 0x33u32, 0xcu32),
    ] {
        let mut hw = FakeTpcEdit::tu116();
        hw.set_tpc_bits(0, 0x01, 0);
        hw.set_gpc_off(1, 0x03);
        hw.gpc_openable = true;
        hw.refresh_gpc_status();
        assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PES_DISABLE), Some(&0x18));
        assert_eq!(hw.mmio.get(&(cf::FUSE_STATUS_OPT_PES_GPC0 + 4)), Some(&0x7));

        let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
            Some(unlock),
            None,
            Some(b"GPC1"),
            None,
        )
        .unwrap();
        let report = run_tpc_edit(&mut hw, cfg);
        assert_eq!(report.result, Ok(()), "unlock={unlock:?}");
        assert!(report.topology_refresh_pending);
        assert_eq!(report.status_after[0], 0x31);
        assert_eq!(report.status_after[1], want_status);
        assert_eq!(report.status_after[2], 0x30);
        assert_eq!((!want_status) & 0xf, want_active);
        assert_eq!(report.active_tpcs_before, 7);
        assert_eq!(report.active_tpcs_after, 7 + want_active.count_ones());
        assert_eq!(report.active_sms_after, report.active_tpcs_after * 2);
        // PES1 cleared, PES0 (all-DEF) keeps its pre-edit disable/CP bits.
        assert_eq!(report.pes_opt_before, 0x18);
        assert_eq!(report.pes_opt_after, 0x8);
        assert_eq!(report.pes_opt_cp_before, 0x18);
        assert_eq!(report.pes_opt_cp_after, 0x8);
        assert_eq!(report.pes_ctrl_before[1], 0);
        assert_eq!(report.pes_ctrl_after[1], 0);
        assert_eq!(report.pes_status_before[1], 0x7);
        assert_eq!(report.pes_status_after[1], 0x5);
        assert!(report.pes_touched);
        assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PES_DISABLE), Some(&0x8));
        assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PES_DISABLE_CP), Some(&0x8));
        assert_eq!(hw.mmio.get(&(cf::FUSE_STATUS_OPT_PES_GPC0 + 4)), Some(&0x5));
        assert!(!hw.wrote_wdata);
        assert!(!hw.wrote_cmd_write);

        // DevInit re-latch after FLR: GPC1 PES0 is still disabled by
        // hardware (CTRL bit0=1 + STATUS 0x5) and TPC3/TPC2..3 are active.
        let regs = cf::TpcPostFlrRegs {
            en_sw: 1,
            stat_gpc: report.stat_gpc_after,
            opt_gpc: report.gpc_disable_after,
            opt_gpc_cp: report.gpc_disable_cp_after,
            opt_gpc_def: report.gpc_defective_after,
            ctrl_gpc: report.gpc_ctrl_after,
            gr_topo: 0x0402_0003,
            ring_enum_gpc: 3,
            status_tpc: report.status_after,
            pes_opt: report.pes_opt_after,
            pes_opt_cp: report.pes_opt_cp_after,
            pes_ctrl: [0, 0x1, 0, 0, 0, 0, 0],
            pes_status: [0x4, 0x5, 0x4, 0, 0, 0, 0],
        };
        assert_eq!(
            cf::turing_post_flr_check(tu116, &report, &regs),
            Ok(()),
            "unlock={unlock:?}"
        );
        // Disabling the PES that holds the active TPC (PES1) is rejected
        // even if the raw disabled mask has an all-DEF-looking bit.
        let mut bad = regs;
        bad.pes_status[1] = 0x7;
        assert_eq!(
            cf::turing_post_flr_check(tu116, &report, &bad),
            Err("pes-status")
        );
        let mut bad = regs;
        bad.pes_ctrl[1] = 0x2;
        assert_eq!(
            cf::turing_post_flr_check(tu116, &report, &bad),
            Err("pes-status")
        );
    }
}

#[test]
fn tpc_edit_gpc_unlock_keeps_all_def_pes_disabled_tu102() {
    // 6-TPC die (3 PES/GPC): GPC0.TPC0/1 [DEF], TPC2..5 healthy [OFF].
    // Contiguous PES0 (TPC0/1) stays disabled; PES1/PES2 clear. The
    // post-FLR check accepts either contiguous or modulo-3 pairing for
    // 6-TPC dies while still rejecting a disabled PES with an active TPC.
    let mut hw = FakeTpcEdit::tu102();
    hw.set_gpc_off(0, 0x03);
    hw.gpc_openable = true;
    hw.refresh_gpc_status();
    let cfg = cf::parse_tpc_edit_config_with_gpc_ring(
        Some(b"all-off"),
        None,
        Some(b"all-off"),
        None,
    )
    .unwrap();
    let report = run_tpc_edit(&mut hw, cfg);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.resolved_unlock[0], 0x3c);
    assert_eq!(report.status_after[0], 0x03);
    assert_eq!(report.pes_opt_before, 0x7);
    assert_eq!(report.pes_opt_after, 0x1);
    assert_eq!(report.pes_opt_cp_before, 0x7);
    assert_eq!(report.pes_opt_cp_after, 0x1);
    assert_eq!(report.pes_status_before[0], 0x7);
    assert_eq!(report.pes_status_after[0], 0x1);
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PES_DISABLE), Some(&0x1));
    assert_eq!(hw.mmio.get(&cf::FUSE_OPT_PES_DISABLE_CP), Some(&0x1));
    assert_eq!(hw.mmio.get(&cf::FUSE_STATUS_OPT_PES_GPC0), Some(&0x1));

    let tu102 = cf::tpc_die_layout(0x1620_0000).unwrap();
    let regs = cf::TpcPostFlrRegs {
        en_sw: 1,
        stat_gpc: report.stat_gpc_after,
        opt_gpc: report.gpc_disable_after,
        opt_gpc_cp: report.gpc_disable_cp_after,
        opt_gpc_def: report.gpc_defective_after,
        ctrl_gpc: report.gpc_ctrl_after,
        gr_topo: 0x0603_0006,
        ring_enum_gpc: 6,
        status_tpc: report.status_after,
        pes_opt: report.pes_opt_after,
        pes_opt_cp: report.pes_opt_cp_after,
        pes_ctrl: [0x1, 0, 0, 0, 0, 0, 0],
        pes_status: [0x1, 0, 0, 0, 0, 0, 0],
    };
    assert_eq!(cf::turing_post_flr_check(tu102, &report, &regs), Ok(()));
    let mut bad = regs;
    bad.pes_status[0] = 0x3;
    assert_eq!(
        cf::turing_post_flr_check(tu102, &report, &bad),
        Err("pes-status")
    );
}
