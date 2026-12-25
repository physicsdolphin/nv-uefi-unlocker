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
   显式路径依赖内部状态（`M239`/`HTPL` 门）的机器，需要条件/守卫手术**。
   2026-12-25 已落地 **`acpi_patch_method = guard`**（L2 静态允许路径）：
   - 每个分类靶的公开方法体等长改为 `Return(0)+NoOp`，于是 ambient/ACPI 核心
     隐式入口（`_PRx`、`_OS`、`_PS3`、驱动 GC6）调用公开靶时全部被拦；
   - **`_PR0.._PR3` 与 `_ON` 保持原厂不动**：早先 rc4 清空 `_PRx` 会让
     `PowerResource.PXP` 引用计数归零，被 OS 当作未使用电源资源关闭或缺少
     `_ON` 上电路径，最终 GPU 从总线上消失（issue #331 `CM_PROB_PHANTOM`）。
   - 对 GPU 强锚 `_EJ*` 显式 eject 闭包内**到达选中靶的路径上的非根方法**
     （靶本身及共享中间方法），把原方法体复制为同作用域私有 helper
     （`G000`..）；**非根原方法体不改**，只有显式根把调用点（含表达式/带参
     调用）末段 NameSeg 等长改指私有副本，私有副本内部对其它副本的调用也
     同步重定向；公开靶仍是 no-op。这样共享中间方法的 ambient 调用者仍走
     原体→公开 no-op，而显式根走完整私有链。
   - 实现上不是运行时令牌（AML 没有 try/finally，`_EJ*` 提前 `Return` 会把
     令牌永久留开），而是**静态允许路径 + 私有副本**，语义等价且无令牌清理
     漏洞。只在需要私有副本时复制 XSDT 中最后一张 SSDT 到 ACPI reclaim
     内存、追加 helper AML 并重指向 XSDT 条目；原表不覆写，读回/回滚沿用
     既有事务纪律。没有 `_EJ*` 根的机器退化为 full_nop 等价并告警；没有
     XSDT/SSDT、目标本身是 `_EJ*` 根、形状/解析失败均 fail-closed 零写。
   - 非标准显式入口（不经 `_EJ*` 的 OEM WMI/SMI 直接断电）不在自动保护范围，
     属于下一节的不可统一部分。
4. **还有一类更轻的通用旋钮是标准 ACPI 电源契约**：`_PR3`/`_PS3`/`_S0W`/`_DSM`
   能力位。例如阻断 OS D3 对 `PXP._OFF` 的自动调用、让 GC6 `_DSM` 报告不支持，
   不碰厂商断轨方法本体。这类是"改策略广告"而非"删执行体"，但会改变 OS 电源
   管理契约，必须逐机消融；且单独用不能覆盖 `_OSC → PEGP._OFF` 这种绕开
   `_PR3` 的直呼路径（v2.2.3-acpi.7 的 `_PR3`/`_S0W` 门控已因误判回退，不能
   当作已验证方案）。2026-12-18 曾以 **`acpi_patch_method = arm_seg+pr3`** 落地
   `_PRx` 契约门，但 rc3/rc4 在 Y9000K 现场先复测不生效、后导致 GPU 消失；
   2026-12-25 起该门已撤销，旧键值仅作为 `guard` 的兼容别名。`_PR0.._PR3`
   清空路线不再使用，详见 §7.1。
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
  电源策略门（改 `_PR0.._PR3`/`_PS3`/`_S0W`），或 L2 守卫。
- Y9000K 的 `HTPL` 模式门依赖 `PXP._OFF` 的副作用 `M239=0`；即使保住
  `_EJ0`，若 ambient `PXP._OFF` 被拦后 `M239` 不再变 0，`SetIGPUModeStatus(1)`
  仍可能在 HTPL 第一阶段返回 0。需要在策略层识别这类"状态副作用"（或 L2 守卫
  一并处理）。

