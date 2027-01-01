# SPDX-License-Identifier: GPL-2.0-only
"""Offline tests for the diag-unlock.py Linux --ovr-race automatic
transaction helpers (quiesce/unload/bus-reset/PCI-CMD/race/load/verify/
restore, --dry-run, stale-OVR guard, holder scope, module snapshot)."""

import contextlib
import importlib.util
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest import mock


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock_ovr_lifecycle", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class FakeBar:
    def __init__(self, words=None):
        self.words = dict(words or {})
        self.writes = []

    def rd(self, off):
        return self.words.get(off, 0)

    def wr(self, off, val):
        self.writes.append((off, val))
        self.words[off] = val

    def close(self):
        pass


class FakeServices:
    def __init__(self):
        self.stopped = []
        self.stopped_containers = []
        self.quiesced = 0
        self.restored = 0
        self.verify_calls = 0
        self.restore_ok = True

    def quiesce(self):
        self.quiesced += 1

    def verify_clean(self):
        self.verify_calls += 1
        return True

    def restore(self):
        self.restored += 1
        return self.restore_ok


def args(**kw):
    base = dict(quiesce_gpu=False, unload_nvidia=False, fix_pci_cmd=False,
                bus_reset=False, ovr_clear=False, ovr_race=False,
                load_nvidia=False, verify_sm=False, dry_run=False,
                force_diag=False)
    base.update(kw)
    return mock.Mock(**base)


class UnitStateTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def _should(self, kv, timed_out=False):
        with mock.patch.object(self.mod, "_systemctl_found", return_value=True), \
                mock.patch.object(self.mod, "_systemctl_show",
                                  return_value=(kv, timed_out)):
            return self.mod._unit_should_stop("u.service")

    def test_active_activating_reloading_deactivating_stop(self):
        for state, sub in (("active", "running"), ("activating", "auto-restart"),
                           ("reloading", "reload"), ("deactivating", "stop")):
            self.assertTrue(self._should({"Id": "u.service", "LoadState": "loaded",
                                          "ActiveState": state, "SubState": sub}), state)

    def test_inactive_failed_not_found_do_not_stop(self):
        self.assertFalse(self._should({"Id": "u.service", "LoadState": "loaded",
                                       "ActiveState": "inactive", "SubState": "dead"}))
        self.assertFalse(self._should({"Id": "u.service", "LoadState": "loaded",
                                       "ActiveState": "failed", "SubState": "failed"}))
        self.assertFalse(self._should({"Id": "u.service", "LoadState": "not-found",
                                       "ActiveState": "inactive", "SubState": "dead"}))

    def test_unresponsive_systemd_fails_closed(self):
        self.assertTrue(self._should(None, True))


class HolderKillTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def test_sigterm_then_sigkill_then_clean(self):
        state = {"killed": False}
        kills = []

        def fake_holders(dev):
            return ([] if state["killed"] else [(4242, ["/dev/nvidia0"])]), "0"

        def fake_kill(pid, sig):
            kills.append((pid, sig))
            if sig == self.mod._FORCE_DIAG_KILL_SIGNAL:
                state["killed"] = True

        ticks = {"n": 0}

        def fake_monotonic():
            ticks["n"] += 1
            return float(ticks["n"])

        with mock.patch.object(self.mod, "_force_diag_holders", side_effect=fake_holders), \
                mock.patch.object(self.mod, "_proc_ancestors", return_value=[]), \
                mock.patch.object(self.mod, "_FORCE_DIAG_KILL_HOLDERS", True), \
                mock.patch.object(self.mod, "_FORCE_DIAG_KILL_WAIT", 0.0), \
                mock.patch.object(self.mod.os, "kill", side_effect=fake_kill), \
                mock.patch.object(self.mod.time, "sleep"), \
                mock.patch.object(self.mod.time, "monotonic", side_effect=fake_monotonic):
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                self.mod._ovr_kill_target_holders("/dev/p")
        self.assertEqual(kills, [(4242, self.mod.signal.SIGTERM),
                                 (4242, self.mod._FORCE_DIAG_KILL_SIGNAL)])
        self.assertIn("SIGTERM", buf.getvalue())
        self.assertIn("SIGKILL", buf.getvalue())

    def test_no_kill_holders_refuses(self):
        with mock.patch.object(self.mod, "_force_diag_holders",
                               return_value=([(4242, ["/dev/nvidia0"])], "0")), \
                mock.patch.object(self.mod, "_FORCE_DIAG_KILL_HOLDERS", False), \
                mock.patch.object(self.mod.os, "kill") as kill:
            with self.assertRaises(RuntimeError) as cm:
                self.mod._ovr_kill_target_holders("/dev/p")
        self.assertIn("--no-kill-holders", str(cm.exception))
        kill.assert_not_called()

    def test_protected_ancestor_not_signalled(self):
        ticks = {"n": 0}

        def fake_monotonic():
            ticks["n"] += 1
            return float(ticks["n"])

        with mock.patch.object(self.mod, "_force_diag_holders",
                               return_value=([(4242, ["/dev/nvidia0"])], "0")), \
                mock.patch.object(self.mod, "_proc_ancestors", return_value=[4242]), \
                mock.patch.object(self.mod, "_FORCE_DIAG_KILL_HOLDERS", True), \
                mock.patch.object(self.mod.os, "kill") as kill, \
                mock.patch.object(self.mod.time, "sleep"), \
                mock.patch.object(self.mod.time, "monotonic", side_effect=fake_monotonic):
            try:
                self.mod._ovr_kill_target_holders("/dev/p")
            except RuntimeError:
                pass
        kill.assert_not_called()

    def test_survivors_abort(self):
        ticks = {"n": 0}

        def fake_monotonic():
            ticks["n"] += 1
            return float(ticks["n"])

        with mock.patch.object(self.mod, "_force_diag_holders",
                               return_value=([(4242, ["/dev/nvidia0"])], "0")), \
                mock.patch.object(self.mod, "_proc_ancestors", return_value=[]), \
                mock.patch.object(self.mod, "_FORCE_DIAG_KILL_HOLDERS", True), \
                mock.patch.object(self.mod, "_FORCE_DIAG_KILL_WAIT", 0.0), \
                mock.patch.object(self.mod.os, "kill"), \
                mock.patch.object(self.mod.time, "sleep"), \
                mock.patch.object(self.mod.time, "monotonic", side_effect=fake_monotonic):
            with self.assertRaises(RuntimeError) as cm:
                self.mod._ovr_kill_target_holders("/dev/p")
        self.assertIn("survived SIGKILL", str(cm.exception))


class ModuleStackTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def test_unload_order_includes_peermem(self):
        calls = []
        loaded = {"nvidia", "nvidia_drm", "nvidia_modeset", "nvidia_uvm",
                  "nvidia_peermem"}

        def fake_loaded():
            return set(loaded)

        def fake_run(argv, timeout):
            calls.append(argv)
            mod = argv[-1]
            if argv[:2] == ["modprobe", "-r"]:
                loaded.discard(mod)
            return 0, "", False

        snapshot = sorted(loaded)
        with mock.patch.object(self.mod, "_ovr_loaded_module_set", side_effect=fake_loaded), \
                mock.patch.object(self.mod, "_run_deadline", side_effect=fake_run):
            ok, detail = self.mod._ovr_unload_modules(snapshot)
        self.assertTrue(ok)
        self.assertEqual([c[-1] for c in calls],
                         ["nvidia_peermem", "nvidia_drm", "nvidia_uvm",
                          "nvidia_modeset", "nvidia"])

    def test_load_restores_exact_set_in_order(self):
        calls = []
        loaded = {"nvidia"}
        snapshot = ["nvidia", "nvidia_drm", "nvidia_modeset", "nvidia_uvm"]

        def fake_modprobe(argv):
            calls.append(list(argv))
            mod = argv[0]
            if mod == "nvidia_drm":
                loaded.add("nvidia_drm")
            else:
                loaded.add(mod)
            return True, ""

        with mock.patch.object(self.mod, "_ovr_modprobe_load", side_effect=fake_modprobe), \
                mock.patch.object(self.mod, "_ovr_loaded_module_set",
                                  side_effect=lambda: set(loaded)):
            ok, got = self.mod._ovr_load_modules(snapshot)
        self.assertTrue(ok)
        self.assertIn(["nvidia", self.mod._OVR_DPM_PARAM], calls)
        self.assertIn(["nvidia_drm", "modeset=1", "fbdev=1"], calls)
        self.assertEqual(got, {"nvidia", "nvidia_drm", "nvidia_modeset", "nvidia_uvm"})

    def test_load_standard_stack_when_snapshot_empty(self):
        calls = []

        def fake_modprobe(argv):
            calls.append(list(argv))
            return True, ""

        loaded = set()

        def fake_loaded():
            return set(loaded)

        def fake_run(argv, timeout):
            calls.append(list(argv))
            loaded.add(argv[-1] if argv[0] != "modprobe" else argv[-1])
            return True, ""

        with mock.patch.object(self.mod, "_ovr_modprobe_load",
                               side_effect=lambda argv: (loaded.add(argv[0]), (True, ""))[1]), \
                mock.patch.object(self.mod, "_ovr_loaded_module_set",
                                  side_effect=fake_loaded):
            ok, got = self.mod._ovr_load_modules([])
        self.assertTrue(ok)
        self.assertEqual(got, set(self.mod._OVR_STANDARD_STACK))

    def test_missing_module_makes_load_fail(self):
        with mock.patch.object(self.mod, "_ovr_modprobe_load", return_value=(True, "")), \
                mock.patch.object(self.mod, "_ovr_loaded_module_set", return_value={"nvidia"}):
            ok, got = self.mod._ovr_load_modules(["nvidia", "nvidia_drm"])
        self.assertFalse(ok)
        self.assertEqual(got, {"nvidia"})


class RegisterTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def test_fix_pci_cmd_sets_mem_and_bme(self):
        with tempfile.TemporaryDirectory() as td:
            cfg = os.path.join(td, "config")
            with open(cfg, "wb") as f:
                f.write(b"\x00" * 4)
                f.write((0x0003).to_bytes(2, "little"))
                f.write(b"\x00" * 2)
            cmd = self.mod._ovr_fix_pci_cmd(td)
            self.assertEqual(cmd & 0x0006, 0x0006)
            with open(cfg, "rb") as f:
                f.seek(4)
                self.assertEqual(int.from_bytes(f.read(2), "little"), 0x0007)


class BusResetTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def _dev(self, td, prev):
        with open(os.path.join(td, "reset"), "w") as f:
            f.write("")
        with open(os.path.join(td, "reset_method"), "w") as f:
            f.write(prev)

    def test_refuses_unrelated_bridge_subordinate(self):
        with tempfile.TemporaryDirectory() as td:
            self._dev(td, "flr bus")
            with mock.patch.object(self.mod, "_find_parent_bridge_dir", return_value="/x"), \
                    mock.patch.object(self.mod, "_ovr_bridge_unrelated",
                                      return_value=["0000:02:00.0"]):
                ok, detail = self.mod._ovr_bus_reset(td)
        self.assertFalse(ok)
        self.assertIn("unrelated subordinate", detail)

    def test_writes_bus_reset_and_restores_prior_selection(self):
        writes = []
        with tempfile.TemporaryDirectory() as td:
            self._dev(td, "bus")
            with mock.patch.object(self.mod, "_find_parent_bridge_dir", return_value=None), \
                    mock.patch.object(self.mod, "_ovr_bridge_unrelated",
                                      return_value=[]), \
                    mock.patch.object(self.mod, "_ovr_sysfs_write_deadline",
                                      side_effect=lambda p, v, timeout=10.0: writes.append(
                                          (os.path.basename(p), v))):
                ok, detail = self.mod._ovr_bus_reset(td)
        self.assertTrue(ok)
        self.assertEqual(writes, [("reset_method", "bus"), ("reset", "1"),
                                  ("reset_method", "bus")])

    def test_supported_list_form_restores_default(self):
        writes = []
        with tempfile.TemporaryDirectory() as td:
            self._dev(td, "flr bus")
            with mock.patch.object(self.mod, "_find_parent_bridge_dir", return_value=None), \
                    mock.patch.object(self.mod, "_ovr_bridge_unrelated",
                                      return_value=[]), \
                    mock.patch.object(self.mod, "_ovr_sysfs_write_deadline",
                                      side_effect=lambda p, v, timeout=10.0: writes.append(
                                          (os.path.basename(p), v))):
                ok, _ = self.mod._ovr_bus_reset(td)
        self.assertTrue(ok)
        self.assertEqual(writes[-1], ("reset_method", "default"))

    def test_parent_reset_subordinate_fallback(self):
        writes = []
        with tempfile.TemporaryDirectory() as td:
            self._dev(td, "flr")
            with tempfile.TemporaryDirectory() as bd:
                with open(os.path.join(bd, "reset_subordinate"), "w") as f:
                    f.write("")
                with mock.patch.object(self.mod, "_find_parent_bridge_dir",
                                       return_value=bd), \
                        mock.patch.object(self.mod, "_ovr_bridge_unrelated",
                                          return_value=[]), \
                        mock.patch.object(self.mod, "_ovr_sysfs_write_deadline",
                                          side_effect=lambda p, v, timeout=10.0: writes.append(
                                              (os.path.basename(p), v))):
                    ok, detail = self.mod._ovr_bus_reset(td)
        self.assertTrue(ok)
        self.assertIn("reset_subordinate", detail)
        self.assertEqual(writes, [("reset_subordinate", "1")])


class VerifySmTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def _run(self, sm=22, cores=2816, expected=22, verdict=True, xids=()):
        fam, feats = self.mod.family_of(0x1970_00A1)
        words = {0: 0x1970_00A1, self.mod.OVR_RECONFIG_PLM: 0xFFFF_FFFF}
        if feats:
            words[feats["ss0"]] = self.mod.SS0_UNLOCK
            words[feats["ss1"]] = self.mod.SS1_UNLOCK
            words[feats["plm"]] = 0xFFFF_FFFF
        bar = FakeBar(words)
        scan = {"matrix": {"active_sms": expected}}
        with mock.patch.object(self.mod, "Bar0", return_value=bar), \
                mock.patch.object(self.mod, "read_tpc_scan", return_value=scan), \
                mock.patch.object(self.mod, "is_tu11x_boot0", return_value=False), \
                mock.patch.object(self.mod, "_ovr_probe_cuda_nvml",
                                  return_value=(sm, cores)), \
                mock.patch.object(self.mod, "_ovr_dmesg_xid_lines",
                                  return_value=list(xids) if xids is not None else None):
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                ok = self.mod._ovr_verify_sm("/dev/p", "0000:01:00.0")
        return ok, buf.getvalue()

    def test_success_prints_verdict_and_counts(self):
        ok, out = self._run()
        self.assertTrue(ok)
        self.assertIn("VERDICT: UNLOCKED", out)
        self.assertIn("CUDA MULTIPROCESSOR_COUNT = 22", out)
        self.assertIn("NVML cores = 2816", out)
        self.assertIn("Xid: 0", out)

    def test_sm_mismatch_fails(self):
        ok, out = self._run(sm=20)
        self.assertFalse(ok)

    def test_core_mismatch_fails(self):
        ok, _ = self._run(cores=2560)
        self.assertFalse(ok)

    def test_missing_probe_fails(self):
        ok, _ = self._run(sm=None, cores=None)
        self.assertFalse(ok)

    def test_xid_fails(self):
        ok, out = self._run(xids=["NVRM: Xid (PCI:0000:01:00): 109, ..."])
        self.assertFalse(ok)

    def test_probe_parses_only_sane_values(self):
        with mock.patch.object(self.mod, "_run_deadline",
                               return_value=(0, '{"sm": 22, "cores": 2816}', False)):
            self.assertEqual(self.mod._ovr_probe_cuda_nvml("0000:01:00.0"),
                             (22, 2816))
        with mock.patch.object(self.mod, "_run_deadline",
                               return_value=(0, '{"sm": "22", "cores": 2816}', False)):
            self.assertEqual(self.mod._ovr_probe_cuda_nvml("0000:01:00.0"),
                             (None, 2816))
        with mock.patch.object(self.mod, "_run_deadline",
                               return_value=(1, "garbage", False)):
            self.assertEqual(self.mod._ovr_probe_cuda_nvml("0000:01:00.0"),
                             (None, None))


class AutoFlowTests(unittest.TestCase):
    """--ovr-race on Linux = the complete transaction (Windows parity)."""

    def setUp(self):
        self.mod = load_diag_unlock()

    def _run(self, dry_run=False, plan_rc=0, race_rc=0,
             ovr_before=None, ovr_after=None, bus_ok=True, verify_ok=True,
             live=True, race_exc=None):
        services = FakeServices()
        raced = {"done": False}
        loaded = {"set": {"nvidia", "nvidia_drm"} if live else set()}
        if ovr_before is None:
            ovr_before = [0, 0, 0]
        if ovr_after is None:
            ovr_after = [1, 0, 0] if race_rc == 0 else [0, 0, 0]

        def race_side_effect(devs, cfg):
            raced["done"] = True
            if race_exc is not None:
                raise race_exc
            return race_rc

        def ovr_side_effect(devpath):
            return list(ovr_after if raced["done"] else ovr_before)

        def unload_side(snapshot):
            loaded["set"] = set()
            return True, ""

        def load_side(snapshot):
            loaded["set"] = {"nvidia", "nvidia_drm", "nvidia_modeset", "nvidia_uvm"}
            return True, set(loaded["set"])

        a = mock.Mock(dry_run=dry_run, force_diag=False)
        stack = contextlib.ExitStack()
        preview = stack.enter_context(mock.patch.object(
            self.mod, "_ovr_plan_preview", return_value=(plan_rc, None)))
        stack.enter_context(mock.patch.object(
            self.mod, "_ForceDiagServices", return_value=services))
        quiesce = stack.enter_context(mock.patch.object(self.mod, "_ovr_quiesce"))
        unload = stack.enter_context(mock.patch.object(
            self.mod, "_ovr_unload_modules", side_effect=unload_side))
        stack.enter_context(mock.patch.object(
            self.mod, "_ovr_fix_pci_cmd", return_value=0x0007))
        bus = stack.enter_context(mock.patch.object(
            self.mod, "_ovr_bus_reset", return_value=(bus_ok, "detail")))
        stack.enter_context(mock.patch.object(
            self.mod, "_ovr_post_reset_check",
            return_value=(True, 0x197000A1, 0xFFFFFFFF)))
        stack.enter_context(mock.patch.object(
            self.mod, "Bar0", return_value=FakeBar()))
        race = stack.enter_context(mock.patch.object(
            self.mod, "_run_ovr_race", side_effect=race_side_effect))
        rdovr = stack.enter_context(mock.patch.object(
            self.mod, "_ovr_read_ovr_words", side_effect=ovr_side_effect))
        load = stack.enter_context(mock.patch.object(
            self.mod, "_ovr_load_modules", side_effect=load_side))
        verify = stack.enter_context(mock.patch.object(
            self.mod, "_ovr_verify_sm", return_value=verify_ok))
        stack.enter_context(mock.patch.object(self.mod, "_ovr_write_power_control"))
        stack.enter_context(mock.patch.object(
            self.mod, "_ovr_loaded_module_set",
            side_effect=lambda: set(loaded["set"])))
        stack.enter_context(mock.patch.object(
            self.mod, "_bound_driver_name", return_value="nvidia" if live else None))
        stack.enter_context(mock.patch.object(
            self.mod, "_systemctl_found", return_value=True))
        stack.enter_context(mock.patch.object(
            self.mod, "_ovr_state_read", return_value=None))
        stack.enter_context(mock.patch.object(self.mod, "_ovr_state_write"))
        stack.enter_context(mock.patch.object(self.mod, "_ovr_state_clear"))
        stack.enter_context(mock.patch.object(
            self.mod, "_ovr_acquire_lock",
            return_value=os.open(os.devnull, os.O_RDONLY)))
        buf = io.StringIO()
        with stack, contextlib.redirect_stdout(buf), contextlib.redirect_stderr(buf):
            try:
                rc = self.mod._run_ovr_race_linux(
                    [("0000:01:00.0", "/dev/p")],
                    {"gpc": [], "all_rec": False, "mask": None}, a)
            except SystemExit as e:
                rc = e.code if isinstance(e.code, int) else 1
        return rc, buf.getvalue(), services, {
            "preview": preview, "quiesce": quiesce, "unload": unload,
            "bus": bus, "race": race, "load": load, "verify": verify,
            "rdovr": rdovr}

    def test_invalid_plan_refused_before_any_mutation(self):
        rc, out, services, m = self._run(plan_rc=1)
        self.assertEqual(rc, 1)
        self.assertEqual(m["quiesce"].call_count, 0)
        self.assertEqual(m["unload"].call_count, 0)
        self.assertEqual(services.quiesced, 0)

    def test_dry_run_does_not_mutate(self):
        rc, out, services, m = self._run(dry_run=True)
        self.assertEqual(rc, 0)
        self.assertIn("dry-run: would", out)
        self.assertEqual(m["quiesce"].call_count, 0)
        self.assertEqual(services.quiesced, 0)
        self.assertEqual(m["race"].call_count, 0)
        self.assertEqual(m["load"].call_count, 0)

    def test_success_path_takes_down_loads_verifies_and_restores(self):
        rc, out, services, m = self._run()
        self.assertEqual(rc, 0)
        for key in ("quiesce", "unload", "bus", "race", "verify"):
            self.assertGreaterEqual(m[key].call_count, 1, key)
        self.assertGreaterEqual(m["load"].call_count, 1)
        self.assertEqual(services.restored, 1)
        self.assertIn("verify-sm: 0000:01:00.0: OK", out)

    def test_not_live_skips_take_down_but_still_resets(self):
        rc, out, services, m = self._run(live=False)
        self.assertEqual(rc, 0)
        self.assertEqual(m["quiesce"].call_count, 0)
        self.assertEqual(m["unload"].call_count, 0)
        self.assertEqual(m["bus"].call_count, 1)   # SBR is not skipped
        self.assertEqual(m["race"].call_count, 1)
        self.assertIn("proceeding with the cards", out)

    def test_sigterm_during_race_restores_services(self):
        rc, out, services, m = self._run(race_exc=SystemExit(143),
                                         ovr_before=[0, 0, 0], ovr_after=[0, 0, 0])
        self.assertEqual(rc, 143)
        self.assertEqual(services.restored, 1)
        self.assertGreaterEqual(m["load"].call_count, 1)

    def test_stale_ovr_blocks_module_reload_and_service_restore(self):
        rc, out, services, m = self._run(race_rc=1, ovr_before=[0, 0, 0],
                                         ovr_after=[1, 0, 0])
        self.assertEqual(rc, 1)
        self.assertEqual(services.restored, 0)
        self.assertEqual(m["load"].call_count, 0)
        self.assertIn("OVR is (or may be) still set", out)

    def test_zero_ovr_after_failed_race_restores(self):
        rc, out, services, m = self._run(race_rc=1, ovr_before=[0, 0, 0],
                                         ovr_after=[0, 0, 0])
        self.assertEqual(rc, 1)
        self.assertEqual(services.restored, 1)
        self.assertGreaterEqual(m["load"].call_count, 1)

    def test_bus_reset_failure_restores(self):
        rc, out, services, m = self._run(bus_ok=False, ovr_before=[0, 0, 0],
                                         ovr_after=[0, 0, 0])
        self.assertEqual(rc, 1)
        self.assertEqual(services.restored, 1)
        self.assertGreaterEqual(m["load"].call_count, 1)
        self.assertIn("bus-reset: 0000:01:00.0: FAILED", out)

    def test_verify_failure_fails_run(self):
        rc, out, services, m = self._run(verify_ok=False)
        self.assertEqual(rc, 1)
        self.assertIn("verify-sm: 0000:01:00.0: FAILED", out)
        self.assertEqual(services.restored, 1)

    def test_probe_ok_without_armed_ovr_is_not_a_success(self):
        rc, out, services, m = self._run(race_rc=0, ovr_before=[0, 0, 0],
                                         ovr_after=[0, 0, 0])
        self.assertEqual(rc, 1)
        self.assertIn("probe-only/partial result", out)
        self.assertEqual(services.restored, 1)


