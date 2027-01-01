# SPDX-License-Identifier: GPL-2.0-only

import importlib.util
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

TOOL_PATH = Path(__file__).resolve().parents[1] / "qemu_smoke.py"


def load_module():
    spec = importlib.util.spec_from_file_location("qemu_smoke", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["qemu_smoke"] = mod
    spec.loader.exec_module(mod)
    return mod


MOD = load_module()


class QemuSmokeTests(unittest.TestCase):
    def test_find_qemu_precedence(self):
        self.assertEqual(MOD.find_qemu("/custom/qemu"), Path("/custom/qemu"))
        with mock.patch.dict(os.environ, {"QEMU": "/env/qemu"}, clear=False):
            self.assertEqual(MOD.find_qemu(None), Path("/env/qemu"))
        with mock.patch.dict(os.environ, {}, clear=True):
            with mock.patch.object(MOD.shutil, "which", return_value="/usr/bin/qemu-system-x86_64"):
                self.assertEqual(MOD.find_qemu(None), Path("/usr/bin/qemu-system-x86_64"))

    def test_find_ovmf_precedence(self):
        self.assertEqual(MOD.find_ovmf("/custom/OVMF.fd"), Path("/custom/OVMF.fd"))
        with mock.patch.dict(os.environ, {"OVMF": "/env/OVMF.fd"}, clear=False):
            self.assertEqual(MOD.find_ovmf(None), Path("/env/OVMF.fd"))

    def test_find_ovmf_vars_companion_detection(self):
        with tempfile.TemporaryDirectory() as td:
            d = Path(td)
            code = d / "OVMF_CODE_4M.fd"
            vars_f = d / "OVMF_VARS_4M.fd"
            code.write_bytes(b"")
            self.assertIsNone(MOD.find_ovmf_vars(code, None))
            vars_f.write_bytes(b"")
            with mock.patch.dict(os.environ, {}, clear=True):
                self.assertEqual(MOD.find_ovmf_vars(code, None), vars_f)
                self.assertEqual(MOD.find_ovmf_vars(code, "/explicit/vars.fd"), Path("/explicit/vars.fd"))
            with mock.patch.dict(os.environ, {"OVMF_VARS": "/env/vars.fd"}, clear=False):
                self.assertEqual(MOD.find_ovmf_vars(code, None), Path("/env/vars.fd"))

            edk_code = d / "edk2-x86_64-code.fd"
            edk_vars = d / "edk2-x86_64-vars.fd"
            edk_code.write_bytes(b"")
            edk_vars.write_bytes(b"")
            with mock.patch.dict(os.environ, {}, clear=True):
                self.assertEqual(MOD.find_ovmf_vars(edk_code, None), edk_vars)

    def _run_main(self, argv):
        with mock.patch.object(sys, "argv", ["qemu_smoke.py", *argv]):
            return MOD.main()

    def test_main_missing_loader_returns_2(self):
        with tempfile.TemporaryDirectory() as td:
            missing = Path(td) / "nope.efi"
            self.assertEqual(self._run_main(["--loader", str(missing)]), 2)

    def _make_fake_popen(self, payload: bytes):
        class FakeProc:
            def __init__(self, _cmd, stdout=None, **_kw):
                if stdout is not None:
                    stdout.write(payload)
                    stdout.flush()

            def poll(self):
                return 0

            def terminate(self):
                pass

            def kill(self):
                pass

            def wait(self, timeout=None):
                return 0

        return FakeProc

    def test_main_pass_and_cleanup(self):
        with tempfile.TemporaryDirectory() as td:
            d = Path(td)
            loader = d / "loader.efi"
            qemu = d / "qemu.exe"
            ovmf = d / "OVMF.fd"
            work = d / "work"
            for p in (loader, qemu, ovmf):
                p.write_bytes(b"MZ")
            all_markers = b"\n".join(m for m, _ in MOD.MARKERS) + b"\n"
            with mock.patch.object(MOD.subprocess, "Popen", self._make_fake_popen(all_markers)):
                rc = self._run_main([
                    "--loader", str(loader),
                    "--qemu", str(qemu),
                    "--ovmf", str(ovmf),
                    "--workdir", str(work),
                    "--timeout", "5",
                ])
            self.assertEqual(rc, 0)
            self.assertTrue((work / "serial.log").is_file())

            # Without --workdir/--keep, temp dir is cleaned up.
            created = []
            real_mkdtemp = tempfile.mkdtemp

            def spy_mkdtemp(*a, **kw):
                p = real_mkdtemp(*a, **kw)
                created.append(Path(p))
                return p

            with mock.patch.object(MOD.tempfile, "mkdtemp", side_effect=spy_mkdtemp):
                with mock.patch.object(MOD.subprocess, "Popen", self._make_fake_popen(all_markers)):
                    rc2 = self._run_main([
                        "--loader", str(loader),
                        "--qemu", str(qemu),
                        "--ovmf", str(ovmf),
                        "--timeout", "5",
                    ])
            self.assertEqual(rc2, 0)
            self.assertEqual(len(created), 1)
            self.assertFalse(created[0].exists())

    def test_main_missing_marker_returns_1_and_keeps_log(self):
        with tempfile.TemporaryDirectory() as td:
            d = Path(td)
            loader = d / "loader.efi"
            qemu = d / "qemu.exe"
            ovmf = d / "OVMF.fd"
            work = d / "work"
            for p in (loader, qemu, ovmf):
                p.write_bytes(b"MZ")
            partial = MOD.MARKERS[0][0] + b"\n"
            with mock.patch.object(MOD.subprocess, "Popen", self._make_fake_popen(partial)):
                rc = self._run_main([
                    "--loader", str(loader),
                    "--qemu", str(qemu),
                    "--ovmf", str(ovmf),
                    "--workdir", str(work),
                    "--timeout", "5",
                ])
            self.assertEqual(rc, 1)
            self.assertTrue((work / "serial.log").is_file())


if __name__ == "__main__":
    unittest.main()
