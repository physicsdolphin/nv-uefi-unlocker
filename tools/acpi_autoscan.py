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


def skip_term_arg(buf, off):
    """Skip one TermArg (NameOp values etc.). Returns end offset, or None
    when the shape is unknown (caller degrades). Conservative: only the
    shapes that occur in real NameOp values are recognized."""
    if off >= len(buf):
        return None
    b = buf[off]
    if b in (BYTE_OP,):
        return off + 2
    if b in (WORD_OP,):
        return off + 3
    if b in (DWORD_OP,):
        return off + 5
    if b in (QWORD_OP,):
        return off + 9
    if b == STRING_OP:
        e = off + 1
        while e < len(buf) and buf[e] != 0x00:
            e += 1
        return e + 1 if e < len(buf) else None
    if b == BUFFER_OP or b == PACKAGE_OP:
        pl = pkg_length(buf, off + 1)
        if not pl:
            return None
        return off + 1 + pl[0]
    if b <= 0x06:                 # ZeroOp/OneOp/OnesOp/small rev range
        return off + 1
    if 0x60 <= b <= 0x6E:         # LocalX / ArgX
        return off + 1
    if b == EXT_OP and off + 1 < len(buf) and buf[off + 1] in (0x30, 0x31):
        return off + 2            # RevisionOp / DebugOp
    name, nlen = parse_name(buf, off)   # object reference / method invocation
    if name:
        return off + nlen
    return None


def table_meta(buf):
    sig = buf[0:4].decode("ascii", "replace")
    (length,) = struct.unpack_from("<I", buf, 4)
    oem_tid = buf[16:24].decode("ascii", "replace").rstrip("\x00 ").strip()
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
                # PkgLength-bounded: OpRegion has NameSeg+type+2 TermArgs
                # before its (absent) body; Field shapes are self-bounded.
                if sub == EXT_OPREGION:
                    nm, nlen = parse_name(buf, off + 2)
                    if not nm:
                        degraded = True
                        break
                    e = skip_term_arg(buf, off + 2 + nlen + 1)
                    if e is None:
                        degraded = True
                        break
                    e = skip_term_arg(buf, e)
                    if e is None:
                        degraded = True
                        break
                    off = e
                else:
                    pl = pkg_length(buf, off + 2)
                    if not pl:
                        degraded = True
                        break
                    off = off + 2 + pl[0]
            elif sub == EXT_DATAREGION:
                nm, nlen = parse_name(buf, off + 2)
                if not nm:
                    degraded = True
                    if lenient:
                        off += 1
                        continue
                    break
                off = off + 2 + nlen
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
            e = skip_term_arg(buf, off + 1 + nlen)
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
            if not n2:
                degraded = True
                if lenient:
                    off += 1
                    continue
                break
            off = off + 1 + l1 + l2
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
            pred = skip_term_arg(buf, p)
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
    for off in range(HDR, len(buf) - 8):
        b0 = buf[off]
        if b0 == SCOPE_OP:
            pl = pkg_length(buf, off + 1)
            if not pl:
                continue
            length, p = pl
            if length <= 0 or off + length > len(buf):
                continue
            name, nlen = parse_name(buf, p)
            if not name or p + nlen > off + length:
                continue
            out.append(Obj("Scope", name, off, p + nlen, off + length, lin=False))
        elif b0 == EXT_OP and off + 1 < len(buf):
            kind = {EXT_DEVICE: "Device", EXT_THERMALZONE: "ThermalZone",
                    EXT_PROCESSOR: "Processor", EXT_POWERRES: "PowerRes"}.get(buf[off + 1])
            if not kind:
                continue
            pl = pkg_length(buf, off + 2)
            if not pl:
                continue
            length, p = pl
            if length <= 0 or off + length > len(buf):
                continue
            name, nlen = parse_name(buf, p)
            if not name or len(name.lstrip("\\^")) != 4 or p + nlen > off + length:
                continue
            start = p + nlen + CONTAINER_TAIL[buf[off + 1]]
            if start > off + length:
                continue
            out.append(Obj(kind, name, off, start, off + length, lin=False))
    return out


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