class AllCardsTests(unittest.TestCase):
    """--all-cards: read-only preflight for all, then one shared window."""

    DEVS = [("0000:01:00.0", "/dev/p1"), ("0000:02:00.0", "/dev/p2")]

    def setUp(self):
        self.mod = load_diag_unlock()

    def _run(self, dry_run=False, fail_plan_card=None, live=True, race_rc=0,
             verify_ok=True, all_cards=True):
        services = FakeServices()
        state = {"raced": False}
        loaded = {"set": {"nvidia"} if live else set()}

        def preview(dev, cfg):
            if fail_plan_card is not None and dev[0][0] == fail_plan_card:
                return 1, None
            return 0, None

        def race_multi(devs, cfg):
            state["raced"] = True
            return race_rc

        def ovr_words(dp):
            if not state["raced"]:
                return [0, 0, 0]
            return [1, 0, 0] if race_rc == 0 else [0, 0, 0]

        def unload(snapshot):
            loaded["set"] = set()
            return True, ""

        def load(snapshot):
            loaded["set"] = {"nvidia"}
            return True, set(loaded["set"])

        a = mock.Mock(dry_run=dry_run, force_diag=False, all_cards=all_cards)
        stack = contextlib.ExitStack()
        preview_m = stack.enter_context(mock.patch.object(
            self.mod, "_ovr_plan_preview", side_effect=preview))
        stack.enter_context(mock.patch.object(
            self.mod, "_ForceDiagServices", return_value=services))
        quiesce = stack.enter_context(mock.patch.object(self.mod, "_ovr_quiesce"))
        quiesce_multi = stack.enter_context(mock.patch.object(
            self.mod, "_ovr_quiesce_multi"))
        unload_m = stack.enter_context(mock.patch.object(
            self.mod, "_ovr_unload_modules", side_effect=unload))
        bus = stack.enter_context(mock.patch.object(
            self.mod, "_ovr_bus_reset", return_value=(True, "ok")))
        stack.enter_context(mock.patch.object(
            self.mod, "_ovr_post_reset_check",
            return_value=(True, 0x197000A1, 0xFFFFFFFF)))
        stack.enter_context(mock.patch.object(
            self.mod, "_ovr_fix_pci_cmd", return_value=0x0007))
        race_multi_m = stack.enter_context(mock.patch.object(
            self.mod, "_run_ovr_race_multi", side_effect=race_multi))
        race_single = stack.enter_context(mock.patch.object(
            self.mod, "_run_ovr_race", return_value=0))
        stack.enter_context(mock.patch.object(
            self.mod, "_ovr_read_ovr_words", side_effect=ovr_words))
        load_m = stack.enter_context(mock.patch.object(
            self.mod, "_ovr_load_modules", side_effect=load))
        verify = stack.enter_context(mock.patch.object(
            self.mod, "_ovr_verify_sm", return_value=verify_ok))
        stack.enter_context(mock.patch.object(self.mod, "_ovr_write_power_control"))
        stack.enter_context(mock.patch.object(
            self.mod, "_ovr_loaded_module_set",
            side_effect=lambda: set(loaded["set"])))
        stack.enter_context(mock.patch.object(
            self.mod, "_bound_driver_name",
            return_value="nvidia" if live else None))
        stack.enter_context(mock.patch.object(
            self.mod, "_systemctl_found", return_value=True))
        stack.enter_context(mock.patch.object(
            self.mod, "_ovr_state_read", return_value=None))
        stack.enter_context(mock.patch.object(self.mod, "_ovr_state_write"))
        stack.enter_context(mock.patch.object(self.mod, "_ovr_state_clear"))
        stack.enter_context(mock.patch.object(
            self.mod, "_ovr_acquire_lock",
            return_value=os.open(os.devnull, os.O_RDONLY)))
        buf = io.StringIO()
        with stack, contextlib.redirect_stdout(buf), contextlib.redirect_stderr(buf):
            rc = self.mod._run_ovr_race_linux(
                list(self.DEVS),
                {"gpc": [], "all_rec": False, "mask": None}, a)
        return rc, buf.getvalue(), {
            "preview": preview_m, "quiesce": quiesce, "quiesce_multi": quiesce_multi,
            "unload": unload_m, "bus": bus, "race_multi": race_multi_m,
            "race_single": race_single, "load": load_m, "verify": verify}

    def test_two_cards_batch_success(self):
        rc, out, m = self._run()
        self.assertEqual(rc, 0)
        self.assertEqual(m["preview"].call_count, 4)  # before + after unload, per card
        self.assertEqual(m["quiesce_multi"].call_count, 1)
        self.assertEqual(m["quiesce"].call_count, 0)
        self.assertEqual(m["bus"].call_count, 2)
        self.assertEqual(m["race_multi"].call_count, 1)
        self.assertEqual(m["race_single"].call_count, 0)
        self.assertEqual(m["verify"].call_count, 2)
        self.assertIn("--all-cards", out)

    def test_one_invalid_plan_refuses_whole_batch_before_mutation(self):
        rc, out, m = self._run(fail_plan_card="0000:02:00.0")
        self.assertEqual(rc, 1)
        self.assertEqual(m["quiesce_multi"].call_count, 0)
        self.assertEqual(m["unload"].call_count, 0)
        self.assertEqual(m["race_multi"].call_count, 0)

    def test_multi_gpu_without_all_cards_is_refused(self):
        rc, out, m = self._run(all_cards=False)
        self.assertEqual(rc, 2)
        self.assertEqual(m["race_multi"].call_count, 0)
        self.assertIn("exactly one card", out)

    def test_all_cards_dry_run_no_mutation(self):
        rc, out, m = self._run(dry_run=True)
        self.assertEqual(rc, 0)
        self.assertEqual(m["quiesce_multi"].call_count, 0)
        self.assertEqual(m["race_multi"].call_count, 0)
        self.assertIn("dry-run: would", out)

    def test_batch_verify_failure_fails_run(self):
        rc, out, m = self._run(verify_ok=False)
        self.assertEqual(rc, 1)
        self.assertIn("verify-sm: 0000:01:00.0: FAILED", out)

    def test_batch_not_live_skips_take_down_but_still_resets(self):
        rc, out, m = self._run(live=False)
        self.assertEqual(rc, 0)
        self.assertEqual(m["quiesce_multi"].call_count, 0)
        self.assertEqual(m["bus"].call_count, 2)   # SBR per card, not skipped
        self.assertEqual(m["race_multi"].call_count, 1)


class UnmanagedRuntimeTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_diag_unlock()

    def test_quiesce_refuses_unmanaged_gpu_container(self):
        svc = FakeServices()
        with mock.patch.object(self.mod, "_ovr_unmanaged_gpu_containers",
                               return_value=["podman:abcdef"]):
            with self.assertRaises(RuntimeError) as cm:
                self.mod._ovr_quiesce("/dev/p", svc)
        self.assertIn("unmanaged container runtime", str(cm.exception))
        self.assertEqual(svc.quiesced, 0)


if __name__ == "__main__":
    unittest.main()
