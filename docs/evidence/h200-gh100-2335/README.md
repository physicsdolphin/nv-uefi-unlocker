# 双卡 H200（GH100，`10de:2335`）只读扫描——家族识别、完整只读面、0.9.7 复扫与 fuserows 评估（业主采集，2026-12-28）

环境：Ubuntu 24.04.5 LTS（kernel `7.0.0-44-generic` x86_64）/
2 × Intel Xeon Platinum 8568Y+（96C/192T）/ 2 TiB RAM /
Lenovo WenTian WA5480 G3（BIOS `t8e104u-1.86`）/ Secure Boot OFF /
NVIDIA UNIX 580.173.02（GSP firmware active）。两张同型卡
（SUBSYS `18BE10DE`，BDF `16:00.0` / `38:00.0`），只读采集，无写入。

原始输出：
- 首采（Hopper 映射前；家族识别、拓扑、ReBAR/link、电源）：
  [diag-unlock-2x.txt](diag-unlock-2x.txt)
- 完整只读扫描（Hopper 映射后，两卡各一份，共 1284 行；业主原始
  `H200_full.txt` 去掉 shell 提示行）：
  [diag-unlock-full-2x.txt](diag-unlock-full-2x.txt)
- 0.9.7 修正后复扫（两卡，共 1269 行；0.9.7 现场验证）：
  [diag-unlock-0.9.7-2x.txt](diag-unlock-0.9.7-2x.txt)

## 首采要点（两卡逐字节一致）

| 字段 | 读数 | 解读 |
|---|---|---|
| `PMC_BOOT_0` | `0x180000a1` | die `0x180` = **GH100 / Hopper**（`nv_arch.h` HOPPER=0x180） |
| `GR_TOPO_409604` | `0x180c0008` | `gpc_count=8`（bits[4:0]）、`rop_partitions=12`（bits[20:16]）、`fbio_slots=24`（byte3）、byte1=0；与 PTOP GPC=8 一致。解码锚只在 TU10x/GA10x/AD10x 定标过，Hopper 语义按原始字保留 |
| `PTOP 0x022430/0x022434` | `8` / `9` | GPC=8；TPC/GPC 原始值 **9**，工具旧边界 `1..=8` 把它印成 `n/a`。8 GPC × 9 TPC × 2 SM = 144 SM 满 die；H200 132 SM 已在完整扫描的 TPC 矩阵中确认（见下） |
| `RING_ENUM_GPC/FBP/LTC/SYS` | `8 / 12 / 24 / 1` | `0x00120070 = 0x00100401`（count=1, c_count=1）；GR/ring 枚举都报 8 GPC |
| `RING_START_RESULTS` | `0x00000001` | connectivity PASS；`RING_GLOBAL_CTL/COMMAND/INTR0/INTR1` 全 0，`RING_DEBUG` INVALID |
| `RING_PRIV_LEVEL_MASK` / `RING_RESET_PLM` | `0xffffff8f` / `0xffffff8f` | 均 closed (stock)，读 0xf / 写 0x8 |
| `GPC_RS_MAP 0x1200c0..ec` | 可读 8/12，idx **8,9,10,11** = `PRIV_VIOLATION`（`0xbadf5040`） | 12 槽是 Ada 宽度；GH100 只有 8 GPC，后半 4 槽不存在/无解码 |
| config-space ReBAR | cap `@0x0134`，1 个 resizable BAR；`BAR2` 支持 256G..64M，current `262144 MiB` (size_idx 18) | 256 GiB 孔径；与 H200 141 GiB HBM 的驱动/产品层显存划分是不同测量面 |
| 链路 | `LnkCap` max Gen5 x16，`LnkSta` Gen5 x16，`LnkCtl2` TLS Gen5 | — |
| XVE reset window | config `0x700 = 0x00000000` | 无 XVE reset-control 窗口 |
| 电源 | 两卡 PMCSR D0，root port 15:01.0 / 37:01.0 D0 | 导轨在位；Linux `power/control=auto`，`DynamicPowerManagement=3`（RTD3 提示照常打印；本卡无解锁态可丢） |

## 完整只读扫描要点（两卡；0.9.6 首轮与 0.9.7 复扫一致）

### 家族与身份

- inventory：两卡均识别为 `hopper (GH100 H100/H200) - OUT-OF-SCOPE`。
- `PMC_BOOT_0 = 0x180000a1`；核心块显示 `FB_SIZE_MIB = 0x0002319b`
  （140,443 MiB ≈ 137 GiB 可见 FB 报告面）、`PSTRAPS` BAR1 64MiB / BAR0 16MiB /
  BAR3 2×BAR0。
- 每卡 PDI（`0x820344/48`）不同：`16:00.0` 为
  `0x2338dcc86d387a35`，`38:00.0` 为 `0xebae3eefb41f7b0c`。