def chain_segs(chain):
    """Fully-qualified path as a tuple of bare NameSegs, root-first.
    A name starting with RootChar resets the accumulation (absolute)."""
    parts = []
    for _, n in reversed(chain):
        absolute = n.startswith("\\")
        segs = [x for x in n.lstrip("\\^").split(".") if x]
        if absolute:
            parts = segs
        else:
            parts.extend(segs)
    return tuple(parts)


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
        self.buf = open(path, "rb").read()
        self.sig, self.length, self.oem_tid = table_meta(self.buf)
        self.sha = hashlib.sha256(self.buf).hexdigest()
        self.linear, self.degraded = walk_termlist(self.buf, HDR, len(self.buf))
        self.tail = []
        if self.degraded:
            tail_start = max((o.end for o in self.linear), default=HDR)
            if tail_start < len(self.buf):
                self.tail, _ = walk_termlist(self.buf, tail_start, len(self.buf),
                                             lenient=True)
        self.raw_objs, self.raw_parent, self.raw_bad = build_forest(raw_containers(self.buf))
        self.methods = scan_methods(self.buf)
        self.adrs = scan_named_names(self.buf)
        self.prs = [o for o in self.linear + self.tail if o.kind == "PowerRes"]

    def container_of(self, off):
        """Innermost container containing off. Preference: strict-walk
        object > lenient-tail object > raw-scan fallback. Returns
        (grade, object_or_index) with grade "lin" | "tail" | "raw"."""
        for grade, pool in (("lin", self.linear), ("tail", self.tail)):
            best = None
            for o in pool:
                if o.kind in ("Scope", "Device", "Processor", "PowerRes", "ThermalZone"):
                    if o.start <= off < o.end:
                        if best is None or best.start < o.start:
                            best = o
            if best is not None:
                return (grade, best)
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

    def adr_map(self):
        """scope-name -> _ADR values, from BOTH shapes:
        - Name(_ADR, const): attributed to the innermost containing scope.
        - Method(_ADR) with exactly one Dword const in the body (the Insyde
          form `Local0 = 0x...; If (CondRefOf(CPRA)) {...}; Return(Local0)`,
          Y9000K dsdt 5452/5471): the default constant IS the port address;
          the CondRefOf override is runtime-only and does not hide it.
        Values attach to the innermost container name only (attaching up
        the chain would anchor every sibling through shared parents like
        PC00)."""
        m = {}

        def attach(off, vals):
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
            m.setdefault(key, set()).update(vals)

        for nm, vals, off in self.adrs:
            if nm == "_ADR":
                attach(off, vals)

        for meth in self.methods:
            if meth.name != "_ADR":
                continue
            consts = set()
            i = meth.start
            while i + 5 <= meth.end:
                if self.buf[i] == DWORD_OP:
                    consts.add(struct.unpack_from("<I", self.buf, i + 1)[0])
                    i += 5
                else:
                    i += 1
            # exactly one distinct dword => the unambiguous default port
            if len(consts) == 1:
                attach(meth.op_off, consts)
        return m

    def body_refs(self, body_start, body_end):
        """All NameSeg-shaped 4-byte windows in a body (conservative:
        calls and data are not distinguished)."""
        refs = set()
        for off in range(body_start, max(body_start, body_end - 3)):
            s = name_seg(self.buf, off)
            if is_name_seg(s):
                refs.add(s.decode())
        return refs


def scan_methods(buf):
    out = []
    for off in range(HDR, len(buf) - 6):
        if buf[off] != METHOD_OP:
            continue
        pl = pkg_length(buf, off + 1)
        if not pl:
            continue
        length, p = pl
        if length <= 0 or off + length > len(buf):
            continue
        name, nlen = parse_name(buf, p)
        if not name or p + nlen >= off + length:
            continue
        # Body window: from after NamePath+MethodFlags to the PkgLength
        # end. The PkgLength lead sits at off+1 and the length INCLUDES
        # those lead bytes, so the package ends at off+1+length (verified
        # against TU106 ssdt-02 PG00._OFF: If-pkg ends exactly at 0x5f9).
        out.append(Obj("Method", name, off, p + nlen + 1, off + 1 + length,
                       extra={"flags": buf[p + nlen]}, lin=False))
    return out


