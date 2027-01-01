import contextlib
import importlib.util
import io
import os
import struct
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOL = os.path.join(ROOT, "acpi_autoscan.py")
PATCH_GEN = os.path.join(ROOT, "acpi_patch_gen.py")


def pkg1(payload):
    assert len(payload) + 1 <= 0x3F
    return bytes([len(payload) + 1]) + payload


def make_table(body):
    h = bytearray(b"SSDT" + struct.pack("<I", 36 + len(body)))
    h += bytes([2, 0]) + b"TEST  " + b"TB01    " + struct.pack("<I", 1)
    h += b"INTL" + struct.pack("<I", 0)
    h += body
    h[9] = 0
    h[9] = (-sum(h)) & 0xFF
    return bytes(h)


def method_bytes(name, body):
    return b"\x14" + pkg1(name.encode() + b"\x00" + body)


def load_autoscan():
    spec = importlib.util.spec_from_file_location("acpi_autoscan", TOOL)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class AcpiAutoscanSelftest(unittest.TestCase):
    def test_selftest_rule_b_pick_parity(self):
        proc = subprocess.run(
            [sys.executable, TOOL, "--selftest"],
            capture_output=True,
            text=True,
        )
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertIn("selftest OK", proc.stdout)

    def test_emit_descriptor_refuses_duplicate_table_hash(self):
        mod = load_autoscan()

        class FakeTable:
            sig = "SSDT"
            oem_tid = "DUP"
            sha = "00" * 32
            truncated = False
            methods_truncated = False

        with self.assertRaises(SystemExit) as cm:
            mod.emit_descriptor([FakeTable(), FakeTable()], [], None)
        self.assertIn("byte-identical", str(cm.exception))

    def test_path_segment_cap_matches_loader(self):
        mod = load_autoscan()
        too_many = bytes([0x2F, 17]) + b"A___" * 17
        self.assertEqual(mod.parse_name(too_many, 0), (None, 0))

    def test_header_length_mismatch_refused(self):
        mod = load_autoscan()
        tbl = bytearray(make_table(method_bytes("METH", b"\xa4\x00")))
        struct.pack_into("<I", tbl, 4, len(tbl) + 4)
        with tempfile.TemporaryDirectory() as td:
            p = os.path.join(td, "bad.dat")
            with open(p, "wb") as f:
                f.write(tbl)
            with self.assertRaises(SystemExit) as cm:
                mod.TableScan(p)
            self.assertIn("header length", str(cm.exception))

    def test_raw_named_scan_cap_flags_truncated(self):
        mod = load_autoscan()
        old = mod.MAX_NAMED_NAMES
        mod.MAX_NAMED_NAMES = 1
        try:
            entry = bytes([mod.NAME_OP]) + b"AAAA" + bytes([mod.DWORD_OP]) + struct.pack("<I", 1)
            buf = bytes(36) + entry + entry
            got, truncated = mod.scan_named_names(buf)
        finally:
            mod.MAX_NAMED_NAMES = old
        self.assertTrue(truncated)
        self.assertEqual(len(got), 1)

    def test_from_scan_rejects_duplicate_table_sha(self):
        mod = load_autoscan()
        with tempfile.TemporaryDirectory() as td:
            sha = "cd" * 32
            rep = os.path.join(td, "dup.txt")
            with open(rep, "w", encoding="utf-8", newline="\n") as f:
                f.write(
                    "# tables 2 scanned\n"
                    f"TABLE DSDT DUP sha256 {sha} len=4096\n"
                    f"TABLE SSDT DUP sha256 {sha.upper()} len=4096\n"
                    "CAND rule=a table 0 method _OFF pick 1 body 0x40..0x50 path \\_SB\n"
                    "# END tables 2 cands 1\n"
                )
            r = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", rep],
                capture_output=True, text=True, check=False,
            )
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("duplicate TABLE sha256", r.stdout + r.stderr)

    def test_structural_named_scan_ignores_fake_name_in_opaque_payloads(self):
        mod = load_autoscan()
        fake = b"\x08_ADR\x0c" + struct.pack("<I", 0x00010000)

        def scope4(name4, body):
            return b"\x10" + pkg1(name4.encode() + body)

        buf_name = b"\x08BUF0" + b"\x11" + pkg1(fake)
        str_name = b"\x08STR0" + b"\x0d" + fake + b"\x00"
        meth = method_bytes("METH", fake)
        inner_buf = b"\x11" + pkg1(b"\x0c\x00\x00\x01\x00")
        pkg = b"\x12" + pkg1(b"\x01" + inner_buf)
        pkg_name = b"\x08_ADR" + pkg
        body = (
            scope4("PCI0", buf_name + str_name)
            + scope4("PCI1", meth)
            + scope4("PCI2", pkg_name)
        )
        tbl = make_table(body)
        with tempfile.TemporaryDirectory() as td:
            p = os.path.join(td, "fake_named.aml")
            with open(p, "wb") as f:
                f.write(tbl)
            scan = mod.TableScan(p)
            self.assertEqual(scan.adr_map(), {})
            targets, notes, truncated = mod.classify_checked(
                [scan], [(0, 1, 0, 0)])
        self.assertFalse(truncated)
        self.assertEqual(targets, [])
        self.assertTrue(any("no GPU anchor" in n for n in notes), notes)

    def test_adr_map_cap_flags_truncated_and_classification_refuses(self):
        mod = load_autoscan()
        body = b""
        for i in range(257):
            name = f"S{i:03X}"
            val = 0x00010000 if i == 1 else ((i + 2) << 16)
            adr = b"\x08_ADR\x0c" + struct.pack("<I", val)
            body += b"\x10" + pkg1(name.encode() + adr)
        tbl = make_table(body)
        with tempfile.TemporaryDirectory() as td:
            p = os.path.join(td, "many_adr.aml")
            with open(p, "wb") as f:
                f.write(tbl)
            scan = mod.TableScan(p)
            targets, notes, truncated = mod.classify_checked(
                [scan], [(0, 1, 0, 0)])
        self.assertTrue(truncated)
        self.assertEqual(targets, [])
        self.assertTrue(any("MAX_ADR_ENTRIES" in n for n in notes), notes)

    def test_corpus_manifest_filters_stale_files(self):
        mod = load_autoscan()
        with tempfile.TemporaryDirectory() as td:
            for name in ("dsdt.aml", "ssdt-00.aml", "ssdt-01.aml"):
                with open(os.path.join(td, name), "wb") as f:
                    f.write(b"x")
            with open(os.path.join(td, "index.txt"), "w", encoding="utf-8") as f:
                f.write(
                    "# BOOT-LOCAL manifest\n"
                    "# manifest: dsdt.aml\n"
                    "# manifest: ssdt-00.aml\n"
                    "# STALE ssdt-01.aml (delete failed - do not use)\n"
                )
            paths, notes = mod.corpus_table_paths(td)
        self.assertEqual(sorted(os.path.basename(p) for p in paths),
                         ["dsdt.aml", "ssdt-00.aml"])
        self.assertTrue(any("ssdt-01.aml" in n for n in notes), notes)

    def test_method_adr_fake_dword_in_buffer_and_string_does_not_anchor(self):
        mod = load_autoscan()
        fake = b"\x0c" + struct.pack("<I", 0x00010000)
        buf = b"\x11" + pkg1(b"\x0a\x05" + fake)
        strv = b"\x0d" + fake + b"\x00"
        body = (b"\x08BUF0" + buf + b"\x08STR0" + strv +
                b"\xa4\x00")  # Return(Zero)
        meth = method_bytes("_ADR", body)
        sc_name = b"\x5c\x2f\x03" + b"_SB_" + b"PCI0" + b"PEG1"
        scope = b"\x10" + pkg1(sc_name + meth)
        tbl = make_table(scope)
        with tempfile.TemporaryDirectory() as td:
            p = os.path.join(td, "method_adr_fake.aml")
            with open(p, "wb") as f:
                f.write(tbl)
            scan = mod.TableScan(p)
            targets, notes, truncated = mod.classify_checked(
                [scan], [(0, 1, 0, 0)])
        self.assertEqual(scan.adr_map(), {})
        self.assertFalse(truncated)
        self.assertEqual(targets, [])
        self.assertTrue(any("no GPU anchor" in n or "weak name-only" in n for n in notes), notes)

    def test_method_adr_structural_dword_form_anchors(self):
        mod = load_autoscan()
        body = b"\xa4\x0c" + struct.pack("<I", 0x00010000)  # Return(Dword)
        meth = method_bytes("_ADR", body)
        sc_name = b"\x5c\x2f\x03" + b"_SB_" + b"PCI0" + b"PEG1"
        scope = b"\x10" + pkg1(sc_name + meth)
        tbl = make_table(scope)
        with tempfile.TemporaryDirectory() as td:
            p = os.path.join(td, "method_adr_ok.aml")
            with open(p, "wb") as f:
                f.write(tbl)
            scan = mod.TableScan(p)
        self.assertEqual(scan.adr_map().get(("_SB_", "PCI0", "PEG1")),
                         {0x00010000})

    def test_weak_targets_marked_and_emit_requires_allow_weak(self):
        mod = load_autoscan()
        off_body = b"\x74\x0a\x02" + b"PGOF" + b"\x0a\x00"
        off = method_bytes("_OFF", off_body)
        pr = b"\x5b\x84" + pkg1(b"PXP_" + b"\x00" + b"\x00\x00" + off)
        sc_name = b"\x5c\x2f\x03" + b"_SB_" + b"PCI0" + b"PEG0"
        scope = b"\x10" + pkg1(sc_name + pr)
        tbl = make_table(scope)
        with tempfile.TemporaryDirectory() as td:
            p = os.path.join(td, "weak.aml")
            with open(p, "wb") as f:
                f.write(tbl)
            scan = mod.TableScan(p)
            targets, notes, truncated = mod.classify_checked(
                [scan], [(0, 1, 0, 0)])
            self.assertFalse(truncated)
            self.assertEqual(len(targets), 1, notes)
            self.assertTrue(targets[0].get("weak_anchor"))
            self.assertTrue(any("weak name-only" in n for n in notes), notes)
            with self.assertRaises(SystemExit) as cm:
                mod.emit_descriptor([scan], targets, None)
            self.assertIn("weak", str(cm.exception))
            out = os.path.join(td, "desc.txt")
            mod.emit_descriptor([scan], targets, out, allow_weak=True)
            with open(out, encoding="utf-8") as f:
                self.assertIn("edit method _OFF", f.read())

    def test_bad_checksum_recorded_and_emit_refuses(self):
        mod = load_autoscan()
        tbl = bytearray(make_table(method_bytes("METH", b"\xa4\x00")))
        tbl[9] ^= 0x01
        with tempfile.TemporaryDirectory() as td:
            p = os.path.join(td, "bad_ck.aml")
            with open(p, "wb") as f:
                f.write(tbl)
            scan = mod.TableScan(p)
            self.assertFalse(scan.checksum_ok)
            with self.assertRaises(SystemExit) as cm:
                mod.emit_descriptor([scan], [], None)
            self.assertIn("checksum", str(cm.exception))
            r = subprocess.run(
                [sys.executable, TOOL, "--aml", p],
                capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            self.assertIn("checksum=BAD", r.stdout)

    def test_corpus_marks_truncated_dump_and_refuses_descriptor(self):
        mod = load_autoscan()
        with tempfile.TemporaryDirectory() as td:
            dsdt = os.path.join(td, "dsdt.aml")
            with open(dsdt, "wb") as f:
                f.write(make_table(method_bytes("_OFF", b"\xa4\x00")))
            with open(os.path.join(td, "index.txt"), "w",
                      encoding="utf-8") as f:
                f.write(
                    "# manifest: dsdt.aml\n"
                    "# TRUNCATED: table tree has 300 entries; only first 256 processed\n"
                )
            paths, notes = mod.corpus_table_paths(td)
            self.assertTrue(any("TRUNCATED marker" in n for n in notes), notes)
            self.assertTrue(mod.index_marked_truncated(dsdt))
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                rc = mod.cmd_corpus([td], [(0, 1, 0, 0)])
            self.assertEqual(rc, 1)
            self.assertIn("TRUNCATED", buf.getvalue())
            self.assertIn("FAIL", buf.getvalue())

    def test_anchor_cap_warns_without_refusing(self):
        mod = load_autoscan()
        old = mod.MAX_ANCHORS
        mod.MAX_ANCHORS = 1
        try:
            adr = b"\x08_ADR\x0c" + struct.pack("<I", 0x00010000)

            def sc(name):
                nb = b"\x5c\x2f\x03" + b"_SB_" + b"PCI0" + name.encode()
                return b"\x10" + pkg1(nb + adr)

            tbl = make_table(sc("PEG0") + sc("PEG1"))
            with tempfile.TemporaryDirectory() as td:
                p = os.path.join(td, "anchor_cap.aml")
                with open(p, "wb") as f:
                    f.write(tbl)
                scan = mod.TableScan(p)
                targets, notes, truncated = mod.classify_checked(
                    [scan], [(0, 1, 0, 0)])
                strong, weak, is_strong, warning = mod.gpu_anchor_scans_detailed(
                    [scan], [(0, 1, 0, 0)])
            self.assertFalse(truncated)
            self.assertEqual(len(strong), 1)
            self.assertTrue(is_strong)
            self.assertIsNotNone(warning)
            self.assertIn("MAX_ANCHORS", warning)
            self.assertTrue(any("MAX_ANCHORS" in n for n in notes), notes)
        finally:
            mod.MAX_ANCHORS = old

    def test_scan_methods_skips_false_methodop_in_body(self):
        mod = load_autoscan()
        # A literal MethodOp-shaped byte sequence inside a real Method body
        # must not become a second method (Q48 structural scanner).
        fake = method_bytes("FAKE", b"\x00\x00")
        tbl = make_table(method_bytes("METH", b"\xa4\x00" + fake))
        with tempfile.TemporaryDirectory() as td:
            p = os.path.join(td, "fake.dat")
            with open(p, "wb") as f:
                f.write(tbl)
            scan = mod.TableScan(p)
        self.assertEqual([m.name for m in scan.methods], ["METH"])

    def test_emit_descriptor_dedupes_and_reports(self):
        mod = load_autoscan()

        class FakeMethod:
            name = "_OFF"
            start = 40
            end = 44

        class FakeTable:
            sig = "SSDT"
            oem_tid = "DEDUP"
            sha = "11" * 32
            truncated = False
            methods_truncated = False

        targets = [
            {"table": 0, "method": FakeMethod(), "pr": "PXP_", "pick": 1},
            {"table": 0, "method": FakeMethod(), "pr": "PXP_", "pick": 1},
        ]
        err = io.StringIO()
        with tempfile.TemporaryDirectory() as td:
            out = os.path.join(td, "desc.txt")
            with contextlib.redirect_stderr(err):
                mod.emit_descriptor([FakeTable()], targets, out)
            with open(out, encoding="utf-8") as f:
                text = f.read()
        self.assertEqual(text.count("edit method _OFF parent PXP_ pick 1"), 1)
        self.assertIn("duplicate target", err.getvalue())
        self.assertIn("deduplicated 1", err.getvalue())

    def test_emit_descriptor_enforces_loader_edit_and_desc_caps(self):
        mod = load_autoscan()

        class FakeMethod:
            def __init__(self, name, start=40, end=44):
                self.name = name
                self.start = start
                self.end = end

        class FakeTable:
            sig = "SSDT"
            oem_tid = "CAPS"
            sha = "22" * 32
            truncated = False
            methods_truncated = False

        t = FakeTable()
        too_many = [
            {"table": 0, "method": FakeMethod(f"M{i:03d}"), "pr": "", "pick": 1}
            for i in range(mod.MAX_EDITS + 1)
        ]
        # Keep MAX_TARGETS out of the way when MAX_EDITS < MAX_TARGETS or
        # vice versa; this assertion is specifically the per-table edit cap.
        with mock.patch.object(mod, "MAX_TARGETS", mod.MAX_EDITS + 1):
            with self.assertRaises(SystemExit) as cm:
                mod.emit_descriptor([t], too_many, None)
        self.assertIn("MAX_EDITS", str(cm.exception))

        tables = []
        targets = []
        for i in range(mod.MAX_DESCS + 1):
            ft = FakeTable()
            ft.sha = f"{i:02x}" * 32
            tables.append(ft)
            targets.append(
                {"table": i, "method": FakeMethod("_OFF"), "pr": "", "pick": 1}
            )
        with self.assertRaises(SystemExit) as cm2:
            mod.emit_descriptor(tables, targets, None)
        self.assertIn("MAX_DESCS", str(cm2.exception))

        huge = {"table": 0, "method": FakeMethod("HUGE", 40, 40 + 1025), "pr": "", "pick": 1}
        with self.assertRaises(SystemExit) as cm3:
            mod.emit_descriptor([t], [huge], None)
        self.assertIn("MAX_EDIT_BYTES", str(cm3.exception))


class PatchGenCliTests(unittest.TestCase):
    def test_noop_method_requires_pick_or_explicit_all(self):
        body = method_bytes("_OFF", b"\xa4\x0a\x00") + method_bytes("_OFF", b"\xa4\x0a\x00")
        tbl = make_table(body)
        with tempfile.TemporaryDirectory() as td:
            aml = os.path.join(td, "two.aml")
            with open(aml, "wb") as f:
                f.write(tbl)
            base = [sys.executable, "-I", PATCH_GEN, "--aml", aml,
                    "--noop-method", "_OFF", "--no-iasl"]
            r = subprocess.run(base, capture_output=True, text=True, check=False)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("refusing (ambiguous)", r.stderr + r.stdout)
            self.assertIn("--all", r.stderr + r.stdout)

            r2 = subprocess.run(base + ["--all", "--pick", "1"],
                                capture_output=True, text=True, check=False)
            self.assertNotEqual(r2.returncode, 0)
            self.assertIn("mutually exclusive", r2.stderr + r2.stdout)

            r3 = subprocess.run(base + ["--pick", "1"],
                                capture_output=True, text=True, check=False)
            self.assertEqual(r3.returncode, 0, r3.stdout + r3.stderr)
            self.assertEqual(r3.stdout.count("edit "), 1)

            r4 = subprocess.run(base + ["--all"],
                                capture_output=True, text=True, check=False)
            self.assertEqual(r4.returncode, 0, r4.stdout + r4.stderr)
            self.assertEqual(r4.stdout.count("edit "), 2)

    def test_from_scan_dedupes_and_validates_fields(self):
        with tempfile.TemporaryDirectory() as td:
            sha = "ab" * 32
            dup = os.path.join(td, "dup.txt")
            with open(dup, "w", encoding="utf-8", newline="\n") as f:
                f.write(
                    "# tables 1 scanned\n"
                    f"TABLE DSDT TEST sha256 {sha} len=4096\n"
                    "CAND rule=a table 0 method _OFF pick 2 body 0x40..0x50 path \\_SB ev=PWRG\n"
                    "CAND rule=a table 0 method _OFF pick 2 body 0x40..0x50 path \\_SB ev=PWRG\n"
                    "# END tables 1 cands 2\n"
                )
            out = os.path.join(td, "desc.txt")
            r = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", dup, "--out", out],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            with open(out, encoding="utf-8") as f:
                text = f.read()
            self.assertEqual(text.count("edit method _OFF pick 2"), 1)
            self.assertIn("duplicate CAND", r.stderr)

            bads = [
                ("bad_rule", "CAND rule=z table 0 method _OFF pick 1 body 0x40..0x50 path \\_SB"),
                ("bad_parent", "CAND rule=a table 0 method _OFF parent PX pick 1 body 0x40..0x50 path \\_SB"),
                ("bad_lower_method", "CAND rule=a table 0 method _off pick 1 body 0x40..0x50 path \\_SB"),
                ("bad_lower_parent", "CAND rule=a table 0 method _OFF parent pxp_ pick 1 body 0x40..0x50 path \\_SB"),
                ("bad_body", "CAND rule=a table 0 method _OFF pick 1 body 0x50..0x40 path \\_SB"),
                ("header_body", "CAND rule=a table 0 method _OFF pick 1 body 0x20..0x30 path \\_SB"),
                ("huge_body", "CAND rule=a table 0 method _OFF pick 1 body 0x40..0x500 path \\_SB"),
            ]
            for label, cand in bads:
                p = os.path.join(td, label + ".txt")
                with open(p, "w", encoding="utf-8", newline="\n") as f:
                    f.write(
                        "# tables 1 scanned\n"
                        f"TABLE DSDT TEST sha256 {sha} len=4096\n{cand}\n"
                        "# END tables 1 cands 1\n"
                    )
                rb = subprocess.run(
                    [sys.executable, "-I", PATCH_GEN, "--from-scan", p],
                    capture_output=True, text=True, check=False,
                )
                self.assertNotEqual(rb.returncode, 0, label)
                self.assertIn("--from-scan:", rb.stderr + rb.stdout, label)


class AcpiHardeningQ83Q92Tests(unittest.TestCase):
    def _write(self, td, name, data):
        p = os.path.join(td, name)
        with open(p, "wb") as f:
            f.write(data)
        return p

    def test_q83a_q84b_method_adr_unresolved_call_fails_closed_with_note(self):
        mod = load_autoscan()
        body = b"\xa4" + b"UNKN" + b"\x0c" + struct.pack("<I", 0x00010000)
        meth = method_bytes("_ADR", body)
        sc_name = b"\x5c\x2f\x03" + b"_SB_" + b"PCI0" + b"PEG1"
        scope = b"\x10" + pkg1(sc_name + meth)
        tbl = make_table(scope)
        with tempfile.TemporaryDirectory() as td:
            p = self._write(td, "unresolved_adr.aml", tbl)
            scan = mod.TableScan(p)
        self.assertEqual(scan.adr_map(), {})
        self.assertEqual(scan.adr_method_failure_count, 1)
        self.assertIn("Dword", scan.adr_method_failure_first[1])
        targets, notes, truncated = mod.classify_checked(
            [scan], [(0, 1, 0, 0)])
        self.assertFalse(truncated, "Q84B must not refuse")
        self.assertEqual(targets, [])
        self.assertTrue(
            any("Method(_ADR) body parse failure" in n for n in notes), notes)

    def test_q85a_method_adr_resolved_call_arg_uses_shared_namespace(self):
        mod = load_autoscan()
        calm = b"\x14" + pkg1(b"CALM" + b"\x01" + b"\xa4\x68")
        adr_body = b"\xa4" + b"CALM" + b"\x0c" + struct.pack("<I", 0x00010000)
        adr = method_bytes("_ADR", adr_body)
        sc_name = b"\x5c\x2f\x03" + b"_SB_" + b"PCI0" + b"PEG1"
        scope = b"\x10" + pkg1(sc_name + calm + adr)
        tbl = make_table(scope)
        with tempfile.TemporaryDirectory() as td:
            p = self._write(td, "resolved_call_adr.aml", tbl)
            scan = mod.TableScan(p)
        self.assertEqual(scan.adr_map().get(("_SB_", "PCI0", "PEG1")),
                         {0x00010000})
        self.assertEqual(scan.adr_method_failure_count, 0)

    def test_q88a_empty_gpu_bdf_keeps_weak_observation(self):
        mod = load_autoscan()
        off_body = b"\x74\x0a\x02" + b"PGOF" + b"\x0a\x00"
        off = method_bytes("_OFF", off_body)
        pr = b"\x5b\x84" + pkg1(b"PXP_" + b"\x00" + b"\x00\x00" + off)
        sc_name = b"\x5c\x2f\x03" + b"_SB_" + b"PC00" + b"PEG0"
        scope = b"\x10" + pkg1(sc_name + pr)
        tbl = make_table(scope)
        with tempfile.TemporaryDirectory() as td:
            p = self._write(td, "weak_nogpu.aml", tbl)
            scan = mod.TableScan(p)
        targets, notes, truncated = mod.classify_checked([scan], [])
        self.assertFalse(truncated, notes)
        self.assertEqual(len(targets), 1, notes)
        self.assertTrue(targets[0].get("weak_anchor"))
        self.assertTrue(
            any("no GPU BDF supplied" in n and "observation only" in n
                for n in notes), notes)

    def test_q86b_emit_descriptor_and_from_scan_refuse_empty(self):
        mod = load_autoscan()

        class FakeTable:
            sig = "SSDT"
            oem_tid = "EMPTY"
            sha = "33" * 32
            truncated = False
            methods_truncated = False
            checksum_ok = True

        with self.assertRaises(SystemExit) as cm:
            mod.emit_descriptor([FakeTable()], [], None)
        self.assertIn("empty", str(cm.exception).lower())
        with tempfile.TemporaryDirectory() as td:
            out = os.path.join(td, "empty.txt")
            mod.emit_descriptor([FakeTable()], [], out, allow_empty=True)
            with open(out, encoding="utf-8") as f:
                text = f.read()
            self.assertIn("mode patch", text)
            self.assertNotIn("edit ", text)
            report = os.path.join(td, "empty_scan.txt")
            with open(report, "w", encoding="utf-8", newline="\n") as f:
                f.write(
                    "# tables 1 scanned\n"
                    f"TABLE DSDT TEST sha256 {'ab' * 32} len=4096\n"
                    "# END tables 1 cands 0\n"
                )
            r = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", report],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("empty", (r.stdout + r.stderr).lower())
            r2 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", report,
                 "--allow-empty"],
                capture_output=True, text=True, check=False)
            self.assertEqual(r2.returncode, 0, r2.stdout + r2.stderr)
            self.assertIn("mode patch", r2.stdout)
            self.assertNotIn("edit ", r2.stdout)

    def test_q87b_from_scan_gates_truncated_weak_and_surfaces_warn(self):
        sha = "ab" * 32
        base = (f"# tables 1 scanned\n"
                f"TABLE DSDT TEST sha256 {sha} len=4096\n"
                "CAND rule=a table 0 method _OFF pick 1 body 0x40..0x50 path \\_SB ev=PWRG\n")
        end = "# END tables 1 cands 1\n"
        with tempfile.TemporaryDirectory() as td:
            weak = os.path.join(td, "weak.txt")
            with open(weak, "w", encoding="utf-8", newline="\n") as f:
                f.write(base + "NOTE weak name-only anchors ['PEG0'] - "
                        "no scope _ADR matched the given BDF(s)\n" + end)
            r = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", weak],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("weak", r.stdout + r.stderr)
            r2 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", weak,
                 "--allow-weak"],
                capture_output=True, text=True, check=False)
            self.assertEqual(r2.returncode, 0, r2.stdout + r2.stderr)
            self.assertIn("edit method _OFF", r2.stdout)

            trunc = os.path.join(td, "trunc.txt")
            with open(trunc, "w", encoding="utf-8", newline="\n") as f:
                f.write(base + "NOTE table 0: method scan cap MAX_METHODS (8192) "
                        "reached - classification incomplete, targeting refused\n" + end)
            r3 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", trunc,
                 "--allow-empty"],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r3.returncode, 0)
            self.assertIn("incomplete", r3.stdout + r3.stderr)

            warn = os.path.join(td, "warn.txt")
            with open(warn, "w", encoding="utf-8", newline="\n") as f:
                f.write(base + "WARN HOTSWITCH: explicit _EJ* eject path "
                        "crosses rail-cut target(s)\\Foo - test only\n" + end)
            r4 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", warn],
                capture_output=True, text=True, check=False)
            self.assertEqual(r4.returncode, 0, r4.stdout + r4.stderr)
            self.assertIn("report warning", r4.stderr)
            self.assertIn("HOTSWITCH", r4.stderr)
            self.assertIn("edit method _OFF", r4.stdout)

    def test_q89a_patchgen_aml_refuses_bad_checksum_and_index_issues(self):
        with tempfile.TemporaryDirectory() as td:
            good = make_table(method_bytes("_OFF", b"\xa4\x0a\x00"))
            bad = bytearray(good)
            bad[9] ^= 0x01
            bad_path = self._write(td, "bad.aml", bytes(bad))
            r = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--aml", bad_path,
                 "--noop-method", "_OFF", "--no-iasl"],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("checksum BAD", r.stdout + r.stderr)

            dsdt = self._write(td, "dsdt.aml", good)
            idx = os.path.join(td, "index.txt")
            with open(idx, "w", encoding="utf-8", newline="\n") as f:
                f.write("# manifest: dsdt.aml\n"
                        "# TRUNCATED: total cap MAX_TOTAL reached\n")
            r2 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--aml", dsdt,
                 "--list"],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r2.returncode, 0)
            self.assertIn("dump index issue", r2.stdout + r2.stderr)

            with open(idx, "w", encoding="utf-8", newline="\n") as f:
                f.write("# manifest: dsdt.aml\n")
            other = self._write(td, "ssdt-00.aml", good)
            r3 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--aml", other, "--list"],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r3.returncode, 0)
            self.assertIn("not listed in dump index manifest",
                          r3.stdout + r3.stderr)

    def test_q91a_q92b_index_issues_and_dump_failed_handling(self):
        mod = load_autoscan()
        good = make_table(method_bytes("_OFF", b"\xa4\x0a\x00"))
        with tempfile.TemporaryDirectory() as td:
            dsdt = self._write(td, "dsdt.aml", good)
            idx = os.path.join(td, "index.txt")
            with open(idx, "w", encoding="utf-8", newline="\n") as f:
                f.write("# DUMP-FAILED: no RSDP in the config table\n")
            issues = mod.index_dump_issues(dsdt)
            self.assertTrue(any(k == "dump_failed" for k, _ in issues), issues)
            paths, notes = mod.corpus_table_paths(td)
            self.assertEqual(paths, [])
            self.assertTrue(any("DUMP-FAILED" in n for n in notes), notes)
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                rc = mod.cmd_corpus([td], [(0, 1, 0, 0)])
            self.assertEqual(rc, 1)
            self.assertIn("FAIL", buf.getvalue())

            # Q92B: STALE and manifest-missing refuse --aml --emit-descriptor,
            # while STALE-UNKNOWN is only a warning.
            stale_path = self._write(td, "ssdt-00.aml", good)
            with open(idx, "w", encoding="utf-8", newline="\n") as f:
                f.write("# manifest: dsdt.aml\n"
                        "# STALE ssdt-00.aml (delete failed - do not use)\n")
            issues2 = mod.index_dump_issues(stale_path)
            self.assertTrue(any(k == "stale" for k, _ in issues2), issues2)
            out = os.path.join(td, "desc.txt")
            r = subprocess.run(
                [sys.executable, TOOL, "--aml", stale_path,
                 "--emit-descriptor", out],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("stale", (r.stdout + r.stderr).lower())

            missing = self._write(td, "ssdt-01.aml", good)
            issues3 = mod.index_dump_issues(missing)
            self.assertTrue(any(k == "manifest_missing" for k, _ in issues3),
                            issues3)
            r2 = subprocess.run(
                [sys.executable, TOOL, "--aml", missing,
                 "--emit-descriptor", out],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r2.returncode, 0)
            self.assertIn("manifest_missing", r2.stdout + r2.stderr)

            with open(idx, "w", encoding="utf-8", newline="\n") as f:
                f.write("# manifest: dsdt.aml\n"
                        "# STALE-UNKNOWN: directory enumeration failed\n")
            issues4 = mod.index_dump_issues(dsdt)
            self.assertTrue(any(k == "stale_unknown" for k, _ in issues4),
                            issues4)
            r3 = subprocess.run(
                [sys.executable, TOOL, "--aml", dsdt, "--gpu", "01:00.0",
                 "--emit-descriptor", out, "--allow-empty"],
                capture_output=True, text=True, check=False)
            self.assertEqual(r3.returncode, 0, r3.stdout + r3.stderr)
            self.assertIn("STALE-UNKNOWN", r3.stdout)


class G614JvAcpiTests(unittest.TestCase):
    RAW = os.path.join(
        ROOT, "..", "docs", "evidence", "ad107-28e0-hotswitch-acpi-1215", "raw"
    )
    REPORT = os.path.join(
        ROOT, "..", "docs", "evidence", "ad107-28e0-hibernate-acpi-1215", "acpi-scan.txt"
    )
    DESCRIPTOR = os.path.join(
        ROOT, "..", "docs", "evidence", "ad107-28e0-hibernate-acpi-1215", "tx-acpi-patch.txt"
    )

    def test_g614jv_patched_set_is_idempotent_and_not_cap_truncated(self):
        mod = load_autoscan()
        names = sorted(
            f for f in os.listdir(self.RAW)
            if f.lower().endswith(".dat")
            and (f.lower().startswith("dsdt") or f.lower().startswith("ssdt"))
        )
        self.assertEqual(len(names), 19)
        tables = [mod.TableScan(os.path.join(self.RAW, n)) for n in names]
        self.assertFalse(any(t.truncated or t.methods_truncated for t in tables))
        targets, notes, truncated = mod.classify_checked(tables, [(0, 1, 0, 0)])
        self.assertFalse(truncated)
        self.assertEqual(targets, [])
        self.assertTrue(
            any("SKIP neutralized" in n and "_OFF" in n and "0x74fe" in n for n in notes),
            notes,
        )
        self.assertTrue(
            any("SKIP neutralized" in n and "GC6I" in n and "0x5ce1" in n for n in notes),
            notes,
        )

    def test_from_scan_reproduces_tracked_g614jv_descriptor(self):
        with tempfile.TemporaryDirectory() as td:
            out = os.path.join(td, "desc.txt")
            r = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", self.REPORT,
                 "--allow-legacy-report", "--out", out],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            with open(out, encoding="utf-8", newline="") as f:
                got = f.read()
            with open(self.DESCRIPTOR, encoding="utf-8", newline="") as f:
                want = f.read()
            self.assertEqual(got, want)


