> 说明：本实测报告由用户实机操作产出，并在 AI 助手协助下按仓库实测模板整理与核对；所有日志、寄存器读回与算力数据均来自本机真实采集，未臆造任何未测项。

### 摘要 / Summary

**RTX 2080 Ti 22GB 魔改卡（TU102，`10de:1e07`）** 在 **MSI Z370（dsanke 魔改 BIOS，CSM 存在）+ Windows 11 26H2 + 驱动 `621.40` LEGACY 模式（无 GSP-RM）** 下，使用官方 **`v2.3.0-rc6`**（`all-gates` 12 写金标 + `tpc_unlock = all-off`）**冷启一次全链通过**：
- **Tensor 速率解锁**：EFI 读回与同引导 Windows `ssdiag 0.9.13` 均确认 `UNLOCKED`（`SS0=0x88888888`、`SS1=0x8`、`READOUT=0x00000000 [full speed]`、`CANARY intact`）；
- **TPC 开核（1 健康 OFF + 1 缺陷 DEF）**：`GPC0.TPC0 [OFF]` 成功回收、`GPC3.TPC5 [DEF]` 自动保留，**34→35 TPC / 68→70 SM（4352→4480 CUDA）**；Windows 侧 `ssdiag` 与 CUDA `%smid`（70/70 全覆盖 `0..69`）+ 数值校验（误差 `0.000000`）全部确认；
- **Quadro 默认覆盖**：`0x409654=0x03900888`、`READOUT_0=0x000002f3 -> 0x000003c0`（`smooth`/`poly`/`twosided`/`tfq`/`ttu` 全开 QUADRO）；
- **性能验证（解锁态内对照，无锁定态基线）**：cuBLAS 11.8 `8192³` GEMM，**FP16→FP32acc 中位 `113.66 TFLOPS`** vs **FP16→FP16acc 中位 `113.79 TFLOPS`**（比值 **`0.999`**），10 s 持续压测稳态 **`112.99 TFLOPS`**（0 错误，全程 `1800 MHz` / `52.2–55.4 °C`）。

---

### 工具版本 / Tool version

- 发布包：`nv-uefi-unlocker-v2.3.0-rc6.zip`（官方 2026-12-29 刷新版，SHA-256 `d5791793de5dd36eee5cfc8e539c4330c2cea7a3aad8136addcc870b05dabb7c`）
- `BOOTX64.EFI`：`v2.3.0-rc6`（built `2026-12-29 19:08:06 +08:00`，1,947,648 B）
- 诊断工具：`ssdiag-x86_64-windows-0.9.13.exe`（SHA-256 `12ba7dac7bbe6ba4884cdcb309c8c839687c47ee6b59ab131cb57f1f86b4ddea`）
- 无本地源码改动。

---

### GPU 与平台 / GPU and platform

```text
===== ssdiag inventory v0.9.13 (read-only; no admin, no driver; disk/part GUIDs redacted) =====
OS:      Windows 11 26H2 build 26300.10251
CPU:     Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz (family 6 model 0x9e stepping 10, 6 cores / 12 threads)
BOARD:   Micro-Star International Co., Ltd. MS-7B46 Modified by dsanke (board: Micro-Star International Co., Ltd. Z370 KRAIT GAMING (MS-7B46))
BIOS:    1.B0 Modified by dsanke (08/01/2020)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 32638 MiB physical (2x16 GiB @ 3200 MT/s)
GPU 1: NVIDIA GeForce RTX 2080 Ti (22GB modded, 22528 MiB usable FB, LOCAL_MEMORY_RANGE=0x000002c9)
GPU 1 PCI: 10de:1e07 SUBSYS 24873842 BDF 01:00.0 (TU102, PMC_BOOT_0=0x162000a1)
GPU 1 family: tu10x (Turing) - IN-SCOPE
GPU 1 VBIOS: 90.02.17.00.aa (nvapi; default 300W / max 373W; MSI Afterburner Profile2 1800 MHz @ 0.850V)
GPU 1 driver: 32.0.16.2140 (621.40), dated 11-21-2026; EnableGpuFirmware unset (LEGACY mode, GSP Firmware: N/A)
GPU 1 RTD3: EnableRuntimePowerManagement = absent
GPU 1 power mapping: S0->D0 S3->D3 S4->D3 S5->D3; caps=0x00000019
PLATFORM: vulnerable-driver blocklist = ON
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot = OFF
PLATFORM: VBS status (kernel readback) = unverified (absent)
PLATFORM: Secure Launch (SystemGuard) = not provisioned
PLATFORM: SDEV table (ACPI) = absent
```

