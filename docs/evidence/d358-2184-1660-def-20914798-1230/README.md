# D#358 评论 20914798 — GTX 1660（TU116 `10de:2184`）：单个受保护 DEF `GPC2.TPC3`；`all-off-def` 强开 22→24 SM 后 Windows `nvlddmkm` Event 153 挂死，重启恢复（2026-12-30）

来源：[Discussion #358 评论 20914798](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20914798)（报告者 `Limx1994`，2026-12-30T15:17:23Z；归档 2026-12-31）

## 结论先行

- **卡与平台**：NVIDIA GeForce GTX 1660，TU116 A1 `10de:2184`（SUBSYS `15017377`，REV A1，BDF `01:00.0`，VBIOS `90.16.25.00.5a`）；TU116 满 die 3 GPC × 4 TPC = 12 TPC / 24 SM；驱动 `32.0.16.1742`（617.42），`EnableGpuFirmware=1`（GSP 615.78.05），Win10 22H2 `19045.7943`，Intel Raptor Lake-H PCH 台式平台。
- **原厂拓扑**：**11/12 TPC = 22/24 SM**。GPC0/GPC1 各 4 TPC 全 ON；**GPC2 仅 `TPC3` 为 `[DEF]`**（受保护缺陷），GPC2 其余 3 TPC ON。`STAT_GPC=0x38`、`GR_TOPO_409604=0x06030003`（GPC_COUNT=3）、`RING_ENUM_GPC=0x3`、`PTOP_FS_STATUS=0x1`；GPC 级 `OPT_GPC_DISABLE=0`、`OPT_GPC_DEFECTIVE=0`；TPC 级 `DEFECTIVE 0x0002150c=0x00000008`、`DISABLE_CP 0x000215f4=0x00000008`；cuts：0 fuse/OFF、0 RECONF、1 个受保护 DEF。
- **日常路径（稳定，不改矩阵）**：`v2.3.0-rc7` 标准 TU11x 流程（`make-usbroot.ps1 -Family 16`，盘根无 `tx.ini`），`ssdiag 0.9.14` 判 `VERDICT [turing]: UNLOCKED (TU11x fuse-shadow state live)`，`CANARY intact`，Windows 正常无 Code 43；`loader.log` 显示 `TU11X-GEN3 SUCCESS` + clean post-Gen3 FLR + `POST-FLR verified` + transaction complete；ssdiag 仍 **11/12 TPC = 22/24 SM**。
- **诊断性强开（`all-off-def`，危险，非日常）**：盘根 `tx.ini` 写 `tpc_unlock = all-off-def`，重启走 U 盘：
  - loader 日志：`TPC-EDIT: STATUS before=[0x30,0x30,0x38] after=[0x30,0x30,0x30]`，`DEFECTIVE/DISABLE_CP` 的 `0x8` 位被清零，`RESULT OK - active TPC 11 -> 12, SM 22 -> 24`；`POST-FLR verified`、transaction complete、链回 Windows 成功。
  - **进入 Windows 后失败**：`nvlddmkm` Event 153 `"\Device\Video3 | Error occurred on GPUID: 100"` 约每 5 秒一条（20:50:12–20:50:54），黑屏/挂死；20:50:56 非正常关机（EventLog 6008，下次启动 Kernel-Power 41）。因系统不可用，未做 CUDA `%smid`/负载测试。
  - **恢复**：删除 `tx.ini` 后下一次正常引导恢复 **11/12 TPC**，显卡状态 OK、`nvidia-smi` 正常，无持久损伤。
- **同卡算力观察（报告者自测）**：标准 rc7 解锁稳定，但严格同变量 A/B（正常引导 vs U 盘解锁，均 `EnableRuntimePowerManagement=0`）显示 cuBLAS FP16 GEMM **0.580 vs 0.511 TFLOPS**、直测 `mma.sync` f32acc **0.984 vs 0.877 TFLOPS**（归一化后与 FP32 对照比值一致），SIMT FP16 11.2 / FP32 5.6 TFLOPS 满速；PCIe 原厂已是 Gen3 x8（H2D 6.6 GB/s）。报告者称 22 SM 下张量管线仍约 ÷32 量级钳制，标准 TU11x fuse-shadow 流程未带来可测张量增益。

## 判读与限制

1. **`all-off-def` 只能作为诊断**：本样本再次证明清除受保护 `DEF` 位并强行计入活跃 TPC 会在 Windows 驱动加载后引发 `nvlddmkm Event 153` / 黑屏挂死；项目不推荐、不应把 `all-off-def` 作为日常配置。EFI 的 `RESULT OK` + `POST-FLR verified` 不代表可用系统——读回与系统可用性才是判据。
2. **无原始日志/附件**：评论全部为正文转述，没有 `loader.log`、完整 `ssdiag`、`tx.ini`、Windows 事件日志原文或 GPU-Z；恢复过程由报告者文字陈述。
3. **算力观察边界**：A/B 为正常引导 vs U 盘解锁（跨启动），报告者给出 cuBLAS / `mma.sync` / SIMT 的数值对照；GTX 1660（TU116）定位本身无 RT/Tensor Core（NVIDIA 规格），标准 Turing 解锁的 Tensor/FP32-累加收益不适用于该型号，因此该观察应作为 CUDA-core/非 Tensor 路径的参考，不宜外推为所有 TU116 卡的行为。
4. **单卡单次**；未测 CUDA `%smid`、长稳、S3/S4、性能 A/B 或 GPU-Z；保护 DEF 是硬件缺陷，任何软件强开都不改变“该 TPC 可能不可靠”的事实。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Limx1994` |
| 评论 | [D#358 评论 20914798](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20914798)（2026-12-30T15:17:23Z） |
| GPU | GeForce GTX 1660，TU116 A1 `10de:2184`（SUBSYS `15017377`，REV A1，BDF `01:00.0`，VBIOS `90.16.25.00.5a`） |
| 平台 | Intel Raptor Lake-H PCH 台式平台（其余未记） |
| 系统/驱动 | Win10 22H2 `19045.7943`；`32.0.16.1742`（617.42），`EnableGpuFirmware=1`（GSP 615.78.05） |
| 工具 | nv-uefi-unlocker `v2.3.0-rc7` 标准 TU11x；`ssdiag 0.9.14`；诊断 `tpc_unlock=all-off-def` |
| 结果 | 标准：11/12 TPC = 22/24 SM（DEF 保留）；all-off-def：EFI 12/12 TPC=24/24 SM 但 Windows Event 153 挂死，删 tx.ini 重启恢复 22/24 SM |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`comment-20914798.md`](comment-20914798.md) | 评论正文原始快照（GraphQL `body`） | 2,999 | 见 `SHA256SUMS.txt` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 文件 SHA-256 清单 | — | — |

无附件；原始评论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20914798>。

## 关联

- 同 TU116 `2184` 记录：`docs/compatibility{,.en}.md` 的 TU116 行与详情；`docs/turing-tpc-unlock-matrix.md` GTX 1660 `2184` 行。
- 受保护 DEF 的同类教训（`all-off-def` 只适合诊断）：`docs/evidence/d358-tu116-1650s-all-def-1228/README.md` 及 TU116 历史样本。
- 标准 TU11x（四门 + clean post-Gen3 FLR）机制与 #487/#490 标准流程档。
