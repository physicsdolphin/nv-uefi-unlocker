#!/usr/bin/env python3
"""collect_compat.py - normalize raw evidence into a compatibility profile.

P2-23 of docs/archive/peer-landscape-2026-11.md (impacifist-style offline
collection, minus the profile generation): point it at a loader.log
and/or ssdiag output and it emits one JSON with the fields the
compatibility matrix triages on - device ID, family, the FEAT/selector/
WPR2 verdicts, XP3G line, and the loader's RESULT/FINAL/HANDOFF verdict
lines verbatim. Since ssdiag 0.7.0 the same logs carry an inventory
block (`ssdiag --inventory`, also printed by every full run and by
diag-unlock.py --inventory), which is parsed here into the platform
object and the per-GPU desc/subsys/BDF/VBIOS/driver fields - so the
old manual --platform one-liner is now only an override.
Nothing here runs the tool or touches hardware; it only
parses text you already have.

Usage:
  python tools/collect_compat.py --log loader.log --log ssdiag.txt \
      --bdf 01:00.0 --platform "B760 + 12700K" --note "first 2709 report" \
      --out profile.json

Scope: the repeatable --log is for the artifacts of ONE boot session
(loader.log plus its same-boot ssdiag output). Merging logs from
different boot sessions is undefined behavior: same-named SAMPLE fields
resolve last-wins inside their bucket in input order (and a SAMPLE
beats a same-named ssdiag KV line regardless of order), so never
combine multiple boots into one profile and then compare its register
values (found in PR #258 review, three rc3/rc4 logs of issue #251).

Field attribution (issue #299): an ssdiag per-card header ("===== GPU
1/2: PCI\\VEN_10DE&DEV_2504&... =====") opens that device's section and
every field line until the next single-device header lands in that
device's bucket - GPU records no longer copy the first section's fields.
Headerless fields (loader.log, pre-section dumps) stay shared across all
GPU records, and a device-attributed value overrides a same-named
shared one. Out of scope by design: sections naming several distinct
NVIDIA ids keep the previous section instead of guessing, and
same-device-id sections share one bucket.

Output schema nvuu-compat-profile/2. With --redact-local, the JSON uses
log-1, log-2, ... in input order instead of source paths and omits DISK,
PART and PDI-tagged rows. In Windows PCI DEV rows, it masks the instance
suffix and keeps the hardware ID. SHA-256 still covers each original input
file. Review the remaining text, including notes and loader verdicts,
before sharing. The original logs are unchanged.
"""

import argparse
import hashlib
import json
import os
import re
import sys
from datetime import datetime, timezone

# 剥离终端捕获日志中的 ANSI SGR 颜色转义序列。
ANSI_SGR_RE = re.compile(r"\x1b\[[0-9;]*m")
# 盘符、卷标、挂载点和分区标识都在 DISK/PART 行。PDI 也可能出现在
# FINGERPRINT 或带前缀的字段名中，例如 FUSE_PDI_0。
STORAGE_ROW_RE = re.compile(r"^\s*(?:DISK|PART):", re.I)
PDI_RE = re.compile(
    r"(?<![a-z0-9])(?:PDI[01]?(?![a-z0-9])|0x0*82034[48](?=\s*[:=/]))", re.I)

# ssdiag 的 pci_lines() 在设备描述缺失时输出 PCI\硬件 ID\实例 ID (厂商:设备)。
# 只隐藏实例部分，保留硬件 ID、末尾的厂商和设备号及原有行序。
PCI_INSTANCE_RE = re.compile(r"^(PCI\\[^\\\s]+\\)\S+", re.I)

