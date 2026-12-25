# Tesla T10（TU102）三卡样本：`all-off` 回收 1/1/2 个健康 TPC，CUDA 负载实测可运行（2026-12-25）

> 结论先行：三张独立的 Tesla T10（TU102，原厂均为 28/36 TPC = 56/72 SM）
> 在 volatile TPC fuse-shadow 路径（`tpc_unlock = all-off`）下分别读回新增
> **1 / 1 / 2 个 TPC**（28→29、29、30 TPC；56→58、58、60 SM），与开解锁前
> 根据 `[OFF]`/`[DEF]` 分类的预测逐位一致；操作者实测解锁后 CUDA 负载可以
> 运行。三块卡的 `DEF` 位均未被触碰。与既有旧 T10 样本（2 个活动 DEF、0 个
> 活动 OFF，`all-off` 零收益）对照，说明同 SKU 下“缺口构成”随熔丝体质变化，
> `all-off` 只能回收健康 `[OFF]`，不能也不应打开真缺陷 `[DEF]`。

## 目标卡与共同基线

- 三块均为 **Tesla T10 / TU102**（`PMC_BOOT_0=0x162000a1`，`die=0x162`，
  6 GPC × 6 TPC × 2 SM = 36 TPC / 72 SM 满 die）。原厂读回均为
  **28/36 TPC = 56/72 SM**，`GR_TOPO 0x00409604=0x08040005`、
  `RING_ENUM_GPC 0x00120078=5`（1 个整 GPC 被熔丝关闭，另外 2 个 TPC 在活动
  GPC 内被切掉）。
- 操作：通过 UEFI 预驱动阶段的 TPC fuse-shadow 阶段（Row-0/1 re-sense +
  `EN_SW_OVERRIDE`；all-gates 12 写 payload）执行 `tpc_unlock = all-off`：
  只清活动 GPC 内的健康 `[OFF]` 位，保护 `[DEF]`，跳过 `STATUS_OPT_GPC`
  标记为整 GPC 禁用的行。
- 读回工具：Windows 侧 `ssdiag 0.9.0`（`tpc` 矩阵截图；两处截图裁切仅保留
  矩阵/活跃计数）。解锁后 CUDA 运行证据：操作者确认 CUDA 负载可以正常运行，
  另附现场 stressor 截图 `cuda-stressor-post-all-off.png`：GPU0–GPU3 四卡
  并行 FP16 GEMM 2048×2048，`inst≈52–57 TFLOPS(eqv)`，GPU0/1/2/3 均出现
  `[VERIFY] resident check #1: 8 MiB compared (L2-derived block)` 与
  `[FP16] validate | abs=6.961e-2 | rel=1.311e2 | OK`（截图未标注每张卡与
  样本编号的对应关系，也未附 `loader.log`/`tx.ini`）。同时操作者确认：
  DEF 风险臂（打开 `[DEF]`）会很快暴死，与既有 `CUDA_ERROR_ILLEGAL_ADDRESS`
  失败证据一致。

## 三卡结果汇总

| 样本 | 原厂整 GPC 禁用 | 原厂活动 GPC 内缺口 | 原厂活动 TPC / SM | `all-off` 后变化 | 解锁后活动 TPC / SM | 实机结果 |
|---|---|---|---|---|---|---|
| 样本 1 | GPC4（`STATUS_OPT_GPC=0x10`，`STAT_GPC=0x10`） | GPC0.TPC3 `[DEF]`；GPC1.TPC0 `[OFF]` | 28 / 56 | GPC1.TPC0 `[OFF]`→`[ON]`；GPC0.TPC3 仍 `[DEF]`；GPC4 整行仍 disabled | **29 / 58** | CUDA 负载可运行 |
| 样本 2 | GPC5（`STAT_GPC=0x20`；前置截图上缘未含 `STAT_GPC` 行，矩阵 GPC5 全 `[DEF]` + GPC-disabled） | GPC0.TPC0 `[OFF]`；GPC2.TPC3 `[DEF]` | 28 / 56 | GPC0.TPC0 `[OFF]`→`[ON]`；GPC2.TPC3 仍 `[DEF]`；GPC5 整行仍 disabled | **29 / 58** | CUDA 负载可运行 |
| 样本 3 | GPC0（`STAT_GPC=0x1`；GPC0 行 `STATUS/OPT=0x3f`、`DEF/CP=0x02`） | GPC1.TPC0 `[OFF]`；GPC2.TPC0 `[OFF]`；活动 GPC 内 0 `[DEF]` | 28 / 56 | GPC1.TPC0 与 GPC2.TPC0 均 `[OFF]`→`[ON]`；活动 GPC 内无 DEF；GPC0 行仍 5 OFF + 1 DEF disabled | **30 / 60** | CUDA 负载可运行 |
| 旧 T10（对照） | GPC0（`STATUS_OPT_GPC=0x1`） | GPC1.TPC4 `[DEF]`；GPC5.TPC1 `[DEF]` | 28 / 56 | 无健康 `[OFF]` 可回收（`all-off` 28→28）；强开 DEF 后 30 TPC 但 CUDA `CUDA_ERROR_ILLEGAL_ADDRESS`（见 `../tu102-t10-def-tpc-1225/`） | 28 / 56（`all-off`） | 无收益；DEF 风险臂失败 |

