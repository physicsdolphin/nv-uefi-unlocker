### 工具版本 / Tool version

v2.3.0-rc6（TX build；BOOTX64.EFI SHA-256 `2fae1de2…`；loader 无本地源码修改。六写载荷由 rc6 源码编译的 falcgen 0.3.3 本地合成，与官方 v2.3.0-rc-ampere-diag 资产逐字节一致；59 写 doors59 使用官方 v2.3.0-rc-ampere-diag 资产）

### GPU 与平台 / GPU and platform

**ssdiag --inventory 输出块（`ssdiag 0.9.13`，免管理员只读；已省略磁盘/分区 GUID、磁盘序列与内存槽位等私人信息，以 `<redacted>` 标注）**

```text
OS:      Windows 11 26H2 build 26300.10253
CPU:     AMD Ryzen 9 5900X 12-Core Processor (family 25 model 0x21 stepping 0, 12 cores / 24 threads)
BOARD:   ASUS System Product Name (board: ASUSTeK COMPUTER INC. ROG CROSSHAIR VIII DARK HERO)
BIOS:    5302 (10/03/2025)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM:     65442 MiB physical, 4 SMBIOS slots
GPU 1:   NVIDIA GeForce RTX 3080
GPU 1 PCI: 10de:2206 SUBSYS 87AC1043 BDF 0c:00.0
GPU 1 family: ga102 (Ampere) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 94.02.42.00.d6 (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3; caps=0x00000019

PLATFORM: vulnerable-driver blocklist = ON
PLATFORM: core isolation (HVCI)       = ON
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = OFF
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI may still say 2; fail-closed below)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
```



- **GPU 型号、PCI ID、显存、改卡情况 / GPU model, PCI ID, VRAM, modifications:** NVIDIA GeForce RTX 3080 10GB（GA102-200-A1，`10de:2206`，SUBSYS `87AC1043`，BDF `0000:0c:00.0`），10240 MiB，68 SM / 8704 shader；GPU Part Number `2206-200-A1`。零售卡，无改卡、无硬件改动。
- **VBIOS:** `94.02.42.00.d6`（`nvidia-smi` / `ssdiag` 读回）。
- **CPU、主板或整机型号、BIOS:** AMD Ryzen 9 5900X（12C/24T）；ASUSTeK ROG CROSSHAIR VIII DARK HERO（X570），BIOS `5302 (10/03/2025)`；64 GB DDR4-3600；桌面塔式。
- **OS、驱动版本:** Windows 11 26H2 build `26300.10253`；NVIDIA 驱动 `32.0.16.2147`（`621.47`，dated 11-28-2026），`EnableGpuFirmware` unset（LEGACY mode，GSP N/A）。
- **显示连接、混合输出、多卡或 eGPU:** 单张 NVIDIA 显卡、dGPU 直接输出（`Display Active: Enabled`）；无核显混合输出、无多卡、无 eGPU、无外接扩展坞。
- **启动方式、Secure Boot、CSM、ReBAR:** 纯 UEFI（loader preflight：`CSM not detected (pure UEFI boot)`）；Secure Boot OFF；HVCI ON（runtime clear）；VBS registry 读回 unverified。实验轮为 FAT32 U 盘、固件一次性启动菜单（F8）进入。标准轮另验证了内部 ESP 自启（详见“操作过程”）。ReBAR 活动：`ssdiag [PASS] ReBAR: BAR1 base=0x7800000000 aperture=16384 MiB live_idx=14 (0xbc0=0x00000e01 cap_idx=14/14)`；本次 TPC 实验未改 ReBAR。

### 操作过程 / Procedure

**标准对照轮（rc6 默认布局，SS + Quadro）**