# loader.log SAMPLE lines carry 32-bit register reads: "SAMPLE <name> = 0x<value> [bucket]"
SAMPLE_RE = re.compile(r"SAMPLE\s+(.+?)\s*=\s*(0x[0-9a-fA-F]{1,8})\b(?:\s*\[(\w+)\])?")
# ssdiag-style lines: "<NAME> ... 0x<value>", "<NAME>: 0x<value>" or the
# core/debug block's "<NAME> = 0x<value>" (the '=' separator is what real
# ssdiag dumps print - without it in the class the whole block parsed as
# zero fields).
# 兼容 `0x823xxx amp/ada/gb  SS0` 这类以寄存器簇地址前缀开头的 FEAT 行，同时排除纯十六进制转储行。
KV_RE = re.compile(
    r"^\s*("
    r"(?:[A-Za-z][A-Za-z0-9_ /.:-]{2,40}?|"
    r"0x[0-9a-fA-Fx]{3,8}\s+[A-Za-z][A-Za-z0-9_ /.:-]{1,32}?)"
    r")[\s:=]+(0x[0-9a-fA-F]{1,8})\b"
)
# canonical fields worth surfacing (case-insensitive contains-match)
CANONICAL = [
    "PMC_BOOT_0", "FEAT", "SS0", "SS1", "READOUT", "WPR2", "GSP_CPUCTL",
    "SEC2_CPUCTL", "XP3G", "PSTRAPS", "CYA", "CFG", "BAR1_CAP", "LNK",
    "FB_SIZE", "VGA_WORKSPACE", "GFW",
]
VERDICT_RE = re.compile(
    r"(RESULT:|FINAL:|HANDOFF[- ].*:|claim: (EALREADY|EBUSY|.*accept)|"
    r"POST-FLR:|POST-BOOT:|booter returned|unlock landed|selected .* GPU)")
FULL_BDF = r"[0-9a-fA-F]{4}:[0-9a-fA-F]{2}:[0-9a-fA-F]{2}\.[0-7]"
DEVICE_RE = re.compile(rf"\b10de:([0-9a-f]{{4}})\b(?:\s+@\s+({FULL_BDF})\b)?", re.I)
WINDOWS_NVIDIA_PCI_RE = re.compile(r"\bPCI\\VEN_10DE&DEV_([0-9a-f]{4})\b", re.I)

# ---- ssdiag 0.7.0 / diag-unlock inventory block (stable KEY: prefixes) ----
# platform lines: "OS:      Windows 11 24H2 build 26100.2894" etc.
INV_PLATFORM_RES = {
    "os": re.compile(r"^OS:\s+(.+)$"),
    "cpu": re.compile(r"^CPU:\s+(.+)$"),
    "board": re.compile(r"^BOARD:\s+(.+)$"),
    "bios": re.compile(r"^BIOS:\s+(.+)$"),
    "chassis": re.compile(r"^CHASSIS:\s+(.+)$"),
    "ram": re.compile(r"^RAM:\s+(.+)$"),
}
# ssdiag 0.7.1 list rows: many entries per machine, stored as lists
INV_LIST_RE = re.compile(r"^(RAM SLOT|DISK|PART|PCI DEV):\s+(.+)$")
INV_LIST_KEYS = {
    "RAM SLOT": "ram_slots",
    "DISK": "disks",
    "PART": "partitions",
    "PCI DEV": "pci_devices",
}
# per-GPU lines; the GPU index n ties them together within one block
INV_BOUNDARY_RE = re.compile(r"^===== (?:(?:ssdiag|diag-unlock) inventory .*|end inventory) =====$")
INV_IDENTITY_PREFIX_RE = re.compile(r"^GPU (\d+)(?: PCI)?:")
INV_GPU_RE = re.compile(r"^GPU (\d+): (.+)$")
INV_PCI_RE = re.compile(
    r"^GPU (\d+) PCI:\s+10de:([0-9a-fA-F]{4})\b"
    r"(?:\s+SUBSYS ([0-9A-Fa-f]{8})\b)?"
    r"(?:\s+BDF ([0-9A-Fa-f]{2}:[0-9A-Fa-f]{2}\.[0-7])\b)?")
INV_FAMILY_RE = re.compile(
    r"^GPU (\d+) family:\s+(.+?)\s+-\s+(IN-SCOPE|OUT-OF-SCOPE)")
