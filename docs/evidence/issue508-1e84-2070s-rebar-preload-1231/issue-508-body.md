# Issue #508: [Report] RTX 2070 SUPER (TU104 1E84) / ASUS TUF B660M / rc7 — 2944 CUDA cores, 8GB ReBAR, preload fixes boot hang

- Author: @Rainy-Scenes
- Created: 2026-12-31T12:50:34Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/508
- State: OPEN
- Labels: `documentation`, `report`, `TU10X`, `desktop`
- Archived: 2027-01-01

## Original body

### 工具版本 / Tool version

nv-uefi-unlocker v2.3.0-rc7 / ssdiag v0.9.14 (no source code modifications)

### GPU 与平台 / GPU and platform

### Tool version

- nv-uefi-unlocker v2.3.0-rc7
- ssdiag v0.9.14

### GPU and platform

- GPU: Palit GeForce RTX 2070 SUPER 8GB (blower cooler)
- GPU die: TU104 A1
- PCI Device ID: 10DE:1E84
- VBIOS: 90.04.76.80.3B
- VRAM: Micron GDDR6
- Motherboard: ASUS TUF GAMING B660M-PLUS WIFI D4
- BIOS: 4003
- CPU: Intel Core i9-12900K
- RAM: 32GB DDR4
- OS: Windows 11 26H2, build 26300.10251
- NVIDIA driver: 610.88
- GSP firmware: 610.57.01
- Above 4G Decoding: Enabled
- Re-Size BAR Support: Enabled
- CSM: Disabled
- Secure Boot: Disabled

### Procedure

I prepared a TU10x unlock layout and enabled GSP firmware mode.

I created a separate 512MB FAT32 partition on my Samsung SSD 980 without modifying the original Windows EFI system partition.

The final working tx.ini is:

```
tpc_unlock = all-off
quadro = true
rebar = auto
rebar_realloc = best-effort
preload = true
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
i_know_what_i_am_doing = 0
```

### EFI execution result

- Active TPC: 20 → 23
- Active SM: 40 → 46
- CUDA cores: 2560 → 2944
- Quadro override: 0x03900888
- SS0: 0x88888888
- SS1: 0x8
- FEAT_PLM: 0xffffffff
- Canary: intact
- BAR1 aperture: 8192 MiB
- Windows Boot Manager preload and StartImage succeeded.

### In-OS verification

Windows booted successfully.

GPU-Z confirmed:

- CUDA cores: 2944
- TMUs: 184
- Resizable BAR: Enabled
- BAR1: 8192 MB
- All Resizable BAR requirements: Yes

### Boot hang and workaround

Initially, enabling ReBAR caused a black screen during the chainload reconnect pass.

The issue occurred with both 8192 MiB and 512 MiB BAR1 settings.

The last log stage was:

```
CHAIN: reconnect pass over 25 PciIo handles
CHAIN: reconnect skipped on NVIDIA display
```

Adding `preload = true` resolved the boot hang on my system.

I first verified successful Windows boot with a 512 MiB BAR1, then successfully enabled the full 8192 MiB BAR1 using `rebar = auto`.

### Automatic boot

I configured the SSD-based UEFI loader as the first firmware boot option, with a zero-second countdown. Windows Boot Manager remains available as a separate firmware boot entry.

### Limitations

- Long-term stability has not yet been verified.
- Tensor performance benchmarks have not yet been performed.
- Quadro register override was verified in EFI, but application-level performance has not yet been tested.
- One factory-disabled TPC remains disabled.

Thank you for developing this amazing project!

I am a user from Japan. This report was prepared with AI-assisted translation and drafting, based on my actual hardware tests and logs.

### 操作过程 / Procedure

