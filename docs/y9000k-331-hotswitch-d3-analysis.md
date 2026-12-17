# Y9000K 2022（#331）纯核显热切换与 D3 档分析（2026-12-16）

> 触发：issue #331 最新回复（Luvric0574，2026-12-15）报告 v2 三路 no-op 补丁在混合
> 模式解锁成功后，调用 `LENOVO_GAMEZONE_DATA.SetIGPUModeStatus(mode=1)` 切纯核显
> 被拒/失败；必须先退出解锁并重启回未解锁混合态才能切。业主指示核查 Legion
> Toolkit（LLT）对 82TD/Legion 7 16IAX7 的热切换路径，确认 `acpi_patch = D3`
> 对该机是否可行，以及"进系统那次断电"与"热切换断电"是不是同一条。
>
> 证据：[evidence/y9000k-331-llt-hotswitch-1216](evidence/y9000k-331-llt-hotswitch-1216/README.md)
> （原始 issue 回复、LLT 源码摘录、Y9000K 混合态 ASL 摘录与表 hash、autoscan 输出）。

## 0. 结论先行

1. **LLT 在 82TD 上没有独立的 EC/AML 热切换实现**：它是 WMI 前端。默认
   (`--experimental-gpu-working-mode` 关闭) "Hybrid iGPU-only" 走的就是
   `LENOVO_GAMEZONE_DATA.SetIGPUModeStatus(mode=1)` —— 与报告者直接调用的
   同一条 WMI 方法；不做端口 IO、不直接写 EC RAM、不调用其他 ACPI 方法。
   实验档改走 `LENOVO_OTHER_METHOD.SetFeatureValue(CapabilityID.IGPUMode)` 或
   `Set_Device_Current_Support_Feature`，仍不是 LLT 自有的断电路径。
2. **热切换在 ACPI 里的执行者是 `_EJ0 → PXP._OFF → POFF`（PEG1.POFF）**：
   `WMAA 0x41` 只写 EC RAM 0x53 并调 `HTPL()`；`HTPL()` 在满足条件时置
   `PEGP.CUMA=1` 并 `Notify(PEGP, 0x03)` Eject Request；Windows 随后调
   `ssdt-0c` 的 `PEGP._EJ0`，而 `_EJ0` 调的是 **`PXP._OFF()`**
   （不是直接调 `PEG1.POFF`）。这与 ASUS G614JV 的 `_EJ0` 直接调
   `PEG1.POFF()` 是结构性差异。
3. **因此 `D3` 档（rule-a/b：`PXP._OFF` + `PEG1.POFF`；跳过 rule-c `GC6I`）
   对 Y9000K 的"解锁保持"静态上覆盖已知的 `_OFF`/`POFF` 两条路，但是否足够
   尚未实机消融**：v2 成功轮把 `GC6I` 一起封了，没有 Y9000K 的 D3-only
   数据。Y9000K 上 `NVJT` `_DSM` 的 `JT_FUNC_POWERCONTROL`（GPPC 1/2）仍可
   直接调 `GC6I`；若驱动在混合态调用它，D3 档可能仍回锁。需要一轮
   `v2.2.3-acpi.9` + `acpi_patch = D3` 现场 10s/70s/190s + 睡眠/唤醒对照裁决。
4. **D3 档不会恢复纯核显热切换**（与 v2/all 一样）。热切换链上的 `_EJ0`
   依赖的正是被 D3/all no-op 的 `PXP._OFF`；所以 `D3` 不是"既保解锁又能
   热切换"的折中档。`GC6` 档只封 `GC6I`，则 `PXP._OFF`/`PEG1.POFF` 仍活，
   混合态进 Windows 的 `_OSC`/POFF 回锁路仍在（预期不能保解锁）。
5. **"进系统那次断电"与"热切换"不是同一条完整调用链，但共用末端
   `PEG1.POFF` 硬件序列**：
   - 进系统回锁（v1 只封 `PXP._OFF` 仍回锁所证明的 PXP 无关路径）静态上对应
     DSDT `_SB._OSC`（Windows 早期求值，`HGMD != 3 && MFGM == 0`）→
     305 B `PEGP._OFF` 包装（仅混合模式加载）→ `PEG1.POFF`；另有 DSDT
     `VDOF` 派发 → `PEG1.POFF`，以及运行时 D3 → `PXP._OFF`、驱动 DSM →
     `GC6I`。
   - 热切换 = WMI 0x41 → `HTPL` → Eject Request → `_EJ0` → `PXP._OFF` →
     `POFF`(=`PEG1.POFF`)；它绕不开 `PXP._OFF`，而 `_OSC` 回锁路可以绕开
     `PXP._OFF`。这是"只封 PXP._OFF 的 v1 失败、封了三路的 v2 成功"以及
     "ASUS 剩热切换、Y9000K 不剩"的根因。
6. **对报告者归因的修正**：报告者把热切换失败归给 `PEG1.POFF` 补丁；实际上
   直接堵住 WMI 热切换的是同时被 no-op 的 **`PXP._OFF`**（`_EJ0` 直接调它），
   并且 `HTPL` 第一阶段的 `M239 == 0` 门也依赖 `PXP._OFF` 清 `M239`。因此
   "caller-only 封 `PEGP._OFF`/`VDOF`、保留 `PEG1.POFF`"并不足以恢复热切换；
   还需保留 `_EJ0 → PXP._OFF` 的断电能力，同时禁止 `_PR3`/`_PS3` 走
   `PXP._OFF`，这超出当前整方法 no-op 自动档的表达能力。且真断电成功本身就
   会丢 AON 解锁（与 ASUS 切回读回 `not_unlocked` 同理），需下轮 loader 重放。

## 1. 报告者最新回复（原文存档）

raw：[evidence/y9000k-331-llt-hotswitch-1216/raw/issue-331-latest-reply.txt](evidence/y9000k-331-llt-hotswitch-1216/raw/issue-331-latest-reply.txt)
（GitHub `issuecomment-7746132811`，2026-12-15T18:51:38Z）

要点：

- loader `v2.2.3-acpi.2`，v2 描述符三路（`ssdt-0a PXP._OFF@0x7739`、
  `PEG1.POFF@0x7c02`、`ssdt-0c` 混合变体 `GC6I@0xe00`），混合模式
  `FINAL 2/2` + 10s/70s/190s `UNLOCKED` + `CANARY: intact`。
- 在该状态下通过 Lenovo WMI `LENOVO_GAMEZONE_DATA.SetIGPUModeStatus(mode=1)`
  切纯核显被 EC 拒绝/返回失败；必须删 `tx-acpi-patch.txt`、BootOrder 回
  Windows-first、重启回混合未解锁后，切纯核显才成功。
- 报告者的假设：`PEG1.POFF` 是 305B `PEGP._OFF` 包装与 DSDT `VDOF` 的共同
  出口，no-op 之后纯核显所需断电也没了；并提出 caller-only patch 是否可行。
- 事实核对：该轮是 v2 三路全封；报告者未做过去掉 `GC6I` 或去掉 `PXP._OFF`
  的单路径消融。

## 2. Legion Toolkit 源码：82TD 的热切换到底做什么

源码：`LenovoLegionToolkit-Team/LenovoLegionToolkit`，
commit `ab16eb1b7972eee998cd845a7ca0b2c5c5e67997`（2026-11-19）；摘录见
[raw/llt-hotswitch-excerpts.txt](evidence/y9000k-331-llt-hotswitch-1216/raw/llt-hotswitch-excerpts.txt)。

### 2.1 机型与模式集合

- `Compatibility.cs:129`：`"82TD" → LegionSeries.Legion_7`。
- `Compatibility.cs:557-565`：`SupportsIGPUMode = (WMI LenovoGameZoneData.IsSupportIGPUMode() > 0)`。
- `HybridModeFeature.cs:41-53`：当 `SupportsGSync && SupportsIGPUMode`
  时，LLT 暴露 `On`（混合）、`OnIGPUOnly`（纯核显）、`OnAuto`、`Off`
  （独显直连）。`UMA` 只在 `BiosHybridModeFeature` 探测到 BIOS
  `GraphicsDevice` 选项含 `UMA` 时追加（Windows 侧 BIOS 设置，不是热切换）。
