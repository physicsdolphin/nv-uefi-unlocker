# SPDX-License-Identifier: GPL-2.0-only

import importlib.util
import io
import json
import struct
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path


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
            self.assertEqual(Path(dirs[0]).resolve(), Path(td).resolve())
            # Must not contain duplicate entries
            normed = [str(Path(d).resolve()).lower() for d in dirs]
            self.assertEqual(len(normed), len(set(normed)))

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
                    {"precision": "bf16_fp32acc", "tflops": 19.15},
                    {"precision": "fp32_control", "tflops": 6.37},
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
                    {"precision": "bf16_fp32acc", "tflops": 37.62},
                    {"precision": "fp32_control", "tflops": 6.31},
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
                self.mod.compare_reports(str(p1), str(p2))
            out = buf.getvalue()
            self.assertIn("10de:2507", out)
            self.assertIn("1.96x (+96.4%)", out)
            self.assertIn("0.99x ( -0.9%)", out)


if __name__ == "__main__":
    unittest.main()
