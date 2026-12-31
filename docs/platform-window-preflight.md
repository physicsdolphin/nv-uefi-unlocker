# 平台资源窗口预检（ReBAR Stage A）

2026-12-10 落地。状态：**Stage A 完成（只读，默认开启）**；**Stage B（窗口内重排）
已实现并经台架验证（§8）**；Stage C（固件/ACPI 扩窗）为独立研究臂（§9）。

相关代码：`reswin/`（纯逻辑 + host 测试）、`loader/src/platform.rs`（UEFI 侧预检）、
`sim/tests/platform_window.rs`（场景测试）、`tools/ssdiag`（in-OS 镜像；平台窗口块自 0.8.31 起随默认输出打印，旧 `--platform-window` 参数已移除）。

## 1. 问题：四个决定 ReBAR 终态的层

历史实现只写 GPU 侧三件套（XVE 广告位 `0x610`、控制 `0xBC0`、Ada 的 CYA/CFG），
把放置完全留给 Windows。现场证据表明终态由四层共同决定，而其中三层我们此前没有读数：

| 层 | 决定什么 | 读数来源 |
|---|---|---|
| GPU 广告（advertise field） | pci.sys 的**需求窗**：最大广告档的对齐窗，不是 select | XVE `0x610` / cap 掩码 `0x88bbc` |
| BAR1 基址的 2 的幂因子 | 硬件可解码的最大对齐孔径 | config `0x14`/`0x18` |
| 平台池 + 占用 | 能放下多大、放在哪 | 父桥 config `0x20/0x22`、`0x24/0x26/0x28/0x2c`；ACPI `_CRS`（提示）；PCI 占用 |
| OS 仲裁 | 最终是否接受/重排 | 只能事后用 `ssdiag` 默认输出中的 PLATFORM-* 块观测 |

由此得到可用孔径：

```
usable ≤ min( advertised top, 1<<trailing_zeros(BAR1 base),
             parent bridge 64-bit prefetch capacity,
             largest size-aligned free hole )
```

这不是三个正交的"锁"，而是同一能力面的四个上界；Ada 64G 只是其中
"GPU 广告 + 写入口"这一层的另一种形态（SEC2 L3 写），平台/OS 层仍是资源供给。

## 2. 现场证据（钉住规则的三组读数）

| 证据 | 现象 | 规则 |
|---|---|---|
| TU106 轮十五/十六/十九（`docs/evidence/tu106-pstraps-inos-probe/README.md`） | 64 GiB Above-4G 池扣占用/对齐后可得 32 GiB；advertise 64G（field 10）→ Code 12；`11/9` 拿 32G | 需求 = 广告最大档对齐窗；select 不参与拒绝 |
| #315（B550I，`docs/community-reports.md`） | 16G 进系统，32G 写+读回全绿但死在进内核前 | 平台 64-bit MMIO 上限；读回绿不等于可交接 |
| D#324（2080Ti 22G，`docs/evidence/d324-2080ti-22g/README.md`） | 低基址 `0x50000000` 下 `8/9` Code 43；开隐藏 BIOS 项 `Above 4GB MMIO BIOS assignment` 后基址到 `0x6000000000`，`11/9` 由 arbiter 扩到 32G | Windows 不搬低基址；基址必须由固件/BIOS 给 |
| 4090 48G BAR1（`reference/gpu-unlock-bar1/docs/bar1-64g-report.md`） | 64G 构造经 SEC2，cap 穿 FLR 存活 | GPU 侧上限与写入口是同一层的两个问题 |

## 3. 数据流与算法

```
loader/src/platform.rs
  ├─ PciIo 枚举：所有桥的 header type / bus range / NP+PF 窗口（权威）
  ├─ PciIo GetBarAttributes：各端点已分配区间（占用；排除目标 BAR1）
  ├─ RSDP→XSDT/FACP→DSDT/SSDT：根桥 _CRS 受限 AML 求值（Method/Name，
  │     OSYS=0x07df 仅覆盖 GNVS/SANV SystemMemory OSYS 字段 + 内存映射校验的
  │     NVS/PCI config 只读回调；声明越界/重复命名空间/多根歧义 fail-closed；
  │     求值失败回退静态模板，静态置信度上限 Medium）
  └─ reswin::plan::plan_rung（只读诊断；预检固定 log-only，无 enforce 臂）
        ├─ plan_rung：从广告 top 递减找最大可放置档
        │    fits_at(idx)：基址因子 ≥ 尺寸、窗口落在池内、与占用不重叠
        └─ Limit：绑定约束分类（见 §4）
```

要点：

- **桥窗口寄存器解码：`0x24/0x26` 的低 4 位是 64-bit 地址支持标志，不是地址位。**
  必须按 Linux `pci_bridge_read_base` / barfix 的 `0xfff0` 掩码解码；把它当地址
  OR 进 bit[35:32] 会让每个 64-bit 窗口整体上移 4 GiB。首轮实机把这个 bug 带进了
  预检和 `ssdiag`：根端口真实 `[0x2000000000, 0x28ffffffff]` 被印成
  `[0x2100000000, ...]`，分配窗口 `[0xc0000000, 0xd1ffffff]` 被印成
  `[0x1c0000000, ...]`。共享解码在 `reswin::bridge`（含 4 个回归测试）。
- **需求窗用 `requested_adv + 6` 的 top idx**（`reswin::top_idx_from_adv`），
  不是 `requested_select`。`rebar = 11/9` 的需求是 32G，不是 2G。
- **`rebar = auto`（2026-12-16，ini-only）**：按每卡 usable FB 取覆盖显存的最小
  2 的幂档，select 与 advertise top 同档（8G→`13/7`=8GB/8GB、12G→`14/8`=16GB/16GB、
  20G→`15/9`=32GB/32GB；`reswin::pair_for_vram_mib`）。好处是 OS demand 也精确
  等于该档，不会像固定 `14/9` 那样在 12G 卡上把需求抬到 32G（#315 的 16G 上限
  形状）。探测源严格复用事务 layout 的 usable FB 语义但**无默认猜测**：GA/Ada
  读 `FB_SIZE_MIB 0x1183a4`，Turing 读 `LOCAL_MEMORY_RANGE 0x100ce0`（GP102
  解码，`reswin::decode_turing_local_memory_range`），都不可读时只接受显式
  `fb_gb`；仍无来源 = 零写拒绝（`REBAR-AUTO: REFUSED`）。目标档不支持或 Stage B
  放不下 = 既有 supported-mask/Stage B 回滚拒绝，不自动降档或同会话重试；探测在
  入口直接执行（2026-12-17 起不再有 PMCSR 非 D0 拒绝门）；`rebar_realloc` 仍是独立门控。
- **两个池、两个问题**（2026-12-10 修正，含当日实机修正）：
  - `static`：固件**已分配**的父桥窗口能否在当前基址放下 pair——这是"这个 boot
    的现状"，不是平台容量；
  - `OS`：host aperture（`PciRootBridgeIo::configuration()` 的**可预取**内存资源
    描述符，`type_specific_flags & 0x6 == 0x6`；非预取描述符只打印、不入池；
    evaluated `_CRS` 求值池通过完整校验（High prefetchable 或 Medium
    non-prefetchable）即并入候选并 merge）+ `allow_relocate` 的 what-if。注意 **EFI 时这些描述符仍是当前分配，不是容量**：Z170-A 实测只有
    289 MiB + 256 MiB，而同一 boot 之后 Windows 仍交付 32G。OS 计划的
    `fits=false` 仍不是最终判决，`fits=true` 也只说明"在 EFI 可见/求值范围内能
    放下某档"。
  预检**固定 log-only**（2026-12-16 起无任何 `enforce`/`REBAR-PREFLIGHT` 臂，
  旧 `rebar_fit` 已移除）；host aperture 读不到时只记录，绝不拿已分配窗口误杀
  配方，更不授权写。
