# Issue #593 — HP Victus 16-e0xxx（Ryzen 5 5600H）+ RTX 3050 Laptop 4GB（GA107 `10de:25a5`）：v2.3.0-rc7 全链 + in-OS UNLOCKED + 2.01× GEMM（2027-01-02）

来源：[Issue #593](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/593)（报告者 `Rupurudu`，2027-01-01T17:38:43Z 提交，2027-01-02 01:38 +08；labels `documentation`, `report`, `ampere`, `mobile`；0 条评论；正文英文）。附件 4 个已全部下载归档。

## 结论先行

- **卡与平台**：NVIDIA GeForce RTX 3050 Laptop GPU 4 GB（75 W max TGP），GA107M **`10de:25a5`**，SUBSYS `88EC103C`，VBIOS `94.07.3a.00.88`，`PMC_BOOT_0=0xb77000a1`，出厂 **8/10 TPC = 16/20 SM**；HP Victus 16-e0xxx（board `HP 88EC`，Ryzen 5 5600H + AMD Radeon Graphics `1002:1638`，**hybrid / MUXless**）；Windows 10 21H2 build 19044.7725 + 驱动 621.24（32.0.16.2124，LEGACY）；Secure Boot OFF；HP BIOS F.27（2026-05-07）；32 GiB RAM。经 `tools\disable-rtd3.ps1` 设 `EnableRuntimePowerManagement=0`（RTD3 suppressed），未做不设键对照。
- **工具与过程**：官方 **v2.3.0-rc7**，`make-usbroot.ps1 -NoMarkerPrompt -InstallTo "E:\"` 自动识别 `10de:25a5 -> ga102`（本地 DriverStore 32.0.16.2124，生成 `v67-ga102-four-plm.bin` 64,000 B `fnv1a32=0x0fe485ba`，无 marker、无 `tx.ini`）；Boot 0 锁定基线（ssdiag 0.8.24：`NOT_UNLOCKED`、`FEAT_PLM=0xffffff8f`、`SS0=0x66303147`、`SS1=0x5`、`READOUT_1=0x00400080`）并做同引导 6 路径 CUDA PTX 基准；Boot 1 从 U 盘启动按 Enter 解锁、链回 Windows，随后 ssdiag 0.9.14-fix492-522 与同套基准。
- **EFI 结果（`10de:25a5 @ 0000:01:00.0`，payload `fnv1a32=0x0fe485ba`）**：全链绿。Detach 时两个 GOP 都在 AMD iGPU（`on_target=false`，未动）；scrubber `SEC2 fired but handoff stuck at 1` 被容忍超时（`proceeding without it (community chain shape)`，同 #70/#188）；FWSEC 读 1 MiB PROM `imem=0xe200 dmem=0x800 ucode=9 fuse_ver=2` → `frts=0xffe00000` → `WPR2 low=0xffe000 high=0xffee00` → verified；SEC2 触发（`meta=0x21f000`），首次读回 `FEAT_PLM=0xffffffff`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`（was `0x64303147` / `0x5`）；`QUADRO 0x823808=0x03900888`（was `0x00000280`）`READOUT_0 0x823814=0x00000233->0x00000300`；stock signature restored；FLR 后 `POST-FLR: verified (selectors survive AON)`；canary `0x0164c0de/0x0165cafe` intact；GOP rebuild skipped（目标无 GOP child），链回 `Boot0000` `\EFI\Microsoft\Boot\bootmgfw.efi`。
- **系统内验证（ssdiag 0.9.14-fix492-522）**：`VERDICT [ampere]: UNLOCKED (override values live)`；`CANARY: intact + SS live`；`FEAT_PLM 0xffffff8f -> 0xffffffff`、`SS0 0x66303147 -> 0x88888888`、`SS1 0x5 -> 0x8`、`READOUT_1 0x00400080 -> 0`、`QUADRO 0x823808 0x00000280 -> 0x03900888`、`READOUT_0 0x233 -> 0x300`；TPC 扫描 8/10 TPC = 16/20 SM（`GPC0.TPC0`、`GPC1.TPC0` 为 `[OFF]`，`DEFECTIVE=[0,0]`，`RECONF=[0,0]`，`SECURE_FUSE_RESENSE_DIS=1`）；native BAR1 = 4096 MiB（`size_idx 12`）；两张 GPU 设备管理器 `OK / CM_PROB_NONE`；PMCSR D0、根端口 `00:01.1` `1022:1633` D0、`RTD3 policy = 0 (suppressed)`。
- **性能（跨 boot 配对 A/B：Boot 0 锁定 vs Boot 1 解锁，各配同 boot ssdiag 判读；CUDA Driver API JIT `sm_80` PTX 寄存器驻留指令率基准，128 warps × 16 SM，20000 loop × 32 `mma.sync`/iter/warp，3 预热 + 9 次 CUDA-event 中位；锁定 1950 MHz / 解锁 1957 MHz）**：

| 路径 | 锁定 | 解锁 | 原始倍率 | 按钟倍率 | 硅片上限占比 |
| --- | ---: | ---: | ---: | ---: | ---: |
| FP16（FP32-acc）`mma.m16n8k16.f32.f16.f16.f32` | 15.81 TFLOPS | **31.78 TFLOPS** | **2.010×** | **2.002×** | 49.5% → **99.1%** |
| BF16（FP32-acc）`mma.m16n8k16.f32.bf16.bf16.f32` | 15.79 TFLOPS | **31.79 TFLOPS** | **2.013×** | **2.006×** | 49.4% → **99.1%** |
| TF32（FP32-acc）`mma.m16n8k8.f32.tf32.tf32.f32` | 7.91 TFLOPS | **15.89 TFLOPS** | **2.009×** | **2.002×** | 49.5% → **99.1%** |
| FP16（FP16-acc）对照 | 31.41 TFLOPS | 31.73 TFLOPS | 1.010× | 1.007× | 98.3% → 98.9% |
| INT8（INT32-acc）对照 | 62.88 TOPS | 63.57 TOPS | 1.011× | 1.007× | 98.4% → 99.1% |
| FP32 SIMT FFMA 对照 | 7.25 TFLOPS | 7.28 TFLOPS | 1.004× | 1.001× | 90.7% → 90.8% |

  同引导 `FP16(FP32-acc) / FP16(FP16-acc)` 比值由 **0.504×**（锁定）变为 **1.002×**（解锁）。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-593-body.md` | — | 正文全文（英文） |
| `loader-25a5-unlock.log` | 65,529 | v2.3.0-rc7 解锁轮完整 UEFI 日志 |
| `ssdiag-25a5-post-unlock.txt` | 55,649 | 解锁轮 ssdiag 0.9.14-fix492-522 完整输出 |
| `ssdiag-25a5-locked-baseline.txt` | 36,764 | Boot 0 锁定基线 ssdiag 0.8.24 完整输出 |
| `compat-profile-25a5-unlocked.json` | 14,355 | `tools/collect_compat.py` 生成分诊 JSON（来自解锁 log + post ssdiag） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

原始附件链接（归档时逐字节核对）：[loader-25a5-unlock.log](https://github.com/user-attachments/files/37084445/loader-25a5-unlock.log)、[ssdiag-25a5-post-unlock.txt](https://github.com/user-attachments/files/37084448/ssdiag-25a5-post-unlock.txt)、[ssdiag-25a5-locked-baseline.txt](https://github.com/user-attachments/files/37084450/ssdiag-25a5-locked-baseline.txt)、[compat-profile-25a5-unlocked.json](https://github.com/user-attachments/files/37084451/compat-profile-25a5-unlocked.json)。

## 限制条件

- `EnableRuntimePowerManagement=0` 在首次解锁引导前已设置，本机未跑 RTD3 默认值的解锁引导，故 `HP 88EC` 上 RTD3 单变量因果未单独隔离。
- 基准为寄存器驻留 PTX 指令率测量（约 35–39 W）；75 W TGP 下大矩阵 cuBLAS GEMM、S3/S4 睡眠/休眠、电池供电与长时烤机均未测。
- 单机、单次解锁引导（n=1）；**`10de:25a5` 首个完整硬件验证**（EFI 全链 + 双态 in-OS ssdiag + canary intact + 配对 6 路径 Tensor/SIMT A/B），扩展 GA107 覆盖（既有 25a2/25ac/25e2/25a0/25e0）。
- 与 #37（Intel HP Victus 16 `25a2` 默认 RTD3 将根端口置 D3 且清 canary）形成对照：#593 在 AMD hybrid HP Victus 16-e0xxx 设 RTD3=0 后 canary intact、两端点 D0。

## 关联

- #37（HP Victus 16 GA107M `25a2` RTD3/D3cold 回锁表征）、#236（`25a2` 完整解锁闭环）、#266 & #383（AMD Ryzen 5000 + Radeon `1002:1638` hybrid + `EnableRuntimePowerManagement=0`；#383 同 Ryzen 5 5600H / `PMC_BOOT_0=0xb77000a1` / `STATUS=[0x21,0x21]` 16/20 SM / 驱动 621.24）、#409（HP Victus 16 AMD 根端口 `00:01.1` 拓扑）。
- 兼容性矩阵/社区报告：`docs/compatibility{,.en}.md` GA107 节与 `docs/community-reports{,.en}.md`。
