# S3 / Thunderbolt / USB4 / eGPU 调研：ACPI patch 还能做什么（2026-12-16）

> 前置：ACPI patch 已有稳定的 scan / patch / all / D3 / GC6 引擎（v2.2.3-acpi.9，
> `all` 即原 `auto` 全靶档）与写前验旧字节、写后读回/校验和/回滚纪律。
> 本文只做**调研与实验设计**：不新增写路径，不改默认行为。所有未来实机写仍需
> 遵循宪法门控、读回唯一判据与完全断电恢复纪律。

## 0. 结论速览

1. **S3 是“ACPI 表内存仍存活、但 loader 不会重放”的特殊窗口**：S4 断电后表从
   flash 重建、loader 可重放；S3 只停 CPU/部分平台供电，已打的内存表补丁会保留，
   因此若掉锁来自可被 ACPI 拦住的 `_PR3`/`_OFF` 路径，S3 有可能被 ACPI patch 直接
   救下；但现有 Z690 #323 现场显示 S3 后 `PMCSR` 前后均 D0、金丝雀 `cleared`、
   PLM 回锁、选择器回冷值，提示断轨可能发生在 ACPI 方法之外的板级/芯片组路径，
   **必须先用“已有 no-op 补丁 + S3”做判别，不能预设 ACPI 能修**。
2. **Thunderbolt/USB4 至少分三类问题，不要混**：
   - **OS CM 隧道拆建回锁**（#54，Windows `Usb4DeviceRouter` / Linux
     `thunderbolt` 模块）：复位发生在驱动绑定/接管，现有可靠解是服务禁用
     （Windows `Start=4`）或 Linux `thunderbolt.host_reset=0`；**ACPI patch 不改
     OS 服务/内核参数，不能直接替代这两条**，但可验证 ACPI `_PR0/_PR3`/TBT
     电源方法是否参与该复位，若参与才有 ACPI 介入点。
   - **固件/legacy CM 主机**（G614JV 的离散 JHL8540 是实测样本）：开机继承 POST
     拓扑，首启保留；热插拔/重插时管理栈重建隧道触发域复位，金丝雀 `cleared`。
     此时掉锁来自 TB 控制器/管理栈的隧道重建，ACPI patch 可能只能改 TB 根口/
     电源资源路径，能否阻止重插复位需要实机 A/B；不能把“首次开机保留”外推到
     热插拔。
   - **eGPU 的另一条回锁源是 RTD3**（D#297 ASM2464PD）：`EnableRuntimePowerManagement=0`
     已实测保持 UNLOCKED；ACPI 侧 `_PR3`/`_DSM` 隐藏是可能替代/补充方向，但与
     CM 隧道拆建是两条线。
3. **另有“USB4/TB 相关引导交接挂死”家族**（#239 / #242 / D#297 / #327 等）：
   与“进系统后回锁”不同；#239 的 ebs-watch 显示 TB-on 时 EBS 扇出尾段
   `NOTIFY→RETURN` 不返回，关 TB 可通过；但 D#297 后续轮表明 OMEN 无 TB 也挂，
   TB 不是家族必要条件，且 v2.1.10→v2.2.1 的 `\usbroot` 回退修复解决了一部分。
   这块应作为 loader/固件交接问题独立跟踪，不能和 ACPI 补丁混为一谈。

## 1. 既有现场矩阵

### 1.1 S3 / S4 / S0ix