### 2.2 L1.5：已撤销的 `_PRx` 电源契约门（rc3/rc4 负结果，勿用）

原方案不动断轨方法体，而改 ACPI 设备电源协商面：让设备 `_PR0.._PR3` 返回
空包、让 `_DSM` 报告 GC6 不支持等。2026-12-18 曾以
`acpi_patch_method = arm_seg+pr3` 落地 rule-a 单资源 `_PRx` 门；现场结果说明
该路线有致命副作用：

- **rc3（只清 `_PR3`，留 `_PR0={PXP}`）**：D0→D3hot 释放旧状态 `_PR0`，ACPI
  核心仍隐式调用 `PXP._OFF`，Y9000K 解锁回锁；
- **rc4（同时清 `_PR0.._PR3`）**：`PowerResource.PXP` 不再被任何 `_PRx`
  引用，引用计数归零；OS 的未使用电源资源清理（Linux 对应
  `acpi_turn_off_unused_power_resources()`）或缺少 `_ON` 上电路径会让 GPU
  掉总线（issue #331 `Present: False`、`CM_PROB_PHANTOM`、无 BAR 范围）。
  `_PRx` 不是单纯的"隐式触发清单"，它同时是 ACPI 核心的电源资源引用协议。

结论：**`_PR0.._PR3` 清空路线整体废弃**。`arm_seg+pr3` 不能再改 `_PRx`，其
配置值现在兼容映射到 L2 `guard`（见 §2.3 / §7.2）。V2.2.3-acpi.7 的
`_PR3`→`XPR3` + `_S0W`→`Return(0)` 同样已回退，不再使用。

### 2.3 L2：`guard` 守卫/条件手术（已实现，2026-12-25）

**语义**：公开靶方法只做"默认拒绝"，显式 `_EJ*` 路径拿到私有原厂实现：

- 分类靶（`PXP._OFF`/`POFF`/`GC6I` 等）的**公开方法体**等长变成
  `Return(0)+NoOp`；ACPI 核心/OS 的任何隐式或 ambient 调用都被拦；
- `_PR0.._PR3`、`_ON` 和 `_STA` 保持原厂，不断开 PowerResource 引用协议，
  因此 GPU 不会像 rc4 那样被判为未使用资源而掉总线；
- 只对 GPU 强锚 `_EJ*` 显式闭包内**到达选中靶的路径上的非根方法**生成
  **私有副本**：靶本身必复制；若显式根经由一个也被 ambient 调用的共享中间
  方法到达靶（例如 Gc6-only 档的 `PXP._OFF`），中间方法也复制。把原方法体
  逐字节复制到同 ACPI scope 的唯一 helper 方法（`G000`..`GFFF`，避开所有
  现有表字节），原方法 flags（ArgCount/Serialized）保持不变；
- **非根原方法体永不改写**：只有显式根方法的调用点被等长改名到私有副本；
  若任意非根原体被原地改指私有 helper，它的 ambient 调用者就会获得放行
  路径（旧设计缺陷），所以中间方法必须保留原 body（ambient 调到公开 no-op）；
