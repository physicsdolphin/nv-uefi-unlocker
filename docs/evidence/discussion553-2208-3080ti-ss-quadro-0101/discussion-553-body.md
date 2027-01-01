
## 结论（TL;DR）

- 机器：RTX 3080 Ti 12 GB（`10de:2208`，GA102，80/84 SM），Ryzen 7 5800X + ASUS ROG STRIX X570-E GAMING（BIOS 5013），Win11 23H2 22631.6199，驱动 616.92（`32.0.16.1692`，LEGACY 模式，`EnableGpuFirmware` 未设）。
- 官方 **v2.3.0-rc7** TX 构建 + `make-usbroot.ps1 -Family 30` 生成的 ga102 金标 `v67-ga102-four-plm.bin`（SHA-256 `2a0aa1f86d0b6afff5214d641d87d46dc98ef06ed908ff05d0ddbad5ffb7e197`，fnv1a32 `0x0fe485ba`）。
- 引导方式：**免 U 盘** —— 系统 NVMe 上的 921 MiB FAT32 数据分区，固件 F8 → `UEFI OS` 一次性启动，5 s 自动执行，完成后自动链回 `Windows Boot Manager`。
- EFI：0 条 ERROR / WARN / REFUSED（仅 scrubber `ETimeout` 按社区链形态容忍，见下）；`FEAT_PLM 0xffffff8f → 0xffffffff`、`SS0 0x23113156 → 0x88888888`、`SS1 0x7 → 0x8`、Quadro `0x823808 0x01000083 → 0x03900888`（READOUT_0 `0x233 → 0x300`），FLR 后全部存活，交棒前 canary intact。
- 同 boot 系统内 **`ssdiag 0.9.14`：`VERDICT [ampere]: UNLOCKED (override values live)`**，canary intact，`EnableRuntimePowerManagement = 0`（RTD3 suppressed）。
- 同脚本 GEMM A/B（PyTorch 2.14.1+cu130）：**FP16·FP32acc 56.63 → 109.67 TF（×1.94）**、**BF16 56.59 → 111.84 TF（×1.98）**、**TF32 27.65 → 53.80 TF（×1.95）**；对照 FP16·FP16acc 平、FP32 平、D2D 带宽平。全程 370 W 撞墙（SW power cap），解锁后 SM 时钟 1905 → 1665 MHz，仍拿到近 2×。
- TPC/GPC 没动：`40/42 TPC = 80/84 SM`（GPC0.TPC0 健康 `[OFF]`，GPC3.TPC5 `[DEF]`）——30 系增 SM 路径本版不涉及，未尝试。

---

## 1. 硬件与状态

| 项目 | 值 |
| --- | --- |
| GPU | NVIDIA GeForce RTX 3080 Ti 12 GB，`10de:2208`，SUBSYS `1202:7377`，REV A1，BDF `0c:00.0` |
| Die | GA102（`PMC_BOOT_0=0xb72000a1`，die `0xb72`），7 GPC × 6 TPC × 2 SM = 42 TPC / 84 SM 满 die；活跃 40 TPC / 80 SM |
| TPC 缺口 | 1 fuse/OFF（`GPC0.TPC0`，健康候选面）、1 `[DEF]`（`GPC3.TPC5`，受保护）、0 RECONF |
| VBIOS | `94.02.71.40.0d` |
| 驱动 / 模式 | `32.0.16.1692` (616.92)，dated 2026-09-04；`EnableGpuFirmware` 未设 → **LEGACY** 模式 |
| 功耗墙 | `nvidia-smi power.limit = 370.00 W`（重负载全程 368–369 W，throttle `0x4` = SW power cap） |
| 平台 | ASUS ROG STRIX X570-E GAMING，BIOS 5013 (2024-03-18)，Ryzen 7 5800X，32 GB DDR4-3600 (2×16) |
| 系统 | Windows 11 23H2 build 22631.6199 |
| 安全特性 | 解锁引导时 **Secure Boot OFF**；HVCI ON（CodeIntegrity clear）；vulnerable-driver blocklist ON（pmxdrv 不在阻止列表，加载正常） |
| PCIe / ReBAR | Gen4 x16；ReBAR 开：BAR1 16384 MiB（size_idx 14），`needs_rebar=no`（live 16384 MiB vs usable FB 12288 MiB） |
| Loader | `nv-uefi-unlocker v2.3.0-rc7`（built Wed 2026-12-30 17:47:17 +08:00，TX BUILD） |
| Payload | `v67-ga102-four-plm.bin`，64,000 B，SHA-256 `2a0aa1f8…b7e197`，fnv1a32 `0x0fe485ba` |
| 资产构建 | `make-usbroot.ps1 -Family 30 -NoInstallPrompt`，badge 模式（GSP 取自本机 DriverStore `32.0.16.1692`）：9 文件 / 27.6 MB |

