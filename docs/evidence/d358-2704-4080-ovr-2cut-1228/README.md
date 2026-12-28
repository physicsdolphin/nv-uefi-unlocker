# D#358 评论 20839364 / 20841222 — ASUS AD103 RTX 4080（`2704`）：双 plain RECONF 同时 OVR 回收，38→40 TPC / 76→80 SM（满 die）

来源：
- [Discussion #358 评论 20839364](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20839364)（报告者 `grayexoc`，2026-12-28T15:49:42Z）：原始 `ssdiag 0.9.5` 拓扑矩阵
- [Discussion #358 评论 20841222](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20841222)（同一报告者，2026-12-28T16:40:23Z）：按 OVR 建议执行后的成功读回与 GPU-Z 截图
- 中间建议：[本仓回复 20839544](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20839544)（2026-12-28T15:54:57Z）

归档日期：2026-12-29

## 结论先行

- **ASUS GeForce RTX 4080 16 GB（AD103 `10de:2704`，SUBSYS `1043:88a1`）** 在 Windows 11 + 驱动 `32.0.16.2101`（621.01，DCH）上，原始 `ssdiag 0.9.5` 矩阵为 **38/40 TPC = 76/80 SM**，7/7 GPC 活动，缺口为两处 **plain `[REC]`**：`GPC0.TPC0` 与 `GPC1.TPC0`（`OPT=0`、`RECONF=1`、`CTRL=0`、`OVR=0`、`STATUS=1`）；无 fuse/OFF、无 DEF。
- 接受 OVR 建议后，报告者称同一卡随后的 `ssdiag 0.9.5` 扫描读到 **40/40 TPC = 80/80 SM**，两处原 `[REC]` 单元均转为 active，7 个 GPC 全部可读；**Windows PnP `problem=0`**。GPU-Z 2.72.0 截图独立佐证 **10240 shaders / 320 TMUs / 112 ROPs**（stock 76 SM = 9728 shaders / 304 TMUs）。
- **首个双 plain RECONF 同时回收的 AD103 现场记录，且直接回到满 die 40/40 TPC / 80/80 SM**（4080 Super 的 SM 规模）。此前 [ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md) 的 ASUS 4080（另一块板，`1043:8900`）验证的是单切口 76→78 SM；本条在 `2704` 上验证 0.9.5 默认多目标选择（GPC0+GPC1 同一轮 arm/drop/restore）可同时回收两处 plain `[REC]`。
- **证据强度注意**：成功评论只有文字摘要 + GPU-Z 截图，**没有附原始 race 日志、post-unlock `ssdiag` 文本、EFI `loader.log` 或 `tx.ini`**；没有独立 CUDA SM 枚举、80 SM 执行正确性、性能 A/B 或长稳数据。报告者明确表示 "This confirms the topology readback. I haven't independently verified execution on all 80 SMs, performance gains or long-term stability." 本档按“报告文字 + GPU-Z 截图 + 前态矩阵”归档。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `grayexoc` |
| GPU | ASUS GeForce RTX 4080 16 GB，AD103 `10de:2704`，SUBSYS `1043:88a1`（GPU-Z `10DE 2704 - 1043 88A1`），AD103 Rev A1，5 nm，379 mm²，45900M transistors |
| VBIOS | `95.03.2B.40.48`（原始评论写 `95.03.2b.40.48`；GPU-Z 显示 `95.03.2B.40.48`，UEFI） |
| 驱动 | `32.0.16.2101`（NVIDIA 621.01，DCH / Win11 64；dated 2026-10-19，WHQL） |
| 显存 / 总线 | 16384 MB GDDR6X，256-bit，带宽 716.8 GB/s（GPU-Z） |
| 时钟（GPU-Z） | GPU 2205 MHz / Boost 2595 MHz / Memory 1400 MHz；Default 相同（stock clocks） |
| 显示/温度 | GPU-Z 顶部取样 `40.0 °C GPU Temperature`；无功耗、长稳或传感器日志 |
| 主机 / OS | 原始评论仅称 "NVIDIA 621.01 on Windows"；GPU-Z 显示 Win11 64 / DCH；CPU、主板、OS build、SB/HVCI/ReBAR 状态未提供（GPU-Z 显示 Resizable BAR **Enabled**） |
| 工具 | 原始/后续扫描均称 `ssdiag 0.9.5`；（推断按 20839544 指引使用 rc5 双门载荷 `v67-ad102-feat-reconf-open.bin` + `ssdiag 0.9.5 --ovr-race --sync-wpr --select 2704`，但未附实际命令/loader 日志） |

## 前态：双 RECONF 矩阵（评论 20839364 原文）

```text
GPC  OPT  RECONF  CTRL  OVR  STATUS   TPC0 TPC1 TPC2 TPC3 TPC4 TPC5   Active
 0    00    01     00    00    01     REC   ON   ON   ON   ON   ON      5
 1    00    01     00    00    01     REC   ON   ON   ON   ON   ON      5
 2    00    00     00    00    00      ON   ON   ON   ON   ON   ON      6
 3    00    00     00    00    30      ON   ON   ON   ON    -    -      4
 4    00    00     00    00    00      ON   ON   ON   ON   ON   ON      6
 5    00    00     00    00    00      ON   ON   ON   ON   ON   ON      6
 6    00    00     00    00    00      ON   ON   ON   ON   ON   ON      6
```

- 来源：单次 `ssdiag 0.9.5` 拓扑快照；报告者注明单独的 SS verdict 为 `UNLOCKED`，因此**不是干净的 stock 基线**（SS 解锁不改变 `OPT/RECONF/OVR` fuse 平面；`OVR=0` 下 RECONF 切口仍是 stock 拓扑）。
- 两处 `[REC]`：`GPC0.TPC0` 与 `GPC1.TPC0`，均为 `OPT=0, RECONF=1, CTRL=0, OVR=0, STATUS=1`；`GPC2/4/5/6` 全开；`GPC3` 宽度 4 TPC，`STATUS 0x30` 的高两位对应不存在的 TPC4/TPC5 槽位，不是切口。
- 报告者称 `DEFECTIVE` 与 `DISABLE_CP` 七行全 0；GR 与 STATUS 总数均为 38 TPC。
- **GR/STATUS 行序注意**：原始评论记 `GR reports 4/5/5/6/6/6/6 in unit order while STATUS gives 5/5/6/4/6/6/6 in physical GPC order`，ssdiag 标记索引 0、2、3；"counts match when sorted, but this capture alone cannot establish the unit mapping."
- 无解锁前后对照、CUDA SM 枚举或负载结果。

## 建议回复（本仓 20839544，摘要）

- 指出 GPC0.TPC0 + GPC1.TPC0 两处均为 plain RECONF，OVR 可同时取消两处 → **38→40 TPC / 76→80 SM（+5.26%）**，达到完整 80-SM AD103 配置。
- 提醒 `--ovr-race` 要求 UEFI loader 留开 `RECONFIG_PLM (0x8200d8)`（默认四写 payload 会关门，需 rc5 `v67-ad102-feat-reconf-open.bin` + `\tx-ada-feat-only.txt`），并给出 `ssdiag 0.9.5 --ovr-race --sync-wpr --select 2704`（默认选中全部 plain RECONF，或 `--gpc 0 --gpc 1`）的流程与验证清单（`OVR[0]=OVR[1]=1`、`GR_UNIT_TPC sum=40`、CUDA SM=80、GPU-Z 10240/320/112）。
- 强调易失 BAR0、`RACE-OK` 不等于驱动接受性、STOP/Freeze 后同 boot 禁盲重试。

## 成功回报（评论 20841222 原文）

> Thanks for the feedback! **My RTX 4080 (AD103) now reads 40/40 TPC and 80/80 SM**, up from 38/40 TPC and 76/80 SM in my original report. Both previously marked cells (GPC0.TPC0 and GPC1.TPC0) now show as active.
>
> The follow-up ssdiag 0.9.5 scan shows 40 TPCs in both GR and STATUS, with all seven GPCs readable. Windows PnP reported `problem=0`.
>
> The per-index warnings dropped from three to two. GR reports `4/6/6/6/6/6/6` and STATUS reports `6/6/6/4/6/6/6`. Only indices 0 and 3 differ now.
>
> This confirms the topology readback. I haven't independently verified execution on all 80 SMs, performance gains or long-term stability.

- 前态 38/40 TPC = 76/80 SM → 后态 **40/40 TPC = 80/80 SM**；两处原 `[REC]`（GPC0.TPC0、GPC1.TPC0）均 active；七个 GPC 可读；PnP `problem=0`。
- 后态 GR/STATUS 均为 40 TPC；per-index warnings 由 3 条降为 2 条（索引 0、3 仍不同，系 GR dense unit 顺序与 physical GPC 顺序的既有差异；总数一致）。
- 报告者未提供原始 `ssdiag` 文本/race 日志，且明确未独立验证 80 SM 执行、性能、长稳。

## 附件

| 文件 | 说明 | 大小 / 格式 | SHA-256 | 原 URL |
| --- | --- | --- | --- | --- |
| [gpu-z-40tpc.gif](gpu-z-40tpc.gif) | 评论内嵌 GPU-Z 2.72.0 截图（GitHub asset 实际为单帧 GIF89a，516×663） | 33,663 B / GIF89a / 516×663 | `28a73b552d0713fe652489233e483f21cfa2415a4461ab9a7acd8ff6b6093c55` | [GitHub asset](https://github.com/user-attachments/assets/7e8f2ab5-b6e4-4121-b722-c8b928921053) |

GPU-Z 2.72.0 截图关键读数：

- **Name** `NVIDIA GeForce RTX 4080`；GPU AD103，Revision A1，5 nm，Die Size 379 mm²，Release Date Nov 16, 2022，Transistors 45900M；
- BIOS Version `95.03.2B.40.48`，Subvendor **ASUS**，Device ID `10DE 2704 - 1043 88A1`；
- **ROPs/TMUs `112 / 320`**，**Shaders `10240 Unified`**（80 SM × 128；stock 76 SM = 9728），Texture Fillrate `830.4 GTexel/s`（对照 76 SM 参考 788.9），Pixel Fillrate `290.6 GPixel/s`；
- Memory 16384 MB GDDR6X，Bus 256-bit，Bandwidth 716.8 GB/s，PCIe x16 4.0 @ x16 4.0；
- Driver `32.0.16.2101 (NVIDIA 621.01) DCH / Win11 64`，Driver Date `Oct 19, 2026`，WHQL；
- GPU Clock `2205 MHz`，Boost `2595 MHz`，Memory `1400 MHz`（Default 相同）；
- `Resizable BAR` **Enabled**；Computing OpenCL/CUDA/DirectCompute/DirectML 勾选，Technologies Vulkan/Ray Tracing/PhysX/OpenGL 4.6 勾选；顶部温度取样 `40.0 °C`。

## 判读与限制

1. **双切口同时回收首次现场记录**：`GPC0.TPC0` + `GPC1.TPC0` 两处 plain `[REC]` 同时被取消，38→40 TPC / 76→80 SM；对应 `ssdiag 0.9.5` 多目标 OVR（0.9.2 起的 `--all-rec`/默认全部 plain RECONF 选择）在现场成功。其拓扑读回与 GPU-Z `10240 shaders / 320 TMUs` 相互吻合。
2. **证据缺口**：成功评论没有原始 `race` 输出（无 Phase 1/2/3 时间线、无 `RESULT=RACE-OK` 白纸黑字）、没有 post-unlock `ssdiag` 全文（只有文字摘要）、没有 EFI `loader.log`/`tx.ini`/`--select 2704` 命令回显。成功判断依据为报告者文字 + GPU-Z 截图；未见 `SS0/SS1`、`RECONFIG_PLM`、`OVR[0/1]`、`CANARY` 的原始后态读回。
3. **执行侧未验证**：报告者明确没有独立验证所有 80 SM 执行、CUDA SM 计数/`%smid`、计算正确性、性能增益或长期稳定性；GPU-Z 是驱动展示读数，不等价于 CUDA 正确性。不能据此给出 80-SM 性能倍率；拓扑层面的 +4 SM 理论上限约 +5.26%（相对 76 SM），实际需同钟 A/B。
4. **GR/STATUS 行序残差仍在**：后态 `GR 4/6/6/6/6/6/6` 与 `STATUS 6/6/6/4/6/6/6` 仍有 2 条 index warning（0/3），是 `GR` dense unit 顺序与物理 GPC 顺序不一致的已知表现（总计数均为 40）；原始矩阵未附，无法逐值复核。`GPC3` 的 4 TPC 宽度/缺席上槽位不是切口，也不应作为 OVR 目标。
5. **单卡单次、无平台细节**：CPU/主板/OS build、Secure Boot/HVCI 状态未提供；无 S3/S4、RTD3 回锁、重启重放、Linux、功耗/温度长稳或真实负载数据。GPU-Z 截图显示 Resizable BAR Enabled（BIOS 设置，非本项目 ReBAR 路径）。
6. **持久性边界**：按 OVR 机制，这些写全为易失 BAR0 寄存器，断电恢复 stock，需每次引导重放 loader + race；报告未重复验证冷/暖启动后的重放一致性。

## 关联

- 同卡单切口 OVR 完整验证（另一 ASUS 4080，`1043:8900`，76→78 SM + Linux/Windows Timing + 性能 A/B）：[ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md)
- 同 issue 其他 AD103 切口：[issue237-2705-ovr-race-1228](../issue237-2705-ovr-race-1228/README.md)（2705 GPC2.TPC0，66→68 SM）；高位 GPC 首例：[issue237-2689-gpc8-ovr-race-1228](../issue237-2689-gpc8-ovr-race-1228/README.md)（2689 GPC8.TPC0，66→68 SM）
- 机制与高 GPC 地址表：[cmp-fuse-shadow.md](../../cmp-fuse-shadow.md) §13
- 文档更新：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（AD103 节）、`docs/cmp-fuse-shadow.md` §13、`docs/evidence/ad103-4080-ovr-race-1228/README.md` 交叉引用
