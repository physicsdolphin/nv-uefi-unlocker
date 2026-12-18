# SPDX-License-Identifier: GPL-2.0-only
"""Offline tests for the diag-unlock.py ssdiag 0.8.32 disk/partition GUID
inventory layer (Linux sysfs/udev/lsblk identity output)."""

import io
import importlib.util
from pathlib import Path
import unittest
from unittest import mock


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class DiskIdentityHelperTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def test_norm_guid_accepts_braces_and_case_and_rejects_non_guids(self):
        self.assertEqual(
            self.mod._norm_guid("{288B90C1-26D8-4BC0-BB96-9CC03997723E}"),
            "288b90c1-26d8-4bc0-bb96-9cc03997723e",
        )
        self.assertEqual(
            self.mod._norm_guid(" 85163062-94d8-11ed-9b57-8045dd0620a1 "),
            "85163062-94d8-11ed-9b57-8045dd0620a1",
        )
        for bad in ("", "deadbeef", "1a2b3c4d-01",
                    "288b90c1-26d8-4bc0-bb96-9cc03997723",
                    "288b90c1-26d8-4bc0-bb96-9cc03997723g",
                    "288b90c1-26d8-4bc0-bb969cc03997723e1"):
            self.assertEqual(self.mod._norm_guid(bad), "", bad)

    def test_norm_mbr_sig_normalizes_lowercase_hex(self):
        self.assertEqual(self.mod._norm_mbr_sig("0x1A2B3C4D"), "1a2b3c4d")
        self.assertEqual(self.mod._norm_mbr_sig(" 1a2b3c4d "), "1a2b3c4d")
        for bad in ("", "1a2b3c4", "1a2b3c4d0", "1a2b3zzz"):
            self.assertEqual(self.mod._norm_mbr_sig(bad), "", bad)

    def test_udev_props_reads_only_e_lines(self):
        text = "\n".join([
            "I:1234",
            "E:ID_PART_TABLE_TYPE=gpt",
            "E:ID_PART_TABLE_UUID=85163062-94d8-11ed-9b57-8045dd0620a1",
            "G:systemd",
            "S:disk/by-id/foo",
        ])
        with mock.patch.object(self.mod, "_read", return_value=text) as rd:
            props = self.mod._udev_props("8:0")
        rd.assert_called_once_with("/run/udev/data/b8:0")
        self.assertEqual(props["ID_PART_TABLE_TYPE"], "gpt")
        self.assertEqual(props["ID_PART_TABLE_UUID"],
                         "85163062-94d8-11ed-9b57-8045dd0620a1")
        self.assertNotIn("I", props)


class DiskReportIdentityTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def test_disk_report_emits_gpt_disk_partition_guids_and_mbr_signature(self):
        # Fictional sysfs: sda is GPT with parts 1/3, sdb is MBR with part 1.
        files = {
            "/sys/block/sda/size": "2048000",
            "/sys/block/sda/device/model": "Test GPT Disk",
            "/sys/block/sda/dev": "8:0",
            "/sys/block/sda/sda1/partition": "1",
            "/sys/block/sda/sda1/start": "2048",
            "/sys/block/sda/sda1/size": "1048576",
            "/sys/block/sda/sda1/dev": "8:1",
            "/sys/block/sda/sda3/partition": "3",
            "/sys/block/sda/sda3/start": "1050624",
            "/sys/block/sda/sda3/size": "997376",
            "/sys/block/sda/sda3/dev": "8:3",
            "/sys/block/sdb/size": "100000",
            "/sys/block/sdb/device/model": "Test MBR Disk",
            "/sys/block/sdb/dev": "9:0",
            "/sys/block/sdb/sdb1/partition": "1",
            "/sys/block/sdb/sdb1/start": "63",
            "/sys/block/sdb/sdb1/size": "99937",
            "/sys/block/sdb/sdb1/dev": "9:1",
        }
        udev = {
            "8:0": {"ID_PART_TABLE_TYPE": "gpt",
                    "ID_PART_TABLE_UUID": "85163062-94d8-11ed-9b57-8045dd0620a1"},
            "8:1": {"ID_PART_ENTRY_UUID": "{288B90C1-26D8-4BC0-BB96-9CC03997723E}"},
            "8:3": {"ID_PART_ENTRY_UUID": "2136fb28-e8b2-4fd1-bfd0-aa20ec260e98"},
            "9:0": {"ID_PART_TABLE_TYPE": "dos",
                    "ID_PART_TABLE_UUID": "0x1A2B3C4D"},
            "9:1": {"ID_PART_ENTRY_NUMBER": "1"},
        }

        def norm(p):
            return p.replace("\\", "/")

        def fake_listdir(path):
            path = norm(path)
            if path == "/sys/block":
                return ["sdb", "sda", "loop0"]
            if path == "/sys/block/sda":
                return ["sda1", "sda3"]
            if path == "/sys/block/sdb":
                return ["sdb1"]
            raise FileNotFoundError(path)

        def fake_isdir(path):
            return norm(path) in {"/sys/block/sda/sda1", "/sys/block/sda/sda3",
                                  "/sys/block/sdb/sdb1"}

        def fake_exists(path):
            return norm(path).endswith("/partition")

        with mock.patch.object(self.mod, "_read",
                               side_effect=lambda p: files.get(norm(p), "")), \
             mock.patch.object(self.mod, "_udev_props", side_effect=lambda d: udev.get(d, {})), \
             mock.patch.object(self.mod, "_lsblk_identity", return_value={}), \
             mock.patch.object(self.mod, "_partuuid_links", return_value={}), \
             mock.patch.object(self.mod.os, "listdir", side_effect=fake_listdir), \
             mock.patch.object(self.mod.os.path, "isdir", side_effect=fake_isdir), \
             mock.patch.object(self.mod.os.path, "exists", side_effect=fake_exists), \
             mock.patch("builtins.open", return_value=io.StringIO("")):
            lines = self.mod._disk_report_linux()
        # Color is off in tests unless a TTY; force plain if CI has one.
        plain = [self.mod.paint("0", l) for l in lines]
        self.assertTrue(plain[0].startswith("DISK: #0 Test GPT Disk - 1000 MiB  GUID="
                                            "85163062-94d8-11ed-9b57-8045dd0620a1"),
                        plain[0])
        self.assertTrue(plain[1].startswith("PART: disk 0 @ 1 MiB size 512 MiB"),
                        plain[1])
        self.assertTrue(plain[1].endswith(
            "  part1 GUID=288b90c1-26d8-4bc0-bb96-9cc03997723e"), plain[1])
        # sda3 sorts after sda1 and keeps its GPT partition number 3.
        self.assertTrue(plain[2].endswith(
            "  part3 GUID=2136fb28-e8b2-4fd1-bfd0-aa20ec260e98"), plain[2])
        self.assertTrue(plain[3].startswith("DISK: #1 Test MBR Disk - "), plain[3])
        self.assertTrue(plain[3].endswith("  MBR-SIG=1a2b3c4d"), plain[3])
        self.assertTrue(plain[4].endswith("  part1"), plain[4])
        self.assertNotIn("GUID=", plain[4])

    def test_disk_report_uses_lsblk_fallback_and_partuuid_links(self):
        files = {
            "/sys/block/sda/size": "2048",
            "/sys/block/sda/dev": "8:0",
            "/sys/block/sda/sda1/partition": "1",
            "/sys/block/sda/sda1/start": "2048",
            "/sys/block/sda/sda1/size": "1024",
            "/sys/block/sda/sda1/dev": "8:1",
        }
        lsblk = {
            "sda": ("gpt", "527805a6-5b6d-47a8-aa99-d42f597baee2", ""),
            "sda1": ("gpt", "", "a0e6e457-c129-45c9-8ae9-0088f7e39d91"),
        }

        def norm(p):
            return p.replace("\\", "/")

        def fake_listdir(path):
            path = norm(path)
            if path == "/sys/block":
                return ["sda"]
            if path == "/sys/block/sda":
                return ["sda1"]
            raise FileNotFoundError(path)

        with mock.patch.object(self.mod, "_read",
                               side_effect=lambda p: files.get(norm(p), "")), \
             mock.patch.object(self.mod, "_udev_props", return_value={}), \
             mock.patch.object(self.mod, "_lsblk_identity", return_value=lsblk), \
             mock.patch.object(self.mod, "_partuuid_links", return_value={}), \
             mock.patch.object(self.mod.os, "listdir", side_effect=fake_listdir), \
             mock.patch.object(self.mod.os.path, "isdir", return_value=True), \
             mock.patch.object(self.mod.os.path, "exists", return_value=True), \
             mock.patch("builtins.open", return_value=io.StringIO("")):
            lines = self.mod._disk_report_linux()
        plain = [self.mod.paint("0", l) for l in lines]
        self.assertIn("GUID=527805a6-5b6d-47a8-aa99-d42f597baee2", plain[0])
        self.assertIn("part1 GUID=a0e6e457-c129-45c9-8ae9-0088f7e39d91", plain[1])


if __name__ == "__main__":
    unittest.main()
