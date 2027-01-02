# ReBAR 三种激活路线：本质对比与 `auto` 回退设计（2027-01-02）

本文比较 `rebar_route` 的三条主机激活路线 `config` / `xve_pair` / `cya_cfg`，并给出
`rebar_route = auto` 与 `rebar_realloc = auto` 的回退语义设计。

> **状态**：`rebar_route = auto` 与 `rebar_realloc = auto` 已实现（2027-01-02，
> `txini` + `loader`）；显式路线/marker 行为不变，缺省仍为 `xve_pair`（旧盘兼容）。
> `config` 路线本身已在 2027-01-02 Z170-A + TU106 实机验证；auto 家族解析/回退链
> 经 `txini` 单测与 diag/tx 双构建检查，跨家族自动回退尚未逐项实机触发。

## 1. 三种方法是什么

| 路线 | 访问面 / transport | 实际写入的寄存器 | 前置复位/门控 | 本质 |
| --- | --- | --- | --- | --- |
| `xve_pair`（默认） | GPU BAR0 XVE MMIO 页（`0x88000` 起的镜像） | `0x88610`（`0x610` 的 XVE 镜像）写 advertise override：`bit11=1` + `bits[10:7]=advertise field`；`0x88bbc` 读 supported mask；`0x88bc0` 写 `bits[12:8]=select size_idx`（保留其他位） | **需要 SBR**：XVE 页是 reset-gated，claim 内先做纪律窗 SBR；Ampere/Ada 在 payload 打开 `XVE_PLM` 后写；Ada 必须延后到解锁解锁事务尾部 | 通过 **XVE MMIO 镜像**改 BAR1 广告上限与当前选择：`0x88610` 扩 advertised 顶档，`0x88bc0` 选当前 aperture；CYA/CFG 不写 |
| `config` | PCIe 扩展配置空间：优先 `PciIo` extended config，失败回退严格校验过的 ECAM | `0x610`（advertise override）、`0xbbc`（mask guard 读）、`0xbc0`（select）；语义与 `0x88610/0x88bbc/0x88bc0` 同族，但走 config 通道 | **不 SBR**、不碰 BAR0 XVE 页、不需要 payload/PLM 开门；当前代码限定 **Turing**；每步读回，失败逆序恢复 config 并读回验证 | 同一组 PCIe ReBAR 广告/选择寄存器走 **host config 路径**；绕过 reset-gated XVE 页，因此可在不能发 SBR 的平台（#558 MSI X299/Z690 类）工作；Stage B 仍负责先放置 BAR1 再写 select |
| `cya_cfg` | GPU BAR0 XVE MMIO 页 | **CYA `0x88724` 只读不写**（TU106 1f07 主机写无效，读回仍是 stock `0x08`）；写 CFG `0x88dcc`：`(stock & ~0xf) \| 0x80000000 \| selector`，selector 从右侧 advertise 推导（`top size_idx = advertise+6`，`selector = top-6 = advertise`，4-bit 1..15）；读 CAP `0x88bbc`；写 CTL `0x88bc0` select | **需要 SBR**（同 XVE 页）；Ada/40 系零写拒绝（默认载荷不开 CYA/CFG，且 Ada 主机 CYA/CFG 写被硬件忽略） | **CFG 激活路线**：不写 advertise override，改用 CFG enable+selector 改变 offered 顶档（CAP mask 由 `0x1c00` 扩到目标档），再用同一 CTL `0x88bc0` 选 aperture；“CYA/CFG”名字里的 CYA 实际是诱饵/只读寄存器 |

### 1.1 本质归纳

1. **所有路线最终都只做两件事**：改变 GPU 对外声明的 BAR1 最大可选档（CAP/mask），以及
   在 `0xbc0/0x88bc0` 里选当前 aperture size。它们**不分配系统窗口**；BAR1 基址/父桥窗口
   由 Stage B 放置事务和 Windows/固件枚举负责。
2. **两类广告机制**：
   - `advertise override`：`config` 的 `0x610` 与 `xve_pair` 的 `0x88610` 是同一个寄存器
     的两种访问面（config 空间 vs BAR0 XVE MMIO 镜像）；
   - `CFG selector`：`cya_cfg` 的 `0x88dcc` 通过 CFG enable+selector 扩 CAP mask，不写
     `0x610/0x88610`。
3. **真正的路线差异是“写入口 + 复位策略”**，不是最终寄存器效果：
   - `config`：host config 可写 → 无需 SBR（Turing 已验证；#558 第三方 scorpions-rebar
     在 MSI X299 的 2080 Ti 上走同一 config 空间 `0x610/0xbc0` 成功是旁证）；
   - `xve_pair` / `cya_cfg`：必须经 XVE 页 → 必须 SBR 唤醒 reset-gated 页，且 Ada 上
     还要等 payload 打开 `XVE_PLM`/`XVE_ED0_PLM` 后才能写。
