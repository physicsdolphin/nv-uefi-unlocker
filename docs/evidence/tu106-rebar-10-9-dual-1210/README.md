# TU106 台架：`10/9` 冷启动双解锁 + S4 恢复挂死复现（2026-12-10）

## 配置与二进制

- 机器：Z170-A + RTX 2070（TU106 `10de:1f07`，01:00.0）。
- 二进制：v2.2.1 tx，built 2026-12-10 00:53:49（与 read 轮同一枚）。
- `H:\tx.ini`：生产 SS 配置不变 + `rebar = 10/9`、`rebar_then_tx`。
- 路线：XVE MMIO mirror；SBR 内建；暗交棒（rebar 激活时 reconnect 默认 off）。

## 冷启动（loader.log，owner 确认双解锁成功）

### Stage A 预检首轮实机读数（新）

```
PLATFORM-BRIDGE: 0000:00:01.0 primary 00 covers 01-01
  prefetch [0x1C0000000, 0x1D1FFFFFFF]   (= 288 MiB)
PLATFORM-WINDOW: bus 1 chain 1 pool [0x1C0000000, 0x1D1FFFFFFF]
  occupancy 4 merged windows (target BAR1 [0xc0000000, 0xcfffffff])
PLATFORM-ACPI: _CRS confidence=Medium (name) pool None
PLATFORM-FIT: requested 10/9 -> plan 10/9 aperture 1024 MiB
  fits=false enforceable=true limit=NoAbove4G
  (base 0xc0000000 factor 0x40000000)
```

**判读：这两个"池"来源都不是容量。**

- 根端口 `0x24/0x26/0x28/0x2c` 里的 288 MiB 是固件**已分配**的窗口，
  不是平台能提供的最大窗口；Windows 在枚举期会把根端口窗口长到覆盖
  32G（轮十四的 A167 57.7G 抢窗在同一机制上）。
- DSDT `_CRS` 只找到形状（confidence Medium/name），没有 prefetch64
  窗口——该板的 64G 大内存范围不在 DSDT 的可解析描述符里（大概率在
  SSDT 或由固件计算），需要扩到全部表并对非 prefetch 的 QWordMemory
  也留读数。
- 因此 `fits=false / limit=NoAbove4G` 是**静态放置**结论（EFI 时基址
  3G 放不下 32G 需求），不是"平台放不下"；同一 log 下方 pair 写入后
  Windows 仍交付 32G 双解锁——预检的 `enforce` 若在这一轮生效，会
  误杀一个已证配方。这是下一轮代码要修的模型分层（static vs OS
  重放置），以及池来源（host aperture / GCD，而非根端口已分配窗口）。

### pair 写入（10/9）

```
REBAR: BAR1 base 0xc0000000 (cfg14=0xc000000c cfg18=0)
REBAR: mmio 0x88610 read 0x00000000 (pre-write; SBR 洗掉了厂值 0x1001)
REBAR: mmio 0x88610 wrote 0x00000c80 -> readback 0x00000c80 OK
REBAR: mmio 0x88bbc mask 0x000ffc00 (10 sizes; idx 6..15)
REBAR: mmio 0x88bc0 read 0x00000801 -> wrote 0x00000a01 (idx10) -> readback OK
```

- 1G select 对 3G 基址天然对齐，**没有发生 floor**：handoff
  `cfg14=0xc000000c`（base 仍 3G），与 11/9 的
  `0xc0000000 vs 0x80000000` bookkeeping mismatch 形成对照。
- 事务内 SBR 被 `rebar_then_tx` 跳过，pair 原样进 Windows 枚举。

### SS 解锁（不变）

`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0`、
canary intact、`FINAL: transaction complete`、`HANDOFF-OUT ... unlock=true`；
`StartImage` 进入 bootmgfw。owner 确认 Windows 内双解锁成功（BAR1 32G）。

## S4 恢复挂死（owner 现场，log 不在本档）

- 现象：双解锁态休眠后恢复硬挂死；与 2026-11-25 的 3×4 矩阵
  `(SS+rebar → SS+rebar)` 死格一致（原 n≈2，本次 select=10 再中，
  n≈3）。当时判 select 10/11 均死、与 select 数值无关。
