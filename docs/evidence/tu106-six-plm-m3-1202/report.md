# TU106 M3 六写真写集：loader 全绿，Windows GSP 拒收；B 轮定谳=载荷问题（2026-12-02）

> 台架：TU106 2070 `1f07`，loader v2.2.0（built 2026-12-02 15:20:37 +08:00），
> `wpr = small`（Turing 默认），armed 2s。载荷 = `.tu-bench/v67-tu102-six-stocktail-plm.bin`
> （sha256 `3d64f892…`，fnv1a32 `0x8b10dc8e`，六写：`0x409650=0xffffffff`、
> `0x409664=0x88888888`、`0x40966c=0x8`、`0x1fa828=0x0`、`0x1fa824=0x1ffffe00`、
> `0x1488=0xc0de0001`）。这是该载荷首次进入 Windows（此前 attempt12/14 只到 loader 交棒）。
>
> **结论（2026-12-02 更新）：loader 侧六写全落、读回全绿；Windows（GSP 模式）拒收，
> 级联 TDR 后 FEAT 洗回厂。B 轮（同 GSP+small 栈，仅换回 field-proven 10 写 pivot
> 载荷 `2036fd08…`）绿——small-WPR×GSP 几何被排除，问题在六写载荷本身。B' 轮
> （pivot-6w-nofill `f7cd0778…`，pivot 完整 `0xD27` 收尾）系统内绿——写集与 pivot
> 终端被接受；首要嫌疑收敛=六写 stocktail 跳过的 `0xD27` PRI 清理。**B''-stackpivot
> 单变量轮已跑（2026-12-03）：绿**——`six-stackpivot`（sha256 `d662cc05…`，
> FF38 派发逐字节保留、仅换终端，`0xD27` 四笔清理补全）被 Windows GSP 接受，
> H2 定谳（[report](../tu106-six-stackpivot-1203/report.md)）。**

## 1. 载荷身份与配置

| 项 | 值 |
|---|---|
| 载荷 | `\v67-direct-ss.bin`（override；族默认文件未被使用） |
| fnv1a32 | `0x8b10dc8e`（= `.tu-bench/v67-tu102-six-stocktail-plm.bin`，host 复算一致） |
| sha256 | `3d64f89240eed77f632af2994453a8ae3c4647e3e9a44e93abf1ac08dd161c86` |
| 写集 | 六写（FEAT_PLM / SS0 / SS1 / WPR2_HI / WPR2_LO / 0x1488 marker） |
| WPR 几何 | `wpr = small`（960 KiB heap，Cyridd 40HX 配方） |
| loader | v2.2.0，banner `built Wed 2026-12-02 15:20:37 +08:00` |

## 2. Loader 侧：全绿（日志 `loader.log`，sha256 `64c92b71…`）

| 证据 | 读回 |
|---|---|
| 几何选择 | `layout heap: small-WPR 960 KiB (Turing default, Cyridd recipe) request=0xf000 heap_off=0x1fee00000 wpr_start=0x1fed00000 nonwpr=0x1fec00000 (ACR landing prior 0x1fdf97000)` |
| meta 发布 | `WprMeta small-WPR (Turing default): heap_off=0x1fed00000 wpr_start=0x1fec00000 nonwpr_off=0x1feb00000`（同一行还打印了 driver-exact 的 `off=0x1f8500000 size=0x6900000 wpr_start=0x1f8400000`） |
| FWSEC | `WPR2 UP lo=0x1ffe000 hi=0x1ffee00 after 3ms` |
| booter | `mbox live @sample 0: mbox0=0x31 mbox1=0x1` → `@sample 1: mbox0=0x0` + `core halted at sample 1` |
| 六写读回 | `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`；`WPR2_HI=0x0`；`WITNESS-TU10X 0x1488=0xc0de0001`（= 第六写；前五写由链序保证） |
| 交棒 | `POST-GOP: ... CANARY=intact(0x0164c0de/0x0165cafe)`；`HANDOFF-OUT ... tu10x:unlock=true`；`FLR skipped`（Turing 语义） |

判读：**六写全部按序落地、booter 走到 stock 尾块的 `exit`（CPUCTL HALT）、
mbox0=0、GOP 重建后状态未变**。loader 侧没有任何失败点。

## 3. Windows 侧：拒收 + 级联 TDR + 洗回厂（owner 报告）

- 驱动无法接受该卡：大量级联 TDR；
- 事件日志出现 `\Device\Video3` / `Variable String too Large`；
- 最终 GPU 被洗回厂（FEAT/SS 回出厂值）。

### 3.1 `Variable String too Large` 是已知的 TDR 报告路径产物

本仓已有同签名先例：`docs/evidence/tu106-pstraps-inos-probe/README.md:288` 记录
legacy 轮的事件三件套 **`UCodeReset TDR` + `Variable String too Large` +
`GPU recovery action changed from 0x0 to 0x1 (PF FLR)`**。该字符串在
`nvlddmkm.sys` 内是事件消息表条目（本地驱动 0x11394a0/0x11e50a0，邻近
`Session\` 结构），属驱动 TDR/恢复日志的产物，**不是拒收根因**。判据应以
TDR 事件（4101）与 nvlddmkm 事件 13/14 的时序为准。

### 3.2 洗回厂与 Turing FEAT 的 FLR 语义一致

loader 的 Turing 规则（`loader/src/tx.rs:1694`）：**FEAT PLM 不活过 FLR**
（13th fire）——所以事务内无条件跳过 FLR。TDR 恢复路径一旦执行 PF FLR，FEAT
就回锁、SS 归零 = 出厂态。注意 `tu106-pstraps-inos-probe` 那轮曾有"TDR 风暴后
仍 unlocked"的反例（当时归因未定：PF FLR 是策略变更还是实际执行未切开），因此
"洗回厂"的确切触发（实际 FLR vs GSP-RM 恢复路径重写）仍需事件日志定谳；但本轮
观测与 FLR 洗态完全一致。

## 4. 为什么不是"small-WPR 没生效"

1. **日志三处互证**：layout 行、WprMeta 行、FWSEC 的 WPR2 UP 行都走了 small 分支；
   booter 能执行六写（签名 DMA/栈走链依赖已发布的 meta 几何）本身就是消费证明。
2. **驱动看不到 loader 的 meta**：驱动的 WPR 由 `kgspPopulateWprMeta_TU102`
   在每次 init 时按 FB/VGA/MMU 重新计算（driver-exact），8 GiB TU106 上就是
   `heap 0x1f8500000 / WPR start 0x1f8400000 / 105 MiB`。日志里那行
   `WprMeta tu10x driver-exact heap` 是 loader 给自家 booter 打印的对照值，
   **不是**驱动实际使用的值；loader 的 small meta 只作用于本次预驱动事务。
3. 所以"驱动眼里是大堆"是 GSP 模式的常态，不是 small 失效的证据。真正的问题是：
   **预驱动事务留下的状态**与驱动随后自己的 GSP 初始化不兼容。

## 5. 两个候选（H1 已在 B 轮排除）

### H1 几何：small-WPR × GSP（系统内无先例）——**B 轮否决**

- 已验证的 GSP 接受全部是**大 WPR**：issue278（2060 12GB `1f03`，621.24，
  `EnableGpuFirmware=1`，`WprMeta ... off=0x2f8400000 size=0x6a00000`，
  系统内 `VERDICT UNLOCKED`）以及 #12/#103/#125/#240 的 keep-open 台面。
- attempt7 的 GSP-ON + small-WPR 只有 **loader 交棒级**证据（README 原文
  "Windows 链回；GSP-ON 交棒照常活"），没有系统内 ssdiag；因此
  "small-WPR 在 GSP 下被接受"从未被系统内验证过。
- 机制候选：WPR2 的**隐藏基址状态**在一个上电周期内不可平移。big 事务把
  隐藏窗留在 driver-exact 基址，驱动随后 FWSEC/booter 用同一基址重臂 → 一致；
  small 事务把隐藏窗留在 small 基址，驱动要改回大基址 → 重臂失败 → GSP-RM
  起不来 → TDR 级联。legacy 不走 SEC2 booter/WPR2 重臂，所以 small 在 legacy
  下正常（attempt8）；大 WPR 在 legacy 下因 ACR landing 落进窗内而拒收
  （旧矩阵）——四格恰好反对角。
- **2026-12-02 B 轮否决**：同一 small-WPR×GSP 栈，换 field-proven 10 写 pivot
  载荷 → Windows 接受（§5.1）。几何、meta、FEAT/SS/WPR2 终态与失败轮一致，
  唯一功能变量是载荷。**small-WPR 在 GSP 下可以工作。**

### H2 载荷终端：六写 stocktail 跳过了 0xD27 PRI 清理（首要嫌疑）

- round #9 只证了几何/尾块（ctrl marker 写集）；`docs/evidence/tu102-six-stocktail-1202/report.md`
  的"未决/边界"原文预警：**"下一步若把六写的 marker 目标换成真 PLM/SS 写，
  原厂驱动接管异常时优先怀疑这条"**——即 `0xD27` 的 PRI 清理
  （`0xD200/0xD100` 四笔 service-mailbox 写）因 8 字预算被跳过。
- 10w pivot 链的收尾是完整的 `0xD27` 清理 + `0x81ee` INV_INS sanitize；
  六写 stocktail 直接 `0x1CDD → 0x7C43..0x7D34 exit`，**没有 0xD27**。
- 机制候选：PRI/service 会话未清 → 驱动随后的 **SEC2 booter load**（只有 GSP
  模式才有）失败；legacy 不跑 SEC2 booter，可能容忍该残留。
- 这也解释了为什么"loader 读回全绿"与"驱动拒收"可以同时成立：可见寄存器
  全对，缺的是 service 状态。

## 5.1 B 轮实跑（2026-12-02，10 写 field-proven × 同 GSP+small 栈）：绿

日志 `round-b-10w-gsp-small-GREEN.log`（sha256 `5ccba588…`，469 行；尾部在
HANDOFF-PCI 中途截断，Windows 结果由 owner 报告）。loader build
`Tue 2026-12-01 03:57:30`（比 M3 的 12-02 15:20 早）；git 上两者之间的 loader
提交只有 `204792f`（WITNESS 只读读回）与 `3dbbd32`（失败回卷 WITNESS），
事务逻辑无差异；`9be84dc` 的 sampler 消息在 B 日志里已出现。

| 证据 | 读回 |
|---|---|
| 载荷 | 加载 `\v67-tu10x-four-plm.bin`（该构建不打印 fnv；终端形状=10w pivot：`sanitize reached DMEM[0x600]` → `mbox0=0x0` @sample 3 → `core halted` → EXCI `0x00900100` INV_INS） |
| 终态 | `POST-BOOT: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`；`WPR2_HI=0x0`；`TX: execution verified`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8` |
| 收尾 | stock signature restored；canary armed `0x0164c0de/0x0165cafe`；FLR skipped（Turing） |
| Windows | **owner 报告：接受（B 绿）** |

判读：

1. **H1 排除**：几何、WPR meta、FEAT/SS/WPR2 终态与失败轮一致，唯一功能变量
   是载荷（10w vs 六写 stocktail）。small-WPR 在 GSP 下可以工作。
2. **H2 升级为首要嫌疑**：六写 stocktail 与 10w 的差异集中在收尾（`0xD27`
   PRI 清理 + `0x81ee` INV_INS sanitize vs `0x7C43..0x7D34 exit`）、SEC2 解保护
   ×2、marker 数量。
3. 载荷身份注记：B 的构建不打印 fnv，但终端 INV_INS+sanitize 是 10w/pivot 的
   签名形状；下一轮建议换用 12-02 构建以拿到 `payload fnv` 行。

## 5.2 B' 轮实跑（pivot-6w-nofill × 同 GSP+small 栈）：系统内绿

日志 `round-b-prime-pivot-6w-nofill-GREEN.log`（sha256 `dbc0e575…`，466 行；尾部在
HANDOFF-PCI 行中途截断，与 B 相同的取回截断形态）。载荷
`.tu-bench/v67-tu10x-pivot-6w-nofill.bin`（sha256 `bb4fa334…`，fnv1a32 `0xf7cd0778`：
前缀 FEAT+SS0，实写集沿用六写的 SS1/WPR2_HI/WPR2_LO/0x1488，marker 槽重复填满；
pivot 文法 + 完整 `0xD27` 清理 + `0x81ee` INV_INS 收尾）。owner 报告：**系统内
首选解锁成功**。

