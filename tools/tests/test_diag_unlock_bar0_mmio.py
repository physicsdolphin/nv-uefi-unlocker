# SPDX-License-Identifier: GPL-2.0-only
"""Offline tests for Bar0 32-bit ctypes MMIO reads/writes in diag-unlock.py.

Guards against regressing to mmap slice assignment (`self.map[off:off+4] = ...`),
which calls memcpy() and can emit byte-wide stores on glibc 2.44 + Intel FSRM/ERMS
that NVIDIA's 32-bit PRI bus silently drops.
"""

import importlib.util
import mmap
import os
from pathlib import Path
import tempfile
import unittest
from unittest import mock


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock_bar0_mmio", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class Bar0DwordMmioTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def _make_bar0(self, td, size=4096):
        res_txt = os.path.join(td, "resource")
        res0 = os.path.join(td, "resource0")
        with open(res_txt, "w", encoding="utf-8") as f:
            f.write(f"0x00000000f0000000 0x00000000f0ffffff 0x0000000000040200\n")
        with open(res0, "wb") as f:
            f.truncate(size)

        real_mmap = mmap.mmap

        def small_mmap(fileno, _length, *args, **kwargs):
            return real_mmap(fileno, size, *args, **kwargs)

        with mock.patch.object(self.mod.mmap, "mmap", side_effect=small_mmap):
            return self.mod.Bar0(td, force_diag=False)

    def test_aligned_and_unaligned_dword_roundtrip(self):
        with tempfile.TemporaryDirectory() as td:
            bar = self._make_bar0(td, size=8192)
            self.assertEqual(bar.rd(0x1480), 0)
            bar.wr(0x1480, 0x2468_1357)
            self.assertEqual(bar.rd(0x1480), 0x2468_1357)

            # High bit / 32-bit unsigned masking
            bar.wr(0x0000, 0xFFFF_FFFF)
            self.assertEqual(bar.rd(0x0000), 0xFFFF_FFFF)

            # Unaligned dword access stays safe
            bar.wr(0x0102, 0xDEAD_BEEF)
            self.assertEqual(bar.rd(0x0102), 0xDEAD_BEEF)

            # Zero restore
            bar.wr(0x1480, 0)
            self.assertEqual(bar.rd(0x1480), 0)

    def test_out_of_bounds_guards(self):
        with tempfile.TemporaryDirectory() as td:
            bar = self._make_bar0(td, size=4096)
            self.assertEqual(bar.rd(-4), 0xFFFF_FFFF)
            self.assertEqual(bar.rd(0x0100_0000), 0xFFFF_FFFF)
            self.assertEqual(bar.rd(4094), 0xFFFF_FFFF)
            # Out-of-bounds writes must be silent no-ops
            bar.wr(-4, 0x1234_5678)
            bar.wr(0x0100_0000, 0x1234_5678)
            bar.wr(4094, 0x1234_5678)

    def test_bar0_does_not_use_mmap_slice_assignment(self):
        src = TOOL_PATH.read_text(encoding="utf-8")
        bar0_start = src.index("class Bar0:")
        bar0_end = src.index("def family_of(", bar0_start)
        bar0_src = src[bar0_start:bar0_end]
        self.assertNotIn("self.map[", bar0_src)
        self.assertIn("c_uint32", bar0_src)


if __name__ == "__main__":
    unittest.main()