# 同时兼容 Windows ssdiag `(nvapi)` 与 Linux diag-unlock `(nvidia-smi)` 的 VBIOS 行；
# 仅在括号内为点分数字版本号（如 Windows 营销版本号 `(617.14)`）时覆盖 driver 字段，避免被 `(nvidia-smi)` 误覆盖。
INV_VBIOS_RE = re.compile(
    r"^GPU (\d+) VBIOS:\s+(\S+?)(?:\s+\((?:nvapi|nvidia-smi)\))?$"
)
INV_DRIVER_RE = re.compile(
    r"^GPU (\d+) driver:\s+([0-9]+(?:\.[0-9]+)+)(?![0-9A-Za-z._-])"
    r"(?:\s+\(([0-9]+(?:\.[0-9]+)+)\))?"
)
# Loader enumeration lines carry the PCI class code:
#   "PCI 0000:01:00.0 10de:1f07 class 000300"  (000300 = display controller)
# NVIDIA GPUs are multifunction: fn0 = display (class 0300), fn1 = HDA audio
# (class 0403), fn2/3 = USB-C/USB4 (class 0c03/0c80). The class code is the
# authoritative display-function discriminator (function numbers are
# convention, not spec). Lines without a class fall back to DEVICE_RE with
# the non-display known-ID exclusion below.
PCI_ENUM_RE = re.compile(
    rf"PCI\s+({FULL_BDF})"
    r"\s+10de:([0-9a-fA-F]{4})\s+class\s+([0-9a-fA-F]{6})\b")
DISPLAY_CLASSES = {"000300", "000301", "000302"}
# Linux diag-unlock inventory 中的 sysfs 24 位 class（base:sub:progif，例如 0x030000 / 0x040300）
# 以及逐卡寄存器段落头（`<full_bdf>:`）。
LINUX_PCI_DEV_RE = re.compile(
    rf"^PCI DEV:\s+10de:([0-9a-fA-F]{{4}})\s+class\s+0x([0-9a-fA-F]{{6}})\s+BDF\s+({FULL_BDF})\b"
)
LINUX_DISPLAY_SUBCLASSES = {0x0300, 0x0301, 0x0302}
LINUX_SECTION_RE = re.compile(rf"^\s*({FULL_BDF}):\s*$")
# NVIDIA non-display function IDs seen in the field (audio fn / USB-C fn):
# they share the die with a real GPU and must not become GPU rows.
NON_DISPLAY_IDS = {"10f9", "10fa", "1ada", "1adb", "22ba", "22bb", "22be", "22bf",
                   "22e8", "22e9", "22ea", "22eb", "22ec", "22ed"}

FAMILY_RANGES = [
    ((0x2600, 0x28FF), "ad102 (Ada)"),
    ((0x2200, 0x223F), "ga102 (Ampere)"),
    ((0x2400, 0x25FF), "ga10x (Ampere GA103/104/106/107)"),
    ((0x1E02, 0x1F80), "tu10x (Turing)"),
    ((0x1F81, 0x1FFF), "tu11x (Turing TU116/117)"),
    ((0x2182, 0x21D1), "tu11x (Turing TU116/117)"),
]


def family_of(devid: int) -> str:
    for (lo, hi), name in FAMILY_RANGES:
        if lo <= devid <= hi:
            return name
    return "outside the three transaction families"


def conflicts_with_non_display(devid: int, bdf: str, non_display_bdfs: dict) -> bool:
    addresses = non_display_bdfs.get(devid, ())
    if not bdf:
        return bool(addresses)
    if bdf.count(":") == 1:  # Windows inventory omits the PCI domain.
        return any(address.endswith(":" + bdf) for address in addresses)
    return bdf in addresses


def clean_line(line: str, *, redact_local: bool = False) -> str:
    # 剥离终端捕获日志中的 ANSI 颜色转义序列与行尾换行符，保持与纯文本管道输出一致。
    line = ANSI_SGR_RE.sub("", line.rstrip("\r\n"))
    # 三轮扫描都先过滤，避免卷标里的 GPU 或 RESULT: 被当成设备或判定。
    if redact_local and STORAGE_ROW_RE.match(line):
        return ""
    return line