- 制盘：使用 `nv-uefi-unlocker v2.3.0-rc6` 发布包，在目标机执行 `.\make-usbroot.ps1 -Family 30 -AutoRun off -NoMarkerPrompt -NoInstallPrompt`（Windows PowerShell 5.1，`-Family 30` → ga102）。GSP 走 badge source：本机驱动 `32.0.16.2147` / DriverStore `nv_dispi.inf_amd64_da51e5796702c926`。默认金标载荷 `v67-ga102-four-plm.bin`，SHA-256 `2a0aa1f86d0b6afff5214d641d87d46dc98ef06ed908ff05d0ddbad5ffb7e197`，`fnv1a32=0x0fe485ba`。
- 启动 A（U 盘）：FAT32 U 盘（ESD-USB），固件一次性启动菜单选 `UEFI: Generic Flash Disk 8.07`，loader 横幅后 30 s 内按 Enter；U 盘根无 `i_know_what_i_am_doing.txt`（仅手动确认）。标准事务成功。
- 启动 B（内部 ESP 自启对照）：同一 rc6 布局安装到系统 ESP（`\EFI\NVUNLOCK\BOOTX64.EFI` + 资产平铺），新建独立固件项 `NV-UEFI-Unlocker` 并排第一；ESP 根 `chain-target.txt` → `\EFI\Microsoft\Boot\bootmgfw.efi`、`i_know_what_i_am_doing.txt=5`。重启后日志显示 `CONFIRM: armed mode ... 5s countdown auto-runs` → 5 s 后 `PROCEED`，标准事务成功并链回 Windows。标准轮无任何 TPC 相关 marker/ini。

**第 1 轮：GA102 六写 TPC 实验（`fnv1a32=0x03f94c46`）**

- 在 rc6 的 FAT32 U 盘根把 `v67-ga102-four-plm.bin` 替换为官方 `v2.3.0-rc-ampere-diag` 实验版六写载荷（SHA-256 `d2a536b090bb07e1be2e2825dd12e45ddc8df88e8e557d7d3e0384d6c249fab8`）；其余 loader/资产不变。本地另用从 rc6 源码（tag `v2.3.0-rc6`）以 Rust 1.101.0 编译的 `falcgen 0.3.3` 复现，产物与官方发布资产逐字节一致：

```bash
falcgen synth --family ga102 --gate six \
  --writes 0x00823804=0xffffffff,0x008200d8=0xffffffff,0x008200d0=0xffffffff,0x008200e0=0xffffffff,0x00821058=0x0,0x00820760=0x0 \
  --out v67-ga102-four-plm.bin
# => SHA-256 d2a536b090bb07e1be2e2825dd12e45ddc8df88e8e557d7d3e0384d6c249fab8
```

- `tx.ini`（U 盘根）：`tpc_unlock = GPC0.TPC0,GPC1.TPC0`。无 `tpc_lock`、无 `gpc_unlock`、无 `quadro=false`、无 `rebar`、无 `tx-relock.txt`、无 `i_know_what_i_am_doing.txt`（手动确认）；无 `tx-no-early-reconnect.txt` 等诊断 marker。
- `chain-target.txt` = `\EFI\Microsoft\Boot\bootmgfw.efi`；`chain-target-disk.txt` = 系统 ESP 的 GPT 分区 GUID（附件脱敏）。事务模式：TX unlock mode（默认 `v67-*` 存在），目标 `10de:2206 @ 0000:0c:00.0`。
- 实际启动：重启 → 主板 F8 一次性启动菜单 → 选 U 盘 `UEFI: Generic Flash Disk 8.07` → 看到 `nv-uefi-unlocker v2.3.0-rc6` 横幅后 30 s 内按 **Enter**（日志：`CONFIRM: Enter pressed, proceeding`）→ `TX: BEGIN` → 等它完成并链回 Windows。失败后按文档恢复原厂签名/FLR，未在同一 session 重试。

**第 2 轮：GA102 59 写 `v67-ga102-pivot-doors59.bin` fallback（`fnv1a32=0x16c1113d`）**

- 第 1 轮失败后先**完全断电**（关机并断开电源约 10 s 冷启）。
- 把官方 `v2.3.0-rc-ampere-diag` 资产 `v67-ga102-pivot-doors59.bin`（SHA-256 `ede94c3573d9e951708a11208355052fe1ed94626c5717fb6d51e725af5378bc`，原文件 64,000 B，已核对该 release 的 `SHA256SUMS`）覆盖到 U 盘根并保持文件名 `v67-ga102-four-plm.bin`；EFI、其余资产、`tx.ini`（`tpc_unlock = GPC0.TPC0,GPC1.TPC0`）和 chain-target 文件全部不变。
- 实际启动：再次 F8 选同一 U 盘 → 30 s 内按 **Enter** → `TX: BEGIN` → 等它完成并链回 Windows。实验全程未改 loader 源码，未写 VBIOS/SPI，未烧 OTP，仅易失事务。

