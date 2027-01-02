# SPDX-License-Identifier: GPL-2.0-only
"""Offline tests for the diag-unlock.py ssdiag 0.8.23-0.8.30 parity layer:
12-bit IFF rows, FF budget/alt-split, GA10x fuse tail + fingerprint/PDI,
fuse-window/JSON, config-space ReBAR decode, platform planner/static _CRS,
and semantic color/plain behavior."""

import contextlib
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"
BASE = 0x0082_0000


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class IffAndFfTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def test_12bit_iff_fields(self):
        self.assertEqual(self.mod.iff_decode(0x0459_043B), (0x43B, 0x459))
        self.assertEqual(self.mod.iff_decode(0x0459_0434), (0x434, 0x459))
        self.assertEqual(self.mod._iff_range(0x03FF_02FF), (0x2FF, 0x3FF))
        self.assertIsNone(self.mod._iff_range(0x0082_0050))
        self.assertIsNone(self.mod._iff_range(0xBADF_5040))

    def test_alt_split_consumes_every_bit(self):
        for w in (0, 1, 0xFFFF_FFFF, 0xDEAD_BEEF, 0x0040_01C2):
            c, b, d = self.mod._alt_split(w)
            back = ((c & 0x60) << 25) | (w & 0x20) | (c & 0x1F) | (b << 6) | (d << 19)
            self.assertEqual(back, w)

    def test_ff_budget_reserve_and_occupied_free(self):
        m = {r: 0x0001_0001 for r in range(0xEF, 0x14D)}
        b = self.mod._ff_budget_for(m, 0xEF, 0x14C, 0x206, "ga10x", 32)
        self.assertEqual(b["free_start"], 0x14D)
        self.assertEqual(b["free_rows"], 0xB9)
        self.assertEqual(b["reserve"], (0x201, 0x205))
        ada = self.mod._ff_budget_for(m, 0xEF, 0x14C, 0x1C3, "ada", 32)
        self.assertIsNone(ada["reserve"])
        m[0x150] = 0x0002_0041
        occ = self.mod._ff_budget_for(m, 0xEF, 0x14C, 0x206, "ga10x", 32)
        self.assertEqual(occ["occupied_free"], 1)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.mod._ff_budget_line(m, 0xEF, 0x14C, (0x206, 0x23F),
                                     "ga10x", 32)
        self.assertIn("FF budget: 32 record(s) use", out.getvalue())
        self.assertIn("append span", out.getvalue())


class TailCaptureTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_tail_extension_and_stability_boundary(self):
        mod = self.mod

        class FuseBarTail:
            def __init__(self, iff=0x0180_00F0, tail_end=0x33F):
                self.addr = 0
                self.iff = iff
                self.rows = {}
                for r in range(0, tail_end + 1):
                    self.rows[r] = 0
                for r in range(0x240, 0x300):
                    self.rows[r] = 0x1111_0000 | r
                for r in range(0, 0x20):
                    self.rows[r] = 0x0001_0000 | r

            def rd(self, off):
                r = off - BASE
                if r == 0:
                    return 0x0004_0000
                if r == 4:
                    return self.addr
                if r == 8:
                    return self.rows.get(self.addr, 0)
                if r == 0x50:
                    return self.iff
                if r == 0x60:
                    return 0
                if r == 0x70:
                    return 0x4555
                return 0xBADF_1100

            def wr(self, off, val):
                if off == BASE + 4:
                    self.addr = val & 0xFFFF

        bar = FuseBarTail()
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            complete, match, first, rows = mod.fuse_row_dump(
                bar, "all", BASE, tail_end=0x33F)
        text = out.getvalue()
        self.assertTrue(complete)
        self.assertTrue(match)
        self.assertEqual(first, 0)
        self.assertEqual(len(rows), 0x340)
        self.assertIn("array-tail extension 0x181..0x33f appended", text)
        self.assertIn("FUSE_TAIL rows 0x181..0x2ff:", text)
        self.assertIn("FUSE_TAIL_END rows 0x300..0x33f: nonzero=0/64", text)
        # explicit range never gets the tail extension
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            complete, match, first, rows = mod.fuse_row_dump(
                bar, (0x10, 0x20), BASE, tail_end=0x33F)
        self.assertTrue(complete)
        self.assertEqual(len(rows), 0x11)
        self.assertNotIn("FUSE_TAIL", out.getvalue())


class FuseJsonWindowTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_fuse_json_schema_and_multigpu_suffix(self):
        with tempfile.TemporaryDirectory() as td:
            base = str(Path(td) / "card.json")
            data = {
                "die": "ga10x", "device_id": 0x2504, "pdi": 0x1234_5678_9ABC_DEF0,
                "rows": [(0, 0x0001_00C2), (0x2FF, 0xFFFF_FFFF)],
                "rows_sha256": "a" * 64, "scope": "full",
                "window_base": 0x0082_0000, "window": [(0x0082_3804, 0xFFFF_FFFF)],
            }
            out_path = self.mod.write_fuse_json(base, 0, 2, data)
            self.assertTrue(out_path.endswith("card-gpu1.json"))
            obj = json.loads(Path(out_path).read_text(encoding="utf-8"))
            self.assertEqual(obj["schema"], "nvuu-ssdiag-fuse/1")
            self.assertEqual(obj["tool"], "diag-unlock.py")
            self.assertEqual(obj["device_id"], "0x2504")
            self.assertEqual(obj["pdi"], "0x123456789abcdef0")
            self.assertEqual(obj["rows_scope"], "full")
            self.assertEqual(obj["window_base"], "0x00820000")
            self.assertEqual(obj["rows"][0], {"row": "0x000", "value": "0x000100c2"})

    def test_fuse_window_turing_shift_and_summary(self):
        class WinBar:
            def rd(self, off):
                return {0x0002_1000: 0x0000_0001,
                        0x0002_1004: 0x0000_0002,
                        0x0002_1008: 0xBADF_5040}.get(off, 0)

        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            hits = self.mod.dump_fuse_window(WinBar(), "turing")
        text = out.getvalue()
        self.assertIn("FUSE WINDOW SWEEP (read-only) 0x00021000..0x00026fff", text)
        self.assertIn("Turing option bank is the GA100 layout at -0x7FF000", text)
        self.assertIn("WIN 0x00021000..0x00021008 (3 nonzero word(s))", text)
        self.assertIn("priv=1", text)
        self.assertEqual(len(hits), 3)

        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertEqual(self.mod.dump_fuse_window(WinBar(), "volta"), [])
        self.assertIn("not mapped on this family", out.getvalue())

        # Hopper now shares the 0x820000 fuse/FEAT window (2026-12-28 H200 scan).
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertEqual(self.mod.dump_fuse_window(WinBar(), "hopper"), [])
        text = out.getvalue()
        self.assertIn("FUSE WINDOW SWEEP (read-only) 0x00820000..0x00825fff", text)
        self.assertNotIn("not mapped on this family", text)


class PlatformPlannerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_rung_fit_and_limits(self):
        mod = self.mod
        base = 0x8_0000_0000
        pool = (base, base + (32 << 30) - 1)
        inp = {
            "requested_select": 15, "requested_adv": 9, "bar1_base": base,
            "current_top_idx": 15, "pools": [pool], "used": [],
            "factory_select": 8, "factory_adv": 2, "turing": False,
            "confidence": "High", "allow_relocate": False,
        }
        plan = mod._plan_rung(inp)
        self.assertTrue(plan["fits"])
        self.assertEqual(plan["select_idx"], 15)
        self.assertEqual(plan["adv_field"], 9)
        self.assertEqual(plan["aperture"], 32 << 30)
        self.assertEqual(plan["limit"], "None")

        bad = dict(inp, requested_select=15, requested_adv=9,
                   bar1_base=0xC000_0000, pools=[(0xC000_0000, 0xFFFF_FFFF)],
                   current_top_idx=15)
        plan = mod._plan_rung(bad)
        self.assertEqual(plan["limit"], "NoAbove4G")
        self.assertTrue(plan["fits"])
        self.assertLess(plan["select_idx"], 15)

        low = dict(inp, confidence="Low", pools=[])
        plan = mod._plan_rung(low)
        self.assertFalse(plan["fits"])
        self.assertFalse(plan["enforceable"])
        self.assertEqual(plan["limit"], "Unknown")

    def test_bridge_prefetch_ignores_64bit_flag_nibble(self):
        cfg = bytearray(0x100)
        cfg[0x24:0x26] = (0x0001).to_bytes(2, "little")
        cfg[0x26:0x28] = (0xFFF1).to_bytes(2, "little")
        cfg[0x28:0x2C] = (0x20).to_bytes(4, "little")
        cfg[0x2C:0x30] = (0x2F).to_bytes(4, "little")
        np, pf = self.mod._bridge_windows(cfg)
        self.assertIsNone(np)
        self.assertEqual(pf, (0x20_0000_0000, 0x2F_FFFF_FFFF))

    def test_bridge_prefetch_64bit_base_lo_fff0(self):
        fn = self.mod._prefetch_window
        self.assertEqual(
            fn(0xFFF1, 0x7FF1, 0x3F, 0x40),
            (0x3F_FFF0_0000, 0x40_7FFF_FFFF),
        )
        self.assertEqual(
            fn(0xFFF0, 0x7FF0, 0x3F, 0x40),
            (0x3F_FFF0_0000, 0x40_7FFF_FFFF),
        )
        self.assertIsNone(fn(0xFFFF, 0x7FF1, 0x3F, 0x40))
        self.assertIsNone(fn(0xFFF0, 0x0000, 0, 0))

    def test_static_crs_template_is_medium_confidence(self):
        mod = self.mod
        tpl = bytearray(46)
        tpl[0] = 0x8A
        tpl[1:3] = (43).to_bytes(2, "little")
        tpl[3] = 0
        tpl[5] = 0x06
        tpl[14:22] = (0x60_0000_0000).to_bytes(8, "little")
        tpl[22:30] = (0x60_0000_0000 + 2 * (1 << 30) - 1).to_bytes(8, "little")
        tpl[38:46] = (2 * (1 << 30)).to_bytes(8, "little")
        # Name(_CRS, Buffer(46){template}) with root _HID PNP0A08 nearby
        body = bytes([46]) + bytes(tpl)
        pkg = 1 + len(body) if 1 + len(body) < 64 else None
        self.assertIsNotNone(pkg)
        table = (bytes([0x08, 0x5F, 0x48, 0x49, 0x44, 0x0C, 0x41, 0xD0, 0x0A, 0x08])
                 + bytes([0x08, 0x5F, 0x43, 0x52, 0x53, 0x11, pkg])
                 + body)
        c = mod._best_static_crs(table, None)
        self.assertEqual(c["confidence"], "Medium")
        wins = [r for r in c["resources"]
                if r["res_type"] == 0 and r["prefetch"] and r["bits64"]]
        self.assertEqual(len(wins), 1)
        self.assertEqual(wins[0]["base"], 0x60_0000_0000)
        self.assertEqual(wins[0]["len"], 2 * (1 << 30))


class ConfigSpaceTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_config_rebar_and_link_decode(self):
        mod = self.mod
        with tempfile.TemporaryDirectory() as td:
            cfg = bytearray(4096)
            cfg[0:2] = (0x10DE).to_bytes(2, "little")
            cfg[2:4] = (0x2504).to_bytes(2, "little")
            # ReBAR ext cap at 0x100: cid=0x15, next=0; one BAR, 32G cap,
            # size_idx 8 (256 MiB), BAR index 1.
            cfg[0x100:0x102] = (0x0015).to_bytes(2, "little")
            first_ctrl = (1 << 5) | 1 | (8 << 8)
            cfg[0x104:0x108] = (1 << 19).to_bytes(4, "little")  # 32 GiB
            cfg[0x108:0x10C] = first_ctrl.to_bytes(4, "little")
            # PCIe standard capability at 0x70: Gen4 x16 cap, trained Gen3 x8
            cfg[0x34] = 0x70
            cfg[0x70:0x72] = (0x0010).to_bytes(2, "little")
            cfg[0x72:0x74] = (0x0002).to_bytes(2, "little")  # PCIe cap version
            cfg[0x7C:0x80] = ((16 << 4) | 4).to_bytes(4, "little")
            cfg[0x80:0x84] = (((3 | (8 << 4)) << 16) | 0x0040).to_bytes(4, "little")
            cfg[0x9C:0xA0] = (0x1E).to_bytes(4, "little")  # Gen1..Gen4
            cfg[0xA0:0xA4] = (4).to_bytes(4, "little")
            cfg[0x700:0x704] = (0xFFE).to_bytes(4, "little")
            Path(td, "config").write_bytes(cfg)
            Path(td, "device").write_text("0x2504\n")
            Path(td, "vendor").write_text("0x10de\n")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                with mock.patch.object(mod, "_bdf_of", return_value=(1, 0, 0)):
                    mod.read_rebar(td)
                    mod.print_xve_reset(td)
            text = out.getvalue()
            self.assertIn("cap @0x0100 - 1 resizable BAR(s)", text)
            self.assertIn("BAR1 supported [32G] current 256 MiB (size_idx 8)", text)
            self.assertIn("LnkCap max Gen4 x16", text)
            self.assertIn("LnkSta Gen3 x8 (downgraded)", text)
            self.assertIn("LnkCap2 [Gen1,Gen2,Gen3,Gen4]", text)
            self.assertIn("Ctl2 TLS".replace("Ctl2", "LnkCtl2"), text)
            self.assertIn("bit17=0", text)
            self.assertIn("hot/fundamental reset decoupled", text)
            rb = mod._rebar_bar1(cfg)
            self.assertEqual(rb, (8, 15, 1 << 19))

    def test_devcap_flr_and_xve_sw_reset(self):
        mod = self.mod
        cases = [
            # TU104 RTX 2060 (#415/#517): FLReset+ and readable SW_RESET
            (0x1E89, 0x112C8DE1, 0x00000FFE, 0x001480A2, "FLReset+", "bit17=0", "0x001480a2"),
            # Tesla T10 (#582): FLReset-, coupling bit set, unreadable SW_RESET omitted
            (0x1E37, 0x00648DE1, 0x00020FFE, 0xFFFFFFFF, "FLReset-", "bit17=1", None),
        ]
        for did, devcap, xve700, sw_rst, flr_tag, b17_tag, sw_expect in cases:
            with tempfile.TemporaryDirectory() as td:
                cfg = bytearray(4096)
                cfg[0:2] = (0x10DE).to_bytes(2, "little")
                cfg[2:4] = did.to_bytes(2, "little")
                cfg[0x34] = 0x70
                cfg[0x70:0x72] = (0x0010).to_bytes(2, "little")
                cfg[0x72:0x74] = (0x0002).to_bytes(2, "little")
                cfg[0x74:0x78] = devcap.to_bytes(4, "little")
                cfg[0x7C:0x80] = ((16 << 4) | 3).to_bytes(4, "little")
                cfg[0x80:0x84] = (((3 | (16 << 4)) << 16) | 0x0040).to_bytes(4, "little")
                cfg[0x9C:0xA0] = (0x0E).to_bytes(4, "little")
                cfg[0xA0:0xA4] = (3).to_bytes(4, "little")
                cfg[0x700:0x704] = xve700.to_bytes(4, "little")
                cfg[0x718:0x71C] = sw_rst.to_bytes(4, "little")
                Path(td, "config").write_bytes(cfg)
                Path(td, "device").write_text(f"0x{did:04x}\n")
                Path(td, "vendor").write_text("0x10de\n")
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    with mock.patch.object(mod, "_bdf_of", return_value=(1, 0, 0)):
                        mod.read_rebar(td)
                        mod.print_xve_reset(td)
                text = out.getvalue()
                self.assertIn(f"DevCap 0x{devcap:08x} ({flr_tag})", text)
                self.assertIn(b17_tag, text)
                if sw_expect is not None:
                    self.assertIn(f"SW_RESET (0x718) = {sw_expect}", text)
                else:
                    self.assertNotIn("SW_RESET (0x718)", text)


class ColorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_plain_helpers_and_forced_color(self):
        mod = self.mod
        mod._COLOR_ON = False
        self.assertEqual(mod.inv_line("GPU 1 family: x"), "GPU 1 family: x")
        self.assertEqual(mod.hx32(0x1234), "0x00001234")
        self.assertEqual(mod.tag("POWER:"), "POWER:")
        mod._COLOR_ON = True
        try:
            self.assertEqual(mod.inv_line("GPU 1 family: x"),
                             "\x1b[1;36mGPU 1 family:\x1b[0m x")
            self.assertEqual(mod.hx32(0x1234),
                             "\x1b[33m0x\x1b[36m00001234\x1b[0m")
            self.assertEqual(mod.yellow("x"), "\x1b[93mx\x1b[0m")
            self.assertEqual(mod.orange("REC"), "\x1b[38;5;208mREC\x1b[0m")
        finally:
            mod._COLOR_ON = False


class InventoryDriverAutoloadTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def _run_inventory(self, nvrm_text, smi_rows=None, gsp_state="unknown"):
        mod = self.mod
        mod._COLOR_ON = False
        with tempfile.TemporaryDirectory() as td:
            Path(td, "device").write_text("0x2684\n")
            Path(td, "subsystem_device").write_text("0x16f3\n")
            Path(td, "subsystem_vendor").write_text("0x10de\n")
            Path(td, "power").mkdir()
            Path(td, "power", "control").write_text("on\n")
            Path(td, "power", "runtime_status").write_text("active\n")
            orig_read = mod._read

            def fake_read(path):
                if path == "/proc/driver/nvidia/version":
                    return nvrm_text
                if path.startswith("/sys/class/dmi/id"):
                    return ""
                return orig_read(path)

            def guarded_subprocess_run(cmd, *args, **kwargs):
                if cmd and cmd[0] == "nvidia-smi":
                    raise AssertionError(f"unexpected nvidia-smi call: {cmd}")
                return mock.Mock(returncode=1, stdout="")

            out = io.StringIO()
            smi_mock = mock.Mock(return_value=smi_rows or [])
            gsp_mock = mock.Mock(return_value=gsp_state)
            with contextlib.redirect_stdout(out), \
                    mock.patch.object(mod, "_read", side_effect=fake_read), \
                    mock.patch.object(mod, "find_gpus", return_value=[("0000:01:00.0", td)]), \
                    mock.patch.object(mod, "_cfg_read", return_value=OSError("no cfg")), \
                    mock.patch.object(mod, "_ram_summary_linux", return_value=(None, [])), \
                    mock.patch.object(mod, "_disk_report_linux", return_value=[]), \
                    mock.patch.object(mod, "_pci_lines_linux", return_value=[]), \
                    mock.patch.object(mod, "usb4_config"):
                if smi_rows is None:
                    with mock.patch.object(mod.subprocess, "run", side_effect=guarded_subprocess_run):
                        mod.inventory_block()
                else:
                    with mock.patch.object(mod.subprocess, "run", return_value=mock.Mock(returncode=1, stdout="")), \
                            mock.patch.object(mod, "_nvidia_smi", smi_mock), \
                            mock.patch.object(mod, "_gsp_runtime", gsp_mock):
                        mod.inventory_block()
            return out.getvalue(), smi_mock, gsp_mock

    def test_inventory_skips_nvidia_smi_when_driver_unloaded(self):
        text, _, _ = self._run_inventory(nvrm_text="", smi_rows=None)
        self.assertIn("GPU 1: unknown", text)
        self.assertIn("GPU 1 VBIOS: unknown (nvidia-smi unavailable)", text)
        self.assertNotIn("NVIDIA driver:", text)
        self.assertNotIn("PLATFORM: GSP firmware =", text)

    def test_inventory_queries_nvidia_smi_when_driver_loaded(self):
        self.assertEqual(self.mod._norm_pci_bdf("00000000:0A:00.0"), "0000:0a:00.0")
        self.assertEqual(self.mod._norm_pci_bdf("00000001:01:00.0"), "0001:01:00.0")
        self.assertEqual(self.mod._norm_pci_bdf("00010000:E0:17.0"), "10000:e0:17.0")
        text, smi_mock, gsp_mock = self._run_inventory(
            nvrm_text="NVRM version: NVIDIA UNIX x86_64 Kernel Module  595.71.05\n",
            smi_rows=[["00000000:01:00.0", "NVIDIA GeForce RTX 4090", "95.02.3C.00.02", "595.71.05"]],
            gsp_state="inactive",
        )
        smi_mock.assert_called_once_with("pci.bus_id,name,vbios_version,driver_version")
        gsp_mock.assert_called_once_with()
        self.assertIn("NVIDIA driver: NVRM version: NVIDIA UNIX x86_64 Kernel Module  595.71.05", text)
        self.assertIn("GPU 1: NVIDIA GeForce RTX 4090", text)
        self.assertIn("GPU 1 VBIOS: 95.02.3C.00.02 (nvidia-smi)", text)
        self.assertIn("GPU 1 driver: 595.71.05 (nvidia-smi); GSP firmware = inactive", text)
        self.assertIn("PLATFORM: GSP firmware = inactive (nvidia-smi)", text)


if __name__ == "__main__":
    unittest.main()
