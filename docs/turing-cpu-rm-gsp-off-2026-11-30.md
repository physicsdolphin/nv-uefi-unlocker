# Turing 无 GSP（CPU-RM）交棒考察——Cyridd/cmpunlocker 路径与我们的差距（2026-11-30）

> 对象：`reference/cmpunlocker`（HEAD `09a07a0`，2026-11-29；`/reference/` 已 gitignore，不入库）
> 关联：[faq.md#turing](faq.md#turing) · [gate-inventory.md](gate-inventory.md) §3 行7 · [evidence/tu106-1f07/pivot-attempts](evidence/tu106-1f07/pivot-attempts/README.md)
> 约束：正文为考察与方案评估（写作时未含写入）；**§9 为同日后续实机轮（attempt7/8）的定谳附注**，small-WPR 已落为 loader 的 Turing 默认。

## 0. 一句话结论

Cyridd 在 **TU106 CMP 40HX（8 GiB，`10de:1f0b`）** 上证明：Turing 可以**完全不跑 GSP-RM**，由 Windows/Linux 驱动的 **CPU-RM（legacy）** 路径接管解锁态。关键不是“绕过驱动检查”，而是把预驱动事务的**临时 Booter WPR 堆**从 88/105 MiB 缩到 **960 KiB（Windows）/1 MiB（Linux）**，把 WPR 起址从 `0x1f8xxxxxx` 抬到 **`0x1fe000000`**，使原厂 CPU-RM ACR 的代码落点（其 Linux 实测 `0x1fdf97000`）留在 WPR 之外；同时载荷在 SEC2 内把 FEAT PLM 回锁到 stock `0xffffff8f`、锁存 SS0/SS1、拆掉 WPR2，交棒前**不做 FLR**。

我们手上已有的组合恰好是“**大 WPR + cmp50 stock-relock 载荷**”：寄存器终态已经与 Cyridd 的接受形一致（PLM `0xffffff8f`、SS 锁存、WPR2 down、无 FLR），但 WPR 起址仍在 `0x1f77–0x1f95xxxxx`，覆盖原生 ACR 落点。**唯一没试过的变量是小 WPR 几何**。因此“Turing 必须 GSP”应从机制必然降级为“**我们当前几何下的经验结论**”，值得一次门控实验；但显示输出、电源管理与驱动 SKU 策略在 40HX 上未被覆盖，不能直接当成 2070 的既成事实。

## 1. 驱动侧：GSP-RM 与 CPU-RM 的切换

| 项 | GSP-RM | CPU-RM（legacy） |
|---|---|---|
| RM 运行位置 | GPU 内的 GSP 固件（RISC-V） | 主机 CPU 上的驱动代码 |
| 初始化链 | FWSEC → WPR2 → 签名 Booter → GSP-RM | ACR（SEC2）加载 FECS/GPCCS/PMU 微码 → 主机 RM |
| Windows 开关 | `EnableGpuFirmware=1` | `EnableGpuFirmware=0` |
| Linux 开关 | `NVreg_EnableGpuFirmware=1` | `NVreg_EnableGpuFirmware=0` |
| Turing 支持 | 有 | 有（GSP 出现前的原厂路径） |

Windows 的键在显示适配器类键下，按实例生效：

```text
HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\<NNNN>
    EnableGpuFirmware = DWORD 0|1     ; 0=CPU-RM, 1=GSP-RM, 缺省=驱动默认
```

- 改动在驱动初始化时读取，**必须重启**；睡眠恢复不会重新初始化。
- Cyridd 的安装器按 `Enum\PCI\VEN_10DE&DEV_1F0B\*\Driver` 反查类键，避免多卡机改错适配器（`windows/tools/40hxcore/gsp.go`）。我们已有等价的 `enable-turing-unlock.ps1`，只是方向相反（写 1）。
- NVIDIA 开源内核模块的注册表语义（`nv-firmware-registry.h:55`）：默认值 `0x12` = `MODE_DEFAULT(2) | POLICY_ALLOW_FALLBACK(0x10)`；策略位还包含 `POLICY_DEFAULT_ON_WS_SERVER(0x20)`。也就是说“缺省”不是硬编码的 0 或 1，驱动可按 SKU 策略决定；显式 0 才是“要求 CPU-RM”。
- 多卡机注意：`nv-reg.h:792` 明确说全局设置时驱动可能为“统一固件模式”而拒绝个别 GPU。单 NVIDIA 卡（我们的 2070 台架）没有这个冲突。

**Turing 的特殊性**：它是最后一代表“CPU-RM 仍是完整原厂路径”的芯片族。Ampere 及以后 CPU-RM 逐步退场，Turing 的 legacy 路径在 6xx 驱动里仍然存在——Cyridd 的 Windows 617.14 能走到 ACR 等待 SEC2 HALTED 就是证据。

## 2. Cyridd 的失败链与修复（Windows CPU-RM 历史）

`reference/cmpunlocker/docs/research/WINDOWS_CPU_RM_HISTORY.md` 的对照表是这条路径最干净的实验记录：

| 对照 | 观察 | 含义 |
|---|---|---|
| Stock，无解锁 EFI，GSP OFF | 原厂驱动正常 | **CPU-RM 本身在这张卡上受支持** |
| FULL + GSP ON | 解锁保留 | 载荷能在 GSP 路径下恢复 selector |
| Windows 前做最终 FLR | Code 43 消失；解锁丢失 | FLR 能清掉 ACR 故障态，但也会清 SS |
| 只到 FWSEC / BOOT_LOAD 切点，GSP OFF | 驱动正常 | 故障发生在 **Booter 执行之后** |
| BOOTRUN FULL/ZERO，GSP OFF，旧堆 | 都 Code 43 | 非零 selector 不是故障必要条件 |
| 独立 PLM/reset-nibble/WPR2 清理 | 仍失败 | 可见寄存器态的修补不够 |
| FWSEC-SB restore，FULL/ZERO | FWSEC 完成，仍 Code 43 | 签名/SB 恢复不够 |
| ACR disabled，GSP OFF（含无解锁 EFI） | PMU halt timeout / Code 43 | 关 ACR 不是绕过办法 |

故障签名：Windows ACR 等待 SEC2 `CPUCTL.HALTED` 约 **60 秒**，总初始化约 62 秒，NvLog 对应外层 `NV_STATUS=0x65`。后期寄存器 dump 是失败清理后的状态，不能当作初始故障快照。

**修复**（`docs/research/CPU_RM_SMALL_WPR.md`）：

1. 临时 Booter WPR 堆缩到 **960 KiB（Windows）/1 MiB（Linux）**；
2. WPR 起址移到 **`0x1fe000000`**，让原厂 CPU-RM ACR 的代码落点 `0x1fdf97000` 落在 WPR 之外；
3. 让原生 Booter 完成（HALT、mailbox 0、WPR2 拆除、stock FEAT PLM `0xffffff8f`）；
4. 交棒前**不做 FLR、不做额外 SEC2/GSP 清理**。

几何对照（8 GiB TU106）：

| 放置 | Linux 原始 | Linux 工作 | Windows 工作 |
|---|---:|---:|---:|
| Heap 请求 | 88 MiB | 1 MiB | 960 KiB (`0xf0000`) |
| WPR start | `0x1f8900000` | `0x1fe000000` | `0x1fe000000` |
| Heap start | `0x1f8a00000` | `0x1fe100000` | `0x1fe100000` |
| GSP image start | `0x1fe200000` | `0x1fe200000` | `0x1fe1f0000` |
| 非 WPR heap start | `0x1f8800000` | `0x1fdf00000` | `0x1fdf00000` |
| WPR end | `0x1fff00000` | `0x1fff00000` | `0x1fff00000` |

关键数字：原厂 ACR 代码 PA **`0x1fdf97000`** 位于新 WPR start `0x1fe000000` 之下、非 WPR heap `0x1fdf00000` 之内。报告明确说“hidden protection state and its precise lifetime remain unresolved”——这是一个**经验放置规则**，不是已解释清楚的硬件机制。

**证据强度**：

- Linux 专有 610.43.03、615.78.08、620.70.06 三版 CPU-RM 均初始化成功；615 上 FP16 WMMA 1.0440→66.1629 TFLOPS、INT8 2.0724→131.0379 TOPS；163,840 个 WMMA 输出最大误差 0；五轮内核日志无新 Xid/RmInitAdapter/NVRM/IOMMU 故障。
- Windows ZERO/FULL 960 KiB EFI 均初始化成功，FULL 保留解锁；安装器的 GSP-OFF 升级（1→0）已复现。**成功那批 Windows 的精确驱动版本未记录**；早期失败对照是 617.14。
- 2026-11-26 的 GSP-ON 对照（Linux `NVreg_EnableGpuFirmware=1`、Windows Rust EFI `EnableGpuFirmware=1`）也保留了解锁，说明两条路径都能接受；GSP-ON 不是“解锁生效”的必要条件。
- 报告自限：只验证一块 40HX、8 GiB、未验证长时间稳定性/复位恢复/睡眠恢复；ReBAR 只在原生完成后尝试。

## 3. 与我们的 Turing 证据逐项对照

### 3.1 我们已有的“接受形”

2026-11-30 的 TU106 台架 pivot attempt 5/6（`docs/evidence/tu106-1f07/pivot-attempts/`）用 `falcgen --gate pivot`（旧名 `cmp50`）的 CMP50 stockflow 架构，在 RTX 2070 上得到：

```text
POST-BOOT: FEAT_PLM=0xffffff8f SS0=0x88888888 SS1=0x8
POST-BOOT: FACTORY FEAT_READOUT_1=0x00000000
POST-BOOT: SEC2 MAILBOX0=0x00000000 WPR2_HI=0x0
HANDOFF-OUT: tu10x: plm=0xffffff8f ss0=0x88888888 ss1=0x00000008 readout=0x00000000
```

即：**PLM 回锁 stock、SS 锁存、WPR2 拆除、mailbox 0、无 FLR**。这与 Cyridd 的 FULL 终态逐项一致。Windows 侧 `plm-survey-post-cmp50.txt` 也确认驱动接受后 `0x409650=0xffffff8f`、`0x8e1b0=0xffffffff`（XP3G PLM0 全开是 stock 流程常规残留，attempt 6 的 stock 差分已定谳）。

注意：cmp50 是 falcgen 的**实验候选**，尚未集成进 `loader/` 默认资产；attempt 5 的 Windows 接受记录没有单独声明 GSP-OFF（按台架默认应为 GSP-ON，复现时需确认），不代表 legacy 也接受。

### 3.2 我们的 WPR 几何 = Cyridd 的“旧大堆”（§9 后已被 small-WPR 默认取代）

RTX 2070 实机日志（`docs/evidence/m3-tu106/attempt13-...log`）：

```text
layout: fb=0x200000000 vga=0x1fff00000 frts=0x1ffe00000
        wpr=[0x1f8800000,0x1fff00000]
WprMeta tu10x driver-exact heap: off=0x1f7800000 size=0x6900000 wpr_start=0x1f7700000
```

attempt 5（cmp50）的布局是另一版镜像尺寸，但同形：

```text
layout: wpr=[0x1f9500000,0x1fff00000]
WprMeta: off=0x1f8500000 size=0x6900000 wpr_start=0x1f8400000
```

两版的 WPR 起址都在 `0x1f77–0x1f95xxxxx`，远低于 `0x1fdf97000`，**原生 ACR 落点都在 WPR 内**。这与 Cyridd 的 Linux 原始 88 MiB 布局（`0x1f8900000`）是同一类。**本节是 small-WPR 落地前的历史状态**：当前 `loader/src/tx_booter.rs:345-392` 与 `tx_fwsec.rs:579-596` 均已有 small-heap 分支，`config.rs:461-469` 的 `small_wpr_effective(turing)=true` 让 small-WPR 成为 Turing 默认，`\tx-big-wpr.txt` 回退大堆（§9）。

### 3.3 我们的 legacy 矩阵缺的正是小堆这一格

`docs/gate-inventory.md` §7 已记录（TU106 台架）：

| 交棒形态 | legacy（GSP OFF） | GSP-RM |
|---|---|---|
| 门开（PLM `0xffffffff`） | Code 43（两代载荷一致） | 接受 |
| 回锁门关（写值 `0xffffff8f`，读回 `0xffffffef` 为硅 sticky） | TDR 风暴洗回厂 | 接受 |

结论是“`EnableGpuFirmware=1` = Turing 全族 GSP 硬前置”。但这个矩阵的**WPR 几何是固定的（大堆）**。Cyridd 的 40HX 矩阵在**小堆**下得到的是“legacy 接受回锁形”。两者并不矛盾，而是同一张 2×2 表缺了一格：

| | 大 WPR | 小 WPR |
|---|---|---|
| 门开 | 我们：Code 43 | **我们（attempt8）：接受**（TU106 2070，legacy 621.01，不关门链） |
| 回锁 | 我们：TDR 风暴 | **Cyridd：接受** |

所以“legacy 拒绝”不是 Turing 的固有属性，而是**大 WPR 下的经验现象**（§9 实测定谳）。这也是 `tools/falcgen/src/main.rs:904` 把“TU11x legacy-driver lane”称为 open discriminator 的原因：TU11x 在 GSP-RM 下开门/回锁都拒（#246/#280），legacy 是尚未排除的另一条轴。

### 3.4 为什么小堆能改变 legacy 的接受度（机制假设）

Cyridd 的报告把原因定位在“旧 WPR 覆盖了原厂 CPU-RM ACR 的代码放置”，但没有解释隐藏保护状态的生命周期。可检验的表述是：

> 预驱动事务期间被 WPR 覆盖的物理区间，在 WPR2 拆除后仍可能留下驱动 ACR 不期望的放置/保护残留；把 WPR 起址抬到 ACR 代码落点之上，legacy ACR 就能完成。

这是**经验规则**，不是已证机制。对我们的意义：不要试图用“清 PLM/清 WPR2/加 MMU invalidate”修补——Cyridd 的这些对照都失败了；**放置是主变量**。

## 4. 对 RTX 2070 的可移植性评估

### 4.1 相同点（支持移植）

| 项 | RTX 2070 | CMP 40HX |
|---|---|---|
| die | TU106 | TU106 |
| FB | 8 GiB | 8 GiB |
| FEAT 块 | `0x409650/0x409664/0x40966c/0x409668` | 同 |
| FWSEC/Booter 族 | TU10x，610.43.03 资产 | TU10x，610.43.03 资产 |
| WPR 旧几何 | `0x1f8800000` 起 | `0x1f8900000` 起 |
| 原生 ACR 落点先验 | 未测；同 die/同 FB 先验 `0x1fdf97000` | Linux 实测 `0x1fdf97000` |
| 我们的终态载荷 | cmp50：PLM `0xffffff8f` + SS 锁存 + WPR2 down | FULL：同形 |

40HX 是 34 SM、2070 是 36 SM，但 boot/ACR 路径与 SM 数无关；device ID/VBIOS 差异由我们的 per-card 身份门和 die-keyed 资产管线处理。

### 4.2 不同点 / 未知（决定风险）

| 项 | 状态 | 影响 |
|---|---|---|
| **显示输出** | 40HX 无显示口；2070 有 | CPU-RM 必须初始化显示引擎。legacy 本是 Turing 显示卡的原厂路径，但“我们的 GOP 断连 + 事务后交棒”没有在显示卡上验证过；这是最大未知 |
| **电源管理** | Linux CPU-RM 关闭后动态电源管理失效（空闲 P0/高待机功耗，FAQ #relock 一节） | Windows 可能同样失去部分 DPM；桌面卡可接受，但需实测待机功耗/温度 |
| **驱动 SKU 策略** | 40HX 是 CMP；2070 是 GeForce | `EnableGpuFirmware=0` 是否被 GeForce INF/策略无条件尊重，需在目标驱动版本上实测；单卡机冲突概率低 |
| **Windows 驱动版本** | Cyridd 成功批次未记录；失败对照 617.14 | 我们支持的 580/610/615/620 各版需逐一确认 CPU-RM 路径仍在 |
| **Booter 构建** | 我们的 TU10x booter 与 Cyridd 的 TU102 booter 不同构建（attempt 5 注记：字节 57% 不同，gadget 流一致） | 小堆元数据是否被我们的 booter 接受，必须先 sim/实机验证 |
| **WPR 元数据校验** | 我们的 `tx_booter.rs` 注释说 booter 会校验 heap 几何 | Cyridd 的 960 KiB 能被同族 booter 接受；我们的构建需单独验证，不能假定 |
| **PLM 读回 sticky** | 我们板子回锁读回可能是 `0xffffffef` | Cyridd 的接受形读回 `0xffffff8f`；sticky 位是否影响 legacy 接受度未知，需以写值为准并记录读回 |

### 4.3 一个重要的产品含义

如果小堆 + CPU-RM 在 2070 上成立，Turing 的 EFI 事务可以不再依赖 GSP 固件内容：Cyridd 的 Windows EFI 用 `0x1bfadc8` 字节的 **dummy image**（真实 GSP 镜像同尺寸）就能完成 WPR 几何，CPU-RM 由驱动自己跑。这会简化 Turing 资产链（仍需 FWSEC/Booter 签名资产），并去掉“先开 GSP、重启”的安装前置。但这是**收益**，不是本轮实验的前提；GSP-ON 仍是默认路径，直到小堆在 2070 上全绿。

## 5. 建议的实验阶梯（门控）

> 以下任何带 EFI 写入的步骤都属于 M3/M4 写操作，进入前必须向用户复述判据/风险并取得显式确认；一次实验一次记录；STOP/异常后同会话不重试；读回是唯一判据。

### Step 0（零写负控）：2070 stock + GSP OFF

- 在 Windows 目标机把 `EnableGpuFirmware=0` 写到 2070 的显示类键，重启，**不插解锁 U 盘**。
- 验收：设备管理器无 Code 43；`nvidia-smi -q` 显示 GSP Firmware `N/A`；显示正常；一个 CUDA/clpeak 小负载通过。
- 作用：确认“这张 2070 + 这个驱动版本”的 CPU-RM 本身可用。若这一步就失败，整条路不走。
- 回滚：把值改回 1（或删除），重启。

### Step 1（小堆 + ZERO 载荷，placement 对照）——**已由 §9 取代：small-WPR 已落为 Turing 默认，ZERO 隔离轮未跑**

- ~~在 `loader/` 增加一个显式的 **small-WPR profile**（建议 marker/INI 开关，不改变默认）~~ → **已落地（§9）**：small-WPR 是 Turing 默认（`config.rs:461-469` `small_wpr_effective(turing)=true`；`\tx-big-wpr.txt` / `wpr = big` 显式回退大堆），`tx_booter.rs:345-392` 与 `tx_fwsec.rs:579-596` 已有 small-heap 分支。以下为原设计（历史记录）：
  - Windows：heap request `0xf0000`，`heap_off = (gsp_offset - 0xf0000) & !0xfffff`，`wpr_start = heap_off - 0x100000`，`nonwpr_start = wpr_start - 0x100000`；
  - 目标：8 GiB 下 `wpr_start = 0x1fe000000`，`nonwpr_start = 0x1fdf00000`；
  - `tx_fwsec::layout_from_registers` 与 `tx_booter::wpr_meta_pack` 必须用同一组参数，不能一边 88/105 MiB、一边小堆；
  - sim 先跑：`sim/src/layout.rs` 的 `heap_request` 已参数化，补 960 KiB/1 MiB 用例与 WPR 边界断言；booter 元数据字段一致性用现有单测覆盖。
- 载荷用 **ZERO** 变体：保留 PLM 回锁 + WPR2 down、不让 SS 落（cmp50 的 SS0 在固定窗口里，需要一个小的 synth 变体；若不想改生成器，可先用 stock V67 开门形做 placement 对照，但要承认 PLM 形态是第二变量）。目的是把“放置”从“selector 写入”分离出来。
- 验收：Windows 启动无 Code 43；`nvidia-smi -q` GSP `N/A`；ssdiag 读回 PLM stock、SS 仍锁定；无 TDR/Xid。
- 若 ZERO 仍 Code 43：放置假设不成立或我们的 ACR 落点不在 `0x1fdf97000`，停止，回到只读测量，不要连续试。

### Step 2（小堆 + FULL cmp50 载荷）

- 用 `falcgen synth --family tu102 --gate pivot`（旧名 `cmp50`）的 TU106 实机验证产物（attempt 5 的 `0x9ea14179` 形），或 `--gate pivot --writes` 参数化生成同形链；确认终态 PLM `0xffffff8f`、SS0 `0x88888888`、SS1 `0x8`、WPR2 down、mailbox 0、无 FLR。
- Windows 保持 `EnableGpuFirmware=0`；启动后验收：
  - 设备无 Code 43；显示正常；`nvidia-smi -q` GSP `N/A`；
  - ssdiag：`0x409650=0xffffff8f`、`0x409664=0x88888888`、`0x40966c=0x8`、`READOUT=0`；
  - 同引导 compute A/B（FP16 WMMA / INT8），与 GSP-ON 的已知值对照；
  - 无 TDR/Xid/AER/RmInitAdapter；记录待机功耗与温度。
- 若 Step 1 绿、Step 2 红：说明放置够了但 legacy 对 SS 锁存形仍有额外要求；下一步再分离 PLM/SS 顺序，不要盲试。

### Step 3（可选）：TU11x legacy 判别

- 若 2070 小堆路径成立，用同一 small-WPR + cmp50 relock 形去打 TU116（#246/#280 的 21c4/1f83）。这是 falcgen 注记里的“legacy-driver lane open discriminator”：GSP-RM 对开门/回锁都拒，legacy 是最后一条未排除的轴。
- TU11x 的 booter 几何/gadget 与 TU102 不同，cmp50 是 tu102-only；需要先做 TU11x 的帧预算/文法审计，不能直接改 family 字符串。

## 6. 风险与边界

1. **显示初始化**：40HX 无显示口，CPU-RM 的显示路径未被 Cyridd 覆盖。2070 上必须把“显示正常”作为硬验收项；黑屏/冻结按现有回滚手册处理。
2. **电源管理**：legacy 可能失去动态 DPM，空闲功耗上升；桌面卡可接受，但要在报告中记录，不要把它当成“无副作用”。
3. **驱动策略**：`EnableGpuFirmware=0` 可能被 SKU/多卡策略覆盖；若目标机还有另一张必须 GSP 的 NVIDIA 卡，先不要做。
4. **小堆的 booter 校验**：我们的 booter 构建与 Cyridd 不同；小堆元数据必须先在 sim/离线校验，再上真机。若 booter 以 `0x91`/`0x1c` 拒绝，按失败路径回 Windows，不重试。
5. **不要用 FLR 修补**：Cyridd 的对照已证明“最终 FLR 能清 Code 43 但丢解锁”；我们的 Turing 流程本来就不在 payload 后 FLR，保持这一点。
6. **不要用 host relock 替代 payload relock**：host 写只能到 `0xffffffef` 读回（硅 sticky），且我们的 legacy 矩阵在 host relock 下是 TDR 风暴；要复刻 Cyridd 的接受形，用 payload 内 `0xffffff8f` 写链（cmp50）。
7. **许可/资产**：Cyridd 的 Windows 树是混合许可（MIT + GPL-2.0 + 第三方 fork），我们不复制其代码/载荷；只使用公开的几何事实与实验结果，payload 由 `falcgen` 第一性原理生成。NVIDIA 固件仍不入库。
8. **门控**：Step 1/2 是真实 GPU 写入，属于 M3/M4；进入前必须用户显式确认，一次实验一次记录，STOP 后同会话不重试。

## 7. 开放问题

1. **Windows/2070 的原生 ACR 代码 PA 到底是多少？** Cyridd 的 `0x1fdf97000` 是 Linux 40HX 实测；Windows 可能不同。小堆的 1 MiB 非 WPR 间隙很紧，若 2070 的 ACR 落点略高，`0x1fe000000` 可能仍覆盖它。建议先用 Linux GSP-OFF 或 Windows 只读跟踪测一次落点，再定 WPR start；若不能测，按 Cyridd 的 960 KiB 先验做一次 ZERO 对照。
2. **显示卡的 CPU-RM 交棒**：我们的 GOP 断连/重连 + 事务后交棒，在 legacy 显示初始化下是否有额外状态要求？40HX 无显示，无法回答。
3. **`EnableGpuFirmware=0` 在 GeForce Turing 6xx 驱动上的实际行为**：是否所有版本都保留 CPU-RM？是否会被驱动策略改回 GSP？需要在目标驱动版本上做 Step 0。
4. **小堆对 GSP-ON 的影响**：Cyridd 的 GSP-ON 测试用了 Rust EFI（小堆事务），解锁保留；但“在 EFI 的小 WPR 里直接跑 GSP-RM”未验证。我们的用法是事务后拆 WPR2、驱动自己重建 WPR，理论上不受影响；仍需在 2070 上做一次 GSP-ON 回归。
5. **TU11x 的 legacy 判别**：cmp50 是 TU102 专属；TU116 需要独立的 booter 文法/帧预算工作，不能把 2070 的结论直接外推。
6. **长期稳定性/睡眠**：Cyridd 只验证了单次初始化和短负载；S3/S4、长时间满载、复位恢复都未覆盖。我们的“每引导重放”模型不变。

## 8. 结论

- **机制上**：Cyridd 的 40HX 是“Turing 无 GSP 可被 OS 接受”的**首个双 OS、可复现证据**；核心变量是临时 WPR 堆放置（`0x1fe000000`），不是 PLM 值、不是 FLR、不是可见寄存器清理。
- **对我们**：RTX 2070 与 40HX 同 die、同 8 GiB、同 FEAT/SEC2 族；我们的 cmp50 载荷已经产出 Cyridd 接受形的寄存器终态；我们的 WPR 几何正是他定义的“旧大堆”。**差距收敛为一个可测试的开关：small-WPR profile**（§9：已实测闭合，并落为 Turing 默认）。
- **建议**：先做 Step 0（零写）确认 2070 + 目标驱动的 CPU-RM 可用；再做 Step 1（小堆 + ZERO）验证放置假设；只有 Step 1 绿才做 Step 2（小堆 + FULL）。不要把“Turing 必须 GSP”当成永久结论，也不要在没有 2070 显示/功耗数据前把它当成已替代方案。

## 9. 实测定谳（2026-11-30，attempt7/8）：small-WPR 在 TU106 2070 成立；legacy 系统内接受，GSP 交棒级 → 2026-12-02 系统内补绿（B 轮）

§5 的阶梯实际执行比设计更陡（Step 0/1 的隔离轮被跳过，直接复合）：

| 轮 | 配置 | 结果 |
|---|---|---|
| attempt7 | small-WPR + 10 写不关门链，GSP-ON | **一次成功**：booter 吃 960 KiB meta，UNLOCKED，交棒活（7b09dd8） |
| attempt8 | 同上 × `EnableGpuFirmware=0`（legacy 621.01） | **一次成功**：`GSP Firmware=N/A`，门开终态跨 legacy init 存活（FEAT OPEN + SS live + READOUT 全速 + CANARY intact），无 Code 43/TDR；FP16 GEMM 57.48 TFLOPS = 满速带，算力端到端 |

- §3.3 的 2×2 表补格：**小 WPR × 门开 × legacy = 接受**（TU106 台架）；大 WPR
  两格的 Code 43 / TDR 风暴维持原判——**拒绝是大 WPR 几何下的经验现象**，
  §0 的预判成立；
- "Turing 必须 GSP"正式降级：**attempt8（legacy）为系统内接受**；attempt7 的
  GSP-ON 只有 **loader 交棒级**证据（日志到 HANDOFF-OUT 为止，无系统内 ssdiag，
  2026-12-02 勘误），不能算系统内接受。2026-12-02 首次把 small-WPR + GSP-ON
  送进系统（六写 stocktail 真写集）：loader 全绿但 Windows 拒收 → 级联 TDR →
  FEAT 洗回厂（[evidence](evidence/tu106-six-plm-m3-1202/report.md)）；同栈
  B 轮换回 field-proven 10 写 pivot 载荷（完整 `0xD27` 清理）→ Windows 接受，
  **small-WPR×GSP 几何排除**，拒收变量=六写载荷终端；**B' 轮（pivot-6w-nofill
  `f7cd0778`，同写集 + pivot `0xD27` 终端）系统内绿**——写集与 `0xD27` 终端
  均被接受；**B''-stackpivot 单变量轮 2026-12-03 系统内绿**（`six-stackpivot`：
  FF38 派发不变 + 二次栈第六写 + 完整 `0xD27` 清理）——**H2 定谳**。实践：GSP
  台架可用 small-WPR + `--gate six`（=stackpivot）；六写 stocktail 终端降为
  历史对照，勿用；
  Cyridd 40HX（回锁形）→ 本台架（不关门形）跨两代载荷一致；loader 的
  small-WPR 已落为 **Turing 默认**（`small_wpr_effective`，GA/AD 保持大堆；
  `\tx-big-wpr.txt` / `wpr = big` 为显式回退，两几何臂同设 = 拒跑）；
- **归因留白（诚实注记）**：相对旧 legacy 失败（大 WPR + 2 写 V67 载荷），
  本轮同时更换了 WPR 几何与载荷代——ZERO 隔离轮（Step 1）未跑，"放置是主
  变量"在本台架上未被单变量证实，复合有效是定谳；显示链确认（台架有 UHD
  630 iGPU）与功耗/睡眠巡检未做——legacy 日常化前仍是前置；
- **派生推论（owner，2026-11-30）**：专业卡跨代门变化 + 本轮几何反转共同
  指向"**驱动拒绝的形态很可能从来与门无关——任何单纯门形态都不会导致驱动
  拒绝**"。判别载荷已生成：13 写门砸链（`v67-tu10x-cmp50-doors13.bin`
  d9359dce）= 实证 10 写 + GFW_PLM 0x118128 / FUSEWDATA_PLM 0x210f4 /
  XVE_B_PLM 0x88ab4 ←0xffffffff，interp 链回放全绿（15 写按序 + 清理 +
  park 同金标）；待实机一轮定谳；
- TU11x×legacy 判别格（Step 3）仍开放：TU116 无 cmp50 文法，先做帧预算/文法
  审计，不能直接改 family 字符串。

---

### 附：本文用到的关键证据位置

| 主题 | 位置 |
|---|---|
| Windows CPU-RM 失败/对照表 | `reference/cmpunlocker/docs/research/WINDOWS_CPU_RM_HISTORY.md` |
| 小 WPR 几何与结果 | `reference/cmpunlocker/docs/research/CPU_RM_SMALL_WPR.md` |
| Rust EFI 运行契约（960 KiB、native completion） | `reference/cmpunlocker/docs/research/RUST_EFI_PORT.md` |
| GSP ON/OFF 结果 | `reference/cmpunlocker/docs/results.md` §GSP enabled / §GSP OFF |
| Windows 注册表键与 Enum 反查 | `reference/cmpunlocker/windows/tools/40hxcore/gsp.go` |
| NVIDIA `EnableGpuFirmware` 语义 | `reference/open-gpu-kernel-modules/src/nvidia/arch/nvalloc/unix/include/nv-reg.h:792`；`src/nvidia/interface/nv-firmware-registry.h:55` |
| 我们的 GSP 前置说明 | `docs/faq.md:150-160` |
| 我们的 legacy 矩阵 | `docs/gate-inventory.md:264-272` |
| 我们的 RTX 2070 WPR 布局 | `docs/evidence/m3-tu106/attempt13-payload-fired-selectors-stuck-flr-relock.log:217-220`、`:250` |
| cmp50 实机终态 | `docs/evidence/tu106-1f07/pivot-attempts/attempt5-l3-cmp50-SUCCESS.log:363-366`、`:481` |
| cmp50 架构/stock 差分 | `docs/evidence/tu106-1f07/pivot-attempts/README.md` §attempt5/§attempt6 |
| falcgen pivot 生成器（旧名 cmp50） | `docs/falcgen-manual.md` §synth gates（原 `:292-300` 现为 sim 选项）；`tools/falcgen/src/main.rs:300,530-533`；`tools/falcgen/src/synth.rs` |
| TU11x legacy 判别注记 | `tools/falcgen/src/main.rs:904` |
