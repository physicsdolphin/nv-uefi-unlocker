# PNY RTX 3080 10GB LHR（`2216`）/ Gigabyte Z690 AORUS ELITE AX：v2.2.0 双跑 + 双态 ssdiag（issue #323）

来源：[issue #323](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/323)，
2026-12-05，作者 MarkSavelij。官方 **v2.2.0**（`BOOTX64.EFI` SHA-256
`a47e920ba5ef8bd940846f27d5adb34fc515aaead41edcd615048308ce3cd343`）+ ssdiag
**0.8.24**（`38efa4da231ebbd38c39fd0c4a79857f1b1a3b18f0484a58ec39ddb69ccd32de`）；
GPU 未改卡。报告者披露：硬件操作与采集为实机执行，部署步骤与报告格式有 AI 协助。
2026-12-06 报告者补充 **S3/S4 电源态**与**冷 `SS0` bit20**两项后续
（驱动升至 621.47，ssdiag 0.8.24 不变），评论正文与附件 zip（100,203 B，
SHA-256 `9f27ade3…df947`）已解出归档，见下文"后续"节。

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

### 后续附件（2026-12-06，S3/S4 + SS0 bit20）

评论正文逐字存档：[`follow-up-20261206.md`](follow-up-20261206.md)（94 行，
8,593 B，SHA-256 `536cccedb63789ce217b88a1a36d10a0dc36cb1193d0d4ea7e39f2836e986c80`）。
附件 `evidence-10de-2216-z690-followup-s3-s4-ss0.zip`（100,203 B，
SHA-256 `9f27ade370a602ec4f2a5d6e57582e37d6080146a7d9b5647459a89c510df947`，
含包内 `SHA256SUMS.txt`）已解出到 `followup-s3-s4/`；下列 hash 与评论及包内清单
逐条一致。

| 文件 | 行数 | 字节 | SHA-256 |
|---|---:|---:|---|
| [`followup-s3-s4/loader-boot3-cold-before-s3.log`](followup-s3-s4/loader-boot3-cold-before-s3.log) | 607 | 61,360 | `7dbdb0b4a16dd425345770cedcee3cf5c1a9d20377e6b23f7f63d6ea42394e36` |
| [`followup-s3-s4/loader-boot4-warm-before-s4.log`](followup-s3-s4/loader-boot4-warm-before-s4.log) | 607 | 61,360 | `d73d3ed8d0670da5f6c8601429138fe66647c32aed9706f24e15a08d843c9bab` |
| [`followup-s3-s4/loader-boot5-s4-resume-replay.log`](followup-s3-s4/loader-boot5-s4-resume-replay.log) | 607 | 61,357 | `b48937999accd116077aaa9c6716399075d47df827a0350fe30b84fb96d83428` |
| [`followup-s3-s4/power-events-s3-after.txt`](followup-s3-s4/power-events-s3-after.txt) | 78 | 6,747 | `e1d8b0ae352f8bf5adb55c02c915719d2ef3052db58b44ab4a976856c035d66e` |
| [`followup-s3-s4/power-events-s4-after-replay.txt`](followup-s3-s4/power-events-s4-after-replay.txt) | 83 | 8,083 | `3fdb4812ad79e64b5c5bf1f289eb4497f496d7b756de10a486ccffcab3e6f0fa` |
| [`followup-s3-s4/ssdiag-s3-before.txt`](followup-s3-s4/ssdiag-s3-before.txt) | 521 | 37,954 | `5546286b6ad2bc9fcb2379aabb1ce8e580a6c5069db27fcac79a8b785cd8675f` |
| [`followup-s3-s4/ssdiag-s3-after-probe1.txt`](followup-s3-s4/ssdiag-s3-after-probe1.txt) | 521 | 37,954 | `8bdb8eb1a48c6df9c68342872e1e921959da781d78b1f402594cb6d5fa268b56` |
| [`followup-s3-s4/ssdiag-s3-after-probe2.txt`](followup-s3-s4/ssdiag-s3-after-probe2.txt) | 521 | 37,954 | `74394e369924843f23e84f7fac6284075a1ea99b92e46d4df6b412f2c42ddacc` |
| [`followup-s3-s4/ssdiag-s4-before.txt`](followup-s3-s4/ssdiag-s4-before.txt) | 521 | 37,954 | `0b31ccad096d28e3539610c96bbce9e85e5be16ffb5a9a2da2035649adf6e0df` |
| [`followup-s3-s4/ssdiag-s4-after-replay-probe1.txt`](followup-s3-s4/ssdiag-s4-after-replay-probe1.txt) | 521 | 37,954 | `ab25aebe4cde561dd5ef211de8b785bec268dd14f89fde352ad2d7bd29912b8e` |
| [`followup-s3-s4/ssdiag-s4-after-replay-probe2.txt`](followup-s3-s4/ssdiag-s4-after-replay-probe2.txt) | 521 | 37,954 | `e18d050458d4755ea0de6b8407e2988bf393c5a3a0b67699534c7436f1928ea2` |
| [`followup-s3-s4/SHA256SUMS.txt`](followup-s3-s4/SHA256SUMS.txt) | 11 | 1,047 | `df66848080cdec6aece4de7e35a5df4122b5fb14df41dd31ca7889526d84d5d9` |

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
2026-12-06 后续补到 7 个观测，已判为 strap 采样噪声（同一 92 描述符路径上
bit20 两种取值都出现，含两次相同冷启动），见下文"后续"节。两跑均未配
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

## 后续：S3/S4 电源态与冷 SS0 bit20（2026-12-06）

**环境增量**：同一硬件（PNY 3080 10GB LHR `2216`、Z690 AORUS ELITE AX BIOS
`F7`、12700F、Win11 26H2 `26300.10075`）、同一未修改 v2.2.0、ssdiag 0.8.24；
`\tx.ini` 不变（`i_know_what_i_am_doing = 0`、`output = quiet`、`flush_lines = 0`、
`chain_target = \EFI\Microsoft\Boot\bootmgfw.efi`）。唯一变量：NVIDIA 驱动
**621.40 → 621.47**（`32.0.16.2147`，2026-11-28，仍 Legacy、`EnableGpuFirmware`
未设）。`powercfg /a`：Standby (S3)、Hibernate (S4) 可用；S0ix / Hybrid Sleep /
Fast Startup 不可用或关闭（`HiberbootEnabled=0`）。时间均为 `+03:00`。

### S3（传统待机）——掉轨，解锁丢失

S3 前 `16:34:54`（BootId 612，`LastBootUpTime 16:00:52`）ssdiag 为 `UNLOCKED`
+ canary intact；S3 窗口 `16:35:17`→`16:35:49`（约 34 s，唤醒源 G502 鼠标），
同 BootId、无 6005/6006 事件、`G:\loader.log` 与睡前逐字节相同（SHA
`7dbdb0b4…` 在 S3 前后不变 → S3 唤醒**不重放 loader**）。唤醒后 `16:36:32` /
`16:36:47` 两次探针（间隔 15 s，D#307 首探针 guard）完全一致：

| 检查 | S3 前 | S3 后 probe1 / probe2 |
|---|---|---|
| `FEAT_PLM 0x00823804` | `0xffffffff (OPEN)` | **`0xffffff8f (closed (stock))`** |
| `SS0 0x0082381c` | `0x88888888` | **`0x35061073`** |
| `SS1 0x00823820` | `0x00000008` | **`0x00000007`** |
| `READOUT_1 0x00823818` | `0x00000000 [full speed]` | **`0x00400080`** |
| `CANARY_A/B` | `0x0164c0de/0x0165cafe -> intact` | **`0x00000000/0x00000000 -> cleared`** |
| `POWER` 卡 / 根口 `00:01.0` | D0 / D0 | D0 / D0 |
| `VERDICT [ampere]` | `UNLOCKED (override values live)` | **`NOT_UNLOCKED`** |

结论（S3）：这块 Z690 桌面板在 S3 期间切 GPU 供电并清掉 AON 岛（PLM 回锁
`0xffffff8f`、canary cleared、SS0/SS1/READOUT 回到冷值）。`--reapply` 在 S3
后**不适用**（没有可复用的已解锁状态），必须重新走 loader。前后 PMCSR 都是
D0，说明系统内 PMCSR 不足以判别 S3 掉轨（电源域动作发生在 PMCSR 之外）。

### S4（休眠）+ USB `Boot Option #1` 自动重放——稳定

S4 前 `16:42:57`（BootId 613，`LastBootUpTime 16:40:32`）ssdiag `UNLOCKED`
+ canary intact；S4 循环 `16:43:49`→`16:45:29`（约 101 s，唤醒源 power
button / Unknown）。上电 `16:45:20` 时 U 盘仍在 `Boot Option #1`，`BOOTX64.EFI`
+ `\tx.ini` 在 `bootmgfw.efi` 恢复 `hiberfil.sys` **之前**自动重放，产出新日志
`loader-boot5-s4-resume-replay.log`（SHA `b4893799…`，92 描述符 / `tiny_conv=3`，
POST-GOP intact）；随后 Windows 恢复同一 OS 会话（BootId 613、
`LastBootUpTime` 不变，0 个 `nvlddmkm` / `WHEA` 事件）。唤醒后 `16:45:58` /
`16:47:14` 两次探针一致：

| 检查 | S4 前 | S4 重放后 probe1 / probe2 |
|---|---|---|
| `G:\loader.log` SHA-256 | `d73d3ed8…`（16:40:28） | **`b4893799…`（16:45:20 重放）** |
| `FEAT_PLM` | `0xffffffff (OPEN)` | **`0xffffffff (OPEN)`** |
| `SS0` | `0x88888888` | **`0x88888888`** |
| `SS1` | `0x00000008` | **`0x00000008`** |
| `READOUT_1` | `0x00000000` | **`0x00000000 [full speed]`** |
| `CANARY_A/B` | intact | **intact** |
| `VERDICT [ampere]` | `UNLOCKED` | **`UNLOCKED`** |

结论（S4）：FAQ #137 的桌面形态在 `2216` / Z690 / Win11 26H2 上复现——S4 休眠
让 loader 在 `hiberfil.sys` 恢复前重放，解锁与会话一起回来，无需 S3 那种
"重新冷启"。限制：未单独跑**无 U 盘**的 S4 恢复负控（取出 U 盘预期是
hiberfil 恢复但解锁丢失，本次未验证）。

### 冷 `SS0` bit20：7 个观测，判为 strap 采样噪声

| # | 日期/时间 | 引导/复位路径 | `CHAIN-MEMMAP`（总 / `tiny_conv`） | 冷 `SS0` | bit20 | 来源 |
|:-:|---|---|:-:|---|:-:|---|
| 1 | 2026-12-05 | stock Windows，无 loader | — | `0x35161073` | 1 | `ssdiag-locked-before.txt` |
| 2 | 2026-12-05 | DEL → BIOS Setup → Boot Override（Run 1） | 257 / 67 | `0x35161073` | 1 | `loader-run1-manual.log` |
| 3 | 2026-12-05 | 直接 `Boot Option #1`，未进 Setup（Run 2） | 92 / 4 | `0x35061073` | 0 | `loader-run2-autostart.log` |
| 4 | 2026-12-06 16:00 | 冷关机 → 直接 `Boot Option #1` | 92 / 4 | `0x35161073` | 1 | `loader-boot3-cold-before-s3.log` |
| 5 | 2026-12-06 16:36 | S3 唤醒（系统内 devinit） | — | `0x35061073` | 0 | `ssdiag-s3-after-probe1/2.txt` |
| 6 | 2026-12-06 16:40 | 暖 `Restart` → 直接 `Boot Option #1` | 92 / 4 | `0x35061073` | 0 | `loader-boot4-warm-before-s4.log` |
| 7 | 2026-12-06 16:45 | S4 后冷上电 → 直接 `Boot Option #1` | 92 / 3 | `0x35061073` | 0 | `loader-boot5-s4-resume-replay.log` |

同一 92 描述符、同一直接 `Boot Option #1` 路径上 bit20 既有 1（#4）也有 0
（#3/#6/#7），包括两次相同的冷上电（#4 vs #7）；与是否进 BIOS Setup 不相关，
与冷/暖启动也不干净相关。按 **strap 采样噪声**处理：写入后一律
`0x88888888 / 0x8`，不影响判定。原先"两轮差异未定位"的边界由此关闭。

## 意义

- `2216` 首个**裸机 Intel Z690** + PNY SUBSYS `138B196E` 数据点，补足
  [#15](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/15)（AMD B550）与
  [#135](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/135)（Proxmox/QEMU VFIO）。
- 官方 v2.2.0 + ssdiag 0.8.24 在 Windows 11 26H2 上的双态闭环（含 `CANARY: intact`），
  并现场验证 `\tx.ini` 合并配置（0 s 自动、quiet、flush_lines=0）。
- 同板入口路径描述符对比，为 §0c 再添一例；桌面显示直连形态无需 RTD3 键。
- **首个 `2216` 的 S3/S4 电源态矩阵**：S3 掉轨清 AON（PLM 回锁、canary
  cleared、SS/READOUT 回冷值，`--reapply` 不适用），S4 休眠 + USB
  `Boot Option #1` 在 `hiberfil.sys` 恢复前自动重放可稳定保住解锁与同一
  OS 会话——FAQ #137 桌面形态在 GA102 `2216` / Z690 / Win11 26H2 上复现。
- **冷 `SS0` bit20 判为 strap 采样噪声**：7 个观测中同一 92 描述符直连路径
  两种取值都出现（含两次相同冷启动），与 BIOS Setup 入口和冷/暖启动均不
  干净相关；写入后一律 `0x88888888/0x8`，不影响判定。
- 平台门再添一例"配置态 ON ≠ 运行态"：blocklist ON + HVCI 配置 ON，但
  `HVCI runtime (CodeIntegrity) = clear`，ssdiag full dump 正常（与 #319
  的 AV 内核过滤拒 map 形成对照）。

## 档案注记

`compat-profile-*.json` 由 `tools/collect_compat.py` 合并 loader 日志与 ssdiag 输出。
按该工具的既定归属规则，同名 SAMPLE 字段胜出，因此 profile 里的 `FEAT 0x823804`
等 `SAMPLE` 值是 **loader 冷态 SAMPLE**（`0xffffff8f`），不是交接后的解锁值；
解锁后的权威读数在 `loader_verdicts`（`HANDOFF-OUT ... feat_plm=0xffffffff`）和
两份 ssdiag 解锁捕获里。合并同一引导的日志才有效，勿把本目录两份 profile 当同一
快照比较。

## 边界

- 多小时热/算力长稳、30 s 超时零写负控、端到端应用 wall-clock A/B 未测。
- 未配 `tx-prom-sha256.txt`：没有 PROM 哈希级身份钉；SUBSYS/VBIOS/`PMC_BOOT_0` 已核对。
- 跨引导 A/B、未定频；两态均采了时钟/功耗，报告以原始 TFLOPS 为主、未做每时钟归一化。
- S3/S4 各一轮（n=1）；S4 未做"无 U 盘恢复"负控；S3/S4 与 bit20 轮驱动为
  621.47（原 A/B 为 621.40），属跨驱动补充。冷 `SS0` bit20 已判 strap 采样
  噪声（7 观测），不再是未定位项。
