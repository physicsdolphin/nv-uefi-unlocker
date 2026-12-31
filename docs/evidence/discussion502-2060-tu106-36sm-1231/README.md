# Discussion #502 — RTX 2060（TU106）TPC 解锁成功：1920→2304 shaders / 30→36 SM，Bright Memory 65→70 FPS（2026-12-31）

来源：[Discussion #502](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/502)（报告者 `Cielight0`，2026-12-31T11:48:53Z 提交；General；归档 2027-01-01，0 条评论，1 张截图附件）

## 结论先行

- **成功报告（应用层）**：RTX 2060 6 GB（TU106，6 GB GDDR6 / 192-bit）用官方 **v2.3.0-rc7** EFI U 盘运行，`tx.ini` 为 `i_know_what_i_am_doing = 5` + `tpc_unlock = all-off`；1920 → **2304 shaders**（+384，+20%，36 SM），GPU-Z 确认 2304 active shaders，启动无阻塞错误。
- **性能**：Bright Memory 65 → 70 FPS（约 +7.7%），报告者称受原厂功耗墙与散热限制；显存仍 6 GB / 192-bit，未改 VBIOS。
- **未成立尝试**：`tx.ini` 的 `rebar_then_tx = 1` 使 EFI payload 拒绝启动（附一张错误截图）。
- **限制**：正文未记录 PCI Device ID / SUBSYS / VBIOS / 主板 / CPU / OS 与驱动版本、loader 版本哈希、`loader.log`、`ssdiag` 或寄存器读回；仅有 GPU-Z 结论、游戏 FPS 单次数据和 1 张截图。应用层成功不能替代读回判据；单卡单次，无长稳/S3/S4/功耗/温度/其他游戏数据。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Cielight0` |
| 讨论 | [D#502](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/502)（General；2026-12-31T11:48:53Z；0 评论；1 张附图） |
| GPU | NVIDIA GeForce RTX 2060，TU106，6 GB GDDR6 / 192-bit（PCI ID / SUBSYS / VBIOS 未记录） |
| 工具 | 官方 `v2.3.0-rc7`（EFI USB）；`tx.ini`：`i_know_what_i_am_doing = 5`、`tpc_unlock = all-off`；未记录哈希/构建时间 |
| 结果 | 1920 → 2304 shaders（+384，36 SM），GPU-Z 确认；Bright Memory 65 → 70 FPS（约 +7.7%）；`rebar_then_tx = 1` 时 EFI 拒绝启动 |

## 判读与限制

1. **未提供 PCI ID / 寄存器读回**：无法从本报告确定具体 SKU（如 `1f08` 等）、切口位置或 `STATUS/OPT` 形态，只能按“TU106 RTX 2060 6 GB，rc7 `all-off` 30→36 SM”的社区应用记录归档。
2. **应用层数据**：Bright Memory 单次 FPS 对比（65→70）非固定场景/固定画质/多次重复测量，且同时受功耗墙与散热影响；没有 Tensor/计算基准、时钟/功耗/温度采样。
3. **ReBAR 失败项**：`rebar_then_tx = 1` 导致 EFI 拒绝启动，报告者未提供 `loader.log`；不能据此判断是本次卡/平台/版本问题，也不能推断 ReBAR 在 Turing 上整体不可用。
4. **与同族报告的关系**：#515（`1f51` 移动 30→36）、#516（`1f08` 30→36）、#460（`1f08` 30→34，1 DEF 保留）均为 TU106 `tpc_unlock=all-off` 回收健康 OFF 切口的实例；本报告补一个应用层游戏数据点，但缺少 ID 与读回。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`discussion-502-body.md`](discussion-502-body.md) | Discussion #502 正文快照（UTF-8，LF） | 1,708 | `90456eed1b90989d067134fc614c7eea254539abc003621dd4b59d847355bf93` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/502>
