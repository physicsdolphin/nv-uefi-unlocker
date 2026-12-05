# PNY RTX 3080 10GB LHR（`2216`）/ Gigabyte Z690 AORUS ELITE AX：v2.2.0 双跑 + 双态 ssdiag（issue #323）

来源：[issue #323](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/323)，
2026-12-05，作者 MarkSavelij。官方 **v2.2.0**（`BOOTX64.EFI` SHA-256
`a47e920ba5ef8bd940846f27d5adb34fc515aaead41edcd615048308ce3cd343`）+ ssdiag
**0.8.24**（`38efa4da231ebbd38c39fd0c4a79857f1b1a3b18f0484a58ec39ddb69ccd32de`）；
GPU 未改卡。报告者披露：硬件操作与采集为实机执行，部署步骤与报告格式有 AI 协助。

## 原始文件

| 文件 | 行数 | SHA-256 |
|---|---:|---|
| [`loader-run1-manual.log`](loader-run1-manual.log) | 610 | `4a9b868663770468966edbb62c9116df5cff89cb8ff32b03c6499b86f8838053` |
| [`loader-run2-autostart.log`](loader-run2-autostart.log) | 607 | `f9aac47a51322afddebbec959aecfc37b4bc8c9f89eee63ad09406f102a09549` |
| [`ssdiag-locked-before.txt`](ssdiag-locked-before.txt) | 521 | `86d1a8dc8034d035ed97ec6da153a4408b080ae68812b344988c919f06f3c533` |
| [`ssdiag-unlocked-run1.txt`](ssdiag-unlocked-run1.txt) | 521 | `62fd217aa30e6732d2386c9b823cafb766890b7270555da72243bd84c59a9d2c` |
| [`ssdiag-unlocked-run2.txt`](ssdiag-unlocked-run2.txt) | 521 | `6d606da4b0117f7f18e6856412b7699c21d222d1fe5e8568b1cc6417b70cc716` |
| [`ssdiag-inventory.txt`](ssdiag-inventory.txt) | 66 | `8a0101293ba54a4a27d17f10d47d2d089845cf36c94f602ffbb4913af7206ed7` |
| [`compat-profile-run1.json`](compat-profile-run1.json) | 458 | `f34ee1b819489aa6be27477aa24749f4f6691f3f28251422a1fb552d9978e931` |
| [`compat-profile-run2.json`](compat-profile-run2.json) | 458 | `2d2215f5395872b6bef98730876fb69e0d1e0a646c70671c0aab774cd9cd0e2b` |
| [`bench-locked.txt`](bench-locked.txt) | 10 | `130bc85a47f43203426908df9d2d97f7f23fc35299caca8865e8c8d1371601ad` |
| [`bench-unlocked-run1.txt`](bench-unlocked-run1.txt) | 10 | `7b068f108ecf388206f0deb8eed0d783ce16226743f4ca67388bdb2c8bf9cfe9` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 10 | `f8c2d7ae421c9514aa0b767ed1478a8d4398ccb7a311d597ca00e41bbfec1ebc` |

全部 SHA-256 与 issue 正文及包内 `SHA256SUMS.txt` 逐条一致。原始 zip
（65,693 B，SHA-256 `44c584c55d0e2e8c43c5e5297d75e9981b531c6252f68c19c808261d6e60a2a5`）
未入库，内容已按上表解出。loader 日志为 UTF-8；ssdiag 输出为 UTF-8 BOM。

## 配置

| 项 | 值 |
|---|---|
| GPU | PNY GeForce RTX 3080 10GB LHR，GA102 `10de:2216`，SUBSYS `138B196E`，BDF `01:00.0`，VBIOS `94.02.71.40.8a`，`PMC_BOOT_0=0xb72000a1`，10240 MiB，320 W 默认 / 350 W 上限 |
| CPU / 板 / BIOS | Intel Core i7-12700F（无 iGPU，唯一显示卡）+ Gigabyte Z690 AORUS ELITE AX，BIOS `F7`（2022-08-08），32 GiB DDR5-4800 |
| OS / 驱动 | Windows 11 26H2 `26300.10075`，NVIDIA 621.40（`32.0.16.2140`），LEGACY（`EnableGpuFirmware` 未设），Fast Startup 关 |
| 固件 | Secure Boot off、CSM off、Above 4G + ReBAR on（BAR1 16384 MiB live）、Fast Boot off（Run 2） |
| 安全栈 | vulnerable-driver blocklist ON、HVCI 配置 ON / **运行态 clear**、VBS unverified（注册表值缺席）、Secure Launch not provisioned、SDEV absent |
| 显示 / 链路 | 单 dGPU 直连 2560x1440；PCIe Gen4 x16（`8086:460d` PEG10） |

## EFI 链（两次独立引导）

`\tx.ini`（161 B）在 Run 2 被识别并生效：`i_know_what_i_am_doing = 0`、
`output = quiet`、`flush_lines = 0`、`chain_target =
\EFI\Microsoft\Boot\bootmgfw.efi`；0 s 自动执行（日志
`CONFIRM: 0s armed countdown elapsed - PROCEED`）。Run 1 为手动 Space
（DEL → BIOS Setup → Save & Exit → Boot Override），Run 2 为固定
`Boot Option #1`、全程未进 BIOS Setup。

两跑共同链，日志逐项可查：

- `DETACH` 入口 `cmd=0x0007`（MEM+BME 已在位）→ claim；
- `SCRUB: SEC2 fired but handoff stuck at 1` → 按社区形态容忍
  （`ETimeout { tolerated: false } - proceeding without it`），最终判据不依赖它；
- FWSEC：PROM 1 MiB、signature `0xaa55`、fuse raw `0x3` / version 2、
  `imem=0xe200 dmem=0x800 pkc=0x5a4 sigs=0x7 ucode=9`；IMEM 226 块 / 57856 B；
  `WPR2 low=0x27fe000 high=0x27fee00 expected_page=0x27fe00 end=0x27ff00000`
  → `WPR2 verified`；
- 上游桥 `00:01.0` BME：`0x0003 -> 0x0007`（Booter DMA 前），退出复原 `0x0007 -> 0x0003`；
- Booter：`PLM flip 0xffffff8f -> 0xffffffff after ~15450us`；booter 留在 fill
  自循环（无 HALT）；`MAILBOX0=0x31642000/0x31638000`；
- 选择器：冷 `SS0=0x35161073`（Run 1）/ `0x35061073`（Run 2）、`SS1=0x7` →
  写入并读回 `0x88888888 / 0x8`；
- `stock signature restored` → FLR → `POST-FLR: WPR2=0x1ffffe00/0x0`、选择器存活、
  `PMCSR=0x0008 state=D0`；
- `CANARY-SET: 0x0164c0de / 0x0165cafe`（在链内最后一次复位之后）→
  `POST-GOP: FEAT_PLM=0xffffffff ... READOUT_1=0x00000000 ... CANARY=intact`；
- `TX-ASSET-CACHE: cleared 11 entries, 18389476 bytes` →
  `LoadImage` / `StartImage` 进入 `\EFI\Microsoft\Boot\bootmgfw.efi`。

观察：两轮冷 `SS0` 相差 bit20（`0x35161073` vs `0x35061073`），写入后两轮完全一致；
该差异未定位（可能是入口路径/strap 采样差异），不影响判定。两跑均未配
`tx-prom-sha256.txt`，`IDENTITY` 未做 PROM 哈希；设备身份由 `10de:2216` +
SUBSYS + VBIOS + `PMC_BOOT_0` 交叉核对。

## 系统内双态（ssdiag 0.8.24）

| 检查 | 锁定基线（stock boot） | 解锁 Run 1 / Run 2 |
|---|---|---|
| `FEAT_PLM 0x00823804` | `0xffffff8f`（closed） | **`0xffffffff`（OPEN）** |
| `SS0 0x0082381c` | `0x35161073` | **`0x88888888`** |
| `SS1 0x00823820` | `0x00000007` | **`0x00000008`** |
| `READOUT_1 0x00823818` | `0x00400080` | **`0x00000000`（full speed）** |
| `CANARY_A/B` | `0x0/0x0` → cleared | **`0x0164c0de/0x0165cafe` → intact** |
| `POWER` 卡 / 根口 `00:01.0` | D0 / D0 | **D0 / D0** |
| `VERDICT [ampere]` | `NOT_UNLOCKED` | **`UNLOCKED (override values live)`** |

- `GPU 1 RTD3: EnableRuntimePowerManagement = absent`（驱动默认允许 runtime D3）——
  本机为桌面单显示卡，两轮均未发生回锁，**无需 RTD3 键**。
- 平台门：`blocklist/HVCI gate is ON, but that alone refuses nothing here.`；
  `HVCI runtime (CodeIntegrity) = clear` 与 `pmxdrv` 正常载入/清理一致。
- Run 2 的解锁读回与 Run 1 完全一致（PLM/SS/READOUT/canary/PMCSR）。

## 性能（bench_v2.py，4096²，iters=400，warmup=3）

PyTorch 2.12.1+cu130 / CUDA 13.0，同一脚本、跨引导 A/B（锁定基线为解锁前 stock
boot；解锁为 Run 1 同会话），stock 320 W、无 OC/UV；每精度中位 + nvidia-smi
时钟/功耗采样，`ok=True` 且相对误差 0.0000–0.0139。

| 精度 | 锁定 | 解锁 | 倍率 | 锁定中位/最大 MHz & W | 解锁中位/最大 MHz & W |
|---|---:|---:|---:|---|---|
| FP16（FP32 acc） | 48.47 TFLOPS | **101.29** | **2.09×** | 1935/1950, 111/296 | 1725/1935, 106/220 |
| BF16（FP32 acc） | 49.75 TFLOPS | **102.74** | **2.07×** | 1935/1935, 229/280 | 1770/1935, 235/240 |
| TF32 | 24.55 TFLOPS | **42.00** | **1.71×** | 1920/1935, 296/311 | 1740/1935, 265/321 |
| FP32（SIMT 对照） | 17.36 TFLOPS | 17.85 | 1.03× | 1732/1920, 318/320 | 1725/1935, 318/319 |

解锁态中位 SM 时钟反而从 ~1935 MHz 降到 1725–1770 MHz、功耗同级，而 FP16/BF16
吞吐翻倍——与 issue-rate limiter 移除后的指纹一致（报告者的判读）。

## 入口路径与描述符条数

| 路径 | 描述符总数 | bs_data / conv / tiny_conv | 日志首末时间 |
|---|---:|---|---:|
| Run 1：DEL → BIOS Setup → Save & Exit → Boot Override | **257** | 117 / 98 / 67 | 44.1 s |
| Run 2：固定 Boot Option #1，未进 Setup | **92** | 35 / 15 / 4 | 24.0 s（报告称 23.1 s） |

与 `docs/handoff-lowmem.md` §0c 的入口路径假说同向：进 Setup/BBS 路径显著抬升
描述符数（本机 +165）；257 仍远低于 winload 的 1024 条顶板。注意 Run 1 的
44.1 s 含手动 Space 等待（日志 `Space pressed` 在 ~19.0 s，Run 2 自动确认在
~6.2 s），故时间差主要是确认模式，不是路径耗时的干净对照；干净的信号是描述符条数。

## 意义

- `2216` 首个**裸机 Intel Z690** + PNY SUBSYS `138B196E` 数据点，补足
  [#15](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/15)（AMD B550）与
  [#135](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/135)（Proxmox/QEMU VFIO）。
- 官方 v2.2.0 + ssdiag 0.8.24 在 Windows 11 26H2 上的双态闭环（含 `CANARY: intact`），
  并现场验证 `\tx.ini` 合并配置（0 s 自动、quiet、flush_lines=0）。
- 同板入口路径描述符对比，为 §0c 再添一例；桌面显示直连形态无需 RTD3 键。

## 档案注记

`compat-profile-*.json` 由 `tools/collect_compat.py` 合并 loader 日志与 ssdiag 输出。
按该工具的既定归属规则，同名 SAMPLE 字段胜出，因此 profile 里的 `FEAT 0x823804`
等 `SAMPLE` 值是 **loader 冷态 SAMPLE**（`0xffffff8f`），不是交接后的解锁值；
解锁后的权威读数在 `loader_verdicts`（`HANDOFF-OUT ... feat_plm=0xffffffff`）和
两份 ssdiag 解锁捕获里。合并同一引导的日志才有效，勿把本目录两份 profile 当同一
快照比较。

## 边界

- 未测 S3/S4 唤醒保留、多小时热/算力长稳、30 s 超时零写负控、端到端应用 wall-clock A/B。
- 未配 `tx-prom-sha256.txt`：没有 PROM 哈希级身份钉；SUBSYS/VBIOS/`PMC_BOOT_0` 已核对。
- 跨引导 A/B、未定频；两态均采了时钟/功耗，报告以原始 TFLOPS 为主、未做每时钟归一化。
- 冷 `SS0` bit20 两轮差异未定位。
