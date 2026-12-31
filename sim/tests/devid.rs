//! Host-side tests for the opt-in volatile PCI Device ID swap stage
//! (`loader/src/devid_core.rs`): config parser, auto/manual target
//! resolution, Row-0/1 re-sense + EN_SW_OVERRIDE shadow write, readback
//! verification, rollback and post-FLR verification.
//!
//! `loader` only builds for `x86_64-unknown-uefi` and has no test harness,
//! so this test includes the real pure module verbatim via `#[path]`.

#[path = "../../loader/src/devid_core.rs"]
mod devid_core;

use devid_core as dc;
use std::collections::BTreeMap;

const SENSE_SHADOW: u32 = 0x0002_1410;
const NONMASKED_SHADOW: u32 = 0x0002_1100;

struct FakeHardware {
    mmio: BTreeMap<u32, u32>,
    cfg: BTreeMap<u8, u32>,
    sense_polls: u32,
    sense_timeout: bool,
    sense_bad: bool,
    en_sw_ignore: bool,
    devid_write_reject_value: Option<u32>,
    stuck_shadow: Option<u32>,
    bad_xve_for: Option<u16>,
    bad_cfg_for: Option<u16>,
    xve_id_override: Option<u32>,
    wrote_wdata: bool,
    wrote_cmd_write: bool,
    debugctrl_sense_seen: bool,
    writes: Vec<(u32, u32)>,
    delays_us: Vec<u32>,
}

impl FakeHardware {
    fn new(die_id: u32, devid: u16) -> Self {
        let mut mmio = BTreeMap::new();
        mmio.insert(0, (die_id << 20) | 0x000a1);
        mmio.insert(dc::FUSE_DEBUGCTRL_PLM, 0xffff_ffff);
        mmio.insert(dc::FUSE_OPT_PLM, 0xffff_ffff);
        mmio.insert(dc::FUSE_CTRL, dc::FUSE_CTRL_STATE_IDLE);
        mmio.insert(dc::FUSE_WDATA, 0);
        mmio.insert(dc::FUSE_EN_SW_OVERRIDE, 0);
        mmio.insert(dc::FUSE_DEBUGCTRL, 0);

        // All 960 fuse shadows start zero except the explicit markers below.
        for index in 0..dc::FUSE_SHADOW_COUNT as u32 {
            mmio.insert(
                dc::FUSE_SHADOW_START + index * 4,
                0,
            );
        }
        mmio.insert(NONMASKED_SHADOW, 0x1234_5678);
        mmio.insert(SENSE_SHADOW, 1);
        mmio.insert(0x0002_1434, 1);
        mmio.insert(dc::FUSE_OPT_PCIE_DEVIDA, u32::from(devid));
        mmio.insert(dc::FUSE_OPT_PCIE_DEVIDB, u32::from(devid + 0x40));
        mmio.insert(dc::FUSE_OPT_DEVID_SW_OVR_DIS, 1);
        // FB_SIZE_MIB is PLM-locked on Turing in the field; return 0 here so
        // auto uses LOCAL_MEMORY_RANGE. Defaults match the CMP SKU capacity:
        // 40HX 8192 MiB (0x208), 30HX 6144 MiB (0x307), 50HX 10240 MiB (0x288).
        mmio.insert(dc::FB_SIZE_MIB, 0);
        let lmr = match die_id {
            dc::DIE_TU116 => 0x307,
            dc::DIE_TU102 => 0x288,
            _ => 0x208,
        };
        mmio.insert(dc::LOCAL_MEMORY_RANGE, lmr);
        // Per-GPC TPC status defaults:
        // - TU106 3x6, TU102 6x6: status 0 = all 6 TPC active (36/72 SMs);
        // - TU116 3x4: full GPC reads 0x30 (high bits [5:4] hardwired 1, the
        //   low 4-bit mask is all zero) = 12 TPC / 24 SMs.
        for gpc in 0..6u32 {
            let status = if die_id == dc::DIE_TU116 && gpc < 3 {
                0x30
            } else if die_id == dc::DIE_TU116 {
                0x3f
            } else {
                0
            };
            mmio.insert(dc::FUSE_STATUS_OPT_TPC_GPC0 + gpc * 4, status);
        }

        let mut cfg = BTreeMap::new();
        cfg.insert(0x00, (u32::from(devid) << 16) | u32::from(dc::NVIDIA_VENDOR));
        cfg.insert(0x08, 0x0302_00a1);
        cfg.insert(0x0c, 0);

        let xve_id = (u32::from(devid) << 16) | u32::from(dc::NVIDIA_VENDOR);
        mmio.insert(dc::XVE_ID, xve_id);
        mmio.insert(dc::XVE_REV_ID, 0x0302_00a1);

        Self {
            mmio,
            cfg,
            sense_polls: 0,
            sense_timeout: false,
            sense_bad: false,
            en_sw_ignore: false,
            devid_write_reject_value: None,
            stuck_shadow: None,
            bad_xve_for: None,
            bad_cfg_for: None,
            xve_id_override: None,
            wrote_wdata: false,
            wrote_cmd_write: false,
            debugctrl_sense_seen: false,
            writes: Vec::new(),
            delays_us: Vec::new(),
        }
    }

