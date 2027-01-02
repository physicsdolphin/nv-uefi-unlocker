# Issue #678 — EVGA RTX 3080 Ti FTW3（GA102 `10de:2208`）：逐 TPC 切口 die 的 `0x8210xx`/PRI-ring 读回与写拒绝测试（2027-01-02）

来源：[Issue #678](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/678)（报告者 `TERMINATORmdel101`，2027-01-02T08:17:20Z 提交；0 条评论；原 label `report`，归档时补 `documentation`, `ampere`, `desktop`；正文中英双语；附件 10 个已归档；归档 2027-01-02）。

## 结论先行

- **卡与平台**：EVGA RTX 3080 Ti FTW3（GA102 `0xb72`，`10de:2208`，SUBSYS `39673842`，BDF `01:00.0`，7 GPC × 6 TPC = 42 TPC / 84 SM 满 die）；出厂为逐 TPC 切口：`GPC0.TPC0` 与 `GPC1.TPC0` 为干净 `[OFF]`（`DEFECTIVE=0`、`DISABLE_CP=0`、`RECONFIG=0`）→ 40/42 TPC = 80/84 SM；VBIOS `94.02.71.80.86`，驱动 621.47 LEGACY；MSI MPG X870E Carbon（MS-7E49）+ Ryzen 9 9900X3D，Windows 11 26H2，Secure Boot OFF，原生 ReBAR；单独显 + AMD iGPU。
- **本地实验工具（非上游构建）**：loader 为 `v2.3.0-rc8` 从 commit `ab026a5` 本地构建，另加本地修改：在 PLMSCAN RESENSE 中只读逐项列出 `0x8210xx` 窗口（PR #1 风格，**不在 upstream**）；ssdiag 0.9.16 由 main `0f4bb89`（含 #638 PRI-ring telemetry）构建；写测试 payload 由本地 falcgen 生成。wt1 payload SHA-256 `6d376bd4…de287`，报告称 `fnv1a32=0x3a9a1512`；wt5 payload SHA-256 `4c029785…ea90265`，报告称 `fnv1a32=0xa5060343`。`tx.ini` marker `tpc_unlock=GPC0.TPC0`，无 `tx-relock.txt`；每次运行间完整断电。
- **只读特征（wt1/wt5 扫描一致）**：`0x8210xx` 64 字窗口 `readable=34, badf5040=27, badf1100=0`；命名值 `0x821058=1`、`0x821064=0`；非平凡值 `0x821008=0x40`、`0x82105c=0x6c`、`0x821060=0x0b`、`0x821094=0x02`；三连字 `0x821088/8c/90 = 0xbadf510c`（与 27 个 `0xbadf5040` 不同的 client subcode）。**无 `0xbadf1100`**（无 absent/alternate aperture）。PRI-ring（`0x124054 + 0x800*g`）：GPC0/GPC1 `tpc5`，GPC2..GPC6 `tpc6` → 40 TPC，无 `0xbadf2020` orphan，`PRI_RING_TPC_CHECK: MATCH`。
- **写测试**：wt1 写 `0x82105c=0x6c`（幂等）→ 回读 `0x6c`，窗口 byte-identical、PRI-ring UNCHANGED；结论仅为“非干扰”，landed/bounced 不可区分。wt5 写 `0x821064=1`（0→1，非幂等）→ 回读仍 `0`，窗口 byte-identical、PRI-ring UNCHANGED，判定 **BOUNCED**；`HANDOFF-OUT` 与 stock rc8 一致（`ss0=0x88888888`、canary intact），clean FLR，卡正常。报告结论：两个命名块寄存器拒绝主机写，块在实践中写阻挡，与 POR lock 一致，**没有可用于 TPC/SM 恢复的软件杠杆**。
- **系统内**：Windows 11 26H2 正常加载、无 Code 12/43，621.47；基础 SS/Quadro 活；TPC 数仍 40（ssdiag 0.9.16 只读）；原生 ReBAR 未动；未做性能 A/B。

## 归档核对到的问题

- **两份 loader.log 附件重复**：`wt1_loader.log` 与 `wt5_loader.log` 字节完全相同（SHA-256 均为 `bd20bd2e…fa62`，均记录 payload `fnv1a32=0x3a9a1512`），与正文“wt5 使用不同 payload `0xa5060343`、独立 fresh boot”不一致。`wt1_loader_scan.csv` 与 `wt5_loader_scan.csv` 除 `boot_id` 与时间戳外，`0x8210xx` 关键行数值相同（包括 `0x821064=0`）；因此归档只能确认“报告提供的两份扫描输出一致、wt5 尝试同一地址写回 0”，不能独立复核两次不同 payload 的 boot 身份。
- **本地探测存在 blinding**：正文已说明 heavy-secure GA10X-RESENSE probe 会在每次 rc8 six-write 上盲化（读 `0x821058=0`、`active_sms=0`），同日志的只读 `PLMSCAN` 读到 `0x821058=1`；报告将其归因为 probe-path artifact，而非目标写效果。归档日志还显示该本地载荷 `fnv1a32` 不匹配钉版 GA102 镜像（`PROVENANCE MISMATCH`）且本地 TPC-EDIT preflight 失败（`CHECK FAILED preflight`、`active_tpcs=0->0`），因此不把本地 TPC-EDIT 计划判读为 upstream 解锁行为。
- **未验证范围**：只对 `0x821064` 与 `0x821058` 做了写测试；`0x821008/0x821060/0x821094` 等未逐个非幂等写测试；“整个块写阻挡”是从两个命名寄存器 + 27 个受保护字 + POR gate 推断。wt1 是 non-disturbance，不是单寄存器写特征。`0x821064` 不是 resense gate（`0x821058` 才是），即便落地也不是 TPC 解锁。

## 文件清单

| 文件 | 说明 |
| --- | --- |
| `issue-678-body.md` | Issue 正文快照（含 HTML 表格与限制） |
| `inventory-redacted.txt` | 报告者脱敏的 `ssdiag --inventory` 输出 |
| `wt1_loader.log` / `wt5_loader.log` | 两份 loader 日志（归档核对：字节相同；归档副本对分区签名 GUID 追加脱敏） |
| `wt1_loader_scan.csv` / `wt5_loader_scan.csv` | 两份逐项扫描导出（关键行数值相同） |
| `wt1_loader_scan_context.json` / `wt5_loader_scan_context.json` | 扫描上下文（均 `active_tpcs=0->0`、`active_sms=0->0`） |
| `probe_windows.csv` | 两窗口摘要（FUSE 64 字 / RESENSE 64 字） |
| `parse_loader_log.py` | 报告者提供的日志解析脚本（仅存档，未执行） |
| `compat-profile.json` | 报告者生成的兼容性摘要（仅存档） |
| `SHA256SUMS.txt` | 本目录文件 SHA-256 清单 |

## 限制条件

- 本地非上游 loader/probe 修改、本地 falcgen payload（含 `PROVENANCE MISMATCH`）；不能当作 upstream rc8 的官方验证结果。
- 两份 loader.log 附件字节相同、扫描输出除 boot_id 外一致，无法独立确认 wt5 的 fresh-boot payload 身份。
- 单卡单机；无长稳、无性能 A/B、无 S3/S4、无 PROM hash；未尝试或验证 TPC 解锁。
- 仅两个命名寄存器做端到端写测试；其余推断有限。

## 关联

- 相关报告：#169（GA102 deep probes / ResenseBlocked）、#470、#421 / #404（GA102 ResenseBlocked）；#638（PRI-ring telemetry）。
- 文档：`docs/compatibility{,.en}.md` GA102 节、`docs/community-reports{,.en}.md`。
