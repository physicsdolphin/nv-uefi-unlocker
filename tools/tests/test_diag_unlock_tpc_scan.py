# SPDX-License-Identifier: GPL-2.0-only
"""Offline tests for the diag-unlock.py die-aware GPC/TPC scan (ssdiag 0.8.40
parity): die layouts, per-GPC widths/sentinels, OFF vs DEF classification,
whole-GPC disables, AD102 high-GPC caveat and the default dump output."""

import contextlib
import importlib.util
import io
from pathlib import Path
import unittest


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock_tpc", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class FakeBar:
    def __init__(self, regs):
        self.regs = regs

    def rd(self, off):
        return self.regs.get(off, 0)


class DieLayoutTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_ampere_and_ada_die_tables(self):
        mod = self.mod
        cases = [
            (0x170, "GA100", 8, 64, 128),
            (0xB72, "GA102", 7, 42, 84),
            (0xB73, "GA103", 6, 30, 60),
            (0xB74, "GA104", 6, 24, 48),
            (0xB76, "GA106", 3, 15, 30),
            (0xB77, "GA107", 2, 10, 20),
            (0x192, "AD102", 12, 72, 144),
            (0x193, "AD103", 7, 40, 80),
            (0x194, "AD104", 5, 30, 60),
            (0x196, "AD106", 3, 18, 36),
            (0x197, "AD107", 3, 12, 24),
        ]
        for die_id, name, gpcs, full_tpc, full_sm in cases:
            with self.subTest(name=name):
                d = mod.die_by_boot0((die_id << 20) | 0x00A1)
                self.assertIsNotNone(d)
                self.assertEqual(d["name"], name)
                self.assertEqual(d["die_id"], die_id)
                self.assertEqual(len(d["widths"]), gpcs)
                self.assertEqual(sum(d["widths"]), full_tpc)
                self.assertEqual(sum(d["widths"]) * 2, full_sm)
        ad103 = mod.die_by_boot0(0x1930_00A1)
        self.assertEqual(ad103["widths"], (6, 6, 6, 4, 6, 6, 6))
        self.assertEqual(mod.layout_desc(ad103["widths"]),
                         "7 GPC (6/6/6/4/6/6/6 TPC/GPC) x 2 SM")
        self.assertIsNone(mod.die_by_boot0(0x1F0700A1))


class TpcMatrixTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def _matrix(self, name, widths, status, defective, disable_cp, gate_mask):
        return self.mod.build_tpc_matrix_named(
            name, widths, status, defective, disable_cp, gate_mask)

    def test_ga106_3060_marks_defect_and_ignores_bit5(self):
        m = self._matrix("GA106", (5, 5, 5), [0x28, 0x20, 0x20],
                         [0x08, 0, 0], [0x08, 0, 0], 0x78)
        self.assertEqual(m["active_tpcs"], 14)
        self.assertEqual(m["active_sms"], 28)
        self.assertEqual(m["defect_tpcs"], 1)
        self.assertEqual(m["disable_off_tpcs"], 0)
        gpc0 = next(l for l in m["lines"] if l.startswith("  GPC0"))
        self.assertEqual(gpc0.count("[DEF]"), 1)
        self.assertEqual(gpc0.count("[ ON]"), 4)
        self.assertTrue(any("GA106: 3 GPC x 5 TPC" in l for l in m["lines"]))
        self.assertTrue(any("5-TPC/GPC die" in l for l in m["lines"]))

    def test_ad107_4060l_sentinel_and_4050l_cuts(self):
        m = self._matrix("AD107", (4, 4, 4), [0x30, 0x30, 0x30],
                         [0, 0, 0], [0, 0, 0], 0xFF8)
        self.assertEqual(m["active_tpcs"], 12)
        self.assertEqual(m["active_sms"], 24)
        self.assertEqual(m["disable_off_tpcs"], 0)
        self.assertTrue(any("4-TPC/GPC die" in l for l in m["lines"]))
        m = self._matrix("AD107", (4, 4, 4), [0x31, 0x31, 0x30],
                         [0, 0, 0], [0, 0, 0], 0xFF8)
        self.assertEqual(m["active_tpcs"], 10)
        self.assertEqual(m["disable_off_tpcs"], 2)

    def test_ga104_3070_one_cut(self):
        m = self._matrix("GA104", (4,) * 6,
                         [0x30, 0x30, 0x30, 0x30, 0x31, 0x30],
                         [0] * 6, [0] * 6, 0x40)
        self.assertEqual(m["active_tpcs"], 23)
        self.assertEqual(m["active_sms"], 46)
        self.assertEqual(m["disable_off_tpcs"], 1)

    def test_ad103_mixed_width_4080_and_4070tis(self):
        widths = (6, 6, 6, 4, 6, 6, 6)
        m = self._matrix("AD103", widths, [1, 1, 0, 0x30, 0, 0, 0],
                         [0] * 7, [0] * 7, 0xF80)
        self.assertEqual(m["active_tpcs"], 38)
        self.assertEqual(m["active_sms"], 76)
        gpc3 = next(l for l in m["lines"] if l.startswith("  GPC3"))
        self.assertEqual(gpc3.count("[ ON]"), 4)
        self.assertNotIn("TPC4", gpc3)
        self.assertTrue(any("GPC3 has 4 TPC" in l for l in m["lines"]))
        m = self._matrix("AD103", widths, [1, 1, 0, 0x3F, 0, 0, 2],
                         [0] * 7, [0] * 7, 0xF88)
        self.assertEqual(m["active_tpcs"], 33)
        self.assertEqual(m["active_sms"], 66)
        self.assertEqual(m["gpc_disabled_tpcs"], 4)
        gpc3 = next(l for l in m["lines"] if l.startswith("  GPC3"))
        self.assertIn("GPC disabled", gpc3)

    def test_ad102_4090_and_high_gpc_unmapped(self):
        mod = self.mod
        st = [0] * 12
        st[0], st[1], st[2] = 0x3F, 1, 1
        m = self._matrix("AD102", (6,) * 12, st, [0] * 8, [0] * 8, 1)
        self.assertEqual(m["active_tpcs"], 64)
        self.assertEqual(m["active_sms"], 128)
        self.assertEqual(m["disable_off_tpcs"], 2)
        self.assertEqual(m["gpc_disabled_tpcs"], 6)
        self.assertEqual(m["unknown_prot_tpcs"], 0)
        st[11] = 1
        m = self._matrix("AD102", (6,) * 12, st, [0] * 8, [0] * 8, 1)
        self.assertEqual(m["active_tpcs"], 63)
        self.assertEqual(m["unknown_prot_tpcs"], 1)
        gpc11 = next(l for l in m["lines"] if l.startswith("  GPC11"))
        self.assertIn("[DEF/CP map n/a]", gpc11)
        self.assertTrue(any("DEF/CP-unmapped" in l for l in m["lines"]))


class TpcScanReadTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_read_tpc_scan_ad107_4060l(self):
        regs = {
            0x0000_0000: 0x1970_00A1,
            0x0082_0C1C: 0x0000_0FF8,
        }
        for g in range(3):
            regs[0x0082_0C38 + 4 * g] = 0x30
        scan = self.mod.read_tpc_scan(FakeBar(regs))
        self.assertEqual(scan["name"], "AD107")
        self.assertEqual(scan["matrix"]["active_tpcs"], 12)
        self.assertEqual(scan["matrix"]["active_sms"], 24)
        self.assertEqual(scan["matrix"]["disable_off_tpcs"], 0)

    def test_dump_tpc_ga106_3060_output(self):
        regs = {
            0x0000_0000: 0xB760_00A1,
            0x0082_0C38: 0x28, 0x0082_0C3C: 0x20, 0x0082_0C40: 0x20,
            0x0082_0C1C: 0x78,
            0x0082_0760: 0x08, 0x0082_0764: 0, 0x0082_0768: 0,
            0x0082_05C8: 0x08, 0x0082_0508: 0, 0x0082_050C: 0,
            0x0082_0230: 0x08, 0x0082_0504: 0, 0x0082_05F4: 0,
        }
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.mod.dump_tpc(FakeBar(regs))
        text = out.getvalue()
        self.assertIn("TPC die: GA106", text)
        self.assertIn("14/15 TPC active = 28/30 SM", text)
        self.assertIn("[DEF]", text)
        self.assertIn("cuts: 0 active-disable OFF, 1 protected defect DEF", text)
        self.assertIn("every per-TPC cut carries a DEF/CP marker", text)
        self.assertIn("5-TPC/GPC die - STATUS bit 5 is hardwired 1 and ignored", text)
        self.assertIn("layers: STATUS = OPT | (RECONF & ~OVR)", text)
        self.assertIn("TPC_RECFG_G100 (0x820788+4g; live GPC0/1 RECONF on Ada)", text)

    def test_dump_tpc_ga104_3070_ref_line(self):
        regs = {
            0x0000_0000: 0xB740_00A1,
            0x0082_0C38: 0x30, 0x0082_0C3C: 0x30, 0x0082_0C40: 0x30,
            0x0082_0C44: 0x30, 0x0082_0C48: 0x31, 0x0082_0C4C: 0x30,
            0x0082_0C1C: 0x40,
        }
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.mod.dump_tpc(FakeBar(regs))
        text = out.getvalue()
        self.assertIn("46-SM SKU", text)
        self.assertIn("23/24 TPC active = 46/48 SM", text)


if __name__ == "__main__":
    unittest.main()