- `CANARY_A/B = 0x00000000/0x0000487a`（卡1）、
  `0x00000000/0x07ab9fe5`（卡2）→ 状态 `other`：从未运行过 loader，
  不是可读性故障（见下“同日修正”）。

### FEAT 簇（共享 0x823xxx 假设成立）

| 寄存器 | 卡1 `16:00.0` | 卡2 `38:00.0` | 解读 |
|---|---|---|---|
| `FEAT_OVR_PLM 0x00823804` | `0xffffff8f` | `0xffffff8f` | closed (stock)，PL0 不可写 |
| `FEAT_OVR_SM_SPD 0x0082381c` | `0x26120146` | `0x14100113` | 非解锁值（目标 `0x88888888` 不在位）；逐卡 binning/shadow 值 |
| `FEAT_OVR_SM_SPD_1 0x00823820` | `0x00000007` | `0x00000007` | 非解锁值（目标 `0x8` 不在位） |
| `FEAT_READOUT_1 0x00823818` | `0x00000000` | `0x00000000` | full speed（全 0） |
| `FUSE_VER_DECODE` | `0x00000001` | `0x00000001` | — |
| `FUSE_OPT_FEATURE_OVR`（即 `0x008203f0`） | `0x00000000` | `0x00000000` | 总开关 0（override 域存在前提） |

### 熔丝控制器与保密状态

| 字段 | 两卡读数 | 解读 |
|---|---|---|
| `FUSECTRL 0x00820000` | `0xe0040000` | idle（state=4, cmd=IDLE） |
| `FUSEADDR 0x00820004` | `0x00000000` | 复位态 |
| `FUSE_REG_50/54` | `0x039b038f` / `0x000000a8` | — |
| `FUSEDEBUG 0x00820060` | `0x00400000` | — |
| `CRC_STATUS` | `0x54555555` | 低字节 `0x55` |
| `IFF_RECORD 0x00820050` | `0x039b038f` | rows 911..923（报告 924 rows；GA100 域 222..511，consumer die 可扩展） |
| `FUSEWDATA_PLM 0x008200f4` | `0xffffff8f` | closed (stock) |
| `FUSECTRL_PLM 0x008200f8` | `0xffffff8f` | closed (stock)；**bit4=0（PL0/host 写关闭）** |
| `FUSEOPT_PLM 0x008200fc` | `0xffffffff` | OPEN（仅 FUSEOPT/SS 选项门；不控制 FUSEADDR） |
| `DISABLE_FUSE_PROG_STAT` / `OPT_GPC_DISABLE` / `OPT_GPC_DEFECTIVE` | `0xbadf5040` | PRIV_VIOLATION（PLM 挡住或该块不在此 die 解码） |

### TPC 矩阵（132/144 SM 确认）

- 两卡一致：`GH100` 8 GPC × 9 TPC × 2 SM；**66/72 TPC active = 132/144 SM**。
- 6 个 OFF TPC 全部是每 GPC 的 `TPC6`：GPC1、GPC2、GPC3、GPC4、GPC6、GPC7；
  GPC0 与 GPC5 为 9/9。
- 分类：`0 fuse/OFF (yellow), 0 RECONF (orange), 0 DEF (protected), 6 OFF with DEF/CP map n/a`。
  `RECONF` 仅 GPC6 读到 `0x00010301`（其余 GPC `badf5040`），`OVR` 全 0，
  `STAT_GPC=0x00000000`，`PTOP_FS_STATUS(0x022470)=0x00000001`。
- 6 个 OFF 所在 GPC 的 `OPT_TPC_DISABLE/OPT_TPC_DEFECTIVE/DISABLE_CP` 均读
  `0xbadf5040`（PLM 挡住或未映射），因此不能在只读态把这 6 个 OFF 判定为
  “可恢复 DEF/CP 候选”；它们只是被 OPT/CTRL 层关掉的 TPC。

### GR_GPC_WINDOW 步长发现（场测修正）

完整扫描时工具仍按 Ampere/Ada 的 dense `0x8000` 步长读 8 个 GPC：
- 偶数槽读到可信记录：`0x502608=0x44244869`（tpc=9）、
  `0x512608=0x30004808`（tpc=8）、`0x522608=0x30004808`（tpc=8）、
  `0x532608=0x30004808`（tpc=8），RED_SWITCH 均为 `0x00000a20`
  （POWER_GPC=1, ENABLE_GPC=1），MYINDEX 依次 `0..3`。
- 奇数槽（`0x50a608/0x51a608/0x52a608/0x53a608`）全是垃圾：
  `0x3a/0x41/0x35/0x36`、RED_SWITCH=0、MYINDEX=`0x002000f0`，导致
  `GR_UNIT_TPC sum=103` 与 `STATUS_OPT_TPC_GPC active=66` 假 MISMATCH。
- 判读：GH100 的 GR_GPC_WINDOW 用 **物理槽 `0x10000` 步长**（8 GPC 槽），
  不是 dense `0x8000`；`gr_plan` 同样回到 legacy `0x10000` 8 槽布局。
  同日 0.9.7 修正并加了回归测试。

### 0.9.7 复扫验证（2026-12-28）

八个物理槽均读到可信记录（两卡逐字节一致）：

| 槽 | 地址 | UNITS | tpc | MYINDEX/GPCID |
|---|---|---|---|---|
| GPC0 | `0x00502608` | `0x44244869` | 9 | `0x00000000` |
| GPC1 | `0x00512608` | `0x30004808` | 8 | `0x00000101` |
| GPC2 | `0x00522608` | `0x30004808` | 8 | `0x00002202` |
| GPC3 | `0x00532608` | `0x30004808` | 8 | `0x00002303` |
| GPC4 | `0x00542608` | `0x30004808` | 8 | `0x00002404` |
| GPC5 | `0x00552608` | `0x30004808` | 8 | `0x00000505` |
| GPC6 | `0x00562608` | `0x30004808` | 8 | `0x00000606` |
| GPC7 | `0x00572608` | `0x30004809` | 9 | `0x00002707` |

- 全部 `RED_SWITCH = 0x00000a20`（POWER_GPC=1, ENABLE_GPC=1, UNK11=1）；
  原先奇数 dense 槽的垃圾读数消失（`sum=103` 不再出现）。
- 合计：`GR_UNIT_TPC sum=66 (readable 8/8 GPCs)` 与
  `STATUS_OPT_TPC_GPC active=66/72` **MATCH**；两卡完全一致。
- 仍保留两条逐 GPC 警告（两卡同样）：
  `GR unit GPC5 TPC_COUNT=8 != STATUS_OPT_TPC_GPC active=9`；
  `GR unit GPC7 TPC_COUNT=9 != STATUS_OPT_TPC_GPC active=8`。
  即 GR 窗口计数向量 `[9,8,8,8,8,8,8,9]` 与 STATUS 向量
  `[9,8,8,8,8,9,8,8]` 只在 GPC5/GPC7 两槽互换：GPC5 的 GR 比 STATUS
  少 1，GPC7 的 GR 比 STATUS 多 1，总数 66 一致。
  H100 双卡扫描（[../h100-gh100-2330](../h100-gh100-2330/README.md)）
  给出交叉证据：H100 卡2 同样只在 GPC5/GPC7 出现该差异，H100 卡1
  因 GPC5/GPC7 同为 9 TPC 而不显现。三张卡共同支持 GH100 的
  GR_GPC_WINDOW 与 `STATUS_OPT_TPC_GPC` 数组在 GPC5/GPC7 存在固定
  槽位置换（或编号顺序差异），不是随机故障，也不影响 66/72 总数。
- 0.9.7 其余输出修正均现场确认：
  `FUSEOPT_PLM 0xffffffff (OPEN)` 不再带 `[NO_DECODE]`；
  `FUSEROWS PRECHECK` 行出现（`FUSECTRL_PLM 0x008200f8=0xffffff8f bit4=0
  -> host FUSEADDR writes CLOSED (PLM-gated): row dump cannot latch`）；
  `CANARY` 变为 `rewritten to third values ... (no unlock was armed on this
  boot)`；`gr_plan` 输出 8 个物理槽（`gate 0x500420+0x10000*slot` 仅
  slot0=`0x80000000`，其余 `badf2500`）；`GR_UNIT_TPC` 无 total 假 MISMATCH。
  ReBAR pipeline 的 `[FAIL] ... BAR1 ... aperture=1 MiB` 仍为 BAR1-only
  已知限制（config-space 解码仍正确显示 BAR2 256 GiB）。

### 其他观测与工具瑕疵（均已在 0.9.7 修正或记为已知限制）

- `ReBAR pipeline` 仍打印 `[FAIL] ... BAR1 base=... aperture=1 MiB`：这是
  工具只检查 BAR1 的已知限制；config-space 解码已正确显示 H200 的可调
  BAR 是 `BAR2`（256 GiB, size_idx 18）。不要把该 `[FAIL]` 当作 H200 的
  ReBAR 结论。两卡同型。
- `FUSEOPT_PLM 0xffffffff` 在 0.9.6 被误加 `[NO_DECODE]`（PLM 行不应套
  badf 标签）；0.9.7 已去掉该标签。
