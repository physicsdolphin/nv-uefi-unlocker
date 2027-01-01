#!/usr/bin/env python3
"""check_docs_links.py - validate local links and anchors in repository docs.

Checks Markdown links, HTML href/src attributes, reference definitions, and
GitHub-style heading anchors tracked in the repository (README*, AGENTS*,
docs/**). External URLs are not fetched. Only files that are part of the
checkout are relevant; generated or ignored directories are not walked.

Usage:
  python tools/check_docs_links.py

Exit code 0 means no broken local links/anchors were found; 1 reports them.
"""

from __future__ import annotations

import argparse
import re
import sys
import unicodedata
from collections import defaultdict
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT_MARKDOWN_GLOBS = (
    "README*.md",
    "AGENTS*.md",
    "CONTRIBUTING*.md",
    "SECURITY*.md",
    "CODE_OF_CONDUCT*.md",
)
SKIP_DIRS = {".git", ".github/ISSUE_TEMPLATE"}
SCHEME_RE = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")


def _strip_ignored_lines(text: str) -> list[str]:
    """Return lines with fenced code and HTML comments blanked out."""
    lines: list[str] = []
    fence: str | None = None
    in_comment = False
    for raw in text.splitlines():
        line = raw
        if in_comment:
            end = line.find("-->")
            if end < 0:
                lines.append("")
                continue
            line = line[end + 3:]
            in_comment = False
        line = re.sub(r"<!--.*?-->", "", line)
        start = line.find("<!--")
        if start >= 0:
            line = line[:start]
            in_comment = True
        stripped = line.lstrip()
        marker = stripped[:3]
        if fence is None:
            if marker in ("```", "~~~"):
                fence = marker
                lines.append("")
                continue
        else:
            if marker == fence:
                fence = None
            lines.append("")
            continue
        lines.append(line)
    return lines


def _strip_inline_code(line: str) -> str:
    return re.sub(r"`[^`\n]*`", "", line)


def _github_slug(text: str) -> str:
    """Approximate GitHub's heading ID algorithm."""
    text = re.sub(r"!\[([^\]]*)\]\([^)]*\)", r"\1", text)
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text)
    text = re.sub(r"<[^>]+>", "", text)
    text = text.replace("`", "")
    text = text.strip().lower()
    out: list[str] = []
    for ch in text:
        cat = unicodedata.category(ch)
        if ch in ("-", "_") or ch.isspace() or cat[0] in ("L", "N"):
            out.append(ch)
    slug = "".join(out)
    slug = re.sub(r"\s", "-", slug)
    return slug


def _strip_md_line(line: str) -> str:
    """Remove trailing ATX closing hashes and markdown emphasis."""
    line = re.sub(r"\s+#+\s*$", "", line.strip())
    line = re.sub(r"[*_~]+", "", line)
    return line.strip()


def extract_anchors(lines: list[str]) -> set[str]:
    anchors: set[str] = set()
    seen: dict[str, int] = defaultdict(int)
    for line in lines:
        for match in re.finditer(
            r"""<a\s+[^>]*?(?:id|name)\s*=\s*["']([^"']+)["']""",
            line,
            re.IGNORECASE,
        ):
            anchors.add(match.group(1))
        heading = re.match(r"^\s*(#{1,6})\s+(.+?)\s*$", line)
        if heading:
            slug = _github_slug(_strip_md_line(heading.group(2)))
            if slug:
                n = seen[slug]
                anchors.add(slug if n == 0 else f"{slug}-{n}")
                seen[slug] = n + 1
    return anchors


def _parse_markdown_targets(line: str) -> list[str]:
    """Extract destinations from inline Markdown links/images."""
    targets: list[str] = []
    for match in re.finditer(r"\]\(\s*(<[^>]+>|[^)\s]+)", line):
        target = match.group(1)
        if target.startswith("<") and target.endswith(">"):
            target = target[1:-1]
        targets.append(target)
    # Footnotes (`[^id]: ...`) are not reference-style link definitions.
    ref = re.match(r"^\s*\[(?!\^)[^\]]+\]:\s*(<[^>]+>|\S+)", line)
    if ref:
        target = ref.group(1)
        if target.startswith("<") and target.endswith(">"):
            target = target[1:-1]
        targets.append(target)
    return targets


def _parse_html_targets(line: str) -> list[str]:
    targets: list[str] = []
    for match in re.finditer(
        r"""\b(?:href|src)\s*=\s*(["'])(.*?)\1""",
        line,
        re.IGNORECASE,
    ):
        targets.append(match.group(2))
    return targets


