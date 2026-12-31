# Discussion #493 — NVIDIA CMP 50HX（TU102-A1 `10de:1e09`）首个实机：56→70/72 SM，GPC3 整组 + GPC0.TPC0 健康，GPC1.TPC5 真缺陷，Gen3/GSP 与 Hot Reset 注意（2026-12-31）

来源：[Discussion #493](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/493)（报告者 `Akirioner`，2026-12-31T09:49:37Z 提交；Show and tell；归档 2026-12-31，0 条评论，无附件）

## 结论先行

- **卡与平台**：NVIDIA CMP 50HX，TU102-A1，`10de:1e09`，SUBSYS `10de:1554`，`PMC_BOOT_0=0x162000a1`，VBIOS `90.02.60.00.1A`，320-bit 10 GB Micron GDDR6，PG150；HUANANZHI X99-TF，Windows 11 x64，NVIDIA 驱动 `621.47`（`TuringGSP=ON`）；与一张 RTX 3070M（GA104）副卡/显示卡同机。
- **解锁路径**：12 写 TU10x all-gates SEC2 载荷（`v67-tu10x-four-plm.bin`，正文给出的 SHA-256 为截断形式 `91065d95…8b123`）+ **两段 PCIe FLR**（Pass 1 fuse/GPC/TPC unlock → PCIe FLR topology re-latch → Pass 2 FWSEC/Booter re-ignition）。最初用官方 `nv-uefi-unlocker v2.3.0-rc7` 测试，随后集成进无 U 盘形态的 `AdaUnlockDxe.efi`（与 RTX 3070M 副卡同机）。
- **原厂熔丝/分级（Stock：28/36 TPC = 56 SM，3,584 CUDA）**：
  - `STAT_GPC (0x21c1c) = 0x08`：GPC3 以 `[DEF]` 整组禁用，`PES3 = 0x7`。
  - `STATUS_TPC`：GPC0 `0x01` → `GPC0.TPC0 [OFF]`（harvested，未标 defective）；GPC1 `0x20` → `GPC1.TPC5 [DEF]`（标记 defective）；GPC2 `0x00`（6/6 TPC active）；GPC3 `0x3f`（整组 `[DEF]`，6 个 TPC 在 GPC+PES+TPC 层级全部标记 defective/disabled）；GPC4 `0x00`（6/6）；GPC5 `0x00`（6/6）。
  - 显示引擎熔丝：`DISPLAY_DEFECTIVE = 0`、`CP = 0`、`DISP_HEAD_DISABLE = 0`、`STAT_PERLINK = 0`；只有 `DISPLAY_DISABLE (0x2137c) = 1`（正文仅列显示引擎熔丝，未描述 50HX 本身显示输出验证；同机另有 RTX 3070M 副卡/显示卡）。
- **Test 1 — 70/72 SM（GPC3 整组 + GPC0.TPC0，保留 GPC1.TPC5 `[DEF]`）**：
  - Post-FLR 拓扑：`GR_TOPO = 0xa050006`、`RING_ENUM_GPC = 0x6`、`STAT_GPC = 0x0`、`PES3 = 0x0`、`STATUS_TPC = [0x0,0x20,0x0,0x0,0x0,0x0]` → **35/36 TPC = 70 SM（4,480 CUDA，280 TMU）**，较 stock 56 SM 的 compute/texture 单元 +25%，计算规模超过桌面 RTX 2080 Ti（68 SM）。
  - GPU-Z / `ssdiag` / `gpu-unlock`：`4480 Unified`、`80 ROPs / 280 TMUs`、`474.6 GTexel/s`、`TOPO CHECK consistent`；FP16 Tensor 解锁（`60–62 TFLOPS`，`97%` AI cores；对比 56 SM 时 `53 TFLOPS`）。
  - 自定义 CUDA Silicon Torture Test（`stress_70sm.cu`，2 次连续热浸泡 P0：日常降压 `+150 MHz / 1650 MHz cap / 185 W` + uncapped stock check）：

| 阶段 | 负载 | Run 1 | Run 2（热浸泡） | 错误/差异 |
| --- | --- | ---: | ---: | --- |
| 1. Per-SM Logic | ALU、FP32 FMA、SFU `sin/cos`、48 KB SMEM、warp shuffle，按 `%smid` 固定 | `70/70 SMs`（2522–2585 blocks/SM） | `70/70 SMs`（2530–2583 blocks/SM） | **0 errors（PASS）** |
| 2. Per-SM Tensor WMMA | 每 `%smid` 原生 `wmma::mma_sync m16n16k16` | `70/70 SMs`（1890–1942 blocks/SM） | `70/70 SMs`（~1920 blocks/SM） | **0 errors（PASS）** |
| 3A. `FP16 → FP32` Tensor | `200 × 8192³` 非均匀矩阵（cuBLAS） | **87.34 TFLOPS**（97.1–99.1 uncapped） | **86.78 TFLOPS** | `cpu_errs=0/64`、`bit_diffs=0`（PASS） |
| 3B. `INT8 → INT32` IMMA | `200 × 8192³`（cuBLAS） | **33.24 TOPS** | **32.48 TOPS** | `cpu_errs=0/64`、`bit_diffs=0`（PASS） |
| 3C. `FP32` SGEMM | `120 × 8192³` 全 CUDA 负载（cuBLAS） | **13.60 TFLOPS**（14.54–14.89 uncapped） | **13.41 TFLOPS** | `cpu_errs=0/64`、`bit_diffs=0`（PASS） |
| 4. GDDR6 / L2 Crossbar | 7.5 GiB × 6 模式，覆盖全部 70 SM 的写+校验 | **237.8 GB/s** | **237.4 GB/s** | **0 bit errors（PASS）** |

  - Windows Event Log（`nvlddmkm` / `Display` / `WHEA`）：0 errors / 0 TDRs。
  - 报告结论：在这张卡上，整个被标 `[DEF]` 的 **GPC3（+12 SM）** 与标 `[OFF]` 的 **GPC0.TPC0（+2 SM）** 是 100% 健康、逐位精确的硅片，纯粹是 CMP 50HX 的 binning 屏蔽。
- **Test 2 — 72/72 SM（同时打开 `GPC1.TPC5 [DEF]`）**：
  - 可正常启动到 Windows，满 **36/36 TPC = 72 SM（4,608 CUDA）**，stock P0（`1890 MHz / 225 W`）。
  - 压力测试立即抓到 `GPC1.TPC5`（`SM 62`）的真实硅片缺陷：Phase 1 仅 `0.4 s` 即报 `[FAIL P1] SM 62: 52914 errors!`（其余 `71/72` SM 均 0 errors）；Phase 2 WMMA 崩溃，`CUDA ERR unspecified launch failure (719)`。
  - 报告结论：`GPC1.TPC5 [DEF]`（`SM 62`）是真缺陷；**70/72 SM（4,480 CUDA）是这张 TU102 die 的干净物理上限**（仅指本卡，不外推到所有 CMP 50HX）。
- **使用注意 — PCIe Gen3 与 70 SM 的交互（Windows `621.47`，`TuringGSP=ON`）**：
  - 在 UEFI 内 Pass 2 之后清 3 个 Gen3 fuse shadows + 应用 BAR0 Gen3 policy + `XVE_LTSSM=6`，可在交接前把 `LNKCAP` 提升到 `0x453d03 (Gen3)` / `LNKCAP2 = 0xe`。
  - 但 Windows 加载 `nvlddmkm 621.47` 且 `TuringGSP=ON` 后，GSP 在 `gsp-ready` 把 `PRIV_MISC_1`（`0x20342d00 → 0xe0b46d00`）、`FUSE_GEN23`（`0 → 1`）和 `LNKCAP`（`0x453d03 → 0x453d01`）回退，消耗一次性 `XVE_LTSSM` adoption latch。
  - 在 6 GPC（70 SM）解锁态下，若从 Windows 对 Root Port 做 Link Disable（Hot Reset）作为 Gen3 变通：会得到 **Code 43**（`CM_PROB_FAILED_POST_START`），并且在 WSL2/Hyper-V（`vmmemWSL`）活跃时可能触发 `Vid.sys` `0x1a (0x5100)` bugcheck。**不要在 30HX / 40HX / 50HX 矿卡上做 OS Hot Reset。**

## 判读与限制

1. **无任何原始附件**：讨论没有 `loader.log`、原始 `ssdiag` 输出、Windows Event Log、`AdaUnlockDxe.efi` 源码、`stress_70sm.cu` 或 CUDA 结果文件；上述所有寄存器值、测试数值与事件日志均为报告者正文自述，归档只能保存正文原字节（`discussion-493-body.md`）。`v67-tu10x-four-plm.bin` 的 SHA-256 在正文中为截断形式 `91065d95…8b123`，无法核对完整哈希。
2. **非主线默认路径**：报告者先从官方 `v2.3.0-rc7` 起步，但最终数据来自集成进 `AdaUnlockDxe.efi` 的无 U 盘 DXE 驱动，并采用自定义两段 PCIe FLR（Pass 1 fuse/GPC/TPC → FLR re-latch → Pass 2 FWSEC/Booter）。该集成本身不在本仓库归档中，不能把它当作官方 `make-usbroot` 默认流程或所有 TU102/50HX 的通用路径；本记录提供的是架构与逐卡读回证据。
3. **“70/72 是干净物理上限”仅限本卡/本 die**：GPC3 整组 `[DEF]` 在这张卡上是健康硅片，但其他 50HX 的整 GPC `[DEF]` 可能是真实缺陷或不同 binning；`GPC1.TPC5` 的失败再次证明 `[DEF]` 不能当日常解锁目标。任何整 GPC 路径都必须逐卡读回并用完整数值/稳定性校验复核，不能直接套用 70 SM。
4. **压力测试条件与自述边界**：`stress_70sm.cu` 的 2 次热浸泡 P0 运行使用日常降压 `+150 MHz / 1650 MHz cap / 185 W`，另有 uncapped stock check；正文未给每次运行的逐相时钟/功耗/温度曲线、完整错误输出或测试源码。Event Log 0 error/0 TDR 为正文自述；未做锁态/解锁态严格同机 A/B、长稳（仅 2 次连续运行）、S3/S4、其他模型/游戏或显示输出测试。
5. **Gen3/GSP/Hot Reset 警告的平台边界**：`PRIV_MISC_1`、`FUSE_GEN23`、`LNKCAP` 回退与 `Vid.sys 0x1a (0x5100)` 是 Windows 621.47 + `TuringGSP=ON` + 该 X99 平台 + 70 SM 状态的单卡观察；未测试其他驱动版本、GSP 关闭/Legacy、其他主板或其他驱动模式，报告未记录 Secure Boot/HVCI/ReBAR/PCIe 链路宽度。不要把“Windows GSP 会回退 Gen3”和“Hot Reset 必炸”外推到所有 Turing 平台；但“不要在 30HX / 40HX / 50HX 矿卡上做 OS Hot Reset”作为安全建议应保留。
6. **其他未记录项**：`AdaUnlockDxe.efi` 的身份门/加载方式/与主 loader 的关系未说明；同机 RTX 3070M 的解锁状态/驱动行为未单独展开；CMP 50HX 原始 VBIOS/PROM hash 未附；单卡单次成功，不能外推到其他 `1e09` 板卡或 50HX 批次。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Akirioner` |
| 讨论 | [D#493](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/493)（Show and tell；2026-12-31T09:49:37Z；0 评论；无附件） |
| GPU | NVIDIA CMP 50HX，TU102-A1 `10de:1e09`（SUBSYS `10de:1554`，`PMC_BOOT_0=0x162000a1`，VBIOS `90.02.60.00.1A`，10 GB GDDR6 320-bit，PG150） |
| 平台 | HUANANZHI X99-TF；Windows 11 x64；NVIDIA 621.47（`TuringGSP=ON`）；同机 RTX 3070M（GA104）副卡/显示卡 |
| 工具 | 官方 `nv-uefi-unlocker v2.3.0-rc7` 起步，最终集成 `AdaUnlockDxe.efi`（无 U 盘 DXE）；12 写 TU10x all-gates `v67-tu10x-four-plm.bin`（SHA-256 正文截断 `91065d95…8b123`） |
| 结果 | Stock 28/36 TPC = 56 SM；Test 1 **70/72 SM（4,480 CUDA）** 通过 2 次热浸泡全项测试（GPC3 + GPC0.TPC0 回收，GPC1.TPC5 保留）；Test 2 强开 GPC1.TPC5 后 SM62 立即报错（52914 errors / CUDA 719），确认 70 SM 为本卡干净上限；Gen3 被 Windows 621.47 GSP 回退，70 SM 下 OS Hot Reset 会 Code 43 并可能触发 `Vid.sys` 0x1a 0x5100 |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`discussion-493-body.md`](discussion-493-body.md) | Discussion 正文原始快照（GraphQL `body` 原字节，UTF-8，CRLF） | 5,142 | `d834019543c7fc019019d9702e7918dec1450a1e258108d104d12fe91b68cca3` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/493>（归档时无附件、无评论）。

## 关联

- 本记录补上 `docs/turing-tpc-unlock-matrix.md` 中 CMP 50HX（`1e09`）行此前的公开缺口：原表只有 56/72 SM 与“逐卡读回缺口构成/整 GPC 待实机”的估计；D#493 给出首张 50HX 的逐 GPC/TPC 熔丝图、70 SM 健康回收与 72 SM 真缺陷失败点。
- 整 GPC 解锁与 FLR 复核机制背景：[#415](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/415)（TU104 整 GPC 复活，主线索）、D#428/D#453/D#454 等 TU102 多代现场；CMP 50HX 兼容性矩阵：`docs/compatibility{,.en}.md` TU102 行/小节；社区报告表：`docs/community-reports{,.en}.md`。
- Gen3/GSP 与 Hot Reset 注意：FAQ 新增条目 `30HX / 40HX / 50HX 矿卡上，为什么不能靠 Windows Hot Reset 找回 Gen3？` / `On 30HX / 40HX / 50HX mining cards, why won't a Windows Hot Reset bring Gen3 back?`。
