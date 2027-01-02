#!/usr/bin/env python3
"""gen_wiki_gpu_lookup.py - render the Wiki GPU lookup page from the matrix.

The compatibility matrix in docs/compatibility.md is the single source of
truth. This script extracts only its device-matrix table (family, model /
device ID, and the anchor of the detailed entry) and emits a compact Wiki
page. Evidence text is intentionally not copied: the Wiki page links back to
the matrix anchor instead.

Usage:
  python tools/gen_wiki_gpu_lookup.py --verified v2.3.0-rc8 \
      --date 2027-01-02 --out /path/to/GPU-Lookup.md
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

REPO_URL = "https://github.com/physicsdolphin/nv-uefi-unlocker"
MATRIX_URL = f"{REPO_URL}/blob/main/docs/compatibility.md"


def parse_device_rows(text: str) -> list[tuple[str, str, str]]:
    start = re.search(r"^## 设备矩阵\s*$", text, re.MULTILINE)
    if not start:
        raise ValueError("compatibility matrix: missing '## 设备矩阵' section")
    rest = text[start.end():]
    end = re.search(r'^<a id="reports"></a>', rest, re.MULTILINE)
    if end:
        rest = rest[:end.start()]
    rows: list[tuple[str, str, str]] = []
    for line in rest.splitlines():
        if not line.startswith("|"):
            continue
        cells = [cell.strip() for cell in line.strip()[1:-1].split("|")]
        if len(cells) != 3:
            raise ValueError(f"unexpected device-matrix row: {line[:120]}")
        family, models, evidence = cells
        if family in ("家族", "---") or set(family) <= {"-", ":"}:
            continue
        family = family.replace("**", "").strip()
        models = models.replace("**", "").strip()
        anchor = "#devices"
        match = re.search(r"#device-\d+", evidence)
        if match:
            anchor = match.group(0)
        rows.append((family, models, anchor))
    if not rows:
        raise ValueError("compatibility matrix: device table is empty")
    return rows


def render(
    rows: list[tuple[str, str, str]], verified: str, date: str, lang: str = "zh"
) -> str:
    if lang == "en":
        lines = [
            "# GPU lookup by model / device ID",
            "",
            "> Generated from the device matrix in [`docs/compatibility.md`]("
            + MATRIX_URL
            + "). Use this page to locate a model or 4-digit device ID; evidence levels, exceptions, and platform limits live in the full matrix. Last verified: "
            + f"{verified} ({date}).",
            "",
            "Do not know the device ID? Run the read-only inventory first; see "
            "[FAQ: ssdiag]("
            + REPO_URL
            + "/blob/main/docs/faq.md#ssdiag)."
            " Unlisted IDs in the same family inherit the family evidence level but still require per-card readback; see "
            "[routing and evidence levels]("
            + MATRIX_URL
            + "#routing). Families listed here enter a supported path (see the detail link for evidence); "
            "`Turing and older` and `Blackwell (50 series) / GA100` are explicitly unsupported.",
            "",
            "| Family | Model / device ID | Matrix detail |",
            "| --- | --- | --- |",
        ]
        for family, models, anchor in rows:
            family = family.replace("|", "\\|")
            models = models.replace("|", "\\|")
            lines.append(f"| {family} | {models} | [Details]({MATRIX_URL}{anchor}) |")
        lines.extend(
            [
                "",
                "Do not edit this page by hand; after changing `docs/compatibility.md`, rerun "
                "`tools/gen_wiki_gpu_lookup.py --lang en`.",
                "",
            ]
        )
        return "\n".join(lines)

    lines = [
        "# 按型号 / 设备 ID 查显卡",
        "",
        "> 本页由 [`docs/compatibility.md`](" + MATRIX_URL + ") 的“设备矩阵”自动生成，"
        "只用于按型号或 4 位 device ID 定位；证据等级、例外和平台限制以完整矩阵为准。"
        f"最后核对：{verified}（{date}）。",
        "",
        "不确定 device ID？先跑一次只读 inventory，见 "
        "[FAQ：ssdiag](" + REPO_URL + "/blob/main/docs/faq.md#ssdiag)。"
        "同族未单列的 ID 继承家族证据等级，但仍需逐卡读回验证；"
        "路由规则见 [路由与证据等级](" + MATRIX_URL + "#routing)。"
        "表中的家族进入支持路径（逐卡证据等级见详情）；"
        "`Turing 之前` 与 `Blackwell (50 系) / GA100` 明确不支持。",
        "",
        "| 家族 | 型号 / device ID | 矩阵详情 |",
        "| --- | --- | --- |",
    ]
    for family, models, anchor in rows:
        family = family.replace("|", "\\|")
        models = models.replace("|", "\\|")
        lines.append(f"| {family} | {models} | [详情]({MATRIX_URL}{anchor}) |")
    lines.extend(
        [
            "",
            "本页不要手工编辑；修改 `docs/compatibility.md` 后重新运行 "
            "`tools/gen_wiki_gpu_lookup.py`。",
            "",
        ]
    )
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--source",
        type=Path,
        default=Path(__file__).resolve().parent.parent / "docs" / "compatibility.md",
        help="compatibility matrix path",
    )
    parser.add_argument("--verified", default="v2.3.0-rc8", help="document version")
    parser.add_argument("--date", default="2027-01-02", help="last verified date")
    parser.add_argument(
        "--lang", choices=("zh", "en"), default="zh", help="page language"
    )
    parser.add_argument("--out", type=Path, help="output file (default: stdout)")
    args = parser.parse_args()
    rows = parse_device_rows(args.source.read_text(encoding="utf-8"))
    page = render(rows, args.verified, args.date, args.lang)
    if args.out:
        args.out.write_text(page, encoding="utf-8", newline="")
    else:
        sys.stdout.write(page)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
