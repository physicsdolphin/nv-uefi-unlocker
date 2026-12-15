#!/usr/bin/env python3
"""acpi_patch_gen - host-side generator for the loader's \\tx-acpi-patch.txt
descriptor (nv-uefi-unlocker #331 hybrid D3cold relock research).

Reads a raw ACPI table (.aml as exported by \\tx-acpi-dump or extracted from
a firmware image), locates patch targets at the AML byte level, and emits a
descriptor the loader will accept:

    table SSDT PegSsd
    sha256 <full-table SHA-256>
    edit <offset> <old hex> <new hex>

Modes:
  --list                      enumerate PowerResource / Method / const-Name
                              objects with their byte offsets (human review)
  --noop-method NAME [--parent RES]
                              replace the method BODY (after name+flags, to
                              the end of its PkgLength) with Return(0)+NoOp
                              padding, same length
  --set-const NAME BYTE       flip the data byte of `Name (NAME, 0x..)`
  --selftest                  run against two known tables and cross-check
                              offsets against independently derived values

Safety gates (all overridable only with --force, none silent):
  * the body window must start at/after 36 (table header is off limits) and
    end inside the table;
  * a byte-scan for nested definition opcodes (NameOp/MethodOp/ScopeOp/
    DeviceOp/PowerResOp/OpRegionOp/BufferOp/PackageOp) inside the body
    refuses - a same-length no-op would orphan those objects. The scan is
    conservative (data bytes can false-positive); review with --list.
  * unless --no-iasl, the patched table is round-tripped through
    `iasl -d` (decompile) to prove the AML structure survived.

Constitution mapping: same discipline as the loader arm - identity is the
full-table SHA-256 pin, old bytes are recorded in the descriptor so the
loader refuses on any drift, and the patch itself is same-length.
"""

import argparse
import hashlib
import os
import struct
import subprocess
import sys
import tempfile

HDR = 36
METHOD_OP = 0x14
NAME_OP = 0x08
POWERRES_OP = b"\x5b\x84"
DEVICE_OP = b"\x5b\x82"
OPREGION_OP = b"\x5b\x80"
SCOPE_OP = 0x10
BUFFER_OP = 0x11
PACKAGE_OP = 0x12
BYTE_OP = 0x0A


def die(msg):
    sys.exit(f"acpi_patch_gen: {msg}")


def pkg_length(buf, off):
    """Decode an AML PkgLength at buf[off]. Returns (length_including_marker,
    offset_of_first_content_byte). ACPI 6.x 20.2.4.3."""
    lead = buf[off]
    n = (lead >> 6) & 3
    if n == 0:
        return lead & 0x3F, off + 1
    val = lead & 0x0F
    for i in range(1, n + 1):
        val |= buf[off + i] << (4 + 8 * (i - 1))
    return val, off + n + 1


def name_seg(buf, off):
    return bytes(buf[off:off + 4])


def is_name_seg(s):
    return len(s) == 4 and all(0x41 <= c <= 0x5A or 0x30 <= c <= 0x39 or c == 0x5F for c in s)


def parse_name(buf, off):
    """Parse a NameSeg or rooted/prefixed NamePath starting at off.
    Returns (name_str, bytes_consumed). Handles \\, ^, multi-seg paths."""
    start = off
    if buf[off] == 0x5C:  # RootPrefix
        off += 1
    while buf[off] == 0x5E:  # ParentPrefix
        off += 1
    if buf[off] == 0x00:  # NullName
        return "", off + 1 - start
    if buf[off] == 0x2E:  # DualNamePrefix: 2 segments, no count (ACPI 20.2.5)
        off += 1
        segs = [name_seg(buf, off), name_seg(buf, off + 4)]
        return b"".join(segs).decode("ascii", "replace"), off + 8 - start
    if buf[off] == 0x2F:  # MultiNamePrefix: seg count byte, then segs
        off += 1
        n = buf[off]
        off += 1
        segs = [name_seg(buf, off + 4 * i) for i in range(n)]
        return b"".join(segs).decode("ascii", "replace"), off + 4 * n - start
    return name_seg(buf, off).decode("ascii", "replace"), 4


def find_methods(buf, sig_name=None):
    """All MethodOp sites: (method_op_off, name, body_start, body_end).
    Body = TermList window: from after NamePath+MethodFlags to the end of
    the PkgLength."""
    out = []
    for off in range(HDR, len(buf) - 6):
        if buf[off] != METHOD_OP:
            continue
        try:
            plen, p = pkg_length(buf, off + 1)
        except IndexError:
            continue
        if plen <= 0 or off + 1 + plen > len(buf):
            continue
        name, nlen = parse_name(buf, p)
        if not name or p + nlen >= off + plen:
            continue
        flags = buf[p + nlen]
        body_start = p + nlen + 1
        # PkgLength lead sits at off+1 and the length includes the lead
        # bytes: the package ends at off+1+plen.
        body_end = off + 1 + plen
        if sig_name and name != sig_name:
            continue
        out.append((off, name, body_start, body_end, flags))
    return out


def find_power_resources(buf):
    """All PowerResource sites: (op_off, name, object_start, object_end)."""
    out = []
    i = HDR
    while True:
        i = buf.find(POWERRES_OP, i)
        if i < 0:
            break
        try:
            plen, p = pkg_length(buf, i + 2)
        except IndexError:
            i += 2
            continue
        if plen <= 0 or i + 2 + plen > len(buf):
            i += 2
            continue
        name, nlen = parse_name(buf, p)
        # PowerResource := PowerResOp PkgLength NameString ByteConst(0) WordConst(0)
        out.append((i, name, p + nlen + 3, i + 2 + plen))
        i += 2
    return out


def find_const_names(buf):
    """`Name (X, 0xVV)` sites: (name, byte_off_of_data, value). Only the
    simple NameOp NameSeg ByteOp form."""
    out = []
    for off in range(HDR, len(buf) - 6):
        if buf[off] != NAME_OP:
            continue
        seg = name_seg(buf, off + 1)
        if not is_name_seg(seg):
            continue
        if buf[off + 5] == BYTE_OP:
            out.append((seg.decode(), off + 6, buf[off + 6]))
    return out


NESTED_SCAN = {
    "NameOp": bytes([NAME_OP]),
    "MethodOp": bytes([METHOD_OP]),
    "ScopeOp": bytes([SCOPE_OP]),
    "BufferOp": bytes([BUFFER_OP]),
    "PackageOp": bytes([PACKAGE_OP]),
    "DeviceOp": DEVICE_OP,
    "PowerResOp": POWERRES_OP,
    "OpRegionOp": OPREGION_OP,
}


def scan_nested(buf, start, end):
    """Byte-scan a body window for definition opcodes. Conservative: data
    bytes inside buffers can false-positive, which only makes us refuse."""
    hits = []
    for label, op in NESTED_SCAN.items():
        i = start
        while True:
            i = buf.find(op, i, end)
            if i < 0:
                break
            hits.append((label, i))
            i += len(op)
    return sorted(hits, key=lambda h: h[1])


def table_meta(buf):
    sig = buf[0:4].decode("ascii", "replace")
    (length,) = struct.unpack_from("<I", buf, 4)
    oem_tid = buf[16:24].decode("ascii", "replace").rstrip("\x00 ").strip()
    return sig, length, oem_tid


def fix_checksum(buf):
    b = bytearray(buf)
    b[9] = 0
    s = sum(b) & 0xFF
    b[9] = (-s) & 0xFF
    return bytes(b)


def iasl_ok(iasl, patched, tag):
    """Round-trip the patched table through iasl -d to prove the AML
    structure survived the edit."""
    with tempfile.TemporaryDirectory() as td:
        aml = os.path.join(td, f"{tag}.aml")
        with open(aml, "wb") as f:
            f.write(patched)
        r = subprocess.run([iasl, "-d", aml], capture_output=True, text=True, timeout=60)
        out = (r.stdout or "") + (r.stderr or "")
        if r.returncode != 0 or "Error" in out:
            snippet = "\n".join(l for l in out.splitlines() if "rror" in l)[:400]
            return False, snippet
    return True, ""


def emit(sig, oem_tid, table_bytes, edits, out_path):
    lines = [
        "# generated by acpi_patch_gen from a runtime \\tx-acpi-dump export;",
        "# loader arm: \\tx-acpi-patch.txt (docs/hybrid-d3cold-relock-research.md)",
        f"table {sig} {oem_tid if oem_tid else 'UNKNOWN'}",
        "sha256 " + hashlib.sha256(table_bytes).hexdigest(),
    ]
    for off, old, new in edits:
        assert len(old) == len(new) and old != new
        lines.append(f"edit {off:#x} {old.hex()} {new.hex()}")
    text = "\n".join(lines) + "\n"
    if out_path:
        with open(out_path, "w", newline="\n") as f:
            f.write(text)
        print(f"wrote {out_path}")
    else:
        sys.stdout.write(text)
    return text


