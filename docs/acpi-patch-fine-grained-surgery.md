# ACPI 补丁从"整方法 no-op"到精细手术：可行路径与边界（2026-12-16）

> 问题（业主，#331 热切换分析后）：当前 `scan/patch/all/D3/GC6` 的写档都是把
> 断轨目标方法体整段等长 no-op（`Return(0)+NoOp` 填充）。这种"全 nop"最安全但
> 暴力——在 Y9000K 上 `_EJ0 → PXP._OFF → POFF` 与回锁路径共用方法体，结果混合
> 解锁保持与纯核显真断电二选一。有没有更普适的操作，更精细的手术能否统一解决
> 这类问题？
>
> 相关：[y9000k-331-hotswitch-d3-analysis.md](y9000k-331-hotswitch-d3-analysis.md)、
> [acpi-autoscan-study.md](acpi-autoscan-study.md)、
> [hybrid-d3cold-relock-research.md](hybrid-d3cold-relock-research.md)。

## 0. 结论先行

1. **有希望，但"普适"不会是另一个固定字节/固定常量的 magic patch，而是把手术
   层从"方法体"提升到"AML 调用边与策略门"**：区分 **ambient 断电**（Windows
   启动/ACPI D3/显示关闭/驱动 GC6 等无人主动要求纯核显时的断轨）与
   **explicit eject**（OEM WMI/热键经标准 `Notify(PEGP, 0x03)` → `_EJ0` 或
   厂商显式断电入口）。目标语义是：**拦 ambient，不拦 explicit**。
2. **短期最有性价比的通用增量是"调用边手术 + 调用图扫描"**：不改断轨原语方法，
   而是把确定是 ambient 的调用语句（`_OSC` 的 `PEGP._OFF()`、`VDOF` 的
   `PEG1.POFF()`、驱动 `_DSM` 的 GC6 触发等）在调用点等长换成 NoOp。这样保持
   `_EJ0` 路径原厂完整（ASUS 可继续热切换，Y9000K 的 `_EJ0 → PXP._OFF → POFF`
   也在），只需新增 AML 调用语句解析/边界判定与非目标调用点拒收。
3. **要真正统一覆盖"ACPI 核心直接调 PowerResource._OFF"、以及 Y9000K 这种
   explicit 路径依赖内部状态（`M239`/`HTPL` 门）的机器，需要条件/守卫手术**：
   给原方法加"仅在 explicit 上下文/用户模式已请求时放行"的守卫。在保持表长不变
   的纪律下，通用做法是 **注入一张小 SSDT + 同长跳板**：
   - 新 SSDT 在**同一个 ACPI scope** 里定义 helper（复制原方法体 + 前置守卫），
     相对名字解析保持一致；
   - 原方法体等长改写成 `Return(Helper(args...))`（不足处 NoOp 填充）；
   - helper 守卫可用标准事件驱动：如 `_EJ0` 置一次性许可旗标、断轨原语查旗标；
     或者按厂商模式位（Y9000K `IGPM`、ASUS 的 EC 模式状态等）放行。
   这等于给 AML 做通用 **function interposition**，机制上可跨 OEM；但工程面和
   风险显著高于纯字节 no-op。
4. **还有一类更轻的通用旋钮是标准 ACPI 电源契约**：`_PR3`/`_PS3`/`_S0W`/`_DSM`
   能力位。例如阻断 OS D3 对 `PXP._OFF` 的自动调用、让 GC6 `_DSM` 报告不支持，
   不碰厂商断轨方法本体。这类是"改策略广告"而非"删执行体"，但会改变 OS 电源
   管理契约，必须逐机消融；且单独用不能覆盖 `_OSC → PEGP._OFF` 这种绕开
   `_PR3` 的直呼路径（v2.2.3-acpi.7 的 `_PR3`/`_S0W` 门控已因误判回退，不能
   当作已验证方案）。
