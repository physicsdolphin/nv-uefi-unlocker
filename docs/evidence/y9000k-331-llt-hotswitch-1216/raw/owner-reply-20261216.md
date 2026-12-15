@Luvric0574 感谢这份非常清楚的报告。我们把 Legion Toolkit（LLT）源码和混合态 ACPI 重新对齐后，逐条回复。

## 1. 为什么 v2 三路补丁下切纯核显失败

- **LLT 在 82TD 上没有独立 EC/AML 旁路**：默认（未传 `--experimental-gpu-working-mode`）的 Hybrid iGPU-only 就是调用 `LENOVO_GAMEZONE_DATA.SetIGPUModeStatus(mode=1)`，与你的 WMI 调用是同一条路径；实验档才改走 `LENOVO_OTHER_METHOD.SetFeatureValue`，仍不是独立断电路径。
- **ACPI 链**：`GZFD.WMAA 0x41` → 写 EC RAM 0x53 的 `IGPM` → `HTPL()` → 条件满足时 `Notify(PEGP, 0x03)` Eject Request → Windows 调 `ssdt-0c` 的 `PEGP._EJ0` → `\_SB.PC00.PEG1.PXP._OFF()` → `DL23()` + `POFF()`（即 `PEG1.POFF`）。
- **关键差异**：Y9000K 的 `_EJ0` 调的是 `PXP._OFF()`；ASUS G614JV 的 `_EJ0` 是直接调 `PEG1.POFF()`。所以 v2 封 `PXP._OFF` + `PEG1.POFF` 后，Y9000K 热切换同时被 `_EJ0` 必经的 `PXP._OFF` 堵死；ASUS 因为绕开 `PXP_._OFF` 所以热切换还活着。
- **还有 `M239` 门控**：`PXP._OFF` 被 no-op 后不再执行 `M239 = Zero`；而 `HTPL` 第一阶段要求 `IGPM == 1 && PXP.M239 == Zero` 才会发 Eject Request。因此 `SetIGPUModeStatus(1)` 会先得到 `HTPL() = 0`（前三次只累加 `TBTP` 并返回 Zero），表现为“EC 拒绝/返回失败”。即使后面走到 Notify，`_EJ0` 里的 `PXP._OFF()` 已是 no-op，也不会真正切 `POFF`，`CUMA=One` 只让设备从 OS 视图消失。
- **因此你提的 caller-only 方案不够**：只封 305B `PEGP._OFF` 包装和 DSDT `VDOF`、保留 `PEG1.POFF`，`_EJ0` 仍会进入已 no-op 的 `PXP._OFF`，`M239` 门也仍然坏；而如果把 `PXP._OFF` 恢复原厂，运行时 D3/`_PR3` 的 ambient 断电路径又活了。

## 2. 进系统那次断电和热切换是不是同一条

**不是同一条完整调用链，但共用末端 `PEG1.POFF` 硬件序列**：

- 进系统回锁的 PXP 无关路径：DSDT `_SB._OSC`（Windows 启动早期求值，`HGMD != 3 && MFGM == 0`）→ 305B 混合专属表 `PEGP._OFF` 包装 → `PEG1.POFF`；另有 DSDT `VDOF` → `PEG1.POFF`，运行时 D3 → `PXP._OFF`，以及驱动 `NVJT` `_DSM` → `GC6I`。这正是 v1 只封 `PXP._OFF` 仍回锁的原因。
- 热切换：`WMAA 0x41` → `HTPL` → Eject Request → `_EJ0` → `PXP._OFF` → `PEG1.POFF`。它绕不开 `PXP._OFF`，而 `_OSC` 路可以绕过 `PXP._OFF`。

## 3. 当前结论：对 Y9000K 是模型级约束吗

在现有 `scan/patch/all/D3/GC6` 自动档下，**是**（针对 82TD / K1CN48WW / 这两轮混合表集）：

- 混合模式保解锁需要封 ambient 断轨路径；
- 纯核显真断电需要 `_EJ0 → PXP._OFF → PEG1.POFF` 完整执行；
- 当前整方法 no-op 表达不了“只拦前者、保留后者”，所以 `all` 和 `D3` 都会让纯核显热切换失败；`GC6` 只封 `GC6I`，保解锁路径仍在；
- 目前切纯核显仍需先退出解锁（删 `tx-acpi-patch.txt`、BootOrder 回 Windows-first、重启）再切。我们已把这条二选一约束写进文档，避免后来人误以为可兼得。

