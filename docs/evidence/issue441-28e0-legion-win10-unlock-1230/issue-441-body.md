### 工具版本 / Tool version

v2.3.0-rc6 (release archive + local ad102 firmware extraction via make-usbroot.ps1; ssdiag v0.9.13)

### GPU 与平台 / GPU and platform

===== ssdiag inventory v0.9.13 (read-only; no admin, no driver) =====
OS:      Windows 10 22H2 build 19045.6466
CPU:     AMD Ryzen 7 7745HX with Radeon Graphics         (family 25 model 0x61 stepping 2, 8 cores / 16 threads)
BOARD:   LENOVO 82WM (board: LENOVO LNVNB161216)
BIOS:    LPCN27WW (03/30/2023)
CHASSIS: laptop/portable (SMBIOS chassis type 10)
RAM: 32449 MiB physical, 2 SMBIOS slots
RAM SLOT: DIMM 0 16384 MiB @ 5200 MT/s (Samsung M425R2GA3BB0-CWMOD)
RAM SLOT: DIMM 0 16384 MiB @ 5200 MT/s (Samsung M425R2GA3BB0-CWMOD)
DISK: #0 SAMSUNG MZVL21T0HCLR-00BL2 - 953.8 GiB  GUID=870f7af8-7aa5-4ce4-ae6d-8345dd5eadd7
DISK: #1 WDC WDS100T2B0C-00PXH0 - 931.5 GiB  GUID=1ebb1383-af1a-4d71-ba78-3607f30d8143
DISK: #2 ZHITAI S C001 XT 2000GB SCSI Disk Device - 1863.0 GiB  GUID=8af6c48c-2855-4a7e-9a76-26a724237faf
DISK: #3 SanDisk Cruzer Glide 3.0 USB Device - 29.8 GiB  GUID=c15350bd-c66c-4937-9fbc-009cbc200d86
PART: disk 0 @ 1 MiB size 260 MiB (no letter) FAT32 "SYSTEM_DRV" free 192 MiB / 256 MiB  part1 GUID=baf9bff8-dae8-4c69-ae8e-543c8216fa96
PART: disk 0 @ 277 MiB size 200.0 GiB C: NTFS free 19.7 GiB / 200.0 GiB  part3 GUID=2a8dc97b-393f-44bc-9511-6328b1357b1a
PART: disk 0 @ 200.2 GiB size 751.6 GiB D: NTFS "Data" free 449.6 GiB / 751.6 GiB  part4 GUID=8bf28029-ccee-4b23-9906-9a54b8a2036c
PART: disk 0 @ 951.9 GiB size 1.9 GiB (no letter) NTFS "WINRE_DRV" free 1.0 GiB / 1.9 GiB  part5 GUID=47ee8b98-8455-4a51-9247-b1ddb6a3fe21
PART: disk 1 @ 16 MiB size 931.4 GiB E: NTFS "Base" free 354.4 GiB / 931.4 GiB  part2 GUID=188a97b9-9ea1-4b5d-9b2e-210cdf0aae29
PART: disk 2 @ 1 MiB size 1863.0 GiB F: NTFS "SteamLib" free 188.1 GiB / 1863.0 GiB  part1 GUID=d5d93d3c-3691-458a-b943-defb3ab2df6c
PART: disk 3 @ 1 MiB size 29.8 GiB G: FAT32 "新加卷" free 29.7 GiB / 29.7 GiB  part1 GUID=72d71509-0c8d-42c5-88bb-372bbcc7d477
PCI DEV: AMD Audio CoProcessor (1022:15e2)
PCI DEV: AMD PSP 11.0 Device (1022:1649)
PCI DEV: AMD SMBus (1022:790b)
PCI DEV: High Definition Audio 控制器 (1022:15e3)
PCI DEV: High Definition Audio 控制器 (10de:22be)
PCI DEV: NVIDIA GeForce RTX 4060 Laptop GPU (10de:28e0)
PCI DEV: PCI Express 根端口 (1022:14db)
PCI DEV: PCI Express 根端口 (1022:14dd)
PCI DEV: PCI 标准 ISA 桥 (1022:790e)
PCI DEV: PCI 标准主机 CPU 桥 (1022:14d8)
PCI DEV: PCI 标准主机 CPU 桥 (1022:14da)
PCI DEV: PCI 标准主机 CPU 桥 (1022:14e0)
PCI DEV: PCI 标准主机 CPU 桥 (1022:14e1)
PCI DEV: PCI 标准主机 CPU 桥 (1022:14e2)
PCI DEV: PCI 标准主机 CPU 桥 (1022:14e3)
PCI DEV: PCI 标准主机 CPU 桥 (1022:14e4)
PCI DEV: PCI 标准主机 CPU 桥 (1022:14e5)
PCI DEV: PCI 标准主机 CPU 桥 (1022:14e6)
PCI DEV: PCI 标准主机 CPU 桥 (1022:14e7)
PCI DEV: PCI 设备 (1022:14de)
PCI DEV: RZ616 Wi-Fi 6E 160MHz (14c3:0616)
PCI DEV: Realtek PCIe GbE Family Controller (10ec:8168)
PCI DEV: 标准 NVM Express 控制器 (144d:a80a)
PCI DEV: 标准 NVM Express 控制器 (15b7:5009)
PCI DEV: 符合 USB xHCI 的主机控制器 (1022:15b6)
PCI DEV: 符合 USB xHCI 的主机控制器 (1022:15b7)
PCI DEV: 符合 USB xHCI 的主机控制器 (1022:15b8)
GPU 1: NVIDIA GeForce RTX 4060 Laptop GPU
GPU 1 PCI: 10de:28e0 SUBSYS 3C5117AA BDF 01:00.0
GPU 1 family: ad10x (Ada) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 95.07.18.00.e0 (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3; caps=0x00000019
===== end inventory =====
PLATFORM: vulnerable-driver blocklist = unknown (value absent - the Windows default applies)
PLATFORM: core isolation (HVCI)       = unknown (value absent - the Windows default applies)
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = OFF
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI may still say 2; fail-closed below)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
NOTE: a signed kernel driver is installed for the duration of the probe; SCM logs
      a driver install (event 7045) and managed/EDR machines may alert on it.
