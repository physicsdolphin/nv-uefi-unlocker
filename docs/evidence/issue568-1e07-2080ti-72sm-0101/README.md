# Issue #568 — RTX 2080 Ti 11GB（`10de:1e07`）MSI Z790MPOWER + 610.88 GSP：v2.3.0-rc7 `tpc_unlock=all-off` 34→36 TPC / 68→72 SM，系统内 UNLOCKED（2027-01-01）

来源：[Issue #568](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/568)（报告者 `duahilong`，2027-01-01T12:28:37Z 提交；labels `documentation`、`report`、`TU10X`、`desktop`；0 条评论；0 个附件，原始日志留在本机）

## 结论先行

- **成功报告（EFI 摘录 + 同次启动 ssdiag 摘录）**：**RTX 2080 Ti 11GB（TU102，`10de:1e07`，SUBSYS `1B4C:A018`，BDF `01:00.0`，VBIOS `90.02.17.40.15`，11264 MiB，原厂未改卡/未刷 VBIOS）**；MSI Z790MPOWER（`MS-7E01`，BIOS P.60）/ Intel ES 24C/24T / 48 GB DDR5-7200 / Windows 11 26H2 `26300.10253` / NVIDIA 610.88（`32.0.16.1088`）**GSP 模式（GSP 610.57.01，`EnableGpuFirmware=1`）**；单卡接显示器 + Intel UHD `8086:a788`；Secure Boot OFF、VBS 运行/HVCI 关、ReBAR 未开（BAR1 256 MiB，`can_rebar=no`，平台窗口约 289 MiB）。
- **工具与配置**：官方 **v2.3.0-rc7**（zip `679641CC…A4E44ECC5F`、BOOTX64.EFI `C1530CE3…D1AF3F47`、`v67-tu10x-four-plm.bin` `91065D95…B388B123`、ssdiag 0.9.14 `C368C984…10FB30`）；`make-usbroot.ps1 -Family tu10x -NoInstallPrompt -NoMarkerPrompt -ChainTarget windows`；`tx.ini` 仅追加 `tpc_unlock = all-off`；F11 一次性从 U 盘启动，30s 确认屏按回车，首次即成功并链回 bootmgfw。
- **EFI 与拓扑**：原厂 **34/36 TPC = 68/72 SM**，仅 `GPC0.TPC0` 与 `GPC1.TPC0` 两个健康 `[OFF]`（`DEF=0`，无 DEF）；`tpc_unlock=all-off` 回收后 **36/36 TPC = 72/72 SM / 4608 CUDA**，GPC0..5 全部 6 TPC / 12 SM `[ON]`；`TPC reverse shadow` 显示 `active_tpcs=36 active_sms=72`、`cuts 0`。
- **系统内读回**：同次启动 `ssdiag 0.9.14 --select 1E07`：`QUADRO 0x00409654=0x03900888`、`READOUT_0 0x00409660=0x000003c0`、`VERDICT [turing]: UNLOCKED (override values live)`、`CANARY: intact + SS live`；`[FAIL] ReBAR` 仅因 ReBAR 未启用/平台窗口仅 256 MiB（`PLATFORM-FIT ceiling 256 MiB`，目标 16 GiB），属预期，不是故障。
- **平台/系统限制与坑**：Turing 建议先开 GSP（`enable-turing-unlock.ps1`）并完整重启（本次未试 LEGACY）；Secure Boot 开启时 loader 不执行且 U 盘无 `loader.log`；火绒拦截 `pmxdrv` 需加信任例外；PowerShell 7 跑 `make-usbroot.ps1` 需清理子进程 `PSModulePath`；不要用 `all-off-def`；不要用 S3；XP3G_PLM0 OS 侧 `0xbadf1100 [UNREADABLE:UNDECODED]` 与跨代 `0xbadf5040` 是已知读回形态。
- **限制**：完整 `loader.log`/`ssdiag` 原始文件未上传（保留本机，仅正文摘录 71,162 B loader.log 与 833 行 ssdiag）；单卡单次冷启动；无锁定态基线、无性能测试、无 S3/S4/长稳；无 PROM hash；ReBAR 未尝试（非必需）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `duahilong` |
| Issue | [#568](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/568)（2027-01-01T12:28:37Z；labels `documentation`/`report`/`TU10X`/`desktop`；0 评论；0 附件） |
| GPU | RTX 2080 Ti 11GB，TU102 `10de:1e07`，SUBSYS `1B4C:A018`，BDF `01:00.0`，VBIOS `90.02.17.40.15`，11264 MiB，400 W 默认 / 450 W 最大 |
| 平台/系统 | MSI Z790MPOWER（MS-7E01）BIOS P.60 / Intel ES 24C/24T / 48 GB；Windows 11 26H2 `26300.10253` / 610.88 GSP 610.57.01；Secure Boot OFF；单卡 + UHD iGPU；ReBAR 关（256 MiB） |
| 工具 | 官方 `v2.3.0-rc7`（未改）；`tu10x` 资产；FAT32 U 盘 F11 一次性启动；`tx.ini` `tpc_unlock = all-off` |
| 结果 | 34→36 TPC / 68→72 SM / 4608 CUDA；ssdiag `UNLOCKED` + canary intact + Quadro/SS 读回；ReBAR 未启用 |

## 读回与判读

1. **拓扑与回收**：正文给出 `GPC0.TPC0`、`GPC1.TPC0` 两个健康 OFF、0 DEF 的精确矩阵，`all-off` 后 36/36 TPC 全 ON；与 #362/#558 同型（2 个健康 TPC 切口 → 72 SM）。报告者提醒同型号有 1 OFF + 1 DEF（70 SM）或 2 DEF（68 SM），必须逐卡只读 `ssdiag` 读回，不能按 SKU 推断。
2. **系统内验收**：同次启动 ssdiag 读回 `QUADRO 0x409654=0x03900888`、`READOUT_0 0x3c0`、`VERDICT turing UNLOCKED`、`CANARY intact + SS live`、`total: 36/36 TPC = 72/72 SM`、`cuts 0`；与 EFI 日志一致。虽然完整文件未上传，但正文摘录足够确认本次事务结果；无原始文件独立复核。
3. **ReBAR 与读回噪声**：`[FAIL] ReBAR` 是未启用 ReBAR/平台预取窗口仅约 289 MiB 的预期只读判定；`XP3G_PLM0` 的 `0xbadf1100` 与跨代 `0xbadf5040` 已在报告者备注及本仓文档中归类；本次没有尝试 ReBAR，也没有报告 SBR 挂死。
4. **限制**：无 `loader.log`/`ssdiag` 原件、无 PROM hash、无锁定态基线、无性能/长稳/S3/S4；单次冷启；GSP 模式首次测试，未测 LEGACY。归档为成功分享，无活跃问题，不要求追加数据即可关闭。

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/568>

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-568-body.md`](issue-568-body.md) | Issue #568 正文快照（UTF-8，LF） | 10,163 | `111e7ca778d6eebf611d6561d5bbcd42930861715f3d449052ee6266d849c9fe` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |
