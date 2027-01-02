# 10 系（Pascal）易失开核：技术路线与工程落地设计

> 2027-01-02。本文是 Pascal（GP10x）volatile unlock 的完整架构/实现总览：硬件与固件机理、
> zero-sense 序列、BIP3/payload 工程、Windows/Linux 两条交付车道、读回与安全门、实测边界。
> 操作步骤和逐寄存器说明见 [pascal-gp106-unlock.md](pascal-gp106-unlock.md)；GP104 研究细节见
> [pascal-gp104-methods.md](pascal-gp104-methods.md)、[pascal-gp104-status.md](pascal-gp104-status.md)。

## 1. 总体定位

10 系（Pascal，GP100/GP102/GP104/GP106/GP107/GP108）没有 Turing 之后的 GSP/PLM 体系。开核
不是 UEFI pre-driver 的 ROP/PLM 路径，而是**操作系统内的易失覆盖**：

- 出厂屏蔽的 TPC/GPC/PES/NVENC 拓扑保存在 OPT 熔丝影子中；宿主 L0 直接写 `OPT_*` 会被
  静默忽略。
- 只有让特权执行体（Linux 的 VDE/DEVINIT，Windows replay 中执行的 PMU DEVINIT 应用）先做
  **Row 0/1 zero-sense**，清掉覆盖门控，随后 `EN_SW_OVERRIDE=1` + `OPT_*` 写入才生效。
- 覆盖是易失的：驱动重载、XVE `SW_RESET` 可保留，但 fundamental reset / SBR / 断电回到
  stock。每次启动/断电后需要重放；**不写 VBIOS flash、不烧 OTP、不改驱动**。

两条交付车道：

| 车道 | 机制 | 使用场景 |
|---|---|---|
| **replay（主路径）** | PnP/模块卸载 → 总线复位/冷断言 → 把补丁后的 BIT 'I'/BIT 'p' 上传 PMU 执行 DEVINIT | Windows `ssdiag --pascal-unlock`；Linux `diag-unlock.py --pascal-unlock` |
| **vbios / registry / romoverride（辅路径）** | 把补丁镜像或 diff 片段写入运行时 VBIOS override，让驱动自己加载并执行补丁 DEVINIT | Linux `/proc/driver/nvidia/registry` 的 `vbios=`；Windows 驱动类键 `vbios` 整镜像或 `romOverride00..FF` 片段链（均实验性、单遍） |

Windows 的 registry/romoverride 车道在非 GSP Pascal 上只在驱动加载时消费，通常需要完整重启；
片段链格式以 nvoc `core/src/vbios_override.rs` 为权威（见 §3.4）。

## 2. 硬件与固件机理

### 2.1 熔丝影子、zero-sense 与安全影子恢复

DEVINIT 脚本内、原厂脚本之前执行的核心序列：

| 步 | 写 | 值 | 说明 |
|---|---|---|---|
| 1 | `FUSECTRL` `0x21000` | `0x04000000` | `PD_CTRL`（bit26）拉高，CMD=IDLE |
| 2 | `FUSECTRL` `0x21000` | `0x04000003` | `PD_CTRL + CMD=SENSE_CTRL(3)`，等 5 ms |
| 3 | `FUSECTRL` `0x21000` | `0x00000000` | 上电，等 5 ms；Row 0/1 重新感应，派生 OPT 影子归零 |
| 4 | `EN_SW_OVERRIDE` `0x21040` | `1` | 覆盖使能；只写它而不做 zero-sense 会被忽略 |
| 5 | `OPT_TPC_DISABLE` `0x21354` | 计划值（完整释放为 0） | 释放被熔丝关闭的 TPC |
| 5b | `OPT_NVENC_DISABLE` `0x21414` | stock 非缺陷禁用位清零 | 可选；`OPT_NVENC_DEFECTIVE` 标记的位保持关闭 |
| 6 | 八只 Row 0/1 影子 | stock 快照值 | `0x211f8, 0x21218, 0x21324, 0x21434, 0x2163c, 0x21640, 0x21644, 0x21648` |
| 7 | 原厂 stock DEVINIT | — | 按新的影子状态重新枚举 GPC/TPC/NVENC |

八只影子在 GP102/GP104 实测 stock 形如 `[1,1,4,1,1,1,1,1]`，但工具始终按实卡 stock 快照写回，
不硬编码。它们承载 JTAG key access disable、安全调试禁用、私钥访问禁用、PRIV_SEC_EN 等安全
策略；zero-sense 会把它们清零，因此必须在任何原厂 DEVINIT 之前恢复。

**FUSECTRL 纪律**：CMD_WRITE=2 会永久烧 OTP，与 `SENSE_CTRL=3` 只差一位。`FUSECTRL` 只允许
`{0x04000000, 0x04000003, 0x00000000}`；`FUSEADDR` `0x21004`、`FUSEWDATA` `0x2100c`、
`FUSETIME_RD1/RD2/PGM1/PGM2` `0x21010..0x2101c` 一律禁止写。该规则在构建期、镜像复解码和
重放 wr 钩子三层独立强制。

### 2.2 拓扑、寄存器与 die 几何

| 寄存器 | 偏移 | 语义 |
|---|---:|---|
| `EN_SW_OVERRIDE` | `0x21040` | 软件影子覆盖总开关 |
| `OPT_TPC_DISABLE` | `0x21354` | TPC 禁用影子，按 die 分槽 |
| `OPT_TPC_DEFECTIVE` | `0x215c8` | TPC 缺陷图（禁止释放对应位） |
| `OPT_NVENC_DISABLE` | `0x21414` | bit1 = NVENC1 切刀；DATA[1:0] |
| `OPT_NVENC_DEFECTIVE` | `0x215dc` | NVENC 缺陷位 |
| `STATUS_OPT_TPC_GPC0` | `0x21c38` | 每 GPC 的 TPC 状态，4 字节步进 |
| `STATUS_OPT_NVENC` | `0x21d68` | NVENC 状态 |
| `PTOP_SCRATCH1` | `0x2240c` | bit1 = `DEVINIT_COMPLETED`；冷卡必须清零 |
| `PMC_ENABLE` | `0x200` | bit12 = PGRAPH 上电；PGRAPH 关闭时 GPC 窗口读 BADF poison |
| `GPC{g}_FS` | `0x500000 + g*0x8000 + 0x2608` | 该 GPC 可见 TPC 数（低字节） |

die 几何表：

| die | die_id | 槽宽 | GPC × 每 GPC 宽度 | 典型卡/状态 |
|---|---:|---:|---|---|
| GP100 | `0x130` | 5 bit（PES 2 bit） | 6 × 5 TPC（2 SM/TPC，64 CUDA cores/SM） | P100/Quadro GP100/PH402；本地 `15fa` 只读证据：48/60 SM（`docs/evidence/gp100-15fa-ph402-32g/`），P100 系列支持接入中 |
| GP102 | `0x132` | 5 bit | 6 × 5 TPC | GTX 1080 Ti（28/30 SM） |
| GP104 | `0x134` | 5 bit | 4 × 5 TPC | GTX 1070（15/20 SM）、P4000（14/20 SM） |
| GP106 | `0x136` | 5 bit | 2 × 5 TPC | GTX 1060 3GB（9/10 SM） |
| GP107 | `0x137` | 3 bit | 2 × 3 TPC | GTX 1050/1050 Ti、P600/P400；仅几何/只读扫描 |
| GP108 | `0x138` | 3 bit | **1 × 3 TPC**（3 SM） | GT 1030/GT 1010/MX150/MX230/MX250/MX330；已按全量 Pascal die 策略放行，物理验证待持卡记录 |

GP108 依据 envytools ssot（die `0x138`）、nouveau `gp107_gr`/`gp108.c` 绑定关系与公开 GP108
规格补全：1 GPC、3 TPC、1 SM/TPC、1 FBP/PPC，`OPT_TPC_DISABLE`/`OPT_TPC_DEFECTIVE` 采用与
GP107 相同的 3-bit 槽。产品矩阵中的 GP108 PCI ID 包括 `1d01`、`1d02`、`1d10`、`1d11`、
`1d12`、`1d13`、`1d16`（以及其他 `10de` 移动/桌面 ID，例如 MX150）；**2027-01-02 起不再有
device-ID allowlist，所有已知 Pascal die 均放行**，实卡 zero-sense 读回仍按 evidence-as-commits
由持卡方验证。

GP100 为 P100/Quadro GP100/PH402 的 Pascal 大核：6 GPC × 5 TPC × 2 SM = 30 TPC / 60 SM，
972 单卡 CAP 的 P100 出厂 56 SM（或 PH402 双芯各 48 SM）；每 SM 64 个 CUDA core、每 TPC
2 个 SM，`OPT_TPC_DISABLE` 5-bit/GPC、`OPT_PES_DISABLE` 2-bit/GPC（与 GP104 的 3-bit PES
不同）。本地 `docs/evidence/gp100-15fa-ph402-32g/` 的 `10de:15fa`（PH402 SKU 200，双芯各
48/60 SM）给出只读基线；P100 家族 PCI ID：`15f0`（Quadro GP100）、`15f7`（P100-PCIE-12GB）、
`15f8`（P100-PCIE-16GB）、`15f9`（P100-SXM2-16GB）、`15fa`（PH402 SKU 200）。GP100 上
`OPT_JTAGKEY_ACC_DIS 0x211f8` 在 L0 只读扫描可返回 `0xbadf5040 [PRIV_VIOLATION]`，其余七只
Row 0/1 影子可读；解锁实现必须显式处理这一只只读影子的可读性，不能把 poison 当 stock 值。

**全量 Pascal die 放行（2027-01-02 起）**：取消 PCI device-ID allowlist；设备 ID 只需是
可解析的 `10de` ID，且 `PMC_BOOT_0` 读出的 die 命中 GP100 (0x130) / GP102 (0x132) /
GP104 (0x134) / GP106 (0x136) / GP107 (0x137) / GP108 (0x138) 之一即放行——包含全部 10 系、
MX150/GP108、P104-100 1b87、P106 矿卡、Quadro P/Tesla P/P100。历史参考卡（非门控）：
`10de:1c02 → GP106`、`10de:1b06 → GP102`、`10de:1b81 → GP104`、`10de:1bb1 → GP104`
（PR #674 P4000）、`15f0/15f7/15f8/15f9/15fa → GP100`（P100 物理 zero-sense 验证待做）。
非 Pascal die 或不可解析 device ID 仍拒绝。GP104 与 GP100 的 `_CP`
镜像允许为主掩码子集（P4000 全为 0），拒绝超集并要求逐 GPC STATUS 一致。

### 2.3 BIP3 DEVINIT、PMU 与 48 B trailer oracle

- Pascal DEVINIT 是 VBIOS 内的 BIP3 字节码，位于 BIT 'I' 脚本表，由 BIT 'p' 的 PMU app
  （DEVINIT app type `0x04`，可选 PRE_OS app `0x01`）解释执行。
- 入口 stub 是 JUMP/CALL 链；工具沿链找到**第一条真正的 CALL**并重定向到 payload，保证
  zero-sense 先于原厂 DEVINIT 运行。
- payload 放在未被解码指令覆盖且非 CALL/JUMP 目标的空闲 `0x71` padding 区；分块只能切在完整
  BIP3 指令边界；seam 必须是 `0x5B CALL` + `0x71 DONE`，**不能用 `0x5C JUMP`**：实机 PMU
  DEVINIT VM 在 JUMP seam 上会卡在 app PC `0x36e6`（mailbox `0x40005007`）。
- 补丁后必须重算所有 PCIR/NPDS/RGIS legacy 镜像的加性校验和，并重新 walk/解码验证。
- 48 B trailer（H0/H1/H1 三个 16 B 槽）由硬件/PMU 校验：
  1. 先用“补丁脚本 + stock trailer”上传，预期拒绝（mailbox `0x7000`），但 PMU DMEM 留下新算出的
     H0/H1。
  2. 按 `BRSS` 标记动态定位：`H0 = BRSS+0x24`、`H1 = BRSS+0x44`；不同 ROM/卡的 BRSS 基址会漂移，
     不能硬编码。
  3. 校验 H0/H1 后重建 final trailer（H0/H1/H1），再复验校验和与熔丝门，上传执行；成功
     mailbox 为 `0x40007007`。
- 该 oracle 是执行体对脚本体一致性的校验，不是绕过固件签名；不写 flash/OTP。

### 2.4 复位层级

| 手段 | 语义/边界 |
|---|---|
| PnP disable/enable | Windows 必须先确认 problem code 22（`CM_PROB_DISABLED`）才允许 reset；驱动仍挂载时绝不 reset |
| Secondary Bus Reset（SBR） | 经上游根端口/桥脉冲，恢复 PCI config/BAR 后检查 `CMD` 的 MEM/BME 已清、`PMC_BOOT_0` 存活、`PTOP_SCRATCH1.DEVINIT_COMPLETED=0`、`EN_SW_OVERRIDE=0`，确保拿到冷卡 |
| XVE `SW_RESET`（config `0x718` bit0） | GP104 证据用于保留 `EN_SW_OVERRIDE`/OPT 影子的中间复位；PR #674 的 NVENC1 唤醒需要两遍 SW_RESET |
| **禁止** | `XVE GPU_RESET`（config `0x700` bit0）实测卡死主机；热插拔槽位不允许直接脉冲 SBR |

## 3. 工程落地

### 3.1 代码分层

