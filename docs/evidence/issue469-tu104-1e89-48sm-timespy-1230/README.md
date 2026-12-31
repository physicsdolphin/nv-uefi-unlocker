# Issue #469 — ASUS RTX 2060 6GB（TU104 `10de:1e89`）/ Intel Z390：rc7 30→48 SM（15→24 TPC，6/6 GPC）+ 48 SM 下 Time Spy 5 档 Afterburner 对照（2026-12-30）

来源：[Issue #469](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/469)（报告者 `z9nnne`，2026-12-30T18:29:44Z 提交；归档日期 2026-12-31）
线程状态：0 条评论；4 个 label（`documentation`、`report`、`TU10X`、`desktop`，`physicsdolphin` 于 2026-12-30T18:30:57Z 添加）；1 个 `hooray` 反应；无附件、无 gist 链接、无完整 `loader.log` 或 `ssdiag` 文件；正文仅内联脱敏摘录。

## 结论先行

- **平台**：ASUS GeForce RTX 2060 6GB（TU104 `10DE:1E89`；报告者称板卡功耗墙 192 W），Intel Z390，Windows 11，NVIDIA 驱动 610.88。主板型号、CPU、BIOS、VBIOS、SUBSYS、Secure Boot/HVCI 状态未报告。
- **工具版本**：boot log 标识为官方 **`v2.3.0-rc7`**；正文未列 `tx.ini`、具体 `gpc_unlock`/`tpc_unlock` 开关或解锁路径。
- **EFI 结果（报告者摘录）**：loader 报告 24 个活动 TPC，复位后验证全部 6 个 GPC。正文原始读回为 `active TPC 15 -> 24, SM 30 -> 48`、`GPC-TPO VERIFIED active_gpcs=6`。TU104 满 die 为 24 TPC / 48 SM（6 GPC），本样本读回达到 24/24 TPC、6/6 GPC。
- **系统内验证（报告者自述）**：CUDA 报 48 个 multiprocessor；NVIDIA 报 6 GB 卡上的 8,192 MiB BAR1 窗口；短 FP32、WMMA、VRAM 一致性检查返回 0 错。未提供 `ssdiag` 输出或寄存器明细。
- **性能（全部在 48 SM 下；无 30 SM 匹配基线）**：先核对 boot log 与 Windows 内 CUDA 报的 SM 数；同一 boot 内比较 5 个 MSI Afterburner 档位，3DMark Time Spy（DX12，2560 × 1440，全屏），显存偏移固定 +800 MHz，全程同风扇曲线与功耗墙。平均 Time Spy Graphics 分数 10,152.5–10,441；报告者选 Profile 2 为默认（峰值的 99.4%），Profile 1 每瓦最好。
- **报告者结论**：Profile 5 峰值 10,441，但频繁撞功耗墙，仅比 Profile 2 高 0.64%；Profile 3 与 Profile 4 只差 1 分；Time Spy 两项 graphics test 与 CPU test 均完成。

## 正文内联原始读回（identifying details removed）

```text
active TPC 15 -> 24, SM 30 -> 48
GPC-TPO VERIFIED active_gpcs=6
CUDA multiprocessor count = 48
BAR1 total = 8192 MiB
```

## 原始性能表（报告者数据，48 SM）

| Profile | Curve point | Core offset | Mean Time Spy Graphics | Board power under load |
|---|---:|---:|---:|---:|
| 1 · Efficiency | 875 mV | +165 MHz | 10,152.5 | 169 W |
| 2 · Daily default | 925 mV | +165 MHz | 10,374.5 | 185 W |
| 3 · Performance | 950 mV | +165 MHz | 10,388.5 | 188 W |
| 4 · Higher voltage | 962.5 mV | +165 MHz | 10,387.5 | 189 W |
| 5 · Benchmark | 1,000 mV | +180 MHz | 10,441 | 190 W |

- 功耗口径（报告者说明）：取 graphics-test 中 GPU 利用率 ≥95% 的每轮采样中位数再平均；电压列是曲线配置点，实际电压随负载变化。
- 报告者旁注：Profile 3 与 Profile 4 仅差 1 分；Profile 5 频繁触及功耗墙、较 Profile 2 仅 +0.64%；Profile 1 每瓦分数最好。

## 自述与原始证据的边界

- **公开证据只有正文内联内容**：4 行脱敏 readback 摘录 + 5 档性能表。没有完整 `loader.log`、`ssdiag` 文本、GPU-Z/CPU-Z 截图、3DMark 结果文件或任何附件；无法独立复核读回与跑分。
- **没有 30 SM 锁定态基线**：所有成绩均在 48 SM 下取得，报告者明确写“no matched 30 SM baseline for this session”，故该表只比较超频档位，**不能据此计算解锁前后的增益倍数**。
- **解锁路径未记录**：正文未给 `tx.ini`、`gpc_unlock`/`tpc_unlock` 配置、是否两段式 FLR、TPC 的 `DEF`/`CP`（`DISABLE_CP`）明细。`active TPC 15 -> 24` 与 `GPC-TPO VERIFIED active_gpcs=6` 是报告者从 boot log 摘出的读回，本档按原文收录，不补推机制。
- **平台字段不完整**：仅写“Intel Z390 / Windows 11 / NVIDIA 610.88”，未给主板型号、CPU、BIOS、VBIOS、SUBSYS、Secure Boot/HVCI、驱动是否 GSP 模式；8,192 MiB BAR1 窗口的来源/设置（是否 ReBAR）亦未说明。
- **报告者自述限制**：单卡本地结果；长期稳定性与 suspend/resume 行为未验证。
- **关联**：正文称本样本“adds a different board sample to the TU104 results in #415”。#415 为 Palit RTX 2060 `1e89` 的两段式 FLR 整 GPC0 复活（30→44 SM / 22 TPC / 6 GPC，2 个工厂 DEF 保留）；本样本读回为 24 TPC / 48 SM / 6 GPC，但缺少 DEF/CP 与解锁开关明细，不能据此判定差异来源。报告者亦为 #425 的 `z9nnne`，但 #469 未给主板型号，不能默认与 #425 的 PRIME Z390-P / BAR1 256 MiB 平台相同。
- **线程完整性**：timeline 仅 4 条 label 事件（无评论、无交叉引用、无 close/reopen）；无评论附件或隐藏内容需要镜像。

## 归档文件与哈希

| 文件 | 说明 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`issue-469-body.md`](issue-469-body.md) | Issue 正文逐字节快照（含内联读回与性能表） | 2,359 | `4efb49c98d9c3af08fa470992ad95f0f6379df014a86e0580681678a07733237` |

`SHA256SUMS.txt` 覆盖 `issue-469-body.md`（不含本 README 与清单自身，遵循本目录既有归档惯例）。原始 issue：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/469>。
