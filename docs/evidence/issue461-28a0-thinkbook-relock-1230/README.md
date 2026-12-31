# Issue #461 — Lenovo ThinkBook 16+ 2024（21LE，RTX 4060 Laptop `10de:28a0`）：RTD3=0 + 手写 ACPI 5 处 no-op 后进 Windows 仍掉锁（2026-12-30）

来源：[Issue #461](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/461)（报告者 `Kiokuya`，2026-12-30T16:03:41Z 提交；归档日期 2026-12-31）

## 结论先行

- **平台**：Lenovo ThinkBook 16+ 2024 21LE（`LNVNB161216`），BIOS `NJCN66WW`（2025-09-18），Core Ultra 9 185H + RTX 4060 Laptop 8GB（AD107 `10de:28a0`，SUBSYS `3F1117AA`，BDF `31:00.0`，root port `00:1c.0`，VBIOS `95.07.40.40.89`）；Windows 11 26H2 `26300.9807` UEFI，Secure Boot OFF，HVCI OFF；驱动 `32.0.15.9186`（591.86，2026-01-20），`EnableGpuFirmware` unset（LEGACY）；Advanced Optimus Yes，但 BIOS `GraphicsDevice` 仅 `Switchable Graphics` / `UMA Graphics` 两档（无 Discrete）。
- **核心现象**：loader 事务每次全绿（`SS0=0x88888888`、`SS1=0x8`、`POST-FLR: verified`、`CANARY-SET readback ok`、`HANDOFF-OUT ... canary=intact`），但进 Windows 后 `ssdiag` 恒为 `VERDICT [ada]: NOT_UNLOCKED` + `CANARY: cleared + SS gone`。
- **六组配置全失败**：
  1. 混合默认，v2.2.1 全绿 → Windows NOT_UNLOCKED / canary cleared
  2. NVIDIA GPU（Advanced Optimus）+ RTD3=0，同
  3. 自动（混合）+ RTD3=0，同
  4. `acpi_patch = all` → REFUSED（无强锚点），v2.3.0-rc7 全绿 → 同
  5. 手写 mode patch 3 edits（ssdt-18 ×2、ssdt-1a ×1），v2.3.0-rc7 `FINAL 2/2` → 同
  6. 手写 mode patch 5 edits（+ `PXSX._OFF`、`PXSX._PS3`），`FINAL 2/2` → 同
- **已排除 RTD3/断轨**：`EnableRuntimePowerManagement=0`（RTD3 suppressed），`POWER: card PMCSR = D0`，root port `00:1c.0` PMCSR = D0 → rail intact。
- **ACPI 自动锚定失败**：`ACPI-AUTO: 31 candidate DSDT/SSDT table(s) walked`，`0 target(s) proposed`，`REFUSED: no strong _ADR anchor for GPU bus(es) [49]`；`acpi_patch = scan` 报 `no GPU anchor found (no _ADR match, no PEGx name)`。原因推测：GPU 根口在 ACPI 中叫 `RP01`（非 `PEGx`），GPU 节点为 `\_SB.PC00.RP01.PXSX`，`_ADR == bus<<16` 与 PEGx 名字两条锚均匹配不到。
- **手写补丁**（`tx-acpi-patch.txt`，4.7 KB）：`ssdt-18`（SSDT CB-01 43554 B，sha `bc7c7851…`）`\_SB.PC00.RP01.PXP_._OFF`（0x59dc, 372 B）与 `RP01.POFF`（0x639d, 535 B）；`ssdt-1a`（SSDT CB-01 8704 B, NvdPegTb，sha `e817d67d…`）`\_SB.PC00.GC6I`（0xd5d, 110 B）、`RP01.PXSX._OFF`（0x7d1, 36 B）、`RP01.PXSX._PS3`（0x846, 63 B，`OMPR==3` 门）。全部 no-op；`PXSX` 无 `_PR3`；DSDT 中 RP01 下仅 `PXSX.WRST/MRST` 的 `_ON/_OFF`。
- **其他**：两个 GOP 句柄均 `on_target=false`（console 在核显），`native-GOP rebuild skipped`。火绒 6.x 会以 `StartService failed: win32 1450` 拦 `ssdiag-pmxdrv-<pid>.sys`，退出火绒或按 SHA1 加例外后正常。

## 开放问题

- ACPI 断轨路径全封后仍 `CANARY cleared + SS gone`，是 EC 侧自主断轨还是驱动 init 整片复位？建议的判别方式（safeboot/无驱动读回、还需打哪些靶）？兼容性矩阵中 28a0 的 4 台成功案例均非 ThinkBook 16+，无同型号先例。

## 文件

| 文件 | 说明 |
| --- | --- |
| `issue-461-body.md` | Issue 正文快照 |
| `comments.md` | 评论快照（附件链接） |
| `loader-rc7-acpi-5edits.log` | v2.3.0-rc7 + 5 处 ACPI 编辑的 loader 日志（CRLF 文本，字节原样归档） |
| `ssdiag-after.txt` | 进 Windows 后 ssdiag |
| `acpi-scan.txt` | `acpi_patch = scan` 输出 |
| `tx-acpi-patch.txt` | 手写 ACPI 补丁描述符（4.7 KB） |
| `thinkbook-21le-acpi-tables.zip` | 31 张原始 DSDT/SSDT 表 |
| `SHA256SUMS.txt` | 归档文件 SHA-256 清单 |
