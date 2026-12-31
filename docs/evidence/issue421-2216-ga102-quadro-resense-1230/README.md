# Issue #421 — GA102 RTX 3080 10GB（`10de:2216`）：rc6 SS + Quadro 读回、Quadro A/B 与六写 TPC `ResenseBlocked`

来源：[issue #421](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/421)（2026-12-29T23:05:37Z 报，报告者 `13885542671laxy-commits`；正文自标「豆包AI生成」，首帖无附件；2026-12-30 补录完整 loader.log、ssdiag 0.9.13 及 `AdaddaRx` 同 ID 独立样本）
归档日期：2026-12-30（2026-12-31 补录）

## 结论先行

- **2026-12-30 补录（报告者 `13885542671laxy-commits`）**：在火绒 6.0.13.5 给 `pmxdrv` SHA-1 `9e5fcaea33c9a181c56f7d0e4d9c42f8edead252` 加例外后，管理员 `ssdiag 0.9.13 --select 2216` 通过 `pmxdrv` 成功；补交完整六写 `loader-tpc-attempt2-sixwrite.log`（72,817 B）和 `ssdiag-0.9.13-10de2216-20261230.txt`（58,284 B）。ssdiag 读回：`VERDICT [ampere]: UNLOCKED`、active=34/42 TPC = 68/84 SM、1 fuse/OFF candidate、0 RECONF、2 DEF、5 TPC in GPC-disabled rows、`SECURE_FUSE_RESENSE_DIS=1`；GPC0 整组禁用（`TPC0 [OFF]`、`TPC1 [DEF]`、`TPC2–5 [OFF]`），`GPC1.TPC0` 为唯一健康候选，`GPC5.TPC3 [DEF]`；ReBAR 16384 MiB `live_idx=14`；`CANARY: 0/0 with an OPEN gate`（报告为 arm-skipped，不是 reset）。无后续 `tpc_unlock` 尝试。
- **2026-12-30 补录（`AdaddaRx`，同 `10de:2216` 独立卡）**：同一 ID 另一张 RTX 3080 10GB（GA102 `die_id=0xb72`，SUBSYS `48973842`，Win11 单卡，Secure Boot ON 自签 shim+MOK），GPC0 整组禁用（`STAT_GPC=0x1`），**0 DEF/CP**，`GPC1.TPC0` 与 `GPC2.TPC0` 两个健康 OPT cut（理论 +2 TPC / +4 SM；release 假设的 `GPC0.TPC0` 在该卡为 InvalidSelection）。rc6 + `tpc_unlock=GPC1.TPC0,GPC2.TPC0`：SS 成功、Quadro 成功（readout 0x233→0x300）；六写（fnv `0x03f94c46`）与 59 写 doors59（fnv `0x16c1113d`）均 `ResenseBlocked`、`0x821058=1`、`DSOV=1`、`FUSE_CTRL=0xe0040000`、`DEBUGCTRL=0`、34→34 TPC；六写 RESENSE readable=34，59 写 13/13 gates 全开且 readable=37。`ssdiag 0.9.12 --ovr-race --gpc 1 --ovr-mask 0x1`：`PROBE-OK`/`NO-STATUS-EFFECT`，`RECONFIG_PLM` 进 Windows 后仍 OPEN。**64 字 RESENSE 窗口算术**：badf5040 恒 27；六写 34+27=61，59 写 37+27=64——差的 3 个 offset 推测是六写时读 all-ones `0xffffffff` 的已全开 mask 类寄存器（非隐藏 gate），59 写落地后读值改变。报告者另列冷态未开 PLM：`GFW_PLM 0x118128=0x8b8f`、`MMU_PLM 0x1fa7c8=0x45cb8f`、`WPR/WPRCFG_PLM=0x4cb8f`、`XVE_PLM 0x88ff4=0xffffff8f`、`XP3G PLM0=0xffffff8f/PLMC=0xffffffcf`、`FBPA_PLM=0xffffff0f`（与 resense 关联未验证）。附两份完整 loader.log。
- **MSI GeForce RTX 3080 10GB（`10de:2216`，GA102 `die_id=0xb72`，68/84 SM，VBIOS `94.02.71.40.b4`）**，MSI B450M MORTAR MAX + Ryzen 5 5600，Windows 11 26H2 `26300.9974`，NVIDIA `32.0.16.2147`（621.47，LEGACY），Secure Boot OFF、HVCI ON、ReBAR ON（BAR1 16384 MiB）。
- v2.3.0-rc6 release `BOOTX64.EFI`（SHA-256 `2fae1de296e2893abf3449875ff8a752cf6bb6e105afe693b906d12f354a67af`）完成事务；**SS + Quadro 写后读回成立**：
  - `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；
  - `SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01000380) READOUT_0 0x823814=0x00000233->0x00000300`；
  - `HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff … ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`。
- **六写 GA102 实验 TPC 载荷未改拓扑**：本地 `falcgen` 生成 64000 B payload（SHA-256 `d2a536b090bb07e1be2e2825dd12e45ddc8df88e8e557d7d3e0384d6c249fab8`，fnv1a32 `0x03f94c46`）打开了 `OPTB_D0/D8/E0`、`FUSECTRL`、`FUSEOPT`、`FEAT_OVR`，但 TPC-EDIT 在 `SECURE_FUSE_RESENSE_DISABLE (0x821058)=1` 处报 `ResenseBlocked`，未做 host Row-0/1 sense 或目标写；卸载后仍是 **34/42 TPC = 68/84 SM**。
- **该卡首份 TPC fuse 读出**（报告者称）：`STATUS/OPT=[0x3f,0x1,0,0,0,0x8,0]`，`DEFECTIVE=DISABLE_CP=[0x2,0,0,0,0,0x8,0]`，`STAT_GPC=0x1`。读法：GPC0 为整组禁用（`GPC0.TPC1` 同时 DEF/CP），GPC1.TPC0 为唯一健康 OPT cut（DEF=0、CP=0，`tpc_unlock` 请求的 `GPC1.TPC0` 即此），GPC5.TPC3 为 DEF+CP；GPC2.TPC0 已处于 active，请求它是 no-op。若 `0x821058` 可清，本卡理论上限 +1 TPC / +2 SM（68→70），但本次未回收。
- **Quadro A/B 拆分有效**：状态 A（旧 v2.1.6-diag.1，SS/tensor 已解锁但 Quadro 锁）→ 状态 B（rc6，SS+Quadro）：OpenGL `smooth_lines` 37.9→1384.9 fps（×36.5）、`twosided_lit` 132.3→4554.1（×34.4）、`cad` 23.3→905.3（×38.9）；两个对照 `polymode_wire`/`flat` 基本持平；AI GEMM FP16/BF16 持平（108.69→108.77 / 108.69→108.59 TFLOPS），TF32 在本机呈双峰（54.6–61.2），FP32 对照持平（22.65→22.67）。
- **状态 C（六写 TPC 失败 + unwind + emergency FLR 后）≈ 状态 B**：OpenGL 1367.9 / 4465.0 / 917.4 fps，AI 108.77 / 108.68 / 61.18 / 22.84 TFLOPS，CUDA 仍 68 SM / 34 TPC。说明 `ETpcEdit` 失败回滚、原厂签名恢复与 emergency FLR 后，**SS + Quadro 仍保留至 Windows**（该卡），且 TPC 没有变化。

## 机制与数据摘要

- **六写序列**（`falcgen synth --family ga102 --gate six --writes 0x00823804=0xffffffff,0x008200d8=0xffffffff,0x008200d0=0xffffffff,0x008200e0=0xffffffff,0x00821058=0x0,0x00820760=0x0`）：与 #404 同字节；因不在官方 goldens 内，rc6 打出 `PROVENANCE MISMATCH ... continuing for debug`，随后仍执行。`ADA_GATE` 读回 `OPTB_D0/D8/E0`、`FUSECTRL`、`FUSEOPT`、`FEAT_OVR` 全 `0xffffffff`（`open_bit=true`）；`D4/E8/EC/F0=0xfffffffc`，`DC/E4/F4=0xffffff8f`。
- **TPC-EDIT 失败点**（`loader::cmp_fuse_host`）：
  - `DIE GA102 (die_id=0xb72) 7 GPC x 6 TPC = 42 TPC / 84 SM full-die`；
  - `GA10X-RESENSE SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x00000001 … FUSE_CTRL=0xe0040000 DEBUGCTRL=0x00000000 DSOV=0x1 … EN_SW 0x1 -> 0x1 SHADOWS restored=0`；
  - `CHECK FAILED GA102 experimental: SECURE_FUSE_RESENSE_DISABLE (0x821058) did not read 0 after the payload probe (heavy-secure clear rejected); host Row-0/1 sense and target writes were not attempted (ResenseBlocked)`；
  - `PLMSCAN FUSE 0x820000..0x8200fc`: readable=31、plm_candidates=12、badf5040=33；`PLMSCAN RESENSE 0x821000..0x8210fc`: readable=34、plm_candidates=0、badf5040=27。
- **Unwind / handoff**：`stock signature restored (TPC-EDIT failure unwind)` → `TX: transaction failed: ETpcEdit - NOT retrying this session` → `post-FLR PMCSR=0x0008 state=D0` → native-GOP 重建 → `TX-FAIL: BME already clear at handoff (cmd=0x0003)` → HANDOFF → `CHAIN-BOUNDARY: LoadImage ok` / `StartImage enter`；Windows 正常启动，驱动 621.47，无 Code 43/12。
- **系统内验证边界**：火绒（Huorong）AV 将 `%TEMP%\ssdiag-pmxdrv-*.sys` 识别为 `BYOVD_memory_rw` 并阻止加载（`StartService` 失败 Win32 1450），因此**没有 ssdiag 内核寄存器读回**，仅 `ssdiag 0.9.13 --inventory` + CUDA 属性 + 功能 A/B。CUDA 仍报 `multiProcessorCount=68`、`cc 8.6`、显存 9501 MiB / 320-bit，与未变拓扑一致。
- **报告者记录的一次异常**：加载六写 payload 后的第一次 Windows 重启在密码界面输入密码时黑屏；强制断电冷启后正常，之后未复现。与失败事务/FLR 的因果关系未确认（报告者已回滚到干净 rc6：release payload、无 `tpc_unlock`）。

## 性能 A/B 原始值（报告者自定义脚本）

| 状态 | AI FP16 | AI BF16 | AI TF32 | AI FP32 对照 | SM/TPC | GL smooth_lines | GL twosided_lit | GL cad | GL polymode（对照） | GL flat（对照） |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A. 旧 v2.1.6-diag.1（SS/tensor 解锁，Quadro 锁） | 108.69 | 108.69 | 60.11 | 22.65 | 68 / 34 | 37.9 | 132.3 | 23.3 | 1379.7 | 4492.4 |
| B. rc6 干净（SS + Quadro） | 108.77 | 108.59 | 54.64* | 22.67 | 68 / 34 | 1384.9 | 4554.1 | 905.3 | 1369.0 | 4214.3 |
| C. rc6 + 六写 TPC（本日志，`ResenseBlocked` + emergency FLR） | 108.77 | 108.68 | 61.18* | 22.84 | 68 / 34 | 1367.9 | 4465.0 | 917.4 | 1402.7 | 4677.0 |

\* TF32 在本机跨轮双峰（54.6–61.2 TFLOPS）；FP16/BF16 稳定在约 108.6–108.8。每状态仅一轮代表性数据；基线 A 在 rc6 前曾测 5 次，轮间差 <1%。AI GEMM 为 cuBLAS 12、`N=4096` 方阵、3 warm-up + 30 次计时取中位；未锁频（末尾采样约 2055 MHz / 131 W / 53 °C）。OpenGL 为 PyOpenGL FBO 1920×1080、640k 三角形（smooth_lines 960k）。

## 边界与未决

- **首帖无附件，后续已补**：首帖只有正文节选；2026-12-30 报告者补交完整六写 loader.log（`loader-tpc-attempt2-sixwrite.log`，72,817 B）和 `ssdiag 0.9.13` 全量输出（58,284 B），本档一并归档。`AdaddaRx` 另附六写 + doors59 两份完整 loader.log；其自身 ssdiag dump 未附（仅文字摘要）。第一轮（release payload 预检失败）和异常重启的日志仍已被 U 盘只保留最新一轮的机制覆盖。
- **ssdiag 内核读回已补（本卡与 AdaddaRx）**：报告者按维护者建议在火绒 6.0.13.5 给 `pmxdrv` SHA-1 `9e5fcaea33c9a181c56f7d0e4d9c42f8edead252` 加例外后，`ssdiag 0.9.13 --select 2216` 成功（只读，临时服务已清理）。`AdaddaRx` 附文字摘要但未附 dump；其 OVR 探针用的是 `ssdiag 0.9.12`。
- **单轮代表性 + 短测**：无长稳/游戏/训练、无 S3/S4、无 59-write/pivot、无 `gpc_unlock`；`tx.ini` 回滚前未保留逐字副本（正文给出了 `i_know_what_i_am_doing = 5` 与 `tpc_unlock = GPC1.TPC0, GPC2.TPC0` 的描述与 ARMED 行）。
- **TPC 结论是负结果**：GA102 `0x821058=1` 拒绝 heavy-secure clear 与 #404（2206 同六写）、#169（2208）及 #404 内 CaldurG 的 GA104 六写/pivot/59 写结果一致；不构成 GA10x 可开核证据。
- **`GPC2.TPC0`**：请求中包含但本已 active；只有 `GPC1.TPC0` 是健康 OFF 切口；GPC0 整组缺位与 GPC5.TPC3 DEF+CP 未动。
- **AI 辅助文本**：正文由豆包 AI 协助整理；上述硬件/寄存器/基准数值按报告者贴出的文本与节选归档，未由维护者独立复测。

## 归档文件与哈希

| 文件 | 说明 | SHA-256 |
|---|---|---|
| [`issue-421-body.md`](issue-421-body.md) | 公开 issue 正文快照（无附件） | `59432957f1c1213ac9d25ee9da2def202e381a11f4e1021acf31216271a701d7` |
| [`loader-excerpt.log`](loader-excerpt.log) | 正文「原始证据」代码块逐字节选（六写冷启 boot） | `d245e1a02c5b7d26813668151432616c9df4bb21ca32c131f4c7ee1add4e4394` |
| [`comment-8221607715.md`](comment-8221607715.md) | `13885542671laxy-commits` 2026-12-30 补交评论快照（附件链接 + ssdiag 摘要） | 见 `SHA256SUMS.txt` |
| [`loader-tpc-attempt2-sixwrite.log`](loader-tpc-attempt2-sixwrite.log) | 报告者完整六写 loader.log（72,817 B） | 见 `SHA256SUMS.txt` |
| [`ssdiag-0.9.13-10de2216-20261230.txt`](ssdiag-0.9.13-10de2216-20261230.txt) | 报告者 `ssdiag 0.9.13 --select 2216` 全量输出（58,284 B） | 见 `SHA256SUMS.txt` |
| [`comment-8233490596.md`](comment-8233490596.md) | `AdaddaRx` 2026-12-30 评论快照（同 ID 独立卡；六写 + doors59 + OVR 探针） | 见 `SHA256SUMS.txt` |
| [`loader-rc6-six-write-dual-target.log`](loader-rc6-six-write-dual-target.log) | `AdaddaRx` rc6 六写双目标完整 loader.log | 见 `SHA256SUMS.txt` |
| [`loader-diag-doors59.log`](loader-diag-doors59.log) | `AdaddaRx` `v2.3.0-rc-ampere-diag` 59 写 doors59 完整 loader.log | 见 `SHA256SUMS.txt` |

`SHA256SUMS.txt` 覆盖以上全部归档文件。原始 issue：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/421>。

## 关联

- GA102 同形负结果：#404（2206，同载荷 `ResenseBlocked`）、#169（Ampere TPC 诊断主题）、#368（TPC 请求）、#373（SS+Quadro）。
- Quadro 机制与已有 A/B：`docs/credits.md`（hawtmale-oss #373/PR #372）；`docs/faq.md` Quadro 节。
- 共享文档：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（GA102 节）。
- 维护者回复：[#421 comment 8213466871](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/421#issuecomment-8213466871)（2026-12-30：确认 `ResenseBlocked` 边界与 GPC0 整组/OPT 读法、Quadro A/B，说明火绒 1450 与 pmxdrv SHA1 例外）。
- 后续附件原始链接：[loader-tpc-attempt2-sixwrite.log](https://github.com/user-attachments/files/37011498/loader-tpc-attempt2-sixwrite.log)、[ssdiag-0.9.13-10de2216-20261230.txt](https://github.com/user-attachments/files/37011499/ssdiag-0.9.13-10de2216-20261230.txt)、[loader-rc6-six-write-dual-target.log](https://github.com/user-attachments/files/37027716/loader-rc6-six-write-dual-target.log)、[loader-diag-doors59.log](https://github.com/user-attachments/files/37027715/loader-diag-doors59.log)。
