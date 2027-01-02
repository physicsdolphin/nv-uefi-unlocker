# 平台资源窗口预检（ReBAR Stage A）

2026-12-10 落地。状态：**Stage A 完成（只读，默认开启）**；**Stage B（窗口内重排）
已实现并经台架验证（§8）**；Stage C（固件/ACPI 扩窗）为独立研究臂（§9；C1 只读求值
与 C3 运行时补丁代码已实现；C3 仅 tx-only，NVIDIA GPU 范围：`acpi_widen` 缺省 = `auto`
全自动 best-effort——无 active ReBAR arm 或平台已有 A4G 窗时零写跳过；按每个 active
ReBAR GPU 的实际孔径需求（`rebar = auto` 由 usable FB 推 rung，显式 pair 取配置孔径）
加 Stage B 兄弟 BAR 搬移余量打包选窗，窗口基址只对齐最大孔径（不再固定每卡 64 GiB）；
支持同一 ACPI PCI root bus 下多 GPU；可显式
`<base>/<len>` 覆盖，`0/0` 关闭。**2027-01-01 在 Z170-A + TU106 上用显式
`acpi_widen = 128GB/64GB` 完成 A4G-off 正控实机读回验证 + S4 恢复，
见 [evidence/tu106-a4g-off-stagec-0101](evidence/tu106-a4g-off-stagec-0101/README.md)**；
单 GPU `auto` 自动选窗已实机验证（`[0x1200000000,0x1404200000)`，
[tu106-auto-stagec-0101](evidence/tu106-auto-stagec-0101/README.md)）；多 GPU
路径仍无实机证据；C2 手工验证仍未执行）。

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

2026-01-01 诊断增补（只读，不改变规划/写入）：预检在正常 profile 追加
`PLATFORM-BLOCKER: non-chain bridge window(s) inside host aperture: ...`，按大小
列出 host aperture 内非目标链桥的 PF/NP 窗口（含 BDF 与窗口类型）；ACPI `_CRS`
trust 拒绝日志附带被拒窗口地址范围；Stage B 无合法放置时在 `REBAR-PLACE: REFUSED`
后追加 `REBAR-PLACE: REFUSED-DIAG - demand ...; ceiling ...; largest ceiling free
hole ...; top blockers in ceiling: ...`，把 ceiling 最大空洞与最大占位窗（来自
`avoid` 时带桥 BDF/类型）直接写清楚。

**`rebar_realloc = best-effort-with-reclaim`（2027-01-01，可选实验档）**：在
`best-effort`（含 GCD 回退）仍无合法放置时，只对非目标链的 sibling root port
PF window 做最小缩窗（`reswin::reclaim`）：按该桥 subtree 内 EFI 可见的
endpoint BAR 与子桥 PF window 计算 1 MiB 粒度最小覆盖窗，无下游资源则禁用该
PF window；只改 bridge window（不碰 endpoint BAR，因此 #446 的 128 GiB iGPU
BAR2 不在此列），旧窗内任何跨窗/异常资源都会拒绝该候选。缩窗与目标链扩窗在
同一 Stage B 保存事务内（cmd/PF 保存→关 MSE→disable-first 写窗→读回→恢复
cmd），witness/pair 失败一并回滚并读回验证。日志 `REBAR-PLACE: RECLAIM` 记录
被缩窗的桥 BDF、旧窗与新窗/disabled。

**向下扩窗保留 sibling BAR（PR #602，2027-01-02）**：GCD-backed `Expand` 会迁移
sibling BAR 时，先尝试 `reswin::plan::plan_preserve_downward`（`PRESERVE-SELECT`）：
在 GCD free-MMIO 覆盖新增段、evaluated `_CRS` containment、对齐、无占用冲突且
零 sibling relocation 的条件下向下扩父窗并保留现有 sibling BAR 地址（B450
xHCI BAR0 迁移后固件缓存失配挂死的修复）。`best-effort` / `best-effort-with-reclaim` /
`auto` 均适用；若 reclaim 已选中缩窗方案则保持 reclaim 事务不被替换。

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
- 不在硬件不转发/不解码、或页表/MTRR/ACPI 不可修的平台上“造出”64G 窗口；只诊断并拒绝（默认 Stage A/B；五层模型见 §8，扩窗/ACPI 补建仅 Stage C 研究臂）。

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
→ GPU cmd 复原 → BAR0[0] PMC_BOOT_0 MMIO 见证 + 活体窗口 containment 复算
→ 新 BAR1 基址 VRAM marker 见证（CR3/CR4 恒等映射可写门控 + 保存/写 marker/读回/
恢复/复核；见下方「新 BAR1 地址 VRAM marker 见证」）。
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

**新 BAR1 地址 VRAM marker 见证（2026-12-31，`reswin/src/witness.rs` + `loader/src/rebar_place.rs::witness`）**：
舞步后、XVE pair 前，在既有 BAR0 `PMC_BOOT_0` 存活与活体 containment 见证之后，额外：
1. 复核 GPU command `MEM decode` 位为 1 且活体 BAR1 config 基址 == 规划 `base`；
2. 用 CR3/CR4 四级页表 walk 验证新 `base` 被固件页表恒等映射且可写（拒绝 CR0.PG=0、
   CR4.LA57、present/RO、非恒等、高位地址）；**不通过则零接触 base**，直接失败回滚；
3. 经 CPU `read_volatile`/`write_volatile` + `mfence` 在 BAR1 offset 0 做
   保存原值 → 写 marker `0xA5C3_5A3C`（若原值恰等于 marker 则写其按位反，保证与
   saved 不同）→ 读回比对 → **无条件恢复 saved** → 复核恢复值；读回不符/恢复不符/
   读失败均返回 `false`，由调用方回滚同一 placement 事务并跳过 pair（恢复失败打
   `CRITICAL` 日志并同样拒绝）；成功时走 `Verdict::Pass` 并记完整读数。
   纯判定与页表 walk 在 host 可测的 `reswin::witness::{judge, identity_mapped_writable_with}`；
   探针**不走 PciIo**（EDK2 per-BAR 路径缓存枚举时旧基址，pass-through 又受
   `RootBridgeIoCheckParameter` 已分配根桥 aperture 限制，会误拒已验证的 Z170-A
   `0x2000000000` 放置）。单点 offset 0（本仓实现；第三方为多点 + 远端采样）。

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
| `rebar_realloc = auto`（ini-only，2027-01-02） | **自动回退档**：先跑完整只读 `best-effort` 规划梯（InPlace → Move → Expand，含 GCD → validated `_CRS`/legacy ceiling 回退）；仅当无合法放置（零写）时，在同一只读规划阶段升级到 `best-effort-with-reclaim`（sibling root-port PF 窗最小缩窗后重规划）。进入 Stage B 写舞步后失败仍走整单读回验证回滚/停机，不在同 boot 重试另一档；`auto` 不包含 `shift-only`（仅 legacy/manual）|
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