- `HybridModeFeature.cs:264-279`：`OnIGPUOnly` 解包为
  `(GSyncState.Off, IGPUModeState.IGPUOnly)`；`IGPUOnly` 枚举值 = 1
  （`Enums.cs:302-307`: `Default=0, IGPUOnly=1, Auto=2`）。

### 2.2 默认路径就是报告者调用的 GameZone WMI

- `HybridModeFeature.cs:118-147`：`SetStateAsync` 在 `gSync` 处理之后调
  `igpuModeFeature.SetStateAsync(igpuMode)`；finally 里仅在
  `IGPUModeState.Default/Auto/IGPUOnly` 时调用
  `dgpuNotify.NotifyLaterIfNeededAsync()`（5 秒后若未收到通知则按当前
  显示设备可达性补发 `NotifyDGPUStatus`）。
- `IGPUModeFeature.cs:10-22`：**默认**（`ExperimentalGPUWorkingMode == false`）
  只解析 `IGPUModeGamezoneFeature`；只有传了
  `--experimental-gpu-working-mode` 才尝试 `IGPUModeCapabilityFeature`
  （`LENOVO_OTHER_METHOD.GetFeatureValue/SetFeatureValue`，CapabilityID
  `0x00010000`）和 `IGPUModeFeatureFlagsFeature`
  （`Set_Device_Current_Support_Feature`）。
- `IGPUModeGamezoneFeature.cs:6`：绑定
  `WMI.LenovoGameZoneData.GetIGPUModeStatusAsync / SetIGPUModeStatusAsync /
  IsSupportIGPUModeAsync`。
- `WMI.LenovoGameZoneData.cs:85-95`：`SetIGPUModeStatusAsync(int mode)` 调
  `root\WMI` 的 `LENOVO_GAMEZONE_DATA.SetIGPUModeStatus(mode)`。
- `AbstractWmiFeature.cs:49-65`：`SetStateAsync` 只 `await setValue(...)`，
  **不校验** WMI 方法的整型返回值；默认路径也不会抛
  `IGPUModeChangeException`（该异常只在实验档 Capability 检查
  `IGPUModeChangeStatus == 0` 时抛，`IGPUModeCapabilityFeature.cs:42-52`）。
  因此"WMI 被拒/返回失败"应按 WMI 方法返回值或设备是否真正消失判读，不是
  LLT 的默认校验语义。
- `HybridModeFeature.cs:256-262`：`NeedsGraphicsDeviceSwitchAsync` 仅对
  ThinkBook 走 BIOS `GraphicsDevice` 切换；82TD 的纯核显切换全部走上述
  WMI 热路径，不需要 BIOS 变更或重启（LLT 设计如此）。

**结论**：在 82TD 上，LLT 的纯核显/混合切换与报告者自定义工具走的是同一个
WMI 方法 `SetIGPUModeStatus(1/0)`；LLT 没有绕过 ACPI AML 的旁路。

## 3. 热切换的 ACPI/AML 调用链（Y9000K 混合态表集）

表 hash（混合 19 表 dump）：
- DSDT `44504faa…`（478,663 B）
- `ssdt-0a` `60dadda2…`（41,430 B；`PXP._OFF`/`PEG1.POFF` 所在）
- `ssdt-0c` `11a1335e…`（11,704 B；`HTPL` 用到的 `GSTA`/`CUMA/_STA`/`_EJ0`、
  `GC6I`、`NVJT` 所在）
- `ssdt-10` `e9029366…`（305 B；混合模式专属 `PEGP._ON/_OFF` 包装）

### 3.1 WMI 0x41 → HTPL → Eject Request

DSDT `GZFD.WMAA`（`dsdt.dsl:88477-88487`）：

```asl
If ((Arg1 == 0x41))
{
    Local1 = ToInteger (Arg2)
    IGPM = (Local1 & 0x03)
    ^^PC00.LPCB.EC0.HIND = 0x53
    Local0 = ^^PC00.LPCB.EC0.HDAT
    Local0 &= 0xF0
    Local1 = (IGPM | Local0)
    ^^PC00.LPCB.EC0.HDAT = Local1
    Return (HTPL ())
}
```

