# SPDX-License-Identifier: GPL-2.0-only
"""Offline tests for the diag-unlock.py die-aware GPC/TPC scan (ssdiag 0.9.2
parity): die layouts, per-GPC widths/sentinels, fuse-OFF vs RECONF-OFF vs DEF
classification, whole-GPC disables, AD102 high-GPC maps and the default dump
output."""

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
            (0x1B2, "GB202", 12, 96, 192),
            (0x1B3, "GB203", 7, 42, 84),
            (0x1B5, "GB205", 5, 25, 50),
            (0x1B6, "GB206", 3, 18, 36),
            (0x1B7, "GB207", 2, 10, 20),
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
        # GB202's RM debug-dump form 0x21120000 normalizes to the 0x1B2 die.
        self.assertEqual(mod.die_by_boot0(0x2112_0000)["name"], "GB202")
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

    def test_ad102_4090_and_high_gpc_located(self):
        st = [0] * 12
        st[0], st[1], st[2] = 0x3F, 1, 1
        m = self._matrix("AD102", (6,) * 12, st, [0] * 12, [0] * 12, 1)
        self.assertEqual(m["active_tpcs"], 64)
        self.assertEqual(m["active_sms"], 128)
        self.assertEqual(m["disable_off_tpcs"], 2)
        self.assertEqual(m["gpc_disabled_tpcs"], 6)
        self.assertEqual(m["unknown_prot_tpcs"], 0)

        # GPC11 cut is classifiable now: zero DEF/CP = known OFF candidate.
        st[11] = 1
        m = self._matrix("AD102", (6,) * 12, st, [0] * 12, [0] * 12, 1)
        self.assertEqual(m["active_tpcs"], 63)
        self.assertEqual(m["disable_off_tpcs"], 3)
        self.assertEqual(m["unknown_prot_tpcs"], 0)
        gpc11 = next(l for l in m["lines"] if l.startswith("  GPC11"))
        self.assertIn("[OFF]", gpc11)
        self.assertNotIn("n/a", gpc11)
        self.assertFalse(any("DEF/CP-unmapped" in l for l in m["lines"]))

        # The relocated GPC11 DEF/CP slot protects the same bit.
        de = [0] * 12
        de[11] = 1
        m = self._matrix("AD102", (6,) * 12, st, de, [0] * 12, 1)
        self.assertEqual(m["defect_tpcs"], 1)
        self.assertEqual(m["disable_off_tpcs"], 2)
        gpc11 = next(l for l in m["lines"] if l.startswith("  GPC11"))
        self.assertIn("[DEF]", gpc11)

    def test_def_cell_orange_brackets_only_when_reconf_also_active(self):
        mod = self.mod
        old_color = mod._COLOR_ON
        mod._COLOR_ON = True
        try:
            m = mod.build_tpc_matrix_named(
                "AD-test", (6,), [1], [1], [1], 0x300,
                opt=[0], ctrl=[0], reconf=[1], ovr=[0])
            row = next(l for l in m["lines"] if l.startswith("  GPC0"))
            self.assertIn(
                "\x1b[38;5;208m[\x1b[0m\x1b[91mDEF\x1b[0m"
                "\x1b[38;5;208m]\x1b[0m", row)
            self.assertEqual(m["defect_tpcs"], 1)
            self.assertEqual(m["reconf_off_tpcs"], 0)
            self.assertEqual(m["fuse_off_tpcs"], 0)

            # OVR=1 masks RECONF -> red DEF keeps plain brackets.
            m_ovr = mod.build_tpc_matrix_named(
                "AD-test", (6,), [1], [1], [1], 0x300,
                opt=[0], ctrl=[0], reconf=[1], ovr=[1])
            row_ovr = next(l for l in m_ovr["lines"]
                           if l.startswith("  GPC0"))
            self.assertIn("[\x1b[91mDEF\x1b[0m]", row_ovr)
            self.assertNotIn("\x1b[38;5;208m[", row_ovr)

            # DEF 括号仅依赖 RECONF 和 OVR，缺少 OPT/CTRL 不影响括号颜色。
            for ovr, expected in (([0], row), (None, row_ovr)):
                m_partial = mod.build_tpc_matrix_named(
                    "AD-test", (6,), [1], [1], [1], 0x300, reconf=[1], ovr=ovr)
                self.assertIn(expected, m_partial["lines"])
                self.assertEqual(m_partial["defect_tpcs"], 1)
                self.assertEqual(m_partial["reconf_off_tpcs"], 0)

            # Protection marker with no RECONF bit -> plain brackets too.
            m_def = mod.build_tpc_matrix_named(
                "AD-test", (6,), [1], [1], [1], 0x300,
                opt=[0], ctrl=[0], reconf=[0], ovr=[0])
            row_def = next(l for l in m_def["lines"]
                           if l.startswith("  GPC0"))
            self.assertEqual(row_def, row_ovr)
        finally:
            mod._COLOR_ON = old_color

    def test_ga104_reconf_requires_readable_planes(self):
        # 沿用 #482 的 STATUS 和整 GPC 掩码，模拟 GPC2/3 各有一处 RECONF 裁剪。
        die = self.mod.die_by_boot0(0xB740_00A1)
        status = [0x3F, 0x3F, 0x31, 0x31, 0x30, 0x30]
        planes = {
            "opt": [0] * 6, "ctrl": [0] * 6,
            "reconf": [0, 0, 1, 1, 0, 0], "ovr": [0] * 6,
        }
        cases = ((0xBADF_5040, 6, 1), (0xFFFF_FFFF, 6, 1), (0, 3, 1), (0, 0, 0))
        for name, words in planes.items():
            for value, length, expected in cases:
                with self.subTest(plane=name, value=hex(value), length=length):
                    damaged = words.copy()
                    damaged[3] = value
                    inputs = {**planes, name: damaged[:length]}
                    m = self.mod.build_tpc_matrix_named(
                        die["name"], die["widths"], status, [0] * 6, [0] * 6,
                        0x43, **inputs)
                    self.assertEqual((m["active_tpcs"], m["gpc_disabled_tpcs"]),
                                     (14, 8))
                    self.assertEqual(m["disable_off_tpcs"], 2)
                    self.assertEqual(m["reconf_off_tpcs"], expected)
                    self.assertEqual(m["fuse_off_tpcs"], 2 - expected)
                    gpc3 = next(l for l in m["lines"] if l.startswith("  GPC3"))
                    self.assertIn("[OFF]", gpc3)

    def test_off_vs_reconf_ovr_masking_and_tail_noise(self):
        mod = self.mod
        widths = (6, 6, 6, 4, 6, 6, 6)
        status = [1, 1, 0, 0x30, 0, 0, 0]
        opt = [1, 0, 0, 0, 0, 0, 0]
        ctrl = [0] * 7
        reconf = [0, 1, 0, 0, 0, 0, 0]
        ovr = [0] * 7
        m = mod.build_tpc_matrix_named(
            "AD103", widths, status, [0] * 7, [0] * 7, 0x0F80,
            opt=opt, ctrl=ctrl, reconf=reconf, ovr=ovr)
        self.assertEqual(m["active_tpcs"], 38)
        self.assertEqual(m["disable_off_tpcs"], 2)
        self.assertEqual(m["fuse_off_tpcs"], 1)
        self.assertEqual(m["reconf_off_tpcs"], 1)
        gpc0 = next(l for l in m["lines"] if l.startswith("  GPC0"))
        self.assertEqual(gpc0.count("[OFF]"), 1)
        self.assertEqual(gpc0.count("[REC]"), 0)
        gpc1 = next(l for l in m["lines"] if l.startswith("  GPC1"))
        self.assertEqual(gpc1.count("[REC]"), 1)
        self.assertEqual(gpc1.count("[OFF]"), 0)
        self.assertTrue(any(
            "cuts: 1 fuse/OFF (yellow), 1 RECONF (orange), 0 protected defect DEF"
            in l for l in m["lines"]))
        self.assertTrue(any("[REC]=RECONF cut (orange)" in l for l in m["lines"]))

        # OVR=1 masks RECONF in STATUS = OPT | (RECONF & ~OVR) | CTRL.
        m = mod.build_tpc_matrix_named(
            "AD-test", (6, 6), [1, 0], [0, 0], [0, 0], 0x300,
            opt=[0, 0], ctrl=[0, 0], reconf=[1, 0], ovr=[1, 0])
        self.assertEqual((m["fuse_off_tpcs"], m["reconf_off_tpcs"]), (1, 0))
        gpc0 = next(l for l in m["lines"] if l.startswith("  GPC0"))
        self.assertEqual(gpc0.count("[OFF]"), 1)
        self.assertEqual(gpc0.count("[REC]"), 0)

        # OPT_DISABLE shares the bit with RECONF: fuse/OPT precedence (yellow).
        m = mod.build_tpc_matrix_named(
            "AD-test", (6, 6), [1, 0], [0, 0], [0, 0], 0x300,
            opt=[1, 0], ctrl=[0, 0], reconf=[1, 0], ovr=[0, 0])
        self.assertEqual((m["fuse_off_tpcs"], m["reconf_off_tpcs"]), (1, 0))

        # An out-of-width RECONF word (legacy AD103 GPC6 tail read
        # 0x00010301) has bits above the 6-bit mask and must not turn an
        # OFF cell orange.
        m = mod.build_tpc_matrix_named(
            "AD-test", (6, 6), [1, 0], [0, 0], [0, 0], 0x300,
            opt=[0, 0], ctrl=[0, 0], reconf=[0x0001_0301, 0], ovr=[0, 0])
        self.assertEqual((m["fuse_off_tpcs"], m["reconf_off_tpcs"]), (1, 0))
        m = mod.build_tpc_matrix_named(
            "AD-test", (6, 6), [1, 0], [0, 0], [0, 0], 0x300,
            opt=[0, 0], ctrl=[0, 0], reconf=[1, 0], ovr=[0, 0])
        self.assertEqual((m["fuse_off_tpcs"], m["reconf_off_tpcs"]), (0, 1))


class TpcScanReadTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def _ga104_2487_bar(self, overrides):
        # #482 的状态行，辅助寄存器模拟为零，未列出的读取直接报错。
        regs = {
            0: 0xB740_00A1, 0x0082_0350: 3, 0x0082_0C1C: 0x43,
            0x0082_0C38: 0x3F, 0x0082_0C3C: 0x3F,
            0x0082_0C40: 0x31, 0x0082_0C44: 0x31,
            0x0082_0C48: 0x30, 0x0082_0C4C: 0x30,
            0x0082_0760: 0x0F, 0x0082_0764: 0x0F,
            0x0082_0768: 1, 0x0082_076C: 1,
            0x0082_0770: 0, 0x0082_0774: 0,
        }
        for base, count in ((0x820838, 6), (0x820788, 6), (0x820A40, 6),
                            (0x8203A0, 8), (0x8205C0, 8), (0x8200D0, 12),
                            (0x82381C, 2), (0x820000, 2)):
            regs.update(dict.fromkeys(range(base, base + 4 * count, 4), 0))
        regs.update(dict.fromkeys(self.mod.AMPADA_TPC_DEFECTIVE[:6], 0))
        regs.update(dict.fromkeys(self.mod.AMPADA_TPC_DISABLE_CP[:6], 0))
        regs.update(dict.fromkeys((0x823804, 0x823818, 0x820040, 0x8203F0, 0x22470), 0))

        self.assertTrue(overrides.keys() <= regs.keys())
        regs.update(overrides)

        class Bar:
            def rd(self, off):
                return regs[off]

        return Bar()

    def test_ga104_2487_unreadable_gpc_mask_withholds_verdict(self):
        def report(mask):
            bar = self._ga104_2487_bar({0x0082_0C1C: mask})
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.mod.print_ampada_pipeline_check(bar)
            return out.getvalue()

        stock = report(0x43)
        self.assertIn("[PASS] TPC scan: active=14/24 TPC = 28/48 SM", stock)
        self.assertIn("experimentability: 2 OFF candidate(s)", stock)
        self.assertIn("8 TPC in GPC-disabled rows", stock)
        for mask in (0xBADF_5040, 0xFFFF_FFFF):
            with self.subTest(mask=hex(mask)):
                text = report(mask)
                self.assertIn(f"STAT_GPC={mask:#010x} [unreadable]", text)
                self.assertIn("bank A", text)
                self.assertIn("bank B", text)
                self.assertIn("[FAIL] TPC scan: STAT_GPC unreadable", text)
                self.assertIn("active counts and cut classification unavailable", text)
                self.assertNotIn("[PASS] TPC scan:", text)
                self.assertNotIn("total:", text)
                self.assertNotIn("cuts:", text)
                self.assertNotIn("candidate", text)

    def test_ga104_2487_mixed_protection_withholds_all_marked_note(self):
        # 模拟 GPC2.TPC0 有 DEF 标记，GPC3.TPC0 的保护信息不完整。
        def report(def3, cp3):
            bar = self._ga104_2487_bar({0x82050C: 1, 0x820514: def3, 0x8205A0: cp3})
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.mod.dump_tpc(bar)
            return out.getvalue()

        note = "every per-TPC cut carries a DEF/CP marker"
        for def3, cp3 in ((0xBADF_5040, 0), (0, 0xFFFF_FFFF)):
            with self.subTest(def3=def3, cp3=cp3):
                text = report(def3, cp3)
                self.assertIn("14/24 TPC active = 28/48 SM", text)
                self.assertIn("1 protected defect DEF", text)
                self.assertIn("1 OFF with DEF/CP map n/a", text)
                self.assertIn("caveat: 1 OFF TPC(s)", text)
                self.assertNotIn(note, text)
                self.assertNotIn("no non-defect candidate", text)

        # 任一可读的正标记就能证明该位有保护，另一字不可读不影响它。
        self.assertIn(note, report(0xBADF_5040, 1))
        self.assertIn(note, report(1, 0xFFFF_FFFF))
        self.assertNotIn(note, report(0, 0))

    def test_ga104_2487_per_tpc_defect_not_obscured_by_coarse_gpc_state(self):
        # Synthetic #652-shaped GA104 (10de:2487) reporting regression: GPC0
        # and GPC5 are whole-disabled (OPT_GPC_DISABLE=0x21, STAT_GPC=0x61),
        # GPC1.TPC0 and GPC2.TPC0 are unmarked OPT cuts, and GPC5.TPC2 carries
        # a positive per-TPC defect mark. Neither a zero/unreadable coarse
        # OPT_GPC_DEFECTIVE word nor an unreadable companion per-TPC DEF/CP
        # word may obscure the positive GPC5.TPC2 [DEF] classification.
        base = {
            0x0082_0350: 0x21,        # OPT_GPC_DISABLE (GPC0 + GPC5)
            0x0082_0C1C: 0x61,        # STAT_GPC (disabled 0x21, sentinel 0x40)
            0x0082_0C38: 0x3F,        # GPC0 STATUS (disabled)
            0x0082_0C3C: 0x31,        # GPC1 STATUS (TPC0 off)
            0x0082_0C40: 0x31,        # GPC2 STATUS (TPC0 off)
            0x0082_0C44: 0x30,        # GPC3 STATUS (full)
            0x0082_0C48: 0x30,        # GPC4 STATUS (full)
            0x0082_0C4C: 0x3F,        # GPC5 STATUS (disabled)
            0x0082_0760: 0x0F,        # GPC0 OPT
            0x0082_0764: 0x01,        # GPC1 OPT
            0x0082_0768: 0x01,        # GPC2 OPT
            0x0082_076C: 0x00,        # GPC3 OPT
            0x0082_0770: 0x00,        # GPC4 OPT
            0x0082_0774: 0x0F,        # GPC5 OPT
        }
        gpc_def_cases = (0x0000_0000, 0xBADF_5040, 0xFFFF_FFFF)
        per_tpc_cases = (
            (0x04, 0x04),
            (0x04, 0x00),
            (0x00, 0x04),
            (0x04, 0xBADF_5040),
            (0x04, 0xFFFF_FFFF),
            (0xBADF_5040, 0x04),
            (0xFFFF_FFFF, 0x04),
        )
        for gpc_def in gpc_def_cases:
            for def5, cp5 in per_tpc_cases:
                with self.subTest(gpc_def=hex(gpc_def), def5=hex(def5),
                                  cp5=hex(cp5)):
                    bar = self._ga104_2487_bar({
                        **base,
                        0x0082_05C4: gpc_def,  # OPT_GPC_DEFECTIVE (coarse)
                        0x0082_05AC: def5,     # TPC_GPC5_DEFECTIVE
                        0x0082_04CC: cp5,      # TPC_GPC5_DISABLE_CP
                    })
                    out = io.StringIO()
                    with contextlib.redirect_stdout(out):
                        self.mod.print_ampada_pipeline_check(bar)
                    text = out.getvalue()
                    self.assertIn(
                        f"OPT_GPC_DISABLE=0x00000021 (bit per GPC)  "
                        f"OPT_GPC_DEFECTIVE={gpc_def:#010x} (bit per GPC)",
                        text)
                    self.assertIn(
                        "  GPC0  [OFF] [OFF] [OFF] [OFF]   "
                        "0 TPC / 0 SM (GPC disabled)", text)
                    self.assertIn(
                        "  GPC5  [OFF] [OFF] [DEF] [OFF]   "
                        "0 TPC / 0 SM (GPC disabled)", text)
                    self.assertIn("total: 14/24 TPC active = 28/48 SM", text)
                    self.assertIn(
                        "cuts: 2 fuse/OFF (yellow), 0 RECONF (orange), "
                        "1 protected defect DEF, 7 TPC in GPC-disabled rows",
                        text)
                    self.assertIn(
                        "experimentability: 2 OFF candidate(s) "
                        "[2 fuse/OFF yellow, 0 RECONF orange], "
                        "1 DEF protected, 7 TPC in GPC-disabled rows, "
                        "0 DEF/CP-unmapped", text)
                    self.assertIn(
                        "DEFECT=0 is not a defect-free certificate", text)
                    self.assertNotIn(
                        "every per-TPC cut carries a DEF/CP marker", text)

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
        self.assertEqual(scan["reconf"], [0, 0, 0])
        self.assertEqual(scan["ovr"], [0, 0, 0])

    def test_read_tpc_scan_ad103_reconf_and_ovr_planes(self):
        regs = {
            0x0000_0000: 0x1930_00A1,
            0x0082_0C38: 1,
            0x0082_0C3C: 1,
            0x0082_0C44: 0x30,
            0x0082_0C1C: 0x0000_0F80,
            0x0082_0760: 1,            # OPT_DISABLE GPC0
            0x0082_078C: 1,            # RECONF GPC1
            0x0082_07A0: 0xDEAD_BEEF,  # old wrong GPC6 slot (must be ignored)
            0x0082_0B94: 0x0001_0301,  # GPC6 mapped RECONF (out-of-width sentinel)
        }
        scan = self.mod.read_tpc_scan(FakeBar(regs))
        self.assertEqual(scan["name"], "AD103")
        m = scan["matrix"]
        self.assertEqual(m["active_tpcs"], 38)
        self.assertEqual(m["disable_off_tpcs"], 2)
        self.assertEqual(m["fuse_off_tpcs"], 1)
        self.assertEqual(m["reconf_off_tpcs"], 1)
        self.assertEqual(len(scan["reconf"]), 7)
        self.assertEqual(len(scan["ovr"]), 7)
        self.assertEqual(scan["reconf"][1], 1)
        self.assertEqual(scan["reconf"][6], 0x0001_0301)
        self.assertEqual(scan["ovr"][0], 0)
        gpc0 = next(l for l in m["lines"] if l.startswith("  GPC0"))
        gpc1 = next(l for l in m["lines"] if l.startswith("  GPC1"))
        self.assertEqual(gpc0.count("[OFF]"), 1)
        self.assertEqual(gpc0.count("[REC]"), 0)
        self.assertEqual(gpc1.count("[REC]"), 1)

    def test_read_tpc_scan_ad102_high_gpc_maps(self):
        regs = {
            0x0000_0000: 0x1920_00A1,
            0x0082_0C1C: 0,              # no whole-GPC disable
            0x0082_0788: 1,              # GPC0 RECONF (low contiguous)
            0x0082_07A0: 0x0001_0301,    # old wrong GPC6 slot - ignored
            0x0082_0B94: 0,              # GPC6 RECONF relocated
            0x0082_0C58: 1,              # GPC8 STATUS
            0x0082_121C: 1,              # GPC8 RECONF relocated
            0x0082_0C60: 0x3F,           # GPC10 STATUS
            0x0082_0BA0: 0x3F,           # GPC10 DISABLE relocated
            0x0082_10AC: 0x3F,           # GPC10 DEFECTIVE relocated
            0x0082_126C: 0x0C,           # GPC10 DISABLE_CP relocated
            0x0082_0BA4: 0x01,           # GPC11 DISABLE relocated
            0x0082_10B0: 0x02,           # GPC11 DEFECTIVE relocated
            0x0082_1270: 0x02,           # GPC11 DISABLE_CP relocated
        }
        scan = self.mod.read_tpc_scan(FakeBar(regs))
        self.assertEqual(scan["name"], "AD102")
        self.assertEqual(scan["reconf"][0], 1)
        self.assertEqual(scan["reconf"][6], 0)  # mapped 0x820B94, not 0x8207A0
        self.assertEqual(scan["reconf"][8], 1)
        self.assertEqual(scan["opt"][10], 0x3F)
        self.assertEqual(scan["defective"][10], 0x3F)
        self.assertEqual(scan["disable_cp"][10], 0x0C)
        self.assertEqual(scan["opt"][11], 0x01)
        self.assertEqual(scan["defective"][11], 0x02)
        self.assertEqual(scan["disable_cp"][11], 0x02)
        self.assertEqual(scan["matrix"]["reconf_off_tpcs"], 1)
        self.assertEqual(scan["matrix"]["defect_tpcs"], 6)

    def test_read_tpc_scan_blackwell_gb203_5070ti_real_status_vector(self):
        # Issue #237 comment 8155027215 (Gigabyte RTX 5070 Ti, 10de:2c05):
        # 7 GPC x 6 TPC = 42/84 SM full die; STATUS_OPT_GPC=0x0f81 disables
        # GPC0 (bit0; bits7..11 sentinel), STATUS_TPC=ff/c1/c0..c0 ->
        # GPC1.TPC0 off, GPC2..6 full = 35/42 TPC = 70/84 SM.
        mod = self.mod
        regs = {
            0x0000_0000: 0x1B30_00A1,
            mod.PTOP_SCAL_NUM_GPCS: 7,
            mod.PTOP_SCAL_TPC_GPC: 6,
            0x0082_0C1C: 0x0000_0F81,
        }
        for g, row in enumerate([0xFF, 0xC1, 0xC0, 0xC0, 0xC0, 0xC0, 0xC0]):
            regs[0x0082_0C38 + 4 * g] = row
        for g in range(8):
            regs[mod.AMPADA_TPC_DEFECTIVE[g]] = 0xBADF_5040
            regs[mod.AMPADA_TPC_DISABLE_CP[g]] = 0xBADF_5040
        bar = FakeBar(regs)
        scan = mod.read_tpc_scan(bar)
        self.assertEqual(scan["widths"], [6] * 7)
        self.assertEqual(scan["matrix"]["active_tpcs"], 35)
        self.assertEqual(scan["matrix"]["active_sms"], 70)
        self.assertEqual(scan["matrix"]["gpc_disabled_tpcs"], 6)
        self.assertEqual(scan["matrix"]["unknown_prot_tpcs"], 1)
        self.assertEqual(scan["matrix"]["bad_gpcs"], 0)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            mod.dump_tpc(bar)
        text = out.getvalue()
        self.assertIn("--- tpc (per-GPC floorsweep; die-aware; STATUS bit n = TPC n of that GPC fused OFF; read-only) ---", text)
        self.assertIn("TPC die: GB203 (PMC_BOOT_0=0x1b3000a1 die=0x1b3; "
                      "7 GPC x 6 TPC x 2 SM = 42 TPC / 84 SM full die)", text)
        self.assertIn("total: 35/42 TPC active = 70/84 SM", text)
        self.assertIn("0 TPC / 0 SM (GPC disabled)", text)
        self.assertIn("[DEF/CP map n/a]", text)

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
        self.assertIn("cuts: 0 fuse/OFF (yellow), 0 RECONF (orange), "
                      "1 protected defect DEF", text)
        self.assertIn("every per-TPC cut carries a DEF/CP marker", text)
        self.assertIn("5-TPC/GPC die - STATUS bit 5 is hardwired 1 and ignored", text)
        self.assertIn("layers: STATUS = OPT | (RECONF & ~OVR) | CTRL", text)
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
        for mask in (0x41, 0xBADF_5040):
            with self.subTest(mask=hex(mask)):
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    self.mod.dump_tpc(FakeBar({**regs, 0x0082_0C1C: mask}))
                self.assertNotIn("46-SM SKU", out.getvalue())