def collect_pci_topology(path: str, display_ids: set, non_display_bdfs: dict,
                         full_bdf_dids: dict, *, redact_local: bool = False) -> None:
    # 预扫描全部日志中的 PCI 枚举、Linux inventory `PCI DEV:` 与带完整 BDF 的提示行，
    # 以保证跨多文件、乱序 `--log` 输入时的非显示功能排除与逐卡 BDF 归属一致。
    with open_log(path) as f:
        for raw_line in f:
            line = clean_line(raw_line, redact_local=redact_local)
            em = PCI_ENUM_RE.search(line)
            if em:
                bdf = em.group(1).lower()
                did = int(em.group(2), 16)
                if em.group(3).lower() in DISPLAY_CLASSES:
                    display_ids.add(did)
                    full_bdf_dids.setdefault(bdf, set()).add(did)
                else:
                    non_display_bdfs.setdefault(did, set()).add(bdf)
                continue
            lm = LINUX_PCI_DEV_RE.match(line)
            if lm:
                did = int(lm.group(1), 16)
                cls24 = int(lm.group(2), 16)
                bdf = lm.group(3).lower()
                if (cls24 >> 8) in LINUX_DISPLAY_SUBCLASSES:
                    display_ids.add(did)
                    full_bdf_dids.setdefault(bdf, set()).add(did)
                else:
                    non_display_bdfs.setdefault(did, set()).add(bdf)
                continue
            if re.search(r"GPU |selected |target |FOUND", line, re.I):
                for m in DEVICE_RE.finditer(line):
                    bdf = (m.group(2) or "").lower()
                    if not bdf:
                        continue
                    did = int(m.group(1), 16)
                    if f"{did:04x}" in NON_DISPLAY_IDS:
                        continue
                    full_bdf_dids.setdefault(bdf, set()).add(did)


def resolve_linux_section_did(bdf: str, full_bdf_dids: dict,
                              short_bdf_dids: dict,
                              non_display_bdfs: dict) -> int | None:
    # 优先使用完整域 BDF 精确映射；缺失时再回退到 inventory 的短 BDF（仅在无歧义时生效），
    # 命中非显示功能、未知或歧义 BDF 时一律 fail-closed 返回 None，避免串写上一张卡的字段桶。
    bdf = bdf.lower()
    if any(bdf in addrs for addrs in non_display_bdfs.values()):
        return None
    full_cands = {
        d for d in full_bdf_dids.get(bdf, ())
        if not conflicts_with_non_display(d, bdf, non_display_bdfs)
    }
    if len(full_cands) == 1:
        return next(iter(full_cands))
    if len(full_cands) > 1:
        return None
    short = bdf.split(":", 1)[1]
    short_cands = {
        d for d in short_bdf_dids.get(short, ())
        if not conflicts_with_non_display(d, bdf, non_display_bdfs)
    }
    if len(short_cands) == 1:
        return next(iter(short_cands))
    return None


