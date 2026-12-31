# Issue #417 — Gigabyte RTX 4070 Ti SUPER（AD102 `2689`）Windows 10 21H2 / 驱动 621.14：OVR 后 8704 shaders / 272 TMU（68 SM），GPC8.TPC0 确认（2026-12-30 补录完整 ssdiag）

来源：[Issue #417](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/417)（报告者 `epokuser`，2026-12-29T19:29:46Z 提交；归档日期 2026-12-30，2026-12-31 补录评论 8219247323）

## 结论先行

- **2026-12-30 补录（评论 8219247323）**：报告者补交完整双卡 `ssdiag 0.9.13` 输出、两次 `--inventory` 与 `tx.ini`（仅 `chain_target = \EFI\Microsoft\Boot\bootmgfw.efi`）。完整输出关闭了初报的 GPC 身份缺口：**`RECONF[8]=1`、`OVR[8]=1`、`STATUS[8]=0`**，证明本次 `--ovr-race --sync-wpr --select 2689` 回收的是 **GPC8.TPC0**（34/72 TPC = 68/144 SM），与 #237 的 2689 GPC8 现场一致；GPC0–5 整组禁用（`OPT_GPC_DISABLE=0x3f`、`STAT_GPC=0x3f`），GPC6/7.TPC0 仍 `[OFF]`（`OPT=1`、非 RECONF），GPC4.TPC5 `[DEF]/[CP]`（`DEFECTIVE=DISABLE_CP=0x20`）。
- **同机双卡与平台补全**：主板为 ASUS ROG STRIX B650E-F GAMING WIFI（BIOS 3842，2026-03-11），64 GB 物理内存，Win10 21H2 build `19044.7846`，Ryzen 9 9900X。系统内有**两张 NVIDIA 卡**：GPU1 RTX A1000 `10de:25b0`（GA107，die `0xb77`，9/10 TPC = 18/20 SM，`GPC0.TPC0` 为 OPT cut，FEAT/SS 已解锁、canary intact），GPU2 RTX 4070 Ti SUPER `10de:2689`（34/72 TPC = 68/144 SM，GPC8.TPC0 回收）。本次 race 用 `--select 2689` 仅针对 GPU2。
- **仍缺的原始件**：报告者找不到 `loader.log`；对 `--ovr-race` 的 console output 理解有误，误跑无参数 `.\ssdiag-x86_64-windows-0.9.13.exe --ovr-race` 只得到 usage 错误，未贴出真正的 `RESULT=RACE-OK` / Phase 1–3 / PnP `problem=0`；`CANARY: 0/0` 仍无法区分“loader 未武装（arm-skipped）”与“运行中被清”，不能当复位证据。
- 报告者在 **Gigabyte RTX 4070 Ti SUPER Windforce Max OC 16 GB（AD102 `10de:2689`，SUBSYS `1458:4162`，VBIOS `95.02.6C.00.32`，GPU-Z AD102 A1 / 609 mm² / 16 GB）** + Ryzen 9 9900X / Windows 10 21H2 / 驱动 621.14（`32.0.16.2114` DCH）上，用官方 **v2.3.0-rc6**（`9fd95aa`）+ `ssdiag 0.9.13`，经 U 盘 `make-usbroot.ps1` 启动后在 Windows 管理员终端执行：
  `ssdiag-x86_64-windows-0.9.13.exe --ovr-race --sync-wpr --select 2689`
- 报告者贴出的 `ssdiag` 输出（顶部被截）显示：**34/72 TPC active = 68/144 SM**（AD102 满 die 12 GPC × 6 TPC × 2 SM；`OPT_GPC_DISABLE=0x0000003f`，GPC0–5 整行关）、`cuts: 2 fuse/OFF (yellow), 0 RECONF (orange), 1 protected defect DEF, 35 TPC in GPC-disabled rows`、`VERDICT [ada]: UNLOCKED`、canary `0/0` 警告、ReBAR 16384 MiB live_idx=14 PASS。
- GPU-Z 2.72.0 截图显示 **Shaders 8704 Unified（stock 8448，+256）/ ROPs/TMUs 96/272**，即 68 SM（stock 66 SM）；与 #237 评论 8155594357（2689 GPC8 OVR 66→68 SM，Win11 26H2/621.47 Legacy）为不同的机器/系统/驱动，但结果同为 66→68 SM。
- **证据很差（报告者自述）**：EFI 结果 `idk`，原始日志 `idk where to get`；无 `loader.log`、无完整 `ssdiag` 头部（无 GPC scan/RECONF/OVR 原始位）、无锁定态基线、无性能/正确性/长稳。附一张 GPU-Z 截图。不能据现有材料判定回收的是哪个 GPC/TPC，也不能确认 `RACE-OK`/`problem=0` 的完整上下文（ssdiag 片段本身为 race 后的 `UNLOCKED` 状态）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `epokuser` |
| Issue | [#417](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/417)（2026-12-29，open；标签 `documentation/report/ada/desktop`） |
| GPU | Gigabyte RTX 4070 Ti SUPER Windforce Max OC 16 GB，AD102 `10de:2689`，SUBSYS `1458:4162`，VBIOS `95.02.6C.00.32`，GPU-Z AD102 A1 / 609 mm² / 76300M / 16 GB / 256-bit |
| CPU / 主板 / BIOS / RAM | Ryzen 9 9900X / ASUS ROG STRIX B650E-F GAMING WIFI（BIOS 3842，2026-03-11）/ 64 GB（4 槽） |
| OS / 驱动 | Windows 10 21H2 build `19044.7846`；NVIDIA 621.14（`32.0.16.2114` DCH / Win10 64，2026-10-27），WHQL |
| 显示 | 3 台显示器（同作者 #416 同机称均 DisplayPort）；双卡：RTX A1000 `10de:25b0`（BDF `05:00.0`）+ RTX 4070 Ti SUPER `10de:2689`（BDF `01:00.0`） |
| 安全 / 工具 | Secure Boot OFF；vulnerable-driver blocklist/HVCI registry unknown（HVCI runtime clear）、VBS unverified；官方 v2.3.0-rc6（`9fd95aa`）+ `ssdiag 0.9.13`；无本地修改声明 |
| 命令 | `.\ssdiag-x86_64-windows-0.9.13.exe --ovr-race --sync-wpr --select 2689` |

## 附件

| 文件 | 说明 | SHA-256 |
|---|---|---|
| [`gpuz-8704.png`](gpuz-8704.png) | TechPowerUp GPU-Z 2.72.0 截图（PNG 388×539，原始字节；无 EXIF） | `27764f2e33b9b5c35006bd1e033f20ee73198491c9dd23ab83ff2e3c87d21f2b` |
| [`comment-8219247323.md`](comment-8219247323.md) | 报告者 2026-12-30 补录评论快照：找不到 loader.log、tx.ini、完整双卡 `ssdiag` + 两次 `--inventory`（123 KB） | 见 `SHA256SUMS.txt` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — |

原始附件 URL：<https://github.com/user-attachments/assets/2d1ffcf7-d0ab-4efb-b4bb-f2f6b693c37e>（issue 正文内嵌；无原文件名）。补录评论：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/417#issuecomment-8219247323>。

GPU-Z 截图读数：

- Name `NVIDIA GeForce RTX 4070 Ti SUPER`；GPU AD102 / A1 / 5 nm / 609 mm² / Release Jun 10, 2024 / 76300M；BIOS `95.02.6C.00.32`（UEFI 勾选）
- Subvendor Gigabyte；Device ID `10DE 2689 - 1458 4162`；ROPs/TMUs `96 / 272`；**Shaders `8704 Unified`**
- Pixel/Texture Fillrate `266.4 GPixel/s / 754.8 GTexel/s`；Memory `16384 MB GDDR6X (Micron)`，256-bit，768.5 GB/s
- Driver `32.0.16.2114 (NVIDIA 621.14) DCH / Win10 64`，10-27-2026，WHQL
- Clocks: GPU 2460 MHz、Memory 1501 MHz、Boost 2775 MHz；Default GPU 2340 MHz、Memory 1313 MHz、Boost 2655 MHz
- Resizable BAR `Enabled`；SLI Disabled；OpenCL/CUDA/DirectCompute/DirectML/Vulkan/Ray Tracing/PhysX/OpenGL 4.6 勾选

## 贴出的 ssdiag 输出（顶部被截，按原文保留）

```text
00000, 0x00000000, 0x00000001, 0x00000000, 0x00000000, 0x00000000]
      OPT_GPC_DISABLE=0x0000003f (bit per GPC)  OPT_GPC_DEFECTIVE=0x00000000 (bit per GPC)
...
  GPC0  [OFF] [OFF] [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  GPC1  [OFF] [OFF] [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  GPC2  [OFF] [OFF] [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  GPC3  [OFF] [OFF] [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  GPC4  [OFF] [OFF] [OFF] [OFF] [OFF] [DEF]   0 TPC / 0 SM (GPC disabled)
  GPC5  [OFF] [OFF] [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  GPC6  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC7  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC8  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC9  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC10 [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC11 [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  total: 34/72 TPC active = 68/144 SM (AD102: 12 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 2 fuse/OFF (yellow), 0 RECONF (orange), 1 protected defect DEF, 35 TPC in GPC-disabled rows
...
  candidate note: 2 TPC(s) are STATUS-off with no DEF/CP marker (2 fuse/OFF yellow, 0 RECONF orange) - surface candidates for an OPT/OVR experiment (read-only scan; DEFECT=0 is not a defect-free certificate, write path out of scope)
  [PASS] TPC scan: active=34/72 TPC = 68/144 SM (AD102; 12 GPC x 6 TPC x 2 SM)
  experimentability: 2 OFF candidate(s) [2 fuse/OFF yellow, 0 RECONF orange], 1 DEF protected, 35 TPC in GPC-disabled rows, 0 DEF/CP-unmapped
  [PASS] ReBAR: BAR1 base=0xf400000000 aperture=16384 MiB live_idx=14 (0xbc0=0x00000e01 cap_idx=14/14)
VERDICT [ada]: UNLOCKED (override values live)
CANARY: 0/0 with an OPEN gate - most likely the loader never armed it ( x-no-canary.txt / arm-skipped run), NOT a reset; check the loader log's CANARY lines
driver service removed (remove-when-done)
```

**重要判读（2026-12-30 补录后更新）**：初报贴出的截断片段缺少 GPC scan/OVR 原始位；补录的完整 `ssdiag` 输出已给出 `STATUS=[0x3f×6, 0x1, 0x1, 0,0,0,0]`、`OPT` 同形、`RECONF=[0×8, 0x1, 0,0,0,0]`、`OVR=[0×8, 0x1, 0,0,0,0]`，故 **GPC8.TPC0 被 OVR 回收**（`STATUS=0`，`RECONF=1`、`OVR=1`，矩阵 `[ON]`），其余 2 个 `[OFF]` 在 GPC6/7.TPC0（`OPT=1`、`RECONF=0`，非 OVR 目标），GPC4.TPC5 为 DEF/CP 保护，GPC0–5 整组禁用。`GR_UNIT_TPC sum=34 (readable 6/6 GPCs)` 与 `STATUS_OPT_TPC_GPC active=34/72 (MATCH)` 一致。`CANARY 0/0` 仍只能解释为“loader 未武装或运行中被清”，不是复位证明；`RESULT=RACE-OK`/PnP `problem=0` 仍未贴出。

## 判读与限制

1. **与 `66 SM` 标称的差值**：RTX 4070 Ti SUPER 官方为 8448 CUDA / 66 SM / 33 TPC；本输出 `34/72 TPC = 68 SM / 8704 CUDA`，GPU-Z 同步显示 8704；补录的 raw `RECONF[8]=OVR[8]=1` 确认回收的是 **GPC8.TPC0**，与 #410 的 33→34 TPC / 66→68 SM 同型、与 #237 的 2689 GPC8 现场一致。
2. **第二台 `2689` OVR 现场（系统/驱动/主板不同）**：#237 评论 8155594357 为 MSI B650M + 9700X / Win11 26H2 `26300.10251` / 驱动 621.47 Legacy 的 GPC8.TPC0（显式 `--gpc 8`）；本机为 ASUS ROG STRIX B650E-F GAMING WIFI + Ryzen 9900X / Win10 21H2 `19044.7846` / 驱动 621.14，使用 `--select 2689`（未显式 `--gpc`，自动选中唯一 plain RECONF 的 GPC8.TPC0）。两机实现同一 GPC8.TPC0 回收。
3. **证据缺口（补录后）**：完整双卡 `ssdiag 0.9.13` 输出、两次 `--inventory`、`tx.ini` 已补；仍缺 `loader.log`（报告者找不到）、真正的 `--ovr-race` console output（`RESULT=RACE-OK`/Phase 1–3/PnP `problem=0`，报告者误跑无参数命令只得到 usage 错误）、锁定态基线 ssdiag、性能/正确性/长稳/S3/S4。附件现为 GPU-Z 截图 + 评论快照。
4. **同作者 #416**：`--ovr-race` 后 Windows 声音面板出现重复 `LG ULTRAFINE (NVIDIA High Definition Audio)` 端点；两条报告来自同一台机器/同一流程，但 #416 未附完整 race 日志，无法判断音频重复与本卡拓扑回收是否相关。
5. **无 `RACE-OK` 原文**：完整 ssdiag 显示 `UNLOCKED`、raw `RECONF[8]=OVR[8]=1` 与 pnputil cleanup 行，但 `RESULT=RACE-OK`、`problem=0`、Phase 1/2/3 读回仍未贴出（同作者 #416 只提“gpu restarts with additional tmu unlocked”）。
6. **不能据本报告升级兼容性矩阵**：2689 本就 ✅（#237 已有完整 OVR 现场）；本报告现作为第二个现场/独立系统点，且补录 raw OVR/RECONF 确认 GPC8.TPC0，但仍缺 `RACE-OK`/loader.log 原文，不单独改变支持等级。

## 关联

- 2689 OVR 完整记录：[issue237-2689-gpc8-ovr-race-1228](../issue237-2689-gpc8-ovr-race-1228/README.md)
- 同作者音频端点问题：#416
- 4070 Ti SUPER 2705 OVR：[issue410-2705-gigabyte-ovr-gpc1-1230](../issue410-2705-gigabyte-ovr-gpc1-1230/README.md)、[issue237-2705-ovr-race-1228](../issue237-2705-ovr-race-1228/README.md)
- AD102 OVR 其他点：#390/#394、#237 评论 8158901444（2684 GPC1）
