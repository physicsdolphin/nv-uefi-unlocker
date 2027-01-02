# ACPI S3 唤醒恢复表（实验性，`acpi_wake = auto`）

> **状态（2027-01-02）**：代码已实现并完成宿主测试与 ACPICA `iasl` 反汇编验证；
> **尚未实机验证**。默认 `off`，仅在 tx 构建中显式设置 `acpi_wake = auto` 才启用。
> 本表只恢复易失的 Turing ReBAR 配置对（`0x610`/`0xbc0`），**不能**恢复 V67/PLM/
> TPC/GPC/SS 解锁状态——S4/冷启动仍走加载器重放路径。

## 1. 背景：S3 与 #624

部分 Turing 桌面主板在 Windows ACPI S3（睡眠）恢复后，GPU 的 ReBAR 配置状态
（advertisement override `0x610` 与 BAR1 size select `0xbc0`）没有恢复；Windows
恢复路径按睡眠前的 BAR1 大小（如 8 GiB）使用窗口，但硬件已退回默认小窗，结果
内屏/独显无信号，只能强制断电重启。S4（休眠）与冷启动会重新经过本加载器，
所以一直可靠；问题集中在 S3 恢复。

issue #624（ASUS PRIME B550M-K + RTX 2070 SUPER TU104 `10de:1e84`，8 GiB，
VBIOS `90.04.76.00.d7`，Win11 25H2，驱动 621.47/GSP 620.85.01）报告了此现象；
#359 则显示单独 `tpc_unlock`（即使 `rebar = 0/0`）也可能在 S3 以 `0x133
DPC_WATCHDOG_VIOLATION` 失败。本表针对的是 **ReBAR 恢复**这一层，不承诺解决
解锁状态在 S3 的全部问题（见 §4）。

第三方参考：Scorpion 的 `wake.rs`（RTX 20/GTX 16 桌面卡，内存内 SSDT + `_PS0`
经 ECAM `SystemMemory` OperationRegion 重放配置对）。本实现是按 ACPI 6.x 规范
独立编写的 Rust 版本，未复制其代码；GPL-2.0-only 声明不变。

## 2. 开关与运行位置

`\tx.ini`（或 `tx.ini`）ini-only 键：

```ini
acpi_wake = auto     # 显式实验性 opt-in；默认 off（不建表、不安装）
```

- 仅 tx 构建生效；位于 CONFIRM=Proceed 之后，在 TX 相位与 ACPI-PATCH 相位之后、
  chain-load 之前运行。
- 默认 `off`：完全惰性；缺省不改变任何已有行为。
- 与 dry-run/agitate/identity refusal 共用写阻断：被阻断时零表写入并明确记录。
- 只对 **本 boot 实际写入并读回验证过 ReBAR pair 的目标** 建表：
  `main.rs` 在 rebar-only pair `Ok` 或 combined `rebar_then_tx` 事务最终
  `Ok` 后调用 `acpi_wake::record_verified`。ReBAR 被拒绝/回滚/事务失败不记录。
- 安装前还会读回当前 ECAM 状态：`0xbc0` 的 select 必须仍等于记录的 select，
  记录过 `advertise != 0` 时 `0x610` 字段也必须仍是记录值；不一致则跳过（零表）。

## 3. Fail-closed 校验与生成表

`loader/src/acpi_wake_core.rs`（纯逻辑，宿主可测）与 `loader/src/acpi_wake.rs`
（UEFI 收集/安装/读回/回滚包装）执行以下校验；任一失败都不建表或跳过该目标：

1. **目标范围**：仅 Turing 家族（`tu10x`/`tu11x`）；FACP preferred PM profile
   为 mobile（2/8）直接拒绝（笔记本未验证）；非 `config`/`xve_pair`/`ecam`
   路线跳过（`cya_cfg` 改的是 XVE `0x88dcc` CFG 状态，本表不恢复；`sec2_cfg`
   同理由）；`select` 必须在 1..=19，`advertise` 在 0..=15 且若非 0 须满足
   `select <= advertise + 6`；`select + 4 < 32`。
2. **ECAM**：先经 `config_access::ecam_probe` 严格校验 RSDP/XSDT/MCFG、ECAM
   页 identity 可写、与 PciIo 公共 dword 一致、`0x100` 扩展配置存在；ECAM
   函数基址必须 4 KiB 对齐且整个 `0x000..0xbc3` 块在 4 GiB 以下（生成的 AML
   OperationRegion 用 32 位 SystemMemory 地址）。
3. **PCI 拓扑**：用 `platform::scan` 找 GPU 上游桥链，必须恰好一个 root port
   且链拓扑/根可达校验通过；GPU 上有交换芯片/自身桥链则拒绝。
4. **ACPI 路径**（`plan_wake`）：
   - 用 DSDT/SSDT `TableScan` 找 `_ADR == (slot_dev<<16 | slot_fun)` 的唯一
     slot scope，要求路径是 `\_SB` 后代、段数 ≤ 8、NameSeg 合法且为 Device；
   - 在该 slot 下找直接子 Device，若其 `_ADR == (gpu_dev<<16 | gpu_fun)`
     则扩展现有 device node（Intel 常见 `PEG0.PEGP`）；否则在该 slot 下新增
     `Device (SRBR) { Name (_ADR, gpu_adr) }`（AMD 常见 root port 下无 GPU
     节点）；
   - 扩展现有节点前：该节点子树不得已有任何电源方法/名字（`_PS0.._PS3/_PSC/
     _PR0/_PR2/_PR3/_ON_/_OFF`，方法扫描 + 节点体原始字节双重检查），也不得
     出现本表私有名；
   - 全表不得已有私有名 `RCRD/RIDS/RCMD/RCOM/RSTR/ROVR/RBAR/RSIZ/RCTL`；
     需要新建设备时 `SRBR` 也不得已存在于任何表；
   - 所有表头长度/校验和通过，且扫描器 truncation 标志（methods/opaque/path/
     `_ADR`）必须全为假。
5. **SSDT 生成**（`loader/src/acpi_wake_core.rs`）：
   - `Scope (\_SB...目标路径)`；
   - `OperationRegion (RCRD, SystemMemory, ecam+0x000, 4)` + Field `RIDS,32`
     （读 VID:DID 确认设备应答）；
   - `OperationRegion (RCMD, SystemMemory, ecam+0x004, 2)` + Field `RCOM,16`
     （清 command bit1 memory decode）；
   - 仅在 `advertise != 0` 时生成 `RSTR` @ `ecam+0x610` 4B + Field `ROVR,32`；
   - `RBAR` @ `ecam+0xbbc` 8B + Field `RSIZ,32, RCTL,32`；
   - `_PS0`（Serialized）：先最多 100×Sleep(10ms) 等 `RIDS == id`；再最多 10 次
     循环（`RIDS == id` 且 `(RCTL & 0x1F00) != select<<8`）：Sleep(50ms) →
     `RCOM &= 0xFFFD` 暂时关 memory decode → 若记录过 advertisement 则
     `ROVR = (ROVR & !0xF80) | (0x800 | advertise<<7)` → 仅当
     `RSIZ & (1 << (select+4))` 时将 `RCTL = (RCTL & !0x1F00) | select<<8` →
     Sleep(50ms)；
   - `_PS3` 空方法（Serialized）配对；
   - 36 字节 ACPI SSDT 头（OEM `NVUEFI` / table `NVUFWAKE`）与校验和。
6. **安装纪律**：SSDT 暂存 ACPI_RECLAIM 页并读回逐字节/校验和；经
   `EFI_ACPI_TABLE_PROTOCOL.InstallAcpiTable` 安装；随后重走 RSDP/XSDT/RSDT
   确认该字节表恰好出现一次；失败时卸载并确认从表树消失；卸载/读回验证失败则
   `halt_unrecoverable` 不 chain-load（避免未经验证的唤醒表进入 Windows）。

## 4. 能力边界

- **只恢复 ReBAR 配置对**：`0x610` advertisement override 与 `0xbc0` select。
  它不写 PLM/FEAT/SS/TPC/GPC，也不恢复 SEC2/V67 解锁状态；S3 会丢失全部
  易失解锁状态，因此 `tpc_unlock`/`gpc_unlock` 在 S3 后的效果不在本表范围内。
  #359 的 `tpc_unlock`-only S3 失败仍需单独研究；测试本表时建议先关闭
  `tpc_unlock` 做单变量验证。
- **S3 专用**：表在内存中易失，重启即消失；S4/冷启动继续由加载器每次重放
  ReBAR 与解锁事务。若 S3 恢复需要保留更多状态，需要另立机制。
- **不改 Stage B 布局**：不移动 BAR、不扩桥窗、不恢复父桥/sibling 放置；
  Windows 自己在恢复后恢复 BAR 地址/command。
- **平台限制**：桌面 Turing；需要可用 ECAM（MCFG，且 `<4 GiB`）、精确 ACPI
  slot `_ADR`、单级 root port、无冲突电源节点；笔记本被 FACP mobile profile
  拒绝；多 GPU 逐个目标处理，但每个目标需独立通过校验。
- **风险提示**：第三方 README 明确提示错误的睡眠表可能导致 ACPI 蓝屏；本实现
  以路径/名字/ECAM/表树读回 fail-closed 降低风险，但**尚未实机验证**，默认
  关闭，只在明确接受实验风险时开启。

## 5. 日志与验证

运行时日志前缀 `ACPI-WAKE:`：

- `BEGIN` / `noted verified ReBAR pair ...` / `plan OK ...` /
  `InstallAcpiTable status SUCCESS` / `PASS wake SSDT installed and read-back
  verified ...` / `FINAL ...`；
- 跳过/拒绝原因：`SKIPPED - ...`、`REFUSED - ...`（例如 ECAM 校验失败、mobile
  profile、无 protocol、live pair 不一致、路径/电源方法冲突、rollback 失败）。

已完成的宿主验证（2027-01-02）：

- `sim/tests/acpi_wake.rs` 8 项：AMD 风格合成 DSDT 建 `SRBR` + AML 精确编码断言、
  Intel 风格现有 `PEGP` 扩展、已有电源方法/私有名冲突、缺失/歧义/非 `_SB` slot、
  子节点歧义、请求/表校验（ECAM 对齐/4G、select/advertise、checksum/长度、
  DSDT 数量）、`advertise=0` 省略 `RSTR`、自定义 override、以及真实
  Z170-A `dsdt.aml` 解析到 `\_SB.PCI0.PEG0.PEGP` 的金标测试。
- 用 ACPICA `iasl` 20251212 对生成 SSDT 反汇编，确认 `DefinitionBlock` /
  `Scope` / `Device(SRBR)` / `OperationRegion` / `Field` / `_PS0` / `_PS3`
  全部可解析。
- 实机验证：**待做**。建议单变量顺序：`acpi_wake = auto` + `rebar = auto`
  （先关闭 `tpc_unlock`/`gpc_unlock`），确认 `ACPI-WAKE: PASS` 后做一次 S3 恢复
  并保存 `loader.log`、屏显/信号状态与 Windows 事件；失败则强制断电重启并归档
  证据（不重试同会话）。