- **配置空间桥窗口是权威**；`_CRS` 仅是受限提示。2026-12-16 起运行只读 AML
  求值器（`loader/src/acpi_crs_core.rs`）：对根桥 `_CRS` Method/Name 求值，
  支持 OperationRegion Field（SystemMemory / PCI_Config）、Create*Field、
  Store/算术/比较/If/Else/Return 与同命名空间 Method 调用。安全边界：
  - 字段读强制 `bit_offset+bit_len` 落在声明的 OperationRegion 长度内（checked
    arithmetic）；`_ADR` 支持 Name/零参 Method，解析失败 fail-closed（仅合法根桥
    无 `_ADR` 时默认 00:00.0）；`^` 父前缀、重复/歧义命名空间拒绝、多覆盖根
    歧义拒绝、宽字段（>64 bit）不拖垮整个 FieldList 但被引用时报宽度错误；
  - Host 回调只读：SystemMemory 读取限定在 UEFI memory map 的
    RAM/ACPI NVS/ACPI reclaim/runtime/boot 区段内（MMIO/空洞/不可用区拒绝），
    总读取量 64 KiB 上限；memory map 不可用即 fail-closed；PCI config 读取限定
    根桥 00:00.0 的 256B 快照；
  - Windows `OSYS=0x07DF` 覆盖仅作用于 GNVS/SANV 命名 SystemMemory 16-bit
    OSYS 字段（不改 NVS）；其他同名/异空间字段读真实值。
  - **ACPI 标准对齐（2026-12-17 修订）**：ResourceTemplate 的 EndTag
    (`0x79`) 第二字节按 ACPI 6.4 §6.4.2.9 处理——值为 0 表示忽略校验和
    （Z170-A/TU106 固件即 `79 00`），非零值不强制校验；地址描述符的
    General Flags bit0=Producer 时按 §6.4.3.5.1 将 `_TRA` 加到 `_MIN/_MAX`
    得到主侧地址（Consumer 的非零 `_TRA` 忽略）；`_SEG`（§6.5.6，缺省 0）
    用于过滤多 PCI segment 的同总线号根桥。
  **置信度与自动 ceiling 候选**：64-bit 内存窗满足 `AddrRangeMax` 不低于
  `base+len-1`（Table 6.44 固定位置要求相等；变长/固件 quirk 允许多报）、
  非零 base/len 无溢出、4 KiB 对齐、UEFI memory map 可用且
  不与 RAM/其他非 MMIO 占用区重叠、根桥 config 快照可用、OSYS 覆盖来源为
  Windows 值后：**prefetchable** 记 High；**non-prefetchable**（主机桥 `_CRS`
  的高 MMIO 窗常见形态）记 **Medium**，但两者都是已校验的自动 ceiling 候选。
  证据不足（形状/对齐/RAM 重叠/来源不完整）时返回 Medium 且 pool=None（仅日志，
  不授权 Stage B 写）；静态模板回退置信度上限 Medium 且**永不进入**
  `PlacementScan.crs_pool`。Z170-A 归档金标的 QWordMemory 模板是
  non-prefetchable（specific `0x01`），求值得到 64G@128G raw 窗口，经 shape/
  RAM/OSYS 校验后为 Medium 并成为自动 ceiling 候选（与实测 pin
  `0x2000000000/0x1000000000` 一致；实机台架待跑）。
- Stage B `rebar_realloc = best-effort` 自动 ceiling 优先采信 Stage B 内只读查询的
  **GCD free-MMIO 目标（High；与 `_CRS` 池/pin 基址求交）**；GCD 放不下时回退到
  **prefetchable EFI host 描述符 / 校验通过的 evaluated `_CRS` 池（High prefetchable
  或 Medium non-prefetchable）** 重新规划/检查，再不行才拒绝；静态回退/未校验池永不进入
  `PlacementScan.crs_pool`，无 ceiling 时 fail-closed 退回 move-only/拒绝。
- **占用排除目标 BAR1 自身**：计划要替换它，不能把它当作障碍。
- Stage A 在 `detach_and_claim` **之前**运行：拒绝的代价是零写、零 SBR、零黑屏。

## 4. 拒绝码

| Limit | 含义 | 可操作项 |
|---|---|---|
| `None` | 请求档可放 | — |
| `WindowTooSmall` | 池容量（扣占用后）< 需求 | 降广告档；换更大 64-bit MMIO 窗口的板 |
| `Fragmented` | 总空闲够但无对齐空洞 | 资源重排（BIOS 或 Stage B 实验臂） |
| `NoAbove4G` | 需求在 4G 上而池在 4G 下（或低基址 + 大需求） | BIOS `Above 4GB MMIO BIOS assignment` / `Above 4G Decoding` |
| `BarDowngraded` | BAR1 基址为 0 或 64-bit 解码被降级 | 固件/BIOS 层修复 |
| `Alignment` | 基址因子 < 需求 | 搬基址（固件/BIOS；Stage B 仅在已有空洞时） |
| `Tamper` | Turing：广告超厂域但 select 停在厂值 | 设 select 10/11；不要留半改写态 |
| `Unsupported` | 目标尺寸不在设备支持集 | 换目标档 |
| `Unknown` | 平台模型低置信度 | 只记录；补读数（ECAM、`_CRS`） |
| `BridgeNotContained` | 子窗口未被父窗口覆盖 | 修桥窗口（Stage B/C） |

## 5. loader 行为

Stage A 固定只读（2026-12-16 起）：预检只打印 `PLATFORM-*`，请求 pair 原样
写入，不改变既有现场行为。旧的 `rebar_fit` 键（`log`/`enforce`）及
`\tx-rebar-fit-enforce.txt` 已移除——预检收档/跳过会误杀 Windows 会重仲裁
根桥的已证配方（Z170-A 288 MiB 已分配窗仍交付 32G），现只作观测层。
`rebar_force` 是另一个东西：总强制诊断臂——无视所有 rebar 风险判据（Stage B 放置/扩窗与拒绝、floor==0 目标护栏、supported-mask 护栏），
强制走 Stage A 的纯 XVE pair 写；它不改变预检输出，仅隔离判据，可能挂死，
挂了断电、同会话不重试。

日志行（2026-12-10 实现，`escape` 前的原始串）：

```
PLATFORM-BRIDGE: 0000:00:01.0 primary 00 covers 01-01 prefetch Some(Window { start: 0xc0000000, end: 0xd1ffffff })
PLATFORM-WINDOW: GPU 0000:01:00.0 bus 1 chain 1 assigned pool Some(Window { start: 0xc0000000, end: 0xd1ffffff }) host aperture Some(Window { start: 0x2fe0000000, end: 0x2fefffffff }) occupancy 4 merged windows (target BAR1 Some(...))
PLATFORM-ROOTBRIDGE: segment 0 memory 0xc0000000-0xd20fffff (0x121 MiB) type_flags 0x06
PLATFORM-ROOTBRIDGE: segment 0 memory 0x2fe0000000-0x2fefffffff (0x100 MiB) type_flags 0x06
PLATFORM-ACPI: _CRS confidence=Medium (name) pool None - hint only; config-space/root-bridge descriptors are authoritative
PLATFORM-FIT: requested select 10 advertise 9 -> static select 10 advertise 9 aperture 1024 MiB fits=false limit=NoAbove4G adv_clamped=false select_clamped=false (base 0xc0000000 factor 0x40000000)
PLATFORM-FIT-OS: host aperture (EFI-visible ranges; the OS arbiter may re-place - fits=false is NOT a final verdict) -> select 8 advertise 2 aperture 256 MiB fits=true enforceable=true limit=WindowTooSmall place_base=Some(0x2fe0000000)
```

2026-12-10 冷启动实测（`docs/evidence/tu106-rebar-10-9-dual-1210/`）：static
`fits=false` 是**预期**的（EFI 时基址 3G、父桥只给 288 MiB）；OS 计划把档位
压到 256 MiB（`limit=WindowTooSmall`）——因为 EFI 可见的根桥范围也只有
~545 MiB，而同一 boot 的 Windows 之后仍交付 32G。这说明 **EFI 时没有任何
读数能预测 OS 的最终池**；旧的 enforce 臂在这类平台上会误杀配方（已随
`rebar_fit` 移除）。两个计划都打印，避免把"EFI 可见范围"误读成"容量"。

**写入侧护栏（`rebar_check_target`，2026-12-10 修订）**：rebar arm 在任何写之前
仍读 BAR1 base，但规则从"target 必须整除基址"改为**只拒绝 floor==0**：
`floor = base & !(size-1)`；floor 非零即允许（硬件把窗口下取整到 floor）。
现场反例：`0xc0000000` + 11/9 → floor `0x80000000`（Windows 仍交付 32G，
同 boot SS 事务全绿）；即使 floor 窗口包住本卡 BAR0/BAR3（round-20 几何），
也只打印 note 不拒绝——READBACK 会在第一次 PLM 读回就抓住被遮挡的 BAR0。
D#324 的 `0x50000000` + 2G 仍 floor=0 → REFUSED、广告与控制器零写。

