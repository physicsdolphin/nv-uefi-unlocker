# Issue #513: [Report] NVIDIA DRIVE A100 PG199 (GA100, 10de:20bb) · Ubuntu 26.04 · 拓扑 / 熔丝 / RIR / PLM 扫描记录

- Author: @womawo
- Created: 2026-12-31T13:52:50Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/513
- State: OPEN
- Labels: `documentation`, `report`, `ampere`, `desktop`
- Archived: 2027-01-01

## Original body

### 工具版本 / Tool version

diag-unlock.py v0.9.12

### GPU 与平台 / GPU and platform

GPU 型号、PCI ID、显存、改卡情况: NVIDIA DRIVE-PG199-PROD , 10de:20bb, SUBSYS 10de:14a1, rev a1 (GA100 A1, PMC_BOOT_0=0x170000a1), 32 GiB HBM2e (ECC On)
VBIOS: 92.00.A0.00.01 (InfoROM G199.0600.00.02)
CPU、主板或整机型号、BIOS: AMD EPYC 7702
OS、驱动版本: Ubuntu 26.04.1 LTS (7.0.0-48-generic), NVIDIA 580.105.08 (GSP active)
显示连接、混合输出、多卡或 eGPU: 无头计算卡 (3D controller), 单卡
启动方式、Secure Boot、CSM、ReBAR: Secure Boot OFF, BAR1 16 GiB

### 操作过程 / Procedure

1. 出厂态运行 sudo python3 tools/diag-unlock.py 与 508 行熔丝转储。
2. 另行通过 GA100 SEC2 PL3 打开 15 个 Fuse/Ringmaster PLM（含 0x8200e0）后，在 DEBUGCTRL.RWL=1 下读取 8 行 RIR 宏；未执行 CMD_WRITE。

### EFI 执行结果 / EFI execution result

未验证（N/A，未运行 UEFI loader）

### 系统内验证 / In-OS verification

- **拓扑与显存**
  - `PTOP`：8 GPC × 8 TPC × 2 SM (128 SM)，12 FBP / 24 FBPA
  - `OPT_GPC_DISABLE (0x820350) = 0x44`（GPC2/6 关，活跃 96 SM），`OPT_GPC_DEFECTIVE = 0x00`
  - `TPC_GPC2_DEFECTIVE = 0x00`，`TPC_GPC6_DEFECTIVE = 0x40`（仅 GPC6.TPC6 坏，余 15 TPC / 30 SM 完好）
  - `OPT_FBP_DISABLE = OPT_FBP_DEFECTIVE = 0x852`（FBP 1/4/6/11 缺陷，活跃 8 FBP / 4096-bit）
  - `FBPA_CFG0 = 0x06981800`，`FBPA_CFG1 = 0x22779000`，`FBPA_HBM_CFG0 (0x9a038c) = 0x000000a6` (`dual_rank=0`)，`LMR (0x100ce0) = 0x20a`（32 GiB，4×4-Hi 16Gb）
  - `OPT_NVLINK_DISABLE = 0x7`，`OPT_NVLINK_DEFECTIVE = 0x0`
- **限速 / BAR1 / 温控**
  - `OPT_SS0_FUSE (0x820588) = 0x0`，`OPT_SS1_FUSE (0x82058c) = 0x0`，`FEAT_READOUT_1 (0x823818) = 0x0`
  - `0x088724 = 0x2e`，`0x088dcc = 0x80000008`，`0x088bbc (ReBAR Cap) = 0x0007fc00` (64M..16G)，`0x088bc0 (ReBAR Ctl) = 0x00000e01` (16G)
  - 温控阈值：`0x02041c = 0x55` (85°C)，`0x02044c = 0x5b` (91°C)，`0x020414 = 0x7c` (124°C)；NVML `Shutdown = 110°C`，`Slowdown / Target / Power Limit = N/A`
- **熔丝与 RIR**
  - `DSOV (0x820084) = 1`，`SBFE (0x821108) = 1`，`SECURE_FUSE_RESENSE_DIS (0x821058) = 1`，`DISABLE_FUSE_PROG = 0`
  - 508 行熔丝（`FUSE_REG_50 = 0x01fb01e8`，`rows_sha256: 39b9e6a4b2edfaafcdc760a582b5913979321c8be788edc61a1f6a3076ac8987`）：`0x000..0x0dd` OTP、`0x0de..0x123` FF 已用 (70 行)、`0x124..0x1e7` FF 全 0 (196 行)、`0x1e8..0x1fb` IFF (20 行)
  - RIR 8 行：`Row 0..6 = 0xffffffff`，`Row 7 = 0xffff0923`（0/16 空槽）；15 个 Fuse/Ringmaster PLM 全开下，re-sense / 写 `OPT_GPC_DISABLE` / `SW-IFF` 均无法改动 `0x820350` 与 `DSOV`