| 模块 | 职责 |
|---|---|
| `tools/falcgen/src/bip3.rs` | BIP3 权威实现：操作码解码、控制流 walk、`devinit_structs`、熔丝白名单/`fuse_gate_with_baseline`、payload 组装与测试；`ssdiag` 通过 `#[path]` 直接复用 |
| `tools/ssdiag/pascal_unlock.rs` | Windows 完整实现：身份门、`UnlockIo`、stock/plan、镜像补丁、PMU 上传/运行、replay（含两遍 `XVE SW_RESET`）/registry/romoverride 事务、读回、clear（含备份恢复）、故障恢复、离线测试 |
| `tools/diag-unlock.py` | Linux 孪生实现：Pascal 几何/计划/payload/补丁/解码、replay 与 `vbios` 车道、驱动卸载/总线复位/CUDA-NVML 终验 |
| `tools/tests/test_diag_unlock_pascal_unlock.py` | 合成 ROM 与 FakeBar 离线测试：payload、白名单、缺陷门、NVENC、oracle、补丁、读回故障注入 |
| `tools/ssdiag/main.rs` | CLI 解析、参数组合限制、分发、帮助文本、只读 Pascal/10 系扫描 |
| `docs/pascal-gp106-unlock.md` | 操作手册、寄存器/序列/车道/读回/回滚/修订 |

### 3.2 公共状态机

```
身份门 → stock 快照 → 计划 → 读/校验 ROM → 构造 payload/镜像（NVENC 释放时 pass1+pass2）
  → PMU 计划 → PnP 禁用(problem 22) → SBR 冷复位 → stock DEVINIT 对照
  → [每镜像: SBR → probe 上传(预期 0x7000) → 捕获 BRSS H0/H1 → 重建 final trailer]
  → SBR → final pass1 DEVINIT(预期 0x40007007) → [两遍: stage1 读回 → XVE SW_RESET 保留态验证
  → pass2 DEVINIT 无 SBR] → 完整读回判据
  → PnP 重新启用 → PGRAPH 上电后补验 GPC_FS → VERDICT
```

关键阶段：

1. **身份门与 stock 快照**
   - 要求可解析的 `10de` device ID，且 `PMC_BOOT_0` 校验 die 命中已知 Pascal die（全量放行，
     无 device-ID allowlist）；可选 `--pascal-rom` 与 live PROM 做 SHA-256 比对。
   - 读 `EN_SW_OVERRIDE`、`OPT_TPC_DISABLE`、`OPT_TPC_DEFECTIVE`、各 GPC
     `STATUS_OPT_TPC_GPC*`/`GPC_FS`、八影子、NVENC 三寄存器（可选，poison 时跳过 NVENC 不阻塞
     TPC）。若因 `GPC*_FS unreadable`（PGRAPH 被门控）失败，在**任何设备写之前**自动做一次
     disable→enable 循环并重试快照一次。
2. **计划（unlock_plan）**
   - 默认释放 `OPT_TPC_DISABLE` 全部位；`--pascal-release-tpc GPC<g>,TPC<t>`（也接受
     `GPC<g>.TPC<t>`，可多项重复/逗号分隔）按 die 几何转换成位掩码，做局部释放；
     原始 `--pascal-release-mask HEX` 仍保留作诊断/脚本兼容，二者互斥。
   - 校验几何槽位、不得释放 stock 未禁用位、不得与 `OPT_TPC_DEFECTIVE` 重叠；释放超过 1 个
     TPC 必须显式 `--pascal-force-multi-tpc`。
   - 期望 `STATUS_OPT_TPC_GPC* = stock_status & !rel & mask`，`GPC_FS` 低字节按释放数量增量
     计算。
   - NVENC：`release = opt & 0x3 & !(defect & 0x3)`，只清非缺陷禁用位，并同步期望
     `OPT_NVENC_DISABLE`/`STATUS_OPT_NVENC`。
3. **ROM 与镜像补丁**
   - 默认从 BAR0+`0x300000` 读 256 KiB PROM；校验 `55 AA`/PCIR，解析 BIT 'I' 脚本表与 BIT 'p'
     app，确认 trailer 位于 boot-scripts blob 内且不与补丁区重叠。
   - 空闲 `0x71` 区扫描 + 指令边界切块 + CALL/DONE seam + PCIR/NPDS 校验和修复 + 重新 walk 与
     熔丝门检查。
   - 单遍紧凑 payload：带 NVENC 写时，四个连续影子 `0x2163c..0x21648` 用一条 `0x58
     ZM_REG_SEQUENCE`（22 B）代替四条 `0x7A`（36 B），总长 118 B；GP104 surface 142/151 B。
   - 两遍 payload（NVENC 释放时的 replay/full）：pass1 109 B（GP100 100 B，省略只读
     0x211f8）+ pass2 60 B（非 surface 27 B，无 zero-sense/影子写），适配 P4000 两段
     100+31 B 槽（含 seam 可用 123 B）；两镜像在任何 final 上传前各自冷 probe 捕获 oracle，
     pass1 后使用上游 `bifDoFullChipReset_GP10X` 等价 Host `XVE SW_RESET`（保留 EN_SW/OPT/
     shadows，清 DEVINIT scratch）再跑到 pass2。
   - 自定义 payload：`--pascal-payload-file PATH` 读取 `falcgen bip3-gen --out` 形态的原始
     write/RMW/delay 指令流（≤65535 B、无尾 DONE），替换内建 payload builder；仍走同一空闲
     `0x71` 放置、CALL/DONE seam、熔丝门、release 计划和读回判据，仅支持单遍，且与
     `--pascal-payload-mode` 互斥。释放计划由 `--pascal-release-tpc/mask` 决定，自定义
     payload 必须写入相同的 `OPT_TPC_DISABLE` 终值（部分释放时也要匹配）。
