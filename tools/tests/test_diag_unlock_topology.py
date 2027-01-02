# SPDX-License-Identifier: GPL-2.0-only
"""Offline tests for the diag-unlock.py read-only topology block (ssdiag
0.9.0 parity): GR_TOPO/PTOP/PRI ringmaster decodes, GPC/TPC cross-checks,
T10-style GPC-count conflict warnings, badf bucketing and default output."""

import contextlib
import importlib.util
import io
from pathlib import Path
from types import SimpleNamespace
import unittest


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock_topology", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class FakeBar:
    def __init__(self, regs):
        self.regs = regs

    def rd(self, off):
        return self.regs.get(off, 0)


class BadfBar:
    def __init__(self, value=0xBADF_5040):
        self.value = value

    def rd(self, off):
        return self.value


def capture_print(fn, *args):
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        fn(*args)
    return buf.getvalue()


class TopologyTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_tu102_clean_analyze_and_cross_checks(self):
        mod = self.mod
        boot0 = 0x1620_00A1
        regs = {
            0x0000_0000: boot0,
            mod.GR_TOPO_UNITS: 0x0B06_0006,  # gpc=6 rop=6 fbio=11 byte1=0
            mod.PTOP_SCAL_NUM_GPCS: 6,
            mod.PTOP_SCAL_TPC_GPC: 6,
            mod.TURING_STATUS_OPT_GPC: 0,
            mod.TURING_OPT_GPC_DISABLE: 0,
            mod.TURING_OPT_GPC_DEFECTIVE: 0,
            mod.RING_ENUM_GPC: 6,
            mod.RING_ENUM_FBP: 11,
            mod.RING_ENUM_LTC: 16,
            mod.RING_ENUM_SYS: 0x0010_0001,
            mod.RING_GLOBAL_CTL: 0,
            mod.RING_COMMAND: 0,
            mod.RING_START_RESULTS: 1,
            mod.RING_INTERRUPT_STATUS0: 0,
            mod.RING_INTERRUPT_STATUS1: 0,
            mod.RING_PRIV_LEVEL_MASK: 0xFFFF_FF8F,
            mod.RING_RESET_PLM: 0xFFFF_FF8F,
            mod.RING_DEBUG: 0,
        }
        for g in range(6):
            regs[mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE * g] = 0x0004_0006
            regs[mod.GR_GPC_RED_SWITCH_BASE + mod.GR_GPC_UNIT_STRIDE * g] = 0x0000_0220
            regs[mod.GR_GPC_MYINDEX_BASE + mod.GR_GPC_UNIT_STRIDE * g] = g
            regs[mod.TURING_STATUS_OPT_TPC_GPC0 + 4 * g] = 0
        bar = FakeBar(regs)
        rep = mod.analyze_topology(bar, boot0, "turing")
        self.assertEqual(rep["geometry"]["label"], "TU102")
        self.assertEqual(rep["geometry"]["full_gpcs"], 6)
        self.assertEqual(rep["gr_gpc_count"], 6)
        self.assertEqual(rep["gr_rop_partitions"], 6)
        self.assertEqual(rep["gr_fbio_slots"], 11)
        self.assertEqual(rep["gr_byte1"], 0)
        self.assertEqual(rep["expected_active_gpc"], 6)
        self.assertEqual(rep["gr_tpc_sum"], 36)
        self.assertEqual(rep["status_active_tpcs"], 36)
        self.assertEqual(rep["ring"]["enum_gpc"], 6)
        self.assertEqual(rep["gr_units"][0]["power_gpc"], True)
        self.assertEqual(rep["gr_units"][0]["enable_gpc"], True)
        self.assertEqual(rep["gr_units"][0]["pause_gpc"], False)
        self.assertEqual(rep["gr_units"][0]["myindex_raw"], 0)
        self.assertEqual(rep["warnings"], [])
        self.assertEqual(rep["notes"], [])

        out = capture_print(mod.print_topology, bar, boot0, "turing")
        self.assertIn("--- topology (GR_TOPO / PTOP / PRI ringmaster; read-only) ---", out)
        self.assertIn(
            "GR_TOPO_409604 0x00409604 = 0x0b060006 "
            "(gpc_count=6 bits[4:0], rop_partitions=6 bits[20:16], "
            "fbio_slots=11 byte3, byte1=0x00 raw; "
            "anchors 06030005/08040003/08040006)", out)
        self.assertIn(
            "STATUS_OPT_GPC 0x00021c1c = 0x00000000 disabled_mask=0x0 "
            "active_mask=0x3f active_gpc=6/6 (full-die slots)", out)
        self.assertIn("RING_ENUM_GPC 0x00120078 = 0x00000006 count=6", out)
        self.assertIn("RING_ENUM_FBP 0x00120074 = 0x0000000b count=11", out)
        self.assertIn("0x001200a4 = 0xffffff8f read_prot=0xf write_prot=0x8", out)
        self.assertIn("GPC_RS_MAP 0x001200c0..0x001200ec (12 entries): "
                      "nonzero=0/12 (all zero)", out)
        self.assertIn("GR_UNIT_TPC sum=36 (readable 6/6 GPCs)  "
                      "STATUS_OPT_TPC_GPC active=36/36 (MATCH)", out)
        self.assertIn("GR_GPC_WINDOW 0x00502608+0x8000*g", out)
        self.assertIn("GPC0  UNITS 0x00502608=0x00040006 tpc=6 w4=4", out)
        self.assertIn("RED_SWITCH 0x00502614=0x00000220 "
                      "PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1", out)
        self.assertIn("MYINDEX/GPCID 0x00502618=0x00000000", out)
        self.assertIn("TOPO CHECK: GR/PTOP/ring/status GPC counts and "
                      "GR-unit/status TPC counts consistent", out)

    def test_tu102_t10_gpc_count_conflict_warnings(self):
        mod = self.mod
        boot0 = 0x1620_00A1
        regs = {
            0x0000_0000: boot0,
            mod.GR_TOPO_UNITS: 0x0B06_0005,  # gpc=5 rop=6 fbio=11
            mod.PTOP_SCAL_NUM_GPCS: 6,
            mod.PTOP_SCAL_TPC_GPC: 6,
            mod.TURING_STATUS_OPT_GPC: 0,  # cleared -> active expected = 6
            mod.TURING_OPT_GPC_DISABLE: 1,  # raw fuse GPC0 disable
            mod.TURING_OPT_GPC_DEFECTIVE: 0,
            mod.RING_ENUM_GPC: 5,
            mod.RING_ENUM_FBP: 11,
            mod.RING_ENUM_LTC: 16,
            mod.RING_ENUM_SYS: 0x0010_0001,
            mod.RING_GLOBAL_CTL: 0,
            mod.RING_COMMAND: 0,
            mod.RING_START_RESULTS: 1,
            mod.RING_INTERRUPT_STATUS0: 0,
            mod.RING_INTERRUPT_STATUS1: 0,
            mod.RING_PRIV_LEVEL_MASK: 0xFFFF_FF8F,
            mod.RING_RESET_PLM: 0xFFFF_FF8F,
            mod.RING_DEBUG: 0,
            mod.GR_GPC_UNIT_BASE: 0x0004_0000,  # GPC0 TPC_COUNT=0
            mod.GR_GPC_RED_SWITCH_BASE: 0,  # GPC0 not powered/enabled
            mod.GR_GPC_MYINDEX_BASE: 0,
            mod.TURING_STATUS_OPT_TPC_GPC0: 0x3F,  # GPC0 all TPC off
        }
        for g in range(1, 6):
            regs[mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE * g] = 0x0004_0006
            regs[mod.GR_GPC_RED_SWITCH_BASE + mod.GR_GPC_UNIT_STRIDE * g] = 0x0000_0220
            regs[mod.GR_GPC_MYINDEX_BASE + mod.GR_GPC_UNIT_STRIDE * g] = g
            regs[mod.TURING_STATUS_OPT_TPC_GPC0 + 4 * g] = 0
        bar = FakeBar(regs)
        rep = mod.analyze_topology(bar, boot0, "turing")
        self.assertEqual(rep["gr_gpc_count"], 5)
        self.assertEqual(rep["expected_active_gpc"], 6)
        self.assertEqual(rep["opt_gpc_disable_raw"], 1)
        self.assertEqual(rep["gr_tpc_sum"], 30)
        self.assertEqual(rep["status_active_tpcs"], 30)
        self.assertTrue(any(
            "GR gpc_count=5 != PTOP full-die GPC count (0x22430)=6" in w
            for w in rep["warnings"]))
        self.assertTrue(any(
            "GR gpc_count=5 != STATUS_OPT_GPC active GPC count=6/6" in w
            for w in rep["warnings"]))
        self.assertTrue(any(
            "RING_ENUM_GPC (0x120078)=5 != STATUS_OPT_GPC active GPC count=6/6" in w
            for w in rep["warnings"]))
        self.assertTrue(any("GR unit GPC0 TPC_COUNT=0" in w for w in rep["warnings"]))
        self.assertTrue(any("GPC0 RED_SWITCH" in w and "POWER_GPC=0 ENABLE_GPC=0" in w
                            for w in rep["warnings"]))
        self.assertEqual(rep["gr_units"][0]["power_gpc"], False)
        self.assertEqual(rep["gr_units"][0]["enable_gpc"], False)
        self.assertEqual(rep["gr_units"][1]["power_gpc"], True)
        self.assertTrue(any(
            "GR gpc_count=5 and RING_ENUM_GPC=5 agree" in n for n in rep["notes"]))
        out = capture_print(mod.print_topology, bar, boot0, "turing")
        self.assertIn("TOPO WARN: GR gpc_count=5 != PTOP full-die GPC count (0x22430)=6", out)
        self.assertIn("TOPO WARN: GR unit GPC0 TPC_COUNT=0", out)
        self.assertIn("TOPO WARN: GPC0 RED_SWITCH", out)
        self.assertIn("TOPO NOTE: GR gpc_count=5 and RING_ENUM_GPC=5 agree", out)

    def test_tu102_t10_dense_gr_units_map_active_gpcs(self):
        # Sample T10 #1: GPC4 whole disabled (STATUS_OPT_GPC=0x10), active
        # physical GPCs 0,1,2,3,5; dense GR units 0..4 map to 5,5,6,6,6.
        mod = self.mod
        boot0 = 0x1620_00A1
        regs = {
            0x0000_0000: boot0,
            mod.GR_TOPO_UNITS: 0x0804_0005,
            mod.PTOP_SCAL_NUM_GPCS: 6,
            mod.PTOP_SCAL_TPC_GPC: 6,
            mod.TURING_STATUS_OPT_GPC: 0x10,
            0x0002_1350: 0x10,  # OPT_GPC_DISABLE (correct Turing address)
            0x0002_15C4: 0,     # OPT_GPC_DEFECTIVE
            mod.RING_ENUM_GPC: 5,
            mod.RING_ENUM_FBP: 8,
            mod.RING_ENUM_LTC: 16,
            mod.RING_ENUM_SYS: 0x0010_0001,
            mod.RING_GLOBAL_CTL: 0,
            mod.RING_COMMAND: 0,
            mod.RING_START_RESULTS: 1,
            mod.RING_INTERRUPT_STATUS0: 0,
            mod.RING_INTERRUPT_STATUS1: 0,
            mod.RING_PRIV_LEVEL_MASK: 0xFFFF_FF8F,
            mod.RING_RESET_PLM: 0xFFFF_FF8F,
            mod.RING_DEBUG: 0,
            mod.TURING_STATUS_OPT_TPC_GPC0: 0x08,       # GPC0.TPC3 DEF
            mod.TURING_STATUS_OPT_TPC_GPC0 + 4: 0x01,   # GPC1.TPC0 OFF
            mod.TURING_STATUS_OPT_TPC_GPC0 + 8: 0,
            mod.TURING_STATUS_OPT_TPC_GPC0 + 12: 0,
            mod.TURING_STATUS_OPT_TPC_GPC0 + 16: 0x3F,  # GPC4 row all off
            mod.TURING_STATUS_OPT_TPC_GPC0 + 20: 0,
            mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE * 5: 0xBADF_2025,
        }
        for unit, count in enumerate([5, 5, 6, 6, 6]):
            regs[mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE * unit] = 0x0004_0000 | count
            regs[mod.GR_GPC_RED_SWITCH_BASE + mod.GR_GPC_UNIT_STRIDE * unit] = 0x0000_0220
            regs[mod.GR_GPC_MYINDEX_BASE + mod.GR_GPC_UNIT_STRIDE * unit] = [0, 1, 2, 3, 5][unit]
        bar = FakeBar(regs)
        rep = mod.analyze_topology(bar, boot0, "turing")
        self.assertEqual(rep["opt_gpc_disable_addr"], 0x0002_1350)
        self.assertEqual(rep["opt_gpc_defective_addr"], 0x0002_15C4)
        self.assertEqual(rep["opt_gpc_disable_raw"], 0x10)
        self.assertEqual(rep["status_active_mask"], 0x2F)
        self.assertEqual(rep["expected_active_gpc"], 5)
        self.assertEqual(len(rep["gr_units"]), 5)
        self.assertEqual([u["gpc"] for u in rep["gr_units"]], [0, 1, 2, 3, 5])
        self.assertEqual(rep["gr_tpc_sum"], 28)
        self.assertEqual(rep["status_active_tpcs"], 28)
        self.assertEqual(rep["warnings"], [])
        self.assertTrue(any(
            "GR_GPC_WINDOW units are dense over active GPCs (0..5)" in n
            and "active_mask=0x2f" in n and "unit4->GPC5" in n
            for n in rep["notes"]))
        self.assertTrue(any(
            "GR gpc_count=5 matches STATUS_OPT_GPC active GPC count=5/6" in n
            for n in rep["notes"]))
        out = capture_print(mod.print_topology, bar, boot0, "turing")
        self.assertIn("OPT_GPC_DISABLE 0x00021350 = 0x00000010", out)
        self.assertIn("OPT_GPC_DEFECTIVE 0x000215c4 = 0x00000000", out)
        self.assertIn("unit4->GPC5", out)

    def test_tu102_t10_gpc0_disabled_maps_units_1_to_5(self):
        # Sample T10 #3: GPC0 whole disabled, active physical GPCs 1..5.
        mod = self.mod
        boot0 = 0x1620_00A1
        regs = {
            0x0000_0000: boot0,
            mod.GR_TOPO_UNITS: 0x0804_0005,
            mod.PTOP_SCAL_NUM_GPCS: 6,
            mod.PTOP_SCAL_TPC_GPC: 6,
            mod.TURING_STATUS_OPT_GPC: 0x01,
            mod.TURING_OPT_GPC_DISABLE: 0x01,
            mod.TURING_OPT_GPC_DEFECTIVE: 0,
            mod.RING_ENUM_GPC: 5,
            mod.RING_ENUM_FBP: 8,
            mod.RING_ENUM_LTC: 16,
            mod.RING_ENUM_SYS: 0x0010_0001,
            mod.RING_GLOBAL_CTL: 0,
            mod.RING_COMMAND: 0,
            mod.RING_START_RESULTS: 1,
            mod.RING_INTERRUPT_STATUS0: 0,
            mod.RING_INTERRUPT_STATUS1: 0,
            mod.RING_PRIV_LEVEL_MASK: 0xFFFF_FF8F,
            mod.RING_RESET_PLM: 0xFFFF_FF8F,
            mod.RING_DEBUG: 0,
            mod.TURING_STATUS_OPT_TPC_GPC0: 0x3F,
            mod.TURING_STATUS_OPT_TPC_GPC0 + 4: 0x01,
            mod.TURING_STATUS_OPT_TPC_GPC0 + 8: 0x01,
            mod.TURING_STATUS_OPT_TPC_GPC0 + 12: 0,
            mod.TURING_STATUS_OPT_TPC_GPC0 + 16: 0,
            mod.TURING_STATUS_OPT_TPC_GPC0 + 20: 0,
        }
        for unit, count in enumerate([5, 5, 6, 6, 6]):
            regs[mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE * unit] = 0x0004_0000 | count
            regs[mod.GR_GPC_RED_SWITCH_BASE + mod.GR_GPC_UNIT_STRIDE * unit] = 0x0000_0220
            regs[mod.GR_GPC_MYINDEX_BASE + mod.GR_GPC_UNIT_STRIDE * unit] = [1, 2, 3, 4, 5][unit]
        bar = FakeBar(regs)
        rep = mod.analyze_topology(bar, boot0, "turing")
        self.assertEqual(len(rep["gr_units"]), 5)
        self.assertEqual([u["gpc"] for u in rep["gr_units"]], [1, 2, 3, 4, 5])
        self.assertEqual(rep["gr_tpc_sum"], 28)
        self.assertEqual(rep["status_active_tpcs"], 28)
        self.assertEqual(rep["warnings"], [])
        self.assertTrue(any(
            "GR_GPC_WINDOW units are dense over active GPCs (0..5)" in n
            and "unit0->GPC1" in n and "unit4->GPC5" in n
            for n in rep["notes"]))
        out = capture_print(mod.print_topology, bar, boot0, "turing")
        self.assertIn("unit0->GPC1", out)

    def test_ampere_tpc_comparison_checks_each_gpc(self):
        mod = self.mod

        def report(boot0, disabled, status, units):
            # 限定拓扑读取范围，未列出的寄存器直接报错。
            regs = {
                mod.PTOP_SCAL_NUM_GPCS: len(status),
                mod.PTOP_SCAL_TPC_GPC: mod.die_by_boot0(boot0)["widths"][0],
                mod.GR_TOPO_UNITS: len(units),
                mod.AMPADA_STATUS_OPT_GPC: disabled,
                mod.OPT_GPC_DISABLE: disabled & ((1 << len(status)) - 1),
                mod.OPT_GPC_DEFECTIVE: 0,
                mod.RING_ENUM_GPC: len(units),
                mod.RING_START_RESULTS: 1,
            }
            for addr in (mod.RING_COMMAND, mod.RING_INTERRUPT_STATUS0,
                         mod.RING_INTERRUPT_STATUS1, mod.RING_GLOBAL_CTL,
                         mod.RING_DEBUG, mod.RING_ENUM_LTC, mod.RING_ENUM_SYS,
                         mod.RING_ENUM_FBP, mod.RING_RESET_PLM, mod.RING_PRIV_LEVEL_MASK):
                regs[addr] = 0
            for i in range(mod.GPC_RS_MAP_COUNT):
                regs[mod.GPC_RS_MAP_BASE + 4 * i] = 0
            for gpc, word in enumerate(status):
                if not (disabled & (1 << gpc)):
                    regs[mod.TPC_STATUS_BASE + 4 * gpc] = word
            for unit, count in enumerate(units):
                offset = mod.GR_GPC_UNIT_STRIDE * unit
                regs[mod.GR_GPC_UNIT_BASE + offset] = count
                regs[mod.GR_GPC_RED_SWITCH_BASE + offset] = 0x0A20
                regs[mod.GR_GPC_MYINDEX_BASE + offset] = unit * 0x101
            bar = SimpleNamespace(rd=regs.__getitem__)
            return capture_print(mod.print_topology, bar, boot0, "ampere")

        # #421 GA102 的 GPC2、GPC5 各差一个 TPC，方向相反，总数相同。
        status = [0x3F, 1, 0, 0, 0, 8, 0]
        out = report(0xB720_00A1, 1, status, [5, 5, 6, 6, 6, 6])
        self.assertIn("GR unit GPC2 TPC_COUNT=5 != STATUS_OPT_TPC_GPC active=6", out)
        self.assertIn("GR unit GPC5 TPC_COUNT=6 != STATUS_OPT_TPC_GPC active=5", out)
        self.assertIn("active=34/42 (SUM MATCH, PER-GPC MISMATCH)", out)

        # #482 GA104 原始计数和模拟的互换、总数变化及两种缺失读数。
        status = [0x3F, 0x3F, 0x31, 0x31, 0x30, 0x30]
        for units, verdict in (
                ([3, 3, 4, 4], "MATCH"),
                ([4, 3, 3, 4], "SUM MATCH, PER-GPC MISMATCH"),
                ([4, 3, 4, 4], "MISMATCH"),
                ([4, 3, 3, 0xFFFF_FFFF], "SKIPPED")):
            with self.subTest(units=units):
                out = report(0xB740_00A1, 0x43, status, units)
                self.assertIn(f"active=14/24 ({verdict})", out)
        status[5] = 0xBADF_5040
        out = report(0xB740_00A1, 0x43, status, [4, 3, 3, 4])
        self.assertIn("active=10/24 (partial) (SKIPPED)", out)

    def test_gpc_window_buckets_badf_fields(self):
        mod = self.mod
        boot0 = 0x1620_00A1
        regs = {
            0x0000_0000: boot0,
            mod.GR_TOPO_UNITS: 0x0B06_0006,
            mod.PTOP_SCAL_NUM_GPCS: 6,
            mod.PTOP_SCAL_TPC_GPC: 6,
            mod.TURING_STATUS_OPT_GPC: 0,
            mod.TURING_OPT_GPC_DISABLE: 0,
            mod.TURING_OPT_GPC_DEFECTIVE: 0,
            mod.RING_ENUM_GPC: 6,
            mod.RING_START_RESULTS: 1,
            mod.GR_GPC_RED_SWITCH_BASE: 0xBADF_5040,
            mod.GR_GPC_MYINDEX_BASE: 0xFFFF_FFFF,
        }
        for g in range(6):
            regs[mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE * g] = 0x0004_0006
            regs[mod.TURING_STATUS_OPT_TPC_GPC0 + 4 * g] = 0
            if g != 0:
                regs[mod.GR_GPC_RED_SWITCH_BASE + mod.GR_GPC_UNIT_STRIDE * g] = 0x0000_0220
                regs[mod.GR_GPC_MYINDEX_BASE + mod.GR_GPC_UNIT_STRIDE * g] = g
        bar = FakeBar(regs)
        rep = mod.analyze_topology(bar, boot0, "turing")
        self.assertFalse(rep["gr_units"][0]["red_switch_readable"])
        self.assertFalse(rep["gr_units"][0]["myindex_readable"])
        self.assertTrue(rep["gr_units"][1]["red_switch_readable"])
        self.assertTrue(any(
            "GPC0 RED_SWITCH 0x00502614 unreadable [PRIV_VIOLATION]" in w
            for w in rep["warnings"]))
        self.assertTrue(any(
            "GPC0 MYINDEX/GPCID 0x00502618 unreadable [ALL_ONES_UNREADABLE]" in w
            for w in rep["warnings"]))
        out = capture_print(mod.print_topology, bar, boot0, "turing")
        self.assertIn("GPC0  UNITS 0x00502608=0x00040006 tpc=6 w4=4", out)
        self.assertIn("RED_SWITCH 0x00502614=0xbadf5040 [PRIV_VIOLATION]", out)
        self.assertIn("STATUS_OPT_TPC_GPC active=36/36 (MATCH)", out)

    def test_unknown_die_uses_ptop_and_badf_renders_safely(self):
        mod = self.mod
        boot0 = 0x1230_00A1
        regs = {
            0x0000_0000: boot0,
            mod.GR_TOPO_UNITS: 0x0805_0004,
            mod.PTOP_SCAL_NUM_GPCS: 4,
            mod.PTOP_SCAL_TPC_GPC: 5,
            mod.RING_ENUM_GPC: 4,
            mod.RING_START_RESULTS: 1,
        }
        for g in range(4):
            regs[mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE * g] = 0x0004_0005
            regs[mod.GR_GPC_RED_SWITCH_BASE + mod.GR_GPC_UNIT_STRIDE * g] = 0x0000_0220
            regs[mod.GR_GPC_MYINDEX_BASE + mod.GR_GPC_UNIT_STRIDE * g] = g
        bar = FakeBar(regs)
        rep = mod.analyze_topology(bar, boot0, "unknown")
        self.assertEqual(rep["geometry"]["source"], "PTOP")
        self.assertEqual(rep["geometry"]["widths"], (5, 5, 5, 5))
        self.assertIsNone(rep["status_gpc_addr"])
        self.assertIsNone(rep["expected_active_gpc"])
        self.assertEqual(rep["gr_tpc_sum"], 20)
        self.assertIsNone(rep["status_active_tpcs"])
        self.assertTrue(any("STATUS_OPT_GPC address not mapped" in n
                            for n in rep["notes"]))
        self.assertEqual(rep["warnings"], [])
        out = capture_print(mod.print_topology, bar, boot0, "unknown")
        self.assertIn("DIE topology: die-0x123 = 4 GPC x 5 TPC x 2 SM "
                      "(4 GPC slots; source=PTOP)", out)
        self.assertIn("STATUS_OPT_GPC: address not mapped for family unmapped", out)

        # All-badf words must bucket instead of decoding nonsense.
        rep = mod.analyze_topology(BadfBar(), boot0, "unknown")
        self.assertIsNone(rep["geometry"])
        self.assertEqual(rep["gr_units"], [])
        self.assertIsNone(rep["gr_gpc_count"])
        self.assertEqual(rep["warnings"], [])
        out = capture_print(mod.print_topology, BadfBar(), boot0, "unknown")
        self.assertIn("[PRIV_VIOLATION]", out)
        self.assertIn("GR_UNIT_TPC 0x00502608+0x8000*g: skipped", out)
        out_ones = capture_print(mod.print_topology, BadfBar(0xFFFF_FFFF),
                                 boot0, "unknown")
        self.assertIn("[ALL_ONES_UNREADABLE]", out_ones)

    def test_ring_decode_helpers_match_hwref_fields(self):
        mod = self.mod
        self.assertEqual(mod.ring_cmd_name(0), "NO_CMD")
        self.assertEqual(mod.ring_cmd_name(1), "START_RING")
        self.assertEqual(mod.ring_cmd_name(5), "NO_TAG_ENUMERATE_AND_START_RING")
        self.assertEqual(mod.ring_cmd_name(9), "UNKNOWN")
        self.assertEqual(mod.ring_bc_grp_name(1), "GPC")
        self.assertEqual(mod.ring_bc_grp_name(4), "L2")
        self.assertEqual(mod.ring_bc_grp_name(14), "NO_TAG_SYSC")
        self.assertEqual(mod.ring_bc_grp_name(15), "UNKNOWN")

        self.assertEqual(mod.decode_ring_intr0(0), "faults=none")
        faults = mod.decode_ring_intr0((1 << 0) | (1 << 2) | (1 << 8) | (1 << 16))
        self.assertIn("RING_START_CONN_FAULT", faults)
        self.assertIn("OVERFLOW_FAULT", faults)
        self.assertIn("GBL_WRITE_ERROR_SYS", faults)
        self.assertIn("GBL_WRITE_ERROR_FBP=0x0001", faults)

        dbg0 = mod.decode_ring_debug(0)
        self.assertIn("gpc_rs_map_status=0x000 (INVALID)", dbg0)
        self.assertIn("rs_map_state=0 (INVALID)", dbg0)
        self.assertIn("rs_map_timeout=0", dbg0)
        dbg = mod.decode_ring_debug(0x005 | (3 << 24) | (2 << 28))
        self.assertIn("gpc_rs_map_status=0x005", dbg)
        self.assertIn("rs_map_state=2 (raw)", dbg)
        self.assertIn("rs_map_timeout=3", dbg)

        plm = mod.decode_ring_plm_fields(0xFFFF_FF8F)
        self.assertIn("read_prot=0xf", plm)
        self.assertIn("write_prot=0x8", plm)
        self.assertIn("src_en=0xfffff", plm)

        entry = mod.decode_gpc_rs_map_entry(0x8000_0001)
        self.assertIn("smc_en=1", entry)
        self.assertIn("local_cluster=1", entry)

        self.assertEqual(
            mod.decode_gpc_red_switch(0x0000_0220),
            "PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1")
        rs = mod.decode_gpc_red_switch(0x0000_0A22 | 0x0000_1000)
        self.assertIn("PAUSE_GPC=1", rs)
        self.assertIn("POWER_GPC=1", rs)
        self.assertIn("ENABLE_GPC=1", rs)
        self.assertIn("UNK11=1", rs)
        self.assertIn("other=0x00001000 raw", rs)

        # 0xffffffff is a valid OPEN PLM, not an unreadable word.
        self.assertIsNone(mod._topo_badf_only(0xFFFF_FFFF))
        self.assertEqual(mod._topo_unreadable_label(0xFFFF_FFFF), "ALL_ONES_UNREADABLE")

    def test_hopper_gh100_topology_die_table_and_ptop_tpc_nine(self):
        mod = self.mod
        boot0 = 0x1800_00A1
        bar = FakeBar({
            0x0000_0000: boot0,
            mod.GR_TOPO_UNITS: 0x180C_0008,
            mod.PTOP_SCAL_NUM_GPCS: 8,
            mod.PTOP_SCAL_TPC_GPC: 9,
            mod.RING_ENUM_GPC: 8,
            mod.RING_ENUM_FBP: 12,
            mod.RING_ENUM_LTC: 24,
            mod.RING_ENUM_SYS: 0x0010_0401,
            mod.RING_START_RESULTS: 1,
        })
        rep = mod.analyze_topology(bar, boot0, "hopper")
        self.assertEqual(rep["geometry"]["label"], "GH100")
        self.assertEqual(rep["geometry"]["full_gpcs"], 8)
        self.assertEqual(set(rep["geometry"]["widths"]), {9})
        self.assertEqual(rep["ptop_tpc"], 9)
        self.assertEqual(rep["gr_gpc_count"], 8)
        self.assertEqual(rep["gr_rop_partitions"], 12)
        self.assertEqual(rep["gr_fbio_slots"], 24)

    def test_hopper_gh100_uses_10000_physical_slot_stride(self):
        # H200 2026-12-28: Hopper GR_GPC_WINDOW windows are physical-slot
        # indexed with 0x10000 stride (dense 0x8000 reads garbage on odd
        # units). Active TPCs sum 66/72 = H200 132 SM.
        mod = self.mod
        boot0 = 0x1800_00A1
        regs = {
            0x0000_0000: boot0,
            mod.GR_TOPO_UNITS: 0x180C_0008,
            mod.PTOP_SCAL_NUM_GPCS: 8,
            mod.PTOP_SCAL_TPC_GPC: 9,
            mod.AMPADA_STATUS_OPT_GPC: 0,
            mod.RING_ENUM_GPC: 8,
            mod.RING_ENUM_FBP: 12,
            mod.RING_ENUM_LTC: 24,
            mod.RING_ENUM_SYS: 0x0010_0401,
            mod.RING_START_RESULTS: 1,
        }
        active_per_gpc = [9, 8, 8, 8, 8, 9, 8, 8]
        for g, active in enumerate(active_per_gpc):
            regs[mod.TPC_STATUS_BASE + 4 * g] = 0 if active == 9 else 1
            addr = mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE_HOPPER * g
            regs[addr] = 0x0004_0000 | active
            regs[mod.GR_GPC_RED_SWITCH_BASE + mod.GR_GPC_UNIT_STRIDE_HOPPER * g] = 0x0000_0220
            regs[mod.GR_GPC_MYINDEX_BASE + mod.GR_GPC_UNIT_STRIDE_HOPPER * g] = g
        # Garbage at the aliased dense odd-slot stride must not be read.
        for g in (1, 3, 5, 7):
            regs[mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE * g] = 0xBADF_5040
        bar = FakeBar(regs)
        rep = mod.analyze_topology(bar, boot0, "hopper")
        self.assertEqual(rep["gr_unit_stride"], 0x0001_0000)
        self.assertEqual(len(rep["gr_units"]), 8)
        self.assertEqual([u["unit"] for u in rep["gr_units"]], list(range(8)))
        self.assertEqual([u["gpc"] for u in rep["gr_units"]], list(range(8)))
        self.assertEqual([u["tpc_count"] for u in rep["gr_units"]], active_per_gpc)
        self.assertEqual(rep["gr_tpc_sum"], 66)
        self.assertEqual(rep["status_active_tpcs"], 66)
        self.assertEqual(rep["warnings"], [])
        self.assertFalse(any("dense over active GPCs" in n for n in rep["notes"]))
        out = capture_print(mod.print_topology, bar, boot0, "hopper")
        self.assertIn("GR_GPC_WINDOW 0x00502608+0x10000*g (physical-slot stride for Hopper GH100", out)
        self.assertIn("GR_UNIT_TPC sum=66 (readable 8/8 GPCs)  STATUS_OPT_TPC_GPC active=66/72 (MATCH)", out)
        self.assertNotIn("TOPO WARN:", out)

    def test_blackwell_gb20x_full_die_uses_10000_dense_stride(self):
        # Full-die GB203 (RTX 5080 full scan): 7 active GPCs x 6 TPC =
        # 42 TPC / 84 SM; dense slots 0..6 equal physical GPC0..6 when
        # active_mask is full. The old 0x8000 sweep aliased odd slots and
        # produced a false sum=36 vs STATUS 42.
        mod = self.mod
        boot0 = 0x1b30_00A1  # GB203 die 0x1b3 (die table)
        regs = {
            0x0000_0000: boot0,
            mod.GR_TOPO_UNITS: 0x0804_0007,
            mod.PTOP_SCAL_NUM_GPCS: 7,
            mod.PTOP_SCAL_TPC_GPC: 6,
            mod.AMPADA_STATUS_OPT_GPC: 0,
            mod.RING_ENUM_GPC: 7,
            mod.RING_ENUM_FBP: 8,
            mod.RING_ENUM_LTC: 16,
            mod.RING_ENUM_SYS: 0x0010_0401,
            mod.RING_START_RESULTS: 1,
        }
        for g in range(7):
            regs[mod.TPC_STATUS_BASE + 4 * g] = 0
            regs[mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE_PHYSICAL * g] = 0x1444_18C6
            regs[mod.GR_GPC_RED_SWITCH_BASE + mod.GR_GPC_UNIT_STRIDE_PHYSICAL * g] = 0x5209_0AA0
            regs[mod.GR_GPC_MYINDEX_BASE + mod.GR_GPC_UNIT_STRIDE_PHYSICAL * g] = (g << 8) | g
        # Garbage at the aliased dense odd-slot stride must not be read.
        for g, raw in ((1, 0x23), (3, 0x24), (5, 0x25)):
            regs[mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE * g] = raw
        bar = FakeBar(regs)
        rep = mod.analyze_topology(bar, boot0, "blackwell-gb2")
        self.assertEqual(rep["gr_unit_stride"], mod.GR_GPC_UNIT_STRIDE_PHYSICAL)
        self.assertEqual(len(rep["gr_units"]), 7)
        self.assertEqual([u["unit"] for u in rep["gr_units"]], list(range(7)))
        self.assertEqual([u["gpc"] for u in rep["gr_units"]], list(range(7)))
        self.assertEqual(
            [u["addr"] for u in rep["gr_units"]],
            [mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE_PHYSICAL * g for g in range(7)])
        self.assertEqual([u["tpc_count"] for u in rep["gr_units"]], [6] * 7)
        self.assertEqual(rep["gr_tpc_sum"], 42)
        self.assertEqual(rep["status_active_tpcs"], 42)
        self.assertEqual(rep["warnings"], [])
        self.assertFalse(any("dense over active GPCs" in n for n in rep["notes"]))
        out = capture_print(mod.print_topology, bar, boot0, "blackwell-gb2")
        self.assertIn("GR_GPC_WINDOW 0x00502608+0x10000*g (dense active-GPC index, 0x10000 stride for Blackwell GB20x", out)
        self.assertIn("GR_UNIT_TPC sum=42 (readable 7/7 GPCs)  STATUS_OPT_TPC_GPC active=42/42 (MATCH)", out)
        self.assertNotIn("TOPO WARN:", out)

    def test_blackwell_gb20x_5070ti_dense_active_slots_map_gpc1_to_6(self):
        # Issue #237 comment 8155470735: 5070 Ti STATUS_OPT_GPC=0x0f81
        # active_mask=0x7e; GR_GPC_WINDOW slots 0..5 are dense GPC1..6
        # (tpc 5,6,6,6,6,6) and slot6 is floorswept.
        mod = self.mod
        boot0 = 0x1B30_00A1
        regs = {
            0x0000_0000: boot0,
            mod.GR_TOPO_UNITS: 0x0804_0006,
            mod.PTOP_SCAL_NUM_GPCS: 7,
            mod.PTOP_SCAL_TPC_GPC: 6,
            mod.AMPADA_STATUS_OPT_GPC: 0x0000_0F81,
            mod.RING_ENUM_GPC: 6,
            mod.RING_ENUM_FBP: 8,
            mod.RING_ENUM_LTC: 16,
            mod.RING_ENUM_SYS: 0x0010_0401,
            mod.RING_START_RESULTS: 1,
            mod.TPC_STATUS_BASE: 0xFF,
            mod.TPC_STATUS_BASE + 4: 0xC1,
            mod.TPC_STATUS_BASE + 8: 0xC0,
            mod.TPC_STATUS_BASE + 12: 0xC0,
            mod.TPC_STATUS_BASE + 16: 0xC0,
            mod.TPC_STATUS_BASE + 20: 0xC0,
            mod.TPC_STATUS_BASE + 24: 0xC0,
            mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE_PHYSICAL * 6: 0xBADF_2026,
        }
        for slot, tpc in enumerate((5, 6, 6, 6, 6, 6)):
            regs[mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE_PHYSICAL * slot] = 0x1444_1800 | tpc
            regs[mod.GR_GPC_RED_SWITCH_BASE + mod.GR_GPC_UNIT_STRIDE_PHYSICAL * slot] = 0x5209_0AA0
            regs[mod.GR_GPC_MYINDEX_BASE + mod.GR_GPC_UNIT_STRIDE_PHYSICAL * slot] = (slot << 8) | slot
        bar = FakeBar(regs)
        rep = mod.analyze_topology(bar, boot0, "blackwell-gb2")
        self.assertEqual(rep["gr_unit_stride"], mod.GR_GPC_UNIT_STRIDE_PHYSICAL)
        self.assertEqual([u["unit"] for u in rep["gr_units"]], list(range(6)))
        self.assertEqual([u["gpc"] for u in rep["gr_units"]], list(range(1, 7)))
        self.assertEqual([u["tpc_count"] for u in rep["gr_units"]], [5, 6, 6, 6, 6, 6])
        self.assertEqual(rep["gr_tpc_sum"], 35)
        self.assertEqual(rep["status_active_tpcs"], 35)
        self.assertEqual(rep["warnings"], [])
        self.assertTrue(any(
            "dense over active GPCs (0..6)" in n and "active_mask=0x7e" in n
            and "unit0->GPC1" in n for n in rep["notes"]))
        out = capture_print(mod.print_topology, bar, boot0, "blackwell-gb2")
        self.assertIn("GR_GPC_WINDOW 0x00502608+0x10000*g (dense active-GPC index, 0x10000 stride for Blackwell GB20x", out)
        self.assertIn("GR_UNIT_TPC sum=35 (readable 6/6 GPCs)  STATUS_OPT_TPC_GPC active=35/42 (MATCH)", out)
        self.assertNotIn("TOPO WARN:", out)

    def test_default_report_prints_topology_block(self):
        mod = self.mod
        boot0 = 0x1620_00A1
        regs = {
            0x0000_0000: boot0,
            mod.GR_TOPO_UNITS: 0x0B06_0006,
            mod.PTOP_SCAL_NUM_GPCS: 6,
            mod.PTOP_SCAL_TPC_GPC: 6,
            mod.TURING_STATUS_OPT_GPC: 0,
            mod.TURING_OPT_GPC_DISABLE: 0,
            mod.TURING_OPT_GPC_DEFECTIVE: 0,
            mod.RING_ENUM_GPC: 6,
            mod.RING_START_RESULTS: 1,
        }
        for g in range(6):
            regs[mod.GR_GPC_UNIT_BASE + mod.GR_GPC_UNIT_STRIDE * g] = 0x0004_0006
            regs[mod.GR_GPC_RED_SWITCH_BASE + mod.GR_GPC_UNIT_STRIDE * g] = 0x0000_0220
            regs[mod.GR_GPC_MYINDEX_BASE + mod.GR_GPC_UNIT_STRIDE * g] = g
        out = capture_print(mod.report, FakeBar(regs), "turing")
        self.assertIn("--- topology (GR_TOPO / PTOP / PRI ringmaster; read-only) ---", out)
        self.assertIn("GR_TOPO_409604 0x00409604 = 0x0b060006", out)

        # Unknown non-degenerate die gets the diagnosis-only topology block;
        # recognized families without FEAT mappings also get it (ssdiag
        # dump_debug parity); the degenerate D3 branch must not probe.
        unk = FakeBar({
            0x0000_0000: 0x1F00_00A1,
            mod.GR_TOPO_UNITS: 0x0805_0004,
            mod.PTOP_SCAL_NUM_GPCS: 4,
            mod.PTOP_SCAL_TPC_GPC: 5,
            mod.RING_START_RESULTS: 1,
        })
        out_unk = capture_print(mod.report, unk, "unknown")
        self.assertIn("unknown die; diagnosis-only pass", out_unk)
        self.assertIn("--- topology (GR_TOPO / PTOP / PRI ringmaster; read-only) ---", out_unk)

        nofeat = FakeBar({
            0x0000_0000: 0x1230_00A1,  # maxwell2 family, FEAT unmapped
            mod.GR_TOPO_UNITS: 0x0805_0004,
            mod.PTOP_SCAL_NUM_GPCS: 4,
            mod.PTOP_SCAL_TPC_GPC: 5,
            mod.RING_START_RESULTS: 1,
        })
        out_nofeat = capture_print(mod.report, nofeat, "maxwell2")
        self.assertIn("FEAT addresses not mapped for this family", out_nofeat)
        self.assertIn("--- topology (GR_TOPO / PTOP / PRI ringmaster; read-only) ---",
                      out_nofeat)

        out_d3 = capture_print(mod.report, FakeBar({0x0000_0000: 0xFFFF_FFFF}))
        self.assertIn("device likely D3 / MEM decode off", out_d3)
        self.assertNotIn("--- topology", out_d3)

    def test_gr_plan_blackwell_maps_active_slots_and_relocated_pes(self):
        mod = self.mod
        regs = {
            0x0000_0000: 0x1B30_00A1,
            mod.PTOP_SCAL_NUM_GPCS: 7,
            mod.PTOP_SCAL_TPC_GPC: 6,
            mod.AMPADA_STATUS_OPT_GPC: 0x0000_0F81,
            mod.GR_PLAN_UNITS_OFF: 0x1444_18A5,
        }
        for slot in range(1, 6):
            regs[mod.GR_PLAN_UNITS_OFF + mod.GR_PLAN_SLOT_STRIDE * slot] = 0x1444_18C6
        for gpc in range(1, 7):
            regs[mod.GB20X_PES_STATUS_BASE + 4 * gpc] = 4
        bar = FakeBar(regs)
        self.assertEqual(mod._gr_plan_blackwell_slots(bar), 7)
        self.assertEqual(mod._blackwell_gr_plan_cols(bar),
                         [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6)])
        out = capture_print(mod.dump_gr_plan, bar, "blackwell-gb2")
        self.assertIn("--- gr_plan (PGRAPH planning plane per active GPC slot, stride 0x10000; Blackwell GB20x layout", out)
        self.assertIn("6 active GPC slot(s) via STATUS_OPT_GPC: slot0->GPC1, slot1->GPC2, slot2->GPC3, slot3->GPC4, slot4->GPC5, slot5->GPC6", out)
        self.assertIn("PES at 0x00822a78+4*gpc", out)
        self.assertIn("slot0(GPC1): UNITS 0x00502608=0x144418a5 tpc=5  "
                      "STATUS_TPC 0x00820c3c=0x00000000  PES 0x00822a7c=0x00000004", out)
        self.assertIn("slot5(GPC6): UNITS 0x00552608=0x144418c6 tpc=6  "
                      "STATUS_TPC 0x00820c50=0x00000000  PES 0x00822a90=0x00000004", out)
        self.assertIn("cols = slot0..slot5", out)
        self.assertIn("00502608 144418a5 144418c6 144418c6 144418c6 144418c6 144418c6", out)
        self.assertNotIn("slot6", out)
        self.assertNotIn("PES 0x00820dbc=", out)

    def test_gr_plan_block_slots_gate_and_table_sizes(self):
        mod = self.mod
        regs = {
            mod.GR_PLAN_UNITS_OFF: 0x0044_0005,
            mod.GR_PLAN_UNITS_OFF + mod.GR_PLAN_SLOT_STRIDE: 0x0044_0005,
            mod.GR_PLAN_UNITS_OFF + 2 * mod.GR_PLAN_SLOT_STRIDE: 0x0044_0006,
            mod.GR_PLAN_STATUS_BASE: 1,
            mod.GR_PLAN_STATUS_BASE + 4: 1,
        }
        out = capture_print(mod.dump_gr_plan, FakeBar(regs), "ampere")
        self.assertIn("--- gr_plan (PGRAPH planning plane per GPC slot, stride 0x10000; legacy Ampere layout", out)
        self.assertIn("slot2: UNITS 0x00522608=0x00440006 tpc=6", out)
        self.assertIn("conditional cluster not dumped", out)
        self.assertNotIn("branch-taken path", out)

        regs[mod.GR_PLAN_GATE_OFF] = 0x1
        out2 = capture_print(mod.dump_gr_plan, FakeBar(regs), "ampere")
        self.assertIn("branch-taken path", out2)
        self.assertIn("00500400", out2)

        # table sizes pin the disasm-extracted s3-add sets (main 35, cond 63)
        self.assertEqual(len(mod.GR_PLAN_MAIN), 35)
        self.assertEqual(len(mod.GR_PLAN_COND), 63)

    def test_gr_plan_turing_uses_21c38_status_base_and_skips_pes(self):
        mod = self.mod
        regs = {
            0x0000_0000: 0x1660_00A1,  # TU106: 3 GPC x 6 TPC full die
            mod.TURING_STATUS_OPT_GPC: 0,
            0x0002_1C38: 0,
            0x0002_1C3C: 0,
            0x0002_1C40: 0,
            0x0002_1C44: 0x3F,
            mod.GR_PLAN_UNITS_OFF: 0x0004_0006,
            mod.GR_PLAN_UNITS_OFF + 0x8000: 0x0004_0006,   # dense unit1 = GPC1
            mod.GR_PLAN_UNITS_OFF + 0x10000: 0x0004_0006,  # dense unit2 = GPC2
            0x0052_2608: 0xBADF_2024,                 # dense unit4 = floorswept
        }
        out = capture_print(mod.dump_gr_plan, FakeBar(regs), "turing")
        self.assertIn("--- gr_plan (PGRAPH planning plane per active GPC", out)
        self.assertIn("active_mask=0x7 active=3/3", out)
        self.assertIn("slot0(GPC0): UNITS 0x00502608=0x00040006 tpc=6  "
                      "STATUS_TPC 0x00021c38=0x00000000", out)
        self.assertIn("slot2(GPC2): UNITS 0x00512608=0x00040006 tpc=6  "
                      "STATUS_TPC 0x00021c40=0x00000000", out)
        self.assertNotIn("slot3(GPC", out)
        self.assertNotIn("PES 0x", out)
        self.assertIn("00502608 00040006 00040006 00040006", out)

        # Disabled physical GPC0 -> dense units map to GPC1/GPC2 (2 columns).
        regs[mod.TURING_STATUS_OPT_GPC] = 0x1
        out2 = capture_print(mod.dump_gr_plan, FakeBar(regs), "turing")
        self.assertIn("active_mask=0x6 active=2/3", out2)
        self.assertIn("slot0(GPC1):", out2)
        self.assertIn("slot1(GPC2):", out2)
        self.assertNotIn("slot2(GPC", out2)

    def test_gr_plan_ada_uses_dense_8000_stride_and_pes_per_physical_gpc(self):
        mod = self.mod
        regs = {
            0x0000_0000: 0x1970_00A1,  # AD107: 3 GPC x 4 TPC full die
            mod.AMPADA_STATUS_OPT_GPC: 0,
            0x0082_0C38: 0x30,
            0x0082_0C3C: 0x30,
            0x0082_0C40: 0x30,
            mod.GR_PLAN_UNITS_OFF: 0x0044_0004,
            mod.GR_PLAN_UNITS_OFF + 0x8000: 0x0044_0004,   # dense unit1 = GPC1
            mod.GR_PLAN_UNITS_OFF + 0x10000: 0x0044_0004,  # dense unit2 = GPC2
            0x0052_2608: 0xBADF_2024,                 # dense unit4 = floorswept
            0x0082_0DBC: 4,
            0x0082_0DC0: 4,
            0x0082_0DC4: 4,
        }
        out = capture_print(mod.dump_gr_plan, FakeBar(regs), "ada")
        self.assertIn("Ada dense 0x8000 stride", out)
        self.assertIn("active_mask=0x7 active=3/3", out)
        self.assertIn("slot0(GPC0): UNITS 0x00502608=0x00440004 tpc=4  "
                      "STATUS_TPC 0x00820c38=0x00000030  PES 0x00820dbc=0x00000004", out)
        self.assertIn("slot2(GPC2): UNITS 0x00512608=0x00440004 tpc=4  "
                      "STATUS_TPC 0x00820c40=0x00000030  PES 0x00820dc4=0x00000004", out)
        self.assertNotIn("slot3(GPC", out)
        self.assertIn("00502608 00440004 00440004 00440004", out)

        regs[mod.AMPADA_STATUS_OPT_GPC] = 0x1
        out2 = capture_print(mod.dump_gr_plan, FakeBar(regs), "ada")
        self.assertIn("active_mask=0x6 active=2/3", out2)
        self.assertIn("slot0(GPC1):", out2)
        self.assertIn("slot1(GPC2):", out2)
        self.assertNotIn("slot2(GPC", out2)

    def test_gr_plan_ampere_ga104_uses_dense_8000_stride_and_pes_per_physical_gpc(self):
        mod = self.mod
        # GA104 2487 (6 GPC x 4 TPC, GPC0/1 disabled -> active GPC2..5)
        regs = {
            0x0000_0000: 0xB740_00A1,
            mod.AMPADA_STATUS_OPT_GPC: 0x0000_0043,
            0x0082_0C40: 0x31,
            0x0082_0C44: 0x31,
            0x0082_0C48: 0x30,
            0x0082_0C4C: 0x30,
            0x0082_0DC4: 4,
            0x0082_0DC8: 4,
            0x0082_0DCC: 4,
            0x0082_0DD0: 4,
            mod.GR_PLAN_GATE_OFF: 0x8000_0000,
            mod.GR_PLAN_GATE_OFF + 0x8000: 0x8000_0000,
            mod.GR_PLAN_GATE_OFF + 0x10000: 0x8000_0000,
            mod.GR_PLAN_GATE_OFF + 0x18000: 0x8000_0000,
            mod.GR_PLAN_UNITS_OFF: 0x0044_0003,
            mod.GR_PLAN_UNITS_OFF + 0x8000: 0x0044_0003,
            mod.GR_PLAN_UNITS_OFF + 0x10000: 0x0044_0004,
            mod.GR_PLAN_UNITS_OFF + 0x18000: 0x0044_0004,
            0x0050_0480: 0x9F80_0000,
            0x0050_8480: 0x9B60_0000,
            0x0051_0480: 0x0B60_0000,
            0x0051_8480: 0xA360_0000,
            0x0052_0420: 0xBADF_2024,
            0x0052_2608: 0xBADF_2024,
        }
        out = capture_print(mod.dump_gr_plan, FakeBar(regs), "ampere")
        self.assertIn("Ampere GA10x dense 0x8000 stride", out)
        self.assertIn("active_mask=0x3c active=4/6", out)
        self.assertIn("slot0(GPC2): UNITS 0x00502608=0x00440003 tpc=3  "
                      "STATUS_TPC 0x00820c40=0x00000031  PES 0x00820dc4=0x00000004", out)
        self.assertIn("slot1(GPC3): UNITS 0x0050a608=0x00440003 tpc=3  "
                      "STATUS_TPC 0x00820c44=0x00000031  PES 0x00820dc8=0x00000004", out)
        self.assertIn("slot2(GPC4): UNITS 0x00512608=0x00440004 tpc=4  "
                      "STATUS_TPC 0x00820c48=0x00000030  PES 0x00820dcc=0x00000004", out)
        self.assertIn("slot3(GPC5): UNITS 0x0051a608=0x00440004 tpc=4  "
                      "STATUS_TPC 0x00820c4c=0x00000030  PES 0x00820dd0=0x00000004", out)
        self.assertNotIn("slot4(GPC", out)
        self.assertIn("cols = dense unit0..3", out)
        self.assertIn("00502608 00440003 00440003 00440004 00440004", out)
        self.assertIn("00500480 9f800000 9b600000 0b600000 a3600000", out)

        # GA100 (0x170) stays on the conservative legacy 0x10000 sweep.
        ga100_regs = {0x0000_0000: 0x1700_00A1, mod.GR_PLAN_UNITS_OFF: 0x0044_0008}
        out_ga100 = capture_print(mod.dump_gr_plan, FakeBar(ga100_regs), "ampere")
        self.assertIn("stride 0x10000; legacy Ampere layout", out_ga100)

    def test_gr_plan_ada_dense_covers_all_12_gpcs(self):
        mod = self.mod
        regs = {
            0x0000_0000: 0x1920_00A1,  # AD102: 12 GPC x 6 TPC full die
            mod.AMPADA_STATUS_OPT_GPC: 0,
            mod.GR_PLAN_UNITS_OFF: 0x0044_0006,
        }
        out = capture_print(mod.dump_gr_plan, FakeBar(regs), "ada")
        self.assertIn("active_mask=0xfff active=12/12", out)
        self.assertIn("slot11(GPC11):", out)
        self.assertIn("cols = dense unit0..11", out)

        # One whole-GPC disabled (GPC4, mask 0x10): 11 active dense units must
        # map around the hole through slot10 -> GPC11 (not stop at 8 slots).
        regs[mod.AMPADA_STATUS_OPT_GPC] = 0x10
        out2 = capture_print(mod.dump_gr_plan, FakeBar(regs), "ada")
        self.assertIn("active_mask=0xfef active=11/12", out2)
        self.assertIn("slot4(GPC5):", out2)
        self.assertIn("slot10(GPC11):", out2)
        self.assertNotIn("slot11(GPC", out2)
        self.assertIn("cols = dense unit0..10", out2)

    def test_ampere_barrier_telemetry_ga104_2487_matches_physical_pri_ring_and_i2c(self):
        mod = self.mod

        class GuardedBar(FakeBar):
            def rd(self, off):
                assert not (0x0082_5C00 <= off <= 0x0082_5FFF), f"KFUSE read {off:#x}"
                return super().rd(off)

        regs = {
            0x0000_0000: 0xB740_00A1,
            mod.AMPADA_STATUS_OPT_GPC: 0x0000_0043,
            0x0082_0C40: 0x31,
            0x0082_0C44: 0x31,
            0x0082_0C48: 0x30,
            0x0082_0C4C: 0x30,
            0x0082_5800: 0x0000_0000,
            0x0082_5894: 0x3000_0711,
            0x0082_5898: 0x0000_0000,
            0x0082_589C: 0x0000_0000,
            0x0082_58A0: 0x0402_AB21,
            0x0082_3B00: 0x0000_4B8F,
            0x0082_3B04: 0xFFFF_FF8F,
            0x0082_3B08: 0xFFFF_FF8F,
            0x0082_3B0C: 0xFFFF_FFCF,
            0x0082_3B10: 0xFFFF_FF8F,
            0x0082_3B14: 0xFFFF_FFFF,
            0x0082_3B18: 0xFFFF_FF8F,
            0x0082_3B1C: 0xFFFF_FF8F,
            0x0011_839C: 0x0000_00FF,
            0x0082_41E0: 0x0000_0003,
            0x0011_8020: 0x0000_0001,
            0x0011_8024: 0x0000_1111,
            0x0011_8028: 0x0000_0001,
            0x0011_802C: 0x0000_0010,
            0x0011_82AC: 0xBADF_5108,
            0x0011_82B0: 0xBADF_5108,
            0x0000_1414: 0x0000_8000,
            0x0000_1454: 0x0000_0000,
            0x0000_1464: 0x0014_0000,
            0x0082_0164: 0x0000_0001,
            0x0082_05B4: 0x0000_0000,
            0x0082_0B7C: 0x0000_0001,
            0x0012_4054: 0xBADF_2020,
            0x0012_4854: 0xBADF_2021,
            0x0012_5054: 2,
            0x0012_5854: 2,
            0x0012_6054: 3,
            0x0012_6854: 3,
            0x0002_1200: 0x0000_205D,
        }
        for p in range(10):
            regs[0x0000_D7A0 + 4 * p] = 0x8014_FFCF if p == 2 else 0xFFFF_FFFF
            regs[0x0000_D008 + 0x20 * p] = 0x0001_010E
            regs[0x0000_D014 + 0x20 * p] = 0x0000_0007
        regs[0x0000_D048] = 0x010A_011D
        regs[0x0000_D0A8] = 0x0178_011D
        regs[0x0000_D014] = 0x0000_0037
        regs[0x0000_D034] = 0x0000_0037
        regs[0x0000_D054] = 0x0000_0033
        regs[0x0000_D0B4] = 0x0000_0037

        out = "\n".join(mod.ampere_barrier_telemetry_lines(GuardedBar(regs)))
        self.assertIn("SEC_MON 0x00825800 = 0x00000000 (CLEAN)", out)
        self.assertIn("SCPM_CTRL 0x00825894 = 0x30000711", out)
        self.assertIn("POD_MON 0x008258a0 = 0x0402ab21", out)
        self.assertIn("SEC_MON_PLM 0x00823b1c = 0xffffff8f (closed (stock))", out)
        self.assertIn("[open: 0x823b14]", out)
        self.assertIn("GC6_AON 0x0011839c = 0x000000ff (lo8=0xff GFW_DONE)", out)
        self.assertIn(
            "OPT_SECURE_PMGR_ROM_WR_SECURE(0x820164)=0x00000001 "
            "OPT_SECURE_CTRL_WR_SECURE(0x8205b4)=0x00000000 "
            "OPT_SECURE_DEBUGCTRL_WR_SECURE(0x820b7c)=0x00000001",
            out,
        )
        self.assertIn(
            "PRI_RING_TPC 0x00124054+0x800*g (active_tpc-1): "
            "GPC0=0xbadf2020[FLOORSWEPT] GPC1=0xbadf2021[FLOORSWEPT] "
            "GPC2=2(tpc=3) GPC3=2(tpc=3) GPC4=3(tpc=4) GPC5=3(tpc=4)",
            out,
        )
        self.assertIn(
            "PRI_RING_TPC_CHECK: MATCH (4/4 active GPCs match STATUS_OPT_TPC_GPC, "
            "2/2 disabled GPCs floorswept)",
            out,
        )
        self.assertIn("open=9/10 non-open=[I2C2(0x0000d7a8)=0x8014ffcf]", out)
        self.assertIn("p2(t=0x010a011d,ovr=0x33,HW)", out)
        self.assertIn("GPIO0_OUTPUT_CNTL 0x00021200 = 0x0000205d (sel=0x5d VID_PWM out_en=1 out=0)", out)

    def test_ampere_barrier_telemetry_flags_scpm_fault_and_pri_ring_mismatch(self):
        mod = self.mod
        regs = {
            0x0000_0000: 0xB740_00A1,
            mod.AMPADA_STATUS_OPT_GPC: 0x0000_0000,
            0x0082_5800: 0x0000_0006,
            0x0011_839C: 0x0000_0000,
            0x0000_1454: 0x0000_00BA,
            0x0012_4054: 2,
        }
        for g in range(6):
            regs[0x0082_0C38 + 4 * g] = 0x30
            if g > 0:
                regs[0x0012_4054 + 0x800 * g] = 3
        out = "\n".join(mod.ampere_barrier_telemetry_lines(FakeBar(regs)))
        self.assertIn("SEC_MON 0x00825800 = 0x00000006 (FAULT bits=0x6: bit1(_FUSE_SCPM/0x2ef),bit2(0x2f0))", out)
        self.assertIn("GC6_AON 0x0011839c = 0x00000000 (lo8=0x00 PRE_STAGE0(0xba))", out)
        self.assertIn("0x000000ba(sb_err=0x00ba)", out)
        self.assertIn("PRI_RING_TPC_CHECK: MISMATCH (GPC0(exp_tpc=4,got=0x00000002))", out)

    def test_ampere_barrier_telemetry_fails_closed_on_all_ones_bar0(self):
        mod = self.mod

        class AllOnesBar:
            def rd(self, _off):
                return 0xFFFF_FFFF

        out = "\n".join(mod.ampere_barrier_telemetry_lines(AllOnesBar()))
        self.assertIn("SEC_MON 0x00825800 = 0xffffffff [UNREADABLE]", out)
        self.assertNotIn("FAULT", out)
        self.assertNotIn("CLEAN", out)
        self.assertIn("SEC_MON_PLM 0x00823b1c = 0xffffffff [UNREADABLE]", out)
        self.assertIn("EXT_PLM 0x00823b00..1c:", out)
        self.assertNotIn("[open:", out)
        self.assertIn("GC6_AON 0x0011839c = 0xffffffff [UNREADABLE]", out)
        self.assertNotIn("GFW_DONE", out)
        self.assertIn("0xffffffff[UNREADABLE] / 0xffffffff[UNREADABLE] / 0xffffffff[UNREADABLE]", out)
        self.assertNotIn("sb_err=", out)
        self.assertIn("PRI_RING_TPC_CHECK: SKIPPED (PMC_BOOT_0 unreadable)", out)
        self.assertIn("PMGR_I2C_PLM 0x0000d7a0..c4 (10 ports): [UNREADABLE]", out)
        self.assertNotIn("open=10/10", out)
        self.assertIn("PMGR_I2C_BUS (TIMING 0xd008+0x20p / OVR 0xd014+0x20p): active=[UNREADABLE]", out)
        self.assertNotIn("p0(", out)
        self.assertIn("GPIO0_OUTPUT_CNTL 0x00021200 = 0xffffffff [UNREADABLE]", out)
        self.assertNotIn("sel=0xff", out)

    def test_ampere_barrier_telemetry_fails_closed_on_unreadable_and_all_ones_with_valid_boot0(self):
        mod = self.mod

        class DefaultBar:
            def __init__(self, overrides, default):
                self.overrides = overrides
                self.default = default

            def rd(self, off):
                return self.overrides.get(off, self.default)

        out_ones = "\n".join(
            mod.ampere_barrier_telemetry_lines(DefaultBar({0x0000_0000: 0xB740_00A1}, 0xFFFF_FFFF))
        )
        self.assertIn("SEC_MON 0x00825800 = 0xffffffff [UNREADABLE]", out_ones)
        self.assertIn("GC6_AON 0x0011839c = 0xffffffff [UNREADABLE]", out_ones)
        self.assertNotIn("GFW_DONE", out_ones)
        self.assertNotIn("FAULT", out_ones)
        self.assertNotIn("[open:", out_ones)
        self.assertIn("PRI_RING_TPC_CHECK: SKIPPED (STATUS_OPT_GPC unreadable)", out_ones)
        self.assertIn("PMGR_I2C_PLM 0x0000d7a0..c4 (10 ports): [UNREADABLE]", out_ones)
        self.assertIn("PMGR_I2C_BUS (TIMING 0xd008+0x20p / OVR 0xd014+0x20p): active=[UNREADABLE]", out_ones)
        self.assertIn("GPIO0_OUTPUT_CNTL 0x00021200 = 0xffffffff [UNREADABLE]", out_ones)

        priv_overrides = {
            0x0000_0000: 0xB740_00A1,
            mod.AMPADA_STATUS_OPT_GPC: 0x0000_0043,
            0x0082_0C40: 0x30,
            0x0082_0C44: 0x30,
            0x0082_0C48: 0x30,
            0x0082_0C4C: 0x30,
        }
        out_priv = "\n".join(
            mod.ampere_barrier_telemetry_lines(DefaultBar(priv_overrides, 0xBADF_5040))
        )
        self.assertIn("SEC_MON 0x00825800 = 0xbadf5040 [PRIV_VIOLATION]", out_priv)
        self.assertIn("SEC_MON_PLM 0x00823b1c = 0xbadf5040 [PRIV_VIOLATION]", out_priv)
        self.assertIn("GC6_AON 0x0011839c = 0xbadf5040 [PRIV_VIOLATION]", out_priv)
        self.assertIn("PRI_RING_TPC_CHECK: SKIPPED (PRI_RING_TPC unreadable)", out_priv)
        self.assertNotIn("MISMATCH", out_priv)
        self.assertNotIn("MATCH", out_priv)
        self.assertIn("PMGR_I2C_PLM 0x0000d7a0..c4 (10 ports): [UNREADABLE]", out_priv)
        self.assertIn("PMGR_I2C_BUS (TIMING 0xd008+0x20p / OVR 0xd014+0x20p): active=[UNREADABLE]", out_priv)
        self.assertIn("GPIO0_OUTPUT_CNTL 0x00021200 = 0xbadf5040 [PRIV_VIOLATION]", out_priv)


if __name__ == "__main__":
    unittest.main()
