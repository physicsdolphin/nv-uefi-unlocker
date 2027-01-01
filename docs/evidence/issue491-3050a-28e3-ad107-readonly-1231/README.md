# Issue #491 — RTX 3050A Laptop（AD107 `10de:28e3`）：只读 TPC 扫描 14/24 SM，0 RECONF、5 个受保护 DEF（2026-12-31）

来源：[Issue #491](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/491)（报告者 `PartyCloud-Tech`，2026-12-31T07:34:07Z 提交，扫描附件于 2026-12-31T10:43:50Z 评论；归档日期 2027-01-01）

## 结论先行

- **只读样本，不是解锁成功报告**：没有 EFI loader/TX 写入、没有 `--ovr-race` 或其他 OVR 尝试。附件为 `ssdiag inventory v0.9.14 (read-only; no admin, no driver)` 完整输出（667 行）加 GPU-Z 2.72.0 截图。
- **GPU / 平台**：Lenovo LOQ 83JC（BIOS `PQCN27WW`，01/07/2026）+ AMD Ryzen 7 7435HS + 24 GB DDR5；NVIDIA GeForce RTX 3050 A Laptop GPU（AD107，`10de:28e3`，SUBSYS `3E3C17AA`，BDF `01:00.0`，VBIOS `95.07.52.00.54`，`PMC_BOOT_0=0x197000a1`），Windows 11 26H2 `26300.10251` + 驱动 `32.0.16.2101`（621.01，LEGACY，`EnableGpuFirmware` 未设）；Secure Boot ON、HVCI ON（runtime clear）、ReBAR BAR1 4096 MiB（`[FAIL] ReBAR` live_idx=12）；GPU-Z：AD107 5 nm，1792 Unified Shaders / 14 SM，32 ROP / 56 TMU，4 GB GDDR6 64-bit / 128.0 GB/s，GPU Clock 1935 MHz / Boost 2205 MHz。
- **只读拓扑（ssdiag 0.9.14）**：AD107 满 die 3 GPC × 4 TPC × 2 SM = 12 TPC / 24 SM；**7/12 TPC 活动 = 14/24 SM**：
  - GPC0：`[DEF] [DEF] [DEF] [DEF]`，0 TPC / 0 SM（整组关闭；`OPT_GPC_DISABLE=0x1`、`OPT_GPC_DEFECTIVE=0x1`、`GPC_DISABLE_CP=0x1`）；
  - GPC1：`[ON] [ON] [DEF] [ON]`，3 TPC / 6 SM（`TPC_GPC1_DEFECTIVE=TPC_GPC1_DISABLE_CP=0x04`）；
  - GPC2：`[ON] [ON] [ON] [ON]`，4 TPC / 8 SM；
  - `STATUS=[0x3f,0x34,0x30]`、`OPT=[0x0f,0x04,0x00]`、`CTRL=[0,0,0]`、`DEFECTIVE=DISABLE_CP=[0x0f,0x04,0x00]`、`RECONF=[0,0,0]`、`OVR=[0,0,0]`；`TPC_RECFG_ADA (0x00822800)` 与 `TPC_RECFG_MAP` 全 0；`STATUS_OPT_GPC=0x00000ff9`（active_mask=0x6，2/3 GPC）。
  - ssdiag 判读：`cuts: 0 fuse/OFF (yellow), 0 RECONF (orange), 5 protected defect DEF`；`experimentability: 0 OFF candidate(s) [0 fuse/OFF yellow, 0 RECONF orange], 5 DEF protected`；`verdict: 7/12 TPC active = 14/24 SM; 0 fuse/OFF, 0 RECONF, 5 DEF (protected)`；`candidate note: every per-TPC cut carries a DEF/CP marker - no non-defect candidate in this scan`。
  - `VERDICT [ada]: NOT_UNLOCKED`、`CANARY: cleared + SS gone`（本 boot 未跑 EFI 事务，属正常匿名锁定态）。
- **结论**：**0 个核心开核候选**。Ada 的 `ssdiag --ovr-race` 只能取消 plain `[REC]` 切口，DEF/CP 受保护缺陷与整组 GPC0 的 OPT/DEF/CP 关闭均不可回收；`gpc_unlock` 不适用于 Ada。标准 Ada 非核心解锁路径（SS0/SS1 算力速率、Quadro、ReBAR）仍属 `ad10x` / `ad102` 资产族支持范围，但本卡未做写入实测。

## 判读与限制

- 只读、单卡、单次；`ssdiag` 以非管理员运行，`GPU 1 driver` 与 `PLATFORM` 行显示 HVCI ON / SB ON；未做任何写入或性能测试，因此只能断言该样本的切口分布，不能外推到全部 3050A 批次（同型号不同批次熔丝可能不同）。
- 同一 issue 中维护者先前按 4050 经验预计可能有 1–2 个 plain RECONF；扫描结果否定了该预期（0 RECONF），本卡无 OVR-race 候选。
- 另有较新的 issue [#548](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/548) 报告另一张 RTX 3050A（`10de:2822`，HP Victus 15，`PMC_BOOT_0=0x196000a1` 报 AD106），仅 loader.log、无 TPC 扫描；与本文 AD107 `28e3` 样本不同 SKU，勿混淆。

## 文件

| 文件 | 说明 |
| --- | --- |
| `issue-491-body.md` | Issue 正文快照 |
| `comments.md` | 评论快照（5 条，含扫描附件与维护者回复） |
| `ssdiag-0.9.14-3050a-28e3-readonly.txt` | 完整只读 ssdiag 输出（原文件名 `RTX3050A-Diagnostic-Redacted.txt`，667 行，已由报告者脱敏磁盘/分区 GUID） |
| `gpuz-2.72.0-3050a-28e3.png` | GPU-Z 2.72.0 显卡页截图（393×550） |
| `SHA256SUMS.txt` | 归档文件 SHA-256 清单 |
