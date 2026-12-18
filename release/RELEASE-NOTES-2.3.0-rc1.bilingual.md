# v2.3.0-rc1 —— 预发布：混合模式 ACPI 自动补丁 + 完全可重定位 ReBAR（Stage B）

**本版是 v2.2.1（2026-12-08）之后的候选预发布版（pre-release）**，GitHub 侧标记为 Pre-release，**最新稳定版仍是 v2.2.1**。两条主线是**混合模式 ACPI 自动补丁**与**完全可重定位 ReBAR（Stage B）**；两者都只在 EFI 阶段改写运行时内存/PCI 配置，**不刷写固件、不改 NVRAM、不改变基本资产格式**，效果易失、每次引导重放。开发期的构建标识 `v2.2.3-acpi.*`（2026-12-12 至 12-16）与 `v2.2.4-place.*`（2026-12-16）均并入本版，不再单独分发。

本版发布准备已通过 **G614JV（RTX 4060 笔记本，AD107）与 TU106（RTX 2070 桌面机台）的全绿回归**；主机测试、构建门、QEMU/OVMF 无 GPU 负控与工具版本/退出码检查亦已通过。本版为 pre-release，不构成稳定版承诺。

**2026-12-17 原地修正**：本 pre-release 的全部资产已原地刷新（旧资产作废，哈希以本页为准）：修复 read-only/TX 构建 warning（`cargo efi --locked` 与 `cargo efi-tx --locked` 现均 0 warning）；移除 ReBAR 臂的 PMCSR 非 D0 入口拒绝门——Z170-A 实测休眠前后必须重放同一 BAR 配置才能开机，S4 恢复不能跳过 pair/Stage B。

资产：`BOOTX64.EFI.2.3.0-rc1`（TX 门控事务版）、`BOOTX64.EFI.readonly.2.3.0-rc1`（只读负控版）、`nv-uefi-unlocker-v2.3.0-rc1.zip`（maker 全家桶，8 成员，**不含 ssdiag**——杀软误报隔离政策）、`ssdiag-x86_64-windows-0.8.31.exe`、`falcgen-x86_64-windows-0.3.3.exe` + `falcgen-x86_64-linux-0.3.3`、`pe-sbat-x86_64-windows-0.1.0.exe` + `pe-sbat-x86_64-linux-0.1.0`、Secure Boot 制证脚本两件（`make-secureboot-cert.ps1` / `.sh`）。校验和以 `SHA256SUMS.2.3.0-rc1` 为准；zip 内另有 `SHA256SUMS.txt`。English full text below the Chinese section.

---

## 一、混合模式 ACPI 自动补丁（主打）

**解决的问题**：混合模式笔记本的独立显卡在进入 Windows 后，可能经 ACPI D3cold / GC6 断轨而丢掉易失解锁（issue #331 等）。本版在驱动加载前的 EFI 阶段，对内存中的 DSDT/SSDT 做**等长、易失**的 ACPI 表补丁：不改 flash、不改 NVRAM、不写盘上固件；固件 POST 每轮重建原表，因此每次引导必须重放，断电/重启即恢复原状。

### 档位与配置