4. **PMU 上传与 DEVINIT 执行**
   - 校验 app/tables/scripts，复位 PMU Falcon，写入 PMU `0x10a000` Falcon 窗口，启动并等待
     mailbox。
   - 先跑 stock-control（原厂脚本+原 trailer）要求 `0x40007007`；probe 用 stock trailer 预期
     `0x7000`，捕获 BRSS；final 复验后运行并期望 `0x40007007`。
5. **读回判据**
   - `EN_SW_OVERRIDE`、`OPT_TPC_DISABLE`（及可选 NVENC 字段）、各 GPC
     `STATUS_OPT_TPC_GPC*`、八影子与 stock 一致、`FUSECTRL` CMD idle（低 2 位 0 且非 poison）、
     `PTOP_SCRATCH1` bit1=1。
   - `GPC_FS` 仅在 `PMC_ENABLE.PGRAPH (bit12)=1` 时有效；DEVINIT 结束时 PGRAPH 关闭，提前读
     GPC_FS 会得到 BADF 假阴性。重新启用设备/驱动拉起 PGRAPH 后补验 `GPC_FS`。
   - stock 快照遇 `GPC*_FS unreadable`：先按 poison 类别分桶。GP104/GP100 上被
     `OPT_GPC_DISABLE` 整 GPC 熔丝关闭/缺席的 aperture 读 `0xbadf20xx`（FLOORSWEPT，例如
     GP104 GPC3 `0xbadf2023`，#703）且至少一个 GPC_FS 可读时，接受该槽位为不可校验
     `None`（读回跳过该槽）；活动 GPC 的瞬态非 floorswept poison（例如 PnP 重启后 GP104
     GPC0 `0xbadf1300`，#703）不被当作死 aperture，strict 快照失败后做一次 PnP
     disable-enable 并在重新启用后最多只读轮询 10 秒等待恢复。`--dry-run` 绝不执行 PnP
     disable-enable（只读轮询/派生期望）。若 PGRAPH 仍门控（`PMC_ENABLE bit12=0`，未接显示器/
     驱动保持断电；全局寄存器仍可读，和 BAR0 映射丢失不同）且为非 surface die，则按
     `OPT_TPC_DISABLE` 与 die 几何推导期望低字节（`width - popcount(剩余禁用位)`）继续，
     真实 `GPC_FS` 延后到驱动上电时校验（读不到则 warning + GPU-Z/CUDA 复核）。
   - 读回不符即失败；**同一会话绝不重试**。
6. **失败恢复**
   - 首次 PMU 上传之后任何失败保持设备 PnP 禁用（problem 22），先在禁用状态做 recovery SBR
     让 PMU/GPU 回冷，再重新启用设备/音频，必要时做额外 disable→enable 周期；recovery SBR 失败
     则要求完整断电，不在本会话重试。

### 3.3 Windows `ssdiag` replay 细节

- **BAR0 窗口全程 OVR-race 同款追踪**：Pascal 所有读写经 `Bar0Window`/`Bar0Tracker`，每 200 µs
  观察 endpoint ECAM BAR0/CMD；Windows 在 PnP 重新启用或 SBR 后移动 BAR0（#429 USB4 eGPU 实证）
  时，先映射新地址并用 `PMC_BOOT_0` 校验身份，再切换窗口并打印 `ECAM-BAR0: BAR0 relocated ...`；
  新地址未验证前保持 stale，读返回 `0xffff_ffff`、写被跳过并告警，使读回判据 fail-closed。
- PnP 禁用前先捕获 FPB 快照（preflight 自动 disable-enable 也先捕获），并处理 HDMI 音频 sibling
  （必要时暂停 Audiosrv）避免驱动占用阻止 disable；确认 problem code 22。若卡一开始就处于
  PnP-disabled 且 BAR0 读全 1/全 0，先走 `maybe_auto_rescue_dead_bar0`（#472 形态，恢复 PMCSR D0、
  BAR0、endpoint MEM+BME 与上游桥 decode）再判定身份。