即 `mode=1`（IGPUOnly）先写 EC RAM 页 0x53 的低两位 `IGPM=1`，然后返回
`HTPL()`。`HTPL()`（`dsdt.dsl:87704-87827`）关键门：

- `GSTA`（`\_SB.GSTA`，初值 One；由 `WMAA 0x42 NotifyDGPUStatus` 改）必须为 1；
- 四个 HPD 均为 0（否则直接返回 0，或仅 M239==0 时发 0xC0）；
- `TBTP < 3` 阶段：`IGPM == One && PXP.M239 == Zero`（或 `IGPM == 2 &&
  PXP.M239 == Zero && EC0.RPWR == Zero`）时，置
  `PEGP.CUMA = One` 并发 `Notify(PEGP, 0x03)` Eject Request，返回 One；
  条件不满足时只递增 `TBTP` 并返回 Zero；
- `TBTP >= 3` 后走备用条件：`IGPM == One && EC0.GPUW <= 0x1A`（或 IGPM==2
  && GPUW<=0x1A && RPWR==0）时同样 `CUMA=One` + Notify 0x03。

`PEGP.CUMA` 同时是 `PEGP._STA` 的门（`ssdt-0c.dsl:174-188`）：`CUMA != 0`
时 `_STA` 返回 0，设备对 OS 不可见。

### 3.2 操作系统 Eject → `_EJ0` → `PXP._OFF`

`ssdt-0c.dsl:1913-1920`：

```asl
Scope (\_SB.PC00.PEG1.PEGP)
{
    Method (_EJ0, 1, NotSerialized)
    {
        \_SB.PC00.PEG1.PXP._OFF ()
        \_SB.PC00.PEG1.PXP.M239 = Zero
        \_SB.GZFD.PLIT = Zero
    }
}
```

`PXP._OFF` 在 `ssdt-0a.dsl:4018-4079`（PEG1 的 PowerResource `PXP`）：

- 正常情况下（`TDGC != One`）：
  `PEGP.LTRE = LREN` → `DL23()` → `POFF()`（同一 Scope 的
  `\_SB.PC00.PEG1.POFF`，`ssdt-0a.dsl:4286-4353`）→ `M239 = Zero` →
  `EC0.VGC6 = One` → 若 `SCLK==0x0A` 清 `PLIT` → `HTPL()`。
- 若 `TDGC == One` 且 `TGPC.GPPC == 1/2`：改调 `\_SB.PC00.GC6I()`，不走
  `POFF()`。
- `PEG1.POFF` 本体是完整的硬件断轨序列：等 `LNRD` → `PIN.ON(RSTG)` 拉
  PERST# → `SPCX(SCLK, Zero)` 关参考时钟 → 在 `GPPR()==One` 时
  `PIN.OFF(PWRG)` 关电源使能 GPIO → 记录 `WOFF`、可选 `SHPO(WAKG,0)`、
  `EHDW()`/`CEMP(0)` 收尾。

**所以纯核显热切换的 AML 主链是**：

```
LLT / 自定义工具
  → LENOVO_GAMEZONE_DATA.SetIGPUModeStatus(mode=1)
  → DSDT GZFD.WMAA(0x41): IGPM=1, EC RAM 0x53, Return(HTPL())
  → HTPL(): 条件满足 → PEGP.CUMA=One, Notify(PEGP, 0x03)
  → Windows ACPI 处理 Eject Request
  → ssdt-0c PEGP._EJ0()
  → ssdt-0a PEG1.PXP._OFF()
       ├─ TDGC==1 且 GPPC=1/2 → GC6I()
       └─ 否则 → DL23(), PEG1.POFF(), M239=Zero, EC0.VGC6=One, ... HTPL()
```

### 3.3 为什么 v2 / D3 补丁下热切换失败

v2 描述符与 D3 档都 no-op 了 `ssdt-0a` 的两处：

- `PXP._OFF`（rule-a，0x7739..0x790c）
- `PEG1.POFF`（rule-b，0x7c02..0x7d12）