- **`acpi_patch = scan | patch | all | D3 | GC6`**（`d3`/`gc6`/`ALL` 大小写均可）：旧 `auto` 档名已移除并 fail-closed 拒收；`v2.2.3-acpi.6` 开发期的 `auto` 对应本版的 `all` 描述符-free 全靶档。
  - **`scan`（只读）**：对运行时活动表集做 GPU BDF 全路径锚定分类（规则 a/b/c），报告写 `\acpi-scan.txt` 并逐行进 `loader.log`；同时在 CONFIRM 通过后把原始 DSDT/全部 SSDT 与关键词索引转储到 `\acpi\`（`dsdt.aml`、`ssdt-NN.aml`、`index.txt`）。原 `acpi_dump` / `\tx-acpi-dump.txt` 控制臂已整体并入本档并移除。`scan` 不需要 hash 钉；无 GPU/无锚 fail-closed。
  - **`patch`**：描述符档。整表 SHA-256 钉死身份（表漂移即 `REFUSED` 零写入）；支持偏移形态、`edit method` v2 定位形态与 `edit call` L1 调用边形态；宿主侧可用 `tools/acpi_patch_gen.py --from-scan` 从 scan 报告机械生成描述符。
  - **`all` / `D3` / `GC6`（描述符-free 写档）**：同一引导内完成 scan → classify → 同长 `Return(0)+NoOp` 补丁，无需描述符文件。`all` 为全 classify 靶；`D3` 只打 rule-a/b（`PowerResource._OFF` 与断轨助手），`GC6` 只打 rule-c（`GC6I`），用于单路径消融。
  - 无 `acpi_patch` 键且盘上无 `\tx-acpi-patch.txt` 时整臂惰性：不扫描、不转储、不创建 `\acpi\` 目录或任何 dump 文件。键档位与文件 `mode` 行冲突、或 `mode` 与描述符行不合法，均拒收且零表写零 GPU 写。
- **`acpi_patch_method = full_nop | arm_seg | arm_seg:<SEG>[,<SEG>...]`**（仅作用于描述符-free 写档）：
  - `full_nop`（默认）：整方法 `Return(0)+NoOp` 等长填充。
  - `arm_seg`：L1 调用边手术，保留目标断轨方法体，只把目标方法的**独立零参调用语句**等长替换为 AML `NoOp`。裸 `arm_seg` 自动构建调用图：强 `_ADR` 锚下 `_EJ0`..`_EJ9` 及其调用闭包视为 explicit 并保留调用边，其余 ambient 调用边裁剪；也可用 `arm_seg:<list>` 或独立 `arm_seg = ...` 钉死调用者 NameSeg 列表（如 `_PS3,VDOF,NVJT`）。
  - `arm_seg` 的边界会显式告警：它只覆盖 **AML 调用点**，无法删除 ACPI 核心隐式触发的 `PowerResource._OFF`（`_PR3`/`_PS3` 资源回调）或 OS 直接求值的 `GC6I`；rule-a/rule-c 靶会打印 `IMPLICIT ENTRY: ... arm_seg covers AML call sites only`。表达式/带参调用、残余 ambient 可达路径、调用图解析歧义/超 cap、列表条目未命中、总 edit 超 `MAX_EDITS` 等均 fail-closed 零写入。
- **S0 热切换只读预警臂**：`scan` 在 classify 之后构建强锚下 `_EJ*` 的 explicit call-graph，报告 `CALLER` / `EXPLICIT EDGE` / `EXPLICIT CHECK` / `EXPLICIT RESULT`；若 `full_nop` 会切断显式 eject 路径，输出 `WARN HOTSWITCH: ... hot-switch to iGPU may FAIL under full_nop baseline`（写档同样告警，但不阻止写入）。G614JV 的 `_EJ0 → PEG1.POFF` 绕过 `PXP_._OFF`/`GC6I`，无冲突告警；Y9000K 的 `_EJ0 → PXP._OFF` 穿靶，告警命中。

### 安全门与事务纪律

- **强 `_ADR` 锚**：只用 GPU BDF 的完整 ACPI 路径锚定；弱锚/无锚只读可见但不写；无 GPU 枚举时不把 bus 0 当锚，明确拒绝。
- **全表先验后写**：描述符/描述符-free 写档对全部目标表先做旧字节与边界校验（`checked_add`、长度/重叠/表头/校验和字节保护），任一失败零写拒绝；之后逐表 apply + 读回验证（新字节在位、签名未动、全表校验和为零）。任一表读回失败按逆序回滚本 boot 已写全部表，并逐表验证恢复后的整表 SHA-256；回滚验证失败则停机（不进 Windows）。
- **交互门控**：所有 ACPI 扫描/转储/写入在 CONFIRM=Proceed 之后执行；每靶/多表事务、以及 `acpi_patch_gen.py --from-scan` 生成结果在真机前均可在 OVMF/sim 里验证拒绝路径。
- **硬上限与规则**：单方法体窗 2 B–1024 B、`MAX_EDIT_BYTES=1024`、方法扫描上限 8192、靶数/编辑数触顶或 classify 截断在档位过滤前即拒；同表重叠候选拒；表头偏移 9 校验和由 loader 重算；`mode scan/all/d3/gc6` 携带任何 `table`/`sha256`/`edit` 行即拒。

### 现场证据（均为历史实机日志归档）

- **TU106 台式机首次补丁轮（2026-12-12 staging / 2026-12-13 patch 轮）**：`ssdt-02`（OEM id `PegSsdt`）的 `PG00._OFF` 25 字节体 `0x5df..0x5f8` 被改为 `Return(0)+NoOp`，`ACPI-PATCH: PASS ... verified by read-back` + `FINAL 1/1`；同 boot 解锁事务照常，Windows 内 ssdiag 报 `UNLOCKED` 且 canary intact。该机是台式机、本就无运行时 D3cold，本轮证明的是机制与事务纪律，不是行为改善；同机运行时 ACPI 表与 11 月归档逐位一致。
- **G614JV（ASUS ROG Strix G614JV，AD107 `10de:28e0`，混合模式）S4 保留**：`RplSBTbt` 的 `PXP_._OFF`（357 B）与 `Opt2Tabl` 的 `GC6I`（133 B）两靶描述符轮 `FINAL 2/2`；从 patched 会话休眠（S4），U 盘引导 resume 重放解锁 + patch 后，**系统内 ACPI patch 与解锁均保留**（此前该机混合模式休眠恢复必掉解锁）。业主判读为成功证据；前提是 hiberfile 由 patched 会话建立（按 `powercfg /h off` + `/h on` 清旧 hiberfile 后重启再休眠执行）。
- **G614JV 描述符-free `all` 档单引导首测（v2.2.3-acpi.6）**：盘上无描述符，19 张 DSDT/SSDT 走读 → 2 靶 `PASS` 读回 → `FINAL 2/2`，两次写后表哈希与描述符轮逐位一致，随后正常链载 bootmgfw。业主判读“一次成功”。
- **G614JV 热切换通道保留（现场观测）**：auto/full_nop 模式下 GHelper 经 ASUS System Control Interface 热切换纯核显仍可用，设备管理器独显正确消失（真实断电）；切回混合模式读回 `not_unlocked`（完整掉电已发生）。热切换走 `_EJ0 → PEG1.POFF` 兄弟方法，不经过被 no-op 的 `PXP_._OFF`/`GC6I`，因此与补丁正交。
- **G614JV D3-only 消融（v2.2.3-acpi.8）**：`acpi_patch = D3` 只命中/no-op `RplSBTbt` 的 `PXP_._OFF`，`Opt2Tabl` 的 `GC6I` 保持原厂；S4 恢复已经验证全绿，确认 G614JV 是 D3 导致断电（`PXP_._OFF` 路径，`GC6I` 非必需）。
- **GCOFF TDR 归因更正**：2026-12-15 曾出现 TDR 事件并被怀疑与 GCOFF/ACPI patch 有关；经业主确认，该 TDR 来自隔壁 NVOC 项目 DirectMeasure V3 结构体实验崩溃，**与 GCOFF 和本仓 ACPI patch 无关**。基于该误判的 `v2.2.3-acpi.7` 能力门控方案已完全回退，当前基线回到 `v2.2.3-acpi.6` 的 `all`（即本版 `all`）加 `D3`/`GC6` 消融档。
- **Y9000K（#331，Lenovo Legion Y9000K 2022 / GA104S `10de:2460`，混合模式）**：最终 v2 描述符（3 edit：ssdt-0a 的 `PXP._OFF` + `PEG1.POFF`，ssdt-0c 混合变体的 `GC6I`）经第三轮实跑 `FINAL 2/2`（ssdt-0a 带 `2 edit(s)`），补丁后哈希与本地预合成逐位一致；混合模式 ssdiag 10s/70s/190s 三连 `UNLOCKED + CANARY: intact`；合盖睡眠/唤醒 ≥3 次后仍 UNLOCKED 且 loader.log 仍 `FINAL 2/2`；删 marker + 还原 BootOrder 后 `NOT_UNLOCKED + canary cleared` 干净回滚。混合模式 D3 回锁（#331）由此闭环。
- **Y9000K 热切换边界**：其纯核显热切换链为 `WMI → DSDT WMAA/HTPL → PEGP._EJ0 → PXP._OFF → POFF`；`full_nop` 封掉 `PXP._OFF`/`PEG1.POFF` 后纯核显切换会失败，当前在 Y9000K 上“保解锁 vs 纯核显真断电”仍有二选一约束。本版提供的 `acpi_patch_method = arm_seg` L1 原语已在 19 表真实语料的主机测试中解析出 13 个可裁环境调用边并保留 `_EJ0` 显式闭包，但**尚未在 Y9000K 实机上做热切换/解锁联合验证**；且它不覆盖隐式 `_PR3`/`_PS3` 与 `GC6I` 直接求值，不能宣称单靠它解决该二选一。
- **OVMF 冒烟**：无 NVIDIA GPU 下 `all`/`scan`/`patch` 接线、档位冲突、描述符越权等拒绝路径均按 fail-closed 工作且零表写（`docs/evidence/acpi-auto-ovmf/`、`acpi-patch-tiers-ovmf/`、`acpi-patch-ovmf-smoke/`、`acpi-scan-merge-ovmf/`）；正向写路径由 sim/host 金标与上列实机日志覆盖。

### 诚实边界

- ACPI 补丁是**每机/每表集**匹配的：描述符钉整表哈希，描述符-free 分类依赖强 `_ADR` 锚与规则签名；表集变化（BIOS 升级、不同显示模式/机型）会落到 `REFUSED`/`TableNotFound` 零写入，需要重新 dump 与钉定。
- 现场样本仍以 G614JV AD107、Y9000K GA104S、TU106 台式机为主；不同 OEM 的 AML 形状、EC 自主断轨、共享状态副作用需要逐机消融验证。`arm_seg`、`D3`/`GC6` 的联合效果也仍需更大样本。
- 补丁是运行时内存表修改，**不持久**；Windows 侧若有其他复位/电源路径（RTD3、EBS、S4 等）仍按 FAQ 的边界处理。

## 二、ReBAR Stage B：完全可重定位（主打）

**解决的问题**：固件已给 BAR1 小孔径/低基址/碎片窗口时，旧版只能写 XVE pair 或手工钉池；本版在 EFI 阶段完成完整的 BAR1 重放置与父桥窗口重分配，使 Windows 枚举直接采用 EFI 配好的几何。Stage B 是“窗口已存在/可扩”时的运行时修复，不替代正确的 VBIOS/BIOS 配置。

此前 TU106 在 ReBAR 解锁后，从设备管理器禁用显卡无法回退到 Microsoft 基本显示适配器 / 基本帧缓冲输出；根因是 BAR1 失配。本版在 TU106 台架彻底执行 Stage B 搬家（扩父口 PF 窗 + BAR1/兄弟 BAR 迁移 + 逐项读回）后，该禁用回退路径也一并完全确认修复（见下方现场证据）。

### 配置与行为

- **`rebar_realloc = shift-only | best-effort`**（ini-only）：
  - `shift-only`：只在 live 父窗口内找对齐洞做 InPlace/Move，**零桥写**，禁用 ceiling；放不下/无洞零写拒绝；与 `rebar_place_at` 冲突。
  - `best-effort`：一次只读规划按最小侵入自动选 **InPlace**（仅写 pair）→ **Move**（只写 BAR1 配置，零桥写）→ **Expand**（允许改写父根口/桥 prefetch 窗口 `0x24/0x26/0x28/0x2c`，disable-first 写序，扩到容纳目标孔径）。需求口径为 **OS demand = max(select, advertise-top)**（`11/9` = 32 GiB、`13/7` = 8 GiB、`15/9` = 32 GiB 等），不是只按 select。
  - 扩窗舞步：暂存 GPU/BAR1/桥 cmd+PF 与每个被迁 sibling BAR → 清 MEM|BME → 关桥 MSE → disable-first 写窗 → 写 BAR1 先高后低 → 逐项读回 → 恢复 decode；任一失败全量回滚并验证，回滚验证失败停机不进 Windows。pair/witness/mask 与 placement 在**同一事务作用域**，失败回滚同一保存事务。
  - 舞步前守卫：32 位 sibling BAR 目标基址 >4G、跨链拓扑/根口校验失败、BAR 账本与活体配置类型位交叉校验失败、活体窗口与规划快照不一致，均零写拒绝；pair 写入前拒绝是零写 `Refused`。
- **`rebar_place_at = <base>/<len>`（或 `<bdf>=<base>/<len>` 映射）**：操作者钉死的 host 解码池 ceiling；每侧支持 `0x<hex>` 或 `GB`/`MB` 二进制尺寸（`128GB/64GB` = `0x2000000000/0x1000000000`）。可按 BDF 逐卡钉定，`bdf=0/0` 表示该卡不钉 ceiling；与 `rebar_realloc = shift-only` 冲突。**`rebar_place_at` 不是通用常数，必须逐机测量**；钉到硬件不解码的池 = BAR1 进黑洞（配置读回仍全绿，Windows 枚举 Code 12/43/A5/黑屏，或在 GOP console 绑定处硬挂死）。
- **ceiling 与 `_CRS` 求值**：`best-effort` 自动 ceiling 采信 prefetchable EFI root-bridge 描述符，或只读 AML 求值得到的 `_CRS` 池（`loader/src/acpi_crs_core.rs`；支持 NVS `M64B/M64L` 字段与 Windows `OSYS=0x07DF` 覆盖，经 shape/RAM/OSYS 校验；prefetchable 记 High，non-prefetchable 记 Medium，两者均为自动 candidate）。静态模板回退上限 Medium/log-only 且**永不进入** Stage B；都读不到 fail-closed。若求值产出 shape-valid 的 declared 64-bit memory 窗口（含 non-prefetchable），`rebar_place_at` 的 pin 必须完整落在其中之一，否则写前零拒绝。
- **`rebar = auto`（仅 ini）**：按每卡只读 usable FB 选择覆盖整块显存的**最小 2 的幂档**，select 与 advertise 顶档同档（8G→`13/7`、12G→`14/8`、20G→`15/9`）；GA/Ada 读 `0x1183a4`，Turing 读 `0x100ce0`，无来源时仅在显式 `fb_gb` 覆盖下继续，否则 `REBAR-AUTO: REFUSED` 零 rebar 写跳过（`rebar_then_tx` 仍继续解锁事务）。不静默降级、不在同场景重试。`auto` 只选 pair，不接管桥窗口写权限，扩窗仍需显式 `rebar_realloc = best-effort`。
- **多 GPU 映射与尺寸写法**：`rebar` 与 legacy `\tx-rebar.txt`、`rebar_place_at` 均支持 `<bdf>=...` 逐卡映射、逗号/多行、默认项与 `bdf=0/0` 跳过；匹配按 PciIo 枚举 BDF，不受 TX 解锁代际限制（不能跑 TX 的 GPU 也可作为 ReBAR 目标）。`rebar` 两侧与 `rebar_place_at` 两侧支持 `MB`/`GB` 写法；legacy marker 保持十进制契约并严格校验（畸形/越界即 `REBAR-MARKER: REFUSED` 零写）。`rebar = read` + `rebar_then_tx` 可在同 boot 做只读探针后继续解锁事务。
- **组合路径默认值**：活动 pair/auto 臂默认 `rebar_then_tx = on`，`reconnect` 默认 on；组合路径只在 TX 尾部做一次 native-GOP 重建并恢复 console，`rebar_gop` 只控制 rebar-only 臂的中间明交棒（显式 `rebar_then_tx = false` / `\tx-rebar-only.txt` 时默认 on；`rebar_gop = false` 可暗交棒）。旧 `rebar_place` / `rebar_expand` / `rebar_fit` 键与 `\tx-rebar-place.txt` 等已移除（旧键 `INI-REFUSED` 零写；旧 marker 无效果）；`sbr_gpu` 已内建进所有 rebar 臂（XVE 页 reset-gated SBR）。
- **安全护栏**：**不存在 PMCSR 非 D0 入口拒绝门**——Z170-A 实测休眠前后必须重放同一 BAR 配置才能开机，S4 恢复/快速启动入口上 pair、Stage B 与 `rebar = scan` 均照常执行（2026-12-17 移除旧门；`rebar_then_tx` 的解锁事务仍由自己的 `pm_preflight` 请求并读回 D0）；基址 `floor = base & !(size-1)`，`floor==0` 零写拒绝（不做旧的“必须整除”误杀）；`rebar_force` 仅为总强制诊断臂（跳过 Stage B/floor/supported-mask 护栏，可能挂死，挂了必须完全断电、不在同会话重试）；`rebar` 目标档不支持/Stage B 拒绝则回滚，不自动降档。
- **多级桥链（PCIe 交换机）**：Stage B 现支持 InPlace/Move/逐级 Expand，保留各层 peer 桥窗口/占用，内层 sibling BAR 随迁，保存/写/读回/回滚覆盖整条链；拓扑不合法或链顶非根口零写拒绝。**多级链仅经 host/sim 测试（`sim/tests/rebar_chain.rs`），真机待测**。

### 现场证据

- **Z170-A + TU106 32G 明交棒首次成功（2026-12-16，6 轮现场迭代）**：最终 `rebar = 15/9`、`rebar_place_at = 0x2000000000/0x1000000000`、`rebar_then_tx` + `rebar_gop` + `reconnect = on`；父口 PF 窗口扩为 `[0x2000000000, 0x28020fffff]`，BAR1 32G @ `0x2000000000`，3 个同卡兄弟 BAR 重定位（`0xd0000000→0x2800000000`、`0xd2000000→0x2802000000`、`0xd2040000→0x2802040000`），逐项读回 OK；`placed ... expanded=true contained=true`；SS 解锁同 boot 全绿；Windows 设备管理器直接采用 BAR1 `2000000000-27FFFFFFFF`。业主现场核对显示时序一次成功、亮屏进入 Windows。
- **事务纪律现场对照**：前 4 轮分别触发规划器拒绝（`no legal placement`）、跨 function 拒绝、写后读回 MISMATCH 逐项回滚零写终态、sibling BAR provenance 拒绝；第 5/6 轮（同一 place.5 二进制，暗/明交棒）成功。第 5 轮还纠正了失败时仍打印成功串的日志缺陷（`rebar pair SKIPPED` / `written ... readback-verified` 区分）。
- **S4 连续恢复**：上述明交棒 32G 态连续两次 S4 休眠→恢复均正常（每轮 U 盘引导重放 Stage B 扩窗/放置 + pair + 解锁，日志全绿）；此前该机 `(SS+rebar)` 的 S4 恢复硬挂死随几何一致而消失。业主判读：**可以升级为正确彻底解决了 rebar 问题**。
- **设备管理器禁用回退修复确认（TU106，2026-12-17）**：此前 TU106（RTX 2070）在 ReBAR 解锁后，从设备管理器禁用显卡无法回退到 Microsoft 基本显示适配器，也无法从基本帧缓冲输出（屏幕失联）；根因定位为 BAR1 失配（解锁态 BAR1 几何与父桥窗口不一致）。在彻底执行 Stage B 搬家（`rebar_realloc = best-effort` 扩父口 PF 窗、迁移 BAR1 及同卡 sibling BAR、逐项读回）后，设备管理器禁用显卡能够回退到 Microsoft 基本显示适配器并从基本帧缓冲正常输出，该回退路径已完全确认修复。
- **`96GB/64GB` 钉池反例（2026-12-16）**：Z170-A 上 `rebar_place_at = 96GB/64GB` 的解析/规划/父窗与兄弟 BAR/XVE pair 读回全部“绿”，但 96 GiB 落在主机高 MMIO 解码池起点 128 GiB 之下（该机池为 `[0x2000000000, 0x3000000000)`）；`rebar_gop` 在 `connect_controller` 绑定 console 时首次访问 BAR1/framebuffer 即硬挂死（背光亮、CAD 无效），需完全断电恢复。据此新增 `_CRS` declared 64-bit 窗口反证，此类 pin 在写前即被拒绝；同时明确“配置读回全绿≠硬件解码成功”。
- **OVMF 负控**：`rebar_place_at` + 全部 Stage B 臂武装但无 NVIDIA GPU 时零 `REBAR-PLACE` 行、正常链载；坏 ini 值走 `INI-REFUSED` 零写；与 Stage A 无 GPU 负控同形（`docs/evidence/rebar-place-ovmf-1216/`）。

### 诚实边界

- **自动 `_CRS` ceiling 已实机确认**：根桥 `_CRS` 只读求值已在 TU106（RTX 2070）桌面机台通过整链现场回归：`rebar = auto` + `rebar_realloc = best-effort` 从 evaluated `_CRS`（Medium-confidence 64 GiB 高窗 `0x2000000000..0x2fffffffff`）取自动 ceiling，扩父口 PF 窗并迁移 3 个 sibling BAR，BAR1 落到 `0x2000000000`（8 GiB，`13/7`）；S4 休眠恢复重放该整链后双解锁（ReBAR + SS）全绿。此前 32G 明交棒/连续 S4 使用 `rebar_place_at` 手工 pin，本轮补齐了自动取 ceiling 路径的现场验证。
- 多级 PCIe 交换机链仅 host/sim 覆盖；真机拓扑待测。`32 位 sibling BAR >4G` 等守卫在真机的边界组合仍需更多样本。
- `rebar_place_at` 的 ceiling 是**操作者断言**，不是容量探测；钉错池会硬挂。`rebar_realloc = best-effort` 的 EFI 描述符也是当前分配值而非容量承诺，可能保守欠扩；无校验通过的高窗时 fail-closed。
- Stage B 是补救层而非通用默认路径：正确的 VBIOS/BIOS 分配仍是首选；Windows 枚举结果（Code 12/43/A5/亮屏与 BAR 几何）才是最终判据。`rebar_force` 仅诊断，可能挂死。
- 本版已在 G614JV（RTX 4060 笔记本）与 TU106（RTX 2070 桌面机台）完成全绿实机回归；上述 `v2.2.4-place.*` 均为历史归档实机实验。

## 三、其余增量与工具资产

### Loader / 资产 / 构建

- **ACPI / CRS / ReBAR 硬化**：描述符解析严格化（尾随 token、重复 `sha256`/`pick`、scan 档携带描述符一律拒）、`verify_edits` 溢出与 `len==0` 检查、多表两遍事务与逆序回滚、scan/dump 文件写入截断与逐条错误记录、无 GPU 枚举时不回退 bus-0 锚；只读 `_CRS` 受限 AML 求值器（Method/Name/NVS/OSYS，shape/RAM/OSYS 校验）；`reswin` 资源模板对齐 ACPI 6.4、多级桥链规划与 Turing VRAM rung 选择。
- **事务 / GOP / revive / config 硬化**：Stage B 写入与回滚事务化、native-GOP 重建与 console 恢复守卫、revive 路径、config 解析边界；移除死代码与仅测试 helper；`tx.ini` 新增/收紧了 `rebar_realloc`、`rebar_place_at`、`acpi_patch*`、`arm_seg*` 等键校验与冲突矩阵；`acpi_dump` 并入 scan、`rebar_fit`/`rebar_place`/`rebar_expand` 移除。
- **`assets` 解析硬化**：ELF/VBIOS/ROM 解析与 EFI 验证增加边界检查与尺寸上限；`tools/acpi_*` 扫描器/补丁生成器与 loader 的硬化语义对齐（未知谓词名按数据处理、`arm_seg` 语法/定位）。
- **maker**：GA10x 路由区间收紧到 `0x2200..=0x223f`；ini 与 legacy 配置文件形态严格隔离（两种形态不混用，legacy 需显式选择）；V67 payload provenance SHA-256 pins（issue #341）与配置/载荷检查。
- **CI**：新增/扩充 release/diag EFI 构建、QEMU smoke、maker copy-safety（bash+PowerShell）、supply-chain `cargo-deny` 检查；Pages 仅在页面/页面逻辑变化时部署；Rust 工具链恢复 stable；文档与兼容/FAQ/工具手册同步大修。
- 说明：`diag-unlock.py` 仍为 0.8.30 镜像；本版正式分发工具为下述 `ssdiag`/`falcgen`/`pe-sbat` 二进制。

### 工具

- **`ssdiag 0.8.31`（Windows）**：
  - Stage A `PLATFORM-*` 平台窗口预检块成为**默认输出**；`--platform-window` 参数已移除，传入时打印迁移提示并以退出码 2 拒绝（旧脚本请删除该参数）。
  - 新增逐卡 `PLATFORM-REBAR` 建议：按与 loader `rebar = auto` 同源的 usable-FB 探测，报告是否需要 ReBAR、目标 pair、InPlace/Move/Expand 可行性、最小 `rebar_realloc` 提示与 `recommend_auto`。
  - 修复：12-bit GB20x IFF 行范围解码；NVAPI `NvHandle` 改为指针宽度修复截断 ABI；BAR1 写差分探针重做（边界、防碰撞标记、跨点读、恢复失败检测/退出码）；MCFG 长度/总线范围/对齐/基址校验；BAR0 尺寸探测期间关闭内存解码并在恢复后校验；Blackwell `--reapply` 写前一概拒绝等。
  - 输出增强：config-space/inventory/USB4/POWER/PLATFORM 块着色、`CM_POWER_DATA` 系统状态映射。
- **`falcgen 0.3.3`（Windows + Linux）**：包含 v2.2.1 之后合入的 `--writes` 严格校验（拒绝畸形/空 token、多余逗号、多个 `=`、非法 hex、超过 32 位的值；接受可选 `0x` 与仅地址简写为 0；缺参干净退出）、在 gate lane 下使用自定义 `--writes` 时于 manifest/gate 描述标注 unproven、AD102 普通 `--writes` 必须恰好四条；原有四族金标/门控与 sim lane 保持。
- **`pe-sbat 0.1.0`（Windows + Linux）**：零依赖独立 crate，解析 PE32/PE32+，在镜像末尾追加 `.sbat` 节并最小化修改头，做语义/严格校验并计算 shim/MokManager PE 镜像哈希；已集成进 `make-secureboot-cert.ps1`（`-PeSbatPath`、自动发现、WSL objcopy 回退）与 `make-secureboot-cert.sh`（`--pe-sbat`）。Secure Boot 制证脚本同时合入 Route A/B/AB 自动化、hash-enrollment 变体、U 盘 staging 备份与拒绝覆写系统 ESP（除非 `--force`）。
- 工具版本实测：`ssdiag 0.8.31`（`-h` 头行）、`falcgen 0.3.3`（help 头行）、`pe-sbat 0.1.0`（`--version`）；`ssdiag --platform-window` 实际退出码 2 且输出移除提示。两个平台产物均以 `--locked` 构建（Windows 使用 MSVC，Linux 在 WSL 内构建）。

## 四、资产与校验

| 资产 | 说明 | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc1` | TX 门控事务版（1,357,312 B） | `201b0d53aa57d4eea024749bfec3ff7769a4aea5c0dccb980f456249fba60bde` |
| `BOOTX64.EFI.readonly.2.3.0-rc1` | 只读负控版（607,744 B） | `bb6ca8e2204deb7d8751dd80040198c1109929cdaab343959221075ec625966b` |
| `nv-uefi-unlocker-v2.3.0-rc1.zip` | maker 全家桶（8 成员，含 `EFI/BOOT/BOOTX64.EFI`） | `268a84f1ae4f555a796726fa732531da8d131cb8818e014c747e857e50b928b2` |
| `ssdiag-x86_64-windows-0.8.31.exe` | 系统内读写诊断（含 `throttlestop` feature） | `53fd6a284e3820646e0a0a03dcb09203e93d8e326629c9a78c9d13d8e999fd54` |
| `falcgen-x86_64-windows-0.3.3.exe` | payload 生成器（含 0.3.3 后合入的 `--writes` 校验） | `c2cd7532c070a346370d2c5877f9e08c68af4c27ca619c2ed5b814a4a870d184` |
| `falcgen-x86_64-linux-0.3.3` | payload 生成器（Linux） | `4f77143f29d473b11c5a0dcf994526cb042bef4cdc97c859f86156e64b8f605b` |
| `pe-sbat-x86_64-windows-0.1.0.exe` | 原生 `.sbat` PE 工具（Windows） | `e3699596ee0f68fe079226ca3d220e8b64d6bf2de686723f0367123b006b981a` |
| `pe-sbat-x86_64-linux-0.1.0` | 原生 `.sbat` PE 工具（Linux） | `d5df422953730730c3958173d93e1cce94403fde17c4da44831eb9dc530a7a80` |
| `make-secureboot-cert.ps1` | Secure Boot 制证/Route B 脚本（PowerShell） | `9ea00686797ea76f894ae6db918f59489fe2f7a378661aaa7ee429f3f01cccb0` |
| `make-secureboot-cert.sh` | Secure Boot 制证/Route B 脚本（bash） | `ceb8aaa3170291d94fccaf23700ce21e82f1556984c4d1f58d63f61a3a007426` |

