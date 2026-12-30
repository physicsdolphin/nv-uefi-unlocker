# D#253 评论 20864346 — RTX 3060 12GB（GA104 `2487`）Win10 + 595.79 Legacy：EFI + ssdiag 0.8.24 全链读回（2026-12-29）

来源：[Discussion #253 评论 20864346](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/253#discussioncomment-20864346)（报告者 `ankokucao`，2026-12-29T08:08:13Z；归档日期 2026-12-30）

## 结论先行

- **GPU/平台**：RTX 3060 12GB，GA104 `10de:2487`，SUBSYS `1530:1b4c`，BDF `01:00.0`，VBIOS `94.04.71.00.87`；Intel i7-11700K / ASUS TUF GAMING B560M-E（BIOS 2201）；Windows 10 21H2 `19044.7058`，NVIDIA 驱动 `595.79` Legacy RM（`EnableGpuFirmware` 未设置）；纯 UEFI，Secure Boot OFF，SanDisk FAT32 U 盘一次性启动，无自动运行 marker。
- **工具/资产**：报告者本地源码构建 `main 2843c1e01b8e543cfbbda6fb92b58335b57e7233`，`cargo efi-tx`，banner `v2.3.0-rc-ampere-diag`，构建时间 2026-12-29 15:33:03 +08:00；GA102 路径；固定 NVIDIA 610.43.03 源包通过 SHA-256，GSP image 来自本机 595.79 DriverStore（badge route）。
- **EFI 读回**：
  - 冷态：`FEAT_PLM=0xffffff8f`、`SS0=0x14574117`、`SS1=0x00000006`、`FEAT_READOUT_1=0x00400080`；
  - 事务：`TX: V67 present ... payload 64000 bytes`、`FWSEC: WPR2 verified`；`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x14574117 SS1=0x6`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`POST-FLR: verified (selectors survive AON)`；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000`；`CANARY=intact(0x0164c0de/0x0165cafe)`；`FINAL: transaction complete, all DMA released, bridge BME restored`；`HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff`；`CHAIN-BOUNDARY: StartImage enter`。
- **Windows 同次启动读回**（`ssdiag 0.8.24 --select 2487`，管理员临时 `pmxdrv` transport，结束后服务已移除）：`PLM 0x00823804=0xffffffff (OPEN)`、`SS0 0x0082381c=0x88888888`、`SS1 0x00823820=0x00000008`、`READOUT_1 0x00823818=0x00000000 [full speed]`、`CANARY_A/B=0x0164c0de/0x0165cafe -> intact`、`VERDICT [ampere]: UNLOCKED (override values live)`、`CANARY: intact + SS live - no reset, nothing rewrote the state after handoff`，`driver service removed (remove-when-done)`。
- **平台日志细节**：GOP 重排出现一条 `GOP-REORDER: READBACK FAILED - console child at Some(1) of 2 GOP(s); state NOT rolled back`，但随后 POST-GOP 寄存器读回、Windows 启动和系统内 ssdiag 均正常；报告者仅作为平台日志细节记录。

## 判读与限制

1. 这是 `2487`（GA104-die RTX 3060 12GB）第二份独立样本（首份为 D#253 原文，v2.1.11，另有性能/bit-exact 数据）；本样本补的是 **Win10 + 595.79 Legacy + 完整 EFI/Windows 双读回**。
2. **无性能 A/B**：只验证解锁状态；RTD3 注册表项当前未设置（驱动默认允许 runtime D3），未测试睡眠/断电持久性。
3. **本地源码构建，非官方 release 产物**（`main 2843c1e` 本地 `cargo efi-tx`，banner `v2.3.0-rc-ampere-diag`）；GOP-REORDER readback failed 记录在案，但 POST-GOP/Windows/ssdiag 均正常，未作为本次阻断。
4. 无原始日志附件（报告者称完整 `loader.log`/`ssdiag` 仍在本机，可按需提供脱敏版）；`ssdiag 0.8.24` 为较旧版本。

## 关联

- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（GA104 `2487` 节）
- 原讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/253#discussioncomment-20864346>
