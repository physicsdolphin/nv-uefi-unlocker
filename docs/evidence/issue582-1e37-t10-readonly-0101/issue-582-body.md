## 摘要 / Summary

这是一张运行在 Ubuntu 22.04.5 LTS 无头环境下的 **Tesla T10（TU102GL，`10de:1e37`）** 的**纯只读** `diag-unlock.py` 体检样本。

**本次仅运行了只读采集命令，没有制作启动盘、没有运行 EFI loader / TX、没有执行任何寄存器写入或解锁操作，也没有修改 VBIOS；这不是解锁成功报告。**

主要只读发现：
- **Tensor 速率**：出厂即为全速——`READOUT 0x00409668 = 0x00000000 [full speed]`，且 `SM_SPEED_SELECT_*` 全部熔丝读数为 `0x00000000`。
- **ReBAR / PCIe**：`BAR1 = 16384 MiB`（`size_idx 14/14`），`GEN3_SPEED_DISABLE = 0`，LnkCap 为 `Gen3 x16`。
- **GPC / TPC 拓扑**：活跃 `28/36 TPC = 56/72 SM`（`5/6 GPC`）：
  - `GPC0.TPC0`：1 个健康 `[OFF]`（`DEFECTIVE=0`，`DISABLE_CP=0`）。
  - `GPC2.TPC2`：`[DEF]`（`DEFECTIVE=0x4`，`DISABLE_CP=0x4`）。
  - `GPC1` 整组禁用（`OPT_GPC_DISABLE=0x2`，`OPT_GPC_DEFECTIVE=0x2`，`TPC_GPC1_DEFECTIVE=0x3f`），但探针副本 **`TPC_GPC1_DISABLE_CP = 0x22`**（仅 TPC1 和 TPC5 置位，TPC0/2/3/4 为 0）。

`docs/compatibility.en.md` 目前将 `Tesla T10 1e35, 1e37` 列为 🟢，尚无个体实机寄存器归档，故提交本份只读 dump 供社区参考。

## 工具版本 / Tool version

- `diag-unlock.py`（`v2.3.0-rc7` 发布页独立附件；官方 `SHA256SUMS.2.3.0-rc7` 记录 SHA-256 为 `812145cba0a58a540679ab4c50decaaac087447de4399e8a63a8c18642cf5d83`），未做本地修改。
- 无 EFI loader、无 TX payload、未使用 `--reapply` 或任何写入参数。

## GPU 与平台 / GPU and platform

- **GPU**：`NVIDIA Corporation TU102GL [GRID RTX T10-4/T10-8/T10-16]`（`Tesla T10`），PCI ID `10de:1e37`（rev a1），SUBSYS `137010DE`，BDF `0000:07:00.0`，`3D controller [0302]`（`DISPLAY_DISABLE=1`，无显示输出），16 GB 显存（从 `BAR1 16384 MiB` 与产品型号推断；改卡情况：未知，外观/ID 表现为原厂状态）。
- **VBIOS**：`90.02.41.00.01`
- **CPU / 主板 / BIOS**：AMD Ryzen 5 2600 Six-Core Processor（6C/12T）/ Gigabyte Technology Co., Ltd. `B450M DS3H-CF`（`B450M DS3H`）/ BIOS `F4`（`01/25/2019`）
- **内存**：`15933 MiB`（2×8192 MiB @ 2666 MT/s，`SCQ08GU03H1F1C-26V`）
- **OS / 驱动**：Ubuntu 22.04.5 LTS（kernel `5.15.0-217-generic`, `x86_64`）/ NVIDIA UNIX Open Kernel Module `580.178.04`，GSP 固件运行中（`580.178.04`）
- **显示连接 / 拓扑**：单卡无头计算卡，无核显、无显示输出（`DISPLAY_DISABLE=1`），无 USB4/Thunderbolt
- **启动 / 安全 / ReBAR / 电源**：UEFI，Secure Boot = OFF；ReBAR 已开启（`BAR1 = 16384 MiB`, `size_idx 14/14`）；PCIe `LnkCap max Gen3 x16`（空闲时 `LnkSta Gen1 x16`）；Linux `power/control=on`，`DynamicPowerManagement=3`（工具输出 RTD3 提示）

## 操作过程 / Procedure

2027-01-01，在原厂正常启动状态下（无历史解锁），下载 `v2.3.0-rc7` 的 `diag-unlock.py`，依次执行以下纯只读命令：

```bash
lspci -nn | grep -i nvidia
nvidia-smi -q | grep -E "Product Name|Bus Id|Device Id|Sub System|VBIOS|GSP|Driver Version"
mokutil --sb-state 2>/dev/null || true
python3 diag-unlock.py --inventory
sudo python3 diag-unlock.py --bdf 07:00.0
```

未使用任何写入参数或 TX 事务。

## EFI 执行结果 / EFI execution result

**未进行 / not performed。** 本次仅在系统内执行只读诊断，未制作启动盘、未运行 EFI loader / TX，因此没有 `loader.log`。

## 系统内验证 / In-OS verification

系统正常运行，驱动与 GSP 正常（`580.178.04`）。以下是 `sudo python3 diag-unlock.py --bdf 07:00.0` 的关键只读摘录（已脱敏）：

```text
  config-space ReBAR (bus 07 dev 00 fn 0): cap @0x0bb0 - 3 resizable BAR(s)
  BAR0 supported [16M] current 16 MiB (size_idx 4)
  BAR1 supported [16G/8G/4G/2G/1G/512M/256M/128M/64M] current 16384 MiB (size_idx 14)
  BAR3 supported [32M] current 32 MiB (size_idx 5)
  config-space link caps (07:00.0): LnkCap max Gen3 x16 | LnkSta Gen1 x16 | LnkCap2 [Gen1,Gen2,Gen3] | LnkCtl2 TLS Gen3

  --- FEAT cluster (all mapped families, cross-visibility) ---
  turing 0x4096xx      PLM       0x00409650= 0xffffff8f (closed (stock))
  turing 0x4096xx      SS0       0x00409664= 0x00011000 [. . . r1 r1 . . .]
  turing 0x4096xx      READOUT   0x00409668= 0x00000000 [full speed]
  turing 0x4096xx      SS1       0x0040966c= 0x00000001 [r1]

  speed-sel  SM_SPEED_SELECT_DP         = 0x00000000
  speed-sel  SM_SPEED_SELECT_FFMA       = 0x00000000
  speed-sel  SM_SPEED_SELECT_FMLA16     = 0x00000000
  speed-sel  SM_SPEED_SELECT_FMLA32     = 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA0      = 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA1      = 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA2      = 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA3      = 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA4      = 0x00000000
  opt-dis    GEN3_SPEED_DISABLE         = 0x00000000

  TPC die: TU102 (PMC_BOOT_0=0x162000a1 die=0x162; 6 GPC x 6 TPC x 2 SM = 36 TPC / 72 SM full die)
  [FAIL] TPC reverse shadow: active_tpcs=28 active_sms=56 (EN_SW_OVERRIDE=0x00000000; TU102 full-die baseline 72 SM)
      GPC    STATUS      OPT         CTRL        DEFECTIVE   DISABLE_CP
      GPC0   0x00000001  0x00000001  0x00000000  0x00000000  0x00000000
      GPC1   0x0000003f  0x0000003f  0x00000000  0x0000003f  0x00000022
      GPC2   0x00000004  0x00000004  0x00000000  0x00000004  0x00000004
      GPC3   0x00000000  0x00000000  0x00000000  0x00000000  0x00000000
      GPC4   0x00000000  0x00000000  0x00000000  0x00000000  0x00000000
      GPC5   0x00000000  0x00000000  0x00000000  0x00000000  0x00000000
      STAT_GPC=0x00000002
      PTOP_FS_STATUS(0x022470)=0x0000003f
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
  GPC0  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC1  [DEF] [DEF] [DEF] [DEF] [DEF] [DEF]   0 TPC / 0 SM (GPC disabled)
  GPC2  [ ON] [ ON] [DEF] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC3  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC4  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC5  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  total: 28/36 TPC active = 56/72 SM (TU102: 6 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 1 fuse/OFF (yellow), 0 RECONF (orange), 7 protected defect DEF
  [PASS] ReBAR: BAR1 base=0x1800000000 aperture=16384 MiB live_idx=14 (0xbc0=0x00000e01 cap_idx=14/14)
  VERDICT: not unlocked
  CANARY: cleared + SS gone - a reset hit this boot after the EFI handoff (expected anonymous relock)
```

## 原始证据 / Raw evidence

无 `loader.log`（本次未运行 EFI loader / TX）。下面为已脱敏（移除用户名、主机名与磁盘/分区 GUID）的完整 `sudo python3 diag-unlock.py --bdf 07:00.0` 输出。

<details>
<summary>Full read-only diag-unlock.py --bdf 07:00.0 output (GUIDs redacted)</summary>

```text
===== diag-unlock inventory (read-only; no root, no BAR0) =====
OS:      Ubuntu 22.04.5 LTS (kernel 5.15.0-217-generic, x86_64)
CPU:     AMD Ryzen 5 2600 Six-Core Processor (6 cores / 12 threads)
BOARD:   Gigabyte Technology Co., Ltd. B450M DS3H-CF (system: Gigabyte Technology Co., Ltd. B450M DS3H)
BIOS:    F4 (01/25/2019)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM:     15933 MiB physical, 4 SMBIOS slots
RAM SLOT: DIMM 1 8192 MiB @ 2666 MT/s (Unknown SCQ08GU03H1F1C-26V)
RAM SLOT: DIMM 1 8192 MiB @ 2666 MT/s (Unknown SCQ08GU03H1F1C-26V)
RAM NOTE: SMBIOS slots total 2 MiB but OS reports 15933 MiB - firmware under-reports slot capacity; trust the OS total
DISK: #0 dm-0 - 100.0 GiB
DISK: #1 INTEL SSDPEKKW256G8 - 238.4 GiB  GUID=<redacted>
PART: disk 1 @ 1 MiB size 1.0 GiB /boot/efi vfat free 1.0 GiB / 1.0 GiB  part1 GUID=<redacted>
PART: disk 1 @ 1.0 GiB size 2.0 GiB /boot ext4 free 1.3 GiB / 1.8 GiB  part2 GUID=<redacted>
PART: disk 1 @ 3.0 GiB size 235.4 GiB (unmounted) ?  part3 GUID=<redacted>
PCI DEV: 1022:1450 class 0x060000 BDF 0000:00:00.0
PCI DEV: 1022:1451 class 0x080600 BDF 0000:00:00.2
PCI DEV: 1022:1452 class 0x060000 BDF 0000:00:01.0
PCI DEV: 1022:1452 class 0x060000 BDF 0000:00:02.0
PCI DEV: 1022:1452 class 0x060000 BDF 0000:00:03.0
PCI DEV: 1022:1452 class 0x060000 BDF 0000:00:04.0
PCI DEV: 1022:1452 class 0x060000 BDF 0000:00:07.0
PCI DEV: 1022:1452 class 0x060000 BDF 0000:00:08.0
PCI DEV: 1022:1453 class 0x060400 BDF 0000:00:01.1
PCI DEV: 1022:1453 class 0x060400 BDF 0000:00:01.3
PCI DEV: 1022:1453 class 0x060400 BDF 0000:00:03.1
PCI DEV: 1022:1454 class 0x060400 BDF 0000:00:07.1
PCI DEV: 1022:1454 class 0x060400 BDF 0000:00:08.1
PCI DEV: 1022:1455 class 0x130000 BDF 0000:09:00.0
PCI DEV: 1022:1456 class 0x108000 BDF 0000:08:00.2
PCI DEV: 1022:1457 class 0x040300 BDF 0000:09:00.3
PCI DEV: 1022:145a class 0x130000 BDF 0000:08:00.0
PCI DEV: 1022:145f class 0x0c0330 BDF 0000:08:00.3
PCI DEV: 1022:1460 class 0x060000 BDF 0000:00:18.0
PCI DEV: 1022:1461 class 0x060000 BDF 0000:00:18.1
PCI DEV: 1022:1462 class 0x060000 BDF 0000:00:18.2
PCI DEV: 1022:1463 class 0x060000 BDF 0000:00:18.3
PCI DEV: 1022:1464 class 0x060000 BDF 0000:00:18.4
PCI DEV: 1022:1465 class 0x060000 BDF 0000:00:18.5
PCI DEV: 1022:1466 class 0x060000 BDF 0000:00:18.6
PCI DEV: 1022:1467 class 0x060000 BDF 0000:00:18.7
PCI DEV: 1022:43c6 class 0x060400 BDF 0000:02:00.2
PCI DEV: 1022:43c7 class 0x060400 BDF 0000:03:00.0
PCI DEV: 1022:43c7 class 0x060400 BDF 0000:03:01.0
PCI DEV: 1022:43c7 class 0x060400 BDF 0000:03:04.0
PCI DEV: 1022:43c8 class 0x010601 BDF 0000:02:00.1
PCI DEV: 1022:43d5 class 0x0c0330 BDF 0000:02:00.0
PCI DEV: 1022:7901 class 0x010601 BDF 0000:09:00.2
PCI DEV: 1022:790b class 0x0c0500 BDF 0000:00:14.0
PCI DEV: 1022:790e class 0x060100 BDF 0000:00:14.3
PCI DEV: 10de:1e37 class 0x030200 BDF 0000:07:00.0
PCI DEV: 10ec:8168 class 0x020000 BDF 0000:05:00.0
PCI DEV: 8086:f1a6 class 0x010802 BDF 0000:01:00.0
PLATFORM: Secure Boot = OFF
NVIDIA driver: NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  580.178.04  Release Build  (dvs-builder@U22-I3-AE18-16-4)  Tue Jul  7 12:18:12 UTC 2026
PLATFORM: GSP firmware = active (nvidia-smi)
GPU 1: Tesla T10
GPU 1 PCI: 10de:1e37 SUBSYS 137010DE BDF 07:00.0
GPU 1 family: tu10x (Turing) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 90.02.41.00.01 (nvidia-smi)
GPU 1 driver: 580.178.04 (nvidia-smi); GSP firmware = active
GPU 1 RTD3: Linux power/control = on (runtime PM disabled - unlock-retaining shape)
GPU 1 power mapping: runtime_pm=on/active, PMCSR=D0; Linux has no CM_POWER_DATA Sx map (platform ACPI _PR3 supplies D3cold)
===== end inventory =====
ADVISORY: NVIDIA runtime D3 enabled (DynamicPowerManagement=3) - D3cold parks erase the volatile unlock after handoff (issue #9); fix: NVreg_DynamicPowerManagement=0x00 in modprobe.d, then reboot; one-shot fixer: sudo bash tools/disable-rtd3.sh (repo)
USB4: Linux Thunderbolt/USB4 subsystem absent (no /sys/bus/thunderbolt/devices)
0000:07:00.0:
  config-space ReBAR (bus 07 dev 00 fn 0): cap @0x0bb0 - 3 resizable BAR(s)
  BAR0 supported [16M] current 16 MiB (size_idx 4)
  BAR1 supported [16G/8G/4G/2G/1G/512M/256M/128M/64M] current 16384 MiB (size_idx 14)
  BAR3 supported [32M] current 32 MiB (size_idx 5)
  config-space link caps (07:00.0): LnkCap max Gen3 x16 | LnkSta Gen1 x16 | LnkCap2 [Gen1,Gen2,Gen3] | LnkCtl2 TLS Gen3
  XVE-RESET (config 0x700): = 0x00020ffe bit17=1 (coupling bit set)
POWER: card PMCSR = D0 (0x0008)
POWER: card power data: Linux runtime PM control=on runtime_status=active (Linux sysfs; Windows CM_POWER_DATA Sx->Dx mapping has no direct kernel twin)
POWER: root port 00:03.1 PMCSR = D0 (0x0000) -> rail intact (only D3cold of the port runs _OFF)
POWER: RTD3 policy = runtime PM disabled for this device (unlock-retaining shape) (Linux power/control=on, nvidia DynamicPowerManagement=3)
  --- core/debug block ---
  PMC_BOOT_0             = 0x162000a1
  PSTRAPS_SET0           = 0x00400080
  PSTRAPS_SET1           = 0x82003000
  FB_SIZE_MIB            = 0xbadf5040 [PRIV_VIOLATION]
  GFW_PLM                = 0xffffff8f
  GFW_SCRATCH            = 0x000003ff
  BSI_SCRATCH15          = 0x6a2021bf
  VGA_WORKSPACE          = 0xbadf1301 [BADF]
  WPR2_LO                = 0x03f75000
  WPR2_HI                = 0x03ffee00
  MMU_PLM                = 0xbadf5040 [PRIV_VIOLATION]
  MMU_LOCK_LO            = 0x1ffffff0
  MMU_LOCK_HI            = 0x00000000
  GSP_CPUCTL             = 0x00000010
  GSP_EXCI               = 0x00000000
  SEC2_CPUCTL            = 0x00000020
  SEC2_MBOX0             = 0x00000000
  SEC2_MBOX1             = 0x00000000
  SEC2_EXCI              = 0x00003911
  FUSE_VER_DECODE        = 0xbadf5040 [PRIV_VIOLATION]
  CANARY_A/B (loader-written)  = 0x00000000/0x00000000 -> cleared
  PSTRAPS: BAR1 index 0 = 64MiB   BAR0 = 16MiB   BAR3 = 2xBAR0   override_en = 0   LTC/FBP(PTOP 0x22450) = 2
  --- FEAT cluster (all mapped families, cross-visibility) ---
  turing 0x4096xx      PLM       0x00409650= 0xffffff8f (closed (stock))
  turing 0x4096xx      SS0       0x00409664= 0x00011000 [. . . r1 r1 . . .]
  turing 0x4096xx      READOUT   0x00409668= 0x00000000 [full speed]
  turing 0x4096xx      SS1       0x0040966c= 0x00000001 [r1]
  0x823xxx amp/ada/gb  PLM       0x00823804= 0xbadf5040 (closed (non-standard))
  0x823xxx amp/ada/gb  SS0       0x0082381c= 0xbadf5040 [. r4 . r5 ?* ?* 1/4* 1/8*]
  0x823xxx amp/ada/gb  SS1       0x00823820= 0xbadf5040 [.]
  0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0xbadf5040 [PRIV_VIOLATION]
  --- family-specific lines (safe reads; badf on the wrong die is expected) ---
  WPR_PLM                = 0xbadf5040 (closed (non-standard)) [PRIV_VIOLATION]
  WPR_CFG_PLM            = 0xbadf5040 (closed (non-standard)) [PRIV_VIOLATION]
  FBPA_PLM               = 0xffffffcf (closed (non-standard))
  AD1X_CYA               = 0x0000000e
  AD1X_CFG               = 0x80000008
  AD1X_XVE_PLM           = 0xbadf5040 (closed (non-standard)) [PRIV_VIOLATION]
  AD1X_BAR1_CAP_MIRROR   = 0x0007fc00
  FUSE_CTRL              = 0x40040000
  FUSE_ADDR              = 0x00000000
  FUSE_REG_50            = 0xbadf5040 [PRIV_VIOLATION]
  FUSE_REG_54            = 0x00000015
  FUSE_DEBUGCTRL         = 0x00000000
  DISABLE_FUSE_PROG      = 0xbadf5040 [PRIV_VIOLATION]
  OPT_GPC_DISABLE        = 0xbadf5040 [PRIV_VIOLATION]
  OPT_GPC_DEFECTIVE      = 0xbadf5040 [PRIV_VIOLATION]
  CTRL_OPT_9C8           = 0xbadf5040 [PRIV_VIOLATION]
  --- gr_plan (PGRAPH planning plane per active GPC, Turing dense 0x8000 stride; read-only) ---
  note: word = base + 0x8000*unit; Turing GR per-GPC windows are dense over the active GPCs
  (GR_GPC_WINDOW index; observed AD107/TU106: 0x512608=GPC2, 0x522608=unit4 floorswept). Columns
  are dense units mapped to physical GPCs via STATUS_OPT_GPC(0x00021c1c)=0x00000002 active_mask=0x3d active=5/6.
  note: the 0x50xxxx offsets come from the 621 gsp_ga10x GR register-capture HAL loop
  (~0x6126xx; trace-only reads, not a fuse/planning consistency check); STATUS_TPC read per
  physical GPC at 0x00021c38+4*g.
  slot0(GPC0): UNITS 0x00502608=0x00040005 tpc=5  STATUS_TPC 0x00021c38=0x00000001  gate 0x00500420=0x80000000
  slot1(GPC2): UNITS 0x0050a608=0x00040005 tpc=5  STATUS_TPC 0x00021c40=0x00000004  gate 0x00508420=0x80000000
  slot2(GPC3): UNITS 0x00512608=0x00040006 tpc=6  STATUS_TPC 0x00021c44=0x00000000  gate 0x00510420=0x80000000
  slot3(GPC4): UNITS 0x0051a608=0x00040006 tpc=6  STATUS_TPC 0x00021c48=0x00000000  gate 0x00518420=0x80000000
  slot4(GPC5): UNITS 0x00522608=0x00040006 tpc=6  STATUS_TPC 0x00021c4c=0x00000000  gate 0x00520420=0x80000000
  plan words, main path (row = offset, cols = dense unit0..4; 8 hex nibbles; badf/0xffffffff red in color mode):
    off      s0       s1       s2       s3       s4
    00500324 00000000 00000000 00000000 00000000 00000000
    00500420 80000000 80000000 80000000 80000000 80000000
    00500880 08000001 08000001 08000001 08000001 08000001
    00500884 00000000 00000000 00000000 00000000 00000000
    00500888 00000000 00000000 00000000 00000000 00000000
    00500890 00000000 00000000 00000000 00000000 00000000
    00500894 00000000 00000000 00000000 00000000 00000000
    00500898 00004042 00004042 00004042 00004042 00004042
    0050089c 00000000 00000000 00000000 00000000 00000000
    005008a0 49a40a0a 49a40a0a 49a40a0a 49a40a0a 49a40a0a
    005008a4 03000000 03000000 03000000 03000000 03000000
    005008a8 09249249 09249249 09249249 09249249 09249249
    005008b0 00000000 00000000 00000000 00000000 00000000
    005008bc ff053977 ff053977 ff053977 ff053977 ff053977
    00500c00 00000000 00000000 00000000 00000000 00000000
    00500c04 00000000 00000000 00000000 00000000 00000000
    00500c08 00000000 00000000 00000000 00000000 00000000
    00500c74 ffffff80 ffffff80 ffffff80 ffffff80 ffffff80
    00501024 000001fe 000001fe 000001fe 000001fe 000001fe
    00501028 c0000000 c0000000 c0000000 c0000000 c0000000
    00502400 00000300 00000300 00000300 00000300 00000300
    00502608 00040005 00040005 00040006 00040006 00040006
    00502800 00000001 00000001 00000001 00000001 00000001
    005028c0 00000000 00000000 00000000 00000000 00000000
    00502c04 00000000 00000000 00000000 00000000 00000000
    00502c80 00000000 00000000 00000000 00000000 00000000
    00502c84 00000000 00000000 00000000 00000000 00000000
    00502c88 00000000 00000000 00000000 00000000 00000000
    00502c8c 00000000 00000000 00000000 00000000 00000000
    00502c90 00000000 00000000 00000000 00000000 00000000
    00502c98 00000000 00000000 00000000 00000000 00000000
    00502c9c 00000000 00000000 00000000 00000000 00000000
    00502ca0 00000000 00000000 00000000 00000000 00000000
    00502ca4 00000000 00000000 00000000 00000000 00000000
    00502cac 00000000 00000000 00000000 00000000 00000000
  plan words, branch-taken path (gate 0x500420+0x8000*unit nonzero on some unit):
    off      s0       s1       s2       s3       s4
    00500400 00e01e00 00e01e00 00e01e00 00e01e00 00e01e00
    00500404 002cffff 002cffff 002cffff 002cffff 002cffff
    00500408 00000000 00000000 00000000 00000000 00000000
    0050040c ff001008 ff001008 ff001008 ff001008 ff001008
    00500410 0fff0fff 0fff0fff 0fff0fff 0fff0fff 0fff0fff
    00500414 0fff0fff 0fff0fff 0fff0fff 0fff0fff 0fff0fff
    00500418 07ff0fff 07ff0fff 07ff0fff 07ff0fff 07ff0fff
    0050041c 3feffbff 3feffbff 3feffbff 3feffbff 3feffbff
    00500434 00000000 00000000 00000000 00000000 00000000
    00500438 00000000 00000000 00000000 00000000 00000000
    00500454 00000000 00000000 00000000 00000000 00000000
    00500460 00000000 00000000 00000000 00000000 00000000
    00500464 00000000 00000000 00000000 00000000 00000000
    0050046c 00000000 00000000 00000000 00000000 00000000
    00500470 00000000 00000000 00000000 00000000 00000000
    00500480 67000000 f9a00000 99c00000 10800000 f7e00000
    00500484 00000000 00000000 00000000 00000000 00000000
    00500488 00000000 00000000 00000000 00000000 00000000
    0050048c 00000000 00000000 00000000 00000000 00000000
    00500490 00000000 00000000 00000000 00000000 00000000
    00500494 badf5040 badf5040 badf5040 badf5040 badf5040
    00500498 00000000 00000000 00000000 00000000 00000000
    005004a0 40000000 40000000 40000000 40000000 40000000
    005004d0 badf5040 badf5040 badf5040 badf5040 badf5040
    005004d4 badf5040 badf5040 badf5040 badf5040 badf5040
    00500500 00004044 00004044 00004044 00004044 00004044
    00500504 00000000 00000000 00000000 00000000 00000000
    00500600 00000d7f 00000d7f 00000d7f 00000d7f 00000d7f
    00500604 00000000 00000000 00000000 00000000 00000000
    0050060c 00000000 00000000 00000000 00000000 00000000
    00500680 00000000 00000000 00000000 00000000 00000000
    00500684 00000017 00000017 00000017 00000017 00000017
    00500688 00004042 00004042 00004042 00004042 00004042
    0050068c 00000000 00000000 00000000 00000000 00000000
    00500814 00000000 00000000 00000000 00000000 00000000
    00500818 00000000 00000000 00000000 00000000 00000000
    0050081c 00000000 00000000 00000000 00000000 00000000
    00500824 00000000 00000000 00000000 00000000 00000000
    00500828 00000044 00000044 00000044 00000044 00000044
    0050082c 00000000 00000000 00000000 00000000 00000000
    00500900 80000000 80000000 80000000 80000000 80000000
    0050090c 00000000 00000000 00000000 00000000 00000000
    00500910 4004001c 4004001c 4004001c 4004001c 4004001c
    00500970 00004042 00004042 00004042 00004042 00004042
    00500974 00000000 00000000 00000000 00000000 00000000
    00500b00 0000009e 0000009e 0000009e 0000009e 0000009e
    00500bb8 00000103 00000103 00000103 00000103 00000103
    00500bbc 00004042 00004042 00004042 00004042 00004042
    00500c80 50102000 50102000 50102000 50102000 50102000
    00500c84 00000000 00000000 00000000 00000000 00000000
    00500c88 00000000 00000000 00000000 00000000 00000000
    00500c90 00000000 00000000 00000000 00000000 00000000
    00500c94 00000000 00000000 00000000 00000000 00000000
    00500c98 00000000 00000000 00000000 00000000 00000000
    00500c9c 00000000 00000000 00000000 00000000 00000000
    00500cf0 00004044 00004044 00004044 00004044 00004044
    00500cf4 fffffff8 fffffff8 fffffff8 fffffff8 fffffff8
    00500d00 00000000 00000000 00000000 00000000 00000000
    00500d10 00000000 00000000 00000000 00000000 00000000
    00500d14 00000000 00000000 00000000 00000000 00000000
    00500d18 00000000 00000000 00000000 00000000 00000000
    00500d1c 00000000 00000000 00000000 00000000 00000000
    00500d20 ff000000 ff000000 ff000000 ff000000 ff000000
  --- pcie/gen2 probe (field round 3 union: cmp50hx patch04 + cmpunlocker 0007 + bar1 + L2) ---
  LNKCAP                 = 0x00453103
  LNKCTL_LNKSTA          = 0x11010140
  LNKCAP2                = 0x0000000e
  LNKCTL2_LNKSTA2        = 0x001f0003
  PRIV_MISC_1            = 0x00b40500
  VSEC_DEVICE            = 0x00001801
  VSEC_HIERARCHY         = 0x00001001
  XVE_OVR_LTSSM          = 0x00000000
  XVE_B_PLM              = 0xffffff8f (closed (stock))
  XVE_D0_PLM             = 0xbadf5040 (closed (non-standard)) [PRIV_VIOLATION]
  XVE_D4_PLM             = 0xbadf5040 (closed (non-standard)) [PRIV_VIOLATION]
  XVE_D8_PLM             = 0xbadf5040 (closed (non-standard)) [PRIV_VIOLATION]
  XVE_C_PLM              = 0xbadf5040 (closed (non-standard)) [PRIV_VIOLATION]
  LINK_CONFIG_0          = 0x800c5800
  PL_LINK_RATE           = 0x00130036
  CYA_0_DISG2            = 0x060731b2
  XP3G_STATUS0           = 0x00000001
  XP3G_STATUS3           = 0x06600000
  XP3G_OVR0              = 0x00000000
  XP3G_OVR3              = 0x00000000
  XP3G_VAL0              = 0x00000000
  XP3G_VAL3              = 0x00000000
  XP3G_PLM0              = 0xffffff8f
  XP3G_PLM4              = 0xbadf5040 [PRIV_VIOLATION]
  XP3G_PLM8              = 0xbadf5040 [PRIV_VIOLATION]
  XP3G_PLMC              = 0xbadf5040 [PRIV_VIOLATION]
  OPT_GPC_DISABLE        = 0xbadf5040 [PRIV_VIOLATION]
  OPT_MAGIC              = 0xbadf5040 [PRIV_VIOLATION]
  OPT_GEN23              = 0xbadf5040 [PRIV_VIOLATION]
  OPT_GEN3               = 0xbadf5040 [PRIV_VIOLATION]
  L2_CANDIDATE           = 0xbadf5040 [PRIV_VIOLATION]
  L2_SW_MASK             = 0xbadf5040 [PRIV_VIOLATION]
  L2_EFF_MASK            = 0xbadf5040 [PRIV_VIOLATION]
  GA100_SM_OVR_RGN 0x00820a00..0x00820b1c (island 0x820a40+4g = RECONF-cancel OVR per cmpunlocker#55/#58)
    [guard] 0x00820a00 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [guard] 0x00820a20 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [island] 0x00820a40 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [island] 0x00820a60 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [island] 0x00820a80 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [island] 0x00820aa0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [tail] 0x00820ac0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [tail] 0x00820ae0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [tail] 0x00820b00 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  GA100_SM_STAT 0xbadf5040  0xbadf5040  0xbadf5040  0xbadf5040  0xbadf5040  0xbadf5040  0xbadf5040  0xbadf5040
  --- ampere/ada FEAT sweep (M1 cluster) ---
  0x0823800=0xbadf5040  0x0823808=0xbadf5040  0x082380c=0xbadf5040  0x0823810=0xbadf5040  0x0823814=0xbadf5040
  0x0823824=0xbadf5040  0x0823828=0xbadf5040  0x082382c=0xbadf5040  0x0823b00=0xbadf5040
  --- PLM survey (cmp170hx 26-register union) ---
  0x08200d0=0xbadf5040  0x08200d4=0xbadf5040  0x08200d8=0xbadf5040  0x08200dc=0xbadf5040
  0x08200e0=0xffffff8f  0x08200e4=0xffffff8f  0x08200e8=0xbadf5040  0x08200ec=0xbadf5040
  0x08200f0=0xbadf5040  0x08200f4=0xffffff8f  0x08200fc=0xffffffff  0x0823800=0xbadf5040
  0x0823804=0xbadf5040  0x0823b00=0xbadf5040  0x09a0008=0x49a40a0a  0x09a000c=0xff053977
  0x09a0148=0xffffffcf  0x09a014c=0xbadf5040  0x09a0168=0xffffffcf  0x09a03f0=0xbadf5040
  0x09a0554=0xffffffcf  0x09a0bfc=0x272b2925  0x0100b10=0xffffff8f  0x0100b38=0xffffff8f
  0x0100b84=0xffffff88  0x0100b9c=0xbadf5040
  FUSE_OPT_FEATURE_OVR   = 0xbadf5040 [PRIV_VIOLATION]
  FUSE_VER               = 0xbadf5040 [PRIV_VIOLATION]
  --- ga100 vfi dictionary (kate-land/ga100vfi; read-only, cross-die probe) ---
  fusectl    FUSECTRL                   = 0x40040000
  fusectl    FUSEADDR                   = 0x00000000
  fusectl    EN_SW_OVERRIDE             = 0x00000000
  fusectl    FUSEDEBUG                  = 0x00000000
  fusectl    CRC_STATUS                 = 0xbadf5040 [PRIV_VIOLATION]
  fusectl    ENABLE_FUSE_PROG_STAT      = 0xbadf5040 [PRIV_VIOLATION]
  fusectl    DISABLE_FUSE_PROG_STAT     = 0xbadf5040 [PRIV_VIOLATION]
  fusectl    DISABLE_SW_OVR_STAT        = 0xbadf5040 [PRIV_VIOLATION]
  fusectl    FUSEWDATA_PLM              = 0xffffff8f (closed (stock))
  fusectl    FUSECTRL_PLM               = 0xffffffff (OPEN)
  fusectl    FUSEOPT_PLM                = 0xffffffff (OPEN)
  fusectl    RING_GLOBAL_CTL            = 0x00000000
  fusectl    RING_RESET_PLM             = 0xffffff8f (closed (stock))
  sec-alias  DEBUG_FEAT_SW_OVR_EN       = 0x00000000
  sec-alias  IST_DEBUG_FA               = 0x00000000
  sec-alias  PRIV_SEC_EN                = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_PRI_SRC_ISO_EN      = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  PRIVKEY_ACC_DIS            = 0x00000000
  sec-alias  SFK_ACC_DIS                = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_PMU_DEBUG_DIS       = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_SECENG_DEBUG_DIS    = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_NVDEC_DEBUG_DIS     = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_MINION_DEBUG_DIS    = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_GSP_DEBUG_DIS       = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  HDCP_RAM_ACCESS_DIS        = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  DEBUG_SW_OVR_EN            = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  XV2CLK_RETIME_DIS          = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_FUSE_RESENSE_DIS    = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURED_BURN_FEAT_EN       = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_XUSB_DEBUG_DIS      = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_FUSE_WDATA_WR_SEC   = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  DEVID_SW_OVR_DIS           = 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_DP         = 0x00000000
  speed-sel  SM_SPEED_SELECT_FFMA       = 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_FMLA16     = 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_FMLA32     = 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_IMLA0      = 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_IMLA1      = 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_IMLA2      = 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_IMLA3      = 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_IMLA4      = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_HALF_FBPA             = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_DISPLAY               = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_DISP_HEAD             = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_NVJPG                 = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_HALF_LTC              = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_FBIO                  = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_FBPA                  = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_GPC                   = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_PERLINK               = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_NVDEC                 = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_SEC                   = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_PCIE_LANE             = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_SPARE_FS              = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_FB_CONFIG             = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_FBP                   = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_NVENC                 = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_GC6_ISLAND            = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_NVLINK                = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_SYS_PIPE              = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_OFA                   = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBIO_DISABLE               = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBIO_DEFECTIVE             = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBPA_DISABLE               = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBPA_DEFECTIVE             = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBP_DISABLE                = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBP_DEFECTIVE              = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PES_DISABLE                = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PES_DEFECTIVE              = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    ROP_L2_DISABLE             = 0x00000000
  opt-dis    ROP_L2_DEFECTIVE           = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVDEC_DISABLE              = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVDEC_DEFECTIVE            = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVENC_DISABLE              = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVENC_DEFECTIVE            = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVJPG_DISABLE              = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVJPG_DEFECTIVE            = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    OFA_DISABLE                = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    OFA_DEFECTIVE              = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVLINK_DISABLE             = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVLINK_DEFECTIVE           = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    SYS_PIPE_DISABLE           = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    SYS_PIPE_DEFECTIVE         = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    DISPLAY_DISABLE            = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    DISPLAY_DEFECTIVE          = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    DISP_HEAD_DISABLE          = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PCIE_LANE_DISABLE          = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PCIE_LANE_DEFECTIVE        = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PERLINK_DISABLE            = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    SEC_DISABLE                = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    GC6_ISLAND_DISABLE         = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    HALF_FBPA_ENABLE           = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    HALF_LTC_ENABLE            = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FB_CONFIG                  = 0x00000000
  opt-dis    GEN3_SPEED_DISABLE         = 0x00000003
  opt-dis    OPT_PCIE_BOOT_GEN23_DISABLE = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    OPT_PCIE_BOOT_GEN3_DISABLE = 0xbadf5040 [PRIV_VIOLATION]
  devid      PCIE_DEVIDA                = 0xbadf5040 [PRIV_VIOLATION]
  devid      PCIE_DEVIDB                = 0xbadf5040 [PRIV_VIOLATION]
  devid      PCIE_MAGIC_A               = 0xbadf5040 [PRIV_VIOLATION]
  devid      PCIE_MAGIC_B               = 0xbadf5040 [PRIV_VIOLATION]
  devid      PCIE_MAGIC_C               = 0xbadf5040 [PRIV_VIOLATION]
  devid      PCIE_MAGIC_D               = 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC0_DEFECTIVE         = 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC1_DEFECTIVE         = 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC2_DEFECTIVE         = 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC3_DEFECTIVE         = 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC4_DEFECTIVE         = 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC5_DEFECTIVE         = 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC6_DEFECTIVE         = 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC7_DEFECTIVE         = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FBP_DISABLE_CP             = 0x00000000
  cp-shadow  GPC_DISABLE_CP             = 0x00000000
  cp-shadow  TPC_GPC0_DISABLE_CP        = 0x00000000
  cp-shadow  TPC_GPC1_DISABLE_CP        = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC2_DISABLE_CP        = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC3_DISABLE_CP        = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC4_DISABLE_CP        = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC5_DISABLE_CP        = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC6_DISABLE_CP        = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC7_DISABLE_CP        = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FBIO_DISABLE_CP            = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FBPA_DISABLE_CP            = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  NVDEC_DISABLE_CP           = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  NVENC_DISABLE_CP           = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  NVJPG_DISABLE_CP           = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  ROP_L2_DISABLE_CP          = 0x00000000
  cp-shadow  OFA_DISABLE_CP             = 0x00000000
  cp-shadow  PCIE_LANE_DISABLE_CP       = 0x00000003
  cp-shadow  DISPLAY_DISABLE_CP         = 0x00000001
  cp-shadow  DISP_HEAD_DISABLE_CP       = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  SYS_PIPE_DISABLE_CP        = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  PES_DISABLE_CP             = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  NVLINK_DISABLE_CP          = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FB_CONFIG_CP_ANCHOR        = 0x00000000
  PES_GPC    [ 0] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  PES_GPC    [ 8] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  ROP_L2_FBP [ 0] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  ROP_L2_FBP [ 8] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_GPC    [ 0] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_GPC    [ 8] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_GPC    [16] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_GPC    [24] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_DIS    [ 0] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_DIS    [ 8] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_RECFG_G100 [ 0] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_RECFG_G100 [ 8] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_RECFG_ADA [ 0] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_RECFG_ADA [ 8] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  ROP_GPC_ADA [ 0] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  ROP_GPC_ADA [ 8] 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  --- i237 disassembly round (595.44.15-sourced; read-only) ---
  CLK_TRIMS (10-bit words: bits[5:0] signed-6 temp, bits[9:6] signed-4 volt)
    0x008213a0 = 0xbadf5040 [PRIV_VIOLATION]
    0x008213a4 = 0xbadf5040 [PRIV_VIOLATION]
    0x008213a8 = 0xbadf5040 [PRIV_VIOLATION]
    0x008213ac = 0xbadf5040 [PRIV_VIOLATION]
    0x008213b0 = 0xbadf5040 [PRIV_VIOLATION]
    0x008213b4 = 0xbadf5040 [PRIV_VIOLATION]
    0x008213b8 = 0xbadf5040 [PRIV_VIOLATION]
  OVR_PAIRS  0x00822148 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822168 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822188 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x008221a8 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x008221c8 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x008221e8 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822300 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822320 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822340 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822360 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822380 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x008223a0 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x008223c0 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x008223e0 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822400 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822420 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822440 d=0xbadf5040 c=0xbadf5040
  L2_FBP (fbp=0..5; cand 0x821200+4f / sw 0x822080+4f / eff 0x822900+4f; pred = active-LTC walk over LTC_FBP enable bits, disabled slot nibble 0xf)
    FBP[0] 0x00821200 cand=0xbadf5040 sw=0xbadf5040 eff=0xbadf5040 pred=n/a
    FBP[1] 0x00821204 cand=0xbadf5040 sw=0xbadf5040 eff=0xbadf5040 pred=n/a
    FBP[2] 0x00821208 cand=0xbadf5040 sw=0xbadf5040 eff=0xbadf5040 pred=n/a
    FBP[3] 0x0082120c cand=0xbadf5040 sw=0xbadf5040 eff=0xbadf5040 pred=n/a
    FBP[4] 0x00821210 cand=0xbadf5040 sw=0xbadf5040 eff=0xbadf5040 pred=n/a
    FBP[5] 0x00821214 cand=0xbadf5040 sw=0xbadf5040 eff=0xbadf5040 pred=n/a
  L2_CP_FBP 0x821220+4f (per-FBP slice chip-probe disable copy): 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  L2_DEF_FBP 0x821240+4f (per-FBP slice-defect bank, candidate): 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  OBJFUSE_248 (0x557bd4 paths: 0x821224; fbp<2 0x8220c0/c4; fbp>=2 0x822100+4f)
    OBJ248_821224  0x00821224 = 0xbadf5040 [PRIV_VIOLATION]
    OBJ248_FBP0    0x008220c0 = 0xbadf5040 [PRIV_VIOLATION]
    OBJ248_FBP1    0x008220c4 = 0xbadf5040 [PRIV_VIOLATION]
    OBJ248_FBP2    0x00822100 = 0xbadf5040 [PRIV_VIOLATION]
    OBJ248_FBP3    0x00822104 = 0xbadf5040 [PRIV_VIOLATION]
    OBJ248_FBP4    0x00822108 = 0xbadf5040 [PRIV_VIOLATION]
    OBJ248_FBP5    0x0082210c = 0xbadf5040 [PRIV_VIOLATION]
  FBPA_TRIM (0x8211c0..0x821240; per-FBPA mem/PHY trim fuses, ex-L2_DEF_SCAN; DEF hunt stays at OBJFUSE +0x248)
    0x008211c0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x008211e0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821200 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821220 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821240 0xbadf5040
  APP08_SRC_A (0x00821584 end, 66 words)
    0x00821480 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x008214a0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x008214c0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x008214e0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821500 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821520 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821540 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821560 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821580 0xbadf5040 0xbadf5040
  APP08_SRC_B (0x00822c44 end, 128 words)
    0x00822a48 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822a68 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822a88 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822aa8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822ac8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822ae8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822b08 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822b28 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822b48 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822b68 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822b88 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822ba8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822bc8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822be8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822c08 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822c28 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  PLM_PL0_WE 0x008200f8 = 0xffffffff bit4=1 (FUSECTRL_PLM bit4; 1=host-level writes enabled)
  APP08_GATE_Q1 0x008203f4 = 0xbadf5040 bit0=0 (OBJFUSE query 0xff000001; retail 0)
  APP08_GATE_Q5 0x008204e4 = 0xbadf5040 bit0=0 (OBJFUSE query 0xff000005; retail 1)
  APP08_HELPER_944C = ? ((q1&1)!=0 || (q5&1)==0)
  PLM_PL2_WE 0x00823b24 = 0xbadf5040 bit6=? (VBIOS app08 gate)
  PLM_PL2_WE 0x00823b28 = 0xbadf5040 bit6=? (VBIOS app08 gate)
  APP08_WRITE_GATE = ? (PL2 pair bit6=1/1 + helper 0x944c; DMEM8[0x646]/[0x64d] are ROM-internal)
  --- ga100-ff-tools cross round (kprinssu map; read-only) ---
  IFF_RECORD 0x00820050 = 0xbadf5040 [PRIV_VIOLATION] (row-range decode needs a plain word; TU106 PL0-blocks it)
  MAGIC_D_BITS 0x00820520 = 0xbadf5040 [PRIV_VIOLATION] (bit decode needs a plain word)
  LTS_L2SLICE (per-LTC 4-bit slice mask = (~val>>10)&0xf; flat 0x14002c + 0x2000*K)
    LTC[ 0] 0x0014002c = 0x00000044 slices=1111 (4/4)
    LTC[ 1] 0x0014202c = 0x00000044 slices=1111 (4/4)
    LTC[ 2] 0x0014402c = 0x00000044 slices=1111 (4/4)
    LTC[ 3] 0x0014602c = 0x00000044 slices=1111 (4/4)
    LTC[ 4] 0x0014802c = 0x00000044 slices=1111 (4/4)
    LTC[ 5] 0x0014a02c = 0x00000044 slices=1111 (4/4)
    LTC[ 6] 0x0014c02c = 0x00000044 slices=1111 (4/4)
    LTC[ 7] 0x0014e02c = 0x00000044 slices=1111 (4/4)
    LTC[ 8] 0x0015002c = 0xbadf2038 [BADF_FLOORSWEPT]
    LTC[ 9] 0x0015202c = 0xbadf2039 [BADF_FLOORSWEPT]
    LTC[10] 0x0015402c = 0xbadf203a [BADF_FLOORSWEPT]
    LTC[11] 0x0015602c = 0xbadf203b [BADF_FLOORSWEPT]
    BCAST     0x0017e02c = 0x00000044 slices=1111 (4/4)
    LTCNT_LO  0x0017e000 = 0x00000008 ltcnt=8
    LTCNT_HI  0x0017e27c = 0x02000008 ltcnt=8
    LTCNT_SRC 0x0012006c = 0x00000008 ltcnt=8
  note: ga100 offsets, NV_FUSE_OPT_ prefix dropped; badf5040 = PL0-blocked (exists-behind-PLM OR
  cross-block absence - the filter precedes decode); plain value = GA100 semantics; ffffffff/badf1100 = not decoded here
  --- turing fuse bank (ga100 dictionary at -0x7FF000; #13 / cold-values TU104) ---
  fusectl    FUSECTRL                   = 0xc0040000
  fusectl    FUSEADDR                   = 0x000000ff
  fusectl    EN_SW_OVERRIDE             = 0x00000000
  fusectl    FUSEDEBUG                  = 0x00000000
  fusectl    CRC_STATUS                 = 0xbadf5040 [PRIV_VIOLATION]
  fusectl    ENABLE_FUSE_PROG_STAT      = 0xbadf5040 [PRIV_VIOLATION]
  fusectl    DISABLE_FUSE_PROG_STAT     = 0xbadf5040 [PRIV_VIOLATION]
  fusectl    DISABLE_SW_OVR_STAT        = 0xbadf5040 [PRIV_VIOLATION]
  fusectl    FUSEWDATA_PLM              = 0xffffff8f (closed (stock))
  fusectl    FUSECTRL_PLM               = 0xffffffff (OPEN)
  fusectl    FUSEOPT_PLM                = 0xffffffff (OPEN)
  sec-alias  DEBUG_FEAT_SW_OVR_EN       = 0x00000001
  sec-alias  IST_DEBUG_FA               = 0x00000000
  sec-alias  PRIV_SEC_EN                = 0x00000001
  sec-alias  SECURE_PRI_SRC_ISO_EN      = 0x00000001
  sec-alias  PRIVKEY_ACC_DIS            = 0x00000004
  sec-alias  SFK_ACC_DIS                = 0x00000001
  sec-alias  SECURE_PMU_DEBUG_DIS       = 0x00000001
  sec-alias  SECURE_SECENG_DEBUG_DIS    = 0x00000001
  sec-alias  SECURE_NVDEC_DEBUG_DIS     = 0x00000001
  sec-alias  SECURE_MINION_DEBUG_DIS    = 0x00000001
  sec-alias  SECURE_GSP_DEBUG_DIS       = 0x00000001
  sec-alias  HDCP_RAM_ACCESS_DIS        = 0x00000001
  sec-alias  DEBUG_SW_OVR_EN            = 0x00000000
  sec-alias  XV2CLK_RETIME_DIS          = 0xbadf1100 [BADF_UNDECODED]
  sec-alias  SECURE_FUSE_RESENSE_DIS    = 0xbadf1100 [BADF_UNDECODED]
  sec-alias  SECURED_BURN_FEAT_EN       = 0xbadf1100 [BADF_UNDECODED]
  sec-alias  SECURE_XUSB_DEBUG_DIS      = 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_FUSE_WDATA_WR_SEC   = 0x00000001
  sec-alias  DEVID_SW_OVR_DIS           = 0x00000001
  speed-sel  SM_SPEED_SELECT_DP         = 0x00000000
  speed-sel  SM_SPEED_SELECT_FFMA       = 0x00000000
  speed-sel  SM_SPEED_SELECT_FMLA16     = 0x00000000
  speed-sel  SM_SPEED_SELECT_FMLA32     = 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA0      = 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA1      = 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA2      = 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA3      = 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA4      = 0x00000000
  status-opt STAT_HALF_FBPA             = 0x00000000
  status-opt STAT_DISPLAY               = 0x00000001
  status-opt STAT_DISP_HEAD             = 0x0000000f
  status-opt STAT_NVJPG                 = 0x00000001
  status-opt STAT_HALF_LTC              = 0x00000000
  status-opt STAT_FBIO                  = 0x00000003
  status-opt STAT_FBPA                  = 0x00000003
  status-opt STAT_GPC                   = 0x00000002
  status-opt STAT_PERLINK               = 0x00000000
  status-opt STAT_NVDEC                 = 0x00000006
  status-opt STAT_SEC                   = 0x00000000
  status-opt STAT_PCIE_LANE             = 0x00000000
  status-opt STAT_SPARE_FS              = 0x00000000
  status-opt STAT_FB_CONFIG             = 0x00000000
  status-opt STAT_FBP                   = 0x000000c3
  status-opt STAT_NVENC                 = 0x00000002
  status-opt STAT_GC6_ISLAND            = 0x00000000
  status-opt STAT_NVLINK                = 0x00000000
  status-opt STAT_SYS_PIPE              = 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_OFA                   = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBIO_DISABLE               = 0x00000003
  opt-dis    FBIO_DEFECTIVE             = 0x00000000
  opt-dis    FBPA_DISABLE               = 0x00000003
  opt-dis    FBPA_DEFECTIVE             = 0x00000000
  opt-dis    FBP_DISABLE                = 0x00000003
  opt-dis    FBP_DEFECTIVE              = 0x00000000
  opt-dis    PES_DISABLE                = 0x00000038
  opt-dis    PES_DEFECTIVE              = 0x00000038
  opt-dis    ROP_L2_DISABLE             = 0x0000000f
  opt-dis    ROP_L2_DEFECTIVE           = 0x00000000
  opt-dis    NVDEC_DISABLE              = 0x00000000
  opt-dis    NVDEC_DEFECTIVE            = 0x00000000
  opt-dis    NVENC_DISABLE              = 0x00000000
  opt-dis    NVENC_DEFECTIVE            = 0x00000000
  opt-dis    NVJPG_DISABLE              = 0x00000000
  opt-dis    NVJPG_DEFECTIVE            = 0x00000000
  opt-dis    OFA_DISABLE                = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    OFA_DEFECTIVE              = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVLINK_DISABLE             = 0x00000000
  opt-dis    NVLINK_DEFECTIVE           = 0x00000000
  opt-dis    SYS_PIPE_DISABLE           = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    SYS_PIPE_DEFECTIVE         = 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    DISPLAY_DISABLE            = 0x00000001
  opt-dis    DISPLAY_DEFECTIVE          = 0x00000000
  opt-dis    DISP_HEAD_DISABLE          = 0x00000000
  opt-dis    PCIE_LANE_DISABLE          = 0x00000000
  opt-dis    PCIE_LANE_DEFECTIVE        = 0x00000000
  opt-dis    PERLINK_DISABLE            = 0x00000000
  opt-dis    SEC_DISABLE                = 0x00000000
  opt-dis    GC6_ISLAND_DISABLE         = 0x00000000
  opt-dis    HALF_FBPA_ENABLE           = 0x00000000
  opt-dis    HALF_LTC_ENABLE            = 0x00000000
  opt-dis    FB_CONFIG                  = 0x00000000
  opt-dis    GEN3_SPEED_DISABLE         = 0x00000000
  opt-dis    OPT_PCIE_BOOT_GEN23_DISABLE = 0x00000000
  opt-dis    OPT_PCIE_BOOT_GEN3_DISABLE = 0x00000000
  devid      PCIE_DEVIDA                = 0x00001e37
  devid      PCIE_DEVIDB                = 0x00001e77
  devid      PCIE_MAGIC_A               = 0x00000001
  devid      PCIE_MAGIC_B               = 0x00000000
  devid      PCIE_MAGIC_C               = 0x00000000
  devid      PCIE_MAGIC_D               = 0x06600000
  tpc-def    TPC_GPC0_DEFECTIVE         = 0x00000000
  tpc-def    TPC_GPC1_DEFECTIVE         = 0x0000003f
  tpc-def    TPC_GPC2_DEFECTIVE         = 0x00000004
  tpc-def    TPC_GPC3_DEFECTIVE         = 0x00000000
  tpc-def    TPC_GPC4_DEFECTIVE         = 0x00000000
  tpc-def    TPC_GPC5_DEFECTIVE         = 0x00000000
  tpc-def    TPC_GPC6_DEFECTIVE         = 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC7_DEFECTIVE         = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FBP_DISABLE_CP             = 0x00000000
  cp-shadow  GPC_DISABLE_CP             = 0x00000000
  cp-shadow  TPC_GPC0_DISABLE_CP        = 0x00000000
  cp-shadow  TPC_GPC1_DISABLE_CP        = 0x00000022
  cp-shadow  TPC_GPC2_DISABLE_CP        = 0x00000004
  cp-shadow  TPC_GPC3_DISABLE_CP        = 0x00000000
  cp-shadow  TPC_GPC4_DISABLE_CP        = 0x00000000
  cp-shadow  TPC_GPC5_DISABLE_CP        = 0x00000000
  cp-shadow  TPC_GPC6_DISABLE_CP        = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC7_DISABLE_CP        = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FBIO_DISABLE_CP            = 0x00000000
  cp-shadow  FBPA_DISABLE_CP            = 0x00000000
  cp-shadow  NVDEC_DISABLE_CP           = 0x00000000
  cp-shadow  NVENC_DISABLE_CP           = 0x00000000
  cp-shadow  NVJPG_DISABLE_CP           = 0x00000000
  cp-shadow  ROP_L2_DISABLE_CP          = 0x00000000
  cp-shadow  OFA_DISABLE_CP             = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  PCIE_LANE_DISABLE_CP       = 0x00000000
  cp-shadow  DISPLAY_DISABLE_CP         = 0x00000000
  cp-shadow  DISP_HEAD_DISABLE_CP       = 0x00000000
  cp-shadow  SYS_PIPE_DISABLE_CP        = 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  PES_DISABLE_CP             = 0x00000000
  cp-shadow  NVLINK_DISABLE_CP          = 0x00000000
  cp-shadow  FB_CONFIG_CP_ANCHOR        = 0x00000000
  opt-dis    FEATURE_FUSES_OVERRIDE_DISABLE = 0x00000000
  PES_GPC    [ 0] 0x00000000 0x00000007 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  PES_GPC    [ 8] 0x00000000 0x00000000 0x00000000 0x00000000
  LTC_FBP    [ 0] 0x00000003 0x00000003 0x00000000 0x00000000 0x00000000 0x00000000 0x00000003 0x00000003
  LTC_FBP    [ 8] 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC    [ 0] 0x00000001 0x0000003f 0x00000004 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC    [ 8] 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC    [16] 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC    [24] 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  --- turing mirror probe (0x820xxx vs -0x800000 vs -0x7FF000; open-questions #13) ---
  word                          0x820xxx     -0x800000     -0x7FF000
  FUSECTRL                 0x40040000 0xbadf5040 0xc0040000
  EN_SW_OVERRIDE           0x00000000 0x20000000 0x00000000
  FUSEDEBUG                0x00000000 0x00000000 0x00000000
  CRC_STATUS               0xbadf5040 0xbadf5040 0xbadf5040
  FUSEWDATA_PLM            0xffffff8f 0x00000000 0xffffff8f
  FUSECTRL_PLM             0xffffffff 0x00000000 0xffffffff
  FUSEOPT_PLM              0xffffffff 0x71058113 0xffffffff
  DEBUG_FEAT_SW_OVR_EN     0x00000000 0xff000000 0x00000001
  SM_SPEED_SELECT_DP       0x00000000 0x22582245 0x00000000
  PRIVKEY_ACC_DIS          0x00000000 0xffffff8f 0x00000004
  OPT_GPC_DISABLE          0xbadf5040 0xbadf5040 0x00000002
  WDATA_WR_SECURE          0xbadf5040 0x00000000 0x00000001
  OPT_GPC_DEFECTIVE        0xbadf5040 0xbadf5108 0x00000002
  STAT_GPC                 0xbadf5040 0xbadf5040 0x00000002
  STAT_TPC_GPC0            0xbadf5040 0xbadf5040 0x00000001
  SBFE                     0xbadf5040 0x00000085 0xbadf1100
  note: mirror == primary means a bit-23 alias (both addresses valid); mirror badf while
  primary is plain means 0x820xxx exclusive; different plain values in two columns = two live banks
  --- topology (GR_TOPO / PTOP / PRI ringmaster; read-only) ---
  GR_TOPO_409604 0x00409604 = 0x08040005 (gpc_count=5 bits[4:0], rop_partitions=4 bits[20:16], fbio_slots=8 byte3, byte1=0x00 raw; anchors 06030005/08040003/08040006)
  PTOP topology 0x00022430 / 0x00022434 = GPC=6 (raw=0x00000006) TPC/GPC=6 (raw=0x00000006)
  DIE topology: TU102 = 6 GPC x 6 TPC x 2 SM (6 GPC slots; source=die table)
  STATUS_OPT_GPC 0x00021c1c = 0x00000002 disabled_mask=0x2 active_mask=0x3d active_gpc=5/6 (full-die slots)
  GPC fuse masks: OPT_GPC_DISABLE 0x00021350 = 0x00000002   OPT_GPC_DEFECTIVE 0x000215c4 = 0x00000002
  PRI ringmaster (0x0012xxxx; field decode from nvgpu PRI ringmaster hwref; badf bucketed):
    RING_ENUM_GPC 0x00120078 = 0x00000005 count=5    RING_ENUM_FBP 0x00120074 = 0x00000004 count=4
    RING_ENUM_LTC 0x0012006c = 0x00000008 count=8 (L2)    RING_ENUM_SYS 0x00120070 = 0x00000001 count=1 c_count=0
    RING_GLOBAL_CTL 0x00120060 = 0x00000000 ring_reset=0 (DEASSERTED)
    RING_COMMAND 0x0012004c = 0x00000000 cmd=0 (NO_CMD) bc_grp=0 (ALL)
    RING_START_RESULTS 0x00120050 = 0x00000001 connectivity=1 (PASS)
    RING_INTERRUPT_STATUS0 0x00120058 = 0x00000000 faults=none
    RING_INTERRUPT_STATUS1 0x0012005c = 0x00000000 gbl_write_err_gpc=0x00000000 gpc_bits=none
    RING_PRIV_LEVEL_MASK   0x001200a4 = 0xffffff8f read_prot=0xf write_prot=0x8 rd_viol=1 wr_viol=1 src_rd_ctrl=1 src_wr_ctrl=1 src_en=0xfffff (closed (stock))
    RING_RESET_PLM         0x001200a0 = 0xffffff8f read_prot=0xf write_prot=0x8 rd_viol=1 wr_viol=1 src_rd_ctrl=1 src_wr_ctrl=1 src_en=0xfffff (closed (stock))
    RING_DEBUG 0x00120068 = 0xbadf5040 [PRIV_VIOLATION]
    GPC_RS_MAP 0x001200c0..0x001200ec (12 entries): nonzero=0/12 readable=0/12 unreadable=12/12 [PRIV_VIOLATION x12] idx=[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]
  GR_GPC_WINDOW 0x00502608+0x8000*g (dense active-GPC unit index per nvdriver; UNITS low5=TPC_COUNT bits[4:0], bits[20:16]=UNK_ZCULL_COUNT; +0x0c RED_SWITCH; +0x10 MYINDEX/GPCID; read-only):
     GPC0  UNITS 0x00502608=0x00040005 tpc=5 w4=4  RED_SWITCH 0x00502614=0x00000a20 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1  MYINDEX/GPCID 0x00502618=0x00000000
     unit1->GPC2  UNITS 0x0050a608=0x00040005 tpc=5 w4=4  RED_SWITCH 0x0050a614=0x00000a20 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1  MYINDEX/GPCID 0x0050a618=0x00000001
     unit2->GPC3  UNITS 0x00512608=0x00040006 tpc=6 w4=4  RED_SWITCH 0x00512614=0x00000a20 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1  MYINDEX/GPCID 0x00512618=0x00000002
     unit3->GPC4  UNITS 0x0051a608=0x00040006 tpc=6 w4=4  RED_SWITCH 0x0051a614=0x00000a20 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1  MYINDEX/GPCID 0x0051a618=0x00000003
     unit4->GPC5  UNITS 0x00522608=0x00040006 tpc=6 w4=4  RED_SWITCH 0x00522614=0x00000a20 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1  MYINDEX/GPCID 0x00522618=0x00000004
  GR_UNIT_TPC sum=28 (readable 5/5 GPCs)  STATUS_OPT_TPC_GPC active=28/36 (MATCH)
  TOPO NOTE: GR gpc_count=5 matches STATUS_OPT_GPC active GPC count=5/6 (disabled mask 0x2); below PTOP full-die GPC count=6 as expected for disabled GPC slots
  TOPO NOTE: GR_GPC_WINDOW units are dense over active GPCs (0..5); mapped via STATUS_OPT_GPC active_mask=0x3d (unit0->GPC0,unit1->GPC2,unit2->GPC3,unit3->GPC4,unit4->GPC5)
  TOPO CHECK: no explicit conflict among readable fields (see notes for skipped checks)
  --- turing one-shot pipeline check (read-only) ---
  [FAIL] SS: FEAT_PLM=0xffffff8f SS0=0x00011000 SS1=0x00000001 READOUT=0x00000000
  [FAIL] PLM gates (0/8 OPEN, 0 UNREADABLE, 8 CLOSED):
      FEAT_PLM       = 0xffffff8f [CLOSED]
      DEBUGCTRL_PLM  = 0xffffff8f [CLOSED]
      XVE_B_PLM      = 0xffffff8f [CLOSED]
      XP3G_PLM0      = 0xffffff8f [CLOSED]
      FLOORSWEEP_PLM = 0xffffff8f [CLOSED]
      PMGR_E5C8_PLM  = 0xffffffcf [CLOSED]
      PMGR_E2B0_PLM  = 0xffffffcc [CLOSED]
      PMGR_E2B4_PLM  = 0xffffffcf [CLOSED]
  TPC die: TU102 (PMC_BOOT_0=0x162000a1 die=0x162; 6 GPC x 6 TPC x 2 SM = 36 TPC / 72 SM full die)
  [FAIL] TPC reverse shadow: active_tpcs=28 active_sms=56 (EN_SW_OVERRIDE=0x00000000; TU102 full-die baseline 72 SM)
      GPC    STATUS      OPT         CTRL        DEFECTIVE   DISABLE_CP
      GPC0   0x00000001  0x00000001  0x00000000  0x00000000  0x00000000
      GPC1   0x0000003f  0x0000003f  0x00000000  0x0000003f  0x00000022
      GPC2   0x00000004  0x00000004  0x00000000  0x00000004  0x00000004
      GPC3   0x00000000  0x00000000  0x00000000  0x00000000  0x00000000
      GPC4   0x00000000  0x00000000  0x00000000  0x00000000  0x00000000
      GPC5   0x00000000  0x00000000  0x00000000  0x00000000  0x00000000
      STAT_GPC=0x00000002
      PTOP_FS_STATUS(0x022470)=0x0000003f
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
  GPC0  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC1  [DEF] [DEF] [DEF] [DEF] [DEF] [DEF]   0 TPC / 0 SM (GPC disabled)
  GPC2  [ ON] [ ON] [DEF] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC3  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC4  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC5  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  total: 28/36 TPC active = 56/72 SM (TU102: 6 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 1 fuse/OFF (yellow), 0 RECONF (orange), 7 protected defect DEF
  cells: [ ON]=active TPC, [OFF]=fuse/OPT/CTRL disable (yellow), [REC]=RECONF cut (orange), [DEF]=OPT_TPC_DEFECTIVE|DISABLE_CP protected defect (red; orange brackets if RECONF also active), [?? ]=unreadable badf status
  [PASS] ReBAR: BAR1 base=0x1800000000 aperture=16384 MiB live_idx=14 (0xbc0=0x00000e01 cap_idx=14/14)
  VERDICT: not unlocked
  CANARY: cleared + SS gone - a reset hit this boot after the EFI handoff (expected anonymous relock)
```

