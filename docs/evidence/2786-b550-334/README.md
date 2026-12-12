# RTX 4070 12GB（AD104 `2786`，MSI Gaming X Trio）/ Gigabyte B550M DS3H：v2.2.1 readonly → agitate-only → TX（issue #334）

来源：[issue #334](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/334)，
2026-12-11，作者 LESIRIS123。官方 **v2.2.1**（release 资产，无本地改动）：
`nv-uefi-unlocker-v2.2.1.zip` `581fb410…c19584e`、`BOOTX64.EFI.2.2.1`
`3aa2b2c3…deba976`、`BOOTX64.EFI.readonly.2.2.1` `f3d3c1d1…59573`（报告者
按 `SHA256SUMS.2.2.1` 核对，zip 内每个成员亦对上内部 `SHA256SUMS.txt`）。
制盘：`make-usbroot.ps1 -Family 40 -UtilsSource arch -NoInstallPrompt
-NoMarkerPrompt -AutoRun off -ChainTarget windows`（nvidia-utils 610.43.03，
Arch archive；布局 81.1 MB，ad102 族；抽取资产全部报 “SHA-256 verified”）。
六份原始文件由报告者以 issue 评论附件形式发布，本目录逐字节归档。

## 原始文件

| 文件 | 行数 | 字节 | SHA-256 |
|---|---:|---:|---|
| [`loader-palier1.log`](loader-palier1.log) | 260 | 23,863 | `0911e3df98efeda191e30b763bbb3fb07aa8a5cf37f2b99bb953f791945bdb7b` |
| [`loader-palier2-essai1.log`](loader-palier2-essai1.log) | 278 | 26,361 | `f830658f10f843c586f46c0b4c28dfd1a4652f4f1826b0dd94fd3e83df9c8d3b` |
| [`loader-palier2-essai2.log`](loader-palier2-essai2.log) | 493 | 53,197 | `625801cc6abeeef00c654e99bcf2c90c42ccaef23fc8c26dff57af8962d03de2` |
| [`loader-palier3.log`](loader-palier3.log) | 655 | 67,787 | `57ec2954310d6fef72b5233db37916ac647f65e7481b280096e299a30f1d9c3b` |
| [`mesure_windows_debloque_20261211_1809.txt`](mesure_windows_debloque_20261211_1809.txt) | 8 | 262 | `25a6e840bcb326a7611e2e98a408e2f3741fbae4dc8c71711ba3b461f8b04409` |
| [`mesure_windows_debloque_sdxl_20261211_1810.txt`](mesure_windows_debloque_sdxl_20261211_1810.txt) | 12 | 529 | `125711cd055632c53d308f053d555cd782085aba2e96e4255de5c543a6df29ad` |

四份 loader 日志为 UTF-8 无 BOM（首字符 `[`）；两份 measurement 为 UTF-8
**带 BOM**，按原样保留。`SHA256SUMS` 为本地重新计算值。

## 配置

| 项 | 值 |
|---|---|
| GPU | MSI GeForce RTX 4070 Gaming X Trio 12 GB，AD104 `10de:2786`，SUBSYS `1462:5136`，BDF `0000:06:00.0`，VBIOS `95.04.3E.80.54`，PCIe Gen4 x16，默认 215 W，无改卡/无 OC |
| 整机 | Gigabyte B550M DS3H，BIOS **FD**（2024-03-22），80 GB DDR4 |
| CPU / 显示 | AMD Ryzen 5 5600X（**无核显**）；RTX 4070 是唯一显示适配器，显示器接在卡上 |
| OS / 驱动 | Windows 11 Enterprise 24H2 `26100.10251`；NVIDIA `621.47`（`32.0.16.2147`） |
| 安全栈 | Secure Boot **off**；BitLocker **off**；**HVCI running**（`DeviceGuard SecurityServicesRunning` 含 2） |
| 固件设置 | UEFI、CSM 先开后按 `csm-compat.md` 关（日志 `CSM not detected (pure UEFI boot)`）；Storage boot / Other PCI ROM 均 UEFI only；BIOS Fast Boot disabled；ReBAR 未启用（BAR1 = 256 MiB） |
| 双系统 | Ubuntu 26.04.1 在另一块盘；固件 `BootOrder` 以 Ubuntu shim 为先，故 `chain_target = \EFI\Microsoft\Boot\bootmgfw.efi` |
| Fast Startup | **enabled**；run 1 经 Restart 进入；run 2a 前正常关机（Windows 之后从 Fast Startup 镜像恢复）并断电；run 2b/3 前 Shift + 关機并断电 30 s |
| 入口 | 一律 BIOS → Save & Exit → **Boot Override** → “UEFI: USB DISK 2.0 PMAP”；**未用 F12**（按 #146 / `handoff-lowmem.md` §0c 对技嘉 B550 的指引） |

## 运行矩阵

| Run | 本地时间 | EFI 二进制 | `tx.ini` | 结果 |
|---|---|---|---|---|
| 1 – read-only | 17:13 | `BOOTX64.EFI.readonly.2.2.1` | `chain_target` | 30 s 无键 → 只读继续；采样 + 链回 Windows |
| 2a – agitate-only | 17:23 | `BOOTX64.EFI.2.2.1` | `chain_target`, `agitate_only = true` | 30 s 无键 → `ABORT … zero GPU writes`；控制未执行 |
| 2b – agitate-only | 17:38 | `BOOTX64.EFI.2.2.1` | `chain_target`, `agitate_only = true`, `i_know_what_i_am_doing = 10` | 全手术、**零 BAR0 写**；Windows 正常 |
| 3 – TX unlock | 18:06 | `BOOTX64.EFI.2.2.1` | `chain_target`, `i_know_what_i_am_doing = 10` | 解锁、Windows 正常 |

每次运行前均断电；run 1 为 Restart（非断电），run 2b/3 为 Shift + 关機后
断电 30 s。无 VBIOS 刷写、无 ESP 写、无 NVRAM 启动项新增。

## EFI 结果（日志原文摘录）

### Run 1（read-only）

- `PREFLIGHT: CSM not detected (pure UEFI boot)`；
  `CONFIRM: timeout, proceeding (read-only default)`。
- 采样：`PMC_BOOT_0 = 0x194000a1`、`FEAT 0x823804 = 0xffffff8f`、
  `FEAT_READOUT_1 = 0x00410080`、`WPR2_LO = 0x1ffffe00 / HI = 0`；
  `FEAT 0x82381c = 0x00000000`、`0x823820 = 0x00000000`（见下“观测”第 5 条）。
- `FEAT sweep 0x823800-0x82382f+0x823b00: 13 ok / 0 badf / 0 all-ones / 0 read-errors`。
- `CHAIN-MEMMAP: … largest block 2670 MiB (364 descriptors)`；
  `CHAIN-BOOT: firmware's first Windows target = [1] Boot0000`。

### Run 2a（确认超时）

- `CONFIRM: 30s timeout - ABORT to Windows, NOTHING was unlocked this boot
  (zero GPU writes)`；`CHAIN-MEMMAP` 358 条 / 最大 2670 MiB。
- 这不是失败：是文档化的 30 s 确认门（未按键），列出来只为把四次运行分开。

### Run 2b（agitate-only 负控）

- `TX: agitate-only arm present … full-surgery zero-write control`；
  `TX-AGITATE: detach+claim ok (DisconnectController + EXCLUSIVE claim exercised
  + COMMAND IO|MEM|BME; screen dark by design)`。
- `DMA alloc booter (57672 B) / sig / meta / stock / boot`、
  `radix block allocated (20606 pages)`、`NATIVE-GOP: verified GOP child …
  (1920x1080)` → `NATIVE-GOP: complete (display path verified)`。
- `TX-AGITATE: FINAL: surgery complete, all DMA released, bridge BME restored -
  ZERO BAR0 writes performed (contract)`。
- `HANDOFF-OUT: ss0=0x51114125 ss1=0x2 readout1=0x00410080
  feat_plm=0xffffff8f wpr2_lo=0x1ffffe00 wpr2_hi=0x0
  canary=cleared(0x00000000/0x00000000) … dstate=D0`——相对该次 boot 的
  入口值未变，PLM 仍闭。
- `CHAIN-MEMMAP` 379 条 / 最大 2423 MiB；Windows `LastBootUpTime 17:38:31`。

### Run 3（TX unlock）

- `TX: fwsec ok (WPR2 verified)`、`TX: booter fired`、
  `POST-BOOT: WITNESS …`（pre-FLR）、`TX: execution verified`。
- `SELECTOR RESULT: SS0=0x88888888 SS1=0x8` →
  `TX: stock signature restored` →
  `POST-FLR: GFW halted the cores`、
  `POST-FLR: WPR2=0x1ffffe00/0x0`、
  `POST-FLR selectors: ss0=0x88888888 ss1=0x8`、
  `POST-FLR: verified (selectors survive AON)`。
- `CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok` →
  `NATIVE-GOP: complete (display path verified)`（1920×1080）→
  `POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8
  READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0
  CANARY=intact(0x0164c0de/0x0165cafe)` →
  `POST-GOP: unlock intact after the console rebuild`。
- `HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000
  feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0
  canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0`；
  `ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`。
- `CHAIN-MEMMAP` 377 条 / 最大 2423 MiB；
  `CHAIN-BOOT: firmware's first Windows target = [1] Boot0000`；
  `StartImage enter`。从 `PROCEED`（18,966 ms）到 `StartImage enter`
  （31,969 ms）约 **13.0 s**。Windows `LastBootUpTime 18:06:55`。

## 系统内验证

报告者**未运行 ssdiag**（不愿在这台日用机加载内核驱动）。系统内证据是
**同一脚本的锁定/解锁 A/B**，不是寄存器读回；报告者自己把口径标为
performance evidence，本目录按此归档，不把它升级为 `UNLOCKED` 读回。

### GEMM（`mesure_windows_debloque_20261211_1809.txt`）

条件：PyTorch 2.14.1+cu130（ComfyUI venv），`torch.matmul`，8192×8192，
10 次预热、100 次迭代、3 组取中位；FP32 用 `allow_tf32=False`；默认 215 W，
无 OC/UV。锁定基线为同日、同驱动、另一次 boot（此前跑过 Linux 测试并断电，
卡已回 stock）；解锁值在 run 3 之后的 boot 采集。

| Windows 11 / 621.47 | Locked | Unlocked | 变化 |
|---|---:|---:|---:|
| FP16 (TFLOPS) | 62.41 | 87.88 | **+41%** |
| BF16 (TFLOPS) | 62.97 | 90.65 | **+44%** |
| TF32 (TFLOPS) | 31.10 | 45.78 | **+47%** |
| FP32 (TFLOPS) | 20.39 | 20.53 | +1%（对照） |
| ComfyUI SDXL，中位 s/图 | 2.936 | 2.297 | **−22% 时间，+28% 图/时** |

原始 GEMM 文件另记 `621.47, 215.00 W`。FP32 是正确性对照：基本不动，
说明增益来自选择器而不是时钟/功耗墙漂移。

### ComfyUI SDXL（`mesure_windows_debloque_sdxl_20261211_1810.txt`）

checkpoint `creapromptLightning_creapromptUltimate6.safetensors`，1024×1024，
8 steps，euler / sgm_uniform，cfg 1.5，1 次预热 + 5 张，
`--disable-all-custom-nodes`；预热 6.85 s（含模型加载）。五张：
2.315 / 2.258 / 2.297 / 2.289 / 2.562 s，均值 2.344、中位 **2.297 s**。
锁定基线 2.936 s/图为前一日（2026-12-10）、同驱动、同脚本。

### Linux 同机交叉验证（非本工具）

Ubuntu 26.04.1，kernel 7.0.0-48，驱动 620.73.04，Zagitta `gpu-unlock`
（`gpu_unlock: unlocked`，`ss0=0x88888888 ss1=0x8`），同脚本、同日：

- FP16 63.05 → 88.08（+40%）；BF16 63.72 → 91.30（+43%）；
  TF32 31.63 → 46.30（+46%）；FP32 20.63 → 20.55（对照平）。
- 同一 ComfyUI 测试：2.898 → 2.188 s/图（图/时 +32%）。

Windows 与 Linux 的解锁态绝对值几乎相同（FP16 87.88 vs 88.08，
BF16 90.65 vs 91.30），说明效果在硅片/选择器层，不是 Windows 侧工具伪值。

## 观测与分析

1. **本仓记录中的首个 `2786` + 技嘉 B550 组合**。#146 的 `0xc000009a`
   是 GA102 2206 在 B550 AORUS MASTER 上经 F12/BBS popup 触发（1024+ 条
   描述符）；本机走 Boot Override，四次运行 358–379 条，远低于 winload 的
   1024 条静态池，未出现 `0xc000009a`。但描述符条数有 boot-to-boot 摇摆
   （#146 表里另一块板出现 448↔1005），所以这不是“358 条就安全”的保证：
   继续走 Boot Override，不要把 F12 当成等价路径。
2. **`2786` + 显示输出**：#305 是 headless（无显示器）；本机显示器接在
   4070 上，native-GOP 重建返回 `1920x1080` 的已验证控制台，POST-GOP
   读回完好，Windows 桌面正常。这是 `2786` 在“有显示且 Windows 正常接管”
   形态下的首个分阶段记录（#279 也有显示，但交棒 stall 仍开放）。
3. **agitate-only 在本板通过**：全手术零 BAR0 写、DMA 全释放、BME 复原，
   对 #279（MSI X399 + Win10 22H2 的交棒 stall 家族）是一个不同平台的
   负控数据点；#279 的开放状态不变。
4. **HVCI 在解锁会话中 running**，未阻事务/未触发回锁。HVCI 是 Windows
   侧机制，EFI 事务发生在它之前；这里只作为“系统内没有额外干扰”的记录。
5. **stock SS0/SS1 不是固定常量**：run 1（Restart，非断电）采样读
   `0x82381c/0x823820 = 0/0`，而 PLM 仍 `0xffffff8f`、`READOUT_1` 仍
   `0x00410080`；冷启的 run 2b 读 `0x51114125/0x2`，run 3 读
   `0x51134125/0x3`。因此判“锁”应看 **PLM + READOUT_1**，不能拿跨 boot 的
   SS0/SS1 数值当固定 stock 基线；agitate-only 的“未变”是相对该次 boot
   的入口值（本机 2b 为 `0x51114125/0x2`）。
6. **Fast Startup 是使用层的关键限制**（报告者未测，但机制明确）：解锁是
   易失覆盖，每次 boot 由 loader 重放。Fast Startup 的“关机”是 S4 休眠，
   下次开机恢复 hiberfile，不经过 U 盘/loader；同时 GPU 已断电，选择器
   覆盖消失。只有完整 boot（U 盘 / Boot Override，或 Restart）才会重放。
   如果希望每个 Windows 会话都带解锁，需关闭 Fast Startup，或每次都从
   U 盘/重启进入；run 2a 后 Windows 从 Fast Startup 镜像恢复，正好展示了
   这条路径。报告者已声明 S3/S4/Fast Startup resume 未测，本目录不把它
   当作已验证的持久形态。
7. **BootOrder 以 Ubuntu shim 为先**：正常开机不会进 Windows loader；
   `chain_target` 钉 `bootmgfw.efi` 是对的。Windows 解锁会话必须走
   Boot Override/U 盘，不能指望默认 boot 自动重放。
8. **跨 boot A/B 的边界**：锁定 GEMM 与解锁 GEMM 不是同一次 boot；
   ComfyUI 基线还早一天；每组只有一条序列，未测 run-to-run 方差。但
   FP32 对照平、Linux 同机交叉值几乎相同，量级与 AD104 社区解锁值一致
   （4070 锁 ~62 / 解锁 76–88），足以支撑“解锁生效”的结论，不支撑更细的
   百分比比较。
9. **Run 2a 不是失败**：30 s 无键的确认门按设计 ABORT，零 GPU 写；
   报告者列出它只是为了把四次运行分开。

## 边界

- 单机、单卡、单次；每个状态只有一条性能序列，无 run-to-run 方差。
- **无 ssdiag / 无系统内寄存器读回**；系统内结论是性能 A/B，不是
  `UNLOCKED` 读回。若日后愿意从 U 盘跑只读 `ssdiag`，可补寄存器证据；
  不要求在这台日用机上加载内核驱动。
- 未测 S3、S4、Fast Startup resume、暖重启不重放、长稳、驱动升级。
- 未测 F12 路径、CSM enabled 路径；只测了 Boot Override + CSM disabled。
- Fast Startup enabled：正常“关机→开机”不会重放，见观测第 6 条。
- 官方 v2.2.1 资产；报告者未改本地二进制。SHA-256 前缀按报告转录，
  完整值以 release `SHA256SUMS.2.2.1` 为准。
- 无 VBIOS 刷写、无 ESP 写、无 NVRAM 启动项；所有写事务都在 U 盘 EFI
  阶段完成，Windows 正常接管。

## 关联

- [#305](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/305)：同
  `2786`，ASUS B550M-K，headless；首个成功点。
- [#279](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/279)：同
  `2786`，MSI X399 + Win10，交棒 stall 开放案；本机 agitate-only 通过。
- [#146](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/146)：
  技嘉 B550 `0xc000009a`；本文的 Boot Override / 描述符条数背景。
- [#107](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/107) /
  [#35](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/35)：CSM
  兼容背景；本机按 `csm-compat.md` 先关 CSM。

## 2026-12-12 追补：内部 FAT32 + 自动重放 + 正常 Restart

同一台 MSI RTX 4070 / Gigabyte B550M DS3H 上，报告者把流程从 U 盘推进到**内部 FAT32 基础数据分区**，并验证了自动重放与正常 Windows Restart。原始证据包：
[`rtx4070-ssd-followup-2026-12-12.zip`](https://github.com/user-attachments/files/36265686/rtx4070-ssd-followup-2026-12-12.zip)
（SHA-256 `9d6cc6413571c8d96748a17eac899f73225e86e61ccef59291bfea4c2a419e10`）。包内 15 个文件：5 份 SSD 阶段 `loader.log`、2 份 GEMM 输出、`README.md`、`SHA256SUMS.txt`、`SOURCE_RUNTIME_SHA256SUMS.txt`、`source-nvuu-stick.json`、3 份 `tx*.ini`、`bench_gemm.py`。本目录不复制原始文件，按 hash 钉住外部附件。

### 内部布局

- Windows SSD（WD_BLACK SN770 1 TB，GPT）盘尾已有 **1,732 MiB 未分配**；新建 **512 MiB GPT Basic Data 分区，FAT32**，卷标 `NVUU_TEST`（本机 `R:`），保留 **1,220 MiB** 未分配余量；既有 Windows 分区的大小/偏移/类型/标识不变。
- Windows ESP 只有 100 MiB、余约 **58 MiB**，小于约 **81.1 MiB** 的 TX 运行时布局；没有扩 ESP、没有复用 ESP、没有动 Ubuntu ESP。
- 卷根布局：`EFI/BOOT/BOOTX64.EFI` + `booter_load_ad102.bin`、`fwimage_ad102.bin`、`fwsignature_ad102.bin`、`gsp_boot_ad102.bin`、`gsp_boot_desc_ad102.bin`、`scrubber_ad10x.bin`、`v67-ad102-four-plm.bin`、`nvuu-stick.json`、`tx.ini`。`*.bin` 与 `tx.ini` 必须在**包含 loader 的卷根**，不在 `usbroot/` 或 EFI 同目录。
- 固件 Setup 出现 `UEFI OS (WD_BLACK SN770 1TB)`；`bcdedit /enum firmware /v` 核对该项指向新卷和 `\EFI\BOOT\BOOTX64.EFI`。**没有**显式创建/重指启动项；但确实新增了一个固件可见项——这不等于原始 U 盘报告的“未新增 NVRAM 项”结果。
- 复制文件逐文件 SHA-256 回读；参考 U 盘未改、物理断开。恢复路径：Setup → Save & Exit → Boot Override → Windows Boot Manager。

### SSD 阶段矩阵

| 阶段 | 模式 | 描述符 / 最大块 | 结果 |
|---|---|---:|---|
| 1 read-only | 官方只读 EFI，Space 继续 | 352 / 2670 MiB | 采样 + Windows 正常 |
| 2 agitate-only | TX EFI + `agitate_only = true`，手工确认 | 439 / 2423 MiB | 全手术、零 BAR0 写、native-GOP 1920×1080、Windows 正常 |
| 3 手工 TX | 去掉 `agitate_only`，Space 确认 | 361 / 2423 MiB | WPR2/booter/selector/POST-FLR/canary/GOP/HANDOFF 全绿、Windows 正常 |
| 4 自动冷启 | 内部分区 + `i_know_what_i_am_doing = 10` | 324 / 2712 MiB | 10 s 倒计时自动 TX、StartImage、Windows 正常 |
| 5 正常 Restart | 同上，点 Windows Restart | 324 / 2712 MiB | 自动 TX、Windows + 621.47 驱动正常 |

阶段 1–3 走一次性 Boot Override，永久 BootOrder 未动；阶段 4–5 才把内部分区项置前。自动日志确认 `CONFIRM: 10s armed countdown elapsed - PROCEED`、`TX: fwsec ok (WPR2 verified)`、`TX: booter fired`、`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`、`POST-FLR: verified`、`POST-GOP: ... CANARY=intact`、`HANDOFF-OUT ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`、`StartImage enter`。自动冷启 `StartImage` 约 **13.2 s**（含 10 s 倒计时），不是桌面总启动时间。`agitate-only` 的 `HANDOFF-OUT` 与本次 boot 入口值一致（SS0 `0x51134124`、SS1 `0x3`、READOUT `0x00410080`、PLM `0xffffff8f`）。

### 自动冷启后的性能

同一脚本/环境（PyTorch 2.14.1+cu130，8192²，10 预热 + 100 迭代，3 组中位，FP32 `allow_tf32=False`，215 W stock）：

| 模式 | 锁定（12-11） | 手工 SSD TX（12-12） | 自动冷启（12-12） | 自动 vs 锁定 |
|---|---:|---:|---:|---:|
| FP16 TFLOPS | 62.41 | 86.95 | 86.94 | +39.3% |
| BF16 TFLOPS | 62.97 | 90.14 | 90.45 | +43.6% |
| TF32 TFLOPS | 31.10 | 45.75 | 45.58 | +46.6% |
| FP32 strict TFLOPS | 20.39 | 20.56 | 20.52 | +0.6%（对照） |

解锁值来自不同 boot，锁定基线是 12-11；没有新做 SDXL；没有在最终 Restart 后重跑 GEMM。**这是性能证据，不是系统内寄存器读回。**

### 复现顺序（摘自报告者清单）

1. 先跑通 U 盘 + Boot Override 的 read-only → agitate-only → TX。
2. 只读检查磁盘，确认盘尾已有未分配空间（payload 约 81 MiB；本机用 512 MiB）；不要缩 C:、搬 Recovery、复用容量不足的 ESP。
3. 新建 GPT Basic Data + FAT32，按卷根布局复制，逐文件 SHA-256。
4. 进固件 Setup 确认 `UEFI OS` 项；`bcdedit /enum firmware /v` 核对；不出现就停止，继续用 U 盘。
5. 从该入口用一次性 Boot Override 重跑 read-only → agitate-only → 手工 TX，保存每份日志。
6. 全过后才写 `i_know_what_i_am_doing = 10`，按实际 ID 改 `{fwbootmgr} displayorder`，Windows Boot Manager 保持第二位，读回核对；不删/不改既有项。
7. 恢复路径 = Boot Override → Windows Boot Manager；U 盘和备份保留。
8. 用同一基准脚本对比锁定/解锁：FP16/BF16/TF32 上升、严格 FP32 持平。

完整教程见 [`docs/staged-tx-workflow.md`](../../staged-tx-workflow.md) / [English](../../staged-tx-workflow.en.md)。

### 追补边界

- 单机、单卡、单 BIOS；内部 FAT32 是否被固件枚举因厂商/型号而异，不是通用保证。
- 常驻 BootOrder + 自动重放是报告者自选形态，偏离项目“无常驻引导项”纪律；按记录收录，非官方推荐。
- 未测 S3/S4、正常关机 + Fast Startup resume、长稳、改序后的 Ubuntu、带外恢复。
- 正常 Restart 成功只证明“Restart 会重放”，不证明“不重放也保留”，也不回答 Fast Startup/S3/S4 丢锁。
- 无 ssdiag/内核驱动寄存器读回；无 VBIOS 刷写、无 Windows ESP 写入、无 NVIDIA 驱动修改。
