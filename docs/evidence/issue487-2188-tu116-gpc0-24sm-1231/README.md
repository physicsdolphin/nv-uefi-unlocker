# Issue #487 — GTX 1650 4 GB TU116（`10de:2188`）：整 GPC0 恢复 + GPC1.TPC0 回收，14→24 SM，30 分钟 CUDA 校验通过（2026-12-31）

来源：[Issue #487](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/487)（报告者 `Shiori514`，2026-12-31T05:51:58Z 提交；归档 2026-12-31，无评论）

## 结论先行

- **首个 TU116 普通版 GTX 1650 `2188` 整 GPC 回收现场**：外接 NVIDIA GeForce GTX 1650 4 GB（非 SUPER，TU116 A1，PCIe 3.0 ×4，`10de:2188`，SUBSYS `218810DE`，BDF `01:00.0`，VBIOS `90.16.5b.00.82`）装在 METAPHYUNI MetaCube M11 Series-PHX（Ryzen 7 7840HS / Radeon 780M），Windows 11 26H2 `26300.10251` + 驱动 621.40（`32.0.16.2140`，LEGACY），官方 `v2.3.0-rc7` U 盘 + `ssdiag 0.9.14`。
- **原厂基线 7/12 TPC = 14/24 SM（896 CUDA）**：`STATUS_OPT_GPC=0x00000039`（`disabled_mask=0x1`、`active_mask=0x6`、active 2/3 GPC）、`OPT_GPC_DISABLE=0x00000001`（GPC0 整组关闭，4 TPC/8 SM）、`GPC1.TPC0` 健康 OPT cut（`GPC1 OPT=0x1`，其余 3/4 TPC）、`GPC2` 4/4 全开；`DEFECTIVE/DISABLE_CP/RECONF=0`；`GR_TOPO=0x04020002`（gpc_count=2）、`RING_ENUM_GPC=0x2`、`GR_UNIT_TPC sum=7` 与 `STATUS_OPT_TPC_GPC active=7/12` MATCH。
- **单独一次启动的中间状态 16 SM**：报告者记录另一 boot 为 `GPC0 0 / GPC1 4 / GPC2 4` = 8/12 TPC = 16/24 SM（`GPC1.TPC0` 已回收，GPC0 仍整组关闭）；该次没有附 loader 日志/tx.ini，只作为独立采样记录。
- **rc7 主启动一次回收整 GPC0 + GPC1.TPC0：7→12 TPC / 14→24 SM**：
  - loader 摘录：`TPC-EDIT: DIE TU116 (die_id=0x168 PMC_BOOT_0=0x168000a1) 3 GPC x 4 TPC = 12 TPC / 24 SM full-die`；
  - `GPC-LEVEL DISABLE before=0x1 after=0x0 CP before=0 after=0 DEF before=0 after=0 CTRL before=0 after=0 touched=true`；
  - `STATUS before=[0x3f,0x31,0x30,0,0,0,0] after=[0x30,0x30,0x30,0,0,0,0] active_tpcs=7->12 active_sms=14->24 STAT_GPC before=0x39 after=0x38 PTOP_FS before=0x3f after=0x1c`；
  - `RESULT OK - active TPC 7 -> 12, SM 14 -> 24; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff`；
  - `POST-FLR-TU11X: GPC-TPO ... STAT_GPC=0x38 ... GR_TOPO=0x4020003 RING_ENUM_GPC=0x3 expected_gpcs=3 STATUS_TPC=[0x30,0x30,0x30,...] ... GPC-TPO VERIFIED active_gpcs=3 (shadows preserved across reset)`；`FINAL: transaction complete`。
  - 摘录未附 `tx.ini`，但 GPC 级 disable 清除 + 全部 TPC 打开与标准 `gpc_unlock = all-off` + `tpc_unlock = all-off` 的 Turing 两段式流程一致（`gpc_unlock` 清 GPC0 + PES，TPC 层清 GPC0 与 GPC1.TPC0 的 OFF 位）。
- **Windows 系统内验证**：正常启动；测试前后 `ssdiag 0.9.14` 均显示 **3/3 GPC、12/12 TPC、24/24 SM**，`GR_TOPO=0x04020003`、`RING_ENUM_GPC=0x3`、`STATUS_OPT_GPC=0x00000038`、`OPT_GPC_DISABLE=0`、`GR_UNIT_TPC sum=12` 与 `STATUS_OPT_TPC_GPC active=12/12` MATCH，`VERDICT [turing]: UNLOCKED (TU11x fuse-shadow state live...)`；CUDA 驱动同样报告 24 SM。ReBAR 检查未通过，BAR1 仍为 256 MiB（不影响本次 SM 解锁）。
- **30 分钟 CUDA 数值校验**：全部 24 个 SM ID 0–23 均被覆盖；2,332,687 次 launch、1,791,503,616 个 block，每 lane 2,048 次迭代，整数与 FP32 输出对主机参考逐位一致，`integer_mismatches=0`、`fp32_mismatches=0`、`distinct_smid_count=24`、PASS。
- **限制与边界**：单卡、单次解锁 boot、单一 CUDA 负载；未做性能对比；未提供完整 `loader.log`/原始 full ssdiag（均为脱敏摘录）与 `tx.ini`；16 SM 中间样本为另一 boot 且无日志；ReBAR 256 MiB 未解锁；外接 PCIe 3.0 ×4 形态，不代表所有 `2188` 卡。DEF/CP=0 仅说明该样本本次可回收，不外推到其他卡。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Shiori514` |
| Issue | [#487](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/487)（open；labels: documentation, report, desktop, TU11X） |
| GPU | NVIDIA GeForce GTX 1650 4 GB（非 SUPER），TU116 A1，`10de:2188`，SUBSYS `218810DE`，BDF `01:00.0`，VBIOS `90.16.5b.00.82`，PCIe 3.0 ×4 外接 |
| 平台 | METAPHYUNI MetaCube M11 Series-PHX，Ryzen 7 7840HS / Radeon 780M |
| 系统/驱动 | Windows 11 26H2 `26300.10251`，NVIDIA 621.40（`32.0.16.2140`，LEGACY，`EnableGpuFirmware` unset） |
| 工具 | 官方 `v2.3.0-rc7` U 盘 EFI + `ssdiag 0.9.14` |

## 拓扑对照

| 采样 | GPC0 | GPC1 | GPC2 | TPC | SM | CUDA | 说明 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 原厂 stock | 0 | 3 | 4 | 7/12 | 14 | 896 | `OPT_GPC_DISABLE=1`；`GPC1.TPC0` OPT cut |
| 中间状态（另一 boot） | 0 | 4 | 4 | 8/12 | 16 | 1024 | 仅 GPC1.TPC0 回收，无该次日志 |
| rc7 启动后 | 4 | 4 | 4 | 12/12 | 24 | 1536 | 整 GPC0 + GPC1.TPC0 回收 |
| CUDA 测试后复读 | 4 | 4 | 4 | 12/12 | 24 | 1536 | `06-recheck` 与 `04-after` 哈希相同 |

## 文件与哈希

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`issue-487-body.md`](issue-487-body.md) | Issue 正文原始快照 | 2,940 | `877ed0a1ebb20215b08e0d086027d1b918c68b66990e0f4d2c2221d3a86fa6fe` |
| [`TU116-2188-evidence.zip`](TU116-2188-evidence.zip) | 报告者原始附件（7 文件，6,414 B） | 6,414 | `9f01f1ddc902b0c6cc5b66f2a132060660befe5ccc11dfd93fec4953e5056829` |
| [`TU116-2188-evidence/01-stock-ssdiag-excerpt.txt`](TU116-2188-evidence/01-stock-ssdiag-excerpt.txt) | 原厂 stock ssdiag 摘录 | 1,855 | `dae6557c8679260467b7424457377c580b88eda3086d603f39a54c35bcae85e6` |
| [`TU116-2188-evidence/02-intermediate-ssdiag-excerpt.txt`](TU116-2188-evidence/02-intermediate-ssdiag-excerpt.txt) | 16 SM 中间样本摘录 | 1,878 | `96dd0e7b90df8ae07c3d7a797f42c487a87cb845e4d001f3af5b8e7777ef5eed` |
| [`TU116-2188-evidence/03-loader-excerpt.txt`](TU116-2188-evidence/03-loader-excerpt.txt) | rc7 loader 关键日志摘录 | 1,717 | `0d8e410a4980c0cf2c2b1bc459a0dce93d74a436f436a9ac25e59d0640bad214` |
| [`TU116-2188-evidence/04-after-ssdiag-excerpt.txt`](TU116-2188-evidence/04-after-ssdiag-excerpt.txt) | 解锁后 ssdiag 摘录（24 SM） | 1,836 | `eb15ed39ba3215c199d1afde00404f2dd8e0667ad15d7f3c723225a062ac6afe` |
| [`TU116-2188-evidence/05-cuda-numeric-verify-30min.log`](TU116-2188-evidence/05-cuda-numeric-verify-30min.log) | 30 分钟 CUDA 全 SM 数值校验日志 | 2,941 | `472d1db921c4aa4a387391bd6a343601bd1a125f2e4ab09f7dbe569cbf5d1dfc` |
| [`TU116-2188-evidence/06-recheck-ssdiag-excerpt.txt`](TU116-2188-evidence/06-recheck-ssdiag-excerpt.txt) | CUDA 测试后 ssdiag 复读（与 after 同哈希） | 1,836 | `eb15ed39ba3215c199d1afde00404f2dd8e0667ad15d7f3c723225a062ac6afe` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 本归档顶层 SHA-256 清单 | — | — |

附件内原始 `SHA256SUMS.txt` 亦保留于 `TU116-2188-evidence/` 并已 `sha256sum -c` 全量通过。

## 关联

- 同 `2188` 的另一形态（GTX 1650 TU116，14/24 SM）：本档为**整 GPC0 + GPC1.TPC0 全回收至 24 SM** 的首个完整现场。
- [#413](../issue413-2187-1650s-dell-1230/README.md)：Dell OEM GTX 1650 SUPER `2187`（TU116，三组 GPC 原本均活动）原始日志成功。
- [#449](../issue449-1f0a-tu106-gpc-tpc-1230/README.md)：GTX 1650 TU106 版整 GPC 复活（14→36 SM）。
- [#415](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/415)：Turing 整 GPC `gpc_unlock` + post-edit FLR 拓扑重锁存机制。
