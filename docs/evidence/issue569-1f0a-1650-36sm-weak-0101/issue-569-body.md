### 工具版本 / Tool version

v2.3.0-rc7

### GPU 与平台 / GPU and platform

GPU model, PCI ID, VRAM, modifications: Gigabyte GeForce GTX 1650 Windforce OC 4G GDDR6 (TU106-A1), PCI ID 10DE:1F0A, Subvendor 1458:4126, 4 GB GDDR6 (Hynix, 128-bit), no hardware mods
VBIOS: 90.06.6F.00.6F
CPU, board or system model, BIOS: Intel Core i5-12400F, ASUS motherboard (unknown exact board/BIOS version)
OS, driver version: Windows 11 64-bit, NVIDIA Driver 621.47 (32.0.16.2147, EnableGpuFirmware=1)
Display connections, hybrid graphics, multiple GPUs or eGPU: Single discrete GPU (no iGPU), direct display output
Boot entry method, Secure Boot, CSM, ReBAR: UEFI boot from FAT32 USB stick (auto-boot via i_know_what_i_am_doing.txt + chain_boot), Secure Boot Disabled, CSM Disabled, Resizable BAR Disabled


### 操作过程 / Procedure

- GPU family / target: Turing (TU106), full 36/36 SM unlock (14 -> 36 SMs, 896 -> 2304 shaders)
- Transaction mode & markers: relock = true, unattended auto-boot enabled via i_know_what_i_am_doing.txt marker file
- Working tx.ini:
  relock = true
  chain_boot = 0005
  chain_part_guid = 8a3ee353-c94f-b847-9dda-d4c12f6b0767
- Boot procedure: Set FAT32 USB stick as Boot Option 1 in ASUS UEFI BIOS -> EFI loader executes automatically without prompt -> chain-boots into Windows 11 NVMe EFI entry (EnableGpuFirmware=1 set in Windows Registry).


### EFI 执行结果 / EFI execution result

EFI loader completed all pre-boot stages cleanly with zero errors and automatically chain-booted into Windows 11. Exact pre-boot register read-back log was not saved before hiding the USB drive letter, but full 36/36 SM floor-sweeping unlock was directly confirmed inside Windows via GPU-Z read-back (2304 shaders, 144 TMUs, RT/Tensor enabled) across cold boots and restarts.


### 系统内验证 / In-OS verification

- OS boot & display state: Boots cleanly into Windows 11 with normal display output and zero driver errors (no Code 12 / Code 43) on NVIDIA Driver 621.47 (EnableGpuFirmware=1).
- GPU-Z verification: Confirmed full 36/36 SM unlock — 2304 Unified shaders (up from 896), 144 TMUs (up from 56), 288 Tensor cores, and 36 RT cores active ("Ray Tracing" checkbox enabled in GPU-Z).
- Stability & load testing: Verified stable under sustained ~85.4 W board power draw at 1815 MHz core (~937-950 mV curve +500 MHz memory) at ~53°C with zero artifacts or driver resets.
- ssdiag output: not verified (not run yet).

<img width="380" height="530" alt="image" src="https://github.com/user-attachments/assets/ff412c93-c18f-4bdd-a75c-fdbcef35f4cd" />

### 原始证据 / Raw evidence

Official TechPowerUp GPU-Z Validation (ID: my9f): https://www.techpowerup.com/gpuz/details/my9f

Raw loader.log and ssdiag.txt are not attached yet because the USB stick's Windows drive letter was hidden after verifying unattended auto-boot; can re-mount and upload raw logs if needed.
### 性能对比 / Performance comparison

_No response_

### 限制条件与相关记录 / Limitations and related reports

_No response_
