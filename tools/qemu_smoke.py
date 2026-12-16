#!/usr/bin/env python3
"""QEMU/OVMF boot smoke for the default read-only loader.

Boots the built loader as EFI/BOOT/BOOTX64.EFI on a vvfat USB stick under
OVMF (q35, no NVIDIA device) and asserts the graceful negative-control path
in the serial log:

  * read-only banner
  * PHASE: ENUMERATE
  * SAMPLE: no NVIDIA GPU ... skipped (negative control path)
  * FINAL: read-only run complete

The stick carries \\i_know_what_i_am_doing.txt = "0" so the confirm phase
does not burn 30s on the timeout path; the build is read-only (no GPU-write
paths compiled), so this cannot write to any GPU or host disk.

Requires qemu-system-x86_64 and an OVMF firmware image. CI installs
qemu-system-x86 + ovmf on Ubuntu; a local Windows run can use the QEMU
installer's edk2-x86_64-code.fd (auto-detected) or pass --ovmf/--qemu.
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent

MARKERS = [
    (b"read-only build: enumerate + sample + chain-load", "read-only banner"),
    (b"PHASE: ENUMERATE", "enumerate phase"),
    (b"SAMPLE: no NVIDIA GPU selected or present, skipped", "no-GPU negative control"),
    (b"FINAL: read-only run complete; nothing was written to the GPU", "final line"),
]


def find_qemu(explicit: str | None) -> Path | None:
    if explicit:
        return Path(explicit)
    env = os.environ.get("QEMU")
    if env:
        return Path(env)
    found = shutil.which("qemu-system-x86_64") or shutil.which("qemu-system-x86_64.exe")
    if found:
        return Path(found)
    for candidate in (
        r"C:\Program Files\qemu\qemu-system-x86_64.exe",
        r"C:\Program Files\QEMU\qemu-system-x86_64.exe",
    ):
        p = Path(candidate)
        if p.is_file():
            return p
    return None


def find_ovmf(explicit: str | None) -> Path | None:
    if explicit:
        return Path(explicit)
    env = os.environ.get("OVMF")
    if env:
        return Path(env)
    candidates = [
        REPO / "sim" / "qemu" / "edk2-x86_64-code.fd",
        Path(r"C:\Program Files\qemu\share\edk2-x86_64-code.fd"),
        Path(r"C:\Program Files\QEMU\share\edk2-x86_64-code.fd"),
        Path("/usr/share/OVMF/OVMF_CODE_4M.fd"),
        Path("/usr/share/OVMF/OVMF_CODE.fd"),
        Path("/usr/share/OVMF/OVMF.fd"),
        Path("/usr/share/ovmf/OVMF.fd"),
        Path("/usr/share/edk2/x64/OVMF_CODE.4m.fd"),
        Path("/usr/share/edk2/x64/OVMF_CODE.fd"),
        Path("/usr/share/edk2-ovmf/x64/OVMF_CODE.fd"),
        Path("/usr/share/qemu/edk2-x86_64-code.fd"),
    ]
    for p in candidates:
        if p.is_file():
            return p
    return None


def find_ovmf_vars(code: Path, explicit: str | None) -> Path | None:
    """Companion variable store for split CODE/VARS firmware images."""
    if explicit:
        return Path(explicit)
    env = os.environ.get("OVMF_VARS")
    if env:
        return Path(env)
    if "_CODE" in code.name:
        companion = code.with_name(code.name.replace("_CODE", "_VARS"))
        if companion.is_file():
            return companion
    if code.name.lower() == "edk2-x86_64-code.fd":
        companion = code.with_name("edk2-x86_64-vars.fd")
        if companion.is_file():
            return companion
    return None


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument(
        "--loader",
        default="target/x86_64-unknown-uefi/release/loader.efi",
        help="built loader EFI image (default: the cargo efi output)",
    )
    ap.add_argument("--qemu", default=None, help="qemu-system-x86_64 path (default: auto-detect)")
    ap.add_argument("--ovmf", default=None, help="OVMF firmware image path (default: auto-detect)")
    ap.add_argument(
        "--ovmf-vars",
        default=None,
        help="OVMF variable store for split CODE/VARS builds (default: companion if present)",
    )
    ap.add_argument("--timeout", type=float, default=90.0, help="seconds before killing QEMU")
    ap.add_argument("--workdir", default=None, help="working directory (default: a fresh temp dir)")
    ap.add_argument("--keep", action="store_true", help="keep the generated usbroot and serial log")
    args = ap.parse_args()

    loader = Path(args.loader)
    if not loader.is_file():
        print(f"error: loader image not found: {loader}", file=sys.stderr)
        return 2
    qemu = find_qemu(args.qemu)
    if not qemu or not qemu.is_file():
        print(
            "error: qemu-system-x86_64 not found (pass --qemu or set QEMU)",
            file=sys.stderr,
        )
        return 2
    ovmf = find_ovmf(args.ovmf)
    if not ovmf or not ovmf.is_file():
        print(
            "error: OVMF firmware not found (pass --ovmf, set OVMF, or install ovmf)",
            file=sys.stderr,
        )
        return 2

    if args.workdir:
        workdir = Path(args.workdir)
        workdir.mkdir(parents=True, exist_ok=True)
        usbroot = workdir / "usbroot"
        shutil.rmtree(usbroot, ignore_errors=True)
    else:
        workdir = Path(tempfile.mkdtemp(prefix="nvuu-qemu-smoke-"))
        usbroot = workdir / "usbroot"

    (usbroot / "EFI" / "BOOT").mkdir(parents=True, exist_ok=True)
    shutil.copyfile(loader, usbroot / "EFI" / "BOOT" / "BOOTX64.EFI")
    # Skip the 30s confirm timeout on the read-only build (marker = operator
    # opted in; countdown 0 still leaves key polling active).
    (usbroot / "i_know_what_i_am_doing.txt").write_bytes(b"0\n")

    serial_log = workdir / "serial.log"
    cmd = [
        str(qemu),
        "-machine", "q35",
        "-m", "512",
        "-net", "none",
        "-display", "none",
        "-serial", "stdio",
        "-drive", f"if=pflash,format=raw,readonly=on,file={ovmf}",
    ]
    ovmf_vars = find_ovmf_vars(ovmf, args.ovmf_vars)
    if ovmf_vars:
        vars_copy = workdir / "ovmf_vars.fd"
        shutil.copyfile(ovmf_vars, vars_copy)
        cmd += ["-drive", f"if=pflash,format=raw,file={vars_copy}"]
    cmd += [
        "-drive", f"if=none,id=usbstick,format=raw,file=fat:rw:{usbroot}",
        "-device", "qemu-xhci,id=xhci",
        "-device", "usb-storage,bus=xhci.0,drive=usbstick",
    ]
    print(f"qemu: {qemu}")
    print(f"ovmf: {ovmf}")
    print(f"loader: {loader} ({loader.stat().st_size} bytes)")
    print(f"serial log: {serial_log}")

    data = b""
    success = False
    try:
        with open(serial_log, "wb") as out:
            proc = subprocess.Popen(
                cmd,
                stdout=out,
                stderr=subprocess.STDOUT,
                stdin=subprocess.DEVNULL,
            )
            deadline = time.monotonic() + args.timeout
            try:
                while time.monotonic() < deadline:
                    data = serial_log.read_bytes()
                    if all(marker in data for marker, _ in MARKERS):
                        success = True
                        break
                    if proc.poll() is not None:
                        data = serial_log.read_bytes()
                        break
                    time.sleep(0.5)
            finally:
                if proc.poll() is None:
                    proc.terminate()
                    try:
                        proc.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                        proc.wait(timeout=5)
        data = serial_log.read_bytes()
    except OSError as exc:
        print(f"error: could not run QEMU: {exc}", file=sys.stderr)
        return 2

    missing = [label for marker, label in MARKERS if marker not in data]
    if success and not missing:
        print("QEMU/OVMF smoke PASS:")
        for marker, label in MARKERS:
            print(f"  [ok] {label}")
        if not args.keep and not args.workdir:
            shutil.rmtree(workdir, ignore_errors=True)
        else:
            print(f"kept: {workdir}")
        return 0

    print(f"QEMU/OVMF smoke FAIL (missing: {', '.join(missing) or 'none'})", file=sys.stderr)
    tail = data[-4000:].decode("utf-8", "replace")
    print("--- serial log tail ---", file=sys.stderr)
    print(tail, file=sys.stderr)
    print(f"serial log kept at: {serial_log}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
