# Issue #516: [Report] RTX 2060 6GB 1f08 + Gigabyte H510M H: rc6 tpc_unlock=all-off, 30 -> 36 SM (full TU106)

- Author: @NSadykov
- Created: 2026-12-31T14:43:19Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/516
- State: OPEN
- Labels: `documentation`, `report`, `TU10X`, `desktop`
- Archived: 2027-01-01

## Original body

### 工具版本 / Tool version

v2.3.0-rc6 (official release, no local changes); ssdiag 0.9.14

### GPU 与平台 / GPU and platform

GPU: NVIDIA GeForce RTX 2060 6 GB, 10de:1f08 rev A1, SUBSYS 12FD10DE, TU106 (PMC_BOOT_0=0x166000a1)
VBIOS: 90.06.30.00.75
CPU / board: Intel Core i3-10100F (no iGPU), Gigabyte H510M H, BIOS F18 (06/07/2023)
RAM: 2 x 8 GB DDR4-2666
OS: Windows 11 26H2 build 26300.10253
Driver: 621.47 (32.0.16.2147), GSP mode (EnableGpuFirmware=1), GSP firmware 620.85.01
RTD3: disabled (EnableRuntimePowerManagement=0)
Display: single GPU
Boot: UEFI, CSM not detected, Secure Boot OFF
ReBAR: not used (card has no 0x15 capability, BAR1 stays at 256 MiB)

### 操作过程 / Procedure

Ran enable-turing-unlock.ps1 and disable-rtd3.ps1, restarted, turned Secure Boot off.
Built the stick with make-usbroot.ps1 (family 20 / tu10x) and copied usbroot to a FAT32 USB stick.
Run A: no tx.ini, one-time boot menu, confirmed with Space. SS unlock only.
Run B: tx.ini with tpc_unlock = all-off, confirmed with Space. SS + TPC unlock.
Run C: same as B plus i_know_what_i_am_doing = 5, unattended countdown. The attached logs are from this run.

### EFI 执行结果 / EFI execution result

TPC-EDIT: RESULT OK - active TPC 15 -> 18, SM 30 -> 36
STATUS before [0x1,0x1,0x1], after [0x0,0x0,0x0]; DEFECTIVE and DISABLE_CP all 0 before and after
All 8 PLM gates 0xffffffff
HANDOFF-OUT: plm=0xffffffff ss0=0x88888888 ss1=0x00000008, canary intact, tu10x:unlock=true
FINAL: transaction complete

### 系统内验证 / In-OS verification

Windows boots normally in all three runs.

Stock topology: 15/18 TPC = 30/36 SM. The three cuts were GPC0.TPC0, GPC1.TPC0 and GPC2.TPC0, all [OFF], no [DEF].
Run A: UNLOCKED, canary intact, 30/36 SM.
Runs B and C: UNLOCKED, canary intact, 18/18 TPC = 36/36 SM, 0 cuts left.
After run B, PyTorch reports multi_processor_count = 36.

### 原始证据 / Raw evidence

Attached: loader.log and ssdiag.txt from run C. Disk and partition lines were removed from ssdiag.txt

[ssdiag.txt](https://github.com/user-attachments/files/37056066/ssdiag.txt)

[loader.log](https://github.com/user-attachments/files/37056067/loader.log)

### 性能对比 / Performance comparison

PyTorch 2.14.1+cu130, FP16 a @ b, 4096 x 4096, 10 warm-up + 200 timed iterations:

<img width="698" height="177" alt="image" src="https://github.com/user-attachments/assets/aafc967a-9697-4fe0-94d2-b1bbcb6ee48a" />

Stability after run B: 5 minutes of FP16 GEMM load with a repeated FP32 2048 x 2048 GEMM compared bit for bit against its first result: 411 checks, 0 mismatches. In the first ~105 s the card drew about 147-156 W at 1350-1440 MHz and reached 74.2 C, still rising slowly.

### 限制条件与相关记录 / Limitations and related reports

One reported benchmark run per state, taken across different boots, clocks not matched.
The stock result was taken with Secure Boot still on; the driver mode (legacy or GSP) at that moment was not recorded.
Peak temperature for the full 5 minutes was not recorded.
Not tested: games, FP32 throughput, long soak, S3, S4.