    fn effective_id(&self) -> u16 {
        *self
            .mmio
            .get(&dc::FUSE_OPT_PCIE_DEVIDA)
            .unwrap_or(&0) as u16
    }

    fn update_identity_mirror(&mut self) {
        let a = self.effective_id();
        let normal = (u32::from(a) << 16) | u32::from(dc::NVIDIA_VENDOR);
        let xve = if let Some(v) = self.xve_id_override {
            v
        } else if self.bad_xve_for == Some(a) {
            (u32::from(a) << 16) | 0x0bad
        } else {
            normal
        };
        let cfg = if self.bad_cfg_for == Some(a) {
            (u32::from(a) << 16) | 0x0bad
        } else {
            normal
        };
        self.mmio.insert(dc::XVE_ID, xve);
        self.cfg.insert(0x00, cfg);
    }

    fn read32(&mut self, offset: u32) -> u32 {
        if offset == dc::FUSE_CTRL && self.sense_polls > 0 {
            if self.sense_bad {
                return 0xbadf_5040;
            }
            self.sense_polls -= 1;
            if self.sense_polls == 0 {
                self.mmio.insert(dc::FUSE_CTRL, dc::FUSE_CTRL_STATE_IDLE);
            }
        }
        *self.mmio.get(&offset).unwrap_or(&0)
    }

    fn write32(&mut self, offset: u32, value: u32) {
        self.writes.push((offset, value));
        if offset == dc::FUSE_WDATA {
            self.wrote_wdata = true;
        }
        if offset == dc::FUSE_CTRL
            && (value & dc::FUSE_CTRL_CMD_MASK) == 2
        {
            self.wrote_cmd_write = true;
        }
        if offset == dc::FUSE_CTRL && value == dc::FUSE_CTRL_CMD_SENSE_CTRL {
            let dbg = *self.mmio.get(&dc::FUSE_DEBUGCTRL).unwrap_or(&0);
            if dbg & dc::FUSE_DEBUGCTRL_SENSE_ZERO != 0 {
                self.debugctrl_sense_seen = true;
                // Row-0/1 zeroing mutates non-DEVID shadows only.
                self.mmio.insert(SENSE_SHADOW, 0);
                self.mmio.insert(0x0002_1434, 0);
            }
            self.sense_polls = if self.sense_timeout { 6000 } else { 8 };
            self.mmio.insert(dc::FUSE_CTRL, 0x0001_0003);
            return;
        }
        if offset == dc::FUSE_EN_SW_OVERRIDE && self.en_sw_ignore {
            return;
        }
        if self.devid_write_reject_value == Some(value)
            && matches!(
                offset,
                dc::FUSE_OPT_PCIE_DEVIDA
                    | dc::FUSE_OPT_PCIE_DEVIDB
                    | dc::FUSE_OPT_DEVID_SW_OVR_DIS
            )
        {
            return;
        }
        if self.stuck_shadow == Some(offset) {
            return;
        }
        self.mmio.insert(offset, value);
        if offset == dc::FUSE_OPT_PCIE_DEVIDA {
            self.update_identity_mirror();
        }
    }
}

impl dc::Io for FakeHardware {
    fn read32(&mut self, offset: u32) -> u32 {
        FakeHardware::read32(self, offset)
    }

    fn write32(&mut self, offset: u32, value: u32) {
        FakeHardware::write32(self, offset, value)
    }

    fn config_read(&mut self, offset: u8) -> u32 {
        *self.cfg.get(&offset).unwrap_or(&u32::MAX)
    }

    fn delay_us(&mut self, microseconds: u32) {
        self.delays_us.push(microseconds);
    }
}

fn run_hw(hw: &mut FakeHardware, config: dc::Config) -> (dc::Report, [u32; dc::FUSE_SHADOW_COUNT]) {
    let mut shadows = [0u32; dc::FUSE_SHADOW_COUNT];
    let report = dc::run(hw, &mut shadows, config);
    (report, shadows)
}

fn assert_no_otp_or_gate_writes(hw: &FakeHardware) {
    assert!(!hw.wrote_wdata, "FUSE_WDATA must never be written");
    assert!(!hw.wrote_cmd_write, "CMD_WRITE must never be issued");
    for gate in [dc::FUSE_DEBUGCTRL_PLM, dc::FUSE_OPT_PLM] {
        assert!(
            !hw.writes.iter().any(|&(off, _)| off == gate),
            "PLM gate {gate:#x} must never be written"
        );
    }
}

