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
# Mirror loader/src/acpi_patch_core.rs descriptor caps (Q44).
MAX_DESCS = 16
MAX_EDITS = 128
MAX_EDIT_BYTES = 1024
MAX_TABLE = 16 * 1024 * 1024
MAX_NAMED_NAMES = 16384
MAX_OPAQUE_RANGES = 16384
MAX_DATA_SEGS = 8192
METHOD_OP = 0x14
NAME_OP = 0x08
POWERRES_OP = b"\x5b\x84"
DEVICE_OP = b"\x5b\x82"
OPREGION_OP = b"\x5b\x80"
SCOPE_OP = 0x10
BUFFER_OP = 0x11
PACKAGE_OP = 0x12
BYTE_OP = 0x0A
WORD_OP = 0x0B
DWORD_OP = 0x0C


def die(msg):
    sys.exit(f"acpi_patch_gen: {msg}")


def _check_meta_text(sig, oem_tid, where):
    """Q98: reject control/non-ASCII table metadata before it reaches a
    line-oriented descriptor or report parser."""
    if len(sig) != 4 or any(ord(c) < 0x21 or ord(c) > 0x7e for c in sig):
        die(f"{where}: signature contains control/non-printable/space character: {sig!r} - refusing")
    if any(ord(c) < 0x20 or ord(c) > 0x7e for c in oem_tid):
        die(f"{where}: OEM table id contains control/non-printable character: {oem_tid!r} - refusing")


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


def is_nameseg_strict(s):
    """ACPI NameSeg grammar (Q67): first char A-Z/_, rest A-Z/0-9/_."""
    return (isinstance(s, str) and len(s) == 4
            and (0x41 <= ord(s[0]) <= 0x5A or s[0] == "_")
            and all(0x41 <= ord(c) <= 0x5A or 0x30 <= ord(c) <= 0x39 or c == "_"
                    for c in s[1:]))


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
    """All structural MethodOp sites: (op_off, name, body_start, body_end,
    flags). Uses the structural scanner (skips opaque Method bodies and
    Buffer/Package/String payloads) so false 0x14 bytes cannot enter."""
    out = []
    for off, nr, body_start, body_end, flags, name in _scan_methods_struct(buf):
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
    """Structural `Name (X, 0xVV)` sites: (name, byte_off_of_data, value).
    Only simple NameOp NameSeg ByteOp forms from the structural scanner
    (data bytes inside Buffers/Strings/Method bodies never qualify)."""
    sites = []
    scan_structure(buf, byte_sites=sites)
    seen = set()
    out = []
    for name, off, val in sorted(sites, key=lambda x: x[1]):
        if off in seen:
            continue
        seen.add(off)
        out.append((name, off, val))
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
            root_scope = (nr is not None and nr.is_null and nr.root
                          and nr.parents == 0 and not nr.segs)
            if not nr or (nr.is_null and not root_scope) or nr.end > stop:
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


# 表达式 TermArg 递归跳过深度上限，与 Rust 侧 TERM_ARG_DEPTH 保持一致。
_TERM_ARG_DEPTH = 32
_TERM_ARG_BIN_TARGET_OPS = frozenset((
    0x72, 0x73, 0x74, 0x77, 0x79, 0x7A, 0x7B, 0x7C,
    0x7D, 0x7E, 0x7F, 0x84, 0x85, 0x88, 0x9C,
))
_TERM_ARG_UNARY_TARGET_OPS = frozenset((
    0x80, 0x81, 0x82, 0x96, 0x97, 0x98, 0x99,
))
_TERM_ARG_UNARY_SUPER_OPS = frozenset((0x71, 0x75, 0x76, 0x87, 0x8E))
_TERM_ARG_LOGIC_BIN_OPS = frozenset((0x90, 0x91, 0x93, 0x94, 0x95))


def _skip_target_inner_py(buf, off, limit, depth, marks):
    """跳过一个 Target（NullName 0x00 或 SuperName）。"""
    if depth >= _TERM_ARG_DEPTH or off >= limit:
        return None
    if buf[off] == 0x00:
        return off + 1
    return _skip_super_name_inner_py(buf, off, limit, depth, marks)


def _skip_super_name_inner_py(buf, off, limit, depth, marks):
    """跳过一个 SuperName（Local/Arg/Debug/RefOf/DerefOf/Index 或非空 NameString）。"""
    if depth >= _TERM_ARG_DEPTH or off >= limit:
        return None
    b = buf[off]
    if 0x60 <= b <= 0x6E:
        e = off + 1
    elif b == 0x5B:
        if off + 2 <= limit and buf[off + 1] == 0x31:
            e = off + 2
        else:
            return None
    elif b == 0x71:
        e = _skip_super_name_inner_py(buf, off + 1, limit, depth + 1, marks)
    elif b == 0x83:
        e = _skip_super_name_inner_py(buf, off + 1, limit, depth + 1, marks)
    elif b == 0x88:
        e1 = _skip_term_arg_inner_py(buf, off + 1, limit, depth + 1, marks)
        e2 = _skip_term_arg_inner_py(buf, e1, limit, depth + 1, marks) if e1 is not None else None
        e = _skip_target_inner_py(buf, e2, limit, depth + 1, marks) if e2 is not None else None
    else:
        nr = parse_name_parts(buf, off)
        if not nr or nr.is_null:
            return None
        e = nr.end
    if e is None or e > limit or e <= off:
        return None
    return e


def _skip_term_arg_inner_py(buf, off, limit, depth, marks):
    """在 [off, limit) 内递归跳过一个 TermArg，可选记录字符串/Buffer/Package 区间。"""
    if depth >= _TERM_ARG_DEPTH or off >= limit:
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
        e = e + 1 if e < limit else None
    elif b in (0x11, 0x12, 0x13):
        if off + 1 >= limit:
            return None
        try:
            plen, _p = pkg_length(buf, off + 1)
        except IndexError:
            return None
        if plen <= 0:
            return None
        e = off + 1 + plen
    elif b <= 0x06 or b == 0xFF or 0x60 <= b <= 0x6E:
        e = off + 1
    elif b == 0x5B:
        if off + 1 >= limit:
            return None
        sub = buf[off + 1]
        if sub in (0x30, 0x31, 0x33):
            e = off + 2
        elif sub == 0x12:
            e1 = _skip_super_name_inner_py(buf, off + 2, limit, depth + 1, marks)
            e = _skip_target_inner_py(buf, e1, limit, depth + 1, marks) if e1 is not None else None
        else:
            return None
    elif b in _TERM_ARG_BIN_TARGET_OPS:
        e1 = _skip_term_arg_inner_py(buf, off + 1, limit, depth + 1, marks)
        e2 = _skip_term_arg_inner_py(buf, e1, limit, depth + 1, marks) if e1 is not None else None
        e = _skip_target_inner_py(buf, e2, limit, depth + 1, marks) if e2 is not None else None
    elif b == 0x78:
        e1 = _skip_term_arg_inner_py(buf, off + 1, limit, depth + 1, marks)
        e2 = _skip_term_arg_inner_py(buf, e1, limit, depth + 1, marks) if e1 is not None else None
        t1 = _skip_target_inner_py(buf, e2, limit, depth + 1, marks) if e2 is not None else None
        e = _skip_target_inner_py(buf, t1, limit, depth + 1, marks) if t1 is not None else None
    elif b in _TERM_ARG_UNARY_TARGET_OPS:
        e1 = _skip_term_arg_inner_py(buf, off + 1, limit, depth + 1, marks)
        e = _skip_target_inner_py(buf, e1, limit, depth + 1, marks) if e1 is not None else None
    elif b == 0x70:
        e1 = _skip_term_arg_inner_py(buf, off + 1, limit, depth + 1, marks)
        e = _skip_super_name_inner_py(buf, e1, limit, depth + 1, marks) if e1 is not None else None
    elif b in _TERM_ARG_UNARY_SUPER_OPS:
        e = _skip_super_name_inner_py(buf, off + 1, limit, depth + 1, marks)
    elif b == 0x83:
        e = _skip_super_name_inner_py(buf, off + 1, limit, depth + 1, marks)
    elif b in _TERM_ARG_LOGIC_BIN_OPS:
        e1 = _skip_term_arg_inner_py(buf, off + 1, limit, depth + 1, marks)
        e = _skip_term_arg_inner_py(buf, e1, limit, depth + 1, marks) if e1 is not None else None
    elif b == 0x92:
        e = _skip_term_arg_inner_py(buf, off + 1, limit, depth + 1, marks)
    elif b == 0x9E:
        e1 = _skip_term_arg_inner_py(buf, off + 1, limit, depth + 1, marks)
        e2 = _skip_term_arg_inner_py(buf, e1, limit, depth + 1, marks) if e1 is not None else None
        e3 = _skip_term_arg_inner_py(buf, e2, limit, depth + 1, marks) if e2 is not None else None
        e = _skip_target_inner_py(buf, e3, limit, depth + 1, marks) if e3 is not None else None
    else:
        nr = parse_name_parts(buf, off)
        if not nr or nr.is_null:
            return None
        e = nr.end
    if e is None or e > limit or e <= off:
        return None
    if marks is not None and b in (0x0D, 0x11, 0x12, 0x13):
        marks.append((off, e))
    return e


