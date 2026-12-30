# Issue #441 — RTX 4060 Laptop（AD107 `10de:28e0`）+ Lenovo Legion / Windows 10 UEFI：rc6 UNLOCKED，FP16/BF16 GEMM +78%/+75%（2026-12-30）

来源：[Issue #441](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/441)（报告者 `runningch-stk`，2026-12-30T08:30:38Z 提交；归档日期 2026-12-30）
附件：`loader.log`、`ssdiag.txt`（已逐字节下载）；正文另存快照。

## 结论先行

- **平台**：NVIDIA GeForce RTX 4060 Laptop GPU，AD107 `10de:28e0`，SUBSYS `3C5117AA`，BDF `01:00.0`，VBIOS `95.07.18.00.e0`，`PMC_BOOT_0=0x197000a1`；Lenovo 82WM（LNVNB161216，BIOS `LPCN27WW` 2023-03-30）+ AMD Ryzen 7 7745HX + 32 GB；Windows 10 22H2 `19045.6466` + 驱动 `621.47`（`32.0.16.2147`，LEGACY，`EnableGpuFirmware` 未设）；Secure Boot OFF、HVCI runtime clear、VBS unverified、ReBAR on（BAR1 8192 MiB）、`EnableRuntimePowerManagement` absent（运行期 D3 允许）。报告者使用 dGPU-only（MUX）模式，内屏/外屏正常。
- **工具/过程**：官方 v2.3.0-rc6 zip（TX build `built Tue 2026-12-29 19:08:06 +08:00`）解压到 FAT32 U 盘；由于 release 包不带 Ada 资产，报告者把构建文件放到 U 盘子目录 `G:\work`，运行 `make-usbroot.ps1 -Family ad102 -OutDir G:\`（从本机 621.47 DriverStore 抽取 `booter_load_ad102.bin` / `fwimage_ad102.bin` / `fwsignature_ad102.bin` / `gsp_boot_ad102.bin` / `gsp_boot_desc_ad102.bin` / `scrubber_ad10x.bin` / `v67-ad102-four-plm.bin` 并做 SHA-256 校验，再复制到 U 盘根）。
  - 注意：这里 `-Family ad102` 是 Ada 家族的资产族名；`10de:28e0` 在 loader 日志中映射为 `asset family 'ad102'`。
  - 报告者记录 `make-usbroot.ps1` 不能在盘根直接运行（`Split-Path $PSScriptRoot -Parent` 在根目录为空），必须放到子目录后执行——这是 maker 的可用性问题记录。
- **EFI 日志关键行（`loader.log` 73,794 B，CRLF）**：
  - `nv-uefi-unlocker v2.3.0-rc6`，TX build，`CONFIRM: no armed marker - Space/Enter/30s confirm semantics`；`CONFIRM: Space pressed`。
  - `TX: device 10de:28e0 -> asset family 'ad102'`；`v67-ad102-four-plm.bin loaded 64000/64000 bytes`，`fnv1a32=0x88990799 matches the pinned image (ad102)`。
  - `WPR2 verified`；`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x11105027 SS1=0x3`；`POST-BOOT: SEC2 MAILBOX0=0x67b00001 WPR2_HI=0x1ffae00`；Ada gates `FEAT_PLM=0xffffffff XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff`。
  - `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`QUADRO 0x823808=0x03900888`（was `0x00100283`）`READOUT_0 0x233→0x300`；`POST-FLR: verified (selectors survive AON)`；`CANARY-SET ... intact`；`POST-GOP ... unlock intact after the console rebuild`；`FINAL: transaction complete...`；`HANDOFF-OUT ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；`CHAIN-BOUNDARY: StartImage enter`。
  - 备注：日志有 `GOP-REORDER: READBACK FAILED - console child at Some(1) of 2 GOP(s); state NOT rolled back`，但 `POST-GOP` 读回正常且 Windows 正常启动；按既有 `GOP-REORDER` 观察项记录。
- **系统内 `ssdiag 0.9.13`（`ssdiag.txt` 47,113 B）**：
  - `CANARY_A/B (loader-written) = 0x0164c0de/0x0165cafe -> intact`
  - `[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000`
  - `TPC die: AD107 (PMC_BOOT_0=0x197000a1; 3 GPC × 4 TPC × 2 SM = 12 TPC / 24 SM full die)`
  - `[PASS] TPC scan: active=12/12 TPC = 24/24 SM (AD107)`（该卡本身是满 die 24 SM，无 TPC 缺口）
  - `[PASS] ReBAR: BAR1 base=0x3ffa00000000 aperture=8192 MiB live_idx=13`
  - `VERDICT [ada]: UNLOCKED (override values live)`；`CANARY: intact + SS live - no reset, nothing rewrote the state after handoff`
  - 驱动 `621.47` 正常加载，无 Code 12/43。
- **报告者性能数据（单卡单次，非定频）**：
  - 8192³ PyTorch 2.14.0+cu130 GEMM，200 iters + `torch.cuda.synchronize()`，报告者称同冷启会话/AC/Performance 模式/dGPU-only：FP16 stock 31.59 → unlocked **56.48 TFLOPS（+78.8%, 1.79×）**；BF16 stock 32.70 → unlocked **57.40 TFLOPS（+75.5%, 1.76×）**。
  - 实际负载 `kukkiri 0.19.9` / `kiyo-ltx-v1.2`，2 min 1080p 29.97 fps，3,763 frames，56 LTX passes：LTX diffusion 739 s（14.2 s/clip）→ 561 s（10.3 s/clip），省 178 s（+31.7%，吞吐 +37.9%）；端到端 877 s（14m37s）→ 694 s（11m34s），省 183 s（20.9%）。

## 判读与限制

1. **样本价值**：补齐 `28e0` 在 Windows 10 22H2 + 621.47 + Lenovo Legion + 8 GiB ReBAR 的 UEFI 成功样本；原附件 `loader.log` 与 `ssdiag.txt` 均在本档，EFI 与系统内读回一致。
2. **报告者声明为 Gemini 辅助排查与撰写**；性能表为报告者自报的单次点值，未附基准原始日志/CSV，未见锁定基线多次重复或功耗/时钟锁定；"stock 与 unlocked 同 cold-boot session"不能理解为同一 boot（解锁需 EFI 重放），应按两次引导/非定频 A/B 解读。
3. **RTD3 / 休眠风险**：`EnableRuntimePowerManagement` absent（运行期 D3 允许），报告者仅在 dGPU-only + 不睡眠场景验证；MSHybrid/本地 ESP 安装/睡眠恢复未验证；易失覆盖仍为每次引导重放。
4. **make-usbroot 盘根路径问题**：在驱动器根目录直接运行时 `Split-Path $PSScriptRoot -Parent` 为空；报告者通过放入 `G:\work` 子目录规避，已记录为 maker 可用性发现。
5. **GOP-REORDER 警告**：日志显示 console child 在 2 个 GOP 的第 2 位且 readback failed / not rolled back，但启动与显示正常；不影响本单 UNLOCKED 判读，作为现场观察保留。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
|---|---|---:|---|
| [`loader.log`](loader.log) | 完整 EFI loader 日志（CRLF，696 行左右） | 73,794 | `4fa134d2bd38d48d49208bde76b68273fa93e859253a27e71590fc7a289fec2e` |
| [`ssdiag.txt`](ssdiag.txt) | 完整 ssdiag 0.9.13 输出（UTF-8） | 47,113 | `60f06cf06668c34167ba59ae3e0f289fbdb0e6d78efce7f5811267808e2cfe0b` |
| [`issue-441-body.md`](issue-441-body.md) | issue 正文快照 | 10,371 | `da4d83968d04fbb7eab81b246e6b42ec6b8f5343e9b0a2b9513e230cb22f3d0d` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — | — |

原始附件：`https://github.com/user-attachments/files/37001172/loader.log`、`https://github.com/user-attachments/files/37001247/ssdiag.txt`。

## 关联

- 同 `28e0`：[D#284](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/284)、[#292](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/292)、[#327](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/327)、[#119](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/119)
- 同卡型 AD107 OVR：#369（4050 Laptop `28e1`）
- GOP-ORDER 警告背景：#228；ReBAR/显示路径：#61、#128
- 维护者回复：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/441#issuecomment-8215983424>
