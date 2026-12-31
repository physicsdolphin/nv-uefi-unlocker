# Issue #473 — RTX 3090（GA102 `10de:2204`）/ ASUS ROG MAXIMUS Z690 HERO：rc-ampere-diag 六写/59 写 doors59 均 `ResenseBlocked`（41→41 TPC / 82→82 SM；2026-12-30）

来源：[Issue #473](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/473)（报告者 `qwzsea`，2026-12-30T19:50:31Z 提交；归档日期 2026-12-31）

## 结论先行

- **平台**：NVIDIA GeForce RTX 3090（GA102 `10de:2204`）+ ASUS ROG MAXIMUS Z690 HERO（Z690），纯 UEFI（CSM disabled），Windows 11 2630（正文原文「win11 2630」）。
- **工具/载荷**：`nv-uefi-unlocker v2.3.0-rc-ampere-diag`（`BOOTX64.EFI.2.3.0-rc-ampere-diag`，loader banner `built Tue 2026-12-29 01:25:14 +08:00`）；实验载荷 `v67-ga102-pivot-doors59.bin` 重命名为 `v67-ga102-four-plm.bin`（64,000 B，`fnv1a32=0x16c1113d`）。
- **配置**（正文 `\tx.ini`）：
  ```ini
  i_know_what_i_am_doing = 3
  tpc_unlock = GPC0.TPC0
  chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
  output = ultrafast
  ```
- **EFI 结果**：
  - SS/FEAT 解锁成功：booter 执行后 `FEAT_PLM 0xffffff8f → 0xffffffff`，`POST-BOOT FEAT_PLM=0xffffffff`，`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`HANDOFF-OUT` 读回 `ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff`，`ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`。
  - TPC-EDIT 因 **`SECURE_FUSE_RESENSE_DISABLE (0x821058)=0x00000001`** 返回 **`ResenseBlocked`**：`FUSE_CTRL=0xe0040000`、`DEBUGCTRL=0x00000000`、`DSOV=0x00000001`；host Row-0/1 sense 与目标 TPC 写均未执行。
  - `STATUS before=[0x1,0x0,0x0,0x0,0x0,0x0,0x0]`（仅 `GPC0.TPC0` OFF）与 `OPT` 前后不变；`active_tpcs=41→41`、`active_sms=82→82`；`ACTIVE GPC` 7/7。13 个 `ADA_GATE` 读回均 `0xffffffff` open，PLMSCAN `FUSE readable=31/cand=12`、`RESENSE readable=37/cand=0`。
  - 失败后走 `TX: stock signature restored (TPC-EDIT failure unwind)`、`ETpcEdit` 不重试、emergency FLR `VERIFIED`、bridge BME restored，随后 native-GOP 重建并正常链回 Windows。
- **载荷哈希告警**：loader 打印 `payload fnv1a32=0x16c1113d != pinned image 0x0fe485ba (ga102) - PROVENANCE MISMATCH ... continuing for debug`；本报告为调试载荷，非钉版金标。
- **系统内/性能**：报告者明确未运行基准测试，EFI selector 解锁是否转化为实际性能未验证，TPC 数量未增加；仅附件 `ssdiag.txt` 为 GA102 TPC 矩阵节选。
- **拓扑（ssdiag 节选）**：GA102 满 die 7 GPC × 6 TPC = 42 TPC / 84 SM；active **41/42 TPC = 82/84 SM**；`GPC0.TPC0 [OFF]`，`cuts: 1 fuse/OFF, 0 RECONF, 0 protected defect DEF`。
- **结论**：与 #404、#421、#470 一致，GA10x OPT cut 的 `0x821058=1` / `DSOV=1` 墙在 RTX 3090 `2204` + Z690 HERO 上再次复现；当前无软件路径回收该 TPC，报告只确认 SS/FEAT 事务可执行，不构成 TPC/SM 解锁成功。

## 附件与重复链接

正文在 Procedure 与 Raw evidence 两处各放了一组 `loader.log` / `ssdiag.txt` 链接。已下载四份并核对 SHA-256：两组链接分别**逐字节相同**，故归档只保留一份 `loader.log` 与一份 `ssdiag.txt`。

- `loader.log`：220 行，26,253 B，SHA-256 `cdaab9eeaf881462d25780d4d35ccf0b0c2b9df9d94a5a0e31802bd8867391b1`
- `ssdiag.txt`：20 行，1,007 B，SHA-256 `4985b2c366db3e2379c4165a466e8dec0dbf7f44e59f6c43d25adb5bc5b5ab5d`

## 关联与边界

- 报告使用实验分支 `v2.3.0-rc-ampere-diag` + 59 写 doors59 载荷（与 #470 第二轮同 `fnv1a32=0x16c1113d`）；#470 的 59 写同卡读回 `RESENSE readable=37/cand=0`、`0x821058=1`、`DSOV=1`、`34→34 TPC`；本条在 GA102 `2204` 上复现 `41→41 TPC`。
- 报告者未提供 VBIOS/SUBSYS/BIOS 版本、驱动版本、CPU/RAM、Secure Boot/HVCI 或完整 `ssdiag --inventory`；仅有 `ssdiag` TPC 矩阵节选。
- 维护者评论 `8241761714`（2026-12-31T02:24:30Z）是与 #470 相同的“多轮实验方向”构想，属于维护者后续实验计划而非报告者原始内容；未纳入本档案。

## 文件

| 文件 | 说明 | 字节 |
| --- | --- | ---: |
| [`issue-473-body.md`](issue-473-body.md) | Issue 正文快照（含 `\tx.ini`、EFI 结果与两组附件链接） | 1,710 |
| [`loader.log`](loader.log) | 完整 loader 原始日志（v2.3.0-rc-ampere-diag） | 26,253 |
| [`ssdiag.txt`](ssdiag.txt) | `ssdiag` TPC 矩阵节选 | 1,007 |
| `SHA256SUMS.txt` | 归档清单 | — |
