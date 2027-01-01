## 摘要

- **机器**：机械革命 MECHREVO WUJIE16 Pro（i7-12700H + 64 GB，BIOS Q3ANWJ.16），Windows 11 25H2 26200.10253，显卡驱动 621.47（legacy）。
- **GPU**：NVIDIA GeForce RTX 2050 Laptop 4 GB，`10de:25a9`，SUBSYS `551D1B50`，BDF `01:00.0`，VBIOS `94.07.5e.00.39`，GA107（GA10x）。
- **形态**：**混合输出（Intel Iris Xe + RTX 2050，无 MUX、非独显直连）**。
- **结果**：**v2.2.1 EFI 事务全绿；进入 Windows 后 ssdiag 0.8.24 判 `UNLOCKED (override values live)`、canary intact**。保留条件：只设置了 `EnableRuntimePowerManagement=0`（RTD3 suppressed）；Secure Boot 关闭。
- **性能**：同一引导内做锁定/解锁 A/B（ssdiag 写回选择器模拟锁定，再用 `--reapply` 恢复）：BF16/FP16 最高约 **22.5 TFLOPS**（锁定峰值约 14.2），shape 扫描 1.0–1.9×，TF32 1.43–1.45×，FP32 对照 0.95–0.98× 平。部分大 shape 为 1.0× 属 cuBLAS kernel 选择效应（FAQ 已述），非掉锁。
- **与已有记录的关系**：#554 是同一 `25A9`（Lenovo 21CX，v2.3.0-rc6 因 `tx.ini` 的 `tpc_unlock = all-off` 触发 ETpcEdit，非本形态）；本机为 v2.2.1 默认盘（无 `tx.ini`、仅 `i_know_what_i_am_doing.txt=5`）全链通过。25a9 目前在兼容矩阵只在 GA107 族行列名，本报告补首个 in-OS + 同引导 A/B 数据点。

## 工具版本 / Tool version

- nv-uefi-unlocker **v2.2.1**（release `nv-uefi-unlocker-v2.2.1.zip`；`BOOTX64.EFI` = `BOOTX64.EFI.2.2.1`，SHA-256 `3aa2b2c36b2bcc51af8053718df68d5c696b4e7dcad472bd661d72e83deba976`，656384 bytes，built 2026-12-08 00:24:41 +08:00）
- `ssdiag-x86_64-windows-0.8.24.exe`
- 制盘：kit 内 `make-usbroot.ps1`（badge 模式，GSP 取自本地 DriverStore `32.0.16.2147`；自动识别 family `ga102`），无自定义修改。

## GPU 与平台 / GPU and platform

解锁成功后采集的 `ssdiag --inventory` 块（只读，免管理员）：

```
===== ssdiag inventory v0.8.24 (read-only; no admin, no driver) =====
OS:      Windows 11 25H2 build 26200.10253
CPU:     12th Gen Intel(R) Core(TM) i7-12700H (family 6 model 0x9a stepping 3, 14 cores / 20 threads)
BOARD:   MECHREVO WUJIE16 Pro (board: MECHREVO WUJIE16 Pro)
BIOS:    Q3ANWJ.16 (12/09/2022)
CHASSIS: laptop/portable (SMBIOS chassis type 10)
RAM:     65277 MiB physical, 2 SMBIOS slots
RAM SLOT: Controller0-ChannelA-DIMM0 32768 MiB @ 3200 MT/s (Micron Technology 16ATF4G64HZ-3G2FZ)
RAM SLOT: Controller1-ChannelA-DIMM0 32768 MiB @ 3200 MT/s (Micron Technology MTA16ATF4G64HZ-3G2BZ)
GPU 1: NVIDIA GeForce RTX 2050
GPU 1 PCI: 10de:25a9 SUBSYS 551D1B50 BDF 01:00.0
GPU 1 family: ga10x (Ampere GA103/104/106/107) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 94.07.5e.00.39 (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = 0 (suppressed) - the driver will not park this card; the unlock-retaining shape (#254/#266)
===== end inventory =====
PLATFORM: vulnerable-driver blocklist = ON
PLATFORM: core isolation (HVCI)       = ON
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = OFF
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI may still say 2; fail-closed below)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
USB4: Usb4HostRouter Start = 3 (Manual)
USB4: Usb4DeviceRouter Start = 3 (Manual)
USB4: no USB4 devnodes enumerated
USB4: device-router driver ENABLED - the takeover will reset the tunnel at bind; a cleared canary is expected
```

- **显示**：混合输出，内屏走 Intel Iris Xe（8086:46a6），无 MUX / 非独显直连；外接口归属未验证。
- **启动**：UEFI（loader 日志 `PREFLIGHT: CSM not detected (pure UEFI boot)`）；解锁运行前在 BIOS 关闭 Secure Boot（之后 `UEFISecureBootEnabled=0`）；BitLocker C: Off（FullyDecrypted）；快速启动关（`HiberbootEnabled=0`）；插电（AC）。
- **ReBAR**：BAR1 `current 4096 MiB`（`4G/2G/1G/512M/256M/128M/64M` 可调，size_idx 12）。
- 说明：上面是解锁后的当前状态（SB OFF / RTD3=0）。解锁前一次 `ssdiag --inventory` 时 SB 为 ON、RTD3 absent。

## 操作过程 / Procedure

1. 制盘：运行 kit 的 `make-usbroot.ps1`（`-NoInstallPrompt`），生成 `usbroot\`（`EFI/BOOT/BOOTX64.EFI` + 7 个 ga102 资产：`v67-ga102-four-plm.bin`、`fwimage_ga102.bin`、`fwsignature_ga102.bin`、`booter_load_ga102.bin`、`gsp_boot_ga102.bin`、`gsp_boot_desc_ga102.bin`、`scrubber_ad10x.bin`）。`build_log.txt` 打出 hybrid + runtime D3 警告。
2. U 盘：1 TB USB（disk 2，原 F: 分区）尾缩出 2.9 GiB FAT32 `E:`（标签 `NVUNLOCK`），把 `usbroot\*` 拷到 E: 根。
3. 按 FAQ `#relock-winrtd3`，在该机 NVIDIA 显示适配器注册表键（`...\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000`，DriverDesc=`NVIDIA GeForce RTX 2050`）设 DWORD **`EnableRuntimePowerManagement = 0`**；未改其他项。ssdiag 读回 `RTD3 policy = 0 (suppressed)`。
4. 关闭 Secure Boot 后重启，从固件 BootOrder 的 U 盘项（`Boot0003 desc="UEFI OS"`, `hd(part2,sig1:8d4591...)`, `\EFI\BOOT\BOOTX64.EFI`）引导。
5. 第 1 次引导：在 CONFIRM 屏误按 F8 → `CONFIRM: Special(FUNCTION_8) - ABORT to Windows, NOTHING was unlocked this boot (zero GPU writes)`（零写入，已留档）。
6. 在 U 盘根放 `i_know_what_i_am_doing.txt`（内容 `5`）后重新引导：`CONFIRM: armed mode ... 5s countdown auto-runs, ANY key aborts` → `5s armed countdown elapsed - PROCEED (marker file opted in)`，全程无按键。无 `tx.ini`、无其他 marker。
7. 事务结束后自动链回 Windows Boot Manager。

## EFI 执行结果 / EFI execution result

v2.2.1，target `10de:25a9 @ 0000:01:00.0`（family `ga102`，V67 unlock mode，payload 64000 B）。关键行（完整 `loader.log` 见原始证据）：

```
TX: >4GB staging gate: false (family ga102)
TX: detach+claim ok
SCRUB: SEC2 fired but handoff stuck at 1
TX: scrubber did not complete (ETimeout { tolerated: false }) - proceeding without it (community chain shape)
layout: VGA workspace gated (0xbadf1301) - dGPU was not the console owner; using the FB-top fallback (bit3=0 path, same value as a healthy card)
FWSEC: WPR2 verified
TX: fwsec ok (WPR2 verified)
BOOTER wait_plm: PLM already open at the first verdict read - payload out-ran the verdict (issues #6/#11/#37 race); claim guard vouched closed at entry - success
TX: booter fired
POST-BOOT: FEAT_PLM=0xffffffff SS0=0x27702012 SS1=0x0
POST-BOOT: FACTORY FEAT_READOUT_1=0x00400080
selector read: SS0=0x27702012 expected_unlock=0x88888888
selector write: SS0=0x88888888
selector read: SS1=0x0 expected_unlock=0x8
selector write: SS1=0x8
POST-FLR: GFW halted the cores
POST-FLR selectors: ss0=0x88888888 ss1=0x8 (0 = locked, expected in replay)
POST-FLR: verified (selectors survive AON)
CANARY-PRE: a=0x00000000 b=0x00000000 ctrl_pmc_boot_0=0xb77000a1 (as found before any write)
CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok (armed after the last reset in the chain)
POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe) (read-only, after the console rebuild)
POST-GOP: unlock intact after the console rebuild (FEAT_PLM=0xffffffff = gate handed off open (default since the 2026-11-08 bench))
FINAL: transaction complete, all DMA released, bridge BME restored
HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xbadf5040 ss0=0xbadf5040 ss1=0xbadf5040 readout=0xbadf5040 | tu10x:unlock=false ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
TX: multi-GPU pass complete (1 target(s): 1 attempted, 0 skipped - per-card verdicts above)
CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
```

