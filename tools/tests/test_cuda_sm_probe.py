# SPDX-License-Identifier: GPL-2.0-only

from contextlib import ExitStack
import ctypes
import importlib.util
from pathlib import Path
import unittest
from unittest.mock import patch


path = Path(__file__).resolve().parents[1] / "bench" / "cuda_sm_probe.py"
spec = importlib.util.spec_from_file_location("cuda_sm_probe", path)
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)


def simulated(ids, seed=43):
    # 独立逐线程模拟，不调用被测的查表实现。
    words = list(ids) * 2
    for i in range(len(ids) * 128):
        x, y, acc = i + seed, ((i >> 8) & 255) + 1, 0
        for _ in range(193):
            x = (13 * x + 17) & 255
            acc += x * y
        words.append(acc ^ i)
    return words


class TestProbe(unittest.TestCase):
    def test_ptx_version(self):
        for target in (probe.legacy_ptx(8, 6), probe.verify_ptx(8, 6)):
            self.assertIn(".version 6.4", target)
            self.assertIn(".target sm_75", target)
        self.assertIn(".target sm_70", probe.legacy_ptx(7, 0))
        self.assertIn(".target sm_61", probe.verify_ptx(6, 1))
        self.assertIn(".target sm_75", probe.verify_ptx(9, 0))
        self.assertIn(".target sm_75", probe.verify_ptx(10, 0))
        self.assertIn("fma.rn.f32", probe.verify_ptx(8, 6))

    def test_pci_identifiers(self):
        self.assertEqual(probe.normalize_pci_id("10DE:2489"), "0x248910de")
        self.assertEqual(probe.normalize_pci_id("0x10de:0x2489"), "0x248910de")
        self.assertEqual(probe.normalize_pci_id("0x248910DE"), "0x248910de")
        with self.assertRaises(ValueError):
            probe.normalize_pci_id("2489")
        self.assertEqual(
            probe.normalize_bus("00000000:ab:00.0"), "0000:AB:00.0"
        )
        self.assertEqual(probe.normalize_bus("0001:0b:00.0"), "0001:0B:00.0")
        with self.assertRaises(ValueError):
            probe.normalize_bus("AB:00.0")

    @patch.object(probe, "system_smi", return_value="mock-smi")
    def test_board_selection(self, _smi):
        line = (
            "00000000:AB:00.0,0x248910DE,0x00000000,"
            "test-vbios,test-driver,180,180,35"
        )
        other = (
            "00000000:0B:00.0,0x1F0710DE,0x00000000,"
            "other-vbios,test-driver,175,175,40"
        )
        with patch.object(probe.subprocess, "check_output", return_value=line):
            bus, board = probe.select_board()
            self.assertEqual(bus, "0000:AB:00.0")
            self.assertEqual(board["limit_W"], 180)
            # Any single GPU is selectable; no 2489-only hardcoding.
            bus, _ = probe.select_board(pci_filter="10de:2489")
            self.assertEqual(bus, "0000:AB:00.0")
        with patch.object(
            probe.subprocess, "check_output", return_value=other
        ):
            bus, board = probe.select_board()
            self.assertEqual(bus, "0000:0B:00.0")
            self.assertEqual(board["initial_C"], 40)
            with self.assertRaisesRegex(RuntimeError, "No visible"):
                probe.select_board(pci_filter="10de:2489")
        both = line + "\n" + other
        with patch.object(
            probe.subprocess, "check_output", return_value=both
        ):
            with self.assertRaisesRegex(RuntimeError, "Multiple"):
                probe.select_board()
            self.assertEqual(
                probe.select_board(pci_filter="10de:1f07")[0],
                "0000:0B:00.0",
            )
            self.assertEqual(
                probe.select_board(bus_filter="0000:ab:00.0")[0],
                "0000:AB:00.0",
            )
        for bad in (
            "",
            line.replace(",35", ",75"),
            line.replace(",35", ",nan"),
            line.replace(",35", ",N/A"),
            line.replace("00000000:AB:00.0", "bad-bus"),
        ):
            with patch.object(
                probe.subprocess, "check_output", return_value=bad
            ):
                with self.assertRaises((RuntimeError, ValueError)):
                    probe.select_board()

    def test_optional_power_metadata(self):
        line = "00000000:AB:00.0,0x248910DE,0x00000000,v,d,N/A,[N/A],33"
        with (
            patch.object(probe, "system_smi", return_value="mock-smi"),
            patch.object(probe.subprocess, "check_output", return_value=line),
        ):
            _, board = probe.select_board()
        self.assertIsNone(board["limit_W"])
        self.assertIsNone(board["enforced_W"])
        for bad in ("nan", "inf", "-1"):
            with self.assertRaises(ValueError):
                probe.optional_watts(bad)

    def test_control_requires_stream_readback_before_allocation(self):
        def missing(name, _signature):
            self.assertEqual(name, "cuStreamGetDevResource")
            raise AttributeError(name)

        for capability, count, reason in (
            (dict(status="unsupported ABI"), 38, "unsupported ABI"),
            (dict(status="ok", count=38), 38, "cuStreamGetDevResource"),
            (dict(status="ok", count=36), 38, "disagrees"),
        ):
            with self.assertRaisesRegex(RuntimeError, reason):
                probe.control_stream(
                    missing, None, None, 0, count, capability
                )

    def test_sparse_and_reported_only(self):
        ids = list(range(0, 76, 2))
        sample = probe.check_launch(simulated(ids), 38, 43)
        self.assertEqual(sample["distinct"], 38)
        self.assertTrue(probe.assess(38, [sample] * 5)["verified"])
        self.assertNotIn("exceeds_baseline", probe.assess(38, [sample] * 5))
        verdict = probe.assess(38, [sample] * 5, baseline=38)
        self.assertFalse(verdict["exceeds_baseline"])
        self.assertFalse(probe.assess(40, [sample] * 5)["verified"])
        large = probe.check_launch(simulated(range(40)), 40, 43)
        verdict = probe.assess(40, [large] * 5, 40, baseline=38)
        self.assertTrue(verdict["verified"])
        self.assertTrue(verdict["exceeds_baseline"])
        verdict = probe.assess(40, [large] * 5, 40, baseline=40)
        self.assertFalse(verdict["exceeds_baseline"])
        self.assertFalse(probe.assess(40, [large] * 5, 38)["verified"])
        self.assertFalse(probe.assess(40, [large] * 4 + [sample])["verified"])
        self.assertFalse(probe.assess(40, [large] * 4)["verified"])

    def test_baseline_after_control(self):
        # 固定每轮 32 个块，分别模拟全量和受限流末轮覆盖不足。
        rows = {}
        for n in (15, 16, 28, 30):
            ids = [i % n for i in range(32)]
            rows[n] = probe.check_launch(simulated(ids), len(ids), 43)

        for count, full, limited, baseline, verified, above in (
            (28, 28, 16, 28, True, False),
            (30, 30, 16, 28, True, True),
            (30, 28, 16, 28, False, False),
            (30, 30, 15, 28, False, False),
            (30, 30, 15, None, False, None),
        ):
            with self.subTest(
                count=count, full=full, limited=limited, baseline=baseline
            ):
                launches = [rows[count]] * 4 + [rows[full]]
                control = [rows[16]] * 4 + [rows[limited]]
                report = probe.assess(count, launches, count, baseline)
                report["control"] = probe.assess(16, control)
                report["warmup"] = dict(full=rows[count], limited=rows[16])
                result = probe.finalize_report(report)
                self.assertIs(result["verified"], verified)
                if above is None:
                    self.assertNotIn("exceeds_baseline", result)
                else:
                    self.assertIs(result["exceeds_baseline"], above)

    def test_generation_sm_counts(self):
        # Whole-generation coverage: SM counts above 48 and odd counts work.
        for count in (49, 82, 132):
            row = dict(
                distinct=count, lane_errors=0, missing=0, migrated=0
            )
            self.assertTrue(probe.assess(count, [row] * 5)["verified"])
            verdict = probe.assess(
                count, [row] * 5, count, baseline=count - 4
            )
            self.assertTrue(verdict["verified"])
            self.assertTrue(verdict["exceeds_baseline"])

    def test_invalid_geometry_and_rotating_ids(self):
        for count in (0, -1, 4097):
            row = dict(
                distinct=count, missing=0, migrated=0, lane_errors=0
            )
            self.assertFalse(probe.assess(count, [row] * 5)["verified"])
        rows = [
            probe.check_launch(simulated(range(i, i + 2)), 2, 43)
            for i in range(5)
        ]
        self.assertFalse(probe.assess(6, rows)["verified"])

    def test_missing_migrated_stale_corrupt(self):
        words = simulated([0, 1, 1])
        words[5] = 3
        row = probe.check_launch(words, 3, 43)
        self.assertEqual(row["migrated"], 1)
        self.assertEqual(row["verified_blocks_by_smid"], {0: 1, 1: 1})
        self.assertFalse(probe.assess(2, [row] * 5)["verified"])
        self.assertGreater(probe.check_launch(words, 3, 74)["lane_errors"], 0)
        words[0] = probe.MISSING
        words[6 + 129] ^= 1
        row = probe.check_launch(words, 3, 43)
        self.assertEqual(
            (row["missing"], row["lane_errors"], row["distinct"]), (1, 1, 0)
        )
        with self.assertRaises(ValueError):
            probe.check_launch(words[:-1], 3, 43)

    def test_resource_abi(self):
        self.assertEqual(probe.Resource.count.offset, 96)
        if ctypes.sizeof(ctypes.c_void_p) == 8:
            self.assertEqual(ctypes.sizeof(probe.Resource), 144)
        self.assertNotIn("count", probe.capacity_query(None, 0, 12000))

    @unittest.skipUnless(ctypes.sizeof(ctypes.c_void_p) == 8, "64-bit CUDA")
    def test_capacity_query_accepts_large_gpus(self):
        def bind(name, _signature):
            def fake(*args):
                if name == "cuDeviceGetDevResource":
                    resource = ctypes.cast(
                        args[1], ctypes.POINTER(probe.Resource)
                    ).contents
                    resource.kind, resource.count = 1, 82
                    return 0
                if name == "cuDevSmResourceSplitByCount":
                    groups = ctypes.cast(
                        args[1], ctypes.POINTER(ctypes.c_uint)
                    ).contents
                    groups.value = 1
                    return 0
                raise AssertionError(name)

            return fake

        result = probe.capacity_query(bind, 0, 13000)
        self.assertEqual(
            (result["status"], result["count"], result["dry_run_groups"]),
            ("ok", 82, 1),
        )

    @unittest.skipUnless(ctypes.sizeof(ctypes.c_void_p) == 8, "64-bit CUDA")
    def test_control_cleanup_on_read_failure(self):
        calls = []
        min_counts = []

        def bind(name, _signature):
            def fake(*args):
                calls.append(name)
                if name == "cuDeviceGetDevResource":
                    pool = ctypes.cast(
                        args[1], ctypes.POINTER(probe.Resource)
                    ).contents
                    pool.kind, pool.count = 1, 82
                elif name == "cuDevSmResourceSplitByCount":
                    min_counts.append(args[-1])
                    part = ctypes.cast(
                        args[0], ctypes.POINTER(probe.Resource)
                    ).contents
                    part.kind, part.count = 1, 16
                elif name == "cuStreamGetDevResource":
                    return 801
                return 0

            return fake

        def check(rc, name):
            if rc:
                raise RuntimeError(name)

        with (
            self.assertRaisesRegex(RuntimeError, "stream resource"),
            ExitStack() as cleanup,
        ):
            probe.control_stream(
                bind, check, cleanup, 0, 82, dict(status="ok", count=82)
            )
        self.assertEqual(min_counts, [16])
        self.assertEqual(
            calls[-2:], ["cuStreamDestroy_v2", "cuGreenCtxDestroy"]
        )

    @unittest.skipUnless(ctypes.sizeof(ctypes.c_void_p) == 8, "64-bit CUDA")
    def test_control_small_gpu_partition(self):
        min_counts = []

        def bind(name, _signature):
            def fake(*args):
                if name == "cuDeviceGetDevResource":
                    pool = ctypes.cast(
                        args[1], ctypes.POINTER(probe.Resource)
                    ).contents
                    pool.kind, pool.count = 1, 16
                elif name == "cuDevSmResourceSplitByCount":
                    min_counts.append(args[-1])
                    part = ctypes.cast(
                        args[0], ctypes.POINTER(probe.Resource)
                    ).contents
                    part.kind, part.count = 1, 8
                elif name == "cuStreamGetDevResource":
                    return 801
                return 0

            return fake

        def check(rc, name):
            if rc:
                raise RuntimeError(name)

        with (
            self.assertRaisesRegex(RuntimeError, "stream resource"),
            ExitStack() as cleanup,
        ):
            probe.control_stream(
                bind, check, cleanup, 0, 16, dict(status="ok", count=16)
            )
        self.assertEqual(min_counts, [8])


if __name__ == "__main__":
    unittest.main()
