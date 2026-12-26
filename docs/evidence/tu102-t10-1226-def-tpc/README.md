# Tesla T10（TU102）第 5 张样本：GPC2 整 GPC 禁用 + 双 DEF；补充实验证实两处 DEF 为真实硅缺陷（2026-12-26）

> 结论：该卡 `STAT_GPC=0x00000004`（GPC2 整行禁用），活动 GPC 内两个缺口 **GPC3.TPC2** 与 **GPC4.TPC2** 都是 `[DEF]`；`tpc_unlock = all-off` 没有任何健康 `[OFF]` 可回收（28→28 TPC）。后续 Linux 单点强开（`tpc_unlock = GPC3.TPC2` / `GPC4.TPC2`）证实两处 DEF 均为真实物理缺陷，且失效层级不同：**GPC3.TPC2** 是算术/数据通路与 MMU 坏块（UEFI/GSP-RM 可初始化、58/58 `%smid` 可调度、INT32 通过，但 FP16 NaN/Inf、FP32 最大误差 51.74、Xid 31），**GPC4.TPC2** 是 PRI 总线死锁（`0xbadf2025` → Xid 120/119/154、BMC Watchdog2 硬重启）。原厂 `READOUT_1=0x00000000` 已全速，28/36 TPC = 56/72 SM 即该芯片物理可用上限。**不要用 `all-off-def` 或显式 DEF 位作为日常配置。**

## 原始读回文本（首份 ssdiag TPC 矩阵）

```text
STAT_GPC=0x00000004
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
  GPC0  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC1  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC2  [DEF] [DEF] [DEF] [DEF] [DEF] [DEF]   0 TPC / 0 SM (GPC disabled)
  GPC3  [ ON] [ ON] [DEF] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC4  [ ON] [ ON] [DEF] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC5  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  total: 28/36 TPC active = 56/72 SM (TU102: 6 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 0 active-disable OFF, 8 protected defect DEF
  cells: [ ON]=active TPC, [OFF]=active/SKU/OPT+CTRL disable (yellow), [DEF]=OPT_TPC_DEFECTIVE|DISABLE_CP protected defect (red), [?? ]=unreadable badf status
```

## 判读（首份读回）

- Die：TU102，满 die 36 TPC / 72 SM（6 GPC × 6 TPC × 2 SM）。
- 整 GPC 禁用：`STAT_GPC=0x00000004` → GPC2（bit2）整行禁用；整 GPC 的拓扑锁存在 EFI/运行时无法刷新，不能补回。
- 活动 GPC 缺口：GPC3.TPC2 `[DEF]`、GPC4.TPC2 `[DEF]`；合计 28/36 TPC active = 56/72 SM。
- `all-off` 保护边界：`safe = opt_dis & (defective | disable_cp)`；本卡 2 个活动缺口都有 DEF/CP 保护位，所以无健康 OFF 可清，`all-off` 结果仍是 28/36 TPC。
- 风险边界：本卡后续 Linux 单点强开（见下）直接证实两处 DEF 均为真实硅缺陷，不是可用收益；`all-off-def` / 显式 DEF 位仅可作诊断，绝不当日常配置。
- 放进 T10 样本分布看：目前 5 张 T10 都保持“1 个整 GPC 禁用 + 2 个活动 TPC 缺口”的 28/36 TPC 基线；其中 3 张有 1/1/2 个健康 OFF（[`../tu102-t10-tpc-unlock-samples-1225/README.md`](../tu102-t10-tpc-unlock-samples-1225/README.md)），本卡与旧 T10 为 0 OFF（两活动缺口均 DEF）。`all-off` 收益为 0/0/1/1/2 个 TPC，说明 TPC 缺口是 OFF 还是 DEF 随卡体质变化。

## 补充实验：Linux 单点强开两处 DEF（操作者 柳 迪潇，2026-12-26）

同一张卡在原厂态、零写对照、以及分别显式强开 `GPC3.TPC2` / `GPC4.TPC2` 后的完整读回、CUDA 数值验证与 dmesg 摘要。

### 原厂基线（Stock）

```text
Stock (28/36 TPC = 56/72 SM, STAT_GPC=0x00000004):
      TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
GPC0  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]  6 TPC / 12 SM
GPC1  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]  6 TPC / 12 SM
GPC2  [OFF] [OFF] [OFF] [OFF] [OFF] [OFF]  0 TPC /  0 SM (GPC disabled; DEF/CP=0x3f)
GPC3  [ ON] [ ON] [DEF] [ ON] [ ON] [ ON]  5 TPC / 10 SM
GPC4  [ ON] [ ON] [DEF] [ ON] [ ON] [ ON]  5 TPC / 10 SM
GPC5  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]  6 TPC / 12 SM
```

