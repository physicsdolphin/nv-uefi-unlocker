# Issue #604 — HP Pavilion Gaming 15-dk1xxx（i5-10300H + MUXless）+ RTX 2060 Max-Q（TU106 `10de:1f12`）：rc7 + disable-rtd3，30→36 SM / 2304 CUDA + SS/Quadro UNLOCKED（2027-01-02）

来源：[Issue #604](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/604)（报告者 `KelraXenis`，2027-01-01T19:07:33Z 提交，2027-01-02 03:07 +08；原无 labels，归档时补 `documentation`, `report`, `TU10X`, `mobile`；0 条评论；正文中英双语）。附件 3 个 + 正文内 2 张截图已归档。

## 结论先行

- **卡与平台**：NVIDIA GeForce RTX 2060 with Max-Q Design 6 GB（Samsung GDDR6），**TU106 `10de:1f12`**，SUBSYS `8741103C`（正文写法 `103c:8741`），`PMC_BOOT_0=0x166000a1`，VBIOS `90.06.53.00.6d`；HP Pavilion Gaming Laptop 15-dk1xxx（光影精灵 6，board `HP 8741`，BIOS `F.45` 2023-07-07），Intel Core i5-10300H，12 GB DDR4-2400，**无独显直连（MUXless / Optimus，核显 Intel UHD `8086:9bc4` 混合输出）**；Windows 11 23H2 `22631.3593` + NVIDIA 581.83（32.0.15.8183，**GSP 模式 `EnableGpuFirmware=1`**，`EnableRuntimePowerManagement=0` RTD3 suppressed）；Secure Boot OFF，纯 UEFI 无 CSM。
- **过程与配置**：官方 **v2.3.0-rc7**（`v67-tu10x-four-plm.bin`，`fnv1a32=0xa3e49685`，all-gates 12-write；官方预编译，无本地修改）+ `ssdiag 0.9.14`；Windows 端先运行 `tools/disable-rtd3.ps1` 与 `tools/windows/enable-turing-unlock.ps1` 并重启；`tx.ini` 设 `tpc_unlock = all-off`、`rebar = auto`（BAR1 硬件上限 256 MiB，REBAR-AUTO 安全拒绝零写入，保持 256 MiB 属预期）；FAT32 U 盘启动，CONFIRM 按 Space 确认后一次通过全链并自动链回 Windows。
- **EFI 结果（`loader.log` 关键行）**：`10de:1f12 -> asset family 'tu10x'`；payload 64,000 B `fnv1a32=0xa3e49685` 匹配固定镜像；TPC-EDIT 早期校验 `die TU106 (die_id=0x166)`；`TX: fwsec ok (WPR2 verified)`；booter bundle 59,136 B / sigs 16；`TX: booter fired` / `execution verified`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`QUADRO 0x409654=0x03900888 (was 0x00000080) READOUT_0 0x409660=0x000002f3->0x000003c0`；`TPC-EDIT: PLAN auto=all-off resolved_unlock=[0x1,0x1,0x1,0,0,0,0]`，`STATUS before=[0x1,0x1,0x1,0,...] after=[0,...]`，**`RESULT OK - active TPC 15 -> 18, SM 30 -> 36`**（`GPC-LEVEL` 未触碰，`EN_SW_OVERRIDE=1`，required PLM gates stayed open）；stock signature restored；`native-GOP rebuild skipped`（目标无 GOP child，console 在核显）；`FINAL: transaction complete`；`HANDOFF-OUT ... tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x8 readout=0 | tu10x:unlock=true`；`CHAIN: LoadImage` 链回 Windows。
- **厂态拓扑与系统内验证（`ssdiag 0.9.14` 全文 59,414 B）**：厂态 **15/18 TPC = 30/36 SM（1920 CUDA）**，`GPC0/1/2.TPC0` 三个健康 `[OFF]`，0 DEF；解锁后 **18/18 TPC = 36/36 SM（2304 CUDA）**，`GR_UNIT_TPC sum=18`、`STATUS_OPT_TPC_GPC active=18/18 (MATCH)`，三 GPC 各 6 TPC / 12 SM；GPU-Z 截图 **2304 Unified Shaders / 144 TMUs / 48 ROPs**；`VERDICT [turing]: UNLOCKED (override values live)`、`CANARY: intact + SS live`；`[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT=0x00000000`；PLM gates `7/8 OPEN, 1 UNREADABLE (XP3G_PLM0=0xbadf1100 UNDECODED), 0 CLOSED`；`BAR1 = 256 MiB live_idx=8`（硬件上限，ReBAR 不适用）。
- **说明**：ssdiag 原文同时印出 `[FAIL] TPC reverse shadow`（`EN_SW_OVERRIDE=0x00000001`，TU106 full-die baseline 36 SM）与 `[FAIL] ReBAR`（256 MiB 上限）；归档按原文保留，不代表解锁失败——同一输出后文明确 `total: 18/18 TPC = 36/36 SM`、`cuts: 0 fuse/OFF, 0 RECONF, 0 protected defect DEF`、`VERDICT [turing]: UNLOCKED`。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-604-body.md` | — | Issue 正文全文（中英双语） |
| `RTX2060_MaxQ_1f12_GitHub_Report.md` | 12,631 | 报告者随附详细报告（原文件含控制字符转义，原样保留） |
| `loader.log` | 67,745 | 解锁轮完整 UEFI loader 日志 |
| `2060mq_unlocked.txt` | 59,414 | 解锁后 `ssdiag 0.9.14` 完整输出 |
| `ssdiag-pre-unlock.png` | 83,972 | 解锁前 ssdiag 截图（`NOT_UNLOCKED`，15/18 TPC） |
| `ssdiag-post-unlock.png` | 81,447 | 解锁后 ssdiag 截图（`UNLOCKED`，18/18 TPC） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

原始附件：[RTX2060_MaxQ_1f12_GitHub_Report.md](https://github.com/user-attachments/files/37086030/RTX2060_MaxQ_1f12_GitHub_Report.md)、[loader.log](https://github.com/user-attachments/files/37086033/loader.log)、[2060mq_unlocked.txt](https://github.com/user-attachments/files/37086032/2060mq_unlocked.txt)、截图 [1](https://github.com/user-attachments/assets/591633d5-f2ef-40cc-bf33-fcbf3bc94380) / [2](https://github.com/user-attachments/assets/83c6742f-e5de-415b-9949-01a0d57a355c)。

## 限制条件

- 报告者未提供性能 A/B、长时烤机、S3/S4 或电池模式数据；仅解锁后状态读回 + GPU-Z 截图。
- **MUXless 混合输出**形态依赖 `EnableRuntimePowerManagement=0` 保留；未做不设键对照轮，故本机 RTD3 单变量因果未隔离。
- GPU 驱动为较新的 581.83 GSP 模式（非 621.47）；核心解锁由 `tpc_unlock=all-off` 经 Turing 12-write 金标完成（`GPC-LEVEL` 未触碰），与 GPC 层方案区分。
- 随附 Markdown 报告原件含控制字符（`tx.ini`/`v2.3.0` 等词在附件中显示为缺字），以 `loader.log`/`ssdiag` 原始文件为准。

## 关联

- 同 `1f12` 此前无完整实测点（兼容矩阵只在 TU106 "其余" 列出）；同系 `1f15` MUXless 回锁 / 独显直连成功 #547、`1f11` #359、`1f08` #338/#349/#516/#523、`1f0a` #449/#538。
- 兼容性矩阵：`docs/compatibility{,.en}.md` TU106 节；社区报告：`docs/community-reports{,.en}.md`。
