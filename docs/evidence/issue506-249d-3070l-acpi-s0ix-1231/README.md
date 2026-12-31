# Issue #506 — RTX 3070 Laptop（GA104M `10de:249d`）S0ix 丢锁根因：ACPI `PG00._OFF` 断轨，no-op 后 6/6 长睡保留 vs 对照 3/4（2026-12-31）

来源：[Issue #506](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/506)（报告者 `AKnight67`，2026-12-31T12:48:27Z 提交；labels `bug`/`documentation`/`report`/`ampere`/`mobile`/`UEFI`/`OS/Platform`；归档 2027-01-01，0 条评论）

## 结论先行

- **S0ix 丢锁根因定位到 ACPI `PG00._OFF`**：Clevo NH5xEPER（Insyde 1.07.09，AMD Ryzen Cezanne，混合无 MUX，独显 BDF `01:00.0`，SUBSYS `1558:50f2`，固件阶段无独显 GOP，只有 S0ix / 无 S1–S3）上，官方 **v2.3.0-rc3** ESP 驻留 loader 解锁后，长睡时偶发 `PLM` 回 stock `0xffffff8f`、SS0/SS1 回 stock，且无 `Kernel-Boot 0x2`、`loader.log` 不变。
- **补丁**：用 `tools/acpi_patch_gen.py` 对 `ssdt-04.aml`（SSDT/EDK2，`\_SB.PCI0.GPP0.PowerRes:PG00`）离线生成 descriptor，仅改方法体 `PG00._OFF` @0x737（152 B）为 `A4 00 + A3×150`（`Return(0)+NoOp`），保留 `_PR0/_PR2/_PR3` 引用与 `_ON`/`_STA`/`GC6I`；loader 读回 `ACPI-PATCH: PASS ... verified by read-back`、`FINAL 1/1`。
- **A/B 结果**：补丁侧 6/6 次 S0ix 唤醒保持 `UNLOCKED`（含 168/168/166 s 长睡），读回 `PLM 0xffffffff / SS0 0x88888888 / SS1 0x8 / READOUT_1 0`；无补丁对照 3/4 保持，第 4 次 171 s 长睡后变 `NOT_UNLOCKED`（`PLM 0xffffff8f`、`SS0 0x03000141`、`SS1 0x00000007`、`READOUT_1 0x00400080`）。写回补丁重启后 loader 重放恢复。
- **旁证**：同机 `acpi_patch=scan` 在 rc3 报 0 targets（18 表）是因为占位 SSDT `P010` 抢锚（#507），所以本机用 descriptor 档；与 #99 的 S0ix 间歇丢锁现象、rc7 `guard` 只 no-op `_OFF` 的机理一致。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `AKnight67` |
| Issue | [#506](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/506)（2026-12-31T12:48:27Z；labels `bug`/`documentation`/`report`/`ampere`/`mobile`/`UEFI`/`OS/Platform`；0 评论） |
| GPU | RTX 3070 Laptop GPU（GA104M）`10de:249d`（SUBSYS `1558:50f2`，BDF `01:00.0`，AMD iGPU 混合无 MUX，固件阶段 headless） |
| 平台/系统 | Clevo NH5xEPER，Insyde BIOS 1.07.09，AMD Ryzen Cezanne；Windows 11（仅 S0ix 低电量待机，S1/S2/S3 不支持，休眠可用） |
| 工具 | 官方 `v2.3.0-rc3`（`BOOTX64.EFI` SHA-256 `2cd5827e…`），ESP 驻留自动确认；`ssdiag` 精简档（无 CANARY 行）；`tools/acpi_patch_gen.py` 生成 `acpi_patch=patch` descriptor |
| 结果 | 补丁 6/6 S0ix 保留（含 168/168/166 s）vs 对照 3/4（171 s 长睡丢锁）；补丁只 no-op `PG00._OFF`，不改 `_PRx/_ON/_STA`；`sleepstudy` + 事件日志 + loader.log 未变三条判据确认纯 S0ix |

## 判读与限制

1. **样本量小、非双盲**：补丁 6 次 vs 对照 4 次，对照仅丢 1 次（长睡）；短睡两侧都存活；不能给出丢锁概率或所有机型普适的统计结论，但 A/B 方向与 `PG00._OFF` 断轨机制一致。
2. **精简 ssdiag 无 CANARY**：本机只读工具无 CANARY 行，无法观察 canary 是否被重置；判据为 PLM/SS0/SS1/READOUT_1 与 `sleepstudy`/`loader.log`。
3. **单一平台/表集**：AMD Insyde 表集把 `PowerRes` 放在根口下而非 PEGP 内；rc7 的 `guard`/自动扫描在其他平台的具体命中需按 ACPI 表核对；本机 rc3 需 descriptor 档（#507 的占位 SSDT 抢锚）。
4. **证据只在外部 gist**：报告者给出 gist（sleep A/B README/log、sleepstudy、ssdiag、loader log、ACPI 表 base64），本归档只保存正文快照，未镜像 gist 文件。
5. **临时改动的电源设置**：测试中临时改过混合睡眠 AC 1→0、RTCWAKE AC 0→1、`powercfg /h off/on` 并已恢复；用 `SetSuspendState` 触发的 3 次变成 S4 恢复（loader 重跑）已排除。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-506-body.md`](issue-506-body.md) | Issue #506 正文快照（UTF-8，LF） | 6,240 | `209925766bbbae7ae74cbb9486511fa7d6779ddd664d2de6e887a0a645ad890b` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/506>