40 系 XVE 页由 `XVE_PLM` 锁住，默认六写载荷（FEAT_PLM+XVE_PLM+RECONFIG_PLM+FEAT_PLM_0+XVE_D4_PLM+XVE_D0_PLM）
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

### 平台组合分类与处置（2026-12-16 完善模型；2026-12-31 五层模型修订）

先分清**五层彼此独立的能力**，不要把 BIOS 的 “Above 4G Decoding”（A4G）当成一个硬件门：

| 层 | 决定什么 | 读数/机制 | 本项目状态 |
|---|---|---|---|
| (1) CPU 地址转发 | 超过 DRAM 顶的地址是否被 CPU 转发到 PCIe | Intel 根 00:00.0 config `0xA8/0xAC`（TOUUD，内存顶）；AMD MSR `0xC001001D`（TOP_MEM2）+ 00:18.0 data-fabric 路由 `0x200+0x10*n`（base/limit bits 47:16，ctrl bits 0/1 使能、bits 9:4 路由；不可读/不匹配拒绝） | 已实现于 tx-only `acpi_widen.rs`（`plan_window` 纯决策 + 运行时读取；AMD 需正向 anchor 验证）；**未实机验证** |
| (2) 固件页表 | 新窗口地址是否已在固件页表里恒等映射且可写 | CR3 四级页表 walk（LA57 拒绝；present+writable+恒等映射）；显式 opt-in `acpi_widen_map = direct`：先试 `EFI_CPU_ARCH_PROTOCOL.SetMemoryAttributes` 并全窗重 walk，仍缺失则 journaled 直接 PTE 安装（拆 1GiB/2MiB 大页保留 U/S/NX/PAT）+ BSP CR3 reload + EFI_MP_SERVICES AP TLB shootdown + 全窗逐叶验证 + 验证回滚；CR0.PG/PAE、LA57、SME/SEV/TDX 检查 | 已实现：`acpi_widen.rs`、`acpi_widen_core.rs`、`pagetable_core.rs`、`pagetable.rs`；`off` 默认保持零写拒绝；**direct 路线未实机验证** |
| (3) MTRR 缓存属性 | 窗口区域是 UC/WC 还是 WB（WB 时 CPU 缓存可能应答、见证失真） | MTRR 类型；WB 时经 PI DXE `AddMemorySpace(MMIO)` + `SetMemorySpaceAttributes(UNCACHED)`，MP Services 全核复核，失败回滚 | 已实现：采样分类 + DXE `Add/Set/Remove` + MP `StartupAllAPs` 复核 + WB 回滚；**未实机验证** |
| (4) OS 可见资源广告 | ACPI 根桥 `_CRS` 是否给出 >4G 窗口描述符（Windows 据此分配；缺则 Code 12） | DSDT 内 `_CRS` 改名（4 字节 NameSeg）+ SSDT 新 `_CRS` 调用旧 `_CRS` 并注入/替换 46 字节 QWordMemory；校验和重算、读回、回滚；仅内存、断电即失 | C1 只读求值已实现；C3 运行时补丁代码已实现（tx-only；`acpi_widen` 缺省 `auto` 自动检测/选窗，多 NVIDIA GPU 同一 root bus 按各 active ReBAR 卡实际孔径需求 + 搬移余量打包扩窗、基址按最大孔径对齐，可手动 `<base>/<len>`，`0/0` 关闭）；Z170-A 手动窗正控已实机读回，**auto/多 GPU 尚未实机验证**（§9） |
| (5) 桥窗口/BAR 放置 | 父桥窗、BAR1、兄弟 BAR、帧缓冲、ceiling | 本仓 Stage B（§8）；第三方 `src/launch.rs`（尺寸/BAR/桥窗/帧缓冲搬迁 + VRAM marker 多点多处读回） | Stage B 已实现/台架验证；2026-12-31 起 witness 增加新 BAR1 基址 VRAM marker（CR3 页表门控 + 保存/读回/恢复）；第 (5) 层核心行为不变 |

**修正结论（2026-12-31）**：BIOS 的 A4G 设置主要控制**固件枚举/资源分配与 ACPI 广告**
（第 (4) 层及固件侧的页表/缓存准备），**不必然等于 CPU 物理转发**（第 (1) 层）。在部分
桌面板上（第三方 Scorpion 的 Z97 案例：Z97M-DS3H 无该设置，Z97-P/Z97-K 设置开着但 BIOS
不暴露 >4G 资源）缺的是第 (4) 层，可能还叠加第 (2)/(3) 层。只有当第 (1) 层硬件确实不
转发/不解码，或第 (2)/(3) 层页表/MTRR 无法修补时，才是“软件无法创造硬件解码”的无解
情形；不要把这句话当成对所有“BIOS 无 A4G”主板的整体拒绝。本仓 Stage B 的默认路径与
fail-closed 契约不变：它不修改固件/ACPI，仍只在已有合法窗口/ceiling 内放置（无合法放置
即零写拒绝）；上述 (1)-(4) 的补建属于独立门控的 Stage C 研究臂（§9；C3 代码已在 tx-only 构建中
缺省 `auto` 启用：无 ReBAR arm 或 A4G 可用时零写跳过；自动选窗/多 GPU 路径尚未实机验证，
Z170-A 手动窗正控已读回验证）。

另外，**BIOS 的“分配策略”**（A4G 开着却仍把 BAR 放低/把父口窗口放窄，
Z170-A 与 D#324 隐藏项 off 都是）正是 Stage B 要补的层，不是硬件门。