5. **无法承诺 100% 统一**：有些机器热切换不经 `_EJ0`（WMI 直接写 EC/SMI 断电、
   或 BIOS 模式切换必须重启）、有些 EC 有自己的断轨逻辑、有些方法体短到容不下
   跳板、有些模式门变量语义无法自动推断。可统一的是**框架和原则**（锚定+调用
   图+策略选边+同长读回回滚+fail-closed），不是单一补丁模板。当前整方法 no-op
   仍是默认安全基线和所有精细档的回退面。
6. **下一步建议**：先做零写入的 **调用图 scan 扩展**（把每个断轨靶的 caller
   按 ambient/explicit 分类打印，并标注 explicit 路径是否穿过靶）；再在
   descriptor/实验档加 **调用边 no-op** 原语，验证 Y9000K/ASUS/OVMF；最后才评估
   注入 SSDT 跳板（新写面/新风险面，需单独立项与仿真门）。

## 1. 为什么"全 nop"在 Y9000K 上退化成二选一

当前自动档选中的是**硬件断轨原语**（rule-a `PXP._OFF`、rule-b `PEG1.POFF`、
rule-c `GC6I`），并把整个方法体变成 `Return(0)`：

| 机器 | 显式热切换链 | 打掉原语后的结果 |
|---|---|---|
| ASUS G614JV | `_EJ0` → **直接** `PEG1.POFF()` | `all/D3` 打掉 `PXP_._OFF`/`GC6I`，不碰 `PEG1.POFF`，热切换存活 |
| Lenovo Y9000K | `_EJ0` → `PXP._OFF()` → `PEG1.POFF()` | `PXP._OFF` 与 `PEG1.POFF` 都被 no-op，热切换失效；且 `PXP._OFF` 不再清 `M239`，`HTPL` 门控返回 0 |

根因不是"必须删掉断电能力"，而是**断轨原语是共享实现**：回锁路径和用户热切换
路径最终都调用同一段 GPIO/EC 序列。整方法 no-op 无法表达"只拦前者、保留后者"。

## 2. 精细手术的三个层级

### 2.1 L1：调用边手术（call-site no-op / selective call suppression）

**做法**：断轨原语保持原厂；扫描/解析所有对原语的 AML 调用语句，只把属于
ambient 上下文的独立调用语句等长替换为 NoOp（`0xA3` 填充），例如：

- `_SB._OSC` 内的 `PEGP._OFF()` 调用语句；
- DSDT `VDOF` 分支内的 `PEG1.POFF()` 调用语句；
- 驱动 `_DSM` 里的 GC6 触发/`GC6I` 调用语句（或把 `_DSM` 能力位改成不支持）。

**优点**：
- 完全复用现有同长字节 edit、整表 hash、先验后写、读回、回滚框架；
- 不改变方法签名/返回、不注入新表，风险远低于表注入；
- 精确匹配"ambient vs explicit"语义，Y9000K 可保留 `_EJ0 → PXP._OFF → POFF`。

**难点/边界**：
- 需要真正的 AML TermList 解析：识别调用表达式、参数个数（从目标 MethodFlags/
  命名空间取得）、语句边界、是否独立语句（若是 `Return(Call())`/赋值右值则不能
  简单填 NoOp）、条件/循环容器嵌套；未知形态 fail-closed 拒收。
- 对 **ACPI 核心直接调用 PowerResource._OFF** 没有调用语句可删——需要 L1.5
  电源策略门（改 `_PR3`/`_PS3`/`_S0W`），或 L2 守卫。
- Y9000K 的 `HTPL` 模式门依赖 `PXP._OFF` 的副作用 `M239=0`；即使保住
  `_EJ0`，若 ambient `PXP._OFF` 被拦后 `M239` 不再变 0，`SetIGPUModeStatus(1)`
  仍可能在 HTPL 第一阶段返回 0。需要在策略层识别这类"状态副作用"（或 L2 守卫
  一并处理）。

### 2.2 L1.5：标准电源契约门（`_PR3` / `_PS3` / `_S0W` / `_DSM` 能力位）

**做法**：不动厂商断轨方法体，改 ACPI 设备电源协商面：

- 让 GPU 设备的 `_PR3` 不再把 `PXP` 暴露为 D3 断电资源（或返回空包），使 OS
  运行时 D3 不会触发 `PowerResource.PXP._OFF`；
- 让 `_DSM`（如 NVIDIA `NVJT`）的 GC6 能力位/CAPS 报告不支持，使驱动不调用
  `GC6I`；
- 保留 `_EJ0`/OEM WMI 热切换所需的真实断电方法。

**优点**：目标是跨厂商标准方法名，语义清晰；无需注入表。
**风险/边界**：
- 会改变 OS 对 GPU 的电源状态管理（D3hot/cold 行为、驱动运行时电源管理、
  `_S0W` 唤醒能力），可能影响待机/唤醒/驱动加载；必须逐机消融；
- 不能覆盖所有路径（如 Y9000K `_OSC → PEGP._OFF` 不经 `_PR3`）；
- v2.2.3-acpi.7 曾把 `_PR3`→`XPR3` + `_S0W`→`Return(0)` 当通用能力门，后因
  TDR 误判与业主指令整体回退——它**未被证明**是安全通用方案，只能作为候选
  消融项，不能默认开启。

### 2.3 L2：守卫/条件手术（guarded interposition）

**语义**：保留原方法体，只在满足条件时执行（否则立即 `Return(0)`）。这一层
能表达"只允许 explicit 用户请求触发断轨"：

- **发票据（allow-token）模式**：
  - 找到标准显式入口（首选 `_EJ0`，因为 WMI/Eject Request 最终落到它）；
  - 入口执行期间置一个全局/设备级许可标志（或调用守卫 helper）；
  - 断轨原语（`PXP._OFF`/`POFF`/`GC6I`）入口检查许可，未许可直接返回；
  - 这样 ambient（`_OSC`/`_PR3`/`VDOF`/驱动 DSM）无许可被拦；`_EJ0` 路径
    在许可窗口内完整执行（Y9000K 的 `PXP._OFF → POFF` 链、ASUS 的
    `_EJ0 → PEG1.POFF` 都保留）。
- **模式状态门**：不依赖 `_EJ0`，而用厂商的"用户已请求纯核显"状态位
  （Y9000K `IGPM=1`、ASUS 的 EC 模式位等）作为守卫条件；`_EJ0` 置位前的
  ambient 断电一律拒绝。更贴近硬件事务，但每厂商变量不同。

**实现难点（也是需要单独立项的原因）**：
- **同长约束下无法在方法体里直接加前缀**；通用做法是注入 helper SSDT +
  原地跳板：原方法体改成 `Return(HELPER(Args...))`，helper 放在**原方法同一
  scope**并内嵌原方法体字节，前置守卫；helper 内部相对名字解析与原方法一致。
- 需要在 UEFI 下：分配 ACPI 可回收内存、生成合法 SSDT、插入 XSDT（必要时复制
  XSDT 并更新 RSDP 校验）、处理表签名/校验和/表长不变性；Windows ACPI 解析器
  与固件/驱动兼容性都要验证，surface 远大于原位字节 edit。
- AML 没有 try/finally：许可标志在提前 `Return`/异常路径上如何清理要设计
  （简单入口无提前 Return 可直接包；复杂入口需改写所有 Return 或拒绝）。
- helper 名称/scope 冲突、MethodFlags/参数个数、Serialized 语义、递归重入都要
  fail-closed；需要完整 AML parser + 合成器（host 端先生成再通过 descriptor
  投递，或 boot 期合成但必须先在 sim/OVMF 全绿）。

## 3. 这些层级能"统一"到什么程度

### 3.1 可跨 OEM 的结构性事实

- AML opcode ISA 是封闭集（现有 scanner 已验证 4 套语料、0 误报）；
- GPU 设备/根口锚定、断轨原语（`_OFF`+`PWRG`/`GPIO`/`GC6I`）结构收敛；
- ACPI 标准显式/隐式方法名跨厂商：`_EJ0`（Eject）、`_OSC`（OS 能力协商）、
  `_PR3`/`_PS3`/`_S0W`（D3 电源）、`_DSM`（厂商能力）、`_PTS`/`_WAK`（S3/S4）；
- 显式 "Notify(GPU, 0x03) → OS 调 `_EJ0`" 是多数 Windows 混合本纯核显切换
  的共同 ABI（ASUS、Lenovo 实证）。

因此**"识别调用边 + 按标准方法角色分类 + 允许 explicit/拦 ambient"有跨厂商
统一的骨架**。

### 3.2 不能统一的部分（必须逐机或拒绝）

- 纯核显热切换根本不走 `_EJ0` 的机型（WMI/SMI 直接切 EC 电源、BIOS 模式需
  重启、或 hot-switch 本身由 EC 自主完成）：allow-token 守不到它；要么按
  OEM 入口适配，要么明确报告"热切换与保解锁冲突"。
- 模式门/状态机变量（`M239`、`IGPM`、`CUMA`、`WOSR`、EC RAM 字节……）是厂商
  语义，不能仅靠名字猜测；L2 需要 descriptor/审计算出的谓词，或先只做"拦
  ambient 调用边"并保留可能不完美的状态副作用，现场消融验证。
- EC 自主断轨（不经 AML）无法用 ACPI 手术解决；此前 Y9000K 睡眠/唤醒结果
  是否证 EC 自主断轨，但不排除其他机型存在。
- 只要成功切到纯核显并真断电，AON 解锁态就必然丢失（与 ASUS 切回读回
  `not_unlocked` 一致）。精细手术的目标是**让热切换动作本身能执行**，不是
  让断电后仍保留解锁；切换回来仍需下次 loader 重放解锁。

## 4. Y9000K 上"精细版"的示意方案（尚未实现/未验证）

若要同时保混合解锁 + 纯核显热切换，相对当前 all/D3 的改动大致是：

1. **不再 no-op `PXP._OFF` 与 `PEG1.POFF`**（保留 `M239` 清理、`POFF` GPIO 序列）；
2. L1 调用边：
   - 去掉 DSDT `_SB._OSC` 对 305B `PEGP._OFF` 的调用（或 no-op 305B 包装方法，
     若确认该包装只被 `_OSC` 调用）；
   - 去掉 DSDT `VDOF` 的 PEG1.POFF 调用边；
   - 继续封/绕过 `GC6I`（或关 `NVJT` `_DSM` GC6 能力）;
3. 阻断**无调用边的 ACPI 核心 D3 断电**（`PEG1._PR3` → `PXP._OFF` 的自动
   PowerResource `_OFF`）：候选是 `_PR3`/`_PS3` 策略门，或 L2 守卫（`_EJ0`
   许可窗口/模式位）；
4. 处理 Y9000K `HTPL` 的 `M239 == 0` 前置门（守卫/状态位调整），否则
   `SetIGPUModeStatus(1)` 在第一阶段不会发 Eject Request。

注意第 3/4 步不是纯字节 no-op 能表达的；第 1 步把 `PXP._OFF` 恢复原厂后，
原始 ambient 路径也会恢复，所以必须由 L1/L1.5/L2 覆盖住——这正是"精细手术"
的复杂度所在，也说明为什么先做 **scan-only 调用图报告** 是低风险起点。

## 5. 建议的演进路线（按风险递增）

| 阶段 | 内容 | 写表? | 价值/验收 |
|---|---|---|---|
| S0（已落地，2026-12-16） | 扩展 scan：解析方法体内 TermList 调用点、构建 call graph，把每个靶的 caller 分类为 ambient（`_OSC`/`_PR3`/`_PS3`/`VDOF`/`_DSM`/`_PTS`/`_WAK`）或 explicit（`_EJ0`/WMI/eject 链），报告"explicit 路径是否穿过靶" | 否（只读报告） | Y9000K 应报 explicit 穿过 `PXP._OFF`/`POFF`；ASUS 报 `_EJ0` 直呼 `PEG1.POFF` 绕过 `PXP_._OFF`；可作为新机型自动预判"可能冲突"（见 §8） |
| S1 | 加 `edit call ... noop` 原语：仅对“独立调用语句”做等长 NoOp 填充（需 TermList parser、参数个数/边界/嵌套验证，歧义拒收）；配 `mode split` 实验档或 v2 描述符扩展 | 是（实验） | 先在 OVMF 冒烟 + 宿主 sim 金标；Y9000K/G614JV 做只读或消融验证；保留原方法体给 explicit 路径 |
| S2 | 标准电源契约门（`_PR3`/`_PS3`/`_DSM` 能力位）作为可选操作，与 S1 组合消融 | 是（实验） | 验证能否拦 ACPI 核心 D3 触发、是否影响驱动/待机/热切换；默认关闭，fail-closed |
| S3（单独立项） | 注入 helper SSDT + 同长跳板（AML function interposition），支持 guarded 方法（allow-token/模式位） | 是（大表面） | 需新 UEFI 内存/表注入/RSDP-XSDT 处理、AML assembler、sim/OVMF 全覆盖；只有在前两层无法统一解决 Y9000K 类时才投入 |

**原则不变**：任何新原语都保持"整表 hash 或强锚 + 全部先验后写 + 逐表读回 +
失败全 boot 回滚 + 默认 off + 每引导重放"，精细档只是在策略层减少误伤，不放松
安全宪法。当前整方法 no-op 仍是退路（尤其当调用图/守卫无法可靠生成时，
fail-closed 地禁止热切换/提示冲突，胜过生成未知语义的补丁）。

## 6. L1 调用边原语落地（2026-12-16，实验档）

本轮先落地 **S1 的写原语与宿主生成器**（后续 2026-12-16 补齐自动选臂：
`acpi_patch_method = arm_seg` 在描述符-free `all`/`d3`/`gc6` 档自动构建
call graph——强 `_ADR` 锚下的 `_EJ0`..`_EJ9` 及其调用闭包视为 explicit 并保留，
其余 ambient 调用边由 loader 自动生成 `edit call`；裸 `arm_seg` 走自动选臂，
`arm_seg:<list>` / `arm_seg = <list>` 走开发者指定调用者 NameSeg 列表；
任一靶无调用边/解析歧义 = 全拒零写。原 `tx-acpi-dump` 控制臂已移除，原始表
转储并入 `scan` 档的 CONFIRM 后阶段）：

```text
edit call CALLEE in CALLER [via SEG] [caller-parent SEG] [caller-pick N] [pick N]
```

