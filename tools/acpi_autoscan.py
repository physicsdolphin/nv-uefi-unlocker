#!/usr/bin/env python3
"""acpi_autoscan - host-side classifier for GPU rail-cut paths in ACPI AML
(nv-uefi-unlocker #331 follow-up: the three-tier \\tx-acpi-patch.txt arm).

Answers, per ACPI table set (dsdt + ssdt-*): which methods are the dGPU
power-rail-cut primitives, which same-named variants must NOT be touched,
and what the evidence is. Emits a v2 locator descriptor (edit method ...
lines - no byte offsets) that the loader resolves at boot.

This is the study/validation twin of the loader's acpi_scan_core.rs: the
Rust port uses the same structural rules, so corpus metrics measured here
transfer to the boot-time scan tier.

Parsing strategy: a LINEAR term-list walk of the AML DefinitionBlock. The
top-level named-object grammar is closed (Alias 06 / Name 08 / Scope 10 /
Method 14 / External 15 / If-Else-While A0-A2 / ExtOp 5B80-5B8x), so a
linear walk has no false positives - unlike raw byte scanning, where data
bytes mimic container opcodes constantly. Container bodies recurse; a
computational opcode the walker does not know degrades THAT window, which
then falls back to conservative raw-scan containment (bad-marked forest).

Targeting rules (derived from the two solved machines, TU106 + Y9000K,
all four ground-truth patch sets):

  a) PowerResource._OFF whose enclosing scope chain contains a GPU-anchored
     scope name (a scope whose _ADR == (dev<<16|fun) of an enumerated
     NVIDIA GPU; flat-bus assumption - GPU bus == root-port device number).
     Anchors are GLOBAL over the table set (PEG0's _ADR lives in the DSDT,
     its PowerResources in an SSDT). Weak name-only anchors (PEGx) apply
     ONLY when no strong _ADR anchor exists anywhere.
  b) NameSeg with MULTIPLE per-scope definitions (per-port copies, e.g.
     POFF x6 under PEG0..PEG5) where exactly one definition lies in the
     GPU-anchored chain. Zero-arg only: parameterized helpers are shared
     by construction.
  c) NVIDIA GC6 vocabulary (GC6I; never GC6O - that is the wake
     direction): zero-arg method invoked from a GPU-anchored scope; the
     definition may live outside the subtree (Y9000K: \\_SB.PC00.GC6I
     called from PEGP.NVJT).

Anything else is refused, in particular:
  - single-definition helpers invoked with port arguments from multiple
    ports' scopes (PGOF(0)/PGOF(1)/.. on TU106): one shared helper
    serving every port must never be no-op'd;
  - every power-ON direction (_ON/_PON/_PS0/GC6O);
  - already-neutralized bodies (Return(0)+NoOp fill from a prior patch
    round) are skipped with a note, not re-counted.

Caller/callee references are collected for EVIDENCE chains only (which
callers die when this body is neutralized) - never for targeting.

Usage:
  --aml FILE                 scan one table (human report)
  --corpus DIR...            scan dsdt.aml + ssdt-*.aml as table sets and
                             check them against the embedded ground truth
  --gpu 01:00.0              GPU BDF anchor (repeatable)
  --emit-descriptor FILE     write the v2 mode-patch descriptor for the
                             proposed edit set (with --aml)
  --selftest                 synthetic-table structural checks
"""

import argparse
import hashlib
import os
import re
import struct
import sys

HDR = 36
# Mirror loader/src/acpi_scan_core.rs caps so host classification and the
# boot scanner fail closed at the same limits (Q34).
MAX_TABLE = 16 * 1024 * 1024
MAX_CONTAINERS = 2048
MAX_RAW_CONTAINERS = 32768
MAX_METHODS = 8192
MAX_ADR_ENTRIES = 256
MAX_ANCHORS = 256
MAX_NAMED_NAMES = 16384
MAX_TARGETS = 64
MAX_PATH_SEGS = 16
MAX_CHAIN = 24
# Mirror loader/src/acpi_patch_core.rs descriptor caps (Q44).
MAX_DESCS = 16
MAX_EDITS = 128
MAX_EDIT_BYTES = 1024
METHOD_OP = 0x14
NAME_OP = 0x08
SCOPE_OP = 0x10
ALIAS_OP = 0x06
EXTERNAL_OP = 0x15
IF_OP = 0xA0
ELSE_OP = 0xA1
WHILE_OP = 0xA2
BYTE_OP = 0x0A
WORD_OP = 0x0B
DWORD_OP = 0x0C
STRING_OP = 0x0D
QWORD_OP = 0x0E
BUFFER_OP = 0x11
PACKAGE_OP = 0x12
EXT_OP = 0x5B
EXT_OPREGION = 0x80
EXT_FIELD = 0x81
EXT_DEVICE = 0x82
EXT_PROCESSOR = 0x83
EXT_POWERRES = 0x84
EXT_THERMALZONE = 0x85
EXT_INDEXFIELD = 0x86
EXT_BANKFIELD = 0x87
EXT_DATAREGION = 0x88

# Extra fixed bytes between a container's NameSeg and its TermList body.
CONTAINER_TAIL = {EXT_DEVICE: 0, EXT_THERMALZONE: 0, EXT_PROCESSOR: 6, EXT_POWERRES: 3}

RAILCUT_VOCAB = {"GC6I"}          # rule (c); GC6O deliberately absent
ON_DIRECTION = {"_ON_", "PON_", "GC6O", "_PS0"}
# body-write evidence vocabulary: names whose presence in a body suggests
# rail sequencing (GPIO / clock / PERST / EC GC6). Evidence only.
EVIDENCE_VOCAB = {
    "PWRG", "RSTG", "SCLK", "SPCX", "SPCO", "PIN_", "SGOV", "GGOV",
    "VGC6", "DL23", "POFF", "PON_", "GC6I", "GC6O", "LNRD", "PGOF",
}


def die(msg):
    sys.exit(f"acpi_autoscan: {msg}")


def _check_meta_text(sig, oem_tid, where):
    """Q98: reject control/non-ASCII table metadata before it reaches a
    line-oriented descriptor or report parser."""
    if len(sig) != 4 or any(ord(c) < 0x21 or ord(c) > 0x7e for c in sig):
        die(f"{where}: signature contains control/non-printable/space character: {sig!r} - refusing")
    if any(ord(c) < 0x20 or ord(c) > 0x7e for c in oem_tid):
        die(f"{where}: OEM table id contains control/non-printable character: {oem_tid!r} - refusing")


# ---------------------------------------------------------------------------
# AML primitives
# ---------------------------------------------------------------------------

def pkg_length(buf, off):
    """(length including marker, offset of first content byte). ACPI 6.x
    20.2.4.3. Returns None on truncation."""
    if off >= len(buf):
        return None
    lead = buf[off]
    n = (lead >> 6) & 3
    if off + n >= len(buf):
        return None
    if n == 0:
        return lead & 0x3F, off + 1
    val = lead & 0x0F
    for i in range(1, n + 1):
        val |= buf[off + i] << (4 + 8 * (i - 1))
    return val, off + n + 1


def name_seg(buf, off):
    return bytes(buf[off:off + 4])


def is_name_seg(s):
    return len(s) == 4 and all(
        0x41 <= c <= 0x5A or 0x30 <= c <= 0x39 or c == 0x5F for c in s)


def parse_name(buf, off):
    """NameSeg or rooted/prefixed NamePath at off -> (str, consumed) or
    (None, 0). Multi-seg paths are joined with '.'. Note ACPI 20.2.5:
    0x2E = DualNamePrefix (2 segs, no count), 0x2F = MultiNamePrefix
    (count byte first) - earlier tooling had these swapped."""
    start = off
    if off >= len(buf):
        return None, 0
    prefix = ""
    if buf[off] == 0x5C:
        prefix = "\\"
        off += 1
    while off < len(buf) and buf[off] == 0x5E:
        prefix += "^"
        off += 1
    if off >= len(buf):
        return "", off + 1 - start
    if buf[off] == 0x00:
        return "", off + 1 - start
    if buf[off] == 0x2E:
        off += 1
        segs = []
        for i in range(2):
            s = name_seg(buf, off + 4 * i)
            if not is_name_seg(s):
                return None, 0
            segs.append(s.decode())
        return prefix + ".".join(segs), off + 8 - start
    if buf[off] == 0x2F:
        off += 1
        if off >= len(buf):
            return None, 0
        n = buf[off]
        off += 1
        if n == 0 or n > MAX_PATH_SEGS:
            return None, 0
        segs = []
        for i in range(n):
            s = name_seg(buf, off + 4 * i)
            if not is_name_seg(s):
                return None, 0
            segs.append(s.decode())
        return prefix + ".".join(segs), off + 4 * n - start
    s = name_seg(buf, off)
    if not is_name_seg(s):
        return None, 0
    # consumed must include any prefix bytes already stepped over
    return prefix + s.decode(), (off - start) + 4


# 表达式 TermArg 递归跳过深度上限，与 Rust 侧 TERM_ARG_DEPTH 保持一致。
TERM_ARG_DEPTH = 32

_TERM_ARG_BIN_TARGET_OPS = frozenset((
    0x72, 0x73, 0x74, 0x77, 0x79, 0x7A, 0x7B, 0x7C,
    0x7D, 0x7E, 0x7F, 0x84, 0x85, 0x88, 0x9C,
))
_TERM_ARG_UNARY_TARGET_OPS = frozenset((
    0x80, 0x81, 0x82, 0x96, 0x97, 0x98, 0x99,
))
_TERM_ARG_UNARY_SUPER_OPS = frozenset((0x71, 0x75, 0x76, 0x87, 0x8E))
_TERM_ARG_LOGIC_BIN_OPS = frozenset((0x90, 0x91, 0x93, 0x94, 0x95))


def _skip_target(buf, off, limit, depth):
    """跳过一个 Target（NullName 0x00 或 SuperName）。"""
    if depth >= TERM_ARG_DEPTH or off >= limit:
        return None
    if buf[off] == 0x00:
        return off + 1
    return _skip_super_name(buf, off, limit, depth)