- 禁用后若 BAR0 死亡（issue #472 形态），走 `ecam_rescue_card`（含 FPB 路由恢复）恢复 MEM decode
  并验证 `PMC_BOOT_0`；rescue/身份失败时打印 endpoint+上游桥 `ECAM[...]` 诊断。
- 重新启用后（replay late GPC_FS、reset-default、registry/romoverride final readback）轮询追踪
  窗口的 `PMC_BOOT_0`，允许 BAR0 relocation 完成后再读回；reset-default/override final 轮询
  最多 5 s / 3 s。
- 通过上游桥 SBR 冷复位；拒绝热插拔槽位；恢复 4096 B PCI config 后验证 endpoint `CMD`
  MEM/BME 已清、`PTOP_SCRATCH1` 清零、`EN_SW_OVERRIDE=0`。
- 每次阶段前重新 SBR（stock 对照、probe、final）；payload/final 镜像的入口 CALL 与补丁 span
  必须在将被上传的 boot-scripts blob 内。
- 参数：`--pascal-unlock`、`--select`、`--pascal-delivery replay|registry|romoverride`、
  `--pascal-phase arm|auto-apply`、`--pascal-rom`、`--pascal-devinit-entry`、
  `--pascal-trailer-offset`、`--pascal-ram-group-count`、`--pascal-force-multi-tpc`、
  `--pascal-release-mask`、`--pascal-release-tpc`、`--pascal-payload-file`、`--pascal-payload-mode`、`--dry-run`、`--pascal-unlock-clear`、
  `--pascal-reset-default`、`--pascal-pmu-dmem-dump A-B`、`--pascal-pmu-imem-dump A-B`
  （后两者为只读诊断，可在 code 43 状态运行：DMEM 扫 BRSS/SSRB 标记并转储；IMEM
  对非安全与安全 bank（bit28）分别做逐 dword 指针读与 `READ_AUTOINCR`(bit25) 流式读并对比，
  打印 `IMEMC` 原始状态与 PMU/Falcon 状态/scrub 计数）。

### 3.4 Windows registry / `romOverrideXX`

- `ssdiag --pascal-delivery registry --pascal-phase arm|auto-apply`：
  - `arm` 在显示适配器驱动类键备份/写入 `vbios` REG_BINARY 并读回校验（probe 镜像 + stock
    trailer）；`auto-apply` 自动完成剩余流程：PnP 禁用 → **上游桥 SBR**（恢复 4 KiB 配置、
    冷断言）→ **工具自己的 PMU probe 上传**（patched + stock trailer，预期 mailbox 0x7000
    拒绝）→ 从 PMU DMEM 读取 H0/H1 重建 final 镜像并重写 → 再次 PnP 禁用 + SBR + 启用驱动
    → 读回验证解锁态（EN_SW/OPT/STATUS/GPC_FS/shadows）。之所以不在 driver 拒启（code 43）
    后再读 DMEM：2027-01-02 1080 Ti 实测证明 Windows 失败启动清理会把 PMU 复位回冷态
    scrub 填充（DMEM 全 `DEAD5EC2`、IMEM 全 `F0A00040`、`IMEMC=0x81000000` bit31
    scrubber active、`SCTL=0x3002`/`CPUCTL=0x20`），oracle 不残留；因此改由工具的 PMU
    probe 在驱动加载前捕获。最终镜像仍经 registry/romOverride 由 Windows 驱动加载执行。
    结束后必须 `--pascal-unlock-clear` 删除并读回确认。