| # | 组合 | 现场形态 | 机制与处置 | 边界 |
|---|---|---|---|---|
| 0 | BIOS 无 ReBAR + **无 A4G**（默认路径：不补固件/ACPI） | 固件未枚举 >4G：根桥 `_CRS` 缺 >4G 描述符（或为空），EFI 根桥/父口只有 <4G 窗；BAR 可能仍在低 4G 的 64-bit 窗口里 | Stage B **不按地址过滤**：Move 在 live 父口 PF 窗口（无论高低）内找对齐空洞——**会在 <4G 找**；Expand 的 ceiling 可低于 4G，但只可能来自 EFI 根桥描述符或手工 pin（ACPI `_CRS` 路径拒绝 <4GiB 的高内存窗，见 `loader/src/acpi_crs_core.rs` 的 `validate_high_memory_resource` / `declared_qword_memory_windows`）。仅当低地址窗确有对齐空洞时 `rebar_realloc = shift-only` / `best-effort` 的 InPlace/Move 档可放小档。**Stage B 不补第 (1)-(4) 层**；若 (1)-(4) 可满足，属行 0b 的 Stage C 研究臂（未实机验证），不由 Stage B 自动执行 | 32G/2G 档不可能塞进 <4G；32 位空间被 RAM/MMIO 占用且碎片化，512M/1G 也基本无望。软件无法创造硬件解码应狭义理解为第 (1) 层硬件不转发或第 (2)/(3) 层不可修；BIOS 菜单没有 A4G 不等于无解——见行 0b。>4G pin 无效（根口不支持 64-bit PF 时写窗读回失败回滚；即便寄存器写成功，硬件不转发=黑洞）。解锁不依赖 ReBAR——无 >4G 能力时建议不启 ReBAR |
| 0b | BIOS 无 ReBAR + **无 A4G，但五层可补**：(1) CPU 转发存在、(2)/(3) 页表/MTRR 可修、(4) `_CRS` 可在内存补 | 第三方 Scorpion 测试版行为参考（**非本仓实测**）：Z97M-DS3H 无 A4G 设置、Z97-P/Z97-K A4G 开但 BIOS 不暴露 >4G 资源，Windows 11 报告 16 GB/8 GB 窗 | **Stage C 研究臂（2026-12-31 代码落地，2027-01-01 缺省 `auto` + NVIDIA 多 GPU：`acpi_widen_core.rs` + `acpi_widen.rs`，tx-only；须确认门）**：缺省 auto 无 active ReBAR arm 或平台已有 >4G 窗时零写跳过；否则 (1) 读/校验 CPU 路由（Intel TOUUD / AMD TOP_MEM2 + data-fabric 路由）→ (2) CR3 恒等映射检查 → (3) WB 时 DXE `AddMemorySpace` + `SetMemorySpaceAttributes(UNCACHED)` 全核复核（失败回滚）→ (4) DSDT `_CRS` 改名 + SSDT `_CRS` 覆盖（仅内存、易失、校验和重算/读回/回滚）→ (5) 仍由 Stage B 做窗口/BAR 放置；多 NVIDIA GPU 共用一个 root-bus 窗，auto 按各 active ReBAR 卡实际孔径需求（VRAM/显式 pair）+ 兄弟 BAR 搬移余量打包，基址只对齐最大孔径（不再按 64 GiB/卡乘算）；多 root bus 仍拒绝；机制摘要与缺口见 §9 | **C1 只读求值与 C3 运行时补丁代码已实现（tx-only；Z170-A 显式 128GB/64GB 正控已实机读回 + S4 恢复，auto 选窗与多 GPU 尚未实机验证；C2 手工未执行）**；桌面机、确认门、失败零写或停机；AMD 路线第三方亦称“未知”；不写固件/NVRAM；第三方成功不构成本仓证据 |
| 1 | BIOS 无 ReBAR + **A4G**（本机台架） | EFI 只给 288M 低窗 + BAR1 3G；Windows 资源树有 64G 池 @ `0x2000000000` | `rebar_realloc = best-effort`（自动 InPlace/Move/Expand；旧钉池配方 = `rebar_place_at` + Stage B）已实锤明交棒 + S4 全量重放；按五层模型，该机 A4G 开 + 实机 32G 说明第 (1)-(5) 层在该 64G 池上均成立，但 A4G 开本身不是逐层证明，仍以实测 ceiling/读回为准；2026-12-16 起根桥 `_CRS` Method 可只读求值，Z170-A 从 SANV `M64B/M64L` 得到同一 64G@128G raw 池，该模板 non-prefetchable 经 shape/RAM/OSYS 校验为 Medium 自动 ceiling 候选（与实测 pin 一致；实机台架待做）。**钉池必须完整落在解码池内**：`96GB/64GB` 因 base 低于解码池起点 128 GiB，配置读回全绿但在 `rebar_gop` 绑 console 时硬挂死（[证据](evidence/rebar-place-96g-hang-1216/README.md)） | `_CRS` 求值失败/无校验通过的 64-bit 高窗时自动 `rebar_realloc = best-effort` 保守拒绝，不猜地址；此时需逐机测量/钉池。Intel 分配器可参照 ReBARUEFI 以 `PreprocessController` 在 DXE 枚举期只改 ReBAR control 交固件分配器算窗；本 loader 是枚举后 EFI 应用、依安全宪法不改固件/NVRAM，故必须自己补做窗口手术（这就是“难”的来源） |
| 2 | BIOS ReBAR + A4G；卡原生（30 系+）或 Turing 经 XVE；固件把 BAR1/窗口放歪（#335） | Z390-A：BAR1 `0x4050000000` 仅 256M 因子（≥512M floor 出窗硬挂）；父口 `[0x4050000000,0x40ffffffff]` 尾部有 2G 对齐洞 `[0x4080000000,0x40ffffffff]` | **只要 `rebar_realloc = shift-only` 或 `best-effort`（Move 档零桥写）**：自动把 BAR1 搬到现有窗口内对齐空洞（2G→`0x4080000000`），无需 `rebar_place_at`/任何地址 | 只治对齐/越窗，不治容量：无对齐洞或 advertise 需求超过池仍拒绝/Windows Code 12。需要开窗时 `rebar_realloc = best-effort` 自动走 Expand（或 `rebar_place_at` 钉 ceiling）；多级桥链（交换机）现支持 InPlace/Move/逐级 Expand（仅 host/sim 验证，真机待测） |
| 3 | BIOS ReBAR + A4G，但隐藏项 `Above 4GB MMIO BIOS assignment` **off**（D#324） | BAR1 低基址 `0x50000000`、窗口窄、Code 43；开隐藏项后基址 `0x6000000000`、`11/9` → 32G | **候选可绕过（未在该机实测）**：隐藏项只控制 BIOS 分配策略；按五层模型，它影响固件分配/ACPI 广告（第 (4)/(5) 层），不直接改变第 (1) 层 CPU 转发。若 A4G 已开（(1) 有旁证）且 Windows 资源树确有 >4G Large Memory Range，Stage B 可像类别 1 一样用该池 `rebar_place_at`（或 EFI 可见则 `rebar_realloc = best-effort`）搬 BAR1/扩父口窗 | 先验证该机确有 >4G 主机解码池（设备管理器 → PCI Express 根复合体 → 资源 → 大内存范围 + `ssdiag` 默认输出的 PLATFORM-* 块）；若没有，还需按五层模型区分 (1) 不转发还是 (2)-(4) 可补（行 0/0b）；根口无 64-bit PF 或 (1) 不成立 → 无解，只能开隐藏项/BIOS 模。配置/读回全绿≠解码成功（witness 只证 BAR0），最终判据仍是 Windows 枚举；黑洞风险 |
| 4 | **全原生**（BIOS ReBAR + A4G + GPU 原生 + 固件放置健康） | 30 系+ 常见 | 不需要 loader ReBAR 臂（`rebar` 留空默认不写）；解锁仍可选 | 无；别叠写 pair/Stage B |