def _skip_super_name(buf, off, limit, depth):
    """跳过一个 SuperName（Local/Arg/Debug/RefOf/DerefOf/Index 或非空 NameString）。"""
    if depth >= TERM_ARG_DEPTH or off >= limit:
        return None
    b = buf[off]
    if 0x60 <= b <= 0x6E:
        end = off + 1
    elif b == EXT_OP:
        if off + 2 <= limit and buf[off + 1] == 0x31:
            end = off + 2
        else:
            return None
    elif b == 0x71:
        end = _skip_super_name(buf, off + 1, limit, depth + 1)
    elif b == 0x83:
        end = _skip_super_name(buf, off + 1, limit, depth + 1)
    elif b == 0x88:
        e1 = _skip_term_arg_depth(buf, off + 1, limit, depth + 1)
        e2 = _skip_term_arg_depth(buf, e1, limit, depth + 1) if e1 is not None else None
        end = _skip_target(buf, e2, limit, depth + 1) if e2 is not None else None
    else:
        name, nlen = parse_name(buf, off)
        if not name:
            return None
        end = off + nlen
    if end is None or end > limit or end <= off:
        return None
    return end


def _skip_term_arg_depth(buf, off, limit, depth):
    """在 [off, limit) 内递归跳过一个 TermArg（含常量、包、引用及常见 Type-2
    算术/位运算/逻辑表达式），与 loader/src/acpi_scan_core.rs 保持一致。"""
    if depth >= TERM_ARG_DEPTH or off >= limit:
        return None
    b = buf[off]
    if b == BYTE_OP:
        end = off + 2
    elif b == WORD_OP:
        end = off + 3
    elif b == DWORD_OP:
        end = off + 5
    elif b == QWORD_OP:
        end = off + 9
    elif b == STRING_OP:
        e = off + 1
        while e < limit and buf[e] != 0x00:
            e += 1
        end = e + 1 if e < limit else None
    elif b in (BUFFER_OP, PACKAGE_OP, 0x13):
        pl = pkg_length(buf, off + 1)
        end = off + 1 + pl[0] if pl and pl[0] > 0 else None
    elif b <= 0x06 or b == 0xFF:
        end = off + 1
    elif 0x60 <= b <= 0x6E:
        end = off + 1
    elif b == EXT_OP:
        if off + 1 >= limit:
            return None
        sub = buf[off + 1]
        if sub in (0x30, 0x31, 0x33):
            end = off + 2
        elif sub == 0x12:
            e1 = _skip_super_name(buf, off + 2, limit, depth + 1)
            end = _skip_target(buf, e1, limit, depth + 1) if e1 is not None else None
        else:
            return None
    elif b in _TERM_ARG_BIN_TARGET_OPS:
        e1 = _skip_term_arg_depth(buf, off + 1, limit, depth + 1)
        e2 = _skip_term_arg_depth(buf, e1, limit, depth + 1) if e1 is not None else None
        end = _skip_target(buf, e2, limit, depth + 1) if e2 is not None else None
    elif b == 0x78:
        e1 = _skip_term_arg_depth(buf, off + 1, limit, depth + 1)
        e2 = _skip_term_arg_depth(buf, e1, limit, depth + 1) if e1 is not None else None
        t1 = _skip_target(buf, e2, limit, depth + 1) if e2 is not None else None
        end = _skip_target(buf, t1, limit, depth + 1) if t1 is not None else None
    elif b in _TERM_ARG_UNARY_TARGET_OPS:
        e1 = _skip_term_arg_depth(buf, off + 1, limit, depth + 1)
        end = _skip_target(buf, e1, limit, depth + 1) if e1 is not None else None
    elif b == 0x70:
        e1 = _skip_term_arg_depth(buf, off + 1, limit, depth + 1)
        end = _skip_super_name(buf, e1, limit, depth + 1) if e1 is not None else None
    elif b in _TERM_ARG_UNARY_SUPER_OPS:
        end = _skip_super_name(buf, off + 1, limit, depth + 1)
    elif b == 0x83:
        end = _skip_super_name(buf, off + 1, limit, depth + 1)
    elif b in _TERM_ARG_LOGIC_BIN_OPS:
        e1 = _skip_term_arg_depth(buf, off + 1, limit, depth + 1)
        end = _skip_term_arg_depth(buf, e1, limit, depth + 1) if e1 is not None else None
    elif b == 0x92:
        end = _skip_term_arg_depth(buf, off + 1, limit, depth + 1)
    elif b == 0x9E:
        e1 = _skip_term_arg_depth(buf, off + 1, limit, depth + 1)
        e2 = _skip_term_arg_depth(buf, e1, limit, depth + 1) if e1 is not None else None
        e3 = _skip_term_arg_depth(buf, e2, limit, depth + 1) if e2 is not None else None
        end = _skip_target(buf, e3, limit, depth + 1) if e3 is not None else None
    else:
        name, nlen = parse_name(buf, off)
        if not name:
            return None
        end = off + nlen
    if end is None or end > limit or end <= off:
        return None
    return end


def skip_term_arg(buf, off, limit=None):
    """Skip one TermArg (NameOp values, OpRegion offset/len, etc.). Returns
    end offset within limit, or None when unknown (caller degrades)."""
    lim = len(buf) if limit is None else min(limit, len(buf))
    return _skip_term_arg_depth(buf, off, lim, 0)


def table_meta(buf):
    sig = buf[0:4].decode("ascii", "replace")
    (length,) = struct.unpack_from("<I", buf, 4)
    oem_tid = buf[16:24].decode("ascii", "replace").rstrip("\x00 ")
    return sig, length, oem_tid


def fix_checksum(buf):
    b = bytearray(buf)
    b[9] = 0
    b[9] = (-sum(b) & 0xFF)
    return bytes(b)


# ---------------------------------------------------------------------------
# Linear term-list walk
# ---------------------------------------------------------------------------

class Obj:
    """One named object found by the linear walk (or raw fallback)."""
    __slots__ = ("kind", "name", "op_off", "start", "end", "extra", "lin")

    def __init__(self, kind, name, op_off, start, end, extra=None, lin=True):
        self.kind = kind      # Scope/Device/Processor/PowerRes/ThermalZone/Method/Name
        self.name = name
        self.op_off = op_off
        self.start = start    # first byte of the object's TermList body
        self.end = end        # one past the object's last byte
        self.extra = extra
        self.lin = lin        # True: from the linear walk (authoritative)


def walk_termlist(buf, start, end, depth=0, lenient=False):
    """Linear walk of [start, end). Returns (objects, degraded). In
    lenient mode an unparseable byte ADVANCES (resync) instead of
    stopping - used for the unexplored tail after a strict-walk
    degradation; objects found there are still shape-validated."""
    objs = []
    off = start
    degraded = False
    while off < end:
        b = buf[off]
        if b == EXT_OP and off + 1 < end:
            sub = buf[off + 1]
            if sub in (EXT_DEVICE, EXT_THERMALZONE, EXT_PROCESSOR, EXT_POWERRES):
                pl = pkg_length(buf, off + 2)
                if not pl:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                length, p = pl
                stop = off + 2 + length
                if stop > end:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                name, nlen = parse_name(buf, p)
                if not name or len(name.lstrip("\\^")) != 4:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                kind = {EXT_DEVICE: "Device", EXT_THERMALZONE: "ThermalZone",
                        EXT_PROCESSOR: "Processor", EXT_POWERRES: "PowerRes"}[sub]
                cs = p + nlen + CONTAINER_TAIL[sub]
                if cs > stop:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                objs.append(Obj(kind, name, off, cs, stop))
                if depth < 16:
                    sub_objs, sub_deg = walk_termlist(buf, cs, stop, depth + 1, lenient)
                    objs.extend(sub_objs)
                    degraded |= sub_deg
                off = stop
            elif sub in (EXT_OPREGION, EXT_FIELD, EXT_INDEXFIELD, EXT_BANKFIELD):
                # 同步 Rust 侧：解析失败在 lenient 模式下步进重试而非直接中断。
                if sub == EXT_OPREGION:
                    nm, nlen = parse_name(buf, off + 2)
                    space_end = off + 2 + nlen + 1
                    if not nm or space_end > end:
                        degraded = True
                        if lenient:
                            off += 1
                            continue
                        break
                    e = skip_term_arg(buf, space_end, end)
                    if e is None:
                        degraded = True
                        if lenient:
                            off += 1
                            continue
                        break
                    e = skip_term_arg(buf, e, end)
                    if e is None:
                        degraded = True
                        if lenient:
                            off += 1
                            continue
                        break
                    off = e
                else:
                    pl = pkg_length(buf, off + 2)
                    if not pl or pl[0] <= 0 or off + 2 + pl[0] > end:
                        degraded = True
                        if lenient:
                            off += 1
                            continue
                        break
                    off = off + 2 + pl[0]
            elif sub == EXT_DATAREGION:
                # DataRegion(NameString, TermArg, TermArg, TermArg)（ACPI §20.2.5.2）。
                nm, nlen = parse_name(buf, off + 2)
                if not nm:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                e = off + 2 + nlen
                for _ in range(3):
                    e = skip_term_arg(buf, e, end)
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
                nm, nlen = parse_name(buf, off + 2)
                extra = 1 if sub == 0x01 else 0
                stop = off + 2 + nlen + extra
                if not nm or stop > end:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                off = stop
            else:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
        elif b == SCOPE_OP:
            pl = pkg_length(buf, off + 1)
            if not pl:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            length, p = pl
            stop = off + 1 + length
            if stop > end:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            name, nlen = parse_name(buf, p)
            # 保留根作用域 Scope(\) 标记，与 Rust acpi_scan_core 一致。
            root_scope = (name == "" and p < len(buf) and buf[p] == 0x5C)
            if root_scope:
                name = "\\"
            if not name:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            cs = p + nlen
            if cs > stop:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            objs.append(Obj("Scope", name, off, cs, stop))
            if depth < 16:
                sub_objs, sub_deg = walk_termlist(buf, cs, stop, depth + 1, lenient)
                objs.extend(sub_objs)
                degraded |= sub_deg
            off = stop
        elif b == NAME_OP:
            name, nlen = parse_name(buf, off + 1)
            if not name:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            e = skip_term_arg(buf, off + 1 + nlen, end)
            if e is None or e > end:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            objs.append(Obj("Name", name.lstrip("\\^"), off, off + 1 + nlen, e))
            off = e
        elif b == METHOD_OP:
            pl = pkg_length(buf, off + 1)
            if not pl:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            length, p = pl
            stop = off + 1 + length
            if stop > end:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            name, nlen = parse_name(buf, p)
            if not name or p + nlen >= stop:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            objs.append(Obj("Method", name, off, p + nlen + 1, stop,
                            extra={"flags": buf[p + nlen]}))
            off = stop
        elif b == ALIAS_OP:
            n1, l1 = parse_name(buf, off + 1)
            if not n1:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            n2, l2 = parse_name(buf, off + 1 + l1)
            stop = off + 1 + l1 + l2
            if not n2 or stop > end:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            off = stop
        elif b == EXTERNAL_OP:
            name, nlen = parse_name(buf, off + 1)
            if not name or off + 1 + nlen + 2 > end:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            off = off + 1 + nlen + 2   # + ObjectType + ParamCount
        elif b in (IF_OP, WHILE_OP):
            pl = pkg_length(buf, off + 1)
            if not pl:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            length, p = pl
            stop = off + 1 + length
            if stop > end:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            pred = skip_term_arg(buf, p, stop)
            if pred is None or pred > stop:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            if depth < 16:
                sub_objs, sub_deg = walk_termlist(buf, pred, stop, depth + 1, lenient)
                objs.extend(sub_objs)
                degraded |= sub_deg
            off = stop
        elif b == ELSE_OP:
            pl = pkg_length(buf, off + 1)
            if not pl:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            length, p = pl
            stop = off + 1 + length
            if stop > end:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            if depth < 16:
                sub_objs, sub_deg = walk_termlist(buf, p, stop, depth + 1, lenient)
                objs.extend(sub_objs)
                degraded |= sub_deg
            off = stop
        else:
            degraded = True
            if lenient:
                off += 1
                continue
            break
    return objs, degraded


# Raw-scan fallback for degraded windows (conservative forest builder).

def raw_containers(buf):
    out = []
    truncated = False
    for off in range(HDR, len(buf) - 8):
        if len(out) >= MAX_RAW_CONTAINERS:
            truncated = True
            break
        b0 = buf[off]
        if b0 == SCOPE_OP:
            pl = pkg_length(buf, off + 1)
            if not pl:
                continue
            length, p = pl
            stop = off + 1 + length
            if length <= 0 or stop > len(buf):
                continue
            name, nlen = parse_name(buf, p)
            root_scope = (name == "" and p < len(buf) and buf[p] == 0x5C)
            if root_scope:
                name = "\\"
            if not name or p + nlen > stop:
                continue
            out.append(Obj("Scope", name, off, p + nlen, stop, lin=False))
        elif b0 == EXT_OP and off + 1 < len(buf):
            kind = {EXT_DEVICE: "Device", EXT_THERMALZONE: "ThermalZone",
                    EXT_PROCESSOR: "Processor", EXT_POWERRES: "PowerRes"}.get(buf[off + 1])
            if not kind:
                continue
            pl = pkg_length(buf, off + 2)
            if not pl:
                continue
            length, p = pl
            stop = off + 2 + length
            if length <= 0 or stop > len(buf):
                continue
            name, nlen = parse_name(buf, p)
            if not name or len(name.lstrip("\\^")) != 4 or p + nlen > stop:
                continue
            start = p + nlen + CONTAINER_TAIL[buf[off + 1]]
            if start > stop:
                continue
            out.append(Obj(kind, name, off, start, stop, lin=False))
    return out, truncated


def build_forest(containers):
    """Attribute each raw container to its innermost containing container.
    Improper partial overlaps mark BOTH suspects (one is data noise)."""
    objs = sorted(containers, key=lambda o: (o.start, -o.end))
    n = len(objs)
    parent = [None] * n
    bad = [False] * n
    for i in range(n):
        for j in range(n):
            if i == j:
                continue
            a, b = objs[i], objs[j]
            if b.start <= a.start and a.end <= b.end:
                if parent[i] is None or objs[parent[i]].start < b.start:
                    parent[i] = j
            elif (a.start < b.start < a.end < b.end) or (b.start < a.start < b.end < a.end):
                bad[i] = bad[j] = True
    return objs, parent, bad


def raw_scope_chain(objs, parent, bad, idx):
    chain = []
    i = idx
    seen = set()
    while i is not None and i not in seen and not bad[i]:
        seen.add(i)
        o = objs[i]
        chain.append((o.kind, o.name))
        i = parent[i]
    return chain


def chain_path(chain):
    return "\\" + ".".join(f"{k}:{n}" for k, n in reversed(chain)) if chain else "\\<root>"


def chain_segs_checked(chain):
    """Fully-qualified path as a tuple of bare NameSegs, root-first, plus
    whether MAX_PATH_SEGS truncated it. Leading RootChar resets the
    accumulation; each leading ^ pops one parent level (Rust twin)."""
    parts = []
    for _, n in reversed(chain):
        rest = n
        absolute = rest.startswith("\\")
        if absolute:
            rest = rest[1:]
        parents = 0
        while rest.startswith("^"):
            parents += 1
            rest = rest[1:]
        if absolute:
            parts = []
        for _ in range(parents):
            if parts:
                parts.pop()
        parts.extend(x for x in rest.split(".") if x)
    truncated = len(parts) > MAX_PATH_SEGS
    return tuple(parts[:MAX_PATH_SEGS]), truncated


def chain_segs(chain):
    """Fully-qualified path as a tuple of bare NameSegs, root-first."""
    return chain_segs_checked(chain)[0]


def chain_names(chain):
    """Bare NameSegs, root-first. Multi-seg Scope paths (\\_SB.PC00.PEG1)
    explode into their segments so anchoring by any single seg works."""
    out = []
    for _, n in reversed(chain):
        for seg in n.lstrip("\\^").split("."):
            if seg:
                out.append(seg)
    return out


# ---------------------------------------------------------------------------
# TableScan
# ---------------------------------------------------------------------------

class TableScan:
    def __init__(self, path):
        self.path = path
        with open(path, "rb") as f:
            self.buf = f.read()
        if len(self.buf) < HDR or len(self.buf) > MAX_TABLE:
            die(f"table {path}: length {len(self.buf)} outside {HDR}..={MAX_TABLE}")
        self.sig, self.length, self.oem_tid = table_meta(self.buf)
        _check_meta_text(self.sig, self.oem_tid, f"table {path}")
        if self.length != len(self.buf):
            die(
                f"table {path}: header length {self.length} != file size "
                f"{len(self.buf)} (pass the exact table dump)"
            )
        self.sha = hashlib.sha256(self.buf).hexdigest()
        self.checksum_ok = (sum(self.buf) & 0xFF) == 0
        self.linear, self.degraded = walk_termlist(self.buf, HDR, len(self.buf))
        self.tail = []
        if self.degraded:
            # 同步 Rust 全表 lenient 重扫并按 op_off 去重，避免容器中部降级且后方兄弟
            # Scope 达表尾时漏掉降级容器内部嵌套的 Device / PowerResource（#464）。
            seen_ops = {o.op_off for o in self.linear}
            tail_objs, _ = walk_termlist(self.buf, HDR, len(self.buf),
                                         lenient=True)
            for o in tail_objs:
                if o.op_off not in seen_ops:
                    o.lin = False
                    seen_ops.add(o.op_off)
                    self.tail.append(o)
        raw, self.raw_truncated = raw_containers(self.buf)
        self.raw_objs, self.raw_parent, self.raw_bad = build_forest(raw)
        (self.methods, self.methods_truncated, self.adrs,
         self.adrs_truncated, self.opaque_truncated,
         self.data_segs) = scan_structure(self.buf)
        self.prs = [o for o in self.linear + self.tail if o.kind == "PowerRes"]
        containers = [o for o in self.linear + self.tail
                      if o.kind in ("Scope", "Device", "Processor", "PowerRes", "ThermalZone")]
        # Q76: immutable _ADR map computed once at scan time (and Q74:
        # Method(_ADR) bodies parsed structurally by CallWalker).
        (self._adr_map, self.adr_map_truncated,
         self.adr_method_failure_count,
         self.adr_method_failure_first) = self._compute_adr_map()
        self.path_truncated = self._compute_path_truncated()
        self.truncated = (
            self.raw_truncated
            or self.methods_truncated
            or self.opaque_truncated
            or self.path_truncated
            or self.adrs_truncated
            or self.adr_map_truncated
            or len(containers) > MAX_CONTAINERS
        )

    def container_of(self, off):
        """Innermost container containing off. Preference: strict/lenient
        structural containers (innermost wins across both pools) > raw-scan
        fallback. Returns (grade, object_or_index) with grade "lin" | "tail"
        | "raw"."""
        # 在 linear 与 tail 合并集合中统一取最内层容器，避免外层 strict Scope
        # 遮蔽其内部通过 lenient 重扫找回的 PowerRes/Device。
        best = None
        best_grade = None
        best_key = None
        for grade, pool in (("lin", self.linear), ("tail", self.tail)):
            prio = 1 if grade == "lin" else 0
            for o in pool:
                if o.kind in ("Scope", "Device", "Processor", "PowerRes", "ThermalZone"):
                    if o.start <= off < o.end:
                        key = (o.start, -o.end, prio)
                        if best_key is None or key > best_key:
                            best = o
                            best_grade = grade
                            best_key = key
        if best is not None:
            return (best_grade, best)
        ri = None
        for i, o in enumerate(self.raw_objs):
            if self.raw_bad[i]:
                continue
            if o.start <= off < o.end:
                if ri is None or self.raw_objs[ri].start < o.start:
                    ri = i
        if ri is not None:
            return ("raw", ri)
        return None

    def chain_for(self, off):
        got = self.container_of(off)
        if got is None:
            return []
        tag, v = got
        if tag in ("lin", "tail"):
            # Walk up: innermost-to-root by window containment.
            pools = [self.linear, self.tail]
            chain = []
            cur = v
            while True:
                chain.append((cur.kind, cur.name))
                nxt = None
                for pool in pools:
                    for o in pool:
                        if o is cur:
                            continue
                        if o.kind in ("Scope", "Device", "Processor", "PowerRes", "ThermalZone"):
                            if o.start <= cur.op_off < o.end and o.op_off < cur.op_off:
                                if nxt is None or nxt.start < o.start:
                                    nxt = o
                if nxt is None:
                    break
                cur = nxt
            return chain
        return raw_scope_chain(self.raw_objs, self.raw_parent, self.raw_bad, v)

    def _compute_path_truncated(self):
        offsets = [m.op_off for m in self.methods]
        offsets.extend(off for _name, _vals, off in self.adrs)
        for off in offsets:
            if self.container_of(off) is None:
                continue
            chain = self.chain_for(off)
            if len(chain) > MAX_CHAIN:
                return True
            if chain_segs_checked(chain)[1]:
                return True
        return False

    def _method_path(self, meth):
        """Full method path (container segments + own NameString) used as
        the CallWalker scope for Method(_ADR) parsing (Q85A)."""
        nr = meth.extra.get("nr") if meth.extra else None
        if nr is None:
            return list(chain_segs(self.chain_for(meth.op_off)))
        base = [] if nr.root else list(chain_segs(self.chain_for(meth.op_off)))
        if nr.parents > len(base):
            raise ValueError("parent prefix above root")
        if nr.parents:
            base = base[:len(base) - nr.parents]
        if not nr.segs:
            raise ValueError("empty method name")
        if len(base) + len(nr.segs) > MAX_PATH_SEGS:
            raise ValueError("method path cap")
        base.extend(nr.segs)
        return base

    def _build_call_namespace(self, pg):
        """Build the call namespace once per table (Q85A), mirroring
        acpi_patch_gen.build_call_namespace without re-walking raw
        containers."""
        ns = {}
        shadow = set(pg.nonmethod_external_paths(self.buf))

        def add(path, argc):
            t = tuple(path)
            if len(t) > MAX_PATH_SEGS or t in shadow:
                return
            if t not in ns and len(ns) >= pg.MAX_NS_ENTRIES:
                raise ValueError("namespace cap")
            ns.setdefault(t, set()).add(argc)

        for m in self.methods:
            nr = m.extra.get("nr") if m.extra else None
            if nr is not None and not nr.segs:
                continue
            add(self._method_path(m), m.extra["flags"] & 0x07)
        for path, argc in pg.scan_external_methods(self.buf):
            add(list(path), argc)
        return ns

    def _compute_adr_map(self):
        """Compute scope-name -> _ADR values once at scan time (Q76).
        Sources: structural Name(_ADR, const) AND Method(_ADR) bodies
        whose structurally parsed executable expressions hold exactly one
        distinct DwordOp constant (Q74: Buffer/String/Package payloads are
        not scanned). Values attach to the innermost container name only.
        Q85A: one call namespace per table is shared by all _ADR parses.
        Q84B: per-method parse failures are counted/reported as warnings
        without refusing classification."""
        m = {}
        truncated = False
        failure_count = 0
        failure_first = None

        def attach(off, vals):
            nonlocal truncated
            got = self.container_of(off)
            if got is None:
                return
            tag, v = got
            if tag == "raw":
                if self.raw_bad[v]:
                    return
                o = self.raw_objs[v]
            else:
                o = v
            chain = self.chain_for(off)
            key = chain_segs(chain) if chain else (o.name.lstrip("\\^"),)
            if key not in m and len(m) >= MAX_ADR_ENTRIES:
                truncated = True
                return
            m.setdefault(key, set()).update(vals)

        for nm, vals, off in self.adrs:
            if nm == "_ADR":
                attach(off, vals)

        adr_methods = [meth for meth in self.methods if meth.name == "_ADR"]
        if adr_methods:
            pg = _load_patch_gen()
            try:
                ns = self._build_call_namespace(pg)
            except Exception as e:
                failure_count = len(adr_methods)
                failure_first = (adr_methods[0].op_off, str(e))
                ns = None
            if ns is not None:
                for meth in adr_methods:
                    try:
                        scope = self._method_path(meth)
                        consts = pg.method_body_dword_consts(
                            self.buf, meth.start, meth.end, scope, ns,
                            known_data=self.data_segs)
                    except Exception as e:
                        failure_count += 1
                        if failure_first is None:
                            failure_first = (meth.op_off, str(e))
                        continue
                    if len(consts) == 1:
                        attach(meth.op_off, set(consts))
        return m, truncated, failure_count, failure_first

    def adr_map(self):
        """Immutable table property computed in __init__ (Q76); return a
        copy so callers cannot mutate the cached map."""
        return {k: set(v) for k, v in self._adr_map.items()}

    def body_refs(self, body_start, body_end):
        """All NameSeg-shaped 4-byte windows in a body (conservative:
        calls and data are not distinguished)."""
        refs = set()
        for off in range(body_start, max(body_start, body_end - 3)):
            s = name_seg(self.buf, off)
            if is_name_seg(s):
                refs.add(s.decode())
        return refs