4. **共同判据**：写后读回、CAP mask 包含目标档、CTL 回读等于目标、post-pair base marker
   复验（`config` 跳过 BAR0[0] 探针）；任何恢复读回不符即停机，不链载。ReBAR 与解锁均为
   **每 boot 重放的易失状态**，不改 VBIOS/SPI。

### 1.3 家族边界（2027-01-02）

ReBAR 引擎只对 **Turing / Ampere / Ada**（`tu10x`/`tu11x`/`ga102`/`ad102`）开放。Pascal（GP10x）没有 PCIe Resizable BAR capability（cap ID `0x15`），也不存在 Turing 的 XVE/CFG ReBAR 寄存器面；Volta / Maxwell 与未知设备 ID 同理。loader 在 `tx_one_card` 进入写臂前用 `RebarRoute::family_supported()` 做零写家族门控：`read` / `scan` / `pair` / `auto` 全臂（含 `rebar_force`）在 claim/SBR 与任何 config/MMIO 访问前拒绝，日志为 `REBAR: REFUSED before write - ... has no ReBAR-capable asset family ...`。`rebar_then_tx = true` 时只跳过 ReBAR arm，后续正常 TX 家族检查仍会执行。

### 1.2 另外两个特殊值（不在三路线对比主表内）

- `ecam`（legacy）：旧 ECAM-direct pair，写的是 config `0x610/0xbbc/0xbc0` 同族寄存器，
  但走旧 ECAM 实现且**保留内置 SBR**；仅为旧 U 盘/marker 兼容保留，不应进入 auto 阶梯。
- `sec2_cfg`（Ada 占位）：当前构建**零写拒绝**；计划由钉 SHA-256 的 falcgen `--gate bar1`
  SEC2 payload 写 Ada CYA/CFG（`CYA=0x30` / `CFG=0x8000000a`），不是主机 config 路线。

## 2. `rebar_route = auto` 回退设计（已实现）

### 2.1 候选顺序与家族过滤

已新增 INI-only 值 `auto`（不新增 marker；显式值保持原样，缺省仍是
`xve_pair` 兼容旧盘）：

```text
rebar_route = auto
  Turing (tu10x/tu11x):      config -> xve_pair -> cya_cfg
  Ampere (ga10x):            xve_pair -> cya_cfg      (config 当前仅 Turing，跳过)
  Ada (ad10x default payload): xve_pair only          (config 未验证；cya_cfg host 写被忽略)
  legacy ecam / sec2_cfg:    never auto-selected (显式 hint 才用)
```

补充约束：

- **Ampere `rebar_cap` 存在时**：自动路线只能是 `xve_pair`（现有 POST-FLR 顺序要求
  `xve_pair + rebar_then_tx`），auto 固定选 `xve_pair`，失败不降到 `cya_cfg`。
- **Ada**：`xve_pair` 仍走现有 post-unlock 延后路径；auto 不尝试 `config`/`cya_cfg` 写，
  避免未验证写入/已知被忽略的 CYA/CFG 写；`sec2_cfg` 待 payload 接入后再作为显式候选。
- **未知家族**（`asset_family` 无映射）：auto 只保留 `xve_pair`（历史默认行为），不猜测
  `config`/`cya_cfg`。
- **`rebar_force`**：保持诊断语义，选第一个只读可用的候选路线，写后不做任何回退。
- **`rebar = read/scan`**：只读探针行为不变，不因 `rebar_route = auto` 额外写。

### 2.2 回退的安全边界（核心约束）

自动回退不能把“写失败后的未知硬件状态”带入下一条路线；遵守宪法 #1/#2：

1. **claim 前只读筛选**
   - `config` 候选必须先通过只读探测：`ConfigAccess::open(pci)` 成功，且能读到
     `0x14/0x18/0x610/0xbbc/0xbc0` 且值合理（`0xbbc` 非全 0/全 1 等）；探测失败 = 零写
     跳过，直接选下一候选。
   - 这一步决定 `requires_sbr`（config=false，XVE/cya=true），必须在 claim/SBR 之前固定，
     因为 config 与 XVE 路线的复位策略不同。
2. **同一复位域内的回退（`xve_pair -> cya_cfg`）**
   - 只允许在 `run_arm` 已保存的**同一 Stage B 放置事务**内、已有 SBR 之后，于 pair
     回调里回退；不重复 SBR、不重做 Stage B 放置。
   - 仅当上一路线返回**可恢复且已读回验证恢复**的失败（写前拒绝，或
     `restore_*_or_halt` 已验证 baseline 恢复）才尝试下一路线；恢复读回不符的路径会直接
     `halt_unrecoverable`，绝无回退。
   - 最多各尝试一次；两条都失败时按现有 `RolledBack/Err` 交棒路径处理。
