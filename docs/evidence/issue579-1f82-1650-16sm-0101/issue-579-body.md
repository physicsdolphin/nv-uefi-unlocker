

### 工具版本 / Tool version

nv-uefi-unlocker-v2.3.0-rc7

### GPU 与平台 / GPU and platform

### System & GPU
- **GPU:** NVIDIA GeForce GTX 1650 (ASUS) — **TU117-A1**
- **Device ID:** `10DE 1F82 - 1043 86BA`
- **VBIOS:** `90.17.1C.00.CC`
- **VRAM:** 4096 MB GDDR5 (Micron), 128-bit
- **CPU:** AMD Ryzen 5 2600
- **Motherboard:** ASUS AM4 [допишите модель платы, если знаете]
- **BIOS:** Pure UEFI, Launch CSM = Disabled, Secure Boot OS Type = Other OS

- **Tool build:** `nv-uefi-unlocker v2.3.0-rc7` (`bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder`, 2,017,280 B)
- **Registry:** `EnableGpuFirmware = 1`






### 操作过程 / Procedure

TU117

### EFI 执行结果 / EFI execution result

### Working `tx.ini`
```ini
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
reconnect = off
tpc_unlock = all-off
gpc_unlock = all-off

### 系统内验证 / In-OS verification

- **OS:** Windows 10 x64, GPT SSD, Driver 32.0.15.6094 (560.94)

### 原始证据 / Raw evidence

[loader.log](https://github.com/user-attachments/files/37079777/loader.log)

### 性能对比 / Performance comparison

_No response_

### 限制条件与相关记录 / Limitations and related reports

_No response_

<img width="1113" height="682" alt="Screenshot_1" src="https://github.com/user-attachments/assets/6cd2963a-74a4-4ff6-b04c-53f2b28a3e06" />