### 样本 1（GPC4 整行禁用）

- 原厂矩阵（`sample1-pre-all-off.png`）：GPC0 5 TPC/10 SM（TPC3 `[DEF]`）；
  GPC1 5 TPC/10 SM（TPC0 `[OFF]`）；GPC2/3/5 各 6 TPC/12 SM；GPC4 整行
  `[DEF]`（0 TPC/0 SM，GPC disabled）。合计 28/36 TPC = 56/72 SM；
  `cuts: 1 active-disable OFF, 7 protected defect DEF`。
- 解锁后矩阵（`sample1-post-all-off.png`）：GPC1.TPC0 变 `[ON]`；
  GPC0.TPC3 仍 `[DEF]`；GPC4 仍 disabled；GPC0 5 TPC/10 SM，GPC1 6 TPC/12 SM。
  合计 **29/36 TPC = 58/72 SM**；`cuts: 0 active-disable OFF, 7 protected
  defect DEF`。`STAT_GPC=0x00000010` 未变（整 GPC 禁用不变）。
- 原厂拓扑块读回：`GR_TOPO=0x08040005`、`RING_ENUM_GPC=0x5`、`PTOP=6 GPC /
  6 TPC/GPC`、`GR_GPC_WINDOW` 稠密 unit 0..4 的 TPC 计数 `5,5,6,6,6`（映射
  物理 GPC0,1,2,3,5），unit5 为越界 `FLOORSWEPT`，sum=28。原厂 `FEAT_PLM=
  0xffffff8f`、`EN_SW_OVERRIDE=0`，为未解锁基线。

### 样本 2（GPC5 整行禁用）

- 原厂矩阵（`sample2-pre-all-off.png`）：GPC0 TPC0 `[OFF]`（5 TPC/10 SM）；
  GPC1/3/4 全 `[ON]`（各 6/12）；GPC2 TPC3 `[DEF]`（5 TPC/10 SM）；GPC5 整行
  `[DEF]`（0/0，GPC disabled）。合计 28/36 TPC = 56/72 SM；
  `cuts: 1 active-disable OFF, 7 protected defect DEF`。
- 解锁后矩阵（`sample2-post-all-off.png`）：GPC0.TPC0 变 `[ON]`（GPC0
  6/12）；GPC2.TPC3 仍 `[DEF]`（GPC2 5/10）；GPC5 仍 disabled；其余全 ON。
  合计 **29/36 TPC = 58/72 SM**；`cuts: 0 active-disable OFF, 7 protected
  defect DEF`。`STAT_GPC=0x00000020`（GPC5 整行禁用）。

### 样本 3（GPC0 整行禁用）

- 原厂矩阵（`sample3-pre-all-off.png`）：GPC0 整行 disabled（`[OFF][DEF]
  [OFF][OFF][OFF][OFF]`，`STATUS/OPT=0x3f`、`DEF/CP=0x02`，0/0）；GPC1
  TPC0 `[OFF]`（5/10）；GPC2 TPC0 `[OFF]`（5/10）；GPC3/4/5 全 ON（各 6/12）。
  合计 28/36 TPC = 56/72 SM；`cuts: 2 active-disable OFF, 1 protected defect
  DEF, 5 TPC in GPC-disabled rows`。
