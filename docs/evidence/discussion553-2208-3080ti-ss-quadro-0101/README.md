# Discussion #553 — RTX 3080 Ti（GA102 `10de:2208`）rc7 内置 FAT32 分区免 U 盘：SS + Quadro 解锁，80/84 SM，FP16·FP32acc ×1.94 / BF16 ×1.98 / TF32 ×1.95（2027-01-01）

来源：[Discussion #553](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/553)（报告者 `Karoko714`，2027-01-01T07:47:07Z 提交；0 条评论，4 个附件 + 1 张正文内表格）

## 结论先行

- **成功报告（EFI 全链 + 同 boot `ssdiag 0.9.14` 双态 + GEMM A/B）**：ASUS ROG STRIX X570-E GAMING（BIOS 5013）/ Ryzen 7 5800X / Windows 11 23H2 `22631.6199` / 驱动 `32.0.16.1692`（616.92，**LEGACY** 模式，`EnableGpuFirmware` 未设）上的 **RTX 3080 Ti 12 GB（GA102 `10de:2208`，SUBSYS `1202:7377`，BDF `0c:00.0`，VBIOS `94.02.71.40.0d`，`PMC_BOOT_0=0xb72000a1`）**。官方 **v2.3.0-rc7**（built 2026-12-30 17:47:17 +08:00）+ ga102 金标 `v67-ga102-four-plm.bin`（64,000 B，SHA-256 `2a0aa1f8…b7e197`，fnv1a32 `0x0fe485ba`）；`make-usbroot.ps1 -Family 30 -NoInstallPrompt` 生成 9 文件 / 27.6 MB。
- **免 U 盘形态**：系统 NVMe 上新建 921 MiB FAT32 数据分区（`J:`，part6），铺入 `\EFI\BOOT\BOOTX64.EFI` 与 8 个资产文件（逐个 SHA-256 核对），无 `tx.ini`（全默认，Quadro override 默认 ON）；BIOS 关 Secure Boot，开机 **F8 一次性选择 `UEFI OS`**，5 s 自动执行后链回 `Boot0000` Windows Boot Manager（未写 NVRAM 持久启动项）。
- **EFI 读回**：`FEAT_PLM 0xffffff8f→0xffffffff`、`SS0 0x23113156→0x88888888`、`SS1 0x7→0x8`、Quadro `0x823808 0x01000083→0x03900888`（`READOUT_0 0x233→0x300`），FLR 后全部存活（`POST-FLR verified`），native-GOP 2560×1440 重建后 `POST-GOP` 仍 intact，`CANARY=intact(0x0164c0de/0x0165cafe)`，WPR2 `0x1ffffe00/0`，最终交棒 `HANDOFF-OUT ss0=0x88888888 ss1=0x8 readout1=0 feat_plm=0xffffffff … dstate=D0`；`SCRUB: SEC2 fired but handoff stuck at 1` 按社区链形态容忍（ETimeout），随后 FWSEC/Booter/selector/FLR 全通。
- **系统内**：解锁前 `ssdiag 0.9.13`（RTD3 absent）为 `NOT_UNLOCKED`：`FEAT_PLM=0xffffff8f`、`SS0=0x03313156`、`SS1=0x7`、`READOUT_1=0x00400080`、canary cleared。先用 `tools/disable-rtd3.ps1` 写 `EnableRuntimePowerManagement=0` 并重启进 EFI；解锁后同 boot `ssdiag 0.9.14`（10 分钟满载后复跑一致）：`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0`、QUADRO `0x03900888`/`READOUT_0 0x300`、canary intact、`VERDICT [ampere]: UNLOCKED (override values live)`；**40/42 TPC = 80/84 SM 未变**（`GPC0.TPC0` 健康 fuse/OFF、`GPC3.TPC5` 受保护 DEF、0 RECONF；未启用/未尝试任何 TPC/GPC 解锁）。
- **性能 A/B（PyTorch 2.14.1+cu130 / cuBLAS 13.0）**：N=16384 中位：FP16·FP32acc **56.63→109.67 TFLOPS（×1.94）**、BF16·FP32acc **56.59→111.84（×1.98）**、TF32 **27.65→53.80（×1.95）**；N=8192 分别 ×1.80 / ×1.93 / ×1.90。全程 370 W 撞功耗墙（throttle `0x4`），解锁后 SM 时钟中位 1905→1665 / 1905→1680 / 1875→1665 MHz，仍获近 2×。
- **限制与不一致**：① A/B 为“解锁引导前的同一 Windows 会话基线 + 解锁引导后同 boot”单轮对比，非严格同 boot 交替，无方差/长稳/S3/S4/游戏；② 正文 TL;DR 称对照 `FP16·FP16acc`/`FP32`/D2D“平”，但其表格数字显示 `FP16·FP16acc` 97.23→110.81（N16384，×1.14）/ 84.18→103.53（N8192，×1.23）、`FP32` 18.53→21.29（×1.15）、D2D 512 MiB 704.2→780.8 / 2 GiB 694.6→647.5 GB/s，**表格对照并不持平**，原因未明，不能当作干净负控；③ 主结论（受限路径 ~1.95× 且时钟下降 ~12%）方向仍与 SS 速率解锁一致；④ 无 PROM hash（`IDENTITY: PROM not measured`）；⑤ 内置 FAT32 分区按 F8 一次性选择，不是 ESP 注入型常驻项；⑥ 写入由 rc7 正式构建执行，非本地改版。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Karoko714` |
| 讨论 | [D#553](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/553)（2027-01-01T07:47:07Z；0 评论；4 个附件） |
| GPU | NVIDIA GeForce RTX 3080 Ti 12 GB，GA102 `10de:2208`，SUBSYS `1202:7377`，REV A1，BDF `0c:00.0`，`PMC_BOOT_0=0xb72000a1`，VBIOS `94.02.71.40.0d`；7 GPC × 6 TPC × 2 SM = 42 TPC / 84 SM 满 die，活跃 40 TPC / 80 SM |
| 平台/系统 | ASUS ROG STRIX X570-E GAMING（BIOS 5013，2024-03-18），Ryzen 7 5800X，32 GB DDR4-3600；Windows 11 23H2 `22631.6199`，驱动 `32.0.16.1692`（616.92，LEGACY），370 W 功耗墙（重载 368–369 W）；解锁引导时 Secure Boot OFF、HVCI ON、vulnerable-driver blocklist ON；PCIe Gen4 x16、ReBAR 16384 MiB（size_idx 14） |
| 工具 | 官方 `nv-uefi-unlocker v2.3.0-rc7`（built 2026-12-30 17:47:17 +08:00），`make-usbroot.ps1 -Family 30 -NoInstallPrompt`；`v67-ga102-four-plm.bin` 64,000 B SHA-256 `2a0aa1f8…b7e197` fnv1a32 `0x0fe485ba`（与钉版匹配）；无 `tx.ini`，默认 Quadro ON |
| 引导 | 内置 NVMe 921 MiB FAT32 数据分区（`J:` part6）+ 9 文件；F8 一次性 `UEFI OS`；5 s armed 自动执行；链回 `Boot0000` Windows Boot Manager |
| 结果 | SS+Quadro 解锁（80/84 SM 不变）；`ssdiag 0.9.14 UNLOCKED` + canary intact；FP16·FP32acc / BF16 / TF32 约 ×1.94–1.98 / ×1.95 |

## 读回与判读

1. **EFI 事务**：`loader.log` 705 行。`SCRUB: SEC2 fired but handoff stuck at 1` → `scrubber did not complete (ETimeout { tolerated: false }) - proceeding without it (community chain shape)`（与 #195/#230 同形，后续 FWSEC `result scratch=0x0 expected_hi16=0` 正常）。`BOOTER wait_plm` 首读 `FEAT_PLM=0xffffff8f`，随后 `PLM flip 0xffffff8f -> 0xffffffff after ~44250us`；Booter/selector/FLR/native-GOP/POST-GOP 全部通过；`FINAL: transaction complete, all DMA released, bridge BME restored`；`CHAIN: LoadImage ok` → `StartImage enter`。`HANDOFF-OUT` 的 `tu10x` 三值为 `0xbadf5040` 属该族不读 TU10x 块的预期，`ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`。
2. **SS 与 Quadro 读回**：Before 0.9.13 `SS0=0x03313156`/`SS1=0x7`/`READOUT_1=0x00400080`，EFI 冷读 `SS0=0x23113156`（与系统内读数的 1 bit 差异符合已知冷读抖动）；解锁写 `0x88888888`/`0x8`，`READOUT_1=0`（full speed），Quadro `0x03900888`/`READOUT_0=0x300`。After 0.9.14 的 `[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000`、`VERDICT [ampere]: UNLOCKED (override values live)`、`CANARY: intact + SS live` 证实交棒后未被复位重写；`RTD3=0` suppressed。
3. **TPC/GPC 未变**：before/after `ssdiag` 均 40/42 TPC = 80/84 SM，`GPC0.TPC0` 为唯一 `[OFF]`（`OPT=0x1` 健康候选面），`GPC3.TPC5` 为 `[DEF]`（`DEFECTIVE=DISABLE_CP=0x20`），0 RECONF；`CAPABILITY` 明确 `SM enabled=80 die-full=84 delta=4`、`SS unlock does not add SMs`。恢复 GPC0.TPC0 属 30 系 GA10x OPT 路径（当前不支持，见 GA10x 文档），本报告未尝试。
4. **A/B 方法与数字**：`bench_gpu.py`：每个用例 1.5 s 大矩阵预热，8 次 warmup + 30 次 CUDA event 取中位；`nvidia-smi` 0.2 s 采样时钟/功耗/throttle。表见正文：
   - N=8192：FP16·FP32acc 54.74→98.27（1.80×）；BF16 53.03→102.24（1.93×）；TF32 27.89→52.88（1.90×）；FP16·FP16acc 84.18→103.53（1.23×）；FP32 18.53→21.29（1.15×）。
   - N=16384：FP16·FP32acc 56.63→109.67（1.94×，best 57.92/111.14）；BF16 56.59→111.84（1.98×，best 114.50）；TF32 27.65→53.80（1.95×，best 55.93）；FP16·FP16acc 97.23→110.81（1.14×）。
   - D2D：512 MiB 704.2→780.8 GB/s；2 GiB 694.6→647.5 GB/s（≈1.0，非严格持平）。正文 TL;DR 所写“对照平”与表内 `FP16·FP16acc`/`FP32` 的 +14~23% 不一致，归档按原表数字保留并标注此矛盾，不能把对照视作干净负控。
   - 时钟/功率（N=16384 中位）：FP16·FP32acc 1905（max 1920）→1665（max 1785）MHz / 369→368 W / throttle 0x4；FP16·FP16acc 1740→1672 / 368→368 W；BF16 1905→1680 / 369→368 W；TF32 1875→1665 / 368→368 W。受限路径在时钟下降约 12% 的情况下仍提升约 1.95×，按钟约 2.2×，与解除半速钳制方向一致；但单轮、基线/解锁跨引导、无重复测量与方差。
5. **完整性限制**：`IDENTITY: PROM not measured`，无 ROM/PROM hash；无锁定态 `loader.log`（仅解锁轮 705 行）；无 S3/S4/长稳/游戏；解锁前 `ssdiag` 为 0.9.13、解锁后为 0.9.14（工具版本不同，读数格式兼容，但非同工具同轮）；`ssdiag-0.9.14-after-bench` 与 `after-unlock` 结论一致，仅运行时遥测/磁盘剩余等字段变化。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`discussion-553-body.md`](discussion-553-body.md) | Discussion #553 正文快照（UTF-8，LF） | 11,884 | `27522eb632ea2c6355982ecd2a1edcbf6dd2e79b3eda39a265b5f0d4c26248ff` |
| [`loader.log`](loader.log) | 报告者附件 `loader.log` 原始字节（CRLF，705 行） | 74,025 | `b20cfaa5145e4dabd6d9824f0d1434e6381188d23f80a558ba142e802efe9a49` |
| [`ssdiag-0.9.13-before-unlock.txt`](ssdiag-0.9.13-before-unlock.txt) | 解锁前只读 `ssdiag 0.9.13` 原始字节（LF，728 行） | 58,629 | `638011d1d15ddbacf8fe2e9026b6d5cd50bb6c1c58f66c38c05a05b2481861f6` |
| [`ssdiag-0.9.14-after-unlock.txt`](ssdiag-0.9.14-after-unlock.txt) | 解锁后同 boot `ssdiag 0.9.14` 原始字节（LF，723 行） | 58,115 | `49e2dc3f7820b7e345930171734afe842e68429ca0bd3269a7640dcdb95e34c0` |
| [`ssdiag-0.9.14-after-bench.txt`](ssdiag-0.9.14-after-bench.txt) | 10 min 满载后复跑 `ssdiag 0.9.14` 原始字节（LF，723 行） | 58,115 | `5e2348d6f93a27fb4f9f24cfbf698c3b78d566eadcb15026ec4bff7c41c578` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/553>
