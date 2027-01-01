# SPDX-License-Identifier: GPL-2.0-only

import importlib.util
from pathlib import Path
import struct
import sys
import tempfile
import unittest
from unittest import mock

TOOL_PATH = Path(__file__).resolve().parents[2] / "check_efi.py"

TX_BANNER = b" ** TX BUILD: CONTAINS GPU-WRITE PATHS **"
DIAG_BANNER = b" ** DIAG BUILD: SURGERY ONLY - NO GPU-WRITE PATHS COMPILED **"
RO1_BANNER = b" read-only build: enumerate + sample + chain-load"
RO2_BANNER = b" console output only; no GPU writes by design"


def load_module():
    spec = importlib.util.spec_from_file_location("check_efi", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["check_efi"] = mod
    spec.loader.exec_module(mod)
    return mod


MOD = load_module()


def make_efi_pe(
    banner: bytes = b"",
    *,
    machine: int = 0x8664,
    magic: int = 0x20B,
    subsystem: int = 10,
    opt_size: int = 240,
) -> bytes:
    buf = bytearray(0x200)
    buf[0:2] = b"MZ"
    struct.pack_into("<I", buf, 0x3C, 0x80)
    buf[0x80:0x84] = b"PE\0\0"
    struct.pack_into("<HHIIIHH", buf, 0x84, machine, 0, 0, 0, 0, opt_size, 0)
    struct.pack_into("<H", buf, 0x98, magic)
    struct.pack_into("<H", buf, 0x98 + 68, subsystem)
    return bytes(buf) + banner


class CheckEfiTests(unittest.TestCase):
    def _run_on_bytes(self, data: bytes) -> int:
        with tempfile.TemporaryDirectory() as td:
            p = Path(td) / "loader.efi"
            p.write_bytes(data)
            with mock.patch.object(sys, "argv", ["check_efi.py", str(p)]):
                return MOD.main()

    def test_valid_build_classifications(self):
        self.assertEqual(self._run_on_bytes(make_efi_pe(TX_BANNER)), 0)
        self.assertEqual(self._run_on_bytes(make_efi_pe(RO1_BANNER + b"\n" + RO2_BANNER)), 2)
        self.assertEqual(self._run_on_bytes(make_efi_pe(DIAG_BANNER)), 3)

    def test_missing_file_returns_1(self):
        with tempfile.TemporaryDirectory() as td:
            missing = Path(td) / "missing.efi"
            with mock.patch.object(sys, "argv", ["check_efi.py", str(missing)]):
                self.assertEqual(MOD.main(), 1)

    def test_pe_efi_x64_rejections(self):
        ok_pe = make_efi_pe(TX_BANNER)
        self.assertEqual(MOD.pe_efi_x64(ok_pe), (True, "PE32+ x64 EFI application"))

        # Missing MZ header.
        self.assertFalse(MOD.pe_efi_x64(b"\x00" * 0x40)[0])
        # Out-of-range e_lfanew.
        bad_lf = bytearray(ok_pe)
        struct.pack_into("<I", bad_lf, 0x3C, len(bad_lf))
        self.assertFalse(MOD.pe_efi_x64(bytes(bad_lf))[0])
        # Missing PE\0\0 signature.
        bad_sig = bytearray(ok_pe)
        bad_sig[0x80:0x84] = b"XX\0\0"
        self.assertFalse(MOD.pe_efi_x64(bytes(bad_sig))[0])
        # Non-x64 machine, short opt_size, PE32 magic, non-EFI subsystem.
        self.assertEqual(self._run_on_bytes(make_efi_pe(TX_BANNER, machine=0x014C)), 1)
        self.assertEqual(self._run_on_bytes(make_efi_pe(TX_BANNER, opt_size=68)), 1)
        self.assertEqual(self._run_on_bytes(make_efi_pe(TX_BANNER, magic=0x10B)), 1)
        self.assertEqual(self._run_on_bytes(make_efi_pe(TX_BANNER, subsystem=3)), 1)

    def test_banner_anomalies_fail_closed(self):
        cases = [
            b"",
            RO1_BANNER,
            RO2_BANNER,
            TX_BANNER + TX_BANNER,
            TX_BANNER + RO1_BANNER + RO2_BANNER,
            TX_BANNER + DIAG_BANNER,
            DIAG_BANNER + RO1_BANNER + RO2_BANNER,
        ]
        for payload in cases:
            self.assertEqual(self._run_on_bytes(make_efi_pe(payload)), 1, repr(payload))


if __name__ == "__main__":
    unittest.main()