解锁前（系统内 `ssdiag 0.9.13`，管理员）：`FEAT_PLM=0xffffff8f`、`SS0=0x03313156`、`SS1=0x00000007`、`READOUT_1=0x00400080`、`VERDICT [ampere]: NOT_UNLOCKED`；EFI 冷读 `SS0=0x23113156`、`SS1=0x7`（同为锁定态，SS0 一个 bit 与系统内读数不同，符合文档中冷读 SS0 采样抖动的记载）。RTD3 当时为 `absent`（驱动默认允许 runtime D3），解锁前先用 `tools/disable-rtd3.ps1` 把 `EnableRuntimePowerManagement=0` 写入，再重启进 EFI。

## 2. 引导方式（免 U 盘，内置 FAT32 数据分区）

- 系统盘 HS-SSD-C2000Pro 1TB（NVMe，Disk2）上新建 **921 MiB FAT32 分区**（`J:`，part6），把 `usbroot` 的 9 个文件平铺到分区根：`\EFI\BOOT\BOOTX64.EFI`、`v67-ga102-four-plm.bin`、`fwimage_ga102.bin`、`fwsignature_ga102.bin`、`booter_load_ga102.bin`、`gsp_boot_ga102.bin`、`gsp_boot_desc_ga102.bin`、`scrubber_ad10x.bin`、`nvuu-stick.json`（复制后逐个 SHA-256 与 usbroot 源 MATCH）。
- BIOS 关 Secure Boot → 开机 **F8 一次性启动菜单选 `UEFI OS`** → loader 5 s auto-run 执行 → 事务完成 → 自动链回 `Boot0000 Windows Boot Manager`。
- 分区卷标未改、无 `tx.ini`（全默认：Quadro override 默认 ON，不启用任何实验 marker）。

## 3. EFI 事务（`loader.log` 共 705 行，摘录原文）