- `ssdiag --pascal-delivery romoverride --pascal-phase arm|auto-apply`（nvoc 片段格式）：
  - 对 stock ROM 与补丁/最终镜像做字节 diff，拆为 `10+N B` 片段（BE version gate A 4B +
    gate B 1B + LE offset 4B + len 1B + N≤246 B data，通配门全 0），写 `romOverride00..FF`
    （大写两位 hex）。读链时遇首个缺失后若高位仍有值即 gap fail-closed，畸形值/超长拒绝；
    按 offset 与既有链合并（保留无关用户片段、拒绝不同 offset 重叠），写前备份原链、写后整链
    读回逐字节校验，失败回滚；`arm` 写 probe 片段链，`auto-apply` 与 registry 相同：禁用 +
    SBR → 工具 PMU probe 捕获 H0/H1 → 写 final 片段链 → SBR + 启用驱动加载 final → 读回验证。
    2027-01-02 8 卡 1080 Ti 服务器实测 `romoverride` 车道完整通过（`--select 09`，
    `reset-default` → `arm --pascal-force-multi-tpc` → `auto-apply --pascal-force-multi-tpc`；
    PMU probe `mailbox=0x7000`、`BRSS @0x48c`、final 5 片段、`romoverride auto-apply DONE`；
    证据 `docs/evidence/gp102-1b06-romoverride-auto-0102/`；外部 GPU-Z/CUDA 复核待补）。
    `--pascal-unlock-clear` 清 `vbios`/`romOverride00..FF`/旧三位
    `romOverride000..999` 并恢复备份链，多卡时要求唯一 `--select`。`--pascal-reset-default`
    是系统内回厂入口：先执行同样的持久覆盖清理，再禁用目标 GPU（含 HDMI 音频保护）、经上游桥
    SBR 冷复位、恢复 4 KiB PCI 配置、断言冷态（`EN_SW_OVERRIDE=0`、`PTOP_SCRATCH1` scratch 清零、
    BAR0 存活），随后启用设备并读回验证 `EN_SW_OVERRIDE=0` 与 `GPC_FS` 对应的 stock
    `OPT_TPC_DISABLE` 拓扑；目标卡必须唯一 `--select` 命中且通过全量 Pascal die 身份门。
    2027-01-02 8 卡 1080 Ti 服务器实测通过（30→28 SM，`EN_SW_OVERRIDE=0`、
    `OPT_TPC_DISABLE=0x2000001`；证据 `docs/evidence/gp102-1b06-reset-default-0102/`）；
    两位十六进制 `--select 09/5A` 与 BDF 选择器同步验证。与
    `registry` 一样为单遍、实验性；P4000 的 NVENC 两遍 151 B 单遍放不进 100+31 B 槽，
    应使用 replay 两遍。
  - nvoc 侧 `get-vbios-override` / `set-vbios-override --mode patch` /
    `reset-vbios-override` 与 NVAPI `NvAPI_GPU_GetVbiosImage (0xFC13EE11)` 读回仍是独立参考实现。

### 3.5 Linux `diag-unlock.py`

- **replay（默认）**：单实例锁 + 崩溃状态文件 → 全量 Pascal die 身份门 + stock/plan → 停 udev/客户端、
  `rmmod nvidia` → 总线复位 + `PTOP_SCRATCH1` 冷断言 → PMU probe/final（与 Windows 同一序列）→
  读回 → `modprobe nvidia` → 打开目标设备触发 RM 初始化 → CUDA `MULTIPROCESSOR_COUNT`/NVML
  cores 终验 + dmesg Xid 扫描。
- **`--delivery vbios`**：卸载驱动后向 `/proc/driver/nvidia/registry` 写 `vbios=<256 KiB 镜像>`
  （GP104 实测 256 KiB 上限，超限静默回落 flash）；驱动 VDE 执行 calib→probe→final oracle；
  重新加载驱动后 CUDA/NVML 验证；`rmmod`/重启恢复 stock。
- **TPC 选择与自定义 payload（与 ssdiag 同语义）**：`--release-tpc LIST`（别名
  `--release-tpcs` / `--pascal-release-tpc`）接受 `GPC<g>,TPC<t>` 或 `GPC<g>.TPC<t>` 一个/多个
  选择器，按 die 几何转位掩码；`--release-mask HEX` 为旧原始位掩码形式，二者互斥；
  未禁用/越界/缺陷 TPC 在任何设备写前拒绝。`--payload-file PATH`（别名
  `--pascal-payload-file`）读取 `falcgen bip3-gen --out` 原始 write/RMW/delay 指令流
  （≤65535 B、无尾 DONE），替换内建 payload，仍走空闲区放置、熔丝门、release 计划和读回；
  仅单遍；计划期望的 `OPT_TPC_DISABLE` 需与自定义 payload 写入值匹配。
- **`--dump-vbios PATH`（Linux 完整 ROM 尽力提取，只读）**：先走 nvoc-cli 同款
  `pci-sysfs rom` 车道（`echo 1 > /sys/bus/pci/devices/<bdf>/rom` → 读 → `echo 0`，
  校验 55 AA/PCIR）；失败回退 `BAR0+0x300000` 的 256 KiB `NV_PROM` 窗口；两者都失败时
  明确报告限制：`NvAPI_GPU_GetVbiosImage (0xFC13EE11)` 在 Linux NVIDIA 驱动
  （GSP-RM/libnvidia-api）中 **NOT_IMPLEMENTED**，Windows 的直接 NVAPI 提取车道在
  Linux 不可用。产物含 NVIDIA VBIOS 字节，属本地产物不入库（可喂给
  `falcgen bip3-gen --rom <file>` 做容量检查）。

## 4. 读回判据与安全门

- **读回是唯一判据**：状态码/返回值/中断不构成执行证明；必须校验 §3.2 第 5 条全部字段。
- **FUSECTRL 三重白名单**：构建期、镜像复解码、重放 wr 钩子均拒绝非三值写和任何 OTP 编程
  寄存器写。