| 证据 | 读回 |
|---|---|
| 构建/载荷 | `v2.2.0 (built Wed 2026-12-02 15:20:37)`；`payload 64000 bytes fnv1a32=0xf7cd0778`（与 M3 轮同构建，载荷身份由 fnv 钉住） |
| 几何 | `WPR2 UP lo=0x1ffe000 hi=0x1ffee00 after 3ms`；small-WPR meta 行与 M3 轮逐字相同 |
| 终端 | `mbox0=0x31` @sample 0 → `mbox0=0x0` @sample 2；`core halted`；`sanitize reached DMEM[0x600]`；`EXCI ... INV_INS`（`0x81ee` sanitize 签名形状） |
| 写集终态 | `POST-BOOT: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`；`SEC2 MAILBOX0=0x0 WPR2_HI=0x0` |
| WITNESS | `0x1488=0xc0de0001 0x148c=0x0`（末写 marker = 第六写；`0x148c` 本载荷不写，0 = 未触碰） |
| 交棒 | `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`CANARY-SET ... readback ok`；FLR skipped（Turing） |
| Windows | **owner 报告：接受（解锁成功）** |

判读：

1. **写集无罪**：与 M3 失败轮相同的 FEAT/SS0/SS1/WPR2 终态在这套 GSP+small 栈下被
   系统接受。H1（几何）× H2（载荷终端）的判别矩阵落在 H2。
2. **pivot 终端（含 `0xD27` PRI 清理）是安全的**：B' 的收尾与 10w/B 轮同形，
   `0xD27` 四笔 service-mailbox 写 + `0x81ee` sanitize 均未妨碍驱动接管。
3. **仍未单变量闭合**：B' 是 pivot 文法载荷，与 M3 载荷的差异不止终端（文法/前缀/
   marker 槽填充都不同）。要定谳"六写 stocktail 的收尾是唯一变量"，需要保 FF38
   六写派发、只换终端的载荷——即 §6 的 B'-stackpivot（本轮已生成，见下）。

## 6. 判别实验（单变量；写操作门控不变，需 owner 显式确认）

| # | 载荷 | WPR | 驱动 | 状态/判读 |
|---|---|---|---|---|
| B | 10 写 no-close（`2036fd08`，fnv1a32 `0xd825ffc4`） | small | GSP | **已跑（2026-12-02）：绿 → H1 排除** |
| B' | pivot-6w-nofill（sha256 `bb4fa334…`，fnv1a32 `0xf7cd0778`） | small | GSP | **已跑（2026-12-02）：绿 → 写集/pivot 终端被接受；H2 保留为首要嫌疑，但文法变量未切** |
| **B''-stackpivot（已跑 2026-12-03）** | six-stackpivot（sha256 `d662cc05…`，fnv1a32 `0x9138a29d`）：**FF38 六写派发逐字节不变**（写段/body/帧阵 1–4 与 M3 载荷相同），只把 frame-5 尾链改为 `0x5FF`→`0x64EC` 二次栈（DMEM 0xC100）交付第六写，随后完整 pivot 终端（`0xD27` 四笔 PRI 清理 + `0x1CDD` 发布 + `0x7C43..0x7D34` 阶梯）；与 M3 载荷共 68 字节差异，全部在 `0xF9B8..0xF9E9` 与 `0xBB04..0xBBBC` | small | GSP | **绿（2026-12-03，[report](tu106-six-stackpivot-1203/report.md)）⇒ H2 定谳：六写 stocktail 的终端（缺 `0xD27` PRI 释放）是唯一根因，FF38 派发可保留** |
| C（正控，可选） | 2 写（`b0ec9029` 金标）+ host SS | big | GSP | 预期绿（复现 issue278 形）；红 ⇒ 台架/驱动版本已变 |
| A（范围界定） | 六写 stocktail（M3 载荷 `3d64f892…`） | small | legacy（`EnableGpuFirmware=0`） | 绿 ⇒ 六写只坏 GSP 的 SEC2 路径；红 ⇒ 载荷在 legacy 也坏 |

顺序建议：B'（决定 H2）→ 视结果 B''/A；C 只在怀疑台架时跑。每轮一记录；
TDR 后不同会话重试（先断电）。每轮记录：驱动版本、`nvidia-smi -q` 的 GSP
固件版本、`EnableGpuFirmware`、事务前后 ssdiag、事件查看器 4101/13/14 时序。
下一轮务必用 12-02 构建（带 `TX: V67 present ... fnv1a32=` 行）钉载荷身份。

## 7. 证据级别勘误（本轮直接暴露）

- **attempt7 的 "GSP-ON 接受" 是交棒级证据，不是系统内证据**。FAQ/gate-inventory
  把 attempt7 小 WPR 列入"开门×GSP：活/解锁保留"的支撑格，属过度声明；已在
  两处加注。
- attempts 9-11 的 Windows 驱动模式（GSP/legacy）未在任何 evidence 文件记录；
  它们的 "UNLOCKED + canary intact" 无法归因到驱动栈。后续每轮必须记录模式。
- 本轮是 **six-stocktail 真写集首次进 Windows**，失败不能反推 round #9 的几何
  结论；round #9 的 FIELD-GREEN 仍然成立（其范围是 ctrl marker 写集）。

## 8. 文件

| 文件 | sha256 |
|---|---|
| `loader.log`（573 行，2026-12-02 15:40 取回） | `64c92b71caebdd7e3bebf173c8688969e42caa91860d8c385af83c4cad782c84` |
| `round-b-10w-gsp-small-GREEN.log`（469 行，B 轮；尾部 HANDOFF-PCI 截断） | `5ccba588334687434029dd249741d6e19b93562ecd9076d8c8b7a3e4840385b6` |
| `round-b-prime-pivot-6w-nofill-GREEN.log`（466 行，B' 轮；尾部 HANDOFF-PCI 截断） | `dbc0e575c39e53dfcc81fd0a3b64bf629b2b895861cbb73fed6d4ac11ce775e0` |
| 载荷 `.tu-bench/v67-tu102-six-stocktail-plm.bin`（仓外，M3 失败轮） | `3d64f89240eed77f632af2994453a8ae3c4647e3e9a44e93abf1ac08dd161c86` |
| 载荷 `.tu-bench/v67-tu102-six-stackpivot-plm.bin`（仓外，B''-stackpivot 已跑绿 2026-12-03：FF38 派发 + 完整 pivot 终端，fnv1a32 `0x9138a29d`） | `d662cc05926ae3133152a63bdd462053655361525894b6c0396dfb9fa9bd47e4` |
| 载荷 `.tu-bench/v67-tu10x-pivot-6w.bin`（仓外，B' 备选：4 实写 + 6×fill） | `5820c16bff568976fc07d7aabac0c2dc6fefd8a77d086c98e2280c14978625f1` |
| 载荷 `.tu-bench/v67-tu10x-pivot-6w-nofill.bin`（仓外，B' 已跑绿：4 实写 + 6×marker 幂等重复，fnv1a32 `0xf7cd0778`） | `bb4fa33412ade390cbf30d6203a50ced05ce6d7cebe27f9ccf270e911a5534e8` |
| 载荷 `.tu-bench/v67-tu10x-pivot-8w.bin`（仓外，B'' 备：六写 + SEC2 解保护 ×2 + 3 markers） | `3602c4546ea4133f3728db42d83da988a1317cf9c5309a5554aa51411fbeec19` |
