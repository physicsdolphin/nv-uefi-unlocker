# Discussion #483 — MSI Thin GF63 12VE RTX 4050 Laptop（AD107 `10de:28a1`）：标准 Ada 解锁 + Windows OVR race，20→24 SM / 2560→3072 CUDA（2026-12-31）

来源：[Discussion #483](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/483)（报告者 `nikkorelox6`，2026-12-31T05:13:05Z 提交，Q&A 分类；归档 2026-12-31，0 评论）

## 结论先行

- **平台/卡**：MSI Thin GF63 12VE（i5-12450H，BIOS `E16R8IMS.111`，40 GB DDR4-3200），NVIDIA GeForce RTX 4050 Laptop GPU（AD107，`10de:28a1`，MSI SUBSYS `1462:13b6`，VBIOS `95.07.16.00.e4`，6 GB GDDR6 96-bit / 192 GB/s），Windows 11 + 驱动 621.47（Legacy）。
- **厂态基线**：**10/12 TPC = 20/24 SM = 2,560 CUDA**。`STATUS=[0x31,0x31,0x30]`、`RECONF=[0x1,0x1,0x0]`、`OVR=[0x0,0x0,0x0]`；两个健康 plain RECONF 候选为 `GPC0.TPC0` 与 `GPC1.TPC0`；`DEFECTIVE=[0,0,0]`、`DISABLE_CP=[0,0,0]`、`OPT_GPC_DISABLE=0`、`OPT_GPC_DEFECTIVE=0`，3 个 GPC 均启用。
- **过程**：报告者用项目 builder 生成 USB 安装（报告称 10 文件约 19.3 MB，builder 完成 SHA-256 校验，未手改载荷；**未记录精确 release 归档版本与 SHA-256**），FAT32 U 盘 `F:\`（Disk 2 partition 2，2 GB，MBR signature `67b2ff06`）的 `\EFI\BOOT\BOOTX64.EFI` 启动；Secure Boot OFF、BitLocker 关闭、ReBAR 8192 MiB、HVCI OFF、Vulnerable Driver Blocklist ON；用 `disable-rtd3.ps1` 设置 `EnableRuntimePowerManagement=0`。先完成标准 Ada SS/Tensor 解锁，再在 Windows 执行 `ssdiag-x86_64-windows-0.9.14.exe --ovr-race --sync-wpr --select 10de:28a1`。报告称 `RECONFIG_PLM 0x8200d8=0xffffffff`（OVR 条件满足），自动选中 GPC0/GPC1 两个 plain RECONF 候选，完成后移除临时驱动服务。
- **最终读回**（报告者贴出的 ssdiag 输出）：`FUSE PLM` 块 `0x8200d8=0xffffffff`；`STATUS=[0x30,0x30,0x30]`、`OPT=[0,0,0]`、`CTRL=[0,0,0]`、`STAT_GPC=0x00000ff8`；`DEFECTIVE=[0,0,0]`、`DISABLE_CP=[0,0,0]`、`RECONF=[0x1,0x1,0x0]`、`OVR=[0x1,0x1,0x0]`、`OPT_GPC_DISABLE=0`、`OPT_GPC_DEFECTIVE=0`；GPC0/GPC1/GPC2 各 `[ON][ON][ON][ON]` = 4 TPC / 8 SM，**12/12 TPC = 24/24 SM**，`cuts: 0 fuse/OFF, 0 RECONF, 0 DEF protected defect`；`[PASS] TPC scan: active=12/12 TPC = 24/24 SM`；`[PASS] ReBAR: BAR1 base=0x6000000000 aperture=8192 MiB live_idx=13`；`VERDICT [ada]: UNLOCKED (override values live)`；`CANARY: intact + SS live`（no reset）。
- **GPU-Z 2.71.0 截图**：`NVIDIA GeForce RTX 4050 Laptop GPU`，GPU `AD107`，Revision `A1`，BIOS `95.07.16.00.E4`，Subvendor `MSI`，Device ID `10DE 28A1 - 1462 13B6`，**3072 Unified Shaders**、48 ROP / 96 TMU，6,144 MB GDDR6 Samsung 96-bit / 192.0 GB/s，Driver `32.0.16.2147 (NVIDIA 621.47) DCH / Win11 64`，Resizable BAR Enabled。第二张系统信息截图同样显示 `3072/24/96`（SH/RT/TC）、`AD107M/GN21-X2`、6.00 GB GDDR6、96-bit，Windows 11 Professional Workstation Build 22621.4317 (22H2)，UEFI Boot。
- **结果**：两个先前禁用的 TPC 均被 override，CUDA 核心 **2560→3072（+20%）**，SM 20→24，TPC 10→12；显存/位宽/带宽/ROP/TMU 不变（6 GB / 96-bit / 192 GB/s / 48 ROP / 96 TMU）。

## 判读与限制

1. **与 #369 同型的 AD107 `28a1` 现场样本**：#369 是 `28e1` 4050 Laptop 的 10/12→12/12 TPC OVR 成功；本讨论是 `28a1`（MSI GF63 12VE）标准 Ada 解锁 + `--ovr-race --sync-wpr` 回收两个 plain RECONF TPC 的另一独立点，且给出了最终 ssdiag 的 `RECONF`/`OVR`/`STATUS` 矩阵与 GPU-Z 3072 shader 交叉。
2. **没有性能 A/B、CUDA 应用正确性或长稳**：报告者明确未做受控 stock-vs-unlocked 游戏基准、未独立跑 CUDA 应用验证、未测解锁后 CUDA 负载正确性、未做长时间游戏稳定性；+20% 是 CUDA 核心理论增量，不是实测性能倍率。
3. **证据层级**：有两张截图和讨论正文中的最终 ssdiag 文本；**没有**完整原始 `ssdiag` 文件、`loader.log`、`tx.ini` 或 EFI 阶段读回附件（正文称 builder 产物 10 文件约 19.3 MB，但未附）。标题写 `v2.3.0-rc7（pre-release）`，正文却注明精确 release 归档版本/SHA-256 未记录；应把版本保留为报告者自述。
4. **单卡/单次/单配置**；未提供 `Display Attached` 的显示路由细节（正文称此前报 `Display Attached: No`，精确显示连接/iGPU 配置未记录），不能据此外推到所有混合输出/MSI 机型。
5. **未验证项照原样保留**：无法从现有证据确认长期稳定性、S3/S4、重启后易失行为、其他工作负载；ReBAR 8192 MiB 在解锁后仍工作。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `nikkorelox6` |
| 讨论 | [#483](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/483)（Q&A；0 评论） |
| 笔记本 | MSI Thin GF63 12VE；i5-12450H；BIOS `E16R8IMS.111`；40 GB DDR4-3200 |
| GPU | GeForce RTX 4050 Laptop GPU，AD107，`10de:28a1`，SUBSYS `1462:13b6`，VBIOS `95.07.16.00.e4`，6 GB GDDR6 96-bit |
| OS / 驱动 | Windows 11；NVIDIA 621.47 Legacy |
| 工具 | `ssdiag 0.9.14`；讨论标题自述 `v2.3.0-rc7 (pre-release)`，正文未记录精确归档版本/SHA |
| 启动 | FAT32 U 盘 `F:\`（Disk 2 partition 2，2 GB，MBR `67b2ff06`），`\EFI\BOOT\BOOTX64.EFI`；Secure Boot OFF；BitLocker off；ReBAR 8192 MiB；HVCI OFF；RTD3 经 `disable-rtd3.ps1` 关闭；VBS/SDEV 未确认 |
| 拓扑 | 厂态 10/12 TPC = 20/24 SM；plain RECONF `GPC0.TPC0`、`GPC1.TPC0`；最终 12/12 TPC = 24/24 SM |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`discussion-483-body.html`](discussion-483-body.html) | 讨论正文原始快照（GraphQL `body`，含 CRLF 与内嵌 HTML） | 11,229 | `69ccce1f5b96f03074f1f7ce4039eeecc573061b1eb44396d9b3b5d5be5d0007` |
| [`gpuz-rtx4050.gif`](gpuz-rtx4050.gif) | GPU-Z 2.71.0 截图（GIF 原始字节；3072 Unified、`10DE 28A1 - 1462 13B6`、621.47、ReBAR Enabled） | 17,482 | `49b062c54db8b6b2659115fa12f1c4a67e3a3e085c59b70258e016c8c872ac36` |
| [`gpu-info.png`](gpu-info.png) | 系统信息截图（`AD107M/GN21-X2`、3072/24/96、6 GB GDDR6、Win11 22621.4317 UEFI Boot） | 19,969 | `b6e534eea5cff08db0d991a517f5ad7d040a20af12d785ba0b0134e7a3b76d59` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — | — |

原始附件链接：[GPU-Z 截图](https://github.com/user-attachments/assets/52a8b0b6-a53d-49b9-8fbf-4853c659b930)（GIF）、[系统信息截图](https://github.com/user-attachments/assets/80b135f2-f62c-4d47-a3aa-a167535afd97)（PNG）。

## 关联

- AD107 `28e1`（4050 Laptop）首个 OVR 现场：[#369](../issue369-4050l-28e1-ad107-ovr-1228/README.md)。
- AD107 `28e0` 满 die Tensor 样本：[D#431](../discussion431-4060l-ad107-1230/README.md)。
- 兼容性矩阵：`docs/compatibility{,.en}.md` 的 AD107 `28a1` 与 4050 Laptop 条目。
