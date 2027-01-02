# SPDX-License-Identifier: GPL-2.0-only
"""Offline regression tests for the PCI device-id family split (issue #348).

The loader/maker split Turing at 0x1F80 (0x1E02..=0x1F80 = tu10x;
0x1F81..=0x1FFF and 0x2182..=0x21D1 = tu11x). The diagnostic twins must use
the same split so a GTX 16 card such as 10de:1f95 reports tu11x, not tu10x.
"""

import importlib.util
from pathlib import Path
import unittest


TOOLS = Path(__file__).resolve().parents[1]


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class TuringFamilyMappingTests(unittest.TestCase):
    def test_diag_unlock_inventory_family_split(self):
        mod = load_module("diag_unlock", TOOLS / "diag-unlock.py")
        # Pascal has its dedicated unlock path and Volta uses the separate
        # read-only scan, so neither is an inventory-family bucket anymore.
        cases = [
            (0x15FA, "outside the tu10x/ga10x/ad10x families", False),
            (0x15F8, "outside the tu10x/ga10x/ad10x families", False),
            (0x1B06, "outside the tu10x/ga10x/ad10x families", False),
            (0x1BB1, "outside the tu10x/ga10x/ad10x families", False),
            (0x1D01, "outside the tu10x/ga10x/ad10x families", False),
            (0x1D81, "outside the tu10x/ga10x/ad10x families", False),
            (0x1DB1, "outside the tu10x/ga10x/ad10x families", False),
            (0x2335, "hopper (GH100 H100/H200)", False),
            (0x1E01, "outside the tu10x/ga10x/ad10x families", False),
            (0x1E02, "tu10x (Turing)", True),
            (0x1F80, "tu10x (Turing)", True),
            (0x1F81, "tu11x (Turing TU116/117)", True),
            (0x1F95, "tu11x (Turing TU116/117)", True),
            (0x1FFF, "tu11x (Turing TU116/117)", True),
            (0x2182, "tu11x (Turing TU116/117)", True),
            (0x21C4, "tu11x (Turing TU116/117)", True),
            (0x21D1, "tu11x (Turing TU116/117)", True),
            (0x21D2, "outside the tu10x/ga10x/ad10x families", False),
        ]
        for devid, family, in_scope in cases:
            with self.subTest(devid=f"{devid:04x}"):
                self.assertEqual(mod.family_verdict_by_devid(devid),
                                 (family, in_scope))

    def test_collect_compat_family_fallback_split(self):
        mod = load_module("collect_compat", TOOLS / "collect_compat.py")
        cases = [
            (0x1E02, "tu10x (Turing)"),
            (0x1F80, "tu10x (Turing)"),
            (0x1F81, "tu11x (Turing TU116/117)"),
            (0x1F95, "tu11x (Turing TU116/117)"),
            (0x1FFF, "tu11x (Turing TU116/117)"),
            (0x2182, "tu11x (Turing TU116/117)"),
            (0x21D1, "tu11x (Turing TU116/117)"),
        ]
        for devid, family in cases:
            with self.subTest(devid=f"{devid:04x}"):
                self.assertEqual(mod.family_of(devid), family)


if __name__ == "__main__":
    unittest.main()
