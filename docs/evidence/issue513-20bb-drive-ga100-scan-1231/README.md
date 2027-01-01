# Issue #513 — NVIDIA DRIVE-PG199-PROD（GA100 `10de:20bb`）拓扑/熔丝/RIR/PLM 只读扫描：96/128 SM active，GPC2/6 禁用，resense 无效果（2026-12-31）

来源：[Issue #513](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/513)（报告者 `womawo`，2026-12-31T13:52:50Z 提交；labels `documentation`/`report`/`ampere`/`desktop`；归档 2027-01-01，0 条评论）

## 结论先行

- **GA100 只读扫描（不在主线支持族）**：NVIDIA DRIVE-PG199-PROD，`10de:20bb`，SUBSYS `10de:14a1`，GA100 A1 `PMC_BOOT_0=0x170000a1`，32 GiB HBM2e ECC，VBIOS `92.00.A0.00.01`；AMD EPYC 7702 / Ubuntu 26.04.1 LTS kernel 7.0.0-48-generic / NVIDIA 580.105.08 GSP active；无头计算卡（3D controller），SB off，BAR1 16 GiB。
- **拓扑/熔丝**：PTOP 8 GPC × 8 TPC × 2 SM = 128 SM，12 FBP / 24 FBPA；`OPT_GPC_DISABLE (0x820350)=0x44`（GPC2/6 整组关闭，活跃 **96/128 SM**），`TPC_GPC6_DEFECTIVE=0x40`（GPC6.TPC6 坏，余 15 TPC/30 SM 完好）；`OPT_FBP_DISABLE=OPT_FBP_DEFECTIVE=0x852`（活跃 8 FBP / 4096-bit）；`LMR 0x100ce0=0x20a`（32 GiB）；`OPT_SS0_FUSE/OPT_SS1_FUSE=0`、`READOUT_1=0`（full speed）；`AD1X_CYA=0x2e`、`AD1X_CFG=0x80000008`、ReBAR cap 64M..16G / ctl 16G。
- **门控/熔丝/RIR**：`DSOV=1`、`SBFE=1`、`SECURE_FUSE_RESENSE_DISABLE=1`、`DISABLE_FUSE_PROG=0`；508 行熔丝（`FUSE_REG_50=0x01fb01e8`，rows_sha256 `39b9e6a4…`）：`0x000..0x0dd` OTP、`0x0de..0x123` FF 已用 70 行、`0x124..0x1e7` FF 全 0 196 行、`0x1e8..0x1fb` IFF 20 行；RIR 8 行 Row0–6 `0xffffffff`、Row7 `0xffff0923`（0/16 空槽）。另通过 GA100 SEC2 PL3 打开 15 个 Fuse/Ringmaster PLM（含 0x8200e0）后，re-sense / 写 `OPT_GPC_DISABLE` / SW-IFF 均无法改动 `0x820350` 与 DSOV；未执行 `CMD_WRITE`。
- **性能表**：正文给出出厂 vs “调优态”（不同启动、经外部 `gpu_unlock` 打开 0x9a0168/0x9a3c7c + romOverride 放开 VF offset）的 HBM/GEMM/INT 数据（BF16/FP16 +12%，HBM +38.8% 等），**不是本次只读扫描或本项目的解锁结果**，只可作为该卡调优参考，不能归因于 UEFI 事务。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `womawo` / `lumaz` |
| Issue | [#513](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/513)（2026-12-31T13:52:50Z；labels `documentation`/`report`/`ampere`/`desktop`；0 评论） |
| GPU | NVIDIA DRIVE-PG199-PROD，GA100 A1 `10de:20bb`（SUBSYS `10de:14a1`，`PMC_BOOT_0=0x170000a1`，32 GiB HBM2e ECC，VBIOS `92.00.A0.00.01`；PTOP 8 GPC×8 TPC×2 SM=128 SM）；无头单卡 |
| 平台/系统 | AMD EPYC 7702；Ubuntu 26.04.1 LTS（7.0.0-48-generic）；NVIDIA 580.105.08（GSP active）；SB off；BAR1 16 GiB |
| 工具 | `diag-unlock.py v0.9.12` + 508 行熔丝转储；GA100 SEC2 PL3 打开 15 个 Fuse/Ringmaster PLM 后读 RIR / 尝试 re-sense；未跑 UEFI loader、未写 `CMD_WRITE`、未解锁 |
| 结果 | 96/128 SM active（GPC2/6 整组禁）；DSOV=1 / SBFE=1 / RESENSE_DISABLE=1；15 PLM 开 + re-sense/写 0x820350 无效果；RIR Row0–6 ffffffff / Row7 ffff0923 |

## 判读与限制

1. **族外**：`diag-unlock.py` 明确判 `10de:20bb` 为 out-of-scope（GA100 不在 tu10x/ga10x/ad10x 族），本项目主线并无 GA100 解锁/恢复流程；本报告价值是 GA100 熔丝/拓扑/PLM/RIR 的一手扫描与“re-sense 被 DSOV/RESENSE_DISABLE 挡住”的数据点。
2. **只读/单卡**：未跑 UEFI loader、未做 BAR1 扩容、未解锁；打开 PLM 只用于读取/尝试，没有 `CMD_WRITE` 或 OTP 写入；结果不外推到其他 GA100 SKU。
3. **性能表非本报告解锁**：调优态与出厂态跨启动，且调优依赖外部 `gpu_unlock`/romOverride 方法，不属于本项目；只可作为后续 GA100 研究的背景，不应计入主线性能证据。
4. **数据完整性**：正文给出完整关键寄存器与 508 行摘要，但没有附件原始 ssdiag/diag 日志；`rows_sha256` 与行区间分布可复核。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-513-body.md`](issue-513-body.md) | Issue #513 正文快照（UTF-8，LF） | 5,852 | `9127b36f3d16ceece8947e0db123a1b7f78aa90b13bd24d401a2d80a25abd695` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/513>