- **零持久化**：不写 flash、不烧 OTP；replay 无残留，registry/vbios 车道用后清除并验证。
- **身份钉死**：PCI vendor:device + `PMC_BOOT_0` die 双检；新 SKU 重新审计，不改常量。
- **缺陷保护**：不得释放 `OPT_*_DEFECTIVE` 标记的位；`DEFECTIVE=0` 不是硬件健康证明（GP104
  G2 GPCCS 反例）；多 TPC 释放需显式 force 标志。
- **失败即停**：STOP/读回不符后同会话不重试；保持设备禁用，recovery SBR/完整断电恢复。
- **禁止操作**：`FUSECTRL CMD_WRITE=2`、`FUSEWDATA/FUSEADDR/FUSETIME_*`、`XVE GPU_RESET`
  （`cfg 0x700 bit0`）、驱动挂载时 reset、热插拔槽 SBR。
- **资产纪律**：NVIDIA 固件字节不入 git；测试用合成 ROM/FakeBar；运行时输出保持英文。

## 5. 当前实测归档与边界

| 卡 / 证据 | die | 结果 |
|---|---|---|
| GTX 1060 3GB `10de:1c02`, PR #653 | GP106 | 9→10 SM，Linux+Windows |
| GTX 1080 Ti `10de:1b06`, PR #665/#578 | GP102 | 28→30 SM，Windows；3840 shaders/240 TMU/88 ROP；Time Spy 同频约 +3%、超频态 +6.1%，FP32 +7.1%；8 卡服务器 30/30 验证 |
| GTX 1070 `10de:1b81`, PR #630 评论 | GP104 | retail 卡 15→20 SM；本仓研究卡的 GPC2 GPCCS IMEM 物理损坏导致 4 GPC 开核 61 s 超时（拓扑打开不等于硅片健康） |
| Quadro P4000 `10de:1bb1`, PR #674 | GP104 | 14→20 SM + 1→2 NVENC（两遍 Host `XVE SW_RESET` + DEVINIT 唤醒 NVENC1）；参考卡，replay/full 自动两遍（需 `--pascal-force-multi-tpc`） |
| PH402/GP100 `10de:15fa`, `docs/evidence/gp100-15fa-ph402-32g/` | GP100 | 只读证据：双芯各 48/60 SM（24/30 TPC），`OPT_TPC_DISABLE=0x04008438`/`0x00007c01`、`OPT_PES_DISABLE=0x2`/`0x30`，全部 `DEFECTIVE=0`；P100/GP100 拓扑（6×5×2 SM、64 cores/SM、2-bit PES）支持接入中，zero-sense 实卡验证待做 |
| GP107/GP108 | 0x137/0x138 | GP107 3-bit 槽与 GP108 1 GPC×3 TPC 几何已支持；2027-01-02 起全量 Pascal die 放行（含 MX150/GP108 等），实卡 zero-sense 物理验证待持卡方记录 |

性能数字和证据路径见 [pascal-gp106-unlock.md](pascal-gp106-unlock.md) 及
[evidence/gp102-1b06-30sm-ssdiag-0102](evidence/gp102-1b06-30sm-ssdiag-0102/README.md)、
[evidence/gp104-1b81](evidence/gp104-1b81/README.md)、
[evidence/gp104-1bb1-p4000](evidence/gp104-1bb1-p4000/README.md)。

### 已完成吸收项

1. ~~GP104 全 GPC 开核~~：`OPT_GPC_DISABLE/CP`、`OPT_TPC_DISABLE_CP`、`OPT_PES_DISABLE/CP`
   的组合清除、DEFECTIVE/STATUS/子集镜像门控、payload 容量 fail-closed 与读回扩展已实现。
2. ~~NVENC1 两遍 `XVE SW_RESET` 自动化~~：replay/full 已实现双镜像冷 probe、stage1 读回、
   上游等价 SW_RESET 保留态验证、pass2 无 SBR；镜像车道保持单遍并明确告警。
3. ~~ssdiag `romOverrideXX` 车道~~：`--pascal-delivery romoverride` 已实现 diff 片段链读写、
   gap/格式 fail-closed、备份/恢复与 clear 语义。

### 下一阶段待办

4. GP102 SEC2 ISA 由 fuc4 勘误为 fuc6 后的函数级复审（见
   [fuc4-gp102-sec2-audit.md](fuc4-gp102-sec2-audit.md)）。
5. GP108/GP107 等新 SKU 的实卡只读采样与 zero-sense 物理实证（已全量放行，无需再等 allowlist 审计）。
6. P100/GP100 与 P4000/Windows replay/romoverride 的实机首次验证（证据归档）。
