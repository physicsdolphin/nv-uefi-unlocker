# SPDX-License-Identifier: GPL-2.0-only

import importlib.util
from pathlib import Path
import sys
import unittest

TOOL_PATH = Path(__file__).resolve().parents[1] / "gen_wiki_gpu_lookup.py"
REPO_COMPAT = Path(__file__).resolve().parents[2] / "docs" / "compatibility.md"


def load_module():
    spec = importlib.util.spec_from_file_location("gen_wiki_gpu_lookup", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["gen_wiki_gpu_lookup"] = mod
    spec.loader.exec_module(mod)
    return mod


MOD = load_module()


class GenWikiGpuLookupTests(unittest.TestCase):
    def test_parse_device_rows_extracts_anchors_and_stops_at_reports(self):
        sample = "\n".join([
            "# Compatibility",
            "## 设备矩阵",
            "| 家族 | 型号 / device ID | 详情 |",
            "| --- | --- | --- |",
            "| **TU10x** | **RTX 2060** (`1f08`) | [见下](#device-1) |",
            "| GA102 | RTX 3080 (`2216`) | [说明](#other) |",
            '<a id="reports"></a>',
            "| ignored | ignored | ignored |",
        ])
        rows = MOD.parse_device_rows(sample)
        self.assertEqual(
            rows,
            [
                ("TU10x", "RTX 2060 (`1f08`)", "#device-1"),
                ("GA102", "RTX 3080 (`2216`)", "#devices"),
            ],
        )

    def test_parse_device_rows_rejects_invalid_tables(self):
        with self.assertRaises(ValueError):
            MOD.parse_device_rows("# Missing section\n")
        with self.assertRaises(ValueError):
            MOD.parse_device_rows("## 设备矩阵\n| a | b |\n")
        with self.assertRaises(ValueError):
            MOD.parse_device_rows("## 设备矩阵\n| 家族 | 型号 | 详情 |\n| --- | --- | --- |\n")

    def test_render_escapes_pipes_and_formats_metadata(self):
        page = MOD.render(
            [("TU10x|A", "RTX 2080|Ti", "#device-3")],
            verified="v2.3.0-rc8",
            date="2027-01-02",
        )
        self.assertIn("最后核对：v2.3.0-rc8（2027-01-02）", page)
        self.assertIn(
            f"| TU10x\\|A | RTX 2080\\|Ti | [详情]({MOD.MATRIX_URL}#device-3) |",
            page,
        )

    def test_repo_compatibility_matrix_smoke(self):
        rows = MOD.parse_device_rows(REPO_COMPAT.read_text(encoding="utf-8"))
        self.assertGreater(len(rows), 0)
        page = MOD.render(rows, verified="v2.3.0-rc8", date="2027-01-02")
        self.assertIn("# 按型号 / 设备 ID 查显卡", page)
        self.assertIn(MOD.MATRIX_URL, page)


if __name__ == "__main__":
    unittest.main()