def scan_named_names(buf):
    """Name(...) integer constants in the shapes an _ADR takes:
    NameSeg + DwordOp / WordOp / ByteOp, and PackageOp windows (elements
    scanned for DwordOp). Returns [(name, values, op_off)]."""
    out = []
    for off in range(HDR, len(buf) - 8):
        if buf[off] != NAME_OP:
            continue
        seg = name_seg(buf, off + 1)
        if not is_name_seg(seg):
            continue
        nm = seg.decode()
        if off + 5 >= len(buf):
            continue
        lead = buf[off + 5]
        if lead == DWORD_OP and off + 10 <= len(buf):
            v = struct.unpack_from("<I", buf, off + 6)[0]
            out.append((nm, [v], off))
        elif lead == WORD_OP and off + 8 <= len(buf):
            v = struct.unpack_from("<H", buf, off + 6)[0]
            out.append((nm, [v], off))
        elif lead == PACKAGE_OP:
            pl = pkg_length(buf, off + 5)
            if not pl:
                continue
            length, p = pl
            end = min(off + 5 + length, len(buf))
            vals = []
            i = p
            while i + 5 <= end:
                if buf[i] == DWORD_OP:
                    vals.append(struct.unpack_from("<I", buf, i + 1)[0])
                    i += 5
                else:
                    i += 1
            if vals:
                out.append((nm, vals, off))
    return out


def load_set(paths):
    return [TableScan(p) for p in paths]


# ---------------------------------------------------------------------------
# Classification
# ---------------------------------------------------------------------------

def gpu_anchor_scans(tables, gpu_bdfs):
    """T1: the set of scope names that anchor a GPU, GLOBAL over the
    table set (ACPI namespace is one flat tree - PEG0's _ADR may live in
    the DSDT while its PowerResources live in an SSDT). Strong anchor:
    a scope whose _ADR == (dev<<16|fun) of an enumerated GPU (flat-bus
    assumption: GPU bus == root-port device number). Weak fallback
    (PEGx names), used ONLY when no strong anchor exists anywhere -
    otherwise every same-platform port would anchor (TU106 PG01 must
    refuse)."""
    strong = set()
    want = set()
    for seg, bus, dev, fun in gpu_bdfs:
        # Flat-bus convention: a GPU at bb:00.f hangs off the root port at
        # device bb (function 0) of bus 0, so the port _ADR = bb<<16.
        want.add((bus << 16) | 0)
    for t in tables:
        for spath, vals in t.adr_map().items():
            if vals & want:
                strong.add(spath)
    if strong:
        return strong, (), True
    weak = set()
    for t in tables:
        for o in t.linear + t.tail:
            if o.kind in ("Scope", "Device") and re.fullmatch(r"PEG[0-9]", o.name.lstrip("\\^").split(".")[-1]):
                weak.add(o.name.lstrip("\\^").split(".")[-1])
    return (), weak, False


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


