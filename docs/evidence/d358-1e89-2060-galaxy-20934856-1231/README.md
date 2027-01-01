# D#358 评论 20934856 — Galaxy RTX 2060（TU104 `10de:1e89`）：GPU-Z 3072 shaders / ssdiag 24/24 TPC = 48/48 SM `UNLOCKED`（2026-12-31）

来源：[Discussion #358 评论 20934856](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20934856)（报告者 `cnbluefire`，2026-12-31T04:40:51Z；归档 2026-12-31）

## 结论先行

- **评论正文**：只有“RTX2060，感谢！太爽了” + 两张截图，无其他说明。
- **GPU-Z 2.72.0 截图**：NVIDIA GeForce RTX 2060，GPU **TU104** A1，12 nm，545 mm²，2018-08-20，13,600M；BIOS `90.04.63.40.DE`；Subvendor **Galaxy**；Device ID `10DE 1E89 - 1B4C 134D`；**ROPs/TMUs 48 / 192**，**Shaders 3072 Unified**；PCIe x16 3.0 @ x16 3.0；GDDR6 Micron 6,144 MB / 192-bit / 336.0 GB/s；驱动 `32.0.16.3020 (NVIDIA 630.20) DCH / Win11 64`（Driver Date 2026-09-29，Beta）；GPU 1365 / Mem 1750 / Boost 1710 MHz；**Resizable BAR Disabled**。
- **ssdiag 截图**（终端文字截图，非原始文本文件）：
  - `TPC die: TU104 (PMC_BOOT_0=0x164000a1 die=0x164; 6 GPC x 4 TPC x 2 SM = 24 TPC / 48 SM full die)`
  - `[PASS] TPC reverse shadow: active_tpcs=24 active_sms=48 (EN_SW_OVERRIDE=0x00000001; TU104 full-die ...)`
  - GPC0–GPC5 全部 `STATUS=0x00000030`、`OPT=0`、`CTRL=0`、`DEFECTIVE=0`、`DISABLE_CP=0`；`STAT_GPC=0x00000000`、`PTOP_FS_STATUS(0x022470)=0x0000001c`；
  - 矩阵：每 GPC `[ON][ON][ON][ON]` = 4 TPC / 8 SM，**total 24/24 TPC active = 48/48 SM**；`cuts: 0 fuse/OFF, 0 RECONF, 0 DEF protected DEF`；
  - `[FAIL] ReBAR: BAR1 base=0x7fe0000000 aperture=256 MiB live_idx=8 (0xbc0=0x00000801 cap_idx=8/8)`；
  - `VERDICT [turing]: UNLOCKED (override values live)`；`CANARY: intact + SS live - no reset, nothing rewrote the state after handoff`；`driver service removed (remove-when-done)`。

## 判读与限制

1. **只有两张截图**：评论未提供 `loader.log`、`ssdiag` 原始文本、`tx.ini`、loader 版本/载荷哈希、`tx` 启动路径或解锁前矩阵；无法确认 48/48 SM 是标准 rc7 解锁、`tpc_unlock`/`gpc_unlock` 两段流程，还是原本就接近满 die（只能确认最终读回为 24/24 TPC = 48/48 SM 且 `UNLOCKED`）。
2. **型号/身份**：`10de:1e89` 是已有的 TU104 版 RTX 2060（“KO 大 die”特殊品）ID，本样本 Subvendor 为 Galaxy、SUBSYS `1B4C:134D`、VBIOS `90.04.63.40.DE`；与 #137/#201/#219（EVGA）/ #415（Palit）/ #469（ASUS）为不同板卡样本。
3. **ReBAR 失败**：BAR1 仍 256 MiB（`live_idx=8`、`cap_idx=8/8`）；这是该卡的正常/未扩结果，不代表 SM 解锁失败。
4. **无性能/稳定性/正确性测试**：无 CUDA `%smid`、GEMM、长稳、S3/S4、功耗/温度数据；单卡单次；驱动版本为 630.20 Beta（其他样本多用 621.47）。
5. 截图显示 48 ROP / 192 TMU / 3072 Unified；驱动已枚举满 TU104 规格。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `cnbluefire` |
| 评论 | [D#358 评论 20934856](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20934856)（2026-12-31T04:40:51Z） |
| GPU | Galaxy GeForce RTX 2060，TU104 A1 `10de:1e89`（SUBSYS `1B4C:134D`，VBIOS `90.04.63.40.DE`，6 GB GDDR6 192-bit） |
| 系统/驱动 | Windows 11 64；NVIDIA 630.20 Beta（`32.0.16.3020`）；ReBAR Disabled |
| 工具 | GPU-Z 2.72.0；ssdiag（版本未截出，截图终端） |
| 结果 | 24/24 TPC = 48/48 SM；`VERDICT [turing]: UNLOCKED`；canary intact；ReBAR 256 MiB 失败 |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`comment-20934856.md`](comment-20934856.md) | 评论正文原始快照（GraphQL `body`，仅 2 行 + 两个附件链接） | 346 | 见 `SHA256SUMS.txt` |
| [`gpuz-rtx2060.png`](gpuz-rtx2060.png) | GPU-Z 2.72.0 截图（386×537；TU104 `1E89`、3072 Unified、48/192、630.20 Beta、ReBAR Disabled） | 52,889 | 见 `SHA256SUMS.txt` |
| [`ssdiag-tu104-48sm.png`](ssdiag-tu104-48sm.png) | ssdiag 终端截图（993×572；24/24 TPC = 48/48 SM、UNLOCKED、canary intact、ReBAR FAIL 256 MiB） | 634,690 | 见 `SHA256SUMS.txt` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — | — |

原始附件链接：[GPU-Z](https://github.com/user-attachments/assets/d7b843cf-91a7-42de-9efd-dfcbe8b5a66f)、[ssdiag 截图](https://github.com/user-attachments/assets/c933176e-8354-426f-b3dc-4cebc6287081)。

## 关联

- 同 ID `1e89` 既有实机点：#137（EVGA 2060 KO Ultra 首个 ✅）、#201（NVVDD OCP 电流墙）、#219（v2.1.11 完整日志）、#415（Palit 两段式 FLR GPC0 复活 30→44 SM）、#469（ASUS 30→48 SM + Time Spy）；本评论新增 **Galaxy / 630.20 Beta** 的 48/48 SM 截图样本。
- 兼容性矩阵：`docs/compatibility{,.en}.md` TU104 行；`docs/community-reports{,.en}.md`。
