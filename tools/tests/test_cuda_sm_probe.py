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
        self.assertIn(".target sm_75", probe.legacy_ptx(8, 6))
        self.assertIn(".target sm_70", probe.legacy_ptx(7, 0))
        self.assertIn(".version 7.1", probe.GA104_PTX)
        self.assertIn(".target sm_86", probe.GA104_PTX)
        self.assertIn("fma.rn.f32", probe.GA104_PTX)

    @patch.object(probe, "system_smi", return_value="mock-smi")
    def test_board_selection(self, _smi):
        line = (
            "00000000:AB:00.0,0x248910DE,0x00000000,"
            "test-vbios,test-driver,180,180,35"
        )
        with patch.object(probe.subprocess, "check_output", return_value=line):
            bus, board = probe.select_board()
            self.assertEqual(bus, "0000:AB:00.0")
            self.assertEqual(board["limit_W"], 180)
        for bad in (
            "",
            line + "\n" + line,
            line.replace("2489", "2484"),
            line.replace(",35", ",75"),
            line.replace(",35", ",nan"),
        ):
            with patch.object(
                probe.subprocess, "check_output", return_value=bad
            ):
                with self.assertRaises(RuntimeError):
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

        for capability, reason in (
            (dict(status="unsupported ABI"), "unsupported ABI"),
            (dict(status="ok", count=38), "cuStreamGetDevResource"),
            (dict(status="ok", count=36), "38-SM baseline"),
        ):
            with self.assertRaisesRegex(RuntimeError, reason):
                probe.control_stream(missing, None, None, 0, 38, capability)

    def test_sparse_and_reported_only(self):
        ids = list(range(0, 76, 2))
        sample = probe.check_launch(simulated(ids), 38, 43)
        self.assertEqual(sample["distinct"], 38)
        self.assertTrue(probe.assess(38, [sample] * 5)["verified"])
        self.assertFalse(probe.assess(38, [sample] * 5)["exceeds_38"])
        self.assertFalse(probe.assess(40, [sample] * 5)["verified"])
        large = probe.check_launch(simulated(range(40)), 40, 43)
        self.assertTrue(probe.assess(40, [large] * 5, 40)["exceeds_38"])
        self.assertFalse(probe.assess(40, [large] * 5, 38)["verified"])
        self.assertFalse(probe.assess(40, [large] * 4 + [sample])["verified"])
        self.assertFalse(probe.assess(40, [large] * 4)["verified"])

    def test_invalid_geometry_and_rotating_ids(self):
        for count in (0, 39, 50):
            row = dict(distinct=count, missing=0, lane_errors=0)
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
    def test_control_cleanup_on_read_failure(self):
        calls = []

        def bind(name, _signature):
            def fake(*args):
                calls.append(name)
                if name == "cuDeviceGetDevResource":
                    pool = ctypes.cast(
                        args[1], ctypes.POINTER(probe.Resource)
                    ).contents
                    pool.kind, pool.count = 1, 38
                elif name == "cuDevSmResourceSplitByCount":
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
                bind, check, cleanup, 0, 38, dict(status="ok", count=38)
            )
        self.assertEqual(
            calls[-2:], ["cuStreamDestroy_v2", "cuGreenCtxDestroy"]
        )


if __name__ == "__main__":
    unittest.main()
