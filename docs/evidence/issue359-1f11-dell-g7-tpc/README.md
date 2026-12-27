# Issue #359 — Dell G7 7790 / RTX 2060 Mobile（TU106 `1f11`）：v2.3.0-rc5 EFI `tpc_unlock` 15→17 TPC / 30→34 SM + 8 GiB BAR1

来源：[issue #359](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/359)（2026-12-25 报，报告者 `gggltt`）
归档日期：2026-12-26（首轮）；2026-12-28 追评补充（评论 8127138746）

## 结论先行

- 官方 **v2.3.0-rc5** 在 Dell G7 7790 的 **RTX 2060 Mobile（TU106 `10de:1f11`，6 GiB）** 上完成 EFI 事务并交棒同一块盘的既有 Windows 10；EFI topology read-back 报 **active TPCs 15→17、SMs 30→34**，同 boot 的 Windows `ssdiag 0.9.0` 报 **17 TPC / 34 SM**、BAR1 **8192 MiB**、`VERDICT: UNLOCKED`，`nvidia-smi -q` BAR1 8192 MiB，Windows 设备状态 `OK` / `ConfigManagerErrorCode = 0`。
- 这是本仓归档的 **首个 `10de:1f11` EFI/TX 路径 `tpc_unlock` 现场报告**（[#342](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/342) 的 30→36 SM 是 Windows 宿主工具移植路径）。`1f11` 标称 15 TPC / 30 SM，TU106 满 die 18 TPC / 36 SM；本次 EFI 读回回收 **2 TPC / 4 SM**，仍留 1 TPC / 2 SM 缺口。**业主判读（2026-12-26）：缺口构成是两个健康 `[OFF]` + 一个 `[DEF]`**——`all-off` 回收了两个健康 OFF，`[DEF]` 按设计保护保留，所以 15→17 TPC / 30→34 SM；这不是“可回收却未回收”。
- 公开附件是报告者**脱敏副本**（保留原行号与顺序，敏感值替换为 `[REDACTED: ...]`，部分行改写为 `[Public read-back summary]`），不含完整寄存器值、逐 GPC TPC 矩阵与 `tx.ini`；因此具体位图不能从公开件直接复核（上述 2 OFF + 1 DEF 是按回收计数与 `all-off` 语义的判读；若有未脱敏 `ssdiag` 矩阵可作最终逐位核对）。对照 #342 的同 ID 样本为 `OPT/STATUS 1/1/1`、`DEFECTIVE=0`、`DISABLE_CP=0`（三处均为健康 OFF），Windows 宿主路径可达 18 TPC / 36 SM；本条因有一个 DEF，17 TPC / 34 SM 是 `all-off` 的正确上限。
- 报告正文称运行期还执行了 `SSDT/OptTabl` 的 ACPI 补丁读回：**FINAL 1/1，two edits**；脱敏日志仅保留 `Runtime SSDT/OptTabl read-back: PASS` 与 `ACPI runtime read-back: FINAL 1/1`，被改方法名、档位与两处编辑内容不可见。**平台代际判读（2026-12-26）：Dell G7 7790 为 i7-8750H（2018/2019）移动平台且同机枚举 UHD 630，大概率没有独显直连/MUX，属混合输出；首轮曾猜 `SSDT/OptTabl` ACPI 补丁可能参与保住混合模式解锁**。**2026-12-27 追评修正**：S0 AC 空闲隔离 A/B/C 中，省略 ACPI patch 且 `EnableRuntimePowerManagement=1` 的 C 组仍读回 34 SM / 8192 MiB / canary intact（均为 D0 时点读回，未确认 D3 转换），故现有数据**不能证明 ACPI 补丁是保留的必要条件**；电池 idle / D3 转换仍未测，见下文追评节。
- 报告表单首轮性能对比为空；**2026-12-27 追评（评论 8127138746）已补同机受控 4096³ 性能矩阵、ACPI/RTD3 S0 隔离、S3 两次崩溃与 S4 经 loader 重放一次通过**，并归档附件 `01`–`04`（见下文与附件表）。**首轮 S3 风险提示仍成立且已升级**：stock BAR1 cap top 仅 256 MiB，8 GiB BAR1 来自 loader 易失 XVE/ReBAR 覆盖而非原生大 BAR；追评实测即使 `rebar = 0/0`（256 MiB BAR1），只要 `tpc_unlock` 生效，S3 唤醒仍会因 TPC 拓扑失配触发 `0x133 DPC_WATCHDOG_VIOLATION`（两次；见追评节），而 S4 经 loader 重放同配置通过。详见下文“2026-12-27 追评”节。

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
3. **ACPI 两处编辑**：报告正文给出 `SSDT/OptTabl` FINAL 1/1 与 two edits；公开日志确认该表读回 PASS，但没有方法名/偏移/`tx.ini` 档位。首轮曾据平台代际（8750H、UHD 630 同时枚举、大概率无独显直连）推测该补丁也参与混合模式解锁保留；**2026-12-27 追评的 ACPI/RTD3 隔离测试（S0 AC 空闲，A/B/C 三组）中，省略补丁且 RTD3 开启的组别仍保留解锁，故不能把保留归因于补丁（详见追评节）**；D3 转换是否发生未确认，电池 idle D3 仍未测。具体被改方法名不可见，本条不把它计入 TPC 解锁的证明链。
4. **证据为脱敏公开件**：两份附件保留原行号和顺序，但大量关键寄存器值、TPC 矩阵、完整事务阶段细节被替换为 `[REDACTED: ...]` 或 `[Public read-back summary]`；不能从本目录复核 `payload` hash、`FEAT_PLM`/SS/READOUT 具体值或逐位 `STATUS_OPT_TPC_GPC`/`DEFECTIVE` 矩阵（2 OFF + 1 DEF 为按回收计数与 `all-off` 语义的业主判读）。原报告称未脱敏版本含本地标识符与底层固件实现细节，故公开件是当前可归档边界。
5. **首轮未测项与追评补齐范围**：首轮只有解锁后一次 `ssdiag`，无性能对比、无 S3/S4/热重启/长稳；**2026-12-27 追评已补**：同机受控 4096³ GEMM 矩阵（stock / rate-only / full unlock / rebar off / 100 W、burst64 与独立 60 s 校验）、CUDA SM 与 `%smid` 读回、ACPI/RTD3 S0 AC 隔离 A/B/C、S4 一次经 loader 重放通过、S3 两次崩溃与 stock S3 对照。仍余：电池 idle D3、rc5 + 8192 MiB BAR1 下的 S3/S4、正式热重启覆盖、长时间稳定性、游戏/LLM 工作负载未测；单机单卡单驱动、单次 S4。TPC 与 FEAT/SS 覆盖均为易失、断电即失，需每引导重放。
6. **速率解锁 vs TPC 解锁的性能归因**：v2.3.0-rc5 默认 all-gates 12 写载荷同时覆盖 FEAT/SS 速率解锁与 `tpc_unlock`；若后续补性能对比，可同时报告 stock→unlocked 的总差，以及保持速率解锁不变、仅切换 `tpc_unlock`（或反之）的对照，避免把 30→34 SM 的 TPC 增量与 FP16×FP32-accumulate 半速钳解除的收益混为一个数字。

## 补充判读：混合模式与 S3 风险（2026-12-26 业主补充）

- **大概率无独显直连 / 混合输出**：Dell G7 7790 是 i7-8750H（2018/2019）平台，`ssdiag` 同时列出 Intel UHD Graphics 630 与 RTX 2060 Mobile，报告里的 ACPI 表名为 `SSDT/OptTabl`（Optimus/混合形态常见）。该代移动平台大概率没有 MUX/独显直连；报告未提供 MUX/走线确认，这里是按平台代际与设备枚举的判读。
- **ACPI 补丁与混合模式保留（首轮猜测；2026-12-27 追评修正）**：混合本 dGPU 供电/断电链由平台 AML 管理，首轮曾猜 `SSDT/OptTabl` 两处编辑（`acpi_patch = all` / `full_nop`，`_OFF` under `PG00` 与 `GC6I`）+ `EnableRuntimePowerManagement=0` 解决了混合保留。但追评 S0 AC 空闲隔离 A/B/C 显示：省略 ACPI patch 且 RTD3=1 的 C 组仍保留 34 SM / 8192 MiB / canary；B 组无 patch + RTD3=0 亦保留；A 组有 patch + RTD3=1 亦保留。均为 D0 时点读回，未确认 runtime D3 转换；**因此不能证明补丁是保留必要条件**，正面的保留证据只能记作“Dell Turing 混合平台在 AC S0 空闲点读回保持解锁”，D3/电池 idle 待测。
- **S3 与 S4（2026-12-27 追评实测，替代首轮“尚未做 S3 测试”的占位）**：本机 BIOS `1.11.1`，BAR1 stock cap top 256 MiB；追评在 `rebar = 0/0`（256 MiB）下仍复现 **S3 两次 `0x133 DPC_WATCHDOG_VIOLATION`**（第二次有 `nvlddmkm` Event 153 ×10、`DPC_QUEUE_EXECUTION_TIMEOUT_EXCEEDED`、`nvlddmkm+0x1084ef`；重启后回 15 TPC / 30 SM、canary cleared/SS gone），stock S3 对照通过。**S4 经 loader 重放同配置一次通过**（TPC 15→17 / 30→34，post-resume 17 TPC / 34 SM、canary intact、60 s 混合验证 0 errors）。因此：不能把“关 ReBAR 臂（`rebar = 0/0`）”当成 S3 安全的充分条件——TPC 拓扑改变本身在 S3 热唤醒下就会失配；ReBAR 8192 下的 S3 另有 XVE 失配 `0x116`（[tu106-s3-xve-loss-1226](../tu106-s3-xve-loss-1226/README.md)）。需要保留会话请用 **S4 休眠并确保恢复引导经相同配置的 loader 重放**，否则干净重启/重新冷启动；追评对 8192 MiB 的 S3/S4 未测。

## 2026-12-27 追评：受控矩阵、ACPI/RTD3 隔离、S3/S4（评论 8127138746，附件 01–04）

报告者 `gggltt` 在同机补充受控测试：Dell G7 7790（`10de:1f11`，6 GiB），v2.3.0-rc5，驱动 621.47 legacy CPU-RM，Windows 10 22H2，80 W stock TGP（后测试 100 W）；loader 配置：`tpc_unlock = all-off`、`acpi_patch = all` / `full_nop`、`EnableRuntimePowerManagement = 0`；S3/S4 测试均 **`rebar = 0/0`（BAR1 256 MiB）**。原始摘要在 `01-benchmarks.txt`（20711 B）、`02-s3-windows-windbg.txt`（3147 B）、`03-s4-hibernate.txt`（3102 B）与 `04-benchmark-raw-data.zip`（125697 B，100 个 JSON/日志/CSV，`unzip -t` 无错）。

### 1. 性能矩阵（4096³ GEMM，`cli-stressor-cuda-rs v0.3.1-alpha.1`，CUDA 12.4 NVRTC / cuBLAS/cuBLASLt 12）

方法：`--matrix-sizes 4096 --kernel-types gemm --no-verify --minor-mixture-rate 0 --burst-iters 64`；目标时长 FP16 30 s、FP32 20 s、INT8 15 s；时钟为 `nvidia-smi` 采样中位；表中温度为 GEMM 跑次读数；另有独立 60 s 混合 + 校验跑次。首轮 stock 由内部 SSD 直接启动（loader 不参与），其余由 USB loader 启动。

| 配置 | SM | BAR1 | FP16 TFLOPS @ MHz | FP32 TFLOPS @ MHz | INT8 TOP/s @ MHz | 峰值温度 | 独立 60 s 校验 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Stock，80 W | 30 | 256 MiB | 17.70 @ 1245 | 3.66 @ 975 | 17.45 @ 1110 | 68.9 °C | PASS，0 errors / 0 failures |
| 仅速率解锁（`tpc_unlock` 省略），80 W | 30 | 8192 MiB | 22.70 @ 870 | 3.65 @ 975 | 17.49 @ 1110 | 68.1 °C | PASS，0 errors / 0 failures |
| 完整解锁（`tpc_unlock = all-off`），`rebar = auto`，80 W | 34 | 8192 MiB | 22.97 @ 750 | 4.22 @ 1020 | 18.30 @ 1035 | 68.6 °C | PASS，0 errors / 0 failures |
| 完整解锁，`rebar = 0/0`，80 W | 34 | 256 MiB | 23.24 @ 765 | 4.22 @ 1020 | 18.22 @ 1035 | 68.7 °C | PASS，0 errors / 0 failures |
| 完整解锁，`rebar = auto`，100 W | 34 | 8192 MiB | 31.12 @ 1065 | 5.20 @ 1245 | 22.21 @ 1275 | 74.0 °C | 100 W 未跑独立校验 |

- 负载中位功耗：80 W 跑次约 77–78 W；100 W 跑次约 97 W。补充 burst-8 FP16（80 W，完整解锁）：**34.46 TFLOPS @ 1245 MHz**，中位功耗 62.5 W、峰值 63.9 °C。
- **仅速率解锁 vs stock（80 W）**：FP16 **+28.2%**（17.70→22.70），中位 SM 时钟 1245→870 MHz，TFLOPS/GHz 14.22→26.09；FP32 与 INT8 变化均 <0.3%。注意该对比同时改变了 BAR1 大小。
- **完整解锁 vs 仅速率解锁（80 W、8192 MiB BAR1）**：FP16 **+1.2%**、FP32 **+15.6%**、INT8 **+4.6%**；完整解锁 vs stock 为 **+29.8% FP16 / +15.3% FP32 / +4.9% INT8**。
- **100 W vs 80 W（完整解锁、8192 MiB）**：FP16 **+35.5%**、FP32 **+23.2%**、INT8 **+21.4%**。100 W 通过 `Session\vbios` 偏移 `0x30664`/`0x30668`（`80000→100000` mW）+ `pnputil /restart-device` 应用（无签名校验；`nvidia-smi -pl` 在该移动 SKU 不支持；重启后 `Session\vbios` 重新生成为 80 W）。应用时记录一次 `nvlddmkm` Event 153；device restart 后 17 TPC / 34 SM、8192 MiB BAR1、canary 保持；最后恢复 80 W。
- **8192 MiB vs 256 MiB BAR1（完整解锁、80 W）**：以 256 MiB 为基准，FP16 **−1.2%**、FP32 **0.0%**、INT8 **+0.4%**；该 GEMM 负载无稳定大 BAR 优势。未测 run-to-run 方差。
- **CUDA / ssdiag 拓扑**：CUDA multiprocessor-count 与 `%smid` 探针（2048 blocks × 256 threads）在 stock / rate-only 报 **30 SM**（distinct `%smid` 30，min 0 max 29），所有完整解锁配置报 **34 SM**（distinct 34，min 0 max 33）；Windows `ssdiag 0.9.0`：GPC0 5 TPC / 10 SM，GPC1/2 各 6 TPC / 12 SM；两个 `[OFF]` 回收，`GPC0.TPC5 [DEF]` 保持禁用。

### 2. ACPI / RTD3 隔离（S0 空闲、AC 供电）

| 组 | loader ACPI 臂 | `EnableRuntimePowerManagement` | 观察时长 | GPU/根口 PMCSR | 结果 |
| --- | --- | ---: | ---: | --- | --- |
| A | `acpi_patch = all` / `full_nop` | 1 | ~20.5 min | D0 / D0 | 34 SM、8192 MiB BAR1、canary intact |
| B | 省略 ACPI patch | 0 | ~5.6 min | D0 / D0 | 34 SM、8192 MiB BAR1、canary intact |
| C | 省略 ACPI patch | 1 | ~22.6 min | D0 / D0 | 34 SM、8192 MiB BAR1、canary intact |

- A 组 loader 校验两处编辑：`SSDT/OptTabl` 中 `PG00` 下 `_OFF` 与 `GC6I`，`FINAL 1/1`。三次空闲读回时 GPU P8 ~300 MHz ~7.8 W 0% 利用率，无计算应用；C 组最后检查前约 15 分钟无 GPU 查询；内屏接 Intel iGPU，`nvidia-smi -q` 无 NVIDIA display。
- **判读**：AC S0 空闲下省略 ACPI patch、甚至 `EnableRuntimePowerManagement=1` 仍保持 34 SM / 8192 MiB / canary（D0 时点读回）；这削弱了首轮“ACPI 补丁很可能解决混合模式解锁保留”的归因——至少无补丁也能在采样窗口内保留。是否真正进入 runtime D3 及 D3 转换行为仍未确认；电池 idle D3 未测。

### 3. S4 休眠 → loader 重放恢复：一次通过

配置：rc5、驱动 621.47、80 W、`tpc_unlock = all-off`、`rebar = 0/0`（256 MiB）、`acpi_patch = all` / `full_nop`、`EnableRuntimePowerManagement = 0`。

- 休眠前 `ssdiag`：`UNLOCKED`，17/18 TPC = 34/36 SM，BAR1 256 MiB，canary intact + SS live。
- hiberfile 已更新；**USB loader 在恢复启动时重跑**：`TPC-EDIT: RESULT OK - active TPC 15 -> 17, SM 30 -> 34`；`ACPI-AUTO: FINAL 1/1 table(s) patched and verified by read-back`；该恢复 boot 无 `REBAR: FINAL` 行。
- Windows `Microsoft-Windows-Kernel-Boot` Event 27 `BootType = 2 (0x2)`；`LastBootUpTime` 保持休眠前 boot。
- 恢复后 `ssdiag`：`UNLOCKED`，17/18 TPC = 34/36 SM，BAR1 256 MiB，canary intact + SS live；60 s 混合验证（FP16/INT8/FP32 + memcpy/elementwise/reduction/atomic/intalu）0 errors / 0 validation failures；FP16 burst64 22.54 TFLOPS @ 735 MHz（休眠前 23.24 @ 765 MHz）；观察窗口无 NVIDIA 驱动错误或 bugcheck。
- **对应配置**：`03-s4-hibernate.txt`，含完整摘要与原始 JSON 日志（`04` zip 内 `s4-resume-fp16-b64.*`、`s4-resume-verify60.*`）。

### 4. S3 睡眠 → 不经过 loader 唤醒：两次 `0x133`，stock 对照通过

配置同上，S3 唤醒不经过 loader。**两次均从解锁 boot 进入 S3，均崩溃；stock 直接内盘启动 S3 正常。**

- **Cycle 1（12-26）**：系统从 S3 醒来，约 5–6 分钟后 `0x133 DPC_WATCHDOG_VIOLATION` 并重启；WER Event 1001 bugcheck `0x00000133`；首份 minidump 不可用，驱动归因仅见 cycle 2。
- **Cycle 2（12-27）**：睡前 `ssdiag`：`UNLOCKED`、17/18 TPC = 34/36 SM、BAR1 **256 MiB**、canary intact + SS live；S3 约 20 s；Firmware FullResume 1896 ms。唤醒后时间线：从 +10.72 s 起 `nvlddmkm` Event 153 (`Error occurred on GPUID: 100`) 连续 10 条（+10.72, +15.02, +19.31, +23.59, +27.89, +32.19, +36.48, +40.78, +45.07, +49.37 s）；屏幕冻结；约唤醒后 126 s 记录 watchdog：`BUGCHECK_CODE 133`、`P1=1`、`P2=1e00`、`P4=0`、`DPC_TIMEOUT_TYPE: DPC_QUEUE_EXECUTION_TIMEOUT_EXCEEDED`、`SYMBOL_NAME: nvlddmkm+1084ef`、`FAILURE_BUCKET_ID: 0x133_ISR_nvlddmkm!unknown_function`；栈含 `EtwpEventWriteFull → EtwWriteEx → EtwWrite → nvlddmkm+0x1084ef`。自动重启后 `ssdiag`：`NOT_UNLOCKED`、15/18 TPC = 30/36 SM、BAR1 256 MiB、canary cleared + SS gone。**未捕获唤醒后、崩溃前的 GPU 拓扑现场**（30 SM 是重启后读回）。
- **Stock 对照（12-27）**：直接内部 SSD 启动 Windows、睡约 32 分钟；Firmware FullResume 1894 ms，干净恢复；`NOT_UNLOCKED`、15/18 TPC = 30/36 SM、BAR1 256 MiB、canary cleared + SS gone；恢复后 FP16 burst 64 17.95 TFLOPS @ 1260 MHz，接近 stock 基线。
- **对应配置**：`02-s3-windows-windbg.txt`（含时间线、WinDbg 选中行、栈）；`04` zip 内 `s3-wake-stock-fp16-b64.*`。

### 5. 机制判读（2026-12-28 业主结论）

1. **S3 热唤醒不能重放易失硬件配置**：loader 不在恢复路径，GPU 上电/复位后按熔丝重新推导，GPC0.TPC0 重新被 `[OFF]` 锁回（15 TPC / 30 SM）；同时 ReBAR 的 XVE 页也回 stock 256 MiB。S4 恢复 boot 会经过 UEFI/loader，loader 可在 Windows 碰 hiberfile 前重放同配置的 TPC/ACPI/BAR 状态，所以同一 OS 会话能带着一致的硬件拓扑恢复。
2. **TPC 拓扑失配 → DPC 爆炸 → `0x133`**：睡眠前驱动已在内存中登记 17 TPC / 34 SM 的任务分发/拓扑状态；S3 唤醒后硬件回到 15 TPC / 30 SM，驱动按旧拓扑把工作/中断/DPC 发到状态与预期不一致的 TPC（包括已被 OFF 锁回的单元），这些任务/中断永远不完成 → ISR/DPC 执行超时，`nvlddmkm` Event 153 连发、DPC watchdog `0x133`（`DPC_QUEUE_EXECUTION_TIMEOUT_EXCEEDED`）。这与 `rebar=0/0` 无关——256 MiB BAR1 下仍复现，说明 **TPC 拓扑改变本身不能被 S3 热接受**。
3. **两类独立的易失状态失配**：
   - **BAR 布局改变**（XVE/ReBAR 8192 MiB）：S3 恢复 → PnP 仍按 8192 MiB 访问、硬件回 256 MiB → `0x116 VIDEO_TDR_FAILURE`（TU106 台架实测，[tu106-s3-xve-loss-1226](../tu106-s3-xve-loss-1226/README.md)）。
   - **TPC 拓扑改变**（`tpc_unlock`）：S3 恢复 → 驱动内存仍按 34 SM、硬件回 30 SM → 任务发到失配 TPC 超时 → DPC/ISR 爆炸 → `0x133`（本机实测，即使 BAR1=256 MiB）。
   - 两者共同结论：**无论 S3 还是 S4，只要恢复后硬件拓扑/布局与 OS 驱动内存态不一致，就不能“热接受”**；S4 能工作是因为完整走了相同配置的 loader 重放（不是热接受）。必须使用 **完整重走相同配置 loader 的 S4 恢复**，或 **干净重启/冷启动重放**；S4 若绕过 loader、或 loader 配置与休眠前不同（TPC 模式/BAR 几何改变），同样会出现失配。`rebar = 0/0` 只消除 BAR `0x116`，不能修复 `tpc_unlock` 的 `0x133`。
4. **证据边界**：单机、单驱动、单次 S4 通过、S3 两次（其中一次有完整 WinDbg 归因）；S3 崩溃前未做唤醒后拓扑读回，30 SM 为重启后读回；机制是现有证据下最强解释（驱动登记态 vs 硬件复位态），不是带 trace 的逐 TPC 现场。rc5 + 8192 MiB BAR1 下的 S3/S4、电池 idle D3、热重启、长稳、游戏/LLM 负载仍待测。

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
| `01-benchmarks.txt` | 20711 | 301 | `56c7a840251fcd8918ce365f8f41e7957a0700d8058dea94a42587c06cb04cfe` | 追评：受控 GEMM/verify60/CUDA SM 探针摘要（2026-12-27） |
| `02-s3-windows-windbg.txt` | 3147 | 78 | `fc4323f674200c3394d27c1277a05bfbeb271248b90b918ce8f34c1c5155e0fd` | 追评：S3 stock 对照、两次解锁崩溃、WinDbg 选中行 |
| `03-s4-hibernate.txt` | 3102 | 51 | `916af2929a107aa76dec16ede9a1fc673653523d9c8c240f1f8559425ac96daa` | 追评：S4 经 USB loader 重放恢复记录 |
| `04-benchmark-raw-data.zip` | 125697 | — | `5258549bdb48582830b73f66d2932ec3b0155396c819f6a03d656b334314feca` | 追评原始 JSON/控制台日志/CSV（100 文件，`unzip -t` 通过） |
