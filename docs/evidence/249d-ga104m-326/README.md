# RTX 3070 Laptop（GA104M `249d`）/ Hasee NH5xEPER：ESP 驻留免 U 盘 + BOOTAPP 坑（issue #326）

来源：[issue #326](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/326)，
2026-12-06，作者 AKnight67。官方 **v2.2.0**（`BOOTX64.EFI` SHA-256
`a47e920ba5ef8bd940846f27d5adb34fc515aaead41edcd615048308ce3cd343`）+ ssdiag
**0.8.21**（报告者记 `bccdb3ed…`）；制盘 `make-usbroot.ps1 -Family ga102`（badge
模式，GSP 取自本机驱动），9 个文件 / 19 MB。原始材料 gist：
<https://gist.github.com/AKnight67/4122102eeba8218e4d6f28d1fbb9b231>。
同日报告者补充确认三点并上传完整 ssdiag（`ssdiag-v0821-full-249d.txt`，
33,891 B / 489 行，从 USB `G:\` 运行）；两条 follow-up 正文
（[`follow-up-20261206.md`](follow-up-20261206.md)）与完整 ssdiag 已一并归档。

## 原始文件

| 文件 | 行数 | 字节 | SHA-256 |
|---|---:|---:|---|
| [`loader-esp-v220.log`](loader-esp-v220.log) | 622 | 65,954 | `2bd4b0f0a77cafaa4073a1ab24e17ff6c9e58d4a8a0d00b03a3e01c6be4242b9` |
| [`ssdiag-v0821-compact.txt`](ssdiag-v0821-compact.txt) | 66 | 3,286 | `7146d638edeb6118b935e45ccf4064d3d155e9cb8f9b463a23f09a528e3f6d28` |
| [`ssdiag-v0821-full-249d.txt`](ssdiag-v0821-full-249d.txt) | 489 | 33,891 | `be01f308fb5551d013b838c2ca7537b1e198ef0934f5b50ff2228f519a2f8fda` |
| [`follow-up-20261206.md`](follow-up-20261206.md) | 80 | 5,338 | `8038bee3c883ae422e45df09a036d992c13552fc759966296e4eed465470adcf` |
| [`bench-log.txt`](bench-log.txt) | 72 | 8,604 | `9de995df2b14c45488d0f9e297a2b12645fd25a49d7195a2d44a4c95e66af04a` |

issue 正文写 loader.log 620 行，gist 实际 622 行（含空行差异）；五份均为 UTF-8
（follow-up 存档为评论正文的逐字转录，行数含标题行）。
gist 未附第二跑的 loader 日志；正文称 16:44 / 16:49 两次连续开机均全链绿。
完整 ssdiag 只在可移动盘（`DriveType=2`）上运行产出；同一 0.8.21 在固定盘上
运行退化为 3,286 B compact 档——报告者已实测两种形态，两份都在这台机器、
同一 ESP 驻留状态下采集（full 运行于 19:58，与 16:44/16:49 双跑不是同一时刻）。

## 配置

| 项 | 值 |
|---|---|
| GPU | RTX 3070 Laptop 8 GB，GA104M `10de:249d`，40 SM，SUBSYS `50F21558`，BDF `01:00.0`，`PMC_BOOT_0=0xb74000a1`；VBIOS 未注明 |
| 整机 / BIOS | Hasee NH5xEPER（SMBIOS `Notebook NHx0ERQ_EPS`），Insyde H2O `1.07.09`（2021-09-27），KBC/EC `1.07.07` |
| CPU / 显示 | AMD Ryzen 7 5800H（Cezanne）+ AMD 核显顶内屏（BOE08B3）；**混合输出、BIOS 无 MUX** |
| OS / 驱动 | Windows 11 26H2 `26300.9974`，NVIDIA `621.01`（`32.0.16.2101`） |
| 安全栈 | Secure Boot 关（`Confirm-SecureBootUEFI=False`）；full ssdiag 平台门：blocklist OFF、HVCI (config) OFF、HVCI runtime clear、VBS unverified（注册表值缺席）、Secure Launch not provisioned、SDEV absent；CSM 未记录；ReBAR 原生全链 8 GiB（见下） |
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

## 后续确认（2026-12-06）

- **未使用 HDMI 欺诈器/复制模式（首次确认）**：报告者本地手册里 #224 的
  "欺诈器 + 复制显示"一直在"未试杠杆"清单（与 D#229 的 CUDA 保活并列），全程
  未启用。loader 侧证据：两次 ESP 开机的 `GOP-PROBE` 只有 2 个 GOP 句柄、均
  `1920x1080 Bgr`，且 `tx_detach` 对两者都判 `not on the target GPU (multi-GPU)
  - left untouched`——固件阶段 3070 没有任何显示输出，是 **headless**；Windows
  侧此刻也只有 `DISPLAY1 1920x1080` 一个活动屏（外接便携屏未接）。因此这是
  **首个"hybrid 无 MUX + dGPU headless + ESP 驻留"连续两次保留**的形态，与
  #171/#224 需要欺诈器让 dGPU 保持显示活动的路径不同。保留机理本身未定
  （RTD3 policy = absent；不能由两跑推出因果），只按观测归档。
- **bench 版本口径澄清**：gist `bench-log.txt` 的 2026-10-30/31 A/B 用的是
  **v2.1.6**（U 盘 `usbroot`，SHA-256 `aa0c1148…612d7`，与官方 SHA256SUMS
  一致；v2.2.0 当时尚未发布）。v2.2.0 ESP 时点数据是同一文件**末尾两行**
  （2026-12-06 16:45:53 / 16:58:26），两行都是解锁态、没有同刻 stock 对照。
  准确口径："同机同锁频跨版本 A/B（v2.1.6）+ v2.2.0 复跑同值"。
- **完整 ssdiag 已补**：同一 ESP 驻留状态、从 USB `G:\`（FAT32，30.2 GiB，
  `DriveType=2`）运行 0.8.21，19:58 本地时间，输出 33,891 B / 489 行；固定盘
  运行则退化为 3,286 B compact 档（0.8.21 上该行为仍成立）。完整档补齐
  `CANARY_A/B`、`PMCSR`、平台门与全部寄存器行。

## 系统内 ssdiag（0.8.21，compact 与 full）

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
POST-GOP/HANDOFF-OUT，系统内保留判据以 `VERDICT UNLOCKED` 为准。完整捕获见下。

### full 捕获（2026-12-06 补，`ssdiag-v0821-full-249d.txt`）

采集条件：USB `G:\`、FAT32 30.2 GiB、`DriveType=2`、工作目录 `G:\`，19:58 本地
时间，33,891 B / 489 行。

平台门（全绿）：

```text
PLATFORM: vulnerable-driver blocklist = OFF
PLATFORM: core isolation (HVCI)       = OFF
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = OFF
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI may still say 2; fail-closed below)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
```

校验链（完整版，不再缺行）：

```text
POWER: card PMCSR = D0 (0x0008)
POWER: root port 00:01.1 VEN_1022&DEV_1633 PMCSR = D0 (0x0000) -> rail intact (only D3cold of the port runs _OFF)
POWER: RTD3 policy = absent (driver default: runtime D3 allowed)
BAR0: d0000000
  PMC_BOOT_0             0x00000000= 0xb74000a1
  FB_SIZE_MIB            0x001183a4= 0x00002000
  GFW_PLM                0x00118128= 0x00008b8f
  GFW_SCRATCH            0x00118234= 0x000003ff
  BSI_SCRATCH15          0x001180fc= 0x621001bf
  WPR2_LO                0x001fa824= 0x1ffffe00
  MMU_PLM                0x001fa7c8= 0x0045cb8f
  GSP_CPUCTL             0x00110100= 0x00000020
  SEC2_CPUCTL            0x00840100= 0x00000020
