# Issue #425 — 无 iGPU 单卡（RTX 2060 `1e89`）在 `output=ultrafast` 下 NATIVE-GOP 失败；同时记录 `tpc_unlock=all-off` 15→20 TPC / 30→40 SM

来源：[issue #425](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/425)（2026-12-30T00:55:56Z 报，报告者 `z9nnne`，评论 2 条：2026-12-30T01:13:24Z、01:20:19Z）
归档日期：2026-12-30

## 结论先行

- **机器**：Intel Core i5-9600KF（**无 iGPU**）+ ASUS PRIME Z390-P（BIOS `2606`，10/24/2019，AMI Aptio V）+ 单张 **NVIDIA RTX 2060 6GB（`10de:1e89`，SUBSYS `87451043`，BDF `01:00.0`，TU104 `PMC_BOOT_0=0x164000a1`，VBIOS `90.04.63.00.e7`，UEFI GOP `0x5000d`）**，单台 2560×1440 DisplayPort 显示器。
- **系统**：Windows 11 26H2 `26300.9818`，NVIDIA `616.56`（LEGACY）与 `610.88`（GSP `610.57.01`）均复现；Secure Boot ON（Route B：Ubuntu shim 15.8 + MOK 签名 `grubx64.efi`）；CSM ON / OFF 均复现；ReBAR 不支持（BAR1 256 MiB）；USB 2.0 FAT32 启动盘，`Boot0006` 链 `Boot0000` `\EFI\MICROSOFT\BOOT\BOOTMGFW.EFI`。
- **Bug 现象（`v2.3.0-rc5`，main / rc6 同代码）**：`\tx.ini` 设 `output = ultrafast` 时，事务本身成功（`TPC-EDIT: RESULT OK - active TPC 15 -> 20, SM 30 -> 40`、`tu10x:unlock=true`、SS0/SS1/PLM/WPR2 读回正常），但 **NATIVE-GOP 4/4 失败**：`TX: native-GOP recovery failed: no gop handles after start - console left to bootmgfw`；Windows 在后台启动但物理屏无信号，`Event 6013` 启动时间由 14 s 增至 42–55 s。去掉 `output = ultrafast`（normal）后同机/同固件/同配置立即成功，`verified GOP child ... (2560x1440) after 0 probe(s)`。
- **纯分享数据（次）**：`tpc_unlock = all-off` 在 `1e89` 上成功把 **15/24 TPC（30/48 SM）→ 20/24 TPC（40/48 SM）**；normal 模式启动后的系统内 `ssdiag v0.9.12` 独立读回：`VERDICT [turing]: UNLOCKED (override values live)`、`total: 20/24 TPC active = 40/48 SM`、`CANARY: intact + SS live`；Run 3 稳定 4.5 小时。
- **两处缺陷/未知分开看**：
  1. `loader/src/gop_native.rs:453-460` 的 `verify_gop_child` 在 `attempt = 0` 用 `?` 提前返回 `EFI_NOT_FOUND`，使无 iGPU 机器上 0 个 `GraphicsOutput` handle 时根本进不到 `250 ms` 重试循环——这是确定的逻辑缺陷（main/rc6 仍在）。但报告者的 8-probe / 1750 ms 重试补丁仍 8/8 探测到 0 GOP handle，说明 **仅加重试不够**。
  2. **`ultrafast` 的第二因素未隔离**：报告者 1-bit A/B 显示只删 `output=ultrafast` 即恢复成功；`normal` 下 `Start()` 约 266–268 ms（pure UEFI）并创建 GOP child，`ultrafast` 下 `RomImage`→`probe 1` 总共约 46 ms、`Start()` 以 `EFI_SUCCESS` 迅速返回但无 child（报告者推测为 fast no-op；未证实）。`ultrafast` 同时跳过 `GOP-PROBE`/`SAMPLE`（`tx_prep.rs:47-63`、`main.rs:303-330`）并关闭 `detail_log!` 的 USB flush（`gop_native.rs:40-46`、`logging.rs` `FLUSH_MARKERS`）——哪些是必要因素未做单变量拆解。
- **6 次运行汇总**：`output=normal` **3/3 PASS**（2 次手动 + 1 次 armed `i_know_what_i_am_doing=5`，均 40 SM + 2560×1440）；`output=ultrafast` **3/3 FAIL**（含 8-probe 1750 ms 补丁）；失败轮在 pure UEFI + GSP 610.88 下无 bugcheck。
- **代码位置复核**：`loader/src/gop_native.rs:413-414`（`bind_explicitly` Start 后 `detail_log!`）、`:453-460`（`verify_gop_child` early `?`）、`loader/src/logging.rs`（`FLUSH_MARKERS` 含 `"NATIVE-GOP"`；ultrafast 走 `ULTRAFAST_FLUSH_MARKERS`）、`loader/src/tx_prep.rs:47-63` 与 `loader/src/main.rs:303-330`（ultrafast 跳过 `GOP-PROBE`/`SAMPLE`）。

## 机制与关键日志

- **失败轮（Run 4，pure UEFI / SB ON / ultrafast / 2 s auto-run）**：
  - `TPC-EDIT: RESULT OK - active TPC 15 -> 20, SM 30 -> 40; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff`；
  - `NATIVE-GOP: recovery begin` → `TX-ASSET-DIAG: \tx-native-gop.txt absent` → `PciIo RomImage slots raw: ptr=0x89690018 RomSize=130048 (0x1fc00)` → 约 41 ms 后 `TX: native-GOP recovery failed: no gop handles after start - console left to bootmgfw (a wrong reconnect is worse than none)`；
  - `HANDOFF-OUT: … tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true ga/ada:ss0_unlock=false …`（原始行中前置 `ss0=0xbadf5040` 槽与 `tu10x:` 段落并存，按原文归档）；
  - 失败轮 `RomImage` 8421 ms → 失败 8462 ms（41 ms）；CSM ON warm 轮约 2037 ms 失败。
- **成功轮（Run 3，pure UEFI / SB ON / normal / manual）**：`GOP-PROBE: 1 GOP handles` → `2560x1440 Bgr` → `binding Start=SUCCESS`（16977→17243 ms，约 266 ms）→ `probe 0 … belongs_to_target=true edid=yes(384B)` → `verified GOP child (2560x1440) after 0 probe(s)` → console rebound → complete。
- **8-probe 补丁（评论 1）**：`verify_gop_child` 捕获 `Status::NOT_FOUND` 后继续 7×250 ms；`RomImage` 7976 ms → probe 1 8272 ms（LoadImage..Start ≈46 ms），probe 1..7 全为 `0 GOP handles on the system (NOT_FOUND)`，最终 `no GOP handles on the system after Start (8 probes, ~1750 ms settle)`。报告者结论：early-return 是真实缺陷，但独立加重试对本机 ultrafast 不够。
- **去掉 ultrafast 的 1-bit A/B（评论 2）**：恢复未改 `v2.3.0-rc5`，仅从 `tx.ini` 删 `output = ultrafast`，保留 `i_know_what_i_am_doing = 5` + `tpc_unlock = all-off`：`GOP-PROBE: 1 GOP handles` → `Start=SUCCESS`（13351 ms）→ probe 0（14065 ms）verified 2560×1440 → 40 SM live，Event 6013 = 14 s。
- **系统内验证（normal-mode boot 后）**：`ssdiag v0.9.12`：`VERDICT [turing]: UNLOCKED (override values live)`、`total: 20/24 TPC active = 40/48 SM`、`CANARY: intact + SS live`。

## 边界与未决

- **无原始附件**：报告者没有上传完整 `loader.log`、ssdiag 文本或补丁二进制；issue 正文/评论内嵌了 4 个 run 的 key excerpts（Run 4 完整日志段、Run 3 NATIVE-GOP 段、8-probe 段、Ultrafast 修复后段）与 4-run/6-run 汇总。本档只归档公开线程快照，未伪造附件。
- **根因未闭环**：已确认 early-return 缺陷；但 ultrafast 下 Start 快速返回且无 child 的第二因素（跳过 `GOP-PROBE`/`SAMPLE`、关闭 `detail_log!` flush、时序提前、DP sink 尚未唤醒、`tx_prep` 差异等）未逐项隔离；报告者称将继续做硬件验证但截至归档无后续。
- **平台单一**：仅 i5-9600KF + Z390-P + RTX 2060 `1e89` + 单 DP 显示器；未在其他无 iGPU 主板/GPU 上验证；有 iGPU 机器因始终至少有 1 个 GOP handle 不会触发 early-return（但 second factor 可能存在）。
- **版本**：`v2.3.0-rc5` 提交 `e61374b539697a1318bcec2dc5966ce155b5388e`；报告者确认 `main` / `v2.3.0-rc6` 的 `gop_native.rs:453-460` 相同。修复状态：归档时未合并修复。
- **失败轮后继**：黑屏进入 Windows，无 bugcheck（pure UEFI + GSP 610.88），但无系统内寄存器读回；`ssdiag` 40 SM 证据仅来自 normal 成功轮。
- **Sleep/S4/长稳/性能**：无；Run 3 仅 4.5 h 稳定。`SB/CSM` 在 4-run 矩阵中未完全正交（Run 2 CSM ON vs Run 4 CSM OFF 均 ultrafast 失败；normal 在两种下均成功），但 ultrafast 与 normal 的对比在 CSM OFF pure UEFI 内是干净的 1-bit A/B。
- **关联**：#107（native GOP rebuild）、#228/#239（GOP handle 枚举/顺序）、#290（`output=ultrafast`）、#415（同 `1e89` 的 GPC0 复活，不同机器/路线）。

## 归档文件与哈希

| 文件 | 说明 | SHA-256 |
|---|---|---|
| [`issue-425-thread.md`](issue-425-thread.md) | 公开 issue 正文 + 2 条评论全文快照（含全部内嵌日志摘录） | `69fee9cd4845660cada1c701e8206d4bc179d80c34c58d3ed44efc30a878e634` |

`SHA256SUMS.txt` 覆盖该文件。原始 issue：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/425>。
