# Ada 剪裁三层定谳：4050L（AD107 28e1）+ 4070S（AD104 2783）双捕获（#237 round 12，2026-11-29）

来源：JeusChrit #237 评论（ssdiag v0.8.16 捕获，原始 UTF-16 字节存档）。
RTX 4050 Laptop（10de:28e1 / 17aa:3c92，96-bit 6 GiB，20 SM，Lenovo 82Y9）与
RTX 4070 SUPER（10de:2783 / 1043:8974，192-bit 12 GiB，56 SM，ASUS）。
本 README 为 repo 侧逐项验证记录（对附件捕获逐寄存器核对 + 与在库存档交叉）。
2026-12-25 增补第二张 4070S 的矩阵截图（§5）。

## 1. OPT（0x00820760+4g）与 RECONF（0x00820788+4g）确为两层——证实

| 卡 | 裁剪 | 层 | OPT | DEFECTIVE | _CP |
|---|---|---|---|---|---|
| 4070S GPC4/TPC2（0x04） | 出厂晶圆缺陷 | **OPT** | 0x04 | 0x04（0x820564） | **0x04（0x8204c4，镜像成立）** |
| 4070S GPC0/TPC0（0x01） | SKU 修型（56 SM） | **RECONF** | 0x00 | 0x00 | 0x00 |
| 4050L GPC0/TPC0（0x01） | SKU 修型（20 SM） | **OPT** | 0x01 | **0x00** | **0x00（不镜像！）** |
| 4050L GPC1/TPC0（0x01） | SKU 修型 | **RECONF** | 0x00 | 0x00 | 0x00 |
| 4060L（24 SM 满切，repo 存档 ssdiag-082-round4） | 无裁剪 | — | 全 0 | 全 0 | 全 0 |

- RECONF 位从不写 OPT 或 _CP（四 die 一致：4090 GPC1/GPC2、4080 GPC1、
  4070S GPC0、4050L GPC1）；OPT 跨 GPC0..4+ 连续。
- AD107 物理拓扑=每 GPC 4 TPC（2 PES；PES_GPC[0..2]=0x4）：STATUS 位
  [5:4]=0x30 的 TPC4..5 是**物理缺席槽**（同 AD103 的 GPC3）——round #18
  的"AD107 缺失 TPC 层"就此闭合；满切 4060L 两层全 0 与此自洽。

### ⚠ 修正：_CP 全称镜像断言不成立

JeusChrit 评论称"OPT 每位逐 1 镜像到 TPC_GPC[g]_DISABLE_CP"且 4050L
_CP0=0x01——**其附件捕获实读 0x00**（0x820230=0x00000000，TPC_GPC0_DEFECTIVE
0x8205c8=0x00000000）。符合全部五点的修正规则：

**_CP 镜像 = OPT ∩ DEFECTIVE**（只镜像被归类为晶圆缺陷的 OPT 位；
4070S GPC4 三层同值、4050L GPC0 OPT 独置则不镜像、RECONF 位永不镜像）。

两侧各只有一个判别样本（n=1）：待更多缺陷剪裁卡（或一张 OPT 置位且
DEFECTIVE 置位但不镜像的反例）确认。开放项登记 docs/open-questions.md。

## 2. half-FBP 的 L2_FBP=0xf0 打包——证实，0.8.19 已修

4050L：FBP0 上位 LTC 晶圆不良（ROP_L2_DEFECTIVE=ROP_L2_DISABLE=0x02、
STAT_HALF_FBPA=1、HALF_FBPA_ENABLE=1、LTC_FBP=[0x02,0x00,0x03,0x03,0x03,0x03]、
LTCNT=3 全 4/4）→ cand=eff=0xf0，而 0.8.16 的 `pred=(LTC[2f+1]<<4)|LTC[2f]`
印 `pred=0x00 !=pack(0xf0)`。

JeusChrit 给出的 MemorySystem +0x940 语义（单一活跃 LTC 索引 K 只在
LTC_FBP[fbp] 的**使能位**上前进、禁用槽贡献 nibble 0xf 且不消耗 LTC）
经我们按两份捕获数值仿真核实：4050L 预测 [0xf0,0x00,0xff,...]、4090
全使能预测保持 [0x81,0x42,0x24,0x18,0x81,0x42] 不变。

**工具化（ssdiag 0.8.19 + diag-unlock.py 同步）**：`l2_pred_fbps` walker
替换固定索引公式（含 30 测试套新增 4050L/4090 双形状单测）；缺位 FBP
（LTC_FBP=0x03）现在预测 0xff 并与 eff=0xff 对齐（旧公式印 n/a）。