- 混合输出下 console 归核显：`DETACH: GOP handle ... is not on the target GPU (multi-GPU) - left untouched, its console stays alive`、`layout: VGA workspace gated ... using the FB-top fallback`，交棒正常。
- `scrubber did not complete (ETimeout ...)` 为容忍并继续的形态（日志明确 `proceeding without it (community chain shape)`），之后 FWSEC / WPR2 通过。

## 系统内验证 / In-OS verification

同一引导（01:04 引导 → 01:07 读回），管理员运行 `ssdiag 0.8.24`（`transport: pmxdrv`，`driver service removed`），关键结果：

```
0x823xxx amp/ada/gb  PLM       0x00823804= 0xffffffff (OPEN)
0x823xxx amp/ada/gb  SS0       0x0082381c= 0x88888888 [0* 0* 0* 0* 0* 0* 0* 0*]
0x823xxx amp/ada/gb  SS1       0x00823820= 0x00000008 [0*]
0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00000000 [full speed]
POWER: card PMCSR = D0 (0x0008)
POWER: root port 00:01.0 VEN_8086&DEV_460D PMCSR = D0 (0x0000) -> rail intact (only D3cold of the port runs _OFF)
POWER: RTD3 policy = 0 (suppressed) - the driver will not park this card; the unlock-retaining shape (#254/#266) - EnableRuntimePowerManagement on the adapter driver key
CANARY_A/B (loader-written)  = 0x0164c0de/0x0165cafe -> intact
VERDICT [ampere]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
driver service removed (remove-when-done)
```

- 正常进入 Windows，驱动正常（621.47），无 Code 12/43、无黑屏。
- 性能 A/B 时曾用 `ssdiag --target-offset` 把 SS0/SS1 写回冷态值 `0x27702012/0x0`（读回 `VERDICT NOT_UNLOCKED`、`READOUT_1=0x00400080`），测完用 `ssdiag --reapply` 写回 `0x88888888/0x8`（`reapply: SS0=0x88888888 SS1=0x00000008 -> OK`），再跑完整 ssdiag 仍为 `UNLOCKED`、canary intact、PLM OPEN。
- 附带观察：解锁前 SB=ON 时跑过一次完整 `ssdiag 0.8.24`，`pmxdrv` 也加载成功（`transport: pmxdrv`、末尾 `driver service removed`、`0x823xxx` 为真实读数），与 FAQ 里已有的 SB-ON 加载成功记录一致；正式解锁时已关 SB。

## 原始证据 / Raw evidence

- Gist（完整 `loader.log`、完整 `ssdiag.txt`、`inventory.txt`、`compat-profile.json`、GEMM 原始数据）：https://gist.github.com/bg2019/e727c23a72f4b2e63025532f10372763
- 已按提示用 `python tools/collect_compat.py --log loader.log --log ssdiag.txt --bdf 01:00.0 --redact-local --out compat-profile.json` 生成 `compat-profile.json`（`10de:25a9 ga10x 94.07.5e.00.39`；gpus=1 fields=79 verdicts=16），一并放在 gist。
- 原始日志不含主机名/用户名/序列号（ssdiag inventory 设计如此）；`compat-profile.json` 用了 `--redact-local`。

## 性能对比 / Performance comparison

**条件（同一引导内，未重启）**：

- 环境：Python 3.13.12（Miniforge env），PyTorch 2.16.0+cu135，CUDA 13.5。
- 方法：`torch.matmul`（cuBLAS），输入为固定 seed 的 randn 转目标 dtype（非零、非编译期常量）；CUDA event 逐次计时，`FLOPs = 2N³`。FP16/BF16 关 `allow_*_reduced_precision_reduction`（纯 FP32 累加）；TF32 开 `allow_tf32`；FP32 为 `allow_tf32=False` 的 SIMT 对照。固定表 warmup 5 + iters 20 取中位；shape 扫描 warmup 3 + iters 8。
- 锁定/解锁状态每次测量前后均经 ssdiag 校验。**锁定态不是冷启动基线**，而是同引导内用 `ssdiag --target-offset` 把 SS0/SS1 写回引导早期读到的冷态值（SS0=`0x27702012`、SS1=`0x0`，`READOUT_1=0x00400080`）；测完 `--reapply` 恢复（`0x88888888`/`0x8`，`READOUT_1=0`）。FP32 对照平说明两态功耗/频率条件可比。
- 功耗/频率（负载中 nvidia-smi 采样 8 次）：SM 1620–1732 MHz（max 2100），45.0–48.8 W（power.limit 显示 N/A），P0，SM util 100%，GPU 温度 68–73 °C；接 AC 电源。

