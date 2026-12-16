# `\tx.ini` — 可选聚合配置（issue #290）

> 状态：**实验性新面**（feat-tx-ini 分支）。marker 文件仍是完全有效的配置方式；
> `\tx.ini` 是可选的收纳层，不引入任何新行为，只改变"怎么写配置"。

## 一句话

把盘根十几个零字节/单行 marker 文件收进一个 `\tx.ini`。没这个文件 = 与从前
逐位相同；有这个文件 = 同名臂以 ini 为准；**两处同时设同一臂 = 拒绝引导**
（日志逐行列出冲突，删掉一边再跑）。

## 语法

- 编码：UTF-8（带不带 BOM 都行）。**UTF-16 会被拒绝**并提示重存（记事本
  "另存为"选 UTF-8 或 ANSI）。
- 行尾：CRLF / LF / CR 均可；`#` 或 `;` 开头为注释。
- 布尔臂：`key` 单独一行 = 开；`key = true` / `key = false` 亦可。
- 值臂：`key = value`（等号两侧空格随意）。
- 列表臂（`ignore_key` / `input_reset` / `gop_hide`）：**同键多行**，每行一条，
  语义等同 marker 的"每行一条"。
- 错误处理：解析/取值错误（拼错键值、越界、重复键、UTF-16）= **拒绝引导**，
  GPU 零写入，`INI-REFUSED:` 行给出文件名+行号；未知键 = `INI-WARNING:`
  警告后继续（台架旋钮故意不进 ini，见下）。文件上限 64 KiB。

## 键表

### 归并族（多 marker → 一键）

| 键 | 取值 | 替代的 marker |
|---|---|---|
| `output` | `normal` / `quiet` / `ultrafast` | `tx-quiet.txt`、`tx-ultrafast.txt` |
| `log_commit` | `full` / `lines` / `off` | `tx-log-commit.txt`、`tx-log-commit-lines.txt` |
| `reconnect` | `on` / `off` | `tx-no-reconnect.txt` | off=跳过 native-GOP 重建，暗交棒；**默认 on，rebar 臂激活时默认 off**（对写+重连=已证 Code 12 族） |

> **staging 不是键（2026-11-25 终态）**：自动重试梯（booter 侧 STAGING-FALLBACK、
> FWSEC 侧 FWSEC-FALLBACK）端到端拥有带选择权，无任何手动档。三个历史 marker
> （`tx-low-staging.txt`、`tx-fwsec-high-staging.txt`、`tx-fwsec-vram-staging.txt`）
> 全部退役（零探测，盘上惰性）——VRAM 预设的唯一收益（省一次失败尝试 + 一次
> 函数级 FLR）发生在 GOP 已断、屏幕已黑的窗口内，操作者无感知。

> **退役（2026-11-25）**：legacy 递归重连路径整体删除，`tx-reconnect-legacy.txt`、
> `tx-reconnect-nonrecursive.txt`、`no-reconnect.txt` 一并退役；同轮退役的还有
> `tx-stop-on-failure.txt`（失败路径无条件走 emergency FLR + 下一卡）、
> `tx-keep-assets.txt`（资产释放无条件执行）、staging 三 marker（见上）、
> `tx-meta-in-vram.txt`（#89 证伪轴）、`tx-sec2-c-load.txt`（#17/#62 C 参照火，
> 连函数删除）、`tx-sec-base.txt`/`tx-bootvec-sec.txt`（nsstub 摆位季）、
> `tx-no-bridge-master.txt`（BME 使能无条件）、`pre-flr-on.txt`（pre-FLR 实验
> 完结，kernel-matching 流终胜，函数删除）、`tx-accept-warm-wpr2.txt`（温 WPR2
> 逃逸口；宪法正确恢复=断电）、`tx-require-d0.txt`（warm 入口的响亮日志+强制
> D0 读回即是现场分辨）、`tx-sbr-gpu.txt`（SBR 内建进所有 rebar 臂——XVE 页
> reset-gated 是硬前提不是旋钮；纯解锁 boot 的事务内 SBR 实验臂同轮退役）。
> 全部零探测、盘上惰性。
> legacy 重连退役依据：早于 native-GOP 重建默认（v2.1.10），自带 #35/#61
> 递归死锁家族与 R7000 DDC-CI 链路未训练形态；#52/D#131 的 nonrec 实证全部
> 早于 native 默认。重建异常的逃生阀现在是 `reconnect = off`（暗交棒，
> bootmgfw 自建控制台，Z170-A 对照已证；rebar 激活时已是默认）。

### 布尔臂（`= true` 可省略）

`no_log`、`no_console`、`preserve_log`、`dry_run`、`agitate_only`、`agitate_stage`、`fwsec_only`、`exit_fw`、
`relock`、`force_continue`、`preload`、`ebs_watch`、`ebs_selftest`、
`host_probe`、`gop_no_reorder`、`rebar_gop`、
`rebar_then_tx`、`rebar_place`、`no_asset_cache`

（`acpi_dump` 键与 `\tx-acpi-dump.txt` 控制臂已于 2026-12-16 移除；原始表
转储行为并入 `acpi_patch = scan` / `\tx-acpi-patch.txt mode scan`，仍只在
CONFIRM=Proceed 之后执行。旧键现在只得到 unknown-key 警告，旧 marker 无效果。）

