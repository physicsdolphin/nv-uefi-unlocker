# Issue #536 — GTX 1650 后-FLR PES 状态误判与 rollback gate 修复：TU106 `1f0a` 独立复测确认 14→28 SM / 896→1792 CUDA（2027-01-02）

来源：[Issue #536](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/536)（报告者 `Portemaya`，2026-12-31T22:58:48Z 提交；维护者 `physicsdolphin`，2027-01-01T20:12:03Z 收到独立复测成功回复；labels `bug`, `documentation`, `fixed`, `desktop`, `TU11X`；3 条评论，含 1 个 `loader.log` 附件和 2 张 GPU-Z 截图）

## 结论先行

- **原始问题（TU116 `10de:2188`）**：`gpc_unlock = all-off` 后，旧代码把全 `[DEF]` 的空 PES 清除并在 post-FLR 按旧快照做精确位比较，误报 `GPC-TPO MISMATCH reason=pes-status`；失败回滚时 `FLOORSWEEP_PLM` 已被 FLR 关闭，shadow 写回被静默丢弃，最终以未完整恢复状态交棒，Windows 出现 Code 12 / 800×600 / ReBAR BAR1=0（ssdiag 仍读到 9/12 TPC、18/24 SM、UNLOCKED）。
- **修复（commit `3aac8693`，已包含于 `v2.3.0-rc8`）**：PES shadow 规划只清除编辑后含至少一个活跃 TPC 的 PES；all-DEF 空 PES0 保留 pre-edit disable/CP shadow（GPC1 `PES_OPT 0x18→0x8`、`PES_OPT_CP 0x8→0x8`、预期 `PES_STATUS 0x7→0x5`）；post-FLR 检查改为一致性校验（接受 DevInit 对空 PES 的自禁用 `PES_CTRL=0x1`/`PES_STATUS=0x5`，仍拒绝关闭含活跃 TPC 的 PES）；TU11x 在进入失败回滚前若检测到四门关闭，会复用 Pass 2 重开四门后再恢复影子并纠正 FLR。
- **最新回复的独立复测（`BehnamAbrahimi`，2027-01-01T20:12:03Z，TU106 `10de:1f0a`）**：本地编译 commit `36ee161`（确认包含 `3aac869`，Rust 1.101.0，`cmp_fuse` 82 tests passed），`gpc_unlock = all-off` + `tpc_unlock = all-off` + `quadro = false`；ASUS GeForce GTX 1650 GDDR6（TU106）从 **896 CUDA / 14 SM / 56 TMU** 提升到 **1792 CUDA / 28 SM / 112 TMU**（CUDA +100%，Windows 正常启动，GPU-Z 识别；Geekbench 7 OpenCL **34,686→52,374，+51.0%**）；90 W 默认功耗，峰值 90.20 W / 56°C / 1890–1965 MHz，无手动超频或提功耗。维护者随后在 issue 中建议可再开启 Turing config-space ReBAR（无 SBR）以进一步提升显存受限负载性能。
- **`loader.log` 读回**：`TPC-EDIT: RESULT OK - active TPC 7 -> 14, SM 14 -> 28`；`POST-FLR-TU10X: GPC-TPO VERIFIED active_gpcs=3`（`GR_TOPO=0x4020003`, `RING_ENUM_GPC=0x3`, `PES_OPT=0x8`, `PES_CP=0x8`，`PES_CTRL=[0x0,0x1,0x0...]`、`PES_STATUS=[0x0,0x1,0x0...]`）；`GPC-FLR: post-reset topology verified ... Pass 2 FWSEC+Booter re-ignition`；`FINAL: transaction complete`；`HANDOFF-OUT ... tu10x:unlock=true ... canary=intact`；`CHAIN-BOUNDARY: StartImage enter`（17966 ms）。
- **限制**：本次确认是独立 TU106 `1f0a` 卡对 shared Turing 核心修复的验证，原报告者 TU116 `2188` 的复测未出现在该 issue 线程；没有 `ssdiag` 系统内读回，仅 GPU-Z 截图 + Geekbench OpenCL + `loader.log`；单卡单次、未做长稳/游戏测试（报告者注明后续仍需验证），4 GB 显存为瓶颈，未启用 ReBAR。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 原始报告 | `Portemaya`，GTX 1650 TU116 `10de:2188`；`v2.3.0-rc7`；post-FLR `pes-status` 误判 + rollback closed-gate 故障（#536） |
| 最新确认者 | `BehnamAbrahimi`（2027-01-01T20:12:03Z，comment `8289914380`） |
| GPU | ASUS GeForce GTX 1650 GDDR6（TU106），`10DE:1F0A`，SUBSYS `879D1043`，VBIOS `90.06.5E.00.79`，4 GB，128-bit |
| 平台/系统 | ASUS PRIME H410M-A / Intel Core i3-10100F / 16 GB / Windows 11 26H2 / NVIDIA 610.88 / GSP 610.57.01 / PSU Green GP480A-EUD 480W |
| 工具 | 本地构建 commit `36ee161`（含修复 `3aac869`），`cargo efi-tx`，Rust 1.101.0；`cmp_fuse` 82 passed；TX build 验证通过 |
| `tx.ini` | `gpc_unlock = all-off`、`tpc_unlock = all-off`、`quadro = false`；未启用 ReBAR |
| 结果 | 896→1792 CUDA / 14→28 SM / 56→112 TMU / ROP 32 / bus 128-bit；Geekbench 7 OpenCL 34,686→52,374（+51.0%）；loader.log 全链通过、Windows 正常启动 |

## 日志判读

1. `loader.log` 读回明确记录 `TPC-EDIT: RESULT OK - active TPC 7 -> 14, SM 14 -> 28`，`expected_active_gpcs=3`；原始 7 TPC = GPC0/GPC1/GPC2 各 `[0x25,0x3f,0x5]` 切口经 all-off 回收为 `[0x20,0x3,0x4]`，达到 14/18 TPC（28/36 SM）。
2. 修复后的 post-FLR 校验直接通过：`POST-FLR-TU10X: GPC-TPO VERIFIED active_gpcs=3`，且 `PES_OPT=0x8 PES_CP=0x8` 保留 all-DEF 空 PES 的影子，`PES_CTRL`/`PES_STATUS` 的 GPC1=`0x1`（DevInit 自禁用）被接受，不再出现 `reason=pes-status` 误报。
3. 随后的 Pass 2 重新点火、`POST-GOP`/`HANDOFF-OUT`（`tu10x:unlock=true`、canary intact、SS0/SS1/READOUT 正常）与 `CHAIN-BOUNDARY: StartImage enter` 完整；与报告者正文的 GPU-Z 截图和性能数据方向一致。
4. 复测者只报告初始基准通过，明确注明长期游戏/稳定性测试仍待进行；未提供 `ssdiag` 寄存器读回或 ReBAR BAR1 数据（该轮未启用 ReBAR，BAR1 保持 256 MiB）。

## 归档文件

| 文件 | 内容 |
| --- | --- |
| [`issue-536-body.md`](issue-536-body.md) | Issue #536 正文快照（UTF-8，LF） |
| [`comment-8272325753.md`](comment-8272325753.md) | 维护者根因与修复说明快照（2027-01-01T03:42:43Z） |
| [`comment-8289741164.md`](comment-8289741164.md) | 维护者 rc8 复测邀请快照（2027-01-01T20:03:04Z） |
| [`comment-8289914380.md`](comment-8289914380.md) | 最新回复快照：TU106 `1f0a` 复测成功（2027-01-01T20:12:03Z） |
| [`loader.log`](loader.log) | 最新回复附件原始 `loader.log`（708 行，84,147 B） |
| [`gpuz-before.jpg`](gpuz-before.jpg) / [`gpuz-after.jpg`](gpuz-after.jpg) | 最新回复的 GPU-Z 前后截图（原始 JPEG） |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 本目录文件 SHA-256 清单 |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/536#issuecomment-8289914380>