`SHA256SUMS.2.3.0-rc1` 覆盖上表全部资产（不含自身）。`nv-uefi-unlocker-v2.3.0-rc1.zip` 的 8 个成员为 `LICENSE`、`README.md`、`SHA256SUMS.txt`、`assets-x86_64-linux`、`assets-x86_64-windows.exe`、`make-usbroot.ps1`、`make-usbroot.sh`、`EFI/BOOT/BOOTX64.EFI`；内层 `SHA256SUMS.txt` 覆盖其余 7 个成员，解压后 `sha256sum -c SHA256SUMS.txt` 全通过；zip 本体用 release 页的 GitHub 资产 digest 校验。

## 五、构建与验证记录

源码为 v2.3.0-rc1 tag 提交（本说明同提交）；发布验证包含 **G614JV（RTX 4060 笔记本）与 TU106（RTX 2070 桌面机台）的全绿实机回归**，以及下列主机/构建/工具/QEMU 门。

- **实机回归**：G614JV（RTX 4060 笔记本，AD107）与 TU106（RTX 2070 桌面机台）全绿通过；覆盖 ACPI 补丁/ReBAR Stage B 与 S4 休眠恢复重放（TU106：`_CRS` 自动 ceiling 整链 + 双解锁；G614JV：`D3` 档 S4 恢复全绿）。

