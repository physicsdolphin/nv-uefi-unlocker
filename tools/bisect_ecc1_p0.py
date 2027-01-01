#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""FLR-isolated adaptive binary search over FEAT_OVR_ECC_1 (0x823810) bit-pairs.

Purpose:
  On GA102 (RTX 3080 Ti FE, 10de:2208), enabling FEAT_OVR_ECC_1 pair 4
  (bits 9:8, mask 0x300 -> FEAT_READOUT_0[25]) pins the GPU in P0 (~148 W,
  Idle: Not Active) across driver reloads until a PCIe FLR. Excluding pair 4
  (0x00fffeff) restores clean P8 (~8-10 W) idle while keeping 17 SRAM ECC bits.

  This Linux-only diagnostic lets Ampere (GA10x) and Ada (AD10x) testers:
    1) Map all 12 pairs of 0x823810 to their FEAT_READOUT_0/2 deltas;
    2) Run an FLR-isolated binary search (~90-120s, zero reboots, zero OTP/SPI
       writes) to find any P0-locking pair(s) on their chip;
    3) Verify all P8-safe SRAM ECC bits combined idle cleanly at P8.

Preconditions:
  - UEFI SEC2 payload must have opened FEAT_PLM_0 (0x823800 = 0xffffffff).
  - OPT_FEATURE_FUSES_OVERRIDE_DISABLE (0x8203f0) must read 0.
  - Refuses non-Ampere/Ada GPUs (Turing/Hopper/Blackwell) with zero writes.
"""

import argparse
import glob
import mmap
import os
import struct
import subprocess
import sys
import time

REG_PMC_BOOT_0 = 0x0000_0000
REG_GSP_CPUCTL = 0x0011_0100
REG_OPT_OVR_DIS = 0x0082_03F0
REG_FEAT_PLM_0 = 0x0082_3800
REG_FEAT_OVR_ECC = 0x0082_380C
REG_FEAT_OVR_ECC_1 = 0x0082_3810
REG_FEAT_READOUT_0 = 0x0082_3814
REG_FEAT_READOUT_2 = 0x0082_3828
REG_FEAT_OVR_ECC_2 = 0x0082_382C

SRAM_ECC0 = 0x0098_9999
SRAM_ECC2 = 0x0000_000F


def classify_arch(pmc_boot_0):
    """Classify GPU family from PMC_BOOT_0[31:20] (matches diag-unlock.py::family_of)."""
    die = (pmc_boot_0 >> 20) & 0xFFF
    if 0x170 <= die <= 0x17F or 0xB70 <= die <= 0xB7F:
        return "ampere"
    if 0x190 <= die <= 0x19F:
        return "ada"
    if 0x160 <= die <= 0x16F:
        return "turing"
    if 0x180 <= die <= 0x18F:
        return "hopper"
    if 0x1A0 <= die <= 0x1BF or 0x210 <= die <= 0x21F:
        return "blackwell"
    return f"unknown({die:#x})"


def ecc1_for(stock_e1, pairs):
    """Enable the selected 2-bit pairs (0..11) on top of the card's stock 0x823810."""
    v = stock_e1
    for p in pairs:
        v |= 3 << (2 * p)
    return v


def adaptive_find_culprits(pairs, test_fn):
    """Binary-search all pair(s) in `pairs` where `test_fn(subset)` returns False (P0-locked)."""
    if not pairs:
        return []
    if test_fn(pairs):
        return []
    if len(pairs) == 1:
        return list(pairs)
    mid = len(pairs) // 2
    return adaptive_find_culprits(pairs[:mid], test_fn) + adaptive_find_culprits(pairs[mid:], test_fn)


def sh(cmd, check=False):
    r = subprocess.run(cmd, capture_output=True, text=True)
    if check and r.returncode != 0:
        raise RuntimeError(f"cmd failed ({r.returncode}): {cmd}\n{r.stdout}{r.stderr}")
    return r.returncode, (r.stdout + r.stderr).strip()


def discover_nvidia_bdfs():
    bdfs = []
    for path in sorted(glob.glob("/sys/bus/pci/devices/*")):
        try:
            vid = open(f"{path}/vendor").read().strip().lower()
            cls = open(f"{path}/class").read().strip().lower()
        except OSError:
            continue
        if vid == "0x10de" and cls.startswith("0x03"):
            bdfs.append(os.path.basename(path))
    return bdfs


