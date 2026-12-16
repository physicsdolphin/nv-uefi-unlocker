# 平台资源窗口预检（ReBAR Stage A）

2026-12-10 落地。状态：**Stage A 完成（只读，默认开启）**；Stage B（窗口内重排）
与 Stage C（固件/ACPI 扩窗）为独立门控/研究臂，本文只给设计边界。

相关代码：`reswin/`（纯逻辑 + host 测试）、`loader/src/platform.rs`（UEFI 侧预检）、
`sim/tests/platform_window.rs`（场景测试）、`tools/ssdiag --platform-window`（in-OS 镜像）。

## 1. 问题：四个决定 ReBAR 终态的层

历史实现只写 GPU 侧三件套（XVE 广告位 `0x610`、控制 `0xBC0`、Ada 的 CYA/CFG），
把放置完全留给 Windows。现场证据表明终态由四层共同决定，而其中三层我们此前没有读数：

| 层 | 决定什么 | 读数来源 |
|---|---|---|
| GPU 广告（advertise field） | pci.sys 的**需求窗**：最大广告档的对齐窗，不是 select | XVE `0x610` / cap 掩码 `0x88bbc` |
| BAR1 基址的 2 的幂因子 | 硬件可解码的最大对齐孔径 | config `0x14`/`0x18` |
| 平台池 + 占用 | 能放下多大、放在哪 | 父桥 config `0x20/0x22`、`0x24/0x26/0x28/0x2c`；ACPI `_CRS`（提示）；PCI 占用 |
| OS 仲裁 | 最终是否接受/重排 | 只能事后用 `ssdiag --platform-window` 观测 |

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
  ├─ RSDP→XSDT/FACP→DSDT/SSDT：静态 _CRS（提示，带置信度）
  └─ reswin::plan::decide_arm(input, enforce)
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
- **两个池、两个问题**（2026-12-10 修正，含当日实机修正）：
  - `static`：固件**已分配**的父桥窗口能否在当前基址放下 pair——这是"这个 boot
    的现状"，不是平台容量；
  - `OS`：host aperture（`PciRootBridgeIo::configuration()` 的内存资源描述符，
    prefetchable 优先）+ `allow_relocate` 的 what-if。注意 **EFI 时这些描述符
    仍是当前分配，不是容量**：Z170-A 实测只有 289 MiB + 256 MiB，而同一 boot
    之后 Windows 仍交付 32G。所以 OS 计划的 `fits=false` 不是最终判决，
    `fits=true` 也只说明"在 EFI 可见范围内能放下某档"（实机把它压到 256 MiB
    档：`limit=WindowTooSmall`）。
  `enforce` 只对 **host aperture** 生效且只是启发式；在"Windows 会重仲裁根桥
  窗口"的平台（Z170-A）上它没有可靠依据，默认必须保持 `log`（实机若 enforce
  会把已证 32G 配方压成 256 MiB）。host aperture 读不到时 fail-open 回请求
  pair（打印 `REBAR-PREFLIGHT` 说明），绝不拿已分配窗口误杀配方。
- **配置空间桥窗口是权威**；`_CRS` 只是提示（Method 编码/SSDT 缺失时置信度降级）。
  低置信度模型下 `enforce` **拒绝改写**而不是猜（fail-closed）。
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

默认 `rebar_fit = log`：预检只打印，请求 pair 原样写入——Stage A 是观测层，
不改变既有现场行为。`rebar_fit = enforce`：

- 有可放置档 → 把 `(select, advertise)` 收到计划档（例如 `15/10` → `15/9`）；
- 无可放置档或置信度低 → **整个 rebar 臂零写跳过**；若 `rebar_then_tx` 同时武装，
  解锁事务继续（两个臂解耦）。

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
读数能预测 OS 的最终池**；`enforce` 在这类平台上若生效会误杀配方，默认
保持 `log`。两个计划都打印，避免把"EFI 可见范围"误读成"容量"。

**写入侧护栏（`rebar_check_target`，2026-12-10 修订）**：rebar arm 在任何写之前
仍读 BAR1 base，但规则从"target 必须整除基址"改为**只拒绝 floor==0**：
`floor = base & !(size-1)`；floor 非零即允许（硬件把窗口下取整到 floor）。
现场反例：`0xc0000000` + 11/9 → floor `0x80000000`（Windows 仍交付 32G，
同 boot SS 事务全绿）；即使 floor 窗口包住本卡 BAR0/BAR3（round-20 几何），
也只打印 note 不拒绝——READBACK 会在第一次 PLM 读回就抓住被遮挡的 BAR0。
D#324 的 `0x50000000` + 2G 仍 floor=0 → REFUSED、广告与控制器零写。

诊断工具侧：`ssdiag --platform-window` 在 Windows 内打印同源结论——
父桥链 ECAM 窗口、DSDT `_CRS` 提示、全部 PCI devnode 占用、当前/广告档与
`reswin` 计算的 ceiling。Code 12 / Code 43 / 黑屏报告请附这一段。

## 6. 实测 ceiling 表（截至 2026-12-10）

| 平台 | 池 | BAR1 基址 | 结论 |
|---|---|---|---|
| Z170-A + TU106 2070 | 64 GiB（扣占用/对齐后 32 GiB） | `0x2000000000` | advertise 9 上限；field 10 → Code 12 |
| B550I + GA106M 3060 | 64-bit 窗口上限 | `0x7800000000`（16G 档） | 16G 可用；32G 死在进内核前 |
| D#324 2080Ti 22G，隐藏项关 | — | `0x50000000`（256M 因子） | `8/9` Code 43；不接受改写 |
| D#324 同卡，`Above 4GB MMIO BIOS assignment` 开 | 大窗口 | `0x6000000000` | `11/9` → Windows arbiter 32G |
| AD107 4060L G614JV | cap 已是 8G=VRAM | — | 无 ReBAR 余量；XVE PLM 关闭 |

（新平台读数请追加本表并附 `ssdiag --platform-window` 原文。）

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
   `enforce` 在这类"Windows 会重仲裁根桥"的平台上没有可靠依据，默认保持
   `log`；OS 计划的真正读数只能在系统内用 `ssdiag --platform-window` 拿。
2. **桥窗口解码必须 `0xfff0` 掩码**——修复已落在 `reswin::bridge`，loader 与
   `ssdiag` 共用。

修复后在 32G Windows 态跑 `ssdiag --platform-window` 验证（2026-12-10）：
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

三层优先：`InPlace`（现基址已对齐+包含+无占用重叠→只写 pair）→
`Move`（现有窗口内 size 对齐空洞→搬 BAR1，**零桥写**；#335 板
9/10/11 档全走这层）→ `Expand`（ceiling 内取对齐基址，窗口扩为
{须保留的窗内占用} ∪ {新孔径} 的 hull，1MiB 粒度外舍；不得吞并窗外
占用/兄弟桥窗口，不得越 ceiling）。`ceiling = None` 一律拒绝扩窗
（fail-closed：EFI 描述符是已分配值不是容量，Z170-A 289M 教训；
CSMWrap 后-EBS 搬移在 `_CRS` 之外 = Win7-11 全灭 A5 的先例）。

### 执行层（舞步，在 SBR 后、XVE pair **前**）

顺序模板 GpuMMIOFix/barfix/Linux `pci_bridge_write_mmio_pref`：
**暂存**（GPU cmd/BAR1 lo-hi/桥 cmd/PF `0x24/0x26/0x28/0x2c`，双读稳定校验）
→ GPU cmd 清 MEM|BME →（扩窗：桥 cmd 清 MSE → **disable-first** 写窗
`0x2c←0` → `0x24` 低双字 → `0x28`/`0x2c` upper → 读回解码比对 → 桥 cmd 复原）
→ 写 BAR1（**先高后低**，低双字保留 type/flags nibble）→ 精确读回
→ GPU cmd 复原 → BAR0[0] PMC_BOOT_0 MMIO 见证 + 活体窗口 containment 复算。
每写先打原值（挂死留前态）；**任一步失败 = 逆序全量回滚并逐项读回验证，
回滚验证失败停机不进 Windows**（断电恢复，同会话不重试）。

