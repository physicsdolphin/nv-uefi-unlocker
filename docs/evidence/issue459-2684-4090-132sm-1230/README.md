# Issue #459 — RTX 4090（AD102 `10de:2684`）/ Win11 26H2：rc7 全链 + ssdiag 0.9.14 OVR，128→132 SM（2 个健康 RECONF 回收）（2026-12-30）

来源：[Issue #459](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/459)（报告者 `cyh200008`，2026-12-30T15:44:40Z 提交；归档日期 2026-12-31）

## 结论先行

- **平台**：零售 RTX 4090（AD102 `10de:2684`，SUBSYS `167C10DE`，REV A1，VBIOS `95.02.3c.00.12`）；i7-13700K / Maxsun MS-Terminator Z790M D5（BIOS H7.8G）；Win11 26H2 `26300.10253`；驱动 `32.0.16.2147`（621.47）**LEGACY**；Secure Boot OFF、HVCI OFF、vulnerable-driver blocklist ON；原生 ReBAR 32 GiB（`live_idx=15/15`）。
- **上机前只读基线（ssdiag 0.9.14）**：64/72 TPC = 128/144 SM；**GPC0 整组 `[OFF]`**（GPC disabled），**GPC1.TPC0 与 GPC2.TPC0 各 1 个 `[REC]`**（RECONF 切割，`DEFECTIVE=0`、`DISABLE_CP=0`），0 fuse/OFF、0 DEF；`VERDICT [ada]: NOT_UNLOCKED`，canary cleared。
- **EFI 事务**：官方 **v2.3.0-rc7**，`make-usbroot.ps1 -Family 40 -Out G:\`（GSP 固件 badge 模式取自本机 621.47 DriverStore，`v67-ad102-four-plm.bin` 等资产 SHA-256 校验通过），30 s 确认为确认键，链回 `bootmgfw`。进系统同 boot `ssdiag`：**`UNLOCKED (override values live)`**，`SS0=0x88888888`、`SS1=0x8`、PLM `0xffffffff`、canary intact + SS live。
- **系统内 OVR（本帖重点）**：`ssdiag 0.9.14 --ovr-race --sync-wpr --select 2684`；`T_gsp +416 ms` 检出，drop `T_gsp+90 ms` / WPR1-lock+1 ms restore 全部写回读校验 OK；**`RESULT=RACE-OK`**；PnP disable/enable 后驱动重新接管（nvidia-smi 正常）；复验 **66/72 TPC = 132/144 SM**（`ssdiag-verify2.txt`），SS/ReBAR/canary 保持。
- **与既有 2684 记录差异**：此前 #237 评论 / D#358 的 2684 先例为 OVR 128→130 SM（单 TPC 回收）；本卡为 **2 处健康 RECONF**，两个均无 DEF/CP 标记，故 +4 SM 到 132。GPC0 整组禁用（6 TPC）未尝试，Ada 整 GPC 路径仍是候选。
- **附带 ACE-BOOT 数据点（关联 #388）**：本机 `SSDIAG_PMXDRV` 连续两次 `StartService failed: win32 31`；排查无残留服务、Smart App Control off、HVCI off、仅 Defender；根因是腾讯 ACE 反作弊 `ACE-BOOT` 内核驱动在运行。`sc stop ACE-BOOT` 后 ssdiag 立即完成完整读取，用完 `sc start ACE-BOOT` 恢复；与 #388 评论区 ACE 案例同形，Windows 11 26H2 同样成立。

## 边界如实

- 单卡单次；无锁定态性能 A/B；无长稳、S3/S4 未测；OVR 的驱动接受以 `nvidia-smi` 正常工作为据，未跑 CUDA `%smid` 覆盖验证；易失性预期：重启/断电后 SS 锁与 132 SM 均回出厂，需 U 盘 + OVR 各重跑一次。

## 文件

| 文件 | 说明 |
| --- | --- |
| `issue-459-body.md` | Issue 正文快照 |
| `gist-files.tsv` | Gist 清单（URL/size/SHA-256） |
| `ssdiag-verify.txt` | U 盘解锁后、OVR 前（UNLOCKED，128 SM 基线）完整输出 |
| `ssdiag-ovr.txt` | OVR RACE-OK 全程日志 |
| `ssdiag-verify2.txt` | OVR 后复验（132 SM）完整输出 |
| `SHA256SUMS.txt` | 归档文件 SHA-256 清单 |
