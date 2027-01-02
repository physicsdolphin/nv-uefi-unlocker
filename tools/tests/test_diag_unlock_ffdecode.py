# SPDX-License-Identifier: GPL-2.0-only
"""Offline tests for the diag-unlock.py FF-pool decode (ssdiag 0.8.20/0.8.21
parity).  The decoder is pure output over captured rows; these tests pin the
grammar pieces that carry the falsifiable claims: bit5 type separation,
last-writer-wins overlay, 11-bit packing with the per-card device-id control,
run auto-selection, and the GA100 Kate fields on the archived two-card dump.
"""

import contextlib
import importlib.util
import io
import json
from pathlib import Path
import re
import unittest


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"
REPO_ROOT = Path(__file__).resolve().parents[2]
GA100_JSON = (REPO_ROOT
              / "reference" / "ga100-fuse-re" / "artifacts"
              / "ga100-fuse-dump-2026-10-02.json")
GA106_ARCHIVES = {
    "2504": (REPO_ROOT / "docs" / "evidence" / "ga106-2504"
             / "ssdiag-0823-fuserows-3060-unlocked.log"),
    "2520": (REPO_ROOT / "docs" / "evidence" / "issue685-2507-2520-aon42-0102"
             / "ssdiag-0916-fuserows-2520-sanitized.log"),
    "2507": (REPO_ROOT / "docs" / "evidence" / "issue685-2507-2520-aon42-0102"
             / "ssdiag-0916-fuserows-2507-sanitized.log"),
}


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class FfScanTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def test_bit5_separates_type_from_chain(self):
        # chain=1, bit5=1 (IFF type), index=19, data=0x1234.
        w = (0x1234 << 16) | (19 << 6) | (1 << 5) | 1
        s = self.mod._ff_scan({0xDE: w}, 0xDE, 0xDE)
        self.assertEqual(s["records"][0]["chain"], 1)
        self.assertEqual(s["records"][0]["kind"], 1)
        self.assertEqual(s["type1"], [0xDE])
        self.assertEqual(s["overlay"], {})

    def test_last_writer_wins_and_badf_quarantine(self):
        # A6000 quad-3: chain2/index7 at 0x120 (data 0x0040) and 0x124
        # (data 0x0020); a badf row must not enter the overlay.
        m = {
            0x11F: 0xBADF_5040,
            0x120: (0x0040 << 16) | (7 << 6) | 2,
            0x124: (0x0020 << 16) | (7 << 6) | 2,
        }
        s = self.mod._ff_scan(m, 0x11F, 0x124)
        self.assertEqual(s["badf"], [(0x11F, 0xBADF_5040)])
        self.assertEqual(len(s["records"]), 2)
        self.assertEqual(s["overlay"][(2, 7)], (0x0020, 0x124))
        self.assertEqual(s["dups"], [((2, 7), [0x120, 0x124])])

    def test_region_selection_prefers_the_11bit_valid_run(self):
        # Ada-style capture: two filler runs first, the real pool later.
        m = {}
        for r in range(0xEF, 0xF4):
            m[r] = 0x0001_0001
        for r in range(0x100, 0x103):
            m[r] = 0x0101_0101
        for i, r in enumerate(range(0x120, 0x12B)):
            m[r] = (0x01F8 << 16) | (i << 6) | 1
        runs = self.mod._ff_runs(m, 0xEF, 0x1C0)
        self.assertEqual(runs, [(0xEF, 0xF3), (0x100, 0x102), (0x120, 0x12A)])
        scores = [self.mod._ff_run_score(m, a, b) for (a, b) in runs]
        self.assertEqual(scores, [0, 0, 11])


class BitmapTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def test_find16_lsb_first_offsets(self):
        bits = [0] * 40
        bits[14] = 1
        bm = self.mod._FfBitmap(bits, 1, 0, 0, [])
        self.assertEqual(bm.find16(0x0001), [14])
        self.assertEqual(bm.find16(0x0008), [11])

    def test_11bit_packing_puts_device_id_at_bit_531(self):
        # A6000 chain2: idx0x30 data=0x0c00, idx0x31 data=0x0110.
        # chunk = data>>3 -> 0x180 and 0x022; 0x180>>3=0x30 and
        # 0x022<<8=0x2200 assemble 0x2230 starting at 0x30*11+531-528...
        # the observed hit offset is bit 531.
        ov = {
            (2, 0x30): (0x0C00, 0x121),
            (2, 0x31): (0x0110, 0x121),
        }
        bm, skipped = self.mod._ff_bitmap(ov, self.mod.DATA_11BIT_MASK)
        self.assertEqual(skipped, 0)
        self.assertIn(531, bm[2].find16(0x2230))

    def test_reserved_bit_records_are_skipped(self):
        ov = {
            (2, 0x30): (0x0C01, 0x121),  # data[2:0] not zero
            (2, 0x31): (0x8000, 0x122),  # data[15] not zero
        }
        bm, skipped = self.mod._ff_bitmap(ov, self.mod.DATA_11BIT_MASK)
        self.assertEqual(skipped, 2)
        self.assertEqual(bm, {})


class ChainFieldTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def test_cross_block_device_id_and_missing_marker(self):
        # GA100 card0: blocks 37/38 read 0x4184, block 39 reads 0x0782.
        # DEVIDA [608:593] and DEVIDB [624:609] are 0x20c2, not 0x4184.
        ov = {
            (2, 37): (0x4184, 0x11D),
            (2, 38): (0x4184, 0x11E),
            (2, 39): (0x0782, 0x11F),
        }
        self.assertEqual(self.mod._chain_field(ov, 2, 593, 16), (0x20C2, 0))
        self.assertEqual(self.mod._chain_field(ov, 2, 609, 16), (0x20C2, 0))
        # No block 8 record: the GPC field reads zero and is flagged.
        self.assertEqual(self.mod._chain_field(ov, 1, 131, 8), (0, 1))


class Ga100ArchiveTests(unittest.TestCase):
    """The Kate field map against the archived two-card GA100 dump."""

    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()
        if not GA100_JSON.is_file():
            raise unittest.SkipTest(
                f"archived GA100 dump not present: {GA100_JSON}")
        with open(GA100_JSON, encoding="utf-8") as f:
            cls.cards = json.load(f)

    def _overlay(self, card):
        m = {int(k): v for k, v in card["main_rows"].items()}
        s = self.mod._ff_scan(m, 0xDE, 0x1E6)
        return s["overlay"]

    def test_card0_fields(self):
        ov = self._overlay(self.cards[0])
        self.assertEqual(self.mod._chain_field(ov, 1, 83, 24)[0], 0xC0330C)
        self.assertEqual(self.mod._chain_field(ov, 1, 107, 24)[0], 0xC0330C)
        self.assertEqual(self.mod._chain_field(ov, 1, 131, 8)[0], 0x23)
        self.assertEqual(self.mod._chain_field(ov, 1, 307, 12)[0], 0x852)
        self.assertEqual(self.mod._chain_field(ov, 1, 368, 3)[0], 0x7)
        self.assertEqual(self.mod._chain_field(ov, 1, 372, 8)[0], 0xFE)
        self.assertEqual(self.mod._chain_field(ov, 2, 593, 16)[0], 0x20C2)
        self.assertEqual(self.mod._chain_field(ov, 2, 609, 16)[0], 0x20C2)

    def test_card1_fields_are_sku_specific(self):
        ov = self._overlay(self.cards[1])
        # Same die, Samsung 10G: DEVIDA differs, DEVIDB still carries 0x20c2;
        # the FBP mask differs while the compute masks do not.
        self.assertEqual(self.mod._chain_field(ov, 2, 593, 16)[0], 0x2082)
        self.assertEqual(self.mod._chain_field(ov, 2, 609, 16)[0], 0x20C2)
        self.assertEqual(self.mod._chain_field(ov, 1, 307, 12)[0], 0x024)
        self.assertEqual(self.mod._chain_field(ov, 1, 131, 8)[0], 0x23)
        self.assertEqual(self.mod._chain_field(ov, 1, 251, 24)[0], 0x03803F)