def collect_inventory(path: str, platform: dict, gpus: dict,
                      non_display_bdfs: dict,
                      short_bdf_dids: dict | None = None, *,
                      redact_local: bool = False) -> None:
    """Parse the ssdiag 0.7.0 / diag-unlock inventory block out of one log.

    `gpus` maps device-id -> {desc, subsys, bdf, family, verdict, vbios,
    driver}; a second file carrying another block only fills keys still
    missing (setdefault everywhere)."""
    with open_log(path) as f:
        idx = {}  # GPU index n -> device id (from the PCI line)
        # 每个清单内，名称只绑定到该序号的首条 PCI 行。None 表示已用或有歧义。
        descs = {}
        for raw_line in f:
            line = clean_line(raw_line, redact_local=redact_local)
            # GPU PCI 行只取结构化的 PCI 字段，保留序号到设备的映射。
            if redact_local and PDI_RE.search(line) and not INV_PCI_RE.match(line):
                continue
            for key, rex in INV_PLATFORM_RES.items():
                m = rex.match(line)
                if m and key not in platform:
                    platform[key] = m.group(1).strip()
            lm = INV_LIST_RE.match(line)
            if lm:
                kind, value = lm.group(1), lm.group(2).strip()
                if redact_local and kind == "PCI DEV":
                    value = PCI_INSTANCE_RE.sub(r"\1[redacted]", value)
                platform.setdefault(INV_LIST_KEYS[kind], []).append(value)
                continue
            if INV_BOUNDARY_RE.match(line):
                descs.clear()
                continue
            m = INV_GPU_RE.match(line)
            if m:
                n, desc = int(m.group(1)), m.group(2).strip()
                if descs.setdefault(n, desc) != desc:
                    descs[n] = None
                continue
            m = INV_PCI_RE.match(line)
            if m:
                n, devid = int(m.group(1)), m.group(2).lower()
                desc = descs.get(n)
                descs[n] = None
                bdf_short = (m.group(4) or "").lower()
                if conflicts_with_non_display(int(devid, 16), bdf_short,
                                              non_display_bdfs):
                    idx[n] = None
                    continue
                idx[n] = devid
                if bdf_short and short_bdf_dids is not None:
                    short_bdf_dids.setdefault(bdf_short, set()).add(int(devid, 16))
                g = gpus.setdefault(devid, {})
                if desc:
                    g.setdefault("desc", desc)
                for k, v in (("subsys", m.group(3)), ("bdf", m.group(4))):
                    if v and not g.get(k):
                        g[k] = v.lower() if k == "bdf" else v.upper()
                continue
            # 名称或 PCI 行残缺时也丢弃对应序号的待用名称。
            if m := INV_IDENTITY_PREFIX_RE.match(line):
                descs[int(m.group(1))] = None
                continue
            m = INV_FAMILY_RE.match(line)
            if m:
                devid = idx.get(int(m.group(1)))
                if devid:
                    g = gpus.setdefault(devid, {})
                    g.setdefault("family", m.group(2).strip())
                    g.setdefault("verdict", m.group(3))
                continue
            m = INV_VBIOS_RE.match(line)
            if m and m.group(2).lower() != "unknown":
                devid = idx.get(int(m.group(1)))
                if devid:
                    gpus.setdefault(devid, {}).setdefault("vbios", m.group(2))
                continue
            m = INV_DRIVER_RE.match(line)
            if m:
                devid = idx.get(int(m.group(1)))
                if devid:
                    gpus.setdefault(devid, {}).setdefault(
                        "driver", m.group(3) or m.group(2))
                continue


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def open_log(path: str):
    """UTF-16-aware open: PowerShell 5.1 '>' redirects land here as
    UTF-16LE with a BOM, and every regex below would silently match
    nothing against NUL-interleaved text. UTF-8 logs saved with a BOM
    (Notepad, PowerShell 7 utf8BOM) need utf-8-sig so the BOM does not
    break the anchored first-line inventory regexes."""
    with open(path, "rb") as f:
        head = f.read(2)
    enc = "utf-16" if head in (b"\xff\xfe", b"\xfe\xff") else "utf-8-sig"
    return open(path, "r", encoding=enc, errors="replace")