// ---- parser ---------------------------------------------------------------

#[test]
fn parse_config_accepts_auto_single_and_pair() {
    assert_eq!(dc::parse_config(b""), Ok(dc::Config::Auto));
    assert_eq!(dc::parse_config(b"  \r\n\n"), Ok(dc::Config::Auto));
    assert_eq!(dc::parse_config(b"auto\n"), Ok(dc::Config::Auto));
    assert_eq!(dc::parse_config(b"AUTO\r\n"), Ok(dc::Config::Auto));
    assert_eq!(
        dc::parse_config(b"# comment\n\n  auto  \n"),
        Ok(dc::Config::Auto)
    );
    assert_eq!(
        dc::parse_config(b"\xef\xbb\xbf0x1f07\n"),
        Ok(dc::Config::Explicit { a: 0x1f07, b: 0x1f47 })
    );
    assert_eq!(
        dc::parse_config(b"0x1F07 / 0x1F46"),
        Ok(dc::Config::Explicit { a: 0x1f07, b: 0x1f46 })
    );
    assert_eq!(
        dc::parse_config(b"0x21c4"),
        Ok(dc::Config::Explicit { a: 0x21c4, b: 0x2204 })
    );
    assert_eq!(
        dc::parse_config(b"8184"),
        Ok(dc::Config::Explicit { a: 8184, b: 8248 })
    );
}

#[test]
fn parse_config_refuses_malformed_and_overflow() {
    for bad in [
        b"0x0".as_slice(),
        b"0xffff",
        b"0x1f07/",
        b"/0x1f47",
        b"0x1f07/0x1f47/0x1f48",
        b"0x1f07 extra",
        b"0x10000",
        b"0xgg",
        b"auto\nauto\n",
        b"0xffe0",
    ] {
        assert!(
            dc::parse_config(bad).is_err(),
            "expected refusal for {:?}",
            String::from_utf8_lossy(bad)
        );
    }
    assert_eq!(dc::parse_config(b"auto\n0x1f07\n"), Err(dc::ConfigError::InvalidSyntax));
    assert_eq!(
        dc::parse_config(b"0xffe0"),
        Err(dc::ConfigError::PairOverflow)
    );
}

// ---- success paths --------------------------------------------------------

#[test]
fn auto_cmp40hx_36sm_selects_rtx2070_and_verifies_readback() {
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    let (report, shadows) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.die_id, 0x166);
    assert_eq!(report.orig_devid, 0x1f0b);
    assert_eq!(report.active_sms, 36);
    assert_eq!(report.vram_mib, 8192);
    assert_eq!((report.target_a, report.target_b), (0x1f07, 0x1f47));
    assert_eq!(report.en_sw, 1);
    assert_eq!(report.ovr_dis_after, 0);
    assert_eq!(report.devid_a_after, 0x1f07);
    assert_eq!(report.devid_b_after, 0x1f47);
    assert_eq!(report.xve_id, 0x1f07_10de);
    assert_eq!(report.xve_rev_id, 0x0302_00a1);
    assert_eq!(report.cfg_id, 0x1f07_10de);
    assert_eq!(report.rollback_ok, None);
    assert_eq!(report.shadows_restored, 2);
    assert_eq!(report.shadow_restore_failed, 0);

    assert!(hw.debugctrl_sense_seen);
    assert_eq!(*hw.mmio.get(&SENSE_SHADOW).unwrap(), 1);
    assert_eq!(*hw.mmio.get(&0x0002_1434).unwrap(), 1);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_DEVID_SW_OVR_DIS).unwrap(), 0);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x1f07);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x1f47);
    assert_eq!(*hw.mmio.get(&dc::FUSE_EN_SW_OVERRIDE).unwrap(), 1);
    assert_eq!(*hw.mmio.get(&dc::FUSE_DEBUGCTRL).unwrap(), 0);
    assert_eq!(*hw.cfg.get(&0x00).unwrap(), 0x1f07_10de);
    assert_eq!(*hw.cfg.get(&0x08).unwrap(), 0x0302_00a1);

    // Write order: OVR_DIS=0 -> DEVIDA -> DEVIDB, with readback between.
    let pos = |off: u32, val: u32| {
        hw.writes
            .iter()
            .position(|&(o, v)| o == off && v == val)
            .unwrap_or_else(|| panic!("missing write {off:#x}={val:#x}"))
    };
    assert!(pos(dc::FUSE_OPT_DEVID_SW_OVR_DIS, 0) < pos(dc::FUSE_OPT_PCIE_DEVIDA, 0x1f07));
    assert!(pos(dc::FUSE_OPT_PCIE_DEVIDA, 0x1f07) < pos(dc::FUSE_OPT_PCIE_DEVIDB, 0x1f47));
    assert!(hw.delays_us.contains(&50));
    assert_eq!(shadows[0], 0x1234_5678);
    assert_no_otp_or_gate_writes(&hw);
    assert!(!hw.writes.iter().any(|&(_, v)| v == u32::MAX));
}