（逐条语义见 FAQ 的 marker 表对应行；键名 = marker 名去掉 `tx-` 前缀和
`.txt`，`tx-` 族外的 `input-reset.txt` → `input_reset`。）

> 注意：`dry_run` / `agitate_only` / `fwsec_only` / `exit_fw` 是**四个独立布尔**，
> 不是单选 `mode`——marker 世界的合法组合（如 dry-run + exit-fw）必须原样
> 可表达。
>
> **`preserve_log`（2026-12-10，调试臂）**：有这个臂时，每次开机在创建新
> `\loader.log` **之前**，把上一 boot 的 `\loader.log` 重命名为
> `\loader-YYYYMMDD-HHMM.log`（同一分钟重名则退到 `HHMMSS`；没有上一份则
> 记一行"nothing to preserve"）。选**开机时点**而不是事务末尾：事务挂死
> 永远到不了末尾钩子（而挂死正是这个臂要留证据的场景）；开机时 FAT 卷刚
> 挂载，没有任何打开/脏的句柄，重命名只是 `SetInfo(FileName)` 一次目录项
> 更新，关句柄提交后即完成，不搬文件数据。EDK2 FAT 的 rename 实现是"删旧
> dirent + 建新 dirent"，唯一风险是根目录写满导致旧日志丢失（本盘远未满时
> 不发生）；重命名失败则退回原来的"删除旧日志"行为，不会让本次开机无日志。
> marker `\tx-preserve-log.txt` 与 ini 键等价。
>
> **`rebar_gop`（明交棒，2026-12-16 台架实锤）**：`rebar_then_tx` 下单独
> `reconnect = on` 是空转——rebar 臂的 detach 先断开了固件 GOP 子句柄，
> 事务 claim 再做 detach 时 `target_gop_seen=false`，tx 尾重建被守卫跳过。
> 加 `rebar_gop` 后 rebar 臂在 pair 读回后先跑 native-GOP 重建（恢复 console
> 并留下 `on_target=true` 的 GOP 子句柄），随后的解锁事务 tail 重建才会执行。
> 明交棒配方 = `rebar_place_at` + `rebar_then_tx` + `rebar_gop`
> （`reconnect = on` 保留）。Z170-A + TU106 32G 高位明交棒首次成功，
> 证据 [rebar-place-bench-1216](evidence/rebar-place-bench-1216/README.md)。

### `agitate_stage`（D#297 手术元素消融阶梯，诊断 profile 专用）

`full` / `no_bridge_bme`（-桥 BME，rc7 已证伪臂，复现锚）/ `no_endpoint_command`
（-GPU COMMAND 写，IO|MEM|BME 不动卡，BAR 读预期 garbage）/ `no_dma`（-DMA
churn）/ `disconnect_only`（只做断连：GOP 目标句柄+PCI 句柄，无 claim/COMMAND/
DMA/BME/重建；**rc10 起每次断连前后打全量协议引用计数清单**——逐驱动 open
信息 + 所属镜像 base+size，即 Stop() 伤亡名单，H-CM vs H-Stop 判别读数）/
`no_disconnect`（rc10 新增，**claim-first**：-全部 DisconnectController 调用，
EXCLUSIVE claim 直接打在未动驱动栈上；claim 被 BLOCK 时打阻塞者清单并中止——
不回退到断连，回退等于重新引入被测调用路径；native-GOP 重建随断连一起 held
OUT；活 = "断连是 claim 前置"在该机上被证伪）。每级都是完整手术的
leave-one-out（disconnect_only 除外=最小臂）；全部零 GPU 写。与 `agitate_only`
同设=INI-REFUSED（二义性拒跑）；本键为 ini-only（无 marker 双胞胎，诊断
profile 专用）。

### 值臂