def active_services(candidates):
    found = []
    for svc in candidates:
        rc, out = sh(["systemctl", "is-active", svc])
        if rc == 0 and out == "active":
            found.append(svc)
    return found


NVIDIA_GPU_MODULES = frozenset({
    "nvidia", "nvidia_drm", "nvidia_modeset", "nvidia_uvm", "nvidia_peermem",
})


def loaded_nvidia_modules(proc_modules_path="/proc/modules"):
    """Return loaded NVIDIA GPU kernel modules, ignoring unrelated nvidia_* drivers (e.g. nvidia_wmi_ec_backlight)."""
    found = []
    with open(proc_modules_path) as f:
        for ln in f:
            parts = ln.split()
            if not parts:
                continue
            if parts[0].replace("-", "_") in NVIDIA_GPU_MODULES:
                found.append(parts[0])
    return found


def unload_nvidia():
    for _ in range(15):
        if not loaded_nvidia_modules():
            return
        sh(["modprobe", "-r", "nvidia_drm", "nvidia_uvm", "nvidia_modeset", "nvidia"])
        time.sleep(0.3)
    raise RuntimeError(
        "could not unload nvidia* kernel modules (stop display manager / GPU services first)"
    )


def _pin_power_control_on(dev_dir):
    """Pin GPU and parent PCIe root port power/control=on to prevent laptop ACPI _PR3 D3cold wiping volatile PLMs."""
    saved = []
    try:
        real = os.path.realpath(dev_dir)
    except OSError:
        real = dev_dir
    for d in (os.path.dirname(real), real):
        p = os.path.join(d, "power", "control")
        if not os.path.exists(p):
            continue
        try:
            with open(p) as f:
                orig = f.read().strip()
            if orig != "on":
                with open(p, "w") as f:
                    f.write("on\n")
                saved.append((p, orig))
        except OSError:
            pass
    return saved


def _restore_power_control(saved):
    for p, orig in reversed(saved):
        try:
            with open(p, "w") as f:
                f.write(f"{orig}\n")
        except OSError:
            pass


def flr_and_wait(dev_dir):
    res0 = f"{dev_dir}/resource0"
    with open(f"{dev_dir}/reset", "w") as f:
        f.write("1\n")
    time.sleep(1.0)
    fd = os.open(res0, os.O_RDONLY | os.O_SYNC)
    m = mmap.mmap(fd, 0x1000000, mmap.MAP_SHARED, mmap.PROT_READ)
    try:
        for _ in range(50):
            if (struct.unpack_from("<I", m, REG_GSP_CPUCTL)[0] & 0x10) == 0x10:
                break
            time.sleep(0.1)
    finally:
        m.close()
        os.close(fd)


def preflight_and_read_stock(res0):
    fd = os.open(res0, os.O_RDONLY | os.O_SYNC)
    m = mmap.mmap(fd, 0x1000000, mmap.MAP_SHARED, mmap.PROT_READ)
    try:
        pmc = struct.unpack_from("<I", m, REG_PMC_BOOT_0)[0]
        fam = classify_arch(pmc)
        if fam not in ("ampere", "ada"):
            raise ValueError(
                f"unsupported GPU family {fam!r} (PMC_BOOT_0={pmc:#010x}); "
                "Ampere/Ada 0x8238xx only — zero writes performed"
            )
        ovr_dis = struct.unpack_from("<I", m, REG_OPT_OVR_DIS)[0]
        if ovr_dis != 0:
            raise RuntimeError(
                f"OPT_FEATURE_FUSES_OVERRIDE_DISABLE (0x8203f0)={ovr_dis:#010x} != 0 — "
                "zero writes performed"
            )
        plm0 = struct.unpack_from("<I", m, REG_FEAT_PLM_0)[0]
        if plm0 != 0xFFFF_FFFF:
            raise RuntimeError(
                f"FEAT_PLM_0 (0x823800)={plm0:#010x} is CLOSED (need 0xffffffff from UEFI payload) — "
                "zero writes performed"
            )
        return {
            "pmc": pmc,
            "fam": fam,
            "e0": struct.unpack_from("<I", m, REG_FEAT_OVR_ECC)[0],
            "e1": struct.unpack_from("<I", m, REG_FEAT_OVR_ECC_1)[0],
            "e2": struct.unpack_from("<I", m, REG_FEAT_OVR_ECC_2)[0],
            "r0": struct.unpack_from("<I", m, REG_FEAT_READOUT_0)[0],
            "r2": struct.unpack_from("<I", m, REG_FEAT_READOUT_2)[0],
        }
    finally:
        m.close()
        os.close(fd)