#[test]
fn auto_cmp40hx_34sm_selects_rtx2060super() {
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.mmio.insert(dc::FUSE_STATUS_OPT_TPC_GPC0, 1);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.active_sms, 34);
    assert_eq!((report.target_a, report.target_b), (0x1f06, 0x1f46));
    assert_eq!(report.xve_id, 0x1f06_10de);
    assert_eq!(report.cfg_id, 0x1f06_10de);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x1f06);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x1f46);
}

#[test]
fn auto_cmp30hx_22sm_selects_gtx1660super() {
    // GPC0 one TPC off (0x31), GPC1/2 full (0x30): 11 TPC = 22 SM.
    let mut hw = FakeHardware::new(dc::DIE_TU116, dc::CMP30_DEVICE_ID);
    hw.mmio.insert(dc::FUSE_STATUS_OPT_TPC_GPC0, 0x31);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.die_id, dc::DIE_TU116);
    assert_eq!(report.orig_devid, dc::CMP30_DEVICE_ID);
    assert_eq!(report.active_sms, 22);
    assert_eq!(report.vram_mib, dc::CMP30_VRAM_MIB);
    assert_eq!((report.target_a, report.target_b), (0x21c4, 0x2204));
    assert_eq!(report.xve_id, 0x21c4_10de);
    assert_eq!(report.cfg_id, 0x21c4_10de);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x21c4);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x2204);
    assert_no_otp_or_gate_writes(&hw);
}

#[test]
fn auto_cmp30hx_24sm_selects_gtx1660ti() {
    let mut hw = FakeHardware::new(dc::DIE_TU116, dc::CMP30_DEVICE_ID);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.active_sms, 24);
    assert_eq!(report.vram_mib, dc::CMP30_VRAM_MIB);
    assert_eq!((report.target_a, report.target_b), (0x2182, 0x21c2));
    assert_eq!(report.xve_id, 0x2182_10de);
    assert_eq!(report.cfg_id, 0x2182_10de);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x2182);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x21c2);
    assert_no_otp_or_gate_writes(&hw);
}

#[test]
fn auto_cmp30hx_wrong_or_unreadable_vram_refuses_without_devid_writes() {
    // 4 GiB does not match the CMP 30HX 6 GiB SKU.
    let mut hw = FakeHardware::new(dc::DIE_TU116, dc::CMP30_DEVICE_ID);
    hw.mmio.insert(dc::LOCAL_MEMORY_RANGE, 0x207); // 4096 MiB
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::AutoUnsupported));
    assert_eq!(report.vram_mib, 4096);
    assert_eq!(report.rollback_ok, None);
    assert!(!hw.writes.iter().any(|&(off, _)| dc::is_devid_shadow(off)));
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x2189);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x21c9);
    assert_eq!(*hw.mmio.get(&dc::FUSE_EN_SW_OVERRIDE).unwrap(), 0);
    assert_eq!(*hw.cfg.get(&0x00).unwrap(), 0x2189_10de);
    assert_no_otp_or_gate_writes(&hw);

    // Both VRAM sources unreadable: explicit error, no DEVID write.
    let mut hw = FakeHardware::new(dc::DIE_TU116, dc::CMP30_DEVICE_ID);
    hw.mmio.insert(dc::LOCAL_MEMORY_RANGE, 0xbadf_5040);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::AutoVramUnreadable));
    assert_eq!(report.vram_mib, 0);
    assert!(!hw.writes.iter().any(|&(off, _)| dc::is_devid_shadow(off)));
    assert_eq!(*hw.mmio.get(&dc::FUSE_EN_SW_OVERRIDE).unwrap(), 0);
    assert_no_otp_or_gate_writes(&hw);
}

