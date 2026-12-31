# Issue #525 — ASUS RTX 4070（AD104 `10de:2786`）/ Kubuntu 26.04：v2.2.1 分阶段 TX Tensor +47.9–55.1%，46 SM 不变（2026-12-31）

来源：[Issue #525](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/525)（报告者 `SorenVance`，2026-12-31T17:18:38Z 提交；labels `documentation`/`report`/`ada`/`desktop`；归档 2027-01-01，0 条评论）

## 结论先行

- **Linux 分阶段工作流（Stage 0 read-only / Stage 1 agitate-only / Stage 2 TX）全绿**：ASUS RTX 4070（AD104，SUBSYS `1043:88f3`，VBIOS `95.04.3E.80.A2`，215 W；正文未列 PCI ID，按 ASUS 4070 常见 `10de:2786` 归档，待确认）在 Kubuntu 26.04.1 LTS / 专有 NVIDIA 580.196.11 / KDE Plasma Wayland / AMD iGPU 同时带一屏 + RTX 4070 双 4K DP / ReBAR 16 GiB / RTD3 disabled / SB & CSM disabled 下，用官方 **v2.2.1**（无源码修改，`make-usbroot.sh --family 40 --no-install-prompt`，BADGE 选用本机 580.196.11 GSP）完成。正文未列 PCI ID，按 ASUS AD104 RTX 4070 常见 `10de:2786` 归类（待报告者确认）。
- **Stage 2 EFI 读回**：FEAT_PLM `0xffffff8f→0xffffffff`；SS0 `0x10060161→0x88888888`；SS1 `0x00000001→0x00000008`；READOUT_1 `0x00410080→0x00000000`；POST-FLR selectors verified、native GOP、POST-GOP unlock intact、canary intact、D0、DMA released / BME restored；Stage 1 按契约零 BAR0 写。
- **系统内**：Kubuntu 正常启动、专有驱动初始化、Wayland 桌面与双屏正常、PyTorch CUDA 可用；**CUDA SM 数前后均为 46**（未做 SM/TPC/GPC 解锁）；无 Xid；**未做系统内直接 register readback**（仅 EFI 读回），Quadro 未验证，长稳/S3/真实应用未测。
- **性能**（仓库 `tools/bench/bench_v2.py`，PyTorch 2.11.0+cu128/CUDA 12.8，4096²，400 iters + 3 warmup，215 W，无手动超频/降压，前后同一 Python 环境/驱动；解锁后与 Stage 2 同 boot）：FP16 63.84→**94.40**（+47.87%）、BF16 64.25→**95.30**（+48.33%）、TF32 31.58→**48.99**（+55.13%）、FP32 21.91→21.92（+0.05%）；全部 correctness checks 通过；平均功耗在 Tensor 三项均下降（采样遥测，非积分能量）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `SorenVance` |
| Issue | [#525](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/525)（2026-12-31T17:18:38Z；labels `documentation`/`report`/`ada`/`desktop`；0 评论） |
| GPU | ASUS RTX 4070（AD104，SUBSYS `1043:88f3`，VBIOS `95.04.3E.80.A2`；正文未列 PCI ID，按 4070 `10de:2786` 归类待确认；215 W 功耗墙；无改卡/改 VBIOS）；2×4K DP + AMD iGPU 1×1440p HDMI |
| 平台/系统 | Kubuntu 26.04.1 LTS；专有 NVIDIA 580.196.11（GSP）；KDE Plasma Wayland；NVreg_DynamicPowerManagement=0x00（RTD3 off）；SB/CSM off；ReBAR 16 GiB；USB FAT32 一次性启动、手动确认、无 marker；正文未记录 CPU/主板 |
| 工具 | 官方 `v2.2.1` 只读 + TX 二进制，无本地源码修改；`make-usbroot.sh --family 40 --no-install-prompt`；Stage 0 只读（13 FEAT reads 0 errors）→ Stage 1 `agitate_only=true`（零 BAR0 写）→ Stage 2 实操；`tools/bench/bench_v2.py` |
| 结果 | Stage 2：PLM/SS0/SS1/READOUT_1 全变解锁值，POST-FLR/GOP/canary/D0/DMA/BME 全绿；46 SM 不变；FP16 63.84→94.40（+47.87%）、BF16 +48.33%、TF32 +55.13%、FP32 +0.05%；无 in-OS 寄存器读回 |

## 判读与限制

1. **无系统内寄存器读回**：只是 EFI 阶段读回 + 性能结果；`ssdiag`/`diag-unlock.py` 在 Linux 下未做。按“读回是唯一判据”，此报告比 #524 少一层 in-OS 读回证据，需补 `diag-unlock.py` 的 FEAT 读回（或由报告者附 stage 日志中的读回段）。
2. **未解锁 SM / 未验证 Quadro**：46 SM 前后不变是预期（本流程只做 Ada 张量/默认配置，未开 OVR/TPC）；Quadro 未验证；不要把 TF32/FP16 提升归因于 SM 增加。
3. **性能方法**：4096²、400 iters、单轮前后、前后时钟/功耗未做统计配对；FP32 对照 +0.05% 方向正常；但 `bench_v2.py` 的正确性检查范围有限，且未给多次重复方差。
4. **版本/平台**：官方 v2.2.1（旧版）而非 rc7；GSP 580.196.11 与 BADGE 路径；未记录 CPU/主板/省电模式细节；无长稳/S3/S4/真实应用。5 个附件（stage0/1/2、baseline-stock/unlocked）未镜像。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-525-body.md`](issue-525-body.md) | Issue #525 正文快照（UTF-8，LF） | 9,791 | `dbf03ff731d5b47d561ce01c2825c8559bb48d92e9d5fc5d84c97c6995581ceb` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/525>
