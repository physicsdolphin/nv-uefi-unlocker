### 工具版本 / Tool version

- **nv-uefi-unlocker v2.3.0-rc6**（release zip；loader banner 显示 `built Tue 2026-12-29 19:08:06 +08:00`，TX build，`transaction: claim->gfw->fwsec->booter->selectors->flr`）
- **ssdiag 0.9.13**（同一 release）
- U 盘布局用 release 自带 `make-usbroot.ps1 -Family 40 -NoInstallPrompt -NoMarkerPrompt` 生成（ad102 家族，9 个文件约 19.4 MB）；payload 取自本机已装驱动 `32.0.16.2147`（2026-11-28）的 GSP 镜像（`nvuu-stick.json` → `fw_source.route = badge`）
- **仓库代码/脚本未做任何修改**，没有 `tx.ini`（`markers: []`，rc6 默认设置，包括默认开启的 Quadro feature override）

### GPU 与平台 / GPU and platform

- **GPU**：NVIDIA GeForce RTX 4080 SUPER 16 GB，`10de:2702`，SUBSYS `18CC1B4C`，BDF `01:00.0`；AD103 满 die：**40/40 TPC = 80/80 SM**（`verdict: full die active - 40/40 TPC = 80/80 SM; no TPC cut`）
- VBIOS `95.03.44.00.e7`；驱动 `32.0.16.2147`（621.47，2026-11-28）；`EnableGpuFirmware` 未设置（LEGACY 模式）；RTD3 `EnableRuntimePowerManagement` absent（驱动默认 runtime D3 allowed）
- **平台**：ASUS ROG STRIX X870E-A GAMING WIFI7 NEO（BIOS 1204，2026-11-22），AMD Ryzen 9 9950X3D，2× 32 GB Acer BL.9BWWR.423 @ 6400 MT/s，Windows 11 26H2 build 26300.10253，桌面平台，单 dGPU 输出（另存在 AMD iGPU `1002:13c0`）
- 测试期间 **Secure Boot = OFF**（测试前为 ON）；HVCI = ON；VBS unverified；Secure Launch not provisioned；ReBAR 开（BAR1 = 16384 MiB）

<details>
<summary>ssdiag inventory（节选）</summary>

```
OS:      Windows 11 26H2 build 26300.10253
CPU:     AMD Ryzen 9 9950X3D 16-Core Processor           (family 26 model 0x44 stepping 0, 16 cores / 32 threads)
BOARD:   ASUS System Product Name (board: ASUSTeK COMPUTER INC. ROG STRIX X870E-A GAMING WIFI7 NEO)
BIOS:    1204 (11/22/2026)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 62566 MiB physical, 4 SMBIOS slots
RAM SLOT: DIMM 1 32768 MiB @ 6400 MT/s (Acer BL.9BWWR.423)
RAM SLOT: DIMM 1 32768 MiB @ 6400 MT/s (Acer BL.9BWWR.423)
GPU 1: NVIDIA GeForce RTX 4080 SUPER
GPU 1 PCI: 10de:2702 SUBSYS 18CC1B4C BDF 01:00.0
GPU 1 family: ad10x (Ada) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 95.03.44.00.e7 (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
PLATFORM: core isolation (HVCI)       = ON
PLATFORM: Secure Boot                 = OFF
PLATFORM-REBAR: GPU 01:00.0 usable FB 16376 MiB (FB_SIZE_MIB 0x00003ff8) needs_rebar=no (live BAR1 16384 MiB vs usable FB 16376 MiB; target pair 14/8 = 16384 MiB)
```

</details>

### 操作过程 / Procedure

