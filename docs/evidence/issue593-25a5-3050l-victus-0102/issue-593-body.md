### 工具版本 / Tool version

v2.3.0-rc7

### GPU 与平台 / GPU and platform

First complete hardware verification for GA107M PCI ID `10de:25a5` (NVIDIA GeForce RTX 3050 Laptop GPU, 4 GB, 75 W max TGP, SUBSYS `88EC103C`, VBIOS `94.07.3a.00.88`, `PMC_BOOT_0=0xb77000a1`, 8/10 TPC = 16/20 SM) on an HP Victus 16-e0xxx (`HP 88EC`, Ryzen 5 5600H + AMD Radeon Graphics `1002:1638` hybrid/MUXless). With `EnableRuntimePowerManagement=0` (`tools\disable-rtd3.ps1`), official `v2.3.0-rc7` completed the full EFI chain, retained `VERDICT [ampere]: UNLOCKED` + `CANARY: intact` + Quadro `0x300` in Windows 10, and lifted FP16/BF16/TF32 (FP32-accumulate) Tensor throughput by 2.01x (2.00x per clock) with all three unclamped controls flat (1.004x–1.011x).

```text
===== ssdiag inventory v0.8.24 (read-only; no admin, no driver) =====
OS:      Windows 10 21H2 build 19044.7725
CPU:     AMD Ryzen 5 5600H with Radeon Graphics          (family 25 model 0x50 stepping 0, 6 cores / 12 threads)
BOARD:   HP Victus by HP Laptop 16-e0xxx (board: HP 88EC)
BIOS:    F.27 (05/07/2026)
CHASSIS: laptop/portable (SMBIOS chassis type 10)
RAM: 32094 MiB physical, 2 SMBIOS slots
RAM SLOT: Bottom - Slot 1 (left) 16384 MiB @ 3200 MT/s (Unknown HKED4162DAA1G4MB1)
RAM SLOT: Bottom - Slot 2 (right) 16384 MiB @ 3200 MT/s (Unknown CDG-NBD425600/16G)
DISK: #0 HS-SSD-E1000 1024G - 953.8 GiB
PART: disk 0 @ 1 MiB size 50 MiB (no letter) FAT32 free 29 MiB / 46 MiB
PART: disk 0 @ 51 MiB size 200.0 GiB C: NTFS free 119.7 GiB / 200.0 GiB
PART: disk 0 @ 200.0 GiB size 753.7 GiB D: NTFS "Dosyalar" free 236.4 GiB / 753.7 GiB
PCI DEV: AMD Audio CoProcessor (1022:15e2)
PCI DEV: AMD PSP 10.0 Device (1022:15df)
PCI DEV: AMD Radeon(TM) Graphics (1002:1638)
PCI DEV: AMD SMBus (1022:790b)
PCI DEV: Genesys Logic PCIE card reader device (17a0:9750)
PCI DEV: High Definition Audio Bus (1002:1637)
PCI DEV: High Definition Audio Denetleyicisi (1022:15e3)
PCI DEV: High Definition Audio Denetleyicisi (10de:2291)
PCI DEV: NVIDIA GeForce RTX 3050 Laptop GPU (10de:25a5)
PCI DEV: PCI Express Kök Bağlantı Noktası (1022:1633)
PCI DEV: PCI Express Kök Bağlantı Noktası (1022:1634)
PCI DEV: PCI Express Kök Bağlantı Noktası (1022:1635)
PCI DEV: PCI standart ISA köprüsü (1022:790e)
PCI DEV: PCI standart ana bilgisayar CPU köprüsü (1022:1630)
PCI DEV: PCI standart ana bilgisayar CPU köprüsü (1022:1632)
PCI DEV: PCI standart ana bilgisayar CPU köprüsü (1022:166a)
PCI DEV: PCI standart ana bilgisayar CPU köprüsü (1022:166b)
PCI DEV: PCI standart ana bilgisayar CPU köprüsü (1022:166c)
PCI DEV: PCI standart ana bilgisayar CPU köprüsü (1022:166d)
PCI DEV: PCI standart ana bilgisayar CPU köprüsü (1022:166e)
PCI DEV: PCI standart ana bilgisayar CPU köprüsü (1022:166f)
PCI DEV: PCI standart ana bilgisayar CPU köprüsü (1022:1670)
PCI DEV: PCI standart ana bilgisayar CPU köprüsü (1022:1671)
PCI DEV: Realtek Gaming GbE Family Controller (10ec:8168)
PCI DEV: Realtek RTL8852AE WiFi 6 802.11ax PCIe Adapter (10ec:8852)
PCI DEV: Standart NVM Express Denetleyicisi (126f:2263)
PCI DEV: USB xHCI Uyumlu Ana Bilgisayar Denetleyicisi (1022:1639)
GPU 1: NVIDIA GeForce RTX 3050 Laptop GPU
GPU 1 PCI: 10de:25a5 SUBSYS 88EC103C BDF 01:00.0
GPU 1 family: ga10x (Ampere GA103/104/106/107) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 94.07.3a.00.88 (nvapi)
GPU 1 driver: 32.0.16.2124 (621.24), dated 11-7-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = 0 (suppressed) - the driver will not park this card; the unlock-retaining shape (#254/#266)
===== end inventory =====
PLATFORM: vulnerable-driver blocklist = unknown (value absent - the Windows default applies)
PLATFORM: core isolation (HVCI)       = unknown (value absent - the Windows default applies)
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = OFF
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI may still say 2; fail-closed below)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
USB4: neither Usb4HostRouter nor Usb4DeviceRouter is installed here
```

### 操作过程 / Procedure

1. Stock locked baseline (Boot 0, normal Windows boot, RTD3 default):
   - Captured read-only `ssdiag 0.8.24` (`VERDICT [ampere]: NOT_UNLOCKED`, `FEAT_PLM=0xffffff8f`, `SS0=0x66303147`, `SS1=0x5`, `READOUT_1=0x00400080`) and same-boot 6-path CUDA PTX microbenchmark baseline.
2. Stick preparation & RTD3 suppression:
   - Extracted official `nv-uefi-unlocker-v2.3.0-rc7.zip` and ran:
     `.\make-usbroot.ps1 -NoMarkerPrompt -InstallTo "E:\"`
     (localhost auto-detected `10de:25a5 -> ga102`, badge-mode local DriverStore `32.0.16.2124`, generated `v67-ga102-four-plm.bin`, zero markers / unarmed default, no `tx.ini`).
   - Applied `.\tools\disable-rtd3.ps1` elevated (`EnableRuntimePowerManagement = 0` under `{4d36e968-e325-11ce-bfc1-08002be10318}\0000`, read-back verified).
3. Unlocked run (Boot 1, AC power attached):
   - Windows restart -> Booted from USB Drive -> pressed `Enter` at the 30 s confirmation screen -> automatic chain-load into Windows.
   - Archived `E:\loader.log` immediately, ran elevated `ssdiag-x86_64-windows-0.9.14-fix492-522.exe`, and re-ran the identical 6-path CUDA PTX benchmark in the same unlocked boot.

### EFI 执行结果 / EFI execution result

Full chain green on `10de:25a5 @ 0000:01:00.0` (`v2.3.0-rc7`, `v67-ga102-four-plm.bin` 64,000 B `fnv1a32=0x0fe485ba`):

