# Issue #699 — RTX 2060 Laptop（TU106 `10de:1f15`）/ Tongfang GK7MR0R / 621.47：1920→2176 CUDA 核心，外链 Scorpion's Rebar 1.9.7 开 8 GiB BAR1（2027-01-02）

来源：[Issue #699](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/699)（报告者 `vpnmedia99-ai`，2027-01-02T12:56:49Z 提交；labels `documentation`, `report`, `TU10X`, `mobile`；归档时 0 条评论；正文中英双语标题、英文正文）。附件：Run B `loader.log`（82,708 B，报告者称仅脱敏一个磁盘标识符；本目录原样归档，SHA-256 `e229154c…ea90c3c5`）。

## 结论先行

- **卡与平台**：NVIDIA GeForce RTX 2060 6 GB Laptop，TU106，`10de:1f15`，SUBSYS `1d05:1097`，VBIOS `90.06.5c.00.07`，90 W 上限，未改卡；Monster Tulpar T7 V20.2（Tongfang GK7MR0R，i7-10750H，AMI BIOS N.1.14）；Windows 11 Pro build 26300 + NVIDIA **621.47**；内屏、MUX 直连 NVIDIA；USB 读卡器从启动菜单进入；Secure Boot off、CSM off、Fast Startup off，BIOS 菜单未见 Above 4G Decoding 选项。
- **过程与配置**：官方 `v2.3.0-rc7` release（`loader.log` 显示 built 2026-12-30）。Run A `tx.ini`：`chain_target = \EFI\Microsoft\Boot\bootmgfw.efi`、`tpc_unlock = all-off`、`i_know_what_i_am_doing = 10`；Run B 仅把 `chain_target` 改为 `\ARACLAR\rebar197\BOOTX64.EFI`（未修改的 Scorpion's Rebar 1.9.7，先显示菜单，Enter 后开窗并启动 Windows）。**内置 `rebar` arm 未使用**。首次无 `i_know_what_i_am_doing` 时停在按键提示（报告者不确定是未读到键还是超时）；armed 倒计时解决。
- **EFI 结果**：`loader.log` 确认 TU106（die `0x166`，`PMC_BOOT_0=0x166000a1`），满 die 3 GPC×6 TPC=18 TPC/36 SM；Run B `resolved_unlock=[0x1,0x0,0x1,0,0,0,0]`。`TPC-EDIT: RESULT OK - active TPC 15 -> 17, SM 30 -> 34`：`STATUS`/`OPT` 由 `[0x1,0x2,0x1,0,0,0,0]` 变为 `[0x0,0x2,0x0,0,0,0,0]`，`DEFECTIVE` 保持 `[0x0,0x2,0,0,0,0,0]`（GPC1.TPC1 为 DEF，保留关闭；回收 GPC0.TPC0、GPC2.TPC0）；8 门保持 open（`FEAT_PLM`、`DEBUGCTRL_PLM`、`XVE_B_PLM`、`XP3G_PLM0`、`FLOORSWEEP_PLM`、PMGR 门等全 `0xffffffff`）；`HANDOFF-OUT` canary intact，`tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x8 unlock=true`；POST-FLR/POST-GOP/FINAL 全通过；链载 pinned Scorpion ReBAR。
- **系统内验证**：NVML 2176 cores，CUDA 34 SMs（原 1920 / 30）；自写 CUDA 整数测试 26 s 满载，34 个 SM 全部被调度、结果与 CPU 参考逐个一致；Run A、Run B 均通过。Run B `nvidia-smi` 显示 BAR1 Total **8192 MiB** 且 2176 cores 同时存在；两次运行均无 `nvlddmkm`、TDR、WHEA 或 bugcheck 事件。**未运行 `ssdiag`**（Tensor/寄存器读回未验证）。
- **性能（报告者自述，单次/条件有限）**：Days Gone 同存档同地点 60 s，Scorpion's Rebar Games 1.9.7 测量，驱动 ReBAR 设置 Off。报告表格：1920 cores / 75.3 fps 平均 / 54.7 最慢 1% / BAR1 8 GiB；2176 cores / 80.6 fps / 51.7 / BAR1 256 MiB（平均 +7%，最慢 1% 无收益）。同一 CUDA 整数测试 5.32→5.96（10^12 ops/s，+12%）。The Witcher 3 Run B 打开驱动 ReBAR 设置无帮助（69.2 fps off，55.7–66.6 on）。

> **证据内的矛盾必须保留**：`nvidia-smi` 段落称 Run B 为 2176 cores + 8192 MiB BAR1，但 Days Gone 表格把 2176 cores 行写成 256 MiB、1920 cores 行写成 8 GiB；同时限制条件又写“Days Gone in run B（cores and ReBAR together）未测”。因此该表不能当作“核心数与 ReBAR 已做 2×2 消融”的证据，`+7%` 只能视为混合/来源不明的单次观察。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-699-body.md` | 3,858 | Issue 正文全文（原样） |
| `loader.log` | 82,708 | 报告者附的 Run B `loader.log`（原样，单个磁盘标识符已由报告者脱敏） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

## 关键日志摘录

- `loader.log`：`TPC-EDIT: RESULT OK - active TPC 15 -> 17, SM 30 -> 34`；`DEFECTIVE before=[0x0,0x2,0x0,0x0,0x0,0x0,0x0] after=...`，`resolved_unlock=[0x1,0x0,0x1,0x0,0x0,0x0,0x0]`。
- `SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`QUADRO 0x409654=0x03900888 (was 0x00000080)`。
- `POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact`。
- `FINAL: transaction complete, all DMA released, bridge BME restored`。
- `HANDOFF-OUT: ... tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true`。
- 链载：`CHAIN: chain-target.txt pins '\ARACLAR\rebar197\BOOTX64.EFI'` → `CHAIN-BOUNDARY: StartImage enter`。

## 建议（内置 ReBAR 复测）

报告者明确未使用内置 `rebar` arm。该机为 TU106、官方 rc7、MUX 直连 Windows 11；内置 ReBAR 已支持 Turing（`rebar_route = auto` 会按 `config → xve_pair → cya_cfg` 选择，`config` 为不触发 SBR 的 Turing config-space 路线，见 [rebar-routes.md](../../rebar-routes.md)）。建议在**冷启动**下把 `chain_target` 改回 `\EFI\Microsoft\Boot\bootmgfw.efi`、保留 `tpc_unlock = all-off`，在 `tx.ini` 加入：

```ini
rebar = auto
rebar_realloc = best-effort
```

`rebar = auto` 对 6 GB 卡按可用显存选最小 2 的幂档（目标 13/广告 7 = 8 GiB，与本次 Scorpion 实测的 8192 MiB 对齐）；若本机 EFI 池无法放置 8 GiB BAR1，工具应零写/拒绝或按 `rebar_realloc` 规划，可再单独评估 `rebar_route = auto`（Turing config 路线无需 SBR）与 `acpi_widen = auto`，但不要与外链 Scorpion 混用，也不要依赖 S3 唤醒（启用 ReBAR/TPC 解锁后 S3 不保证恢复，需冷启动或经同一 loader 重放的 S4）。复测请附完整 `loader.log` 与 `nvidia-smi`/GPU-Z 读回，以确认内置 ReBAR 在“无 Above 4G 菜单的 TU106 笔记本 + Windows 11”上是否可替代外链工具。

## 限制条件

- EFI 侧有完整 `loader.log`，但系统内未跑 `ssdiag`，Tensor/寄存器层无独立读回；性能仅单机、单次、未控频/功耗，且 Days Gone 表格的 BAR1 列与 Run B 的 `nvidia-smi` 描述互相矛盾。
- 未测睡眠/恢复（关闭睡眠）、长稳、Tensor 性能；Run B session 约 26 分钟（含四次测量）；Days Gone 的 Run B（cores+ReBAR 同时）与 The Witcher 3 的 1920 cores 未测。
- 外链 Scorpion's Rebar 1.9.7 不做项目背书；内置 `rebar` arm 在上表建议中尚未实机验证，仅作为复测建议。

## 关联

- 同 `10de:1f15`：#467（Lenovo Legion 全开 TPC 曾 `0x116` TDR；后续同笔记本型号评论成功）、#547（ASUS FA506IV rc7 15→18 TPC/30→36 SM）、#541（MECHREVO 混显 raw PCI fallback 15→18 TPC/36 SM）、#82（MUXless 回锁 / 直连保留）。
- 外链 Scorpion ReBAR 双段链：#558（桌面 Linux 两段链先例）；旧平台无 Above 4G 选项的内置路线：#647（B85 + `1f0a`，`acpi_widen/rebar_route/rebar_realloc=auto`）。
- 兼容性矩阵：`docs/compatibility{,.en}.md` TU106 节；社区报告：`docs/community-reports{,.en}.md`。