| 平台 | 状态 | 现象与判据 | 证据 |
|---|---|---|---|
| Z690 + GA102 `2216`（#323） | S3（`powercfg /a` 仅 S3+S4，无 S0ix） | S3 前 `UNLOCKED` + canary intact；唤醒后 PLM 回 `0xffffff8f`、SS/READOUT 回冷值、canary `0x00000000/0x00000000` cleared；`loader.log` 逐字节未变（S3 不重放 loader）；前后 `PMCSR` 均 D0 | [2216 README](../evidence/2216-z690-323/README.md) §后续 |
| Z790 + GA102 `2204`（#159） | S3 | 解锁后睡眠唤醒性能回 stock、`--reapply` 预期无效；`powercfg /a` S3+S4 only | [community-reports](../community-reports.md) #159 |
| G614JV + AD107 `28e0` | **S4**（当前仅验证 S4，不验证 S3/S0ix） | `powercfg /h off/on` 重建 hiberfile → U 盘 loader 在 resume 前重放解锁 + ACPI patch → 会话恢复后 UNLOCKED、patch 在内；S4 是“全机断电 + loader 重放”，不等同 S3 | [ad107-28e0-hibernate-acpi-1215](../evidence/ad107-28e0-hibernate-acpi-1215/README.md) |
| 神舟 GA104M `249d`（#99） | S0ix（唯一睡眠状态） | 保留/丢失并存：rc3 四轮 S0ix 后 canary intact；旧载具同 boot 内 166 s 保留、39 s 丢失（逐次循环属性，非载具级） | [faq.md#sleep](../faq.md#sleep) |
| ASUS ROG Strix G733PZ（AD104 `27e0`，D#307） | S0ix 约 10 h | 无重放、loader.log 哈希不变，最终 `UNLOCKED` + canary intact；唤醒首探曾读回“锁定”样值，15 s/6 s 后复读恢复，判为驱动重初始化期/部分读陷阱 | [faq.md#sleep](../faq.md#sleep)、[community-reports](../community-reports.md) D#307 |
| G614JV AD107M `28e0`（#9 warm resume） | 休眠恢复入口 | 事务/交接日志全绿、进 Windows 仍 `NOT_UNLOCKED`；候选=导轨被切 / 驱动 devinit 覆盖 / 驱动半熟初始化失败；**未关闭** | [warm-resume-entry](../evidence/warm-resume-entry/report.md)、[open-questions #9](../open-questions.md) |
| Z170-A + TU106（开发机） | S3/S4 | 开发机 S3+S4 可用；VBS/Hyper-V/WSL 打开时 S4 正常；事件里 `vpcivsp` event 40 只在 S3 路径出现，3 s 后回 S0，不是挂死 | [d333-vpcivsp-s4](../evidence/d333-vpcivsp-s4/README.md) |
| D#333 (MSI H610 + GA104 `2487`) | S4 卡死 | `vpcivsp` 的 `m_AssignedDevicesCount > 0` 否决 S1–S4，事件 Kernel-Power 40；与解锁/PLM 无直接关系；候选是 Hyper-V GPU-PV/VPCI 分配或 refcount 泄漏 | [d333-vpcivsp-s4](../evidence/d333-vpcivsp-s4/README.md) |

关键判读纪律：**先区分状态与路径**。S4 必然整机断电，AON 必然丢，靠的是下一次
引导 loader 重放（当前 G614JV 已验证的是这条）；S3 不重放 loader，但平台可能切
dGPU 供电（#159/#323 已实测切）；S0ix 取决于驱动/平台是否把 dGPU 放入 D3cold，
既可能保留也可能逐循环丢失（#99、D#307 两例）。

### 1.2 Thunderbolt 3/4 / USB4 / eGPU

| 类别 | 主机/卡样本 | 开机结果 | 热插拔/重插 | 已知抑制/修法 |
|---|---|---|---|---|
| Windows OS CM（USB4 主机路由器） | #54 桌面 TB4 + AD102 `2684`（ASMedia `1B21:2425`） | 交棒后、POST 后、无驱动 Linux 都金丝雀 intact；OS CM 绑定几秒内拆建整棵下游总线 → 域复位、门回锁 | 抑制态下拔插不回来（Code 45），重启走 loader 后恢复 | `Usb4DeviceRouter Start=4`，`Usb4HostRouter Start=3`（两服务都禁=无隧道）；Linux `thunderbolt.host_reset=0` |
| Windows OS CM（第二/第三主机） | Lenovo 83D4 + Nano X（Intel USB4）+ GA104 `2484`；Dell WD22TB4 + Sonnet + GA102 `3090 Ti` | 同左，抑制后 UNLOCKED，性能可达满血张量 95% 等 | 同左 | 同上；`ssdiag` 0.6.13+ 打印 `USB4:` 两服务 Start |
| 固件/legacy CM（独立 JHL8540） | G614JV + TB3 坞 + GA102 3090 | **首次开机保留**：固件 POST 建好拓扑，Windows 无 USB4 服务，Intel 雷电面板；卡直接枚举并 UNLOCKED | 拔插 TB3 线（坞 ATX 不断电）→ 域复位、PLM 锁回、SS 回厂、canary `cleared` | 暂无；保守建议开机前插好；热插拔失败后需重启 loader |
| USB4 隧道直挂 eGPU | D#297 ASM2464PD + AD103（4070 Ti Super） | 全事务 + RTD3 抑制可 UNLOCKED；但该机另有 pre-EBS/FWBM 挂死家族 | RTD3 是保持解锁的关键变量 | `EnableRuntimePowerManagement=0` 实测 UNLOCKED；引导挂死见下 |
| USB4/TB 相关引导交接挂死 | #239、#242、D#297、#327 等 | 事务全绿但卡在 Exit/EBS/OS loader 前后；#239 TB-on 时 ebs-watch 黄（NOTIFY）无绿（RETURN），TB-off 可过；D#297 后续轮 OMEN 无 TB 也挂，说明 TB 非家族必要条件；v2.2.1 退役 `\usbroot` 回退后部分机器恢复 | — | 换 v2.2.1+；`\tx-ebs-watch.txt` 定位；与 ACPI 补丁分开调查 |

