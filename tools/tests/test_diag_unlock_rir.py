# SPDX-License-Identifier: GPL-2.0-only
"""Offline mock tests for the diag-unlock.py RIR macro read (ssdiag 0.8.21
parity).  The mock is a fuse controller with only the RIR-reachable
registers: CTRL @+0, FUSEADDR @+4, FUSEDATA @+8, IFF @+0x50, DEBUGCTRL
@+0x60, CRC_STATUS @+0x70.  It records every write, so the write-discipline
oracle is the same one the Rust RirMock enforces: FUSECTRL, FUSEADDR 0..7
and DEBUGCTRL.RWL only.
"""

import contextlib
import importlib.util
import io
from pathlib import Path
import unittest


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"
BASE = 0x0082_0000


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class FuseBar:
    """Minimal fuse-controller model for the RIR read path."""

    def __init__(self, main_rows, rir_rows, latch_rwl=True,
                 iff=0x023F_021E, addr=0):
        self.main = dict(enumerate(main_rows))
        self.rir = list(rir_rows)
        self.latch_rwl = latch_rwl
        self.iff = iff
        self.dc = 0
        self.addr = addr
        self.bad_ctrl = False
        self.writes = []

    def rd(self, off):
        r = off - BASE
        if r == 0x0:
            return 0xBADF5040 if self.bad_ctrl else 0x0004_0000
        if r == 0x4:
            return self.addr
        if r == 0x8:
            if self.dc & 2:
                return self.rir[self.addr % 8]
            return self.main.get(self.addr, 0xFFFF_FFFF)
        if r == 0x50:
            return self.iff
        if r == 0x60:
            return self.dc
        if r == 0x70:
            return 0x55
        return 0xBADF_1100

    def wr(self, off, val):
        self.writes.append((off, val))
        r = off - BASE
        if r == 0x0:
            return  # CMD_READ completes synchronously in the model
        if r == 0x4:
            self.addr = val & 0xFFFF  # latch
        elif r == 0x60:
            if val & 2 and not self.latch_rwl:
                val &= ~2
            self.dc = val


class RirReadTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def test_happy_path_reads_macro_and_restores(self):
        main = [0x11111111] * 8
        rir = [0x0000, 0x0197, 0xFFFF, 0x0001, 0, 0, 0, 0x0923]
        bar = FuseBar(main, rir)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            rows = self.mod.fuse_rir_read(bar, BASE)
        self.assertIn("RIR OK: 8 rows read", buf.getvalue())
        self.assertEqual(rows, list(enumerate(rir)))
        self.assertEqual(bar.dc, 0)
        self.assertEqual(bar.addr, 0)
        # write-discipline oracle: only CTRL, FUSEADDR, DEBUGCTRL
        self.assertEqual({off - BASE for off, _ in bar.writes}, {0x0, 0x4, 0x60})
        # last two writes are the restore pair
        self.assertEqual(bar.writes[-2][0] - BASE, 0x60)
        self.assertEqual(bar.writes[-1][0] - BASE, 0x4)

    def test_ga10x_iff_end_address_passes_and_restores(self):
        # Live GA106 2026-12-03: the driver rests FUSEADDR at the IFF end
        # 575 (0x23f). The GA100 512 fallback aborted before any write.
        bar = FuseBar([0] * 8, [0] * 8, iff=0x023F_021E, addr=575)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            rows = self.mod.fuse_rir_read(bar, BASE)
        self.assertIn("RIR OK: 8 rows read", buf.getvalue())
        self.assertEqual(len(rows), 8)
        self.assertEqual(bar.addr, 575)

    def test_ada_832_row_iff_end_address_passes_and_restores(self):
        # AD102 rest state from the 8x RTX 4090 capture: IFF 0x033f02e3
        # (rows 0..0x33f = 832 rows), resting FUSEADDR 831.
        bar = FuseBar([0] * 8, [0] * 8, iff=0x033F_02E3, addr=831)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            rows = self.mod.fuse_rir_read(bar, BASE)
        self.assertIn("RIR OK: 8 rows read", buf.getvalue())
        self.assertEqual(len(rows), 8)
        self.assertEqual(bar.addr, 831)

    def test_one_past_iff_domain_aborts_with_zero_writes(self):
        bar = FuseBar([0] * 8, [0] * 8, iff=0x033F_02E3, addr=832)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            rows = self.mod.fuse_rir_read(bar, BASE)
        self.assertIsNone(rows)
        self.assertEqual(bar.writes, [])
        self.assertIn("832-row address cap (IFF domain)", buf.getvalue())

    def test_unreadable_iff_keeps_ga100_512_fallback(self):
        bar = FuseBar([0] * 8, [0] * 8, iff=0xBADF5040, addr=512)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            rows = self.mod.fuse_rir_read(bar, BASE)
        self.assertIsNone(rows)
        self.assertEqual(bar.writes, [])
        self.assertIn("512-row address cap (GA100 fallback)", buf.getvalue())

    def test_guard_failure_performs_zero_writes(self):
        bar = FuseBar([0] * 8, [0] * 8)
        bar.bad_ctrl = True
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            rows = self.mod.fuse_rir_read(bar, BASE)
        self.assertIsNone(rows)
        self.assertEqual(bar.writes, [])
        self.assertIn("RIR ABORT", buf.getvalue())

    def test_rwl_latch_failure_still_restores_gate(self):
        bar = FuseBar([0] * 8, [0] * 8, latch_rwl=False)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            rows = self.mod.fuse_rir_read(bar, BASE)
        self.assertIsNone(rows)
        self.assertEqual(bar.dc, 0)  # RWL cleared by the finally restore
        self.assertEqual(bar.addr, 0)
        self.assertIn("did not latch", buf.getvalue())

    def test_slot_decode_target_bit_and_mismatch(self):
        main = [0] * 8
        main[3] = 1 << 5
        # slot 1 (row 0 low half): en=1, data=1, abs bit 3*32+5 = 101
        rec = (101 << 2) | (1 << 1) | 1
        main_map = dict(enumerate(main))
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            self.mod._rir_report(main_map, [(0, rec)])
        out = buf.getvalue()
        self.assertIn("target bit matches", out)
        self.assertIn("active slots: 1/16", out)

        main_map[3] = 0
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            self.mod._rir_report(main_map, [(0, rec)])
        self.assertIn("TARGET BIT MISMATCH", buf.getvalue())


if __name__ == "__main__":
    unittest.main()