- **工作区与工具测试**：`cargo xt --locked` → 484 passed / 0 failed / 1 ignored（工作区各 crate 与 sim 测试；`sim` 177 项含 ACPI scan/patch/CRS、ReBAR place/chain 等）；`cargo build --release --locked` 成功。`falcgen --locked` → 45 passed / 29 ignored（均按预期需本地解密资产）；`pe-sbat --locked` → 22 passed；`ssdiag --locked` → 72 passed（默认与 `--features throttlestop` 两套均 72 passed）；Python unittest → 103 tests OK。
- **EFI 构建门**：`cargo efi --locked` → **0 warning**，`check_efi.py` 退出码 2（`VERDICT: read-only build`，607,744 B）；diag 构建 → 退出码 3（1,106,432 B）；`cargo efi-tx --locked` → **0 warning**，`check_efi.py` 退出码 0（`VERDICT: TX build (gated artifact)`，1,357,312 B）。两个正式 EFI 产物均含 `2.3.0-rc1` 版本串、无 `2.2.4-place` 残留；banner 自报 `nv-uefi-unlocker v2.3.0-rc1`；新 TX 二进制中非 D0 拒绝串（`REBAR: REFUSED before write - entry PMCSR` / `REBAR-SCAN: REFUSED before write - entry PMCSR`）均 0 命中。
- **QEMU/OVMF 负控**：`python tools/qemu_smoke.py --loader release/BOOTX64.EFI.readonly.2.3.0-rc1 --timeout 90` → PASS（`[ok] read-only banner`、`[ok] enumerate phase`、`[ok] no-GPU negative control`、`[ok] final line`）。
- **maker 安全测试**：fixture 生成 + `bash tools/maker-tests/test-install.sh` → `ALL SH INSTALL HARNESS TESTS PASSED`；`pwsh -NoProfile -File tools/maker-tests/test-copy.ps1` → `ALL COPY HARNESS TESTS PASSED`；`powershell -NoProfile -File tools/maker-tests/parse-maker.ps1` → `PS1 SYNTAX OK` / `SH SYNTAX OK`。
- **工具构建与自报版本**：Windows `assets`/`ssdiag`（release + throttlestop）/`falcgen`/`pe-sbat` 与 WSL Linux `assets`/`falcgen`/`pe-sbat` 均 `--locked` 构建成功；`ssdiag 0.8.31`、`falcgen 0.3.3`、`pe-sbat 0.1.0` 版本实测如上；`ssdiag --platform-window` 退出码 2；zip 内外层 SHA-256 校验均通过。
- **供应链门**：本机无 `cargo-deny 0.22.3`；由 push 后 GitHub Actions 的 supply-chain job（四个 manifest）验证，若 CI 失败则中止/撤回本 pre-release。

## 六、升级、回滚与已知边界

- **升级**：只换 U 盘 `EFI/BOOT/BOOTX64.EFI` 为 `BOOTX64.EFI.2.3.0-rc1`，或直接用 `nv-uefi-unlocker-v2.3.0-rc1.zip` 里的同一文件；`v2.2.1` 的资产集（booter/GSP/载荷）继续可用，无需重制盘。启用 Secure Boot 的机器需要给新 EFI 重新签名（或走固件按文件信任路线）；不要混用旧签名文件。
- **新配置键与旧配置**：`acpi_patch`/`acpi_patch_method`/`arm_seg`、`rebar_realloc`/`rebar_place_at`/`rebar_then_tx` 及逐 GPU 映射等为新版配置；回滚到 v2.2.1 前请从盘上移除这些键/描述符文件（以及 `rebar_fit`/`rebar_place`/`rebar_expand` 旧键残留），避免新版定义的键在旧版上只产生 unknown-key 警告或造成配置形态混淆。`acpi_patch = auto`、`rebar_fit`、`rebar_place`、`rebar_expand` 在本版属已移除/拒收形态；旧描述符/旧 marker 不生效，需按 `docs/tx-ini.md` 迁移。
- **ssdiag 迁移**：`--platform-window` 已移除，Stage A `PLATFORM-*` 块现在默认输出；旧脚本删除该参数即可。`PLATFORM-*` 的 `_CRS` 静态提示与 loader 运行时求值器不同源，最终放置请以 loader 日志和 Windows 枚举为准。
- **回滚**：换回 `BOOTX64.EFI.2.2.1` 并移除上述新配置键/描述符即可；ACPI 补丁与 Stage B ReBAR 均为易失运行时修改，断电/重启且不加载新版 loader 即恢复固件原状（若曾误钉错误 ceiling 导致硬挂，完全断电后走正常引导恢复；不要在同会话重试）。
- **沿用 v2.2.1 的已知边界**：Windows 交棒后 RTD3/电源事件回锁（按 FAQ 的 Nvidia-only + `EnableRuntimePowerManagement=0` 两条路处理）；EBS-watch 启动色块是 marker 提示而非花屏；S4/组合路径在不同平台的行为仍需实测；TU11x OS 接受度仍待 16 系硅验证；EBUSY 拒绝保持暗交棒。
- **本版新增边界**：`arm_seg` 尚未在 Y9000K/其他混合本完成实机热切换联合验证，且不覆盖隐式 `_PR3`/`_PS3`/`GC6I`；自动 `_CRS` ceiling 已在 TU106 2070 桌面机台验证（含 S4 恢复双解锁全绿）；多级 PCIe 交换机链仅 host/sim；`rebar_place_at` 必须逐机测量，96GB/64GB 反例证明配置读回全绿≠解码成功；ACPI 补丁/Stage B 效果易失、每引导重放，不是持久固件修改。pre-release 面向验证与回传日志，不建议作为唯一稳定依赖。