class Tu11xUnlockVerdictTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def _regs(self, overrides=None):
        mod = self.mod
        regs = {
            0x0000_0000: 0x1670_00A1,  # TU117
            0x0040_9650: 0xFFFF_FF8F,  # FEAT_PLM closed (not the carrier)
            0x0040_9664: 0x6424_5144,  # factory SS0 (not the carrier)
            0x0040_966C: 0x0000_0005,  # factory SS1 (not the carrier)
            mod.TU11X_EN_SW_OVERRIDE: 1,
            mod.TU11X_OPT_PRIV_SEC_EN: 1,
            mod.TU11X_OPT_GSP_DEBUG_DIS: 1,
            mod.TU11X_XP3G_OVR0: 1,
            mod.TU11X_XVE_LINK_CAP: 0x0045_3D03,
            mod.TU11X_XVE_LINK_CAP2: 0x0000_000E,
            0x0002_1C38: 0x30,
            0x0002_1C3C: 0x30,
            0x0002_1C1C: 0,
        }
        if overrides:
            regs.update(overrides)
        return regs

    def test_tu11x_fuse_state_accepts_unlocked_shape(self):
        st = self.mod.tu11x_fuse_state(FakeBar(self._regs()))
        self.assertTrue(st["shadows_ok"])
        self.assertTrue(st["policy_ok"])
        self.assertTrue(st["capability_ok"])
        self.assertTrue(st["unlocked"])

    def test_tu11x_fuse_state_rejects_stock_policy_despite_factory_ss(self):
        regs = self._regs({
            self.mod.TU11X_XP3G_OVR0: 0,
            self.mod.TU11X_XVE_PRIV_MISC1: 0x2034_0500,
        })
        st = self.mod.tu11x_fuse_state(FakeBar(regs))
        self.assertTrue(st["shadows_ok"])
        self.assertFalse(st["policy_ok"])
        self.assertFalse(st["unlocked"])

    def test_tu11x_fuse_state_rejects_nonzero_or_poisoned_speed_row(self):
        mod = self.mod
        for row, val in (
            (mod.TU11X_OPT_SM_SPEED_SELECT_START, 2),
            (mod.TU11X_OPT_SM_SPEED_SELECT_START + 4 * 6 - 4, 0xBADF_5040),
        ):
            st = mod.tu11x_fuse_state(FakeBar(self._regs({row: val})))
            self.assertFalse(st["shadows_ok"], f"row {row:#x} = {val:#x}")

    def test_report_tu11x_unlocked_verdict_is_not_feat_ss_based(self):
        regs = self._regs()
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.mod.report(FakeBar(regs))
        text = out.getvalue()
        self.assertIn("[PASS] TU11x fuse-shadow:", text)
        self.assertIn("[PASS] TU11x Gen3 policy:", text)
        self.assertIn("[INFO] SS:", text)
        self.assertIn("VERDICT: UNLOCKED (TU11x fuse-shadow state live", text)
        self.assertNotIn("NOT_UNLOCKED", text)
        self.assertNotIn("SS gone", text)
        self.assertIn("effective SM rate needs a benchmark", text)

    def test_report_tu11x_stock_policy_stays_not_unlocked(self):
        regs = self._regs({
            self.mod.TU11X_XP3G_OVR0: 0,
            self.mod.TU11X_XVE_PRIV_MISC1: 0x2034_0500,
        })
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.mod.report(FakeBar(regs))
        text = out.getvalue()
        self.assertIn("[PASS] TU11x fuse-shadow:", text)
        self.assertIn("[FAIL] TU11x Gen3 policy:", text)
        self.assertIn("VERDICT: not unlocked", text)


