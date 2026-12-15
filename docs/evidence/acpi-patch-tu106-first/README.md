# ACPI patch 首次真机轮：TU106 台式（C 阶段，2026-12-12 staged）

`\tx-acpi-patch.txt` 的第一次真机执行（用户已批：直接 `_OFF` no-op，跳过数据
字节轮）。本目录先落描述符与判据，跑完补日志与结论。

## 靶与描述符

- 靶表：`ssdt-02.aml`（OEM id `PegSsdt`，9534 B，sha256
  `0ee15c262788877bc77c41ffede48dc9dae4b72f5a5e9b640e5448d6bbf3633c`，
  2026-11 归档于 [tu106-1f07-acpi-dump](../tu106-1f07-acpi-dump/)）。
- 靶方法：`PG00._OFF`（PowerResource PG00，卡在 PEG0=01:00.0）。体
  0x5df..0x5f8 共 25 字节 = `If ((OSYS > 0x07D9) && PEGS()) { PGOF(0); _STA = 0 }`
  ——守卫 If + 断轨调用 + 状态清零，无嵌套定义、无外部对体内的引用。
- 改法：`A4 00`（Return(0)）+ `A3`×23（NoOp）同长填充；表头校验和（+9）
  由 loader 重算。生成：`tools/acpi_patch_gen.py --noop-method _OFF --parent
  PG00`（旧字节与 DSL 逐段核对 + iasl 往返绿）。
- 描述符：`tx-acpi-patch.txt`（本目录）——钉的是归档表 hash；loader 侧任何
  漂移（BIOS 升级）= REFUSED 零写入。

## 顺带的运行时佐证（2026-12-12，staging 时取得）

同机 Windows `tools/get-acpi-table.ps1 -Table DSDT`：len=173979，sha256
`c97ce46a…` 与 2026-11 归档 **逐位一致** —— ① GetSystemFirmwareTable 返回的
就是 OS 消费的运行时内存表（Windows 侧验证链成立）；② BIOS 自 11 月未变，
ssdt-02 的运行时钉命中概率高（最终仍以 loader 侧 REFUSED/PASS 为准）。

## 判据（跑完回填）

1. loader 日志（屏显 + `\loader.log`）：`ACPI-PATCH: PASS SSDT/PegSsdt …
   verified by read-back` + `FINAL 1/1`；TX 各阶段照常。
2. Windows：驱动/设备管理器正常；GPU 行为无差异（台式机本就无运行时
   D3cold，本轮验证的是机制不是行为）。
3. 易失性：拔盘/去描述符重启 → 下轮 `tx-acpi-dump` 的 ssdt-02 hash 回
   `0ee15c26…`。
4. 已知局限：多 SSDT 同签名时 GetSystemFirmwareTable 无法指名取 ssdt-02，
   in-OS 字节探针不可用——读回判据在 loader 侧完成（宪法 §1.1），in-OS 只做
   行为面。

## 结果（2026-12-13 patch 轮，实跑回填）

1. **loader 日志（`loader-patch-round.log`，全判据达成）**：
   - CONFIRM 前只读导出：`ACPI-DUMP: done, 218946 bytes of AML written to \acpi\`
     （本轮运行时 ssdt-02 sha256 = `0ee15c26…`，与钉死的归档一致——`ssdt-02-runtime-prepatch.aml`）；
   - 解锁事务照常：`TX: execution verified` → `POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 … CANARY intact` → `HANDOFF-OUT: tu10x:unlock=true … canary=intact`；
   - **patch**：`ACPI-PATCH: PASS SSDT/PegSsdt sha256 0ee15c262788..->56ae776da7e6.., 1 edit(s), verified by read-back` + `FINAL 1/1`（edit @0x5df 旧 25 字节 → `a4 00 a3…`）；
   - 交棒：`CHAIN-BOUNDARY: StartImage enter` → Windows 正常启动（业主确认）。
2. **行为面（系统内，管理员 ssdiag，`ssdiag-inos-patchround.txt`）**：
   `VERDICT [turing]: UNLOCKED (override values live)`、`CANARY_A/B intact`、
   `turing READOUT 0x409668 = 0x00000000 [full speed]`、卡与根口 `PMCSR = D0
   (rail intact)`——patch 轮同 boot：表补丁 + 解锁共存、交棒后无任何复位/重写。
   （提权方式：业主批准 UAC 的 runas，AGENTS.md §12。）
3. **易失性**：钉/描述符在盘上，每次经 loader 引导重放；拔盘或删 `\tx-acpi-patch.txt` 即回原样（未单独再验——机制上表每 boot 从 flash 重建，OVMF 轮已证跨 boot 回原值）。
4. **附带修正（同日）**：运行时表 OEM Table ID 为 `PegSsdt\0`（NUL 填充）而描述符 token 为空格填充，触发 wrapper 的 NOTE 交叉核对误报（hash 权威、不影响 PASS）。`acpi_patch_core::token_matches_field` 改为双边 trim `0x20/0x00` 后比较，sim 测试补两形态，全绿。
