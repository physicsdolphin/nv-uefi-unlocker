# SPDX-License-Identifier: GPL-2.0-only

import contextlib
import importlib.util
import io
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest


TOOL_PATH = Path(__file__).resolve().parents[1] / "acpi_patch_gen.py"


def load_tool():
    spec = importlib.util.spec_from_file_location("acpi_patch_gen", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def pkg1(payload):
    assert len(payload) + 1 <= 0x3F
    return bytes([len(payload) + 1]) + payload


def method(name, body):
    return b"\x14" + pkg1(name.encode() + b"\x00" + body)


def scope_abs(segs, body):
    name = b"\x5c\x2f" + bytes([len(segs)]) + b"".join(s.encode() for s in segs)
    return b"\x10" + pkg1(name + body)


def external_method(segs, argc):
    name = b"\x5c\x2f" + bytes([len(segs)]) + b"".join(s.encode() for s in segs)
    return b"\x15" + name + bytes([8, argc])


def call_name(parents, segs):
    out = b"\x5e" * parents
    if len(segs) == 1:
        return out + segs[0].encode()
    if len(segs) == 2:
        return out + b"\x2e" + b"".join(s.encode() for s in segs)
    return out + b"\x2f" + bytes([len(segs)]) + b"".join(s.encode() for s in segs)


def call_name_abs(segs):
    out = b"\x5c"
    if len(segs) == 1:
        return out + segs[0].encode()
    if len(segs) == 2:
        return out + b"\x2e" + b"".join(s.encode() for s in segs)
    return out + b"\x2f" + bytes([len(segs)]) + b"".join(s.encode() for s in segs)


def rooted_name(segs):
    return b"\x5c\x2f" + bytes([len(segs)]) + b"".join(s.encode() for s in segs)


def method_raw(name_bytes, body):
    return b"\x14" + pkg1(name_bytes + b"\x00" + body)


def scope_raw(name_bytes, body):
    return b"\x10" + pkg1(name_bytes + body)


def external_obj(segs, typ, argc):
    return b"\x15" + rooted_name(segs) + bytes([typ, argc])


def if_zero(body):
    return b"\xa0" + pkg1(b"\x00" + body)


def header(body):
    h = bytearray()
    h += b"SSDT"
    h += struct.pack("<I", 36 + len(body))
    h += bytes([2, 0])
    h += b"TEST  "
    h += b"TB01    "
    h += struct.pack("<I", 1)
    h += b"INTL"
    h += struct.pack("<I", 0)
    h += body
    h[9] = 0
    h[9] = (-sum(h)) & 0xFF
    return bytes(h)


def build_dual_call_table():
    call1 = call_name(2, ("PEG1", "POFF"))
    call2 = call_name(2, ("PEG2", "POFF"))
    caller = method("CALL", if_zero(call1) + if_zero(call2))
    body = (
        external_method(("_SB_", "PCI0", "PEG1", "POFF"), 0)
        + external_method(("_SB_", "PCI0", "PEG2", "POFF"), 0)
        + scope_abs(("_SB_", "PCI0", "VMD0"), caller)
    )
    return header(body), call1, call2


class AcpiPatchGenCallTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_tool()

    def test_call_locator_via_pick_and_refusals(self):
        tbl, call1, call2 = build_dual_call_table()
        containers = self.mod.collect_call_containers(tbl)
        methods = self.mod.scan_methods_all(tbl)
        ns = self.mod.build_call_namespace(tbl, methods, containers)
        site1 = self.mod.resolve_call(tbl, containers, methods, ns, "POFF", "CALL",
                                      "PEG1", None, None, None)
        self.assertEqual(tbl[site1.start:site1.end], call1)
        self.assertEqual(site1.segs, ["PEG1", "POFF"])
        with self.assertRaises(self.mod.AmlParseError):
            self.mod.resolve_call(tbl, containers, methods, ns, "POFF", "CALL",
                                  None, None, None, None)
        site2 = self.mod.resolve_call(tbl, containers, methods, ns, "POFF", "CALL",
                                      None, None, None, 2)
        self.assertEqual(tbl[site2.start:site2.end], call2)

    def test_nonstatement_args_and_unknown_refused(self):
        # Return(PEG1.POFF()) is not a statement; FOO_ has one argument;
        # NOPE is an unresolved standalone call.
        expr = method("EXPR", b"\xa4" + call_name(2, ("PEG1", "POFF")))
        args = method("ARGS", call_name(2, ("PEG1", "FOO_")) + b"\x00")
        unkn = method("UNKN", call_name(0, ("NOPE",)))
        for caller, callee, body in (
            ("EXPR", "POFF", expr),
            ("ARGS", "FOO_", args),
            ("UNKN", "NOPE", unkn),
        ):
            tbl = header(
                external_method(("_SB_", "PCI0", "PEG1", "POFF"), 0)
                + external_method(("_SB_", "PCI0", "PEG1", "FOO_"), 1)
                + scope_abs(("_SB_", "PCI0", "VMD0"), body)
            )
            containers = self.mod.collect_call_containers(tbl)
            methods = self.mod.scan_methods_all(tbl)
            ns = self.mod.build_call_namespace(tbl, methods, containers)
            with self.assertRaises(self.mod.AmlParseError):
                self.mod.resolve_call(tbl, containers, methods, ns, callee, caller,
                                      None, None, None, None)

    def test_cli_noop_call_standalone_isolated_and_descriptor(self):
        tbl, call1, _call2 = build_dual_call_table()
        with tempfile.TemporaryDirectory() as td:
            aml = Path(td) / "call.aml"
            out = Path(td) / "tx-acpi-patch.txt"
            aml.write_bytes(tbl)
            r = subprocess.run(
                [sys.executable, "-I", str(TOOL_PATH), "--aml", str(aml),
                 "--noop-call", "POFF", "--caller", "CALL", "--via", "PEG1",
                 "--no-iasl", "--out", str(out)],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            desc = out.read_text(encoding="utf-8")
            self.assertIn("edit call POFF in CALL via PEG1", desc)
            self.assertIn("sha256 " + self.mod.hashlib.sha256(tbl).hexdigest(), desc)
            # Unknown via refuses nonzero.
            r2 = subprocess.run(
                [sys.executable, "-I", str(TOOL_PATH), "--aml", str(aml),
                 "--noop-call", "POFF", "--caller", "CALL", "--via", "PEG9",
                 "--no-iasl"],
                capture_output=True, text=True, check=False,
            )
            self.assertNotEqual(r2.returncode, 0)
            self.assertIn("refused", r2.stderr + r2.stdout)

    def test_scope_root_and_parent_prefix_paths_parity(self):
        # Nested Scope(\) resets the path to root; ^ prefixes pop levels
        # for both containers (Scope) and Method definition names.
        m_meth = method_raw(b"^METH", b"\xa4\x00")
        s_meth = scope_raw(rooted_name(("_SB_", "PC00")), m_meth)
        sibl_meth = method("SIBL", b"\xa4\x00")
        inner_sibl = scope_raw(b"^SBL_", sibl_meth)
        s_sibl = scope_raw(rooted_name(("_SB_", "PC00")), inner_sibl)
        root_meth = method("ROOT", b"\xa4\x00")
        root_inner = scope_raw(b"\x5c\x00", root_meth)
        s_root = scope_raw(rooted_name(("_SB_", "PC00")), root_inner)
        pcnm = method_raw(b"\x5cPCNM", b"\xa4\x00")
        s_pcnm = scope_raw(rooted_name(("_SB_", "PC00")), pcnm)
        tbl = header(s_meth + s_sibl + s_root + s_pcnm)
        containers = self.mod.collect_call_containers(tbl)
        methods = self.mod.scan_methods_all(tbl)
        by_name = {m[1].segs[-1]: m for m in methods}
        self.assertEqual(
            self.mod.method_full_path(tbl, containers, by_name["METH"]),
            ["_SB_", "METH"],
        )
        self.assertEqual(
            self.mod.method_full_path(tbl, containers, by_name["SIBL"]),
            ["_SB_", "SBL_", "SIBL"],
        )
        self.assertEqual(
            self.mod.method_full_path(tbl, containers, by_name["ROOT"]),
            ["ROOT"],
        )
        self.assertEqual(
            self.mod.method_full_path(tbl, containers, by_name["PCNM"]),
            ["PCNM"],
        )

    def test_caller_identity_rooted_and_relative_parity(self):
        tgt_call = call_name_abs(("_SB_", "TGT_"))
        m1 = method("PR00", tgt_call)
        m2 = method("PR00", tgt_call)
        s1 = scope_abs(("_SB_", "PC00"), m1)
        s2 = scope_abs(("_SB_", "PC01"), m2)
        m3 = method_raw(rooted_name(("_SB_", "PC02", "PR00")), tgt_call)
        tbl = header(
            external_method(("_SB_", "TGT_"), 0) + s1 + s2 + m3
        )
        containers = self.mod.collect_call_containers(tbl)
        methods = self.mod.scan_methods_all(tbl)
        ns = self.mod.build_call_namespace(tbl, methods, containers)
        with self.assertRaises(self.mod.AmlParseError):
            self.mod.resolve_call(tbl, containers, methods, ns, "TGT_", "PR00",
                                  None, None, None, None)
        site1 = self.mod.resolve_call(tbl, containers, methods, ns, "TGT_", "PR00",
                                      None, "PC00", None, None)
        self.assertEqual(tbl[site1.start:site1.end], tgt_call)
        site3 = self.mod.resolve_call(tbl, containers, methods, ns, "TGT_", "PR00",
                                      None, None, 3, None)
        self.assertEqual(tbl[site3.start:site3.end], tgt_call)
        # Rooted qualified definition resolves to its absolute path.
        rooted = [m for m in methods if m[1].root and m[1].segs == ["_SB_", "PC02", "PR00"]]
        self.assertEqual(len(rooted), 1)
        self.assertEqual(
            self.mod.method_full_path(tbl, containers, rooted[0]),
            ["_SB_", "PC02", "PR00"],
        )

    def test_shadow_nonmethod_external_filtered_parity(self):
        tgt_call = call_name_abs(("_SB_", "TGT_"))
        m = method("RD3C", tgt_call)
        scope = scope_abs(("_SB_",), m)
        tbl = header(
            external_obj(("_SB_", "RD3C"), 1, 0)
            + external_method(("_SB_", "TGT_"), 0)
            + scope
        )
        containers = self.mod.collect_call_containers(tbl)
        methods = self.mod.scan_methods_all(tbl)
        ns = self.mod.build_call_namespace(tbl, methods, containers)
        self.assertNotIn(("_SB_", "RD3C"), ns)
        with self.assertRaises(self.mod.AmlParseError):
            self.mod.resolve_call(tbl, containers, methods, ns, "TGT_", "RD3C",
                                  None, None, None, None)

    def test_false_methodop_in_buffer_and_body_skipped_parity(self):
        payload = b"EVIL\x00\xa4\x00"
        fake = b"\x14" + pkg1(payload)
        buf_op = b"\x11" + pkg1(bytes([len(fake)]) + fake)
        name_op = b"\x08BUF0" + buf_op
        payload2 = b"EVL2\x00\xa4\x00"
        fake2 = b"\x14" + pkg1(payload2)
        outr = method("OUTR", fake2)
        real = method("REAL", b"\xa3")
        tbl = header(name_op + outr + real)
        all_methods = self.mod.scan_methods_all(tbl)
        names = ["".join(m[1].segs) for m in all_methods]
        self.assertIn("REAL", names)
        self.assertIn("OUTR", names)
        self.assertNotIn("EVIL", names)
        self.assertNotIn("EVL2", names)
        find_names = [m[1] for m in self.mod.find_methods(tbl)]
        self.assertIn("REAL", find_names)
        self.assertNotIn("EVIL", find_names)
        self.assertNotIn("EVL2", find_names)

    def test_cli_ambiguous_call_requires_pick(self):
        tbl, _call1, call2 = build_dual_call_table()
        with tempfile.TemporaryDirectory() as td:
            aml = Path(td) / "call.aml"
            aml.write_bytes(tbl)
            r = subprocess.run(
                [sys.executable, "-I", str(TOOL_PATH), "--aml", str(aml),
                 "--noop-call", "POFF", "--caller", "CALL", "--no-iasl"],
                capture_output=True, text=True, check=False,
            )
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("ambiguous call", r.stderr + r.stdout)
            r2 = subprocess.run(
                [sys.executable, "-I", str(TOOL_PATH), "--aml", str(aml),
                 "--noop-call", "POFF", "--caller", "CALL", "--pick", "2", "--no-iasl"],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(r2.returncode, 0, r2.stdout + r2.stderr)
            self.assertIn("edit call POFF in CALL pick 2", r2.stdout)
            start = tbl.rfind(call2)
            self.assertIn("@0x%x..0x%x" % (start, start + len(call2)), r2.stdout)


if __name__ == "__main__":
    unittest.main()