def _local_target(root: Path, source: Path, target: str) -> tuple[Path | None, str, str]:
    """Return (target_path, fragment, normalized_path) for a local link."""
    if not target or target.startswith("//") or SCHEME_RE.match(target):
        return None, "", ""
    parts = urlsplit(target)
    if parts.scheme or parts.netloc:
        return None, "", ""
    raw_path = unquote(parts.path)
    if not raw_path:
        return source, parts.fragment, ""
    path = Path(raw_path)
    if path.is_absolute():
        target_path = root / raw_path.lstrip("/\\")
    else:
        target_path = (source.parent / raw_path).resolve()
    try:
        target_path.relative_to(root.resolve())
    except ValueError:
        return None, "", ""
    return target_path, parts.fragment, raw_path


def check_file(root: Path, path: Path, anchor_cache: dict[Path, set[str]]) -> list[str]:
    errors: list[str] = []
    try:
        text = path.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        errors.append(f"{path.relative_to(root)}: not valid UTF-8")
        return errors
    lines = _strip_ignored_lines(text)
    rel = path.relative_to(root).as_posix()

    source_anchors: set[str] | None = None
    for lineno, line in enumerate(lines, 1):
        clean = _strip_inline_code(line)
        for target in _parse_markdown_targets(clean) + _parse_html_targets(clean):
            target = target.strip()
            if not target:
                continue
            target_path, fragment, _ = _local_target(root, path, target)
            if target_path is None:
                continue
            if not target_path.exists():
                errors.append(f"{rel}:{lineno}: missing target {target}")
                continue
            if not fragment:
                continue
            if target_path.suffix.lower() not in (".md", ".markdown"):
                continue
            if target_path == path:
                anchors = source_anchors
                if anchors is None:
                    anchors = extract_anchors(lines)
                    source_anchors = anchors
            else:
                anchors = anchor_cache.get(target_path)
                if anchors is None:
                    try:
                        other_lines = _strip_ignored_lines(
                            target_path.read_text(encoding="utf-8")
                        )
                    except (OSError, UnicodeDecodeError):
                        errors.append(f"{rel}:{lineno}: unreadable target {target}")
                        continue
                    anchors = extract_anchors(other_lines)
                    anchor_cache[target_path] = anchors
            if unquote(fragment) not in anchors and fragment not in anchors:
                errors.append(f"{rel}:{lineno}: missing anchor {target}")
    return errors


def baseline_key(error: str) -> str:
    """Drop the line number so baseline entries survive unrelated edits."""
    rel, _, rest = error.partition(":")
    _, _, reason = rest.partition(": ")
    return f"{rel}: {reason}"


def load_baseline(path: Path) -> set[str]:
    if not path.exists():
        return set()
    entries: set[str] = set()
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            entries.add(line)
    return entries


def collect_files(root: Path) -> list[Path]:
    files: set[Path] = set()
    for pattern in ROOT_MARKDOWN_GLOBS:
        for path in root.glob(pattern):
            if path.is_file():
                files.add(path.resolve())
    docs = root / "docs"
    if docs.exists():
        for path in docs.rglob("*.md"):
            rel = path.relative_to(root).as_posix()
            if any(rel.startswith(skip) for skip in SKIP_DIRS):
                continue
            if path.is_file():
                files.add(path.resolve())
    return sorted(files)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root",
        type=Path,
        default=Path(__file__).resolve().parent.parent,
        help="repository root (default: parent of tools/)",
    )
    parser.add_argument(
        "--no-baseline",
        action="store_true",
        help="report known pre-existing failures too",
    )
    args = parser.parse_args()
    root = args.root.resolve()
    files = collect_files(root)
    anchor_cache: dict[Path, set[str]] = {}
    errors: list[str] = []
    for path in files:
        errors.extend(check_file(root, path, anchor_cache))
    baseline_path = root / "tools" / "docs-link-baseline.txt"
    baseline = set() if args.no_baseline else load_baseline(baseline_path)
    new_errors: list[str] = []
    known_count = 0
    for error in errors:
        if baseline_key(error) in baseline:
            known_count += 1
        else:
            new_errors.append(error)
    for error in new_errors:
        print(error)
    if new_errors:
        print(
            f"checked {len(files)} markdown files, "
            f"{len(new_errors)} new broken local link(s)/anchor(s), "
            f"{known_count} known pre-existing",
            file=sys.stderr,
        )
    else:
        print(
            f"checked {len(files)} markdown files, "
            f"0 new broken local links/anchors, "
            f"{known_count} known pre-existing"
        )
    return 1 if new_errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