---

## 附：与 v2.2.1 的关系

自 v2.2.1 以来共有 105 个非 merge 提交，覆盖 ACPI 自动补丁/精细手术、ReBAR Stage B、工具与硬化、文档与证据归档。v2.2.1 的历史说明与资产保持不变，仍为最新稳定版；本版是其上的候选 pre-release 载体，验证通过后再考虑转正。历史实验目录（`docs/evidence/acpi-*`、`ad107-28e0-*`、`rebar-place-*`、`y9000k-*`、`tu106-*` 等）保留原始日志与判读，发布准备未改写任何历史证据。

---

# v2.3.0-rc1 — Pre-release: hybrid-mode ACPI auto patch + fully relocatable ReBAR (Stage B)

**This is a candidate pre-release after v2.2.1 (2026-12-08).** GitHub marks it as a Pre-release; **the latest stable release is still v2.2.1**. The two headline features are the **hybrid-mode ACPI auto patch** and **fully relocatable ReBAR (Stage B)**. Both modify runtime memory/PCI configuration only in the EFI stage: they **do not flash firmware, do not alter NVRAM, and do not change the basic asset format**; their effects are volatile and replayed on every boot. The development build identifiers `v2.2.3-acpi.*` (2026-12-12 through 12-16) and `v2.2.4-place.*` (2026-12-16) are all consolidated into this release and are no longer distributed separately.

Release preparation has passed **all-green regression on both the G614JV (RTX 4060 laptop, AD107) and the TU106 (RTX 2070 desktop bench)**; host tests, build gates, the QEMU/OVMF GPU-less negative control, and tool version/exit-code checks also pass. As a pre-release, this version carries no stable-release guarantee.

**In-place refresh 2026-12-17**: all assets of this pre-release were refreshed in place (the previous assets are superseded; use the hashes on this page): the read-only/TX build warnings are fixed (`cargo efi --locked` and `cargo efi-tx --locked` now emit zero warnings), and the ReBAR arm's PMCSR non-D0 entry refusal gate was removed — on Z170-A the same BAR configuration must be replayed before hibernate and on resume for Windows to boot, so S4 resume must never skip the pair/Stage B.

Assets: `BOOTX64.EFI.2.3.0-rc1` (gated TX transaction build), `BOOTX64.EFI.readonly.2.3.0-rc1` (read-only negative-control build), `nv-uefi-unlocker-v2.3.0-rc1.zip` (8-member maker kit, **ssdiag not included** — antivirus false-positive isolation policy), `ssdiag-x86_64-windows-0.8.31.exe`, `falcgen-x86_64-windows-0.3.3.exe` + `falcgen-x86_64-linux-0.3.3`, `pe-sbat-x86_64-windows-0.1.0.exe` + `pe-sbat-x86_64-linux-0.1.0`, and the two Secure Boot certificate scripts (`make-secureboot-cert.ps1` / `.sh`). Verify with `SHA256SUMS.2.3.0-rc1`; the zip also contains an inner `SHA256SUMS.txt`. English full text follows the Chinese section in this release body.

---

## 1. Hybrid-mode ACPI auto patch (headline)