3. **跨复位策略的回退（`config -> xve_pair`）**
   - 只在 claim/SBR 之前、`config` 只读探测失败时回退到 XVE 路线（零写跳过，正常进入
     claim+SBR+Stage B）。
   - 一旦 `config` 探测通过并被选定，复位策略固定为不 SBR；此后 `config` 的运行时拒绝
     （包括写前拒绝或写后恢复并读回验证）按既有恢复/回滚/交棒路径结束，**不在同一 boot
     再发起 SBR/Stage B/新路线重试**，避免在已 claim/已放置的设备上切换复位域。若恢复
     验证失败则按既有规则停机不链载。
4. **放置拒绝不换路线**：Stage B 几何/窗口拒绝是布局问题，与 activation 路线无关，直接
   零写拒绝，不触发路线回退。
5. **日志**：claim 前输出
   `REBAR-ROUTE-AUTO: requested auto - family ... candidates ...`、
   `REBAR-ROUTE-AUTO: config read-only probe OK/refused ...` 与
   `REBAR-ROUTE-AUTO: selected ... (same-reset fallback chain ...)`；路线回退时输出
   `REBAR-ROUTE-AUTO: <from> failed (<err>) with baseline restored/verified - trying same-reset fallback <next>`；
   最终 verdict 仍是实际成功路线的读回记录（成功发生回退时记录 effective route）。

### 2.3 在代码中落地的切入点（已实现）

- `txini`：`RebarRoute::Auto`、解析/冲突测试、`auto_candidates` 与纯函数 `auto_plan`
  家族表（含 config probe 门控与回退切片）；`requires_sbr`/Ada predicate 按**解析后的
  具体路线**调用，auto 不会直接进入单人路线函数。
- `loader/src/main.rs`：claim 前调用 `resolve_rebar_route_auto`（内部调用
  `probe_rebar_config_route` + `auto_plan`）得到具体路线 + 同复位域回退链；SBR/Stage B
  按具体路线 `requires_sbr` 调度；`rebar_force` 只强制选中路线，写后不回退；Stage B
  几何拒绝发生在 pair 回调之前，不触发路线回退。
- `loader/src/tx.rs`：`probe_rebar_config_route` 只读探测；`run_rebar_route_chain` 在
  同一 pair 回调/同一 SBR 与 Stage B 已保存事务内执行同复位域回退（`xve_pair →
  cya_cfg`），仅在上一条路线返回且其 `restore_*_or_halt` 已验证 baseline 恢复后推进；
  恢复验证失败直接停机，没有回退；config 路线不带回退；`run_rebar_with_route` 拒绝
  未解析的 `Auto`（零写 `EINVAL`）。
- `loader/src/rebar_place.rs`：`RebarRealloc::Auto` 记录模式，正常 `best-effort` 规划
  成功时输出无需 reclaim，规划无解时在同一只读规划阶段升级到 sibling-shrink 再规划。
- 测试：`txini` 单测覆盖 auto 解析、家族候选表、`auto_plan`（probe 成功/失败、Ampere
  cap 过滤、Ada/未知家族）、realloc auto 的 `allows_expand`/`reclaims_siblings`；
  diag/tx 双 EFI 构建通过。

## 3. `rebar_realloc = auto` 回退设计（已实现）

现有档位：

| 值 | 行为 |
| --- | --- |
| `shift-only` | 仅 InPlace/Move（零桥写，ceiling 禁用；与 `rebar_place_at` 冲突） |
| `best-effort` | 单一只读规划梯：InPlace → Move → Expand（父根口 PF 窗口，GCD/`_CRS` ceiling） |
| `best-effort-with-reclaim` | 在 `best-effort` 全部梯子都无法放置时，回收非目标链 sibling root port 的 PF 窗口后重新规划 |

已新增：

```text
rebar_realloc = auto
  = best-effort (InPlace -> Move -> Expand)
    -> 若无合法放置（零写拒绝），自动升级到 best-effort-with-reclaim
       (sibling root-port shrink + 同一 Stage B 事务内重新规划)
```

- 已实现为 `RebarRealloc::Auto`：`allows_expand()=true`、`reclaims_siblings()=true`；
  先跑与 `best-effort` 完全相同的只读规划（InPlace → Move → Expand，含 GCD free-MMIO
  → validated `_CRS`/legacy ceiling 回退）；仅当 `placement.is_none()`（尚未写任何
  寄存器）时在同一规划阶段进入 reclaim 候选计算，日志明确输出
  `REBAR-PLACE: AUTO ladder - ... escalating to best-effort-with-reclaim ...`。