诊断工具侧：`ssdiag` 默认输出（0.8.31 起；旧 `--platform-window` 参数已移除）在 Windows 内打印父桥链 ECAM 窗口、
全部 PCI devnode 占用、当前/广告档与 `reswin` 计算的 ceiling；`_CRS` 一行是
**仅静态 DSDT 模板提示**（不做 AML 求值、置信度上限 Medium，与 loader EFI
求值器不同源；Method `_CRS`/SSDT 池不会在此出现）。Code 12 / Code 43 /
黑屏报告请附这一段。

## 6. 实测 ceiling 表（截至 2026-12-10）

| 平台 | 池 | BAR1 基址 | 结论 |
|---|---|---|---|
| Z170-A + TU106 2070 | 64 GiB（扣占用/对齐后 32 GiB） | `0x2000000000` | advertise 9 上限；field 10 → Code 12 |
| B550I + GA106M 3060 | 64-bit 窗口上限 | `0x7800000000`（16G 档） | 16G 可用；32G 死在进内核前 |
| D#324 2080Ti 22G，隐藏项关 | — | `0x50000000`（256M 因子） | `8/9` Code 43；不接受改写 |
| D#324 同卡，`Above 4GB MMIO BIOS assignment` 开 | 大窗口 | `0x6000000000` | `11/9` → Windows arbiter 32G |
| AD107 4060L G614JV | cap 已是 8G=VRAM | — | 无 ReBAR 余量；XVE PLM 关闭 |

（新平台读数请追加本表并附 `ssdiag` 默认输出中的 PLATFORM-* 原文。）

**首轮实机预检（2026-12-10，Z170-A + TU106，`10/9` 冷启动）——池来源与解码两处被证伪**：
预检读到的根端口 PF 窗口只有 288 MiB（固件**已分配**窗口；当时因 `0x24/0x26`
低 4 位被当地址解码而印成 `[0x1C0000000, 0x1D1FFFFFFF]`，真实值
`[0xc0000000, 0xd1ffffff]`）；`_CRS` 只有形状（Medium/name）无 prefetch64
窗口；static FIT 因 `base 0xc0000000 < 4G` 判 `NoAbove4G / fits=false`，但同
boot 的 pair 后 Windows 仍交付 32G 双解锁。两条结论：

1. **已分配桥窗口不是容量，EFI 时基址不是最终放置**——池改读 host
   aperture（`PciRootBridgeIo::configuration()` 的内存描述符，prefetchable
   优先），计划器拆 `static_plan`（基址固定）与 `OS plan`（`allow_relocate`）
   两问。**但 EFI 时的 host aperture 仍是当前分配**（2026-12-10 晚实测：
   Z170-A 只有 289 MiB + 256 MiB，OS 计划把 10/9 压到 8/2、256 MiB，
   `limit=WindowTooSmall`），同一 boot 的 Windows 后来仍交付 32G——所以
   `enforce` 在这类"Windows 会重仲裁根桥"的平台上没有可靠依据，该臂已随
   `rebar_fit` 移除（预检现固定 log-only）；OS 计划的真正读数只能在系统内
   用 `ssdiag` 默认输出中的 PLATFORM-* 块拿。
2. **桥窗口解码必须 `0xfff0` 掩码**——修复已落在 `reswin::bridge`，loader 与
   `ssdiag` 共用。

修复后在 32G Windows 态跑默认 `ssdiag` 输出验证（2026-12-10）：
`PLATFORM-BRIDGE ... PF 0x2000000000-0x28ffffffff`、`PLATFORM-WINDOW ...
live aperture 32768 MiB (size_idx 15); stock cap top 256 MiB (size_idx 8)`、
`PLATFORM-FIT ... ceiling 32768 MiB (size_idx 15), fits=true limit=None`。
修复前同一读数印成 `0x2100000000-0x2fffffffff` 且 `fits=false /
limit=Fragmented`——预检 `enforce` 若在那一轮生效会误杀已证配方。证据
[tu106-rebar-10-9-dual-1210](evidence/tu106-rebar-10-9-dual-1210/README.md)
（含修复前后 ssdiag 原文）。

## 7. 非目标与边界

- 不刷固件、不装常驻 DXE、不改 ESP、不写 NVRAM BootOrder。
- Stage A 零 GPU 写；默认路径不搬 BAR、不写桥窗口。
- 不在硬件/固件不解码的平台上"造出"64G 窗口；只诊断并拒绝。

## 8. Stage B（门控写，2026-12-16 实现并经台架验证，`loader/src/rebar_place.rs`）

触发证据 = issue #335（ASUS Z390-A + RTX 2070）：BAR1 基址 `0x4050000000`
（仅 256M 对齐），父根口 00:01.0 PF 窗口 `[0x4050000000, 0x40ffffffff]`
（2.75 GiB，内含 BAR3 32M@`0x4060000000` + USB fn 两个 64-bit BAR@
`0x4062000000/0x4062040000`）。现场钉死两条规则：

- **containment 判据**：target ≥9 时硬件把解码窗 floor 到窗口起点之下
  （9/7→`0x4040000000`、11/9→`0x4000000000`），CHAIN/早靴硬死锁（Caps Lock
  灭，ultrafast 也死）；8/x（不 floor）能进系统但 select=厂值+广告超域
  = GSP-RM tamper Code 43。**该板在旧管线下没有任何可用 ReBAR 档**；
- **窗口尾部现成整除解**：空闲区 `[0x4062100000, 0x40ffffffff]` 内含
  2G 对齐整 2 GiB `[0x4080000000, 0x40ffffffff]`——**上移基址即可包含，
  1G/2G 档根本不用碰桥寄存器**。

### 决策层（`reswin::plan::plan_placement`，宿主可测）

**需求口径（2026-12-16 修复）**：Stage B 规划/见证/InPlace/Move/Expand 一律按
**OS demand = max(选定孔径, 广告顶档孔径)**，不是只按 select：
`select size = 2^size_idx MiB`，`advertise top size_idx = adv_field + 6`
（field `n` → `2^(n+6) MiB`）。于是 `11/9` 的 demand 是 **32 GiB**
（`11/5` 是 2 GiB，`13/7` 是 8 GiB，`15/9` 是 32 GiB）。修复前只按 select
规划，会在 #335 的 2.75 GiB 窗口里为 `11/9` 放一个 2 GiB 对齐基址，随后广告
顶档 32 GiB 的 floor 出窗——正是硬死锁形状。现在 `11/9` 在 #335 无足够
ceiling 时零写拒绝；有足够 ceiling 时扩窗必须包含完整 32 GiB demand；
`11/5` 仍可搬进 2 GiB 尾部空洞（零桥写）。

三层优先：`InPlace`（现基址已对齐+包含+无占用重叠→只写 pair）→
`Move`（现有窗口内 size 对齐空洞→搬 BAR1，**零桥写**）→ `Expand`
（ceiling 内取对齐基址，窗口扩为 {须保留的窗内占用} ∪ {新孔径} 的 hull，
1MiB 粒度外舍；不得吞并窗外占用/兄弟桥窗口，不得越 ceiling）。
`ceiling = None` 一律拒绝扩窗（fail-closed：EFI 描述符是已分配值不是容量，
Z170-A 289M 教训；CSMWrap 后-EBS 搬移在 `_CRS` 之外 = Win7-11 全灭 A5
的先例）。

**GCD free-MMIO 目标判据（High confidence，`rebar_place.rs` 内只读）**：
best-effort 扩窗时在 Stage B 内调用 PI `EFI_DXE_SERVICES` 的
`GetMemorySpaceDescriptor()`（只读，不调用 `AddMemorySpace` /
`AllocateMemorySpace` / `SetMemorySpaceAttributes`，不产生跨 OS 保留）：
- 校验通过的 evaluated `_CRS` 池存在时，取池基址所在的 free MMIO descriptor
  与 `_CRS` 池求交，作为优先 High-confidence ceiling；Z170-A 实测 `_CRS` 64 GiB、
  GCD free descriptor `0x2000000000+0xfe0000000`（63.5 GiB）；
- `rebar_place_at` pin 存在时，pin 与 pin 基址所在 free descriptor 求交；
- 无 `_CRS` 时，EFI host pool 基址上的 free MMIO descriptor 可作为 High 候选。
**GCD 是优先判据而非硬边界**：若 GCD 目标放不下 demand 或计划窗口，Stage B
回退到已验证的 `_CRS`/legacy ceiling 重新规划/检查（Z170-A `_CRS` 上界 192 GiB，
与 160 GiB 基址 + 32 GiB 窗口的历史留档上界一致；GCD 只到 191.5 GiB，不能据其
末 512 MiB 否定 `_CRS` 已放下的历史配置）；只有 GCD 与 CRS/legacy 回退都放不下
才零写拒绝。InPlace 不要求 GCD free（现窗口已在解码中）。日志为
`REBAR-PLACE: GCD free MMIO ... (confidence High, source ...)` 及
`falling back to validated _CRS/legacy ceiling ...`。注意 GCD free-mmio 仍不是
ACPI 路由证明，最终判据仍是配置读回、BAR0 witness 与 Windows 枚举。

多级桥链（PCIe 交换机拓扑）由 `reswin::plan::plan_placement_chain` 规划：
`windows` 以最内层父桥（DSP）→ 最外层（USP/根口）顺序传入；InPlace/Move
只用所有在链窗口的交集（Move 仍零桥写），Expand 在 ceiling 内找对齐空洞，
只扩“尚未包含新子窗口”的层级；外层扩窗保留该层窗口内不属于目标子树的
peer/端点占用，不吞并窗外固定占用，且每级都受 ceiling 与 1MiB 编码校验。
`relocatable` 仅列出最内层父桥窗口后的端点 BAR；外层不迁移任何已有占用。
单级链（len==1）与多级链共用同一单级求解器（`fixed0` 固定占用 +
`relocatable` 可迁移白名单），公开 `plan_placement` 保留兼容委托；`avoid`
（窗外固定桥窗）进入空洞封锁搜索，跨窗/占用重叠判定收紧。可迁移 sibling
BAR 的打包先按历史顺序放在新孔径**之后**，放不下（典型是 #446：32G 孔径
顶到主解码池上界，后面已无空间把 32M BAR3 塞进 ceiling）时再尝试放在
BAR1 **之前**（向低地址对齐打包）；两种方向都必须满足 ceiling 包含、
不重叠任何固定占用及同一父窗口最终 hull 校验，只有目标自己的
`relocatable` BAR 会被移动，外部 BAR 仍固定。#335/Z170-A 行为由测试锁定。

### 执行层（舞步，在 SBR 后、XVE pair **前**）

顺序模板 GpuMMIOFix/barfix/Linux `pci_bridge_write_mmio_pref`：
**暂存**（GPU cmd/BAR1 lo-hi/桥 cmd/PF `0x24/0x26/0x28/0x2c`/每个被迁
sibling 的 cmd+BAR，双读稳定校验）→ GPU cmd 清 MEM|BME、每个额外 sibling
函数也清 MEM|BME（0x0006；其配置访问保持可用，复 decode 时逐位恢复原
command）→（扩窗：桥 cmd 清 MSE → **disable-first** 写窗 `0x2c←0` →
`0x24` 低双字 → `0x28`/`0x2c` upper → 读回解码比对 → 桥 cmd 复原）
→ 写 BAR1（**先高后低**，低双字保留 type/flags nibble）→ 精确读回
→ GPU cmd 复原 → BAR0[0] PMC_BOOT_0 MMIO 见证 + 活体窗口 containment 复算。
**舞步前守卫**：32 位 sibling BAR 目标基址 > 4GiB 一律零写拒绝
（`bar_base_fits_width`，避免低 dword 回读掩盖截断）；屏障式/双读不稳定
配置拒绝；BAR bookkeeping walk 与活体配置类型位交叉校验失败
（`bar_map_trusted=false`）也零写拒绝——错位 walk 会推错 sibling 配置偏移。
每写先打原值（挂死留前态）；**任一步失败 = 逆序全量回滚并逐项读回验证，
回滚验证失败停机不进 Windows**（断电恢复，同会话不重试）。

多级链事务把上述舞步泛化为多桥事务：打开整条链的 PciIo，并先做拓扑校验
（链非空、parent 覆盖 child、同 segment、桥 config bus == primary、**链顶
必须为有效根口——单 Root 平台 `primary=0`，或多 Root 服务器如 Xeon
Scalable / EPYC 上经 PCIe Capability `ID 0x10` 校验为 Device/Port Type
`0x4`（Root Port）的非 0 primary 根口；单级链同样校验，孤立 Switch DSP
`0x6` / USP `0x5` 仍零写拒绝**）；双读暂存 GPU /
BAR1 / 每个链桥 cmd+PF 寄存器 / 所有被迁 sibling BAR；写前逐级复核活体窗口
与规划快照一致。在多 Root segment（多个 `PciRootBridgeIo` 或链顶
`primary != 0`）下，`root_bridge_pools()` 与 `read_pci_config_rb()` /
`read_root_bridge_config()` 按 `ResourceRangeType::Bus` 描述符限定在覆盖目标
GPU bus 的根桥内；同 segment 兄弟 Root Complex 的池一律跳过，缺失 Bus
描述符的句柄 fail-closed 排除，避免 `_CRS` 不可用时跨 Root Complex 借池。
修改层级按**最外层→最内层**清 MSE、按 disable-first 逐级
写窗并读回，再按最外层→最内层恢复桥 cmd；随后迁 sibling BAR、写 BAR1
（先高后低）、恢复 decode。任一步失败回滚所有被改层级（先清所有被改桥 MSE，
再按内→外恢复窗口、sibling BAR、BAR1、命令）并逐项读回；回滚验证失败仍
停机。witness 复算要求每个活体链窗口都包含孔径且外层窗口包含内层窗口。

**事务边界（2026-12-16 修复）**：XVE pair 回调在 placement 保存的**同一
事务作用域内**执行。witness 失败、pair 失败、或 pair 的 supported-mask/
写回校验失败时，都回滚这份已保存的布局事务并逐项读回验证（回滚失败停机
不进 Windows），返回 `Outcome::RolledBack`（pair 错误随 `ArmResult.pair`
带回）；只有舞步写入前拒绝才是零写 `Refused`。拒绝/回滚后不跑未放置的
pair。多级链执行器仅经 host/sim 测试（真机交换机未验证，见 §11）。

舞步放在 pair 前的意义：pair 读到的已是新基址，floor 守卫自然通过，
**尺寸选择写永不制造越窗解码——连瞬态都没有**（旧管线"先选尺寸后
floor"的顺序在 pair 与交棒之间留了一个越窗解码态）。

### 配置面（三层门控，默认全关）

| 键 | 层 |
|---|---|
| `rebar_realloc = shift-only`（ini-only） | **仅找洞/移位**：一次只读规划按最小侵入自动选 InPlace（仅 pair）或 Move（仅 BAR1 配置，**零桥写**）；ceiling 禁用、不扩任何父窗口；放不下/无对齐洞零写拒绝。`rebar_place_at` 与其冲突（INI-REFUSED） |
| `rebar_realloc = best-effort`（ini-only） | **自动逐级梯**：一次只读规划按最小侵入自动选 InPlace（仅 pair）→ Move（仅 BAR1 配置，零桥写）→ Expand（父桥窗 + sibling BAR + pair，在 ceiling 内做完整高 MMIO 重分配）；优先 ceiling = GCD free-MMIO 目标（High，在 `_CRS` 池/pin 基址处求交、无 `_CRS` 时取 EFI host 池基址的 free descriptor），放不下时回退到 prefetchable EFI host 描述符 / 校验通过的 evaluated `_CRS` 池（High prefetchable 或 Medium non-prefetchable）重新规划/检查，再不行零写拒绝；静态回退/未校验池不入池；都读不到 fail-closed 退回 move-only/拒绝。旧 `rebar_place` / `rebar_expand` 键与 `\tx-rebar-place.txt` 已移除（旧键 INI-REFUSED、旧 marker 无效果） |
| `rebar_place_at = <hex>/<hex>`（ini-only） | 钉死 ceiling（只钉 `ssdiag` 默认输出 PLATFORM-* 实测池）；隐含 `best-effort`。交叉校验：若 `_CRS` 求值产出 shape-valid 64-bit memory 窗口（含 non-prefetchable declared 窗口），pin 必须完整落在其中之一，否则零写拒绝（Z170-A `96GB/64GB` 形状）；自动 ceiling 现同时接受校验通过的 Medium 非预取 `_CRS` 池 |