#[test]
fn auto_cmp50hx_70sm_and_72sm_select_rtx2080ti() {
    // GPC0 one TPC off -> 35 TPC = 70 SM.
    let mut hw = FakeHardware::new(dc::DIE_TU102, dc::CMP50_DEVICE_ID);
    hw.mmio.insert(dc::FUSE_STATUS_OPT_TPC_GPC0, 0x01);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.die_id, dc::DIE_TU102);
    assert_eq!(report.orig_devid, dc::CMP50_DEVICE_ID);
    assert_eq!(report.active_sms, 70);
    assert_eq!(report.vram_mib, dc::CMP50_VRAM_MIB);
    assert_eq!((report.target_a, report.target_b), (0x1e07, 0x1e47));
    assert_eq!(report.xve_id, 0x1e07_10de);
    assert_eq!(report.cfg_id, 0x1e07_10de);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x1e07);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x1e47);
    assert_no_otp_or_gate_writes(&hw);

    // Full 36 TPC = 72 SM maps to the same consumer TU102 target.
    let mut hw = FakeHardware::new(dc::DIE_TU102, dc::CMP50_DEVICE_ID);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.active_sms, 72);
    assert_eq!(report.vram_mib, dc::CMP50_VRAM_MIB);
    assert_eq!((report.target_a, report.target_b), (0x1e07, 0x1e47));
    assert_no_otp_or_gate_writes(&hw);
}

#[test]
fn auto_cmp50hx_stock_56sm_and_wrong_vram_refuse_without_devid_writes() {
    // D#493 stock shape: 28/36 TPC = 56 SM (GPC3 whole off + two TPC cuts).
    let mut hw = FakeHardware::new(dc::DIE_TU102, dc::CMP50_DEVICE_ID);
    for gpc in 0..6u32 {
        let status = match gpc {
            0 | 1 => 0x01, // one TPC off each -> 5 TPC
            3 => 0x3f,     // whole GPC off -> 0 TPC
            _ => 0x00,     // full 6 TPC (GPC2/4/5)
        };
        hw.mmio
            .insert(dc::FUSE_STATUS_OPT_TPC_GPC0 + gpc * 4, status);
    }
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::AutoUnsupported));
    assert_eq!(report.active_sms, 56);
    assert_eq!(report.vram_mib, dc::CMP50_VRAM_MIB);
    assert!(!hw.writes.iter().any(|&(off, _)| dc::is_devid_shadow(off)));
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x1e09);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x1e49);
    assert_eq!(*hw.mmio.get(&dc::FUSE_EN_SW_OVERRIDE).unwrap(), 0);
    assert_eq!(*hw.cfg.get(&0x00).unwrap(), 0x1e09_10de);
    assert_no_otp_or_gate_writes(&hw);

    // 70 SM but 11 GiB VRAM is not the CMP 50HX 10 GiB SKU.
    let mut hw = FakeHardware::new(dc::DIE_TU102, dc::CMP50_DEVICE_ID);
    hw.mmio.insert(dc::FUSE_STATUS_OPT_TPC_GPC0, 0x01);
    hw.mmio.insert(dc::LOCAL_MEMORY_RANGE, 0x2c8); // 11264 MiB
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::AutoUnsupported));
    assert_eq!(report.vram_mib, 11264);
    assert!(!hw.writes.iter().any(|&(off, _)| dc::is_devid_shadow(off)));
    assert_eq!(*hw.mmio.get(&dc::FUSE_EN_SW_OVERRIDE).unwrap(), 0);
    assert_no_otp_or_gate_writes(&hw);
}

#[test]
fn auto_cmp_ids_on_wrong_die_refuse_with_zero_writes() {
    for (die, devid) in [
        (dc::DIE_TU106, dc::CMP30_DEVICE_ID),
        (dc::DIE_TU116, dc::CMP50_DEVICE_ID),
        (dc::DIE_TU102, dc::CMP40_DEVICE_ID),
    ] {
        let mut hw = FakeHardware::new(die, devid);
        let (report, _) = run_hw(&mut hw, dc::Config::Auto);
        assert_eq!(report.result, Err(dc::Error::AutoUnsupported), "die {die:#x}");
        assert!(hw.writes.is_empty());
    }
}

#[test]
fn explicit_targets_work_on_tu11x_and_20series_normal_cards() {
    // TU116 / CMP 30HX explicit research target.
    let mut hw = FakeHardware::new(0x168, 0x2189);
    let (report, _) = run_hw(
        &mut hw,
        dc::Config::Explicit { a: 0x21c4, b: 0x2204 },
    );
    assert_eq!(report.result, Ok(()));
    assert_eq!((report.target_a, report.target_b), (0x21c4, 0x2204));
    assert_eq!(report.active_sms, 0, "explicit config skips the TU106 status read");
    assert_eq!(report.xve_id, 0x21c4_10de);
    assert_eq!(report.cfg_id, 0x21c4_10de);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x2204);
    assert_eq!(*hw.cfg.get(&0x00).unwrap(), 0x21c4_10de);
    assert_no_otp_or_gate_writes(&hw);

    // TU117 / GTX 1650-class explicit target (B = A + 0x40 implied form).
    let mut hw = FakeHardware::new(0x167, 0x1f83);
    let (report, _) = run_hw(
        &mut hw,
        dc::Config::Explicit { a: 0x1f88, b: 0x1fc8 },
    );
    assert_eq!(report.result, Ok(()));
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x1f88);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x1fc8);
    assert_no_otp_or_gate_writes(&hw);

    // Normal TU106 20-series card (1f07) explicit target.
    let mut hw = FakeHardware::new(0x166, 0x1f07);
    let (report, _) = run_hw(
        &mut hw,
        dc::Config::Explicit { a: 0x1f06, b: 0x1f46 },
    );
    assert_eq!(report.result, Ok(()));
    assert_eq!(report.orig_devid, 0x1f07);
    assert_eq!(report.xve_id, 0x1f06_10de);
    assert_eq!(*hw.cfg.get(&0x00).unwrap(), 0x1f06_10de);
    assert_no_otp_or_gate_writes(&hw);
}

