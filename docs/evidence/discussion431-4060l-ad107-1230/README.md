# Discussion #431 — ASUS ROG G18 RTX 4060 Laptop（AD107 `28e0`）：满 die 24 SM + Tensor Core 解锁 30 分钟稳定测试（2026-12-30）

来源：
- [Discussion #431](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/431)（报告者 `ludwig5088-art`，2026-12-30；正文仅两张截图）
- 交叉回帖：[Discussion #358 评论 20895974](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20895974)（同一报告者，2026-12-30T03:57:12Z；含拓扑/数值摘要）

归档日期：2026-12-30

## 结论先行

- **GPU**（GPU-Z 2.59.0 截图）：NVIDIA GeForce RTX 4060 Laptop GPU，AD107 A1，5 nm，159 mm²，18900M，BIOS `95.07.40.00.DB`，Subvendor ASUS，Device ID `10DE 28E0 - 1043 34B8`，**3072 Unified Shaders（24 SM）/ 48 ROP / 96 TMU**，PCIe x8 4.0 @ x8 3.0，8192 MB GDDR6（Micron）128-bit / 259.2 GB/s，驱动 `32.0.16.1742 (617.42) DCH / Win11 64`（2026-09-30，WHQL），GPU 1595 / Mem 2025 / Boost 1940 MHz（默认 1545 / 2000 / 1890），Resizable BAR Enabled。
- **拓扑**（#358 评论 20895974）：`OPT_TPC_GPC_DISABLE=[0,0,0]`、`OPT_TPC_GPC_RECONFIG=[0,0,0]`、`CTRL_OPT_TPC_GPC=[0,0,0]`、`GPC_OVR=[0,0,0]`、`STATUS_OPT_TPC_GPC=[0x30,0x30,0x30]`；报告者注明该 4-TPC/GPC die 的 STATUS bits[5:4] 是硬连线 1、按工具规则忽略。GPC0/GPC1/GPC2 各 4 TPC 全 ON（每 GPC 8/8 SM），**24/24 SM 满 die，无任何可回收 TPC**。
- **结果（应用/稳定性层）**：30 分钟稳定性测试通过（截图原文：「30 分钟稳定性测试通过」；无崩溃、无蓝屏、未修改当前驱动）：FP16 持续算力 **61.23 TFLOPS**、BF16 持续算力 **61.23 TFLOPS**、累计核对输出 2564.86 亿（约 2.56×10¹¹）个、计算错误 **0**、GPU 平均利用率 90.6%、平均温度 69.3 °C、最高 73 °C、平均功耗 **68.5 W**、相关驱动及硬件警告 0；热机状态额外核对 419 万个计算结果全部正确。
- **报告者摘要（#358 评论）**：相对解锁前，FP16/FP32 Tensor 吞吐 **+83.96%**、BF16/FP32 Tensor 吞吐 **+83.45%**；报告 61.23 TFLOPS 持续性能 / 68.5 W 平均功耗（折算约 0.894 TFLOPS/W，报告者注明是工作负载特定值，持续测试与初始 GEMM 基准测量上下文不同，非通用能效指标）。这是**仅 SS/Tensor 速率解锁**报告：满 die 无禁用 TPC，不存在 TPC 回收；无 `tpc_unlock`/`ovr` 操作。

## 归档文件

| 文件 | 说明 | SHA-256 |
|---|---|---|
| [`stability-30min.jpg`](stability-30min.jpg) | 30 分钟稳定性测试结果页屏摄（含 FP16/BF16 61.23 TFLOPS、0 错误、69.3/73 °C、68.5 W、0 警告；下半部分「二、工作站功能摸底」被截断） | 见 `SHA256SUMS.txt` |
| [`gpuz-4060l.png`](gpuz-4060l.png) | GPU-Z 2.59.0 截图（AD107 `28E0-1043 34B8`、3072 shaders、8192 MB、617.42 DCH / Win11 64、ReBAR Enabled） | 见 `SHA256SUMS.txt` |

## 判读与限制

1. **这是满 die AD107 的 Tensor 解锁参考样本，不是 TPC 开核**：24/24 SM 已在厂态全开，STATUS bits[5:4] 固定为 1 属该 4-TPC/GPC die 的编码形态；没有可被 `tpc_unlock`/OVR 回收的缺口。
2. **性能声明均为报告者口径**：+83.96%/+83.45% 来自报告者摘要，未附同场锁定态原始测量表；30 分钟测试页显示绝对吞吐 61.23 TFLOPS、68.5 W、0 错误。两者测量上下文可能不同（报告者自述），不能互相换算成功耗或同场 A/B。
3. **缺少的字段**：讨论正文只有两张截图；未提供 CPU/主板/BIOS/Windows build、loader 版本/资产哈希、`tx.ini`、EFI/Windows 寄存器读回（ssdiag）、`loader.log`、数值 hash 或更长时间稳定性/温度曲线。截图中的 GPU-Z 只证明设备/驱动/显存/ReBAR 状态，不构成寄存器解锁读回。
4. 与 #369（AD107 `28e1` 4050 Laptop OVR，10/12→12/12 TPC）不同：本卡为 `28e0` 满 die 4060 Laptop，仅 SS 路径。

## 关联

- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（AD107 `28e0` 节）
- 原始讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/431>；交叉回帖：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20895974>
