# Issue #527: [Report] MSI RTX 4080 SUPRIM (10de:2704) + Gigabyte X870E AORUS PRO X3D ICE / Win10 22H2 — v2.3.0-rc7 internal FAT32 partition, SS+Quadro UNLOCKED, BF16 1.76x & Krea 2 LoRA training 1.45x

- Author: @tom63001
- Created: 2026-12-31T19:34:22Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/527
- State: OPEN
- Archived: 2027-01-01

## Original body

**Summary:** MSI GeForce RTX 4080 SUPRIM (`10de:2704`, `SUBSYS 1462:5110`, AD103, VBIOS `95.03.0e.40.cf`) on Gigabyte X870E AORUS PRO X3D ICE (BIOS `F4`) + Ryzen 9 9950X3D + Windows 10 22H2 (driver `617.42`, LEGACY mode) achieved a clean full-chain unlock via `v2.3.0-rc7` installed on an **internal 1 GiB FAT32 GPT data partition** mounted to `C:\nv-uefi-unlocker` (no drive letter) and launched via a `bcdedit /copy {bootmgr}` UEFI NVRAM entry on a dual-ESP system. Same-boot `ssdiag 0.9.14` confirms `VERDICT [ada]: UNLOCKED (override values live)`, `CANARY: intact + SS live`, and default-on Quadro override live (`0x823808=0x03900888`, `READOUT_0=0x300`). Matched 320 W stock-PL A/B benchmarks show `bench_v2.py` (`4096³` × 400): FP16 **1.71×**, BF16 **1.76×**, TF32 **1.52×**, FP32 control **0.91×**; `8192³` × 100 (320 W PL-bound): FP16 **1.53×**, BF16 **1.57×** (1.72× per-clock), TF32 **1.46×** (1.67× per-clock), FP32 control **0.93×**; real-world `ostris/ai-toolkit` Krea 2 Raw FP8 LoRA training (W8A16 BF16 GEMM, 75% layer offload, 320 W PL): **1.43–1.45×** (`5.84–5.90 s/it` → `4.07 s/it`).

### 工具版本 / Tool version

- Release: `v2.3.0-rc7` (official unmodified release binaries)
  - `BOOTX64.EFI` (`v2.3.0-rc7`, built `2026-12-30 17:47:17 +08:00`, SHA-256: `C1530CE3368BF8EAEED102B04A52AE08F01097D2F79943904AD3BBEED1AF3F47`)
  - `v67-ad102-four-plm.bin` (64000 bytes, `fnv1a32=0x88990799`, SHA-256: `4964B4902B139BCF289A951A611A19227A05D8FE7140B7F9125495288FC9A994`)
  - `ssdiag-x86_64-windows-0.9.14.exe`
  - `tools/bench/bench_v2.py` & `tools/collect_compat.py` from `main` (2026-12-31)
- Local changes: none.

### GPU 与平台 / GPU and platform

- GPU model / vendor: MSI GeForce RTX 4080 SUPRIM 16GB (stock, unmodified, VBIOS default PL 320 W / max PL 400 W; all A/B benchmarks below ran at stock 320 W PL)
- Display / graphics: Single dGPU display output (Ryzen 9950X3D iGPU `1002:13c0` present on bus `7a:00.0`, desktop/CUDA display on RTX 4080)
- Boot / firmware: Pure UEFI (`CSM` off), `ReBAR` enabled (`16384 MiB` live BAR1 aperture), `Secure Boot`: `ON` in Run 0 baseline, `OFF` for Run 1 & Run 2; BitLocker `OFF`.

<details>
<summary>ssdiag --inventory v0.9.14 (verbatim)</summary>

```text
===== ssdiag inventory v0.9.14 (read-only; no admin, no driver) =====
OS:      Windows 10 22H2 build 19045.5608
CPU:     AMD Ryzen 9 9950X3D 16-Core Processor           (family 26 model 0x44 stepping 0, 16 cores / 32 threads)
BOARD:   Gigabyte Technology Co., Ltd. X870E AORUS PRO X3D ICE (board: Gigabyte Technology Co., Ltd. X870E AORUS PRO X3D ICE)
BIOS:    F4 (11/07/2025)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 31762 MiB physical, 4 SMBIOS slots
RAM SLOT: DIMM 1 16384 MiB @ 4800 MT/s (Unknown KTB900D5U8/16GB4800)
RAM SLOT: DIMM 1 16384 MiB @ 4800 MT/s (Unknown KTB900D5U8/16GB4800)
RAM NOTE: SMBIOS slots total 2 MiB but OS reports 31762 MiB - firmware under-reports slot capacity; trust the OS total
DISK: #0 WDC WD20PURX-64P6ZY0 - 1863.0 GiB  MBR-SIG=b935d856
DISK: #1 ZHITAI TiPlus5000 1TB - 953.8 GiB  GUID=41d2d621-c1c9-4702-89a1-5b771104f072
DISK: #2 HS-SSD-C2000Pro 2048GB - 1907.7 GiB  MBR-SIG=4bdf6064
DISK: #3 Force MP510 - 447.1 GiB  GUID=3c033347-bbbd-483c-8a12-33129d1795a7
DISK: #4 ZHITAI TiPlus7100 2TB - 1907.7 GiB  GUID=01de10d9
PART: disk 1 @ 1 MiB size 512 MiB (no letter) FAT32 free 477 MiB / 504 MiB  part1 GUID=78785aec-bfd0-4e9d-adc4-3a12abd2254f
PART: disk 1 @ 529 MiB size 951.0 GiB C: NTFS "OS" free 458.4 GiB / 950.9 GiB  part3 GUID=02d99101-1e3b-4687-a85a-4b113bbb3620
PART: disk 1 @ 951.5 GiB size 1.0 GiB C:\nv-uefi-unlocker FAT32 "NVUNLOCK" free 992 MiB / 1020 MiB  part4 GUID=bbede19c-c5d8-4ab5-a947-12ce69b56cab
PART: disk 1 @ 952.5 GiB size 582 MiB (no letter) NTFS free 84 MiB / 581 MiB  part5 GUID=be97e447-d372-4e21-b7f4-a19d418b6ade
PART: disk 3 @ 530 MiB size 99 MiB (no letter) FAT32 free 68 MiB / 95 MiB  part1 GUID=553947d8-e3c0-4a85-afb6-50f14b69509b
GPU 1: NVIDIA GeForce RTX 4080
GPU 1 PCI: 10de:2704 SUBSYS 51101462 BDF 01:00.0
GPU 1 family: ad10x (Ada) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 95.03.0e.40.cf (nvapi)
GPU 1 driver: 32.0.16.1742 (617.42), dated 9-30-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed)
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3; caps=0x00000019
===== end inventory =====
```

</details>

### 操作过程 / Procedure

1. **Asset build (`v2.3.0-rc7`)**:
   - Command: `.\make-usbroot.ps1 -Family ad102 -NoInstallPrompt -NoMarkerPrompt`
   - Firmware route: `badge` (local DriverStore `nvmdi.inf_amd64_8de67f3813b9d47d`, DriverVer `09/30/2026, 32.0.16.1742`), 9 files / 27.6 MB, all SHA-256 verified.
2. **Internal FAT32 partition + UEFI entry**:
   - Shrunk `C:` on Disk 1 (GPT) by `1024 MiB`, created a new `Basic` FAT32 partition (`NVUNLOCK`, GUID `{bbede19c-c5d8-4ab5-a947-12ce69b56cab}`), copied `usbroot\*` to its root, created an independent NVRAM boot entry via `bcdedit /copy {bootmgr} /d "nv-uefi-unlocker"` pointing to that partition and `\EFI\BOOT\BOOTX64.EFI`, then removed the temporary drive letter and mounted the volume to `C:\nv-uefi-unlocker`. Original Windows ESP (Disk 1 Part 1, 512 MiB) untouched.