- **显示连接**：单张独立显卡 RTX 2080 Ti 接主显示器（2560×1440），机内另有 Intel UHD Graphics 630 核显。
- **启动与固件**：UEFI 引导，Secure Boot **OFF**，日志显示 `CSM PRESENT (EFI_LEGACY_BIOS_PROTOCOL installed)`（但未出现 Code 12/交棒异常），BAR1 原厂 `256 MiB`（桥预取窗仅 32-bit `0xc0000000–0xffffffff`，本次未启用 ReBAR）。

---

### 操作过程 / Procedure

1. **解锁前只读基线**：管理员运行 `ssdiag-x86_64-windows-0.9.13.exe` 采集出厂读回（确认 `NOT_UNLOCKED`、`READOUT=0x00400080`、34/36 TPC = 68 SM，其中 `GPC0.TPC0 [OFF]` 且 `DEF=0/CP=0`，`GPC3.TPC5 [DEF]` 且 `DEF=0x20/CP=0x20`）。
2. **制盘**：在目标机运行 `.\make-usbroot.ps1 -Tu10xPayload all-gates -NoInstallPrompt -NoMarkerPrompt`：
   - 自动识别 `10de:1e07 -> tu10x`，生成 `all-gates` 12 写载荷（`v67-tu10x-four-plm.bin`，`fnv1a32=0xa3e49685`）；
   - `fwimage_tu10x.bin` 走 BADGE 模式提取自本机 DriverStore（`32.0.15.9159`），所有资产 SHA-256 校验通过；
   - 写入 8 GB SD 卡（USB 读卡器，FAT32），盘根仅放 `\tx.ini`：
     ```ini
     tpc_unlock = all-off
     ```
3. **Run 1（首次实机引导与验证，2026-12-29）**：通过 Windows `Shift + 重启 → 使用设备` 选择 `UEFI: Mass Storage Device` 进入 loader，按 Enter 确认执行，自动链载 `Boot0000 (\EFI\MICROSOFT\BOOT\BOOTMGFW.EFI)` 正常进入 Windows。
4. **后续优化（Run 1 之后）**：因首次默认详细日志在慢速 USB SD 读卡器上每行刷盘约 763 ms（571 行共耗时约 242 s，而 GPU 事务本身不足 1 s），在 `\tx.ini` 中追加 `output = ultrafast`、`no_log = true`、`i_know_what_i_am_doing = 3` 用于日常使用（后续无日志快速启动未单独存档日志）。

---

### EFI 执行结果 / EFI execution result

完整事务一次全绿（571 行 `loader.log`）：

- **Layout / FWSEC**：`LOCAL_MEMORY_RANGE 0x000002c9 -> usable FB = 22528 MiB`；small-WPR 960 KiB（`wpr_start=0x57e000000`, `frts=0x57fee0000`）；`FWSEC-TU10X: WPR2 UP lo=0x57fee00 hi=0x57ffc00 after 3ms`，`MAILBOX0=0x0 frts_err=0x0000`。
- **Booter & PLM 门**：`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`、`FACTORY FEAT_READOUT_1=0x00000000`；8 扇 PLM 门全部读回 `0xffffffff [OPEN]`。
- **Quadro 覆盖**：`SELECTOR RESULT: QUADRO 0x409654=0x03900888 (was 0x00000080) READOUT_0 0x409660=0x000002f3->0x000003c0`。
- **TPC 开核**：`TPC-EDIT: PLAN auto=all-off resolved_unlock=[0x1,0,0,0,0,0,0]`、`STATUS before=[0x1,0,0,0x20,0,0,0] after=[0,0,0,0x20,0,0,0]`、`active_tpcs=34->35 active_sms=68->70`、`SHADOWS restored=8 failed=0`、`EN_SW 0x0 -> 0x1`、`RESULT OK`。
- **显示重建与交棒**：`NATIVE-GOP` 正常从影子 ROM（131,584 B）重建 2560×1440 GOP 子句柄；`POST-GOP` 与 `HANDOFF-OUT` 均验证 `tu10x:unlock=true`、`CANARY=intact(0x0164c0de/0x0165cafe)`、`dstate=D0`。

---

### 系统内验证 / In-OS verification