def _skip_term_arg_py(buf, off, limit):
    return _skip_term_arg_inner_py(buf, off, min(limit, len(buf)), 0, None)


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
                    if length <= 0 or off + 2 + length > end:
                        degraded = True
                        if lenient:
                            off += 1
                            continue
                        break
                    off = off + 2 + length
            elif sub == 0x88:
                # DataRegion(NameString, TermArg, TermArg, TermArg)（ACPI §20.2.5.2）。
                nr = parse_name_parts(buf, off + 2)
                if not nr or nr.is_null:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                e = nr.end
                for _ in range(3):
                    e = _skip_term_arg_py(buf, e, end)
                    if e is None:
                        break
                if e is None:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                off = e
            elif sub in (0x01, 0x02):
                # Mutex(NameString, SyncFlags) / Event(NameString)，与 Rust 侧对齐。
                nr = parse_name_parts(buf, off + 2)
                extra = 1 if sub == 0x01 else 0
                if not nr or nr.is_null or nr.end + extra > end:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                off = nr.end + extra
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
            root_scope = (nr is not None and nr.is_null and nr.root
                          and nr.parents == 0 and not nr.segs)
            if not nr or (nr.is_null and not root_scope):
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
            if not n1 or not n2 or n2.end > end:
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
        # 同步 Rust 全表 lenient 重扫并按操作码偏移去重，避免容器中部降级漏扫。
        seen_ops = {c["op"] for c in lin}
        tail = []
        _walk_containers_py(buf, HDR, len(buf), 0, True, tail)
        for c in tail:
            if c["op"] not in seen_ops:
                seen_ops.add(c["op"])
                lin.append(c)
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
        if c.get("root"):
            parts = []
        for _ in range(c.get("parents", 0)):
            if parts:
                parts.pop()
        parts.extend(c["segs"])
    return tuple(parts[:MAX_PATH_SEGS])


def method_container_segs(buf, containers, method):
    # method tuple: (op_off, NameParts, body_start, body_end, flags)
    chain = raw_scope_chain_for(containers, method[0])
    return list(container_chain_segs(chain))


def method_full_path(buf, containers, method):
    """Canonical method path with RootChar reset and ^ parent-prefix pops."""
    nr = method[1]
    path = [] if nr.root else list(method_container_segs(buf, containers, method))
    if nr.parents > len(path):
        raise AmlParseError("parent prefix above root")
    if nr.parents:
        path = path[:len(path) - nr.parents]
    if not nr.segs:
        raise AmlParseError("empty method name")
    if len(path) + len(nr.segs) > MAX_PATH_SEGS:
        raise AmlParseError("method path cap")
    path.extend(nr.segs)
    return path


def scan_methods_all(buf):
    """All structural MethodOp sites with parsed NameParts:
    (op, nr, body_start, body_end, flags). Raw 0x14 bytes inside Method
    bodies / Buffer / Package / String payloads are excluded."""
    methods, _named, _truncated, _opaque_truncated, _data_segs = scan_structure(buf)
    return methods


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


class _OpaqueRanges(list):
    """Opaque-span list with the Rust twin's MAX_OPAQUE_RANGES cap; hitting
    the cap sets truncated instead of silently disabling filtering."""

    def __init__(self):
        super().__init__()
        self.truncated = False
        # 去重集合：避免 strict 与 lenient 两趟扫描重复计入相同区间，与 Rust BTreeMap 行为对齐。
        self._seen = set()

    def append(self, item):
        if item[0] < item[1] and item not in self._seen:
            if len(self) < MAX_OPAQUE_RANGES:
                self._seen.add(item)
                super().append(item)
            else:
                self.truncated = True


def _skip_term_arg_marked_py(buf, off, stop, opaque):
    # 仅在顶层表达式完整解析成功后才提交不透明区间，避免失败的半截表达式污染 opaque。
    local_marks = []
    end = _skip_term_arg_inner_py(buf, off, min(stop, len(buf)), 0, local_marks)
    if end is None:
        return None
    for span in local_marks:
        opaque.append(span)
    return end


def _predicate_end_py(buf, p, stop, arities=None):
    if p >= stop:
        return None
    try:
        w = CallWalker(buf, {}, [], p, arities=arities,
                       allow_unknown_data=True)
        w.parse_expr(stop, 0)
        if p < w.pos <= stop:
            return w.pos
    except Exception:
        pass
    return None


def _in_opaque(off, opaque):
    for s, e in opaque:
        if s <= off < e:
            return True
    return False


def _overlaps_opaque(start, end, opaque):
    for s, e in opaque:
        if start < e and s < end:
            return True
    return False


def _capture_name_const_values_py(buf, voff, limit, opaque):
    """Structural NameOp value capture (Q65; Rust twin
    capture_name_const_values): direct Word/Dword constants or top-level
    Dword elements of a Package. Package elements are walked structurally so
    fake Name(_ADR, Dword) / Dword bytes inside Buffer/String/nested Package
    payloads cannot supply an _ADR value."""
    if voff >= limit:
        return None
    lead = buf[voff]
    if lead == WORD_OP:
        if voff + 3 > limit:
            return None
        return [struct.unpack_from("<H", buf, voff + 1)[0]]
    if lead == DWORD_OP:
        if voff + 5 > limit:
            return None
        return [struct.unpack_from("<I", buf, voff + 1)[0]]
    if lead == PACKAGE_OP:
        try:
            length, p = pkg_length(buf, voff + 1)
        except IndexError:
            return None
        if length <= 0:
            return None
        end = voff + 1 + length
        if end > limit or end > len(buf) or p >= end:
            return None
        vals = []
        i = p + 1  # p points at NumElements
        while i < end:
            if buf[i] == DWORD_OP and i + 5 <= end:
                vals.append(struct.unpack_from("<I", buf, i + 1)[0])
                i += 5
            else:
                n = _skip_term_arg_marked_py(buf, i, end, opaque)
                if n is None or n <= i or n > end:
                    return None
                i = n
        return vals if vals else None
    return None