**Stage B 拒绝/回滚补充（2026-12-16 修复轮）**：① 规划/见证 demand =
`max(select, advertise-top)`（`11/9` = 32 GiB，不是 2 GiB）；② `rebar_place_at`
被求值 `_CRS` 的 64-bit memory 声明窗口反证即拒绝——Z170-A 的 `_CRS` QWord
非预取，经 shape/RAM/OSYS 校验后作为 **Medium 自动 ceiling 候选**（与 pin
兼容），declared 窗口 `[0x2000000000, 0x2fffffffff]` 同时用于拒绝
`96GB/64GB` 这类跨度出池的 pin；若求值成功但没有任何 shape-valid 64-bit 窗口，
pin 仅打印 UNVERIFIED WARNING（需 `ssdiag` 默认输出 PLATFORM-* 实测佐证）；
③ 32 位 sibling 宽度守卫、全链（含单级）拓扑/根口校验、sibling 函数
MEM|BME quiesce、BAR walk 类型位交叉校验失败拒绝；④ pair 在 placement 保存的
同一事务内执行，witness/pair/mask 失败整体回滚并读回验证（验证失败停机不进
Windows），`Outcome::RolledBack`。

拒绝（无合法放置/多层链扩窗/几何不变）= **整臂零 XVE 写**；活动 pair/auto 臂
现默认 `rebar_then_tx` 且 `reconnect` 默认 on——组合路径的中间重建已去掉，
只在 TX 尾部重建一次 console（rebar 臂的 target-GOP 观测 seeded 进 TX claim）。
Stage B 拒绝后 pair 放弃、默认继续落入解锁事务（显式 `rebar_then_tx = false`
或 `\tx-rebar-only.txt` 走 rebar-only 控制臂，直接交棒）；Stage A 预检始终只读
日志（无 enforce 语义）。D#324 边界不变：低基址/无窗口/无 ceiling 仍拒绝。

### 40 系（AD10x）反序：解锁 → SBR → Stage B/pair → GOP 重连（2026-12-29）

40 系 XVE 页由 `XVE_PLM` 锁住，默认六写载荷（FEAT_PLM+XVE_PLM+RECONFIG_PLM）
只在 V67 事务内打开它；因此 40 系不能在事务前写 XVE pair。Windows 需要 UEFI
一次完成 ReBAR（`pci.sys` 不热重排）时，loader 对 40 系活动 ReBAR 臂自动反序：

```
TX exclusive claim（GOP 已断）→ payload → selectors/Quadro → FLR
  → SBR（同一 claim 内）→ 读回解锁存活（FEAT/SS/Quadro/XVE_PLM/RECONFIG_PLM）
  → Stage B 放置（搬 BAR1/扩父桥窗/迁 sibling；内部先放置后 pair）
  → XVE pair（0x88610/0x88bc0）写读回 → 解锁复查
  → native-GOP 重连 → POST-GOP 解锁/门读回 → 清 BME → 交棒
```

- **SBR 不丢解锁**：AON 岛（FEAT/SS/Quadro）与 PLM 门在 FLR/SBR 类复位下保持；
  SBR 清的是 reset-domain（PBUS scratch/canary、XVE 页 pair 数据），故 pair 在
  SBR 后写、canary 在 ReBAR 之后重新武装。GA102 运行时 FLR/SBR+驱动重初始化与
  Ada 多卡 FLR 生存实测支持该模型；**Ada 解锁后 SBR 的直接现场读回尚待归档**，
  loader 以 SBR 后读回为硬门控：不符则 `POST-REBAR: CRITICAL` 跳过 Stage B/pair
  零写并返回错误走规范失败 unwind。
- **路由**：40 系只支持 `xve_pair`；`cya_cfg` 在 claim/SBR 前零写拒绝（默认载荷
  不写 CYA/CFG，Ada 主机 CYA/CFG 写无效）。40 系 rebar-only（`rebar_then_tx =
  false`）同样零写拒绝（解锁前无法过 `XVE_PLM`）。
- **4090 48G 64 GiB BAR1**：`rebar = auto` 从 `FB_SIZE_MIB=46068 MiB` 得到
  `select=16, advertise=10`（64 GiB/64 GiB），Stage B demand=64 GiB。必须配
  `rebar_realloc = best-effort`（或实测 `rebar_place_at = <base>/64GB`）才能
  搬 BAR1/扩父窗；父窗/主机池放不下 64 GiB 时 Stage B 零写拒绝（如 issue #370
  B760-I 的 32 GiB 窗），BAR1 保持 32 GiB。Linux 路线则在 UEFI 只开 `XVE_PLM`
  解锁交棒（`rebar = 0/0` 或省略），系统内 unbind 后写 pair 并重排大 BAR 资源。

### 与明交棒/S4 的关系（bench 验证路线）

现状配方靠 **Windows 重仲裁**把 BAR 搬到高位（Z170-A：EFI 窗口 288M →
Windows 池 64G 交付 32G）——重仲裁窗口期即明交棒死点（旧管线下
rebar-gop 后 100% 挂在登录界面）。Stage B + 钉死 ceiling 把终态直接在
EFI 时放好（如 bench：`rebar_place_at = 0x2000000000/0x1000000000` +
`rebar = 15/9` → BAR1 孔径 = `[0x2000000000, 0x27ffffffff]`（32 GiB），扩窗后的
父口窗口 = `[0x2000000000, 0x28020fffff]`（含迁入的 sibling BAR）；2026-12-16 起
单一 `rebar_realloc = best-effort` 即可用已验证的 Medium evaluated `_CRS` 池自动复现，
`rebar_place_at` 保留为手工 fallback）；MS 实测
pci.sys "子设备放得下就信任现状、从不主动扩窗"——Windows 不再重仲裁，
明交棒与 S4 的"看似健康即跳过修复"路径拿到的是真正健康的状态。
**S3 不在上述覆盖内（2026-12-26）**：S3 恢复不经过 UEFI/loader，不重放
Stage B + 激活寄存器；`rebar = auto` 8 GiB 在同台架进入 S3 成功后恢复
触发 0x116（业主判断 S3 丢 XVE：XVE 页回 stock 256 MiB，Windows PnP
仍 8 GiB BAR1）。**`rebar_route = cya_cfg`（CFG+CTL）路线同样实测 S3 挂死**
（同一断电后 BAR 失配问题），即 ReBAR 解锁不兼容 S3 睡眠。S3 稳定需
`rebar = 0/0` 或改用 S4；证据
[tu106-s3-xve-loss-1226](evidence/tu106-s3-xve-loss-1226/README.md)。
bench 序列：暗交棒 32G 高位 → 明交棒（rebar-gop）→ S4 循环（三档已完成，
见下）；
#335 reporter 序列在 demand 修复前曾用 `rebar = 9/7` → `10/9`/`11/9`（当时按
select-only 走 Move）；修复后 `11/9` demand=32 GiB、`9/7`/`10/9` 的广告顶档也
超出 2.75 GiB 窗，均零写拒绝；#335 若要用 Stage B 应选 `<select>/5`（如
`11/5`=2 GiB demand 进尾部 2 GiB 洞，零桥写），更大大档需要实测 ceiling/扩窗。
**这不是推荐默认路径**——正确层仍是 VBIOS/BIOS；Stage B 是"窗口已存在/已实测"
的现场实验臂。

### 台架实锤（2026-12-16，Z170-A + TU106，v2.2.4-place.5）