- **启动与驱动状态**：正常进 Windows 11 26H2 桌面，无黑屏/TDR，`Get-PnpDevice` 为 `OK (CM_PROB_NONE)`，`nvidia-smi` 显示 `621.40` WDDM 正常、`22528 MiB` 显存；MSI Afterburner 登录计划任务（`-Profile2 -q` + `/s`）正常应用且未引起回锁。
- **同引导 `ssdiag 0.9.13` 读回摘要**：
  ```text
  GR_GPC_WINDOW: GPC0 tpc=6, GPC1 tpc=6, GPC2 tpc=6, GPC3 tpc=5, GPC4 tpc=6, GPC5 tpc=6
  GR_UNIT_TPC sum=35 (readable 6/6 GPCs)  STATUS_OPT_TPC_GPC active=35/36 (MATCH)
  TOPO CHECK: GR/PTOP/ring/status GPC counts and GR-unit/status TPC counts consistent
  [PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT=0x00000000
  [PASS] PLM gates (7/8 OPEN, 1 UNREADABLE, 0 CLOSED)  # XP3G_PLM0=0xbadf1100 (EFI=0xffffffff)
  [PASS] TPC reverse shadow: active_tpcs=35 active_sms=70 (EN_SW_OVERRIDE=0x00000001)
  QUADRO 0x00409654=0x03900888  READOUT_0 0x00409660=0x000003c0 [smooth=QUADRO poly=QUADRO twosided=QUADRO tfq=ON ttu=ON] (QUADRO)
  VERDICT [turing]: UNLOCKED (override values live)
  CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
  ```
- **CUDA 侧拓扑与正确性复核（2026-12-30，重启复现解锁态后实测）**：
  - `cudaGetDeviceProperties`: `multiProcessorCount = 70`（4480 CUDA 核心）；
  - `%smid` 探针覆盖 **`70 / 70`（`smid = 0..69`）**；
  - `512×512` FP16→FP32acc GEMM 对比 CPU FP64 参考：`NaN/Inf = 0`，抽样最大绝对误差 **`0.000000`（PASS）**。

---

### 原始证据 / Raw evidence

完整脱敏日志（`loader-run1-redacted.log`、`ssdiag-before-redacted.txt`、`ssdiag-after-redacted.txt`）：https://gist.github.com/shaobo76/51e51da07955d07c6db086a9dd7b170d

<details>
<summary>关键 EFI 交棒与开核日志节选（loader-run1）</summary>

```text
[  95850ms] INFO : loader::tx_fwsec: layout: LOCAL_MEMORY_RANGE 0x000002c9 decoded usable FB = 22528 MiB (ecc=false) - driver source
[  98141ms] INFO : loader::tx_fwsec: layout heap: small-WPR 960 KiB (Turing default, Cyridd recipe) request=0xf000 heap_off=0x57e100000 wpr_start=0x57e000000 nonwpr=0x57df00000
[ 103731ms] INFO : loader::tx_fwsec: FWSEC-TU10X: *** WPR2 UP lo=0x57fee00 hi=0x57ffc00 after 3ms ***
[ 129738ms] INFO : loader::tx_booter: POST-BOOT: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 (Turing 0x4096xx block)
[ 130500ms] INFO : loader::tx_booter: POST-BOOT: FACTORY FEAT_READOUT_1=0x00000000 (0 = full speed; badf5040 = PLM still closed)
[ 132796ms] INFO : loader::tx_booter: POST-BOOT: EXTRA_PLM DEBUGCTRL_PLM=0xffffffff XVE_B_PLM=0xffffffff XP3G_PLM0=0xffffffff FLOORSWEEP_PLM=0xffffffff PMGR_E5C8_PLM=0xffffffff PMGR_E2B0_PLM=0xffffffff PMGR_E2B4_PLM=0xffffffff (readback after payload)
[ 135856ms] INFO : loader::tx: SELECTOR RESULT: QUADRO 0x409654=0x03900888 (was 0x00000080) READOUT_0 0x409660=0x000002f3->0x000003c0
[ 140444ms] INFO : loader::cmp_fuse_host: TPC-EDIT: STATUS before=[0x1,0x0,0x0,0x20,0x0,0x0,0x0] after=[0x0,0x0,0x0,0x20,0x0,0x0,0x0] active_tpcs=34->35 active_sms=68->70 STAT_GPC before=0x0 after=0x0 PTOP_FS before=0x9 after=0x9
[ 141973ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RESULT OK - active TPC 34 -> 35, SM 68 -> 70; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
[ 184146ms] INFO : loader::tx_booter: POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)
[ 188735ms] INFO : loader::tx: HANDOFF-OUT: ... canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true
```

</details>

<details>
<summary>解锁前后 TPC 矩阵对比（ssdiag 0.9.13）</summary>

