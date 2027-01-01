# Issue #570 — Lenovo LOQ RTX 4050 Laptop（AD107 `10de:28e1`）Windows 11 + v2.3.0-rc7：SS/OVR 20→22 SM（2816 CUDA），`--sync-wpr`（2027-01-01）

来源：[Issue #570](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/570)（报告者 `RAHULRAJx007`，2027-01-01T12:42:47Z 提交；labels 空；0 条评论；0 个附件；状态已 closed）

## 结论先行

- **成功报告（EFI v2.3.0-rc7 + Windows `ssdiag 0.9.14 --ovr-race --sync-wpr` 日志正文）**：**Lenovo LOQ 83JC（`LNVNB161216`，BIOS `PQCN32WW`）/ Ryzen 7 7435HS（无核显，dGPU 直连显示）/ RTX 4050 Laptop AD107 Rev A1（`10de:28e1`，SUBSYS `17AA:3E3C`，VBIOS `95.07.42.00.9F`）**；Windows 11 26H2 `26300.10253` / 驱动 621.47（`32.0.16.2147`，Legacy 模式），Secure Boot OFF、`EnableRuntimePowerManagement=0`，FAT32 U 盘 `chain_target=\EFI\Microsoft\Boot\bootmgfw.efi`。
- **拓扑与切口**：原厂 **10/12 TPC = 20/24 SM / 2560 CUDA / 80 TMU**（`GPC0.TPC3` `[DEF]`、`GPC1.TPC0` `[REC]`、`GPC2` 四个全 `[ON]`）；EFI rc7 打开 `RECONFIG_PLM`，Windows 里 `ssdiag --ovr-race --sync-wpr --select 10de:28e1` 回收 `GPC1.TPC0`，得到 **11/12 TPC = 22/24 SM / 2816 CUDA / 88 TMU**；`GPC0.TPC3 [DEF]` 保留。
- **OVR 日志**：`RECONFIG_PLM(0x008200d8)=0xffffffff`；Plan `GPC1 mask=0x1`；Phase 1 arm 写 `OVR=1`、`STATUS=0x30` 读回 OK；`T_gsp +917.657ms`；Phase 2 drop `T_gsp+90.012ms` 写 `OVR=0`、`STATUS=0x31`；`WPR1 LOCK` 在 `+1054.157ms`（**drop→lock margin 46.500ms**）；Phase 3 restore `WPR1-lock+1.005ms` 写 `OVR=1`、`STATUS=0x30`；`RESULT=RACE-OK`，Device Manager/nvidia-smi 无 Code 43。
- **关键注意**：在 AD107 的 `tx.ini` 里写 `tpc_unlock = all-off` 会在启动阶段触发 `ETPCUNSUPPORTED`（本仓已知）；只保留打开 `RECONFIG_PLM` 的配置（不含 `tpc_unlock`），再在 Windows 跑 `ssdiag --ovr-race --sync-wpr` 即可成功。
- **限制**：0 附件/0 评论，无原始 `loader.log`/`ssdiag` 文件、无性能 A/B、无长稳/S3/S4、无 PROM hash；`GPC1 OVR/STATUS` 日志和 CUDA SM 结果为正文摘录，未能独立复核；已由报告者/维护流程关闭。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `RAHULRAJx007` |
| Issue | [#570](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/570)（2027-01-01T12:42:47Z；labels 空；0 评论；0 附件；state closed） |
| GPU | RTX 4050 Laptop，AD107 Rev A1 `10de:28e1`，SUBSYS `17AA:3E3C`，BDF `01:00.0`，VBIOS `95.07.42.00.9F`，6141 MiB；满 die 12 TPC / 24 SM |
| 平台/系统 | Lenovo LOQ 83JC（LNVNB161216，BIOS `PQCN32WW`），Ryzen 7 7435HS，无 iGPU；Windows 11 26H2 `26300.10253`，621.47 Legacy，RTD3 off，Secure Boot off |
| 工具 | 官方 `v2.3.0-rc7`；FAT32 U 盘 + `chain_target=bootmgfw.efi`；Windows `ssdiag 0.9.14 --ovr-race --sync-wpr` |
| 结果 | 20→22 SM / 2560→2816 CUDA；`GPC1.TPC0 [REC]` 回收；`RACE-OK`，margin 46.500ms；无 Code 43 |

## 读回与判读

1. **拓扑**：静态 10/12 TPC，唯一可回收项为 `GPC1.TPC0 [REC]`（plain RECONF），`GPC0.TPC3 [DEF]` 为保护缺陷不可回收；因此上限 11/12 TPC / 22 SM，与 #555/#567 的“1 RECONF + 1 OPT/DEF”形态同型。
2. **流程**：`tpc_unlock = all-off` 在 AD107 不属于 EFI 支持的 TPC 路径，触发 `ETPCUNSUPPORTED` 是预期；正确路径是利用 rc7 EFI 打开 `RECONFIG_PLM`（不写 `tpc_unlock`），再在 Windows 用 `--ovr-race --sync-wpr`。报告给出的 arm/drop/WPR1 lock/restore 读回与 margin 46.500ms 证明三阶段写读回成立；`RESULT=RACE-OK` 后仍需 CUDA/NVML 确认 22 SM（正文称成功，无日志附件）。
3. **限制**：无附件/原始日志、无锁定态基线、无长稳/S3/S4、无 PROM hash；`GPC1 OVR/STATUS` 日志来自正文而非文件。作为纯成功分享归档，无活跃问题。

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/570>

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-570-body.md`](issue-570-body.md) | Issue #570 正文快照（UTF-8，LF） | 2,473 | `4ae1c02231877c2d6c98e96aaae1918d2624d4e5e7d32ee1acc8ba473b3523c4` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |
