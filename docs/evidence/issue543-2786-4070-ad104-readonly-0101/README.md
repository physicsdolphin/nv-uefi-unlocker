# Issue #543 — NVIDIA RTX 4070（AD104 `10de:2786`）只读 dump：23/30 TPC = 46/60 SM，GPC0 整组禁用 + GPC1.TPC0，0 DEF（2027-01-01）

来源：[Issue #543](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/543)（报告者 `Busters-HA`，2027-01-01T01:48:43Z 提交；labels `documentation`/`report`/`ada`/`desktop`；归档 2027-01-01，0 条评论）

## 结论先行

- **只读样本，不是解锁报告**：仅管理员只读运行 `ssdiag-x86_64-windows-0.8.24.exe`；没有制盘、没有 UEFI/TX、没有 `--ovr-race` 或任何写入、未改 VBIOS、无 `loader.log`。
- **卡与平台**：NVIDIA GeForce RTX 4070 12 GB GDDR6X（AD104 `10de:2786`，SUBSYS `180010DE`，BDF `01:00.0`，VBIOS `95.04.3e.c0.57`）；AMD Ryzen 7 7700；ASUS ROG STRIX X670E-F GAMING WIFI（BIOS 3603）；Windows 11 26H2 `26300.10253`，NVIDIA 621.47（`32.0.16.2147`，LEGACY）；单桌面 GPU；Secure Boot OFF；ReBAR 16 GiB（BAR1 16384 MiB）；RTD3 默认允许。
- **只读 TPC 矩阵**：AD104 满 die 5 GPC × 6 TPC × 2 SM = 30 TPC / 60 SM。`PTOP` 报 `GPC=5 / TPC/GPC=6`；有效 5 个 GPC 行为 `GPC0 STATUS=0x3f`（整组 6 TPC 关）、`GPC1 STATUS=0x00000001`（TPC0 关）、`GPC2–4=0`；`OPT_GPC_DISABLE=0x1`（GPC0 整组 fuse 禁用）、`OPT_GPC_DEFECTIVE=0x0`；`TPC_GPC0..4_DEFECTIVE=0`、`DISABLE_CP=0`、`TPC_RECFG_ADA=0`。合计 **7 个 TPC 关、23/30 TPC = 46/60 SM**。
- **判读/门态**：`L2` 6 个活动 LTC、每 LTC 3/4 slices（仅报告者汇总，`L2_DEF_FBP` 全 0）；`FUSECTRL_PLM`、`WPR_PLM/WPR_CFG_PLM`、`XVE_*`、`FBPA_PLM` 等为 closed；`APP08_WRITE_GATE = CLOSED`；`VERDICT [ada]: NOT_UNLOCKED`。报告者按输出判定 `write path out of scope`，未尝试 OVR/写入。
- **注意原始 dump 的一处旧工具计数矛盾**：`ssdiag v0.8.24` 的逐 GPC 表打印了 `GPC5–7=0x3f` 的越界/幻影行并汇总成 `verdict: 25 TPC(s) fused off in 5 GPC(s)`，与同页 `PTOP GPC=5`、有效 5 行（`GPC0=0x3f, GPC1=0x1, GPC2–4=0`）及正文摘要 **7 TPC** 矛盾。以有效 5 GPC 行与正文摘要为准；原输出原样归档，建议用新版 `ssdiag 0.9.14` 复跑确认。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Busters-HA` |
| Issue | [#543](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/543)（2027-01-01T01:48:43Z；labels `documentation`/`report`/`ada`/`desktop`；0 评论） |
| GPU | NVIDIA GeForce RTX 4070，AD104 `10de:2786`（SUBSYS `180010DE`，BDF `01:00.0`，VBIOS `95.04.3e.c0.57`，12 GB GDDR6X，原厂未改） |
| 平台/系统 | AMD Ryzen 7 7700 / ASUS ROG STRIX X670E-F GAMING WIFI（BIOS 3603）/ 64 GB；Windows 11 26H2 `26300.10253`；NVIDIA 621.47（`32.0.16.2147`，LEGACY）；Secure Boot OFF；ReBAR ON（BAR1 16 GiB）；单 GPU |
| 工具 | `ssdiag v0.8.24`（管理员只读；从 main/rc7 方向构建，具体构建未给 SHA），无 loader/TX/写入 |
| 结果 | 只读 23/30 TPC = 46/60 SM；GPC0 整组 6 TPC（`OPT_GPC_DISABLE=0x1`，`STATUS=0x3f`）+ GPC1.TPC0（`STATUS=0x1`）；`TPC_*_DEFECTIVE=0`、`CP=0`、`TPC_RECFG_ADA=0`；`APP08_WRITE_GATE CLOSED`；`VERDICT [ada]: NOT_UNLOCKED` |

## 判读与限制

1. **只读、单卡、单次启动**：没有 EFI 执行、写入、OVR、性能、长稳、S3/S4 或游戏数据；无法据本记录推断该卡经 OVR 后的结果。
2. **版本较旧且计数行有矛盾**：`ssdiag v0.8.24` 的 `verdict: 25 TPC(s) fused off in 5 GPC(s)` 来自 `GPC5–7` 幻影 `0x3f` 行，与 `PTOP` 的 5 GPC 和正文摘要（7 TPC）不一致；归档不改动原始输出，判读采用有效 5 GPC 行与正文摘要，并建议复跑新版。
3. **切口性质**：`OPT_GPC_DISABLE=0x1` 表明 GPC0 是整 GPC fuse 禁用层（不是单个 TPC OPT 层）；GPC1.TPC0 是单 TPC OPT/OFF。按当前 Ada OVR 机制，整 GPC 禁用不是 plain RECONF OVR 的可回收对象，`TPC_RECFG_ADA` 也为 0；本卡无 plain RECONF 候选。DEF 全 0 不等于成功证明。
4. **报告正文未附独立文件**：完整 dump 以正文 `<details>` 形式给出，归档为正文快照片段；无 `loader.log`、无第二份附件。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-543-body.md`](issue-543-body.md) | Issue #543 正文快照（含完整 ssdiag dump `<details>`，UTF-8，LF） | 35,434 | `da0f22447cb2fb818afbb992c4cacde1ad770ca4abc8230e5144d3f06f11dd5d` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/543>