class AcpiPatchGenFromScan(unittest.TestCase):
    def test_from_scan_requires_pick_and_valid_table_index(self):
        with tempfile.TemporaryDirectory() as td:
            sha = "ab" * 32
            good = os.path.join(td, "good.txt")
            with open(good, "w", encoding="utf-8", newline="\n") as f:
                f.write(
                    "# tables 1 scanned\n"
                    f"TABLE DSDT A M I sha256 {sha} len=4096\n"
                    "CAND rule=a table 0 method _OFF pick 6 body 0x40..0x50 path \\_SB ev=PWRG\n"
                    "# END tables 1 cands 1\n"
                )
            out = os.path.join(td, "desc.txt")
            r = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", good, "--out", out],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            with open(out, encoding="utf-8") as f:
                text = f.read()
            self.assertIn("table DSDT A M I", text)
            self.assertIn("edit method _OFF pick 6", text)

            missing_pick = os.path.join(td, "missing_pick.txt")
            with open(missing_pick, "w", encoding="utf-8", newline="\n") as f:
                f.write(
                    "# tables 1 scanned\n"
                    f"TABLE DSDT TEST sha256 {sha} len=4096\n"
                    "CAND rule=a table 0 method _OFF body 0x40..0x50 path \\_SB ev=PWRG\n"
                    "# END tables 1 cands 1\n"
                )
            r2 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", missing_pick],
                capture_output=True, text=True, check=False,
            )
            self.assertNotEqual(r2.returncode, 0)
            self.assertIn("missing pick", r2.stdout + r2.stderr)

            bad_index = os.path.join(td, "bad_index.txt")
            with open(bad_index, "w", encoding="utf-8", newline="\n") as f:
                f.write(
                    "# tables 1 scanned\n"
                    f"TABLE DSDT TEST sha256 {sha} len=4096\n"
                    "CAND rule=a table 3 method _OFF pick 1 body 0x40..0x50 path \\_SB ev=PWRG\n"
                    "# END tables 1 cands 1\n"
                )
            r3 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", bad_index],
                capture_output=True, text=True, check=False,
            )
            self.assertNotEqual(r3.returncode, 0)
            self.assertIn("out of range", r3.stdout + r3.stderr)

            refused = os.path.join(td, "refused.txt")
            with open(refused, "w", encoding="utf-8", newline="\n") as f:
                f.write(
                    "# tables 2 scanned\n"
                    "TABLE ????  sha256 SCAN-REFUSED len=16\n"
                    f"TABLE SSDT TEST sha256 {sha} len=4096\n"
                    "CAND rule=a table 1 method _OFF pick 1 body 0x40..0x50 path \\_SB ev=PWRG\n"
                    "# END tables 2 cands 1\n"
                )
            out2 = os.path.join(td, "desc2.txt")
            r4 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", refused, "--out", out2],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(r4.returncode, 0, r4.stdout + r4.stderr)
            with open(out2, encoding="utf-8") as f:
                self.assertIn("table SSDT TEST", f.read())
            bad_target = os.path.join(td, "bad_refused.txt")
            with open(bad_target, "w", encoding="utf-8", newline="\n") as f:
                f.write(
                    "# tables 2 scanned\n"
                    "TABLE ????  sha256 SCAN-REFUSED len=16\n"
                    f"TABLE SSDT TEST sha256 {sha} len=4096\n"
                    "CAND rule=a table 0 method _OFF pick 1 body 0x40..0x50 path \\_SB ev=PWRG\n"
                    "# END tables 2 cands 1\n"
                )
            r5 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", bad_target],
                capture_output=True, text=True, check=False,
            )
            self.assertNotEqual(r5.returncode, 0)
            self.assertIn("SCAN-REFUSED", r5.stdout + r5.stderr)


