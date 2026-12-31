# Issue #430 — MSI Raider GE78 HX 14VIG / RTX 4090 Laptop（`10de:2717`，AD103M）：TPC-EDIT `die_id=0x000` 与 Turing 门地址误报；清除 SDEV 门后 OVR 成功 76→78 SM

来源：[issue #430](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/430)（2026-12-30T03:18:13Z 报，报告者 `71975220yao-png`；2026-12-30 成功后补录评论 `8229858076`）
原始附件：[loader.log 36993522](https://github.com/user-attachments/files/36993522/loader.log) · [loader.log 36993552](https://github.com/user-attachments/files/36993552/loader.log)（两 URL 字节相同）· [ssaig.txt 36993577](https://github.com/user-attachments/files/36993577/ssaig.txt)
归档日期：2026-12-30（2026-12-31 补录成功评论）

## 结论先行

- **2026-12-30 成功后补录（评论 8229858076）**：报告者清除 Windows `ssdiag` 的 SDEV gate 并重建干净 rc6 UEFI 配置（移除旧 `tpc_unlock`）后，AD103M `2717` 的 TPC matrix 为 GPC0 `TPC0 [OFF]`、`TPC1–5 [ON]`；GPC1 `TPC0 [REC]`、`TPC1–5 [ON]`；GPC2–GPC6 全 `[ON]`；race 前共 **76 SM / 9728 shaders**。运行 `ssdiag-x86_64-windows-0.9.13.exe --ovr-race --sync-wpr --gpc 1 --select 2717` → **`RESULT=RACE-OK`、exit code 0**；复测 **76→78 SM / 9728→9984 shaders（CUDA cores）**，**GPC1.TPC0 激活**；`GPC0.TPC0 [OFF]` 为 OPT 层切口、Ada OVR 不可恢复；状态易失，冷启后需重放。
- **平台**：MSI Raider GE78 HX 14VIG（MS-17S1），BIOS `E17S1IMS.713`（06/22/2026），i9-14900HX，Windows 11 26H2 `26300.10251`，**RTX 4090 Laptop GPU `10de:2717`**（SUBSYS `14261462`，BDF `0000:01:00.0`，VBIOS `95.03.3e.00.0a`，驱动 `32.0.16.1742` / 617.42），`PMC_BOOT_0=0x193000a1`，AD102 资产族，v2.3.0-rc6（rc5 亦复现）。
- **事务前半成功**：`detach+claim` → `AUTH-SCAN` → `SCRUB` → `FWSEC ok (WPR2 verified)` → `booter fired` → selectors：
  - `POST-BOOT: FEAT_PLM=0xffffffff SS0=0x60204042 SS1=0x6`，`FACTORY FEAT_READOUT_1=0x00410080`；
  - `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；
  - `SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x00100282) READOUT_0 0x823814=0x00000233->0x00000300`。
- **失败点是可选 TPC-EDIT 阶段，不是平台 PLM 锁**：`PMC_BOOT_0=0x193000a1` 的 die_id `0x193` 是 **AD103**，但 `ADA_TPC_LAYOUTS` 只登记了 AD107（`0x197`）；`tpc_die_layout()` 返回 `None` → `execute_tpc_edit` 在 `Preflight` 提前返回，报告默认值尚未填 → 日志打印 `TPC-EDIT: DIE unknown (die_id=0x000) 0 GPC x 0 TPC = 0 TPC / 0 SM full-die`。随后 gate 校验按 `die_name="unknown"` 走了 **Turing 8 门表**（`FEAT_PLM 0x409650`、`DEBUGCTRL_PLM 0x210e0`、`XVE_B_PLM 0x88ab4`、`XP3G_PLM0 0x8e1b0`、`FLOORSWEEP_PLM 0x210dc`、`PMGR_E5C8/E2B0/E2B4`），在 Ada 上读出 `0xbadf5040`/`0xffffff8f` 并全部报 `open_bit=false`，**是错误门表的误导性读数，不是 Ada 的 PLM 被锁**。
- **wind-down 正常**：`stock signature restored (TPC-EDIT failure unwind)` → `TX: transaction failed: ETpcEdit - NOT retrying this session` → `FLR: VERIFIED` / `emergency FLR readback VERIFIED` → native GOP `2560x1600` → 链回 Windows。`HANDOFF-OUT` 仍显示 `ss0=0x88888888 ss1=0x8 … feat_plm=0xffffffff … ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；报告者据此文「transaction did not persist any unlock」是推断（见下）。
- **系统内验证（初报被平台门挡住，后已打通）**：初报时 ssdiag v0.9.13 因 **Secure PCI tier**（ACPI `SDEV=PRESENT` + VBS registry readback 缺失 → fail-closed，尽管 WMI `VirtualizationBasedSecurityStatus=0`）输出 `REFUSED`；这是与 EFI 无关的平台门（#244 文档），不是事务失败。按建议关闭固件 SDEV 选项后，报告者成功运行 `ssdiag 0.9.13` 读取 TPC matrix 并完成 `--ovr-race`。
- **若没有在 `tx.ini` 里武装 `tpc_unlock`，SS + Quadro 事务本身是完整成功的**；报告者却因可选 TPC 阶段失败看到全局 `transaction failed`。Ada 的 `tpc_unlock` 本就不受支持（除 AD107 的显式 `tpc_lock` 外，`tpc_unlock` 仅 Turing 支持）；`run_tpc_edit` 在 die 未识别时继续打错误门表是 loader 的 UX/日志缺陷。

## 证据链（日志关键行）

- `TPC-EDIT: ARMED for 10de:2717: auto=None unlock=[0x1,0x1,0x0,0x0,0x0,0x0,0x0] lock=[0x0,…] gpc=[false,…] ring_steps=0 ring_cmds=[…]`（`loader.log:210`；`tx.ini` 33 字节存在并被 honored；日志未回显原始键值，故不把配置字符串写死）。
- `TPC-EDIT: DIE unknown (die_id=0x000) 0 GPC x 0 TPC = 0 TPC / 0 SM full-die`（`loader.log:495`）。
- `TPC-EDIT: CHECK FAILED preflight: recognised TPC die (PMC_BOOT_0), BAR ready, required PLM gates open, FUSE_CTRL IDLE+CMD=0, FUSE_WDATA=0 (Preflight)`（`:504`）。
- `GATE_KEEP_OPEN` 8 行（`:505-512`）：`FEAT_PLM 0x00409650=0xbadf5040`、`DEBUGCTRL_PLM 0x000210e0=0xbadf5040`、`XVE_B_PLM 0x00088ab4=0xffffff8f`、`XP3G_PLM0 0x0008e1b0=0xffffff8f`、`FLOORSWEEP_PLM 0x000210dc=0xbadf5040`、`PMGR_E5C8_PLM 0x0000e5c4=0xffffffcf`、`PMGR_E2B0_PLM 0x0000e2b0=0xffffffcc`、`PMGR_E2B4_PLM 0x0000e2b4=0xffffffcf`——均为 Turing 地址，非 Ada 门。
- 卸载与收尾（`:513-552`）：stock signature restored、ETpcEdit 不重试、emergency FLR verified、native GOP 2560×1600、Windows 正常启动。
- `ssdiag.txt`：inventory（Win11 26H2、i9-14900HX、MS-17S1、RTX 4090 Laptop 2717、驱动 617.42 LEGACY、RTD3 absent/default runtime D3 allowed）+ 平台门 `SDEV table (ACPI)=PRESENT`、`VBS status (kernel readback)=unverified`、`REFUSED: the Windows "secure PCI" tier is armed…`（#244 文档行为）。

## 代码定位（复核）

- `loader/src/cmp_fuse_core.rs:2365-2367`：`ADA_TPC_LAYOUTS` 仅含 AD107（`0x197`）；`:2376-2389` `tpc_die_layout()` 从 `(boot0 >> 20) & 0xfff` 取 die_id，未命中返回 `None`；`:3879-3880` `execute_tpc_edit()` 遇 `None` 返回 `TpcEditError::Preflight`（未设置 `die_name`/`die_id` 等展示字段）；`:3905-3912` 附近 Ada `tpc_unlock` 返回 `UnlockUnsupported`（但本次更早被 `None` 截断，未到达该错误）。
- `loader/src/cmp_fuse_host.rs:738`：`log_tpc_edit_report` 用默认值打印 `DIE unknown (die_id=0x000) 0 GPC x 0 TPC…`；`run_tpc_edit`（约 `:1210-1220`）仅当 `die_name` 为 `AD107`/`GA102` 才选 `log_ada_gates`，否则走 `log_all_gates`（Turing 8 门），造成上述误报。
- 结论：**`0x193`（AD103/AD103M）未在 Ada TPC 布局表中**，且 Ada 本来不支持 `tpc_unlock`；即使补表也需先按 AD103 的实际 GPC/TPC 几何设计并验证（AD103 混合 GPC 宽度尚非本表已证实项——此点为待核，不在本档断言）。当前正确路径是 SS + Quadro（rc6 默认）以及可选的 IN-OS `ssdiag --ovr-race`（AD103 上已有成功记录，#237 评论 8158901444 等）。

## 边界与未决

- **SS/Quadro 与 OVR 路径已成功（文字确认）**：初报时 loader 日志在 emergency FLR 后仍读回 `ss0=0x88888888 ss1=0x8 feat_plm=0xffffffff`，但当时没有系统内读回（报告者文字「did not persist any unlock」与日志不一致）。后续按正确 Ada 路径（清除 SDEV 门 + 重建不含 `tpc_unlock` 的干净 rc6 配置）运行 `ssdiag 0.9.13` 与 `--ovr-race` 成功，GPC1.TPC0 回收 76→78 SM；完整 `ssdiag` 原始输出仍待补充。
- **SDEV/VBS 平台门**：报告者 WMI `VirtualizationBasedSecurityStatus=0`，但 ssdiag 因 registry 值缺失 fail-closed 报 `REFUSED`（#244 设计）。文档给的固件关闭项是 `Enhanced Windows Biometric Security / Enhanced Sign-in Security`（不同 OEM 位置不同）；不是 EFI loader 的失败，也不影响 EFI 阶段选择器写入。
- **无法确认显示模式**：报告者注明未确认 hybrid vs dGPU-direct/MUX；若走 hybrid，易失态在 driver handoff / RTD3 后是否会丢需额外验证（#284/#292 等）。
- **未完成/待补**：初报失败链的完整 `loader.log` 与 `ssdiag.txt`（inventory/refusal）已归档；成功轮的完整 race stdout、post-race `ssdiag --select 2717` 原始 dump、干净 rc6 `loader.log` 与 `tx.ini` 尚未附上（评论中仅给文字汇总）。无性能/长稳/温度功耗、S3/S4 数据；显示模式（hybrid vs dGPU direct/MUX）仍未知。
- **日志脱敏检查**：未发现邮箱、真实姓名、`C:\Users\…` 路径或设备序列号；`ssdiag.txt` 含本机磁盘/分区 GUID 与 DIMM 型号（公开附件原字节，未改）；`loader.log` 含硬件 BDF/拓扑与通用 EFI 协议 GUID（公开附件原字节）。两个 `loader.log` URL 字节相同（SHA-256 一致），本档去重为 `loader.log` 一份。

## 归档文件与哈希

| 文件 | 说明 | SHA-256 |
|---|---|---|
| [`loader.log`](loader.log) | v2.3.0-rc6 完整 loader 日志（637 行，CRLF；两 URL 去重） | `ce7e12c80bb4ff1ca4af57f62a77f493b9e8d4ae166f1ccb45de718154b9ecd3` |
| [`ssdiag.txt`](ssdiag.txt) | `ssdiag v0.9.13` inventory + secure-PCI REFUSED（原附件名 `ssaig.txt`，103 行，CRLF） | `5d6f55ff64dd96744db6b54ba32c3948b89f5e3b23d2da025674c3f6777a61a3` |
| [`issue-430-body.md`](issue-430-body.md) | 公开 issue 正文快照 | `20caa3051fd2e2a4c27fa2a25f4ccf8e0fe39b9b4f3d1819898b55d29364d029` |
| [`comment-8229858076.md`](comment-8229858076.md) | 报告者 2026-12-30T18:00:17Z 成功补录：清除 SDEV 门、TPC matrix、`RACE-OK`、76→78 SM / 9728→9984 shaders | `ec81f86704039e0d8e2c791a2d3127cd6eb1cf56174ca8d7f67a5aaab1a53806` |

`SHA256SUMS.txt` 覆盖以上 4 文件。原始 issue：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/430>；成功补录评论：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/430#issuecomment-8229858076>。

## 关联

- #244（SDEV/VBS secure-PCI gate 文档）、#369（Ada `tpc_unlock` 返回 `UnlockUnsupported` 的同类原始日志）、#421（GA102 ETpcEdit 失败 unwind 后 SS+Quadro 保留的 A/B）、#237 评论（AD103 OVR 成功路径）、`docs/cmp-fuse-shadow.md`、`docs/faq.md`。
- 本档为 bug 证据归档，不含任何共享文档改动；给用户的机理分析见 triage 报告。
