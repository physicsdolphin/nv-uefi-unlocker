# SPDX-License-Identifier: GPL-2.0-only
"""Offline unit tests for tools/bisect_ecc1_p0.py (family guards, Ada/Ampere masks, binary search)."""

import importlib.util
from pathlib import Path
import unittest


TOOL_PATH = Path(__file__).resolve().parents[1] / "bisect_ecc1_p0.py"


def load_mod():
    spec = importlib.util.spec_from_file_location("bisect_ecc1_p0", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class BisectEcc1P0Tests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_mod()

    def test_classify_arch_matrix(self):
        m = self.mod
        self.assertEqual(m.classify_arch(0xB720_00A1), "ampere")
        self.assertEqual(m.classify_arch(0x1720_00A1), "ampere")
        self.assertEqual(m.classify_arch(0x1920_00A1), "ada")
        self.assertEqual(m.classify_arch(0x1970_00A1), "ada")
        self.assertEqual(m.classify_arch(0x1620_00A1), "turing")
        self.assertEqual(m.classify_arch(0x1800_00A1), "hopper")
        self.assertEqual(m.classify_arch(0x1B60_00A1), "blackwell")
        self.assertEqual(m.classify_arch(0x2112_0000), "blackwell")

    def test_ecc1_for_ga102_and_ada_stock_defaults(self):
        m = self.mod
        ga102_stock = 0x002A_AAAA
        ada_stock = 0x00AA_AAAA
        # Empty set preserves chip stock exactly
        self.assertEqual(m.ecc1_for(ga102_stock, []), ga102_stock)
        self.assertEqual(m.ecc1_for(ada_stock, []), ada_stock)
        # All 12 pairs -> 0x00ffffff on both
        self.assertEqual(m.ecc1_for(ga102_stock, range(12)), 0x00FF_FFFF)
        self.assertEqual(m.ecc1_for(ada_stock, range(12)), 0x00FF_FFFF)
        # Excluding pair 4 -> 0x00fffeff on both GA102 and Ada
        safe_no_p4 = [p for p in range(12) if p != 4]
        self.assertEqual(m.ecc1_for(ga102_stock, safe_no_p4), 0x00FF_FEFF)
        self.assertEqual(m.ecc1_for(ada_stock, safe_no_p4), 0x00FF_FEFF)

    def test_adaptive_find_culprits_none_single_and_multi(self):
        m = self.mod
        # Zero culprits -> 1 call
        calls = []
        bad = m.adaptive_find_culprits(list(range(12)), lambda ps: (calls.append(ps), True)[1])
        self.assertEqual(bad, [])
        self.assertEqual(len(calls), 1)

        # Single culprit (GA102 pair 4)
        calls.clear()
        bad = m.adaptive_find_culprits(
            list(range(12)),
            lambda ps: (calls.append(ps), 4 not in ps)[1],
        )
        self.assertEqual(bad, [4])
        self.assertLessEqual(len(calls), 9)

        # Two culprits (e.g. hypothetical Ada card with pairs 2 and 9)
        bad = m.adaptive_find_culprits(
            list(range(12)),
            lambda ps: (2 not in ps) and (9 not in ps),
        )
        self.assertEqual(bad, [2, 9])


if __name__ == "__main__":
    unittest.main()
