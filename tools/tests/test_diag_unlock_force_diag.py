# SPDX-License-Identifier: GPL-2.0-only
"""Offline tests for the diag-unlock.py --force-diag service quiesce, GPU
holder kill and cleanup/restore layer (ported from NVOC
auto-optimizer/test/linux_oc_recover.sh)."""

import contextlib
import importlib.util
import io
import os
from pathlib import Path
import signal
import tempfile
import unittest
from unittest import mock


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock_force_diag", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class FakeSystemd:
    def __init__(self, active=()):
        self.active = set(active)
        self.calls = []
        self.timeout_stop = set()

    def show(self, unit, timeout=None):
        if unit in self.active:
            return ({"Id": unit, "LoadState": "loaded", "ActiveState": "active",
                     "SubState": "running"}, False)
        return ({"Id": unit, "LoadState": "loaded", "ActiveState": "inactive",
                 "SubState": "dead"}, False)

    def quiet(self, *args, timeout=None):
        action = args[0]
        if action == "is-active":
            unit = args[-1]
            return (0 if unit in self.active else 3), False
        if action == "stop":
            unit = args[1]
            self.calls.append(("stop", unit))
            if unit in self.timeout_stop:
                return None, True
            self.active.discard(unit)
            return 0, False
        if action == "start":
            unit = args[1]
            self.calls.append(("start", unit))
            self.active.add(unit)
            return 0, False
        raise AssertionError(f"unexpected systemctl args: {args}")


def capture(fn, *args):
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        result = fn(*args)
    return buf.getvalue(), result


class ForceDiagServiceTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def _quiesce(self, svc, fake, containers=()):
        with mock.patch.object(self.mod, "_systemctl_found", return_value=True), \
                mock.patch.object(self.mod, "_systemctl_quiet", side_effect=fake.quiet), \
                mock.patch.object(self.mod, "_systemctl_show", side_effect=fake.show), \
                mock.patch.object(self.mod, "_docker_gpu_containers",
                                  return_value=list(containers)):
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                svc.quiesce()
            return buf.getvalue()

    def _restore(self, svc, fake):
        with mock.patch.object(self.mod, "_systemctl_found", return_value=True), \
                mock.patch.object(self.mod, "_systemctl_quiet", side_effect=fake.quiet), \
                mock.patch.object(self.mod, "_systemctl_show", side_effect=fake.show):
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                ok = svc.restore()
            return buf.getvalue(), ok

    def test_active_services_stopped_then_restored_once(self):
        fake = FakeSystemd({"nvidia-persistenced", "nv-hostengine"})
        svc = self.mod._ForceDiagServices()
        out = self._quiesce(svc, fake)
        self.assertIn("stopping related services before unbind: "
                      "nvidia-persistenced, nv-hostengine", out)
        self.assertEqual(fake.active, set())
        self.assertEqual(svc.stopped, ["nvidia-persistenced", "nv-hostengine"])
        # second quiesce is a no-op (multiple GPUs share one session)
        n = len(fake.calls)
        self._quiesce(svc, fake)
        self.assertEqual(len(fake.calls), n)
        out, ok = self._restore(svc, fake)
        self.assertTrue(ok)
        self.assertEqual(fake.active, {"nvidia-persistenced", "nv-hostengine"})
        self.assertEqual([c for c in fake.calls if c[0] == "start"],
                         [("start", "nv-hostengine"), ("start", "nvidia-persistenced")])
        self.assertIn("restarting nvidia-persistenced", out)
        # idempotent restore
        n = len(fake.calls)
        self._restore(svc, fake)
        self.assertEqual(len(fake.calls), n)

    def test_inactive_services_not_touched(self):
        fake = FakeSystemd()
        svc = self.mod._ForceDiagServices()
        out = self._quiesce(svc, fake)
        self.assertIn("no active related NVIDIA services to stop", out)
        self.assertEqual(fake.calls, [])
        _, ok = self._restore(svc, fake)
        self.assertTrue(ok)

    def test_stop_timeout_with_active_unit_aborts_and_restores(self):
        fake = FakeSystemd({"nvidia-persistenced", "nv-hostengine"})
        fake.timeout_stop.add("nvidia-persistenced")
        svc = self.mod._ForceDiagServices()
        with self.assertRaises(RuntimeError) as cm:
            self._quiesce(svc, fake)
        self.assertIn("cannot stop related service(s) before unbind: "
                      "nvidia-persistenced", str(cm.exception))
        # the one already stopped (nv-hostengine) is put back
        self.assertIn("nv-hostengine", fake.active)
        self.assertEqual(svc.stopped, [])

    def test_stop_timeout_then_late_stop_counts_as_stopped(self):
        class LateStopFake(FakeSystemd):
            def quiet(self, *args, timeout=None):
                if args[0] == "stop" and args[1] in self.timeout_stop:
                    self.calls.append(("stop", args[1]))
                    self.active.discard(args[1])
                    return None, True
                return super().quiet(*args, timeout=timeout)

        fake = LateStopFake({"nv-hostengine"})
        fake.timeout_stop.add("nv-hostengine")
        svc = self.mod._ForceDiagServices()
        out = self._quiesce(svc, fake)
        self.assertIn("timed out", out)
        self.assertEqual(svc.stopped, ["nv-hostengine"])
        self.assertEqual(fake.active, set())

    def test_display_manager_stopped_and_restored(self):
        fake = FakeSystemd({"display-manager"})
        svc = self.mod._ForceDiagServices()
        out = self._quiesce(svc, fake)
        self.assertIn("display-manager is active", out)
        self.assertIn("stopping display-manager", out)
        self.assertEqual(fake.active, set())
        out, ok = self._restore(svc, fake)
        self.assertTrue(ok)
        self.assertIn("restarting display-manager", out)
        self.assertIn("display-manager", fake.active)

    def test_docker_gpu_containers_stopped_and_restarted(self):
        fake = FakeSystemd()
        svc = self.mod._ForceDiagServices()
        with mock.patch.object(self.mod, "_docker_stop", return_value=True) as stop, \
                mock.patch.object(self.mod, "_docker_start", return_value=True) as start, \
                mock.patch.object(self.mod, "_docker_running", return_value=False):
            out = self._quiesce(svc, fake, containers=[("cid123", "/train")])
            self.assertIn("stopping GPU Docker containers", out)
            stop.assert_called_once_with("cid123", "/train")
            self.assertEqual(svc.stopped_containers, [("cid123", "/train")])
            out, ok = self._restore(svc, fake)
        self.assertTrue(ok)
        start.assert_called_once_with("cid123", "/train")
        self.assertEqual(svc.stopped_containers, [])

    def test_docker_gpu_container_detection(self):
        calls = []

        class R:
            def __init__(self, out, rc=0):
                self.stdout, self.returncode = out, rc

        def fake_docker(*args, timeout=10):
            calls.append(args)
            if args[0] == "ps":
                return R("cid1\ncid2\n")
            if args[0] == "inspect":
                fmt = args[2]
                cid = args[3]
                if cid == "cid1" and "DeviceRequests" in fmt:
                    return R('{"DeviceRequests":[{"Driver":"nvidia"}]} []')
                if cid == "cid1" and fmt == "{{.Name}}":
                    return R("/train")
                if cid == "cid2" and "DeviceRequests" in fmt:
                    return R("null []")
                return R("")
            return R("", 1)

        with mock.patch.object(self.mod.shutil, "which", return_value="/usr/bin/docker"), \
                mock.patch.object(self.mod, "_docker_cmd", side_effect=fake_docker):
            found = self.mod._docker_gpu_containers()
        self.assertEqual(found, [("cid1", "/train")])

    def test_verify_clean_restops_services_that_came_back(self):
        fake = FakeSystemd({"nvidia-persistenced"})
        svc = self.mod._ForceDiagServices()
        with mock.patch.object(self.mod, "_systemctl_found", return_value=True), \
                mock.patch.object(self.mod, "_systemctl_quiet", side_effect=fake.quiet), \
                mock.patch.object(self.mod, "_systemctl_show", side_effect=fake.show), \
                mock.patch.object(self.mod, "_docker_gpu_containers", return_value=[]), \
                mock.patch.object(self.mod, "_FORCE_DIAG_KILL_HOLDERS", True):
            svc.quiesce()
            self.assertEqual(fake.active, set())
            fake.active.add("nvidia-persistenced")  # respawned before unbind
            out, ok = capture(svc.verify_clean)
        self.assertTrue(ok)
        self.assertIn("is active again before unbind", out)
        self.assertEqual(fake.active, set())

    def test_kill_holders_kills_target_and_waits(self):
        holders_seq = iter([[(4242, ["/dev/nvidia0"])], []])
        with mock.patch.object(self.mod, "_force_diag_holders",
                               side_effect=lambda dev: (next(holders_seq), "0")), \
                mock.patch.object(self.mod, "_proc_ancestors", return_value=[]), \
                mock.patch.object(self.mod, "_FORCE_DIAG_KILL_HOLDERS", True), \
                mock.patch.object(self.mod, "_FORCE_DIAG_KILL_WAIT", 3.0), \
                mock.patch.object(self.mod.os, "kill") as kill, \
                mock.patch.object(self.mod.time, "sleep") as sleep:
            out, _ = capture(self.mod._force_diag_kill_holders, "/dev/p")
        self.assertIn("sent SIGKILL to 1 GPU holder process(es)", out)
        kill.assert_called_once_with(4242, self.mod._FORCE_DIAG_KILL_SIGNAL)
        sleep.assert_called_once_with(3.0)

    def test_kill_holders_refuses_with_no_kill_flag(self):
        with mock.patch.object(self.mod, "_force_diag_holders",
                               return_value=([(4242, ["/dev/nvidia0"])], "0")), \
                mock.patch.object(self.mod, "_FORCE_DIAG_KILL_HOLDERS", False), \
                mock.patch.object(self.mod.os, "kill") as kill:
            with self.assertRaises(RuntimeError) as cm:
                capture(self.mod._force_diag_kill_holders, "/dev/p")
        self.assertIn("--no-kill-holders", str(cm.exception))
        kill.assert_not_called()

    def test_kill_holders_survivors_abort_unbind(self):
        holders = [(4242, ["/dev/nvidia0"])]
        with mock.patch.object(self.mod, "_force_diag_holders",
                               return_value=(holders, "0")), \
                mock.patch.object(self.mod, "_proc_ancestors", return_value=[]), \
                mock.patch.object(self.mod, "_FORCE_DIAG_KILL_HOLDERS", True), \
                mock.patch.object(self.mod, "_FORCE_DIAG_KILL_WAIT", 0), \
                mock.patch.object(self.mod.os, "kill") as kill:
            with self.assertRaises(RuntimeError) as cm:
                capture(self.mod._force_diag_kill_holders, "/dev/p")
        kill.assert_called_once_with(4242, self.mod._FORCE_DIAG_KILL_SIGNAL)
        self.assertIn("survived SIGKILL", str(cm.exception))

    def test_prepare_unbind_retries_when_not_clean(self):
        holders = iter([[(9, ["/dev/nvidia0"])], []])
        fake_svc = mock.Mock()
        fake_svc.verify_clean.side_effect = [False, True]
        with mock.patch.object(self.mod, "_FORCE_DIAG_SERVICES", fake_svc), \
                mock.patch.object(self.mod, "_force_diag_kill_holders") as kill, \
                mock.patch.object(self.mod, "_force_diag_holders",
                                  side_effect=lambda dev: (next(holders), "0")):
            out, _ = capture(self.mod._force_diag_prepare_unbind, "/dev/p")
        self.assertEqual(fake_svc.quiesce.call_count, 2)
        self.assertEqual(kill.call_count, 2)
        self.assertEqual(fake_svc.verify_clean.call_count, 2)
        self.assertIn("cleanup pass 1 incomplete", out)

    def test_prepare_unbind_refuses_after_three_passes(self):
        fake_svc = mock.Mock()
        fake_svc.verify_clean.return_value = False
        with mock.patch.object(self.mod, "_FORCE_DIAG_SERVICES", fake_svc), \
                mock.patch.object(self.mod, "_force_diag_kill_holders"), \
                mock.patch.object(self.mod, "_force_diag_holders",
                                  return_value=([], "0")):
            with self.assertRaises(RuntimeError) as cm:
                capture(self.mod._force_diag_prepare_unbind, "/dev/p")
        self.assertIn("could not reach a clean unbind state", str(cm.exception))

    def test_bar0_prepares_services_and_holders_before_unbind(self):
        calls = []
        fake_svc = mock.Mock()
        fake_svc.quiesce.side_effect = lambda: calls.append("quiesce")
        fake_svc.verify_clean.side_effect = lambda: calls.append("verify") or True
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as td:
            with open(os.path.join(td, "resource"), "w") as f:
                f.write("0x1000 0x1000 0x0\n")
            with open(os.path.join(td, "resource0"), "wb") as f:
                f.write(b"")
            unbound = []
            with mock.patch.object(self.mod.mmap, "mmap",
                                   side_effect=[OSError(22, "Invalid argument"),
                                                mock.Mock()]), \
                    mock.patch.object(self.mod, "_bound_driver_name",
                                      return_value="nvidia"), \
                    mock.patch.object(self.mod, "_driver_io",
                                      side_effect=lambda n, a, d: calls.append(
                                          (n, a, os.path.basename(d)))), \
                    mock.patch.object(self.mod, "_force_diag_holders",
                                      return_value=([], "0")), \
                    mock.patch.object(self.mod, "_force_diag_kill_holders",
                                      side_effect=lambda d: calls.append("kill")), \
                    mock.patch.object(self.mod, "_FORCE_DIAG_SERVICES", fake_svc), \
                    mock.patch.object(self.mod, "_FORCE_DIAG_UNBOUND", unbound):
                buf = io.StringIO()
                with contextlib.redirect_stdout(buf):
                    self.mod.Bar0(td, force_diag=True)
        self.assertEqual(calls, [
            "quiesce", "kill", "verify",
            ("nvidia", "unbind", os.path.basename(td)),
        ])
        self.assertEqual(unbound, [(td, "nvidia")])
        self.assertIn("force-diag: unbinding nvidia", buf.getvalue())

    def test_bar0_aborts_unbind_when_service_quiesce_fails(self):
        calls = []
        fake_svc = mock.Mock()
        fake_svc.quiesce.side_effect = RuntimeError("cannot stop related service(s)")
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as td:
            with open(os.path.join(td, "resource"), "w") as f:
                f.write("0x1000 0x1000 0x0\n")
            with open(os.path.join(td, "resource0"), "wb") as f:
                f.write(b"")
            with mock.patch.object(self.mod.mmap, "mmap",
                                   side_effect=OSError(22, "Invalid argument")), \
                    mock.patch.object(self.mod, "_bound_driver_name",
                                      return_value="nvidia"), \
                    mock.patch.object(self.mod, "_driver_io",
                                      side_effect=lambda *a: calls.append(a)), \
                    mock.patch.object(self.mod, "_force_diag_holders",
                                      return_value=([], "0")), \
                    mock.patch.object(self.mod, "_FORCE_DIAG_SERVICES", fake_svc), \
                    mock.patch.object(self.mod, "_FORCE_DIAG_UNBOUND", []):
                with self.assertRaises(RuntimeError):
                    self.mod.Bar0(td, force_diag=True)
        self.assertEqual(calls, [])

    def test_bar0_eperm_reports_lockdown_without_unbind(self):
        calls = []
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as td:
            with open(os.path.join(td, "resource"), "w") as f:
                f.write("0x1000 0x1000 0x0\n")
            with open(os.path.join(td, "resource0"), "wb") as f:
                f.write(b"")
            with mock.patch.object(
                    self.mod.mmap, "mmap",
                    side_effect=[PermissionError(1, "Operation not permitted"),
                                 PermissionError(1, "Operation not permitted")]), \
                    mock.patch.object(self.mod, "_driver_io",
                                      side_effect=lambda *a: calls.append(a)), \
                    mock.patch.object(self.mod, "_bound_driver_name",
                                      return_value="nvidia"), \
                    mock.patch.object(self.mod, "_force_diag_prepare_unbind",
                                      side_effect=lambda d: calls.append(("prepare", d))):
                for force_diag in (False, True):
                    with self.assertRaises(RuntimeError) as cm:
                        self.mod.Bar0(td, force_diag=force_diag)
                    msg = str(cm.exception)
                    self.assertIn("EPERM", msg)
                    self.assertIn("LOCKDOWN_PCI_ACCESS", msg)
                    self.assertIn("Secure Boot", msg)
                    self.assertIn("--force-diag", msg)
        self.assertEqual(calls, [])

    def test_cleanup_rebinds_drivers_then_restores_services(self):
        order = []
        fake_svc = mock.Mock()
        with mock.patch.object(self.mod, "_FORCE_DIAG_UNBOUND",
                               [("p1", "nvidia"), ("p2", "nvidia")]), \
                mock.patch.object(self.mod, "_driver_io",
                                  side_effect=lambda *a: order.append(a)), \
                mock.patch.object(self.mod, "_FORCE_DIAG_SERVICES", fake_svc):
            fake_svc.restore.side_effect = lambda: order.append(("restore",)) or True
            _, rc = capture(self.mod._force_diag_cleanup)
        self.assertEqual(rc, 0)
        self.assertEqual(order, [
            ("nvidia", "bind", "p2"),
            ("nvidia", "bind", "p1"),
            ("restore",),
        ])
        self.assertEqual(self.mod._FORCE_DIAG_UNBOUND, [])


if __name__ == "__main__":
    unittest.main()
