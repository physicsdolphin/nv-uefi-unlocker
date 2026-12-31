# Issue #515: [Report] RTX 2060 Mobile 10de:1f51 (Clevo P7xxTM, TU106, 80 W) — UEFI TPC unlock 30→36 SM + Tensor unlock, in-OS UNLOCKED, canary intact

- Author: @PhotoworX
- Created: 2026-12-31T14:30:29Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/515
- State: OPEN
- Labels: `documentation`, `report`, `TU10X`, `mobile`
- Archived: 2027-01-01

## Original body

# [Report] RTX 2060 Mobile 10de:1f51 (Clevo P7xxTM, TU106, 80 W) — UEFI TPC unlock 30→36 SM + Tensor unlock, in-OS UNLOCKED, canary intact

## Tool version

- **v2.3.0-rc7** official release ZIP (`nv-uefi-unlocker-v2.3.0-rc7.zip`, SHA-256 `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f`), unmodified.
- `BOOTX64.EFI` SHA-256 `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`.
- `ssdiag 0.9.14` (SHA-256 `28173cceedc35a68b2794d0096aad07b82b058e2dc90e999d8de49c0429a7c0c`, from the same release).
- Payload `v67-tu10x-four-plm.bin` = `91065d9543d3f35b41a9dfef78ed6afcf7599d2c0aa19bfd2feb9aedb388b123` (all-gates 12-write).
- No source changes; `compat-profile.json` generated locally with `tools/collect_compat.py` from main (read-only text parser).

## GPU and platform

- **GPU:** NVIDIA GeForce RTX 2060 **Mobile** 6 GB, PCI `10DE:1F51` (TU106BM, die `0x166`), SUBSYS `77101558`, REV A1, VBIOS `90.06.2d.00.c2`, VBIOS memory-support table includes **Samsung GDDR6 16 Gbit x16** (Entry 6).
- **Stock state:** 15/18 TPC = **30/36 SM**; the three cuts are **GPC0.TPC0, GPC1.TPC0, GPC2.TPC0**, all healthy fuse/OFF (`DEFECTIVE=0`, `DISABLE_CP=0`, `STATUS=0x1`, `OPT=0x1`, `CTRL=0`); all 3 GPC active; `0 RECONF`, `0 DEF`. Fuse bank contains both IDs: `PCIE_DEVIDA=0x1f11`, `PCIE_DEVIDB=0x1f51`.
- **Platform:** Clevo P7xxTM(1), i7-9700K, BIOS 1.07.29 (2020-10-28), 98 GB DDR4, Windows 11 26H2 build 26300.10251. Single display adapter = the NVIDIA dGPU (no iGPU; dGPU-direct display).
- **Driver / firmware:** NVIDIA 591.59 (`32.0.15.9159`), GSP firmware active **590.48.01** (GSP enabled before the unlock; legacy at stick build time). `EnableRuntimePowerManagement=0` (RTD3 disabled before the unlock).
- **Boot:** pure UEFI, CSM off, **Secure Boot OFF**, no BitLocker. ReBAR not used (`rebar = 0/0`, BAR1 stays 256 MiB). `quadro = false`.
- Full `ssdiag --inventory` is attached as `inventory.txt` (contains machine-specific disk/partition GUIDs; may be redacted before publishing).

## Procedure

1. Built the stick from the official rc7 ZIP on the target machine:
   `make-usbroot.ps1 -Family 20 -Tu10xPayload all-gates -Out <dir> -Work <dir> -AutoRun 5 -ChainTarget windows -NoInstallPrompt -SkipGspCheck`
   (GSP check skipped at build because GSP was still in legacy until the restart; it was enabled right after.)
2. Appended to `\tx.ini` (full file attached):
   ```ini
   i_know_what_i_am_doing = 5
   chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
   tpc_unlock = all-off
   quadro = false
   rebar = 0/0
   ```
3. Ran `tools/windows/enable-turing-unlock.ps1` (EnableGpuFirmware=1) and `tools/disable-rtd3.ps1` (EnableRuntimePowerManagement=0), then a full restart.
4. FAT32 USB (label `NVUEFI`, 4 GB); one-time boot menu → UEFI USB; 5 s auto-run countdown; loader chained to the existing Windows Boot Manager on the internal NVMe. No ESP/NVRAM/boot-order changes; no USB persistence install.

## EFI execution result

From `loader.log` (full file attached; 67,623 bytes):

- `TPC-EDIT: PLAN auto=all-off resolved_unlock=[0x1,0x1,0x1,0,0,0,0]`, `GPC-UNLOCK ... all_off=false` (no GPC unlock requested/needed).
- `TPC-EDIT: STATUS before=[0x1,0x1,0x1,0,0,0,0] after=[0,0,0,0,0,0,0] active_tpcs=15->18 active_sms=30->36`.
- `TPC-EDIT: RESULT OK - active TPC 15 -> 18, SM 30 -> 36; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff`.
- `DEFECTIVE before=[0,...] after=[0,...] DISABLE_CP before=[0,...] after=[0,...]` (nothing protected touched); `SHADOWS restored=8 failed=0`.
- `POST-BOOT: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`, `FACTORY FEAT_READOUT_1=0x00000000`.
- All 8 PLM gates read open after TPC-EDIT (`FEAT_PLM`, `DEBUGCTRL_PLM`, `XVE_B_PLM`, `XP3G_PLM0`, `FLOORSWEEP_PLM`, `PMGR_E5C8_PLM`, `PMGR_E2B0_PLM`, `PMGR_E2B4_PLM`).
- `POST-GOP: ... FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact`.
- `HANDOFF-OUT: ... tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true ... canary=intact`.
- Chained to `\EFI\Microsoft\Boot\bootmgfw.efi` on the internal ESP; Windows booted normally.

