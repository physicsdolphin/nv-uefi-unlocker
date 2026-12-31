# Issue #404 — GA10x `tpc_unlock` 6/27/59 写升级均 `ResenseBlocked`：`SECURE_FUSE_RESENSE_DISABLE(0x821058)=1` 拒绝 heavy-secure 清除（GA102 `2206` / GA104 `2484` / `2216`；2026-12-29，含 2026-12-30 补录）

来源：[Issue #404](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/404)（报告者 `PabloBuilder`，2026-12-29T15:32:34Z 提交；归档日期 2026-12-30）
评论数据点：`CaldurG`（GA104 `2484` 三轮，zip 附件）、`Altirix`（GA102 `2206` 59 写 fallback，loader.log 附件）、`13885542671laxy-commits`（交叉引用 GA102 `2216` → #421）、`W1nCwC`（另一张 GA102 `2206` 六写+59 写均 `ResenseBlocked`，失败交棒后出现 Code 12 / `0xC0000018`，断电恢复）、`PabloBuilder`（补交干净冷启 `ssdiag 0.9.13` 全量输出）。

## 结论先行

- **主报告（GA102 `2206`）**：MSI RTX 3080 10GB（GA102 `10de:2206`，SUBSYS `389B1462`，BDF `07:00.0`，GA102 `die_id=0xb72`，VBIOS `94.02.42.80.dc`，34/42 TPC active = 68/84 SM）在 **ASUS TUF GAMING B550-PLUS（BIOS 3607，2024-03-18）+ Ryzen 7 5700X3D + Windows 11 24H2 `26100.4351` + NVIDIA `616.64` Legacy**（Secure Boot off、HVCI off、ReBAR 16384 MiB、单桌面 dGPU、USB 一次性 F8 进入）上：
  - 用 main 自建 `v2.3.0-rc6`（`loader.efi` SHA-256 `2458D3A28EA329972CA68B954DE938AA62793A51FED393A9F645F47CD32852FB`）+ `make-usbroot.ps1 -Family 30`（BADGE host-driver GSP `32.0.16.1664`）+ **GA102 六写自定义载荷**（falcgen 0.3.3：`0x823804=0xffffffff, 0x8200d8=0xffffffff, 0x8200d0=0xffffffff, 0x8200e0=0xffffffff, 0x821058=0x0, 0x820760=0x0`；SHA-256 `d2a536b090bb07e1be2e2825dd12e45ddc8df88e8e557d7d3e0384d6c249fab8`，`fnv1a32=0x03f94c46`，与钉金标 `0x0fe485ba` 不同=预期 provenance mismatch）+ `\tx.ini` `tpc_unlock = GPC0.TPC0`。
  - **FEAT SS + Quadro 成功**（`QUADRO 0x823808=0x03900888`、`READOUT_0 0x823814=0x233→0x300`、`HANDOFF-OUT: ss0=0x88888888 ss1=0x8 feat_plm=0xffffffff`）；4 个目标 PLM 门全开（`0x823804`、`0x8200d8`、`0x8200d0`、`0x8200e0`=`0xffffffff`）。
  - **`TPC-EDIT`（`GPC0.TPC0`，stock 健康 `[OFF]` cut：`DEFECTIVE=0`、`DISABLE_CP=0`）失败 `ResenseBlocked` / `ETpcEdit`**：`SECURE_FUSE_RESENSE_DISABLE (0x821058)` 仍 `0x00000001`（heavy-secure 清 0 被拒）、`DSOV=0x1`、`OPT_TPC_GPC0_DISABLE (0x820760)` 仍 `0x1`、active TPC 34→34（68→68 SM）；`PLMSCAN FUSE 0x820000..0x8200fc`: readable=31, plm_candidates=12, badf5040=33；`PLMSCAN RESENSE 0x821000..0x8210fc`: readable=34, plm_candidates=0, badf5040=27。emergency FLR、bridge BME 恢复、native-GOP 重建、Windows 链载均成功。
  - 系统内 `ssdiag 0.8.24` 同 boot：`VERDICT [ampere]: UNLOCKED`；`CAPABILITY (fuse-domain): SM enabled=68 die-full=84 delta=16 [34 TPC on, 8 off]`（不变：`GPC0.TPC0`、`GPC2.TPC0` 仍 `[OFF]`，GPC1 整组 `[DEF]`）；SS/Quadro 活过 unwind。
- **评论补充（GA104 `2484` 三轮升级）**：`CaldurG` 在 EVGA RTX 3070（GA104 `10de:2484`，GA104 `die_id=0xB74`，6 GPC × 4 TPC = 24 TPC/48 SM，23/24 TPC = 46 SM；`GPC0.TPC0` 单 clean OPT cut：`OPT=1/RECONF=0/OVR=0/CTRL=0/DEF=0/CP=0`）上用**本地扩展 GA104 的 loader**（`GA104-extended BOOTX64.EFI`，**非 stock main**）跑三轮：
  - Round 1：6 写 GA102 probe（`d2a536b0…`，fnv `0x03f94c46`）→ 4/4 门开，`0x821058=1` → `ResenseBlocked`，23→23 TPC；
  - Round 2：27 写 pivot（`falcgen --gate pivot`，SHA `320a819e…`）→ 12/12 OPTB PLM（`0x8200d0–0x8200fc`）全 `0xffffffff`，`0x821058=1` → `ResenseBlocked`，23→23；
  - Round 3：维护者 release `v67-ga102-pivot-doors59.bin`（`ede94c3573d9e951708a11208355052fe1ed94626c5717fb6d51e725af5378bc`，fnv `0x16c1113d`）→ 13/13（12 OPTB + FEAT）全 `0xffffffff`，~22.4 ms PLM 翻转；`0x821058=1`；**直接清 OPT shadow 也被丢弃**（`REGS OPT before=[0x1,0x0,…] after=[0x1,0x0,…]`，payload 的 `0x820760=0/0x820764=0/0x820838=0/0x82083c=0` 未落地）；`DSOV=0x1`、`EN_SW 0x1→0x1`、`STATUS=[0x31,0x30,0x30,0x30,0x30,0x30]` 不变；`PLMSCAN RESENSE readable=37, plm_candidates=0, badf5040=27`；23→23 TPC。每轮 clean unwind（原厂签名恢复、FLR VERIFIED、bridge BME 恢复、SS/Quadro 活）。
  - 评论结论：与 #169 的 GA102 3080 Ti doors59、GA104 3070 数据第三/独立互证；跨两 die 证实 blocker 不是任何已发现/未发现的 PLM，而是 OPT plane 之后的硬 fuse/OTP 状态或写忽略硬件；与 `docs/cmp-fuse-shadow.md` §12.2（AD107 heavy-secure 拒绝）一致。
- **评论补充（GA102 `2206` 59 写 fallback）**：`Altirix` 在同一 `10de:2206` 上试 6 写 + 59 写，均失败；loader 日志 `0x821058=1`、`DSOV=1`、`CHECK FAILED GA102 experimental: SECURE_FUSE_RESENSE_DISABLE (0x821058) did not read 0 ... (ResenseBlocked)`；请求 `unlock=[0x0,0x1,0x1,0,0,0,0]`（GPC1.TPC0、GPC2.TPC0），payload fnv `0x16c1113d`（与 doors59 同）。
- **评论补充（GA102 `2206` W1nCwC 六写 + 59 写 + Code 12 旁证，2026-12-30T07:25Z）**：i7-13700KF / ASUS PRIME Z690M-PLUS D4（BIOS 3401）+ Win11 26H2 `26300.10251` + NVIDIA 616.92 LEGACY；stock 34/42 TPC = 68/84 SM，切位 `GPC0.TPC0`、`GPC1.TPC0`（均健康 OPT）+ `GPC3` 整组 DEF（`OPT_GPC_DEFECTIVE=0x8`）。同一卡两次冷启：
  - 先跑 rc6 + doors59（`ede94c35…`，fnv `0x16c1113d`），再冷启跑 `v2.3.0-rc-ampere-diag` + 六写（`d2a536b0…`，fnv `0x03f94c46`），均 `ResenseBlocked`、`0x821058=1`、`DSOV=1`、`STATUS/OPT before=after=[0x1,0x1,0,0x3f,0,0,0]`、`active_tpcs=34->34`、`active_sms=68->68`。四/六门打开（`OPTB_D0/D8/E0=0xffffffff`、`FEAT_OVR_PLM=0xffffffff`），`OPTB_D8`（RECONFIG_PLM）跨 FLR 仍 `0xffffffff`。
  - **新观察：两次失败交棒后 Windows 均 Code 12**（`CM_PROB_NORMAL_CONFLICT`，ProblemStatus `0xC0000018` / `STATUS_CONFLICTING_ADDRESSES`；`nvidia-smi` NVML Not Found，桌面回落 Microsoft Basic Display Adapter）。devnode disable/enable 与 remove/rescan 不能清除（重新挂到 `nvldisp`/`oem72.inf` 仍 Code 12）；完整关机断电约 30 s 后恢复（驱动 616.92、Status OK、1920×1080、NVML 正常）。原因未定（`HANDOFF-OUT` 显示 `ss0=0x88888888 ss1=0x8`、`canary=cleared` 但驱动未起），作为归档观察记录。
  - 冷启后 `ssdiag 0.8.24` 仍 `VERDICT [ampere]: NOT_UNLOCKED`、`SM enabled=68 die-full=84 delta=16`（34 on / 8 off）。
- **评论补充（GA102 `2206` PabloBuilder 0.9.13 干净冷启读回，2026-12-30T10:43Z）**：在干净 stock 冷启（`NOT_UNLOCKED`）补交 `ssdiag 0.9.13` 全量输出（115,972 B）；矩阵仍 34/42 TPC，`GPC0.TPC0` 与 `GPC2.TPC0` 健康 `[OFF]`、`GPC1` 整组 `[DEF]`、0 RECONF。报告者询问 30 系 OPT cut 是否还有软件希望；维护者答复与 §12.3 一致：`0x821058=1`/`DSOV=1` 是硬件门，当前已无已知软件路径，不再建议重复烧写轮次。
- **交叉引用**：`13885542671laxy-commits` 称另一个 GA102 `2216`（RTX 3080 10GB）用同一 6 写载荷（`d2a536b0…`，fnv `0x03f94c46`）遭遇同一 `0x821058=1` 墙；#421 给出该 ID 首份真实 TPC fuse 读回，以及 Quadro-locked / SS+Quadro / 失败 `ETpcEdit` 后的 AI GEMM 与 OpenGL A/B（SS + Quadro 在 unwind 后存活）。

## 机制判读（不公开发布，供维护者/用户）

1. **失败点明确、非 PLM 门不足**：6 写、27 写、59 写（最多 13/13 OPTB+FEAT 门全开、44 个 gate 写）均未把 `SECURE_FUSE_RESENSE_DISABLE (0x821058)` 清 0；`PLMSCAN RESENSE` 窗口在 34–37 个可读字里 `plm_candidates=0`。因此不是“还差一个 PLM 门”，而是 heavy-secure 对 `0x821058` 的清写/对 OPT shadow 的直接写被硬件/OTP 状态拒绝。
2. **直写也被丢弃**：Round 3 的 payload 在 L3 下写 `0x820760/64/838/83c=0`，loader 读回 `REGS OPT` 不变、`EN_SW 0x1→0x1`、`DSOV=0x1`；`0x820760` 在 main 报告中也保持 `0x1`。这与 `docs/cmp-fuse-shadow.md` §12.2 的 “GA10x `0x821058=1` 阻断 Row-0/1 re-sense；AD107 heavy-secure 拒绝” 闭合。
3. **与 OVR 路线的关系**：`#390`/`#396`/`#401` 的 OVR 只取消 **plain RECONF**（Ada 的 `TPC_RECFG_MAP & ~GPC_OVR` 项）；本档的 GA10x cut 是 **OPT**（`STATUS=OPT | ...`，`OPT=1/RECONF=0`），不适用 OVR；`OPT` 需要 Row-0/1 re-sense，而 GA10x 硅片拒绝 `0x821058=0`。因此 **GA10x OPT cut 在当前已公开路径下不可回收**，不是回归或配置错误。
4. **GA104 本地扩展的边界**：主档的 `CaldurG` 日志明确打印 `DIE GA104 (die_id=0xb74) ... CHECK FAILED GA102/GA104 experimental`，其 staging notes 写明 `GA104-extended BOOTX64.EFI`；stock main 的 `GA10X_TPC_LAYOUTS` 只有 GA102（`cmp_fuse_core.rs:2372-2374`），所以该 GA104 实验不能当作 main 已支持 GA104 的证据，但独立验证了即使 GA104 映射后也会撞同一 `0x821058=1` 墙。
5. **对 #395/#400 的旁证**：main 对 GA104 `0xb74` 的 `tpc_unlock` 会在 die 识别阶段就拒绝（打印 `DIE unknown (die_id=0x000)`）；即使补上 GA104 layout，OPT cut 仍会被 `0x821058=1` 拒绝。因此这两条 GA104 报告的 SM 期望在当前路径下不可达。

## 边界与未决

- 主报告的单卡/单次 OVR 未做（只测 TPC-EDIT 负结果）；无 S3/S4、无性能 A/B；`ssdiag 0.8.24` 较旧，`VERDICT UNLOCKED` 为 SS/Quadro 覆盖存活，SM 仍 68/84。
- `CaldurG` 三轮为 **本地 GA104-extended loader**，不是官方 rc 发布；其 `release-SHA256SUMS.txt` 未列该扩展 loader 的哈希；各轮 payload manifest 标注 `UNPREDICTED/UNPROVEN`（自定义 operands）。
- `Altirix` 的 59 写失败日志只有最后 TPC-EDIT 段（及完整 loader.log），未附 payload 文件；从 fnv `0x16c1113d` 与 `CaldurG` 的 doors59 相同。
- `13885542671laxy-commits` 的 #421 数据为交叉引用，不在本档重复归档；#421 是独立 issue。
- 多张卡的 TPC 布局/部位不同（`2206` 的 GPC0.TPC0/GPC2.TPC0、`2484` 的 GPC0.TPC0、`2216` 未详），结论限于 **OPT cut**；不要外推到 RECONF（Ada）或 Turing 两段式 FLR（#415）。

## 文件与哈希

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`loader-pablo-2206.log`](loader-pablo-2206.log) | 主报告：MSI RTX 3080 10GB `10de:2206` 完整 loader.log（674 行） | 73380 | `0a9e5acfcef9b59256ff090857e2c74e512954cd1af6b32960f67cfc69ba0f19` |
| [`ssdiag-pablo-2206.txt`](ssdiag-pablo-2206.txt) | 主报告：同 boot `ssdiag 0.8.24`（526 行） | 36998 | `1b1777045419198556f88af103815427415d473b8badb4f7f5133014f518150b` |
| [`ga104-2484-tpc-1229.zip`](ga104-2484-tpc-1229.zip) | `CaldurG` 评论原始 zip（三轮 loader + manifests + notes） | 52254 | `378ff67f2a06bf692c6aea4fd70d3ea3563950aa7afea51b51e934126013e002` |
| [`ga104-2484-tpc-1229/.../loader.log`](ga104-2484-tpc-1229/) | zip 解出：round1/2/3 loader.log（3 份） | 72321 / 72203 / 72422 | 见 SHA256SUMS.txt |
| [`altirix-2206-59w-loader.log`](altirix-2206-59w-loader.log) | `Altirix` 评论：GA102 `2206` 59 写 fallback loader.log（687 行） | 74956 | `0b092b4f965ed2ff3ad002cf8fffe381bb9da7ad25354a73d017b0a2a49e4a68` |
| [`comment-8213565620.md`](comment-8213565620.md) | `W1nCwC` 2026-12-30 评论快照（GA102 `2206` 六写/59 写 `ResenseBlocked` + Code 12 观察） | 113790 | 见 `SHA256SUMS.txt` |
| [`comment-8218284093.md`](comment-8218284093.md) | `PabloBuilder` 2026-12-30 后续评论 + 维护者答复快照 | 3345 | 见 `SHA256SUMS.txt` |
| [`ssdiag-0.9.13-pablo-clean-stock.txt`](ssdiag-0.9.13-pablo-clean-stock.txt) | `PabloBuilder` 干净 stock 冷启 `ssdiag 0.9.13` 全量输出（`NOT_UNLOCKED`，34/42 TPC） | 115972 | 见 `SHA256SUMS.txt` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件及 zip 解出文件 SHA-256 清单 | — | — |

原始附件链接：
[ssdiag.txt](https://github.com/user-attachments/files/36973015/ssdiag.txt)、
[loader.log](https://github.com/user-attachments/files/36973014/loader.log)、
[ga104-2484-tpc-1229.zip](https://github.com/user-attachments/files/36975799/ga104-2484-tpc-1229.zip)、
[altirix loader.log](https://github.com/user-attachments/files/36988214/loader.log)、
[PabloBuilder ssdiag 0.9.13](https://github.com/user-attachments/files/37006478/ssdiag-0.9.13.txt)。

zip 内还含 `ga104-2484-tpc-round1-1229/round2-payload-manifest.txt`、`ga104-2484-tpc-round2-1229/`（仅 loader.log）、`ga104-2484-tpc-round3-1229/{release-SHA256SUMS.txt,round3-payload-manifest.txt,round3-staging-notes.txt}`，均原样保留；哈希见 `SHA256SUMS.txt`。

## 关联

- GA102 实验臂 docs：`docs/tx-ini.md` 225–256 行；`docs/cmp-fuse-shadow.md` §12.2
- #169（GA102 6 写/59 写先例）、#421（GA102 `2216` 交叉引用）
- GA10x `tpc_unlock` / `gpc_unlock` 边界：#395（GA104 `2489`）、#400（GA104M `249d`）、#415（Turing 两段式 FLR 仅限 Turing）
