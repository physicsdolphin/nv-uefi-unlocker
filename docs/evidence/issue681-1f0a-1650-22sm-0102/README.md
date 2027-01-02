# Issue #681 — EVGA GTX 1650（TU106 `10de:1f0a`）截图报告：ssdiag 显示 22 SM / 1408 CUDA，7 个 protected DEF 保留（2027-01-02）

来源：[Issue #681](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/681)（报告者 `threetwentysix`，2027-01-02T09:20:10Z 提交，2027-01-02T09:43:07Z 已关闭；0 条评论；原无 labels，归档时补 `documentation`, `report`, `TU10X`, `desktop`；正文仅一句英文 + 1 张截图；归档 2027-01-02）。

## 结论先行

- **这是截图级纯分享，不是完整事务记录**：正文仅 `edit: succesful 22SM unlock` 一句 + 一张 1710×908 截图。截图包含 GPU-Z 2.68.0 与 `ssdiag 0.9.16` 控制台输出；没有 `loader.log`、`tx.ini`、EFI/资产版本、payload hash、解锁前基线或评论补充，不能确认相比原始状态增加了多少 SM、使用哪条解锁路径，也无性能/长稳数据。
- **截图中的卡**：EVGA GeForce GTX 1650，GPU **TU106 A1**（`10DE 1F0A - 3842 1457`，VBIOS `90.06.5E.00.B3`，12 nm / 445 mm²，4 GB GDDR6 Micron 128-bit 192 GB/s，ROP/TMU 32/88，GPU 1410 MHz / Mem 1500 MHz / Boost 1740 MHz，驱动 `32.0.16.2147` / 621.47 Win11 64，Resizable BAR Disabled，PCIe x16 3.0 @ x16 3.0）。GPU-Z 显示 **1408 Unified Shaders**（对应 22 SM）。
- **ssdiag 控制台摘要**：`TPC die: TU106 (PMC_BOOT_0=0x166000a1 die=0x166; 3 GPC × 6 TPC × 2 SM = 18 TPC / 36 SM full die)`；`DEBUGCTRL_PLM/XVE_B_PLM/FLOORSWEEP_PLM/PMGR_E5C8_PLM/PMGR_E2B0_PLM/PMGR_E2B4_PLM=0xffffffff [OPEN]`，`XP3G_PLM0=0xbadf1100 [UNREADABLE:UNDECODED]`；`[PASS] TPC reverse shadow: active_tpcs=11 active_sms=22 (EN_SW_OVERRIDE=0x00000001; TU106 full-die baseline 36 SM)`。
- **拓扑**：GPC0 6 个 TPC 全 `[DEF]`（0 TPC / 0 SM，整组禁用）；GPC1 6 TPC / 12 SM；GPC2 5 TPC / 10 SM；总 **11/18 TPC = 22/36 SM**；`cuts: 0 fuse/OFF (yellow), 0 RECONF (orange), 7 protected defect DEF`。因此这是保留 GPC0 整组 + GPC2 一个 DEF 的 22 SM 局部状态，不是 36 SM 满 die。
- **判读**：`VERDICT [turing]: UNLOCKED (override values live)`；`CANARY: intact + SS live - no reset, nothing rewrote the state after handoff`；`[FAIL] ReBAR: BAR1 base=0xfc... aperture=256 MiB live_idx=8 (cap_idx=8/8)` 属 Turing 无 ReBAR 预期；`driver service removed (remove-when-done)`。只记录截图所示状态，不对标题的“22SM unlock”增量或过程背书。

## 文件清单

| 文件 | 说明 |
| --- | --- |
| `issue-681-body.md` | Issue 正文快照（含截图链接） |
| `gpuz-ssdiag.png` | 报告者截图（GPU-Z 2.68.0 + ssdiag 0.9.16 控制台；1710×908） |
| `SHA256SUMS.txt` | 本目录文件 SHA-256 清单 |

## 限制条件

- 无任何原始日志/配置/附件：无法核对 EFI 阶段、payload、canary 写入时机、SS/Quadro/Tensor 是否生效、ReBAR/启动介质/确认方式。
- 无解锁前基线；标题与正文被编辑过（`edit: succesful...`），不能据此断定解锁新增 SM 数量或此前是否失败。
- 单卡单次截图；无性能、数值正确性、长稳、睡眠/S3/S4、PROM hash。
- 7 个 protected DEF（含 GPC0 全组）仍是缺口；未尝试 `all-off-def` 强开。

## 关联

- 同 `1f0a` 的更完整记录：#642（满 14→36 SM + loader/ssdiag/clpeak）、#647（B85M + ECAM ReBAR）、#681 仅截图样本。
- 文档：`docs/compatibility{,.en}.md` TU106 节、`docs/community-reports{,.en}.md`。