```
[    121ms] INFO : loader::banner:  nv-uefi-unlocker v2.3.0-rc7 (built Wed 2026-12-30 17:47:17 +08:00)
[    123ms] INFO : loader::banner:  ** TX BUILD: CONTAINS GPU-WRITE PATHS **
[    165ms] INFO : loader::banner:  armed: \i_know_what_i_am_doing.txt = 5s auto-run, any key aborts
[  29331ms] INFO : loader: TX: V67 present - unlock mode (family-specific write chain), payload 64000 bytes fnv1a32=0x0fe485ba
[  29355ms] INFO : loader::tx: TX: BEGIN (phases: detach claim pre-flr scrub gfw layout fwsec booter verify selectors restore flr)
[  29376ms] INFO : loader::tx: TX: Quadro override enabled (default ON; ...)
[  34628ms] INFO : loader::tx_fwsec: SCRUB: SEC2 fired but handoff stuck at 1
[  34628ms] INFO : loader::tx: TX: scrubber did not complete (ETimeout { tolerated: false }) - proceeding without it (community chain shape)
[  35075ms] INFO : loader::tx_booter: BOOTER wait_plm: first-read FEAT_PLM=0xffffff8f (claim guard vouched closed at entry; ...)
[  35124ms] INFO : loader::tx_booter: POST-BOOT: FEAT_PLM=0xffffffff SS0=0x23113156 SS1=0x7
[  35124ms] INFO : loader::tx_booter: POST-BOOT: FACTORY FEAT_READOUT_1=0x00400080 (0 = full speed; badf5040 = PLM still closed)
[  35128ms] INFO : loader::tx_booter: selector read: SS0=0x23113156 expected_unlock=0x88888888
[  35128ms] INFO : loader::tx_booter: selector write: SS0=0x88888888
[  35128ms] INFO : loader::tx_booter: selector write: SS1=0x8
[  35129ms] INFO : loader::tx: SELECTOR RESULT: SS0=0x88888888 SS1=0x8
[  35129ms] INFO : loader::tx: SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01000083) READOUT_0 0x823814=0x00000233->0x00000300
[  35131ms] INFO : loader::pci: FLR: PCIe cap @0x78 DEVCAP=0x112c8de1 advertises FLR
[  35132ms] INFO : loader::tx_booter: PCIe FLR triggered
[  35630ms] INFO : loader::tx_booter: POST-FLR selectors: ss0=0x88888888 ss1=0x8 (0 = locked, expected in replay)
[  35641ms] INFO : loader::tx: POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300
[  35641ms] INFO : loader::tx: POST-FLR: verified (selectors survive AON)
[  35642ms] INFO : loader::tx: CANARY-PRE: a=0x00000000 b=0x00000000 ctrl_pmc_boot_0=0xb72000a1 (as found before any write)
[  35642ms] INFO : loader::tx: CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok (armed after the last reset in the chain)
[  35782ms] INFO : loader::gop_native: NATIVE-GOP: verified GOP child Handle(0xc550b398) (2560x1440) after 0 probe(s)
[  36228ms] INFO : loader::gop_native: NATIVE-GOP: console rebound to the native GOP child
[  36230ms] INFO : loader::gop_native: NATIVE-GOP: complete (display path verified)
[  36246ms] INFO : loader::tx_booter: POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe) (read-only, after the console rebuild)
[  36271ms] INFO : loader::tx_booter: POST-GOP: unlock intact after the console rebuild (...)
[  36303ms] INFO : loader::tx: FINAL: transaction complete, all DMA released, bridge BME restored
[  36326ms] INFO : loader::tx: HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | ...
[  36364ms] INFO : loader: TX: multi-GPU pass complete (1 target(s): 1 attempted, 0 skipped - per-card verdicts above)
```

- 唯一非致命提示：`SCRUB: SEC2 fired but handoff stuck at 1` → `proceeding without it (community chain shape)`（与 #195 / #230 同形）；其后 FWSEC `result scratch=0x0 expected_hi16=0`、Booter PLM 翻转、selector 读回、FLR、native-GOP 重建（2560×1440）、canary、交棒全部通过。
- 链回：`CHAIN: LoadImage ok` → `StartImage enter`（`Boot0000` = `\EFI\MICROSOFT\BOOT\BOOTMGFW.EFI`）。

## 4. 系统内验证（同 boot，管理员 `ssdiag-x86_64-windows-0.9.14.exe`，723 行；跑完 10 分钟满载基准再复跑一次，结论相同）

```
GPU 1 family: ga102 (Ampere) - IN-SCOPE (unlock transaction family)
GPU 1 RTD3: EnableRuntimePowerManagement = 0 (suppressed) - the driver will not park this card; the unlock-retaining shape (#254/#266)
CANARY_A/B (loader-written)  = 0x0164c0de/0x0165cafe -> intact
  0x823xxx amp/ada/gb  SS0       0x0082381c= 0x88888888 [0* 0* 0* 0* 0* 0* 0* 0*]
  0x823xxx amp/ada/gb  SS1       0x00823820= 0x00000008 [0*]
  0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00000000 [full speed]
  QUADRO 0x00823808=0x03900888 [request: smooth=QUADRO(ovr=ON) poly=QUADRO(ovr=ON) twosided=QUADRO(ovr=ON) tfq=ON(ovr=ON) ttu=ON(ovr=ON)]  READOUT_0 0x00823814=0x00000300 [smooth=QUADRO poly=QUADRO twosided=QUADRO tfq=ON ttu=ON] (QUADRO)
  CAPABILITY (fuse-domain): SM enabled=80 die-full=84 delta=4 [40 TPC on, 2 off; STATUS bit set = TPC fused off; SS unlock does not add SMs]
  [PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000
  verdict: 40/42 TPC active = 80/84 SM; 1 fuse/OFF, 0 RECONF, 1 DEF (protected)
VERDICT [ampere]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
```