USB4: neither Usb4HostRouter nor Usb4DeviceRouter is installed here
ADVISORY: laptop chassis - the volatile unlock can drop on sleep/RTD3/MUX events; note the display mode (hybrid vs dGPU-direct) when reporting (FAQ: losing the unlock)
inventory complete - read-only, nothing was loaded or written
posting this block? review it and redact anything you consider personal first

### 操作过程 / Procedure

- **Preparation command**: Extracted `nv-uefi-unlocker-v2.3.0-rc6.zip` to a single-partition FAT32 USB flash drive. Since the default release archive omits Ada assets (`booter_load_ad102.bin`), moved the build files into a subfolder (`G:\work`) on the USB drive and ran:
  ```powershell
  .\make-usbroot.ps1 -Family ad102 -OutDir G:\
  ```
  Extracted and SHA-256 verified `booter_load_ad102.bin`, `fwimage_ad102.bin`, `fwsignature_ad102.bin`, `gsp_boot_ad102.bin`, `gsp_boot_desc_ad102.bin`, `scrubber_ad10x.bin`, and `v67-ad102-four-plm.bin` from local driver store (`621.47`), then copied `usbroot\*` to the USB volume root.
- **Family & Transaction mode**: `ad102` (`10de:28e0` mapped to `ad102` family); standard TX write build (`claim->gfw->fwsec->booter->selectors->flr`).
- **Markers**: Selected `\tx.ini` layout during `make-usbroot.ps1` setup; interactive confirmation used (no armed auto-run marker).
- **Boot procedure**: Cold rebooted into UEFI boot menu, selected `UEFI: USB Device`, pressed `Space` at the `PRESS SPACE or ENTER to CONTINUE` prompt, and chainloaded Windows Boot Manager (`bootmgfw.efi`). Safely unplugged the USB drive after reaching the Windows 10 desktop.


### EFI 执行结果 / EFI execution result

- **Completed stages**: `TX` detected target `1/1: 10de:28e0` (`family 'ad102'`), verified all `ad102` assets at volume root, executed `claim -> gfw -> fwsec -> booter -> selectors -> flr`, and chainloaded Windows 10 cleanly with no errors or display disconnects.
- **In-OS read-backs (`ssdiag` post-boot)**:
  - `VERDICT [ada]: UNLOCKED (override values live)`
  - `[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 READOUT_1=0x00000000`
  - `[PASS] TPC scan: active=12/12 TPC = 24/24 SM (AD107)`
  - `[PASS] ReBAR: BAR1 base=0x3ffa00000000 aperture=8192 MiB live_idx=13 (0xbc0=0x00000d01 cap_idx=13/13)`


