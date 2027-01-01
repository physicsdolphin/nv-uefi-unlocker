# Issue #512: [Report] RTX 4070 Laptop (2860) · Lenovo Y7000P IRX9 · Windows 11 · ComfyUI SDXL +36.7% throughput

- Author: @anoslide
- Created: 2026-12-31T13:25:59Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/512
- State: OPEN
- Labels: `documentation`, `report`, `ada`, `mobile`
- Archived: 2027-01-01

## Original body

### 工具版本 / Tool version

B 轮启动日志标注 nv-uefi-unlocker v2.2.1。具体构建来源及自定义修改未独立核实。

### GPU 与平台 / GPU and platform

- Lenovo Legion Y7000P IRX9（83DG），GeForce RTX 4070 Laptop GPU，8 GB，PCI ID 10DE:2860。
- Windows 11，NVIDIA 591.86。接通交流电源，Windows 高性能电源计划。
- ComfyUI 0.34.0，PyTorch 2.13.0+cu130，Python 3.13.14。PyTorch attention，模型权重 FP16，VAE BF16。

### 操作过程 / Procedure

A 轮为改动前的基准，B 轮为次日的复测。两轮测试前都手动关闭了其他后台应用。预热开始时，GPU 首次采样温度分别为 60°C 和 59°C。

每轮启动独立的本地 ComfyUI 进程，先预热一张，再按相同顺序连续生成五张。两轮的模型校验值、提示词、节点、种子、启动参数、驱动和软件版本记录均一致。未独立记录完整的启动介质准备过程。

### EFI 执行结果 / EFI execution result

B 轮本次启动日志记录了目标显卡的事务完成，交接给系统时显示成功。A 轮没有单独的 EFI 读回记录。

### 系统内验证 / In-OS verification

B 轮正常进入 Windows，显示和 NVIDIA 驱动正常。同一次启动下完成了下述应用测试。未做 Windows 内的专用寄存器读回，无法凭应用计时独立验证硬件状态。

### 原始证据 / Raw evidence

下表给出全部正式计时数据。未附原始启动日志和完整系统清单，以免披露设备标识和本地路径。现有结论仅针对这台机器的应用表现。

[ComfyUI-paired-results.csv](https://github.com/user-attachments/files/37053971/ComfyUI-paired-results.csv)

### 性能对比 / Performance comparison

同一台笔记本，WAI Illustrious v17 连续出图。五个种子的中位耗时从 **27.095 秒降至 19.816 秒**，单张耗时缩短 26.9%，按中位耗时折算的吞吐量提升 36.7%。五组配对都更快。计时图和预热图的 PNG 文件 SHA-256 在两轮间逐一相同（6/6）。

- WAI Illustrious SDXL v17，1024 × 1344，batch 1，28 步，CFG 6，Euler ancestral，normal，denoise 1。分块 VAE 解码，tile 256、overlap 64。关闭高清修复、预览和自定义节点。
- 固定山湖风景提示词。每轮预热种子 20261036，耗时 36.301 / 30.141 秒，均排除在统计之外。
- 按 ComfyUI 服务端 execution_start 至 execution_success 计时，含采样、解码和临时 PNG 保存。允许复用模型及文本编码缓存，采样、解码和保存节点均重新运行。

| 种子 | A 基准（秒） | B 复测（秒） | 出图速度变化 |
| ---: | ---: | ---: | ---: |
| 20261037 | 24.358 | 17.659 | +37.9% |
| 20261038 | 26.197 | 18.894 | +38.7% |
| 20261039 | 27.095 | 19.816 | +36.7% |
| 20261040 | 27.781 | 20.195 | +37.6% |
| 20261041 | 28.035 | 20.796 | +34.8% |
| **中位数** | **27.095** | **19.816** | **+36.7%** |

| 五张计时区间 | A 基准 | B 复测 |
| --- | ---: | ---: |
| 合计耗时（秒） | 133.466 | 97.360 |
| GPU 平均功耗（W） | 66.74 | 73.33 |
| GPU 采样峰值功耗（W） | 116.95 | 126.78 |
| GPU 平均温度（°C） | 86.38 | 86.51 |
| GPU 采样峰值温度（°C） | 94 | 94 |
| 平均 SM 频率（MHz） | 1974 | 1825 |
| 显存采样峰值（MiB） | 7112 | 7060 |
| GPU 估算能耗（J / 五张） | 8907 | 7137 |

GPU 数据由 nvidia-smi 约每 0.5 秒采样，A/B 各 264 / 193 个有效采样点。每张图用计时区间的平均 GPU 功率乘以秒数，再把五张相加。B 轮估算 GPU 能耗降低约 19.9%。该估算覆盖整块 GPU，未测量整机插座功耗。

#### RTX 4070 Laptop 稠密矩阵乘法：理论参考值与实测

| 输入精度（FP32 累加） | 原厂模式理论参考值 | 解锁后实测中位数 | 超出理论参考值 |
| --- | ---: | ---: | ---: |
| FP16 | 57.23 TFLOPS | **74.09 TFLOPS** | **+29.5%** |
| BF16 | 57.23 TFLOPS | **75.15 TFLOPS** | **+31.3%** |

**参考值的推算依据**　[NVIDIA Ada 架构白皮书（附录 A）](https://images.nvidia.com/aem-dam/Solutions/geforce/ada/nvidia-ada-gpu-architecture.pdf#page=29)列出 RTX 4090 在这两种精度下的稠密峰值均为 165.2 TFLOPS。按 128 个 SM、2.52 GHz 折算，约为每个 SM 每周期 512 次浮点运算。假设 RTX 4070 Laptop 原厂模式的每周期吞吐相同，以本机的 36 个 SM 和 [NVIDIA-SMI](https://docs.nvidia.com/deploy/nvidia-smi/index.html#max-clocks) 报告的最大 SM 频率 3105 MHz 估算，得到 `36 × 512 × 3.105 GHz ≈ 57.23 TFLOPS`。

**实测方法**　解锁后，在与 B 轮 ComfyUI 复测相同的 Windows 启动会话中，用 PyTorch `torch.mm` 测试两个 8192 × 8192 稠密矩阵相乘，采用 FP32 累加。每种精度预热 3 次，用 CUDA Events 计时 5 组，每组 3 次，取吞吐量中位数。

表中百分比仅表示实测值相对上述估算值的差距。3105 MHz 是驱动报告的最大频率，实际运行频率会变化。标题中的 **+36.7%** 来自两轮 ComfyUI 出图计时。

### 限制条件与相关记录 / Limitations and related reports

- 每种条件各测一轮，每轮计时五张。两轮均使用 Windows 高性能电源计划，未单独记录室温和联想性能模式。
- 两轮后几张都变慢。A 轮限频标志只记录了后段，B 轮 171 / 193 个正式采样点显示软件温度限频。采样覆盖不同，不能直接比较两轮限频比例。
- 未测试长时间稳定性、睡眠恢复、其他显卡模式或其他模型。相关同设备 ID 的其他机型记录见 #202 和 #273。