class TuringTpcScanTests(unittest.TestCase):
    """TU102 T10 evidence card: 28/36 TPC stock (GPC0 whole-off, DEF at
    GPC1.TPC4 + GPC5.TPC1), 30/36 with the two DEF TPCs enabled."""

    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()
        regs = {
            0x0000_0000: 0x1620_00A1,  # TU102
            0x0002_1040: 1,            # EN_SW_OVERRIDE
            0x0002_1C1C: 0x01,         # STAT_GPC: GPC0 whole disabled
            0x0002_2470: 0x0000_1234,  # PTOP_FS_STATUS
        }
        status = [0x3F, 0x10, 0, 0, 0, 0x02]
        defective = [0x01, 0x10, 0, 0, 0, 0x02]
        for gpc in range(6):
            regs[0x0002_1C38 + 4 * gpc] = status[gpc]
            regs[0x0002_1760 + 4 * gpc] = 0 if gpc == 0 else status[gpc]
            regs[0x0002_1838 + 4 * gpc] = 0
            regs[cls.mod.TURING_TPC_DEFECTIVE[gpc]] = defective[gpc]
            regs[cls.mod.TURING_TPC_DISABLE_CP[gpc]] = defective[gpc]
        cls.regs = regs

    def test_read_tpc_scan_tu102_stock_matrix(self):
        scan = self.mod.read_tpc_scan(FakeBar(self.regs))
        self.assertTrue(scan["is_turing"])
        self.assertEqual(scan["name"], "TU102")
        self.assertEqual(scan["full_tpcs"], 36)
        self.assertEqual(scan["full_sms"], 72)
        m = scan["matrix"]
        self.assertEqual(m["active_tpcs"], 28)
        self.assertEqual(m["active_sms"], 56)
        self.assertEqual(m["defect_tpcs"], 3)
        self.assertEqual(m["gpc_disabled_tpcs"], 5)
        self.assertEqual(m["disable_off_tpcs"], 0)
        self.assertEqual(scan["en_sw_override"], 1)
        self.assertEqual(scan["ptop_fs_status"], 0x1234)
        self.assertEqual(scan["reconf"], [])
        self.assertEqual(scan["ovr"], [])
        rows = [l for l in m["lines"] if l.startswith("  GPC")]
        self.assertNotIn("[REC]", "\n".join(rows))
        self.assertTrue(scan["masks_consistent"])
        self.assertTrue(scan["reverse_shadow"])
        self.assertTrue(scan["tpc_consistent"])
        gpc0 = next(l for l in m["lines"] if l.startswith("  GPC0"))
        self.assertIn("GPC disabled", gpc0)
        self.assertEqual(gpc0.count("[DEF]"), 1)
        self.assertEqual(gpc0.count("[OFF]"), 5)

    def test_unreadable_tu102_gpc_mask_keeps_raw_rows_only(self):
        regs = {**self.regs, 0x0002_1C1C: 0xFFFF_FFFF}
        for render in (self.mod.dump_tpc, self.mod.print_turing_pipeline_check):
            with self.subTest(report=render.__name__):
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    render(FakeBar(regs))
                text = out.getvalue()
                self.assertIn("[FAIL] TPC reverse shadow: STAT_GPC unreadable", text)
                self.assertIn("STAT_GPC=0xffffffff [unreadable]", text)
                self.assertIn("GPC1   0x00000010", text)
                self.assertNotIn("active_tpcs=", text)
                self.assertNotIn("cuts:", text)

    def test_dump_tpc_tu102_ssdiag_table_and_reverse_shadow(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.mod.dump_tpc(FakeBar(self.regs))
        text = out.getvalue()
        self.assertIn("TPC die: TU102", text)
        self.assertIn("GPC    STATUS      OPT         CTRL        DEFECTIVE   DISABLE_CP",
                      text)
        self.assertIn("GPC1   0x00000010", text)
        self.assertIn("STAT_GPC=0x00000001", text)
        self.assertIn("PTOP_FS_STATUS(0x022470)=0x00001234", text)
        self.assertIn("[PASS] TPC reverse shadow: active_tpcs=28 active_sms=56 "
                      "(EN_SW_OVERRIDE=0x00000001; TU102 full-die baseline 72 SM)", text)
        self.assertIn("total: 28/36 TPC active = 56/72 SM", text)
        self.assertIn("cuts: 0 fuse/OFF (yellow), 0 RECONF (orange), "
                      "3 protected defect DEF, 5 TPC in GPC-disabled rows", text)

    def test_report_turing_invokes_tpc_matrix(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.mod.report(FakeBar(self.regs))
        text = out.getvalue()
        self.assertIn("--- turing one-shot pipeline check (read-only) ---", text)
        self.assertIn("TPC die: TU102", text)
        self.assertIn("total: 28/36 TPC active = 56/72 SM", text)
        self.assertIn("PTOP_FS_STATUS(0x022470)=0x00001234", text)

    def test_report_section_order_matches_windows_ssdiag(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.mod.report(FakeBar(self.regs))
        text = out.getvalue()
        headings = [
            "  --- core/debug block ---",
            "  --- FEAT cluster (all mapped families, cross-visibility) ---",
            "  --- family-specific lines (safe reads; badf on the wrong die is expected) ---",
            "  --- pcie/gen2 probe (field round 3 union: cmp50hx patch04 + cmpunlocker 0007 + bar1 + L2) ---",
            "  --- ampere/ada FEAT sweep (M1 cluster) ---",
            "  --- PLM survey (cmp170hx 26-register union) ---",
            "  --- ga100 vfi dictionary (kate-land/ga100vfi; read-only, cross-die probe) ---",
            "  --- i237 disassembly round (595.44.15-sourced; read-only) ---",
            "  --- ga100-ff-tools cross round (kprinssu map; read-only) ---",
            "  --- turing fuse bank (ga100 dictionary at -0x7FF000; #13 / cold-values TU104) ---",
            "  --- turing mirror probe (0x820xxx vs -0x800000 vs -0x7FF000; open-questions #13) ---",
            "  --- topology (GR_TOPO / PTOP / PRI ringmaster; read-only) ---",
            "  --- turing one-shot pipeline check (read-only) ---",
            "  VERDICT:",
            "  CANARY:",
        ]
        positions = [text.find(h) for h in headings]
        for h, pos in zip(headings, positions):
            self.assertGreaterEqual(pos, 0, f"missing section head: {h}")
        self.assertEqual(positions, sorted(positions),
                         "report section order must match Windows ssdiag")

    def test_hx32_source_has_no_literal_esc_control_bytes(self):
        raw = TOOL_PATH.read_bytes()
        self.assertNotIn(b"\x1b", raw,
                         "hx32/paint must use portable \\x1b escapes, not raw ESC bytes")


if __name__ == "__main__":
    unittest.main()