- `CANARY: unreadable - BAR0 reads poisoned` 是 0.9.6 对
  `("other", False)`（非解锁且非 0/0 的可写继电值）缺少消息模板所致；
  0.9.7 改为 “rewritten to third values ... (no unlock was armed on this
  boot)”。H200 从未运行 loader，不应期待 canary 是 armed 值。
- `GR_TOPO` 与 PTOP 一致性：GPC=8 / TPC=9 / FBP=12 / FBPA=24，两卡一致。

## `--fuserows` 评估（结论：只读扫描阶段**不能**用 `--fuserows`）

`--fuserows` 是写模式，必须向 `FUSEADDR` 写行号来锁存 `FUSEDATA`。
两卡现场读数给出直接阻断证据：

1. **`FUSECTRL_PLM 0x008200f8 = 0xffffff8f`，bit4=0**：
   `PLM_PL0_WE` 明示 host/PL0 级写未开启。`FUSEADDR` 的写被 PLM 过滤静默
   丢弃；只有 PL3/heavy-secure 固件能写 `FUSECTRL_PLM`，而本仓没有 Hopper
   的 booter/载荷路径，主机侧无法打开该门。
2. **只有 `FUSEOPT_PLM 0x008200fc = 0xffffffff`（OPEN）**：这是 FUSEOPT/
   SS 选项前瞻门，不控制 `FUSECTRL`/`FUSEADDR`。
3. **守卫字看起来会“通过”**：`FUSECTRL=0xe0040000`（idle）、`FUSEADDR=0`、
   `FUSEDEBUG=0x00400000`、`CRC_STATUS=0x54555555`（低字节 `0x55`）、
   `IFF_RECORD=0x039b038f`。但行 0 可能因复位态 `FUSEADDR=0` 假通过；
   行 ≥1 的 `FUSEADDR` 写不会锁存，后续读回只会重复/垃圾。这与 GB20x
   Pro 6000 的 `FUSECTRL_PLM` 关闭情形同类——失败点在写锁存而非守卫。
4. **工具策略**：0.9.6/0.9.7 对 Hopper 的 `--fuserows` 在进入写路径前显式
   `REFUSED`（`rc=1`，不执行任何写）；0.9.7 另在报告里打印
   `FUSEROWS PRECHECK: FUSECTRL_PLM 0x008200f8=0xffffff8f bit4=0 -> host
   FUSEADDR writes CLOSED (PLM-gated): row dump cannot latch (GB20x-style)`。
   0.9.8 增加了按业主 2026-12-28 授权的 H100 例外（仅 `10de:2330` 且
   `FUSECTRL_PLM` bit4=1）；H200 `10de:2335` 与 closed-PLM Hopper 仍拒绝。

只读替代：完整 `--fuse-window`/PDI/只读 fuse 字典已由默认扫描覆盖；
`--prom-bit` 只读取 VBIOS 镜像元数据，不能替代物理 fuse 行 dump。结论：
**H200 上不要运行 `--fuserows`（包括 `=A-B` 范围）；读回不会有新信息，
且有把错误行值当成 fuse 数据的风险。**

## 同日工具改动（0.9.6 → 0.9.7）

- Hopper 映射到共用 `0x823xxx` FEAT 簇；GH100 8×9 die 表；PTOP TPC/GPC
  边界放宽到 16；inventory `0x2300..=0x23FF` 识别为 Hopper OUT-OF-SCOPE；
  `--reapply`/`--fuserows` 对 Hopper 拒绝。
- 完整扫描后修正：Hopper `GR_GPC_WINDOW` 与 `gr_plan` 使用 `0x10000`
  物理槽步长；跳过 dense active-GPC 映射提示；报告新增
  `FUSEROWS PRECHECK` 行；`--fuserows` 拒绝消息带出 `FUSECTRL_PLM` 与
  bit4；PLM 行不套 badf 标签；`("other", False)` canary 消息修正。
- 回归：Python `tools/tests` 172 项全绿；Rust `cargo test` 141 项全绿
  （含 Hopper 8 物理槽、TPC 合计 66 对 STATUS 66 的新测试）。

**本日结论**：0.9.7 复扫已确认 `0x10000` 物理槽步长与全部只读输出修正；
两卡 H200 只读状态稳定一致（FEAT PLM closed、READOUT_1=0、66/72 TPC、
FUSECTRL idle、`FUSECTRL_PLM` bit4=0）。无需再重复只读扫描。
GPC5/GPC7 的逐 GPC 计数差异已由 H100 双卡交叉验证（见上），归为 GH100
固定槽位/编号置换，不是缺陷，也不影响总数 66（132 SM）。H200 与 H100
的熔丝写门不同（H200 `FUSECTRL_PLM` closed/bit4=0，H100 open/bit4=1），
详见 H100 证据目录。H200 上不要传 `--fuserows`。
