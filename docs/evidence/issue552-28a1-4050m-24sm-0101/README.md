# Issue #552 — RTX 4050 Laptop（AD107 `10de:28a1`）：rc7 标准形态 20→24 SM / 3,072 CUDA（2027-01-01）

来源：[Issue #552](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/552)（报告者 `Duldahar`，2027-01-01T07:20:36Z 提交；labels `documentation`, `report`, `ada`, `mobile`；0 条评论；正文仅 1 张 GPU-Z 截图，无其他附件）

## 结论先行

- **标准 4050 Laptop 解锁形态**：解锁后 GPU-Z 2.72.0 截图（[`gpuz-after.png`](gpuz-after.png)）显示 NVIDIA GeForce **RTX 4050 Laptop GPU**、AD107 A1、Device ID `10DE 28A1 - 10DE 0000`、VBIOS `95.07.16.00.23`、**3072 Unified Shaders**（= 24 SM，满血 AD107 的 12/12 TPC 形态）、48 ROP / 96 TMU、6,144 MB GDDR6 Samsung 96-bit（192.0 GB/s）、驱动 `32.0.16.2147`（621.47 DCH / Win10 64）、GPU clock 1785 MHz / Memory 2000 MHz / Boost 2130 MHz、PCIe x8 4.0 @ x4 4.0、Resizable BAR Disabled、CUDA/OpenCL/DirectCompute/DirectML/RTX/PhysX/OpenGL 4.6 标志正常。
- **与既有 `28a1` 样本的关系**：报告标题称“4050M 直接变 4060 6G”，实际是 4050 Laptop 的 SM/CUDA 数从 2,560（20 SM）恢复到 3,072（24 SM），与 RTX 4060 Laptop 同为 3072 Shaders，但显存仍是 4050 的 **6 GB / 96-bit**（不是 4060 的 8 GB / 128-bit），故“4060 6G”是口语化表述。形态与 [D#483](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/483)（MSI Thin GF63 12VE，28a1，OVR race 回收两个 plain RECONF，20→24 SM / 3072 CUDA）一致，为 `28a1` 的第二个公开样本。
- **工具**：正文 `Tool version` 仅写 `v2.3.0-rc7`；未记录具体 zip/EFI/payload 哈希或 `ssdiag` 版本。
- **操作与证据边界**：正文 `Procedure`、`EFI execution result`、`In-OS verification`、`Raw evidence` 四栏均只写“豆包自己操作的”，未附 `loader.log`、`ssdiag` 输出、`tx.ini`、解锁前 GPU-Z 截图或性能数据。因此只能确认**解锁后 GPU-Z 单点**显示 3,072 Shaders / 24 SM；无法从本 issue 独立确认解锁方式（UEFI TX + `ssdiag --ovr-race` 或其它本地流程）、寄存器读回、canary/重置生存、稳定性和性能。

## 判读与限制

1. **证据等级：单张解锁后 GPU-Z 截图**。无解锁前对照截图，20→24 SM 的“前态 20 SM”来自 4050 Laptop 的标准原厂规格/同 ID D#483 形态，不是本 issue 截图自身证明；截图仅显示 3072 Unified、48 ROP / 96 TMU、GPU-Z 顶部型号仍为 RTX 4050 Laptop GPU（未改卡名义型号）。
2. **缺少平台字段**：仅标题写“U 是 12 代魔改，第二通道只能 4.0x4”；GPU-Z `Bus Interface` 为 `PCIe x8 4.0 @ x4 4.0`，与标题一致。CPU 具体型号、主板/BIOS、Windows build、Secure Boot/HVCI/RTD3、显示连接（MUX/独显直连/混合）及内存速率均未记录。
3. **无 EFI/系统内日志**：报告者没有提供 loader/TX 事务阶段记录、`FINAL`、FLR 后读回、TBI/Quadro/SS 寄存器值或 `ssdiag` 判定；不能区分核心回收与 SS 解锁是否都执行，也不能独立验证 24 SM 调度覆盖或计算正确性。GPU-Z 的 `Resizable BAR Disabled` 只说明该机当前 ReBAR 关闭，不影响本次核心数观测。
4. **归档范围**：镜像报告者公开的正文原始 Markdown 与唯一截图 `gpuz-after.png`（905×1196 RGBA，110,642 B）；截图为公开 GitHub user-attachment，按原字节保存并计入 `SHA256SUMS.txt`。
5. **无性能/长稳/睡眠验证**：正文未给计算基准、游戏性能、功耗温度、长期稳定性或 S3/S4 数据；不能把 +20% 理论 CUDA 核心增量当实测性能增益。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Duldahar` |
| Issue | [#552](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/552)（2027-01-01T07:20:36Z；labels `documentation`, `report`, `ada`, `mobile`；0 评论；1 张图片附件） |
| GPU | NVIDIA GeForce RTX 4050 Laptop GPU，AD107 A1 `10de:28a1`（SUBSYS/Subvendor `10DE:0000`，VBIOS `95.07.16.00.23`，6 GB GDDR6 Samsung 96-bit / 192.0 GB/s，未改卡名义型号） |
| 平台 | 标题称 12 代魔改 CPU、第二通道/总线 `4.0 x4`（GPU-Z `PCIe x8 4.0 @ x4 4.0`）；其余 CPU/主板/BIOS/Windows build/安全项/显示路由未记录；驱动 `32.0.16.2147`（621.47） |
| 工具 | 正文标 `v2.3.0-rc7`（未附哈希/日志） |
| 结果 | GPU-Z 截图 3072 Unified Shaders / 24 SM / 48 ROP / 96 TMU；标准 4050M 20→24 SM（满血 AD107 12/12 TPC）形态；无 `ssdiag`/`loader.log`/性能/长稳数据 |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-552-body.md`](issue-552-body.md) | Issue #552 正文原始快照（UTF-8，无结尾换行；含截图链接与四栏“豆包自己操作的”） | 597 | `ded54f2d0ea4f4d7fc1f94325d2e3e0b88cc8cf7a17682bf635ed95356481e42` |
| [`gpuz-after.png`](gpuz-after.png) | Issue 正文唯一截图：TechPowerUp GPU-Z 2.72.0（905×1196 RGBA，解锁后 3072 Unified / 24 SM） | 110,642 | `f596e508d72908127aa75f10060afa829e38f36583fb642e42f2c8d820724327` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/552>
原始截图链接：<https://github.com/user-attachments/assets/818c8247-cbe7-4853-a0c8-bedde2d3a2f0>

## 关联

- 同 ID `28a1` 完整现场：[D#483](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/483)（MSI Thin GF63 12VE；rc7 标准 Ada 解锁 + `ssdiag 0.9.14 --ovr-race --sync-wpr --select 10de:28a1` 回收两个 plain RECONF，`20→24 SM / 3,072 CUDA`，完整 ssdiag/GPU-Z）；证据 [discussion483-28a1-4050l-msi-gf63-1231](../discussion483-28a1-4050l-msi-gf63-1231/README.md)。
- 同 ID/同形态兼容性行：`docs/compatibility{,.en}.md` AD107 `4050 Laptop 28a1`。