_PATCH_GEN = None


def _load_patch_gen():
    """Lazy-load the sibling structural method scanner (one source of
    truth shared with the descriptor generator / Rust twin)."""
    global _PATCH_GEN
    if _PATCH_GEN is None:
        import importlib.util
        path = os.path.join(os.path.dirname(os.path.abspath(__file__)),
                            "acpi_patch_gen.py")
        spec = importlib.util.spec_from_file_location(
            "_acpi_patch_gen_for_autoscan", path)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        _PATCH_GEN = mod
    return _PATCH_GEN


def scan_structure(buf):
    """One structural MethodOp + NameOp scan (Q48/Q65): opaque-filtered
    so 0x14/0x08 bytes inside Method bodies / Buffer / Package / String
    payloads cannot become false methods or false _ADR anchors. Returns
    (methods, methods_truncated, named_constants, named_truncated,
    opaque_truncated, data_segs)."""
    pg = _load_patch_gen()
    out = []
    try:
        found, named, named_truncated, opaque_truncated, data_segs = \
            pg.scan_structure(buf, max_named=MAX_NAMED_NAMES)
    except Exception as e:
        die(f"structural scanner failed: {e}")
    methods_truncated = False
    for off, nr, bs, be, flags in found:
        if len(out) >= MAX_METHODS:
            methods_truncated = True
            break
        prefix = "\\" if nr.root else ""
        name = prefix + ".".join(nr.segs)
        out.append(Obj("Method", name, off, bs, be,
                       extra={"flags": flags, "nr": nr}, lin=False))
    return out, methods_truncated, named, named_truncated, opaque_truncated, data_segs


def scan_methods(buf):
    """Method-only compatibility wrapper around scan_structure."""
    methods, truncated, _named, _named_truncated, _opaque_truncated, _data = \
        scan_structure(buf)
    return methods, truncated


def scan_named_names(buf):
    """NameOp integer constants from the structural opaque-filtered scan
    (Q65): returns [(name, values, op_off)], truncated. Capped at
    MAX_NAMED_NAMES; exceeding it flags the table truncated so
    classification refuses."""
    _methods, _mtrunc, named, truncated, _opaque_truncated, _data = scan_structure(buf)
    return named, truncated


def load_set(paths):
    return [TableScan(p) for p in paths]


# ---------------------------------------------------------------------------
# Classification
# ---------------------------------------------------------------------------

def _fmt_anchor_paths(paths, limit=8):
    """Deterministic, bounded path list for anchor warnings (Rust twin)."""
    ps = sorted(".".join(p) for p in paths)
    out = ", ".join(ps[:limit])
    if len(ps) > limit:
        out += f", +{len(ps) - limit} more"
    return out


def _gpu_marker_paths(tables):
    """Fully-qualified paths carrying a GPU/display marker: a Device/Scope
    named PEGP (NVIDIA/AMD PCIe graphics endpoint convention), or a
    Method named _DOD/NVJT in the subtree. Used ONLY to disambiguate
    root-port device-number matches, never as a standalone anchor."""
    marks = set()
    for t in tables:
        for o in t.linear + t.tail:
            if o.kind in ("Scope", "Device"):
                segs = chain_segs(t.chain_for(o.start))
                if len(segs) > 1 and segs[-1] == "PEGP":
                    marks.add(segs)
        for i, o in enumerate(t.raw_objs):
            if t.raw_bad[i] or o.kind not in ("Scope", "Device"):
                continue
            segs = chain_segs(t.chain_for(o.start))
            if len(segs) > 1 and segs[-1] == "PEGP":
                marks.add(segs)
        for m in t.methods:
            if m.name in ("_DOD", "NVJT"):
                segs = chain_segs(t.chain_for(m.op_off))
                if segs:
                    marks.add(segs)
    return marks


def _scope_content_paths(tables):
    """Fully-qualified paths across all tables carrying any PowerResource,
    Method, or GPU marker (PEGP Device/Scope). Used only to tell whether
    an exact function-0 _ADR match is a bare firmware placeholder stub
    (e.g. issue #507 ssdt-07 P010 with only _ADR + _STA)."""
    paths = _gpu_marker_paths(tables)
    for t in tables:
        for o in t.linear + t.tail:
            if o.kind == "PowerRes":
                segs = chain_segs(t.chain_for(o.start))
                if segs:
                    paths.add(segs)
        for i, o in enumerate(t.raw_objs):
            if t.raw_bad[i] or o.kind != "PowerRes":
                continue
            segs = chain_segs(t.chain_for(o.start))
            if segs:
                paths.add(segs)
        for m in t.methods:
            segs = chain_segs(t.chain_for(m.op_off))
            if segs:
                paths.add(segs)
    return paths


def _has_gpu_marker(path, marks):
    plen = len(path)
    for m in marks:
        if len(m) >= plen and m[:plen] == path:
            return True
    return False