| 键 | 值 | 替代的 marker | 严格性 |
|---|---|---|---|
| `i_know_what_i_am_doing` | 秒数 0..=30（裸键 = 默认 5） | `i_know_what_i_am_doing.txt` | ini 严格（marker 宽松钳制） |
| `chain_target` | EFI 路径 | `chain-target.txt` | 站点解析不变 |
| `prom_sha256` | 64 位十六进制 | `tx-prom-sha256.txt` | 站点解析（不符 = 拒） |
| `select_bdf` | BDF | `tx-select-bdf.txt` | 站点解析 |
| `fb_gb` | GiB 1..=64 | `tu10x-fb-gb.txt` | ini 严格 |
| `native_gop` | 卷上 GOP 模块路径 | `tx-native-gop.txt` | 站点探测 |
| `flush_lines` | 0..=4096 | `tx-flush-lines.txt` | ini 严格 |
| `rebar` | `read` / `scan` / `<target>/<advertise>`（如 `11/9` 或人类可读 `2GB/32GB`；两侧可写 `size_idx` 或 `MB`/`GB` 尺寸：左=选定孔径、右=广告顶档；**恒斜杠形，0=该侧不写，`0/0`=整臂跳过**；裸 `11`/半斜杠拒跑） | `tx-rebar.txt`、`tx-rebar-read.txt`、`tx-rebar-scan.txt` | ini 严格（target 0..=19，advertise 0..=15）。**SBR 内建**：所有 rebar 臂自动先跑纪律窗 SBR（XVE 页 reset-gated，无 SBR=硬死锁），`sbr_gpu` 臂已随内建化退役。**`read` + `rebar_then_tx`（2026-12-10）**：rung-0 只读探针跑完后不再交棒，而是落入**原样的解锁事务**（探针零 rebar 写）——同 boot 既测 rebar 只读面又保留 SS 解锁；单独 `read` 仍是"探针后直接交棒"。TU106 实测绿：四个 XVE MMIO 读全存活且与 SAMPLE 逐位一致，SS0/SS1 与终态不变（[证据](evidence/tu106-rebar-read-tx-1210/README.md)）。**基址对齐（2026-12-10 修订）**：可用尺寸受 BAR1 基址的最大 2 的幂因子约束，但规则不是"必须整除"——两条 rebar 路由（`mmio`/`ecam`）在**任何写之前**读 BAR1 base（cfg `0x14`/`0x18`），计算硬件 floor `base & !(size-1)`，**只拒绝 floor==0**（D#324 `0x50000000`+2G：BAR 变未分配、交棒挂死；广告与控制器均零写）。floor 非零一律放行：Z170-A 现场 `0xc0000000`+11/9 floor 到 `0x80000000`，Windows 仍交付 32G 且同 boot SS 事务全绿（整除反例；旧规则会误杀已证配方）。floor 窗口包住本卡 BAR0/BAR3 时只打印 note 不拒绝，被遮挡的 BAR0 由事务第一次 READBACK 抓住。**平台窗口预检（2026-12-10，Stage A）**：claim/SBR 之前新增只读预检——父桥 64-bit prefetch 窗口（config `0x24`/`0x26`/`0x28`/`0x2c`，权威；**低 4 位是 64-bit 标志，按 `0xfff0` 掩码解码**，否则窗口整体上移 4 GiB）、ACPI `_CRS` 提示、PCI 占用与 BAR1 基址因子一起进 `reswin` 计划器，打印 `PLATFORM-WINDOW`/`PLATFORM-BRIDGE`/`PLATFORM-ROOTBRIDGE`/`PLATFORM-ACPI`/`PLATFORM-FIT`/`PLATFORM-FIT-OS`/`PLATFORM-LIMIT`。需求按**广告最大档的对齐窗**计算（不是 select）；static（已分配窗口）与 OS（host aperture，`PciRootBridgeIo` 描述符，允许重放置）两个计划分开。**注意 EFI 时这些描述符仍是当前分配，不是容量**（Z170-A 实测 OS 计划把 `10/9` 压到 256M/`WindowTooSmall`，同一 boot 的 Windows 仍交付 32G）——预检固定只读。拒绝码与算法见 [platform-window-preflight.md](platform-window-preflight.md)。（旧 `rebar_fit` 键与 `\tx-rebar-fit-enforce.txt` 已于 2026-12-16 移除；预检固定只读，旧键/旧 marker 无效果。）**warm/resume 门（2026-12-10）**：pair 写之前**只读** PM 能力 + PMCSR；非 D0 入口（休眠恢复/快速启动交接）打印 `REBAR: REFUSED ... state=Dx` 并**零写**放弃 pair（rebar-only 则直接交棒；`rebar_then_tx` 仍会跑事务，其 `pm_preflight` 自行 force D0）。依据（2026-12-13 修正）：旧轮 (SS+rebar→SS+rebar) S4 曾硬挂死，但 rebar-7 在 10/9 正常态已有连续活例、WSL/GPU-PV 后死 n=1；门仍只对 PMCSR 非 D0 生效，不能当通用 resume 判据。**D#324 2026-12-07 现场**：低基址（`0x50000000`）下 `8/9`/`8/6` 安全不挂但设备管理器 Code 43（4G 以下空间不足，Windows 不搬）；BIOS 隐藏项 `Above 4GB MMIO BIOS assignment`（独立于 `Above 4G Decoding`）开启后 BAR1 到 `0x6000000000`，`11/9` 正常工作并由 Windows arbiter 扩到 32G（size_idx 15）；`15/9` 仍交棒失败——**EFI 侧 target 别直接设 15**，用 2G target + 广告 9（9+6=idx15）让 OS 接球 |
| `rebar_force` | 布尔（裸键/`true`） | `tx-rebar-force.txt` | **诊断臂**：强制跳过 `tx-rebar` 的整除/floor 判据，包括 D#324 的 `floor==0` 形状；日志打印 `REBAR: FORCE`。仅用于隔离判据；可能挂死，挂了完全断电、不在同会话重试。无 `rebar` 臂时无效。**注意**：`rebar_fit` 已移除（2026-12-16），本键不承担预检收档职责 |
| `rebar_route` | `mmio` / `ecam` | `tx-rebar-ecam.txt` | — |
| `rebar_expand` | 布尔（裸键/`true`） | **无 marker（刻意 ini-only）** | **Stage B 扩窗档（2026-12-16，#335；单独开启即隐含 move+expand，无需同时写 `rebar_place`）**：在 `rebar_place`（`\tx-rebar-place.txt`，窗口内搬基址，零桥写）之上，允许**改写父根口 prefetch 窗口寄存器**（`0x24`/`0x26`/`0x28`/`0x2c`，disable-first 写序）把窗口扩到容纳目标孔径。ceiling 只认两源：EFI root-bridge 描述符 / High 置信 `_CRS` 池——都是**已分配值不是容量**（Z170-A 289M 教训），自动档只会保守欠扩，读不到即 fail-closed 拒绝（退回 move 档）。舞步（暂存→关 GPU MEM/BME→关桥 MSE→写窗→写 BAR1 先高后低→逐项读回→复 decode；任一失败全量回滚并验证，回滚验证失败**停机不进 Windows**）在 **SBR 后、XVE pair 前**执行——pair 读到的已是新基址，尺寸选择写永远不会制造越窗解码（#335 `9/7+` 硬死锁形状就此消除）。多层桥链只放 move（扩窗仅限父口为链上唯一桥）。拒绝 = 整臂零 XVE 写。无 `rebar` 臂时无效。算法与现场数据见 [platform-window-preflight.md](platform-window-preflight.md) §8 |
| `rebar_place_at` | `<base>/<len>`（**每侧为字节数**：`0x<hex>` 或人类可读 `<十进制>GB` / `<十进制>MB`，二进单位 1GB=2^30、1MB=2^20；非零不溢出）。例：`128GB/64GB` = `0x2000000000/0x1000000000` = base 128 GiB / len 64 GiB → ceiling `[0x2000000000, 0x2fffffffff]`；不是目标 BAR1 基址也不是孔径大小 | **无 marker（刻意 ini-only）** | 操作者**钉死的 host 解码池**（扩窗 ceiling）：EFI 读不到容量而现场已证时的手工通道——只钉该机系统内实测过的 64-bit MMIO 池（见下方“别照抄”说明；Z170-A 实测 64G @ `0x2000000000`，故可写 `128GB/64GB` 或 `0x2000000000/0x1000000000`）。设置即隐含 place+expand 两档；实际只把窗口扩到覆盖目标孔径 + 被迁兄弟 BAR 所需（本例 32G 孔径 → 窗口 `[0x2000000000, 0x28020fffff]`）。**钉硬件不解码的窗口 = BAR1 进黑洞**（配置读回仍会全绿——读写走 BAR0——失败只在 Windows 枚举时表现为 Code 12/43/A5/黑屏，CSMWrap 先例）。拒绝/回滚纪律同 `rebar_expand` |
| `acpi_patch` | `scan` / `patch` / `all` / `D3` / `GC6`（`d3`/`gc6`/`ALL` 大小写均可；旧 `auto` 已移除并拒收） | `tx-acpi-patch.txt`（**门控不替代**——文件仍是描述符载体，键只钉档位；`all`/`D3`/`GC6` 档可用仅含对应 `mode` 行的空描述符文件开启） | 键与文件在臂点语义合并：`scan`+无文件=只读档照跑（扫描不需要内容；扫描同时把原始 DSDT/SSDT + 关键词索引转储到 `\acpi\`，仍在 CONFIRM 通过后执行）；`patch`+无文件=拒（写档需要描述符）；`all`+无文件=描述符-free 全靶写档（强 `_ADR` 锚 → classify 规则 a/b/c 全靶）；`D3`+无文件=消融档，只打 D3/断轨靶（rule-a `PowerResource._OFF` + rule-b 断轨助手，跳过 rule-c `GC6I`）；`GC6`+无文件=消融档，只打 GC6 靶（rule-c `GC6I`，跳过 rule-a/b）；三档默认**整方法 `Return(0)+NoOp`**（`acpi_patch_method = full_nop`），可选 `arm_seg` 分支调用边手术；均强 `_ADR` 锚 only、全表先验后写、读回/回滚；键档位与文件 `mode` 行不一致=拒（零表写零 GPU 写，`ACPI-PATCH: INI-REFUSED` 日志行）。刻意**不进** marker 冲突表——与归并族不同，键和文件合法共存（`acpi_patch = patch` + 描述符文件；`acpi_patch = all` + `mode all` 空描述符文件） |
| `acpi_patch_method` | `full_nop`（默认）/ `arm_seg` / `arm_seg:<SEG>[,<SEG>...]`（4 字符 ACPI NameSeg 调用者列表） | 无 marker（ini-only） | 仅作用于描述符-free 的 `all` / `D3` / `GC6` 写档（`scan`/`patch` 不受影响）。`full_nop` = 既有整方法 `Return(0)+NoOp` 基线。`arm_seg` = L1 调用边手术：保留断轨原语方法体，只把目标方法的独立零参调用语句等长换成 NoOp。**裸 `arm_seg` 默认自动 call-graph 选臂**（`_EJ0`..`_EJ9` 且位于强 `_ADR` 锚下的显式 eject 方法及其调用闭包中的方法视为 explicit，保留其调用边；其余调用边视为 ambient 并裁剪）；开发者可用内联 `arm_seg:_OSC,VDOF,...` 或独立 `arm_seg = _OSC,VDOF,...` 键（独立键在未写 `acpi_patch_method` 时隐含 `arm_seg`；与显式 `full_nop` 冲突 = 拒）钉死调用者 NameSeg 列表，只裁这些调用者的目标调用边。任一选中靶没有可裁调用边、调用图解析失败/歧义/超 cap、或总 edit 超 `MAX_EDITS` = 全拒零写入（fail-closed）；仍遵守强锚、先验后写、读回/回滚、仅 CONFIRM 后执行。`arm_seg` 无法删 ACPI 核心隐式 `PowerResource._OFF` 触发（无调用语句），也不能解决共享状态副作用 |
| `arm_seg` | 逗号分隔 4 字符 NameSeg 列表（如 `_PS3,VDOF,NVJT`；每项首字符 `A-Z`/`_`，其余 `A-Z`/`0-9`/`_`） | 无 marker（ini-only） | `acpi_patch_method` 的独立列表键（等价于内联 `arm_seg:<列表>`，两者同时给 = 拒）。未写 `acpi_patch_method` 时隐含 `arm_seg` 档；显式 `acpi_patch_method = full_nop` + `arm_seg` = 拒；空项/重复/非法 NameSeg = 拒；裸 `arm_seg` 或缺值 = 拒 |
| `wpr` | `small` / `big` | `tx-small-wpr.txt`、`tx-big-wpr.txt` | ini 严格（枚举两值；与本表两 marker 任一同设 = 拒）。**语义（2026-11-30 起）**：small-WPR（960 KiB heap，Cyridd 40HX 配方）是 **Turing 默认**——attempt8 legacy 系统内接受（`GSP Firmware=N/A`，TU106 台架）；attempt7 的 GSP-ON 仅 loader 交棒级证据（无系统内 ssdiag，2026-12-02 勘误）。**2026-12-02：small-WPR×GSP 首次系统内测试（六写 stocktail 载荷）拒收；同日 B 轮同栈换 field-proven 10 写 pivot 载荷 → 接受，几何排除，拒收变量=六写载荷终端（首要嫌疑=跳过 `0xD27` PRI 清理）；B' 轮（pivot-6w-nofill `f7cd0778`）系统内绿，写集/`0xD27` 终端均被接受；B''-stackpivot 单变量轮 2026-12-03 系统内绿（`six-stackpivot`，FF38 派发不变 + 完整 `0xD27` 清理）——H2 定谳；small-WPR 可用于 GSP，六写用 `--gate six`（=stackpivot），stocktail 终端勿用**；`wpr = big` / `\tx-big-wpr.txt` 恢复 driver-exact 大堆（TU11x 判别或回归对照用）；`wpr = small` / `\tx-small-wpr.txt` 在 GA/AD 上强制小堆（无实证，实验臂）。两 marker 同时在盘 = 拒跑（loader init 二义检查，ini 机制之外） |

> **尺寸写法（2026-12-16）**：`rebar` 两侧与 `rebar_place_at` 两侧都接受人类可读
> 二进制尺寸 `MB`/`GB`（大小写不敏感；1MB=2^20、1GB=2^30 字节）。`rebar` 左 =
> 选定孔径（`32GB`→select idx 15、`2GB`→11、`512MB`→9），右 = 广告顶档
> （`32GB`→field 9、`2GB`→5；即 `2GB/32GB` ≡ `11/9`，`32GB/32GB` ≡ `15/9`）；
> `rebar_place_at` 两侧是字节（`128GB/64GB` ≡ `0x2000000000/0x1000000000`）。
> 纯十进制无单位仍拒收（防误读）；非 2^n MB/GB 尺寸也拒收。
>
> **`rebar_place_at` 不是通用常数（2026-12-16 分发说明）**：
> `128GB/64GB`（`0x2000000000/0x1000000000`）只是 Z170-A + TU106 台架实测的 64 GiB host 池
> （base = 128 GiB，len = 64 GiB，范围 `[0x2000000000, 0x2fffffffff]`），
> **不要照抄到别的机器**——不同 CPU/主板/BIOS 的 above-4G MMIO 池位置和
> 大小各不相同，钉错地址会把 BAR1 放进硬件不解码的黑洞。其他平台的配置阶梯：
>
> 1. **父口窗口已有对齐空洞（#335 形状）** → 只用 `rebar_place`
>    （`\tx-rebar-place.txt`，move 档，零桥写，**不需要任何地址**）；
> 2. **想按固件/ACPI 自动扩窗** → 用 `rebar_expand`（ceiling 取
>    EFI root-bridge 描述符 / High 置信 `_CRS`；读不到就 fail-closed 拒绝，
>    不会乱选地址）；
> 3. **只有自动源看不到池容量（如本机台架）** 才用 `rebar_place_at`，且必须
>    **逐机测量**：在该机 Windows 里读 PCIe 根复合体/根口的 64-bit
>    “大内存范围”池（设备管理器/系统信息或系统资源树；Z170-A 为
>    `0x2000000000-0x2fffffffff`），并用 `ssdiag --platform-window` 核对
>    父桥当前窗口、占用与 ceiling；把**该机自己池的 base/len** 写进该机
>    `tx.ini`。每台机器一份配置，不要随通用包分发这个值。

### 列表臂

| 键 | 每行格式 | 替代的 marker |
|---|---|---|
| `ignore_key` | 键码（同 marker 每行一键） | `tx-ignore-key.txt` |
| `input_reset` | `usb VVVV:DDDD`（十六进制） | `input-reset.txt` |
| `gop_hide` | `bb:dd.f` / `dddd:bb:dd.f` / `vvvv:dddd` | `tx-gop-hide.txt` |

## 故意不进 ini 的（台架/消融旋钮，marker-only）

`tx-no-canary.txt`、`tx-ptimer-seed.txt`、`tx-no-gsp-halt-gate.txt`、
`tx-no-pm-preflight.txt`、`tx-no-flr.txt`、`tu10x-no-ss.txt`、
`tx-revive-dead-slot.txt`、`tx-revive-force-sbr.txt`、
`gop-disconnect-all.txt`（2026-11-25 自 tx-gop-disconnect 改名——原名没说 ALL）、
`tx-acpi-patch.txt`（内容型——文件本体是补丁描述符或 mode scan/all 标记，不是零字节旗标，见下）

**`tx-acpi-patch.txt`（2026-12-12，#331 混合模式回锁研究；2026-12-15 三档门控 + v2 定位 + 描述符-free 档 all/D3/GC6）**：
交棒前对固件 ACPI 表（DSDT/SSDT）做**内存内同长字节补丁 / 只读分类**的门控臂——
背景、逆向依据与可行性验证见
[hybrid-d3cold-relock-research.md](hybrid-d3cold-relock-research.md) 与
[acpi-autoscan-study.md](acpi-autoscan-study.md)。**档位**（文件可选首行 `mode`；
无文件 / `scan` / `patch` / 描述符-free `all` / `D3` / `GC6`；`auto` 旧档名已在
v2.2.3-acpi.9 移除，遇到即 fail-closed 拒收）：

- **无文件** = 臂惰性（现状不变）。
- **`mode scan`**（只读档）：对运行时活动表集做结构分类（GPU BDF 全路径锚定，
  规则 a/b/c——PowerResource._OFF 锚链 / 每端口多副本恰一份锚定且带 PWRG 证据 /
  GC6I 锚定调用），候选 + 拒绝 + 证据写 `\acpi-scan.txt`（同时进 loader.log）；
  同时把原始 DSDT/所有 SSDT 与关键词索引转储到 `\acpi\`（`dsdt.aml`、
  `ssdt-NN.aml`、`index.txt`——原 `\tx-acpi-dump.txt` / `acpi_dump` 控制臂
  已于 2026-12-16 整体移除并合并到本档；与 scan 一样只在 CONFIRM=Proceed
  之后执行，不再有确认前转储）。**零表写零 GPU 写**；无需 hash 钉（只读）。
  主机侧 `tools/acpi_patch_gen.py --from-scan \acpi-scan.txt` 机械转 v2 描述符。
  GPU 不在/无锚 = 全拒（fail-closed）。**等价 ini 键**：`\tx.ini` 里
  `acpi_patch = scan`——不需要文件也能跑只读档；`acpi_patch = patch` 则必须有
  描述符文件（见上方键表）。报告持久化三级梯（2026-12-15）：报告全文逐行进
  loader.log（`ACPI-SCAN: REPORT` 前缀，log 才是权威证据）→ 根目录
  `\acpi-scan.txt` → `\acpi\scan.txt` 副本（scan 的转储步骤会创建 `\acpi\`）。
  **注意（boot-1 勘误）**：EFI 写入从未失败——boot-1 的报告和 log 在设备上
  活过了后续引导（preserve_log 重命名成功、截断重写成功）；Windows 侧看不到
  是**休眠恢复后卷元数据陈旧**（宿主写的文件可见、EFI 写的不可见；重启或
  DiskGenius 读原始卷即恢复）。log 梯就是为这类文件级不可见兜底的。
  CAND 行自 v2.2.3-acpi.5 起带 `table N` 字段（报告 TABLE 全在前、CAND 在后，
  没有索引则 `--from-scan` 无法归属——首版转换器曾把 CAND 全挂到最后一张表，
  2026-12-15 修复）。**S0 只读预警臂（2026-12-16）**：scan 同时报告强 `_ADR`
  锚下 `_EJ0`..`_EJ9` 的 explicit call-graph：`CALLER target ... class=explicit|ambient`
  逐靶标注 caller、`EXPLICIT EDGE` 列出根边/触靶边、`EXPLICIT CHECK target ...
  crossed=true|false` 说明 explicit 路径是否穿靶、`EXPLICIT RESULT: no conflict
  ... bypasses ...` 报告绕过（Y9000K 三靶 `crossed=true` 并输出
  `WARN HOTSWITCH: ... hot-switch to iGPU may FAIL under full_nop baseline`
  及 `ACPI-SCAN: WARNING:`；G614JV `_EJ0 -> PEG1.POFF` 绕过 `PXP_._OFF`/`GC6I`，
  `crossed=false` 且无 WARN）。描述符-free 写档在 `full_nop` 命中 explicit
  靶时也会打印 `ACPI-AUTO: WARNING: HOTSWITCH ...`（不阻止写入）。
- **`mode patch`**（或缺省 mode 行 = patch，向后兼容全部已发描述符）：写档——
  整表 SHA-256 钉死身份（不符 = 拒，零写入）；edits 两种形态：

  ```text
  mode patch
  table SSDT AdlP_2MR
  sha256 <64 位十六进制：目标表全表 SHA-256>
  edit <表内偏移，0x.. 或十进制> <旧字节 hex> <新字节 hex>     # 偏移形态（原始）
  edit method _OFF parent PXP_ pick 6                          # v2 定位形态（无偏移）
  edit call POFF in VDOF via PEG1                              # L1 调用边形态（只见下）
  ```

规则（写档）：所有 edit 先验后写（偏移形态验旧字节；定位形态按结构规则
解析方法体——歧义/缺失即拒；调用边形态解析 `CALLER` 方法 TermList 中独立
零参 `CALLEE()` 调用语句并把 NameString 等长填 `0xA3`，支持 `via SEG` /
`caller-parent SEG` / `caller-pick N` / `pick N` 过滤，表达式调用/带参调用/
未解析独立调用/歧义均拒），旧/新同长（AML 长度前缀纪律），表头与校验和
字节（偏移 9）不可编辑（校验和由 loader 重算）；定位形态的新字节 =
`Return(0)` + NoOp 同长填充（调用边形态 = 全 `0xA3` NoOp）。写后**读回验证**（新字节在位、签名未动、全表
校验和为零）是唯一成功判据，失败即回滚并响亮记 FAIL。只在 CONFIRM 通过后
执行（TX 相、EBS-WATCH 之前）；效果易失（表每次引导从 flash 重建，每引导
重放），与 gsetupmod 的持久 setup 写方向相反。TU106 真机验证阶梯（
2026-12-15 全绿闭环，[tu106-scan-redo-1215](evidence/tu106-scan-redo-1215/README.md)）：
OVMF 三档冒烟（[acpi-patch-tiers-ovmf](evidence/acpi-patch-tiers-ovmf/README.md)）
→ TU106 scan 轮（报告点名 PG00._OFF，1 靶 23 notes，与 sim 金标一致）
→ TU106 patch 轮（locator 真机首秀：`edit method _OFF parent PG00 pick 1`
自解析到同一体窗 0x5df..0x5f9，读回验证 FINAL 1/1）。
- **`mode all` / tx.ini `acpi_patch = all`（描述符-free 全靶档；`v2.2.3-acpi.6` 的旧 `auto` 档在 v2.2.3-acpi.9 改名 `all`，旧 `auto` 已移除）**：
  描述符-free
  写档——同引导内 loader 自己扫表 → 强 `_ADR` 锚门（弱锚/无锚永不写，只读
  scan 档仍可看）→ 复用规则 a/b/c 分类 → 默认每靶合成同长 `Return(0)+NoOp`
  edit（`acpi_patch_method = arm_seg` 时改为 L1 调用边 NoOp 手术，见下）→
  **全部目标表先 `verify_edits`（旧字节+越界）通过后才开始写** → 逐表
  `apply` + 读回（新字节+签名+校验和）→ 任一失败把本 boot 已改表全部回滚并
  验证；靶数超 `MAX_EDITS`/触顶 `MAX_TARGETS`、同表字节重复候选、体窗非法
  （<2 B 或 >1024 B）或表内体窗重叠 = 全拒零写入。日志前缀沿用 `ACPI-AUTO:`
  （`tier armed` / `TABLE[i]` / `CAND` / `NOTE` / `REFUSED` / `PASS` / `FINAL`），
  不写 `\acpi-scan.txt`（日志即证据）；`mode all` 文件不允许任何 `table`/
  `sha256`/`edit` 行（fail-closed）。仍在 CONFIRM 通过分支内执行、易失每引导
  重放。OVMF 冒烟（接线/拒绝路径）见
  [acpi-auto-ovmf](evidence/acpi-auto-ovmf/README.md)；正向写路径宿主测试
  （TU106 9 表金标 + 合成表幂等回读）见 `sim/tests/acpi_scan.rs`。G614JV
  真机单引导首测**一次成功**（2026-12-15：19 表 2 靶 → 双 PASS 读回 →
  `FINAL 2/2`，结果表哈希与描述符轮逐位一致；
  [ad107-28e0-auto-first-1215](evidence/ad107-28e0-auto-first-1215/README.md)）。
- **`mode d3` / `mode gc6` / tx.ini `acpi_patch = D3|GC6`（消融档，v2.2.3-acpi.8）**：
  两档都是描述符-free 写档（同 `all`：强 `_ADR` 锚、先验后写、读回/回滚、
  日志前缀 `ACPI-AUTO:`，不写 `acpi-scan.txt`，仅 CONFIRM 通过后执行、易失重放）：
  - `d3` = 只应用 rule-a/b D3/断轨靶（`PowerResource._OFF` 与 rule-b 断轨助手），
    不产生 rule-c `GC6I` 编辑；无该靶时零写入并记 NOTE。**现场结果
    （2026-12-15，G614JV，业主判读）：D3-only 档为 positive——解锁成功**
    （[ad107-28e0-d3-only-1215](evidence/ad107-28e0-d3-only-1215/README.md)）。
  - `gc6` = 只应用 rule-c `GC6I` no-op 靶；不生成 rule-a/b（`_OFF`/断轨助手）
    编辑，故 D3cold/断轨方法保持原厂实现。
  - 实机使用时若盘上仍有旧 `\tx-acpi-patch.txt`（含 `mode patch` 或已移除的旧 `mode auto`），
    先删除或改成与 ini 一致的 `mode all` / `mode d3` / `mode gc6`，否则 `INI-REFUSED` 或解析拒收。
  - 用途：在 `all` 全靶基线上做“纯 D3/断轨”“纯 GC6”单变量现场
    消融；`all` 为全靶描述符-free 档（全 classify 靶 no-op，与 v2.2.3-acpi.6 逐位一致），
    默认（无 ini 键/无文件）仍为惰性。
- **`acpi_patch_method = arm_seg`（L1 调用边手术，2026-12-16；`all`/`d3`/`gc6` 共用）**：
  默认 `full_nop`（上述整方法 no-op）。改为 `arm_seg` 后，目标方法体保留原厂
  实现，只对分类靶的**独立零参调用语句**做等长 `0xA3` NoOp（`edit call` 同一
  合成/验证/回滚引擎，区别只是自动生成 edit 而非描述符）：
  - 裸 `acpi_patch_method = arm_seg`：加载器自动构建调用图，把位于强 `_ADR`
    锚下的 `_EJ0`..`_EJ9` 显式 eject 方法及其调用闭包标为 explicit；这些方法
    对靶的调用边全部保留（Y9000K 实测：`_EJ0 → PXP._OFF → POFF` 与
    `PXP._OFF → GC6I` 保留），其余调用边（`_OSC`/`VDOF`/`_PS3`/驱动 DSM 等）
    作为 ambient 裁掉。实现只跟随独立零参调用语句（含表达式 inv 边用于显式
    闭包），并过滤与 `External(..., 非 MethodObj)` 同名冲突的伪 MethodOp。
  - 开发者显式列表：`acpi_patch_method = arm_seg:_PS3,VDOF,NVJT`（内联）或
    独立 `arm_seg = _PS3,VDOF,NVJT` 键；只裁列表内调用者方法（按方法名
    4 字符 NameSeg 精确匹配）对靶的调用边，其余全部跳过。
  - fail-closed：任一靶过滤后没有可裁调用边（例如全部调用都在 explicit 路径、
    或列表未命中该靶）、调用图方法解析失败/歧义、超 cap、或总 edit 超
    `MAX_EDITS` → 整个 plan 拒绝、零表写；仍走强锚门、全表先验后写、逐表
    读回、失败全 boot 回滚，且仅 CONFIRM 通过后执行。易失、每引导重放。
  - 边界：`arm_seg` 只删调用边，**无法**删 ACPI 核心隐式触发的
    `PowerResource._OFF`（`_PR3` 资源回调没有调用语句），也不处理
    `M239`/`HTPL` 等共享状态副作用；它降低整方法 no-op 的误伤面，不保证单靠
    它解决混合本热切换，仍需逐机消融。

这些只在 evidence 指引里点名出现；写成 ini 键会得到 unknown-key 警告。
零字节文件本身就是"你得知道它存在才能设"的使用门槛，保留。

`tx-no-flr.txt` 三系语义（2026-12-01 定谳）：20 系**必须不 FLR**（Turing
FEAT PLM 不活过 FLR，loader 对 Turing 无条件跳过——此 marker 在 20 系盘
无效果也无需放）；30 系**必须 FLR**（B7：no-FLR 架构性不可达——已发射的
heavy-secure SEC2 只能被 FLR 或断电停止，ga10x 上仅取证/消融用，交棒会
失败）；40 系**均可**（不 FLR 时 Windows 驱动 init 自行 FLR 该 function
救回，#99：AON 解锁活过驱动发起的 FLR）。

## 示例

最小武装盘：

```ini
i_know_what_i_am_doing = 5
```

TU106 合并交付形态（SS 解锁 + BAR1 32G 同 boot，对应 marker 组合
`tx-rebar.txt`=11/9 + `tx-rebar-then-tx.txt` + `tx-no-reconnect.txt`；
SBR 无需单独 marker——2026-11-25 起 SBR 内建进所有 rebar 臂，旧
`sbr_gpu` 键与 `tx-sbr-gpu.txt` 已随上方退役节删除，残留文件/键零效果）：

```ini
i_know_what_i_am_doing = 5
rebar = 11/9
rebar_then_tx
reconnect = off
```

诊断臂：`rebar = 11/9` + `rebar_force`（或 `\tx-rebar-force.txt`）强制跳过
整除/floor 判据，用于隔离“判据 vs 平台”；它会把 D#324 的 `floor==0`
挂死形状也放行，日志出现 `REBAR: FORCE`。挂了完全断电，不在同会话重试。

已验证机器的快速诊断盘：

```ini
i_know_what_i_am_doing
output = ultrafast
```

## 实现说明

- 解析器/模式表在 workspace 成员 `txini/`（no_std + alloc，romcore 模式），
  host 测试直接跑真码（20 用例：BOM/编码/行尾/重复键/冲突/越界/rebar 形状）。
- loader 侧 `loader/src/config.rs`：boot 最先 `config::init()`（logger 之前，
  静默采集），logger 起来后回放 `INI-WARNING:` / `INI-REFUSED:`；拒绝 =
  GPU 零写入、交回固件 boot manager。
- 内容臂的 ini 值重组为 `\n` 连接的字节流喂给**原有站点解析器**——两套
  配置方式共享同一套语义判定，不存在第二套解析。
- 冲突检测在 `txini::resolve` 内以 marker 探测闭包注入，与固件 I/O 解耦。