- **2026-12-13 修正**：旧死格不是“SS+rebar 必死”。rebar-7 在
  10/9 正常态连续两次 `(SS+rebar → SS+rebar)` 活（03:00/03:04），
  打开 WSL/GPU-PV 后一次死（n=1）。**owner 复核：双解锁态在
  Windows 里始终是 32G@`0x2000000000`（size_idx 15）**；loader 的
  1G@`0xc0000000` 只是 EFI 瞬态，所以旧死格不能再用“冷启动 32G +
  resume 1G”的最终几何差解释；差别在休眠态来源/恢复路径。
  select 10/11 的旧“同死”也不能外推到 11/9 的 no-pair 格
  （11/9 单rebar→不解锁曾活且保 BAR）。
- 当时未切分点“空白①”已于 2026-12-12 填充：
  `(单rebar → 不解锁/纯read)` 10/9 死（06:07:53），
  `(单rebar → 单rebar)` 活（06:04 / 06:07:24）。**pair 10/9 是恢复
  32G 态的治疗步骤，不是纯触发者**；死因不在“rebar 冻结态本身”。
  同轮 `(SS+rebar → 不解锁)` 也死；负控实际是 pair-only（typo），
  详见 [tu106-s4-hang-static](../tu106-s4-hang-static/README.md) §4.7
  与 [rebar-7](../tu106-s4-rebar7-wsl-1213/README.md)。
- 代码事实：warm/resume 判据（PMCSR）目前只在事务里
  （`TxError::EWarm`），**rebar arm 在事务之前、没有 warm 门**；若
  恢复路径确实从本盘启动，pair 会先写、事务随后才因 EWarm 退出。
  这是"恢复 boot 重写致死"分支的具体机制，需在 rebar arm 前加同一
  判据（只读 PMCSR，零写拒绝）。

## 修复代码（2026-12-10 晚）：桥窗口解码 + 双计划预检 + floor 护栏

### 根因：`0x24/0x26` 低 4 位被当地址位

在 32G Windows 态跑 `ssdiag --platform-window`（旧 0.8.25 构建）得到：

```
PLATFORM-BRIDGE: 00:01.0 covers 01-01 NP 0xde000000-0xffffffff PF 0x2100000000-0x2fffffffff
PLATFORM-WINDOW: GPU 01:00.0 BAR1 base 0x2000000000 current 32768 MiB (size_idx 15) advertised top 256 MiB (size_idx 8)
PLATFORM-FIT: base factor 0x2000000000 -> ceiling 256 MiB (size_idx 8), fits=false manageable=true limit=Fragmented
```

`PF 0x2100000000` 比真实窗口高 4 GiB：PCI-to-PCI 桥 `0x24/0x26` 的低 4 位是
64-bit 地址支持**标志**（只读，写被忽略），不是地址位；旧解码把它 OR 进
bit[35:32]。同一 bug 在 loader 预检里把已分配窗口 `[0xc0000000, 0xd1ffffff]`
印成 `[0x1C0000000, 0x1D1FFFFFFF]`（见上文 Stage A 段）。解码规则与 Linux
`pci_bridge_read_base`/barfix 一致：`reg & 0xfff0` 后左移 16，再拼
`0x28/0x2c` 高 32 位。

后果不只是显示错误：旧报告拿 stock cap top（256M，驱动初始化后的厂值表）当
请求档，且池被移位后不含 BAR1 基址，于是对一块正在跑 32G 的卡报
`fits=false / Fragmented`——预检 `enforce` 若在当时生效会误杀已证配方。

### 修复

- `reswin::bridge`（新）：`mem_window`/`prefetch_window` 共享解码 +
  64-bit 标志不变性/冷启动窗口回归测试；loader 与 ssdiag 都改用它。
- `ssdiag --platform-window`：计划改从 **live CTL aperture**（`size_idx 15`）
  出发，stock cap top 单独打印；修正后输出见
  [ssdiag-platform-window-corrected-1210.log](ssdiag-platform-window-corrected-1210.log)：

```
PLATFORM-BRIDGE: 00:01.0 covers 01-01 NP 0xde000000-0xffffffff PF 0x2000000000-0x28ffffffff
PLATFORM-WINDOW: GPU 01:00.0 BAR1 base 0x2000000000 live aperture 32768 MiB (size_idx 15); stock cap top 256 MiB (size_idx 8)
PLATFORM-FIT: base factor 0x2000000000 -> ceiling 32768 MiB (size_idx 15), fits=true manageable=true limit=None
```

- `loader/src/platform.rs`：池拆两问——`static`（固件已分配父桥窗口，当前
  基址）与 `OS`（`PciRootBridgeIo::configuration()` 的 host aperture，
  prefetchable 优先，`allow_relocate`）；`enforce` 只对 OS 计划生效，
  host aperture 读不到时 fail-open 回请求 pair。新日志
  `PLATFORM-ROOTBRIDGE` / `PLATFORM-FIT-OS`；下一轮冷启动的 loader.log
  应出现这两行（本档 loader.log 是修复前二进制）。