def gpu_anchor_scans_detailed(tables, gpu_bdfs):
    """T1 anchor scan returning (strong_paths, weak_names, strong,
    warning). Strong anchor: a scope whose _ADR == (bus<<16) of an
    enumerated GPU (flat-bus function-0 convention), matched per bus and
    exclusive for that bus. When a bus has no exact function-0 match — or
    every exact match for that bus is a bare placeholder stub (no
    PowerResource, Method, or GPU marker in its subtree across all tables;
    issue #507) — fall back to root-port _ADR device-number matching
    (v>>16 == bus, any function, e.g. 0x00010001 on GPP0): only
    single-_ADR scopes whose subtree carries a GPU marker (PEGP Device or
    _DOD/NVJT Method), and only when exactly one such scope matches for
    the bus. A unique GPU-marked fallback supersedes a bare placeholder;
    otherwise a bare exact match is kept unchanged. Ambiguous /
    markerless / multi-_ADR composite matches refuse fail-closed with a
    warning instead of anchoring a guessed subtree (Rust twin parity).
    Weak fallback (PEGx names), used ONLY when no strong anchor exists
    anywhere - observation only unless --allow-weak is given at
    descriptor emission. Q77: strong paths capped at MAX_ANCHORS with a
    warning (classification continues, matching Rust)."""
    strong = set()
    warning = None
    want = set()
    buses = []
    for seg, bus, dev, fun in gpu_bdfs:
        # Flat-bus convention: a GPU at bb:00.f hangs off the root port at
        # device bb (function 0) of bus 0, so the port _ADR = bb<<16.
        want.add((bus << 16) | 0)
        if bus not in buses:
            buses.append(bus)
    exact_buses = set()
    exact_by_bus = {}
    for t in tables:
        for spath, vals in t.adr_map().items():
            if vals & want:
                for bus in buses:
                    if (bus << 16) in vals:
                        exact_buses.add(bus)
                        exact_by_bus.setdefault(bus, set()).add(spath)
                if spath not in strong:
                    if len(strong) < MAX_ANCHORS:
                        strong.add(spath)
                    elif warning is None:
                        warning = (
                            f"GPU anchor path cap MAX_ANCHORS ({MAX_ANCHORS}) reached - "
                            "extra strong anchor paths omitted; classification continues (may be incomplete)"
                        )
    # Issue #507: if every exact function-0 match for a bus is a bare
    # placeholder stub (no PowerResource, Method, or PEGP marker in any
    # table), allow the strict device-number fallback to check for a
    # unique GPU-marked root port on the same device number.
    placeholder_buses = set()
    if exact_buses:
        content_paths = _scope_content_paths(tables)
        for bus in exact_buses:
            if not any(_has_gpu_marker(p, content_paths) for p in exact_by_bus[bus]):
                placeholder_buses.add(bus)
    # Device-number fallback for buses with no exact function-0 match, or
    # only bare placeholder exact matches.
    fb_buses = sorted((set(buses) - exact_buses) | placeholder_buses)
    if fb_buses:
        warnings = []
        cand = {b: set() for b in fb_buses}
        multi = {b: set() for b in fb_buses}
        for t in tables:
            for spath, vals in t.adr_map().items():
                if len(vals) != 1:
                    for bus in fb_buses:
                        if any((v >> 16) == bus for v in vals):
                            multi[bus].add(spath)
                    continue
                v = next(iter(vals))
                devno = v >> 16
                for bus in fb_buses:
                    if devno == bus:
                        cand[bus].add(spath)
        marks = _gpu_marker_paths(tables) if any(cand.values()) else set()
        for bus in fb_buses:
            paths = cand[bus]
            if paths:
                marked = {p for p in paths if _has_gpu_marker(p, marks)}
                if len(marked) == 1:
                    p = next(iter(marked))
                    if bus in placeholder_buses:
                        kept = set()
                        for obus, opaths in exact_by_bus.items():
                            if obus != bus:
                                kept.update(opaths)
                        for stale in exact_by_bus[bus]:
                            if stale not in kept:
                                strong.discard(stale)
                    if p not in strong:
                        if len(strong) < MAX_ANCHORS:
                            strong.add(p)
                        elif warning is None:
                            warning = (
                                f"GPU anchor path cap MAX_ANCHORS ({MAX_ANCHORS}) reached - "
                                "extra strong anchor paths omitted; classification continues (may be incomplete)"
                            )
                elif len(marked) > 1:
                    if bus not in placeholder_buses:
                        warnings.append(
                            f"GPU device-number anchor match for bus {bus} is ambiguous: "
                            f"candidates [{_fmt_anchor_paths(marked)}] - refusing fallback "
                            "anchoring (fail-closed)"
                        )
                else:
                    if bus not in placeholder_buses:
                        warnings.append(
                            f"GPU device-number anchor match for bus {bus} found candidate "
                            f"scope(s) [{_fmt_anchor_paths(paths)}] but none carries a GPU "
                            "marker (PEGP/_DOD/NVJT) - refusing fallback anchoring (fail-closed)"
                        )
            elif multi[bus] and bus not in placeholder_buses:
                warnings.append(
                    f"GPU device-number anchor match for bus {bus}: skipped scope(s) "
                    f"with multiple _ADR values [{_fmt_anchor_paths(multi[bus])}] - "
                    "refusing fallback anchoring (fail-closed)"
                )
        if warnings:
            extra = "; ".join(warnings)
            warning = f"{warning}; {extra}" if warning else extra
    if strong:
        return strong, (), True, warning
    weak = set()
    for t in tables:
        for o in t.linear + t.tail:
            if o.kind in ("Scope", "Device") and re.fullmatch(r"PEG[0-9]", o.name.lstrip("\\^").split(".")[-1]):
                weak.add(o.name.lstrip("\\^").split(".")[-1])
    return (), weak, False, warning


def gpu_anchor_scans(tables, gpu_bdfs):
    """Compatibility wrapper returning (strong_paths, weak_names, strong)."""
    strong, weak, is_strong, _warning = gpu_anchor_scans_detailed(tables, gpu_bdfs)
    return strong, weak, is_strong


def chain_anchored(anchors, chain):
    """anchors = (strong_paths: set[tuple], weak_names: set[str], strong: bool).
    Strong: the chain's fully-qualified path IS an anchor or lies inside
    one (segment-boundary descendant). Weak (name-only): any chain segment
    matches a PEGx anchor name."""
    strong_paths, weak_names, strong = anchors
    cand = chain_segs(chain)
    if strong:
        return any(cand == a or (len(cand) >= len(a) and cand[:len(a)] == a)
                   for a in strong_paths)
    names = set(chain_names(chain))
    return bool(names & set(weak_names))


