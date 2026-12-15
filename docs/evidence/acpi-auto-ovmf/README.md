# ACPI auto 档（单引导 scan→classify→patch）OVMF 冒烟（v2.2.3-acpi.6，2026-12-15）

描述符-free 的 `auto` 档首次接线冒烟：`tx.ini acpi_patch = auto` 或
`\tx-acpi-patch.txt` 仅 `mode auto` 触发，loader 同引导完成
scan→classify→no-op patch。QEMU q35 + 钉版 OVMF（无 NVIDIA GPU）
只覆盖门控/解析/拒绝路径；正向写路径由宿主测试（`cargo test -p sim
--test acpi_scan` 的 TU106 全 9 表金标 `auto_plan_tu106_real_golden`
与合成表幂等回读用例）覆盖；真机单引导首测已一次成功（G614JV，
[ad107-28e0-auto-first-1215](../ad107-28e0-auto-first-1215/README.md)）。

二进制：`cargo efi-tx`，banner `v2.2.3-acpi.6`，`loader.efi` sha256
`55d2757d4c524018f6d57b92fc627a35df7f32063c98f0b81e1a25d53db69fee`
（813568 B）。

## 判据与结果

| # | 判据 | 日志 | 结果 |
|---|---|---|---|
| 1 | tx.ini `acpi_patch = auto`，无描述符文件（无 NVIDIA GPU） | `serial-auto-ini-refuse.log` | ✅ `ACPI-AUTO: tier armed ...` → `ACPI-AUTO: REFUSED: no NVIDIA GPU enumerated - no BDF anchor, zero table writes`，链正常回退 |
| 2 | 仅 marker 文件 `\tx-acpi-patch.txt` = `mode auto`（无 ini 键） | `serial-auto-file-mode.log` | ✅ 走 `ACPI-AUTO` 同拒（`mode auto` 文件解析路径） |
| 3 | ini `acpi_patch = patch` + 文件 `mode auto` | `serial-auto-conflict.log` | ✅ `INI-REFUSED: tx.ini acpi_patch tier Patch vs file mode line Auto disagree - arm skipped, no table touched` |
| 4 | ini `auto` + 文件 `mode auto` 且带 `table` 行 | `serial-auto-desc-refuse.log` | ✅ `descriptor REFUSED (Parse("mode auto takes no table descriptor lines")) - no table touched` |
| 5 | ini `auto` + 文件 `mode auto` agree 路径 | `serial-auto-agree.log` | ✅ `ACPI-AUTO: tier armed ...` → GPU 门拒绝（零写入） |

## 说明

- OVMF 无 NVIDIA 设备，auto 的 `no NVIDIA GPU enumerated` 门在扫表前就
  拒绝，故本组只证接线、解析与 fail-closed 语义；正向事务在 sim 金标
  覆盖（strong `_ADR` 锚 → PG00._OFF 体窗 0x5df..0x5f9 → 同长
  Return(0)+NoOp → 读回/校验和 → 重扫 SKIP neutralized）。
- auto 走日志即证据（`ACPI-AUTO: TABLE/CAND/NOTE/PASS/FINAL`），不写
  `\acpi-scan.txt` 文件，无需为 vvfat 预创建报告文件。
- 冒烟盘配方：`.qemu-acpi-patch/usbroot`，`run.py <tag> 40`；
  每次运行后重新写 `tx.ini`/`tx-acpi-patch.txt` 并清掉 `acpi-scan.txt`。