**Problem addressed**: on hybrid laptops the discrete GPU can lose its volatile unlock after Windows starts through ACPI D3cold/GC6 power-down paths (issue #331 and others). This release applies an **equal-length, volatile** ACPI table patch to the in-memory DSDT/SSDT in the EFI stage before drivers load: it does not touch flash, NVRAM, or any firmware file on disk. Firmware POST rebuilds the original tables every boot, so the patch must be replayed on each boot and disappears on power-off/reboot.

### Modes and configuration

- **`acpi_patch = scan | patch | all | D3 | GC6`** (`d3`/`gc6`/`ALL` are accepted in any case): the old `auto` name is removed and fail-closed rejected; the `v2.2.3-acpi.6` development `auto` tier corresponds to this release's descriptor-free `all` tier.
  - **`scan` (read-only)**: classifies the active runtime table set with full GPU-BDF anchoring (rules a/b/c), writes the report to `\acpi-scan.txt`, and emits it line-by-line into `loader.log`; after CONFIRM it also dumps the raw DSDT/all SSDTs and a keyword index into `\acpi\` (`dsdt.aml`, `ssdt-NN.aml`, `index.txt`). The former `acpi_dump` / `\tx-acpi-dump.txt` control arm is merged into this tier and removed. `scan` needs no hash pins; no GPU/no anchor is fail-closed.
  - **`patch`**: descriptor tier. It pins the full table SHA-256 (a drifted table causes `REFUSED` with zero writes) and supports raw offset edits, the `edit method` v2 locator form, and the `edit call` L1 call-edge form. On the host, `tools/acpi_patch_gen.py --from-scan` converts a scan report into a descriptor mechanically.
  - **`all` / `D3` / `GC6` (descriptor-free write tiers)**: perform scan → classify → equal-length `Return(0)+NoOp` patch in the same boot without a descriptor file. `all` patches every classified target; `D3` patches only rule-a/b (`PowerResource._OFF` and disconnect helpers); `GC6` patches only rule-c (`GC6I`). The last two are single-path ablation tiers.
  - With no `acpi_patch` key and no `\tx-acpi-patch.txt` file the entire arm is inert: no scan, no dump, no `\acpi\` directory or dump file is created. A tier/mode disagreement between the key and the descriptor `mode` line, or illegal descriptor lines, is refused with zero table writes and zero GPU writes.
- **`acpi_patch_method = full_nop | arm_seg | arm_seg:<SEG>[,<SEG>...]`** (descriptor-free write tiers only):
  - `full_nop` (default): entire method replaced with equal-length `Return(0)+NoOp`.
  - `arm_seg`: L1 call-edge surgery. The target disconnect method body is preserved; only **standalone zero-argument call statements** to the target method are replaced with an equal-length AML `NoOp`. Bare `arm_seg` builds the call graph automatically: `_EJ0`..`_EJ9` under a strong `_ADR` anchor and their call closure are treated as explicit and their call edges preserved; all other ambient call edges are cut. You can also pin a caller NameSeg list with `arm_seg:<list>` or the separate `arm_seg = ...` key (e.g. `_PS3,VDOF,NVJT`).
  - `arm_seg` emits explicit warnings about its boundary: it only covers **AML call sites** and cannot remove ACPI-core implicit `PowerResource._OFF` triggers (`_PR3`/`_PS3` resource callbacks) or OS direct evaluation of `GC6I`; rule-a/rule-c targets print `IMPLICIT ENTRY: ... arm_seg covers AML call sites only`. Expression/argument calls, residual ambient reachability, call-graph ambiguity/cap overflow, unmatched list entries, or exceeding `MAX_EDITS` all fail closed with zero writes.
- **S0 hot-switch read-only warning arm**: after classify, `scan` builds the explicit call graph rooted at `_EJ*` under the strong anchor and reports `CALLER`, `EXPLICIT EDGE`, `EXPLICIT CHECK`, and `EXPLICIT RESULT`. If `full_nop` would cut an explicit eject path it prints `WARN HOTSWITCH: ... hot-switch to iGPU may FAIL under full_nop baseline` (write tiers print the same warning but do not block writing). On G614JV the `_EJ0 → PEG1.POFF` path bypasses `PXP_._OFF`/`GC6I`, so no conflict warning fires; on Y9000K `_EJ0 → PXP._OFF` crosses a target and the warning fires.

### Safety gates and transaction discipline

- **Strong `_ADR` anchor**: only full ACPI paths anchored by the GPU BDF are used; weak/no anchor is visible to read-only scan but never written; with no NVIDIA GPU enumerated, bus 0 is never used as a fallback anchor — the arm refuses.
- **Verify-all-before-write**: descriptor and descriptor-free write tiers first verify old bytes and bounds for all target tables (`checked_add`, length/overlap/header/checksum-byte protection); any failure is a zero-write refusal. Then each table is applied and verified by read-back (new bytes in place, signature untouched, whole-table checksum zero). If any table read-back fails, all tables already written in this boot are rolled back in reverse order and each restored table is verified against its pre-write whole-table SHA-256; failure of rollback verification halts instead of entering Windows.
- **Interactive gating**: all ACPI scanning/dumping/writing runs only after CONFIRM=Proceed; multi-table transactions and descriptors generated by `acpi_patch_gen.py --from-scan` can be validated on OVMF/sim refusal paths before field use.
- **Hard limits and rules**: method body window 2 B–1024 B, `MAX_EDIT_BYTES=1024`, method scan cap 8192; hitting target/edit caps or classify truncation is rejected before tier filtering; duplicate candidates overlapping in one table are refused; table header/checksum byte at offset 9 is not editable (loader recomputes the checksum); `mode scan/all/d3/gc6` carrying any `table`/`sha256`/`edit` line is rejected.

### Field evidence (all from archived real-hardware logs)

- **TU106 desktop first patch round (staged 2026-12-12 / patch round 2026-12-13)**: `ssdt-02` (OEM id `PegSsdt`), method `PG00._OFF`, 25-byte body `0x5df..0x5f8` was replaced with `Return(0)+NoOp`; `ACPI-PATCH: PASS ... verified by read-back` + `FINAL 1/1`. The unlock transaction in the same boot was unchanged, and in-OS ssdiag reported `UNLOCKED` with canary intact. That desktop has no runtime D3cold, so this round proved the mechanism and transaction discipline rather than a behavioral change; its runtime ACPI table matched the November archive bit-for-bit.
- **G614JV (ASUS ROG Strix G614JV, AD107 `10de:28e0`, hybrid) S4 retention**: the two-target descriptor round patched `RplSBTbt` `PXP_._OFF` (357 B) and `Opt2Tabl` `GC6I` (133 B) with `FINAL 2/2`. After hibernate (S4) from the patched session and resuming through the USB loader (replaying unlock + patch), **both the ACPI patch and the unlock were retained in-OS** (previously this machine always lost the unlock on hybrid hibernate resume). The owner's verdict is the success evidence; the prerequisite is that the hiberfile was created by a patched session (performed after `powercfg /h off` + `/h on` to clear the old hiberfile, reboot, then hibernate).
- **G614JV descriptor-free `all` tier single-boot first test (v2.2.3-acpi.6)**: with no descriptor on the stick, 19 DSDT/SSDT tables were walked → 2 targets `PASS` read-back → `FINAL 2/2`; the two post-write table hashes matched the descriptor round bit-for-bit, then bootmgfw was chain-loaded normally. Owner verdict: "succeeded on the first try".
- **G614JV hot-switch channel retained (field observation)**: under the auto/full_nop mode, GHelper's ASUS System Control Interface pure-iGPU hot switch still works; the dGPU disappears correctly from Device Manager (real power-off), and switching back to hybrid reads `not_unlocked` (full power cycle occurred). The hot-switch path uses the sibling method `_EJ0 → PEG1.POFF` and bypasses the no-op'd `PXP_._OFF`/`GC6I`, so it is orthogonal to the patch.
- **G614JV D3-only ablation (v2.2.3-acpi.8)**: `acpi_patch = D3` hits/no-ops only `RplSBTbt` `PXP_._OFF` and leaves `Opt2Tabl` `GC6I` factory-original; S4 resume has been verified all-green, confirming that G614JV's power-off is caused by D3 (`PXP_._OFF`; `GC6I` is not required).
- **GCOFF TDR attribution correction**: a TDR event on 2026-12-15 was initially suspected to involve GCOFF/ACPI patch; the owner later confirmed it came from the neighboring NVOC project's DirectMeasure V3 struct experiment crash and was **unrelated to GCOFF or this repository's ACPI patch**. The `v2.2.3-acpi.7` capability-gate scheme based on that misdiagnosis was fully reverted; the baseline is back to `v2.2.3-acpi.6` `all` (this release's `all`) plus `D3`/`GC6` ablation tiers.
- **Y9000K (#331, Lenovo Legion Y9000K 2022 / GA104S `10de:2460`, hybrid)**: the final v2 descriptor (3 edits: `PXP._OFF` + `PEG1.POFF` in ssdt-0a, and the hybrid-variant `GC6I` in ssdt-0c) reached `FINAL 2/2` on the third field run (ssdt-0a reported `2 edit(s)`), and post-patch hashes matched the local pre-synthesis bit-for-bit. Hybrid in-OS ssdiag at 10s/70s/190s read `UNLOCKED + CANARY: intact` all three times; after ≥3 lid-sleep/wake cycles it was still UNLOCKED with loader.log still `FINAL 2/2`; deleting the marker and restoring BootOrder gave a clean rollback to `NOT_UNLOCKED + canary cleared`. The hybrid-mode D3 relock (#331) was thus closed.
- **Y9000K hot-switch boundary**: its pure-iGPU hot-switch chain is `WMI → DSDT WMAA/HTPL → PEGP._EJ0 → PXP_._OFF → POFF`. With `full_nop` no-op'ing `PXP_._OFF`/`PEG1.POFF`, pure-iGPU switching fails; on Y9000K there is still a trade-off between "keep the unlock" and "real dGPU power-off for pure iGPU". This release's `acpi_patch_method = arm_seg` L1 primitive resolved 13 cuttable ambient call edges in the 19-table real corpus and preserved the `_EJ0` explicit closure in host tests, but **has not yet been jointly validated for hot-switch + unlock on real Y9000K hardware**; it also does not cover implicit `_PR3`/`_PS3` or direct `GC6I` evaluation, so it cannot be claimed to solve that trade-off alone.
- **OVMF smoke**: with no NVIDIA GPU, `all`/`scan`/`patch` wiring, tier conflicts, descriptor misuse, and other refusal paths all fail closed with zero table writes (`docs/evidence/acpi-auto-ovmf/`, `acpi-patch-tiers-ovmf/`, `acpi-scan-merge-ovmf/`); positive write paths are covered by sim/host goldens and the field logs above.

### Honest boundaries

- ACPI patch matching is **per machine/table set**: descriptors pin the whole-table hash; descriptor-free classification relies on the strong `_ADR` anchor and rule signatures. Table-set changes (BIOS update, different display mode/model) end in `REFUSED`/`TableNotFound` with zero writes and require a fresh dump and re-pin.
- Field samples are still centered on G614JV AD107, Y9000K GA104S, and the TU106 desktop; AML shapes, EC autonomous power-down, and shared-state side effects on other OEMs need per-machine ablation. Joint effects of `arm_seg`, `D3`, and `GC6` also need a larger sample.
- The patch edits runtime memory tables and is **not persistent**; other Windows-side reset/power paths (RTD3, EBS, S4, etc.) still follow the FAQ boundaries.

## 2. ReBAR Stage B: fully relocatable (headline)

**Problem addressed**: when firmware gives BAR1 a small aperture, low base, or fragmented window, earlier releases could only write the XVE pair or pin a pool manually. This release performs complete BAR1 relocation and parent-bridge window reallocation in the EFI stage so Windows enumeration directly adopts the EFI-configured geometry. Stage B is a runtime repair when the window exists or can be expanded, not a replacement for correct VBIOS/BIOS setup.

Previously, after a ReBAR unlock on the TU106, disabling the GPU in Device Manager could not fall back to the Microsoft Basic Display Adapter / basic framebuffer output; the root cause was BAR1 mismatch. After this release fully executes the Stage B relocation on the TU106 bench (parent PF window expansion + BAR1/sibling BAR relocation + per-item read-back), this Device Manager disable fallback is also fully confirmed fixed (see field evidence below).

### Configuration and behavior

- **`rebar_realloc = shift-only | best-effort`** (ini-only):
  - `shift-only`: find an aligned hole inside the live parent window for InPlace/Move only, with **zero bridge writes** and no ceiling; if no hole fits, refuse with zero writes; conflicts with `rebar_place_at`.
  - `best-effort`: one read-only planning pass picks the least invasive **InPlace** (write pair only) → **Move** (write BAR1 configuration only, zero bridge writes) → **Expand** (may rewrite the parent root-port/bridge prefetch window `0x24/0x26/0x28/0x2c` using disable-first ordering to fit the target aperture). The requirement is **OS demand = max(select, advertise-top)** (`11/9` = 32 GiB, `13/7` = 8 GiB, `15/9` = 32 GiB, etc.), not select alone.
  - Expand dance: save GPU/BAR1/bridge cmd+PF and every relocated sibling BAR → clear MEM|BME → disable bridge MSE → disable-first window write → write BAR1 high dword then low → verify each read-back → restore decode. Any failure rolls back everything and verifies; rollback verification failure halts before Windows. Placement, pair, witness, and mask share **one transaction scope**, so failures roll back the same saved transaction.
  - Pre-dance guards: 32-bit sibling BAR target >4G, invalid cross-chain topology/root-port check, BAR bookkeeping vs live config type-bit mismatch, or live window differing from the planning snapshot are all zero-write refusals; refusal before pair write is a zero-write `Refused`.
- **`rebar_place_at = <base>/<len>` (or `<bdf>=<base>/<len>` mapping)**: operator-pinned host decode-pool ceiling; each side accepts `0x<hex>` or binary `GB`/`MB` sizes (`128GB/64GB` = `0x2000000000/0x1000000000`). It can be pinned per BDF; `bdf=0/0` means no ceiling pin for that card; conflicts with `rebar_realloc = shift-only`. **`rebar_place_at` is not a universal constant; measure per machine**. Pinning a pool the hardware does not decode puts BAR1 into a black hole (configuration read-back still looks all green; Windows enumeration gives Code 12/43/A5/black screen, or a hard hang at GOP console binding).
- **Ceilings and `_CRS` evaluation**: `best-effort` auto-ceiling uses the prefetchable EFI root-bridge descriptor or a read-only AML-evaluated `_CRS` pool (`loader/src/acpi_crs_core.rs`; supports NVS `M64B/M64L` fields and the Windows `OSYS=0x07DF` override, validated by shape/RAM/OSYS; prefetchable = High, non-prefetchable = Medium, both are auto-ceiling candidates). Static-template fallback is capped at Medium/log-only and **never enters** Stage B; if neither source yields a valid high window, fail closed. If evaluation produces a shape-valid declared 64-bit memory window (including non-prefetchable), a `rebar_place_at` pin must lie completely inside one of those windows or it is refused before any write.
- **`rebar = auto` (ini-only)**: probes each card's usable FB read-only and selects the **smallest power-of-two rung covering all VRAM**, with select and advertise-top on the same rung (8G→`13/7`, 12G→`14/8`, 20G→`15/9`); GA/Ada read `0x1183a4`, Turing reads `0x100ce0`. With no source, only explicit `fb_gb` is accepted; otherwise `REBAR-AUTO: REFUSED` skips with zero rebar writes (`rebar_then_tx` still continues the unlock transaction). There is no silent downgrade and no same-session retry. `auto` only chooses the pair and does not assume bridge-window write permission; expansion still requires explicit `rebar_realloc = best-effort`.
- **Multi-GPU mapping and size syntax**: `rebar`, legacy `\tx-rebar.txt`, and `rebar_place_at` support per-card `<bdf>=...` mapping, comma-separated or repeated lines, a default entry, and `bdf=0/0` skip; matching uses PciIo-enumerated BDFs and is not limited by the TX unlock generation table (a GPU that cannot run TX can still be a ReBAR target). Both sides of `rebar` and `rebar_place_at` accept `MB`/`GB`; legacy markers keep the decimal contract and are strictly parsed (malformed/out-of-range = `REBAR-MARKER: REFUSED`, zero writes). `rebar = read` + `rebar_then_tx` runs the read-only probe and then falls through to the unlock transaction in the same boot.
- **Combined-path defaults**: active pair/auto arms default to `rebar_then_tx = on`, and `reconnect` defaults to on; the combined path performs only one native-GOP rebuild at the TX tail and restores the console. `rebar_gop` controls only the intermediate bright handoff of the rebar-only arm (default on when `rebar_then_tx = false` / `\tx-rebar-only.txt`; `rebar_gop = false` makes it dark). Legacy `rebar_place` / `rebar_expand` / `rebar_fit` keys and `\tx-rebar-place.txt` markers are removed (old keys are `INI-REFUSED` with zero writes; old markers have no effect). `sbr_gpu` is now built into every rebar arm (XVE-page reset-gated SBR).
- **Safety rails**: **there is no PMCSR non-D0 entry refusal gate** — on Z170-A the same BAR configuration must be replayed before hibernate and on resume for Windows to boot, so pair, Stage B, and `rebar = scan` all run normally on sleep-resume/fast-startup entries (the old gate was removed 2026-12-17; the unlock transaction in `rebar_then_tx` still requests and verifies D0 in its own `pm_preflight`). BAR1 alignment uses `floor = base & !(size-1)` and rejects only `floor==0` (removing the old over-strict divisibility false positive). `rebar_force` is only a total-force diagnostic arm (skips Stage B/floor/supported-mask guards; may hang — full power-off required, never retry in the same session). Unsupported rungs or Stage B refusal trigger rollback, with no automatic downgrade.
- **Multi-level bridge chains (PCIe switches)**: Stage B supports InPlace/Move/per-level Expand, preserves peer bridge windows/occupancy at each level, migrates inner sibling BARs, and saves/writes/reads back/rolls back the whole chain; invalid topology or a top-of-chain non-root port is a zero-write refusal. **Multi-level chains are validated only on host/sim (`sim/tests/rebar_chain.rs`), real hardware pending.**

### Field evidence

- **Z170-A + TU106 32G bright-handoff first success (2026-12-16, six field rounds)**: final configuration `rebar = 15/9`, `rebar_place_at = 0x2000000000/0x1000000000`, `rebar_then_tx` + `rebar_gop` + `reconnect = on`; the parent PF window expanded to `[0x2000000000, 0x28020fffff]`, BAR1 32G @ `0x2000000000`, three same-card sibling BARs relocated (`0xd0000000→0x2800000000`, `0xd2000000→0x2802000000`, `0xd2040000→0x2802040000`), each read-back OK; `placed ... expanded=true contained=true`; the SS unlock in the same boot was all green; Windows Device Manager directly adopted BAR1 `2000000000-27FFFFFFFF`. The owner checked the display sequence once: bright enter Windows.
- **Field comparison of transaction discipline**: rounds 1–4 hit planner refusal (`no legal placement`), cross-function refusal, post-write read-back MISMATCH followed by per-register rollback to a zero-write final state, and sibling-BAR provenance refusal. Rounds 5/6 used the same place.5 binary (dark/bright) and succeeded. Round 5 also fixed the logging defect that printed a success string on failure (now `rebar pair SKIPPED` vs. `written ... readback-verified`).
- **S4 consecutive resume**: the bright-handoff 32G state survived two consecutive S4 hibernate→resume cycles normally (each boot replayed Stage B expansion/placement + pair + unlock through the USB loader, all green). The previous `(SS+rebar)` S4 resume hard hang on this machine disappeared once the geometry matched. Owner verdict: **this properly and completely solves the ReBAR problem**.
- **Device Manager disable fallback fix confirmed (TU106, 2026-12-17)**: previously, after a ReBAR unlock on the TU106 (RTX 2070), disabling the GPU in Device Manager could not fall back to the Microsoft Basic Display Adapter or output from the basic framebuffer (display lost); the root cause was BAR1 mismatch (the unlocked BAR1 geometry did not match the parent-bridge window). After fully executing the Stage B relocation (`rebar_realloc = best-effort` expands the parent PF window, relocates BAR1 and same-card sibling BARs, and reads back every item), disabling the GPU in Device Manager now falls back to the Microsoft Basic Display Adapter and outputs normally through the basic framebuffer; this fallback path is fully confirmed fixed.
- **`96GB/64GB` pin counterexample (2026-12-16)**: on Z170-A, `rebar_place_at = 96GB/64GB` parsed/planned/expanded and read back the parent window, sibling BARs, and XVE pair all "green", but 96 GiB lies below the host high-MMIO decode pool start of 128 GiB (that machine's pool is `[0x2000000000, 0x3000000000)`). `rebar_gop` hard-hung at the first BAR1/framebuffer access when `connect_controller` bound the console (backlight on, CAD invalid), requiring full power-off. This led to the `_CRS` declared 64-bit window cross-check that now refuses such pins before any write, and to the explicit rule that "configuration read-back all green ≠ hardware decode success".
- **OVMF negative control**: with `rebar_place_at` + all Stage B arms armed but no NVIDIA GPU, zero `REBAR-PLACE` lines and normal chain-load; malformed ini values give `INI-REFUSED` with zero writes; same shape as the Stage A GPU-less negative control (`docs/evidence/rebar-place-ovmf-1216/`).

### Honest boundaries

- **Automatic `_CRS` ceiling is field-confirmed**: read-only root-bridge `_CRS` evaluation has now passed full-chain live regression on the TU106 (RTX 2070) desktop bench: `rebar = auto` + `rebar_realloc = best-effort` took its automatic ceiling from evaluated `_CRS` (Medium-confidence 64 GiB high window `0x2000000000..0x2fffffffff`), expanded the parent PF window and relocated 3 sibling BARs, placing BAR1 at `0x2000000000` (8 GiB, `13/7`); after S4 hibernate resume replayed the full chain, the dual unlock (ReBAR + SS) was all-green. The earlier 32G bright handoff/consecutive S4 runs used a manual `rebar_place_at` pin; this round closes the automatic-ceiling path on real hardware.
- Multi-level PCIe switch chains are covered only on host/sim; real topologies are pending. Guards such as `32-bit sibling BAR >4G` also need more field combinations.
- A `rebar_place_at` ceiling is an **operator assertion**, not a capacity probe; a wrong pool hangs. The EFI descriptor used by `rebar_realloc = best-effort` is likewise a current allocation value, not a capacity promise, and can be conservatively small; with no validated high window it fails closed.
- Stage B is a remediation layer, not a universal default: correct VBIOS/BIOS assignment remains preferable; Windows enumeration (Code 12/43/A5, lit display, BAR geometry) is the final verdict. `rebar_force` is diagnostic only and may hang.
- This release completed all-green live regression on the G614JV (RTX 4060 laptop) and TU106 (RTX 2070 desktop bench); all `v2.2.4-place.*` rows above are archived field experiments.

## 3. Other changes and tool assets

### Loader / assets / build

- **ACPI / CRS / ReBAR hardening**: strict descriptor parsing (trailing tokens, duplicate `sha256`/`pick`, descriptor lines in scan tiers all rejected), `verify_edits` overflow and `len==0` checks, two-pass all-or-nothing multi-table transactions with reverse rollback, file truncation and per-error logging for scan/dump writes, and no bus-0 anchor fallback without GPU enumeration; restricted read-only `_CRS` AML evaluator (Method/Name/NVS/OSYS with shape/RAM/OSYS validation); `reswin` resource templates aligned with ACPI 6.4, multi-level bridge planning, and Turing VRAM rung selection.
- **Transaction / GOP / revive / config hardening**: Stage B writes and rollback made transactional, native-GOP rebuild and console-restore guards, revive path, config parsing boundaries; dead code and test-only helpers removed; `tx.ini` gained/tightened validation and conflict matrices for `rebar_realloc`, `rebar_place_at`, `acpi_patch*`, `arm_seg*`, etc.; `acpi_dump` merged into scan; `rebar_fit`/`rebar_place`/`rebar_expand` removed.
- **`assets` parser hardening**: bounds checks and size limits for ELF/VBIOS/ROM parsing and EFI validation; `tools/acpi_*` scanner/patch generator aligned with loader hardening semantics (unknown predicate names treated as data, `arm_seg` syntax/locators).
- **maker**: GA10x routing range narrowed to `0x2200..=0x223f`; ini and legacy config file shapes strictly isolated (never mixed; legacy requires explicit selection); V67 payload provenance SHA-256 pins (issue #341) and config/payload checks.
- **CI**: expanded release/diag EFI builds, QEMU smoke, maker copy-safety (bash + PowerShell), and supply-chain `cargo-deny` checks; Pages deploys only on page/page-logic changes; Rust toolchain back to stable; docs, compatibility, FAQ, and tool manuals refreshed.
- Note: `diag-unlock.py` remains an 0.8.30 mirror; the formally distributed tools in this release are the `ssdiag`/`falcgen`/`pe-sbat` binaries below.

### Tools

- **`ssdiag 0.8.31` (Windows)**:
  - The Stage A `PLATFORM-*` platform-window preflight block is now **part of the default output**; `--platform-window` was removed and, when passed, prints a migration message and exits with code 2 (remove the flag from old scripts).
  - Added per-card `PLATFORM-REBAR` advice using the same usable-FB probe sources as the loader's `rebar = auto`: reports whether ReBAR is needed, the target pair, InPlace/Move/Expand feasibility, the minimal `rebar_realloc` hint, and `recommend_auto`.
  - Fixes: 12-bit GB20x IFF row-range decoding; NVAPI `NvHandle` changed to pointer width to fix truncated ABI; BAR1 write-differentiate probe reworked (bounds, collision-free markers, cross-point reads, restore-failure detection/exit code); MCFG length/bus-range/alignment/base validation; memory decode disabled during BAR0 size probe with restore verification; Blackwell `--reapply` always refused before writes, etc.
  - Output enhancements: coloring for config-space/inventory/USB4/POWER/PLATFORM blocks and `CM_POWER_DATA` system-state mapping.
- **`falcgen 0.3.3` (Windows + Linux)**: includes the post-v2.2.1 `--writes` strict validation (rejects malformed/empty tokens, stray commas, multiple `=`, invalid hex, and values above 32 bits; accepts optional `0x` and address-only shorthand as value 0; missing arguments exit cleanly), marks custom `--writes` under gate lanes as unproven in the manifest/gate description, and requires plain AD102 `--writes` to contain exactly four writes; the existing four-family goldens/gates and sim lanes are preserved.
- **`pe-sbat 0.1.0` (Windows + Linux)**: zero-dependency standalone crate that parses PE32/PE32+, appends a `.sbat` section at the image end with minimal header changes, performs semantic/strict verification and computes the shim/MokManager PE image hash. It is integrated into `make-secureboot-cert.ps1` (`-PeSbatPath`, auto-discovery, WSL objcopy fallback) and `make-secureboot-cert.sh` (`--pe-sbat`). The Secure Boot certificate scripts also include Route A/B/AB automation, a hash-enrollment variant, USB staging backup, and refusal to overwrite the system ESP (unless `--force`).
- Verified tool versions: `ssdiag 0.8.31` (first `-h` line), `falcgen 0.3.3` (help header), `pe-sbat 0.1.0` (`--version`); `ssdiag --platform-window` actually exits with code 2 and prints the removal message. Both platform builds were built with `--locked` (Windows MSVC; Linux inside WSL).

## 4. Assets and verification

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc1` | Gated TX transaction build (1,357,312 B) | `201b0d53aa57d4eea024749bfec3ff7769a4aea5c0dccb980f456249fba60bde` |
| `BOOTX64.EFI.readonly.2.3.0-rc1` | Read-only negative-control build (607,744 B) | `bb6ca8e2204deb7d8751dd80040198c1109929cdaab343959221075ec625966b` |
| `nv-uefi-unlocker-v2.3.0-rc1.zip` | Maker kit (8 members, includes `EFI/BOOT/BOOTX64.EFI`) | `268a84f1ae4f555a796726fa732531da8d131cb8818e014c747e857e50b928b2` |
| `ssdiag-x86_64-windows-0.8.31.exe` | In-OS read/write diagnostic (with `throttlestop` feature) | `53fd6a284e3820646e0a0a03dcb09203e93d8e326629c9a78c9d13d8e999fd54` |
| `falcgen-x86_64-windows-0.3.3.exe` | Payload generator (includes post-0.3.3 `--writes` validation) | `c2cd7532c070a346370d2c5877f9e08c68af4c27ca619c2ed5b814a4a870d184` |
| `falcgen-x86_64-linux-0.3.3` | Payload generator (Linux) | `4f77143f29d473b11c5a0dcf994526cb042bef4cdc97c859f86156e64b8f605b` |
| `pe-sbat-x86_64-windows-0.1.0.exe` | Native `.sbat` PE tool (Windows) | `e3699596ee0f68fe079226ca3d220e8b64d6bf2de686723f0367123b006b981a` |
| `pe-sbat-x86_64-linux-0.1.0` | Native `.sbat` PE tool (Linux) | `d5df422953730730c3958173d93e1cce94403fde17c4da44831eb9dc530a7a80` |
| `make-secureboot-cert.ps1` | Secure Boot certificate/Route B script (PowerShell) | `9ea00686797ea76f894ae6db918f59489fe2f7a378661aaa7ee429f3f01cccb0` |
| `make-secureboot-cert.sh` | Secure Boot certificate/Route B script (bash) | `ceb8aaa3170291d94fccaf23700ce21e82f1556984c4d1f58d63f61a3a007426` |

`SHA256SUMS.2.3.0-rc1` covers all assets above (excluding itself). The 8 members of `nv-uefi-unlocker-v2.3.0-rc1.zip` are `LICENSE`, `README.md`, `SHA256SUMS.txt`, `assets-x86_64-linux`, `assets-x86_64-windows.exe`, `make-usbroot.ps1`, `make-usbroot.sh`, and `EFI/BOOT/BOOTX64.EFI`; the inner `SHA256SUMS.txt` covers the other 7 members and `sha256sum -c SHA256SUMS.txt` passes after extraction; the zip itself is verified by the GitHub release asset digest.

## 5. Build and validation record

Source is the v2.3.0-rc1 tag commit (same commit as these notes). Release validation includes **all-green live regression on the G614JV (RTX 4060 laptop) and TU106 (RTX 2070 desktop bench)**, plus the host/build/tool/QEMU gates below.

- **Live regression**: G614JV (RTX 4060 laptop, AD107) and TU106 (RTX 2070 desktop bench) both passed all-green; coverage includes ACPI patch/ReBAR Stage B and S4 hibernate-resume replay (TU106: automatic `_CRS` ceiling full chain + dual unlock; G614JV: `D3` tier S4 resume all-green).

- **Workspace and tool tests**: `cargo xt --locked` → 484 passed / 0 failed / 1 ignored (workspace crates and sim tests; `sim` 177 tests include ACPI scan/patch/CRS, ReBAR place/chain, etc.). `cargo build --release --locked` succeeded. `falcgen --locked` → 45 passed / 29 ignored (the ignored ones are expected to need local decrypted assets); `pe-sbat --locked` → 22 passed; `ssdiag --locked` → 72 passed in both the default and `--features throttlestop` configurations; Python unittest → 103 tests OK.
- **EFI build gates**: `cargo efi --locked` → **0 warnings**, `check_efi.py` exit 2 (`VERDICT: read-only build`, 607,744 B); diag build → exit 3 (1,106,432 B); `cargo efi-tx --locked` → **0 warnings**, `check_efi.py` exit 0 (`VERDICT: TX build (gated artifact)`, 1,357,312 B). Both release EFI artifacts contain the `2.3.0-rc1` version string and no `2.2.4-place` residue; banner reports `nv-uefi-unlocker v2.3.0-rc1`; the new TX binary has zero hits for the removed non-D0 refusal strings (`REBAR: REFUSED before write - entry PMCSR` / `REBAR-SCAN: REFUSED before write - entry PMCSR`).
- **QEMU/OVMF negative control**: `python tools/qemu_smoke.py --loader release/BOOTX64.EFI.readonly.2.3.0-rc1 --timeout 90` → PASS (`[ok] read-only banner`, `[ok] enumerate phase`, `[ok] no-GPU negative control`, `[ok] final line`).
- **Maker safety tests**: fixture generation + `bash tools/maker-tests/test-install.sh` → `ALL SH INSTALL HARNESS TESTS PASSED`; `pwsh -NoProfile -File tools/maker-tests/test-copy.ps1` → `ALL COPY HARNESS TESTS PASSED`; `powershell -NoProfile -File tools/maker-tests/parse-maker.ps1` → `PS1 SYNTAX OK` / `SH SYNTAX OK`.
- **Tool builds and self-reported versions**: Windows `assets`/`ssdiag` (release + throttlestop)/`falcgen`/`pe-sbat` and WSL Linux `assets`/`falcgen`/`pe-sbat` all built `--locked`; versions verified as above; `ssdiag --platform-window` exit code 2; zip inner and outer SHA-256 verification passed.
- **Supply chain gate**: `cargo-deny 0.22.3` is not installed on the build machine; it is verified by the GitHub Actions supply-chain job (four manifests) after push. If CI fails, this pre-release is halted/withdrawn.

## 6. Upgrade, rollback, and known boundaries

- **Upgrade**: replace only the USB stick's `EFI/BOOT/BOOTX64.EFI` with `BOOTX64.EFI.2.3.0-rc1`, or use the same file inside `nv-uefi-unlocker-v2.3.0-rc1.zip`. The v2.2.1 asset set (booter/GSP/payload) remains usable; no need to rebuild the stick. Machines with Secure Boot enabled need the new EFI re-signed (or firmware per-file trust); do not mix old signed files.
- **New configuration keys vs. old sticks**: `acpi_patch`/`acpi_patch_method`/`arm_seg`, `rebar_realloc`/`rebar_place_at`/`rebar_then_tx`, and per-GPU mappings are new-release configuration. Before rolling back to v2.2.1, remove these keys/descriptor files from the stick (and stale `rebar_fit`/`rebar_place`/`rebar_expand` keys) to avoid unknown-key warnings or mixed config shapes. `acpi_patch = auto`, `rebar_fit`, `rebar_place`, and `rebar_expand` are removed/refused shapes in this release; old descriptors/markers have no effect and must be migrated per `docs/tx-ini.md`.
- **ssdiag migration**: `--platform-window` is removed; the Stage A `PLATFORM-*` block is now default output. Old scripts just need the flag removed. The static `_CRS` hint in `PLATFORM-*` is not the same source as the loader's runtime evaluator; rely on loader logs and Windows enumeration for the final placement.
- **Rollback**: restore `BOOTX64.EFI.2.2.1` and remove the new keys/descriptors above. Both the ACPI patch and Stage B ReBAR are volatile runtime modifications; power-off/reboot without loading the new loader restores firmware state. If a wrong ceiling pin caused a hard hang, fully power off and boot normally; never retry in the same session.
- **Known v2.2.1 boundaries that still apply**: Windows RTD3/power-event relock after handoff (follow the FAQ's Nvidia-only + `EnableRuntimePowerManagement=0` routes); EBS-watch boot blocks are marker indicators, not corruption; S4/combined-path behavior still needs per-platform testing; TU11x OS acceptance still awaits 16-series silicon; EBUSY refusal keeps the dark handoff.
- **New boundaries in this release**: `arm_seg` has not yet had joint real-hardware hot-switch validation on Y9000K/other hybrids and does not cover implicit `_PR3`/`_PS3`/`GC6I`; the automatic `_CRS` ceiling has been validated on the TU106 2070 desktop bench (including all-green S4 resume with dual unlock); multi-level PCIe switch chains are host/sim only; `rebar_place_at` must be measured per machine — the 96GB/64GB counterexample proves config read-back all green does not mean decode success; ACPI patch/Stage B effects are volatile and replay per boot, not persistent firmware changes. This pre-release is for validation and log feedback, not recommended as a sole stable dependency.

---

## Relation to v2.2.1

There have been 105 non-merge commits since v2.2.1, covering ACPI auto patch/fine-grained surgery, ReBAR Stage B, tools and hardening, docs, and evidence archives. v2.2.1's historical notes and assets are unchanged and remain the latest stable release; this release is a candidate pre-release vehicle on top of it, to be promoted after validation. Historical experiment directories (`docs/evidence/acpi-*`, `ad107-28e0-*`, `rebar-place-*`, `y9000k-*`, `tu106-*`, etc.) retain their original logs and verdicts; release preparation did not rewrite any historical evidence.