### EFI 执行结果 / EFI execution result

**标准对照轮（rc6 默认金标，SS + Quadro）：成功**

- 阶段：FWSEC `WPR2 verified` → BOOTER `PLM flip 0xffffff8f -> 0xffffffff` → `TX: execution verified` → selector 写回 → `stock signature restored` → POST-FLR 验证 → native-GOP 重建 → POST-GOP 复查 → `FINAL: transaction complete, all DMA released, bridge BME restored` → 链回 `bootmgfw.efi`。
- 读回：`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`QUADRO 0x823808=0x03900888 (was 0x01000281) READOUT_0 0x823814=0x00000233->0x00000300`；`POST-FLR selectors: ss0=0x88888888 ss1=0x8`（selectors survive AON）；`POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300`；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact(0x0164c0de/0x0165cafe)`；`HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`。

**第 1 轮六写（目标 `GPC0.TPC0,GPC1.TPC0`）：TPC/SM 回收失败（`ETpcEdit` / `ResenseBlocked`）**

- 载荷与进入 TPC 阶段确认：`TX: payload fnv1a32=0x03f94c46 != pinned image 0x0fe485ba (ga102) - PROVENANCE MISMATCH ... continuing for debug`（自定义载荷预期警告）；`TPC-EDIT: DIE GA102 (die_id=0xb72) 7 GPC x 6 TPC = 42 TPC / 84 SM full-die`；`TPC-EDIT: ARMED ... unlock=[0x1,0x1,0x0,0x0,0x0,0x0,0x0]`（解析为 GPC0.TPC0 + GPC1.TPC0）。
- 事务前段已将 FEAT/selectors 写入：`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`、`SELECTOR RESULT: QUADRO 0x823808=0x03900888 ... READOUT_0 ... 0x00000300`。目标门读回：`OPTB_D0/D8/E0 = 0xffffffff open_bit=true`、`FEAT_OVR_PLM 0x823804 = 0xffffffff open_bit=true`（FEAT/RECONFIG/D0/D8/E0 已开）。
- 关键失败读回：`TPC-EDIT: STATUS before=[0x1,0x1,0x0,0x0,0x0,0x3f,0x0] after=[0x1,0x1,0x0,0x0,0x0,0x3f,0x0] active_tpcs=34->34 active_sms=68->68`；`REGS OPT before/after` 完全一致；`SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x00000001 FUSE_CTRL=0xe0040000 DEBUGCTRL=0x00000000 DSOV=0x00000001`；`SHADOWS restored=0 ... EN_SW 0x1 -> 0x1 DSOV=0x1 (forced=false) ... wdata=0x0`；`PLMSCAN FUSE ... readable=31 plm_candidates=12 badf5040=33 badf1100=0`；`PLMSCAN RESENSE ... readable=34 plm_candidates=0 badf5040=27 badf1100=0`。
- 裁决：`TPC-EDIT: CHECK FAILED GA102 experimental: SECURE_FUSE_RESENSE_DISABLE (0x821058) did not read 0 after the payload probe (heavy-secure clear rejected); host Row-0/1 sense and target writes were not attempted (ResenseBlocked)` → `TX: stock signature restored (TPC-EDIT failure unwind)` → `TX: transaction failed: ETpcEdit - NOT retrying this session` → emergency FLR 验证（`post-FLR PMCSR=0x0008 state=D0`、`TX: bridge BME restored after the failure FLR`）→ `HANDOFF-OUT`（`canary=cleared`、`ss0/ss1/plm` 写值仍在，但整轮事务判定失败）→ 链回 Windows。
- 结论：**34→34 TPC / 68→68 SM**，GPC0.TPC0、GPC1.TPC0 仍 `[OFF]`；`0x821058=1`、`DSOV=1`，host Row-0/1 sense 与目标 TPC 影子写未执行。

