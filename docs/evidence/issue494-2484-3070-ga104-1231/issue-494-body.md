### 工具版本 / Tool version

Unlocker: nv-uefi-unlocker v2.2.1 (built Tue 2026-12-08 00:24:41 +08:00, TX build with GPU-write paths) Diagnostic tool: ssdiag-x86_64-windows-0.8.24.exe (v0.8.24, read-only) Local changes: None recorded (uses \tx.ini on boot volume; exact tx.ini / nvuu-stick.json contents not dumped in loader.log).

### GPU 与平台 / GPU and platform

OS:      Windows 11 26H2 build 26300.10253
CPU:     12th Gen Intel(R) Core(TM) i5-12600KF (family 6 model 0x97 stepping 2, 10 cores / 16 threads)
BOARD:   ASUS System Product Name (board: ASUSTeK COMPUTER INC. PRIME B760M-A WIFI D4)
BIOS:    1825 (10/09/2025)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 32524 MiB physical, 4 SMBIOS slots
RAM SLOT: Controller0-ChannelA-DIMM1 16384 MiB @ 3600 MT/s (Corsair CMW32GX4M2D3600C18)
RAM SLOT: Controller1-ChannelA-DIMM1 16384 MiB @ 3600 MT/s (Corsair CMW32GX4M2D3600C18)
DISK: #0 TOSHIBA MQ01ABD100 - 931.5 GiB
DISK: #1 WDC PC SN530 SDBPNPZ-512G-1014 - 476.9 GiB
DISK: #2 Samsung SSD 980 1TB - 931.5 GiB
DISK: #3 Flash Disk USB Device - 470 MiB
PART: disk 0 @ 16 MiB size 785.0 GiB E: NTFS "Mateus HDD" free 700.5 GiB / 785.0 GiB
PART: disk 0 @ 785.0 GiB size 977 MiB (no letter) FAT32 free 974 MiB / 975 MiB
PART: disk 1 @ 1 MiB size 200 MiB (no letter) FAT32 free 161 MiB / 196 MiB
PART: disk 1 @ 217 MiB size 475.7 GiB C: NTFS free 14.8 GiB / 475.7 GiB
PART: disk 1 @ 476.0 GiB size 955 MiB (no letter) NTFS free 105 MiB / 954 MiB
PART: disk 2 @ 16 MiB size 931.4 GiB D: NTFS "Mateus SSD" free 44.6 GiB / 931.4 GiB
PART: disk 3 @ 0 MiB size 470 MiB F: FAT32 free 448 MiB / 466 MiB
GPU 1: NVIDIA GeForce RTX 3070
GPU 1 PCI: 10de:2484 SUBSYS 39031462 BDF 01:00.0
GPU 1 family: ga10x (Ampere GA103/104/106/107) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 94.04.3a.80.32 (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = 0 (suppressed) - the driver will not park this card; the unlock-retaining shape (#254/#266)
PLATFORM: vulnerable-driver blocklist = ON
PLATFORM: core isolation (HVCI)       = OFF
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = OFF
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI may still say 2; fail-closed below)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
USB4: Usb4HostRouter Start = 3 (Manual)
USB4: Usb4DeviceRouter Start = 3 (Manual)
USB4: no USB4 devnodes enumerated
USB4: device-router driver ENABLED - the takeover will reset the tunnel at bind; a cleared canary is expected
ReBAR (bus 1 dev 0 fn 0): cap @0x0bb0 - BAR0 16 MiB (size_idx 4), BAR1 8192 MiB (size_idx 13), BAR3 32 MiB (size_idx 5)
Link caps (bus 1 dev 0 fn 0): LnkCap max Gen4 x16 | LnkSta Gen1 x16 | LnkCap2 [Gen1,Gen2,Gen3,Gen4] | LnkCtl2 TLS Gen4

### 操作过程 / Procedure

Preparation command: Not recorded (FAT32 USB drive F:, 470 MiB; root contents logged in TX-ROOT-DIR: booter_load_ga102.bin, fwimage_ga102.bin, fwsignature_ga102.bin, gsp_boot_desc_ga102.bin, gsp_boot_ga102.bin, scrubber_ad10x.bin, v67-ga102-four-plm.bin, nvuu-stick.json, tx.ini, EFI/, loader.log).
Family: ga10x (ssdiag) / mapped by loader to asset family ga102 (10de:2484 @ 0000:01:00.0).
Transaction mode: V67 unlock mode using \v67-ga102-four-plm.bin (64000 bytes, fnv1a32=0x0fe485ba). \v67-direct-ss.bin absent. Chain: claim->gfw->fwsec->booter->selectors->flr.
Markers / config: \tx.ini (180 bytes) present and honored; armed mode with 0s countdown auto-run. \tx-select-bdf.txt, \tx-native-gop.txt, \tx-gop-hide.txt, and \tx-prom-sha256.txt absent. Preload not armed (legacy chain path, opt-in since #198). chain-target.txt pinned \EFI\Microsoft\Boot\bootmgfw.efi.
Boot procedure: Pure UEFI boot (CSM not detected) from Boot0004 (UEFI: Flash Disk, Partition 1), single-GPU pass targeting 0000:01:00.0, native GOP console rebuild using the card's shadowed ROM, then chain-loaded Boot0000 (\EFI\Microsoft\Boot\bootmgfw.efi on part1).
Separate runs: Only the unlocked run's loader.log and ssdiag output are attached here.

### EFI 执行结果 / EFI execution result

Completed cleanly through FINAL and OS chain-load (~27.3s total) with post-FLR and post-GOP read-backs confirming unlock persistence and intact canary.

Pre-flight & cold sample (SAMPLE): Pure UEFI boot (no CSM). PMC_BOOT_0 = 0xb74000a1, FB_SIZE_MIB = 0x00002000, FUSE_VER = 0x3, FUSE_VER_DECODE = 0x3, FUSE_SS_PLM = 0xffffffff, GFW_PLM = 0x00008b8f, GFW_SCRATCH = 0x000003ff, WPR2 = 0x1ffffe00/0x00000000, NV_PROM first 0x10000 bytes: crc32 0xca19314d, magic 0xeb7faa55. Cold FEAT state: 0x823804 = 0xffffff8f, 0x82381c (SS0) = 0x00000000, 0x823820 (SS1) = 0x00000000, 0x823818 (READOUT_1) = 0x00400080. Cold non-standard PLM baseline: WPR_PLM 0x1fa7c4 = 0x0004cb8f, WPRCFG_PLM 0x1fa7cc = 0x0004cb8f, FBPA_PLM 0x9a0148 = 0xffffff0f. CANARY-PRE = 0x00000000/0x00000000.

Detach & claim: Detached GOP Handle(0x6c1cbb18) (non-target BltOnly GOP Handle(0x6c1c9618) untouched) and PCI handle Handle(0x6de44718); PciIo EXCLUSIVE claimed; raw COMMAND write 0x0000 -> 0x0007 (MEM=true BME=true); PMCSR = 0x0008 (D0).

Scrubber: scrubber_ad10x.bin launched on SEC2 (BSI_SCRATCH15 = 0x201001bf, handoff=1), timed out after ~5s (handoff stuck at 1, ETimeout { tolerated: false }), loader proceeded without it (community chain shape).

Layout & FWSEC: fb=0x200000000 vga=0x1fff00000 frts=0x1ffe00000 wpr=[0x1f9300000,0x1fff00000]. PROM read (1048576 bytes, sig=0xaa55), FWSEC executed on GSP Falcon, scratch=0x0, WPR2 low=0x1ffe000 high=0x1ffee00 - WPR2 verified.

Booter: WprMeta published (payload_mode=true, fuse_ver=1, radix leaves=4454 tables=11 level0=0x67a83000). Root bridge 0000:00:01.0 BME raised 0x0003 -> 0x0007. SEC2 fired (start-probe: pre=0x50 imm=0x40 +5ms=0x00). First-read race hit: BOOTER wait_plm: first-read FEAT_PLM=0xffffffff (payload out-ran verdict read; issues #6/#11/#37 race; claim guard vouched closed at entry -> success). POST-BOOT: FEAT_PLM=0xffffffff, SS0=0x0, SS1=0x0, FEAT_READOUT_1=0x00400080, SEC2 MAILBOX0=0x6c2f6000, WPR2_HI=0x1ffee00, WPRCFG=0x4cb8f, FBPA=0xffffff0f, WPR=0x4cb8f, WITNESS 0x1480..0x148c = 0x00000000. TX execution verified.

Selectors & FLR: Wrote SS0: 0x0 -> 0x88888888, SS1: 0x0 -> 0x8, restored stock signature, triggered PCIe FLR, restored cmd=0x0003. POST-FLR: GFW halted cores, WPR2 = 0x1ffffe00/0x0, ss0=0x88888888, ss1=0x8, PMCSR=0x0008 (D0) - selectors survived AON.

Canary & Native GOP: CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok. Rebuilt native GOP from shadowed ROM (156672 B -> decompressed PE32+ 180048 B), Supported=SUCCESS, Start=SUCCESS, console rebound to Handle(0x6c1b7c18) (1920x1080, edid=yes(256B)), IO|MEM decode Enable=SUCCESS. Non-fatal notice: GOP-REORDER: [0] no PCI parent - skipped, READBACK FAILED - console child at Some(1) of 2 GOP(s); state NOT rolled back.

Post-GOP & handoff: POST-GOP: FEAT_PLM=0xffffffff, SS0=0x88888888, SS1=0x8, READOUT_1=0x00000000, WPR2=0x1ffffe00/0x0, CANARY=intact(0x0164c0de/0x0165cafe). Bridge 0000:00:01.0 BME restored 0x0007 -> 0x0003. FINAL at 22790ms. HANDOFF-OUT: ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true. Cleared 11 cached asset entries (18405860 bytes) and passed control to \EFI\Microsoft\Boot\bootmgfw.efi at 27349ms.

### 系统内验证 / In-OS verification

OS boot & display: Clean boot into Windows 11 26H2 (26300.10253) with normal display output. NVIDIA driver 32.0.16.2147 (621.47) dated 11-28-2026, EnableGpuFirmware unset (LEGACY mode).
Power / RTD3 / ReBAR: EnableRuntimePowerManagement = 0 (suppressed) (#254/#266 shape). Card PMCSR = D0 (0x0008), root port 00:01.0 PMCSR = D0 (0x0000). ReBAR BAR1 = 8192 MiB (size_idx 13). XVE-RESET (config 0x700) = 0x00000ffe bit17=0.
SM / shader count: CAPABILITY (fuse-domain): SM enabled=46 die-full=48 delta=2 [23 TPC on, 1 off] (5,888 shaders in GPU-Z - unchanged, as expected for SS unlock).

Unlocked ssdiag v0.8.24 read-backs:
CANARY_A/B (loader-written) = 0x0164c0de/0x0165cafe -> intact
0x823xxx amp/ada/gb PLM       0x00823804 = 0xffffffff (OPEN)
0x823xxx amp/ada/gb SS0       0x0082381c = 0x88888888 [0* 0* 0* 0* 0* 0* 0* 0*]
0x823xxx amp/ada/gb SS1       0x00823820 = 0x00000008 [0*]
0x823xxx amp/ada/gb READOUT_1 0x00823818 = 0x00000000 [full speed]

Cold-baseline PLM comparison: WPR_PLM 0x001fa7c4 = 0x0004cb8f, WPR_CFG_PLM 0x001fa7cc = 0x0004cb8f, and FBPA_PLM 0x009a0148 = 0xffffff0f match this card's cold pre-unlock SAMPLE values from loader.log (unchanged by the transaction).
Stock/locked in-OS ssdiag dump: Not verified (not attached; cold pre-unlock register baseline is captured in loader.log SAMPLE).

### 原始证据 / Raw evidence

[loader.log](https://github.com/user-attachments/files/37047004/loader.log)

### 性能对比 / Performance comparison

Environment: Python 3.13 + PyTorch CUDA (non-fatal warning printed: Failed to initialize NumPy: No module named 'numpy').
Same boot as read-back: Yes — measured in the same unlocked Windows session where ssdiag v0.8.24 reported CANARY_A/B intact, 0x00823804 = 0xffffffff (OPEN), and READOUT_1 = 0x00000000 [full speed].
Timing method (strict matmul): torch.matmul on 8192x8192 CUDA tensors, flops = 2*n3, 5 warmup iterations, 20 timed iterations bracketed by torch.cuda.synchronize() and time.perf_counter().
Power / clock conditions: Not recorded.
Stock (locked) baseline: Not verified on this card/session.

bench_tflops.py - FP32 (default settings): 70.41 ms/iter / 15.62 TFLOPS unlocked | Stock: Not verified
bench_tflops.py - FP16 (default settings): 13.96 ms/iter / 78.74 TFLOPS unlocked | Stock: Not verified
bench_tflops.py - BF16 (default settings): 14.19 ms/iter / 77.46 TFLOPS unlocked | Stock: Not verified
Strict matmul - FP16 FP32 accum (8192x8192, allow_fp16_reduced_precision_reduction=False): 78.15 TFLOPS unlocked | Stock: Not verified
Strict matmul - BF16 FP32 accum (8192x8192, allow_bf16_reduced_precision_reduction=False): 78.15 TFLOPS unlocked | Stock: Not verified
TF32 matmul: Not verified

### 限制条件与相关记录 / Limitations and related reports

Not verified: Stock (locked) in-OS benchmark baseline on this card/system, stock in-OS ssdiag dump attachment, TF32 throughput, power/clock/temperature logs, sleep/resume persistence, and exact tx.ini / nvuu-stick.json contents.
Truncated terminal paste: The ssdiag output captured earlier stops inside APP08_SRC_B (0x00822a68); attach a full file redirect if inspecting registers past that block.
Required settings observed: Pure UEFI (no CSM), Secure Boot OFF, HVCI OFF, RTD3 suppressed (EnableRuntimePowerManagement = 0).
Related issues seen in logs:

    #6 / #11 / #37 race: BOOTER wait_plm saw FEAT_PLM = 0xffffffff on first read (payload out-ran verdict read; claim guard vouched closed at entry).

    #254 / #266: EnableRuntimePowerManagement = 0 matches the unlock-retaining RTD3 shape.

    #198: preload disabled (legacy chain path).
    Non-fatal anomalies observed: scrubber_ad10x.bin timed out (handoff stuck at 1, proceeded without it) and GOP-REORDER reported READBACK FAILED (console child at Some(1) of 2 GOPs) with no display or unlock impact.
    What this report adds: Full end-to-end compatibility report (EFI log + in-OS ssdiag + strict FP32-accum matmul) for MSI/SUBSYS 1462:3903 RTX 3070 (GA104, 10de:2484, VBIOS 94.04.3a.80.32, PROM crc32 0xca19314d) on ASUS PRIME B760M-A WIFI D4 (BIOS 1825, i5-12600KF) running Windows 11 26H2 (26300.10253), driver 621.47 (LEGACY mode), ReBAR 8192 MiB, with nv-uefi-unlocker v2.2.1.