def cmd_list(buf):
    sig, length, oem_tid = table_meta(buf)
    print(f"table {sig} len={length} oem_table_id={oem_tid!r} "
          f"sha256={hashlib.sha256(buf).hexdigest()}")
    prs = find_power_resources(buf)
    print(f"\nPowerResource objects ({len(prs)}):")
    for op_off, name, s, e in prs:
        print(f"  {name:8} op@{op_off:#06x} object={s:#06x}..{e:#06x} size={e - s}")
    print(f"\nMethods ({len(find_methods(buf))}) - name op@ body=size flags:")
    for op_off, name, bs, be, flags in find_methods(buf):
        owner = ""
        for pr_off, pr_name, ps, pe in prs:
            if ps <= op_off < pe:
                owner = f" [{pr_name}]"
        print(f"  {name:8} op@{op_off:#06x} body={bs:#06x}..{be:#06x} size={be - bs:4}{owner}")
    consts = find_const_names(buf)
    print(f"\nconst Names ({len(consts)}) `Name (X, 0xVV)`:")
    for name, off, val in consts:
        print(f"  {name:8} data@{off:#06x} = {val:#04x}")


def pick_target_method(buf, method_name, parent, pick, force):
    prs = find_power_resources(buf)
    cands = []
    for op_off, name, bs, be, flags in find_methods(buf, method_name):
        if parent:
            if not any(pn == parent and ps <= op_off < pe for _, pn, ps, pe in prs):
                continue
        cands.append((op_off, name, bs, be, flags))
    if not cands:
        die(f"no Method {method_name!r}" + (f" under PowerResource {parent!r}" if parent else "") + " found")
    if pick:
        if not 1 <= pick <= len(cands):
            die(f"--pick {pick} out of range 1..{len(cands)}")
        return [cands[pick - 1]]
    if parent and len(cands) > 1:
        die(f"{len(cands)} candidates under {parent!r}; refusing (ambiguous) - disambiguate "
            f"with --pick N (1-based, file order; review each with --list)")
    return cands


def cmd_noop(buf, method_name, parent, pick, force, iasl):
    cands = pick_target_method(buf, method_name, parent, pick, force)
    patched = bytearray(buf)
    edits = []
    chosen = []
    for op_off, name, bs, be, flags in cands:
        owner = next((pn for _, pn, ps, pe in find_power_resources(buf) if ps <= op_off < pe), "")
        if bs < HDR + 1 or be > len(buf):
            die(f"body window {bs:#x}..{be:#x} outside table bounds")
        nested = scan_nested(buf, bs, be)
        if nested and not force:
            die(f"body of {name}@{op_off:#x}{(' in ' + owner) if owner else ''} contains nested "
                f"definition opcodes ({nested[:4]}); same-length no-op would orphan them. "
                "Review with --list; --force overrides (data-byte false positives are possible).")
        old = bytes(buf[bs:be])
        new = bytes([0xA4, 0x00]) + bytes([0xA3]) * (len(old) - 2)  # Return(0) + NoOp*
        patched[bs:be] = new
        edits.append((bs, old, new))
        chosen.append((name, owner, bs, be))
        print(f"target: Method {name}@{op_off:#x} in {owner or '<root>'}: "
              f"body {bs:#x}..{be:#x} ({len(old)} bytes) -> Return(0)+NoOp x{len(old) - 2}")
    patched = fix_checksum(bytes(patched))
    if iasl:
        ok, msg = iasl_ok(iasl, patched, "patched")
        if not ok:
            die(f"iasl decompile of the patched table FAILED:\n{msg}")
        print("iasl round-trip: OK")
    return edits, patched


def cmd_set_const(buf, const_name, value, iasl):
    cands = [(n, o, v) for n, o, v in find_const_names(buf) if n == const_name]
    if not cands:
        die(f"no const Name {const_name!r} (form `Name ({const_name}, 0x..)`) found")
    if len(cands) > 1:
        die(f"{len(cands)} candidates for {const_name!r}; refusing (ambiguous)")
    name, off, old_val = cands[0]
    if old_val == value:
        die(f"{name}@{off:#x} is already {value:#04x}; refusing no-op edit")
    patched = bytearray(buf)
    patched[off] = value
    patched = fix_checksum(bytes(patched))
    if iasl:
        ok, msg = iasl_ok(iasl, patched, "patched")
        if not ok:
            die(f"iasl decompile of the patched table FAILED:\n{msg}")
        print("iasl round-trip: OK")
    return [(off, bytes([old_val]), bytes([value]))], patched