**第 2 轮 59 写 doors59（同一目标 `GPC0.TPC0,GPC1.TPC0`）：仍 `ETpcEdit` / `ResenseBlocked`**

- 载荷确认：`TX: payload fnv1a32=0x16c1113d != pinned image 0x0fe485ba (ga102) - PROVENANCE MISMATCH ... continuing for debug`；`DIE GA102 (die_id=0xb72)`；`PLAN ... resolved_unlock=[0x1,0x1,0,0,0,0,0] ... changed=false`。
- 门与区域读回：**13/13 `ADA_GATE open_bit=true` 全部 `0xffffffff`**（`OPTB_D0/D4/D8/DC/E0/E4/E8/EC/F0/F4` PLM、`FUSECTRL_PLM 0x8200f8`、`FUSEOPT_PLM 0x8200fc`、`FEAT_OVR_PLM 0x823804`）；`PLMSCAN FUSE ... readable=31 plm_candidates=12 badf5040=33 badf1100=0`；`PLMSCAN RESENSE ... readable=37 plm_candidates=0 badf5040=27 badf1100=0`；`RESENSE-REGS SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x00000001 XV2CLK_RETIME_DISABLE(0x821064)=0x00000000`。
- 关键失败读回：`STATUS before=[0x1,0x1,0x0,0x0,0x0,0x3f,0x0] after=[0x1,0x1,0x0,0x0,0x0,0x3f,0x0] active_tpcs=34->34 active_sms=68->68 STAT_GPC before=0x20 after=0x20`；`REGS OPT before/after` 完全一致；`SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x00000001 FUSE_CTRL=0xe0040000 DEBUGCTRL=0x00000000 DSOV=0x00000001`；`SHADOWS restored=0 failed=0 non_overridable_dropped=0 ... EN_SW 0x1 -> 0x1 DSOV=0x1 (forced=false) ... wdata=0x0`。
- 裁决：`TPC-EDIT: CHECK FAILED GA102 experimental: ... heavy-secure clear rejected ... (ResenseBlocked)` → `TX: stock signature restored (TPC-EDIT failure unwind)` → `TX: transaction failed: ETpcEdit - NOT retrying this session` → `FLR: VERIFIED cmd=0x0003 devsta=0x0000 ...` → `TX: emergency FLR readback VERIFIED` → `HANDOFF-OUT ... canary=cleared ...` → 链回 Windows。载荷中 `0x821058=0`、`DSOV=0`、`0x820760/0x820764=0` 等目标直接写没有产生任何拓扑变化。
- 结论：**34→34 TPC / 68→68 SM**，GPC0.TPC0、GPC1.TPC0 仍 `[OFF]`；目标 TPC/SM 回收失败（整轮事务失败回滚，不能视为解锁成功）。

### 系统内验证 / In-OS verification

**标准 rc6 解锁 boot（2026-12-30，同一次 boot 内做 `ssdiag` 与基准测试）：成功**

- 正常进入 Windows 11 26H2；设备/驱动/显示正常（RTX 3080 Display Active: Enabled，驱动 `621.47` LEGACY）；未观察 BSOD/TDR/黑屏。
- 管理员运行 `ssdiag-x86_64-windows-0.9.13.exe` 的关键结果（完整输出的脱敏摘录见附件 `ssdiag-tpc-excerpt.txt`）：

```text
VERDICT [ampere]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000
[PASS] TPC scan: active=34/42 TPC = 68/84 SM (GA102; 7 GPC x 6 TPC x 2 SM)
[PASS] ReBAR: BAR1 base=0x7800000000 aperture=16384 MiB live_idx=14 (0xbc0=0x00000e01 cap_idx=14/14)
QUADRO 0x00823808=0x03900888 ... READOUT_0 0x00823814=0x00000300 (QUADRO)
```

- TPC 矩阵（只读）：`34/42 TPC active = 68/84 SM; 2 fuse/OFF, 0 RECONF, 6 DEF (protected)`；`GPC0.TPC0`、`GPC1.TPC0` 仍为黄色 `[OFF]`，`GPC5` 六个 `[DEF]` 保持受保护；GPU-Z shader 数仍 **8704**，无新增 shader/CUDA 核心。SS/Quadro 成功 ≠ TPC 开核成功。

**两轮 TPC 实验 boot**

- 两轮失败后 loader 都恢复原厂签名、执行 emergency FLR 并链回 Windows，系统均能正常进入 Windows（未挂死/未黑屏卡死，用户侧正常操作）。
- **实验轮后的系统内 `ssdiag` / GPU-Z 复测：未验证（not verified）**——失败回滚后没有另行采集管理员 `ssdiag`。TPC 未改变的直接证据是两轮 EFI 日志的 `STATUS/OPT before/after` 与 `active_tpcs=34->34 active_sms=68->68`；两轮 `HANDOFF-OUT` 中 `canary=cleared`、`ss0=0x88888888 ss1=0x8`（selector 写值）但整轮事务 `ETpcEdit` 失败。标准轮的 `UNLOCKED` 读回与性能数据均来自标准 rc6 boot，不与实验轮混淆。

### 原始证据 / Raw evidence

**附件（均在 issue 中作为附件上传；仅对分区 GUID、MBR/GPT partition signature 脱敏为 `<redacted>` / `<partition-guid-*>`，保留协议 GUID、寄存器/内存地址与全部裁决行；无用户名/主机名/序列号）**

| 附件 | 内容 | 大小 | SHA-256（脱敏后附件） |
| --- | --- | ---: | --- |
| `loader-standard-redacted.log` | 标准 rc6 解锁 boot 完整 loader.log（2026-12-30 16:45:36 +09:00，ESP 自启 `i_know=5`，SS+Quadro 成功） | 72,611 B | `d4196a6fd441ba78b7b796cdc89e256197bb2d0b1bbaeb8e03044116788f1083` |
| `loader-six-write-redacted.log` | 第 1 轮六写 TPC 实验完整 loader.log（2026-12-31 03:16:52 +09:00） | 75,941 B | `62e78e4630c8c693797259b1761f0d0bc5cd332902b5cd070db5526239d13de6` |
| `loader-doors59-redacted.log` | 第 2 轮 59 写 doors59 实验完整 loader.log（2026-12-31 03:30:02 +09:00） | 76,268 B | `52dd9240e56c7d7f1c75929e72d62703b50aac0e3027725fd5ac1dbf8ecb3f38` |
| `ssdiag-tpc-excerpt.txt` | `ssdiag 0.9.13` 系统内摘录：硬件基线、SS/Quadro、TPC 矩阵、VERDICT/CANARY（省略磁盘/RAM 个人清单） | 2,893 B | `643eeb6980608f0aa26d03baba0e7e0537af716861963f225b4f1aef3d6f04af` |

**原始（脱敏前）loader.log SHA-256 与字节数（供归档核对）**

- 标准轮：`77172b2ef714c79dc11e62fe52cdd8f89180cb83f7ae735c1a52d68217e58971`（73,472 B）
- 六写轮：`f557a9342cd8375bd88134ffa5764c390b536ae6add83272864d9d58eaf92e11`（76,845 B）
- 59 写轮：`b9d29afea496c2cb5e8895f3ae5ca784d322ce058b97c0e2b48fcaed778fde07`（77,176 B）

**其他说明**

- 完整原始 `ssdiag > ssdiag.txt` 输出含磁盘 GUID/内存槽位等机器信息，未整份附上；本 issue 是 GA102 TPC 实验负结果，不涉及 ReBAR/Code 12/Code 43，附上覆盖硬件、SS/Quadro、TPC 矩阵与 VERDICT/CANARY 的摘录。若维护者需要完整脱敏版可另行提供。
- 未运行 `tools/collect_compat.py`（本报告不是待分诊的性能/兼容性故障，原始日志与 `ssdiag` 摘录已足够核对本问题）。

**附件链接 / Attachments（GitHub 已上传）**