def _scan_methods_struct_full(buf, max_named=MAX_NAMED_NAMES, byte_sites=None):
    """Structural MethodOp + NameOp scanner mirroring the Rust twin: skips
    opaque Method bodies / Buffer / Package / String payloads and conditional
    predicates, dedups across the lenient resync pass, and filters raw
    fallback candidates against recorded opaque spans. Returns
    (entries, named_constants, named_truncated)."""
    n = len(buf)
    opaque = _OpaqueRanges()
    entries = []
    named = []
    named_truncated = False
    data_segs = []
    arities = {}
    for _path, _argc in scan_external_methods(buf):
        arities[_path[-1]] = _argc

    def data_note(name):
        if isinstance(name, (list, tuple)):
            name = ".".join(name)
        if not name:
            return
        last = name.rsplit(".", 1)[-1].lstrip("\\^")
        if (is_nameseg_strict(last) and last not in data_segs
                and len(data_segs) < MAX_DATA_SEGS):
            data_segs.append(last)

    def walk(start, end, depth, lenient):
        nonlocal opaque, entries, named, named_truncated
        off = start
        degraded = False

        def next_off(o):
            if lenient:
                return o + 1
            return None

        while off < end:
            x = buf[off]
            if x == 0x5B and off + 1 < end:
                sub = buf[off + 1]
                if sub in (0x82, 0x83, 0x84, 0x85):
                    try:
                        length, p = pkg_length(buf, off + 2)
                    except IndexError:
                        length, p = 0, off + 3
                    stop = off + 2 + length
                    nr = parse_name_parts(buf, p) if length > 0 and stop <= end else None
                    if not nr or nr.is_null or nr.end > stop:
                        degraded = True
                        nxt = next_off(off)
                        if nxt is None:
                            break
                        off = nxt
                        continue
                    tail = 6 if sub == 0x83 else 3 if sub == 0x84 else 0
                    cs = nr.end + tail
                    if cs > stop:
                        degraded = True
                        nxt = next_off(off)
                        if nxt is None:
                            break
                        off = nxt
                        continue
                    data_note(nr.segs[-1] if nr.segs else "")
                    opaque.append((off, cs))
                    if depth < 16:
                        degraded |= walk(cs, stop, depth + 1, lenient)
                    off = stop
                elif sub in (0x80, 0x81, 0x86, 0x87):
                    if sub == 0x80:
                        nr = parse_name_parts(buf, off + 2)
                        if nr:
                            data_note(nr.segs[-1] if nr.segs else "")
                        e1 = _skip_term_arg_marked_py(buf, nr.end + 1, end, opaque) if nr else None
                        e2 = _skip_term_arg_marked_py(buf, e1, end, opaque) if e1 is not None else None
                        if e2 is None or e2 > end:
                            degraded = True
                            nxt = next_off(off)
                            if nxt is None:
                                break
                            off = nxt
                            continue
                        opaque.append((off, e2))
                        off = e2
                    else:
                        try:
                            length, p = pkg_length(buf, off + 2)
                        except IndexError:
                            length, p = 0, off + 3
                        stop = off + 2 + length
                        if length <= 0 or stop > end:
                            degraded = True
                            nxt = next_off(off)
                            if nxt is None:
                                break
                            off = nxt
                            continue
                        # Conservative field-unit data whitelist within the
                        # structurally bounded Field/IndexField/BankField pkg.
                        for q in range(p, max(p, stop - 3)):
                            seg = buf[q:q + 4]
                            if is_name_seg(seg):
                                data_note(seg.decode("ascii"))
                        opaque.append((off, stop))
                        off = stop
                elif sub == 0x88:
                    nr = parse_name_parts(buf, off + 2)
                    if nr:
                        data_note(nr.segs[-1] if nr.segs else "")
                    e = nr.end if nr else None
                    if e is not None:
                        for _ in range(3):
                            e = _skip_term_arg_marked_py(buf, e, end, opaque)
                            if e is None:
                                break
                    if e is None or e > end:
                        degraded = True
                        nxt = next_off(off)
                        if nxt is None:
                            break
                        off = nxt
                        continue
                    opaque.append((off, e))
                    off = e
                elif sub in (0x01, 0x02):
                    nr = parse_name_parts(buf, off + 2)
                    if nr:
                        data_note(nr.segs[-1] if nr.segs else "")
                    extra = 1 if sub == 0x01 else 0
                    e = nr.end + extra if nr else None
                    if e is None or e > end:
                        degraded = True
                        nxt = next_off(off)
                        if nxt is None:
                            break
                        off = nxt
                        continue
                    opaque.append((off, e))
                    off = e
                else:
                    degraded = True
                    nxt = next_off(off)
                    if nxt is None:
                        break
                    off = nxt
                    continue
            elif x == SCOPE_OP:
                try:
                    length, p = pkg_length(buf, off + 1)
                except IndexError:
                    length, p = 0, off + 2
                stop = off + 1 + length
                nr = parse_name_parts(buf, p) if length > 0 and stop <= end else None
                root_scope = (nr is not None and nr.is_null and nr.root
                              and nr.parents == 0 and not nr.segs)
                if not nr or (nr.is_null and not root_scope) or nr.end > stop:
                    degraded = True
                    nxt = next_off(off)
                    if nxt is None:
                        break
                    off = nxt
                    continue
                cs = nr.end
                if nr.segs:
                    data_note(nr.segs[-1])
                opaque.append((off, cs))
                if depth < 16:
                    degraded |= walk(cs, stop, depth + 1, lenient)
                off = stop
            elif x == METHOD_OP:
                try:
                    length, p = pkg_length(buf, off + 1)
                except IndexError:
                    length, p = 0, off + 2
                stop = off + 1 + length
                nr = parse_name_parts(buf, p) if length > 0 and stop <= end else None
                if not nr or nr.is_null or nr.end >= stop:
                    degraded = True
                    nxt = next_off(off)
                    if nxt is None:
                        break
                    off = nxt
                    continue
                flags = buf[nr.end]
                if nr.segs:
                    arities.setdefault(nr.segs[-1], flags & 0x07)
                already = _in_opaque(off, opaque) or any(e[0] == off for e in entries)
                if not already:
                    entries.append((off, nr, nr.end + 1, stop, flags))
                opaque.append((off, stop))
                off = stop
            elif x == NAME_OP:
                nr = parse_name_parts(buf, off + 1)
                e = _skip_term_arg_marked_py(buf, nr.end, end, opaque) if nr else None
                if not nr or e is None:
                    degraded = True
                    nxt = next_off(off)
                    if nxt is None:
                        break
                    off = nxt
                    continue
                if nr and not nr.is_null and nr.segs:
                    data_note(nr.segs[-1])
                    last = nr.segs[-1]
                    if (byte_sites is not None and len(nr.segs) == 1
                            and len(last) == 4
                            and is_name_seg(last.encode("ascii"))
                            and nr.end < e and buf[nr.end] == BYTE_OP
                            and nr.end + 2 <= e):
                        byte_sites.append((last, nr.end + 1, buf[nr.end + 1]))
                    if (len(last) == 4 and is_name_seg(last.encode("ascii"))
                            and not any(x[2] == off for x in named)):
                        vals = _capture_name_const_values_py(buf, nr.end, e, opaque)
                        if vals:
                            if len(named) >= max_named:
                                named_truncated = True
                            else:
                                named.append((last, vals, off))
                opaque.append((off, e))
                off = e
            elif x == 0x06:
                n1 = parse_name_parts(buf, off + 1)
                n2 = parse_name_parts(buf, n1.end) if n1 else None
                if not n1 or not n2 or n2.end > end:
                    degraded = True
                    nxt = next_off(off)
                    if nxt is None:
                        break
                    off = nxt
                    continue
                if n2.segs:
                    data_note(n2.segs[-1])
                opaque.append((off, n2.end))
                off = n2.end
            elif x == 0x15:
                nr = parse_name_parts(buf, off + 1)
                e = nr.end + 2 if nr else None
                if e is None or e > end:
                    degraded = True
                    nxt = next_off(off)
                    if nxt is None:
                        break
                    off = nxt
                    continue
                if nr.segs:
                    typ = buf[nr.end]
                    argc = buf[nr.end + 1]
                    if typ == 8 and argc <= 7:
                        arities.setdefault(nr.segs[-1], argc)
                    else:
                        data_note(nr.segs[-1])
                opaque.append((off, e))
                off = e
            elif x in (0xA0, 0xA2):
                try:
                    length, p = pkg_length(buf, off + 1)
                except IndexError:
                    length, p = 0, off + 2
                stop = off + 1 + length
                if length <= 0 or stop > end:
                    degraded = True
                    nxt = next_off(off)
                    if nxt is None:
                        break
                    off = nxt
                    continue
                pred = _predicate_end_py(buf, p, stop, arities)
                if pred is None:
                    opaque.append((off, stop))
                    degraded = True
                else:
                    opaque.append((off, pred))
                    if depth < 16:
                        degraded |= walk(pred, stop, depth + 1, True)
                off = stop
            elif x == 0xA1:
                try:
                    length, p = pkg_length(buf, off + 1)
                except IndexError:
                    length, p = 0, off + 2
                stop = off + 1 + length
                if length <= 0 or stop > end:
                    degraded = True
                    nxt = next_off(off)
                    if nxt is None:
                        break
                    off = nxt
                    continue
                opaque.append((off, p))
                if depth < 16:
                    degraded |= walk(p, stop, depth + 1, True)
                off = stop
            elif x == 0x0D:
                e = off + 1
                while e < end and buf[e] != 0:
                    e += 1
                if e >= end:
                    degraded = True
                    nxt = next_off(off)
                    if nxt is None:
                        break
                    off = nxt
                    continue
                e += 1
                opaque.append((off, e))
                off = e
            elif x in (0x11, 0x12):
                try:
                    length, _p = pkg_length(buf, off + 1)
                except IndexError:
                    length = 0
                stop = off + 1 + length
                if length <= 0 or stop > end:
                    degraded = True
                    nxt = next_off(off)
                    if nxt is None:
                        break
                    off = nxt
                    continue
                opaque.append((off, stop))
                off = stop
            else:
                degraded = True
                nxt = next_off(off)
                if nxt is None:
                    break
                off = nxt
        return degraded

    if n >= HDR:
        if walk(HDR, n, 0, False):
            walk(HDR, n, 0, True)
        for off in range(HDR, max(HDR, n - 6)):
            if buf[off] != METHOD_OP or _in_opaque(off, opaque):
                continue
            try:
                plen, p = pkg_length(buf, off + 1)
            except IndexError:
                continue
            stop = off + 1 + plen
            if plen <= 0 or stop > n:
                continue
            nr = parse_name_parts(buf, p)
            if not nr or nr.is_null or nr.end >= stop:
                continue
            if _overlaps_opaque(off, stop, opaque):
                continue
            if any(e[0] == off for e in entries):
                continue
            entries.append((off, nr, nr.end + 1, stop, buf[nr.end]))
    entries.sort(key=lambda e: e[0])
    return ([(off, nr, bs, be, flags, "".join(nr.segs))
             for off, nr, bs, be, flags in entries],
            named, named_truncated, opaque.truncated, data_segs)


