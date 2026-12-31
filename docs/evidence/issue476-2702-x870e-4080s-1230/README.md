# Issue #476 — RTX 4080 SUPER 16GB（AD103 `10de:2702`）/ ROG STRIX X870E-A GAMING WIFI7 NEO：v2.3.0-rc6 USB TX `UNLOCKED`，FP16 1.94×（2026-12-30）

来源：[Issue #476](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/476)（报告者 `wem43`，2026-12-30T21:28:55Z 提交；归档日期 2026-12-31；无评论）

## 结论先行

- **GPU**：NVIDIA GeForce RTX 4080 SUPER 16GB，AD103 `10de:2702`，SUBSYS `18CC1B4C`，BDF `01:00.0`，REV A1，VBIOS `95.03.44.00.e7`；满 die **40/40 TPC = 80/80 SM**（AD103 7 GPC：6/6/6/4/6/6/6 TPC/GPC），无 TPC cut。
- **平台**：ASUS ROG STRIX X870E-A GAMING WIFI7 NEO（BIOS `1204`，2026-11-22），AMD Ryzen 9 9950X3D，2×32 GiB Acer BL.9BWWR.423 @ 6400 MT/s，Windows 11 26H2 `26300.10253`；驱动 `32.0.16.2147`（621.47，LEGACY，`EnableGpuFirmware` 未设）；`EnableRuntimePowerManagement` absent（驱动默认 RTD3 allowed）；另存在 AMD iGPU `1002:13c0`，单 dGPU 输出；ReBAR 开（BAR1 `16384 MiB`，base `0xf800000000`，`live_idx=14`）。
- **工具**：官方 `v2.3.0-rc6`（banner built `Tue 2026-12-29 19:08:06 +08:00`，TX build）；`ssdiag 0.9.13`；U 盘用 `make-usbroot.ps1 -Family 40 -NoInstallPrompt -NoMarkerPrompt` 生成（ad102 家族 9 文件，约 19.4 MB），payload `v67-ad102-four-plm.bin` 取自本机驱动 621.47 的 GSP 镜像（`nvuu-stick.json` → `fw_source.route=badge`）；**无 `tx.ini`、无 markers，无仓库代码/脚本修改**（rc6 默认设置，含默认开启的 Quadro override）。
- **操作**：复制 `usbroot` 到 32 GB MBR/FAT32 U 盘；根目录写 `chain-target.txt` 与 `chain-target-disk.txt`（ESP GUID `433e3534-88d9-11f0-ab09-a3dc9ada8628`）链回本机 `\EFI\Microsoft\Boot\bootmgfw.efi`；重启进 BIOS 临时关 Secure Boot → F12 一次性选 `UEFI USB Flash Disk` → 版本屏 30 s 内按空格/回车 → 自动链回 Windows（20:56:15 进入）。
- **EFI 结果（`loader.log`，746 行）**：
  - payload `fnv1a32=0x88990799` 与钉版 ad102 金标匹配；`POST-BOOT FEAT_PLM=0xffffffff SS0=0x14212047 SS1=0x2`（factory `READOUT_1=0x00410080`）。
  - selector 写后 `SS0=0x88888888 SS1=0x8`，`POST-FLR selectors`/`QUADRO ovr=0x03900888 readout0=0x00000300` 保持；Quadro 写前 `0x00000283`/`0x00000233`；`POST-GOP` 读回 `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000`、`CANARY=intact(0x0164c0de/0x0165cafe)`、`XVE_PLM=0xffffffff`、`RECONFIG_PLM=0xffffffff`；`FINAL: transaction complete`、桥 BME 恢复；`HANDOFF-OUT ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；chain 找到 pinned `bootmgfw.efi`，`LoadImage`/`StartImage enter`。
- **系统内验证（`ssdiag`）**：
  - **BEFORE**（20:44，上一引导）：`VERDICT [ada]: NOT_UNLOCKED`、canary cleared + SS gone；`SS0=0x14212044`、`SS1=0x2`、`READOUT_1=0x00410080`；Secure Boot ON（原附件显示）。
  - **AFTER**（U 盘解锁 boot）：`VERDICT [ada]: UNLOCKED (override values live)`、`CANARY: intact + SS live`、`SS0=0x88888888`、`SS1=0x00000008`、`READOUT_1=0x00000000 [full speed]`、`QUADRO 0x823808=0x03900888`/`READOUT_0=0x300`、`EN_SW_OVERRIDE=0x1`；`verdict: full die active - 40/40 TPC = 80/80 SM; no TPC cut`；ReBAR `BAR1 16384 MiB` PASS。
  - 解锁后 nvidia-smi：空载 33.01 °C / 19.96 W / 210 MHz / P8；GEMM 后 37.10 °C / 232.15 W / 2775 MHz / P0；功耗上限 320 W（max 450 W）；未改 VBIOS、未改 RTD3。

## 性能 A/B（报告者数据，PyTorch 2.15.0+cu134 / CUDA 13.4）

方法：`torch.matmul` 方阵 GEMM；FP16/BF16 输入 + FP32 累加（关闭 reduced-precision reduction）；TF32 = FP32 输入 + `allow_tf32`；FP32 CUDA 核作对照；5 次预热 + 15 次计时，`torch.cuda.Event` + synchronize 取中位数；D2D 为 1 GiB uint8 buffer（3 预热 + 10 计时）。before 20:44（上一 boot，`NOT_UNLOCKED`）；after 21:00（U 盘解锁启动），21:02 复测一次；同驱动、同 BIOS、同内存设置。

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

21:02 复测：4096³ FP16 183.61 / BF16 184.37 / TF32 92.69 / FP32 34.81 TFLOPS；8192³ FP16 167.28 / BF16 175.43 / TF32 88.04 / FP32 35.11 TFLOPS；D2D 582.3 GB/s（与 21:00 一致，支持可重复性）。

## 限制与归档注记

- **未验证**：二次重启后的重放、S3 睡眠/唤醒、S4 休眠/断电重放、Secure Boot 开启的签名路线（自签 db/shim+MOK）、多卡/混合输出、超频、实际应用耗时（仅合成 GEMM）。
- **Secure Boot 状态变化**：测试期间临时 OFF（测试前 ON）；原始 `ssdiag-before.txt` 自带 `PLATFORM: Secure Boot = ON`，`ssdiag-after.txt` 为 OFF；因此 A/B 除解锁外还伴随 Secure Boot 关闭，但 GEMM 差异与解锁一致，建议后续在 SB ON 自签路线复测。
- **TPC unlock 未尝试**：该卡出厂即 40/40 TPC / 80/80 SM 满 die，无 SM 可回收；收益来自张量 selector 解锁。
- **ssdiag 拓扑提示**：`ssdiag 0.9.13` 原始输出含 `TOPO WARN: GR unit GPC0 TPC_COUNT=4 != STATUS_OPT_TPC_GPC active=6` 与 `GPC3 TPC_COUNT=6 != active=4`，系 AD103 6/6/6/4/6/6/6 非均匀 GPC 的 dense/physical 索引提示；总数 `GR_UNIT_TPC sum=40`、`STATUS active=40/40` 与 die 表一致，报告结论为 full die active。
- **原始编码**：gist 原始 `ssdiag-before.txt`（113,655 B）与 `ssdiag-after.txt`（112,491 B）是 UTF-16LE 文本且开头 4 字节 BOM 被 gist raw 呈现为两个 U+FFFD（`ef bf bd ef bf bd`）；归档保持**服务器返回的原始字节**不变（SHA-256 见清单），README 数值按解码后的 UTF-16LE 正文核对。
- 关联：#204（RTX 4080 SUPER 32GB 改卡，FP16 1.81×）、#53（RTX 4080 16GB，FP16 1.85×/BF16 1.91×）；本条新增零售 16GB 4080 SUPER `18CC1B4C` + X870E/9950X3D/BIOS 1204/Win11 26H2 完整跨启动 A/B + 完整 loader.log/ssdiag。

## 原始证据（gist）

Gist：<https://gist.github.com/wem43/f944ee027f71553b488dacd65d63055f>（原始文件未修改）

| 文件 | 字节 | 行数 | SHA-256 | 说明 |
| --- | ---: | ---: | --- | --- |
| [`issue-476-body.md`](issue-476-body.md) | 10,373 | 132 | `57a0eb1cf850e31266a9815e85937199c1b3b339150dd10b35ae81f3ffc9dc84` | Issue 正文快照 |
| [`loader.log`](loader.log) | 78,796 | 746 | `23824b5d086af6ac673691dd1638e2a4727d2ea750d6cf47a4312ddea5fc7f05` | EFI 完整 loader 日志（v2.3.0-rc6，CRLF） |
| [`ssdiag-before.txt`](ssdiag-before.txt) | 113,655 | 712 | `fb4190bc23b1c9427f07f7be9aaa977c3592ecc9438f32a8dca557794e45a217` | 解锁前全量 ssdiag（0.9.13，UTF-16LE 原始字节） |
| [`ssdiag-after.txt`](ssdiag-after.txt) | 112,491 | 706 | `9bb4bfce09da365d4dffca2dcdb7a70ff380ccdaa911650f234de7e7ef9fa7c6` | 解锁后全量 ssdiag（0.9.13，UTF-16LE 原始字节） |
| `SHA256SUMS.txt` | — | — | — | 归档清单 |
