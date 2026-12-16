#!/usr/bin/env python3
"""Verify loader.efi build class: valid x64 EFI PE32+ and exactly one banner."""
import struct
import sys


def pe_efi_x64(d: bytes) -> tuple[bool, str]:
    if len(d) < 0x40 or d[:2] != b"MZ":
        return False, "missing MZ header"
    e_lfanew = struct.unpack_from("<I", d, 0x3C)[0]
    if e_lfanew + 24 > len(d):
        return False, "PE header offset outside file"
    if d[e_lfanew:e_lfanew + 4] != b"PE\0\0":
        return False, "missing PE signature"
    machine, _nsec, _ts, _sym, _nsym, opt_size, _chars = struct.unpack_from(
        "<HHIIIHH", d, e_lfanew + 4
    )
    if machine != 0x8664:
        return False, f"machine {machine:#x} is not x86_64"
    opt = e_lfanew + 24
    if opt_size < 70 or opt + 70 > len(d):
        return False, "optional header truncated"
    magic = struct.unpack_from("<H", d, opt)[0]
    if magic != 0x20B:
        return False, f"optional-header magic {magic:#x} is not PE32+"
    subsystem = struct.unpack_from("<H", d, opt + 68)[0]
    if subsystem != 10:
        return False, f"subsystem {subsystem} is not EFI application (10)"
    return True, "PE32+ x64 EFI application"


def marker_count(d: bytes, marker: bytes) -> int:
    n = 0
    pos = 0
    while True:
        i = d.find(marker, pos)
        if i < 0:
            return n
        n += 1
        pos = i + 1


def main() -> int:
    path = sys.argv[1] if len(sys.argv) > 1 else "target/x86_64-unknown-uefi/release/loader.efi"
    try:
        with open(path, "rb") as fh:
            d = fh.read()
    except OSError as e:
        print(f"{path}: cannot read ({e})")
        print("  VERDICT: UNKNOWN/INVALID - do not flash")
        return 1
    pe_ok, pe_msg = pe_efi_x64(d)
    # Exact banner lines from loader/src/banner.rs (framing included).
    tx_m = b" ** TX BUILD: CONTAINS GPU-WRITE PATHS **"
    diag_m = b" ** DIAG BUILD: SURGERY ONLY - NO GPU-WRITE PATHS COMPILED **"
    ro1_m = b" read-only build: enumerate + sample + chain-load"
    ro2_m = b" console output only; no GPU writes by design"
    tx = marker_count(d, tx_m)
    diag = marker_count(d, diag_m)
    ro1 = marker_count(d, ro1_m)
    ro2 = marker_count(d, ro2_m)
    ro = ro1 == 1 and ro2 == 1
    print(f"{path}: {len(d)} bytes | {pe_msg}")
    print(f"  TX banner: {'YES' if tx == 1 else f'no ({tx})'}")
    print(f"  read-only banner: {'YES' if ro else f'no ({ro1}/{ro2})'}")
    print(f"  diag banner: {'YES' if diag == 1 else f'no ({diag})'}")
    if not pe_ok:
        print("  VERDICT: UNKNOWN/INVALID - do not flash")
        return 1
    if tx == 1 and ro1 == 0 and ro2 == 0 and diag == 0:
        print("  VERDICT: TX build (gated artifact)")
        return 0
    if ro and tx == 0 and diag == 0:
        print("  VERDICT: read-only build")
        return 2
    if diag == 1 and tx == 0 and ro1 == 0 and ro2 == 0:
        print("  VERDICT: diag build (surgery only, zero-write control)")
        return 3
    print("  VERDICT: UNKNOWN/INVALID - do not flash")
    return 1


if __name__ == "__main__":
    sys.exit(main())