- `loader/src/tx.rs` 护栏规则修订：只拒绝 `floor = base & !(size-1)` 为 0
  的目标（D#324 形状）；非零 floor 一律放行，floor 窗口包住 BAR0/BAR3 时
  只打印 note。依据即本档反例：`0xc0000000`+11/9 floor 到 `0x80000000`，
  Windows 交付 32G，同 boot SS 事务全绿——旧"必须整除"规则会误杀它。

### 待办（下一轮实机）

1. ~~冷启动确认 `PLATFORM-FIT-OS`~~ **已做（round 3 冷启动 log）**：EFI 时
   host aperture 只有 289 MiB + 256 MiB，OS 计划把 `10/9` 压到 8/2、256 MiB
   `limit=WindowTooSmall`——EFI 侧无法预测 OS 最终池；默认必须 `log`
   （`enforce` 会误杀已证 32G 配方）。结论已写回
   [platform-window-preflight.md](../../platform-window-preflight.md)。
2. ~~S4 判别的空白①（双解锁态休眠 → 无 rebar 盘恢复）~~ **2026-12-12
   已做**：单 rebar 冻结态 → 纯 read 恢复死、→ 单 rebar 恢复活；
   SS+rebar 冻结态 → 纯 read 也死。本档“双解锁态休眠 → 双解锁恢复”
   的挂死结论不变，但归因已从“rebar 冻结态”改为“恢复 boot 的
   SS+rebar 组合/状态切换”，见
   [tu106-s4-hang-static](../tu106-s4-hang-static/README.md) §4.7。
3. warm/resume 门**已在 round 3 实测：未拦截**（详见下节）。PMCSR 门在这台
   机器上不可用；下一步靠 preserve-log 拿恢复 boot 原始 log 定谳。

## round 3（2026-12-10 晚）：warm 门未拦截 + preserve-log 落地

- 配置：H 盘新 TX（含门）+ `rebar = 10/9` + `rebar_then_tx`；当前双解锁态
  休眠 → U 盘恢复 boot。
- 结果：恢复 boot 仍然写出 `10/9`（双解锁）并挂死；**没有 `REBAR: REFUSED` /
  非 D0 行**。恢复 boot 的 log 随后被一次冷启动（热启动进不了 setup，被迫
  同盘启动）覆盖——旧文档的"同会话别重试"在**日志层**也成立：下一次同盘
  启动就是覆盖者。
- 旁证（覆盖者冷启动 log）：
  `REBAR: entry PMCSR=0x0008 state=D0 - cold-POST shape`——冷启动是 D0 符合
  预期；说明门代码路径确实执行了。恢复 boot 没触发门只有两种解释：(a) 恢复
  boot 的 PMCSR 也读 D0（S4 恢复时固件重 POST 了 GPU），(b) 该 boot 没跑
  loader。两种都指向"PMCSR 不是这台机器的 resume 判据"。
- **preserve-log 调试臂已实现并部署**（`tx-preserve-log.txt` / ini
  `preserve_log`）：开机创建新 log 前把旧 `\loader.log` 重命名为
  `\loader-YYYYMMDD-HHMM.log`（同分钟 `HHMMSS` 重试）。时机选开机、不选
  事务末尾：末尾钩子在挂死时不可达，且开机时卷刚挂载、无打开脏句柄，重命名
  只是 `SetInfo(FileName)` 一次目录项更新（EDK2 实现为删旧+建新 dirent，
  唯一风险是根目录满；失败退回原删除行为）。QEMU/OVMF 双启动验证（内容
  byte 级保留、连续 boot 互不覆盖、同分钟重试在案）：
  [preserve-log-qemu-smoke](../preserve-log-qemu-smoke/README.md)。
- 下一轮判据（恢复 log 里看）：
  - 有 `REBAR: entry PMCSR=0x… state=D0` + pair 写 → 门不触发、S4 恢复是
    D0 入口；PM 判据作废，需要状态型判据（例如进 rebar arm 前先读
    FEAT PLM/SS：已是目标值=被恢复的解锁会话）。
  - 有 `REBAR: REFUSED ... state=Dx` → 上次未拦截是旧二进制/未跑到；门可用。
  - 完全没有新的 loader.log 时间戳 → 恢复 boot 没跑 loader（空白①的
    另一半：挂死来自冻结态 + Windows resume，与 loader 无关）。