6 轮现场迭代（证据 [rebar-place-bench-1216](evidence/rebar-place-bench-1216/README.md)）：
轮 1 planner v1 拒绝（无合法放置）→ 轮 2 跨 fn 拒绝 → 轮 3 兄弟 BAR
偏移写错、逆序回滚逐项读回 OK 零写终态 → 轮 4 SBR 洗掉兄弟 fn 配置
致 provenance 拒绝（修复=EDK2 `PciParseBar` 逻辑 walk）→ **轮 5 暗交棒
32G 成功**（父口扩窗至 `[0x2000000000,0x28020fffff]`，BAR1→`0x2000000000`
（孔径 `[0x2000000000,0x27ffffffff]`），3 兄弟 BAR 同迁）→ **轮 6 明交棒
32G 成功**（同一枚二进制 + `rebar_gop`）。

- **明交棒配方（2026-12-16 修订）**：`rebar_place_at` + `rebar_then_tx` +
  `reconnect = on`。历史轮 6 曾用 `rebar_gop` 做 rebar 臂中间重建，让 TX
  claim 能看到目标 GOP 子句柄从而通过 `target_gop_seen` 守卫；现在中间重建
  已去掉——rebar 臂的 `target_gop_seen` 直接 seeded 进 TX claim，TX 尾部
  按 `reconnect` 默认 on 重建一次 console（`rebar_gop` 只控制 rebar-only
  臂）。**2026-12-16 晚默认化**：活动 `rebar` pair/auto 臂现在默认
  `rebar_then_tx`、`reconnect` 默认 on（畸形 ReBAR 在 UEFI 阶段更早暴露）；
  `rebar_then_tx = false` / `\tx-rebar-only.txt` 为 rebar-only 控制臂，
  组合路径 `reconnect = off` 回暗交棒（rebar-only 臂还可用
  `rebar_gop = false`）。
- **实锤**：在 UEFI 里配好正确的 BAR 基址/父口窗口后，Windows 直接
  采用（设备管理器 `2000000000-27FFFFFFFF`），不再触发重仲裁——
  本机有史以来第一个 32G 明交棒成功。
- 明交棒轮显示时序（历史轮 6，owner 核对，一次成功）：亮屏 → 第一次灭
  （rebar 活动 + 首个 native-GOP 重建）→ 瞬间亮屏 → 第二次灭（解锁事务
  claim 断连）→ 亮屏转圈进系统；2026-12-16 修订后组合路径去掉中间重建，
  改为 rebar claim 断开后直接进入解锁事务、仅在 TX 尾部重建一次；
  `POST-GOP` 读回解锁完好（FEAT_PLM=`0xffffffff`、SS0/SS1、canary intact）。
- **S4 循环**：明交棒 32G 态连续两次 S4 休眠→恢复均正常（owner 确认；
  S4 恢复上电同样走 U 盘 loader 全量重放，两份 resume `loader.log` 已归档，
  每轮 Stage B 扩窗/放置 + pair + 解锁读回全绿）。此前 `(SS+rebar)` S4
  恢复硬挂死的几何差被消除——EFI 时硬件基址/窗口与 Windows/hiberfile
  PnP 态一致。按业主判读：本机 ReBAR 问题（#335 形状 + 明交棒 + S4 死格）
  **彻底解决**。
- **钉池边界反例（2026-12-16，place.6）**：Z170-A 写
  `rebar_place_at = 96GB/64GB`（ceiling `[0x1800000000, 0x27FFFFFFFF]`）
  通过解析/规划/全部配置读回：planner 取最低 32G 对齐洞放 BAR1 @
  `0x1800000000`，父口窗 `[0x1800000000, 0x20020fffff]`，兄弟 BAR 迁到
  `0x2000000000` 起，pair 读回全 OK，`rebar_gop` 也启动并 verified GOP
  child；但随后在 `connect_controller(child)` 绑 console 栈时首次访问
  BAR1/framebuffer 即硬挂死（背光亮、CAD 无效）。根因：该机 host 高 MMIO
  解码池是 `[0x2000000000, 0x3000000000)`（128–192 GiB），96–128 GiB 是
  RAM 顶（约 66 GiB）与 128 GiB 之间的未解码空洞；配置读回与 BAR0 见证
  都证明不了 BAR1 新基址的主机解码。教训：`rebar_place_at` 的 base/len
  必须完整落在实测 host 解码池内，且不要用包含池外低地址的 superset
  （planner 从 ceiling 最低对齐洞开始）。**修复后的静态守卫**：`placement_scan`
  记录 `_CRS` 求值产出的 shape-valid declared 64-bit 内存窗（非预取也算反证），
  `rebar_place_at` 不被任何 declared 窗口包含即零写拒绝——上述 `96GB/64GB`
  在 Z170-A 会在舞步前被拒（不再走到配置读回）。证据
  [rebar-place-96g-hang-1216](evidence/rebar-place-96g-hang-1216/README.md)。

### 平台组合分类与处置（2026-12-16 完善模型）

先分清三层彼此独立的能力，不要混成一个“ReBAR 支持”：

1. **主机/芯片组能否解码 4 GiB 以上 PCI MMIO**（Above 4G Decoding；
   系统内标志 = Windows 资源树里根复合体有 64-bit Large Memory Range）。
   **这是硬门，loader 不能创造解码。**
2. **BIOS 是否做 ReBAR 尺寸设定/分配**。不做也不阻塞本路径：loader 自己写
   XVE 广告/选择 + BAR1 + 父口窗口（Turing 尤其如此）。
3. **GPU 是否原生暴露大 ReBAR 尺寸**（30 系+ 原生；Turing 经 XVE mirror
   覆盖）。只决定要不要走我们的 pair，不决定平台窗口是否存在。

另外，**BIOS 的“分配策略”**（A4G 开着却仍把 BAR 放低/把父口窗口放窄，
Z170-A 与 D#324 隐藏项 off 都是）正是 Stage B 要补的层，不是硬件门。

| # | 组合 | 现场形态 | 机制与处置 | 边界 |
|---|---|---|---|---|
| 0 | BIOS 无 ReBAR + **无 A4G** | 主机只解码 4G 以下；BAR 可能仍在低 4G 的 64-bit 窗口里 | Stage B **不按地址过滤**：Move 在 live 父口 PF 窗口（无论高低）内找对齐空洞——**会在 <4G 找**；Expand 的 ceiling 可低于 4G，但只可能来自 EFI 根桥描述符或手工 pin（ACPI `_CRS` 路径拒绝 <4GiB 的高内存窗，见 `loader/src/acpi_crs_core.rs` 的 `validate_high_memory_resource` / `declared_qword_memory_windows`）。仅当低地址窗确有对齐空洞时 `rebar_realloc = shift-only` / `best-effort` 的 InPlace/Move 档可放小档 | 32G/2G 档不可能塞进 <4G；32 位空间被 RAM/MMIO 占用且碎片化，512M/1G 也基本无望。软件无法创造 A4G；>4G pin 无效（根口不支持 64-bit PF 时写窗读回失败回滚；即便寄存器写成功，硬件不解码=黑洞）。解锁不依赖 ReBAR——这类机器建议不启 ReBAR |
| 1 | BIOS 无 ReBAR + **A4G**（本机台架） | EFI 只给 288M 低窗 + BAR1 3G；Windows 资源树有 64G 池 @ `0x2000000000` | `rebar_realloc = best-effort`（自动 InPlace/Move/Expand；旧钉池配方 = `rebar_place_at` + Stage B）已实锤明交棒 + S4 全量重放；2026-12-16 起根桥 `_CRS` Method 可只读求值，Z170-A 从 SANV `M64B/M64L` 得到同一 64G@128G raw 池，该模板 non-prefetchable 经 shape/RAM/OSYS 校验为 Medium 自动 ceiling 候选（与实测 pin 一致；实机台架待做）。**钉池必须完整落在解码池内**：`96GB/64GB` 因 base 低于解码池起点 128 GiB，配置读回全绿但在 `rebar_gop` 绑 console 时硬挂死（[证据](evidence/rebar-place-96g-hang-1216/README.md)） | `_CRS` 求值失败/无校验通过的 64-bit 高窗时自动 `rebar_realloc = best-effort` 保守拒绝，不猜地址；此时需逐机测量/钉池。Intel 分配器可参照 ReBARUEFI 以 `PreprocessController` 在 DXE 枚举期只改 ReBAR control 交固件分配器算窗；本 loader 是枚举后 EFI 应用、依安全宪法不改固件/NVRAM，故必须自己补做窗口手术（这就是“难”的来源） |
| 2 | BIOS ReBAR + A4G；卡原生（30 系+）或 Turing 经 XVE；固件把 BAR1/窗口放歪（#335） | Z390-A：BAR1 `0x4050000000` 仅 256M 因子（≥512M floor 出窗硬挂）；父口 `[0x4050000000,0x40ffffffff]` 尾部有 2G 对齐洞 `[0x4080000000,0x40ffffffff]` | **只要 `rebar_realloc = shift-only` 或 `best-effort`（Move 档零桥写）**：自动把 BAR1 搬到现有窗口内对齐空洞（2G→`0x4080000000`），无需 `rebar_place_at`/任何地址 | 只治对齐/越窗，不治容量：无对齐洞或 advertise 需求超过池仍拒绝/Windows Code 12。需要开窗时 `rebar_realloc = best-effort` 自动走 Expand（或 `rebar_place_at` 钉 ceiling）；多级桥链（交换机）现支持 InPlace/Move/逐级 Expand（仅 host/sim 验证，真机待测） |
| 3 | BIOS ReBAR + A4G，但隐藏项 `Above 4GB MMIO BIOS assignment` **off**（D#324） | BAR1 低基址 `0x50000000`、窗口窄、Code 43；开隐藏项后基址 `0x6000000000`、`11/9` → 32G | **候选可绕过（未在该机实测）**：隐藏项只控制 BIOS 分配策略；若 A4G 已开且 Windows 资源树确有 >4G Large Memory Range，Stage B 可像类别 1 一样用该池 `rebar_place_at`（或 EFI 可见则 `rebar_realloc = best-effort`）搬 BAR1/扩父口窗 | 先验证该机确有 >4G 主机解码池（设备管理器 → PCI Express 根复合体 → 资源 → 大内存范围 + `ssdiag` 默认输出的 PLATFORM-* 块）；若没有或根口无 64-bit PF → 无解，只能开隐藏项/BIOS 模。配置/读回全绿≠解码成功（witness 只证 BAR0），最终判据仍是 Windows 枚举；黑洞风险 |
| 4 | **全原生**（BIOS ReBAR + A4G + GPU 原生 + 固件放置健康） | 30 系+ 常见 | 不需要 loader ReBAR 臂（`rebar` 留空默认不写）；解锁仍可选 | 无；别叠写 pair/Stage B |