两个补充结论：

- **“会在 <4G 找窗口吗”**：会，算法本身地址无关——`plan_placement` 的
  pool 就是 live 父口 prefetch 窗口，Move 的 `aligned_hole` 在任意地址
  （含 <4G）找对齐空洞；Expand ceiling 也可给 <4G 范围，但只能来自 EFI 根桥
  描述符或手工 pin（ACPI `_CRS` 求值只收 ≥4GiB 高内存窗）。但只会在**真实
  已解码窗口**内找，不会/不能凭空造窗（五层中任一不可满足即无法造窗，见行 0/0b）。Stage A 的 `NoAbove4G` 只是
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
  按五层模型，该选项影响固件资源分配/`_CRS` 广告（第 (4)/(5) 层），不直接
  证明或否定第 (1) 层 CPU 转发；选项 off 可能只是 BIOS 分配策略，也可能
  伴随根复合体高窗未配置或 `_CRS` 未广告。二者从菜单无法区分，必须实测
  （Windows 资源树 + 父口 64-bit PF + `ssdiag` 默认输出 PLATFORM-*）；有池则
  Stage B 可绕过，没池则按行 0/0b 区分是 (1) 缺失还是 (2)-(4) 可补。

## 9. Stage C（研究，独立门控；C3 Intel 路线已实机验证，C2 未执行）

- **C0（最高性价比）**：诊断隐藏 BIOS 项 `Above 4GB MMIO BIOS assignment`
  （独立于 Above 4G Decoding）。D#324 已证开启后基址到 `0x6000000000`、
  `11/9` → Windows 32G。loader 只读检测/提示，不写 NVRAM。
- **C1（只读，已实现）**：解析 `_CRS`/MMIOH/RC 寄存器，判断窗口能否放宽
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
  `_CRS` ceiling 实机台架验证待跑。**C1 边界**：只做根桥 `_CRS` 求值与校验，
  不改表、不探测/修改 CPU 路由、页表或 MTRR，不构成 Stage C 执行臂。
- **C2（手工验证，未实机验证）**：按 X58Above4G 先例，手工 DSDT 加 QWordMemory +
  EFI 配硬件寄存器 + 预放置，在 Z170-A（或 Z97 类板）验证 Windows 保持既有分配。
  **截至 2026-12-31 尚未执行**。
- **C3（loader 运行时 `_CRS` 补丁，2026-12-31 已实现为 tx-only 研究臂；2027-01-01 缺省
  `auto` + NVIDIA 多 GPU；自动/多 GPU 路径未实机验证）**：
  代码门控为 ini-only `acpi_widen`（仅 `tx` 构建 + 确认门；默认 read-only 构建不含该路径）：
  缺省/`auto` = 全自动 best-effort；`<base>/<len>` = 显式手动窗；`0/0` = 关闭（零读写）。
  **页表策略（2027-01-01，#495）**：ini-only `acpi_widen_map = off|direct`，默认 `off`
  保持既有 fail-closed（采样窗 CR3 四级 identity+writable 不满足即零写拒绝）；`direct`
  仅在 route/占用/MTRR/SSDT staging 等全部预检通过后动作：先尝试标准
  `EFI_CPU_ARCH_PROTOCOL.SetMemoryAttributes` 并全窗重 walk，仍缺失时直接安装
  identity+writable PTE（2 MiB 内叶 + 4 KiB 边叶，拆分 1 GiB/2 MiB 大页保留
  U/S/NX/PAT，boot-services 页分配并零化，BSP CR3 reload + EFI_MP_SERVICES 全 AP
  TLB shootdown，全窗 leaf 验证）；任一失败按日志逆序恢复 PTE/释放页并校验，回滚失败
  停机；CR0.PG/PAE、CR4.LA57、SME/SEV/TDX 均 fail-closed。映射页在交棒前保留（不假设
  OS 沿用固件页表）。`sim/tests/acpi_widen_map.rs` 9 场景 host 测试；**未实机验证**。
  **范围：仅 NVIDIA GPU**（所有选中目标 vendor 必须为 `10de` 且通过 per-card
  identity/PROM 门控）；多 NVIDIA GPU 共用同一个 `\_SB` PCI root bus 设备（plan_bus_crs
  仍拒绝 `\_SB.PCI0`+`PCI1` 类多 PCI bus 设备）。
  `loader/src/acpi_widen_core.rs`（纯逻辑）：严格 AML 扫描 DSDT/SSDT 取唯一
  `\_SB` 下 PCI bus（`_HID` PNP0A08/0A03）与唯一 `_CRS`（Name/零参 Method），
  私有名 `WCRS/WWIN/NVUU/W...` 全表冲突检查（helper 名固定为项目前缀 `NVUU`；原 `WCHK` 与 ASUS 共享 DSDT 冲突，见 #694），`_CRS`→`WCRS` 4 字节改名 +
  checksum 重算；独立生成 SSDT（46 字节 QWordMemory 描述符 `[base, base+len-1]`
  + `NVUU` 字节 OR helper + 新 `_CRS`：遇空 64-bit 描述符原地填充，否则
  `ConcatenateResTemplate` 追加）；`sample_addresses` + `plan_window` 校验
  （>4GiB/对齐/物理位数上限/占用重叠/CPU route/MTRR 分类）；`auto_window` /
  `auto_layout` 按各 active ReBAR 目标的实际孔径需求（power-of-two MiB）+ Stage B
  兄弟 BAR 搬移余量（`placement_scan.behind_bars` 字节数 2× + 1 MiB）降序打包，窗口
  基址只对齐最大孔径（不要求按整窗长度对齐）；`auto_window_with_len_align` 在相同
  route/floor/ceiling/occupancy 规则下搜索首个空闲 slot（例：两块 8 GiB 卡 → 24 GiB
  + 64 MiB 窗、8 GiB 基址对齐，而非 128 GiB 窗）。
  `loader/src/acpi_widen.rs`（tx-only）：目标选择复用 `select_tx_targets`（缺省全部
  枚举 NVIDIA 卡，`select_bdf` 钉单卡）；auto 仅针对 active ReBAR pair/auto arm 的卡，
  无此类卡时零写跳过；已有 >4G `_CRS` 或 EFI root host pool 时判定为 A4G 可用并零写
  拒绝；逐个目标做 identity/PROM 门控与 placement_scan 合并占用/host-pool 检查；拒绝
  移动端（FACP PM profile 2/8）/多 PCI bus/未知 AML；Intel TOUUD 或 AMD TOP_MEM2 +
  data-fabric（正向 anchor 验证）；CR3/CR4 四级页表恒等可写检查；MTRR 全 UC/WC 免写、
  全 WB 时 PI DXE `AddMemorySpace(MMIO)` + `SetMemorySpaceAttributes(UC)` + MP
  Services 全核复核（失败 `Set(WB)` + `Remove` 回滚）；`EFI_ACPI_TABLE_PROTOCOL` 安装
  SSDT（`ACPI_RECLAIM` staging）→ 复走 RSDP/XSDT 读回 → DSDT `_CRS` 改名 + checksum
  （页表缺失且 `acpi_widen_map = direct` 时，在 SSDT staging 后、MTRR/表写入前执行上述
  standard-interface → direct PTE 映射事务，并纳入同一 `Rollback` 逆序回滚）
  → 全表 SHA-256/校验和读回；任一步失败逆序回滚并读回验证，回滚验证失败停机不进
  Windows。`acpi_crs_core` 扩展 `ConcatenateResTemplate` (0x84) 使同 boot 的
  `platform.rs`/Stage B 可求值新 `_CRS`。`main.rs` 在确认门后、`tx_phase` 前调用
  （`rebar_realloc = best-effort` 或 `rebar_place_at` pin 可在同 boot 消费新窗口）。
  **验证边界**：2027-01-01 Z170-A + TU106（A4G-off）用显式 `128GB/64GB` 完成 SSDT/DSDT
  读回、同 boot Stage B 消费、pair/witness、S4 恢复；同日单 GPU `acpi_widen = auto`
  按实际 8192 MiB 需求生成 `[0x1200000000,0x1404200000)` 并完成同链路 + S4 恢复
  （[tu106-auto-stagec-0101](evidence/tu106-auto-stagec-0101/README.md)）；多 GPU
  打包/按各卡需求选窗仍仅有 host/sim 测试，尚无真机证据；AMD route、QEMU/OVMF、
  DXE/MP 路径仍待实测；不支持
  5 级 paging；不检查 fixed MTRR/SMRR；条件块 (`If/Else/While`) 内 bus/`_CRS` 不分析
  （可能拒绝）；原地填充不重算既有非零 EndTag checksum；仍禁止写固件/NVRAM。

停止条件：五层中任一层不可满足——(1) CPU 不转发/不解码、(2) 页表不可映射、
(3) MTRR 不可修/全核不一致、(4) AML 形状不可原地补（computed `_CRS`/无描述符/
无空间/多 PCI bus/命名冲突）、(5) 无可放窗口——或 Windows 拒绝；此时文档给
ReBarUEFI/UEFIPatch/BIOS 路线。

- **现场报告数据点（#460，2026-12-30 报）**：ASUS Sabertooth 990FX R2.0（AM3+，BIOS 无 A4G/ReBAR）+ RTX 2060 `1f08`。报告者检查 `DSDT.dsl` 称 AML 已含 64-bit 描述符 `QWordAS(Mem)`（tag `0x8A`），但二进制中为零占位、依赖固件启动时回填（第三方观察，本仓未复核；证据 [issue460-1f08-sabertooth-1230](evidence/issue460-1f08-sabertooth-1230/README.md)）。两点提示：有模板≠OS 可见窗，且需区分“固件启动回填的零占位”与“运行时 SSDT 覆盖”；AM3+（family 0x15）的 (1) CPU 转发/路由、(2)(3) 页表/MTRR 仍未知，当前 `acpi_widen` AMD 路线仅接受可验证 data-fabric 路由（family ≥0x17），990FX 会以 `AmdFabricUnverified` 拒绝，尚不能作为该臂测试目标。

### 外部同类实现（行为级参考，2026-12-31 归档）

来源：<https://github.com/Wallsy19/scorpions-rebar>（本地只读 clone
`.scorpions-rebar-src`，HEAD `09b9dbd`，2026-12-30，版本 `1.9.3-test.11`）。
**这是第三方声明/测试版行为参考，不是本项目的实机证据；其代码为 GPL-3.0-only，
不得复制进本仓**（本项目 GPL-2.0-only，只做行为级独立重实现，不摘抄代码）。
README 自述边界：仅桌面机、测试版；实机 Windows 11 成功仅列 Gigabyte Z97M-DS3H
（BIOS 无 A4G 设置，RTX 3060 16 GB）、ASUS Z97-P 与 Z97-K（A4G 开但 BIOS 不暴露
>4G 资源）；查看 74 块板、适配 65 块；多数 X99/X299/Threadripper 不适配；笔记本
排除；AMD 处理器是否转发这些地址“未知”；无 A4G 场景未测睡眠；反作弊警示。

其机制（已对源码核对，仅行为摘要）：

- **候选地址与 (1)(2)(3) 前置检查**（`src/place.rs`、`src/cpu.rs`）：没有已知 >4G
  窗口时置 `untold`。Intel 读根 00:00.0 config `0xA8/0xAC`（TOUUD，内存顶，只接受
  合理区间）；AMD 读 MSR `0xC001001D`（TOP_MEM2）+ 00:18.0 data-fabric 路由
  `0x200+0x10*n`（base/limit 存 bits 47:16，ctrl bits 0/1 使能、bits 9:4 路由；
  不可读、不匹配或目标卡自身窗口不在路由内即拒绝）。候选区采样点须经 CR3 四级
  页表 walk 为可写恒等映射（LA57 拒绝），且 MTRR 类型 ≤1（UC/WC）。
- **WB 区域缓存排除**（`src/cache.rs`）：若区域被 MTRR 记为 WB，调用 PI DXE
  Services `AddMemorySpace(CARDS, base, len)` + `SetMemorySpaceAttributes(UNCACHED)`
  （README 称与 EDK2 PciHostBridgeDxe 为 >4GB 卡所做的相同），随后检查 MTRR 与
  MP Services 全核一致性；任一不符则 `SetMemorySpaceAttributes(WRITE_BACK)` +
  `RemoveMemorySpace` 回滚，并在任何窗口写之前拒绝。README 自述该全核 DXE 路径
  “截至目前只在仿真 PC 上跑过”。
- **ACPI `_CRS` 覆盖**（`src/root.rs`）：FACP→DSDT；定位唯一自有 PCI bus
  （`_HID` PNP0A08/0A03）及其 `_CRS`（Name 或零参 Method）；多自有 PCI bus
  （X79/X99/Threadripper 类）、未知 AML、命名冲突或本程序名称已存在均拒绝。经
  `EFI_ACPI_TABLE_PROTOCOL` 装入小 SSDT，定义新 `_CRS` 调用旧 `_CRS` 并注入/替换
  46 字节 QWordMemory 描述符；随后在内存中把 DSDT 原 `_CRS` 改为另一 4 字母名并
  修正 DSDT 校验和（要求页可写、读回验证；回滚时卸载表并改回）。仅内存修改、断电
  即失；README 原话“changes one name of four letters in the board's table, in the
  PC's memory alone”。
- **窗口落位与见证**（`src/launch.rs`）：尺寸写 + BAR 搬迁 + 父桥窗扩窗 + 卡内/
  兄弟 BAR 搬迁 + GOP 帧缓冲重定位后，在新基址写 VRAM marker 并在多点读回
  （首像素标记 + 远端采样；Pascal/Volta 还识别卡自己的拒绝值），再交棒；任一步
  失败全量回滚。
- **多 GPU 与非 NVIDIA（行为对照，2027-01-01 源码核对）**：scorpions 最多接受 4 张
  GPU，逐卡独立选窗/槽位/桥链；多卡同时改窗仅在仿真中测试，仍拒绝多块板级 PCI
  bus 设备；共用同一槽位的 GPU 对跳过；ACPI `_CRS` 以并集窗（min base/max end）
  覆盖。其非 NVIDIA 路线不依赖 XVE pair：NVIDIA Turing 用 vendor cfg
  `0x600/0x604/0x60c` + `SIZE_OVERRIDE 0x610` 及固定 cap `0xbb0/0xbbc/0xbc0`，
  Pascal/Volta 用 BAR0 `WINDOW_BLOCK 0x1704`/`WINDOW_SIZE 0x1708`；AMD 走 BAR0
  `0x10` 目标、内存寄存器在 BAR5 `0x24` 之后（Polaris `0x5428` / Radeon `0x378c`），
  Intel Arc 走 BAR2 `0x18`、内存 `0x1083a0`；RTX30+/AMD/Intel 等通用路径从
  PCIe extended capability list `0x100` 起动态发现标准 ReBAR 扩展 cap `0x15`
  并按其 BAR control 位操作。**本项目当前按业主范围只实现 NVIDIA GPU**；通用
  cap `0x15` 与其他厂商寄存器路线暂不纳入。

本仓可复用的现成部件（均不含第三方代码）：

- `loader/src/acpi_crs_core.rs` —— 受限 AML 求值器：根桥 `_CRS` Name/零参 Method、
  OSYS=0x07DF 覆盖、只读 host 回调、严格窗口/置信度校验；可用于 C1 基线求值与
  C3 覆盖模板的离线校验。
- `loader/src/acpi_patch_core.rs` —— `fix_checksum`/`checksum_ok`、编辑预校验/
  应用/读回/回滚、多表事务（`apply_transaction`）、`build_appended_table`、
  `synth_seg_rename_edit`（4 字节 NameSeg 改名）、`tree_entry_edit`（XSDT/RSDT
  表项改指针）；是 DSDT `_CRS` 改名 + 校验和与 SSDT 拼接的底层原语（当前服务
  设备 guard-helper 描述符，需新增 `_CRS` 专用定位/生成器）。
- `loader/src/acpi_patch.rs` —— 活 ACPI 表遍历与 RSDP/XSDT 校验；现有 guard-helper
  路径把一个宿主 SSDT 复制到 ACPI reclaim、追加 helper AML、最后改 XSDT 表项，
  全程读回/回滚/不可恢复即停机。可作为 SSDT 注入载体（与第三方的
  `EFI_ACPI_TABLE_PROTOCOL` 安装方式不同，需评估 C3 采用哪种）。
- `loader/src/platform.rs` —— PciIo 枚举、根桥/父桥窗与占用扫描、`_CRS` 求值集成、
  host aperture 规划与只读预检；GCD free-MMIO 描述符查询在
  `loader/src/rebar_place.rs`（只读 `GetMemorySpaceDescriptor`）。
- `loader/src/rebar_place.rs` —— Stage B 规划/pin/ceiling/事务日志/回滚/读回
  见证；可作为第 (5) 层引擎，在第 (1)-(4) 层门控通过后复用。

我方 C3 实现与仍缺项（2026-12-31）：

已落地（本仓独立实现，不含第三方代码）：

- **第 (1)(2)(3) 层与 (4) 层覆盖**：`loader/src/acpi_widen_core.rs` +
  `loader/src/acpi_widen.rs`（tx-only；`acpi_widen` 缺省 `auto` 全自动 best-effort，
  支持同一 root bus 下多个 NVIDIA GPU、`<base>/<len>` 手动覆盖、`0/0` 关闭；见上）。
  复用 `acpi_patch_core` 的 checksum/SHA-256 与 `acpi_crs_core`（扩展
  `ConcatenateResTemplate`）；`platform.rs`/Stage B 可在同 boot 消费新 `_CRS`。
- **新结果 VRAM marker 见证**：`reswin/src/witness.rs`（`judge` +
  `identity_mapped_writable_with`）+ `loader/src/rebar_place.rs::witness`（保存/
  写 marker/读回/恢复/复核，失败回滚并跳过 pair；`sim/tests/rebar_witness.rs`
  7 场景、`reswin` 94 测试）。
- **门控与策略**：ini-only `acpi_widen`（tx 构建 + 确认门；缺省 `auto` 零写跳过
  非目标场景/已有 A4G 窗，`0/0` 关闭）；`cargo efi` 默认 read-only 产物不含该路径；
  任一目标/层校验失败即拒绝，失败零写或验证回滚，回滚失败停机；不写固件/NVRAM。

仍缺/未实机验证：

- **C2 手工证据未执行**；C3 运行时路径已在 Z170-A + TU106（Intel TOUUD 路线，
  A4G-off）完成真机读回验证：SSDT/DSDT 校验和与表树读回、同 boot Stage B 消费新
  `_CRS` 窗口、Windows S4 恢复均通过（[tu106-a4g-off-stagec-0101](evidence/tu106-a4g-off-stagec-0101/README.md)）；
  QEMU/OVMF 与 AMD 路线仍未实测；
- 5 级 paging（LA57）拒绝；AMD route 需正向 anchor 验证且未实机；fixed MTRR/SMRR
  未检查；移动端仅看 FACP Preferred PM Profile（未查 SMBIOS）；
- 条件 AML（`If/Else/While`）内的 bus/`_CRS` 不分析；原地填充未重算既有非零
  EndTag checksum；
- S3 行为仍未覆盖（此前已确认 ReBAR 不兼容 S3）；S4 恢复已在本机正控通过。

## 10. 参考项目对照

| 项目 | 时机 | 写什么 | 对本项目 |
|---|---|---|---|
| ReBarUEFI | DXE 枚举期 `PreprocessController` | 仅 ReBAR control | 时序不可借用；cap 解析/尺寸选择算法可借鉴 |
| NvStrapsReBar | DXE 枚举期 + PSTRAPS | straps/control/桥临时窗口 | Turing strap 路线参考；S3 boot script 是保留项 |
| GpuMMIOFix | ReadyToBoot app | 32-bit BAR + 桥 NP 窗口 | 最接近的时机模型；搜索/校验/回滚可借鉴；**仅 32 位、PF 桥窗口分支是死代码、不碰 ACPI** |
| barfix (Linux) | 运行时 | 64-bit PF 窗口内对齐空档、关解码→桥→control→BAR | Stage B 的顺序模板；`allocate_resource` 探针不可移植 |
| X58Above4G | pre-boot app + 手工 DSDT | QPI LMMIOH/GMMIOH | 关键证据：**Windows 保留既有分配，但不会主动搬进新窗口** |
| x79-above4g | Linux 用户态 NVRAM | Setup MMIOH | 仅 Linux/特定板；MMIOH 常 locked |
| Scorpion's Rebar | UEFI 应用（pre-boot，测试版） | DSDT `_CRS` 改名 + SSDT `_CRS` 覆盖；A4G-off 路径的 TOUUD/AMD 路由 + CR3/MTRR 检查 + DXE/MP 缓存排除 + BAR/桥窗/帧缓冲搬迁与 VRAM marker 读回 | **第三方行为级参考（非本仓证据）**：GPL-3.0-only，不复制代码；五层模型与 A4G-off 研究臂来源；本地只读 clone `.scorpions-rebar-src` HEAD `09b9dbd`（2026-12-30，`1.9.3-test.11`），仅桌面/测试版，AMD 路由未知，C2/C3 未由本仓实机验证 |

## 11. 验证状态（2026-12-16，2026-12-31 增补）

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
- Stage B VRAM marker 见证（2026-12-31）：`reswin/src/witness.rs` 单测（judge 全
  分支 + 页表 walk 4 级/2M/1G/RO/缺失/非恒等/高位拒绝）+ `sim/tests/rebar_witness.rs`
  7 场景（live pass、96G 形态未解码回滚且不跑 pair、stale/cached 读回拒绝、restore
  不符拒绝、页表未映射零接触、Move 路径等）；`cargo xt` 28 suites 全绿；`cargo efi`
  保持 read-only（witness/CR4/marker 字符串不在默认产物）；`cargo efi-tx` 通过。
- #495 pre-claim gate + SBR sibling restore（2027-01-01）：`reswin::plan::preclaim_skip`
  + `platform::PreflightVerdict`/`rebar_place::gcd_may_escape_low_pools` 在 Stage A
  宿主孔径 `limit=NoAbove4G`（无 pin、无 GCD 高地址逃生、非 `rebar_force`）时于
  claim/SBR 前跳过整个 ReBAR arm；`revive.rs` 在 SBR 前快照同设备 sibling function
  的 BAR/ROM/COMMAND，复位并恢复目标 baseline 后逐项读回校验（不符则 fail-closed）。
  `reswin` 95/95（新增 preclaim 单测）、`cargo xt` 全绿、`cargo efi` read-only 与
  `cargo efi-tx` 编译通过。**2027-01-01 实机（Z170-A + TU106，A4G 负控 S4 恢复 boot）**：
  Stage C `ACPI-WIDEN` 如预期拒绝（既有 `_CRS` >4 GiB 窗 `[0x2000000000,0x2fffffffff]`），
  Stage B + CFG/CTL pair + VRAM witness 全绿；SBR 前快照并按原值读回恢复 3 个 sibling
  function（`01:00.1/.2/.3`），Fix 1 实机验证通过。随后 TX 因 WPR2 已初始化
  （`lo=0x1bf000 hi=0x1bfe00`，`GFW_BOOT=0x101`）按设计 EBUSY 拒绝（`unlock=false`，
  零 MMIO 写/零复位）；该次 boot 的 `rebar_then_tx` 预臂已拆 GOP 且跳过中间重建，
  EBUSY 分支未恢复 native GOP → 实际观察到暗交棒（`DETACH: no GOP handles`，无
  `NATIVE-GOP` 行）。已修复：`main.rs` 的 `recover_early_console` 在 ReBAR 预臂
  确实拆过目标 GOP 且 `reconnect != off` 时，为 EALREADY/ECLAIMUNREADABLE/EWARM/
  EBUSY 等提前拒绝分支重建 native GOP（当时单独的 ETPCUNSUPPORTED 分支已并入
  2027-01-01 的 TPC-EDIT 隔离失败降级路径）；该修复在下一轮 log 实测
  生效（`TX-EBUSY: ... rebuilding native GOP` → `NATIVE-GOP: complete`，明亮交棒）。
  但同轮 HANDOFF-OUT 读回 `wpr2_lo=0x1ffffe00 wpr2_hi=0x0`（冷态值），推翻了
  “WPR2 非零=入口非冷”的判断：**EBUSY 是自造 SBR 后内部 reboot 尚未稳定时的
  假阳性**。#445 把固定 2 s settle 换成 100 ms vendor-ID 轮询，vendor 在 de-assert
  后约 100 ms 回复，但 GPU 内部 GFW/WPR2 仍在 re-provision；ReBAR 预臂跳过中间
  native-GOP 重建后，TX claim 在约 330 ms 读到 `WPR2 up / GFW_BOOT=0x101` 而
  EBUSY。旧流程的 2 s settle（或中间 native-GOP 的 ~700 ms）掩盖了它。
  修复：`revive.rs` 在 vendor 恢复后的 config restore 之后轮询 `WPR2`/`GFW_BOOT`
  （100 ms 间隔、10 s 超时、要求 de-assert 后至少 500 ms 且连续两次 `WPR2_HI==0`，
  或 `WPR2` 非零但 `GFW_BOOT==0xff` 固件窗完成），取代写死的 2 s sleep；并新增
  pre-SBR / 每次状态变化 / post-settle 的 `WPR2`/`GFW_BOOT` 日志以验证入口冷态与
  settle 后状态。新 TX 已部署 H 盘（SHA-256
  `d28303c9184aa34bd329c0c067d57a35c14f829169750a8550ac0232e41aa0d6`）待复测。
  S4 恢复能继续进入 Windows 仍只证明 ReBAR 几何/配对成功，**不证明**该轮 boot 的
  TPC/SS 解锁生效（`tu10x:unlock=false`）。