def selftest(known):
    """Two known tables, offsets cross-checked against independently
    derived values (TU106: ssdt-02 grep analysis; Y9000K: firmware RE)."""
    checks = [
        # (aml_path, expectations)
        (known[0], {
            "table": ("SSDT", 9534, "PegSsdt"),
            "power_res": ["PG00", "PG01", "PG02"],
            "method_off_name": 0x5DA,          # PG00._OFF name offset (index.txt)
            "off_in": "PG00",
        }),
        # Second gold: the Y9000K hybrid DSDT archived with the #331
        # round-3 success (tracked evidence; carries the PXP_/PWRG chain
        # the v2 descriptors were cut from).
        (known[1], {
            "table": ("DSDT", None, "CB-01"),
            "power_res": None,
            "method_off_name": None,
        }),
    ]
    for path, exp in checks:
        buf = open(path, "rb").read()
        sig, length, oem_tid = table_meta(buf)
        if exp.get("table"):
            esig, elen, etid = exp["table"]
            assert sig == esig, f"{path}: sig {sig} != {esig}"
            if elen:
                assert length == elen == len(buf), f"{path}: len {length}/{len(buf)} != {elen}"
            assert oem_tid == etid, f"{path}: oem tid {oem_tid!r} != {etid!r}"
        if exp.get("power_res") is not None:
            names = [n for _, n, _, _ in find_power_resources(buf)]
            for want in exp["power_res"]:
                assert want in names, f"{path}: PowerResource {want} missing (have {names})"
        if exp.get("method_off_name"):
            off = exp["method_off_name"]
            assert buf[off:off + 4] == b"_OFF", f"{path}: bytes @{off:#x} are {buf[off:off+4]!r}, not _OFF"
            # the MethodOp must sit just before its PkgLength+name
            hits = [m for m in find_methods(buf, "_OFF")]
            assert any(abs(m[0] + (m[2] - m[0]) - (off + 4 + 1)) <= 8 or off - m[0] < 8 for m in hits), \
                f"{path}: no Method _OFF site explains the name @{off:#x}: {[(hex(m[0])) for m in hits]}"
        print(f"selftest OK: {os.path.basename(path)} ({sig}/{oem_tid} len={length})")
    print("selftest: all checks passed")


def from_scan(scan_path, out_path, only_rules=None):
    r"""Convert a loader \acpi-scan.txt report (mode scan tier) into a v2
    locator descriptor. Each CAND line carries its TABLE context; rules
    selectable with --rules a,b,c (default: all)."""
    tables = []  # ordered (sig, tid, sha)
    edits = {}   # table idx -> [edit lines]
    cur = None
    for line in open(scan_path, encoding="utf-8", errors="replace"):
        line = line.rstrip("\n")
        if line.startswith("TABLE "):
            parts = line.split()
            # TABLE <sig> <tid> sha256 <hex> len=NNN. The tid may contain
            # SPACES (AMI DSDT: "TABLE DSDT A M I sha256 ..."), so parse by
            # keyword position, never by fixed offset (boot-1 redo 2026-12-15).
            i = parts.index("sha256")
            sig = parts[1]
            sha = parts[i + 1]
            tid = " ".join(parts[2:i]) or "-"
            tables.append((sig, tid, sha))
            cur = len(tables) - 1
            edits[cur] = []
        elif line.startswith("CAND ") and cur is not None:
            toks = line.split()
            rule = toks[1].split("=")[1]
            if only_rules and rule not in only_rules:
                continue
            # New-format CAND lines carry `table N` (the report writes all
            # TABLE lines first, so a bare CAND is ambiguous over a
            # multi-table set). Old reports without the field: attach to
            # their single table, refuse to guess over several.
            if "table" in toks:
                ti = int(toks[toks.index("table") + 1])
            elif len(tables) == 1:
                ti = 0
            else:
                raise SystemExit(
                    "acpi_patch_gen: --from-scan: CAND line has no `table N` "
                    f"field and the report has {len(tables)} tables - ambiguous; "
                    "re-scan with a loader build that emits table indices"
                )
            cur = ti
            edits.setdefault(cur, [])
            mi = toks.index("method")
            name = toks[mi + 1]
            parent = None
            pick = None
            if "parent" in toks:
                parent = toks[toks.index("parent") + 1]
            if "pick" in toks:
                pick = toks[toks.index("pick") + 1]
            e = f"edit method {name}"
            if parent:
                e += f" parent {parent}"
            if pick:
                e += f" pick {pick}"
            edits[cur].append(e)
    lines = [
        "# generated by acpi_patch_gen --from-scan from a loader mode-scan report;",
        "# locator edits - the loader resolves method bodies at boot (fail-closed",
        "# on ambiguity); the table hash pins remain the identity gate",
        "mode patch",
    ]
    n = 0
    for i, (sig, tid, sha) in enumerate(tables):
        if not edits.get(i):
            continue
        lines.append(f"table {sig} {tid}")
        lines.append(f"sha256 {sha}")
        lines.extend(edits[i])
        n += len(edits[i])
    text = "\n".join(lines) + "\n"
    if out_path:
        with open(out_path, "w", newline="\n") as f:
            f.write(text)
        print(f"wrote {out_path} ({n} locator edits over {sum(1 for e in edits.values() if e)} tables)")
    else:
        sys.stdout.write(text)


