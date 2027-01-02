# Issue #660 — RTX 3070 Ti GA102（`10de:2207`）+ MSI B550：v2.3.0-rc8 默认 1 写与 42 写 all-AON 金标实机验证，`ecc = sram` / `msix = true` 生效（2027-01-02）

来源：[Issue #660](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/660)（报告者 `manumyx`，2027-01-02T05:19:58Z 创建；截至归档 0 条评论；labels `documentation`, `report`, `ampere`, `desktop`；归档 2027-01-02）。

## 结论先行

- **首个 42 写 all-AON 金标实机实证**：`v2.3.0-rc8` 官方附件 `v67-ga102-aon42.bin`（64,000 B，SHA-256 `136f4a1dc2e52aa314c1ddc99865258c540fae9fdc9faaf281dd2525b14e61ae`，FNV-1a32 `0xeac06958`）在 **ASUS RTX 3070 Ti（GA102-150-A1，`10de:2207`，`SUBSYS 88BC1043`，`PMC_BOOT_0=0xb72000a1`，8 GiB GDDR6X，原生 ReBAR 8 GiB，未改卡）** 上通过完整 UEFI 事务与 Windows 11 24H2 系统内读回验证。归档结论：42 写链实机验证通过、**完全可用**（不再是 `UNPROVEN on silicon`）。
- **平台/系统**：AMD Ryzen 7 5700X + MSI B550 GAMING WIFI（MS-7C56，BIOS U.31 2026-07-17）+ 16 GiB DDR4-3200；Windows 11 24H2 `26100.10251` + NVIDIA `617.14`（`32.0.16.1714`，**LEGACY**，`EnableGpuFirmware` 未设，`EnableRuntimePowerManagement` 不存在）；单桌面 dGPU `2b:00.0`（根端口 `00:03.1 1022:1483`）直连显示；纯 UEFI、CSM off、**Secure Boot ON（Route A：本机 RSA-3072 证书追加进 MSI db，PK/KEK 未动；本地签名 `BOOTX64.EFI`，image-sha256 保持 `4d6e5d86…0e20f`）**、BitLocker off、HVCI off、native ReBAR ON（BAR1 8192 MiB，`live_idx=13`，`cap_idx=13/13`）；F11 一次性启动 FAT32 U 盘，手工 30 s 确认键。
- **两次独立冷启动（同一 U 盘，`make-usbroot.ps1 -Family 30 -NoInstallPrompt`，本地 DriverStore 617.14 GSP `fwimage_ga102.bin` BADGE，Route A 签名）**：
  1. **Run 1（默认 1 写金标）**：原版 `v67-ga102-four-plm.bin`（SHA-256 `2a0aa1f8…`），无 `tx.ini`（默认 Tensor SS + Quadro ON）。`loader.log` 668 行；`PLM flip 0xffffff8f -> 0xffffffff`（约 35.25 ms）、`SS0 0x12630001 -> 0x88888888`、`SS1 0x00000002 -> 0x8`、`QUADRO 0x01100182 -> 0x03900888`（`READOUT_0 0x233 -> 0x300`）、`POST-FLR`/`POST-GOP` 验证、`READOUT_1=0`、`CANARY=intact`、`FINAL: transaction complete`。
  2. **Run 2（42 写 all-AON + MSI-X + SRAM ECC）**：冷断电后替换为 `v67-ga102-aon42.bin`，`tx.ini` 仅加 `msix = true`、`ecc = sram`；`loader.log` 675 行。日志确认 `payload fnv1a32=0xeac06958 matches the pinned image`、`PLM flip 0xffffff8f -> 0xffffffff`（约 35.4 ms）、`CPUCTL=0x00000010`（SEC2 干净 HALT）、`WITNESS 0x1480=0xc0de7778`（证明 PR #479 写尾清理与 **42 写全部在硅上执行**）、`POST-FLR`/`POST-GOP` ECC 与 MSI-X 全绿、`HANDOFF-OUT` 读回正常、`FINAL: transaction complete`，最终自动链回 `\EFI\Microsoft\Boot\bootmgfw.efi`。
- **系统内结果**：两次均正常进 Windows、显示正常、`Confirm-SecureBootUEFI = True`、无 Code 12/43；Run 2 核心解锁、ECC、MSI-X 状态在 `nvlddmkm` 初始化后保持，`ssdiag 0.9.16 --raw-io` 零写读回与 EFI 阶段一致。

## 42 写金标与新功能逐项状态（重点）

| 项目 / 臂 | 本次 #660 状态 | 证据与备注 |
| --- | --- | --- |
| **42 写 all-AON 金标本体** | **PASS（42 写全部执行）** | `fnv1a32=0xeac06958` 匹配钉住镜像；`WITNESS 0x1480=0xc0de7778` 落地；SEC2 `CPUCTL=0x00000010` 干净 HALT；`PLM`、`SS0/SS1`、`QUADRO`、`FEAT` 均在 EFI 与 Windows 双阶段读回 |
| 42 写读回审计 | **40/42 精确达到目标；2 项 silicon notes** | 见下节“42 写 AON PLM 读回审计”；报告称 42 写全部执行，2 项备注不构成失败 |
| **`ecc = sram`** | **PASS — 待机 P8 正常** | EFI `POST-FLR ECC [sram]: OK` / `POST-GOP` 通过；Windows 内 `ECC0=0x00989999`、`ECC1=0x00fffeff`、`ECC2=0x0000000f`、`READOUT_0=0xed8ef300`（`dram_b16=0`）、`READOUT_2=0x0000000e`、`LMR=0x00000208`、`FBPA_CS=0x00000800`、`FBHUB=0x001effff`；**`nvidia-smi` 待机 `P8, 29.31 W, 210 MHz / 405 MHz, 8192 MiB, Idle = Active`**（0 MiB VRAM 损失，无 `P0` 待机锁频/锁功耗）；未测 `ecc = full` |
| **`msix = true`** | **PASS（Windows 内 6 向量生效）** | EFI `POST-FLR MSIX: OK misc1=0x20360500->0x00360500 cap_vndr=0x01140009->0x0114c809 cap_msix=0x00050011 (vecs=6)`；`POST-GOP` `misc1=0x00360500 (b29=0) cap_vndr=0x0114c809 (linked=true) cap_msix=0x00050011 (vecs=6)`；Windows 内 `0x880b4=0x0114c809`、`0x880c8=0x80050011`（**bit31 MSI-X Enable=1 由 `nvlddmkm` 置位**）、`0x8841c=0x00b60500`（b29=0） |
| `ecc = full` | **未测试** | issue 明确列为 not verified |
| `rebar_cap` | **未测试** | 本机 native ReBAR 已开（BAR1 8 GiB），未配置 `rebar_cap` 臂 |
| `sriov` | **未测试** | issue 明确列为 not verified |
| `row-remap` PLM 门（`0x823b00`） | **门已打开（读回备注）** | Windows 读回 `0x00004bff`（stock `0x00004b8f`：PL0..PL3 write bits `[7:4]` 打开为 `0xf`，固定 `SOURCE_ENABLE` 高掩码 `0x4b` 保留）；未写/未验证 row-remap 功能值 |
| `XP3G_PHY` 门（`0x8e1dc`） | **Windows 读回保持 closed（silicon note）** | `0x8e1dc=0xffffff8f`，其余 15/16 `0x8e1b0..ec` 为 `0xffffffff`；记录为待观察备注，未见功能异常 |
| S3/S4、长稳、OpenGL Quadro A/B | **未测试** | issue 明确列为 not verified |

### 42 写 AON PLM 读回审计（Windows 11 `ssdiag 0.9.16 --raw-io`，Run 2 同次启动）

- 报告口径：**40/42 exact `0xffffffff`/目标**，2 项 silicon notes（上表 `0x823b00` 与 `0x08e1dc`）。
- 读回为 `0xffffffff` 的门（按 issue 列表）：
  - `0x823800`、`0x823804`、`0x88ab4`、`0x88ed0`；
  - `0x88fe4..0x88ff8`（6/6）；
  - `0x8e1b0..0x8e1d8`（11/11，除 `0x8e1dc` 另列）；
  - `0x8e1e0..0x8e1ec`（4/4）；
  - `0x137c94/cd4/f34/f3c/f58/f68/f7c/f80`（8/8）；
  - `0x13affc`、`0x136ff0`、`0x00e5c4`。
- 其余关键值读回（同次 `--raw-io`）：
  - `0x823808=0x03900888`（Quadro）、`0x82380c=0x00989999`、`0x823810=0x00fffeff`、`0x823814=0xed8ef300`、`0x823818=0x00000000`、`0x82381c=0x88888888`（SS0）、`0x823820=0x00000008`（SS1）、`0x823824=0x00000001`、`0x823828=0x0000000e`、`0x82382c=0x0000000f`；
  - `0x1480=0x0164c0de`、`0x1484=0x0165cafe`（canary intact）、`0x823b00=0x00004bff`（Note 1）。
  - MSI-X 相关：`0x880b4=0x0114c809`、`0x880c8=0x80050011`、`0x8841c=0x00b60500`。
  - `0x8e1dc=0xffffff8f`（Note 2，XP3G_PHY closed）。

## EFI / 系统侧关键证据摘录

Run 2 `loader.log` 关键行（报告摘录，分区 GUID/本地标识已省略）：

```text
[  6330ms] INFO : loader: TX: payload fnv1a32=0xeac06958 matches the pinned image (ga102 aon-all optional 42-write; sha256 136f4a1d...; UNPROVEN pending silicon readback)
[ 12767ms] INFO : loader::tx_booter: BOOTER wait_plm: PLM flip 0xffffff8f -> 0xffffffff after ~35400us
[ 12772ms] INFO : loader::tx_booter: BOOTER forensic: CPUCTL=0x00000010 MAILBOX0=0xd86e6000 EXCI=0x00900100 TRANSCFG=0x00000114
[ 12800ms] INFO : loader::tx_booter: POST-BOOT: WITNESS 0x1480=0xc0de7778
[ 13380ms] INFO : loader::tx: POST-FLR ECC [sram]: OK ecc0=0x00989999 ecc1=0x00fffeff ecc2=0x0000000f readout0=0xed8ef300 (dram_b16=0) readout2=0x0000000e LMR=0x00000208 FBPA_CS=0x00000800 FBHUB=0x001effff
[ 13397ms] INFO : loader::tx: POST-FLR MSIX: OK misc1=0x20360500->0x00360500 cap_vndr=0x01140009->0x0114c809 cap_msix=0x00050011 (vecs=6)
[ 14134ms] INFO : loader::tx: POST-GOP: ECC plm0=0xffffffff ecc0=0x00989999 ecc1=0x00fffeff ecc2=0x0000000f readout0=0xed8ef300 (dram_b16=0) readout2=0x0000000e LMR=0x00000208 FBPA_CS=0x00000800 FBHUB=0x001effff
[ 14162ms] INFO : loader::tx: POST-GOP: MSIX misc1=0x00360500 (b29=0) cap_vndr=0x0114c809 (linked=true) cap_msix=0x00050011 (vecs=6)
[ 14228ms] INFO : loader::tx: HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0
```

> 注：日志行中 `UNPROVEN pending silicon readback` 是 rc8 二进制内的静态提示串；本次 #660 正是该行提示所等待的硅上读回验证，后续 release note 已改为实机验证通过。归档保留原始日志文字不改。

Windows 11 `ssdiag 0.9.16 --raw-io` Run 2 核心读回（报告摘录）：

```text
0x1480=0x0164c0de  0x1484=0x0165cafe  0x00e5c4=0xffffffff
0x880b4=0x0114c809 0x880c8=0x80050011 0x8841c=0x00b60500
0x88ab4=0xffffffff 0x88ed0=0xffffffff 0x88fe4..ff8=0xffffffff (6/6)
0x8e1b0..d8=0xffffffff (11/11) 0x8e1dc=0xffffff8f 0x8e1e0..ec=0xffffffff (4/4)
0x136ff0=0xffffffff 0x137c94/cd4/f34/f3c/f58/f68/f7c/f80=0xffffffff (8/8) 0x13affc=0xffffffff
0x823800=0xffffffff 0x823804=0xffffffff 0x823808=0x03900888
0x82380c=0x00989999 0x823810=0x00fffeff 0x823814=0xed8ef300
0x823818=0x00000000 0x82381c=0x88888888 0x823820=0x00000008
0x823824=0x00000001 0x823828=0x0000000e 0x82382c=0x0000000f
0x823b00=0x00004bff
```

## 性能数据（报告提供，解锁态微基准，非锁频/无 stock baseline）

同一启动内通过 `nvcuda.dll` 运行 PTX `sm_86` `mma.sync.aligned` 微基准（48 SM × 8 blocks × 256 threads，40k iters × 8 unrolled MMAs，CUDA event timing，5 次中位数；自由频率约 1935 MHz，366 W 上限，约 48–53 °C）。仅解锁态测量，未在同脚本跑锁态 baseline：

| 指标 | Run 1（默认 1 写） | Run 2（42 写 + `ecc=sram` + `msix=true`） |
| --- | ---: | ---: |
| FP16·FP32acc | 91.68 TFLOPS（max 93.75） | 85.54 TFLOPS（max 93.99） |
| BF16·FP32acc | 93.15 TFLOPS（max 93.57） | 93.83 TFLOPS（max 94.37） |
| TF32·FP32acc | 45.97 TFLOPS（max 46.86） | 46.64 TFLOPS（max 47.22） |
| FP16·FP16acc（满速对照） | 92.74 TFLOPS | 93.61 TFLOPS |
| FP32 SIMT（对照） | 21.63 TFLOPS | 21.77 TFLOPS |
| FP16→FP32acc / FP16acc 比 | 0.989× | — |

- 报告说明 FP16·FP32acc 的 Run 1 比值 **0.989×** 达到满速对照，与锁态约 0.50× 形成对比；Run 2 FP16·FP32acc 单次均值较低但 max 93.99，未作进一步归因。单轮样本、非锁频，绝对值不作频率/功耗结论。

## 限制条件与未验证项

- 单卡单机（RTX 3070 Ti GA102 `10de:2207`）；Run 1/Run 2 各一次冷启动；同一脚本无 stock locked baseline。
- 未测试：`ecc = full`、`sriov`、`rebar_cap`、S3/S4 休眠恢复、长时间稳定性/soak、OpenGL Quadro A/B；`row-remap`/`XP3G_PHY` 仅有门读回备注，未验证功能值。
- 42 写审计口径为报告者按 Windows `--raw-io` 输出人工汇总的 40/42 exact + 2 silicon notes；`0x8e1dc` 保持 closed 的原因未在 issue 中分析，按原始观察保留，不外推为所有 GA102 卡的必然行为。
- Secure Boot Route A 为本机自签证书（MSI db 追加，PK/KEK 未动）；`BOOTX64.EFI` 经本地重签，PE image-sha256 未变，非官方签名构建。
- 原始日志/完整 ssdiag 输出未作为独立附件上传；本目录归档 issue 正文全文（含其摘录的日志与读回值）。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-660-body.md` | 10,739 | Issue #660 完整正文（中英双语、原始日志与读回摘录、性能数据、限制） |
| `README.md` | — | 本文件（结论先行 + 42 写新功能逐项状态 + 文件清单 + 限制） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

## 关联

- 40 系 / GA102 42 写金标：`docs/tx-ini{,.en}.md`、`docs/falcgen-manual.md`、`docs/research/ga102-ecc-xve-aon-report.md`、`release/RELEASE-NOTES-2.3.0-rc8*.md`（2027-01-02 已按 #660 标记实机验证）。
- 相关 issue：#169（同卡只读 TPC floorsweep/Ampere barrier baseline）、#444（ECC/MSI-X/AON census）、#479（GA102 写尾 SE mutex 3 cleanup / 42 写金标来源）。
- 兼容性矩阵/社区报告：`docs/compatibility{,.en}.md`、`docs/community-reports{,.en}.md`。
