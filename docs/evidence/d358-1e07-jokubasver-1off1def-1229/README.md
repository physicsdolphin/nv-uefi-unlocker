# D#358 评论 20887965 — Gigabyte RTX 2080 Ti `1e07`：rc6 `tpc_unlock=all-off` 回收 1 OFF，1 DEF 保留，68→70 SM（2026-12-29）

来源：[Discussion #358 评论 20887965](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20887965)（报告者 `jokubasver`，2026-12-29T22:53:22Z；归档日期 2026-12-30）

## 结论先行

- **GPU/平台**：Gigabyte GeForce RTX 2080 Ti，`10de:1e07`，SUBSYS `37AC1458`，`PMC_BOOT_0=0x162000a1`，VBIOS `90.02.0b.40.6b`；ASUS TUF GAMING X570-PLUS (WI-FI)（BIOS 5044，modded with NvStrapsRebar）+ Ryzen 9 5950X；Windows 11 26H2 `26300.10251`；驱动 621.47（`EnableGpuFirmware=1`，GSP 模式）；Secure Boot OFF / HVCI OFF。ReBAR 为固件层 NvStrapsRebar（16 GiB BAR1，size_idx 14），本测试未动。
- **工具/配置**：官方 **v2.3.0-rc6**（默认 12 写 all-gates TU10x payload，`fnv1a32=0xa3e49685`）+ `ssdiag 0.9.13`；`tx.ini`：`tpc_unlock = all-off`、`output = ultrafast`、`i_know_what_i_am_doing = 3`（SS/Quadro override 按 rc6 默认 ON）。
- **厂态基线**（`ssdiag 0.9.13`，冷启动 stock）：6/6 GPC 活动，`STAT_GPC=0x0`；**34/36 TPC = 68/72 SM**；`GPC0.TPC0` 健康 `[OFF]`（`STATUS=0x1, OPT=0x1, DEF/CP=0`）；`GPC1.TPC4` `[DEF]`（`STATUS=0x10, OPT=0x10, DEFECTIVE=0x10, DISABLE_CP=0x10`）；其余 TPC 全 ON。
- **解锁后**（rc6 → Windows 同次启动 `ssdiag 0.9.13`）：`VERDICT [turing]: UNLOCKED`、`CANARY: intact + SS live - no reset, nothing rewrote the state after handoff`；`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT=0`；PLM gates 7/8 OPEN、1 UNREADABLE、0 CLOSED；`TPC reverse shadow: active_tpcs=35 active_sms=70`；**35/36 TPC = 70/72 SM**；GPC0.TPC0 OFF→ON，GPC1.TPC4 `[DEF]` 保留；`cuts: 0 fuse/OFF, 0 RECONF, 1 protected defect DEF`。
- **Quadro + ReBAR 共存**：`QUADRO 0x00409654=0x03900888`、`READOUT_0 0x00409660=0x000003c0`（smooth/poly/twosided=QUADRO、tfq/ttu=ON）；`[PASS] ReBAR: BAR1 base=0x7800000000 aperture=16384 MiB live_idx=14 (0xbc0=0x00000e01 cap_idx=14/14)`；SS + Quadro + NvStrapsRebar 交棒后均保持，canary intact。
- GPU-Z 确认 **4,480 shaders**（4352→4480）；报告者记录默认日志在慢速 4 GB USB 盘上每次 FAT32 flush 约 1.47 s，改 `output=ultrafast` 后整轮 EFI + 交棒 23.7 s（含 3 s 倒计时）。

## 判读与限制

1. 第二份 `1e07` **1 OFF + 1 DEF → 70 SM** 现场样本（第一份 D#358 评论 20801892 + #363），且首次看到 rc6 默认 `tpc_unlock=all-off` + Quadro override + 固件级 NvStrapsRebar 16 GiB 共存。
2. 单卡、单次；无锁定/解锁性能 A/B、无时钟/功耗/长稳、无 S3/S4 测试。
3. 只附 ssdiag 文本节选，无原始 `loader.log`/ssdiag 文件；限制与 D#358 评论 20808230（`all-off-def` 强开 DEF 在另一卡 37 s 内 Xid 13/43）共同支持 `all-off` 保留 DEF 的做法。

## 关联

- 文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（TU102 节）、`docs/turing-tpc-unlock-matrix.md`
- 同卡型：`docs/evidence/issue363-1e07-2080ti-1off-1def/README.md`、`docs/evidence/d358-1e07-2080ti-alloffdef-1227/README.md`
