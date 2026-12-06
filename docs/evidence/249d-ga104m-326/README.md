# RTX 3070 Laptop（GA104M `249d`）/ Hasee NH5xEPER：ESP 驻留免 U 盘 + BOOTAPP 坑（issue #326）

来源：[issue #326](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/326)，
2026-12-06，作者 AKnight67。官方 **v2.2.0**（`BOOTX64.EFI` SHA-256
`a47e920ba5ef8bd940846f27d5adb34fc515aaead41edcd615048308ce3cd343`）+ ssdiag
**0.8.21**（报告者记 `bccdb3ed…`）；制盘 `make-usbroot.ps1 -Family ga102`（badge
模式，GSP 取自本机驱动），9 个文件 / 19 MB。原始材料 gist：
<https://gist.github.com/AKnight67/4122102eeba8218e4d6f28d1fbb9b231>。

## 原始文件

| 文件 | 行数 | 字节 | SHA-256 |
|---|---:|---:|---|
| [`loader-esp-v220.log`](loader-esp-v220.log) | 622 | 65,954 | `2bd4b0f0a77cafaa4073a1ab24e17ff6c9e58d4a8a0d00b03a3e01c6be4242b9` |
| [`ssdiag-v0821-compact.txt`](ssdiag-v0821-compact.txt) | 66 | 3,286 | `7146d638edeb6118b935e45ccf4064d3d155e9cb8f9b463a23f09a528e3f6d28` |
| [`bench-log.txt`](bench-log.txt) | 72 | 8,604 | `9de995df2b14c45488d0f9e297a2b12645fd25a49d7195a2d44a4c95e66af04a` |

issue 正文写 loader.log 620 行，gist 实际 622 行（含空行差异）；三份均为 UTF-8。
gist 未附第二跑的 loader 日志；正文称 16:44 / 16:49 两次连续开机均全链绿。

## 配置

| 项 | 值 |
|---|---|
| GPU | RTX 3070 Laptop 8 GB，GA104M `10de:249d`，40 SM，SUBSYS `50F21558`，BDF `01:00.0`，`PMC_BOOT_0=0xb74000a1`；VBIOS 未注明 |
| 整机 / BIOS | Hasee NH5xEPER（SMBIOS `Notebook NHx0ERQ_EPS`），Insyde H2O `1.07.09`（2021-09-27），KBC/EC `1.07.07` |
| CPU / 显示 | AMD Ryzen 7 5800H（Cezanne）+ AMD 核显顶内屏（BOE08B3）；**混合输出、BIOS 无 MUX** |
| OS / 驱动 | Windows 11 26H2 `26300.9974`，NVIDIA `621.01`（`32.0.16.2101`） |
| 安全栈 | Secure Boot 关（`Confirm-SecureBootUEFI=False`）；CSM/ReBAR 未记录 |
| ESP | 100 MB，改动前可用 61.1 MB |

## 部署形态（ESP 驻留，免 U 盘）

- 资产平铺 ESP **卷根**：`booter_load_ga102.bin` / `gsp_boot_desc_ga102.bin` /
  `gsp_boot_ga102.bin` / `fwimage_ga102.bin` / `fwsignature_ga102.bin` /
  `scrubber_ad10x.bin` / `v67-ga102-four-plm.bin` / `nvuu-stick.json`；loader 单独放
  `\EFI\nv-uefi-unlocker\BOOTX64.EFI`（不拍平到根）。
- 固件项：`SetFirmwareEnvironmentVariableEx`（需 `SeSystemEnvironmentPrivilege`）读
  `Boot0001` 的 HD 节点，保留卷标识、把 FilePath 改为新 loader，写成新变量
  **`Boot2077`**（本机 Insyde 允许新建 `Boot####`，写入后回读逐字节一致）；`BootOrder`
  插为 `0x2077 0x2001 0x0001 0x2002 0x2003`，原 `Boot0001`（Windows Boot Manager）
  保留兜底。
- ESP 根放零字节 `i_know_what_i_am_doing.txt` → 5 s 自动跑；不插盘、不按键、不进 BIOS。
- 改动前备份：ESP 全清单 212 行、`BootOrder` 与 `Boot0001` 原始字节可原样写回。

## EFI 链（loader 日志，单跑）

- v2.2.0 banner；`armed: \i_know_what_i_am_doing.txt = 5s auto-run`；5 s 到点
  `CONFIRM: 5s armed countdown elapsed - PROCEED`。
- `SAMPLE WPR2_LO/HI = 0xffffffff [NO_DECODE]`、`NV_PROM magic 0xffffffff (window
  all-ones - CRC not an identity)`——采样时 BAR0 尚未开 MEM decode，属 claim 前预期
  （同 #321/#323 的形态）；事务内 claim 后重读正常。
- `TX-ASSET-DIAG` 从卷根读齐 8 个资产；`V67 present - unlock mode`。
- DETACH/claim → `SCRUB: SEC2 fired but handoff stuck at 1`（社区形态容忍）→
  FWSEC `WPR2 low=0x1ffe000 high=0x1ffee00 ... WPR2 verified` → Booter
  `PLM flip 0xffffff8f -> 0xffffffff after ~35025us`（正文写 ~35175 us，应为另一跑）
  → `SELECTOR RESULT: SS0=0x88888888 SS1=0x8` → `stock signature restored` → FLR →
  `POST-FLR WPR2=0x1ffffe00/0x0`、选择器存活、`PMCSR=0x0008 state=D0` →
  `CANARY-SET 0x0164c0de/0x0165cafe` → `POST-GOP ... READOUT_1=0 ... CANARY=intact`
  → `HANDOFF-OUT ... feat_plm=0xffffffff ... dstate=D0`。
- 交棒：`Boot2077` 是自身条目（跳过）；`Boot0001` 解析到本卷但同卷被跳过；其余
  `Boot2001/2002/2003` 无可解析设备路径 → **无可用固件项，回退卷扫描**，找到
  `\EFI\Microsoft\Boot\bootmgfw.efi` → `LoadImage` / `StartImage`。回退路径正常，
  不是失败。
- `CHAIN-MEMMAP`：71 条描述符（远低于 winload 1024 顶板）。

## 系统内 ssdiag（0.8.21，compact）

```text
PMC_BOOT_0             = 0xb74000a1
PSTRAPS_SET0           = 0x00400080
PSTRAPS_SET1           = 0x02013000
FB_SIZE_MIB            = 0x00002000
WPR2_LO                = 0x1ffffe00
WPR2_HI                = 0x00000000
GSP_CPUCTL             = 0x00000020
SEC2_CPUCTL            = 0x00000020
FUSE_VER_DECODE        = 0x00000003
  ampere/ada 0x823xxx  PLM       = 0xffffffff (OPEN)
  ampere/ada 0x823xxx  SS0       = 0x88888888 [0* 0* 0* 0* 0* 0* 0* 0*]
  ampere/ada 0x823xxx  SS1       = 0x00000008 [0*]
  ampere/ada 0x823xxx  READOUT_1 = 0x00000000 [full speed]
VERDICT [ampere]: UNLOCKED (override values live)
```

`turing 0x4096xx` 行读 `0xbadf5040`（非 Turing die 的跨族读，预期）。本 compact
捕获**没有 `CANARY_A/B` 与 `POWER/PMCSR` 行**；EFI 侧 canary intact 见 loader 日志
POST-GOP/HANDOFF-OUT，系统内保留判据以 `VERDICT UNLOCKED` 为准。

## 性能（bench-log，8192³，SM 锁 1400 MHz）

报告口径：每轮 60 次中位数 × 3 轮。bench-log 对应行：

| 状态 | FP16 | BF16 | FP32 | 时钟/显存/功耗 | 倍率 |
|---|---:|---:|---:|---|---:|
| stock（3 轮） | 28.21 / 28.22 / 28.21 | 28.38 / 28.38 / 28.37 | 11.27 | 1410 / 2100 MHz / ~129 W | — |
| 解锁（3 轮） | 55.98 / 55.98 / 55.98 | 56.06 / 56.05 / 56.06 | 11.27 | 1410 / 2100 MHz / ~129–131 W | **1.98× / 1.98× / 1.00×** |

- 报告写 `28.22 → 55.99 / 28.38 → 56.06 / 11.27 → 11.27`，与日志一致（在四舍五入内）。
- 日志另有 `unlock-nolock` 行 58.34 / 57.23 / 11.62（1470 MHz、139.5 W），是不锁频
  的参考，不在报告 A/B 内。
- **时间戳口径**：bench-log 行首日期为 **2026-10-30/31**，早于 v2.2.0（2026-11-30）
  与本次 ESP 部署约五周；报告未说明这组 A/B 用的是哪版 loader/驱动。stock↔解锁
  同机同锁频的对比仍成立，但它与本次 v2.2.0 ESP 双跑**不是同一时点**。
- 日志中可见多次 `desktop-check/resume` 行回到 28.21（回锁），与正文"S0ix 逐次循环
  间歇丢锁（#99）"一致；同 boot 内也会一保一丢。

## BOOTAPP 坑（工具侧部署事实）

Windows 侧先试：

```text
bcdedit /create {guid} /d "nv-uefi-unlocker ESP" /application BOOTAPP
bcdedit /set {guid} device partition=<ESP>
bcdedit /set {guid} path \EFI\nv-uefi-unlocker\BOOTX64.EFI
bcdedit /set {bootmgr} bootsequence {guid}
```

开机报 `\EFI\nv-uefi-unlocker\BOOTX64.EFI`：`0xc000007b`。PE 头为 `PE32+`、
`machine 0x8664`、**`subsystem = 10 (EFI_APPLICATION)`**；BOOTAPP 只接受
**`subsystem = 16 (WINDOWS_BOOT_APPLICATION)`**（memtest.efi 一类）。镜像 SHA-256
与官方一致，文件本身完好，是 bootmgr 拒绝该镜像类型。免 U 盘/ESP 驻留应走**固件
`Boot####`**（本机可新建；bailu974 的 Insyde 拒建新项，只能改写 `Boot0000` 并留
`Boot2001` 兜底）。D#249 的 `bcdedit /copy {bootmgr}` 不是 BOOTAPP，报告可用，但
与固件项是两条不同机制。

## 意义

- `249d` **首个 ESP 驻留、免 U 盘/免按键/免 BIOS 的完整闭环**（连续两次开机），
  给出了"固件 Boot#### + 卷根资产 + 5 s marker"的可复现部署路径。
- 第二台 hybrid 无 MUX 的 `249d` 系统（#171/#224 的 TX9 为另一报告者/另一台，
  靠 HDMI 欺诈器+复制模式；本机报告未提这两项）。若本机也未使用欺诈器，则
  hybrid 无 MUX 的保留形态需要重新审视；若仍使用，则只是换了入口路径。**报告
  未说明，档案按未知处理**。
- BOOTAPP 0xc000007b 是新的工具侧部署坑，值得写入 FAQ（已加）。
- S0ix 间歇回锁（#99）与 ESP 驻留无关，仍然存在。

## 边界

- 只有一份 loader 日志（第二跑未附）；正文的两跑时间（16:44/16:49）无日志对应。
- ssdiag 为 compact 捕获：无 canary/PMCSR 行；无锁定态 ssdiag（stock 仅为 bench 行）。
- VBIOS、CSM、ReBAR 未记录。
- bench 时间戳早于 v2.2.0 与 ESP 部署；bench 所用 loader 版本未说明。
- 混合输出保留是否使用 HDMI 欺诈器/复制模式未说明；S0ix 间歇回锁仍在。
- 单机、单卡；未测多小时长稳和驱动重载。