</details>

## 性能对比 / Performance comparison

未验证 / not verified（本次为纯只读出厂体检，未做解锁前后对比测试）。

## 限制条件与相关记录 / Limitations and related reports

- **本报告新增了什么**：`docs/compatibility.en.md` 目前将 `Tesla T10 1e35, 1e37` 标为 🟢，未见 `10de:1e37` 的个体寄存器 dump。本文补齐了一张出厂 `Tesla T10` 的完整只读 `diag-unlock.py` 寄存器/熔丝/拓扑采样。
- **观察 vs 推测**：
  - *工具观察*：`READOUT 0x00409668 = 0x00000000 [full speed]`、全部 `SM_SPEED_SELECT_*` 熔丝为 `0x00000000`、`BAR1 = 16384 MiB`、`GEN3_SPEED_DISABLE = 0`；`GPC0.TPC0` 为 `[OFF]`（`DEFECTIVE=0, DISABLE_CP=0`）；`GPC1` 表现为 `OPT_GPC_DISABLE=0x2` / `OPT_GPC_DEFECTIVE=0x2` / `TPC_GPC1_DEFECTIVE=0x3f`，而 `TPC_GPC1_DISABLE_CP=0x22`（仅 TPC1 和 TPC5 在 CP 副本中置位）。
  - *推测 / 待验证问题*：`GPC1` 的 `TPC0/2/3/4` 是否仅因整组 GPC 被屏蔽而统一标记为 `DEFECTIVE`（类似 `#415` / CMP 50HX `D#493` 讨论的整组 GPC 场景），以及该卡上它们实际是否可用，**均未验证**。
- **未验证部分**：未尝试 UEFI 启动/TX 执行、无人值守重放、RTD3 保持性、`tpc_unlock` 或整组 GPC 实验。
- **相关记录**：`#415`（Turing 整组 GPC 两段式 PCIe FLR 解锁）、`D#493`（同核心 TU102 CMP 50HX `1e09`）。
