# SPDX-License-Identifier: GPL-2.0-only
"""Offline tests for the read-only Volta (GV100) scan in diag-unlock.py."""

import contextlib
import importlib.util
import io
from pathlib import Path
import unittest


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock_volta", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class FakeBar:
    def __init__(self, regs):
        self.regs = regs
        self.reads = []

    def rd(self, off):
        self.reads.append(off)
        return self.regs.get(off, 0)


def capture_print(fn, *args):
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        ret = fn(*args)
    return ret, buf.getvalue()


class VoltaScanTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_gv100_four_card_field_vectors(self):
        mod = self.mod
        gv100 = mod.volta_die_by_boot0(0x1400_00A1)
        self.assertEqual(gv100["name"], "GV100")
        self.assertEqual(sum(gv100["widths"]), 42)
        self.assertEqual(gv100["sm_per_tpc"], 2)
        self.assertIsNone(mod.volta_die_by_boot0(0x1300_00A1))

        # PR #649 real baselines: 2x TITAN V (1d81) + 2x V100-SXM2 (1db1)
        cases = [
            ("TITAN V #0", [0x01, 0x00, 0x00, 0x40, 0x00, 0x00]),
            ("TITAN V #1", [0x00, 0x00, 0x00, 0x01, 0x00, 0x01]),
            ("V100-SXM2 #0", [0x00, 0x00, 0x00, 0x02, 0x00, 0x40]),
            ("V100-SXM2 #1", [0x00, 0x00, 0x00, 0x01, 0x00, 0x01]),
        ]
        for label, status in cases:
            with self.subTest(card=label):
                m = mod.build_volta_tpc_matrix(gv100, status, 0)
                self.assertEqual((m["active_tpcs"], m["active_sms"], m["fuse_off_tpcs"]), (40, 80, 2))
                self.assertIn("total: 40/42 TPC active = 80/84 SM", "\n".join(m["lines"]))

    def test_volta_tpc_matrix_edge_cases(self):
        mod = self.mod
        gv100 = mod.volta_die_by_boot0(0x1400_00A1)
        m_dis = mod.build_volta_tpc_matrix(gv100, [0] * 6, 0x04)
        self.assertEqual((m_dis["active_tpcs"], m_dis["active_sms"], m_dis["gpc_disabled_tpcs"]), (35, 70, 7))
        m_bad = mod.build_volta_tpc_matrix(gv100, [0xBADF_1100, 0, 0, 0, 0, 0], 0)
        self.assertEqual((m_bad["bad_gpcs"], m_bad["active_tpcs"]), (1, 35))
        self.assertIsNone(mod.build_volta_tpc_matrix(gv100, [0] * 6, 0xBADF_5040))

    def test_report_volta_branch_read_only_and_8_fbp(self):
        mod = self.mod
        bar = FakeBar({
            0x0000_0000: 0x1400_00A1,
            0x0040_9604: 0x0C06_0006,
            0x0040_9650: 0x0000_008F,
            0x0040_9664: 0x0000_0011,
            0x0002_1C38: 0x01,
            0x0002_1C44: 0x40,
            0x0002_1D80: 0x03,  # FBP4 disabled (TITAN V #0 12 GiB)
            0x0002_1D84: 0x03,  # FBP5 disabled
            0x0010_0CE0: 0x0000_0308,
        })
        ret, out = capture_print(mod.report, bar)
        self.assertIsNone(ret)
        self.assertIn("--- Volta read-only scan", out)
        self.assertIn("STATUS_OPT_ROP_L2_FBP[0..7]:", out)
        self.assertIn("total: 40/42 TPC active = 80/84 SM", out)
        self.assertIn("Volta GV100 read-only scan only", out)
        self.assertIn("raw only; no Turing SS0 claim", out)
        self.assertIn(0x0012_006C, bar.reads)
        self.assertNotIn(0x0012_007C, bar.reads)
        self.assertIn(("RING_ENUM_LTC", 0x0012_006C), mod.VOLTA_KEY_ROWS)
        self.assertIn(0x0002_1D88, bar.reads)
        self.assertIn(0x0002_1D8C, bar.reads)
        self.assertNotIn(0x0002_100C, bar.reads)
        self.assertNotIn(0x0002_1210, bar.reads)
        self.assertNotIn(0x0002_1344, bar.reads)
        self.assertFalse(hasattr(bar, "wr"))

    def test_volta_refuses_reapply_and_fuserows(self):
        mod = self.mod
        rc, out = capture_print(mod.refuse_volta_write_flags, False, None)
        self.assertEqual(rc, 0)
        self.assertEqual(out, "")

        rc, out = capture_print(mod.refuse_volta_write_flags, True, None)
        self.assertEqual(rc, 1)
        self.assertIn("reapply REFUSED", out)
        self.assertNotIn("fuserows REFUSED", out)

        rc, out = capture_print(mod.refuse_volta_write_flags, False, (0, 10))
        self.assertEqual(rc, 1)
        self.assertIn("fuserows REFUSED", out)
        self.assertNotIn("reapply REFUSED", out)

        rc, out = capture_print(mod.refuse_volta_write_flags, True, (0, 10))
        self.assertEqual(rc, 1)
        self.assertIn("reapply REFUSED", out)
        self.assertIn("fuserows REFUSED", out)


if __name__ == "__main__":
    unittest.main()