def classify(tables, gpu_bdfs):
    """Run rules (a)/(b)/(c) over a table set. Returns (targets, notes)."""
    strong_paths, weak_names, strong = gpu_anchor_scans(tables, gpu_bdfs)
    anchors = (strong_paths, weak_names, strong)
    notes = []
    if not strong_paths and not weak_names:
        notes.append("no GPU anchor found (no _ADR match, no PEGx name) - "
                     "targeting refused (fail-closed)")
    elif not strong:
        notes.append(f"weak name-only anchors {sorted(weak_names)} - "
                     "no scope _ADR matched the given BDF(s)")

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
    for nm in RAILCUT_VOCAB:
        for i, m in by_name.get(nm, []):
            if (m.extra["flags"] & 0x07) != 0:
                notes.append(f"rule-c REFUSE {nm}@{m.op_off:#x}: has arguments")
                continue
            chain = tables[i].chain_for(m.op_off)
            ev = sorted(tables[i].body_refs(m.start, m.end) & EVIDENCE_VOCAB)
            callers = []
            for j, t2 in enumerate(tables):
                for m2 in t2.methods:
                    if nm in t2.body_refs(m2.start, m2.end):
                        callers.append((j, m2))
            anchored_call = any(
                chain_anchored(anchors, tables[j].chain_for(m2.op_off))
                for j, m2 in callers)
            if anchored_call:
                targets.append({
                    "table": i, "method": m, "pr": "", "rule": "c",
                    "chain": chain_path(chain), "evidence": ev,
                    "callers": len(callers), "pick": None,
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

    # Weak-anchor ambiguity gate: without a strong _ADR anchor, multiple
    # same-named sites in DIFFERENT anchored chains cannot be told apart
    # (VMD-remapped ports reuse port names) - refuse them all.
    if not strong:
        wgroups = {}
        for r in live:
            if r["rule"] == "a":
                wgroups.setdefault((r["table"], r["pr"]), []).append(r)
        for key, rs in wgroups.items():
            if len(rs) > 1:
                for r in rs:
                    r["refused_weak_ambiguous"] = True
                notes.append(f"weak-anchor REFUSE {len(rs)}x {rs[0]['method'].name}"
                             f"@PR {rs[0]['pr']}: ambiguous without _ADR anchor")
        live = [r for r in live if not r.get("refused_weak_ambiguous")]

    # pick numbering, generator-compatible: 1-based index of this method
    # among same-named methods with the same containing-PR name, file order.
    for r in live:
        i, t = r["table"], tables[r["table"]]
        idx = 0
        for m2 in t.methods:
            if m2.name != r["method"].name:
                continue
            g = t.container_of(m2.op_off)
            if g is None:
                continue
            tag2, v2 = g
            o2 = v2 if tag2 != "raw" else (None if t.raw_bad[v2] else t.raw_objs[v2])
            if o2 is None or o2.kind != "PowerRes":
                continue
            pr2 = o2.name.lstrip("\\^")
            if r["pr"] and pr2 != r["pr"]:
                continue
            if not r["pr"] and pr2:
                continue
            if m2.op_off < r["method"].op_off:
                idx += 1
        r["pick"] = idx + 1
    return live, notes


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


def cmd_corpus(dirs, gpu_bdfs):
    """Scan each corpus set; compare target body ranges to ground truth."""
    all_ok = True
    for d in dirs:
        key = set_key(d)
        paths = []
        for root, _, files in os.walk(d):
            for f in sorted(files):
                lf = f.lower()
                if lf.endswith(".aml") and (lf.startswith("dsdt") or lf.startswith("ssdt")):
                    paths.append(os.path.join(root, f))
        if not paths:
            print(f"[{key}] no aml files found")
            all_ok = False
            continue
        tables = load_set(paths)
        targets, notes = classify(tables, gpu_bdfs)
        got = {body_range(tables[r["table"]], r) for r in targets}
        exp = SET_EXPECTATIONS.get(key)
        status = "PASS" if exp is not None and got == exp else ("OBSERVE" if exp is None else "FAIL")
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
    return 0 if all_ok else 1


def emit_descriptor(tables, targets, out_path):
    lines = [
        "# generated by acpi_autoscan (three-tier arm, mode patch;",
        "# locator edits - the loader resolves method bodies at boot)",
        "mode patch",
    ]
    by_table = {}
    for r in targets:
        by_table.setdefault(r["table"], []).append(r)
    for i in sorted(by_table):
        t = tables[i]
        lines.append(f"table {t.sig} {t.oem_tid if t.oem_tid else 'UNKNOWN'}")
        lines.append("sha256 " + t.sha)
        for r in by_table[i]:
            parts = ["edit", "method", r["method"].name]
            if r["pr"]:
                parts += ["parent", r["pr"]]
            if r["pick"]:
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
        targets, notes = classify(tables, gpu_bdfs)
        print(f"table {t.sig}/{t.oem_tid} len={t.length} sha256={t.sha}")
        for r in targets:
            s, e = body_range(t, r)
            print(f"  TARGET {r['method'].name}{'@PR ' + r['pr'] if r['pr'] else ''} "
                  f"body {s:#x}..{e:#x} rule-{r['rule']} pick {r['pick']} "
                  f"chain={r['chain']} ev={','.join(r['evidence']) or '-'}")
        for n in notes:
            print(f"  note: {n}")
        if args.emit_descriptor:
            emit_descriptor(tables, targets, args.emit_descriptor)
        return

    if args.corpus:
        sys.exit(cmd_corpus(args.corpus, gpu_bdfs))

    ap.error("nothing to do: --aml, --corpus or --selftest")


if __name__ == "__main__":
    main()