## 4. 更精细、更普适的手术有没有希望

有希望，但统一的是**框架/策略层**，不是另一个固定字节补丁。我们已记录分层设计（[y9000k-331-hotswitch-d3-analysis.md](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/docs/y9000k-331-hotswitch-d3-analysis.md)、[acpi-patch-fine-grained-surgery.md](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/docs/acpi-patch-fine-grained-surgery.md)）：

1. **S0 只读调用图 scan**：扩展分类器，构建 AML 调用图，把每个断轨靶的 caller 分为 ambient（`_OSC`/`_PR3`/`_PS3`/`VDOF`/`_DSM`/`_PTS`/`_WAK`）与 explicit（`_EJ0`/WMI eject），报告 explicit 路径是否穿过断轨靶。零写入，可先自动预警“这台机器可能冲突”。
2. **L1 调用边手术**：不把 `PXP._OFF`/`POFF` 整段 no-op，而是只把 ambient 调用语句（如 `_OSC` 里的 `PEGP._OFF()`、`VDOF` 里的 `PEG1.POFF()`、驱动 GC6 触发）在调用点等长替换为 NoOp，保留原断轨方法给 `_EJ0` 用。可复用现有整表 hash/先验后写/读回/回滚框架；需要真正的 AML TermList 解析（参数个数、语句边界、嵌套条件），歧义 fail-closed。仍要单独处理 ACPI 核心直接调 PowerResource `_OFF` 和 `M239`/`HTPL` 状态门。
3. **L1.5 标准 ACPI 电源契约门**：改 `_PR3`/`_PS3`/`_S0W` 或 `_DSM` 的 GC6 能力位，让 OS/驱动不自动发起 D3/GC6，而不拆断轨执行体；会改变 OS 电源管理契约，必须逐机消融，且单独用盖不住 `_OSC → PEGP._OFF`。
4. **L2/L3 守卫/跳板**：同长约束下在方法体前加条件需要注入小 SSDT + 原地跳板（helper 放在原方法同 scope，内嵌原方法体并前置守卫）；可用 allow-token（`_EJ0` 执行期间置许可，断轨原语查许可放行）或厂商模式位（如 `IGPM`）做门。机制上可跨 OEM，但要处理 SSDT 注入、XSDT/RSDP、AML 无 try/finally 的清理、重入等，属于新写面/新风险，需单独立项并在 sim/OVMF 全绿后再上真机。
5. **边界**：不走 `_EJ0` 的 OEM 热切换（WMI/SMI 直接写 EC、BIOS 重启换模式）、EC 自主断轨、模式变量语义都无法靠统一模板覆盖；而且真断电成功本身必然丢 AON 解锁，精细手术最多保证热切换动作能执行，切回仍需下次 loader 重放解锁。

## 5. 后续 auto 遇到“PEG1.POFF 同时服务纯核显”的机型会怎么处理

- 短期：scan 报告标出“explicit 路径穿过断轨靶”的冲突；自动写档不静默破坏热切换，保留 `all/D3` 作为保解锁安全基线，并明确提示二选一。
- 中期按上面的 S0→L1→L1.5 逐步消融，再评估是否需要 L2/L3 的跳板守卫。

## 6. 顺带一个消融建议（等你方便时）

主线 `v2.2.3-acpi.9` 已移除旧 `auto` 档，支持描述符-free 的 `acpi_patch = all | D3 | GC6`。对你这台混合态 dump，自动扫描得到的 3 靶与 v2 描述符同偏移：`PXP._OFF`、`POFF`、`GC6I`。

- 想确认 `GC6I` 是否真的是混合回锁必需，可等下一版发布后跑一轮 `acpi_patch = D3`（只打 `PXP._OFF`+`POFF`，留 `GC6I` 原厂）做 10s/70s/190s + 睡眠/唤醒：全绿说明 `GC6I` 非必需；若回锁则用 `acpi_patch = all`（自动三靶，等价 v2）。两种档位下纯核显热切换都仍不可用。