- 寄存器：`TPC_GPC=[0x0,0x0,0x3f,0x4,0x4,0x0]`；`FEAT_PLM=0xffffff8f`、`EN_SW_OVERRIDE=0`；`READOUT_1=0x00000000` 已为全速（9 个 `SM_SPEED_SELECT_*` 熔丝全为 0），无 Tensor 降速限制。
- CUDA / 驱动：56 SM，`56/56` 个不同 `%smid`（`0..55`）；`t10_cuda_probe.py`：FP16 `max_abs_err=0.048325` PASS、50.62 TFLOPS、`finite=True`；FP32 `max_abs_err=0.000048` PASS、8.30 TFLOPS；INT32 `0 mismatches` PASS；dmesg 无 Xid。判定：正常可用（物理上限）。
- 显示差异说明：首份 Windows ssdiag 矩阵把 GPC2 整行显示为 `[DEF]`×6；Linux 复测把整行 GPC-disabled 的 GPC2 标为 `[OFF]`×6 并附注 `(GPC disabled; DEF/CP=0x3f)`。两处对 GPC2 整 GPC disabled、0 活动 TPC、活动 GPC 缺口位于 GPC3.TPC2 与 GPC4.TPC2 的判定一致；整 GPC 禁用行不计入可回收缺口。

### Boot 1：`agitate_only` 零写对照

- UEFI 端 `ZERO BAR0 writes performed`；成功链式引导 `systemd-boot`。
- Linux 侧 56 SM；对照校验无写入通路与单卡隔离，判定：安全对照通过。

### Boot 2：`tpc_unlock = GPC3.TPC2`

- UEFI / 寄存器：`STATUS` 变为 `[0x0,0x0,0x3f,0x0,0x4,0x0]`；`TPC_GPC[3]=0`、`unit2->GPC3 tpc=6`、`GR_UNIT_TPC=29/36 (MATCH)`；`FEAT_PLM=0xffffffff`、`EN_SW=1`；28→29 TPC / 56→58 SM。
- Linux / CUDA：58 SM，`58/58` 个不同 `%smid`（`0..57`）；INT32 `0 mismatches` PASS；FP16_STRESS `finite=False`（NaN/Inf）；FP32_VALIDATE `max_abs_err=51.740295` FAIL；dmesg：Xid 31（`frigate.detecto`，`GPC2 GPCCLIENT_T1_5 FAULT_PDE`）。
- 判定：**不可用（算术 / MMU 物理坏块）**。寄存器与驱动初始化成功、全部 SM 可调度都不代表计算正确。

### Boot 3：`tpc_unlock = GPC4.TPC2`

- 冷态进入（`WPR2 lo=0x1ffffe00 hi=0x0`）；UEFI `STATUS` 变为 `[0x0,0x0,0x3f,0x4,0x0,0x0]`；28→29 TPC / 56→58 SM；`CANARY=intact`。
- OS：驱动初始化崩溃，未能上线。dmesg（`03:40:05`）：udev-worker 执行 `GSP_RM_ALLOC (0xc597)` 时发生 PRI 超时（`0x00111364:0xbadf2025`）→ Xid 120 GSP task timeout（`pc:0x5365248`）→ Xid 119 ×3 → Xid 154 → BMC Watchdog2 Hard reset。
- 判定：**不可用（PRI 死锁致 GSP 崩溃）**。

### 实测汇总