## 3. OPT_ROP_L2_DEFECTIVE_FBP @ 0x00821220+4*fbp——证实，已解码

0x821200..0x82121c（DISABLE_FBP[0..7]）之后紧跟的 8 词数组：
4050L FBP0=0x20（bit5=半 FBP 死 LTC nibble bits[7:4]=0xf0 内的 Slice 1），
L2 干净卡（4090/4080/4070S/4060L）全 0。**ssdiag 0.8.19 新增
`L2_DEF_FBP 0x821220+4f` 解码行**（此前只藏在 FBPA_TRIM 原始行里）。

FBPA_TRIM 词数随活跃 FBP 数缩放（本轮实测）：AD104 3 词（0x20/0x0f/0x0f @
0x8211e8..f0）、AD107-4050L 2 词（0x01/0x10）+ 缺陷词 0x20@0x821220。
（JeusChrit 的"AD107=1 词"口径与捕获略有出入，按原始词记录。）

## 4. IFF 域数据点

- AD104 IFF_RECORD=0x033f02e3 → 行域 739..831（与 AD103 同 START=739，
  Ada 91 行不变尾）；其 0x2e3..0x2e4 两词与 AD102 尾差 2 ≈ per-die
  prologue `write32(0x0000e224, 0xffffff8f)` 双词 op（round 11 闭合的
  前导规则）——待 AD104 fuserow 捕获直接判决。
- 4050L IFF_RECORD=0x033f02ff → 767..831，`== FUSE_ADDR`——AD107
  START=767 首次由捕获直接确认。
- Appendix B 的 AD104/AD103/AD106 NV_PJTAG 载荷预测（ca15454d/cc13974d/
  c811e84d 头）保持可证伪，等对应 die 的 --fuserows。

## 版本注记

0.8.17/0.8.18 两轮漏 bump Cargo.toml（banner 停在 v0.8.16，与 falcgen
0.2.0 前的漂移同型）；0.8.19 恢复一致：`ssdiag inventory v0.8.19`。
0.8.19 变更=L2 pred walker + L2_DEF_FBP 解码行 + 版本恢复 + 0.8.17 存量
测试契约更新（fuserow latch 失败时 row 0 假通过仍入 gathered prefix，
cmd_read=1——0.8.7 的"零 CMD_READ"断言随行为变更一并过期）。

## 5. 4070S 第二样本（2026-12-25 截图）：两处 OFF 修型，0 DEF

![4070S AD104 2 OFF matrix](4070s-2off-ssdiag-20261225.png)

来源：业主 2026-12-25 提供的 ssdiag `tpc` 矩阵尾部截图（1105×237，PNG
SHA-256 `c8432cd96cfa5dadcb21a706f694fc9ecd7482c6d39778d6c5131af770f18a62`）。
画面与 ssdiag 0.8.40 的矩阵格式一致；截图未包含 ssdiag 头部、`PMC_BOOT_0`、
原始 `STATUS/OPT/CTRL/DEFECTIVE/DISABLE_CP` 行，故设备身份与两处 OFF 的
OPT/RECONF 层归属不能由本图独立钉死。矩阵自身打印：

```text
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
GPC0  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
GPC1  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
GPC2  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
GPC3  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
GPC4  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
total: 28/30 TPC active = 56/60 SM (AD104: 5 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
cuts: 2 active-disable OFF, 0 protected defect DEF
```

- 本样本为 AD104（5 GPC × 6 TPC × 2 SM = 30 TPC / 60 SM）的 56 SM 形态；
  两处裁剪在 `GPC0.TPC0` 与 `GPC1.TPC0`，矩阵标签均为 `[OFF]`，汇总为
  `0 protected defect DEF`（AD104 的 DEF/CP 表覆盖 GPC0..4，故这两处不带
  DEF/CP 保护位）。
- 与 §1 的上一张 4070S（`GPC0.TPC0` RECONF + `GPC4.TPC2` OPT/DEF/CP=0x04，
  同样 56 SM）对比：同为 56/60 SM，但裁剪组成不同——上一张是“1 RECONF +
  1 晶圆缺陷 DEF”，本张是“2 处非 DEF 主动屏蔽 OFF，GPC4 完整”。这说明
  4070S 56 SM 至少存在这两种 binning 形态；不能把上一张的 `GPC4.TPC2`
  缺陷模式套到所有 4070S，也不能据本图断言两处 OFF 一定是 OPT 或 RECONF
  层（需完整 ssdiag raw 行或新抓取补齐）。
