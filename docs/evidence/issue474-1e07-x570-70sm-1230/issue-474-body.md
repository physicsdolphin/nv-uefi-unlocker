### 工具版本 / Tool version

v2.3.0-rc7（pre-release）

### GPU 与平台 / GPU and platform

OS:      Windows 10 22H2 build 19045.7943
CPU:     AMD Ryzen 7 5800X3D 8-Core Processor            (family 25 model 0x21 stepping 2, 8 cores / 16 threads)
BOARD:   To Be Filled By O.E.M. X570 Phantom Gaming 4 (board: ASRock X570 Phantom Gaming 4)
BIOS:    P5.60 (01/18/2024)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 32690 MiB physical, 4 SMBIOS slots
RAM SLOT: DIMM 1 16384 MiB @ 3733 MT/s (Unknown LD4BU016G-3600LA)
RAM SLOT: DIMM 1 16384 MiB @ 3733 MT/s (Unknown LD4BU016G-3600LA)
GPU 1: NVIDIA GeForce RTX 2080 Ti
GPU 1 PCI: 10de:1e07 SUBSYS 37101462 BDF 09:00.0
GPU 1 family: tu10x (Turing) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 90.02.17.00.2e (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = 0 (suppressed) - the driver will not park this card; the unlock-retaining shape (#254/#266)
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3; caps=0x00000019
PLATFORM-REBAR: GPU 09:00.0 usable FB 11264 MiB (LOCAL_MEMORY_RANGE 0x000002c8) needs_rebar=no (live BAR1 16384 MiB vs usable FB 11264 MiB; target pair 14/8 = 16384 MiB)
BAR0: 0xfb000000

------------------------------------------------------------------------------------------------------------------
Motherboard BIOS is modded using [NvStrapsReBar](https://github.com/terminatorul/NvStrapsReBar)

BEFORE: 
total: 34/36 TPC active = 68/72 SM (TU102: 6 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 1 fuse/OFF (yellow), 0 RECONF (orange), 1 protected defect DEF
  cells: [ ON]=active TPC, [OFF]=fuse/OPT/CTRL disable (yellow), [REC]=RECONF cut (orange), [DEF]=OPT_TPC_DEFECTIVE|DISABLE_CP protected defect (red; orange brackets if RECONF also active), [?? ]=unreadable badf status (red)
  [PASS] ReBAR: BAR1 base=0x7800000000 aperture=16384 MiB live_idx=14 (0xbc0=0x00000e01 cap_idx=14/14)
VERDICT [turing]: NOT_UNLOCKED
CANARY: cleared + SS gone - a reset hit this boot after the EFI handoff (expected anonymous relock)

AFTER:
  total: 35/36 TPC active = 70/72 SM (TU102: 6 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 0 fuse/OFF (yellow), 0 RECONF (orange), 1 protected defect DEF
  cells: [ ON]=active TPC, [OFF]=fuse/OPT/CTRL disable (yellow), [REC]=RECONF cut (orange), [DEF]=OPT_TPC_DEFECTIVE|DISABLE_CP protected defect (red; orange brackets if RECONF also active), [?? ]=unreadable badf status (red)
  [PASS] ReBAR: BAR1 base=0x7800000000 aperture=16384 MiB live_idx=14 (0xbc0=0x00000e01 cap_idx=14/14)
VERDICT [turing]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff

------------------------------------------------------------------------------




### 操作过程 / Procedure

tx.ini:

# \tx.ini - consolidated stick config (docs/tx-ini.md; marker files stay valid for arms not set here)
i_know_what_i_am_doing = 5
tpc_unlock = all-off
preserve_log


### EFI 执行结果 / EFI execution result

No artifacts. So far its stable.


### 系统内验证 / In-OS verification

[ssdiag_log_2.txt](https://github.com/user-attachments/files/37027244/ssdiag_log_2.txt)

### 原始证据 / Raw evidence

<img width="385" height="535" alt="msi_duke" src="https://github.com/user-attachments/assets/00268327-f12f-480e-ae2e-25655da1a59e" />

### 性能对比 / Performance comparison

_No response_

### 限制条件与相关记录 / Limitations and related reports

_No response_
