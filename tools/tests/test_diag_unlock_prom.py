# SPDX-License-Identifier: GPL-2.0-only

import contextlib
import importlib.util
import io
from pathlib import Path
import struct
import subprocess
import sys
import unittest


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def write_pci_rom(buf: bytearray, off: int, tag: bytes, code_type: int, blocks_512: int):
    buf[off : off + 2] = b"\x55\xaa"
    struct.pack_into("<H", buf, off + 0x18, 0x20)
    p = off + 0x20
    buf[p : p + 4] = tag
    struct.pack_into("<H", buf, p + 0x0A, 0x18)
    struct.pack_into("<H", buf, p + 0x10, blocks_512)
    buf[p + 0x14] = code_type


def write_bit(buf: bytearray, bit_off: int, token_data_raw_ptr: int):
    struct.pack_into("<H", buf, bit_off, 0xB8FF)
    buf[bit_off + 2 : bit_off + 6] = b"BIT\x00"
    struct.pack_into("<H", buf, bit_off + 6, 0x0100)
    buf[bit_off + 8] = 12  # hdr_size
    buf[bit_off + 9] = 6   # stride
    buf[bit_off + 10] = 1  # token_count
    buf[bit_off + 11] = (256 - (sum(buf[bit_off : bit_off + 11]) & 0xFF)) & 0xFF
    tok = bit_off + 12
    buf[tok] = 0x70
    buf[tok + 1] = 0x02
    struct.pack_into("<H", buf, tok + 2, 4)
    struct.pack_into("<H", buf, tok + 4, token_data_raw_ptr)


class DiagUnlockPromBitTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_blackwell_gb205_family_maps_to_823_bank(self):
        for boot0 in (0x1B5_000A1, 0x1B6_000A1, 0x1A0_000A1, 0x2112_0000):
            fam, regs = self.mod.family_of(boot0)
            self.assertTrue(fam.startswith("blackwell"))
            self.assertEqual(regs["plm"], 0x0082_3804)
            self.assertEqual(regs["readout"], 0x0082_3818)

    def test_hopper_family_maps_to_823_bank_and_full_scan(self):
        # Hopper GH100 (H100/H200, die 0x180) uses the shared 0x823xxx FEAT
        # bank for the read-only full scan (2026-12-28 H200 10de:2335).
        fam, regs = self.mod.family_of(0x1800_00A1)
        self.assertEqual(fam, "hopper")
        self.assertEqual(regs["plm"], 0x0082_3804)
        self.assertEqual(regs["ss0"], 0x0082_381C)
        self.assertEqual(regs["ss1"], 0x0082_3820)
        self.assertEqual(regs["readout"], 0x0082_3818)
        self.assertEqual(self.mod.family_verdict_by_devid(0x2335),
                         ("hopper (GH100 H100/H200)", False))
        d = self.mod.die_by_boot0(0x1800_00A1)
        self.assertEqual(d["name"], "GH100")
        self.assertEqual(len(d["widths"]), 8)
        self.assertEqual(set(d["widths"]), {9})

        class MockBar:
            def rd(self, off):
                return {
                    0x0000_0000: 0x1800_00A1,
                    0x0082_3804: 0xFFFF_FF8F,
                    0x0082_3818: 0x0041_0080,
                    0x0082_381C: 0x1234_5678,
                    0x0082_3820: 0x0000_0005,
                    0x0002_2430: 8,
                    0x0002_2434: 9,
                }.get(off, 0)

        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            st = self.mod.report(MockBar())
        text = out.getvalue()
        self.assertEqual(st[0], "hopper")
        self.assertNotIn("FEAT addresses not mapped for this family", text)
        self.assertIn("FEAT cluster (all mapped families, cross-visibility)", text)
        self.assertIn("0x00823804= 0xffffff8f (closed (stock))", text)
        self.assertIn("PTOP topology (0x22430/34/38/3c) GPC=8 TPC/GPC=9", text)
        self.assertIn(
            "topology: GH100: 8 GPC x 9 TPC x 2 SM = 72 TPC / 144 SM full die (die table)",
            text)
        self.assertIn("DIE topology: GH100", text)
        self.assertIn("FAMILY NOTE: Hopper GH100", text)
        self.assertIn("ampere/ada/hopper one-shot GPC/TPC check", text)
        self.assertIn("tpc (per-GPC floorsweep", text)
        self.assertIn("gr_plan (PGRAPH planning plane per GPC slot, stride 0x10000; legacy Ampere layout", text)
        self.assertIn("Hopper GH100 uses this 0x10000 physical-slot stride", text)
        self.assertIn("FUSEROWS PRECHECK: FUSECTRL_PLM 0x008200f8=0x00000000 bit4=0", text)
        self.assertNotIn("reapply available", text)

    def test_ptop_summary_uses_die_table_and_ptop_fallback(self):
        mod = self.mod
        self.assertEqual(
            mod.ptop_topology_summary(0x1930_00A1, False, 7, 6),
            "AD103: 7 GPC (6/6/6/4/6/6/6 TPC/GPC) x 2 SM = 40 TPC / 80 SM full die (die table)")
        self.assertEqual(
            mod.ptop_topology_summary(0xB720_00A1, False, 7, 6),
            "GA102: 7 GPC x 6 TPC x 2 SM = 42 TPC / 84 SM full die (die table)")
        self.assertEqual(
            mod.ptop_topology_summary(0x1B30_00A1, True, 7, 6),
            "GB203: 7 GPC x 6 TPC x 2 SM = 42 TPC / 84 SM full die (die table)")
        self.assertEqual(
            mod.ptop_topology_summary(0x1B20_00A1, True, 12, 8),
            "GB202: 12 GPC x 8 TPC x 2 SM = 96 TPC / 192 SM full die (die table)")
        self.assertEqual(
            mod.ptop_topology_summary(0x1B60_00A1, True, 3, 6),
            "GB206: 3 GPC x 6 TPC x 2 SM = 18 TPC / 36 SM full die (die table)")
        self.assertEqual(
            mod.ptop_topology_summary(0x2112_0000, True, 12, 8),
            "GB202: 12 GPC x 8 TPC x 2 SM = 96 TPC / 192 SM full die (die table)")
        self.assertEqual(
            mod.ptop_topology_summary(0x1F00_00A1, False, 4, 5),
            "PTOP GPC=4 TPC/GPC=5 (no die-table entry; per-GPC widths unknown)")
        # Known dies resolve from the table even if PTOP is unreadable; an
        # unknown die still needs readable nonzero PTOP fields.
        self.assertEqual(
            mod.ptop_topology_summary(0x1B30_00A1, True, 0xBADF_5040, 6),
            "GB203: 7 GPC x 6 TPC x 2 SM = 42 TPC / 84 SM full die (die table)")
        self.assertIsNone(mod.ptop_topology_summary(0x1F00_00A1, False, 0xBADF_5040, 6))
        self.assertIsNone(mod.ptop_topology_summary(0x1F00_00A1, False, 0, 0))

    def test_hopper_fuserows_gate_is_h100_only_and_requires_open_plm(self):
        mod = self.mod

        class PlmBar:
            def __init__(self, v):
                self.v = v

            def rd(self, off):
                assert off == 0x0082_00F8
                return self.v

        ok, msg = mod.hopper_fuserows_gate(PlmBar(0xFFFF_FFFF), 0x2330)
        self.assertTrue(ok)
        self.assertIn("host-write open", msg)
        ok, msg = mod.hopper_fuserows_gate(PlmBar(0xFFFF_FFFF), 0x2335)
        self.assertFalse(ok)
        self.assertIn("H200", msg)
        ok, msg = mod.hopper_fuserows_gate(PlmBar(0xFFFF_FF8F), 0x2330)
        self.assertFalse(ok)
        self.assertIn("PL0-write CLOSED", msg)
        self.assertFalse(mod.hopper_fuserows_gate(PlmBar(0xFFFF_FF8F), 0x2335)[0])
        self.assertFalse(mod.hopper_fuserows_gate(PlmBar(0xFFFF_FFFF), None)[0])

        # H100 field guard words (FUSECTRL idle, CRC 0x54555555, DEBUG 0x400000).
        class GuardBar:
            def rd(self, off):
                return {
                    0x0082_0000: 0xE004_0000,
                    0x0082_0070: 0x5455_5555,
                    0x0082_0060: 0x0040_0000,
                }.get(off, 0)

        self.assertIsNone(mod._fuse_guard_ok(GuardBar(), 0x0082_0000))

    def test_blackwell_report_includes_aux_rows_and_tpc_ctrl_parity(self):
        rows = dict(self.mod.BLACKWELL_ROWS)
        self.assertEqual(rows["SM_ISSUE_RATE_MODIFIER"], 0x0050_4204)
        self.assertEqual(rows["SEC2_PLM"], 0x0084_03C4)

        class MockBar:
            def rd(self, off):
                return {
                    0x0000_0000: 0x1B50_00A1,
                    0x0082_3804: 0xFFFF_FB8F,
                    0x0082_3818: 0x00C3_6180,
                    0x0082_381C: 0x5602_7063,
                    0x0082_3820: 0x0003_2004,
                    0x0050_4204: 5,
                    0x0084_03C4: 0x0000_0B0F,
                }.get(off, 0)

        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            st = self.mod.report(MockBar())
        text = out.getvalue()
        self.assertEqual(st[0], "blackwell-gb2")
        self.assertIn("TPC_CTRL (0x820838+4g, 12 GPCs):", text)
        self.assertIn("SM_ISSUE_RATE_MODIFIER = 0x00000005", text)
        self.assertIn("SEC2_PLM               = 0x00000b0f", text)
        self.assertIn("fields 0 0 3 0 3 3 0 3 0 - not rates", text)
        self.assertIn("gr_plan (PGRAPH planning plane per active GPC slot, stride 0x10000; "
                      "Blackwell GB20x layout", text)
        self.assertIn("tpc (per-GPC floorsweep; die-aware; STATUS bit n = TPC n", text)

    def test_prom_bit_blackwell_v6_with_ff_padding_bogus_55aa_null_slots_and_oob(self):
        rom = bytearray(b"\xff" * 0x4000)
        # Bogus 0x55AA at 0x400 with PCIR ptr = 0 (like GB205 0x33c00)
        rom[0x400:0x402] = b"\x55\xaa"
        struct.pack_into("<H", rom, 0x418, 0)

        write_pci_rom(rom, 0x600, b"PCIR", 0x00, 2)
        write_pci_rom(rom, 0xA00, b"PCIR", 0x03, 2)
        write_pci_rom(rom, 0xE00, b"NPDS", 0xE0, 4)

        write_bit(rom, 0x680, 0x0100)
        struct.pack_into("<I", rom, 0x700, 0x0600)

        tbl = 0x1000
        rom[tbl : tbl + 4] = bytes([1, 6, 6, 4])
        rom[tbl + 6 : tbl + 12] = b"\x00" * 6  # empty slot 0
        rom[tbl + 12] = 0x23
        rom[tbl + 13] = 0x0E
        struct.pack_into("<I", rom, tbl + 14, 0x1000)
        rom[tbl + 18 : tbl + 24] = b"\x00" * 6  # empty slot 2
        rom[tbl + 24] = 0x24
        rom[tbl + 25] = 0x0F
        struct.pack_into("<I", rom, tbl + 26, 0x5000)  # OOB

        struct.pack_into("<I", rom, 0x1A00, (80 << 16) | (6 << 8) | 0x1F)
        struct.pack_into("<I", rom, 0x1A04, 0x0002_7000)

        rep = self.mod.parse_prom_bit(bytes(rom))
        self.assertIsNone(rep["error"])
        self.assertEqual(len(rep["rom_images"]), 3)
        self.assertEqual(rep["image_base"], 0x600)
        self.assertEqual(rep["expansion_off"], 0x400)
        self.assertEqual(rep["adjust"], 0xA00)
        tbl_rep, = rep["ucode_tables"]
        self.assertEqual(tbl_rep["slot_count"], 4)
        self.assertEqual(tbl_rep["empty_slots"], 2)
        self.assertEqual(len(tbl_rep["entries"]), 2)
        e0, e1 = tbl_rep["entries"]
        self.assertEqual(e0["kind"], "readable")
        self.assertEqual((e0["app_id"], e0["target_id"]), (0x23, 0x0E))
        self.assertEqual((e0["desc_ver"], e0["desc_size"], e0["encrypted"]), (6, 80, True))
        self.assertEqual(e0["stored_size"], 0x27000)
        self.assertEqual(e0["meta"], {"kind": "v6", "image_start": 0x1A50})
        self.assertEqual(e1, {
            "kind": "oob",
            "app_id": 0x24,
            "target_id": 0x0F,
            "desc_rel": 0x5000,
            "abs_off": 0x5A00,
        })

    def test_prom_bit_v2_and_v3_descriptors(self):
        rom = bytearray(0x2000)
        write_pci_rom(rom, 0x000, b"PCIR", 0x00, 4)
        write_bit(rom, 0x100, 0x0200)
        struct.pack_into("<I", rom, 0x200, 0x0300)
        tbl = 0x300
        rom[tbl : tbl + 4] = bytes([1, 6, 6, 2])
        # Slot 0: V2 plaintext
        rom[tbl + 6] = 0x85
        rom[tbl + 7] = 0x01
        struct.pack_into("<I", rom, tbl + 8, 0x400)
        struct.pack_into("<I", rom, 0x400, (60 << 16) | (2 << 8))
        struct.pack_into("<I", rom, 0x404, 0x8000)
        struct.pack_into("<I", rom, 0x400 + 24, 0x1200)
        struct.pack_into("<I", rom, 0x400 + 32, 0x400)
        struct.pack_into("<I", rom, 0x400 + 36, 0xE00)
        struct.pack_into("<I", rom, 0x400 + 48, 0x600)
        # Slot 1: V3 encrypted
        rom[tbl + 12] = 0x45
        rom[tbl + 13] = 0x01
        struct.pack_into("<I", rom, tbl + 14, 0x500)
        struct.pack_into("<I", rom, 0x500, (44 << 16) | (3 << 8) | 0x04)
        struct.pack_into("<I", rom, 0x504, 0x9000)
        struct.pack_into("<I", rom, 0x508, 0x200)
        struct.pack_into("<H", rom, 0x500 + 36, 0x0400)
        rom[0x500 + 38] = 5
        rom[0x500 + 39] = 2
        struct.pack_into("<H", rom, 0x500 + 40, 0x0003)

        rep = self.mod.parse_prom_bit(bytes(rom))
        self.assertIsNone(rep["error"])
        e0, e1 = rep["ucode_tables"][0]["entries"]
        self.assertEqual((e0["desc_ver"], e0["encrypted"]), (2, False))
        self.assertEqual(e0["meta"]["imem_load"], 0x1200)
        self.assertEqual((e1["desc_ver"], e1["encrypted"]), (3, True))
        self.assertEqual(e1["meta"]["sig_count"], 2)

    def test_prom_bit_vn_expansion_header_and_v3_fwsec(self):
        # 实测 GA104 (10de:2487, VBIOS 94.04.71.40.22) 布局：
        # 0x00 PCIR + 0x03 EFI PCIR + 0xE0 NPDS 使用 NVIDIA "VN" (0x4E56) 头而非 0xAA55。
        rom = bytearray(0x3000)
        write_pci_rom(rom, 0x000, b"PCIR", 0x00, 2)
        write_pci_rom(rom, 0x400, b"PCIR", 0x03, 3)
        write_pci_rom(rom, 0xA00, b"NPDS", 0xE0, 4)
        rom[0xA00:0xA02] = b"VN"
        # Bogus "VN" header with non-0xE0 code_type must not pollute rom_images
        write_pci_rom(rom, 0x1600, b"PCIR", 0x00, 2)
        rom[0x1600:0x1602] = b"VN"

        write_bit(rom, 0x100, 0x0200)
        struct.pack_into("<I", rom, 0x200, 0x1400)
        tbl = 0x1A00
        rom[tbl : tbl + 4] = bytes([1, 6, 6, 2])
        rom[tbl + 6] = 0x45
        rom[tbl + 7] = 0x07
        struct.pack_into("<I", rom, tbl + 8, 0x1600)
        struct.pack_into("<I", rom, 0x1C00, (44 << 16) | (3 << 8) | 0x01)
        struct.pack_into("<I", rom, 0x1C04, 0xE900)
        struct.pack_into("<I", rom, 0x1C08, 0x5A4)
        struct.pack_into("<H", rom, 0x1C00 + 36, 0x0400)
        rom[0x1C00 + 38] = 9
        rom[0x1C00 + 39] = 3
        struct.pack_into("<H", rom, 0x1C00 + 40, 0x0007)

        rom[tbl + 12] = 0x85
        rom[tbl + 13] = 0x07
        struct.pack_into("<I", rom, tbl + 14, 0x1700)
        struct.pack_into("<I", rom, 0x1D00, (44 << 16) | (3 << 8) | 0x01)
        struct.pack_into("<I", rom, 0x1D04, 0xE900)
        struct.pack_into("<I", rom, 0x1D08, 0x5A4)
        struct.pack_into("<H", rom, 0x1D00 + 36, 0x0400)
        rom[0x1D00 + 38] = 9
        rom[0x1D00 + 39] = 3
        struct.pack_into("<H", rom, 0x1D00 + 40, 0x0007)

        rep = self.mod.parse_prom_bit(bytes(rom))
        self.assertIsNone(rep["error"])
        self.assertEqual(len(rep["rom_images"]), 3)
        self.assertEqual(rep["rom_images"][2]["offset"], 0xA00)
        self.assertEqual(rep["rom_images"][2]["code_type"], 0xE0)
        self.assertEqual(rep["expansion_off"], 0x600)
        self.assertEqual(rep["adjust"], 0x600)
        tbl_rep, = rep["ucode_tables"]
        self.assertEqual(tbl_rep["table_off"], 0x1A00)
        e0, e1 = tbl_rep["entries"]
        self.assertEqual((e0["kind"], e0["app_id"], e0["target_id"], e0["desc_off"], e0["desc_ver"], e0["encrypted"]),
                         ("readable", 0x45, 0x07, 0x1C00, 3, False))
        self.assertEqual((e1["kind"], e1["app_id"], e1["target_id"], e1["desc_off"], e1["desc_ver"], e1["encrypted"]),
                         ("readable", 0x85, 0x07, 0x1D00, 3, False))

    def test_prom_bit_rejects_unreadable_and_bad_checksum(self):
        self.assertEqual(self.mod.parse_prom_bit(b"\x00" * 64)["error"], "unreadable")
        self.assertEqual(self.mod.parse_prom_bit(b"\xff" * 64)["error"], "unreadable")
        badf = bytearray(64)
        struct.pack_into("<I", badf, 0, 0xBADF_5040)
        self.assertEqual(self.mod.parse_prom_bit(bytes(badf))["error"], "unreadable")

        bad = bytearray(0x200)
        write_bit(bad, 0x40, 0x80)
        bad[0x40 + 11] ^= 0x01
        self.assertEqual(self.mod.parse_prom_bit(bytes(bad))["error"], "no_bit_header")

    def test_cli_rejects_prom_bit_with_write_flags(self):
        for write_flag in ("--reapply", "--fuserows=0-3"):
            proc = subprocess.run(
                [sys.executable, "-B", str(TOOL_PATH), "--prom-bit", write_flag],
                capture_output=True,
                text=True,
            )
            self.assertEqual(proc.returncode, 2)
            self.assertIn("read-only", proc.stderr)


if __name__ == "__main__":
    unittest.main()
