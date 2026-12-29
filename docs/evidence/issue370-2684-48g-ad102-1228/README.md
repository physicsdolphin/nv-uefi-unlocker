# Issue #370 — 改装 48GB RTX 4090（AD102 `2684`）+ Debian 13：v2.2.1 经内部 FAT32 分区 + BootNext 解锁，FP16/FP32acc 179 → 354 TFLOPS（2026-12-28）

来源：[Issue #370](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/370)（报告者 `primez-x`，2026-12-28T21:15:43Z 提交；归档日期 2026-12-29）

## 结论先行

- 官方 **v2.2.1**（`BOOTX64.EFI` 与发布 SHA-256 清单匹配，报告者称无本地改动）+ 库存 `ad102` 四写 payload（`v67-ad102-four-plm.bin`，64000 B，`fnv1a32=0xeee86a93`）一次完成解锁；这是本仓 issue 区首份归档的**改装 48GB 4090（`10de:2684`）** v2.2.1 loader 报告（报告者称未找到 48GB 4090 的既有 issue 报告；#69/#80 为 24GB 4090）。
- 显存 **46068 MiB**（`fb_mib=0xb3f4`），WPR2 按该 FB 大小重新布局并 verified（`WPR2 low=0xb3f2000 high=0xb3f2e00`）；booter marker `SEC2 MAILBOX0=0x67b00001`，POST-BOOT `FEAT_PLM=0xffffffff`、`WPRCFG=0xfffff0ff`、`FBPA=0xffffff0f`、`WPR=0xffffffff`；SS 选择器 `0x71400111/0x1` → `0x88888888/0x8`，FLR 后存活（`POST-FLR: verified (selectors survive AON)`），canary intact，链载 `\EFI\debian\shimx64.efi` 成功。
- 系统内验证：Debian 驱动正常启动、无 Xid；因 `CONFIG_IO_STRICT_DEVMEM=y` 阻止驱动持卡时读 BAR0，**`diag-unlock.py` 寄存器读回未验证**。报告者改用 CUDA `mma.sync` fp16/acc32 与 fp16/acc16 速率比值（与时钟无关）：锁定 boot `ratio=0.501`（179 TFLOPS vs 357），解锁 boot `ratio=1.002`（354 TFLOPS vs 353）→ **FP16/FP32acc 1.98×，FP16acc 对照 0.99×**。
- 应用负载：llama.cpp（Qwen3.8-27B IQ3_S GGUF，q4_0 KV，3 请求中位数）prefill +1%～+7%、decode −1%～−4%；报告者自述小差异可能是噪声，量化 LLM 负载几乎不获益。
- 限制：单卡、单次解锁 boot；冷启动、挂起、长稳、GEMM/PyTorch/ComfyUI 均未测；无锁定/解锁同 boot 的寄存器读回（仅一次较早的锁定 boot 性能基线）；无原始性能输出附件（仅 loader.log 与自写 CUDA 源）；BIOS 在首次解锁 boot 后自动新增 `UEFI OS` 启动项并排到 BootOrder 第二。

## 硬件与平台（报告者提供）

- GPU：RTX 4090，AD102 `10de:2684`，SUBSYS `10DE:16F3`，BDF `01:00.0`，**改装 48GB**（46068 MiB），128 SM；VBIOS `95.02.3C.00.02`
- 平台：i9-12900K + ASUS ROG STRIX B760-I GAMING WIFI（BIOS 1220）
- OS / 驱动：Debian 13，kernel `6.12.74`，驱动 `595.71.05`，`NVreg_EnableGpuFirmware=0`（GSP firmware disabled）
- 显示：该 4090 是 `lspci` 列出的唯一 GPU；loader 未发现 GOP child（`no GOP handles`）
- Secure Boot off；ReBAR on，BAR1 32 GiB（loader 读到 `cap 0x000ffc00`，supported 32G…64M，current `size_idx 15`）；CSM 未知（loader 判 `CSM not detected`）

## EFI 执行记录（loader.log 关键行）

- 版本/链路：`nv-uefi-unlocker v2.2.1 (built Tue 2026-12-08 00:24:41 +08:00)`；经内部 1GB FAT32 分区，无 U 盘；`tx.ini`：`i_know_what_i_am_doing = 5`、`chain_target = \EFI\debian\shimx64.efi`、`select_bdf = 0000:01:00.0`；UEFI 启动项加入但**不放入 BootOrder**，由 Debian 内设置 `BootNext` 一次性进入。
- 资产：`booter_load_ad102.bin` 57672 B、`gsp_boot_desc_ad102.bin` 84 B、`gsp_boot_ad102.bin` 36864 B、`fwimage_ad102.bin` 84226048 B、`fwsignature_ad102.bin` 4096 B、`v67-ad102-four-plm.bin` 64000 B（`fnv1a32=0xeee86a93`）。
- 事务：`fb_mib=0xb3f4`；`FWSEC: WPR2 low=0xb3f2000 high=0xb3f2e00` → `WPR2 verified`；booter `sig fuse_ver=1 (payload_mode=true)`；`BOOTER forensic: CPUCTL=0x00000010 MAILBOX0=0x67b00001 EXCI=0x00900100`；`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x71400111 SS1=0x1`，`FACTORY FEAT_READOUT_1=0x00410080`，`WITNESS 0x1480/84/88/8c = 0`，`WPRCFG=0xfffff0ff FBPA=0xffffff0f WPR=0xffffffff`。
- 选择器与 FLR：`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`stock signature restored`；`PCIe FLR triggered`；`POST-FLR: GFW halted the cores`；`WPR2=0x1ffffe00/0x0`；`POST-FLR selectors: ss0=0x88888888 ss1=0x8`；`POST-FLR: verified (selectors survive AON)`；`CANARY-SET a=0x0164c0de b=0x0165cafe`。
- 交棒：`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact`；`FINAL: transaction complete, all DMA released, bridge BME restored`；`CHAIN-BOUNDARY: StartImage enter` 进入 `\EFI\debian\shimx64.efi`（日志到 512 行结束）。
- 注：日志中的 `READOUT_1=0x00000000`（解锁后）与 `FEAT_READOUT_1=0x00410080`（事务前）为报告者原始记录；`ss0/ss1` 与 `feat_plm` 均经读回。

## 系统内验证（报告者提供）

- Debian 与驱动正常启动；报告者称 boot 后与 benchmark 后均无 Xid。
- `diag-unlock.py` 读回**未验证**：内核 `CONFIG_IO_STRICT_DEVMEM=y` 阻止利用 `devmem` 读 BAR0；改用自写 CUDA 指令速率测试（源码见 [`mma-ratio.cu`](mma-ratio.cu)）。
- 结果（300 W 功率墙；同卡、同驱动、同脚本；Before 为较早的锁定 boot，After 为日志对应 boot）：

| FP16 `mma.sync` m16n8k16 | Before | After | 变化 |
|---|---:|---:|---:|
| FP32 accumulate | 179 TFLOPS | 354 TFLOPS | **1.98×** |
| FP16 accumulate（对照） | 357 TFLOPS | 353 TFLOPS | 0.99× |
| Ratio（acc32 / acc16） | 0.501 | 1.002 | |

> 报告者注明这些是指令速率数字，不是 GEMM 结果；比值判定阈值 `r > 0.8` 为 UNLOCKED、`r < 0.65` 为 LOCKED、之间 UNCLEAR。

- llama.cpp `llama-server`（b9554），Qwen3.8-27B IQ3_S GGUF，q4_0 KV cache，flash attention，MTP speculative decoding；每档 3 次请求中位数、128 output tokens：

| Prompt tokens | Prefill before → after (tok/s) | Decode before → after (tok/s) |
|---:|---|---|
| 2003 | 1954 → 2092 (+7%) | 95.3 → 92.5 (−3%) |
| 8003 | 2126 → 2166 (+2%) | 82.1 → 81.0 (−1%) |
| 24003 | 1993 → 2018 (+1%) | 76.0 → 72.8 (−4%) |

报告者结论：该量化 LLM 负载几乎无收益；每档仅 3 请求，小幅差异可能是噪声。

## 判读与限制

1. **首份 48GB 改装 4090 的 v2.2.1 归档样本**：证实 `fb_mib=0xb3f4`（46068 MiB）路径下 WPR2 布局/校验与 64 KB payload 事务均能正常完成，且 `POST-FLR` 选择器与 canary 读回通过；对“大显存改装卡 + 内部 FAT32 分区 + BootNext 一次性启动”提供了可复用流程样本。
2. **系统内读回缺失的替代证据**：`CONFIG_IO_STRICT_DEVMEM=y` 使 `diag-unlock.py` BAR0 读回不可用，报告者用时钟无关的 `mma.sync` acc32/acc16 比值做系统内判据；这是有效的指令速率佐证，但不是寄存器读回，也不能替代 `ssdiag`/BAR0 终态检查。
3. **应用收益与指令速率分离**：FP16/FP32acc 指令速率近 2×，而量化 llama.cpp prefill/decode 变化在噪声量级；不应当把 1.98× 外推为所有负载收益。报告也未提供 cuBLAS/GEMM kernel trace 或功耗/throttle 记录。
4. **单卡单 boot**：无冷启动复现、无挂起/S3/S4、无长稳、无 PyTorch/ComfyUI/GEMM 测试；Before 与 After 非连续 boot 的同脚本基线（报告者如实标注）。
5. **平台副作用**：ASUS BIOS 在首次解锁 boot 后自动添加 `UEFI OS` 启动项到 BootOrder 第二位；依赖内部 FAT32 分区/一次性 BootNext 流程的用户应在首次运行后检查 `efibootmgr`/启动项。报告者的 systemd 仅在“经 loader 启动且测得已解锁”时重设 BootNext；挂死恢复（一次断电后回普通 Debian）未实测。
6. **公开证据脱敏**：分区 ID 已打码，`CHAIN-MEMMAP` 单独地址行被删除（报告者说明为适配大小限制）；其余 `loader.log` 未改动；无原始性能 stdout、`tx.ini` 原文或 `nvidia-smi` 输出附件。

## 文件

| 文件 | 内容 | 尺寸/字节 | SHA-256 |
|---|---|---:|---|
| [`loader.log`](loader.log) | 报告者贴出的 v2.2.1 EFI 事务完整日志（512 行；分区 ID 打码、CHAIN-MEMMAP 行删除） | 50694 | `d7e2e4f00c686f8523d1a38cb964c3a93a60dc392104d354aae3bb1367a97f51` |
| [`mma-ratio.cu`](mma-ratio.cu) | 报告者的 CUDA `mma.sync` FP16 acc32/acc16 比值测试源码 | 2293 | `c336c27fe60a160e99972bceb1dba3e6667b98d0a5328376c3594ed7a0875d08` |

## 关联

- 48GB 4090 的 Linux BAR1 64G 八卡实证（不同路线，非本 issue）：`reference/gpu-unlock-bar1/docs/bar1-64g-report.md`（八张 48 GiB RTX 4090，`10de:2684`）
- 4090 `2684` 同机三卡 stock/unlocked A/B：[issue367-3x4090-mma-cublas](../issue367-3x4090-mma-cublas/README.md)
- 4090 `2684` 24GB 既有报告：#69、#80；AD102 兼容性矩阵段落：`docs/compatibility.md` §AD102