## In-OS verification

`ssdiag 0.9.14` read-only (full dumps attached; `ssdiag-after-unlock.txt` and `ssdiag-2h15m-after.txt`):

- **`VERDICT [turing]: UNLOCKED (override values live)`**; **`CANARY: intact + SS live - no reset, nothing rewrote the state after handoff`**.
- `TPC die: TU106 ... 18 TPC / 36 SM full die`; **`total: 18/18 TPC active = 36/36 SM`**, `cuts: 0 fuse/OFF, 0 RECONF, 0 protected defect DEF`.
- `SS0=0x88888888`, `SS1=0x00000008`, `READOUT=0x00000000`, `FEAT_PLM=0xffffffff`.
- `CUDA` driver API: `CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT = 36` (nvcuda.dll, cuInit/cuDeviceGet/cuDeviceGetAttribute; also cuMemGetInfo total = 5915 MiB).
- GPU-Z 2.71.0: **2304 Unified Shaders, 48 ROPs / 144 TMUs**, 6 GB (5915 MB CUDA-visible), VBIOS `90.06.2D.00.C2`, driver 591.59, ReBAR Disabled, `PCIe x16 3.0 @ x16 1.1` at idle. `nvidia-smi` shows FB Total **6144 MiB**, Reserved 371 MiB, BAR1 256 MiB. (GPU-Z/CUDA report the CUDA-visible 5915 MiB; 229 MiB is GSP/driver-reserved.) GPU-Z screenshots are in the local report bundle; can be attached in a comment on request.
- GSP firmware 590.48.01 active; no `nvlddmkm`/WHEA/display errors in the System event log since boot (Level 2/3 filtered after last boot).
- State still live after ~2 h 15 min uptime at the time of the second readback.

**Two `[FAIL]` lines in the ssdiag pipeline check are expected and not failures of the unlock:**

- `[FAIL] TPC reverse shadow: active_tpcs=18 active_sms=36 (EN_SW_OVERRIDE=0x1 ...)` — the TU106 reverse-shadow heuristic requires `active_sms > 0 && active_sms < full_sms`; with the full 36/36 it is false by construction. The TPC matrix shows 6/6 TPC in each GPC; overall verdict is UNLOCKED.
- `[FAIL] ReBAR: BAR1 ... 256 MiB` — `rebar = 0/0` was intentional for this first run.

Baseline (separate stock boot, before any write) is attached as `ssdiag-stock-before.txt`: 15/18 TPC, 30/36 SM, 3 healthy fuse/OFF cuts, DEF=0, **NOT_UNLOCKED**, `SS0=0`, `SS1=7`, `READOUT=0x400080`.

## Raw evidence

Evidence gist (unlisted): https://gist.github.com/PhotoworX/11dd7a96a61a7983d06048181d31ebbb

- `loader.log` (rc7, full, 67,623 bytes)
- `ssdiag-stock-before.txt` (stock read-only baseline; 60,182 bytes)
- `ssdiag-after-unlock.txt` (same-boot in-OS read-only dump; 59,880 bytes)
- `ssdiag-2h15m-after.txt` (repeat read-only dump at ~2 h 15 min uptime; 59,880 bytes)
- `inventory.txt` (`ssdiag --inventory`)
- `tx.ini`
- `compat-profile.json` (from `tools/collect_compat.py`)

GPU-Z 2.71.0 screenshots (`gpu-z-1f51.png`, `gpu-z-vbios-memory-support.png`) are in the local report bundle and can be added in a comment if needed.

## Performance comparison

**Not measured** — no controlled stock-vs-unlocked A/B benchmark was run on this unit. Verified only: EFI readback, in-OS register verdict, CUDA topology (36 SM), GPU-Z topology (2304 shaders / 144 TMU), and state retention over ~2 h. (Same-die `1f11` reference points exist in #359/#342; they are not measurements of this unit.)

## Limitations and related reports

- I could not find a prior public `10de:1f51` report in the repository docs or issue search (0 hits at time of writing); `1f51` is listed in the TU106 device table only under "others" and currently inherits family-level evidence. This report adds an individual `1f51` data point with a clean fuse map and the **UEFI rc7 `tpc_unlock = all-off` path**.
- Same-die related reports: #359 (`1f11` 30→34 SM, 2 healthy OFF + 1 DEF retained, legacy 80 W; S3 crash / S4 replay), #342 (`1f11` clean 3 OFF → 36 SM via Windows host-tool port). This unit has 0 DEF and reaches **36/36 SM** through the official UEFI path.
- **Not verified / limitations:** one unlock boot only; no cold-reboot repetition; no S3/S4 testing; ReBAR and Quadro were intentionally disabled; no soak/stress or long benchmark; no memory mod (the card still has 6 GB; GPU-Z/VBIOS shows 16-Gbit Samsung support for a planned 12 GB hardware mod, which is not part of this report).
- Setup: GSP enabled and RTD3 disabled before the unlock; SSD-only dGPU display (no hybrid output). Results may differ for hybrid/MUXless mobile systems.