#[test]
fn explicit_target_is_accepted_on_tu102_and_tu104_too() {
    for (die, devid) in [(0x162u32, 0x1e09u16), (0x164, 0x1e84)] {
        let mut hw = FakeHardware::new(die, devid);
        let (report, _) = run_hw(
            &mut hw,
            dc::Config::Explicit { a: 0x1e04, b: 0x1e44 },
        );
        assert_eq!(report.result, Ok(()), "die {die:#x}");
        assert_eq!(report.xve_id, 0x1e04_10de);
        assert_no_otp_or_gate_writes(&hw);
    }
}

// ---- refusals / preflight -------------------------------------------------

#[test]
fn unsupported_die_and_auto_on_wrong_card_refuse_with_zero_writes() {
    // Ada AD107 die: refuse before any write.
    let mut hw = FakeHardware::new(0x197, 0x28e0);
    let (report, _) = run_hw(
        &mut hw,
        dc::Config::Explicit { a: 0x1f07, b: 0x1f47 },
    );
    assert_eq!(report.result, Err(dc::Error::UnsupportedDie));
    assert!(hw.writes.is_empty());

    // Auto on a retail 20-series card: refuse before sense/snapshot writes.
    let mut hw = FakeHardware::new(0x166, 0x1f07);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::AutoUnsupported));
    assert!(hw.writes.is_empty());

    // Auto on 1f0b with a non-TU106 die: refused before writes.
    let mut hw = FakeHardware::new(0x168, dc::CMP40_DEVICE_ID);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::AutoUnsupported));
    assert!(hw.writes.is_empty());

    // Bad PMC_BOOT_0.
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.mmio.insert(0, 0xbadf_5040);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::UnsupportedDie));
    assert!(hw.writes.is_empty());
}

#[test]
fn preflight_refuses_closed_gates_bad_ctrl_nonzero_wdata_and_bad_ids() {
    // Closed DEBUGCTRL_PLM.
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.mmio.insert(dc::FUSE_DEBUGCTRL_PLM, 0xffff_ff8f);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::Preflight));
    assert!(hw.writes.is_empty());

    // Closed FUSE_OPT_PLM.
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.mmio.insert(dc::FUSE_OPT_PLM, 0xffff_ff8f);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::Preflight));
    assert!(hw.writes.is_empty());

    // Non-IDLE / pending-command FUSE_CTRL.
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.mmio.insert(dc::FUSE_CTRL, 0x0001_0003);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::Preflight));
    assert!(hw.writes.is_empty());

    // Poisoned DEBUGCTRL.
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.mmio.insert(dc::FUSE_DEBUGCTRL, 0xbadf_5040);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::Preflight));
    assert!(hw.writes.is_empty());

    // Non-zero FUSE_WDATA refuses before sense.
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.mmio.insert(dc::FUSE_WDATA, 1);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::WdataNonZero));
    assert!(hw.writes.is_empty());
    assert!(!hw.debugctrl_sense_seen);

    // Non-NVIDIA config vendor.
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.cfg.insert(0x00, 0x1234_8086);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::Preflight));
    assert!(hw.writes.is_empty());

    // Unreadable identity config.
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.cfg.remove(&0x00);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::Preflight));
    assert!(hw.writes.is_empty());

    // Poisoned DEVID shadow (rollback would be impossible).
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.mmio.insert(dc::FUSE_OPT_PCIE_DEVIDA, 0xbadf_5040);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::Preflight));
    assert!(hw.writes.is_empty());
}

