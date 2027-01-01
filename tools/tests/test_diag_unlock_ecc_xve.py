# SPDX-License-Identifier: GPL-2.0-only
"""GA102/Ampere/Ada FEAT ECC 解码、受控覆写与 XVE_C_PLM 冷复位单元测试(全离线)。"""

import contextlib
import importlib.util
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock_ecc_xve", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class FakeGa102Bar:
    """模拟 GA102 0x8238xx 寄存器写掩码与 READOUT_0/2 硬件回读行为。"""

    def __init__(self, boot0=0xB720_00A1, plm0=0xFFFF_FFFF, ovr_dis=0, xve_plm=0xFFFF_FFFF):
        self.writes = []
        self.regs = {
            0x0000_0000: boot0,
            0x0082_0228: 0,
            0x0082_03F0: ovr_dis,
            0x0082_3800: plm0,
            0x0082_3804: 0xFFFF_FFFF,
            0x0082_3808: 0x0390_0888,
            0x0082_380C: 0x0088_8888,
            0x0082_3810: 0x002A_AAAA,
            0x0082_3814: 0x0000_0300,
            0x0082_3824: 0x0000_0001,
            0x0082_3828: 0x0000_0000,
            0x0082_382C: 0x0000_0008,
            0x0082_3830: 0x0000_0003,
            0x0082_3834: 0x0000_0000,
            0x0082_3838: 0x0000_0000,
            0x009A_020C: 0x0000_0800,
            0x0010_0B18: 0x002E_FFFF,
            0x0010_0B24: 0x002E_FFFF,
            0x0010_0CE0: 0x0000_0308,
            0x0011_8234: 0x0000_03FF,
            0x0011_0100: 0x0000_0010,
            0x0014_04F0: 0x0000_0000,
            0x0014_04F4: 0x0000_0000,
            0x0014_04F8: 0x0000_0000,
            0x0014_0588: 0x006F_0000,
            0x0008_80B4: 0x0114_0009,
            0x0008_80C8: 0x0005_0011,
            0x0008_841C: 0x20B6_0500,
            0x0008_8700: 0x0000_0FFE,
            0x0008_871C: 0x00D0_0011,
            0x0008_8724: 0x0000_0028,
            0x0008_8BB0: 0xC1C1_0015,
            0x0008_8BBC: 0x0007_FC00,
            0x0008_8BC0: 0x0000_0E01,
            0x0008_8BD8: 0x0010_0010,
            0x0008_8DCC: 0x8000_0008,
            0x0008_8ED0: 0xFFFF_FFCF,
            0x0008_8FE8: 0xFFFF_FFCF,
            0x0008_8FEC: 0xFFFF_FFCF,
            0x0008_8FF8: xve_plm,
        }
        self.drop_ecc_writes = False

    def _recompute_readouts(self):
        ecc0 = self.regs[0x0082_380C]
        ecc1 = self.regs[0x0082_3810]
        ecc2 = self.regs[0x0082_382C]
        r0 = 0x0000_0300
        # GA102 实测映射: 0x82380c 6x [b3=OVR, b0=EN] -> R0[17:12]
        for idx in range(6):
            nib = (ecc0 >> (idx * 4)) & 0xF
            if (nib & 0x8) and (nib & 0x1):
                r0 |= 1 << (12 + idx)
        # GA102 实测映射: 0x823810 10 对 -> R0[18,19,23..27,29..31]
        ecc1_to_r0 = (
            (0, 18), (2, 19), (4, 23), (6, 24), (8, 25),
            (10, 26), (12, 27), (16, 29), (18, 30), (20, 31),
        )
        for src, dst in ecc1_to_r0:
            pair = (ecc1 >> src) & 0x3
            if pair == 0x3:
                r0 |= 1 << dst
        r2 = 0
        if ((ecc1 >> 22) & 0x3) == 0x3:
            r2 |= 1 << 3
        if (ecc2 & 0x3) == 0x3:
            r2 |= 1 << 1
        if ((ecc2 >> 2) & 0x3) == 0x3:
            r2 |= 1 << 2
        self.regs[0x0082_3814] = r0
        self.regs[0x0082_3828] = r2

    def rd(self, off):
        return self.regs.get(off, 0)

    def wr(self, off, val):
        self.writes.append((off, val))
        if self.drop_ecc_writes and off in (0x0082_380C, 0x0082_3810, 0x0082_382C):
            return
        self.regs[off] = val & 0xFFFF_FFFF
        if off in (0x0082_380C, 0x0082_3810, 0x0082_382C):
            self._recompute_readouts()


class EccAndXveTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_decode_feat_ecc_stock_sram_full(self):
        mod = self.mod
        st = mod.decode_feat_ecc(0x0000_0300, 0x0000_0000, 0x0)
        self.assertFalse(st["dram"])
        self.assertEqual(st["sram_bits"], 0)
        self.assertEqual(st["ecc0_units"], [])
        self.assertEqual(st["r34_val"], 0)

        sr = mod.decode_feat_ecc(0xEF8E_F300, 0x0000_000E, 0x7)
        self.assertFalse(sr["dram"])
        self.assertEqual(sr["sram_bits"], 18)
        self.assertEqual(
            sr["ecc0_units"],
            ["SM_LRF", "SM_L1_DATA", "SM_L1_TAG", "LTC", "SM_CBU"],
        )
        self.assertEqual(sr["r34_val"], 7)

        fu = mod.decode_feat_ecc(0xEF8F_F300, 0x0000_000E, 0x0)
        self.assertTrue(fu["dram"])
        self.assertEqual(fu["sram_bits"], 18)
        self.assertIn("DRAM", fu["ecc0_units"])

    def test_read_and_print_ampada_ecc_diag_is_read_only(self):
        mod = self.mod
        bar = FakeGa102Bar()
        bar.regs[0x0082_3814] = 0xEF8E_F300
        bar.regs[0x0082_3828] = 0x0000_000E
        bar.regs[0x0014_04F0] = 0x0004_0004
        bar.regs[0x0014_0588] = 0x006F_0100
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            mod.print_ampada_ecc_diag(bar, "ampere")
        out = buf.getvalue()
        self.assertEqual(bar.writes, [])
        self.assertIn("FEAT_PLM_0(0x823800)=0xffffffff", out)
        self.assertIn("DRAM=OFF SRAM_bits=18", out)
        self.assertIn("LMR(0x100ce0)=0x00000308", out)
        self.assertIn("LTC0_LTS0 ECC: STA=0x00040004", out)
        self.assertIn("XVE_C_PLM(0x088ff8)=0xffffffff", out)
        self.assertIn("XVE_PLMs: D0(0x088fe8)=0xffffffcf D4(0x088fec)=0xffffffcf ED0(0x088ed0)=0xffffffcf", out)
        self.assertIn("XVE MSI-X: PRIV_MISC_1(0x08841c)=0x20b60500 (HIDDEN) CAP_VNDR(0x0880b4)=0x01140009 (linked=NO) CAP_MSIX(0x0880c8)=0x00050011 (vecs=6)", out)
        self.assertIn("XVE SR-IOV/ReBAR: 71C(0x08871c)=0x00d00011 (HIDDEN, linked=NO, totalVFs=16)", out)
        self.assertIn("max=16384MiB", out)
        self.assertIn("cur=16384MiB", out)

    def test_decode_xve_caps_stock_vs_unhidden_and_badf(self):
        mod = self.mod
        bar = FakeGa102Bar()
        st = mod.read_ampada_ecc_diag(bar)["xve_caps"]
        self.assertTrue(st["msix_cap_present"])
        self.assertEqual(st["msix_vectors"], 6)
        self.assertTrue(st["msix_hidden"])
        self.assertFalse(st["msix_linked"])
        self.assertTrue(st["sriov_hidden"])
        self.assertFalse(st["sriov_linked"])
        self.assertEqual(st["sriov_total_vfs"], 16)
        self.assertEqual(st["rebar_max_mb"], 16384)
        self.assertEqual(st["rebar_cur_mb"], 16384)

        # Simulate MSI-X unhidden (0x8841c b29=0 -> 0x880b4 next=0xc8),
        # SR-IOV unhidden (0x8871c b0=0 -> 0x88bb0 next=0xbcc), 256G ReBAR cap.
        bar.regs[0x0008_841C] = 0x00B6_0500
        bar.regs[0x0008_80B4] = 0x0114_C809
        bar.regs[0x0008_871C] = 0x00D0_0010
        bar.regs[0x0008_8BB0] = 0xBCC1_0015
        bar.regs[0x0008_8BBC] = 0x007F_FC00
        bar.regs[0x0008_8BC0] = 0x0000_0801
        un = mod.read_ampada_ecc_diag(bar)["xve_caps"]
        self.assertFalse(un["msix_hidden"])
        self.assertTrue(un["msix_linked"])
        self.assertFalse(un["sriov_hidden"])
        self.assertTrue(un["sriov_linked"])
        self.assertEqual(un["rebar_max_mb"], 262144)
        self.assertEqual(un["rebar_cur_mb"], 256)

        # Unreadable (0xbadf5040) fields degrade gracefully without crashing
        bar.regs[0x0008_841C] = 0xBADF_5040
        bar.regs[0x0008_871C] = 0xBADF_5040
        bar.regs[0x0008_80C8] = 0xBADF_5040
        bar.regs[0x0008_8BBC] = 0xBADF_5040
        bd = mod.read_ampada_ecc_diag(bar)["xve_caps"]
        self.assertIsNone(bd["msix_hidden"])
        self.assertIsNone(bd["sriov_hidden"])
        self.assertFalse(bd["msix_cap_present"])
        self.assertEqual(bd["msix_vectors"], 0)
        self.assertEqual(bd["rebar_max_mb"], 0)
        self.assertEqual(bar.writes, [])

    def test_apply_ecc_override_all_three_modes(self):
        mod = self.mod
        bar = FakeGa102Bar()

        r_sram = mod.apply_ecc_override(bar, "sram")
        self.assertTrue(r_sram["ok"])
        self.assertEqual(r_sram["r0"], 0xED8E_F300)
        self.assertEqual(r_sram["r2"], 0x0000_000E)
        self.assertFalse(r_sram["decoded"]["dram"])
        self.assertEqual(r_sram["decoded"]["sram_bits"], 17)

        r_full = mod.apply_ecc_override(bar, "full")
        self.assertTrue(r_full["ok"])
        self.assertEqual(r_full["r0"], 0xED8F_F300)
        self.assertTrue(r_full["decoded"]["dram"])

        r_stock = mod.apply_ecc_override(bar, "stock")
        self.assertTrue(r_stock["ok"])
        self.assertEqual(r_stock["r0"], 0x0000_0300)
        self.assertEqual(r_stock["r2"], 0x0000_0000)
        self.assertFalse(r_stock["decoded"]["dram"])
        self.assertEqual(r_stock["decoded"]["sram_bits"], 0)

        # Ada (AD107 0x1970_00a1): stock restore writes Ada defaults (0x00aa_aaaa / 0x0a)
        bar_ada = FakeGa102Bar(boot0=0x1970_00A1)
        r_ada_sram = mod.apply_ecc_override(bar_ada, "sram")
        self.assertTrue(r_ada_sram["ok"])
        self.assertEqual(r_ada_sram["ecc1"], 0x00FF_FEFF)
        r_ada_stock = mod.apply_ecc_override(bar_ada, "stock")
        self.assertTrue(r_ada_stock["ok"])
        self.assertEqual(r_ada_stock["ecc1"], 0x00AA_AAAA)
        self.assertEqual(r_ada_stock["ecc2"], 0x0000_000A)

    def test_apply_ecc_override_preflight_refusals_write_nothing(self):
        mod = self.mod

        # FEAT_PLM_0 关闭 -> 拒绝且 0 写
        bar_closed = FakeGa102Bar(plm0=0xFFFF_FF8F)
        with self.assertRaises(RuntimeError):
            mod.apply_ecc_override(bar_closed, "sram")
        self.assertEqual(bar_closed.writes, [])

        # OPT_FEATURE_FUSES_OVERRIDE_DISABLE != 0 -> 拒绝且 0 写
        bar_dis = FakeGa102Bar(ovr_dis=1)
        with self.assertRaises(RuntimeError):
            mod.apply_ecc_override(bar_dis, "full")
        self.assertEqual(bar_dis.writes, [])

        # 非 Ampere/Ada 架构(Turing / Blackwell / Hopper)-> 拒绝且 0 写
        for boot0 in (0x1620_00A1, 0x1B20_00A1, 0x1800_00A1):
            bar_other = FakeGa102Bar(boot0=boot0)
            with self.assertRaises(ValueError):
                mod.apply_ecc_override(bar_other, "sram")
            self.assertEqual(bar_other.writes, [])

        # 非法模式名
        with self.assertRaises(ValueError):
            mod.apply_ecc_override(FakeGa102Bar(), "bogus")

        # 写被丢弃 -> 回读失配标记失败
        bar_drop = FakeGa102Bar()
        bar_drop.drop_ecc_writes = True
        res = mod.apply_ecc_override(bar_drop, "full")
        self.assertFalse(res["ok"])
        self.assertFalse(res["reg_ok"])

    def test_apply_ecc_override_full_lmr_guard_and_gfw_helpers(self):
        mod = self.mod

        # Post-DevInit LMR=0x308 with dram_b16=0 -> full must refuse with zero writes
        bar_post = FakeGa102Bar()
        bar_post.regs[0x0010_0CE0] = 0x0000_0308
        with self.assertRaises(RuntimeError) as cm:
            mod.apply_ecc_override(bar_post, "full", check_lmr_for_full=True)
        self.assertIn("--ecc-flr", str(cm.exception))
        self.assertEqual(bar_post.writes, [])

        # sram is allowed post-DevInit (does not alter FB size / LMR)
        res_sram = mod.apply_ecc_override(bar_post, "sram", check_lmr_for_full=True)
        self.assertTrue(res_sram["ok"])

        # Pre-DevInit LMR=0x0 -> full allowed
        bar_pre = FakeGa102Bar()
        bar_pre.regs[0x0010_0CE0] = 0x0
        res_full = mod.apply_ecc_override(bar_pre, "full", check_lmr_for_full=True)
        self.assertTrue(res_full["ok"])
        self.assertTrue(res_full["decoded"]["dram"])

        # _wait_gfw_pre_devinit advances from 0x1 to 0x101 while LMR==0
        seq = iter([0x001, 0x001, 0x101])
        class SeqBar(FakeGa102Bar):
            def rd(self, off):
                if off == 0x0011_8234:
                    return next(seq, 0x101)
                return super().rd(off)
        sb = SeqBar()
        sb.regs[0x0010_0CE0] = 0x0
        self.assertEqual(mod._wait_gfw_pre_devinit(sb, timeout_s=0.1), 0x101)

        # _wait_gfw_done returns True once GFW_BOOT&0xff==0xff and CPUCTL&0x10
        ok, gfw, cpu = mod._wait_gfw_done(bar_pre, timeout_s=0.1)
        self.assertTrue(ok)
        self.assertEqual(gfw & 0xFF, 0xFF)
        self.assertTrue(cpu & 0x10)

    def test_xve_cold_reset_gate_checks(self):
        mod = self.mod
        bar_ok = FakeGa102Bar(xve_plm=0xFFFF_FFFF)
        pre = mod.check_xve_cold_reset_gate(bar_ok)
        self.assertEqual(pre["fam"], "ampere")
        self.assertEqual(pre["xve_c_plm"], 0xFFFF_FFFF)
        self.assertEqual(bar_ok.writes, [])

        bar_closed = FakeGa102Bar(xve_plm=0xFFFF_FF8F)
        with self.assertRaises(RuntimeError):
            mod.check_xve_cold_reset_gate(bar_closed)
        self.assertEqual(bar_closed.writes, [])

        bar_badf = FakeGa102Bar(xve_plm=0xFFFF_FFFF)
        bar_badf.regs[0x0008_8700] = 0xBADF_5040
        with self.assertRaises(RuntimeError):
            mod.check_xve_cold_reset_gate(bar_badf)

        bar_turing = FakeGa102Bar(boot0=0x1620_00A1)
        with self.assertRaises(ValueError):
            mod.check_xve_cold_reset_gate(bar_turing)

    def test_bound_driver_name_real_fs(self):
        mod = self.mod
        with tempfile.TemporaryDirectory() as td:
            # 未绑定(无 driver 符号链接)必须返回 None，不能误返 "driver"
            self.assertIsNone(mod._bound_driver_name(td))
            drv_dir = os.path.join(td, "fake_drivers", "nvidia")
            os.makedirs(drv_dir)
            os.symlink(drv_dir, os.path.join(td, "driver"))
            self.assertEqual(mod._bound_driver_name(td), "nvidia")

    def test_unbound_preflight_blocks_loaded_modules_or_bound_driver(self):
        mod = self.mod
        with mock.patch.object(mod, "_ovr_proc_modules", return_value=["nvidia", "nvidia_drm", "amdgpu"]), \
             mock.patch.object(mod, "_bound_driver_name", return_value="nvidia"):
            probs = mod._linux_unbound_preflight("/sys/bus/pci/devices/0000:01:00.0", "--ecc-override")
            self.assertEqual(len(probs), 2)
        with mock.patch.object(mod, "_ovr_proc_modules", return_value=["amdgpu", "ext4", "nvidia_wmi_ec_backlight"]), \
             mock.patch.object(mod, "_bound_driver_name", return_value=None):
            probs = mod._linux_unbound_preflight("/sys/bus/pci/devices/0000:01:00.0", "--ecc-override")
            self.assertEqual(probs, [])

    def test_wait_gfw_pre_devinit_waits_for_plm0_transient(self):
        mod = self.mod
        class TransientBar:
            def __init__(self):
                self.step = 0
            def rd(self, off):
                if off == mod.GFW_BOOT:
                    self.step += 1
                    return 0x0000_0001 if self.step < 3 else 0x0000_0101
                if off == mod.LOCAL_MEMORY_RANGE:
                    return 0
                if off == mod.FEAT_PLM_0:
                    return 0x0004_ABCF if self.step < 4 else 0xFFFF_FFFF
                return 0
        tb = TransientBar()
        gfw = mod._wait_gfw_pre_devinit(tb, timeout_s=0.5)
        self.assertEqual(gfw, 0x0000_0101)
        self.assertGreaterEqual(tb.step, 4)
        self.assertEqual(tb.rd(mod.FEAT_PLM_0), 0xFFFF_FFFF)

    def test_cli_flag_mutual_exclusions(self):
        cases = [
            ["--ecc-flr"],
            ["--ecc-override", "sram", "--xve-cold-reset"],
            ["--ecc-override", "full", "--reapply"],
            ["--ecc-override", "stock", "--prom-bit"],
            ["--xve-cold-reset", "--inventory"],
            ["--xve-cold-reset", "--ovr-race", "--trigger-cmd", "true"],
        ]
        for argv in cases:
            r = subprocess.run(
                [sys.executable, str(TOOL_PATH)] + argv,
                capture_output=True, text=True,
            )
            self.assertEqual(r.returncode, 2, f"argv={argv} stderr={r.stderr!r}")


if __name__ == "__main__":
    unittest.main()