两个补充结论：

- **“会在 <4G 找窗口吗”**：会，算法本身地址无关——`plan_placement` 的
  pool 就是 live 父口 prefetch 窗口，Move 的 `aligned_hole` 在任意地址
  （含 <4G）找对齐空洞；Expand ceiling 也可给 <4G 范围，但只能来自 EFI 根桥
  描述符或手工 pin（ACPI `_CRS` 求值只收 ≥4GiB 高内存窗）。但只会在**真实
  已解码窗口**内找，不会/不能凭空造窗。Stage A 的 `NoAbove4G` 只是
  “demand>4G 且已知 pool 全在 <4G”的分类，不是 `<4G 一律拒绝`。
- **ReBARUEFI 的“容易”是时机差**：它在 DXE 枚举期（固件资源分配之前）
  只改 ReBAR control，让固件自己的分配器按新需求算 BAR/桥窗口；仍要
  A4G（且不少板要开隐藏选项/打固件变量）。本 loader 在枚举完成后运行、
  不改固件/NVRAM，所以把分配器的活（窗口、兄弟 BAR 搬迁、回滚）搬进
  自己的舞步——不是别人有魔法，是部署模型不同。
- **`Above 4GB MMIO BIOS assignment` 的正确口径**：本能力不依赖 BIOS
  把 BAR 分到 >4G（Stage B 自己搬），所以该选项 off 本身不是拒因；
  真正的判据是**该机确实有一个硬件解码且 OS 可见的 >4G 池**
  （Windows 资源树 Large Memory Range + 父口支持 64-bit PF 窗口）。
  选项 off 可能只是 BIOS 分配策略，也可能伴随根复合体高窗未配置；
  二者从菜单无法区分，必须实测——有池则 Stage B 可绕过，没池则无解。

## 9. Stage C（研究，独立门控）

- **C0（最高性价比）**：诊断隐藏 BIOS 项 `Above 4GB MMIO BIOS assignment`
  （独立于 Above 4G Decoding）。D#324 已证开启后基址到 `0x6000000000`、
  `11/9` → Windows 32G。loader 只读检测/提示，不写 NVRAM。
- **C1（只读）**：解析 `_CRS`/MMIOH/RC 寄存器，判断窗口能否放宽
  （X58 式可配 vs X79 locked），输出可行性与补丁计划。**已找到的具体入口
  （2026-12-16 ACPI 反汇编）**：Z170-A 的 `PCI0._CRS` 是 Method，把
  `M64B/M64L` 写进 QWordMemory `_Y1E` 的 M2MN/M2MX/M2LN；`M64B/M64L`
  来自 SSDT-01 的 `OperationRegion (SANV, SystemMemory, 0x3E43C358, 0x1FA)`
  字段（byte offset 0xd7/0xdf → 物理 `0x3E43C42F`/`0x3E43C437`）。因此
  Windows 的 Large Memory Range 在 ACPI 表里有确切来源，EFI 阶段可通过
  求值根桥 `_CRS` Method 得到。**（2026-12-16 已实现，只读）**：
  `loader/src/acpi_crs_core.rs` 复用邻居 ACPI 扫描器的 `TableScan`/容器路径/
  全量方法扫描与 NameString 解析，提供受限 AML 求值器（Name/Buffer/整数、
  SystemMemory+PCI_Config OperationRegion Field 只读回调、Create*Field、
  Store/算术/比较/If/Else/Return、同命名空间 Method 调用；不支持的 opcode
  一律 fail-closed）；`platform.rs` 从 RSDP 收集 DSDT+SSDT，预读根桥 00:00.0
  config（`PciRootBridgeIo` 优先、`PciIo` 回退），以 `OSYS=0x07DF` 覆盖求值
  （仅 GNVS/SANV SystemMemory 16-bit OSYS 字段）；Host SystemMemory 读取受
  UEFI memory map 区段与 64 KiB 预算约束。仅当得到 **prefetchable**、max
  一致、对齐、不与 RAM/占用重叠且来源完整的 64-bit 高窗才加入预检 host
  aperture 候选与 `rebar_realloc = best-effort` 自动 ceiling：prefetchable 记 High，
  non-prefetchable 记 Medium 但同样被接受为自动 ceiling 候选；校验失败才
  Medium/log-only 且 pool=None；求值失败回退旧静态解析器（上限 Medium 且不入
  Stage B）。Z170-A 归档表求值得到 raw `[0x2000000000, 0x3000000000)`，QWord
  模板 non-prefetchable 经 shape/RAM/OSYS 校验后为 Medium 自动 ceiling 候选。
  host 金标用本机归档 `dsdt.aml`/`ssdt-01.aml` + 合成 NVS
  （M64B=`0x2000000000`/M64L=`0x1000000000`）验证求值、OSYS 旧分支/无 M64L/
  静态 Name/缺失 host 内存 fail-closed，以及边界/越界/重复命名空间/多根歧义/
  `_ADR`/`^` 前缀/宽字段/严格窗口矩阵（`sim/tests/acpi_crs.rs`）；自动
  `_CRS` ceiling 实机台架验证待跑。
- **C2（手工验证）**：按 X58Above4G 先例，手工 DSDT 加 QWordMemory +
  EFI 配硬件寄存器 + 预放置，在 Z170-A 验证 Windows 保持既有分配。
- **C3（loader 运行时 `_CRS` 补丁，仅 C2 全绿后）**：in-memory 描述符改写/
  追加 + checksum 重算 + 写后重读；marker `acpi_widen`；断电恢复；失败停机。

停止条件：AML 形状不可原地补（computed `_CRS`/无描述符/无空间）、MMIOH
locked、硬件不解码、Windows 拒绝——此时文档给 ReBarUEFI/UEFIPatch/BIOS 路线。

## 10. 参考项目对照