class AcpiHardeningQ93Q104Tests(unittest.TestCase):
    def _write_bytes(self, td, name, data):
        p = os.path.join(td, name)
        with open(p, "wb") as f:
            f.write(data)
        return p

    def _write_text(self, td, name, text):
        p = os.path.join(td, name)
        with open(p, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        return p

    @staticmethod
    def _report(body, tables=1, cands=1):
        return f"# tables {tables} scanned\n{body}# END tables {tables} cands {cands}\n"

    @staticmethod
    def _table_with_meta(body, tid=b"TB01    ", sig=b"SSDT"):
        h = bytearray(sig + struct.pack("<I", 36 + len(body)))
        h += bytes([2, 0]) + b"TEST  " + tid + struct.pack("<I", 1)
        h += b"INTL" + struct.pack("<I", 0) + body
        h[9] = 0
        h[9] = (-sum(h)) & 0xFF
        return bytes(h)

    @staticmethod
    def _scope_with_adr(body):
        meth = method_bytes("_ADR", body)
        name = b"\x5c\x2f\x03" + b"_SB_" + b"PCI0" + b"PEG1"
        return b"\x10" + pkg1(name + meth)

    def test_q96_structural_buffer_and_varpackage_dwords_do_not_anchor(self):
        mod = load_autoscan()
        cases = [
            # Return(Buffer(BufferSize=0x10000){0x00})
            b"\xa4\x11" + pkg1(b"\x0c" + struct.pack("<I", 0x00010000) + b"\x00"),
            # Return(VarPackage(NumElements=0x10000){})
            b"\xa4\x13" + pkg1(b"\x0c" + struct.pack("<I", 0x00010000)),
        ]
        with tempfile.TemporaryDirectory() as td:
            for idx, body in enumerate(cases):
                tbl = make_table(self._scope_with_adr(body))
                p = self._write_bytes(td, f"structural{idx}.aml", tbl)
                scan = mod.TableScan(p)
                vals = set().union(*scan.adr_map().values()) if scan.adr_map() else set()
                self.assertNotIn(0x00010000, vals, f"case {idx}: {scan.adr_map()}")
                self.assertEqual(scan.adr_method_failure_count, 0)
                targets, notes, truncated = mod.classify_checked(
                    [scan], [(0, 1, 0, 0)])
                self.assertFalse(truncated, notes)
                self.assertEqual(targets, [], notes)

            # A real returned Dword constant still anchors.
            good = make_table(self._scope_with_adr(
                b"\xa4\x0c" + struct.pack("<I", 0x00010000)))
            p = self._write_bytes(td, "real.aml", good)
            scan = mod.TableScan(p)
            self.assertEqual(scan.adr_map().get(("_SB_", "PCI0", "PEG1")),
                             {0x00010000})
            self.assertEqual(scan.adr_method_failure_count, 0)

    def test_q95b_anchor_cap_advisory_note_does_not_refuse_from_scan(self):
        sha = "ab" * 32
        body = (
            f"TABLE DSDT TEST sha256 {sha} len=4096\n"
            "CAND rule=a table 0 method _OFF pick 1 body 0x40..0x50 path \\_SB ev=PWRG\n"
            "NOTE WARNING: GPU anchor path cap MAX_ANCHORS (256) reached - "
            "extra strong anchor paths omitted; classification continues (may be incomplete)\n"
        )
        with tempfile.TemporaryDirectory() as td:
            rep = self._write_text(td, "cap.txt", self._report(body))
            r = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", rep],
                capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            self.assertIn("edit method _OFF", r.stdout)
            self.assertIn("may be incomplete", r.stderr)

    def test_q97a_report_framing_end_trailer_and_legacy_override(self):
        sha = "ab" * 32
        body = (f"TABLE DSDT TEST sha256 {sha} len=4096\n"
                "CAND rule=a table 0 method _OFF pick 1 body 0x40..0x50 path \\_SB\n")
        with tempfile.TemporaryDirectory() as td:
            old = self._write_text(td, "old.txt",
                                   f"# tables 1 scanned\n{body}")
            r = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", old],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("missing '# END", r.stdout + r.stderr)
            r2 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", old,
                 "--allow-legacy-report"],
                capture_output=True, text=True, check=False)
            self.assertEqual(r2.returncode, 0, r2.stdout + r2.stderr)
            self.assertIn("edit method _OFF", r2.stdout)

            bad_hdr = self._write_text(
                td, "bad_hdr.txt",
                "# tables 2 scanned\n" + body + "# END tables 1 cands 1\n")
            r3 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", bad_hdr],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r3.returncode, 0)
            self.assertIn("header says 2 tables", r3.stdout + r3.stderr)

            trailing = self._write_text(
                td, "trailing.txt",
                self._report(body) + "NOTE after end\n")
            r4 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", trailing],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r4.returncode, 0)
            self.assertIn("not the final line", r4.stdout + r4.stderr)

            bad_cands = self._write_text(
                td, "bad_cands.txt",
                self._report(body).replace("# END tables 1 cands 1",
                                           "# END tables 1 cands 2"))
            r5 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", bad_cands],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r5.returncode, 0)
            self.assertIn("disagrees with 1 CAND", r5.stdout + r5.stderr)

    def test_q98_control_char_metadata_rejected(self):
        mod = load_autoscan()
        body = method_bytes("_OFF", b"\xa4\x00")
        bad_tid = self._table_with_meta(body, tid=b"X\nNOTE  ")
        with tempfile.TemporaryDirectory() as td:
            p = self._write_bytes(td, "bad_tid.aml", bad_tid)
            with self.assertRaises(SystemExit) as cm:
                mod.TableScan(p)
            self.assertIn("control/non-printable", str(cm.exception))
            r = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--aml", p, "--list"],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("control/non-printable", r.stdout + r.stderr)

            # A raw from-scan TABLE line carrying a control byte is refused.
            sha = "ab" * 32
            rep = self._write_text(
                td, "bad_meta.txt",
                self._report(f"TABLE SSDT X\x01Y sha256 {sha} len=4096\n"
                             "CAND rule=a table 0 method _OFF pick 1 body 0x40..0x50 path \\_SB\n"))
            r2 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", rep],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r2.returncode, 0)
            self.assertIn("control/non-printable", r2.stdout + r2.stderr)

            # Autoscan emitter also refuses a fake table with control metadata.
            class BadTable:
                sig = "SSDT"
                oem_tid = "X\nY"
                sha = "11" * 32
                truncated = False
                methods_truncated = False
            with self.assertRaises(SystemExit) as cm2:
                mod.emit_descriptor([BadTable()], [], None, allow_empty=True)
            self.assertIn("control/non-printable", str(cm2.exception))

    def test_q99_index_unreadable_and_empty_manifest_fail_closed(self):
        mod = load_autoscan()
        good = make_table(method_bytes("_OFF", b"\xa4\x00"))
        with tempfile.TemporaryDirectory() as td:
            dsdt = self._write_bytes(td, "dsdt.aml", good)
            idx = self._write_text(
                td, "index.txt",
                "# ACPI table dump\n"
                "# BOOT-LOCAL manifest (only listed table files belong to this dump):\n")
            issues = mod.index_dump_issues(dsdt)
            self.assertTrue(any(k == "manifest_missing" for k, _ in issues), issues)
            paths, notes = mod.corpus_table_paths(td)
            self.assertEqual(paths, [])
            self.assertTrue(any("not in dump manifest" in n for n in notes), notes)
            r = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--aml", dsdt, "--list"],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("not listed in dump index manifest", r.stdout + r.stderr)

            # Unreadable index must not fall back to a blind glob.
            real_open = open
            def deny_index(path, *a, **kw):
                if os.path.basename(str(path)) == "index.txt":
                    raise OSError("denied")
                return real_open(path, *a, **kw)
            with mock.patch("builtins.open", side_effect=deny_index):
                issues_u = mod.index_dump_issues(dsdt)
                self.assertTrue(any(k == "unreadable" for k, _ in issues_u), issues_u)
                paths2, notes2 = mod.corpus_table_paths(td)
                self.assertEqual(paths2, [])
                self.assertTrue(any("index unreadable" in n for n in notes2), notes2)
                spec = importlib.util.spec_from_file_location(
                    "acpi_patch_gen_q99", PATCH_GEN)
                pg = importlib.util.module_from_spec(spec)
                spec.loader.exec_module(pg)
                self.assertTrue(any("index unreadable" in x
                                    for x in pg._dump_index_issues(dsdt)))

            # Legacy index without manifest section: allowed with a warning.
            with open(idx, "w", encoding="utf-8", newline="\n") as f:
                f.write("# old ACPI table dump index without manifest\n")
            issues_l = mod.index_dump_issues(dsdt)
            self.assertTrue(any(k == "legacy_index" for k, _ in issues_l), issues_l)
            paths3, notes3 = mod.corpus_table_paths(td)
            self.assertEqual(paths3, [dsdt])
            self.assertTrue(any("legacy index" in n for n in notes3), notes3)

    def test_q101b_rules_unknown_warns_and_continues(self):
        sha = "ab" * 32
        body = (
            f"TABLE DSDT TEST sha256 {sha} len=4096\n"
            "CAND rule=a table 0 method _OFF pick 1 body 0x40..0x50 path \\_SB\n"
            "CAND rule=b table 0 method POFF pick 1 body 0x50..0x60 path \\_SB\n"
        )
        with tempfile.TemporaryDirectory() as td:
            rep = self._write_text(td, "rules.txt", self._report(body, 1, 2))
            r = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", rep,
                 "--rules", "a,x"],
                capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            self.assertIn("ignoring unknown rule token 'x'", r.stderr)
            self.assertIn("edit method _OFF", r.stdout)
            self.assertNotIn("edit method POFF", r.stdout)

            r2 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", rep,
                 "--rules", "x"],
                capture_output=True, text=True, check=False)
            self.assertNotEqual(r2.returncode, 0)
            self.assertIn("no valid rule tokens", r2.stdout + r2.stderr)

            r3 = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", rep,
                 "--rules", "a,"],
                capture_output=True, text=True, check=False)
            self.assertEqual(r3.returncode, 0, r3.stdout + r3.stderr)
            self.assertIn("edit method _OFF", r3.stdout)

    def test_q102_table_sha256_keyword_in_oem_id(self):
        sha = "ab" * 32
        body = (
            f"TABLE SSDT sha256 sha256 {sha} len=4096\n"
            "CAND rule=a table 0 method _OFF pick 1 body 0x40..0x50 path \\_SB\n"
        )
        with tempfile.TemporaryDirectory() as td:
            rep = self._write_text(td, "sha_tid.txt", self._report(body))
            r = subprocess.run(
                [sys.executable, "-I", PATCH_GEN, "--from-scan", rep],
                capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            self.assertIn("table SSDT sha256", r.stdout)
            self.assertIn("edit method _OFF", r.stdout)

    def test_q103_duplicate_table_sha_fails_corpus(self):
        mod = load_autoscan()
        tbl = make_table(method_bytes("_OFF", b"\xa4\x00"))
        with tempfile.TemporaryDirectory() as td:
            self._write_bytes(td, "dsdt.aml", tbl)
            self._write_bytes(td, "ssdt-00.aml", tbl)
            self._write_text(
                td, "index.txt",
                "# BOOT-LOCAL manifest (only listed table files belong to this dump):\n"
                "# manifest: dsdt.aml\n"
                "# manifest: ssdt-00.aml\n")
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                rc = mod.cmd_corpus([td], [(0, 1, 0, 0)])
            out = buf.getvalue()
            self.assertEqual(rc, 1, out)
            self.assertIn("duplicate table SHA256", out)
            self.assertIn("FAIL", out)

    def test_q104b_max_targets_keeps_live_targets(self):
        mod = load_autoscan()
        def scope_pr(port, prname):
            adr = b"\x08_ADR\x0c" + struct.pack("<I", 0x00010000)
            off = method_bytes("_OFF", b"\xa4\x0a\x00")
            pr = b"\x5b\x84" + pkg1(prname.encode() + b"\x00" + b"\x00\x00" + off)
            name = b"\x5c\x2f\x03" + b"_SB_" + b"PCI0" + port.encode()
            return b"\x10" + pkg1(name + adr + pr)
        tbl = make_table(scope_pr("PEG0", "PXP0") + scope_pr("PEG1", "PXP1"))
        with tempfile.TemporaryDirectory() as td:
            p = self._write_bytes(td, "two.aml", tbl)
            scan = mod.TableScan(p)
        old = mod.MAX_TARGETS
        mod.MAX_TARGETS = 1
        try:
            targets, notes, truncated = mod.classify_checked(
                [scan], [(0, 1, 0, 0)])
        finally:
            mod.MAX_TARGETS = old
        self.assertTrue(truncated, notes)
        self.assertEqual(len(targets), 2, notes)
        self.assertTrue(any("MAX_TARGETS" in n for n in notes), notes)


class RootPortDeviceNumberAnchorTests(unittest.TestCase):
    """Issue #409: root ports whose _ADR is device N / function != 0
    (HP Victus: _SB.PCI0.GPP0._ADR = 0x00010001 for GPU bus 1). The
    fallback must stay fail-closed on ambiguity / markerless / composite
    multi-_ADR scopes; these fixtures model the HP table layout."""

    def _scope(self, segs, body):
        name = (b"\x5c\x2f" + bytes([len(segs)])
                + b"".join(s.encode() for s in segs))
        return b"\x10" + pkg1(name + body)

    def _adr(self, val):
        return b"\x08_ADR\x0c" + struct.pack("<I", val)

    def _device(self, name, body=b""):
        return b"\x5b\x82" + pkg1(name.encode() + body)

    def _pr(self, name, evidence=b"DL23"):
        off = method_bytes("_OFF", b"\x74\x0a\x02" + evidence + b"\x0a\x00")
        return b"\x5b\x84" + pkg1(name.encode() + b"\x00" + b"\x00\x00" + off)

    def _scan(self, mod, body):
        tbl = make_table(body)
        with tempfile.TemporaryDirectory() as td:
            p = os.path.join(td, "rootport_adr.aml")
            with open(p, "wb") as f:
                f.write(tbl)
            return mod.TableScan(p)

    def _hp_like_body(self):
        body = b""
        # _SB.PCI0.GPP0: device 1, function 1 (HP Victus _ADR=0x00010001),
        # with PEGP graphics endpoint (Name(_ADR, Zero) + _DOD) and PG00.
        body += self._scope(["_SB_", "PCI0", "GPP0"], self._adr(0x00010001))
        pegp = self._device(
            "PEGP", b"\x08_ADR\x00" + method_bytes("_DOD", b"\xa4\x00"))
        body += self._scope(["_SB_", "PCI0", "GPP0"], pegp)
        body += self._scope(["_SB_", "PCI0", "GPP0"], self._pr("PG00"))
        # Sibling functions of composite device 1: GPP1..GPP4 = functions
        # 2..5, each with its own PowerResource that must NOT be anchored.
        for idx, fn in enumerate((2, 3, 4, 5), start=1):
            body += self._scope(["_SB_", "PCI0", f"GPP{idx}"],
                                self._adr(0x00010000 | fn))
            body += self._scope(["_SB_", "PCI0", f"GPP{idx}"],
                                self._pr(f"P{idx}PR"))
        return body

    def test_function1_root_port_anchors_via_device_number(self):
        mod = load_autoscan()
        scan = self._scan(mod, self._hp_like_body())
        strong, weak, is_strong, warning = mod.gpu_anchor_scans_detailed(
            [scan], [(0, 1, 0, 0)])
        self.assertTrue(is_strong)
        self.assertEqual(strong, {("_SB_", "PCI0", "GPP0")})
        self.assertEqual(weak, ())
        self.assertIsNone(warning)
        targets, notes, truncated = mod.classify_checked(
            [scan], [(0, 1, 0, 0)])
        self.assertFalse(truncated, notes)
        self.assertEqual(
            [(t["rule"], t["pr"], t["method"].name) for t in targets],
            [("a", "PG00", "_OFF")], notes)

    def test_exact_function0_match_still_wins_over_fallback(self):
        mod = load_autoscan()
        body = self._scope(["_SB_", "PCI0", "PEG0"],
                           self._adr(0x00010000) + self._pr("PXP0"))
        body += self._scope(["_SB_", "PCI0", "GPP0"],
                            self._adr(0x00010001)
                            + self._device("PEGP", b"\x08_ADR\x00"))
        body += self._scope(["_SB_", "PCI0", "GPP0"], self._pr("PG00"))
        scan = self._scan(mod, body)
        strong, _weak, is_strong, warning = mod.gpu_anchor_scans_detailed(
            [scan], [(0, 1, 0, 0)])
        self.assertTrue(is_strong)
        self.assertEqual(strong, {("_SB_", "PCI0", "PEG0")})
        self.assertIsNone(warning)
        targets, notes, truncated = mod.classify_checked(
            [scan], [(0, 1, 0, 0)])
        self.assertFalse(truncated, notes)
        self.assertEqual([(t["pr"], t["method"].name) for t in targets],
                         [("PXP0", "_OFF")], notes)

    def test_placeholder_function0_does_not_block_gpu_marked_fallback(self):
        # Issue #507: Insyde placeholder SSDT defines P010 with _ADR=0x00010000
        # and _STA only (no PowerResource, Method, or GPU marker). Real root
        # port GPP0 (_ADR=0x00010001) has cross-table PEGP in another SSDT.
        mod = load_autoscan()
        dsdt = make_table(
            self._scope(["_SB_", "PCI0", "GPP0"], self._adr(0x00010001))
        )
        ssdt_gpu = make_table(
            self._scope(
                ["_SB_", "PCI0", "GPP0"],
                self._device("PEGP", b"\x08_ADR\x00") + self._pr("PG00"),
            )
        )
        ssdt_stub = make_table(
            self._scope(
                ["_SB_", "PCI0"],
                self._device("P010", self._adr(0x00010000) + b"\x08_STA\x0a\x0f"),
            )
        )
        with tempfile.TemporaryDirectory() as td:
            scans = []
            for name, blob in (
                ("dsdt.aml", dsdt),
                ("ssdt-04.aml", ssdt_gpu),
                ("ssdt-07.aml", ssdt_stub),
            ):
                p = os.path.join(td, name)
                with open(p, "wb") as f:
                    f.write(blob)
                scans.append(mod.TableScan(p))
        strong, weak, is_strong, warning = mod.gpu_anchor_scans_detailed(
            scans, [(0, 1, 0, 0)])
        self.assertTrue(is_strong)
        self.assertEqual(strong, {("_SB_", "PCI0", "GPP0")})
        self.assertEqual(weak, ())
        self.assertIsNone(warning)
        targets, notes, truncated = mod.classify_checked(
            scans, [(0, 1, 0, 0)])
        self.assertFalse(truncated, notes)
        self.assertEqual([(t["pr"], t["method"].name) for t in targets],
                         [("PG00", "_OFF")], notes)

    def test_placeholder_function0_keeps_exact_when_fallback_ambiguous(self):
        mod = load_autoscan()
        body = self._scope(
            ["_SB_", "PCI0"],
            self._device("P010", self._adr(0x00010000) + b"\x08_STA\x0a\x0f"),
        )
        body += self._scope(["_SB_", "PCI0", "GPP0"],
                            self._adr(0x00010001)
                            + self._device("PEGP", b"\x08_ADR\x00"))
        body += self._scope(["_SB_", "PCI0", "GPP1"],
                            self._adr(0x00010002)
                            + self._device("PEGP", b"\x08_ADR\x00"))
        scan = self._scan(mod, body)
        strong, _weak, is_strong, warning = mod.gpu_anchor_scans_detailed(
            [scan], [(0, 1, 0, 0)])
        self.assertTrue(is_strong)
        self.assertEqual(strong, {("_SB_", "PCI0", "P010")})
        self.assertIsNone(warning)

    def test_placeholder_function0_keeps_exact_when_no_marked_fallback(self):
        mod = load_autoscan()
        body = self._scope(
            ["_SB_", "PCI0"],
            self._device("P010", self._adr(0x00010000) + b"\x08_STA\x0a\x0f"),
        )
        scan = self._scan(mod, body)
        strong, _weak, is_strong, warning = mod.gpu_anchor_scans_detailed(
            [scan], [(0, 1, 0, 0)])
        self.assertTrue(is_strong)
        self.assertEqual(strong, {("_SB_", "PCI0", "P010")})
        self.assertIsNone(warning)

    def test_device_number_ambiguous_candidates_refuse_fail_closed(self):
        mod = load_autoscan()
        body = self._scope(["_SB_", "PCI0", "GPP0"],
                           self._adr(0x00010001)
                           + self._device("PEGP", b"\x08_ADR\x00"))
        body += self._scope(["_SB_", "PCI0", "GPP0"], self._pr("PG00"))
        body += self._scope(["_SB_", "PCI0", "GPP1"],
                            self._adr(0x00010002)
                            + self._device("PEGP", b"\x08_ADR\x00"))
        body += self._scope(["_SB_", "PCI0", "GPP1"], self._pr("PG01"))
        scan = self._scan(mod, body)
        strong, weak, is_strong, warning = mod.gpu_anchor_scans_detailed(
            [scan], [(0, 1, 0, 0)])
        self.assertFalse(is_strong)
        self.assertFalse(strong)
        self.assertFalse(weak)
        self.assertIsNotNone(warning)
        self.assertIn("ambiguous", warning)
        self.assertIn("fail-closed", warning)
        self.assertIn("GPP0", warning)
        self.assertIn("GPP1", warning)
        targets, notes, truncated = mod.classify_checked(
            [scan], [(0, 1, 0, 0)])
        self.assertFalse(truncated, notes)
        self.assertEqual(targets, [], notes)
        self.assertTrue(any("WARNING:" in n and "ambiguous" in n
                            for n in notes), notes)
        self.assertTrue(any("no GPU anchor" in n for n in notes), notes)

    def test_device_number_markerless_candidates_refuse(self):
        mod = load_autoscan()
        body = self._scope(["_SB_", "PCI0", "GPP0"],
                           self._adr(0x00010001) + self._pr("PG00"))
        body += self._scope(["_SB_", "PCI0", "GPP1"],
                            self._adr(0x00010002) + self._pr("PG01"))
        scan = self._scan(mod, body)
        strong, _weak, is_strong, warning = mod.gpu_anchor_scans_detailed(
            [scan], [(0, 1, 0, 0)])
        self.assertFalse(is_strong)
        self.assertFalse(strong)
        self.assertIsNotNone(warning)
        self.assertIn("none carries a GPU marker", warning)
        self.assertIn("fail-closed", warning)
        targets, notes, truncated = mod.classify_checked(
            [scan], [(0, 1, 0, 0)])
        self.assertFalse(truncated, notes)
        self.assertEqual(targets, [], notes)
        self.assertTrue(any("WARNING:" in n and "GPU marker" in n
                            for n in notes), notes)
        self.assertTrue(any("no GPU anchor" in n for n in notes), notes)

    def test_multi_adr_values_on_one_scope_never_anchor(self):
        mod = load_autoscan()
        # Composite root-bridge-like scope (Y9000K PC00 pattern): two
        # _ADR values on one scope, even with a PEGP descendant, must not
        # be device-number anchored as a GPU root port.
        body = self._scope(["_SB_", "PC00"],
                           self._adr(0x00010002) + self._adr(0x00020000)
                           + self._device("PEGP", b"\x08_ADR\x00"))
        body += self._scope(["_SB_", "PC00"], self._pr("PX00"))
        scan = self._scan(mod, body)
        strong, _weak, is_strong, warning = mod.gpu_anchor_scans_detailed(
            [scan], [(0, 1, 0, 0)])
        self.assertFalse(is_strong)
        self.assertFalse(strong)
        self.assertIsNotNone(warning)
        self.assertIn("multiple _ADR values", warning)
        self.assertIn("fail-closed", warning)
        targets, notes, truncated = mod.classify_checked(
            [scan], [(0, 1, 0, 0)])
        self.assertFalse(truncated, notes)
        self.assertEqual(targets, [], notes)
        self.assertTrue(any("multiple _ADR values" in n for n in notes), notes)

    def test_method_adr_function1_and_dod_marker_anchor(self):
        mod = load_autoscan()
        adr_m = method_bytes("_ADR", b"\xa4\x0c" + struct.pack("<I", 0x00010001))
        body = self._scope(["_SB_", "PCI0", "GPP0"],
                           adr_m + method_bytes("_DOD", b"\xa4\x00"))
        body += self._scope(["_SB_", "PCI0", "GPP0"], self._pr("PG00"))
        scan = self._scan(mod, body)
        strong, _weak, is_strong, warning = mod.gpu_anchor_scans_detailed(
            [scan], [(0, 1, 0, 0)])
        self.assertTrue(is_strong)
        self.assertEqual(strong, {("_SB_", "PCI0", "GPP0")})
        self.assertIsNone(warning)
        targets, notes, truncated = mod.classify_checked(
            [scan], [(0, 1, 0, 0)])
        self.assertFalse(truncated, notes)
        self.assertEqual([(t["pr"], t["method"].name) for t in targets],
                         [("PG00", "_OFF")], notes)


if __name__ == "__main__":
    unittest.main()


class RuleCCallerParseIsolationTests(unittest.TestCase):
    def _scope_abs(self, segs, body):
        if len(segs) == 1:
            name = segs[0].encode()
        else:
            name = (b"\x5c\x2f" + bytes([len(segs)])
                    + b"".join(s.encode() for s in segs))
        return b"\x10" + pkg1(name + body)

    def _build(self, with_good_caller):
        gc6i = method_bytes(
            "GC6I",
            b"\x74\x0a\x02VGC6\x0a\x00",
        )
        caller = method_bytes("NVJT", b"GC6I\x0a\x00")
        bad = method_bytes("BADX", b"\x0dGC6I\x00\x02")
        adr = b"\x08_ADR\x0c" + struct.pack("<I", 0x00010000)
        peg1 = self._scope_abs(
            ["_SB_", "PC00", "PEG1"],
            adr + (self._scope_abs(["PEGP"], caller) if with_good_caller else b""),
        )
        bad_scope = self._scope_abs(["_SB_", "PC00", "PEG1"], bad)
        root_gc6i = self._scope_abs(["_SB_", "PC00"], gc6i)
        return make_table(peg1 + bad_scope + root_gc6i)

    def _classify(self, tbl):
        mod = load_autoscan()
        with tempfile.TemporaryDirectory() as td:
            p = os.path.join(td, "rulec.aml")
            with open(p, "wb") as f:
                f.write(tbl)
            scan = mod.TableScan(p)
            return mod.classify_checked([scan], [(0, 1, 0, 0)])

    def test_parse_failure_tolerated_when_anchored_caller_resolves(self):
        targets, notes, truncated = self._classify(self._build(True))
        self.assertFalse(truncated)
        self.assertTrue(
            any(r["rule"] == "c" and r["method"].name == "GC6I" for r in targets),
            notes,
        )
        self.assertTrue(
            any("rule-c WARNING" in n and "parse failure" in n for n in notes),
            notes,
        )
        self.assertFalse(any("rule-c REFUSE GC6I" in n for n in notes), notes)

    def test_parse_failure_refused_without_resolved_caller(self):
        targets, notes, truncated = self._classify(self._build(False))
        self.assertFalse(truncated)
        self.assertFalse(
            any(r["rule"] == "c" and r["method"].name == "GC6I" for r in targets),
            notes,
        )
        self.assertTrue(
            any("rule-c REFUSE GC6I" in n
                and "structural call graph unavailable" in n for n in notes),
            notes,
        )


class AmdOptimusOpRegionAndLenientRescanTests(unittest.TestCase):
    # 来自 #464 实机导出的 AMD Optimus SSDT/Opt2Tabl 真实字节序列：
    # OperationRegion (RPCX, SystemMemory, Add(Add(\PEBS,
    #   ShiftLeft(ShiftRight(And(\_SB_.PCI0.GPP0._ADR, 0x00FF0000), 16), 15)),
    #   ShiftLeft(And(\_SB_.PCI0.GPP0._ADR, 0xFF), 12)), 0x1000)
    RPCX_OPREGION = bytes.fromhex(
        "5b 80 52 50 43 58 00 72 72 5c 50 45 42 53 79 7a"
        "7b 5c 2f 04 5f 53 42 5f 50 43 49 30 47 50 50 30"
        "5f 41 44 52 0c 00 00 ff 00 00 0a 10 00 0a 0f 00"
        "00 79 7b 5c 2f 04 5f 53 42 5f 50 43 49 30 47 50"
        "50 30 5f 41 44 52 0a ff 00 0a 0c 00 00 0b 00 10"
    )

    @staticmethod
    def _pkg(payload):
        if len(payload) + 1 <= 0x3F:
            return bytes([len(payload) + 1]) + payload
        total = len(payload) + 2
        assert total <= 0xFFF
        return bytes([0x40 | (total & 0x0F), total >> 4]) + payload

    def _scope_abs(self, segs, body):
        if len(segs) == 1:
            name = b"\x5c" + segs[0].encode()
        else:
            name = (b"\x5c\x2f" + bytes([len(segs)])
                    + b"".join(s.encode() for s in segs))
        return b"\x10" + self._pkg(name + body)

    def _device(self, name, body):
        return b"\x5b\x82" + self._pkg(name.encode() + body)

    def _power_res(self, name, body):
        return b"\x5b\x84" + self._pkg(name.encode() + b"\x00\x00\x00" + body)

    def _field_rpcx(self):
        return b"\x5b\x81" + self._pkg(b"RPCX\x03RVID\x10")

    def _scan_tables(self, mod, named_blobs):
        scans = []
        with tempfile.TemporaryDirectory() as td:
            for fname, blob in named_blobs:
                p = os.path.join(td, fname)
                with open(p, "wb") as f:
                    f.write(blob)
                scans.append(mod.TableScan(p))
        return scans

    def test_amd_optimus_opregion_arithmetic_offset_and_sibling_scope(self):
        # 复现 #464：Scope(\_SB_.PCI0.GPP0) 内含算术偏移 OperationRegion(RPCX)
        # 及后续 PowerResource(PG00) { _OFF }，尾部另有兄弟 Scope(\_SB_) 直达表尾。
        mod = load_autoscan()
        dsdt = make_table(
            self._scope_abs(
                ["_SB_", "PCI0"],
                self._device(
                    "GPP0",
                    b"\x08_ADR\x0c" + struct.pack("<I", 0x00010001)
                    + self._device("PEGP", b"\x08_ADR\x00"),
                ),
            )
        )
        pg00 = self._power_res(
            "PG00",
            method_bytes("_STA", b"\xa4\x01")
            + method_bytes("_OFF", b"\x74\x0a\x02DL23\x0a\x00"),
        )
        pr_refs = (
            b"\x08_PR0\x12" + self._pkg(b"\x01PG00")
            + b"\x08_PR2\x12" + self._pkg(b"\x01PG00")
            + b"\x08_PR3\x12" + self._pkg(b"\x01PG00")
        )
        gc6i = method_bytes("GC6I", b"\x74\x0a\x02VGC6\x0a\x00")
        caller = method_bytes("NVJT", b"GC6I\x0a\x00")
        gpp0_scope = self._scope_abs(
            ["_SB_", "PCI0", "GPP0"],
            self.RPCX_OPREGION + self._field_rpcx() + pg00 + pr_refs
            + self._device("PEGP", caller),
        )
        trailing_sb = self._scope_abs(["_SB_"], gc6i)
        opt = make_table(gpp0_scope + trailing_sb)

        dsdt_scan, opt_scan = self._scan_tables(
            mod, [("dsdt.aml", dsdt), ("ssdt-03.aml", opt)]
        )
        self.assertFalse(opt_scan.degraded)
        self.assertEqual([p.name for p in opt_scan.prs], ["PG00"])
        off_m = [m for m in opt_scan.methods if m.name == "_OFF"][0]
        grade, cont = opt_scan.container_of(off_m.op_off)
        self.assertEqual(grade, "lin")
        self.assertEqual((cont.kind, cont.name), ("PowerRes", "PG00"))

        targets, notes, truncated = mod.classify_checked(
            [dsdt_scan, opt_scan], [(0, 1, 0, 0)]
        )
        self.assertFalse(truncated, notes)
        got = {(r["rule"], r["pr"], r["method"].name) for r in targets}
        self.assertIn(("a", "PG00", "_OFF"), got, notes)
        self.assertIn(("c", "", "GC6I"), got, notes)

    def test_degraded_scope_with_trailing_sibling_recovers_inner_powerres_in_tail(self):
        # 在 PowerResource(PG00) 前人为注入未知 opcode 触发降级，同时后方紧跟兄弟
        # Scope(\_SB_) 直达表尾：验证全表 lenient 重扫与 container_of 最内层优先。
        mod = load_autoscan()
        dsdt = make_table(
            self._scope_abs(
                ["_SB_", "PCI0"],
                self._device(
                    "GPP0",
                    b"\x08_ADR\x0c" + struct.pack("<I", 0x00010001)
                    + self._device("PEGP", b"\x08_ADR\x00"),
                ),
            )
        )
        pg00 = self._power_res(
            "PG00",
            method_bytes("_OFF", b"\x74\x0a\x02DL23\x0a\x00"),
        )
        # 0x5B 0x80 后跟非法 NameString 字节 0xFE 触发 EXT_OPREGION 解析降级。
        bad_opregion = b"\x5b\x80\xfe\x00"
        gpp0_scope = self._scope_abs(
            ["_SB_", "PCI0", "GPP0"],
            bad_opregion + pg00,
        )
        trailing_sb = self._scope_abs(["_SB_"], b"\x08DUMY\x00")
        opt = make_table(gpp0_scope + trailing_sb)

        dsdt_scan, opt_scan = self._scan_tables(
            mod, [("dsdt.aml", dsdt), ("ssdt-03.aml", opt)]
        )
        self.assertTrue(opt_scan.degraded)
        self.assertEqual([p.name for p in opt_scan.prs], ["PG00"])
        self.assertTrue(any(o.kind == "PowerRes" and o.name == "PG00" for o in opt_scan.tail))
        off_m = [m for m in opt_scan.methods if m.name == "_OFF"][0]
        grade, cont = opt_scan.container_of(off_m.op_off)
        self.assertEqual(grade, "tail")
        self.assertEqual((cont.kind, cont.name), ("PowerRes", "PG00"))

        targets, notes, truncated = mod.classify_checked(
            [dsdt_scan, opt_scan], [(0, 1, 0, 0)]
        )
        self.assertFalse(truncated, notes)
        self.assertEqual(
            [(r["rule"], r["pr"], r["method"].name) for r in targets],
            [("a", "PG00", "_OFF")],
            notes,
        )

    def test_malformed_or_deep_arithmetic_term_arg_fails_closed(self):
        # 负控验证：非法 Target、越界限截断及超深嵌套表达式均必须 fail-closed 返回 None。
        mod = load_autoscan()
        # Add(Zero, One, ByteConst 0x04) —— ByteConst 不能作为 Target。
        bad_target = b"\x72\x00\x01\x0a\x04"
        self.assertIsNone(mod.skip_term_arg(bad_target, 0, len(bad_target)))
        # Add(Zero, One, NullName) 在 limit=3 时越界截断。
        good_add = b"\x72\x00\x01\x00"
        self.assertEqual(mod.skip_term_arg(good_add, 0, len(good_add)), 4)
        self.assertIsNone(mod.skip_term_arg(good_add, 0, 3))
        # 超过 TERM_ARG_DEPTH(32) 层的 LNot 嵌套必须拒绝。
        too_deep = b"\x92" * 33 + b"\x00"
        self.assertIsNone(mod.skip_term_arg(too_deep, 0, len(too_deep)))
        # 恰好在深度上限内的嵌套应正常通过。
        within_depth = b"\x92" * 31 + b"\x00"
        self.assertEqual(
            mod.skip_term_arg(within_depth, 0, len(within_depth)),
            len(within_depth),
        )
        # DerefOf(0x83) 的操作数必须是 SuperName，ByteConst 等表达式不能放行。
        self.assertIsNone(mod.skip_term_arg(b"\x83\x0a\x01", 0, 3))
        self.assertEqual(mod.skip_term_arg(b"\x83\x60", 0, 2), 2)

    def test_raw_scope_root_and_container_bounds_match_rust(self):
        # raw fallback 也必须接受 Scope(\) 且容器 end 包含 opcode 字节；
        # 旧实现会丢失 Scope(\) 并把 Device end 截短 2 字节。
        mod = load_autoscan()
        dev = self._device("DEV0", b"\x08X___\x00")
        scope = b"\x10" + self._pkg(b"\\\x00" + dev)
        tbl = make_table(scope)
        raw, truncated = mod.raw_containers(tbl)
        self.assertFalse(truncated)
        scope_obj = [o for o in raw if o.kind == "Scope"][0]
        self.assertEqual(scope_obj.name, "\\")
        self.assertEqual(scope_obj.op_off, 36)
        s_len, _ = mod.pkg_length(tbl, 36 + 1)
        self.assertEqual(scope_obj.end, 36 + 1 + s_len)
        dev_obj = [o for o in raw if o.kind == "Device"][0]
        d_len, _ = mod.pkg_length(tbl, dev_obj.op_off + 2)
        self.assertEqual(dev_obj.end, dev_obj.op_off + 2 + d_len)


class RuleCCrossTableNamespaceTests(unittest.TestCase):
    @staticmethod
    def _pkg(payload):
        if len(payload) + 1 <= 0x3F:
            return bytes([len(payload) + 1]) + payload
        total = len(payload) + 2
        return bytes([0x40 | (total & 0x0F), total >> 4]) + payload

    def _scope_abs(self, segs, body):
        name = (b"\x5c\x2f" + bytes([len(segs)])
                + b"".join(s.encode() for s in segs))
        return b"\x10" + self._pkg(name + body)

    def _device(self, name, body):
        return b"\x5b\x82" + self._pkg(name.encode() + body)

    def _power_res(self, name, body):
        return b"\x5b\x84" + self._pkg(name.encode() + b"\x00\x00\x00" + body)

    def _build_corpus(self, helper_name="M000", helper_def=True,
                      extra_ext_arity=None, shadow_helper_in_caller=False,
                      inject_bad_root_parent=False):
        mod = load_autoscan()
        # dsdt: _SB_.PCI0.GPP0 (_ADR=0x00010001) + PEGP
        dsdt = make_table(
            self._scope_abs(
                ["_SB_", "PCI0"],
                self._device(
                    "GPP0",
                    b"\x08_ADR\x0c" + struct.pack("<I", 0x00010001)
                    + self._device("PEGP", b"\x08_ADR\x00"),
                ),
            )
        )
        # ssdt-04: PG00._OFF calls \_SB_.PCI0.<helper_name>(0x7e) then \_SB_.PCI0.GC6I()
        helper_ref = b"\x5c\x2f\x03_SB_PCI0" + helper_name.encode()
        gc6i_ref = b"\x5c\x2f\x03_SB_PCI0GC6I"
        off_body = helper_ref + b"\x0a\x7e" + gc6i_ref
        pg00 = self._power_res(
            "PG00",
            method_bytes("_OFF", off_body),
        )
        gc6i = method_bytes("GC6I", b"\x74\x0a\x02VGC6\x0a\x00")
        ssdt4_body = (
            self._scope_abs(["_SB_", "PCI0", "GPP0"], pg00)
            + self._scope_abs(["_SB_", "PCI0"], gc6i)
        )
        if shadow_helper_in_caller:
            ssdt4_body += b"\x15\x5c\x2f\x03_SB_PCI0M000\x01\x00"
        ssdt4 = make_table(ssdt4_body)
        blobs = [("dsdt.aml", dsdt), ("ssdt-04.aml", ssdt4)]
        if helper_def:
            # Sibling table defining \_SB_.PCI0.M000(1)
            helper_m = b"\x14" + self._pkg(b"M000\x01\xa4\x00")
            blobs.append(("ssdt-helper.aml", make_table(
                self._scope_abs(["_SB_", "PCI0"], helper_m)
            )))
        if extra_ext_arity is not None:
            # Conflicting External(\_SB_.PCI0.M000, MethodObj, <arity>)
            ext = b"\x15\x5c\x2f\x03_SB_PCI0M000\x08" + bytes([extra_ext_arity])
            blobs.append(("ssdt-ext.aml", make_table(ext)))
        if inject_bad_root_parent:
            # Root-level Method(^BADM, 0, Return(0)) fails corpus namespace build
            bad_m = b"\x14" + self._pkg(b"^BADM\x00\xa4\x00")
            blobs.append(("ssdt-bad.aml", make_table(bad_m)))
        with tempfile.TemporaryDirectory() as td:
            scans = []
            for fname, blob in blobs:
                p = os.path.join(td, fname)
                with open(p, "wb") as f:
                    f.write(blob)
                scans.append(mod.TableScan(p))
        return mod, scans

    def test_cross_table_helper_resolves_rule_c_caller(self):
        mod, scans = self._build_corpus(helper_name="M000", helper_def=True)
        targets, notes, truncated = mod.classify_checked(scans, [(0, 1, 0, 0)])
        self.assertFalse(truncated, notes)
        self.assertTrue(
            any(r["rule"] == "c" and r["method"].name == "GC6I" for r in targets),
            notes,
        )
        self.assertFalse(any("rule-c REFUSE GC6I" in n for n in notes), notes)

    def test_missing_helper_still_refused_fail_closed(self):
        mod, scans = self._build_corpus(helper_name="NOPE", helper_def=False)
        targets, notes, truncated = mod.classify_checked(scans, [(0, 1, 0, 0)])
        self.assertFalse(truncated, notes)
        self.assertFalse(
            any(r["rule"] == "c" and r["method"].name == "GC6I" for r in targets),
            notes,
        )
        self.assertTrue(
            any("rule-c REFUSE GC6I" in n
                and "unresolved standalone call" in n for n in notes),
            notes,
        )

    def test_conflicting_cross_table_arity_still_refused(self):
        mod, scans = self._build_corpus(
            helper_name="M000", helper_def=True, extra_ext_arity=2
        )
        targets, notes, truncated = mod.classify_checked(scans, [(0, 1, 0, 0)])
        self.assertFalse(truncated, notes)
        self.assertFalse(
            any(r["rule"] == "c" and r["method"].name == "GC6I" for r in targets),
            notes,
        )
        self.assertTrue(
            any("rule-c REFUSE GC6I" in n
                and "conflicting method arity" in n for n in notes),
            notes,
        )

    def test_current_table_shadow_blocks_cross_table_entry(self):
        mod, scans = self._build_corpus(
            helper_name="M000", helper_def=True, shadow_helper_in_caller=True
        )
        targets, notes, truncated = mod.classify_checked(scans, [(0, 1, 0, 0)])
        self.assertFalse(truncated, notes)
        self.assertFalse(
            any(r["rule"] == "c" and r["method"].name == "GC6I" for r in targets),
            notes,
        )
        self.assertTrue(
            any("rule-c REFUSE GC6I" in n
                and "unresolved standalone call" in n for n in notes),
            notes,
        )

    def test_single_table_corpus_ns_failure_refuses_gc6i(self):
        mod, scans = self._build_corpus(
            helper_name="M000", helper_def=True, inject_bad_root_parent=True
        )
        targets, notes, truncated = mod.classify_checked(scans, [(0, 1, 0, 0)])
        self.assertFalse(truncated, notes)
        self.assertFalse(
            any(r["rule"] == "c" and r["method"].name == "GC6I" for r in targets),
            notes,
        )
        self.assertTrue(
            any("rule-c REFUSE GC6I" in n
                and "corpus call index" in n for n in notes),
            notes,
        )
