# Issue #619 — Gigabyte AORUS RTX 3080 XTREME 10GB LHR（GA102 `10de:2216`）：SSDiag 0.9.16 只读，34/42 TPC = 68/84 SM（2027-01-02）

来源：[Issue #619](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/619)（报告者 `Superbizho`，2027-01-01T20:50:49Z 提交；原 labels `report`，归档时补 `documentation`, `ampere`, `desktop`；0 条评论；正文英文）。**没有附件**：正文内嵌完整脱敏 `ssdiag v0.9.16` 报告（约 60 KB）。

## 结论先行

- **卡与平台**：Gigabyte AORUS RTX 3080 XTREME 10GB LHR（GA102），`10de:2216`，SUBSYS `403D1458`，VBIOS `94.02.71.40.f6`；Intel Core i9-10850K + ASUS PRIME Z490-A（BIOS `2201`，2021-05-03）+ 32 GB DDR4；Windows 10 22H2 `19045.6396` + NVIDIA **591.86**（LEGACY，`EnableGpuFirmware` unset）；ReBAR Enabled / BAR1 16 GiB；Secure Boot **ON**；诊断经 ThrottleStop 传输。
- **只读诊断，无 EFI 事务**：`SSDiag v0.9.16` 只读运行，`VERDICT [ampere]: NOT_UNLOCKED`，未尝试任何 loader/UEFI 解锁；不是成功解锁报告，按纯数据样本归档。
- **拓扑读回**：**34/42 TPC = 68/84 SM = 8,704 CUDA**；`GPC0` 整组禁用（6 TPC / 12 SM）；`GPC1.TPC0` 与 `GPC2.TPC0` 为 2 个单独 OFF 候选；`DEF markers = 0`、`RECONF cuts = 0`、`DISABLE_CP = 0`；`OPT_GPC_DISABLE=0x00000001`、`OPT_GPC_DEFECTIVE=0`、`GPC_DISABLE_CP=0`；`GR_UNIT_TPC sum=34`、`STATUS_OPT_TPC_GPC active=34/42 (MATCH)`。
- **熔丝/内存**：`DISABLE_SW_OVR_STAT 0x00820084=1`、`SECURE_FUSE_RESENSE_DIS 0x00821058=1`；`FBP_DISABLE=1`、`FBIO_DISABLE=1`（对应 DEFECTIVE/DISABLE_CP 为 0）；ReBAR 16 GiB；`CANARY_A/B=0/0 -> cleared`。
- **上界**：满 die 42 TPC = 84 SM / 10,752 CUDA，相对当前 68/84 SM 理论 +23.53%；但只读无法证明 2 个单独 OFF 或 GPC0 的 6 个 TPC 可回收（GA102 消费卡 OPT cut 目前无软件路径，见 #169/#404/#421/#470），不得当作可达承诺。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-619-body.md` | 60,349 | Issue 正文全文（英文，含完整 `ssdiag v0.9.16` 报告） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

## 限制条件

- 纯只读、零写入、未跑 loader/TX/OVR；无 EFI 读回、无性能、无长稳/S3/S4。
- 单卡 n=1；驱动 591.86（LEGACY）；Secure Boot ON 下只读探针可运行，但不构成本项目在该机上的 Secure Boot 解锁验证。
- `DEF/CP/RECONF=0` 不是无缺陷证明；GPC0 整组禁用与 2 个单独 OFF 候选的来源及可回收性未判定。

## 关联

- 同 `2216`：D#307（3080 LHR 裸机 Z690/PNY）、#323（Z690/PNY，双 boot）、#346（2206+2216 双卡）、#421（SS+Quadro 与 OPT 探针）、#341（2206 20GB 魔改）。
- 兼容性矩阵：`docs/compatibility{,.en}.md` GA102 节；社区报告：`docs/community-reports{,.en}.md`。