1. Prepared the FAT32 boot media using the TU10x family assets from v2.3.0-rc7 in TX unlock mode.
2. Ran `enable-turing-unlock.ps1` and restarted Windows to enable GSP firmware mode.
3. Successfully unlocked 3 additional TPCs using `tpc_unlock = all-off`.
4. Created a separate 512MB FAT32 partition on the internal Samsung SSD 980, without modifying the original Windows EFI system partition.
5. Attempted to enable Quadro and ReBAR together. Both 8192 MiB and 512 MiB ReBAR configurations initially caused a black screen during the chainload reconnect pass.
6. Added `preload = true`, which resolved the boot hang with 512 MiB ReBAR.
7. Changed to `rebar = auto` and successfully booted Windows with 8192 MiB BAR1.
8. Configured the internal SSD UEFI loader as the first firmware boot entry with a zero-second countdown.

Final working tx.ini:

```ini
tpc_unlock = all-off
quadro = true
rebar = auto
rebar_realloc = best-effort
preload = true
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
i_know_what_i_am_doing = 0
```

No source code modifications or VBIOS flashing were performed.

### EFI 执行结果 / EFI execution result

### Confirmed results (EFI log readback)

- Active TPC: 20 → 23
- Active SM: 40 → 46
- Quadro override: 0x03900888
- READOUT_0: 0x000002f3 → 0x000003c0
- SS0: 0x88888888
- SS1: 0x00000008
- FEAT_PLM: 0xffffffff
- Canary: intact
- BAR1 aperture: 8192 MiB (size_idx 13)
- Preloaded Windows Boot Manager passed the PE header check.
- StartImage (preloaded) was reached successfully.

### Observations

- Without preload, both 512 MiB and 8192 MiB ReBAR configurations resulted in a black screen during the chainload reconnect stage.
- With `preload = true`, Windows booted successfully with both configurations.
- The exact underlying cause of the reconnect hang has not been determined.

### Not yet verified

- Long-term stability
- Actual Tensor throughput improvement
- Quadro application-level performance

### 系统内验证 / In-OS verification

### Confirmed results

- Windows 11 booted successfully with NVIDIA driver 610.88 and GSP firmware 610.57.01.
- GPU-Z confirmed 2944 CUDA cores and 184 TMUs.
- GPU-Z initially reported Resizable BAR as Disabled with a 512 MiB BAR1. NVIDIA-SMI also confirmed the 512 MiB allocation.
- After changing to `rebar = auto`, GPU-Z reported Resizable BAR as Enabled and BAR1 as 8192 MB.
- All eight Resizable BAR requirement checks reported Yes.
- Normal desktop display output is working.

### Not yet verified

- Tensor throughput improvement
- Quadro application-level performance
- Long-term GPU stability
- Sleep and hibernation behavior

### 原始证据 / Raw evidence

Attached evidence:

- loader.log from the successful 8192 MiB ReBAR boot
- ssdiag output
- GPU-Z screenshot showing 2944 CUDA cores
- GPU-Z screenshot showing Resizable BAR Enabled and BAR1 8192 MB
- GPU-Z and NVIDIA-SMI screenshot showing the intermediate 512 MiB BAR1 configuration

[ssdiag-unlocked.txt](https://github.com/user-attachments/files/37052935/ssdiag-unlocked.txt)
[loader-unlocked.log](https://github.com/user-attachments/files/37052936/loader-unlocked.log)

### 性能对比 / Performance comparison

No controlled before-and-after performance benchmarks have been conducted.

My typical workloads may not benefit significantly from the unlocked features, so I cannot provide a meaningful performance comparison at this time.

However, GPU-Z confirmed an increase from 2560 to 2944 CUDA cores (+15%) and successful activation of 8192 MiB Resizable BAR.

The 15% figure represents the increase in active CUDA core count, not a measured performance improvement.

### 限制条件与相关记录 / Limitations and related reports

- Long-term stability and controlled performance benchmarks have not yet been verified.
- Actual Tensor and Quadro performance improvements have not been measured.
- One factory-disabled TPC remains disabled.
- Sleep and hibernation behavior have not been tested.
- The successful ReBAR configuration required `preload = true` on my ASUS TUF GAMING B660M-PLUS WIFI D4.
- The original Windows EFI system partition was preserved.

This report provides an additional TU104 compatibility result and documents a working workaround for the ReBAR-related chainload hang.

Thank you for your excellent work on this project!

This report was prepared with AI-assisted translation and drafting, based on my actual hardware tests and logs.