def _scan_methods_struct(buf):
    entries, _named, _truncated, _opaque_truncated, _data_segs = _scan_methods_struct_full(buf)
    return entries


def scan_structure(buf, max_named=MAX_NAMED_NAMES, byte_sites=None):
    """One structural pass -> (methods [(off, nr, body_start, body_end,
    flags)], named_constants [(name, values, op_off)], named_truncated,
    opaque_truncated, data_segs). Shared by acpi_autoscan and the descriptor
    generator."""
    entries, named, named_truncated, opaque_truncated, data_segs = \
        _scan_methods_struct_full(buf, max_named, byte_sites=byte_sites)
    methods = [(off, nr, bs, be, flags) for off, nr, bs, be, flags, _name in entries]
    return methods, named, named_truncated, opaque_truncated, data_segs


def scan_named_names_all(buf, max_named=MAX_NAMED_NAMES):
    _methods, named, named_truncated, _opaque_truncated, _data_segs = \
        scan_structure(buf, max_named)
    return named, named_truncated


def nonmethod_external_paths(buf):
    """Full-path External declarations that are NOT MethodObj. Raw
    MethodOp false positives collide with such names (Rust twin parity:
    `nonmethod_external_paths`), so those paths must stay out of the call
    namespace and caller selection."""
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
        if not (typ == 8 and argc <= 7):
            t = tuple(nr.segs)
            if t not in out:
                out.append(t)
        off = nr.end + 2
    return out


def build_call_namespace(buf, methods, containers):
    ns = {}
    shadow = nonmethod_external_paths(buf)

    def add(path, argc):
        if len(path) > MAX_PATH_SEGS:
            return
        if tuple(path) in shadow:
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
        if not nr.segs:
            continue
        add(method_full_path(buf, containers, m), m[4] & 0x07)
    for path, argc in scan_external_methods(buf):
        add(list(path), argc)
    return ns


def lookup_method_argc(ns, path, shadow=None):
    key = tuple(path)
    if shadow and key in shadow:
        return None
    vals = ns.get(key)
    if not vals:
        return None
    if len(vals) > 1:
        raise AmlParseError("conflicting method arity")
    return next(iter(vals))


def resolve_method_argc(ns, nr, scope, shadow=None):
    if nr.is_null or not nr.segs:
        return None
    if nr.root:
        return lookup_method_argc(ns, nr.segs, shadow=shadow)
    if nr.parents > 0:
        if nr.parents > len(scope):
            raise AmlParseError("parent prefix above root")
        return lookup_method_argc(
            ns, list(scope[:len(scope) - nr.parents]) + nr.segs, shadow=shadow
        )
    for k in range(len(scope) + 1):
        got = lookup_method_argc(
            ns, list(scope[:len(scope) - k]) + nr.segs, shadow=shadow
        )
        if got is not None:
            return got
    return None