- `EnableRuntimePowerManagement = 0` 生效；驱动 bind 后没有回锁。
- TPC 未变（无 `tpc_unlock`/`gpc_unlock`，30 系 GA10x 增 SM 路径本版不涉及）。

## 5. 性能 A/B（同脚本、同机、同驱动；脚本名为 `bench_gpu.py`）

**方法**：PyTorch 2.14.1+cu130（CUDA 13.0，cuBLAS 13.0），`torch.mm` 方阵 GEMM；每个用例前先跑 1.5 s 大矩阵预热把时钟拉到稳态，再 8 次 warmup + 30 次 CUDA event 计时取**中位**；用 nvidia-smi 0.2 s 采样 SM 时钟 / 功耗 / throttle 原因。基线在解锁引导**之前**的同一 Windows 会话跑；解锁态在解锁引导后同 boot 跑（非严格同 boot A/B，单轮，见限制）。

| 用例（cuBLAS GEMM，中位 TFLOPS） | 锁定 N=8192 | 解锁 N=8192 | 倍率 | 锁定 N=16384 | 解锁 N=16384 | 倍率 |
| --- | --- | --- | --- | --- | --- | --- |
| **FP16·FP32acc（默认，被钳）** | 54.74 | 98.27 | 1.80× | **56.63**（best 57.92） | **109.67**（best 111.14） | **1.94×** |
| **BF16·FP32acc（被钳）** | 53.03 | 102.24 | 1.93× | **56.59** | **111.84**（best 114.50） | **1.98×** |
| **TF32（被钳）** | 27.89 | 52.88 | 1.90× | **27.65** | **53.80**（best 55.93） | **1.95×** |
| FP16·FP16acc（对照，从未被锁） | 84.18 | 103.53 | 1.23× | 97.23 | 110.81 | 1.14× |
| FP32 CUDA 核（对照，无 TF32） | 18.53 | 21.29 | 1.15× | — | — | — |
| 显存拷贝 D2D（512 MiB / 2 GiB） | 704.2 / 694.6 GB/s | 780.8 / 647.5 GB/s | ≈1.0 | — | — | — |

**时钟 / 功耗（nvidia-smi 采样中位）**：

| 用例 | 锁定 | 解锁 |
| --- | --- | --- |
| FP16·FP32acc N=16384 | 1905 MHz（max 1920）/ 369 W / throttle 0x4 | 1665 MHz（max 1785）/ 368 W / throttle 0x4 |
| FP16·FP16acc N=16384 | 1740 MHz / 368 W | 1672 MHz / 368 W |
| BF16 N=16384 | 1905 MHz / 369 W | 1680 MHz / 368 W |
| TF32 N=16384 | 1875 MHz / 368 W | 1665 MHz / 368 W |

## 7. 文件

[ssdiag-0.9.13-before-unlock.txt](https://github.com/user-attachments/files/37072324/ssdiag-0.9.13-before-unlock.txt)
[ssdiag-0.9.14-after-bench.txt](https://github.com/user-attachments/files/37072325/ssdiag-0.9.14-after-bench.txt)
[ssdiag-0.9.14-after-unlock.txt](https://github.com/user-attachments/files/37072326/ssdiag-0.9.14-after-unlock.txt)
[loader.log](https://github.com/user-attachments/files/37072328/loader.log)