1. 在 rc6 目录运行 `.\make-usbroot.ps1 -Family 40 -NoInstallPrompt -NoMarkerPrompt` → 生成 `usbroot/`（ad102 家族 payload，9 个文件约 19.4 MB：`fwimage_ad102.bin` 18,243,584 B、`EFI\BOOT\BOOTX64.EFI`、`v67-ad102-four-plm.bin`、`booter_load_ad102.bin`、`gsp_boot_ad102.bin`、`scrubber_ad10x.bin`、`fwsignature_ad102.bin`、`gsp_boot_desc_ad102.bin`、`nvuu-stick.json`）。
2. 把 `usbroot` 内容复制到 U 盘根目录（32 GB、MBR/FAT32，盘符 `L:\`）；写入 `chain-target.txt`（`\EFI\Microsoft\Boot\bootmgfw.efi`）与 `chain-target-disk.txt`（本机系统 ESP 分区 GUID `433e3534-88d9-11f0-ab09-a3dc9ada8628`），把链路钉回本机 Windows Boot Manager。
3. 重启 → BIOS 中临时关闭 Secure Boot → F12 一次性启动菜单选 `UEFI USB Flash Disk` → 版本屏 30 秒内按**空格/回车** → 自动链回 Windows。
4. 2026-12-29 20:56:15 进入 Windows。**只验证了这一次从 U 盘的成功启动**；没有测试二次重启重放、S3 睡眠/唤醒、S4 休眠或断电后的重放。
5. 进系统后以管理员运行 `ssdiag`（0.9.13），并用 PyTorch GEMM 做解锁前后对比（见性能节）。

### EFI 执行结果 / EFI execution result

`loader.log`（746 行，全文见原始证据）关键行：

```
INFO : loader::banner:  nv-uefi-unlocker v2.3.0-rc6 (built Tue 2026-12-29 19:08:06 +08:00)
INFO : loader::banner:  ** TX BUILD: CONTAINS GPU-WRITE PATHS **
INFO : loader::banner:  transaction: claim->gfw->fwsec->booter->selectors->flr
INFO : loader: TX: V67 present - unlock mode (family-specific write chain), payload 64000 bytes fnv1a32=0x88990799
INFO : loader::tx_booter: POST-BOOT: FEAT_PLM=0xffffffff SS0=0x14212047 SS1=0x2
INFO : loader::tx_booter: selector write: SS0=0x88888888
INFO : loader::tx_booter: selector write: SS1=0x8
INFO : loader::tx_booter: POST-FLR selectors: ss0=0x88888888 ss1=0x8 (0 = locked, expected in replay)
INFO : loader::tx_booter: POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe) (read-only, after the console rebuild)
INFO : loader::tx_booter: POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff (gates intact after GOP reconnect)
INFO : loader::tx: FINAL: transaction complete, all DMA released, bridge BME restored
INFO : loader::tx: HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xbadf5040 ss0=0xbadf5040 ss1=0xbadf5040 readout=0xbadf5040 | tu10x:unlock=false ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
INFO : loader::chainload: CHAIN: pinned loader found on Handle(0x3edfcf98) (vol=hd(part2,sig433e3534-88d9-11f0-ab09-a3dc9ada8628)): \EFI\Microsoft\Boot\bootmgfw.efi
INFO : loader::chainload: CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
INFO : loader::chainload: CHAIN-BOUNDARY: StartImage enter - control passes to the OS loader
```

### 系统内验证 / In-OS verification

Windows 20:56:15 正常启动，显示正常。

解锁前（20:44，同驱动/同 BIOS，管理员 ssdiag 0.9.13）：

```
VERDICT [ada]: NOT_UNLOCKED
CANARY: cleared + SS gone - a reset hit this boot after the EFI handoff (expected anonymous relock)
CANARY_A/B (loader-written)  = 0x00000000/0x00000000 -> cleared
```

解锁后（管理员 ssdiag 0.9.13）：

```
VERDICT [ada]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
CANARY_A/B (loader-written)  = 0x0164c0de/0x0165cafe -> intact
 0x823xxx amp/ada/gb  SS0       0x0082381c= 0x88888888
 0x823xxx amp/ada/gb  SS1       0x00823820= 0x00000008
 0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00000000 [full speed]
    topology: AD103: 7 GPC (6/6/6/4/6/6/6 TPC/GPC) x 2 SM = 40 TPC / 80 SM full die (die table)