class CallWalker:
    def __init__(self, buf, ns, scope, pos, adr_mode=False,
                 known_data=None, arities=None, allow_unknown_data=False,
                 shadow=None):
        self.buf = buf
        self.ns = ns
        self.scope = list(scope)
        self.pos = pos
        self.calls = []
        self.consts = []
        self.adr_mode = adr_mode
        self.known_data = set(known_data or ())
        # Structural predicate skipping mirrors Rust ExprSkip: an unknown
        # NameString is treated as a zero-argument data reference rather
        # than a parse failure (e.g. If (LEqual(FVSP, 1)) in SSDT-0a).
        self.allow_unknown_data = allow_unknown_data
        self.local_data = set()
        self.arities = arities
        self.shadow = shadow
        self.resolved_calls = []
        # Q96: false while parsing structural expression headers
        # (BufferSize / VarPackage NumElements).
        self.collect_consts = True

    def _is_known_data(self, nr):
        if not nr.segs:
            return False
        last = nr.segs[-1]
        return last in self.local_data or last in self.known_data

    def _note_local(self, nr):
        if nr.segs:
            self.local_data.add(nr.segs[-1])

    def _note_field_pkg(self, p, stop):
        # Mirror Rust Walker::note_field_pkg: conservative NameSeg-shaped
        # tokens in a Field/IndexField/BankField package become local data.
        while p + 4 <= stop:
            raw = self.buf[p:p + 4]
            try:
                seg = raw.decode("ascii")
            except UnicodeDecodeError:
                p += 1
                continue
            if is_nameseg_strict(seg):
                self.local_data.add(seg)
            p += 1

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
        argc = resolve_method_argc(self.ns, nr, self.scope, shadow=self.shadow)
        if (argc is None and self.arities is not None and nr.segs
                and nr.segs[-1] in self.arities):
            argc = self.arities[nr.segs[-1]]
        if argc is not None:
            if argc > 7:
                raise AmlParseError("bad method arity")
            if nr.segs:
                if len(self.resolved_calls) >= MAX_CALL_SITES:
                    raise AmlParseError("call graph edge cap")
                self.resolved_calls.append(nr.segs[-1])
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
        elif self.adr_mode or self.allow_unknown_data or self._is_known_data(nr):
            return
        else:
            raise AmlParseError("unresolved expression NameString")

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
        saved = self.collect_consts
        self.collect_consts = False
        try:
            self.parse_expr(pstop, depth + 1)
        finally:
            self.collect_consts = saved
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
        saved = self.collect_consts
        self.collect_consts = False
        try:
            self.parse_expr(pstop, depth + 1)
        finally:
            self.collect_consts = saved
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
            saved = self.collect_consts
            self.collect_consts = False
            try:
                self.parse_expr(pstop, depth + 1)
            finally:
                self.collect_consts = saved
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
            if self.pos + 5 > stop:
                raise AmlParseError("overrun")
            val = struct.unpack_from("<I", self.buf, self.pos + 1)[0]
            self.skip(5, stop)
            if self.adr_mode and self.collect_consts and val not in self.consts:
                self.consts.append(val)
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
            self._note_local(self.parse_name_advance(stop))
        elif x == 0x8E:
            self.pos += 1
            self.parse_super_name(stop, depth + 1)
        elif x == 0x8F:
            self.pos += 1
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
            self._note_local(self.parse_name_advance(stop))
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
            self._note_local(self.parse_name_advance(stop))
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
            self._note_local(self.parse_name_advance(stop))
            self.skip(1, stop)
        elif sub == 0x02:
            self.skip(2, stop)
            self._note_local(self.parse_name_advance(stop))
        elif sub == 0x80:
            self.skip(2, stop)
            self._note_local(self.parse_name_advance(stop))
            self.skip(1, stop)
            self.parse_expr(stop, depth + 1)
            self.parse_expr(stop, depth + 1)
        elif sub in (0x81, 0x86, 0x87):
            p, pstop = self.pkg(self.pos + 2, stop)
            self._note_field_pkg(p, pstop)
            self.pos = pstop
        elif sub in (0x82, 0x83, 0x84, 0x85):
            self.skip_pkg(self.pos + 2, stop)
        elif sub == 0x88:
            self.skip(2, stop)
            self._note_local(self.parse_name_advance(stop))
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
            alias = self.parse_name_advance(stop)
            self._note_local(alias)
        elif x == 0x08:
            self.pos += 1
            nr = self.parse_name_advance(stop)
            self._note_local(nr)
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
        elif x == 0x0C and self.adr_mode:
            # Q83A: a leftover top-level DwordOp after an unresolved
            # NameString would become a fake _ADR constant.
            raise AmlParseError("unconsumed top-level Dword constant")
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


def method_body_dword_consts(buf, body_start, body_end, scope=(), ns=None,
                             known_data=None):
    """Q74: parse one Method(_ADR) body structurally and return its
    distinct executable-expression DwordOp constants. Buffer/String/
    Package data-object payloads are skipped by parse_data_object (and
    parse_expr 0x0C only collects in adr_mode), so fake Dword bytes
    cannot anchor. Parse errors / leftovers raise (fail closed)."""
    if body_start > body_end or body_end > len(buf):
        raise AmlParseError("bad method body window")
    w = CallWalker(buf, ns or {}, list(scope), body_start, adr_mode=True,
                   known_data=known_data)
    w.parse_term_list(body_end, 0)
    if w.pos != body_end:
        raise AmlParseError("method body leftover")
    return w.consts


def calls_in_method(buf, ns, containers, method, known_data=None):
    op_off, nr, bs, be, flags = method
    scope = method_full_path(buf, containers, method)
    if bs > be or be > len(buf):
        raise AmlParseError("bad method body window")
    w = CallWalker(buf, ns, scope, bs, known_data=known_data)
    w.parse_term_list(be, 0)
    if w.pos != be:
        raise AmlParseError("method body leftover")
    return w.calls


def resolve_call(buf, containers, methods, ns, callee, caller, via, caller_parent,
                 caller_pick, pick, known_data=None):
    shadow = nonmethod_external_paths(buf)
    callers = []
    for m in methods:
        if not m[1].segs or m[1].segs[-1] != caller:
            continue
        try:
            path = method_full_path(buf, containers, m)
        except AmlParseError:
            continue
        if tuple(path) in shadow:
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
    calls = calls_in_method(buf, ns, containers, chosen, known_data=known_data)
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
    oem_tid = buf[16:24].decode("ascii", "replace").rstrip("\x00 ")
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
    _check_meta_text(sig, oem_tid, "descriptor emit")
    if len(edits) > MAX_EDITS:
        die(f"{len(edits)} edits exceed loader MAX_EDITS ({MAX_EDITS})")
    lines = [
        "# generated by acpi_patch_gen from a runtime acpi_patch=scan export;",
        "# loader arm: \\tx-acpi-patch.txt (docs/hybrid-d3cold-relock-research.md)",
        f"table {sig} {oem_tid if oem_tid else 'UNKNOWN'}",
        "sha256 " + hashlib.sha256(table_bytes).hexdigest(),
    ]
    for off, old, new in edits:
        assert len(old) == len(new) and old != new
        if len(old) > MAX_EDIT_BYTES:
            die(f"edit at {off:#x} length {len(old)} exceeds loader MAX_EDIT_BYTES ({MAX_EDIT_BYTES})")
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
    _check_meta_text(sig, oem_tid, "descriptor emit")
    if len(spec_lines) > MAX_EDITS:
        die(f"{len(spec_lines)} edits exceed loader MAX_EDITS ({MAX_EDITS})")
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
        if val is not None and not is_nameseg_strict(val):
            die(f"--{label} must be a 4-char ACPI NameSeg, got {val!r}")
    methods, _named, _trunc, _opaque_truncated, data_segs = scan_structure(buf)
    containers = collect_call_containers(buf)
    try:
        ns = build_call_namespace(buf, methods, containers)
        site = resolve_call(buf, containers, methods, ns, callee, caller, via,
                            caller_parent, caller_pick, pick,
                            known_data=data_segs)
    except AmlParseError as e:
        die(f"call locator refused: {e}")
    length = site.end - site.start
    if length < 4 or length > MAX_EDIT_BYTES:
        die(
            f"call NameString window {site.start:#x}..{site.end:#x} has invalid "
            f"length {length} (loader MAX_EDIT_BYTES {MAX_EDIT_BYTES})"
        )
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