- Stage C 实现（2026-12-31，tx-only `acpi_widen`；2027-01-01 缺省 `auto` + NVIDIA
  多 GPU + 手动覆盖/`0/0` 关闭）：
  `sim/tests/acpi_widen.rs` 21/21（DSDT 扫描/改名/checksum/冲突/多 bus/malformed、
  归档 Z170-A/Y9000K/D297 DSDT 扫描、SSDT 字节/checksum/描述符、
  `acpi_crs_core` 端到端求值生成 `_CRS`、Window/MTRR/route 决策矩阵、auto 自然对齐
  选窗/占用跳步/TOUUD floor/36-bit 无窗拒绝、显式 pair 需求公式、按实际孔径需求打包
  （两块 8 GiB 卡 = 24 GiB+64 MiB、基址对齐 8 GiB、占用跳步到下一 8 GiB 边界））；
  `txini` 49/49（含 `acpi_widen` 缺省 `Auto`/`auto`/手动/`0/0` 解析）；`cargo xt`
  全绿、`cargo efi` 保持 read-only、`cargo efi-tx` 编译零错误。**2027-01-01 实机正控
  （Z170-A + TU106，BIOS A4G 关闭）**：`acpi_widen = 128GB/64GB` 首次完成 SSDT
  `[0x2000000000,0x3000000000)` 注入 + DSDT `_CRS -> WCRS` 改名，表树/校验和/SHA-256
  读回全部 PASS；同 boot Stage B 以 `source evaluated _CRS` 的 GCD 窗口
  `[0x2000000000,0x2fffffffff]` 完成 8 GiB 放置、pair、witness、SBR settle（600 ms
  轮询）+ TX 解锁（`tu10x:unlock=true`）与 native-GOP 重建；业主实测 S4 休眠恢复
  正常。完整日志/读回：
  [`docs/evidence/tu106-a4g-off-stagec-0101/`](evidence/tu106-a4g-off-stagec-0101/README.md)。
**auto 自动选窗（单 GPU）已实机验证**：2027-01-01 Z170-A + TU106 用
`acpi_widen = auto` 按 8192 MiB usable FB → `13/7` 需求 8 GiB + 兄弟 BAR 余量
（`0x41a0000`）生成 `[0x1200000000,0x1404200000)`（8258 MiB、8 GiB 基址对齐），
Stage B/witness/pair/解锁全绿，S4 休眠恢复成功（[tu106-auto-stagec-0101]
(evidence/tu106-auto-stagec-0101/README.md)）。**多 GPU 打包/按各卡需求选窗仍仅有
host/sim 测试，尚未实机验证**；S3 不覆盖；QEMU/OVMF 与 AMD 路线仍未实机验证。
含缺省 `auto` + NVIDIA 多 GPU + 按实际孔径需求/兄弟 BAR 余量打包的 TX 构建已部署
H 盘（SHA-256 `b015183930ad15c12da05017a6f7940eb4ef34576ae522b22d7022ccd2dc43a3`，
`tx.ini` 设为 `acpi_widen = auto`；备份 `bootx64.efi.bak-20270101-pre-auto`
（旧 polling-settle 构建）、`bootx64.efi.bak-20270101-pre-dynamic`（上一版固定
64 GiB/GPU 自动构建）与 `tx.ini.bak-20270101-pre-auto`）。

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
- `docs/evidence/tu106-a4g-off-stagec-0101/`（2027-01-01 A4G-off 正控：Stage C
  `_CRS` 扩窗 + Stage B + ReBAR pair + 解锁全绿 + S4 恢复；首个 Stage C 运行时
  真机读回证据）
- `docs/evidence/tu106-auto-stagec-0101/`（2027-01-01 A4G-off 自动选窗：按实际
  usable FB/ReBAR 需求 + 兄弟 BAR 余量打包 `[0x1200000000,0x1404200000)`，Stage B/
  ReBAR/解锁 + S4 恢复通过；单 GPU auto 首次实机验证）
- `docs/evidence/platform-window-qemu-smoke/`（QEMU/OVMF 负控）
- `sim/tests/acpi_crs.rs`（2026-12-16，ACPI `_CRS` 受限求值器 host 测试矩阵；
  真实 DSDT/SSDT-01 金标 + 合成 NVS/静态 Name/失败闭合 + 区域越界/OSYS 来源/
  `_ADR`/`^` 前缀/多根/重复命名空间/宽字段/严格窗口与 RAM 重叠校验）
- `sim/tests/rebar_witness.rs` + `reswin/src/witness.rs` 单测（2026-12-31，Stage B
  新 BAR1 基址 VRAM marker 见证与 CR3 页表 walk；host/sim）
- `sim/tests/acpi_widen.rs`（2026-12-31，Stage C `_CRS` 扩窗核心/SSDT 生成/
  `ConcatenateResTemplate` 求值；host/sim；无实机证据）
- 第三方行为级参考（**非本项目证据**，2026-12-31 核对）：<https://github.com/Wallsy19/scorpions-rebar>
  —— 本地只读 clone `.scorpions-rebar-src` HEAD `09b9dbd`（2026-12-30，
  `1.9.3-test.11`，GPL-3.0-only）；查看 `src/place.rs`、`src/cpu.rs`、
  `src/cache.rs`、`src/root.rs`、`src/launch.rs` 及 README “Boards without Above 4G
  Decoding”。仅用于五层模型/Stage C 行为对照，不复制代码，不作为本仓实机证据。