舞步放在 pair 前的意义：pair 读到的已是新基址，floor 守卫自然通过，
**尺寸选择写永不制造越窗解码——连瞬态都没有**（旧管线"先选尺寸后
floor"的顺序在 pair 与交棒之间留了一个越窗解码态）。

### 配置面（三层门控，默认全关）

| 键 | 层 |
|---|---|
| `rebar_place` / `\tx-rebar-place.txt` | move 档：现有窗口内放置 |
| `rebar_expand`（ini-only） | 扩窗档：ceiling = EFI 描述符 ∩ High 置信 `_CRS`（保守欠扩） |
| `rebar_place_at = <hex>/<hex>`（ini-only） | 钉死 ceiling（只钉 `ssdiag --platform-window` 实测池）；隐含前两档 |

拒绝（无合法放置/多层链扩窗/几何不变）= **整臂零 XVE 写**，
`rebar_then_tx` 事务照常继续（与 Stage A enforce 同语义）。
D#324 边界不变：低基址/无窗口/无 ceiling 仍拒绝。

### 与明交棒/S4 的关系（bench 验证路线）

现状配方靠 **Windows 重仲裁**把 BAR 搬到高位（Z170-A：EFI 窗口 288M →
Windows 池 64G 交付 32G）——重仲裁窗口期即明交棒死点（旧管线下
rebar-gop 后 100% 挂在登录界面）。Stage B + 钉死 ceiling 把终态直接在
EFI 时放好（如 bench：`rebar_place_at = 0x2000000000/0x1000000000` +
`rebar = 15/9` → BAR1/窗口 = `[0x2000000000, 0x27ffffffff]`）；MS 实测
pci.sys "子设备放得下就信任现状、从不主动扩窗"——Windows 不再重仲裁，
明交棒与 S4 的"看似健康即跳过修复"路径拿到的是真正健康的状态。
bench 序列：暗交棒 32G 高位 → 明交棒（rebar-gop）→ S4 循环（三档已完成，
见下）；
#335 reporter 序列：`rebar = 9/7` 起步 → `10/9`/`11/9`（Move 档，
零桥写）。**这不是推荐默认路径**——正确层仍是 VBIOS/BIOS；
Stage B 是"窗口已存在/已实测"的现场实验臂。

### 台架实锤（2026-12-16，Z170-A + TU106，v2.2.4-place.5）

6 轮现场迭代（证据 [rebar-place-bench-1216](../evidence/rebar-place-bench-1216/README.md)）：
轮 1 planner v1 拒绝（无合法放置）→ 轮 2 跨 fn 拒绝 → 轮 3 兄弟 BAR
偏移写错、逆序回滚逐项读回 OK 零写终态 → 轮 4 SBR 洗掉兄弟 fn 配置
致 provenance 拒绝（修复=EDK2 `PciParseBar` 逻辑 walk）→ **轮 5 暗交棒
32G 成功**（扩窗 `[0x2000000000,0x28020fffff]`，BAR1→`0x2000000000`，
3 兄弟 BAR 同迁）→ **轮 6 明交棒 32G 成功**（同一枚二进制 + `rebar_gop`）。

- **明交棒配方**：`rebar_place_at` + `rebar_then_tx` + **`rebar_gop`**
  （`reconnect = on` 保留；单开 `reconnect = on` 在 `rebar_then_tx` 下是
  空转——rebar 臂先断开了固件 GOP 子句柄，tx claim 的
  `target_gop_seen=false` 让 tx 尾重建被守卫跳过）。
- **实锤**：在 UEFI 里配好正确的 BAR 基址/父口窗口后，Windows 直接
  采用（设备管理器 `2000000000-27FFFFFFFF`），不再触发重仲裁——
  本机有史以来第一个 32G 明交棒成功。
- 明交棒轮显示时序（owner 核对，一次成功）：亮屏 → 第一次灭（rebar
  活动 + 首个 native-GOP 重建）→ 瞬间亮屏 → 第二次灭（解锁事务 claim
  断连）→ 亮屏转圈进系统；`POST-GOP` 读回解锁完好（FEAT_PLM=`0xffffffff`、
  SS0/SS1、canary intact）。
- **S4 循环**：明交棒 32G 态连续两次 S4 休眠→恢复均正常（owner 确认；
  S4 恢复上电同样走 U 盘 loader 全量重放，两份 resume `loader.log` 已归档，
  每轮 Stage B 扩窗/放置 + pair + 解锁读回全绿）。此前 `(SS+rebar)` S4
  恢复硬挂死的几何差被消除——EFI 时硬件基址/窗口与 Windows/hiberfile
  PnP 态一致。按业主判读：本机 ReBAR 问题（#335 形状 + 明交棒 + S4 死格）
  **彻底解决**。

## 9. Stage C（研究，独立门控）

- **C0（最高性价比）**：诊断隐藏 BIOS 项 `Above 4GB MMIO BIOS assignment`
  （独立于 Above 4G Decoding）。D#324 已证开启后基址到 `0x6000000000`、
  `11/9` → Windows 32G。loader 只读检测/提示，不写 NVRAM。
- **C1（只读）**：解析 `_CRS`/MMIOH/RC 寄存器，判断窗口能否放宽
  （X58 式可配 vs X79 locked），输出可行性与补丁计划。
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

## 11. 验证状态（2026-12-10）

- host：`cargo xt` 全绿；`reswin` 34 项（含 `reswin::bridge` 的 64-bit 标志/冷
  启动窗口回归）、`txini` 20 项、`sim` 场景 12 项（含本文件引用的
  TU106/B550I/D#324/4090/碎片/tamper/低置信度）。
- EFI：`cargo efi` 默认产物经 `check_efi.py` 判 `read-only`；`cargo efi-tx`
  编译零错误。
- `ssdiag`：65 项单测绿；`--platform-window` 只在手动 flag 下运行，纯读。
- 实机：TU106 预检已在 `10/9` 冷启动跑过（默认 `log`；static
  `fits=false/NoAbove4G`，OS 计划被 EFI 可见范围压到 256 MiB
  `WindowTooSmall`——证明 `enforce` 无 EFI 侧依据）；32G Windows 态下
  `ssdiag --platform-window` 经修复后判 `fits=true / ceiling 32768 MiB`；证据
  `docs/evidence/tu106-rebar-10-9-dual-1210/`。
- QEMU/OVMF 负控：无 NVIDIA 设备 → 全日志 **0 条 `PLATFORM-` 行**、正常枚举并进入
  链载路径；证据 `docs/evidence/platform-window-qemu-smoke/`。
- Stage B 实机（2026-12-16）：Z170-A + TU106 6 轮台架、暗/明交棒 32G 均成功、
  连续两次 S4 休眠恢复 normal，证据 `docs/evidence/rebar-place-bench-1216/`；
  待做 #335 reporter 序列（`rebar = 9/7` 起）。

## 12. 证据索引

- `docs/evidence/tu106-pstraps-inos-probe/README.md` 轮十五/十六/十九
- `docs/evidence/d324-2080ti-22g/README.md`
- `docs/community-reports.md` #315、D#211
- `reference/gpu-unlock-bar1/docs/bar1-64g-report.md`
- `sim/tests/platform_window.rs`（12 场景）、`reswin/src/plan.rs` 单测
- `sim/tests/rebar_place.rs`（7 场景，Stage B journal/containment 不变量）、
  `reswin/src/plan.rs::plan_placement` 单测（#335/Z170-A/D#324/拒绝矩阵）
- `docs/evidence/rebar-place-ovmf-1216/`（Stage B OVMF 负控：无靶惰性 +
  ini 坏值拒跑；v2.2.4-place.1）
- `docs/evidence/rebar-place-bench-1216/`（Stage B Z170-A 台架 6 轮：
  4 拒绝/回滚 → 暗交棒 32G → 明交棒 32G 首次成功；v2.2.4-place.5）
- `docs/evidence/platform-window-qemu-smoke/`（QEMU/OVMF 负控）