- [loader-standard-redacted.log](https://github.com/user-attachments/files/37025347/loader-standard-redacted.log)
- [loader-six-write-redacted.log](https://github.com/user-attachments/files/37025346/loader-six-write-redacted.log)
- [loader-doors59-redacted.log](https://github.com/user-attachments/files/37025348/loader-doors59-redacted.log)
- [ssdiag-tpc-excerpt.txt](https://github.com/user-attachments/files/37025345/ssdiag-tpc-excerpt.txt)

### 性能对比 / Performance comparison

**仅标准 rc6 解锁态绝对值；与 `ssdiag` 读回属于同一次标准 rc6 解锁 boot（2026-12-30）。无锁定态同机 A/B（未验证 / not verified）。**

- 环境：NVIDIA 驱动 `621.47`；PyTorch `2.14.1+cu130`（CUDA build 13.0，cuDNN 9.24.0）；环境为工作区隔离 venv，不污染系统 Python。
- 负载：`torch.mm` 方阵乘（cuBLAS），`N=8192`，预分配 `out`；warmup 20 次，计时 100 次，CUDA Event 同步，`torch.cuda.synchronize()`；TFLOPS = 2·N³ / 平均耗时。
- 精度：FP16、BF16 均设置 `allow_fp16_reduced_precision_reduction=False` / `allow_bf16_reduced_precision_reduction=False`（即 FP32 累加）；TF32 为 `float32` 输入 + `allow_tf32=True`；FP32 为 `allow_tf32=False` 的 IEEE SIMT 对照。
- 功耗/温度：原厂 370 W 功耗墙，无 OC/UV；后台每 100 ms 采 `nvidia-smi`。四组 8192³ 均触发 `throttle mask 0x4 (SW Power Cap)`；满载最高温 46.6–49.5 °C，瓶颈是功耗墙不是散热。

| 精度/路径 | 平均耗时 | 实测 TFLOPS | 功耗 avg / max | 最高温度 | 平均 SM 时钟 |
| --- | ---: | ---: | ---: | ---: | ---: |
| FP16（FP32 累加） | 9.666 ms | **113.75** | 365.7 / 366.9 W | 46.6 °C | 1834 MHz |
| BF16（FP32 累加） | 9.535 ms | **115.31** | 364.9 / 366.0 W | 47.3 °C | 1884 MHz |
| TF32 | 19.579 ms | **56.16** | 366.2 / 369.1 W | 47.7 °C | 1822 MHz |
| FP32（IEEE SIMT 对照） | 48.646 ms | 22.60 | 367.3 / 368.9 W | 49.5 °C | 1797 MHz |

- 解读：RTX 3080 10GB 官方 FP16 Tensor 稠密峰值约 119 TFLOPS，出厂半速钳制下该路径约 59.5 TFLOPS；解锁态 FP16/BF16 实测约为半速上限的 1.9×，TF32 也近满速，符合 SS 解锁预期（无锁定基线，仅解锁态绝对值 + 规格对照）。FP32 SIMT 与 GPUPI 等非 Tensor 路径不变是预期。
- **TPC/SM 回收没有性能数据**：两轮实验都未把活动 TPC 从 34 增加，因此没有可测的 shader 增益。

### 限制条件与相关记录 / Limitations and related reports

**未验证 / Limitations**

- 无同机锁定态 A/B：GEMM 仅解锁态绝对值，没有“正常启动（锁定）vs U 盘/ESP 解锁”前后对比；与官方/公开规格的对照不等同于同机 A/B。`ssdiag` 读回与基准测试属于同一次标准 rc6 解锁 boot。
- 两轮实验轮后的系统内 `ssdiag` / GPU-Z 复测未验证；实验轮仅以 EFI 日志的 `STATUS/OPT before→after`、`active_tpcs=34->34 active_sms=68->68` 判断 TPC 未回收。两轮均正常链回 Windows 且未挂死。
- 只测了该单卡、原厂 370 W 功耗墙、无超频/降压、Windows 11 26H2 + 驱动 621.47 LEGACY、Secure Boot OFF、HVCI ON。其他驱动、Linux、笔记本/混合输出、S3/S4、长时间稳定性、其他应用性能均未验证。
- 未运行 `tools/collect_compat.py`；未附完整原始 `ssdiag`（仅附摘录）；完整脱敏日志附件已附。
- 未尝试 GPC5 的 6 个 `[DEF]`（以及其整行 GPC disable），仅针对 GPC0.TPC0 与 GPC1.TPC0 两颗健康 `[OFF]`。

**相关 issue 与本报告新增信息**

- [#169](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/169)（GA102/GA10x resense 诊断汇总）、[#404](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/404)（GA102 `2206` 六写 `ResenseBlocked`；另有 GA104 6/27/59 写全失败与维护者归档总结）、[#421](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/421)（RTX 3080 10GB `2216` 六写 `ResenseBlocked` + 标准 SS/Quadro 成功）、[#368](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/368)（RTX 3080 TPC 专帖；六写/59 写均无法开核）、[#373](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/373)（RTX 3080 Ti FE 标准 Tensor/Quadro 成功与更深入研究）。
- #465 是 HUANANZHI X11D-16D 上 `EARLY: reconnect pass over 456 PciIo handles` 的 boot-workaround（`tx-no-early-reconnect.txt` + `output=ultrafast`），与本机/本问题无关；本机未出现该活锁。
- 本报告新增：ASUS ROG CROSSHAIR VIII DARK HERO（X570）+ Windows 11 26H2 + 驱动 621.47 的独立 GA102 复现；同一张卡同时显式选 `GPC0.TPC0,GPC1.TPC0`（`resolved_unlock=[0x1,0x1,0,...]`）；同一张卡先后完成六写（`fnv 0x03f94c46`）与完全断电冷启后的 59 写 doors59（`fnv 0x16c1113d`）；并附同一张卡标准 rc6 SS+Quadro 解锁成功作为对照（含 8192³ GEMM 绝对值）。
- 请求：请确认 GA102 实验 `tpc_unlock` 当前状态；若如现有证据已封闭（`0x821058`/DSOV 硬件门不可清），建议在 README/兼容性矩阵/rc 说明中明确写“GA102 消费卡 TPC/SM 回收：`ResenseBlocked`，当前无软件路径”，并提醒不要相信声称 34→36 TPC 的第三方脚本（#368 评论区曾出现恶意 PowerShell）。

**English abstract（same report, for non-Chinese readers）**：This report adds an independent negative data point for the GA102 experimental `tpc_unlock` arm on a single-GPU ASUS X570 desktop. The card is an RTX 3080 10GB (`10de:2206`, VBIOS `94.02.42.00.d6`, driver `621.47` LEGACY on Windows 11 26H2). Standard `nv-uefi-unlocker v2.3.0-rc6` Tensor-rate (SS) and Quadro unlock works reliably: in-OS `ssdiag 0.9.13` reports `VERDICT [ampere]: UNLOCKED (override values live)` with `CANARY: intact + SS live`, and 8192³ GEMM reaches 113.75 TFLOPS FP16 / 115.31 TFLOPS BF16 / 56.16 TFLOPS TF32 at the 370 W power limit. However, both official experimental GA102 payloads — the six-write `d2a536b0…` (`fnv1a32=0x03f94c46`) and the 59-write `v67-ga102-pivot-doors59.bin` `ede94c35…` (`fnv1a32=0x16c1113d`) — fail to recover the two healthy plain-OPT `[OFF]` TPCs (`GPC0.TPC0`, `GPC1.TPC0`). `tpc_unlock = GPC0.TPC0,GPC1.TPC0` is parsed correctly and every available PLM gate opens (13/13 `ADA_GATE open_bit=true` with doors59), yet `SECURE_FUSE_RESENSE_DISABLE (0x821058)` stays `1`, `DSOV (0x820084)=1`, `FUSE_CTRL=0xe0040000`, `DEBUGCTRL=0`, and target OPT shadow writes do not land. The loader returns `ResenseBlocked` before any host Row-0/1 re-sense or target write; `active_tpcs=34->34` / `active_sms=68->68` remain at stock (68 SM / 8704 shaders). Both rounds unwind cleanly (`ETpcEdit`, stock signature restored, emergency FLR verified) and chain back to Windows. This matches the existing GA102 boundary reported in #169 / #404 / #421 / #368 / #373 and adds an ASUS ROG Crosshair VIII Dark Hero / Windows 11 26H2 / 621.47 replication. Request: confirm and document that GA102 TPC/SM recovery is blocked by the `0x821058`/DSOV fuse gate with no known software path, so users do not repeat exhausted 6/27/59-write attempts.
