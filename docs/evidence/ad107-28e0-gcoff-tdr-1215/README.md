# G614JV：TDR 现场记录、更正与能力门控方案留档（v2.2.3-acpi.7 已完全回退；2026-12-15）

> **更正（2026-12-15，业主确认）：** 本轮 TDR 爆炸来自隔壁 NVOC 项目做
> DirectMeasure 读取频率的 V3 结构体实验崩溃，**与 GCOFF 无关，也与本仓
> ACPI patch 无关**。本文 §2 原先的 GCOFF 状态错位机制推演据此**撤回**；
> 原始日志仅作为现场时间线记录保留（见
> [raw/owner-correction-20261215.txt](raw/owner-correction-20261215.txt)）。
> 按业主要求，v2.2.3-acpi.7 的能力门控方案已**完全回退**；代码行为恢复为
> v2.2.3-acpi.6 的 `auto` 基线（强 `_ADR` 锚 → classify 全靶
> `Return(0)+NoOp`），v2.2.3-acpi.8 只新增 `tx.ini acpi_patch = D3|GC6`
> 两个单路径消融档。本文 **不代表当前实现**；当前行为与档位说明见
> [docs/tx-ini.md](../../tx-ini.md)。

## 1. 现场报告

业主最初在 G614JV（AD107 `10de:28e0`，auto ACPI patch 解锁模式）报告：补丁后
系统内 GCOFF 功能损坏，驱动一旦发起 GCOFF，GPU 失去响应并触发 TDR reset。
Windows 事件日志（`\Device\Video3`）原文逐字节存档于
[raw/tdr-events-pasted-20261215.txt](raw/tdr-events-pasted-20261215.txt)：

```
\Device\Video3
32575b7c 000060d8 00000000 202f33f0 202f3460 202f34d2 202e6a4a 202e75b4
\Device\Video3
UCodeReset TDR occurred on GPUID:100
\Device\Video3
Resetting TDR occurred on GPUID:100
```

**更正（2026-12-15，业主确认）**：后续定位确认该 TDR 爆炸来自隔壁 NVOC 项目
做 DirectMeasure 读取频率的 V3 结构体实验崩溃，**与 GCOFF 无关，也与本仓
ACPI patch 无关**。因此不能从该日志推断旧补丁（v2.2.3-acpi.6）存在 GCOFF
状态错位缺陷，§2 的机制推演与 §3 的能力门控方案前提均已撤回。原始日志保持
原样留档，仅用于记录本次时间线。

## 2. 原机制推演（已撤回，仅存档）

> **撤回声明：** 以下推演基于“TDR 由 GCOFF 引发”的错误前提，已被业主更正
> （TDR 来自 NVOC DirectMeasure V3 结构体实验崩溃）。保留此节只为解释
> v2.2.3-acpi.7 能力门控方案的来龙去脉，**不构成任何当前结论或证据**。

旧 auto 档在 G614JV 上按 scan 分类结果把两个方法整方法改成
`Return(0)+NoOp`（`a4 00 a3...`）：

| 表 | 方法 | 旧改法 | 影响 |
|---|---|---|---|
| `RplSBTbt` | `PXP_._OFF`（`0x74fe..0x7663`，357 B） | 整个 `_OFF` no-op | ACPI 对 OS 返回“已断电”，但 `GC6I` 与 `DL23/POFF` 都不执行 |
| `Opt2Tabl` | `GC6I`（`0x5ce1..0x5d66`，133 B） | 整个 `GC6I` no-op | 延迟 GC6 路径（`NVJT` DSM 置 `TDGC/DGCX` 后由 `_OFF` 调用）也失效 |

G614JV `PXP._OFF` 的原厂逻辑（scan 证据 `ev=GC6I,DL23,POFF` + 同表
`PXP._ON` 对照）在 NVIDIA 分支里分两条：

- `TDGC==1`（驱动经 `Opt2Tabl` 的 `NVJT` DSM `JT_FUNC_POWERCONTROL` 置
  `TDGC=1/DGCX=3|4`）：`_OFF` 调 `GC6I()`，`_ON` 走 `GC6O()`；
- 否则：`_OFF` 调 `DL23(); POFF();`（链路关/PERST#/电源 GPIO），`_ON`
  走 `PON()/L23D()` 完整上电并重训链路。

旧补丁把 `_OFF` 和 `GC6I` 都变成成功返回的 no-op 后：

1. Windows 驱动认为设备进入 GCOFF/D3cold，卸载 GSP/RM 状态并等待平台完成
   断电/复位链；
2. ACPI `_OFF` 返回成功，但 `GC6I` 没有做低功耗转换（或 `DL23/POFF` 没有
   关链路/置 PERST#/断电），GPU 实际上仍停在原状态；
3. 恢复时 `PXP._ON` 开头 `If (PSTA() == One) Return (Zero)` 因复位从未发生
   而直接早退，`GC6O()` / `PON()` / `L23D()` 都不执行；
4. 驱动在 GPU 未完成状态转换的情况下继续访问/恢复上下文 → GPU 无响应 →
   `UCodeReset TDR` / `Resetting TDR`。

这与 `reference/open-gpu-kernel-modules` 的 GCOFF 语义和 FAQ
“平台抑制最后断电但驱动以为已进 D3cold”类故障同形：GPU 侧流程完成、
板级电源/复位未按预期走，设备从总线/响应上掉下去。

### 关于“理论上进系统后 GCOFF 不会掉解锁”

- 如果“GCOFF”是驱动侧低功耗转换路径，它保留 AON/供电时确实不应掉解锁；
  但它必须真实完成硬件状态转换才能恢复——旧补丁让它“假成功”，所以从
  “保解锁”变成“TDR”。
- 如果 GCOFF 真的走完整平台断电路径（整颗芯片撤电），AON 会一起掉，解锁
  必然丢失（与 FAQ 中 GCOFF 是丢锁源、关 ACPI D3 后 GCOFF 不再发生且解锁
  保留的现场记录一致）。
- 因此正确修法不是让 `_OFF` 继续假成功，也不是把 GCOFF 原样放行后赌它
  不掉解锁，而是**在能力协商层不让 OS 对该根口启用 D3cold/GCOFF**，
  同时保留真实 `_OFF/_ON/GC6I/POFF` 与厂商热切换路径。

## 3. 修复：根口能力门控（v2.2.3-acpi.7，已完全回退）

> 本方案建立在 §2 已撤回的误判之上，随 v2.2.3-acpi.7 完全回退；以下仅作历史存档。

当 auto 分类发现 `_OFF` 含 `GC6I`（GC6-capable root port）且强 `_ADR` 锚定
根口作用域里存在 `_PR3` 时，auto 不再生成 `_OFF`/`GC6I` no-op，而是：

| 新靶 | 位置（G614JV `RplSBTbt`） | 等长改法 | 效果 |
|---|---|---|---|
| rule-d `_PR3` | `0x79c3..0x79c7`（`\_SB_.PC00.PEG1` 直接子方法名） | `_PR3` → `XPR3`（4 B） | OS 枚举不到根口 `_PR3`，D3cold/GCOFF 失去准入 |
| rule-e `_S0W` | body `0x70cb..0x70e2`（23 B） | `Return(0)+NoOp` 等长填充 | 根口不再声明可从深层 D-state 唤醒 |

保留不动：

- `PXP_._OFF`、`PXP_._ON`、`GC6I`、`GC6O`、`PON`、`POFF`、`DL23` 等原厂
  实现（任何真实电源/复位转换都走真实代码，不再“假成功”）；
- `_PR0`（D0 上电路径）与 `GPRS`/`RD3C`（不改全局 ACPI D3 设置，避免
  BIOS 关 D3 导致 GHelper 热切换失效的副作用）；
- GHelper 纯核显热切换：`DEVS` → `_EJ0` → `PEG1.POFF()` / `PXP._ON` 直接
  路径，不依赖 `_PR3`，保持正交。

对 TU106 等 `_OFF` 不含 `GC6I` 的既有目标，auto 仍沿用原 `_OFF` no-op
行为（`auto_plan_tu106_real_golden` 不变）；对 Y9000K 等含 `GC6I` 的根口，
若存在锚定 `_PR3` 则同样走能力门控并跳过旧 `_OFF`/`GC6I` no-op。

> 兼容性注意：旧 `\tx-acpi-patch.txt` 描述符（含 `edit method _OFF` +
> `edit method GC6I`）仍是旧 no-op 语义，无法自动变成能力门控；在
> G614JV 上请继续使用 `tx.ini acpi_patch = auto`（或 `mode auto`），不要
> 加载旧描述符，直到描述符格式另行升级。

## 4. 测试与验证（v2.2.3-acpi.7 历史方案，已随回退移除）

- 主机测试（`cargo xt`）：新增
  - `auto_gate_gc6_off_hides_pr3_and_s0w_not_off_gc6i`：合成 GC6 根口表，
    断言 auto 只产生 `_PR3` 改名 + `_S0W` no-op，应用/读回/校验和通过，
    重扫幂等（`XPR3` 已在锚定作用域）；
  - `auto_gate_real_g614jv_pr3_s0w_offsets`：用仓库内 19 表 G614JV 真表
    dump（在内存中把已 no-op 的 `_OFF` 标出 `GC6I` token 以模拟原厂表），
    断言锚定根口 `_PR3` body `0x79c3..0x79c7`、`_S0W` body
    `0x70cb..0x70e2`，且生成编辑通过旧字节预验；
  - `synth_rename_edit_and_guards`：4 字节改名边界与旧字节校验。
- `cargo xt` 全工作区通过；`cargo efi` / `cargo efi-tx` 编译通过（efi-tx
  零警告；efi 仅既有 `small_wpr_effective` 未使用告警）。
- **回退结论（2026-12-15）**：上述测试与门控方案已随 v2.2.3-acpi.7 完全
  回退；v2.2.3-acpi.8 重新以 v2.2.3-acpi.6 的 `auto` 为基线，并新增
  `acpi_patch = D3`（只打 rule-a/b D3/断轨靶）与 `acpi_patch = GC6`
  （只打 rule-c `GC6I`）两档消融，供业主单路径对照解锁保留行为。
