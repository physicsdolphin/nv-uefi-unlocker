#!/usr/bin/env python3
"""Pinned external-fixture regression run (scheduled / manual CI job).

Downloads ONLY pinned public inputs (verified by SHA-256 before use),
regenerates every firmware-derived artifact locally, and runs the env-gated
tests that the regular hermetic CI cannot run:

  * assets pipeline: extract/generate/fw/gsp-sections against pinned hashes
  * falcgen booter replays (FALCGEN_SEC_DIR): plaintexts regenerated from the
    pinned kernel-module source; TU102_run.bin rebuilt as image[..0x100]+sec
  * sim real-bytes radix test: 610.57.04 .fwimage (SIM_GA10X_61057_FWIMAGE)
  * pe-sbat golden fixtures: released BOOTX64.EFI images (PE_SBAT_GOLDEN_DIR)

Nothing generated here is committed or distributed; the workdir is scratch.
Requires: cargo, python3 stdlib, openssl, tar with zstd support.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import shutil
import subprocess
import sys
import tarfile
import time
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent

# Pinned inputs (mirror assets/src/manifest.rs where present).
SOURCE = {
    "name": "NVIDIA-kernel-module-source-610.43.03.tar.xz",
    "url": "https://download.nvidia.com/XFree86/NVIDIA-kernel-module-source/NVIDIA-kernel-module-source-610.43.03.tar.xz",
    "sha256": "7e118923c7a23edc36114d63273a46e3e04e9af98695a42203e7ac2dfe9fc1dc",
}
UTILS_43 = {
    "name": "nvidia-utils-610.43.03-1-x86_64.pkg.tar.zst",
    "url": "https://archive.archlinux.org/packages/n/nvidia-utils/nvidia-utils-610.43.03-1-x86_64.pkg.tar.zst",
    "sha256": "c3367ff68632ac7daf6ca50ef7cbdd1cb5d09f7fe0b26125b312c73e52a34cf4",
}
# 610.57.04 fixture for SIM_GA10X_61057_FWIMAGE: Arch Linux Archive,
# pinned 2026-12-17; .fwimage span 84,258,816 B per
# docs/evidence/gsp-version-swap-sim/report.md.
UTILS_57 = {
    "name": "nvidia-utils-610.57.04-1-x86_64.pkg.tar.zst",
    "url": "https://archive.archlinux.org/packages/n/nvidia-utils/nvidia-utils-610.57.04-1-x86_64.pkg.tar.zst",
    "sha256": "2ea5a57afc5104edd40dc4f4b1160f067f09ff1dad7e1bc588408087d1f7c0d0",
}
GSP_57_MEMBER = "usr/lib/firmware/nvidia/610.57.04/gsp_ga10x.bin"

FALCGEN_FAMILIES = ["GA102", "AD102", "GA100", "TU102", "TU116"]
BINDATA_ROOT = "NVIDIA-kernel-module-source-610.43.03/src/nvidia/generated"

# pe-sbat golden fixtures from this repo's public GitHub Releases
# (release assets fetched by URL; SHA-256 pinned here).
PE_SBAT_FIXTURES = [
    (
        "v2.1.10.efi",
        "https://github.com/physicsdolphin/nv-uefi-unlocker/releases/download/v2.1.10/BOOTX64.EFI",
        "fd8cc71648e45337c57ebaa652ac14fc92efb8335c283aef67736796b77ce755",
    ),
    (
        "v2.1.11.efi",
        "https://github.com/physicsdolphin/nv-uefi-unlocker/releases/download/v2.1.11/BOOTX64.EFI",
        "70e48db88d20e9027a44b311336385701ca59d50f55fd84585e7fd751d360646",
    ),
    (
        "v2.1.12-rc6.efi",
        "https://github.com/physicsdolphin/nv-uefi-unlocker/releases/download/v2.1.12-rc6/BOOTX64.EFI.2.1.12-rc6",
        "de6c3aa7c33d4015e70c83bb2e28dcd6f6136e968f961d66b1ffaca50994fed0",
    ),
    (
        "v2.2.1.efi",
        "https://github.com/physicsdolphin/nv-uefi-unlocker/releases/download/v2.2.1/BOOTX64.EFI.2.2.1",
        "3aa2b2c36b2bcc51af8053718df68d5c696b4e7dcad472bd661d72e83deba976",
    ),
]


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def ensure_download(spec: dict, inputs: Path, input_dir: Path | None) -> Path:
    dest = inputs / spec["name"]
    if dest.is_file() and sha256_file(dest) == spec["sha256"]:
        print(f"[cache] {dest.name}")
        return dest
    if input_dir:
        cached = input_dir / spec["name"]
        if cached.is_file() and sha256_file(cached) == spec["sha256"]:
            inputs.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(cached, dest)
            print(f"[input] {cached} -> {dest}")
            return dest
    inputs.mkdir(parents=True, exist_ok=True)
    part = dest.with_name(dest.name + ".part")
    print(f"[download] {spec['url']}")
    req = urllib.request.Request(spec["url"], headers={"User-Agent": "nvuu-external-fixtures/1"})
    start = time.monotonic()
    got = 0
    next_report = 64 << 20
    try:
        with urllib.request.urlopen(req, timeout=120) as r, open(part, "wb") as f:
            total = int(r.headers.get("Content-Length", "0"))
            while True:
                chunk = r.read(1 << 20)
                if not chunk:
                    break
                f.write(chunk)
                got += len(chunk)
                if got >= next_report:
                    pct = f" {got * 100 // total}%" if total else ""
                    print(f"  ... {got >> 20} MiB{pct}", flush=True)
                    next_report += 64 << 20
    except Exception:
        part.unlink(missing_ok=True)
        raise
    digest = sha256_file(part)
    if digest != spec["sha256"]:
        part.unlink(missing_ok=True)
        raise SystemExit(
            f"pinned SHA-256 mismatch for {spec['name']}: got {digest}, want {spec['sha256']}"
        )
    part.replace(dest)
    print(f"[ok] {dest.name} ({got} bytes, {time.monotonic() - start:.1f}s) SHA-256 verified")
    return dest


def run(cmd: list[str], env: dict | None = None, cwd: Path | None = None) -> None:
    printable = " ".join(str(c) for c in cmd)
    print(f"\n$ {printable}", flush=True)
    merged = os.environ.copy()
    if env:
        merged.update(env)
    subprocess.run([str(c) for c in cmd], check=True, cwd=cwd, env=merged)


def extract_bindata(source: Path, pt_tool: Path) -> None:
    """Extract the five generated bindata C files produce_plaintexts.py reads."""
    wanted = {
        f"{BINDATA_ROOT}/g_bindata_kgspGetBinArchiveBooterLoadUcode_{fam}.c"
        for fam in FALCGEN_FAMILIES
    }
    got = set()
    with tarfile.open(source, "r:xz") as tf:
        for member in tf:
            if member.name in wanted:
                f = tf.extractfile(member)
                if f is None:
                    raise SystemExit(f"{member.name}: not a regular file in archive")
                dest = pt_tool / "bindata" / member.name
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(f.read())
                got.add(member.name)
                print(f"  extracted {member.name}")
    missing = wanted - got
    if missing:
        raise SystemExit(f"source archive missing generated bindata: {sorted(missing)}")


def extract_zst_member(package: Path, member: str, outdir: Path) -> Path:
    outdir.mkdir(parents=True, exist_ok=True)
    dest = outdir / Path(member).name
    if dest.is_file():
        return dest
    tmp = outdir / "_tar_tmp"
    candidates = [shutil.which("tar")]
    if os.name == "nt":
        candidates.append(r"C:\Windows\System32\tar.exe")
    last_err = None
    for tar in candidates:
        if not tar:
            continue
        for extra in (["--zstd"], []):
            shutil.rmtree(tmp, ignore_errors=True)
            tmp.mkdir(parents=True, exist_ok=True)
            try:
                subprocess.run([tar, *extra, "-xf", str(package), "-C", str(tmp), member], check=True)
            except (OSError, subprocess.CalledProcessError) as exc:
                last_err = exc
                continue
            found = tmp / member
            if found.is_file():
                shutil.move(str(found), str(dest))
                shutil.rmtree(tmp, ignore_errors=True)
                return dest
            last_err = f"{tar}: extraction succeeded but {found} is missing"
    raise SystemExit(f"could not extract {member} from {package}: {last_err}")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--workdir", required=True, help="scratch directory for downloads/outputs")
    ap.add_argument(
        "--assets",
        default=str(REPO / "target" / "release" / "assets"),
        help="built assets binary (default: target/release/assets)",
    )
    ap.add_argument(
        "--input-dir",
        default=None,
        help="optional directory with pre-downloaded pinned inputs",
    )
    args = ap.parse_args()

    workdir = Path(args.workdir).resolve()
    inputs = workdir / "inputs"
    derived = workdir / "derived"
    sec_dir = workdir / "falcgen_sec"
    pe_dir = workdir / "pe-sbat"
    for d in (inputs, derived, sec_dir, pe_dir):
        d.mkdir(parents=True, exist_ok=True)
    input_dir = Path(args.input_dir).resolve() if args.input_dir else None

    assets = Path(args.assets)
    if not assets.is_file():
        alt = assets.with_name(assets.name + ".exe")
        if alt.is_file():
            assets = alt
        else:
            raise SystemExit(f"assets binary not found: {assets} (build with `cargo build --release -p assets`)")

    source = ensure_download(SOURCE, inputs, input_dir)
    utils_43 = ensure_download(UTILS_43, inputs, input_dir)
    utils_57 = ensure_download(UTILS_57, inputs, input_dir)

    print("\n== assets pipeline (pinned hashes) ==")
    for sub in ("extract", "extract-ad102", "extract-tu10x", "extract-tu11x", "extract-scrub"):
        run([assets, sub, source, derived])
    for sub, out in (
        ("generate", "v67-ga102.bin"),
        ("generate-ad102", "v67-ad102.bin"),
        ("generate-tu10x", "v67-tu10x.bin"),
        ("generate-tu11x", "v67-tu11x.bin"),
    ):
        run([assets, sub, derived / out])
    # Both TU10x goldens: default all-gates (above) and the historical
    # ss two-write image via the explicit selector.
    run([assets, "generate-tu10x", "--golden", "ss", derived / "v67-tu10x-ss.bin"])
    gsp43 = derived / "gsp43"
    run([assets, "fw", utils_43, gsp43])
    run([assets, "gsp-sections", gsp43 / "gsp_ga10x.bin", derived / "sections43"])

    gsp57 = extract_zst_member(utils_57, GSP_57_MEMBER, derived / "gsp57")
    if gsp57.stat().st_size != 84_310_168:
        raise SystemExit(f"610.57.04 gsp_ga10x.bin size {gsp57.stat().st_size} != 84310168")
    run([assets, "gsp-sections", gsp57, derived / "sections57"])
    fwimage57 = derived / "sections57" / "fwimage_ga10x.bin"
    if not fwimage57.is_file() or fwimage57.stat().st_size != 84_258_816:
        raise SystemExit(
            f"610.57.04 fwimage_ga10x.bin missing or wrong size: "
            f"{fwimage57.stat().st_size if fwimage57.is_file() else 'missing'}"
        )
    print(f"[ok] 610.57.04 fwimage_ga10x.bin: {fwimage57.stat().st_size} bytes")

    print("\n== regenerate booter plaintexts (pinned source, in-memory keys) ==")
    pt_tool = workdir / "plaintext_tool"
    pt_tool.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(
        REPO / "docs" / "evidence" / "booter-secure-re" / "produce_plaintexts.py",
        pt_tool / "produce_plaintexts.py",
    )
    extract_bindata(source, pt_tool)
    run([sys.executable, str(pt_tool / "produce_plaintexts.py")], cwd=pt_tool)
    for fam in FALCGEN_FAMILIES:
        for suffix in ("_image_dbg.bin", "_sec_plain.bin"):
            src = pt_tool / f"{fam}{suffix}"
            if not src.is_file():
                raise SystemExit(f"produce_plaintexts.py did not emit {src.name}")
            shutil.copyfile(src, sec_dir / src.name)
    img = (sec_dir / "TU102_image_dbg.bin").read_bytes()
    sec = (sec_dir / "TU102_sec_plain.bin").read_bytes()
    if len(img) <= 0x100 or len(sec) == 0:
        raise SystemExit("TU102 plaintext outputs are empty/short")
    (sec_dir / "TU102_run.bin").write_bytes(img[:0x100] + sec)
    print(f"[ok] FALCGEN_SEC_DIR prepared at {sec_dir}")

    print("\n== pe-sbat golden release fixtures ==")
    for name, url, sha in PE_SBAT_FIXTURES:
        ensure_download({"name": name, "url": url, "sha256": sha}, pe_dir, input_dir)

    print("\n== env-gated test runs ==")
    run(
        ["cargo", "test", "--release", "-p", "sim", "--locked", "real_610_57", "--", "--ignored", "--nocapture"],
        env={"SIM_GA10X_61057_FWIMAGE": str(fwimage57)},
        cwd=REPO,
    )
    for target in ("replay", "chain_replay", "recipes6_probe", "sim_lane"):
        run(
            [
                "cargo", "test", "--release",
                "--manifest-path", "tools/falcgen/Cargo.toml", "--locked",
                "--test", target, "--", "--ignored", "--nocapture",
            ],
            env={"FALCGEN_SEC_DIR": str(sec_dir)},
            cwd=REPO,
        )
    run(
        [
            "cargo", "test",
            "--manifest-path", "tools/pe-sbat/Cargo.toml", "--locked",
            "--test", "golden", "--", "--nocapture",
        ],
        env={"PE_SBAT_GOLDEN_DIR": str(pe_dir)},
        cwd=REPO,
    )
    print("\nAll external-fixture regressions passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