3. **Runs (kept separate)**:
   - **Run 0 (cold locked baseline, Secure Boot ON)**: Ran elevated `ssdiag 0.9.14` (`ssdiag_locked.txt`) and recorded locked Krea 2 Raw FP8 LoRA training (`steps 1–250`).
   - **Run 1 (`v2.3.0-rc7`, Secure Boot disabled in BIOS, no `tx.ini`)**: Booted `nv-uefi-unlocker`; hit `CONFIRM: 30s timeout - ABORT` (zero GPU writes), cleanly chainloaded Windows 10. Used this fresh-reboot idle state to capture clean locked baselines (`loader_locked_timeout.log`, `ssdiag_locked_sboff.txt`, `bench_locked_clean_4096.txt`, `bench_locked_clean_8192.txt`).
   - **Run 2 (`v2.3.0-rc7`, Secure Boot OFF, `\tx.ini` = `i_know_what_i_am_doing = 3`, default `quadro = on`)**: Plain Windows reboot into `nv-uefi-unlocker` (`Boot0001`), 3 s auto-run countdown elapsed → full unlock transaction → chainloaded Windows 10 (`Boot0002`). Same-boot `ssdiag 0.9.14`, `bench_v2.py` (`4096³` & `8192³`), `collect_compat.py`, and resumed Krea 2 Raw FP8 training (`steps 250–280` at stock 320 W PL).

### EFI 执行结果 / EFI execution result

- **Run 1 (`loader_locked_timeout.log`, 328 lines)**: Pure UEFI (`CSM not detected`), read-only `SAMPLE` clean (`13 ok / 0 badf`), `30s timeout - ABORT` (zero GPU writes), `CHAIN-BOOT` matched `[0] Boot0002` (`hd(part1,sig78785aec-bfd0-4e9d-adc4-3a12abd2254f)`) via `short-form HD identity match` without fallback, clean handoff to Windows.
- **Run 2 (`loader_unlocked.log`, 794 lines, total 6.1 s)**:
  - `CONFIRM: 3s armed countdown elapsed - PROCEED`
  - `TX: V67 present - unlock mode`, `v67-ad102-four-plm.bin` (`64000 bytes fnv1a32=0x88990799`)
  - `POST-BOOT: SEC2 MAILBOX0=0x67b00001 WPR2_HI=0x3ff6e00`
  - `POST-BOOT: Ada gates FEAT_PLM=0xffffffff XVE_PLM(0x88ff4)=0xffffffff RECONFIG_PLM(0x8200d8)=0xffffffff`
  - `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`
  - `SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01100280) READOUT_0 0x823814=0x00000233->0x00000300`
  - `POST-FLR: verified (selectors survive AON)` & `POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300`
  - `POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 CANARY=intact(0x0164c0de/0x0165cafe)` & `Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff`
  - `FINAL: transaction complete, all DMA released, bridge BME restored`
  - `CHAIN-BOOT: firmware resolve`: skipped `[0] Boot0001 (self)`, matched `[1] Boot0002` (Disk 1 active 512 MiB ESP) via `short-form HD identity match` (dual-ESP system with legacy Disk 3 99 MiB ESP at `[2] Boot0000`), `LoadImage ok` → `StartImage enter`.

### 系统内验证 / In-OS verification