CANARY_A/B (loader-written)  = 0x0164c0de/0x0165cafe -> intact
```

FEAT（ampere 全绿；`turing 0x4096xx` 读 `0xbadf5040` 为跨族预期）：

```text
  0x823xxx amp/ada/gb  PLM       0x00823804= 0xffffffff (OPEN)
  0x823xxx amp/ada/gb  SS0       0x0082381c= 0x88888888 [0* 0* 0* 0* 0* 0* 0* 0*]
  0x823xxx amp/ada/gb  SS1       0x00823820= 0x00000008 [0*]
  0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00000000 [full speed]
  turing 0x4096xx      SS0       0x00409664= 0xbadf5040 [. r4 . r5 ?7* ?5* 1/4* 1/8*]
  turing 0x4096xx      READOUT   0x00409668= 0xbadf5040 [PRIV_VIOLATION]
VERDICT [ampere]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
```

- `WPR2_LO=0x1ffffe00`、`WPR2_HI=0` 与 EFI 侧 `POST-FLR WPR2=0x1ffffe00/0x0` 对
  得上；`GSP/SEC2_CPUCTL=0x20` 与 compact 档一致，是驱动接管后的稳态，不是
  事务残留。
- **ReBAR 是原生全链**：`BAR1 supported [8G/4G/2G/1G/512M/256M/128M/64M]
  current 8192 MiB (size_idx 13)`、`BAR0 supported [16M] current 16 MiB`、
  `BAR3 supported [32M] current 32 MiB`。本机未启用 `tx-rebar`；8 GiB = 完整
  显存，说明固件→GPU→OS 全链已支持到全显存，无需再走 ReBAR 解锁臂（维护者
  回复确认）。这份 supported 列表也可作 D#324 基址对齐规则的对照数据。

## 性能（bench-log，8192³，SM 锁 1400 MHz）

报告口径：每轮 60 次中位数 × 3 轮。bench-log 对应行：

| 状态 | FP16 | BF16 | FP32 | 时钟/显存/功耗 | 倍率 |
|---|---:|---:|---:|---|---:|
| stock（3 轮） | 28.21 / 28.22 / 28.21 | 28.38 / 28.38 / 28.37 | 11.27 | 1410 / 2100 MHz / ~129 W | — |
| 解锁（3 轮） | 55.98 / 55.98 / 55.98 | 56.06 / 56.05 / 56.06 | 11.27 | 1410 / 2100 MHz / ~129–131 W | **1.98× / 1.98× / 1.00×** |

- 报告写 `28.22 → 55.99 / 28.38 → 56.06 / 11.27 → 11.27`，与日志一致（在四舍五入内）。
- 日志另有 `unlock-nolock` 行 58.34 / 57.23 / 11.62（1470 MHz、139.5 W），是不锁频
  的参考，不在报告 A/B 内。
- **时间戳口径（2026-12-06 澄清）**：bench-log 里 2026-10-30/31 那批 A/B 用的是
  **v2.1.6**（U 盘 `usbroot`，SHA-256 `aa0c1148…612d7`，与官方 SHA256SUMS 一致；
  v2.2.0 当时尚未发布）。v2.2.0 ESP 时点的数据在同一文件**末尾两行**：
  `2026-12-06 16:45:53` / `16:58:26`，均为解锁态 `FP16=55.99 BF16=56.05/56.06
  FP32=11.27`、`1410/2100 MHz`、`129.37/129.23 W`——与 v2.1.6 的解锁值在四舍五入
  内一致，但同刻没有 stock 对照。因此准确口径是"同机同锁频跨版本 A/B（v2.1.6）
  + v2.2.0 复跑同值"，不是同一时点的 A/B。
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
- **hybrid 无 MUX 的首个 headless 保留形态**：本机确认**未使用** HDMI 欺诈器/
  复制显示；两次 ESP 开机的 `GOP-PROBE` 只有 2 个 GOP 句柄、均 `1920x1080 Bgr`，
  `tx_detach` 判 `not on the target GPU (multi-GPU) - left untouched`——固件阶段
  3070 完全 headless，Windows 侧也只有核显驱动的 `DISPLAY1`。这与 #171/#224 的
  TX9（靠欺诈器 + 复制模式让 dGPU 保持显示活动）是不同路径；也是**首个带 loader
  侧 headless 证据**的 hybrid 无 MUX 保留形态（#321 的显示拓扑仅 UEFI 日志自述
  hybrid，未核验 headless）。本机在
  `RTD3 policy = absent` 下仍连续两次保留，机理未定（无 MUX + dGPU headless 是
  显著差异，但不能由两跑推因果），只按观测归档。
- BOOTAPP 0xc000007b 是新的工具侧部署坑，值得写入 FAQ（已加）。
- S0ix 间歇回锁（#99）与 ESP 驻留无关，仍然存在。

## 边界

- 只有一份 loader 日志（第二跑未附）；正文的两跑时间（16:44/16:49）无日志对应。
- ssdiag 已有 compact + full 两份：full 从 USB 运行产出（固定盘运行退化为
  compact），补齐 canary/PMCSR/平台门；仍无锁定态 ssdiag（stock 仅为 bench 行）。
- VBIOS、CSM 未记录；ReBAR 已由 full ssdiag 记录（BAR1 原生 8 GiB）。
- bench A/B 为 v2.1.6 时点；v2.2.0 只有末两行解锁态复跑，无同刻 stock 对照。
- 已确认未使用 HDMI 欺诈器/复制模式（GOP 句柄 + `tx_detach` 证据）；S0ix 间歇
  回锁仍在（#99）。
- 单机、单卡；未测多小时长稳和驱动重载。
