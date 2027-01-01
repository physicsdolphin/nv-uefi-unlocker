# Discussion #502 — RTX 2060（EVGA TU106 `10de:1f08`）TPC 解锁成功：1920→2304 shaders / 30→36 SM，Bright Memory 65→70 FPS（2026-12-31；2027-01-01 更新身份与 loader.log）

来源：[Discussion #502](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/502)（报告者 `Cielight0`，2026-12-31T11:48:53Z 提交；原始报告 + 2027-01-01T08:30:41Z 更新评论 20976293；归档 2026-12-31，2027-01-01 更新）

## 结论先行（含 2027-01-01 更新）

- **成功报告（EFI `loader.log` + 系统内 ssdiag 截图 + GPU-Z）**：**EVGA RTX 2060 6 GB，TU106 A1 `10de:1f08`**，SUBSYS `3842:2062`，BDF `0000:0a:00.0`，VBIOS `90.06.69.00.39`（UEFI），`PMC_BOOT_0=0x166000a1`，6144 MB Hynix GDDR6 / 192-bit，Resizable BAR disabled，驱动 NVIDIA 610.88 DCH（`32.0.16.1088`，2026-07-22）。用官方 **v2.3.0-rc7**（loader.log built 2026-12-30 17:47:17 +08:00）EFI U 盘，`tx.ini` 为 `i_know_what_i_am_doing = 5` + `tpc_unlock = all-off`。
- **EFI 读回**：`loader.log`（78,944 B，695 行）确认 TU106 满 die 3 GPC × 6 TPC = 18 TPC / 36 SM；原厂 `STATUS=OPT=[0x1,0x1,0x1]`、`DEFECTIVE=DISABLE_CP=0`（GPC0/1/2.TPC0 各一个健康 OFF，0 DEF，0 RECONF；GPC 层全 0，无整 GPC 禁用）；`PLAN auto=all-off` 解析 `resolved_unlock=[0x1,0x1,0x1]` → **active TPC 15→18、SM 30→36**，`STATUS after=[0,0,0]`、`OPT after=[0,0,0]`、`PTOP_FS 0x1d→0x1c`、`GR-TOPO 0x6030003`/`RING_ENUM_GPC=3` 不变。`EN_SW 0x0→0x1`、SS0=`0x88888888`/SS1=`0x8`、Quadro `0x409654=0x03900888`/READOUT_0=`0x3c0`、8 门 open、FLR skipped、POST-GOP 仍 intact、canary intact、BME 恢复、`FINAL transaction complete`，链回 Windows Boot Manager。
- **系统内**：GPU-Z 2.72.0 截图确认 **2304 Shaders / 48 ROPs / 144 TMUs / 6144 MB Hynix / 192-bit / GPU 1365 MHz / Boost 1710 MHz / ReBAR Disabled**；同一截图左侧 ssdiag 窗口（0.9.x）显示 `TPC die: TU106 (PMC_BOOT_0=0x166000a1 die=0x166; 3 GPC x 6 TPC x 2 SM = 18 TPC / 36 SM full die)`、`TPC reverse shadow: active_tpcs=18 active_sms=36 (EN_SW_OVERRIDE=0x00000001; TU106 full-die baseline 36 SM)`（该行前缀显示 `[FAIL]`，尽管 18/18 TPC 全 ON、三行 GPC 6/6/6、cuts 0；旧版判定口径未核实，最终结论仍为 UNLOCKED）、三行 GPC 6 个 `[ ON]`、`total: 18/18 TPC active = 36/36 SM`、`cuts: 0 fuse/OFF, 0 RECONF, 0 protected defect DEF`、`VERDICT [turing]: UNLOCKED`、`CANARY: intact + SS live`、`[FAIL] ReBAR BAR1 aperture=256 MiB`。注意这是**截图**而非完整 `ssdiag` 文本附件。
- **性能**：Bright Memory 65→70 FPS（约 +7.7%，单次游戏数据）；显存仍 6 GB / 192-bit，未改 VBIOS。
- **未成立尝试**：`rebar_then_tx = 1` 使 EFI payload 拒绝启动（原始报告附错误截图，未随更新重新分析）。
- **限制**：更新仍无完整 `ssdiag` 文本、锁定态 boot/ssdiag、长稳/S3/S4、时钟/功耗/温度采样；Bright Memory 为单次非受控 FPS；`loader.log` 仅解锁轮；无 PROM hash（`IDENTITY: PROM not measured`）；`rebar_then_tx=1` 失败无 loader.log 解释。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Cielight0` |
| 讨论 | [D#502](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/502)（General；2026-12-31T11:48:53Z；2 条评论：作者更新 2027-01-01T08:30:41Z + 维护者回复；2027-01-01 更新归档） |
| GPU | EVGA RTX 2060 6 GB，TU106 A1 `10de:1f08`，SUBSYS `3842:2062`，BDF `0a:00.0`，VBIOS `90.06.69.00.39`，`PMC_BOOT_0=0x166000a1`，6144 MB Hynix GDDR6 / 192-bit，ReBAR disabled |
| 平台/系统 | 更新未补 CPU/主板/OS build；驱动 NVIDIA 610.88 DCH（`32.0.16.1088`，2026-07-22，Win11 64）；EFI U 盘一次性启动（`tx.ini` 48 B，`i_know_what_i_am_doing=5`、`tpc_unlock=all-off`）；RTD3 未记录 |
| 工具 | 官方 `v2.3.0-rc7`（loader.log built 2026-12-30 17:47:17 +08:00）；`v67-tu10x-four-plm.bin` fnv1a32 `0xa3e49685`；无本地修改声明 |
| 结果 | EFI：`tpc_unlock=all-off` 回收 GPC0/1/2.TPC0 三个健康 OFF，15→18 TPC / 30→36 SM；系统内 GPU-Z 2304 Shaders + ssdiag 截图 `UNLOCKED`/canary intact；Bright Memory 65→70 FPS（+7.7%）；`rebar_then_tx=1` 拒绝启动 |

## 判读与更新说明

1. **更新补全身份与切口**：原报告缺 PCI ID/SUBSYS/VBIOS/loader.log/寄存器读回；2027-01-01 评论补 `10de:1f08` / SUBSYS `3842:2062`（EVGA）、VBIOS `90.06.69.00.39`、TU106 A1、驱动 610.88 DCH、`loader.log` 与 GPU-Z/ssdiag 截图。loader.log 独立确认 3 个健康 OFF（GPC0/1/2.TPC0）、0 DEF/RECONF、无整 GPC 禁用，回收后 18/18 TPC = 36/36 SM；与原报告 1920→2304 shaders、36 SM 一致。
2. **与同族报告一致**：#515（`1f51` 移动 30→36）、#516（`1f08` 30→36）、#547（`1f15` 移动 30→36）均为 TU106 `tpc_unlock=all-off` 回收 3 个健康 OFF 的同形切口；本机为 EVGA 桌面 `1f08`，补上完整 EFI loader 日志与 GPU-Z 证据。
3. **应用层性能仍弱**：Bright Memory 单次 65→70 FPS 非固定场景/画质/重复测量，受功耗墙与散热影响，没有 Tensor/计算基准或时钟/功耗/温度记录；不能据此推导每 SM 或游戏平均收益。
4. **ReBAR 失败项**：`rebar_then_tx=1` 仍只有“EFI payload 拒绝启动”的描述与旧截图，未提供该轮 `loader.log`/完整 `tx.ini`；不能据此判断卡/平台兼容性。GPU-Z 与 ssdiag 截图均显示 ReBAR disabled、BAR1 256 MiB（Turing 上 ReBAR 是独立 arm，与 TPC 解锁无直接关系）。
5. **缺失**：无完整 `ssdiag` 文本（仅截图）、无锁定态基线、无长稳/S3/S4/功耗/温度、无 PROM hash；`loader.log` 中 `TPC-EDIT` 显示 `non_overridable_dropped=2`、`DSOV=0xbadf5040 (forced=true)` 属工具已知行为，结果由 `RESULT OK`/post-GOP 读回确认。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`discussion-502-body.md`](discussion-502-body.md) | Discussion #502 正文快照（UTF-8，LF） | 1,708 | `90456eed1b90989d067134fc614c7eea254539abc003621dd4b59d847355bf93` |
| [`comment-20976293.md`](comment-20976293.md) | 2027-01-01 更新评论快照（UTF-8，LF） | 510 | `b2e4eaf1be9ac0739f3405e0544ceaa3cb69c16456fb2ba4055c84bc22957110` |
| [`loader.log`](loader.log) | 更新附件 `loader.log` 原始字节（CRLF，695 行） | 78,944 | `3166adc124c2b374b2550fc9b35523f9431b1e3272909c9005ec3911bc2967dd` |
| [`gpuz-update.png`](gpuz-update.png) | 更新附件截图（GPU-Z 2.72.0 + ssdiag 窗口，PNG 1509×584） | 182,765 | `2ab5b54deed9cd51af89d040741d6b2d19a508e6efa4970e1241996c204707c6` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/502>
更新评论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/502#discussioncomment-20976293>