- Detach: Both GOP handles resided on the AMD iGPU (`on_target=false`) and were left untouched (`console stays alive`).
- Scrubber: `SCRUB: SEC2 fired but handoff stuck at 1` -> tolerated timeout (`proceeding without it (community chain shape)`, same as #70/#188).
- FWSEC: Read 1 MiB PROM (`0xaa55`), `imem=0xe200 dmem=0x800 ucode=9 fuse_ver=2`, staged `frts=0xffe00000` -> `FWSEC: WPR2 low=0xffe000 high=0xffee00` -> `FWSEC: WPR2 verified`.
- Booter & PLM flip: `BRIDGE-BME` verified (`00:01.1` `1022:1633` `command=0x0007`), SEC2 fired (`meta=0x21f000`), `wait_plm: first-read FEAT_PLM=0xffffffff` (claim guard vouched closed at entry; payload out-ran first verdict read) -> `TX: execution verified`.
- Selectors & Quadro: `SELECTOR RESULT: SS0=0x88888888 SS1=0x8` (was `0x64303147` / `0x5`); `QUADRO 0x823808=0x03900888 (was 0x00000280) READOUT_0 0x823814=0x00000233->0x00000300`; `TX: stock signature restored`.
- FLR & Canary: PCIe FLR triggered and restored -> `POST-FLR: verified (selectors survive AON)` (`ss0=0x88888888 ss1=0x8`, `QUADRO ovr=0x03900888 readout0=0x00000300`, `WPR2=0x1ffffe00/0x0`, `PMCSR=D0`); `CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok`.
- Handoff & Chainload: `native-GOP rebuild skipped - the target had no GOP child at detach`; `POST-GOP` & `HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`; asset cache freed (`68` memory-map descriptors, largest block `2686 MiB`) -> chained `Boot0000` `\EFI\Microsoft\Boot\bootmgfw.efi`.

### 系统内验证 / In-OS verification

Windows 10 booted normally; Device Manager reports `OK / CM_PROB_NONE` on both `NVIDIA GeForce RTX 3050 Laptop GPU` (`10de:25a5`, driver `621.24` LEGACY) and `AMD Radeon(TM) Graphics` (`1002:1638`).

Same-boot `ssdiag 0.9.14-fix492-522` read-backs (compared against Boot 0 locked `ssdiag 0.8.24` baseline):
- Verdict: `VERDICT [ampere]: UNLOCKED (override values live)` (Boot 0: `NOT_UNLOCKED`)
- Canary: `CANARY_A/B = 0x0164c0de/0x0165cafe -> intact` (`CANARY: intact + SS live - no reset, nothing rewrote the state after handoff`)
- FEAT cluster (`0x823xxx`):
  - `FEAT_OVR_PLM (0x00823804)`: `0xffffff8f` (closed) -> `0xffffffff (OPEN)`
  - `SS0 (0x0082381c)`: `0x66303147` -> `0x88888888 [0* 0* 0* 0* 0* 0* 0* 0*]`
  - `SS1 (0x00823820)`: `0x00000005` -> `0x00000008 [0*]`
  - `READOUT_1 (0x00823818)`: `0x00400080` -> `0x00000000 [full speed]`
  - `QUADRO (0x00823808)`: `0x00000280` -> `0x03900888`; `READOUT_0 (0x00823814)`: `0x00000233` -> `0x00000300 (QUADRO)`
- Power / Rail: Card `PMCSR = D0 (0x0008)`, root port `00:01.1` (`1022:1633`) `PMCSR = D0 (0x0000) -> rail intact`, `RTD3 policy = 0 (suppressed)`.
- Die / TPC matrix (`ssdiag 0.9.14` read-only scan): GA107 (`PMC_BOOT_0=0xb77000a1`, die `0xb77`), `STATUS=[0x21, 0x21]`, `OPT=[0x01, 0x01]`, `DEFECTIVE=[0, 0]`, `RECONF=[0, 0]` -> `8/10 TPC active = 16/20 SM` (`GPC0.TPC0` and `GPC1.TPC0` `[OFF]`, `SECURE_FUSE_RESENSE_DIS=1`); native `BAR1 = 4096 MiB` (`size_idx 12`).

### 原始证据 / Raw evidence

Attached:
1. [loader-25a5-unlock.log](https://github.com/user-attachments/files/37084445/loader-25a5-unlock.log) (`v2.3.0-rc7` UEFI stage log)
2. [ssdiag-25a5-post-unlock.txt](https://github.com/user-attachments/files/37084448/ssdiag-25a5-post-unlock.txt) (unlocked in-OS `ssdiag 0.9.14-fix492-522` output)
3. [ssdiag-25a5-locked-baseline.txt](https://github.com/user-attachments/files/37084450/ssdiag-25a5-locked-baseline.txt) (stock locked `ssdiag 0.8.24` baseline)
4. [compat-profile-25a5-unlocked.json](https://github.com/user-attachments/files/37084451/compat-profile-25a5-unlocked.json) (`tools/collect_compat.py` JSON generated from `loader-25a5-unlock.log` + `ssdiag-25a5-post-unlock.txt`)

### 性能对比 / Performance comparison

Cross-boot matched A/B (Boot 0 stock locked vs Boot 1 unlocked, each paired with a same-boot `ssdiag` register verdict).
Workload: CUDA Driver API (`nvcuda.dll`) JIT-compiled `sm_80` PTX register-resident instruction-rate benchmark (`128` warps across 16 SMs, `20000` loop iterations x `32` `mma.sync` ops/iter/warp or `64` `fma.rn.f32` ops/iter/thread, 3 warmups + median of 9 CUDA-event-timed launches, concurrent `nvidia-smi` SM clock/power sampling):

| Path | Locked (1950 MHz) | Unlocked (1957 MHz) | Raw Ratio | Per-Clock Ratio | % of Silicon Max |
| --- | --- | --- | --- | --- | --- |
| **FP16 (FP32-acc)** `mma.m16n8k16.f32.f16.f16.f32` | 15.81 TFLOPS (`506.8/1024`) | **31.78 TFLOPS** (`1014.8/1024`) | **2.010x** | **2.002x** | 49.5% -> **99.1%** |
| **BF16 (FP32-acc)** `mma.m16n8k16.f32.bf16.bf16.f32` | 15.79 TFLOPS (`506.2/1024`) | **31.79 TFLOPS** (`1015.2/1024`) | **2.013x** | **2.006x** | 49.4% -> **99.1%** |
| **TF32 (FP32-acc)** `mma.m16n8k8.f32.tf32.tf32.f32` | 7.91 TFLOPS (`253.5/512`) | **15.89 TFLOPS** (`507.6/512`) | **2.009x** | **2.002x** | 49.5% -> **99.1%** |
| **FP16 (FP16-acc)** [control] `f16.f16.f16.f16` | 31.41 TFLOPS (`1006.6/1024`) | 31.73 TFLOPS (`1013.2/1024`) | 1.010x | 1.007x | 98.3% -> 98.9% |
| **INT8 (INT32-acc)** [control] `s32.s8.s8.s32` | 62.88 TOPS (`2015.5/2048`) | 63.57 TOPS (`2030.3/2048`) | 1.011x | 1.007x | 98.4% -> 99.1% |
| **FP32 SIMT FFMA** [control] `fma.rn.f32` | 7.25 TFLOPS (`232.3/256`) | 7.28 TFLOPS (`232.5/256`) | 1.004x | 1.001x | 90.7% -> 90.8% |

Same-boot `FP16(FP32-acc) / FP16(FP16-acc)` ratio moved from **`0.504x`** (locked) to **`1.002x`** (unlocked).

### 限制条件与相关记录 / Limitations and related reports

What this report adds:
- First complete hardware verification (`✅`: EFI full chain + dual-state in-OS `ssdiag` + `CANARY: intact` + paired 6-path Tensor/SIMT A/B) for PCI ID **`10de:25a5`** (RTX 3050 Laptop GPU 4 GB, VBIOS `94.07.3a.00.88`, SUBSYS `88EC103C`), expanding GA107 (`#device-14`) coverage alongside `25a2`, `25ac`, `25e2`, `25a0`, and `25e0`.
- Shows that on an AMD hybrid/MUXless **HP Victus 16-e0xxx** (`HP 88EC`, Ryzen 5 5600H + Radeon `1002:1638`, root port `00:01.1` `1022:1633`), setting `EnableRuntimePowerManagement = 0` (`tools\disable-rtd3.ps1`) retains the unlock into Windows with `CANARY: intact` and both endpoints in `D0` (contrasting with #37's Intel HP Victus 16 `25a2` run where default RTD3 parked the root port in `D3` and cleared the canary).

Limitations / not yet verified:
- `EnableRuntimePowerManagement = 0` was applied prior to the first unlocked boot (no unlocked boot with RTD3 left at default was run on this unit, so single-variable RTD3 causality on `HP 88EC` was not isolated separately).
- Benchmarks above are register-resident PTX issue-rate measurements (~35–39 W); large-matrix cuBLAS GEMM under the 75 W TGP ceiling, S3/S4 sleep/hibernate behavior, battery-boot behavior, and long-duration soak were not tested.
- Single machine, single unlocked boot (`n=1`).

Related issues:
- #37 (HP Victus 16 with GA107M `10de:25a2` — hybrid-only RTD3/D3cold row-1 loss characterization)
- #236 (`10de:25a2` RTX 3050 Laptop 4 GB 75 W full unlock closure)
- #266 & #383 (`10de:25a2` on AMD Ryzen 5000 + Radeon `1002:1638` hybrid laptops with `EnableRuntimePowerManagement=0`; #383 shares Ryzen 5 5600H + `PMC_BOOT_0=0xb77000a1` + `STATUS=[0x21, 0x21]` 16/20 SM + driver `621.24`)
- #409 (HP Victus 16 AMD root-port `00:01.1` topology context)