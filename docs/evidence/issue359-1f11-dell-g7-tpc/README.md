# Issue #359 — Dell G7 7790 / RTX 2060 Mobile（TU106 `1f11`）：v2.3.0-rc5 EFI `tpc_unlock` 15→17 TPC / 30→34 SM + 8 GiB BAR1

来源：[issue #359](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/359)（2026-12-25 报，报告者 `gggltt`）
归档日期：2026-12-26

## 结论先行

- 官方 **v2.3.0-rc5** 在 Dell G7 7790 的 **RTX 2060 Mobile（TU106 `10de:1f11`，6 GiB）** 上完成 EFI 事务并交棒同一块盘的既有 Windows 10；EFI topology read-back 报 **active TPCs 15→17、SMs 30→34**，同 boot 的 Windows `ssdiag 0.9.0` 报 **17 TPC / 34 SM**、BAR1 **8192 MiB**、`VERDICT: UNLOCKED`，`nvidia-smi -q` BAR1 8192 MiB，Windows 设备状态 `OK` / `ConfigManagerErrorCode = 0`。
- 这是本仓归档的 **首个 `10de:1f11` EFI/TX 路径 `tpc_unlock` 现场报告**（[#342](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/342) 的 30→36 SM 是 Windows 宿主工具移植路径）。`1f11` 标称 15 TPC / 30 SM，TU106 满 die 18 TPC / 36 SM；本次 EFI 读回回收 **2 TPC / 4 SM**，仍留 1 TPC / 2 SM 缺口。**业主判读（2026-12-26）：缺口构成是两个健康 `[OFF]` + 一个 `[DEF]`**——`all-off` 回收了两个健康 OFF，`[DEF]` 按设计保护保留，所以 15→17 TPC / 30→34 SM；这不是“可回收却未回收”。
- 公开附件是报告者**脱敏副本**（保留原行号与顺序，敏感值替换为 `[REDACTED: ...]`，部分行改写为 `[Public read-back summary]`），不含完整寄存器值、逐 GPC TPC 矩阵与 `tx.ini`；因此具体位图不能从公开件直接复核（上述 2 OFF + 1 DEF 是按回收计数与 `all-off` 语义的判读；若有未脱敏 `ssdiag` 矩阵可作最终逐位核对）。对照 #342 的同 ID 样本为 `OPT/STATUS 1/1/1`、`DEFECTIVE=0`、`DISABLE_CP=0`（三处均为健康 OFF），Windows 宿主路径可达 18 TPC / 36 SM；本条因有一个 DEF，17 TPC / 34 SM 是 `all-off` 的正确上限。
- 报告正文称运行期还执行了 `SSDT/OptTabl` 的 ACPI 补丁读回：**FINAL 1/1，two edits**；脱敏日志仅保留 `Runtime SSDT/OptTabl read-back: PASS` 与 `ACPI runtime read-back: FINAL 1/1`，被改方法名、档位与两处编辑内容不可见。**平台代际判读（2026-12-26）：Dell G7 7790 为 i7-8750H（2018/2019）移动平台且同机枚举 UHD 630，大概率没有独显直连/MUX，属混合输出；因此 `SSDT/OptTabl` ACPI 补丁很可能也承担了阻断混合模式断电/回锁路径、保住解锁的作用**（报告同时设置 `EnableRuntimePowerManagement=0`，两者贡献未拆开，具体被改方法名不可见）。
- 报告表单的性能对比为空；尚无锁定态基线、性能 A/B、S3/S4 睡眠恢复、热重启或长稳数据。已回复欢迎补性能对比，并建议若需隔离 TPC 与速率解锁的各自贡献，可在同一速率解锁态下做 `tpc_unlock` on/off 对照。**S3 风险提示**：该机 stock BAR1 cap top 仅 256 MiB（BIOS 1.11.1 为 2019 年固件），8 GiB BAR1 来自 loader 的易失 XVE/ReBAR 覆盖而非原生大 BAR；S3 恢复不经过 UEFI/loader，可能导致 BAR 恢复挂死（详见下文补充判读）。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `gggltt` |
| 机器 | Dell G7 7790，board `0T3CD6`，BIOS `1.11.1`（2019-11-11），UEFI 启动 |
| CPU / RAM | Intel Core i7-8750H（6C/12T，2.20 GHz 基频）；32580 MiB 物理内存（2×16 GiB @ 2667 MT/s） |
| iGPU | Intel UHD Graphics 630（`8086:3e9b`），与 dGPU 同时枚举；具体显示输出模式未报 |
| GPU | NVIDIA GeForce RTX 2060 Mobile（TU106），6 GiB VRAM，`10de:1f11`，SUBSYS `08ec1028`，BDF `01:00.0`，REV A1，VBIOS `90.06.2d.00.bd` |
| OS / 驱动 | Windows 10 22H2 `19045.7943`；NVIDIA `32.0.16.2147`（621.47，2026-11-28）；`EnableGpuFirmware` 未设 → **legacy CPU-RM 模式**；`nvidia-smi` 报 GSP firmware `N/A` |
| 平台设置 | Secure Boot **OFF**；HVCI runtime clear；VBS status unverified（注册表值缺失）；SDEV table absent |
| 电源策略 | `EnableRuntimePowerManagement = 0`（RTD3 suppressed）；power mapping `S0→D0, S3→D3, S4→D3, S5→D3`，caps `0x0000001b`；系统内 GPU 与根口 `00:01.0` 均在 D0 |
| 工具 | 官方 **v2.3.0-rc5**；系统内 `ssdiag 0.9.0`（inventory `v0.9.0`） |
| 进入方式 | 从 U 盘/一次性引导进入 v2.3.0-rc5 EFI，链回既有 Windows 安装；未报告常驻引导项 |

## EFI 结果（公开 `loader.log` 保留行）

公开日志共 790 行，banner 为 `nv-uefi-unlocker v2.3.0-rc5`；保留的 `PLATFORM-*` 资源结果与公共摘要如下（逐行细节不可见处按脱敏件记录）：

- 启动/平台：`VRAM: 6144 MiB. Requested and selected BAR1 aperture: 8192 MiB.`；`PLATFORM-ROOTBRIDGE` 检出 32 位与 64 位内存窗口（含 prefetchable 范围）；`PLATFORM-WINDOW` 报 `GPU 0000:01:00.0 bus 1` 目标 BAR1 窗口；`PLATFORM-FIT`：`requested select 13 advertise 7 -> static select 13 advertise 7 aperture 8192 MiB`，静态窗口 `fits=false limit=WindowTooSmall`，但 `PLATFORM-FIT-OS` 按 EFI 可见 host aperture 评估 `fits=true enforceable=true limit=None place_base=Some(420906795008)`（`0x6200000000`）；随后 EFI 选中并读回 8192 MiB（具体重放置/扩容阶段在公开脱敏件中不可见，Windows 内 OS 最终把 BAR1 放到 `0x7c00000000`）。
- BAR1：`Selected BAR1 size: 8192 MiB.`，`BAR1 read-back: OK.`
- **Turing TPC 解锁**：`EFI topology read-back: active TPCs 15 to 17, SMs 30 to 34.`（报告正文同此；即 2 个 TPC / 4 个 SM 的 EFI 读回增量）。
- ACPI 补丁：`Runtime SSDT/OptTabl read-back: PASS.`，`ACPI runtime read-back: FINAL 1/1.`；报告正文称 `SSDT/OptTabl` 有两处编辑（two edits recorded），但脱敏日志未保留方法名/偏移。
- 交棒：`Windows Boot Manager selected.`；`EFI reached the Windows boot image handoff. The subsequent Windows diagnostics are in ssdiag.txt.`；`HANDOFF-PCI` 段保留 `1f1110de` 与子系统 `1028:08ec`、PCIe cap `lnkcap=0x454d03`/`lnksta=0x1083` 等基础枚举结果，最终 VGA/bridge 状态记录到 `HANDOFF-VGA-FINAL`。

> **关于 `tpc_unlock` 模式**：公开日志未保留 `tx.ini` 或逐 GPC TPC 矩阵，报告正文只给出 EFI topology 前后计数；从 15→17 TPC 可确认 EFI 路径回收了 2 个 TPC。按业主判读，缺口构成为 **2 个健康 `[OFF]` 已回收 + 1 个 `[DEF]` 被 `all-off` 保留**；具体 `tx.ini` 写法（`tpc_unlock = all-off` 或显式列表）与逐 GPC 位图未在公开件中直接显示。

## 系统内读回（`ssdiag 0.9.0` 公开副本）

- 身份/平台：`Dell Inc. G7 7790`，BIOS `1.11.1`，Windows 10 22H2 `19045.7943`，`GPU 1: NVIDIA GeForce RTX 2060`，`GPU 1 PCI: 10de:1f11 SUBSYS 08EC1028 BDF 01:00.0`，family `tu10x`，VBIOS `90.06.2d.00.bd`，driver `32.0.16.2147 (621.47)`，`EnableGpuFirmware unset (LEGACY mode)`。
- 电源：`EnableRuntimePowerManagement = 0 (suppressed)`；card PMCSR D0；root port `00:01.0` PMCSR D0；`S3→D3, S4→D3, S5→D3`。
- BAR1 / ReBAR：
  - config-space ReBAR cap @`0x0bb0`，3 个 resizable BAR；BAR0 `16 MiB (size_idx 4)`，BAR3 `32 MiB (size_idx 5)`；
  - BAR1 supported `[256M/128M/64M]`，**current 8192 MiB (size_idx 13)**；stock cap top 256 MiB (size_idx 8)；
  - 资源范围含 `7c00000000-7dffffffff (8192 MiB)`；`PLATFORM-WINDOW`：BAR1 base `0x7c00000000`，live aperture 8192 MiB (size_idx 13)，stock cap top 256 MiB；
  - `PLATFORM-REBAR`：usable FB `6144 MiB`（`LOCAL_MEMORY_RANGE 0x00000307`），`needs_rebar=no`（live BAR1 8192 MiB vs usable FB 6144 MiB；target pair 13/7 = 8192 MiB）；
  - `PLATFORM-FIT`：base factor `0x400000000` → ceiling 8192 MiB，`fits=true manageable=true limit=None`；公共摘要：`ReBAR read-back: BAR1 = 8192 MiB (PASS)`。
- TPC/SM：公共摘要 `The diagnostic topology reports 17 TPCs and 34 SMs.`（与 EFI topology read-back 的 17/34 互证）。
- 解锁裁决：公共摘要 `VERDICT: UNLOCKED.`；报告正文另述 `nvidia-smi -q` 报 BAR1 Total 8192 MiB，`Win32_VideoController` Status OK / ConfigManagerErrorCode 0。
- 其他观测：link `LnkCap max Gen3 x16 | LnkSta Gen1 x8 (downgraded)`；`XVE-RESET (config 0x700) = 0x00020ffe bit17=1 (coupling bit set)`；`PSTRAPS: BAR1 index 0 = 64MiB BAR0 = 16MiB BAR3 = 2xBAR0 override_en = 0 LTC/FBP(PTOP 0x22450) = 2`。这些是平台/链路观察，报告未将其与解锁结果关联。

## 解读与边界

1. **TPC 收益已由两路读回互证**：EFI 侧 `active TPCs 15 to 17, SMs 30 to 34`，Windows 侧 `ssdiag 0.9.0` 公共摘要 `17 TPCs and 34 SMs`；这满足“写后读回”的项目判据，而不仅是事务返回成功。`VERDICT: UNLOCKED` 同时表明速率解锁/FEAT 路径在 Windows 中存活，但 TPC 计数与速率判定是不同层，不能互相替代。
2. **为何是 17 而不是 18 TPC**：TU106 满 die 为 18 TPC / 36 SM，`1f11` 标称 15 TPC / 30 SM（缺 3 TPC）。本次 EFI 读回回收了其中 2 个；**业主判读缺口构成为 2 个健康 `[OFF]` + 1 个 `[DEF]`**——`all-off` 只回收 `DEF=CP=0` 的健康 OFF，回收 2 个即到 17 TPC / 34 SM，剩余 DEF 按设计保留。公开 ssdiag 脱敏了逐 GPC TPC 矩阵，上述具体位图不能从公开件直接复核（未脱敏矩阵可补证）。#342 的同 ID 样本 `OPT/STATUS 1/1/1`、`DEF=CP=0`（三处均为健康 OFF），Windows 宿主工具达成 18 TPC / 36 SM；因此 18 TPC 取决于熔丝里是否有 DEF，本条 17 TPC 是存在一个 DEF 时的正确结果，不是回收失败。
3. **ACPI 两处编辑**：报告正文给出 `SSDT/OptTabl` FINAL 1/1 与 two edits；公开日志确认该表读回 PASS，但没有方法名/偏移/`tx.ini` 档位。结合平台代际（8750H、UHD 630 同时枚举、大概率无独显直连）与 `OptTabl` 常见于 Optimus/混合形态，**该补丁应也解决了混合模式解锁保留问题**：混合模式下 dGPU 断电路径由平台 AML 控制，阻断它可避免解锁/AON 状态被洗掉；报告同时设置 `EnableRuntimePowerManagement=0`（RTD3 suppressed），两者都指向混合保留，但无单变量 A/B 可拆分贡献。具体被改方法名不可见，本条不把它计入 TPC 解锁的证明链，也不声称两者的因果关系。
4. **证据为脱敏公开件**：两份附件保留原行号和顺序，但大量关键寄存器值、TPC 矩阵、完整事务阶段细节被替换为 `[REDACTED: ...]` 或 `[Public read-back summary]`；不能从本目录复核 `payload` hash、`FEAT_PLM`/SS/READOUT 具体值或逐位 `STATUS_OPT_TPC_GPC`/`DEFECTIVE` 矩阵（2 OFF + 1 DEF 为按回收计数与 `all-off` 语义的业主判读）。原报告称未脱敏版本含本地标识符与底层固件实现细节，故公开件是当前可归档边界。
5. **未测项**：无锁定态基线 `ssdiag`（只有解锁后一次），无性能对比（报告表单为 `-`），无 S3/S4 睡眠/休眠恢复、热重启持久性、长稳、游戏或计算负载数据；单机、单次解锁 boot。TPC 与 FEAT/SS 覆盖均为易失、断电即失，需每引导重放。
6. **速率解锁 vs TPC 解锁的性能归因**：v2.3.0-rc5 默认 all-gates 12 写载荷同时覆盖 FEAT/SS 速率解锁与 `tpc_unlock`；若后续补性能对比，可同时报告 stock→unlocked 的总差，以及保持速率解锁不变、仅切换 `tpc_unlock`（或反之）的对照，避免把 30→34 SM 的 TPC 增量与 FP16×FP32-accumulate 半速钳解除的收益混为一个数字。

## 补充判读：混合模式与 S3 风险（2026-12-26 业主补充）

- **大概率无独显直连 / 混合输出**：Dell G7 7790 是 i7-8750H（2018/2019）平台，`ssdiag` 同时列出 Intel UHD Graphics 630 与 RTX 2060 Mobile，报告里的 ACPI 表名为 `SSDT/OptTabl`（Optimus/混合形态常见）。该代移动平台大概率没有 MUX/独显直连；报告未提供 MUX/走线确认，这里是按平台代际与设备枚举的判读。
- **ACPI 补丁很可能解决混合模式解锁保留**：混合本 dGPU 供电/断电链由平台 AML 管理，若不禁用断轨，驱动/平台进入 D3cold 或 `_OFF` 可能把解锁洗掉。本次运行期补丁对 `SSDT/OptTabl` 两处编辑、读回 PASS（FINAL 1/1），且报告同时设置 `EnableRuntimePowerManagement=0`（RTD3 suppressed）。二者共同构成混合模式解锁保留的现场证据；因没有 `acpi_patch` 开/关或 RTD3 单变量对照，无法拆分各自贡献，被改方法名也在脱敏日志中不可见。可将其记为 Dell Turing 混合平台 + ACPI 补丁 + TPC/8 GiB BAR1 同时存活的样本（经验同 G614JV/Y9000K 混合保留族）。
- **无原生 ReBAR 时避免 S3 睡眠**：本机 BIOS `1.11.1`（2019-11-11），配置空间 BAR1 仅 advertise `[256M/128M/64M]`、stock cap top 256 MiB；8192 MiB BAR1 是 loader 经易失 XVE/ReBAR 覆盖得到，不是 BIOS 原生大 BAR 分配（报告也没有声明 BIOS ReBAR 选项）。ReBAR 几何写在 GPU 易失 XVE 页，**S3 恢复不经过 UEFI/loader，无法重放**：恢复后 XVE 回 stock 256 MiB，而 Windows PnP 仍按 8192 MiB BAR1 访问，同族 TU106 台架已实测会触发 `0x116 VIDEO_TDR_FAILURE` / BAR 恢复挂死（见 [tu106-s3-xve-loss-1226](../tu106-s3-xve-loss-1226/README.md)；本机尚未做 S3 测试）。因此在本机验证 S3 前应**避免使用 S3 睡眠**；需要睡眠时优先用 S4 休眠并确保恢复引导仍经过 loader 重放，或 `rebar = 0/0` 跳过 ReBAR 臂只做解锁（S3 仍会丢易失解锁但避免 BAR 几何失配）；若必须测试 S3，应预期黑屏/0x116 并准备强制断电恢复。

## 与既有记录的关系

- 同 ID `1f11` 的 [issue #342](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/342)（[证据档](../tu106-1f11-windows-tpc-1225/README.md)）：Windows 自签名宿主工具移植，legacy CPU-RM 592.00 + 12 写 all-gates payload，无 UEFI 阶段，30→36 SM；#359 是 **EFI 预驱动路径**在 `1f11` 上的独立现场样本，达成 30→34 SM。
- 同 die 桌面 `1f08` 的 [#349](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/349)（[证据档](../issue349-evga-1f08-z390-rebar/README.md)）：v2.3.0-rc3 ReBAR 8192 MiB + 速率解锁 + 锁/解锁 ssdiag + A/B；本条同样把 BAR1 扩到 8192 MiB，但为笔记本 `1f11` 且附加 Turing TPC 解锁。
- Turing TPC 缺口与实机样本汇总见 [`docs/turing-tpc-unlock-matrix.md`](../../turing-tpc-unlock-matrix.md)；`1f11` 行与“EFI 现场样本”节已补入 #359。

## 附件说明

公开副本由报告者在 issue 中提供；附件保留原始行序与行号（`[REDACTED: ...]`/`[Public read-back summary]` 为脱敏标记）。

| 文件 | 字节 | 行数 | SHA-256 | 说明 |
| --- | ---: | ---: | --- | --- |
| `loader.log` | 52043 | 790 | `48d36e0d4e9d6ac6c15ecc2681438af4a0211dff53d88c4efdfa83220aac42f7` | v2.3.0-rc5 EFI 日志公开脱敏副本 |
| `ssdiag.txt` | 44062 | 681 | `dff8aec8c1a97f273a75ca26d33a192fe60a75b4796dc106d97a78d710e6b557` | `ssdiag 0.9.0` 系统内输出公开脱敏副本 |
