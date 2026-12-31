# Issue #498 — RTX 4070 Ti SUPER 16GB（AD102 `10de:2689`）只读体检：33/72 TPC = 66/144 SM，唯一 plain RECONF 位于 GPC7.TPC0（2026-12-31）

来源：[Issue #498](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/498)（报告者 `sodiumDB`，2026-12-31T11:01:35Z 提交；labels `documentation`、`report`、`ada`、`desktop`；归档 2026-12-31，0 条评论）

## 结论先行

- **只读样本，不是解锁成功报告**：仅运行管理员只读 `ssdiag 0.9.14 --select 2689` 与 `ssdiag --inventory`；没有制盘、没有跑 EFI/TX、没有 `--ovr-race` 或任何写入、未改 VBIOS、无 `loader.log`。
- **卡与平台**：RTX 4070 Ti SUPER 16 GB，AD102 `10de:2689`，SUBSYS `10DE1771`，BDF `01:00.0`，GPU part `2689-175-A1`，`PMC_BOOT_0=0x192000a1`，VBIOS `95.02.6c.00.39`；CPU Ryzen 7 9700X，主板 MSI B650M GAMING WIFI（MS-7E30，BIOS 1.80），32 GB DDR5-6000；Windows 11 24H2 `26100.9711`；驱动 `610.88`（`32.0.16.1088`，**LEGACY**）；295 W 功耗墙；ReBAR 未启用（BAR1 256 MiB）；SDEV absent、HVCI runtime clear、blocklist ON、Secure Boot unknown；同机另有 AMD Radeon iGPU `1002:13c0`，双显示器。
- **工具/操作**：`ssdiag-x86_64-windows-0.9.14.exe`（正文给出的 SHA-256 为截断形式 `28173cce…9a7c0c`）；2026-12-30 stock 启动；首次 `StartService ... win32 31` 因 360 主动防御在运行，退出 360 后同命令重扫 exit 0，退出即删服务，无重启、无前后对比。
- **只读 TPC 矩阵**：**33/72 TPC 活动 = 66/144 SM**（AD102 = 12 GPC × 6 TPC × 2 SM）。
  - 唯一 plain `[REC]` 切口：**GPC7.TPC0**（`RECONF[7]=1`，`OPT=OVR=CTRL=DEF=CP=0`），是当前唯一可走 Ada OVR race 的候选（潜在 **66→68 SM / 8448→8704 CUDA**）；本卡未实际运行 OVR。
  - `RECONF=[0,0,0,0,0,0,0,1,0,0,0,0]`、`OVR=[0×12]`；`OPT[5]=OPT[6]=0x1` → **GPC5.TPC0 / GPC6.TPC0 是 OPT OFF**，不能按 plain OVR 回收。
  - 切口统计：2 fuse/OFF、1 RECONF、9 protected defect DEF、27 TPC 位于整组禁用的 GPC 行（GPC0–4、GPC11 整组关闭；GPC2 另有 `OPT_GPC_DEFECTIVE=0x4`）；`OPT_GPC_DISABLE=0x81f`；`GR_UNIT_TPC sum=33` 与 `STATUS_OPT_TPC_GPC active=33/72 (MATCH)` 一致。
  - 门控/版本读回：`SECURE_FUSE_RESENSE_DISABLE (0x821058)=1`、`DISABLE_SW_OVR_STAT (0x820084)=1`、`EN_SW_OVERRIDE (0x820040)=1`；stock `FEAT_PLM` / `RECONFIG_PLM` 均为 `0xffffff8f`；`VERDICT [ada]: NOT_UNLOCKED`；`CANARY: cleared + SS gone`（冷启动匿名回锁的正常形态）。
- **与既往 2689 成功例的区别**：此前 2689 的 OVR 成功记录（#417、#398、#237 评论）切口为 **GPC8.TPC0**；本卡唯一 plain RECONF 在 **GPC7.TPC0**，补一个不同切口的只读样本；本卡候选未经过 OVR 实机验证。

## 判读与限制

1. **完整只读输出已归档**：报告者把完整 `ssdiag` 输出放在 gist（<https://gist.github.com/sodiumDB/57c8b596feb778c2d817ae8572af8007>，正文称 684 行）；归档时从 gist raw URL 抓取到的文件为 **648 行 / 51,680 字节**（`ssdiag-0.9.14-2689-readonly.txt`，报告者注明已省略磁盘/分区行）。正文与归档文件在拓扑/门控数值上一致；行数差异以实际 gist 快照为准。
2. **只读、单卡、单次启动**：没有写入/OVR/解锁，无 EFI 执行结果或 `loader.log`，无性能、长稳、S3/S4、游戏或 Tensor 测试；不能据本记录宣称 66→68 SM 成功。
3. **唯一候选 GPC7.TPC0 未实机验证**：`RECONF[7]=1`、其他掩码为 0 使其成为 plain RECONF 候选，但 `SECURE_FUSE_RESENSE_DISABLE=1` 与 `DISABLE_SW_OVR_STAT=1` 仍是 stock 门态；OVR race 是否能在此切口成功、是否稳定，需要后续写入实验与读回验证。`DEF=0` 也不是健康证明。
4. **GPC 整组禁用行不作当前 OVR 候选**：GPC0–4、GPC11 的整组禁用（`OPT_GPC_DISABLE=0x81f`）及 27 个位于其中的 TPC 属于另一层机制，不能用 plain RECONF OVR 直接回收；本记录不涉及整 GPC 解锁尝试。
5. **操作噪声**：首次 `StartService ... win32 31` 是 360 主动防御导致的加载失败，退出 360 后同命令 exit 0；服务随后删除，无重启。该过程不改变对只读寄存器值的判读。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `sodiumDB` |
| Issue | [#498](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/498)（2026-12-31T11:01:35Z；labels `documentation`/`report`/`ada`/`desktop`；0 评论） |
| GPU | RTX 4070 Ti SUPER 16 GB，AD102 `10de:2689`（SUBSYS `10DE1771`，BDF `01:00.0`，GPU part `2689-175-A1`，`PMC_BOOT_0=0x192000a1`，VBIOS `95.02.6c.00.39`） |
| 平台/系统 | AMD Ryzen 7 9700X / MSI B650M GAMING WIFI（MS-7E30，BIOS 1.80）/ 32 GB DDR5-6000；Windows 11 24H2 `26100.9711`；NVIDIA `610.88`（`32.0.16.1088`，LEGACY）；295 W；ReBAR OFF（BAR1 256 MiB）；SDEV absent、HVCI runtime clear、blocklist ON、Secure Boot unknown；AMD iGPU `1002:13c0` 同时枚举；双屏 |
| 工具 | `ssdiag 0.9.14`（`ssdiag --inventory` + 管理员只读 `ssdiag --select 2689`；首次因 360 `StartService win32 31`，退出 360 后重跑 exit 0；无 loader/TX/OVR/写入） |
| 结果 | 只读 33/72 TPC = 66/144 SM；唯一 plain RECONF GPC7.TPC0（潜在 66→68 SM，未实机验证）；GPC5/6.TPC0 为 OPT OFF；GPC0–4/GPC11 整组禁用；`OPT_GPC_DISABLE=0x81f`、`OPT_GPC_DEFECTIVE=0x4`；`GR_UNIT_TPC sum=33` MATCH；stock `FEAT_PLM`/`RECONFIG_PLM=0xffffff8f`；`VERDICT [ada]: NOT_UNLOCKED` |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-498-body.md`](issue-498-body.md) | Issue 正文原始快照（`gh issue view --json body` 原字节，UTF-8，LF，65 行） | 4,268 | `95da0945d8ebe3785bb46026eb0a596feb4d5c13b9b2e1804746ba20e299982c` |
| [`ssdiag-0.9.14-2689-readonly.txt`](ssdiag-0.9.14-2689-readonly.txt) | 报告者 gist 的完整只读 ssdiag 输出原始快照（gist raw URL，CRLF，648 行；已省略磁盘/分区行） | 51,680 | `5bbdc73497c42a575360d3ab9601a87dcb1528d47912fce39de8ec4b033ccdcc` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始 Issue：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/498>（归档时 0 条评论）。
原始 gist：<https://gist.github.com/sodiumDB/57c8b596feb778c2d817ae8572af8007>（原始文件 `ssdiag-0.9.14-2689-readonly.txt`；正文称 684 行，归档时 raw 快照为 648 行）。

## 关联

- 同步更新 `docs/compatibility{,.en}.md` 的 AD102 行与 AD102 小节、`docs/community-reports{,.en}.md` 的 #498 行。
- 同 ID `2689` 既往记录：#417、#398（2689 的 33→34 TPC 成功例，切口 GPC8.TPC0）、#237（AD102 OVR 机制，2689 切口记录为 GPC8.TPC0）；本卡不同切口（GPC7.TPC0）只读样本。
- Ada OVR/OPT 机制背景：#385（当前 40 系 OVR 只能取消 plain RECONF）、#414（AD104 OPT 层负结果，DSOV/resense 门）、#374（Ada `tpc_unlock` 的 `ETpcEdit`）、#455（AD106 `2808` 只读 24/36 SM、6 OPT/OFF、0 RECONF 样本）。