```text
# Before (stock 68 SM):
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
  GPC0  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC1  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC2  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC3  [ ON] [ ON] [ ON] [ ON] [ ON] [DEF]   5 TPC / 10 SM
  GPC4  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC5  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  total: 34/36 TPC active = 68/72 SM (cuts: 1 fuse/OFF, 1 protected defect DEF)

# After (unlocked 70 SM):
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
  GPC0  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC1  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC2  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC3  [ ON] [ ON] [ ON] [ ON] [ ON] [DEF]   5 TPC / 10 SM
  GPC4  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC5  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  total: 35/36 TPC active = 70/72 SM (cuts: 0 fuse/OFF, 1 protected defect DEF)
```

</details>

---

### 性能对比 / Performance comparison

- **测试条件**：解锁态单边实测（**未在同一机器上跑锁定态 A/B 基线**；以同次启动内的 FP16 累加全速路径作为对照标尺）。工具：自编 CUDA 11.8 (`-arch=sm_75`) + `cublasGemmEx`（`cudaEventElapsedTime` 计时，25 次预热，每档 7 轮取中位数）；MSI Afterburner `Profile2` 降压锁频 **`1800 MHz @ 0.850V`**、显存 `6800 MHz`（13.6 Gbps）、功耗墙 `373 W`（注：魔改卡软件功率读数因分流偏置仅显示 ~118 W）。

| 矩阵规模 | 精度路径 | 中位数 | 峰值 | 备注 |
| --- | --- | --- | --- | --- |
| `4096³` | **FP16 Tensor (FP32 累加)** | **104.31 TFLOPS** | 106.36 TFLOPS | 解锁目标路径 |
| `4096³` | FP16 Tensor (FP16 累加) | 106.10 TFLOPS | 106.15 TFLOPS | 原厂全速对照（比值 **`0.983`**） |
| `4096³` | FP32 CUDA (`PEDANTIC`) | 15.02 TFLOPS | 15.45 TFLOPS | 纯 SIMT 对照 |
| `4096³` | INT8 Tensor (IMMA) | 162.20 TOPS | 162.42 TOPS | `OP_T, OP_N` |
| `8192³` | **FP16 Tensor (FP32 累加)** | **113.66 TFLOPS** | 113.76 TFLOPS | 解锁目标路径（70 SM 理论 129.0 TF 的 88.1%） |
| `8192³` | FP16 Tensor (FP16 累加) | 113.79 TFLOPS | 113.95 TFLOPS | 原厂全速对照（比值 **`0.999`**） |
| `8192³` | FP32 CUDA (`PEDANTIC`) | 15.75 TFLOPS | 15.75 TFLOPS | 纯 SIMT 对照（理论 16.13 TF 的 97.6%） |
| `8192³` | INT8 Tensor (IMMA) | 188.84 TOPS | 189.24 TOPS | `OP_T, OP_N` |

- **10 秒持续稳定性（`8192³` FP16→FP32acc）**：10.02 s 完成 1030 次 GEMM，稳态平均 **`112.99 TFLOPS`**（0 错误，全程 `1800 MHz`，温度 `52.2 → 55.4 °C`）。

---

### 限制条件与相关记录 / Limitations and related reports

- **未验证项**：
  - 未跑锁定态同条件 A/B 基准（以解锁态同引导内 `FP32acc / FP16acc = 0.999` + `READOUT=0x0` 佐证满速）；
  - 未测试 Quadro OpenGL 应用基准（仅确认 `0x409654/0x409660` 寄存器读回生效）；
  - 未测试 S3 / S4 休眠唤醒（本机从不使用睡眠）；
  - 未启用 ReBAR（Z370 桥预取窗口当前仅 32-bit `0xc0000000–0xffffffff`）；
  - 未测试 GSP-RM 模式（LEGACY 模式已一次通过）。
- **相关记录与新增信息**：
  - 与 #362（11GB `1e07` LEGACY 72 SM）、#363（11GB `1e07` 1 OFF+1 DEF → 70 SM）、#240（22GB 2080 Ti）及 #125 同族对照；
  - 新增信息：**22GB 魔改 2080 Ti（`10de:1e07`, VBIOS `90.02.17.00.aa`）+ Z370 魔改 BIOS（CSM 在场）+ Win11 26H2 LEGACY `621.40`** 在 `v2.3.0-rc6` 下同时落地 **SS 全速 + 70 SM 开核（`%smid` 70/70 + 零误差）+ Quadro 默认开启**，且记录了慢速 USB SD 读卡器下默认详细日志每次刷盘 ~763 ms 的引导耗时现象。