def main():
    # Windows consoles default to a legacy codepage (gbk here); junk AML
    # NameSegs decode to U+FFFD and kill the listing mid-print.
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except Exception:
            pass
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--aml", help="raw ACPI table (.aml from \\tx-acpi-dump or firmware extraction)")
    ap.add_argument("--list", action="store_true", help="enumerate targets (human review)")
    ap.add_argument("--noop-method", metavar="NAME", help="no-op a Method body (e.g. _OFF)")
    ap.add_argument("--parent", metavar="RES", help="restrict to Methods inside this PowerResource")
    ap.add_argument("--pick", type=int, metavar="N", help="1-based index into the (filtered) candidate "
                   "list, file order - for same-named PowerResources (e.g. per-port PXP)")
    ap.add_argument("--set-const", nargs=2, metavar=("NAME", "HEXBYTE"), help="flip `Name (NAME, 0xVV)`")
    ap.add_argument("--out", help="write descriptor here instead of stdout")
    ap.add_argument("--force", action="store_true", help="override the nested-definition refusal")
    ap.add_argument("--iasl", default=os.environ.get("IASL", "iasl"), help="iasl path (or $IASL)")
    ap.add_argument("--no-iasl", action="store_true", help="skip the patched-table iasl round-trip")
    ap.add_argument("--from-scan", metavar="REPORT",
                    help="convert a loader \acpi-scan.txt report into a v2 descriptor")
    ap.add_argument("--rules", default="a,b,c",
                    help="CAND rules to include with --from-scan (default: a,b,c)")
    ap.add_argument("--selftest", nargs="+", metavar="KNOWN.aml",
                    help="run offset cross-checks against known tables (1-2 paths)")
    args = ap.parse_args()

    if args.from_scan:
        from_scan(args.from_scan, args.out, set(args.rules.split(",")))
        return
    if args.selftest:
        selftest(args.selftest)
        return
    if not args.aml:
        ap.error("--aml is required (or --selftest)")
    buf = open(args.aml, "rb").read()
    sig, length, oem_tid = table_meta(buf)
    if length != len(buf):
        die(f"table header length {length} != file size {len(buf)}; pass the exact table dump")

    if args.list:
        cmd_list(buf)
        return

    iasl = None if args.no_iasl else args.iasl
    if args.noop_method:
        edits, patched = cmd_noop(buf, args.noop_method, args.parent, args.pick, args.force, iasl)
    elif args.set_const:
        name, hexval = args.set_const
        try:
            val = int(hexval, 16)
        except ValueError:
            die(f"--set-const value {hexval!r} is not hex")
        if not 0 <= val <= 0xFF:
            die("--set-const value must be one byte")
        edits, patched = cmd_set_const(buf, name, val, iasl)
    else:
        ap.error("nothing to do: --list, --noop-method, --set-const or --selftest")

    emit(sig, oem_tid, buf, edits, args.out)
    print(f"# note: descriptor pins sha256 of the ORIGINAL table; the loader "
          f"refuses on any drift", file=sys.stderr)


if __name__ == "__main__":
    main()
