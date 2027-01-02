#!/usr/bin/env python3
"""NVIDIA unlock state reader / re-applier (host-OS side, Linux).

Reads the FEAT cluster straight off BAR0 via sysfs (no driver needed):
mmap /sys/bus/pci/devices/<bdf>/resource0 and read dwords. Root required.

Families (PMC_BOOT_0 bits [31:20]):
  Turing  (0x160..0x16F)  FEAT_PLM 0x00409650 / SS0 0x00409664 / SS1 0x0040966C / READOUT 0x00409668
  Ampere/Ada (0x170..0x17F, 0x220..0x22F, 0x100)  0x00823804 / 0x0082381C / 0x00823820
  (+ READOUT_1 0x00823818 on the 0x823xxx block; 0x00409668 on Turing, per
  nlzy/turing-unlock - same constant ssdiag carries, issue #42)
  Hopper (0x180..0x18F) GH100 (H100/H200) shares the 0x823xxx FEAT bank;
  read-only full-scan mapping added 2026-12-28 (no unlock transaction path).
  Blackwell (0x1A0..0x1BF, plus 0x210..0x21F for the GB202 RM-dump form)
  shares the 0x823xxx block and additionally prints
  its fuse selectors. Blackwell is READ-ONLY: no SEC2 stage, no GB20x booter,
  so the PLM can only be opened by PL3 firmware and --reapply always refuses
  (issue #168, docs/blackwell-gb20x-status.md). READOUT_1 is decoded with the
  real non-contiguous bit offsets as fields - Blackwell 3 is ~half rate, not
  the Ada 1/8.
  Pascal/10-series (0x130..0x13F) has no FEAT SS0/SS1/OVR unlock track; the
  default report prints the shared core/debug block plus a read-only Pascal
  scan: key PTOP/ENUM/FECS/PGC6/PLM registers, GPCCS status, topology/OPT
  status, a GPC x TPC matrix (STATUS_OPT_TPC_GPC cuts, OPT_TPC_DEFECTIVE
  protected defects, GP100 2 SM/TPC) with a status-aware PASCAL ENUM count,
  and all 704 NV_FUSE catalog entries (0x21000..0x21f54; FUSEWDATA
  write-only, SFK/PDI redacted, KEY and SPEEDO/IDDQ poison bucketed).
  --fuse-window sweeps 0x21000..0x21f54; --fuserows and --reapply refuse on
  Pascal. --pascal-unlock is the volatile Row 0/1 zero-sense + EN_SW_OVERRIDE
  + OPT_TPC_DISABLE unlock via a patched BIP3 devinit script, pinned to the
  evidence-backed cards 10de:1c02 (GP106, PR #653), 10de:1b06 (GP102,
  PR #665) and 10de:1b81 (GP104, PR #630): --delivery replay (host
  interpreter, default) or vbios (volatile vbios= registry image +
  calib/probe/final trailer oracle); --pmu-dmem-dump is the read-only PMU
  DMEM port dump for oracle slots.
  Maxwell/maxwell2 (0x110..0x12F) have no FEAT SS/OVR track: --fuse-window
  does a RAW 0x21000..0x21ffc sweep (no Maxwell fuse catalog exists, so no
  names are applied; FUSEWDATA skipped); --fuserows and --reapply refuse.
  Ampere/Ada also get a per-GPC TPC floorsweep block (STATUS bits = fused-off
  TPCs, CTRL = the writable override, plus the GPC-level disable/defect
  masks and the raw OPT/DEFECT banks) - read-only, issue #169.

ssdiag 0.7.4 surface parity (2026-11-11, GA100 VFI dictionary round): the
kate-land/ga100vfi fuse-controller dictionary probed on every die at the
GA100 offsets (controller core, 17 row0/1 security aliases + FFDO, fused
SM_SPEED_SELECT family, STATUS_OPT_* effective words + PES/ROP_L2/TPC
arrays), the 16-word x 3-address mirror probe, and - Turing only - the
whole dictionary again at -0x7FF000 where the real option bank lives
(open-questions #13) plus the GR-topology 0x409604 anchor. BAR0 rd/wr carry
the out-of-aperture guard (offsets >= 16 MiB read all-ones / drop writes).

ssdiag 0.8.21 parity (2026-11-30): `--fuserows` now also reads the 8-row
RIR repair macro by default (DEBUGCTRL.RWL route, FUSEADDR 0..7 + CMD_READ,
DEBUGCTRL/FUSEADDR restored and read-back verified; no programming command)
and decodes the 16 x 16-bit slots with the target-bit check against the
captured rows. `--no-rir` opts out; an aborted or pass-disagreeing row dump
skips the RIR read (no second write class after an abort). The die gate is
gone by owner decision - the latch/restore checks are the guard.

ssdiag 0.9.12 parity (2026-12-29): experimental GA10x (RTX 30-series,
die 0xb7x) OVR probe for issue #169. `--ovr-race` accepts GA10x only with
explicit `--gpc N --ovr-mask M` (nonzero 6-bit subset of OPT_DISABLE, no
DEF/CP/CTRL overlap; `--all-rec`/auto stay Ada-only). Before any driver
trigger it writes target and drop OVR once, verifies OVR readback, and reads
STATUS; if masked OPT STATUS bits do not follow OVR it restores OVR and exits
`RESULT=PROBE-OK` without touching the driver; if they follow, the measured
statuses seed the normal timed sandwich.

ssdiag 0.9.11 parity (2026-12-29): the consumer Blackwell GB20x die table
(GB202 12x8 = 96 TPC/192 SM, GB203 7x6 = 42/84, GB205 5x5 = 25/50,
GB206 3x6 = 18/36, GB207 2x5 = 10/20; GB202 RM-dump form 0x211 normalized
to 0x1B2) is included in die_by_boot0, so PTOP/TPC/gr_plan summaries name
the die instead of falling back to "no die-table entry".

ssdiag 0.9.10 parity (2026-12-28): the PTOP 0x22430/0x22434 dump_debug
summary names known dies and their physical widths from the die table
(AD103 7 GPC 6/6/6/4/6/6/6 = 40 TPC / 80 SM, not the uniform GA102-class
7x6 = 42 TPC label) and otherwise falls back to the raw PTOP fields.
Blackwell GB20x GR_GPC_WINDOW/gr_plan at the 0x10000 stride use dense
active-GPC slots mapped through STATUS_OPT_GPC (5070 Ti active_mask=0x7e:
slots 0..5 -> GPC1..6), with gr_plan STATUS_TPC/PES read at the physical
GPC index.

ssdiag 0.9.9 parity (2026-12-28): Blackwell GB20x GR_GPC_WINDOW also uses
the 0x10000 physical-slot stride (7 GPC x 6 TPC field scan read 36 TPC and
false odd-slot GPC warnings under the dense 0x8000 sweep). The topology scan
now covers all full-die slots with unit == GPC and labels the stride
Blackwell GB20x; PTOP 7x6 on Blackwell is no longer labelled GA102-class.
The Blackwell default report also enables gr_plan (PTOP GPC-slot count,
0x10000 stride, PES at 0x822a78+4*slot) and a standalone die-aware TPC
matrix block (PTOP geometry, 5070 Ti 35/42 status-vector regression).

ssdiag 0.9.8 parity (2026-12-28): owner-approved H100 GH100 (10de:2330)
fuse-row capture: Hopper --fuserows is allowed only when the device id is
the approved H100 0x2330 AND FUSECTRL_PLM bit4=1 (host FUSEADDR writes
open); H200 (10de:2335) and closed-PLM Hopper cards stay refused with
zero writes.

RIR resting-FUSEADDR cap parity (2026-12-28, ssdiag 0c698021): the default
RIR read bounds FUSEADDR by the readable IFF domain (LAST+1), falling back
to the GA100 512-row cap only when IFF is unreadable. AD102's 832-row IFF
domain (0x033f02e3) now accepts the resting FUSEADDR 831 instead of
aborting before any write; out-of-domain values still refuse with zero
writes.
ssdiag 0.9.7 parity (2026-12-28): H200 GH100 field-scan corrections:
Hopper GR_GPC_WINDOW and gr_plan use the 0x10000 physical-slot stride
(8 GPC; dense 0x8000 aliases onto garbage on odd slots), a Hopper
FUSEROWS PRECHECK line reports FUSECTRL_PLM bit4 and --fuserows refuses
with the PLM state, PLM rows drop the spurious badf tag, and a canary
state "other" without an unlock reports its real message instead of
unreadable.
ssdiag 0.9.6 parity (2026-12-28): Hopper GH100 (H100/H200, die 0x180,
10de:2335) maps to the shared 0x823xxx FEAT bank with the GH100 8 GPC x 9 TPC
layout for a read-only full scan (no unlock transaction path; --reapply
refuses; inventory labels 0x2300..0x23FF hopper OUT-OF-SCOPE).
ssdiag 0.9.5 parity (2026-12-28): Ada AD10x high-GPC fuse map from
binulahi/ad102-fuse-map, cross-checked against public dumps. The TPC scan and
OVR race reader use 12-slot Ada DEF/CP/RECONF/DISABLE tables: GPC7..11 DEF/CP
(0x8210A0..0x8210B0 / 0x821260..0x821270), GPC6..11 RECONF (0x820B94,
0x821218, 0x82121C, 0x821238, 0x82123C, 0x82125C), GPC8/9 DISABLE
(0x820780/84) and GPC10/11 DISABLE (0x820BA0/A4). GPC7..11 cuts are now
classified instead of showing `DEF/CP map n/a`, and high-GPC OVR targets are
built from the correct RECONF/OPT/DEF/CP slots.

ssdiag 0.9.4 parity (2026-12-28): Windows Legacy follow-up (Linux timing
unchanged: default --sync-wpr still polls READ+WRITE with both required and
T_gsp+335ms). OVR race default (no --gpc/--all-rec) now selects every GPC
with plain stock RECONF bits, excluding DEF/CP-protected bits, whole-GPC
disabled rows, OPT/CTRL overlaps and protection-unmapped slots; --all-rec is
kept as an explicit compatibility spelling. Log lines for a custom
single-register sync no longer label the offset as WPR_ALLOW_READ or print
None; --select also accepts vendor:device shorthand such as 10de:2704
against the sysfs device id. On Windows Legacy
ssdiag now defaults to WPR_ALLOW_WRITE (0x1fa818) with a 90ms drop and
auto-prepares the safe card state: a live card is disabled at stock OVR=0 via
pnputil /disable-device (waiting for CM_PROB_DISABLED), an already-disabled
card is used directly, then Phase 1 arms OVR and the default trigger is
pnputil /enable-device (touching OVR while the driver is live froze Windows on
AD103 #237).

ssdiag 0.9.3 parity (2026-12-28): timed OVR race mode for Ada AD10x TPC
RECONF unlock (issue #237): `--ovr-race` performs the 3-phase GPC_OVR
sandwich around a driver probe (Phase 1 arm OVR=RECONF&~OVR for OBJGRMGR/
OBJGR; Phase 2 drop OVR=0 for SEC2 AHESASC; Phase 3 restore OVR=target
before OBJGR loads FECS/GPCCS). Multiple plain `[REC]` GPCs can be sandwiched
together with repeatable `--gpc N` or `--all-rec` (e.g. AD102 GPC1+GPC2 /
multi-cut AD104): all targets are armed/read back in Phase 1 and
dropped/restored together in Phases 2/3, with any failure unwinding all
target OVRs to their originals. A mask overlapping OPT_DISABLE/CTRL is
rejected (OVR only cancels the RECONF term). Blind mode uses
--drop-ms/--restore-ms (or --hold-ms) from trigger spawn; `--sync-wpr` polls
WPR_ALLOW_READ (0x1fa814) and WPR_ALLOW_WRITE (0x1fa818) for T_gsp, and
requires BOTH registers to match (0x08000800; observed WPR2-nibble variant
0x08000f00 accepted, pre-T_gsp transient 0x08000e00 rejected). Requiring
both rejects Ada's early (READ=0x08000e00, WRITE=0x08000800) booter-load
transient that previously false-triggered T_gsp ~105 ms early (backaround
AD103 report). WPR1 mirror is WPR1_ADDR_LO 0x1fa81c (not WPR2 at 0x1fa824);
WPR1 lock is sync bits + bit 0x80 (0x08000880/0x08000f80), with
T_gsp+335ms / lock+1ms defaults. The drop default is 335ms (was 340ms):
under SCHED_FIFO:80 the T_gsp->lock interval shortened to ~344ms, leaving
340ms only ~4ms before lock; 335ms gives safer margin on both sides.
Requires loader-opened RECONFIG_PLM (0x8200d8), Ada only, and Linux
`--trigger-cmd` to start the probe while BAR0 stays mapped; writes are
read-back verified, every phase re-checks PMC_BOOT_0/STATUS, failure
restores the original OVR, and the process raises itself to SCHED_FIFO:80
(+ nice -20 fallback) while sleeping between polls to avoid RT bandwidth
throttling.

ssdiag 0.9.1 parity (2026-12-28): TPC matrix distinguishes fuse/OPT/CTRL OFF
from RECONF cuts on Ampere/Ada. It reads per-GPC RECONF (0x820788+4g for
GPC0..5; Ada GPC6..11 remapped to 0x820B94, 0x821218, 0x82121C, 0x821238,
0x82123C, 0x82125C) and GPC_OVR (0x820a40+4g), marks `RECONF & ~OVR` OFF
cells orange `[REC]` and remaining non-defect OFF cells yellow `[OFF]`, and
prints raw RECONF/OVR rows. A protected `[DEF]` cell keeps red text but gets
orange outer brackets if the same TPC also has an active RECONF bit (still
counted as protected defect, not a RECONF candidate). OPT/CTRL precedence
stays yellow, tail slots with bits above the die width are rejected, and
unreadable RECONF/OVR falls back to yellow. Turing has no mapped RECONF/OVR
plane (STATUS = OPT | CTRL), so all Turing non-defect OFF cells remain yellow.

ssdiag 0.9.0 parity (2026-12-25): the default Ampere/Ada TPC block is now
die-aware, matching ssdiag: PMC_BOOT_0 selects GA100/GA102/GA103/GA104/GA106/
GA107 or AD102/AD103/AD104/AD106/AD107 (per-GPC physical TPC widths, AD103
GPC3=4), hardwired STATUS sentinel bits and absent GPC slots are ignored,
STAT_GPC whole-GPC disables dominate the row, and the GPC x TPC block matrix
separates active [ ON], non-defect [OFF], protected [DEF] and unreadable
[?? ] cells using the 8-word GA10x table and the 12-word Ada table (GPC7..11
DEF/CP plus relocated RECONF from binulahi/ad102-fuse-map, validated against
public dumps). Unreadable/unmapped DEF/CP slots are flagged instead of being
called defect-free candidates; the experimentability summary prints the counts.

Topology parity (2026-12-25, ssdiag 0.9.0): the default report prints a
read-only topology block replacing the single GR_TOPO anchor print. GR_TOPO
0x409604 is decoded as envytools gf100_hub_ctxctl UNITS (gpc_count bits[4:0],
rop_partitions bits[20:16], FBIO slots byte3, byte1 raw) and cross-checked
against PTOP 0x22430 full-die GPC count, RING_ENUM_GPC 0x120078, and the
family-appropriate STATUS_OPT_GPC effective mask (0x021c1c Turing, 0x820c1c
Ampere/Ada/Blackwell). The PRI ringmaster read-only words (RING_ENUM_*,
RING_GLOBAL_CTL, RING_COMMAND, RING_START_RESULTS, RING_INTERRUPT_STATUS0/1,
RING_PRIV_LEVEL_MASK, RING_RESET_PLM, RING_DEBUG, GPC_RS_MAP[0..11]) are
decoded with badf bucketing, and per-GPC GR unit TPC counts
(0x00502608+STRIDE*g; Turing/Ada 0x8000 dense, Hopper/Blackwell 0x10000
physical slot) are summed and compared with the STATUS_OPT_TPC_GPC
active TPC count (GPC disable mask applied). A GR_GPC_WINDOW block (P0 GPC0
power/routing probe) prints each GPC's UNITS, RED_SWITCH (0x00502614+STRIDE*g:
PAUSE_GPC bit1, POWER_GPC bit5, ENABLE_GPC bit9, UNK11 bit11) and
MYINDEX/GPCID (0x00502618+STRIDE*g). Explicit TOPO WARN lines flag GPC-count
disagreements, zero-GPC GR units, TPC-sum mismatches, unreadable per-GPC
window words, RED_SWITCH not powered/enabled or paused, and ring
reset/connectivity/fault bits; unknown dies and unreadable words are reported
conservatively with TOPO NOTE lines.

ssdiag 0.8.33 parity (2026-12-18): inventory device-ID family verdict splits
Turing at 0x1F80 like the loader (0x1E02..=0x1F80 = tu10x; 0x1F81..=0x1FFF
and 0x2182..=0x21D1 = tu11x), so GTX 16 cards such as 10de:1f95 report tu11x,
plus a GTX 16 advisory naming the -Family 16 / tu11x stick requirement
(issue #348).

ssdiag 0.8.32 parity (2026-12-18): inventory `DISK:`/`PART:` rows carry the
GPT disk GUID (`GUID=`) and partition GUID (`partN GUID=`), or the MBR disk
signature (`MBR-SIG=`), matching the Windows ssdiag output. Linux reads them
from udev data (`/run/udev/data`), `/dev/disk/by-partuuid` and an optional
`lsblk -J` fallback - read-only, no root. FAT32 is not a special case: a GPT
partition GUID is always 16 bytes; MBR has only a 32-bit disk signature and no
partition GUID.

ssdiag 0.8.30 parity (2026-12-16): the fuse surface follows 0.8.23/0.8.24 -
12-bit IFF row fields (GB20x 0x0459043b = rows 1083..1113), the GA10x-only
array-tail capture (0x240..0x2ff material + 0x300+ spot check, stability
judged through 0x2ff), PDI_0/PDI_1 + the defined FINGERPRINT row digest
(ssdiag-fuserows-v1, rows <= 0x2ff), the appendable-FF budget line and the
alt 13-bit-block cross-check, PSTRAPS/PTOP topology/PDI/FUSEPS18_CTRL,
GA10x fuse-domain capability and goldilocks conjunctions (GA100/GA10x), the
full 0x820000..0x825fff fuse-window sweep (Turing follows the shifted
0x21000..0x26ffc bank) and nvuu-ssdiag-fuse/1 JSON output; 0.8.25 adds the
`--platform-window` Linux mirror (parent bridge PF/NP windows, occupancy,
static DSDT _CRS hint, reswin-compatible rung planner); 0.8.12/0.8.13's
BAR1 aperture boundary scan / live write-differentiate; 0.8.26-0.8.30 adds
the Linux POWER/USB4 equivalents and semantic ANSI colors (plain on pipes,
NO_COLOR off, SSDIAG_COLOR=force on). Linux-only mechanisms are explicit:
sysfs `config`/`resource1`/`resource`, `/sys/firmware/dmi/tables/DMI`,
`/sys/block`, `/sys/bus/thunderbolt/devices`; Windows CM_POWER_DATA and the
Usb4HostRouter/Usb4DeviceRouter service keys have no kernel twin.
`--bar1-scan-write` refuses to touch any point outside the decoded aperture.

Why this exists (issue #6): the EFI unlock's volatile state is only useful if
it survives into the OS. This tool answers, from inside the running system:
  - did the SS override values persist?           (unlock state)
  - is the FEAT PLM gate still open?              (re-apply possible?)
`--reapply` rewrites SS0/SS1 while the door is open - the "separate-lock"
method: devinit may re-derive the rates from fuses (it holds L3), but with
the gate left open by the EFI chain the host can simply write them again.

`--read-offset A[-B]` (2026-12-10) is the read-only counterpart of
`--target-offset/--value` (the ssdiag 0.8.10 twin): one BAR0-relative hex
offset, or an inclusive range with 32-bit word step (512-word cap). It writes
nothing and can be combined with any other mode - the escape hatch when a
report's fixed surface does not cover the register in question.

Usage:
  sudo python3 diag-unlock.py                 # read all NVIDIA dGPUs
  sudo python3 diag-unlock.py --bdf 0000:01:00.0
  sudo python3 diag-unlock.py --reapply       # SS0=0x88888888 SS1=0x8 when open
  sudo python3 diag-unlock.py --force-diag    # IO_STRICT_DEVMEM boxes: auto
                                              # stop services, unbind/re-bind
  sudo ./tools/enable-iomem-relaxed.sh        # persistent: add iomem=relaxed
                                              # to the bootloader, then reboot
  sudo python3 diag-unlock.py --bdf 0000:01:00.0 \
       --target-offset 0x409664 --value 0x88888888 --target-offset 0x40966c --value 0x8
  sudo python3 diag-unlock.py --read-offset 0x820c3c          # arbitrary read
  sudo python3 diag-unlock.py --read-offset 0x820760-0x820780 # range, inclusive
  sudo python3 diag-unlock.py --fuserows --fuse-window --fuse-json card.json
  sudo python3 diag-unlock.py --platform-window              # Stage A mirror
  sudo python3 diag-unlock.py --bar1-scan                    # read-only BAR1 probe
  python3 diag-unlock.py --inventory          # unelevated hardware snapshot
  # Linux complete OVR transaction (Windows parity): on a live card --ovr-race
  # stops GPU services/containers and target-GPU holders (systemd required to
  # restore them), unloads the run-start nvidia module set, does a PCIe
  # secondary bus reset, fixes PCI CMD, runs the timed sandwich with the
  # default trigger `modprobe nvidia NVreg_DynamicPowerManagement=0x00`,
  # reloads the module set and verifies FEAT/PLM + CUDA SM + NVML cores
  # against the live TPC scan. --dry-run validates the plan read-only.
  sudo python3 diag-unlock.py --bdf 0000:01:00.0 --ovr-race --sync-wpr
  # multiple plain [REC] GPCs in one sandwich (e.g. AD102 GPC1+GPC2):
  sudo python3 diag-unlock.py --bdf 0000:01:00.0 --ovr-race --sync-wpr \\
       --all-rec
  # all matching cards share one driver-load window and are verified per card:
  sudo python3 diag-unlock.py --ovr-race --sync-wpr --all-cards
  # custom trigger (blacklist / alias-off hosts need -C /dev/null; note that
  # diag-unlock only retries -C /dev/null for its own default reload):
  sudo python3 diag-unlock.py --bdf 0000:01:00.0 --ovr-race --sync-wpr \\
       --trigger-cmd 'modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00'
  # blind timing: both delays are absolute from trigger spawn (ms); calibrate
  # your own T_gsp/WPR1-lock timestamps first (do NOT reuse sync-mode 335/1).
  # #237 AD103 example: T_gsp ~539 ms after spawn -> drop ~879, restore ~897.
  sudo python3 diag-unlock.py --bdf 0000:01:00.0 --ovr-race \\
       --drop-ms 879 --restore-ms 897

Linux OVR manual-prep notes (non-systemd / troubleshooting; --ovr-race takes a
live card down itself on systemd hosts):
  - Without systemd, stop GPU clients and unload nvidia/nvidia_peermem/
    nvidia_drm/nvidia_uvm/nvidia_modeset and unbind the target function
    first, then rerun --ovr-race (the bus reset still runs). Verify:
    `cat /proc/modules | grep '^nvidia'` is empty and
    `readlink /sys/bus/pci/devices/<BDF>/driver` fails.
  - On strict-DEVMEM kernels (`CONFIG_IO_STRICT_DEVMEM=y`) a fresh BAR0 open
    after the driver binds fails with EINVAL. The live run keeps a BAR0
    mapping opened while unbound across the trigger for readback/verification;
    --dry-run needs iomem=relaxed (tools/enable-iomem-relaxed.sh).
  - Do NOT put `module_blacklist=nvidia` on the kernel cmdline: the kernel
    rejects even `modprobe -C /dev/null nvidia` with EPERM for the whole boot.
    Prefer `modprobe.blacklist=...` on a temporary boot entry plus an
    /etc/modprobe.d/ file with `blacklist <mod>` + `alias <mod> off` for
    nvidia, nvidia_modeset, nvidia_drm, nvidia_uvm, nvidia_peermem, nouveau
    and char-major-195-*. kmod 34.4 ignores `install <mod> /bin/false` when
    the module has an embedded `softdep: pre:` (nvidia.ko is one), so the
    alias-off form is the reliable block.
  - Auto-loaders bypass modprobe.blacklist: setuid nvidia-modprobe is called
    by EGL/GL consumers (plasmalogin/kwin_wayland) and by dlopen of
    libnvidia-api.so.1 (e.g. openrgb); CachyOS's runtime
    /run/modprobe.d/30-amdgpu-load-reorder.conf also softdeps
    `amdgpu post: nvidia nvidia_drm nvidia_modeset nvidia_uvm`. Preflight
    checks /proc/modules at startup and again before the first OVR write.
  - If you staged a patched v67 payload via gpu-unlock firmware_class.path,
    clear that sysfs parameter with a newline (`printf '\\n' > .../path`);
    a 0-byte write is silently ignored and leaves the custom path active.
"""

import argparse
import atexit
import ctypes
import errno
import hashlib
import json
import mmap
import os
import platform
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time

SS0_UNLOCK = 0x8888_8888
SS1_UNLOCK = 0x8

# TU11x (TU116/TU117) standard unlock state lives in the volatile fuse-shadow
# bank, not in Turing FEAT_OVR_SM_SPD (SS0/SS1). The four-gate payload + host
# stage re-sense Row 0/1, enable EN_SW_OVERRIDE, clear the three Gen3-disable
# and seven OPT_SM_SPEED_SELECT_* shadows, and apply the XVE/XP Gen3 policy;
# after the clean post-Gen3 FLR the FEAT block resets to factory SS values,
# so the OS-side verdict must inspect the shadow/policy state.
TU11X_FUSE_WDATA = 0x0002_100C
TU11X_EN_SW_OVERRIDE = 0x0002_1040
TU11X_OPT_DISABLE_GEN3_SPEED = 0x0002_1250
TU11X_OPT_PRIV_SEC_EN = 0x0002_1434
TU11X_OPT_PCIE_BOOT_GEN23_DIS = 0x0002_157C
TU11X_OPT_PCIE_BOOT_GEN3_DIS = 0x0002_1580
TU11X_OPT_GSP_DEBUG_DIS = 0x0002_174C
TU11X_OPT_SM_SPEED_SELECT_START = 0x0002_17D4
TU11X_OPT_SM_SPEED_SELECT_COUNT = 7
TU11X_XVE_PRIV_MISC1 = 0x0008_841C
TU11X_XVE_LINK_CAP = 0x0008_8084
TU11X_XVE_LINK_CAP2 = 0x0008_80A4
TU11X_XP3G_OVR0 = 0x0008_E110


def is_tu11x_boot0(boot0):
    die = die_by_boot0(boot0)
    return die is not None and die["name"] in ("TU116", "TU117")


def _tu11x_readable(v):
    return v != 0xFFFF_FFFF and badf_bucket(v) is None


def tu11x_fuse_state(bar):
    sm_or = 0
    for i in range(TU11X_OPT_SM_SPEED_SELECT_COUNT):
        sm_or |= bar.rd(TU11X_OPT_SM_SPEED_SELECT_START + 4 * i)
    st = {
        "en_sw": bar.rd(TU11X_EN_SW_OVERRIDE),
        "gen3_speed_disable": bar.rd(TU11X_OPT_DISABLE_GEN3_SPEED),
        "boot_gen23_dis": bar.rd(TU11X_OPT_PCIE_BOOT_GEN23_DIS),
        "boot_gen3_dis": bar.rd(TU11X_OPT_PCIE_BOOT_GEN3_DIS),
        "sm_speed_select_or": sm_or,
        "priv_sec_en": bar.rd(TU11X_OPT_PRIV_SEC_EN),
        "gsp_debug_dis": bar.rd(TU11X_OPT_GSP_DEBUG_DIS),
        "fuse_wdata": bar.rd(TU11X_FUSE_WDATA),
        "xp3g_ovr0": bar.rd(TU11X_XP3G_OVR0),
        "priv_misc1": bar.rd(TU11X_XVE_PRIV_MISC1),
        "lcap": bar.rd(TU11X_XVE_LINK_CAP),
        "lcap2": bar.rd(TU11X_XVE_LINK_CAP2),
    }
    def is_val(v, want):
        return _tu11x_readable(v) and v == want
    st["shadows_ok"] = (
        is_val(st["fuse_wdata"], 0)
        and is_val(st["en_sw"], 1)
        and is_val(st["gen3_speed_disable"], 0)
        and is_val(st["boot_gen23_dis"], 0)
        and is_val(st["boot_gen3_dis"], 0)
        and _tu11x_readable(st["sm_speed_select_or"])
        and st["sm_speed_select_or"] == 0
        and is_val(st["priv_sec_en"], 1)
        and is_val(st["gsp_debug_dis"], 1)
    )
    st["policy_ok"] = (
        (_tu11x_readable(st["xp3g_ovr0"]) and st["xp3g_ovr0"] == 1)
        or (_tu11x_readable(st["priv_misc1"])
            and (st["priv_misc1"] & 0x8800) == 0x8800)
    )
    st["capability_ok"] = (
        _tu11x_readable(st["lcap"])
        and _tu11x_readable(st["lcap2"])
        and (st["lcap"] & 0xF) >= 3
        and (st["lcap2"] & 0x8) != 0
    )
    st["unlocked"] = st["shadows_ok"] and st["policy_ok"] and st["capability_ok"]
    return st

# Semantic ANSI colors (ssdiag 0.8.27-0.8.30 parity): auto on a real TTY,
# plain on pipes, NO_COLOR forces off, SSDIAG_COLOR=force pins on.
_COLOR_ON = False


def _color_init():
    global _COLOR_ON
    if os.environ.get("NO_COLOR") is not None:
        return
    forced = os.environ.get("SSDIAG_COLOR") == "force"
    try:
        tty = sys.stdout.isatty()
    except Exception:
        tty = False
    if forced or tty:
        _COLOR_ON = True


def paint(code, text):
    return f"\x1b[{code}m{text}\x1b[0m" if _COLOR_ON else text


def green(text):
    return paint("92", text)


def red(text):
    return paint("91", text)


def yellow(text):
    return paint("93", text)


def orange(text):
    """256-color orange for RECONF cuts (vs yellow fuse/OPT/CTRL disables)."""
    return paint("38;5;208", text)


def tpc_def_cell(also_reconf):
    """Protected-defect cell: red DEF, orange outer brackets when the same
    TPC also has an active RECONF bit (RECONF & ~OVR)."""
    inner = red("DEF")
    if also_reconf:
        return f"{orange('[')}{inner}{orange(']')}"
    return f"[{inner}]"


def tag(text):
    return paint("1;36", text)


def cyan(text):
    return paint("36", text)


def hx32(v):
    if not _COLOR_ON:
        return f"{v:#010x}"
    return f"\x1b[33m0x\x1b[36m{v:08x}\x1b[0m"


def inv_line(line):
    if not _COLOR_ON or line.startswith("\x1b"):
        return line
    pos = line.find(":")
    if pos < 0:
        return line
    return tag(line[:pos + 1]) + line[pos + 1:]


def _color_ram_slot(line):
    if not _COLOR_ON:
        return line
    out = line
    for unit in (" MiB", " MT/s"):
        pos = out.find(unit)
        if pos < 0:
            continue
        start = out.rfind(" ", 0, pos) + 1
        end = pos + len(unit)
        out = out[:start] + yellow(out[start:end]) + out[end:]
    return out

# offset -> name, per family
TURING = {"plm": 0x0040_9650, "ss0": 0x0040_9664, "readout": 0x0040_9668, "ss1": 0x0040_966C}
GAADA = {
    "plm": 0x0082_3804,
    "ss0": 0x0082_381C,
    "ss1": 0x0082_3820,
    "readout": 0x0082_3818,
}
# Blackwell GB20x uses the same 0x823xxx bank (issue #168, GB206 10de:2d04:
# PLM 0xfffffb8f, SS0 0x06277073, SS1 0x00025005, READOUT_1 0x00c36180).
# Separate table because the readout decode and the rate law differ, and no
# transaction can run on the die (no GB20x SEC2 booter).
BLACKWELL = dict(GAADA)
# Hopper GH100 (H100/H200, die 0x180) has no unlock transaction path, but a
# read-only scan on the 2026-12-28 H200 inventory (10de:2335) showed the die
# is recognized without a FEAT map. Share the 0x823xxx bank with Ampere/Ada/
# Blackwell so the full diagnostic sweep runs (verification pending the next
# H200 scan; badf is data).
HOPPER = dict(GAADA)
BLACKWELL_ROWS = [
    ("FUSE_EN_SW_OVERRIDE", 0x0082_0040),
    ("FUSE_SS_PLM", 0x0082_00FC),
    ("SECURE_FEAT_OVR_QUADRO_WR", 0x0082_038C),
    ("FUSE_SS_DP", 0x0082_0224),
    ("FUSE_SS_FFMA", 0x0082_059C),
    ("FUSE_SS_FMLA16", 0x0082_07D4),
    ("FUSE_SS_FMLA32", 0x0082_07D8),
    ("FUSE_SS_IMLA0", 0x0082_07DC),
    ("FUSE_SS_IMLA1", 0x0082_07E0),
    ("FUSE_SS_IMLA2", 0x0082_07E4),
    ("FUSE_SS_IMLA3", 0x0082_07E8),
    ("FUSE_SS_IMLA4", 0x0082_07EC),
    ("SM_ISSUE_RATE_MODIFIER", 0x0050_4204),
    ("SEC2_PLM", 0x0084_03C4),
]
# FEAT_READOUT_1 is NOT nine contiguous 3-bit fields: offsets 0,3,7,10,13,
# 16,19,22,28 (gaps at bit 6 and bits 27:25). Contiguous decode yields
# out-of-range 6s. Field order imla0 fmla16 fmla32 ffma imla1 imla2 imla3
# imla4 DP.
READOUT1_SHIFT = [0, 3, 7, 10, 13, 16, 19, 22, 28]
# Core/debug block, synced to ssdiag 0.6.4 (CORE_ROWS): the 2026-11-04 sync
# brings the python twin to the ssdiag 0.5/0.6 probe surface - 26-register
# PLM survey was already here; the PCIe/XP3G/OPT/Ada-fuse tables, the
# full core block and the badf classification are new.
# Reset canary (issues #164/#165), twin of ssdiag v0.6.5: the loader writes
# these two PBUS scratch words after its FLR; any reset clears them, and no
# driver pass writes this pair. Read with the FEAT values - canary intact +
# SS gone = a plain write; cleared + SS live = FLR/SBR-class reset; both gone
# = rail-off / full-chip reset.
CANARY_A = 0x0000_1480
CANARY_B = 0x0000_1484
CANARY_MAGIC_A = 0x0164_C0DE
CANARY_MAGIC_B = 0x0165_CAFE


def canary_state(bar):
    a, b = bar.rd(CANARY_A), bar.rd(CANARY_B)
    poison = lambda v: v == 0xFFFF_FFFF or v >> 16 == 0xBADF
    if poison(a) and poison(b):
        return "unreadable"
    if a == CANARY_MAGIC_A and b == CANARY_MAGIC_B:
        return "intact"
    if a == 0 and b == 0:
        return "cleared"
    if (a == CANARY_MAGIC_A) != (b == CANARY_MAGIC_B):
        return "partial"
    return "other"


CORE_ROWS = [
    ("PMC_BOOT_0", 0x0000_0000),
    ("PSTRAPS_SET0", 0x0010_1000),
    ("PSTRAPS_SET1", 0x0010_100C),
    ("FB_SIZE_MIB", 0x0011_83A4),
    ("GFW_PLM", 0x0011_8128),
    ("GFW_SCRATCH", 0x0011_8234),
    ("BSI_SCRATCH15", 0x0011_80FC),
    ("VGA_WORKSPACE", 0x0062_5F04),
    ("WPR2_LO", 0x001F_A824),
    ("WPR2_HI", 0x001F_A828),
    ("MMU_PLM", 0x001F_A7C8),
    ("MMU_LOCK_LO", 0x001F_A82C),
    ("MMU_LOCK_HI", 0x001F_A830),
    ("GSP_CPUCTL", 0x0011_0100),
    ("GSP_EXCI", 0x0011_00D0),
    ("SEC2_CPUCTL", 0x0084_0100),
    ("SEC2_MBOX0", 0x0084_0040),
    ("SEC2_MBOX1", 0x0084_0044),
    ("SEC2_EXCI", 0x0084_00D0),
    ("FUSE_VER_DECODE", 0x0082_41C0),
]
PRIV_ROWS = [("FUSE_OPT_FEATURE_OVR", 0x0082_03F0), ("FUSE_VER", 0x0082_4140)]
ADA_ROWS = [
    ("WPR_PLM", 0x001F_A7C4),
    ("WPR_CFG_PLM", 0x001F_A7CC),
    ("FBPA_PLM", 0x009A_0148),
]
AD1X_ROWS = [
    ("AD1X_CYA", 0x0008_8724),
    ("AD1X_CFG", 0x0008_8DCC),
    ("AD1X_XVE_PLM", 0x0008_8FF4),
    ("AD1X_BAR1_CAP_MIRROR", 0x0008_8BBC),
]
# Ada fuse-controller / TPC-disable block (ssdiag 0.6.4, KohakUnlock #16):
# badf on non-Ada dies is expected and is data.
ADA_FUSE_ROWS = [
    ("FUSE_CTRL", 0x0082_0000),
    ("FUSE_ADDR", 0x0082_0004),
    ("FUSE_REG_50", 0x0082_0050),
    ("FUSE_REG_54", 0x0082_0054),
    ("FUSE_DEBUGCTRL", 0x0082_0060),
    ("DISABLE_FUSE_PROG", 0x0082_007C),
    ("OPT_GPC_DISABLE", 0x0082_0350),
    ("OPT_GPC_DEFECTIVE", 0x0082_05C4),
    ("CTRL_OPT_9C8", 0x0082_09C8),
]
# Per-GPC TPC floorsweep (open question #13). STATUS 0x820c38+4g is the
# effective fused mask (bit n = TPC n of GPC g), CTRL 0x820838+4g the
# writable override - the pair nvgpu drives in tpc_gv11b.c (write, then poll
# STATUS until equal), so the semantics are driver-sourced. The two banks are
# printed raw: 0x820350/0x8205c4 are documented GPC-level masks, the per-GPC
# assignment inside the banks is still probe-derived (KohakUnlock#16).
TPC_CTRL_BASE = 0x0082_0838
TPC_STATUS_BASE = 0x0082_0C38
TPC_BANK_A = 0x0082_03A0
TPC_BANK_B = 0x0082_05C0
OPT_GPC_DISABLE = 0x0082_0350
OPT_GPC_DEFECTIVE = 0x0082_05C4
TPC_MAX_GPC = 8
# ssdiag 0.9.0 parity: die layout tables (PMC_BOOT_0 bits [31:20]).
# widths[g] = physical TPC count of GPC g; every TPC is 2 SM.
TURING_DIES = [
    {"name": "TU102", "die_id": 0x162, "family": "turing", "widths": (6,) * 6},
    {"name": "TU104", "die_id": 0x164, "family": "turing", "widths": (4,) * 6},
    {"name": "TU106", "die_id": 0x166, "family": "turing", "widths": (6,) * 3},
    {"name": "TU116", "die_id": 0x168, "family": "turing", "widths": (4,) * 3},
    {"name": "TU117", "die_id": 0x167, "family": "turing", "widths": (4,) * 2},
]
AMPERE_DIES = [
    {"name": "GA100", "die_id": 0x170, "family": "ampere", "widths": (8,) * 8},
    {"name": "GA102", "die_id": 0xB72, "family": "ampere", "widths": (6,) * 7},
    {"name": "GA103", "die_id": 0xB73, "family": "ampere", "widths": (5,) * 6},
    {"name": "GA104", "die_id": 0xB74, "family": "ampere", "widths": (4,) * 6},
    {"name": "GA106", "die_id": 0xB76, "family": "ampere", "widths": (5,) * 3},
    {"name": "GA107", "die_id": 0xB77, "family": "ampere", "widths": (5,) * 2},
]
ADA_DIES = [
    {"name": "AD102", "die_id": 0x192, "family": "ada", "widths": (6,) * 12},
    {"name": "AD103", "die_id": 0x193, "family": "ada",
     "widths": (6, 6, 6, 4, 6, 6, 6)},
    {"name": "AD104", "die_id": 0x194, "family": "ada", "widths": (6,) * 5},
    {"name": "AD106", "die_id": 0x196, "family": "ada", "widths": (6,) * 3},
    {"name": "AD107", "die_id": 0x197, "family": "ada", "widths": (4,) * 3},
]
# Hopper GH100: 8 GPC x 9 TPC x 2 SM = 72 TPC / 144 SM full die. Field
# anchors from the 2026-12-28 H200 10de:2335 scan: PMC_BOOT_0=0x180000a1
# (die 0x180), PTOP 0x22430=8 GPC, 0x22434=9 TPC/GPC, GR_TOPO=0x180c0008.
HOPPER_DIES = [
    {"name": "GH100", "die_id": 0x180, "family": "hopper", "widths": (9,) * 8},
]
# Blackwell consumer GB20x (RTX 50-series): 2 SM/TPC. GB202=0x1B2
# (12 GPC x 8 TPC = 96 TPC / 192 SM; RM-dump form 0x211 normalized to
# 0x1B2); GB203=0x1B3 (7 x 6 = 42/84); GB205=0x1B5 (5 x 5 = 25/50);
# GB206=0x1B6 (3 x 6 = 18/36); GB207=0x1B7 (2 x 5 = 10/20).
BLACKWELL_DIES = [
    {"name": "GB202", "die_id": 0x1B2, "family": "blackwell", "widths": (8,) * 12},
    {"name": "GB203", "die_id": 0x1B3, "family": "blackwell", "widths": (6,) * 7},
    {"name": "GB205", "die_id": 0x1B5, "family": "blackwell", "widths": (5,) * 5},
    {"name": "GB206", "die_id": 0x1B6, "family": "blackwell", "widths": (6,) * 3},
    {"name": "GB207", "die_id": 0x1B7, "family": "blackwell", "widths": (5,) * 2},
]
# GA100/GA10x per-GPC TPC defect words and CP shadows (8 slots; GPC0..6 shared
# with Ada, GPC7 is the GA100 pair at 0x820B80/0x820B88). Ada dies use the
# relocated 12-slot tables below instead.
AMPADA_TPC_DEFECTIVE = [
    0x0082_05C8, 0x0082_0508, 0x0082_050C, 0x0082_0514,
    0x0082_0564, 0x0082_05AC, 0x0082_0B84, 0x0082_0B80,
]
AMPADA_TPC_DISABLE_CP = [
    0x0082_0230, 0x0082_0504, 0x0082_05F4, 0x0082_05A0,
    0x0082_04C4, 0x0082_04CC, 0x0082_0B8C, 0x0082_0B88,
]
# Ada (AD10x) per-GPC TPC fuse tables - 12 slots. GPC0..6 share the
# GA100/GA10x DEF/CP entries; GPC7..11 come from binulahi/ad102-fuse-map and
# are independently cross-checked against nvmmonkey/ad102-fuse-map public
# dumps (STATUS == DISABLE | RECONF closes 12/12 GPCs; GPC10 DEF/CP nonzero on
# 4090 81ca, GPC11 DISABLE+DEF/CP on 2689 addc/d245, GPC8/9 DISABLE 0x820780/84
# confirmed on whole-cut 37c3).
ADA_TPC_DEFECTIVE = [
    0x0082_05C8, 0x0082_0508, 0x0082_050C, 0x0082_0514,
    0x0082_0564, 0x0082_05AC, 0x0082_0B84, 0x0082_10A0,
    0x0082_10A4, 0x0082_10A8, 0x0082_10AC, 0x0082_10B0,
]
ADA_TPC_DISABLE_CP = [
    0x0082_0230, 0x0082_0504, 0x0082_05F4, 0x0082_05A0,
    0x0082_04C4, 0x0082_04CC, 0x0082_0B8C, 0x0082_1260,
    0x0082_1264, 0x0082_1268, 0x0082_126C, 0x0082_1270,
]
ADA_TPC_RECONFIG = [
    0x0082_0788, 0x0082_078C, 0x0082_0790, 0x0082_0794,
    0x0082_0798, 0x0082_079C, 0x0082_0B94, 0x0082_1218,
    0x0082_121C, 0x0082_1238, 0x0082_123C, 0x0082_125C,
]
ADA_TPC_DISABLE = [
    0x0082_0760, 0x0082_0764, 0x0082_0768, 0x0082_076C,
    0x0082_0770, 0x0082_0774, 0x0082_0778, 0x0082_077C,
    0x0082_0780, 0x0082_0784, 0x0082_0BA0, 0x0082_0BA4,
]
# Turing per-GPC TPC defect words and CP shadows (the -0x7FF000 bank;
# calibrated on TU106 and mirrored from ssdiag's Turing tables).
TURING_TPC_DEFECTIVE = [
    0x0002_15C8, 0x0002_1508, 0x0002_150C,
    0x0002_1514, 0x0002_1564, 0x0002_15AC,
]
TURING_TPC_DISABLE_CP = [
    0x0002_1230, 0x0002_1504, 0x0002_15F4,
    0x0002_15A0, 0x0002_14C4, 0x0002_14CC,
]
TURING_EN_SW_OVERRIDE = 0x0002_1040
AMPADA_EN_SW_OVERRIDE = 0x0082_0040
PTOP_FS_STATUS = 0x0002_2470
PLM_SURVEY = [
    0x0082_00D0, 0x0082_00D4, 0x0082_00D8, 0x0082_00DC, 0x0082_00E0, 0x0082_00E4,
    0x0082_00E8, 0x0082_00EC, 0x0082_00F0, 0x0082_00F4, 0x0082_00FC,
    0x0082_3800, 0x0082_3804, 0x0082_3B00,
    0x009A_0008, 0x009A_000C, 0x009A_0148, 0x009A_014C, 0x009A_0168, 0x009A_03F0,
    0x009A_0554, 0x009A_0BFC,
    0x0010_0B10, 0x0010_0B38, 0x0010_0B84, 0x0010_0B9C,
]
AMPADA_SWEEP = [
    0x0082_3800, 0x0082_3808, 0x0082_380C, 0x0082_3810, 0x0082_3814, 0x0082_3824,
    0x0082_3828, 0x0082_382C, 0x0082_3B00,
]
# PCIe link block (ssdiag field round 3 union: cmp50hx patch04 + cmpunlocker
# 0007 + gpu-unlock-bar1 + AD102 L2 research). XVE shadow base 0x88000.
PCIE_LINK_ROWS = [
    ("LNKCAP", 0x0008_8084),
    ("LNKCTL_LNKSTA", 0x0008_8088),
    ("LNKCAP2", 0x0008_80A4),
    ("LNKCTL2_LNKSTA2", 0x0008_80A8),
    ("PRIV_MISC_1", 0x0008_841C),
    ("VSEC_DEVICE", 0x0008_860C),
    ("VSEC_HIERARCHY", 0x0008_8610),
    ("XVE_OVR_LTSSM", 0x0008_872C),
    ("XVE_B_PLM", 0x0008_8AB4),
    ("XVE_D0_PLM", 0x0008_8FE8),
    ("XVE_D4_PLM", 0x0008_8FEC),
    ("XVE_D8_PLM", 0x0008_8FF0),
    ("XVE_C_PLM", 0x0008_8FF8),
    ("LINK_CONFIG_0", 0x0008_C040),
    ("PL_LINK_RATE", 0x0008_C1C0),
    ("CYA_0_DISG2", 0x0008_C2C0),
]
# XP3G fuse-override block: the Gen2 capability layer - XP3G_PLM0 must read
# OPEN before any policy write can land.
XP3G_ROWS = [
    ("XP3G_STATUS0", 0x0008_E100),
    ("XP3G_STATUS3", 0x0008_E10C),
    ("XP3G_OVR0", 0x0008_E110),
    ("XP3G_OVR3", 0x0008_E11C),
    ("XP3G_VAL0", 0x0008_E120),
    ("XP3G_VAL3", 0x0008_E12C),
    ("XP3G_PLM0", 0x0008_E1B0),
    ("XP3G_PLM4", 0x0008_E1B4),
    ("XP3G_PLM8", 0x0008_E1B8),
    ("XP3G_PLMC", 0x0008_E1BC),
]
# Fuse/OPT region union: the Gen2 fuse wall, the GPC-disable shadow, the
# AD102 L2 disable-mask layer (effective = fuse layer | SW mask).
OPT_FUSE_ROWS = [
    ("OPT_GPC_DISABLE", 0x0082_0350),
    ("OPT_MAGIC", 0x0082_0520),
    ("OPT_GEN23", 0x0082_057C),
    ("OPT_GEN3", 0x0082_0580),
    ("L2_CANDIDATE", 0x0082_1200),
    ("L2_SW_MASK", 0x0082_2080),
    ("L2_EFF_MASK", 0x0082_2900),
]
# cmpunlocker PR#55's GA100 per-GPC SM override/status banks. On 20-40
# series expect badf - the existence/nonexistence answer per die, read-only.
# Round 6 (JeusChrit 11-21): OVR role in `RECONF & ~OVR` = 0x820a40+4g
# (cmpunlocker PR#55/#58), NOT the CTRL 0x820838 pair; AD102/AD103 6-page
# dumps show a live decoded island 0x820a40..0x820abc (32 words, zero)
# between badf5040 strips - sweep the full region so boundaries map per die.
GA100_SM_OVR_BASE = 0x0082_0A00
GA100_SM_OVR_ISLAND = 0x0082_0A40
GA100_SM_OVR_REGION_WORDS = 72  # 0x820a00..0x820b1c inclusive
GA100_SM_STATUS_BASE = 0x0082_0C38
# #237 round 6: OBJFUSE +0x248 companion words (0x557bd4, dispatched on
# fbp) - all 0 on the AD103 capture; swept so cut-L2 captures classify them.
OBJFUSE_248_ROWS = (
    ("OBJ248_821224", 0x0082_1224),
    ("OBJ248_FBP0", 0x0082_20C0),
    ("OBJ248_FBP1", 0x0082_20C4),
    ("OBJ248_FBP2", 0x0082_2100),
    ("OBJ248_FBP3", 0x0082_2104),
    ("OBJ248_FBP4", 0x0082_2108),
    ("OBJ248_FBP5", 0x0082_210C),
)
GA100_GPCS = 8

# ---------------------------------------------------------------------------
# GA100 VFI dictionary round (ssdiag 0.7.4 parity; docs/reading-notes.md
# "GA100 电压故障注入（VFI）考据" 2026-11-11). kate-land/ga100vfi published
# the GA100 fuse-controller map; 0x8203f0 and the SM_SPEED_SELECT offsets are
# identical across GA100/TU106/GB20x documentations, so the dictionary is a
# Rosetta probe. Bank-base split measured 2026-11-11: GA10x/AD10x/GB20x decode
# option VALUES at 0x820xxx, Turing's real bank sits at -0x7FF000 (0x021xxx,
# open-questions #13) while 0x820xxx on Turing is a control-agreeing surface
# with empty option slots. badf5040 = "PL0-blocked" both for words behind a
# PLM AND for cross-block absence (the filter precedes decode) - existence
# evidence is only the in-block plain/badf interleaving. NV_FUSE_OPT_ prefix
# dropped throughout.
GA100_FUSECTL_ROWS = [
    ("FUSECTRL", 0x0082_0000),
    ("FUSEADDR", 0x0082_0004),
    ("EN_SW_OVERRIDE", 0x0082_0040),
    ("FUSEDEBUG", 0x0082_0060),
    ("CRC_STATUS", 0x0082_0070),
    ("ENABLE_FUSE_PROG_STAT", 0x0082_0078),
    ("DISABLE_FUSE_PROG_STAT", 0x0082_007C),
    ("DISABLE_SW_OVR_STAT", 0x0082_0084),
    ("FUSEWDATA_PLM", 0x0082_00F4),
    ("FUSECTRL_PLM", 0x0082_00F8),
    ("FUSEOPT_PLM", 0x0082_00FC),
    ("RING_GLOBAL_CTL", 0x0012_0060),
    ("RING_RESET_PLM", 0x0012_00A0),
]
GA100_SEC_ALIAS_ROWS = [
    ("DEBUG_FEAT_SW_OVR_EN", 0x0082_0148),
    ("IST_DEBUG_FA", 0x0082_0158),
    ("PRIV_SEC_EN", 0x0082_0434),
    ("SECURE_PRI_SRC_ISO_EN", 0x0082_0410),
    ("PRIVKEY_ACC_DIS", 0x0082_0324),
    # FEATURE_FUSES_OVR_DIS (0x8203f0) not listed: already probed as
    # PRIV_ROWS FUSE_OPT_FEATURE_OVR - used to print twice (#237 round 4).
    ("SFK_ACC_DIS", 0x0082_05A8),
    ("SECURE_PMU_DEBUG_DIS", 0x0082_0640),
    ("SECURE_SECENG_DEBUG_DIS", 0x0082_063C),
    ("SECURE_NVDEC_DEBUG_DIS", 0x0082_0644),
    ("SECURE_MINION_DEBUG_DIS", 0x0082_06FC),
    ("SECURE_GSP_DEBUG_DIS", 0x0082_074C),
    ("HDCP_RAM_ACCESS_DIS", 0x0082_07F4),
    ("DEBUG_SW_OVR_EN", 0x0082_0E20),
    ("XV2CLK_RETIME_DIS", 0x0082_1064),
    ("SECURE_FUSE_RESENSE_DIS", 0x0082_1058),
    ("SECURED_BURN_FEAT_EN", 0x0082_1108),
    ("SECURE_XUSB_DEBUG_DIS", 0x0082_0B98),
    ("SECURE_FUSE_WDATA_WR_SEC", 0x0082_048C),
    ("DEVID_SW_OVR_DIS", 0x0082_0584),
]
GA100_SPEED_SEL_ROWS = [
    ("SM_SPEED_SELECT_DP", 0x0082_0224),
    ("SM_SPEED_SELECT_FFMA", 0x0082_059C),
    ("SM_SPEED_SELECT_FMLA16", 0x0082_07D4),
    ("SM_SPEED_SELECT_FMLA32", 0x0082_07D8),
    ("SM_SPEED_SELECT_IMLA0", 0x0082_07DC),
    ("SM_SPEED_SELECT_IMLA1", 0x0082_07E0),
    ("SM_SPEED_SELECT_IMLA2", 0x0082_07E4),
    ("SM_SPEED_SELECT_IMLA3", 0x0082_07E8),
    ("SM_SPEED_SELECT_IMLA4", 0x0082_07EC),
]
GA100_STATUS_OPT_ROWS = [
    ("STAT_HALF_FBPA", 0x0082_0C00),
    ("STAT_DISPLAY", 0x0082_0C04),
    ("STAT_DISP_HEAD", 0x0082_0C08),
    ("STAT_NVJPG", 0x0082_0C0C),
    ("STAT_HALF_LTC", 0x0082_0C10),
    ("STAT_FBIO", 0x0082_0C14),
    ("STAT_FBPA", 0x0082_0C18),
    ("STAT_GPC", 0x0082_0C1C),
    ("STAT_PERLINK", 0x0082_0C20),
    ("STAT_NVDEC", 0x0082_0C24),
    ("STAT_SEC", 0x0082_0C28),
    ("STAT_PCIE_LANE", 0x0082_0C2C),
    ("STAT_SPARE_FS", 0x0082_0C30),
    ("STAT_FB_CONFIG", 0x0082_0C34),
    ("STAT_FBP", 0x0082_0D38),
    ("STAT_NVENC", 0x0082_0D68),
    ("STAT_GC6_ISLAND", 0x0082_0D6C),
    ("STAT_NVLINK", 0x0082_0DB8),
    ("STAT_SYS_PIPE", 0x0082_0E30),
    ("STAT_OFA", 0x0082_0E34),
]
GA100_PES_STATUS_BASE = 0x0082_0DBC
GA100_ROP_L2_STATUS_BASE = 0x0082_0D70
GA100_TPC_STATUS_BASE = 0x0082_0C38

# Issue #237 round (595.44.15-sourced): AD102-class arrays run gpc=0..11;
# Ada RECONFIG RAM + per-GPC ROP; clock trims; override pairs; PLM bits;
# GB20x HAL 67-71 PES/OFA relocation.
AD10X_ROP_PER_GPC_BASE = 0x0082_2880
AD10X_TPC_RECONFIG_BASE = 0x0082_2800
CLK_VF_SPEEDO_TRIMS = [0x0082_13A0, 0x0082_13A4, 0x0082_13A8, 0x0082_13AC, 0x0082_13B0, 0x0082_13B4, 0x0082_13B8]
VBIOS_OVR_PAIR_REGIONS = [(0x0082_2148, 23), (0x0082_2300, 41)]
PLM_PL0_WE = 0x0082_00F8  # bit4 = PL0 write enable
PLM_PL2_WE = [0x0082_3B24, 0x0082_3B28]  # bit6 = PL2 write enable
GB20X_PES_STATUS_BASE = 0x0082_2A78
GB20X_OFA_DISABLE = 0x0082_2A68
# #237 round 3: the 4090 L2-slice cut is FLAT BAR0 - per-LTC 4-bit LTS mask
# (~(val>>10)) & 0xf at NV_LTC_PRI_BASE 0x00140000 + 0x2000*K; broadcast
# 0x0017e02c (NV_PLTCG_LTCS). Boot-static (no writers in app01/07/08/GSP).
LTS_LTC0_SLICE = 0x0014_002C
LTS_LTC_STRIDE = 0x2000
LTS_LTC_SLOTS = 12
LTS_BROADCAST = 0x0017_E02C

# #237 round 4 (2026-11-20, AD102 4090 first live LTS readout): the per-FBP
# L2 arrays on Ada are the (LTC[2f+1]<<4)|LTC[2f] packing of the per-LTC RAW
# disable nibbles (bits[13:10] as stored, NOT complemented) - the 4090 proves
# the identity (nibbles 1/8/2/4... pack to 0x81/0x42/0x24/0x18 = the words at
# 0x821200/0x822900). sw/eff sit +0x880 apart (the Page-2 rule, same as
# per-GPC ROP 0x822000 -> 0x822880). GA100 dict's 0x8202c4/0x8205e8 moved.
AD10X_L2_CAND_FBP = 0x0082_1200  # OPT_ROP_L2_DISABLE_FBP[0..5] (stage-1 fuse)
AD10X_L2_SW_FBP = 0x0082_2080  # CTRL_OPT_ROP_L2_FBP[0..5] (RPR 37-42, OBJFUSE +0x228)
AD10X_L2_EFF_FBP = 0x0082_2900  # STATUS_OPT_ROP_L2_FBP[0..5] (OBJFUSE +0x270)
# Round-5 solve (was mislabeled the OPT_ROP_L2_DEFECTIVE_FBP hunt): the
# nonzero core 0x8211e8..0x8211fc is per-FBPA memory/PHY trim fuse data -
# app08 consumer copy (PC 0x3e00..0x3ffb) merges into NV_PFB_FBPA_n + 0x3d50.
# Word counts scale 0/2/4 with populated FBPAs (per-card data, not floorsweep);
# the 4090's six words f1/20/00/10/e1/10 are the AD102 reference row.
# DEFective-FBP hunting returns to OBJFUSE +0x248 only.
AD10X_FBPA_TRIM_BASE = 0x0082_11C0
AD10X_FBPA_TRIM_WORDS = 33
# app08 0x6ae4 SOURCE tables (what it would write if the four gates pass).
APP08_SRC_A_BASE = 0x0082_1480
APP08_SRC_A_WORDS = 66  # 0x821480..0x821584 inclusive, the reporter's stated end
APP08_SRC_B_BASE = 0x0082_2A48
APP08_SRC_B_WORDS = 128  # 0x822a48..0x822c44 inclusive
# Helper 0x944c inputs: pass iff (q1&1)!=0 || (q5&1)==0. Retail q1=0, q5=1
# -> BLOCK unless overridden.
APP08_GATE_Q1 = 0x0082_03F4
APP08_GATE_Q5 = 0x0082_04E4
# app08 65b1..6647 copies 0x12006c low 5 bits (active LTC count) into both
# broadcast words; GSP MemorySystem +0x740/+0x638 also touch 0x17e27c bits[4:0].
LTS_BCAST_LOW = 0x0017_E000
LTS_BCAST_HIGH = 0x0017_E27C
RING_LTC_COUNT = 0x0012_006C


def lts_disable_nibble(v):
    """RAW disable nibble bits[13:10] as stored (complement = active mask)."""
    return (v >> 10) & 0xF


def l2_pack_fbp(nibs):
    return [(nibs[2 * f + 1] << 4) | nibs[2 * f] for f in range(len(nibs) // 2)]


def l2_pred_fbps(ltc_fbp, ltc_nibble):
    """#237 round 12 (JeusChrit, MemorySystem +0x940): the per-FBP slot
    nibbles are NOT LTC[2f+1]<<4 | LTC[2f] - a single active-LTC index K
    walks the FBPs and advances only on ENABLED bits of LTC_FBP[fbp]
    (0x820d70+4f); a disabled slot contributes nibble 0xf and consumes no
    LTC. The 4050L half-FBP capture (LTC_FBP=[0x02,0x00,0x03,0x03,0x03,0x03],
    LTC[0..2] clean) predicts 0xf0/0x00/0xff/... - matching cand=eff where
    the old fixed-index form printed pred=0x00 !=pack(0xf0). None per FBP
    when an enabled slot's LTC read is badf (or LTC_FBP itself unreadable)."""
    k = 0
    out = [None] * 6
    for f, fbp in enumerate(ltc_fbp):
        if badf_bucket(fbp) is not None:
            continue
        nibs = [0xF, 0xF]
        ok = True
        for j in range(2):
            if (fbp >> j) & 1 == 0:
                n = ltc_nibble(k)
                if n is None:
                    ok = False
                    break
                nibs[j] = n
                k += 1
        if ok:
            out[f] = l2_pack_fbp(nibs)[0]
    return out


def iff_decode(v):
    """IFF_RECORD (0x820050) row range: START[11:0], inclusive LAST[27:16].

    ff-tools documented 9-bit fields [8:0]/[24:16] for the 512-row GA100;
    consumer dies widen them (10-bit covered 575/831-row parts) and GB20x
    needs 12-bit: 0x0459043b = rows 1083..1113. Mask 0xfff on both halves
    on every die (ssdiag 0.8.24).
    """
    return (v & 0xFFF, (v >> 16) & 0xFFF)

# Mirror probe: 16 representative words x {0x820xxx, -0x800000, -0x7FF000}.
# mirror == primary -> bit-23 alias; mirror badf while primary is plain ->
# 0x820xxx exclusive; different plain values in two columns -> two live banks.
# On GA10x the -0x7FF000 column is the control (expected badf).
# Coverage-completion round (2026-11-12, same pinned surface): the repo's
# option map holds 672 words; these add the segmentation carriers - the
# fuse-side _DISABLE/_DEFECTIVE pairs, the _CP shadow family (volatile
# floorsweep-reversal candidates, GA100 170hx-rir-tool precedent), TPC
# per-GPC disable/reconfig/defective words and PCIE devid/magic. Excluded:
# ~550 GA100-specific blocks (XUSB/AZA/ADCS/clocks/Tegra legacy/FPF spares).
# HALF_FBPA/HALF_LTC are _ENABLE polarity (1=on).
GA100_OPT_DIS_ROWS = [
    ("FBIO_DISABLE", 0x0082_036C),
    ("FBIO_DEFECTIVE", 0x0082_05D4),
    ("FBPA_DISABLE", 0x0082_0368),
    ("FBPA_DEFECTIVE", 0x0082_05D0),
    ("FBP_DISABLE", 0x0082_0364),
    ("FBP_DEFECTIVE", 0x0082_05CC),
    ("PES_DISABLE", 0x0082_0690),
    ("PES_DEFECTIVE", 0x0082_0698),
    ("ROP_L2_DISABLE", 0x0082_02C4),
    ("ROP_L2_DEFECTIVE", 0x0082_05E8),
    ("NVDEC_DISABLE", 0x0082_0378),
    ("NVDEC_DEFECTIVE", 0x0082_05E0),
    ("NVENC_DISABLE", 0x0082_0414),
    ("NVENC_DEFECTIVE", 0x0082_05DC),
    ("NVJPG_DISABLE", 0x0082_0370),
    ("NVJPG_DEFECTIVE", 0x0082_05BC),
    ("OFA_DISABLE", 0x0082_02D8),
    ("OFA_DEFECTIVE", 0x0082_02F0),
    ("NVLINK_DISABLE", 0x0082_0684),
    ("NVLINK_DEFECTIVE", 0x0082_068C),
    ("SYS_PIPE_DISABLE", 0x0082_03A4),
    ("SYS_PIPE_DEFECTIVE", 0x0082_03AC),
    ("DISPLAY_DISABLE", 0x0082_037C),
    ("DISPLAY_DEFECTIVE", 0x0082_05D8),
    ("DISP_HEAD_DISABLE", 0x0082_0418),
    ("PCIE_LANE_DISABLE", 0x0082_0394),
    ("PCIE_LANE_DEFECTIVE", 0x0082_05E4),
    ("PERLINK_DISABLE", 0x0082_07F0),
    ("SEC_DISABLE", 0x0082_04FC),
    ("GC6_ISLAND_DISABLE", 0x0082_0568),
    ("HALF_FBPA_ENABLE", 0x0082_049C),
    ("HALF_LTC_ENABLE", 0x0082_060C),
    ("FB_CONFIG", 0x0082_0328),
    ("GEN3_SPEED_DISABLE", 0x0082_0250),
    ("OPT_PCIE_BOOT_GEN23_DISABLE", 0x0082_057C),
    ("OPT_PCIE_BOOT_GEN3_DISABLE", 0x0082_0580),
]
GA100_DEVID_ROWS = [
    ("PCIE_DEVIDA", 0x0082_04D8),
    ("PCIE_DEVIDB", 0x0082_056C),
    ("PCIE_MAGIC_A", 0x0082_0558),
    ("PCIE_MAGIC_B", 0x0082_0518),
    ("PCIE_MAGIC_C", 0x0082_051C),
    ("PCIE_MAGIC_D", 0x0082_0520),
]
# GA100: DISABLE contiguous 0x820760+4g, RECONFIG contiguous 0x820788+4g.
# Ada uses ADA_TPC_DISABLE/ADA_TPC_RECONFIG instead (GPC6..11 relocated).
GA100_TPC_DISABLE_BASE = 0x0082_0760
GA100_TPC_RECONFIG_BASE = 0x0082_0788
GA100_TPC_DEF_ROWS = [
    ("TPC_GPC0_DEFECTIVE", 0x0082_05C8),
    ("TPC_GPC1_DEFECTIVE", 0x0082_0508),
    ("TPC_GPC2_DEFECTIVE", 0x0082_050C),
    ("TPC_GPC3_DEFECTIVE", 0x0082_0514),
    ("TPC_GPC4_DEFECTIVE", 0x0082_0564),
    ("TPC_GPC5_DEFECTIVE", 0x0082_05AC),
    ("TPC_GPC6_DEFECTIVE", 0x0082_0B84),
    ("TPC_GPC7_DEFECTIVE", 0x0082_0B80),
]
# The _CP shadow family (24 on GA100): soft-disable copies behind
# EN_SW_OVERRIDE - the volatile floorsweep-reversal candidates (OQ#13).
GA100_CP_ROWS = [
    ("FBP_DISABLE_CP", 0x0082_0234),
    ("GPC_DISABLE_CP", 0x0082_022C),
    ("TPC_GPC0_DISABLE_CP", 0x0082_0230),
    ("TPC_GPC1_DISABLE_CP", 0x0082_0504),
    ("TPC_GPC2_DISABLE_CP", 0x0082_05F4),
    ("TPC_GPC3_DISABLE_CP", 0x0082_05A0),
    ("TPC_GPC4_DISABLE_CP", 0x0082_04C4),
    ("TPC_GPC5_DISABLE_CP", 0x0082_04CC),
    ("TPC_GPC6_DISABLE_CP", 0x0082_0B8C),
    ("TPC_GPC7_DISABLE_CP", 0x0082_0B88),
    ("FBIO_DISABLE_CP", 0x0082_0460),
    ("FBPA_DISABLE_CP", 0x0082_0454),
    ("NVDEC_DISABLE_CP", 0x0082_0458),
    ("NVENC_DISABLE_CP", 0x0082_045C),
    ("NVJPG_DISABLE_CP", 0x0082_0488),
    ("ROP_L2_DISABLE_CP", 0x0082_02E4),
    ("OFA_DISABLE_CP", 0x0082_02EC),
    ("PCIE_LANE_DISABLE_CP", 0x0082_0248),
    ("DISPLAY_DISABLE_CP", 0x0082_024C),
    ("DISP_HEAD_DISABLE_CP", 0x0082_0450),
    ("SYS_PIPE_DISABLE_CP", 0x0082_03A8),
    ("PES_DISABLE_CP", 0x0082_0694),
    ("NVLINK_DISABLE_CP", 0x0082_0688),
    ("FB_CONFIG_CP_ANCHOR", 0x0082_0328),
]
GA100_MIRROR_WORDS = [
    ("FUSECTRL", 0x0082_0000),
    ("EN_SW_OVERRIDE", 0x0082_0040),
    ("FUSEDEBUG", 0x0082_0060),
    ("CRC_STATUS", 0x0082_0070),
    ("FUSEWDATA_PLM", 0x0082_00F4),
    ("FUSECTRL_PLM", 0x0082_00F8),
    ("FUSEOPT_PLM", 0x0082_00FC),
    ("DEBUG_FEAT_SW_OVR_EN", 0x0082_0148),
    ("SM_SPEED_SELECT_DP", 0x0082_0224),
    ("PRIVKEY_ACC_DIS", 0x0082_0324),
    ("OPT_GPC_DISABLE", 0x0082_0350),
    ("WDATA_WR_SECURE", 0x0082_048C),
    ("OPT_GPC_DEFECTIVE", 0x0082_05C4),
    ("STAT_GPC", 0x0082_0C1C),
    ("STAT_TPC_GPC0", 0x0082_0C38),
    ("SBFE", 0x0082_1108),
]


def select_matches_device_id(selector, device_id):
    """Match --select against a sysfs device id (e.g. 0x2704): substring or
    vendor:device shorthand (10de:2704; find_gpus already restricts the
    vendor to 0x10de, so only that vendor shorthand is accepted)."""
    sel = selector.strip().upper()
    dev = device_id.strip().upper()
    if not sel:
        return False
    if sel in dev:
        return True
    if ':' not in sel:
        return False
    ven, d = sel.split(':', 1)
    if ven != "10DE" or len(d) != 4 or any(c not in "0123456789ABCDEF" for c in d):
        return False
    try:
        return int(dev, 16) == int(d, 16)
    except ValueError:
        return False


def bdf_filter_matches(full_bdf, wanted):
    """Match a sysfs full BDF against --bdf; reject bare function ids.

    Accepts a normalized full BDF (0000:01:00.0) or a suffix at a colon
    boundary (01:00.0 -> :01:00.0). A bare busfn such as 00.0 has no colon
    and is rejected instead of matching every GPU ending in :00.0.
    """
    full = full_bdf.strip().lower()
    want = wanted.strip().lower()
    if ":" not in want:
        raise ValueError(
            f"--bdf {wanted!r} lacks ':' - use bus:device.function "
            "(e.g. 01:00.0) or domain:bus:device.function (0000:01:00.0)")
    return full == want or full.endswith(":" + want)


def find_gpus():
    out = []
    root = "/sys/bus/pci/devices"
    for bdf in sorted(os.listdir(root)):
        p = os.path.join(root, bdf)
        try:
            vendor = open(os.path.join(p, "vendor")).read().strip()
            cls = open(os.path.join(p, "class")).read().strip()
        except OSError:
            continue
        if vendor != "0x10de" or not cls.startswith("0x03"):
            continue
        # function 0 only (the GPU, not its audio/USB-C companions)
        if ".0" not in bdf and "0000:" in bdf and not bdf[-2] == ".":
            continue
        out.append((bdf, p))
    return out


# ---------------------------------------------------------------- inventory
# The unelevated hardware snapshot twin of ssdiag 0.7.0 --inventory (same
# KEY: line prefixes, so tools/collect_compat.py ingests both identically):
# sysfs + DMI + /proc + nvidia-smi reads only, never root, never a write.
# Serial-number DMI files are deliberately not opened.

INVENTORY_FAMILIES = [
    ((0x2600, 0x28FF), "ad10x (Ada)"),
    ((0x2400, 0x25FF), "ga10x (Ampere GA103/104/106/107)"),
    ((0x2200, 0x223F), "ga102 (Ampere)"),
    ((0x1E02, 0x1F80), "tu10x (Turing)"),
    ((0x1F81, 0x1FFF), "tu11x (Turing TU116/117)"),
    ((0x2182, 0x21D1), "tu11x (Turing TU116/117)"),
]


# Recognized but read-only / out-of-scope device-id families. Kept separate
# from INVENTORY_FAMILIES so the IN-SCOPE verdict keeps meaning "unlock
# transaction family".
OUT_OF_SCOPE_FAMILIES = [
    ((0x1D80, 0x1DFF), "volta (GV100 TITAN V/V100)"),
    ((0x2300, 0x23FF), "hopper (GH100 H100/H200)"),
]


def family_verdict_by_devid(devid):
    for (lo, hi), name in INVENTORY_FAMILIES:
        if lo <= devid <= hi:
            return name, True
    for (lo, hi), name in OUT_OF_SCOPE_FAMILIES:
        if lo <= devid <= hi:
            return name, False
    return "outside the tu10x/ga10x/ad10x families", False


def _read(path):
    try:
        with open(path) as f:
            return f.read().strip()
    except OSError:
        return ""


def _norm_pci_bdf(bdf):
    """Normalize nvidia-smi (00000000:0A:00.0) and sysfs (0000:0a:00.0) BDFs."""
    parts = bdf.strip().lower().split(":")
    if len(parts) == 3:
        try:
            return f"{int(parts[0], 16):04x}:{parts[1]}:{parts[2]}"
        except ValueError:
            pass
    return bdf.strip().lower()


def _nvidia_smi(query):
    """Best-effort nvidia-smi CSV query -> list of row lists (no raise)."""
    try:
        out = subprocess.run(
            ["nvidia-smi", f"--query-gpu={query}", "--format=csv,noheader"],
            capture_output=True, text=True, timeout=30)
        if out.returncode != 0:
            return []
        return [r.split(",") for r in out.stdout.strip().splitlines() if r.strip()]
    except (OSError, subprocess.TimeoutExpired):
        return []


def _gsp_runtime():
    """aggregate GSP state, fail-closed semantics like make-usbroot.sh gsp_state"""
    try:
        q = subprocess.run(["nvidia-smi", "-q"], capture_output=True,
                           text=True, timeout=30)
        if q.returncode != 0:
            return "unknown"
    except (OSError, subprocess.TimeoutExpired):
        return "unknown"
    hits = [ln for ln in q.stdout.splitlines() if "GSP Firmware Version" in ln]
    if not hits:
        return "unknown"
    for ln in hits:
        val = ln.split(":", 1)[1].strip() if ":" in ln else ""
        if val.lower() in ("n/a", "na", ""):
            return "inactive"
    return "active"


def _cpu_topology_linux():
    """(cores, threads) from sysfs topology, best effort."""
    try:
        cpus = [d for d in os.listdir("/sys/devices/system/cpu")
                if d.startswith("cpu") and d[3:].isdigit()]
    except OSError:
        return None
    if not cpus:
        return None
    threads = len(cpus)
    pairs = set()
    for c in cpus:
        topo = f"/sys/devices/system/cpu/{c}/topology"
        core_id = _read(os.path.join(topo, "core_id"))
        phys_id = _read(os.path.join(topo, "physical_package_id"))
        if core_id:
            pairs.add((phys_id, core_id))
    cores = len(pairs) or threads
    return cores, threads


def _mem_total_mib():
    try:
        with open("/proc/meminfo") as f:
            for ln in f:
                if ln.startswith("MemTotal:"):
                    kb = int(ln.split()[1])
                    return (kb + 1023) // 1024
    except (OSError, ValueError):
        pass
    return None


def _ext_size_mib(ext):
    v = ext & 0x3FFF_FFFF
    if v == 0:
        return None
    if ext & 0x4000_0000:
        return v
    if v >= 512:
        return v
    if v // 1024 >= 512:
        return v // 1024
    return None


def _slot_size_mib(raw, ext):
    if raw == 0:
        return None
    if raw == 0x7FFF:
        return _ext_size_mib(ext) if ext is not None else None
    if raw >= 0x8000:
        return raw & 0x7FFF
    kib = raw
    legacy = kib if kib < 131_072 else kib // 1024
    v = _ext_size_mib(ext) if ext is not None else None
    if v is not None and v > legacy:
        return v
    return legacy


def _smbios_strings(data, start):
    out, cur = [], bytearray()
    i = start
    while i < len(data):
        b = data[i]
        i += 1
        if b == 0:
            if not cur:
                break
            out.append(cur.decode("latin1", "replace"))
            cur = bytearray()
        else:
            cur.append(b)
    return out


def _ram_summary_linux():
    """SMBIOS Type 16/17 parse of /sys/firmware/dmi/tables/DMI (no serials)."""
    slots = None
    out = []
    try:
        with open("/sys/firmware/dmi/tables/DMI", "rb") as f:
            data = f.read()
    except OSError:
        return None, out
    off = 0
    while off + 4 <= len(data):
        typ, ln = data[off], data[off + 1]
        if ln < 4 or off + ln > len(data):
            break
        if typ == 16 and ln >= 0x11:
            slots = int.from_bytes(data[off + 0x0D:off + 0x0F], "little")
        if typ == 17 and ln >= 0x17:
            shift = 1 if data[off + 0x0F] == 0 else 0
            ext_at = 0x1B + shift
            ext_raw = (int.from_bytes(data[off + ext_at:off + ext_at + 4], "little")
                       if ln >= ext_at + 4 else None)
            raw = int.from_bytes(data[off + 0x0C:off + 0x0E], "little")
            mib = _slot_size_mib(raw, ext_raw)
            if mib is not None:
                sp = (int.from_bytes(data[off + 0x14 + shift:off + 0x16 + shift], "little")
                      if ln >= 0x16 + shift else 0)
                cs = (int.from_bytes(data[off + 0x1F + shift:off + 0x21 + shift], "little")
                      if ln >= 0x21 + shift else 0)
                mt = cs if cs >= 200 else sp
                strs = _smbios_strings(data, off + ln)
                def s_at(pos):
                    idx = data[off + pos] if off + pos < len(data) else 0
                    return strs[idx - 1] if 0 < idx <= len(strs) else ""
                locator = s_at(0x0F + shift) or "?"
                man = s_at(0x16 + shift)
                part = s_at(0x19 + shift)
                line = f"RAM SLOT: {locator} {mib} MiB"
                if mt:
                    line += f" @ {mt} MT/s"
                tag = f"{man} {part}".strip()
                if tag:
                    line += f" ({tag})"
                out.append(line)
        p = off + ln
        nul = 0
        while p < len(data) and nul < 2:
            if data[p] == 0:
                nul += 1
            else:
                nul = 0
            p += 1
        off = p
    return slots, out


def _fmt_size_bytes(bytes_):
    mib = bytes_ >> 20
    if mib >= 1024:
        gib_x10 = (mib * 10) // 1024
        return f"{gib_x10 // 10}.{gib_x10 % 10} GiB"
    return f"{mib} MiB"


def _norm_guid(text):
    """Canonical lowercase 8-4-4-4-12 GUID text, or '' if not a GUID."""
    s = (text or "").strip()
    if s.startswith("{") and s.endswith("}"):
        s = s[1:-1]
    s = s.lower()
    if (len(s) == 36 and s.count("-") == 4 and
            s[8] == s[13] == s[18] == s[23] == "-" and
            all(c in "0123456789abcdef-" for c in s)):
        return s
    return ""


def _norm_mbr_sig(text):
    """Normalize a 32-bit MBR disk signature to 8 lowercase hex digits."""
    s = (text or "").strip().lower()
    if s.startswith("0x"):
        s = s[2:]
    if len(s) == 8 and all(c in "0123456789abcdef" for c in s):
        return s
    return ""


def _udev_props(devno):
    """Read E:KEY=VALUE properties from /run/udev/data/b<major>:<minor>."""
    props = {}
    if not devno:
        return props
    for ln in _read(f"/run/udev/data/b{devno}").splitlines():
        if ln.startswith("E:") and "=" in ln[2:]:
            key, val = ln[2:].split("=", 1)
            props[key] = val
    return props


def _partuuid_links():
    """Map kernel partition name -> UUID from /dev/disk/by-partuuid."""
    out = {}
    root = "/dev/disk/by-partuuid"
    try:
        names = os.listdir(root)
    except OSError:
        return out
    for uuid in names:
        target = os.path.realpath(os.path.join(root, uuid))
        out.setdefault(os.path.basename(target), uuid)
    return out


def _lsblk_identity():
    """Optional `lsblk -J` fallback: kname -> (pttype, ptuuid, partuuid)."""
    out = {}
    try:
        r = subprocess.run(
            ["lsblk", "-J", "-o", "KNAME,PTUUID,PARTUUID,PTTYPE"],
            capture_output=True, text=True, timeout=15)
        if r.returncode != 0:
            return out
        data = json.loads(r.stdout)
    except (OSError, subprocess.TimeoutExpired, ValueError):
        return out
    stack = list(data.get("blockdevices") or [])
    while stack:
        dev = stack.pop()
        kname = dev.get("kname") or ""
        if kname:
            out[kname] = (dev.get("pttype") or "", dev.get("ptuuid") or "",
                          dev.get("partuuid") or "")
        stack.extend(dev.get("children") or [])
    return out


def _disk_report_linux():
    """Disks from /sys/block, partitions/mounts/free from sysfs + /proc/mounts.
    Disk/partition identities (ssdiag 0.8.32 parity) come from udev data,
    /dev/disk/by-partuuid and an optional lsblk JSON fallback."""
    mounts = {}
    try:
        with open("/proc/mounts") as f:
            for ln in f:
                parts = ln.split()
                if len(parts) >= 3:
                    dev, mnt, fstype = parts[0], parts[1], parts[2]
                    mounts.setdefault(os.path.basename(dev), (mnt, fstype))
    except OSError:
        pass
    skip_prefixes = ("loop", "ram", "zram", "sr", "fd")
    disks = []
    lsblk = _lsblk_identity()
    by_partuuid = _partuuid_links()
    try:
        names = sorted(os.listdir("/sys/block"))
    except OSError:
        names = []
    for name in names:
        if name.startswith(skip_prefixes):
            continue
        base = f"/sys/block/{name}"
        try:
            sectors = int(_read(os.path.join(base, "size")) or 0)
        except ValueError:
            sectors = 0
        model = (_read(os.path.join(base, "device", "model")) or
                 _read(os.path.join(base, "device", "name")) or name).strip()
        dprops = _udev_props(_read(os.path.join(base, "dev")))
        lb_type, lb_ptuuid, _ = lsblk.get(name, ("", "", ""))
        table_type = (dprops.get("ID_PART_TABLE_TYPE") or lb_type).lower()
        ptuuid = dprops.get("ID_PART_TABLE_UUID") or lb_ptuuid
        disk_guid = ""
        disk_sig = ""
        if table_type == "gpt":
            disk_guid = _norm_guid(ptuuid)
        elif table_type in ("dos", "mbr"):
            disk_sig = _norm_mbr_sig(ptuuid)
        elif ptuuid:
            disk_guid = _norm_guid(ptuuid)
            if not disk_guid:
                disk_sig = _norm_mbr_sig(ptuuid)
        parts = []
        try:
            part_names = sorted(
                (p for p in os.listdir(base)
                 if os.path.isdir(os.path.join(base, p)) and
                 os.path.exists(os.path.join(base, p, "partition"))),
                key=lambda x: int(_read(os.path.join(base, x, "partition")) or 0))
        except OSError:
            part_names = []
        for pn in part_names:
            pb = os.path.join(base, pn)
            try:
                start = int(_read(os.path.join(pb, "start")) or 0)
                psect = int(_read(os.path.join(pb, "size")) or 0)
            except ValueError:
                continue
            pnum_s = _read(os.path.join(pb, "partition"))
            pnum = int(pnum_s) if pnum_s.isdigit() else None
            pprops = _udev_props(_read(os.path.join(pb, "dev")))
            _, _, lb_partuuid = lsblk.get(pn, ("", "", ""))
            pguid = ""
            if table_type == "gpt":
                pguid = (_norm_guid(pprops.get("ID_PART_ENTRY_UUID")) or
                         _norm_guid(by_partuuid.get(pn, "")) or
                         _norm_guid(lb_partuuid))
            elif not table_type:
                pguid = (_norm_guid(pprops.get("ID_PART_ENTRY_UUID")) or
                         _norm_guid(by_partuuid.get(pn, "")) or
                         _norm_guid(lb_partuuid))
            parts.append((start, psect, pn, pnum, pguid))
        disks.append((name, model, sectors * 512, disk_guid, disk_sig, parts))
    disks.sort(key=lambda x: x[0])
    out = []
    for di, (name, model, bytes_, disk_guid, disk_sig, parts) in enumerate(disks):
        line = (f"DISK: #{di} {model or name} - "
                f"{yellow(_fmt_size_bytes(bytes_)) if bytes_ > 0 else yellow('size unknown')}")
        if disk_guid:
            line += f"  GUID={disk_guid}"
        elif disk_sig:
            line += f"  MBR-SIG={disk_sig}"
        out.append(line)
        for start, psect, pn, pnum, pguid in sorted(parts):
            mnt, fstype = mounts.get(pn, ("", ""))
            letter = mnt or "(unmounted)"
            fs_s = fstype or "?"
            line = (f"PART: disk {di} @ {yellow(_fmt_size_bytes(start * 512))} "
                    f"size {yellow(_fmt_size_bytes(psect * 512))} {letter} {fs_s}")
            if mnt:
                try:
                    st = os.statvfs(mnt)
                    free = st.f_bavail * st.f_frsize
                    total = st.f_blocks * st.f_frsize
                    line += (f" free {yellow(_fmt_size_bytes(free))} / "
                             f"{yellow(_fmt_size_bytes(total))}")
                except OSError:
                    pass
            if pnum is not None:
                line += f"  part{pnum}"
            if pguid:
                line += f" GUID={pguid}"
            out.append(line)
    return out


def _pci_lines_linux():
    rows = []
    root = "/sys/bus/pci/devices"
    try:
        names = os.listdir(root)
    except OSError:
        names = []
    for bdf in names:
        p = os.path.join(root, bdf)
        ven = _read(os.path.join(p, "vendor"))
        dev = _read(os.path.join(p, "device"))
        cls = _read(os.path.join(p, "class"))
        if not ven.startswith("0x") or not dev.startswith("0x"):
            continue
        rows.append(f"{ven[2:].lower()}:{dev[2:].lower()} class {cls} BDF {bdf}")
    rows = sorted(set(rows))
    cap = 48
    out = [f"PCI DEV: {r}" for r in rows[:cap]]
    if len(rows) > cap:
        out.append(f"PCI DEV: ... +{len(rows) - cap} more")
    return out


def inventory_block():
    """The inventory block itself: platform lines, per-GPU rows, advisories.

    Printed by --inventory alone AND at the top of every full (root) run -
    ssdiag 0.7.0 parity, so a register dump carries its own platform
    context instead of the reporter having to describe it."""
    print(tag("===== diag-unlock inventory (read-only; no root, no BAR0) ====="))
    pretty = ""
    try:
        with open("/etc/os-release") as f:
            for ln in f:
                if ln.startswith("PRETTY_NAME="):
                    pretty = ln.split("=", 1)[1].strip().strip('"')
                    break
    except OSError:
        pass
    print(inv_line(f"OS:      {pretty or platform.system()} (kernel {platform.release()}, {platform.machine()})"))
    cpu = ""
    try:
        with open("/proc/cpuinfo") as f:
            for ln in f:
                if ln.startswith("model name"):
                    cpu = ln.split(":", 1)[1].strip()
                    break
    except OSError:
        pass
    topo = _cpu_topology_linux()
    topo_s = (f" ({yellow(str(topo[0]))} cores / {yellow(str(topo[1]))} threads)"
              if topo else "")
    print(inv_line(f"CPU:     {cpu or 'unknown'}{topo_s}"))
    dmi = "/sys/class/dmi/id"
    board = f"{_read(os.path.join(dmi, 'board_vendor'))} {_read(os.path.join(dmi, 'board_name'))}".strip()
    system = f"{_read(os.path.join(dmi, 'sys_vendor'))} {_read(os.path.join(dmi, 'product_name'))}".strip()
    if board:
        print(inv_line(f"BOARD:   {board}" + (f" (system: {system})" if system else "")))
    else:
        print(inv_line(f"BOARD:   {system or 'unknown'}"))
    bios = _read(os.path.join(dmi, "bios_version"))
    bios_date = _read(os.path.join(dmi, "bios_date"))
    print(inv_line(f"BIOS:    {bios or 'unknown'}" + (f" ({bios_date})" if bios_date else "")))
    chassis_word, ctype = "unknown", 0
    ct = _read(os.path.join(dmi, "chassis_type"))
    if ct.isdigit():
        t = int(ct)
        chassis_word = ("laptop/portable" if t in (8, 9, 10, 11, 14, 30, 31, 32)
                        else "desktop/tower" if t in (3, 4, 5, 6, 7, 13, 15, 16, 17, 23, 24, 28, 35)
                        else "other/unknown")
        ctype = t
    print(inv_line(f"CHASSIS: {chassis_word} (SMBIOS chassis type {ctype})"))
    total_mib = _mem_total_mib()
    slots, slot_lines = _ram_summary_linux()
    slots_s = (f", {yellow(str(slots))} SMBIOS slots"
               if slots is not None else "")
    print(inv_line(f"RAM:     {yellow(str(total_mib))} MiB physical{slots_s}")
          if total_mib is not None
          else inv_line(f"RAM:     {yellow('unknown')} (MemTotal unreadable){slots_s}"))
    for l in slot_lines:
        print(inv_line(_color_ram_slot(l)))
    if not slot_lines:
        print(inv_line(f"RAM SLOT: {yellow('none decoded (SMBIOS Type 17 absent or unreadable)')}"))
    if total_mib is not None:
        slot_total = 0
        for l in slot_lines:
            parts = l.split()
            try:
                slot_total += int(parts[3])
            except (IndexError, ValueError):
                pass
        if slot_total > 0 and slot_total * 4 < total_mib:
            print(f"{tag('RAM NOTE:')} "
                  f"{yellow(f'SMBIOS slots total {slot_total} MiB but OS reports {total_mib} MiB - firmware under-reports slot capacity; trust the OS total')}")
    for l in _disk_report_linux():
        print(inv_line(l))
    for l in _pci_lines_linux():
        print(inv_line(l))

    sb = "unknown"
    try:
        r = subprocess.run(["mokutil", "--sb-state"], capture_output=True,
                           text=True, timeout=15)
        if r.returncode == 0:
            sb = "ON" if "enabled" in r.stdout.lower() else "OFF"
    except (OSError, subprocess.TimeoutExpired):
        pass
    print(inv_line(f"PLATFORM: Secure Boot = {green('OFF') if sb == 'OFF' else red('ON') if sb == 'ON' else yellow(sb)}"))

    nvrm = _read("/proc/driver/nvidia/version")
    if nvrm:
        print(inv_line(f"NVIDIA driver: {nvrm.splitlines()[0]}"))
    # per-GPU rows keyed by normalized PCI BDF (domain:bus:dev.fn)
    # (nvidia-smi autoloads an unloaded driver through setuid nvidia-modprobe,
    # which then claims BAR0: skip the queries when no driver is loaded)
    smi = {}
    for row in _nvidia_smi("pci.bus_id,name,vbios_version,driver_version") if nvrm else []:
        if len(row) != 4:
            continue
        bus, name, vbios, drv = (c.strip() for c in row)
        smi[_norm_pci_bdf(bus)] = (name, vbios, drv)
    gsp = _gsp_runtime() if nvrm else "unknown"
    if gsp != "unknown":
        print(inv_line(f"PLATFORM: GSP firmware = {gsp} (nvidia-smi)"))

    devs = find_gpus()
    advisories = []
    if sb == "ON":
        advisories.append("Secure Boot ON - the EFI stick needs the FFS/driver form or a db/MOK-signed EFI (FAQ: Secure Boot)")
    for i, (bdf, p) in enumerate(devs, 1):
        devid_s = _read(os.path.join(p, "device"))
        sub_dev = _read(os.path.join(p, "subsystem_device"))
        sub_ven = _read(os.path.join(p, "subsystem_vendor"))
        devid = int(devid_s, 16) if devid_s.startswith("0x") else 0
        name, vbios, drv = smi.get(_norm_pci_bdf(bdf), ("unknown", "", ""))
        print(inv_line(f"GPU {i}: {name}"))
        pci = f"10de:{devid:04x}"
        if sub_dev.startswith("0x") and sub_ven.startswith("0x"):
            # Windows SUBSYS order = subsystem device, then subsystem vendor
            pci += f" SUBSYS {sub_dev[2:6].upper()}{sub_ven[2:6].upper()}"
        print(inv_line(f"GPU {i} PCI: {pci} BDF {bdf.split(':', 1)[1] if ':' in bdf else bdf}"))
        fam, in_scope = family_verdict_by_devid(devid)
        print(inv_line(f"GPU {i} family: {fam} - "
                       f"{green('IN-SCOPE (unlock transaction family)') if in_scope else red('OUT-OF-SCOPE')}"))
        if vbios and vbios.lower() != "[n/a]":
            print(inv_line(f"GPU {i} VBIOS: {vbios} (nvidia-smi)"))
        else:
            print(inv_line(f"GPU {i} VBIOS: {yellow('unknown')} (nvidia-smi unavailable)"))
        if drv:
            print(inv_line(f"GPU {i} driver: {drv} (nvidia-smi); GSP firmware = {gsp}"))
        pctl = _read(os.path.join(p, "power", "control")) or "unknown"
        prt = _read(os.path.join(p, "power", "runtime_status")) or "unknown"
        gcfg = _cfg_read(p)
        gpm = None if isinstance(gcfg, OSError) else _pmcsr_from_cfg(gcfg)
        if pctl == "auto":
            rtd3 = "Linux power/control = auto (runtime D3 allowed; D3cold clears the volatile unlock)"
        elif pctl == "on":
            rtd3 = "Linux power/control = on (runtime PM disabled - unlock-retaining shape)"
        else:
            rtd3 = f"Linux power/control = {pctl} (unknown)"
        print(inv_line(f"GPU {i} RTD3: {green(rtd3) if pctl == 'on' else yellow(rtd3)}"))
        dstate_s = _dstate(gpm[1]) if gpm is not None else "unknown"
        print(inv_line(f"GPU {i} power mapping: runtime_pm={pctl}/{prt}, "
                       f"PMCSR={green(dstate_s) if dstate_s == 'D0' else red(dstate_s) if dstate_s == 'D3' else yellow(dstate_s)}; "
                       "Linux has no CM_POWER_DATA Sx map (platform ACPI _PR3 supplies D3cold)"))
        if in_scope and fam.startswith("tu") and gsp == "inactive":
            advisories.append("Turing adapter with GSP firmware NOT active (nvidia-smi reports N/A) - unlocking it WILL TDR; get GSP mode running first (FAQ: Turing)")
        if in_scope and fam.startswith("tu11x"):
            adv = ("GTX 16 / tu11x card - build the stick with the tu11x asset family "
                   "(make-usbroot -Family 16 or make-usbroot.sh --family 16, or omit "
                   "-Family/--family on the target machine); -Family all / --family all "
                   "now includes tu11x (GTX 16 / CMP 30HX). Standard flow: four-gate "
                   "golden payload + volatile fuse-shadow Gen3 host stage (Row-0/1 "
                   "re-sense) + clean post-Gen3 FLR before Windows handoff "
                   "(downstream cmp30hx-unlocker-proven; FAQ: Turing)")
            if adv not in advisories:
                advisories.append(adv)
    if chassis_word.startswith("laptop"):
        advisories.append("laptop chassis - the volatile unlock can drop on sleep/RTD3/MUX events; note the display mode (hybrid vs dGPU-direct) when reporting (FAQ: losing the unlock)")
    dpm = ""
    try:
        with open("/proc/driver/nvidia/params") as f:
            for ln in f:
                if ln.startswith("DynamicPowerManagement:"):
                    dpm = ln.split(":", 1)[1].strip()
                    break
    except OSError:
        pass
    if dpm.lower() in ("0x02", "0x2", "2", "0x03", "0x3", "3"):
        advisories.append(f"NVIDIA runtime D3 enabled (DynamicPowerManagement={dpm}) - D3cold parks erase the volatile unlock after handoff (issue #9); fix: NVreg_DynamicPowerManagement=0x00 in modprobe.d, then reboot; one-shot fixer: sudo bash tools/disable-rtd3.sh (repo)")
    print(tag("===== end inventory ====="))
    for a in advisories:
        print(inv_line(f"ADVISORY: {yellow(a)}"))
    if not advisories:
        print(inv_line(f"ADVISORY: {green('none of the known pre-flight cautions apply')}"))
    usb4_config()


def inventory():
    inventory_block()
    print("inventory complete - read-only, nothing was written")
    print("posting this block? review it and redact anything you consider personal first")
    return 0


# --force-diag bookkeeping: (devpath, driver-name) pairs unbound for the
# run, re-bound automatically at exit (strict-DEVMEM boxes; #246).
_FORCE_DIAG_UNBOUND = []

# Active service units that hold /dev/nvidia* fds or NVML handles are the
# classic reason an unbind blocks forever (usage count never reaches zero).
# Ported from NVOC's auto-optimizer/test/linux_oc_recover.sh
# (quiesce_persistenced / quiesce_nv_hostengine / quiesce_display_manager),
# extended to the other standard NVIDIA daemons that can pin the driver.
_FORCE_DIAG_SERVICE_UNITS = (
    "nvidia-persistenced",
    "nv-hostengine",
    "nvidia-fabricmanager",
    "nvidia-dcgm",
    "nvidia-dcgm-exporter",
    "nvidia-mps",
    "nvidia-imex",
    "nvidia-powerd",
    # nvidia-cdi-refresh.service restarts in a Restart=on-failure loop and
    # reloads nvidia through `nvidia-ctk ... --load-kernel-modules` (#555).
    "nvidia-cdi-refresh.path",
    "nvidia-cdi-refresh.service",
)
# Display manager / greeter candidates (deduped by unit Id; display-manager
# is usually a symlink to sddm.service).
_FORCE_DIAG_GREETER_UNITS = (
    "display-manager", "sddm", "gdm", "gdm3", "lightdm", "xdm", "lxdm",
)
_FORCE_DIAG_SERVICE_TIMEOUT = 15  # NVOC TIMEOUT_SYSFS parity
# NVOC linux_oc_recover.sh defaults: kill /dev/nvidiaN holder processes
# (SIGKILL) and stop GPU Docker containers before the unbind. Opt out with
# --no-kill-holders: holders are then reported and the unbind is refused.
_FORCE_DIAG_KILL_HOLDERS = True
_FORCE_DIAG_KILL_WAIT = 3.0  # nvoc's sleep 3 after fuser -k -KILL
_FORCE_DIAG_KILL_SIGNAL = getattr(signal, "SIGKILL", signal.SIGTERM)


def _systemctl_found():
    return shutil.which("systemctl") is not None


def _systemd_usable():
    """True only when systemctl exists AND systemd is actually PID 1's manager.

    A container/chroot/WSL image can ship /usr/bin/systemctl while systemd is
    not running; `systemctl show` then fails and the quiesce pass must not
    silently conclude there are no GPU services (restoring nothing later).
    """
    if not _systemctl_found():
        return False
    if os.path.isdir("/run/systemd/system"):
        return True
    try:
        with open("/proc/1/comm") as f:
            return f.read().strip() == "systemd"
    except OSError:
        return False


def _run_deadline(argv, timeout, merge_stderr=True):
    """Run argv with a hard deadline; output goes to a temp file, not a pipe.

    A D-state child or grandchild holding the read end of a pipe can keep
    subprocess.run's communicate() blocked after the timeout kill; a temp
    file has no such reader. Returns (rc, output_text, timed_out); rc None on
    timeout/exec failure. merge_stderr=False discards stderr (used for the
    CUDA/NVML probe so library warnings cannot pollute the JSON line).
    """
    tmp = tempfile.TemporaryFile()
    try:
        try:
            p = subprocess.Popen(argv, stdout=tmp,
                                 stderr=(subprocess.STDOUT if merge_stderr
                                         else subprocess.DEVNULL),
                                 stdin=subprocess.DEVNULL)
        except OSError as e:
            return None, str(e), False
        deadline = time.monotonic() + timeout
        while True:
            rc = p.poll()
            if rc is not None:
                break
            if time.monotonic() >= deadline:
                try:
                    p.kill()
                except OSError:
                    pass
                try:
                    p.wait(timeout=0.5)
                except Exception:  # noqa: BLE001 - D-state child
                    pass
                tmp.seek(0)
                return None, tmp.read().decode("utf-8", "replace"), True
            time.sleep(0.02)
        tmp.seek(0)
        return rc, tmp.read().decode("utf-8", "replace"), False
    finally:
        tmp.close()


def _systemctl_quiet(*args, timeout=_FORCE_DIAG_SERVICE_TIMEOUT):
    """Run systemctl quiet; returns (rc, timed_out); rc None if it could not run."""
    rc, _out, timed_out = _run_deadline(["systemctl", *args], timeout)
    return rc, timed_out


def _systemctl_show(unit, timeout=_FORCE_DIAG_SERVICE_TIMEOUT):
    """systemctl show state dict (Id/LoadState/ActiveState/SubState).

    Returns (dict-or-None, timed_out); None means systemctl could not run.
    """
    rc, out, timed_out = _run_deadline(
        ["systemctl", "show", unit, "-p", "Id", "-p", "LoadState",
         "-p", "ActiveState", "-p", "SubState"], timeout)
    if timed_out:
        return None, True
    if rc is None:
        return None, False
    kv = {}
    for line in out.splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            kv[k.strip()] = v.strip()
    # A failed `systemctl show` with no LoadState= is an unresponsive manager,
    # not "unit absent". Return None so callers fail closed.
    if rc != 0 and "LoadState" not in kv:
        return None, False
    return kv, False


def _unit_should_stop(unit):
    """True when the unit is loaded and not inactive/failed.

    Includes active, activating (auto-restart), reloading and deactivating:
    a Restart=on-failure unit in activating(auto-restart) respawns and
    reloads nvidia after teardown unless stopped (nvidia-cdi-refresh.service,
    #555). Fail closed when systemd is unresponsive.
    """
    if not _systemctl_found():
        return False
    kv, timed_out = _systemctl_show(unit)
    if timed_out:
        return True
    if kv is None:
        # systemctl is present but the query failed (systemd not running /
        # dbus error): fail closed so quiesce cannot skip active services.
        return True
    load = kv.get("LoadState", "")
    if load in ("", "not-found"):
        return False
    return kv.get("ActiveState", "") not in ("inactive", "failed")


def _unit_active(unit):
    rc, timed_out = _systemctl_quiet("is-active", "--quiet", unit)
    if timed_out:
        return True  # fail closed: an unresponsive systemd is not proof of "stopped"
    return rc == 0


def _proc_ancestors():
    """PIDs of our parent chain (excluding self and init)."""
    out = []
    try:
        pid = os.getppid()
    except OSError:
        return out
    for _ in range(16):
        if pid <= 1:
            break
        out.append(pid)
        ppid = None
        try:
            with open(f"/proc/{pid}/status") as f:
                for line in f:
                    if line.startswith("PPid:"):
                        ppid = int(line.split()[1])
                        break
        except (OSError, ValueError):
            break
        if ppid is None:
            break
        pid = ppid
    return out


def _docker_cmd(*args, timeout=10):
    """Run docker under the same hard-deadline temp-file runner as systemctl
    (no pipe read end a D-state child could hold); returns None on timeout or
    exec failure, else an object with .returncode/.stdout."""
    rc, out, timed_out = _run_deadline(["docker", *args], timeout)
    if rc is None:
        return None

    class _DockerResult:
        returncode = rc
        stdout = out

    return _DockerResult()


def _docker_gpu_containers():
    """Running Docker containers with nvidia device requests (nvoc parity)."""
    if shutil.which("docker") is None:
        return []
    r = _docker_cmd("ps", "-q")
    if r is None or r.returncode != 0:
        return []
    found = []
    for cid in r.stdout.split():
        r2 = _docker_cmd(
            "inspect", "-f",
            "{{json .HostConfig.DeviceRequests}} {{json .HostConfig.Devices}}", cid,
        )
        if r2 is None or r2.returncode != 0 or "nvidia" not in r2.stdout.lower():
            continue
        r3 = _docker_cmd("inspect", "-f", "{{.Name}}", cid)
        name = r3.stdout.strip() if r3 is not None and r3.returncode == 0 else ""
        found.append((cid, name or cid[:12]))
    return found


def _docker_running(cid):
    r = _docker_cmd("inspect", "-f", "{{.State.Running}}", cid)
    return r is not None and r.returncode == 0 and r.stdout.strip() == "true"


def _docker_stop(cid, name):
    print(f"  force-diag: stopping GPU container {cid[:12]} {name}")
    r = _docker_cmd("stop", "-t", "10", cid, timeout=30)
    if r is None or r.returncode != 0:
        print(f"  force-diag: WARNING: docker stop {cid[:12]} failed/timed out")
        return False
    return True


def _docker_start(cid, name):
    if _docker_running(cid):
        return True
    print(f"  force-diag: restarting GPU container {cid[:12]} {name}")
    r = _docker_cmd("start", cid, timeout=30)
    if r is None or r.returncode != 0:
        print(f"  force-diag: WARNING: docker start {cid[:12]} failed - start it manually")
        return False
    return True


class _ForceDiagServices:
    """Stop related services/containers before an unbind; restore at exit."""

    def __init__(self):
        self.stopped = []
        self.stopped_containers = []
        self._done = False

    def quiesce(self):
        if self._done:
            return
        if not _systemctl_found():
            print("  force-diag: systemctl unavailable - no related services stopped")
        else:
            active = []
            seen = set()
            dm_active = False
            for unit in _FORCE_DIAG_SERVICE_UNITS + _FORCE_DIAG_GREETER_UNITS:
                if not _unit_should_stop(unit):
                    continue
                kv, _ = _systemctl_show(unit)
                ident = (kv or {}).get("Id") or unit
                if ident in seen:
                    continue
                seen.add(ident)
                active.append(unit)
                if unit in _FORCE_DIAG_GREETER_UNITS:
                    dm_active = True
            if dm_active:
                print("  force-diag: display-manager is active (graphical console session "
                      "dies; restarted after diag)")
            if not active:
                print("  force-diag: no active related NVIDIA services to stop")
            else:
                print("  force-diag: stopping related services before unbind: "
                      + ", ".join(active))
                failed = []
                for unit in active:
                    if self._stop_unit(unit):
                        self.stopped.append(unit)
                    else:
                        failed.append(unit)
                if failed:
                    restored = self.restore()
                    msg = ("cannot stop related service(s) before unbind: "
                           + ", ".join(failed)
                           + " - refusing to risk a hanging unbind")
                    if not restored:
                        msg += " (some already-stopped services also failed to restart)"
                    raise RuntimeError(msg)
        if _FORCE_DIAG_KILL_HOLDERS:
            containers = _docker_gpu_containers()
            if containers:
                print("  force-diag: stopping GPU Docker containers: "
                      + ", ".join(f"{cid[:12]} {name}" for cid, name in containers))
                for cid, name in containers:
                    if _docker_stop(cid, name):
                        self.stopped_containers.append((cid, name))
        self._done = True

    def _stop_unit(self, unit):
        print(f"  force-diag: stopping {unit} (restarted after diag)")
        rc, timed_out = _systemctl_quiet("stop", unit)
        if timed_out:
            print(f"  force-diag: WARNING: systemctl stop {unit} timed out after "
                  f"{_FORCE_DIAG_SERVICE_TIMEOUT}s")
        elif rc is None:
            print(f"  force-diag: WARNING: systemctl stop {unit} could not run")
            return False
        elif rc != 0:
            print(f"  force-diag: WARNING: systemctl stop {unit} returned {rc}")
        if _unit_should_stop(unit):
            print(f"  force-diag: WARNING: {unit} is still active/activating after stop")
            return False
        return True

    def restore(self):
        ok = True
        for unit in reversed(self.stopped):
            if _unit_should_stop(unit):
                continue
            print(f"  force-diag: restarting {unit}")
            rc, timed_out = _systemctl_quiet("start", unit)
            if timed_out:
                print(f"  force-diag: WARNING: systemctl start {unit} timed out after "
                      f"{_FORCE_DIAG_SERVICE_TIMEOUT}s")
                ok = False
            elif rc is None:
                print(f"  force-diag: WARNING: systemctl start {unit} could not run")
                ok = False
            elif rc != 0:
                print(f"  force-diag: WARNING: could not restart {unit} "
                      f"(systemctl returned {rc}); start it manually")
                ok = False
        self.stopped = []
        for cid, name in self.stopped_containers:
            if not _docker_start(cid, name):
                ok = False
        self.stopped_containers = []
        self._done = False
        return ok

    def verify_clean(self):
        """Re-check that every related service/container is stopped before unbind."""
        ok = True
        if _systemctl_found():
            units = list(dict.fromkeys(_FORCE_DIAG_SERVICE_UNITS
                                       + tuple(self.stopped)
                                       + _FORCE_DIAG_GREETER_UNITS))
            for unit in units:
                if not _unit_should_stop(unit):
                    continue
                print(f"  force-diag: WARNING: {unit} is active again before unbind "
                      "- stopping it again")
                if self._stop_unit(unit):
                    if unit not in self.stopped:
                        self.stopped.append(unit)
                else:
                    ok = False
        if _FORCE_DIAG_KILL_HOLDERS:
            for cid, name in _docker_gpu_containers():
                print(f"  force-diag: WARNING: GPU container {cid[:12]} {name} is "
                      "running again before unbind - stopping it again")
                if _docker_stop(cid, name):
                    if (cid, name) not in self.stopped_containers:
                        self.stopped_containers.append((cid, name))
                else:
                    ok = False
        return ok


_FORCE_DIAG_SERVICES = _ForceDiagServices()


def _force_diag_cleanup():
    """Re-bind unbound drivers, then restart only the services we stopped."""
    rc = 0
    while _FORCE_DIAG_UNBOUND:
        devpath, drv = _FORCE_DIAG_UNBOUND.pop()
        print(f"  force-diag: re-binding {drv} to {os.path.basename(devpath)}")
        try:
            _driver_io(drv, "bind", devpath)
        except OSError as e:
            print(f"  force-diag WARNING: re-bind failed ({e}) - bind manually via "
                  f"/sys/bus/pci/drivers/{drv}/bind", file=sys.stderr)
            rc = 1
    if not _FORCE_DIAG_SERVICES.restore():
        rc = 1
    return rc


def _bound_driver_name(devpath):
    link = os.path.join(devpath, "driver")
    # An unbound device has no "driver" symlink at all; realpath() would return
    # the nonexistent path itself and basename() would report the literal
    # "driver" as if it were bound (the preflight refusal that made this
    # visible landed in b06333ed; the helper itself dates to c231ac34).
    if not os.path.exists(link):
        return None
    try:
        name = os.path.basename(os.path.realpath(link))
        return None if name == "driver" else name
    except OSError:
        return None


def _driver_io(name, action, devpath):
    with open(os.path.join("/sys/bus/pci/drivers", name, action), "w") as f:
        f.write(os.path.basename(devpath))


def _nvidia_device_nodes(devpath):
    """Return (holder nodes for this GPU, resolved minor or None).

    The driver's unbind path waits for this GPU's usage_count to reach zero
    (nv_pci_remove_helper + os_delay(500) in open-gpu-kernel-modules). That
    counter is incremented by opens of /dev/nvidiaN. Resolve the minor from
    /proc/driver/nvidia/gpus/<bdf>/information like NVOC's recover script; if
    it cannot be resolved, fall back to every /dev/nvidia* node (NVOC's
    `fuser -k -KILL /dev/nvidia*` fallback).
    """
    bdf = os.path.basename(os.path.realpath(devpath))
    minor = None
    info = f"/proc/driver/nvidia/gpus/{bdf}/information"
    try:
        with open(info) as f:
            for line in f:
                s = line.strip()
                if s.startswith("Device Minor:") or s.startswith("Minor:"):
                    minor = s.split()[-1]
                    break
    except OSError:
        pass
    if minor is not None:
        node = f"/dev/nvidia{minor}"
        return ([node] if os.path.exists(node) else []), minor
    nodes = []
    try:
        for name in sorted(os.listdir("/dev")):
            p = os.path.join("/dev", name)
            if name.startswith("nvidia") and os.path.exists(p) and not os.path.isdir(p):
                nodes.append(p)
    except OSError:
        pass
    return nodes, None


def _pid_cmdline(pid):
    try:
        with open(f"/proc/{pid}/cmdline", "rb") as f:
            parts = [p.decode("utf-8", "replace") for p in f.read().split(b"\0") if p]
        if parts:
            return " ".join(parts)[:160]
        with open(f"/proc/{pid}/comm") as f:
            return f.read().strip()
    except OSError:
        return "?"


def _force_diag_holders(devpath):
    """Return sorted [(pid, [nodes...]), ...] holding this GPU's nodes open."""
    nodes, minor = _nvidia_device_nodes(devpath)
    if not nodes:
        return [], minor
    targets = set(nodes)
    holders = {}
    me = os.getpid()
    try:
        pids = [p for p in os.listdir("/proc") if p.isdigit()]
    except OSError:
        return [], minor
    for pid_s in pids:
        pid = int(pid_s)
        if pid == me:
            continue
        fddir = f"/proc/{pid}/fd"
        try:
            fds = os.listdir(fddir)
        except OSError:
            continue
        for fd in fds:
            try:
                target = os.readlink(os.path.join(fddir, fd))
            except OSError:
                continue
            if target in targets:
                holders.setdefault(pid, set()).add(target)
    return sorted((pid, sorted(ns)) for pid, ns in holders.items()), minor


def _force_diag_kill_holders(devpath):
    """Port of NVOC linux_oc_recover.sh's kill-holders gate.

    SIGKILL holders of this GPU's /dev/nvidiaN node (other GPUs untouched;
    /dev/nvidia* fallback when the minor is unresolvable), wait 3 s, then
    re-check. Survivors (D-state clients / our own ancestors) abort the
    unbind instead of spinning in nv_pci_remove()'s usage_count wait.
    """
    holders, minor = _force_diag_holders(devpath)
    if not holders:
        return
    node_desc = f"/dev/nvidia{minor}" if minor is not None else "/dev/nvidia*"
    print(f"  force-diag: {len(holders)} process(es) hold {node_desc} open:")
    for pid, nodes in holders[:16]:
        print(f"    pid {pid} [{', '.join(nodes)}]: {_pid_cmdline(pid)}")
    if len(holders) > 16:
        print(f"    ... and {len(holders) - 16} more")
    if not _FORCE_DIAG_KILL_HOLDERS:
        raise RuntimeError(
            "--no-kill-holders: refusing unbind while GPU holder process(es) remain "
            "(writing driver/unbind would block in nv_pci_remove()'s usage_count "
            "wait); close them or rerun without --no-kill-holders"
        )
    protected = set(_proc_ancestors()) | {os.getpid()}
    killed = 0
    skipped = []
    for pid, nodes in holders:
        if pid <= 1 or pid in protected:
            skipped.append(pid)
            continue
        try:
            os.kill(pid, _FORCE_DIAG_KILL_SIGNAL)
            killed += 1
        except ProcessLookupError:
            pass
        except OSError as e:
            print(f"  force-diag: WARNING: SIGKILL pid {pid} failed: {e}")
            skipped.append(pid)
    print(f"  force-diag: sent SIGKILL to {killed} GPU holder process(es) "
          f"(nvoc kill-holders policy); waiting {_FORCE_DIAG_KILL_WAIT:g}s...")
    if skipped:
        print("  force-diag: WARNING: protected/unkillable pid(s): "
              + ", ".join(map(str, skipped)))
    if _FORCE_DIAG_KILL_WAIT > 0:
        time.sleep(_FORCE_DIAG_KILL_WAIT)
    survivors, _ = _force_diag_holders(devpath)
    if survivors:
        for pid, nodes in survivors[:16]:
            print(f"    survivor pid {pid} [{', '.join(nodes)}]: {_pid_cmdline(pid)}")
        if len(survivors) > 16:
            print(f"    ... and {len(survivors) - 16} more")
        raise RuntimeError(
            "GPU holder process(es) survived SIGKILL (D-state or protected) - "
            "refusing unbind; release them manually or reboot (never SIGKILL a "
            "blocked unbind itself: it turns the kernel sleep into a CPU spin)"
        )


def _force_diag_prepare_unbind(devpath):
    """Both gates must be clean immediately before writing driver/unbind:
    all related services/GPU containers stopped AND no /dev/nvidiaN holders."""
    for attempt in range(3):
        _FORCE_DIAG_SERVICES.quiesce()
        _force_diag_kill_holders(devpath)
        clean = _FORCE_DIAG_SERVICES.verify_clean()
        holders, minor = _force_diag_holders(devpath)
        if clean and not holders:
            return
        if holders:
            node_desc = f"/dev/nvidia{minor}" if minor is not None else "/dev/nvidia*"
            print(f"  force-diag: WARNING: {len(holders)} GPU holder(s) reappeared on "
                  f"{node_desc} after cleanup")
        print(f"  force-diag: cleanup pass {attempt + 1} incomplete - retrying before unbind")
    raise RuntimeError(
        "could not reach a clean unbind state after 3 cleanup passes "
        "(holders/services still active) - refusing unbind"
    )


def _lockdown_state():
    try:
        with open("/sys/kernel/security/lockdown") as f:
            return f.read().strip()
    except OSError:
        return ""


class Bar0StrictDevmem(RuntimeError):
    """BAR0 mmap refused with EINVAL because the kernel maps driver-claimed
    BARs exclusively (CONFIG_IO_STRICT_DEVMEM=y). Distinct from lockdown/EPERM
    or an unassigned BAR: only this case may be deferred until unload."""


class Bar0:
    def __init__(self, devpath, force_diag=False):
        with open(os.path.join(devpath, "resource")) as f:
            start = int(f.readline().split()[0], 16)
        if start == 0:
            raise RuntimeError("BAR0 not assigned (device powered down?)")
        self.start = start
        self._file = open(os.path.join(devpath, "resource0"), "r+b", 0)
        self.bound_driver = None
        try:
            self.map = mmap.mmap(self._file.fileno(), 16 * 1024 * 1024)
        except OSError as e:
            self._file.close()
            self._file = None
            if e.errno == errno.EPERM:
                # Secure Boot + CONFIG_LOCK_DOWN_IN_EFI_SECURE_BOOT=y keeps
                # integrity lockdown on (LOCKDOWN_PCI_ACCESS) even when the
                # cmdline says lockdown=none/iomem=relaxed; unbinding does not
                # help (issue #435). EPERM can also come from another LSM or
                # policy, so print the lockdown state instead of overclaiming.
                state = _lockdown_state()
                state_txt = (
                    f" (/sys/kernel/security/lockdown: {state})" if state else ""
                )
                raise RuntimeError(
                    "mmap(resource0) EPERM - denied by kernel lockdown "
                    f"(LOCKDOWN_PCI_ACCESS) or another LSM/policy{state_txt}. "
                    "On Secure Boot hosts with CONFIG_LOCK_DOWN_IN_EFI_SECURE_BOOT=y "
                    "the kernel forces integrity lockdown; lockdown=none on the "
                    "cmdline cannot override it, and iomem=relaxed or --force-diag "
                    "will not help. Boot with Secure Boot off and lockdown=integrity "
                    "removed to read BAR0; the EFI loader log/readback is unaffected"
                ) from e
            if e.errno != errno.EINVAL:
                raise
            # #246: CONFIG_IO_STRICT_DEVMEM kernels (Arch/Manjaro-style
            # configs) treat a driver-claimed BAR as exclusive - even for
            # root (iomem_is_exclusive in pci-sysfs.c; a lockdown denial
            # would be EPERM, not EINVAL). Two outs: iomem=relaxed on the
            # cmdline, or --force-diag (unbind, run, re-bind on exit).
            if not force_diag:
                raise Bar0StrictDevmem(
                    "mmap(resource0) EINVAL - this kernel maps driver-claimed BARs "
                    "exclusively (CONFIG_IO_STRICT_DEVMEM=y, Arch/Manjaro-style "
                    "configs): run tools/enable-iomem-relaxed.sh (adds iomem=relaxed "
                    "to the bootloader; reboot required), or re-run with --force-diag "
                    "(auto stop services + unbind/re-bind; read the risk note in "
                    "--help first), or check zgrep IO_STRICT_DEVMEM "
                    "/boot/config-$(uname -r)"
                ) from e
            drv = _bound_driver_name(devpath)
            if not drv:
                raise RuntimeError(
                    "mmap(resource0) EINVAL with nothing bound - not the strict-DEVMEM "
                    "claim; check the device state"
                ) from e
            if drv == "nvidia":
                _force_diag_prepare_unbind(devpath)
            print(f"  force-diag: unbinding {drv} from {os.path.basename(devpath)} "
                  "(auto-restore at exit; known risk: driver unbind can hang - "
                  "recovery = hard reset; do NOT SIGKILL a blocked unbind - a pending "
                  "signal turns the driver's TASK_INTERRUPTIBLE sleep loop into a "
                  "100% single-core spin)")
            _driver_io(drv, "unbind", devpath)
            self.bound_driver = drv
            self._file = open(os.path.join(devpath, "resource0"), "r+b", 0)
            try:
                self.map = mmap.mmap(self._file.fileno(), 16 * 1024 * 1024)
            except OSError as e2:
                _driver_io(drv, "bind", devpath)
                self.bound_driver = None
                self._file.close()
                self._file = None
                raise RuntimeError(
                    f"mmap(resource0) EINVAL even unbound ({e2}) - not the "
                    "strict-DEVMEM claim; driver re-bound"
                ) from e2
            _FORCE_DIAG_UNBOUND.append((devpath, drv))
            print("  force-diag: mmap OK unbound - strict-DEVMEM refusal confirmed; "
                  "the driver is re-bound automatically at exit")

    def _check_off(self, off):
        if off < 0 or (off & 3) != 0:
            raise ValueError(
                f"BAR0 offset must be non-negative and 4-byte aligned, got {off:#x}"
            )

    def close(self):
        m = getattr(self, "map", None)
        if m is not None:
            try:
                m.close()
            except BufferError:
                pass
            self.map = None
        f = getattr(self, "_file", None)
        if f is not None:
            f.close()
            self._file = None

    def rd(self, off):
        # Host-side last-resort net (ssdiag 0.7.4 parity, 2026-11-11 lesson):
        # every table offset lives inside the 16 MiB aperture; anything past
        # it is an arithmetic bug upstream (a shifted-base subtraction that
        # underflowed froze nothing but killed the Windows exe with an access
        # violation on unmapped user VA). Answer all-ones instead of reading.
        # Uses explicit little-endian 32-bit typed MMIO load on writable
        # resource0 mappings, falling back to slice read on read-only maps.
        if off >= 0x0100_0000:
            return 0xFFFF_FFFF
        self._check_off(off)
        try:
            return ctypes.c_uint32.__ctype_le__.from_buffer(self.map, off).value
        except TypeError:
            return int.from_bytes(self.map[off : off + 4], "little")

    def wr(self, off, val):
        # Explicit little-endian 32-bit typed MMIO store: Python mmap slice
        # assignment (map[off:off+4] = bytes4) can lower through glibc memcpy
        # without emitting a single aligned 32-bit PCIe write on UC resource0
        # mappings, causing the GPU to silently drop writes (observed on
        # Python 3.14 / glibc 2.44). Preserves OverflowError for out-of-range
        # u32 values and drops out-of-aperture writes (>= 16 MiB).
        if off >= 0x0100_0000:
            return
        self._check_off(off)
        if val < 0 or val > 0xFFFF_FFFF:
            raise OverflowError(f"BAR0 32-bit value out of range: {val:#x}")
        ctypes.c_uint32.__ctype_le__.from_buffer(self.map, off).value = val


def family_of(boot0):
    # die = bits [31:20]; nvchip series per nv_arch.h GPU_ARCHITECTURE table
    # (MAXWELL=0x110 PASCAL=0x130 VOLTA=0x140 TURING=0x160 AMPERE=0x170
    #  HOPPER=0x180 ADA=0x190 GB1XX=0x1A0 GB2XX=0x1B0 RUBIN=0x1C0)
    # field anchors: TU106=0x166 AD106=0x196 AD107=0x197 GA100=0x170 GA106=0xb76
    die = (boot0 >> 20) & 0xFFF
    if 0x110 <= die <= 0x11F:
        return "maxwell", None
    if 0x120 <= die <= 0x12F:
        return "maxwell2", None
    if 0x130 <= die <= 0x13F:  # GP104=0x134 GP106=0x136
        return "pascal", None
    if 0x140 <= die <= 0x14F:  # GV100=0x140
        return "volta", None
    if 0x150 <= die <= 0x15F:
        return "volta2", None
    if 0x160 <= die <= 0x16F:
        return "turing", TURING
    if 0x170 <= die <= 0x17F:  # GA100 reads 0x170000a1 plainly
        return "ampere", GAADA
    if 0x180 <= die <= 0x18F:  # GH100=0x180
        return "hopper", HOPPER
    if 0x190 <= die <= 0x19F:  # Ada is NV19x, NOT 0x22x (device ids)
        return "ada", GAADA
    if 0x1A0 <= die <= 0x1AF:  # GB100=0x1A0, GB102=0x1A2
        return "blackwell-gb1", BLACKWELL
    if 0x1B0 <= die <= 0x1BF:  # GB202/GB203M/GB205/GB206 class (50-series)
        return "blackwell-gb2", BLACKWELL
    if 0x210 <= die <= 0x21F:  # GB202 also reports 0x21120000 in an RM debug dump
        return "blackwell-gb2", BLACKWELL
    if 0x1C0 <= die <= 0x1CF:
        return "rubin", None
    if 0xB70 <= die <= 0xB7F:  # GA10x quirk: 0xb7xx00a1 (GA102=b74, GA106=b76)
        return "ampere", GAADA
    return None, None


def decode_plm(v):
    if v == 0xFFFF_FFFF:
        return "OPEN"
    if v == 0xFFFF_FF8F:
        return "closed (stock)"
    if v == 0xFFFF_FFFC:
        return "closed (stock variant)"
    if v == 0xFFFF_FB8F:
        return "closed (PL3-only writes)"
    if v == 0xFFFF_FFEF:
        return "closed (relock+drift)"
    return "closed (non-standard)"


def decode_readout1(v):
    """Fields, not rates. Blackwell 3 measures ~half rate, not the Ada 1/8."""
    return " ".join(str((v >> s) & 7) for s in READOUT1_SHIFT)


def layout_desc(widths):
    """Human-readable topology description (uniform or mixed-width die)."""
    if not widths:
        return "no GPC layout"
    if all(w == widths[0] for w in widths):
        return f"{len(widths)} GPC x {widths[0]} TPC x 2 SM"
    listed = "/".join(str(w) for w in widths)
    return f"{len(widths)} GPC ({listed} TPC/GPC) x 2 SM"


def ptop_topology_summary(boot0, blackwell, gpc, tpc):
    """PTOP 0x22430/0x22434 summary for dump_debug (ssdiag 0.9.10 parity).

    Known dies use the die-table name and physical widths (AD103 is mixed
    6/6/6/4/6/6/6 = 40 TPC / 80 SM, not a uniform 7x6 GA102-class part).
    Unknown dies fall back to the raw PTOP fields when readable.
    """
    die = die_by_boot0(boot0)
    if die is not None:
        widths = die["widths"]
        full_tpcs = sum(widths)
        return (f"{die['name']}: {layout_desc(widths)} = {full_tpcs} TPC / "
                f"{full_tpcs * 2} SM full die (die table)")
    if (not gpc or not tpc or not _reg_readable(gpc)
            or not _reg_readable(tpc)):
        return None
    if blackwell:
        return (f"PTOP GPC={gpc} TPC/GPC={tpc} "
                "(Blackwell GB20x; no die-table entry)")
    return (f"PTOP GPC={gpc} TPC/GPC={tpc} "
            "(no die-table entry; per-GPC widths unknown)")


def die_by_boot0(boot0):
    die_id = (boot0 >> 20) & 0xFFF
    # GB202 RM debug-dump form 0x21120000 carries the 0x211 die-id alias
    # (nv_arch.h implementation 0x1B2).
    if die_id == 0x211:
        die_id = 0x1B2
    for d in (TURING_DIES + AMPERE_DIES + ADA_DIES + HOPPER_DIES
              + BLACKWELL_DIES):
        if d["die_id"] == die_id:
            return d
    return None


def _tpc_unreadable(v):
    return v == 0xFFFF_FFFF or badf_bucket(v) is not None


def _tpc_plane_word(words, gpc):
    if gpc >= len(words):
        return None
    value = words[gpc]
    return None if _tpc_unreadable(value) else value


def build_tpc_matrix_named(name, widths, status, defective, disable_cp,
                           gpc_disable_mask, opt=None, ctrl=None,
                           reconf=None, ovr=None):
    """Die-aware GPC x TPC matrix (ssdiag 0.9.1 parity).

    Same rules as ssdiag: STATUS bit n set = TPC n fused off; a bit in
    DEFECTIVE or DISABLE_CP is protected [DEF]. Other cuts stay yellow [OFF]
    unless readable OPT and CTRL bits are clear and `RECONF & ~OVR` explains
    the cut (orange [REC]). Whole-GPC cuts (STAT_GPC) dominate the row.
    GPCs with a missing or unreadable DEF/CP pair are flagged
    DEF/CP-unmapped instead of being counted as proven
    candidates. `reconf`/`ovr` are optional raw per-GPC words; Turing has no
    mapped RECONF/OVR bank and passes none. An unreadable whole-GPC mask
    makes the matrix unavailable.
    """
    # 未知掩码不能按全开处理，否则整 GPC 禁用会被误报为独立的 TPC 切口。
    if _tpc_unreadable(gpc_disable_mask):
        return None
    opt_l = opt or []
    ctrl_l = ctrl or []
    reconf_l = reconf or []
    ovr_l = ovr or []
    max_width = max(widths) if widths else 0
    lines = []
    header = "        " + "".join(f"TPC{t:<2} " for t in range(max_width)) + " active"
    lines.append(header)
    active_tpcs = 0
    bad_gpcs = 0
    disable_off_tpcs = 0
    fuse_off_tpcs = 0
    reconf_off_tpcs = 0
    defect_tpcs = 0
    gpc_disabled_tpcs = 0
    unknown_prot_tpcs = 0
    for gpc, width in enumerate(widths):
        wmask = (1 << width) - 1
        s = status[gpc] if gpc < len(status) else 0
        gpc_off = bool((gpc_disable_mask >> gpc) & 1)
        bad = (not gpc_off) and _tpc_unreadable(s)
        if bad:
            bad_gpcs += 1
        if not defective and not disable_cp:
            defv, cpv, prot_known = 0, 0, True
        elif gpc < len(defective) and gpc < len(disable_cp):
            d, c = defective[gpc], disable_cp[gpc]
            db, cb = _tpc_unreadable(d), _tpc_unreadable(c)
            defv = 0 if db else d
            cpv = 0 if cb else c
            prot_known = (not db) and (not cb)
        else:
            defv, cpv, prot_known = 0, 0, False
        protected = (defv | cpv) & wmask
        # DEF 的橙色括号只表示 RECONF 有效。拒绝超出本 GPC 位宽的尾部读数。
        recv = _tpc_plane_word(reconf_l, gpc)
        ovrv = _tpc_plane_word(ovr_l, gpc)
        rec_eff = 0
        if recv is not None and ovrv is not None and not (recv & ~wmask):
            rec_eff = recv & ~ovrv
        # 归因于 RECONF 还需确认 OPT 和 CTRL 对应位均为零。缺失或不可读时保留 OFF。
        optv = _tpc_plane_word(opt_l, gpc)
        ctrlv = _tpc_plane_word(ctrl_l, gpc)
        rec_only = 0
        if optv is not None and ctrlv is not None:
            rec_only = rec_eff & ~(optv | ctrlv)
        row = f"  GPC{gpc:<2} "
        active = 0
        row_unknown_off = False
        for t in range(width):
            bit = 1 << t
            off = bad or gpc_off or bool(s & bit)
            if bad:
                cell = f"[{red('?? ')}]"
            elif not off:
                active += 1
                cell = f"[{green(' ON')}]"
            elif protected & bit:
                defect_tpcs += 1
                cell = tpc_def_cell(bool(rec_eff & bit))
            elif gpc_off:
                gpc_disabled_tpcs += 1
                cell = f"[{yellow('OFF')}]"
            elif prot_known:
                disable_off_tpcs += 1
                if rec_only & bit:
                    reconf_off_tpcs += 1
                    cell = f"[{orange('REC')}]"
                else:
                    fuse_off_tpcs += 1
                    cell = f"[{yellow('OFF')}]"
            else:
                unknown_prot_tpcs += 1
                row_unknown_off = True
                cell = f"[{yellow('OFF')}]"
            row += cell + " "
        row += "      " * (max_width - width)
        active_tpcs += active
        if bad:
            row += " unreadable"
        elif gpc_off:
            row += "  0 TPC / 0 SM (GPC disabled)"
        elif row_unknown_off:
            row += f"  {active} TPC / {active * 2} SM  [DEF/CP map n/a]"
        else:
            row += f"  {active} TPC / {active * 2} SM"
        lines.append(row)

    full_tpcs = sum(widths)
    full_sms = full_tpcs * 2
    lines.append(
        f"  total: {active_tpcs}/{full_tpcs} TPC active = {active_tpcs * 2}/{full_sms} SM "
        f"({name}: {layout_desc(widths)}; 1 TPC = 2 SM)")
    cuts = (f"  cuts: {fuse_off_tpcs} fuse/OFF (yellow), "
            f"{reconf_off_tpcs} RECONF (orange), "
            f"{defect_tpcs} protected defect DEF")
    if gpc_disabled_tpcs > 0:
        cuts += f", {gpc_disabled_tpcs} TPC in GPC-disabled rows"
    if unknown_prot_tpcs > 0:
        cuts += f", {unknown_prot_tpcs} OFF in DEF/CP-unmapped GPCs"
    lines.append(cuts)
    lines.append(
        "  cells: [ ON]=active TPC, [OFF]=fuse/OPT/CTRL or unknown (yellow), "
        "[REC]=RECONF cut (orange), "
        "[DEF]=OPT_TPC_DEFECTIVE|DISABLE_CP protected defect (red; orange brackets "
        "if RECONF also active), [?? ]=unreadable badf status")
    if unknown_prot_tpcs > 0:
        lines.append(
            "  note: OFF cells in DEF/CP-unmapped GPCs (unreadable/unmapped "
            "DEF/CP word) are NOT proven defect-free candidates")
    if widths and all(w == 4 for w in widths):
        lines.append(
            "  note: 4-TPC/GPC die - STATUS bits [5:4] are hardwired 1 and ignored")
    elif widths and all(w == 5 for w in widths):
        lines.append(
            "  note: 5-TPC/GPC die - STATUS bit 5 is hardwired 1 and ignored")
    else:
        for gpc, w in enumerate(widths):
            if w == 4:
                lines.append(
                    f"  note: GPC{gpc} has 4 TPC - STATUS bits [5:4] are hardwired 1 and ignored")
            elif w == 5:
                lines.append(
                    f"  note: GPC{gpc} has 5 TPC - STATUS bit 5 is hardwired 1 and ignored")
    return {
        "lines": lines,
        "active_tpcs": active_tpcs,
        "active_sms": active_tpcs * 2,
        "bad_gpcs": bad_gpcs,
        "disable_off_tpcs": disable_off_tpcs,
        "fuse_off_tpcs": fuse_off_tpcs,
        "reconf_off_tpcs": reconf_off_tpcs,
        "defect_tpcs": defect_tpcs,
        "gpc_disabled_tpcs": gpc_disabled_tpcs,
        "unknown_prot_tpcs": unknown_prot_tpcs,
    }


def read_tpc_scan(bar):
    """Read-only die-aware GPC/TPC scan (ssdiag 0.9.1 parity)."""
    boot0 = bar.rd(0)
    die_id = (boot0 >> 20) & 0xFFF
    known = die_by_boot0(boot0)
    if known is not None:
        name = known["name"]
        widths = list(known["widths"])
        layout_note = None
    else:
        gpc = bar.rd(0x0002_2430)
        tpc = bar.rd(0x0002_2434)
        sane = (1 <= gpc <= 16 and 1 <= tpc <= 8
                and badf_bucket(gpc) is None and badf_bucket(tpc) is None)
        if sane:
            name = f"die-0x{die_id:03x}"
            widths = [tpc] * gpc
            layout_note = (
                f"PMC_BOOT_0={boot0:#010x} die=0x{die_id:03x} is not in the known "
                f"Turing/Ampere/Ada table; using PTOP topology GPC={gpc} TPC/GPC={tpc}")
        else:
            name = "die-unknown"
            widths = [6] * 8
            layout_note = (
                f"PMC_BOOT_0={boot0:#010x} die=0x{die_id:03x} unknown and PTOP topology "
                f"unreadable (GPC={gpc:#010x} TPC/GPC={tpc:#010x}); using legacy 8 GPC x 6 TPC window")
    is_turing = known is not None and known["family"] == "turing"
    is_ada = known is not None and known["family"] == "ada"
    if is_turing:
        status_base, opt_base, ctrl_base = 0x0002_1C38, 0x0002_1760, 0x0002_1838
        stat_gpc_reg = 0x0002_1C1C
        gpc_dis_reg = TURING_OPT_GPC_DISABLE
        gpc_def_reg = TURING_OPT_GPC_DEFECTIVE
        def_addrs = TURING_TPC_DEFECTIVE
        cp_addrs = TURING_TPC_DISABLE_CP
        en_sw_addr = TURING_EN_SW_OVERRIDE
    else:
        status_base, opt_base, ctrl_base = TPC_STATUS_BASE, GA100_TPC_DISABLE_BASE, TPC_CTRL_BASE
        stat_gpc_reg, gpc_dis_reg, gpc_def_reg = 0x0082_0C1C, OPT_GPC_DISABLE, OPT_GPC_DEFECTIVE
        if is_ada:
            def_addrs = ADA_TPC_DEFECTIVE
            cp_addrs = ADA_TPC_DISABLE_CP
        else:
            def_addrs = AMPADA_TPC_DEFECTIVE
            cp_addrs = AMPADA_TPC_DISABLE_CP
        en_sw_addr = AMPADA_EN_SW_OVERRIDE
    status, opt, ctrl, defective, disable_cp = [], [], [], [], []
    for gpc in range(len(widths)):
        off = 4 * gpc
        status.append(bar.rd(status_base + off))
        opt_addr = (ADA_TPC_DISABLE[gpc]
                    if is_ada and gpc < len(ADA_TPC_DISABLE) else opt_base + off)
        opt.append(bar.rd(opt_addr))
        ctrl.append(bar.rd(ctrl_base + off))
        if gpc < len(def_addrs) and gpc < len(cp_addrs):
            defective.append(bar.rd(def_addrs[gpc]))
            disable_cp.append(bar.rd(cp_addrs[gpc]))
    stat_gpc = bar.rd(stat_gpc_reg)
    if is_turing:
        reconf, ovr = [], []
    else:
        reconf = [
            bar.rd(ADA_TPC_RECONFIG[gpc]
                   if is_ada and gpc < len(ADA_TPC_RECONFIG)
                   else GA100_TPC_RECONFIG_BASE + 4 * gpc)
            for gpc in range(len(widths))
        ]
        ovr = [bar.rd(GA100_SM_OVR_ISLAND + 4 * gpc)
               for gpc in range(len(widths))]
    matrix = build_tpc_matrix_named(name, widths, status, defective,
                                    disable_cp, stat_gpc, opt=opt, ctrl=ctrl,
                                    reconf=reconf, ovr=ovr)
    full_tpcs = sum(widths)
    full_sms = full_tpcs * 2
    en_sw = bar.rd(en_sw_addr)
    ptop_fs = bar.rd(PTOP_FS_STATUS)
    # Turing one-shot pipeline-check parity: STATUS must equal OPT|CTRL on
    # every GPC that is not whole-GPC disabled, and EN_SW_OVERRIDE must be 1.
    st_bad = any(_tpc_unreadable(v) for v in status)
    masks_consistent = (not st_bad and matrix is not None
                        and len(opt) == len(widths) and len(ctrl) == len(widths)
                        and all(
                            ((stat_gpc >> gpc) & 1) != 0
                            or (status[gpc] & ((1 << widths[gpc]) - 1))
                            == ((opt[gpc] | ctrl[gpc]) & ((1 << widths[gpc]) - 1))
                            for gpc in range(len(widths))))
    active_sms = matrix["active_sms"] if matrix is not None else None
    reverse_shadow = active_sms is not None and 0 < active_sms < full_sms
    tpc_consistent = (masks_consistent and en_sw == 1
                      and active_sms >= 6 and active_sms % 2 == 0
                      and (die_id != 0x166 or reverse_shadow))
    bank_a = [] if is_turing else [bar.rd(TPC_BANK_A + 4 * g) for g in range(TPC_MAX_GPC)]
    bank_b = [] if is_turing else [bar.rd(TPC_BANK_B + 4 * g) for g in range(TPC_MAX_GPC)]
    return {
        "boot0": boot0,
        "die_id": die_id,
        "name": name,
        "widths": widths,
        "known": known,
        "layout_note": layout_note,
        "is_turing": is_turing,
        "status": status,
        "opt": opt,
        "ctrl": ctrl,
        "reconf": reconf,
        "ovr": ovr,
        "defective": defective,
        "disable_cp": disable_cp,
        "stat_gpc_raw": stat_gpc,
        "stat_gpc_bad": matrix is None,
        "opt_gpc_disable": bar.rd(gpc_dis_reg),
        "opt_gpc_defective": bar.rd(gpc_def_reg),
        "en_sw_override": en_sw,
        "ptop_fs_status": ptop_fs,
        "masks_consistent": masks_consistent,
        "reverse_shadow": reverse_shadow,
        "tpc_consistent": tpc_consistent,
        "matrix": matrix,
        "full_tpcs": full_tpcs,
        "full_sms": full_sms,
        "bank_a": bank_a,
        "bank_b": bank_b,
    }


def _print_tpc_reverse_shadow(scan):
    matrix = scan["matrix"]
    if matrix is None:
        print("  [FAIL] TPC reverse shadow: STAT_GPC unreadable")
        return
    ok = "PASS" if scan["tpc_consistent"] else "FAIL"
    print(f"  [{ok}] TPC reverse shadow: active_tpcs={matrix['active_tpcs']} "
          f"active_sms={matrix['active_sms']} "
          f"(EN_SW_OVERRIDE={hx32(scan['en_sw_override'])}; "
          f"{scan['name']} full-die baseline {scan['full_sms']} SM)")


def _print_tpc_matrix(matrix):
    if matrix is None:
        return
    for line in matrix["lines"]:
        print(line)
    if matrix["bad_gpcs"] > 0:
        print(f"  note: {matrix['bad_gpcs']} GPC status word(s) unreadable; "
              "active_tpcs is a lower-bound/partial count")


def print_tpc_scan(scan, print_raw_banks=True):
    widths = scan["widths"]
    print(f"  TPC die: {scan['name']} (PMC_BOOT_0={hx32(scan['boot0'])} "
          f"die=0x{scan['die_id']:03x}; {layout_desc(widths)} = "
          f"{scan['full_tpcs']} TPC / {scan['full_sms']} SM full die)")
    if scan["layout_note"]:
        print(f"  note: {scan['layout_note']}")
    matrix = scan["matrix"]
    if scan["is_turing"]:
        _print_tpc_reverse_shadow(scan)
    print("      {:<5}  {:<10}  {:<10}  {:<10}  {:<10}  {:<10}".format(
        "GPC", "STATUS", "OPT", "CTRL", "DEFECTIVE", "DISABLE_CP"))
    for gpc in range(len(widths)):
        defv = (hx32(scan["defective"][gpc])
                if gpc < len(scan["defective"]) else "n/a")
        cpv = (hx32(scan["disable_cp"][gpc])
               if gpc < len(scan["disable_cp"]) else "n/a")
        print(f"      {'GPC' + str(gpc):<5}  {hx32(scan['status'][gpc]):<10}  "
              f"{hx32(scan['opt'][gpc]):<10}  {hx32(scan['ctrl'][gpc]):<10}  "
              f"{defv:<10}  {cpv:<10}")
    if len(widths) > len(scan["defective"]):
        print(f"      (GPC{len(scan['defective'])}..{len(widths) - 1} DEF/CP map n/a)")
    if not scan["is_turing"]:
        print("      RECONF=[" + ", ".join(hx32(v) for v in scan["reconf"]) +
              "] OVR=[" + ", ".join(hx32(v) for v in scan["ovr"]) + "]")
    print(f"      STAT_GPC={hx32(scan['stat_gpc_raw'])}"
          f"{' [unreadable]' if scan['stat_gpc_bad'] else ''}")
    ptop_bucket = badf_bucket(scan["ptop_fs_status"])
    ptop_tag = f" [{ptop_bucket}]" if ptop_bucket else ""
    print(f"      PTOP_FS_STATUS(0x{PTOP_FS_STATUS:06x})="
          f"{hx32(scan['ptop_fs_status'])}{ptop_tag}")
    print(f"      OPT_GPC_DISABLE={hx32(scan['opt_gpc_disable'])} (bit per GPC)  "
          f"OPT_GPC_DEFECTIVE={hx32(scan['opt_gpc_defective'])} (bit per GPC)")
    if not scan["is_turing"]:
        print("      layers: STATUS = OPT | (RECONF & ~OVR) | CTRL. Orange REC requires "
              "readable planes and clear OPT/CTRL bits. See TPC_RECFG_G100 (0x820788+4g; live GPC0/1 RECONF "
              "on Ada) + Ada GPC6..11 remapped to 0x820B94/0x821218/0x82121C/0x821238/0x82123C/0x82125C "
              "+ RECONF-cancel OVR island 0x820a40+4g; TPC_RECFG_ADA (0x822800+4g) is the "
              "Ada RPR RECONFIG RAM")
    if scan["known"] is not None and scan["known"]["family"] == "ada" and len(widths) >= 12:
        print("      note: Ada GPC10/11 OPT_TPC_GPCn_DISABLE relocated to 0x820BA0/0x820BA4; "
              "GPC8/9 DISABLE at 0x820780/84 (0x3F on a whole-cut GPC, 0 when cut via RECONF); "
              "GPC6..11 RECONF mapped to 0x820B94/0x821218/0x82121C/0x821238/0x82123C/0x82125C")
    _print_tpc_matrix(matrix)
    if print_raw_banks and not scan["is_turing"]:
        print(f"  bank A {TPC_BANK_A:#010x}..: " +
              " ".join(hx32(v) for v in scan["bank_a"]))
        print(f"  bank B {TPC_BANK_B:#010x}.. (+4 = OPT_GPC_DEFECTIVE above): " +
              " ".join(hx32(v) for v in scan["bank_b"]))
    if matrix is None:
        print("  verdict: STAT_GPC unreadable - active counts and cut classification unavailable")
        return
    full = scan["full_tpcs"]
    active = matrix["active_tpcs"]
    if matrix["bad_gpcs"] > 0:
        print(f"  verdict: {matrix['bad_gpcs']} GPC status word(s) unreadable - "
              "active count is partial, rerun before judging")
    elif active == full:
        print(f"  verdict: full die active - {active}/{full} TPC = "
              f"{active * 2}/{scan['full_sms']} SM; no TPC cut")
    else:
        extra = ""
        if matrix["gpc_disabled_tpcs"] > 0:
            extra += f", {matrix['gpc_disabled_tpcs']} in GPC-disabled rows"
        if matrix["unknown_prot_tpcs"] > 0:
            extra += f", {matrix['unknown_prot_tpcs']} OFF with DEF/CP map n/a"
        print(f"  verdict: {active}/{full} TPC active = {active * 2}/{scan['full_sms']} SM; "
              f"{matrix['fuse_off_tpcs']} fuse/OFF, {matrix['reconf_off_tpcs']} RECONF, "
              f"{matrix['defect_tpcs']} DEF (protected){extra}")
        if matrix["disable_off_tpcs"] > 0:
            print(f"  candidate note: {matrix['disable_off_tpcs']} TPC(s) are STATUS-off "
                  f"with no DEF/CP marker ({matrix['fuse_off_tpcs']} fuse/OFF yellow, "
                  f"{matrix['reconf_off_tpcs']} RECONF orange) - surface candidates for an "
                  "OPT/OVR experiment (read-only scan; DEFECT=0 is not a defect-free "
                  "certificate, write path out of scope)")
        if (matrix["defect_tpcs"] > 0 and matrix["disable_off_tpcs"] == 0
                and matrix["unknown_prot_tpcs"] == 0):
            print("  candidate note: every per-TPC cut carries a DEF/CP marker - "
                  "no non-defect candidate in this scan")
        if matrix["unknown_prot_tpcs"] > 0:
            print(f"  caveat: {matrix['unknown_prot_tpcs']} OFF TPC(s) sit in GPCs whose "
                  "DEF/CP masks are unreadable or unmapped - NOT proven candidates")


def dump_tpc(bar):
    """Read-only die-aware per-GPC TPC floorsweep survey (ssdiag 0.9.0 parity)."""
    print("  --- tpc (per-GPC floorsweep; die-aware; STATUS bit n = TPC n of that GPC fused OFF; read-only) ---")
    scan = read_tpc_scan(bar)
    print_tpc_scan(scan, True)
    if (scan["known"] is not None and scan["known"]["name"] == "GA104"
            and scan["matrix"] is not None and scan["matrix"]["active_tpcs"] == 23
            and scan["status"] == [0x30, 0x30, 0x30, 0x30, 0x31, 0x30]):
        print("  ref: STATUS vector matches the standard RTX 3070 (2484) binning map"
              " - byte-identical on two independent samples (#169 aston89, #54 GWASDW123);"
              " 1 TPC cut (GPC4.TPC0) -> 23 active = the 46-SM SKU (STATUS[5:4] sentinel ignored)")


# ---------------------------------------------------------------- GR plan plane
# PGRAPH GPC planning-plane read-only face (issue #237 follow-up; ssdiag parity).
#
# The 621.01 gsp_ga10x.bin register-capture HAL instance at ~0x6126a0..0x613c00
# (capstone RISC-V disasm) loops over 8 GPC slots: each iteration adds 0x10000
# (0x613324 c.lui a5,0x10; 0x613330 c.add s3,a5) and reads fuse words
# STATUS_OPT_TPC_GPC (0x820c38+4*slot) / PES_GPC (0x820dbc+4*slot) plus a
# PGRAPH per-slot block rooted at 0x500000 + 0x10000*slot. The offsets below
# are the exact constants the loop adds to s3 (mechanically extracted).
# Note: this is a trace-only capture routine (read values are serialized to
# the GSP trace/log buffers, never compared; deep-dive result 2026-12-28);
# it is NOT a fuse-vs-planning consistency check. The Ada 12-slot capture
# variant in the same image advances the window base by 0x8000 instead
# (c.lui a5,8 at FO 0x61181a). The #237 reject is SEC2 AHESASC MBOX0=0x9F,
# before GSP-RM GR init (see issue #237 comment 8139534532).
GR_PLAN_SLOT_STRIDE = 0x0001_0000
GR_PLAN_SLOTS = 8
# Dense Turing/Ada windows are indexed over active GPCs: AD102 has 12 GPCs
# (the 621 image's 12-slot Ada capture variant), so the dense sweep must not
# inherit the legacy 8-slot Ampere cap.
GR_PLAN_DENSE_SLOTS = 12
# Turing and Ada GR per-GPC window stride: 0x8000 dense over the active GPCs
# (same window GR_GPC_WINDOW uses; field-proven: TU106 0x512608=GPC2 tpc=6
# while 0x522608 is the first floorswept window; AD107 4060 shows the same
# 0x522608=floorswept / 0x512608=GPC2 aliasing under a 0x10000 sweep). The
# 621 gsp_ga10x image has a 12-slot Ada capture variant that advances the
# window base by 0x8000 (c.lui a5,8 at FO 0x61181a). Ampere keeps the legacy
# 0x10000 8-slot layout until a GA10x sample decides its stride.
GR_PLAN_TURING_STRIDE = 0x0000_8000  # == GR_GPC_UNIT_STRIDE (defined below)
GR_PLAN_UNITS_OFF = 0x0050_2608
GR_PLAN_GATE_OFF = 0x0050_0420
GR_PLAN_STATUS_BASE = 0x0082_0C38
GR_PLAN_PES_BASE = 0x0082_0DBC

# Unconditional per-slot reads of the loop (sorted).
GR_PLAN_MAIN = [
    0x0050_0324, 0x0050_0420, 0x0050_0880, 0x0050_0884, 0x0050_0888, 0x0050_0890, 0x0050_0894,
    0x0050_0898, 0x0050_089c, 0x0050_08a0, 0x0050_08a4, 0x0050_08a8, 0x0050_08b0, 0x0050_08bc,
    0x0050_0c00, 0x0050_0c04, 0x0050_0c08, 0x0050_0c74, 0x0050_1024, 0x0050_1028, 0x0050_2400,
    0x0050_2608, 0x0050_2800, 0x0050_28c0, 0x0050_2c04, 0x0050_2c80, 0x0050_2c84, 0x0050_2c88,
    0x0050_2c8c, 0x0050_2c90, 0x0050_2c98, 0x0050_2c9c, 0x0050_2ca0, 0x0050_2ca4, 0x0050_2cac,
]

# Reads taken when the per-slot gate word 0x500420+0x10000*slot is nonzero
# (0x6128ce bnez a0 -> 0x6135f4); listed on the same per-slot base.
GR_PLAN_COND = [
    0x0050_0400, 0x0050_0404, 0x0050_0408, 0x0050_040c, 0x0050_0410, 0x0050_0414, 0x0050_0418,
    0x0050_041c, 0x0050_0434, 0x0050_0438, 0x0050_0454, 0x0050_0460, 0x0050_0464, 0x0050_046c,
    0x0050_0470, 0x0050_0480, 0x0050_0484, 0x0050_0488, 0x0050_048c, 0x0050_0490, 0x0050_0494,
    0x0050_0498, 0x0050_04a0, 0x0050_04d0, 0x0050_04d4, 0x0050_0500, 0x0050_0504, 0x0050_0600,
    0x0050_0604, 0x0050_060c, 0x0050_0680, 0x0050_0684, 0x0050_0688, 0x0050_068c, 0x0050_0814,
    0x0050_0818, 0x0050_081c, 0x0050_0824, 0x0050_0828, 0x0050_082c, 0x0050_0900, 0x0050_090c,
    0x0050_0910, 0x0050_0970, 0x0050_0974, 0x0050_0b00, 0x0050_0bb8, 0x0050_0bbc, 0x0050_0c80,
    0x0050_0c84, 0x0050_0c88, 0x0050_0c90, 0x0050_0c94, 0x0050_0c98, 0x0050_0c9c, 0x0050_0cf0,
    0x0050_0cf4, 0x0050_0d00, 0x0050_0d10, 0x0050_0d14, 0x0050_0d18, 0x0050_0d1c, 0x0050_0d20,
]


def _gr_plan_cell(v):
    if badf_bucket(v) is not None or v == 0xFFFF_FFFF:
        return red(f"{v:08x}")
    return f"{v:08x}"


def _print_gr_plan_matrix(bar, offs, stride=GR_PLAN_SLOT_STRIDE, cols=GR_PLAN_SLOTS):
    print("    off      " + " ".join(f"s{s:<7d}" for s in range(cols)))
    for off in offs:
        cells = " ".join(_gr_plan_cell(bar.rd(off + stride * s))
                         for s in range(cols))
        print(f"    {off:08x} {cells}")


def _dense_gr_plan_cols(bar, status_gpc_addr):
    """(cols, status_gpc_raw, mask_known, active_mask, full_gpcs) for the
    dense GR plan: (dense unit, physical GPC) mapped via STATUS_OPT_GPC
    (0x00021c1c Turing / 0x00820c1c Ada), same as GR_GPC_WINDOW."""
    boot0 = bar.rd(0)
    ptop_gpc_raw = bar.rd(PTOP_SCAL_NUM_GPCS)
    ptop_tpc_raw = bar.rd(PTOP_SCAL_TPC_GPC)
    ptop_gpc = None
    if _topo_readable(ptop_gpc_raw):
        n = ptop_gpc_raw & 0x1F
        if 1 <= n <= 16:
            ptop_gpc = n
    ptop_tpc = None
    if _topo_readable(ptop_tpc_raw):
        n = ptop_tpc_raw & 0x1F
        if 1 <= n <= 16:
            ptop_tpc = n
    geometry = _topology_geometry(boot0, ptop_gpc, ptop_tpc)
    full = geometry["full_gpcs"] if geometry is not None else GR_PLAN_DENSE_SLOTS
    full_mask = ((1 << full) - 1) if full < 32 else 0xFFFF_FFFF
    status_gpc = bar.rd(status_gpc_addr)
    mask_known = _topo_readable(status_gpc)
    active_mask = (full_mask & ~status_gpc) if mask_known else full_mask
    active = min(bin(active_mask).count("1"), GR_PLAN_DENSE_SLOTS)
    cols = []
    for bit in range(32):
        if len(cols) == active:
            break
        if (active_mask >> bit) & 1:
            cols.append((len(cols), bit))
    return cols, status_gpc, mask_known, active_mask, full


def _gr_plan_blackwell_slots(bar):
    """Blackwell GB20x gr_plan full-die slot count follows PTOP 0x22430;
    fall back to the legacy 8-slot sweep when PTOP is unreadable."""
    raw = bar.rd(PTOP_SCAL_NUM_GPCS)
    if _topo_readable(raw):
        n = raw & 0x1F
        if 1 <= n <= 16:
            return n
    return GR_PLAN_SLOTS


def _blackwell_gr_plan_cols(bar):
    """Blackwell GB20x gr_plan columns: (dense active slot, physical GPC).
    Window addresses advance by 0x10000 per dense active slot; STATUS_TPC/PES
    are indexed by physical GPC (issue #237 5070 Ti)."""
    slots = _gr_plan_blackwell_slots(bar)
    full_mask = ((1 << slots) - 1) if slots < 32 else 0xFFFF_FFFF
    if slots == 0:
        full_mask = 0
    status = bar.rd(AMPADA_STATUS_OPT_GPC)
    active_mask = (full_mask & ~status) if _topo_readable(status) else full_mask
    active = min(bin(active_mask).count("1"), slots)
    cols = []
    for bit in range(32):
        if len(cols) == active:
            break
        if (active_mask >> bit) & 1:
            cols.append((len(cols), bit))
    return cols


def _is_ga10x_consumer_die(boot0):
    """Consumer Ampere GA10x dies (GA102/103/104/106/107) whose per-GPC GR
    windows are field-proven 0x8000 dense over active GPCs. GA100 (0x170) stays
    on the legacy 0x10000 sweep until measured directly."""
    if boot0 in (0, 0xFFFF_FFFF) or badf_bucket(boot0) is not None:
        return False
    return ((boot0 >> 20) & 0xFFF) in (0xB72, 0xB73, 0xB74, 0xB76, 0xB77)


def dump_gr_plan(bar, fam="ada"):
    """Read-only PGRAPH planning-plane per-slot sweep.

    Turing, consumer Ampere (GA10x), and Ada use 0x8000 dense GR windows over
    the active GPCs (same index as GR_GPC_WINDOW), with dense units mapped to
    physical GPCs via STATUS_OPT_GPC; STATUS_TPC is read per physical GPC
    (Ampere GA10x and Ada also read PES at 0x00820dbc+4*g). The 621 gsp_ga10x
    image has a 12-slot dense capture variant advancing the window base by
    0x8000 alongside the 8-slot 0x10000 variant the offsets were extracted from
    (~0x6126xx, trace-only capture). GA100 (0x170) and Hopper (GH100) keep the
    legacy 0x10000 8-slot layout. Blackwell GB20x uses the 0x10000 window
    stride with dense active-GPC slots mapped through STATUS_OPT_GPC (5070 Ti
    active_mask=0x7e: slots 0..5 = GPC1..6) and PES relocated to
    0x00822a78+4*physical_gpc (HAL 67-71).
    """
    if fam.startswith("blackwell"):
        cols = _blackwell_gr_plan_cols(bar)
        slots = len(cols)
        pes_base = GB20X_PES_STATUS_BASE
        print("  --- gr_plan (PGRAPH planning plane per active GPC slot, stride 0x10000; "
              "Blackwell GB20x layout; read-only) ---")
        map_txt = ", ".join(f"slot{slot}->GPC{gpc}" for slot, gpc in cols)
        print(f"  note: word = base + 0x10000*slot ({slots} active GPC slot(s) via "
              f"STATUS_OPT_GPC: {map_txt}); STATUS_TPC/PES use physical GPC index "
              f"(PES at 0x{pes_base:08x}+4*gpc)")
        print("  (0x00820dbc is GA100/Ampere/Ada); 0x50xxxx/0x820c38 reads are the "
              "621 gsp_ga10x HAL footprint")
        print("  (trace-only, not a consistency check).")
        if not cols:
            print("  note: STATUS_OPT_GPC active_mask=0 - no active GPC window to dump")
            return
        gate_any = False
        for slot, gpc in cols:
            s = GR_PLAN_SLOT_STRIDE * slot
            units = bar.rd(GR_PLAN_UNITS_OFF + s)
            gate = bar.rd(GR_PLAN_GATE_OFF + s)
            status_addr = GR_PLAN_STATUS_BASE + 4 * gpc
            status = bar.rd(status_addr)
            if gate not in (0, 0xFFFF_FFFF) and badf_bucket(gate) is None:
                gate_any = True
            if units == 0xFFFF_FFFF or badf_bucket(units) is not None:
                tpc = "??"
            else:
                tpc = f"{units & 0x1f}"
            pes_addr = pes_base + 4 * gpc
            pes = bar.rd(pes_addr)
            print(f"  slot{slot}(GPC{gpc}): UNITS 0x{GR_PLAN_UNITS_OFF + s:08x}={hx32(units)} tpc={tpc}  "
                  f"STATUS_TPC 0x{status_addr:08x}={hx32(status)}  "
                  f"PES 0x{pes_addr:08x}={hx32(pes)}  "
                  f"gate 0x{GR_PLAN_GATE_OFF + s:08x}={hx32(gate)}")
        print(f"  plan words, main path (row = offset, cols = slot0..slot{slots - 1}; "
              "8 hex nibbles; badf/0xffffffff red in color mode):")
        _print_gr_plan_matrix(bar, GR_PLAN_MAIN, GR_PLAN_SLOT_STRIDE, slots)
        if gate_any:
            print("  plan words, branch-taken path (gate 0x500420+0x10000*slot nonzero on some slot):")
            _print_gr_plan_matrix(bar, GR_PLAN_COND, GR_PLAN_SLOT_STRIDE, slots)
        else:
            print("  note: gate(0x500420+0x10000*slot)=0 on all slots - RM takes the main path, conditional cluster not dumped")
        return
    ga10x_dense = fam == "ampere" and _is_ga10x_consumer_die(bar.rd(0))
    if fam in ("turing", "ada") or ga10x_dense:
        if fam == "turing":
            fam_label = "Turing"
            status_base = TURING_STATUS_OPT_TPC_GPC0
            status_gpc_addr = TURING_STATUS_OPT_GPC
            pes_base = None
        elif ga10x_dense:
            fam_label = "Ampere GA10x"
            status_base = GR_PLAN_STATUS_BASE
            status_gpc_addr = AMPADA_STATUS_OPT_GPC
            pes_base = GR_PLAN_PES_BASE
        else:
            fam_label = "Ada"
            status_base = GR_PLAN_STATUS_BASE
            status_gpc_addr = AMPADA_STATUS_OPT_GPC
            pes_base = GR_PLAN_PES_BASE
        cols, status_gpc, mask_known, active_mask, full = _dense_gr_plan_cols(bar, status_gpc_addr)
        active = len(cols)
        print(f"  --- gr_plan (PGRAPH planning plane per active GPC, {fam_label} dense 0x8000 stride; read-only) ---")
        print(f"  note: word = base + 0x8000*unit; {fam_label} GR per-GPC windows are dense over the active GPCs")
        print("  (GR_GPC_WINDOW index; observed TU106/GA104/AD107: 0x512608=unit2, 0x522608=unit4 floorswept). Columns")
        amtxt = (f" active_mask=0x{active_mask:x} active={active}/{full}"
                 if mask_known else " [unreadable; assuming full die]")
        print(f"  are dense units mapped to physical GPCs via STATUS_OPT_GPC(0x{status_gpc_addr:08x})={hx32(status_gpc)}{amtxt}.")
        print("  note: the 0x50xxxx offsets come from the 621 gsp_ga10x GR register-capture HAL loop")
        print("  (~0x6126xx; trace-only reads, not a fuse/planning consistency check); STATUS_TPC read per")
        pes_txt = ", PES at 0x00820dbc+4*g" if pes_base is not None else ""
        print(f"  physical GPC at 0x{status_base:08x}+4*g{pes_txt}.")
        if not cols:
            print("  note: STATUS_OPT_GPC active_mask=0 - no active GPC window to dump")
            return
        gate_any = False
        for slot, gpc in cols:
            s = GR_PLAN_TURING_STRIDE * slot
            units = bar.rd(GR_PLAN_UNITS_OFF + s)
            gate = bar.rd(GR_PLAN_GATE_OFF + s)
            status_addr = status_base + 4 * gpc
            status = bar.rd(status_addr)
            if gate not in (0, 0xFFFF_FFFF) and badf_bucket(gate) is None:
                gate_any = True
            if units == 0xFFFF_FFFF or badf_bucket(units) is not None:
                tpc = "??"
            else:
                tpc = f"{units & 0x1f}"
            if pes_base is not None:
                pes_addr = pes_base + 4 * gpc
                pes = bar.rd(pes_addr)
                print(f"  slot{slot}(GPC{gpc}): UNITS 0x{GR_PLAN_UNITS_OFF + s:08x}={hx32(units)} tpc={tpc}  "
                      f"STATUS_TPC 0x{status_addr:08x}={hx32(status)}  "
                      f"PES 0x{pes_addr:08x}={hx32(pes)}  "
                      f"gate 0x{GR_PLAN_GATE_OFF + s:08x}={hx32(gate)}")
            else:
                print(f"  slot{slot}(GPC{gpc}): UNITS 0x{GR_PLAN_UNITS_OFF + s:08x}={hx32(units)} tpc={tpc}  "
                      f"STATUS_TPC 0x{status_addr:08x}={hx32(status)}  "
                      f"gate 0x{GR_PLAN_GATE_OFF + s:08x}={hx32(gate)}")
        print(f"  plan words, main path (row = offset, cols = dense unit0..{active - 1}; "
              "8 hex nibbles; badf/0xffffffff red in color mode):")
        _print_gr_plan_matrix(bar, GR_PLAN_MAIN, GR_PLAN_TURING_STRIDE, active)
        if gate_any:
            print("  plan words, branch-taken path (gate 0x500420+0x8000*unit nonzero on some unit):")
            _print_gr_plan_matrix(bar, GR_PLAN_COND, GR_PLAN_TURING_STRIDE, active)
        else:
            print("  note: gate(0x500420+0x8000*unit)=0 on all units - RM takes the main path, conditional cluster not dumped")
        return
    status_base = GR_PLAN_STATUS_BASE
    print("  --- gr_plan (PGRAPH planning plane per GPC slot, stride 0x10000; legacy Ampere layout; read-only) ---")
    print("  note: word = base + 0x10000*slot (8 slots); the 0x50xxxx/0x820c38/0x820dbc reads are the")
    print("  621 gsp_ga10x register-capture HAL footprint (trace-only, not a consistency check).")
    if fam == "hopper":
        print("  note: Hopper GH100 uses this 0x10000 physical-slot stride (H200 2026-12-28 field:")
        print("  0x502608/0x512608/0x522608/0x532608 valid; the 0x8000 dense stride aliases onto garbage)")
    gate_any = False
    for slot in range(GR_PLAN_SLOTS):
        s = GR_PLAN_SLOT_STRIDE * slot
        units = bar.rd(GR_PLAN_UNITS_OFF + s)
        gate = bar.rd(GR_PLAN_GATE_OFF + s)
        status = bar.rd(status_base + 4 * slot)
        if gate not in (0, 0xFFFF_FFFF) and badf_bucket(gate) is None:
            gate_any = True
        if units == 0xFFFF_FFFF or badf_bucket(units) is not None:
            tpc = "??"
        else:
            tpc = f"{units & 0x1f}"
        pes = bar.rd(GR_PLAN_PES_BASE + 4 * slot)
        print(f"  slot{slot}: UNITS 0x{GR_PLAN_UNITS_OFF + s:08x}={hx32(units)} tpc={tpc}  "
              f"STATUS_TPC 0x{status_base + 4 * slot:08x}={hx32(status)}  "
              f"PES 0x{GR_PLAN_PES_BASE + 4 * slot:08x}={hx32(pes)}  "
              f"gate 0x{GR_PLAN_GATE_OFF + s:08x}={hx32(gate)}")
    print("  plan words, main path (row = offset, cols = slot0..slot7; 8 hex nibbles; badf/0xffffffff red in color mode):")
    _print_gr_plan_matrix(bar, GR_PLAN_MAIN)
    if gate_any:
        print("  plan words, branch-taken path (gate 0x500420+0x10000*slot nonzero on some slot):")
        _print_gr_plan_matrix(bar, GR_PLAN_COND)
    else:
        print("  note: gate(0x500420+0x10000*slot)=0 on all slots - RM takes the main path, conditional cluster not dumped")


def badf_bucket(v):
    """ssdiag 0.6.x classification: 0xBADF5040 privilege violation,
    0xBADF1100 undecoded, 0xBADF20xx floorswept, all-ones no decode."""
    if v == 0xFFFF_FFFF:
        return "NO_DECODE"
    if (v >> 16) != 0xBADF:
        return None
    lo = v & 0xFFFF
    if v == 0xBADF_5040:
        return "PRIV_VIOLATION"
    if lo == 0x1100:
        return "BADF_UNDECODED"
    if (lo >> 8) == 0x20:
        return "BADF_FLOORSWEPT"
    return "BADF"


def decode_ss(v, width):
    # 4-bit fields: bit3 = override-enable, bits[2:0] = rate (0 full 1 half 2 quarter 3 eighth)
    names = {0: "full", 1: "1/2", 2: "1/4", 3: "1/8"}
    fields = []
    for i in range(width):
        nib = (v >> (4 * i)) & 0xF
        if nib == 0:
            fields.append(".")
        elif nib & 0x8:
            fields.append(names.get(nib & 7, "?") + "*")
        else:
            fields.append("r%d" % (nib & 7))
    return " ".join(fields)


def rrow(bar, rows, plm_suffix="PLM"):
    for name, off in rows:
        v = bar.rd(off)
        note = f" ({decode_plm(v)})" if name.endswith(plm_suffix) else ""
        b = badf_bucket(v)
        tag = f" [{b}]" if b else ""
        print(f"  {name:<22} = {hx32(v)}{note}{tag}")


def _cfg_read(devpath):
    try:
        with open(os.path.join(devpath, "config"), "rb") as f:
            return f.read(4096)
    except OSError as e:
        return e


def _u16(buf, off):
    if off < 0 or off + 2 > len(buf):
        return None
    return int.from_bytes(buf[off:off + 2], "little")


def _u32(buf, off):
    if off < 0 or off + 4 > len(buf):
        return None
    return int.from_bytes(buf[off:off + 4], "little")


def _bdf_of(devpath):
    name = os.path.basename(os.path.realpath(devpath))
    try:
        if ":" not in name or "." not in name:
            return None
        dom, rest = name.split(":", 1)
        bus, rest = rest.split(":", 1)
        dev, fn = rest.split(".", 1)
        return int(bus, 16), int(dev, 16), int(fn, 16)
    except ValueError:
        return None


def _gen_name(g):
    return {1: "Gen1", 2: "Gen2", 3: "Gen3", 4: "Gen4", 5: "Gen5",
            0: "Gen1?0"}.get(g, f"Gen?{g}")


def read_rebar(devpath):
    """Config-space ReBAR + PCIe link-cap probe (ssdiag 0.8.19 parity).

    Linux reads the same bytes through sysfs config (root). The decode is
    identical to the loader/ssdiag: {CAP, CTRL} pairs at +4/+8, count in
    first CTRL[7:5], CTRL[12:8] size_idx (1 MiB << n), CAP bit n = 2^n MB.
    """
    bdf = _bdf_of(devpath)
    bstr = f"{bdf[0]:02x}:{bdf[1]:02x}.{bdf[2]}" if bdf else "??:??.?"
    cfg = _cfg_read(devpath)
    if isinstance(cfg, OSError):
        print(f"  {tag('config-space ReBAR:')} {yellow(f'config space unreadable ({cfg}) - skipped')}")
        return
    hdr = f"config-space ReBAR (bus {bdf[0]:02x} dev {bdf[1]:02x} fn {bdf[2]}):" if bdf else "config-space ReBAR:"
    off, found, ff_stop, pcie_off = 0x100, False, None, None
    for _ in range(48):
        hdrw = _u32(cfg, off)
        if hdrw is None:
            break
        cid = hdrw & 0xFFFF
        if cid == 0:
            break
        if cid == 0xFFFF:
            ff_stop = off
            break
        nxt = (hdrw >> 20) & 0xFFF
        if cid == 0x0010 and pcie_off is None:
            pcie_off = off
        if cid == 0x0015:
            first_ctrl = _u32(cfg, off + 8) or 0
            n_bars = (first_ctrl >> 5) & 0x7
            print(f"  {tag(hdr)} cap @{cyan(f'{off:#06x}')} - {green(str(n_bars)) if n_bars > 0 else yellow(str(n_bars))} resizable BAR(s)")
            for b in range(n_bars):
                cap = _u32(cfg, off + 4 + 8 * b) or 0
                ctrl = _u32(cfg, off + 8 + 8 * b) or 0
                size_idx = (ctrl >> 8) & 0x1F
                supported = []
                for bit in range(23, 3, -1):
                    if cap & (1 << bit):
                        mib = 1 << (bit - 4)
                        supported.append(f"{mib // 1024}G" if mib >= 1024 else f"{mib}M")
                print(f"  {paint('1;36', f'BAR{ctrl & 7}')} supported [{cyan('/'.join(supported))}] "
                      f"current {yellow(str(1 << size_idx))} MiB (size_idx {yellow(str(size_idx))})")
            found = True
            break
        if nxt < 0x100:
            break
        if nxt > 0xFFC:
            ff_stop = nxt
            break
        off = nxt
    if ff_stop is not None:
        print(f"  {tag(hdr)} {yellow(f'extended config reads all-FF at {ff_stop:#06x} - SR-IOV VF / virtualized function, extended caps unreadable here')}")
    elif not found:
        msg = ("no 0x15 capability - card does not advertise resizable BAR "
               "(A4G/ReBAR board settings cannot resize this card's BAR1)")
        print(f"  {tag(hdr)} {yellow(msg)}")
    # Link capability line: LnkSta is THE criterion (LnkCap can read Gen2
    # while the link still trains Gen1; sysfs max_link_speed lies too).
    if pcie_off is None:
        p = (_u16(cfg, 0x34) or 0) & 0xFF
        for _ in range(24):
            if p == 0 or p > 0xFC or p + 4 > len(cfg):
                break
            h = _u16(cfg, p) or 0
            if h & 0xFF == 0x10:
                pcie_off = p
                break
            p = (h >> 8) & 0xFF
    if pcie_off is not None:
        devcap = _u32(cfg, pcie_off + 0x04) or 0
        flr_s = green("FLReset+") if (devcap & (1 << 28)) else yellow("FLReset-")
        lnkcap = _u32(cfg, pcie_off + 0x0C) or 0
        ctl_sta = _u32(cfg, pcie_off + 0x10) or 0
        cap2 = _u32(cfg, pcie_off + 0x2C) or 0
        ctl2_sta2 = _u32(cfg, pcie_off + 0x30) or 0
        mls = lnkcap & 0xF
        mlw = (lnkcap >> 4) & 0x3F
        dlllarc = bool(lnkcap & (1 << 20))
        sta = (ctl_sta >> 16) & 0xFFFF
        cls = sta & 0xF
        nlw = (sta >> 4) & 0x3F
        tls = ctl2_sta2 & 0xF
        speeds = ",".join(_gen_name(bit) for bit in range(1, 8)
                          if cap2 & (1 << bit)) or "none"
        downgrade = " (downgraded)" if nlw != 0 and nlw != mlw else ""
        cap_s = f"{_gen_name(mls)} x{mlw}{' DLLLARC+' if dlllarc else ''}"
        sta_s = f"{_gen_name(cls)} x{nlw}{downgrade}"
        sta_c = red(sta_s) if downgrade else green(sta_s)
        print(f"  {tag('config-space link caps (' + bstr + '):')} "
              f"LnkCap max {cyan(cap_s)} | LnkSta {sta_c} | "
              f"LnkCap2 [{cyan(speeds)}] | LnkCtl2 TLS {cyan(_gen_name(tls))} | "
              f"DevCap {hx32(devcap)} ({flr_s})")
    else:
        print(f"  {tag('config-space link caps:')} {yellow('no PCIe capability (0x10) found in the chain - skipped')}")


def print_xve_reset(devpath):
    cfg = _cfg_read(devpath)
    bdf = _bdf_of(devpath)
    if isinstance(cfg, OSError) or cfg is None:
        print(f"  {tag('XVE-RESET (config 0x700):')} {yellow('config space unreadable - skipped')}")
        return
    if bdf:
        vid = _u16(cfg, 0) or 0
        did = _u16(cfg, 2) or 0
        want_did = _read(os.path.join(devpath, "device"))
        try:
            want = int(want_did, 16) & 0xFFFF
        except ValueError:
            want = did
        if vid != 0x10DE or (want and did != want):
            print(f"  {tag('XVE-RESET (config 0x700):')} {yellow('ECAM page is not this function - skipped')}")
            return
    v = _u32(cfg, 0x700) or 0
    if v in (0, 0xFFFF_FFFF):
        print(f"  {tag('XVE-RESET (config 0x700):')} = {hx32(v)} ({yellow('no XVE reset-control window')})")
        return
    decoupled = ((v >> 17) & 1) == 0
    sw_rst = _u32(cfg, 0x718)
    sw_rst_s = (f" | SW_RESET (0x718) = {hx32(sw_rst)}"
                if sw_rst is not None and sw_rst not in (0, 0xFFFF_FFFF) else "")
    print(f"  {tag('XVE-RESET (config 0x700):')} = {hx32(v)} bit17={yellow(str((v >> 17) & 1))} "
          f"({green('hot/fundamental reset decoupled (bench sample; read-only witness)') if decoupled else yellow('coupling bit set')}){sw_rst_s}")


def _resource1_size(devpath):
    """Assigned length of BAR1 from sysfs resource; None when unassigned."""
    try:
        with open(os.path.join(devpath, "resource")) as f:
            for idx, ln in enumerate(f):
                if idx != 1:
                    continue
                parts = ln.split()
                if len(parts) >= 2:
                    start, end = int(parts[0], 16), int(parts[1], 16)
                    if start and end >= start:
                        return end - start + 1
                return None
    except (OSError, ValueError):
        pass
    return None


def _map_resource1(devpath, offset, length=0x1000, writable=False):
    """Map a page of BAR1 via sysfs resource1 at a resource-relative page."""
    size = _resource1_size(devpath)
    if size is None or offset < 0 or offset + length > size:
        raise OSError("BAR1 offset outside the assigned resource")
    path = os.path.join(devpath, "resource1")
    f = open(path, "r+b" if writable else "rb", buffering=0)
    try:
        m = mmap.mmap(f.fileno(), length, offset=offset)
    except OSError:
        f.close()
        raise
    return f, m


def _bar1_cfg(devpath):
    cfg = _cfg_read(devpath)
    if isinstance(cfg, OSError):
        return None, cfg
    lo = _u32(cfg, 0x14) or 0
    hi = _u32(cfg, 0x18) or 0
    base = ((hi & 0xFFFFFFFF) << 32) | (lo & 0xFFFFFFF0)
    return base, cfg


def bar1_scan_probe(devpath):
    base, cfg = _bar1_cfg(devpath)
    if cfg is None:
        print("BAR1-SCAN: config space unreadable - skipped")
        return
    if isinstance(cfg, OSError):
        print(f"BAR1-SCAN: config space unreadable ({cfg}) - skipped")
        return
    ctl = _u32(cfg, 0xBC0) or 0
    idx = (ctl >> 8) & 0x1F
    aperture_mib = 1 << idx if idx < 40 else 0
    print(f"BAR1-SCAN: config control 0xbc0 = {ctl:#010x} -> hardware aperture "
          f"{aperture_mib} MiB (size_idx {idx})")
    print(f"BAR1-SCAN: config 0x610 override = {_u32(cfg, 0x610) or 0:#010x} "
          "(cleared by driver init if not 0x?c80)")
    print(f"BAR1-SCAN: BAR1 base = {base:#x} (cfg 0x14={_u32(cfg, 0x14) or 0:#010x} "
          f"0x18={_u32(cfg, 0x18) or 0:#010x})")
    if base == 0:
        print("BAR1-SCAN: BAR1 unassigned - boundary scan skipped")
        return
    print("BAR1-SCAN: aperture boundary scan (16 dwords per offset; all-ff = beyond decode):")
    offs_mib = [256, 384, 512, 768, 1024, 1536, 2048, 3072, 4096, 6144,
                8192, 12288, 16384, 24576, 31744]
    print("BAR1-SCAN: content samples below are NON-AUTHORITATIVE for decode: "
          "all-ff may be unwritten VRAM (ff content), and reads beyond the aperture "
          "may alias (address bits truncated, aperture repeats) or return non-ff "
          "abort data. The control 0xbc0 readback above is the authoritative aperture.")
    for mib in offs_mib:
        page = (mib << 20) & ~0xFFF
        try:
            f, m = _map_resource1(devpath, page, 0x1000, writable=False)
        except OSError:
            print(f"BAR1-SCAN: +{mib:5} MiB: map failed")
            continue
        try:
            ff = sum(1 for i in range(16)
                     if int.from_bytes(m[i * 4:i * 4 + 4], "little") == 0xFFFF_FFFF)
        finally:
            m.close()
            f.close()
        zone = "inside" if mib < aperture_mib else "beyond"
        if ff == 16:
            verdict = "content=ff (unwritten VRAM or undecoded - ambiguous)"
        elif ff == 0:
            verdict = ("content non-ff (aliasing/abort data possible beyond "
                       "aperture - not decode proof)")
        else:
            verdict = "mixed content"
        print(f"BAR1-SCAN: +{mib:5} MiB [{zone}]: {verdict} ({ff}/16 ff)")
    print("BAR1-SCAN: authoritative aperture = the control 0xbc0 readback above; "
          "content samples are informational only (field-proven: +384 MiB inside a "
          "512 MiB aperture read all-ff while +31 GiB beyond it read non-ff)")


def bar1_scan_write(devpath):
    base, cfg = _bar1_cfg(devpath)
    if isinstance(cfg, OSError) or cfg is None:
        print(f"BAR1-SCAN-W: config space unreadable ({cfg}) - skipped")
        return
    if base == 0:
        print("BAR1-SCAN-W: BAR1 unassigned - probe skipped")
        return
    ctl = _u32(cfg, 0xBC0) or 0
    idx = (ctl >> 8) & 0x1F
    print(f"BAR1-SCAN-W: BAR1 base {base:#x}, aperture "
          f"{1 << idx if idx < 40 else 0} MiB (size_idx {idx}) - "
          "LIVE-GPU write-differentiate, 4 points x (read/flip/readback/restore/confirm)")
    aperture_mib = 1 << idx if idx < 40 else 0
    points_mib = [1024, 8192, 16384, 31744]
    flipped = []
    restore_failed = False
    for mib in points_mib:
        if mib >= aperture_mib:
            print(f"BAR1-SCAN-W: +{mib:5} MiB: skipped (outside decoded "
                  f"aperture {aperture_mib} MiB - never write outside BAR1)")
            continue
        off = (mib << 20) + 0x800
        page = off & ~0xFFF
        try:
            f, m = _map_resource1(devpath, page, 0x1000, writable=True)
        except OSError:
            print(f"BAR1-SCAN-W: +{mib:5} MiB: map failed")
            continue
        try:
            pos = off & 0xFFF
            orig = int.from_bytes(m[pos:pos + 4], "little")
            flip = orig ^ (0x9E37_79B9 ^ (mib & 0xFFFF_FFFF))
            flip &= 0xFFFF_FFFF
            m[pos:pos + 4] = flip.to_bytes(4, "little")
            rb = int.from_bytes(m[pos:pos + 4], "little")
            m[pos:pos + 4] = orig.to_bytes(4, "little")
            back = int.from_bytes(m[pos:pos + 4], "little")
        finally:
            m.close()
            f.close()
        stuck = rb == flip
        restored = back == orig
        if not restored:
            restore_failed = True
        print(f"BAR1-SCAN-W: +{mib:5} MiB: orig {orig:#010x} -> flip {flip:#010x} "
              f"-> rb {rb:#010x} -> restore {back:#010x} "
              f"{'[flip STUCK = decode+write]' if stuck else '[flip lost = abort/RO/aliased-to-ro]'} "
              f"{'[restore OK]' if restored else '[RESTORE FAILED - 4 bytes altered]'}")
        if stuck:
            flipped.append((mib, flip))
    if len(flipped) >= 2:
        distinct = len({v for _m, v in flipped})
        print(f"BAR1-SCAN-W: verdict: {len(flipped)}/4 points decode+write; "
              f"{distinct} distinct flipped values across points -> "
              f"{'INDEPENDENT storage per point - real decoded aperture (no aliasing)' if distinct == len(flipped) else 'SHARED storage - aliased window (truncated addresses)'}")
    else:
        print("BAR1-SCAN-W: verdict: fewer than 2 points accepted the flip - "
              "cannot discriminate aliasing; the aperture may be RO-mapped by "
              "the driver (BAR1 as write-combined display surface) or entirely "
              "windowed")
    return not restore_failed


# ---------------------------------------------------------------------------
# Topology diagnostics (ssdiag parity, read-only): GR_TOPO / PTOP / PRI
# ringmaster whole-GPC cross-checks. All words are 32-bit BAR0 reads; badf /
# all-ones values are bucketed with badf_bucket() before any decode.
#   - GR_TOPO 0x00409604 = envytools gf100_hub_ctxctl UNITS:
#       bits[4:0] GPC_COUNT, bits[20:16] ROP_COUNT; byte3 is the FBIO slot
#       count (bus/32, field-calibrated), byte1 raw/unknown.
#   - GR GPC unit 0x00502608 + 0x8000*g = gf100_gpc_ctxctl UNITS (+0x2608):
#       bits[4:0] TPC_COUNT, bits[20:16] UNK_ZCULL_COUNT raw.
#   - Per-GPC window (P0 GPC0 power/routing probe, read-only):
#       +0x0c = 0x00502614 + 0x8000*g RED_SWITCH (PAUSE_GPC bit1,
#         POWER_GPC bit5, ENABLE_GPC bit9, UNK11 bit11);
#       +0x10 = 0x00502618 + 0x8000*g MYINDEX/GPCID.
#   - PRI ringmaster 0x0012xxxx: fields per the nvgpu hwref PRI ringmaster
#       definitions (RING_ENUM_*, RING_COMMAND, RING_DEBUG, GPC_RS_MAP).
GR_TOPO_UNITS = 0x0040_9604
PTOP_SCAL_NUM_GPCS = 0x0002_2430
PTOP_SCAL_TPC_GPC = 0x0002_2434
GR_GPC_UNIT_BASE = 0x0050_2608
# Hopper GH100 and Blackwell GB20x use the 0x10000 physical-slot stride for
# GR_GPC_WINDOW (2026-12-28 H200 and GB20x scans: 0x502608/0x512608/...
# valid records; the 0x8000 dense stride aliases onto 0x50a608/0x51a608/...
# garbage and misses the upper physical slots).
GR_GPC_UNIT_STRIDE_PHYSICAL = 0x0001_0000
GR_GPC_UNIT_STRIDE_HOPPER = GR_GPC_UNIT_STRIDE_PHYSICAL  # legacy alias
GR_GPC_RED_SWITCH_BASE = 0x0050_2614
GR_GPC_MYINDEX_BASE = 0x0050_2618
GR_GPC_UNIT_STRIDE = 0x0000_8000
TURING_STATUS_OPT_GPC = 0x0002_1C1C
TURING_STATUS_OPT_TPC_GPC0 = 0x0002_1C38
# Turing OPT maps GA100-class 0x820xxx - 0x7FF000 -> 0x21xxx:
# 0x820350 -> 0x21350 and 0x8205c4 -> 0x215c4 (loader cmp_fuse_core.rs).
TURING_OPT_GPC_DISABLE = 0x0002_1350
TURING_OPT_GPC_DEFECTIVE = 0x0002_15C4
AMPADA_STATUS_OPT_GPC = 0x0082_0C1C
RING_COMMAND = 0x0012_004C
RING_START_RESULTS = 0x0012_0050
RING_INTERRUPT_STATUS0 = 0x0012_0058
RING_INTERRUPT_STATUS1 = 0x0012_005C
RING_GLOBAL_CTL = 0x0012_0060
RING_DEBUG = 0x0012_0068
RING_ENUM_LTC = 0x0012_006C
RING_ENUM_SYS = 0x0012_0070
RING_ENUM_FBP = 0x0012_0074
RING_ENUM_GPC = 0x0012_0078
RING_RESET_PLM = 0x0012_00A0
RING_PRIV_LEVEL_MASK = 0x0012_00A4
GPC_RS_MAP_BASE = 0x0012_00C0
GPC_RS_MAP_COUNT = 12


def _topo_readable(v):
    """Non-poison word (badf buckets and all-ones fill are unreadable)."""
    return v != 0xFFFF_FFFF and badf_bucket(v) is None


def _topo_badf_only(v):
    """PLM words: 0xffffffff is a valid OPEN value, not unreadable."""
    if v == 0xFFFF_FFFF:
        return None
    return badf_bucket(v)


def _topo_unreadable_label(v):
    # ssdiag parity: topology plain words distinguish all-ones fill from the
    # badf poison bucket (PLM words use _topo_badf_only where all-ones = OPEN).
    if v == 0xFFFF_FFFF:
        return "ALL_ONES_UNREADABLE"
    return badf_bucket(v)


def _topo_fmt(v):
    b = _topo_unreadable_label(v)
    return f"{v:#010x} [{b}]" if b else f"{v:#010x}"


def _topology_family(boot0, fam):
    known = die_by_boot0(boot0)
    if known is not None:
        return "turing" if known["family"] == "turing" else "ampada"
    if fam == "turing":
        return "turing"
    if fam in ("ampere", "ada", "hopper") or (fam and fam.startswith("blackwell")):
        return "ampada"
    return "unknown"


def _gr_window_stride(fam):
    """GR_GPC_WINDOW window stride: Hopper/Blackwell use 0x10000 spacing,
    Turing/Ada the 0x8000 spacing."""
    return (GR_GPC_UNIT_STRIDE_PHYSICAL
            if fam == "hopper" or (fam and fam.startswith("blackwell"))
            else GR_GPC_UNIT_STRIDE)


def _gr_window_is_physical_slot(fam):
    """Only Hopper GH100 keeps physical-slot ordering (all-active field
    sample). Blackwell GB20x packs active GPCs densely into window slots
    0..active-1 and maps them through STATUS_OPT_GPC (issue #237 5070 Ti
    active_mask=0x7e: slots 0..5 = GPC1..6, slot6 floorswept)."""
    return fam == "hopper"


def _topology_family_label(family):
    # ssdiag TopoFamily::label() parity.
    return {
        "turing": "turing",
        "ampada": "ampere/ada/blackwell/hopper",
        "unknown": "unmapped",
    }.get(family, family)


def _topology_geometry(boot0, ptop_gpc, ptop_tpc):
    """Known die table first; otherwise a sane PTOP uniform layout. No 8x6
    fallback: unknown die + unreadable PTOP stays None (conservative)."""
    known = die_by_boot0(boot0)
    if known is not None:
        widths = tuple(known["widths"])
        return {
            "label": known["name"],
            "widths": widths,
            "full_gpcs": len(widths),
            "source": "die table",
        }
    if ptop_gpc is not None and ptop_tpc is not None:
        if 1 <= ptop_gpc <= 16 and 1 <= ptop_tpc <= 16:
            return {
                "label": f"die-0x{(boot0 >> 20) & 0xFFF:03x}",
                "widths": tuple([ptop_tpc] * ptop_gpc),
                "full_gpcs": ptop_gpc,
                "source": "PTOP",
            }
    return None


def ring_cmd_name(cmd):
    return {
        0: "NO_CMD", 1: "START_RING", 2: "ACK_INTERRUPT",
        3: "ENUMERATE_STATIONS", 4: "ENUMERATE_AND_START_RING",
        5: "NO_TAG_ENUMERATE_AND_START_RING",
    }.get(cmd, "UNKNOWN")


def ring_bc_grp_name(group):
    return {
        0: "ALL", 1: "GPC", 2: "FBP", 3: "SYS", 4: "L2", 6: "SYSC",
        8: "NO_TAG_ALL", 9: "NO_TAG_GPC", 10: "NO_TAG_FBP",
        11: "NO_TAG_SYS", 12: "NO_TAG_L2", 14: "NO_TAG_SYSC",
    }.get(group, "UNKNOWN")


def ring_intr0_fault_names(v):
    out = []
    for bit, name in (
        (0, "RING_START_CONN_FAULT"), (1, "DISCONNECT_FAULT"),
        (2, "OVERFLOW_FAULT"), (3, "RING_ENUMERATION_FAULT"),
        (4, "GPC_RS_MAP_CONFIG_FAULT"), (8, "GBL_WRITE_ERROR_SYS"),
        (10, "GBL_WRITE_ERROR_SYSC"),
    ):
        if (v >> bit) & 1:
            out.append(name)
    if (v >> 16) & 0xFFFF:
        out.append("GBL_WRITE_ERROR_FBP")
    return out


def decode_ring_intr0(v):
    parts = list(ring_intr0_fault_names(v))
    fbp = (v >> 16) & 0xFFFF
    if fbp:
        parts.append(f"GBL_WRITE_ERROR_FBP=0x{fbp:04x}")
    other = v & (~0xFFFF_051F & 0xFFFF_FFFF)
    if other:
        parts.append(f"other=0x{other:08x} raw")
    return "faults=none" if not parts else "faults=[" + ",".join(parts) + "]"


def ring_gpc_bits(mask):
    bits = [str(b) for b in range(32) if (mask >> b) & 1]
    return "none" if not bits else "[" + ",".join(bits) + "]"


def decode_ring_plm_fields(v):
    return (
        f"read_prot=0x{v & 0xF:x} write_prot=0x{(v >> 4) & 0xF:x} "
        f"rd_viol={(v >> 8) & 1} wr_viol={(v >> 9) & 1} "
        f"src_rd_ctrl={(v >> 10) & 1} src_wr_ctrl={(v >> 11) & 1} "
        f"src_en=0x{(v >> 12) & 0xFFFFF:05x}"
    )


def decode_ring_debug(v):
    map_status = v & 0xFFF
    state = (v >> 28) & 0x7
    timeout = (v >> 24) & 0xF
    other = v & (~0x7F00_0FFF & 0xFFFF_FFFF)
    out = f"gpc_rs_map_status=0x{map_status:03x}"
    if map_status == 0:
        out += " (INVALID)"
    out += f" rs_map_state={state}"
    out += " (INVALID)" if state == 0 else " (raw)"
    out += f" rs_map_timeout={timeout}"
    if other:
        out += f" other=0x{other:08x} raw"
    return out


def decode_gpc_red_switch(v):
    pause = (v >> 1) & 1
    power = (v >> 5) & 1
    enable = (v >> 9) & 1
    unk11 = (v >> 11) & 1
    known = (1 << 1) | (1 << 5) | (1 << 9) | (1 << 11)
    other = v & ~known & 0xFFFF_FFFF
    out = f"PAUSE_GPC={pause} POWER_GPC={power} ENABLE_GPC={enable}"
    if unk11:
        out += f" UNK11={unk11}"
    if other:
        out += f" other=0x{other:08x} raw"
    return out


def decode_gpc_rs_map_entry(v):
    smc_en = (v >> 31) & 1
    engine_id_b8 = (v >> 8) & 1
    local_cluster = v & 0xF
    other = v & (~((1 << 31) | (1 << 8) | 0xF) & 0xFFFF_FFFF)
    return (
        f"smc_en={smc_en} smc_engine_id_b8={engine_id_b8} "
        f"local_cluster={local_cluster} other=0x{other:08x} raw"
    )


def _read_ring_words(bar):
    return {
        "command": bar.rd(RING_COMMAND),
        "start_results": bar.rd(RING_START_RESULTS),
        "intr0": bar.rd(RING_INTERRUPT_STATUS0),
        "intr1": bar.rd(RING_INTERRUPT_STATUS1),
        "global_ctl": bar.rd(RING_GLOBAL_CTL),
        "debug": bar.rd(RING_DEBUG),
        "enum_ltc": bar.rd(RING_ENUM_LTC),
        "enum_sys": bar.rd(RING_ENUM_SYS),
        "enum_fbp": bar.rd(RING_ENUM_FBP),
        "enum_gpc": bar.rd(RING_ENUM_GPC),
        "reset_plm": bar.rd(RING_RESET_PLM),
        "priv_level_mask": bar.rd(RING_PRIV_LEVEL_MASK),
        "gpc_rs_map": [bar.rd(GPC_RS_MAP_BASE + 4 * i)
                       for i in range(GPC_RS_MAP_COUNT)],
    }


def analyze_topology(bar, boot0, fam):
    """Read-only GR_TOPO / PTOP / PRI ringmaster topology analysis."""
    die_id = (boot0 >> 20) & 0xFFF
    family = _topology_family(boot0, fam)

    ptop_gpc_raw = bar.rd(PTOP_SCAL_NUM_GPCS)
    ptop_tpc_raw = bar.rd(PTOP_SCAL_TPC_GPC)
    ptop_gpc = None
    if _topo_readable(ptop_gpc_raw):
        n = ptop_gpc_raw & 0x1F
        if 1 <= n <= 16:
            ptop_gpc = n
    ptop_tpc = None
    if _topo_readable(ptop_tpc_raw):
        n = ptop_tpc_raw & 0x1F
        if 1 <= n <= 16:
            ptop_tpc = n
    geometry = _topology_geometry(boot0, ptop_gpc, ptop_tpc)

    gr_raw = bar.rd(GR_TOPO_UNITS)
    gr_readable = _topo_readable(gr_raw)
    gr_gpc_count = (gr_raw & 0x1F) if gr_readable else None
    gr_rop_partitions = ((gr_raw >> 16) & 0x1F) if gr_readable else None
    gr_fbio_slots = ((gr_raw >> 24) & 0xFF) if gr_readable else None
    gr_byte1 = ((gr_raw >> 8) & 0xFF) if gr_readable else None

    if family == "turing":
        status_gpc_addr = TURING_STATUS_OPT_GPC
        status_tpc_base = TURING_STATUS_OPT_TPC_GPC0
        opt_gpc_disable_addr = TURING_OPT_GPC_DISABLE
        opt_gpc_defective_addr = TURING_OPT_GPC_DEFECTIVE
    elif family == "ampada":
        status_gpc_addr = AMPADA_STATUS_OPT_GPC
        status_tpc_base = TPC_STATUS_BASE
        opt_gpc_disable_addr = OPT_GPC_DISABLE
        opt_gpc_defective_addr = OPT_GPC_DEFECTIVE
    else:
        status_gpc_addr = None
        status_tpc_base = None
        opt_gpc_disable_addr = None
        opt_gpc_defective_addr = None

    status_gpc_raw = bar.rd(status_gpc_addr) if status_gpc_addr is not None else 0
    status_gpc_readable = (status_gpc_addr is not None
                           and _topo_readable(status_gpc_raw))
    opt_gpc_disable_raw = (bar.rd(opt_gpc_disable_addr)
                           if opt_gpc_disable_addr is not None else 0)
    opt_gpc_defective_raw = (bar.rd(opt_gpc_defective_addr)
                             if opt_gpc_defective_addr is not None else 0)

    status_disabled_mask = None
    status_active_mask = None
    status_ignored_bits = None
    expected_active_gpc = None
    if status_gpc_readable and geometry is not None:
        full = geometry["full_gpcs"]
        limit = 0xFFFF_FFFF if full >= 32 else ((1 << full) - 1 if full else 0)
        disabled = status_gpc_raw & limit
        active = limit & ~disabled
        status_disabled_mask = disabled
        status_active_mask = active
        ignored = status_gpc_raw & (~limit & 0xFFFF_FFFF)
        if ignored:
            status_ignored_bits = ignored
        expected_active_gpc = active.bit_count()

    gr_units = []
    gr_tpc_sum_readable = 0
    gr_tpc_partial = False
    status_active_tpcs = None
    status_active_tpcs_partial = False
    status_active_per_gpc = []
    physical_slots = _gr_window_is_physical_slot(fam)
    gr_unit_stride = _gr_window_stride(fam)
    if geometry is not None:
        # nvdriver's GR init loops `index in 0..RING_ENUM_GPC` and resolves
        # each dense GR unit index to a physical GPC via the nth set bit of
        # the active-GPC fuse mask (`gr_init.rs` `_nv033435rm`). Reading all
        # full-die windows instead makes units past the active count look
        # like floor-swept "missing GPCs" and mislabels shifted masks.
        if physical_slots:
            # Hopper GH100 keeps physical-slot indexing (all-active field
            # sample); Blackwell GB20x packs active GPCs densely (5070 Ti
            # active_mask=0x7e: slots 0..5 = GPC1..6, slot6 floorswept).
            scan_count = geometry["full_gpcs"]
        elif expected_active_gpc is not None:
            scan_count = min(expected_active_gpc, geometry["full_gpcs"])
        elif gr_gpc_count is not None:
            scan_count = min(gr_gpc_count, geometry["full_gpcs"]) if gr_gpc_count > 0 else 0
        else:
            scan_count = geometry["full_gpcs"]

        def physical_gpc_for_unit(unit):
            if physical_slots:
                return unit
            if status_active_mask is not None:
                seen = 0
                for bit in range(32):
                    if (status_active_mask >> bit) & 1:
                        if seen == unit:
                            return bit
                        seen += 1
            return unit

        for unit in range(scan_count):
            addr = GR_GPC_UNIT_BASE + gr_unit_stride * unit
            raw = bar.rd(addr)
            readable = _topo_readable(raw)
            tpc_count = (raw & 0x1F) if readable else None
            word4 = ((raw >> 16) & 0x1F) if readable else None
            if tpc_count is not None:
                gr_tpc_sum_readable += tpc_count
            else:
                gr_tpc_partial = True
            rs_addr = GR_GPC_RED_SWITCH_BASE + gr_unit_stride * unit
            rs_raw = bar.rd(rs_addr)
            rs_readable = _topo_readable(rs_raw)
            pause_gpc = ((rs_raw >> 1) & 1 != 0) if rs_readable else None
            power_gpc = ((rs_raw >> 5) & 1 != 0) if rs_readable else None
            enable_gpc = ((rs_raw >> 9) & 1 != 0) if rs_readable else None
            idx_addr = GR_GPC_MYINDEX_BASE + gr_unit_stride * unit
            idx_raw = bar.rd(idx_addr)
            idx_readable = _topo_readable(idx_raw)
            gr_units.append({
                "unit": unit,
                "gpc": physical_gpc_for_unit(unit),
                "addr": addr, "raw": raw,
                "readable": readable, "tpc_count": tpc_count,
                "word4": word4,
                "red_switch_addr": rs_addr,
                "red_switch_raw": rs_raw,
                "red_switch_readable": rs_readable,
                "pause_gpc": pause_gpc,
                "power_gpc": power_gpc,
                "enable_gpc": enable_gpc,
                "myindex_addr": idx_addr,
                "myindex_raw": idx_raw,
                "myindex_readable": idx_readable,
            })
        if status_tpc_base is not None and status_gpc_readable:
            total = 0
            partial = False
            for g, width in enumerate(geometry["widths"]):
                if width == 0:
                    status_active_per_gpc.append(0)
                    continue
                gpc_disabled = (
                    status_disabled_mask is not None
                    and ((status_disabled_mask >> g) & 1) != 0)
                if gpc_disabled:
                    status_active_per_gpc.append(0)
                    continue
                raw = bar.rd(status_tpc_base + 4 * g)
                if not _topo_readable(raw):
                    status_active_per_gpc.append(None)
                    partial = True
                    continue
                mask = 0xFFFF_FFFF if width >= 32 else ((1 << width) - 1)
                off_tpc = (raw & mask).bit_count()
                active = max(0, width - off_tpc)
                total += active
                status_active_per_gpc.append(active)
            status_active_tpcs = total
            status_active_tpcs_partial = partial
    gr_tpc_sum = (gr_tpc_sum_readable
                  if gr_units and not gr_tpc_partial else None)

    ring = _read_ring_words(bar)
    ring_gpc = (ring["enum_gpc"] & 0x1F
                if _topo_readable(ring["enum_gpc"]) else None)

    warnings = []
    notes = []
    if status_gpc_addr is None:
        notes.append(
            f"STATUS_OPT_GPC address not mapped for family "
            f"{_topology_family_label(family)}; "
            "active GPC/TPC count from status unavailable")
    elif not status_gpc_readable:
        tag = _topo_unreadable_label(status_gpc_raw) or "UNREADABLE"
        notes.append(
            f"STATUS_OPT_GPC 0x{status_gpc_addr:08x} unreadable [{tag}]; "
            "active GPC/TPC count from status unavailable")
    if ptop_gpc is None:
        tag = _topo_unreadable_label(ptop_gpc_raw) or "IMPLAUSIBLE"
        notes.append(
            f"PTOP 0x00022430 raw=0x{ptop_gpc_raw:08x} [{tag}]; "
            "full-die GPC count unavailable")
    if not gr_readable:
        tag = _topo_unreadable_label(gr_raw) or "UNREADABLE"
        notes.append(
            f"GR_TOPO 0x00409604 unreadable [{tag}]; "
            "GR gpc_count/rop decode skipped")
    if geometry is None:
        notes.append(
            f"die layout unknown (PMC_BOOT_0=0x{boot0:08x} die=0x{die_id:03x}); "
            "GR unit TPC scan skipped (conservative)")
    if geometry is not None and geometry["source"] == "die table":
        if ptop_gpc is not None and ptop_gpc != geometry["full_gpcs"]:
            notes.append(
                f"PTOP full-die GPC count={ptop_gpc} differs from die-table layout "
                f"{geometry['label']} ({geometry['full_gpcs']} GPC slots)")

    if gr_gpc_count is not None:
        if gr_gpc_count == 0:
            warnings.append("GR gpc_count=0 (no active GPC reported)")
        if ptop_gpc is not None and gr_gpc_count != ptop_gpc:
            active_matches = (expected_active_gpc == gr_gpc_count
                              and gr_gpc_count < ptop_gpc)
            if not active_matches:
                warnings.append(
                    f"GR gpc_count={gr_gpc_count} != PTOP full-die GPC count "
                    f"(0x22430)={ptop_gpc}")
        if ring_gpc is not None and gr_gpc_count != ring_gpc:
            warnings.append(
                f"GR gpc_count={gr_gpc_count} != RING_ENUM_GPC "
                f"(0x120078)={ring_gpc}")
        if expected_active_gpc is not None and gr_gpc_count != expected_active_gpc:
            full = geometry["full_gpcs"] if geometry is not None else 0
            warnings.append(
                f"GR gpc_count={gr_gpc_count} != STATUS_OPT_GPC active GPC count="
                f"{expected_active_gpc}/{full}")
    if ring_gpc is not None:
        if expected_active_gpc is not None and ring_gpc != expected_active_gpc:
            full = geometry["full_gpcs"] if geometry is not None else 0
            warnings.append(
                f"RING_ENUM_GPC (0x120078)={ring_gpc} != STATUS_OPT_GPC active GPC count="
                f"{expected_active_gpc}/{full}")
        if (ptop_gpc is not None and ring_gpc != ptop_gpc
                and (gr_gpc_count is None or gr_gpc_count != ring_gpc)
                and not (expected_active_gpc == ring_gpc
                         and ring_gpc < ptop_gpc)):
            warnings.append(
                f"RING_ENUM_GPC (0x120078)={ring_gpc} != PTOP full-die GPC count "
                f"(0x22430)={ptop_gpc}")
    if (gr_gpc_count is not None and ring_gpc is not None
            and gr_gpc_count == ring_gpc
            and expected_active_gpc is not None
            and gr_gpc_count != expected_active_gpc):
        notes.append(
            f"GR gpc_count={gr_gpc_count} and RING_ENUM_GPC={ring_gpc} agree, but both "
            f"differ from STATUS_OPT_GPC active GPC count={expected_active_gpc}")
    if (gr_gpc_count is not None and expected_active_gpc is not None
            and geometry is not None and gr_gpc_count == expected_active_gpc
            and ptop_gpc is not None and expected_active_gpc < ptop_gpc):
        notes.append(
            f"GR gpc_count={expected_active_gpc} matches STATUS_OPT_GPC active GPC count="
            f"{expected_active_gpc}/{geometry['full_gpcs']} "
            f"(disabled mask 0x{status_disabled_mask or 0:x}); below PTOP full-die GPC "
            f"count={ptop_gpc} as expected for disabled GPC slots")
    if (not physical_slots and expected_active_gpc is not None
            and status_active_mask is not None and geometry is not None):
        full = geometry["full_gpcs"]
        full_mask = ((1 << full) - 1) if 0 < full < 32 else (0 if full == 0 else 0xFFFF_FFFF)
        if expected_active_gpc < full or status_active_mask != full_mask:
            map_txt = ",".join(
                f"unit{u['unit']}->GPC{u['gpc']}" for u in gr_units)
            notes.append(
                f"GR_GPC_WINDOW units are dense over active GPCs "
                f"(0..{expected_active_gpc}); mapped via STATUS_OPT_GPC "
                f"active_mask=0x{status_active_mask:x} ({map_txt})")

    per_gpc_tpc_mismatch = False
    if gr_units:
        for u in gr_units:
            if not u["readable"]:
                tag = _topo_unreadable_label(u["raw"]) or "UNREADABLE"
                warnings.append(
                    f"GPC{u['gpc']} UNITS 0x{u['addr']:08x} unreadable [{tag}]")
            if not u["red_switch_readable"]:
                tag = _topo_unreadable_label(u["red_switch_raw"]) or "UNREADABLE"
                warnings.append(
                    f"GPC{u['gpc']} RED_SWITCH 0x{u['red_switch_addr']:08x} "
                    f"unreadable [{tag}]")
            else:
                pause = int(bool(u["pause_gpc"]))
                power = int(bool(u["power_gpc"]))
                enable = int(bool(u["enable_gpc"]))
                if not power or not enable:
                    warnings.append(
                        f"GPC{u['gpc']} RED_SWITCH 0x{u['red_switch_addr']:08x}="
                        f"0x{u['red_switch_raw']:08x} PAUSE_GPC={pause} "
                        f"POWER_GPC={power} ENABLE_GPC={enable} "
                        "(not powered/enabled)")
                if pause:
                    warnings.append(
                        f"GPC{u['gpc']} RED_SWITCH 0x{u['red_switch_addr']:08x}="
                        f"0x{u['red_switch_raw']:08x} PAUSE_GPC=1 (paused)")
            if not u["myindex_readable"]:
                tag = _topo_unreadable_label(u["myindex_raw"]) or "UNREADABLE"
                warnings.append(
                    f"GPC{u['gpc']} MYINDEX/GPCID 0x{u['myindex_addr']:08x} "
                    f"unreadable [{tag}]")
        zero_gpcs = []
        for u in gr_units:
            if u["tpc_count"] == 0:
                zero_gpcs.append(u["gpc"])
                disabled = (
                    status_disabled_mask is not None
                    and ((status_disabled_mask >> u["gpc"]) & 1) != 0)
                warnings.append(
                    f"GR unit GPC{u['gpc']} TPC_COUNT=0 (raw=0x{u['raw']:08x}) "
                    f"[GPC {'disabled' if disabled else 'not marked disabled'} in STATUS_OPT_GPC]")
        if len(zero_gpcs) == len(gr_units):
            warnings.append(
                f"all {len(gr_units)} GR GPC units report TPC_COUNT=0")
        if gr_tpc_partial:
            unread = sum(1 for u in gr_units if not u["readable"])
            notes.append(
                f"{unread} GR unit word(s) unreadable; GR TPC sum is partial and "
                "sum mismatch check skipped")
        if gr_tpc_sum is not None and status_active_tpcs is not None:
            if not status_active_tpcs_partial:
                if gr_tpc_sum != status_active_tpcs:
                    warnings.append(
                        f"GR unit TPC sum={gr_tpc_sum} != STATUS_OPT_TPC_GPC active TPC "
                        f"count={status_active_tpcs} (GPC disable mask applied)")
            else:
                notes.append(
                    f"STATUS_OPT_TPC_GPC active TPC count is partial; GR unit TPC "
                    f"sum={gr_tpc_sum} comparison skipped")
        elif status_active_tpcs is None and status_gpc_readable:
            notes.append(
                "STATUS_OPT_TPC_GPC active TPC count unavailable; GR unit TPC sum "
                "comparison skipped")
        for u in gr_units:
            if (u["tpc_count"] is not None
                    and u["gpc"] < len(status_active_per_gpc)
                    and status_active_per_gpc[u["gpc"]] is not None
                    and u["tpc_count"] != status_active_per_gpc[u["gpc"]]):
                per_gpc_tpc_mismatch = True
                warnings.append(
                    f"GR unit GPC{u['gpc']} TPC_COUNT={u['tpc_count']} != "
                    f"STATUS_OPT_TPC_GPC active={status_active_per_gpc[u['gpc']]}")

    if _topo_readable(ring["global_ctl"]) and (ring["global_ctl"] & 1):
        warnings.append(
            "RING_GLOBAL_CTL (0x120060) ring_reset=1 (ASSERTED)")
    if _topo_readable(ring["start_results"]) and (ring["start_results"] & 1) == 0:
        warnings.append(
            "RING_START_RESULTS (0x120050) connectivity=0 (FAIL)")
    if _topo_readable(ring["intr0"]):
        faults = ring_intr0_fault_names(ring["intr0"])
        if faults:
            warnings.append(
                "RING_INTERRUPT_STATUS0 (0x120058) faults set: " + ",".join(faults))
    if _topo_readable(ring["intr1"]) and ring["intr1"] != 0:
        warnings.append(
            f"RING_INTERRUPT_STATUS1 (0x12005c) GBL_WRITE_ERROR_GPC="
            f"0x{ring['intr1']:08x}")

    return {
        "boot0": boot0,
        "die_id": die_id,
        "family": family,
        "geometry": geometry,
        "ptop_gpc_raw": ptop_gpc_raw,
        "ptop_gpc": ptop_gpc,
        "ptop_tpc_raw": ptop_tpc_raw,
        "ptop_tpc": ptop_tpc,
        "gr_raw": gr_raw,
        "gr_gpc_count": gr_gpc_count,
        "gr_rop_partitions": gr_rop_partitions,
        "gr_fbio_slots": gr_fbio_slots,
        "gr_byte1": gr_byte1,
        "status_gpc_addr": status_gpc_addr,
        "status_gpc_raw": status_gpc_raw,
        "status_gpc_readable": status_gpc_readable,
        "status_disabled_mask": status_disabled_mask,
        "status_active_mask": status_active_mask,
        "status_ignored_bits": status_ignored_bits,
        "expected_active_gpc": expected_active_gpc,
        "opt_gpc_disable_addr": opt_gpc_disable_addr,
        "opt_gpc_disable_raw": opt_gpc_disable_raw,
        "opt_gpc_defective_addr": opt_gpc_defective_addr,
        "opt_gpc_defective_raw": opt_gpc_defective_raw,
        "gr_units": gr_units,
        "gr_tpc_sum_readable": gr_tpc_sum_readable,
        "gr_tpc_sum": gr_tpc_sum,
        "gr_tpc_partial": gr_tpc_partial,
        "status_active_tpcs": status_active_tpcs,
        "status_active_tpcs_partial": status_active_tpcs_partial,
        "per_gpc_tpc_mismatch": per_gpc_tpc_mismatch,
        "ring": ring,
        "gr_unit_stride": gr_unit_stride,
        "warnings": warnings,
        "notes": notes,
    }


def print_topology(bar, boot0, fam):
    rep = analyze_topology(bar, boot0, fam)
    print("  --- topology (GR_TOPO / PTOP / PRI ringmaster; read-only) ---")
    if (rep["gr_gpc_count"] is not None
            and rep["gr_rop_partitions"] is not None
            and rep["gr_fbio_slots"] is not None
            and rep["gr_byte1"] is not None):
        print(
            f"  GR_TOPO_409604 0x00409604 = {rep['gr_raw']:#010x} "
            f"(gpc_count={rep['gr_gpc_count']} bits[4:0], "
            f"rop_partitions={rep['gr_rop_partitions']} bits[20:16], "
            f"fbio_slots={rep['gr_fbio_slots']} byte3, "
            f"byte1=0x{rep['gr_byte1']:02x} raw; "
            "anchors 06030005/08040003/08040006)")
    else:
        b = _topo_unreadable_label(rep["gr_raw"]) or "UNREADABLE"
        print(
            f"  GR_TOPO_409604 0x00409604 = {rep['gr_raw']:#010x} [{b}] "
            "(decode skipped; anchors 06030005/08040003/08040006)")

    def ptop_fmt(raw, dec, name):
        if dec is not None:
            return f"{name}={dec} (raw={hx32(raw)})"
        return f"{name}=n/a ({_topo_fmt(raw)})"

    print(
        f"  PTOP topology 0x00022430 / 0x00022434 = "
        f"{ptop_fmt(rep['ptop_gpc_raw'], rep['ptop_gpc'], 'GPC')} "
        f"{ptop_fmt(rep['ptop_tpc_raw'], rep['ptop_tpc'], 'TPC/GPC')}")

    geom = rep["geometry"]
    if geom is not None:
        print(
            f"  DIE topology: {geom['label']} = {layout_desc(geom['widths'])} "
            f"({geom['full_gpcs']} GPC slots; source={geom['source']})")
    else:
        print(
            f"  DIE topology: unknown (PMC_BOOT_0={rep['boot0']:#010x} "
            f"die=0x{rep['die_id']:03x}); GR unit scan skipped (conservative)")

    if rep["status_gpc_addr"] is not None and rep["status_gpc_readable"]:
        if (rep["expected_active_gpc"] is not None
                and rep["status_disabled_mask"] is not None
                and rep["status_active_mask"] is not None
                and geom is not None):
            extra = ""
            if rep["status_ignored_bits"] is not None:
                extra = (f"; bits outside {geom['full_gpcs']} die slots="
                         f"0x{rep['status_ignored_bits']:x} ignored")
            print(
                f"  STATUS_OPT_GPC 0x{rep['status_gpc_addr']:08x} = "
                f"{rep['status_gpc_raw']:#010x} "
                f"disabled_mask=0x{rep['status_disabled_mask']:x} "
                f"active_mask=0x{rep['status_active_mask']:x} "
                f"active_gpc={rep['expected_active_gpc']}/{geom['full_gpcs']} "
                f"(full-die slots{extra})")
        else:
            print(
                f"  STATUS_OPT_GPC 0x{rep['status_gpc_addr']:08x} = "
                f"{rep['status_gpc_raw']:#010x} "
                "(die geometry unknown; active GPC count not computed)")
    elif rep["status_gpc_addr"] is not None:
        b = _topo_unreadable_label(rep["status_gpc_raw"]) or "UNREADABLE"
        print(
            f"  STATUS_OPT_GPC 0x{rep['status_gpc_addr']:08x} = "
            f"{rep['status_gpc_raw']:#010x} [{b}] "
            "(active GPC count unavailable)")
    else:
        print(
            f"  STATUS_OPT_GPC: address not mapped for family "
            f"{_topology_family_label(rep['family'])} "
            "(active GPC count unavailable)")

    if (rep["opt_gpc_disable_addr"] is not None
            and rep["opt_gpc_defective_addr"] is not None):
        print(
            f"  GPC fuse masks: OPT_GPC_DISABLE 0x{rep['opt_gpc_disable_addr']:08x} = "
            f"{_topo_fmt(rep['opt_gpc_disable_raw'])}   "
            f"OPT_GPC_DEFECTIVE 0x{rep['opt_gpc_defective_addr']:08x} = "
            f"{_topo_fmt(rep['opt_gpc_defective_raw'])}")

    print("  PRI ringmaster (0x0012xxxx; field decode from nvgpu PRI ringmaster "
          "hwref; badf bucketed):")

    def fmt_ring(name, off, raw, decoded):
        b = _topo_unreadable_label(raw)
        if b:
            return f"{name} {hx32(off)} = {hx32(raw)} [{b}]"
        return f"{name} {hx32(off)} = {hx32(raw)} {decoded}"

    ring = rep["ring"]
    gpc_dec = f"count={ring['enum_gpc'] & 0x1F}"
    fbp_dec = f"count={ring['enum_fbp'] & 0x1F}"
    ltc_dec = f"count={ring['enum_ltc'] & 0x1F} (L2)"
    sys_dec = (f"count={ring['enum_sys'] & 0x1F} "
               f"c_count={(ring['enum_sys'] >> 20) & 0x1F}")
    print(f"    {fmt_ring('RING_ENUM_GPC', RING_ENUM_GPC, ring['enum_gpc'], gpc_dec)}"
          f"    {fmt_ring('RING_ENUM_FBP', RING_ENUM_FBP, ring['enum_fbp'], fbp_dec)}")
    print(f"    {fmt_ring('RING_ENUM_LTC', RING_ENUM_LTC, ring['enum_ltc'], ltc_dec)}"
          f"    {fmt_ring('RING_ENUM_SYS', RING_ENUM_SYS, ring['enum_sys'], sys_dec)}")

    gctl = ring["global_ctl"]
    gctl_other = (f" other=0x{gctl & ~1 & 0xFFFF_FFFF:08x} raw"
                  if gctl & ~1 & 0xFFFF_FFFF else "")
    gctl_dec = (f"ring_reset={gctl & 1} "
                f"({'ASSERTED' if gctl & 1 else 'DEASSERTED'}){gctl_other}")
    print(f"    {fmt_ring('RING_GLOBAL_CTL', RING_GLOBAL_CTL, gctl, gctl_dec)}")

    cmd_v = ring["command"]
    cmd = cmd_v & 0x3F
    bc_grp = (cmd_v >> 6) & 0xF
    cmd_other = (f" other=0x{cmd_v & ~0x3FF & 0xFFFF_FFFF:08x} raw"
                 if cmd_v & ~0x3FF & 0xFFFF_FFFF else "")
    cmd_dec = (f"cmd={cmd} ({ring_cmd_name(cmd)}) "
               f"bc_grp={bc_grp} ({ring_bc_grp_name(bc_grp)}){cmd_other}")
    print(f"    {fmt_ring('RING_COMMAND', RING_COMMAND, cmd_v, cmd_dec)}")

    sr = ring["start_results"]
    sr_other = (f" other=0x{sr & ~1 & 0xFFFF_FFFF:08x} raw"
                if sr & ~1 & 0xFFFF_FFFF else "")
    sr_dec = (f"connectivity={sr & 1} "
              f"({'PASS' if sr & 1 else 'FAIL'}){sr_other}")
    print(f"    {fmt_ring('RING_START_RESULTS', RING_START_RESULTS, sr, sr_dec)}")
    intr0_line = fmt_ring("RING_INTERRUPT_STATUS0", RING_INTERRUPT_STATUS0,
                          ring["intr0"], decode_ring_intr0(ring["intr0"]))
    print(f"    {intr0_line}")

    intr1 = ring["intr1"]
    intr1_dec = (f"gbl_write_err_gpc=0x{intr1:08x} "
                 f"gpc_bits={ring_gpc_bits(intr1)}")
    intr1_line = fmt_ring("RING_INTERRUPT_STATUS1", RING_INTERRUPT_STATUS1,
                          intr1, intr1_dec)
    print(f"    {intr1_line}")

    for name, off, raw in (
        ("RING_PRIV_LEVEL_MASK", RING_PRIV_LEVEL_MASK, ring["priv_level_mask"]),
        ("RING_RESET_PLM", RING_RESET_PLM, ring["reset_plm"]),
    ):
        b = _topo_badf_only(raw)
        if b:
            print(f"    {name:<22} {hx32(off)} = {hx32(raw)} [{b}]")
        else:
            print(
                f"    {name:<22} {hx32(off)} = {hx32(raw)} "
                f"{decode_ring_plm_fields(raw)} ({decode_plm(raw)})")

    print(f"    {fmt_ring('RING_DEBUG', RING_DEBUG, ring['debug'], decode_ring_debug(ring['debug']))}")

    map_words = ring["gpc_rs_map"]
    unreadable = sum(1 for v in map_words if not _topo_readable(v))
    readable = GPC_RS_MAP_COUNT - unreadable
    nonzero = sum(1 for v in map_words if _topo_readable(v) and v != 0)
    if nonzero == 0 and unreadable == 0:
        print("    GPC_RS_MAP 0x001200c0..0x001200ec (12 entries): "
              "nonzero=0/12 (all zero)")
    else:
        line = ("    GPC_RS_MAP 0x001200c0..0x001200ec (12 entries): "
                f"nonzero={nonzero}/12 readable={readable}/12")
        if unreadable:
            buckets = []
            indices = []
            for i, v in enumerate(map_words):
                if _topo_readable(v):
                    continue
                indices.append(i)
                tag = _topo_unreadable_label(v) or "UNREADABLE"
                for entry in buckets:
                    if entry[0] == tag:
                        entry[1] += 1
                        break
                else:
                    buckets.append([tag, 1])
            bucket_text = ", ".join(f"{tag} x{n}" for tag, n in buckets)
            line += f" unreadable={unreadable}/12 [{bucket_text}] idx={indices}"
        print(line)
        for i, v in enumerate(map_words):
            if _topo_readable(v) and v != 0:
                addr = GPC_RS_MAP_BASE + 4 * i
                print(f"      GPC_RS_MAP[{i}] {hx32(addr)} = {hx32(v)} "
                      f"{decode_gpc_rs_map_entry(v)}")

    if not rep["gr_units"]:
        stride = _gr_window_stride(fam)
        print(f"  GR_GPC_WINDOW 0x00502608/14/18+{stride:#06x}*g: skipped (die GPC count unknown)")
        print(f"  GR_UNIT_TPC 0x00502608+{stride:#06x}*g: skipped (die GPC count unknown)")
    else:
        stride = rep.get("gr_unit_stride", GR_GPC_UNIT_STRIDE)
        if stride == GR_GPC_UNIT_STRIDE:
            gr_desc = "dense active-GPC unit index per nvdriver"
        elif fam == "hopper":
            gr_desc = "physical-slot stride for Hopper GH100"
        elif fam and fam.startswith("blackwell"):
            gr_desc = "dense active-GPC index, 0x10000 stride for Blackwell GB20x"
        else:
            gr_desc = "physical-slot stride"
        print(f"  GR_GPC_WINDOW 0x00502608+{stride:#06x}*g "
              f"({gr_desc}; "
              "UNITS low5=TPC_COUNT bits[4:0], bits[20:16]=UNK_ZCULL_COUNT; "
              "+0x0c RED_SWITCH; +0x10 MYINDEX/GPCID; read-only):")
        units = rep["gr_units"]
        for u in units:
            if u["readable"]:
                unit = (f"UNITS {u['addr']:#010x}={u['raw']:#010x} "
                        f"tpc={u['tpc_count']} w4={u['word4']}")
            else:
                tag = _topo_unreadable_label(u["raw"]) or "UNREADABLE"
                unit = f"UNITS {u['addr']:#010x}={u['raw']:#010x} [{tag}]"
            if u["red_switch_readable"]:
                rs = (f"RED_SWITCH {u['red_switch_addr']:#010x}="
                      f"{u['red_switch_raw']:#010x} "
                      f"{decode_gpc_red_switch(u['red_switch_raw'])}")
            else:
                tag = _topo_unreadable_label(u["red_switch_raw"]) or "UNREADABLE"
                rs = (f"RED_SWITCH {u['red_switch_addr']:#010x}="
                      f"{u['red_switch_raw']:#010x} [{tag}]")
            if u["myindex_readable"]:
                idx = f"MYINDEX/GPCID {u['myindex_addr']:#010x}={u['myindex_raw']:#010x}"
            else:
                tag = _topo_unreadable_label(u["myindex_raw"]) or "UNREADABLE"
                idx = (f"MYINDEX/GPCID {u['myindex_addr']:#010x}="
                       f"{u['myindex_raw']:#010x} [{tag}]")
            label = (f"GPC{u['gpc']}" if u["unit"] == u["gpc"]
                     else f"unit{u['unit']}->GPC{u['gpc']}")
            print(f"     {label}  {unit}  {rs}  {idx}")
        readable_count = sum(1 for u in units if u["readable"])
        full_tpcs = (sum(geom["widths"]) if geom is not None else 0)
        if rep["status_active_tpcs"] is not None:
            suffix = " (partial)" if rep["status_active_tpcs_partial"] else ""
            active_str = f"{rep['status_active_tpcs']}/{full_tpcs}{suffix}"
        else:
            active_str = "n/a"
        sum_str = (str(rep["gr_tpc_sum"]) if rep["gr_tpc_sum"] is not None
                   else f"{rep['gr_tpc_sum_readable']} (partial)")
        if (rep["gr_tpc_sum"] is None or rep["status_active_tpcs"] is None
                or rep["status_active_tpcs_partial"]):
            cmp = "SKIPPED"
        elif rep["gr_tpc_sum"] != rep["status_active_tpcs"]:
            cmp = "MISMATCH"
        elif rep["per_gpc_tpc_mismatch"]:
            cmp = "SUM MATCH, PER-GPC MISMATCH"
        else:
            cmp = "MATCH"
        print(f"  GR_UNIT_TPC sum={sum_str} (readable {readable_count}/{len(units)} GPCs)  "
              f"STATUS_OPT_TPC_GPC active={active_str} ({cmp})")

    for w in rep["warnings"]:
        print(f"  TOPO WARN: {w}")
    for n in rep["notes"]:
        print(f"  TOPO NOTE: {n}")
    if not rep["warnings"]:
        if not rep["notes"]:
            print("  TOPO CHECK: GR/PTOP/ring/status GPC counts and "
                  "GR-unit/status TPC counts consistent")
        else:
            print("  TOPO CHECK: no explicit conflict among readable fields "
                  "(see notes for skipped checks)")


_TURING_PIPELINE_GATES = (
    ("FEAT_PLM", 0x0040_9650),
    ("DEBUGCTRL_PLM", 0x0002_10E0),
    ("XVE_B_PLM", 0x0008_8AB4),
    ("XP3G_PLM0", 0x0008_E1B0),
    ("FLOORSWEEP_PLM", 0x0002_10DC),
    ("PMGR_E5C8_PLM", 0x0000_E5C4),
    ("PMGR_E2B0_PLM", 0x0000_E2B0),
    ("PMGR_E2B4_PLM", 0x0000_E2B4),
)


def _print_feat_cluster(bar, fam, blackwell):
    """Windows ssdiag dump_debug FEAT cluster (both banks, cross-family)."""
    print("  --- FEAT cluster (all mapped families, cross-visibility) ---")
    clusters = (
        ("turing 0x4096xx",
         (("PLM", 0x0040_9650), ("SS0", 0x0040_9664),
          ("READOUT", 0x0040_9668), ("SS1", 0x0040_966C))),
        ("0x823xxx amp/ada/gb",
         (("PLM", 0x0082_3804), ("SS0", 0x0082_381C),
          ("SS1", 0x0082_3820), ("READOUT_1", 0x0082_3818))),
    )
    for label, rows in clusters:
        for name, off in rows:
            v = bar.rd(off)
            if name == "PLM":
                note = f" ({decode_plm(v)})"
            elif name == "SS0":
                note = f" [{decode_ss(v, 8)}]"
            elif name == "SS1":
                note = f" [{decode_ss(v, 1)}]"
            else:
                b = badf_bucket(v)
                if b:
                    note = f" [{b}]"
                elif v == 0:
                    note = " [full speed]"
                elif blackwell:
                    note = f" [fields {decode_readout1(v)} - not rates]"
                else:
                    note = ""
            print(f"  {label:<20} {name:<9} {hx32(off)}= {hx32(v)}{note}")


def _print_pipeline_rebar(devpath):
    if not devpath:
        return
    cfg = _cfg_read(devpath)
    if isinstance(cfg, OSError):
        return
    ctl = _u32(cfg, 0xBC0) or 0
    lo = _u32(cfg, 0x14) or 0
    hi = _u32(cfg, 0x18) or 0
    base = ((hi & 0xFFFF_FFFF) << 32) | (lo & 0xFFFF_FFF0)
    cap = _rebar_bar1(cfg)
    cap_cur, cap_top = (cap[0], cap[1]) if cap else (0, 0)
    ctl_idx = (ctl >> 8) & 0x1F
    live = ctl_idx if ctl_idx > 0 else cap_cur
    ap_mib = (1 << live) if live < 24 else 0
    ok = base != 0 and ap_mib >= 8192
    print(f"  [{'PASS' if ok else 'FAIL'}] ReBAR: BAR1 base={base:#x} "
          f"aperture={ap_mib} MiB live_idx={live} (0xbc0={ctl:#010x} "
          f"cap_idx={cap_cur}/{cap_top})")


def print_turing_pipeline_check(bar, devpath=None):
    """Windows ssdiag default Turing one-shot pipeline check (read-only)."""
    print("  --- turing one-shot pipeline check (read-only) ---")
    tu11x_route = is_tu11x_boot0(bar.rd(0))
    plm = bar.rd(0x0040_9650)
    ss0 = bar.rd(0x0040_9664)
    ss1 = bar.rd(0x0040_966C)
    readout = bar.rd(0x0040_9668)
    ss_ok = plm == 0xFFFF_FFFF and ss0 == SS0_UNLOCK and ss1 == SS1_UNLOCK
    if tu11x_route:
        print(f"  [INFO] SS: FEAT_PLM={hx32(plm)} SS0={hx32(ss0)} "
              f"SS1={hx32(ss1)} READOUT={hx32(readout)} - TU11x fuse-shadow "
              "route: FEAT SS is not the carrier (factory values expected; "
              "SS0/SS1 never mirror OPT_SM_SPEED_SELECT_*)")
    else:
        print(f"  [{'PASS' if ss_ok else 'FAIL'}] SS: FEAT_PLM={hx32(plm)} "
              f"SS0={hx32(ss0)} SS1={hx32(ss1)} READOUT={hx32(readout)}")
    open_n = unread_n = closed_n = 0
    gate_lines = []
    for name, off in _TURING_PIPELINE_GATES:
        v = bar.rd(off)
        is_open = v == 0xFFFF_FFFF or (
            (v & 0xFFFF_0000) != 0xBADF_0000 and (v & 0x10) != 0)
        if is_open:
            open_n += 1
            label, bad = "OPEN", False
        elif badf_bucket(v):
            unread_n += 1
            label, bad = f"UNREADABLE:{badf_bucket(v)}", True
        else:
            closed_n += 1
            label, bad = "CLOSED", False
        state = f"[{label}]"
        state_s = red(state) if bad or label == "CLOSED" else green(state)
        gate_lines.append(f"      {name:<14} = {hx32(v)} {state_s}")
    gates_ok = (closed_n == 0 and open_n + unread_n == len(_TURING_PIPELINE_GATES)
                and open_n > 0)
    if tu11x_route:
        print(f"  [INFO] PLM gates ({open_n}/8 OPEN, {unread_n} UNREADABLE, "
              f"{closed_n} CLOSED; post-FLR/OS state is informational - the "
              "TU11x fuse-shadow route has no gate-open requirement and the "
              "EFI handoff readback is authoritative):")
    else:
        print(f"  [{'PASS' if gates_ok else 'FAIL'}] PLM gates "
              f"({open_n}/8 OPEN, {unread_n} UNREADABLE, {closed_n} CLOSED):")
    for line in gate_lines:
        print(line)
    if unread_n > 0:
        print("      note: UNREADABLE = badf* OS readback poison "
              "(e.g. 0xbadf1100 UNDECODED), NOT a closed PLM; the EFI handoff "
              "readback is authoritative for those gates")
    if tu11x_route:
        fs = tu11x_fuse_state(bar)
        print(f"  [{'PASS' if fs['shadows_ok'] else 'FAIL'}] TU11x fuse-shadow: "
              f"EN_SW_OVERRIDE={hx32(fs['en_sw'])} "
              f"GEN3_SPEED_DISABLE={hx32(fs['gen3_speed_disable'])} "
              f"BOOT_GEN23_DIS={hx32(fs['boot_gen23_dis'])} "
              f"BOOT_GEN3_DIS={hx32(fs['boot_gen3_dis'])} "
              f"SM_SPEED_SELECT_OR={hx32(fs['sm_speed_select_or'])} "
              f"PRIV_SEC_EN={hx32(fs['priv_sec_en'])} "
              f"GSP_DEBUG_DIS={hx32(fs['gsp_debug_dis'])} "
              f"FUSE_WDATA={hx32(fs['fuse_wdata'])}")
        print(f"  [{'PASS' if fs['policy_ok'] and fs['capability_ok'] else 'FAIL'}] "
              f"TU11x Gen3 policy: XP3G_OVR0={hx32(fs['xp3g_ovr0'])} "
              f"PRIV_MISC_1={hx32(fs['priv_misc1'])} "
              f"LNKCAP={hx32(fs['lcap'])} LNKCAP2={hx32(fs['lcap2'])}")
        print("      note: OPT_SM_SPEED_SELECT_* shadows do not mirror into "
              "FEAT_OVR_SM_SPD (SS0/SS1); read-back proves the shadow write/state "
              "only - effective SM rate needs a benchmark")
    scan = read_tpc_scan(bar)
    widths = scan["widths"]
    matrix = scan["matrix"]
    print(f"  TPC die: {scan['name']} (PMC_BOOT_0={hx32(scan['boot0'])} "
          f"die=0x{scan['die_id']:03x}; {layout_desc(widths)} = "
          f"{scan['full_tpcs']} TPC / {scan['full_sms']} SM full die)")
    if scan["layout_note"]:
        print(f"  note: {scan['layout_note']}")
    _print_tpc_reverse_shadow(scan)
    print("      {:<5}  {:<10}  {:<10}  {:<10}  {:<10}  {:<10}".format(
        "GPC", "STATUS", "OPT", "CTRL", "DEFECTIVE", "DISABLE_CP"))
    for gpc in range(len(widths)):
        defv = (hx32(scan["defective"][gpc])
                if gpc < len(scan["defective"]) else "n/a")
        cpv = (hx32(scan["disable_cp"][gpc])
               if gpc < len(scan["disable_cp"]) else "n/a")
        print(f"      {'GPC' + str(gpc):<5}  {hx32(scan['status'][gpc])}  "
              f"{hx32(scan['opt'][gpc])}  {hx32(scan['ctrl'][gpc])}  "
              f"{defv}  {cpv}")
    if len(widths) > len(scan["defective"]):
        print(f"      (GPC{len(scan['defective'])}..{len(widths) - 1} DEF/CP map n/a)")
    print(f"      STAT_GPC={hx32(scan['stat_gpc_raw'])}"
          f"{' [unreadable]' if scan['stat_gpc_bad'] else ''}")
    ptop_bucket = badf_bucket(scan["ptop_fs_status"])
    ptop_tag = f" [{ptop_bucket}]" if ptop_bucket else ""
    print(f"      PTOP_FS_STATUS(0x{PTOP_FS_STATUS:06x})="
          f"{hx32(scan['ptop_fs_status'])}{ptop_tag}")
    _print_tpc_matrix(matrix)
    _print_pipeline_rebar(devpath)


def print_ampada_pipeline_check(bar, devpath=None):
    """Windows ssdiag default Ampere/Ada one-shot GPC/TPC check (read-only)."""
    print("  --- ampere/ada/hopper one-shot GPC/TPC check (read-only) ---")
    plm = bar.rd(0x0082_3804)
    ss0 = bar.rd(0x0082_381C)
    ss1 = bar.rd(0x0082_3820)
    readout = bar.rd(0x0082_3818)
    ss_ok = plm == 0xFFFF_FFFF and ss0 == SS0_UNLOCK and ss1 == SS1_UNLOCK
    print(f"  [{'PASS' if ss_ok else 'FAIL'}] SS: FEAT_PLM={hx32(plm)} "
          f"SS0={hx32(ss0)} SS1={hx32(ss1)} READOUT_1={hx32(readout)}")
    print(f"  FUSE state: EN_SW_OVERRIDE(0x820040)={hx32(bar.rd(0x0082_0040))} "
          f"OPT_FEATURE_FUSES_OVERRIDE_DISABLE(0x8203f0)={hx32(bar.rd(0x0082_03F0))} "
          f"FUSECTRL={hx32(bar.rd(0x0082_0000))} FUSEADDR={hx32(bar.rd(0x0082_0004))}")
    wdata = bar.rd(0x0082_00F4)
    fctrl = bar.rd(0x0082_00F8)
    fopt = bar.rd(0x0082_00FC)
    print(f"  FUSE PLM: FUSEWDATA(0x8200f4)={hx32(wdata)} ({decode_plm(wdata)}) "
          f"FUSECTRL(0x8200f8)={hx32(fctrl)} ({decode_plm(fctrl)}) "
          f"FUSEOPT/FUSE_SS(0x8200fc)={hx32(fopt)} ({decode_plm(fopt)})")
    print("  FUSE PLM block 0x8200d0..0x8200f0 (9 OPTB words; per-word guards "
          "mostly undocumented, raw read-only):")
    for chunk in range(0, 9, 4):
        parts = []
        for i in range(chunk, min(chunk + 4, 9)):
            off = 0x0082_00D0 + i * 4
            v = bar.rd(off)
            parts.append(f"{hx32(off)}={hx32(v)} ({decode_plm(v)})")
        print("   " + " ".join(parts))
    print("  --- tpc (per-GPC floorsweep; die-aware; STATUS bit n = TPC n of that GPC fused OFF; read-only) ---")
    scan = read_tpc_scan(bar)
    print_tpc_scan(scan, True)
    _print_ampada_tpc_summary(scan)
    _print_pipeline_rebar(devpath)


def _print_ampada_tpc_summary(scan):
    matrix = scan["matrix"]
    if matrix is None:
        print("  [FAIL] TPC scan: STAT_GPC unreadable")
        return
    scan_ok = matrix["bad_gpcs"] == 0
    print(f"  [{'PASS' if scan_ok else 'FAIL'}] TPC scan: active={matrix['active_tpcs']}/"
          f"{scan['full_tpcs']} TPC = {matrix['active_sms']}/{scan['full_sms']} SM "
          f"({scan['name']}; {layout_desc(scan['widths'])})")
    if matrix["bad_gpcs"] > 0:
        print(f"      note: {matrix['bad_gpcs']} GPC status word(s) unreadable; "
              "totals are partial, rerun before judging")
    print(f"  experimentability: {matrix['disable_off_tpcs']} OFF candidate(s) "
          f"[{matrix['fuse_off_tpcs']} fuse/OFF yellow, {matrix['reconf_off_tpcs']} RECONF orange], "
          f"{matrix['defect_tpcs']} DEF protected, {matrix['gpc_disabled_tpcs']} TPC "
          f"in GPC-disabled rows, {matrix['unknown_prot_tpcs']} DEF/CP-unmapped")
    if matrix["disable_off_tpcs"] > 0:
        print("      OFF = STATUS-off TPC with no DEF/CP marker -> candidate surface; "
              "read-only verdict, no write path in scope (DEFECT=0 is not a "
              "defect-free certificate)")
    if matrix["unknown_prot_tpcs"] > 0:
        print("      DEF/CP-unmapped GPCs (unreadable/unmapped DEF/CP word): "
              "those OFF cells cannot be counted as candidates without a located "
              "defect/CP word")


# GA10x VFI conjunction constants (read-only), ported from ssdiag/main.rs.
# Offsets are measurements cross-confirmed on GA102 cards by the 90hx-vfi scan
# artifacts (MIT); names reuse the ssdiag vocabulary. They are NOT the GA100
# table: on GA10x SECURED_BURN_FEAT_EN lives at 0x820314 (GA100: 0x821108) and
# IST_DEBUG_FA 0x820158 does not exist. PRIVKEY_ACC_DIS is a 3-bit field; the
# other aliases are 1-bit enables.
GA10X_ALIAS_ROWS = [
    ("DEBUG_FEAT_SW_OVR_EN", 0x0082_0148, 0x1),
    ("PRIV_SEC_EN", 0x0082_0434, 0x1),
    ("SECURE_PRI_SRC_ISO_EN", 0x0082_0410, 0x1),
    ("PRIVKEY_ACC_DIS", 0x0082_0324, 0x7),
    ("SFK_ACC_DIS", 0x0082_05A8, 0x1),
    ("SECURE_PMU_DEBUG_DIS", 0x0082_0640, 0x1),
    ("SECURE_SECENG_DEBUG_DIS", 0x0082_063C, 0x1),
    ("SECURE_NVDEC_DEBUG_DIS", 0x0082_0644, 0x1),
    ("SECURE_MINION_DEBUG_DIS", 0x0082_06FC, 0x1),
    ("SECURE_GSP_DEBUG_DIS", 0x0082_074C, 0x1),
    ("HDCP_RAM_ACCESS_DIS", 0x0082_07F4, 0x1),
    ("DEBUG_SW_OVR_EN", 0x0082_0E20, 0x1),
    ("XV2CLK_RETIME_DIS", 0x0082_1064, 0x1),
    ("SECURE_FUSE_RESENSE_DIS", 0x0082_1058, 0x1),
    ("SECURE_XUSB_DEBUG_DIS", 0x0082_0B98, 0x1),
]
GA10X_SBFE = 0x0082_0314
GA10X_WDATA_WR_SECURE = 0x0082_048C


def _goldilocks_verdict(vals):
    """GA100VFI's Goldilocks success criterion as a read-only conjunction over
    the words report() already probes (ported from ssdiag/main.rs)."""
    lookup = {}
    for name, val in vals:
        if name not in lookup:
            lookup[name] = val

    def get(name):
        return lookup.get(name)

    def fmt_opt(v):
        return f"{v:#010x}" if v is not None else "not captured"

    nonzero = []
    missing = []
    for name, _ in GA100_SEC_ALIAS_ROWS[:17]:
        v = get(name)
        if v is None:
            missing.append(name)
        elif v != 0:
            nonzero.append(f"{name}={v:#010x}")
    aliases_ok = not nonzero and not missing
    if missing:
        aliases_detail = f"not captured: {','.join(missing)}"
    elif nonzero:
        aliases_detail = f"nonzero: {' '.join(nonzero)}"
    else:
        aliases_detail = "all 17 read 0"

    plms = ("FUSEWDATA_PLM", "FUSECTRL_PLM", "FUSEOPT_PLM")
    plm_ok = all(get(n) is not None and decode_plm(get(n)) == "OPEN" for n in plms)
    plm_detail = " ".join(f"{n}={fmt_opt(get(n))}" for n in plms)

    checks = [
        ("17 row0/1-derived aliases all zero", aliases_ok, aliases_detail),
        ("FUSECTRL = IDLE (0xe0040000)", get("FUSECTRL") == 0xE004_0000, fmt_opt(get("FUSECTRL"))),
        ("CRC_STATUS = 0x55", get("CRC_STATUS") == 0x55, fmt_opt(get("CRC_STATUS"))),
        ("DSOV = 0", get("DISABLE_SW_OVR_STAT") == 0, fmt_opt(get("DISABLE_SW_OVR_STAT"))),
        ("SBFE = 0", get("SECURED_BURN_FEAT_EN") == 0, fmt_opt(get("SECURED_BURN_FEAT_EN"))),
        ("EFP = 1", get("ENABLE_FUSE_PROG_STAT") == 1, fmt_opt(get("ENABLE_FUSE_PROG_STAT"))),
        ("EN_SW_OVERRIDE = 1", get("EN_SW_OVERRIDE") == 1, fmt_opt(get("EN_SW_OVERRIDE"))),
        ("three fuse PLMs OPEN", plm_ok, plm_detail),
        (
            "SECURE_FUSE_WDATA_WR_SECURE = 0",
            get("SECURE_FUSE_WDATA_WR_SEC") == 0,
            fmt_opt(get("SECURE_FUSE_WDATA_WR_SEC")),
        ),
    ]
    met = sum(1 for _, ok, _ in checks if ok)
    print(f"  GOLDILOCKS read-only conjunction (GA100VFI signature): {met}/{len(checks)} checks")
    for label, ok, detail in checks:
        print(f"    [{green('ok') if ok else red('--')}] {label} ({detail})")
    print("    note: this is the VFI glitch-state signature, not a write recipe; readback remains the only success criterion")
    return met


def _ga10x_window_checks(dsov, crc, ctrl, plm):
    """Window half of the GA10x conjunction: four hard gates a glitch must reach."""
    return [
        (
            "DSOV bit0 == 0",
            _reg_readable(dsov) and (dsov & 1) == 0,
            f"{dsov:#010x} bit0={dsov & 1}",
        ),
        (
            "CRC_STATUS bits[7:4] == 5",
            _reg_readable(crc) and ((crc >> 4) & 0xF) == 5,
            f"{crc:#010x} H0={(crc >> 4) & 0xF:#x}",
        ),
        (
            "PLM_FUSECTRL == 0xffffffff",
            plm == 0xFFFF_FFFF,
            f"{plm:#010x}",
        ),
        (
            "FUSECTRL idle (state=4, cmd=0)",
            _reg_readable(ctrl) and ((ctrl >> 16) & 31) == 4 and (ctrl & 3) == 0,
            f"{ctrl:#010x} state={(ctrl >> 16) & 31} cmd={ctrl & 3}",
        ),
    ]


def _ga10x_burn_checks(aliases, wdata, sbfe):
    """Burn-readiness half: every alias bit-masked to zero, WDATA_WR_SECURE and SBFE bit0 zero."""
    out = []
    for name, v, mask in aliases:
        ok = _reg_readable(v) and (v & mask) == 0
        out.append(("row0/1 security alias clear", ok, f"{name}={v:#010x} mask={mask:#x}"))
    out.append((
        "WDATA_WR_SECURE bit0 == 0",
        _reg_readable(wdata) and (wdata & 1) == 0,
        f"{wdata:#010x} bit0={wdata & 1}",
    ))
    out.append((
        "SBFE bit0 == 0",
        _reg_readable(sbfe) and (sbfe & 1) == 0,
        f"{sbfe:#010x} bit0={sbfe & 1}",
    ))
    return out


def _goldilocks_verdict_ga10x(bar):
    """GA10x Goldilocks read-only verdict (ported from ssdiag/main.rs)."""
    dsov = bar.rd(0x0082_0084)
    crc = bar.rd(0x0082_0070)
    ctrl = bar.rd(0x0082_0000)
    plm = bar.rd(0x0082_00F8)
    wdata = bar.rd(GA10X_WDATA_WR_SECURE)
    sbfe = bar.rd(GA10X_SBFE)
    alias_vals = [(name, bar.rd(off), mask) for name, off, mask in GA10X_ALIAS_ROWS]
    window = _ga10x_window_checks(dsov, crc, ctrl, plm)
    burn = _ga10x_burn_checks(alias_vals, wdata, sbfe)
    wmet = sum(1 for _, ok, _ in window if ok)
    bmet = sum(1 for _, ok, _ in burn if ok)
    print(
        f"  GOLDILOCKS GA10x profile (window {wmet}/{len(window)}): "
        "read-only, GA102 bench-derived, unvalidated on this die"
    )
    for label, ok, detail in window:
        print(f"    [{green('ok') if ok else red('--')}] {label} ({detail})")
    print(f"    burn readiness: {bmet}/{len(burn)} (only meaningful once the window is met)")
    for label, ok, detail in burn:
        print(f"    [{green('ok') if ok else red('--')}] {label} ({detail})")
    print(
        "    note: offsets from a GA102 stock bench line (read-only, single line); "
        "this is the VFI glitch-state signature, not a write recipe - readback remains the only success criterion"
    )
    return wmet


def print_core_debug_block(bar):
    """Shared core/debug block (ssdiag dump_debug order/format)."""
    print("  --- core/debug block ---")
    for name, off in CORE_ROWS:
        v = bar.rd(off)
        b = badf_bucket(v)
        suffix = f" [{b}]" if b else ""
        print(f"  {name:<22} {off:#010x}= {hx32(v)}{suffix}")
    can = canary_state(bar)
    print(f"  CANARY_A/B (loader-written)  = {hx32(bar.rd(CANARY_A))}/"
          f"{hx32(bar.rd(CANARY_B))} -> {can}")
    return can


def ampere_barrier_telemetry_lines(bar):
    """Read-only Ampere (GA10x/GA100) barrier, PRI-ring, and PMGR I2C/GPIO
    telemetry for issue #169. Strictly skips 0x825c00..0x825fff (KFUSE_KEYS)."""
    def unreadable_tag(v):
        b = _badf_bucket(v)
        if b is not None:
            return b
        if not _reg_readable(v):
            return "UNREADABLE"
        return None

    def fmt_word(v):
        tag = unreadable_tag(v)
        return f"0x{v:08x}[{tag}]" if tag else f"0x{v:08x}"

    lines = ["--- ampere barrier telemetry (issue #169; read-only) ---"]

    boot0 = bar.rd(0x0000_0000)
    bar_readable = _reg_readable(boot0)

    sec_mon = bar.rd(0x0082_5800)
    tag = unreadable_tag(sec_mon)
    if tag:
        sec_mon_note = f"[{tag}]"
    else:
        bits = sec_mon & 0x7
        if bits == 0:
            sec_mon_note = "(CLEAN)"
        else:
            flags = []
            if bits & 1:
                flags.append("bit0(0x2e9)")
            if bits & 2:
                flags.append("bit1(_FUSE_SCPM/0x2ef)")
            if bits & 4:
                flags.append("bit2(0x2f0)")
            sec_mon_note = f"(FAULT bits=0x{bits:x}: {','.join(flags)})"
    scpm_ctrl = bar.rd(0x0082_5894)
    scpm_mon = bar.rd(0x0082_5898)
    lines.append(
        f"  SEC_MON 0x00825800 = 0x{sec_mon:08x} {sec_mon_note}"
        f"   SCPM_CTRL 0x00825894 = {fmt_word(scpm_ctrl)}"
        f"   SCPM_MON 0x00825898 = {fmt_word(scpm_mon)}"
    )

    pod_ctrl = bar.rd(0x0082_589c)
    pod_mon = bar.rd(0x0082_58a0)
    sec_mon_plm = bar.rd(0x0082_3b1c)
    tag = unreadable_tag(sec_mon_plm)
    sec_mon_plm_note = f"[{tag}]" if tag else f"({decode_plm(sec_mon_plm)})"
    lines.append(
        f"  POD_CTRL 0x0082589c = {fmt_word(pod_ctrl)}"
        f"   POD_MON 0x008258a0 = {fmt_word(pod_mon)}"
        f"   SEC_MON_PLM 0x00823b1c = 0x{sec_mon_plm:08x} {sec_mon_plm_note}"
    )

    ext_raw = [(0x0082_3b00 + i * 4, bar.rd(0x0082_3b00 + i * 4)) for i in range(8)]
    any_ext_readable = bar_readable and any(_reg_readable(v) for _, v in ext_raw)
    if any_ext_readable:
        ext_vals = []
        open_plms = []
        for off, v in ext_raw:
            b = _badf_bucket(v)
            if b:
                ext_vals.append(f"0x{v:08x}[{b}]")
            else:
                ext_vals.append(f"0x{v:08x}")
                if v == 0xFFFF_FFFF:
                    open_plms.append(f"0x{off:06x}")
        open_desc = ",".join(open_plms) if open_plms else "none"
        lines.append(f"  EXT_PLM 0x00823b00..1c: {' '.join(ext_vals)} [open: {open_desc}]")
    else:
        ext_vals = [fmt_word(v) for _, v in ext_raw]
        lines.append(f"  EXT_PLM 0x00823b00..1c: {' '.join(ext_vals)} [UNREADABLE]")

    handoff = bar.rd(0x0011_839c)
    tag = unreadable_tag(handoff)
    if tag:
        handoff_note = f"[{tag}]"
    else:
        lo8 = handoff & 0xFF
        state = {0xFF: "GFW_DONE", 0x01: "STAGE0", 0x00: "PRE_STAGE0(0xba)"}.get(lo8, "other")
        handoff_note = f"(lo8=0x{lo8:02x} {state})"
    fpf_u9 = bar.rd(0x0082_41e0)
    lines.append(
        f"  GC6_AON 0x0011839c = 0x{handoff:08x} {handoff_note}"
        f"   FPF_GSP_UCODE9 0x008241e0 = {fmt_word(fpf_u9)}"
    )

    pgood = [fmt_word(bar.rd(0x0011_8020 + i * 4)) for i in range(4)]
    bsi_ovr_a = bar.rd(0x0011_82ac)
    bsi_ovr_b = bar.rd(0x0011_82b0)
    lines.append(
        f"  BSI_PGOOD 0x00118020..2c: {' '.join(pgood)}"
        f"   BSI_OVR 0x001182ac/b0: {fmt_word(bsi_ovr_a)} {fmt_word(bsi_ovr_b)}"
    )

    scr05 = bar.rd(0x0000_1414)
    scr21 = bar.rd(0x0000_1454)
    scr25 = bar.rd(0x0000_1464)
    tag = unreadable_tag(scr21)
    scr21_str = f"0x{scr21:08x}[{tag}]" if tag else f"0x{scr21:08x}(sb_err=0x{scr21 & 0xFFFF:04x})"
    lines.append(
        f"  PBUS_SCRATCH[05/21/25] 0x1414/1454/1464: {fmt_word(scr05)} / {scr21_str} / {fmt_word(scr25)}"
    )

    wr_rom = bar.rd(0x0082_0164)
    wr_ctrl = bar.rd(0x0082_05b4)
    wr_dbg = bar.rd(0x0082_0b7c)
    lines.append(
        f"  FUSE_WR_SEC: OPT_SECURE_PMGR_ROM_WR_SECURE(0x820164)={fmt_word(wr_rom)}"
        f" OPT_SECURE_CTRL_WR_SECURE(0x8205b4)={fmt_word(wr_ctrl)}"
        f" OPT_SECURE_DEBUGCTRL_WR_SECURE(0x820b7c)={fmt_word(wr_dbg)}"
    )

    die = die_by_boot0(boot0) if bar_readable else None
    ptop_gpc = bar.rd(PTOP_SCAL_NUM_GPCS)
    if die is not None:
        gpc_slots = len(die["widths"])
    elif _reg_readable(ptop_gpc) and 1 <= ptop_gpc <= 8:
        gpc_slots = ptop_gpc
    else:
        gpc_slots = 6
    ppriv_raw = []
    ppriv_parts = []
    for g in range(gpc_slots):
        v = bar.rd(0x0012_4054 + g * 0x800)
        ppriv_raw.append(v)
        tag = unreadable_tag(v)
        if tag:
            ppriv_parts.append(f"GPC{g}=0x{v:08x}[{tag}]")
        elif v < 16:
            ppriv_parts.append(f"GPC{g}={v}(tpc={v + 1})")
        else:
            ppriv_parts.append(f"GPC{g}=0x{v:08x}")
    lines.append(
        f"  PRI_RING_TPC 0x00124054+0x800*g (active_tpc-1): {' '.join(ppriv_parts)}"
    )

    stat_gpc = bar.rd(AMPADA_STATUS_OPT_GPC)
    if not bar_readable:
        check_line = "  PRI_RING_TPC_CHECK: SKIPPED (PMC_BOOT_0 unreadable)"
    elif die is None:
        check_line = "  PRI_RING_TPC_CHECK: SKIPPED (unknown die layout)"
    elif not _reg_readable(stat_gpc):
        check_line = "  PRI_RING_TPC_CHECK: SKIPPED (STATUS_OPT_GPC unreadable)"
    else:
        active_ok = active_total = dis_ok = dis_total = 0
        unreadable_status = False
        unreadable_ring = False
        mismatches = []
        for g, w in enumerate(die["widths"]):
            pv = ppriv_raw[g]
            if (stat_gpc >> g) & 1:
                dis_total += 1
                if _badf_bucket(pv) == "FLOORSWEPT":
                    dis_ok += 1
                elif not _reg_readable(pv):
                    unreadable_ring = True
                else:
                    mismatches.append(f"GPC{g}(disabled,got={fmt_word(pv)})")
            else:
                active_total += 1
                st = bar.rd(0x0082_0c38 + g * 4)
                if not _reg_readable(st):
                    unreadable_status = True
                    continue
                if not _reg_readable(pv):
                    unreadable_ring = True
                    continue
                mask = (1 << w) - 1
                exp_tpc = max(0, w - (st & mask).bit_count())
                if pv < 16 and pv + 1 == exp_tpc:
                    active_ok += 1
                else:
                    mismatches.append(f"GPC{g}(exp_tpc={exp_tpc},got={fmt_word(pv)})")
        if mismatches:
            check_line = f"  PRI_RING_TPC_CHECK: MISMATCH ({', '.join(mismatches)})"
        elif unreadable_status:
            check_line = "  PRI_RING_TPC_CHECK: SKIPPED (STATUS_OPT_TPC_GPC unreadable)"
        elif unreadable_ring:
            check_line = "  PRI_RING_TPC_CHECK: SKIPPED (PRI_RING_TPC unreadable)"
        else:
            check_line = (
                f"  PRI_RING_TPC_CHECK: MATCH ({active_ok}/{active_total} active GPCs match"
                f" STATUS_OPT_TPC_GPC, {dis_ok}/{dis_total} disabled GPCs floorswept)"
            )
    lines.append(check_line)

    i2c_plm_raw = [(p, 0x0000_d7a0 + p * 4, bar.rd(0x0000_d7a0 + p * 4)) for p in range(10)]
    any_i2c_plm_readable = bar_readable and any(_reg_readable(v) for _, _, v in i2c_plm_raw)
    if any_i2c_plm_readable:
        open_i2c = 0
        non_open_i2c = []
        for p, off, v in i2c_plm_raw:
            if v == 0xFFFF_FFFF:
                open_i2c += 1
            else:
                non_open_i2c.append(f"I2C{p}(0x{off:08x})={fmt_word(v)}")
        non_open_desc = f"[{' '.join(non_open_i2c)}]" if non_open_i2c else "none"
        lines.append(
            f"  PMGR_I2C_PLM 0x0000d7a0..c4 (10 ports): open={open_i2c}/10 non-open={non_open_desc}"
        )
    else:
        lines.append("  PMGR_I2C_PLM 0x0000d7a0..c4 (10 ports): [UNREADABLE]")

    active_buses = []
    unreadable_ports = 0
    for p in range(10):
        timing = bar.rd(0x0000_d008 + p * 0x20)
        ovr = bar.rd(0x0000_d014 + p * 0x20)
        t_ok = _reg_readable(timing)
        o_ok = _reg_readable(ovr)
        if not t_ok and not o_ok:
            unreadable_ports += 1
            continue
        timing_active = t_ok and timing not in (0, 0x0001_010E)
        ovr_pullup = o_ok and (ovr & 0x30) != 0
        if timing_active or ovr_pullup:
            fields = []
            if timing_active:
                fields.append(f"t=0x{timing:08x}")
            if o_ok:
                fields.append(f"ovr=0x{ovr & 0xFF:02x}")
                if (ovr & 0x04) == 0:
                    fields.append("HW")
            else:
                fields.append(f"ovr={fmt_word(ovr)}")
            active_buses.append(f"p{p}({','.join(fields)})")
    if unreadable_ports == 10:
        active_bus_desc = "[UNREADABLE]"
    elif active_buses:
        active_bus_desc = f"[{' '.join(active_buses)}]"
    else:
        active_bus_desc = "none"
    lines.append(
        f"  PMGR_I2C_BUS (TIMING 0xd008+0x20p / OVR 0xd014+0x20p): active={active_bus_desc}"
    )

    gpio0 = bar.rd(0x0002_1200)
    tag = unreadable_tag(gpio0)
    if tag:
        gpio0_note = f"[{tag}]"
    else:
        sel = gpio0 & 0xFF
        out_val = (gpio0 >> 12) & 1
        out_en = (gpio0 >> 13) & 1
        sel_name = " VID_PWM" if sel == 0x5D else ""
        gpio0_note = f"(sel=0x{sel:02x}{sel_name} out_en={out_en} out={out_val})"
    lines.append(f"  GPIO0_OUTPUT_CNTL 0x00021200 = 0x{gpio0:08x} {gpio0_note}")
    lines.append(
        "  note: read-only Ampere barrier surface (0x825c00..0x825fff KFUSE deliberately skipped);"
        " PRI ring 0x124054+0x800*g per-GPC TPC count (issue #169)"
    )
    return lines


def report(bar, tag="", devpath=None):
    boot0 = bar.rd(0x0)
    fam, regs = family_of(boot0)
    if fam is None:
        if boot0 in (0, 0xFFFFFFFF):
            state = "all zeros" if boot0 == 0 else "all ones"
            print(f"  PMC_BOOT_0={hx32(boot0)} [{state}] - device likely D3 / MEM decode off; nothing to diagnose")
        else:
            print(f"  PMC_BOOT_0={hx32(boot0)} - NVIDIA-class unknown die; diagnosis-only pass (FEAT addresses unmapped)")
            print_topology(bar, boot0, "unknown")
        return None
    if fam == "pascal":
        print_core_debug_block(bar)
        pascal_scan(bar)
        print("  VERDICT: family recognized - Pascal/10-series scan only "
              "(no FEAT SS0/SS1/OVR unlock path; VBIOS DEVINIT/VDE research track)")
        return None
    if fam == "volta":
        print_core_debug_block(bar)
        volta_scan(bar)
        print("  VERDICT: family recognized - Volta GV100 read-only scan only "
              "(no FEAT SS0/SS1/OVR unlock path)")
        return None
    if regs is None:
        print(f"  VERDICT: family recognized - FEAT addresses not mapped for this family (diagnosis only)")
        print_topology(bar, boot0, fam)
        return None
    plm = bar.rd(regs["plm"])
    ss0 = bar.rd(regs["ss0"])
    ss1 = bar.rd(regs["ss1"])
    blackwell = fam.startswith("blackwell")

    # --- Windows ssdiag dump_debug order ---------------------------------
    can = print_core_debug_block(bar)
    # PSTRAPS decode (loader sample.rs fields, NvStrapsReBar-verified)
    s0, s1 = bar.rd(0x0010_1000), bar.rd(0x0010_100C)
    bar1_idx = ((s0 >> 14) & 3) + ((s1 >> 20) & 7)
    bar0_idx = (s1 >> 17) & 7
    bar1_sizes = ["64MiB", "128MiB", "256MiB", "512MiB", "1GiB", "2GiB",
                  "4GiB", "8GiB", "16GiB", "32GiB", "64GiB"]
    ltc_per_fbp = bar.rd(0x0002_2450) & 0x1F
    print(f"  PSTRAPS: BAR1 index {bar1_idx} = "
          f"{bar1_sizes[bar1_idx] if 0 <= bar1_idx < len(bar1_sizes) else 'reserved(>10)'}"
          f"   BAR0 = {16 << min(bar0_idx, 27)}MiB   "
          f"BAR3 = {1 if (s1 & 0x0080_0000) else 2}xBAR0   "
          f"override_en = {s0 >> 31}   LTC/FBP(PTOP 0x22450) = {ltc_per_fbp}")
    if fam in ("ampere", "ada", "hopper") or blackwell:
        gpc, tpc = bar.rd(0x0002_2430), bar.rd(0x0002_2434)
        fbp, fbpa = bar.rd(0x0002_2438), bar.rd(0x0002_243C)

        def _topo(v):
            b = badf_bucket(v)
            return f"{hx32(v)} [{b}]" if b else str(v)

        print("  PTOP topology (0x22430/34/38/3c) "
              f"GPC={_topo(gpc)} TPC/GPC={_topo(tpc)} "
              f"FBP={_topo(fbp)} FBPA={_topo(fbpa)}")
        summary = ptop_topology_summary(boot0, blackwell, gpc, tpc)
        if summary:
            print(f"    topology: {summary}")
        if _reg_readable(bar.rd(0x0082_0000)):
            lo, hi = bar.rd(0x0082_0344), bar.rd(0x0082_0348)
            print(f"  PDI (0x820344/48)      = {hx32(lo)}/{hx32(hi)} -> "
                  f"{((hi & 0xFFFFFFFF) << 32) | (lo & 0xFFFFFFFF):#018x}")
        ps18 = bar.rd(0x0011_802C)
        b = badf_bucket(ps18)
        print(f"  FUSEPS18_CTRL          {0x0011_802C:#010x}= {hx32(ps18)}"
              f"{f' [{b}]' if b else ''}")
    _print_feat_cluster(bar, fam, blackwell)
    if blackwell:
        print("  --- blackwell fuse/aux block (read-only; selectors are fuse mirrors) ---")
        # GB20x TPC CTRL overrides (0x820838+4g, 12 GPCs; ssdiag 0.7.7 parity, discussion #216).
        tpc_ctrl = " ".join(f"{hx32(bar.rd(TPC_CTRL_BASE + 4 * g))}" for g in range(12))
        print(f"  TPC_CTRL (0x820838+4g, 12 GPCs): {tpc_ctrl}")
        rrow(bar, BLACKWELL_ROWS)
        print(f"  READOUT_1 fields (imla0 fmla16 fmla32 ffma imla1 imla2 imla3 imla4 DP) ="
              f" {decode_readout1(bar.rd(0x0082_3818))}")
        print("  note: on Blackwell selector 3 measures ~HALF rate, not the Ada 1/8 - trust the raw word")
        print("  note: FUSE_EN_SW_OVERRIDE=0 gates CTRL_OPT floorsweep only; FUSE_FEAT_OVR_DIS=0 leaves the"
              " override path open; FUSE_SS_PLM is NOT the effective gate")
    print("  --- family-specific lines (safe reads; badf on the wrong die is expected) ---")
    rrow(bar, ADA_ROWS)
    rrow(bar, AD1X_ROWS)
    rrow(bar, ADA_FUSE_ROWS)
    if fam in ("ampere", "ada", "hopper") or blackwell:
        # The per-GPC TPC matrix is printed once by the default one-shot
        # pipeline check (print_ampada_pipeline_check); printing dump_tpc here
        # too duplicated it right before gr_plan on 4060.
        dump_gr_plan(bar, fam)
    elif fam == "turing":
        dump_gr_plan(bar, fam)
    print("  --- pcie/gen2 probe (field round 3 union: cmp50hx patch04 + cmpunlocker 0007 + bar1 + L2) ---")
    rrow(bar, PCIE_LINK_ROWS)
    rrow(bar, XP3G_ROWS)
    rrow(bar, OPT_FUSE_ROWS)
    # GA100 PR#55 SM banks / OVR region (read-only; every family, badf is data).
    print(f"  GA100_SM_OVR_RGN {hx32(GA100_SM_OVR_BASE)}..{GA100_SM_OVR_BASE + 4 * (GA100_SM_OVR_REGION_WORDS - 1):#010x} (island 0x820a40+4g = RECONF-cancel OVR per cmpunlocker#55/#58)")
    for chunk in range(0, GA100_SM_OVR_REGION_WORDS, 8):
        start = GA100_SM_OVR_BASE + 4 * chunk
        zone = "guard" if start < GA100_SM_OVR_ISLAND else ("island" if start < GA100_SM_OVR_ISLAND + 32 * 4 else "tail")
        cells = " ".join(f"{hx32(bar.rd(GA100_SM_OVR_BASE + 4 * i))}"
                         for i in range(chunk, min(chunk + 8, GA100_SM_OVR_REGION_WORDS)))
        print(f"    [{zone}] {hx32(start)} {cells}")
    stat = "  ".join(f"{hx32(bar.rd(GA100_SM_STATUS_BASE + 4 * g))}" for g in range(GA100_GPCS))
    print(f"  GA100_SM_STAT {stat}")
    print("  --- ampere/ada FEAT sweep (M1 cluster) ---")
    for i in range(0, len(AMPADA_SWEEP), 5):
        row = AMPADA_SWEEP[i:i+5]
        print("  " + "  ".join(f"{o:#09x}={hx32(bar.rd(o))}" for o in row))
    print("  --- PLM survey (cmp170hx 26-register union) ---")
    for i in range(0, len(PLM_SURVEY), 4):
        row = PLM_SURVEY[i:i+4]
        print("  " + "  ".join(f"{o:#09x}={hx32(bar.rd(o))}" for o in row))
    rrow(bar, PRIV_ROWS)
    print("  --- ga100 vfi dictionary (kate-land/ga100vfi; read-only, cross-die probe) ---")
    die_id = (boot0 >> 20) & 0xFFF
    ga100_probe = []
    for label, rows in [
        ("fusectl", GA100_FUSECTL_ROWS),
        ("sec-alias", GA100_SEC_ALIAS_ROWS),
        ("speed-sel", GA100_SPEED_SEL_ROWS),
        ("status-opt", GA100_STATUS_OPT_ROWS),
        ("opt-dis", GA100_OPT_DIS_ROWS),
        ("devid", GA100_DEVID_ROWS),
        ("tpc-def", GA100_TPC_DEF_ROWS),
        ("cp-shadow", GA100_CP_ROWS),
    ]:
        for name, off in rows:
            v = bar.rd(off)
            if die_id == 0x170 and label in ("fusectl", "sec-alias"):
                ga100_probe.append((name, v))
            note = f" ({decode_plm(v)})" if name.endswith("PLM") else ""
            b = None if name.endswith("PLM") else badf_bucket(v)
            tag_s = f" [{b}]" if b else ""
            # Round 4 label, corrected round 6: bank A is NOT the GPC0
            # disable mask - 4090/4080 read identical 1,0,1,0 despite
            # different GPC0 masks (0x3f vs 0x01), a proven coincidence -
            # it is die-constant data of unknown role.
            ada_note = ""
            if fam == "ada":
                if 0x0082_03A0 <= off <= 0x0082_03B8:
                    ada_note = " [Ada bank A: die-constant, NOT GPC0 disable]"
                elif name in ("TPC_GPC7_DEFECTIVE", "TPC_GPC7_DISABLE_CP"):
                    ada_note = " [GA100-only]"
            print(f"  {label:<10} {name:<26} = {hx32(v)}{note}{tag_s}{ada_note}")
    if fam == "ampere" and die_id == 0x170:
        _goldilocks_verdict(ga100_probe)
    elif fam == "ampere":
        _goldilocks_verdict_ga10x(bar)
    for label, base, count in [
        ("PES_GPC", GA100_PES_STATUS_BASE, 12),
        ("ROP_L2_FBP", GA100_ROP_L2_STATUS_BASE, 16),
        ("TPC_GPC", GA100_TPC_STATUS_BASE, 32),
        ("TPC_DIS", GA100_TPC_DISABLE_BASE, 12),
        ("TPC_RECFG_G100", GA100_TPC_RECONFIG_BASE, 12),
        ("TPC_RECFG_ADA", AD10X_TPC_RECONFIG_BASE, 12),
        ("ROP_GPC_ADA", AD10X_ROP_PER_GPC_BASE, 12),
    ]:
        for chunk in range(0, count, 8):
            cells = []
            for i in range(chunk, min(chunk + 8, count)):
                v = bar.rd(base + 4 * i)
                cells.append(f"{hx32(v)}")
            print(f"  {label:<10} [{chunk:>2}] " + " ".join(cells))
    if fam == "ada":
        # ad102-fuse-map (issue #328 + high-GPC map): GPC10/11's raw
        # OPT_TPC_GPCn_DISABLE moved to 0x820BA0/0x820BA4 because 0x820788/
        # 0x82078C are GPC0/1 _RECONFIG on AD10x; GPC8/9 stay at 0x820780/84
        # (0x3F on a whole-cut GPC, 0 when the cut is RECONFIG only). The
        # contiguous 0x820760+4g TPC_DIS row above reads the GPC0/1 RECONF
        # words at the GPC10/11 slots; GPC6..11 RECONF also moved off the
        # contiguous 0x820788 array.
        cells = " ".join(f"{hx32(bar.rd(0x0082_0BA0 + 4 * i))}" for i in range(2))
        print(f"  TPC_DIS_ADA [ 0] {cells}  (GPC10/11 raw disable, relocated)")
        cells = " ".join(hx32(bar.rd(ADA_TPC_RECONFIG[g])) for g in range(6))
        print(f"  TPC_RECFG_MAP [0..5] {cells}  (GPC0..5 @0x820788+4g)")
        cells = " ".join(hx32(bar.rd(ADA_TPC_RECONFIG[g])) for g in range(6, 12))
        print("  TPC_RECFG_MAP [6..11] " + cells +
              "  (GPC6..11 @0x820B94,0x821218,0x82121C,0x821238,0x82123C,0x82125C)")
    if fam == "ampere":
        gpc, tpc = bar.rd(0x0002_2430), bar.rd(0x0002_2434)
        if 1 <= gpc <= 16 and 1 <= tpc <= 32:
            mask = 0xFFFF_FFFF if tpc == 32 else (1 << tpc) - 1
            off_tpc = 0
            readable = True
            for g in range(gpc):
                m = bar.rd(GA100_TPC_STATUS_BASE + g * 4)
                if not _reg_readable(m):
                    readable = False
                    break
                off_tpc += (m & mask).bit_count()
            if readable:
                total_tpc = gpc * tpc
                enabled_tpc = max(0, total_tpc - off_tpc)
                print("  CAPABILITY (fuse-domain): "
                      f"SM enabled={enabled_tpc * 2} die-full={total_tpc * 2} "
                      f"delta={(total_tpc - enabled_tpc) * 2} "
                      f"[{enabled_tpc} TPC on, {off_tpc} off; STATUS bit set = "
                      "TPC fused off; SS unlock does not add SMs]")
    # i237 disassembly round: clock trims, VBIOS override pairs, PLM bits.
    print("  --- i237 disassembly round (595.44.15-sourced; read-only) ---")
    print("  CLK_TRIMS (10-bit words: bits[5:0] signed-6 temp, bits[9:6] signed-4 volt)")
    for t in CLK_VF_SPEEDO_TRIMS:
        v = bar.rd(t)
        b = badf_bucket(v)
        if b:
            print(f"    {hx32(t)} = {hx32(v)} [{b}]")
            continue
        t6 = (v & 0x3F) - 64 if v & 0x20 else (v & 0x3F)
        hi = (v >> 6) & 0xF
        v4 = hi - 16 if hi & 0x8 else hi
        print(f"    {hx32(t)} = {hx32(v)} temp={t6:+} volt={v4:+}")
    for base, pairs in VBIOS_OVR_PAIR_REGIONS:
        printed = 0
        for chunk in range(pairs):
            off = base + chunk * 8
            d, c = bar.rd(off), bar.rd(off + 4)
            if d == 0 and c == 0:
                continue
            if printed % 4 == 0:
                if printed > 0:
                    print()
                # row header = this line's first pair address (pairs step +8)
                print(f"  OVR_PAIRS  {hx32(off)}", end="")
            print(f" d={hx32(d)} c={hx32(c)}", end="")
            printed += 1
        if printed > 0:
            print()
    # #237 round 4: the per-FBP L2 arrays on Ada + the packing identity.
    ltc_fbp = [bar.rd(GA100_ROP_L2_STATUS_BASE + 4 * f) for f in range(6)]

    def _ltc_nibble(k):
        v = bar.rd(LTS_LTC0_SLICE + k * LTS_LTC_STRIDE)
        return None if badf_bucket(v) is not None else lts_disable_nibble(v)

    preds = l2_pred_fbps(ltc_fbp, _ltc_nibble)
    print("  L2_FBP (fbp=0..5; cand 0x821200+4f / sw 0x822080+4f / eff 0x822900+4f; pred = active-LTC walk over LTC_FBP enable bits, disabled slot nibble 0xf)")
    for f in range(6):
        c = bar.rd(AD10X_L2_CAND_FBP + 4 * f)
        s = bar.rd(AD10X_L2_SW_FBP + 4 * f)
        e = bar.rd(AD10X_L2_EFF_FBP + 4 * f)
        pr = preds[f]
        if pr is not None:
            marks = ""
            for nm, w in (("cand", c), ("eff", e)):
                if badf_bucket(w) is None:
                    tag_s = "pack" if w == pr else f"!=pack({pr:#04x})"
                    marks += f" {nm}={tag_s}"
            pred_s = f"{pr:#04x}"
        else:
            pred_s, marks = "n/a", ""
        print(f"    FBP[{f}] {AD10X_L2_CAND_FBP + 4 * f:#010x} cand={hx32(c)} sw={hx32(s)} eff={hx32(e)} pred={pred_s}{marks}")
    cp = [bar.rd(0x0082_1220 + 4 * f) for f in range(8)]
    df = [bar.rd(0x0082_1240 + 4 * f) for f in range(8)]
    print("  L2_CP_FBP 0x821220+4f (per-FBP slice chip-probe disable copy): " + " ".join(f"{hx32(v)}" for v in cp))
    print("  L2_DEF_FBP 0x821240+4f (per-FBP slice-defect bank, candidate): " + " ".join(f"{hx32(v)}" for v in df))
    print("  OBJFUSE_248 (0x557bd4 paths: 0x821224; fbp<2 0x8220c0/c4; fbp>=2 0x822100+4f)")
    for name, off in OBJFUSE_248_ROWS:
        v = bar.rd(off)
        b = badf_bucket(v)
        tag_s = f" [{b}]" if b else ""
        print(f"    {name:<14} {hx32(off)} = {hx32(v)}{tag_s}")
    print("  FBPA_TRIM (0x8211c0..0x821240; per-FBPA mem/PHY trim fuses, ex-L2_DEF_SCAN; DEF hunt stays at OBJFUSE +0x248)")
    for chunk in range(0, AD10X_FBPA_TRIM_WORDS, 8):
        cells = " ".join(f"{hx32(bar.rd(AD10X_FBPA_TRIM_BASE + 4 * i))}"
                         for i in range(chunk, min(chunk + 8, AD10X_FBPA_TRIM_WORDS)))
        print(f"    {AD10X_FBPA_TRIM_BASE + 4 * chunk:#010x} {cells}")
    for name, base, words in (
        ("APP08_SRC_A", APP08_SRC_A_BASE, APP08_SRC_A_WORDS),
        ("APP08_SRC_B", APP08_SRC_B_BASE, APP08_SRC_B_WORDS),
    ):
        print(f"  {name} ({base + 4 * (words - 1):#010x} end, {words} words)")
        for chunk in range(0, words, 8):
            cells = " ".join(f"{hx32(bar.rd(base + 4 * i))}"
                             for i in range(chunk, min(chunk + 8, words)))
            print(f"    {base + 4 * chunk:#010x} {cells}")
    pl0we = bar.rd(PLM_PL0_WE)
    print(f"  PLM_PL0_WE {hx32(PLM_PL0_WE)} = {hx32(pl0we)} bit4={(pl0we >> 4) & 1} (FUSECTRL_PLM bit4; 1=host-level writes enabled)")
    q1 = bar.rd(APP08_GATE_Q1)
    q5 = bar.rd(APP08_GATE_Q5)
    print(f"  APP08_GATE_Q1 {hx32(APP08_GATE_Q1)} = {hx32(q1)} bit0={q1 & 1} (OBJFUSE query 0xff000001; retail 0)")
    print(f"  APP08_GATE_Q5 {hx32(APP08_GATE_Q5)} = {hx32(q5)} bit0={q5 & 1} (OBJFUSE query 0xff000005; retail 1)")
    pl2_bits = []
    for p in PLM_PL2_WE:
        v = bar.rd(p)
        pl2_bits.append(None if badf_bucket(v) else (v >> 6) & 1)
    if badf_bucket(q1) or badf_bucket(q5):
        helper, gate = "?", "?"
    else:
        h = (q1 & 1) != 0 or (q5 & 1) == 0
        helper = "PASS" if h else "BLOCK"
        if not h:
            gate = "CLOSED"
        elif pl2_bits == [1, 1]:
            gate = "OPEN"
        elif any(b is None for b in pl2_bits):
            gate = "?"
        else:
            gate = "CLOSED"
    print(f"  APP08_HELPER_944C = {helper} ((q1&1)!=0 || (q5&1)==0)")
    for p, b6 in zip(PLM_PL2_WE, pl2_bits):
        v = bar.rd(p)
        print(f"  PLM_PL2_WE {hx32(p)} = {hx32(v)} bit6={'?' if b6 is None else b6} (VBIOS app08 gate)")
    print(f"  APP08_WRITE_GATE = {gate} (PL2 pair bit6=1/1 + helper 0x944c; DMEM8[0x646]/[0x64d] are ROM-internal)")
    print("  --- ga100-ff-tools cross round (kprinssu map; read-only) ---")
    # IFF_RECORD row range + MAGIC_D dual bits.
    iff = bar.rd(0x0082_0050)
    b = badf_bucket(iff)
    if b:
        print(f"  IFF_RECORD {0x0082_0050:#010x} = {hx32(iff)} [{b}] (row-range decode needs a plain word; TU106 PL0-blocks it)")
    else:
        start, last = iff_decode(iff)
        fa = bar.rd(0x0082_0004)
        agree = ""
        if badf_bucket(fa) is None and fa == last:
            agree = " ; == FUSE_ADDR"
        print(f"  IFF_RECORD {0x0082_0050:#010x} = {hx32(iff)} rows={start}..{last} ({last + 1} rows; GA100 domain 222..511 - consumer dies extend{agree})")
    magic = bar.rd(0x0082_0520)
    b = badf_bucket(magic)
    if b:
        print(f"  MAGIC_D_BITS {0x0082_0520:#010x} = {hx32(magic)} [{b}] (bit decode needs a plain word)")
    else:
        print(f"  MAGIC_D_BITS {0x0082_0520:#010x} = {hx32(magic)} bit21(app08 target)={(magic >> 21) & 1} bit25(gen4 restriction)={(magic >> 25) & 1}")
    if blackwell:
        print("  GB20X_PES   (HAL 67-71 relocated face)")
        print("   PES_STATUS " + " ".join(
            f"{hx32(bar.rd(GB20X_PES_STATUS_BASE + 4 * g))}" for g in range(12)))
        v = bar.rd(GB20X_OFA_DISABLE)
        b = badf_bucket(v)
        print(f"   OFA_DISABLE {hx32(v)}" + (f" [{b}]" if b else ""))
        print("   FBP_LTC    " + " ".join(
            f"{hx32(bar.rd(0x0082_2900 + 4 * f))}" for f in range(8)))
    # #237 round 3: per-LTC LTS (L2 slice) masks - flat BAR0, every family.
    print("  LTS_L2SLICE (per-LTC 4-bit slice mask = (~val>>10)&0xf; flat 0x14002c + 0x2000*K)")
    for k in range(LTS_LTC_SLOTS):
        a = LTS_LTC0_SLICE + k * LTS_LTC_STRIDE
        v = bar.rd(a)
        b = badf_bucket(v)
        if b:
            print(f"    LTC[{k:>2}] {hx32(a)} = {hx32(v)} [{b}]")
            continue
        active = (~(v >> 10)) & 0xF
        print(f"    LTC[{k:>2}] {hx32(a)} = {hx32(v)} slices={active:04b} ({active.bit_count()}/4)")
    v = bar.rd(LTS_BROADCAST)
    b = badf_bucket(v)
    if b:
        print(f"    BCAST     {hx32(LTS_BROADCAST)} = {hx32(v)} [{b}]")
    else:
        active = (~(v >> 10)) & 0xF
        print(f"    BCAST     {hx32(LTS_BROADCAST)} = {hx32(v)} slices={active:04b} ({active.bit_count()}/4)")
    for name, off in (("LTCNT_LO", LTS_BCAST_LOW), ("LTCNT_HI", LTS_BCAST_HIGH), ("LTCNT_SRC", RING_LTC_COUNT)):
        v = bar.rd(off)
        b = badf_bucket(v)
        if b:
            print(f"    {name:<9} {hx32(off)} = {hx32(v)} [{b}]")
        else:
            print(f"    {name:<9} {hx32(off)} = {hx32(v)} ltcnt={v & 0x1f}")
    print("  note: ga100 offsets, NV_FUSE_OPT_ prefix dropped; badf5040 = PL0-blocked (exists-behind-PLM OR")
    print("  cross-block absence - the filter precedes decode); plain value = GA100 semantics;"
          " ffffffff/badf1100 = not decoded here")
    if fam == "ampere":
        for line in ampere_barrier_telemetry_lines(bar):
            print(line)
    if fam == "turing":
        # Mirror-round verdict (2026-11-11): on Turing the GA100-layout option
        # VALUES live at -0x7FF000 (the #187/TU104 bank); 0x820xxx is a
        # control-agreeing surface with empty option slots. The shift is only
        # defined inside the 0x82xxxx bank - the two PRI-ring rows at
        # 0x1200xx stay flat (they are already printed above).
        print("  --- turing fuse bank (ga100 dictionary at -0x7FF000; #13 / cold-values TU104) ---")
        for label, rows in [
            ("fusectl", GA100_FUSECTL_ROWS),
            ("sec-alias", GA100_SEC_ALIAS_ROWS),
            ("speed-sel", GA100_SPEED_SEL_ROWS),
            ("status-opt", GA100_STATUS_OPT_ROWS),
            ("opt-dis", GA100_OPT_DIS_ROWS),
            ("devid", GA100_DEVID_ROWS),
            ("tpc-def", GA100_TPC_DEF_ROWS),
            ("cp-shadow", GA100_CP_ROWS),
        ]:
            for name, off in rows:
                if off < 0x800_000:
                    continue  # not an option-bank row (the two RING words)
                v = bar.rd(off - 0x7FF_000)
                note = f" ({decode_plm(v)})" if name.endswith("PLM") else ""
                b = None if name.endswith("PLM") else badf_bucket(v)
                tag_s = f" [{b}]" if b else ""
                print(f"  {label:<10} {name:<26} = {hx32(v)}{note}{tag_s}")
        # FEATURE_FUSES_OVERRIDE_DISABLE is not in the dictionary list; the
        # shifted 0x213f0 is the live copy on Turing (0 = override domain open).
        v = bar.rd(0x0082_03F0 - 0x7FF_000)
        b = badf_bucket(v)
        tag_s = f" [{b}]" if b else ""
        print(f"  {'opt-dis':<10} {'FEATURE_FUSES_OVERRIDE_DISABLE':<26} = "
              f"{hx32(v)}{tag_s}")
        for label, base, count in [
            ("PES_GPC", GA100_PES_STATUS_BASE, 12),
            ("LTC_FBP", GA100_ROP_L2_STATUS_BASE, 16),
            ("TPC_GPC", GA100_TPC_STATUS_BASE, 32),
        ]:
            for chunk in range(0, count, 8):
                cells = []
                for i in range(chunk, min(chunk + 8, count)):
                    v = bar.rd(base - 0x7FF_000 + 4 * i)
                    cells.append(f"{hx32(v)}")
                print(f"  {label:<10} [{chunk:>2}] " + " ".join(cells))
    print("  --- turing mirror probe (0x820xxx vs -0x800000 vs -0x7FF000; open-questions #13) ---")
    print("  {:<24} {:>13} {:>13} {:>13}".format("word", "0x820xxx", "-0x800000", "-0x7FF000"))
    for name, off in GA100_MIRROR_WORDS:
        cells = []
        for base in (0, 0x800_000, 0x7FF_000):
            v = bar.rd(off - base)
            cells.append(f"{hx32(v)}")
        print(f"  {name:<24} " + " ".join(f"{c:>13}" for c in cells))
    print("  note: mirror == primary means a bit-23 alias (both addresses valid); mirror badf while")
    print("  primary is plain means 0x820xxx exclusive; different plain values in two columns = two live banks")
    # Topology block (Windows dump_debug ends with print_topology_diag).
    print_topology(bar, boot0, fam)
    if fam == "turing":
        print_turing_pipeline_check(bar, devpath)
    elif fam in ("ampere", "ada", "hopper"):
        print_ampada_pipeline_check(bar, devpath)
        if fam in ("ampere", "ada"):
            print_ampada_ecc_diag(bar, fam)
    elif blackwell:
        dump_tpc(bar)
    is_tu11x = is_tu11x_boot0(boot0)
    if is_tu11x:
        fs = tu11x_fuse_state(bar)
        unlocked = fs["unlocked"]
    else:
        unlocked = ss0 == SS0_UNLOCK and ss1 == SS1_UNLOCK
    reapply_ok = (not is_tu11x and not unlocked and plm == 0xFFFF_FFFF
                  and fam != "hopper" and not blackwell)
    if is_tu11x:
        verdict = ("UNLOCKED (TU11x fuse-shadow state live; FEAT SS0/SS1 are not "
                   "the carrier; effective SM rate needs a benchmark)"
                   if unlocked else
                   "not unlocked (TU11x fuse-shadow checklist incomplete; "
                   "FEAT SS0/SS1 are not the verdict)")
    else:
        verdict = "UNLOCKED (override values live)" if unlocked else "not unlocked"
    print(f"  VERDICT: {verdict}"
          f"{' - reapply available (door open)' if reapply_ok else ''}")
    if blackwell:
        print("  FAMILY NOTE: no SEC2 stage and no GB20x booter on Blackwell - the transaction cannot run"
              " on this die; the FEAT block is read-only here (docs/blackwell-gb20x-status.md)")
        print("  FAMILY NOTE: nonzero SS0/SS1 are pre-driver shadow state, not an unlock -"
              " enable bits clear means the fused selectors are in force")
    if fam == "hopper":
        print("  FAMILY NOTE: Hopper GH100 (H100/H200) has no supported unlock transaction path -"
              " this is a read-only diagnostic scan of the shared 0x823xxx FEAT/fuse surface")
        fcp = bar.rd(0x0082_00F8)
        pl0_we = (fcp >> 4) & 1
        print(f"  FUSEROWS PRECHECK: FUSECTRL_PLM 0x008200f8={hx32(fcp)} bit4={pl0_we} -> "
              + ("host FUSEADDR writes CLOSED (PLM-gated): row dump cannot latch (GB20x-style)" if not pl0_we
                 else "host FUSEADDR writes OPEN"))
    can_messages = {
        ("intact", True): "intact + SS live - no reset, nothing rewrote the state after handoff",
        ("intact", False): "intact + SS gone - no reset; something WROTE the FEAT block (driver init / devinit replay, not a power event)",
        ("cleared", True): "cleared + SS live - a reset happened but the AON island survived it (FLR/SBR class, not a rail-off)",
        ("cleared", False): "cleared + SS gone - a reset hit this boot after the EFI handoff (expected anonymous relock)",
        ("partial", True): "partial - narrow-domain reset, or a devinit rewrote one of the two words",
        ("partial", False): "partial - narrow-domain reset, or a devinit rewrote one of the two words",
        ("other", True): "rewritten to third values - a devinit/BIOS pass ran over the pair",
        ("other", False): "rewritten to third values - a devinit/BIOS pass ran over the pair (no unlock was armed on this boot)",
    }
    if is_tu11x:
        tu11x_messages = {
            ("intact", True): "intact + TU11x fuse-shadow state live - no reset since handoff; FEAT SS0/SS1 factory values are expected (not the carrier)",
            ("intact", False): "intact - no reset since handoff; TU11x FEAT SS0/SS1 factory values are expected (not the carrier) - see the TU11x fuse-shadow checklist",
            ("cleared", True): "cleared + TU11x fuse-shadow state live - a reset happened but the shadow overrides survived (FLR/SBR class, or arm-skipped run)",
            ("cleared", False): "cleared + TU11x fuse-shadow state gone - a reset hit this boot after the EFI handoff (expected after power loss/relock)",
            ("partial", True): "partial - narrow-domain reset, or a devinit rewrote one of the two words",
            ("partial", False): "partial - narrow-domain reset, or a devinit rewrote one of the two words",
            ("other", True): "rewritten to third values - a devinit/BIOS pass ran over the pair",
            ("other", False): "rewritten to third values - a devinit/BIOS pass ran over the pair",
        }
        can_msg = tu11x_messages.get(
            (can, unlocked),
            "unreadable - BAR0 reads poisoned here (parked function / no MEM decode?)")
    else:
        can_msg = can_messages.get((can, unlocked),
                                   "unreadable - BAR0 reads poisoned here (parked function / no MEM decode?)")
        if can == "cleared" and unlocked and plm == 0xFFFF_FFFF:
            can_msg = ("0/0 with an OPEN gate - most likely the loader never armed it "
                       "(\tx-no-canary.txt / arm-skipped run), NOT a reset; check the loader log's CANARY lines")
    print(f"  CANARY: {can_msg}")
    return fam, regs, plm, unlocked


# --- #237 round 6: --fuserows, WRITE MODE (user-approved) ---
# The same fuse-controller IP block lives at two bases: GA10x/Ada at
# 0x820000, Turing at 0x21000 (envytools pfuse; both read plausible idle
# CTRL on the 2070). Offsets inside the block are identical.
FUSE_BASE_GA100_LAYOUT, FUSE_BASE_TURING = 0x0082_0000, 0x0002_1000
FUSE_CMD_READ, FUSE_CMD_MASK, FUSE_SPIN_LIMIT = 0x1, 0x3, 1 << 20
FUSE_MAX_ROWS = 512


def fuse_ctrl(base):
    return base


def fuse_ctrl_plm(base):
    return base + 0xF8


def fuse_addr(base):
    return base + 0x4


def fuse_data(base):
    return base + 0x8


def fuse_iff(base):
    return base + 0x50


def fuse_debug(base):
    return base + 0x60


def fuse_crc(base):
    return base + 0x70


def _fuse_guard_ok(bar, base, crc_readable=True):
    """One ff-tools guard round; returns an error string or None.

    crc_readable=False (Turing: CRC_STATUS badf at PL0) skips the CRC
    check - decided once before any write, announced in the header.
    """
    ctrl = bar.rd(fuse_ctrl(base))
    if ctrl & 0xFFFF0000 == 0xBADF0000:
        return f"FUSECTRL reads {ctrl:#010x} (PRI error) - controller not accessible"
    if ctrl == 0xFFFF_FFFF:
        return "FUSECTRL reads all-ones - not decoded/accessible here"
    if (ctrl >> 16) & 31 != 4 or ctrl & FUSE_CMD_MASK != 0:
        return f"FUSECTRL {ctrl:#010x} not idle (state={(ctrl >> 16) & 31} cmd={ctrl & FUSE_CMD_MASK})"
    crc = bar.rd(fuse_crc(base))
    # GA100 reads bare 0x55 (ff-tools full-word check); EVERY consumer die
    # observed reads 0x4555 (GA106 live 2026-11-22 user run + GA102/AD103/
    # AD107/AD102 archived) - the low byte is the ready signature, upper
    # bits carry die-dependent status. Strict equality was GA100-tuned and
    # aborted GA10x/Ada before any row.
    if crc_readable and crc & 0xFF != 0x55:
        return f"CRC_STATUS {crc:#010x} - low byte != 0x55"
    dbg = bar.rd(fuse_debug(base))
    if dbg & 0xFFFF0000 == 0xBADF0000 or dbg == 0xFFFF_FFFF:
        return f"FUSEDEBUG {dbg:#010x} unreadable - debug state unknown"
    # Two observed-normal values: 0 on GA100/GA10x, 0x400000 on Ada
    # (4060L/4090/2860, identical locked and unlocked). Anything else is an
    # unknown debug state - row data could be falsified; abort rather than
    # guess bit semantics we do not have.
    if dbg != 0 and dbg != 0x0040_0000:
        return f"FUSEDEBUG {dbg:#010x} not a known-normal value (0 GA100/GA10x, 0x400000 Ada) - possible debug mode, row data could be falsified"
    return None


HOPPER_FUSEROWS_APPROVED_DEVIDS = (0x2330,)  # H100 GH100, owner-approved 2026-12-28
HOPPER_FUSECTRL_PLM = 0x0082_00F8


def hopper_fuserows_gate(bar, devid):
    """Gate Hopper --fuserows (WRITE MODE): H100 only, host-write gate open.

    The owner approved fuse-row scanning for H100 GH100 (10de:2330) on
    2026-12-28. Keep H200 (10de:2335) and any other/closed-PLM Hopper
    card refused with zero writes; return (allowed, reason).
    """
    fcp = bar.rd(HOPPER_FUSECTRL_PLM)
    pl0_we = (fcp >> 4) & 1
    if devid in HOPPER_FUSEROWS_APPROVED_DEVIDS:
        if pl0_we:
            return True, (f"FUSECTRL_PLM {hx32(fcp)} bit4={pl0_we} "
                          "(host-write open; owner-approved H100 GH100 write mode)")
        return False, (f"FUSECTRL_PLM {hx32(fcp)} bit4={pl0_we} - PL0-write "
                       "CLOSED: FUSEADDR writes are PLM-gated, row dump blocked")
    if devid == 0x2335:
        return False, (f"H200 GH100 (10de:2335) remains refused; FUSECTRL_PLM "
                       f"{hx32(fcp)} bit4={pl0_we}")
    did_s = f"{devid:04x}" if isinstance(devid, int) else "unknown"
    return False, (f"10de:{did_s} is not the owner-approved H100 (10de:2330) "
                   f"for Hopper --fuserows; FUSECTRL_PLM {hx32(fcp)} bit4={pl0_we}")


def _fuse_wait_idle(bar, base):
    for _ in range(FUSE_SPIN_LIMIT):
        ctrl = bar.rd(fuse_ctrl(base))
        if (ctrl >> 16) & 31 == 4 and ctrl & FUSE_CMD_MASK == 0:
            return None
    return "controller never returned to idle within the spin limit"


def fuse_rir_read(bar, base=FUSE_BASE_GA100_LAYOUT):
    """8-row RIR repair-macro read (ssdiag 0.8.21 parity, WRITE MODE).

    Same write set as the row dump plus DEBUGCTRL.RWL: FUSECTRL
    cancel/CMD_READ, FUSEADDR 0..7 (latch-checked), DEBUGCTRL bit1; no
    programming command, no FUSEWDATA write. Leaving RWL set can wedge the
    controller, so every exit path restores DEBUGCTRL and FUSEADDR, and
    success is only reported after both read-backs match the saved values.
    Geometry is GA100-validated; other dies share the fuse-controller IP and
    run default-on (owner decision), guarded by the latch/restore checks.
    Returns [(row, value)] or None.
    """
    print("--- RIR MACRO READ (WRITE MODE) - writes: FUSECTRL, FUSEADDR 0..7, DEBUGCTRL.RWL; no programming command ---")
    crc_word = bar.rd(fuse_crc(base))
    crc_readable = not (crc_word & 0xFFFF0000 == 0xBADF0000 or crc_word == 0xFFFF_FFFF)
    err = _fuse_guard_ok(bar, base, crc_readable)
    if err:
        print(f"  RIR ABORT: {err} - no RIR read performed")
        return None
    dc0 = bar.rd(fuse_debug(base))
    addr0 = bar.rd(fuse_addr(base))
    if addr0 & 0xFFFF0000 == 0xBADF0000 or addr0 == 0xFFFF_FFFF:
        print(f"  RIR ABORT: FUSEADDR {addr0:#010x} unreadable - no RIR read performed")
        return None
    # The resting FUSEADDR bound follows the per-die IFF domain when the
    # record is readable (ssdiag parity, commit 0c698021): the GA100 512-row
    # fallback aborted the default RIR read on AD102 (FUSEADDR 831 in the
    # 832-row IFF domain 0..0x33f). Same rule as the row dump's pre-check.
    iff = bar.rd(fuse_iff(base))
    iff_readable = not (iff & 0xFFFF0000 == 0xBADF0000 or iff == 0xFFFF_FFFF)
    if iff_readable:
        _, last = iff_decode(iff)
        cap, cap_src = last + 1, "IFF domain"
    else:
        cap, cap_src = FUSE_MAX_ROWS, "GA100 fallback"
    if addr0 >= cap:
        print(f"  RIR ABORT: FUSEADDR {addr0} outside the {cap}-row address cap ({cap_src}) - controller not in the expected state")
        return None
    if dc0 & 0x2:
        # fuse_guard_ok already refuses unknown debug values; keep the
        # explicit check: RWL set at entry means someone left the RIR gate on.
        print(f"  RIR ABORT: DEBUGCTRL {dc0:#010x} already has RWL set - refusing to stack a second RIR gate")
        return None
    out = []
    try:
        # Cancel any stale command, then route reads to the RIR macro.
        bar.wr(fuse_ctrl(base), 0)
        err = _fuse_wait_idle(bar, base)
        if err:
            print(f"  RIR ABORT: {err}")
            return None
        bar.wr(fuse_debug(base), dc0 | 0x2)
        latched = bar.rd(fuse_debug(base))
        if not latched & 0x2:
            print(f"  RIR ABORT: DEBUGCTRL.RWL did not latch (reads {latched:#010x}) - RIR dump unavailable")
            return None
        for row in range(8):
            bar.wr(fuse_addr(base), row)
            if bar.rd(fuse_addr(base)) != row:
                print(f"  RIR ABORT: FUSEADDR {row} did not latch during RIR read")
                return None
            bar.wr(fuse_ctrl(base), FUSE_CMD_READ)
            err = _fuse_wait_idle(bar, base)
            if err:
                print(f"  RIR ABORT: {err}")
                return None
            v = bar.rd(fuse_data(base))
            if v & 0xFFFF0000 == 0xBADF0000:
                print(f"  RIR ABORT: FUSEDATA row {row} reads {v:#010x} (PRI error) during RIR read")
                return None
            out.append((row, v))  # all-ones is a legal spent record
    finally:
        bar.wr(fuse_debug(base), dc0)
        bar.wr(fuse_addr(base), addr0)
    dc1 = bar.rd(fuse_debug(base))
    if dc1 != dc0:
        print(f"  RIR ABORT: DEBUGCTRL did not restore: {dc0:#010x} -> {dc1:#010x} (RWL clear?)")
        return None
    addr1 = bar.rd(fuse_addr(base))
    if addr1 != addr0:
        print(f"  RIR ABORT: FUSEADDR did not restore: {addr0:#010x} -> {addr1:#010x}")
        return None
    print("  RIR OK: 8 rows read, DEBUGCTRL/FUSEADDR restored and verified")
    return out


# --- fuse_decode parity: structural decode of captured rows (ssdiag 0.8.21) ---
# Port of tools/ssdiag/fuse_decode.rs (GPL-2.0-only), same plain-text output
# with the ANSI colour layer removed.  Pure decode of already-captured rows;
# no MMIO, no writes.  Die strings: "ga100" / "ga10x" / "ada" / "turing" /
# "other".
DATA_11BIT_MASK = 0xC007


def _hx32v(v):
    return f"0x{v:08x}"


def _offh(v):
    return f"0x{v:08x}"


def _rowh(r):
    return f"0x{r:03x}"


def _hxv(v, width):
    return f"0x{v:0{width}x}"


def _badf_bucket(v):
    """PRI garbage taxonomy (ssdiag badf_bucket): privilege vs undecoded vs
    physically-absent.  Returning None means the word is a normal value."""
    if (v >> 16) != 0xBADF:
        return None
    if v == 0xBADF5040:
        return "PRIV_VIOLATION"
    if v == 0xBADF1100:
        return "UNDECODED"
    if (v & 0xFF00) == 0x2000:
        return "FLOORSWEPT"
    return "BADF"


def _iff_range(v):
    """IFF_RECORD START[11:0] / LAST[27:16]; badf/all-ones/zero unreadable."""
    if v == 0 or v == 0xFFFF_FFFF or (v & 0xFFFF0000) == 0xBADF0000:
        return None
    start = v & 0xFFF
    last = (v >> 16) & 0xFFF
    return (start, last) if 0x60 <= start <= last < 0x1000 else None


def _family_contrast(die):
    if die not in ("ga100", "ga10x", "ada"):
        return
    print("  family contrast (cross-capture): GA100 FPF 0x060..0x0dd + FF from 0x0de + 16-bit data + 512-row domain + IFF 0x1e7; GA10x FPF 0x060..0x0ee + FF from 0x0ef + 11-bit data + 576-row domain + IFF 0x206/0x21e; GA100 and GA10x are not interchangeable")


def _region_coverage(m, name, a, b):
    if a > b:
        return
    total = b - a + 1
    have = sum(1 for r in range(a, b + 1) if r in m)
    badf = sum(1 for r in range(a, b + 1) if r in m and _badf_bucket(m[r]))
    nz = sum(1 for r in range(a, b + 1) if r in m and m[r] != 0 and not _badf_bucket(m[r]))
    coverage = "complete" if have == total else ("missing" if have == 0 else "partial")
    badf_note = f", {badf} badf" if badf > 0 else ""
    print(f"  region {name:<9} {_rowh(a)}..{_rowh(b)}: {have}/{total} captured ({coverage}), {nz} nonzero{badf_note}")


def _pair_stats(m, end):
    """PRI/RED pairing over the regular/FPF rows only (Kate: 0..221)."""
    max_row = min(end, max(m) if m else 0)
    first_even = next((r for r in range(0, max_row + 1) if r % 2 == 0 and r in m), 0)
    prefix = 0
    r = first_even
    while r in m and (r + 1) in m:
        a, b = m[r], m[r + 1]
        if _badf_bucket(a) or _badf_bucket(b) or a != b:
            break
        prefix += 1
        r += 2
    equal = total = mismatch_count = 0
    mismatches = []
    r = first_even
    while r < max_row:
        if r in m and (r + 1) in m:
            a, b = m[r], m[r + 1]
            if not _badf_bucket(a) and not _badf_bucket(b):
                total += 1
                if a == b:
                    equal += 1
                else:
                    mismatch_count += 1
                    if len(mismatches) < 24:
                        mismatches.append((r, a, b))
        r += 2
    return {
        "start": first_even,
        "prefix": prefix,
        "equal": equal,
        "total": total,
        "mismatch_count": mismatch_count,
        "mismatches": mismatches,
    }


def _pair_report(m, end):
    s = _pair_stats(m, end)
    print(f"  PRI/RED within {_rowh(0)}..{_rowh(end)}: from row {_rowh(s['start'])}, prefix {s['prefix']} equal pairs, {s['equal']}/{s['total']} equal overall, {s['mismatch_count']} mismatched pair(s)")
    for (r, a, b) in s["mismatches"][:8]:
        x = a ^ b
        bits = ",".join(str(bit) for bit in range(32) if x & (1 << bit))
        print(f"    pair {_rowh(r)}/{_rowh(r + 1)}: {_hx32v(a)} vs {_hx32v(b)} xor {_hx32v(x)} bits {bits}")
    if s["mismatch_count"] > 8:
        print(f"    ... {s['mismatch_count'] - 8} more mismatched pair(s)")


def _fpf_report(m, start, end, is_ga100):
    badf = [(r, m[r]) for r in range(start, end + 1) if r in m and _badf_bucket(m[r])]
    rows = [(r, m[r]) for r in range(start, end + 1) if r in m and m[r] != 0 and not _badf_bucket(m[r])]
    if not rows and not badf:
        print(f"  FPF: no nonzero rows in {_rowh(start)}..{_rowh(end)}")
        return
    if badf:
        print(f"  FPF: {len(badf)} badf row(s) in {_rowh(start)}..{_rowh(end)} - excluded from field groups")
        badf.sort(key=lambda x: x[0])
        for (r, v) in badf[:8]:
            print(f"    row {_rowh(r)} = {_hx32v(v)} [{_badf_bucket(v) or 'BADF'}]")
        if len(badf) > 8:
            print(f"    ... {len(badf) - 8} more badf row(s)")
    if not rows:
        return
    rows.sort(key=lambda x: -x[0])  # back-to-front priority
    semantics = ("SBFE=1 permits FPF burns only; not append-overridable"
                 if is_ga100 else
                 "SBFE/override semantics are GA100-derived and unverified on this die")
    print(f"  FPF: {len(rows)} nonzero row(s) in {_rowh(start)}..{_rowh(end)}; priority is back-to-front (highest row first); {semantics}")
    for (r, v) in rows[:16]:
        print(f"    row {_rowh(r)} = {_hx32v(v)}  hi16={_hxv(v >> 16, 4)} lo16={_hxv(v & 0xFFFF, 4)}")
    if len(rows) > 16:
        print(f"    ... {len(rows) - 16} more FPF row(s)")
    # Structural key groups only: a 16-bit half that repeats is a field id
    # candidate; the highest row wins under back-to-front priority.
    for label, half in (("hi16", True), ("lo16", False)):
        groups = {}
        for (r, v) in rows:
            k = (v >> 16) if half else (v & 0xFFFF)
            groups.setdefault(k, []).append(r)
        shown = 0
        for k in sorted(groups):
            rs = groups[k]
            if len(rs) < 2:
                continue
            if shown >= 6:
                print(f"    {label} groups: ...")
                break
            shown += 1
            rs = sorted(rs, reverse=True)
            cells = ",".join(_rowh(r) for r in rs[:8])
            tail = f", {len(rs) - 8} more" if len(rs) > 8 else ""
            print(f"    {label} {_hxv(k, 4)}: rows {cells}{tail} (highest {_rowh(rs[0])} would win)")
    print("    (row->option names need the vendor fuse table; public header has no row map)")


def _ff_scan(m, start, end):
    """Appendable-FF records: chain=[4:0], type=bit5, index=[15:6],
    data=[31:16]; last writer wins per (chain,index)."""
    records = []
    type1 = []
    badf = []
    seen = {}
    overlay = {}
    for r in range(start, end + 1):
        if r not in m:
            continue
        w = m[r]
        if w == 0:
            continue
        if _badf_bucket(w):
            badf.append((r, w))
            continue
        chain = w & 0x1F
        kind = (w >> 5) & 1
        index = (w >> 6) & 0x3FF
        data = w >> 16
        if kind == 1:
            type1.append(r)
        else:
            key = (chain, index)
            seen.setdefault(key, []).append(r)
            overlay[key] = (data, r)  # last writer wins
        records.append({"row": r, "chain": chain, "kind": kind, "index": index, "data": data})
    dups = [(k, rs) for k, rs in seen.items() if len(rs) > 1]
    return {"records": records, "type1": type1, "badf": badf, "dups": dups, "overlay": overlay}


def _print_ff_badf(s, mx):
    if not s["badf"]:
        return
    print(f"    {len(s['badf'])} badf row(s) excluded from FF decode:")
    for (r, v) in s["badf"][:mx]:
        print(f"      row {_rowh(r)} = {_hx32v(v)} [{_badf_bucket(v) or 'BADF'}]")
    if len(s["badf"]) > mx:
        print(f"      ... {len(s['badf']) - mx} more badf row(s)")


def _ff_data_signature(s, mask):
    """(type=0 record count, (row,data) reserved-bit violations)."""
    total = 0
    viol = []
    for rec in s["records"]:
        if rec["kind"] != 0:
            continue
        total += 1
        if rec["data"] & mask != 0:
            viol.append((rec["row"], rec["data"]))
    return total, viol


def _ff_report(m, s, start, end, window, die, complete, run, others, devid):
    if not s["records"] and not s["badf"]:
        print(f"  FF: no nonzero rows in {_rowh(start)}..{_rowh(end)}")
        return
    type1 = "0" if not s["type1"] else str(len(s["type1"]))
    dups = "0" if not s["dups"] else str(len(s["dups"]))
    print(f"  FF: {len(s['records'])} record(s), {type1} type=1 (IFF) record(s), {dups} duplicate (chain,index) key(s)")
    if (start, end) != window or others:
        print(f"    region: {_rowh(start)}..{_rowh(end)} auto-selected as the 11-bit-valid run (window {_rowh(window[0])}..{_rowh(window[1])}; {end - start + 1} row(s))")
        for (a, b, score) in others[:6]:
            print(f"      other run {_rowh(a)}..{_rowh(b)}: {b - a + 1} row(s), {score} 11-bit-valid record(s) - not decoded as FF")
        if len(others) > 6:
            print(f"      ... {len(others) - 6} more nonzero run(s)")
    if run is not None:
        used = run - start + 1
        if run < window[1] and m.get(run + 1) == 0:
            zero_note = f"first all-zero row {_rowh(run + 1)}"
        elif run < window[1]:
            zero_note = f"row {_rowh(run + 1)} is uncaptured/absent"
        else:
            zero_note = "run reaches the FF window end"
        print(f"    used run {_rowh(start)}..{_rowh(run)}: {used} contiguous nonzero row(s), {zero_note}; window extends to {_rowh(window[1])}")
    else:
        print(f"    note: first row {_rowh(start)} is zero or uncaptured - no FF run on this capture")
    _print_ff_badf(s, 8)
    if die == "ga100":
        _ff_body_ga100(s, start, end, complete)
    elif die in ("ga10x", "ada"):
        _ff_body_11bit(s, die, devid)
    else:
        print("    note: appendable-FF grammar not applied on this die (Turing's IFF starts at row 0xb1 in our captures; unknown dies have no basis)")
        _print_records(s, 6)


def _ff_body_ga100(s, start, end, complete):
    """GA100: full 16-bit data, Kate chain-bit map, rows 0xde..0x1e6 budget."""
    budget = 0x1E6 - 0xDE + 1
    if start == 0xDE and end == 0x1E6:
        if not complete:
            print(f"    capture is partial in this window; not counted: free count needs a complete {_rowh(start)}..{_rowh(end)} read")
        else:
            used = len(s["records"])
            highest = s["records"][-1]["row"] if s["records"] else start
            free = max(0, budget - used)
            print(f"    budget: {used}/{budget} rows used, {free} free ({_rowh(start)}..{_rowh(end)}; appendable, last writer wins); highest record row {_rowh(highest)}, {max(0, end - highest)} row(s) above it")
    else:
        print(f"    window {_rowh(start)}..{_rowh(end)} is {end - start + 1} row(s) of the 265-row FF budget ({_rowh(0xDE)}..{_rowh(0x1E6)}); free count needs a full window")
    total, viol = _ff_data_signature(s, DATA_11BIT_MASK)
    note = "unexpected on GA100" if not viol else "expected: GA100 does not use the 11-bit packing"
    print(f"    data field: full 16-bit (GA100/Turing grammar); {len(viol)}/{total} type=0 record(s) would violate the GA10x 11-bit signature - {note}")
    _print_type1(s)
    _print_overrides(s, 8)
    _print_records(s, 12)
    _kate_fields(s["overlay"])
    anchors = []
    for key, name in (((1, 8), "GPC"), ((1, 19), "FBP"), ((2, 37), "DEVIDA"), ((2, 38), "DEVIDB")):
        hit = s["overlay"].get(key)
        if hit is not None:
            anchors.append(f"{name} chain{_hxv(key[0], 1)}/idx{_hxv(key[1], 3)}@row{_rowh(hit[1])}")
    if anchors:
        print(f"    anchor records: {', '.join(anchors)}")


def _alt_split(w):
    """Alternate 32-bit split (chain 7-bit incl. w[31:30], block 13-bit,
    data 11-bit) used only as a cross-check on reserved-bit violations."""
    chain = (((w >> 30) & 0x3) << 5) | (w & 0x1F)
    block = (w >> 6) & 0x1FFF
    data = (w >> 19) & 0x7FF
    return chain, block, data


def _ff_budget_for(m, pool_start, pool_end, iff_start, die, records):
    if pool_start > pool_end:
        return None
    used_rows = sum(1 for r in range(pool_start, pool_end + 1)
                    if r in m and m[r] != 0)
    free_start = pool_end + 1
    free_end = max(0, iff_start - 1)
    pool_rows = pool_end - pool_start + 1
    if free_start > free_end:
        return {
            "pool_start": pool_start, "pool_end": pool_end,
            "pool_rows": pool_rows, "used_rows": used_rows,
            "records": records, "free_start": free_start,
            "free_end": free_end, "free_rows": 0, "occupied_free": 0,
            "reserve": None,
        }
    free_rows = free_end - free_start + 1
    occupied_free = sum(1 for r in range(free_start, free_end + 1)
                        if r in m and m[r] != 0)
    reserve = None
    if die == "ga10x" and iff_start == 0x206 and free_rows >= 5:
        reserve = (free_end - 4, free_end)
    return {
        "pool_start": pool_start, "pool_end": pool_end,
        "pool_rows": pool_rows, "used_rows": used_rows,
        "records": records, "free_start": free_start,
        "free_end": free_end, "free_rows": free_rows,
        "occupied_free": occupied_free, "reserve": reserve,
    }


def _ff_budget_line(m, pool_start, pool_end, iff, die, records):
    b = _ff_budget_for(m, pool_start, pool_end, iff[0], die, records)
    if b is None:
        return None
    if b["free_rows"] == 0:
        free = (f"no append space before IFF {_rowh(iff[0])} "
                "(pool reaches the boundary)")
    else:
        free = (f"free {b['free_rows']} row(s) "
                f"{_rowh(b['free_start'])}..{_rowh(b['free_end'])} "
                f"({b['occupied_free']} occupied)")
        if b["reserve"] is not None:
            a, z = b["reserve"]
            free += (f"; last 5 rows {_rowh(a)}..{_rowh(z)} are the "
                     "pre-IFF encoder reserve (keep free)")
    print(f"  FF budget: {b['records']} record(s) use {b['used_rows']}/"
          f"{b['pool_rows']} pool row(s) {_rowh(b['pool_start'])}.."
          f"{_rowh(b['pool_end'])}; {free}")
    if b["occupied_free"] > 0:
        print("    note: rows in the append span are nonzero - the selected "
              "pool may not be the only FF run (budget is observational)")
    return b


def _ff_body_11bit(s, die, devid):
    """GA10x/Ada: 11-bit signature, no Kate map, index*11 bitmap hypothesis."""
    total, viol = _ff_data_signature(s, DATA_11BIT_MASK)
    claim = ("11-bit data signature" if die == "ga10x" else
             "11-bit data signature (Ada: outside the 30-series claim, fit is an observation)")
    if not viol:
        print(f"    {claim} ((data & 0xc007) == 0): {total}/{total} type=0 record(s) pass - data[15:14] and data[2:0] are reserved zero")
    else:
        rows = " ".join(f"{_rowh(r)}={_hxv(d, 4)}" for (r, d) in viol)
        print(f"    {claim} ((data & 0xc007) == 0): {len(viol)}/{total} violation(s): {rows}")
        print("      note: a violation is not a valid 11-bit record and is excluded from the bitmap; near the window head it usually means this card's FPF tail extends into the window (A6000 quad-1: FPF-like rows through 0xf5)")
        alt = []
        for (r, _d) in viol[:3]:
            rec = next((x for x in s["records"] if x["row"] == r), None)
            if rec is None:
                continue
            w = ((rec["data"] << 16) | (rec["index"] << 6)
                 | (rec["kind"] << 5) | rec["chain"])
            chain, block, data = _alt_split(w)
            alt.append(f"{_rowh(r)}: chain{_hxv(chain, 2)} "
                       f"block{_hxv(block, 4)} data{_hxv(data, 3)}")
        if alt:
            print("      alt 13-bit-block split (cross-check only, not applied "
                  "to the map): " + "; ".join(alt))
    _print_chains(s)
    _print_type1(s)
    _print_overrides(s, 8)
    _print_records(s, 8)
    bm, skipped = _ff_bitmap(s["overlay"], DATA_11BIT_MASK)
    if bm:
        print("  FF bitmap (hypothesis: zero-filled index gaps): chunk=data[13:3] placed at bit index*11; the device-id self-check below is the per-card control (the id must appear contiguously), while the full field map still needs a same-die differential")
        for chain in sorted(bm):
            _print_bitmap(chain, bm[chain])
        if skipped > 0:
            print(f"    note: {skipped} overlay key(s) skipped (reserved-bit violations cannot enter a 11-bit bitmap)")
        if devid is not None:
            _print_devid_check(bm, devid)
    if die == "ga10x":
        print("    note: the Kate GA100 chain-bit map is not applied here: bit positions are die-specific and GA100/GA10x must not be mixed")
    elif die == "ada":
        print("    note: Ada's FPF extends past the GA10x 0x0ee boundary; the FF pool is the auto-selected run and the 11-bit packing bitmap is an observation, not a portable map")


def _print_chains(s):
    counts = {}
    for rec in s["records"]:
        if rec["kind"] == 0:
            counts[rec["chain"]] = counts.get(rec["chain"], 0) + 1
    text = ", ".join(f"chain{c}={counts[c]}" for c in sorted(counts))
    print(f"    chains (type=0 record counts): {text}")


def _print_type1(s):
    if s["type1"]:
        print(f"    type=1 records at {','.join(_rowh(r) for r in s['type1'])}: routed to IFF semantics, excluded from the FF overlay")


def _print_overrides(s, mx):
    if not s["dups"]:
        return
    print("    last-writer-wins overrides:")
    for (key, rows) in s["dups"][:mx]:
        data, row = s["overlay"][key]
        print(f"      chain{_hxv(key[0], 1)}/idx{_hxv(key[1], 3)}: rows {','.join(_rowh(r) for r in rows)} -> effective data {_hxv(data, 4)} (row {_rowh(row)})")
    if len(s["dups"]) > mx:
        print(f"      ... {len(s['dups']) - mx} more overridden key(s)")


def _print_records(s, mx):
    for rec in s["records"][:mx]:
        print(f"    row {_rowh(rec['row'])}: chain {_hxv(rec['chain'], 1)} type {_hxv(rec['kind'], 1)} index {_hxv(rec['index'], 3)} data {_hxv(rec['data'], 4)}")
    if len(s["records"]) > mx:
        print(f"    ... {len(s['records']) - mx} more record(s)")


def _ff_runs(m, lo, hi):
    out = []
    cur = None
    for r in range(lo, hi + 1):
        if r in m and m[r] != 0:
            cur = ((cur[0] if cur else r), r)
        elif cur is not None:
            out.append(cur)
            cur = None
    if cur is not None:
        out.append(cur)
    return out


def _ff_run_score(m, lo, hi):
    return sum(1 for r in range(lo, hi + 1)
               if r in m and m[r] != 0 and (m[r] >> 5) & 1 == 0 and (m[r] >> 16) & DATA_11BIT_MASK == 0)


def _ff_used_run(m, start, end):
    last = None
    for r in range(start, end + 1):
        if r in m and m[r] != 0:
            last = r
        else:
            break
    return last


class _FfBitmap:
    """One chain's assembled appendable-FF bitmap."""

    __slots__ = ("bits", "chunks", "max_index", "gaps", "entries")

    def __init__(self, bits, chunks, max_index, gaps, entries):
        self.bits = bits
        self.chunks = chunks
        self.max_index = max_index
        self.gaps = gaps
        self.entries = entries

    def words(self):
        v = [0] * ((len(self.bits) + 31) // 32)
        for i, b in enumerate(self.bits):
            if b:
                v[i // 32] |= 1 << (i % 32)
        return v

    def find16(self, value):
        """Every offset where `value` appears as 16 consecutive LSB-first
        bits (the device-id positive control)."""
        target = value & 0xFFFF
        out = []
        acc = 0
        for i, b in enumerate(self.bits):
            acc = (acc >> 1) | ((1 if b else 0) << 15)
            if i >= 15 and acc == target:
                out.append(i - 15)
        return out


def _ff_bitmap(overlay, require):
    """chunk=data[13:3] placed at bit index*11, zero-filled gaps; reserved-bit
    violating records are skipped when `require` is set."""
    chunk_w = 11
    per_chain = {}
    skipped = 0
    for (chain, index), (data, _row) in overlay.items():
        if require is not None and data & require != 0:
            skipped += 1
            continue
        per_chain.setdefault(chain, []).append((index, (data >> 3) & 0x7FF))
    out = {}
    for chain, chunks in per_chain.items():
        chunks.sort(key=lambda x: x[0])
        max_index = chunks[-1][0] if chunks else 0
        bits = [0] * ((max_index + 1) * chunk_w)
        gaps = 0
        cursor = 0
        entries = []
        for (index, chunk) in chunks:
            if index > cursor:
                gaps += index - cursor
            cursor = index + 1
            entries.append((index, chunk))
            for b in range(chunk_w):
                if chunk & (1 << b):
                    pos = index * chunk_w + b
                    if pos < len(bits):
                        bits[pos] = 1
        out[chain] = _FfBitmap(bits, len(chunks), max_index, gaps, entries)
    return out, skipped


def _print_devid_check(bm, devid):
    hits = []
    bits = 0
    for chain in sorted(bm):
        m = bm[chain]
        bits += len(m.bits)
        for off in m.find16(devid):
            hits.append((chain, off))
    chance = max(0, bits - 15) / 65536.0
    detail = ", ".join(f"chain{c} bit {o}" for (c, o) in hits)
    if not hits:
        print(f"    device-id self-check: {_hxv(devid, 4)} not found in {bits} assembled bit(s) (chance baseline ~{chance:.3f}); absence is weak - it does not disprove the packing, the id may live outside this pool or die map")
    else:
        tail = ("multiple hits need a same-die card set to separate a real field from coincidence"
                if len(hits) > 1 else "same-die cards should land on the same offset")
        print(f"    device-id self-check: {_hxv(devid, 4)} at {detail} in {bits} assembled bit(s) (chance baseline ~{chance:.3f}); {tail}")


def _print_bitmap(chain, m):
    print(f"    chain {_hxv(chain, 1)}: {m.chunks} chunk(s), index 0..{_hxv(m.max_index, 3)}, {m.gaps} gap(s), {len(m.bits)} bits")
    word_count = (len(m.bits) + 31) // 32
    sparse = m.chunks <= 16 or word_count > 8 * m.chunks
    if sparse:
        text = " ".join(f"idx{_hxv(i, 3)}={_hxv(c << 3, 4)}" for (i, c) in m.entries[:16])
        print(f"      sparse chunk list (value = chunk<<3): {text}")
        if len(m.entries) > 16:
            print(f"        ... {len(m.entries) - 16} more chunk(s)")
        return
    words = m.words()
    last = max((i for i, w in enumerate(words) if w != 0), default=0)
    i = 0
    while i <= last:
        if words[i] == 0:
            s = i
            while i <= last and words[i] == 0:
                i += 1
            if i - s >= 2:
                print(f"      +{s:04x}..+{i - 1:04x}: all zero ({i - s} word(s))")
            else:
                print(f"      +{s:04x}: 00000000")
        else:
            s = i
            while i <= last and words[i] != 0:
                i += 1
            for k in range(0, i - s, 8):
                group = words[s + k : min(s + k + 8, i)]
                text = " ".join(f"{w:08x}" for w in group)
                print(f"      +{s + k:04x}: {text}")


def _chain_field(overlay, chain, lo, length):
    """Extract `length` bits from chain bit `lo` (LSB-first) out of the
    last-writer overlay; an unwritten 16-bit block reads as zero.  Returns
    (value, distinct-missing-block count) so callers can mark `*`."""
    v = 0
    missing = set()
    for i in range(length):
        bit = lo + i
        off, sh = divmod(bit, 16)
        hit = overlay.get((chain, off))
        if hit is not None:
            v |= ((hit[0] >> sh) & 1) << i
        else:
            missing.add(off)
    return v, len(missing)


def _field_text(overlay, chain, lo, length, width):
    v, miss = _chain_field(overlay, chain, lo, length)
    return _hxv(v, width) + ("*" if miss > 0 else "")


def _kate_fields(overlay):
    """Kate/Ga100VFI public chain-bit map (A100 glitching write-up positions,
    not a vendor-header row table). `*` = block never written by an FF record,
    read as zero."""
    if not overlay:
        return
    print("  Kate FF chain-bit fields (last-writer overlay; * = block not written, read as 0):")
    for (name, lo, length, width) in (
        ("OPT_FBIO_DISABLE", 83, 24, 6),
        ("OPT_FBPA_DISABLE", 107, 24, 6),
        ("OPT_GPC_DISABLE", 131, 8, 2),
        ("OPT_PES_DISABLE", 251, 24, 6),
        ("OPT_FBP_DISABLE", 307, 12, 3),
        ("OPT_ROP_L2_DISABLE", 319, 24, 6),
        ("OPT_NVLINK_DISABLE", 368, 3, 1),
        ("OPT_SYS_PIPE_DISABLE", 372, 8, 2),
    ):
        hi = lo + length - 1
        print(f"    chain1 {name:<20} [{hi}:{lo}] = {_field_text(overlay, 1, lo, length, width)}")
    tpc = [_field_text(overlay, 1, 187 + 8 * i, 8, 2) for i in range(8)]
    print(f"    chain1 {'OPT_TPC_GPCn_DISABLE':<20} [187+8n..194+8n] = {' '.join(tpc)} (n=0..7)")
    for (name, lo) in (("OPT_PCIE_DEVIDA", 593), ("OPT_PCIE_DEVIDB", 609)):
        hi = lo + 15
        print(f"    chain2 {name:<20} [{hi}:{lo}] = {_field_text(overlay, 2, lo, 16, 4)}")
    bit_at = lambda off, sh: ((overlay[(2, off)][0] >> sh) & 1) if (2, off) in overlay else None
    bits = [
        ("MAGIC_D[25] (block47 bit3)", bit_at(47, 3)),
        ("BOOT_GEN23_DISABLE (block49 bit6)", bit_at(49, 6)),
        ("BOOT_GEN3_DISABLE (block49 bit7)", bit_at(49, 7)),
    ]
    present = [f"{name}={_hxv(b, 1)}" for (name, b) in bits if b is not None]
    if present:
        print(f"    chain2 PCIe: {'; '.join(present)}")
    if (2, 39) in overlay:
        d = overlay[(2, 39)][0]
        print(f"    chain2 OPT_DISABLE_GEN3_SPEED: block39={_hxv(d, 4)} bit1={_hxv((d >> 1) & 1, 1)} bit9={_hxv((d >> 9) & 1, 1)} (source unresolved: bit 1 or 9)")


def _hard_anchors(m):
    if 0 in m and 1 in m:
        r0, r1 = m[0], m[1]
        if _badf_bucket(r0) or _badf_bucket(r1):
            print(f"  control row0/row1: {_hx32v(r0)} / {_hx32v(r1)} [badf] - bit decode skipped")
        else:
            copies = "PRI/RED copies equal" if r0 == r1 else "PRI/RED differ - inspect"
            print(f"  control row0/row1: {_hx32v(r0)}/{_hx32v(r1)} ({copies})")
            print(f"    fuse0: row0={r0 & 1} (OPT_ENABLE_FUSE_PROGRAM primary), row1={r1 & 1} (redundant); fuse1: row0={(r0 >> 1) & 1}, row1={(r1 >> 1) & 1} (DISABLE_FUSE_PROGRAM candidate, not proven from public headers)")
            print("    note: caution: VFI Goldilocks leaves these raw rows unchanged and zeroes the 17 derived security aliases; raw rows alone cannot prove the glitch state")
    if 18 in m and 19 in m:
        a, b = m[18], m[19]
        if _badf_bucket(a) or _badf_bucket(b):
            print(f"  row18/row19: {_hx32v(a)} / {_hx32v(b)} [badf] - RIR comparison skipped")
        elif a != b:
            print(f"  row18/row19 differ: {_hx32v(a)} vs {_hx32v(b)} xor {_hx32v(a ^ b)} (RIR substitution candidate)")


def _family_diff_note(m, die):
    def cell(r):
        if r not in m:
            return "uncaptured"
        v = m[r]
        return "badf" if _badf_bucket(v) else _hx32v(v)

    detail = ("nonzero on Turing captures (device-unique), zero on every GA100/GA10x/Ada capture - 20-series PKC candidate per peer claim, name unverified"
              if die == "turing" else
              "zero here, matching every GA100/GA10x/Ada capture; these rows are nonzero only on Turing (20-series) captures")
    print(f"  family differential (PKC candidate): row 0x05a/0x05b here = {cell(0x5A)} / {cell(0x5B)}; {detail}")
    print("  KFuse: outside this capture: separate fuse block behind its own PLM, not covered by this main-array row readout (peer claim, not independently read here)")


def _bit_list(v):
    return ",".join(str(bit) for bit in range(32) if v & (1 << bit))


def _fbp_compare(m, overlay):
    """Kate's double-mask lesson: OPT_FBP_DISABLE is the floorsweep mask (FF,
    append-overridable); OPT_FBP_DEFECTIVE is the hard-fuse defect mask
    (rows 26/27).  Disable-only bits are the 64 GB append target."""
    def26 = def27 = None
    for r in (26, 27):
        v = m.get(r)
        if v is None:
            continue
        b = _badf_bucket(v)
        if b:
            print(f"  hard row {r}: {_hx32v(v)} [{b}] - defective mask skipped")
            continue
        f = (v >> 16) & 0xFFF
        print(f"  hard row {r}: {_hx32v(v)} -> OPT_FBP_DEFECTIVE[11:0] = {_hxv(f, 3)}")
        if r == 26:
            def26 = f
        else:
            def27 = f
    if def26 is not None and def27 is not None:
        if def26 == def27:
            defective = def26
        else:
            print(f"    hard rows 26/27 disagree on OPT_FBP_DEFECTIVE: {_hxv(def26, 3)} vs {_hxv(def27, 3)} (PRI/RED mismatch - comparison skipped)")
            defective = None
    else:
        defective = def26 if def26 is not None else def27
    disable = None
    if overlay is not None and (1, 19) in overlay:
        disable = (overlay[(1, 19)][0] >> 3) & 0xFFF
    if disable is not None and defective is not None:
        only_dis = disable & ~defective & 0xFFF
        only_def = defective & ~disable & 0xFFF
        print(f"  FBP masks: OPT_FBP_DISABLE={_hxv(disable, 3)} (FF) vs OPT_FBP_DEFECTIVE={_hxv(defective, 3)} (hard): disable-only={_bit_list(only_dis) if only_dis else '0'} defective-only={_bit_list(only_def) if only_def else '0'}")
        if only_def:
            print(f"    WARNING: defective-only FBP bit(s) {_bit_list(only_def)} are not disabled - mask/row decode inconsistent")
        if only_dis:
            print(f"    disable-only FBP bit(s) {_bit_list(only_dis)} = floorsweep candidates, not physical defects (Kate 8GB: {_hxv(0x852, 3)} vs {_hxv(0x840, 3)}, clearing {_hxv(0x012, 3)} leaves 10/12 FBPs)")
        else:
            print("    masks identical - no disable-only FBP")
    elif disable is not None:
        print(f"  FBP masks: OPT_FBP_DISABLE={_hxv(disable, 3)} (FF); OPT_FBP_DEFECTIVE not captured")
    elif defective is not None:
        why = "no chain1/off19 FF record" if overlay is not None else "no FF overlay"
        print(f"  FBP masks: OPT_FBP_DEFECTIVE={_hxv(defective, 3)} (hard); OPT_FBP_DISABLE not decoded ({why})")


def _rir_report(m, rir):
    """16 x 16-bit slot decode of the 8-row macro (ssdiag 0.8.21 parity).

    Slot n (1-based) is the low/high half of row (n-1)//2; rec bit0 = enable,
    bit1 = data, bits[15:2] = absolute fuse bit address.  An enabled slot is
    checked against the captured row map (target row, bit abs%32) - a
    mismatch names either a live repair substitution or a bad read, never a
    silent pass."""
    by_row = dict(rir)
    print(f"  RIR: {len(by_row)} row(s) captured; 16 x 16-bit slots (1-based, matching ga100-fuse-re)")
    for r in sorted(by_row):
        w = by_row[r]
        b = _badf_bucket(w)
        if b:
            print(f"    row {_rowh(r)} = {_hx32v(w)} [{b}] - slots skipped")
    active = 0
    for slot in range(16):
        r = slot // 2
        n = slot + 1
        if r not in by_row:
            continue
        w = by_row[r]
        if _badf_bucket(w):
            continue
        rec = (w & 0xFFFF) if slot % 2 == 0 else (w >> 16)
        if rec == 0 or rec == 0xFFFF:
            print(f"    slot {n:2} row {_rowh(r)} {_hxv(rec, 4)}: {'empty' if rec == 0 else 'spent/empty'}")
            continue
        en = rec & 1
        data = (rec >> 1) & 1
        abs_bit = (rec >> 2) & 0x3FFF
        tr, tb = abs_bit // 32, abs_bit % 32
        if en == 0:
            print(f"    slot {n:2} row {_rowh(r)} {_hxv(rec, 4)}: disabled (en=0, abs bit {abs_bit})")
            continue
        active += 1
        if tr not in m:
            note = "target row not captured"
        elif (m[tr] >> tb) & 1 == data:
            note = "target bit matches"
        else:
            note = "TARGET BIT MISMATCH"
        print(f"    slot {n:2} row {_rowh(r)} {_hxv(rec, 4)}: en=1 data={data} abs={abs_bit} -> row {_rowh(tr)} bit {tb} ({note})")
    print(f"    active slots: {active}/16")


def _iff_tag_text(addr):
    tag = {0x0000E224: "PLM/PRI candidate", 0x00021068: "PLM/PRI candidate",
           0x00118FEC: "PLM/PRI candidate", 0x00118FFC: "PLM/PRI candidate",
           0x0011839C: "GC6_AON", 0x001183A0: "GC6_AON",
           0x0008C2C0: "CYA_0_DISG2"}.get(addr)
    return f" ({tag})" if tag else ""


def _iff_report(m, start, last):
    words = [m.get(r, 0) for r in range(start, last + 1)]
    i = 0
    n_w = n_r = padding = badf = missing = 0
    head_hole = False
    unknown = 0
    ops = []

    def operand(row, w):
        nonlocal missing, badf
        if row not in m:
            missing += 1
            return "<uncaptured>"
        if _badf_bucket(w):
            badf += 1
            return "<badf>"
        return _hx32v(w)

    while i < len(words):
        if (start + i) not in m:
            missing += 1
            head_hole = True
            i += 1
            continue
        w = words[i]
        if w == 0 or w == 0xFFFF_FFFF:
            padding += 1
            i += 1
            continue
        if _badf_bucket(w):
            badf += 1
            head_hole = True
            i += 1
            continue
        op = w & 0x3F
        if op == 0x3D and i + 1 < len(words):
            addr = (w & 0xFFFFFFC0) >> 4
            n_w += 1
            v = operand(start + i + 1, words[i + 1])
            if len(ops) < 16:
                ops.append(f"WRITE {_offh(addr)} <- {v}{_iff_tag_text(addr)}")
            i += 2
        elif op == 0x3C and i + 2 < len(words):
            addr = (w & 0xFFFFFFC0) >> 4
            n_r += 1
            a = operand(start + i + 1, words[i + 1])
            b = operand(start + i + 2, words[i + 2])
            if len(ops) < 16:
                ops.append(f"RMW   {_offh(addr)} & {a} | {b}{_iff_tag_text(addr)}")
            i += 3
        else:
            unknown += 1
            i += 1
    badf_s = f" + {badf} badf" if badf > 0 else ""
    missing_s = f" + {missing} uncaptured" if missing > 0 else ""
    print(f"  IFF: {n_w} WRITE_IMM + {n_r} RMW + {padding} padding + {unknown} unknown word(s){badf_s}{missing_s} over rows {_rowh(start)}..{_rowh(last)}")
    if head_hole:
        print("    note: an unreadable/uncaptured op head may break alignment; later ops are positional only")
    for op in ops:
        print(f"    {op}")
    if n_w + n_r > len(ops):
        print(f"    ... {n_w + n_r - len(ops)} more op(s)")


def fuse_report(m, iff_word, die, rir=None, devid=None):
    """Structural decode of one captured row set (ssdiag 0.8.21 report()).
    `m` is {absolute row: value}; pure output, no MMIO."""
    if not m:
        print("--- FUSE DECODE: no rows captured (range empty or capture aborted) ---")
        return
    max_row = max(m)
    iff_read = _iff_range(iff_word)
    iff = iff_read
    if iff is None and die == "turing" and max_row >= 0xB1:
        iff = (0xB1, min(0xFF, max_row))
    iff_start = iff[0] if iff else 0
    is_ga100 = die == "ga100"

    print("--- FUSE DECODE (structural; unknown semantics stay unknown) ---")
    if iff_read is not None:
        print(f"  IFF_RECORD {iff_word:#010x}: rows {_rowh(iff_read[0])}..{_rowh(iff_read[1])} (readable)")
    elif iff is not None:
        print(f"  IFF_RECORD {iff_word:#010x}: unreadable; using the TU106/TU117 capture hint rows {_rowh(iff[0])}..{_rowh(iff[1])} (boundary unverified on this die)")
    else:
        print(f"  IFF_RECORD {iff_word:#010x}: unreadable/absent - region boundary unknown")

    pre_iff_end = iff_start - 1 if iff_start > 0x60 else 0xDD
    if die == "ga100":
        fpf_start, fpf_end = 0x60, 0xDD
    elif die in ("ga10x", "ada"):
        fpf_start, fpf_end = 0x60, 0xEE
    elif die == "turing":
        fpf_start, fpf_end = 0x60, max(0x60, min(pre_iff_end, 0xDD))
    else:
        fpf_start, fpf_end = 0x60, max(0x60, min(pre_iff_end, 0xEE))

    if is_ga100:
        if iff is not None:
            ff_start, ff_end = 0xDE, max(0xDE, iff[0] - 1)
        else:
            ff_start, ff_end = 1, 0
    else:
        s = fpf_end + 1
        if iff is not None and iff[0] > s:
            ff_start, ff_end = s, iff[0] - 1
        elif iff is not None:
            ff_start, ff_end = 1, 0
        elif die == "turing":
            ff_start, ff_end = 1, 0
        else:
            ff_start, ff_end = s, max_row

    die_label = {
        "ga100": "GA100",
        "ga10x": "GA10x",
        "ada": "Ada",
        "turing": "Turing (no GA100 FF window)",
        "other": "other/unknown (GA100 FF grammar disabled)",
    }[die]
    ff_label = "FF" if die in ("ga100", "ga10x", "ada") else ("post-FPF" if die == "turing" else "post-FPF (grammar disabled)")
    ff_note = f"{ff_label} {_rowh(ff_start)}..{_rowh(ff_end)}" if ff_start <= ff_end else "no post-FPF window"
    print(f"  die gate: {die_label} (FPF {_rowh(fpf_start)}..{_rowh(fpf_end)}; {ff_note})")
    _family_contrast(die)

    _region_coverage(m, "regular", 0x00, 0x5F)
    _region_coverage(m, "FPF", fpf_start, fpf_end)
    if ff_start <= ff_end:
        _region_coverage(m, ff_label, ff_start, ff_end)
    if iff is not None:
        _region_coverage(m, "IFF", iff[0], iff[1])

    _pair_report(m, fpf_end)
    if die == "turing":
        print(f"  FPF note: unverified: Turing's exact FPF end is not established; {_rowh(fpf_start)}..{_rowh(fpf_end)} is shown as the pre-IFF region")
    elif die != "ga100":
        print(f"  FPF note: hypothesis: the GA10x/Ada {_rowh(fpf_start)}..{_rowh(fpf_end)} split is the peer/Kate-consistent hypothesis, not a public-header fact")
    _fpf_report(m, fpf_start, fpf_end, is_ga100)

    if die in ("ga10x", "ada"):
        runs = _ff_runs(m, ff_start, ff_end)
        best = None
        for rr in runs:
            score = _ff_run_score(m, rr[0], rr[1])
            if score > 0 and (best is None or score > best[1]):
                best = (rr, score)
        if best is not None:
            scan_range = best[0]
            others = [(a, b, _ff_run_score(m, a, b)) for (a, b) in runs if (a, b) != scan_range]
        else:
            scan_range = (1, 0)
            others = [(a, b, _ff_run_score(m, a, b)) for (a, b) in runs]
    else:
        scan_range = (ff_start, ff_end)
        others = []

    ff = _ff_scan(m, scan_range[0], scan_range[1]) if scan_range[0] <= scan_range[1] else None
    if ff is not None:
        ff_complete = all(r in m for r in range(scan_range[0], scan_range[1] + 1))
        ff_run = _ff_used_run(m, scan_range[0], scan_range[1])
        _ff_report(m, ff, scan_range[0], scan_range[1], (ff_start, ff_end), die,
                   ff_complete, ff_run, others, devid)
        if die in ("ga10x", "ada") and iff is not None:
            _ff_budget_line(m, scan_range[0], scan_range[1], iff, die,
                            len(ff["overlay"]))
    elif die in ("ga10x", "ada"):
        print(f"  FF: note: no nonzero run with a valid 11-bit signature in {_rowh(ff_start)}..{_rowh(ff_end)} (FF absent or capture incomplete)")
    elif is_ga100:
        if iff_read is None:
            print("  FF: IFF_RECORD unreadable - FF end unknown, decode skipped (no guessed boundary)")
        else:
            print(f"  FF: IFF_RECORD readable but starts at {_rowh(iff_read[0])} (first FF row is {_rowh(0xDE)}); no FF window")
    else:
        print("  FF: no post-FPF window on this die/layout (IFF begins at or before the FPF end)")

    _hard_anchors(m)
    _family_diff_note(m, die)
    if is_ga100:
        _fbp_compare(m, ff["overlay"] if ff is not None else None)
    if rir is not None:
        _rir_report(m, rir)
    else:
        print("  RIR: not read (default-on since 0.8.21; --no-rir opts out, and an aborted row dump skips it)")
    if iff is not None:
        _iff_report(m, iff[0], iff[1])


def _reg_readable(v):
    """A badf/all-ones word is never a readable register value."""
    return not ((v & 0xFFFF0000) == 0xBADF0000 or v == 0xFFFF_FFFF)


def fuse_row_dump(bar, rng, base=FUSE_BASE_GA100_LAYOUT, tail_end=None):
    """Physical fuse-row capture, ported from ga100-ff-tools read_rows.

    Writes are ONLY row numbers to FUSEADDR (latch-verified) and CMD_READ
    to FUSECTRL - no programming command on this path; the original
    FUSEADDR is restored+verified on every exit path. Returns complete.
    tail_end appends a read-only GA10x array-tail observation when the
    default whole-domain capture was requested (ssdiag 0.8.23).
    """
    print("--- FUSE ROW DUMP (WRITE MODE) - writes: FUSEADDR row numbers + FUSECTRL CMD_READ only; no programming command; address restored after ---")
    print("  protocol: ga100-ff-tools read_rows (two passes, latch checks); a bound kernel driver is a concurrency risk - pass mismatches mark rows unreliable")
    fail = None
    crc_word = bar.rd(fuse_crc(base))
    crc_readable = not (crc_word & 0xFFFF0000 == 0xBADF0000 or crc_word == 0xFFFF_FFFF)
    err = _fuse_guard_ok(bar, base, crc_readable)
    if err:
        print(f"  FUSEROWS ABORT: {err} - no writes performed")
        return False, False, 0, []
    if not crc_readable:
        print(f"  FUSEROWS DEGRADED: CRC_STATUS {crc_word:#010x} unreadable at this base (Turing: undecoded/PLM-blocked at PL0) - proceeding WITHOUT the CRC guard; latch verification, two passes and address restore remain active")
    saved = bar.rd(fuse_addr(base))
    if saved & 0xFFFF0000 == 0xBADF0000 or saved == 0xFFFF_FFFF:
        print(f"  FUSEROWS ABORT: FUSEADDR {saved:#010x} unreadable - no writes performed")
        return False, False, 0, []
    # IFF first (issue #237 round 9, ported from ssdiag 0.8.15): the per-die
    # decoded bound is the sane pre-check for the resting FUSEADDR - a
    # hardcoded GA100 512-row cap aborted Ada's 832-row domain (A6000 GA102:
    # 576 rows) at the exact capture it exists to enable. FUSE_MAX_ROWS now
    # guards only dies with NO readable IFF.
    iff = bar.rd(fuse_iff(base))
    iff_readable = not (iff & 0xFFFF0000 == 0xBADF0000 or iff == 0xFFFF_FFFF)
    if iff_readable:
        _, last = iff_decode(iff)
        if saved > last:
            print(f"  FUSEROWS ABORT: FUSEADDR {saved} outside the IFF domain 0..{last} - no writes performed")
            return False, False, 0, []
        if rng == "all":
            first, last_row = 0, last
        else:
            ra, rb = rng
            if rb > last:
                # Explicit over-domain range: read-class, rows past LAST
                # read junk (or the controller refuses the latch - TU106
                # bench, row LAST+1), never harm. Degrade, don't refuse.
                print(f"  FUSEROWS DEGRADED: explicit range {ra:#x}-{rb:#x} extends past the IFF domain 0..{last} - out-of-domain rows read junk, not harm")
            first, last_row = ra, rb
    else:
        # No IFF on this die: domain unverified; explicit range mandatory.
        if saved >= FUSE_MAX_ROWS:
            print(f"  FUSEROWS ABORT: FUSEADDR {saved} outside the {FUSE_MAX_ROWS}-row address cap (IFF unreadable, no per-die bound) - no writes performed")
            return False, False, 0, []
        if rng == "all" or rng is None:
            print(f"  FUSEROWS ABORT: IFF_RECORD {iff:#010x} unreadable and no explicit range given - pass --fuserows=A-B (capped at {FUSE_MAX_ROWS} rows); no writes performed")
            return False, False, 0, []
        ra, rb = rng
        if rb >= FUSE_MAX_ROWS:
            print(f"  FUSEROWS ABORT: range {ra:#x}-{rb:#x} exceeds the {FUSE_MAX_ROWS}-row address cap")
            return False, False, 0, []
        print(f"  FUSEROWS DEGRADED: IFF_RECORD {iff:#010x} unreadable - row domain UNVERIFIED, dumping the requested {ra:#x}..{rb:#x}; out-of-domain rows read junk, not harm")
        first, last_row = ra, rb
    appended = None
    if tail_end is not None and rng == "all" and tail_end > last_row:
        appended = (last_row + 1, tail_end)
    read_last = appended[1] if appended is not None else last_row
    tail_note = (f"; array-tail extension {appended[0]:#x}..{appended[1]:#x} "
                 "appended (read-only, stability judged through 0x2ff)"
                 if appended is not None else "")
    print(f"  domain: rows {first}..{last_row} (IFF_RECORD {iff:#010x}, "
          f"saved FUSEADDR {saved}) - two passes{tail_note}")
    passes = [[], []]
    for p in range(2):
        buf = passes[p]
        for row in range(first, read_last + 1):
            err = _fuse_guard_ok(bar, base, crc_readable)
            if err:
                fail = f"pass {p + 1} row {row}: {err}"
                break
            bar.wr(fuse_addr(base), row)
            if bar.rd(fuse_addr(base)) != row and row != 0:
                # Distinguish the two failure shapes: a PLM-gated fuse block
                # (GB20x: FUSECTRL_PLM write nibble closes PL0 - host writes
                # dropped, row 0 only "works" because the resting address
                # already is 0) vs a controller-state anomaly.
                fcp = bar.rd(fuse_ctrl_plm(base))
                if not (fcp & 0xFFFF0000 == 0xBADF0000 or fcp == 0xFFFF_FFFF) and not (fcp >> 4) & 1:
                    fail = (f"pass {p + 1} row {row}: FUSEADDR did not latch - "
                            f"FUSECTRL_PLM {fcp:#010x} has PL0-write CLOSED: the fuse-block "
                            f"registers are PLM-gated against host writes (observed on GB20x "
                            f"professional parts; the row dump needs a controller with "
                            f"host-write enabled, e.g. GA10x/Turing)")
                else:
                    fail = f"pass {p + 1} row {row}: FUSEADDR did not latch"
                break
            bar.wr(fuse_ctrl(base), FUSE_CMD_READ)
            err = _fuse_wait_idle(bar, base)
            if err:
                fail = f"pass {p + 1} row {row}: {err}"
                break
            v = bar.rd(fuse_data(base))
            if v & 0xFFFF0000 == 0xBADF0000:
                fail = f"pass {p + 1} row {row}: FUSEDATA {v:#010x} (PRI error)"
                break
            buf.append(v)  # all-ones is a legal OTP word, kept verbatim
        if fail:
            break
    bar.wr(fuse_addr(base), saved)
    restored = bar.rd(fuse_addr(base)) == saved
    if not restored:
        print(f"  FUSEROWS RESTORE FAILED: original FUSEADDR {saved} DID NOT RESTORE (reads {bar.rd(fuse_addr(base)):#010x}) - investigate before trusting anything else")
    complete = fail is None and restored
    if fail:
        print(f"  FUSEROWS ABORT: {fail} - gathered prefix below, INCOMPLETE")
    elif complete:
        print("  FUSEROWS OK: both passes complete, address restored")
    ctrl_after = bar.rd(fuse_ctrl(base))
    ctrl_idle = (_reg_readable(ctrl_after)
                 and (ctrl_after >> 16) & 31 == 4 and ctrl_after & 3 == 0)
    print(f"  post-dump FUSECTRL = {ctrl_after:#010x} "
          f"({'idle' if ctrl_idle else 'NOT IDLE'}), "
          f"FUSEADDR {'restored' if restored else 'NOT restored'}")
    # Stability is judged on the real array (0..0x2ff) when the tail
    # extension ran; a noisy out-of-array pad must not suppress RIR.
    if appended is not None:
        core_len = min((0x2ff - first + 1) if first <= 0x2ff else 0,
                       len(passes[0]))
    else:
        core_len = len(passes[0])
    mismatches = ([i for i in range(core_len)
                   if passes[0][i] != passes[1][i]] if complete else [])
    tail_diff = 0
    if complete and appended is not None:
        tail_diff = sum(1 for i in range(core_len, len(passes[0]))
                        if passes[0][i] != passes[1][i])
    if complete and not mismatches:
        print(f"  two passes match ({len(passes[0])} rows)")
    elif complete:
        print(f"  PASS MISMATCH: {len(mismatches)} row(s) differ between passes - treat as unreliable")
        for i in mismatches[:16]:
            print(f"    row {first + i:#x}: pass1 {passes[0][i]:#010x} pass2 {passes[1][i]:#010x}")
    passes_match = complete and not mismatches
    if complete and appended is not None:
        ts, te = appended

        def count_nonzero(lo, hi):
            a = max(0, lo - first)
            b = min(len(passes[0]), hi - first + 1)
            if a >= b:
                return 0, 0
            return (sum(1 for v in passes[0][a:b] if v != 0), b - a)

        if ts <= 0x2ff:
            hi = min(te, 0x2ff)
            nz, n = count_nonzero(ts, hi)
            print(f"  FUSE_TAIL rows {ts:#x}..{hi:#x}: nonzero={nz}/{n} "
                  f"({'all zero' if nz == 0 else 'per-card material present'})")
        if te >= 0x300:
            lo = max(ts, 0x300)
            nz, n = count_nonzero(lo, te)
            print(f"  FUSE_TAIL_END rows {lo:#x}..{te:#x}: nonzero={nz}/{n}"
                  f"{' (matches the 0x300+ reads-zero bench observation)' if nz == 0 else ' (unexpected vs the 0x300+ reads-zero bench observation)'}")
        if tail_diff > 0:
            print(f"  TAIL MISMATCH: {tail_diff} out-of-array row(s) differ "
                  "between passes - pad reads unstable, core dump unaffected")
    for i, v in enumerate(passes[0]):
        ann = _iff_op_annotate(passes[0], i, v)
        if ann:
            print(f"FUSEROW {first + i:#x} = {v:#010x}   {ann}")
        else:
            print(f"FUSEROW {first + i:#x} = {v:#010x}")
    return complete, passes_match, first, passes[0]


def _iff_op_annotate(rows: list, i: int, v: int):
    """IFF op-grammar role of row i (value v) in the sequential stream
    (issue #237 round 10, ssdiag 0.8.16 parity): op = w & 0x3f (0x3d =
    2-word WRITE_IMM, 0x3c = 3-word RMW), addr = (w & 0xffffffc0) >> 4.
    Operand rows back-scan to their head; an undecodable head orphans
    only itself."""
    op = v & 0x3F
    if op not in (0x3D, 0x3C):
        for h in range(max(0, i - 2), i):
            hw = rows[h]
            hop = hw & 0x3F
            ln = 2 if hop == 0x3D else 3 if hop == 0x3C else 0
            if ln and h + ln > i:
                which = "value" if i == h + 1 and hop == 0x3D else ("and-mask" if i == h + 1 else "or-mask")
                kind = "WRITE_IMM" if hop == 0x3D else "RMW"
                return f"[{which} of {kind} {(hw & 0xFFFFFFC0) >> 4:#010x}]"
        return None
    addr = (v & 0xFFFFFFC0) >> 4
    # Semantic tag for the known-target heads (issue #237 rounds 10-11):
    # PLM-class writes, the GC6_AON pair, the CYA_0_DISG2 close. Unknown
    # addresses stay untagged - a reading aid, not a decode claim.
    if op == 0x3D:
        tag = {0x0000E224: " (PLM)", 0x00021068: " (PLM)",
               0x00118FEC: " (PLM)", 0x00118FFC: " (PLM)",
               0x0011839C: " (GC6_AON)", 0x001183A0: " (GC6_AON)"}.get(addr, "")
    else:
        tag = {0x0008C2C0: " (CYA_0_DISG2)"}.get(addr, "")
    return f"[{'WRITE_IMM' if op == 0x3D else 'RMW'} {addr:#010x}{tag}]"


# --- Read-only VBIOS PROM BIT / ucode table metadata walker (ssdiag parity) ---
PROM_BASE = 0x0030_0000
PROM_SIZE = 0x0010_0000  # 1 MiB NV_PROM aperture (0x300000..0x3ffffc)

PROM_APP_NAMES = {
    0x01: "PRE_OS",
    0x05: "FIRMWARE_SEC_LIC",
    0x08: "LS_UDE",
    0x23: "APP_0x23",
    0x45: "FWSEC_DBG",
    0x49: "SCRUBBER",
    0x85: "FWSEC_PROD",
}


def prom_app_name(app_id):
    return PROM_APP_NAMES.get(app_id, "-")


def _le16(buf, off):
    if off < 0 or off + 2 > len(buf):
        return None
    return int.from_bytes(buf[off : off + 2], "little")


def _le32(buf, off):
    if off < 0 or off + 4 > len(buf):
        return None
    return int.from_bytes(buf[off : off + 4], "little")


def _prom_pcir_info_at(rom, off, require_sig=True):
    if off < 0 or off + 0x1A > len(rom):
        return None
    sig = rom[off : off + 2]
    is_vn = sig == b"VN"  # NVIDIA "VN" (0x4E56) 0xE0 expansion subimage header
    if require_sig and sig != b"\x55\xaa" and not is_vn:
        return None
    pcir_rel = _le16(rom, off + 0x18)
    if pcir_rel is None:
        return None
    p = off + pcir_rel
    if p + 0x16 > len(rom):
        return None
    tag = rom[p : p + 4]
    if tag not in (b"PCIR", b"NPDS", b"RGIS"):
        return None
    slen = _le16(rom, p + 0x0A)
    sub = _le16(rom, p + 0x10)
    code_type = rom[p + 0x14]
    if require_sig and is_vn and code_type != 0xE0:
        return None
    npde_at = (p + slen + 0xF) & ~0xF
    if rom[npde_at : npde_at + 4] == b"NPDE":
        ext_len = _le16(rom, npde_at + 6)
        sub_len = _le16(rom, npde_at + 8)
        if ext_len is not None and sub_len is not None and ext_len >= 10 and npde_at + ext_len <= len(rom):
            sub = sub_len
    return {
        "offset": off,
        "tag": tag.decode("ascii"),
        "code_type": code_type,
        "image_len": sub * 512,
    }


def prom_pcir_info(rom, off):
    return _prom_pcir_info_at(rom, off, require_sig=True)


def prom_find_expansion(image):
    if len(image) < 2 or image[0:2] != b"\x55\xaa":
        return None
    curr = 0
    base_size = None
    for _ in range(16):
        # Continuation subimages (curr > 0) follow assets/vbios.rs, romcore/walk.rs,
        # and loader/tx_fwsec.rs: NVIDIA 0xE0 VBIOS_EXT subimages use "VN" (0x4E56)
        # instead of 0xAA55, validated via PCIR/NPDS/RGIS.
        info = _prom_pcir_info_at(image, curr, require_sig=(curr == 0))
        if info is None:
            return None
        if info["code_type"] == 0xE0:
            if base_size is None or curr < base_size:
                return None
            return curr - base_size
        if info["code_type"] == 0x00 and base_size is None:
            base_size = info["image_len"]
        if info["image_len"] == 0:
            return None
        nxt = curr + info["image_len"]
        if nxt >= len(image):
            return None
        curr = nxt
    return None


def parse_prom_bit(rom):
    """Parse VBIOS PROM BIT + token 0x70 v2 ucode table metadata (no firmware dumps)."""
    if len(rom) < 4:
        return {"error": "unreadable", "reason": "aperture shorter than 4 bytes"}
    first_word = _le32(rom, 0)
    if (first_word >> 16) == 0xBADF:
        return {"error": "unreadable", "reason": "PRI error (0xBADF) at PROM+0x0"}
    trimmed = rom[: len(rom) - (len(rom) % 4)]
    if trimmed and all(b == 0 for b in trimmed):
        return {"error": "unreadable", "reason": "all-zero PROM aperture"}
    if trimmed and all(b == 0xFF for b in trimmed):
        return {"error": "unreadable", "reason": "all-ones PROM aperture"}

    rom_images = []
    for off in range(0, max(0, len(rom) - 0x19), 0x200):
        info = prom_pcir_info(rom, off)
        if info is not None:
            rom_images.append(info)

    bit_off = None
    for a in range(0, max(0, len(rom) - 11), 2):
        if _le16(rom, a) == 0xB8FF and rom[a + 2 : a + 6] == b"BIT\x00":
            hs = rom[a + 8]
            if hs >= 12 and a + hs <= len(rom) and (sum(rom[a : a + hs]) & 0xFF) == 0:
                bit_off = a
                break
    if bit_off is None:
        return {"error": "no_bit_header"}

    bit_hdr_size = rom[bit_off + 8]
    bit_stride = rom[bit_off + 9]
    bit_token_count = rom[bit_off + 10]
    if not (6 <= bit_stride <= 8):
        return {"error": "unsupported_stride", "stride": bit_stride}

    preceding_x86 = [img for img in rom_images if img["offset"] <= bit_off and img["code_type"] == 0x00]
    preceding_any = [img for img in rom_images if img["offset"] <= bit_off]
    if preceding_x86:
        image_base = preceding_x86[-1]["offset"]
    elif preceding_any:
        image_base = preceding_any[-1]["offset"]
    else:
        image_base = 0

    expansion_off = prom_find_expansion(rom[image_base:])
    adjust = image_base + expansion_off if expansion_off is not None else image_base

    found_0x70 = False
    ucode_tables = []
    for t in range(bit_token_count):
        tok = bit_off + bit_hdr_size + t * bit_stride
        if rom[tok : tok + 2] != b"\x70\x02":
            continue
        found_0x70 = True
        raw_ptr = _le32(rom, tok + 4) if bit_stride >= 8 else _le16(rom, tok + 4)
        if raw_ptr is None:
            continue
        data_ptr = image_base + raw_ptr
        table_rel = _le32(rom, data_ptr)
        if table_rel is None:
            continue
        table_off = adjust + table_rel
        if table_off + 6 > len(rom):
            continue
        ver = rom[table_off]
        hdr_size = rom[table_off + 1]
        entry_size = rom[table_off + 2]
        slot_count = rom[table_off + 3]
        if ver != 1 or hdr_size < 6 or entry_size < 6:
            continue

        empty_slots = 0
        entries = []
        for e in range(slot_count):
            at = table_off + hdr_size + e * entry_size
            if at + 6 > len(rom):
                break
            app_id = rom[at]
            target_id = rom[at + 1]
            desc_rel = _le32(rom, at + 2)
            if app_id == 0 and target_id == 0 and desc_rel == 0:
                empty_slots += 1
                continue
            desc_off = adjust + desc_rel
            if desc_off + 4 > len(rom):
                entries.append({
                    "kind": "oob",
                    "app_id": app_id,
                    "target_id": target_id,
                    "desc_rel": desc_rel,
                    "abs_off": desc_off,
                })
                continue
            vdesc = _le32(rom, desc_off)
            desc_ver = (vdesc >> 8) & 0xFF
            desc_size = (vdesc >> 16) & 0xFFFF
            encrypted = bool(vdesc & (1 << 2))
            stored_size = _le32(rom, desc_off + 4)
            meta = {"kind": "other"}
            if desc_ver == 2 and desc_size >= 60 and desc_off + 52 <= len(rom):
                meta = {
                    "kind": "v2",
                    "imem_load": _le32(rom, desc_off + 24),
                    "sec_base": _le32(rom, desc_off + 32),
                    "sec_size": _le32(rom, desc_off + 36),
                    "dmem_load": _le32(rom, desc_off + 48),
                }
            elif desc_ver == 3 and desc_size >= 44 and desc_off + 42 <= len(rom):
                meta = {
                    "kind": "v3",
                    "pkc_off": _le32(rom, desc_off + 8),
                    "engine_mask": _le16(rom, desc_off + 36),
                    "ucode_id": rom[desc_off + 38],
                    "sig_count": rom[desc_off + 39],
                    "sig_versions": _le16(rom, desc_off + 40),
                }
            elif desc_ver == 6 and desc_size >= 80:
                meta = {"kind": "v6", "image_start": desc_off + desc_size}
            entries.append({
                "kind": "readable",
                "app_id": app_id,
                "target_id": target_id,
                "desc_off": desc_off,
                "desc_ver": desc_ver,
                "desc_size": desc_size,
                "encrypted": encrypted,
                "stored_size": stored_size,
                "meta": meta,
            })
        ucode_tables.append({
            "table_off": table_off,
            "ver": ver,
            "hdr_size": hdr_size,
            "entry_size": entry_size,
            "slot_count": slot_count,
            "empty_slots": empty_slots,
            "entries": entries,
        })

    if not found_0x70:
        return {"error": "no_ucode_token"}

    return {
        "error": None,
        "first_word": first_word,
        "rom_images": rom_images,
        "bit_off": bit_off,
        "bit_hdr_size": bit_hdr_size,
        "bit_stride": bit_stride,
        "bit_token_count": bit_token_count,
        "image_base": image_base,
        "expansion_off": expansion_off,
        "adjust": adjust,
        "ucode_tables": ucode_tables,
    }


def dump_prom_bit(bar):
    print("\n--- PROM BIT TABLE ENUMERATION (BAR0+0x300000, read-only metadata) ---")
    buf = bytearray(PROM_SIZE)
    for i in range(0, PROM_SIZE, 4):
        buf[i : i + 4] = int.to_bytes(bar.rd(PROM_BASE + i), 4, "little")
    rep = parse_prom_bit(bytes(buf))
    err = rep.get("error")
    if err == "unreadable":
        print(f"PROM unreadable: {rep['reason']} (device parked / no ROM shadow)")
    elif err == "no_bit_header":
        print("PROM-BIT: no checksum-valid BIT header found in 1 MiB aperture")
    elif err == "unsupported_stride":
        print(f"PROM-BIT: BIT token stride {rep['stride']} outside expected range 6..=8")
    elif err == "no_ucode_token":
        print("PROM-BIT: BIT header parsed, but token 0x70 v2 (falcon ucode table) is absent")
    else:
        print(f"PROM first word: {rep['first_word']:#010x}")
        print(f"verified PCI ROM images ({len(rep['rom_images'])}):")
        for img in rep["rom_images"]:
            print(
                f"  PROM+{img['offset']:#07x}: tag=\"{img['tag']}\" "
                f"code_type={img['code_type']:#04x} len={img['image_len']:#x}"
            )
        exp_s = f"{rep['expansion_off']:#x}" if rep["expansion_off"] is not None else "none"
        print(
            f"BIT at PROM+{rep['bit_off']:#07x} (hdr={rep['bit_hdr_size']} "
            f"stride={rep['bit_stride']} tokens={rep['bit_token_count']}) | "
            f"image_base={rep['image_base']:#x} expansion={exp_s} adjust={rep['adjust']:#x}"
        )
        for tbl in rep["ucode_tables"]:
            print(
                f"ucode table at PROM+{tbl['table_off']:#07x}: ver={tbl['ver']} "
                f"hdr={tbl['hdr_size']} entry_size={tbl['entry_size']} slots={tbl['slot_count']}"
            )
            print(
                f"  {'APP':>4}  {'TARGET':>6}  {'NAME':>16}  {'DESC_OFF':>10}  "
                f"{'VER':>4}  {'ENC(bit2)':>9}  {'DESC_SIZE':>9}  STORED_SIZE"
            )
            print("  " + "-" * 82)
            readable = 0
            oob = 0
            for entry in tbl["entries"]:
                if entry["kind"] == "oob":
                    oob += 1
                    print(
                        f"  {entry['app_id']:#04x}  {entry['target_id']:#04x}  "
                        f"{prom_app_name(entry['app_id']):>16}  "
                        f"OOB(rel={entry['desc_rel']:#x}, abs={entry['abs_off']:#x})"
                    )
                else:
                    readable += 1
                    enc_s = "YES" if entry["encrypted"] else "no"
                    stored = entry["stored_size"]
                    stored_s = f"{stored:#x} ({stored // 1024} KiB)" if stored is not None else "-"
                    print(
                        f"  {entry['app_id']:#04x}  {entry['target_id']:#04x}  "
                        f"{prom_app_name(entry['app_id']):>16}  {entry['desc_off']:#010x}  "
                        f"v{entry['desc_ver']:<3}  {enc_s:>9}  {entry['desc_size']:>6} B  {stored_s}"
                    )
                    m = entry["meta"]
                    if m["kind"] == "v2" and not entry["encrypted"]:
                        print(
                            f"    V2: imemLoad={m['imem_load']:#x} secBase={m['sec_base']:#x} "
                            f"secSize={m['sec_size']:#x} dmemLoad={m['dmem_load']:#x}"
                        )
                    elif m["kind"] == "v3":
                        print(
                            f"    V3: pkcOff={m['pkc_off']:#x} engineMask={m['engine_mask']:#x} "
                            f"ucodeId={m['ucode_id']} sigCount={m['sig_count']} "
                            f"sigVersions={m['sig_versions']:#x}"
                        )
                    elif m["kind"] == "v6":
                        print(
                            f"    V6: desc_size={entry['desc_size']} "
                            f"image_start=PROM+{m['image_start']:#x}"
                        )
            print(
                f"  summary: {tbl['slot_count']} slot(s) "
                f"({readable + oob} non-empty: {readable} readable, {oob} out-of-aperture; "
                f"{tbl['empty_slots']} empty)"
            )
        print("note: metadata-only read-only scan; raw firmware bytes are intentionally omitted")
    print("--- END PROM BIT ---")


# ------------------------------------------------------------ Linux platform mirror
MIB = 1 << 20
FOUR_GIB = 4 << 30


def _aperture_from_idx(idx):
    return (MIB << idx) if 0 <= idx < 44 else 0


def _largest_pow2_factor(x):
    if x == 0:
        return 0
    return x & (-x)


def _wlen(w):
    return w[1] - w[0] + 1


def _woverlaps(a, b):
    return not (a[1] < b[0] or b[1] < a[0])


def _wcontains(p, w):
    return w[0] >= p[0] and w[1] <= p[1]


def _merge_windows(wins):
    out = []
    for w in sorted(wins):
        if out and w[0] <= out[-1][1] + 1:
            if w[1] > out[-1][1]:
                out[-1] = (out[-1][0], w[1])
        else:
            out.append(w)
    return out


def _free_holes(pool, used):
    clipped = []
    for w in used:
        s = max(w[0], pool[0])
        e = min(w[1], pool[1])
        if s <= e:
            clipped.append((s, e))
    merged = _merge_windows(clipped)
    out = []
    cursor = pool[0]
    for u in merged:
        if u[0] > cursor:
            out.append((cursor, u[0] - 1))
        cursor = max(cursor, u[1] + 1)
        if cursor > pool[1]:
            return out
    if cursor <= pool[1]:
        out.append((cursor, pool[1]))
    return out


def _align_up(x, align):
    if align <= 1:
        return x
    mask = align - 1
    return (x + mask) & ~mask


def _aligned_hole(pool, used, size, align):
    if size == 0:
        return None
    align = max(align, 1)
    for h in _free_holes(pool, used):
        if _wlen(h) < size:
            continue
        start = _align_up(h[0], align)
        if start + size - 1 <= h[1]:
            return start
    return None


def _mem_window(base_reg, limit_reg):
    if (base_reg & 0xFFF0) == 0xFFF0:
        return None
    base = (base_reg & 0xFFF0) << 16
    limit = ((limit_reg & 0xFFF0) << 16) | 0xFFFFF
    if base < 0x10_0000 or base > limit:
        return None
    return (base, limit)


def _prefetch_window(base_reg, limit_reg, base_hi, limit_hi):
    if base_reg == 0xFFFF or (base_hi == 0 and (base_reg & 0xFFF0) == 0xFFF0):
        return None
    base = ((base_reg & 0xFFF0) << 16) | ((base_hi & 0xFFFFFFFF) << 32)
    limit = (((limit_reg & 0xFFF0) << 16) | ((limit_hi & 0xFFFFFFFF) << 32)
             | 0xFFFFF)
    if base < 0x10_0000 or base > limit:
        return None
    return (base, limit)


def _bridge_windows(cfg):
    np = _mem_window(_u16(cfg, 0x20) or 0, _u16(cfg, 0x22) or 0)
    pf = _prefetch_window(_u16(cfg, 0x24) or 0, _u16(cfg, 0x26) or 0,
                          _u32(cfg, 0x28) or 0, _u32(cfg, 0x2C) or 0)
    return np, pf


class _Win:
    def __init__(self, start, end):
        self.start = start
        self.end = end


def _win_new(start, end):
    return (start, end) if end >= start else None


def _plan_fits_at(inp, idx):
    size = _aperture_from_idx(idx)
    if size == 0:
        return None
    if inp["allow_relocate"]:
        for pool in inp["pools"]:
            base = _aligned_hole(pool, inp["used"], size, size)
            if base is not None:
                return base
        return None
    base = inp["bar1_base"]
    if base == 0 or size > _largest_pow2_factor(base):
        return None
    win = _win_new(base, base + size - 1)
    if win is None:
        return None
    if not any(_wcontains(p, win) for p in inp["pools"]):
        return None
    if any(_woverlaps(u, win) for u in inp["used"]):
        return None
    return base


def _plan_binding(inp, top_idx, fits_top):
    if fits_top >= top_idx:
        return "None"
    if not inp["pools"]:
        return "Unknown"
    demand = _aperture_from_idx(top_idx)
    if demand > FOUR_GIB and all(p[1] < FOUR_GIB for p in inp["pools"]):
        return "NoAbove4G"
    if inp["bar1_base"] == 0:
        return "BarDowngraded"
    if (not inp["allow_relocate"] and inp["bar1_base"] < FOUR_GIB
            and demand > FOUR_GIB):
        return "NoAbove4G"
    pool_len = max(_wlen(p) for p in inp["pools"])
    if pool_len < demand:
        return "WindowTooSmall"
    if (not inp["allow_relocate"]
            and _largest_pow2_factor(inp["bar1_base"]) < demand):
        return "Alignment"
    best_free = max(sum(_wlen(h) for h in _free_holes(p, inp["used"]))
                    for p in inp["pools"])
    if best_free < demand:
        return "WindowTooSmall"
    return "Fragmented"


def _plan_rung(inp):
    low_conf = inp["confidence"] == "Low" or not inp["pools"]
    if inp["requested_adv"] > 0:
        top_idx = min(63, inp["requested_adv"] + 6)
    else:
        top_idx = max(inp["current_top_idx"], inp["factory_adv"] + 6)

    def rung(**kw):
        out = {
            "select_idx": inp["requested_select"],
            "adv_field": inp["requested_adv"],
            "aperture": _aperture_from_idx(inp["requested_select"]),
            "place_base": None,
            "fits": False,
            "enforceable": inp["confidence"] != "Low",
            "limit": "None",
            "adv_clamped": False,
            "select_clamped": False,
        }
        out.update(kw)
        return out

    if low_conf:
        return rung(fits=False, enforceable=False, limit="Unknown")
    fits_top = 0
    test = top_idx
    while True:
        if test >= 6 and _plan_fits_at(inp, test) is not None:
            fits_top = test
            break
        if test == 6:
            break
        test -= 1
    if fits_top == 0:
        return rung(fits=False, limit=_plan_binding(inp, top_idx, 0))
    select_idx = min(inp["requested_select"], fits_top) if inp["requested_select"] > 0 else 0
    if inp["requested_adv"] > 0:
        if fits_top >= top_idx:
            adv_field = inp["requested_adv"]
        else:
            adv_field = min(15, max(0, fits_top - 6))
    else:
        adv_field = 0
    place_base = (_plan_fits_at(inp, select_idx)
                  if inp["allow_relocate"] and select_idx > 0 else None)
    aperture = (_aperture_from_idx(select_idx) if select_idx > 0
                else _aperture_from_idx(fits_top))
    limit = _plan_binding(inp, top_idx, fits_top)
    fits = True
    if inp["turing"] and adv_field > inp["factory_adv"]:
        if select_idx == 0 or select_idx == inp["factory_select"]:
            limit = "Tamper"
            fits = False
    out = rung(select_idx=select_idx, adv_field=adv_field, aperture=aperture,
               place_base=place_base, fits=fits, limit=limit,
               adv_clamped=inp["requested_adv"] > 0 and fits_top < top_idx,
               select_clamped=inp["requested_select"] > 0 and select_idx < inp["requested_select"])
    return out


def _rebar_bar1(cfg):
    """(current select idx, advertised top idx, supported mask) for BAR1."""
    off = 0x100
    for _ in range(48):
        hdrw = _u32(cfg, off)
        if hdrw is None:
            return None
        cid = hdrw & 0xFFFF
        if cid in (0, 0xFFFF):
            return None
        if cid == 0x15:
            n = ((_u32(cfg, off + 8) or 0) >> 5) & 7
            for b in range(n):
                cap = _u32(cfg, off + 4 + 8 * b) or 0
                ctrl = _u32(cfg, off + 8 + 8 * b) or 0
                if ctrl & 7 == 1:
                    cur = (ctrl >> 8) & 0x1F
                    mask = cap & 0x00FF_FFF0
                    if mask == 0:
                        top = 0
                    else:
                        hi = mask.bit_length() - 1
                        top = max(0, hi - 4) if hi >= 4 else 0
                    return cur, top, mask
            return None
        nxt = (hdrw >> 20) & 0xFFF
        if nxt < 0x100 or nxt > 0xFFC:
            return None
        off = nxt
    return None


def _pci_occupancy():
    """Allocated memory ranges of every PCI devnode, from sysfs resources."""
    out = set()
    root = "/sys/bus/pci/devices"
    try:
        names = os.listdir(root)
    except OSError:
        return []
    for name in names:
        try:
            with open(os.path.join(root, name, "resource")) as f:
                lines = f.read().splitlines()
        except OSError:
            continue
        for ln in lines[:7]:
            parts = ln.split()
            if len(parts) < 3:
                continue
            try:
                start, end, flags = (int(parts[0], 16), int(parts[1], 16),
                                     int(parts[2], 16))
            except ValueError:
                continue
            if start and end >= start and (flags & 0x200):
                out.add((start, end))
    return sorted(out)


def _pkg_length(b, at):
    if at >= len(b):
        return None
    b0 = b[at]
    n = b0 >> 6
    if n == 0:
        return b0 & 0x3F, 1
    v = b0 & 0x0F
    for i in range(n):
        if at + 1 + i >= len(b):
            return None
        v |= b[at + 1 + i] << (4 + 8 * i)
    return v, 1 + n


def _aml_integer(b, at):
    if at >= len(b):
        return None
    b0 = b[at]
    if b0 == 0x0A:
        return (b[at + 1], 2) if at + 1 < len(b) else None
    if b0 == 0x0B:
        return (int.from_bytes(b[at + 1:at + 3], "little"), 3) if at + 3 <= len(b) else None
    if b0 == 0x0C:
        return (int.from_bytes(b[at + 1:at + 5], "little"), 5) if at + 5 <= len(b) else None
    if b0 <= 0x3F:
        return b0, 1
    return None


def _parse_res_template(data):
    out = []
    i = 0
    while i < len(data):
        tag = data[i]
        if tag == 0x79:
            break
        if tag & 0x80 == 0:
            i += 1 + (tag & 0x07)
            continue
        if i + 3 > len(data):
            break
        ln = int.from_bytes(data[i + 1:i + 3], "little")
        end = i + 3 + ln
        if end > len(data):
            break
        body = data[i + 3:end]
        r = None
        if tag == 0x85 and len(body) >= 17:
            r = {"tag": tag, "res_type": 0, "prefetch": False, "bits64": False,
                 "base": int.from_bytes(body[1:5], "little"),
                 "max": int.from_bytes(body[5:9], "little"),
                 "gran": int.from_bytes(body[9:13], "little"),
                 "len": int.from_bytes(body[13:17], "little")}
        elif tag == 0x86 and len(body) >= 9:
            base = int.from_bytes(body[1:5], "little")
            ln2 = int.from_bytes(body[5:9], "little")
            r = {"tag": tag, "res_type": 0, "prefetch": False, "bits64": False,
                 "base": base, "max": base + ln2 - 1, "gran": ln2, "len": ln2}
        elif tag == 0x81 and len(body) >= 9:
            r = {"tag": tag, "res_type": 0, "prefetch": False, "bits64": False,
                 "base": int.from_bytes(body[1:3], "little"),
                 "max": int.from_bytes(body[3:5], "little"),
                 "gran": int.from_bytes(body[5:7], "little"),
                 "len": int.from_bytes(body[7:9], "little")}
        elif tag in (0x88, 0x87, 0x8A):
            w = 2 if tag == 0x88 else 4 if tag == 0x87 else 8
            if len(body) >= 3 + 5 * w:
                rt = body[0]
                spec = body[2]
                if rt in (0, 1, 2):
                    pref = ((spec >> 1) & 0x3) == 0x3
                    r = {"tag": tag, "res_type": rt,
                         "prefetch": pref, "bits64": tag == 0x8A,
                         "gran": int.from_bytes(body[3:3 + w], "little"),
                         "base": int.from_bytes(body[3 + w:3 + 2 * w], "little"),
                         "max": int.from_bytes(body[3 + 2 * w:3 + 3 * w], "little"),
                         "len": int.from_bytes(body[3 + 4 * w:3 + 5 * w], "little")}
        if r is not None:
            out.append(r)
        i = end
    return out


def _parse_crs_buffer_at(table, bufpos):
    pl = _pkg_length(table, bufpos + 1)
    if pl is None:
        return None
    pkg, plen = pl
    pkg_end = min(len(table), bufpos + 1 + pkg)
    data = bufpos + 1 + plen
    if data >= pkg_end:
        return None
    integ = _aml_integer(table, data)
    if integ is not None:
        size, ilen = integ
        start = data + ilen
        end = min(start + size, pkg_end)
        if end > start:
            res = _parse_res_template(table[start:end])
            if res:
                return res
    res = _parse_res_template(table[data:pkg_end])
    return res or None


def _best_static_crs(table, want_bus=None):
    positions = []
    start = 0
    while True:
        pos = table.find(b"_CRS", start)
        if pos < 0:
            break
        positions.append(pos)
        start = pos + 1
    best = None
    for pos in positions:
        method = False
        for back in range(1, 11):
            if pos < back:
                break
            q = pos - back
            if table[q] == 0x14:
                pl = _pkg_length(table, q + 1)
                if pl is not None and q + 1 + pl[1] == pos:
                    method = True
                    break
        is_name = (not method and
                   (pos >= 1 and table[pos - 1] == 0x08 or
                    any(pos >= back and table[pos - back] == 0x08
                        for back in range(1, 41))))
        resources = []
        found_buf = False
        hi = min(len(table), pos + 4 + 96)
        for p in range(pos + 4, hi):
            if table[p] == 0x11:
                r = _parse_crs_buffer_at(table, p)
                if r:
                    resources = r
                    found_buf = True
                    break
        lo = max(0, pos - 4096)
        sl = table[lo:min(len(table), pos + 4096)]
        root_hid = any(int.from_bytes(sl[i:i + 4], "little") in (0x030AD041, 0x080AD041)
                       for i in range(max(0, len(sl) - 3)))
        has_64pf = any(r["res_type"] == 0 and r["prefetch"] and r["bits64"]
                       for r in resources)
        has_bus = any(r["res_type"] == 2 for r in resources)
        if method or not is_name or not found_buf:
            conf = "Low"
        elif root_hid or resources:
            conf = "Medium"
        else:
            conf = "Low"
        score = ((-10 if method else 0)
                 + (2 if is_name else 0)
                 + (4 if root_hid else 0)
                 + (2 if has_64pf else 0)
                 + (1 if has_bus else 0)
                 + (-2 if not resources else 1))
        if want_bus is not None:
            bus_rs = [r for r in resources if r["res_type"] == 2]
            covered = any(r["len"] > 0 and r["base"] <= want_bus <= r["base"] + r["len"] - 1
                          for r in bus_rs)
            if covered:
                score += 8
            elif bus_rs:
                score -= 4
        rank = {"Low": 0, "Medium": 1, "High": 2}[conf]
        cand = {"resources": resources, "confidence": conf, "score": score}
        if best is None or (rank, score) > ({"Low": 0, "Medium": 1, "High": 2}[best["confidence"]], best["score"]):
            best = cand
    return best


def _acpi_crs_hint(bus):
    try:
        with open("/sys/firmware/acpi/tables/DSDT", "rb") as f:
            table = f.read()
    except OSError:
        return "Low", None
    if len(table) < 36:
        return "Low", None
    c = _best_static_crs(table, bus)
    if c is None:
        return "Low", None
    wins = []
    for r in c["resources"]:
        if r["res_type"] == 0 and r["prefetch"] and r["bits64"] and r["len"] > 0:
            w = _win_new(r["base"], r["base"] + r["len"] - 1)
            if w:
                wins.append(w)
    best = max(wins, key=lambda w: (_wlen(w), -w[0])) if wins else None
    return c["confidence"], best


def print_platform_window(devpath):
    bdf = _bdf_of(devpath)
    if bdf is None:
        print(f"{tag('PLATFORM-WINDOW:')} {yellow('no bdf for this devnode - skipped')}")
        return
    bus, dev, func = bdf
    cfg = _cfg_read(devpath)
    if isinstance(cfg, OSError):
        print(f"{tag('PLATFORM-WINDOW:')} {yellow('target ECAM page unreadable (no MCFG?) - skipped')}")
        return
    lo = _u32(cfg, 0x14) or 0
    hi = _u32(cfg, 0x18) or 0
    bar1_base = ((hi & 0xFFFFFFFF) << 32) | (lo & 0xFFFFFFF0)
    rb = _rebar_bar1(cfg)
    if rb is None:
        print(f"{tag('PLATFORM-WINDOW:')} {yellow('no ReBAR 0x15 cap for BAR1 - nothing to size')}")
        cur_idx = top_idx = 0
    else:
        cur_idx, top_idx, _mask = rb
    cur_size = _aperture_from_idx(cur_idx) if cur_idx > 0 else 0
    cur_window = ((bar1_base, bar1_base + cur_size - 1)
                  if cur_size and bar1_base else None)

    chain_pf = None
    bridges = 0
    real = os.path.realpath(devpath)
    curdir = os.path.dirname(real)
    parents = []
    for _ in range(16):
        base = os.path.basename(curdir)
        parts = base.split(":")
        try:
            if len(parts) == 3 and "." in parts[2]:
                dom = int(parts[0], 16)
                bus_p = int(parts[1], 16)
                dev_p, fn_p = (int(x, 16) for x in parts[2].split("."))
                parents.append((bus_p, dev_p, fn_p, curdir))
        except ValueError:
            pass
        nxt = os.path.dirname(curdir)
        if nxt == curdir or not nxt or nxt == "/":
            break
        curdir = nxt
    for pbus, pdev, pfunc, pdir in parents[:16]:
        pcfg = _cfg_read(pdir)
        if isinstance(pcfg, OSError):
            continue
        hdr_type = (pcfg[0x0E] if len(pcfg) > 0x0E else 0) & 0x7F
        if hdr_type != 0x01:
            continue
        buses = _u32(pcfg, 0x18) or 0
        sec, sub = (buses >> 8) & 0xFF, (buses >> 16) & 0xFF
        np, pf = _bridge_windows(pcfg)
        def range_s(r):
            return cyan(f"{r[0]:#x}-{r[1]:#x}") if r else "-"
        print(f"{tag('PLATFORM-BRIDGE:')} {pbus:02x}:{pdev:02x}.{pfunc} covers "
              f"{sec:02x}-{sub:02x} NP {range_s(np)} PF {range_s(pf)}")
        if pf is not None:
            if chain_pf is None:
                chain_pf = pf
            else:
                p = _win_new(max(chain_pf[0], pf[0]), min(chain_pf[1], pf[1]))
                if p is not None:
                    chain_pf = p
        bridges += 1
    if bridges == 0:
        print(f"{tag('PLATFORM-BRIDGE:')} {yellow('no PCIe bridge devnode in the parent chain - the static DSDT _CRS hint is the only pool source (root-complex attached?)')}")

    crs_conf, crs_pool = _acpi_crs_hint(bus)
    pool_s = cyan(f"{crs_pool[0]:#x}-{crs_pool[1]:#x}") if crs_pool else "-"
    conf_c = green(crs_conf) if crs_conf == "High" else yellow(crs_conf) if crs_conf == "Medium" else red(crs_conf)
    print(f"{tag('PLATFORM-ACPI:')} static DSDT _CRS hint confidence={conf_c} "
          f"pool {pool_s} - static template only (no AML eval); hint only; "
          "ECAM bridge windows are authoritative")
    pools = [chain_pf] if chain_pf is not None else ([crs_pool] if crs_pool else [])
    if chain_pf is not None:
        confidence = "High"
    elif pools:
        confidence = crs_conf
    else:
        confidence = "Low"

    occupancy = _pci_occupancy()
    used = []
    for w in occupancy:
        win = _win_new(w[0], w[1])
        if win is None:
            continue
        if cur_window is not None and _woverlaps(win, cur_window):
            continue
        used.append(win)
    inside = sum(1 for w in used if any(_woverlaps(w, p) for p in pools))
    print(f"{tag('PLATFORM-OCCUPANCY:')} {yellow(str(len(used)))} allocated range(s) enumerated, "
          f"{yellow(str(inside))} inside the pool (target BAR1 excluded)")

    plan_idx = cur_idx if cur_idx > 0 else top_idx
    plan = _plan_rung({
        "requested_select": plan_idx,
        "requested_adv": max(0, plan_idx - 6),
        "bar1_base": bar1_base,
        "current_top_idx": plan_idx,
        "pools": pools,
        "used": used,
        "factory_select": 8,
        "factory_adv": 2,
        "turing": False,
        "confidence": confidence,
        "allow_relocate": False,
    })
    print(f"{tag('PLATFORM-WINDOW:')} GPU {bus:02x}:{dev:02x}.{func} BAR1 base "
          f"{cyan(f'{bar1_base:#x}')} live aperture {yellow(str(cur_size >> 20))} MiB "
          f"(size_idx {cur_idx}); stock cap top "
          f"{yellow(str(_aperture_from_idx(top_idx) >> 20))} MiB (size_idx {top_idx})")
    fits_c = green("true") if plan["fits"] else red("false")
    mg_c = green("true") if plan["enforceable"] else red("false")
    lim_c = green("None") if plan["limit"] == "None" else yellow(plan["limit"])
    print(f"{tag('PLATFORM-FIT:')} base factor {cyan(f'{_largest_pow2_factor(bar1_base):#x}')} -> "
          f"ceiling {yellow(str(plan['aperture'] >> 20))} MiB (size_idx {yellow(str(plan['select_idx']))}), "
          f"fits={fits_c} manageable={mg_c} limit={lim_c}")
    notes = {
        "NoAbove4G": "BAR1 is below 4G or no 64-bit window exists. Enable the BIOS "
                     "'Above 4GB MMIO BIOS assignment' (separate from Above 4G Decoding) / "
                     "Above 4G Decoding; a firmware/DSDT patch is the layer if the board has neither",
        "BarDowngraded": "BAR1 is below 4G or no 64-bit window exists. Enable the BIOS "
                         "'Above 4GB MMIO BIOS assignment' (separate from Above 4G Decoding) / "
                         "Above 4G Decoding; a firmware/DSDT patch is the layer if the board has neither",
        "WindowTooSmall": "the pool cannot host the advertised demand; lower the advertise "
                          "field or use a board with a larger 64-bit MMIO window",
        "Fragmented": "total free bytes exist but no size-aligned hole; a resource "
                      "re-layout (BIOS/rebar tool) is required",
        "Alignment": "the BAR1 base's power-of-two factor caps the aperture; move the "
                     "base at the firmware/BIOS layer",
        "Unsupported": "the target size is not advertised by this device",
        "Unknown": "low-confidence platform model; treat the ceiling as advisory",
    }
    if plan["limit"] in notes:
        print(f"{tag('PLATFORM-NOTE:')} {yellow(notes[plan['limit']])}")


def _pmcsr_from_cfg(cfg):
    if cfg is None or len(cfg) <= 0x34:
        return None
    p = cfg[0x34] & 0xFC
    for _ in range(24):
        if p == 0 or p > 0xFC or p + 0x10 > len(cfg):
            break
        hdrw = _u16(cfg, p) or 0
        if hdrw & 0xFF == 0x01:
            ver = (_u16(cfg, p + 2) or 0) & 0x7
            if ver >= 2:
                raw = _u32(cfg, p + 4) or 0
                return raw, raw & 3
            break
        p = (hdrw >> 8) & 0xFC
    return None


def _dstate(s):
    return {0: "D0", 1: "D1", 2: "D2"}.get(s, "D3")


def print_power_state(devpath):
    cfg = _cfg_read(devpath)
    if isinstance(cfg, OSError):
        print(f"{tag('POWER:')} {yellow(f'card config space unreadable ({cfg})')}")
        pm = None
    else:
        pm = _pmcsr_from_cfg(cfg)
        if pm is None:
            print(f"{tag('POWER:')} {yellow('card config space unreadable (no answer / no PM capability)')}")
        else:
            raw, s = pm
            ds = _dstate(s)
            dsc = green(ds) if ds == "D0" else red(ds) if ds == "D3" else yellow(ds)
            print(f"{tag('POWER:')} card PMCSR = {dsc} ({raw:#06x})")
    control = _read(os.path.join(devpath, "power", "control")) or "unknown"
    status = _read(os.path.join(devpath, "power", "runtime_status")) or "unknown"
    print(f"{tag('POWER:')} card power data: Linux runtime PM control={control} "
          f"runtime_status={status} (Linux sysfs; Windows CM_POWER_DATA Sx->Dx "
          "mapping has no direct kernel twin)")
    real = os.path.realpath(devpath)
    parent = os.path.dirname(real)
    pname = os.path.basename(parent)
    pbdf = None
    try:
        if ":" in pname and "." in pname:
            _d, rest = pname.split(":", 1)
            pbus, rest = rest.split(":", 1)
            pdev, pfn = rest.split(".", 1)
            pbdf = (int(pbus, 16), int(pdev, 16), int(pfn, 16))
    except ValueError:
        pbdf = None
    if pbdf is None:
        print(f"{tag('POWER:')} {yellow('root port: devnode has no parent - skipped')}")
    else:
        pcfg = _cfg_read(parent)
        ppm = None if isinstance(pcfg, OSError) else _pmcsr_from_cfg(pcfg)
        if ppm is None:
            print(f"{tag('POWER:')} {yellow(f'root port {pbdf[0]:02x}:{pbdf[1]:02x}.{pbdf[2]} PMCSR unreadable - skipped')}")
        else:
            raw, s = ppm
            if s == 3:
                print(f"{tag('POWER:')} root port {pbdf[0]:02x}:{pbdf[1]:02x}.{pbdf[2]} "
                      f"PMCSR = {red('D3')} ({raw:#06x}) -> {red('the platform _PR3/_OFF path is ENGAGED: PERST# asserted, slot rail off - the unlock cannot survive this state')}")
            else:
                ds = _dstate(s)
                dsc = green(ds) if ds == "D0" else yellow(ds)
                print(f"{tag('POWER:')} root port {pbdf[0]:02x}:{pbdf[1]:02x}.{pbdf[2]} "
                      f"PMCSR = {dsc} ({raw:#06x}) -> {green('rail intact (only D3cold of the port runs _OFF)')}")
    dpm = ""
    try:
        with open("/proc/driver/nvidia/params") as f:
            for ln in f:
                if ln.startswith("DynamicPowerManagement:"):
                    dpm = ln.split(":", 1)[1].strip()
                    break
    except OSError:
        pass
    if control in ("on", "auto"):
        verdict = ("runtime PM may park this card (D3cold clears the volatile "
                   "unlock)" if control == "auto" else
                   "runtime PM disabled for this device (unlock-retaining shape)")
    else:
        verdict = "unknown"
    vc = yellow(verdict) if control == "auto" else green(verdict) if control == "on" else yellow(verdict)
    print(f"{tag('POWER:')} RTD3 policy = {vc} (Linux power/control={control}"
          + (f", nvidia DynamicPowerManagement={dpm}" if dpm else "") + ")")


def usb4_config():
    root = "/sys/bus/thunderbolt/devices"
    try:
        ids = sorted(os.listdir(root))
    except OSError:
        print(f"{tag('USB4:')} {yellow('Linux Thunderbolt/USB4 subsystem absent (no /sys/bus/thunderbolt/devices)')}")
        return
    if not ids:
        print(f"{tag('USB4:')} {yellow('Linux Thunderbolt/USB4 subsystem present but no devices enumerated')}")
        return
    print(f"{tag('USB4:')} Linux Thunderbolt/USB4 devices enumerated ({yellow(str(len(ids)))})")
    for name in ids[:6]:
        print(f"{tag('USB4:')} node {cyan(name)}")
    print(f"{tag('USB4:')} {yellow('Linux has no Usb4HostRouter/Usb4DeviceRouter service split - blacklist the thunderbolt driver or unbind the tunnel driver to suppress the takeover reset (FAQ: USB4/Thunderbolt)')}")


TOOL_VERSION = "0.9.12"


# Pascal GP10x full-die geometry. widths[g] = TPC/GPC; sm_per_tpc is 1 on
# GeForce GP10x (128 CUDA cores/SM) and 2 on GP100/P100 (64 CUDA cores/SM).
# GP100 packs 5-bit TPC slots and 2-bit PES slots per GPC; its OPT_*_DISABLE_CP
# mirrors may be subsets of the main disable masks (15fa evidence:
# OPT_TPC_DISABLE_CP=0x04000018 vs OPT_TPC_DISABLE=0x04008438) and
# OPT_JTAGKEY_ACC_DIS (0x211f8) is R--4R read-only (L0 poison 0xbadf5040).
# Kept separate from the Turing+ die table because layout_desc/topology assume
# 2 SM/TPC and use different STATUS_OPT arrays.
PASCAL_DIES = [
    {"name": "GP100", "die_id": 0x130, "widths": (5,) * 6, "sm_per_tpc": 2,
     "cores_per_sm": 64, "tpc_slot_bits": 5, "pes_slot_bits": 2,
     "cp_mirror_subset": True, "surface_payload_always": True,
     "skip_readonly_jtagkey_shadow": True},
    {"name": "GP102", "die_id": 0x132, "widths": (5,) * 6, "sm_per_tpc": 1,
     "cores_per_sm": 128, "tpc_slot_bits": 5},
    {"name": "GP104", "die_id": 0x134, "widths": (5,) * 4, "sm_per_tpc": 1,
     "cores_per_sm": 128, "tpc_slot_bits": 5, "pes_slot_bits": 3,
     "cp_mirror_subset": True},
    {"name": "GP106", "die_id": 0x136, "widths": (5,) * 2, "sm_per_tpc": 1,
     "cores_per_sm": 128, "tpc_slot_bits": 5},
    # GP107/GP108 pack OPT_TPC_DISABLE/OPT_TPC_DEFECTIVE 3 bits per GPC
    # (gp107 dev_fuse.h: OPT_TPC_DISABLE_DATA[5:0], 2 GPCs x 3 TPCs; PR #653
    # light-scans: OPT_TPC_DISABLE=0x38 with only GPC1 off). The old fixed
    # 5-bit slot misdecoded those dies.
    {"name": "GP107", "die_id": 0x137, "widths": (3,) * 2, "sm_per_tpc": 1,
     "cores_per_sm": 128, "tpc_slot_bits": 3},
    {"name": "GP108", "die_id": 0x138, "widths": (3,), "sm_per_tpc": 1,
     "cores_per_sm": 128, "tpc_slot_bits": 3},
]

PASCAL_FUSE_BASE = 0x0002_1000
PASCAL_FUSE_END = 0x0002_1F54
PASCAL_FUSE_WRITE_ONLY = 0x0002_100C

# 704 NV_FUSE entries from docs/pascal-gp104-fuse-catalog.md (generated from
# the GP104 baseline: address|access|NV_FUSE name). The one write-only entry
# (0x2100c FUSEWDATA) is included for completeness and is never read.
PASCAL_FUSE_CATALOG = """00021000|RW-4R|NV_FUSE_FUSECTRL
00021004|RW-4R|NV_FUSE_FUSEADDR
00021008|R--4R|NV_FUSE_FUSERDATA
0002100c|-W-4R|NV_FUSE_FUSEWDATA
00021010|RW-4R|NV_FUSE_FUSETIME_RD1
00021014|RW-4R|NV_FUSE_FUSETIME_RD2
00021018|RW-4R|NV_FUSE_FUSETIME_PGM1
0002101c|RW-4R|NV_FUSE_FUSETIME_PGM2
00021028|RW-4R|NV_FUSE_PRIV2INTFC
00021040|RW-4R|NV_FUSE_EN_SW_OVERRIDE
00021050|R--4R|NV_FUSE_IFF_RECORD
00021054|RW-4R|NV_FUSE_FUSETIME_RD3
00021100|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C0_RD_SECURE
00021104|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C0_WR_SECURE
00021108|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C1_RD_SECURE
0002110c|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C1_WR_SECURE
00021110|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C2_RD_SECURE
00021114|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C2_WR_SECURE
00021118|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C3_RD_SECURE
0002111c|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C3_WR_SECURE
00021120|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C4_RD_SECURE
00021124|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C4_WR_SECURE
00021128|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C5_RD_SECURE
0002112c|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C5_WR_SECURE
00021130|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C6_RD_SECURE
00021134|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C6_WR_SECURE
00021138|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C7_RD_SECURE
0002113c|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C7_WR_SECURE
00021140|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C8_RD_SECURE
00021144|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C8_WR_SECURE
00021148|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C9_RD_SECURE
0002114c|RW-4R|NV_FUSE_OPT_SECURE_PMGR_I2C9_WR_SECURE
00021150|RW-4R|NV_FUSE_OPT_SECURE_PMGR_GPIO_RD_SECURE
00021154|RW-4R|NV_FUSE_OPT_SECURE_PMGR_GPIO_WR_SECURE
00021158|RW-4R|NV_FUSE_OPT_SECURE_PMGR_PWR_RD_SECURE
0002115c|RW-4R|NV_FUSE_OPT_SECURE_PMGR_PWR_WR_SECURE
00021160|RW-4R|NV_FUSE_OPT_SECURE_PMGR_ROM_RD_SECURE
00021164|RW-4R|NV_FUSE_OPT_SECURE_PMGR_ROM_WR_SECURE
00021168|RW-4R|NV_FUSE_OPT_SECURE_PMGR_SECURE_SCRATCH_RD_SECURE
0002116c|RW-4R|NV_FUSE_OPT_SECURE_PMGR_SECURE_SCRATCH_WR_SECURE
00021170|RW-4R|NV_FUSE_OPT_SECURE_PMU_RST_RD_SECURE
00021174|RW-4R|NV_FUSE_OPT_SECURE_PMU_RST_WR_SECURE
00021178|RW-4R|NV_FUSE_OPT_SECURE_PMU_HDCP_RD_SECURE
0002117c|RW-4R|NV_FUSE_OPT_SECURE_PMU_HDCP_WR_SECURE
00021180|RW-4R|NV_FUSE_OPT_SECURE_PMU_SECURE_SCRATCH_RD_SECURE
00021184|RW-4R|NV_FUSE_OPT_SECURE_PMU_SECURE_SCRATCH_WR_SECURE
00021188|RW-4R|NV_FUSE_OPT_SECURE_THERM_RD_SECURE
0002118c|RW-4R|NV_FUSE_OPT_SECURE_THERM_FANTACH_WR_SECURE
00021190|RW-4R|NV_FUSE_OPT_SECURE_FBPA_ECC_RD_SECURE
00021194|RW-4R|NV_FUSE_OPT_SECURE_FBPA_ECC_WR_SECURE
00021198|RW-4R|NV_FUSE_OPT_SECURE_MMU_PLM_WR_SECURE
0002119c|RW-4R|NV_FUSE_OPT_SECURE_THERM_I2CSLAVE_WR_SECURE
000211a0|RW-4R|NV_FUSE_OPT_SECURE_THERM_INTRUPT_WR_SECURE
000211a4|RW-4R|NV_FUSE_OPT_SECURE_THERM_ISM_WR_SECURE
000211a8|RW-4R|NV_FUSE_OPT_SECURE_THERM_PP_WR_SECURE
000211ac|RW-4R|NV_FUSE_OPT_SECURE_THERM_PWRGATE_0_WR_SECURE
000211b0|RW-4R|NV_FUSE_OPT_SECURE_THERM_PWRGATE_1_WR_SECURE
000211b4|RW-4R|NV_FUSE_OPT_SECURE_THERM_SLEEPCTL_WR_SECURE
000211b8|RW-4R|NV_FUSE_OPT_SECURE_GC6_BSI_RAM
000211bc|RW-4R|NV_FUSE_OPT_SECURE_THERM_SLOWDOWN_0_WR_SECURE
000211c0|RW-4R|NV_FUSE_OPT_SECURE_GC6_BSI_DEBUG
000211c4|RW-4R|NV_FUSE_OPT_SECURE_GC6_SCI_FAN
000211c8|RW-4R|NV_FUSE_OPT_SECURE_GC6_SCI_DEBUG
000211cc|RW-4R|NV_FUSE_OPT_SECURE_GC6_SCI_SYSTEM
000211d0|RW-4R|NV_FUSE_OPT_SECURE_THERM_SLOWDOWN_1_WR_SECURE
000211d4|RW-4R|NV_FUSE_OPT_SECURE_THERM_SMARTFAN_0_WR_SECURE
000211d8|RW-4R|NV_FUSE_OPT_SECURE_THERM_SMARTFAN_1_WR_SECURE
000211dc|RW-4R|NV_FUSE_OPT_SECURE_THERM_THERMAL_LOW_WR_SECURE
000211e0|RW-4R|NV_FUSE_OPT_SECURE_THERM_THERMAL_MED_HIGH_0_WR_SECURE
000211e4|RW-4R|NV_FUSE_OPT_SECURE_THERM_THERMAL_MED_HIGH_1_WR_SECURE
000211e8|RW-4R|NV_FUSE_OPT_SECURE_THERM_VIDCTRL_WR_SECURE
000211ec|RW-4R|NV_FUSE_OPT_SECURE_PMU_SPLIT_RAIL_WR_SECURE
000211f0|RW-4R|NV_FUSE_OPT_SECURE_GC6_SCI_PWR_SEQ
000211f4|RW-4R|NV_FUSE_OPT_SECURE_GC6_SCI_MAST_FSM
000211f8|R--4R|NV_FUSE_OPT_JTAGKEY_ACC_DIS
00021200|RW-4R|NV_FUSE_OPT_OPENGL_EN
00021204|RW-4R|NV_FUSE_OPT_MCHIP_EN
00021208|RW-4R|NV_FUSE_OPT_3D_CLASS_DIS
0002120c|RW-4R|NV_FUSE_OPT_MOBILE
00021210|RW-4R|NV_FUSE_OPT_PRIV_SFK_0
00021214|RW-4R|NV_FUSE_OPT_PRIV_SFK_1
00021218|RW-4R|NV_FUSE_OPT_SECURE_SEC_DEBUG_DIS
0002121c|RW-4R|NV_FUSE_OPT_PRIV_SFK_2
00021220|RW-4R|NV_FUSE_OPT_I2CS_WIDE_EN
00021224|RW-4R|NV_FUSE_OPT_DP_SPEED_SELECT
00021228|RW-4R|NV_FUSE_OPT_ECC_EN
0002122c|RW-4R|NV_FUSE_OPT_GPC_DISABLE_CP
00021230|RW-4R|NV_FUSE_OPT_TPC_DISABLE_CP
00021234|RW-4R|NV_FUSE_OPT_FBP_DISABLE_CP
00021238|RW-4R|NV_FUSE_OPT_PRIV_SFK_3
0002123c|RW-4R|NV_FUSE_OPT_SECURE_SCC_DIS
00021240|RW-4R|NV_FUSE_OPT_SECURE_HDCP_VPR_POLICY_WR_SECURE
00021244|RW-4R|NV_FUSE_OPT_SPLIT_RAIL_SD_CLAMP_BYPASS_FUSE
00021248|RW-4R|NV_FUSE_OPT_PCIE_LANE_DISABLE_CP
0002124c|RW-4R|NV_FUSE_OPT_DISPLAY_DISABLE_CP
00021250|RW-4R|NV_FUSE_OPT_DISABLE_GEN3_SPEED
00021254|RW-4R|NV_FUSE_OPT_FUSE_UCODE_ACR_HS_REV
00021258|RW-4R|NV_FUSE_OPT_FUSE_UCODE_UDE_REV
0002125c|RW-4R|NV_FUSE_OPT_VENDOR_CODE
00021260|RW-4R|NV_FUSE_OPT_FAB_CODE
00021264|RW-4R|NV_FUSE_OPT_LOT_CODE_0
00021268|RW-4R|NV_FUSE_OPT_LOT_CODE_1
0002126c|RW-4R|NV_FUSE_OPT_WAFER_ID
00021270|RW-4R|NV_FUSE_OPT_X_COORDINATE
00021274|RW-4R|NV_FUSE_OPT_Y_COORDINATE
00021278|RW-4R|NV_FUSE_OPT_OPS_RESERVED
0002127c|RW-4R|NV_FUSE_OPT_INT_TS_OTOB_EN
00021280|RW-4R|NV_FUSE_OPT_INT_TS_A
00021284|RW-4R|NV_FUSE_OPT_INT_TS_B
00021288|RW-4R|NV_FUSE_OPT_TS_CALIBRATE
0002128c|RW-4R|NV_FUSE_OPT_FUSE_DEVINIT_REV
00021290|RW-4R|NV_FUSE_OPT_INT_TS_VALID
00021294|RW-4R|NV_FUSE_OPT_I2CS_ADDR_SEL
00021298|RW-4R|NV_FUSE_OPT_PCIE_MAGIC_BITS_E
0002129c|RW-4R|NV_FUSE_OPT_PCIE_MAGIC_BITS_F
000212a0|RW-4R|NV_FUSE_OPT_FUSE_UCODE_ROM_FLASH_REV
000212a4|RW-4R|NV_FUSE_OPT_FUSE_UCODE_IFR_BOOT_REV
000212a8|RW-4R|NV_FUSE_OPT_DAC_CAL_VALID
000212ac|RW-4R|NV_FUSE_OPT_TMDS_VOLT_CTRL_CYA0
000212b0|RW-4R|NV_FUSE_OPT_TMDS_CAL_VALID
000212b4|RW-4R|NV_FUSE_OPT_FIB_REVISION_ID
000212b8|RW-4R|NV_FUSE_OPT_MASK_REVISION_ID
000212bc|RW-4R|NV_FUSE_OPT_MINOR_EXT_REVISION_ID
000212c0|RW-4R|NV_FUSE_OPT_FAB_ID
000212c4|RW-4R|NV_FUSE_OPT_ROP_L2_DISABLE
000212c8|RW-4R|NV_FUSE_OPT_CP_BIN
000212cc|RW-4R|NV_FUSE_OPT_FUSE_UCODE_NVDEC_REV
000212d0|RW-4R|NV_FUSE_OPT_DONE_MAP
000212d4|RW-4R|NV_FUSE_OPT_IDDQ
000212d8|RW-4R|NV_FUSE_OPT_SECURE_DISP_SECURE_SCRATCH_RD_SECURE
000212dc|RW-4R|NV_FUSE_OPT_PFG
000212e0|RW-4R|NV_FUSE_OPT_SECURE_SCANDEBUG_ACCESS_DISABLE
000212e4|RW-4R|NV_FUSE_OPT_ROP_L2_DISABLE_CP
000212e8|RW-4R|NV_FUSE_OPT_XTAL16X_AUTO_ENABLE
000212ec|RW-4R|NV_FUSE_OPT_PRIV_PDK_KEY_0
000212f0|RW-4R|NV_FUSE_OPT_PRIV_PDK_KEY_1
000212f4|RW-4R|NV_FUSE_OPT_PRIV_PDK_KEY_2
000212f8|RW-4R|NV_FUSE_OPT_PRIV_PDK_KEY_3
000212fc|RW-4R|NV_FUSE_OPT_HDCP_EN
00021300|RW-4R|NV_FUSE_OPT_HDCP_TMDSAB_INTERNAL_LCD
00021304|RW-4R|NV_FUSE_OPT_HDCP_TMDSC_INTERNAL_LCD
00021308|RW-4R|NV_FUSE_OPT_HDCP_TMDSD_INTERNAL_LCD
0002130c|RW-4R|NV_FUSE_OPT_HDCP_TMDSE_INTERNAL_LCD
00021310|RW-4R|NV_FUSE_OPT_HDCP_TMDSF_INTERNAL_LCD
00021318|RW-4R|NV_FUSE_OPT_HDMI_DISABLE
0002131c|RW-4R|NV_FUSE_OPT_SECURE_DISP_SECURE_SCRATCH_WR_SECURE
00021320|RW-4R|NV_FUSE_OPT_SECURE_HDCP22_CTRL_RD_SECURE
00021324|RW-4R|NV_FUSE_OPT_PRIVKEY_ACC_DIS
00021328|RW-4R|NV_FUSE_OPT_FB_CONFIG
0002132c|RW-4R|NV_FUSE_OPT_SAMPLE_BIN
00021330|RW-4R|NV_FUSE_OPT_SAMPLE_TYPE
00021334|RW-4R|NV_FUSE_OPT_SECURE_PRI_SEQUENCER_RD_SECURE
00021338|RW-4R|NV_FUSE_OPT_SECURE_PRI_SEQUENCER_WR_SECURE
0002133c|RW-4R|NV_FUSE_OPT_SUBREVISION
00021340|RW-4R|NV_FUSE_OPT_MEMORY_LOCKED_ENABLED
00021344|RW-4R|NV_FUSE_OPT_PRIV_PDI_0
00021348|RW-4R|NV_FUSE_OPT_PRIV_PDI_1
0002134c|RW-4R|NV_FUSE_OPT_HDA_DP_MULTI_STREAM_DISABLE
00021350|RW-4R|NV_FUSE_OPT_GPC_DISABLE
00021354|RW-4R|NV_FUSE_OPT_TPC_DISABLE
00021358|RW-4R|NV_FUSE_OPT_THERM_SHUTDOWN_LATCH
0002135c|RW-4R|NV_FUSE_OPT_ZCULL_DISABLE
00021360|RW-4R|NV_FUSE_OPT_PRIV_KEK_0
00021364|RW-4R|NV_FUSE_OPT_FBP_DISABLE
00021368|RW-4R|NV_FUSE_OPT_FBPA_DISABLE
0002136c|RW-4R|NV_FUSE_OPT_FBIO_DISABLE
00021370|RW-4R|NV_FUSE_OPT_FBIO_SHIFT
00021374|RW-4R|NV_FUSE_OPT_PRIV_KEK_1
00021378|RW-4R|NV_FUSE_OPT_NVDEC_DISABLE
0002137c|RW-4R|NV_FUSE_OPT_DISPLAY_DISABLE
00021384|RW-4R|NV_FUSE_OPT_RAM_SVOP_DP
00021388|RW-4R|NV_FUSE_OPT_RAM_SVOP_PDP
0002138c|RW-4R|NV_FUSE_OPT_RAM_SVOP_REG
00021390|RW-4R|NV_FUSE_OPT_RAM_SVOP_SP
00021394|RW-4R|NV_FUSE_OPT_PCIE_LANE_DISABLE
00021398|RW-4R|NV_FUSE_OPT_SPARE_FS
0002139c|RW-4R|NV_FUSE_OPT_PRIV_KEK_2
000213a0|RW-4R|NV_FUSE_OPT_PRIV_KEK_3
000213a4|RW-4R|NV_FUSE_OPT_PRIV_SBK_0
000213a8|RW-4R|NV_FUSE_OPT_PRIV_SBK_1
000213ac|RW-4R|NV_FUSE_OPT_PRIV_SBK_2
000213b0|RW-4R|NV_FUSE_OPT_PRIV_SBK_3
000213b4|RW-4R|NV_FUSE_OPT_PRIV_ENDORSEMENT_KEY_0
000213b8|RW-4R|NV_FUSE_OPT_PRIV_ENDORSEMENT_KEY_1
000213bc|RW-4R|NV_FUSE_OPT_PRIV_ENDORSEMENT_KEY_2
000213c0|RW-4R|NV_FUSE_OPT_PRIV_ENDORSEMENT_KEY_3
000213c4|RW-4R|NV_FUSE_OPT_PRIV_ENDORSEMENT_KEY_4
000213c8|RW-4R|NV_FUSE_OPT_PRIV_ENDORSEMENT_KEY_5
000213cc|RW-4R|NV_FUSE_OPT_PRIV_ENDORSEMENT_KEY_6
000213d0|RW-4R|NV_FUSE_OPT_PRIV_ENDORSEMENT_KEY_7
000213d4|RW-4R|NV_FUSE_OPT_SECURE_FUSE_KEY_RD_SECURE
000213dc|RW-4R|NV_FUSE_OPT_SECURE_SE_CONTROL_SECURE
000213e0|RW-4R|NV_FUSE_OPT_TSOSC_CAL0
000213e4|RW-4R|NV_FUSE_OPT_TSOSC_CAL1
000213e8|RW-4R|NV_FUSE_OPT_TSOSC_CAL2
000213ec|RW-4R|NV_FUSE_OPT_TSOSC_CAL_FT_TEMP
000213f0|RW-4R|NV_FUSE_OPT_FEATURE_FUSES_OVERRIDE_DISABLE
000213f4|RW-4R|NV_FUSE_OPT_INTERNAL_SKU
000213f8|RW-4R|NV_FUSE_OPT_ROM_DRV_STR
000213fc|RW-4R|NV_FUSE_OPT_SECURE_PFB_AMAP_WR_SECURE
00021400|RW-4R|NV_FUSE_OPT_SECURE_PFB_CYA_WR_SECURE
00021404|RW-4R|NV_FUSE_OPT_SECURE_PFB_NISO_SCRUB_RD_SECURE
00021408|RW-4R|NV_FUSE_OPT_SECURE_PFB_NISO_SCRUB_WR_SECURE
0002140c|RW-4R|NV_FUSE_OPT_SECURE_PFB_HSHUB_CYA_WR_SECURE
00021410|RW-4R|NV_FUSE_OPT_BSI2PMU_SECURE_TAG
00021414|RW-4R|NV_FUSE_OPT_NVENC_DISABLE
00021418|RW-4R|NV_FUSE_OPT_DISP_HEAD_DISABLE
0002141c|RW-4R|NV_FUSE_OPT_SECURE_UPSTREAM_CRC_ACCESS_WR_SECURE
00021420|RW-4R|NV_FUSE_OPT_SECURE_UPSTREAM_WBOR_HDCP_WR_SECURE
00021424|RW-4R|NV_FUSE_OPT_SECURE_WBOR0_HDCP_WR_SECURE
00021428|RW-4R|NV_FUSE_OPT_SECURE_PFB_HSHUB_DBG_WR_SECURE
0002142c|RW-4R|NV_FUSE_OPT_GPC2CLK_CAP
00021430|RW-4R|NV_FUSE_OPT_RAM_SVOP_SMPDP
00021434|RW-4R|NV_FUSE_OPT_PRIV_SEC_EN
00021438|RW-4R|NV_FUSE_OPT_SECURE_PFB_HSHUB_MSCG_WR_SECURE
0002143c|RW-4R|NV_FUSE_OPT_SECURE_PFB_HSHUB_PERF_WR_SECURE
00021440|RW-4R|NV_FUSE_OPT_SECURE_PFB_HSHUB_LTC_CFG_WR_SECURE
00021444|RW-4R|NV_FUSE_OPT_SECURE_PFB_HSHUB_NVL_CFG_WR_SECURE
00021448|RW-4R|NV_FUSE_OPT_SECURE_XBAR_CYA_WR_SECURE
0002144c|RW-4R|NV_FUSE_OPT_SECURE_XBAR_PM_WR_SECURE
00021450|RW-4R|NV_FUSE_OPT_DISP_HEAD_DISABLE_CP
00021454|RW-4R|NV_FUSE_OPT_FBPA_DISABLE_CP
00021458|RW-4R|NV_FUSE_OPT_NVDEC_DISABLE_CP
0002145c|RW-4R|NV_FUSE_OPT_NVENC_DISABLE_CP
00021460|RW-4R|NV_FUSE_OPT_FBIO_DISABLE_CP
00021464|RW-4R|NV_FUSE_OPT_SECURE_PLTS_CBC_WR_SECURE
00021468|RW-4R|NV_FUSE_OPT_SECURE_WBOR1_HDCP_WR_SECURE
0002146c|RW-4R|NV_FUSE_OPT_SECURE_HDCP22_SECRET_WR_SECURE
00021470|RW-4R|NV_FUSE_OPT_SECURE_PLTS_VPR_LEAKAGE_WR_SECURE
00021474|RW-4R|NV_FUSE_OPT_SECURE_PLTS_DSTG_WR_SECURE
00021478|RW-4R|NV_FUSE_OPT_SECURE_PLTS_CYA_ECC_WR_SECURE
0002147c|RW-4R|NV_FUSE_OPT_SECURE_PLTS_CYA_WR_SECURE
00021480|RW-4R|NV_FUSE_OPT_SECURE_PLTS_TSTG_WR_SECURE
00021484|RW-4R|NV_FUSE_OPT_SECURE_PLTS_CGATE_WR_SECURE
00021488|RW-4R|NV_FUSE_OPT_SECURE_FUSE_WDATA_RD_SECURE
0002148c|RW-4R|NV_FUSE_OPT_SECURE_FUSE_WDATA_WR_SECURE
00021490|RW-4R|NV_FUSE_OPT_SECURE_HDCP22_SECRET_RD_SECURE
00021494|RW-4R|NV_FUSE_OPT_SECURE_RAMCHAIN_CMD_WR_SECURE
00021498|RW-4R|NV_FUSE_OPT_PCIE_MAGIC_BITS_G
0002149c|RW-4R|NV_FUSE_OPT_HALF_FBPA_ENABLE
000214a0|RW-4R|NV_FUSE_OPT_SPEEDO_REV
000214a4|RW-4R|NV_FUSE_OPT_IDDQ_REV
000214a8|RW-4R|NV_FUSE_OPT_SPEEDO0
000214ac|RW-4R|NV_FUSE_OPT_SPEEDO1
000214b0|RW-4R|NV_FUSE_OPT_SPEEDO2
000214b4|RW-4R|NV_FUSE_OPT_FT_REV
000214b8|RW-4R|NV_FUSE_OPT_CP_REV
000214bc|RW-4R|NV_FUSE_OPT_SLT_REV
000214c0|RW-4R|NV_FUSE_OPT_TS_TC
000214c8|RW-4R|NV_FUSE_OPT_DP_DISABLE_PG
000214d0|RW-4R|NV_FUSE_OPT_MAJOR_REVISION_ID
000214d4|RW-4R|NV_FUSE_OPT_MINOR_REVISION_ID
000214d8|RW-4R|NV_FUSE_OPT_PCIE_DEVIDA
000214dc|RW-4R|NV_FUSE_OPT_CUST_ATE_REV
000214e4|RW-4R|NV_FUSE_OPT_DISP_MST_CLONE_ENABLE
000214e8|RW-4R|NV_FUSE_OPT_SPLIT_RAIL_OVERT_BYPASS_FUSE
000214f0|RW-4R|NV_FUSE_OPT_NNE_ID
000214f4|RW-4R|NV_FUSE_OPT_FT_DONE
000214f8|RW-4R|NV_FUSE_OPT_NVS_EN
000214fc|RW-4R|NV_FUSE_OPT_SEC_DISABLE
00021500|RW-4R|NV_FUSE_OPT_VP8_VP9_DISABLE
00021510|RW-4R|NV_FUSE_OPT_VGX_EN
00021518|RW-4R|NV_FUSE_OPT_PCIE_MAGIC_BITS_B
0002151c|RW-4R|NV_FUSE_OPT_PCIE_MAGIC_BITS_C
00021520|RW-4R|NV_FUSE_OPT_PCIE_MAGIC_BITS_D
00021524|RW-4R|NV_FUSE_OPT_PEX_PLL_EN_TERM100
00021528|RW-4R|NV_FUSE_OPT_3GIO_PADCFG_LUT_ADR_R1_1
0002152c|RW-4R|NV_FUSE_OPT_3GIO_PADCFG_LUT_ADR_R1_0
00021530|RW-4R|NV_FUSE_OPT_3GIO_PADCFG_LUT_ADR_R2_1
00021534|RW-4R|NV_FUSE_OPT_3GIO_PADCFG_LUT_ADR_R2_0
00021538|RW-4R|NV_FUSE_OPT_XP_DFE_ENABLE_CTRL
0002153c|RW-4R|NV_FUSE_OPT_3GIO_PADCFG_LUT_ADR_R3_0
00021540|RW-4R|NV_FUSE_OPT_XP_DC_GAIN_ADAPTIVE_CTRL
00021544|RW-4R|NV_FUSE_OPT_3GIO_PADCFG_LUT_ADR_R3_1
00021548|RW-4R|NV_FUSE_OPT_XP_DYNAMIC_EQ_TRAINING_CTRL
0002154c|RW-4R|NV_FUSE_OPT_GC6_NVVDD_OK_THRESHOLD
00021550|RW-4R|NV_FUSE_OPT_BAR1_SIZE
00021554|RW-4R|NV_FUSE_OPT_FB_32B_EN
00021558|RW-4R|NV_FUSE_OPT_PCIE_MAGIC_BITS_A
0002155c|RW-4R|NV_FUSE_OPT_CP1_DVS_COMPLETE
00021560|RW-4R|NV_FUSE_OPT_CP2_DVS_COMPLETE
00021568|RW-4R|NV_FUSE_OPT_GC6_ISLAND_DISABLE
0002156c|RW-4R|NV_FUSE_OPT_PCIE_DEVIDB
00021570|RW-4R|NV_FUSE_OPT_CP1_COMPLETE
00021574|RW-4R|NV_FUSE_OPT_CP2_COMPLETE
00021578|RW-4R|NV_FUSE_OPT_IDDQ_CP
0002157c|RW-4R|NV_FUSE_OPT_PCIE_BOOT_GEN23_DISABLE
00021580|RW-4R|NV_FUSE_OPT_PCIE_BOOT_GEN3_DISABLE
00021584|RW-4R|NV_FUSE_OPT_DEVID_SW_OVERRIDE_DIS
00021588|RW-4R|NV_FUSE_OPT_ATE_VMIN
0002158c|RW-4R|NV_FUSE_OPT_LTSSM_FAILSAFE_TIMEOUT_DIS
00021590|RW-4R|NV_FUSE_OPT_FUSE_UCODE_REV
00021594|RW-4R|NV_FUSE_OPT_ASSR_STICKY_DISABLE
00021598|RW-4R|NV_FUSE_OPT_PMU_SECURED
0002159c|RW-4R|NV_FUSE_OPT_SHF_SPEED_SELECT
000215a0|RW-4R|NV_FUSE_OPT_SECURE_BA_RD_SECURE
000215a4|RW-4R|NV_FUSE_OPT_SECURE_BA_WR_SECURE
000215a8|RW-4R|NV_FUSE_OPT_SECURE_FUSE_OPT_RD_SECURE
000215b0|RW-4R|NV_FUSE_OPT_SECURE_FUSE_CTRL_RD_SECURE
000215b4|RW-4R|NV_FUSE_OPT_SECURE_FUSE_CTRL_WR_SECURE
000215b8|RW-4R|NV_FUSE_OPT_SECURE_FUSE_IDDQINFO_RD_SECURE
000215c0|RW-4R|NV_FUSE_OPT_RESET_DELAY_DISABLE
000215c4|RW-4R|NV_FUSE_OPT_GPC_DEFECTIVE
000215c8|RW-4R|NV_FUSE_OPT_TPC_DEFECTIVE
000215cc|RW-4R|NV_FUSE_OPT_FBP_DEFECTIVE
000215d0|RW-4R|NV_FUSE_OPT_FBPA_DEFECTIVE
000215d4|RW-4R|NV_FUSE_OPT_FBIO_DEFECTIVE
000215d8|RW-4R|NV_FUSE_OPT_DISPLAY_DEFECTIVE
000215dc|RW-4R|NV_FUSE_OPT_NVENC_DEFECTIVE
000215e0|RW-4R|NV_FUSE_OPT_NVDEC_DEFECTIVE
000215e4|RW-4R|NV_FUSE_OPT_PCIE_LANE_DEFECTIVE
000215e8|RW-4R|NV_FUSE_OPT_ROP_L2_DEFECTIVE
000215ec|RW-4R|NV_FUSE_OPT_WPR_ENABLED
000215f8|RW-4R|NV_FUSE_OPT_SECURE_DECODE_TRAP_RD_SECURE
000215fc|RW-4R|NV_FUSE_OPT_SECURE_DECODE_TRAP_WR_SECURE
00021600|RW-4R|NV_FUSE_OPT_SECURE_RING_PRIV_LEVEL_RD_SECURE
00021604|RW-4R|NV_FUSE_OPT_SECURE_RING_PRIV_LEVEL_WR_SECURE
00021608|RW-4R|NV_FUSE_OPT_SECURE_RING_PROTECTION_RD_SECURE
0002160c|RW-4R|NV_FUSE_OPT_SECURE_RING_PROTECTION_WR_SECURE
00021610|RW-4R|NV_FUSE_OPT_NVENC_THROTTLE
00021614|RW-4R|NV_FUSE_OPT_SECURE_FBPA_MEM_RD_SECURE
00021618|RW-4R|NV_FUSE_OPT_SECURE_FBPA_MEM_WR_SECURE
0002161c|RW-4R|NV_FUSE_OPT_SECURE_FBIO_RD_SECURE
00021620|RW-4R|NV_FUSE_OPT_SECURE_FBIO_WR_SECURE
0002162c|RW-4R|NV_FUSE_OPT_SECURE_DECODE_TRAP_PL_CHECKING_TRAP_SECURE_OFFSET
00021630|RW-4R|NV_FUSE_OPT_SECURE_FUSE_SPEEDOINFO_RD_SECURE
00021634|RW-4R|NV_FUSE_OPT_REFURBISHED
00021638|RW-4R|NV_FUSE_OPT_SECURE_JTAG_SECUREID_VALID
0002163c|RW-4R|NV_FUSE_OPT_SECURE_SECENGINE_DEBUG_DIS
00021640|RW-4R|NV_FUSE_OPT_SECURE_PMU_DEBUG_DIS
00021644|RW-4R|NV_FUSE_OPT_SECURE_NVDEC_DEBUG_DIS
00021648|RW-4R|NV_FUSE_OPT_SECURE_AUDIO_DEBUG_DIS
0002164c|RW-4R|NV_FUSE_OPT_ADC_CAL_FUSE_REV
00021650|RW-4R|NV_FUSE_OPT_ADC_CAL_GPC0
00021654|RW-4R|NV_FUSE_OPT_ADC_CAL_GPC1_DELTA
00021658|RW-4R|NV_FUSE_OPT_ADC_CAL_GPC2_DELTA
0002165c|RW-4R|NV_FUSE_OPT_ADC_CAL_GPC3_DELTA
00021660|RW-4R|NV_FUSE_OPT_ADC_CAL_GPC4_DELTA
00021664|RW-4R|NV_FUSE_OPT_ADC_CAL_GPC5_DELTA
00021668|RW-4R|NV_FUSE_OPT_ADC_CAL_SHARED_DELTA
0002166c|RW-4R|NV_FUSE_OPT_ADC_CAL_SRAM_DELTA
00021674|RW-4R|NV_FUSE_OPT_SECURE_UTILSCLK_PRIV_SECURE_WR_SECURE
00021678|RW-4R|NV_FUSE_OPT_SECURE_CLOCKS_POISON_PILL_WR_SECURE
0002167c|RW-4R|NV_FUSE_OPT_VPR_ENABLED
00021680|RW-4R|NV_FUSE_OPT_SECURE_HDCP22_CTRL_WR_SECURE
00021684|RW-4R|NV_FUSE_OPT_NVLINK_DISABLE
00021688|RW-4R|NV_FUSE_OPT_NVLINK_DISABLE_CP
0002168c|RW-4R|NV_FUSE_OPT_NVLINK_DEFECTIVE
00021690|RW-4R|NV_FUSE_OPT_PES_DISABLE
00021694|RW-4R|NV_FUSE_OPT_PES_DISABLE_CP
00021698|RW-4R|NV_FUSE_OPT_PES_DEFECTIVE
0002169c|RW-4R|NV_FUSE_OPT_RAM_RTSEL_TSMCSP
000216a0|RW-4R|NV_FUSE_OPT_RAM_WTSEL_TSMCSP
000216a4|RW-4R|NV_FUSE_OPT_RAM_RTSEL_TSMCPDP
000216a8|RW-4R|NV_FUSE_OPT_RAM_MTSEL_TSMCPDP
000216ac|RW-4R|NV_FUSE_OPT_RAM_WTSEL_TSMCPDP
000216b0|RW-4R|NV_FUSE_OPT_RAM_RCT_TSMCDP
000216b4|RW-4R|NV_FUSE_OPT_RAM_WCT_TSMCDP
000216b8|RW-4R|NV_FUSE_OPT_RAM_KP_TSMCDP
000217e8|RWE4R|NV_FUSE_KEY_PRIV_LEVEL_MASK
000217ec|RWE4R|NV_FUSE_SPEEDOINFO_PRIV_LEVEL_MASK
000217f0|RWE4R|NV_FUSE_IDDQINFO_PRIV_LEVEL_MASK
000217f4|RWE4R|NV_FUSE_WDATA_PRIV_LEVEL_MASK
000217f8|RWE4R|NV_FUSE_CTRL_PRIV_LEVEL_MASK
000217fc|RWE4R|NV_FUSE_OPT_PRIV_LEVEL_MASK
00021800|RWI4R|NV_FUSE_CTRL_OPT_HALF_FBPA
00021804|RWI4R|NV_FUSE_CTRL_OPT_DISPLAY
00021808|RWI4R|NV_FUSE_CTRL_OPT_DISP_HEAD
0002180c|RWI4R|NV_FUSE_CTRL_OPT_FBIO_SHIFT
00021810|RWI4R|NV_FUSE_CTRL_OPT_FBIO_SHIFT_OVERRIDE
00021814|RWI4R|NV_FUSE_CTRL_OPT_FBIO
00021818|RWI4R|NV_FUSE_CTRL_OPT_FBPA
0002181c|RWI4R|NV_FUSE_CTRL_OPT_GPC
00021824|RWI4R|NV_FUSE_CTRL_OPT_NVDEC
00021828|RWI4R|NV_FUSE_CTRL_OPT_SEC
0002182c|RWI4R|NV_FUSE_CTRL_OPT_PCIE_LANE
00021830|RWI4R|NV_FUSE_CTRL_OPT_SPARE_FS
00021834|RWI4R|NV_FUSE_CTRL_OPT_FB_CONFIG
00021838|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(0)
0002183c|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(1)
00021840|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(2)
00021844|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(3)
00021848|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(4)
0002184c|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(5)
00021850|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(6)
00021854|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(7)
00021858|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(8)
0002185c|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(9)
00021860|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(10)
00021864|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(11)
00021868|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(12)
0002186c|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(13)
00021870|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(14)
00021874|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(15)
00021878|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(16)
0002187c|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(17)
00021880|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(18)
00021884|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(19)
00021888|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(20)
0002188c|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(21)
00021890|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(22)
00021894|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(23)
00021898|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(24)
0002189c|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(25)
000218a0|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(26)
000218a4|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(27)
000218a8|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(28)
000218ac|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(29)
000218b0|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(30)
000218b4|RWI4A|NV_FUSE_CTRL_OPT_TPC_GPC(31)
000218b8|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(0)
000218bc|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(1)
000218c0|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(2)
000218c4|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(3)
000218c8|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(4)
000218cc|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(5)
000218d0|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(6)
000218d4|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(7)
000218d8|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(8)
000218dc|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(9)
000218e0|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(10)
000218e4|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(11)
000218e8|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(12)
000218ec|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(13)
000218f0|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(14)
000218f4|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(15)
000218f8|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(16)
000218fc|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(17)
00021900|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(18)
00021904|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(19)
00021908|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(20)
0002190c|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(21)
00021910|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(22)
00021914|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(23)
00021918|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(24)
0002191c|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(25)
00021920|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(26)
00021924|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(27)
00021928|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(28)
0002192c|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(29)
00021930|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(30)
00021934|RWI4A|NV_FUSE_CTRL_OPT_ZCULL_GPC(31)
00021938|RWI4R|NV_FUSE_CTRL_OPT_FBP
0002193c|RWI4R|NV_FUSE_CTRL_OPT_RAM_SVOP_DP
00021940|RWI4R|NV_FUSE_CTRL_OPT_RAM_SVOP_DP_OVERRIDE
00021944|RWI4R|NV_FUSE_CTRL_OPT_RAM_SVOP_PDP
00021948|RWI4R|NV_FUSE_CTRL_OPT_RAM_SVOP_PDP_OVERRIDE
0002194c|RWI4R|NV_FUSE_CTRL_OPT_RAM_SVOP_REG
00021950|RWI4R|NV_FUSE_CTRL_OPT_RAM_SVOP_REG_OVERRIDE
00021954|RWI4R|NV_FUSE_CTRL_OPT_RAM_SVOP_SP
00021958|RWI4R|NV_FUSE_CTRL_OPT_RAM_SVOP_SP_OVERRIDE
0002195c|RWI4R|NV_FUSE_CTRL_OPT_RAM_SVOP_SMPDP
00021960|RWI4R|NV_FUSE_CTRL_OPT_RAM_SVOP_SMPDP_OVERRIDE
00021968|RWI4R|NV_FUSE_CTRL_OPT_NVENC
0002196c|RWI4R|NV_FUSE_CTRL_OPT_GC6_ISLAND
00021970|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(0)
00021974|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(1)
00021978|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(2)
0002197c|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(3)
00021980|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(4)
00021984|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(5)
00021988|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(6)
0002198c|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(7)
00021990|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(8)
00021994|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(9)
00021998|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(10)
0002199c|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(11)
000219a0|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(12)
000219a4|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(13)
000219a8|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(14)
000219ac|RWI4A|NV_FUSE_CTRL_OPT_ROP_L2_FBP(15)
000219b0|RWI4R|NV_FUSE_CTRL_OPT_TMDS_VOLT_CTRL_CYA0
000219b4|RWI4R|NV_FUSE_CTRL_OPT_TMDS_VOLT_CTRL_CYA0_OVERRIDE
000219b8|RWI4R|NV_FUSE_CTRL_OPT_NVLINK
000219bc|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(0)
000219c0|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(1)
000219c4|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(2)
000219c8|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(3)
000219cc|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(4)
000219d0|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(5)
000219d4|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(6)
000219d8|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(7)
000219dc|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(8)
000219e0|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(9)
000219e4|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(10)
000219e8|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(11)
000219ec|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(12)
000219f0|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(13)
000219f4|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(14)
000219f8|RWI4A|NV_FUSE_CTRL_OPT_PES_GPC(15)
000219fc|RWI4R|NV_FUSE_CTRL_OPT_RAM_RTSEL_TSMCSP
00021a00|RWI4R|NV_FUSE_CTRL_OPT_RAM_RTSEL_TSMCSP_OVERRIDE
00021a04|RWI4R|NV_FUSE_CTRL_OPT_RAM_WTSEL_TSMCSP
00021a08|RWI4R|NV_FUSE_CTRL_OPT_RAM_WTSEL_TSMCSP_OVERRIDE
00021a0c|RWI4R|NV_FUSE_CTRL_OPT_RAM_RTSEL_TSMCPDP
00021a10|RWI4R|NV_FUSE_CTRL_OPT_RAM_RTSEL_TSMCPDP_OVERRIDE
00021a14|RWI4R|NV_FUSE_CTRL_OPT_RAM_MTSEL_TSMCPDP
00021a18|RWI4R|NV_FUSE_CTRL_OPT_RAM_MTSEL_TSMCPDP_OVERRIDE
00021a1c|RWI4R|NV_FUSE_CTRL_OPT_RAM_WTSEL_TSMCPDP
00021a20|RWI4R|NV_FUSE_CTRL_OPT_RAM_WTSEL_TSMCPDP_OVERRIDE
00021a24|RWI4R|NV_FUSE_CTRL_OPT_RAM_RCT_TSMCDP
00021a28|RWI4R|NV_FUSE_CTRL_OPT_RAM_RCT_TSMCDP_OVERRIDE
00021a2c|RWI4R|NV_FUSE_CTRL_OPT_RAM_WCT_TSMCDP
00021a30|RWI4R|NV_FUSE_CTRL_OPT_RAM_WCT_TSMCDP_OVERRIDE
00021a34|RWI4R|NV_FUSE_CTRL_OPT_RAM_KP_TSMCDP
00021a38|RWI4R|NV_FUSE_CTRL_OPT_RAM_KP_TSMCDP_OVERRIDE
00021c00|R-I4R|NV_FUSE_STATUS_OPT_HALF_FBPA
00021c04|R-I4R|NV_FUSE_STATUS_OPT_DISPLAY
00021c08|R-I4R|NV_FUSE_STATUS_OPT_DISP_HEAD
00021c0c|R-I4R|NV_FUSE_STATUS_OPT_FBIO_SHIFT
00021c14|R-I4R|NV_FUSE_STATUS_OPT_FBIO
00021c18|R-I4R|NV_FUSE_STATUS_OPT_FBPA
00021c1c|R-I4R|NV_FUSE_STATUS_OPT_GPC
00021c24|R-I4R|NV_FUSE_STATUS_OPT_NVDEC
00021c28|R-I4R|NV_FUSE_STATUS_OPT_SEC
00021c2c|R-I4R|NV_FUSE_STATUS_OPT_PCIE_LANE
00021c30|R-I4R|NV_FUSE_STATUS_OPT_SPARE_FS
00021c34|R-I4R|NV_FUSE_STATUS_OPT_FB_CONFIG
00021c38|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(0)
00021c3c|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(1)
00021c40|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(2)
00021c44|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(3)
00021c48|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(4)
00021c4c|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(5)
00021c50|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(6)
00021c54|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(7)
00021c58|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(8)
00021c5c|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(9)
00021c60|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(10)
00021c64|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(11)
00021c68|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(12)
00021c6c|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(13)
00021c70|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(14)
00021c74|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(15)
00021c78|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(16)
00021c7c|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(17)
00021c80|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(18)
00021c84|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(19)
00021c88|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(20)
00021c8c|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(21)
00021c90|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(22)
00021c94|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(23)
00021c98|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(24)
00021c9c|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(25)
00021ca0|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(26)
00021ca4|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(27)
00021ca8|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(28)
00021cac|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(29)
00021cb0|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(30)
00021cb4|R-I4A|NV_FUSE_STATUS_OPT_TPC_GPC(31)
00021cb8|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(0)
00021cbc|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(1)
00021cc0|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(2)
00021cc4|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(3)
00021cc8|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(4)
00021ccc|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(5)
00021cd0|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(6)
00021cd4|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(7)
00021cd8|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(8)
00021cdc|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(9)
00021ce0|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(10)
00021ce4|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(11)
00021ce8|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(12)
00021cec|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(13)
00021cf0|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(14)
00021cf4|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(15)
00021cf8|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(16)
00021cfc|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(17)
00021d00|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(18)
00021d04|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(19)
00021d08|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(20)
00021d0c|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(21)
00021d10|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(22)
00021d14|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(23)
00021d18|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(24)
00021d1c|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(25)
00021d20|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(26)
00021d24|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(27)
00021d28|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(28)
00021d2c|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(29)
00021d30|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(30)
00021d34|R-I4A|NV_FUSE_STATUS_OPT_ZCULL_GPC(31)
00021d38|R-I4R|NV_FUSE_STATUS_OPT_FBP
00021d3c|R-I4R|NV_FUSE_STATUS_OPT_RAM_SVOP_DP
00021d44|R-I4R|NV_FUSE_STATUS_OPT_RAM_SVOP_PDP
00021d4c|R-I4R|NV_FUSE_STATUS_OPT_RAM_SVOP_REG
00021d54|R-I4R|NV_FUSE_STATUS_OPT_RAM_SVOP_SP
00021d5c|R-I4R|NV_FUSE_STATUS_OPT_RAM_SVOP_SMPDP
00021d68|R-I4R|NV_FUSE_STATUS_OPT_NVENC
00021d6c|R-I4R|NV_FUSE_STATUS_OPT_GC6_ISLAND
00021d70|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(0)
00021d74|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(1)
00021d78|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(2)
00021d7c|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(3)
00021d80|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(4)
00021d84|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(5)
00021d88|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(6)
00021d8c|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(7)
00021d90|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(8)
00021d94|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(9)
00021d98|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(10)
00021d9c|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(11)
00021da0|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(12)
00021da4|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(13)
00021da8|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(14)
00021dac|R-I4A|NV_FUSE_STATUS_OPT_ROP_L2_FBP(15)
00021db0|R-I4R|NV_FUSE_STATUS_OPT_TMDS_VOLT_CTRL_CYA0
00021db8|R-I4R|NV_FUSE_STATUS_OPT_NVLINK
00021dbc|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(0)
00021dc0|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(1)
00021dc4|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(2)
00021dc8|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(3)
00021dcc|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(4)
00021dd0|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(5)
00021dd4|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(6)
00021dd8|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(7)
00021ddc|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(8)
00021de0|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(9)
00021de4|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(10)
00021de8|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(11)
00021dec|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(12)
00021df0|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(13)
00021df4|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(14)
00021df8|R-I4A|NV_FUSE_STATUS_OPT_PES_GPC(15)
00021dfc|R-I4R|NV_FUSE_STATUS_OPT_RAM_RTSEL_TSMCSP
00021e04|R-I4R|NV_FUSE_STATUS_OPT_RAM_WTSEL_TSMCSP
00021e0c|R-I4R|NV_FUSE_STATUS_OPT_RAM_RTSEL_TSMCPDP
00021e14|R-I4R|NV_FUSE_STATUS_OPT_RAM_MTSEL_TSMCPDP
00021e1c|R-I4R|NV_FUSE_STATUS_OPT_RAM_WTSEL_TSMCPDP
00021e24|R-I4R|NV_FUSE_STATUS_OPT_RAM_RCT_TSMCDP
00021e2c|R-I4R|NV_FUSE_STATUS_OPT_RAM_WCT_TSMCDP
00021e34|R-I4R|NV_FUSE_STATUS_OPT_RAM_KP_TSMCDP
00021e38|RW-4R|NV_FUSE_OPT_SPARE_ADDR_DUMMY
00021e3c|RW-4R|NV_FUSE_SPARE_BIT_0
00021e40|RW-4R|NV_FUSE_SPARE_BIT_1
00021e44|RW-4R|NV_FUSE_SPARE_BIT_2
00021e48|RW-4R|NV_FUSE_SPARE_BIT_3
00021e4c|RW-4R|NV_FUSE_SPARE_BIT_4
00021e50|RW-4R|NV_FUSE_SPARE_BIT_5
00021e54|RW-4R|NV_FUSE_SPARE_BIT_6
00021e58|RW-4R|NV_FUSE_SPARE_BIT_7
00021e5c|RW-4R|NV_FUSE_SPARE_BIT_8
00021e60|RW-4R|NV_FUSE_SPARE_BIT_9
00021e64|RW-4R|NV_FUSE_SPARE_BIT_10
00021e68|RW-4R|NV_FUSE_SPARE_BIT_11
00021e6c|RW-4R|NV_FUSE_SPARE_BIT_12
00021e70|RW-4R|NV_FUSE_SPARE_BIT_13
00021e74|RW-4R|NV_FUSE_SPARE_BIT_ENDIS_0
00021e78|RW-4R|NV_FUSE_SPARE_BIT_ENDIS_1
00021e7c|RW-4R|NV_FUSE_SPARE_BIT_ENDIS_2
00021e80|RW-4R|NV_FUSE_SPARE_BIT_ENDIS_3
00021e84|RW-4R|NV_FUSE_SPARE_BIT_ENDIS_4
00021e88|RW-4R|NV_FUSE_SPARE_BIT_14
00021e8c|RW-4R|NV_FUSE_SPARE_BIT_15
00021e90|RW-4R|NV_FUSE_SPARE_BIT_16
00021e94|RW-4R|NV_FUSE_SPARE_BIT_17
00021e98|RW-4R|NV_FUSE_SPARE_BIT_18
00021e9c|RW-4R|NV_FUSE_SPARE_BIT_19
00021ea0|RW-4R|NV_FUSE_SPARE_BIT_20
00021ea4|RW-4R|NV_FUSE_SPARE_BIT_21
00021ea8|RW-4R|NV_FUSE_SPARE_BIT_22
00021eac|RW-4R|NV_FUSE_SPARE_BIT_23
00021eb0|RW-4R|NV_FUSE_SPARE_BIT_24
00021eb4|RW-4R|NV_FUSE_SPARE_BIT_25
00021eb8|RW-4R|NV_FUSE_SPARE_BIT_26
00021ebc|RW-4R|NV_FUSE_SPARE_BIT_27
00021ec0|RW-4R|NV_FUSE_SPARE_BIT_28
00021ec4|RW-4R|NV_FUSE_SPARE_BIT_29
00021ec8|RW-4R|NV_FUSE_SPARE_BIT_30
00021ecc|RW-4R|NV_FUSE_SPARE_BIT_31
00021ed0|RW-4R|NV_FUSE_SPARE_BIT_32
00021ed4|RW-4R|NV_FUSE_SPARE_BIT_33
00021ed8|RW-4R|NV_FUSE_SPARE_BIT_34
00021edc|RW-4R|NV_FUSE_SPARE_BIT_35
00021ee0|RW-4R|NV_FUSE_SPARE_BIT_36
00021ee4|RW-4R|NV_FUSE_SPARE_BIT_37
00021ee8|RW-4R|NV_FUSE_SPARE_BIT_38
00021eec|RW-4R|NV_FUSE_SPARE_BIT_39
00021ef0|RW-4R|NV_FUSE_SPARE_BIT_40
00021ef4|RW-4R|NV_FUSE_SPARE_BIT_41
00021ef8|RW-4R|NV_FUSE_SPARE_BIT_42
00021efc|RW-4R|NV_FUSE_SPARE_BIT_43
00021f00|RW-4R|NV_FUSE_SPARE_BIT_44
00021f04|RW-4R|NV_FUSE_SPARE_BIT_45
00021f08|RW-4R|NV_FUSE_SPARE_BIT_46
00021f0c|RW-4R|NV_FUSE_SPARE_BIT_47
00021f10|RW-4R|NV_FUSE_SPARE_BIT_48
00021f14|RW-4R|NV_FUSE_SPARE_BIT_49
00021f18|RW-4R|NV_FUSE_SPARE_BIT_50
00021f1c|RW-4R|NV_FUSE_SPARE_BIT_51
00021f20|RW-4R|NV_FUSE_SPARE_BIT_52
00021f24|RW-4R|NV_FUSE_SPARE_BIT_53
00021f28|RW-4R|NV_FUSE_SPARE_BIT_54
00021f2c|RW-4R|NV_FUSE_SPARE_BIT_55
00021f30|RW-4R|NV_FUSE_SPARE_BIT_56
00021f34|RW-4R|NV_FUSE_SPARE_BIT_57
00021f38|RW-4R|NV_FUSE_SPARE_BIT_58
00021f3c|RW-4R|NV_FUSE_SPARE_BIT_59
00021f40|RW-4R|NV_FUSE_SPARE_BIT_60
00021f44|RW-4R|NV_FUSE_SPARE_BIT_61
00021f48|RW-4R|NV_FUSE_SPARE_BIT_62
00021f4c|RW-4R|NV_FUSE_SPARE_BIT_63
00021f50|RW-4R|NV_FUSE_SPARE_BIT_64
00021f54|RW-4R|NV_FUSE_SPARE_BIT_65"""

PASCAL_KEY_ROWS = [
    ("PTOP_DEBUG_1", 0x0002_2400),
    ("PTOP_SCRATCH0", 0x0002_2408),
    ("PTOP_SCRATCH1", 0x0002_240C),
    ("PTOP_SCAL_GPCS", 0x0002_2430),
    ("PTOP_SCAL_TPC_PER_GPC", 0x0002_2434),
    ("PTOP_SCAL_FBPS", 0x0002_2438),
    ("PTOP_LTC_PER_FBP", 0x0002_2450),
    ("PTOP_LTCS", 0x0002_2454),
    ("ENUM_SYS", 0x0012_0070),
    ("ENUM_FBP", 0x0012_0074),
    ("ENUM_GPC", 0x0012_0078),
    ("ENUM_ROP", 0x0012_006C),
    ("PMC_ENABLE", 0x0000_0200),
    ("TSTG_INFO_1", 0x0014_058C),
    ("PGC6_SCI_STRAP", 0x0010_EBB0),
    ("PGC6_SCI_STRAP_RESENSE", 0x0010_EBB4),
    ("PGC6_SCI_STRAP_OVERRIDE", 0x0010_EBB8),
    ("FECS_OVR_PLM", 0x0040_9650),
    ("FECS_OVR_QUADRO", 0x0040_9654),
    ("FECS_OVR_ECC", 0x0040_9658),
    ("FECS_OVR_DP_SPEED", 0x0040_965C),
    ("FECS_CPUCTL", 0x0040_9100),
    ("FECS_SCTL", 0x0040_9240),
    ("FECS_IMEM_PLM", 0x0040_9280),
    ("FECS_CPUCTL_PLM", 0x0040_9288),
    ("FECS_SCTL_PLM", 0x0040_9298),
    ("PMU_SCTL", 0x0010_A240),
    ("PMU_CPUCTL", 0x0010_A100),
    ("PMU_IMEM_PLM", 0x0010_A280),
    ("PMU_CPLM", 0x0010_A288),
    ("PMU_SCTL_PLM", 0x0010_A298),
    ("PRI_RING_PROT", 0x0012_009C),
    ("PSEC_SCTL_PLM", 0x0008_7298),
]

PASCAL_STATUS_ROWS = [
    ("OPT_GPC_DISABLE", 0x0002_1350),
    ("OPT_GPC_DISABLE_CP", 0x0002_122C),
    ("OPT_GPC_DEFECTIVE", 0x0002_15C4),
    ("OPT_TPC_DISABLE", 0x0002_1354),
    ("OPT_TPC_DISABLE_CP", 0x0002_1230),
    ("OPT_TPC_DEFECTIVE", 0x0002_15C8),
    ("OPT_PES_DISABLE", 0x0002_1690),
    ("OPT_PES_DISABLE_CP", 0x0002_1694),
    ("OPT_PES_DEFECTIVE", 0x0002_1698),
    ("CTRL_OPT_GPC", 0x0002_181C),
    ("STATUS_OPT_GPC", 0x0002_1C1C),
    ("STATUS_OPT_FBP", 0x0002_1D38),
    ("STATUS_OPT_SEC", 0x0002_1C28),
]

PASCAL_ARRAYS = [
    ("STATUS_OPT_TPC_GPC", 0x0002_1C38, 6),
    ("STATUS_OPT_PES_GPC", 0x0002_1DBC, 6),
    ("STATUS_OPT_ROP_L2_FBP", 0x0002_1D70, 6),
    ("STATUS_OPT_ZCULL_GPC", 0x0002_1CB8, 6),
]


def pascal_fbp_status_count(die, fbps_raw):
    """Number of STATUS_OPT_ROP_L2_FBP slots to read (PR #655).

    PTOP_SCAL_FBPS (0x22438) gives the FBP count when readable and in
    (6, 16]; GP100/P100 has 8 FBPs (FBP6/7 at 0x21d88/0x21d8c), fallback 8
    for die 0x130, otherwise 6.
    """
    if (fbps_raw is not None and _reg_readable(fbps_raw)
            and 6 < fbps_raw <= 16):
        return int(fbps_raw)
    if die is not None and die["die_id"] == 0x130:
        return 8
    return 6


def pascal_die_by_boot0(boot0):
    die_id = (boot0 >> 20) & 0xFFF
    for d in PASCAL_DIES:
        if d["die_id"] == die_id:
            return d
    return None


def _pascal_fuse_entries():
    rows = []
    for line in PASCAL_FUSE_CATALOG.splitlines():
        if not line:
            continue
        addr, acc, name = line.split("|")
        rows.append((int(addr, 16), acc, name))
    return rows


def _pascal_fuse_short_name(name):
    return name[len("NV_FUSE_"):] if name.startswith("NV_FUSE_") else name


def _pascal_fuse_redacted(name):
    short = _pascal_fuse_short_name(name)
    return (short.startswith("OPT_PRIV_SFK_")
            or short.startswith("OPT_PRIV_PDI_"))


def pascal_badf_tag(v):
    if v == 0xBADF_5108:
        return "KEY_READ_PROTECT"
    if v == 0xBADF_510C:
        return "SPEEDO_IDDQ_READ_PROTECT"
    return badf_bucket(v)


def _pascal_plm_note(v):
    if not _reg_readable(v):
        b = pascal_badf_tag(v)
        return red(b) if b else ""
    def levels(mask):
        names = [n for bit, n in ((1, "L0"), (2, "L1"), (4, "L2"))
                 if mask & bit]
        return "/".join(names) if names else "none"
    return (f"read {levels(v & 0x7)}, write {levels((v >> 4) & 0x7)}"
            " (PLM bits: 1=allow)")


def _pascal_val(v):
    b = pascal_badf_tag(v)
    if b:
        return f"{v:#010x} [{b}]"
    return f"{v:#010x}"


def build_pascal_tpc_matrix(die, status, gpc_disable_mask, opt_tpc_defective):
    """GPC x TPC matrix for Pascal readback (ssdiag 0.9.16 parity).

    Reads status slots and OPT_TPC_DEFECTIVE with Pascal semantics:
    STATUS_OPT_TPC_GPC(g) bit t = TPC t disabled/absent; OPT_TPC_DISABLE_CP is
    only the CP-side mirror (never a defect flag); STATUS_OPT_GPC (masked to
    the die GPC count) dominates a row. OPT_TPC_DEFECTIVE is a flat 30-bit word
    with a tpc_slot_bits-wide slot per GPC (5 on GP100-GP106, 3 on
    GP107/GP108 - PR #653). Each die entry carries its own SM/TPC ratio.
    Returns None when STATUS_OPT_GPC is unreadable.
    """
    if pascal_badf_tag(gpc_disable_mask) is not None:
        return None
    widths = die["widths"]
    slot_bits = die.get("tpc_slot_bits", 5)
    sm_per_tpc = die["sm_per_tpc"]
    max_width = max(widths) if widths else 0
    lines = []
    header = "        " + "".join(f"TPC{t:<2} " for t in range(max_width)) + " active"
    lines.append(header)

    def_bad = pascal_badf_tag(opt_tpc_defective) is not None
    active_tpcs = 0
    bad_gpcs = 0
    fuse_off_tpcs = 0
    defect_tpcs = 0
    gpc_disabled_tpcs = 0
    unknown_prot_tpcs = 0
    for gpc, width in enumerate(widths):
        wmask = (1 << width) - 1
        s = status[gpc] if gpc < len(status) else 0
        gpc_off = bool((gpc_disable_mask >> gpc) & 1)
        bad = (not gpc_off) and pascal_badf_tag(s) is not None
        if bad:
            bad_gpcs += 1
        prot_known = not def_bad
        protected = 0 if def_bad else ((opt_tpc_defective >> (slot_bits * gpc)) & wmask)
        row = f"  GPC{gpc:<2} "
        active = 0
        row_unknown_off = False
        for t in range(width):
            bit = 1 << t
            off = bad or gpc_off or bool(s & bit)
            if bad:
                cell = f"[{red('?? ')}]"
            elif not off:
                active += 1
                cell = f"[{green(' ON')}]"
            elif protected & bit:
                defect_tpcs += 1
                cell = f"[{red('DEF')}]"
            elif gpc_off:
                gpc_disabled_tpcs += 1
                cell = f"[{yellow('OFF')}]"
            elif prot_known:
                fuse_off_tpcs += 1
                cell = f"[{yellow('OFF')}]"
            else:
                unknown_prot_tpcs += 1
                row_unknown_off = True
                cell = f"[{yellow('OFF')}]"
            row += cell + " "
        row += "      " * (max_width - width)
        active_tpcs += active
        active_sms = active * sm_per_tpc
        if bad:
            row += " unreadable"
        elif gpc_off:
            row += "  0 TPC / 0 SM (GPC disabled)"
        elif row_unknown_off:
            row += f"  {active} TPC / {active_sms} SM  [DEF map n/a]"
        else:
            row += f"  {active} TPC / {active_sms} SM"
        lines.append(row)

    full_tpcs = sum(widths)
    full_sms = full_tpcs * sm_per_tpc
    if widths and all(w == widths[0] for w in widths):
        layout = f"{len(widths)} GPC x {widths[0]} TPC x {sm_per_tpc} SM"
    else:
        listed = "/".join(str(w) for w in widths)
        layout = f"{len(widths)} GPC ({listed} TPC/GPC) x {sm_per_tpc} SM"
    lines.append(
        f"  total: {active_tpcs}/{full_tpcs} TPC active = "
        f"{active_tpcs * sm_per_tpc}/{full_sms} SM "
        f"({die['name']}: {layout}; 1 TPC = {sm_per_tpc} SM)")
    cuts = (f"  cuts: {fuse_off_tpcs} fuse/OFF (yellow), "
            f"{defect_tpcs} protected defect DEF")
    if gpc_disabled_tpcs > 0:
        cuts += f", {gpc_disabled_tpcs} TPC in GPC-disabled rows"
    if unknown_prot_tpcs > 0:
        cuts += f", {unknown_prot_tpcs} OFF in DEF-unmapped GPCs"
    lines.append(cuts)
    lines.append(
        f"  cells: [{green(' ON')}]=active TPC, [{yellow('OFF')}]=STATUS_OPT_TPC_GPC "
        f"or GPC disabled (yellow), [{red('DEF')}]=OPT_TPC_DEFECTIVE (red), "
        f"[{red('?? ')}]=unreadable badf status (red)")
    lines.append(
        "  note: OPT_TPC_DISABLE_CP is the CP-side mirror (downbin ORs it); "
        "it is not a defect flag")
    if unknown_prot_tpcs > 0:
        lines.append(
            "  note: OFF cells in DEF-unmapped GPCs (unreadable OPT_TPC_DEFECTIVE) "
            "are NOT proven defect-free candidates")
    lines.append(
        "  note: OPT_*_DEFECTIVE=0 is NOT a hardware-health proof "
        "(GP104 G2 GPCCS IMEM defect counterexample)")
    return {
        "lines": lines,
        "stat_gpc_bad": False,
        "active_tpcs": active_tpcs,
        "active_sms": active_tpcs * sm_per_tpc,
        "bad_gpcs": bad_gpcs,
        "fuse_off_tpcs": fuse_off_tpcs,
        "defect_tpcs": defect_tpcs,
        "gpc_disabled_tpcs": gpc_disabled_tpcs,
        "unknown_prot_tpcs": unknown_prot_tpcs,
    }


VOLTA_DIES = [
    {"name": "GV100", "die_id": 0x140, "widths": (7,) * 6, "sm_per_tpc": 2},
]

VOLTA_KEY_ROWS = [
    ("PMC_BOOT_0", 0x0000_0000),
    ("PMC_BOOT_42", 0x0000_0A00),
    ("PMC_ENABLE", 0x0000_0200),
    ("PTOP_SCAL_GPCS", 0x0002_2430),
    ("PTOP_SCAL_TPC_PER_GPC", 0x0002_2434),
    ("PTOP_SCAL_FBPS", 0x0002_2438),
    ("PTOP_LTC_PER_FBP", 0x0002_2450),
    ("PTOP_LTCS", 0x0002_2454),
    ("RING_ENUM_SYS", 0x0012_0070),
    ("RING_ENUM_FBP", 0x0012_0074),
    ("RING_ENUM_GPC", 0x0012_0078),
    ("RING_ENUM_LTC", 0x0012_006C),
    ("RING_PRIV_LEVEL_MASK", 0x0012_00A4),
    ("GR_TOPO", 0x0040_9604),
    ("FECS_OVR_PLM_409650", 0x0040_9650),
    ("GR_409664_RAW", 0x0040_9664),
    ("GR_409668_RAW", 0x0040_9668),
    ("GR_40966C_RAW", 0x0040_966C),
    ("GR_409670_RAW", 0x0040_9670),
    ("FBHUB_100B18", 0x0010_0B18),
    ("LMR_100CE0", 0x0010_0CE0),
    ("TSTG_INFO_1", 0x0014_058C),
    ("GA10X_FEAT_PLM", 0x0082_3804),
]


def volta_die_by_boot0(boot0):
    die_id = (boot0 >> 20) & 0xFFF
    for d in VOLTA_DIES:
        if d["die_id"] == die_id:
            return d
    return None


def build_volta_tpc_matrix(die, status, gpc_disable_mask):
    """Build the read-only Volta GPC x TPC matrix from STATUS_OPT_TPC_GPC."""
    if not _reg_readable(gpc_disable_mask):
        return None
    widths = die["widths"]
    sm_per_tpc = die["sm_per_tpc"]
    full_tpc = sum(widths)
    max_w = max(widths)
    lines = ["        " + "  ".join(f"TPC{t}" for t in range(max_w)) + "   active"]
    active_tpcs = 0
    bad_gpcs = 0
    fuse_off_tpcs = 0
    gpc_disabled_tpcs = 0
    for g, width in enumerate(widths):
        if (gpc_disable_mask >> g) & 1:
            gpc_disabled_tpcs += width
            cells = " ".join("[OFF]" for _ in range(width))
            lines.append(f"  GPC{g}  {cells}   0 TPC / 0 SM (GPC disabled)")
            continue
        raw = status[g] if g < len(status) else 0xFFFF_FFFF
        if not _reg_readable(raw):
            bad_gpcs += 1
            cells = " ".join("[?? ]" for _ in range(width))
            lines.append(f"  GPC{g}  {cells}   unreadable")
            continue
        gpc_on = 0
        row_cells = []
        for t in range(width):
            if (raw >> t) & 1:
                fuse_off_tpcs += 1
                row_cells.append("[OFF]")
            else:
                gpc_on += 1
                row_cells.append("[ ON]")
        active_tpcs += gpc_on
        lines.append(
            f"  GPC{g}  " + " ".join(row_cells)
            + f"   {gpc_on} TPC / {gpc_on * sm_per_tpc} SM"
        )
    width_txt = (str(widths[0]) if len(set(widths)) == 1
                 else "/".join(str(w) for w in widths))
    lines.append(
        f"  total: {active_tpcs}/{full_tpc} TPC active = "
        f"{active_tpcs * sm_per_tpc}/{full_tpc * sm_per_tpc} SM "
        f"({die['name']}: {len(widths)} GPC x {width_txt} TPC x {sm_per_tpc} SM; "
        f"1 TPC = {sm_per_tpc} SM)"
    )
    cuts = f"  cuts: {fuse_off_tpcs} fuse/OFF"
    if gpc_disabled_tpcs:
        cuts += f", {gpc_disabled_tpcs} TPC in GPC-disabled rows"
    lines.append(cuts)
    return {
        "lines": lines,
        "stat_gpc_bad": False,
        "active_tpcs": active_tpcs,
        "active_sms": active_tpcs * sm_per_tpc,
        "bad_gpcs": bad_gpcs,
        "fuse_off_tpcs": fuse_off_tpcs,
        "gpc_disabled_tpcs": gpc_disabled_tpcs,
    }


def refuse_volta_write_flags(reapply, fuserows):
    """Refuse --reapply / --fuserows on Volta (matches ssdiag refusal wording)."""
    rc = 0
    if reapply:
        print(f"{red('reapply REFUSED')}: Volta has no FEAT SS0/SS1 override track; "
              "--reapply performs no write")
        rc = 1
    if fuserows is not None:
        print(f"{red('fuserows REFUSED')}: Volta scan is read-only; "
              "--fuserows is not enabled for Volta")
        rc = 1
    return rc


def volta_scan(bar):
    """Read-only Volta (GV100) scan: key registers, topology/FBP status,
    6x7 TPC matrix, and GR_GPC_WINDOW cross-check. Zero writes, no PDI/SFK reads."""
    boot0 = bar.rd(0)
    die_id = (boot0 >> 20) & 0xFFF
    die = volta_die_by_boot0(boot0)
    die_name = die["name"] if die else f"die-0x{die_id:03x}"
    print(f"--- Volta read-only scan (PMC_BOOT_0={hx32(boot0)} "
          f"die=0x{die_id:03x} {die_name}) ---")
    if die:
        widths = die["widths"]
        sm_per_tpc = die["sm_per_tpc"]
        full_tpc = sum(widths)
        print(f"  VOLTA DIE {die['name']}: {len(widths)} GPC x {widths[0]} TPC x "
              f"{sm_per_tpc} SM = {full_tpc} TPC / {full_tpc * sm_per_tpc} SM full die")
    else:
        print(f"  VOLTA DIE: die 0x{die_id:03x} not in GV100 table; raw readback below")

    print("  --- Volta key registers (BAR0; read-only) ---")
    for name, off in VOLTA_KEY_ROWS:
        v = bar.rd(off)
        notes = []
        b = pascal_badf_tag(v)
        if b:
            notes.append(b)
        elif name == "GR_TOPO":
            notes.append(f"gpc={v & 0x1F} rop={(v >> 16) & 0x1F} fbio={(v >> 24) & 0xFF}")
        elif name == "GR_409664_RAW":
            notes.append("raw only; no Turing SS0 claim")
        elif name in ("FECS_OVR_PLM_409650", "RING_PRIV_LEVEL_MASK"):
            notes.append(_pascal_plm_note(v))
        elif name == "TSTG_INFO_1":
            notes.append(f"slice={v & 0xFFFF}KiB x {(v >> 16) & 0x1F} slices")
        note_s = (" [" + "; ".join(notes) + "]") if notes else ""
        print(f"  {name:<26} {off:#010x} = {hx32(v)}{note_s}")

    print("  --- Volta topology status (read-only; STATUS bit=1 disabled/absent) ---")
    status_opt_gpc = bar.rd(0x0002_1C1C)
    print(f"  {'STATUS_OPT_GPC':<26} 0x00021c1c = {_pascal_val(status_opt_gpc)}")
    status_tpc_gpc = [bar.rd(0x0002_1C38 + 4 * i) for i in range(6)]
    print("  STATUS_OPT_TPC_GPC[0..5]: " + " ".join(_pascal_val(v) for v in status_tpc_gpc))
    fbp_vals = [bar.rd(0x0002_1D70 + 4 * i) for i in range(8)]
    print("  STATUS_OPT_ROP_L2_FBP[0..7]: " + " ".join(_pascal_val(v) for v in fbp_vals))

    if die:
        matrix = build_volta_tpc_matrix(die, status_tpc_gpc, status_opt_gpc)
        if matrix is None:
            print("  --- Volta core TPC matrix unavailable: STATUS_OPT_GPC unreadable ---")
        else:
            print("  --- Volta core TPC matrix (STATUS_OPT_TPC_GPC readback; read-only) ---")
            for line in matrix["lines"]:
                print(line)

    print("  --- Volta GR_GPC_WINDOW (0x502608/14/18, stride 0x8000; read-only) ---")
    for g in range(6):
        base = 0x0050_0000 + g * 0x8000
        u = bar.rd(base + 0x2608)
        rs = bar.rd(base + 0x2614)
        idx = bar.rd(base + 0x2618)
        print(f"  GPC{g}: UNITS={_pascal_val(u)} RED_SWITCH={_pascal_val(rs)} MYINDEX={_pascal_val(idx)}")
    print("  note: Volta has no FEAT SS0/SS1/OVR unlock track; PDI/SFK and FUSEWDATA are never read")


def pascal_scan(bar):
    """Read-only Pascal/10-series full scan: key blocks, topology/OPT state,
    GPCCS status and all 704 NV_FUSE catalog entries."""
    boot0 = bar.rd(0)
    die_id = (boot0 >> 20) & 0xFFF
    die = pascal_die_by_boot0(boot0)
    die_name = die["name"] if die else f"die-0x{die_id:03x}"
    print(f"--- Pascal/10-series full scan (read-only; PMC_BOOT_0={hx32(boot0)} "
          f"die=0x{die_id:03x} {die_name}) ---")
    if die:
        widths = die["widths"]
        sm_per_tpc = die["sm_per_tpc"]
        full_tpc = sum(widths)
        width_txt = (str(widths[0]) if len(set(widths)) == 1
                     else "/".join(str(w) for w in widths))
        print(f"  PASCAL DIE {die['name']}: {len(widths)} GPC x {width_txt} TPC x "
              f"{sm_per_tpc} SM = {full_tpc} TPC / {full_tpc * sm_per_tpc} SM full die "
              "(Pascal table; per-card cuts come from fuse/status readback)")
    else:
        print(f"  PASCAL DIE: die 0x{die_id:03x} not in GP10x table; raw PTOP/ENUM fields below")

    print("  --- Pascal key registers (BAR0; read-only) ---")
    for name, off in PASCAL_KEY_ROWS:
        v = bar.rd(off)
        notes = []
        b = pascal_badf_tag(v)
        if b:
            notes.append(b)
        else:
            if name == "PTOP_DEBUG_1":
                notes.append(f"OPENGL={(v >> 16) & 1}")
            elif name == "PTOP_SCRATCH1":
                notes.append(f"DEVINIT_COMPLETED={(v >> 1) & 1}")
            elif name == "PMC_ENABLE":
                notes.append(f"PGRAPH={(v >> 12) & 1}")
            elif name == "FECS_OVR_QUADRO":
                notes.append("FEATURE_OVERRIDE_QUADRO")
            elif name == "FECS_OVR_DP_SPEED":
                notes.append(f"SM={(v & 1)} SM_OVERRIDE={(v >> 3) & 1} (DP=FP64)")
            elif name == "TSTG_INFO_1":
                slice_kb = v & 0xFFFF
                slices = (v >> 16) & 0x1F
                notes.append(f"slice={slice_kb}KiB x {slices} slices")
            elif (name.endswith("_PLM") or name == "PMU_CPLM"
                  or name == "PRI_RING_PROT"):
                notes.append(_pascal_plm_note(v))
        note_s = (" [" + "; ".join(notes) + "]") if notes else ""
        print(f"  {name:<26} {off:#010x} = {hx32(v)}{note_s}")

    print("  --- Pascal topology status/OPT (read-only; STATUS bit=1 disabled/absent) ---")
    for name, off in PASCAL_STATUS_ROWS:
        print(f"  {name:<26} {off:#010x} = {_pascal_val(bar.rd(off))}")
    status_tpc_gpc = []
    fbp_count = pascal_fbp_status_count(die, bar.rd(0x0002_2438))
    for name, base, count in PASCAL_ARRAYS:
        if name == "STATUS_OPT_ROP_L2_FBP":
            count = fbp_count
        values = [bar.rd(base + 4 * i) for i in range(count)]
        print(f"  {name}[0..{count - 1}]: " + " ".join(_pascal_val(v) for v in values))
        if name == "STATUS_OPT_TPC_GPC":
            status_tpc_gpc = values

    status_opt_gpc = bar.rd(0x0002_1C1C)
    opt_tpc_defective = bar.rd(0x0002_15C8)
    matrix = (build_pascal_tpc_matrix(die, status_tpc_gpc, status_opt_gpc,
                                      opt_tpc_defective) if die else None)
    ptop_gpc = bar.rd(PTOP_SCAL_NUM_GPCS)
    ptop_tpc = bar.rd(PTOP_SCAL_TPC_GPC)
    enum_gpc = bar.rd(RING_ENUM_GPC)

    slots = len(die["widths"]) if die else 6
    print("  --- Pascal GPCCS status (GPC base 0x500000+g*0x8000; read-only status, no pointer writes) ---")
    for g in range(min(slots, 6)):
        base = 0x0050_0000 + g * 0x8000
        regs = [
            ("ID", 0x2618), ("FS_GPC", 0x2608), ("CPUCTL", 0x2100),
            ("IRQSTAT", 0x2008), ("RSTAT0", 0x20D8), ("EXCI", 0x20D0),
        ]
        parts = []
        for nm, rel in regs:
            v = bar.rd(base + rel)
            b = pascal_badf_tag(v)
            parts.append(f"{nm}={v:#010x}" + (f"[{b}]" if b else ""))
        print(f"  GPC{g}: " + " ".join(parts))

    print("  --- Pascal NV_FUSE catalog (read-only; 704 named entries, 0x21000..0x21f54; names omit NV_FUSE_) ---")
    read_n = write_only_n = redacted_n = nonzero_n = zero_n = 0
    key_poison_n = speedo_poison_n = badf_other_n = 0
    for addr, acc, name in _pascal_fuse_entries():
        short = _pascal_fuse_short_name(name)
        if addr == PASCAL_FUSE_WRITE_ONLY:
            write_only_n += 1
            print(f"  {addr:#010x} {short:<53} {acc:<6} = <write-only: not read>")
            continue
        v = bar.rd(addr)
        if _pascal_fuse_redacted(name):
            redacted_n += 1
            read_n += 1
            print(f"  {addr:#010x} {short:<53} {acc:<6} = <redacted>")
            continue
        b = pascal_badf_tag(v)
        if b:
            read_n += 1
            if b == "KEY_READ_PROTECT":
                key_poison_n += 1
            elif b == "SPEEDO_IDDQ_READ_PROTECT":
                speedo_poison_n += 1
            else:
                badf_other_n += 1
            print(f"  {addr:#010x} {short:<53} {acc:<6} = {v:#010x} [{b}]")
            continue
        read_n += 1
        if v == 0:
            zero_n += 1
        else:
            nonzero_n += 1
        print(f"  {addr:#010x} {short:<53} {acc:<6} = {v:#010x}")
    print(f"  PASCAL FUSE SUMMARY: entries=704 read={read_n} write_only={write_only_n} "
          f"redacted={redacted_n} nonzero={nonzero_n} zero={zero_n} "
          f"poison_key={key_poison_n} poison_speedo_iddq={speedo_poison_n} "
          f"badf_other={badf_other_n}")
    print("  note: 0x2100c FUSEWDATA is write-only and is not read; SFK/PDI values are redacted")
    print("  note: 0xbadf5108 (KEY group) / 0xbadf510c (SPEEDO/IDDQ) are L0 read-protect poison, not data")
    print("  note: OPT_*_DEFECTIVE=0 is NOT a hardware-health proof (GP104 G2 GPCCS IMEM defect counterexample)")
    print("  note: Pascal has no FEAT SS0/SS1/OVR unlock path and no FLR; the GP106 "
          "volatile TPC unlock lives in --pascal-unlock (PR #653 zero-sense track)")

    # TPC matrix and ENUM summary are the Pascal verdict surface; print them
    # after the long NV_FUSE catalog so they stay visible at the bottom.
    if die:
        if matrix is None:
            print("  --- Pascal core TPC matrix unavailable: STATUS_OPT_GPC unreadable ---")
        else:
            print("  --- Pascal core TPC matrix (STATUS_OPT_TPC_GPC readback; read-only) ---")
            for line in matrix["lines"]:
                print(line)
            if matrix["bad_gpcs"] > 0:
                print(f"  note: {matrix['bad_gpcs']} GPC status word(s) unreadable; "
                      "active_tpcs is a lower-bound/partial count")
    else:
        print(f"  --- Pascal core TPC matrix skipped: unknown die 0x{die_id:03x} "
              "(no GP10x width table) ---")

    if die and _reg_readable(ptop_gpc) and _reg_readable(ptop_tpc) and _reg_readable(enum_gpc):
        gpc_n = enum_gpc & 0x1F
        tpc_n = ptop_tpc & 0x1F
        if gpc_n:
            grid_tpc = gpc_n * tpc_n
            grid_sm = grid_tpc * die["sm_per_tpc"]
            if (matrix is not None and matrix["active_tpcs"] == grid_tpc
                    and matrix["active_sms"] == grid_sm):
                print(f"  PASCAL ENUM: ENUM_GPC={gpc_n} x PTOP TPC/GPC={tpc_n} -> "
                      f"active {matrix['active_tpcs']} TPC / {matrix['active_sms']} SM "
                      f"({die['sm_per_tpc']} SM/TPC; ENUM=0 before PGRAPH open is expected)")
            elif matrix is not None:
                print(f"  PASCAL ENUM: ENUM_GPC={gpc_n} x PTOP TPC/GPC={tpc_n} -> "
                      f"grid {grid_tpc} TPC / {grid_sm} SM, STATUS cuts -> "
                      f"active {matrix['active_tpcs']} TPC / {matrix['active_sms']} SM "
                      f"({die['sm_per_tpc']} SM/TPC; see TPC matrix; "
                      "ENUM=0 before PGRAPH open is expected)")
            else:
                print(f"  PASCAL ENUM: ENUM_GPC={gpc_n} x PTOP TPC/GPC={tpc_n} -> "
                      f"grid {grid_tpc} TPC / {grid_sm} SM "
                      f"({die['sm_per_tpc']} SM/TPC; STATUS unavailable; "
                      "ENUM=0 before PGRAPH open is expected)")
        else:
            print("  PASCAL ENUM: ENUM_GPC=0 (pre-open or PGRAPH not initialized)")


# ----------------------------------------------------------------------------
# Pascal GP106 volatile TPC unlock (PR #653): BIP3 devinit payload builder,
# decoder/validator and host-replay interpreter.
#
# The unlock sequence, proven volatile on GTX 1060 3GB (GP106 10de:1c02,
# PR #653 runs 1-3 and the GP104 GTX 1070 precedent):
#   FUSECTRL 0x21000 = 0x04000000   PD_CTRL: fuse macro powered down, IDLE
#   FUSECTRL          = 0x04000003   PD_CTRL + CMD=SENSE_CTRL(3), 5 ms
#   FUSECTRL          = 0x00000000   power up, 5 ms -> Row 0/1 re-sensed,
#                                   the Row0/1-derived OPT shadows read 0
#   EN_SW_OVERRIDE 0x21040 = 1
#   OPT_TPC_DISABLE 0x21354 = 0     sticks now (ignored without re-sense)
#   the eight Row 0/1 shadows restored to their stock values
#   -> the stock devinit script then enumerates with the override active
#      (GPC0_FS 0x502608: 0x00040004 -> 0x00040005 on the PR card).
#
# FUSECTRL CMD_WRITE (2) burns fuses PERMANENTLY and is one bit away from
# CMD_SENSE_CTRL (3). Only the three literal values above may ever be written
# to FUSECTRL; FUSEWDATA/FUSEADDR/FUSETIME_* are never written. The finished
# image is re-decoded and refused if any other FUSECTRL value or any other
# NV_FUSE-block write appears (PR #653 discipline; the walk, the validator
# and the executor wr-hook each enforce this independently).
#
# Opcode encodings: cross-checked against envytools nvbios print.c/nvbios.c
# (pre-Volta tables, voluntarily carried whole - Volta/GV100 uses the same
# 0x7a/0x6e encodings per reference/cmp100-210-bootfw tools/devinit_diff.py)
# and executed with nouveau nvkm/subdev/bios/init.c semantics (GPL-2.0 like
# this repo; independent implementation, behavior-referenced). 0x58/0x8f/0x91
# operand layouts follow envytools/nouveau; first real-card decode run must
# confirm the histogram before replay trust (decode mode writes nothing).
# ----------------------------------------------------------------------------

PASCAL_UNLOCK_FUSECTRL = 0x0002_1000
PASCAL_UNLOCK_EN_SW = 0x0002_1040
PASCAL_UNLOCK_OPT_TPC_DISABLE = 0x0002_1354
PASCAL_UNLOCK_OPT_TPC_DEFECTIVE = 0x0002_15C8  # flat 30-bit defect map (GPC-major)
PASCAL_UNLOCK_OPT_NVENC_DISABLE = 0x0002_1414  # DATA[1:0]: bit1 = NVENC1 cut
PASCAL_UNLOCK_OPT_NVENC_DEFECTIVE = 0x0002_15DC
PASCAL_UNLOCK_STATUS_OPT_NVENC = 0x0002_1D68
PASCAL_UNLOCK_STATUS_OPT_TPC = 0x0002_1C38  # STATUS_OPT_TPC_GPC[0], 4 B apart
# GP104 whole-GPC release surface (PR #630 / #674; addresses verified against
# docs/pascal-gp104-fuse-reference.md + gp104-1b81 baseline dump).
PASCAL_UNLOCK_OPT_GPC_DISABLE = 0x0002_1350
PASCAL_UNLOCK_OPT_GPC_DISABLE_CP = 0x0002_122C
PASCAL_UNLOCK_OPT_TPC_DISABLE_CP = 0x0002_1230
PASCAL_UNLOCK_OPT_PES_DISABLE = 0x0002_1690
PASCAL_UNLOCK_OPT_PES_DISABLE_CP = 0x0002_1694
PASCAL_UNLOCK_OPT_GPC_DEFECTIVE = 0x0002_15C4
PASCAL_UNLOCK_OPT_PES_DEFECTIVE = 0x0002_1698
PASCAL_UNLOCK_STATUS_OPT_GPC = 0x0002_1C1C
PASCAL_UNLOCK_STATUS_OPT_PES = 0x0002_1DBC  # STATUS_OPT_PES_GPC[0], 4 B apart
PASCAL_UNLOCK_GPC_BASE = 0x0050_0000        # + g * 0x8000, FS_GPC at +0x2608
PASCAL_UNLOCK_PTOP_SCRATCH1 = 0x0002_240C   # bit1 = DEVINIT_COMPLETED (0x2240C)
# Pascal unlock policy: no PCI device-ID allowlist. Every NVIDIA card whose
# PMC_BOOT_0 die resolves through pascal_die_by_boot0() (GP100/GP102/GP104/
# GP106/GP107/GP108) is accepted - all GeForce 10-series SKUs, mobile parts
# such as MX150 (GP108), and Pascal pro/mining IDs included. Only a readable
# 10de device ID and a known Pascal die geometry are required.

# The eight Row 0/1-derived OPT shadows (PR #653 / GP104 dev_fuse.h).
PASCAL_UNLOCK_SHADOWS = (
    0x0002_11F8,  # OPT_JTAGKEY_ACC_DIS
    0x0002_1218,  # OPT_SECURE_SEC_DEBUG_DIS
    0x0002_1324,  # OPT_PRIVKEY_ACC_DIS
    0x0002_1434,  # OPT_PRIV_SEC_EN
    0x0002_163C,  # OPT_SECURE_SECENGINE_DEBUG_DIS
    0x0002_1640,  # OPT_SECURE_PMU_DEBUG_DIS
    0x0002_1644,  # OPT_SECURE_NVDEC_DEBUG_DIS
    0x0002_1648,  # OPT_SECURE_AUDIO_DEBUG_DIS
)

# OPT/shadow fuse registers the unlock payloads may write. Everything else in
# the NV_FUSE block is refused unless it is a stock baseline write or FUSECTRL
# with a whitelisted literal.
PASCAL_UNLOCK_FUSE_ALLOWED = (
    PASCAL_UNLOCK_EN_SW,
    PASCAL_UNLOCK_OPT_TPC_DISABLE,
    PASCAL_UNLOCK_OPT_NVENC_DISABLE,
    PASCAL_UNLOCK_OPT_GPC_DISABLE,
    PASCAL_UNLOCK_OPT_GPC_DISABLE_CP,
    PASCAL_UNLOCK_OPT_TPC_DISABLE_CP,
    PASCAL_UNLOCK_OPT_PES_DISABLE,
    PASCAL_UNLOCK_OPT_PES_DISABLE_CP,
    *PASCAL_UNLOCK_SHADOWS,
)

# The only FUSECTRL values any unlock path may ever write (PD_CTRL idle /
# PD_CTRL+SENSE_CTRL / all-clear). CMD_WRITE (2) burns OTP permanently.
PASCAL_UNLOCK_FUSECTRL_VALUES = (0x0400_0000, 0x0400_0003, 0x0000_0000)

# Fuse-controller registers that must never be written by the replay.
PASCAL_UNLOCK_FUSECTRL_FORBIDDEN = (
    0x0002_1004,  # FUSEADDR
    0x0002_100C,  # FUSEWDATA (write-only)
    0x0002_1010,  # FUSETIME_RD1
    0x0002_1014,  # FUSETIME_RD2
    0x0002_1018,  # FUSETIME_PGM1
    0x0002_101C,  # FUSETIME_PGM2
)


class PascalUnlockError(Exception):
    """Fatal unlock-build/replay error; no write has happened when raised
    from decode/validate paths."""


# --- BIP3 opcode table -------------------------------------------------------
# op: (name, kind, provenance). kind:
#   "write"  - plain MMIO write, executable
#   "rmw"    - read-modify-write MMIO, executable
#   "flow"   - control flow (call/jump/done/resume/repeat/not), executable
#   "cond"   - exec-flag condition, executable (may disable following writes)
#   "delay"  - timing, executable
#   "noop"   - executable no-op on this class of hardware
#   "table"  - decode-only v1: needs BIT side tables or hardware engines
#              (VGA IO / PLL / I2C / AUX / XLAT / macro). The walk decodes
#              them (operand lengths below) but replay refuses them.
_BIP3_FIXED = {
    0x33: ("REPEAT", "flow", 2),
    0x36: ("END_REPEAT", "flow", 1),
    0x38: ("NOT", "flow", 1),
    0x47: ("ANDN_REG", "rmw", 9),
    0x48: ("OR_REG", "rmw", 9),
    0x56: ("CONDITION_TIME", "cond", 3),
    0x57: ("LTIME", "delay", 3),
    0x5B: ("SUB_DIRECT", "flow", 3),
    0x5C: ("JUMP", "flow", 3),
    0x5F: ("COPY_NV_REG", "rmw", 22),
    0x63: ("COMPUTE_MEM", "noop", 1),
    0x65: ("RESET", "write", 13),
    0x6D: ("RAM_CONDITION", "cond", 3),
    0x6E: ("NV_REG", "rmw", 13),
    0x71: ("DONE", "flow", 1),
    0x72: ("RESUME", "flow", 1),
    0x73: ("STRAP_CONDITION", "cond", 9),
    0x74: ("TIME", "delay", 3),
    0x75: ("CONDITION", "cond", 2),
    0x77: ("ZM_REG16", "write", 7),
    0x7A: ("ZM_REG", "write", 9),
    0x8C: ("RESET_BEGUN", "noop", 1),
    0x8D: ("RESET_END", "noop", 1),
    0x8E: ("GPIO", "noop", 1),
    0x90: ("COPY_ZM_REG", "rmw", 9),
    0x92: ("RESERVED", "noop", 1),
    0x97: ("ZM_MASK_ADD", "rmw", 13),
    0x5A: ("ZM_REG_INDIRECT", "write", 7),
    0x6B: ("SUB", "flow", 2),
    0xAA: ("RESERVED_AA", "noop", 4),  # nouveau init_reserved length 4
}
# variable-length: op -> (name, kind, header_size, count_field_at, entry_size)
_BIP3_VAR = {
    0x58: ("ZM_REG_SEQUENCE", "write", 6, 5, 4),
    0x91: ("ZM_REG_GROUP", "write", 6, 5, 4),
    0x8F: ("RAM_RESTRICT_ZM_REG_GROUP", "write", 7, 6, 4),  # entries*num_groups
}
# decode-only table ops, exact nouveau init.c operand sizes
_BIP3_TABLE_FIXED = {
    0x37: ("COPY", 11), 0x39: ("IO_FLAG_CONDITION", 2),
    0x3B: ("IO_MASK_OR", 2), 0x3C: ("IO_OR", 2), 0x4B: ("PLL2", 9),
    0x4F: ("TMDS", 5), 0x52: ("CR", 4), 0x53: ("ZM_CR", 3),
    0x59: ("PLL_INDIRECT", 7), 0x5E: ("I2C_IF", 6),
    0x62: ("ZM_INDEX_IO", 5), 0x66: ("CONFIGURE_MEM", 1),
    0x67: ("CONFIGURE_CLK", 1), 0x68: ("CONFIGURE_PREINIT", 1),
    0x69: ("IO", 5), 0x6F: ("MACRO", 2), 0x76: ("IO_CONDITION", 2),
    0x78: ("INDEX_IO", 6), 0x79: ("PLL", 7), 0x96: ("XLAT", 17),
    0x9A: ("I2C_LONG_IF", 7),
}
# variable table ops: op -> (name, header_size, count_field_at, entry_size)
_BIP3_TABLE_VAR = {
    0x32: ("IO_RESTRICT_PROG", 11, 6, 4),
    0x34: ("IO_RESTRICT_PLL", 12, 7, 2),
    0x49: ("INDEX_ADDRESS_LATCHED", 18, 17, 2),
    0x4A: ("IO_RESTRICT_PLL2", 11, 6, 4),
    0x4C: ("I2C_BYTE", 4, 3, 3),
    0x4D: ("ZM_I2C_BYTE", 4, 3, 2),
    0x4E: ("ZM_I2C", 4, 3, 1),
    0x50: ("ZM_TMDS_GROUP", 3, 2, 2),
    0x51: ("CR_INDEX_ADDR_LATCH", 5, 4, 1),
    0x54: ("ZM_CR_GROUP", 2, 1, 2),
    0x98: ("AUXCH", 6, 5, 2),
    0x99: ("ZM_AUXCH", 6, 5, 1),
    0xA9: ("GPIO_NE", 2, 1, 1),
}


def _bip3_u16(rom, off):
    return int.from_bytes(rom[off:off + 2], "little")


def _bip3_u32(rom, off):
    return int.from_bytes(rom[off:off + 4], "little")


def bip3_decode_step(rom, off, ram_group_count=1, _depth=0):
    """Decode one BIP3 instruction at rom[off].

    Returns (step, next_off); step is a dict with op/name/kind/size plus the
    operand fields the kinds need. Raises PascalUnlockError on an unknown
    opcode or a truncated/absurd operand - never writes anything. Operand
    sizes follow nouveau nvkm/subdev/bios/init.c exactly.
    """
    if off < 0 or off >= len(rom):
        raise PascalUnlockError(f"BIP3 decode out of bounds at {off:#x}")
    if ram_group_count < 1:
        raise PascalUnlockError(f"ram_group_count must be >= 1 (got {ram_group_count})")
    op = rom[off]
    n = len(rom)
    if op in _BIP3_FIXED:
        name, kind, size = _BIP3_FIXED[op]
        if off + size > n:
            raise PascalUnlockError(
                f"BIP3 {name} at {off:#x} truncated (rom ends {n:#x})")
        step = {"op": op, "name": name, "kind": kind, "size": size, "off": off}
        if op == 0x33:
            step["count"] = rom[off + 1]
        elif op in (0x5B, 0x5C):
            step["target"] = _bip3_u16(rom, off + 1)
        elif op == 0x6B:
            step["index"] = rom[off + 1]
        elif op == 0x56:
            step["cond"] = rom[off + 1]
            step["retry"] = rom[off + 2]
        elif op in (0x57, 0x74):
            step["usec" if op == 0x74 else "msec"] = _bip3_u16(rom, off + 1)
        elif op in (0x47, 0x48):
            step["reg"] = _bip3_u32(rom, off + 1)
            step["mask"] = _bip3_u32(rom, off + 5)
        elif op == 0x6D:
            step["mask"] = rom[off + 1]
            step["value"] = rom[off + 2]
        elif op in (0x6E, 0x97):
            step["reg"] = _bip3_u32(rom, off + 1)
            step["mask"] = _bip3_u32(rom, off + 5)
            step["data"] = _bip3_u32(rom, off + 9)
        elif op == 0x73:
            step["mask"] = _bip3_u32(rom, off + 1)
            step["value"] = _bip3_u32(rom, off + 5)
        elif op == 0x75:
            step["cond"] = rom[off + 1]
        elif op == 0x77:
            step["reg"] = _bip3_u32(rom, off + 1)
            step["data"] = _bip3_u16(rom, off + 5)
        elif op == 0x7A:
            step["reg"] = _bip3_u32(rom, off + 1)
            step["data"] = _bip3_u32(rom, off + 5)
        elif op == 0x65:
            step["reg"] = _bip3_u32(rom, off + 1)
            step["data1"] = _bip3_u32(rom, off + 5)
            step["data2"] = _bip3_u32(rom, off + 9)
        elif op == 0x5A:
            step["reg"] = _bip3_u32(rom, off + 1)
            step["rom_off"] = _bip3_u16(rom, off + 5)
        elif op == 0x5F:
            step["sreg"] = _bip3_u32(rom, off + 1)
            step["shift"] = rom[off + 5]
            step["smask"] = _bip3_u32(rom, off + 6)
            step["sxor"] = _bip3_u32(rom, off + 10)
            step["dreg"] = _bip3_u32(rom, off + 14)
            step["dmask"] = _bip3_u32(rom, off + 18)
        elif op == 0x90:
            step["sreg"] = _bip3_u32(rom, off + 1)
            step["dreg"] = _bip3_u32(rom, off + 5)
        return step, off + size
    if op in _BIP3_VAR:
        name, kind, hdr, cnt_at, ent = _BIP3_VAR[op]
        if off + hdr > n:
            raise PascalUnlockError(f"BIP3 {name} at {off:#x} truncated")
        step = {"op": op, "name": name, "kind": kind, "size": hdr, "off": off}
        step["reg"] = _bip3_u32(rom, off + 1)
        if op == 0x8F:
            step["stride"] = rom[off + 5]
            cnt = rom[off + 6]
            total = cnt * ent * ram_group_count
        else:
            cnt = rom[off + cnt_at]
            total = cnt * ent
        if off + hdr + total > n:
            raise PascalUnlockError(
                f"BIP3 {name} at {off:#x} inline data ({total} B) past rom end")
        step["count"] = cnt
        step["groups"] = ram_group_count if op == 0x8F else 1
        step["size"] = hdr + total
        vals_n = cnt * ram_group_count if op == 0x8F else cnt
        step["values"] = [_bip3_u32(rom, off + hdr + 4 * i) for i in range(vals_n)]
        return step, off + step["size"]
    if op in _BIP3_TABLE_FIXED:
        name, size = _BIP3_TABLE_FIXED[op]
        if off + size > n:
            raise PascalUnlockError(f"BIP3 {name} at {off:#x} truncated")
        return ({"op": op, "name": name, "kind": "table", "size": size,
                 "off": off}, off + size)
    if op in _BIP3_TABLE_VAR:
        name, hdr, cnt_at, ent = _BIP3_TABLE_VAR[op]
        if off + hdr > n:
            raise PascalUnlockError(f"BIP3 {name} at {off:#x} truncated")
        cnt = rom[off + cnt_at]
        size = hdr + cnt * ent
        if off + size > n:
            raise PascalUnlockError(
                f"BIP3 {name} at {off:#x} inline data ({size - hdr} B) past rom end")
        return ({"op": op, "name": name, "kind": "table", "size": size,
                 "off": off, "count": cnt}, off + size)
    if op == 0x3A:  # GENERIC_CONDITION: unknown condition adds its size byte
        if off + 3 > n:
            raise PascalUnlockError(f"BIP3 GENERIC_CONDITION at {off:#x} truncated")
        cond, extra = rom[off + 1], rom[off + 2]
        size = 3 if cond in (0, 1, 2, 5, 7) else 3 + extra
        if off + size > n:
            raise PascalUnlockError(f"BIP3 GENERIC_CONDITION at {off:#x} truncated")
        return ({"op": op, "name": "GENERIC_CONDITION", "kind": "table",
                 "size": size, "off": off, "count": cond}, off + size)
    if op == 0x87:  # RAM_RESTRICT_PLL: 2 + 4 * ram_restrict_group_count
        size = 2 + 4 * max(ram_group_count, 1)
        if off + size > n:
            raise PascalUnlockError(f"BIP3 RAM_RESTRICT_PLL at {off:#x} truncated")
        return ({"op": op, "name": "RAM_RESTRICT_PLL", "kind": "table",
                 "size": size, "off": off}, off + size)
    if op == 0xAC:
        # Pascal PMU DEVINIT inline register condition (absent from the
        # host nouveau init.c interpreter): u32 reg, u32 mask, u32 value.
        # GP102/GP104 use it inside 0x75..0x72 blocks on OPT_INTERNAL_SKU
        # (0x213f4 & 1 == 1) and STATUS_OPT_GPC (0x21c1c & mask == top-GPC
        # bit). Read-only predicate: it gates execution, never writes.
        if off + 13 > n:
            raise PascalUnlockError(f"BIP3 COND_NV_REG at {off:#x} truncated")
        return ({"op": op, "name": "COND_NV_REG", "kind": "cond",
                 "size": 13, "off": off, "reg": _bip3_u32(rom, off + 1),
                 "mask": _bip3_u32(rom, off + 5),
                 "value": _bip3_u32(rom, off + 9)}, off + 13)
    if op == 0x9E:
        # Pascal PMU DEVINIT one-byte opcode (absent from host init.c);
        # seen before DONE at a called subroutine entry (GP102/104: 0x9e).
        # No operand, no MMIO write.
        return ({"op": op, "name": "OP_9E", "kind": "noop",
                 "size": 1, "off": off}, off + 1)
    if op == 0xAF:
        # Pascal PMU DEVINIT table-write opcode (absent from the host
        # nouveau init.c interpreter because Pascal scripts run on the PMU).
        # Layout read from GP102/GP104 VBIOS: u8 opcode, u8 row_count,
        # u8 nregs, nregs * u32 addresses, then row_count * nregs * u32
        # values (row-major). Record 0xaf in GP102 86.02.39.00.01:
        # count=48, nregs=6, 48 rows, size 0x49b, followed by 0x7a at
        # 0xbe96. Each row writes the nregs values to the nregs addresses.
        if off + 3 > n:
            raise PascalUnlockError(f"BIP3 ZM_REG_TABLE at {off:#x} truncated")
        count = rom[off + 1]
        nregs = rom[off + 2]
        hdr = 3 + 4 * nregs
        size = hdr + count * nregs * 4
        if off + size > n:
            raise PascalUnlockError(
                f"BIP3 ZM_REG_TABLE at {off:#x} inline data past rom end")
        addrs = [_bip3_u32(rom, off + 3 + 4 * i) for i in range(nregs)]
        values = [_bip3_u32(rom, off + hdr + 4 * i)
                  for i in range(count * nregs)]
        return ({"op": op, "name": "ZM_REG_TABLE", "kind": "write",
                 "size": size, "off": off, "count": count, "nregs": nregs,
                 "addrs": addrs, "values": values}, off + size)
    raise PascalUnlockError(
        f"BIP3 unknown opcode {op:#04x} at {off:#x} "
        f"(bytes {rom[off:off + 8].hex()})")


def _pascal_bit_i_data(rom):
    """Return (data_offset, token_length) for BIT 'I', or None."""
    for tid, _rev, ln, off in pascal_bit_tokens(rom):
        if tid == ord("I"):
            return off, ln
    return None


def _pascal_macro_table_ptr(rom):
    """nouveau init_macro_table: BIT 'I' data + 0x04 (u16, 0 = absent)."""
    got = _pascal_bit_i_data(rom)
    if got is None:
        return None
    data, ln = got
    if ln < 6 or data + 6 > len(rom):
        return None
    p = _bip3_u16(rom, data + 4)
    return p if p else None


def bip3_walk(rom, entry, ram_group_count=1):
    """Control-flow decode of the script from `entry` (read-only).

    Follows SUB_DIRECT/JUMP targets (both branches of a JUMP), decodes REPEAT
    bodies linearly (conditions gate writes instead of branching), expands
    multi-write opcodes into every (addr, value) pair they touch and expands
    0x5a indirect values from the rom. Overlapping instruction spans and
    indirect SUB (0x6b, needs the script table) fail closed. Returns a report
    dict:
      steps:    {offset: step} for every reachable instruction
      spans:    sorted list of (start, end) instruction byte spans
      targets:  set of call/jump targets (must not be patched over)
      writes:   [(name, addr, value_or_None, rmw)] for every MMIO write/rmw
      histogram: Counter of opcode names
    Raises PascalUnlockError on the first structural failure.
    """
    steps, targets, writes = {}, set(), []
    histogram = {}
    occupied = bytearray(len(rom))
    pending = [entry]
    seen_entries = set()
    while pending:
        frame = pending.pop()
        if frame in seen_entries:
            continue
        seen_entries.add(frame)
        off = frame
        for _ in range(2_000_000):
            if off >= len(rom):
                raise PascalUnlockError(f"BIP3 walk left the rom at {off:#x}")
            if off in steps:
                break  # converged into an already-decoded stream
            if occupied[off]:
                raise PascalUnlockError(
                    f"BIP3 walk target {off:#x} lands inside an already-decoded instruction")
            step, nxt = bip3_decode_step(rom, off, ram_group_count)
            size = step["size"]
            if off + size > len(rom):
                raise PascalUnlockError(f"BIP3 instruction at {off:#x} runs past the rom")
            if any(occupied[off:off + size]):
                raise PascalUnlockError(
                    f"BIP3 instruction at {off:#x} overlaps an earlier span")
            occupied[off:off + size] = b"\x01" * size
            steps[off] = step
            op, kind = step["op"], step["kind"]
            histogram[step["name"]] = histogram.get(step["name"], 0) + 1
            if op == 0x58:
                base = step["reg"]
                for i, v in enumerate(step["values"]):
                    writes.append((step["name"], (base + 4 * i) & 0xFFFF_FFFF, v, False))
            elif op == 0x91:
                # nouveau init_zm_reg_group: every value writes the same addr
                for v in step["values"]:
                    writes.append((step["name"], step["reg"], v, False))
            elif op == 0x8F:
                groups = max(ram_group_count, 1)
                for i in range(step["count"]):
                    addr = (step["reg"] + step["stride"] * i) & 0xFFFF_FFFF
                    for j in range(groups):
                        writes.append((step["name"], addr,
                                       step["values"][i * groups + j], False))
            elif op == 0xAF:
                nregs = step["nregs"]
                addrs = step["addrs"]
                vals = step["values"]
                for i in range(step["count"]):
                    for j in range(nregs):
                        writes.append((step["name"], addrs[j],
                                       vals[i * nregs + j], False))
            elif op == 0x65:
                writes.append((step["name"], step["reg"], step["data1"], False))
                writes.append((step["name"], step["reg"], step["data2"], False))
                writes.append((step["name"], 0x0018_4C, None, True))
                writes.append((step["name"], 0x0018_50, None, True))
            elif op == 0x5A:
                ro = step["rom_off"]
                if ro + 4 > len(rom):
                    raise PascalUnlockError(
                        f"BIP3 ZM_REG_INDIRECT at {off:#x} points outside the rom ({ro:#x})")
                writes.append((step["name"], step["reg"], _bip3_u32(rom, ro), False))
            elif op == 0x32:
                # IO_RESTRICT_PROG: init_wr32(reg, data[i == conf])
                reg = _bip3_u32(rom, off + 7)
                cnt = rom[off + 6]
                for i in range(cnt):
                    e = off + 11 + i * 4
                    if e + 4 > len(rom):
                        raise PascalUnlockError(
                            f"BIP3 IO_RESTRICT_PROG at {off:#x} table runs past rom")
                    writes.append((step["name"], reg, _bip3_u32(rom, e), False))
            elif op == 0x6F:
                # MACRO: BIT 'I' data + 0x04 macro table, entries addr/data u32.
                table = _pascal_macro_table_ptr(rom)
                if table is not None:
                    idx = rom[off + 1] if off + 1 < len(rom) else 0
                    e = table + idx * 8
                    if e + 8 > len(rom):
                        raise PascalUnlockError(
                            f"BIP3 MACRO at {off:#x} (idx {idx:#x}) table {table:#x} "
                            "entry outside rom")
                    writes.append((step["name"], _bip3_u32(rom, e),
                                   _bip3_u32(rom, e + 4), False))
            elif op == 0x96:
                # XLAT: init_mask(daddr, ~dmask, data) - arbitrary RMW target.
                writes.append((step["name"], _bip3_u32(rom, off + 8), None, True))
            elif kind in ("write", "rmw"):
                if "reg" in step:
                    val = step.get("data", step.get("data1"))
                    writes.append((step["name"], step["reg"], val, kind == "rmw"))
                elif op == 0x5F:
                    writes.append((step["name"], step["dreg"], None, True))
                elif op == 0x90:
                    writes.append((step["name"], step["dreg"], None, True))
            if op == 0x5B:
                targets.add(step["target"])
                pending.append(step["target"])
            elif op == 0x5C:
                targets.add(step["target"])
                pending.append(step["target"])
                pending.append(nxt)  # condition-disabled fallthrough
                break
            elif op == 0x6B:
                raise PascalUnlockError(
                    f"BIP3 indirect SUB (0x6b) at {off:#x} needs the script table - "
                    "refusing to walk")
            elif op == 0x71:
                break  # DONE ends this frame
            off = nxt
        else:
            raise PascalUnlockError(
                f"BIP3 frame at {frame:#x} exceeded the 2,000,000-step budget")
    spans = sorted((s["off"], s["off"] + s["size"]) for s in steps.values())
    return {"steps": steps, "spans": spans, "targets": targets,
            "writes": writes, "histogram": histogram}


def bip3_covered(spans, off):
    """True when `off` lies inside any decoded instruction span."""
    import bisect
    starts = [s for s, _ in spans]
    i = bisect.bisect_right(starts, off) - 1
    return i >= 0 and off < spans[i][1]


def _bip3_merge_spans(spans):
    """Merge overlapping/adjacent instruction spans (multi-script union)."""
    out = []
    for s, e in sorted(spans):
        if out and s <= out[-1][1]:
            if e > out[-1][1]:
                out[-1] = (out[-1][0], e)
        else:
            out.append((s, e))
    return out


def pascal_unlock_fuse_baseline(writes):
    """Normalize the stock script's NV_FUSE writes into the baseline that a
    patched image may keep. Stock devinit scripts legitimately program many
    OPT shadow registers (GP102 writes 0x21800..0x21a3c, etc.), so the strict
    unlock allowlist applies only to writes the patch adds."""
    out = set()
    for _name, raw_addr, val, rmw in writes:
        base = raw_addr & ~0x3
        core = base & 0x1FFF_FFFF
        if (base & 0xE000_0000) != 0:
            continue
        if PASCAL_FUSE_BASE <= core <= PASCAL_FUSE_END:
            out.add((core, val, rmw))
    return out


def pascal_unlock_fuse_gate(writes, baseline=None):
    """Validate the fuse-block writes of a decoded script (PR #653 rules).

    Allowed inside NV_FUSE 0x21000..0x21fff: FUSECTRL with one of the three
    whitelist values written as a plain non-RMW literal, the unlock allowlist
    (EN_SW_OVERRIDE, OPT_TPC_DISABLE, OPT_NVENC_DISABLE, the GP104 GPC/TPC/PES
    disable shadows + _CP mirrors, and the eight shadows) with the stock
    snapshot values the builder emits. RMW/indirect FUSECTRL writes are always refused (the
    firmware-only image lane has no host write hook). Anything else - and any
    FUSEWDATA/FUSEADDR/FUSETIME write in particular - refuses. `baseline`
    (from pascal_unlock_fuse_baseline on the stock script) additionally allows
    the stock script's own unchanged (address, value, rmw) fuse writes.
    Returns a list of human-readable violation strings (empty = clean).
    """
    v = []
    allowed = set(PASCAL_UNLOCK_FUSE_ALLOWED)
    for name, raw_addr, val, rmw in writes:
        # nouveau init_nvreg: clear low 2 bits; bits 31/30/29 are display
        # head/OR/link selectors adding runtime offsets. Normalize low bits and
        # refuse flag-mangled addresses that could resolve into NV_FUSE.
        base = raw_addr & ~0x3
        core = base & 0x1FFF_FFFF
        flagged = (base & 0xE000_0000) != 0
        if flagged:
            if core <= PASCAL_FUSE_END and core + 0x8000 > PASCAL_FUSE_BASE:
                v.append(f"{name} writes flag-mangled address {raw_addr:#010x} "
                         f"(core {core:#010x}) that can resolve into the NV_FUSE "
                         "block - refusing")
            continue
        addr = core
        if addr in PASCAL_UNLOCK_FUSECTRL_FORBIDDEN:
            v.append(f"{name} writes forbidden {addr:#010x}"
                     f" (FUSEADDR/FUSEWDATA/FUSETIME)")
        elif addr == PASCAL_UNLOCK_FUSECTRL:
            if rmw or val not in PASCAL_UNLOCK_FUSECTRL_VALUES:
                vs = "unknown" if val is None else f"{val:#010x}"
                v.append(f"{name} writes FUSECTRL={vs} (rmw={rmw}) - only a plain "
                         f"literal in {[hex(x) for x in PASCAL_UNLOCK_FUSECTRL_VALUES]} "
                         "allowed (CMD_WRITE=2 burns OTP)")
        elif (PASCAL_FUSE_BASE <= addr <= PASCAL_FUSE_END
              and addr not in allowed
              and not (baseline is not None
                       and (addr, val, rmw) in baseline)):
            v.append(f"{name} writes NV_FUSE-block {addr:#010x} "
                     "outside the unlock allowlist")
    return v


# --- BIT 'I' (devinit) structures -------------------------------------------

def pascal_bit_tokens(rom):
    """Yield (id, rev, length, offset) for every BIT token of a 256 KiB ROM.

    The BIT header (FF B8 'BIT' 00 + checksum) is located as in
    parse_prom_bit; token entries are (id u8, rev u8, len u16, off u16) at
    header_end + i * stride.
    """
    bit_off = None
    for a in range(0, min(len(rom), 0x2000), 2):
        if a + 6 > len(rom):
            break
        if (_bip3_u16(rom, a) == 0xB8FF and rom[a + 2:a + 6] == b"BIT\x00"):
            if a + 9 > len(rom):
                break
            hs = rom[a + 8]
            if hs >= 12 and a + hs <= len(rom) and (sum(rom[a:a + hs]) & 0xFF) == 0:
                bit_off = a
                break
    if bit_off is None or bit_off + 11 > len(rom):
        return []
    hdr = rom[bit_off + 8]
    stride = rom[bit_off + 9]
    count = rom[bit_off + 10]
    if not (6 <= stride <= 8):
        return []
    out = []
    for i in range(count):
        e = bit_off + hdr + i * stride
        if e + 6 > len(rom):
            break
        out.append((rom[e], rom[e + 1], _bip3_u16(rom, e + 2),
                    _bip3_u16(rom, e + 4)))
    return out


def pascal_devinit_structures(rom):
    """Locate the devinit ('I') token structures (nouveau init_table layout).

    Returns dict with 'data' (token data offset), 'script_table',
    'condition_table' (or None) and 'scripts' (list of script entry offsets
    from the script table; entry 0 is the main script - 0x85e1 on both
    GP104 86.04.50 and GP106 86.06.3C VBIOSes).
    """
    for tid, _rev, ln, off in pascal_bit_tokens(rom):
        if tid == ord("I"):
            data = off
            if data + 8 > len(rom):
                return None
            st = _bip3_u16(rom, data + 0)
            cond = _bip3_u16(rom, data + 6)
            scripts = []
            if st:
                for i in range(64):
                    e = st + 2 * i
                    if e + 2 > len(rom):
                        break
                    v = _bip3_u16(rom, e)
                    if v == 0:
                        break
                    scripts.append(v)
            # nouveau nvbios_post also runs init_unknown_script:
            # BIT 'I' data + 0x0e (u16) when token length >= 16.
            if ln >= 16 and data + 16 <= len(rom):
                unk = _bip3_u16(rom, data + 14)
                if unk and unk not in scripts:
                    scripts.append(unk)
            return {"data": data, "script_table": st or None,
                    "condition_table": cond or None, "scripts": scripts}
    return None


def pascal_condition_met(rom, cond_table, cond, rd32):
    """CONDITION/CONDITION_TIME evaluation (nouveau init_condition_met):
    12-byte entries (reg, mask, value); met == (rd(reg) & mask) == value."""
    if not cond_table:
        return False
    e = cond_table + cond * 12
    if e + 12 > len(rom):
        return False
    reg = _bip3_u32(rom, e)
    msk = _bip3_u32(rom, e + 4)
    val = _bip3_u32(rom, e + 8)
    if reg == 0:
        return False
    return (rd32(reg) & msk) == val


# --- host-replay interpreter -------------------------------------------------

class _Bip3RepeatEnd(Exception):
    def __init__(self, repend):
        self.repend = repend


class Bip3Vm:
    """Host-side BIP3 devinit interpreter (nouveau semantics, GPL-2.0
    behavior reference, independent implementation).

    Execution model (nvkm/subdev/bios/init.c): a 3-bit execute flag
    (bit0 outer, bit1 condition-disable, bit2 force); condition ops clear
    bit1 when unmet, RESUME clears it, writes are issued only when
    (execute==1) or (execute&5)==5. DONE (0x71) ends the current frame;
    SUB_DIRECT (0x5b) is a call. Reads outside execution return 0.

    The wr hook additionally enforces the PR #653 FUSECTRL whitelist and the
    NV_FUSE-block allowlist, so even a hostile/misparsed script cannot reach
    OTP programming through this class.
    """

    def __init__(self, rom, rd32, wr32, delay_us, *, condition_table=None,
                 ram_group_count=None, ram_group_index=None,
                 step_limit=1_000_000, liveness=None, shadow_expect=None):
        self.rom = rom
        self.rd32 = rd32
        self.wr32 = wr32
        self.delay_us = delay_us
        self.cond_table = condition_table
        self.ram_group_count = ram_group_count
        self.ram_group_index = ram_group_index
        self.step_limit = step_limit
        self.liveness = liveness          # optional () -> bool canary
        self.shadow_expect = shadow_expect or {}
        self.execute = 1                  # bit0 outer / bit1 cond / bit2 force
        self.steps = 0
        self.writes = []                  # (name, addr, value)
        self.errors = []

    def _exec(self):
        return (self.execute == 1) or ((self.execute & 5) == 5)

    def _exec_set(self, on):
        if on:
            self.execute &= ~2
        else:
            self.execute |= 2

    def _rd(self, reg):
        reg &= ~3
        if reg & ~0x00FF_FFFC:
            self.errors.append(f"suspicious register bits {reg:#010x}")
        if self._exec():
            return self.rd32(reg) & 0xFFFF_FFFF
        return 0

    def _wr(self, name, reg, value):
        reg &= ~3
        if not self._exec():
            return
        # PR #653 hard gates, enforced one layer below the builder validator:
        if reg in PASCAL_UNLOCK_FUSECTRL_FORBIDDEN:
            raise PascalUnlockError(
                f"replay refused: {name} writes {reg:#010x} "
                "(FUSEADDR/FUSEWDATA/FUSETIME - OTP programming path)")
        if reg == PASCAL_UNLOCK_FUSECTRL and \
                value not in PASCAL_UNLOCK_FUSECTRL_VALUES:
            raise PascalUnlockError(
                f"replay refused: {name} writes FUSECTRL={value:#010x}; "
                "only 0x04000000/0x04000003/0x00000000 allowed "
                "(CMD_WRITE=2 burns OTP permanently)")
        if (PASCAL_FUSE_BASE <= reg <= PASCAL_FUSE_END
                and reg != PASCAL_UNLOCK_FUSECTRL
                and reg not in PASCAL_UNLOCK_FUSE_ALLOWED):
            raise PascalUnlockError(
                f"replay refused: {name} writes NV_FUSE-block {reg:#010x} "
                "outside the unlock allowlist")
        self.wr32(reg, value)
        self.writes.append((name, reg, value))

    def _mask(self, name, reg, mask, data):
        if self._exec():
            cur = self.rd32(reg & ~3)
            self._wr(name, reg, (cur & mask) | data)

    def _tick(self):
        self.steps += 1
        if self.steps > self.step_limit:
            raise PascalUnlockError(f"replay exceeded {self.step_limit} steps")
        if self.liveness and (self.steps & 0x1FF) == 0 and not self.liveness():
            raise PascalUnlockError("replay aborted: liveness canary died "
                                    "(BAR0 view changed under us)")

    def _cond(self, cond):
        return pascal_condition_met(self.rom, self.cond_table, cond,
                                    lambda r: self.rd32(r & ~3))

    def _exec_force(self, on):
        if on:
            self.execute |= 4
        else:
            self.execute &= ~4

    def run(self, entry):
        if not entry:
            raise PascalUnlockError(
                "BIP3 entry offset 0 is the end-of-script sentinel "
                "(nouveau semantics) - scripts never live at rom offset 0")
        if self.ram_group_count is not None:
            if self.ram_group_count < 1:
                raise PascalUnlockError(
                    f"ram_group_count must be >= 1 (got {self.ram_group_count})")
            if self.ram_group_index is None:
                raise PascalUnlockError(
                    "ram_group_count given without ram_group index - refusing")
            if not (0 <= self.ram_group_index < self.ram_group_count):
                raise PascalUnlockError(
                    f"ram_group index {self.ram_group_index} >= count "
                    f"{self.ram_group_count} - wrong group writes wrong timings")
        try:
            self._frame(entry, False, 0)
        except _Bip3RepeatEnd:
            raise PascalUnlockError("dangling END_REPEAT at top level") from None
        return {"steps": self.steps, "writes": self.writes,
                "errors": self.errors}

    def _reset_op(self, name, reg, data1, data2):
        # nouveau init_reset: force-exec, mask 0x184c[0x0f00]=0, wr data1,
        # 10us, wr data2, restore 0x184c, mask 0x1850[bit0]=0
        save = self._rd(0x0018_4C)
        self._mask(name, 0x0018_4C, (~0x0F00) & 0xFFFF_FFFF, 0)
        self._wr(name, reg, data1)
        self.delay_us(10)
        self._wr(name, reg, data2)
        self._wr(name, 0x0018_4C, save)
        self._mask(name, 0x0018_50, (~1) & 0xFFFF_FFFF, 0)

    def _frame(self, off, in_repeat=False, depth=0):
        if depth > 64:
            raise PascalUnlockError(
                f"replay refused: call/repeat nesting exceeds 64 frames")
        while off:
            self._tick()
            step, nxt = bip3_decode_step(
                self.rom, off,
                self.ram_group_count or 1)
            op, kind = step["op"], step["kind"]
            if kind == "table":
                raise PascalUnlockError(
                    f"replay refused: opcode {step['name']} ({op:#04x}) at "
                    f"{off:#x} needs BIT side tables/hardware engines the "
                    "host replay does not model (decode-only class)")
            if op == 0x7A:  # ZM_REG
                data = step["data"]
                if step["reg"] == 0x200:  # nouveau: PMC_ENABLE keeps bit0
                    data |= 1
                self._wr(step["name"], step["reg"], data)
            elif op == 0x77:
                self._wr(step["name"], step["reg"], step["data"])
            elif op == 0x6E:
                self._mask(step["name"], step["reg"], step["mask"],
                           step["data"])
            elif op in (0x47, 0x48):
                cur = self._rd(step["reg"])
                if op == 0x47:
                    self._wr(step["name"], step["reg"], cur & ~step["mask"])
                else:
                    self._wr(step["name"], step["reg"], cur | step["mask"])
            elif op == 0x97:
                cur = self._rd(step["reg"])
                data = (cur & step["mask"]) | (((cur + step["data"]) & 0xFFFF_FFFF)
                                               & (~step["mask"] & 0xFFFF_FFFF))
                self._wr(step["name"], step["reg"], data)
            elif op == 0x65:
                self._exec_force(True)
                try:
                    self._reset_op(step["name"], step["reg"],
                                   step["data1"], step["data2"])
                finally:
                    self._exec_force(False)
            elif op == 0x5A:
                ro = step["rom_off"]
                if ro + 4 > len(self.rom):
                    raise PascalUnlockError(
                        f"BIP3 ZM_REG_INDIRECT at {off:#x} points outside the rom "
                        f"({ro:#x})")
                self._wr(step["name"], step["reg"], _bip3_u32(self.rom, ro))
            elif op == 0x5F:
                data = self._rd(step["sreg"])
                sh = step["shift"]
                if sh & 0x80:
                    # x86 shift-count masking (nouveau init_shift) mod 32
                    data = (data << ((0x100 - sh) & 31)) & 0xFFFF_FFFF
                else:
                    data = data >> (sh & 31)
                # nouveau init_mask(dreg, ~dmask, val) = (cur & dmask) | val
                self._mask(step["name"], step["dreg"], step["dmask"],
                           (data & step["smask"]) ^ step["sxor"])
            elif op == 0x90:
                self._wr(step["name"], step["dreg"], self._rd(step["sreg"]))
            elif op == 0x58:
                for i, v in enumerate(step["values"]):
                    self._wr(step["name"], (step["reg"] + 4 * i) & 0xFFFF_FFFF, v)
            elif op == 0x91:
                # nouveau init_zm_reg_group: every value writes the same addr
                for v in step["values"]:
                    self._wr(step["name"], step["reg"], v)
            elif op == 0x8F:
                if self.ram_group_count is None or self.ram_group_index is None:
                    raise PascalUnlockError(
                        "replay refused: RAM_RESTRICT_ZM_REG_GROUP at "
                        f"{off:#x} needs --ram-group-count/--ram-group "
                        "(wrong group writes wrong memory timing values)")
                base = off + 7
                addr = step["reg"]
                for i in range(step["count"]):
                    for j in range(self.ram_group_count):
                        v = _bip3_u32(self.rom, base + 4 * (
                            i * self.ram_group_count + j))
                        if j == self.ram_group_index:
                            self._wr(step["name"], addr, v)
                    addr = (addr + step["stride"]) & 0xFFFF_FFFF
                nxt = off + step["size"]
            elif op == 0x74:
                us = step["usec"]
                if self._exec():
                    self.delay_us(us)
            elif op == 0x57:
                if self._exec():
                    self.delay_us(step["msec"] * 1000)
            elif op == 0x5B:
                if self._exec():  # nouveau init_sub_direct is exec-gated
                    self._frame(step["target"], in_repeat, depth + 1)
            elif op == 0x5C:
                if self._exec():  # nouveau init_jump is exec-gated
                    off = step["target"]
                    continue
            elif op == 0x6B:
                raise PascalUnlockError(
                    f"replay refused: indirect SUB at {off:#x} needs the "
                    "script table (decode-only v1)")
            elif op == 0x71:
                return
            elif op == 0x72:
                self._exec_set(True)
            elif op == 0x38:
                self.execute ^= 2
            elif op == 0x73:
                strap = self.rd32(0x0010_1000) & 0xFFFF_FFFF
                if (strap & step["mask"]) != step["value"]:
                    self._exec_set(False)
            elif op == 0x6D:
                ram = self.rd32(0x0010_0000) & 0xFFFF_FFFF
                if (ram & step["mask"]) != step["value"]:
                    self._exec_set(False)
            elif op == 0x75:
                if not self._cond(step["cond"]):
                    self._exec_set(False)
            elif op == 0x56:
                if self._exec():
                    wait = min(step["retry"] * 50, 100)
                    while wait:
                        if self._cond(step["cond"]):
                            break
                        self.delay_us(20_000)
                        wait -= 1
                        self._tick()
                    else:
                        self._exec_set(False)
            elif op == 0x33:
                body = nxt
                repend = body
                for _ in range(step["count"]):
                    try:
                        self._frame(body, True, depth + 1)
                    except _Bip3RepeatEnd as e:
                        repend = e.repend
                nxt = repend
            elif op == 0x36:
                if in_repeat:
                    raise _Bip3RepeatEnd(nxt)
                # nouveau init_end_repeat outside a REPEAT is a no-op
            elif op in (0x63, 0x8C, 0x8D, 0x8E, 0x92):
                pass
            off = nxt
        return


# --- stock snapshot / payload builder / image patch ---------------------------

def pascal_unlock_stock(bar, die):
    """Read the stock unlock-surface registers (read-only).

    Returns dict with en_sw, opt_tpc_disable, opt_tpc_defective,
    status_opt_tpc[] (masked to die GPC count), gpc_fs[] and the eight
    shadow values (None when a read is poison). GP104/GP100 also carry the
    whole-GPC release surface (OPT_GPC/TPC/PES disable shadows + _CP
    mirrors, GPC/PES DEFECTIVE, STATUS_OPT_GPC/PES).

    GP100 policy for OPT_JTAGKEY_ACC_DIS (0x211f8): R--4R read-only (no
    shadow write) and L0 reads return 0xbadf5040 [PRIV_VIOLATION]. That exact
    poison is recorded as shadows[0]=None with jtagkey_shadow_poison=True;
    the planner refuses any other poison. Payload omits the write and
    readback skips the slot (documented constraint, not treated as 0/1).
    """
    n_gpc = len(die["widths"])

    def rd(a):
        v = bar.rd(a)
        return None if not _reg_readable(v) else v

    jtagkey_readonly = bool(die.get("skip_readonly_jtagkey_shadow"))
    jtagkey_poison = False
    jtagkey_raw = None
    shadows = {}
    for a in PASCAL_UNLOCK_SHADOWS:
        raw = bar.rd(a)
        if a == PASCAL_UNLOCK_SHADOWS[0] and jtagkey_readonly:
            jtagkey_raw = raw
            if _reg_readable(raw):
                shadows[a] = raw
            elif raw == 0xBADF_5040:
                shadows[a] = None
                jtagkey_poison = True
            else:
                shadows[a] = None  # unexpected poison -> planner refuses
        else:
            shadows[a] = raw if _reg_readable(raw) else None
    status = [rd(PASCAL_UNLOCK_STATUS_OPT_TPC + 4 * g) for g in range(n_gpc)]
    fs_raw = [bar.rd(PASCAL_UNLOCK_GPC_BASE + g * 0x8000 + 0x2608)
              for g in range(n_gpc)]
    fs = [v if _reg_readable(v) else None for v in fs_raw]
    out = {
        "en_sw": rd(PASCAL_UNLOCK_EN_SW),
        "opt_tpc_disable": rd(PASCAL_UNLOCK_OPT_TPC_DISABLE),
        "opt_tpc_defective": rd(PASCAL_UNLOCK_OPT_TPC_DEFECTIVE),
        "opt_nvenc_disable": rd(PASCAL_UNLOCK_OPT_NVENC_DISABLE),
        "opt_nvenc_defective": rd(PASCAL_UNLOCK_OPT_NVENC_DEFECTIVE),
        "status_opt_nvenc": rd(PASCAL_UNLOCK_STATUS_OPT_NVENC),
        "status_opt_tpc": status,
        "gpc_fs": fs,
        "gpc_fs_raw": fs_raw,
        "shadows": shadows,
        "jtagkey_shadow_skipped": jtagkey_readonly,
        "jtagkey_shadow_poison": jtagkey_poison,
        "jtagkey_shadow_raw": jtagkey_raw,
    }
    gpc_keys = ("opt_gpc_disable", "opt_gpc_disable_cp", "opt_tpc_disable_cp",
                "opt_pes_disable", "opt_pes_disable_cp", "opt_gpc_defective",
                "opt_pes_defective", "status_opt_gpc")
    if die.get("pes_slot_bits", 0) > 0:
        out.update({
            "opt_gpc_disable": rd(PASCAL_UNLOCK_OPT_GPC_DISABLE),
            "opt_gpc_disable_cp": rd(PASCAL_UNLOCK_OPT_GPC_DISABLE_CP),
            "opt_tpc_disable_cp": rd(PASCAL_UNLOCK_OPT_TPC_DISABLE_CP),
            "opt_pes_disable": rd(PASCAL_UNLOCK_OPT_PES_DISABLE),
            "opt_pes_disable_cp": rd(PASCAL_UNLOCK_OPT_PES_DISABLE_CP),
            "opt_gpc_defective": rd(PASCAL_UNLOCK_OPT_GPC_DEFECTIVE),
            "opt_pes_defective": rd(PASCAL_UNLOCK_OPT_PES_DEFECTIVE),
            "status_opt_gpc": rd(PASCAL_UNLOCK_STATUS_OPT_GPC),
            "status_opt_pes": [rd(PASCAL_UNLOCK_STATUS_OPT_PES + 4 * g)
                               for g in range(n_gpc)],
        })
    else:
        out.update({k: None for k in gpc_keys})
        out["status_opt_pes"] = None
    return out


def parse_pascal_release_tpc_selectors(spec):
    """Parse human-readable Pascal TPC selectors.

    One selector is ``GPC<g>,TPC<t>`` or ``GPC<g>.TPC<t>`` (also ``:`` and
    ``/``); multiple selectors may be separated by comma/semicolon/whitespace
    or passed via repeated CLI flags. Examples: ``GPC0,TPC1``,
    ``GPC0.TPC1,GPC5.TPC0``, ``GPC0,TPC1;GPC5,TPC0``.
    """
    def strip_prefix_ci(s, prefix):
        if len(s) >= len(prefix) and s[:len(prefix)].lower() == prefix.lower():
            return s[len(prefix):]
        return None

    def parse_num(what, raw):
        if not raw or not raw.isascii() or not raw.isdigit():
            raise PascalUnlockError(
                f"bad {what} {raw!r}: expected decimal digits")
        return int(raw, 10)

    def parse_compact(tok):
        sep = None
        for i, ch in enumerate(tok):
            if ch in ".:/":
                if sep is not None:
                    raise PascalUnlockError(
                        f"unrecognized TPC selector {tok!r} "
                        "(use GPC0,TPC1 or GPC0.TPC1)")
                sep = i
        if sep is None:
            return None
        left, right = tok[:sep], tok[sep + 1:]
        g_raw = strip_prefix_ci(left, "GPC")
        t_raw = strip_prefix_ci(right, "TPC")
        if g_raw is None or t_raw is None:
            raise PascalUnlockError(
                f"unrecognized TPC selector {tok!r} (expected GPC<g>,TPC<t>)")
        return (parse_num("GPC", g_raw), parse_num("TPC", t_raw))

    tokens = []
    cur = []
    for ch in spec:
        if ch in ",;\t\r\n ":
            if cur:
                tokens.append("".join(cur))
                cur = []
        else:
            cur.append(ch)
    if cur:
        tokens.append("".join(cur))
    out = []
    pending_gpc = None
    for tok in tokens:
        pair = parse_compact(tok)
        if pair is not None:
            if pending_gpc is not None:
                raise PascalUnlockError(
                    f"GPC{pending_gpc} has no TPC component before {tok!r} "
                    f"(expected GPC{pending_gpc},TPC<n>)")
            out.append(pair)
            continue
        g_raw = strip_prefix_ci(tok, "GPC")
        if g_raw is not None:
            if pending_gpc is not None:
                raise PascalUnlockError(
                    f"GPC{pending_gpc} has no TPC component before {tok!r} "
                    f"(expected GPC{pending_gpc},TPC<n>)")
            pending_gpc = parse_num("GPC", g_raw)
            continue
        t_raw = strip_prefix_ci(tok, "TPC")
        if t_raw is not None:
            if pending_gpc is None:
                raise PascalUnlockError(
                    f"TPC selector {tok!r} needs a preceding GPC<n> "
                    "(expected GPC0,TPC1)")
            out.append((pending_gpc, parse_num("TPC", t_raw)))
            pending_gpc = None
            continue
        raise PascalUnlockError(
            f"unrecognized TPC selector {tok!r} "
            "(expected GPC0,TPC1 or GPC0.TPC1)")
    if pending_gpc is not None:
        raise PascalUnlockError(
            f"GPC{pending_gpc} has no TPC component "
            f"(expected GPC{pending_gpc},TPC<n>)")
    if not out:
        raise PascalUnlockError("empty TPC selector list")
    return out


def pascal_release_tpc_mask(die, selectors):
    """Convert parsed (gpc, tpc) selectors into the raw release bitmask."""
    slot = die["tpc_slot_bits"]
    widths = die["widths"]
    mask = 0
    for g, t in selectors:
        if g < 0 or g >= len(widths):
            raise PascalUnlockError(
                f"GPC{g} out of range for {die['name']} "
                f"(valid GPC0..{len(widths) - 1})")
        width = widths[g]
        if t < 0 or t >= width:
            raise PascalUnlockError(
                f"GPC{g}.TPC{t} out of range for {die['name']} "
                f"(GPC{g} has {width} TPC: TPC0..{width - 1})")
        mask |= 1 << (slot * g + t)
    return mask


def resolve_pascal_release_mask(die, release_mask, selectors):
    """Resolve --release-mask / --release-tpc (mutually exclusive)."""
    if selectors:
        if release_mask is not None:
            raise PascalUnlockError(
                "--release-mask and --release-tpc are mutually exclusive")
        return pascal_release_tpc_mask(die, selectors)
    return release_mask


def pascal_unlock_plan(die, stock, release_mask=None):
    """Validate the stock state and derive the unlock plan + expected readback.

    Gates (PR #653 + GP104 lessons):
      - OPT_TPC_DISABLE must be nonzero (nothing to unlock otherwise)
      - every disabled TPC must be reachable (die TPC width per GPC)
      - release_mask=None releases every stock-disabled TPC; an explicit
        subset mask may only target stock-disabled, non-defective TPCs
      - OPT_TPC_DEFECTIVE bits must not overlap the released set, and
        DEFECTIVE=0 is NOT a health proof - the caller prints that warning
      - the eight shadows must be readable
      - EN_SW_OVERRIDE must start 0 (a 1 means already unlocked or not cold)
      - GP104 (pes_slot_bits=3, cp_mirror_subset=True): releasing every TPC
        bit of a fuse-disabled GPC also releases the whole GPC
        (OPT_GPC_DISABLE + CP mirror) and its PES bits (+ CP mirror) only
        when the stock cut and status map are fully self-consistent and no
        DEFECTIVE bit blocks it. CP mirrors may be subsets of the main masks
        (PR #674 P4000: all _CP=0), never supersets; mirrors are read back
        to the expected values too.
      - GP100 (pes_slot_bits=2, cp_mirror_subset=True): 6 GPC x 5 TPC x 2
        SM/TPC. CP mirrors may be subsets of the main masks (15fa evidence),
        never supersets; STATUS_OPT_GPC/TPC/PES must match the disable masks
        for every GPC. TPC-only releases still use the surface payload so
        zero-sense-reset GPC/PES shadows are restored and the CP mirror is
        updated. OPT_JTAGKEY_ACC_DIS (0x211f8) exact poison 0xbadf5040 is
        accepted as a read-protection constraint (write omitted/readback
        skipped); any other poison is refused.
    """
    slot = die["tpc_slot_bits"]
    widths = die["widths"]
    pes_w = die.get("pes_slot_bits", 0)
    pes_mask = (1 << pes_w) - 1 if pes_w else 0
    cp_subset = bool(die.get("cp_mirror_subset"))
    if stock["en_sw"] is None:
        raise PascalUnlockError("EN_SW_OVERRIDE unreadable - BAR0 poison")
    if stock["en_sw"] != 0:
        raise PascalUnlockError(
            f"EN_SW_OVERRIDE already {stock['en_sw']} - not a cold stock card "
            "(-EALREADY; reset or power-cycle first)")
    mask = stock["opt_tpc_disable"]
    if mask is None:
        raise PascalUnlockError("OPT_TPC_DISABLE unreadable")
    if mask == 0:
        raise PascalUnlockError(
            "OPT_TPC_DISABLE=0 - no TPC is fuse-disabled on this card")
    if stock["opt_tpc_defective"] is None:
        raise PascalUnlockError(
            "OPT_TPC_DEFECTIVE unreadable - cannot prove the defect gate")
    valid_mask = 0
    for g, width in enumerate(widths):
        valid_mask |= ((1 << width) - 1) << (slot * g)
    if mask & ~valid_mask:
        raise PascalUnlockError(
            f"OPT_TPC_DISABLE {mask:#x} has bits outside the die geometry "
            f"({len(widths)} GPCs x {slot}-bit slots)")
    if release_mask is None:
        release_mask = mask
    if release_mask < 0 or release_mask > 0xFFFF_FFFF:
        raise PascalUnlockError(
            f"release mask {release_mask:#x} is outside the u32 range")
    if release_mask & ~valid_mask:
        raise PascalUnlockError(
            f"release mask {release_mask:#x} has bits outside the {die['name']} "
            "geometry")
    if release_mask & ~mask:
        raise PascalUnlockError(
            f"release mask {release_mask:#x} attempts to release TPCs that "
            f"are not disabled in stock OPT_TPC_DISABLE {mask:#x}")
    defective = stock["opt_tpc_defective"]
    per_gpc = {}
    released = 0
    for g, width in enumerate(widths):
        rel = (release_mask >> (slot * g)) & ((1 << width) - 1)
        def_g = (defective >> (slot * g)) & ((1 << width) - 1)
        if rel & def_g:
            raise PascalUnlockError(
                f"GPC{g}: released TPCs {rel:#x} overlap OPT_TPC_DEFECTIVE "
                f"{def_g:#x} - a defect-marked TPC must not be enabled")
        per_gpc[g] = rel
        released += bin(rel).count("1")
    for a, v in stock["shadows"].items():
        if v is None:
            if (a == PASCAL_UNLOCK_SHADOWS[0]
                    and die.get("skip_readonly_jtagkey_shadow")):
                if stock.get("jtagkey_shadow_raw") != 0xBADF_5040:
                    raise PascalUnlockError(
                        f"GP100 shadow {a:#x} OPT_JTAGKEY_ACC_DIS read "
                        f"{stock.get('jtagkey_shadow_raw')} - expected "
                        "PRIV_VIOLATION poison 0xbadf5040 (documented R--4R "
                        "read-protection constraint); refusing unexpected poison")
                continue
            raise PascalUnlockError(f"shadow {a:#x} unreadable - cannot "
                                    "snapshot/restore the Row 0/1 set")

    # GP104/GP100 surface: every field must be readable before planning or
    # verifying a release.
    surface = None
    status_pes = None
    if pes_w > 0:
        need = (
            ("opt_gpc_disable", "OPT_GPC_DISABLE"),
            ("opt_gpc_disable_cp", "OPT_GPC_DISABLE_CP"),
            ("opt_tpc_disable_cp", "OPT_TPC_DISABLE_CP"),
            ("opt_pes_disable", "OPT_PES_DISABLE"),
            ("opt_pes_disable_cp", "OPT_PES_DISABLE_CP"),
            ("opt_gpc_defective", "OPT_GPC_DEFECTIVE"),
            ("opt_pes_defective", "OPT_PES_DEFECTIVE"),
            ("status_opt_gpc", "STATUS_OPT_GPC"),
        )
        surface = {}
        for key, label in need:
            v = stock.get(key)
            if v is None:
                raise PascalUnlockError(
                    f"{label} unreadable - cannot plan/verify {die['name']} "
                    "whole-GPC surface release")
            surface[key] = v
        status_pes = stock.get("status_opt_pes")
        if (not isinstance(status_pes, (list, tuple))
                or len(status_pes) < len(widths)
                or any(v is None for v in status_pes[:len(widths)])):
            raise PascalUnlockError(
                "STATUS_OPT_PES_GPC unreadable - cannot verify readback")

    if surface is not None and cp_subset:
        # GP100 (15fa evidence): mirrors may be subsets but never supersets;
        # status must agree with the disable masks for every GPC.
        gpc_mask = (1 << len(widths)) - 1
        if surface["opt_gpc_disable"] & ~gpc_mask:
            raise PascalUnlockError(
                f"OPT_GPC_DISABLE {surface['opt_gpc_disable']:#x} has bits "
                f"outside the {die['name']} geometry")
        if surface["opt_gpc_disable_cp"] & ~surface["opt_gpc_disable"]:
            raise PascalUnlockError(
                f"OPT_GPC_DISABLE_CP {surface['opt_gpc_disable_cp']:#x} is not "
                f"a subset of OPT_GPC_DISABLE "
                f"{surface['opt_gpc_disable']:#x} - CP mirror inconsistent, "
                "refusing surface release")
        if surface["opt_tpc_disable_cp"] & ~mask:
            raise PascalUnlockError(
                f"OPT_TPC_DISABLE_CP {surface['opt_tpc_disable_cp']:#x} is not "
                f"a subset of OPT_TPC_DISABLE {mask:#x} - CP mirror "
                "inconsistent, refusing surface release")
        if surface["opt_pes_disable_cp"] & ~surface["opt_pes_disable"]:
            raise PascalUnlockError(
                f"OPT_PES_DISABLE_CP {surface['opt_pes_disable_cp']:#x} is not "
                f"a subset of OPT_PES_DISABLE "
                f"{surface['opt_pes_disable']:#x} - CP mirror inconsistent, "
                "refusing surface release")
        if (surface["status_opt_gpc"] & gpc_mask) != (
                surface["opt_gpc_disable"] & gpc_mask):
            raise PascalUnlockError(
                f"STATUS_OPT_GPC={surface['status_opt_gpc']:#x} does not "
                f"match OPT_GPC_DISABLE={surface['opt_gpc_disable']:#x} for "
                f"the {die['name']} geometry - inconsistent stock readback, "
                "refusing surface release")
        if surface["opt_pes_disable"] & ~((1 << (pes_w * len(widths))) - 1):
            raise PascalUnlockError(
                f"OPT_PES_DISABLE {surface['opt_pes_disable']:#x} has bits "
                f"outside the {die['name']} geometry")
        for g, width in enumerate(widths):
            wmask = (1 << width) - 1
            tpc_slot = (mask >> (slot * g)) & wmask
            if stock["status_opt_tpc"][g] & wmask != tpc_slot:
                raise PascalUnlockError(
                    f"GPC{g}: STATUS_OPT_TPC_GPC{g}="
                    f"{stock['status_opt_tpc'][g]:#x} does not match "
                    f"OPT_TPC_DISABLE slot {tpc_slot:#x} - inconsistent stock "
                    "readback, refusing surface release")
            pes_shift = pes_w * g
            pes_slot = (surface["opt_pes_disable"] >> pes_shift) & pes_mask
            if status_pes[g] & pes_mask != pes_slot:
                raise PascalUnlockError(
                    f"GPC{g}: STATUS_OPT_PES_GPC{g}={status_pes[g]:#x} does "
                    f"not match OPT_PES_DISABLE slot {pes_slot:#x} - "
                    "inconsistent stock readback, refusing surface release")

    released_gpcs = 0
    released_pes = 0
    whole = [False] * len(widths)
    if surface is not None:
        for g, width in enumerate(widths):
            wmask = (1 << width) - 1
            gpc_disabled = bool((surface["opt_gpc_disable"] >> g) & 1)
            if not gpc_disabled or per_gpc[g] != wmask:
                continue
            pes_shift = pes_w * g
            pes_slot = (surface["opt_pes_disable"] >> pes_shift) & pes_mask
            if not cp_subset:
                # Dies without cp_mirror_subset require CP mirrors to equal
                # the main masks exactly. GP100/GP104 allow subsets; those
                # were validated above.
                if surface["opt_gpc_disable_cp"] != surface["opt_gpc_disable"]:
                    raise PascalUnlockError(
                        f"GPC{g}: OPT_GPC_DISABLE_CP "
                        f"{surface['opt_gpc_disable_cp']:#x} != OPT_GPC_DISABLE "
                        f"{surface['opt_gpc_disable']:#x} - CP mirror inconsistent, "
                        "refusing whole-GPC release")
                if surface["opt_tpc_disable_cp"] != mask:
                    raise PascalUnlockError(
                        f"GPC{g}: OPT_TPC_DISABLE_CP "
                        f"{surface['opt_tpc_disable_cp']:#x} != OPT_TPC_DISABLE "
                        f"{mask:#x} - CP mirror inconsistent, refusing whole-GPC "
                        "release")
                if surface["opt_pes_disable_cp"] != surface["opt_pes_disable"]:
                    raise PascalUnlockError(
                        f"GPC{g}: OPT_PES_DISABLE_CP "
                        f"{surface['opt_pes_disable_cp']:#x} != OPT_PES_DISABLE "
                        f"{surface['opt_pes_disable']:#x} - CP mirror inconsistent, "
                        "refusing whole-GPC release")
            if per_gpc[g] != wmask or (
                    (mask >> (slot * g)) & ((1 << width) - 1)) != wmask:
                raise PascalUnlockError(
                    f"GPC{g}: OPT_TPC_DISABLE slot is not the full {wmask:#x} "
                    "mask - stock cut is not a clean whole-GPC disable, "
                    "refusing release")
            if pes_slot != pes_mask:
                raise PascalUnlockError(
                    f"GPC{g}: OPT_PES_DISABLE slot {pes_slot:#x} is not the "
                    f"full {pes_mask:#x} mask - stock cut is not a clean "
                    "whole-GPC disable, refusing release")
            if not ((surface["status_opt_gpc"] >> g) & 1):
                raise PascalUnlockError(
                    f"GPC{g}: STATUS_OPT_GPC={surface['status_opt_gpc']:#x} "
                    f"does not show the GPC disabled while OPT_GPC_DISABLE="
                    f"{surface['opt_gpc_disable']:#x} does - inconsistent "
                    "stock readback, refusing release")
            if stock["status_opt_tpc"][g] & wmask != wmask:
                raise PascalUnlockError(
                    f"GPC{g}: STATUS_OPT_TPC_GPC{g}="
                    f"{stock['status_opt_tpc'][g]:#x} does not show all TPCs "
                    f"disabled while OPT_TPC_DISABLE={mask:#x} does - "
                    "inconsistent stock readback, refusing release")
            if status_pes[g] & pes_mask != pes_mask:
                raise PascalUnlockError(
                    f"GPC{g}: STATUS_OPT_PES_GPC{g}={status_pes[g]:#x} does "
                    f"not show all PES disabled while OPT_PES_DISABLE="
                    f"{surface['opt_pes_disable']:#x} does - inconsistent "
                    "stock readback, refusing release")
            if (surface["opt_gpc_defective"] >> g) & 1:
                raise PascalUnlockError(
                    f"GPC{g}: OPT_GPC_DEFECTIVE="
                    f"{surface['opt_gpc_defective']:#x} marks this GPC "
                    "defective - refusing release")
            pes_def = (surface["opt_pes_defective"] >> pes_shift) & pes_mask
            if pes_def:
                raise PascalUnlockError(
                    f"GPC{g}: released PES {pes_mask:#x} overlap "
                    f"OPT_PES_DEFECTIVE {pes_def:#x} - defect-marked PES must "
                    "stay off")
            released_gpcs |= 1 << g
            released_pes |= pes_mask << pes_shift
            whole[g] = True

    fs_vals = stock["gpc_fs"]
    if len(fs_vals) < len(widths):
        raise PascalUnlockError("GPC_FS snapshot shorter than die geometry")
    for g in range(len(widths)):
        if stock["status_opt_tpc"][g] is None:
            raise PascalUnlockError(
                f"GPC{g} STATUS_OPT_TPC/GPC_FS unreadable - cannot verify readback")
    fs_readable = [f for f in fs_vals[:len(widths)] if f is not None]
    if any(f is None for f in fs_vals[:len(widths)]):
        if surface is not None:
            # Only a FLOORSWEPT poison (0xbadf20xx) on a fuse-disabled/absent
            # GPC aperture may be skipped (GP104 GPC3 0xbadf2023, issue #703;
            # GP100 GPU1 GPC5 0xbadf2025). A transient active-GPC BADF after
            # a PnP restart (e.g. 0xbadf1300) must fail the strict snapshot.
            raw = stock.get("gpc_fs_raw")
            if not isinstance(raw, (list, tuple)) or len(raw) < len(widths):
                raise PascalUnlockError(
                    "GPC_FS raw poison snapshot missing - cannot distinguish "
                    "FLOORSWEPT disabled apertures from transient BADF")
            allow_dead = (
                surface["opt_gpc_disable"] != 0
                and len(fs_readable) > 0
                and all((raw[g] & 0xFFFFFF00) == 0xBADF2000
                        for g in range(len(widths))
                        if fs_vals[g] is None))
            if not allow_dead:
                for g, f in enumerate(fs_vals[:len(widths)]):
                    if f is None:
                        raise PascalUnlockError(
                            f"GPC{g} STATUS_OPT_TPC/GPC_FS unreadable "
                            f"(raw {raw[g]:#010x}) - cannot verify readback")
        # Non-surface dies (GP102/GP106/GP107/GP108): PGRAPH can be gated so
        # GPC_FS is poison at stock. The expected low byte is derivable from
        # OPT_TPC_DISABLE + die geometry; the real GPC_FS readback is still
        # attempted after the driver re-enables PGRAPH.
    fs_high = (fs_readable[0] & ~0xFF) if fs_readable else 0x0004_0000
    exp_status = []
    exp_fs = []
    for g, width in enumerate(widths):
        s = stock["status_opt_tpc"][g]
        exp_status.append(s & ~per_gpc[g] & ((1 << width) - 1))
        if whole[g]:
            # A released GPC re-enumerates with all TPCs live (step4d:
            # FS_GPC=0x00040005 on all four GPCs), not stock_low + live.
            exp_fs.append((fs_high & ~0xFF) | width)
            continue
        f = fs_vals[g]
        if f is None:
            if surface is None:
                wmask = (1 << width) - 1
                stock_disabled = (mask >> (slot * g)) & wmask
                after_disabled = stock_disabled & ~per_gpc[g]
                low = width - bin(after_disabled).count("1")
                exp_fs.append((fs_high & ~0xFF) | low)
            else:
                exp_fs.append(None)
            continue
        # observed model (PR #653): low byte counts live TPCs
        exp_fs.append((f & ~0xFF) | (((f & 0xFF)
                                      + bin(per_gpc[g]).count("1")) & 0xFF))
    # PR #674 NVENC1 unlock: clear disabled, non-defective bits of
    # OPT_NVENC_DISABLE (DATA[1:0], stock 2 -> 0). Defect-marked engines stay
    # disabled; an unreadable snapshot leaves NVENC untouched without
    # blocking the TPC unlock.
    opt_nv = stock.get("opt_nvenc_disable")
    def_nv = stock.get("opt_nvenc_defective")
    stat_nv = stock.get("status_opt_nvenc")
    if opt_nv is not None and def_nv is not None and stat_nv is not None:
        rel_nv = opt_nv & 0x3 & ~(def_nv & 0x3)
        nv_after = opt_nv & ~rel_nv
        nv_status = stat_nv & ~rel_nv
    else:
        rel_nv = 0
        nv_after = opt_nv
        nv_status = stat_nv
    plan = {"released_per_gpc": per_gpc, "released_tpcs": released,
            "expected_opt_tpc_disable": mask & ~release_mask,
            "expected_status": exp_status,
            "expected_gpc_fs": exp_fs,
            "nvenc_release": rel_nv,
            "expected_opt_nvenc_disable": nv_after,
            "expected_status_nvenc": nv_status}
    if surface is not None:
        exp_status_pes = []
        for g in range(len(widths)):
            rel = ((released_pes >> (pes_w * g)) & pes_mask) if pes_w else 0
            exp_status_pes.append(status_pes[g] & ~rel & pes_mask)
        plan.update({
            "gpc_release_mask": released_gpcs,
            "pes_release_mask": released_pes,
            "surface_payload": bool(released_gpcs != 0
                                    or die.get("surface_payload_always")),
            "expected_opt_gpc_disable":
                surface["opt_gpc_disable"] & ~released_gpcs,
            "expected_opt_gpc_disable_cp":
                surface["opt_gpc_disable_cp"] & ~released_gpcs,
            "expected_opt_tpc_disable_cp":
                surface["opt_tpc_disable_cp"] & ~release_mask,
            "expected_opt_pes_disable":
                surface["opt_pes_disable"] & ~released_pes,
            "expected_opt_pes_disable_cp":
                surface["opt_pes_disable_cp"] & ~released_pes,
            "expected_status_gpc":
                surface["status_opt_gpc"] & ~released_gpcs,
            "expected_status_pes": exp_status_pes,
        })
    else:
        plan.update({
            "gpc_release_mask": None,
            "pes_release_mask": None,
            "surface_payload": False,
            "expected_opt_gpc_disable": None,
            "expected_opt_gpc_disable_cp": None,
            "expected_opt_tpc_disable_cp": None,
            "expected_opt_pes_disable": None,
            "expected_opt_pes_disable_cp": None,
            "expected_status_gpc": None,
            "expected_status_pes": None,
        })
    return plan


def pascal_unlock_payload_bytes(stock, opt_tpc_after=0, *, plan=None):
    """Assemble the zero-sense payload steps as raw BIP3 bytes.

    Sequence exactly as PR #653 run 2 (all inside the devinit script, before
    the stock enumeration): FUSECTRL PD_CTRL idle -> PD_CTRL+SENSE_CTRL ->
    5 ms -> FUSECTRL clear -> 5 ms -> EN_SW_OVERRIDE=1 -> OPT_TPC_DISABLE=0
    -> the eight shadows restored to stock. opt_tpc_after overrides the
    OPT_TPC_DISABLE write value (partial-release diagnostic runs).

    For a surface release (`plan["surface_payload"]`) the six disable
    shadows + _CP mirrors are emitted as three contiguous 0x58 pairs and the
    last four shadows as one 0x58 sequence. GP104: 142 B without NVENC /
    151 B with NVENC, whole-GPC releases only (partial diagnostics stay on
    the legacy 123-byte payload). GP100: always the surface payload (even
    TPC-only releases restore GPC/PES and clear the CP mirror), and the
    read-only OPT_JTAGKEY_ACC_DIS (0x211f8) shadow write is omitted: 133 B
    without NVENC / 142 B with NVENC. A surface stock requires an explicit
    plan (fail closed rather than emitting a legacy payload that silently
    omits the GPC/PES/CP writes).
    """
    if plan is None and (stock.get("opt_gpc_disable")
                         or stock.get("jtagkey_shadow_skipped")):
        raise PascalUnlockError(
            "whole-GPC/surface release requires an unlock plan (pass "
            "plan=...) - refusing to build a legacy payload that omits "
            "OPT_GPC/PES/CP/surface writes")
    skip_jtagkey = bool(stock.get("jtagkey_shadow_skipped"))
    out = bytearray()

    def zm(reg, val):
        out.extend([0x7A])
        out.extend(reg.to_bytes(4, "little"))
        out.extend(val.to_bytes(4, "little"))

    def sleep_us(us):
        out.extend([0x74])
        out.extend(us.to_bytes(2, "little"))

    def seq(base, values):
        out.extend([0x58])
        out.extend(base.to_bytes(4, "little"))
        out.append(len(values))
        for v in values:
            out.extend(v.to_bytes(4, "little"))

    if plan is not None and plan.get("surface_payload"):
        zm(PASCAL_UNLOCK_FUSECTRL, 0x0400_0000)
        zm(PASCAL_UNLOCK_FUSECTRL, 0x0400_0003)
        sleep_us(5000)
        zm(PASCAL_UNLOCK_FUSECTRL, 0x0000_0000)
        sleep_us(5000)
        zm(PASCAL_UNLOCK_EN_SW, 1)
        # Contiguous pairs: 0x21350/0x21354, 0x2122c/0x21230, 0x21690/0x21694.
        seq(PASCAL_UNLOCK_OPT_GPC_DISABLE,
            [plan["expected_opt_gpc_disable"],
             plan["expected_opt_tpc_disable"]])
        seq(PASCAL_UNLOCK_OPT_GPC_DISABLE_CP,
            [plan["expected_opt_gpc_disable_cp"],
             plan["expected_opt_tpc_disable_cp"]])
        seq(PASCAL_UNLOCK_OPT_PES_DISABLE,
            [plan["expected_opt_pes_disable"],
             plan["expected_opt_pes_disable_cp"]])
        if plan.get("nvenc_release"):
            zm(PASCAL_UNLOCK_OPT_NVENC_DISABLE,
               plan["expected_opt_nvenc_disable"])
        head = (PASCAL_UNLOCK_SHADOWS[1:4] if skip_jtagkey
                else PASCAL_UNLOCK_SHADOWS[:4])
        for a in head:
            zm(a, stock["shadows"][a])
        seq(PASCAL_UNLOCK_SHADOWS[4],
            [stock["shadows"][a] for a in PASCAL_UNLOCK_SHADOWS[4:]])
        return bytes(out)

    zm(PASCAL_UNLOCK_FUSECTRL, 0x0400_0000)
    zm(PASCAL_UNLOCK_FUSECTRL, 0x0400_0003)
    sleep_us(5000)
    zm(PASCAL_UNLOCK_FUSECTRL, 0x0000_0000)
    sleep_us(5000)
    zm(PASCAL_UNLOCK_EN_SW, 1)
    zm(PASCAL_UNLOCK_OPT_TPC_DISABLE, opt_tpc_after)
    opt_nv = stock.get("opt_nvenc_disable")
    def_nv = stock.get("opt_nvenc_defective")
    stat_nv = stock.get("status_opt_nvenc")
    rel_nv = 0
    if opt_nv is not None and def_nv is not None and stat_nv is not None:
        rel_nv = opt_nv & 0x3 & ~(def_nv & 0x3)
    if rel_nv:
        # PR #674: and when present, the four consecutive 0x2163c..0x21648
        # shadows are restored with one 0x58 sequence so the whole payload is
        # 118 B and still fits the two GP104/GP102 padding slots (123 B after
        # CALL/DONE seams).
        zm(PASCAL_UNLOCK_OPT_NVENC_DISABLE, opt_nv & ~rel_nv)
        for a in PASCAL_UNLOCK_SHADOWS[:4]:
            zm(a, stock["shadows"][a])
        out.extend([0x58])
        out.extend(PASCAL_UNLOCK_SHADOWS[4].to_bytes(4, "little"))
        out.append(4)
        for a in PASCAL_UNLOCK_SHADOWS[4:]:
            out.extend(stock["shadows"][a].to_bytes(4, "little"))
    else:
        for a in PASCAL_UNLOCK_SHADOWS:
            zm(a, stock["shadows"][a])
    return bytes(out)


def pascal_unlock_two_pass_payload1(stock, plan):
    """PR #674 two-pass pass 1: zero-sense + EN_SW + NVENC + shadows.

    109 B on GP104/P4000 (100 B on GP100 omitting read-only 0x211f8);
    fits the P4000 100+31 B padding budget (123 B after CALL/DONE seams).
    No GPC/TPC/PES writes: pass 2 applies them after the preserving
    XVE SW_RESET.
    """
    skip_jtagkey = bool(stock.get("jtagkey_shadow_skipped"))
    nv = plan.get("expected_opt_nvenc_disable")
    if nv is None:
        raise PascalUnlockError("two-pass stage1 requires expected_opt_nvenc_disable")
    out = bytearray()

    def zm(reg, val):
        out.extend([0x7A])
        out.extend(reg.to_bytes(4, "little"))
        out.extend(val.to_bytes(4, "little"))

    def sleep_us(us):
        out.extend([0x74])
        out.extend(us.to_bytes(2, "little"))

    zm(PASCAL_UNLOCK_FUSECTRL, 0x0400_0000)
    zm(PASCAL_UNLOCK_FUSECTRL, 0x0400_0003)
    sleep_us(5000)
    zm(PASCAL_UNLOCK_FUSECTRL, 0x0000_0000)
    sleep_us(5000)
    zm(PASCAL_UNLOCK_EN_SW, 1)
    zm(PASCAL_UNLOCK_OPT_NVENC_DISABLE, nv)
    head = (PASCAL_UNLOCK_SHADOWS[1:4] if skip_jtagkey
            else PASCAL_UNLOCK_SHADOWS[:4])
    for a in head:
        zm(a, stock["shadows"][a])
    out.extend([0x58])
    out.extend(PASCAL_UNLOCK_SHADOWS[4].to_bytes(4, "little"))
    out.append(4)
    for a in PASCAL_UNLOCK_SHADOWS[4:]:
        out.extend(stock["shadows"][a].to_bytes(4, "little"))
    return bytes(out)


def pascal_unlock_two_pass_payload2(plan):
    """PR #674 two-pass pass 2 (NO zero-sense): writes EN_SW=1 and final
    GPC/TPC/PES/CP/NVENC targets; SW_RESET preserved the Row0/1 gate,
    shadows and EN_SW from pass 1. At most 60 B."""
    out = bytearray()

    def zm(reg, val):
        out.extend([0x7A])
        out.extend(reg.to_bytes(4, "little"))
        out.extend(val.to_bytes(4, "little"))

    def seq(base, values):
        out.extend([0x58])
        out.extend(base.to_bytes(4, "little"))
        out.append(len(values))
        for v in values:
            out.extend(v.to_bytes(4, "little"))

    zm(PASCAL_UNLOCK_EN_SW, 1)
    if plan.get("surface_payload"):
        seq(PASCAL_UNLOCK_OPT_GPC_DISABLE,
            [plan["expected_opt_gpc_disable"],
             plan["expected_opt_tpc_disable"]])
        seq(PASCAL_UNLOCK_OPT_GPC_DISABLE_CP,
            [plan["expected_opt_gpc_disable_cp"],
             plan["expected_opt_tpc_disable_cp"]])
        seq(PASCAL_UNLOCK_OPT_PES_DISABLE,
            [plan["expected_opt_pes_disable"],
             plan["expected_opt_pes_disable_cp"]])
        if plan.get("nvenc_release"):
            zm(PASCAL_UNLOCK_OPT_NVENC_DISABLE,
               plan["expected_opt_nvenc_disable"])
    else:
        zm(PASCAL_UNLOCK_OPT_TPC_DISABLE,
            plan["expected_opt_tpc_disable"])
        if plan.get("nvenc_release"):
            zm(PASCAL_UNLOCK_OPT_NVENC_DISABLE,
               plan["expected_opt_nvenc_disable"])
    return bytes(out)


def pascal_load_payload_file(path):
    """Load a raw BIP3 instruction stream (falcgen bip3-gen --out output).

    Only write/RMW/delay instructions are accepted; the stream must not end
    with DONE (the ROM patcher adds its own CALL/DONE seams). Upper bound
    65535 bytes matches the 16-bit BIP3 CALL/JUMP target range.
    """
    try:
        with open(path, "rb") as f:
            data = f.read()
    except OSError as e:
        raise PascalUnlockError(
            f"--payload-file {path}: cannot read: {e}") from e
    if not data:
        raise PascalUnlockError(f"--payload-file {path}: file is empty")
    if len(data) > 0xFFFF:
        raise PascalUnlockError(
            f"--payload-file {path}: {len(data)} B exceeds the 65535-byte "
            "BIP3 CALL/JUMP target range")
    off = 0
    while off < len(data):
        try:
            step, nxt = bip3_decode_step(data, off, 1)
        except PascalUnlockError as e:
            raise PascalUnlockError(
                f"--payload-file {path}: decode error at {off:#x}: {e}") from e
        if step["kind"] not in ("write", "rmw", "delay"):
            raise PascalUnlockError(
                f"--payload-file {path}: instruction {step['name']} at "
                f"{off:#x} is not a write/RMW/delay (expected raw "
                "`falcgen bip3-gen --out` output without trailing DONE/"
                "control ops)")
        if nxt <= off:
            raise PascalUnlockError(
                f"--payload-file {path}: decoder made no progress at {off:#x}")
        off = nxt
    if off != len(data):
        raise PascalUnlockError(
            f"--payload-file {path}: instruction stream overruns file "
            f"(end {off:#x}, {len(data)} B)")
    return data


def pascal_payload_expect_en_sw(payload):
    """Expected EN_SW_OVERRIDE after a payload runs (0 or 1)."""
    want = 0
    off = 0
    while off < len(payload):
        step, nxt = bip3_decode_step(payload, off, 1)
        if (step["kind"] == "write"
                and step.get("reg") == PASCAL_UNLOCK_EN_SW
                and step.get("data") == 1):
            want = 1
        off = nxt
    return want


def pascal_find_free_runs(rom, walk, lo, hi, min_len=8):
    """Find patchable 0x71 padding runs in [lo, hi).

    A run qualifies only when no decoded instruction covers it and no
    call/jump target points into it (0x71 padding doubles as legitimate
    no-op call targets - clobbering one changes stock behavior). Spans are
    non-overlapping (walk refuses overlap); starts are precomputed for
    O(log n) coverage checks.
    """
    import bisect
    spans = walk["spans"]
    starts = [s for s, _ in spans]
    targets = walk["targets"]

    def covered(off):
        i = bisect.bisect_right(starts, off) - 1
        return i >= 0 and off < spans[i][1]

    runs = []
    i = lo
    n = len(rom)
    while i < hi and i < n:
        if rom[i] == 0x71 and not covered(i) and i not in targets:
            j = i
            while j < hi and j < n and rom[j] == 0x71 and not covered(j) \
                    and j not in targets:
                j += 1
            if j - i >= min_len:
                runs.append((i, j))
            i = j
        else:
            i += 1
    return runs


def pascal_patch_image(rom, stock, *, entry=None, ram_group_count=1,
                       chunk_join=True, plan=None, payload=None):
    """Build the patched VBIOS image (PR #653 run-2 shape).

    - decode + validate the stock script from the BIT 'I' entry
    - place the zero-sense payload into verified-free 0x71 padding runs,
      chained with CALL+DONE seams, and redirect the first reachable
      entry-stub CALL at it (the last seam CALLs the displaced CALL target,
      so it runs before stock main and stock behavior is preserved)
    - repair the image-chain checksums (nvoc rule: additive sum == 0 per
      chained image)
    - re-decode and re-validate the finished image (FUSECTRL whitelist,
      fuse-block allowlist) before returning it

    `plan` (from pascal_unlock_plan) is required for GP104 whole-GPC release
    payloads; without it such a stock fails closed rather than emitting a
    legacy payload that omits the GPC/PES/CP writes. Returns
    (patched_rom, report_dict). Raises PascalUnlockError with zero side
    effects on any gate.
    """
    rom = bytearray(rom)
    structs = pascal_devinit_structures(rom)
    if structs is None or not structs["scripts"]:
        raise PascalUnlockError(
            "no BIT 'I' (devinit) token or empty script table in this ROM")
    if entry is None:
        entry = structs["scripts"][0]

    def _walk_all(img):
        # nouveau nvbios_post runs every BIT 'I' script-table entry: walk
        # all of them so coverage and the fuse gate see every script.
        main = bip3_walk(img, entry, ram_group_count)
        spans = list(main["spans"])
        targets = set(main["targets"])
        writes = list(main["writes"])
        for s in structs["scripts"]:
            if s == entry:
                continue
            sub = bip3_walk(img, s, ram_group_count)
            spans.extend(sub["spans"])
            targets |= sub["targets"]
            writes.extend(sub["writes"])
        return {"steps": main["steps"], "spans": _bip3_merge_spans(spans),
                "targets": targets, "writes": writes,
                "histogram": main["histogram"]}

    walk = _walk_all(bytes(rom))
    if not walk["steps"]:
        raise PascalUnlockError("script decode produced zero steps")
    fuse_baseline = pascal_unlock_fuse_baseline(walk["writes"])
    violations = pascal_unlock_fuse_gate(walk["writes"], fuse_baseline)
    if violations:
        raise PascalUnlockError("stock script already violates the fuse "
                                "gate: " + "; ".join(violations))

    # Entry stub: follow JUMP chains to the first real CALL and redirect
    # that CALL to the payload. Each chunk seam is CALL next + DONE; the last
    # seam CALLs the original CALL target so its DONE returns to entry+3 and
    # the rest of the stock stub runs unchanged. This guarantees zero-sense
    # executes before stock devinit. Any other entry shape is refused.
    entry_call = None
    orig_entry_target = None
    off = entry
    for _ in range(64):
        if off >= len(rom):
            break
        step, nxt = bip3_decode_step(bytes(rom), off, ram_group_count)
        if step["op"] == 0x5B:
            t = step["target"]
            if t == 0 or t >= len(rom):
                break
            entry_call = off
            orig_entry_target = t
            break
        elif step["op"] == 0x5C:
            if step["target"] == 0 or step["target"] >= len(rom):
                break
            off = step["target"]
            continue
        else:
            raise PascalUnlockError(
                f"entry stub at {entry:#x} is not a CALL/JUMP chain "
                f"(opcode {step['op']:#04x}); cannot guarantee the payload "
                "runs before stock devinit")
    if entry_call is None or entry_call + 3 > len(rom) or orig_entry_target is None:
        raise PascalUnlockError(
            "entry stub has no reachable CALL to redirect (unexpected geometry)")

    if payload is None:
        opt_after = (plan.get("expected_opt_tpc_disable", 0)
                     if plan is not None else 0)
        payload = pascal_unlock_payload_bytes(stock, opt_after, plan=plan)
    if not payload:
        raise PascalUnlockError("payload is empty")
    if len(payload) > 0xFFFF:
        raise PascalUnlockError(
            f"payload is {len(payload)} B, exceeding the 65535-byte BIP3 "
            "CALL/JUMP target range")
    expect_en_sw = pascal_payload_expect_en_sw(payload)
    max_off = max(e for _, e in walk["spans"])
    hi = min(len(rom), max_off + 0x200)
    runs = pascal_find_free_runs(bytes(rom), walk, entry, hi, min_len=8)
    # prefer the largest runs; pack payload (+ joint/done overhead) into them.
    # Split only on instruction boundaries: the seam inserts a 3-byte CALL +
    # 1-byte DONE, so cutting mid-instruction would execute operand bytes as
    # opcodes on hardware (payload uses ZM_REG / TIME / 0x58 sequence ops).
    boundaries = []
    boff = 0
    while boff < len(payload):
        step, nxt = bip3_decode_step(payload, boff, 1)
        if step["kind"] not in ("write", "rmw", "delay"):
            raise PascalUnlockError(
                f"internal: unlock payload instruction {step['name']} at "
                f"{boff:#x} is not a write/delay")
        boff = nxt
        if boff > len(payload):
            raise PascalUnlockError(
                "internal: unlock payload instruction overruns payload")
        boundaries.append(boff)
    runs.sort(key=lambda r: -(r[1] - r[0]))
    placed = []
    pos = 0
    for start, end in runs:
        if pos >= len(payload):
            break
        capacity = (end - start) - (4 if chunk_join else 0)
        limit = min(pos + capacity, len(payload))
        fit = [b for b in boundaries if pos < b <= limit]
        if not fit:
            continue
        take_end = max(fit)
        placed.append((start, payload[pos:take_end]))
        pos = take_end
    if pos < len(payload):
        caps = ", ".join(f"{s:#x}..{e:#x} ({e - s} B)" for s, e in runs)
        raise PascalUnlockError(
            f"not enough free padding for the {len(payload)}-byte payload "
            f"(placed {pos}; provably free 0x71 runs: {caps or 'none'}) - "
            "refusing rather than omitting writes; wrong ROM/geometry or a "
            "payload that needs more free areas")

    # Write chunks. Connectors are CALL (0x5B) + DONE (0x71): the real PMU
    # DEVINIT VM was observed to hang on a JUMP (0x5C) seam. The last chunk
    # CALLs the displaced entry CALL target; its DONE returns to entry+3.
    chunk_addrs = [start for start, _data in placed]
    if any(a > 0xFFFF for a in chunk_addrs) or orig_entry_target > 0xFFFF:
        raise PascalUnlockError(
            "patch address exceeds the 16-bit BIP3 CALL/JUMP target range "
            f"(chunks {[hex(a) for a in chunk_addrs]}, entry target {orig_entry_target:#x})")
    patch_spans = []
    for idx, (start, data) in enumerate(placed):
        end = start + len(data)
        patch_spans.append((start, end + 4))
        rom[start:start + len(data)] = data
        target = (chunk_addrs[idx + 1] if idx + 1 < len(placed)
                  else orig_entry_target)
        # CALL next chunk / target; the DONE after the CALL unwinds one frame.
        # The real PMU DEVINIT VM was observed to hang on a JUMP (0x5C) seam.
        rom[end] = 0x5B
        rom[end + 1:end + 3] = target.to_bytes(2, "little")
        rom[end + 3] = 0x71
    rom[entry_call] = 0x5B
    rom[entry_call + 1:entry_call + 3] = chunk_addrs[0].to_bytes(2, "little")

    # checksum repair over the image chain (nvoc repair_image_checksums rule)
    repaired = _pascal_repair_checksums(rom)

    # re-decode + re-validate the finished image (all script-table entries)
    walk2 = _walk_all(bytes(rom))
    violations2 = pascal_unlock_fuse_gate(walk2["writes"], fuse_baseline)
    if violations2:
        raise PascalUnlockError("patched image failed re-validation: "
                                + "; ".join(violations2))
    hist2 = walk2["histogram"]
    return bytes(rom), {
        "entry": entry, "entry_call": entry_call,
        "orig_entry_target": orig_entry_target,
        "expect_en_sw": expect_en_sw,
        "payload_len": len(payload), "chunks": placed,
        "patch_spans": patch_spans,
        "checksums_repaired": repaired,
        "stock_steps": len(walk["steps"]), "patched_steps": len(walk2["steps"]),
        "histogram": hist2,
        "fuse_writes": [w for w in walk2["writes"]
                        if PASCAL_FUSE_BASE <= w[1] <= PASCAL_FUSE_END],
    }


def _pascal_repair_checksums(rom):
    """Per-image additive checksum repair (== 0 mod 256) over the legacy
    image chain (nvoc vbios image_chain rule: legacy 55 AA -> EFI -> NPDS
    successors; the patched devinit bytes live inside a chained image)."""
    repaired = 0
    curr = 0
    for _ in range(16):
        info = _prom_pcir_info_at(bytes(rom), curr, require_sig=(curr == 0))
        if info is None:
            break
        ln = info["image_len"]
        if ln and curr + ln <= len(rom):
            s = (sum(rom[curr:curr + ln]) - rom[curr + ln - 1]) & 0xFF
            want = (-s) & 0xFF
            if rom[curr + ln - 1] != want:
                rom[curr + ln - 1] = want
                repaired += 1
        if info["code_type"] == 0xE0 or ln == 0:
            break
        curr += ln
    return repaired


# --- trailer / oracle 车道（vbios= 镜像交付用） --------------------------------

PASCAL_UNLOCK_TRAILER_LEN = 48  # 3 x 16 B 槽（H0 / H1 / H1'，GP104/GP106 实测）


def pascal_find_trailer(rom, walk, entry):
    """脚本主体后的 48 B 尾部（H0/H1 校验值）定位。

    启发式：脚本最大覆盖偏移之后，跳过 0x71 padding，紧接的 48 B 密集块
    即尾部候选（PR #653：0xd27d 处 48 B，容器终于 0xd2ad）。真机首跑可
    --trailer-offset 覆盖。
    """
    max_off = max((e for _, e in walk["spans"]), default=0)
    i = max_off
    n = len(rom)
    while i < n and rom[i] == 0x71:
        i += 1
    if i + PASCAL_UNLOCK_TRAILER_LEN > n:
        return None
    blk = rom[i:i + PASCAL_UNLOCK_TRAILER_LEN]
    if all(b == 0 for b in blk) or all(b == 0x71 for b in blk):
        return None  # 全零/全 padding 不是尾部
    return i


def pascal_walk_all_scripts(rom, entry, ram_group_count):
    """Union walk over all BIT 'I' scripts (script table + unknown script)."""
    structs = pascal_devinit_structures(rom)
    if structs is None or not structs["scripts"]:
        raise PascalUnlockError("no BIT 'I' (devinit) script table")
    main = bip3_walk(rom, entry, ram_group_count)
    spans = list(main["spans"])
    targets = set(main["targets"])
    writes = list(main["writes"])
    for s in structs["scripts"]:
        if s == entry:
            continue
        sub = bip3_walk(rom, s, ram_group_count)
        spans.extend(sub["spans"])
        targets |= sub["targets"]
        writes.extend(sub["writes"])
    return {"steps": main["steps"], "spans": _bip3_merge_spans(spans),
            "targets": targets, "writes": writes,
            "histogram": main["histogram"]}


def _pascal_validate_trailer_location(candidate, trailer_off, pmu_plan,
                                      patch_spans):
    """The 48 B trailer must be inside the uploaded boot-scripts blob and
    must not overlap any patch span."""
    t = trailer_off
    if t < 0 or t + PASCAL_UNLOCK_TRAILER_LEN > len(candidate):
        raise PascalUnlockError(f"trailer offset {t:#x} out of range")
    if not _pascal_pmu_contains(pmu_plan, t, PASCAL_UNLOCK_TRAILER_LEN):
        raise PascalUnlockError(
            f"trailer {t:#x}..{t + PASCAL_UNLOCK_TRAILER_LEN:#x} is outside the "
            f"uploaded boot-scripts blob {pmu_plan['scripts_addr']:#x}.."
            f"{pmu_plan['scripts_addr'] + pmu_plan['scripts_len']:#x}")
    for s, e in patch_spans:
        if t < e and s < t + PASCAL_UNLOCK_TRAILER_LEN:
            raise PascalUnlockError(
                f"trailer {t:#x}..{t + PASCAL_UNLOCK_TRAILER_LEN:#x} overlaps "
                f"patch span {s:#x}..{e:#x}")
    blk = candidate[t:t + PASCAL_UNLOCK_TRAILER_LEN]
    if all(b == 0 for b in blk) or all(b == 0x71 for b in blk):
        raise PascalUnlockError("trailer block is all-zero/all-0x71 padding")


def _pascal_build_final_image(candidate, trailer_off, h0, h1, entry, rgc,
                              entry_call, patch_spans):
    """Write captured H0/H1 into trailer slots 0/1/2, repair checksums and
    re-validate walk + fuse gate + PMU upload plan (parity with Rust)."""
    final_img = pascal_make_image_variant(candidate, trailer_off, "final", h0, h1)
    cand_walk = pascal_walk_all_scripts(candidate, entry, rgc)
    baseline = pascal_unlock_fuse_baseline(cand_walk["writes"])
    walk2 = pascal_walk_all_scripts(final_img, entry, rgc)
    viol = pascal_unlock_fuse_gate(walk2["writes"], baseline)
    if viol:
        raise PascalUnlockError("final image failed fuse gate: " + "; ".join(viol))
    final_plan = _pascal_pmu_plan(final_img, entry)
    if not _pascal_pmu_contains(final_plan, entry_call, 3):
        raise PascalUnlockError("final image entry CALL outside uploaded boot-scripts blob")
    for s, e in patch_spans:
        if not _pascal_pmu_contains(final_plan, s, e - s):
            raise PascalUnlockError(
                f"final image patch span {s:#x}..{e:#x} outside uploaded boot-scripts blob")
    return final_img, final_plan


def pascal_make_image_variant(rom_patched, trailer_off, mode, h0=None, h1=None):
    """oracle 三态镜像构造（镜像车道专用）。

    - calib：尾部三槽全部写坏（快速拒绝，脚本不跑；GP106 实测 0.31:0xffff:
      2780，0.04-0.08 s）——用于定位 PMU DMEM 里的检查值槽位；
    - probe：恢复 stock 尾部（补丁脚本算出的 H 与 stock 不符 → 拒，但新算
      值落在同一 DMEM 槽位）；
    - final：把 probe 捕获的 h0/h1 写入槽 0/1/2（PR #653：final 镜像把
      0x4e0 捕获值同时用于其余两槽）。
    """
    rom = bytearray(rom_patched)
    t = trailer_off
    if t is None or t < 0 or t + PASCAL_UNLOCK_TRAILER_LEN > len(rom):
        raise PascalUnlockError(
            f"trailer offset {t!r} is outside the image (len {len(rom):#x})")
    if mode == "calib":
        for i in range(PASCAL_UNLOCK_TRAILER_LEN):
            rom[t + i] ^= 0xA5
    elif mode == "probe":
        pass  # 已是 stock 尾部（pascal_patch_image 不动尾部）
    elif mode == "final":
        if h0 is None or h1 is None or len(h0) != 16 or len(h1) != 16:
            raise PascalUnlockError("final 需要 16 字节 h0/h1")
        rom[t:t + 16] = h0
        rom[t + 16:t + 32] = h1
        rom[t + 32:t + 48] = h1
    else:
        raise PascalUnlockError(f"unknown oracle mode {mode!r}")
    _pascal_repair_checksums(rom)
    return bytes(rom)


# --- PMU Falcon DMEM 端口读（oracle 检查值捕获） -------------------------------

PASCAL_UNLOCK_PMU_BASE = 0x0010_A000
PASCAL_UNLOCK_PMU_DMEMC = PASCAL_UNLOCK_PMU_BASE + 0x1C0
PASCAL_UNLOCK_PMU_DMEMD = PASCAL_UNLOCK_PMU_BASE + 0x1C4


def pmu_dmem_read(bar, start, length, *, addr_shift=0, aincr=0):
    """经 Falcon DMEMC/DMEMD 数据端口读 PMU DMEM（只写端口指针寄存器）。

    addr_shift：DMEMC 地址字段单位（0=字节 / 2=字；真机首跑用
    --pmu-dmem-dump 对拍两种编码）。aincr：自增位候选（0 或 0x02000000，
    与 IMEMC AINCR 同位）。逐 dword 写指针再读，避免依赖自增语义。
    """
    out = bytearray()
    for off in range(start, start + length, 4):
        bar.wr(PASCAL_UNLOCK_PMU_DMEMC, (off >> addr_shift) | aincr)
        v = bar.rd(PASCAL_UNLOCK_PMU_DMEMD)
        # Do not abort the window on a single scrub/poison word: after a
        # probe refusal the DMEM window contains live app data, the BRSS
        # marker and digests mixed with untouched DEAD5EC* scrub slots.
        out.extend(v.to_bytes(4, "little"))
    return bytes(out)


def pmu_dmem_find(bar, pattern, window=(0x400, 0x800)):
    """在 PMU DMEM 窗口搜 16 字节模式（oracle 槽位定位）。

    依次尝试 (addr_shift, aincr) 编码组合，返回 (offset, encoding) 或
    None。读回含 poison 的编码视为不可用。
    """
    for shift in (0, 2):
        for aincr in (0, 0x0200_0000):
            try:
                blob = pmu_dmem_read(bar, window[0], window[1] - window[0],
                                     addr_shift=shift, aincr=aincr)
            except PascalUnlockError:
                continue
            idx = blob.find(pattern)
            if idx >= 0:
                return window[0] + idx, (shift, aincr)
    return None, None


# --- PMU DEVINIT upload/run（PR #653/#665 实际载具：nouveau gm200_devinit_post） ---
#
# Pascal BIT 'I' boot scripts（BIP3）由 PMU DEVINIT application（BIT 'p'
# ucode type 0x04）解释执行；宿主 L0 直接写 EN_SW_OVERRIDE/OPT_* 会被 PLM
# 拒绝。replay 车道必须把 app + BIT 'I' tables + boot scripts 上传到 PMU
# 0x10a000 寄存器块，再触发执行并等待 mailbox bit 0x2000。BIP3 解码/walk 仍
# 用于离线补丁与 FUSECTRL 白名单校验；不再用宿主 VM 代写 GPU 寄存器。

PASCAL_UNLOCK_PMU_MAILBOX0 = PASCAL_UNLOCK_PMU_BASE + 0x040
PASCAL_UNLOCK_PMU_CPUCTL = PASCAL_UNLOCK_PMU_BASE + 0x100
PASCAL_UNLOCK_PMU_BOOTVEC = PASCAL_UNLOCK_PMU_BASE + 0x104
PASCAL_UNLOCK_PMU_EXEC_CTL = PASCAL_UNLOCK_PMU_BASE + 0x10C
PASCAL_UNLOCK_PMU_IMEMC = PASCAL_UNLOCK_PMU_BASE + 0x180
PASCAL_UNLOCK_PMU_IMEMD = PASCAL_UNLOCK_PMU_BASE + 0x184
PASCAL_UNLOCK_PMU_IMEM_OFFSET = PASCAL_UNLOCK_PMU_BASE + 0x188
PASCAL_UNLOCK_PMU_SCTL = PASCAL_UNLOCK_PMU_BASE + 0x240
PASCAL_UNLOCK_PMU_IMEM_PLM = PASCAL_UNLOCK_PMU_BASE + 0x280
PASCAL_UNLOCK_PMU_CPLM = PASCAL_UNLOCK_PMU_BASE + 0x288
PASCAL_UNLOCK_PMU_SCTL_PLM = PASCAL_UNLOCK_PMU_BASE + 0x298
# NV_PPWR_FALCON_ENGINE: GP102..GP108 PMU PRI/Falcon reset (bit 0 hold,
# cleared to release; closed driver _nv052252rm / Host XVE SW_RESET docs).
PASCAL_UNLOCK_PMU_ENGINE_RESET = PASCAL_UNLOCK_PMU_BASE + 0x3C0


def _pascal_bios_ctx(rom):
    """(image0_size, delta) implementing nouveau nvbios_addr adjustment."""
    info0 = _prom_pcir_info_at(rom, 0, require_sig=True)
    image0_size = info0["image_len"] if info0 else 0
    delta = 0
    if info0 is not None and image0_size:
        curr = 0
        for i in range(16):
            info = _prom_pcir_info_at(rom, curr, require_sig=(curr == 0))
            if info is None:
                break
            if info["code_type"] == 0xE0:
                delta = curr - image0_size
                break
            nxt = curr + info["image_len"]
            if info["image_len"] == 0 or nxt >= len(rom):
                break
            curr = nxt
    return image0_size, delta


def _pascal_bios_phys(rom, ctx, addr):
    image0_size, delta = ctx
    a = addr
    if delta and image0_size and addr >= image0_size:
        a = addr + delta
    if a < 0 or a >= len(rom):
        raise PascalUnlockError(
            f"ROM address {addr:#x} out of range (mapped {a:#x}, ROM {len(rom)} B)")
    return a


def _pascal_bios_rd(rom, ctx, addr, size):
    p = _pascal_bios_phys(rom, ctx, addr)
    if p + size > len(rom):
        raise PascalUnlockError(f"ROM {size}-byte read OOB at {addr:#x}")
    return int.from_bytes(rom[p:p + size], "little")


def _pascal_bios_check_dwords(rom, ctx, addr, length):
    i = 0
    while i < length:
        _pascal_bios_rd(rom, ctx, addr + i, 4)
        i += 4


def pascal_ramcfg_group_count(rom):
    """nouveau nvbios_ramcfg_count: BIT 'M' token RAM config group count."""
    ctx = _pascal_bios_ctx(rom)
    for tid, rev, ln, off in pascal_bit_tokens(rom):
        if tid != ord("M"):
            continue
        try:
            if rev == 1 and ln >= 5:
                v = _pascal_bios_rd(rom, ctx, off + 2, 1)
            elif rev == 2 and ln >= 3:
                v = _pascal_bios_rd(rom, ctx, off, 1)
            else:
                return None
        except PascalUnlockError:
            return None
        return v if v else None
    return None


def _pascal_pmu_app(rom, ctx, app_type):
    tok = None
    for tid, rev, ln, off in pascal_bit_tokens(rom):
        if tid == ord("p"):
            tok = (rev, ln, off)
            break
    if tok is None:
        raise PascalUnlockError("no BIT 'p' (PMU ucode) token")
    rev, ln, off = tok
    if rev != 2 or ln < 4:
        raise PascalUnlockError(
            f"BIT 'p' token version/length {rev}/{ln} unsupported (need v2, len>=4)")
    tbl = _pascal_bios_rd(rom, ctx, off, 4)
    if tbl == 0:
        raise PascalUnlockError("BIT 'p' ucode table pointer is zero")
    hdr = _pascal_bios_rd(rom, ctx, tbl + 1, 1)
    stride = _pascal_bios_rd(rom, ctx, tbl + 2, 1)
    cnt = _pascal_bios_rd(rom, ctx, tbl + 3, 1)
    if hdr < 4 or stride < 6:
        raise PascalUnlockError(
            f"BIT 'p' ucode table header invalid (hdr={hdr}, stride={stride}, cnt={cnt})")
    for idx in range(cnt):
        e = tbl + hdr + idx * stride
        if _pascal_bios_rd(rom, ctx, e, 1) != app_type:
            continue
        desc = _pascal_bios_rd(rom, ctx, e + 2, 4)
        if desc == 0:
            continue

        def rd(o, _desc=desc):
            return _pascal_bios_rd(rom, ctx, _desc + o, 4)

        init_addr_pmu = rd(0x08)
        args_addr_pmu = rd(0x0C)
        boot_pmu_base = rd(0x10)
        boot_rel_start = rd(0x18)
        boot_rel_end = rd(0x1C)
        if boot_rel_end < boot_rel_start:
            raise PascalUnlockError(
                f"PMU app {app_type:#04x}: boot end {boot_rel_end:#x} < "
                f"start {boot_rel_start:#x}")
        boot_size = boot_rel_end - boot_rel_start
        boot_addr_pmu = (boot_pmu_base + boot_rel_start) & 0xFFFF_FFFF
        boot_addr = desc + 0x30
        code_addr = boot_addr + boot_size
        code_addr_pmu = (boot_addr_pmu + boot_size) & 0xFFFF_FFFF
        code_size = rd(0x20)
        data_addr = boot_addr + rd(0x24)
        data_addr_pmu = rd(0x28)
        data_size = rd(0x2C)
        for a, n in ((boot_addr, boot_size), (code_addr, code_size),
                     (data_addr, data_size)):
            _pascal_bios_check_dwords(rom, ctx, a, n)
        return {
            "app_type": app_type,
            "boot_addr": boot_addr, "boot_size": boot_size,
            "boot_addr_pmu": boot_addr_pmu,
            "code_addr": code_addr, "code_size": code_size,
            "code_addr_pmu": code_addr_pmu,
            "data_addr": data_addr, "data_size": data_size,
            "data_addr_pmu": data_addr_pmu,
            "init_addr_pmu": init_addr_pmu, "args_addr_pmu": args_addr_pmu,
        }
    raise PascalUnlockError(
        f"PMU ucode app type {app_type:#04x} not found in BIT 'p' table ({cnt} entries)")


def _pascal_pmu_code_writes(length):
    dwords = (length + 3) // 4
    if dwords == 0:
        return 1
    n = 1 + dwords
    n += (dwords + 63) // 64
    rem = dwords % 64
    if rem:
        n += 64 - rem
    return n


def _pascal_pmu_data_writes(length):
    return 1 + (length + 3) // 4


def _pascal_pmu_upload_writes(app):
    return (_pascal_pmu_code_writes(app["boot_size"])
            + _pascal_pmu_code_writes(app["code_size"])
            + _pascal_pmu_data_writes(app["data_size"])
            + 3)


def _pascal_pmu_plan(rom, entry):
    ctx = _pascal_bios_ctx(rom)
    itok = None
    for tid, rev, ln, off in pascal_bit_tokens(rom):
        if tid == ord("I"):
            itok = (rev, ln, off)
            break
    if itok is None:
        raise PascalUnlockError("no BIT 'I' token")
    irev, ilen, ioff = itok
    if irev != 1 or ilen < 0x1C:
        raise PascalUnlockError(
            f"BIT 'I' version/length {irev}/{ilen} unsupported "
            "(need v1, len>=0x1c for PMU devinit)")
    tables_addr = _pascal_bios_rd(rom, ctx, ioff + 0x14, 2)
    tables_len = _pascal_bios_rd(rom, ctx, ioff + 0x16, 2)
    scripts_addr = _pascal_bios_rd(rom, ctx, ioff + 0x18, 2)
    scripts_len = _pascal_bios_rd(rom, ctx, ioff + 0x1A, 2)
    if scripts_len == 0:
        raise PascalUnlockError("BIT 'I' boot-scripts length is zero")
    _pascal_bios_check_dwords(rom, ctx, tables_addr, tables_len)
    _pascal_bios_check_dwords(rom, ctx, scripts_addr, scripts_len)
    if not (scripts_addr <= entry < scripts_addr + scripts_len):
        raise PascalUnlockError(
            f"devinit entry {entry:#x} is outside the uploaded boot-scripts "
            f"blob {scripts_addr:#x}..{scripts_addr + scripts_len:#x}")
    app = _pascal_pmu_app(rom, ctx, 0x04)
    try:
        preos = _pascal_pmu_app(rom, ctx, 0x01)
    except PascalUnlockError:
        preos = None
    devinit_writes = (_pascal_pmu_upload_writes(app) + 2
                      + _pascal_pmu_data_writes(tables_len) + 2
                      + _pascal_pmu_data_writes(scripts_len) + 1)
    preos_writes = _pascal_pmu_upload_writes(preos) if preos else 0
    return {
        "app": app, "preos": preos, "ctx": ctx,
        "tables_addr": tables_addr, "tables_len": tables_len,
        "scripts_addr": scripts_addr, "scripts_len": scripts_len,
        "devinit_writes": devinit_writes, "preos_writes": preos_writes,
    }


def _pascal_pmu_contains(plan, addr, length):
    return (addr >= plan["scripts_addr"]
            and addr + length <= plan["scripts_addr"] + plan["scripts_len"])


PASCAL_UNLOCK_PMC_ENABLE = 0x0000_0200
PASCAL_UNLOCK_PMC_ENABLE_PMU = 0x0000_2000


def _pascal_pmu_scrub(v):
    """Falcon reset scrub-fill patterns are DEAD5EC0..DEAD5ECF (0xdead5ec2
    observed in DMEM), not firmware data."""
    return (v & 0xFFFF_FFF0) == 0xDEAD_5EC0


def _pascal_pmu_state_summary(bar):
    """Read-only PMU state snapshot for failure messages; never raises."""
    vals = []
    for name, off in (
        ("SCTL", PASCAL_UNLOCK_PMU_SCTL),
        ("CPUCTL", PASCAL_UNLOCK_PMU_CPUCTL),
        ("PMC_ENABLE", PASCAL_UNLOCK_PMC_ENABLE),
        ("FALCON_ENGINE", PASCAL_UNLOCK_PMU_ENGINE_RESET),
        ("IMEM_PLM", PASCAL_UNLOCK_PMU_IMEM_PLM),
        ("CPLM", PASCAL_UNLOCK_PMU_CPLM),
        ("SCTL_PLM", PASCAL_UNLOCK_PMU_SCTL_PLM),
    ):
        try:
            vals.append(f"{name}={bar.rd(off):#010x}")
        except Exception:
            vals.append(f"{name}=?")
    return " ".join(vals)


def _pascal_pmu_dmem_rd32(bar, addr):
    """Read one PMU DMEM dword via the Falcon data window. Bare address:
    envytools DATA_INDEX bits 24/25 are auto-increment flags, not direction."""
    bar.wr(PASCAL_UNLOCK_PMU_DMEMC, addr & 0xFFFFFFFF)
    return bar.rd(PASCAL_UNLOCK_PMU_DMEMD)


def _pascal_pmu_falcon_reset(bar):
    """nouveau gm200_flcn_disable + gm200_flcn_enable for the PMU Falcon,
    plus the Pascal GP102+ PRI reset (0x10a3c0 hold/release, closed driver
    _nv052252rm / Host XVE SW_RESET docs).

    The PMC pulse alone can report EXEC_CTL idle before the scrub starts on
    real Pascal hardware, so wait for the PMC low phase, give the engine reset
    a real hold/release with ten reads each, settle, and poll scrub until
    three consecutive idle samples.  Runs before every app upload.
    """
    m = bar.rd(PASCAL_UNLOCK_PMU_BASE + 0x048)
    if not _reg_readable(m) or _pascal_pmu_scrub(m):
        raise PascalUnlockError(
            f"PMU falcon 0x048 unreadable ({m:#010x}) - cannot reset PMU safely "
            f"({_pascal_pmu_state_summary(bar)})")
    bar.wr(PASCAL_UNLOCK_PMU_BASE + 0x048, m & ~0x3 & 0xFFFFFFFF)
    bar.wr(PASCAL_UNLOCK_PMU_BASE + 0x014, 0xFFFFFFFF)
    pmc = bar.rd(PASCAL_UNLOCK_PMC_ENABLE)
    if not _reg_readable(pmc) or _pascal_pmu_scrub(pmc):
        raise PascalUnlockError(
            f"PMC_ENABLE unreadable ({pmc:#010x}) - cannot reset PMU safely")
    # The PRI reset register is in the PMU clock domain: keep PMC_ENABLE.PMU
    # set while toggling 0x10a3c0 (Host XVE SW_RESET leaves it set during the
    # Falcon reset step).
    if not (pmc & PASCAL_UNLOCK_PMC_ENABLE_PMU):
        bar.wr(PASCAL_UNLOCK_PMC_ENABLE, pmc | PASCAL_UNLOCK_PMC_ENABLE_PMU)
        up = False
        for _ in range(1000):
            if bar.rd(PASCAL_UNLOCK_PMC_ENABLE) & PASCAL_UNLOCK_PMC_ENABLE_PMU:
                up = True
                break
            time.sleep(0.0001)
        if not up:
            raise PascalUnlockError(
                f"PMU reset: PMC_ENABLE.PMU did not set within 100 ms "
                f"({_pascal_pmu_state_summary(bar)})")
    eng = bar.rd(PASCAL_UNLOCK_PMU_ENGINE_RESET)
    if not _reg_readable(eng) or _pascal_pmu_scrub(eng):
        raise PascalUnlockError(
            f"PMU engine reset register 0x10a3c0 unreadable ({eng:#010x}) "
            f"({_pascal_pmu_state_summary(bar)})")
    bar.wr(PASCAL_UNLOCK_PMU_ENGINE_RESET, 1)
    for _ in range(10):
        bar.rd(PASCAL_UNLOCK_PMU_ENGINE_RESET)
    time.sleep(0.001)
    bar.wr(PASCAL_UNLOCK_PMU_ENGINE_RESET, 0)
    for _ in range(10):
        bar.rd(PASCAL_UNLOCK_PMU_ENGINE_RESET)
    # nouveau gm200_flcn_disable/enable PMC pulse: clear (wait low), re-enable
    # (wait high). This also starts the Falcon memory scrub.
    bar.wr(PASCAL_UNLOCK_PMC_ENABLE,
           bar.rd(PASCAL_UNLOCK_PMC_ENABLE) & ~PASCAL_UNLOCK_PMC_ENABLE_PMU & 0xFFFFFFFF)
    pmc_low = False
    for _ in range(1000):
        if not (bar.rd(PASCAL_UNLOCK_PMC_ENABLE) & PASCAL_UNLOCK_PMC_ENABLE_PMU):
            pmc_low = True
            break
        time.sleep(0.0001)
    if not pmc_low:
        raise PascalUnlockError(
            f"PMU reset: PMC_ENABLE.PMU did not clear within 100 ms "
            f"({_pascal_pmu_state_summary(bar)})")
    time.sleep(0.001)
    bar.wr(PASCAL_UNLOCK_PMC_ENABLE,
           bar.rd(PASCAL_UNLOCK_PMC_ENABLE) | PASCAL_UNLOCK_PMC_ENABLE_PMU)
    pmc_high = False
    for _ in range(1000):
        if bar.rd(PASCAL_UNLOCK_PMC_ENABLE) & PASCAL_UNLOCK_PMC_ENABLE_PMU:
            pmc_high = True
            break
        time.sleep(0.0001)
    if not pmc_high:
        raise PascalUnlockError(
            f"PMU reset: PMC_ENABLE.PMU did not set within 100 ms "
            f"({_pascal_pmu_state_summary(bar)})")
    time.sleep(0.001)
    # nouveau gm200_flcn_reset_wait_mem_scrubbing: 0x040 mask 0 (read then
    # write back unchanged), then poll 0x10c & 6 == 0.
    s = bar.rd(PASCAL_UNLOCK_PMU_BASE + 0x040)
    bar.wr(PASCAL_UNLOCK_PMU_BASE + 0x040, s)
    idle = 0
    scrubbed = False
    for _ in range(1000):
        v = bar.rd(PASCAL_UNLOCK_PMU_EXEC_CTL)
        if not _reg_readable(v) or _pascal_pmu_scrub(v):
            raise PascalUnlockError(
                f"PMU EXEC_CTL unreadable during reset ({v:#010x})")
        if not (v & 0x6):
            idle += 1
            if idle >= 3:
                scrubbed = True
                break
        else:
            idle = 0
        time.sleep(0.0002)
    if not scrubbed:
        raise PascalUnlockError(
            "PMU falcon reset timeout: EXEC_CTL & 6 != 0 after 200 ms scrub "
            f"({_pascal_pmu_state_summary(bar)})")
    time.sleep(0.005)
    boot0 = bar.rd(0)
    bar.wr(PASCAL_UNLOCK_PMU_BASE + 0x084, boot0 & 0xFFFFFFFF)


def _pascal_pmu_upload_run(bar, rom, plan, *, run_preos=True,
                           expect_refused=False):
    ctx = plan["ctx"]

    def code(pmu_addr, img, length, secure):
        bar.wr(PASCAL_UNLOCK_PMU_IMEMC,
               0x0100_0000 | (0x1000_0000 if secure else 0) | pmu_addr)
        i = 0
        while i < length:
            if (i & 0xFF) == 0:
                bar.wr(PASCAL_UNLOCK_PMU_IMEM_OFFSET,
                       ((pmu_addr + i) & 0xFFFF_FFFF) >> 8)
            bar.wr(PASCAL_UNLOCK_PMU_IMEMD,
                   _pascal_bios_rd(rom, ctx, img + i, 4))
            i += 4
        while i & 0xFF:
            bar.wr(PASCAL_UNLOCK_PMU_IMEMD, 0)
            i += 4

    def data(pmu_addr, img, length):
        bar.wr(PASCAL_UNLOCK_PMU_DMEMC, 0x0100_0000 | pmu_addr)
        i = 0
        while i < length:
            bar.wr(PASCAL_UNLOCK_PMU_DMEMD,
                   _pascal_bios_rd(rom, ctx, img + i, 4))
            i += 4

    def args(argp, argi):
        cur = _pascal_pmu_dmem_rd32(bar, argp)
        if not _reg_readable(cur) or _pascal_pmu_scrub(cur):
            raise PascalUnlockError(
                f"PMU DMEMD poison in pmu_args at {argp:#x} ({cur:#010x}) - "
                f"PMU port/state invalid or DMEM upload wiped by reset scrub "
                f"({_pascal_pmu_state_summary(bar)})")
        out = _pascal_pmu_dmem_rd32(bar, (cur + argi) & 0xFFFF_FFFF)
        if not _reg_readable(out) or _pascal_pmu_scrub(out):
            raise PascalUnlockError(
                f"PMU DMEMD poison in pmu_args result at "
                f"{(cur + argi) & 0xFFFF_FFFF:#x} ({out:#010x}) "
                f"({_pascal_pmu_state_summary(bar)})")
        return out

    def execute(init_addr):
        bar.wr(PASCAL_UNLOCK_PMU_BOOTVEC, init_addr)
        bar.wr(PASCAL_UNLOCK_PMU_EXEC_CTL, 0)
        bar.wr(PASCAL_UNLOCK_PMU_CPUCTL, 2)

    app = plan["app"]
    _pascal_pmu_falcon_reset(bar)
    code(app["boot_addr_pmu"], app["boot_addr"], app["boot_size"], False)
    code(app["code_addr_pmu"], app["code_addr"], app["code_size"], True)
    data(app["data_addr_pmu"], app["data_addr"], app["data_size"])
    # Read back the app's arguments word after the data upload. A scrub fill
    # here means the upload did not land (late reset scrub / HS lockdown):
    # fail before touching tables, scripts or the mailbox.
    argp = (app["args_addr_pmu"] + 0x08) & 0xFFFF_FFFF
    data_end = (app["data_addr_pmu"] + app["data_size"]) & 0xFFFF_FFFF
    if app["data_addr_pmu"] <= argp and argp + 4 <= data_end:
        off = argp - app["data_addr_pmu"]
        expect = _pascal_bios_rd(rom, ctx, app["data_addr"] + off, 4)
        got = _pascal_pmu_dmem_rd32(bar, argp)
        if got != expect:
            extra = (" (reset scrub fill: PMU reset/upload race or HS/lockdown)"
                     if _pascal_pmu_scrub(got) else "")
            raise PascalUnlockError(
                f"PMU DMEM upload did not land at {argp:#x}: read {got:#010x}, "
                f"expected {expect:#010x}{extra} "
                f"({_pascal_pmu_state_summary(bar)})")
    tables_pmu = args(argp, 0x08)
    data(tables_pmu, plan["tables_addr"], plan["tables_len"])
    scripts_pmu = args(argp, 0x10)
    data(scripts_pmu, plan["scripts_addr"], plan["scripts_len"])
    bar.wr(PASCAL_UNLOCK_PMU_MAILBOX0, 0x0000_5000)
    execute(app["init_addr_pmu"])
    mailbox = 0
    done = False
    # The patched final script performs the full stock DEVINIT (delay and
    # condition-wait instructions); PR #665 saw per-run times around 2-3 s,
    # so allow 10 s instead of cutting off a still-running script at 2 s.
    for _ in range(10000):
        mailbox = bar.rd(PASCAL_UNLOCK_PMU_MAILBOX0)
        if not _reg_readable(mailbox) or mailbox == 0xDEAD_5EC2:
            raise PascalUnlockError(
                f"PMU mailbox0 read poison ({mailbox:#010x})")
        if mailbox & 0x0000_2000:
            done = True
            break
        time.sleep(0.001)
    if not done:
        raise PascalUnlockError(
            f"PMU DEVINIT timeout: mailbox {PASCAL_UNLOCK_PMU_MAILBOX0:#x}="
            f"{mailbox:#010x} (bit 0x2000 not set after 10000 ms)")
    # PR #665: accepted scripts leave 0x40007007, refused scripts 0x7000.
    # Both have bit 0x2000 set; do not pretend success and do not run PRE_OS
    # after a refusal.
    if mailbox == 0x00007000:
        if expect_refused:
            return {"mailbox": mailbox,
                    "cpuctl": bar.rd(PASCAL_UNLOCK_PMU_CPUCTL),
                    "preos_ran": False, "refused": True}
        raise PascalUnlockError(
            f"PMU DEVINIT refused the boot script (mailbox "
            f"{PASCAL_UNLOCK_PMU_MAILBOX0:#x}={mailbox:#010x}) - read-back "
            "would confirm stock state; no same-session retry")
    preos_ran = False
    if run_preos and plan["preos"] is not None:
        pre = plan["preos"]
        _pascal_pmu_falcon_reset(bar)
        code(pre["boot_addr_pmu"], pre["boot_addr"], pre["boot_size"], False)
        code(pre["code_addr_pmu"], pre["code_addr"], pre["code_size"], True)
        data(pre["data_addr_pmu"], pre["data_addr"], pre["data_size"])
        execute(pre["init_addr_pmu"])
        preos_ran = True
    return {"mailbox": mailbox,
            "cpuctl": bar.rd(PASCAL_UNLOCK_PMU_CPUCTL),
            "preos_ran": preos_ran, "refused": False}


# --- 事务主体 ------------------------------------------------------------------

PASCAL_UNLOCK_STATE_FILE = os.path.join(tempfile.gettempdir(),
                                        "nvuu-pascal-unlock-state.json")


def _pascal_hdmi_audio_unbind(devpath):
    """PR #653 Linux method: unbind same-slot NVIDIA HDMI-audio functions
    before the bus reset (snd_hda_intel must not hold them). Returns
    [(bdf, driver)] for rebinding after the transaction."""
    try:
        slot = os.path.basename(os.path.realpath(devpath)).rsplit(".", 1)[0]
        target = os.path.realpath(devpath)
        names = sorted(os.listdir("/sys/bus/pci/devices"))
    except OSError as e:
        raise PascalUnlockError(f"cannot enumerate PCI devices: {e}")
    bound = []
    for name in names:
        if not name.startswith(slot + "."):
            continue
        real = os.path.realpath(os.path.join("/sys/bus/pci/devices", name))
        if real == target:
            continue
        try:
            ven = open(os.path.join(real, "vendor")).read().strip().lower()
            cls = open(os.path.join(real, "class")).read().strip().lower()
        except OSError:
            continue
        if ven != "0x10de" or not cls.startswith("0x0403"):
            continue
        drv_link = os.path.join(real, "driver")
        if not os.path.islink(drv_link):
            continue
        drv = os.path.basename(os.readlink(drv_link))
        try:
            with open(f"/sys/bus/pci/drivers/{drv}/unbind", "w") as f:
                f.write(name)
        except OSError as e:
            raise PascalUnlockError(
                f"cannot unbind HDMI audio {name} from {drv} before bus reset: {e}")
        bound.append((name, drv))
        print(f"  audio: unbound HDMI audio function {name} from {drv}")
    return bound


def _pascal_hdmi_audio_rebind(bound):
    for name, drv in bound:
        path = f"/sys/bus/pci/drivers/{drv}/bind"
        try:
            with open(path, "w") as f:
                f.write(name)
            print(f"  audio: rebound HDMI audio function {name} to {drv}")
        except OSError as e:
            print(f"  WARNING: could not rebind HDMI audio {name} to {drv}: {e}; "
                  f"run: echo {name} > {path}", file=sys.stderr)


def _pascal_state_write(state):
    """Atomic 0600 state file (crash-recovery units/containers/modules)."""
    try:
        d = os.path.dirname(PASCAL_UNLOCK_STATE_FILE) or "."
        fd, tmp = tempfile.mkstemp(prefix=".nvuu-pascal-", dir=d)
        try:
            os.fchmod(fd, 0o600)
            with os.fdopen(fd, "w", encoding="utf-8") as f:
                json.dump(state, f, indent=1)
            os.replace(tmp, PASCAL_UNLOCK_STATE_FILE)
        except BaseException:
            try:
                os.unlink(tmp)
            except OSError:
                pass
            raise
    except OSError:
        pass


def _pascal_state_clear():
    try:
        os.unlink(PASCAL_UNLOCK_STATE_FILE)
    except OSError:
        pass


def _pascal_state_read():
    try:
        fd = os.open(PASCAL_UNLOCK_STATE_FILE,
                     os.O_RDONLY | getattr(os, "O_NOFOLLOW", 0))
        with os.fdopen(fd, encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


def _pascal_prom_rom(bar):
    """PROM 现读 256 KiB 镜像（55 AA + PCIR 校验；不落盘）。

    只把 badf* 解码毒值视为不可读：真实 VBIOS 内部的擦除/未用字本来就是
    0xffffffff（GP102 86.02.39.00.01 有 5685 个，首个在 0x4ab4）。窗口
    全 FF（BAR0 死）由 55 AA/PCIR 头校验兜底。
    """
    rom = bytearray()
    for off in range(PROM_BASE, PROM_BASE + 0x40000, 4):
        v = bar.rd(off)
        if (v & 0xFFFF0000) == 0xBADF0000:
            raise PascalUnlockError(
                f"PROM read poison at {off:#010x} ({v:#010x}) - VBIOS 镜像不可读")
        rom.extend(v.to_bytes(4, "little"))
    rom = bytes(rom)
    if rom[0:2] != b"\x55\xaa" or prom_pcir_info(rom, 0) is None:
        raise PascalUnlockError(
            "PROM 镜像头校验失败（55 AA / PCIR）- 不是可用的 256 KiB VBIOS")
    return rom


VBIOS_NVAPI_LINUX_LIMITATION = (
    "NvAPI_GPU_GetVbiosImage (0xFC13EE11) is NOT_IMPLEMENTED in the Linux "
    "NVIDIA driver (GSP-RM/libnvidia-api has no implementation behind the "
    "query); the Windows direct-NVAPI extraction lane is unavailable on Linux"
)


def _vbios_read_sysfs_rom(devpath):
    """nvoc-cli Linux get-vbios lane: pci-sysfs option-ROM dump.

    Mirrors `echo 1 > /sys/bus/pci/devices/<bdf>/rom` -> read -> `echo 0`
    (root), then validates the raw 55 AA/PCIR image. Raises
    PascalUnlockError with the concrete failure reason.
    """
    rom_path = os.path.join(devpath, "rom")
    if not os.path.exists(rom_path):
        raise PascalUnlockError(
            f"{rom_path} missing (no option-ROM sysfs attribute; no ROM BAR "
            "exposed / platform or firmware restricted)")
    try:
        with open(rom_path, "w", encoding="ascii") as f:
            f.write("1")
    except OSError as e:
        raise PascalUnlockError(
            f"cannot enable {rom_path}: {e} (root?)") from e
    try:
        with open(rom_path, "rb") as f:
            data = f.read()
    except OSError as e:
        raise PascalUnlockError(f"cannot read {rom_path}: {e}") from e
    finally:
        try:
            with open(rom_path, "w", encoding="ascii") as f:
                f.write("0")
        except OSError:
            pass
    if not data:
        raise PascalUnlockError(
            f"{rom_path} read back empty (GPU in D3cold or ROM held by another reader)")
    if data[0:2] != b"\x55\xaa" or prom_pcir_info(data, 0) is None:
        raise PascalUnlockError(
            f"{rom_path} returned {len(data)} B but not a 55 AA/PCIR VBIOS image")
    return data


def _vbios_read_bar0_prom(devpath):
    """Fallback: read 256 KiB NV_PROM at BAR0+0x300000 via sysfs resource0."""
    bar = None
    try:
        bar = Bar0(devpath, force_diag=False)
        return _pascal_prom_rom(bar)
    except PascalUnlockError:
        raise
    except Exception as e:  # noqa: BLE001 - report the concrete BAR0 failure
        raise PascalUnlockError(
            f"BAR0 NV_PROM {PROM_BASE:#x} read failed: {e}") from e
    finally:
        if bar is not None:
            try:
                bar.close()
            except Exception:  # noqa: BLE001
                pass


def _vbios_dump_live_best_effort(devpath):
    """Best-effort live VBIOS extraction (read-only).

    Order mirrors nvoc-cli on Linux (pci-sysfs rom), then falls back to the
    existing BAR0 NV_PROM aperture read. If neither yields a raw 55 AA/PCIR
    image, surfaces both errors plus the Linux NVAPI limitation.
    """
    attempts = []
    try:
        return _vbios_read_sysfs_rom(devpath), "pci-sysfs rom"
    except PascalUnlockError as e:
        attempts.append(f"pci-sysfs rom: {e}")
    try:
        return _vbios_read_bar0_prom(devpath), f"BAR0 NV_PROM @{PROM_BASE:#x}"
    except PascalUnlockError as e:
        attempts.append(f"BAR0 NV_PROM: {e}")
    raise PascalUnlockError(
        "no raw VBIOS image could be extracted (" + "; ".join(attempts)
        + f") - limitation: {VBIOS_NVAPI_LINUX_LIMITATION}")


def _run_dump_vbios(devs, out_path):
    """Standalone read-only live VBIOS dump (--dump-vbios PATH)."""
    if len(devs) != 1:
        print(f"REFUSED: --dump-vbios needs exactly one GPU selected (found "
              f"{len(devs)}); pass --bdf or --select", file=sys.stderr)
        return 2
    bdf, devpath = devs[0]
    print(f"{bdf}: best-effort live VBIOS extraction (read-only, no writes)")
    try:
        data, source = _vbios_dump_live_best_effort(devpath)
    except PascalUnlockError as e:
        print(f"VBIOS DUMP FAILED: {e}", file=sys.stderr)
        return 1
    sha = hashlib.sha256(data).hexdigest()
    try:
        with open(out_path, "wb") as f:
            f.write(data)
    except OSError as e:
        print(f"VBIOS DUMP FAILED: cannot write {out_path}: {e}", file=sys.stderr)
        return 1
    print(f"  source: {source}; {len(data)} B; 55 AA/PCIR OK; sha256={sha}")
    print(f"  wrote: {out_path} (local artifact containing NVIDIA VBIOS bytes "
          "- do not commit)")
    return 0


def _pascal_fmt(v):
    return "?" if v is None else f"{v:#010x}"


def _pascal_pci_cfg_rd32(devpath, off):
    with open(os.path.join(devpath, "config"), "rb") as f:
        f.seek(off)
        raw = f.read(4)
    if len(raw) != 4:
        raise PascalUnlockError(
            f"short PCI config read at {off:#x}: {len(raw)} B (extended config unavailable?)")
    return int.from_bytes(raw, "little")


def _pascal_pci_cfg_wr32(devpath, off, val):
    with open(os.path.join(devpath, "config"), "r+b") as f:
        f.seek(off)
        f.write(val.to_bytes(4, "little"))
        f.flush()


PASCAL_XVE_SW_RESET_CFG = 0x718
PASCAL_XVE_SW_RESET_DEFINED_MASK = 0x0FFFFFF7
PASCAL_XP_PL_CYA_1 = 0x8C300
PASCAL_BLOCK_HOST2XP_HOLD_LTSSM = 1 << 4
PASCAL_PMC_ENGINE_RESET_MASK = 0x402CD1D0


def _pascal_readback_verify_stage1(bar, die, plan, stock):
    """PR #674 two-pass stage1 readback (before XVE SW_RESET): phase 1 ran
    zero-sense + EN_SW + NVENC + shadows, but has not touched OPT_TPC/GPC/PES.
    Verifies the preserved surface is still at stock values."""
    ok = True
    checks = []

    def check(name, got, want):
        nonlocal ok
        good = got == want
        ok = ok and good
        checks.append((name, got, want, good))

    check("EN_SW_OVERRIDE", bar.rd(PASCAL_UNLOCK_EN_SW), 1)
    check("OPT_TPC_DISABLE", bar.rd(PASCAL_UNLOCK_OPT_TPC_DISABLE),
          stock["opt_tpc_disable"])
    want_nv = plan.get("expected_opt_nvenc_disable")
    if want_nv is not None:
        check("OPT_NVENC_DISABLE", bar.rd(PASCAL_UNLOCK_OPT_NVENC_DISABLE), want_nv)
    want_nv_st = plan.get("expected_status_nvenc")
    if want_nv_st is not None:
        check("STATUS_OPT_NVENC", bar.rd(PASCAL_UNLOCK_STATUS_OPT_NVENC), want_nv_st)
    if stock.get("opt_gpc_disable") is not None:
        for key, addr, label in (
                ("opt_gpc_disable", PASCAL_UNLOCK_OPT_GPC_DISABLE, "OPT_GPC_DISABLE"),
                ("opt_gpc_disable_cp", PASCAL_UNLOCK_OPT_GPC_DISABLE_CP,
                 "OPT_GPC_DISABLE_CP"),
                ("opt_tpc_disable_cp", PASCAL_UNLOCK_OPT_TPC_DISABLE_CP,
                 "OPT_TPC_DISABLE_CP"),
                ("opt_pes_disable", PASCAL_UNLOCK_OPT_PES_DISABLE,
                 "OPT_PES_DISABLE"),
                ("opt_pes_disable_cp", PASCAL_UNLOCK_OPT_PES_DISABLE_CP,
                 "OPT_PES_DISABLE_CP"),
                ("status_opt_gpc", PASCAL_UNLOCK_STATUS_OPT_GPC, "STATUS_OPT_GPC")):
            check(label, bar.rd(addr), stock[key])
        for g in range(len(die["widths"])):
            check(f"STATUS_OPT_PES_GPC{g}",
                  bar.rd(PASCAL_UNLOCK_STATUS_OPT_PES + 4 * g),
                  stock["status_opt_pes"][g])
    for g in range(len(die["widths"])):
        check(f"STATUS_OPT_TPC_GPC{g}",
              bar.rd(PASCAL_UNLOCK_STATUS_OPT_TPC + 4 * g),
              stock["status_opt_tpc"][g])
    ctrl = bar.rd(PASCAL_UNLOCK_FUSECTRL)
    good = _reg_readable(ctrl) and (ctrl & 0x3) == 0
    ok = ok and good
    checks.append(("FUSECTRL cmd-idle", ctrl, True, good))
    scratch = bar.rd(PASCAL_UNLOCK_PTOP_SCRATCH1)
    good = _reg_readable(scratch) and bool(scratch & 2)
    ok = ok and good
    checks.append(("PTOP_SCRATCH1.DEVINIT_COMPLETED", scratch, True, good))
    for a in PASCAL_UNLOCK_SHADOWS:
        want = stock["shadows"][a]
        if want is None:
            if (a == PASCAL_UNLOCK_SHADOWS[0]
                    and stock.get("jtagkey_shadow_skipped")
                    and stock.get("jtagkey_shadow_raw") == 0xBADF_5040):
                continue
            check(f"shadow {a:#x}", bar.rd(a), want)
            continue
        check(f"shadow {a:#x}", bar.rd(a), want)
    for name, got, want, good in checks:
        mark = green("OK") if good else red("MISMATCH")
        gs = _pascal_fmt(got) if isinstance(got, int) else repr(got)
        print(f"  readback stage1 {name:<32} = {gs}  want {want!r}  {mark}")
    return ok


def _pascal_xve_sw_reset_preserve(bar, devpath, boot0, die, plan, stock):
    """PR #674 between-pass Host XVE SW_RESET (Pascal has no FLR).

    Mirrors upstream bifDoFullChipReset_GP10X: clear valid engine bits in
    PMC_ENABLE, set XP_PL_CYA_1.BLOCK_HOST2XP_HOLD_LTSSM, pulse PCI config
    0x718 bit0 (NV_XVE_SW_RESET) for 4 ms, release it masked to defined
    fields, clear the hold bit, then verify cold DEVINIT scratch while
    EN_SW_OVERRIDE/OPT/shadows persisted. NEVER writes cfg 0x700 bit0
    (XVE GPU_RESET hangs the host). Raises PascalUnlockError on refusal.
    """
    cfg700 = _pascal_pci_cfg_rd32(devpath, 0x700)
    if cfg700 & 1:
        raise PascalUnlockError(
            f"PCI config 0x700 has GPU_RESET bit0 set ({cfg700:#010x}) - "
            "never touching XVE GPU_RESET")
    old_pmc = bar.rd(PASCAL_UNLOCK_PMC_ENABLE)
    if not _reg_readable(old_pmc):
        raise PascalUnlockError(
            f"PMC_ENABLE unreadable before SW_RESET ({old_pmc:#010x})")
    new_pmc = old_pmc & ~PASCAL_PMC_ENGINE_RESET_MASK
    bar.wr(PASCAL_UNLOCK_PMC_ENABLE, new_pmc)
    bar.rd(PASCAL_UNLOCK_PMC_ENABLE)
    bar.rd(PASCAL_UNLOCK_PMC_ENABLE)
    print(f"  sw-reset: PMC_ENABLE {old_pmc:#010x} -> {new_pmc:#010x} "
          "(valid engines cleared)")
    cya = bar.rd(PASCAL_XP_PL_CYA_1)
    if not _reg_readable(cya):
        raise PascalUnlockError(f"XP_PL_CYA_1 unreadable ({cya:#010x})")
    bar.wr(PASCAL_XP_PL_CYA_1, cya | PASCAL_BLOCK_HOST2XP_HOLD_LTSSM)
    hold_ok = False
    for _ in range(1000):
        v = bar.rd(PASCAL_XP_PL_CYA_1)
        if _reg_readable(v) and v & PASCAL_BLOCK_HOST2XP_HOLD_LTSSM:
            hold_ok = True
            break
        time.sleep(0.0001)
    if not hold_ok:
        raise PascalUnlockError(
            "XP_PL_CYA_1.BLOCK_HOST2XP_HOLD_LTSSM did not set "
            f"({bar.rd(PASCAL_XP_PL_CYA_1):#010x})")
    sw = _pascal_pci_cfg_rd32(devpath, PASCAL_XVE_SW_RESET_CFG)
    if sw & 1:
        raise PascalUnlockError(
            f"NV_XVE_SW_RESET already has RESET=1 ({sw:#010x}) before sequence")
    _pascal_pci_cfg_wr32(devpath, PASCAL_XVE_SW_RESET_CFG, sw | 1)
    time.sleep(0.004)
    sw_after = _pascal_pci_cfg_rd32(devpath, PASCAL_XVE_SW_RESET_CFG)
    release = sw_after & PASCAL_XVE_SW_RESET_DEFINED_MASK & ~1
    _pascal_pci_cfg_wr32(devpath, PASCAL_XVE_SW_RESET_CFG, release)
    time.sleep(0.004)
    sw_rb = _pascal_pci_cfg_rd32(devpath, PASCAL_XVE_SW_RESET_CFG)
    if sw_rb & 1:
        raise PascalUnlockError(
            f"NV_XVE_SW_RESET bit0 did not clear after release ({sw_rb:#010x})")
    cya2 = bar.rd(PASCAL_XP_PL_CYA_1)
    bar.wr(PASCAL_XP_PL_CYA_1, cya2 & ~PASCAL_BLOCK_HOST2XP_HOLD_LTSSM)
    cya_rb = bar.rd(PASCAL_XP_PL_CYA_1)
    if not _reg_readable(cya_rb) or cya_rb & PASCAL_BLOCK_HOST2XP_HOLD_LTSSM:
        raise PascalUnlockError(
            "XP_PL_CYA_1.BLOCK_HOST2XP_HOLD_LTSSM did not clear "
            f"({cya_rb:#010x})")
    time.sleep(0.05)
    b0 = bar.rd(0)
    if b0 != boot0:
        raise PascalUnlockError(
            f"PMC_BOOT_0 {b0:#010x} != {boot0:#010x} after XVE SW_RESET")
    bad = []
    scratch = bar.rd(PASCAL_UNLOCK_PTOP_SCRATCH1)
    if not _reg_readable(scratch) or scratch & 2:
        bad.append(f"PTOP_SCRATCH1.DEVINIT_COMPLETED not cleared: {scratch:#010x}")
    en_sw = bar.rd(PASCAL_UNLOCK_EN_SW)
    if en_sw != 1:
        bad.append(f"EN_SW_OVERRIDE after SW_RESET: got {en_sw:#x} want 1")
    want_nv = plan.get("expected_opt_nvenc_disable")
    if want_nv is not None:
        got = bar.rd(PASCAL_UNLOCK_OPT_NVENC_DISABLE)
        if got != want_nv:
            bad.append(f"OPT_NVENC_DISABLE after SW_RESET: got {got:#x} want {want_nv:#x}")
    tpc = bar.rd(PASCAL_UNLOCK_OPT_TPC_DISABLE)
    if tpc != stock["opt_tpc_disable"]:
        bad.append(f"OPT_TPC_DISABLE after SW_RESET: got {tpc:#x} "
                   f"want stock {stock['opt_tpc_disable']:#x}")
    if stock.get("opt_gpc_disable") is not None:
        for key, addr, label in (
                ("opt_gpc_disable", PASCAL_UNLOCK_OPT_GPC_DISABLE, "OPT_GPC_DISABLE"),
                ("opt_pes_disable", PASCAL_UNLOCK_OPT_PES_DISABLE, "OPT_PES_DISABLE")):
            got = bar.rd(addr)
            if got != stock[key]:
                bad.append(f"{label} after SW_RESET: got {got:#x} "
                           f"want {stock[key]:#x}")
    for a in PASCAL_UNLOCK_SHADOWS:
        want = stock["shadows"][a]
        if want is None:
            if (a == PASCAL_UNLOCK_SHADOWS[0]
                    and stock.get("jtagkey_shadow_skipped")
                    and stock.get("jtagkey_shadow_raw") == 0xBADF_5040):
                continue
            continue
        got = bar.rd(a)
        if got != want:
            bad.append(f"shadow {a:#x} after SW_RESET: got {got:#x} want {want:#x}")
    if bad:
        raise PascalUnlockError("; ".join(bad))
    print(f"  sw-reset: NV_XVE_SW_RESET released, PTOP_SCRATCH1={scratch:#x}, "
          "EN_SW/OPT_NVENC/shadows persisted (cold scratch for pass 2)")


def _pascal_readback_verify(bar, die, plan, stock, expect_en_sw=1):
    """读回即判据：EN_SW / OPT_TPC / STATUS / GPC_FS / 八影子 / FUSECTRL /
    PTOP_SCRATCH1；任何 poison 读数都算 MISMATCH。"""
    ok = True
    checks = []

    def check(name, got, want):
        nonlocal ok
        good = got == want
        ok = ok and good
        checks.append((name, got, want, good))

    def check_ok(name, got, good):
        nonlocal ok
        ok = ok and good
        checks.append((name, got, True, good))

    check("EN_SW_OVERRIDE", bar.rd(PASCAL_UNLOCK_EN_SW), expect_en_sw)
    check("OPT_TPC_DISABLE", bar.rd(PASCAL_UNLOCK_OPT_TPC_DISABLE),
          plan["expected_opt_tpc_disable"])
    want_nv = plan.get("expected_opt_nvenc_disable")
    if want_nv is not None:
        check("OPT_NVENC_DISABLE", bar.rd(PASCAL_UNLOCK_OPT_NVENC_DISABLE), want_nv)
    want_nv_st = plan.get("expected_status_nvenc")
    if want_nv_st is not None:
        check("STATUS_OPT_NVENC", bar.rd(PASCAL_UNLOCK_STATUS_OPT_NVENC), want_nv_st)
    for key, addr, label in (
            ("expected_opt_gpc_disable", PASCAL_UNLOCK_OPT_GPC_DISABLE,
             "OPT_GPC_DISABLE"),
            ("expected_opt_gpc_disable_cp", PASCAL_UNLOCK_OPT_GPC_DISABLE_CP,
             "OPT_GPC_DISABLE_CP"),
            ("expected_opt_tpc_disable_cp", PASCAL_UNLOCK_OPT_TPC_DISABLE_CP,
             "OPT_TPC_DISABLE_CP"),
            ("expected_opt_pes_disable", PASCAL_UNLOCK_OPT_PES_DISABLE,
             "OPT_PES_DISABLE"),
            ("expected_opt_pes_disable_cp", PASCAL_UNLOCK_OPT_PES_DISABLE_CP,
             "OPT_PES_DISABLE_CP"),
            ("expected_status_gpc", PASCAL_UNLOCK_STATUS_OPT_GPC,
             "STATUS_OPT_GPC")):
        want = plan.get(key)
        if want is not None:
            check(label, bar.rd(addr), want)
    want_pes = plan.get("expected_status_pes")
    if want_pes is not None:
        for g in range(len(die["widths"])):
            check(f"STATUS_OPT_PES_GPC{g}",
                  bar.rd(PASCAL_UNLOCK_STATUS_OPT_PES + 4 * g), want_pes[g])
    # GPC_FS lives in the PGRAPH aperture and reads BADF poison while
    # PMC_ENABLE.PGRAPH (bit 12) is gated off. DEVINIT leaves PGRAPH off
    # (PMC_ENABLE=0x40002121 on success), so verify GPC_FS later after the
    # driver re-enables PGRAPH (the same false negative fixed in ssdiag).
    pgraph_up = bool(bar.rd(PASCAL_UNLOCK_PMC_ENABLE) & 0x1000)
    if not pgraph_up:
        print("  readback: GPC_FS deferred while PMC_ENABLE.PGRAPH=0; "
              "will verify after driver reload")
    for g in range(len(die["widths"])):
        want = plan["expected_status"][g]
        check(f"STATUS_OPT_TPC_GPC{g}",
              bar.rd(PASCAL_UNLOCK_STATUS_OPT_TPC + 4 * g), want)
        if pgraph_up:
            want_fs = plan["expected_gpc_fs"][g]
            if want_fs is not None:
                check(f"GPC{g}_FS",
                      bar.rd(PASCAL_UNLOCK_GPC_BASE + g * 0x8000 + 0x2608),
                      want_fs)
    for a in PASCAL_UNLOCK_SHADOWS:
        want = stock["shadows"][a]
        if want is None:
            if (a == PASCAL_UNLOCK_SHADOWS[0]
                    and stock.get("jtagkey_shadow_skipped")
                    and stock.get("jtagkey_shadow_raw") == 0xBADF_5040):
                print(f"  readback shadow {a:#x}                        = "
                      f"{_pascal_fmt(bar.rd(a))}  SKIPPED (GP100 R--4R "
                      "read-only; L0 PRIV_VIOLATION, cannot verify)")
                continue
            check(f"shadow {a:#x}", bar.rd(a), want)
            continue
        got = bar.rd(a)
        check(f"shadow {a:#x}", got, want)
    ctrl = bar.rd(PASCAL_UNLOCK_FUSECTRL)
    check_ok("FUSECTRL cmd-idle", ctrl,
             _reg_readable(ctrl) and (ctrl & 0x3) == 0)
    scratch = bar.rd(PASCAL_UNLOCK_PTOP_SCRATCH1)
    check_ok("PTOP_SCRATCH1.DEVINIT_COMPLETED", scratch,
             _reg_readable(scratch) and bool(scratch & 2))
    for name, got, want, good in checks:
        mark = green("OK") if good else red("MISMATCH")
        gs = _pascal_fmt(got) if isinstance(got, int) else repr(got)
        print(f"  readback {name:<34} = {gs}  want {want!r}  {mark}")
    return ok


def _pascal_open_nvidia_devices(bdf=None):
    """open the /dev/nvidiaN node of the target card to trigger RM init.

    The node is mapped from /proc/driver/nvidia/gpus/<bdf>/information
    ("Device Minor: N"); with no BDF mapping and exactly one node it uses
    that node, and with multiple nodes it refuses rather than initialising a
    different GPU.
    """
    import glob
    nodes = sorted(n for n in glob.glob("/dev/nvidia[0-9]*")
                   if n[len("/dev/nvidia"):].isdigit())
    if not nodes:
        return False
    target = None
    if bdf:
        want = bdf.strip().lower()
        for info in glob.glob("/proc/driver/nvidia/gpus/*/information"):
            gdir = os.path.basename(os.path.dirname(info))
            if gdir.lower() != want:
                continue
            try:
                with open(info) as f:
                    text = f.read()
            except OSError:
                continue
            for line in text.splitlines():
                if line.lower().startswith("device minor:"):
                    try:
                        minor = int(line.split(":", 1)[1].strip())
                    except ValueError:
                        minor = None
                    if minor is not None:
                        target = f"/dev/nvidia{minor}"
                    break
            break
    if target is None:
        if len(nodes) == 1:
            target = nodes[0]
        else:
            print(f"  open: cannot map {bdf or 'target'} to one /dev/nvidiaN "
                  f"({len(nodes)} nodes) - refusing", file=sys.stderr)
            return False
    if target not in nodes:
        print(f"  open: target node {target} absent (nodes={nodes})", file=sys.stderr)
        return False
    try:
        fd = os.open(target, os.O_RDONLY)
        os.close(fd)
    except OSError as e:
        print(f"  open {target}: {e}")
        return False
    return True


def pascal_sm_accounting(die, status):
    """Count active TPC / SM / CUDA cores for a per-GPC STATUS_OPT_TPC list.

    GP100/P100: 2 SM per TPC, 64 CUDA cores per SM (full die 30 TPC /
    60 SM / 3840 cores). GeForce GP10x: 1 SM per TPC, 128 cores per SM.
    `status` uses the STATUS_OPT_TPC_GPC bit semantics (1 = disabled/absent).
    """
    widths = die["widths"]
    if len(status) < len(widths):
        raise PascalUnlockError("STATUS_OPT_TPC snapshot shorter than die geometry")
    tpcs = 0
    for g, w in enumerate(widths):
        s = status[g]
        if s is None or not _reg_readable(s):
            raise PascalUnlockError(
                f"STATUS_OPT_TPC_GPC{g} unreadable - cannot count active TPCs")
        mask = (1 << w) - 1
        tpcs += bin((s & mask) ^ mask).count("1")
    sm_per_tpc = die.get("sm_per_tpc", 1)
    cores_per_sm = die.get("cores_per_sm", 64 if sm_per_tpc == 2 else 128)
    sms = tpcs * sm_per_tpc
    return {"active_tpcs": tpcs, "active_sms": sms,
            "sm_per_tpc": sm_per_tpc, "cores_per_sm": cores_per_sm,
            "active_cores": sms * cores_per_sm}


def _pascal_verify_sm(devpath, bdf, die, plan, stock, expect_en_sw=1):
    """Final post-driver verification for the Pascal unlock (read-only).

    Checks the live register readback (EN_SW_OVERRIDE target, OPT_TPC_DISABLE=0,
    per-GPC STATUS_OPT_TPC active count == plan, PTOP_SCRATCH1 bit1 set) and
    CUDA/NVML SM/cores against the expected active TPC count using the die's
    SM/TPC ratio and CUDA cores/SM (GP100: 2 SM/TPC, 64 cores/SM; GeForce:
    1 SM/TPC, 128 cores/SM). Returns True only when every check passes.
    """
    ok = True
    try:
        bar = Bar0(devpath, force_diag=False)
    except (PermissionError, RuntimeError, OSError) as e:
        print(f"  verify-sm FAILED: BAR0 unavailable ({e})", file=sys.stderr)
        return False
    try:
        boot0 = bar.rd(0)
        die2 = pascal_die_by_boot0(boot0)
        if die2 is None or die2["die_id"] != die["die_id"]:
            print(f"  verify-sm FAILED: PMC_BOOT_0 {boot0:#010x} is not {die['name']}",
                  file=sys.stderr)
            ok = False
        live_tpcs = 0
        expected_tpcs = 0
        gpc_fs_unreadable = 0
        for g, w in enumerate(die["widths"]):
            mask = (1 << w) - 1
            st = bar.rd(PASCAL_UNLOCK_STATUS_OPT_TPC + 4 * g)
            if not _reg_readable(st):
                print(f"  verify-sm FAILED: STATUS_OPT_TPC_GPC{g}={st:#010x} poison",
                      file=sys.stderr)
                ok = False
                continue
            live_tpcs += bin((st & mask) ^ mask).count("1")
            expected_tpcs += bin((plan["expected_status"][g] & mask) ^ mask).count("1")
            gf = bar.rd(PASCAL_UNLOCK_GPC_BASE + g * 0x8000 + 0x2608)
            if _reg_readable(gf):
                want_fs = plan["expected_gpc_fs"][g]
                if want_fs is not None and gf != want_fs:
                    print(f"  verify-sm FAILED: GPC{g}_FS={gf:#010x} "
                          f"want {want_fs:#010x}", file=sys.stderr)
                    ok = False
            else:
                gpc_fs_unreadable += 1
        if gpc_fs_unreadable:
            print(f"  verify-sm WARNING: {gpc_fs_unreadable} GPC_FS read(s) "
                  "unreadable (PGRAPH power-gated?) - rely on CUDA/NVML SM count")
        en_sw = bar.rd(PASCAL_UNLOCK_EN_SW)
        otd = bar.rd(PASCAL_UNLOCK_OPT_TPC_DISABLE)
        want_otd = plan.get("expected_opt_tpc_disable", 0)
        if en_sw != expect_en_sw or otd != want_otd:
            print(f"  verify-sm FAILED: EN_SW_OVERRIDE={en_sw:#010x} "
                  f"OPT_TPC_DISABLE={otd:#010x} "
                  f"(want {expect_en_sw} / {want_otd:#x})",
                  file=sys.stderr)
            ok = False
        want_nv = plan.get("expected_opt_nvenc_disable")
        if want_nv is not None:
            nv = bar.rd(PASCAL_UNLOCK_OPT_NVENC_DISABLE)
            if nv != want_nv:
                print(f"  verify-sm FAILED: OPT_NVENC_DISABLE={nv:#010x} "
                      f"want {want_nv:#x}", file=sys.stderr)
                ok = False
        want_nv_st = plan.get("expected_status_nvenc")
        if want_nv_st is not None:
            nvst = bar.rd(PASCAL_UNLOCK_STATUS_OPT_NVENC)
            if nvst != want_nv_st:
                print(f"  verify-sm FAILED: STATUS_OPT_NVENC={nvst:#010x} "
                      f"want {want_nv_st:#x}", file=sys.stderr)
                ok = False
        for key, addr, label in (
                ("expected_opt_gpc_disable", PASCAL_UNLOCK_OPT_GPC_DISABLE,
                 "OPT_GPC_DISABLE"),
                ("expected_opt_gpc_disable_cp", PASCAL_UNLOCK_OPT_GPC_DISABLE_CP,
                 "OPT_GPC_DISABLE_CP"),
                ("expected_opt_tpc_disable_cp", PASCAL_UNLOCK_OPT_TPC_DISABLE_CP,
                 "OPT_TPC_DISABLE_CP"),
                ("expected_opt_pes_disable", PASCAL_UNLOCK_OPT_PES_DISABLE,
                 "OPT_PES_DISABLE"),
                ("expected_opt_pes_disable_cp", PASCAL_UNLOCK_OPT_PES_DISABLE_CP,
                 "OPT_PES_DISABLE_CP"),
                ("expected_status_gpc", PASCAL_UNLOCK_STATUS_OPT_GPC,
                 "STATUS_OPT_GPC")):
            want = plan.get(key)
            if want is not None:
                got = bar.rd(addr)
                if got != want:
                    print(f"  verify-sm FAILED: {label}={got:#010x} "
                          f"want {want:#x}", file=sys.stderr)
                    ok = False
        want_pes = plan.get("expected_status_pes")
        if want_pes is not None:
            for g in range(len(die["widths"])):
                got = bar.rd(PASCAL_UNLOCK_STATUS_OPT_PES + 4 * g)
                if got != want_pes[g]:
                    print(f"  verify-sm FAILED: STATUS_OPT_PES_GPC{g}="
                          f"{got:#010x} want {want_pes[g]:#x}",
                          file=sys.stderr)
                    ok = False
        scratch = bar.rd(PASCAL_UNLOCK_PTOP_SCRATCH1)
        if not _reg_readable(scratch) or not (scratch & 2):
            print(f"  verify-sm FAILED: PTOP_SCRATCH1={scratch:#010x} "
                  "(DEVINIT_COMPLETED not set)", file=sys.stderr)
            ok = False
    finally:
        try:
            bar.close()
        except Exception:  # noqa: BLE001
            pass
    sm_per_tpc = die.get("sm_per_tpc", 1)
    cores_per_sm = die.get("cores_per_sm", 64 if sm_per_tpc == 2 else 128)
    live_active = live_tpcs * sm_per_tpc
    expected_active = expected_tpcs * sm_per_tpc
    print(f"  verify-sm: live TPC scan = {live_tpcs} TPC / {live_active} SM, "
          f"plan expects {expected_tpcs} TPC / {expected_active} SM "
          f"({sm_per_tpc} SM/TPC, {cores_per_sm} cores/SM)")
    if live_active != expected_active:
        ok = False
    sm, cores = _ovr_probe_cuda_nvml(bdf)
    cps = cores_per_sm
    print(f"  CUDA MULTIPROCESSOR_COUNT = {sm}   NVML cores = {cores}   "
          f"expected {expected_active} SM / {expected_active * cps} cores")
    if sm is None or sm != expected_active:
        ok = False
    if cores is None or cores != expected_active * cps:
        ok = False
    xids = _ovr_dmesg_xid_lines(bdf)
    if xids is None:
        print("  Xid: dmesg unavailable (dmesg_restrict?) - check journalctl -k manually")
    elif xids:
        print(f"  Xid: {len(xids)} line(s) in dmesg (latest: {xids[-1][:160]})")
        ok = False
    else:
        print("  Xid: 0 in dmesg")
    print(f"  VERDICT: {'UNLOCKED (volatile override live)' if ok else 'NOT VERIFIED'}")
    return ok


def _run_pascal_unlock(devs, args):
    """PR #653 GP106 易失开核事务（standalone WRITE MODE）。

    replay 车道（默认）：quiesce → rmmod → 总线复位 → PTOP_SCRATCH1 冷断言
    → PMU DEVINIT probe（补丁脚本+stock trailer，预期 0x7000 拒绝）→ 读 PMU
    DMEM BRSS+0x24/+0x44 捕获 H0/H1 → 写入 final trailer 并复验 → 第二次
    总线复位 → upload/run final 镜像（预期 0x40007007）→ 读回判据 →
    modprobe → CUDA/NVML SM 数终验。零残留（复位/断电即回厂）。

    vbios 车道（--delivery vbios）：补丁镜像经 /proc/driver/nvidia/registry
    的 vbios= 二进制键注入（仅 proprietary nvidia.ko 580.x 实测消费；开核
    模块 gpuReadVbiosOverrideRegkeys 在 615 仍是 NOT_SUPPORTED stub），
    calib → probe → final 三轮 oracle。FUSECTRL 白名单在构建期与上传前复验
    强制，表操作码按 nouveau 语义展开/拒绝、地址按 init_nvreg 规范化。
    """
    if len(devs) != 1:
        print(f"REFUSED: --pascal-unlock needs exactly one card but {len(devs)} "
              "matched - pass --bdf or --select", file=sys.stderr)
        return 2
    if not sys.platform.startswith("linux"):
        print("REFUSED: --pascal-unlock（Linux 孪生）仅在 Linux 运行 - "
              "Windows 用 ssdiag --pascal-unlock", file=sys.stderr)
        return 2
    bdf, devpath = devs[0]
    delivery = getattr(args, "delivery", None) or "replay"
    dry = bool(getattr(args, "dry_run", False))
    rgc = getattr(args, "ram_group_count", None)
    rgi = getattr(args, "ram_group", None)
    if delivery not in ("replay", "vbios"):
        print(f"REFUSED: --delivery 只接受 replay|vbios（得到 {delivery!r}）",
              file=sys.stderr)
        return 2
    payload_file = getattr(args, "pascal_payload_file", None)
    payload_bytes = None
    if payload_file is not None:
        try:
            payload_bytes = pascal_load_payload_file(payload_file)
        except PascalUnlockError as e:
            print(f"REFUSED: {e}", file=sys.stderr)
            return 2

    prev = _pascal_state_read()
    if prev:
        if not dry:
            print(f"REFUSED: 前次运行留下崩溃状态 {PASCAL_UNLOCK_STATE_FILE}: "
                  f"{json.dumps(prev)[:160]} - 先按 README 恢复并删除该文件再继续",
                  file=sys.stderr)
            return 2
        print(f"  WARNING: 前次运行留下崩溃状态 {PASCAL_UNLOCK_STATE_FILE}: "
              f"{json.dumps(prev)[:160]} - dry-run 不触碰状态文件", file=sys.stderr)

    lock_fd = _ovr_acquire_lock()
    if lock_fd is None:
        print("REFUSED: 另一个事务持有 /run/nvidia-ovr.lock（单实例锁）",
              file=sys.stderr)
        return 2

    services = _ForceDiagServices()
    modules = sorted(_ovr_loaded_module_set())
    state = {"bdf": bdf, "delivery": delivery, "stage": "init"}
    rc = 2
    bar = None
    did_unload = False
    unload_attempted = False
    pmu_touched = False
    audio_unbound = []
    state_written = False

    # 1. 身份/die 门 + stock 快照（读；任何拒绝都在写之前）
    try:
        bar = Bar0(devpath, force_diag=False)
    except (PermissionError, RuntimeError, Bar0StrictDevmem) as e:
        print(f"REFUSED: BAR0 不可读（{e}）- 先卸载驱动或用 --force-diag 流程",
              file=sys.stderr)
        return 2
    try:
        boot0 = bar.rd(0)
        fam, _ = family_of(boot0)
        if fam != "pascal":
            print(f"REFUSED: {bdf} 不是 Pascal（PMC_BOOT_0 {boot0:#010x}）",
                  file=sys.stderr)
            return 2
        die = pascal_die_by_boot0(boot0)
        if die is None:
            print(f"REFUSED: {bdf} PMC_BOOT_0 {boot0:#010x} is not a known Pascal die",
                  file=sys.stderr)
            return 2
        devid_s = _read(os.path.join(devpath, "device")) if devpath else ""
        try:
            devid = int(devid_s, 16)
        except ValueError:
            devid = None
        if devid is None:
            print(f"REFUSED: {bdf} cannot parse a 10de PCI device ID from "
                  f"{devpath or '?'}/device", file=sys.stderr)
            return 2
        # Full Pascal policy: all device IDs on any known Pascal die are
        # accepted (GeForce 10-series, MX150/GP108, P104-100/GP104, P100, ...);
        # the die geometry check above is the only identity gate.
        release_selectors = getattr(args, "release_tpc_selectors", None) or []
        try:
            release_mask = resolve_pascal_release_mask(
                die, getattr(args, "release_mask", None), release_selectors)
        except PascalUnlockError as e:
            print(f"REFUSED: {e}", file=sys.stderr)
            return 2
        print(f"{bdf}: {die['name']} (10de:{devid_s}) "
              f"volatile TPC unlock (zero-sense, PR #653/#665) - delivery={delivery}"
              f"{' (dry-run)' if dry else ''}")
        stock = pascal_unlock_stock(bar, die)
        print(f"  stock: EN_SW_OVERRIDE={_pascal_fmt(stock['en_sw'])}"
              f" OPT_TPC_DISABLE={_pascal_fmt(stock['opt_tpc_disable'])}"
              f" OPT_NVENC_DISABLE={_pascal_fmt(stock.get('opt_nvenc_disable'))}"
              f" OPT_NVENC_DEFECTIVE={_pascal_fmt(stock.get('opt_nvenc_defective'))}"
              f" STATUS_OPT_NVENC={_pascal_fmt(stock.get('status_opt_nvenc'))}"
              f" STATUS_OPT_TPC={[hex(s) for s in stock['status_opt_tpc'] if s is not None]}")
        if stock.get("opt_gpc_disable") is not None:
            print(f"  stock(gpc): OPT_GPC_DISABLE={stock['opt_gpc_disable']:#x}"
                  f" OPT_GPC_DISABLE_CP={stock['opt_gpc_disable_cp']:#x}"
                  f" OPT_TPC_DISABLE_CP={stock['opt_tpc_disable_cp']:#x}"
                  f" OPT_PES_DISABLE={stock['opt_pes_disable']:#x}"
                  f" OPT_PES_DISABLE_CP={stock['opt_pes_disable_cp']:#x}"
                  f" OPT_GPC_DEFECTIVE={stock['opt_gpc_defective']:#x}"
                  f" OPT_PES_DEFECTIVE={stock['opt_pes_defective']:#x}"
                  f" STATUS_OPT_GPC={stock['status_opt_gpc']:#x}"
                  f" STATUS_OPT_PES={stock['status_opt_pes']}")
        if die.get("skip_readonly_jtagkey_shadow"):
            if stock.get("jtagkey_shadow_poison"):
                print("  note: GP100 OPT_JTAGKEY_ACC_DIS shadow 0x211f8 reads "
                      "0xbadf5040 [PRIV_VIOLATION] at L0 (R--4R read-only fused "
                      "bit, no shadow write). Payload omits this one shadow write "
                      "and readback cannot verify it; the other seven shadows are "
                      "restored/verified.")
            else:
                print("  note: GP100 OPT_JTAGKEY_ACC_DIS shadow 0x211f8 is R--4R "
                      "read-only; payload omits its write and readback verifies "
                      "it stays unchanged.")
        if die["die_id"] == 0x130:
            print("  WARNING: GP100/P100 unlock is experimental pending physical "
                  "zero-sense validation (local evidence is read-only: "
                  "docs/evidence/gp100-15fa-ph402-32g/); --force-multi-tpc is "
                  "required because a full release touches >1 TPC.")
        print("  note: OPT_*_DEFECTIVE=0 is NOT a hardware-health proof - "
              "满载逐 SM 校验是持卡人责任（GP104 G2 IMEM 反例）")
        if release_selectors:
            sel_txt = ", ".join(f"GPC{g}.TPC{t}"
                                for g, t in release_selectors)
            print(f"  plan: selected TPC(s) {sel_txt} -> release mask "
                  f"{release_mask:#x}")
        plan = pascal_unlock_plan(die, stock, release_mask=release_mask)
        sm_acc = pascal_sm_accounting(die, plan["expected_status"])
        print(f"  plan: release {plan['released_tpcs']} TPC -> "
              f"STATUS_GPC0={plan['expected_status'][0]:#x} "
              f"GPC0_FS={_pascal_fmt(plan['expected_gpc_fs'][0])}; expect "
              f"{sm_acc['active_tpcs']} TPC / {sm_acc['active_sms']} SM active "
              f"({sm_acc['sm_per_tpc']} SM/TPC, {sm_acc['cores_per_sm']} "
              f"cores/SM -> {sm_acc['active_cores']} cores); "
              f"NVENC release mask {plan.get('nvenc_release', 0):#x} -> "
              f"OPT_NVENC_DISABLE={_pascal_fmt(plan.get('expected_opt_nvenc_disable'))} "
              f"STATUS_OPT_NVENC={_pascal_fmt(plan.get('expected_status_nvenc'))}")
        if plan.get("surface_payload"):
            print(f"  plan: surface payload (whole-GPC release mask "
                  f"{plan['gpc_release_mask']:#x}, PES {plan['pes_release_mask']:#x}) -> "
                  f"OPT_GPC_DISABLE after {plan['expected_opt_gpc_disable']:#x} "
                  f"(CP {plan['expected_opt_gpc_disable_cp']:#x}) "
                  f"OPT_TPC_DISABLE_CP after "
                  f"{plan['expected_opt_tpc_disable_cp']:#x} "
                  f"OPT_PES_DISABLE after {plan['expected_opt_pes_disable']:#x} "
                  f"(CP {plan['expected_opt_pes_disable_cp']:#x}) "
                  f"STATUS_OPT_GPC after {plan['expected_status_gpc']:#x} "
                  f"STATUS_OPT_PES after {plan['expected_status_pes']}")
        elif (stock.get('opt_gpc_disable') or 0) != 0:
            print(f"  plan: OPT_GPC_DISABLE={stock['opt_gpc_disable']:#x} but no "
                  "whole-GPC release applied (partial cut) - GPC stays "
                  "fuse-disabled")
        if plan.get("nvenc_release"):
            print("  note: NVENC release requested - replay uses PR #674 "
                  "two-pass XVE SW_RESET automation; vbios delivery stays "
                  "single-pass and must not claim NVENC1 from "
                  "STATUS_OPT_NVENC=0 alone. NEVER write XVE GPU_RESET "
                  "(PCI config 0x700 bit0: hangs the host, PR #630).")
        if (stock.get('opt_nvenc_disable') or 0) & 0x3 and not plan.get('nvenc_release'):
            print("  note: OPT_NVENC_DISABLE is nonzero but no NVENC bit is "
                  "released (defect-marked or unreadable snapshot) - leaving "
                  "NVENC untouched")
        if plan["released_tpcs"] > 1 and not getattr(args, "force_multi_tpc", False):
            print("REFUSED: 多于一只 TPC 被释放（可能缺陷 bin 卡）；"
                  "--force-multi-tpc 显式放行", file=sys.stderr)
            return 2

        # 2. ROM 源 + 补丁镜像（离线；FUSECTRL 白名单构建期强制）
        if args.rom:
            with open(args.rom, "rb") as f:
                rom = f.read()
            if (len(rom) > 0x40000 or rom[0:2] != b"\x55\xaa"
                    or prom_pcir_info(rom, 0) is None):
                print(f"REFUSED: --rom {args.rom} 不是 55 AA/PCIR 镜像（或 > 256 KiB）",
                      file=sys.stderr)
                return 2
            rom_sha = hashlib.sha256(rom).hexdigest()
            print(f"  rom: {args.rom} ({len(rom)} B) sha256={rom_sha}")
            try:
                live = _pascal_prom_rom(bar)
            except PascalUnlockError as e:
                print(f"REFUSED: cannot compare --rom with live PROM ({e}) - "
                      "ROM identity pin requires a live read-back match (fail-closed)",
                      file=sys.stderr)
                return 2
            else:
                live_sha = hashlib.sha256(live).hexdigest()
                if live != rom:
                    print(f"REFUSED: --rom sha256={rom_sha} != live PROM "
                          f"sha256={live_sha} - ROM identity pin mismatch",
                          file=sys.stderr)
                    return 2
                print(f"  rom: live PROM sha256={live_sha} MATCHES --rom")
        else:
            rom = _pascal_prom_rom(bar)
            if len(rom) > 0x40000:
                print(f"REFUSED: PROM image {len(rom)} B > 256 KiB", file=sys.stderr)
                return 2
            print(f"  rom: PROM 现读 {len(rom)} B（55 AA/PCIR OK；不落盘）"
                  f" sha256={hashlib.sha256(rom).hexdigest()}")
        rgc_used = rgc
        if rgc_used is None:
            rgc_used = pascal_ramcfg_group_count(rom) or 1
            if rgc_used != 1:
                print(f"  ramcfg: BIT 'M' RAM group count = {rgc_used} "
                      "(override with --ram-group-count)")
        # PR #674: clearing OPT_NVENC_DISABLE with only one DEVINIT pass
        # leaves NVENC1 floorswept (0xbadf1301). Replay uses the verified
        # two-pass shape: pass 1 = zero-sense + NVENC + shadow restore;
        # Host XVE SW_RESET preserving EN_SW/OPT/shadows; pass 2 = final
        # GPC/TPC/PES/CP/NVENC writes with NO zero-sense.
        two_pass = (payload_bytes is None and delivery == "replay"
                    and bool(plan.get("nvenc_release")))
        if payload_bytes is not None:
            print(f"  note: --payload-file {payload_file} replaces the "
                  "generated payload; the release plan/read-back gates and "
                  "FUSECTRL/fuse checks still apply (single-pass only)")
            if plan.get("surface_payload"):
                print("  note: plan expects whole-GPC surface writes "
                      "(GPC/PES/CP); the custom payload must include them or "
                      "readback will report mismatches")
        if two_pass:
            try:
                payload1 = pascal_unlock_two_pass_payload1(stock, plan)
                payload2 = pascal_unlock_two_pass_payload2(plan)
            except PascalUnlockError as e:
                print(f"REFUSED: two-pass payload: {e}", file=sys.stderr)
                return 2
            print(f"  payload: two-pass XVE SW_RESET (pass1 {len(payload1)} B: "
                  "zero-sense+NVENC+shadows; pass2 "
                  f"{len(payload2)} B: final OPT writes, no zero-sense)")
            pass_specs = [("pass1", payload1), ("pass2", payload2)]
        elif payload_bytes is not None:
            if plan.get("nvenc_release"):
                print("  NOTE: --payload-file is single-pass; PR #674 shows "
                      "NVENC1 needs the replay two-pass XVE SW_RESET. TPC "
                      "readback remains valid; do not claim NVENC1 from "
                      "STATUS_OPT_NVENC=0 alone.")
            sha = hashlib.sha256(payload_bytes).hexdigest()
            print(f"  payload mode: custom file {payload_file} "
                  f"({len(payload_bytes)} B, sha256 {sha})")
            pass_specs = [(None, payload_bytes)]
        else:
            if plan.get("nvenc_release"):
                print("  NOTE: non-replay delivery is single-pass; PR #674 "
                      "shows NVENC1 needs the replay two-pass XVE SW_RESET. "
                      "TPC readback remains valid; do not claim NVENC1 from "
                      "STATUS_OPT_NVENC=0 alone.")
            pass_specs = [(None, None)]

        built = []
        for label, payload in pass_specs:
            try:
                p_img, p_prep = pascal_patch_image(
                    rom, stock, ram_group_count=rgc_used,
                    entry=getattr(args, "devinit_entry", None), plan=plan,
                    payload=payload)
            except PascalUnlockError as e:
                print(f"REFUSED: {('[' + label + '] ') if label else ''}{e}",
                      file=sys.stderr)
                return 2
            ep = f"patch[{label}]" if label else "patch"
            print(f"  {ep}: entry {p_prep['entry']:#x} "
                  f"entry-call {p_prep['entry_call']:#x} "
                  f"(displaced target {p_prep['orig_entry_target']:#x}) "
                  f"payload {p_prep['payload_len']} B / {len(p_prep['chunks'])} chunk(s)；"
                  f"stock {p_prep['stock_steps']} steps -> patched {p_prep['patched_steps']}")
            spans = " ".join(f"{s:#x}..{e:#x}" for s, e in p_prep["patch_spans"])
            print(f"  {ep} chunks: {spans}")
            top = " ".join(f"{k}={v}" for k, v in
                           sorted(p_prep['histogram'].items(), key=lambda x: -x[1])[:8])
            print(f"  histogram{('[' + label + ']') if label else ''}: {top}")
            # PMU DEVINIT upload/run plan（PR #653/#665 实际载具）。全部离线校验；
            # dry-run 在这里停止，不触碰设备。
            try:
                p_plan = _pascal_pmu_plan(p_img, p_prep["entry"])
            except PascalUnlockError as e:
                print(f"REFUSED: PMU upload plan{(' [' + label + ']') if label else ''}: {e}",
                      file=sys.stderr)
                return 2
            if not _pascal_pmu_contains(p_plan, p_prep["entry_call"], 3):
                print(f"REFUSED: patched entry CALL {p_prep['entry_call']:#x} is outside "
                      f"the uploaded boot-scripts blob {p_plan['scripts_addr']:#x}.."
                      f"{p_plan['scripts_addr'] + p_plan['scripts_len']:#x}",
                      file=sys.stderr)
                return 2
            for s, e in p_prep["patch_spans"]:
                if not _pascal_pmu_contains(p_plan, s, e - s):
                    print(f"REFUSED: patch span {s:#x}..{e:#x} is outside the uploaded "
                          f"boot-scripts blob {p_plan['scripts_addr']:#x}.."
                          f"{p_plan['scripts_addr'] + p_plan['scripts_len']:#x} - "
                          "PMU would never execute it", file=sys.stderr)
                    return 2
            app = p_plan["app"]
            preos = p_plan["preos"]
            pm = f"pmu[{label}]" if label else "pmu"
            print(f"  {pm}: app 0x04 boot={app['boot_size']} B code={app['code_size']} B "
                  f"data={app['data_size']} B init_pmu={app['init_addr_pmu']:#x} "
                  f"args_pmu={app['args_addr_pmu']:#x}; tables={p_plan['tables_len']} B "
                  f"@{p_plan['tables_addr']:#x}; scripts={p_plan['scripts_len']} B "
                  f"@{p_plan['scripts_addr']:#x}; "
                  f"preos={('0x01 (' + str(preos['boot_size'] + preos['code_size'] + preos['data_size']) + ' B)') if preos else 'absent'}; "
                  f"upload writes devinit={p_plan['devinit_writes']} "
                  f"preos={p_plan['preos_writes']} "
                  f"total={p_plan['devinit_writes'] + p_plan['preos_writes']} "
                  "(writes only; falcon reset/read/poll not counted)")
            built.append((label, p_img, p_prep, p_plan))
        patched, prep, pmu_plan = built[0][1], built[0][2], built[0][3]
        pass2_spec = built[1] if len(built) > 1 else None
        # Trailer/oracle plan: replay must upload a probe image first because
        # the PMU checks the 48 B trailer before running patched scripts.
        trailer_off = getattr(args, "trailer_offset", None)
        if trailer_off is None:
            try:
                all_walk = pascal_walk_all_scripts(patched, prep["entry"], rgc_used)
                trailer_off = pascal_find_trailer(patched, all_walk, prep["entry"])
            except PascalUnlockError as e:
                print(f"REFUSED: trailer walk: {e}", file=sys.stderr)
                return 2
        if trailer_off is None:
            print("REFUSED: 48 B trailer not located (pass --trailer-offset)",
                  file=sys.stderr)
            return 2
        for label, p_img, p_prep, p_plan in built:
            if label is not None:
                try:
                    p_walk = pascal_walk_all_scripts(p_img, p_prep["entry"], rgc_used)
                    t2 = pascal_find_trailer(p_img, p_walk, p_prep["entry"])
                except PascalUnlockError as e:
                    print(f"REFUSED: trailer walk [{label}]: {e}", file=sys.stderr)
                    return 2
                if t2 != trailer_off:
                    print(f"REFUSED: {label} trailer offset {t2} != "
                          f"pass1 {trailer_off:#x}", file=sys.stderr)
                    return 2
            try:
                _pascal_validate_trailer_location(
                    p_img, trailer_off, p_plan, p_prep["patch_spans"])
            except PascalUnlockError as e:
                print(f"REFUSED: trailer location{(' [' + label + ']') if label else ''}: {e}",
                      file=sys.stderr)
                return 2
        stock_trailer = rom[trailer_off:trailer_off + PASCAL_UNLOCK_TRAILER_LEN]
        print(f"  oracle: trailer @{trailer_off:#x} (48 B, stock {stock_trailer[:8].hex()}..); "
              "replay uses SBR#1 probe (mailbox 0x7000) -> PMU DMEM BRSS+0x24/+0x44 "
              "H0/H1 capture -> SBR#2 final upload"
              + ("; two-pass probes both images cold, then final pass1 -> XVE "
                 "SW_RESET -> final pass2" if two_pass else ""))
        if dry:
            print("  dry-run: 计划验证完毕 - 无 GPU 写/复位（仅只读 BAR0 与状态检查）")
            return 0

        # 3. 静默 + 卸载 + 总线复位（ovr-race 单卡流程）
        registry_path = "/proc/driver/nvidia/registry"
        if delivery == "vbios" and modules and not os.path.exists(registry_path):
            print("REFUSED: --delivery vbios needs proprietary nvidia.ko "
                  "(/proc/driver/nvidia/registry missing while modules are loaded)",
                  file=sys.stderr)
            return 2
        if modules:
            if not _systemd_usable():
                print("REFUSED: systemd 不可用 - 手动停 GPU 客户端/卸载 nvidia "
                      "后重跑", file=sys.stderr)
                return 2
            _ovr_quiesce(devpath, services)
            state_written = True
            state.update({"units": list(services.stopped),
                          "containers": [c[0] for c in services.stopped_containers],
                          "modules": modules})
            _pascal_state_write({**state, "stage": "unloaded",
                                 "t": time.time()})
            unload_attempted = True
            ok, detail = _ovr_unload_modules(modules)
            if not ok:
                print(f"REFUSED: nvidia 模块未卸净：{detail}", file=sys.stderr)
                return 2
            did_unload = True
            print("  unload-nvidia: ok")
        else:
            print("  driver not loaded - 直接使用当前状态（复位仍会执行）")

        def _reset_and_reopen():
            ok2, detail2 = _ovr_bus_reset(devpath)
            if not ok2:
                print(f"  bus-reset REFUSED: {detail2}", file=sys.stderr)
                return None
            print(f"  bus-reset: {detail2}")
            _ovr_fix_pci_cmd(devpath)
            bar2 = Bar0(devpath, force_diag=False)
            scratch = bar2.rd(PASCAL_UNLOCK_PTOP_SCRATCH1)
            if not _reg_readable(scratch):
                print(f"REFUSED: PTOP_SCRATCH1 读取 poison ({scratch:#010x}) - BAR0 不可信",
                      file=sys.stderr)
                bar2.close()
                return None
            if scratch & 2:
                print(f"REFUSED: PTOP_SCRATCH1={scratch:#x} DEVINIT_COMPLETED 未清 -"
                      " 复位不彻底（PR #653：PMU 会跳脚本）；完全断电再来",
                      file=sys.stderr)
                bar2.close()
                return None
            en_sw = bar2.rd(PASCAL_UNLOCK_EN_SW)
            if not _reg_readable(en_sw) or en_sw != 0:
                print(f"REFUSED: 复位后 EN_SW_OVERRIDE={en_sw:#x}（非冷态或 poison）",
                      file=sys.stderr)
                bar2.close()
                return None
            return bar2

        # PR #653 Linux method: remove/unbind the HDMI audio function before
        # resetting the bus; rebind is done in finally.
        try:
            audio_unbound = _pascal_hdmi_audio_unbind(devpath)
        except PascalUnlockError as e:
            print(f"REFUSED: {e}", file=sys.stderr)
            return 2
        bar.close()
        bar = None
        state_written = True
        _pascal_state_write({**state, "stage": "reset", "t": time.time()})
        bar = _reset_and_reopen()
        if bar is None:
            return 2

        rc = 1  # failure default: Ctrl-C/exception during replay must keep the state file
        if delivery == "replay":
            pmu_touched = True

            def _probe_capture(label, img, pprep, pplan):
                """Cold probe upload -> capture H0/H1 -> build final image."""
                ltag = f" [{label}]" if label else ""
                _pascal_state_write({**state,
                                     "stage": f"replay-probe-{label or '1'}",
                                     "t": time.time()})
                try:
                    probe_rep = _pascal_pmu_upload_run(
                        bar, img, pplan, expect_refused=True)
                except PascalUnlockError as e:
                    print(f"  pmu probe{ltag} FAILED: {e}", file=sys.stderr)
                    return None
                if probe_rep["mailbox"] != 0x00007000:
                    print(f"  REFUSED: probe{ltag} mailbox="
                          f"{probe_rep['mailbox']:#010x} != expected refusal "
                          "0x7000 - unexpected PMU trailer behavior; aborting "
                          "without final upload or read-back", file=sys.stderr)
                    return None
                print(f"  oracle{ltag}: probe upload refused as expected "
                      f"(mailbox={probe_rep['mailbox']:#010x} "
                      f"CPUCTL={probe_rep['cpuctl']:#010x}) - script did not run")
                found = _pascal_dmem_find_marker(bar)
                if found is None:
                    print(f"  REFUSED:{ltag} BRSS marker not found in PMU DMEM "
                          "0x400..0x800 after probe refusal - cannot capture "
                          "H0/H1 oracle", file=sys.stderr)
                    return None
                blob, base, enc, rel = found
                h0 = blob[rel + 0x24:rel + 0x34]
                h1 = blob[rel + 0x44:rel + 0x54]
                print(f"  oracle{ltag}: BRSS @PMU DMEM {base + rel:#x} "
                      f"(shift={enc[0]} aincr={enc[1]:#x}); H0 @ +0x24, "
                      f"H1 @ +0x44")
                print(f"  oracle{ltag}: h0={h0.hex()} h1={h1.hex()}")
                try:
                    _pascal_validate_oracle_digests(h0, h1, stock_trailer)
                    return _pascal_build_final_image(
                        img, trailer_off, h0, h1, pprep["entry"],
                        rgc_used, pprep["entry_call"], pprep["patch_spans"])
                except PascalUnlockError as e:
                    print(f"  REFUSED: oracle/final image{ltag}: {e}",
                          file=sys.stderr)
                    return None

            # 4a-1. Probe/final trailer oracle for each image while cold.
            # Two-pass probes both images before any final upload runs, so
            # the preserving XVE SW_RESET between passes never resets cold.
            captures = []
            p1_final = _probe_capture("pass1" if two_pass else None,
                                      patched, prep, pmu_plan)
            if p1_final is None:
                rc = 1
            else:
                captures.append(p1_final)
                if two_pass:
                    try:
                        bar.close()
                    except Exception:  # noqa: BLE001
                        pass
                    bar = None
                    _pascal_state_write({**state,
                                         "stage": "replay-probe2-reset",
                                         "t": time.time()})
                    bar = _reset_and_reopen()
                    if bar is None:
                        return 2
                    _, p2_img, p2_prep, p2_plan = pass2_spec
                    p2_final = _probe_capture("pass2", p2_img, p2_prep, p2_plan)
                    if p2_final is None:
                        rc = 1
                        captures.append(None)
                    else:
                        captures.append(p2_final)

            if captures and all(c is not None for c in captures):
                # 4a-2. Cold reset -> final pass 1 upload (trailer now carries
                # captured H0/H1), then optional PRE_OS.
                try:
                    bar.close()
                except Exception:  # noqa: BLE001
                    pass
                bar = None
                _pascal_state_write({**state, "stage": "replay-final-reset",
                                     "t": time.time()})
                bar = _reset_and_reopen()
                if bar is None:
                    return 2
                _pascal_state_write({**state, "stage": "replay-final",
                                     "t": time.time()})
                final_img, final_plan = captures[0]
                rep = None
                try:
                    rep = _pascal_pmu_upload_run(bar, final_img, final_plan)
                except PascalUnlockError as e:
                    print(f"  pmu final DEVINIT FAILED: {e}", file=sys.stderr)
                if rep is not None:
                    print(f"  pmu: DEVINIT final upload/run OK: "
                          f"mailbox={rep['mailbox']:#010x} "
                          f"CPUCTL={rep['cpuctl']:#010x} "
                          f"preos={'ran' if rep['preos_ran'] else 'skipped'} "
                          f"upload_writes_devinit={final_plan['devinit_writes']} "
                          f"preos={final_plan['preos_writes']}")
                    if two_pass:
                        # Pass 1 only did zero-sense + NVENC + shadows. Read it
                        # back before the preserving XVE SW_RESET, then run
                        # pass 2 (final OPT writes) without a bus reset.
                        if not _pascal_readback_verify_stage1(
                                bar, die, plan, stock):
                            print(red("  READBACK STAGE1 MISMATCH - 读回是唯一判据；"
                                      "同会话不再重试"), file=sys.stderr)
                            rc = 1
                        else:
                            print(green("  readback stage1 OK"))
                            try:
                                _pascal_xve_sw_reset_preserve(
                                    bar, devpath, boot0, die, plan, stock)
                            except PascalUnlockError as e:
                                print(f"  sw-reset FAILED: {e}", file=sys.stderr)
                                rc = 1
                            else:
                                final2_img, final2_plan = captures[1]
                                _pascal_state_write({**state,
                                                     "stage": "replay-pass2",
                                                     "t": time.time()})
                                rep2 = None
                                try:
                                    rep2 = _pascal_pmu_upload_run(
                                        bar, final2_img, final2_plan)
                                except PascalUnlockError as e:
                                    print(f"  pmu pass2 DEVINIT FAILED: {e}",
                                          file=sys.stderr)
                                if rep2 is not None:
                                    print(f"  pmu: DEVINIT pass2 upload/run OK "
                                          f"(no SBR): "
                                          f"mailbox={rep2['mailbox']:#010x} "
                                          f"CPUCTL={rep2['cpuctl']:#010x} "
                                          f"preos={'ran' if rep2['preos_ran'] else 'skipped'} "
                                          f"upload_writes_devinit="
                                          f"{final2_plan['devinit_writes']} "
                                          f"preos={final2_plan['preos_writes']}")
                                    rc = 0
                    else:
                        rc = 0
        else:
            # 4b. vbios 车道：calib → probe → final（每轮复位+模块循环；
            # 车道内每轮自行复位并重开 BAR0，先关掉主流程的映射）
            try:
                bar.close()
            except Exception:  # noqa: BLE001
                pass
            bar = None
            rc = _run_pascal_unlock_vbios(bdf, devpath, modules,
                                          patched, prep, rom, args)

        # 5. 读回判据（replay 车道；vbios 车道以 open 成功+轮内读回为准）
        if rc == 0 and delivery == "replay":
            if not _pascal_readback_verify(
                    bar, die, plan, stock, prep.get("expect_en_sw", 1)):
                print(red("  READBACK MISMATCH - 读回是唯一判据；同会话不再重试"),
                      file=sys.stderr)
                _pascal_state_write({**state, "stage": "readback-failed",
                                     "t": time.time()})
                rc = 1
            else:
                print(green("  readback OK"))
    finally:
        if bar is not None:
            try:
                bar.close()
            except Exception:  # noqa: BLE001
                pass
        # 6. 恢复：模块重载 + 服务复原（仅当本事务实际卸载/停服过）
        if did_unload or (unload_attempted and modules):
            if pmu_touched and rc != 0:
                print("  WARNING: PMU was executed and the transaction failed - "
                      "nvidia modules are left unloaded; fully power-cycle/reboot "
                      "before loading the driver again (state file kept)", file=sys.stderr)
            else:
                try:
                    _ovr_load_modules(modules)
                except Exception as e:  # noqa: BLE001
                    print(f"  module reload failed: {e}", file=sys.stderr)
        if audio_unbound:
            _pascal_hdmi_audio_rebind(audio_unbound)
        if services.stopped or services.stopped_containers:
            if not services.restore():
                print("  WARNING: 服务恢复不完整 - 见上方日志", file=sys.stderr)
        if state_written:
            if rc == 0:
                _pascal_state_clear()
            else:
                _pascal_state_write({**state, "stage": f"exit-{rc}",
                                     "t": time.time()})
        try:
            os.close(lock_fd)
        except OSError:
            pass

    if rc != 0:
        return rc

    # 7. 终验：原厂驱动接管后的 SM 数与寄存器读回（Pascal 专用核验）
    time.sleep(2.0)
    ok = _pascal_verify_sm(devpath, bdf, die, plan, stock,
                           prep.get("expect_en_sw", 1))
    return 0 if ok else 1


def _bip3_kind_of(name):
    for _nm, kind, _size in _BIP3_FIXED.values():
        if _nm == name:
            return kind
    for _nm, kind, _h, _c, _e in _BIP3_VAR.values():
        if _nm == name:
            return kind
    for _nm, _s in _BIP3_TABLE_FIXED.values():
        if _nm == name:
            return "table"
    for _nm, _h, _c, _e in _BIP3_TABLE_VAR.values():
        if _nm == name:
            return "table"
    if name in ("GENERIC_CONDITION", "RAM_RESTRICT_PLL"):
        return "table"
    return "?"


def _pascal_dmem_find_marker(bar, enc=None, window=(0x400, 0x800)):
    """Locate the VDE oracle marker 'BRSS' in PMU DMEM.

    Returns (blob, blob_base, (shift, aincr), rel) or None. `rel` is the
    marker offset inside blob; the computed digests sit at rel+0x24 (H0) and
    rel+0x44 (H1), each 16 bytes. The slots are ROM-dependent and always move
    with the marker: PR #665 GP102 BRSS 0x48c -> H0 0x4b0 / H1 0x4d0;
    gp104-1bb1-p4000 BRSS 0x4bc -> H0 0x4e0 / H1 0x500.
    """
    encs = []
    if enc is not None:
        encs.append(enc)
    for e in ((0, 0), (0, 0x0200_0000), (2, 0), (2, 0x0200_0000)):
        if e not in encs:
            encs.append(e)
    for e in encs:
        try:
            blob = pmu_dmem_read(bar, window[0], window[1] - window[0],
                                 addr_shift=e[0], aincr=e[1])
        except PascalUnlockError:
            continue
        # Marker dword 0x42525353 appears as byte string "SSRB" in GP102
        # 86.02.39.00.01 DMEM (0x48c); accept both byte orders.
        rel = blob.find(b"BRSS")
        if rel < 0:
            rel = blob.find(b"SSRB")
        if rel >= 0 and rel + 0x54 <= len(blob):
            return blob, window[0], e, rel
    return None


def _pascal_validate_oracle_digests(h0, h1, stock_trailer):
    """Refuse fill/poison/stale digests before building the final image."""
    if len(h0) != 16 or len(h1) != 16:
        raise PascalUnlockError("oracle digest wrong length")
    for nm, v in (("H0", h0), ("H1", h1)):
        if all(b in (0x00, 0xFF) for b in v):
            raise PascalUnlockError(
                f"oracle {nm} is fill ({v.hex()}) - PMU DMEM port/layout wrong")
        if len(v) == 16 and all((int.from_bytes(v[i:i+4], "little") & 0xFFFF_FFF0)
                                == 0xDEAD_5EC0 for i in range(0, 16, 4)):
            raise PascalUnlockError(
                f"oracle {nm} is Falcon reset scrub ({v.hex()}) - PMU upload/read wrong")
    if h0 == stock_trailer[0:16]:
        raise PascalUnlockError(
            "captured H0 equals the stock trailer slot - probe image digest did not change")
    if h1 == stock_trailer[16:32] or h1 == stock_trailer[32:48]:
        raise PascalUnlockError(
            "captured H1 equals a stock trailer slot - probe image digest did not change")
    if h0 == h1:
        raise PascalUnlockError(
            "captured H0 == H1 - unexpected VDE digest layout; refusing")


def _run_pascal_unlock_vbios(bdf, devpath, modules, patched, prep, rom,
                             args):
    """vbios= 注册表键车道：calib → probe → final 三轮 oracle。

    每轮：卸净当前模块 → 总线复位 → modprobe nvidia（暴露
    /proc/driver/nvidia/registry，未 open 前不触发 RM init）→ O_WRONLY 写
    vbios= 并读回确认 → 加载其余栈 → 冷态断言（PTOP_SCRATCH1 bit1=0,
    EN_SW_OVERRIDE=0）→ open 目标卡节点触发 RM 消费镜像 → 观察结果 / 经
    BRSS 标记读 PMU DMEM（H0=BRSS+0x24, H1=BRSS+0x44）。仅 proprietary
    nvidia.ko（580.x）。
    """
    import glob
    registry = "/proc/driver/nvidia/registry"
    rgc = getattr(args, "ram_group_count", None) or pascal_ramcfg_group_count(rom) or 1
    trailer_off = getattr(args, "trailer_offset", None)
    if trailer_off is None:
        trailer_off = pascal_find_trailer(
            patched, pascal_walk_all_scripts(patched, prep["entry"], rgc), prep["entry"])
    if trailer_off is None or trailer_off + PASCAL_UNLOCK_TRAILER_LEN > len(patched):
        print("REFUSED: 48 B 尾部定位失败 - --trailer-offset 显式指定",
              file=sys.stderr)
        return 2
    stock_trailer = rom[trailer_off:trailer_off + PASCAL_UNLOCK_TRAILER_LEN]
    print(f"  trailer: {trailer_off:#x}（48 B / 3 槽；stock "
          f"{stock_trailer[:8].hex()}…）")

    def inject(img, label):
        if not os.path.exists(registry):
            raise PascalUnlockError(
                f"/proc/driver/nvidia/registry missing before {label} injection "
                "(proprietary nvidia.ko required)")
        payload = b"vbios=" + img
        fd = os.open(registry, os.O_WRONLY)
        try:
            n = os.write(fd, payload)
        finally:
            os.close(fd)
        if n != len(payload):
            raise PascalUnlockError(
                f"short write to {registry}: {n}/{len(payload)} B")
        try:
            with open(registry, "rb") as f:
                rb = f.read(65536)
        except OSError as e:
            raise PascalUnlockError(f"registry read-back failed: {e}")
        if b"vbios" not in rb:
            raise PascalUnlockError(
                "registry read-back does not mention vbios - override not latched")
        print(f"  {label}: vbios= injected {len(payload)} B (registry read-back OK)")

    def round_cycle(img, label):
        """一轮 oracle：卸模块 → 复位 → modprobe nvidia → 注入 → 加载栈 →
        冷态断言 → open 目标卡 → 返回 (opened, bar_with_dmem_access)."""
        cur = sorted(_ovr_loaded_module_set())
        if cur:
            ok_u, det_u = _ovr_unload_modules(cur)
            if not ok_u:
                print(f"  {label}: unload FAILED: {det_u}", file=sys.stderr)
                return None, None
        ok2, detail2 = _ovr_bus_reset(devpath)
        if not ok2:
            print(f"  {label}: bus-reset REFUSED: {detail2}", file=sys.stderr)
            return None, None
        _ovr_fix_pci_cmd(devpath)
        ok_l, loaded = _ovr_load_modules(["nvidia"])
        if not ok_l:
            print(f"  {label}: modprobe nvidia FAILED - loaded={sorted(loaded)}",
                  file=sys.stderr)
            return None, None
        try:
            inject(img, label)
        except PascalUnlockError as e:
            print(f"  {label}: {e}", file=sys.stderr)
            return None, None
        if modules:
            ok_l2, loaded2 = _ovr_load_modules(modules)
            if not ok_l2:
                print(f"  {label}: modprobe stack FAILED - loaded={sorted(loaded2)}",
                      file=sys.stderr)
                return None, None
        # cold handoff assertion before any open (failed open leaves SCRATCH1=2)
        try:
            pre = Bar0(devpath, force_diag=False)
        except (PermissionError, RuntimeError, Bar0StrictDevmem) as e:
            print(f"  {label}: WARNING cannot pre-check BAR0 ({e}) - continuing",
                  file=sys.stderr)
        else:
            try:
                scratch = pre.rd(PASCAL_UNLOCK_PTOP_SCRATCH1)
                en_sw = pre.rd(PASCAL_UNLOCK_EN_SW)
                if not _reg_readable(scratch) or (scratch & 2) or en_sw != 0:
                    print(f"  {label}: REFUSED pre-open state PTOP_SCRATCH1={scratch:#x} "
                          f"EN_SW_OVERRIDE={en_sw:#x} - not cold "
                          "(a failed open leaves SCRATCH1=2)", file=sys.stderr)
                    return None, None
            finally:
                pre.close()
        if not glob.glob("/dev/nvidia[0-9]*"):
            print(f"  {label}: no /dev/nvidiaN node after modprobe nvidia - "
                  "cannot trigger RM init", file=sys.stderr)
            return None, None
        opened = _pascal_open_nvidia_devices(bdf)
        print(f"  {label}: open {'OK' if opened else 'REFUSED（预期路径：校验不过）'}")
        try:
            bar = Bar0(devpath, force_diag=False)
        except (PermissionError, RuntimeError, Bar0StrictDevmem):
            bar = None
        return opened, bar

    # calib：坏尾部 → 快速拒绝 → 校准 DMEM 端口编码 + BRSS 标记位置
    calib = pascal_make_image_variant(patched, trailer_off, "calib")
    opened, cbar = round_cycle(calib, "calib")
    enc = None
    if cbar is None:
        print("  calib: no BAR0/DMEM access after calib round - aborting",
              file=sys.stderr)
        return 2
    try:
        if opened:
            print("  calib: open 成功（意外 - 本卡尾部可能不被校验？中止，勿重试）",
                  file=sys.stderr)
            return 2
        res = _pascal_dmem_find_marker(cbar)
        if res is not None:
            _blob, base, enc, rel = res
            print(f"  calib: BRSS marker @PMU DMEM {base + rel:#x} "
                  f"（shift={enc[0]} aincr={enc[1]:#x}）")
        else:
            print("  calib: BRSS marker not in 0x400..0x800 (will retry in probe)",
                  file=sys.stderr)
    finally:
        cbar.close()

    # probe：stock 尾部 + 补丁脚本 → 拒（H 不匹配）→ 从 BRSS 标记捕获新算值
    probe = pascal_make_image_variant(patched, trailer_off, "probe")
    opened, pbar = round_cycle(probe, "probe")
    if pbar is None:
        print("  probe: no BAR0/DMEM access after probe round - aborting",
              file=sys.stderr)
        return 2
    try:
        if opened:
            print("  probe: open 成功（意外 - 补丁脚本未改变 H？中止）",
                  file=sys.stderr)
            return 2
        res = _pascal_dmem_find_marker(pbar, enc)
        if res is None:
            print("  probe: BRSS marker not found in PMU DMEM 0x400..0x800 - "
                  "use --pmu-dmem-dump to calibrate; zero writes", file=sys.stderr)
            return 2
        blob, base, enc, rel = res
        h0 = blob[rel + 0x24:rel + 0x34]
        h1 = blob[rel + 0x44:rel + 0x54]
        print(f"  probe: BRSS @{base + rel:#x} h0={h0.hex()} h1={h1.hex()}")
        try:
            _pascal_validate_oracle_digests(h0, h1, stock_trailer)
        except PascalUnlockError as e:
            print(f"  probe: {e}", file=sys.stderr)
            return 2
    finally:
        pbar.close()

    # final：捕获值入槽 → open 应成功
    final = pascal_make_image_variant(patched, trailer_off, "final",
                                      h0=h0, h1=h1)
    opened, fbar = round_cycle(final, "final")
    if fbar is not None:
        fbar.close()
    if not opened:
        print("  final: open 失败 - 捕获值未过检（读回为准；同会话不再重试）",
              file=sys.stderr)
        return 1
    print(green("  final: open OK - RM 已按补丁镜像跑 devinit"))
    return 0


def _run_pmu_dmem_dump(devs, spec):
    """READ-ONLY：PMU DMEM 端口读调试（oracle 槽位校准，Pascal only）。

    两种地址编码（字节/字）各打一遍 hex dump；含 poison 的编码标记跳过。
    仅写 Falcon 数据端口指针寄存器（DMEMC），不写任何其他寄存器。
    """
    if len(devs) != 1:
        print(f"REFUSED: --pmu-dmem-dump needs exactly one card (--bdf/--select)",
              file=sys.stderr)
        return 2
    try:
        a, b = spec.split("-", 1)
        start, end = int(a, 16), int(b, 16)
    except ValueError:
        print(f"bad --pmu-dmem-dump {spec!r}: hex A-B word range (e.g. 0x400-0x600)",
              file=sys.stderr)
        return 2
    if not (0 <= start < end <= 0x10000) or (end - start) > 0x4000:
        print(f"bad --pmu-dmem-dump {spec!r}: require 0 <= A < B <= 0x10000 "
              "and B-A <= 0x4000", file=sys.stderr)
        return 2
    bdf, devpath = devs[0]
    try:
        bar = Bar0(devpath, force_diag=False)
    except (PermissionError, RuntimeError, Bar0StrictDevmem) as e:
        print(f"REFUSED: BAR0 unavailable ({e})", file=sys.stderr)
        return 2
    try:
        boot0 = bar.rd(0)
        if pascal_die_by_boot0(boot0) is None:
            print(f"REFUSED: --pmu-dmem-dump is Pascal-only (PMC_BOOT_0 "
                  f"{boot0:#010x})", file=sys.stderr)
            return 2
        print(f"{bdf}: PMU DMEM dump {start:#x}..{end:#x} (read-only, port pointer only)")
        for shift in (0, 2):
            for aincr in (0, 0x0200_0000):
                print(f"  --- encoding shift={shift} aincr={aincr:#x} ---")
                try:
                    blob = pmu_dmem_read(bar, start, end - start,
                                         addr_shift=shift, aincr=aincr)
                except PascalUnlockError as e:
                    print(f"  unreadable: {e}")
                    continue
                for i in range(0, len(blob), 16):
                    chunk = blob[i:i + 16]
                    print(f"  {start + i:04x}  " + chunk.hex(' '))
    finally:
        bar.close()
    return 0


def fuse_window_base(fam):
    """Turing/Pascal/Maxwell keep the live option bank at 0x21000; GA100+ at 0x820000.

    Maxwell (GM10x/GM20x, families maxwell/maxwell2) shares the 0x21000
    option-bank address space: nouveau's gm107 fuse driver reads
    0x021100+addr on GM107..GP10x and the GM200 devinit tables reference
    0x21c1c / 0x21c38+4i (same addresses as Pascal STATUS_OPT_GPC/TPC_GPC).
    The Maxwell sweep is RAW ONLY: no Maxwell name catalog exists, so the
    Pascal catalog names must not be applied to its values."""
    if fam in ("turing", "pascal", "maxwell", "maxwell2"):
        return 0x0002_1000
    return 0x0082_0000


def dump_fuse_window(bar, fam):
    """Read-only sweep of 0x820000..0x825fff (Turing: 0x21000..0x26ffc;
    Pascal: NV_FUSE block 0x21000..0x21f54; Maxwell/maxwell2: raw
    0x21000..0x21ffc sweep, no name catalog)."""
    BASE, END = 0x0082_0000, 0x0082_5FFC
    turing = fam == "turing"
    pascal = fam == "pascal"
    maxwell = fam in ("maxwell", "maxwell2")
    if not (turing or pascal or maxwell or fam in ("ampere", "ada", "hopper")
            or fam.startswith("blackwell")):
        print(f"\n--- FUSE WINDOW SWEEP (read-only) {BASE:#010x}..{END + 3:#010x} ---")
        print("  skipped: the 0x820000 fuse/FEAT aperture is not mapped on this family")
        return []
    if pascal:
        base, end = PASCAL_FUSE_BASE, PASCAL_FUSE_END
        # 0x2100c FUSEWDATA is write-only and is skipped below.
        scanned = (end - base) // 4 + 1 - 1
        print(f"\n--- FUSE WINDOW SWEEP (read-only) {base:#010x}..{end + 3:#010x} ---")
        print("  note: Pascal NV_FUSE block (704 named entries in the default scan); "
              "0x2100c FUSEWDATA is write-only and is not read")
    elif maxwell:
        # one 4 KiB option-bank page: 0x21000..0x21ffc, FUSEWDATA skipped
        base, end = PASCAL_FUSE_BASE, PASCAL_FUSE_BASE + 0xFFC
        scanned = (end - base) // 4 + 1 - 1
        print(f"\n--- FUSE WINDOW SWEEP (read-only) {base:#010x}..{end + 3:#010x} ---")
        print("  note: Maxwell NV_FUSE block RAW sweep (no Maxwell name catalog exists -")
        print("        values are raw; the Pascal catalog names do NOT apply). 0x2100c is")
        print("        skipped (FUSEWDATA write-only on Pascal; skipped to stay side-effect free).")
        print("        Scout anchors (Pascal meanings, verify by read-back only):")
        print("        0x21000 FUSECTRL, 0x21040 EN_SW_OVERRIDE, 0x21354 OPT_TPC_DISABLE,")
        print("        0x21c1c STATUS_OPT_GPC, 0x21c38+4i STATUS_OPT_TPC_GPC")
    else:
        base = fuse_window_base(fam)
        end = base + (END - BASE)
        scanned = (end - base) // 4 + 1
        print(f"\n--- FUSE WINDOW SWEEP (read-only) {base:#010x}..{end + 3:#010x} ---")
        if turing:
            print("  note: Turing option bank is the GA100 layout at -0x7FF000; "
                  "0x820000..0x825fff is not the live option surface on this family")
    probe = bar.rd(base)
    if not _reg_readable(probe):
        print(f"  skipped: {base:#010x} reads {probe:#010x} "
              "(fuse window absent or blanked on this card)")
        return []
    hits = []
    priv_n = undec = swept = other = 0
    for off in range(base, end + 1, 4):
        if (pascal or maxwell) and off == PASCAL_FUSE_WRITE_ONLY:
            continue
        v = bar.rd(off)
        if v == 0:
            continue
        hits.append((off, v))
        b = pascal_badf_tag(v) if pascal else badf_bucket(v)
        if b == "PRIV_VIOLATION":
            priv_n += 1
        elif b == "BADF_UNDECODED":
            undec += 1
        elif b == "BADF_FLOORSWEPT":
            swept += 1
        elif b and b not in ("NO_DECODE", "KEY_READ_PROTECT",
                             "SPEEDO_IDDQ_READ_PROTECT"):
            other += 1
    i = 0
    while i < len(hits):
        j = i + 1
        while j < len(hits) and hits[j][0] == hits[j - 1][0] + 4:
            j += 1
        run = hits[i:j]
        print(f"  WIN {run[0][0]:#010x}..{run[-1][0]:#010x} "
              f"({len(run)} nonzero word(s))")
        for k in range(0, len(run), 8):
            chunk = run[k:k + 8]
            print(f"    {chunk[0][0]:#010x} " +
                  " ".join(f"{v:#010x}" for (_, v) in chunk))
        i = j
    print(f"  summary: {len(hits)}/{scanned} nonzero; badf buckets: "
          f"priv={priv_n} undecoded={undec} floorswept={swept} other={other}")
    return hits


def read_fuse_pdi(bar, fam):
    """64-bit per-card identity; only where the GA100-layout block answers."""
    if not (fam in ("ampere", "ada", "hopper") or fam.startswith("blackwell")):
        return None
    if not _reg_readable(bar.rd(0x0082_0000)):
        return None
    lo = bar.rd(0x0082_0344)
    hi = bar.rd(0x0082_0348)
    return ((hi & 0xFFFF_FFFF) << 32) | (lo & 0xFFFF_FFFF)


def write_fuse_json(base_path, gpu_index, total, data):
    """One JSON object per card, schema nvuu-ssdiag-fuse/1 (ssdiag 0.8.23)."""
    if total <= 1:
        path = base_path
    else:
        dot = base_path.rfind(".")
        if dot > 0:
            path = f"{base_path[:dot]}-gpu{gpu_index + 1}{base_path[dot:]}"
        else:
            path = f"{base_path}-gpu{gpu_index + 1}"
    out = ["{"]
    out.append('  "schema": "nvuu-ssdiag-fuse/1",')
    out.append('  "tool": "diag-unlock.py",')
    out.append(f'  "version": "{TOOL_VERSION}",')
    out.append(f'  "gpu_index": {gpu_index},')
    out.append(f'  "die": "{data["die"]}",')
    if data["device_id"] is not None:
        out.append(f'  "device_id": "{data["device_id"]:#06x}",')
    else:
        out.append('  "device_id": null,')
    if data["pdi"] is not None:
        out.append(f'  "pdi": "{data["pdi"]:#018x}",')
    else:
        out.append('  "pdi": null,')
    if data["rows_sha256"] is not None:
        out.append(f'  "rows_sha256": "{data["rows_sha256"]}",')
    else:
        out.append('  "rows_sha256": null,')
    out.append(f'  "rows_scope": "{data["scope"]}",')
    out.append(f'  "window_base": "{data["window_base"]:#010x}",')
    out.append('  "note": "raw row values may be device-unique; share the hash/PDI alone if unsure",')
    rows = data["rows"]
    if rows:
        body = ",\n".join(
            f'    {{"row": "{r:#05x}", "value": "{v:#010x}"}}' for r, v in rows)
        out.append(f'  "rows": [\n{body}\n  ],')
    else:
        out.append('  "rows": [],')
    wins = data["window"]
    if wins:
        body = ",\n".join(
            f'    {{"offset": "{o:#010x}", "value": "{v:#010x}"}}' for o, v in wins)
        out.append(f'  "window": [\n{body}\n  ]')
    else:
        out.append('  "window": []')
    out.append("}")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(out) + "\n")
    print(f"FUSE JSON: wrote {path} ({len(rows)} rows, {len(wins)} window words)")
    return path


# ---- timed OVR race mode (issue #237, Ada AD10x TPC RECONF unlock) ----
# STATUS_OPT_TPC_GPC = OPT_DISABLE | (RECONF & ~OVR) | CTRL on Ada.  The
# 3-phase sandwich sets OVR=1 for OBJGRMGR/OBJGR, drops OVR=0 while SEC2
# AHESASC runs (it returns 0x9F when the readout overlay disagrees with stock
# topology), and restores OVR=1 before OBJGR loads FECS/GPCCS.  Requires the
# loader to leave RECONFIG_PLM (0x8200d8) open.
OVR_GPC_MAX = 12
OVR_GPC_BASE = 0x0082_0A40
OVR_CTRL_BASE = 0x0082_0838
OVR_STATUS_BASE = 0x0082_0C38
OVR_RECONFIG_PLM = 0x0082_00D8
OVR_STATUS_OPT_GPC = 0x0082_0C1C  # bit set = whole GPC disabled
OVR_WPR_ALLOW_READ = 0x001F_A814
OVR_WPR_ALLOW_WRITE = 0x001F_A818
OVR_WPR1_LO = 0x001F_A81C
OVR_DEFAULT_SYNC_VALUE = 0x0800_0800
OVR_DEFAULT_LOCK_MASK = 0x80


def _ovr_word_readable(v):
    return v != 0xFFFF_FFFF and (v & 0xFFFF_0000) != 0xBADF_0000


def ovr_status_word(opt, reconf, ovr, ctrl):
    return opt | (reconf & ~ovr) | ctrl


def ovr_family_kind(boot0):
    """OVR family gate: Ada AD10x is the field-proven RECONF path; GA10x
    consumer 30-series (die 0xb7x) is the experimental OPT-plane probe."""
    fam, _ = family_of(boot0)
    if fam == "ada":
        return "ada"
    die = (boot0 >> 20) & 0xFFF
    if fam == "ampere" and 0xB70 <= die <= 0xB7F:
        return "ga10x"
    return None


def read_gpc_ovr_regs(bar, gpc):
    d = 4 * gpc
    if gpc < len(ADA_TPC_DEFECTIVE) and gpc < len(ADA_TPC_DISABLE_CP):
        defective = bar.rd(ADA_TPC_DEFECTIVE[gpc])
        disable_cp = bar.rd(ADA_TPC_DISABLE_CP[gpc])
        def_cp_known = True
    else:
        defective = 0
        disable_cp = 0
        def_cp_known = False
    status_gpc = bar.rd(OVR_STATUS_OPT_GPC)
    gpc_disable_known = _ovr_word_readable(status_gpc)
    gpc_disabled = gpc_disable_known and ((status_gpc >> gpc) & 1) != 0
    return {
        "gpc": gpc,
        "reconf": (bar.rd(ADA_TPC_RECONFIG[gpc])
                   if gpc < len(ADA_TPC_RECONFIG) else 0),
        "ctrl": bar.rd(OVR_CTRL_BASE + d),
        "ovr": bar.rd(OVR_GPC_BASE + d),
        "status": bar.rd(OVR_STATUS_BASE + d),
        "opt": (bar.rd(ADA_TPC_DISABLE[gpc])
                if gpc < len(ADA_TPC_DISABLE) else 0),
        "defective": defective,
        "disable_cp": disable_cp,
        "def_cp_known": def_cp_known,
        "gpc_disabled": gpc_disabled,
        "gpc_disable_known": gpc_disable_known,
    }


def _ovr_stale_gpc_ovr(regs):
    """Readable GPC_OVR words with any bit already set.

    A stale OVR anywhere in the 12-slot GPC map (not only the selected GPC)
    must refuse before teardown: the nvidia probe would otherwise initialize
    with OVR armed and fail in SEC2 AHESASC. Unreadable/all-ones tail slots
    are skipped.
    """
    stale = []
    for r in regs:
        ovr = r.get("ovr", 0)
        if _ovr_word_readable(ovr) and ovr != 0:
            stale.append((r["gpc"], ovr, OVR_GPC_BASE + 4 * r["gpc"]))
    return stale


def build_ovr_plan(r, mask_override=None):
    gpc = r["gpc"]
    if gpc >= OVR_GPC_MAX:
        raise ValueError(f"GPC{gpc} is outside the {OVR_GPC_MAX}-slot scan")
    for name, key in (("RECONF", "reconf"), ("CTRL", "ctrl"), ("OVR", "ovr"),
                      ("STATUS", "status"), ("OPT_DISABLE", "opt")):
        v = r[key]
        if not _ovr_word_readable(v):
            raise ValueError(f"GPC{gpc} {name}={v:#010x} is unreadable (badf/all-ones)")
    reconf = r["reconf"]
    if reconf & ~0x3F:
        raise ValueError(
            f"GPC{gpc} RECONF={reconf:#010x} has bits outside the 6-TPC mask - "
            "this slot is not a plain Ada RECONF row")
    if r["ovr"] & reconf:
        raise ValueError(
            f"GPC{gpc} OVR={r['ovr']:#x} already overrides RECONF={reconf:#x} bits; "
            "restart/clear OVR before a fresh race")
    if reconf == 0:
        raise ValueError(
            f"GPC{gpc} has no RECONF-disabled TPC bits (RECONF=0); nothing to enable via OVR")
    if not r.get("gpc_disable_known", False):
        raise ValueError(
            f"GPC{gpc} STATUS_OPT_GPC({OVR_STATUS_OPT_GPC:#x}) is unreadable; "
            "cannot verify whole-GPC state")
    if r.get("gpc_disabled", False):
        raise ValueError(
            f"GPC{gpc} is whole-GPC disabled (STATUS_OPT_GPC bit set); "
            "OVR cannot restore whole-GPC cuts")
    if not r.get("def_cp_known", False):
        raise ValueError(
            f"GPC{gpc} DEF/CP map unavailable for this slot; "
            "refusing protection-unmapped TPCs")
    defective = r.get("defective", 0)
    disable_cp = r.get("disable_cp", 0)
    if not _ovr_word_readable(defective) or not _ovr_word_readable(disable_cp):
        raise ValueError(
            f"GPC{gpc} DEFECTIVE/DISABLE_CP={defective:#010x}/{disable_cp:#010x} "
            "is unreadable; refusing to arm protected TPCs")
    protected = (defective | disable_cp) & 0x3F
    fused = (r["opt"] | r["ctrl"]) & 0x3F
    usable = reconf & ~protected & ~fused
    if mask_override is not None:
        if mask_override == 0:
            raise ValueError(f"GPC{gpc} --ovr-mask must be nonzero")
        if mask_override & ~reconf:
            raise ValueError(
                f"GPC{gpc} --ovr-mask {mask_override:#x} is not a subset of RECONF {reconf:#x}")
        if mask_override & protected:
            raise ValueError(
                f"GPC{gpc} --ovr-mask {mask_override:#x} overlaps OPT_TPC_DEFECTIVE("
                f"{defective:#x})/DISABLE_CP({disable_cp:#x}); refusing protected defects")
        if mask_override & fused:
            raise ValueError(
                f"GPC{gpc} --ovr-mask {mask_override:#x} overlaps OPT_DISABLE({r['opt']:#x})/"
                f"CTRL({r['ctrl']:#x}); OVR can only enable plain RECONF bits")
        mask = mask_override
    else:
        if usable == 0:
            raise ValueError(
                f"GPC{gpc} RECONF={reconf:#x} overlaps OPT_DISABLE({r['opt']:#x})/"
                f"CTRL({r['ctrl']:#x}) or protected DEF/CP({protected:#x}); "
                "no plain RECONF bits to target")
        mask = usable
    # Compare only the bits being toggled: non-full GPCs can carry sentinel
    # bits above their physical TPC width (AD103 GPC3 reads STATUS=0x30 with
    # OPT/RECONF/CTRL=0 - reading-notes 6o).
    expected_orig = ovr_status_word(r["opt"], reconf, r["ovr"], r["ctrl"])
    if (r["status"] & mask) != (expected_orig & mask):
        raise ValueError(
            f"GPC{gpc} stock STATUS&{mask:#x}={r['status'] & mask:#010x} != "
            f"(OPT|(RECONF&~OVR)|CTRL)&{mask:#x}={expected_orig & mask:#010x} "
            f"(STATUS={r['status']:#010x} OPT={r['opt']:#x} RECONF={reconf:#x} "
            f"OVR={r['ovr']:#x} CTRL={r['ctrl']:#x}); refusing to assume the OVR layer layout for these bits")
    drop_ovr = r["ovr"] & ~mask
    target_ovr = r["ovr"] | mask
    return {
        "gpc": gpc,
        "reconf": reconf,
        "ovr_orig": r["ovr"],
        "opt": r["opt"],
        "ctrl": r["ctrl"],
        "status_orig": r["status"],
        "mask": mask,
        "drop_ovr": drop_ovr,
        "target_ovr": target_ovr,
        "status_drop": ovr_status_word(r["opt"], reconf, drop_ovr, r["ctrl"]),
        "status_target": ovr_status_word(r["opt"], reconf, target_ovr, r["ctrl"]),
        "experimental_opt": False,
    }


def build_ga10x_ovr_probe_plan(r, mask_override=None):
    """GA10x experimental OVR probe plan: target currently disabled bits in the
    OPT_DISABLE plane (RECONF is 0 on consumer 30-series samples). OVR has
    never been observed to change an OPT cut; the probe measures the hardware
    instead of assuming it. Explicit --gpc + --ovr-mask only; protected DEF/CP
    bits and CTRL bits are refused."""
    gpc = r["gpc"]
    if gpc >= OVR_GPC_MAX:
        raise ValueError(f"GPC{gpc} is outside the {OVR_GPC_MAX}-slot scan")
    for name, key in (("RECONF", "reconf"), ("CTRL", "ctrl"), ("OVR", "ovr"),
                      ("STATUS", "status"), ("OPT_DISABLE", "opt")):
        v = r[key]
        if not _ovr_word_readable(v):
            raise ValueError(f"GPC{gpc} {name}={v:#010x} is unreadable (badf/all-ones)")
    if not r.get("gpc_disable_known", False):
        raise ValueError(
            f"GPC{gpc} STATUS_OPT_GPC({OVR_STATUS_OPT_GPC:#x}) is unreadable; "
            "cannot verify whole-GPC state")
    if r.get("gpc_disabled", False):
        raise ValueError(
            f"GPC{gpc} is whole-GPC disabled (STATUS_OPT_GPC bit set); "
            "OVR probe cannot touch whole-GPC cuts")
    if not r.get("def_cp_known", False):
        raise ValueError(
            f"GPC{gpc} DEF/CP map unavailable for this slot; "
            "refusing protection-unmapped TPCs")
    defective = r.get("defective", 0)
    disable_cp = r.get("disable_cp", 0)
    if not _ovr_word_readable(defective) or not _ovr_word_readable(disable_cp):
        raise ValueError(
            f"GPC{gpc} DEFECTIVE/DISABLE_CP={defective:#010x}/{disable_cp:#010x} "
            "is unreadable; refusing protected TPCs")
    if mask_override is None:
        raise ValueError(
            f"GPC{gpc}: GA10x experimental OVR probe requires explicit "
            "--gpc N --ovr-mask M (OPT-plane cut; no default selection)")
    mask = mask_override
    if mask == 0 or mask & ~0x3F:
        raise ValueError(
            f"GPC{gpc} --ovr-mask {mask:#x} must be a nonzero 6-bit TPC mask")
    protected = (defective | disable_cp) & 0x3F
    if mask & protected:
        raise ValueError(
            f"GPC{gpc} --ovr-mask {mask:#x} overlaps OPT_TPC_DEFECTIVE("
            f"{defective:#x})/DISABLE_CP({disable_cp:#x}); refusing protected defects")
    if mask & r["ctrl"]:
        raise ValueError(
            f"GPC{gpc} --ovr-mask {mask:#x} overlaps CTRL_OPT_TPC_GPC({r['ctrl']:#x}); "
            "refusing software-disabled bits")
    if mask & ~r["opt"]:
        raise ValueError(
            f"GPC{gpc} --ovr-mask {mask:#x} is not a subset of OPT_DISABLE({r['opt']:#x}); "
            "GA10x probe targets OPT-plane cuts only")
    if (r["status"] & mask) != mask:
        raise ValueError(
            f"GPC{gpc} STATUS={r['status']:#010x} does not show every masked OPT bit "
            f"disabled (mask={mask:#x}); nothing to probe")
    expected_orig = ovr_status_word(r["opt"], r["reconf"], r["ovr"], r["ctrl"])
    if (r["status"] & mask) != (expected_orig & mask):
        raise ValueError(
            f"GPC{gpc} stock STATUS&{mask:#x}={r['status'] & mask:#010x} != "
            f"(OPT|(RECONF&~OVR)|CTRL)&{mask:#x}={expected_orig & mask:#010x} "
            f"(STATUS={r['status']:#010x} OPT={r['opt']:#x} RECONF={r['reconf']:#x} "
            f"OVR={r['ovr']:#x} CTRL={r['ctrl']:#x}); refusing to assume the layer layout for these bits")
    drop_ovr = r["ovr"] & ~mask
    target_ovr = r["ovr"] | mask
    return {
        "gpc": gpc,
        "reconf": r["reconf"],
        "ovr_orig": r["ovr"],
        "opt": r["opt"],
        "ctrl": r["ctrl"],
        "status_orig": r["status"],
        "mask": mask,
        "drop_ovr": drop_ovr,
        "target_ovr": target_ovr,
        # Nominal formula values; the runtime probe overwrites both with
        # the measured STATUS readbacks before any trigger is started.
        "status_drop": expected_orig,
        "status_target": expected_orig,
        "experimental_opt": True,
    }


def select_ga10x_ovr_probe_plans(regs, requested=None, all_rec=False, mask_override=None):
    """Select explicit GA10x experimental OVR probe plans. No default/auto
    selection: every target needs both --gpc and --ovr-mask."""
    requested = list(requested or [])
    if all_rec:
        raise ValueError(
            "--all-rec is Ada RECONF-only; GA10x experimental OVR probe needs "
            "explicit --gpc N --ovr-mask M")
    if not requested:
        raise ValueError(
            "GA10x experimental OVR probe requires explicit --gpc N --ovr-mask M "
            "(no default selection; RECONF is 0 on 30-series)")
    seen = set()
    plans = []
    for g in requested:
        if g in seen:
            raise ValueError(f"duplicate --gpc {g}")
        seen.add(g)
        r = next((x for x in regs if x["gpc"] == g), None)
        if r is None:
            raise ValueError(f"GPC{g} not present in scan (0..{OVR_GPC_MAX - 1})")
        plans.append(build_ga10x_ovr_probe_plan(r, mask_override))
    plans.sort(key=lambda p: p["gpc"])
    return plans


def select_ovr_plans(regs, requested=None, all_rec=False, mask_override=None):
    requested = list(requested or [])
    if all_rec and requested:
        raise ValueError("--all-rec and --gpc are mutually exclusive")
    if requested:
        seen = set()
        plans = []
        for g in requested:
            if g in seen:
                raise ValueError(f"duplicate --gpc {g}")
            seen.add(g)
            r = next((x for x in regs if x["gpc"] == g), None)
            if r is None:
                raise ValueError(f"GPC{g} not present in scan (0..{OVR_GPC_MAX - 1})")
            plans.append(build_ovr_plan(r, mask_override))
        plans.sort(key=lambda p: p["gpc"])
        return plans
    # Default (and explicit --all-rec): every GPC with usable plain RECONF
    # bits. build_ovr_plan excludes whole-GPC-disabled rows, DEF/CP-protected
    # bits, OPT/CTRL overlaps, unreadable/tail slots and protection-unmapped
    # high GPCs; each plan's mask is RECONF minus those excluded bits.
    plans = []
    for r in regs:
        try:
            plans.append(build_ovr_plan(r, mask_override))
        except ValueError:
            continue
    if not plans:
        raise ValueError(
            "no GPC with a plain stock RECONF cut found (need readable RECONF/OVR/STATUS "
            "matching the formula, no whole-GPC disable, and readable DEF/CP with no "
            "protected overlap)")
    return plans


def select_ovr_plan(regs, requested=None, mask_override=None):
    """Single-target compatibility wrapper."""
    req = [] if requested is None else [requested]
    plans = select_ovr_plans(regs, req, False, mask_override)
    return plans[0]


def resolve_ovr_race_timing(sync_wpr, drop_ms, restore_ms, hold_ms):
    if sync_wpr:
        if hold_ms is not None:
            raise ValueError(
                "--hold-ms is blind-mode only; with --sync-wpr use --restore-ms "
                "(delay after WPR1 lock)")
        return {
            "mode": "sync",
            "drop_after_tgsp_ms": 335 if drop_ms is None else drop_ms,
            "restore_after_lock_ms": 1 if restore_ms is None else restore_ms,
        }
    if drop_ms is None:
        raise ValueError(
            "blind --ovr-race requires --drop-ms D and --restore-ms R (or --hold-ms H), "
            "or use --sync-wpr for automatic T_gsp/WPR1-lock timing")
    if restore_ms is not None and hold_ms is not None:
        raise ValueError("--restore-ms and --hold-ms are mutually exclusive")
    if restore_ms is not None:
        restore = restore_ms
    elif hold_ms is not None:
        if hold_ms <= 0:
            raise ValueError("--hold-ms must be greater than 0")
        restore = drop_ms + hold_ms
    else:
        raise ValueError(
            "blind --ovr-race requires --restore-ms R (absolute from trigger) or --hold-ms H")
    if restore <= drop_ms:
        raise ValueError("blind --ovr-race requires restore later than drop")
    return {"mode": "blind", "drop_ms": drop_ms, "restore_ms": restore}


class _OvrTimeline:
    POLL_S = 0.0005

    def __init__(self, t0, sync_offset, sync_start, sync2=None, wpr1_start=0):
        self.t0 = t0
        self.sync_offset = sync_offset
        self.last_sync = sync_start
        # Default sync polls the adjacent WPR_ALLOW_WRITE register too: on
        # Windows Turing legacy the READ register reports 0x08000f00 at T_gsp
        # while WRITE reports 0x08000800, and lock is 0xf80 / 0x880.
        if sync2 is None:
            self.sync2_offset = None
            self.last_sync2 = None
        else:
            self.sync2_offset, self.last_sync2 = sync2
        self.wpr1_lo = wpr1_start
        self.next_poll = t0
        self.events = []

    def rel(self, now):
        return f"[+{(now - self.t0) * 1000.0:.3f}ms]"

    def note(self, now, msg):
        self.events.append(f"{self.rel(now)} {msg}")

    def sync_desc(self):
        if self.sync2_offset is not None:
            v2 = self.last_sync2 if self.last_sync2 is not None else 0
            return (f"READ({self.sync_offset:#x})={self.last_sync:#010x} "
                    f"WRITE({self.sync2_offset:#x})={v2:#010x}")
        return f"sync({self.sync_offset:#x})={self.last_sync:#010x}"

    def poll(self, bar, now):
        if now < self.next_poll:
            return
        self.next_poll = now + self.POLL_S
        v = bar.rd(self.sync_offset)
        if v != self.last_sync:
            old = self.last_sync
            self.last_sync = v
            self.note(now, f"WPR sync reg({self.sync_offset:#x}) {old:#010x} -> {v:#010x}")
        if self.sync2_offset is not None:
            v2 = bar.rd(self.sync2_offset)
            if v2 != self.last_sync2:
                old = self.last_sync2
                self.last_sync2 = v2
                self.note(
                    now, f"WPR_ALLOW_WRITE({self.sync2_offset:#x}) {old:#010x} -> {v2:#010x}")
        lo = bar.rd(OVR_WPR1_LO)
        if lo != self.wpr1_lo:
            old = self.wpr1_lo
            self.wpr1_lo = lo
            self.note(now, f"WPR1_LO({OVR_WPR1_LO:#x}) {old:#010x} -> {lo:#010x}")

    def wait_until(self, bar, deadline):
        # Linux timers are high-resolution: sleep until 2 ms before the
        # deadline, then spin the final 2 ms for write precision. Sleeping
        # also keeps SCHED_FIFO CPU runtime under the default RT bandwidth
        # cap (950 ms per 1 s) on longer probes.
        while True:
            now = time.perf_counter()
            rem = deadline - now
            if rem <= 0:
                break
            self.poll(bar, now)
            if rem > 0.002:
                time.sleep(min(rem - 0.002, 0.005))
            else:
                break
        while time.perf_counter() < deadline:
            pass
        self.poll(bar, time.perf_counter())

    def wait_for_tgsp(self, bar, deadline, target, start, start2=None):
        start_match = _ovr_tgsp_pair_seen(start, start2, target)
        saw_nonmatch = not start_match
        while True:
            now = time.perf_counter()
            if now >= deadline:
                self.poll(bar, now)
                return None
            self.poll(bar, now)
            matched = _ovr_tgsp_pair_seen(self.last_sync, self.last_sync2, target)
            if matched and (not start_match or saw_nonmatch):
                return now
            if not matched:
                saw_nonmatch = True
            time.sleep(self.POLL_S)

    def lock_seen(self, sync_value, lock_mask):
        if _ovr_lock_seen(self.last_sync, sync_value, lock_mask):
            return True
        return (self.last_sync2 is not None
                and _ovr_lock_seen(self.last_sync2, sync_value, lock_mask))

    def wait_for_lock(self, bar, deadline, sync_value, lock_mask):
        while True:
            now = time.perf_counter()
            self.poll(bar, now)
            if self.lock_seen(sync_value, lock_mask):
                return now
            if now >= deadline:
                return None
            time.sleep(self.POLL_S)


def _ovr_tgsp_pair_seen(v1, v2, target):
    """T_gsp match requires every polled WPR_ALLOW register to match.
    When both READ and WRITE are polled, Ada's early booter-load transient
    (READ=0x08000e00, WRITE=0x08000800) is not a T_gsp: only the later
    (0x08000800, 0x08000800) pair is accepted (Turing Windows READ
    0x08000f00 paired with WRITE 0x08000800 is also accepted)."""
    return _ovr_tgsp_seen(v1, target) and (
        v2 is None or _ovr_tgsp_seen(v2, target))


def _ovr_tgsp_seen(v, target):
    """T_gsp marker match. Exact --sync-value always matches; the default
    0x08000800 also accepts the WPR2 secure-nibble variants observed on
    Windows: Turing legacy READ reports 0x08000f00 while WRITE reports
    0x08000800 (Ada Linux READ reports 0x08000800 directly). The pre-T_gsp
    Ada transient 0x08000e00 has nibble 0xe and is deliberately NOT matched."""
    if v == target:
        return True
    return (
        target == 0x0800_0800
        and _ovr_word_readable(v)
        and (v & 0x80) == 0
        and ((v & 0x0F00) == 0x0800 or (v & 0x0F00) == 0x0F00)
    )


def _ovr_lock_seen(v, sync_value, lock_mask):
    """WPR1 lock match: sync_value bits still present + lock_mask set.
    Accepts 0x08000880 and Turing READ 0x08000f80; rejects 0x08000080 and
    0x08000e00."""
    need = sync_value | lock_mask
    return _ovr_word_readable(v) and (v & need) == need


def _ovr_write_verified(bar, boot0, ovr_addr, status_addr, status_mask, value,
                        expected_status):
    cur_boot0 = bar.rd(0)
    if cur_boot0 != boot0:
        raise RuntimeError(
            f"BAR0 unmapped/teardown before write (PMC_BOOT_0={hx32(cur_boot0)})")
    bar.wr(ovr_addr, value)
    ovr_rb = bar.rd(ovr_addr)
    status_rb = bar.rd(status_addr)
    if ovr_rb != value:
        raise RuntimeError(
            f"OVR write {value:#010x} readback {ovr_rb:#010x} MISMATCH "
            "(PLM filter? RECONFIG_PLM closed?)")
    if (status_rb & status_mask) != (expected_status & status_mask):
        raise RuntimeError(
            f"STATUS after OVR={value:#010x} readback {status_rb:#010x}, "
            f"expected&{status_mask:#x}={expected_status & status_mask:#010x}")
    return ovr_rb, status_rb


def _restore_original_ovr(bar, boot0, ovr_addr, orig):
    cur_boot0 = bar.rd(0)
    if cur_boot0 != boot0:
        return (f"cleanup: BAR0 unmapped/teardown (PMC_BOOT_0={hx32(cur_boot0)}) - "
                "OVR not restored")
    bar.wr(ovr_addr, orig)
    rb = bar.rd(ovr_addr)
    if rb == orig:
        return f"cleanup: OVR restored to {orig:#010x} (readback {rb:#010x})"
    return f"cleanup: OVR restore MISMATCH wrote {orig:#010x}, readback {rb:#010x}"


def _ovr_plan_addrs(plan):
    return OVR_GPC_BASE + 4 * plan["gpc"], OVR_STATUS_BASE + 4 * plan["gpc"]


def _ovr_write_plans_phase(bar, boot0, plans, phase):
    """Write drop/target OVR to every selected GPC and verify readback."""
    results = []
    for plan in plans:
        ovr_addr, status_addr = _ovr_plan_addrs(plan)
        if phase == "drop":
            value, expected = plan["drop_ovr"], plan["status_drop"]
        else:
            value, expected = plan["target_ovr"], plan["status_target"]
        try:
            results.append(_ovr_write_verified(
                bar, boot0, ovr_addr, status_addr, plan["mask"], value, expected))
        except RuntimeError as e:
            raise RuntimeError(f"GPC{plan['gpc']}: {e}") from e
    return results


def _restore_original_ovrs(bar, boot0, plans):
    cur_boot0 = bar.rd(0)
    if cur_boot0 != boot0:
        return (f"cleanup: BAR0 unmapped/teardown (PMC_BOOT_0={hx32(cur_boot0)}) - "
                "OVR not restored")
    parts = []
    for plan in plans:
        ovr_addr, _ = _ovr_plan_addrs(plan)
        orig = plan["ovr_orig"]
        bar.wr(ovr_addr, orig)
        rb = bar.rd(ovr_addr)
        if rb == orig:
            parts.append(f"GPC{plan['gpc']} OVR restored to {orig:#010x} "
                         f"(readback {rb:#010x})")
        else:
            parts.append(f"GPC{plan['gpc']} OVR restore MISMATCH wrote {orig:#010x}, "
                         f"readback {rb:#010x}")
    return "cleanup: " + "; ".join(parts)


def _raise_race_priority():
    notes = []
    try:
        if hasattr(os, "setpriority"):
            os.setpriority(os.PRIO_PROCESS, 0, -20)
            notes.append("nice=-20")
    except OSError as e:
        notes.append(f"nice failed(errno {e.errno})")
    try:
        if hasattr(os, "sched_setscheduler") and hasattr(os, "SCHED_FIFO"):
            os.sched_setscheduler(0, os.SCHED_FIFO, os.sched_param(80))
            notes.append("SCHED_FIFO:80")
    except OSError as e:
        notes.append(f"SCHED_FIFO failed(errno {e.errno})")
    return ", ".join(notes) if notes else "unchanged"


def _ovr_proc_module_names(text):
    names = []
    for line in text.splitlines():
        parts = line.split()
        if parts:
            names.append(parts[0])
    return names


def _ovr_proc_modules():
    try:
        with open("/proc/modules") as f:
            return _ovr_proc_module_names(f.read())
    except OSError:
        return []


def _ovr_cmdline_module_blacklist(cmdline):
    names = []
    for tok in cmdline.split():
        if tok.startswith("module_blacklist="):
            for name in tok.split("=", 1)[1].split(","):
                name = name.strip()
                if name:
                    names.append(name)
    return names


_NVIDIA_GPU_MODULES = frozenset({
    "nvidia", "nvidia_drm", "nvidia_modeset", "nvidia_uvm", "nvidia_peermem",
})


def _is_nvidia_module(name):
    return name.replace("-", "_") in _NVIDIA_GPU_MODULES


def _ovr_linux_preflight_problems(loaded_modules, bound_driver, blacklisted,
                                  bdf="<bdf>"):
    loaded_nv = sorted({m for m in loaded_modules if _is_nvidia_module(m)})
    blocked_nv = sorted({m for m in blacklisted if _is_nvidia_module(m)})
    problems = []
    if loaded_nv:
        problems.append(
            "NVIDIA kernel module(s) already loaded: " + ", ".join(loaded_nv)
            + " - --ovr-race requires them unloaded so --trigger-cmd performs the probe. "
              "Stop the display manager / GPU clients and unload (`modprobe -r nvidia_uvm "
              "nvidia_drm nvidia_modeset nvidia`), then confirm `cat /proc/modules | "
              "grep '^nvidia'` is empty before re-running. Persistent autoload: avoid "
              "kernel `module_blacklist=` (trigger gets EPERM); use modprobe.blacklist= "
              "plus `alias <mod> off` + `blacklist <mod>` for nvidia* (kmod 34.4 ignores "
              "`install ... /bin/false` on modules with embedded softdep pre); also check "
              "setuid nvidia-modprobe callers (EGL/plasmalogin, libnvidia-api dlopen "
              "like openrgb) and distro softdeps (CachyOS amdgpu post: nvidia).")
    if bound_driver:
        problems.append(
            f"target {bdf} is bound to driver '{bound_driver}' - unbind it before the "
            f"race (`echo {bdf} > /sys/bus/pci/drivers/{bound_driver}/unbind`) so the "
            "trigger can bind nvidia while BAR0 stays mapped")
    if blocked_nv:
        problems.append(
            "kernel cmdline module_blacklist= contains " + ", ".join(blocked_nv)
            + " - the kernel rejects even `modprobe -C /dev/null nvidia` with EPERM for "
              "the whole boot; remove module_blacklist= from the boot entry and use "
              "modprobe.blacklist= / alias-off + blacklist in /etc/modprobe.d instead")
    return problems, loaded_nv, blocked_nv


def _linux_ovr_preflight(devpath):
    loaded = _ovr_proc_modules()
    bound = _bound_driver_name(devpath)
    try:
        with open("/proc/cmdline") as f:
            cmdline = f.read()
    except OSError:
        cmdline = ""
    blocked = _ovr_cmdline_module_blacklist(cmdline)
    problems, loaded_nv, blocked_nv = _ovr_linux_preflight_problems(
        loaded, bound, blocked, bdf=os.path.basename(devpath))
    warnings = []
    try:
        with open("/sys/module/firmware_class/parameters/path") as f:
            fw_path = f.read().strip()
    except OSError:
        fw_path = ""
    if fw_path:
        warnings.append(
            f"firmware_class.path is set to {fw_path!r} - if you staged a patched v67 "
            "payload, clear it with a newline (`printf '\\n' > "
            "/sys/module/firmware_class/parameters/path`); a 0-byte write is ignored")
    return problems, warnings, loaded_nv, bound, blocked_nv


_OVR_ACTIVE_TRIGGER = [None]


def _ovr_trigger_popen(cmd):
    """Spawn the OVR trigger in its own process group (POSIX) so a timeout or
    signal cleanup can terminate shell + modprobe grandchildren together."""
    kwargs = {"start_new_session": True} if os.name == "posix" else {}
    proc = subprocess.Popen(cmd, shell=True, **kwargs)
    _OVR_ACTIVE_TRIGGER[0] = proc
    return proc


def _ovr_trigger_terminate(proc, grace=2.0):
    """Best-effort termination of a trigger process group; never raises."""
    if proc is None:
        return
    try:
        if proc.poll() is not None:
            return
    except Exception:  # noqa: BLE001
        return
    def _signal(sig):
        try:
            if os.name == "posix":
                os.killpg(os.getpgid(proc.pid), sig)
            else:
                proc.terminate()
        except OSError:
            try:
                proc.terminate()
            except OSError:
                pass
    _signal(signal.SIGTERM)
    try:
        proc.wait(timeout=grace)
        return
    except Exception:  # noqa: BLE001
        pass
    _signal(getattr(signal, "SIGKILL", signal.SIGTERM))
    try:
        proc.wait(timeout=1.0)
    except Exception:  # noqa: BLE001
        pass


def _ovr_trigger_terminate_active():
    proc = _OVR_ACTIVE_TRIGGER[0]
    if proc is not None:
        _ovr_trigger_terminate(proc)
        _OVR_ACTIVE_TRIGGER[0] = None


def _run_ovr_race(devs, cfg):
    if len(devs) != 1:
        print(
            f"REFUSED: --ovr-race needs exactly one card but {len(devs)} matched - "
            "pass --bdf or --select", file=sys.stderr)
        return 2
    bdf, devpath = devs[0]
    if sys.platform.startswith("linux"):
        problems, warnings, loaded_nv, bound, blocked_nv = _linux_ovr_preflight(devpath)
        for warning in warnings:
            print(f"ovr-race WARNING: {warning}", file=sys.stderr)
        if problems:
            for problem in problems:
                print(f"ovr-race REFUSED: {problem}", file=sys.stderr)
            print("ovr-race: zero GPU writes - fix the Linux prep above and re-run",
                  file=sys.stderr)
            return 2
        print("ovr-race: Linux preflight OK: nvidia modules unloaded; target unbound "
              "(trigger can perform the probe)")
    try:
        bar = Bar0(devpath, force_diag=False)
    except (PermissionError, RuntimeError) as e:
        print(f"BAR0 unavailable: {e}", file=sys.stderr)
        return 1
    boot0 = bar.rd(0)
    if boot0 in (0, 0xFFFF_FFFF):
        print(
            f"ovr-race: BAR0 reads {'all zeros' if boot0 == 0 else 'all ones'} - "
            "device not accessible (D3 / MEM decode off / disabled); no blind write",
            file=sys.stderr)
        return 1
    fam, _ = family_of(boot0)
    family_kind = ovr_family_kind(boot0)
    if family_kind is None:
        print(
            f"ovr-race: family={fam} die={((boot0 >> 20) & 0xFFF):#05x} supported only "
            "on Ada AD10x (RECONF path) or experimental GA10x 0xb7x (30-series OPT "
            "probe; explicit --gpc N --ovr-mask M)",
            file=sys.stderr)
        return 2
    ga10x_experimental = family_kind == "ga10x"
    plm = bar.rd(OVR_RECONFIG_PLM)
    regs = [read_gpc_ovr_regs(bar, g) for g in range(OVR_GPC_MAX)]
    print(
        f"ovr-race: {bdf} PMC_BOOT_0={hx32(boot0)} family={fam} "
        f"mode={'ga10x-experimental-opt-probe' if ga10x_experimental else 'ada-reconf'} "
        f"RECONFIG_PLM({OVR_RECONFIG_PLM:#010x})={hx32(plm)} ({decode_plm(plm)})")
    print(
        "  GPC scan: gpc  OPT_DIS    RECONF     CTRL       OVR        STATUS     "
        "[OPT_DIS 0x820760+4g (GPC10/11 0x820BA0/A4), RECONF per-GPC map, "
        "CTRL 0x820838+4g, OVR 0x820A40+4g, STATUS 0x820C38+4g]")
    for r in regs:
        print(
            f"  GPC{r['gpc']:>2}  {r['opt']:#010x} {r['reconf']:#010x} "
            f"{r['ctrl']:#010x} {r['ovr']:#010x} {r['status']:#010x}")
    if plm != 0xFFFF_FFFF:
        print("  WARNING: RECONFIG_PLM is not OPEN; the loader must open 0x8200d8 "
              "first or Phase 1 read-back will refuse")
    stale = _ovr_stale_gpc_ovr(regs)
    if stale:
        for gpc, ovr, addr in stale:
            print(f"ovr-race REFUSED: GPC{gpc} OVR({addr:#010x})={hx32(ovr)} is already "
                  "armed - restart/clear OVR before a fresh race", file=sys.stderr)
        return 1
    try:
        if ga10x_experimental:
            plans = select_ga10x_ovr_probe_plans(
                regs, cfg["gpc"], cfg["all_rec"], cfg["mask"])
        else:
            plans = select_ovr_plans(regs, cfg["gpc"], cfg["all_rec"], cfg["mask"])
    except ValueError as e:
        print(f"ovr-race REFUSED: {e}", file=sys.stderr)
        return 1
    for plan in plans:
        print(
            f"  plan: GPC{plan['gpc']} mask={plan['mask']:#x} OVR {plan['ovr_orig']:#x} -> "
            f"drop {plan['drop_ovr']:#x} / target {plan['target_ovr']:#x} | "
            f"STATUS {plan['status_orig']:#x} -> drop {plan['status_drop']:#x} / "
            f"target {plan['status_target']:#x} | "
            f"experimental_opt={plan['experimental_opt']}")

    if sys.platform.startswith("linux"):
        late_problems, _, _, _, _ = _linux_ovr_preflight(devpath)
        if late_problems:
            for problem in late_problems:
                print(f"ovr-race REFUSED: {problem}", file=sys.stderr)
            print("ovr-race: zero GPU writes - Linux module/driver state changed after "
                  "startup preflight; re-run after fixing the above", file=sys.stderr)
            return 2

    # GA10x experimental OPT-plane probe: measure OVR target/drop STATUS
    # readbacks before any driver trigger. The documented formula with
    # RECONF=0 predicts no STATUS change (OVR cannot cancel an OPT cut); if
    # the silicon instead changes STATUS on the masked OPT bits, the
    # measured statuses become the timed-race expectations and the full
    # sandwich proceeds. A no-effect probe restores OVR and exits cleanly
    # without touching the driver.
    if any(p["experimental_opt"] for p in plans):
        no_effect = True
        probe_failure = None
        for plan in plans:
            ovr_addr, status_addr = _ovr_plan_addrs(plan)
            if bar.rd(0) != boot0:
                probe_failure = "BAR0 identity changed before GA10x OVR probe"
                break
            bar.wr(ovr_addr, plan["target_ovr"])
            t_ovr = bar.rd(ovr_addr)
            t_status = bar.rd(status_addr)
            if t_ovr != plan["target_ovr"] or not _ovr_word_readable(t_status):
                probe_failure = (
                    f"GPC{plan['gpc']} OVR probe write {plan['target_ovr']:#x} -> "
                    f"readback {hx32(t_ovr)} MISMATCH (PLM filter/RECONFIG_PLM "
                    f"closed or unreadable STATUS={hx32(t_status)})")
                break
            bar.wr(ovr_addr, plan["drop_ovr"])
            d_ovr = bar.rd(ovr_addr)
            d_status = bar.rd(status_addr)
            if d_ovr != plan["drop_ovr"] or not _ovr_word_readable(d_status):
                probe_failure = (
                    f"GPC{plan['gpc']} OVR probe drop write {plan['drop_ovr']:#x} -> "
                    f"readback {hx32(d_ovr)} MISMATCH (STATUS={hx32(d_status)})")
                break
            print(
                f"  GA10X-OVR-PROBE: GPC{plan['gpc']} OVR write latched "
                f"{plan['ovr_orig']:#x} -> {plan['target_ovr']:#x} "
                f"(readback {hx32(t_ovr)}), drop -> {plan['drop_ovr']:#x} "
                f"(readback {hx32(d_ovr)}); STATUS&{plan['mask']:#x}: "
                f"stock={plan['status_orig'] & plan['mask']:#x} "
                f"target(OVR={plan['target_ovr']:#x})={t_status & plan['mask']:#x} "
                f"drop(OVR={plan['drop_ovr']:#x})={d_status & plan['mask']:#x}")
            if (t_status & plan["mask"]) != (d_status & plan["mask"]):
                no_effect = False
                plan["status_target"] = (
                    (plan["status_orig"] & ~plan["mask"]) | (t_status & plan["mask"]))
                plan["status_drop"] = (
                    (plan["status_orig"] & ~plan["mask"]) | (d_status & plan["mask"]))
                print(
                    "  GA10X-OVR-PROBE: OVR CHANGED STATUS on masked OPT bits - "
                    f"override active; updated expectations drop={plan['status_drop']:#x} "
                    f"target={plan['status_target']:#x}")
            else:
                bar.wr(ovr_addr, plan["ovr_orig"])
        if probe_failure is not None:
            print(f"  {_restore_original_ovrs(bar, boot0, plans)}")
            print(f"ovr-race REFUSED: {probe_failure}", file=sys.stderr)
            return 1
        if no_effect:
            print(f"  {_restore_original_ovrs(bar, boot0, plans)}")
            print(
                "ovr-race: GA10X-OVR-PROBE NO-STATUS-EFFECT: OVR write/readback "
                "latched but masked STATUS bits are unchanged (OVR does not override "
                "the OPT cut on this die; expected with RECONF=0) - no driver trigger started")
            print(
                "ovr-race: RESULT=PROBE-OK (OVR write/readback verified and restored; "
                "OPT cut unchanged)")
            return 0

    if bar.rd(0) != boot0:
        print("ovr-race: BAR0 identity changed before Phase 1", file=sys.stderr)
        return 1
    p1_ok = True
    for plan in plans:
        ovr_addr, status_addr = _ovr_plan_addrs(plan)
        bar.wr(ovr_addr, plan["target_ovr"])
        p1_ovr = bar.rd(ovr_addr)
        p1_status = bar.rd(status_addr)
        ok = (p1_ovr == plan["target_ovr"]
              and (p1_status & plan["mask"]) == (plan["status_target"] & plan["mask"]))
        print(
            f"  PHASE 1 arm: GPC{plan['gpc']} OVR <- {plan['target_ovr']:#x} "
            f"readback={hx32(p1_ovr)} STATUS={hx32(p1_status)} -> "
            f"{'OK' if ok else 'MISMATCH'}")
        p1_ok = p1_ok and ok
    if not p1_ok:
        print(f"  {_restore_original_ovrs(bar, boot0, plans)}")
        print(
            "ovr-race REFUSED: Phase 1 read-back failed (PLM filter/RECONFIG_PLM closed "
            "or unexpected STATUS); trigger not started", file=sys.stderr)
        return 1

    prio = _raise_race_priority()
    timing = cfg["timing"]
    if timing["mode"] == "blind":
        timing_desc = (
            f"BLIND trigger-anchored drop=+{timing['drop_ms']}ms "
            f"restore=+{timing['restore_ms']}ms")
    else:
        timing_desc = (
            f"WPR-SYNC T_gsp+{timing['drop_after_tgsp_ms']}ms -> drop, "
            f"WPR1-lock+{timing['restore_after_lock_ms']}ms -> restore "
            f"(offset {cfg['sync_offset']:#x}, value {cfg['sync_value']:#010x}, "
            f"lock_mask {cfg['sync_lock_mask']:#x}, timeout {cfg['sync_timeout_ms']}ms)")
    print(f"  timing: {timing_desc}")
    print(f"  priority: {prio} (Linux CFS/RT preemption can still interrupt polling)")
    print(f"  trigger: {cfg['trigger_cmd']}")
    sys.stdout.flush()

    sync_start = bar.rd(cfg["sync_offset"])
    sync2 = (None if cfg["sync_offset"] != OVR_WPR_ALLOW_READ
             else (OVR_WPR_ALLOW_WRITE, bar.rd(OVR_WPR_ALLOW_WRITE)))
    sync2_start = sync2[1] if sync2 is not None else None
    wpr1_start = bar.rd(OVR_WPR1_LO)
    try:
        proc = _ovr_trigger_popen(cfg["trigger_cmd"])
    except OSError as e:
        msg = _restore_original_ovrs(bar, boot0, plans)
        print(f"ovr-race: trigger failed: {e}; {msg}", file=sys.stderr)
        return 1
    t0 = time.perf_counter()
    tl = _OvrTimeline(t0, cfg["sync_offset"], sync_start, sync2, wpr1_start)
    tl.note(t0, f"trigger spawned: {cfg['trigger_cmd']}")
    if sync2 is not None:
        baseline = (
            f"WPR baseline: READ({cfg['sync_offset']:#x})={sync_start:#010x} "
            f"WRITE({sync2[0]:#x})={sync2[1]:#010x} WPR1_LO={wpr1_start:#010x}")
    else:
        baseline = (
            f"WPR baseline: sync({cfg['sync_offset']:#x})={sync_start:#010x} "
            f"WPR1_LO={wpr1_start:#010x}")
    tl.note(t0, baseline)

    failure = None
    timing_ok = False
    if timing["mode"] == "blind":
        drop_at = t0 + timing["drop_ms"] / 1000.0
        tl.wait_until(bar, drop_at)
        now = time.perf_counter()
        if tl.lock_seen(cfg["sync_value"], cfg["sync_lock_mask"]):
            tl.note(
                now,
                f"PHASE 2 WARN: WPR1 lock bits already set at blind drop time "
                f"({tl.sync_desc()}); still firing")
        try:
            results = _ovr_write_plans_phase(bar, boot0, plans, "drop")
            for plan, (rb, st) in zip(plans, results):
                tl.note(
                    now,
                    f"PHASE 2 drop: GPC{plan['gpc']} OVR <- {plan['drop_ovr']:#x} "
                    f"readback={hx32(rb)} STATUS={hx32(st)} OK")
        except RuntimeError as e:
            failure = f"Phase 2 drop failed: {e}"
        if failure is None:
            restore_at = t0 + timing["restore_ms"] / 1000.0
            tl.wait_until(bar, restore_at)
            now = time.perf_counter()
            try:
                results = _ovr_write_plans_phase(bar, boot0, plans, "target")
                timing_ok = True
                for plan, (rb, st) in zip(plans, results):
                    tl.note(
                        now,
                        f"PHASE 3 restore: GPC{plan['gpc']} OVR <- "
                        f"{plan['target_ovr']:#x} readback={hx32(rb)} STATUS={hx32(st)} OK")
            except RuntimeError as e:
                failure = f"Phase 3 restore failed: {e}"
    else:
        timeout_at = t0 + cfg["sync_timeout_ms"] / 1000.0
        gsp_at = tl.wait_for_tgsp(
            bar, timeout_at, cfg["sync_value"], sync_start, sync2_start)
        if gsp_at is None:
            failure = (
                f"T_gsp marker {cfg['sync_value']:#010x} not detected before "
                f"--sync-timeout-ms {cfg['sync_timeout_ms']} (last: {tl.sync_desc()})")
        else:
            tl.note(gsp_at, f"T_gsp DETECTED: {tl.sync_desc()}")
            drop_at = gsp_at + timing["drop_after_tgsp_ms"] / 1000.0
            if drop_at >= timeout_at:
                failure = (
                    f"T_gsp+{timing['drop_after_tgsp_ms']}ms drop point exceeds "
                    f"--sync-timeout-ms {cfg['sync_timeout_ms']}")
            else:
                tl.wait_until(bar, drop_at)
                now = time.perf_counter()
                if tl.lock_seen(cfg["sync_value"], cfg["sync_lock_mask"]):
                    failure = (
                        f"WPR1 lock observed before scheduled drop ({tl.sync_desc()}) - "
                        "timing too late, detection/restore not attempted")
                else:
                    try:
                        results = _ovr_write_plans_phase(bar, boot0, plans, "drop")
                        elapsed_ms = (now - gsp_at) * 1000.0
                        for plan, (rb, st) in zip(plans, results):
                            tl.note(
                                now,
                                f"PHASE 2 drop (T_gsp+{elapsed_ms:.3f}ms): "
                                f"GPC{plan['gpc']} OVR <- {plan['drop_ovr']:#x} "
                                f"readback={hx32(rb)} STATUS={hx32(st)} OK")
                    except RuntimeError as e:
                        failure = f"Phase 2 drop failed: {e}"
            if failure is None:
                lock_at = tl.wait_for_lock(
                    bar, timeout_at, cfg["sync_value"], cfg["sync_lock_mask"])
                if lock_at is None:
                    failure = (
                        f"WPR1 lock not detected before --sync-timeout-ms "
                        f"{cfg['sync_timeout_ms']} (last: {tl.sync_desc()})")
                else:
                    tl.note(
                        lock_at,
                        f"WPR1 LOCK DETECTED: {tl.sync_desc()} "
                        f"(drop->lock margin {(lock_at - drop_at) * 1000.0:.3f}ms)")
                    restore_at = lock_at + timing["restore_after_lock_ms"] / 1000.0
                    tl.wait_until(bar, restore_at)
                    now = time.perf_counter()
                    try:
                        results = _ovr_write_plans_phase(bar, boot0, plans, "target")
                        timing_ok = True
                        elapsed_ms = (now - lock_at) * 1000.0
                        for plan, (rb, st) in zip(plans, results):
                            tl.note(
                                now,
                                f"PHASE 3 restore (WPR1-lock+{elapsed_ms:.3f}ms): "
                                f"GPC{plan['gpc']} OVR <- {plan['target_ovr']:#x} "
                                f"readback={hx32(rb)} STATUS={hx32(st)} OK")
                    except RuntimeError as e:
                        failure = f"Phase 3 restore failed: {e}"

    try:
        rc = proc.wait(timeout=30.0)
        trig_exit = f"exit={rc}"
        trig_ok = rc == 0
    except subprocess.TimeoutExpired:
        _ovr_trigger_terminate(proc)
        trig_exit = "timeout (terminated after 30s)"
        trig_ok = False
        failure = failure or "trigger did not exit within 30s"
    except Exception as e:
        _ovr_trigger_terminate(proc)
        trig_exit = f"wait error: {e}"
        trig_ok = False
    finally:
        _OVR_ACTIVE_TRIGGER[0] = None
    tl.note(time.perf_counter(), f"trigger exit: {trig_exit}")

    if not timing_ok:
        msg = _restore_original_ovrs(bar, boot0, plans)
        tl.note(time.perf_counter(), msg)

    for line in tl.events:
        print(f"  {line}")
    final_boot0 = bar.rd(0)
    final_ok = final_boot0 == boot0
    final_parts = []
    mismatch_parts = []
    if final_boot0 != boot0:
        mismatch_parts.append(
            f"PMC_BOOT_0={hx32(final_boot0)} expected {hx32(boot0)}")
    for plan in plans:
        ovr_addr, status_addr = _ovr_plan_addrs(plan)
        final_ovr = bar.rd(ovr_addr)
        final_status = bar.rd(status_addr)
        ok = (final_ovr == plan["target_ovr"]
              and (final_status & plan["mask"])
              == (plan["status_target"] & plan["mask"]))
        if not ok:
            final_ok = False
            mismatch_parts.append(
                f"GPC{plan['gpc']} expected OVR={plan['target_ovr']:#x} "
                f"STATUS&{plan['mask']:#x}={plan['status_target'] & plan['mask']:#x}, "
                f"got OVR={final_ovr:#x} STATUS={final_status:#x}")
        if len(plans) == 1:
            final_parts.append(f"OVR={hx32(final_ovr)} STATUS={hx32(final_status)}")
        else:
            final_parts.append(
                f"GPC{plan['gpc']} OVR={hx32(final_ovr)} STATUS={hx32(final_status)} "
                f"{'OK' if ok else 'MISMATCH'}")
    print(
        f"  final: {'; '.join(final_parts)} PMC_BOOT_0={hx32(final_boot0)} "
        f"{'OK' if final_ok else 'MISMATCH'}")
    driver = _bound_driver_name(devpath) or "(none)"
    print(f"  final driver binding: {driver}")
    driver_ok = driver == "nvidia" if sys.platform.startswith("linux") else True
    if not driver_ok:
        print("  REFUSED: final driver binding is not nvidia - the trigger did not "
              "complete the driver probe; a driver must be bound before reload/verify",
              file=sys.stderr)
    if trig_ok and timing_ok and final_ok and driver_ok:
        print(
            "ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check "
            "nvidia-smi / dmesg for driver acceptance)")
        print("ovr-race: IMPORTANT - this OVR TPC unlock is runtime-only and timing-sensitive:")
        print("ovr-race:   - Do NOT use S3 sleep/suspend while it is active (wake does not replay the loader; TPC topology mismatch can crash/hang).")
        print("ovr-race:   - Do NOT plain disable/re-enable the device, restart the PCI device, or unload/reload/update/reinstall the driver; ANY driver re-initialization must rerun --ovr-race, or the driver sees OVR=1 during SEC2 AHESASC and fails (Windows Code 43).")
        print("ovr-race:   - If the driver fails to initialize then rerun this same --ovr-race command to recover; if BAR0 is unmapped or RECONFIG_PLM is closed, replay the UEFI loader transaction.")
        return 0
    if failure is not None:
        print(f"ovr-race: FAIL: {failure}", file=sys.stderr)
    if not trig_ok:
        print(f"ovr-race: trigger exit was {trig_exit} (expected exit=0)", file=sys.stderr)
    if not driver_ok:
        print("ovr-race: FAIL: nvidia driver did not bind after the trigger", file=sys.stderr)
    if not final_ok:
        print(
            f"ovr-race: final read-back mismatch ({'; '.join(mismatch_parts)})",
            file=sys.stderr)
    print("ovr-race: RESULT=FAIL")
    return 1



def _ovr_multi_card_timing(cfg, prep, t0):
    """Per-card timed sandwich inside one shared driver-load window.

    prep already carries bar/boot0/plans and the pre-trigger WPR baselines
    (sync_start/sync2/wpr1_start). Runs in its own thread for --all-cards:
    waits for THIS card's T_gsp, drops OVR at T_gsp+drop, waits for THIS
    card's WPR1 lock, restores OVR at lock+restore (or the blind times).
    Returns (timing_ok, failure_message_or_None, timeline_events).
    """
    bar = prep["bar"]
    boot0 = prep["boot0"]
    plans = prep["plans"]
    timing = cfg["timing"]
    tl = _OvrTimeline(t0, cfg["sync_offset"], prep["sync_start"],
                      prep["sync2"], prep["wpr1_start"])
    failure = None
    timing_ok = False
    if timing["mode"] == "blind":
        drop_at = t0 + timing["drop_ms"] / 1000.0
        tl.wait_until(bar, drop_at)
        now = time.perf_counter()
        if tl.lock_seen(cfg["sync_value"], cfg["sync_lock_mask"]):
            tl.note(now, "PHASE 2 WARN: WPR1 lock bits already set at blind drop "
                          f"time ({tl.sync_desc()}); still firing")
        try:
            results = _ovr_write_plans_phase(bar, boot0, plans, "drop")
            for plan, (rb, st) in zip(plans, results):
                tl.note(now, f"PHASE 2 drop: GPC{plan['gpc']} OVR <- "
                             f"{plan['drop_ovr']:#x} readback={hx32(rb)} "
                             f"STATUS={hx32(st)} OK")
        except RuntimeError as e:
            failure = f"Phase 2 drop failed: {e}"
        if failure is None:
            restore_at = t0 + timing["restore_ms"] / 1000.0
            tl.wait_until(bar, restore_at)
            now = time.perf_counter()
            try:
                results = _ovr_write_plans_phase(bar, boot0, plans, "target")
                timing_ok = True
                for plan, (rb, st) in zip(plans, results):
                    tl.note(now, f"PHASE 3 restore: GPC{plan['gpc']} OVR <- "
                                 f"{plan['target_ovr']:#x} readback={hx32(rb)} "
                                 f"STATUS={hx32(st)} OK")
            except RuntimeError as e:
                failure = f"Phase 3 restore failed: {e}"
    else:
        timeout_at = t0 + cfg["sync_timeout_ms"] / 1000.0
        sync2_val = prep["sync2"][1] if prep["sync2"] is not None else None
        gsp_at = tl.wait_for_tgsp(bar, timeout_at, cfg["sync_value"],
                                  prep["sync_start"], sync2_val)
        if gsp_at is None:
            failure = (f"T_gsp marker {cfg['sync_value']:#010x} not detected before "
                       f"--sync-timeout-ms {cfg['sync_timeout_ms']} "
                       f"(last: {tl.sync_desc()})")
        else:
            tl.note(gsp_at, f"T_gsp DETECTED: {tl.sync_desc()}")
            drop_at = gsp_at + timing["drop_after_tgsp_ms"] / 1000.0
            if drop_at >= timeout_at:
                failure = (f"T_gsp+{timing['drop_after_tgsp_ms']}ms drop point exceeds "
                           f"--sync-timeout-ms {cfg['sync_timeout_ms']}")
            else:
                tl.wait_until(bar, drop_at)
                now = time.perf_counter()
                if tl.lock_seen(cfg["sync_value"], cfg["sync_lock_mask"]):
                    failure = ("WPR1 lock observed before scheduled drop "
                               f"({tl.sync_desc()}) - timing too late, "
                               "detection/restore not attempted")
                else:
                    try:
                        results = _ovr_write_plans_phase(bar, boot0, plans, "drop")
                        elapsed_ms = (now - gsp_at) * 1000.0
                        for plan, (rb, st) in zip(plans, results):
                            tl.note(now, f"PHASE 2 drop (T_gsp+{elapsed_ms:.3f}ms): "
                                         f"GPC{plan['gpc']} OVR <- "
                                         f"{plan['drop_ovr']:#x} readback={hx32(rb)} "
                                         f"STATUS={hx32(st)} OK")
                    except RuntimeError as e:
                        failure = f"Phase 2 drop failed: {e}"
            if failure is None:
                lock_at = tl.wait_for_lock(bar, timeout_at, cfg["sync_value"],
                                           cfg["sync_lock_mask"])
                if lock_at is None:
                    failure = (f"WPR1 lock not detected before --sync-timeout-ms "
                               f"{cfg['sync_timeout_ms']} (last: {tl.sync_desc()})")
                else:
                    tl.note(lock_at, f"WPR1 LOCK DETECTED: {tl.sync_desc()} "
                                     f"(drop->lock margin "
                                     f"{(lock_at - drop_at) * 1000.0:.3f}ms)")
                    restore_at = lock_at + timing["restore_after_lock_ms"] / 1000.0
                    tl.wait_until(bar, restore_at)
                    now = time.perf_counter()
                    try:
                        results = _ovr_write_plans_phase(bar, boot0, plans, "target")
                        timing_ok = True
                        elapsed_ms = (now - lock_at) * 1000.0
                        for plan, (rb, st) in zip(plans, results):
                            tl.note(now, f"PHASE 3 restore (WPR1-lock+{elapsed_ms:.3f}ms): "
                                         f"GPC{plan['gpc']} OVR <- "
                                         f"{plan['target_ovr']:#x} readback={hx32(rb)} "
                                         f"STATUS={hx32(st)} OK")
                    except RuntimeError as e:
                        failure = f"Phase 3 restore failed: {e}"
    return timing_ok, failure, tl.events


def _run_ovr_race_multi(devs, cfg):
    """Linux --all-cards batch race (one shared driver-load window).

    Windows ssdiag processes cards sequentially with a per-device PnP
    enable/disable; a Linux driver probe is one nvidia module load that
    touches every unbound card, so the batch uses a single shared window:
    all targets pass read-only preflight and are armed BEFORE the trigger
    is spawned, then each card drops/restores its own GPC_OVR at its own
    T_gsp / WPR1-lock transitions in its own thread. On any failure the
    original OVR words of every card are restored. Returns 0 only when the
    trigger exited 0 and every card's final read-back matches its target.
    """
    if len(devs) < 2:
        return _run_ovr_race(devs, cfg)
    preps = []
    for bdf, devpath in devs:
        problems, warnings, loaded_nv, bound, blocked_nv = _linux_ovr_preflight(devpath)
        for warning in warnings:
            print(f"ovr-race WARNING: {warning}", file=sys.stderr)
        if problems:
            for problem in problems:
                print(f"ovr-race REFUSED: {bdf}: {problem}", file=sys.stderr)
            for q in preps:
                q["bar"].close()
            return 2
        try:
            bar = Bar0(devpath, force_diag=False)
        except (PermissionError, RuntimeError) as e:
            print(f"ovr-race REFUSED: {bdf}: BAR0 unavailable: {e}", file=sys.stderr)
            for q in preps:
                q["bar"].close()
            return 1
        preps.append({"bdf": bdf, "devpath": devpath, "bar": bar})
    try:
        # read-only plan for every card before any BAR0 write
        for p in preps:
            bar = p["bar"]
            boot0 = bar.rd(0)
            if boot0 in (0, 0xFFFF_FFFF):
                raise RuntimeError(f"{p['bdf']}: BAR0 reads all zeros/all ones - "
                                   "device not accessible")
            fam, _ = family_of(boot0)
            kind = ovr_family_kind(boot0)
            if kind is None:
                raise RuntimeError(f"{p['bdf']}: family={fam} unsupported "
                                   "(Ada AD10x or experimental GA10x 0xb7x only)")
            plm = bar.rd(OVR_RECONFIG_PLM)
            if plm != 0xFFFF_FFFF:
                raise RuntimeError(f"{p['bdf']}: RECONFIG_PLM is not OPEN - replay the "
                                   "UEFI loader transaction first")
            regs = [read_gpc_ovr_regs(bar, g) for g in range(OVR_GPC_MAX)]
            stale = _ovr_stale_gpc_ovr(regs)
            if stale:
                msg = "; ".join(
                    f"GPC{gpc} OVR({addr:#010x})={hx32(ovr)} already armed"
                    for gpc, ovr, addr in stale)
                raise RuntimeError(f"{p['bdf']}: {msg} - clear all stale GPC_OVR "
                                   "words before a fresh race")
            try:
                plans = (select_ga10x_ovr_probe_plans(regs, cfg["gpc"], cfg["all_rec"],
                                                      cfg["mask"])
                         if kind == "ga10x" else
                         select_ovr_plans(regs, cfg["gpc"], cfg["all_rec"], cfg["mask"]))
            except ValueError as e:
                raise RuntimeError(f"{p['bdf']}: {e}")
            if any(plan["experimental_opt"] for plan in plans):
                raise RuntimeError(f"{p['bdf']}: GA10x experimental OPT probe is a "
                                   "measurement and is not supported with --all-cards")
            p.update(fam=fam, boot0=boot0, plm=plm, plans=plans)
            print(f"ovr-race: {p['bdf']} PMC_BOOT_0={hx32(boot0)} family={fam} "
                  f"RECONFIG_PLM({OVR_RECONFIG_PLM:#010x})={hx32(plm)}")
            for plan in plans:
                print(f"  plan: {p['bdf']} GPC{plan['gpc']} mask={plan['mask']:#x} OVR "
                      f"{plan['ovr_orig']:#x} -> drop {plan['drop_ovr']:#x} / target "
                      f"{plan['target_ovr']:#x} | STATUS {plan['status_orig']:#x} -> "
                      f"drop {plan['status_drop']:#x} / target "
                      f"{plan['status_target']:#x}")

        # Phase 1: arm every card before spawning the single trigger
        for p in preps:
            bar = p["bar"]
            if bar.rd(0) != p["boot0"]:
                raise RuntimeError(f"{p['bdf']}: BAR0 identity changed before Phase 1")
            p1_ok = True
            for plan in p["plans"]:
                ovr_addr, status_addr = _ovr_plan_addrs(plan)
                bar.wr(ovr_addr, plan["target_ovr"])
                p1_ovr = bar.rd(ovr_addr)
                p1_status = bar.rd(status_addr)
                ok = (p1_ovr == plan["target_ovr"]
                      and (p1_status & plan["mask"])
                      == (plan["status_target"] & plan["mask"]))
                print(f"  PHASE 1 arm: {p['bdf']} GPC{plan['gpc']} OVR <- "
                      f"{plan['target_ovr']:#x} readback={hx32(p1_ovr)} "
                      f"STATUS={hx32(p1_status)} -> {'OK' if ok else 'MISMATCH'}")
                p1_ok = p1_ok and ok
            if not p1_ok:
                raise RuntimeError(f"{p['bdf']}: Phase 1 read-back failed "
                                   "(PLM filter/RECONFIG_PLM closed or unexpected STATUS)")
    except RuntimeError as e:
        for q in preps:
            print(f"  {_restore_original_ovrs(q['bar'], q.get('boot0', 0),
                                          q.get('plans', []))}")
        for q in preps:
            q["bar"].close()
        print(f"ovr-race REFUSED: {e}; trigger not started", file=sys.stderr)
        return 1

    prio = _raise_race_priority()
    timing = cfg["timing"]
    if timing["mode"] == "blind":
        timing_desc = (f"BLIND trigger-anchored drop=+{timing['drop_ms']}ms "
                       f"restore=+{timing['restore_ms']}ms")
    else:
        timing_desc = (
            f"WPR-SYNC T_gsp+{timing['drop_after_tgsp_ms']}ms -> drop, "
            f"WPR1-lock+{timing['restore_after_lock_ms']}ms -> restore "
            f"(offset {cfg['sync_offset']:#x}, value {cfg['sync_value']:#010x}, "
            f"lock_mask {cfg['sync_lock_mask']:#x}, timeout {cfg['sync_timeout_ms']}ms)")
    print(f"  timing: {timing_desc}")
    print(f"  priority: {prio} (Linux CFS/RT preemption can still interrupt polling)")
    print(f"  trigger: {cfg['trigger_cmd']}")
    print(f"  batch: {len(preps)} cards share one driver-load window "
          "(per-card T_gsp/WPR1-lock timing)")
    for p in preps:
        bar = p["bar"]
        p["sync_start"] = bar.rd(cfg["sync_offset"])
        p["sync2"] = ((OVR_WPR_ALLOW_WRITE, bar.rd(OVR_WPR_ALLOW_WRITE))
                      if cfg["sync_offset"] == OVR_WPR_ALLOW_READ else None)
        p["wpr1_start"] = bar.rd(OVR_WPR1_LO)
    sys.stdout.flush()
    try:
        proc = _ovr_trigger_popen(cfg["trigger_cmd"])
    except OSError as e:
        for p in preps:
            print(f"  {_restore_original_ovrs(p['bar'], p['boot0'], p['plans'])}")
            p["bar"].close()
        print(f"ovr-race: trigger failed: {e}", file=sys.stderr)
        return 1
    t0 = time.perf_counter()
    results = {}

    def _worker(p):
        try:
            ok, fail, events = _ovr_multi_card_timing(cfg, p, t0)
            results[p["bdf"]] = (ok, fail, events)
        except Exception as e:  # noqa: BLE001
            results[p["bdf"]] = (False, f"timing worker error: {e}", [])

    threads = [threading.Thread(target=_worker, args=(p,), daemon=True) for p in preps]
    for th in threads:
        th.start()
    if timing["mode"] == "blind":
        budget = max(timing["drop_ms"], timing["restore_ms"]) / 1000.0
    else:
        budget = (cfg["sync_timeout_ms"] / 1000.0
                  + timing["restore_after_lock_ms"] / 1000.0)
    join_deadline = t0 + budget + 10.0
    for th in threads:
        th.join(max(0.0, join_deadline - time.perf_counter()))
    try:
        rc = proc.wait(timeout=max(1.0, join_deadline - time.perf_counter()))
        trig_exit = f"exit={rc}"
        trig_ok = rc == 0
    except subprocess.TimeoutExpired:
        _ovr_trigger_terminate(proc)
        trig_exit = "timeout (terminated)"
        trig_ok = False
    except Exception as e:  # noqa: BLE001
        _ovr_trigger_terminate(proc)
        trig_exit = f"wait error: {e}"
        trig_ok = False
    finally:
        _OVR_ACTIVE_TRIGGER[0] = None
    print(f"  trigger exit: {trig_exit}")

    all_ok = trig_ok
    # Workers are bounded by budget+margin; if one is still alive do not touch
    # its mapped BAR or restore original OVR underneath it.
    workers_done = not any(th.is_alive() for th in threads)
    if not workers_done:
        print("ovr-race FAIL: timing worker(s) still running after deadline - "
              "aborting without touching shared BAR mappings", file=sys.stderr)
        all_ok = False
    for p in preps:
        if workers_done:
            ok, fail, events = results.get(p["bdf"], (False, "timing worker did not finish", []))
        else:
            ok, fail, events = False, "timing worker still running", []
        print(f"ovr-race: {p['bdf']}:")
        for line in events:
            print(f"  {line}")
        if fail is not None:
            print(f"  FAIL: {fail}", file=sys.stderr)
        if not ok:
            all_ok = False
    for p in preps:
        if not workers_done:
            break
        bar = p["bar"]
        final_boot0 = bar.rd(0)
        final_ok = final_boot0 == p["boot0"]
        parts = []
        for plan in p["plans"]:
            ovr_addr, status_addr = _ovr_plan_addrs(plan)
            final_ovr = bar.rd(ovr_addr)
            final_status = bar.rd(status_addr)
            ok = (final_ovr == plan["target_ovr"]
                  and (final_status & plan["mask"])
                  == (plan["status_target"] & plan["mask"]))
            if not ok:
                final_ok = False
            parts.append(f"GPC{plan['gpc']} OVR={hx32(final_ovr)} "
                         f"STATUS={hx32(final_status)} {'OK' if ok else 'MISMATCH'}")
        driver = _bound_driver_name(p["devpath"]) or "(none)"
        print(f"  final {p['bdf']}: {'; '.join(parts)} PMC_BOOT_0={hx32(final_boot0)} "
              f"{'OK' if final_ok else 'MISMATCH'} driver={driver}")
        if driver != "nvidia":
            print(f"ovr-race REFUSED: {p['bdf']}: final driver binding is not nvidia - "
                  "the trigger did not complete the probe", file=sys.stderr)
            final_ok = False
        if not final_ok:
            all_ok = False
    if not all_ok and workers_done:
        # Contract: any failure restores the original OVR words of EVERY card.
        for p in preps:
            print(f"  {_restore_original_ovrs(p['bar'], p['boot0'], p['plans'])}")
    for p in preps:
        if workers_done:
            p["bar"].close()
    if all_ok:
        print("ovr-race: RESULT=RACE-OK (all cards: timing/write read-backs verified; "
              "check nvidia-smi / dmesg for driver acceptance)")
        print("ovr-race: IMPORTANT - this OVR TPC unlock is runtime-only and timing-sensitive:")
        print("ovr-race:   - Do NOT use S3 sleep/suspend while it is active.")
        print("ovr-race:   - Do NOT plain disable/re-enable the device, restart the PCI device, "
              "or unload/reload the driver; ANY driver re-initialization must rerun --ovr-race.")
        return 0
    print("ovr-race: RESULT=FAIL")
    return 1



# --- Ampere/Ada FEAT ECC + READOUT_3 解码与受控覆写 / XVE 冷复位 (GA102 10de:2208 实测) ---
# 参考: open-gpu-kernel-modules (ga100/dev_fuse.h), OE4T/linux-nvgpu (ga10b hw_fuse/hw_ltc),
# 以及 GA102 RTX 3080 Ti FE (10de:2208, PMC_BOOT_0=0xb72000a1) 逐位实测回读。
FEAT_PLM_0 = 0x0082_3800
FEAT_OVR_ECC = 0x0082_380C       # 6x [b3=OVR, b0=EN]: SM_LRF/L1_DATA/L1_TAG/LTC/DRAM/CBU
FEAT_OVR_ECC_1 = 0x0082_3810     # 10 对 -> READOUT_0[18,19,23..27,29..31]; [23:22] -> R2[3]
FEAT_READOUT_0 = 0x0082_3814
FEAT_OVR_ROW_REMAP = 0x0082_3824 # 受 0x823b00 (SOURCE_ENABLE=0x4, SEC2 专用) 门控
FEAT_READOUT_2 = 0x0082_3828
FEAT_OVR_ECC_2 = 0x0082_382C     # 2 对 -> READOUT_2[2:1]
FEAT_OVR_30 = 0x0082_3830        # [b2=OVR, b1:0=VAL] -> READOUT_3[1:0] (跨 FLR 保持)
FEAT_READOUT_3 = 0x0082_3834     # RO, 由 0x823830 与 0x823838 驱动
FEAT_OVR_38 = 0x0082_3838        # [b1=OVR, b0=VAL] -> READOUT_3[2] (跨 FLR 保持)
FUSE_OPT_ECC_EN = 0x0082_0228
FUSE_OPT_FEAT_OVR_DIS = 0x0082_03F0
FBPA_CSTATUS = 0x009A_020C
FBHUB_TOP_0 = 0x0010_0B18
FBHUB_TOP_1 = 0x0010_0B24
LOCAL_MEMORY_RANGE = 0x0010_0CE0
GFW_BOOT = 0x0011_8234
GFW_CPUCTL = 0x0011_0100
LTC0_LTS0_ECC_CTL = 0x0014_04EC
LTC0_LTS0_ECC_STA = 0x0014_04F0
LTC0_LTS0_ECC_COR = 0x0014_04F4
LTC0_LTS0_ECC_UNC = 0x0014_04F8
LTC0_LTS0_ECC_ADR = 0x0014_04FC
LTC0_LTS0_INTR3 = 0x0014_0588
XVE_CAP_VNDR = 0x0008_80B4        # [15:8]=next cap (0xc8 when MSI-X linked, 0x00 stock)
XVE_CAP_MSIX = 0x0008_80C8        # [7:0]=0x11 (MSI-X ID), [26:16]=table_size-1 (6 vecs on GA102)
XVE_PRIV_MISC_1 = 0x0008_841C     # b29 CYA_HIDE_MSIX_CAP (1=hidden, 0=visible; DevInit re-sets on FLR)
XVE_RESET_CTRL = 0x0008_8700
XVE_CYA_71C = 0x0008_871C         # b0=1 hides SR-IOV(0xbcc)+ARI(0xc14); gated by XVE_D4_PLM (0x88fec)
XVE_CYA_724 = 0x0008_8724         # [5:0] BAR1 size override -> REBAR_CTL[12:8]; gated by XVE_D4_PLM
XVE_ECAP_REBAR = 0x0008_8BB0      # [31:20]=next ext-cap (0xbcc SR-IOV unhidden, 0xc1c stock)
XVE_REBAR_CAP = 0x0008_8BBC       # PCIe ReBAR advertised size bitmap (bit n+4 = 2^n MiB)
XVE_REBAR_CTL = 0x0008_8BC0       # PCIe ReBAR active BAR1 size ([12:8] = log2 MiB)
XVE_SRIOV_VFS = 0x0008_8BD8       # [15:0]=InitialVFs, [31:16]=TotalVFs (driven by 0x88ce4 / XVE_D0_PLM)
XVE_CFG_DCC = 0x0008_8DCC         # [31]=EN, [3:0]=sel ReBAR max cap; gated by XVE_ED0_PLM (0x88ed0)
XVE_ED0_PLM = 0x0008_8ED0         # GA102 exact single PLM gate for 0x88dcc (stock=0xffffffcf)
XVE_D0_PLM = 0x0008_8FE8          # GA102 exact single PLM gate for 0x88ce4/0x8872c (stock=0xffffffcf)
XVE_D4_PLM = 0x0008_8FEC          # GA102 exact single PLM gate for 0x8871c/0x88724 (stock=0xffffffcf)
XVE_C_PLM = 0x0008_8FF8          # GA102 实测 0x88700 的精确单写 PLM 门控 (stock=0xffffff8f)
XVE_COLD_RESET_ARM = 0x0002_0002 # bit17=1 + counter=1 -> 配合 reset_subordinate 触发完整 AON 复位

_FEAT_ECC0_UNITS = (
    (12, "SM_LRF"),
    (13, "SM_L1_DATA"),
    (14, "SM_L1_TAG"),
    (15, "LTC"),
    (16, "DRAM"),
    (17, "SM_CBU"),
)

# GA102 (10de:2208) 3 模式实测验证表:
# - stock: 恢复默认 ECC=OFF
# - sram : dram_b16=0, 17 个 P8 安全 SRAM ECC 位置 1 (排除 0x823810[9:8]->R0[25] P0 148W 锁频位;
#          0 显存/带宽损失; L2 LTC 硬件校验实测激活; 实测 P8 8.13 W 空载)
# - full : dram_b16=1, 带内 1/16 GDDR6X DRAM ECC + 17 P8 安全 SRAM 位 (12288->11520 MiB, -15.2% 带宽)
ECC_OVERRIDE_MODES = {
    "stock": {
        "ecc0": 0x0088_8888,
        "ecc1": 0x002A_AAAA,
        "ecc2": 0x0000_0008,
        "ada_ecc1": 0x00AA_AAAA,
        "ada_ecc2": 0x0000_000A,
        "expect_dram": 0,
        "expect_sram_any": False,
        "desc": "stock ECC OFF",
    },
    "sram": {
        "ecc0": 0x0098_9999,
        "ecc1": 0x00FF_FEFF,
        "ecc2": 0x0000_000F,
        "expect_dram": 0,
        "expect_sram_any": True,
        "desc": "SRAM ECC ON (dram_b16=0, P8-safe 0x00fffeff excl R0[b25], zero VRAM/BW loss on GA102)",
    },
    "full": {
        "ecc0": 0x0099_9999,
        "ecc1": 0x00FF_FEFF,
        "ecc2": 0x0000_000F,
        "expect_dram": 1,
        "expect_sram_any": True,
        "desc": "DRAM + SRAM ECC ON (dram_b16=1, P8-safe 0x00fffeff excl R0[b25], 1/16 in-band parity)",
    },
}


def decode_feat_ecc(r0, r2, r34=0):
    """解码 FEAT_READOUT_0 (0x823814) / READOUT_2 (0x823828) / READOUT_3 (0x823834) 的 ECC 与扩展字段。"""
    ecc_r0 = r0 & 0xFFFF_F000
    dram = (r0 >> 16) & 1
    ecc0_on = [name for bit, name in _FEAT_ECC0_UNITS if (r0 >> bit) & 1]
    sram_r0_bits = (ecc_r0 & ~(1 << 16)).bit_count()
    r2_bits = (r2 & 0xE).bit_count()
    sram_total = sram_r0_bits + r2_bits
    return {
        "dram": bool(dram),
        "ecc0_units": ecc0_on,
        "sram_bits": sram_total,
        "r0_ecc_mask": ecc_r0,
        "r2_ecc_mask": r2 & 0xE,
        "r34_val": r34 & 0x7,
    }


def decode_xve_caps(d):
    """只读解码 GA102/Ampere/Ada XVE 隐藏能力位 (MSI-X / SR-IOV / ReBAR)。"""
    cap_vndr = d["xve_cap_vndr"]
    cap_msix = d["xve_cap_msix"]
    priv_misc_1 = d["xve_priv_misc_1"]
    cya_71c = d["xve_cya_71c"]
    ecap_rebar = d["xve_ecap_rebar"]
    rebar_cap = d["xve_rebar_cap"]
    rebar_ctl = d["xve_rebar_ctl"]
    sriov_vfs = d["xve_sriov_vfs"]

    msix_present = _reg_readable(cap_msix) and (cap_msix & 0xFF) == 0x11
    msix_vectors = (((cap_msix >> 16) & 0x7FF) + 1) if msix_present else 0
    msix_hidden = bool((priv_misc_1 >> 29) & 1) if _reg_readable(priv_misc_1) else None
    msix_linked = _reg_readable(cap_vndr) and ((cap_vndr >> 8) & 0xFF) == 0xC8

    sriov_hidden = bool(cya_71c & 1) if _reg_readable(cya_71c) else None
    sriov_linked = _reg_readable(ecap_rebar) and ((ecap_rebar >> 20) & 0xFFF) == 0xBCC
    sriov_total_vfs = ((sriov_vfs >> 16) & 0xFFFF) if _reg_readable(sriov_vfs) else 0

    rebar_bits = (rebar_cap & 0x00FF_FFF0) if _reg_readable(rebar_cap) else 0
    rebar_max_mb = (1 << (rebar_bits.bit_length() - 5)) if rebar_bits else 0
    rebar_cur_idx = ((rebar_ctl >> 8) & 0x1F) if _reg_readable(rebar_ctl) else None
    rebar_cur_mb = (1 << rebar_cur_idx) if rebar_cur_idx is not None and rebar_cur_idx <= 28 else 0

    return {
        "msix_cap_present": msix_present,
        "msix_vectors": msix_vectors,
        "msix_hidden": msix_hidden,
        "msix_linked": msix_linked,
        "sriov_hidden": sriov_hidden,
        "sriov_linked": sriov_linked,
        "sriov_total_vfs": sriov_total_vfs,
        "rebar_max_mb": rebar_max_mb,
        "rebar_cur_mb": rebar_cur_mb,
    }


def read_ampada_ecc_diag(bar):
    """只读采集 Ampere/Ada FEAT ECC、READOUT_3、FBPA/FBHUB/LTC0 与 XVE 能力/PLM 状态。"""
    r0 = bar.rd(FEAT_READOUT_0)
    r2 = bar.rd(FEAT_READOUT_2)
    r34 = bar.rd(FEAT_READOUT_3)
    d = {
        "feat_plm_0": bar.rd(FEAT_PLM_0),
        "opt_ecc_en": bar.rd(FUSE_OPT_ECC_EN),
        "opt_ovr_dis": bar.rd(FUSE_OPT_FEAT_OVR_DIS),
        "ecc0": bar.rd(FEAT_OVR_ECC),
        "ecc1": bar.rd(FEAT_OVR_ECC_1),
        "ecc2": bar.rd(FEAT_OVR_ECC_2),
        "r0": r0,
        "r2": r2,
        "r34": r34,
        "ovr30": bar.rd(FEAT_OVR_30),
        "ovr38": bar.rd(FEAT_OVR_38),
        "row_remap": bar.rd(FEAT_OVR_ROW_REMAP),
        "fbpa_cstatus": bar.rd(FBPA_CSTATUS),
        "fbhub_top_0": bar.rd(FBHUB_TOP_0),
        "fbhub_top_1": bar.rd(FBHUB_TOP_1),
        "local_mem_range": bar.rd(LOCAL_MEMORY_RANGE),
        "ltc0_sta": bar.rd(LTC0_LTS0_ECC_STA),
        "ltc0_cor": bar.rd(LTC0_LTS0_ECC_COR),
        "ltc0_unc": bar.rd(LTC0_LTS0_ECC_UNC),
        "ltc0_intr3": bar.rd(LTC0_LTS0_INTR3),
        "xve_c_plm": bar.rd(XVE_C_PLM),
        "xve_d0_plm": bar.rd(XVE_D0_PLM),
        "xve_d4_plm": bar.rd(XVE_D4_PLM),
        "xve_ed0_plm": bar.rd(XVE_ED0_PLM),
        "xve_reset_ctrl": bar.rd(XVE_RESET_CTRL),
        "xve_cap_vndr": bar.rd(XVE_CAP_VNDR),
        "xve_cap_msix": bar.rd(XVE_CAP_MSIX),
        "xve_priv_misc_1": bar.rd(XVE_PRIV_MISC_1),
        "xve_cya_71c": bar.rd(XVE_CYA_71C),
        "xve_cya_724": bar.rd(XVE_CYA_724),
        "xve_ecap_rebar": bar.rd(XVE_ECAP_REBAR),
        "xve_rebar_cap": bar.rd(XVE_REBAR_CAP),
        "xve_rebar_ctl": bar.rd(XVE_REBAR_CTL),
        "xve_sriov_vfs": bar.rd(XVE_SRIOV_VFS),
        "xve_cfg_dcc": bar.rd(XVE_CFG_DCC),
        "decoded": decode_feat_ecc(r0, r2, r34) if _reg_readable(r0) and _reg_readable(r2) else None,
    }
    d["xve_caps"] = decode_xve_caps(d)
    return d


def print_ampada_ecc_diag(bar, fam):
    """打印只读 Ampere/Ada FEAT ECC / READOUT_3 / LTC0 与 XVE 能力/PLM 诊断块。"""
    d = read_ampada_ecc_diag(bar)
    print(f"  --- ampere/ada FEAT ECC / READOUT_3 / XVE ({fam}, read-only) ---")
    plm0 = d["feat_plm_0"]
    print(f"  FEAT_PLM_0(0x823800)={hx32(plm0)} ({decode_plm(plm0)}) "
          f"OPT_ECC_EN(0x820228)={hx32(d['opt_ecc_en'])} "
          f"OPT_OVR_DIS(0x8203f0)={hx32(d['opt_ovr_dis'])}")
    print(f"  ECC0(0x82380c)={hx32(d['ecc0'])} ECC1(0x823810)={hx32(d['ecc1'])} "
          f"ECC2(0x82382c)={hx32(d['ecc2'])} ROW_REMAP(0x823824)={hx32(d['row_remap'])}")
    print(f"  READOUT_0(0x823814)={hx32(d['r0'])} READOUT_2(0x823828)={hx32(d['r2'])} "
          f"READOUT_3(0x823834)={hx32(d['r34'])} OVR30/38={hx32(d['ovr30'])}/{hx32(d['ovr38'])}")
    dec = d["decoded"]
    if dec is not None:
        units = ",".join(dec["ecc0_units"]) if dec["ecc0_units"] else "none"
        print(f"  ECC decoded: DRAM={'ON' if dec['dram'] else 'OFF'} "
              f"SRAM_bits={dec['sram_bits']} ecc0_units=[{units}] R34={dec['r34_val']:#x}")
    print(f"  FBPA_CSTATUS(0x9a020c)={hx32(d['fbpa_cstatus'])} "
          f"FBHUB_TOP(0x100b18/24)={hx32(d['fbhub_top_0'])}/{hx32(d['fbhub_top_1'])} "
          f"LMR(0x100ce0)={hx32(d['local_mem_range'])}")
    print(f"  LTC0_LTS0 ECC: STA={hx32(d['ltc0_sta'])} COR={hx32(d['ltc0_cor'])} "
          f"UNC={hx32(d['ltc0_unc'])} INTR3={hx32(d['ltc0_intr3'])}")
    xplm = d["xve_c_plm"]
    print(f"  XVE_C_PLM(0x088ff8)={hx32(xplm)} ({decode_plm(xplm)}) "
          f"XVE_RESET_CTRL(0x088700)={hx32(d['xve_reset_ctrl'])}")
    print(f"  XVE_PLMs: D0(0x088fe8)={hx32(d['xve_d0_plm'])} "
          f"D4(0x088fec)={hx32(d['xve_d4_plm'])} ED0(0x088ed0)={hx32(d['xve_ed0_plm'])}")
    xc = d["xve_caps"]
    msix_st = "UNREADABLE" if xc["msix_hidden"] is None else ("HIDDEN" if xc["msix_hidden"] else "VISIBLE")
    sriov_st = "UNREADABLE" if xc["sriov_hidden"] is None else ("HIDDEN" if xc["sriov_hidden"] else "VISIBLE")
    print(f"  XVE MSI-X: PRIV_MISC_1(0x08841c)={hx32(d['xve_priv_misc_1'])} ({msix_st}) "
          f"CAP_VNDR(0x0880b4)={hx32(d['xve_cap_vndr'])} (linked={'YES' if xc['msix_linked'] else 'NO'}) "
          f"CAP_MSIX(0x0880c8)={hx32(d['xve_cap_msix'])} (vecs={xc['msix_vectors']})")
    print(f"  XVE SR-IOV/ReBAR: 71C(0x08871c)={hx32(d['xve_cya_71c'])} ({sriov_st}, "
          f"linked={'YES' if xc['sriov_linked'] else 'NO'}, totalVFs={xc['sriov_total_vfs']}) "
          f"724={hx32(d['xve_cya_724'])} DCC={hx32(d['xve_cfg_dcc'])} "
          f"REBAR_CAP={hx32(d['xve_rebar_cap'])} (max={xc['rebar_max_mb']}MiB) "
          f"CTL={hx32(d['xve_rebar_ctl'])} (cur={xc['rebar_cur_mb']}MiB)")


def apply_ecc_override(bar, mode, fam=None, check_lmr_for_full=False):
    """在已开 FEAT_PLM_0 (0x823800) 且未禁用覆写前提下写入 ECC0/1/2 并严格回读验证。"""
    if mode not in ECC_OVERRIDE_MODES:
        raise ValueError(f"unknown ECC mode {mode!r} (expected stock, sram, or full)")
    boot0 = bar.rd(0)
    if fam is None:
        fam, _ = family_of(boot0)
    if fam not in ("ampere", "ada"):
        raise ValueError(
            f"--ecc-override supports Ampere/Ada 0x8238xx only (detected family={fam!r}; "
            "Turing has no 0x823800 cluster, Blackwell/Hopper unsupported)")
    ovr_dis = bar.rd(FUSE_OPT_FEAT_OVR_DIS)
    if ovr_dis != 0:
        raise RuntimeError(
            f"OPT_FEATURE_FUSES_OVERRIDE_DISABLE (0x8203f0)={hx32(ovr_dis)} != 0; "
            "zero GPU writes performed")
    plm0 = bar.rd(FEAT_PLM_0)
    if plm0 != 0xFFFF_FFFF:
        raise RuntimeError(
            f"FEAT_PLM_0 (0x823800)={hx32(plm0)} is CLOSED (need 0xffffffff opened by UEFI "
            "SEC2 payload); zero GPU writes performed")
    if check_lmr_for_full and mode == "full":
        lmr = bar.rd(LOCAL_MEMORY_RANGE)
        cur_r0 = bar.rd(FEAT_READOUT_0)
        if lmr != 0 and ((cur_r0 >> 16) & 1) == 0:
            raise RuntimeError(
                f"LOCAL_MEMORY_RANGE (0x100ce0)={hx32(lmr)} already programmed by DevInit with "
                "dram_b16=0; writing full post-DevInit causes kbusVerifyBar2_GM107 L2 evict "
                "timeout - pass --ecc-flr to arm in the pre-DevInit GFW window; zero GPU writes "
                "performed")
    cfg = ECC_OVERRIDE_MODES[mode]
    want_e0 = cfg["ecc0"]
    want_e1 = cfg["ada_ecc1"] if (fam == "ada" and "ada_ecc1" in cfg) else cfg["ecc1"]
    want_e2 = cfg["ada_ecc2"] if (fam == "ada" and "ada_ecc2" in cfg) else cfg["ecc2"]
    bar.wr(FEAT_OVR_ECC, want_e0)
    bar.wr(FEAT_OVR_ECC_1, want_e1)
    bar.wr(FEAT_OVR_ECC_2, want_e2)
    rb0 = bar.rd(FEAT_OVR_ECC)
    rb1 = bar.rd(FEAT_OVR_ECC_1)
    rb2 = bar.rd(FEAT_OVR_ECC_2)
    r0 = bar.rd(FEAT_READOUT_0)
    r2 = bar.rd(FEAT_READOUT_2)
    dec = decode_feat_ecc(r0, r2)
    reg_ok = (rb0 == want_e0 and rb1 == want_e1 and rb2 == want_e2)
    readout_ok = (
        int(dec["dram"]) == cfg["expect_dram"]
        and (dec["sram_bits"] > 0) == cfg["expect_sram_any"]
    )
    return {
        "ok": reg_ok and readout_ok,
        "reg_ok": reg_ok,
        "readout_ok": readout_ok,
        "fam": fam,
        "boot0": boot0,
        "mode": mode,
        "ecc0": rb0,
        "ecc1": rb1,
        "ecc2": rb2,
        "r0": r0,
        "r2": r2,
        "decoded": dec,
    }


def check_xve_cold_reset_gate(bar, fam=None):
    """检查 XVE_C_PLM (0x088ff8) 与 XVE_RESET_CTRL (0x088700) 是否满足冷复位前置条件(纯只读)。"""
    boot0 = bar.rd(0)
    if fam is None:
        fam, _ = family_of(boot0)
    if fam not in ("ampere", "ada"):
        raise ValueError(
            f"--xve-cold-reset supports Ampere/Ada only (detected family={fam!r}; "
            "Turing lacks 0x088ff8, Hopper/Blackwell unverified)")
    xplm = bar.rd(XVE_C_PLM)
    if xplm != 0xFFFF_FFFF:
        raise RuntimeError(
            f"XVE_C_PLM (0x088ff8)={hx32(xplm)} is CLOSED (need 0xffffffff opened by UEFI "
            "SEC2 payload); zero GPU writes performed")
    x700 = bar.rd(XVE_RESET_CTRL)
    if not _reg_readable(x700):
        raise RuntimeError(
            f"NV_XVE_RESET_CTRL (0x088700)={hx32(x700)} unreadable; zero GPU writes performed")
    return {"fam": fam, "boot0": boot0, "xve_c_plm": xplm, "xve_reset_ctrl": x700}


def _find_parent_bridge_dir(devpath):
    """定位目标 PCIe 设备的上游根端口/桥 sysfs 目录(含 reset_subordinate)。"""
    parent = os.path.dirname(os.path.realpath(devpath))
    if not parent or parent == "/":
        return None
    base = os.path.basename(parent)
    parts = base.split(":")
    if len(parts) != 3 or "." not in parts[2]:
        return None
    return parent


def _linux_unbound_preflight(devpath, mode_label):
    """确保所有 nvidia* 内核模块已卸载且目标设备未绑定驱动，避免带驱动复位/写入导致挂死。"""
    loaded_nv = sorted({m for m in _ovr_proc_modules() if _is_nvidia_module(m)})
    bound = _bound_driver_name(devpath)
    problems = []
    if loaded_nv:
        problems.append(
            f"NVIDIA kernel module(s) loaded: {', '.join(loaded_nv)} - {mode_label} requires "
            "them unloaded (`modprobe -r nvidia_drm nvidia_uvm nvidia_modeset nvidia`)")
    if bound:
        problems.append(
            f"target {os.path.basename(devpath)} is bound to driver '{bound}' - unbind before "
            f"{mode_label}")
    return problems


def _wait_bar0_ready(bar, timeout_s=3.0):
    """FLR/SBR 后轮询等待 PMC_BOOT_0 恢复有效值。"""
    deadline = time.monotonic() + timeout_s
    while time.monotonic() < deadline:
        v = bar.rd(0)
        if v not in (0, 0xFFFF_FFFF) and _reg_readable(v):
            return v
        time.sleep(0.01)
    return bar.rd(0)


def _wait_gfw_pre_devinit(bar, timeout_s=0.25):
    """After FLR, wait for GFW_BOOT > 0x1 and FEAT_PLM_0 to finish any brief post-FLR AON restore transient while LMR==0."""
    deadline = time.monotonic() + timeout_s
    gfw = bar.rd(GFW_BOOT)
    while time.monotonic() < deadline:
        gfw = bar.rd(GFW_BOOT)
        if not _reg_readable(gfw):
            break
        if (gfw & 0xFF) == 0xFF or bar.rd(LOCAL_MEMORY_RANGE) != 0:
            break
        if gfw > 0x001 and bar.rd(FEAT_PLM_0) == 0xFFFF_FFFF:
            break
        time.sleep(0.002)
    return gfw


def _wait_gfw_done(bar, timeout_s=3.0):
    """Wait for post-FLR GFW DevInit completion (GFW_BOOT&0xff==0xff and GFW_CPUCTL&0x10)."""
    deadline = time.monotonic() + timeout_s
    gfw = bar.rd(GFW_BOOT)
    cpu = bar.rd(GFW_CPUCTL)
    while time.monotonic() < deadline:
        gfw = bar.rd(GFW_BOOT)
        cpu = bar.rd(GFW_CPUCTL)
        if _reg_readable(gfw) and _reg_readable(cpu):
            if (gfw & 0xFF) == 0xFF and (cpu & 0x10) != 0:
                return True, gfw, cpu
        time.sleep(0.005)
    return False, gfw, cpu


def _run_ecc_override(devs, mode, do_flr=False):
    if len(devs) != 1:
        print(
            f"REFUSED: --ecc-override needs exactly one card but {len(devs)} matched - "
            "pass --bdf or --select", file=sys.stderr)
        return 2
    bdf, devpath = devs[0]
    if sys.platform.startswith("linux"):
        problems = _linux_unbound_preflight(devpath, "--ecc-override")
        if problems:
            for p in problems:
                print(f"ecc-override REFUSED: {p}", file=sys.stderr)
            print("ecc-override: zero GPU writes performed", file=sys.stderr)
            return 2
    if do_flr:
        reset_path = os.path.join(devpath, "reset")
        if not os.path.exists(reset_path):
            print(f"ecc-override REFUSED: sysfs FLR path missing ({reset_path})", file=sys.stderr)
            return 2
        try:
            with open(reset_path, "w") as f:
                f.write("1\n")
        except OSError as e:
            print(f"ecc-override REFUSED: FLR write failed: {e}", file=sys.stderr)
            return 1
        print(f"ecc-override: {bdf} FLR triggered (--ecc-flr)")
    try:
        bar = Bar0(devpath, force_diag=False)
    except (PermissionError, RuntimeError) as e:
        print(f"BAR0 unavailable: {e}", file=sys.stderr)
        return 1
    try:
        if do_flr:
            boot0 = _wait_bar0_ready(bar, timeout_s=3.0)
            if boot0 in (0, 0xFFFF_FFFF):
                print(f"ecc-override FAIL: PMC_BOOT_0 did not recover after FLR ({hx32(boot0)})",
                      file=sys.stderr)
                return 1
            gfw_pre = _wait_gfw_pre_devinit(bar)
            lmr_pre = bar.rd(LOCAL_MEMORY_RANGE)
            print(f"ecc-override: pre-DevInit window GFW_BOOT={hx32(gfw_pre)} LMR={hx32(lmr_pre)}")
        try:
            res = apply_ecc_override(bar, mode, check_lmr_for_full=True)
        except (ValueError, RuntimeError) as e:
            print(f"ecc-override REFUSED: {e}", file=sys.stderr)
            return 2
        die_id = (res["boot0"] >> 20) & 0xFFF
        if die_id not in (0x172, 0xB72):
            print(
                f"ecc-override NOTE: field-proven on GA102 (die 0x172/0xb72 / 10de:2208) only; "
                f"detected die 0x{die_id:03x} ({res['fam']}) - verify VRAM/FBPA readback after modprobe")
        if do_flr and res["ok"]:
            gfw_ok, gfw_post, cpu_post = _wait_gfw_done(bar)
            cfg = ECC_OVERRIDE_MODES[mode]
            rb0 = bar.rd(FEAT_OVR_ECC)
            rb1 = bar.rd(FEAT_OVR_ECC_1)
            rb2 = bar.rd(FEAT_OVR_ECC_2)
            r0 = bar.rd(FEAT_READOUT_0)
            r2 = bar.rd(FEAT_READOUT_2)
            lmr_post = bar.rd(LOCAL_MEMORY_RANGE)
            fbpa_post = bar.rd(FBPA_CSTATUS)
            fbhub_post = bar.rd(FBHUB_TOP_0)
            dec_post = decode_feat_ecc(r0, r2)
            survived = (
                rb0 == cfg["ecc0"] and rb1 == cfg["ecc1"] and rb2 == cfg["ecc2"]
                and int(dec_post["dram"]) == cfg["expect_dram"]
                and (dec_post["sram_bits"] > 0) == cfg["expect_sram_any"]
            )
            res.update({
                "ok": survived,
                "ecc0": rb0, "ecc1": rb1, "ecc2": rb2,
                "r0": r0, "r2": r2, "decoded": dec_post,
            })
            print(
                f"ecc-override: post-GFW ({'OK' if gfw_ok else 'TIMEOUT'} GFW={hx32(gfw_post)} "
                f"CPU={hx32(cpu_post)}) LMR={hx32(lmr_post)} FBPA_CS={hx32(fbpa_post)} "
                f"FBHUB={hx32(fbhub_post)}")
        dec = res["decoded"]
        print(
            f"ecc-override [{mode}]: {bdf} PMC={hx32(res['boot0'])} "
            f"ECC0={hx32(res['ecc0'])} ECC1={hx32(res['ecc1'])} ECC2={hx32(res['ecc2'])} "
            f"R0={hx32(res['r0'])} (dram_b16={int(dec['dram'])}, sram_bits={dec['sram_bits']}) "
            f"R2={hx32(res['r2'])} -> {'OK' if res['ok'] else 'READBACK MISMATCH'}")
        if not res["ok"]:
            return 1
        print(
            "ecc-override: next load driver (`modprobe -a nvidia nvidia_modeset nvidia_uvm "
            "nvidia_drm`). On consumer GeForce PCI IDs, nvidia-smi/CUDA suppress ECC reporting; "
            "verify with `diag-unlock.py` (FBPA_CSTATUS 0x9a020c, FBHUB 0x100b18, LMR 0x100ce0, "
            "LTC0 0x1404f0) and VRAM total.")
        return 0
    finally:
        bar.close()


def _ensure_pci_mem_decode(devpath):
    """SBR 后确保 PCI Command MEM_ENABLE(bit1) 为 1，避免无驱动设备 BAR0 全 F。"""
    cfg = os.path.join(devpath, "config")
    try:
        with open(cfg, "r+b") as f:
            f.seek(0x04)
            cmd = int.from_bytes(f.read(2), "little")
            if (cmd & 0x2) == 0:
                f.seek(0x04)
                f.write(int.to_bytes(cmd | 0x2, 2, "little"))
    except OSError:
        pass


def _run_xve_cold_reset(devs):
    if len(devs) != 1:
        print(
            f"REFUSED: --xve-cold-reset needs exactly one card but {len(devs)} matched - "
            "pass --bdf or --select", file=sys.stderr)
        return 2
    bdf, devpath = devs[0]
    if sys.platform.startswith("linux"):
        problems = _linux_unbound_preflight(devpath, "--xve-cold-reset")
        if problems:
            for p in problems:
                print(f"xve-cold-reset REFUSED: {p}", file=sys.stderr)
            print("xve-cold-reset: zero GPU writes performed", file=sys.stderr)
            return 2
    bridge_dir = _find_parent_bridge_dir(devpath)
    sub_reset = os.path.join(bridge_dir, "reset_subordinate") if bridge_dir else None
    if not sub_reset or not os.path.exists(sub_reset):
        print(
            f"xve-cold-reset REFUSED: parent PCIe bridge reset_subordinate not found "
            f"(bridge={bridge_dir!r}); zero GPU writes performed", file=sys.stderr)
        return 2
    try:
        bar = Bar0(devpath, force_diag=False)
    except (PermissionError, RuntimeError) as e:
        print(f"BAR0 unavailable: {e}", file=sys.stderr)
        return 1
    try:
        pre = check_xve_cold_reset_gate(bar)
    except (ValueError, RuntimeError) as e:
        bar.close()
        print(f"xve-cold-reset REFUSED: {e}", file=sys.stderr)
        return 2
    die_id = (pre["boot0"] >> 20) & 0xFFF
    if die_id not in (0x172, 0xB72):
        print(
            f"xve-cold-reset NOTE: field-proven on GA102 (die 0x172/0xb72 / 10de:2208) only; "
            f"detected die 0x{die_id:03x} ({pre['fam']})")
    bar.wr(XVE_RESET_CTRL, XVE_COLD_RESET_ARM)
    rb = bar.rd(XVE_RESET_CTRL)
    if rb != XVE_COLD_RESET_ARM:
        bar.close()
        print(
            f"xve-cold-reset REFUSED: NV_XVE_RESET_CTRL arm readback mismatch "
            f"(wrote {hx32(XVE_COLD_RESET_ARM)}, read {hx32(rb)}); SBR not triggered",
            file=sys.stderr)
        return 1
    print(f"xve-cold-reset: {bdf} armed XVE_RESET_CTRL={hx32(rb)}; triggering {sub_reset}")
    bar.close()
    t0 = time.monotonic()
    try:
        with open(sub_reset, "w") as f:
            f.write("1\n")
    except OSError as e:
        print(f"xve-cold-reset FAIL: reset_subordinate write failed: {e}", file=sys.stderr)
        return 1
    time.sleep(0.5)
    _ensure_pci_mem_decode(devpath)
    try:
        bar = Bar0(devpath, force_diag=False)
    except (PermissionError, RuntimeError) as e:
        print(f"xve-cold-reset FAIL: BAR0 reopen after SBR failed: {e}", file=sys.stderr)
        return 1
    try:
        boot0 = _wait_bar0_ready(bar, timeout_s=4.0)
        elapsed_ms = int((time.monotonic() - t0) * 1000)
        xplm_post = bar.rd(XVE_C_PLM)
        fplm_post = bar.rd(0x0082_3804)
        plm0_post = bar.rd(FEAT_PLM_0)
        ss0_post = bar.rd(0x0082_381C)
        x700_post = bar.rd(XVE_RESET_CTRL)
    finally:
        bar.close()
    ok = (
        boot0 == pre["boot0"]
        and xplm_post != 0xFFFF_FFFF
        and fplm_post != 0xFFFF_FFFF
        and ss0_post == 0
    )
    print(
        f"xve-cold-reset: done in {elapsed_ms} ms PMC={hx32(boot0)} "
        f"XVE_C_PLM={hx32(xplm_post)} FEAT_PLM={hx32(fplm_post)} "
        f"FEAT_PLM_0={hx32(plm0_post)} SS0={hx32(ss0_post)} XVE700={hx32(x700_post)} "
        f"-> {'COLD-STOCK-OK' if ok else 'INCOMPLETE'}")
    return 0 if ok else 1


# ------------------------------------------------------- Linux OVR --ovr-race transaction
# On Linux `--ovr-race` is the complete transaction (Windows ssdiag parity:
# a live card is disabled automatically, then the timed race runs with the
# default driver trigger, then the result is verified and restored):
#   0. read-only race-plan validation (before any service/module/PCI change)
#   1. live card (modules loaded / device bound):
#        - stop GPU services / GPU Docker containers, kill this GPU's holders
#          (honors --no-kill-holders; requires systemd, fail closed otherwise)
#        - snapshot the run-start nvidia module set and unload it
#        - PCIe secondary bus reset (full GSP reset; issue #555)
#        - fix PCI CMD MEM+BME (issue #472)
#      An already unloaded/unbound card is used directly (first-load flows).
#   2. --ovr-race's timed window (single implementation) with the default
#      `modprobe nvidia NVreg_DynamicPowerManagement=0x00` trigger
#   3. on RACE-OK: reload the module set, power/control=on, verify VERDICT /
#      CUDA SM / NVML cores against the live TPC scan (+ dmesg Xid)
#   4. restoration in try/finally and on SIGINT/SIGTERM/SIGHUP: when a stale
#      OVR is left (failed race) nvidia is NOT reloaded and GPU-touching
#      services are NOT restarted (SEC2 AHESASC would fail); otherwise the
#      module set and services are restored. /run/nvidia-ovr-lifecycle.state
#      records what was taken down for manual recovery.
# A stale GPC_OVR is refused by the plan (same message as Windows: "restart/
# clear OVR before a fresh race") for ANY of the 12 GPC_OVR slots (0x820a40 +
# 4*g, g=0..11). Clear the stale slot(s) with --target-offset 0x820a40+4*g
# --value 0 while the driver is stopped/unloaded. --dry-run validates the
# plan and prints the steps, no mutation.
# See docs/faq.md#ovr-linux for the operator-facing walkthrough and limits.

_OVR_UNLOAD_ORDER = ("nvidia_peermem", "nvidia_drm", "nvidia_uvm",
                     "nvidia_modeset", "nvidia")
_OVR_STANDARD_STACK = ("nvidia", "nvidia_modeset", "nvidia_uvm", "nvidia_drm")
_OVR_DPM_PARAM = "NVreg_DynamicPowerManagement=0x00"
_OVR_CORES_PER_SM = {"turing": 64, "ampere": 128, "ada": 128, "hopper": 128}


def _ovr_loaded_module_set():
    return {m for m in _ovr_proc_modules() if _is_nvidia_module(m)}


def _ovr_plan_preview(devs, cfg):
    """Read-only race-plan validation (no GPU writes, no service/module change).

    Returns (rc, info): rc 0 = plan valid; rc 3 = BAR0 not readable now
    (strict-DEVMEM before the driver is unbound; the caller validates again
    after the module unload); rc 1/2 = refused. info is (plans, regs, boot0,
    family, family_kind, plm) on success.
    """
    bdf, devpath = devs[0]
    try:
        bar = Bar0(devpath, force_diag=False)
    except Bar0StrictDevmem as e:
        print(f"ovr-plan: BAR0 unavailable: {e}", file=sys.stderr)
        return 3, None
    except (PermissionError, RuntimeError) as e:
        print(f"ovr-plan REFUSED: BAR0 unavailable: {e}", file=sys.stderr)
        return 1, None
    try:
        boot0 = bar.rd(0)
        if boot0 in (0, 0xFFFF_FFFF):
            print(f"ovr-plan REFUSED: BAR0 reads "
                  f"{'all zeros' if boot0 == 0 else 'all ones'} - no blind plan",
                  file=sys.stderr)
            return 1, None
        fam, _ = family_of(boot0)
        family_kind = ovr_family_kind(boot0)
        if family_kind is None:
            print(f"ovr-plan REFUSED: family={fam} is supported only on Ada AD10x "
                  "(RECONF path) or experimental GA10x 0xb7x (explicit --gpc N "
                  "--ovr-mask M)", file=sys.stderr)
            return 2, None
        plm = bar.rd(OVR_RECONFIG_PLM)
        if plm != 0xFFFF_FFFF:
            print(f"ovr-plan REFUSED: RECONFIG_PLM({OVR_RECONFIG_PLM:#010x})={hx32(plm)} "
                  "is not OPEN - replay the UEFI loader transaction first",
                  file=sys.stderr)
            return 2, None
        feat_plm = bar.rd(GAADA["plm"])
        ss0 = bar.rd(GAADA["ss0"])
        ss1 = bar.rd(GAADA["ss1"])
        if feat_plm != 0xFFFF_FFFF:
            print(f"ovr-plan REFUSED: FEAT_PLM({GAADA['plm']:#010x})={hx32(feat_plm)} "
                  "is not OPEN - replay the UEFI loader transaction first",
                  file=sys.stderr)
            return 2, None
        if ss0 != SS0_UNLOCK or ss1 != SS1_UNLOCK:
            print(f"ovr-plan REFUSED: SS0={hx32(ss0)} SS1={hx32(ss1)} are not unlocked "
                  f"(want {hx32(SS0_UNLOCK)}/{hx32(SS1_UNLOCK)}) - replay the UEFI loader "
                  "transaction first", file=sys.stderr)
            return 2, None
        regs = [read_gpc_ovr_regs(bar, g) for g in range(OVR_GPC_MAX)]
        stale = _ovr_stale_gpc_ovr(regs)
        if stale:
            for gpc, ovr, addr in stale:
                print(f"ovr-plan REFUSED: GPC{gpc} OVR({addr:#010x})={hx32(ovr)} is "
                      "already armed - clear all stale GPC_OVR words after stopping/"
                      "unloading nvidia before a fresh race", file=sys.stderr)
            return 1, None
        try:
            if family_kind == "ga10x":
                plans = select_ga10x_ovr_probe_plans(
                    regs, cfg["gpc"], cfg["all_rec"], cfg["mask"])
            else:
                plans = select_ovr_plans(regs, cfg["gpc"], cfg["all_rec"], cfg["mask"])
        except ValueError as e:
            print(f"ovr-plan REFUSED: {e}", file=sys.stderr)
            return 1, None
        for plan in plans:
            print(f"  plan: GPC{plan['gpc']} mask={plan['mask']:#x} OVR "
                  f"{plan['ovr_orig']:#x} -> drop {plan['drop_ovr']:#x} / target "
                  f"{plan['target_ovr']:#x} | STATUS {plan['status_orig']:#x} -> drop "
                  f"{plan['status_drop']:#x} / target {plan['status_target']:#x} | "
                  f"experimental_opt={plan['experimental_opt']}")
    finally:
        bar.close()
    return 0, (plans, regs, boot0, fam, family_kind, plm)


def _ovr_unload_modules(snapshot):
    """Unload the run-start nvidia module set, reverse dependency order.

    Uses modprobe -r first; retries through -C /dev/null when modprobe.d has
    `alias nvidia off` (a no-op for -r). Waits briefly between passes while
    recently-closed holders drain. Returns (ok, detail).
    """
    want = [m for m in _OVR_UNLOAD_ORDER if m in set(snapshot)]
    detail = ""
    for attempt in range(6):
        for mod in want:
            if mod not in _ovr_loaded_module_set():
                continue
            argv = ["modprobe", "-r", mod]
            if attempt:
                argv = ["modprobe", "-C", "/dev/null", "-r", mod]
            rc, out, timed_out = _run_deadline(argv, 120.0)
            detail = (out or detail).strip()
            if timed_out:
                return False, f"modprobe -r {mod} timed out"
            if rc != 0 and attempt:
                detail = f"{detail} | {out}".strip(" |")
        left = [m for m in want if m in _ovr_loaded_module_set()]
        if not left:
            return True, detail
        time.sleep(1.0)
    left = [m for m in want if m in _ovr_loaded_module_set()]
    return False, f"still loaded: {', '.join(left)} | {detail}"


def _ovr_modprobe_load(argv, timeout=180.0):
    mod = argv[0] if argv else ""
    out = ""
    for devnull in (False, True):
        prefix = ["-C", "/dev/null"] if devnull else []
        rc, cur_out, timed_out = _run_deadline(["modprobe", *prefix, *argv], timeout)
        out = (out + "\n" + cur_out).strip()
        label = "modprobe -C /dev/null" if devnull else "modprobe"
        if timed_out:
            return False, f"{label} {' '.join(argv)} timed out"
        if rc == 0:
            if not mod or mod in _ovr_loaded_module_set():
                return True, ""
            # rc 0 can be a no-op when modprobe.d aliases nvidia off/blacklists it.
            out = (out + f"\n{label} {mod} returned 0 but module is not loaded "
                         "(modprobe.d alias/blacklist no-op?)").strip()
    return False, out


def _ovr_load_modules(snapshot):
    """Load the run-start module set (standard stack when nvidia was not
    loaded at run start). nvidia gets NVreg_DynamicPowerManagement=0x00; the
    rest follows the #237 order. Returns (ok, loaded_set)."""
    want = set(snapshot) or set(_OVR_STANDARD_STACK)
    ok = True
    for mod in ("nvidia", "nvidia_modeset", "nvidia_uvm", "nvidia_peermem",
                "nvidia_drm"):
        if mod not in want and mod != "nvidia":
            continue
        argv = [mod]
        if mod == "nvidia":
            argv = ["nvidia", _OVR_DPM_PARAM]
        elif mod == "nvidia_drm":
            argv = ["nvidia_drm", "modeset=1", "fbdev=1"]
        good, out = _ovr_modprobe_load(argv)
        if not good and mod == "nvidia_drm":
            # nvidia_drm fbdev= is absent on older drivers
            good, out = _ovr_modprobe_load(["nvidia_drm", "modeset=1"])
        if not good:
            print(f"  load-nvidia: modprobe {' '.join(argv)} FAILED: {out}",
                  file=sys.stderr)
            ok = False
    loaded = _ovr_loaded_module_set()
    missing = want - loaded
    if missing:
        print(f"  load-nvidia: still unloaded: {', '.join(sorted(missing))}",
              file=sys.stderr)
        ok = False
    return ok, loaded


def _ovr_write_power_control(devpath, value="on"):
    path = os.path.join(devpath, "power", "control")
    try:
        with open(path, "w") as f:
            f.write(value)
        with open(path) as f:
            got = f.read().strip()
        if got != value:
            print(f"  power/control readback {got!r} != {value!r}", file=sys.stderr)
            return False
        return True
    except OSError as e:
        print(f"  power/control write failed: {e}", file=sys.stderr)
        return False


def _ovr_read_ovr_words_bar(bar):
    try:
        return [bar.rd(OVR_GPC_BASE + 4 * g) for g in range(OVR_GPC_MAX)]
    except Exception:  # noqa: BLE001 - unreadable/disappeared device
        return None


def _ovr_read_ovr_words(devpath, bar=None):
    """Read the 12 GPC_OVR words via BAR0; None when BAR0 is unavailable."""
    if bar is not None:
        return _ovr_read_ovr_words_bar(bar)
    try:
        bar = Bar0(devpath, force_diag=False)
    except (PermissionError, RuntimeError, OSError):
        return None
    try:
        return _ovr_read_ovr_words_bar(bar)
    finally:
        try:
            bar.close()
        except Exception:  # noqa: BLE001
            pass


def _ovr_sysfs_write_deadline(path, value, timeout=10.0):
    """Write a sysfs attribute with a hard deadline.

    A blocking sysfs write (driver unbind/reset in D-state) must not hang the
    flow forever. The write runs on a daemon thread and is abandoned at the
    deadline; the process can still exit because the thread is a daemon.
    """
    err = {}

    def _writer():
        try:
            with open(path, "w") as f:
                f.write(value)
        except Exception as e:  # noqa: BLE001
            err["exc"] = e

    th = threading.Thread(target=_writer, daemon=True)
    th.start()
    th.join(timeout)
    if th.is_alive():
        raise TimeoutError(f"sysfs write {path} did not finish in {timeout:g}s")
    if "exc" in err:
        raise err["exc"]


def _ovr_bridge_unrelated(devpath, bridge):
    """Names of PCI functions behind the same upstream bridge that are not
    the target device (the bridge reset would reset them too)."""
    try:
        with open(os.path.join(bridge, "secondary_bus_number")) as f:
            sec = int(f.read().strip(), 0)
        with open(os.path.join(bridge, "subordinate_bus_number")) as f:
            sub = int(f.read().strip(), 0)
    except (OSError, ValueError):
        return ["<cannot read bridge bus numbers>"]
    target = os.path.realpath(devpath)
    target_slot = os.path.basename(target).rsplit(".", 1)[0]
    unrelated = []
    try:
        names = os.listdir("/sys/bus/pci/devices")
    except OSError:
        return ["<cannot enumerate PCI devices>"]
    for name in names:
        try:
            bus = int(name.split(":")[0], 16)
        except ValueError:
            continue
        if not (sec <= bus <= sub):
            continue
        real = os.path.realpath(os.path.join("/sys/bus/pci/devices", name))
        if real == target:
            continue
        if os.path.basename(real).rsplit(".", 1)[0] == target_slot:
            continue  # another function of the same device
        unrelated.append(name)
    return sorted(unrelated)


def _ovr_bus_reset(devpath):
    """PCIe secondary bus reset with a topology gate and deadline-wrapped
    sysfs writes; restores the prior reset_method selection.

    Returns (ok, detail). On the endpoint the kernel performs the secondary
    bus reset through the upstream bridge, so sibling functions behind that
    bridge are reset too: refuse when the bridge has unrelated subordinates.
    """
    reset = os.path.join(devpath, "reset")
    rmeth = os.path.join(devpath, "reset_method")
    bridge = _find_parent_bridge_dir(devpath)
    if bridge is not None:
        unrelated = _ovr_bridge_unrelated(devpath, bridge)
        if unrelated:
            return False, ("upstream bridge has unrelated subordinate(s): "
                           + ", ".join(unrelated[:8]))
    prev = None
    supported = []
    if os.path.exists(rmeth):
        try:
            with open(rmeth) as f:
                prev = f.read().strip()
            supported = prev.split()
        except OSError as e:
            prev = None
            print(f"  bus-reset: reset_method unreadable ({e}); considering parent "
                  "reset_subordinate fallback", file=sys.stderr)
    if "bus" in supported and os.path.exists(reset):
        try:
            _ovr_sysfs_write_deadline(rmeth, "bus")
            try:
                _ovr_sysfs_write_deadline(reset, "1")
            finally:
                # restore the exact prior selection (a multi-token list such
                # as "flr bus" is valid and must not be widened to "default")
                if prev:
                    try:
                        _ovr_sysfs_write_deadline(rmeth, prev)
                    except OSError:
                        pass
        except (OSError, TimeoutError) as e:
            return False, str(e)
        return True, "secondary bus reset (reset_method=bus)"
    if bridge is not None:
        sub = os.path.join(bridge, "reset_subordinate")
        if os.path.exists(sub):
            try:
                _ovr_sysfs_write_deadline(sub, "1")
            except (OSError, TimeoutError) as e:
                return False, f"reset_subordinate: {e}"
            return True, "secondary bus reset via parent reset_subordinate"
    if prev is None:
        return False, ("bus reset not supported (no reset node/reset_method and no "
                       "reset_subordinate)")
    return False, f"bus reset not supported (reset_method={prev!r}, no reset_subordinate)"


def _ovr_post_reset_check(devpath, timeout=6.0):
    """Wait for BAR0/PMC_BOOT_0 and the loader-opened PLM/SS state after a reset."""
    deadline = time.monotonic() + timeout
    boot0 = None
    while True:
        try:
            bar = Bar0(devpath, force_diag=False)
        except (Bar0StrictDevmem, PermissionError, RuntimeError, OSError):
            bar = None
        if bar is not None:
            try:
                boot0 = _wait_bar0_ready(
                    bar, timeout_s=min(3.0, max(0.0, deadline - time.monotonic())))
                plm = bar.rd(OVR_RECONFIG_PLM)
                feat_plm = bar.rd(GAADA["plm"])
                ss0 = bar.rd(GAADA["ss0"])
                ss1 = bar.rd(GAADA["ss1"])
            except Exception:  # noqa: BLE001
                plm = feat_plm = None
                ss0 = ss1 = None
            finally:
                try:
                    bar.close()
                except Exception:  # noqa: BLE001
                    pass
            if (boot0 not in (None, 0, 0xFFFF_FFFF)
                    and plm == 0xFFFF_FFFF and feat_plm == 0xFFFF_FFFF
                    and ss0 == SS0_UNLOCK and ss1 == SS1_UNLOCK):
                return True, boot0, feat_plm
        if time.monotonic() >= deadline:
            return False, boot0, None
        time.sleep(0.2)


def _ovr_fix_pci_cmd(devpath):
    """Set PCI CMD MEM decode + Bus Master and verify the readback (issue #472)."""
    cfg = os.path.join(devpath, "config")
    with open(cfg, "r+b") as f:
        f.seek(4)
        raw = f.read(2)
        if len(raw) != 2:
            raise OSError("short PCI config read at command register")
        cmd = int.from_bytes(raw, "little")
        if cmd == 0xFFFF:
            raise OSError("PCI config command read returned all-ones (device not accessible)")
        if (cmd & 0x0006) != 0x0006:
            f.seek(4)
            f.write((cmd | 0x0006).to_bytes(2, "little"))
            f.seek(4)
            back = f.read(2)
            if len(back) != 2:
                raise OSError("short PCI config readback at command register")
            cmd = int.from_bytes(back, "little")
            if cmd == 0xFFFF:
                raise OSError("PCI config command readback returned all-ones")
            if (cmd & 0x0006) != 0x0006:
                raise OSError(f"PCI CMD readback {cmd:#06x}: MEM+BME not set")
    return cmd


def _ovr_quiesce(devpath, services):
    """Stop services/containers and kill the target GPU's holders; re-check
    like _force_diag_prepare_unbind (3 passes). Raises on an unclean state."""
    unmanaged = _ovr_unmanaged_gpu_containers()
    if unmanaged:
        raise RuntimeError(
            "GPU workloads in unmanaged container runtime(s): " + ", ".join(unmanaged[:8])
            + " - stop them manually before --ovr-race (only Docker containers are "
              "stopped and restarted automatically)")
    for attempt in range(3):
        services.quiesce()
        _ovr_kill_target_holders(devpath)
        if not services.verify_clean():
            print(f"  quiesce: cleanup pass {attempt + 1} incomplete - retrying")
            time.sleep(1.0)
            continue
        holders, minor = _force_diag_holders(devpath)
        if holders:
            print(f"  quiesce: {len(holders)} holder(s) reappeared on /dev/nvidia{minor}"
                  if minor is not None else "  quiesce: holders reappeared")
            time.sleep(1.0)
            continue
        return
    raise RuntimeError("could not reach a clean GPU-unload state after 3 cleanup passes")


def _ovr_quiesce_multi(devpaths, services):
    """_ovr_quiesce for --all-cards: stop services/containers once, then kill
    the holders of every target card and re-check the whole set (3 passes)."""
    unmanaged = _ovr_unmanaged_gpu_containers()
    if unmanaged:
        raise RuntimeError(
            "GPU workloads in unmanaged container runtime(s): " + ", ".join(unmanaged[:8])
            + " - stop them manually before --ovr-race (only Docker containers are "
              "stopped and restarted automatically)")
    for attempt in range(3):
        services.quiesce()
        for devpath in devpaths:
            _ovr_kill_target_holders(devpath)
        clean = services.verify_clean()
        left = [os.path.basename(dp) for dp in devpaths
                if _force_diag_holders(dp)[0]]
        if clean and not left:
            return
        if left:
            print(f"  quiesce: holder(s) reappeared on {', '.join(left)}")
        print(f"  quiesce: cleanup pass {attempt + 1} incomplete - retrying")
        time.sleep(1.0)
    raise RuntimeError("could not reach a clean GPU-unload state after 3 cleanup passes")


def _ovr_kill_target_holders(devpath):
    """SIGTERM -> wait -> SIGKILL -> wait for holders of THIS GPU's node.

    Reuses _force_diag_holders (resolved /dev/nvidiaN; every /dev/nvidia* node
    only when the minor cannot be resolved). Honors --no-kill-holders, protects
    PID 1 and our ancestor chain, and refuses when holders survive (D-state).
    """
    holders, minor = _force_diag_holders(devpath)
    if not holders:
        return
    node_desc = (f"/dev/nvidia{minor}" if minor is not None else "/dev/nvidia*")
    print(f"  quiesce: {len(holders)} process(es) hold {node_desc} open:")
    for pid, nodes in holders[:16]:
        print(f"    pid {pid} [{', '.join(nodes)}]: {_pid_cmdline(pid)}")
    if not _FORCE_DIAG_KILL_HOLDERS:
        raise RuntimeError(
            "--no-kill-holders: refusing to continue while GPU holder process(es) "
            "remain; close them or rerun without --no-kill-holders")
    protected = set(_proc_ancestors()) | {os.getpid()}
    skipped = [pid for pid, _ in holders if pid <= 1 or pid in protected]
    if skipped:
        print("  quiesce: WARNING: protected pid(s) not signalled: "
              + ", ".join(map(str, skipped)))

    def _live():
        return [(pid, nodes) for pid, nodes in _force_diag_holders(devpath)[0]
                if pid > 1 and pid not in protected]

    def _remaining():
        return _force_diag_holders(devpath)[0]

    targets = _live()
    for pid, _ in targets:
        try:
            os.kill(pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        except OSError as e:
            print(f"  quiesce: WARNING: SIGTERM pid {pid} failed: {e}")
    deadline = time.monotonic() + 3.0
    while _live() and time.monotonic() < deadline:
        time.sleep(0.2)
    targets = _live()
    if targets:
        print(f"  quiesce: {len(targets)} holder(s) still alive after SIGTERM - SIGKILL")
        for pid, _ in targets:
            try:
                os.kill(pid, _FORCE_DIAG_KILL_SIGNAL)
            except ProcessLookupError:
                pass
            except OSError as e:
                print(f"  quiesce: WARNING: SIGKILL pid {pid} failed: {e}")
        deadline = time.monotonic() + _FORCE_DIAG_KILL_WAIT
        while _live() and time.monotonic() < deadline:
            time.sleep(0.2)
    # Protected ancestors/PID 1 were deliberately not signalled, but they are
    # still holders: refuse instead of filtering them out of the survivor check.
    survivors = _remaining()
    if survivors:
        for pid, nodes in survivors[:16]:
            print(f"    survivor pid {pid} [{', '.join(nodes)}]: {_pid_cmdline(pid)}")
        raise RuntimeError(
            "GPU holder process(es) survived SIGKILL (D-state or protected) - "
            "refusing to continue; release them manually or reboot")


def _ovr_unmanaged_gpu_containers():
    """Running podman/nerdctl/crictl containers with nvidia requests.

    Docker is handled by _docker_gpu_containers (DeviceRequests+Devices);
    other runtimes are neither stopped nor restored here, so refuse instead
    of killing their GPU holders without a restore path.
    """
    found = []
    if shutil.which("docker") is not None:
        rc, _out, timed_out = _run_deadline(["docker", "info"], 10.0)
        if timed_out or rc != 0:
            raise RuntimeError(
                "docker daemon unreachable (docker info failed/timed out) - cannot "
                "enumerate GPU Docker containers; start docker or stop its containers "
                "manually before --ovr-race")
        rc_ps, out_ps, t_ps = _run_deadline(["docker", "ps", "-q"], 10.0)
        if t_ps or rc_ps != 0:
            raise RuntimeError(
                "docker ps failed/timed out - cannot enumerate GPU Docker containers; "
                "stop them manually before --ovr-race")
        for cid in out_ps.split():
            rc2, _info2, t2 = _run_deadline(
                ["docker", "inspect", "-f",
                 "{{json .HostConfig.DeviceRequests}} {{json .HostConfig.Devices}} "
                 "{{json .Config.Env}}", cid], 10.0)
            if t2 or rc2 != 0:
                raise RuntimeError(
                    f"docker inspect {cid[:12]} failed/timed out - cannot verify "
                    "whether this container uses the GPU")
    for exe in ("podman", "nerdctl"):
        if shutil.which(exe) is None:
            continue
        rc, out, timed_out = _run_deadline([exe, "ps", "-q"], 10.0)
        if timed_out or rc != 0:
            raise RuntimeError(
                f"{exe} ps failed/timed out - cannot enumerate GPU containers in an "
                f"unmanaged runtime; stop/disable {exe} workloads manually before "
                "--ovr-race")
        for cid in out.split():
            rc2, info, t2 = _run_deadline(
                [exe, "inspect", "-f",
                 "{{json .HostConfig.Devices}} {{json .HostConfig.DeviceRequests}} "
                 "{{json .Config.Env}}", cid], 10.0)
            if t2 or rc2 != 0:
                raise RuntimeError(
                    f"{exe} inspect {cid[:12]} failed/timed out - cannot verify "
                    "whether this container uses the GPU")
            if "nvidia" in info.lower():
                found.append(f"{exe}:{cid[:12]}")
    if shutil.which("crictl") is not None:
        rc, out, timed_out = _run_deadline(["crictl", "ps", "-q"], 10.0)
        if timed_out or rc != 0:
            raise RuntimeError(
                "crictl ps failed/timed out - cannot enumerate GPU containers in "
                "an unmanaged runtime; stop/disable crictl workloads manually "
                "before --ovr-race")
        for cid in out.split():
            rc2, info, t2 = _run_deadline(["crictl", "inspect", cid], 10.0)
            if t2 or rc2 != 0:
                raise RuntimeError(
                    f"crictl inspect {cid[:12]} failed/timed out - cannot verify "
                    "whether this container uses the GPU")
            if "nvidia" in info.lower():
                found.append(f"crictl:{cid[:12]}")
    return found


_AUTO_PROBE_CODE = r"""
import ctypes, json, sys

def _norm_bdf(s):
    s = s.strip().lower()
    parts = s.split(":")
    if len(parts) != 3:
        return s
    try:
        return "%x:%s:%s" % (int(parts[0], 16), parts[1], parts[2])
    except ValueError:
        return s

bdf_raw = (sys.argv[1] if len(sys.argv) > 1 else "").strip().lower()
bdf = _norm_bdf(bdf_raw)
out = {"sm": None, "cores": None}
try:
    cuda = ctypes.CDLL("libcuda.so.1")
    if cuda.cuInit(0) == 0:
        n = ctypes.c_int()
        if cuda.cuDeviceGetCount(ctypes.byref(n)) == 0:
            for i in range(n.value):
                d = ctypes.c_int()
                if cuda.cuDeviceGet(ctypes.byref(d), i) != 0:
                    continue
                buf = ctypes.create_string_buffer(64)
                if cuda.cuDeviceGetPCIBusId(buf, 64, d.value) != 0:
                    continue
                if _norm_bdf(buf.value.decode("utf-8", "replace")) != bdf:
                    continue
                v = ctypes.c_int()
                if cuda.cuDeviceGetAttribute(ctypes.byref(v), 16, d.value) == 0:
                    out["sm"] = v.value
                break
except Exception:
    pass
try:
    ml = ctypes.CDLL("libnvidia-ml.so.1")
    if ml.nvmlInit_v2() == 0:
        h = ctypes.c_void_p()
        if ml.nvmlDeviceGetHandleByPciBusId_v2(bdf_raw.encode(), ctypes.byref(h)) == 0:
            nm = ctypes.create_string_buffer(96)
            if ml.nvmlDeviceGetName(h, nm, 96) == 0:
                out["name"] = nm.value.decode("utf-8", "replace")
            c = ctypes.c_uint()
            if ml.nvmlDeviceGetNumGpuCores(h, ctypes.byref(c)) == 0:
                out["cores"] = c.value
        ml.nvmlShutdown()
except Exception:
    pass
print(json.dumps(out))
"""


def _ovr_probe_cuda_nvml(bdf):
    """CUDA SM + NVML cores for one BDF, in a CHILD process.

    libcuda/NVML open /dev/nvidia* and pin the module: the parent must never
    hold them (module unload would fail). BDF is matched by PCI bus id, never
    by device index. Returns (sm, cores) with strict parsing; None on failure.
    """
    rc, out, timed_out = _run_deadline(
        [sys.executable, "-c", _AUTO_PROBE_CODE, bdf], 60.0, merge_stderr=False)
    if timed_out or rc != 0:
        return None, None
    data = None
    for line in reversed(out.splitlines()):
        line = line.strip()
        if line.startswith("{"):
            try:
                data = json.loads(line)
            except ValueError:
                data = None
            if data is not None:
                break
    if not isinstance(data, dict):
        return None, None
    sm = data.get("sm")
    cores = data.get("cores")
    name = data.get("name")
    if not isinstance(sm, int) or isinstance(sm, bool) or not (1 <= sm <= 2048):
        sm = None
    if not isinstance(cores, int) or isinstance(cores, bool) or not (1 <= cores <= 1_000_000):
        cores = None
    if isinstance(name, str) and ("ERR!" in name or "Unknown Error" in name):
        print(f"  CUDA/NVML probe: NVML device name {name!r} looks unhealthy "
              "(ERR!/Unknown Error) - treating the probe as failed", file=sys.stderr)
        return None, None
    return sm, cores


def _ovr_cores_per_sm(fam):
    return _OVR_CORES_PER_SM.get(fam, 128)


def _ovr_dmesg_xid_lines(bdf=None):
    """Best-effort Xid lines from dmesg; None when dmesg is unavailable.

    When bdf is given, Xid lines for other PCI devices are ignored; lines
    without a PCI device tag are kept (conservative).
    """
    rc, out, timed_out = _run_deadline(["dmesg"], 5.0)
    if timed_out or rc != 0:
        return None
    target = (bdf or "").strip().lower().split(".")[0]
    lines = []
    for ln in out.splitlines():
        if "Xid" not in ln:
            continue
        low = ln.lower()
        if target and target not in low and ("pci:" in low or "0000:" in low):
            continue
        lines.append(ln)
    return lines


def _ovr_dpm_value():
    """DynamicPowerManagement from /proc/driver/nvidia/params, or None."""
    try:
        with open("/proc/driver/nvidia/params") as f:
            for line in f:
                if line.strip().startswith("DynamicPowerManagement:"):
                    raw = line.split(":", 1)[1].strip()
                    try:
                        return int(raw, 0)
                    except ValueError:
                        return None
    except OSError:
        return None
    return None


def _ovr_verify_sm(devpath, bdf, bar=None, expected_sm=None):
    """Verify the loaded stack, SS/PLM verdict, CUDA SM and NVML cores against
    the live TPC scan; report Xid count. Returns True only when every check
    needed for the unlock claim passes."""
    ok = True
    own_bar = False
    if bar is None:
        try:
            bar = Bar0(devpath, force_diag=False)
            own_bar = True
        except (PermissionError, RuntimeError, OSError) as e:
            print(f"  verify-sm FAILED: BAR0 unavailable ({e}) - cannot verify "
                  "against the TPC scan", file=sys.stderr)
            return False
    try:
        boot0 = bar.rd(0)
        fam, regs = family_of(boot0)
        scan = read_tpc_scan(bar)
        scan_sm = int(scan["matrix"]["active_sms"])
        if is_tu11x_boot0(boot0):
            unlocked = bool(tu11x_fuse_state(bar)["unlocked"])
            plm = bar.rd(regs["plm"]) if regs else 0
        else:
            plm = bar.rd(regs["plm"]) if regs else bar.rd(OVR_RECONFIG_PLM)
            unlocked = bool(regs) and plm == 0xFFFF_FFFF and (
                bar.rd(regs["ss0"]) == SS0_UNLOCK
                and bar.rd(regs["ss1"]) == SS1_UNLOCK)
        reconfig_plm = bar.rd(OVR_RECONFIG_PLM)
    finally:
        if own_bar:
            try:
                bar.close()
            except Exception:  # noqa: BLE001
                pass
    print(f"  VERDICT: {'UNLOCKED (override values live)' if unlocked else 'not unlocked'}"
          f"  [FEAT/PLM={hx32(plm)} RECONFIG_PLM={hx32(reconfig_plm)}]")
    if not unlocked:
        ok = False
    target_sm = scan_sm if expected_sm is None else expected_sm
    if expected_sm is not None and scan_sm != expected_sm:
        print(f"  TPC scan mismatch: live scan reports {scan_sm} SM, race plan expects "
              f"{expected_sm} SM", file=sys.stderr)
        ok = False
    sm, cores = _ovr_probe_cuda_nvml(bdf)
    cps = _ovr_cores_per_sm(fam)
    expected_cores = target_sm * cps
    print(f"  CUDA MULTIPROCESSOR_COUNT = {sm}   NVML cores = {cores}   "
          f"TPC scan expects {scan_sm} SM / {expected_cores} cores ({cps}/SM)")
    if sm is None or sm != target_sm:
        ok = False
    if cores is None or cores != expected_cores:
        ok = False
    dpm = _ovr_dpm_value()
    if dpm != 0:
        print(f"  DPM: FAIL - DynamicPowerManagement={dpm!r} with OVR armed; RTD3 can "
              "trigger a GSP panic (Xid 120/154); pass "
              "NVreg_DynamicPowerManagement=0x00 in --trigger-cmd", file=sys.stderr)
        ok = False
    else:
        print("  DPM: DynamicPowerManagement=0 (driver RTD3 off)")
    xids = _ovr_dmesg_xid_lines(bdf)
    if xids is None:
        print("  Xid: dmesg unavailable (dmesg_restrict?) - check journalctl -k manually")
    elif xids:
        print(f"  Xid: {len(xids)} line(s) in dmesg (latest: {xids[-1][:160]})")
        ok = False
    else:
        print("  Xid: 0 in dmesg")
    return ok


_OVR_LOCK_FILE = "/run/nvidia-ovr.lock"


def _ovr_acquire_lock():
    """Non-blocking exclusive flock so two --ovr-race runs cannot interleave
    service/module teardown. Returns the fd (release by closing) or None."""
    try:
        import fcntl
    except ImportError:
        return None
    try:
        fd = os.open(_OVR_LOCK_FILE, os.O_RDWR | os.O_CREAT, 0o600)
    except OSError as e:
        print(f"  WARNING: cannot open {_OVR_LOCK_FILE}: {e}", file=sys.stderr)
        return None
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        os.close(fd)
        return None
    try:
        os.ftruncate(fd, 0)
        os.write(fd, f"{os.getpid()}\n".encode())
    except OSError:
        pass
    return fd


_OVR_STATE_FILE = "/run/nvidia-ovr-lifecycle.state"


def _ovr_state_write(state):
    try:
        with open(_OVR_STATE_FILE, "w") as f:
            json.dump(state, f)
        try:
            os.chmod(_OVR_STATE_FILE, 0o600)
        except OSError:
            pass
    except OSError:
        pass


def _ovr_state_clear():
    try:
        os.unlink(_OVR_STATE_FILE)
    except OSError:
        pass


def _ovr_state_read():
    try:
        with open(_OVR_STATE_FILE) as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


def _run_ovr_race_linux(devs, cfg, args):
    """Linux --ovr-race = the complete OVR transaction (Windows parity).

    A live card is taken down automatically (quiesce -> unload nvidia ->
    secondary bus reset -> fix PCI CMD), the single timed race runs with the
    default driver trigger, and on success the module set is reloaded and the
    result is verified (VERDICT / CUDA SM / NVML cores vs the live TPC scan).
    Restoration runs in finally and on SIGINT/SIGTERM/SIGHUP; a stale OVR
    suppresses both the module reload and the restart of GPU-touching
    services. --dry-run only validates the plan and prints the steps.

    With --all-cards every matching card is processed in one invocation:
    every card passes read-only plan validation before any mutation, the
    shared driver-load window carries a per-card OVR sandwich (see
    _run_ovr_race_multi), and each card is verified separately.
    """
    all_cards = bool(getattr(args, "all_cards", False))
    if len(devs) != 1 and not all_cards:
        print("REFUSED: --ovr-race needs exactly one card but %d matched - "
              "pass --bdf or --select (or --all-cards)" % len(devs), file=sys.stderr)
        return 2
    dry = bool(getattr(args, "dry_run", False))
    if getattr(args, "force_diag", False):
        print("  note: --force-diag is not needed for --ovr-race; the flow stops GPU "
              "services/unloads nvidia itself and validates the plan again after the "
              "unload when BAR0 was unreadable (strict DEVMEM)")
    batch = all_cards and len(devs) > 1
    print(f"ovr-race: {', '.join(b for b, _ in devs)} auto flow (Linux)"
          f"{' --all-cards' if batch else ''}{' (dry-run)' if dry else ''}")
    prev_state = _ovr_state_read()
    if prev_state:
        print(f"  WARNING: a previous run left state in {_OVR_STATE_FILE}: "
              f"{json.dumps(prev_state)[:200]} - services/containers may still be "
              "stopped; restore them manually before proceeding", file=sys.stderr)

    # 0. read-only plan validation for every card before any service/module/PCI change
    deferred = False
    for dev in devs:
        prc, info = _ovr_plan_preview([dev], cfg)
        if prc == 3:
            if dry:
                print("ovr-race REFUSED: BAR0 is not readable while the driver is bound "
                      "(strict-DEVMEM). Add iomem=relaxed to the kernel cmdline "
                      "(tools/enable-iomem-relaxed.sh) to validate before the unload",
                      file=sys.stderr)
                return 2
            deferred = True
            print(f"  note: {dev[0]}: BAR0 not readable with the driver bound "
                  "(strict DEVMEM?) - the plan will be validated again after the "
                  "modules are unloaded")
        elif prc != 0:
            return prc
        elif batch and info and info[0] and any(
                p.get("experimental_opt") for p in info[0]):
            print(f"ovr-race REFUSED: {dev[0]}: GA10x experimental OPT probe is a "
                  "measurement and is not supported with --all-cards", file=sys.stderr)
            return 2

    snapshot = sorted(_ovr_loaded_module_set())
    bounds = [(b, dp, _bound_driver_name(dp)) for b, dp in devs]
    non_nvidia = [(b, bd) for b, _dp, bd in bounds if bd and bd != "nvidia"]
    if non_nvidia:
        for b, bd in non_nvidia:
            print(f"ovr-race REFUSED: {b}: target is bound to non-nvidia driver "
                  f"'{bd}' - unbind it / blacklist that driver before --ovr-race",
                  file=sys.stderr)
        return 2
    stuck_bound = [b for b, _dp, bd in bounds
                   if bd == "nvidia" and "nvidia" not in snapshot]
    if stuck_bound:
        print("ovr-race REFUSED: " + ", ".join(stuck_bound) + ": target is bound to "
              "nvidia but the nvidia module is not in /proc/modules (built-in or "
              "unreadable module table) - cannot unload safely", file=sys.stderr)
        return 2
    live = bool(snapshot) or any(bound for _, _, bound in bounds)
    if dry:
        for b, dp, bound in bounds:
            print(f"  {b}: driver state: modules={', '.join(snapshot) or '(none)'} "
                  f"bound={bound or '(none)'}")
        print("  dry-run: would "
              + ("quiesce GPU services/containers/holders, " if live else "")
              + ("unload nvidia, " if live else "")
              + "secondary bus reset, fix PCI CMD, run the OVR race, reload the module "
              "set, verify SM/NVML")
        return 0

    lock_fd = _ovr_acquire_lock()
    if lock_fd is None:
        print("ovr-race REFUSED: another --ovr-race holds /run/nvidia-ovr.lock "
              "(single-instance lock)", file=sys.stderr)
        return 2
    services = _ForceDiagServices()
    race_ok = False
    failed = False
    sig_old = {}
    state = {"ovr_after_race": None, "race_started": False}
    verify_bars = []
    final_plans = {}
    expected_sms = {}

    def _on_signal(signum, frame):
        raise SystemExit(128 + signum)

    for sig in (signal.SIGINT, signal.SIGTERM, getattr(signal, "SIGHUP", None)):
        if sig is None:
            continue
        try:
            sig_old[sig] = signal.getsignal(sig)
            signal.signal(sig, _on_signal)
        except (OSError, ValueError):
            pass

    def _current_ovr(dp, vb=None):
        try:
            words = _ovr_read_ovr_words(dp, vb)
        except Exception:  # noqa: BLE001
            return None
        if words is None:
            return None
        if any(w == 0xFFFF_FFFF for w in words):
            return None
        return any(w != 0 for w in words)

    try:
        # 1. take live cards down (Linux analog of pnputil /disable-device)
        if live:
            print(f"  driver live (modules: {', '.join(snapshot) or '-'}; "
                  f"bound: {', '.join(bd for _, _, bd in bounds if bd) or '-'}) - "
                  "quiescing GPU clients and unloading nvidia")
            if not _systemd_usable():
                raise RuntimeError(
                    "systemctl/systemd unavailable or not PID 1: cannot safely stop "
                    "and restore GPU services on a non-systemd host - stop GPU "
                    "clients manually (unload nvidia, unbind the card) and rerun "
                    "--ovr-race")
            if batch:
                _ovr_quiesce_multi([dp for _, dp in devs], services)
            else:
                _ovr_quiesce(devs[0][1], services)
            _ovr_state_write({
                "bdf": [b for b, _ in devs],
                "units": list(services.stopped),
                "containers": [c[0] for c in services.stopped_containers],
                "modules": snapshot,
            })
            ok, detail = _ovr_unload_modules(snapshot)
            print(f"  unload-nvidia: {'ok' if ok else 'FAILED'}"
                  f"{(' - ' + detail) if detail else ''}")
            if not ok:
                raise RuntimeError("nvidia modules still loaded: " + detail)
        else:
            print("  driver not loaded / cards unbound - proceeding with the cards "
                  "as-is (the secondary bus reset still runs; it is not skipped just "
                  "because the modules were already unloaded)")

        # The secondary bus reset is not conditional on "live": a user may have
        # unloaded nvidia manually before invoking --ovr-race, and the driver
        # reload still needs the full GSP reset. When the module was live the
        # reset is mandatory; on an already unloaded card an unsupported reset
        # method is a loud warning (first-load flows), any real failure aborts.
        for b, dp in devs:
            ok, detail = _ovr_bus_reset(dp)
            if ok:
                print(f"  bus-reset: {b}: ok - {detail}")
            elif live or not detail.startswith("bus reset not supported"):
                print(f"  bus-reset: {b}: FAILED - {detail}")
                raise RuntimeError(f"{b}: bus reset failed: {detail}")
            else:
                print(f"  bus-reset: {b}: WARNING: {detail} - continuing with the "
                      "already unloaded/unbound card", file=sys.stderr)
            # Fix PCI CMD MEM+BME BEFORE any post-reset BAR0 read: unload/reset
            # can clear command bits (#472), which would otherwise make the
            # post-reset parity check read all-ones and abort a recoverable run.
            cmd = _ovr_fix_pci_cmd(dp)
            print(f"  fix-pci-cmd: {b}: PCI CMD = {cmd:#06x} (MEM+BME set)")
            if ok:
                ok, boot0, feat_plm = _ovr_post_reset_check(dp)
                if not ok:
                    raise RuntimeError(
                        f"{b}: post-reset health check failed (PMC_BOOT_0={boot0!r}, "
                        f"FEAT_PLM={feat_plm!r}) - replay the UEFI loader transaction")
                print(f"  bus-reset: {b}: post-reset PMC_BOOT_0={hx32(boot0)} "
                      f"FEAT_PLM={hx32(feat_plm)}")

        # validate again before any OVR write: the initial read may have been
        # deferred (strict DEVMEM) and the card state just changed
        for dev in devs:
            prc, info = _ovr_plan_preview([dev], cfg)
            if prc != 0:
                raise RuntimeError(f"{dev[0]}: race plan refused after unload/reset - "
                                   "no OVR write performed")
            plans = (info[0] if info else [])
            if batch and any(p.get("experimental_opt") for p in plans):
                raise RuntimeError(
                    f"{dev[0]}: GA10x experimental OPT probe is a measurement and "
                    "is not supported with --all-cards")
            final_plans[dev[0]] = plans

        # Keep one BAR0 mapping per target open across the driver bind. On
        # CONFIG_IO_STRICT_DEVMEM=y kernels a fresh open() after the trigger
        # binds nvidia fails with EINVAL; a mapping opened while unbound stays
        # valid, so use it for post-race OVR readback and verify-sm.
        for b, dp in devs:
            try:
                vb = Bar0(dp, force_diag=False)
            except (PermissionError, RuntimeError, OSError) as e:
                raise RuntimeError(
                    f"{b}: cannot open verification BAR0 before trigger ({e}) - "
                    "aborting before any OVR write") from e
            verify_bars.append(vb)
            plans = final_plans.get(b) or []
            if plans:
                try:
                    base_sm = int(read_tpc_scan(vb)["matrix"]["active_sms"])
                    added = 2 * sum(int(p.get("mask", 0)).bit_count() for p in plans)
                    expected_sms[b] = base_sm + added
                except Exception as e:  # noqa: BLE001
                    raise RuntimeError(
                        f"{b}: cannot read baseline TPC scan while unbound ({e}) - "
                        "aborting before any OVR write") from e

        # 3. the single OVR race implementation (batch helper for --all-cards)
        state["race_started"] = True
        race_rc = (_run_ovr_race_multi(devs, cfg) if batch
                   else _run_ovr_race(devs, cfg))
        print(f"  ovr-race exit code = {race_rc}")
        race_ok = race_rc == 0
        ovr_after = [_current_ovr(dp, vb)
                     for (_, dp), vb in zip(devs, verify_bars)]
        state["ovr_after_race"] = ovr_after
        if race_ok and any(v is not True for v in ovr_after):
            # GA10x PROBE-OK also returns 0 but restores OVR with no STATUS
            # effect - a measurement, never an unlock claim.
            print("  ovr-race: OVR not left armed -> probe-only/partial result, "
                  "not an unlock")
            race_ok = False
        if race_ok:
            unbound = [b for b, dp in devs if _bound_driver_name(dp) != "nvidia"]
            if unbound:
                print("  ovr-race: OVR armed but target(s) "
                      + ", ".join(unbound) + " are not bound to nvidia - refusing "
                      "to load modules into an inconsistent state",
                      file=sys.stderr)
                race_ok = False
        if not race_ok:
            failed = True

        # 4. reload + verify on success; failures restore in finally when safe
        if race_ok:
            ok, loaded = _ovr_load_modules(snapshot)
            print(f"  load-nvidia: {'ok' if ok else 'FAILED'} - loaded: "
                  f"{', '.join(sorted(loaded)) or '(none)'}")
            for b, dp in devs:
                if not _ovr_write_power_control(dp, "on"):
                    failed = True
            if not ok:
                failed = True
            for (b, dp), vb in zip(devs, verify_bars):
                if _ovr_verify_sm(dp, b, bar=vb,
                                  expected_sm=expected_sms.get(b)):
                    print(f"  verify-sm: {b}: OK")
                else:
                    print(f"  verify-sm: {b}: FAILED")
                    failed = True
    except SystemExit:
        failed = True
        raise
    except Exception as e:  # noqa: BLE001 - report and still restore
        failed = True
        print(f"ovr-race ERROR: {e}", file=sys.stderr)
    finally:
        _ovr_trigger_terminate_active()
        for sig, old in sig_old.items():
            try:
                signal.signal(sig, old)
            except (OSError, ValueError):
                pass
        cur_list = []
        for (_, dp), vb in zip(devs, verify_bars):
            cur_list.append(_current_ovr(dp, vb))
        if state.get("ovr_after_race") is not None:
            cur_list = [c if c is not None else state["ovr_after_race"][i]
                        for i, c in enumerate(cur_list)]
        if race_ok:
            safe = True   # OVR=1 is intentional; the race loaded the driver
        elif any(c is True for c in cur_list):
            safe = False
        elif cur_list and all(c is False for c in cur_list):
            safe = True
        else:
            # OVR unreadable: safe only if this run never armed it
            safe = not state.get("race_started", False)
        if not safe:
            print("ovr-race: WARNING: OVR is (or may be) still set - NOT reloading "
                  "nvidia and NOT restarting GPU-touching services (driver init would "
                  "fail in SEC2 AHESASC); clear OVR and rerun", file=sys.stderr)
            still_loaded = sorted(_ovr_loaded_module_set())
            if still_loaded:
                print("ovr-race: WARNING: nvidia module(s) still loaded with stale OVR: "
                      + ", ".join(still_loaded) + " - clear OVR, then unload/reload or "
                      "reboot before relying on the GPU", file=sys.stderr)
            failed = True
        else:
            if snapshot:
                loaded_now = _ovr_loaded_module_set()
                missing = [m for m in snapshot if m not in loaded_now]
                if missing:
                    ok, loaded = _ovr_load_modules(snapshot)
                    if not ok:
                        failed = True
                    else:
                        for _b, dp in devs:
                            if not _ovr_write_power_control(dp, "on"):
                                failed = True
            if live and not services.restore():
                failed = True
        if not safe:
            print(f"  lifecycle state kept at {_OVR_STATE_FILE} for manual recovery")
        elif failed:
            print(f"  lifecycle state kept at {_OVR_STATE_FILE} (restore incomplete?)")
        else:
            _ovr_state_clear()
        for vb in verify_bars:
            try:
                vb.close()
            except Exception:  # noqa: BLE001
                pass
        if lock_fd is not None:
            try:
                os.close(lock_fd)
            except OSError:
                pass
    return 1 if failed else 0


def main():
    global _FORCE_DIAG_KILL_HOLDERS
    ap = argparse.ArgumentParser()
    ap.add_argument("--bdf", help="only this PCI address, e.g. 0000:01:00.0")
    ap.add_argument("--reapply", action="store_true",
                    help="write SS0=0x88888888 SS1=0x8 where the PLM gate is open")
    ap.add_argument("--prom-bit", action="store_true",
                    help="READ-ONLY: read BAR0+0x300000 (1 MiB NV_PROM) and walk PCI ROM -> BIT -> "
                         "token 0x70 v2 ucode table metadata (no firmware byte dumps; cannot be "
                         "combined with --reapply or --fuserows)")
    ap.add_argument("--fusebase", default=None, metavar="HEX",
                    help="fuse-controller block base override (default family-auto: "
                         "Turing 0x21000, GA10x+/Ada 0x820000; same layout)")
    ap.add_argument("--fuserows", nargs="?", const="all", default=None, metavar="A-B",
                    help="WRITE MODE: physical fuse-row capture (ga100-ff-tools read_rows"
                         " protocol: FUSEADDR row select + FUSECTRL CMD_READ only, guarded,"
                         " two passes, address restored). Range A-B hex/decimal;"
                         " default = whole IFF domain. Also reads the 8-row RIR macro"
                         " by default (DEBUGCTRL.RWL, restored+verified)."
                         " Hopper: only owner-approved H100 GH100 (10de:2330)"
                         " with FUSECTRL_PLM bit4=1; H200 (10de:2335) refused")
    ap.add_argument("--no-rir", action="store_true",
                    help="opt out of the default RIR macro read - keeps --fuserows to"
                         " the row-dump write set only (ssdiag 0.8.21 parity)")
    ap.add_argument("--rir", action="store_true", help="no-op continuation (default-on since 0.8.21)")
    ap.add_argument("--rir-force", action="store_true", help="no-op continuation (default-on since 0.8.21)")
    ap.add_argument("--fuse-window", action="store_true",
                    help="READ-ONLY: sweep 0x820000..0x825fff (Turing 0x21000..0x26ffc; "
                         "Pascal 0x21000..0x21f54; Maxwell/maxwell2 RAW 0x21000..0x21ffc, "
                         "no name catalog) and print contiguous nonzero runs; "
                         "badf words are kept/bucketed; Pascal/Maxwell skip write-only FUSEWDATA")
    ap.add_argument("--fuse-json", default=None, metavar="PATH",
                    help="write one JSON object per selected card (schema nvuu-ssdiag-fuse/1: "
                         "die, device id, PDI, row hash, rows, optional window sweep)")
    ap.add_argument("--bar1-scan", action="store_true",
                    help="READ-ONLY: BAR1 aperture boundary scan (config 0xBC0 aperture, "
                         "config 0x610 override, content samples from 256 MiB to 31 GiB)")
    ap.add_argument("--bar1-scan-write", action="store_true",
                    help="LIVE-GPU write-differentiate: flip/restore one dword at four BAR1 "
                         "points (corrupts <=16 bytes of driver VRAM for microseconds)")
    ap.add_argument("--platform-window", action="store_true",
                    help="READ-ONLY Stage A platform mirror: parent bridge windows, PCI "
                         "occupancy, static DSDT _CRS hint, and ReBAR ceiling")
    ap.add_argument("--select", default=None, metavar="SUBSTR",
                    help="only cards whose PCI DeviceID contains SUBSTR (e.g. 1F07); "
                         "also accepts vendor:device shorthand such as 10de:2704")
    ap.add_argument("--target-offset", dest="target_offsets", action="append", default=None,
                    metavar="HEX",
                    help="ARBITRARY WRITE MODE, repeatable ordered pairs with --value: "
                         "write a hex 32-bit value to a BAR0 hex offset and read back. "
                         "Lands regardless of the NVIDIA driver's state; a wrong offset "
                         "can hang the box (recovery = power cycle; the unlock state "
                         "survives reboots, rail-off clears it)")
    ap.add_argument("--value", dest="poke_values", action="append", default=None,
                    metavar="HEX",
                    help="hex 32-bit value for the preceding --target-offset")
    ap.add_argument("--read-offset", dest="read_offsets", action="append", default=None,
                    metavar="HEX",
                    help="READ-ONLY: read a hex BAR0 offset (32-bit) and print it; "
                         "range form A-B is inclusive with word step, capped at 512 words. "
                         "Writes nothing; the escape hatch when the fixed report surface "
                         "does not cover the register you need")
    ap.add_argument("--ovr-race", action="store_true",
                    help="TIMED WRITE MODE (Ada AD10x RECONF path, issue #237; experimental "
                         "GA10x 30-series OPT probe): 3-phase GPC_OVR sandwich around a driver "
                         "probe. Phase 1 sets OVR=RECONF&~OVR (read-back verified) so "
                         "OBJGRMGR/OBJGR caches the expanded topology; Phase 2 drops OVR=0 "
                         "for SEC2 AHESASC; Phase 3 restores OVR=target before OBJGR loads "
                         "FECS/GPCCS. GA10x requires explicit --gpc N --ovr-mask M, writes "
                         "target/drop OVR once to measure STATUS before any trigger, and "
                         "exits PROBE-OK with no STATUS effect instead of faking an unlock. "
                         "Requires loader-opened RECONFIG_PLM (0x8200d8). On Linux "
                         "this is the complete transaction (Windows ssdiag parity): a live "
                         "card is taken down automatically (stop GPU services/containers, "
                         "kill this GPU's holders, unload the nvidia module set, secondary "
                         "bus reset, fix PCI CMD), the race runs with the default trigger "
                         "`modprobe nvidia NVreg_DynamicPowerManagement=0x00` (override "
                         "with --trigger-cmd), then the module set is reloaded and the "
                         "result verified (VERDICT / CUDA SM / NVML cores vs the live TPC "
                         "scan). An already unloaded/unbound card is used directly. "
                         "Restoration runs in finally and on SIGINT/SIGTERM/SIGHUP; a stale "
                         "OVR blocks the driver reload. --dry-run prints the plan only")
    ap.add_argument("--dry-run", action="store_true",
                    help="with --ovr-race: validate the read-only race plan and print the "
                         "transaction steps without any write, service/module unload or "
                         "reset (Windows --dry-run parity: nothing is loaded or changed)")
    ap.add_argument("--gpc", type=lambda x: int(x, 0), action="append", default=None,
                    metavar="N",
                    help="with --ovr-race: GPC index 0..=11; repeatable to sandwich several "
                         "explicit GPCs. Without --gpc the default selects every GPC with "
                         "plain stock RECONF bits, excluding DEF/CP-protected bits and "
                         "whole-GPC-disabled rows")
    ap.add_argument("--all-rec", action="store_true",
                    help="with --ovr-race: explicit compatibility spelling for the default "
                         "all-plain-RECONF-GPC selection (e.g. AD102 GPC1+GPC2 on 4090, "
                         "multi-cut AD104 4070S); mutually exclusive with --gpc")
    ap.add_argument("--all-cards", action="store_true",
                    help="with --ovr-race (Linux only): process every matching NVIDIA "
                         "GPU function (or every card matching --select) in one "
                         "invocation. All cards pass read-only plan validation before "
                         "any mutation (GA10x experimental OPT probe is refused); the "
                         "cards share one driver-load window with a per-card OVR "
                         "sandwich, then every card is verified separately. Theoretical "
                         "on multi-GPU hardware. Without --all-cards a multi-GPU host "
                         "needs --bdf or --select matching exactly one card")
    ap.add_argument("--ovr-mask", default=None, metavar="HEX",
                    help="with --ovr-race: TPC bits to toggle (subset of RECONF; default RECONF; "
                         "required on GA10x and must be a subset of OPT_DISABLE)")
    ap.add_argument("--drop-ms", type=int, default=None, metavar="MS",
                    help="with --ovr-race: blind = delay from trigger spawn to OVR=0 write; "
                         "--sync-wpr = delay after T_gsp (default 335)")
    ap.add_argument("--restore-ms", type=int, default=None, metavar="MS",
                    help="with --ovr-race: blind = absolute delay from trigger spawn to "
                         "OVR=target restore (must be > --drop-ms); --sync-wpr = delay after "
                         "WPR1 lock (default 1)")
    ap.add_argument("--hold-ms", type=int, default=None, metavar="MS",
                    help="blind only: hold OVR=0 for MS after the drop (restore at D+H)")
    ap.add_argument("--sync-wpr", action="store_true",
                    help="use WPR_ALLOW_READ/WRITE transitions as automatic probe timing "
                         "anchors (polls 0x1fa814 and 0x1fa818 at the default offset) instead "
                         "of blind fixed delays")
    ap.add_argument("--sync-offset", default=None, metavar="HEX",
                    help="with --ovr-race: WPR_ALLOW_READ offset for --sync-wpr/timeline "
                         "(default 0x1fa814; adjacent 0x1fa818 WPR_ALLOW_WRITE also polled)")
    ap.add_argument("--sync-value", default=None, metavar="HEX",
                    help="with --ovr-race: T_gsp marker (default 0x08000800; also accepts "
                         "observed WPR2-nibble variant 0x08000f00 at the default; custom exact)")
    ap.add_argument("--sync-lock-mask", default=None, metavar="HEX",
                    help="with --ovr-race: WPR1 lock bit mask added on top of --sync-value "
                         "bits (default 0x80; 0x08000880/0x08000f80 accepted)")
    ap.add_argument("--sync-timeout-ms", type=int, default=None, metavar="MS",
                    help="with --ovr-race: T_gsp/lock timeout from trigger spawn (default 15000)")
    ap.add_argument("--trigger-cmd", default=None, metavar="CMD",
                    help="with --ovr-race (Linux): shell command that starts the driver probe. "
                         "Default: 'modprobe nvidia NVreg_DynamicPowerManagement=0x00'. A live "
                         "card is still taken down automatically before Phase 1 (stop GPU "
                         "services/containers/holders, unload the nvidia module set, secondary "
                         "bus reset, fix PCI CMD). On a host that blacklists nvidia or sets "
                         "'alias nvidia off' in modprobe.d, use "
                         "'modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00'")
    ap.add_argument("--force-diag", action="store_true",
                    help="IO_STRICT_DEVMEM boxes only: on EINVAL from the BAR0 mmap, "
                         "stop active related NVIDIA services and GPU Docker containers, "
                         "SIGKILL holders of the GPU's /dev/nvidiaN node (nvoc "
                         "kill-holders policy; services/containers restarted after diag), "
                         "verify both are clean, then UNBIND the NVIDIA driver, run, and "
                         "RE-BIND at exit (root). Explicit opt-in because a driver "
                         "unbind can still hang on unkillable D-state holders (D-state "
                         "history); never SIGKILL a blocked unbind; the persistent route "
                         "is iomem=relaxed on the kernel cmdline "
                         "(tools/enable-iomem-relaxed.sh)")
    ap.add_argument("--no-kill-holders", action="store_true",
                    help="with --force-diag: do NOT SIGKILL GPU client processes or "
                         "stop GPU Docker containers (nvoc --no-kill-holders); if any "
                         "/dev/nvidiaN holder remains, refuse the unbind instead")
    ap.add_argument("--ecc-override", choices=("stock", "sram", "full"), default=None,
                    help="WRITE MODE (Ampere/Ada 0x8238xx; field-proven on GA102 10de:2208): "
                         "write FEAT_OVR_ECC/ECC_1/ECC_2 behind UEFI-opened FEAT_PLM_0 "
                         "(0x823800=0xffffffff) while nvidia modules are unloaded and GPU is "
                         "unbound. stock=OFF, sram=18 SRAM ECC bits ON (dram_b16=0, 0 VRAM/BW "
                         "loss), full=1/16 in-band DRAM + SRAM ECC ON (dram_b16=1). Standalone")
    ap.add_argument("--ecc-flr", action="store_true",
                    help="with --ecc-override: issue one PCIe FLR (sysfs reset) before writing "
                         "0x82380c/10/2c so GFW resets clean prior to modprobe nvidia")
    ap.add_argument("--xve-cold-reset", action="store_true",
                    help="WRITE MODE (Ampere/Ada; field-proven on GA102 10de:2208): software "
                         "full-AON cold-stock GPU reset without PSU cycle. Requires UEFI-opened "
                         "XVE_C_PLM (0x088ff8=0xffffffff), unloaded nvidia modules, and unbound "
                         "GPU; arms NV_XVE_RESET_CTRL (0x088700=0x00020002) and triggers parent "
                         "bridge reset_subordinate. Standalone")
    ap.add_argument("--pascal-unlock", action="store_true",
                    help="WRITE MODE (evidence-backed Pascal cards: GP106 10de:1c02 "
                         "PR #653, GP102 10de:1b06 PR #665, GP104 10de:1b81 PR #630): volatile "
                         "Row 0/1 zero-sense + EN_SW_OVERRIDE=1 + OPT_TPC_DISABLE=0 TPC unlock "
                         "via a patched BIP3 devinit script (GP102 0x21 releases 2 TPCs and "
                         "needs --force-multi-tpc). --delivery replay (default: PMU DEVINIT "
                         "upload/run per nouveau gm200_devinit_post after quiesce+rmmod+SBR; "
                         "automatic probe->capture->final trailer oracle via PMU DMEM, two "
                         "bus resets, no reboot) or vbios (volatile vbios= registry key through "
                         "proprietary nvidia.ko; calib/probe/final oracle). FUSECTRL whitelist "
                         "(0x04000000/0x04000003/0) enforced at build AND re-validation before "
                         "upload; FUSEWDATA/FUSEADDR/FUSETIME never written. Reset/power-cycle "
                         "restores stock. Standalone")
    ap.add_argument("--delivery", default=None, choices=["replay", "vbios"],
                    help="with --pascal-unlock: replay = PMU DEVINIT upload/run after "
                         "bus reset with automatic probe->capture->final trailer oracle "
                         "(two resets, no restart; PR #653/#665); vbios = volatile "
                         "vbios= registry image with the calib/probe/final trailer "
                         "oracle (proprietary nvidia.ko only; open modules stub it)")
    ap.add_argument("--rom", default=None, metavar="PATH",
                    help="with --pascal-unlock: use this 256 KiB VBIOS dump instead "
                         "of a live PROM read")
    ap.add_argument("--dump-vbios", "--extract-vbios", dest="dump_vbios",
                    default=None, metavar="PATH",
                    help="READ-ONLY standalone mode: best-effort live VBIOS RAW dump "
                         "to PATH (pci-sysfs rom lane like nvoc-cli, fallback BAR0 "
                         "NV_PROM; prints the Linux NvAPI_GPU_GetVbiosImage "
                         "NOT_IMPLEMENTED limitation if neither works). Cannot be "
                         "combined with other modes; only --bdf/--select may accompany it")
    ap.add_argument("--devinit-entry", type=lambda x: int(x, 0), default=None,
                    metavar="HEX",
                    help="with --pascal-unlock: override the BIT 'I' main script "
                         "entry offset (default: script table entry 0)")
    ap.add_argument("--trailer-offset", type=lambda x: int(x, 0), default=None,
                    metavar="HEX",
                    help="with --pascal-unlock: override the 48-byte H0/H1 trailer "
                         "offset (default: first dense block after the script extent, "
                         "validated inside the uploaded boot-scripts blob)")
    ap.add_argument("--ram-group-count", type=lambda x: int(x, 0), default=None,
                    metavar="N",
                    help="with --pascal-unlock: override the RAM_RESTRICT_ZM_REG_GROUP "
                         "group count used for offline decode/patch (default: BIT 'M' "
                         "ramcfg count, else 1)")
    ap.add_argument("--ram-group", type=lambda x: int(x, 0), default=None, metavar="N",
                    help="with --pascal-unlock: accepted for compatibility; the PMU "
                         "executes the script natively, so the host no longer selects a "
                         "RAM group index")
    ap.add_argument("--force-multi-tpc", action="store_true",
                    help="with --pascal-unlock: allow releasing more than one TPC "
                         "(defective-bin risk; default refuses)")
    ap.add_argument("--release-tpc", "--release-tpcs",
                    "--pascal-release-tpc", "--pascal-release-tpcs",
                    dest="release_tpc", nargs="+", action="extend", default=None,
                    metavar="SELECTOR",
                    help="with --pascal-unlock: release only the named TPC(s), "
                         "e.g. --release-tpc GPC0,TPC1 or "
                         "--release-tpc GPC0.TPC1 GPC5.TPC0 (one or more "
                         "GPC<g>,TPC<t> / GPC<g>.TPC<t> selectors, separated by "
                         "comma/semicolon/whitespace or repeated flags). Only "
                         "stock-disabled, non-defective TPCs; out-of-range or "
                         "non-disabled selections are refused. Mutually "
                         "exclusive with --release-mask. Default releases all "
                         "stock-disabled TPCs")
    ap.add_argument("--release-mask", "--pascal-release-mask",
                    dest="release_mask", default=None, metavar="HEX",
                    help="with --pascal-unlock: raw bitmask form of "
                         "--release-tpc (subset of stock OPT_TPC_DISABLE bits); "
                         "diagnostic/partial unlock. Default releases all")
    ap.add_argument("--payload-file", "--pascal-payload-file",
                    dest="pascal_payload_file", default=None, metavar="PATH",
                    help="with --pascal-unlock: use a raw BIP3 instruction "
                         "stream read from PATH instead of the built-in payload "
                         "builder (e.g. `falcgen bip3-gen --out payload.bin`). "
                         "Only write/RMW/delay instructions are accepted; no "
                         "trailing DONE. Still subject to ROM free-0x71 fit, "
                         "stock fuse baseline/FUSECTRL gates, release plan and "
                         "read-back verification; pass the matching "
                         "--release-tpc/mask so the plan expects the custom "
                         "payload's OPT_TPC_DISABLE value. Custom payload files "
                         "are single-pass only")
    ap.add_argument("--pmu-dmem-dump", default=None, metavar="A-B",
                    help="READ-ONLY: dump PMU DMEM via the Falcon DMEMC/DMEMD port "
                         "(both address encodings) for oracle-slot calibration; "
                         "hex word range, e.g. 0x400-0x600")
    ap.add_argument("--inventory", action="store_true",
                    help="print the unelevated read-only hardware inventory "
                         "block (OS/CPU/board/BIOS/chassis/per-GPU family "
                         "verdict + advisories) and exit - no root needed")
    args = ap.parse_args()
    _FORCE_DIAG_KILL_HOLDERS = not args.no_kill_holders
    _color_init()

    pokes = []
    if args.target_offsets or args.poke_values:
        offs = args.target_offsets or []
        vals = args.poke_values or []
        if len(offs) != len(vals):
            print(
                "--target-offset/--value count mismatch (each offset needs exactly one value)",
                file=sys.stderr,
            )
            return 2
        for o, v in zip(offs, vals):
            try:
                off = int(o, 16)
                val = int(v, 16)
            except ValueError:
                print(f"bad poke pair {o!r}={v!r}: hex only", file=sys.stderr)
                return 2
            if off >= 0x0100_0000:
                print(
                    f"bad --target-offset {o}: BAR0-relative offsets live inside the 16 MiB aperture",
                    file=sys.stderr,
                )
                return 2
            pokes.append((off, val))

    reads = []
    if args.read_offsets:
        for v in args.read_offsets:
            if "-" in v:
                a, b = v.split("-", 1)
                try:
                    lo, hi = int(a, 16), int(b, 16)
                except ValueError:
                    print(f"bad --read-offset range {v!r}: hex only", file=sys.stderr)
                    return 2
                if not (0 <= lo <= hi < 0x0100_0000):
                    print(
                        f"bad --read-offset range {v!r}: need hex A-B with A<=B inside the 16 MiB aperture",
                        file=sys.stderr,
                    )
                    return 2
                n = (hi - lo) // 4 + 1
                if n > 512:
                    print(f"--read-offset range {v!r} spans {n} words; cap is 512", file=sys.stderr)
                    return 2
                off = lo
                while off <= hi:
                    reads.append(off)
                    off += 4
            else:
                try:
                    off = int(v, 16)
                except ValueError:
                    print(f"bad --read-offset {v!r}: hex only", file=sys.stderr)
                    return 2
                if not (0 <= off < 0x0100_0000):
                    print(
                        f"bad --read-offset {v!r}: BAR0-relative offsets live inside the 16 MiB aperture",
                        file=sys.stderr,
                    )
                    return 2
                reads.append(off)
        reads = sorted(set(reads))

    if args.prom_bit and (args.reapply or args.fuserows is not None or pokes
                          or args.bar1_scan_write):
        print(
            "--prom-bit is strictly read-only and cannot be combined with --reapply, --fuserows, "
            "--target-offset/--value or --bar1-scan-write",
            file=sys.stderr,
        )
        return 2

    fuserows = None
    if args.fuserows is not None:
        if args.fuserows == "all":
            fuserows = "all"
        else:
            try:
                ra, rb = args.fuserows.split("-", 1)
                pa = int(ra, 16) if ra.strip().lower().startswith("0x") else int(ra)
                pb = int(rb, 16) if rb.strip().lower().startswith("0x") else int(rb)
                assert 0 <= pa <= pb
                fuserows = (pa, pb)
            except (ValueError, AssertionError):
                print("bad range; use A-B, hex or decimal (e.g. --fuserows=0x2ff-0x33f)", file=sys.stderr)
                return 2

    # Windows ssdiag's --ovr-race has a default trigger (pnputil /enable-device);
    # the Linux equivalent is the nvidia module load with RTD3 disabled.
    if (args.ovr_race and sys.platform.startswith("linux")
            and args.trigger_cmd is None):
        args.trigger_cmd = "modprobe nvidia NVreg_DynamicPowerManagement=0x00"
    if args.dump_vbios is not None:
        if not str(args.dump_vbios).strip():
            print("--dump-vbios requires a non-empty output path", file=sys.stderr)
            return 2
        conflict = bool(
            pokes or reads or args.reapply or args.prom_bit or fuserows is not None
            or args.fuse_window or args.fuse_json or args.bar1_scan
            or args.bar1_scan_write or args.force_diag or args.inventory
            or args.platform_window or args.ovr_race or args.ecc_override is not None
            or args.xve_cold_reset or args.pmu_dmem_dump or args.pascal_unlock)
        if conflict:
            print("--dump-vbios is a standalone read-only mode: only --bdf/--select "
                  "may accompany it", file=sys.stderr)
            return 2
    ovr_tuning_given = any([
        args.gpc is not None,
        args.all_rec,
        args.ovr_mask is not None,
        args.drop_ms is not None,
        args.restore_ms is not None,
        args.hold_ms is not None,
        args.sync_wpr,
        args.sync_offset is not None,
        args.sync_value is not None,
        args.sync_lock_mask is not None,
        args.sync_timeout_ms is not None,
        args.trigger_cmd is not None,
    ])
    ovr_cfg = None
    if args.all_cards and not args.ovr_race:
        print("--all-cards requires --ovr-race", file=sys.stderr)
        return 2
    if args.all_cards and args.ovr_race and not sys.platform.startswith("linux"):
        print("--all-cards is only supported on Linux; pass --bdf or --select to "
              "pick one card", file=sys.stderr)
        return 2
    if args.ovr_race or ovr_tuning_given:
        if not args.ovr_race:
            print("--gpc/--all-rec/--ovr-mask/--drop-ms/--restore-ms/--hold-ms/--sync-*/"
                  "--trigger-cmd require --ovr-race", file=sys.stderr)
            return 2
        conflict = bool(
            pokes or reads or args.reapply or args.prom_bit or fuserows is not None
            or args.fuse_window or args.fuse_json or args.bar1_scan
            or args.bar1_scan_write or args.inventory or args.platform_window)
        if conflict:
            print("--ovr-race is a standalone timed write mode: only --bdf/--select, "
                  "--gpc/--all-rec/--ovr-mask, timing flags and --trigger-cmd may "
                  "accompany it", file=sys.stderr)
            return 2
        gpc_list = list(args.gpc or [])
        if args.all_rec and gpc_list:
            print("--all-rec and --gpc are mutually exclusive", file=sys.stderr)
            return 2
        for g in gpc_list:
            if not (0 <= g < OVR_GPC_MAX):
                print(f"bad --gpc {g}; need 0..={OVR_GPC_MAX - 1}", file=sys.stderr)
                return 2
        if len(set(gpc_list)) != len(gpc_list):
            print("duplicate --gpc", file=sys.stderr)
            return 2
        for name, val in (("--drop-ms", args.drop_ms),
                          ("--restore-ms", args.restore_ms),
                          ("--hold-ms", args.hold_ms)):
            if val is None:
                continue
            lo = 1 if name == "--hold-ms" else 0
            if not (lo <= val <= 60000):
                print(f"bad {name} {val}; need milliseconds {lo}..=60000", file=sys.stderr)
                return 2
        if args.sync_timeout_ms is not None and not (100 <= args.sync_timeout_ms <= 60000):
            print(f"bad --sync-timeout-ms {args.sync_timeout_ms}; need milliseconds 100..=60000",
                  file=sys.stderr)
            return 2
        try:
            mask = int(args.ovr_mask, 16) if args.ovr_mask is not None else None
            sync_offset = (int(args.sync_offset, 16) if args.sync_offset is not None
                           else OVR_WPR_ALLOW_READ)
            sync_value = (int(args.sync_value, 16) if args.sync_value is not None
                          else OVR_DEFAULT_SYNC_VALUE)
            sync_lock_mask = (int(args.sync_lock_mask, 16)
                              if args.sync_lock_mask is not None else OVR_DEFAULT_LOCK_MASK)
        except ValueError:
            print("bad hex value in --ovr-mask/--sync-offset/--sync-value/--sync-lock-mask",
                  file=sys.stderr)
            return 2
        if mask is not None and not (0 <= mask <= 0xFFFF_FFFF):
            print(f"bad --ovr-mask {args.ovr_mask!r}; need a 32-bit hex value", file=sys.stderr)
            return 2
        if not (0 <= sync_offset < 0x0100_0000):
            print(f"bad --sync-offset {args.sync_offset!r}; need a BAR0-relative hex offset "
                  "inside the 16 MiB aperture", file=sys.stderr)
            return 2
        if not (0 <= sync_value <= 0xFFFF_FFFF):
            print(f"bad --sync-value {args.sync_value!r}; need a 32-bit hex value",
                  file=sys.stderr)
            return 2
        if not (0 < sync_lock_mask <= 0xFFFF_FFFF):
            print(f"bad --sync-lock-mask {args.sync_lock_mask!r}; need a nonzero 32-bit hex mask",
                  file=sys.stderr)
            return 2
        try:
            timing = resolve_ovr_race_timing(
                args.sync_wpr, args.drop_ms, args.restore_ms, args.hold_ms)
        except ValueError as e:
            print(str(e), file=sys.stderr)
            return 2
        if not args.trigger_cmd or not args.trigger_cmd.strip():
            print("--trigger-cmd must not be empty", file=sys.stderr)
            return 2
        ovr_cfg = {
            "gpc": gpc_list,
            "all_rec": args.all_rec,
            "mask": mask,
            "timing": timing,
            "sync_wpr": args.sync_wpr,
            "sync_offset": sync_offset,
            "sync_value": sync_value,
            "sync_lock_mask": sync_lock_mask,
            "sync_timeout_ms": (15000 if args.sync_timeout_ms is None
                                else args.sync_timeout_ms),
            "trigger_cmd": args.trigger_cmd,
        }

    if args.ecc_flr and args.ecc_override is None:
        print("--ecc-flr requires --ecc-override", file=sys.stderr)
        return 2

    if args.ecc_override is not None and args.xve_cold_reset:
        print("--ecc-override and --xve-cold-reset are mutually exclusive", file=sys.stderr)
        return 2

    if args.ecc_override is not None or args.xve_cold_reset:
        mode_flag = "--ecc-override" if args.ecc_override is not None else "--xve-cold-reset"
        conflict = bool(
            pokes or reads or args.reapply or args.prom_bit or fuserows is not None
            or args.fuse_window or args.fuse_json or args.bar1_scan
            or args.bar1_scan_write or args.force_diag or args.inventory
            or args.platform_window or args.ovr_race or ovr_tuning_given)
        if conflict:
            print(
                f"{mode_flag} is a standalone write mode: only --bdf/--select"
                + (" and --ecc-flr" if args.ecc_override is not None else "")
                + " may accompany it",
                file=sys.stderr,
            )
            return 2

    pascal_only_given = (
        args.delivery is not None or args.rom is not None
        or args.devinit_entry is not None or args.trailer_offset is not None
        or args.ram_group_count is not None or args.ram_group is not None
        or args.force_multi_tpc or args.release_mask is not None
        or args.release_tpc is not None
        or args.pascal_payload_file is not None)
    if not args.pascal_unlock and pascal_only_given:
        print("--delivery/--rom/--devinit-entry/--trailer-offset/"
              "--ram-group-count/--ram-group/--force-multi-tpc/"
              "--release-tpc/--release-mask/--payload-file require "
              "--pascal-unlock", file=sys.stderr)
        return 2

    if args.pascal_unlock:
        if args.delivery is None:
            args.delivery = "replay"
        if args.ram_group_count is not None and not (1 <= args.ram_group_count <= 64):
            print("--ram-group-count must be 1..64", file=sys.stderr)
            return 2
        if args.ram_group is not None:
            if args.ram_group_count is None:
                print("--ram-group requires --ram-group-count", file=sys.stderr)
                return 2
            if not (0 <= args.ram_group < args.ram_group_count):
                print("--ram-group must be in [0, --ram-group-count)", file=sys.stderr)
                return 2
        if args.devinit_entry is not None and not (0 < args.devinit_entry <= 0xFFFF):
            print("--devinit-entry must be in 1..0xffff", file=sys.stderr)
            return 2
        if args.trailer_offset is not None and not (0 <= args.trailer_offset <= 0x3FFD0):
            print("--trailer-offset out of range (0..0x3ffd0)", file=sys.stderr)
            return 2
        if args.release_mask is not None:
            raw = args.release_mask.strip()
            hv = raw[2:] if raw.lower().startswith("0x") else raw
            try:
                if not hv:
                    raise ValueError
                m = int(hv, 16)
                if not (0 <= m <= 0xFFFF_FFFF):
                    raise ValueError
            except ValueError:
                print(f"--release-mask {args.release_mask!r}: not a hex u32",
                      file=sys.stderr)
                return 2
            args.release_mask = m
        selectors = []
        if args.release_tpc is not None:
            try:
                for tok in args.release_tpc:
                    selectors.extend(parse_pascal_release_tpc_selectors(tok))
            except PascalUnlockError as e:
                print(f"--release-tpc: {e}", file=sys.stderr)
                return 2
        args.release_tpc_selectors = selectors
        if args.release_mask is not None and selectors:
            print("--release-mask and --release-tpc are mutually exclusive",
                  file=sys.stderr)
            return 2
        if args.pascal_payload_file is not None:
            if not args.pascal_payload_file:
                print("--payload-file path must not be empty", file=sys.stderr)
                return 2
            try:
                pascal_load_payload_file(args.pascal_payload_file)
            except PascalUnlockError as e:
                print(f"REFUSED: {e}", file=sys.stderr)
                return 2
        conflict = bool(
            pokes or reads or args.reapply or args.prom_bit or fuserows is not None
            or args.fuse_window or args.fuse_json or args.bar1_scan
            or args.bar1_scan_write or args.force_diag or args.inventory
            or args.platform_window or args.ovr_race or ovr_tuning_given
            or args.ecc_override is not None or args.xve_cold_reset
            or args.pmu_dmem_dump)
        if conflict:
            print("--pascal-unlock is a standalone write mode: only --bdf/--select, "
                  "--delivery, --rom, --devinit-entry, --trailer-offset, "
                  "--ram-group-count/--ram-group, --force-multi-tpc, "
                  "--release-tpc/--release-mask, --payload-file and --dry-run "
                  "may accompany it", file=sys.stderr)
            return 2
        if args.delivery == "vbios" and (args.ram_group_count is not None
                                         or args.ram_group is not None):
            print("--ram-group-count/--ram-group apply to --delivery replay "
                  "(the firmware runs 0x8f itself in the vbios lane)",
                  file=sys.stderr)
            return 2

    if args.dry_run and not (args.ovr_race or args.pascal_unlock):
        if (pokes or args.reapply or fuserows is not None or args.bar1_scan_write
                or args.ecc_override is not None or args.xve_cold_reset
                or args.force_diag or args.fuse_json):
            print("--dry-run is supported with --ovr-race/--pascal-unlock or the "
                  "read-only report", file=sys.stderr)
            return 2

    if args.inventory:
        return inventory()

    if os.geteuid() != 0:
        print("root required (sysfs BAR0 mmap)", file=sys.stderr)
        return 2

    devs = find_gpus()
    if args.bdf:
        try:
            devs = [(b, p) for (b, p) in devs
                    if bdf_filter_matches(b, args.bdf)]
        except ValueError as e:
            print(f"REFUSED: {e}", file=sys.stderr)
            return 2
    if not devs:
        print("no NVIDIA display controller found", file=sys.stderr)
        return 1
    if args.select:
        devs = [(b, p) for (b, p) in devs
                if select_matches_device_id(
                    args.select, _read(os.path.join(p, "device")))]
        if not devs:
            print(f"--select {args.select!r}: no NVIDIA function matches", file=sys.stderr)
            return 2
    if (pokes or args.bar1_scan_write) and len(devs) > 1 and not args.bdf and not args.select:
        print(
            f"write REFUSED: {len(devs)} NVIDIA GPUs discovered and no --bdf/--select given - "
            "arbitrary writes would hit every card; pass --bdf or --select",
            file=sys.stderr,
        )
        return 2

    if args.dump_vbios is not None:
        return _run_dump_vbios(devs, args.dump_vbios)

    if ovr_cfg is not None:
        if sys.platform.startswith("linux"):
            return _run_ovr_race_linux(devs, ovr_cfg, args)
        return _run_ovr_race(devs, ovr_cfg)

    if args.ecc_override is not None:
        return _run_ecc_override(devs, args.ecc_override, do_flr=args.ecc_flr)

    if args.xve_cold_reset:
        return _run_xve_cold_reset(devs)

    if args.pascal_unlock:
        return _run_pascal_unlock(devs, args)

    if args.pmu_dmem_dump:
        return _run_pmu_dmem_dump(devs, args.pmu_dmem_dump)

    # ssdiag 0.7.0 parity: a full dump opens with its own platform block
    inventory_block()

    if args.force_diag:
        atexit.register(_force_diag_cleanup)

    rc = 0
    total = len(devs)
    for gpu_idx, (bdf, devpath) in enumerate(devs):
        print(f"{bdf}:")
        # Config-space probes work even when BAR0 is unavailable (parked
        # card / strict-DEVMEM refusal); run them before the BAR0 mmap.
        read_rebar(devpath)
        print_xve_reset(devpath)
        print_power_state(devpath)
        if args.platform_window:
            print_platform_window(devpath)
        if args.bar1_scan:
            bar1_scan_probe(devpath)
        if args.bar1_scan_write:
            if not bar1_scan_write(devpath):
                rc = 1
        try:
            bar = Bar0(devpath, force_diag=args.force_diag)
        except (PermissionError, RuntimeError) as e:
            print(f"  BAR0 unavailable: {e}")
            rc = 1
            continue
        st = report(bar, devpath=devpath)
        if reads:
            # Arbitrary read (2026-12-10, ssdiag --read-offset twin): runs before
            # the st gate so it also serves the --prom-bit path; writes nothing.
            print(f"  read: {len(reads)} offset(s), read-only")
            for off in reads:
                print(f"  read {off:#x} = {bar.rd(off):#010x}")
        if st is None:
            if args.prom_bit:
                dump_prom_bit(bar)
            fam0, _ = family_of(bar.rd(0))
            if fam0 == "pascal":
                if args.reapply:
                    print(f"{red('reapply REFUSED')}: Pascal has no FEAT SS0/SS1 override track; "
                          "--reapply performs no write")
                    rc = 1
                if fuserows is not None:
                    print(f"{red('fuserows REFUSED')}: Pascal scan is read-only; "
                          "--fuserows is not enabled for Pascal")
                    rc = 1
                window_hits = []
                if args.fuse_window:
                    window_hits = dump_fuse_window(bar, "pascal")
                if args.fuse_json:
                    devid_s = _read(os.path.join(devpath, "device")) if devpath else ""
                    device_id = int(devid_s, 16) if devid_s.startswith("0x") else None
                    try:
                        write_fuse_json(args.fuse_json, gpu_idx, total, {
                            "die": "pascal",
                            "device_id": device_id,
                            "pdi": None,
                            "rows": [],
                            "rows_sha256": None,
                            "scope": "partial",
                            "window_base": fuse_window_base("pascal"),
                            "window": window_hits,
                        })
                    except OSError as e:
                        print(f"FUSE JSON: {args.fuse_json}: {e}", file=sys.stderr)
                        rc = 1
            elif fam0 in ("maxwell", "maxwell2"):
                if args.reapply:
                    print(f"{red('reapply REFUSED')}: Maxwell has no FEAT SS0/SS1 override track; "
                          "--reapply performs no write")
                    rc = 1
                if fuserows is not None:
                    print(f"{red('fuserows REFUSED')}: Maxwell scan is read-only; "
                          "--fuserows is not enabled for Maxwell")
                    rc = 1
            elif fam0 == "volta":
                if refuse_volta_write_flags(args.reapply, fuserows):
                    rc = 1
                window_hits = []
                if args.fuse_window:
                    window_hits = dump_fuse_window(bar, fam0)
                if args.fuse_json:
                    devid_s = _read(os.path.join(devpath, "device")) if devpath else ""
                    device_id = int(devid_s, 16) if devid_s.startswith("0x") else None
                    try:
                        write_fuse_json(args.fuse_json, gpu_idx, total, {
                            "die": fam0,
                            "device_id": device_id,
                            "pdi": None,
                            "rows": [],
                            "rows_sha256": None,
                            "scope": "partial",
                            "window_base": fuse_window_base(fam0),
                            "window": window_hits,
                        })
                    except OSError as e:
                        print(f"FUSE JSON: {args.fuse_json}: {e}", file=sys.stderr)
                        rc = 1
            elif args.fuse_window:
                dump_fuse_window(bar, "unknown")
            continue
        fam, regs, plm, unlocked = st
        if fam == "hopper" and fuserows is not None:
            devid_s = _read(os.path.join(devpath, "device")) if devpath else ""
            hopper_devid = int(devid_s, 16) if devid_s.startswith("0x") else None
            allow, reason = hopper_fuserows_gate(bar, hopper_devid)
            if allow:
                print(f"  fuserows: H100 GH100 (10de:2330) precheck OPEN - {reason}; owner-approved write path")
            else:
                print(f"  fuserows REFUSED: {reason}; no write performed")
                fuserows = None
                rc = 1
        fuse_pdi = read_fuse_pdi(bar, fam)
        fuse_rows = []
        fuse_hash = None
        fuse_scope = "partial"
        window_hits = []
        if args.reapply:
            if fam == "hopper":
                print("  reapply REFUSED: Hopper GH100 is read-only here - no unlock transaction path")
                rc = 1
            elif plm != 0xFFFF_FFFF:
                if fam.startswith("blackwell"):
                    print("  reapply REFUSED: the PLM gate only opens from PL3 firmware and no GB20x payload"
                          " exists - nothing to re-apply, the EFI chain cannot open it either")
                else:
                    print("  reapply REFUSED: FEAT PLM gate is closed - the EFI chain owns door-opening;"
                          " re-run the USB unlock instead")
                rc = 1
            else:
                bar.wr(regs["ss0"], SS0_UNLOCK)
                bar.wr(regs["ss1"], SS1_UNLOCK)
                rb0, rb1 = bar.rd(regs["ss0"]), bar.rd(regs["ss1"])
                ok = rb0 == SS0_UNLOCK and rb1 == SS1_UNLOCK
                print(f"  reapply: SS0={rb0:#010x} SS1={rb1:#010x} -> {'OK' if ok else 'READBACK MISMATCH'}"
                      " (read-back is the only success criterion)")
                rc = 0 if ok else 1
        if pokes:
            # 0.8.9-twin: arbitrary in-vivo writes through the same sysfs
            # BAR0 mmap the diagnostics use - lands regardless of the
            # NVIDIA driver's state (the #246 bench: RmInitAdapter failed,
            # gate open). Read-back is the only success criterion.
            print(f"  poke: ARBITRARY WRITE MODE, {len(pokes)} write(s) in order - a wrong offset"
                  " can hang the box (recovery = power cycle; unlock state survives reboots,"
                  " rail-off clears it)")
            for off, val in pokes:
                bar.wr(off, val)
                rb = bar.rd(off)
                ok = rb == val
                print(f"  poke {off:#x} <- {val:#x} -> readback {rb:#010x}"
                      f" {'OK' if ok else 'MISMATCH (dropped or masked - PLM filter?)'}")
                if not ok:
                    rc = 1
        if fuserows is not None:
            base = None
            if args.fusebase:
                base = int(args.fusebase, 16) if args.fusebase.lower().startswith("0x") else int(args.fusebase, 16)
            if base is None:
                base = FUSE_BASE_TURING if fam == "turing" else FUSE_BASE_GA100_LAYOUT
            # die classification is needed before the capture for the
            # GA10x-only array-tail extension (ssdiag 0.8.23).
            die_id = (bar.rd(0x0) >> 20) & 0xFFF
            if fam == "ampere":
                fdie = "ga100" if die_id == 0x170 else "ga10x"
            elif fam == "ada":
                fdie = "ada"
            elif fam == "turing":
                fdie = "turing"
            else:
                fdie = "other"
            tail_end = 0x33F if (fdie == "ga10x" and fuserows == "all") else None
            complete, passes_match, first, rows = fuse_row_dump(
                bar, fuserows, base, tail_end=tail_end)
            if not complete:
                rc = 1
            # RIR is default-on (ssdiag 0.8.21 parity). The row dump shares
            # the controller with it: an aborted dump or disagreeing passes
            # means no second write class in the same session (constitution
            # #2, no same-session retry after a STOP/anomaly).
            if args.no_rir:
                rir = None
            elif not complete:
                print("  RIR SKIPPED: row dump did not complete - no second write class after an abort")
                rir = None
            elif not passes_match:
                print("  RIR SKIPPED: row-dump passes disagreed - controller/read path unreliable")
                rir = None
            else:
                rir = fuse_rir_read(bar, base)
                if rir is None:
                    rc = 1
            # ssdiag 0.8.21+ parity: full structural decode of the capture
            # (regions/FPF/FF grammar/bitmap/device-id self-check/Kate map
            # on GA100/FBP masks/IFF ops/RIR slots). Pure output.
            devid_s = _read(os.path.join(devpath, "device")) if devpath else ""
            devid = int(devid_s, 16) if devid_s.startswith("0x") else None
            iff_word = bar.rd(fuse_iff(base))
            row_map = {first + i: v for i, v in enumerate(rows)}
            if tail_end is not None and _reg_readable(iff_word):
                last_iff = iff_decode(iff_word)[1]
                report_map = {r: v for r, v in row_map.items() if r <= last_iff}
            else:
                report_map = row_map
            fuse_report(report_map, iff_word, fdie, rir, devid)
            if complete and passes_match:
                h = hashlib.sha256()
                h.update(b"ssdiag-fuserows-v1\0")
                n = 0
                for i, v in enumerate(rows):
                    r = first + i
                    if r > 0x2FF:
                        continue
                    h.update(r.to_bytes(4, "little"))
                    h.update(v.to_bytes(4, "little"))
                    n += 1
                fuse_hash = h.hexdigest()
                fuse_scope = "full" if fuserows == "all" else "partial"
                pdi_s = f"{fuse_pdi:#018x}" if fuse_pdi is not None else "unreadable"
                print(f"  FINGERPRINT PDI={pdi_s} rows_sha256={fuse_hash} "
                      f"scope={fuse_scope} rows={n}")
            fuse_rows = [(first + i, v) for i, v in enumerate(rows)]
        if args.fuse_window:
            window_hits = dump_fuse_window(bar, fam)
        if args.fuse_json:
            die_label = fdie if fuserows is not None else (
                "ga100" if fam == "ampere" and ((bar.rd(0) >> 20) & 0xFFF) == 0x170
                else "ga10x" if fam == "ampere"
                else "ada" if fam == "ada"
                else "turing" if fam == "turing"
                else fam)
            devid_s = _read(os.path.join(devpath, "device")) if devpath else ""
            device_id = int(devid_s, 16) if devid_s.startswith("0x") else None
            try:
                write_fuse_json(args.fuse_json, gpu_idx, total, {
                    "die": die_label,
                    "device_id": device_id,
                    "pdi": fuse_pdi,
                    "rows": fuse_rows,
                    "rows_sha256": fuse_hash,
                    "scope": fuse_scope,
                    "window_base": fuse_window_base(fam),
                    "window": window_hits,
                })
            except OSError as e:
                print(f"FUSE JSON: {args.fuse_json}: {e}", file=sys.stderr)
                rc = 1
        if args.prom_bit:
            dump_prom_bit(bar)
    if _force_diag_cleanup():
        rc = 1
    return rc


if __name__ == "__main__":
    sys.exit(main())