def classify_checked(tables, gpu_bdfs):
    """Run rules (a)/(b)/(c) over a table set. Returns (targets, notes,
    truncated); truncated=True means a scanner cap was hit and targeting
    is refused fail-closed (mirrors loader classify_checked)."""
    strong_paths, weak_names, strong, anchor_warning = gpu_anchor_scans_detailed(
        tables, gpu_bdfs)
    anchors = (strong_paths, weak_names, strong)
    notes = []
    if anchor_warning:
        notes.append(f"WARNING: {anchor_warning}")
    no_gpu_bdf = not gpu_bdfs
    if not strong_paths and not weak_names:
        if no_gpu_bdf:
            notes.append("no GPU BDF supplied - no GPU anchor found "
                         "(no _ADR match, no PEGx name) - targeting refused")
        else:
            notes.append("no GPU anchor found (no _ADR match, no PEGx name) - "
                         "targeting refused (fail-closed)")
    elif not strong:
        if no_gpu_bdf:
            notes.append(f"no GPU BDF supplied - weak name-only anchors "
                         f"{sorted(weak_names)} (observation only)")
        else:
            notes.append(f"weak name-only anchors {sorted(weak_names)} - "
                         "no scope _ADR matched the given BDF(s)")
    for i, t in enumerate(tables):
        if getattr(t, "adr_method_failure_count", 0) > 0:
            detail = ""
            first = getattr(t, "adr_method_failure_first", None)
            if first is not None:
                detail = f" (first @{first[0]:#x}: {first[1]})"
            notes.append(
                f"WARNING: table {i}: {t.adr_method_failure_count} "
                f"Method(_ADR) body parse failure(s) - method anchor(s) "
                f"omitted{detail}"
            )
        if getattr(t, "opaque_truncated", False):
            notes.append(
                f"table {i}: opaque-range cap MAX_OPAQUE_RANGES (16384) "
                "reached - classification incomplete, targeting refused"
            )
            return [], notes, True
        if getattr(t, "path_truncated", False):
            notes.append(
                f"table {i}: container chain/path cap (MAX_CHAIN {MAX_CHAIN}/"
                f"MAX_PATH_SEGS {MAX_PATH_SEGS}) truncated - classification "
                "incomplete, targeting refused"
            )
            return [], notes, True
        if getattr(t, "methods_truncated", False) or getattr(t, "truncated", False):
            if getattr(t, "adr_map_truncated", False):
                notes.append(
                    f"table {i}: _ADR map cap MAX_ADR_ENTRIES ({MAX_ADR_ENTRIES}) "
                    "reached - classification incomplete, targeting refused"
                )
            else:
                notes.append(f"table {i}: scan cap reached - classification incomplete, targeting refused")
            return [], notes, True

    # Index methods by name for rules (b)/(c).
    by_name = {}
    for i, t in enumerate(tables):
        for m in t.methods:
            by_name.setdefault(m.name, []).append((i, m))

    targets = []

    # Rule (a): PowerResource._OFF in an anchored chain.
    for i, t in enumerate(tables):
        for m in t.methods:
            if m.name != "_OFF":
                continue
            got = t.container_of(m.op_off)
            if got is None:
                continue
            tag, v = got
            o = v if tag != "raw" else (None if t.raw_bad[v] else t.raw_objs[v])
            if o is None or o.kind != "PowerRes":
                continue
            pr = o.name.lstrip("\\^")
            chain = t.chain_for(m.op_off)
            ev = sorted(t.body_refs(m.start, m.end) & EVIDENCE_VOCAB)
            rec = {
                "table": i, "method": m, "pr": pr, "rule": "a",
                "chain": chain_path(chain), "evidence": ev,
                "pick": None,
            }
            if chain_anchored(anchors, chain):
                targets.append(rec)
            else:
                notes.append(f"rule-a REFUSE {t.sig}/PR {pr}._OFF "
                             f"({chain_path(chain)}): scope chain not GPU-anchored")

    # Rule (b): multi-definition names (per-port copies) with exactly one
    # anchored definition. Zero-arg methods only (parameterized helpers
    # are shared by construction).
    for nm, sites in by_name.items():
        if len(sites) < 2 or nm.startswith("_") or nm in ON_DIRECTION or nm in RAILCUT_VOCAB:
            continue
        if not is_name_seg(nm.encode()):
            continue
        argless = [(i, m) for i, m in sites if (m.extra["flags"] & 0x07) == 0]
        if len(argless) != len(sites):
            continue
        anchored_sites = []
        for i, m in sites:
            chain = tables[i].chain_for(m.op_off)
            if chain_anchored(anchors, chain):
                anchored_sites.append((i, m, chain))
        if len(anchored_sites) == 1:
            i, m, chain = anchored_sites[0]
            ev = sorted(tables[i].body_refs(m.start, m.end) & EVIDENCE_VOCAB)
            # Structure alone is not enough: every per-port helper copy
            # (DL23/SDPV/HPME/CPRA...) sits in an anchored scope exactly
            # once. The rail-cut signature is semantic - the method must
            # be the OEM power-off name or touch the power-enable GPIO
            # (PWRG). Everything else is refused as an unvetted helper.
            if m.name != "POFF" and "PWRG" not in ev:
                notes.append(f"rule-b REFUSE {nm}: anchored per-port copy but "
                             f"no rail-cut signature (ev={','.join(ev) or 'none'})")
                continue
            targets.append({
                "table": i, "method": m, "pr": "", "rule": "b",
                "chain": chain_path(chain), "evidence": ev,
                "pick": None,
                "siblings": len(sites),
            })
        elif len(anchored_sites) > 1:
            notes.append(f"rule-b REFUSE {nm}: {len(anchored_sites)} anchored "
                         f"definitions (ambiguous multi-GPU?)")

    # Rule (c): GC6 vocabulary, zero-arg, invoked from an anchored scope.
    # Caller evidence comes from the structural call graph (resolved
    # invocation edges), never raw byte occurrence. Build a merged
    # cross-table call namespace so callers invoking methods defined in
    # sibling SSDTs/DSDT (e.g. #507 Insyde PG00._OFF -> M000/M219) do
    # not fail with "unresolved standalone call". Unknown callees and
    # conflicting cross-table arities remain strictly fail-closed.
    pg = _load_patch_gen()
    gc6_callers = []
    gc6_call_failures = []
    if any(nm in by_name for nm in RAILCUT_VOCAB):
        # Intentional fail-closed corpus-wide isolation (#507): if any table
        # fails during merged namespace construction, abort the whole rule-c
        # call-graph scan and refuse GC6I rather than resolving against a
        # partial namespace (mirrors Rust `classify_checked_buses`).
        corpus_ns = None
        try:
            corpus_ns = {}
            for j, t2 in enumerate(tables):
                t_ns = t2._build_call_namespace(pg)
                for path, argcs in t_ns.items():
                    if path not in corpus_ns and len(corpus_ns) >= pg.MAX_NS_ENTRIES:
                        raise ValueError("namespace cap")
                    corpus_ns.setdefault(path, set()).update(argcs)
        except Exception as e:
            gc6_callers = []
            gc6_call_failures.append(f"corpus call index: {e}")
        if corpus_ns is not None and not gc6_call_failures:
            for j, t2 in enumerate(tables):
                t_shadow = set(pg.nonmethod_external_paths(t2.buf))
                for m2 in t2.methods:
                    if b"GC6I" not in t2.buf[m2.start:m2.end]:
                        continue
                    try:
                        scope = t2._method_path(m2)
                        w = pg.CallWalker(t2.buf, corpus_ns, scope, m2.start,
                                          known_data=set(t2.data_segs),
                                          shadow=t_shadow)
                        w.parse_term_list(m2.end, 0)
                        if w.pos != m2.end:
                            raise ValueError("method body leftover")
                        if ("GC6I" in w.resolved_calls
                                and chain_anchored(anchors, t2.chain_for(m2.op_off))):
                            gc6_callers.append((j, m2.op_off))
                    except Exception as e:
                        gc6_call_failures.append(
                            f"table {j}: caller {m2.name}@{m2.op_off:#x} parse failed: {e}"
                        )
    if gc6_callers and gc6_call_failures:
        notes.append(
            f"rule-c WARNING: {len(gc6_call_failures)} GC6I caller parse "
            f"failure(s) tolerated; {len(gc6_callers)} anchored caller(s) "
            f"resolved ({gc6_call_failures[0]})"
        )
    for nm in RAILCUT_VOCAB:
        for i, m in by_name.get(nm, []):
            if (m.extra["flags"] & 0x07) != 0:
                notes.append(f"rule-c REFUSE {nm}@{m.op_off:#x}: has arguments")
                continue
            chain = tables[i].chain_for(m.op_off)
            ev = sorted(tables[i].body_refs(m.start, m.end) & EVIDENCE_VOCAB)
            if not gc6_callers and gc6_call_failures:
                notes.append(
                    f"rule-c REFUSE {nm}@{m.op_off:#x}: structural call graph "
                    f"unavailable ({gc6_call_failures[0]})"
                )
                continue
            anchored_call = bool(gc6_callers)
            if anchored_call:
                targets.append({
                    "table": i, "method": m, "pr": "", "rule": "c",
                    "chain": chain_path(chain), "evidence": ev,
                    "callers": len(gc6_callers), "pick": None,
                })
            else:
                notes.append(f"rule-c REFUSE {nm}@{m.op_off:#x}: no anchored caller found")

    # Neutralized bodies: skip with a note (idempotent re-runs).
    live = []
    for r in targets:
        m = r["method"]
        t = tables[r["table"]]
        body = t.buf[m.start:m.end]
        if body[:2] == b"\xa4\x00" and set(body[2:]) <= {0xA3}:
            notes.append(f"SKIP neutralized: {t.sig} {r['method'].name}"
                         f"{' in PR ' + r['pr'] if r['pr'] else ''} "
                         f"body@{m.start:#x} already Return(0)+NoOp")
            continue
        live.append(r)

    # Weak-anchor ambiguity gate: refuse ALL same-(rule, name, parent)
    # sites across the whole table set when the anchor is name-only
    # (matches loader classify_checked; VMD-remapped ports reuse names).
    if not strong:
        wgroups = {}
        for r in live:
            wgroups.setdefault((r["rule"], r["method"].name, r["pr"]), []).append(r)
        for key, rs in wgroups.items():
            if len(rs) > 1:
                for r in rs:
                    r["refused_weak_ambiguous"] = True
                    notes.append(
                        f"weak-anchor REFUSE {r['method'].name}@{r['pr']}: "
                        "ambiguous without _ADR anchor"
                    )
        live = [r for r in live if not r.get("refused_weak_ambiguous")]

    # Q79B: weak (name-only) targets stay visible for observation but are
    # marked so descriptor emission refuses unless --allow-weak is passed.
    if not strong:
        for r in live:
            r["weak_anchor"] = True

    # pick numbering, matching loader TableScan::locate_method_pick:
    # - parent set (rule-a): 1-based index among same-named methods whose
    #   containing container is a PowerRes with that name, file order;
    # - parent empty (rule-b/rule-c): 1-based index among ALL same-named
    #   methods whose containing container is NOT a PowerRes, file order.
    # The old loop skipped every non-PowerRes method for parentless
    # targets, so a rule-b/rule-c target past the first non-PR method
    # always emitted pick 1 and resolved to the wrong body.
    for r in live:
        i, t = r["table"], tables[r["table"]]
        idx = 0
        for m2 in t.methods:
            if m2.name != r["method"].name:
                continue
            g = t.container_of(m2.op_off)
            o2 = None
            if g is not None:
                tag2, v2 = g
                o2 = v2 if tag2 != "raw" else (None if t.raw_bad[v2] else t.raw_objs[v2])
            is_pr = o2 is not None and o2.kind == "PowerRes"
            if r["pr"]:
                if not is_pr:
                    continue
                pr2 = o2.name.lstrip("\\^")
                if pr2 != r["pr"]:
                    continue
            else:
                if is_pr:
                    continue
            if m2.op_off < r["method"].op_off:
                idx += 1
        r["pick"] = idx + 1
    if len(live) > MAX_TARGETS:
        notes.append(f"MAX_TARGETS cap ({MAX_TARGETS}) reached - classification incomplete, targeting refused")
        # Q104B: keep the live list (Rust parity); callers must check
        # `truncated` before targeting/writing.
        return live, notes, True
    return live, notes, False


def classify(tables, gpu_bdfs):
    """Compatibility wrapper returning (targets, notes)."""
    targets, notes, _ = classify_checked(tables, gpu_bdfs)
    return targets, notes


# ---------------------------------------------------------------------------
# Corpus metrics + descriptor emission + selftest
# ---------------------------------------------------------------------------

def body_range(t, r):
    return (r["method"].start, r["method"].end)


# Ground truth = the CORRECT rail-cut set (v2-grade semantics), not
# "what the first shipped descriptor happened to contain": the direct-mode
# set includes POFF (same per-port primitive as the hybrid round-2 edit;
# v1 shipped before POFF was discovered - direct mode just never relocks).
# Body windows are [start, PkgLength-end) - the length includes its own
# lead bytes, so the end is off+1+plen (2026-12-15 fix: was off+plen,
# one byte short; iasl-style decode of TU106 PG00._OFF If-pkg ends 0x5f9).
SET_EXPECTATIONS = {
    "tu106-1f07-acpi-dump": {(0x5DF, 0x5F9)},
    "y9000k-direct": {(0x7739, 0x790C), (0x7C02, 0x7D12), (0xDCA, 0xE54)},
    "y9000k-hybrid": {(0x7739, 0x790C), (0x7C02, 0x7D12), (0xE00, 0xE8A)},
}

# Expected pick per body window (Q39): body equality alone let the old
# parentless pick=1 bug pass corpus while boot resolved the wrong method.
PICK_EXPECTATIONS = {
    "tu106-1f07-acpi-dump": {(0x5DF, 0x5F9): 1},
    "y9000k-direct": {
        (0x7739, 0x790C): 6,
        (0x7C02, 0x7D12): 6,
        (0xDCA, 0xE54): 1,
    },
    "y9000k-hybrid": {
        (0x7739, 0x790C): 6,
        (0x7C02, 0x7D12): 6,
        (0xE00, 0xE8A): 1,
    },
}


def set_key(dirname):
    d = dirname.rstrip("/\\")
    name = os.path.basename(d)
    if name == "acpi":          # .../acpi layouts: use the parent dir
        name = os.path.basename(os.path.dirname(d))
    if "hybrid" in name:
        return "y9000k-hybrid"
    if "y9000k-acpi" in name:
        return "y9000k-direct"
    return name


