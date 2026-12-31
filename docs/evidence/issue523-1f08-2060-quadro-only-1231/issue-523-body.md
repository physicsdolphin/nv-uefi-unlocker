# Issue #523: [Report] RTX 2060 (TU106) + B360M PRO-VDH / Win11 25H2 — EFI QUADRO ok, FLR skipped, 30 SM (1920 CUDA) unchanged; perf: not verified

- Author: @Azerty02023
- Created: 2026-12-31T17:00:10Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/523
- State: OPEN
- Labels: `documentation`, `report`, `TU10X`, `desktop`
- Archived: 2027-01-01

## Original body

### 工具版本 / Tool version

nv-uefi-unlocker v2.3.0-rc7 (built 2026-12-30) / ssdiag v0.9.14

### GPU 与平台 / GPU and platform

GPU 型号、PCI ID、显存、改卡情况 / GPU model, PCI ID, VRAM, modifications:
NVIDIA GeForce RTX 2060, 10de:1f08, SUBSYS 1F0810DE, 6144 MiB GDDR6 (TU106), DIY watercooling loop (custom mod)
VBIOS / VBIOS:
90.06.2e.40.a8
CPU、主板或整机型号、BIOS / CPU, board or system model, BIOS:
Intel Core i5-9600K / MSI B360M PRO-VDH (MS-7B24) / BIOS A.D0 (07/15/2024)
OS、驱动版本 / OS, driver version:
Windows 11 25H2 (26200.9974) / NVIDIA 32.0.16.2101 (621.01), EnableGpuFirmware=1
显示连接、混合输出、多卡或 eGPU / Display connections, hybrid graphics, multiple GPUs or eGPU:
Single GPU (01:00.0), no iGPU active / no eGPU
启动方式、Secure Boot、CSM、ReBAR / Boot entry method, Secure Boot, CSM, ReBAR:
UEFI USB chainload -> Windows Boot Manager, Secure Boot=OFF, CSM=PRESENT, ReBAR=OFF (can_rebar=no)

EFI / in-OS result:
- TX ran on 0000:01:00.0, wrote QUADRO 0x409654=0x03900888 (READOUT_0 0x409660: 0x2f3 -> 0x3c0), FLR skipped, tu10x:unlock=true, canary intact.
- GPU-Z and CUDA-Z still show 30 multiprocessors (1920 CUDA).
- Elevated ssdiag: STATUS_OPT_GPC active_mask=0x7 (3/3), tpc=5 per slot, PRIV_VIOLATION on OPT_*_DISABLE / TPC_GPC*_DEFECTIVE; link at Gen2 x16.
- Performance delta: not verified.

### 操作过程 / Procedure

- Tool/build: nv-uefi-unlocker v2.3.0-rc7 (TX build, 2026-12-30) on USB EFI partition (Boot0007).
- Markers: no \i_know_what_i_am_doing.txt (manual Enter at CONFIRM), no \tx-select-bdf.txt, no \tx-no-quadro.txt, no \tx-prom-sha256.txt.
- Family: tu10x (0000:01:00.0, 10de:1f08), payload v67-tu10x-four-plm.bin (64000 bytes, fnv1a32=0xa3e49685).
- Boot flow: booted UEFI USB -> confirmed TX -> chainloaded Windows Boot Manager (Boot0002, \EFI\MICROSOFT\BOOT\BOOTMGFW.EFI) on Windows 11 25H2.
- Diagnostics: elevated ssdiag-x86_64-windows-0.9.14.exe (pmxdrv) + GPU-Z + CUDA-Z 0.10.251.

[ssdiag.txt](https://github.com/user-attachments/files/37059301/ssdiag.txt)

### EFI 执行结果 / EFI execution result

- Completed phases: detach+claim ok, FWSEC-TU10X ok (WPR2 verified, FRTS at 0x17fee0000), booter fired, execution verified.
- Selectors/read-backs: QUADRO 0x409654 wrote 0x03900888 (was 0x80), READOUT_0 0x409660 moved 0x2f3 -> 0x3c0, SS0=0x88888888, SS1=0x8.
- FLR: skipped per Turing FEAT PLM note (NO-FLR); canary intact (0x0164c0de/0x0165cafe); HANDOFF-OUT reported tu10x:unlock=true.
- In-OS verification: GPU-Z and CUDA-Z still report 30 multiprocessors (1920 CUDA cores, Compute Capability 7.5, driver 621.01, EnableGpuFirmware=1); elevated ssdiag shows STATUS_OPT_GPC active_mask=0x7 (3/3), tpc=5 per slot, and PRIV_VIOLATION (0xbadf5040) on OPT_*_DISABLE / TPC_GPC*_DEFECTIVE.

### 系统内验证 / In-OS verification

- OS boot & display: normal boot into Windows 11 25H2 (26200.9974), no Code 43 / Code 12, display active on 01:00.0.
- Driver & GSP: NVIDIA 621.01 (32.0.16.2101), EnableGpuFirmware=1.
- GPU-Z & CUDA-Z 0.10.251: still 30 Multiprocessors (1920 CUDA cores, Compute Capability 7.5).
- ssdiag (elevated pmxdrv): STATUS_OPT_GPC active_mask=0x7 (3/3), tpc=5 per slot, PRIV_VIOLATION on OPT_*_DISABLE / TPC_GPC*_DEFECTIVE, PCIe link at Gen2 x16, can_rebar=no.

### 原始证据 / Raw evidence

- Attached: G:\loader.log, CUDA-Z screenshot (30 Multiprocessors), elevated ssdiag output (to be saved as ssdiag.txt via command below).
- Note: raw elevated ssdiag console output was pasted in the thread; re-running with redirection below generates ssdiag.txt for attachment.

### 性能对比 / Performance comparison

_No response_

### 限制条件与相关记录 / Limitations and related reports

- Unverified: before/after performance delta, cold-boot rail-cycle comparison, ReBAR enablement (can_rebar=no), PCIe Gen3 x16 recovery.
- Required setup notes: GSP firmware enabled (EnableGpuFirmware=1), Secure Boot OFF, custom DIY watercooling loop / OC context on RTX 2060 (10de:1f08, TU106).
- Adds: TU106 30 SM (1920 CUDA) read-back confirming QUADRO 0x409654=0x03900888 and FLR skip do not expose extra TPCs/SMs, with elevated ssdiag PRIV_VIOLATION on fuse/OPT registers.
