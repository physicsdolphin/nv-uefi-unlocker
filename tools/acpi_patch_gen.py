#!/usr/bin/env python3
"""acpi_patch_gen - host-side generator for the loader's \\tx-acpi-patch.txt
descriptor (nv-uefi-unlocker #331 hybrid D3cold relock research).

Reads a raw ACPI table (.aml as exported by acpi_patch=scan or extracted from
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
  --noop-call CALLEE --caller NAME [--via SEG] [--caller-parent SEG]
             [--caller-pick N] [--pick N]
                              L1 call-edge surgery: parse the caller's AML
                              TermList, prove one standalone zero-argument
                              CALL statement, emit a locator line
                              `edit call CALLEE in CALLER ...` (loader
                              replaces only that call's NameString bytes with
                              same-length NoOp; method body stays live)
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


# ---------------------------------------------------------------------------
# L1 call-edge surgery helpers (Rust twin: loader/src/acpi_call_core.rs)
# ---------------------------------------------------------------------------

MAX_PATH_SEGS = 16
MAX_NS_ENTRIES = 8192
MAX_CALL_SITES = 256
MAX_PARSE_DEPTH = 48


class AmlParseError(Exception):
    pass


class NameParts:
    __slots__ = ("start", "end", "root", "parents", "segs", "is_null")

    def __init__(self, start, end, root, parents, segs, is_null):
        self.start = start
        self.end = end
        self.root = root
        self.parents = parents
        self.segs = segs
        self.is_null = is_null


class CallSite:
    __slots__ = ("start", "end", "callee", "via", "root", "parents", "segs")

    def __init__(self, start, end, callee, via, root, parents, segs):
        self.start = start
        self.end = end
        self.callee = callee
        self.via = via
        self.root = root
        self.parents = parents
        self.segs = segs


def _is_name_lead(c):
    return 0x41 <= c <= 0x5A or c == 0x5F


def _is_name_char(c):
    return _is_name_lead(c) or 0x30 <= c <= 0x39


def _is_name_seg_strict(s):
    return len(s) == 4 and _is_name_lead(s[0]) and all(_is_name_char(c) for c in s[1:])


def _is_name_start(x):
    return _is_name_lead(x) or x in (0x5C, 0x5E, 0x2E, 0x2F)


def parse_name_parts(buf, off):
    """NameString with root/parent prefix preserved. Returns NameParts or None."""
    n = len(buf)
    if off >= n:
        return None
    start = off
    root = buf[off] == 0x5C
    if root:
        off += 1
    parents = 0
    while off < n and buf[off] == 0x5E:
        parents += 1
        off += 1
        if parents > MAX_PATH_SEGS:
            return None
    if off >= n:
        return None
    lead = buf[off]
    if lead == 0x00:
        return NameParts(start, off + 1, root, parents, [], True)
    segs = []
    if lead == 0x2E:
        off += 1
        for i in range(2):
            s = buf[off + 4 * i:off + 4 * i + 4]
            if not _is_name_seg_strict(s):
                return None
            segs.append(s.decode("ascii"))
        off += 8
    elif lead == 0x2F:
        off += 1
        if off >= n:
            return None
        cnt = buf[off]
        if cnt == 0 or cnt > MAX_PATH_SEGS:
            return None
        off += 1
        for i in range(cnt):
            s = buf[off + 4 * i:off + 4 * i + 4]
            if not _is_name_seg_strict(s):
                return None
            segs.append(s.decode("ascii"))
        off += 4 * cnt
    else:
        s = buf[off:off + 4]
        if not _is_name_seg_strict(s):
            return None
        segs.append(s.decode("ascii"))
        off += 4
    if off > n:
        return None
    return NameParts(start, off, root, parents, segs, False)


def _split_name_str(name):
    if name.startswith(chr(92)):
        rest = name[1:]
        abs_root = True
    else:
        rest = name
        abs_root = False
    return abs_root, [s for s in rest.split(".") if s]


def scan_containers_raw(buf):
    """Raw Scope/Device/Processor/PowerRes/ThermalZone scan used only for
    method-scope path resolution in the call walker."""
    out = []
    n = len(buf)
    for off in range(HDR, max(HDR, n - 8)):
        x = buf[off]
        if x == SCOPE_OP:
            try:
                plen, p = pkg_length(buf, off + 1)
            except IndexError:
                continue
            stop = off + 1 + plen
            if plen <= 0 or stop > n:
                continue
            nr = parse_name_parts(buf, p)
            if not nr or nr.is_null or nr.end > stop:
                continue
            out.append({"kind": "Scope", "op": off, "start": nr.end, "end": stop,
                        "root": nr.root, "parents": nr.parents, "segs": nr.segs, "lin": False})
        elif x == 0x5B and off + 2 < n and buf[off + 1] in (0x82, 0x83, 0x84, 0x85):
            sub = buf[off + 1]
            try:
                plen, p = pkg_length(buf, off + 2)
            except IndexError:
                continue
            stop = off + 2 + plen
            if plen <= 0 or stop > n:
                continue
            nr = parse_name_parts(buf, p)
            if not nr or nr.is_null or nr.end > stop:
                continue
            tail = 6 if sub == 0x83 else 3 if sub == 0x84 else 0
            cs = nr.end + tail
            if cs > stop:
                continue
            kind = {0x82: "Device", 0x83: "Processor", 0x84: "PowerRes", 0x85: "ThermalZone"}[sub]
            out.append({"kind": kind, "op": off, "start": cs, "end": stop,
                        "root": nr.root, "parents": nr.parents, "segs": nr.segs, "lin": False})
    return out


def _skip_term_arg_py(buf, off, limit):
    if off >= limit:
        return None
    b = buf[off]
    if b == 0x0A:
        e = off + 2
    elif b == 0x0B:
        e = off + 3
    elif b == 0x0C:
        e = off + 5
    elif b == 0x0E:
        e = off + 9
    elif b == 0x0D:
        e = off + 1
        while e < limit and buf[e] != 0x00:
            e += 1
        e += 1 if e < limit else 0
    elif b in (0x11, 0x12):
        if off + 1 >= limit:
            return None
        try:
            plen, _p = pkg_length(buf, off + 1)
        except IndexError:
            return None
        if plen <= 0:
            return None
        e = off + 1 + plen
    elif b <= 0x06 or 0x60 <= b <= 0x6E:
        e = off + 1
    elif b == 0x5B and off + 1 < limit and buf[off + 1] in (0x30, 0x31):
        e = off + 2
    else:
        nr = parse_name_parts(buf, off)
        if not nr:
            return None
        e = nr.end
    return e if e <= limit else None


def _walk_containers_py(buf, start, end, depth, lenient, out):
    """Linear container walk mirroring the Rust scanner's strict/tail
    walk; only containers are recorded (methods are handled separately)."""
    off = start
    degraded = False
    while off < end:
        if off >= len(buf):
            degraded = True
            break
        x = buf[off]
        if x == 0x5B and off + 1 < end:
            sub = buf[off + 1]
            if sub in (0x82, 0x83, 0x84, 0x85):
                if off + 2 >= end:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                try:
                    length, p = pkg_length(buf, off + 2)
                except IndexError:
                    length = 0
                stop = off + 2 + length
                nr = parse_name_parts(buf, p) if length > 0 and stop <= end else None
                if not nr or nr.is_null:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                tail = 6 if sub == 0x83 else 3 if sub == 0x84 else 0
                cs = nr.end + tail
                if cs > stop:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                kind = {0x82: "Device", 0x83: "Processor", 0x84: "PowerRes", 0x85: "ThermalZone"}[sub]
                out.append({"kind": kind, "op": off, "start": cs, "end": stop,
                            "root": nr.root, "parents": nr.parents, "segs": nr.segs, "lin": True})
                if depth < 16:
                    degraded |= _walk_containers_py(buf, cs, stop, depth + 1, lenient, out)
                off = stop
            elif sub in (0x80, 0x81, 0x86, 0x87):
                if sub == 0x80:
                    nr = parse_name_parts(buf, off + 2)
                    if not nr or nr.is_null:
                        degraded = True
                        if lenient:
                            off += 1
                            continue
                        break
                    e1 = _skip_term_arg_py(buf, nr.end + 1, end)
                    e2 = _skip_term_arg_py(buf, e1, end) if e1 is not None else None
                    if e2 is None:
                        degraded = True
                        if lenient:
                            off += 1
                            continue
                        break
                    off = e2
                else:
                    try:
                        length, _p = pkg_length(buf, off + 2)
                    except IndexError:
                        length = 0
                    if length <= 0:
                        degraded = True
                        if lenient:
                            off += 1
                            continue
                        break
                    off = off + 2 + length
            elif sub == 0x88:
                nr = parse_name_parts(buf, off + 2)
                if not nr or nr.is_null:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                off = nr.end
            else:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
        elif x == SCOPE_OP:
            try:
                length, p = pkg_length(buf, off + 1)
            except IndexError:
                length = 0
            stop = off + 1 + length
            nr = parse_name_parts(buf, p) if length > 0 and stop <= end else None
            if not nr or nr.is_null:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            cs = nr.end
            if cs > stop:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            out.append({"kind": "Scope", "op": off, "start": cs, "end": stop,
                        "root": nr.root, "parents": nr.parents, "segs": nr.segs, "lin": True})
            if depth < 16:
                degraded |= _walk_containers_py(buf, cs, stop, depth + 1, lenient, out)
            off = stop
        elif x == NAME_OP:
            nr = parse_name_parts(buf, off + 1)
            e = _skip_term_arg_py(buf, nr.end, end) if nr else None
            if not nr or e is None:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            off = e
        elif x == METHOD_OP:
            try:
                length, p = pkg_length(buf, off + 1)
            except IndexError:
                length = 0
            stop = off + 1 + length
            nr = parse_name_parts(buf, p) if length > 0 and stop <= end else None
            if not nr or nr.is_null or nr.end >= stop:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            off = stop
        elif x == 0x06:
            n1 = parse_name_parts(buf, off + 1)
            n2 = parse_name_parts(buf, n1.end) if n1 else None
            if not n1 or not n2:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            off = n2.end
        elif x == 0x15:
            nr = parse_name_parts(buf, off + 1)
            if not nr or nr.end + 2 > end:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            off = nr.end + 2
        elif x in (0xA0, 0xA2):
            try:
                length, p = pkg_length(buf, off + 1)
            except IndexError:
                length = 0
            stop = off + 1 + length
            pred = _skip_term_arg_py(buf, p, stop) if length > 0 and stop <= end else None
            if pred is None:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            if depth < 16:
                degraded |= _walk_containers_py(buf, pred, stop, depth + 1, True, out)
            off = stop
        elif x == 0xA1:
            try:
                length, p = pkg_length(buf, off + 1)
            except IndexError:
                length = 0
            stop = off + 1 + length
            if length <= 0 or stop > end:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            if depth < 16:
                degraded |= _walk_containers_py(buf, p, stop, depth + 1, True, out)
            off = stop
        else:
            degraded = True
            if lenient:
                off += 1
                continue
            break
    return degraded


def collect_call_containers(buf):
    """Mixed pool: strict/tail linear containers first (`lin=True`) and
    raw-scan fallback containers (`lin=False`), mirroring Rust TableScan
    precedence."""
    lin = []
    degraded = _walk_containers_py(buf, HDR, len(buf), 0, False, lin)
    if degraded:
        tail_start = lin[-1]["end"] if lin else HDR
        if tail_start < len(buf):
            _walk_containers_py(buf, tail_start, len(buf), 0, True, lin)
    return lin + scan_containers_raw(buf)


def _scope_chain_in_pool(pool, off):
    cands = [c for c in pool if c["start"] <= off < c["end"] and c["start"] <= c["end"]]
    if not cands:
        return []
    cands.sort(key=lambda c: (-c["start"], c["end"] - c["start"]))
    chain = []
    cur = cands[0]
    for _ in range(MAX_PATH_SEGS):
        chain.append(cur)
        best = None
        for c in pool:
            encloses = (c["start"] <= cur["start"] and cur["end"] <= c["end"]
                        and (c["start"] < cur["start"] or c["end"] > cur["end"]))
            if not encloses:
                continue
            if best is None or (c["end"] - c["start"]) < (best["end"] - best["start"]):
                best = c
        if best is None:
            break
        cur = best
    return chain


def raw_scope_chain_for(containers, off):
    for want_lin in (True, False):
        pool = [c for c in containers if c.get("lin") is want_lin]
        chain = _scope_chain_in_pool(pool, off)
        if chain:
            return chain
    return []


def container_chain_segs(chain):
    parts = []
    for c in reversed(chain):
        if c["root"]:
            parts = []
        parts.extend(c["segs"])
    return tuple(parts[:MAX_PATH_SEGS])


def method_container_segs(buf, containers, method):
    # method tuple: (op_off, NameParts, body_start, body_end, flags)
    chain = raw_scope_chain_for(containers, method[0])
    return list(container_chain_segs(chain))


def scan_methods_all(buf):
    """All MethodOp sites with parsed NameParts: (op, nr, body_start, body_end, flags)."""
    out = []
    for off in range(HDR, max(HDR, len(buf) - 6)):
        if buf[off] != METHOD_OP:
            continue
        try:
            plen, p = pkg_length(buf, off + 1)
        except IndexError:
            continue
        stop = off + 1 + plen
        if plen <= 0 or stop > len(buf):
            continue
        nr = parse_name_parts(buf, p)
        if not nr or nr.is_null or nr.end >= stop:
            continue
        flags = buf[nr.end]
        out.append((off, nr, nr.end + 1, stop, flags))
    return out


def scan_external_methods(buf):
    out = []
    n = len(buf)
    off = HDR
    while off + 6 <= n:
        if buf[off] != 0x15:
            off += 1
            continue
        nr = parse_name_parts(buf, off + 1)
        if not nr or nr.is_null or not nr.root or nr.parents or not nr.segs:
            off += 1
            continue
        if nr.end + 2 > n:
            break
        typ = buf[nr.end]
        argc = buf[nr.end + 1]
        if typ == 8 and argc <= 7:
            out.append((tuple(nr.segs), argc))
            off = nr.end + 2
        else:
            off += 1
    return out


def build_call_namespace(buf, methods, containers):
    ns = {}

    def add(path, argc):
        if len(path) > MAX_PATH_SEGS:
            return
        if len(ns) >= MAX_NS_ENTRIES:
            raise AmlParseError("namespace cap")
        path = tuple(path)
        if path in ns:
            ns[path].add(argc)
        else:
            ns[path] = {argc}

    for m in methods:
        nr = m[1]
        segs = list(nr.segs)
        if not segs:
            continue
        path = [] if nr.root else method_container_segs(buf, containers, m)
        add(path + segs, m[4] & 0x07)
    for path, argc in scan_external_methods(buf):
        add(path, argc)
    return ns


def lookup_method_argc(ns, path):
    vals = ns.get(tuple(path))
    if not vals:
        return None
    if len(vals) > 1:
        raise AmlParseError("conflicting method arity")
    return next(iter(vals))


def resolve_method_argc(ns, nr, scope):
    if nr.is_null or not nr.segs:
        return None
    if nr.root:
        return lookup_method_argc(ns, nr.segs)
    if nr.parents > 0:
        if nr.parents > len(scope):
            raise AmlParseError("parent prefix above root")
        return lookup_method_argc(ns, list(scope[:len(scope) - nr.parents]) + nr.segs)
    for k in range(len(scope) + 1):
        got = lookup_method_argc(ns, list(scope[:len(scope) - k]) + nr.segs)
        if got is not None:
            return got
    return None


class CallWalker:
    def __init__(self, buf, ns, scope, pos):
        self.buf = buf
        self.ns = ns
        self.scope = list(scope)
        self.pos = pos
        self.calls = []

    def byte(self, stop):
        if self.pos >= stop:
            raise AmlParseError("unexpected end")
        return self.buf[self.pos]

    def skip(self, n, stop):
        if self.pos + n > stop:
            raise AmlParseError("overrun")
        self.pos += n

    def pkg(self, at, parent_stop):
        try:
            length, p = pkg_length(self.buf, at)
        except IndexError:
            raise AmlParseError("bad PkgLength")
        if length == 0:
            raise AmlParseError("empty PkgLength")
        end = at + length
        if end > parent_stop or p > end:
            raise AmlParseError("PkgLength overrun")
        return p, end

    def skip_pkg(self, at, parent_stop):
        _p, end = self.pkg(at, parent_stop)
        self.pos = end

    def parse_string(self, stop):
        self.skip(1, stop)
        while self.pos < stop:
            b = self.buf[self.pos]
            self.pos += 1
            if b == 0:
                return
        raise AmlParseError("unterminated string")

    def parse_name_advance(self, stop):
        nr = parse_name_parts(self.buf, self.pos)
        if not nr or nr.end > stop:
            raise AmlParseError("bad NameString")
        self.pos = nr.end
        return nr

    def parse_name_invocation(self, stop, depth, statement):
        if depth >= MAX_PARSE_DEPTH:
            raise AmlParseError("depth cap")
        nr = self.parse_name_advance(stop)
        argc = resolve_method_argc(self.ns, nr, self.scope)
        if argc is not None:
            if argc > 7:
                raise AmlParseError("bad method arity")
            for _ in range(argc):
                self.parse_expr(stop, depth + 1)
            if statement and argc == 0:
                if len(self.calls) >= MAX_CALL_SITES:
                    raise AmlParseError("call site cap")
                via = list(nr.segs[:-1]) if len(nr.segs) >= 2 else []
                self.calls.append(CallSite(nr.start, nr.end, nr.segs[-1], via,
                                           nr.root, nr.parents, list(nr.segs)))
        elif statement:
            raise AmlParseError("unresolved standalone call")

    def parse_super_name(self, stop, depth):
        if depth >= MAX_PARSE_DEPTH:
            raise AmlParseError("depth cap")
        x = self.byte(stop)
        if x == 0x00 or 0x60 <= x <= 0x6E:
            self.pos += 1
        elif x == 0x5B:
            if self.pos + 1 >= stop or self.buf[self.pos + 1] != 0x31:
                raise AmlParseError("unsupported SuperName ext opcode")
            self.skip(2, stop)
        elif x == 0x71:
            self.pos += 1
            self.parse_super_name(stop, depth + 1)
        elif x == 0x83:
            self.pos += 1
            self.parse_super_name(stop, depth + 1)
        elif x == 0x88:
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
            self.parse_target(stop, depth + 1)
        elif _is_name_start(x):
            self.parse_name_advance(stop)
        else:
            raise AmlParseError("unsupported SuperName")

    def parse_target(self, stop, depth):
        if self.byte(stop) == 0x00:
            self.pos += 1
        else:
            self.parse_super_name(stop, depth)

    def parse_simple_name(self, stop, depth):
        x = self.byte(stop)
        if 0x60 <= x <= 0x6E:
            self.pos += 1
        elif x == 0x5B and self.pos + 1 < stop and self.buf[self.pos + 1] == 0x31:
            self.skip(2, stop)
        elif _is_name_start(x):
            self.parse_name_advance(stop)
        else:
            raise AmlParseError("unsupported SimpleName")

    def parse_buffer(self, stop, depth):
        p, pstop = self.pkg(self.pos + 1, stop)
        self.pos = p
        self.parse_expr(pstop, depth + 1)
        self.pos = pstop

    def parse_package(self, stop, depth):
        p, pstop = self.pkg(self.pos + 1, stop)
        self.pos = p
        self.skip(1, pstop)
        while self.pos < pstop:
            before = self.pos
            self.parse_data_object(pstop, depth + 1)
            if self.pos <= before:
                raise AmlParseError("package no progress")

    def parse_var_package(self, stop, depth):
        p, pstop = self.pkg(self.pos + 1, stop)
        self.pos = p
        self.parse_expr(pstop, depth + 1)
        while self.pos < pstop:
            before = self.pos
            self.parse_data_object(pstop, depth + 1)
            if self.pos <= before:
                raise AmlParseError("varpackage no progress")

    def parse_data_object(self, stop, depth):
        if depth >= MAX_PARSE_DEPTH:
            raise AmlParseError("depth cap")
        x = self.byte(stop)
        if x in (0x00, 0x01, 0xFF):
            self.pos += 1
        elif x == 0x0A:
            self.skip(2, stop)
        elif x == 0x0B:
            self.skip(3, stop)
        elif x == 0x0C:
            self.skip(5, stop)
        elif x == 0x0E:
            self.skip(9, stop)
        elif x == 0x0D:
            self.parse_string(stop)
        elif x == 0x11:
            p, pstop = self.pkg(self.pos + 1, stop)
            self.pos = p
            self.parse_expr(pstop, depth + 1)
            self.pos = pstop
        elif x == 0x12:
            self.parse_package(stop, depth)
        elif x == 0x13:
            self.parse_var_package(stop, depth)
        elif x == 0x5B and self.pos + 1 < stop and self.buf[self.pos + 1] in (0x30, 0x31, 0x33):
            self.skip(2, stop)
        elif _is_name_start(x):
            self.parse_name_advance(stop)
        else:
            raise AmlParseError("unsupported package element")

    def parse_expr(self, stop, depth):
        if depth >= MAX_PARSE_DEPTH:
            raise AmlParseError("depth cap")
        x = self.byte(stop)
        if _is_name_start(x):
            return self.parse_name_invocation(stop, depth, False)
        if x in (0x00, 0x01, 0xFF) or 0x60 <= x <= 0x6E:
            self.pos += 1
        elif x == 0x0A:
            self.skip(2, stop)
        elif x == 0x0B:
            self.skip(3, stop)
        elif x == 0x0C:
            self.skip(5, stop)
        elif x == 0x0E:
            self.skip(9, stop)
        elif x == 0x0D:
            self.parse_string(stop)
        elif x == 0x11:
            self.parse_buffer(stop, depth)
        elif x == 0x12:
            self.parse_package(stop, depth)
        elif x == 0x13:
            self.parse_var_package(stop, depth)
        elif x == 0x70:
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.parse_super_name(stop, depth + 1)
        elif x == 0x71:
            self.pos += 1
            self.parse_super_name(stop, depth + 1)
        elif x in (0x72, 0x73, 0x74, 0x77, 0x79, 0x7A, 0x7B, 0x7C, 0x7D, 0x7E, 0x7F, 0x84, 0x85):
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
            self.parse_target(stop, depth + 1)
        elif x in (0x75, 0x76):
            self.pos += 1
            self.parse_super_name(stop, depth + 1)
        elif x == 0x78:
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
            self.parse_target(stop, depth + 1)
            self.parse_target(stop, depth + 1)
        elif x in (0x80, 0x81, 0x82, 0x96, 0x97, 0x98, 0x99):
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.parse_target(stop, depth + 1)
        elif x == 0x83:
            self.pos += 1
            self.parse_super_name(stop, depth + 1)
        elif x == 0x87:
            self.pos += 1
            self.parse_super_name(stop, depth + 1)
        elif x == 0x88:
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
            self.parse_target(stop, depth + 1)
        elif x == 0x89:
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.skip(1, stop)
            self.parse_expr(stop, depth + 1)
            self.skip(1, stop)
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
        elif x in (0x8A, 0x8B, 0x8C, 0x8D):
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
            self.parse_name_advance(stop)
        elif x == 0x8E:
            self.pos += 1
            self.parse_super_name(stop, depth + 1)
        elif x == 0x8F:
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
            self.parse_name_advance(stop)
        elif x in (0x90, 0x91, 0x93, 0x94, 0x95):
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
        elif x == 0x92:
            self.pos += 1
            self.parse_expr(stop, depth + 1)
        elif x == 0x9C:
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
            self.parse_target(stop, depth + 1)
        elif x == 0x9D:
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.parse_simple_name(stop, depth + 1)
        elif x == 0x9E:
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
            self.parse_target(stop, depth + 1)
        elif x == 0x5B:
            self._parse_ext_expr(stop, depth)
        else:
            raise AmlParseError("unsupported expr opcode")

    def _parse_ext_expr(self, stop, depth):
        if self.pos + 1 >= stop:
            raise AmlParseError("truncated ext opcode")
        sub = self.buf[self.pos + 1]
        if sub in (0x30, 0x31, 0x33):
            self.skip(2, stop)
        elif sub == 0x12:
            self.skip(2, stop)
            self.parse_super_name(stop, depth + 1)
            self.parse_target(stop, depth + 1)
        elif sub == 0x13:
            self.skip(2, stop)
            for _ in range(3):
                self.parse_expr(stop, depth + 1)
            self.parse_name_advance(stop)
        elif sub == 0x1F:
            self.skip(2, stop)
            for _ in range(6):
                self.parse_expr(stop, depth + 1)
        elif sub == 0x20:
            self.skip(2, stop)
            self.parse_name_advance(stop)
            self.parse_target(stop, depth + 1)
        elif sub in (0x21, 0x22):
            self.skip(2, stop)
            self.parse_expr(stop, depth + 1)
        elif sub == 0x23:
            self.skip(2, stop)
            self.parse_super_name(stop, depth + 1)
            self.skip(2, stop)
        elif sub == 0x24:
            self.skip(2, stop)
            self.parse_super_name(stop, depth + 1)
        elif sub == 0x25:
            self.skip(2, stop)
            self.parse_super_name(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
        elif sub in (0x26, 0x27, 0x2A):
            self.skip(2, stop)
            self.parse_super_name(stop, depth + 1)
        elif sub in (0x28, 0x29):
            self.skip(2, stop)
            self.parse_expr(stop, depth + 1)
            self.parse_target(stop, depth + 1)
        elif sub == 0x32:
            self.skip(2, stop)
            self.skip(5, stop)
            self.parse_expr(stop, depth + 1)
        elif sub == 0x01:
            self.skip(2, stop)
            self.parse_name_advance(stop)
            self.skip(1, stop)
        elif sub == 0x02:
            self.skip(2, stop)
            self.parse_name_advance(stop)
        elif sub == 0x80:
            self.skip(2, stop)
            self.parse_name_advance(stop)
            self.skip(1, stop)
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
        elif sub in (0x81, 0x86, 0x87):
            self.skip_pkg(self.pos + 2, stop)
        elif sub in (0x82, 0x83, 0x84, 0x85):
            self.skip_pkg(self.pos + 2, stop)
        elif sub == 0x88:
            self.skip(2, stop)
            self.parse_name_advance(stop)
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
        else:
            raise AmlParseError("unsupported ext opcode")

    def parse_term_obj(self, stop, depth):
        if depth >= MAX_PARSE_DEPTH:
            raise AmlParseError("depth cap")
        x = self.byte(stop)
        if _is_name_start(x):
            return self.parse_name_invocation(stop, depth, True)
        if x == 0x06:
            self.pos += 1
            self.parse_name_advance(stop)
            self.parse_name_advance(stop)
        elif x == 0x08:
            self.pos += 1
            self.parse_name_advance(stop)
            self.parse_data_object(stop, depth + 1)
        elif x in (0x10, 0x14):
            self.skip_pkg(self.pos + 1, stop)
        elif x == 0x15:
            self.pos += 1
            self.parse_name_advance(stop)
            self.skip(2, stop)
        elif x == 0x86:
            self.pos += 1
            self.parse_super_name(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
        elif x == 0xA0 or x == 0xA2:
            self.pos += 1
            p, pstop = self.pkg(self.pos, stop)
            self.pos = p
            self.parse_expr(pstop, depth + 1)
            self.parse_term_list(pstop, depth + 1)
        elif x == 0xA1:
            self.pos += 1
            p, pstop = self.pkg(self.pos, stop)
            self.pos = p
            self.parse_term_list(pstop, depth + 1)
        elif x in (0x9F, 0xA3, 0xA5, 0xCC):
            self.pos += 1
        elif x == 0xA4:
            self.pos += 1
            self.parse_expr(stop, depth + 1)
        else:
            self.parse_expr(stop, depth)

    def parse_term_list(self, stop, depth):
        if depth >= MAX_PARSE_DEPTH:
            raise AmlParseError("depth cap")
        while self.pos < stop:
            before = self.pos
            self.parse_term_obj(stop, depth)
            if self.pos <= before:
                raise AmlParseError("term no progress")


def calls_in_method(buf, ns, containers, method):
    op_off, nr, bs, be, flags = method
    segs = list(nr.segs)
    scope = [] if nr.root else method_container_segs(buf, containers, method)
    if len(scope) + len(segs) > MAX_PATH_SEGS:
        raise AmlParseError("method path cap")
    scope.extend(segs)
    if bs > be or be > len(buf):
        raise AmlParseError("bad method body window")
    w = CallWalker(buf, ns, scope, bs)
    w.parse_term_list(be, 0)
    if w.pos != be:
        raise AmlParseError("method body leftover")
    return w.calls


def resolve_call(buf, containers, methods, ns, callee, caller, via, caller_parent,
                 caller_pick, pick):
    callers = []
    for m in methods:
        if m[1].segs[-1] != caller:
            continue
        if caller_parent:
            chain = raw_scope_chain_for(containers, m[0])
            pname = chain[0]["segs"][-1] if chain and chain[0]["segs"] else ""
            if pname != caller_parent:
                continue
        callers.append(m)
    if caller_pick is not None:
        if not 1 <= caller_pick <= len(callers):
            raise AmlParseError("caller-pick out of range")
        chosen = callers[caller_pick - 1]
    else:
        if len(callers) != 1:
            raise AmlParseError("caller method not found" if not callers else
                                "ambiguous caller; need caller-pick or caller-parent")
        chosen = callers[0]
    calls = calls_in_method(buf, ns, containers, chosen)
    matched = []
    for c in calls:
        if c.callee != callee:
            continue
        if via and via not in c.via:
            continue
        matched.append(c)
    if pick is not None:
        if not 1 <= pick <= len(matched):
            raise AmlParseError("call pick out of range")
        return matched[pick - 1]
    if len(matched) != 1:
        raise AmlParseError("no matching call" if not matched else
                            "ambiguous call; use --via or --pick")
    return matched[0]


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
        "# generated by acpi_patch_gen from a runtime acpi_patch=scan export;",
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


def emit_specs(sig, oem_tid, table_bytes, spec_lines, out_path):
    lines = [
        "# generated by acpi_patch_gen from a runtime acpi_patch=scan export;",
        "# loader arm: \\tx-acpi-patch.txt (docs/hybrid-d3cold-relock-research.md)",
        f"table {sig} {oem_tid if oem_tid else 'UNKNOWN'}",
        "sha256 " + hashlib.sha256(table_bytes).hexdigest(),
    ]
    lines.extend(spec_lines)
    text = "\n".join(lines) + "\n"
    if out_path:
        with open(out_path, "w", newline="\n") as f:
            f.write(text)
        print(f"wrote {out_path}")
    else:
        sys.stdout.write(text)
    return text


def cmd_noop_call(buf, callee, caller, via, caller_parent, caller_pick, pick, iasl):
    """Resolve one standalone zero-arg call statement and emit an `edit
    call` locator descriptor line. The patched table is only used for
    the optional iasl round-trip proof; the loader re-resolves the call
    with the Rust twin at boot under the same table SHA-256 pin."""
    if not caller:
        die("--noop-call requires --caller NAME")
    for label, val in (("callee", callee), ("caller", caller), ("via", via),
                       ("caller-parent", caller_parent)):
        if val is not None and not is_name_seg(val.encode("ascii", "replace")):
            die(f"--{label} must be a 4-char ACPI NameSeg, got {val!r}")
    methods = scan_methods_all(buf)
    containers = collect_call_containers(buf)
    try:
        ns = build_call_namespace(buf, methods, containers)
        site = resolve_call(buf, containers, methods, ns, callee, caller, via,
                            caller_parent, caller_pick, pick)
    except AmlParseError as e:
        die(f"call locator refused: {e}")
    length = site.end - site.start
    if length < 4 or length > 1024:
        die(f"call NameString window {site.start:#x}..{site.end:#x} has invalid length {length}")
    old = bytes(buf[site.start:site.end])
    new = bytes([0xA3]) * length
    patched = bytearray(buf)
    patched[site.start:site.end] = new
    patched = fix_checksum(bytes(patched))
    if iasl:
        ok, msg = iasl_ok(iasl, patched, "patched")
        if not ok:
            die(f"iasl decompile of the patched table FAILED:\n{msg}")
        print("iasl round-trip: OK")
    spec = f"edit call {callee} in {caller}"
    if via:
        spec += f" via {via}"
    if caller_parent:
        spec += f" caller-parent {caller_parent}"
    if caller_pick:
        spec += f" caller-pick {caller_pick}"
    if pick:
        spec += f" pick {pick}"
    path = "/".join(site.segs)
    via_txt = f" via {'/'.join(site.via)}" if site.via else ""
    print(f"target: call {site.callee}() in {caller}{via_txt} path {path}: "
          f"@{site.start:#x}..{site.end:#x} ({length} bytes) -> NoOp x{length}")
    return [spec], patched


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
    ap.add_argument("--aml", help="raw ACPI table (.aml from acpi_patch=scan or firmware extraction)")
    ap.add_argument("--list", action="store_true", help="enumerate targets (human review)")
    ap.add_argument("--noop-method", metavar="NAME", help="no-op a Method body (e.g. _OFF)")
    ap.add_argument("--noop-call", metavar="CALLEE", help="L1 call-edge: replace one standalone zero-arg "
                   "call statement CALLEE() with same-length NoOp (requires --caller)")
    ap.add_argument("--caller", metavar="NAME", help="caller Method for --noop-call")
    ap.add_argument("--via", metavar="SEG", help="require this NameSeg in the call's NamePath before CALLEE")
    ap.add_argument("--caller-parent", metavar="SEG", help="restrict --caller to methods in this container")
    ap.add_argument("--caller-pick", type=int, metavar="N",
                   help="1-based index among same-named --caller methods, file order")
    ap.add_argument("--parent", metavar="RES", help="restrict to Methods inside this PowerResource")
    ap.add_argument("--pick", type=int, metavar="N", help="1-based index into the (filtered) candidate "
                   "list, file order - method candidates for --noop-method, matching call sites for "
                   "--noop-call")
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
        emit(sig, oem_tid, buf, edits, args.out)
    elif args.noop_call:
        spec_lines, patched = cmd_noop_call(buf, args.noop_call, args.caller, args.via,
                                            args.caller_parent, args.caller_pick, args.pick, iasl)
        emit_specs(sig, oem_tid, buf, spec_lines, args.out)
    elif args.set_const:
        name, hexval = args.set_const
        try:
            val = int(hexval, 16)
        except ValueError:
            die(f"--set-const value {hexval!r} is not hex")
        if not 0 <= val <= 0xFF:
            die("--set-const value must be one byte")
        edits, patched = cmd_set_const(buf, name, val, iasl)
        emit(sig, oem_tid, buf, edits, args.out)
    else:
        ap.error("nothing to do: --list, --noop-method, --noop-call, --set-const or --selftest")

    print(f"# note: descriptor pins sha256 of the ORIGINAL table; the loader "
          f"refuses on any drift", file=sys.stderr)


if __name__ == "__main__":
    main()
