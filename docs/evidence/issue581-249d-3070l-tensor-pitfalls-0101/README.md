# Issue #581 — RTX 3070 Laptop（GA104M `10de:249d`）Tensor 解锁成功：FP16 +75% / BF16 +75% / TF32 +68%，并记录两个坑（2027-01-01）

来源：[Issue #581](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/581)（报告者 `tangchi-coder`，2027-01-01T14:22:35Z 提交；labels `documentation`、`ampere`、`desktop`、`mobile`；1 条评论 `Tamat21` 2027-01-01T14:31:17Z；0 个附件）

## 结论先行

- **成功报告（同机 cuBLAS A/B + ssdiag 读回 + llama.cpp 端到端）**：**NUC X15 kit（Intel Client Systems `LAPKC71F`，ACPI `NUCxi7A5`）/ i7-11800H / 32 GB / Windows 11 / NVIDIA 581.80 GSP**；**RTX 3070 Laptop 8 GB（GA104M，`10de:249d`，hybrid graphics，dGPU 未直连显示）**；工具官方 **v2.3.0-rc7**，家族 `ga102`。
- **cuBLAS GEMM（N=4096，中位 TFLOPS，locked→unlocked）**：FP16 **35.04→61.40（+75%，best +90%）**；BF16 **34.81→61.00（+75%）**；TF32 **17.19→28.82（+68%）**；FP32 **8.42→8.67（≈flat，对照）**。FP32 持平支持收益来自 Tensor 路径而非超频/温度伪影。
- **系统内读回**：`ssdiag`: `VERDICT [ampere]: UNLOCKED`（PLM `0xffffffff`、SS0 `0x88888888`、SS1 `0x8`、READOUT_1 `0x0`）；SM 仍 **40/48**（Tensor 解锁，不是 SM 开核）。
- **真实应用**：llama.cpp 本地服务，Qwen4-35B-A3B MoE IQ3_XXS，~6.5k-token prompt prefill **1293→2339 tok/s（+81%）**；decode 基本持平（带宽受限，符合预期）。
- **两个坑**：① `ga102` 家族资产（`booter_load_ga102.bin`、`fwimage_ga102.bin`、`fwsignature_ga102.bin`、`scrubber_ad10x.bin`、`v67-ga102-four-plm.bin`、`gsp_boot_ga102.bin`、`gsp_boot_desc_ga102.bin`）必须放在 U 盘卷根，release zip 本身只带 `BOOTX64.EFI`；缺资产时 loader 报 `family 'ga102' assets are NOT at this stick's volume root` 并跳过。② hybrid 笔记本 + dGPU display disabled + runtime D3 会在空闲时切断 dGPU 电源，清掉易失解锁（PLM 回 `0xffffff8f`、`ssdiag NOT_UNLOCKED`）；需禁用 dGPU 的 `EnableRuntimePowerManagement`（`EnableRuntimePowerManagement=0`）或走 BIOS/MUX dGPU-direct。报告者确认 GSP badge mode（用本地 DriverStore `gsp_ga10x.bin`）可用，只需下载 26 MB kernel-source tarball；易失性符合文档。
- **评价与后续**：报告质量高（有锁定/解锁同机基准、FP32 对照、真实应用与两个可操作坑）。评论 `Tamat21`（GA104M `10de:24a0` AORUS 17 XE4 研究者）提出可选的**严格只读**后续数据点请求：检查该 Intel reference NUC X15 的 DSDT/GNVS（`P1PE`/`P1RE` 或 `PWG0`/`HRG0`）与 40/48 SM `[OFF]` vs `[DEF]` 的 ssdiag 地图，或跑其 v2.3.2 只读诊断 EFI（`BOARD_GUARD` 拒绝非 AORUS 板 GPIO 写入）；属于后续数据需求，**#581 暂不关闭**，等待报告者是否自愿提供。
- **限制**：无附件/原始 `loader.log` 与 ssdiag 文本，仅正文摘录；单机单次；无 SM 开核；无长稳/S3/S4/温度/功耗；RTD3 修复后未做长期 hybrid 切换测试；FP32 control 波动 ±3% 但方向明确。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `tangchi-coder` |
| Issue | [#581](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/581)（2027-01-01T14:22:35Z；labels `documentation`/`ampere`/`desktop`/`mobile`；1 评论；0 附件） |
| GPU | RTX 3070 Laptop 8 GB，GA104M `10de:249d`，hybrid graphics（dGPU 不直连显示）；满 die 48 SM，活跃 40/48 |
| 平台/系统 | Intel NUC X15 kit `LAPKC71F`（ACPI `NUCxi7A5`），i7-11800H，32 GB；Windows 11，NVIDIA 581.80 GSP |
| 工具 | 官方 `v2.3.0-rc7`，家族 `ga102`；GSP badge mode（本地 `gsp_ga10x.bin`）；资产需在 U 盘根 |
| 结果 | Tensor 解锁：FP16 +75% / BF16 +75% / TF32 +68%，FP32 flat；`ssdiag UNLOCKED`（PLM/SS0/SS1/READOUT）；SM 40/48 不变；llama.cpp prefill +81% |

## 读回与判读

1. **A/B 设计**：同机同驱动 locked→unlocked 中位 cuBLAS，N=4096；FP32 flat 是关键对照，排除整体超频；SS 读写回与 `ssdiag UNLOCKED` 支持结论。无原始日志/截图附件，读数仅正文。
2. **SM 数不变**：40/48 SM 说明只启用 Tensor 速率覆盖（SS0/SS1），没有走 TPC/GPC 开核；与本报告标题一致，也提醒不要将 `UNLOCKED` 误读为增加 SM。
3. **两个坑的价值**：资产根目录问题与 #139/#142 报告一致（release zip 只含 BOOTX64.EFI，需 `make-usbroot.ps1` 生成资产放根）；RTD3 清易失状态与 #37/#171/#262/#266 同签名，hybrid 笔记本必须禁用 dGPU runtime power management 或 MUX 直连。
4. **后续**：评论 `Tamat21` 请求可选只读 GA104M 数据点（Intel NUC X15 DSDT/GNVS PCH GPIO + 40/48 SM 切口图），属于额外数据需求；归档保留并暂不关闭。报告者若愿意补充，将有助于 GA104M 零焊 `DSOV`/GPIO 研究；不补充也不影响本报告结论。

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/581>

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`comment-8283240948.md`](comment-8283240948.md) | 评论 `Tamat21`（2027-01-01T14:31:17Z）快照：GA104M 只读数据点请求 | 1,333 | `b2afebc9897c5eb65ada9ac72ac63dee9608791cb1b506623f93995c9a846617` |
| [`issue-581-body.md`](issue-581-body.md) | Issue #581 正文快照（UTF-8，LF） | 3,565 | `3983b0bc9177e15fe351d3d066bd0a59325e6b90d2e5fe0e80f3efe5b762c21f` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |
