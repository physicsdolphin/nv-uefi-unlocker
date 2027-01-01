# SPDX-License-Identifier: GPL-2.0-only
"""Offline tests for diag-unlock.py timed OVR race planning (issue #237,
Ada AD10x): RECONF/OVR/STATUS plan math, GPC auto-selection, timing
resolution and read-back verification."""

import importlib.util
import os
from pathlib import Path
import tempfile
import unittest


TOOL_PATH = Path(__file__).resolve().parents[1] / "diag-unlock.py"


def load_diag_unlock():
    spec = importlib.util.spec_from_file_location("diag_unlock_ovr", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class FakeBar:
    def __init__(self, regs):
        self.regs = regs

    def rd(self, off):
        return self.regs.get(off, 0)

    def wr(self, off, val):
        self.regs[off] = val


def ad103_regs():
    boot0 = 0x1930_00A1  # AD103 (4080)
    regs = {0: boot0}
    # #237 AD103 post-compute table: GPC0 DISABLE cut, GPC1 RECONF cut,
    # GPC3 4-TPC high-bit sentinel 0x30; GPC6 RECONF is mapped at 0x820B94
    # (not the old contiguous 0x8207A0 slot) and holds an out-of-width
    # sentinel here for the rejection test.
    regs[0x0082_0760] = 0x1          # OPT_DISABLE GPC0
    regs[0x0082_0C38] = 0x1          # STATUS GPC0
    regs[0x0082_078C] = 0x1          # RECONF GPC1
    regs[0x0082_0C3C] = 0x1          # STATUS GPC1
    regs[0x0082_0C44] = 0x30         # STATUS GPC3 sentinel
    regs[0x0082_0B94] = 0x0001_0301  # GPC6 mapped RECONF (out-of-width sentinel)
    regs[0x0082_00D8] = 0xFFFF_FFFF  # RECONFIG_PLM open
    return boot0, regs


class OvrRaceTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def test_ad103_plan_selects_gpc1_and_matches_status_formula(self):
        mod = self.mod
        _, regs = ad103_regs()
        bar = FakeBar(regs)
        rows = [mod.read_gpc_ovr_regs(bar, g) for g in range(mod.OVR_GPC_MAX)]
        plan = mod.select_ovr_plan(rows)
        self.assertEqual(plan["gpc"], 1)
        self.assertEqual(plan["mask"], 0x1)
        self.assertEqual(plan["ovr_orig"], 0)
        self.assertEqual(plan["drop_ovr"], 0)
        self.assertEqual(plan["target_ovr"], 1)
        self.assertEqual(plan["status_orig"], 0x1)
        self.assertEqual(plan["status_drop"], 0x1)
        self.assertEqual(plan["status_target"], 0x0)
        self.assertEqual(mod.select_ovr_plan(rows, requested=1, mask_override=1), plan)

    def test_plan_rejects_bad_masks_non_reconf_and_multiple_candidates(self):
        mod = self.mod
        _, regs = ad103_regs()
        bar = FakeBar(regs)
        rows = [mod.read_gpc_ovr_regs(bar, g) for g in range(mod.OVR_GPC_MAX)]
        with self.assertRaises(ValueError):
            mod.select_ovr_plan(rows, requested=1, mask_override=0x2)
        with self.assertRaises(ValueError):
            mod.select_ovr_plan(rows, requested=1, mask_override=0)
        with self.assertRaises(ValueError):
            mod.select_ovr_plan(rows, requested=0)
        with self.assertRaises(ValueError):
            mod.select_ovr_plan(rows, requested=6)
        # Make GPC2 a second RECONF cut: default now selects both GPCs.
        regs[0x0082_0B94] = 0  # clear GPC6 out-of-width noise first
        regs[0x0082_0788 + 8] = 0x1
        regs[0x0082_0C38 + 8] = 0x1
        bar2 = FakeBar(regs)
        rows2 = [mod.read_gpc_ovr_regs(bar2, g) for g in range(mod.OVR_GPC_MAX)]
        plans = mod.select_ovr_plans(rows2)
        self.assertEqual([p["gpc"] for p in plans], [1, 2])

    def test_multi_plan_selection_all_rec_and_overlap_rejection(self):
        mod = self.mod
        _, regs = ad103_regs()
        # Add a second plain RECONF cut on GPC2 (AD102/AD104 shape).
        regs[0x0082_0788 + 8] = 1
        regs[0x0082_0C38 + 8] = 1
        bar = FakeBar(regs)
        rows = [mod.read_gpc_ovr_regs(bar, g) for g in range(mod.OVR_GPC_MAX)]
        plans = mod.select_ovr_plans(rows, all_rec=True)
        self.assertEqual([p["gpc"] for p in plans], [1, 2])
        self.assertEqual([p["target_ovr"] for p in plans], [1, 1])
        default_plans = mod.select_ovr_plans(rows)
        self.assertEqual([p["gpc"] for p in default_plans], [1, 2])
        explicit = mod.select_ovr_plans(rows, requested=[2, 1])
        self.assertEqual([p["gpc"] for p in explicit], [1, 2])
        with self.assertRaises(ValueError):
            mod.select_ovr_plans(rows, requested=[1, 1])
        with self.assertRaises(ValueError):
            mod.select_ovr_plans(rows, requested=[1], all_rec=True)
        with self.assertRaises(ValueError):
            mod.select_ovr_plans(rows, requested=[0])
        # A RECONF bit held off by OPT_DISABLE cannot be enabled by OVR.
        regs[0x0082_0760 + 8] = 1
        rows2 = [mod.read_gpc_ovr_regs(FakeBar(regs), g)
                 for g in range(mod.OVR_GPC_MAX)]
        only_gpc1 = mod.select_ovr_plans(rows2, all_rec=True)
        self.assertEqual([p["gpc"] for p in only_gpc1], [1])
        with self.assertRaises(ValueError) as cm:
            mod.select_ovr_plans(rows2, requested=[2])
        self.assertIn("overlaps", str(cm.exception))

    def test_multi_plan_phase_writes_and_restore(self):
        mod = self.mod
        boot0 = 0x1930_00A1
        plans = [
            mod.build_ovr_plan({
                "gpc": 1, "reconf": 1, "ctrl": 0, "ovr": 0, "status": 1, "opt": 0,
                "defective": 0, "disable_cp": 0, "def_cp_known": True,
                "gpc_disabled": False, "gpc_disable_known": True}),
            mod.build_ovr_plan({
                "gpc": 2, "reconf": 2, "ctrl": 0, "ovr": 0, "status": 2, "opt": 0,
                "defective": 0, "disable_cp": 0, "def_cp_known": True,
                "gpc_disabled": False, "gpc_disable_known": True}),
        ]
        ovr1 = mod.OVR_GPC_BASE + 4
        ovr2 = mod.OVR_GPC_BASE + 8
        st1 = mod.OVR_STATUS_BASE + 4
        st2 = mod.OVR_STATUS_BASE + 8
        regs = {0: boot0, ovr1: 0, st1: 1, ovr2: 0, st2: 2}
        bar = FakeBar(regs)
        orig_wr = bar.wr

        def wr(off, val):
            orig_wr(off, val)
            if off == ovr1:
                regs[st1] = 0 if (val & 1) else 1
            elif off == ovr2:
                regs[st2] = 0 if (val & 2) else 2

        bar.wr = wr
        res = mod._ovr_write_plans_phase(bar, boot0, plans, "target")
        self.assertEqual(res, [(1, 0), (2, 0)])
        self.assertEqual((regs[ovr1], regs[ovr2]), (1, 2))
        res = mod._ovr_write_plans_phase(bar, boot0, plans, "drop")
        self.assertEqual(res, [(0, 1), (0, 2)])
        self.assertEqual((regs[ovr1], regs[ovr2]), (0, 0))
        msg = mod._restore_original_ovrs(bar, boot0, plans)
        self.assertIn("GPC1 OVR restored", msg)
        self.assertIn("GPC2 OVR restored", msg)
        self.assertEqual((regs[ovr1], regs[ovr2]), (0, 0))

    def test_multi_plan_partial_failure_reports_gpc_and_restores_all(self):
        mod = self.mod
        boot0 = 0x1930_00A1
        plans = [
            mod.build_ovr_plan({
                "gpc": 1, "reconf": 1, "ctrl": 0, "ovr": 0, "status": 1, "opt": 0,
                "defective": 0, "disable_cp": 0, "def_cp_known": True,
                "gpc_disabled": False, "gpc_disable_known": True}),
            mod.build_ovr_plan({
                "gpc": 2, "reconf": 1, "ctrl": 0, "ovr": 0, "status": 1, "opt": 0,
                "defective": 0, "disable_cp": 0, "def_cp_known": True,
                "gpc_disabled": False, "gpc_disable_known": True}),
        ]
        ovr1 = mod.OVR_GPC_BASE + 4
        ovr2 = mod.OVR_GPC_BASE + 8
        st1 = mod.OVR_STATUS_BASE + 4
        st2 = mod.OVR_STATUS_BASE + 8
        regs = {0: boot0, ovr1: 0, st1: 1, ovr2: 0, st2: 1}
        bar = FakeBar(regs)
        orig_wr = bar.wr

        def wr(off, val):
            if off == ovr2:
                return  # simulate a partial PLM filter on GPC2
            orig_wr(off, val)
            if off == ovr1:
                regs[st1] = 0 if (val & 1) else 1

        bar.wr = wr
        with self.assertRaises(RuntimeError) as cm:
            mod._ovr_write_plans_phase(bar, boot0, plans, "target")
        self.assertIn("GPC2", str(cm.exception))
        self.assertIn("MISMATCH", str(cm.exception))
        self.assertEqual(regs[ovr1], 1)  # GPC1 had already been written
        msg = mod._restore_original_ovrs(bar, boot0, plans)
        self.assertIn("GPC1 OVR restored", msg)
        self.assertIn("GPC2 OVR restored", msg)
        self.assertEqual((regs[ovr1], regs[st1], regs[ovr2]), (0, 1, 0))

    def test_default_all_rec_excludes_def_cp_and_whole_gpc_disabled(self):
        mod = self.mod
        _, regs = ad103_regs()
        # GPC2 RECONF bits 0+1; bit0 protected by DEF -> default targets bit1 only.
        regs[0x0082_0788 + 8] = 0x3
        regs[0x0082_0C38 + 8] = 0x3
        regs[mod.AMPADA_TPC_DEFECTIVE[2]] = 0x1
        rows = [mod.read_gpc_ovr_regs(FakeBar(regs), g)
                for g in range(mod.OVR_GPC_MAX)]
        plans = mod.select_ovr_plans(rows)
        self.assertEqual([(p["gpc"], p["mask"]) for p in plans],
                         [(1, 0x1), (2, 0x2)])
        self.assertEqual(plans[1]["status_orig"], 0x3)
        self.assertEqual(plans[1]["status_drop"], 0x3)
        self.assertEqual(plans[1]["status_target"], 0x1)
        with self.assertRaises(ValueError):
            mod.build_ovr_plan(rows[2], mask_override=0x1)

        # Protected bit1 too -> no plain RECONF bits; auto skips GPC2.
        regs[mod.AMPADA_TPC_DISABLE_CP[2]] = 0x2
        rows = [mod.read_gpc_ovr_regs(FakeBar(regs), g)
                for g in range(mod.OVR_GPC_MAX)]
        self.assertEqual([p["gpc"] for p in mod.select_ovr_plans(rows)], [1])
        with self.assertRaises(ValueError) as cm:
            mod.build_ovr_plan(rows[2])
        self.assertIn("no plain RECONF bits", str(cm.exception))
        regs[mod.AMPADA_TPC_DEFECTIVE[2]] = 0
        regs[mod.AMPADA_TPC_DISABLE_CP[2]] = 0

        # Whole-GPC disabled row: excluded from default, refused explicitly.
        regs[mod.OVR_STATUS_OPT_GPC] = 1 << 2
        rows = [mod.read_gpc_ovr_regs(FakeBar(regs), g)
                for g in range(mod.OVR_GPC_MAX)]
        self.assertEqual([p["gpc"] for p in mod.select_ovr_plans(rows)], [1])
        with self.assertRaises(ValueError) as cm:
            mod.build_ovr_plan(rows[2])
        self.assertIn("whole-GPC disabled", str(cm.exception))
        regs[mod.OVR_STATUS_OPT_GPC] = 0

        # High GPC (GPC8) now has a located DEF/CP map and relocated RECONF.
        regs[mod.ADA_TPC_RECONFIG[8]] = 1
        regs[mod.OVR_STATUS_BASE + 4 * 8] = 1
        rows = [mod.read_gpc_ovr_regs(FakeBar(regs), g)
                for g in range(mod.OVR_GPC_MAX)]
        self.assertTrue(rows[8]["def_cp_known"])
        self.assertEqual(rows[8]["reconf"], 1)
        self.assertIn(8, [p["gpc"] for p in mod.select_ovr_plans(rows)])
        regs[mod.ADA_TPC_DEFECTIVE[8]] = 1
        rows = [mod.read_gpc_ovr_regs(FakeBar(regs), g)
                for g in range(mod.OVR_GPC_MAX)]
        self.assertNotIn(8, [p["gpc"] for p in mod.select_ovr_plans(rows)])
        regs[mod.ADA_TPC_DEFECTIVE[8]] = 0
        regs[mod.ADA_TPC_RECONFIG[8]] = 0
        regs[mod.OVR_STATUS_BASE + 4 * 8] = 0

        # Unreadable whole-GPC state and badf DEF are refused/skipped.
        regs[0x0082_0788 + 8] = 0x1
        regs[0x0082_0C38 + 8] = 0x1
        regs[mod.OVR_STATUS_OPT_GPC] = 0xFFFFFFFF
        rows_bad = [mod.read_gpc_ovr_regs(FakeBar(regs), g)
                    for g in range(mod.OVR_GPC_MAX)]
        with self.assertRaises(ValueError):
            mod.select_ovr_plans(rows_bad)
        self.assertEqual(rows[2]["gpc_disable_known"], True)
        regs[mod.OVR_STATUS_OPT_GPC] = 0
        regs[mod.AMPADA_TPC_DEFECTIVE[2]] = 0xBADF5040
        rows_bad = [mod.read_gpc_ovr_regs(FakeBar(regs), g)
                    for g in range(mod.OVR_GPC_MAX)]
        self.assertEqual([p["gpc"] for p in mod.select_ovr_plans(rows_bad)], [1])

    def test_high_gpc_relocated_addresses_and_selection(self):
        mod = self.mod
        regs = {0: 0x1920_00A1, mod.OVR_STATUS_OPT_GPC: 0,
                mod.OVR_RECONFIG_PLM: 0xFFFF_FFFF}
        # GPC8 RECONF/STATUS at the relocated addresses.
        regs[mod.ADA_TPC_RECONFIG[8]] = 1
        regs[mod.OVR_STATUS_BASE + 4 * 8] = 1
        # GPC10 OPT_DISABLE relocated, while 0x820788 is GPC0 RECONF.
        regs[mod.ADA_TPC_DISABLE[10]] = 0x3F
        regs[0x0082_0788] = 1
        rows = [mod.read_gpc_ovr_regs(FakeBar(regs), g)
                for g in range(mod.OVR_GPC_MAX)]
        self.assertEqual(rows[8]["reconf"], 1)
        self.assertTrue(rows[8]["def_cp_known"])
        self.assertEqual(rows[10]["opt"], 0x3F)
        self.assertEqual(rows[11]["opt"], 0)
        plans = mod.select_ovr_plans(rows)
        self.assertEqual([p["gpc"] for p in plans], [8])
        self.assertEqual(plans[0]["mask"], 1)

        # Relocated GPC8 DEF/CP protects the bit.
        regs[mod.ADA_TPC_DEFECTIVE[8]] = 1
        rows = [mod.read_gpc_ovr_regs(FakeBar(regs), g)
                for g in range(mod.OVR_GPC_MAX)]
        with self.assertRaises(ValueError) as cm:
            mod.build_ovr_plan(rows[8])
        self.assertIn("no plain RECONF bits", str(cm.exception))
        with self.assertRaises(ValueError):
            mod.select_ovr_plans(rows)

        # GPC11 relocated OPT_DISABLE is read from 0x820BA4.
        regs[mod.ADA_TPC_DEFECTIVE[8]] = 0
        regs[mod.ADA_TPC_DISABLE[11]] = 0x02
        rows = [mod.read_gpc_ovr_regs(FakeBar(regs), g)
                for g in range(mod.OVR_GPC_MAX)]
        self.assertEqual(rows[11]["opt"], 0x02)

    def test_gpc_sentinel_high_bits_are_ignored_outside_mask(self):
        mod = self.mod
        _, regs = ad103_regs()
        bar = FakeBar(regs)
        r = mod.read_gpc_ovr_regs(bar, 1)
        r["status"] = 0x31  # high sentinel + TPC0 disabled
        plan = mod.build_ovr_plan(r)
        self.assertEqual(plan["status_orig"], 0x31)
        self.assertEqual(plan["status_target"], 0x0)
        r["status"] = 0x0  # RECONF bit missing from stock STATUS -> refuse
        with self.assertRaises(ValueError):
            mod.build_ovr_plan(r)

    def test_ga10x_ovr_probe_plan_and_family_gate(self):
        mod = self.mod
        self.assertEqual(mod.ovr_family_kind(0x1930_00A1), "ada")
        self.assertEqual(mod.ovr_family_kind(0xB720_00A1), "ga10x")
        self.assertEqual(mod.ovr_family_kind(0xB760_00A1), "ga10x")
        self.assertIsNone(mod.ovr_family_kind(0x1700_00A1))  # GA100
        self.assertIsNone(mod.ovr_family_kind(0x1660_00A1))  # TU106
        r = {
            "gpc": 0, "reconf": 0, "ctrl": 0, "ovr": 0, "status": 1, "opt": 1,
            "defective": 0, "disable_cp": 0, "def_cp_known": True,
            "gpc_disabled": False, "gpc_disable_known": True,
        }
        plan = mod.build_ga10x_ovr_probe_plan(r, 1)
        self.assertTrue(plan["experimental_opt"])
        self.assertEqual(
            (plan["mask"], plan["ovr_orig"], plan["drop_ovr"],
             plan["target_ovr"]), (1, 0, 0, 1))
        self.assertEqual(
            (plan["status_orig"], plan["status_drop"], plan["status_target"]),
            (1, 1, 1))
        self.assertFalse(mod.build_ovr_plan({
            "gpc": 1, "reconf": 1, "ctrl": 0, "ovr": 0, "status": 1, "opt": 0,
            "defective": 0, "disable_cp": 0, "def_cp_known": True,
            "gpc_disabled": False, "gpc_disable_known": True})["experimental_opt"])
        for bad_mask in (None, 0, 2, 0x40):
            with self.assertRaises(ValueError):
                mod.build_ga10x_ovr_probe_plan(r, bad_mask)
        for key, bad in (("ctrl", 1), ("defective", 1), ("disable_cp", 1),
                         ("status", 0), ("gpc_disabled", True),
                         ("def_cp_known", False)):
            bad_r = dict(r)
            bad_r[key] = bad
            with self.assertRaises(ValueError):
                mod.build_ga10x_ovr_probe_plan(bad_r, 1)
        rows = []
        for g in range(mod.OVR_GPC_MAX):
            row = dict(r)
            row["gpc"] = g
            if g != 0:
                row["opt"] = 0
                row["status"] = 0
            rows.append(row)
        plans = mod.select_ga10x_ovr_probe_plans(rows, [0], False, 1)
        self.assertEqual(len(plans), 1)
        self.assertTrue(plans[0]["experimental_opt"])
        with self.assertRaises(ValueError):
            mod.select_ga10x_ovr_probe_plans(rows, [], False, 1)
        with self.assertRaises(ValueError):
            mod.select_ga10x_ovr_probe_plans(rows, [0], True, 1)
        with self.assertRaises(ValueError):
            mod.select_ga10x_ovr_probe_plans(rows, [0], False, None)
        with self.assertRaises(ValueError):
            mod.select_ga10x_ovr_probe_plans(rows, [0, 0], False, 1)

    def test_timing_resolution_blind_and_sync(self):
        mod = self.mod
        self.assertEqual(
            mod.resolve_ovr_race_timing(True, None, None, None),
            {"mode": "sync", "drop_after_tgsp_ms": 335, "restore_after_lock_ms": 1})
        self.assertEqual(
            mod.resolve_ovr_race_timing(True, 300, 2, None),
            {"mode": "sync", "drop_after_tgsp_ms": 300, "restore_after_lock_ms": 2})
        self.assertEqual(
            mod.resolve_ovr_race_timing(False, 1000, 1020, None),
            {"mode": "blind", "drop_ms": 1000, "restore_ms": 1020})
        self.assertEqual(
            mod.resolve_ovr_race_timing(False, 1000, None, 20),
            {"mode": "blind", "drop_ms": 1000, "restore_ms": 1020})
        for args in (
            (True, None, None, 5),
            (False, None, 20, None),
            (False, 20, 20, None),
            (False, 20, None, 0),
            (False, 20, 30, 10),
        ):
            with self.assertRaises(ValueError):
                mod.resolve_ovr_race_timing(*args)

    def test_write_verification_and_restore_use_readback(self):
        mod = self.mod
        boot0 = 0x1930_00A1
        ovr_addr = mod.OVR_GPC_BASE + 4
        status_addr = mod.OVR_STATUS_BASE + 4
        bar = FakeBar({0: boot0, ovr_addr: 0, status_addr: 0x31})
        orig_wr = bar.wr

        def wr(off, val):
            orig_wr(off, val)
            if off == ovr_addr:
                bar.regs[status_addr] = 0x30 if (val & 1) else 0x31

        bar.wr = wr
        rb, st = mod._ovr_write_verified(
            bar, boot0, ovr_addr, status_addr, 0x1, 0x1, 0x0)
        self.assertEqual((rb, st), (1, 0x30))
        with self.assertRaises(RuntimeError) as cm:
            mod._ovr_write_verified(bar, boot0, ovr_addr, status_addr, 0x1, 0x0, 0x0)
        self.assertIn("STATUS after", str(cm.exception))
        bar.regs[0] = 0xFFFF_FFFF
        with self.assertRaises(RuntimeError) as cm:
            mod._ovr_write_verified(bar, boot0, ovr_addr, status_addr, 0x1, 0x1, 0x0)
        self.assertIn("unmapped", str(cm.exception))
        bar.regs[0] = boot0
        msg = mod._restore_original_ovr(bar, boot0, ovr_addr, 0)
        self.assertIn("restored", msg)
        self.assertEqual(bar.rd(ovr_addr), 0)

    def test_linux_ovr_preflight_guards_modules_driver_and_module_blacklist(self):
        mod = self.mod
        self.assertEqual(
            mod._ovr_linux_preflight_problems(
                ["amdgpu", "kvm"], None, [], bdf="0000:01:00.0"),
            ([], [], []))
        problems, loaded_nv, blocked_nv = mod._ovr_linux_preflight_problems(
            ["nvidia_uvm", "nvidia", "amdgpu", "nvidia_modeset", "nvidia-drm"],
            "pci-stub",
            ["nvidia_drm", "nvidia", "amdgpu"],
            bdf="0000:01:00.0")
        self.assertEqual(
            loaded_nv, ["nvidia", "nvidia-drm", "nvidia_modeset", "nvidia_uvm"])
        self.assertEqual(blocked_nv, ["nvidia", "nvidia_drm"])
        self.assertEqual(len(problems), 3)
        self.assertIn("already loaded", problems[0])
        self.assertIn("kmod 34.4", problems[0])
        self.assertIn("pci-stub", problems[1])
        self.assertIn("0000:01:00.0", problems[1])
        self.assertIn("/sys/bus/pci/drivers/pci-stub/unbind", problems[1])
        self.assertIn("module_blacklist", problems[2])
        self.assertIn("EPERM", problems[2])

        self.assertEqual(
            mod._ovr_proc_module_names(
                "nvidia-drm 123 0 - Live 0x0\namdgpu 456 1 - Live 0x0\n"),
            ["nvidia-drm", "amdgpu"])
        self.assertEqual(
            mod._ovr_cmdline_module_blacklist(
                "BOOT_IMAGE=/vmlinuz module_blacklist=nvidia,nvidia_drm quiet"),
            ["nvidia", "nvidia_drm"])
        self.assertEqual(
            mod._ovr_cmdline_module_blacklist(
                "modprobe.blacklist=nvidia module_blacklist=amdgpu"),
            ["amdgpu"])

    def test_sync_desc_single_and_pair(self):
        mod = self.mod
        single = mod._OvrTimeline(
            0.0, mod.OVR_WPR_ALLOW_WRITE, 0x0800_0880, None, 0)
        self.assertEqual(single.sync_desc(), "sync(0x1fa818)=0x08000880")
        pair = mod._OvrTimeline(
            0.0, mod.OVR_WPR_ALLOW_READ, 0x0800_0880,
            (mod.OVR_WPR_ALLOW_WRITE, 0x0800_0880), 0)
        self.assertEqual(
            pair.sync_desc(),
            "READ(0x1fa814)=0x08000880 WRITE(0x1fa818)=0x08000880")

    def test_select_matches_device_id_substring_and_vendor_device(self):
        mod = self.mod
        match = mod.select_matches_device_id
        self.assertTrue(match("2704", "0x2704"))
        self.assertTrue(match("10de:2704", "0x2704"))
        self.assertTrue(match("10DE:2704", "0x2704"))
        self.assertFalse(match("2705", "0x2704"))
        self.assertFalse(match("10de:2705", "0x2704"))
        self.assertFalse(match("", "0x2704"))
        self.assertFalse(match("10de:", "0x2704"))
        self.assertFalse(match("10de:27040", "0x2704"))

    def test_wpr_markers_match_ada_and_windows_turing_observations(self):
        mod = self.mod
        target = 0x0800_0800
        mask = 0x80
        # Ada Linux #237: 0x08000e00 transient must NOT match T_gsp.
        self.assertFalse(mod._ovr_tgsp_seen(0x0800_0000, target))
        self.assertFalse(mod._ovr_tgsp_seen(0x0800_0E00, target))
        self.assertTrue(mod._ovr_tgsp_seen(0x0800_0800, target))
        self.assertFalse(mod._ovr_tgsp_seen(0x0800_0880, target))
        self.assertFalse(mod._ovr_lock_seen(0x0800_0800, target, mask))
        self.assertTrue(mod._ovr_lock_seen(0x0800_0880, target, mask))
        # Windows Turing legacy local watch: READ 0x08000f00 -> 0x08000f80,
        # WRITE 0x08000800 -> 0x08000880.
        self.assertFalse(mod._ovr_tgsp_seen(0x0800_0080, target))
        self.assertTrue(mod._ovr_tgsp_seen(0x0800_0F00, target))
        self.assertFalse(mod._ovr_lock_seen(0x0800_0080, target, mask))
        self.assertFalse(mod._ovr_lock_seen(0x0800_0E00, target, mask))
        self.assertTrue(mod._ovr_lock_seen(0x0800_0F80, target, mask))
        self.assertTrue(mod._ovr_lock_seen(0x0800_0880, target, mask))
        self.assertFalse(mod._ovr_tgsp_seen(0xBADF_5040, target))
        self.assertFalse(mod._ovr_lock_seen(0xBADF_5040, target, mask))
        # Custom exact --sync-value keeps exact semantic for T_gsp.
        self.assertTrue(mod._ovr_tgsp_seen(0x1234_5678, 0x1234_5678))
        self.assertFalse(mod._ovr_tgsp_seen(0x0800_0F00, 0x1234_5678))
        # Paired READ/WRITE matching (backaround AD103 report): Ada's early
        # (READ=0x08000e00, WRITE=0x08000800) transient must NOT trigger;
        # only the later (0x08000800, 0x08000800) pair is T_gsp.
        self.assertFalse(mod._ovr_tgsp_pair_seen(0x0800_0E00, 0x0800_0800, target))
        self.assertFalse(mod._ovr_tgsp_pair_seen(0x0800_0000, 0x0800_0800, target))
        self.assertTrue(mod._ovr_tgsp_pair_seen(0x0800_0800, 0x0800_0800, target))
        # Turing Windows legacy READ/WRITE pair and single-register custom.
        self.assertTrue(mod._ovr_tgsp_pair_seen(0x0800_0F00, 0x0800_0800, target))
        self.assertTrue(mod._ovr_tgsp_pair_seen(0x0800_0800, None, target))
        self.assertFalse(mod._ovr_tgsp_pair_seen(0x0800_0E00, None, target))
        self.assertEqual(mod.OVR_WPR1_LO, 0x001F_A81C)


class BoundDriverNameTest(unittest.TestCase):
    """_bound_driver_name() on an unbound device (no 'driver' symlink)."""

    def setUp(self):
        self.mod = load_diag_unlock()

    def _symlink(self, target, link):
        try:
            os.symlink(target, link, target_is_directory=True)
        except (OSError, NotImplementedError) as exc:
            # Windows without Developer Mode / SeCreateSymbolicLinkPrivilege.
            self.skipTest(f"directory symlink unavailable: {exc}")

    def test_unbound_returns_none(self):
        with tempfile.TemporaryDirectory() as d:
            # A sysfs device directory with no "driver" symlink is unbound;
            # realpath() on the missing path returns the path itself and
            # basename() would report the literal "driver".
            self.assertIsNone(self.mod._bound_driver_name(d))

    def test_bound_returns_driver_name(self):
        with tempfile.TemporaryDirectory() as d:
            drv = os.path.join(d, "drv", "nvidia")
            os.makedirs(drv)
            dev = os.path.join(d, "dev")
            os.mkdir(dev)
            self._symlink(drv, os.path.join(dev, "driver"))
            self.assertEqual(self.mod._bound_driver_name(dev), "nvidia")

    def test_dangling_driver_symlink_returns_none(self):
        with tempfile.TemporaryDirectory() as d:
            dev = os.path.join(d, "dev")
            os.mkdir(dev)
            self._symlink(os.path.join(d, "missing", "nvidia"),
                          os.path.join(dev, "driver"))
            self.assertIsNone(self.mod._bound_driver_name(dev))


class Bar0MmioTest(unittest.TestCase):
    """Contract tests for Bar0.rd()/Bar0.wr() little-endian 32-bit accessors.

    Note: regular file-backed mmap tests verify little-endian layout, read-only
    map fallback, range/alignment guards, and out-of-aperture behavior; the
    single-aligned-32-bit-store requirement on UC PCIe BAR0 (resource0) itself
    is only observable on real hardware.
    """

    @classmethod
    def setUpClass(cls):
        cls.mod = load_diag_unlock()

    def _make_bar(self, m):
        bar = object.__new__(self.mod.Bar0)
        bar.map = m
        return bar

    def test_little_endian_roundtrip_and_byte_layout(self):
        import mmap

        with tempfile.TemporaryFile() as f:
            f.truncate(0x2000)
            m = mmap.mmap(f.fileno(), 0x2000)
            try:
                bar = self._make_bar(m)
                bar.wr(0x1480, 0x1234_5678)
                self.assertEqual(m[0x1480:0x1484], b"\x78\x56\x34\x12")
                self.assertEqual(bar.rd(0x1480), 0x1234_5678)
                bar.wr(0x1480, 0xFFFF_FFFF)
                self.assertEqual(bar.rd(0x1480), 0xFFFF_FFFF)
                bar.wr(0x1480, 0)
                self.assertEqual(bar.rd(0x1480), 0)
            finally:
                m.close()

    def test_readonly_mmap_rd_fallback(self):
        import mmap

        with tempfile.TemporaryFile() as f:
            f.truncate(0x2000)
            f.seek(0x1480)
            f.write(b"\xde\xc0\x64\x01")
            f.flush()
            m = mmap.mmap(f.fileno(), 0x2000, access=mmap.ACCESS_READ)
            try:
                bar = self._make_bar(m)
                self.assertEqual(bar.rd(0x1480), 0x0164_C0DE)
            finally:
                m.close()

    def test_value_overflow_raises(self):
        import mmap

        with tempfile.TemporaryFile() as f:
            f.truncate(0x2000)
            m = mmap.mmap(f.fileno(), 0x2000)
            try:
                bar = self._make_bar(m)
                with self.assertRaises(OverflowError):
                    bar.wr(0x1480, -1)
                with self.assertRaises(OverflowError):
                    bar.wr(0x1480, 0x1_0000_0000)
                self.assertEqual(bar.rd(0x1480), 0)
            finally:
                m.close()

    def test_alignment_negative_and_aperture_guards(self):
        import mmap

        with tempfile.TemporaryFile() as f:
            f.truncate(0x2000)
            m = mmap.mmap(f.fileno(), 0x2000)
            try:
                bar = self._make_bar(m)
                for bad_off in (-4, -1, 0x1481, 0x1482, 0x1483, 0x00FF_FFFD):
                    with self.assertRaises(ValueError):
                        bar.rd(bad_off)
                    with self.assertRaises(ValueError):
                        bar.wr(bad_off, 1)
                # Out-of-aperture (>= 16 MiB): rd returns all-ones, wr is no-op
                self.assertEqual(bar.rd(0x0100_0000), 0xFFFF_FFFF)
                self.assertEqual(bar.rd(0x0100_0004), 0xFFFF_FFFF)
                bar.wr(0x0100_0000, 0xDEAD_BEEF)
                self.assertEqual(bar.rd(0x1480), 0)
            finally:
                m.close()


if __name__ == "__main__":
    unittest.main()
