# ACPI patch 臂：OVMF/QEMU 冒烟（B 阶段，2026-12-12）

`\tx-acpi-patch.txt` 引擎（`loader/src/acpi_patch*.rs`，#331 混合回锁研究
[研究记录](../../hybrid-d3cold-relock-research.md)）上真机前的第一级验证。
台架 = `.qemu-acpi-patch/run.py`（复刻 `.qemu-neg/run_neg.py`：q35 + 512 MB +
钉版 `sim/qemu/edk2-x86_64-code.fd` + FAT U 盘镜像 + 串口日志）。

## 轮次与判读

| 轮 | 盘上内容 | 结果（serial 断言） |
|---|---|---|
| disc1/disc2 | BOOTX64.EFI + `i_know_what_i_am_doing.txt` + `tx-acpi-dump.txt` | `\acpi\dsdt.aml`（8445 B）落盘；**双跑 SHA-256 一致** `5830e585f9c2…`（OVMF 表确定性成立，跨 boot 可钉） |
| patch1 | + `tx-acpi-patch.txt`（DBUG no-op 描述符） | `ACPI-PATCH: PASS DSDT/BXPC sha256 5830e585f9c2..->8c5b93fd4388.., 1 edit(s), verified by read-back` + `FINAL 1/1`；后续 CHAIN-BOOT 正常枚举/解析，OVMF UiApp 正常启动（`BdsDxe: starting Boot0000` 在案）——patch 后固件与表结构无恙 |
| neg1 | 同 patch1 但 sha256 首位 5→6 | `ACPI-PATCH: FAIL DSDT/BXPC: TableNotFound - this descriptor did NOT apply` + `FINAL 0/1 … NOT the fully patched state`；boot 照常进 UiApp——错误钉死 = 零写入 + 不挡路 |

## 冒烟靶选择

OVMF DSDT 的 `DBUG`（op@0x0041，体 0x0048..0x006d 共 37 字节，OVMF 的 ASL
调试打印助手）——运行时惰性，no-op 无功能影响。生成器保守嵌套闸拦截了体内
`0x10` 字节（经 iasl -d 核对为 `A2 10` While 循环的 PkgLength 字节，非
ScopeOp），按文档以 `--force` 越过；**iasl 往返（patched 表反编译成功）作为
结构最终裁决，绿**。

## 产物

- `serial-patch1.log` / `serial-neg1.log`：两轮完整串口（含 ACPI-PATCH 全部阶段行）
- `ovmf-dsdt.aml`：钉住的 OVMF DSDT（pin 目标，sha256 `5830e585…`）
- `tx-acpi-patch-DBUG.txt`：本轮描述符（`acpi_patch_gen.py --noop-method DBUG --force` 产出）

## 结论

引擎在 OVMF 上四项全过：确定性钉死、PASS 读回、错误钉拒绝、启动链无恙。
下一级 = TU106 台式首测（`docs/evidence/acpi-patch-tu106-first/`，PG00._OFF
no-op，用户已批直接上）。