来源：[faq.md 雷电节](../faq.md#thunderbolt)、[issue54 证据](../evidence/issue54-tb4-4090-linux-router-reset/README.md)、
[d297 ACPI 分析](../evidence/d297-usb4-egpu-hang/acpi-analysis.md)、
[d297 D1–D4 轮](../evidence/d297-usb4-egpu-hang/2026-12-03-d1d4/ROUND-DOC.md)、
[issue239 ebs-watch](../evidence/issue239-tb-hang-ebswatch/report.md)。

## 2. G614JV ACPI 表读出的结构（基于 19 表 dump）

> 注意：`docs/evidence/ad107-28e0-hotswitch-acpi-1215/raw` 是从**已启用
> `acpi_patch = auto` 的会话**导出的：DSDT 未打补丁，但 `ssdt6` 的
> `PXP_._OFF` 与 `ssdt17` 的 `GC6I` 已是 `Return(Zero)+Noop`（表 hash 与 auto
> 日志 PASS 一致）。因此下面的 `_OFF`/`GC6I` 原始体需用 stock 表或扫描记录恢复；
> 其余调用图/方法名不受影响。本地反编译工作目录未入库（原始 AML 在 evidence/raw）。

### 2.1 S3 路径

- DSDT 公开声明 `_S0/_S3/_S4/_S5`（`_S3` package `0x05`，`_S4` `0x06`）；
  `_PTS(Arg0)` 调用 `XPTS`、`_SB.TPM.TPTS`、`PC00.MC.NPTS`、`RPTS`、`LPCB.LPTS`；
  `_WAK` 调用 `LPCB.LWAK`、`RWAK`、`MC.NWAK`、`XWAK`。
- `RPTS` 中与 GPU/TB 相关的两处：
  - 若存在 `\_SB.PC00.PEG1.DHDW`，直接调用（CondRefOf 守卫）；
  - 若 `DTFS == 1`，调用 `DTbtSsdt` 的 `TPTS(Arg0)`。
- `DTbtSsdt`（SSDT1）的 `TPTS` 对 TB 根口表 `RPS0/RPT0`、`RPS1/RPT1` 执行
  `TBON/DTSX`（若 `DG2S==1`）后调用 `TBOF`/`DTWE`；`TBOF` 通过 GPIO 拉
  `RSTG` 并切 `PWRG` 电源。`TbtTypeC`（SSDT9）把 Type-C/TB 端口映射到
  `RPxx.PXSX` 下的 `TBDU/XHCI/RHUB`。**这是 TB/Type-C 根口的休眠下电链，
  不是 PEG1 内置 dGPU 的路径。**
- PEG1 侧：
  - `ssdt6` 中 `PEG1` 有 `PXP_` `PowerResource`（`_PR0` 与 `_PR3` 都返回
    `PXP_`）；`_S0W` 在 `RD3C == 0x02` 时返回 `0x04`；`_DSW` 写 `WKEN`。
  - `PXP_._ON` 分支包含 `TDGC==1 && DGCX==3/4` 时走 `GC6O()` 并清 `TDGC/DGCX`，
    否则走 `PON()/L23D()` + 链路等待；原始 `_OFF` 按 scan 记录含
    `GC6I,DL23,POFF`（当前 dump 已是 no-op）。
  - `ssdt17` 的 `PEGP._PS0`：若 `DGPS != 0` 调 `_ON()` 并清 `DGPS`；
    `PEGP._PS3`：仅当 `OPCE == 0x03` 时调用 `_OFF()`、置 `DGPS=One`、`OPCE=2`。
    `OPCE` 默认 `0x02`，由 `PEGP._DSM` 的 `OMPR` 字段可改（`FLCH` 门控）。
    `PEGP._OFF` 调用 `PXP_._OFF()`；`PEGP._EJ0` 直接调 `PEG1.POFF()` 并置
    `CUMA=1`（热切换路径，绕过 `PXP_._OFF`/`GC6I`）。
  - `NVJT` `JT_FUNC_POWERCONTROL` 写 `TDGC/DGCX`，并在 `GPPC` 1/2 时调
    `GC6I()`、3/4 时调 `GC6O()` —— 这是驱动 GC6 请求的 ACPI 入口。
- 由于 `PXP_._OFF` 在 `all/D3` 下已 no-op，S3 若掉锁，要么走 `PEGP._PS3`
  之外的 `DHDW`/`POFF`/EC 路径，要么是 ACPI 之外的板级断轨（Z690 #323 的
  PMCSR 前后 D0 形态提示后者需要重点排查）。**G614JV 本机 S3 尚未实测；
  需先 `powercfg /a` 确认固件是否真的暴露 S3（还是仅 S0ix/S4）。**

### 2.2 Thunderbolt / USB4 路径

- G614JV 的 TB4 是离散 JHL8540（legacy TB 栈，Windows 有 Intel 雷电面板、
  无 USB4 服务）；ACPI 表里的 `DTbtSsdt` `TBON/TBOF/TPTS` 与 `TbtTypeC` 仍描述
  Type-C/TB 根口（RP01/RP05/...）的上下电和休眠钩子。槽内 dGPU `PEG1` 与
  这些 TB 根口分离；外接 eGPU 在 TB 根口下，可能落在 `TPTS/TBOF` 的管辖区。
- D#297 的 Intel iTBT/TCSS 表（`ssdt-0d`）给出另一类结构：
  - `TDM0/TDM1`（TBT DMA controller）、`TRP0..3`（动态 `_ADR` 的 TBT Root Ports，
    带 `D3CX/D3CE`）、`PowerResource TBT0/TBT1`（`_ON`→`TBON`，`_OFF`→`TBOF`）；
  - `PXSX`（隧道下设备）×4 组的 `_PR0/_PR3` 返回 `{D3C, TBT0/TBT1}`；
  - `TG0N`（`TBT0._ON` 链）会做 TDM0/TRP 的 D3Cold exit、必要时 `CNTP` 拓扑
    重连；`SCME` 由 `_OSC` 协商决定 CM 模式分叉；
  - `TDM0._DSM` 管理 TBT DMA remap 表。
  该结构是“隧道下游设备（含 GPU）在 ACPI 电源模型里挂在 TBT 电源资源后面”的
  直接证据；也是 ACPI patch 唯一能触及 TB 电源状态的可能入口。
- 对 OS CM 主机（#54），实测的复位由 `Usb4DeviceRouter`/`thunderbolt` 驱动在
  绑定/接管时执行；**目前没有证据表明该复位经过 ACPI `_PR0/_PR3`/TBT 方法**，
  且 #54 已证明时间线路线（提前服务加载）无效。因此 ACPI patch 不能宣称能替代
  `Usb4DeviceRouter Start=4` / `thunderbolt.host_reset=0`；只能作为“如果复位确实
  走过 ACPI 电源方法”时的候选验证。

## 3. ACPI patch 可探索的具体目标与判据

### 3.1 S3 / S0ix

| 假设 | ACPI 可做 | 判别实验 | 风险/边界 |
|---|---|---|---|
| H-S3-A：S3 前 OS/ACPI 调 `_PR3/_OFF` 断电 | 对 PEG 根口 `PowerResource._OFF`/`PEGP._OFF` 做 `all`/`D3` no-op（已有引擎）；S3 内存表补丁保留 | Z170-A + TU106（已有 auto 金标 `PG00._OFF`）或 G614JV：`acpi_patch=all` 后 S3，唤醒双次 `ssdiag` 比 canary/PLM/SS；检查 `PMCSR`、dGPU 供电/温度 | 若 no-op 让 GPU 在 S3 保持上电，需评估待机功耗/散热；仅台架/实验盘 |
| H-S3-B：PS3/MUX 分支触发 `_OFF` | 已有 `all` 同时盖 `_OFF`/`GC6I`；可针对 `PEGP._PS3` 的 `OPCE==3` 分支做等长常量/条件钉死 | 独显直连/MUX 模式 vs 混合模式各跑 S3；观察 `OPCE`/`DGPS` 或 `_PS3` 是否被调用 | 全局 `OPCE` 语义影响 MUX/显示切换；需最小补丁 + 回滚 |
| H-S3-C：S3 断电在 ACPI 之外（EC/板级/芯片组） | ACPI patch 无效 | 已打 `_OFF` no-op 仍掉锁、PMCSR 前后 D0、loader.log 不变 → 归板级；转 S4 + loader 或 BIOS/驱动旋钮 | Z690 #323 现有形态最接近此项，需 TU106/G614JV 对照确认 |
| H-S3-D：G614JV 实际用 S0ix（Modern Standby）而非 S3 | 现有 `all/D3` 挡 ACPI 可见的 `_OFF`/`GC6I`；S0ix 进入 D3cold 仍可能走平台其他路径 | 先 `powercfg /a`；若仅 S0ix：`all`/`D3`/无补丁三臂，Modern Standby 后双探针 `ssdiag`；区分 S0ix vs S3 | #99/D#307 表明 S0ix 逐循环行为不一；需多次循环与双探针 |
| H-S3-E：TB 根口在 S3 `_PTS` 被 `TPTS/TBOF` 断电，影响 TB eGPU | 对 `DTbtSsdt.TPTS`/`TBOF` 做描述符钉死 no-op（先只读分析） | G614JV + TB 坞/eGPU：S3 前后 canary；对比 TB 开/关、TPTS no-op；检查坞/端口功能 | 可能让 TB 根口保持供电/破坏休眠功耗；高风险，需独立门控 |
| H-S3-F：warm resume #9 是 ACPI 断轨还是驱动 init | 若 `_OFF` no-op 后 Windows 仍丢，则排除 ACPI 断轨；否则 ACPI 可补 | 同 boot `POST-GOP`/`HANDOFF-OUT` 与系统内 `ssdiag` 对照；canary+PLM+SS 三分型 | #9 目前未闭合；不要把 ACPI patch 当唯一解释 |

### 3.2 Thunderbolt / USB4 / eGPU

| 目标 | 做法（先描述符/只读，后门控） | 验证 | 预期/局限 |
|---|---|---|---|
| 隧道下 GPU 的 ACPI 电源依赖 | 读 DSDT/SSDT 找 `PXSX._PR0/_PR3`、`TBT0/TBT1`、`TRP0..3.D3CX/D3CE`、`TG0N`、`DTbtSsdt.TPTS/TBOF`；对 `TBT0/TBT1._OFF` 或 `PXSX._PR3` 做定向 no-op | 固定 eGPU、固定坞、固定主机；`ssdiag` canary/PLM/SS 前后；USB4 路由器服务/隧道是否仍工作；`ebs-watch` 防挂死 | 若 OS CM 的复位不经 ACPI，则不生效；若 `TBT0._OFF` 是 D3cold 断电路径，可能替代部分 RTD3 抑制；禁用 TB 电源管理可能带来功耗/坞功能副作用 |
| G614JV legacy TB 热插拔 | 先记录当前 `DTbtSsdt`/`TbtTypeC`；可试 `TPTS`/`TBOF`/TB 根口 `_OFF` 钉死，观察拔插是否仍 domain reset | 拔插前后金丝雀/PLM/SS；Intel 雷电面板/坞 USB/GPU 枚举；`ssdiag` `USB4:` | 若重置由离散 TB 控制器/legacy 栈直接执行，ACPI 无效；不能承诺热插拔保解锁 |
| eGPU RTD3 回锁（D#297 类） | 现有主力：`EnableRuntimePowerManagement=0`；实验：隐藏/禁用上游根口 `_PR3`、改 `_DSM` D3cold 准入；需要 GPU 锚定适配（隧道下 GPU 可能无 `_ADR` 强锚，`all` 档可能拒绝写，需 pinned descriptor） | 同机同坞：键开/关 × ACPI patch 开/关；UNLOCKED 稳定性、空闲功耗、坞拔插 | ACPI patch 可能提供免 Windows 注册表键的替代；但必须处理扫描锚定和风险 |
| OS CM 开机拆建（#54 类） | 不优先用 ACPI 解决；保留 `Usb4DeviceRouter Start=4` / `thunderbolt.host_reset=0` 作为对照；如需验证 ACPI 参与，可 dump `_PR0/_PR3`/TBT 表并做单变量 patch + 服务保持开启 | 以 `pci_bus ... is released`/canary 为判据；注意保持开服务时可能整机无隧道/挂死 | 预期最多能减少 ACPI 侧电源断轨，不能阻止 OS CM 内部路由器 reset；不要把 “ACPI patch + 服务禁用” 的共存结果归因于 ACPI |
| 引导交接挂死家族 | 用 v2.2.1+，先 `\tx-ebs-watch.txt` + TB on/off A/B；有 ACPI dump 的机器（#239/#242/D#297）检查 `TG0N/CNTP/PXSX._PR0` 同款结构之后再做 patch 假设 | ebs-watch 黄/绿行、loader 末行、系统能否进桌面；避免同会话重试 | 当前证据（D#297 后续轮）显示 TB 非家族必要条件；ACPI patch 不是首选，先修/隔离 loader/固件交接 |

### 3.3 不建议/暂不做的

- 不要为了让 eGPU 保留而禁用整个雷电控制器/BIOS 雷电选项再当作 ACPI 成果；
  这会丢失坞/USB/隧道功能，且与 ACPI patch 不是同一变量。
- 不要在没有 stock 表基线时把 `_OFF`/`GC6I` 的 no-op dump 当作原始固件逻辑
  来分析；G614JV 当前 19 表 dump 已被 auto patch 改过。
- 不要把 S4 断电后重新枚举/Loader 重放与 S3 内存表存活混谈；S4 的 AON 必然
  丢失。
- 不要把 `vpcivsp` event 40 / 引导交接挂死归因于解锁或 ACPI 断轨；它们是
  独立的 Windows VSP / 固件交接问题。

## 4. 建议的下一步（按顺序）

### Step 0：只读勘查（无任何写，先拿数据）

1. **G614JV**
   - 管理员 `powercfg /a`：确认可用状态是 S0ix 还是 S3/S4；记录
     `powercfg /sleepstudy`（若支持）或 `powercfg /requests`。
   - `ssdiag` 记录解锁态基线（`FEAT_PLM/SS0/SS1/READOUT/canary`、`POWER:` 卡与
     根口 D 态、`USB4:` 两服务 Start）；确认当前 ACPI patch 档位（`all`/`D3`）
     和盘上 `loader.log` 哈希。
   - 导出 **stock/无补丁或 scan-only 会话**的 ACPI dump（当前 19 表 dump 的
     `ssdt6` 已被 auto patch 改过，DSDT 未改）；保存 `acpi-summary` 与表 hash。
   - 核查 `_PTS/_WAK`、`PEG1.PXP_`、`PEGP._PS0/_PS3/_OFF`、`DTbtSsdt.TPTS/TBOF/TBON`、
     `TbtTypeC`；确认 `powercfg /a` 是否真的会走 DSDT `_S3`。
2. **TU106 台架（Z170-A）**
   - 已有 auto 金标目标 `PG00._OFF`；做一次只读 `powercfg /a` 与 ACPI dump 对照，
     记录 S3 是否可用、设备电源和 `ssdiag` 基线。
3. **TB/USB4 主机（#54 / D#297 类）**
   - `ssdiag` 的 `USB4:` 行、服务 Start、dGPU 是否在 TB 隧道下、ACPI dump 中是否有
     `PXSX._PR0/_PR3`/`TBT0/TBT1`/`TRP`/`TG0N`；把“OS CM / firmware CM / 隧道
     eGPU”分类固定下来，不把不同类实验混在一个结论里。

### Step 1：S3/S0ix 现场判别（小步、可回滚）

1. **TU106 台架先验**：用现有 ACPI 引擎（`acpi_patch = all` 或描述符钉
   `PG00._OFF`）后进入 S3，唤醒后双探针 `ssdiag` + `loader.log` 哈希（应不变，
   证明未重放）。判据：
   - `UNLOCKED`/canary intact/PLM open：说明 `_OFF` no-op 足以阻断 S3 断轨；
   - canary cleared + PLM closed：说明 S3 断轨在 ACPI 可见 `_OFF` 之外或 OS 走了
     其他 D3 路径，记录 `PMCSR`/根口状态；
   - 注意记录 S3 期间平台功耗/温度，不要把保持 dGPU 上电当日常配置。
2. **G614JV**：先确认 `powercfg /a`；若是 S0ix，用 `all` 与 `D3`（以及无 patch
   对照）各多轮 Modern Standby，唤醒后按 D#307 经验做**两次间隔读数**，记录
   `loader.log` sha256、canary/PLM/SS/READOUT；若是 S3，同样做 S3 并比较 patch
   前后。D3 已有 positive 现场，下一步是区分“S0ix 下到底是 D3 断轨还是其他”。
3. **warm resume #9**：若在 G614JV/AD107M 复现，先补同 boot 的 `POST-GOP` 与
   系统内 `ssdiag` 配对（canary/PLM/SS），不要在同一会话重试；确认是 ACPI
   断轨再决定是否扩展 patch。

### Step 2：TB/USB4/eGPU 判别（先只读，后单变量）

1. **A（OS CM 开机回锁，#54 类）**：保留 `Usb4DeviceRouter Start=4` /
   `thunderbolt.host_reset=0` 作为基线；另做一次“服务保持开启 + 仅 ACPI patch”
   的单变量实验（若愿意承担挂死/需重启），仅用于判断 ACPI 电源方法是否参与
   复位；若无改善，明确写入文档：ACPI patch 不替代 OS CM 抑制。
2. **B（D#297 隧道 eGPU RTD3）**：先验证 `EnableRuntimePowerManagement=0` 基线，
   再试描述符钉死上游根口 `_PR3`/`_DSM`（若有明确 ACPI 方法）与无键对照；
   同时记录 GPU 是否被 `all` 档强锚拒绝（隧道下 `_ADR` 可能不匹配），若拒绝则
   走 pinned descriptor。
3. **C（G614JV legacy TB / S3 睡醒）**：记录 TB 坞/eGPU 在 S3/S0ix 唤醒后的
   canary/PLM/SS 与坞 USB 功能；再试 `TPTS/TBOF`/TB 根口 `_OFF` 的最小描述符
   no-op，确认是否与 TB 根口断电有关。此项高风险（可能破坏坞/休眠功耗），
   只在用户确认的台架轮做，必须保留原表 hash 与回滚路径。
4. **D（引导交接挂死家族）**：先确保 v2.2.1+，用 ebs-watch 与 TB on/off 做
   阶段定位；与 ACPI patch 的“回锁”实验分开归档，不混用变量。

### Step 3：若 S3/ TB 方向出现正结果，再考虑工程化

- 给 scan 报告增加**只读睡眠/雷电拓扑段**：`_S3/_S4` 声明、`_PTS/_WAK` 钩子、
  `PEG1` 的 `_PR0/_PR3/_S0W/_PS3`、`DTbtSsdt` 的 `TPTS/TBOF/TBON`、
  `TBT0/TBT1` / `TRP` / `PXSX._PR0/_PR3` 等，以及隧道下 GPU 是否满足强锚；
  目的只是让现场一眼看出“有哪些 ACPI 断电/复位路径”，不在报告阶段写表。
- 若确认 ACPI 电源方法与 S3/TB 回锁有因果关系，再考虑加“最小等长分支/常量
  patch”描述符或新档位；仍保持每引导重放、失败回滚、读回唯一判据。

## 5. 需要补的现场证据（缺口清单）

1. G614JV 的 `powercfg /a` 实测输出（S3 vs S0ix）与一次未打补丁的完整 ACPI dump；
2. G614JV S3/S0ix 睡眠前后的 `ssdiag`（含 canary/PLM/SS/READOUT、`POWER:`、
   `USB4:`）与 loader.log 哈希不变证明；
3. TU106 台架 `PG00._OFF` no-op 后的 S3 判别（是否存在 ACPI 可拦截断轨）；
4. TB4/USB4 主机（#54、D#297）的 Windows 服务状态与 ACPI dump 对照：
   `Usb4DeviceRouter Start`、`PXSX._PR0/_PR3`、`TBT0/TBT1`、`TRP/TG0N`；
5. G614JV legacy TB 热插拔 / 坞休眠前后的 canary 读数与 `DTbtSsdt` 路径关联；
6. #239/#242 ACPI dump 以确认是否确实存在同款 `PXSX._PR0→TBT0/TG0N` 结构
   （D#297 旧假设的剩余判别点）。
