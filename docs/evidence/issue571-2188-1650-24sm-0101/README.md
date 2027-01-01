# Issue #571 — GTX 1650 TU116（`10de:2188`）Linux nouveau + NVK：14→24 SM 全 die 回收，逐 SM 结果校验，FP32 +57–59%（2027-01-01）

来源：[Issue #571](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/571)（报告者 `desmitry`，2027-01-01T12:53:43Z 提交；labels `documentation`、`report`、`desktop`、`TU11X`；2 条评论；0 个附件，`loader.log` 见评论 1/2）

## 结论先行

- **成功报告（EFI 完整 `loader.log` 591 行 + 系统内 nouveau/NVK 逐 SM 校验 + Vulkan 性能 A/B，仅缺系统内 diag）**：**MSI GeForce GTX 1650 D6 VENTUS XS OCV1 4 GB GDDR6，TU116 A1（`PMC_BOOT_0=0x168000a1`，`10de:2188`，SUBSYS `1462:8d97`，VBIOS `90.16.5b.00.23`，PCIe 3.0 x16）**；AMD Athlon X4 840 / BIOSTAR Hi-Fi A70U3P（BIOS 2015-10-19，AMI UEFI 2.31）/ 8 GB；NixOS 26.11 + Linux 7.3.5（CachyOS patches）+ **nouveau + GSP-RM 570.144 + Mesa 26.3.3 NVK**；单卡无核显、无显示器、无键盘，Secure Boot off，CSM present，BAR1 256 MiB。
- **工具**：从 `main@36ee1616977a6b4d58138b9e39271c00e1e38bd6`（含 `3aac869`，#536 修复）本地构建，`cargo efi-tx --locked`，rustc 1.101.0，无本地改动；`cargo test -p sim --test cmp_fuse` 82 passed。`make-usbroot.sh --family 16 --skip-gsp-check --auto-run 10 --chain-target systemd`，`tx.ini`：`i_know_what_i_am_doing=10`、`chain_target=\EFI\systemd\systemd-bootx64.efi`、`gpc_unlock=all-off`、`tpc_unlock=all-off`、`preserve_log=true`。
- **EFI 结果**：原厂 GPC0 整行禁用（4 TPC OFF）+ GPC1.TPC0 OFF + GPC2 4 TPC ON = **7 TPC / 14 SM / 896 CUDA**，无 `[DEF]`；`gpc_unlock=all-off` 清 GPC0 整行禁用 + `tpc_unlock=all-off` 回收 GPC1.TPC0，得 **12 TPC / 24 SM / 1536 CUDA**；`TPC-EDIT: RESULT OK - active TPC 7 → 12, SM 14 → 24`；`POST-FLR-TU11X: GPC-TPO VERIFIED active_gpcs=3 (GR_TOPO=0x4020003 RING_ENUM_GPC=0x3 STAT_GPC=0x38 shadows preserved across reset)`；`FINAL: transaction complete, all DMA released, bridge BME restored`。
- **Linux 系统内验证**：`NOUVEAU_GETPARAM_GRAPH_UNITS`：`0x702`（2 GPC，7 TPC）→ `0xc03`（3 GPC，12 TPC）；NVK `shaderSMCount` 14→24；自写 Vulkan compute 以 `gl_SMIDNV` 记录每个 invocation，工作均匀落在 SM 0–23，全部结果与锁定态逐位一致；10 分钟三重负载：每 SM 37.4–37.7M invocations/24 SM 0 错误，PCIe 819 GB、双向各 16.4 GB 逐字比对 0 错误，链路 8 GT/s x16；**无 loader 的普通热重启回到 stock**（`GRAPH_UNITS 0x702`）。
- **性能（同机同日同 binary，stock clocks）**：Vulkan compute FP32 FMA 40 s 平均 **2.515→3.990 TFLOPS（+59%）**（冷 20 s stock 2.542 → +57%）；VRAM copy 161.6→170.2 GB/s（+5%）。71% 核心增幅对应带宽/功耗限制下时钟下降 7–8%，收益低于核心数比例但明确。
- **限制**：单卡单次；无显示器/游戏/温度/功耗（nouveau 不暴露）；未跑 `diag-unlock.py`（内核 `CONFIG_IO_STRICT_DEVMEM=y`）；无锁定态 EFI 日志（仅解锁轮，且 warm reboot 回 stock 仅验证一次）；`LaneErrStat` 在解锁态会话末尾 16 lanes 全 flagged，未在 loader→负载间清空，无法归因；`loader.log` 由评论代码块还原、非原始附件，仅系统盘分区 GUID 脱敏。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `desmitry` |
| Issue | [#571](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/571)（2027-01-01T12:53:43Z；labels `documentation`/`report`/`desktop`/`TU11X`；2 评论；0 附件） |
| GPU | MSI GTX 1650 D6 VENTUS XS OCV1，TU116 A1 `10de:2188`，SUBSYS `1462:8d97`，`PMC_BOOT_0=0x168000a1`，VBIOS `90.16.5b.00.23`，4 GB GDDR6，满 die 3 GPC × 4 TPC = 12 TPC / 24 SM |
| 平台/系统 | AMD Athlon X4 840 / BIOSTAR Hi-Fi A70U3P（BIOS 2015-10-19）/ 8 GB；NixOS 26.11，Linux 7.3.5 CachyOS patches，nouveau + GSP-RM 570.144，Mesa 26.3.3 NVK；headless 单卡，SB off，BAR1 256 MiB |
| 工具 | 本地 main `36ee1616` build（含 #536 修复），`cargo efi-tx --locked`，sim 82 passed；`make-usbroot.sh --family 16`；2 GB microSD + EFI 分区；`efibootmgr` 条目在 BootOrder 外 + 一次性 BootNext |
| 结果 | GPC0 整行 + GPC1.TPC0 回收：7→12 TPC / 14→24 SM / 896→1536 CUDA；nouveau/NVK 逐 SM 验证 0 错误；FP32 +57–59%；热重启无 loader 回 stock |

## 读回与判读

1. **GPC/TPC 切口**：`STATUS before=[0x3f,0x31,0x30,...]`、`GPC-LEVEL DISABLE before=0x1 after=0x0`、`PES OPT 0x3→0x0`、`STATUS after=[0x30,0x30,0x30,...]`、`PTOP_FS 0x3f→0x1c`，无 DEF/CP；`TPC-EDIT` 日志与 `POST-FLR-TU11X` 读回一致。GPC0 整行禁用属 GPC 层修复，GPC1.TPC0 属 TPC 层回收，二者在本构建的两段路径下同 boot 完成并按 TU11x 标准 FLR 验证（与 Turing 需两遍 FLR 不同）。
2. **EFI 日志**：591 行完整记录（从评论代码块恢复）包含构建版本、配置、preflight、claim、GFW、FWSEC/Booter、TPC-EDIT、POST-FLR-TU11X、native GOP/chainload 等阶段；与正文表格和结果一致。只读/只写路径与 `i_know_what_i_am_doing=10` 超时确认一致；`loader.log` 非原附件字节，但行数/首尾完整。
3. **Linux 侧独立验证**：NVK 与 nouveau 读出 3 GPC/12 TPC；逐 SM 的 `gl_SMIDNV` 与结果逐位一致，10 min 负载覆盖全部 24 SM 与 PCIe/VRAM 数据完整性；这比仅 GPU-Z 更直接证明“SM 真在工作且算对”。热重启无 loader 回 stock 说明易失性，符合每 boot 重放设计。
4. **性能与时钟**：FP32 +57–59% 对应 14→24 SM（+71%）但时钟下降 7–8%，报告者归因于功耗限制；VRAM copy 仅 +5%，说明主要收益为计算 SM 数量。无锁定态 EFI 日志/系统 diag，但同机 Vulkan 基线是有效对照。
5. **限制**：单卡、单次；无显示/游戏/温度/功耗；未跑 `diag-unlock.py`；`LaneErrStat` 异常未定位；`loader.log` 为评论恢复；但作为纯成功分享证据充分，无活跃问题。

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/571>

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`comment-8281432183.md`](comment-8281432183.md) | 评论 1（`desmitry`，2027-01-01T12:53:47Z）快照：loader.log 第 1–417 行 | 47,695 | `3671c3684a2af4b1f56d6ed53881afa981eca5da7310c6cce26a8e60be4e9036` |
| [`comment-8281433187.md`](comment-8281433187.md) | 评论 2（`desmitry`，2027-01-01T12:53:50Z）快照：loader.log 第 418–591 行 | 23,874 | `649ee75305ad7e3487a3c58716bd44d921567f94c50c5b8d6acd5af77a72b9e8` |
| [`issue-571-body.md`](issue-571-body.md) | Issue #571 正文快照（UTF-8，LF） | 5,382 | `9b754785a5aaf35a0b481f3283e77c9428b7524931b1f04078aeb097078a10d1` |
| [`loader.log`](loader.log) | 由评论 1/2 的代码块还原的完整 `loader.log`（LF，591 行；非附件原件） | 71,391 | `2c24005da62a4c3a9636b24c5b6917958480380bef0ee830a6df7776b1224e7b` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |
