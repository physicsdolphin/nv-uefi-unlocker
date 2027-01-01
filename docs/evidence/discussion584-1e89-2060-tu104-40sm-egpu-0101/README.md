# Discussion #584 — RTX 2060 6GB TU104（`10de:1e89`）直连 PCIe Gen3 x4 eGPU + rc7 内置 FAT32：30→40 SM / 2560 CUDA，GPC0 DEF 跳过（2027-01-01）

来源：[Discussion #584](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/584)（报告者 `nairyuuu`，2027-01-01T15:25:35Z 提交；0 条评论；完整 `loader.log` 经 Gist 提供，正文无附件）

## 结论先行

- **成功报告（完整 `loader.log` + 系统内 CUDA 读回 + 3DMark）**：**NVIDIA GeForce RTX 2060 6GB（TU104，`10de:1e89`，SUBSYS `134D10DE`，BDF `04:00.0`，VBIOS `90.04.63.40.b7`，160 W 默认 / 180 W 最大）**，以**直连 PCIe Gen3 x4 eGPU**（AMD 根口 `1022:1634`，非 Thunderbolt）接在 Lenovo ThinkPad（Ryzen 7 5700U，因 CPU core10 不稳使用 `numproc=10`；24 GB DDR4-3200；BIOS `R1OET48W 1.27`）上。
- **平台/工具**：Windows 11 26H2 `26300.10251` / NVIDIA 617.42（`32.0.16.1742`）**LEGACY 模式**（`EnableGpuFirmware` 未设）、HVCI OFF、Secure Boot OFF；官方 **v2.3.0-rc7**（zip SHA-256 `679641cc…`），`make-usbroot.ps1 -Family tu10x`（BADGE 本地 DriverStore 617.42 fwimage + all-gates 12-write payload）；内置 1 GiB FAT32 数据分区（GPT Disk 1）+ 纯 UEFI 链载 Windows Boot Manager；`tx.ini`：`gpc_unlock = all-off`、`tpc_unlock = all-off`。
- **开核结果**：满 die TU104 6 GPC × 4 TPC = 24 TPC / 48 SM；本卡 **GPC0 原厂 fuse `DEFECTIVE/DISABLE_CP=0xf`，`all-off` 安全跳过 GPC0**；GPC1–GPC5 各 1 个健康 OFF（`OPT=[0xf,0x1,0x1,0x1,0x1,0x1,0x0]`，`DEF=CP=0`）全部回收 → **`OPT after=[0xf,0,0,0,0,0,0]`、`STATUS after=[0x3f,0x30,0x30,0x30,0x30,0x30,0x0]`，15→20 TPC / 30→40 SM / 1920→2560 CUDA（+33.3%）**；`GPC_LEVEL DISABLE before=after=0x1`、`STAT_GPC=0x1`、`PTOP_FS=0x3f` 不变（GPC0 保留 DEF）。
- **EFI 读回**：`TPC-EDIT: RESULT OK - active TPC 15 -> 20, SM 30 -> 40`；`EN_SW_OVERRIDE=1`、8 个 PLM 门保持开启；`SS0=0x88888888`、`SS1=0x8`、`QUADRO=0x03900888`、`READOUT_0=0x3c0`；`CANARY-PRE 0/0` → `CANARY-SET 0x0164c0de/0x0165cafe` 读回 OK；`TX: stock signature restored`；`FLR skipped`（Turing FEAT PLM 不跨 FLR，解锁按原样交棒）；`HANDOFF-PCI` 与链载进入 Windows。
- **系统内验证**：`nvcuda.dll` `cuDeviceGetAttribute` 确认 **40 SM / 2560 CUDA**（320 Tensor / 40 RT）；3DMark Time Spy stock 160 W / 显存 0 MHz OC：**Graphics Score 8,235**，无崩溃/TDR，最高 GPU 温度约 **74°C**；ReBAR 本次未启用。
- **限制**：单卡单次；eGPU 为 Gen3 x4（非 x16）；无锁定态性能 A/B（仅解锁态 Time Spy）；无长稳/S3/S4/其他游戏；无 PROM hash；`loader.log` 来自 Gist（709 行，82,229 B）而非 issue 附件；日志中 `non_overridable_dropped=2`、`DSOV=0xbadf5040 (forced=true)` 属已知形态，结果由 `RESULT OK`/读回确认。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `nairyuuu` |
| Discussion | [D#584](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/584)（2027-01-01T15:25:35Z；0 评论；Gist `loader.log`） |
| GPU | RTX 2060 6GB，TU104 `10de:1e89`，SUBSYS `134D10DE`，BDF `04:00.0`，VBIOS `90.04.63.40.b7`，160 W 默认 / 180 W 最大；满 die 24 TPC / 48 SM |
| 平台/系统 | Lenovo ThinkPad / Ryzen 7 5700U（`numproc=10`）/ 24 GB DDR4-3200 / BIOS `R1OET48W 1.27`；Win11 26H2 `26300.10251` / 617.42 LEGACY；HVCI off、SB off |
| 连接/引导 | 直连 PCIe Gen3 x4 eGPU（AMD root port `1022:1634`）；内置 1 GiB FAT32 数据分区（GPT Disk 1）+ 纯 UEFI 链载 Windows Boot Manager |
| 工具 | 官方 `v2.3.0-rc7`；`tu10x` BADGE（本地 DriverStore 617.42 fwimage + all-gates 12-write payload）；`tx.ini` `gpc_unlock=all-off`、`tpc_unlock=all-off` |
| 结果 | GPC0 DEF 跳过，GPC1–5 五个健康 OFF 回收：15→20 TPC / 30→40 SM / 2560 CUDA；SS+Quadro 解锁；CUDA 读回 40 SM；Time Spy 8,235 / 74°C |

## 读回与判读

1. **GPC/TPC 切口**：原厂 `OPT=[0xf,0x1,0x1,0x1,0x1,0x1,0x0]`、`DEFECTIVE=DISABLE_CP=[0xf,0,0,0,0,0,0]`；`gpc_unlock=all-off` 解析 `resolved_unlock=[0x0,0x1,0x1,0x1,0x1,0x1,0x0]`，但 GPC0 因 `DEFECTIVE/CP=0xf` 不可回收，GPC-level 保持 `0x1`；GPC1–5 各回收一个 TPC，`STATUS` 各由 `0x31` → `0x30`，`active_tpcs=15→20`、`active_sms=30→40`，`GR_TOPO=0x6030005`、`RING_ENUM_GPC=0x5` 不变。与 #469/#415 的 TU104 形态一致：健康 TPC 回收，DEF 整组保留。
2. **EFI 读回链路**：`RESULT OK` + `EN_SW_OVERRIDE=1` + 8 门 keep-open + `SS0/SS1` + `QUADRO 0x03900888`/`READOUT_0 0x3c0`；`TX: stock signature restored`、`FLR skipped`、`CANARY-SET` 读回 OK、`HANDOFF-PCI` 设备配置可见、链回 Windows Boot Manager。`non_overridable_dropped=2`、`DSOV=0xbadf5040 (forced=true)` 为已知日志形态。
3. **系统内验证**：`cuDeviceGetAttribute` 报 40 SM/2560 CUDA，与 EFI 拓扑一致；3DMark Time Spy 8235 显卡分 160 W stock 无 TDR、74°C，证明新 SM 可在实际 3D 负载下工作；无锁定态基线，不能量化本次 +33.3% 核心对 Time Spy 的净收益。
4. **平台意义**：这是 TU104 RTX 2060 `1e89` 首个直连 PCIe Gen3 x4 eGPU（非 Thunderbolt）成功记录，也是内置 FAT32 数据分区免 U 盘形态的新样本；与本仓“仅易失、每 boot 重放”模型一致，无 VBIOS/ESP 修改声明。
5. **限制**：单卡单次、无 A/B/长稳/S3/S4/PROM hash；eGPU Gen3 x4 带宽限制；`loader.log` 由 Gist 提供而非 issue 附件；ReBAR 未启用。纯成功分享，无活跃问题。

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/584>

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`discussion-584-body.md`](discussion-584-body.md) | Discussion #584 正文快照（UTF-8，LF） | 9,103 | `f5dcccb4383bd5f2d8d1074c4e3da84aec3eb2b8d415ce53c3a4e226b4e60294` |
| [`loader.log`](loader.log) | 报告者 Gist 附件 `loader.log` 原始字节（LF，709 行） | 82,229 | `dc3e01799b0f50281f1d8b73f936ab8a8f64c305d936f3b6238e462678f9d029` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |
