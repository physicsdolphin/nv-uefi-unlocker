# Issue #417 — Gigabyte RTX 4070 Ti SUPER（AD102 `2689`）Windows 10 21H2 / 驱动 621.14：OVR 后 8704 shaders / 272 TMU（68 SM），仅 GPU-Z 截图 + ssdiag 片段

来源：[Issue #417](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/417)（报告者 `epokuser`，2026-12-29T19:29:46Z 提交；归档日期 2026-12-30）

## 结论先行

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
| CPU / 主板 / BIOS | Ryzen 9 9900X；主板、BIOS、内存未提供 |
| OS / 驱动 | Windows 10 21H2；NVIDIA 621.14（`32.0.16.2114` DCH / Win10 64，2026-10-27），WHQL |
| 显示 | 3 台显示器（同作者 #416 同机称均 DisplayPort） |
| 安全 / 工具 | Secure Boot off；官方 v2.3.0-rc6（`9fd95aa`）+ `ssdiag 0.9.13`；无本地修改声明 |
| 命令 | `.\ssdiag-x86_64-windows-0.9.13.exe --ovr-race --sync-wpr --select 2689` |

## 附件

| 文件 | 说明 | SHA-256 |
|---|---|---|
| [`gpuz-8704.png`](gpuz-8704.png) | TechPowerUp GPU-Z 2.72.0 截图（PNG 388×539，原始字节；无 EXIF） | `27764f2e33b9b5c35006bd1e033f20ee73198491c9dd23ab83ff2e3c87d21f2b` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — |

原始附件 URL：<https://github.com/user-attachments/assets/2d1ffcf7-d0ab-4efb-b4bb-f2f6b693c37e>（issue 正文内嵌；无原文件名）。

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

**重要判读**：这是 **race 后**的输出（`VERDICT UNLOCKED`），不是厂态基线；`0 RECONF` 可能是 OVR=1 已把原 plain RECONF cut 的 STATUS 清 0（此时 raw RECONF=1、OVR=1，矩阵显示 `[ON]`），但片段缺少 GPC scan / OVR 寄存器行，**无法确认**。两个 `[OFF]` 在 GPC6/7.TPC0（fuse/OFF），1 个 DEF 在 GPC4.TPC5；`GPC0–5` 整组禁用。`GR_UNIT_TPC` 行未贴出。`CANARY 0/0` 的工具有两种解释（loader 未武装或运行中被清），本片段不足以判定；不要当作复位证明。

## 判读与限制

1. **与 `66 SM` 标称的差值**：RTX 4070 Ti SUPER 官方为 8448 CUDA / 66 SM / 33 TPC；本输出 `34/72 TPC = 68 SM / 8704 CUDA`，GPU-Z 同步显示 8704，故至少有一个原 RECONF cut 被 OVR 取消（与 #410 的 33→34 TPC / 66→68 SM 同型）；但具体 GPC 未知。
2. **第二台 `2689` OVR 现场（系统/驱动不同）**：#237 评论 8155594357 为 MSI B650M + 9700X / Win11 26H2 `26300.10251` / 驱动 621.47 Legacy 的 GPC8.TPC0（`--gpc 8`）；本机为主板未提供 / Ryzen 9900X / Win10 21H2 / 驱动 621.14，使用 `--select 2689`（未显式 `--gpc`）。无证据表明是同一 GPC。
3. **证据缺口**：`loader.log`、完整 `ssdiag > ssdiag.txt`、`ssdiag --inventory`、`tx.ini`、race 输出、锁定态 ssdiag、性能/正确性/长稳/S3/S4 全缺；报告者对 EFI 结果与原始证据位置均回答“不知道”。附件只有 GPU-Z 截图。
4. **同作者 #416**：`--ovr-race` 后 Windows 声音面板出现重复 `LG ULTRAFINE (NVIDIA High Definition Audio)` 端点；两条报告来自同一台机器/同一流程，但 #416 未附完整 race 日志，无法判断音频重复与本卡拓扑回收是否相关。
5. **无 `RACE-OK` 原文**：虽然 ssdiag 片段显示 `UNLOCKED` 与 pnputil cleanup 行，但 `RESULT=RACE-OK`、`problem=0`、Phase 1/2/3 读回未贴出（同作者 #416 只提“gpu restarts with additional tmu unlocked”）。
6. **不能据本报告升级兼容性矩阵**：2689 本就 ✅（#237 已有完整 OVR 现场）；本报告只作为第二个现场/独立系统点，按“证据待补”收录。

## 关联

- 2689 OVR 完整记录：[issue237-2689-gpc8-ovr-race-1228](../issue237-2689-gpc8-ovr-race-1228/README.md)
- 同作者音频端点问题：#416
- 4070 Ti SUPER 2705 OVR：[issue410-2705-gigabyte-ovr-gpc1-1230](../issue410-2705-gigabyte-ovr-gpc1-1230/README.md)、[issue237-2705-ovr-race-1228](../issue237-2705-ovr-race-1228/README.md)
- AD102 OVR 其他点：#390/#394、#237 评论 8158901444（2684 GPC1）
