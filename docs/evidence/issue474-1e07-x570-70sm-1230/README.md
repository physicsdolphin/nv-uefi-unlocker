# Issue #474 — MSI RTX 2080 Ti Duke OC 11GB（TU102 `10de:1e07`）/ ASRock X570 Phantom Gaming 4：rc7 `tpc_unlock=all-off` 34→35 TPC / 68→70 SM（2026-12-30）

来源：[Issue #474](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/474)（报告者 `eurano`，2026-12-30T19:55:11Z 提交；归档日期 2026-12-31）

## 结论先行

- **GPU / 平台**：MSI GeForce RTX 2080 Ti Duke OC 11GB（TU102，`10de:1e07`，SUBSYS `37101462`，BDF `09:00.0`，VBIOS `90.02.17.00.2e`，`PMC_BOOT_0=0x162000a1`）；ASRock X570 Phantom Gaming 4，BIOS `P5.60`（2024-01-18）；AMD Ryzen 7 5800X3D；32 GiB RAM（2×16 GiB @ 3733 MT/s）；Windows 10 22H2 `19045.7943`；驱动 `32.0.16.2147`（621.47，LEGACY）；`EnableRuntimePowerManagement=0`（RTD3 suppressed）。
- **ReBAR**：主板 BIOS 使用 **NvStrapsReBar** 魔改，系统内 BAR1 为 `16384 MiB`（`live_idx=14`、base `0x7800000000`、cap_idx `14/14`）；可用显存 11,264 MiB，`PLATFORM-REBAR` 报 `needs_rebar=no`（`target pair 14/8 = 16384 MiB`）。
- **工具 / 配置**：官方 `v2.3.0-rc7`；`\tx.ini` 为：
  ```ini
  i_know_what_i_am_doing = 5
  tpc_unlock = all-off
  preserve_log
  ```
- **解锁结果**：
  - **BEFORE**（报告者正文摘要）：`34/36 TPC active = 68/72 SM`，`1 fuse/OFF + 1 DEF`；`VERDICT [turing]: NOT_UNLOCKED`，`CANARY: cleared + SS gone`；ReBAR 16 GiB PASS。
  - **AFTER**（附件 `ssdiag_log_2.txt`）：`35/36 TPC active = 70/72 SM`（TU102 6 GPC × 6 TPC × 2 SM 满 die 72 SM）；`cuts: 0 fuse/OFF, 0 RECONF, 1 protected defect DEF`；唯一保留缺口为 `GPC4.TPC3 [DEF]`（`GPC4 STATUS=0x8 / OPT=0x8 / DEFECTIVE=0x8 / DISABLE_CP=0x8`）；`GR_UNIT_TPC sum=35`、`STATUS_OPT_TPC_GPC active=35/36` 一致。
  - **SS/Quadro/状态**：`VERDICT [turing]: UNLOCKED (override values live)`，`CANARY: intact + SS live`；`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x00000008`、`READOUT=0x00000000`、`EN_SW_OVERRIDE=0x00000001`；Quadro `0x409654=0x03900888`、`READOUT_0=0x000003c0`；ReBAR `BAR1 16384 MiB` PASS。
- **GPU-Z 截图**：`msi_duke.png`（GPU-Z 2.57.0）显示 RTX 2080 Ti、`4480 Shaders`（70 SM × 64）、`11264 MB`、VBIOS `90.02.17.00.2E`、驱动 `32.0.16.2147 (NVIDIA 621.47) DCH / Win10 64`、`Resizable BAR Enabled`。
- **限制**：报告者只给了一句 “No artifacts. So far its stable.”；没有 EFI `loader.log`、没有锁定态/解锁态性能 A/B、没有长稳/S3/S4 数据。原始 `ssdiag_log_2.txt` 只有 AFTER 状态；BEFORE 仅来自正文摘要。未报告代码/驱动版本外的内核或 BIOS 安全设置细节；`preserve_log` 是调试臂（每次开机前重命名上一份 `loader.log`）。

## 预期行为说明：无 ReBAR / NvStrapsReBAR 兼容

- 本项目的 loader 与 **无 ReBAR** 以及 **NvStrapsReBAR 魔改 BIOS** 的卡兼容是预期行为：ReBAR 臂只是可选调优/放置，**不是解锁的前提**（loader 预检也会打印 `PREFLIGHT: ReBAR is optional tuning - the unlock does not require it`）。
- 当主板/BIOS 已通过 NvStrapsReBAR 提供所需大 BAR1（本例 16 GiB）时，**不需要再使用本项目的 ReBAR 解锁臂**；`tx.ini` 不写 `rebar`（或显式 `rebar = 0/0`）时 loader 跳过 ReBAR 写，只做 `tpc_unlock`/SS/Quadro 等请求阶段，已有 BAR1 布局保持不变。本报告的 `tx.ini` 即未配置 `rebar`，解锁后 ReBAR 16 GiB 保持 PASS。

## 附件

- `ssdiag_log_2.txt`：`ssdiag 0.9.14` 的 AFTER 输出（826 行，64,199 B，CRLF），包含 inventory、完整寄存器/Tpc 矩阵与 `UNLOCKED` 判定。
- `msi_duke.png`：GPU-Z 2.57.0 截图（原附件为 PNG，385×535）。
- `issue-474-body.md`：issue 正文原始快照（含 BEFORE/AFTER 摘要与 `tx.ini`）。
- 原 issue 无评论、无其他附件；正文“No artifacts”与上传的 `ssdiag_log_2.txt`/GPU-Z 截图并不矛盾，指未附 EFI loader 产物。

## 文件

| 文件 | 说明 | 字节 |
| --- | --- | ---: |
| [`issue-474-body.md`](issue-474-body.md) | Issue 正文快照 | 3,546 |
| [`ssdiag_log_2.txt`](ssdiag_log_2.txt) | `ssdiag 0.9.14` 完整输出（AFTER） | 64,199 |
| [`msi_duke.png`](msi_duke.png) | GPU-Z 2.57.0 截图 | 32,889 |
| `SHA256SUMS.txt` | 归档清单 | — |
