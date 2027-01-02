# Discussion #625 — INNO3D GTX 1650（TU106 `10de:1f0a`）：单张 GPU-Z 截图显示 2304 CUDA / 36 SM（2027-01-01）

来源：[Discussion #625](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/625)（Show and tell；报告者 `IgorBalzana`，2027-01-01T21:31:03Z 提交；0 条评论；labels `documentation`, `report`, `TU10X`, `desktop`；正文仅一张截图；归档 2027-01-02）。

## 结论先行

- **截图内容（GPU-Z 2.72.0）**：INNO3D GeForce GTX 1650，GPU **TU106 A1**（12 nm / 445 mm²），Device ID **`10DE 1F0A - 1771 145C`**，VBIOS **`90.06.6F.00.82`**，**2304 Unified Shaders**（对应 36 SM 满 TU106）、32 ROP / 144 TMU、4 GB GDDR6 Hynix 128-bit 192 GB/s、GPU 1410 MHz / Mem 1500 MHz / Boost 1635 MHz、驱动 `32.0.16.2147`（621.47）Win10 64、Resizable BAR Disabled、PCIe x16 2.0 @ x8 2.0。标题 `GTX 1650 INNO3D UNLOCKED`。
- **判读**：截图证明 Windows 驱动与 GPU-Z 识别到 2304 shaders / 36 SM 的 `1f0a`；这高于 GTX 1650 常见 896 CUDA 的出厂规格，但本讨论**没有任何文字过程、`loader.log`、`ssdiag`、`tx.ini`、EFI/版本或解锁前截图**，无法确认所用工具/载荷/事务路径、是否保留 canary、Tensor/Quadro 状态、以及相比该卡出厂状态的增量；仅作独立截图级样本归档。
- **低功耗/低链路状态**：GPU-Z 截图显示 PCIe x16 2.0 @ x8 2.0、核心 1410 MHz、显存 1500 MHz；未提供负载下时钟/功耗/温度或性能数据。

## 文件清单

| 文件 | 说明 |
| --- | --- |
| `discussion-625-body.md` | 讨论正文快照（仅图片 HTML） |
| `gpuz.png` | 报告者 GPU-Z 2.72.0 截图（395×533） |
| `SHA256SUMS.txt` | 本目录文件 SHA-256 清单 |

## 限制条件

- 截图级弱证据：无 loader.log / ssdiag / tx.ini / EFI 版本 / payload hash / 解锁前基线 / 评论补充。
- 单卡单次；无性能、数值正确性、长稳、睡眠/S3/S4、PROM hash。
- 不能确认使用的是标准 TU106 流程、all-off 解锁还是 raw/OVR 等路径；不外推到其他 `1f0a` 卡。

## 关联

- 同 `1f0a` 完整样本：#642（满 14→36 SM，loader+ssdiag）、#647（B85M + ECAM ReBAR）、#681（22/36 SM 截图）、#637（14→24 SM GSP on/off）。
- 文档：`docs/compatibility{,.en}.md` TU106 节、`docs/community-reports{,.en}.md`。