def index_dump_issues(path):
    """Q91A/Q92B/Q99A: inspect the dump-local index.txt next to `path`.
    Returns a list of (kind, message) issues:
      kind = truncated | dump_failed | stale | manifest_missing |
             stale_unknown | unreadable | legacy_index
    Missing directory/index.txt => [] (a raw extraction is allowed).
    An unreadable index is fail-closed; a manifest section with zero
    entries is an empty manifest (every file manifest_missing); a legacy
    index without any manifest section is warned (legacy_index)."""
    idx = os.path.join(os.path.dirname(os.path.abspath(path)), "index.txt")
    if not os.path.exists(idx):
        return []
    name = os.path.basename(path)
    issues = []
    manifest = set()
    stale = set()
    dump_failed = False
    manifest_header_seen = False
    try:
        with open(idx, encoding="utf-8", errors="replace") as fh:
            lines = fh.readlines()
    except OSError as e:
        return [("unreadable", f"{idx}: unreadable ({e})")]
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
            issues.append((
                "stale_unknown",
                f"{idx}: STALE-UNKNOWN marker (verify directory contents)",
            ))
        elif line.startswith("# TRUNCATED"):
            issues.append((
                "truncated",
                f"{idx}: TRUNCATED marker - dump incomplete "
                f"({line[len('# TRUNCATED'):].strip(' :')})",
            ))
        elif line.startswith("# DUMP-FAILED"):
            dump_failed = True
            issues.append((
                "dump_failed",
                f"{idx}: DUMP-FAILED marker - dump invalid "
                f"({line[len('# DUMP-FAILED'):].strip(' :')})",
            ))
        elif line.startswith("# SKIPPED "):
            issues.append((
                "skipped",
                f"{idx}: SKIPPED marker - table omitted "
                f"({line[len('# SKIPPED '):].strip()})",
            ))
        elif line.startswith("# WRITE-FAILED"):
            issues.append((
                "write_failed",
                f"{idx}: WRITE-FAILED marker - table missing "
                f"({line[len('# WRITE-FAILED'):].strip(' :')})",
            ))
        elif line.startswith("# MISSING-DSDT"):
            issues.append((
                "missing_dsdt",
                f"{idx}: MISSING-DSDT marker "
                f"({line[len('# MISSING-DSDT'):].strip(' :')})",
            ))
        elif line.startswith("# MISSING-FACP"):
            issues.append((
                "missing_facp",
                f"{idx}: MISSING-FACP marker "
                f"({line[len('# MISSING-FACP'):].strip(' :')})",
            ))
    if name in stale:
        issues.append(("stale", f"{name}: marked STALE by dump index"))
    if manifest_header_seen and name not in manifest:
        issues.append(("manifest_missing",
                       f"{name}: not listed in dump index manifest"))
    if not manifest_header_seen and not dump_failed:
        issues.append((
            "legacy_index",
            f"{idx}: no manifest section (legacy index) - file membership not verified",
        ))
    return issues


def index_marked_truncated(path):
    """Compatibility wrapper: True when the sibling index has a
    `# TRUNCATED` marker."""
    return any(kind == "truncated" for kind, _ in index_dump_issues(path))


def corpus_table_paths(d):
    """Collect DSDT/SSDT .aml files, honoring a dump-local index.txt
    manifest when present (Q61: never blindly glob stale ssdt-* files
    left by an older dump). Returns (paths, notes)."""
    paths = []
    notes = []
    for root, _, files in os.walk(d):
        files = sorted(files)
        manifest = set()
        stale = set()
        dump_failed = False
        manifest_header_seen = False
        skip_all = False
        if "index.txt" in files:
            idx = os.path.join(root, "index.txt")
            try:
                with open(idx, encoding="utf-8", errors="replace") as fh:
                    for line in fh:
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
                            notes.append(
                                f"{idx}: STALE-UNKNOWN marker (verify directory contents)"
                            )
                        elif line.startswith("# TRUNCATED"):
                            notes.append(
                                f"{idx}: TRUNCATED marker - dump incomplete "
                                f"({line[len('# TRUNCATED'):].strip(' :')})"
                            )
                        elif line.startswith("# DUMP-FAILED"):
                            dump_failed = True
                            notes.append(
                                f"{idx}: DUMP-FAILED marker - dump invalid "
                                f"({line[len('# DUMP-FAILED'):].strip(' :')})"
                            )
                        elif line.startswith("# SKIPPED "):
                            notes.append(
                                f"{idx}: SKIPPED marker - table omitted "
                                f"({line[len('# SKIPPED '):].strip()})"
                            )
                        elif line.startswith("# WRITE-FAILED"):
                            notes.append(
                                f"{idx}: WRITE-FAILED marker - table missing "
                                f"({line[len('# WRITE-FAILED'):].strip(' :')})"
                            )
                        elif line.startswith("# MISSING-DSDT"):
                            notes.append(
                                f"{idx}: MISSING-DSDT marker "
                                f"({line[len('# MISSING-DSDT'):].strip(' :')})"
                            )
                        elif line.startswith("# MISSING-FACP"):
                            notes.append(
                                f"{idx}: MISSING-FACP marker "
                                f"({line[len('# MISSING-FACP'):].strip(' :')})"
                            )
            except OSError as e:
                # Q99A: an existing but unreadable index must not fall back
                # to a blind directory glob.
                skip_all = True
                notes.append(
                    f"{idx}: index unreadable ({e}) - skipping all .aml in this directory"
                )
            if not skip_all and not manifest_header_seen and not dump_failed:
                notes.append(
                    f"{idx}: legacy index without manifest section - file membership not verified"
                )
        if skip_all:
            continue
        for f in files:
            lf = f.lower()
            if not (lf.endswith(".aml") and (lf.startswith("dsdt") or lf.startswith("ssdt"))):
                continue
            if dump_failed:
                notes.append(f"{f}: skipped (dump marked DUMP-FAILED)")
                continue
            if manifest_header_seen and f not in manifest:
                notes.append(f"{f}: skipped (not in dump manifest)")
                continue
            if f in stale:
                notes.append(f"{f}: skipped (marked STALE by dump)")
                continue
            paths.append(os.path.join(root, f))
    return paths, notes


def cmd_corpus(dirs, gpu_bdfs):
    """Scan each corpus set; compare target body ranges to ground truth."""
    all_ok = True
    for d in dirs:
        key = set_key(d)
        paths, path_notes = corpus_table_paths(d)
        if not paths:
            print(f"[{key}] no aml files found")
            for n in path_notes:
                print(f"    note: {n}")
            all_ok = False
            continue
        for n in path_notes:
            print(f"[{key}] note: {n}")
        trunc_dump = any(
            "TRUNCATED marker" in n
            or "DUMP-FAILED marker" in n
            or "SKIPPED marker" in n
            or "WRITE-FAILED marker" in n
            or "MISSING-DSDT marker" in n
            or "MISSING-FACP marker" in n
            for n in path_notes
        )
        tables = load_set(paths)
        targets, notes, truncated = classify_checked(tables, gpu_bdfs)
        notes = list(notes)
        bad_ck = [f"{tables[i].sig}/{tables[i].oem_tid}"
                  for i, t in enumerate(tables)
                  if not getattr(t, "checksum_ok", True)]
        if bad_ck:
            notes.append("ACPI table checksum BAD: " + ", ".join(bad_ck))
        # Q103A: appear only in emit_descriptor/from_scan before; corpus
        # must also fail on byte-identical duplicate tables.
        seen_sha = {}
        dup_tables = []
        for i, t in enumerate(tables):
            if t.sha in seen_sha:
                dup_tables.append(
                    f"table {i} ({t.sig}/{t.oem_tid}) == table {seen_sha[t.sha]}"
                )
            else:
                seen_sha[t.sha] = i
        if dup_tables:
            notes.append("duplicate table SHA256: " + "; ".join(dup_tables))
        got = {body_range(tables[r["table"]], r) for r in targets}
        got_picks = {body_range(tables[r["table"]], r): r["pick"] for r in targets}
        exp = SET_EXPECTATIONS.get(key)
        exp_picks = PICK_EXPECTATIONS.get(key)
        ok = (exp is not None and not truncated and not trunc_dump and not bad_ck
              and not dup_tables and got == exp
              and (exp_picks is None or got_picks == exp_picks))
        if trunc_dump:
            status = "FAIL"
        elif ok:
            status = "PASS"
        elif dup_tables:
            status = "FAIL"
        elif exp is None:
            status = "OBSERVE"
        else:
            status = "FAIL"
        if trunc_dump:
            print(f"[{key}] WARNING: dump index marked TRUNCATED/DUMP-FAILED - set is incomplete")
        if status == "FAIL":
            all_ok = False
        print(f"[{key}] {status}: {len(got)} target(s)")
        for r in targets:
            s, e = body_range(tables[r["table"]], r)
            print(f"    {tables[r['table']].sig}/{tables[r['table']].oem_tid} "
                  f"{r['method'].name}{'@PR ' + r['pr'] if r['pr'] else ''} "
                  f"body {s:#x}..{e:#x} rule-{r['rule']} pick {r['pick']} "
                  f"ev={','.join(r['evidence']) or '-'}")
        for n in notes:
            print(f"    note: {n}")
        if exp is not None and got != exp:
            print(f"    expected: {sorted(exp)}")
            print(f"    missing : {sorted(exp - got)}")
            print(f"    extra   : {sorted(got - exp)}")
        if exp_picks is not None and got_picks != exp_picks:
            print(f"    expected picks: {exp_picks}")
            print(f"    got picks     : {got_picks}")
    return 0 if all_ok else 1