def pick_target_method(buf, method_name, parent, pick, force, all_cands=False):
    prs = find_power_resources(buf)
    cands = []
    for op_off, name, bs, be, flags in find_methods(buf, method_name):
        if parent:
            if not any(pn == parent and ps <= op_off < pe for _, pn, ps, pe in prs):
                continue
        cands.append((op_off, name, bs, be, flags))
    if not cands:
        die(f"no Method {method_name!r}" + (f" under PowerResource {parent!r}" if parent else "") + " found")
    if pick is not None:
        if all_cands:
            die("--all and --pick are mutually exclusive")
        if not 1 <= pick <= len(cands):
            die(f"--pick {pick} out of range 1..{len(cands)}")
        return [cands[pick - 1]]
    if len(cands) > 1 and not all_cands:
        die(f"{len(cands)} candidates for Method {method_name!r}"
            + (f" under PowerResource {parent!r}" if parent else "")
            + "; refusing (ambiguous) - disambiguate with --parent RES, --pick N "
            "(1-based, file order; review each with --list), or explicit --all")
    return cands


def cmd_noop(buf, method_name, parent, pick, force, iasl, all_cands=False):
    for label, val in (("method", method_name), ("parent", parent)):
        if val is not None and not is_nameseg_strict(val):
            die(f"--{label} must be a 4-char ACPI NameSeg, got {val!r}")
    cands = pick_target_method(buf, method_name, parent, pick, force, all_cands)
    if len(cands) > MAX_EDITS:
        die(f"{len(cands)} edits exceed loader MAX_EDITS ({MAX_EDITS})")
    patched = bytearray(buf)
    edits = []
    chosen = []
    for op_off, name, bs, be, flags in cands:
        owner = next((pn for _, pn, ps, pe in find_power_resources(buf) if ps <= op_off < pe), "")
        if bs < HDR + 1 or be > len(buf):
            die(f"body window {bs:#x}..{be:#x} outside table bounds")
        if be - bs < 2 or be - bs > MAX_EDIT_BYTES:
            die(
                f"body window {bs:#x}..{be:#x} length {be - bs} outside "
                f"2..={MAX_EDIT_BYTES} (loader MAX_EDIT_BYTES)"
            )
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


def _dump_index_check(path):
    """Q89A/Q91A/Q99A: sibling index.txt state for a raw --aml input.
    Returns (blocking issues, advisory warnings); a missing index (plain
    firmware extraction) => ([], []). An unreadable index is blocking.
    A manifest section with zero entries is an empty manifest (every file
    is manifest_missing); a legacy index without any manifest section is
    allowed with a warning."""
    idx = os.path.join(os.path.dirname(os.path.abspath(path)), "index.txt")
    if not os.path.exists(idx):
        return [], []
    name = os.path.basename(path)
    manifest = set()
    stale = set()
    manifest_header_seen = False
    issues = []
    warnings = []
    try:
        with open(idx, encoding="utf-8", errors="replace") as fh:
            lines = fh.readlines()
    except OSError as e:
        return [f"{idx}: index unreadable ({e})"], []
    for line in lines:
        line = line.rstrip("\r\n")
        if line.startswith("# BOOT-LOCAL manifest"):
            manifest_header_seen = True
        elif line.startswith("# manifest: "):
            manifest_header_seen = True
            manifest.add(line[len("# manifest: "):].strip())
        elif line.startswith("# STALE "):
            rest = line[len("# STALE "):].strip()
            if rest:
                stale.add(rest.split(" ", 1)[0])
        elif line.startswith("# STALE-UNKNOWN"):
            issues.append(f"{idx}: STALE-UNKNOWN marker")
        elif line.startswith("# TRUNCATED"):
            issues.append(
                f"{idx}: TRUNCATED marker "
                f"({line[len('# TRUNCATED'):].strip(' :')})"
            )
        elif line.startswith("# DUMP-FAILED"):
            issues.append(
                f"{idx}: DUMP-FAILED marker "
                f"({line[len('# DUMP-FAILED'):].strip(' :')})"
            )
        elif line.startswith("# SKIPPED "):
            issues.append(
                f"{idx}: SKIPPED marker "
                f"({line[len('# SKIPPED '):].strip()})"
            )
        elif line.startswith("# WRITE-FAILED"):
            issues.append(
                f"{idx}: WRITE-FAILED marker "
                f"({line[len('# WRITE-FAILED'):].strip(' :')})"
            )
        elif line.startswith("# MISSING-DSDT"):
            issues.append(
                f"{idx}: MISSING-DSDT marker "
                f"({line[len('# MISSING-DSDT'):].strip(' :')})"
            )
        elif line.startswith("# MISSING-FACP"):
            issues.append(
                f"{idx}: MISSING-FACP marker "
                f"({line[len('# MISSING-FACP'):].strip(' :')})"
            )
    if name in stale:
        issues.append(f"{name}: marked STALE by dump index")
    if manifest_header_seen and name not in manifest:
        issues.append(f"{name}: not listed in dump index manifest")
    if not manifest_header_seen and not any("DUMP-FAILED" in x for x in issues):
        warnings.append(
            f"{idx}: legacy index without manifest section - file membership not verified"
        )
    return issues, warnings


def _dump_index_issues(path):
    return _dump_index_check(path)[0]


def _dump_index_warnings(path):
    return _dump_index_check(path)[1]


def _normalize_rules(only_rules):
    """Q101B: unknown/empty --rules tokens warn and are ignored; at least
    one valid token must remain."""
    if only_rules is None:
        return None
    valid = {"a", "b", "c"}
    kept = set()
    for tok in only_rules:
        if tok in valid:
            kept.add(tok)
        else:
            print(
                f"acpi_patch_gen: warning: --rules: ignoring unknown rule "
                f"token {tok!r} (valid: a,b,c)",
                file=sys.stderr,
            )
    if not kept:
        die("--from-scan: --rules has no valid rule tokens (valid: a,b,c)")
    return kept