- 显式根调用点末段 4 字节 NameSeg 改成私有 helper 名：独立零参调用、表达式
  调用、带参调用都支持（前缀 `\`/`^`/多段保持不变，因此 scope 解析一致）；
  私有副本内部对其它副本的调用也做同样重定向（Y9000K `PXP_.G000` 的 2 处
  `GC6I` + 2 处 `POFF` 共 4 处）；
- **静态允许路径替代运行时令牌**：AML 没有 try/finally，若用入口置令牌的
  方案，`_EJ*` 中途 `Return` 会留下永久许可。静态改调用点没有令牌状态，也
  不需要改写 `_EJ*` 方法体；等价于"仅 explicit 调用图可到达私有副本"；
- 显式路径绕过靶的机器（如 G614JV `_EJ0 → PEG1.POFF`，不经过
  `PXP_._OFF`/`GC6I`）只需要公开体门，**不需要 helper 表复制**；
- 没有 GPU 强锚 `_EJ*` 根时退化为 full_nop 等价并发出 WARNING（显式热切换
  无法保留）；目标本身是 `_EJ*` 根、调用图/AML 解析失败、名称/scope 冲突、
  helper 超 cap、XSDT/SSDT 缺失、目标表体异常都 fail-closed 零写。

**UEFI 注入面（比早先设想的更小）**：

- 不新造独立 helper SSDT，也不改 RSDP/XSDT 长度：选择 XSDT 中**最后一张
  有效 SSDT** 作为 host，复制其整表到 `EfiACPIReclaimMemory`（先尝试
  `AllocatePages(MaxAddress <4G)`，失败回退 AnyPages），在副本上应用该表
  自身的同长 edit、追加 helper `Scope(\...).Method(...)` AML、更新表头长度
  与校验和；原 host 表不覆写；
- 用同长 edit 把 XSDT 中指向 host 的条目改成新副本地址并重算 XSDT 校验和
  （`tree_entry_edit`；只支持 XSDT，RSDT-only 直接拒绝）；条目索引/长度不变，
  Windows 仍按原顺序加载表，最后一张 SSDT 加载时目标 scope 已存在；
- 读回校验：新副本整表 SHA/长度/签名/校验和核对；其余表仍走原位
  `apply` + `verify_applied`；提交顺序为"先准备并核验 host 副本 → 应用并
  校验其它表 → 最后重指向 XSDT 并校验"，任一步失败按逆序回滚已改表并恢复
  XSDT/释放副本，回滚验证失败则停机不链载；
- 仍保持易失、每引导重放、仅在 CONFIRM 后执行。真机尚未验证，宿主测试覆盖
  合成表 + Y9000K 19 表金标 + 复制/追加/XSDT 往返。

**边界**：
- 纯核显热切换不经 `_EJ*`（WMI/SMI/EC 直断）的机型不在保护范围；
- 模式门/状态副作用（`M239`/`IGPM` 等）不自动猜测；静态 helper 只为显式
  路径保留原行为，ambient 被拦后不会执行状态清理；
- 私有副本是原方法体的静态快照；若原表本身还依赖其它表的后续修补，需要
  在规划阶段一并核对；
- helper 复制/追加/XSDT 重指向仅由 `tx` 构建启用，仍受强锚、caps、先验
  旧字节与回滚纪律约束。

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

## 4. Y9000K 上"精细版"的实现状态（2026-12-25）

`acpi_patch_method = guard` 的静态允许路径已能表达前述方案的核心语义：

1. 公开 `PXP._OFF`、`PEG1.POFF`、`PC00.GC6I` 全部变成 `Return(0)+NoOp`，
   ambient/ACPI 核心路径无法再触发断轨，且 `_PR0.._PR3`/`_ON` 原厂保留；
2. 强锚显式 `_EJ0` 闭包仍执行原厂逻辑：`_EJ0` 对 `PXP_._OFF` 的调用末段
   改指 `PXP_.G000`，`G000` 内 2 处 `POFF`、2 处 `GC6I` 改指 `G001`/
   `G002`，原方法体字节完整复制；
3. Y9000K 19 表规划金标验证：4 条源表 edit（3 条公开体门 + 1 条 `_EJ0`
   重定向）+ 954 B helper AML（3 个 helper，追加到最后一张 SSDT），
   `_PR0`/`_PR3` 零改动；helper 表经 `TableScan` 解析并通过调用解析验证
   `G000 → G001/G002` 与 `_EJ0 → G000`；
4. 第 4 步 `HTPL` 的 `M239 == 0` 前置门不再被 ambient 路径误清，显式
   `_EJ0 → G000` 仍按原厂执行 `M239 = Zero`/`HTPL`；现场效果仍待 #331
   真机复测确认。

## 5. 建议的演进路线（按风险递增）

| 阶段 | 内容 | 写表? | 价值/验收 |
|---|---|---|---|
| S0（已落地，2026-12-16） | 扩展 scan：解析方法体内 TermList 调用点、构建 call graph，把每个靶的 caller 分类为 ambient（`_OSC`/`_PR3`/`_PS3`/`VDOF`/`_DSM`/`_PTS`/`_WAK`）或 explicit（`_EJ0`/WMI/eject 链），报告"explicit 路径是否穿过靶" | 否（只读报告） | Y9000K 应报 explicit 穿过 `PXP._OFF`/`POFF`；ASUS 报 `_EJ0` 直呼 `PEG1.POFF` 绕过 `PXP_._OFF`；可作为新机型自动预判"可能冲突"（见 §8） |
| S1 | 加 `edit call ... noop` 原语：仅对“独立调用语句”做等长 NoOp 填充（需 TermList parser、参数个数/边界/嵌套验证，歧义拒收）；配 `mode split` 实验档或 v2 描述符扩展 | 是（实验） | 先在 OVMF 冒烟 + 宿主 sim 金标；Y9000K/G614JV 做只读或消融验证；保留原方法体给 explicit 路径 |
| S2 | 标准电源契约门（`_PR3`/`_PS3`/`_DSM` 能力位）作为可选操作，与 S1 组合消融 | 是（实验） | 验证能否拦 ACPI 核心 D3 触发、是否影响驱动/待机/热切换；默认关闭，fail-closed |
| S3（部分落地，2026-12-25） | 复制 XSDT 最后一张 SSDT 到 ACPI reclaim + 追加 helper AML + 同长 XSDT 重指向，L2 `guard` 以静态允许路径/私有副本实现 interposition；独立新 SSDT/RSDP 改写与模式位谓词仍未做 | 是（受控副本） | 宿主测试已覆盖合成表、Y9000K 19 表金标、G614JV 式绕过、表达式调用、helper 解析、XSDT 往返；真机效果待 #415/#331 复测；无 XSDT/SSDT 或目标为 `_EJ*` 根时 fail-closed |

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
  未解析的独立 NameString、未解析的表达式 NameString、未知 opcode/截断包、未闭合
  方法体、调用/调用者歧义、`via`/`caller-parent`/`caller-pick`/`pick` 过滤后不唯一，
  均拒绝整条描述符，且仍遵守先验旧字节、写后读回、失败回滚、校验和重算的既有
  事务纪律。表达式/带参调用在调用扫描中单独记录（不是可裁 `CallSite`）：
  scan 报告输出 `EXPR CALL target ... caller ... explicit=... @..`，非 explicit 时
  另发 `WARN EXPRESSION CALL`；`arm_seg` 对非 explicit 调用者的不可裁表达式/带参
  调用直接拒绝整 plan（显式闭包内的表达式调用保留，不误拒）。
- **定位语义**：
  - `in CALLER`：方法名（4 字符 NameSeg，调用者身份按**最终 NameSeg** 和完整方法
    路径匹配）；`caller-parent` 过滤调用者直接容器名（如 `_SB_`/`PC00`），
    `caller-pick` 是按文件序的 1-based 候选选择；同名但不同 scope 的调用者需用
    `caller-parent`/`caller-pick` 消歧，拒绝/报告均以完整 `\path` 显示；
  - `via SEG`：要求被调 NamePath 中、`CALLEE` 之前的某段等于 `SEG`（如
    `^PC00.PEG1.PEGP._OFF` 的 `via PEGP`、`^^PEG1.POFF` 的 `via PEG1`）；
  - `pick N`：匹配调用点多于一个时的 1-based 选择；默认要求唯一。
    无 `parent` 的 `edit method` 定位 pick 编号与 `locate_method(None)` 严格一致
    （只数无 parent 候选，不再把带 parent 的候选混入序号）；Y9000K 19 表语料
    往返测试把每个 `classify` 靶经定位器重新解析并按 `pick` 选中同一方法。
- **路径与解析硬化（Rust/Python twin 对齐）**：`Scope(\)` 重置到根；`^` 父前缀
  同时作用于容器和方法定义名（含多级 `^^`）；`External(..., 非 MethodObj)` 同名
  过滤适用于方法定义/调用者解析；结构化方法扫描跳过 `Buffer`/`Package`/字符串
  及方法体等 opaque 区间，避免把字面量中的 `0x14` 误认成 MethodOp（仍有宽松
  尾扫描兜底，raw 候选再排除 opaque/重复区间）；解析失败/未知表达式 NameString
  不静默当作零参数据（否则会错位 TermList），仅当名字可证明属于已声明命名对象
  （Name/Alias/Field 单元/OpRegion/DataRegion/Mutex/Event/Device/Processor/
  PowerRes/ThermalZone/Scope/External 非方法，或方法内本地 Name/Create*/Field）
  时才按数据跳过，否则 fail closed。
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
  `guard` 是独立的 L2 方法（公开体门 + 显式路径私有 helper 重定向）；旧的
  `arm_seg+pr3` 键仅兼容映射到 `guard`，不再改 `_PR0.._PR3`。
- 开发者可用 `acpi_patch_method = arm_seg:_PS3,VDOF,NVJT` 或独立
  `arm_seg = _PS3,VDOF,NVJT`（4 字符调用者 NameSeg）钉死选臂；与显式
  `full_nop` 冲突、列表非法/重复、inline 与独立键同时给出均为 INI 拒绝。
- 解析/规划纪律：调用图只沿解析成功的 AML TermList 边界推进；与
  `External(..., 非 MethodObj)` 同名冲突的伪 MethodOp（Y9000K `RD3C`）
  被剔除；`Scope(\)` 容器的根重置语义修正保证 root-scope 方法路径正确。
  任一靶过滤后无可裁调用边、方法路径歧义/解析失败、超 cap、或总 edit 超
  `MAX_EDITS` 都 fail-closed 拒绝整个 plan（零表写）；仍走强锚、全表先验后写、
  逐表读回、失败全 boot 回滚。
- **arm_seg 只覆盖 AML 调用点（显式运行时告警）**：rule-a `PowerResource._OFF`
  （`_PR3`/`_PS3` 资源回调）和 rule-c `GC6I`（OS/ACPI 核心可直接求值）没有
  AML 调用边可裁，目标方法体对隐式触发仍然存活。plan 阶段对这两类靶必发
  `IMPLICIT ENTRY: rule-{a,c} ... arm_seg covers AML call sites only; target body
  remains live for ACPI-core/OS implicit triggers`（进 notes + `ACPI-AUTO:
  WARNING:`）；scan 报告也输出同一 NOTE/WARNING。不要把它误读为“调用边已裁 =
  路径已断”。`guard` 用公开体门同时盖住 rule-a/rule-c 隐式入口；旧的
  `arm_seg+pr3` 已改为兼容映射到 `guard`，不再改 `_PRx`。
- **表达式/带参调用 fail-closed**：非 explicit 调用者以表达式或带参数形式调用
  靶方法时，`edit call` 的独立零参 NoOp 原语无法删除该边，plan 拒绝并给出
  `has an unpatchable expression/argument call in non-explicit caller ... -
  refusing all zero writes`。显式 `_EJ*` 闭包内的表达式调用保留不误拒。
- **残余 ambient 可达性（auto 模式）**：在计划裁剪后的调用图（cut sites 已移除）
  上从选中靶做反向 candidate-filtered BFS；若仍有非 explicit、非靶方法能经未裁
  调用边到达靶（例如 ambient 调用者与 explicit 闭包共享 wrapper），拒绝整 plan：
  `arm_seg residual ambient path remains: \... -> \... - refusing all zero writes`。
- **显式列表核验**：`arm_seg:<list>` 的每个条目必须命中至少一个靶调用点，否则
  拒绝（`matched no call site ... typo or out-of-scope caller`）；一条目命中多个
  不同完整调用者路径时告警并列出全部 `\path`（`matches N distinct caller paths
  ... verify the intended scope before writing`）；notes 中 caller 一律显示完整
  `\path`，不只 NameSeg。
- **调用图解析缓存与降级**：每张表构建一次临时 `TableCallIndex`（方法集、非方法
  External shadow、namespace 各只扫描一次），plan/scan/BFS 的逐方法、逐靶查询
  复用它，不再为每条边重建全表解析；显式调用图不可用（解析/歧义/超 cap）在 scan
  报告输出 `WARN ...` + `EXPLICIT RESULT: BLOCKED - explicit call-graph
  unavailable: ...`，与“图可用但无 `_EJ*` 根”的 `no GPU-anchored _EJ* explicit
  path found` 明确区分；plan 同场景也发 warning 并拒绝依赖 explicit 输出的 auto
  规划。
- **cap 对齐**：方法扫描上限 `MAX_METHODS = 8192`（与调用 walker 一致，scan
  classify 不再在 1024 处提前截断）；`classify_checked` 发现方法或 `MAX_TARGETS`
  截断即置 `truncated`，scan 报告发 WARNING，描述符-free 写 plan 在档位过滤前
  直接拒绝（`classification truncated (MAX_METHODS/MAX_TARGETS cap reached)`）。
- Y9000K 混合态真实 19 表宿主机测试（`sim/tests/acpi_scan.rs`，优先本地缓存，
  缺失时回退到仓库跟踪的 `docs/evidence/acpi-patch-y9000k-331/` 语料，不静默
  skip）：
  `_PS3 → PXP._OFF`、`VDOF → POFF`、`PEGP._OFF → POFF`、`NVJT → GC6I` 与
  其它非显式端口 `PXP_._OFF → GC6I` 共 13 个调用边被裁；`_EJ0 → PXP._OFF`、
  `PXP._OFF → POFF`、`PXP._OFF → GC6I` 等显式闭包边保留。隐式 `_PR3`、
  `M239`/`HTPL` 状态副作用仍不在 L1 能力内（见 §2/§4）。

### 7.1 已撤销的 L1.5 `_PR0.._PR3` 电源契约门（rc3/rc4 负结果）

- 2026-12-18 引入 `acpi_patch_method = arm_seg+pr3`：在 L1 调用边手术上把
  rule-a 靶对应的简单 `_PRx` 返回包改为空包，试图去掉 ACPI 核心隐式
  `PowerResource._OFF` 入口。
- **rc3（issue #331 现场）**：只清 `_PR3`、留下 `_PR0={PXP}`；D0→D3hot 释放
  旧 `_PR0` 仍调用 `PXP._OFF`，解锁回锁。
- **rc4（issue #331 现场）**：同时清 `_PR0.._PR3`；`PXP` 引用计数归零，被 OS
  未使用电源资源清理/缺少 `_ON` 关断，GPU 从总线消失（`CM_PROB_PHANTOM`，
  无 BAR 范围）。见 `docs/evidence/` 与 issue #331 回传日志。
- 结论：该门整体撤销，`synth_pr_gate_edit`/`plan_pr_gate` 已删除；旧配置值
  `arm_seg+pr3` 现在仅作为 `guard` 的兼容别名（`arm_seg+pr3:<list>` 显式
  拒收）。历史金标测试改为 `sim/tests/acpi_scan.rs::real_y9000k_guard`。
- 2026-12-25 新方案 **`guard`** 见 §7.2。

### 7.2 L2 `guard`：公开体门 + 静态显式路径私有副本（2026-12-25）

- **配置**：`acpi_patch_method = guard`（旧值 `arm_seg+pr3` 兼容映射到
  `guard`；`guard:<list>` / `arm_seg+pr3:<list>` 拒收；`guard` 与 `arm_seg`
  独立键同时出现拒收）。`all`/`D3`/`GC6` 三档均可使用，仅 CONFIRM 后执行。
- **规划**（`acpi_auto_core::plan_guard`）：
  - 每个分类靶生成 `synth_noop_edit`（`Return(0)+NoOp`），`_PRx`/`_ON` 不编辑；
  - 构建强锚 `_EJ*` 显式闭包，并对显式边做反向可达：从选中且被闭包到达的
    靶出发，收集所有非根显式调用者路径（中间共享方法也计入）；只为这些
    非根方法分配 `G000`.. 私有 helper 名（扫描所有表字节避免任何现有 4 字节
    序列碰撞，顺序为选中靶优先、其余按显式 BFS 序），按原方法 byte-for-byte
    复制方法体到同 scope helper（保留 flags），并把 helper 内对其它副本的调用
    末段 NameSeg 改名；
  - **非根原方法体零改动**；只对显式根的调用点把被调用的副本方法末段 4 字节
    改名，支持独立零参调用与表达式/带参调用（`synth_seg_rename_edit`）；
    ambient 调用者及共享中间方法的 ambient 路径保持原 body→公开 no-op；
  - 显式路径绕过所有靶时 `guard = None`（不复制表）；无 `_EJ*` 根时退化为
    full_nop 等价并告警；目标本身是 `_EJ*` 根、调用解析失败、名称碰撞耗尽、
    helper AML 超 256 KiB、总 edit 超 `MAX_EDITS` 等全部拒绝零写。
- **UEFI 写入**（`acpi_patch.rs::run_auto` guard 分支）：
  - 选择 XSDT 中最后一张有效 SSDT（按树顺序，保证最后加载时 scope 已存在）；
  - 校验 XSDT 宽度 8 / 签名 / 条目指向 host 原表 / 目标表编辑先验；
  - 复制 host 到 `ACPI_RECLAIM`（`AllocatePages(MaxAddress <4G)` 优先，
    AnyPages 回退），应用 host edits、追加 helper AML、更新长度/校验和；
    读回整表比对、校验和/长度/签名；
  - 其余表逐表原位 apply + 读回；最后 `tree_entry_edit` 改 XSDT 条目 +
    `apply` 重算 XSDT 校验和并读回；任一失败逆序恢复原位表、XSDT 与释放
    副本；回滚验证失败 `halt_unrecoverable`；
  - 日志：`GUARD:` NOTE（helper/内部重定向/显式重定向/汇总）、`GUARD HELPER`
    行、`PASS <host> copied ...`、`PASS XSDT entry[k] ...`、`FINAL ...`；
  - 易失、每引导重放；原 host 表与其它表不持久化修改。
- **验证**：`txini` 解析/冲突/兼容别名测试；`sim/tests/acpi_scan.rs`：
  - `real_y9000k_guard`：Y9000K 19 表金标（4 条源 edit、3 helper/G000-G002、
    4 处内部重定向、954 B helper AML、`_PR0`/`_PR3` 未动、helper 表可解析、
    `G000` 内部调用解析到 `G001`/`G002`、`_EJ0` 重定向到 `G000`）；
  - 合成 `auto_guard_public_gate_private_helpers_and_explicit_redirect`
    （独立调用 + 表达式调用 + ambient 保留）；
  - `auto_guard_explicit_path_bypass_needs_no_helpers`（G614JV 式绕过）；
  - `auto_guard_without_explicit_root_is_full_nop_equivalent`；
  - `auto_guard_redirects_expression_call_in_explicit_closure`（表达式调用重定向）；
  - `auto_guard_skips_colliding_helper_names`（helper 名与现有 NameSeg 冲突时跳过）；
  - `auto_guard_shared_intermediate_method_stays_ambient_safe_in_gc6_mode`
    （共享中间方法本体不改，ambient 仍走公开 no-op，显式根走私有副本链）；
  - `guard_table_copy_and_xsdt_entry_edit_roundtrip`（表追加/长度/校验和 +
    XSDT 改指向/回读/回滚）。
  - 真机/OVMF 正向注入待现场验证（QEMU 无 GPU 负控不触发 guard 写入）。
- **边界**：非标准显式入口（不经 `_EJ*`）不自动放行；`_EJ*` 私有副本是静态
  字节复制；RSDT-only/无 SSDT 机器拒绝 helper 注入（普通 full_nop 仍可用）；
  仍需现场确认 Windows ACPI 对 ACPI reclaim 副本与 XSDT 重指向的接受度。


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

## 9. 扫描/补丁硬化与事务纪律（2026-12-16 审计修复）

- **描述符 `mode patch` 多表事务**：改为两遍全有或全无——pass 1 对**所有**
  匹配表执行 `verify_edits`（边界/旧字节，任一失败则零写拒绝）；pass 2 逐表
  `apply` + 读回验证（新字节/签名/全表校验和）；任一表读回失败即回滚该表并
  按逆序回滚之前已应用的全部表，逐表验证恢复后的**整表 SHA-256** 与写前原表
  完全一致。`TxFailure` 记录失败表序号、`mutated` 表数与 `rollback_ok`；日志
  在写前打印 plan、失败时如实报告 `mutated`/`rollback_ok`。宿主测试覆盖第二表
  失败后第一表也恢复原字节。
- **偏移与长度校验**：`verify_edits` 用 `checked_add` 拒绝偏移溢出并拒绝
  `len == 0`（及超 `MAX_EDIT_BYTES`/表头/校验和字节）；`valid_table_len` 统一
  接受 `[36, 16 MiB]`，`acpi_dump::dump_table` 在 checksum/正文读取**之前**先校验
  头长度，越界表只写 `checksum=BAD SKIPPED (length out of range)`。
- **描述符解析严格化**：`table`/`sha256` 行禁止尾随 token（`table` 恰为
  sig+tid、`sha256` 恰为一个 64 hex）；同一 descriptor 第二个 `sha256` 拒绝；
  `edit method`/`edit call` 的 `pick` 重复拒绝；`mode scan`（以及 `all`/`d3`/
  `gc6`）携带任何 `table`/`sha256`/`edit` 描述符均在收集时拒绝（含多表转换边界）。
- **scan 档只读语义**：无 NVIDIA GPU 枚举时跳过锚定分类并明确记录
  `no bus-0 _ADR fallback`（绝不把 `gpu_bus = 0` 当锚）；`MAX_METHODS` 与调用
  walker 统一为 8192；scan 报告同时记录 `EXPR CALL`、`WARN EXPRESSION CALL`、
  `IMPLICIT ENTRY` 的 NOTE/WARNING；显式图不可用单独 `BLOCKED`；报告复制到
  `\acpi-scan.txt` 与 `\acpi\scan.txt` 前均用 `SetInfo(size=0)` 截断旧尾（检查
  status 并记录失败，不删除文件——避免 vvfat delete 崩溃），写/flush/create
  失败也逐条记录。
- **规划拒绝顺序**：`classify_checked` 的 `truncated` 标记（方法/靶 cap）在
  `all`/`d3`/`gc6` 档位过滤**之前**检查，截断计划一律零写拒绝，避免过滤后
  漏掉不完整分类。
- **宿主回归**：`sim/tests/acpi_scan.rs` 55 例（含合成 Scope/^ 路径、调用者身份、
  Buffer 内假 MethodOp、External shadow、所有命名对象种类的表达式数据与未知
  表达式 fail-closed、共享 wrapper 残余路径、钉列表 typo/歧义、Y9000K 语料
  往返定位）；`sim/tests/acpi_patch.rs`
  25 例（事务成功/第二表失败回滚/预验失败零写、长度范围、描述符严格性和
  `verify_edits` 边界）；`tools/tests/test_acpi_patch_gen_call.py` 8 例
  （Python twin 与 Rust 语义对齐）；`cargo test -p txini` 34 例。