| 实测状态 | UEFI / 寄存器结果 | CUDA `driver_sm_count` / `%smid` | 计算与稳定性验证 | 最终判定 |
|---|---|---|---|---|
| 原厂出厂态 (Stock) | `TPC_GPC=[0x0,0x0,0x3f,0x4,0x4,0x0]`；`FEAT_PLM=0xffffff8f`、`EN_SW_OVERRIDE=0`；`READOUT_1=0x00000000` full speed | 56 SM；`56/56`（`0..55`） | FP16: `max_abs_err=0.048325` PASS，50.62 TFLOPS，`finite=True`；FP32: `max_abs_err=0.000048` PASS，8.30 TFLOPS；INT32: `0 mismatches` PASS；dmesg: 无 Xid | 正常可用（物理上限） |
| Boot 1 (`agitate_only`) | `ZERO BAR0 writes performed`；成功链式引导 `systemd-boot` | 56 SM | 对照校验无写入通路与单卡隔离 | 安全对照通过 |
| Boot 2 (`tpc_unlock = GPC3.TPC2`) | `STATUS` 变为 `[0x0,0x0,0x3f,0x0,0x4,0x0]`；`TPC_GPC[3]=0`；`unit2->GPC3 tpc=6`；`GR_UNIT_TPC=29/36 (MATCH)`；`FEAT_PLM=0xffffffff`、`EN_SW=1` | 58 SM；`58/58`（`0..57`） | INT32: `0 mismatches` PASS；FP16_STRESS: `finite=False`（NaN/Inf）；FP32_VALIDATE: `max_abs_err=51.740295` FAIL；dmesg: Xid 31（`frigate.detecto`，`GPC2 GPCCLIENT_T1_5 FAULT_PDE`） | 不可用（算术/MMU 物理坏块） |
| Boot 3 (`tpc_unlock = GPC4.TPC2`) | 冷态进入（`WPR2 lo=0x1ffffe00 hi=0x0`）；`STATUS` 变为 `[0x0,0x0,0x3f,0x4,0x0,0x0]`；28→29 TPC，56→58 SM；`CANARY=intact` | 驱动初始化崩溃，未能上线 | dmesg（`03:40:05`）: udev-worker 执行 `GSP_RM_ALLOC (0xc597)` 时 PRI 超时（`0x00111364:0xbadf2025`）→ Xid 120 GSP task timeout（`pc:0x5365248`）→ Xid 119 ×3 → Xid 154 → BMC Watchdog2 Hard reset | 不可用（PRI 死锁致 GSP 崩溃） |

### 补充判读

1. **两处 DEF 都是真实物理缺陷，且失效模式不同。** GPC3.TPC2 是软性/数据通路与 MMU 缺陷：可以完成 UEFI 解锁与 GSP-RM 初始化（58/58 `%smid` 均可调度、纯 INT32 通过），但 FP16 Tensor GEMM 产生 NaN/Inf、FP32 数值严重错误，并触发 Xid 31 MMU Fault。GPC4.TPC2 是硬性/PRI 总线死锁缺陷：UEFI 可解锁并交给 OS，但 Linux 驱动在 `GSP_RM_ALLOC (0xc597)` 初始化 GR 引擎时因 PRI 读无响应（`0xbadf2025`）导致 GSP RISC-V 超时挂死（Xid 120 → Xid 119 → Xid 154），触发主机 Watchdog2 60s 硬重启。
2. **读回成功只证明锁存/拓扑被打开，不证明硅片计算正确。** Boot 2 读回 58 SM、`58/58` `%smid` 且 INT32 通过，仍被 FP16/FP32 数值错误与 Xid 31 否决；因此 DEF 解锁结果不能用寄存器读回或 SM 数量作为可用性判据。
3. **原厂 56 SM 即物理可用上限。** T10 出厂 `READOUT_1=0x00000000` 已全速（9 个 `SM_SPEED_SELECT_*` 熔丝全 0），无 Tensor 降速限制；活动 GPC 内没有健康 `[OFF]` TPC。`all-off` 零收益正确，`all-off-def`/显式 DEF 仅用于诊断。
4. **整 GPC 禁用与 DEF 是两层不同边界。** GPC2 由 `STAT_GPC` 整 GPC 关闭，拓扑锁存无法在 EFI/运行时补回；两次单点强开只作用于活动 GPC 内的 DEF 位置。
5. **易失与恢复纪律。** Boot 3 已触发 BMC Watchdog2 硬重启；按安全宪法，故障/STOP 后不在同会话重试，完整断电后从原厂态重新开始。TPC fuse-shadow 状态易失，冷启动恢复原厂 28/36 TPC。不要在生产卡上复现 DEF 强开。

## Xid 官方定义（NVIDIA Xid Catalog）