后果有两层：

1. **WMI 返回/门控层**：`PXP._OFF` 被 no-op 后不再执行 `M239 = Zero`。
   混合启动时 `PXP._ON` 把 `M239` 置 One；之后 `HTPL` 第一阶段要求
   `M239 == Zero`，因此 `SetIGPUModeStatus(1)` 会先得到 `HTPL() == 0`
   （前三次只累加 `TBTP` 并返回 Zero），表现为"WMI 返回失败/EC 拒绝"。
   只有 `TBTP >= 3` 后且 `EC0.GPUW <= 0x1A` 才可能走备用 Notify。
2. **执行层**：即使 Notify 发出，`_EJ0` 调用的 `PXP._OFF` 已是 no-op，
   不会执行 `POFF()`/`PEG1.POFF()`，`CUMA=One` 只让设备在 OS 视图消失，
   电源轨/参考时钟/PERST# 实际未被切断，不能完成真正纯核显断电。

注意：**直接堵住 `_EJ0` 路径的是 `PXP._OFF`（rule-a）这一处**；即使把
`PEG1.POFF` 恢复原样，只要 `PXP._OFF` 仍是 no-op，`_EJ0` 依然不会走到
`POFF()`，且 `M239` 仍不被清。报告者把原因单独归给 `PEG1.POFF` 不完整。

## 4. "进系统那次断电"与"热切换"的调用图对比

### 4.1 进系统回锁的几条活路（v1 证据约束）

v1 轮：`ssdt-0a` 只 no-op 了 `PXP._OFF`（`GC6I` 描述符因混合表 hash 不同
拒收、`PEG1.POFF` 未封），结果混合模式进了 Windows 后 canary 仍 <10s 清零。
这证明：**存在一条不经过 `PXP._OFF` 的断电路径**。静态表中可归因的候选：

1. **DSDT `_SB._OSC` → 305B `PEGP._OFF` 包装 → `PEG1.POFF`**
   （`dsdt.dsl:31348-31360`）：

   ```asl
   Method (_OSC, 4, Serialized)
   {
       ADBG ("_OSC")
       If ((HGMD != 0x03))
       {
           ADBG (Concatenate ("MFGM=", ToHexString (MFGM)))
           If ((MFGM == Zero))
           {
               ^PC00.PEG1.PEGP._OFF ()
           }
       }
       ...
   }
   ```

   305B 混合专属表 `ssdt-10`（`ssdt-10.dsl:28-45`）的
   `PEGP._OFF` 直接调 `\_SB.PC00.PEG1.POFF()` 并发 Bus Check。Windows
   启动 ACPI 初始化早期会求值平台 `_OSC`，时间点与"交棒后 <10s 回锁"
   吻合；它完全绕过 `PXP._OFF`，恰好解释 v1 失败。
2. **DSDT `VDOF` → `PEG1.POFF`**（`dsdt.dsl:85520-85542`）：
   `VDOF` 是 VMD `_DSM` 的按端口电源派发器，`Case(2)` 的 PEG1 分支调
   `^^PEG1.POFF()`；与 `_OSC` 独立，同样绕过 `PXP._OFF`。
3. **ACPI D3/运行时断电 → `_PR3={PXP}` → `PXP._OFF`**：v1 已封；
   v2/D3 不依赖它。
4. **NVIDIA 驱动 `_DSM` → `NVJT` `JT_FUNC_POWERCONTROL` (GPPC 1/2) →
   `GC6I`**（`ssdt-0c.dsl:598-681`）：独立于上述 ACPI 断轨，需
   `Arg0 == UUID cbeca351-067b-4924-9cbd-b46b00b86f34` 且 `GC6S != 0`。
   这是 v2 相比 D3 多封的唯一路径；现有数据没有 Y9000K 消融证明它在
   混合回锁中是否实际被驱动调用。

### 4.2 路径对照表（Y9000K 混合态）

