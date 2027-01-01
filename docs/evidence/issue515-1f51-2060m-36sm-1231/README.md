# Issue #515 — RTX 2060 Mobile（TU106 `10de:1f51`，Clevo P7xxTM）：rc7 `all-off` 15→18 TPC / 30→36 SM，in-OS `UNLOCKED` + canary intact（2026-12-31）

来源：[Issue #515](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/515)（报告者 `PhotoworX`，2026-12-31T14:30:29Z 提交；labels `documentation`/`report`/`TU10X`/`mobile`；归档 2027-01-01，0 条评论）

## 结论先行

- **`1f51` 首个公开逐卡成功记录**：官方 **v2.3.0-rc7**（zip `679641cc…`，EFI `c1530ce3…`，payload `v67-tu10x-four-plm.bin` `91065d95…` all-gates 12-write；无源码修改）+ `ssdiag 0.9.14`（`28173cce…`）在 Clevo P7xxTM(1) / i7-9700K / Win11 26H2 `26300.10251` / NVIDIA 591.59（GSP 590.48.01，RTD3=0）上把 RTX 2060 Mobile 6 GB（`10DE:1F51`，TU106BM die `0x166`，SUBSYS `77101558`，VBIOS `90.06.2d.00.c2`）从 **15/18 TPC = 30/36 SM** 提升到 **18/18 TPC = 36/36 SM**。
- **原厂切口**：GPC0.TPC0、GPC1.TPC0、GPC2.TPC0 三个健康 fuse/OFF（`STATUS=0x1`/`OPT=0x1`/`CTRL=0`，`DEFECTIVE=DISABLE_CP=0`，0 RECONF / 0 DEF）；`tx.ini`：`tpc_unlock = all-off`、`quadro = false`、`rebar = 0/0`、`i_know_what_i_am_doing = 5`。
- **EFI 读回**：`STATUS [1,1,1,0,0,0,0]→[0,0,0,0,0,0,0]`、`active_tpcs 15→18`、`active_sms 30→36`、`SHADOWS restored=8 failed=0`、8 个 PLM gate 全开、`FEAT_PLM=0xffffffff`、SS0 `0x88888888`、SS1 `0x8`、`READOUT_1=0`、canary intact、handoff 三布尔正确、链回内部 ESP 的 bootmgfw。
- **系统内**：`ssdiag 0.9.14` `VERDICT [turing]: UNLOCKED`、`CANARY intact + SS live`、18/18 TPC = 36/36 SM（0 cuts）、2h15m 后复读仍保留；CUDA 36 SM，GPU-Z 2304 shaders。未做性能 A/B、S3/S4/长稳/冷启重复；Quadro 与 ReBAR 主动关闭未测。证据 gist 与附件未镜像。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `PhotoworX` |
| Issue | [#515](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/515)（2026-12-31T14:30:29Z；labels `documentation`/`report`/`TU10X`/`mobile`；0 评论） |
| GPU | RTX 2060 Mobile 6 GB，TU106BM `10DE:1F51`（die `0x166`，SUBSYS `77101558`，REV A1，VBIOS `90.06.2d.00.c2`；fuse bank `PCIE_DEVIDA=0x1f11` / `DEVIDB=0x1f51`） |
| 平台/系统 | Clevo P7xxTM(1)，i7-9700K，BIOS 1.07.29，98GB DDR4，Win11 26H2 `26300.10251`；NVIDIA 591.59（`32.0.15.9159`），GSP 590.48.01 active；RTD3 禁用；pure UEFI、CSM off、SB off、无 BitLocker；独显直连；ReBAR 未用（`rebar=0/0`，BAR1 256 MiB）；无改卡 |
| 工具 | 官方 `v2.3.0-rc7`（zip/EFI/payload 哈希见正文）无源码修改；4GB FAT32 U 盘一次性启动、5 s 自动确认、不改 ESP/NVRAM；`ssdiag 0.9.14` 只读 |
| 结果 | 15→18 TPC / 30→36 SM / 1920→2304 CUDA；8 门开、canary intact、POST-GOP/HANDOFF 绿、FINAL clean；in-OS `UNLOCKED` + 18/18 TPC + 2h15m 保持 |

## 判读与限制

1. **无基准与持久性测试**：没有同卡前后性能 A/B（Tensor/SIMD/游戏），没有 S3/S4、长稳负载、重复冷启；`quadro=false`、`rebar=0/0`，未测 Quadro/ReBAR。
2. **单一移动平台**：Clevo P7xxTM(1) + i7-9700K 独显直连；混合/MUXless 移动系统（RTD3/电源轨/驱动接管）可能不同，不能直接外推。
3. **1f51 逐卡样本**：此前 `1f51` 仅在 TU106 设备表 others 中；此为第一份公开 `1f51` + 官方 UEFI `all-off` 成功读回，但仍需更多同 ID 卡验证切口位置/上限。
4. **附件**：完整 `loader.log`、`ssdiag`、`inventory.txt` 与 gist 在 issue 中链接；本归档只保存正文快照，未镜像原始文件。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-515-body.md`](issue-515-body.md) | Issue #515 正文快照（UTF-8，LF） | 8,651 | `703d40278f5433db74e757c3c6e4e07002a2b101e26c116e8314726d829ae3cb` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/515>
