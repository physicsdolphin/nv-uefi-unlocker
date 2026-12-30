# Issue #466 — ZOTAC RTX 4090 D 24G（AD102 `10de:2685`）/ ASUS X670E / Win11：只读切口矩阵 57/72 TPC = 114/144 SM（7 fuse/OFF + 8 DEF，0 RECONF）（2026-12-30）

来源：[Issue #466](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/466)（报告者 `DanDanDank`，2026-12-30T17:30:50Z 提交；归档日期 2026-12-31）

## 结论先行

- **原厂 24G 4090 D 只读样本**：ZOTAC RTX 4090 D 24G（原厂无魔改），AD102 `10de:2685`，SUBSYS `371119DA`，VBIOS `95.02.74.00.4c`，`PMC_BOOT_0=0x192000a1`；ASUS ROG CROSSHAIR X670E EXTREME（BIOS 3205）/ Ryzen 9 7950X3D / Win11 26H2 `26300.9711` / 驱动 `621.47` LEGACY（`EnableGpuFirmware` unset）；双卡机副卡 RTX 5060 Ti `2d04` 被安全跳过。Secure Boot OFF、HVCI runtime clear、blocklist ON、RTD3 未禁；原生 ReBAR 32 GiB（`live_idx=15`），LnkSta Gen4 x8（LnkCap Gen4 x16）。
- **只读操作**：`ssdiag 0.9.13`（v2.3.0-rc6 release 独立资产，SHA-256 已校验），`--inventory` 后管理员默认模式；未制盘、未运行 EFI 事务、未解锁、零写入；完整 diag 内联在正文（64,230 B），无附件。
- **出厂读回**：`VERDICT [ada]: NOT_UNLOCKED`；`FEAT_PLM=0xffffff8f`、`SS0=0x61572127`、`SS1=0x00000001`、`READOUT_1=0x00410080`；`OPT_GPC_DISABLE=OPT_GPC_DEFECTIVE=0x4`（GPC2 整组 DEF，active_gpc=11/12）。
- **TPC 矩阵**：满 die 12 GPC × 6 TPC = 72 TPC / 144 SM；**57/72 TPC 活动 = 114/144 SM**。
  - **7 个 fuse/OFF**：恰好是 GPC0/1/5/6/7/8/9 各自的 `TPC0`（`OPT=1`、`DEF=0`、`CP=0`、`RECONF=0`）。
  - **8 个 DEF**：GPC2 整行 6 TPC（GPC disabled）+ GPC3.TPC5 + GPC4.TPC4。
  - **0 个 RECONF** / `OVR=0`。
- **观察（假设，非结论）**：114 活跃 + 14 被切 = 128 SM，恰为 RTX 4090 规格；7 个 GPC 各切同一位置 TPC0 的规整性更像产品分割刀法而非随机缺陷。`DEFECT=0` 不是无缺陷证书；当前 Ada OVR race 只收 plain RECONF，本卡 0 RECONF，无当前可回收切口。与 #385（48G 魔改 4090D，ssdiag 0.9.12）对照：同为 57/72 TPC / 114 SM，但 #385 为 9 OFF + GPC0 整行 OFF、0 DEF，本卡为 7 OFF + 8 DEF + GPC2 整行 DEF。
- 正文包含完整 63 KB 寄存器 dump、TPC/SM/LTC/FBPA/熔丝视图与 `gr_plan` 只读平面；报告者询问 Ada OPT 切口是否有类似 Turing rc7 `gpc_unlock` 的回收规划，并愿继续提供只读采集或受控实验。

## 文件

| 文件 | 说明 |
| --- | --- |
| `issue-466-body.md` | Issue 正文快照（含完整内联 diag 输出） |
| `SHA256SUMS.txt` | 归档文件 SHA-256 清单 |