- **Boot / display / driver**: Clean boot straight to Windows 10 desktop; NVIDIA driver `617.42` (LEGACY mode) healthy, zero Code 43 / TDR / display issues.
- **Run 0 (SB=ON locked baseline, `ssdiag_locked.txt`)**: Note that `pmxdrv.sys` loaded and unloaded cleanly even with `Secure Boot = ON` on Win10 22H2 `19045.5608` (`HVCI runtime = clear`, `SDEV = absent`). Verdict: `NOT_UNLOCKED`, `FEAT_PLM=0xffffff8f`, `SS0=0x41401177`, `SS1=0x00000007`, `READOUT_1=0x00410080`.
- **Run 1 (SB=OFF locked baseline, `ssdiag_locked_sboff.txt`)**: Identical stock locked registers; `VERDICT [ada]: NOT_UNLOCKED`.
- **Run 2 (same-boot unlocked, `ssdiag_unlocked.txt`)**:
  - `VERDICT [ada]: UNLOCKED (override values live)`
  - `CANARY_A/B = 0x0164c0de/0x0165cafe -> intact` (`CANARY: intact + SS live - no reset, nothing rewrote the state after handoff`)
  - `[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000`
  - `QUADRO 0x00823808=0x03900888 ... READOUT_0 0x00823814=0x00000300 (QUADRO)`
  - `[PASS] TPC scan: active=38/40 TPC = 76/80 SM` (`0 fuse/OFF`, `1 RECONF [GPC0.TPC0]`, `1 DEF [GPC5.TPC0]`; read-only scan only, OVR not attempted)
  - `[PASS] ReBAR: BAR1 base=0xf800000000 aperture=16384 MiB live_idx=14`
  - `driver service removed (remove-when-done)`

### 原始证据 / Raw evidence

Full unmodified raw logs (`loader_unlocked.log`, `loader_locked_timeout.log`, `ssdiag_unlocked.txt`, `ssdiag_locked_sboff.txt`, `ssdiag_locked.txt`, `compat-profile.json`, and all four `bench_v2.py` outputs) are archived verbatim in this public Gist (SHA-256 matches `compat-profile.json` sources):

- **Full Raw Evidence Gist**: https://gist.github.com/tom63001/b6bf1bbb996a0f34676874d4a43a23a7

<details>
<summary>Key loader_unlocked.log verdict & handoff lines (verbatim)</summary>

```text
[   4309ms] INFO : loader::tx_booter: POST-BOOT: FEAT_PLM=0xffffffff SS0=0x41401177 SS1=0x7
[   4309ms] INFO : loader::tx_booter: POST-BOOT: FACTORY FEAT_READOUT_1=0x00410080 (0 = full speed; badf5040 = PLM still closed)
[   4310ms] INFO : loader::tx_booter: POST-BOOT: SEC2 MAILBOX0=0x67b00001 WPR2_HI=0x3ff6e00
[   4312ms] INFO : loader::tx_booter: POST-BOOT: Ada gates FEAT_PLM=0xffffffff XVE_PLM(0x88ff4)=0xffffffff RECONFIG_PLM(0x8200d8)=0xffffffff
[   4313ms] INFO : loader::tx: SELECTOR RESULT: SS0=0x88888888 SS1=0x8
[   4313ms] INFO : loader::tx: SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01100280) READOUT_0 0x823814=0x00000233->0x00000300
[   4791ms] INFO : loader::tx_booter: POST-FLR: GFW halted the cores
[   4792ms] INFO : loader::tx_booter: POST-FLR: WPR2=0x1ffffe00/0x0
[   4804ms] INFO : loader::tx: POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300
[   4804ms] INFO : loader::tx: POST-FLR: verified (selectors survive AON)
[   5310ms] INFO : loader::tx_booter: POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe) (read-only, after the console rebuild)
[   5327ms] INFO : loader::tx_booter: POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff (gates intact after GOP reconnect)
[   5372ms] INFO : loader::tx: FINAL: transaction complete, all DMA released, bridge BME restored
[   5391ms] INFO : loader::tx: HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xbadf5040 ss0=0xbadf5040 ss1=0xbadf5040 readout=0xbadf5040 | tu10x:unlock=false ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
[   6036ms] INFO : loader::chainload: CHAIN-BOOT: firmware resolve: [0] Boot0001 is this boot (self) - skipped
[   6056ms] INFO : loader::chainload: CHAIN-BOOT: firmware resolve: [1] Boot0002 short-form HD identity match on Handle(0x7c1df918) (vol=hd(part1,sig78785aec-bfd0-4e9d-adc4-3a12abd2254f)) - not by path alignment
[   6071ms] INFO : loader::chainload: CHAIN-BOOT: firmware resolve: [1] Boot0002 -> '\EFI\MICROSOFT\BOOT\BOOTMGFW.EFI' on the firmware's volume - chaining its choice
[   6100ms] INFO : loader::chainload: CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
```