**固定尺寸（中位 TFLOPS）**：

| 精度 | N=4096 锁→解 | 倍率 | N=8192 锁→解 | 倍率 |
| --- | --- | ---: | --- | ---: |
| FP16（FP32 acc） | 11.79 → 13.86 | 1.18× | 11.84 → 12.30 | 1.04× |
| BF16（FP32 acc） | 14.23 → 22.32 | **1.57×** | 11.92 → 12.50 | 1.05× |
| TF32（FP32 acc） | 6.90 → 9.86 | 1.43× | 6.85 → 9.95 | 1.45× |
| FP32 SIMT 对照 | 3.39 → 3.32 | 0.98× | 3.45 → 3.36 | 0.97× |

**Shape 扫描（TFLOPS，锁定 → 解锁）**：

| N | FP16 | BF16 |
| ---: | --- | --- |
| 2048 | 11.31 → 17.69（1.56×） | 11.46 → 21.56（**1.88×**） |
| 3072 | 11.67 → 15.75（1.35×） | 14.02 → 22.05（1.57×） |
| 4096 | 12.66 → 13.11（1.04×） | 14.17 → **22.55**（1.59×） |
| 5120 | 11.59 → 12.58（1.09×） | 14.13 → 21.34（1.51×） |
| 6144 | 13.37 → **21.55**（1.61×） | 14.05 → 22.43（1.60×） |
| 7168 | 12.43 → 12.96（1.04×） | 12.45 → 13.40（1.08×） |
| 8192 | 12.09 → 12.26（1.01×） | 12.07 → 12.51（1.04×） |
| 10240 | 12.59 → 12.00（0.95×） | 11.30 → 12.09（1.07×） |

**观察**：

- 解锁态最佳 21.5–22.6 TFLOPS，约为同时钟（~1.65 GHz）16 SM × 1024 FLOP/clk 理论值 27 TFLOPS 的 80–84%；锁定峰值 ~14.2 TFLOPS（≈半速）。笔记本 TGP 在负载中顶到 ~45–49 W，吃掉了部分理论 2×。
- 部分 shape（如 8192/10240、FP16 4096/5120）解锁前后都~12 TFLOPS（1.0×）：与 FAQ"cuBLAS kernel 自动选择按出厂半速硬件校准，解锁后部分 shape 选中次优 kernel（默认与库内最优差 1.2–1.9×）"一致；测量期间 ssdiag 始终 `UNLOCKED`，非回锁。未做逐 shape autotune / CUTLASS 实测。

## 限制条件与相关记录 / Limitations and related reports

- 单机 n = 1。
- 混合输出、无 MUX、内屏在核显上；保持解锁只用了驱动级 `EnableRuntimePowerManagement=0`。**未做不设键的对照轮**，未测 BIOS 隐藏 ACPI D3 开关或 HDMI 欺骗器。
- **未测**：S3/S0ix 睡眠、S4 休眠、长时稳定性/烤机、真实应用负载（仅合成 GEMM；A/B 之外的性能结论未验证）、驱动升级/重装后注册表键与解锁的存活性。
- 性能 A/B 的"锁定态"是同引导内寄存器写回模拟（见上），非冷启动基线；无跨引导 A/B。
- 相关记录：
  - #554（同 `25A9`，Lenovo 21CX，v2.3.0-rc6：`tx.ini` 的 `tpc_unlock = all-off` 触发 `ETpcEdit`，维护者定位为 GA107 TPC-EDIT 不支持，非本机形态）
  - #142（`25ad` RTX 2050 Laptop 首个 GA107 in-OS `UNLOCKED`，初步 FP16 25.13 / BF16 25.33 TFLOPS，无严格锁定 A/B）
  - #383（`25a2` Firebat T5/Clevo，v2.2.1 hybrid + 同引导 A/B）
  - #321 / #266 / #254 / #126（hybrid / MUXless 的 `EnableRuntimePowerManagement=0` 保留实证）
- 本报告新增：`25a9`（RTX 2050 Laptop 4GB）在机械革命 WUJIE16 Pro（Intel 平台、hybrid、无 MUX）上的 v2.2.1 EFI 全绿 + 系统内 `UNLOCKED` + 同引导锁定/解锁 GEMM A/B。