def collect(path: str, fields_by_device: dict, verdicts: list,
            hints: set, display_ids: set, non_display_bdfs: dict,
            full_bdf_dids: dict | None = None,
            short_bdf_dids: dict | None = None, *,
            redact_local: bool = False) -> None:
    # fields_by_device maps device id (int) -> field bucket; the None key is
    # the shared bucket for headerless logs (loader.log, pre-section dumps).
    current_did = None  # section context: per-file, reset between --log inputs
    with open_log(path) as f:
        for raw_line in f:
            line = clean_line(raw_line, redact_local=redact_local)
            em = PCI_ENUM_RE.search(line)
            if em:
                # authoritative: enumeration line with class code
                did = int(em.group(2), 16)
                if em.group(3).lower() in DISPLAY_CLASSES:
                    display_ids.add(did)
                else:
                    non_display_bdfs.setdefault(did, set()).add(em.group(1).lower())
                continue  # non-display functions (audio/USB-C) never become GPUs
            lm = LINUX_PCI_DEV_RE.match(line)
            if lm:
                # 与 PCI_ENUM_RE 同步：Linux inventory 的 `PCI DEV:` 行已在拓扑预扫描处理，
                # 不应继续落入 DEVICE_RE / KV_RE。
                did = int(lm.group(1), 16)
                cls24 = int(lm.group(2), 16)
                bdf = lm.group(3).lower()
                if (cls24 >> 8) in LINUX_DISPLAY_SUBCLASSES:
                    display_ids.add(did)
                else:
                    non_display_bdfs.setdefault(did, set()).add(bdf)
                continue
            sh = LINUX_SECTION_RE.match(line)
            if sh:
                # Linux diag-unlock.py 逐卡输出以 `<full_bdf>:` 开段；解析失败时重置为 None，
                # 防止后续未知/非显示设备字段误归属到上一张卡。
                current_did = resolve_linux_section_did(
                    sh.group(1),
                    full_bdf_dids or {},
                    short_bdf_dids or {},
                    non_display_bdfs,
                )
                continue
            # devid fallback for logs without enum-class lines: only trust
            # lines that explicitly reference a GPU (SAMPLE target / selection
            # / per-card headers) - bare 10de: mentions (assets, URLs) never
            # create GPU rows, and known non-display IDs are excluded. The
            # keyword gate guards ONLY this block: gating the whole loop (the
            # pre-0.7 shape) silently dropped every SAMPLE/KV value line of
            # real loader.log/ssdiag dumps - fields parsed as 0.
            if re.search(r"GPU |selected |target |FOUND", line, re.I):
                for m in DEVICE_RE.finditer(line):
                    did = int(m.group(1), 16)
                    if f"{did:04x}" in NON_DISPLAY_IDS:
                        continue  # known audio/USB-C function IDs
                    hints.add((did, (m.group(2) or "").lower()))
                # ssdiag per-card headers carry "PCI\VEN_10DE&DEV_1F07" - the
                # colon form does not appear there, so without this branch a
                # pure-ssdiag log contributed no device id at all. A header
                # names exactly one NVIDIA device: it opens that device's
                # section for field attribution (issue #299). A line naming
                # several distinct ids keeps the previous section (no guess).
                win_dids = []
                for m in WINDOWS_NVIDIA_PCI_RE.finditer(line):
                    did = int(m.group(1), 16)
                    if f"{did:04x}" in NON_DISPLAY_IDS:
                        continue
                    win_dids.append(did)
                    hints.add((did, ""))
                if len(set(win_dids)) == 1:
                    current_did = win_dids[0]
            # 先更新逐卡分段，再过滤 PDI，避免下一张卡的字段串入上一张卡。
            if redact_local and PDI_RE.search(line):
                continue
            sm = SAMPLE_RE.search(line)
            if sm:
                name, val = sm.group(1).strip(), int(sm.group(2), 16)
                bucket = sm.group(3) or ""
                for key in CANONICAL:
                    if key.lower() in name.lower():
                        fields_by_device.setdefault(current_did, {})[name] = \
                            {"value": val, "bucket": bucket}
                        break
                continue
            vm = VERDICT_RE.search(line)
            if vm:
                verdicts.append(line.strip()[:300])
                continue
            km = KV_RE.match(line)
            if km:
                name, value = km.group(1).strip(), km.group(2)
                tail = line[km.end():].lstrip()
                if tail.startswith("=") and line[km.end(1):km.start(2)].isspace():
                    # NAME offset= value：等号右侧缺失或畸形时，地址不能充当读数。
                    rhs = re.match(r"=\s*(0x[0-9a-fA-F]{1,8})\b", tail)
                    if not rhs:
                        continue
                    value = rhs.group(1)
                val = int(value, 16)
                for key in CANONICAL:
                    if key.lower() in name.lower():
                        fields_by_device.setdefault(current_did, {})\
                            .setdefault(name, {"value": val, "bucket": ""})
                        break


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--log", action="append", required=True,
                    help="loader.log and/or ssdiag output (repeatable)")
    ap.add_argument("--bdf", default="", help="PCI address of the target card")
    ap.add_argument("--platform", default="",
                    help="manual platform note; the ssdiag/diag-unlock "
                         "inventory block (when present) fills the "
                         "structured platform object instead")
    ap.add_argument("--note", default="", help="free-form context")
    ap.add_argument("--redact-local", action="store_true",
                    help="omit DISK, PART and PDI-tagged rows, mask Windows PCI DEV "
                         "instance suffixes and replace source paths with log-N labels "
                         "in JSON. Review other text before sharing")
    ap.add_argument("--out", default="compat-profile.json")
    args = ap.parse_args()
    if os.path.exists(args.out) and any(os.path.samefile(args.out, path) for path in args.log):
        ap.error("--out must be a separate file from every --log input")

    fields_by_device: dict = {}
    verdicts: list = []
    hints: set = set()
    display_ids: set = set()
    non_display_bdfs: dict = {}
    full_bdf_dids: dict = {}
    short_bdf_dids: dict = {}
    inv_platform: dict = {}
    inv_gpus: dict = {}
    sources = []
    # 三阶段顺序扫描，确保任意 `--log` 参数顺序下都能先收集完整 PCI 拓扑与 inventory 映射，
    # 再完成 Linux `<full_bdf>:` 与 Windows 逐卡字段归属。
    for path in args.log:
        collect_pci_topology(path, display_ids, non_display_bdfs, full_bdf_dids,
                             redact_local=args.redact_local)
    for i, path in enumerate(args.log, 1):
        collect_inventory(path, inv_platform, inv_gpus, non_display_bdfs,
                          short_bdf_dids=short_bdf_dids, redact_local=args.redact_local)
        label = f"log-{i}" if args.redact_local else path
        sources.append({"file": label, "sha256": sha256_file(path)})
    for path in args.log:
        collect(path, fields_by_device, verdicts, hints, display_ids,
                non_display_bdfs, full_bdf_dids=full_bdf_dids,
                short_bdf_dids=short_bdf_dids, redact_local=args.redact_local)
    devids = display_ids | {int(d, 16) for d in inv_gpus}
    devids.update(did for did, bdf in hints
                  if not conflicts_with_non_display(did, bdf, non_display_bdfs))

    shared_fields = fields_by_device.get(None, {})
    gpus = []
    for d in sorted(devids):
        did = f"{d:04x}"
        inv = inv_gpus.get(did, {})
        gpus.append({
            "device_id": f"10de:{did}",
            "family": inv.get("family", family_of(d)),
            "family_verdict": inv.get("verdict", ""),
            "desc": inv.get("desc", ""),
            "subsys": inv.get("subsys", ""),
            "vbios": inv.get("vbios", ""),
            "driver": inv.get("driver", ""),
            "bdf": inv.get("bdf") or (args.bdf if len(devids) == 1 else ""),
            # device-attributed fields win over same-named shared ones (#299)
            "fields": {**shared_fields, **fields_by_device.get(d, {})},
        })
    if not gpus:
        merged: dict = {}
        for bucket in fields_by_device.values():
            merged.update(bucket)
        gpus = [{"device_id": "unknown", "family": "", "family_verdict": "",
                 "desc": "", "subsys": "", "vbios": "", "driver": "",
                 "bdf": args.bdf, "fields": merged}]

    profile = {
        "schema": "nvuu-compat-profile/2",
        "created_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "sources": sources,
        "platform": inv_platform,
        "platform_note": args.platform,
        "gpus": gpus,
        "loader_verdicts": verdicts[:40],
        "note": args.note,
    }
    with open(args.out, "w", encoding="utf-8") as f:
        json.dump(profile, f, ensure_ascii=False, indent=2)
    field_total = len({name for bucket in fields_by_device.values() for name in bucket})
    print(f"profile: {args.out}  gpus={len(gpus)} fields={field_total} "
          f"verdicts={len(verdicts)} platform_keys={len(inv_platform)}")
    for g in gpus:
        print(f"  {g['device_id']}  {g['family']}"
              + (f"  {g['vbios']}" if g["vbios"] else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main())
