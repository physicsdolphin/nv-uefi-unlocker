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

    def test_pascal_scan_1080ti_matrix_and_enum(self):
        mod = self.mod
        regs = {
            0x0000_0000: 0x1320_00A1,   # GP102 (GTX 1080 Ti)
            mod.PTOP_SCAL_NUM_GPCS: 6,
            mod.PTOP_SCAL_TPC_GPC: 5,
            mod.RING_ENUM_GPC: 6,
            0x0002_2438: 6,   # PTOP_SCAL_FBPS
            0x0002_2450: 2,   # PTOP_LTC_PER_FBP
            0x0002_2454: 12,  # PTOP_LTCS
            0x0002_1350: 0x0000_0000,   # OPT_GPC_DISABLE
            0x0002_1354: 0x0000_0021,   # OPT_TPC_DISABLE: GPC0.TPC0 + GPC1.TPC0
            0x0002_1230: 0x0000_0000,   # OPT_TPC_DISABLE_CP (not a defect flag)
            0x0002_15C8: 0x0000_0000,   # OPT_TPC_DEFECTIVE
            0x0002_1C1C: 0x0000_0000,   # STATUS_OPT_GPC
            0x0002_1C38: 0x0000_0001,   # STATUS_OPT_TPC_GPC(0)
            0x0002_1C3C: 0x0000_0001,   # STATUS_OPT_TPC_GPC(1)
        }
        bar = FakeBar(regs)
        _, out = capture_print(mod.pascal_scan, bar)
        self.assertIn("--- Pascal core TPC matrix (STATUS_OPT_TPC_GPC readback; read-only) ---", out)
        self.assertIn("TPC0  TPC1  TPC2  TPC3  TPC4   active", out)
        self.assertIn("GPC0  [OFF] [ ON] [ ON] [ ON] [ ON]", out)
        self.assertIn("GPC1  [OFF] [ ON] [ ON] [ ON] [ ON]", out)
        self.assertIn("GPC2  [ ON] [ ON] [ ON] [ ON] [ ON]", out)
        self.assertIn(
            "total: 28/30 TPC active = 28/30 SM "
            "(GP102: 6 GPC x 5 TPC x 1 SM; 1 TPC = 1 SM)",
            out,
        )
        self.assertIn("cuts: 2 fuse/OFF (yellow), 0 protected defect DEF", out)
        self.assertIn("OPT_TPC_DISABLE_CP is the CP-side mirror", out)
        self.assertIn(
            "PASCAL ENUM: ENUM_GPC=6 x PTOP TPC/GPC=5 -> grid 30 TPC / 30 SM, "
            "STATUS cuts -> active 28 TPC / 28 SM",
            out,
        )
        self.assertNotIn("0x0002100c", [f"{o:#010x}" for o in bar.reads])

    def test_pascal_tpc_matrix_builder_cases(self):
        mod = self.mod
        gp102 = mod.pascal_die_by_boot0(0x1320_00A1)
        gp104 = mod.pascal_die_by_boot0(0x1340_00A1)
        gp100 = mod.pascal_die_by_boot0(0x1300_00A1)
        gp107 = mod.pascal_die_by_boot0(0x1370_00A1)

        m = mod.build_pascal_tpc_matrix(gp104, [0, 0, 0x1F, 0], 0x34, 0)
        self.assertEqual(m["active_tpcs"], 15)
        self.assertEqual(m["active_sms"], 15)
        self.assertEqual(m["gpc_disabled_tpcs"], 5)
        self.assertEqual(m["fuse_off_tpcs"], 0)
        self.assertTrue(any(line.startswith("  GPC2  [OFF] [OFF] [OFF] [OFF] [OFF]")
                            for line in m["lines"]))
        self.assertTrue(any("0 TPC / 0 SM (GPC disabled)" in line for line in m["lines"]))

        m = mod.build_pascal_tpc_matrix(gp100, [0] * 6, 0, 0)
        self.assertEqual((m["active_tpcs"], m["active_sms"]), (30, 60))
        self.assertIn("total: 30/30 TPC active = 60/60 SM "
                      "(GP100: 6 GPC x 5 TPC x 2 SM; 1 TPC = 2 SM)", "\n".join(m["lines"]))

        # OPT_TPC_DEFECTIVE packs 3 bits per GPC on GP107/GP108 (PR #653,
        # gp107 dev_fuse.h OPT_TPC_DEFECTIVE_DATA[5:0]): GPC1's TPC0 defect
        # bit is 1<<3, not the old 5-bit slot's 1<<5.
        m = mod.build_pascal_tpc_matrix(gp107, [0, 1], 0, 1 << 3)
        self.assertEqual(m["defect_tpcs"], 1)
        self.assertTrue(any(line.startswith("  GPC1  [DEF] [ ON] [ ON]")
                            for line in m["lines"]))

        m = mod.build_pascal_tpc_matrix(gp102, [1, 0, 0, 0, 0, 0], 0, 1)
        self.assertEqual((m["defect_tpcs"], m["fuse_off_tpcs"]), (1, 0))
        self.assertTrue(any(line.startswith("  GPC0  [DEF] [ ON]")
                            for line in m["lines"]))

        m = mod.build_pascal_tpc_matrix(gp102, [0xBADF_1100] + [0] * 5, 0, 0)
        self.assertEqual((m["bad_gpcs"], m["active_tpcs"]), (1, 25))
        self.assertTrue(any(line.startswith("  GPC0  [?? ] [?? ]") and line.endswith(" unreadable")
                            for line in m["lines"]))

        m = mod.build_pascal_tpc_matrix(gp102, [1] + [0] * 5, 0, 0xBADF_1100)
        self.assertEqual((m["unknown_prot_tpcs"], m["fuse_off_tpcs"]), (1, 0))
        text = "\n".join(m["lines"])
        self.assertIn("[DEF map n/a]", text)
        self.assertIn("unreadable OPT_TPC_DEFECTIVE", text)

        self.assertIsNone(mod.build_pascal_tpc_matrix(gp102, [0] * 6, 0xBADF_5040, 0))

    def test_report_pascal_branch_is_read_only(self):
        mod = self.mod
        bar = FakeBar({0x0000_0000: 0x1340_00A1})
        ret, out = capture_print(mod.report, bar)
        self.assertIsNone(ret)
        self.assertIn("Pascal/10-series scan only", out)
        self.assertIn("  --- core/debug block ---", out)
        self.assertIn("0x00000000= 0x134000a1", out)
        self.assertIn("--- Pascal/10-series full scan", out)
        self.assertIn("PASCAL FUSE SUMMARY: entries=704 read=703", out)
        self.assertLess(out.find("  --- core/debug block ---"),
                        out.find("--- Pascal/10-series full scan"))
        self.assertLess(out.find("--- Pascal/10-series full scan"),
                        out.find("Pascal/10-series scan only"))
        self.assertFalse(hasattr(bar, "wr"))

    def test_maxwell_fuse_window_is_raw_21000_page(self):
        mod = self.mod
        self.assertEqual(mod.fuse_window_base("maxwell"), 0x21000)
        self.assertEqual(mod.fuse_window_base("maxwell2"), 0x21000)
        bar = FakeBar({
            0x0000_0000: 0x1100_00A1,   # GM200 die
            0x0002_1000: 0xC004_0000,
            0x0002_1040: 1,
            0x0002_1FFC: 0x1234_5678,
        })
        hits, out = capture_print(mod.dump_fuse_window, bar, "maxwell")
        self.assertIn("0x00021000..0x00021fff", out)
        self.assertIn("RAW sweep", out)
        self.assertIn("Pascal catalog names do NOT apply", out)
        self.assertNotIn(0x0002_100C, bar.reads)
        self.assertTrue(all(0x21000 <= off <= 0x21FFC for off in bar.reads))
        self.assertTrue(any(off == 0x21040 and v == 1 for off, v in hits))
        self.assertTrue(any(off == 0x21FFC and v == 0x1234_5678 for off, v in hits))
        self.assertIn("summary: 3/1023 nonzero", out)
        hits2, out2 = capture_print(mod.dump_fuse_window, bar, "maxwell2")
        self.assertEqual(hits2, hits)
        self.assertIn("RAW sweep", out2)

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

    def test_gp100_reads_all_eight_fbp_rop_l2_slots(self):
        mod = self.mod
        # Dual-die PH402 SKU 200 (05:00.0): GP100 24/30 TPC = 48/60 SM, 8/8 FBPs active
        regs = {
            0x0000_0000: 0x1300_00A1,
            mod.PTOP_SCAL_NUM_GPCS: 6,
            mod.PTOP_SCAL_TPC_GPC: 5,
            0x0002_2438: 8,  # PTOP_SCAL_FBPS
            mod.RING_ENUM_GPC: 6,
            0x0002_1C1C: 0,
            0x0002_1C38: 0x18,
            0x0002_1C3C: 0x01,
            0x0002_1C40: 0x01,
            0x0002_1C44: 0x01,
            0x0002_1C48: 0x00,
            0x0002_1C4C: 0x02,
            0x0002_1D88: 0x00,  # FBP6
            0x0002_1D8C: 0x03,  # FBP7 sentinel to verify readback
        }
        bar = FakeBar(regs)
        _, out = capture_print(mod.pascal_scan, bar)
        self.assertIn("STATUS_OPT_ROP_L2_FBP[0..7]:", out)
        self.assertIn("0x00000003", out)
        self.assertIn("total: 24/30 TPC active = 48/60 SM", out)
        self.assertIn(0x0002_1D88, bar.reads)
        self.assertIn(0x0002_1D8C, bar.reads)

        # GP104 keeps the 6-slot array output for backward compatibility
        bar104 = FakeBar({0x0000_0000: 0x1340_00A1, 0x0002_2438: 4})
        _, out104 = capture_print(mod.pascal_scan, bar104)
        self.assertIn("STATUS_OPT_ROP_L2_FBP[0..5]:", out104)
        self.assertNotIn("STATUS_OPT_ROP_L2_FBP[0..7]:", out104)

    def test_bdf_matches_multi_gpu_isolation(self):
        fn = self.mod.bdf_matches
        # Exact full BDF and case-insensitive match
        self.assertTrue(fn("0000:05:00.0", "0000:05:00.0"))
        self.assertTrue(fn("0000:0A:00.0", "0000:0a:00.0"))
        # Short bus:dev.fn match
        self.assertTrue(fn("0000:05:00.0", "05:00.0"))
        # Must NOT fan out across sibling GPUs sharing dev.fn 00.0
        self.assertFalse(fn("0000:06:00.0", "0000:05:00.0"))
        self.assertFalse(fn("0000:83:00.0", "0000:05:00.0"))
        self.assertFalse(fn("0000:06:00.0", "05:00.0"))
        # Must reject bare dev.fn and partial bus suffix
        self.assertFalse(fn("0000:05:00.0", "00.0"))
        self.assertFalse(fn("0000:15:00.0", "5:00.0"))
        self.assertFalse(fn("0000:05:00.0", ""))


if __name__ == "__main__":
    unittest.main()
