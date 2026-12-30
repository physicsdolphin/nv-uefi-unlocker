# D#227 评论 20896882 — RTX 3080 12GB（GA102 `220a`）v2.2.1 同卡前后 A/B：FP32-accum 限速解除（2026-12-30）

来源：[Discussion #227 评论 20896882](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/227#discussioncomment-20896882)（报告者 `kelichaoshiwo`，2026-12-30T04:18:53Z；归档日期 2026-12-30）

## 结论先行

- **GPU/平台**：RTX 3080 12 GB（GA102 `220a`，报告者称两次均读 70 SM）；Windows 10 22H2；驱动 621.47；350 W 功耗墙；PyTorch 2.11.0+cu128 / cuBLAS 12.8（120804）；同卡 v2.2.1 解锁前后对比。平台/主板/时钟未给。
- **方法**：cuBLAS GEMM，M=N=K=8192；同脚本、同随机种子、CUDA event 计时、交替模式顺序，GPU 时钟允许变化；每模式 6 个窗口 × 10 次 GEMM 取中位数。
- **结果（Stock → After，TFLOPS）**：

| 输入 / 累加 / 输出 | Stock | After | 变化 |
|---|---:|---:|---:|
| FP16 / FP16 / FP16 | 104.89 | 105.53 | +0.6%（对照） |
| FP16 / FP32 / FP16 | 60.88 | 102.32 | **+68.1%** |
| FP16 / FP32 / FP32 | 60.93 | 102.71 | **+68.6%** |
| BF16 / FP32 / FP32 | 61.10 | 104.09 | **+70.4%** |
| TF32 / FP32 / FP32 | 30.26 | 49.95 | **+65.1%** |
| FP32 (pedantic) | 20.45 | 20.09 | −1.8%（对照） |

- **长跑**：每模式 6 窗口 × 60 次 GEMM（每 10 次同步），FP16 输入/输出下 FP32 累加从 **61.81→99.99 TFLOPS（+61.8%）**，FP16 累加 105.02→104.01；FP32 累加期间采样 SM 中位时钟从 **1976→1680 MHz**（仍达 ~2× 每周期效率提升）。
- **精度**：对 CPU FP64 参考（完整 K 维、64×64 输出采样）相对 Frobenius 误差约 **0.0204%**（FP32 accum）/ **0.464%**（FP16 accum），前后一致。

## 判读与限制

1. 与 D#227 原报告（同形显式 compute type A/B）互为独立复核：FP16-accum、FP32-pedantic 两路对照持平，三条受限路径（FP16/BF16/TF32 的 FP32 累加）提升 +65~70%，符合“只解除 FP32 累加半速率钳制”的机制。
2. 时钟允许波动（FP32 累加时中位时钟反降），因此增益不是超频；报告者未做锁定/解锁同场完整时钟钉定，但大样本交替与三对照足以支持方向。
3. 仅单卡、仅 GEMM；无端到端应用、无长稳/S3/S4、无原始日志附件。

## 关联

- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（GA102 `220a` 节）
- 原讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/227#discussioncomment-20896882>
