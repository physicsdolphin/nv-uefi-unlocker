# Issue #517: [Report] RTX 2060 TU104 (10de:1e89, 0 DEF) + MSI B450M MORTAR MAX / Win10: v2.3.0-rc7 30→48 SM (6/6 GPC, 24/24 TPC) + SS + Quadro UNLOCKED; ReBAR+SBR hangs at CHAIN reconnect

- Author: @a1785917204-dotcom
- Created: 2026-12-31T14:55:28Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/517
- State: OPEN
- Labels: `bug`, `documentation`, `report`, `worked-around`, `TU10X`, `desktop`
- Archived: 2027-01-01

## Original body

### 工具版本 / Tool version

v2.3.0-rc7 (official unmodified; ssdiag 0.9.14; all-gates golden; fwimage from DriverStore 566.03)

### GPU 与平台 / GPU and platform

> **Summary:** Second retail TU104 RTX 2060 6 GB (`10de:1e89`) validation of `v2.3.0-rc7`'s two-pass whole-GPC PCIe FLR path (extending #415's 30→44 SM 2-DEF card): this die has **0 `[DEF]` / 0 `[CP]`** across all 6 GPCs and unlocks **30 → 48 SM (15 → 24 TPC, 5 → 6 GPC, 1,920 → 3,072 CUDA)** + SS + Quadro on Windows 10 22H2 Legacy 580.88. Also reports a Run 2 negative data point where adding `rebar = auto` + `rebar_realloc = best-effort` hangs during `CHAIN: reconnect pass`.
> *(Drafted with AI assistance directly from sanitized host logs.)*

```text
===== ssdiag inventory v0.9.14 (sanitized; pure UEFI) =====
OS:      Windows 10 22H2 build 19045.6466
CPU:     AMD Ryzen 5 3600 6-Core Processor (6 cores / 12 threads)
BOARD:   Micro-Star International Co., Ltd. B450M MORTAR MAX (MS-7B89)
BIOS:    2.N2 (09/02/2024)
CHASSIS: desktop/tower
RAM:     32693 MiB physical (2x 16384 MiB @ 3600 MT/s)
GPU 1:   NVIDIA GeForce RTX 2060 (TU104-150, PMC_BOOT_0=0x164000a1, 6144 MiB GDDR6, retail unmodded)
GPU 1 PCI: 10de:1e89 SUBSYS 1E8910DE BDF 26:00.0 (PCIe DEVCAP 0x112c8de1, FLReset+)
           Sibling functions: 26:00.1 (10de:10f8 Audio), 26:00.2 (10de:1ad8 USB-C xHCI), 26:00.3 (10de:1ad9 USB-C PPC)
GPU 1 VBIOS: 90.04.63.40.28 (Default/Max Power Limit 160.00 W)
GPU 1 driver: 32.0.15.8088 (580.88), LEGACY mode (EnableGpuFirmware unset)
GPU 1 RTD3: EnableRuntimePowerManagement = absent
Display: Single-GPU desktop, direct display connected to RTX 2060 (3840x2160 GOP)
Firmware: Pure UEFI (CSM disabled), Secure Boot OFF, HVCI OFF, Above 4G Decoding ON, Re-Size BAR Support ON
Boot medium: Internal 512 MiB GPT Basic Data FAT32 partition (Z:\ "NVUNLOCK"), booted via MSI UEFI OS entry
```

**Factory cold fuse baseline (`01-ssdiag-before-30sm-sanitized.txt`):**
- `DIE: TU104 (0x164)`, `OPT_GPC_DISABLE=0x1` (GPC0 whole-row disabled), `OPT_GPC_DEFECTIVE=0x0`, `GPC_DISABLE_CP=0x0`, `PES_DISABLE=0x3`, `PES_DEFECTIVE=0x0`, `PES_DISABLE_CP=0x0`
- `TPC_GPC0..5_DEFECTIVE = all 0x0`, `TPC_GPC0..5_DISABLE_CP = all 0x0`
- Stock active: `15/24 TPC = 30/48 SM` (`GPC0` all 4 TPCs `[OFF]`, `GPC1..5` each `TPC0 [OFF]`); **0 `[DEF]` / 0 `[CP]`** on GPC/PES/TPC (`ROP_L2_DEFECTIVE=0x80` / `FBP_DISABLE=0x8` only).

### 操作过程 / Procedure

