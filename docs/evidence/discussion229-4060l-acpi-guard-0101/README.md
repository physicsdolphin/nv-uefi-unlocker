# Discussion #229 追评 20976357 — RTX 4060 Laptop AD107 `28a0`：rc7 `acpi_patch_method = guard` 冷启动无保活保持解锁（2027-01-01）

来源：[Discussion #229 评论 20976357](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/229#discussioncomment-20976357)（报告者 `ytmmi`，2027-01-01T08:32:29Z 追评；原帖 [D#229](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/229) 2026-11-11 的 MECHREVO 旷世 G16 报告；本评论无独立附件，2 张 Gist 截图已解码归档）

## 结论先行

- **单机实测（EFI 事务 + ACPI guard 读回 + 冷启动后无保活 ssdiag）**：原 D#229 的 MECHREVO 旷世 G16（GM6PG0Q，i5-13500H；RTX 4060 Laptop AD107 `10de:28a0`，SUBSYS `12951D05`，VBIOS `95.07.16.80.e0`）由 v2.1.11 升级到官方 **v2.3.0-rc7**，继续从内置 ESP 型 `Z:` 分区启动；活卷仅保留 `\EFI\BOOT\BOOTX64.EFI` 原位替换，旧 marker 合并为单个 `tx.ini`（无 `bcdedit`、无 NVRAM 写入）：
  ```ini
  i_know_what_i_am_doing = 5
  acpi_patch = all
  acpi_patch_method = guard
  ```
- **ACPI guard 实际分支**：`ACPI-AUTO: tier armed (... method guard ...)`；在 PEG1 下命中 3 个目标：`PXP_._OFF`（rule-a）、`POFF`（rule-b）、`GC6I`（rule-c）；对两张 SSDT 写入同长 `Return(0)+NoOp`：`PASS SSDT/AdlP_Rvp ... 2 edit(s), verified by read-back`、`PASS SSDT/Opt2Tabl ... 1 edit(s), verified by read-back`、`FINAL 2/2 table(s) patched and verified by read-back`，未出现最终 `ACPI-AUTO: REFUSED` 或旧 `PR GATE`。**但本机无 GPU 强锚 `_EJ*` 显式路径**：`WARNING: GUARD: no GPU-anchored _EJ* explicit path found - public target gate is full_nop-equivalent (no explicit hot-switch path to preserve)`，`GUARD HELPER` 为 0——只验证了公开靶门退化分支，**不能当作 helper/XSDT 重指向或显式热切换保留路径的验证样本**。
- **冷启动结果**：2027-01-01 Windows 正常关机后再开机（非重启）；关机前禁用 `dGPU-KeepAlive`，冷启动后任务为 `Disabled`、保活 Python 进程为 0（旧保活日志停在关机前 16:15:18），保留原混合输出，驱动 621.24（`32.0.16.2124`）。rc7 新 `loader.log` 时间 16:16:48、Windows 记录启动 16:16:53：`POST-FLR: verified`、`POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff`、`HANDOFF-OUT … ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff … canary=intact … dstate=D0`，链回 Windows。
- **冷启动后无保活系统内验证**：官方只读 `ssdiag 0.9.14-fix492-522` 退出码 0：`VERDICT [ada]: UNLOCKED`、`CANARY: intact`、`SS0=0x88888888`、`SS1=0x00000008`、`READOUT_1=0x00000000`（full speed）、`[PASS] TPC scan: active=12/12 TPC = 24/24 SM`；探测用临时驱动已移除，无手动写寄存器、改 BIOS 功耗开关或保活。
- **核心数澄清**：AD107 / `10de:28a0` 原生满 die 3 GPC × 4 TPC/GPC × 2 SM/TPC = **12 TPC / 24 SM**；更新前后只读读回均 12/12 TPC、24/24 SM 全 ON（0 OFF、0 RECONF、0 DEF），`guard` 没有增加核心；`UNLOCKED` 是 PLM/SS 算力覆盖读数，`CANARY: intact` 表示交棒后未被复位抹掉。
- **限制**：① 观察窗口仅冷启动后数分钟，尚未做长时负载/空闲、合盖/休眠、纯核显热切换或长时间正常关机验证；② 评论未附 `loader.log` 或冷启动后 `ssdiag` 文本文件，仅有文字摘录与 2 张 Gist 截图（截图采集于 **16:02 更新前基线**，非冷启动后；冷启动后读回为独立文本复测）；③ 无 helper/显式热切换保留路径验证（本机退化分支）；④ 待观察现象：无旧保活、无 CUDA 计算应用时 NVML 多次显示 `P0 / 约 14–17 W`（旧保活脚本下常见 `P8 / 约 1.5 W`），空闲 GPU 总利用率 0% 但桌面前台有 Edge/GameViewer 等显示活动，暂不能归因于 `guard`，也未核实功耗代价；⑤ 单卡单次；驱动由原报 616.92 换为 621.24。

## 平台与配置

| 项 | 值 |
| --- | --- |
| 报告者 | `ytmmi`（原 D#229 报告者） |
| 来源 | [D#229 评论 20976357](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/229#discussioncomment-20976357)（2027-01-01T08:32:29Z）；原帖 [D#229](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/229)（2026-11-11） |
| GPU | NVIDIA GeForce RTX 4060 Laptop GPU，AD107 `10de:28a0`，SUBSYS `12951D05`，BDF `0000:01:00.0`，VBIOS `95.07.16.80.e0`，8 GB；满 die 12 TPC / 24 SM，12/12 TPC 全 ON |
| 平台/系统 | MECHREVO 旷世 G16（GM6PG0Q，i5-13500H，AMI `N.1.13MRO15` 2023-06-20），32 GB；Windows 11 26H2 `26300.9711`；混合输出；Secure Boot OFF、CSM off；驱动 `32.0.16.2124`（621.24） |
| 工具/引导 | 官方 `v2.3.0-rc7`；内置 Disk 1 的 1 GiB ESP 型 FAT32 分区 `Z:`（`\EFI\BOOT\BOOTX64.EFI` 原位更新）；`tx.ini`：`i_know_what_i_am_doing=5`、`acpi_patch=all`、`acpi_patch_method=guard`；无 bcdedit/NVRAM 写入 |
| 结果 | 冷启动无保活保持 `UNLOCKED` + canary intact + 12/12 TPC=24/24 SM；guard 公开靶门退化分支（无 `_EJ*` helper）；短观察窗口 |

## 判读与边界

1. **guard 行为与退化**：ACPI 写入对象为两张 SSDT 的 3 个公开靶方法（`PXP_._OFF`、`POFF`、`GC6I`），同长替换为 `Return(0)+NoOp` 并读回验证；本机未找到 GPU 强锚 `_EJ*` 显式路径，guard 明确告警退化为 `full_nop-equivalent`，helper 数为 0。这与 `docs/acpi-patch-fine-grained-surgery.md` 的退化分支一致：可证明冷启动无保活保持算力解锁，但不能证明显式热切换保留能力。
2. **冷启动验证链**：禁用旧保活 → 正常关机 → 冷启动 → 无保活脚本/进程 → 混合输出不变 → rc7 事务全绿（SS/PLM/canary/D0）→ 只读 `ssdiag 0.9.14-fix492-522` `UNLOCKED`/canary intact/12 TPC 全 ON。相比原 D#229 的“CUDA 保活 + ASPM 关”程序层方案，本更新首次给出该机 rc7 `guard` 冷启动保持的现场样本，但前瞻性（无保活后等待时间）仅数分钟。
3. **核心数为原生满装**：更新前后与冷启动后均 12/12 TPC、24/24 SM、0 切分；不能把 `UNLOCKED` 误读为新增 SM；AD107 满 die 上限即 24 SM。
4. **缺失原始日志**：评论无附件；归档了 2 张 Gist 截图（原始 base64 内容已解码为 PNG：核心表局部裁切与完整窗口），内容为 16:02 更新前基线，不是冷启动后；冷启动后 `ssdiag` 只有评论文字摘录。`loader.log` 只有时间与关键行摘录，未附全文。
5. **功耗观察未定论**：无保活空载 NVML 多次 P0 / 14–17 W，旧保活下常见 P8 / 1.5 W；评论说明桌面有 Edge/GameViewer 等前台活动，GPU 总利用率 0%，不能归因于 `guard`，需后续受控空载/长稳测量。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`comment-20976357.md`](comment-20976357.md) | 追评正文快照（UTF-8，LF） | 4,091 | `f1cdaf1b1e75655b4a17cdccda05bd5b779c763646344cc64c9410ca2b573e83` |
| [`17-rc7-ssdiag-4060L-core-verdict.png`](17-rc7-ssdiag-4060L-core-verdict.png) | Gist 核心表/VERDICT 局部裁切（PNG，1710×733；16:02 更新前基线） | 146,175 | `00970b5579e4d4e9a9960ce85696ed8284f2e7be1939d5125cd980a91f6e2393` |
| [`18-rc7-ssdiag-4060L-full-window.png`](18-rc7-ssdiag-4060L-full-window.png) | Gist 完整窗口截图（PNG，2560×1600；16:02 更新前基线） | 457,241 | `6c46091a7a2334e517a23c0d3ea04da21fcc5e3052cb20c2e55651324e869097` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/229#discussioncomment-20976357>
Gist：<https://gist.github.com/ytmmi/2e38d8cf20cf9085ad248e26393f55c7>
