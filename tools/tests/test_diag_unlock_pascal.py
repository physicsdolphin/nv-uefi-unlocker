# SPDX-License-Identifier: GPL-2.0-only
"""Offline tests for the read-only Pascal/10-series scan in diag-unlock.py."""

import contextlib
import importlib.util
import io
from pathlib import Path
import unittest


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock_pascal", TOOL_PATH)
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


class PascalScanTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_catalog_has_704_entries_and_write_only_entry(self):
        rows = self.mod._pascal_fuse_entries()
        self.assertEqual(len(rows), 704)
        self.assertEqual(len({r[0] for r in rows}), 704)
        self.assertEqual(rows[0], (0x21000, "RW-4R", "NV_FUSE_FUSECTRL"))
        self.assertEqual(rows[-1][0], 0x21F54)
        self.assertIn((0x2100C, "-W-4R", "NV_FUSE_FUSEWDATA"), rows)
        self.assertEqual(
            sum(1 for _, _, name in rows if self.mod._pascal_fuse_redacted(name)),
            6,
        )

    def test_gp10x_die_geometry(self):
        mod = self.mod
        gp104 = mod.pascal_die_by_boot0(0x1340_00A1)
        self.assertEqual(gp104["name"], "GP104")
        self.assertEqual(sum(gp104["widths"]), 20)
        self.assertEqual(gp104["sm_per_tpc"], 1)
        gp107 = mod.pascal_die_by_boot0(0x1370_00A1)
        self.assertEqual(gp107["name"], "GP107")
        self.assertEqual(sum(gp107["widths"]), 6)
        self.assertEqual(gp107["sm_per_tpc"], 1)
        gp100 = mod.pascal_die_by_boot0(0x1300_00A1)
        self.assertEqual(gp100["sm_per_tpc"], 2)
        self.assertIsNone(mod.pascal_die_by_boot0(0x1660_00A1))

    def test_badf_poison_and_pascal_plm_decode(self):
        mod = self.mod
        self.assertEqual(mod.pascal_badf_tag(0xBADF_5108), "KEY_READ_PROTECT")
        self.assertEqual(mod.pascal_badf_tag(0xBADF_510C), "SPEEDO_IDDQ_READ_PROTECT")
        self.assertEqual(mod.pascal_badf_tag(0xBADF_5040), "PRIV_VIOLATION")
        self.assertIn("read L0/L1/L2, write none",
                      mod._pascal_plm_note(0x8F))
        self.assertIn("read L0/L1/L2, write L2",
                      mod._pascal_plm_note(0xCF))
        self.assertIn("read none, write none",
                      mod._pascal_plm_note(0x88))

    def test_pascal_scan_full_catalog_redaction_and_read_only(self):
        mod = self.mod
        regs = {
            0x0000_0000: 0x1340_00A1,
            mod.PTOP_SCAL_NUM_GPCS: 4,
            mod.PTOP_SCAL_TPC_GPC: 5,
            mod.RING_ENUM_GPC: 3,
            0x0002_1040: 0x0000_0001,   # EN_SW_OVERRIDE
            0x0040_9650: 0x0000_008F,   # FECS_OVR_PLM
            0x0002_1350: 0x0000_0004,   # OPT_GPC_DISABLE
            0x0002_1C1C: 0x0000_0034,   # STATUS_OPT_GPC
            0x0002_1210: 0xDEAD_BEEF,   # OPT_PRIV_SFK_0 (must be redacted)
            0x0002_12EC: 0xBADF_5108,   # OPT_PRIV_PDK_KEY_0
        }
        bar = FakeBar(regs)
        _, out = capture_print(mod.pascal_scan, bar)
        self.assertIn("PASCAL DIE GP104: 4 GPC x 5 TPC x 1 SM = 20 TPC / 20 SM full die", out)
        self.assertIn("PASCAL ENUM: ENUM_GPC=3 x PTOP TPC/GPC=5 -> active 15 TPC / 15 SM", out)
        self.assertIn("FECS_OVR_PLM", out)
        self.assertIn("read L0/L1/L2, write none", out)  # 0x8f
        self.assertIn("FUSEWDATA", out)
        self.assertIn("<write-only: not read>", out)
        self.assertNotIn("0x0002100c", [f"{o:#010x}" for o in bar.reads])
        self.assertIn("OPT_PRIV_SFK_0", out)
        self.assertIn("<redacted>", out)
        self.assertNotIn("deadbeef", out.lower())
        self.assertIn("0xbadf5108 [KEY_READ_PROTECT]", out)
        self.assertIn(
            "PASCAL FUSE SUMMARY: entries=704 read=703 write_only=1 redacted=6",
            out,
        )
        self.assertIn("poison_key=1 poison_speedo_iddq=0", out)
        self.assertIn("OPT_*_DEFECTIVE=0 is NOT a hardware-health proof", out)

    def test_report_pascal_branch_is_read_only(self):
        mod = self.mod
        bar = FakeBar({0x0000_0000: 0x1340_00A1})
        ret, out = capture_print(mod.report, bar)
        self.assertIsNone(ret)
        self.assertIn("Pascal/10-series scan only", out)
        self.assertIn("--- Pascal/10-series full scan", out)
        self.assertIn("PASCAL FUSE SUMMARY: entries=704 read=703", out)
        self.assertFalse(hasattr(bar, "wr"))

    def test_pascal_fuse_window_covers_block_and_skips_write_only(self):
        mod = self.mod
        self.assertEqual(mod.fuse_window_base("pascal"), 0x21000)
        bar = FakeBar({
            0x0000_0000: 0x1340_00A1,
            0x0002_1000: 0xC004_0000,
            0x0002_1040: 1,
            0x0002_1300: 0xBADF_5108,
        })
        hits, out = capture_print(mod.dump_fuse_window, bar, "pascal")
        self.assertIn("0x00021000..0x00021f57", out)
        self.assertIn("0x2100c FUSEWDATA is write-only and is not read", out)
        self.assertNotIn(0x0002_100C, bar.reads)
        self.assertTrue(any(off == 0x21040 and v == 1 for off, v in hits))
        self.assertTrue(any(off == 0x21300 and v == 0xBADF_5108 for off, v in hits))
        self.assertIn("summary: 3/981 nonzero", out)


if __name__ == "__main__":
    unittest.main()
