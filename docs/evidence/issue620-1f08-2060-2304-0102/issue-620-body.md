### 工具版本 / Tool version

v2.3.0-rc7 (official release). No source code or EFI binary modifications. Custom tx.ini configuration only.  Diagnostic utility: ssdiag v0.9.14 (fix492-522).

### GPU 与平台 / GPU and platform

- GPU: PNY NVIDIA GeForce RTX 2060 6GB
- GPU die: TU106-200A
- PCI ID: 10DE:1F08
- Subsystem ID: 196E:1314
- PCI BDF: 01:00.0
- VBIOS: 90.06.3C.00.29
- GPU hardware modifications: None reported
- CPU: Intel Core i5-6600K
- Motherboard: ASUS Z170I PRO GAMING
- Motherboard BIOS: 3805 (2018-05-16)
- RAM: Corsair CMK16GX4M2B3000C15, 16 GB (2 × 8 GB)
- OS: Windows 10 22H2, build 19045.7943
- NVIDIA driver: 560.94 (32.0.15.6094)
- Driver firmware mode: Legacy (EnableGpuFirmware registry value absent)
- Graphics configuration: Single discrete NVIDIA GPU, CPU with integrated graphics
- Boot method: UEFI, removable FAT32 USB
- Secure Boot: Disabled
- CSM: Not verified
- ReBAR: Unsupported in current platform configuration
- HVCI runtime: Clear
- Display connection type: HDMI

### 操作过程 / Procedure

Initially ran ssdiag --inventory and an elevated ssdiag diagnostic probe to establish the original GPU configuration.

**An initial attempt to enable GSP firmware mode using EnableGpuFirmware=1 resulted in a Windows crash after login.** Removing the registry value restored normal operation.

The unlock was subsequently attempted in Legacy mode without changing the NVIDIA driver.

USB preparation:

    Set-ExecutionPolicy -Scope Process Bypass
    .\make-usbroot.ps1

Automatically detected family: tu10x.

Payload: Default all-gates V67 TU10x payload (v67-tu10x-four-plm.bin).

Firmware source: Local NVIDIA DriverStore, BADGE mode.

The USB builder displayed the following warning:

    LEGACY mode (EnableGpuFirmware unset/0) - WILL TDR on the unlocked card

However, the README supplied with rc7 states that small-WPR removes the mandatory GSP requirement.

The generated tx.ini was manually configured as follows:

    chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
    wpr = small
    tpc_unlock = all-off
    quadro = false
    output = normal

Manual confirmation gate retained. Automatic execution was not enabled.

The unlocker was installed on a FAT32 USB stick and booted through UEFI. Windows subsequently booted successfully.

No GPU VBIOS flashing or additional motherboard firmware modifications were performed as part of this unlock.

### EFI 执行结果 / EFI execution result

The EFI unlock procedure completed sufficiently to allow a successful handoff to Windows Boot Manager.

The requested full TPC unlock was subsequently confirmed through GPU-Z.

Original configuration:
- 15 TPCs
- 30 SMs
- 1920 CUDA cores

Resulting configuration:
- 18 TPCs
- 36 SMs
- 2304 CUDA cores

Individual EFI transaction stages, PLM read-backs, fuse-shadow read-backs and canary status have not yet been independently verified against loader.log.

### 系统内验证 / In-OS verification

<html>
<body>
<!--StartFragment--><p><span>Windows booted successfully following the unlock.</span></p><p><span>The NVIDIA 560.94 driver remained in Legacy mode, with EnableGpuFirmware absent.</span></p><p><span>GPU-Z confirmed the fully unlocked TU106 configuration:</span></p>
Parameter | Before | After
-- | -- | --
CUDA cores | 1920 | 2304
TMUs | 120 | 144
ROPs | 48 | 48
Memory bus | 192-bit | 192-bit
VRAM | 6 GB | 6 GB

<p><span>Unigine Superposition completed successfully after unlocking.</span></p><p><span>No driver crash or display failure was observed during the successful benchmark run.</span></p><p><span>Post-unlock ssdiag verification: Not yet performed/reported.</span></p><p><span>Extended stability and compute error testing: Not verified.</span></p><!--EndFragment-->
</body>
</html>

### 原始证据 / Raw evidence

Available original evidence:

- Pre-unlock ssdiag inventory and diagnostic output.
- Original Superposition v1.1 benchmark result (4333 points).
- Unlocked Superposition v1.1 benchmark result (4669 points).
- USB builder output showing the Legacy mode TDR warning.
- Exact tx.ini configuration.

The generated gsp-gate.txt confirms:

    family: tu10x
    gate: legacy-mode
    fw-source: route=badge driver=08/14/2024, 32.0.15.6094 provenance=badge-pin-waived
    adapters:
      0001 NVIDIA GeForce RTX 2060 EnableGpuFirmware=

Full loader.log and post-unlock ssdiag output have not yet been collected for this report.

### 性能对比 / Performance comparison

<html>
<body>
<!--StartFragment--><p><span>Benchmark: Unigine Superposition v1.1</span><br><span>Preset: 1080p Extreme</span></p>
Configuration | CUDA cores | Score
-- | -- | --
Factory configuration | 1920 | 4333
Fully unlocked | 2304 | 4669
Improvement | +20% | +7.75%

<p><span>Absolute improvement: 336 points.</span></p><p><span>The same GPU, motherboard, CPU and NVIDIA driver were used for both measurements.</span></p><p><span>No additional manual GPU overclocking was applied as part of the unlock procedure.</span></p><p><span>GPU-Z confirmed the unlocked configuration.</span></p><p><span>Exact GPU clock, temperature, power consumption and same-boot correlation with register read-back: Not independently verified.</span></p><p><span>Dedicated CUDA/Tensor/RT performance benchmarks: Not performed.</span></p><!--EndFragment-->
</body>
</html>

### 限制条件与相关记录 / Limitations and related reports

_No response_