来源：NVIDIA《XID Errors》文档 [Analyzing Xid Errors with the Xid Catalog](https://docs.nvidia.com/deploy/xid-errors/analyzing-xid-catalog.html)（页面标注 Last updated Dec 22, 2026；查阅于 2026-12-26）。以下保留官方英文原文并附中文摘要。

- **Xid 31 — `ROBUST_CHANNEL_FIFO_ERROR_MMU_ERR_FLT`**
  - 官方描述：**"GPU memory page fault"**。
  - 官方说明：*"This event is logged when a fault is reported by the MMU, such as when an illegal address access is made by an applicable unit on the chip. Typically these are application-level bugs, but can also be driver bugs or hardware bugs."*（MMU 报告 fault 时记录，例如芯片上某单元访问非法地址；通常是应用级 bug，但也可能是驱动或硬件 bug。）
  - 官方动作：`RESTART_APP`；按 `WORKFLOW_XID_31` 排查（`cuda-gdb` / Compute Sanitizer memcheck，或 `CUDA_DEVICE_WAITS_ON_EXCEPTION=1` 后 attach；仍无结论则报 bug）。
- **Xid 119 — `GSP_RPC_TIMEOUT`**
  - 官方描述：**"GSP RPC Timeout"**。
  - 官方说明：*"These events (119/120) may be logged when an error occurs in code running on the GSP core of the GPU and/or a timeout occurs while waiting for the GSP core of the GPU to respond to an RPC message. If this condition persists or recurs, CONTACT_SUPPORT."* 条目并注明：*"XID 154 is generated if 3 RPC timeout happens in a row."*（119/120 在 GSP 核代码错误和/或等待 GSP 核响应 RPC 超时时记录；连续 3 次 RPC timeout 会生成 Xid 154。）
  - 官方动作：`RESET_GPU`；`REPORT_ISSUE`。
- **Xid 120 — `GSP_ERROR`**
  - 官方描述：**"GSP Error"**。
  - 官方说明：与 Xid 119 共用同一条 GSP 核错误 / RPC 响应超时说明（见上）。
  - 官方动作：`RESET_GPU`；`INVESTIGATE_SW`。
- **Xid 154 — `GPU_RECOVERY_ACTION_CHANGED`**
  - 官方描述：**"GPU Recovery Action Changed"**。
  - 官方说明：*"Xid 154 will be seen in conjunction with other Xids and summarizes the recovery action required for other Xids. The string will be similar to \"Xid 154 GPU recovery action changed from 0x0 (none) to 0x2 (node Reboot Required)\" where the expected values of the text are: \"none\", \"Drain P2P\", \"Drain and Reset\", \"GPU Reset Required\", \"node Reboot Required\"."*（与其他 Xid 同时出现，汇总其他 Xid 所需的恢复动作；不是独立的硬件错误。）
  - 官方动作：按 Xid 154 报告文本执行（`XID_154`）。

对应本页实验：

- **Boot 2 的 Xid 31** 官方定义即 MMU fault（GPU memory page fault）。本卡仅在强开 `GPC3.TPC2` 后出现 FP16 NaN/Inf、FP32 误差 51.74 与 Xid 31，原厂 56 SM 无 Xid；这与该 TPC 的 MMU/数据通路物理缺陷一致，不是普通应用越界。
- **Boot 3 的 Xid 120 → Xid 119 ×3 → Xid 154** 按官方定义分别对应 `GSP_ERROR`、`GSP_RPC_TIMEOUT`、`GPU_RECOVERY_ACTION_CHANGED`。现场是驱动在 `GSP_RM_ALLOC (0xc597)` 因 PRI 读超时 `0xbadf2025` 卡住，GSP 无响应导致 RPC 超时；连续 3 次 RPC timeout 生成 Xid 154（恢复动作汇总），随后触发 BMC Watchdog2 60s 硬重启。

## 证据与缺失项

- 首份读回来源：2026-12-26 操作者提供的 ssdiag TPC 矩阵文本（本目录初始记录；无截图/loader.log）。
- 补充实验来源：同卡操作者 柳 迪潇（LiuDixiao）在 2026-12-26 提供的 Linux 端 UEFI/寄存器读回、`t10_cuda_probe.py` 数值结果与 dmesg 摘录（聊天文本；含 `03:40:05` GSP_RM_ALLOC 段）。本目录为文本档案，未附原始 `dmesg`/`loader.log`/`tx.ini`/截图文件，也未附 `t10_cuda_probe.py` 本体。
- 同系列证据：[`../tu102-t10-tpc-unlock-samples-1225/README.md`](../tu102-t10-tpc-unlock-samples-1225/README.md)（三卡 `all-off` 回收 1/1/2 TPC）；[`../tu102-t10-def-tpc-1225/README.md`](../tu102-t10-def-tpc-1225/README.md)（旧 T10 强开 DEF 后 `CUDA_ERROR_ILLEGAL_ADDRESS`）。