### 系统内验证 / In-OS verification

- **OS boot & display**: Booted normally into Windows 10 desktop with internal/external display active; NVIDIA Driver `621.47` loaded cleanly without Code 12 or Code 43 errors.
- **`ssdiag` verification**: Executed elevated `ssdiag-x86_64-windows-0.9.13.exe` before and after USB boot; state transitioned from `VERDICT [ada]: NOT_UNLOCKED` to `VERDICT [ada]: UNLOCKED (override values live)`. (Full text dump attached in Raw evidence below.)


### 原始证据 / Raw evidence

- **Attached files**:
  - `loader.log` (from the successful unlock boot on the FAT32 USB root; paths/personal info redacted)
  - `ssdiag.txt` (generated via elevated `ssdiag-x86_64-windows-0.9.13.exe > ssdiag.txt` in the same unlocked session)

[loader.log](https://github.com/user-attachments/files/37001172/loader.log)

[ssdiag.txt](https://github.com/user-attachments/files/37001247/ssdiag.txt)

### 性能对比 / Performance comparison

All measurements and read-backs were performed on the same cold-boot session with AC power connected, Performance mode active, and dGPU-only output enabled.

#### 1) Synthetic Tensor GEMM Benchmark (`PyTorch 2.14.0+cu130`, CUDA 13.0, `N=8192`, `200 iters` with `torch.cuda.synchronize()`)

| Precision | Stock (`NOT_UNLOCKED`) | Unlocked (`UNLOCKED`) | Speedup / Improvement |
| :--- | :--- | :--- | :--- |
| **FP16 (`torch.float16`)** | `31.59 TFLOPS` (`6.961s`) | **`56.48 TFLOPS`** (`3.893s`) | **+78.8%** (`1.79x`) |
| **BF16 (`torch.bfloat16`)** | `32.70 TFLOPS` (`6.724s`) | **`57.40 TFLOPS`** (`3.831s`) | **+75.5%** (`1.76x`) |

#### 2) Real-World Workload: 3D-Attention Video Diffusion (`kukkiri` `0.19.9` / `kiyo-ltx-v1.2`, 2-min 1080p @ 29.97fps clip, 3,763 frames, 56 LTX passes)

| Pipeline Stage | Stock (`NOT_UNLOCKED`) | Unlocked (`UNLOCKED`) | Time Saved | Speedup |
| :--- | :--- | :--- | :--- | :--- |
| **LTX Diffusion Inference (`ltx`)** | `739s` (avg `14.2s`/clip) | **`561s`** (avg `10.3s`/clip) | **`-178s`** | **+31.7%** (compute throughput +37.9%) |
| **End-to-End Total Runtime** | `877s` (`14m 37s`) | **`694s`** (`11m 34s`) | **`-183s` (`3m 03s`)** | **20.9% total time saved** |


### 限制条件与相关记录 / Limitations and related reports

- **What this report adds**:
  - Confirms `10de:28e0` (RTX 4060 Laptop) unlocks cleanly on **Windows 10 (19045)** with Driver `621.47` when Resizable BAR is active.
  - Provides both synthetic GEMM (`+78.8%` FP16 / `+75.5%` BF16) and real-world streaming video diffusion (`+31.7%` LTX pass speedup) benchmarks on the same unlocked boot.
- **Required settings & caveats**:
  - Must disable **Secure Boot** in BIOS and **Fast Startup** in Windows 10 power settings (otherwise hibernation/fast boot bypasses the pre-boot UEFI stage).
  - Requires **dGPU-only (MUX) mode** and disabled OS sleep/hibernation during idle or long workloads, as D3cold power-down resets the volatile override registers.
  - When running `make-usbroot.ps1` on Windows, it must be executed inside a subdirectory rather than directly from a drive root (`Split-Path $PSScriptRoot -Parent` evaluates to empty at root).
- **Unverified**: Local ESP installation (tested via removable FAT32 USB only) and sleep/resume persistence in MSHybrid mode. 
- - **Notes / Credits**:
  - The setup, troubleshooting (PowerShell 7 upgrade, extracting `ad102` assets via subdirectory, and benchmarking), and formatting of this hardware report were completed step-by-step with the assistance of Google Gemini.


补充：该过程是跟Gemini对话沟通逐步完成的，并且报告也是gemin帮忙生成的。