1. **Tool & asset hashes (unmodified official releases):**
   - `nv-uefi-unlocker-v2.3.0-rc7.zip`: SHA-256 `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f`
   - `EFI/BOOT/BOOTX64.EFI` (`1,816,576 B`, TX build `2026-12-30 17:47:17 +08:00`), `v67-tu10x-four-plm.bin` (`64,000 B`, `all-gates` 12-write golden, `fnv1a32=0xa3e49685`), `fwimage_tu10x.bin` (`27,229,856 B`, extracted by `make-usbroot.ps1` BADGE mode from local DriverStore `32.0.15.6603` / `10/15/2024`)
   - `ssdiag-x86_64-windows-0.9.14.exe`: SHA-256 `28173cceedc35a68b2794d0096aad07b82b058e2dc90e999d8de49c0429a7c0c`
2. **Staging command & boot preparation:**
   ```powershell
   .\make-usbroot.ps1 -Family tu10x -Tu10xPayload all-gates -NoInstallPrompt -NoMarkerPrompt
   ```
   Converted OS SSD from MBR to GPT via `mbr2gpt`, switched MSI BIOS from CSM to pure UEFI, enabled Above 4G Decoding & Re-Size BAR Support, disabled Secure Boot, created internal 512 MiB FAT32 partition `Z:\` (`NVUNLOCK`), and copied `usbroot\*` to `Z:\`.
3. **Run 1 (`02-loader-run1-48sm-success-sanitized.log`)** — `Z:\tx.ini`:
   ```ini
   gpc_unlock = all-off
   tpc_unlock = all-off
   output = normal
   preserve_log = true
   ```
   Booted MSI `UEFI OS` entry, pressed Space at confirmation banner.
4. **Run 2 (`04-loader-run2-rebar-reconnect-hang-sanitized.log`)** — `Z:\tx.ini` (only change: added ReBAR lines):
   ```ini
   gpc_unlock = all-off
   tpc_unlock = all-off
   rebar = auto
   rebar_realloc = best-effort
   output = normal
   preserve_log = true
   ```
   Pressed Space at confirmation banner (reproduced twice: `22:36:32` and `22:36:44` boots). Removed the two `rebar` lines afterwards.

*(Side note on `ssdiag` preflight: initial Windows run hit `StartService failed for SSDIAG_PMXDRV: win32 31` due to Tencent AntiCheatExpert `ACE-BOOT` kernel driver; stopping `ACE-BOOT` and setting startup to manual immediately resolved error 31, matching #388.)*

### EFI 执行结果 / EFI execution result

#### Run 1 (48 SM + SS + Quadro, no ReBAR) — **FULL GREEN**
- `PREFLIGHT: CSM not detected (pure UEFI boot)`
- `TPC-EDIT: DIE TU104 ... resolved_unlock=[0xf,0x1,0x1,0x1,0x1,0x1,0x0]`, `GPC-UNLOCK all_off=true resolved=[true,false,false,false,false,false,false]`
- `TPC-EDIT: GPC-LEVEL DISABLE 0x1->0x0`, `PES OPT 0x3->0x0`, `STATUS before=[0x3f,0x31,0x31,0x31,0x31,0x31,0x0] after=[0x30,0x30,0x30,0x30,0x30,0x30,0x0]`, `active_tpcs=15->24 active_sms=30->48`, `EN_SW 0x0->0x1`
- `FLR: PCIe cap @0x78 DEVCAP=0x112c8de1 advertises FLR` → `PCIe FLR triggered`
- `POST-FLR-TU10X: GPC-TPO VERIFIED active_gpcs=6 (GR_TOPO=0x6030006 RING_ENUM_GPC=0x6 STAT_GPC=0x0 shadows preserved across reset)`, `GR_GPC_UNIT[5]@0x0052a608=0xbadf1200 present=true`
- `TU10X-PASS2`: BME `0x0003->0x0007`, FWSEC `WPR2 UP` in 3 ms, Booter verified, `POST-PASS2 FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008`, `QUADRO=0x03900888 READOUT_0=0x000003c0 ok=true`, `CANARY-SET` ok
- `NATIVE-GOP: verified GOP child (3840x2160) after 0 probe(s)` → `POST-GOP: unlock intact` → `HANDOFF-OUT: tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true` → `CHAIN-BOUNDARY: StartImage enter` (total ~6.7 s after Space).

#### Run 2 (same + `rebar = auto` + `rebar_realloc = best-effort`) — **TX GREEN, HUNG AT `CHAIN: reconnect pass`**
- `REBAR-AUTO`: usable FB `6144 MiB` → `select 13 / advertise 7` (`8192 MiB`)
- `GPU-SBR`: sibling disconnect `26:00.1`, `26:00.2 (0x0c0330 xHCI)`, `26:00.3` all `Ok(())`, SBR asserted/de-asserted, `26:00.0` config restored
- `REBAR-PLACE`: `_CRS` ceiling `[35433480192..549755813887]` (Medium), expanded parent PF window `[0x7fe0000000..0x7ff20fffff]` → `[0xa00000000..0x7ff20fffff]`, moved BAR1 `0x7fe0000000` → `0xa00000000`, wrote XVE pair `0x88610=0xb80`, `0x88bc0=0x0d01` (`size_idx 13`, mask `0x0003fc00`) readback OK
- Two-pass 48 SM FLR + Pass 2 + `GPC-FLR: ReBAR pair re-applied and readback-verified` + `NATIVE-GOP` + `HANDOFF-OUT (tu10x:unlock=true)` all succeeded
- **Hang point**: Log ends abruptly at line 932 (`[12703ms] CHAIN: reconnect skipped on NVIDIA display Handle(0xb8f66298)`) inside `CHAIN: reconnect pass over 42 PciIo handles` — never printed `CHAIN: reconnect pass done` and never reached `StartImage enter`.

### 系统内验证 / In-OS verification

#### Run 1 (48 SM + SS + Quadro, no ReBAR)
- Windows 10 22H2 booted normally on 3840×2160 display; Device Manager `Status: OK`, `ConfigManagerErrorCode: 0`, PCIe Gen3 x16, idle 28 °C / 12.98 W.
- **`ssdiag 0.9.14` (`03-ssdiag-after-48sm-unlocked-sanitized.txt`)**:
  - `VERDICT [turing]: UNLOCKED (override values live)`
  - `CANARY: intact + SS live`
  - `[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT=0x00000000`
  - `QUADRO 0x00409654=0x03900888`, `READOUT_0=0x000003c0 [smooth=QUADRO poly=QUADRO twosided=QUADRO tfq=ON ttu=ON]`
  - `[PASS] PLM gates (7/8 OPEN, 1 UNREADABLE XP3G_PLM0=0xbadf1100, 0 CLOSED)`
  - `TOPO CHECK: GR/PTOP/ring/status GPC counts and GR-unit/status TPC counts consistent`
  - `GR_GPC_WINDOW`: `GPC0..GPC5` all `tpc=4`, `POWER_GPC=1`, `ENABLE_GPC=1`, `GR_UNIT_TPC sum=24 MATCH`
  - `[PASS] TPC reverse shadow: active_tpcs=24 active_sms=48 (EN_SW_OVERRIDE=0x00000001)` — all 24 cells `[ ON]`, 0 cuts
  - `BAR1 aperture=256 MiB` (ReBAR not armed in Run 1)
- **CUDA Driver API (`nvcuda.dll`, same boot)**: `CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT = 48` (**3,072 CUDA cores**, up from `30` / 1,920 stock).
- **Short 3D load check (same boot)**: 2× 60s FurMark 2.10.2.0 1080p GL benchmarks (stock clocks + MSI Afterburner `+100 core / +500 mem`), max temp 51–53 °C, 0 visual artifacts, **0 `nvlddmkm` / 0 WHEA events** in System Event Log.

#### Run 2 (with `rebar = auto` + `rebar_realloc = best-effort`)
- Did not reach Windows (hung in UEFI `CHAIN: reconnect pass`). Full power-off and boot recovered cleanly to stock 30 SM / 256 MiB BAR1 (`ConfigManagerErrorCode: 0`).

### 原始证据 / Raw evidence

All four logs below are sanitized (only disk GUIDs, MBR signatures, NTFS volume labels, and boot-volume raw `dp=` hex tail redacted; all GPU/PCI/register/topology lines untouched):

| File | Description | SHA-256 |
|---|---|---|
| `01-ssdiag-before-30sm-sanitized.txt` | Cold baseline (`ssdiag 0.9.14`, 30/48 SM, 0 DEF / 0 CP) | `84be9c69d473b789512ea104ade915ed5db753a6efcf7cc60521f8b4947705f7` |
| `02-loader-run1-48sm-success-sanitized.log` | Run 1 EFI log (`v2.3.0-rc7`, 30→48 SM + SS + Quadro full green) | `9db1f1975691a90c1d78e8d5b326c725f0d7fc1280b11380ac28ec7c3fa26cf2` |
| `03-ssdiag-after-48sm-unlocked-sanitized.txt` | Run 1 same-boot in-OS `ssdiag 0.9.14` (`48/48 SM`, `UNLOCKED`) | `3349fb252b4a87ff0e88a530781455da180258b5f400bf9d212e212241c3d14c` |
| `04-loader-run2-rebar-reconnect-hang-sanitized.log` | Run 2 EFI log (`rebar = auto` + `rebar_realloc = best-effort`, hangs at `CHAIN: reconnect pass`) | `e35cf7390075822ff9b0fa2d933621bee3c6ae250cb4294b2f5f3e5993acf2f2` |

**Attached raw logs:**

[01-ssdiag-before-30sm-sanitized.txt](https://github.com/user-attachments/files/37056420/01-ssdiag-before-30sm-sanitized.txt)
[02-loader-run1-48sm-success-sanitized.log](https://github.com/user-attachments/files/37056417/02-loader-run1-48sm-success-sanitized.log)
[03-ssdiag-after-48sm-unlocked-sanitized.txt](https://github.com/user-attachments/files/37056418/03-ssdiag-after-48sm-unlocked-sanitized.txt)
[04-loader-run2-rebar-reconnect-hang-sanitized.log](https://github.com/user-attachments/files/37056419/04-loader-run2-rebar-reconnect-hang-sanitized.log)

### 性能对比 / Performance comparison

- **Matched stock vs unlocked A/B benchmark:** **Not verified** (no locked 30 SM baseline captured on the same benchmark; no cuBLAS/WMMA Tensor GEMM A/B run yet).
- **Post-unlock-only stability/telemetry runs (same boot as Run 1 `ssdiag`):**
  - FurMark 2.10.2.0 `FurMark (GL)` `1920x1080` 60s, stock clocks (160 W PL): **6,363 pts (105 FPS)**, max 51 °C, `1366–1546 MHz`, max power **138 W (86% TDP)** — https://www.gpumagick.com/scores/3600873
  - FurMark 2.10.2.0 `FurMark (GL)` `1920x1080` 60s, MSI Afterburner `+100 MHz core / +500 MHz mem` (160 W PL): **6,529 pts (108 FPS)**, max 53 °C, `1366–1486 MHz`, max power **149 W (93% TDP)** — https://www.gpumagick.com/scores/3600897
  - Observation: heavy clock throttling (`1366–1546 MHz`) at `138 W` (below 160 W TDP) and `51 °C` aligns with #201's TU104 `1e89` NVVDD OCP current limit behavior.

### 限制条件与相关记录 / Limitations and related reports

- **Untested / not verified:**
  - No CUDA `%smid` (`0..47`) per-SM execution or numerical accuracy verification (FP32/FP16/WMMA) yet.
  - No matched locked-vs-unlocked gaming or Tensor GEMM A/B benchmark.
  - No long-duration soak test (>15 min OCCT/CUDA) yet.
  - S3 / S4 sleep/hibernate behavior not tested.
  - Internal FAT32 partition boot is a non-official community form (worked directly as MSI `UEFI OS` entry).
- **Hypothesis on Run 2 `CHAIN: reconnect pass` hang (unverified hypothesis, separated from log facts):**
  - **Log facts:** Run 1 without ReBAR completed `CHAIN: reconnect pass` cleanly; Run 2 added `rebar = auto` + `rebar_realloc = best-effort`, ran `GPU-SBR` (which disconnected sibling `26:00.2` NVIDIA USB-C xHCI and restored BARs on `26:00.0` only), expanded the parent prefetch window to `[0xa00000000..0x7ff20fffff]`, and then hung inside `CHAIN: reconnect pass` immediately after skipping `26:00.0`.
  - **Hypothesis:** reconnecting the SBR-reset sibling `26:00.2` xHCI controller (or the 472 GiB expanded bridge window at `0xa00000000` on B450) caused the MSI UEFI `ConnectController` pass during `CHAIN` to hang.
- **Related issues:**
  - #415 (first TU104 RTX 2060 `10de:1e89` whole-GPC0 unlock, 30→44 SM with 2 DEF)
  - #201 (TU104 RTX 2060 `10de:1e89` NVVDD OCP current limit telemetry)
  - #421 (same MSI B450M MORTAR MAX motherboard)
  - #411 (GPU-SBR sibling VirtualLink xHCI handling)
  - #388 (`ACE-BOOT` causing `ssdiag` `StartService win32 31`)
