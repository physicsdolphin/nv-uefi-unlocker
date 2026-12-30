# D#358 评论 20878295 — RTX 2080 Ti 11GB（TU102 `1e04`）：开核后 36/36 TPC、72/72 SM（2026-12-29）

来源：[Discussion #358 评论 20878295](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20878295)（报告者 `q1656016531-ship-it`，2026-12-29T17:09:42Z；归档日期 2026-12-30）

## 结论先行

- **GPU**：NVIDIA GeForce RTX 2080 Ti 11GB，TU102 `10de:1e04`，SUBSYS `8550103C`，显存 11264 MiB，VBIOS `90.02.17.00.a4`，驱动 621.47；平台/主板/OS 未提供。
- 报告者称开核前检测为 **34/36 TPC、68/72 SM（2 个 OFF、0 个 DEF）**；本次贴出的是开核后 `ssdiag 0.9.0` 原始输出节选，未附原厂矩阵。
- **开核后 ssdiag 输出**：
  - `GR_TOPO 0x00409604=0x0b060006`（GPC_COUNT=6、ROP partitions=6、FBIO slots=11）；
  - `STATUS_OPT_GPC 0x00021c1c=0x0`（disabled_mask=0、active_mask=0x3f、6/6 GPC）；
  - `OPT_GPC_DISABLE 0x00020350=0xbadf5040 [PRIV_VIOLATION]`、`OPT_GPC_DEFECTIVE 0x000205c4=0xbadf5108 [BADF]`（报告者注明两项未能有效读取，保留原始提示）；
  - `RING_ENUM_GPC 0x00120078=6`、`RING_ENUM_FBP 0x00120074=6`；
  - `GR_UNIT_TPC sum=36`、`STATUS_OPT_TPC_GPC active=36/36 (MATCH)`、`TOPO CHECK` 一致；
  - `TPC die: TU102 (PMC_BOOT_0=0x162000a1 die=0x162; 6 GPC x 6 TPC x 2 SM = 36 TPC / 72 SM full die)`；
  - `[PASS] TPC reverse shadow: active_tpcs=36 active_sms=72 (EN_SW_OVERRIDE=0x00000001; TU102 full-die baseline 72 SM)`；6 个 GPC 全 `STATUS/OPT/CTRL/DEFECTIVE/DISABLE_CP=0x0`；`cuts: 0 active-disable OFF, 0 protected defect DEF`；
  - `VERDICT [turing]: UNLOCKED (override values live)`。

## 判读与限制

1. 这是 **`1e04`（2080 Ti 低配 SKU）开核后 36/36 TPC = 72/72 SM** 的又一份实机记录（此前 #362 为 `1e07` 2×OFF 回收；D#324 为 `1e04` 22G 改卡）。
2. 报告者称此前 CUDA 短测观察到 72 个不同 SM ID、本次未附原始输出；无长稳/性能同条件对照。
3. **缺工具/版本/`tx.ini`/原厂矩阵**：未注明使用的 loader/工具版本及解锁方式（`tpc_unlock=all-off` 等），仅凭开核后 ssdiag 输出不能独立验证“34→36”的基线/写路径；已回复请求补充开核前矩阵与工具版本。
4. `OPT_GPC_DISABLE`/`OPT_GPC_DEFECTIVE` 两项读回为 `0xbadf…`，不影响 TPC 矩阵结论但提示该平台读 GPC 级寄存器受限。

## 关联

- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`、`docs/turing-tpc-unlock-matrix.md`
