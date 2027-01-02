### 工具版本 / Tool version

v2.3.0-rc7

### GPU 与平台 / GPU and platform

GPU	ASUS TUF Gaming GeForce GTX 1650 OC, TU106-A1, 4 GB GDDR6 (Micron)
PCI ID / Subsystem	`10de:1f0a` / `1043:879b`
VBIOS	`90.06.5E.00.74` (not flashed)
Motherboard	Gigabyte H310M H 2.0, BIOS F12
CPU / RAM	Intel Core i5-9400F (no iGPU) / 32 GB DDR4
OS	Windows 11 26H2, build 26300.10251
Driver	621.47 (32.0.16.2147)
No physical mods, no ReBAR changes. This is the only GPU in the system.


### 操作过程 / Procedure

Summary
`tpc_unlock = all-off` took my GTX 1650 (TU106) from 14 to 24 SM (896 → 1536 shaders).
With GSP firmware off, Windows ended in Code 43. With GSP firmware on, Windows booted and the card works in games.
Geekbench 7 GPU: +43.5% Vulkan, +41.4% CUDA.

Procedure
USB drive built with:
```powershell
make-usbroot.ps1 -Family tu10x -Tu10xPayload all-gates -Out .\usbroot -NoInstallPrompt
```
`tx.ini` (identical in both attempts):
```ini
tpc_unlock = all-off
```
`gpc_unlock` was not set.

### Attempt 1: GSP off → Code 43

- `nvidia-smi -q` reported `GSP Firmware Version : N/A`.
- The EFI transaction completed.
- Windows: low resolution, Code 43, `nvidia-smi` could not communicate with the driver.
- Reinstalling driver 621.47 did not help.
- A full power-off with AC disconnected (~60 s) restored the stock configuration (896 shaders).

### Enabling GSP

Ran `enable-turing-unlock.ps1` (sets `EnableGpuFirmware=1`), rebooted without the USB drive, and confirmed:

```text
GSP Firmware Version : 620.85.01
```

### Attempt 2: GSP on → working

Same USB drive and `tx.ini`. The EFI transaction completed, Windows booted normally, and the GPU has been used in games.

### EFI 执行结果 / EFI execution result

Excerpts from `loader.log` of attempt 1:
```text
TPC-EDIT: early validation ok - die TU106 (die_id=0x166 PMC_BOOT_0=0x166000a1)
FWSEC-TU10X: FWSEC result (kernel shape): MAILBOX0=0 MAILBOX1=0 scratch0e=0 frts_err=0
TPC-EDIT: ARMED for 10de:1f0a
TPC-EDIT: PLAN auto=all-off requested_unlock=[0x0,...] resolved_unlock=[0x0,0x15,0x5,...] changed=true
TPC-EDIT: STATUS before=[0x3f,0x15,0x5,...] after=[0x3f,0x0,0x0,...] active_tpcs=7->12 active_sms=14->24 STAT_GPC=0x39 after=0x39 PTOP_FS=0x3f after=0x3f
TPC-EDIT: SHADOWS restored=8 failed=0
TPC-EDIT: RESULT OK
SELECTOR RESULT: transaction complete
CHAIN-BOUNDARY: StartImage enter - control passes to OS loader

GPC0 stayed disabled (all six TPCs flagged defective/protected); the five eligible TPCs in GPC1 and GPC2 were enabled.

```

### 系统内验证 / In-OS verification

## In-OS verification (GPU-Z 2.72.0)

| Field | Stock | Unlocked |
|---|---:|---:|
| Shaders | 896 | 1536 |
| TMUs | 56 | 96 |
| Texture fillrate | 100.0 GTexel/s | 171.4 GTexel/s |
| ROPs | 32 | 32 |
| Pixel fillrate | 57.1 GPixel/s | 57.1 GPixel/s |
| Memory bandwidth | 192.0 GB/s | 192.0 GB/s |
| GPU / Boost / Memory clock | 1440 / 1785 / 1500 MHz | 1440 / 1785 / 1500 MHz |

GPU-Z lists default clocks of 1410 / 1755 MHz, so the same +30 MHz offset was present in both states.

GPU-Z showed the current PCIe link as x16 3.0 in the stock capture and x16 2.0 in the unlocked one. I have not checked the link speed under load.

### ssdiag 0.9.14 read-back (in-OS, GSP on)

```text
GPU 1 driver: 32.0.16.2147 (621.47); EnableGpuFirmware = 1 (GSP firmware mode)

  TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
GPC0  [DEF] [DEF] [DEF] [DEF] [DEF] [DEF]   0 TPC / 0 SM (GPC disabled)
GPC1  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
GPC2  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
total: 12/18 TPC active = 24/36 SM (TU106: 3 GPC x 6 TPC x 2 SM)
cuts: 0 fuse/OFF, 0 RECONF, 6 protected defect DEF

[FAIL] ReBAR: BAR1 aperture=256 MiB (no rebar requested)
VERDICT [turing]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff

```

All six TPCs in GPC0 are confirmed `[DEF]` (protected defect), not just disabled. GPC1 and GPC2 are fully active with no cuts. This matches GPU-Z's 1536 shaders (24 SM) and confirms the EFI read-back from the same session.
### 原始证据 / Raw evidence

[loader.log](https://github.com/user-attachments/files/37090192/loader.log)

**Before**
<img width="388" height="539" alt="Antes" src="https://github.com/user-attachments/assets/2efd902b-f749-4b4c-bf37-efbfc3b4a50e" />

**After**
<img width="388" height="539" alt="depois" src="https://github.com/user-attachments/assets/1ecb0adf-5475-4122-93a1-cebd2adec239" />

### 性能对比 / Performance comparison

### BeamNG.drive (2560×1080, High preset; informal observations)

| Maps | Observed gain after unlock |
|---|---|
| Light: Gridmap v2, ETK Driver Experience Center (no traffic) | more than 20 FPS |
| Heavier: West Coast, USA and North Cascades | only about 8–10 FPS |

These are informal in-game observations, not controlled benchmarks (no fixed route, frametimes or 1% lows).

My guess is that the 4 GB of VRAM becomes the limit on the heavier maps. I have not measured VRAM or CPU usage, so this is unconfirmed.

### Geekbench 7.1.2 GPU (one run per API and state)

| API | Stock | Unlocked | Change |
|---|---:|---:|---:|
| Vulkan | [37330](https://browser.geekbench.com/v7/gpu/569715) | [53584](https://browser.geekbench.com/v7/gpu/569754) | **+43.5%** |
| CUDA | [37172](https://browser.geekbench.com/v7/gpu/569698) | [52546](https://browser.geekbench.com/v7/gpu/569741) | **+41.4%** |

Click a score to open the result. All results: [Geekbench Browser profile](https://browser.geekbench.com/user/LucasLeal)

The shader count went up by 71.4%, so scaling is sublinear. Unchanged memory bandwidth and ROPs may be part of the reason, but I have not tested this.




### 限制条件与相关记录 / Limitations and related reports

The GSP result comes from one failed and one successful attempt. It strongly suggests GSP matters on this card, but it is not a repeated controlled test. The `ssdiag` read-back above confirms the unlocked state but was taken only once, after the successful run.
The log excerpts are from the failed (GSP off) attempt.
No long stress test; temperature, power draw, VRAM usage and clocks under load were not logged.
The unlock is not persistent: a full power cycle restored the stock configuration.

Related: #585, #449, #538