```

- 解锁后 nvidia-smi：空载 33.01 ℃ / 19.96 W / 210 MHz / P8；GEMM 跑完 37.10 ℃、232.15 W、2775 MHz、P0；功耗上限 320 W（max 450 W）。
- 完整 `ssdiag-after.txt` 见原始证据；含 `verdict: full die active - 40/40 TPC = 80/80 SM; no TPC cut`。RTD3 设置未改动。

### 原始证据 / Raw evidence

公开 gist（原始文件，未修改）：https://gist.github.com/wem43/f944ee027f71553b488dacd65d63055f

- `loader.log`（EFI 端）：https://gist.githubusercontent.com/wem43/f944ee027f71553b488dacd65d63055f/raw/780e330b0feb2eb5997c68e49bbd7ebb58930155/loader.log
- `ssdiag-before.txt`（解锁前，管理员全量）：https://gist.githubusercontent.com/wem43/f944ee027f71553b488dacd65d63055f/raw/4b139a62fa785a03b672b591ab02590d299a076b/ssdiag-before.txt
- `ssdiag-after.txt`（解锁后，管理员全量）：https://gist.githubusercontent.com/wem43/f944ee027f71553b488dacd65d63055f/raw/0d96c53962cafc162ba06d00f49d042303675eff/ssdiag-after.txt

### 性能对比 / Performance comparison

- 环境：PyTorch 2.15.0+cu134（CUDA 13.4），`torch.matmul` 方阵 GEMM；FP16/BF16 输入 + FP32 累加（关闭 reduced-precision reduction）；TF32 项 = FP32 输入 + `allow_tf32`；FP32 CUDA 核项作对照。
- 测法：5 次预热 + 15 次计时，每次 `torch.cuda.Event` + `torch.cuda.synchronize()`，取中位数；n = 4096 与 8192。D2D 拷贝 1 GiB uint8 buffer，3 次预热 + 10 次计时。
- before 于 2026-12-29 20:44（上一次启动，ssdiag = NOT_UNLOCKED）；after 于 21:00（U 盘解锁启动）；21:02 复测一次结果一致。前后同驱动、同 BIOS、同内存设置。

| 负载 | 解锁前 | 解锁后（21:00） | 倍率 |
|---|---:|---:|---:|
| GEMM 4096³ FP16（FP32 acc） | 95.08 TFLOPS | 184.68 TFLOPS | 1.94× |
| GEMM 4096³ BF16（FP32 acc） | 95.12 TFLOPS | 184.37 TFLOPS | 1.94× |
| GEMM 4096³ TF32（FP32 输入） | 47.78 TFLOPS | 92.82 TFLOPS | 1.94× |
| GEMM 4096³ FP32（CUDA 核，对照） | 36.41 TFLOPS | 34.88 TFLOPS | 0.96×（波动） |
| GEMM 8192³ FP16（FP32 acc） | 104.38 TFLOPS | 168.48 TFLOPS | 1.61× |
| GEMM 8192³ BF16（FP32 acc） | 105.00 TFLOPS | 176.78 TFLOPS | 1.68× |
| GEMM 8192³ TF32（FP32 输入） | 51.11 TFLOPS | 88.19 TFLOPS | 1.73× |
| GEMM 8192³ FP32（CUDA 核，对照） | 34.08 TFLOPS | 35.02 TFLOPS | 1.03×（波动） |
| D2D copy 1 GiB | 558.9 GB/s | 614.4 GB/s | 1.10×（应在噪声内） |

21:02 复测：4096³ FP16 183.61 / BF16 184.37 / TF32 92.69 / FP32 34.81 TFLOPS；8192³ FP16 167.28 / BF16 175.43 / TF32 88.04 / FP32 35.11 TFLOPS；D2D 582.3 GB/s。

### 限制条件与相关记录 / Limitations and related reports

- **未验证**：二次重启后的重放；S3 睡眠/唤醒（FAQ 提到 S3 可能回锁）；S4 休眠/完全断电后的重放；Secure Boot 开启时的签名路线（自签 db/shim+MOK）；多卡/混合输出；超频；实际应用耗时（本次只有合成 GEMM）。
- 测试时 **Secure Boot 临时关闭**（测试前为 ON）；HVCI ON；未改 VBIOS、未改 RTD3 设置。
- 内存 6400 MT/s；BIOS 1204；驱动 621.47。
- TPC unlock 未尝试：该卡出厂即 40/40 TPC / 80/80 SM 满 die，没有可回收的 SM；本次收益来自张量 selector 解锁。
- 相关：#204（RTX 4080 SUPER 32 GB 改卡，同 `10de:2702`，UNLOCKED，FP16 1.81×）；#53（RTX 4080 16 GB，FP16 1.85×、BF16 1.91×）；README 社区反馈 S24（4080 SUPER 自述约 1.85×，无应用耗时）。
- **本报告新增**：零售 16 GB RTX 4080 SUPER（SUBSYS 18CC1B4C）在 ASUS ROG STRIX X870E-A GAMING WIFI7 NEO / 9950X3D / BIOS 1204 / Windows 11 26H2 / 驱动 621.47 上，v2.3.0-rc6 + ssdiag 0.9.13 的跨启动完整 A/B（FP16/BF16/TF32，含 FP32、D2D 对照），并附完整 loader.log 与解锁前后 ssdiag。

