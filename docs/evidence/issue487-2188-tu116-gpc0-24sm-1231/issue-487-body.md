### 工具版本 / Tool version

nv-uefi-unlocker v2.3.0-rc7 · ssdiag 0.9.14 · Windows 11

### GPU 与平台 / GPU and platform

外接 GTX 1650 4 GB 普通版 / External GTX 1650 4 GB (non-SUPER), TU116 A1, PCIe 3.0 ×4

- PCI ID `10de:2188` · SUBSYS `218810DE` · VBIOS `90.16.5b.00.82`
- METAPHYUNI MetaCube M11 Series-PHX · Ryzen 7 7840HS / Radeon 780M
- Windows 11 26H2 (26300.10251) · NVIDIA 621.40 (Legacy)

### 操作过程 / Procedure

对比原厂冷启动与 rc7 U 盘启动，在 Windows 下分别读取拓扑。另一次启动记录了 16 SM 的中间状态。

I compared a stock cold boot with an rc7 USB boot using Windows readbacks. The 16 SM sample came from a separate boot.

| 采样 / Sample | GPC0 / GPC1 / GPC2 (active TPCs) | SM | CUDA cores |
|---|---|---:|---:|
| 原厂 / Stock | 0 / 3 / 4 | 14 | 896 |
| 中间状态 / Separate run | 0 / 4 / 4 | 16 | 1024 |
| rc7 启动后 / After boot | 4 / 4 / 4 | 24 | 1536 |
| 测试后 / After CUDA test | 4 / 4 / 4 | 24 | 1536 |

### EFI 执行结果 / EFI execution result

本次启动恢复了整个 GPC0 和 GPC1.TPC0。日志记录 7 → 12 TPC、14 → 24 SM。复位后 GR 和 RING 均识别到 3 组 GPC。

The rc7 log shows all of GPC0 and GPC1.TPC0 restored in one boot (7 → 12 TPCs, 14 → 24 SMs). GR and RING both went from 2 to 3 GPCs after reset.

### 系统内验证 / In-OS verification

Windows 正常启动。计算测试前后，ssdiag 均显示 3/3 GPC、12/12 TPC、24/24 SM。CUDA 驱动也报告 24 SM。ReBAR 检查未通过，BAR1 仍为 256 MiB。

Windows booted normally. Before and after the test, ssdiag showed all 3 GPCs, 12 TPCs and 24 SMs active. The CUDA driver also reported 24 SMs. The ReBAR check failed (BAR1 remained at 256 MiB).

### 原始证据 / Raw evidence

附件包含脱敏的启动和拓扑日志摘录、完整计算日志及 SHA-256 校验清单。

Attached are redacted loader and ssdiag excerpts, the full CUDA test log and SHA-256 checksums.

[TU116-2188-evidence.zip](https://github.com/user-attachments/files/37041094/TU116-2188-evidence.zip)

### 性能对比 / Performance comparison

30 分钟 CUDA 数值校验覆盖全部 24 个 SM（ID 0–23）。共校验 1,791,503,616 个线程块，整数和 FP32 结果均与主机参考值逐位一致。未做性能对比。

The 30-minute CUDA correctness test covered SM IDs 0–23. Across 2,332,687 launches and 1,791,503,616 blocks, integer and FP32 outputs matched the host reference bit for bit. No performance comparison was made.

### 限制条件与相关记录 / Limitations and related reports

本例为 TU116 普通版 1650 整组 GPC0 恢复。#413 是三组 GPC 原本都活动的 1650 SUPER，#449 是 TU106 版 1650。仅验证这一张卡和上述负载。

This sample adds whole-GPC0 recovery on a TU116 GTX 1650. The 1650 SUPER in #413 already had all three GPCs active, and #449 used TU106. Results are limited to this card and workload.