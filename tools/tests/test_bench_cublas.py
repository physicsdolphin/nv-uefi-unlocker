# SPDX-License-Identifier: GPL-2.0-only

import importlib.util
import io
import json
import os
import struct
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock


TOOL_PATH = Path(__file__).resolve().parents[1] / "bench" / "bench_cublas.py"


def load_bench_module():
    spec = importlib.util.spec_from_file_location("bench_cublas", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class BenchCublasTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_bench_module()

    def test_fp16_and_bf16_encoding(self):
        # 1.0 -> 0x3c00 in FP16, 0x3f80 in BF16
        self.assertEqual(self.mod.float_to_fp16_bits(1.0), 0x3C00)
        self.assertEqual(self.mod.float_to_bf16_bits(1.0), 0x3F80)
        # 0.015625 (1/64 = 2^-6) is exact in FP32, FP16, and BF16
        fp16_bits = self.mod.float_to_fp16_bits(0.015625)
        self.assertAlmostEqual(struct.unpack("<e", struct.pack("<H", fp16_bits))[0], 0.015625, places=7)
        bf16_bits = self.mod.float_to_bf16_bits(0.015625)
        bf16_val = struct.unpack("<f", struct.pack("<I", bf16_bits << 16))[0]
        self.assertAlmostEqual(bf16_val, 0.015625, places=7)

    def test_make_host_matrix_lengths(self):
        self.assertEqual(len(self.mod.make_host_matrix(8, self.mod.CUDA_R_32F, 0.5)), 8 * 8 * 4)
        self.assertEqual(len(self.mod.make_host_matrix(8, self.mod.CUDA_R_16F, 0.5)), 8 * 8 * 2)
        self.assertEqual(len(self.mod.make_host_matrix(8, self.mod.CUDA_R_16BF, 0.5)), 8 * 8 * 2)
        with self.assertRaises(ValueError):
            self.mod.make_host_matrix(4, 999, 0.5)

    def test_candidate_cuda_dirs_dedup_and_explicit_first(self):
        with tempfile.TemporaryDirectory() as td:
            dirs = self.mod.candidate_cuda_dirs(td)
            self.assertGreaterEqual(len(dirs), 1)
            self.assertEqual(os.path.normcase(os.path.realpath(dirs[0])),
                             os.path.normcase(os.path.realpath(td)))
            # Must not contain duplicate entries (including across symlinks)
            normed = [os.path.normcase(os.path.realpath(d)) for d in dirs]
            self.assertEqual(len(normed), len(set(normed)))

    def test_candidate_cuda_dirs_linux_includes_site_packages(self):
        with tempfile.TemporaryDirectory() as td:
            torch_lib = Path(td) / "torch" / "lib"
            cublas_lib = Path(td) / "nvidia" / "cublas" / "lib"
            torch_lib.mkdir(parents=True)
            cublas_lib.mkdir(parents=True)
            with mock.patch.object(self.mod.platform, "system", return_value="Linux"), \
                 mock.patch.object(self.mod.sys, "path", [td]):
                dirs = self.mod.candidate_cuda_dirs()
            resolved = {os.path.normcase(os.path.realpath(d)) for d in dirs}
            self.assertIn(os.path.normcase(os.path.realpath(torch_lib)), resolved)
            self.assertIn(os.path.normcase(os.path.realpath(cublas_lib)), resolved)

    def test_select_gpus_two_nvidia_cards(self):
        # Both cards contain '0' and '1' in 10de:... and BDF strings; numeric
        # selectors must still match strictly by CUDA device index.
        discovered = [
            (0, {
                "smi_index": 0,
                "name": "NVIDIA GeForce RTX 3060 Laptop GPU",
                "pci_id": "10de:2520",
                "bus_id": "00000000:01:00.0",
            }),
            (1, {
                "smi_index": 1,
                "name": "NVIDIA GeForce RTX 3050",
                "pci_id": "10de:2507",
                "bus_id": "00000000:04:00.0",
            }),
        ]
        self.assertEqual([d for d, _ in self.mod.select_gpus(discovered, "all")], [0, 1])
        self.assertEqual([d for d, _ in self.mod.select_gpus(discovered, "0")], [0])
        self.assertEqual([d for d, _ in self.mod.select_gpus(discovered, "1")], [1])
        self.assertEqual(self.mod.select_gpus(discovered, "2"), [])
        self.assertEqual([d for d, _ in self.mod.select_gpus(discovered, "10de:2507")], [1])
        self.assertEqual([d for d, _ in self.mod.select_gpus(discovered, "10DE:2520")], [0])
        self.assertEqual(self.mod.select_gpus(discovered, "10de:9999"), [])
        self.assertEqual([d for d, _ in self.mod.select_gpus(discovered, "04:00.0")], [1])
        self.assertEqual([d for d, _ in self.mod.select_gpus(discovered, "0000:01:00.0")], [0])
        self.assertEqual([d for d, _ in self.mod.select_gpus(discovered, "RTX 3050")], [1])
        self.assertEqual([d for d, _ in self.mod.select_gpus(discovered, "laptop")], [0])

    def test_match_smi_by_bus_skips_empty_or_invalid(self):
        smi_by_bus = {
            "00000000:01:00.0": {"smi_index": 0, "name": "GPU0"},
            "00000000:04:00.0": {"smi_index": 1, "name": "GPU1"},
        }
        self.assertIsNone(self.mod.match_smi_by_bus("", smi_by_bus))
        self.assertIsNone(self.mod.match_smi_by_bus("not-a-bdf", smi_by_bus))
        self.assertEqual(self.mod.match_smi_by_bus("0000:04:00.0", smi_by_bus)["smi_index"], 1)
        self.assertEqual(self.mod.match_smi_by_bus("01:00.0", smi_by_bus)["smi_index"], 0)

    def test_validate_bench_params(self):
        self.mod.validate_bench_params(1, 1, 0)
        with self.assertRaises(ValueError):
            self.mod.validate_bench_params(4096, 0, 0)
        with self.assertRaises(ValueError):
            self.mod.validate_bench_params(0, 10, 0)
        with self.assertRaises(ValueError):
            self.mod.validate_bench_params(4096, 10, -1)

    def test_compare_reports_calculates_gain(self):
        before = {
            "tag": "stock",
            "n": 4096,
            "iters": 80,
            "gpus": [{
                "name": "RTX 3050",
                "pci_id": "10de:2507",
                "bus_id": "0000:04:00.0",
                "results": [
                    {"precision": "bf16_fp32acc", "tflops": 19.15, "ok": True},
                    {"precision": "fp32_control", "tflops": 6.37, "ok": True},
                ],
            }],
        }
        after = {
            "tag": "unlocked",
            "n": 4096,
            "iters": 80,
            "gpus": [{
                "name": "RTX 3050",
                "pci_id": "10de:2507",
                "bus_id": "0000:04:00.0",
                "results": [
                    {"precision": "bf16_fp32acc", "tflops": 37.62, "ok": True},
                    {"precision": "fp32_control", "tflops": 6.31, "ok": True},
                ],
            }],
        }
        with tempfile.TemporaryDirectory() as td:
            p1 = Path(td) / "before.json"
            p2 = Path(td) / "after.json"
            p1.write_text(json.dumps(before), encoding="utf-8")
            p2.write_text(json.dumps(after), encoding="utf-8")
            buf = io.StringIO()
            with redirect_stdout(buf):
                ok = self.mod.compare_reports(str(p1), str(p2))
            self.assertTrue(ok)
            out = buf.getvalue()
            self.assertIn("10de:2507", out)
            self.assertIn("1.96x (+96.4%)", out)
            self.assertIn("0.99x ( -0.9%)", out)

    def test_compare_reports_rejects_failed_check(self):
        before = {
            "tag": "stock",
            "n": 4096,
            "iters": 80,
            "gpus": [{
                "name": "RTX 3050",
                "pci_id": "10de:2507",
                "bus_id": "0000:04:00.0",
                "results": [
                    {"precision": "bf16_fp32acc", "tflops": 19.15, "ok": True},
                ],
            }],
        }
        after = {
            "tag": "unlocked",
            "n": 4096,
            "iters": 80,
            "gpus": [{
                "name": "RTX 3050",
                "pci_id": "10de:2507",
                "bus_id": "0000:04:00.0",
                "results": [
                    {"precision": "bf16_fp32acc", "tflops": 37.62, "ok": False},
                ],
            }],
        }
        with tempfile.TemporaryDirectory() as td:
            p1 = Path(td) / "before.json"
            p2 = Path(td) / "after.json"
            p1.write_text(json.dumps(before), encoding="utf-8")
            p2.write_text(json.dumps(after), encoding="utf-8")
            buf = io.StringIO()
            with redirect_stdout(buf):
                ok = self.mod.compare_reports(str(p1), str(p2))
            self.assertFalse(ok)
            out = buf.getvalue()
            self.assertIn("INVALID (ok: True->False)", out)
            self.assertNotIn("1.96x", out)


if __name__ == "__main__":
    unittest.main()
