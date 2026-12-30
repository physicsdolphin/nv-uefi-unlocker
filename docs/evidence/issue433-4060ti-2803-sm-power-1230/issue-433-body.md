我在同一张 RTX 4060 Ti 上遇到一个有意思的差异。固定 175 W 上限、使用同一条调频曲线时，36 SM 的 FP16 比 34 SM 快 **3.04%**，默认 FP8 却慢 **5.29%**。每项在两种配置下各测 8 个区块，两组数值范围均未重叠。另做的 36 SM 对照中，显式选择 cuBLASLt 算法让 FP8 输入、FP32 输出的吞吐量提高了 **7.79%**。

At 175 W with the same clock-offset profile, 36 SMs gave **+3.04% FP16** and **−5.29% default FP8** compared with 34 SMs. For both precisions the 34-SM and 36-SM ranges did not overlap. In a separate test at 36 SMs, selecting a cuBLASLt algorithm improved FP8 throughput with FP32 output by **7.79%**. Has anyone seen the same split on another AD106?

[中文 PDF](https://github.com/tushenCQC/gpu-keybench/blob/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/GPU-Keybench-ZH.pdf) · [English PDF](https://github.com/tushenCQC/gpu-keybench/blob/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/GPU-Keybench-EN.pdf) · [数据和截图 / Data and screenshots](https://github.com/tushenCQC/gpu-keybench/tree/report-rtx-4060-ti-16gb) · [完整下载 / ZIP](https://raw.githubusercontent.com/tushenCQC/gpu-keybench/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/GPU-Keybench-Report-ZH-EN.zip)

### 工具版本 / Tool version

- nv-uefi-unlocker **v2.3.0-rc6** · Windows 11 · NVIDIA 621.47 · PyTorch 2.14.1+cu130 · CUDA 13.0
- **我的测量工具 / My measurement tool** — [GPU Keybench 源码 / Source](https://github.com/tushenCQC/gpu-keybench) · [Windows x64 v1.0.1](https://github.com/tushenCQC/gpu-keybench/releases/tag/v1.0.1) · [许可 / License](https://github.com/tushenCQC/gpu-keybench/blob/v1.0.1/LICENSE)
- 我用本机检测面板记录短测，并把它整理成了中英文工具。公开版支持自建基准、FP8 算法对照和本地 MCP。工具只做检测与跑分，不执行解锁。下文多轮结果来自单独的实验脚本。
- I developed GPU Keybench with AI assistance to review these measurements in Chinese and English. The public build uses your own reference and offers local MCP tools. It measures performance and does not perform the unlock. The multi-block experiments below used separate test scripts.

### GPU 与平台 / GPU and platform

单卡台式机 / Single-GPU desktop · NVIDIA GeForce RTX 4060 Ti 16 GB · AD106 · PCI ID `10de:2803`. 其他未列出的平台细节不作推断 / Other platform details are omitted.

### 操作过程 / Procedure

从 U 盘启动进入 Windows 后，分别核对引导日志、系统内核心数和功耗读数。F 组在同一次 Windows 启动内先测 34 SM，后测 36 SM，均为 Tensor 加速状态。每种配置测两组，每组四个区块。另在 36 SM 下单独比较两种 FP8 算法。

After USB boot I checked the boot record, GPU topology and enforced power limit separately. Series F used the same Windows session, with 34 SMs measured first and 36 SMs second. Both used the same frequency-offset profile, with the memory clock at 8,951 MHz. Core clocks remained dynamic. The SM configurations were measured in sequence, so run-order effects are possible.

### EFI 执行结果 / EFI execution result

本次引导记录中的执行验证、复位后检查、显示初始化后检查及向 Windows 交接均通过。  
The boot log showed execution verified, positive post-FLR and post-GOP checks, and handoff to the Windows loader.

### 系统内验证 / In-OS verification

Windows 读数为 34 SM / 4,352 核和 36 SM / 4,608 核。后续两次重新启动均确认 36 SM 和 175 W。  
Windows reported 34 SMs / 4,352 cores and 36 SMs / 4,608 cores. I verified 36 SMs and a 175 W limit after each of two later restarts. These checks are separate from the F-series timings.

### 原始证据 / Raw evidence

- [分区块数据 / Blocks](https://github.com/tushenCQC/gpu-keybench/blob/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/blocks.csv) · [逐轮短测 / Short runs](https://github.com/tushenCQC/gpu-keybench/blob/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/short-tests.csv) · [桌面历史 / Desktop history](https://github.com/tushenCQC/gpu-keybench/blob/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/desktop-history.csv) · [压力校验 / Batch checks](https://github.com/tushenCQC/gpu-keybench/blob/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/stress.csv)
- [中文网页版](https://github.com/tushenCQC/gpu-keybench/blob/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/GPU-Keybench-ZH.md) · [English web report](https://github.com/tushenCQC/gpu-keybench/blob/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/GPU-Keybench-EN.md)
- 附件已脱敏。完整引导和诊断日志含设备标识，未公开。截图按实测记录重绘，移除了时间标签。  
  The files are redacted. Full boot and diagnostic logs are withheld because they contain device identifiers. Screenshots were re-rendered from measured records with timestamps removed.

### 性能对比 / Performance comparison

**F · 同一调频曲线 / Same clock-offset profile** — 8 blocks per configuration and precision, TFLOPS.

| GEMM | 34 SM | 36 SM | 36 vs 34 | Mean SM clock (MHz) | Mean board power (W) |
|---|---:|---:|---:|---:|---:|
| FP16 | 77.549 | 79.908 | +3.04% | 2478 → 2410 | 174.49 → 174.68 |
| FP8 E4M3 → FP32 | 141.503 | 134.011 | −5.29% | 2407 → 2318 | 174.60 → 174.56 |

**L · 36 SM，独立算法对照 / Separate algorithm comparison** — 8 paired rounds per row. FP8 E4M3 inputs, FP32 accumulation, identical inputs and output format within each pair.

| Output / allocation | PyTorch default | Explicit cuBLASLt | Change | Wins |
|---|---:|---:|---:|---:|
| FP32 · L1 | 133.101 | 143.474 | +7.79% | 8/8 |
| FP32 · L2, both preallocated | 132.823 | 143.250 | +7.85% | 8/8 |
| FP16 · L3 | 117.422 | 146.485 | +24.75% | 8/8 |

8192 × 8192 方阵，CUDA 事件计时。F 和 L 系列每组计时 20 次，取中位数。每个区块对 6 组的结果再取中位数，再对 8 个区块取均值。L 组的两种路径输出逐元素相等。默认路径也可能调用 cuBLASLt，区别在于是否显式选定算法。

Each 8192³ GEMM block used the median of six groups of 20 CUDA-event timings, taking the median within each group. The table averages eight block scores. Outputs matched element by element within each pair. Explicit selection used algorithm 35, tile 20, stages 15, split-K 1, swizzle 1 and fast accumulation disabled. PyTorch's default path can also use cuBLASLt.

<details>
<summary>GPU Keybench 实测界面 / Measured dashboard, run X2</summary>

![GPU Keybench X2, Windows, 36 SM, 175 W](https://raw.githubusercontent.com/tushenCQC/gpu-keybench/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/assets/dashboard-en.png)

[中文界面](https://github.com/tushenCQC/gpu-keybench/blob/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/assets/dashboard-zh.png) · [同次默认与优化读数 / Default and selected FP8 in run Q3](https://github.com/tushenCQC/gpu-keybench/blob/50e8ed27c0acc2df5c763fc63207079e4eaebf1e/assets/panel-fp8.png)

X2 是另一次短测。界面总增幅对比 165 W 原厂成绩，包含功耗、曲线、SM 数和算法的变化。  
X2 is a different short run. Its total gain compares against 165 W stock and includes changes in power, clocks, SM count and algorithm.

</details>

### 限制条件与相关记录 / Limitations and related reports

- 单卡结果。F 组的 FP8 平均频率也下降了，现有证据无法单独归因。零偏移组的 FP8 差值仅为 −0.21%。尚未做 34 SM 下相同候选算法的配对测试。
- This is one card. The lower FP8 clock is a correlation, not a confirmed cause. With zero offsets, the FP8 difference was only −0.21%. I have not tested the same selected algorithm at 34 SMs.
- L3 只对比了第一个候选，未完成全部筛选。未验证 H3 端到端收益或长期稳定性。L3 tested the first candidate only. I did not establish an optimum, an H3 speedup, or long-term stability.
- 相关实测 / Related reports: [RTX 4060 Ti #33](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/33) · [RTX 4060 Ti #401](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/401). 算法实验参考 / Algorithm selection inspired by [Harry Chen's GEMM study](https://github.com/Harry-Chen/unlocked-ada-gemm).

希望这些数据能补充 AD106 的社区实测记录。若其他人做过相同输出精度的 34/36 SM 对照，欢迎分享相应的频率和功耗。  
I hope this helps the AD106 community record. If you have a comparable result, please include output precision, observed clocks and power.

本帖由 AI 协助整理，数字来自本机实测。 / AI assisted with this write-up. The measurements came from this PC.