- `auto` 不包含 `shift-only`；**`shift-only` 仅作为 legacy/manual 档保留**（需要严格禁止
  桥窗口写的老配置继续显式使用，`allows_expand=false`、`reclaims_siblings=false`）。
- `best-effort-with-reclaim` 保持显式值，语义等同于 auto 的最终阶梯（便于锁定实验条件/
  证据复现）；`auto` 只是默认按“最小侵入优先、必要时才 reclaim”顺序自动选择。
- 回退发生在 **Stage B 的只读规划阶段**：`best-effort` 无解时尚未写任何寄存器，升级到
  reclaim 并重新规划是安全的；一旦进入写舞步，任何失败仍走现有全量读回验证回滚/停机，
  **不在同一次引导内重试另一个档位**。
- PR #602（2027-01-02 合入）：GCD-backed `Expand` 若会迁移 sibling BAR，规划阶段先在
  GCD free-MMIO 覆盖新增段、evaluated `_CRS` 覆盖候选窗、对齐、无占用冲突、单级链等
  全部校验通过时尝试 `reswin::plan::plan_preserve_downward`（`PRESERVE-SELECT`，向低地址
  扩窗并保留所有 sibling BAR 地址，解决 B450 xHCI BAR0 被迁移后固件缓存失效问题）。
  该偏好对 `best-effort` / `best-effort-with-reclaim` / `auto` 均生效；若 reclaim 已选中
  缩窗方案则不再替换（`reclaim_specs.is_empty()`），避免与 reclaim 保存的桥事务冲突。
- 与 `rebar_place_at` 的交互保持不变：pin 作为 ceiling，auto 允许 Expand/Reclaim；
  `shift-only` 仍与 pin 冲突。无 `rebar_realloc` 键仍等于“不做 Stage B（仅 pair）”，
  不改变旧默认，避免自动打开桥窗口写权限。
- `rebar = auto`（尺寸档）不在此次回退范围内：它已经按 usable FB 选最小 2 的幂档，
  失败仍不静默降档/不猜 SKU。

## 4. 4090 48G 上 `config` 路线有用吗？

**结论：目前对 4090 48G（AD102 `2684`，46068 MiB）基本没用，且不应进 `auto` 的
Ada 候选。**

- 4090 48G 的 stock PCIe ReBAR capability 已经存在（issue #370 现场日志：
  `cap 0x000ffc00`，最大 `size_idx 15` = 32 GiB；OS 侧可直接启用 32 GiB BAR1）。
  `config` 路线的 `0xbc0` 选择只能在该 capability 广告范围内选，不能把 32 GiB 扩成
  64 GiB。
- 48 GB 显存要选 `16/10` = 64 GiB（`size_idx 16`），需要把 CAP mask 多开 bit20
  （`0x001ffc00`）。Ada 上已验证的扩容入口是 **CFG `0x88dcc` 经 PLM/SEC2 payload**
  （gpu-unlock-bar1：`CYA=0x30`、`CFG=0x8000000a`），不是主机 config-space `0x610`
  写；host CYA/CFG 写在 Ada 上被硬件忽略（八卡实证）。
- `config` 的 `0x610` advertise override 只在 Turing 上验证过，当前代码也对非 Turing
  家族零写拒绝。把它扩展到 Ada 没有硅片依据，且即使 `0xbc0` 能写也只能停在 32 GiB，
  相对 OS 原生 ReBAR 没有新增收益。
- 因此 Ada 的 auto 路线应跳过 `config`，使用现有 `xve_pair`（解锁后 post-FLR 延后写），
  等 `sec2_cfg` 的 falcgen `--gate bar1` payload 接入并过门控后，再作为显式 64G 路线。

## 5. 证据与相关文档

- 三路线实现：`loader/src/tx.rs`（`run_rebar_mmio` / `run_rebar_cya_cfg` /
  `run_rebar_config` / `run_rebar_ecam`）、`loader/src/config_access*.rs`、
  `loader/src/main.rs`、`loader/src/rebar_place.rs`。
- 2027-01-02 Z170-A + TU106 config 路线 + S4 休眠记录：
  [evidence/tu106-config-route-s4-0102/README.md](evidence/tu106-config-route-s4-0102/README.md)。
- S3 唤醒恢复表（实验性 `acpi_wake = auto`，只恢复 ReBAR 配置对）：
  [acpi-wake.md](acpi-wake.md)；
- 配置键全集：[tx-ini.md](tx-ini.md) / [tx-ini.en.md](tx-ini.en.md)；
  Stage B 算法：[platform-window-preflight.md](platform-window-preflight.md) §8；
  #558 的 SBR 死锁与 config 路线旁证：
  [evidence/issue558-1e07-1e04-2080ti-dual-0101/README.md](evidence/issue558-1e07-1e04-2080ti-dual-0101/README.md)。