#[test]
fn sense_failures_leave_devid_untouched() {
    for (timeout, expected) in [(false, dc::Error::SenseFailed), (true, dc::Error::SenseTimeout)]
    {
        let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
        if timeout {
            hw.sense_timeout = true;
        } else {
            hw.sense_bad = true;
        }
        let (report, _) = run_hw(&mut hw, dc::Config::Auto);
        assert_eq!(report.result, Err(expected));
        assert_eq!(report.rollback_ok, None);
        assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x1f0b);
        assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x1f4b);
        assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_DEVID_SW_OVR_DIS).unwrap(), 1);
        assert_eq!(*hw.mmio.get(&dc::FUSE_EN_SW_OVERRIDE).unwrap(), 0);
        assert_eq!(*hw.cfg.get(&0x00).unwrap(), 0x1f0b_10de);
        assert!(!hw.writes.iter().any(|&(off, _)| dc::is_devid_shadow(off)));
        assert_no_otp_or_gate_writes(&hw);
    }
}

#[test]
fn en_sw_reject_and_shadow_restore_failure_error_without_devid_writes() {
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.en_sw_ignore = true;
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::ShadowVerify));
    assert_eq!(report.rollback_ok, None);
    assert!(!hw.writes.iter().any(|&(off, _)| dc::is_devid_shadow(off)));
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x1f0b);

    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.stuck_shadow = Some(SENSE_SHADOW);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::ShadowRestore));
    assert_eq!(report.rollback_ok, None);
    assert!(!hw.writes.iter().any(|&(off, _)| dc::is_devid_shadow(off)));
    assert_eq!(*hw.mmio.get(&dc::FUSE_EN_SW_OVERRIDE).unwrap(), 0);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x1f0b);
}

// ---- write/verify failures + rollback ------------------------------------

#[test]
fn devid_write_reject_rolls_back_shadows_and_en_sw() {
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.devid_write_reject_value = Some(0x1f07);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::DevidWrite));
    assert_eq!(report.rollback_ok, Some(true));
    assert_eq!(report.en_sw_error_restored, Some(true));
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x1f0b);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x1f4b);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_DEVID_SW_OVR_DIS).unwrap(), 1);
    assert_eq!(*hw.mmio.get(&dc::FUSE_EN_SW_OVERRIDE).unwrap(), 0);
    assert_eq!(*hw.mmio.get(&SENSE_SHADOW).unwrap(), 1);
    assert_eq!(*hw.cfg.get(&0x00).unwrap(), 0x1f0b_10de);
    assert_eq!(*hw.mmio.get(&dc::XVE_ID).unwrap(), 0x1f0b_10de);
    assert_no_otp_or_gate_writes(&hw);
}

#[test]
fn xve_id_mismatch_fails_and_rolls_back_when_mirror_recovers() {
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.bad_xve_for = Some(0x1f07);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::DevidVerify));
    assert_eq!(report.rollback_ok, Some(true));
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x1f0b);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x1f4b);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_DEVID_SW_OVR_DIS).unwrap(), 1);
    assert_eq!(*hw.mmio.get(&dc::XVE_ID).unwrap(), 0x1f0b_10de);
    assert_eq!(*hw.cfg.get(&0x00).unwrap(), 0x1f0b_10de);
    assert_no_otp_or_gate_writes(&hw);
}

#[test]
fn config_id_mismatch_fails_and_rolls_back_when_mirror_recovers() {
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.bad_cfg_for = Some(0x1f07);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::DevidVerify));
    assert_eq!(report.rollback_ok, Some(true));
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x1f0b);
    assert_eq!(*hw.cfg.get(&0x00).unwrap(), 0x1f0b_10de);
}

#[test]
fn persistent_mirror_mismatch_reports_rollback_failed() {
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.xve_id_override = Some(0xdead_10de);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::RollbackFailed));
    assert_eq!(report.rollback_ok, Some(false));
    // Shadow values still restored even though the forced hardware mirror
    // made the rollback verification fail.
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x1f0b);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x1f4b);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_DEVID_SW_OVR_DIS).unwrap(), 1);
    assert_eq!(*hw.mmio.get(&dc::FUSE_EN_SW_OVERRIDE).unwrap(), 0);
    assert_eq!(report.en_sw_error_restored, Some(true));
}

#[test]
fn preexisting_en_sw_one_is_preserved_on_failure() {
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    hw.mmio.insert(dc::FUSE_EN_SW_OVERRIDE, 1);
    hw.sense_bad = true;
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Err(dc::Error::SenseFailed));
    assert_eq!(report.en_sw_error_restored, Some(true));
    assert_eq!(*hw.mmio.get(&dc::FUSE_EN_SW_OVERRIDE).unwrap(), 1);
}

// ---- post-FLR verify + restore_pre ---------------------------------------

