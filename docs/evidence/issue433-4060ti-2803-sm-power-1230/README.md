# Issue #433 — RTX 4060 Ti 16GB（`10de:2803`，AD106）：34 vs 36 SM / 175 W 的 FP16 +3.04% 与默认 FP8 −5.29%

来源：[issue #433](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/433)（2026-12-30T04:40:47Z 报，报告者 `tushenCQC`；中英双语，AI 协助整理）
外部压测仓库：<https://github.com/tushenCQC/gpu-keybench>（钉 commit `50e8ed27c0acc2df5c763fc63207079e4eaebf1e`）
归档日期：2026-12-30

## 结论先行

- **单卡台式机**：NVIDIA GeForce RTX 4060 Ti 16GB，AD106 **`10de:2803`**，Windows 11，NVIDIA 621.47，PyTorch `2.14.1+cu130`，CUDA 13.0；nv-uefi-unlocker **v2.3.0-rc6**；其他平台细节未提供。
- **同卡 34 SM → 36 SM（同一 Windows 会话、同一调频曲线、同一 175 W 上限、Tensor 加速状态）**，8192³ GEMM，F 组每配置/精度 8 区块：
  - **FP16**：77.549 → **79.908 TFLOPS（+3.04%）**；平均 SM 时钟 2478 → 2410 MHz；平均板卡功耗 174.49 → 174.68 W；
  - **FP8 E4M3→FP32（PyTorch 默认路径）**：141.503 → **134.011 TFLOPS（−5.29%）**；平均 SM 时钟 2407 → 2318 MHz；功耗 174.60 → 174.56 W；
  - 两精度在 34/36 SM 下的数值范围均不重叠；8 blocks。
- **36 SM 下显式 cuBLASLt 算法对照**（8 对配对轮，同输入、输出逐元素一致；算法 35 / tile 20 / stages 15 / split-K 1 / swizzle 1 / FastAccum off）：
  - FP32 输出 L1：默认 133.101 → 显式 **143.474 TFLOPS（+7.79%，8/8 胜）**；
  - FP32 输出 L2（均预分配）：132.823 → 143.250（+7.85%，8/8）；
  - FP16 输出 L3：117.422 → 146.485（+24.75%，8/8；仅测第一个候选）。
- **EFI / 系统内**：引导日志显示执行验证、post-FLR、post-GOP 与交棒均通过；Windows 报告 34 SM / 4,352 核与 36 SM / 4,608 核；后续两次重启均确认 **36 SM + 175 W**（与 F 组计时分开的检查）。原厂基线 165 W，加 `X2` 短测是另一次运行，界面总增幅含功耗/曲线/SM/算法变化。
- **边界**：单卡；F 组按 34 SM 先、36 SM 后顺序测，可能有运行顺序效应；FP8 时钟下降只是相关性（零偏移组差仅 −0.21%）；未在 34 SM 下测同一显式算法；L3 未筛选最优，未验证 H3 端到端或长期稳定性；完整引导/诊断日志含设备标识未公开（已脱敏数据与重绘截图公开）。

## 数据与测量方法

- **F 组**：同一 Windows 会话；34 SM 先测，36 SM 后测；两配置使用同一频率偏移 profile，显存时钟 8951 MHz，核心动态；175 W 上限；每配置每精度 8 个区块，每区块为 6 组 × 20 次 CUDA-event 计时的中位数，再对 8 个区块取均值。**归档时已下载钉 commit 的 `blocks.csv`，复核 F 组 34/36 SM 均值与正文一致**（FP16 77.549/79.908、FP8 141.503/134.011；时钟/功耗均值亦一致）。
- **L 组**：36 SM；8 对配对轮/行；FP8 E4M3 输入、FP32 累加；同对输入/输出格式相同、输出逐元素一致；显式 cuBLASLt 参数如上。默认 PyTorch 路径也可能调用 cuBLASLt，差异在显式选定算法。
- **工具**：报告者自开发 GPU Keybench v1.0.1（公开版只检测/跑分，不执行解锁）；多轮实验由独立脚本完成。许可为 **MIT + NO CLAUDE（MITNC-1.0，排除 Anthropic 使用）**，故本档**不转载**其源码/CSV/PDF/截图，只链接钉 commit 并记录 SHA-256；正文与链接洞见见 `issue-433-body.md`。
- **X2 面板**：不同短测；总增幅相对 165 W 原厂，包含功耗、曲线、SM 数与算法变化，不能当单项收益。

## 边界与未决

- **单卡 n=1**；仅 34→36 SM / 175 W 这一对配置与顺序；无锁定态/其它功率上限/内存配置对照。
- **F 组顺序效应未排除**：34 SM 先、36 SM 后；建议随机化/交替顺序或做同会话 A-B-B-A 复测。
- **FP8 负增益归因未定**：36 SM 下 FP8 时钟也下降（2407→2318 MHz），现有证据只是相关性；零偏移 profile 下 FP8 差仅 −0.21%，说明该 −5.29% 与所测调频 profile 相关，但不是已证因果。
- **L 组不完整**：未在 34 SM 下做相同显式算法的配对测试；L3 只测第一个候选，未做最优筛选、未验证 H3 端到端收益或长期稳定性。
- **硬件/日志缺项**：主板、BIOS、驱动开关、Secure Boot、ReBAR、显示连接未提供；完整 loader/ssdiag 日志因含设备标识未公开；截图是重绘且去除时间戳（记录型证据而非原始截图）；无 GPU-Z、无长稳/温度曲线、无跨多卡样本。
- **设备 ID**：`2803` 非新 ID，兼容性矩阵已有 ✅（#33/#51 等）；本报告不改变 ID 支持层级，只补充 34/36 SM 性能与功耗细节。
- **相关**：#33（RTX 4060 Ti）、#401（RTX 4060 Ti 16GB）；算法思路参考 Harry Chen `unlocked-ada-gemm`（已在 `docs/credits.md` §3b）。

## 归档文件与哈希

本档归档 issue 正文快照；外部钉 commit 文件未转载（许可与体积原因，见上）。以下为 2026-12-30 下载钉 commit `50e8ed27c0acc2df5c763fc63207079e4eaebf1e` 后计算的 SHA-256（文件名对应仓根）：

| 文件 | 位置 | SHA-256 |
|---|---|---|
| [`issue-433-body.md`](issue-433-body.md) | 本档（公开正文快照） | `cc1e8d6c1763adbd9fee1f423ba489770a0a9098f09bd0a7f5393979bf877317` |
| `blocks.csv` | 外部 `tushenCQC/gpu-keybench@50e8ed27…` | `002972f61f83c5715aed269dda1ffacf7c5385b159cc9660750df9a976ff3073` |
| `short-tests.csv` | 外部 | `8ddd9b9881bcfb7d465d72c6a36c76b001b755f5bdcc105c61dac1fef650f2e9` |
| `desktop-history.csv` | 外部 | `9f2a6c1111fb2f7c898d5812b5676581ced046897b049a40a86f89c536b98907` |
| `stress.csv` | 外部 | `e412f34ab27d31c302e6179dff6e184cb11904adab0a82bc705143d1924866ca` |
| `GPU-Keybench-ZH.pdf` | 外部 | `759e21bad3f6dfc4f2704f8b92cc44998d674b37b9e9bedca7aa47152d6620d5` |
| `GPU-Keybench-EN.pdf` | 外部 | `c50f4b90479d965bbb929f1b0660b90d68f678dc06676e1bd1504a713177c092` |
| `GPU-Keybench-ZH.md` | 外部 | `0cdb8c66c6ea9172b5208944264bf0889da8ee9742f0e0aaee44d2062e3f4ddd` |
| `GPU-Keybench-EN.md` | 外部 | `9e9cb4d31288a20abe26e75f4a0d8bc5a8d23ecd3ec102662654b307592aa9c8` |
| `assets/dashboard-en.png`、`assets/dashboard-zh.png`、`assets/panel-fp8.png` | 外部（报告者重绘截图） | 未下载/未归档（在钉 commit 内，见正文链接） |

`SHA256SUMS.txt` 覆盖本档 `issue-433-body.md`。外部文件链接（钉 commit）：<https://github.com/tushenCQC/gpu-keybench/blob/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/blocks.csv> 等；报告 ZIP：<https://raw.githubusercontent.com/tushenCQC/gpu-keybench/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/GPU-Keybench-Report-ZH-EN.zip>。原始 issue：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/433>。

## 关联

- 既有 4060 Ti 记录：#33、#51、#401；Ada GEMM 算法对照灵感：Harry Chen `unlocked-ada-gemm`。
- 本次无共享文档改动；社区记录草稿见 triage 报告。