| 路径 | 入口/调用链 | 靶点/规则 | v1 (PXP only) | v2 (3 edit) | `D3` 档 | `GC6` 档 |
|---|---|---|---|---|---|---|
| Windows 早期 `_OSC` | `_SB._OSC` → 305B `PEGP._OFF` → `PEG1.POFF` | rule-b `POFF` | 活 | 封 | **封** | 活 |
| DSDT `VDOF` | VMD `_DSM` → `VDOF` → `PEG1.POFF` | rule-b `POFF` | 活 | 封 | **封** | 活 |
| ACPI D3/RTD3 | `_PR3`/`_PS3` → `PXP._OFF` → `POFF` 或 `GC6I` | rule-a `PXP._OFF` | 封 | 封 | **封** | 活 |
| 驱动 GC6 DSM | `NVJT` `_DSM` GPPC 1/2 → `GC6I` | rule-c `GC6I` | 活 | 封 | **活** | 封 |
| LLT 热切换 | WMI 0x41 → `HTPL` → Eject → `_EJ0` → `PXP._OFF` → `POFF` | rule-a + rule-b | 封 | 封 | **封** | 活（但 `PXP._OFF`/POFF 未封，不保解锁） |

（"封"=该方法体已被 no-op，该路径不再产生 `POFF`/`GC6I` 的实际硬件动作；
"活"=原厂实现仍在。）

### 4.3 与 ASUS G614JV 的关键差异

- ASUS G614JV（`Opt2Tabl`）：`DEVS(0x00090020, 1)` → `RGPU()` →
  Eject Request → `PEGP._EJ0` **直接调用 `PEG1.POFF()`** 并置 `CUMA=1`；
  不经过被 `all`/`D3` no-op 的 `PXP_._OFF`，也不经过 `GC6I`，所以 ASUS 在
  补丁模式下仍能真断电切纯核显（切回 `not_unlocked` 是完整掉电的预期）。
- Y9000K：`PEGP._EJ0` **调用 `PXP._OFF()`**，再经 `PXP._OFF` 调 `POFF()`
  （= `PEG1.POFF`）。因此 Y9000K 的热切换同时踩到 rule-a（`PXP._OFF`）和
  rule-b（`PEG1.POFF`）；仅保留 `PEG1.POFF` 不够，必须让 `_EJ0` 能走完
  `PXP._OFF`（或改 `_EJ0` 直调 `PEG1.POFF` 并解决 `M239` 门），这已经不是
  "不碰 `PEG1.POFF`"能解决的。

## 5. 对 `acpi_patch = D3` 的裁决与下一步

### 5.1 静态目标：D3 档在 Y9000K 上命中且只命中 rule-a/b

用 `tools/acpi_autoscan.py --corpus .y9000k-acpi-hybrid/acpi --gpu 01:00.0`
（完整输出：[raw/autoscan-y9000k-hybrid.txt](evidence/y9000k-331-llt-hotswitch-1216/raw/autoscan-y9000k-hybrid.txt)）：

```
[y9000k-hybrid] PASS: 3 target(s)
    SSDT/CB-01 _OFF@PR PXP_ body 0x7739..0x790c rule-a pick 6 ev=DL23,GC6I,POFF,SCLK,VGC6
    SSDT/CB-01 POFF body 0x7c02..0x7d12 rule-b pick 6 ev=LNRD,PIN_,PWRG,RSTG,SCLK,SPCO,SPCX
    SSDT/CB-01 GC6I body 0xe00..0xe8a rule-c pick 1 ev=DL23,GC6I,PIN_,RSTG,VGC6
```

与 v2 描述符三靶逐偏移一致。`D3` 档将只编辑 `PXP._OFF` 与 `POFF` 两处，
不编辑 `GC6I`；`all` 档会生成与 v2 相同的三处（在两轮表 hash 钉死时，
`all` 也应能直接替代 pinned 描述符）。

### 5.2 D3 是否保解锁：需要一轮实机消融

- **有利证据**：混合回锁的 PXP 无关静态路径 `_OSC → PEGP._OFF →
  PEG1.POFF` 与 `VDOF → PEG1.POFF` 都在 D3 的 rule-b 靶上；`_PR3`/`_PS3`
  的 `PXP._OFF` 在 rule-a 靶上。若进系统 <10s 的回锁由 `_OSC`/POFF 触发，
  D3 应足以保持；G614JV D3-only 现场 positive 也证明"不封 GC6I 仍可能
  保解锁"（机器相关，不能直接外推）。