| 项目 | 时机 | 写什么 | 对本项目 |
|---|---|---|---|
| ReBarUEFI | DXE 枚举期 `PreprocessController` | 仅 ReBAR control | 时序不可借用；cap 解析/尺寸选择算法可借鉴 |
| NvStrapsReBar | DXE 枚举期 + PSTRAPS | straps/control/桥临时窗口 | Turing strap 路线参考；S3 boot script 是保留项 |
| GpuMMIOFix | ReadyToBoot app | 32-bit BAR + 桥 NP 窗口 | 最接近的时机模型；搜索/校验/回滚可借鉴；**仅 32 位、PF 桥窗口分支是死代码、不碰 ACPI** |
| barfix (Linux) | 运行时 | 64-bit PF 窗口内对齐空档、关解码→桥→control→BAR | Stage B 的顺序模板；`allocate_resource` 探针不可移植 |
| X58Above4G | pre-boot app + 手工 DSDT | QPI LMMIOH/GMMIOH | 关键证据：**Windows 保留既有分配，但不会主动搬进新窗口** |
| x79-above4g | Linux 用户态 NVRAM | Setup MMIOH | 仅 Linux/特定板；MMIOH 常 locked |

## 11. 验证状态（2026-12-16）

- host：`cargo xt` 全绿；`reswin` host 测试（含 `reswin::bridge` 的 64-bit 标志/
  冷启动窗口回归、`reswin::plan`/`crs` 等模块）、`txini` host 测试、`sim` 场景测试
  （`sim/tests/platform_window.rs` 等，含本文件引用的 TU106/B550I/D#324/4090/
  碎片/tamper/低置信度）。
- EFI：`cargo efi` 默认产物经 `check_efi.py` 判 `read-only`；`cargo efi-tx`
  编译零错误。
- `ssdiag`：单测全绿；平台窗口块现随默认输出运行，纯读（旧 `--platform-window` flag 0.8.31 移除）。
- 实机：TU106 预检已在 `10/9` 冷启动跑过（当时默认 `log`，旧 `enforce` 臂
  现已移除；static `fits=false/NoAbove4G`，OS 计划被 EFI 可见范围压到
  256 MiB `WindowTooSmall`——说明已移除的 `enforce` 没有 EFI 侧依据）；32G Windows 态下
  默认 `ssdiag` 输出经修复后判 `fits=true / ceiling 32768 MiB`；证据
  `docs/evidence/tu106-rebar-10-9-dual-1210/`。
- QEMU/OVMF 负控：无 NVIDIA 设备 → 全日志 **0 条 `PLATFORM-` 行**、正常枚举并进入
  链载路径；证据 `docs/evidence/platform-window-qemu-smoke/`。
- Stage B 实机（2026-12-16）：Z170-A + TU106 6 轮台架、暗/明交棒 32G 均成功、
  连续两次 S4 休眠恢复 normal，证据 `docs/evidence/rebar-place-bench-1216/`；
  待做 #335 reporter 序列（`rebar = 9/7` 起）。
- ACPI `_CRS` 受限求值（2026-12-16，v2.2.4-place.7，安全加固后）：
  `sim/tests/acpi_crs.rs` 扩展为边界/安全矩阵（真实 Z170-A DSDT/SSDT-01 金标 +
  OSYS 覆盖仅限 GNVS/SANV SystemMemory + 区域/PCI_Config 越界 + `_ADR`
  Name/Method + `^` 前缀 + 多根状态隔离/歧义/总线覆盖 + 重复命名空间 + 宽字段
  + malformed PkgLength + prefetchable/max/对齐/RAM 重叠严格校验 + 静态置信度
  上限 Medium）；`reswin` 静态解析器测试同步断言 Medium 上限。预检固定
  log-only；自动 `_CRS` ceiling 实机台架验证尚未跑（Z170-A 归档 QWord 非预取，
  经本轮策略调整后按 Medium 纳入自动 ceiling 候选；EFI host_pools 仍只收
  prefetchable 描述符）。**`rebar = auto` 实机已确认成功（2026-12-16，owner 回报
  + H 盘日志）**：TU106 usable FB 8192 MiB（LOCAL_MEMORY_RANGE）自动解析为
  `13/7` = 8GB/8GB；`rebar_realloc = best-effort` 下 Stage B 扩父口 PF 窗、
  BAR1 移至 `0x2000000000`、3 个 sibling BAR 同迁，pair 写读回通过，本机
  ReBAR 自动挡完全成功。
- **S3 负结果（2026-12-26，Z170-A + TU106）**：同一 `rebar = auto` 8 GiB
  配方冷启动全绿、进入 S3 成功，恢复 0x116 VIDEO_TDR_FAILURE（与 12-12
  S4 dump 同签名：`nvlddmkm+0x198be40` / `0xC000009A` / `TimeoutReason=9`，
  驱动 SHA-256 `3F8D3349…A8BA2AB4`）。业主判断 = **S3 丢 XVE**
  （S3 不跑 loader，XVE 页 ReBAR 状态回厂而 PnP 仍 8 GiB）。**后续实测
  `rebar_route = cya_cfg`（实际生效 CFG+CTL）路线 S3 同样挂死**，确认是
  断电后 BAR 布局失配的共性问题——**ReBAR 解锁不兼容 S3 睡眠**。S4 恢复
  boot 会重放 loader，故 12-16 的 Stage B 修复覆盖 S4 但不覆盖 S3；S3 需
  `rebar = 0/0` 或改用 S4。证据：
  `docs/evidence/tu106-s3-xve-loss-1226/`。
- Stage B 多级桥链执行器（2026-12-16，v2.2.4-place.8）：`plan_placement_chain`
  宿主单测（单级委托/交集 Move/内层扩窗/外层绕 peer 扩窗/内层 BAR 重定位/
  拒绝矩阵/`avoid` 空洞封锁/宽度守卫/跨窗重叠）+
  `sim/tests/rebar_chain.rs`（两级链 Move 零桥写/仅扩内层/外层+peer 写序/
  重定位/两级写失败回滚/重定位失败回滚/非嵌套拒绝/pair 拒绝后回滚/
  witness 拒绝后回滚）；`sim/tests/rebar_place.rs`（demand=max(select,
  advertise-top)、#335 11/9 拒绝/大 ceiling 32G 包含、11/5 尾洞、32 位
  sibling 宽度守卫、pin 对 evaluated `_CRS` 交叉校验）；`cargo xt` 全绿、
  `cargo efi`（read-only）与 `cargo efi-tx` 编译通过。**无多级 PCIe 交换机
  实机，真机验证留待未来。**

## 12. 证据索引

- `docs/evidence/tu106-pstraps-inos-probe/README.md` 轮十五/十六/十九
- `docs/evidence/d324-2080ti-22g/README.md`
- `docs/community-reports.md` #315、D#211
- `reference/gpu-unlock-bar1/docs/bar1-64g-report.md`
- `sim/tests/platform_window.rs`（12 场景）、`reswin/src/plan.rs` 单测
- `sim/tests/rebar_place.rs`（12 场景，Stage B journal/containment 不变量与
  OS demand/pin 交叉校验）、`sim/tests/rebar_chain.rs`（10 场景，Stage B 多级
  链规划/事务/回滚；host/sim 验证，真机待测）、`reswin/src/plan.rs` 单测
  （`plan_placement` 与 `plan_placement_chain`，#335/Z170-A/D#324/多级链
  拒绝矩阵）
- `docs/evidence/rebar-place-ovmf-1216/`（Stage B OVMF 负控：无靶惰性 +
  ini 坏值拒跑；v2.2.4-place.1）
- `docs/evidence/rebar-place-bench-1216/`（Stage B Z170-A 台架 6 轮：
  4 拒绝/回滚 → 暗交棒 32G → 明交棒 32G 首次成功；v2.2.4-place.5）
- `docs/evidence/tu106-s3-xve-loss-1226/`（2026-12-26 S3 恢复 0x116：
  `rebar = auto` 8 GiB 冷启全绿 + 进 S3 成功，业主判断 S3 丢 XVE；
  dump/日志/配置归档）
- `docs/evidence/platform-window-qemu-smoke/`（QEMU/OVMF 负控）
- `sim/tests/acpi_crs.rs`（2026-12-16，ACPI `_CRS` 受限求值器 host 测试矩阵；
  真实 DSDT/SSDT-01 金标 + 合成 NVS/静态 Name/失败闭合 + 区域越界/OSYS 来源/
  `_ADR`/`^` 前缀/多根/重复命名空间/宽字段/严格窗口与 RAM 重叠校验）
