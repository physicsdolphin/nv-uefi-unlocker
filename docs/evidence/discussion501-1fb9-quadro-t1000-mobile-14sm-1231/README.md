# Discussion #501 — NVIDIA Quadro T1000 Mobile（TU117 `10de:1fb9`）只读体检：14/16 SM，GPC0.TPC2 受保护 DEF，0 OFF/RECONF（2026-12-31）

来源：[Discussion #501](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/501)（报告者 `UsmanMallana`，2026-12-31T11:33:12Z 提交；General；归档 2026-12-31，0 条评论，1 张附件截图）

## 结论先行

- **只读样本，不是解锁成功报告**：报告者明确说明未建立成功的 TPC 解锁，仅运行 `ssdiag 0.9.14` 做硬件/拓扑只读体检；没有制盘、EFI/TX、写入或改 VBIOS。
- **卡与平台**：NVIDIA Quadro T1000 Laptop（移动工作站），TU117，`10DE:1FB9`，SUBSYS `1028:09C3`，VBIOS `90.17.42.00.44`，驱动 NVIDIA `596.86`；Dell Precision 7550，Windows 11 25H2。满 die TU117 = 2 GPC × 4 TPC × 2 SM = **8 TPC / 16 SM**；报告拓扑为 **14 SM / 896 CUDA / 4 GB VRAM**。
- **TPC 只读矩阵**：**7/8 TPC 活动 = 14/16 SM**。
  - GPC0：`STATUS=0x00000034`、`OPT=0x00000004`、`CTRL=0x00000000`、`DEFECTIVE=0x00000004`、`DISABLE_CP=0x00000004`；矩阵 `[ON] [ON] [DEF] [ON]`，禁用单元为 **GPC0.TPC2**，受保护缺陷 `[DEF]`。
  - GPC1：`STATUS=0x00000030`，其余掩码为 0；矩阵 `[ON] [ON] [ON] [ON]`。
  - 切口统计：**0 fuse/OFF、0 RECONF、1 protected defect DEF**；`GR_UNIT_TPC sum=7` 与同时读到的 `STATUS_OPT_TPC_GPC active=7/8` 一致。
  - 其他只读状态：ReBAR `can_rebar=no`、BAR1 256 MiB live aperture、4 GB 可用 framebuffer；TU11x fuse-shadow checklist PASS；TU11x Gen3 policy FAIL；`VERDICT [turing]: NOT_UNLOCKED`、canary cleared + SS gone。附件截图显示 `PMC_BOOT_0=0x167000a1`、`TPC die TU117`、`STATUS_OPT_TPC_GPC active=7/8 (MATCH)` 与 `TOPOLOGY CHECK ... consistent`，与正文矩阵一致。
- **报告者三个问题的归档答复**：
  1. **`1FB9` 是否预期为 GPC0.TPC2 受保护 DEF**：这张卡是合法的原厂切割形态（14/16 SM、896 CUDA、单 TPC 缺口且带 DEF/CP 保护）。单个样本不能证明所有 `1fb9` 都在同一位置切成 DEF；旧表把 Quadro T1000 Mobile 列为 12/16 SM / 768 CUDA，与本样本的 14/16 SM / 896 CUDA 不一致，因此应作为 **SKU/逐卡变体** 记录，不能把 12 SM（或 14 SM）当成所有 `1fb9` 的固定值。
  2. **是否确认本卡没有可回收的 `[OFF]` TPC**：就本卡当前读回而言是的——没有 fuse/OFF 或 RECONF，唯一缺口是受保护 `[DEF]`。标准 `tpc_unlock=all-off` 只清活动 GPC 内 `DEF=CP=0` 的健康 `[OFF]`，并保留 `[DEF]`，所以当前主线路径在本卡上没有可回收 TPC。强开受保护 DEF（如 `all-off-def`）只能作为诊断，受保护 DEF 可能是真实缺陷，会导致驱动异常/崩溃，不应作为日常解锁目标。
  3. **是否加入 TU117 兼容性矩阵**：已加入；矩阵、兼容性矩阵与社区记录均按“只读 14 SM `1fb9` 样本、GPC0.TPC2 DEF、0 可回收”归档，并注明与旧表 12 SM 规格列的差异。

## 判读与限制

1. **无原始 ssdiag 文本日志**：讨论只附 1 张 `ssdiag` 输出截图（1,879 × 630 PNG），没有完整文本/日志文件；正文寄存器值与截图中的关键行可互相对照，但归档无法替代逐字完整输出。
2. **只读、单卡、单次启动**：没有 EFI loader/TX、没有写入、没有尝试解锁；不是成功后报告，无性能、功耗、温度、长稳或恢复测试数据。
3. **DEF 的保护含义**：`OPT=DEFECTIVE=DISABLE_CP=0x4` 说明 GPC0.TPC2 被受保护地标为缺陷/禁用；`DEF=0` 本就不等于健康证明，这里反而是 `DEF=1`，不能假设可安全开启。标准 `all-off` 不触碰该位。
4. **与旧表的差异**：`docs/turing-tpc-unlock-matrix.md` 原先按 768 CUDA / 12 SM 记录 Quadro T1000 Mobile；D#501 的只读样本报告 896 CUDA / 14 SM。旧规格列与样本差异保留说明，改按逐卡/SKU 读回记录；本次未重新核对公开 SKU 规格表，不能据此断言所有 `1fb9` 都是 14 SM。
5. **其他状态项**：`TU11x Gen3 policy FAIL` 与 `can_rebar=no`（BAR1 256 MiB）是本次只读诊断输出的一部分，未做相关写入或验证，与 TPC 解锁结论分开看待；Secure Boot、HVCI、ReBAR 开关状态等未在正文记录。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `UsmanMallana` |
| 讨论 | [D#501](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/501)（General；2026-12-31T11:33:12Z；0 评论；1 张截图附件） |
| GPU | NVIDIA Quadro T1000 Laptop（移动工作站），TU117 `10DE:1FB9`（SUBSYS `1028:09C3`，VBIOS `90.17.42.00.44`，4 GB VRAM；报告拓扑 14 SM / 896 CUDA）；截图 `PMC_BOOT_0=0x167000a1` |
| 平台/系统 | Dell Precision 7550；Windows 11 25H2；NVIDIA 驱动 `596.86` |
| 工具 | `ssdiag 0.9.14`（只读；未制盘、未跑 EFI/TX、无写入） |
| 结果 | 7/8 TPC = 14/16 SM；GPC0.TPC2 `[DEF]`（GPC0 `STATUS=0x34`，`OPT=DEFECTIVE=DISABLE_CP=0x4`）；GPC1 4/4 ON；0 fuse/OFF、0 RECONF；`GR_UNIT_TPC sum=7` / `STATUS_OPT_TPC_GPC active=7/8 MATCH`；`VERDICT [turing]: NOT_UNLOCKED`；`can_rebar=no`、BAR1 256 MiB；TU11x Gen3 policy FAIL |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`discussion-501-body.md`](discussion-501-body.md) | Discussion 正文原始快照（GraphQL `body` 原字节，UTF-8，CRLF，46 行） | 1,865 | `016416ecf4b3d9098015ae231b7112e40c0fc82082db5d835f5266ab3621d1f9` |
| [`attachment-e0aee76f-071e-4ce9-85a5-12412f2ba137.png`](attachment-e0aee76f-071e-4ce9-85a5-12412f2ba137.png) | 报告者附的 `ssdiag` 输出截图（1,879 × 630，PNG RGBA） | 123,923 | `15c3c9f0d92bf7c898178353e260d592c265d22c57d390adcfebecb996ac5b1d` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/501>（归档时无评论，1 张附件已保存）。

## 关联

- 本记录补入 `docs/turing-tpc-unlock-matrix.md` 的 Quadro T1000 Mobile / `1fb9` 行新增样本说明与 `### discussion #501` 小节；同步更新 `docs/compatibility{,.en}.md` TU117 行和 `docs/community-reports{,.en}.md`。
- 同族 TU117 现场：#478（移动 GTX 1650 `1f9d`，`GPC0.TPC0` 健康 OFF，`all-off` 14→16 SM 成功）、#382（桌面 TU117 GTX 1650 `1f82` 14→16 SM）、#286（GTX 1630 `1f83` 开门/Code 43 判别记录）、D#358 评论 20914798（GTX 1660 TU116 `2184` 单受保护 DEF，`all-off-def` EFI 24/24 后 Windows Event 153 挂死，仅诊断）。
- 受保护 DEF 不作日常目标、`all-off-def` 仅诊断的通用提示见 `docs/turing-tpc-unlock-matrix.md` “读回与验证要点”。
