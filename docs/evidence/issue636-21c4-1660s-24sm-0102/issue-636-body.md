### 工具版本 / Tool version

v2.3.0-rc7 (official release, no source modifications)

### GPU 与平台 / GPU and platform

- GPU: Gigabyte GeForce GTX 1660 SUPER 6GB
- GPU Chip: TU116 A1
- PCI Device ID: 10DE:21C4
- Subsystem ID: 1458:4013
- VRAM: 6GB GDDR6 Hynix, 192-bit
- VBIOS: 90.16.4F.00.5F
- CPU: AMD Ryzen 5 5500 (6C/12T)
- Motherboard: Gigabyte A520M K V2
- Motherboard BIOS: FA (08/08/2023)
- RAM: 16GB (2x8GB) HyperX DDR4 3200 MT/s
- OS: Windows 11 26H2 (Build 26300.10251)
- NVIDIA Driver: 621.47
- GSP Firmware: Legacy mode (EnableGpuFirmware unset)
- Secure Boot: Disabled
- CSM: Present
- Resizable BAR: Disabled
- PCIe: 3.0 x16
- Display: Single discrete GPU, no integrated graphics
- Power Limit: 150W (125W default)
- Installation: FAT32 USB flash drive, UEFI boot

### 操作过程 / Procedure

1. Downloaded the official v2.3.0-rc7 release.
2. Ran make-usbroot.ps1 on the target machine.
3. Automatically detected TU11x (10DE:21C4).
4. Copied the generated usbroot contents to a FAT32 USB drive.
5. Created tx.ini with the following configuration:

tpc_unlock = all-off

6. Booted via UEFI USB (Partition 1) using the F12 boot menu.
7. Confirmed the transaction by pressing Space.
8. Successfully booted into Windows 11.

No GSP registry modifications.
No automatic execution markers.
No VBIOS modifications.
No additional unlock settings.

### EFI 执行结果 / EFI execution result

Successful TPC unlock confirmed by loader.log.

GPU: TU116 A1
Physical topology: 3 GPC x 4 TPC
Unlocked block: GPC0.TPC0

TPC-EDIT: RESULT OK - active TPC 11 -> 12, SM 22 -> 24

POST-FLR: verified (clean FLR + TU11X-GEN3 fuse shadows active, Gen3 capability present; four PLM gates kept open)

FINAL: transaction complete, all DMA released, bridge BME restored

Successfully handed off to Windows Boot Manager.

### 系统内验证 / In-OS verification

Windows 11 successfully booted with the NVIDIA driver working normally.

Confirmed using GPU-Z 2.72.0 and CUDA Driver API.

| Parameter | Before | After |
|-----------|--------|-------|
| CUDA cores | 1408 | 1536 |
| SM | 22 | 24 |
| TPC | 11 | 12 |
| TMUs | 88 | 96 |
| Texture Fillrate | 161.0 GTexel/s | 175.7 GTexel/s |

CUDA Driver API independently confirmed 24 active SMs.
No Code 43 observed.
Display output working normally.
ReBAR remains disabled.
Post-unlock ssdiag verification was not performed.

### 原始证据 / Raw evidence

### Before unlock — 1408 CUDA cores

<img width="383" height="540" alt="GPU-Z-before" src="https://github.com/user-attachments/assets/62fd6764-0364-4eb5-b6a3-0f796995b5e1" />

### After unlock — 1536 CUDA cores

<img width="388" height="536" alt="GPU-Z-after" src="https://github.com/user-attachments/assets/b0cd117e-5ddd-49e8-a057-006e0cfae215" />

### Diagnostic logs

- Complete loader.log with private identifiers redacted.
- Selected pre-unlock ssdiag 0.8.24 diagnostic output.

[loader-redacted.txt](https://github.com/user-attachments/files/37090242/loader-redacted.txt)

[ssdiag-before-excerpt.txt](https://github.com/user-attachments/files/37090243/ssdiag-before-excerpt.txt)

### 性能对比 / Performance comparison

Successfully tested Far Cry 4 after unlocking.

GPU utilization: 100%
GPU clock: 1890 MHz
Memory clock: 1750 MHz
Board power draw: 147.5 W
Power limit: 150 W (125 W default)

Theoretical shader count increase: +9.09%.

No controlled before/after FPS benchmarks have been performed yet.

### 限制条件与相关记录 / Limitations and related reports

This report confirms a successful full TPC unlock on a Gigabyte GTX 1660 SUPER (TU116, 10DE:21C4) under Windows 11 with the Legacy driver configuration.

No EnableGpuFirmware registry modification was required despite the warning displayed by make-usbroot.ps1.

Long-term stability, sleep/resume behavior and controlled gaming benchmarks have not been verified yet.

Elevated GPU temperatures were already present before unlocking.

Thank you for this amazing project!
Greetings from the Russian-speaking community!
