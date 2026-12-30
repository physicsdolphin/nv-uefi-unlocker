# D#358 评论 20901902 — 自述 RTX 4090（AD102）只读 TPC 矩阵图：64/72 TPC = 128/144 SM，2×`[REC]` + GPC9 整组禁用（2026-12-30）

来源：[Discussion #358 评论 20901902](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20901902)（报告者 `MemoriYuki`，2026-12-30T07:22:30Z；归档日期 2026-12-30）

## 结论先行

- **材料性质**：评论正文只有一句中文“4090，但是前有悲伤。”和一张 594×210 的 TPC 矩阵截图（无 PCI ID/SUBSYS/VBIOS/驱动/平台/板卡厂商，也未注明 `ssdiag` 版本）。没有解锁尝试、没有 `loader.log`/`ssdiag` 全文、没有 canary 或寄存器明细。
- **矩阵内容**：按 AD102 12 GPC × 6 TPC = **72 TPC / 144 SM** 满 die 布局，图中活动 **64/72 TPC = 128/144 SM**，与 RTX 4090 标称 128 SM 一致：
  - `GPC0.TPC0`、`GPC1.TPC0` 为 `[REC]`（RECONF 切口，橙色）；
  - `GPC2`–`GPC8` 全部 `[ ON]`（7 × 6 = 42 TPC）；
  - `GPC9` 整组 `[OFF][OFF][OFF][OFF][DEF][OFF]`，`0 TPC / 0 SM (GPC disabled)`（其中 `TPC4` 为 `[DEF]`）；
  - `GPC10`、`GPC11` 全部 `[ ON]`（2 × 6 = 12 TPC）。
- **缺口账目**：满 die 72 TPC 中缺 8 TPC = 16 SM：2 个 `[REC]`（GPC0.TPC0、GPC1.TPC0，共 4 SM）+ GPC9 整组禁用（6 TPC = 12 SM，含一个 DEF 格）。64 TPC × 2 = 128 SM，与 4090 规格吻合。
- **可回收性判断（仅基于图像，不是执行结果）**：若 `GPC0.TPC0` / `GPC1.TPC0` 确实是 plain RECONF 且 `DEF=CP=0`，标准 Ada OVR race 理论上可回收 2 个 TPC（`+2 TPC / +4 SM` → **132/144 SM，66/72 TPC**）；但图片没有给出逐 TPC 的 `OPT/RECONF/CTRL/DEF/DISABLE_CP` 数值，也没有 `STATUS_OPT_GPC`、`OVR` 或 `GPC_OVR` 读数，**不能据此断言可 OVR，更不应把它当作解锁成功**。`GPC9` 整组禁用不属标准 Ada OVR 可恢复范围，且其中 TPC4 为 `[DEF]`，应保留。
- **限制**：单张截图的矩阵记录，无性能、无稳定性、无 CUDA `%smid`、无 `ssdiag` 管线 verdict；评论文字“前有悲伤”含义不明确，本档只逐字保留，不作“已尝试/已失败/已成功”的推断。

## 图片转录

原图：594×210 PNG，详见 [`tpc-matrix-4090.png`](tpc-matrix-4090.png)（SHA-256 `e867683d99962541914f7df408641f604089a250705d2b2e8d3352ca8a5d539e`）。

```text
      TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
GPC0  [REC] [ ON] [ ON] [ ON] [ ON] [ ON]  5 TPC / 10 SM
GPC1  [REC] [ ON] [ ON] [ ON] [ ON] [ ON]  5 TPC / 10 SM
GPC2  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]  6 TPC / 12 SM
GPC3  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]  6 TPC / 12 SM
GPC4  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]  6 TPC / 12 SM
GPC5  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]  6 TPC / 12 SM
GPC6  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]  6 TPC / 12 SM
GPC7  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]  6 TPC / 12 SM
GPC8  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]  6 TPC / 12 SM
GPC9  [OFF] [OFF] [OFF] [OFF] [DEF] [OFF]  0 TPC / 0 SM (GPC disabled)
GPC10 [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]  6 TPC / 12 SM
GPC11 [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]  6 TPC / 12 SM
```

- 计数：GPC0 5 + GPC1 5 + GPC2–GPC8 42 + GPC9 0 + GPC10–GPC11 12 = **64 TPC / 128 SM**；满 die 72 TPC / 144 SM，缺口 8 TPC / 16 SM。
- 颜色/标注沿用 `ssdiag` 矩阵语义：`[REC]` 为 RECONF 切口、`[ON]` 活动、`[OFF]` fuse/OPT/CTRL 关闭、`[DEF]` 受保护缺陷；但本图没有展示同页的寄存器数组或 `cuts:` 汇总行，不能从单一格标签补出 `DEFECTIVE` 与 `DISABLE_CP` 各是哪一位。

## 判读与限制

1. **仅图像、非原始报告**：无 `ssdiag` 版本号、无 `VERDICT`、无 `CANARY`、无 `GR_UNIT_TPC`/`STATUS_OPT_TPC_GPC` 数值确认；不能证明矩阵来自哪个工具版本、也不能证明同一 boot 中驱动状态。归档只保存原图和逐字转录。
2. **两个 `[REC]` 的含金量未知**：图像显示 RECONF 切口，但没有 `OPT_TPC_GPC_RECONFIG`/`OPT_TPC_GPC_DISABLE`/`CTRL_OPT_TPC_GPC`/`OPT_TPC_GPC_DEFECTIVE`/`DISABLE_CP` 明细；若 `REC` 格同时伴随 DEF/CP 或 `CTRL` 位，OVR 不能回收。本档不把“理论 +4 SM”写成事实，也不建议在无逐 TPC 读回前尝试 OVR。
3. **GPC9 整组禁用**：`GPC9` 显示 `0 TPC / 0 SM (GPC disabled)` 且 TPC4 为 `[DEF]`；标准 Ada OVR 只取消 RECONF 项，不清整 GPC 禁用（`OPT_GPC_DISABLE`），且当前没有 Ada 整 GPC 回收闭环；应作为 4090 的固定缺口记录，不要尝试强开 DEF。
4. **与已知 4090 样本的关系**：现有 4090 现场记录多为 64/72 TPC 的 stock 128 SM，OVR 成功样本例如 #442（Linux CachyOS，`GPC0.TPC0` RECONF → 128→130 SM，65/72 TPC）和 #237 评论 8158901444（Windows ASUS 4090 OVR 130 SM）；本图显示的是**两个 RECONF + 一个整 GPC 禁用**的 64 TPC 形态，且未报告 OVR。它可补作“4090 缺口构成不止一种”的只读分布样本，但不能与成功 OVR 样本混算。
5. **文字记录**：评论原文为“4090，但是前有悲伤。”；本档不推断“悲伤”指代 GPC9 整组禁用、某次失败还是其他语境，故只保留原文。
6. **归档边界**：仅原始 PNG + SHA-256；图片无内嵌元数据/个人身份信息；不含任何固件、密钥、解密产物或生成 payload。

## 关联

- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（AD102 节）
- 同代 4090 OVR 成功样本：[issue442-2684-4090-cachyos-linux-1230](../issue442-2684-4090-cachyos-linux-1230/README.md)（Linux CachyOS，128→130 SM）；其他 Windows/Linux 4090 样本见 `docs/community-reports{,.en}.md` 与 `docs/compatibility{,.en}.md`（AD102 节）
- 原讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20901902>
