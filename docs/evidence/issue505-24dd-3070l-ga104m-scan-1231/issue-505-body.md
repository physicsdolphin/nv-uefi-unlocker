# Issue #505: RTX 3070 Laptop GA104M (10de:249d) – TPC/SM Unlock Compatibility and Diagnostic Report

- Author: @Algis123-prog
- Created: 2026-12-31T12:12:36Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/505
- State: OPEN
- Labels: `documentation`, `report`, `ampere`, `mobile`
- Archived: 2027-01-01

## Original body

### 工具版本 / Tool version

ssdiag 0.8.24

### GPU 与平台 / GPU and platform

### GPU
- Model: NVIDIA GeForce RTX 3070 Laptop GPU
- GPU architecture: GA104M
- PCI Device ID: 10DE:249D
- Die: 0xB74
- VRAM: 8 GB
- Reported topology: 20/24 TPC active, 40/48 SM
- Disabled: 4 TPC / 8 SM
- Theoretical full configuration: 24 TPC / 48 SM / 6144 CUDA cores

### Platform
- Laptop: Gigabyte AERO 15 XC
- CPU: Intel Core i7-10870H
- Operating system: Windows 11
- GPU power limit: 140 W
- GPU modifications: No confirmed hardware modifications.

### Diagnostic observations
- SECURE_FUSE_RESENSE_DISABLE (0x821058): 1
- DSOV: 1
- RECONF: 0
- Four TPCs reported disabled by OPT/FUSE configuration.
- Previous diagnostic experiments with 6, 27 and 59 register writes did not change the active TPC count.
- No confirmed TPC/SM unlock.
- No additional CUDA cores detected.

The purpose of this report is to document GA104M compatibility and diagnostic findings, and to determine whether a safe, supported TPC/SM unlock method exists.

Unknown platform details have intentionally been omitted rather than guessed.

[RTX3070_24DD_diag.log](https://github.com/user-attachments/files/37051980/RTX3070_24DD_diag.log)
[ssdiag-dry-run.txt](https://github.com/user-attachments/files/37051979/ssdiag-dry-run.txt)
[ssdiag-0.9.14-inventory.txt](https://github.com/user-attachments/files/37051982/ssdiag-0.9.14-inventory.txt)
[ga104-fuserows.txt](https://github.com/user-attachments/files/37051978/ga104-fuserows.txt)
[RTX3070-full-log.txt](https://github.com/user-attachments/files/37051981/RTX3070-full-log.txt)

[loader.log](https://github.com/user-attachments/files/37051985/loader.log)

### 操作过程 / Procedure

Hardware: Gigabyte Aero 15 XC
GPU: NVIDIA GeForce RTX 3070 Laptop GPU
PCI ID: 10DE:24DD
GPU architecture: GA104, revision A1
VBIOS: 94.04.3F.00.C4
Subsystem: 1458:75C1
Driver: NVIDIA 621.47
Diagnostic tool: ssdiag 0.9.14

Procedure:
Performed a Windows-based read-only diagnostic using ssdiag --raw-io.
Selected GPU: 24dd.
Read 261 MMIO register offsets, including PTOP topology, TPC status, OPT, DEFECTIVE, DISABLE_CP, RECONF, OVR and FEAT registers.

No register writes were performed.
No fuse programming, IFF/RIR writes or unlock attempts were performed during this diagnostic run.

GPU-Z reports 5120 unified shaders.
Register analysis indicates 6 GPCs, 20 active TPCs and 40 active SMs.
TPC0 appears disabled in GPC0, GPC1, GPC2 and GPC3.
GPC4 and GPC5 report all four TPCs active.

### EFI 执行结果 / EFI execution result

Not applicable for this test.
No EFI unlock execution was performed.
This report contains Windows read-only MMIO diagnostic results only.

### 系统内验证 / In-OS verification

Windows 11 x64 boots normally. NVIDIA driver 621.47 loads successfully and the display works normally.

GPU-Z 2.72.0 detects:
GPU: NVIDIA GeForce RTX 3070 Laptop GPU
Architecture: GA104 A1
PCI ID: 10DE:24DD
VBIOS: 94.04.3F.00.C4
Shaders: 5120 Unified
CUDA: Enabled
Resizable BAR: Enabled

ssdiag 0.9.14 --raw-io completed successfully and read 261 MMIO offsets without a system freeze.

Read-only register analysis:
- 6 GPCs
- 20 active TPCs
- 40 active SMs
- TPC0 appears disabled in GPC0, GPC1, GPC2 and GPC3.
- GPC4 and GPC5 have all 4 TPCs active.

No EFI unlock execution was performed. EFI unlock result: Not verified.

### 原始证据 / Raw evidence

Evidence attached:
- ssdiag 0.9.14 read-only MMIO diagnostic log.
- GPU-Z screenshot showing the detected GPU and 5120 shaders.

No fuse programming or register writes were performed during this diagnostic test.
No successful TPC/SM unlock is claimed.

### 性能对比 / Performance comparison

none

### 限制条件与相关记录 / Limitations and related reports

Limitations:
- This report covers one GPU sample: Gigabyte RTX 3070 Laptop GPU, PCI ID 10DE:24DD, subsystem 1458:75C1, GA104 A1.
- The diagnostic was performed from Windows using ssdiag 0.9.14 --raw-io.
- Only 261 selected MMIO offsets were read. This was not a complete register or fuse-row dump.
- No EFI unlock procedure was executed.
- No fuse programming, IFF/RIR operations or register writes were performed.
- The exact reason for the four disabled TPCs has not been conclusively established.
- GPU-Z reports 5120 shaders, consistent with 40 active SMs.
- Results from other GA104M PCI IDs, including 10DE:249D and 10DE:24A0, should not be assumed to apply to this 10DE:24DD device.

Related report:
- Issue #492 discusses ssdiag full-dump freezes on some Ampere GPUs:
https://github.com/physicsdolphin/nv-uefi-unlocker/issues/492

What this report adds:
A read-only register sample for the GA104 A1 laptop GPU with PCI ID 10DE:24DD, showing 20 active TPCs (40 SMs) and four apparently disabled TPCs.
