# Issue #512 — Lenovo Y7000P IRX9 / RTX 4070 Laptop（`10de:2860`）：ComfyUI SDXL 出图中位 27.095→19.816 s（+36.7% 吞吐），稠密 FP16 74.09 TFLOPS（2026-12-31）

来源：[Issue #512](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/512)（报告者 `anoslide`，2026-12-31T13:25:59Z 提交；labels `documentation`/`report`/`ada`/`mobile`；归档 2027-01-01，0 条评论）

## 结论先行

- **应用层 A/B 成功**：Lenovo Legion Y7000P IRX9（83DG，RTX 4070 Laptop 8GB `10DE:2860`，Win11，NVIDIA 591.86）上，B 轮启动日志标注 `nv-uefi-unlocker v2.2.1`，事务完成并交棒 Windows；A 轮为改动前基准（无 EFI 读回记录）。具体构建来源/自定义修改未独立核实。
- **ComfyUI SDXL**：WAI Illustrious v17，1024×1344，batch 1，28 steps，CFG 6，Euler ancestral，normal，denoise 1，tile VAE 256/64，固定提示词/种子；预热 1 张后连续 5 张计时，轮间 PNG SHA-256 逐一相同（6/6）。五种子中位耗时 **27.095 → 19.816 s**，单张耗时 −26.9%，吞吐 **+36.7%**；五个配对全部更快（+34.8%～+38.7%）。
- **遥测**：五张计时区间平均 GPU 功耗 66.74→73.33 W、平均温度 86.38→86.51°C（峰值均 94°C）、平均 SM 频率 1974→1825 MHz、估算 GPU 能耗 8907→7137 J（−19.9%，按平均功耗×秒估算，非整机插座）。后几张均出现温度限频，A/B 采样覆盖不同。
- **稠密矩阵**：解锁后同 boot PyTorch `torch.mm` 8192²（FP32 acc，CUDA events，5 组×3 次中位）：FP16 **74.09 TFLOPS**（相对 36 SM × 3105 MHz 理论参考 57.23 为 +29.5%），BF16 **75.15 TFLOPS**（+31.3%）。
- **限制**：**无 Windows 内专用寄存器读回**（`ssdiag` 未做），无法从寄存器独立验证硬件状态；无原始启动日志/完整系统清单；A/B 跨天、每条件仅 1 轮 5 张；温度为后段限频混杂。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `anoslide` |
| Issue | [#512](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/512)（2026-12-31T13:25:59Z；labels `documentation`/`report`/`ada`/`mobile`；0 评论） |
| GPU | RTX 4070 Laptop GPU 8 GB，`10DE:2860`（Lenovo Legion Y7000P IRX9 83DG） |
| 平台/系统 | Lenovo Legion Y7000P IRX9（83DG）；Windows 11；NVIDIA 591.86；AC 电源、高性能电源计划；ComfyUI 0.34.0，PyTorch 2.13.0+cu130，Python 3.13.14；FP16 权重 / BF16 VAE |
| 工具 | B 轮启动日志标注 `v2.2.1`（构建来源/修改未独立核实）；A 轮无 EFI 读回；无 `ssdiag` 寄存器读回 |
| 结果 | SDXL 五种子中位 27.095→19.816 s（吞吐 +36.7%，全部配对更快，PNG 6/6 相同）；平均功耗 66.74→73.33 W、SM 时钟 1974→1825 MHz、估算能量 −19.9%；FP16 74.09 / BF16 75.15 TFLOPS |

## 判读与限制

1. **应用层记录，不是寄存器验证**：没有 `ssdiag`/`loader.log`/原始 CSV 之外的系统清单；B 轮 EFI 日志标注 v2.2.1，但报告者明确说“构建来源及自定义修改未独立核实”，A 轮也没有 EFI 读回。结论只针对该机应用表现，不能替代读回。
2. **跨天 A/B**：A 轮与 B 轮为次日复测，环境温度/后台/性能模式未完全锁定；两轮均预热，但后几张均出现限频，遥测覆盖不同（A 264 / B 193 有效点），能量估算基于 `nvidia-smi` 0.5 s 采样，误差不可忽略。
3. **每条件一轮 5 张**：只有统计配对（5 种子），没有多轮重复/随机顺序；PNG 逐字节相同只证明输出一致，不证明数值/寄存器状态。
4. **单卡单模型**：只测 SDXL 一个模型、一个分辨率/采样配置；没有长稳、S3/S4、游戏/LLM/其他模型，也不外推到其他 `2860` 笔记本。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-512-body.md`](issue-512-body.md) | Issue #512 正文快照（UTF-8，LF） | 5,928 | `a7fa59cff59d28e067fe9e16b6c3403425dabb9e587ff9cc1104264da443948b` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/512>
