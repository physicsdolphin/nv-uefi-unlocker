# D#358 评论 20888568 — RTX 4070 SUPER（AD104 `2783`）Form B（0 DEF）：OVR 56→58 SM + SS 解锁（2026-12-29）

来源：[Discussion #358 评论 20888568](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20888568)（报告者 `relaynoir`，2026-12-29T23:17:42Z；归档日期 2026-12-30）

## 结论先行

- **GPU/平台**：ASUS RTX 4070 SUPER 12 GB，AD104 A1，`10de:2783`，SUBSYS `899E1043`；ASRock B450 Gaming-ITX/ac + Ryzen 7 5700X，Windows 11 26H2，驱动 `581.80`（`32.0.15.8180` DCH）。
- **厂态拓扑（Form B）**：**28/30 TPC = 56/60 SM，2 OFF、0 DEF**：
  - `GPC0.TPC0 [OFF]`：OPT 层（`OPT_DIS=1, RECONF=0, CTRL=0, DEF=0`）；
  - `GPC1.TPC0 [OFF]`：RECONF 层；
  - 其余 TPC 全 ON，全卡 0 DEF。
- **解锁路径**：rc6 TX boot（`quadro=false`）+ `ssdiag 0.9.13 --ovr-race --sync-wpr --gpc 1`；评论未重复 `--select 2783`，完整命令与结果见 #414。
- **结果**：**29/30 TPC = 58/60 SM / 7424 shaders / 232 TMU**，SS tensor unlock 在线；race 可重复 3 次，正确性 PASS（known-answer GEMM、9.66 GB 显存 pattern、持续 GEMM），FiveM soak clean。
- **剩余 GPC0 OPT cut**：报告者指向已记录的负结果——`DSOV=1` + `SECURE_FUSE_RESENSE_DISABLE 0x821058=1` 在软件层被 gate 住，无法用 OVR 清掉；完整分析见 [#414](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/414)，并称 Ada DSOV 数据见 #403。
- **附件**：GPU-Z 2.72.0 截图（`gpuz-4070s-ad104.png`，388×539，SHA-256 `8941e9c33f9f1add8cded5a1999a762662f7d9cfa1c8fa14b6d53b2ed7b9825e`）独立佐证 **7424 Unified shaders / 232 TMUs / 80 ROPs**、AD104 A1（294 mm² / 35800M）、VBIOS `95.04.69.80.4d`、Device ID `10DE 2783 - 1043 899E`、12288 MB GDDR6X 192-bit、`Resizable BAR Enabled`。

## 评论原文（节录）

> RTX 4070 SUPER (AD104 A1, 10de:2783, ASUS subsystem 899E1043) / ASRock B450 Gaming-ITX/ac + Ryzen 7 5700X / Win11 26H2, driver 581.80
>
> Stock matrix: 28/30 TPC, 56/60 SM, 2 OFF, 0 DEF
> - GPC0.TPC0 [OFF] OPT-layer (OPT_DIS=1, RECONF=0, CTRL=0, DEF=0)
> - GPC1.TPC0 [OFF] RECONF-layer
> - All other TPCs ON, zero DEF anywhere
>
> Unlock attempted: YES — rc6 TX boot (quadro=false) + ssdiag 0.9.13 --ovr-race --sync-wpr --gpc 1
> Result: 58/60 SM, 7424 shaders, 232 TMU, SS tensor unlock live. Race repeatable x3, correctness PASS (known-answer GEMM, 9.66GB VRAM pattern, sustained GEMM), FiveM soak clean.
>
> Remaining GPC0 OPT cut investigated to documented negative result: DSOV=1 + resense-disable 0x821058=1 gate it in software. Full report #414, Ada DSOV data in #403.
>
> Form B draw: double dice, no defects. 🎲🎲

## 判读与限制

1. **与 #414 同一报告者/同卡/同配置的跨帖摘要**：评论内容为 Issue #414 的浓缩回报，补附 GPU-Z 截图；详细命令、寄存器读回、正确性测试细节与 OPT 层负结果见 [issue414 证据档](../issue414-2783-b450-ovr-opt-1230/README.md)。该卡与 D#358 评论 20851640 的干净 stock Form B 基线（另一台机器、MSI Z790I、VBIOS 不同）同形态。
2. **证据边界**：本评论除 GPU-Z 截图外未附原始 `loader.log`、race stdout、post-unlock `ssdiag` 文本或正确性测试日志；#414 正文同样为内联摘要（报告者称原始日志可按需提供）。58 SM / 7424 shader / 232 TMU 有 GPU-Z 截图与报告者自述互相印证，但无本评论独立的原始寄存器 dump。
3. **易失性与 OPT 层**：OVR race 回收的是 plain RECONF 层 `GPC1.TPC0`；OPT 层 `GPC0.TPC0` 仍被 `DSOV`/`FUSE_RESENSE_DISABLE` 门控（`0x821058=1`），与 #414 的负结果一致；不要将此理解为可稳定打开 60 SM。
4. **性能**：无受控 A/B；#414 仅报告正确性/稳定性（known-answer GEMM、VRAM XOR、持续 GEMM、FiveM ~40 min 无异常），本评论未给帧率或算力数字。

## 关联

- 同卡型完整报告：[issue414-2783-b450-ovr-opt-1230](../issue414-2783-b450-ovr-opt-1230/README.md)（`relaynoir`，同机/同卡）
- 同卡型其他样本：[issue406-2783-gigabyte-moe-gguf-1230](../issue406-2783-gigabyte-moe-gguf-1230/README.md)、[issue419-2783-gigabyte-b650p-ovr-1230](../issue419-2783-gigabyte-b650p-ovr-1230/README.md)、[d358-2783-monazitec-stock-1228](../d358-2783-monazitec-stock-1228/README.md)
- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（AD104 节）
- 原讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20888568>
