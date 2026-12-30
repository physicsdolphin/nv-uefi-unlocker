### Summary（摘要）

Lenovo ThinkBook 16+ 2024（21LE，Core Ultra 9 185H + RTX 4060 Laptop 8GB，`10de:28a0`，AD107，BDF 31:00.0）。
BIOS 的 `GraphicsDevice` 只有 `Switchable Graphics / UMA Graphics` 两档（无 Discrete；Advanced Optimus 为 Yes，但只在驱动层动态切）。
loader 事务每次全绿（`SS0=0x88888888 SS1=0x8`、`POST-FLR: verified`、`CANARY-SET readback ok`、`HANDOFF-OUT ... canary=intact`），但进 Windows 后 `ssdiag` 恒为 `NOT_UNLOCKED` + `CANARY: cleared + SS gone`。

已排除：`EnableRuntimePowerManagement=0`（RTD3 suppressed，`POWER: card PMCSR = D0`，`root port 00:1c.0 PMCSR = D0 -> rail intact`）；显示模式 NVIDIA GPU（Advanced Optimus）与 自动（混合）都试过；手写 ACPI 补丁把 `RP01.PXP_._OFF`、`RP01.POFF`、`GC6I`、`RP01.PXSX._OFF`、`RP01.PXSX._PS3` 全部 no-op（`FINAL 2/2 verified by read-back`）后仍掉锁。

### Hardware / firmware（硬件/固件）

```
BOARD:   LENOVO 21LE (LNVNB161216), BIOS NJCN66WW 09/18/2025
OS:      Windows 11 26H2 26300.9807, UEFI, Secure Boot OFF, HVCI OFF
CPU:     Core Ultra 9 185H
GPU:     NVIDIA GeForce RTX 4060 Laptop GPU, 10de:28a0 SUBSYS 3F1117AA, BDF 31:00.0 (root port 00:1c.0)
VBIOS:   95.07.40.40.89
Driver:  32.0.15.9186 (591.86), 2026-01-20, EnableGpuFirmware unset (LEGACY)
BIOS GraphicsDevice selections: Switchable Graphics, UMA Graphics  (NO Discrete)
Advanced Optimus: Yes (NVIDIA App 显示模式: 自动 / NVIDIA GPU / Optimus)
```

安装方式（无 U 盘）：磁盘 0 尾部既有 867 MiB 未分配空间建 300 MB FAT32 分区（V:），`bcdedit /copy {bootmgr}` 建固件项 `nv-uefi-unlocker` → `V:\EFI\BOOT\BOOTX64.EFI`，`i_know_what_i_am_doing.txt = 5` 自动重放。loader：先 v2.2.1，后 v2.3.0-rc7（为了 `acpi_patch`）。

### What was tried / Procedure（尝试过程）

| # | 显示模式 | RTD3 键 | ACPI 补丁 | loader 事务 | Windows 内 ssdiag |
|---|---|---|---|---|---|
| 1 | 混合 | 缺省 | 无 | v2.2.1 全绿，canary intact | `NOT_UNLOCKED`, `CANARY cleared` |
| 2 | NVIDIA GPU（Advanced Optimus） | 0 | 无 | v2.2.1 全绿，canary intact | `NOT_UNLOCKED`, `CANARY cleared` |
| 3 | 自动（混合） | 0 | 无 | v2.2.1 全绿，canary intact | `NOT_UNLOCKED`, `CANARY cleared` |
| 4 | 自动（混合） | 0 | `acpi_patch = all` → **REFUSED** | v2.3.0-rc7 全绿 | `NOT_UNLOCKED`, `CANARY cleared` |
| 5 | 自动（混合） | 0 | 手写 `mode patch` 3 edits（ssdt-18 ×2, ssdt-1a ×1） | v2.3.0-rc7 全绿，`FINAL 2/2` | `NOT_UNLOCKED`, `CANARY cleared` |
| 6 | 自动（混合） | 0 | 手写 `mode patch` 5 edits（+ `PXSX._OFF`, `PXSX._PS3`） | v2.3.0-rc7 全绿，`FINAL 2/2` | `NOT_UNLOCKED`, `CANARY cleared` |

ACPI 自动锚定被拒：
```
ACPI-AUTO: 31 candidate DSDT/SSDT table(s) walked
ACPI-AUTO: 0 target(s) proposed, 0 note(s)
ACPI-AUTO: REFUSED: no strong _ADR anchor for GPU bus(es) [49] (weak/no anchor never writes) - zero table writes
```
`acpi_patch = scan` 报告：`EXPLICIT RESULT: no GPU-anchored _EJ* explicit path found` / `NOTE no GPU anchor found (no _ADR match, no PEGx name) - targeting refused`。
猜测原因：本机 GPU 根口在 ACPI 里叫 `RP01`（不是 `PEGx`），GPU 节点是 `\_SB.PC00.RP01.PXSX`，`_ADR == bus<<16` 和 PEGx 名字两条锚都匹配不到。

手工分析（scan 导出的 31 张表）与描述符（`mode patch`，由 `tools/acpi_patch_gen.py --noop-method … --pick N --force` 生成，4.7 KB）：

| 表 | sha256 | 对象 | body | 处理 |
|---|---|---|---|---|
| `ssdt-18` (SSDT CB-01, 43554 B) | `bc7c7851…` | `\_SB.PC00.RP01.PXP_._OFF`（PowerResource `PXP_` 第 2 个候选，第 1 个在 RP11） | 0x59dc, 372 B | no-op |
| `ssdt-18` | 同上 | `\_SB.PC00.RP01.POFF` | 0x639d, 535 B | no-op |
| `ssdt-1a` (SSDT CB-01, 8704 B, NvdPegTb) | `e817d67d…` | `\_SB.PC00.GC6I` | 0xd5d, 110 B | no-op |
| `ssdt-1a` | 同上 | `\_SB.PC00.RP01.PXSX._OFF`（调 `RP01.POFF`） | 0x7d1, 36 B | no-op |
| `ssdt-1a` | 同上 | `\_SB.PC00.RP01.PXSX._PS3`（`OMPR==3` 门 → 调 `PXP_._OFF`） | 0x846, 63 B | no-op |

`_SB.PC00.RP01.PXSX` 没有 `_PR3`；DSDT 里 RP01 下只有 `PXSX.WRST/MRST` 的 `_ON/_OFF`。

### EFI execution result（EFI 执行结果）

```
TX: V67 present - unlock mode ... payload fnv1a32=0x88990799 matches the pinned image (ad102)
TX: execution verified
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
SELECTOR RESULT: QUADRO 0x823808=0x03900888 ...
POST-FLR: verified (selectors survive AON)
CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok
FINAL: transaction complete, all DMA released, bridge BME restored
HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0
ACPI-PATCH: 2 descriptor(s) parsed, 5 edit(s) total
ACPI-PATCH: PASS SSDT/CB-01 sha256 bc7c7851f896..->fdae15716167.., 2 edit(s), verified by read-back
ACPI-PATCH: PASS SSDT/CB-01 sha256 e817d67d23b1..->d7d6ef9068bb.., 3 edit(s), verified by read-back
ACPI-PATCH: FINAL 2/2 table(s) patched and verified by read-back
CHAIN-BOUNDARY: StartImage enter
```

另：两个 GOP 句柄都 `on_target=false`（console 在核显），即使在 NVIDIA GPU 模式下也是；`native-GOP rebuild skipped`。

### In-OS verification（系统内验证）

每次 ssdiag 形态一致（v2.3.0-rc7 + 5 edits 那次）：

```
VERDICT [ada]: NOT_UNLOCKED
CANARY: cleared + SS gone - a reset hit this boot after the EFI handoff (expected anonymous relock)
POWER: card PMCSR = D0 (0x0008)
POWER: root port 00:1c.0 VEN_8086&DEV_7E38 PMCSR = D0 (0x0000) -> rail intact
POWER: RTD3 policy = 0 (suppressed)
```

（火绒 6.x 会以 `StartService failed: win32 1450` 拦 `ssdiag-pmxdrv-<pid>.sys`，退出火绒或按 SHA1 加例外后正常；0.8.24 内嵌 pmxdrv SHA1 = `b44dc2166a8c33a570c2c96d89f23653d9880023`。）

### Performance comparison（性能对比）

未测：解锁从未在 Windows 内保留，无法做 A/B。

### Limitations and related reports（限制条件与相关记录）

- 混合本、BIOS 无 Discrete、Advanced Optimus 仅驱动层动态切；兼容性矩阵里 28a0 的 4 台成功案例都非 ThinkBook 16+，无同型号先例。
- 问题：ACPI 断轨路径全封后仍 `CANARY cleared + SS gone`，是 EC 侧自主断轨还是驱动 init 整片复位？有没有建议的判别方式（safeboot/无驱动读回、还要打别的靶）？
- 附件：`loader-rc7-acpi-5edits.log`、`ssdiag-after.txt`、`acpi-scan.txt`、`tx-acpi-patch.txt`、`tx.ini`、`V:\acpi\` 31 张原始表（dsdt.aml + ssdt-00..1d.aml）。