- **不利/未决证据**：Y9000K `NVJT` `_DSM` 是真实存在的 NVIDIA GC6 通道。
  v2 成功轮同时封了 `GC6I`，没有做"封 PXP/POFF 但留 GC6I"的消融；若
  nvlddmkm 在混合态调用 `JT_FUNC_POWERCONTROL` (GPPC=1/2)，D3 档可能
  在 70s/190s 或闲置后回锁。`GC6I` 是否足以清掉 AON/解锁取决于 EC/GPIO
  行为，Y9000K 无实测，不能拍板。

**建议现场对照（按现有 loader v2.2.4-place.8，无需新描述符；原建议基线为 v2.2.3-acpi.9）**：

1. **D3 消融轮**：`tx.ini` 写 `acpi_patch = D3`（或 `\tx-acpi-patch.txt`
   只写 `mode d3`，删除 pinned v2 描述符）；loader 日志应显示 2 靶
   （`PXP._OFF` + `POFF`）`FINAL 2/2`，但 `ssdt-0c` 的 `GC6I` 保持原厂。
   进 Windows 混合模式做 `10s / 70s / 190s` ssdiag + 合盖睡眠/唤醒对照。
2. 若 D3 全绿：得到 Y9000K 的 descriptor-free 保解锁路线（同时证明
   `GC6I` 在该机混合回锁中非必需），也确认 D3 档等于"少打 GC6I"的 v2。
   仍需明确：**纯核显热切换仍不可用**（`PXP._OFF` 和 `POFF` 都被封），
   报告者的二选一结论对 D3 同样成立。
3. 若 D3 在 10s/70s/190s 或睡眠唤醒后回锁：则 Y9000K 的驱动侧 `GC6I` 是
   必要条件之一；改用 `acpi_patch = all`（自动 3 靶）或继续用 pinned v2
   描述符。此时"二选一"明确为 Y9000K 模型级约束：混合解锁保持 ⟺
   `PXP._OFF` + `PEG1.POFF`(+`GC6I`) 被封 ⟹ 纯核显真断电不可用。
4. 若确实想同时保留纯核显切换，需要单独立项做 caller-level/行为分流补丁
   （例如改 `_EJ0` 走独立断电路径、处理 `M239`/`HTPL` 门，同时继续封
   `_PR3`/`_OSC` 的断电路径），不属于当前 `scan/patch/all/D3/GC6` 自动档
   能力；且任何一次成功热切换都会物理断电丢失解锁，仍需下次 loader 重放。
   精细手术的分层设计（调用边 no-op、标准电源契约门、守卫/跳板与表注入）见
   [acpi-patch-fine-grained-surgery.md](acpi-patch-fine-grained-surgery.md)。

## 6. 证据与复现

- 原始 issue 最新回复：[raw/issue-331-latest-reply.txt](evidence/y9000k-331-llt-hotswitch-1216/raw/issue-331-latest-reply.txt)
- LLT 源码摘录（commit `ab16eb1b…`）：[raw/llt-hotswitch-excerpts.txt](evidence/y9000k-331-llt-hotswitch-1216/raw/llt-hotswitch-excerpts.txt)
- Y9000K 混合态 ASL 摘录 + 表 hash：[raw/y9000k-hybrid-asl-excerpts.txt](evidence/y9000k-331-llt-hotswitch-1216/raw/y9000k-hybrid-asl-excerpts.txt)
- Autoscan 输出：[raw/autoscan-y9000k-hybrid.txt](evidence/y9000k-331-llt-hotswitch-1216/raw/autoscan-y9000k-hybrid.txt)
- 前置证据与成功轮：[acpi-patch-y9000k-331/README.md](evidence/acpi-patch-y9000k-331/README.md)；
  G614JV 热切换逆向：[asus-gpu-hotswitch-research.md](asus-gpu-hotswitch-research.md)；
  G614JV D3-only positive：[ad107-28e0-d3-only-1215/README.md](evidence/ad107-28e0-d3-only-1215/README.md)。
