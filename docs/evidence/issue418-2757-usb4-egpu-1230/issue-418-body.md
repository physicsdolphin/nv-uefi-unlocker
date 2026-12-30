### 工具版本 / Tool version

ssdiag 0.9.13 (from v2.3.0-rc6) & ssdiag 0.8.24 (from v2.2.1); loader v2.2.1 (no local modifications)

### 问题组件 / Affected component

Windows ssdiag

### 实际与预期行为 / Actual and expected behavior

实际 / Actual:
Follow-up to #244 and #265. On Windows 11 26H2 (build 26300.10251) with firmware ACPI SDEV table present, `ssdiag 0.9.13` (and `0.8.24`) refuses to deploy `pmxdrv.sys` even after VBS is genuinely turned off (`Win32_DeviceGuard.VirtualizationBasedSecurityStatus = 0`, `SecurityServicesConfigured = {0}`, `SecurityServicesRunning = {0}`, BIOS `SVM Mode = Disabled`). Because the kernel-readback registry value is absent (`None`), the fail-closed check (`SDEV present` + `registry VBS None` -> refuse) blocks legitimate runs without checking WMI `Win32_DeviceGuard`.

预期 / Expected:
When `sdev_present == Some(true)` and the registry VBS value is `None`, query WMI `root\Microsoft\Windows\DeviceGuard:Win32_DeviceGuard.VirtualizationBasedSecurityStatus` before failing closed:
- WMI `0` or `1` -> treat as VBS not running (pass)
- WMI `2` or WMI query failure -> keep fail-closed (refuse)

### 运行环境 / Environment

GPU 型号、PCI ID、显存、改卡情况 / GPU model, PCI ID, VRAM, modifications: NVIDIA GeForce RTX 4090 Laptop GPU (`10de:2757`, subsys `213d:1043`), stock, BDF `0000:63:00.0`
VBIOS: `95.03.2b.00.31`
CPU、主板或整机型号、BIOS: AMD Ryzen AI Max+ 395 w/ Radeon 8060S, ASUSTeK ROG Flow Z13 `GZ302EA`, BIOS `GZ302EA.311` (08/01/2025), 64 GiB RAM
OS、驱动版本: Windows 11 26H2 build `26300.10251`, NVIDIA driver `621.47` (`32.0.16.2147`, legacy mode / `EnableGpuFirmware` unset)
显示连接、混合输出、多卡或 eGPU: USB4 eGPU (`8086:5786` switch behind AMD `1022:158d` / `1022:158e` USB4 host router); `Usb4DeviceRouter Start = 4`, `Usb4HostRouter Start = 3`, RTD3 `EnableRuntimePowerManagement = 0`
启动方式、Secure Boot、CSM、ReBAR: Internal 507 MiB non-ESP FAT32 partition (`U:`), Secure Boot OFF, HVCI OFF, SystemGuard OFF, `EnableVirtualizationBasedSecurity = 0`, `hypervisorlaunchtype = off`, BIOS `SVM Mode = Disabled`

### 复现步骤 / Reproduction steps

1. Disable Secure Boot, HVCI, SystemGuard (`Enabled = 0`), `EnableVirtualizationBasedSecurity = 0`, `hypervisorlaunchtype = off`, and BIOS `SVM Mode = Disabled`.
2. Reboot and confirm via WMI that `Win32_DeviceGuard.VirtualizationBasedSecurityStatus = 0`, `SecurityServicesConfigured = {0}`, `SecurityServicesRunning = {0}`.
3. Run `ssdiag-x86_64-windows-0.9.13.exe` elevated (default read-only run; no flags). Also reproduced with `ssdiag-x86_64-windows-0.8.24.exe`.

最后完成的阶段 / Last completed phase: ssdiag platform preflight gate (refused before deploying pmxdrv.sys)
恢复后状态（如已知） / State after recovery, if known: N/A (no driver loaded, no crash)

### 原始日志与证据 / Raw logs and evidence

--- ssdiag 0.9.13 output (elevated) ---
PLATFORM: vulnerable-driver blocklist = ON
PLATFORM: core isolation (HVCI)       = OFF
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = OFF
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI may still say 2; fail-closed below)
PLATFORM: Secure Launch (SystemGuard)   = explicitly disabled
PLATFORM: SDEV table (ACPI)             = PRESENT - the documented secure-PCI trigger half
PLATFORM: the "secure PCI" tier is armed (SDEV table + VBS RUNNING, per the docs).
  ... The probe refuses before deploying anything ...

--- WMI verification (same boot, elevated PowerShell) ---
Get-CimInstance -ClassName Win32_DeviceGuard -Namespace root\Microsoft\Windows\DeviceGuard
VirtualizationBasedSecurityStatus : 0
SecurityServicesConfigured        : {0}
SecurityServicesRunning           : {0}

### 系统侧诊断 / In-OS diagnostics

_No response_

### 已尝试措施与相关记录 / Attempts and related reports

Related issues: #244, #265, #267.
This adds the inverse case of #244/#265 on Windows 11 26H2 build `26300.10251` where the registry VBS value is absent (`None`) AND WMI actually reports `0` (not `2`) after disabling SVM in BIOS:
- Run 1 (HVCI ON, SystemGuard ON): `VirtualizationBasedSecurityStatus = 2`, `SecurityServicesRunning = {3, 4}` -> refused (expected).
- Run 2 (HVCI OFF, SystemGuard OFF, `EnableVirtualizationBasedSecurity = 0`): `VirtualizationBasedSecurityStatus = 2`, `SecurityServicesRunning = {0}` -> refused (expected).
- Run 3 (`hypervisorlaunchtype = off` + BIOS `SVM Mode = Disabled`): `VirtualizationBasedSecurityStatus = 0`, `SecurityServicesRunning = {0}` -> still refused (false positive due to missing WMI fallback).

Note: The `v2.2.1` UEFI unlock itself succeeded cleanly from `U:` (`SS0=0x88888888`, `SS1=0x8`, `FEAT_PLM=0xffffffff`, `CANARY=intact`) and survived into Windows with `Usb4DeviceRouter=4` + `RTD3=0`. Matched 4096^3 GEMM (`cli-stressor-cuda-rs`):
- FP16: 78.41 -> 123.41 TFLOPS (1.57x, peak 144.60)
- BF16: 80.30 -> 146.66 TFLOPS (1.83x)
- TF32: 36.84 -> 67.20 TFLOPS (1.82x)
- FP32 (control): 22.78 -> 22.14 TFLOPS (0.97x)
- `val_fail = 0` across all precisions.