def emit_descriptor(tables, targets, out_path, allow_weak=False,
                    allow_empty=False):
    for i, t in enumerate(tables):
        _check_meta_text(t.sig, t.oem_tid, f"descriptor table {i}")
    if any(getattr(t, "truncated", False) or getattr(t, "methods_truncated", False)
           for t in tables):
        die("refusing to emit descriptor: scanner cap reached (classification incomplete)")
    bad_ck = [i for i, t in enumerate(tables)
              if getattr(t, "checksum_ok", True) is False]
    if bad_ck:
        die(f"refusing to emit descriptor: table index {bad_ck} has BAD ACPI checksum")
    weak = [r for r in targets if r.get("weak_anchor")]
    if weak and not allow_weak:
        names = ", ".join(sorted({r["method"].name for r in weak}))
        die(
            f"refusing to emit descriptor: {len(weak)} target(s) rely on weak "
            f"name-only anchors ({names}); pass --allow-weak to override"
        )
    # Q50: dedupe targets by (table, name, parent, pick) and report.
    deduped = []
    seen_targets = set()
    dup_count = 0
    for r in targets:
        key = (r["table"], r["method"].name, r["pr"] or None, r.get("pick"))
        if key in seen_targets:
            dup_count += 1
            print(
                f"acpi_autoscan: duplicate target ignored: "
                f"table {r['table']} {r['method'].name}"
                f"{'@PR ' + r['pr'] if r['pr'] else ''} pick {r.get('pick')}",
                file=sys.stderr,
            )
            continue
        seen_targets.add(key)
        deduped.append(r)
    if dup_count:
        print(
            f"acpi_autoscan: deduplicated {dup_count} duplicate target(s)",
            file=sys.stderr,
        )
    targets = deduped
    if len(targets) > MAX_TARGETS:
        die(f"refusing to emit descriptor: {len(targets)} targets exceed MAX_TARGETS ({MAX_TARGETS})")
    # A descriptor pin is matched by full-table SHA-256; byte-identical
    # candidate tables make that match ambiguous (the loader refuses with
    # TableNotFound), so never emit such a descriptor in the first place.
    seen_sha = {}
    for i, t in enumerate(tables):
        if t.sha in seen_sha:
            die(
                f"refusing to emit descriptor: table {i} ({t.sig}/{t.oem_tid}) is "
                f"byte-identical to table {seen_sha[t.sha]} (sha256 {t.sha}); "
                "loader cannot pin an ambiguous duplicate"
            )
        seen_sha[t.sha] = i
    if not targets and not allow_empty:
        die(
            "refusing to emit descriptor: no targets (empty descriptor); "
            "pass --allow-empty to override"
        )
    lines = [
        "# generated by acpi_autoscan (three-tier arm, mode patch;",
        "# locator edits - the loader resolves method bodies at boot)",
        "mode patch",
    ]
    by_table = {}
    for r in targets:
        by_table.setdefault(r["table"], []).append(r)
    if len(by_table) > MAX_DESCS:
        die(
            f"refusing to emit descriptor: {len(by_table)} tables exceed "
            f"loader MAX_DESCS ({MAX_DESCS})"
        )
    for i in sorted(by_table):
        t = tables[i]
        if len(by_table[i]) > MAX_EDITS:
            die(
                f"refusing to emit descriptor: table {i} has {len(by_table[i])} "
                f"edits exceeding loader MAX_EDITS ({MAX_EDITS})"
            )
        lines.append(f"table {t.sig} {t.oem_tid if t.oem_tid else 'UNKNOWN'}")
        lines.append("sha256 " + t.sha)
        for r in by_table[i]:
            if not isinstance(r.get("pick"), int) or r["pick"] < 1:
                die(f"internal error: target {r['method'].name} has invalid pick {r.get('pick')!r}")
            body_len = r["method"].end - r["method"].start
            if body_len < 2 or body_len > MAX_EDIT_BYTES:
                die(
                    f"refusing to emit descriptor: target {r['method'].name} body "
                    f"length {body_len} outside 2..={MAX_EDIT_BYTES} "
                    "(loader MAX_EDIT_BYTES)"
                )
            parts = ["edit", "method", r["method"].name]
            if r["pr"]:
                parts += ["parent", r["pr"]]
            # Always emit the explicit 1-based pick; an omitted pick now
            # requires a unique match in the loader and refuses ambiguity.
            parts += ["pick", str(r["pick"])]
            lines.append(" ".join(parts))
    text = "\n".join(lines) + "\n"
    if out_path:
        with open(out_path, "w", newline="\n") as f:
            f.write(text)
        print(f"wrote {out_path}")
    else:
        sys.stdout.write(text)


def selftest():
    """Synthetic mini-table: linear walk structure + _ADR anchor + rules."""
    def seg(s):
        return s.encode("ascii")

    def pkg1(payload):
        assert len(payload) + 1 <= 0x3F
        return bytes([len(payload) + 1]) + payload

    #   Scope(\_SB.PCI0.PEG1) { PowerResource(PXP_) { Method(_OFF){...} }
    #                           Name(_ADR, 0x00010000) }
    adr = bytes([NAME_OP]) + seg("_ADR") + bytes([DWORD_OP]) + struct.pack("<I", 0x00010000)
    off_body = bytes([0x74, 0x0A, 0x02]) + seg("PGOF") + bytes([0x0A, 0x00])
    off_m = bytes([METHOD_OP]) + pkg1(seg("_OFF") + bytes([0x00]) + off_body)
    pr = bytes([EXT_OP, EXT_POWERRES]) + pkg1(seg("PXP_") + bytes([0x00]) + struct.pack("<H", 0) + off_m)
    inner = pr + adr
    sc_name = bytes([0x5C, 0x2F, 0x03]) + seg("_SB_") + seg("PCI0") + seg("PEG1")
    # Scope body len = inner + name; PkgLength must cover name + body.
    scope = bytes([SCOPE_OP]) + pkg1(sc_name + inner)
    body = scope
    # Header: sig(4) len(4) rev(1) cksum(1) oemid(6) oemtid(8) oemrev(4)
    # creator(4) creatorrev(4) = 36; the 8-byte pad = rev + cksum + oemid.
    hdr = bytearray(b"SSDT" + struct.pack("<I", HDR + len(body)) +
                    bytes([2, 0]) + b"TEST  " + b"TB01    " +
                    struct.pack("<I", 1) + b"INTL" + struct.pack("<I", 0))
    hdr[9] = 0
    hdr[9] = (-sum(hdr) & 0xFF)
    tbl = bytes(hdr) + body
    import tempfile
    with tempfile.NamedTemporaryFile(suffix=".aml", delete=False) as f:
        f.write(tbl)
        path = f.name
    t = TableScan(path)
    kinds = sorted(o.kind for o in t.linear if o.kind != "Name")
    assert kinds == ["Method", "PowerRes", "Scope"], kinds
    adr = t.adr_map()
    assert adr.get(("_SB_", "PCI0", "PEG1")) == {0x00010000}, adr
    a_paths, a_weak, a_strong = gpu_anchor_scans([t], [(0, 1, 0, 0)])
    assert a_strong and a_paths == {("_SB_", "PCI0", "PEG1")}, (a_paths, a_strong)
    targets, notes = classify([t], [(0, 1, 0, 0)])
    assert len(targets) == 1, (targets, notes)
    r = targets[0]
    assert r["rule"] == "a" and r["pr"] == "PXP_" and r["pick"] == 1, r
    assert "PGOF" in r["evidence"], r
    # The locator the descriptor would carry must resolve back to the body.
    assert r["method"].name == "_OFF"

    def meth(name, body):
        return bytes([METHOD_OP]) + pkg1(seg(name) + bytes([0x00]) + body)

    # Rule-b parentless pick parity: three POFF definitions (PEG0, PEG2,
    # PEG1-anchored); the anchored one is the third non-PR POFF by file
    # order, so its pick must be 3 - not 1 as the old PowerRes-only loop
    # emitted.
    sig_body = bytes([0x74, 0x0A, 0x02]) + seg("PWRG") + bytes([0x0A, 0x00])
    adr2 = bytes([NAME_OP]) + seg("_ADR") + bytes([DWORD_OP]) + struct.pack("<I", 0x00010000)
    def sc(path, payload):
        name_bytes = bytes([0x5C, 0x2F, len(path)]) + b"".join(seg(s) for s in path)
        return bytes([SCOPE_OP]) + pkg1(name_bytes + payload)
    body2 = sc(["_SB_", "PC00", "PEG0"], meth("POFF", sig_body)) + \
            sc(["_SB_", "PC00", "PEG2"], meth("POFF", sig_body)) + \
            sc(["_SB_", "PC00", "PEG1"], adr2 + meth("POFF", sig_body))
    hdr2 = bytearray(b"SSDT" + struct.pack("<I", HDR + len(body2)) +
                     bytes([2, 0]) + b"TEST  " + b"TB02    " +
                     struct.pack("<I", 1) + b"INTL" + struct.pack("<I", 0))
    hdr2[9] = 0
    hdr2[9] = (-sum(hdr2) & 0xFF)
    with tempfile.NamedTemporaryFile(suffix=".aml", delete=False) as f:
        f.write(bytes(hdr2) + body2)
        path2 = f.name
    t2 = TableScan(path2)
    targets2, notes2 = classify([t2], [(0, 1, 0, 0)])
    poff = [x for x in targets2 if x["method"].name == "POFF"]
    assert len(poff) == 1 and poff[0]["rule"] == "b" and poff[0]["pick"] == 3, \
        (targets2, notes2)
    os.unlink(path2)
    print("selftest OK: synthetic walk/anchor/classification checks passed")
    os.unlink(path)


def main():
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except Exception:
            pass
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--aml", help="scan one table")
    ap.add_argument("--corpus", nargs="+", help="scan dir(s) of dsdt+ssdt as table sets")
    ap.add_argument("--gpu", action="append", default=[],
                    help="GPU BDF like 01:00.0 or 0000:01:00.0 (repeatable)")
    ap.add_argument("--emit-descriptor", metavar="FILE",
                    help="write v2 mode-patch descriptor for --aml targets")
    ap.add_argument("--allow-weak", action="store_true",
                    help="allow descriptor emission from weak name-only PEGx anchors")
    ap.add_argument("--allow-empty", action="store_true",
                    help="allow descriptor emission with zero targets/edits")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()

    if args.selftest:
        selftest()
        return

    gpu_bdfs = []
    for s in args.gpu:
        m = re.fullmatch(r"(?:\d+:)?([0-9a-fA-F]{2}):([0-9a-fA-F]{2})\.([0-7])", s)
        if not m:
            die(f"--gpu {s!r} not in bb:dd.f form")
        bus, dev, fun = int(m.group(1), 16), int(m.group(2), 16), int(m.group(3))
        gpu_bdfs.append((0, bus, dev, fun))

    if args.aml:
        t = TableScan(args.aml)
        tables = [t]
        targets, notes, truncated = classify_checked(tables, gpu_bdfs)
        print(f"table {t.sig}/{t.oem_tid} len={t.length} "
              f"checksum={'ok' if t.checksum_ok else 'BAD'} sha256={t.sha}")
        for r in targets:
            s, e = body_range(t, r)
            print(f"  TARGET {r['method'].name}{'@PR ' + r['pr'] if r['pr'] else ''} "
                  f"body {s:#x}..{e:#x} rule-{r['rule']} pick {r['pick']} "
                  f"chain={r['chain']} ev={','.join(r['evidence']) or '-'}"
                  f"{' weak' if r.get('weak_anchor') else ''}")
        for n in notes:
            print(f"  note: {n}")
        dump_issues = index_dump_issues(args.aml)
        for kind, msg in dump_issues:
            print(f"  note: {msg}")
        emit_refuse = {"truncated", "dump_failed", "stale",
                       "manifest_missing", "unreadable",
                       "skipped", "write_failed",
                       "missing_dsdt", "missing_facp"}
        blocking = [kind for kind, _ in dump_issues
                    if kind in emit_refuse]
        if args.emit_descriptor and blocking:
            die(
                "refusing to emit descriptor: source dump index issue(s): "
                + ", ".join(blocking)
            )
        if args.emit_descriptor:
            if truncated:
                die("refusing to emit descriptor: classification truncated by scanner cap")
            emit_descriptor(tables, targets, args.emit_descriptor,
                            allow_weak=args.allow_weak,
                            allow_empty=args.allow_empty)
        return

    if args.corpus:
        sys.exit(cmd_corpus(args.corpus, gpu_bdfs))

    ap.error("nothing to do: --aml, --corpus or --selftest")


if __name__ == "__main__":
    main()