- 解锁后矩阵（`sample3-post-all-off.png`）：GPC1 与 GPC2 的 TPC0 均变
  `[ON]`（各 6/12）；GPC0 仍整行 disabled（5 OFF + 1 DEF，0/0）；GPC3/4/5
  不变。合计 **30/36 TPC = 60/72 SM**；`cuts: 0 active-disable OFF, 1
  protected defect DEF, 5 TPC in GPC-disabled rows`。`STAT_GPC=0x00000001`
  未变（GPC0 整行禁用不变）。

## 四卡解锁后总报告与“整 GPC 裁切”判读

`four-card-post-unlock-report.txt` 是四张 T10 在同一台机器上的解锁后
`ssdiag inventory v0.8.40` 全量报告（2592 行，203270 B）。四卡身份完全一致：
`10de:1e37` / `SUBSYS 137010DE` / VBIOS `90.02.41.00.01` / driver `581.94`
（LEGACY 模式），BDF 04/01/02/03:00.0，BAR1 均 16384 MiB。报告状态：
四卡均 `EN_SW_OVERRIDE=1`、`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、
`SS1=0x8`、`READOUT=0`、7/8 PLM OPEN（`XP3G_PLM0` 为 OS 读回毒值
`0xbadf1100`）、`CANARY intact`、`VERDICT [turing]: UNLOCKED`。

| 报告 GPU / BDF | 对应样本 | `STATUS_OPT_GPC` / `OPT_GPC_DISABLE` | 整 GPC 禁用位置 | 解锁后活动 TPC / SM | 活动 GPC 内剩余 DEF |
|---|---|---|---|---|---|
| GPU 1 / 04:00.0 | 样本 3 | `0x01` / `0x01` | GPC0（行 `STATUS/OPT=0x3f`，`DEF/CP=0x02`） | **30 / 60** | 0（GPC0 行内另有 1 个 DEF，但整 GPC disabled） |
| GPU 2 / 01:00.0 | 旧 T10（对照） | `0x01` / `0x01` | GPC0（行 `STATUS/OPT=0x3f`，`DEF/CP=0x01`） | **28 / 56** | 2（GPC1.TPC4、GPC5.TPC1；`all-off` 无 OFF 可回收） |
| GPU 3 / 02:00.0 | 样本 2 | `0x20` / `0x20` | GPC5（行 `STATUS/OPT/DEF/CP=0x3f`） | **29 / 58** | 1（GPC2.TPC3；其余 DEF 在禁用 GPC5 行） |
| GPU 4 / 03:00.0 | 样本 1 | `0x10` / `0x10` | GPC4（行 `STATUS/OPT/DEF/CP=0x3f`） | **29 / 58** | 1（GPC0.TPC3；其余 DEF 在禁用 GPC4 行） |

**“切掉一个整 GPC 是故意的”判读：**

- **四卡 4/4 都恰好只有一个整 GPC 被 GPC 级熔丝关闭**：`OPT_GPC_DISABLE`
  分别是单 bit `0x01/0x01/0x20/0x10`，与 `STATUS_OPT_GPC` 的 disabled mask
  逐位一致；对应整行 TPC 的 `STATUS/OPT` 均为 `0x3f`。
- **拓扑完全一致**：四卡 `GR_TOPO 0x00409604=0x08040005`（GPC_COUNT=5）、
  `RING_ENUM_GPC 0x00120078=5`、`PTOP=6 GPC × 6 TPC/GPC`、
  `RING_ENUM_FBP=4`、`RING_ENUM_LTC=8`、`PTOP_FS_STATUS 0x022470=0x3f`。
  每卡都是从 6 个物理 GPC 中固定裁掉 1 个，而不是随机出现 0/2 个 GPC
  丢失或不同 GPC 数。四卡基线也恒为 28 TPC（5×6 − 2 个活动 TPC 缺口），
  支持“整 GPC + 2 TPC = 28 TPC 基线”是 SKU/产品化裁切配置，而非偶发缺陷。
- **禁用位置会变，但形式不变**：禁用位置分别为 GPC0、GPC0、GPC5、GPC4；
  禁用行的 `DEF/CP` 有的是整行 `0x3f`（样本 1/2），有的只有单个 DEF 位
  （样本 3 为 TPC1、旧 T10 为 TPC0），说明“整 GPC 关闭”由独立的 GPC 级
  mask 决定，不是由 TPC DEF 位推出来的。活动 GPC 内另外 2 个 TPC 缺口的
  OFF/DEF 组成则因卡而异（旧 T10 2 DEF、样本 1/2 各 1 OFF+1 DEF、
  样本 3 2 OFF），正好解释 `all-off` 可回收 0/1/1/2 个 TPC。
- **工程边界**：无论这是明确的 SKU 分级还是同批统一的 fuse 配置，结论相同：
  每卡都有且只有一个整 GPC 被 GPC 级熔丝禁用，EFI/运行时无法把它加入
  GR/PRI 拓扑（见 `../tu102-t10-gpc0-topology-1225/`），可回收的只有活动
  GPC 内的健康 `[OFF]`。四卡总报告中的 `GPC fuse masks` 行仍是 0.8.40 的
  旧地址误读（`0x00020350/0x000205c4` 显示 badf）；真实 GPC mask 见同报告
  `--- turing mirror probe ---` 的 `OPT_GPC_DISABLE` 行
  （0x21350）。

## 证据文件

| 文件 | 内容 | 尺寸/字节 | SHA-256 |
|---|---|---|---|
| [`sample1-pre-all-off.png`](sample1-pre-all-off.png) | 样本 1 原厂全屏 `ssdiag`（拓扑块 + TPC 矩阵） | 1848×1398 / 390042 B | `585e20f05a3ad9236843baf2ecdf441c7d44f2fd9ce11e11daf1ecec287a4895` |
| [`sample1-post-all-off.png`](sample1-post-all-off.png) | 样本 1 `all-off` 后 TPC 矩阵（29 TPC / 58 SM） | 1401×370 / 205491 B | `069efbc10d89fb0708c3e842ff22ec577d1118ec8fcd804e1594412e1fd6ee6e` |
| [`sample2-pre-all-off.png`](sample2-pre-all-off.png) | 样本 2 原厂 TPC 矩阵（28 TPC / 56 SM） | 1369×409 / 238029 B | `8fa33fcebb4398c56fb99e98555ad12f20225d139da4863bac1fcb1a192bfb61` |
| [`sample2-post-all-off.png`](sample2-post-all-off.png) | 样本 2 `all-off` 后 TPC 矩阵（29 TPC / 58 SM） | 1422×463 / 272219 B | `461f9ccc5a07443b0037c3c80326be6e388fa6d26e8368e1d54fa0a97b9cab1e` |
| [`sample3-pre-all-off.png`](sample3-pre-all-off.png) | 样本 3 原厂 TPC 矩阵（28 TPC / 56 SM） | 1393×729 / 418742 B | `9c181163f5956f3c748bb45bcd2b7d0bff9e1086e8316059f8ec8c581b03f730` |
| [`sample3-post-all-off.png`](sample3-post-all-off.png) | 样本 3 `all-off` 后 TPC 矩阵（30 TPC / 60 SM） | 1414×451 / 276281 B | `cd16b458e96a1e4ee6831279362f00a02ec47039298632182af8423dc831db9d` |
| [`cuda-stressor-post-all-off.png`](cuda-stressor-post-all-off.png) | 开核后现场 CUDA stressor 截图：GPU0–GPU3 四卡并行 FP16 GEMM 2048，`inst≈52–57 TFLOPS(eqv)`，resident L2 verify 与 FP16 validate 全 `OK` | 1280×786 / 1050297 B | `ce462bbcfeea68542290ea3bc3922b98c61b49594ca821ba81cb7147cf295dfa` |
| [`four-card-post-unlock-report.txt`](four-card-post-unlock-report.txt) | 四卡解锁后 `ssdiag inventory v0.8.40` 全量总报告（四卡身份、GPC/TPC 矩阵、PLM/SS/拓扑/ReBAR；2592 行） | 2592 行 / 203270 B | `074409be36e615ef8f3b1bcafc602cb8a690c47a080c382796e6c09a5b4f38b6` |

## 判读

1. **读回是唯一执行判据，三卡结果与预测逐位一致。** 预读矩阵中的活动
   `[OFF]` 个数分别为 1/1/2；解锁后新增 `[ON]` 恰好就是这些位置
   （样本 1：GPC1.TPC0；样本 2：GPC0.TPC0；样本 3：GPC1.TPC0 与
   GPC2.TPC0）。`[DEF]` 数量在解锁前后不变（7/7/1），说明 `all-off` 的
   `safe = opt_dis & (defective | disable_cp)` 保护边界生效。
2. **同 SKU 的体质差异。** 四块 T10 都是“1 个整 GPC disabled + 2 个额外
   TPC 缺口”的 28/36 TPC 基线，但额外缺口的性质不同：旧 T10 为 2 个 DEF
   （0 个可回收），新样本为 1 OFF+1 DEF、1 OFF+1 DEF、2 OFF（可回收
   1、1、2 个 TPC）。这解释了同一 SKU 上 `all-off` 收益从 0 到 +2 TPC
   的波动，也再次说明不能把 DEF 当 SKU 分档打开。
3. **整 GPC 禁用行不参与解锁。** 样本 1/2/3 的 `STAT_GPC` 分别保持
   `0x10`、`0x20`、`0x01`，整 GPC 禁用行（含样本 3 的 5 OFF + 1 DEF）保持
   原样；自动规划跳过被 `STATUS_OPT_GPC` 标记禁用的 GPC。整 GPC 的拓扑锁存
   负结果仍适用（见 `../tu102-t10-gpc0-topology-1225/`），不要在活动 GPC
   之外做 `gpc_unlock` 尝试。
4. **截图中的旧 ssdiag 显示 bug（与矩阵无关）。** `sample1-pre-all-off.png`
   的 `GPC fuse masks` 行显示 `OPT_GPC_DISABLE 0x00020350 = 0xbadf5040
   [PRIV_VIOLATION]` / `OPT_GPC_DEFECTIVE 0x000205c4 = 0xbadf5108 [BADF]`，
   以及 `TOPO WARN` 把 GR 稠密 unit5 当物理 GPC5、把 `PTOP full-die GPC
   count=6` 当冲突——这是 0.9.0 拓扑块的两个显示 bug：Turing GPC mask 地址应
   为 `0x00021350`/`0x000215c4`（`0x820350/0x8205c4 - 0x7FF000`），且 GR
   unit 按 active GPC 稠密编号并经 active mask 映射物理 GPC。TPC 矩阵、
   `[OFF]`/`[DEF]` 分类与 active/cut 计数不受影响；同一提交已修正
   `tools/ssdiag/main.rs` 与 `tools/diag-unlock.py` 并补充回归测试。
5. **CUDA 可运行、DEF 不可运行。** 开核后现场 stressor 四卡并行跑 FP16
   GEMM 与 L2 resident verify，吞吐约 52–57 TFLOPS(eqv)、validate 全 `OK`；
   操作者同时确认打开 `[DEF]` 的风险臂会很快暴死，与旧 T10 的
   `CUDA_ERROR_ILLEGAL_ADDRESS`（`../tu102-t10-def-tpc-1225/`）一致。结论：
   `all-off` 回收健康 `[OFF]` 可用于实际负载，`all-off-def` 仍只能诊断。
6. **易失与恢复。** 解锁状态仅本上电周期有效（FLR 后存活、断电即失），每次
   引导需重放；实验结束后正常重启/断电即恢复原厂 28/36 TPC。不要在同会话
   反复重试失败/未验证 FLR 的事务。

## 缺失项

- 未附每块卡具体的 PCI ID/BDF、VBIOS 版本与子系统 ID（三块均只由 ssdiag
  读回确认 TU102 die 与 `PMC_BOOT_0`）；
- 未附 `loader.log`/`tx.ini`/U 盘配置；stressor 仅有截图，未附完整控制台
  文本/每 GPU 与样本编号的映射，也未记录 CUDA `%smid`/驱动报告 SM 数；
- 补全这些工件后可升级为完整全链证据；当前结论由读回矩阵、CUDA stressor
  截图与操作者现场确认共同支撑。