- **PLM（出厂态）**
  - FBPA / HBM：`0x9a0148 = 0xffffff8f`，`0x9a0168 = 0xffffffcf`，`0x9a3c7c = 0xffffffcf`，`0x9a3c80/84 = 0xffffffcf`
  - PTRIM / PMGR：`0x1321e0 = 0xffffffcf`，`0x1321e4 = 0xffffff8f`，`0x00e2b0 = 0xffffffcc`，`0x00e2b4 = 0xffffffcf`
  - FEAT / WPR：`0x823804 = 0xffffff8f`，`0x1fa7c4 / 0x1fa7cc = 0x0004cb8f`
  - NV_THERM：`0x020324 = 0xffffff8f`，`0x020328/2c/98/b4 = 0xffffffcf`，`0x02038c = 0xffffffef`，`0x0206c0 = 0xffffff8f`，`0x020800..1c (8) = 0xffffff88`，`0x020820..3c (7, 无2c) = 0xffffff8f`

### 原始证据 / Raw evidence

```text
GPU 1: NVIDIA A100-PCIE-80GB
GPU 1 PCI: 10de:20bb SUBSYS 14A110DE
GPU 1 family: outside the tu10x/ga10x/ad10x families - OUT-OF-SCOPE
GPU 1 VBIOS: 92.00.A0.00.01 (nvidia-smi)
GPU 1 driver: 580.105.08 (nvidia-smi); GSP firmware = active

PMC_BOOT_0             = 0x170000a1
PSTRAPS_SET0           = 0x00400080
PSTRAPS_SET1           = 0x82003000
PTOP topology          = GPC=8 TPC/GPC=8 FBP=12 FBPA=24
0x00823804 FEAT_PLM    = 0xffffff8f
0x0082381c SS0         = 0x02675010
0x00823820 SS1         = 0x00000007
0x00823818 READOUT_1   = 0x00000000 [full speed]
FBPA_PLM               = 0xffffff8f
AD1X_CYA               = 0x0000002e
AD1X_CFG               = 0x80000008
AD1X_BAR1_CAP_MIRROR   = 0x0007fc00
FUSE_CTRL              = 0xe0040000
FUSE_REG_50            = 0x01fb01e8
DISABLE_FUSE_PROG      = 0x00000000
OPT_GPC_DISABLE        = 0x00000044
OPT_GPC_DEFECTIVE      = 0x00000000
slot2: STATUS_TPC 0x00820c40=0x000000ff  PES 0x00820dc4=0x00000007
slot6: STATUS_TPC 0x00820c50=0x000000ff  PES 0x00820dd4=0x00000007
rows_sha256: 39b9e6a4b2edfaafcdc760a582b5913979321c8be788edc61a1f6a3076ac8987

# RIR (DEBUGCTRL.RWL=1)
RIR Row 0..6 = 0xffffffff
RIR Row 7    = 0xffff0923
```

### 性能对比 / Performance comparison

同机同驱动 (`580.105.08`)，工具：`mem_probe` / `gpu_selftest` / `gemm_probe` (`n=8192`) / `mma`。前后测试分属不同启动（调优态通过 `gpu_unlock` 开 `0x9a0168`/`0x9a3c7c` + `romOverride` 放开 VF offset 测得）。

| 项 | 出厂 (`1260 / 1404 MHz`, `+0 VF`, `REF=3`) | 调优 (`1410 / 1944 MHz`, `+300 VF`, `REF=12`) | 变化 |
|---|---:|---:|---:|
| HBM Read / Triad | `1430.7` / `1338.6 GB/s` | `1985.4` / `1858.1 GB/s` | +38.8% |
| HBM 延迟 | `340.0 ns` | `282.1 ns` | -17.0% |
| BF16 / FP16 (FP32 acc) | `228.9` / `226.5 TFLOPS` | `256.2` / `254.3 TFLOPS` | +12.0% / +12.3% |
| TF32 / FP32 | `113.9` / `15.10 TFLOPS` | `127.5` / `16.90 TFLOPS` | +11.9% |
| INT8 / INT4 MMA | `458.6` / `917.5 TOPS` | `513.1` / `1026.5 TOPS` | +11.9% |
| 稠密 BF16 功耗 | `300.1 W` | `276.0~280.5 W` | -20~24 W |
| 空载功耗 | `47.2 W` (P0) | `27.7~29.7 W` (P8) | -37~41% |

### 限制条件与相关记录 / Limitations and related reports

未跑 UEFI loader，未测 BAR1 扩容。
