# SPDX-License-Identifier: GPL-2.0-only

import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


TOOL = Path(__file__).resolve().parents[1] / "collect_compat.py"


class CollectCompatTests(unittest.TestCase):
    def write_log(self, lines, encoding):
        with tempfile.NamedTemporaryFile(mode="w", encoding=encoding, delete=False) as stream:
            log = Path(stream.name)
            stream.write("\n".join(lines) + "\n")
        self.addCleanup(log.unlink, missing_ok=True)
        return log

    def profile(self, lines, *, encoding="utf-8", additional_logs=(), redact_local=False):
        logs = [self.write_log(block, encoding) for block in (lines, *additional_logs)]
        return self.profile_from_logs(logs, redact_local=redact_local)

    def profile_from_logs(self, logs, *, redact_local=False):
        output = logs[0].with_suffix(".json")
        self.addCleanup(output.unlink, missing_ok=True)
        command = [sys.executable, "-B", str(TOOL), "--out", str(output)]
        if redact_local:
            command.append("--redact-local")
        for log in logs:
            command.extend(["--log", str(log)])
        subprocess.run(command, check=True, capture_output=True, text=True, encoding="utf-8")
        return json.loads(output.read_text(encoding="utf-8"))

    def test_redact_local_keeps_ga104_evidence_and_source_hashes(self):
        # 合成的双文件样本，覆盖 PowerShell 的 UTF-16 输出及带颜色的库存行。
        inventory = [
            "OS: Windows 11",
            "GPU 1: NVIDIA GeForce RTX 3060",
            "GPU 1 PCI: 10de:2487 SUBSYS 13A7196E BDF 0a:00.0",
            "GPU 1 driver: 621.01",
            "GPU 1 VBIOS: 94.04.71.40.22 (nvapi)",
            "\x1b[32mDISK:\x1b[0m #0 test  GUID=11111111-2222-3333-4444-555555555555",
            "PART: disk 0 private-label part1 GUID=aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
            "DISK: #1 test MBR-SIG=1234abcd",
            "PART: disk 1 /home/example-user ext4",
        ]
        readings = [
            r"===== GPU 1/1: PCI\VEN_10DE&DEV_2487 =====",
            "PMC_BOOT_0 = 0xb74000a1",
            "0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00400080",
            "PDI (0x820344/48) = 0x11112222/0x33334444 -> 0x3333444411112222",
            "FINAL: read-only run complete",
        ]
        logs = [self.write_log(inventory, "utf-16"), self.write_log(readings, "utf-8")]
        original = [p.read_bytes() for p in logs]
        full = self.profile_from_logs(logs)
        self.assertEqual([s["file"] for s in full["sources"]], list(map(str, logs)))
        self.assertEqual(len(full["platform"]["disks"]), 2)
        self.assertEqual(len(full["platform"]["partitions"]), 2)

        reduced = self.profile_from_logs(logs, redact_local=True)
        self.assertEqual([p.read_bytes() for p in logs], original)
        self.assertEqual(reduced["sources"], [
            {"file": f"log-{i}", "sha256": hashlib.sha256(data).hexdigest()}
            for i, data in enumerate(original, 1)])
        self.assertEqual(reduced["platform"], {"os": "Windows 11"})
        self.assertEqual(reduced["loader_verdicts"], ["FINAL: read-only run complete"])
        self.assertEqual(reduced["gpus"], full["gpus"])
        gpu, = reduced["gpus"]
        self.assertEqual(gpu["device_id"], "10de:2487")
        self.assertEqual(gpu["fields"]["PMC_BOOT_0"]["value"], 0xb74000a1)
        self.assertEqual(gpu["fields"]["0x823xxx amp/ada/gb  READOUT_1"]["value"], 0x00400080)

    def test_redact_local_ignores_sensitive_rows_before_field_and_verdict_parsing(self):
        profile = self.profile([
            "GPU 1 PCI: 10de:2487 BDF 0a:00.0",
            'PART: disk 0 "RESULT: private-label" part1',
            'PART: disk 1 "PCI 0000:04:00.0 10de:24a0 class 000300" part1',
            "DISK: #0 GPU 10de:28a0",
            "RESULT: FINGERPRINT PDI=0x3333444411112222",
            "SAMPLE FEAT_PDI_0 = 0x11112222 [ok]",
            "SAMPLE FEAT_PDI_1 = 0x33334444 [ok]",
            "SAMPLE FEAT 0x00820344 = 0x11112222 [ok]",
            "RESULT: 0x820348=0x33334444",
            "SAMPLE FEAT_OVR_PLM = 0xffffff8f [ok]",
            "FINAL: complete",
        ], redact_local=True)
        gpu, = profile["gpus"]
        self.assertEqual(gpu["device_id"], "10de:2487")
        self.assertEqual(gpu["fields"], {"FEAT_OVR_PLM": {"value": 0xffffff8f, "bucket": "ok"}})
        self.assertEqual(profile["loader_verdicts"], ["FINAL: complete"])

    def test_redact_local_preserves_card_boundaries_on_pdi_tagged_headers(self):
        profile = self.profile([
            "GPU 1 PCI: 10de:2487 BDF 0a:00.0",
            "GPU 2 PCI: 10de:28e0 BDF 04:00.0 PDI=private",
            "GPU 2 driver: 621.01",
            r"===== GPU 1/2: PCI\VEN_10DE&DEV_2487 =====",
            "PMC_BOOT_0 = 0xb74000a1",
            r"===== GPU 2/2: PCI\VEN_10DE&DEV_28E0 PDI=private =====",
            "SS1 = 0x00000005",
        ], redact_local=True)
        first, second = profile["gpus"]
        self.assertEqual((first["device_id"], list(first["fields"])), ("10de:2487", ["PMC_BOOT_0"]))
        self.assertEqual((second["device_id"], list(second["fields"])), ("10de:28e0", ["SS1"]))
        self.assertEqual((second["bdf"], second["driver"]), ("04:00.0", "621.01"))
        self.assertNotIn("private", json.dumps(profile))

    def test_redact_local_masks_windows_pci_instance_suffix(self):
        # ssdiag 查不到设备描述时会用完整的 PCI 实例路径。这里只用合成标识。
        hardware = r"PCI\VEN_10DE&DEV_2487&SUBSYS_000110DE&REV_A1"
        fallback = hardware + r"\4&SYNTHETIC&0&0010 (10de:2487)"
        other = r"pci\ven_8086&dev_1234\LOCAL-INSTANCE (8086:1234)"
        unchanged = [
            "Display controller (10de:2487)",
            "10de:2487 class 0x030000 BDF 0000:01:00.0",
            hardware + " (10de:2487)",
        ]
        log = self.write_log([
            "GPU 1 PCI: 10de:2487 BDF 01:00.0",
            f"\x1b[36mPCI DEV:\x1b[0m {fallback}",
            f"PCI DEV: {other}",
            *[f"PCI DEV: {line}" for line in unchanged],
            "PMC_BOOT_0 = 0xb74000a1",
        ], "utf-16")
        original = log.read_bytes()
        full = self.profile_from_logs([log])
        self.assertEqual(full["platform"]["pci_devices"], [fallback, other, *unchanged])

        reduced = self.profile_from_logs([log], redact_local=True)
        self.assertEqual(reduced["platform"]["pci_devices"], [
            hardware + r"\[redacted] (10de:2487)",
            r"pci\ven_8086&dev_1234\[redacted] (8086:1234)",
            *unchanged,
        ])
        self.assertNotIn("SYNTHETIC", json.dumps(reduced))
        self.assertNotIn("LOCAL-INSTANCE", json.dumps(reduced))
        self.assertEqual(reduced["gpus"], full["gpus"])
        gpu, = reduced["gpus"]
        self.assertEqual(gpu["device_id"], "10de:2487")
        self.assertEqual(gpu["fields"]["PMC_BOOT_0"]["value"], 0xb74000a1)
        self.assertEqual(reduced["sources"][0]["sha256"], hashlib.sha256(original).hexdigest())
        self.assertEqual(log.read_bytes(), original)

    def test_rejects_an_input_as_output(self):
        first = self.write_log(["GPU 1 PCI: 10de:2487"], "utf-8")
        second = self.write_log(["PMC_BOOT_0 = 0xb74000a1"], "utf-16")
        original = second.read_bytes()
        for options in ([], ["--redact-local"]):
            with self.subTest(options=options):
                result = subprocess.run(
                    [sys.executable, "-B", str(TOOL), "--log", str(first), "--log", str(second),
                     *options, "--out", str(second)], capture_output=True, text=True)
                self.assertEqual(result.returncode, 2)
                self.assertIn("--out", result.stderr)
                self.assertEqual(second.read_bytes(), original)

    def test_nvidia_pci_header_keeps_valid_identity(self):
        profile = self.profile([r"===== GPU 1/1: PCI\VEN_10DE&DEV_28A0&SUBSYS_000110DE ====="])
        self.assertEqual([g["device_id"] for g in profile["gpus"]], ["10de:28a0"])

    def test_inventory_name_is_scoped_to_one_ordinal_per_block(self):
        first = ["GPU 1: Synthetic A", "GPU 1 PCI: 10de:2487"]
        second = ["GPU 1: Synthetic B", "GPU 1 PCI: 10de:2486"]
        start = "===== ssdiag inventory v1 (read-only) ====="
        for case, lines, extra, expected in (
            ("no boundary", first + second, (), ""),
            ("start marker", first + [start] + second, (), "Synthetic B"),
            ("end marker", first + ["===== end inventory ====="] + second, (), "Synthetic B"),
            ("separate files", first, (second,), "Synthetic B"),
            ("missing name", first + ["GPU 1 PCI: 10de:2486"], (), ""),
        ):
            with self.subTest(case=case):
                profile = self.profile(lines, additional_logs=extra)
                names = {g["device_id"]: g["desc"] for g in profile["gpus"]}
                self.assertEqual(names, {"10de:2487": "Synthetic A", "10de:2486": expected})

    def test_incomplete_inventory_row_discards_pending_name(self):
        for broken in ("GPU 1:", "GPU 1 PCI: 10de:2487x", "GPU 1: Synthetic B",
                       "===== end inventory ====="):
            with self.subTest(broken=broken):
                profile = self.profile(["GPU 1: Synthetic A", broken, "GPU 1 PCI: 10de:2486"])
                gpu, = profile["gpus"]
                self.assertEqual((gpu["device_id"], gpu["desc"]), ("10de:2486", ""))

    def test_inventory_names_keep_distinct_ordinals_independent(self):
        profile = self.profile([
            "GPU 1: Synthetic A",
            "GPU 2: Synthetic B",
            "GPU 2 PCI: 10de:2486",
            "GPU 1 PCI: 10de:2487",
        ])
        names = {g["device_id"]: g["desc"] for g in profile["gpus"]}
        self.assertEqual(names, {"10de:2487": "Synthetic A", "10de:2486": "Synthetic B"})

    def test_inventory_name_after_pci_cannot_label_another_id(self):
        late = ["GPU 1 PCI: 10de:2487", "GPU 1: Synthetic A"]
        profile = self.profile(late + ["GPU 1 PCI: 10de:2486"])
        by_id = {g["device_id"]: g for g in profile["gpus"]}
        self.assertEqual(by_id["10de:2486"]["desc"], "")
        gpu, = self.profile(late + ["GPU 1 family: reported family - IN-SCOPE"])["gpus"]
        self.assertEqual(gpu["family"], "reported family")

    def test_utf8_bom_log_keeps_first_inventory_line(self):
        profile = self.profile([
            "OS: Windows 11 24H2",
            "GPU 1: Synthetic NVIDIA adapter",
            "GPU 1 PCI: 10de:28a0 BDF 03:00.0",
        ], encoding="utf-8-sig")
        self.assertEqual(profile["platform"]["os"], "Windows 11 24H2")
        self.assertEqual([g["device_id"] for g in profile["gpus"]], ["10de:28a0"])

    def test_windows_pci_header_does_not_relabel_other_vendors(self):
        profile = self.profile([r"===== GPU 1/1: PCI\VEN_8086&DEV_1234&SUBSYS_00018086 ====="])
        self.assertEqual([g["device_id"] for g in profile["gpus"]], ["unknown"])

    def test_enumerated_non_display_function_overrides_fallback_hint(self):
        profile = self.profile([
            "PCI 0000:03:00.0 10de:28a0 class 000300",
            "SAMPLE: GPU 10de:22c1 @ 0000:03:00.1",
            "PCI 0000:03:00.1 10de:22c1 class 000403",
            "SAMPLE: GPU 10de:22c1 @ 0000:03:00.1",
            "PCI 0000:03:00.2 10de:22c2 class 000c03",
            "SAMPLE: GPU 10de:22c2 @ 0000:03:00.2",
        ])
        self.assertEqual([g["device_id"] for g in profile["gpus"]], ["10de:28a0"])

    def test_non_display_class_takes_precedence_across_logs(self):
        enumeration = [
            "PCI 0000:03:00.0 10de:28a0 class 000300",
            "PCI 0000:03:00.1 10de:22c1 class 000403",
        ]
        hints = [
            "GPU 1: Synthetic secondary function",
            "GPU 1 PCI: 10de:22c1 BDF 03:00.1",
            "SAMPLE: GPU 10de:22c1 @ 0000:03:00.1",
        ]
        for first, second in ((enumeration, hints), (hints, enumeration)):
            profile = self.profile(first, additional_logs=(second,))
            self.assertEqual([g["device_id"] for g in profile["gpus"]], ["10de:28a0"])

    def test_non_display_class_does_not_hide_a_different_bdf_with_the_same_id(self):
        enumeration = ["PCI 0000:03:00.1 10de:28a0 class 000403"]
        audio_inventory = ["GPU 1: Synthetic audio", "GPU 1 PCI: 10de:28a0 BDF 03:00.1"]
        for hints, expected_bdf, expected_desc in (
            (["SAMPLE: GPU 10de:28a0 @ 0000:04:00.0"], "", ""),
            (["GPU 1: Synthetic display", "GPU 1 PCI: 10de:28a0 BDF 04:00.0"],
             "04:00.0", "Synthetic display"),
        ):
            with self.subTest(hints=hints):
                profile = self.profile(audio_inventory, additional_logs=(hints, enumeration))
                gpu, = profile["gpus"]
                self.assertEqual((gpu["device_id"], gpu["bdf"], gpu["desc"]),
                                 ("10de:28a0", expected_bdf, expected_desc))

    def test_malformed_windows_pci_id_cannot_supply_a_four_digit_prefix(self):
        profile = self.profile([r"===== GPU 1/1: PCI\VEN_10DE&DEV_28A0F ====="])
        self.assertEqual([g["device_id"] for g in profile["gpus"]], ["unknown"])

    def test_ampere_family_fallback_without_inventory_label(self):
        profile = self.profile([
            "GPU 1 PCI: 10de:2487",
            "GPU 2 PCI: 10de:2204",
            "GPU 3 PCI: 10de:2486",
            "GPU 3 family: ga104 (Ampere) - IN-SCOPE",
        ])
        by_id = {g["device_id"]: g for g in profile["gpus"]}
        self.assertEqual(by_id["10de:2487"]["family"], "ga10x (Ampere GA103/104/106/107)")
        self.assertEqual(by_id["10de:2487"]["family_verdict"], "")
        self.assertEqual(by_id["10de:2204"]["family"], "ga102 (Ampere)")
        self.assertEqual(by_id["10de:2486"]["family"], "ga104 (Ampere)")

    def test_malformed_inventory_id_cannot_supply_a_four_digit_prefix(self):
        profile = self.profile(["GPU 1 PCI: 10de:28a0z"])
        self.assertEqual([g["device_id"] for g in profile["gpus"]], ["unknown"])

    def test_malformed_optional_inventory_values_stay_empty(self):
        profile = self.profile([
            "GPU 1 PCI: 10de:28a0 SUBSYS 000110DE0",
            "GPU 2 PCI: 10de:28a1 BDF 03:00.0x",
        ])
        first, second = profile["gpus"]
        self.assertEqual(first["subsys"], "")
        self.assertEqual(second["bdf"], "")

    def test_malformed_sample_cannot_supply_a_valid_value(self):
        profile = self.profile([
            "SAMPLE FEAT_OVR_PLM = 0xffffff8f [ok]",
            "SAMPLE FEAT_OVR_PLM = 0xffffffffjunk [ok]",
            "SAMPLE SEC2_CPUCTL = 0x1badf5620 [BADF_VARIANT]",
        ])
        self.assertEqual(profile["gpus"][0]["fields"],
                         {"FEAT_OVR_PLM": {"value": 0xffffff8f, "bucket": "ok"}})

    def test_inventory_and_readonly_completion_are_observations(self):
        profile = self.profile([
            "GPU 1: Synthetic NVIDIA adapter",
            "GPU 1 PCI: 10de:28a0 SUBSYS 000110DE BDF 03:00.0",
            "GPU 1 family: ad102 (Ada) - IN-SCOPE",
            "GPU 1 driver: 621.24",
            "PHASE: SAMPLE (M1 read-only cold state)",
            "SAMPLE FEAT_OVR_PLM 0x823804 = 0xffffff8f [ok]",
            "SAMPLE SEC2_CPUCTL 0x840100 = 0xbadf5620 [BADF_VARIANT]",
            "SAMPLE: FEAT sweep (dword stride): 2 ok / 0 badf",
            "FINAL: read-only run complete; nothing was written to the GPU.",
        ], encoding="utf-16")
        gpu, = profile["gpus"]
        self.assertEqual((gpu["device_id"], gpu["subsys"], gpu["bdf"]),
                         ("10de:28a0", "000110DE", "03:00.0"))
        self.assertEqual(gpu["family"], "ad102 (Ada)")
        self.assertEqual(gpu["driver"], "621.24")
        self.assertNotIn("driver_mode", gpu)
        self.assertEqual(gpu["fields"]["FEAT_OVR_PLM 0x823804"]["value"], 0xffffff8f)
        self.assertEqual(gpu["fields"]["SEC2_CPUCTL 0x840100"]["bucket"], "BADF_VARIANT")
        self.assertEqual(profile["loader_verdicts"],
                         ["FINAL: read-only run complete; nothing was written to the GPU."])

    def test_same_boot_loader_sample_and_ssdiag_equals_field(self):
        loader = ["SAMPLE FEAT_OVR_ECC 0x82380c = 0x00000001 [ok]"]
        ssdiag = ["WPR2_LO                = 0x00002000"]
        for first, second in ((loader, ssdiag), (ssdiag, loader)):
            with self.subTest(first=first):
                gpu, = self.profile(first, additional_logs=(second,))["gpus"]
                self.assertEqual(gpu["fields"], {
                    "FEAT_OVR_ECC 0x82380c": {"value": 1, "bucket": "ok"},
                    "WPR2_LO": {"value": 0x2000, "bucket": ""},
                })

    def test_ssdiag_offset_field_uses_recorded_value(self):
        gpu, = self.profile(["WPR2_LO  0x001fa824= 0x1ffffe00"])["gpus"]
        self.assertEqual(gpu["fields"]["WPR2_LO"]["value"], 0x1ffffe00)

    def test_ssdiag_offset_without_valid_value_is_ignored(self):
        for rhs in ("", "unavailable", "0x123456789", "0x12junk"):
            with self.subTest(rhs=rhs):
                gpu, = self.profile([f"WPR2_LO  0x001fa824= {rhs}"])["gpus"]
                self.assertNotIn("WPR2_LO", gpu["fields"])

    def test_two_device_sections_keep_their_own_fields(self):
        profile = self.profile([
            r"===== GPU 1/2: PCI\VEN_10DE&DEV_2504&SUBSYS_000110DE =====",
            "  WPR2_LO                0x001fa824= 0x00000011",
            r"===== GPU 2/2: PCI\VEN_10DE&DEV_28E0&SUBSYS_000110DE =====",
            "  WPR2_LO                0x001fa824= 0x00000022",
        ])
        by_id = {g["device_id"]: g for g in profile["gpus"]}
        self.assertEqual(by_id["10de:2504"]["fields"]["WPR2_LO"]["value"], 0x11)
        self.assertEqual(by_id["10de:28e0"]["fields"]["WPR2_LO"]["value"], 0x22)

    def test_section_field_attribution_is_order_independent(self):
        profile = self.profile([
            r"===== GPU 1/2: PCI\VEN_10DE&DEV_28E0&SUBSYS_000110DE =====",
            "  WPR2_LO                0x001fa824= 0x00000022",
            r"===== GPU 2/2: PCI\VEN_10DE&DEV_2504&SUBSYS_000110DE =====",
            "  WPR2_LO                0x001fa824= 0x00000011",
        ])
        by_id = {g["device_id"]: g for g in profile["gpus"]}
        self.assertEqual(by_id["10de:2504"]["fields"]["WPR2_LO"]["value"], 0x11)
        self.assertEqual(by_id["10de:28e0"]["fields"]["WPR2_LO"]["value"], 0x22)

    def test_section_without_fields_gets_no_neighbors_fields(self):
        profile = self.profile([
            r"===== GPU 1/2: PCI\VEN_10DE&DEV_2504&SUBSYS_000110DE =====",
            "  WPR2_LO                0x001fa824= 0x00000011",
            r"===== GPU 2/2: PCI\VEN_10DE&DEV_28E0&SUBSYS_000110DE =====",
        ])
        by_id = {g["device_id"]: g for g in profile["gpus"]}
        self.assertEqual(by_id["10de:28e0"]["fields"], {})

    def test_disjoint_section_field_names_do_not_cross_contaminate(self):
        profile = self.profile([
            r"===== GPU 1/2: PCI\VEN_10DE&DEV_2504&SUBSYS_000110DE =====",
            "  WPR2_LO                0x001fa824= 0x00000011",
            r"===== GPU 2/2: PCI\VEN_10DE&DEV_28E0&SUBSYS_000110DE =====",
            "  FEAT_OVR_PLM           0x00823804= 0xffffff8f",
        ])
        by_id = {g["device_id"]: g for g in profile["gpus"]}
        self.assertEqual(set(by_id["10de:2504"]["fields"]), {"WPR2_LO"})
        self.assertEqual(set(by_id["10de:28e0"]["fields"]), {"FEAT_OVR_PLM"})

    def test_headerless_fields_stay_shared_and_attributed_fields_win(self):
        profile = self.profile([
            "  WPR2_LO                0x001fa824= 0x00000033",
            r"===== GPU 1/2: PCI\VEN_10DE&DEV_2504&SUBSYS_000110DE =====",
            "  WPR2_LO                0x001fa824= 0x00000011",
            r"===== GPU 2/2: PCI\VEN_10DE&DEV_28E0&SUBSYS_000110DE =====",
        ])
        by_id = {g["device_id"]: g for g in profile["gpus"]}
        self.assertEqual(by_id["10de:2504"]["fields"]["WPR2_LO"]["value"], 0x11)
        self.assertEqual(by_id["10de:28e0"]["fields"]["WPR2_LO"]["value"], 0x33)

    def test_multi_device_header_keeps_previous_section(self):
        profile = self.profile([
            r"===== GPU 1/2: PCI\VEN_10DE&DEV_2504&SUBSYS_000110DE =====",
            "  WPR2_LO                0x001fa824= 0x00000011",
            "FOUND target PCI\\VEN_10DE&DEV_2504 and PCI\\VEN_10DE&DEV_28E0",
            "  FEAT_OVR_PLM           0x00823804= 0xffffff8f",
        ])
        by_id = {g["device_id"]: g for g in profile["gpus"]}
        self.assertEqual(by_id["10de:2504"]["fields"]["WPR2_LO"]["value"], 0x11)
        self.assertEqual(by_id["10de:2504"]["fields"]["FEAT_OVR_PLM"]["value"],
                         0xffffff8f)
        self.assertEqual(by_id["10de:28e0"]["fields"], {})

    def test_empty_input_stays_unknown(self):
        profile = self.profile(["SAMPLE FEAT_OVR_PLM = not-a-value"])
        gpu, = profile["gpus"]
        self.assertEqual((gpu["device_id"], gpu["bdf"], gpu["driver"]), ("unknown", "", ""))
        self.assertEqual(gpu["fields"], {})
        self.assertEqual(profile["loader_verdicts"], [])

    def test_linux_inventory_parses_nvidia_smi_vbios_and_driver(self):
        profile = self.profile([
            "GPU 1: NVIDIA GeForce RTX 3060 Ti",
            "GPU 1 PCI: 10de:2486 SUBSYS 36633842 BDF 01:00.0",
            "GPU 1 family: ga10x (Ampere GA103/104/106/107) - IN-SCOPE (unlock transaction family)",
            "GPU 1 VBIOS: 94.04.38.80.6B (nvidia-smi)",
            "GPU 1 driver: 620.85.02 (nvidia-smi); GSP firmware = active",
            "GPU 2: NVIDIA GeForce RTX 4060",
            "GPU 2 PCI: 10de:2882 SUBSYS 89031043 BDF 0b:00.0",
            "GPU 2 VBIOS: unknown (nvidia-smi unavailable)",
            "GPU 2 driver: 32.0.16.1714 (617.14), dated 9-17-2026; EnableGpuFirmware unset (LEGACY mode)",
            "GPU 3: Synthetic malformed driver",
            "GPU 3 PCI: 10de:2684 BDF 0c:00.0",
            "GPU 3 VBIOS: 95.02.3c.00.01 (nvapi)",
            "GPU 3 driver: 32.0.16.1714junk",
        ])
        by_id = {g["device_id"]: g for g in profile["gpus"]}
        self.assertEqual(by_id["10de:2486"]["vbios"], "94.04.38.80.6B")
        self.assertEqual(by_id["10de:2486"]["driver"], "620.85.02")
        self.assertEqual(by_id["10de:2882"]["vbios"], "")
        self.assertEqual(by_id["10de:2882"]["driver"], "617.14")
        self.assertEqual(by_id["10de:2684"]["vbios"], "95.02.3c.00.01")
        self.assertEqual(by_id["10de:2684"]["driver"], "")

    def test_linux_bdf_sections_attribute_fields_per_device_and_order_independently(self):
        inv_with_pci_dev = [
            "PCI DEV: 10de:2486 class 0x030000 BDF 0000:01:00.0",
            "PCI DEV: 10de:2882 class 0x030000 BDF 0000:0b:00.0",
            "GPU 1: NVIDIA GeForce RTX 3060 Ti",
            "GPU 1 PCI: 10de:2486 SUBSYS 36633842 BDF 01:00.0",
            "GPU 2: NVIDIA GeForce RTX 4060",
            "GPU 2 PCI: 10de:2882 SUBSYS 89031043 BDF 0b:00.0",
        ]
        inv_redacted_pci_dev = [
            "GPU 1: NVIDIA GeForce RTX 3060 Ti",
            "GPU 1 PCI: 10de:2486 SUBSYS 36633842 BDF 01:00.0",
            "GPU 2: NVIDIA GeForce RTX 4060",
            "GPU 2 PCI: 10de:2882 SUBSYS 89031043 BDF 0b:00.0",
        ]
        reg_dump = [
            "0000:01:00.0:",
            "  PMC_BOOT_0             = 0x174000a1",
            "  WPR2_LO                = 0x00000011",
            "0000:0b:00.0:",
            "  PMC_BOOT_0             = 0x197000a1",
            "  WPR2_LO                = 0x00000022",
        ]
        cases = [
            ("single-with-pci-dev", inv_with_pci_dev + reg_dump, ()),
            ("single-redacted-pci-dev", inv_redacted_pci_dev + reg_dump, ()),
            ("two-files-inv-first", inv_with_pci_dev, (reg_dump,)),
            ("two-files-dump-first", reg_dump, (inv_with_pci_dev,)),
            ("two-files-redacted-dump-first", reg_dump, (inv_redacted_pci_dev,)),
        ]
        for label, first, extra in cases:
            with self.subTest(case=label):
                profile = self.profile(first, additional_logs=extra)
                by_id = {g["device_id"]: g for g in profile["gpus"]}
                self.assertEqual(by_id["10de:2486"]["fields"]["PMC_BOOT_0"]["value"], 0x174000a1)
                self.assertEqual(by_id["10de:2486"]["fields"]["WPR2_LO"]["value"], 0x11)
                self.assertEqual(by_id["10de:2882"]["fields"]["PMC_BOOT_0"]["value"], 0x197000a1)
                self.assertEqual(by_id["10de:2882"]["fields"]["WPR2_LO"]["value"], 0x22)

    def test_linux_pci_dev_non_display_class_excluded_and_unknown_section_resets_context(self):
        # 10de:228b 不在静态 NON_DISPLAY_IDS 中，但 PCI DEV 0x040300 明确声明其为音频功能。
        profile = self.profile([
            "PCI DEV: 10de:228b class 0x040300 BDF 0000:01:00.1",
            "PCI DEV: 10de:2486 class 0x030000 BDF 0000:01:00.0",
            "GPU 1: Synthetic audio",
            "GPU 1 PCI: 10de:228b BDF 01:00.1",
            "GPU 2: NVIDIA GeForce RTX 3060 Ti",
            "GPU 2 PCI: 10de:2486 BDF 01:00.0",
            "0000:01:00.0:",
            "  WPR2_LO                = 0x00000011",
            "0000:01:00.1:",
            "  FEAT_OVR_PLM           = 0xffffffff",
            "0000:99:00.0:",
            "  WPR2_HI                = 0x00000099",
        ])
        self.assertEqual([g["device_id"] for g in profile["gpus"]], ["10de:2486"])
        fields = profile["gpus"][0]["fields"]
        self.assertEqual(fields["WPR2_LO"]["value"], 0x11)
        # 音频段与未知段重置为共享桶而非覆盖已归属段；确认同键 WPR2_LO 仍以归属值优先。
        self.assertIn("FEAT_OVR_PLM", fields)

        # 多 PCI 域共享同一短 BDF 且缺少完整 BDF 映射时，必须 fail-closed 拒绝猜测归属。
        ambiguous = self.profile([
            "GPU 1 PCI: 10de:2486 BDF 01:00.0",
            "GPU 2 PCI: 10de:2882 BDF 01:00.0",
            "0000:01:00.0:",
            "  WPR2_LO                = 0x00000011",
            "0001:01:00.0:",
            "  WPR2_LO                = 0x00000022",
        ])
        by_id = {g["device_id"]: g for g in ambiguous["gpus"]}
        self.assertEqual(by_id["10de:2486"]["fields"]["WPR2_LO"]["value"], 0x11)
        self.assertEqual(by_id["10de:2882"]["fields"]["WPR2_LO"]["value"], 0x11)

    def test_ampere_ada_blackwell_0x823xxx_feat_lines_are_collected(self):
        profile = self.profile([
            r"===== GPU 1/1: PCI\VEN_10DE&DEV_2684&SUBSYS_000110DE =====",
            "  0x823xxx amp/ada/gb  SS0       0x0082381c= 0x88888888 [full* full*]",
            "  0x823xxx amp/ada/gb  SS1       0x00823820= 0x00000008 [full*]",
            "  0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00000000 [full speed]",
            "  0x823xxx amp/ada/gb  READOUT_0 0x00823814= 0x00000300 [QUADRO]",
            "  0x00820000: 0x40040000 0x00000000",
            "    00500324 00000000 00000000",
        ])
        fields = profile["gpus"][0]["fields"]
        self.assertEqual(fields["0x823xxx amp/ada/gb  SS0"]["value"], 0x88888888)
        self.assertEqual(fields["0x823xxx amp/ada/gb  SS1"]["value"], 0x8)
        self.assertEqual(fields["0x823xxx amp/ada/gb  READOUT_1"]["value"], 0x0)
        self.assertEqual(fields["0x823xxx amp/ada/gb  READOUT_0"]["value"], 0x300)
        self.assertNotIn("0x00820000", fields)

        # 兼容无内联偏移量的旧版 ssdiag `= 0x...` 形态。
        legacy = self.profile([
            r"===== GPU 1/1: PCI\VEN_10DE&DEV_2D04&SUBSYS_53521462 =====",
            "  0x823xxx amp/ada/gb  SS0       = 0x54637053 [r3 r5]",
            "  0x823xxx amp/ada/gb  SS1       = 0x00026003 [r3]",
            "  0x823xxx amp/ada/gb  READOUT_1 = 0x00c36180 [fields 0 0 3]",
        ])
        lfields = legacy["gpus"][0]["fields"]
        self.assertEqual(lfields["0x823xxx amp/ada/gb  SS0"]["value"], 0x54637053)
        self.assertEqual(lfields["0x823xxx amp/ada/gb  SS1"]["value"], 0x00026003)
        self.assertEqual(lfields["0x823xxx amp/ada/gb  READOUT_1"]["value"], 0x00c36180)

    def test_ansi_color_escapes_are_stripped_from_inventory_and_fields(self):
        profile = self.profile([
            "\x1b[1;36mOS:\x1b[0m      Arch Linux",
            "\x1b[1;36mGPU 1:\x1b[0m NVIDIA GeForce RTX 4060",
            "\x1b[1;36mGPU 1 PCI:\x1b[0m 10de:2882 SUBSYS 89031043 BDF 0b:00.0",
            "\x1b[1;36mGPU 1 family:\x1b[0m ad10x (Ada) - \x1b[32mIN-SCOPE (unlock transaction family)\x1b[0m",
            "\x1b[1;36mGPU 1 VBIOS:\x1b[0m 95.07.31.00.3F (nvidia-smi)",
            "\x1b[1;36mGPU 1 driver:\x1b[0m 620.85.02 (nvidia-smi); GSP firmware = active",
            "0000:0b:00.0:",
            "  0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00000000 [\x1b[32mfull speed\x1b[0m]",
        ])
        raw_json = json.dumps(profile)
        self.assertNotIn("\x1b", raw_json)
        self.assertEqual(profile["platform"]["os"], "Arch Linux")
        gpu, = profile["gpus"]
        self.assertEqual(gpu["family"], "ad10x (Ada)")
        self.assertEqual(gpu["family_verdict"], "IN-SCOPE")
        self.assertEqual(gpu["vbios"], "95.07.31.00.3F")
        self.assertEqual(gpu["driver"], "620.85.02")
        self.assertEqual(gpu["fields"]["0x823xxx amp/ada/gb  READOUT_1"]["value"], 0)

    def test_archived_linux_evidence_logs_parse_vbios_and_driver(self):
        repo = Path(__file__).resolve().parents[2]
        host_c_inv = repo / "docs/evidence/issue422-linux-sb-chainload-4hosts-1230/host-c-inventory.txt"
        host_c_ldr = repo / "docs/evidence/issue422-linux-sb-chainload-4hosts-1230/host-c-loader.log"
        i449_diag = repo / "docs/evidence/issue449-1f0a-tu106-gpc-tpc-1230/diag-readback.txt"
        if not (host_c_inv.exists() and host_c_ldr.exists() and i449_diag.exists()):
            self.skipTest("archived Linux evidence fixtures absent")

        with tempfile.TemporaryDirectory() as td:
            out_c = Path(td) / "host-c.json"
            subprocess.run(
                [sys.executable, "-B", str(TOOL), "--log", str(host_c_ldr),
                 "--log", str(host_c_inv), "--out", str(out_c)],
                check=True, capture_output=True, text=True, encoding="utf-8",
            )
            prof_c = json.loads(out_c.read_text(encoding="utf-8"))
            by_id = {g["device_id"]: g for g in prof_c["gpus"]}
            self.assertEqual(sorted(by_id), ["10de:2486", "10de:2882"])
            self.assertEqual(by_id["10de:2486"]["vbios"], "94.04.38.80.6B")
            self.assertEqual(by_id["10de:2486"]["driver"], "620.85.02")
            self.assertEqual(by_id["10de:2882"]["vbios"], "95.07.31.00.3F")
            self.assertEqual(by_id["10de:2882"]["driver"], "620.85.02")

            out_449 = Path(td) / "i449.json"
            subprocess.run(
                [sys.executable, "-B", str(TOOL), "--log", str(i449_diag),
                 "--out", str(out_449)],
                check=True, capture_output=True, text=True, encoding="utf-8",
            )
            prof_449 = json.loads(out_449.read_text(encoding="utf-8"))
            gpu_449, = prof_449["gpus"]
            self.assertEqual(gpu_449["device_id"], "10de:1f0a")
            self.assertEqual(gpu_449["vbios"], "90.06.6F.00.13")
            self.assertEqual(gpu_449["driver"], "620.85.02")
            self.assertEqual(gpu_449["fields"]["PMC_BOOT_0"]["value"], 0x166000a1)
            self.assertEqual(gpu_449["fields"]["0x823xxx amp/ada/gb  SS0"]["value"], 0xbadf5040)


if __name__ == "__main__":
    unittest.main()