class Ga106TriangulationTests(unittest.TestCase):
    """Clean-room three-card GA106 FF-bitmap triangulation parsed from archived logs.

    Parses the checked-in ssdiag --fuserows --fuse-window captures for all three
    GA106 SKUs (RTX 3060 Laptop 10de:2520 full die, RTX 3060 12 GB 10de:2504,
    and RTX 3050 8 GB 10de:2507) and verifies that the seven pinned FF-bitmap
    fields match each card's same-run live 0x82xxxx shadow registers bit-for-bit.
    """

    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()
        cls.cards = {}
        for sku, path in GA106_ARCHIVES.items():
            if not path.is_file():
                raise unittest.SkipTest(f"archived GA106 dump not present: {path}")
            text = path.read_text(encoding="utf-8", errors="replace")
            rows = cls._parse_fuserows(text)
            win = cls._parse_fuse_window(text)
            scan = cls.mod._ff_scan(rows, 0x0EF, 0x21D)
            bm, skipped = cls.mod._ff_bitmap(scan["overlay"], cls.mod.DATA_11BIT_MASK)
            cls.cards[sku] = {
                "rows": rows,
                "win": win,
                "scan": scan,
                "bm": bm,
                "skipped": skipped,
            }

    @staticmethod
    def _parse_fuserows(text):
        rows = {}
        for m in re.finditer(r"^FUSEROW 0x([0-9a-fA-F]+)\s*=\s*0x([0-9a-fA-F]+)",
                             text, re.MULTILINE):
            rows[int(m.group(1), 16)] = int(m.group(2), 16)
        return rows

    @staticmethod
    def _parse_fuse_window(text):
        regs = {}
        in_win = False
        for line in text.splitlines():
            if line.startswith("--- FUSE WINDOW SWEEP"):
                in_win = True
                continue
            if not in_win:
                continue
            m = re.match(r"^\s+0x([0-9a-fA-F]{8})\s+(.+)$", line)
            if not m:
                continue
            base = int(m.group(1), 16)
            for idx_w, tok in enumerate(m.group(2).split()):
                if tok.startswith("0x"):
                    regs[base + 4 * idx_w] = int(tok, 16)
        return regs

    @staticmethod
    def _extract(bm, start, width):
        val = 0
        for i in range(width):
            idx = start + i
            if idx < len(bm.bits) and bm.bits[idx]:
                val |= 1 << i
        return val

    def test_ga106_archived_ff_pools_have_zero_11bit_violations(self):
        expected_counts = {"2520": 65, "2504": 72, "2507": 76}
        for sku, exp_n in expected_counts.items():
            card = self.cards[sku]
            self.assertEqual(card["skipped"], 0, f"{sku} had 11-bit signature violations")
            self.assertEqual(len(card["scan"]["records"]), exp_n, f"{sku} FF record count")
            self.assertEqual(card["scan"]["type1"], [], f"{sku} unexpected type=1 in FF pool")

    def test_ga106_chain2_devida_and_devidb_match_live_window(self):
        # Chain 2: DEVIDA sits at bit 508 (0x8204d8), DEVIDB at bit 524 (0x82056c).
        # The 2504-only hit at bit 140 does not recur on 2520 or 2507.
        for sku, card in self.cards.items():
            bm2 = card["bm"][2]
            live_devida = card["win"][0x008204D8]
            live_devidb = card["win"][0x0082056C]
            self.assertEqual(live_devida, int(sku, 16))
            self.assertIn(508, bm2.find16(live_devida), f"{sku} DEVIDA at bit 508")
            self.assertIn(524, bm2.find16(live_devidb), f"{sku} DEVIDB at bit 524")
            self.assertEqual(self._extract(bm2, 508, 16), live_devida)
            self.assertEqual(self._extract(bm2, 524, 16), live_devidb)
        self.assertIn(140, self.cards["2504"]["bm"][2].find16(0x2504))
        self.assertNotIn(140, self.cards["2520"]["bm"][2].find16(0x2520))
        self.assertNotIn(140, self.cards["2507"]["bm"][2].find16(0x2507))

    def test_ga106_chain1_tpc_pes_and_l2_match_live_window(self):
        # Compare FF chain 1 bitmap fields directly against each card's own
        # same-run 0x82xxxx shadow registers parsed from the archived logs:
        #   OPT_TPC_GPC0_DISABLE    (0x820760): bits 103..107 (w=5)
        #   OPT_PES_GPC0_DISABLE    (0x820690): bits 145..147 (w=3)
        #   OPT_ROP_L2_DISABLE_FBP0 (0x821200): bits 226..233 (w=8)
        #   OPT_ROP_L2_DISABLE_FBP1 (0x821204): bits 234..241 (w=8)
        #   OPT_ROP_L2_DISABLE_FBP2 (0x821208): bits 242..249 (w=8)
        fields = [
            ("OPT_TPC_GPC0_DISABLE", 103, 5, 0x00820760),
            ("OPT_PES_GPC0_DISABLE", 145, 3, 0x00820690),
            ("OPT_ROP_L2_DISABLE_FBP0", 226, 8, 0x00821200),
            ("OPT_ROP_L2_DISABLE_FBP1", 234, 8, 0x00821204),
            ("OPT_ROP_L2_DISABLE_FBP2", 242, 8, 0x00821208),
        ]
        for sku, card in self.cards.items():
            bm1 = card["bm"][1]
            win = card["win"]
            for name, bit, width, reg in fields:
                # Zero-valued window registers are omitted by ssdiag sweep.
                live_val = win.get(reg, 0)
                ff_val = self._extract(bm1, bit, width)
                self.assertEqual(
                    ff_val,
                    live_val,
                    f"GA106 {sku} {name} (c1 bits {bit}..{bit+width-1}) != live {reg:#010x}",
                )

    def test_ga106_hard_pri_red_defective_row_018_019(self):
        expected = {
            "2520": 0x00000000,
            "2504": 0x00000008,
            "2507": 0x0C002080,
        }
        for sku, exp_val in expected.items():
            rows = self.cards[sku]["rows"]
            self.assertEqual(rows[0x18], exp_val, f"{sku} row 0x18")
            self.assertEqual(rows[0x19], exp_val, f"{sku} row 0x19 PRI/RED parity")


if __name__ == "__main__":
    unittest.main()
