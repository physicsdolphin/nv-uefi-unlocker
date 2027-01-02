# [Report] GTX 1650 TU106 `1f0a` desktop — full 14→36 SM / 896→2304 CUDA, with loader.log + ssdiag UNLOCKED + clpeak A/B

## Summary
Clean full-die core unlock on a TU106-based GTX 1650 (`10de:1f0a`) desktop: **14→36 SM (7→18 TPC, 3/3 GPC), 896→2304 CUDA**. EFI chain completed with two-pass FLR, chained back to Windows, and in-OS `ssdiag` reports `VERDICT [turing]: UNLOCKED`. Same-backend clpeak A/B (Vulkan) shows FP32 2.54→6.43 TFLOPS (~2.5x).

This adds to the `1f0a` precedent in #449 and supplies the raw evidence that #569 (same SKU, 36 SM) was missing: full `loader.log`, in-OS `ssdiag` readback, and a matched before/after benchmark.

## Tool version
- Release **v2.3.0-rc8** (pre-release).
- `BOOTX64.EFI` SHA-256 `cac3d08f2389c835d1129c3dbf61b3acbfccf23f5ec08973bc87dd77bf32ceac`.
- Maker bundle `nv-uefi-unlocker-v2.3.0-rc8.zip` SHA-256 `8db401af803b3cb2959b07609f132f9182cb1316f2fdf25b0fcd1a74f23aaf40`.
- GSP firmware source: BADGE (local DriverStore 621.40 / 32.0.16.2140), pin waived.

## GPU and platform
- **GPU:** NVIDIA GeForce GTX 1650, `10de:1f0a` (TU106), SUBSYS `145C10DE`, BDF 01:00.0, 4 GB, VBIOS `90.06.6f.00.14`.
- **CPU / board:** AMD Ryzen 5 5600G, ASUS PRIME A520M-E, BIOS 2806 (2022-10-27).
- **RAM:** 16 GB (2x8 GB @ 3200 MT/s).
- **OS / driver:** Windows 11 26H2 build 26300.10251, NVIDIA 621.40 (32.0.16.2140), **EnableGpuFirmware=1 (GSP mode)**.
- **Display / topology:** single dGPU (no iGPU output in use), desktop.
- **Boot / firmware:** UEFI USB (FAT32), **Secure Boot OFF**, CSM not detected (pure UEFI), ReBAR not enabled. Fast Startup disabled.

## Procedure
1. `make-usbroot.ps1 -Family tu10x -Out G:\ -BootEfi BOOTX64.EFI.2.3.0-rc8 -NoInstallPrompt -NoMarkerPrompt` (GSP gate passed).
2. Added `\tx.ini` to the stick root:
   ```
   gpc_unlock = all-off
   tpc_unlock = all-off
   i_know_what_i_am_doing = 5
   ```
3. Booted the stick from the one-time boot menu; 5 s armed countdown auto-ran; chained back to Windows.

## EFI execution result (from loader.log)
- `TPC-EDIT: DIE TU106 ... 3 GPC x 6 TPC = 18 TPC / 36 SM full-die`
- `TPC-EDIT: STATUS before=[0x3f,0x15,0x5,...] after=[0x0,...] active_tpcs=7->18 active_sms=14->36`
- `GPC-LEVEL DISABLE before=0x1 after=0x0` (GPC0 whole row revived), `resolved_unlock=[0x3f,0x15,0x5,...]`
- `TU10X-PASS2: POST-PASS2 FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008`
- `GPC-FLR: two-pass whole-GPC commit complete (active GPCs=3 verified after FLR)`
- `FINAL: transaction complete`; `HANDOFF-OUT ... tu10x:unlock=true`; `CHAIN-BOUNDARY: StartImage enter`.

## In-OS verification (ssdiag 0.9.16, elevated)
- `VERDICT [turing]: UNLOCKED (override values live)`
- `[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT=0x00000000`
- `GR_UNIT_TPC sum=18 (readable 3/3 GPCs)  STATUS_OPT_TPC_GPC active=18/18 (MATCH)`
- All 3 GPCs `[ON]` across 6 TPC each = **18/18 TPC = 36/36 SM**.
- Windows booted normally, display fine, no Code 43/12. GSP mode (EnableGpuFirmware=1) required (legacy stack raises Code 43 on this SKU, consistent with #449).

## Performance (clpeak 3.1.1, Vulkan backend, same machine, stock vs unlocked)
| Metric | Stock (14 SM) | Unlocked (36 SM) | Gain |
|---|---|---|---|
| Compute units | 14 | 36 | +157% |
| FP32 | 2.54 TFLOPS | 6.43 TFLOPS | +153% |
| FP16 | 4.46 TFLOPS | 10.9 TFLOPS | +144% |
| FP64 | 69.8 GFLOPS | 177 GFLOPS | +154% |
| Mixed fp16+fp32 | 2.25 TFLOPS | 5.60 TFLOPS | +149% |

Matched conditions: same card, same driver, same clpeak build/backend, stock 90 W power limit, no manual overclock. (Intermediate run with the default stick — FEAT/SS only, no tx.ini — gave 14 SM / FP32 3.59 TFLOPS, for reference.)

## Raw evidence
Full logs: https://gist.github.com/stinxts/37681f2114c36beace09b108586fead7 (`loader.log`, `ssdiag-redacted.txt`, `clpeak-before.txt`, `clpeak-after.txt`, `compat-profile.json`; disk/partition/RAM identifiers redacted from the ssdiag inventory).

<details><summary>loader.log — key lines</summary>

```
TPC-EDIT: DIE TU106 (die_id=0x166 PMC_BOOT_0=0x166000a1) 3 GPC x 6 TPC = 18 TPC / 36 SM full-die
TPC-EDIT: STATUS before=[0x3f,0x15,0x5,0x0,0x0,0x0,0x0] after=[0x0,...] active_tpcs=7->18 active_sms=14->36
TPC-EDIT: GPC-LEVEL DISABLE before=0x1 after=0x0  (GPC0 whole row revived)
TU10X-PASS2: POST-PASS2 FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008
GPC-FLR: two-pass whole-GPC commit complete (active GPCs=3 verified after FLR)
FINAL: transaction complete
HANDOFF-OUT ... tu10x:unlock=true
CHAIN-BOUNDARY: StartImage enter
```
</details>

<details><summary>ssdiag — verdict</summary>

```
[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT=0x00000000
GR_UNIT_TPC sum=18 (readable 3/3 GPCs)  STATUS_OPT_TPC_GPC active=18/18 (MATCH)
GPC0/GPC1/GPC2 all [ON] -> total 18/18 TPC = 36/36 SM
VERDICT [turing]: UNLOCKED (override values live)
```
</details>

## Notes / not tested
- Volatile as designed: resets on full power-off, replayed per boot.
- S3/S4 sleep not tested (avoided, per docs).
- No long gaming/stability soak yet; 4 GB VRAM / 128-bit bus unchanged.