#[test]
fn post_flr_verify_matches_and_detects_each_mismatch_without_writes() {
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Ok(()));
    let applied = report.applied().expect("applied");
    let writes_before = hw.writes.len();
    let post = dc::post_flr_verify(&mut hw, applied.target);
    assert_eq!(post.result, Ok(()));
    assert_eq!(post.xve_id, 0x1f07_10de);
    assert_eq!(post.cfg_id, 0x1f07_10de);
    assert_eq!(hw.writes.len(), writes_before, "post-FLR check is read-only");

    // EN_SW lost.
    let mut hw2 = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    let (r2, _) = run_hw(&mut hw2, dc::Config::Auto);
    let applied2 = r2.applied().unwrap();
    hw2.mmio.insert(dc::FUSE_EN_SW_OVERRIDE, 0);
    assert_eq!(
        dc::post_flr_verify(&mut hw2, applied2.target).result,
        Err(dc::Error::PostFlrVerify)
    );

    // Shadow target lost.
    let mut hw3 = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    let (r3, _) = run_hw(&mut hw3, dc::Config::Auto);
    let applied3 = r3.applied().unwrap();
    hw3.mmio.insert(dc::FUSE_OPT_PCIE_DEVIDB, 0x1f4b);
    assert_eq!(
        dc::post_flr_verify(&mut hw3, applied3.target).result,
        Err(dc::Error::PostFlrVerify)
    );

    // Config mirror mismatch after reset.
    let mut hw4 = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    let (r4, _) = run_hw(&mut hw4, dc::Config::Auto);
    let applied4 = r4.applied().unwrap();
    hw4.cfg.insert(0x00, 0x1f0b_10de);
    assert_eq!(
        dc::post_flr_verify(&mut hw4, applied4.target).result,
        Err(dc::Error::PostFlrVerify)
    );
}

#[test]
fn restore_pre_restores_shadows_and_hardware_mirror() {
    let mut hw = FakeHardware::new(0x166, dc::CMP40_DEVICE_ID);
    let (report, _) = run_hw(&mut hw, dc::Config::Auto);
    assert_eq!(report.result, Ok(()));
    let applied = report.applied().unwrap();
    assert!(dc::restore_pre(
        &mut hw,
        applied.pre_ovr_dis,
        applied.pre_devid_a,
        applied.pre_devid_b
    ));
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_DEVID_SW_OVR_DIS).unwrap(), 1);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDA).unwrap(), 0x1f0b);
    assert_eq!(*hw.mmio.get(&dc::FUSE_OPT_PCIE_DEVIDB).unwrap(), 0x1f4b);
    assert_eq!(*hw.mmio.get(&dc::XVE_ID).unwrap(), 0x1f0b_10de);
    assert_eq!(*hw.cfg.get(&0x00).unwrap(), 0x1f0b_10de);
    assert_no_otp_or_gate_writes(&hw);
}

#[test]
fn supported_die_and_shadow_helpers_cover_all_turing_dies() {
    for die in [0x162u32, 0x164, 0x166, 0x168, 0x167] {
        assert!(dc::supported_die(die));
    }
    for die in [0x197u32, 0xb72, 0xb76, 0x000] {
        assert!(!dc::supported_die(die));
    }
    assert!(dc::is_devid_shadow(dc::FUSE_OPT_PCIE_DEVIDA));
    assert!(dc::is_devid_shadow(dc::FUSE_OPT_PCIE_DEVIDB));
    assert!(dc::is_devid_shadow(dc::FUSE_OPT_DEVID_SW_OVR_DIS));
    assert!(!dc::is_devid_shadow(0x0002_1250));
    assert!(dc::gate_open(0xffff_ffff));
    assert!(!dc::gate_open(0xffff_ff8f));
    assert!(!dc::gate_open(0xbadf_5040));

    assert_eq!(dc::topology(dc::DIE_TU102), Some((6, 6)));
    assert_eq!(dc::topology(dc::DIE_TU104), Some((6, 4)));
    assert_eq!(dc::topology(dc::DIE_TU106), Some((3, 6)));
    assert_eq!(dc::topology(dc::DIE_TU116), Some((3, 4)));
    assert_eq!(dc::topology(dc::DIE_TU117), Some((2, 4)));
    assert_eq!(dc::topology(0x197), None);

    assert!(dc::auto_candidate(dc::CMP30_DEVICE_ID, dc::DIE_TU116));
    assert!(dc::auto_candidate(dc::CMP40_DEVICE_ID, dc::DIE_TU106));
    assert!(dc::auto_candidate(dc::CMP50_DEVICE_ID, dc::DIE_TU102));
    assert!(!dc::auto_candidate(dc::CMP50_DEVICE_ID, dc::DIE_TU116));
    assert!(dc::auto_devid_supported(dc::CMP30_DEVICE_ID));
    assert!(dc::auto_devid_supported(dc::CMP40_DEVICE_ID));
    assert!(dc::auto_devid_supported(dc::CMP50_DEVICE_ID));
    assert!(!dc::auto_devid_supported(0x1f07));
}