def map_ecc1_pairs(res0, stock_e1):
    """Map each pair p=0..11 of 0x823810 to its R0/R2 readout delta and restore stock_e1."""
    fd = os.open(res0, os.O_RDWR | os.O_SYNC)
    m = mmap.mmap(fd, 0x1000000, mmap.MAP_SHARED, mmap.PROT_READ | mmap.PROT_WRITE)
    try:
        r0_base = struct.unpack_from("<I", m, REG_FEAT_READOUT_0)[0]
        r2_base = struct.unpack_from("<I", m, REG_FEAT_READOUT_2)[0]
        info = {}
        print("=== 0x823810 PAIR -> READOUT MAP ===")
        for p in range(12):
            v = ecc1_for(stock_e1, [p])
            struct.pack_into("<I", m, REG_FEAT_OVR_ECC_1, v)
            r0 = struct.unpack_from("<I", m, REG_FEAT_READOUT_0)[0]
            r2 = struct.unpack_from("<I", m, REG_FEAT_READOUT_2)[0]
            d0, d2 = r0 ^ r0_base, r2 ^ r2_base
            bits = [f"R0[b{b}]" for b in range(32) if (d0 >> b) & 1] + [
                f"R2[b{b}]" for b in range(32) if (d2 >> b) & 1
            ]
            info[p] = ",".join(bits) if bits else "NO_READOUT"
            print(f"  pair {p:2d} (bits {2*p+1:2d}:{2*p:2d}, mask={3<<(2*p):#010x}) -> {info[p]}")
        struct.pack_into("<I", m, REG_FEAT_OVR_ECC_1, stock_e1)
        return info
    finally:
        m.close()
        os.close(fd)


def run_case(dev_dir, bdf, label, e0, e1, e2, settle_sec, keep_loaded=False):
    res0 = f"{dev_dir}/resource0"
    unload_nvidia()
    flr_and_wait(dev_dir)
    fd = os.open(res0, os.O_RDWR | os.O_SYNC)
    m = mmap.mmap(fd, 0x1000000, mmap.MAP_SHARED, mmap.PROT_READ | mmap.PROT_WRITE)
    try:
        if struct.unpack_from("<I", m, REG_FEAT_PLM_0)[0] != 0xFFFF_FFFF:
            raise RuntimeError("FEAT_PLM_0 closed after FLR")
        struct.pack_into("<I", m, REG_FEAT_OVR_ECC, e0)
        struct.pack_into("<I", m, REG_FEAT_OVR_ECC_1, e1)
        struct.pack_into("<I", m, REG_FEAT_OVR_ECC_2, e2)
        r0 = struct.unpack_from("<I", m, REG_FEAT_READOUT_0)[0]
        r2 = struct.unpack_from("<I", m, REG_FEAT_READOUT_2)[0]
    finally:
        m.close()
        os.close(fd)

    sh(["modprobe", "-a", "nvidia", "nvidia_modeset", "nvidia_uvm", "nvidia_drm"], check=True)
    sh(["nvidia-smi", "-i", bdf, "-pm", "1"])
    time.sleep(settle_sec)
    _, q = sh([
        "nvidia-smi", "-i", bdf,
        "--query-gpu=pstate,clocks.gr,clocks.mem,power.draw,pcie.link.gen.current,clocks_event_reasons.gpu_idle",
        "--format=csv,noheader",
    ])
    is_p8 = q.strip().startswith("P8,")
    tag = "P8-OK" if is_p8 else "P0-LOCK!"
    print(f"  {label:<34s} | E1={e1:#010x} R0={r0:#010x} R2={r2:#04x} => {q} [{tag}]", flush=True)
    if not keep_loaded:
        sh(["nvidia-smi", "-i", bdf, "-pm", "0"])
    return is_p8