def from_scan(scan_path, out_path, only_rules=None, allow_weak=False,
              allow_empty=False, allow_legacy=False):
    r"""Convert a loader \acpi-scan.txt report (mode scan tier) into a v2
    locator descriptor. Each CAND line carries its TABLE context; rules
    selectable with --rules a,b,c (default: all). Q87B/Q95B: truncated/
    scan-refused reports refuse, MAX_ANCHORS advisory notes do not;
    weak-anchor reports require --allow-weak; WARN lines are surfaced on
    stderr but do not block. Q97A: the report's `# tables N scanned`
    header and final `# END tables N cands M` trailer must match the
    parsed lines; legacy reports require --allow-legacy-report."""
    only_rules = _normalize_rules(only_rules)
    tables = []  # ordered (sig, tid, sha)
    edits = {}   # table idx -> [edit lines]
    seen_edits = set()  # (table, name, parent, pick) - Q50 dedupe
    seen_table_sha = {}  # normalized table SHA-256 -> first table index (Q69)
    dup_count = 0
    cur = None
    with open(scan_path, encoding="utf-8", errors="replace") as sf:
        scan_lines = [raw.rstrip("\r\n") for raw in sf.readlines()]
    report_notes = []
    report_warnings = []
    report_incomplete = False
    report_weak = False
    header_counts = []
    end_markers = []
    table_line_count = 0
    cand_line_count = 0
    last_nonempty = -1
    for idx, line in enumerate(scan_lines):
        if line.strip():
            last_nonempty = idx
        if line.startswith("TABLE "):
            table_line_count += 1
        elif line.startswith("CAND "):
            cand_line_count += 1
        if line.startswith("NOTE "):
            txt = line[5:].strip()
            report_notes.append(txt)
            low = txt.lower()
            if "weak name-only anchors" in low:
                report_weak = True
            # Q95B: MAX_ANCHORS' advisory "may be incomplete" is not a
            # refusal; only real truncation/scan-refused notes block.
            if any(m in low for m in (
                "classification truncated", "classification incomplete",
                "targeting refused", "scan cap",
                "max_methods", "max_named_names", "max_adr_entries",
                "max_targets cap", "scan-refused", "candidate table ",
            )):
                report_incomplete = True
        elif line.startswith("WARN "):
            report_warnings.append(line[5:].strip())
        elif line.startswith("# tables "):
            parts = line.split()
            if (len(parts) == 4 and parts[0] == "#" and parts[1] == "tables"
                    and parts[2].isdigit() and parts[3] == "scanned"):
                header_counts.append(int(parts[2]))
            else:
                die(f"--from-scan: malformed '# tables' header: {line!r}")
        elif line.startswith("# END"):
            parts = line.split()
            if (len(parts) == 6 and parts[0] == "#" and parts[1] == "END"
                    and parts[2] == "tables" and parts[3].isdigit()
                    and parts[4] == "cands" and parts[5].isdigit()):
                end_markers.append((idx, int(parts[3]), int(parts[5])))
            else:
                die(f"--from-scan: malformed '# END' trailer: {line!r}")
    if len(header_counts) > 1:
        die("--from-scan: duplicate '# tables N scanned' header")
    if header_counts:
        if header_counts[0] != table_line_count:
            die(
                f"--from-scan: report header says {header_counts[0]} tables "
                f"but {table_line_count} TABLE line(s) present (truncated/"
                "corrupted report)"
            )
    elif not allow_legacy:
        die("--from-scan: report missing '# tables N scanned' header "
            "(truncated or legacy report); pass --allow-legacy-report to "
            "accept legacy reports")
    else:
        print("acpi_patch_gen: warning: legacy report without '# tables N "
              "scanned' header accepted (--allow-legacy-report)", file=sys.stderr)
    if len(end_markers) > 1:
        die("--from-scan: duplicate '# END' trailer")
    if end_markers:
        end_idx, end_tables, end_cands = end_markers[0]
        if end_idx != last_nonempty:
            die("--from-scan: '# END' trailer is not the final line "
                "(trailing data; report incomplete/corrupted)")
        if header_counts and end_tables != header_counts[0]:
            die(
                f"--from-scan: '# END tables {end_tables}' disagrees with "
                f"header tables {header_counts[0]}"
            )
        if end_tables != table_line_count:
            die(
                f"--from-scan: '# END tables {end_tables}' disagrees with "
                f"{table_line_count} TABLE line(s)"
            )
        if end_cands != cand_line_count:
            die(
                f"--from-scan: '# END cands {end_cands}' disagrees with "
                f"{cand_line_count} CAND line(s)"
            )
    elif not allow_legacy:
        die("--from-scan: report missing '# END tables N cands M' trailer "
            "(truncated or legacy report); pass --allow-legacy-report to "
            "accept legacy reports")
    else:
        print("acpi_patch_gen: warning: legacy report without '# END' trailer "
              "accepted (--allow-legacy-report)", file=sys.stderr)
    for n in report_notes:
        print(f"acpi_patch_gen: report note: {n}", file=sys.stderr)
    for w in report_warnings:
        print(f"acpi_patch_gen: report warning: {w}", file=sys.stderr)
    if report_incomplete:
        die("--from-scan: refusing descriptor: loader report is incomplete/"
            "truncated - fix the scan first")
    if report_weak and not allow_weak:
        die("--from-scan: refusing descriptor: loader report relies on weak "
            "name-only anchors; pass --allow-weak to override")
    for line in scan_lines:
        if line.startswith("TABLE "):
            parts = line.split()
            # TABLE <sig> <tid> sha256 <hex> len=NNN. The tid may contain
            # SPACES (AMI DSDT: "TABLE DSDT A M I sha256 ..."), and may even
            # contain the token `sha256` itself; locate the keyword by its
            # value shape (Q102) rather than the first matching token.
            matches = []
            for j in range(2, len(parts) - 1):
                if parts[j] != "sha256":
                    continue
                nxt = parts[j + 1]
                if nxt == "SCAN-REFUSED" or (
                    len(nxt) == 64
                    and all(c in "0123456789abcdefABCDEF" for c in nxt)
                ):
                    matches.append(j)
            if not matches:
                die(f"--from-scan: TABLE line missing sha256 keyword/value: {line!r}")
            if len(matches) != 1:
                die(
                    f"--from-scan: TABLE line has ambiguous sha256 keyword "
                    f"positions: {line!r}"
                )
            i = matches[0]
            if len(parts) < 4 or i < 2:
                die(f"--from-scan: malformed TABLE line: {line!r}")
            sig = parts[1]
            if len(sig) != 4:
                die(f"--from-scan: TABLE signature must be 4 chars: {line!r}")
            tid = " ".join(parts[2:i]) or "-"
            if len(tid) > 8:
                die(f"--from-scan: OEM table id longer than 8 chars: {tid!r}")
            _check_meta_text(sig, tid, "--from-scan TABLE")
            sha = parts[i + 1]
            # The loader scan report keeps a placeholder row for a candidate
            # the structural scanner refused (TABLE ???? SCAN-REFUSED ...).
            # Keep it so CAND `table N` indices stay aligned, but never emit
            # an edit against it.
            if sha == "SCAN-REFUSED":
                tables.append((sig, tid, None))
                cur = len(tables) - 1
                edits[cur] = []
                continue
            if len(sha) != 64 or any(c not in "0123456789abcdefABCDEF" for c in sha):
                die(f"--from-scan: TABLE sha256 must be 64 hex chars: {sha!r}")
            sha_key = sha.lower()
            if sha_key in seen_table_sha:
                die(
                    f"--from-scan: duplicate TABLE sha256 {sha_key} at table indices "
                    f"{seen_table_sha[sha_key]} and {len(tables)} - byte-identical "
                    "candidate tables make the pin ambiguous"
                )
            seen_table_sha[sha_key] = len(tables)
            tables.append((sig, tid, sha_key))
            cur = len(tables) - 1
            edits[cur] = []
        elif line.startswith("CAND "):
            if cur is None:
                die(f"--from-scan: CAND line before any TABLE: {line!r}")
            toks = line.split()
            if len(toks) < 2 or not toks[1].startswith("rule="):
                die(f"--from-scan: malformed CAND line: {line!r}")
            rule = toks[1].split("=", 1)[1]
            if rule not in ("a", "b", "c"):
                die(f"--from-scan: CAND rule must be a, b or c: {line!r}")
            if only_rules is not None and rule not in only_rules:
                continue
            # New-format CAND lines carry `table N` (the report writes all
            # TABLE lines first, so a bare CAND is ambiguous over a
            # multi-table set). Old reports without the field: attach to
            # their single table, refuse to guess over several.
            if "table" in toks:
                ti_tok = toks.index("table")
                if ti_tok + 1 >= len(toks):
                    die(f"--from-scan: CAND table index missing: {line!r}")
                try:
                    ti = int(toks[ti_tok + 1])
                except ValueError:
                    die(f"--from-scan: CAND table index is not a number: {line!r}")
            elif len(tables) == 1:
                ti = 0
            else:
                die(
                    "CAND line has no `table N` field and the report has "
                    f"{len(tables)} tables - ambiguous; re-scan with a loader "
                    "build that emits table indices"
                )
            if not (0 <= ti < len(tables)):
                die(f"--from-scan: CAND table index {ti} out of range 0..{len(tables) - 1}: {line!r}")
            if tables[ti][2] is None:
                die(f"--from-scan: CAND targets SCAN-REFUSED table index {ti}: {line!r}")
            cur = ti
            edits.setdefault(cur, [])
            if "method" not in toks:
                die(f"--from-scan: CAND line missing method: {line!r}")
            mi = toks.index("method")
            if mi + 1 >= len(toks):
                die(f"--from-scan: CAND method name missing: {line!r}")
            name = toks[mi + 1]
            if not is_nameseg_strict(name):
                die(f"--from-scan: CAND method must be a 4-char ACPI NameSeg: {line!r}")
            parent = None
            if "parent" in toks:
                pi = toks.index("parent")
                if pi + 1 >= len(toks):
                    die(f"--from-scan: CAND parent missing: {line!r}")
                parent = toks[pi + 1]
                if not is_nameseg_strict(parent):
                    die(f"--from-scan: CAND parent must be a 4-char ACPI NameSeg: {line!r}")
            # Q36: the loader locator now requires either a unique method
            # match or an explicit positive pick; do not emit an
            # unqualified locator from a report unless it carries pick.
            if "pick" not in toks:
                die(f"--from-scan: CAND line missing pick N: {line!r}")
            pk = toks.index("pick")
            if pk + 1 >= len(toks):
                die(f"--from-scan: CAND pick value missing: {line!r}")
            try:
                pick = int(toks[pk + 1], 0)
            except ValueError:
                die(f"--from-scan: CAND pick is not a number: {line!r}")
            if pick < 1:
                die(f"--from-scan: CAND pick is 1-based: {line!r}")
            if "body" not in toks:
                die(f"--from-scan: CAND line missing body range: {line!r}")
            bi = toks.index("body")
            if bi + 1 >= len(toks) or ".." not in toks[bi + 1]:
                die(f"--from-scan: CAND body range malformed: {line!r}")
            lo_s, hi_s = toks[bi + 1].split("..", 1)
            if not (lo_s.startswith("0x") and hi_s.startswith("0x")):
                die(f"--from-scan: CAND body range must be 0x..0x..: {line!r}")
            try:
                lo_b, hi_b = int(lo_s, 16), int(hi_s, 16)
            except ValueError:
                die(f"--from-scan: CAND body range is not hex: {line!r}")
            if lo_b < HDR:
                die(f"--from-scan: CAND body range starts inside table header: {line!r}")
            if hi_b <= lo_b:
                die(f"--from-scan: CAND body range is empty/reversed: {line!r}")
            if hi_b - lo_b > MAX_EDIT_BYTES:
                die(
                    f"--from-scan: CAND body length {hi_b - lo_b} exceeds loader "
                    f"MAX_EDIT_BYTES ({MAX_EDIT_BYTES}): {line!r}"
                )
            key = (ti, name, parent, pick)
            if key in seen_edits:
                dup_count += 1
                print(
                    f"acpi_patch_gen: duplicate CAND ignored: table {ti} "
                    f"{name}{' parent ' + parent if parent else ''} pick {pick}",
                    file=sys.stderr,
                )
                continue
            seen_edits.add(key)
            if len(edits[cur]) >= MAX_EDITS:
                die(f"--from-scan: table {ti} exceeds loader MAX_EDITS ({MAX_EDITS}): {line!r}")
            e = f"edit method {name}"
            if parent:
                e += f" parent {parent}"
            e += f" pick {pick}"
            edits[cur].append(e)
    if dup_count:
        print(
            f"acpi_patch_gen: deduplicated {dup_count} duplicate CAND(s)",
            file=sys.stderr,
        )
    lines = [
        "# generated by acpi_patch_gen --from-scan from a loader mode-scan report;",
        "# locator edits - the loader resolves method bodies at boot (fail-closed",
        "# on ambiguity); the table hash pins remain the identity gate",
        "mode patch",
    ]
    active = [i for i in range(len(tables)) if edits.get(i)]
    if not active and not allow_empty:
        die("--from-scan: refusing empty descriptor: no CAND edits after "
            "filtering (pass --allow-empty to override)")
    if len(active) > MAX_DESCS:
        die(f"--from-scan: {len(active)} tables exceed loader MAX_DESCS ({MAX_DESCS})")
    n = 0
    for i, (sig, tid, sha) in enumerate(tables):
        if not edits.get(i):
            continue
        if len(edits[i]) > MAX_EDITS:
            die(f"--from-scan: table {i} has {len(edits[i])} edits exceeding MAX_EDITS ({MAX_EDITS})")
        if sha is None:
            die(f"--from-scan: internal error: edits attached to SCAN-REFUSED table {i}")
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
    ap.add_argument("--all", action="store_true", dest="all_methods",
                    help="with --noop-method: explicitly allow patching every matching "
                         "candidate (otherwise multiple candidates refuse; incompatible with --pick)")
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
    ap.add_argument("--allow-weak", action="store_true",
                    help="with --from-scan: allow weak name-only anchor report")
    ap.add_argument("--allow-empty", action="store_true",
                    help="allow an empty descriptor (to --from-scan or raw --aml)")
    ap.add_argument("--allow-legacy-report", action="store_true",
                    help="with --from-scan: accept legacy reports without # tables header/# END trailer")
    ap.add_argument("--selftest", nargs="+", metavar="KNOWN.aml",
                    help="run offset cross-checks against known tables (1-2 paths)")
    args = ap.parse_args()

    if args.from_scan:
        from_scan(args.from_scan, args.out, set(args.rules.split(",")),
                  allow_weak=args.allow_weak, allow_empty=args.allow_empty,
                  allow_legacy=args.allow_legacy_report)
        return
    if args.selftest:
        selftest(args.selftest)
        return
    if not args.aml:
        ap.error("--aml is required (or --selftest)")
    with open(args.aml, "rb") as af:
        buf = af.read()
    if len(buf) < HDR or len(buf) > MAX_TABLE:
        die(f"table {args.aml}: length {len(buf)} outside {HDR}..={MAX_TABLE}")
    sig, length, oem_tid = table_meta(buf)
    _check_meta_text(sig, oem_tid, f"table {args.aml}")
    if length != len(buf):
        die(f"table header length {length} != file size {len(buf)}; pass the exact table dump")
    if (sum(buf) & 0xFF) != 0:
        die(f"table {args.aml}: ACPI checksum BAD - refusing to generate from a corrupted table")
    for w in _dump_index_warnings(args.aml):
        print(f"acpi_patch_gen: warning: {w}", file=sys.stderr)
    idx_issues = _dump_index_issues(args.aml)
    if idx_issues:
        die(f"table {args.aml}: refusing (dump index issue(s)): "
            + "; ".join(idx_issues))

    if args.list:
        cmd_list(buf)
        return

    iasl = None if args.no_iasl else args.iasl
    if args.noop_method:
        edits, patched = cmd_noop(buf, args.noop_method, args.parent, args.pick, args.force, iasl,
                                  args.all_methods)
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