</details>

<details>
<summary>Key ssdiag_unlocked.txt summary lines (same boot, verbatim)</summary>

```text
CANARY_A/B (loader-written)  = 0x0164c0de/0x0165cafe -> intact
  0x823xxx amp/ada/gb  PLM       0x00823804= 0xffffffff (OPEN)
  0x823xxx amp/ada/gb  SS0       0x0082381c= 0x88888888 [0* 0* 0* 0* 0* 0* 0* 0*]
  0x823xxx amp/ada/gb  SS1       0x00823820= 0x00000008 [0*]
  0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00000000 [full speed]
  QUADRO 0x00823808=0x03900888 [request: smooth=QUADRO(ovr=ON) poly=QUADRO(ovr=ON) twosided=QUADRO(ovr=ON) tfq=ON(ovr=ON) ttu=ON(ovr=ON)]  READOUT_0 0x00823814=0x00000300 [smooth=QUADRO poly=QUADRO twosided=QUADRO tfq=ON ttu=ON] (QUADRO)
  [PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000
  verdict: 38/40 TPC active = 76/80 SM; 0 fuse/OFF, 1 RECONF, 1 DEF (protected)
  [PASS] TPC scan: active=38/40 TPC = 76/80 SM (AD103; 7 GPC (6/6/6/4/6/6/6 TPC/GPC) x 2 SM)
  [PASS] ReBAR: BAR1 base=0xf800000000 aperture=16384 MiB live_idx=14 (0xbc0=0x00000e01 cap_idx=14/14)
VERDICT [ada]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
driver service removed (remove-when-done)
```

</details>

### 性能对比 / Performance comparison

All A/B measurements below ran on the **same machine, same driver (`617.42`), same PyTorch (`2.13.0+cu130`, CUDA `13.0`), stock clocks, and matched stock 320 W power limit**. Locked `bench_v2.py` baselines were collected on Run 1 (clean fresh-boot `NOT_UNLOCKED`); unlocked `bench_v2.py` and training measurements belong to **the same boot as `ssdiag_unlocked.txt` (Run 2)**.

#### 1. `tools/bench/bench_v2.py` — `N=4096`, `iters=400`, `warmup=3`

| Precision | Locked (Run 1, clean boot) | Unlocked (Run 2, same-boot ssdiag PASS) | Ratio |
|---|---:|---:|---:|
| **FP16** | `1.35 ms` / 101.95 TFLOPS (2625/2820 MHz) | `0.79 ms` / **174.35 TFLOPS** (1462/2565 MHz) | **1.71× (+71.0%)** |
| **BF16** | `1.35 ms` / 102.14 TFLOPS (2827 MHz, 188 W) | `0.76 ms` / **180.15 TFLOPS** (2835 MHz, 146 W) | **1.76× (+76.4%)** |
| **TF32** | `2.67 ms` / 51.41 TFLOPS (2820 MHz, 250 W) | `1.76 ms` / **77.98 TFLOPS** (2670/2835 MHz, 194/267 W) | **1.52× (+51.7%)** |
| **FP32 (control)** | `4.00 ms` / 34.37 TFLOPS (2475/2820 MHz, 294/322 W) | `4.42 ms` / 31.11 TFLOPS (2595/2820 MHz, 268/320 W) | **0.91× (control)** |

#### 2. `tools/bench/bench_v2.py` — `N=8192`, `iters=100`, `warmup=3` (hits 320 W stock PL)

