# Issue #505 — RTX 3070 Laptop（GA104M，标题 `10de:249d` / 正文与 GPU-Z `10de:24dd`）只读 20/24 TPC = 40/48 SM（2026-12-31）

来源：[Issue #505](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/505)（报告者 `Algis123-prog`，2026-12-31T12:12:36Z 提交；labels `documentation`/`report`/`ampere`/`mobile`；归档 2027-01-01，2 条评论）

## 结论先行

- **只读样本，不是解锁成功**：Gigabyte AERO 15 XC（i7-10870H，Win11，驱动 621.47）上的 RTX 3070 Laptop GPU（GA104 A1，140 W，8 GB），用 `ssdiag 0.9.14 --raw-io` / 0.8.24 只读 261 个 MMIO 偏移；未写寄存器、未改 VBIOS、未跑 EFI/TX、未解锁。
- **身份不一致（必须保留）**：标题与开头写 `10DE:249D`，但 Procedure / In-OS / 附件文件名均写 **`10DE:24DD`**（SUBSYS `1458:75C1`，VBIOS `94.04.3F.00.C4`，GPU-Z 也显示 `10DE:24DD`、5120 shaders）；评论者 `YMSWSWDZ` 指出这是与 `249d` 不同的 SKU（#514 是 `249d`）。归档按“报告正文/GPU-Z 的 24DD 样本”记录，并保留 249D 笔误/不一致。
- **只读矩阵**：6 GPC × 4 TPC × 2 SM 满 die = 24 TPC / 48 SM；报告 **20/24 TPC = 40/48 SM / 5120 CUDA**，`TPC0` 在 GPC0–GPC3 禁用、GPC4/GPC5 4/4 全开；`SECURE_FUSE_RESENSE_DISABLE (0x821058)=1`、`DSOV=1`、`RECONF=0`。未给出逐 TPC 的 OPT/DEF/CP 分类，不能判定四个缺口是否全为健康 OPT OFF。
- **评论**：`YMSWSWDZ` 指向 #514（`249d` GA104 本地 TPC-EDIT：六写/59写/强制 sense 均被 `0x821058=1`/DSOV 挡住 → `ResenseBlocked`/`ResenseNoEffect`）；`Tamat21` 说明 Ampere GA104M 无可用官方 TPC/SM 解锁路径，并另行提到 Gigabyte Intel 笔记本 PCH GPIO 电源毛刺研究（外部项目，非本仓主线路径）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Algis123-prog` |
| Issue | [#505](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/505)（2026-12-31T12:12:36Z；labels `documentation`/`report`/`ampere`/`mobile`；2 评论） |
| GPU | RTX 3070 Laptop GPU，GA104 A1，8 GB GDDR6（标题写 `10DE:249D`；正文/GPU-Z/附件名写 `10DE:24DD`，SUBSYS `1458:75C1`，VBIOS `94.04.3F.00.C4`，die `0xB74`，140 W） |
| 平台/系统 | Gigabyte AERO 15 XC，i7-10870H；Windows 11 x64；NVIDIA 621.47；GPU-Z 2.72.0；`ssdiag 0.9.14 --raw-io` / 0.8.24 只读 |
| 结果 | 20/24 TPC = 40/48 SM / 5120 shaders；Tpc0 在 GPC0–GPC3 禁用、GPC4/5 全开；`SECURE_FUSE_RESENSE_DISABLE=1`、`DSOV=1`、`RECONF=0`；零写入、未解锁 |

## 判读与限制

1. **PCI ID 冲突未解**：`249D` vs `24DD` 两个 ID 在正文不同章节并存，附件名 `RTX3070_24DD_diag.log` 与 GPU-Z 截图为 `24DD`；不能把本样本直接归并到 `249d`，也不改写为已确认的 `24dd` 官方 SKU，按“24DD 样本、标题 249D 记录矛盾”归档。
2. **只读且部分**：仅 261 个 MMIO 偏移，非完整寄存器/熔丝行 dump；未给出 `STATUS_OPT_GPC`、`STATUS_OPT_TPC_GPC`、`OPT_*`、`DEFECTIVE`、`DISABLE_CP` 的逐项值；四个禁用 TPC 成因未定。
3. **无 EFI/性能**：没有 `loader.log`、EFI 事务、OVR race、性能或正确性测试；不能据本报告判断能否解锁。
4. **外部研究**：评论中 Tamat21 提到的 GA104M 电源毛刺是独立外部研究（零焊接/非本仓主线），不被本归档背书为已验证方法。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-505-body.md`](issue-505-body.md) | Issue #505 正文快照（UTF-8，LF） | 5,098 | `28ee79764d70ed96f9fdc92171257c71f2bc2da2e72a4f12e3523d36580dcf0e` |
| [`issue-505-comments.md`](issue-505-comments.md) | Issue #505 评论快照（2 条，UTF-8，LF） | 2,829 | `0136db6769fc7bac8bd5d633fe66c98dc1c4adeb5c65723d6ec57df60603a584` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/505>
