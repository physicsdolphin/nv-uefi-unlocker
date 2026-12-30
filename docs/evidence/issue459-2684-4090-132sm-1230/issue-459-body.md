### Summary

零售 RTX 4090（`10de:2684`，AD102）在 Windows 11 上走官方 v2.3.0-rc7 U 盘全链解锁 + `ssdiag 0.9.14 --ovr-race --sync-wpr` 系统内 OVR：**`UNLOCKED (override values live)` + 128→132 SM**（2 个健康 RECONF TPC 全部回收）。本卡缺口构成为 GPC0 整组禁用（6 TPC）+ GPC1.TPC0/GPC2.TPC0 两处 RECONF（`DEF=CP=0`），无 DEF 保护核。未做性能 A/B（待补）。

### Environment

- GPU: NVIDIA GeForce RTX 4090，`10de:2684` SUBSYS `167C10DE` REV A1，VBIOS `95.02.3c.00.12`
- Driver: `32.0.16.2147`（621.47），LEGACY 模式（`EnableGpuFirmware` unset）
- OS: Windows 11 26H2 build 26300.10253
- CPU/Board: i7-13700K / Maxsun MS-Terminator Z790M D5，BIOS H7.8G
- Gates: Secure Boot OFF，HVCI OFF，vulnerable-driver blocklist ON（钉死哈希不在列）
- ReBAR: 原生开启（32 GiB aperture，`live_idx=15/15`）

### 上机前只读基线（ssdiag 0.9.14）

- 64/72 TPC = 128/144 SM；TPC 矩阵：GPC0 整组 `[OFF]`（GPC disabled），GPC1/GPC2 各 1 个 `[REC]`（RECONF 切割，`DEFECTIVE=0`、`DISABLE_CP=0`），0 fuse/OFF，0 DEF
- `VERDICT [ada]: NOT_UNLOCKED`，canary cleared（冷启动出厂态）

### U 盘事务（v2.3.0-rc7）

- `make-usbroot.ps1 -Family 40 -Out G:\`：GSP 固件走 BADGE 模式，从本机 621.47 DriverStore 提取（`gsp_ga10x`/`gsp_tu10x`），`v67-ad102-four-plm.bin` 等全部 SHA-256 校验通过
- U 盘引导，30 秒确认窗口按确认，全链通过并交棒 Windows（chain 钉死 bootmgfw）
- 进系统同引导 ssdiag：**`VERDICT [ada]: UNLOCKED (override values live)`**，`SS0=0x88888888` / `SS1=0x00000008`、PLM `0xffffffff`、canary intact + SS live（见 `ssdiag-verify.txt`）

### 系统内 OVR（本帖重点）

- 命令：`ssdiag 0.9.14 --ovr-race --sync-wpr --select 2684`
- 时序：`T_gsp` +416 ms 检出，drop（T_gsp+90 ms）/ WPR1-lock+1 ms restore 全部写回读校验 OK
- `RESULT=RACE-OK`；PnP disable/enable 触发，驱动重新接管后接受新拓扑（nvidia-smi 正常出工）
- 复验：**66/72 TPC = 132/144 SM**（见 `ssdiag-verify2.txt`），SS/ReBAR/canary 全部保持

### 与既有 2684 记录的差异

兼容性矩阵与 D#358 的 2684 先例是 OVR 128→130 SM（单 TPC 回收）；本卡熔丝为 **2 处健康 RECONF**，两个都无 DEF/CP 标记，故 +4 SM 到 132。再次印证「同型号不同批次缺口构成不同，以逐卡读回为准」。GPC0 整组禁用（6 TPC）未尝试——Ada 整 GPC 路径仍是候选待实机。

### 附带数据点（关联 #388）

本机 ssdiag 的 `SSDIAG_PMXDRV` 连续两次 `StartService failed: win32 31`。排查：无残留服务、Smart App Control off、HVCI off、仅 Defender。根因为**腾讯 ACE 反作弊的 `ACE-BOOT` 内核驱动在运行**——`sc stop ACE-BOOT` 后 ssdiag 立即完成完整读取（用完已 `sc start` 恢复）。与 #388 评论区 ACE 案例同形，Windows 11 26H2 上同样成立。

### 边界如实

- 单卡单次，无锁定态性能 A/B、无长稳、S3/S4 未测
- OVR 的驱动接受以 nvidia-smi 正常工作为据，未跑 CUDA `%smid` 覆盖验证
- 易失性预期：重启/断电后 SS 锁与 132 SM 均回出厂，需 U 盘 + OVR 各重跑一次

### 附件（gist）

[证据日志 gist](https://gist.github.com/cyh200008/9530d9e2c6193a1c206838d3f296973a)：

- `ssdiag-verify.txt` — U 盘解锁后、OVR 前（UNLOCKED，128 SM 基线）
- `ssdiag-ovr.txt` — OVR RACE-OK 全程日志
- `ssdiag-verify2.txt` — OVR 后复验（132 SM）