- **写什么**：loader 在匹配表（整表 SHA-256 pin 不变）中解析 `CALLER` 方法体的完整
  AML TermList，证明目标调用是**独立语句位置、零参数、可解析到明确方法定义/External
  声明**的 `CALLEE()` 调用，然后只把该调用的 NameString 字节（含 `\`/`^`/Dual/Multi
  前缀）等长替换为 `0xA3` NoOp。方法体其余字节、其他调用点、断轨原语方法本身都
  不动，因此 `_EJ0 → PXP._OFF → POFF` 等显式路径保留原厂语义。
- **拒绝面（fail-closed）**：表达式中的调用（如 `Return(FOO())`）、带参数的调用、
  未解析的独立 NameString、未知 opcode/截断包、未闭合方法体、调用/调用者歧义、
  `via`/`caller-parent`/`caller-pick`/`pick` 过滤后不唯一，均拒绝整条描述符，且
  仍遵守先验旧字节、写后读回、失败回滚、校验和重算的既有事务纪律。
- **定位语义**：
  - `in CALLER`：方法名（4 字符 NameSeg）；`caller-parent` 过滤调用者直接容器名
    （如 `_SB_`/`PC00`），`caller-pick` 是按文件序的 1-based 候选选择；
  - `via SEG`：要求被调 NamePath 中、`CALLEE` 之前的某段等于 `SEG`（如
    `^PC00.PEG1.PEGP._OFF` 的 `via PEGP`、`^^PEG1.POFF` 的 `via PEG1`）；
  - `pick N`：匹配调用点多于一个时的 1-based 选择；默认要求唯一。
- **代码位置**：
  - 解析/定位：`loader/src/acpi_call_core.rs`（由 `acpi_scan_core.rs` 引入）+
    `acpi_scan_core.rs` 的 `TableScan::calls_in_named_method` / `locate_call`；
  - 描述符语法/合成：`loader/src/acpi_patch_core.rs`
    （`EditSpec::Call`、`synth_call_noop_edit`）与 `acpi_patch.rs::resolve_edits`；
  - 宿主生成器：`tools/acpi_patch_gen.py --noop-call CALLEE --caller CALLER
    [--via SEG] [--caller-parent SEG] [--caller-pick N] [--pick N]`，默认输出上述
    `edit call ...` 定位行；可选 `--iasl` 做补丁后反汇编往返校验（当前环境无
    iasl 时用 `--no-iasl`，真机前仍建议在装有 iasl 的机器上复验）；
  - 回归：`sim/tests/acpi_scan.rs`（合成表 + Y9000K 真实 DSDT 的
    `_SB._OSC → ^PC00.PEG1.PEGP._OFF` 与 `VDOF → ^^PEG1.POFF`）、
    `sim/tests/acpi_patch.rs`（描述符/合成器）、
    `tools/tests/test_acpi_patch_gen_call.py`（Python twin 与 `python -I` CLI）。
- **Y9000K 验证样例**（混合态 DSDT `44504faa…`）：

  ```text
  edit call _OFF in _OSC via PEGP caller-parent _SB_
  edit call POFF in VDOF via PEG1
  ```

  分别解析到 DSDT `@0x21f28..0x21f3b`（19B）与 `@0x67391..0x6739c`（11B），
  只删 `_OSC` 的 `PEGP._OFF()` 与 `VDOF` 的 `PEG1.POFF()` 调用边；是否真正
  解决 Y9000K 混合保解锁仍取决于 S2 的 ACPI 核心 D3 触发（`PXP._OFF` 的
  `_PR3` 自动 `_OFF`）与 `HTPL` 的 `M239` 状态门，需另行消融与现场验证。
  另注意 `_OSC` 自身若由 ACPI 核心触发仍会走 `PXP._OFF` 之外路径，完整组合
  需连同 `_PR3`/D3 与 `M239` 一起验证，不能把本原语当成已完成的自动档。

## 7. `acpi_patch_method = arm_seg` 自动选臂落地（2026-12-16）

- `all` / `D3` / `GC6` 默认仍为 `full_nop`（整方法 `Return(0)+NoOp`，与
  v2.2.3-acpi.6 基线一致），不受 `arm_seg` 存在以外的路径改变。
- `acpi_patch_method = arm_seg`（裸值）：loader 自动从强 `_ADR` 锚下的
  `_EJ0`..`_EJ9` 显式 eject 方法做 call-graph BFS，闭包内方法（含
  `_EJ0 → PXP._OFF → POFF/GC6I`）的调用边全部保留；其余对分类靶的独立零参
  调用语句（`_OSC`/`VDOF`/`_PS3`/`NVJT` 等）生成同长 NoOp `edit call`。
- 开发者可用 `acpi_patch_method = arm_seg:_PS3,VDOF,NVJT` 或独立
  `arm_seg = _PS3,VDOF,NVJT`（4 字符调用者 NameSeg）钉死选臂；与显式
  `full_nop` 冲突、列表非法/重复、inline 与独立键同时给出均为 INI 拒绝。
- 解析/规划纪律：调用图只沿解析成功的 AML TermList 边界推进；与
  `External(..., 非 MethodObj)` 同名冲突的伪 MethodOp（Y9000K `RD3C`）
  被剔除；`Scope(\)` 容器的根重置语义修正保证 root-scope 方法路径正确。
  任一靶过滤后无可裁调用边、方法路径歧义/解析失败、超 cap、或总 edit 超
  `MAX_EDITS` 都 fail-closed 拒绝整个 plan（零表写）；仍走强锚、全表先验后写、
  逐表读回、失败全 boot 回滚。
- Y9000K 混合态真实 19 表宿主机测试（`sim/tests/acpi_scan.rs`）：
  `_PS3 → PXP._OFF`、`VDOF → POFF`、`PEGP._OFF → POFF`、`NVJT → GC6I` 与
  其它非显式端口 `PXP_._OFF → GC6I` 共 13 个调用边被裁；`_EJ0 → PXP._OFF`、
  `PXP._OFF → POFF`、`PXP._OFF → GC6I` 等显式闭包边保留。隐式 `_PR3`、
  `M239`/`HTPL` 状态副作用仍不在 L1 能力内（见 §2/§4）。


## 8. S0 只读预警臂落地（2026-12-16）

- **scan 档新增调用图报告**：在 classify 之后（仍在 CONFIRM 通过后、只读、零表写）
  以强 `_ADR` 锚下的 `_EJ0`..`_EJ9` 为根做 AML call-graph BFS，生成 explicit
  闭包与调用边；报告/日志新增：
  - `CALLER target \path caller \path class=explicit|ambient`：每个断轨靶的
    caller 分类（`_EJ*` 闭包内为 explicit，其余 ambient；无调用语句的隐式
    `PowerResource._OFF` 触发不在此列，仍由 §2.1 记录）；
  - `EXPLICIT EDGE \caller -> \callee target=BOOL`：显式闭包根边及触及靶的边；
  - `EXPLICIT CHECK target \path crossed=BOOL`：逐靶 explicit 路径是否穿过；
  - `EXPLICIT RESULT: conflict ...` / `EXPLICIT RESULT: no conflict - ... bypasses ...`；
  - 冲突时输出 `WARN HOTSWITCH: ... hot-switch to iGPU may FAIL under full_nop
    baseline ...`（同时以 `ACPI-SCAN: WARNING:` 写 loader.log）。
- **写档同步预警**：描述符-free `all`/`D3`/`GC6` 仍默认 `full_nop`；命中 explicit
  闭包靶时在 `ACPI-AUTO: WARNING:` 输出同一 HOTSWITCH 提示（不阻止写入；`D3`/
  `GC6` 只按本档选中的靶子集判定）。`arm_seg` 自动模式保留 explicit 调用边，不
  发冲突预警；开发者钉的 `arm_seg:<list>` 若包含 explicit caller 也会预警。
- **真实语料验证**（`sim/tests/acpi_scan.rs`）：
  - Y9000K 混合 19 表：`EXPLICIT EDGE _EJ0 -> PXP._OFF`、`PXP._OFF -> POFF`
    （及条件分支 `PXP._OFF -> GC6I`）`target=true`；`EXPLICIT CHECK` 三靶
    `crossed=true`；`WARN HOTSWITCH` 命中；caller 分类 `_EJ0=explicit`、
    `_PS3=ambient`；`arm_seg` 自动/仅 ambient 列表均无 HOTSWITCH 预警。
  - G614JV 追踪的 19 表快照：`EXPLICIT EDGE _EJ0 -> PEG1.POFF target=false`；
    `EXPLICIT CHECK target PXP_._OFF crossed=false`、`GC6I crossed=false`；
    `EXPLICIT RESULT: no conflict ... bypasses ...`；**不输出 `WARN`**（`_EJ0`
    直呼 `PEG1.POFF` 绕过 `PXP_._OFF`）。