def parse_args(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--bdf", help="PCI BDF of target NVIDIA GPU (e.g. 0000:01:00.0; auto-detected if omitted)")
    ap.add_argument("--settle-sec", type=int, default=16, help="Seconds to wait after nvidia-smi -pm 1 (default: 16)")
    ap.add_argument("--map-only", action="store_true", help="Only print the 0x823810 pair->readout map and exit")
    ap.add_argument(
        "--stop-service", action="append", default=[],
        help="Extra systemd service(s) to stop during bisect and restart afterward (repeatable)",
    )
    return ap.parse_args(argv)


def main(argv=None):
    args = parse_args(argv)
    if os.geteuid() != 0:
        sys.exit("Run as root (sudo).")

    if args.bdf:
        bdf = args.bdf
    else:
        bdfs = discover_nvidia_bdfs()
        if len(bdfs) != 1:
            sys.exit(f"Expected 1 NVIDIA GPU, found {bdfs!r}; pass --bdf explicitly.")
        bdf = bdfs[0]

    dev_dir = f"/sys/bus/pci/devices/{bdf}"
    res0 = f"{dev_dir}/resource0"
    if not os.path.exists(res0):
        sys.exit(f"Missing sysfs BAR0: {res0}")

    # Preflight read-only BEFORE stopping services or unloading nvidia
    pre = preflight_and_read_stock(res0)
    print(f"Target {bdf}: family={pre['fam']} PMC_BOOT_0={pre['pmc']:#010x} (preflight OK)")

    candidates = ["nvidia-persistenced.service"] + list(args.stop_service)
    stopped = active_services(candidates)
    if stopped:
        sh(["systemctl", "stop", *stopped])
    saved_pm = _pin_power_control_on(dev_dir)

    try:
        unload_nvidia()
        flr_and_wait(dev_dir)
        stock = preflight_and_read_stock(res0)
        print(
            f"Post-FLR stock: E0={stock['e0']:#010x} E1={stock['e1']:#010x} "
            f"E2={stock['e2']:#010x} R0={stock['r0']:#010x} R2={stock['r2']:#04x}"
        )
        pmap = map_ecc1_pairs(res0, stock["e1"])
        if args.map_only:
            return 0

        print("\n=== ADAPTIVE BINARY SEARCH ON 0x823810 (12 PAIRS) ===")
        def _test(pairs):
            label = f"pairs {pairs[0]}..{pairs[-1]} (n={len(pairs)})"
            return run_case(
                dev_dir, bdf, label,
                stock["e0"], ecc1_for(stock["e1"], pairs), stock["e2"],
                args.settle_sec,
            )

        bad = adaptive_find_culprits(list(range(12)), _test)
        safe = [p for p in range(12) if p not in bad]
        safe_e1 = ecc1_for(stock["e1"], safe)

        print("\n=== CULPRIT SUMMARY ===")
        print(f"  GPU   : {bdf} ({stock['fam']}, PMC_BOOT_0={stock['pmc']:#010x})")
        print(f"  STOCK : E0={stock['e0']:#010x} E1={stock['e1']:#010x} E2={stock['e2']:#010x}")
        print(f"  BAD   : {len(bad)} pair(s) -> {[(p, pmap[p]) for p in bad]}")
        print(f"  SAFE  : {len(safe)} pair(s) -> safe_ecc1={safe_e1:#010x}")

        print("\n=== FINAL VERIFY: ALL P8-SAFE SRAM ECC COMBINED ===")
        ok = run_case(
            dev_dir, bdf, "ALL_SAFE_SRAM (E0+safeE1+E2)",
            SRAM_ECC0, safe_e1, SRAM_ECC2,
            args.settle_sec, keep_loaded=True,
        )
        if not ok:
            print("  Combined unexpectedly hit P0; restoring clean post-FLR stock...")
            sh(["nvidia-smi", "-i", bdf, "-pm", "0"])
            run_case(
                dev_dir, bdf, "STOCK_FALLBACK",
                stock["e0"], stock["e1"], stock["e2"],
                args.settle_sec, keep_loaded=True,
            )
    finally:
        if not loaded_nvidia_modules():
            sh(["modprobe", "-a", "nvidia", "nvidia_modeset", "nvidia_uvm", "nvidia_drm"])
        _restore_power_control(saved_pm)
        if stopped:
            sh(["systemctl", "start", *stopped])
    return 0


if __name__ == "__main__":
    sys.exit(main())
