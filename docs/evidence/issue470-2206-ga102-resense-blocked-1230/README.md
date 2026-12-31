# Issue #470 — RTX 3080 10GB（GA102 `10de:2206`）：rc6 标准 SS+Quadro 成功，六写与 59 写 `tpc_unlock` 均 `ResenseBlocked`（34→34 TPC / 68→68 SM；2026-12-30）

来源：[Issue #470](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/470)（报告者 `a1pha-JP`，2026-12-30T18:57:54Z 提交；归档日期 2026-12-31）

## 结论先行

- **卡与平台**：ASUS ROG CROSSHAIR VIII DARK HERO（X570，BIOS 5302 2025-10-03）+ Ryzen 9 5900X + 64 GB DDR4-3600 + Win11 26H2 `26300.10253` + NVIDIA 621.47（`32.0.16.2147`，LEGACY，`EnableGpuFirmware` 未设）。RTX 3080 10GB GA102-200-A1，`10de:2206`，SUBSYS `87AC1043`，BDF `0c:00.0`，VBIOS `94.02.42.00.d6`，10240 MiB；单卡直连 dGPU、纯 UEFI、Secure Boot OFF、HVCI ON（runtime clear）、ReBAR 16384 MiB（`live_idx=14`）。
- **厂态拓扑**：GA102 7 GPC × 6 TPC × 2 SM = 42 TPC / 84 SM；active **34/42 TPC = 68/84 SM**，2 个健康 OPT cut（`GPC0.TPC0`、`GPC1.TPC0`，`DEFECTIVE=DISABLE_CP=0`）+ `GPC5` 整组 `[DEF]`（`STATUS=[1,1,0,0,0,0x3f,0]`、`OPT_GPC_DISABLE=0x20`、`OPT_GPC_DEFECTIVE=0x20`），0 RECONF。
- **标准对照（rc6 默认金标，SS + Quadro）成功**：
  - U 盘 F8 一次性启动与内部 ESP 自启两种方式均跑通（后者 `i_know_what_i_am_doing=5` 5 s 自动确认）。
  - `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`QUADRO 0x823808=0x03900888 (was 0x01000281) READOUT_0 0x823814=0x00000233->0x00000300`；POST-FLR/POST-GOP 均保持；`HANDOFF-OUT` `feat_plm=0xffffffff`、`canary=intact(0x0164c0de/0x0165cafe)`；`FINAL: transaction complete`。
  - 系统内 `ssdiag 0.9.13`：`VERDICT [ampere]: UNLOCKED`、`CANARY: intact + SS live`、SS0/SS1/READOUT_1 PASS、TPC scan 34/42 TPC = 68/84 SM（2 fuse/OFF、0 RECONF、6 DEF protected）、Quadro `READOUT_0=0x300`、ReBAR 16384 MiB PASS。
  - 解锁态短测（同 boot，8192³ cuBLAS，无锁定态 A/B）：FP16 113.75、BF16 115.31、TF32 56.16、FP32 IEEE 22.60 TFLOPS；功耗墙 370 W，最高温 46.6–49.5 °C。
- **第 1 轮六写 TPC 实验失败（`ETpcEdit` / `ResenseBlocked`）**：rc6 + 官方 `v2.3.0-rc-ampere-diag` 六写载荷（`d2a536b0…`，fnv `0x03f94c46`，`tpc_unlock=GPC0.TPC0,GPC1.TPC0`）。SS+Quadro 先成功；FEAT/D0/D8/E0 门开（`0xffffffff`）；`SECURE_FUSE_RESENSE_DISABLE 0x821058=1`、`DSOV=1`、`FUSE_CTRL=0xe0040000`、`DEBUGCTRL=0`；`STATUS/OPT before=after=[1,1,0,0,0,0x3f,0]`、`active_tpcs=34->34`、`active_sms=68->68`；`PLMSCAN FUSE readable=31/cand=12/badf5040=33`，`RESENSE readable=34/cand=0/badf5040=27`；失败 unwind、原厂签名恢复、emergency FLR VERIFIED、系统正常链回 Windows。请求的 `tpc_unlock` 解析为 `[0x1,0x1,0,0,0,0,0]`（GPC0.TPC0 + GPC1.TPC0）。
- **第 2 轮 59 写 doors59 仍失败（完全断电冷启后）**：`v2.3.0-rc-ampere-diag` + `v67-ga102-pivot-doors59.bin`（`ede94c35…`，fnv `0x16c1113d`）。13/13 `ADA_GATE`（12 个 OPTB `0x8200d0..0x8200fc` + `FEAT_OVR_PLM 0x823804`）全 `0xffffffff`；`PLMSCAN FUSE readable=31/cand=12`，`RESENSE readable=37/cand=0/badf5040=27`；`0x821058=1`、`DSOV=1`、`SHADOWS restored=0 failed=0`；`STATUS/OPT before=after`、`active_tpcs=34->34`、`active_sms=68->68`；clean unwind + FLR 后链回 Windows。载荷中 `0x821058=0`、`DSOV=0`、`0x820760/764=0` 等写未产生拓扑变化。
- **结论**：与 #404（GA102 `2206` 主报告 / GA104 `2484` / GA102 `2216`）、#421、#169 一致；GA10x OPT cut 的 `0x821058=1`/`DSOV=1` 墙在另一张 GA102 3080 上以 6 写 + 59 写两档复现。SS/Quadro 不是 TPC 解锁，两轮失败不改变 34/42 TPC。报告者请求在 README/兼容矩阵/rc 说明明确写“GA102 消费卡 TPC/SM 回收：`ResenseBlocked`，当前无软件路径”。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `a1pha-JP` |
| Issue | [#470](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/470)（OPEN；labels：`documentation`、`report`、`ampere`、`desktop`） |
| GPU | NVIDIA GeForce RTX 3080 10GB，GA102-200-A1，`10de:2206`，SUBSYS `87AC1043`，BDF `0c:00.0`，VBIOS `94.02.42.00.d6`，10240 MiB；34/42 TPC = 68/84 SM；`GPC0.TPC0`、`GPC1.TPC0` 健康 `[OFF]`，`GPC5` 整组 `[DEF]` |
| CPU / 主板 / BIOS | AMD Ryzen 9 5900X / ASUS ROG CROSSHAIR VIII DARK HERO（X570）/ 5302 (2025-10-03)，64 GB DDR4-3600 |
| OS / 驱动 | Windows 11 26H2 `26300.10253` / NVIDIA `32.0.16.2147`（621.47，LEGACY，`EnableGpuFirmware` unset） |
| 安全 / 显示 | 纯 UEFI、Secure Boot OFF、HVCI ON（runtime clear）、VBS registry unverified、单卡 dGPU 直连、ReBAR 16384 MiB（`live_idx=14`） |
| Loader / 工具 | `v2.3.0-rc6`（`BOOTX64.EFI` SHA-256 `2fae1de2…`，无本地改动）；实验轮用 `v2.3.0-rc-ampere-diag` 六写 / 59 写；`ssdiag 0.9.13` |
| 启动方式 | U 盘 FAT32 一次性 F8 启动（手动 Enter）为主；标准对照另验证内部 ESP 自启（`\EFI\NVUNLOCK\BOOTX64.EFI`，固件项 `NV-UEFI-Unlocker`） |

## 实验轮关键读回

| 项 | 标准 rc6（SS+Quadro） | 第 1 轮六写 | 第 2 轮 59 写 |
| --- | --- | --- | --- |
| 载荷 | pinned `0x0fe485ba`（`2a0aa1f8…`） | `d2a536b0…`，fnv `0x03f94c46` | `ede94c35…`，fnv `0x16c1113d` |
| SS0/SS1 | `0x88888888` / `0x8` | `0x88888888` / `0x8` | `0x88888888` / `0x8` |
| Quadro | `0x03900888`，readout `0x233→0x300` | `0x03900888`，readout `0x233→0x300` | `0x03900888`，readout `0x233→0x300` |
| 门 | FEAT/RECONFIG 等打开 | `OPTB_D0/D8/E0` + FEAT 开（`D4/E8/EC/F0=0xfffffffc`，`DC/E4/F4=0xffffff8f`） | 13/13 gates 全 `0xffffffff` |
| `0x821058` / `DSOV` | — | `1` / `1` | `1` / `1` |
| `FUSE_CTRL` / `DEBUGCTRL` | — | `0xe0040000` / `0` | `0xe0040000` / `0` |
| PLMSCAN FUSE / RESENSE readable | — | 31 / 34（cand 0） | 31 / 37（cand 0） |
| STATUS/OPT before→after | 34/42 不变 | `[1,1,0,0,0,0x3f,0]` 不变；34→34 TPC / 68→68 SM | 同左 |
| 裁决 | `transaction complete` | `ResenseBlocked` → `ETpcEdit`，clean unwind | `ResenseBlocked` → `ETpcEdit`，clean unwind |

## 限制与未决

- **无锁定态同机 A/B**：性能为解锁态绝对值（8192³ 短测，未锁频，触发 370 W 功耗墙），不是解锁增益倍数；无长稳/S3/S4/游戏测试。
- **两轮 TPC 实验后未做 in-OS ssdiag/GPU-Z 复测**：TPC 未变依据为 EFI 日志 `STATUS/OPT before→after` 与 `active_tpcs=34->34`；两轮均正常链回 Windows，未报告黑屏/Code 12/Code 43（与 #404 W1nCwC 的 Code 12 观察不同）。
- 无 `tools/collect_compat.py` 输出；完整原始 `ssdiag` 含私人磁盘/内存信息未附，仅附关键摘录；loader 日志为脱敏版（仅分区 GUID/MBR/GPT 签名脱敏，原始 SHA-256 与字节数见正文）。
- 仅测单卡（`10de:2206`）、单平台、Win11 621.47 LEGACY；不测试 `GPC5` 6 个 `[DEF]`，仅请求两个健康 `[OFF]`。
- 实验轮未做 `gpc_unlock`、`tpc_lock`、`u` 其他诊断；`tpc_unlock` 仍为实验性，不作为可用开核功能。

## 归档文件与哈希

| 文件 | 说明 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`issue-470-body.md`](issue-470-body.md) | issue 正文快照（含完整命令、读回、性能表、限制与附件链接） | 22,977 | `a92747dedc774b6b9e521089e4a794523ee8f3ed8ff9afa48344b38a8bfbd543` |
| [`loader-standard-redacted.log`](loader-standard-redacted.log) | rc6 标准 SS+Quadro 解锁 boot 完整 loader.log（脱敏） | 72,611 | `d4196a6fd441ba78b7b796cdc89e256197bb2d0b1bbaeb8e03044116788f1083` |
| [`loader-six-write-redacted.log`](loader-six-write-redacted.log) | 第 1 轮六写 TPC 实验完整 loader.log（脱敏） | 75,941 | `62e78e4630c8c693797259b1761f0d0bc5cd332902b5cd070db5526239d13de6` |
| [`loader-doors59-redacted.log`](loader-doors59-redacted.log) | 第 2 轮 59 写 doors59 完整 loader.log（脱敏） | 76,268 | `52dd9240e56c7d7f1c75929e72d62703b50aac0e3027725fd5ac1dbf8ecb3f38` |
| [`ssdiag-tpc-excerpt.txt`](ssdiag-tpc-excerpt.txt) | `ssdiag 0.9.13` 系统内摘录（硬件基线、SS/Quadro、TPC 矩阵、VERDICT/CANARY） | 2,893 | `643eeb6980608f0aa26d03baba0e7e0537af716861963f225b4f1aef3d6f04af` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单（不含 README/SHA256SUMS） | — | — |

原始附件链接：
[loader-standard-redacted.log](https://github.com/user-attachments/files/37025347/loader-standard-redacted.log)、
[loader-six-write-redacted.log](https://github.com/user-attachments/files/37025346/loader-six-write-redacted.log)、
[loader-doors59-redacted.log](https://github.com/user-attachments/files/37025348/loader-doors59-redacted.log)、
[ssdiag-tpc-excerpt.txt](https://github.com/user-attachments/files/37025345/ssdiag-tpc-excerpt.txt)。

原始（脱敏前）loader.log SHA-256 与字节数见正文：标准 `77172b2e…`（73,472 B）、六写 `f557a934…`（76,845 B）、59 写 `b9d29afe…`（77,176 B）。

## 关联

- 同型负结果：#404（GA102 `2206` 主报告；GA104 `2484` 6/27/59 写；GA102 `2206` 59 写；W1nCwC 同 ID Code 12 观察）、#421（GA102 `2216`；`AdaddaRx` 同 ID 双健康 OPT cut）、#169（GA102 `2208` / GA104 `2484` 深度探针与 `0x0001f89d` DEBUGCTRL mask）
- 机制文档：`docs/cmp-fuse-shadow.md` §12.2（AD107 实测）与 §12.3（30 系现状）；`docs/tx-ini.md` GA102 实验臂
- 兼容性文档：`docs/compatibility{,.en}.md`、`docs/community-reports{,.en}.md`