| Precision | Locked (Run 1, clean boot) | Unlocked (Run 2, same-boot ssdiag PASS) | Ratio (wall / per-clock) |
|---|---:|---:|---:|
| **FP16** | `10.50 ms` / 104.69 TFLOPS (2820 MHz, 160/268 W) | `6.86 ms` / **160.26 TFLOPS** (2535/2835 MHz, 104/220 W) | **1.53×** (1.70×/clk) |
| **BF16** | `11.00 ms` / 99.93 TFLOPS (2820 MHz, 224/268 W) | `7.01 ms` / **156.88 TFLOPS** (2580 MHz, 250 W) | **1.57×** (1.72×/clk) |
| **TF32** | `20.49 ms` / 53.65 TFLOPS (2820 MHz, 267/315 W) | `14.05 ms` / **78.23 TFLOPS** (2460/2565 MHz, 277/321 W) | **1.46×** (1.67×/clk) |
| **FP32 (control)** | `32.79 ms` / 33.53 TFLOPS (2355/2820 MHz, 320 W) | `35.14 ms` / 31.29 TFLOPS (2520/2835 MHz, 318/319 W) | **0.93× (control)** |

<details>
<summary>Raw bench_v2.py outputs (locked vs unlocked, verbatim)</summary>

```text
# Locked N=4096 (Run 1)
TAG=unlocked_rtx4080_suprim_4096   # (note: file tag before noticing 30s timeout; Run 1 was NOT_UNLOCKED per loader_locked_timeout.log & ssdiag_locked_sboff.txt)
at=2026-12-31 14:22:31
torch=2.13.0+cu130 cuda=13.0
dev=NVIDIA GeForce RTX 4080 cc=8.9 vram=15GB
N=4096 iters=400 warmup=3
fp16: median=1.35ms FP=101.95 TFLOPS clock_med=2625/2820MHz power_med=36/121W relerr=0.0005 ok=True
bf16: median=1.35ms FP=102.14 TFLOPS clock_med=2827/2835MHz power_med=188/213W relerr=0.0036 ok=True
tf32: median=2.67ms FP=51.41 TFLOPS clock_med=2820/2820MHz power_med=250/260W relerr=0.0146 ok=True
fp32: median=4.00ms FP=34.37 TFLOPS clock_med=2475/2820MHz power_med=294/322W relerr=0.0000 ok=True

# Unlocked N=4096 (Run 2)
TAG=unlocked_rtx4080_suprim_4096
at=2026-12-31 14:28:53
torch=2.13.0+cu130 cuda=13.0
dev=NVIDIA GeForce RTX 4080 cc=8.9 vram=15GB
N=4096 iters=400 warmup=3
fp16: median=0.79ms FP=174.35 TFLOPS clock_med=1462/2565MHz power_med=72/111W relerr=0.0005 ok=True
bf16: median=0.76ms FP=180.15 TFLOPS clock_med=2835/2835MHz power_med=146/146W relerr=0.0036 ok=True
tf32: median=1.76ms FP=77.98 TFLOPS clock_med=2670/2835MHz power_med=194/267W relerr=0.0146 ok=True
fp32: median=4.42ms FP=31.11 TFLOPS clock_med=2595/2820MHz power_med=268/320W relerr=0.0000 ok=True

# Locked N=8192 (Run 1)
at=2026-12-31 14:22:38
fp16: median=10.50ms FP=104.69 TFLOPS clock_med=2820/2835MHz power_med=160/268W relerr=0.0005 ok=True
bf16: median=11.00ms FP=99.93 TFLOPS clock_med=2820/2820MHz power_med=224/268W relerr=0.0037 ok=True
tf32: median=20.49ms FP=53.65 TFLOPS clock_med=2820/2820MHz power_med=267/315W relerr=0.0168 ok=True
fp32: median=32.79ms FP=33.53 TFLOPS clock_med=2355/2820MHz power_med=320/320W relerr=0.0000 ok=True

# Unlocked N=8192 (Run 2)
at=2026-12-31 14:29:00
fp16: median=6.86ms FP=160.26 TFLOPS clock_med=2535/2835MHz power_med=104/220W relerr=0.0005 ok=True
bf16: median=7.01ms FP=156.88 TFLOPS clock_med=2580/2580MHz power_med=250/250W relerr=0.0037 ok=True
tf32: median=14.05ms FP=78.23 TFLOPS clock_med=2460/2565MHz power_med=277/321W relerr=0.0168 ok=True
fp32: median=35.14ms FP=31.29 TFLOPS clock_med=2520/2835MHz power_med=318/319W relerr=0.0000 ok=True
```

</details>

#### 3. Real-world AI Training A/B (`ostris/ai-toolkit`, Krea 2 Raw FP8 12.9B DiT LoRA, W8A16 BF16·FP32acc GEMM)

- Same config (`batch_size=1`, rank 16, `adamw8bit`, `gradient_checkpointing=true`, `layer_offloading_transformer_percent=0.75`, cached latents/TE across `[512, 768, 1024]` 9:16 buckets, 320 W stock PL):
  - **Locked (Run 0)**: steps `0 → 30` in `2m 57s` (**5.90 s/it**); steps `0 → 250` in `24m 19s` (**5.84 s/it**, ~250 W / 63 °C).
  - **Unlocked (Run 2, same boot)**: resumed from step 250, steps `250 → 280` (30 steps) in `2m 02s` (**4.07 s/it**, 2805–2820 MHz, ~253–274 W / 50–58 °C).
  - **End-to-end training speedup**: **1.43–1.45× (+43–45%)** even with 75% PCIe layer offloading active.

### 限制条件与相关记录 / Limitations and related reports

- **What this report adds**:
  - New desktop AD103 `2704` (`SUBSYS 1462:5110`, MSI RTX 4080 SUPRIM) + **Gigabyte X870E AORUS PRO X3D ICE (BIOS F4)** + **Ryzen 9 9950X3D** + **Windows 10 22H2** + driver **617.42** full-chain `v2.3.0-rc7` datapoint (complementing earlier `2704` / X870E reports #53, #407, #503, #476, #525).
  - Verifies **internal 1 GiB FAT32 GPT data partition** mounted to a folder (`C:\nv-uefi-unlocker`, no drive letter) + `bcdedit /copy {bootmgr}` NVRAM boot entry on a **dual-ESP** box (clean `short-form HD identity match` to Disk 1 active ESP).
  - Additional SB-ON observation: in Run 0 (`Secure Boot = ON`, Win10 22H2 `19045.5608`, `HVCI runtime = clear`, `SDEV = absent`), `ssdiag 0.9.14`'s `pmxdrv.sys` loaded and read `0x823xxx` cleanly.
  - Provides both standardized `bench_v2.py` (`4096³` & `8192³`) and real-world 12.9B DiT diffusion LoRA training A/B data at matched 320 W PL.
- **Untested / not verified**:
  - `--ovr-race` on the 1 RECONF candidate (`GPC0.TPC0`): not attempted (read-only TPC scan only; `GPC5.TPC0` is `DEF`).
  - Quadro OpenGL workload benchmark: register read-back verified (`0x823808=0x03900888`, `READOUT_0=0x300`), OpenGL app benchmark not run.
  - S3 sleep / S4 hibernate persistence: not tested.
  - Secure Boot ON chainload (Route A/B): not tested (Secure Boot was disabled in BIOS for Run 1 & Run 2).
  - Note on Run 1 raw `bench_locked_clean_*.txt` header tag: the `TAG=` string inside those two files says `unlocked_rtx4080_suprim_*` only because the script ran before inspecting `loader_locked_timeout.log` (`30s timeout - ABORT`) and `ssdiag_locked_sboff.txt` (`VERDICT [ada]: NOT_UNLOCKED`); both files are proven locked-state baselines by their paired Run 1 logs in the Gist.

