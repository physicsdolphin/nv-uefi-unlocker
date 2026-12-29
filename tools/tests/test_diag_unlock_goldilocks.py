# SPDX-License-Identifier: GPL-2.0-only
"""Offline tests for diag-unlock.py Goldilocks verdicts (GA100 & GA10x),
matching tools/ssdiag/main.rs parity."""

import contextlib
import importlib.util
import io
from pathlib import Path
import unittest


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock_goldilocks", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class FakeBar:
    def __init__(self, regs):
        self.regs = regs

    def rd(self, off):
        return self.regs.get(off, 0)


class GoldilocksVerdictTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_ga100_goldilocks_conjunction_detects_glitch_and_stock(self):
        mod = self.mod
        vals = [(name, 0) for name, _ in mod.GA100_SEC_ALIAS_ROWS[:17]]
        vals.extend([
            ("FUSECTRL", 0xE004_0000),
            ("CRC_STATUS", 0x55),
            ("DISABLE_SW_OVR_STAT", 0),
            ("ENABLE_FUSE_PROG_STAT", 1),
            ("EN_SW_OVERRIDE", 1),
            ("FUSEWDATA_PLM", 0xFFFF_FFFF),
            ("FUSECTRL_PLM", 0xFFFF_FFFF),
            ("FUSEOPT_PLM", 0xFFFF_FFFF),
            ("SECURE_FUSE_WDATA_WR_SEC", 0),
        ])
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            met = mod._goldilocks_verdict(vals)
        self.assertEqual(met, 9)
        self.assertIn("9/9 checks", buf.getvalue())

        stock = []
        for name, v in vals:
            if name in ("SECURED_BURN_FEAT_EN", "DISABLE_SW_OVR_STAT"):
                v = 1
            elif name in ("FUSEWDATA_PLM", "FUSECTRL_PLM", "FUSEOPT_PLM"):
                v = 0xFFFF_FF8F
            stock.append((name, v))
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            met_stock = mod._goldilocks_verdict(stock)
        self.assertLess(met_stock, 9)

    def test_ga10x_window_checks_bench_crc_plm_and_badf(self):
        mod = self.mod
        # Stock GA102/GA104M shape: DSOV=1 fails, CRC 0x4555 passes bits[7:4]==5.
        checks = mod._ga10x_window_checks(1, 0x4555, 0xE004_0000, 0xFFFF_FFFF)
        self.assertEqual([ok for _, ok, _ in checks], [False, True, True, True])
        # Window met: DSOV bit0 clear + CRC nibble 5.
        checks = mod._ga10x_window_checks(0, 0x55, 0xE004_0000, 0xFFFF_FFFF)
        self.assertTrue(all(ok for _, ok, _ in checks))
        # badf is unreadable, never a pass (0xbadf5040 has bit0 clear).
        checks = mod._ga10x_window_checks(0xBADF_5040, 0xBADF_5040, 0xBADF_5040, 0xBADF_5040)
        self.assertTrue(all(not ok for _, ok, _ in checks))

    def test_ga10x_burn_checks_masks_width_and_badf(self):
        mod = self.mod
        zero = [(name, 0, mask) for name, _, mask in mod.GA10X_ALIAS_ROWS]
        self.assertTrue(all(ok for _, ok, _ in mod._ga10x_burn_checks(zero, 0, 0)))

        idx = next(i for i, (n, _, _) in enumerate(zero) if n == "PRIVKEY_ACC_DIS")
        # 3-bit field: bit3 is outside the mask and still clears the gate.
        v = list(zero)
        v[idx] = ("PRIVKEY_ACC_DIS", 0x8, 0x7)
        self.assertTrue(all(ok for _, ok, _ in mod._ga10x_burn_checks(v, 0, 0)))
        v[idx] = ("PRIVKEY_ACC_DIS", 0x2, 0x7)
        self.assertFalse(all(ok for _, ok, _ in mod._ga10x_burn_checks(v, 0, 0)))
        # badf is unknown, not clear.
        v[idx] = ("PRIVKEY_ACC_DIS", 0xBADF_5040, 0x7)
        self.assertFalse(all(ok for _, ok, _ in mod._ga10x_burn_checks(v, 0, 0)))
        # WDATA_WR_SECURE and SBFE are dedicated bit0 gates.
        self.assertFalse(all(ok for _, ok, _ in mod._ga10x_burn_checks(zero, 1, 0)))
        self.assertFalse(all(ok for _, ok, _ in mod._ga10x_burn_checks(zero, 0, 1)))

    def test_report_runs_goldilocks_on_ga104_and_ga100_without_nameerror(self):
        mod = self.mod
        # Minimal GA104M stock register map (matches RTX 3070 Laptop 10de:24dd).
        ga104_regs = {
            0x0000_0000: 0xB740_00A1,
            0x0002_2430: 6,
            0x0002_2434: 4,
            0x0002_2438: 4,
            0x0002_243C: 4,
            0x0082_0000: 0xE004_0000,
            0x0082_0070: 0x0000_4555,
            0x0082_0084: 0x0000_0001,
            0x0082_00F8: 0xFFFF_FFFF,
            0x0082_0314: 0x0000_0001,
            0x0082_048C: 0x0000_0001,
            0x0082_3804: 0xFFFF_FFFF,
            0x0082_381C: 0x8888_8888,
            0x0082_3820: 0x0000_0008,
        }
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            mod.report(FakeBar(ga104_regs))
        out = buf.getvalue()
        self.assertIn("GOLDILOCKS GA10x profile (window 3/4)", out)
        self.assertIn("DSOV bit0 == 0", out)

        # Minimal GA100 register map (die_id == 0x170).
        ga100_regs = dict(ga104_regs)
        ga100_regs[0x0000_0000] = 0x1700_00A1
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            mod.report(FakeBar(ga100_regs))
        out = buf.getvalue()
        self.assertIn("GOLDILOCKS read-only conjunction (GA100VFI signature):", out)


if __name__ == "__main__":
    unittest.main()
