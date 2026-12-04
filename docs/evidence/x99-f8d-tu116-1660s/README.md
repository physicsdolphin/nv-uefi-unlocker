# X99-F8D + GTX 1660 SUPER (TU116 `10de:21c4`)：ssdiag 0.8.22 / 0.8.23 只读扫描

2026-12-05，`ssdiag inventory`（v0.8.22 与 v0.8.23，只读，无管理员、无驱动）在一台
X99 台式机上完成的两次双卡扫描。目标是 **GPU 2 = 零售 GTX 1660 SUPER（TU116，
`10de:21c4`，SUBSYS `37971462`，BDF `82:00.0`）**；GPU 1 是同机的 Tesla P100
（`10de:15f8`），属于 `tu10x/ga10x/ad10x` 之外，本档案不作分析（其 config space
两轮都不读）。

原始输出逐字保存在 [`ssdiag-inventory-0822.txt`](ssdiag-inventory-0822.txt)
（979 行）、[`ssdiag-inventory-0823.txt`](ssdiag-inventory-0823.txt)（984 行）与
[`fuse-window-0823.txt`](fuse-window-0823.txt)（887 行，`--fuse-window` sweep 段）。

## 条件

- 平台：HUANANZHI X99-F8D PLUS（AMI BIOS 5.11，2023-12-12）+ Xeon E5-2699 v3，
  16 GB（2×8 GB DDR4-2133），Windows 11 25H2 26200.9550。
- 系统态：Secure Boot off、HVCI off、vulnerable-driver blocklist off；USB4 两个服务
  Start=0 但无 USB4 devnode（X99，无该硬件）。
- 显示：1660 SUPER 是显示卡（BAR0 16 MiB @ `f8000000`，BAR1 256 MiB @
  `0x387c10000000`）；P100 无输出。
- 驱动：1660 SUPER 用 `30.0.14.7212`（472.12，2021-09-13），`EnableGpuFirmware`
  未设（LEGACY）；`EnableRuntimePowerManagement` 未设（驱动默认允许 runtime D3）。
- **读点**：驱动已绑定、卡 D0 的在线读（与 `tu104-1e89` 的 ioread32 档案同类），
  不是 pre-driver 冷采样。熔丝块本身 boot-static，故数值应等于冷值；速率选择器
  （SS0/SS1/READOUT）是运行时寄存器，只能代表"本 boot 驱动接管后的状态"。
- 本轮**没有跑任何事务**，`NOT_UNLOCKED` / canary `0x0/0x0` 是"从未武装"的默认态，
  不是回锁证据。

## 关键读数

| 寄存器 | 值 | 解读 |
|---|---:|---|
| PMC_BOOT_0 | `0x168000a1` | TU116（die 0x168）A1 |
| PSTRAPS_SET0 0x101000 | `0x00400080` | **BAR1 strap 默认 64 MiB**、BAR0 16 MiB、BAR3 2×BAR0、override_en=0 |
| PSTRAPS_SET1 0x10100c | `0x02013000` | — |
| config-space ReBAR cap @0x0bb0 | BAR1 supported `[256M/128M/64M]`，current **256 MiB**（size_idx 8） | 零售 VBIOS 的 ReBAR 能力声明；256M 是默认窗口，不是扩展后的 aperture |
| WPR2 LO/HI 0x1fa824/28 | `0x1ffffe00` / `0x0` | 空窗口 = 本周期未跑 FWSEC，pre-GSP 冷态 |
| GFW_PLM 0x118128 | `0xffffff8f` | 关闭（stock） |
| GFW_SCRATCH 0x118234 | `0x3ff` | — |
| BSI_SCRATCH15 0x1180fc | `0x641001bf` | — |
| VGA_WORKSPACE 0x625f04 | `0x1` | — |
| MMU_PLM 0x1fa7c8 | `0xbadf5040` | 本 die 上为 PRIV_VIOLATION（不可读），不是锁死/异常 |
| MMU_LOCK 0x1fa82c/30 | `0x1ffffff0` / `0x0` | — |
| GSP CPUCTL/EXCI | `0x60` / `0x2311` | GSP falcon 停住、无固件运行 |
| SEC2 CPUCTL/EXCI/MBOX | `0x60` / `0x4811` / `0x0`,`0x0` | SEC2 停住、邮箱空 |
| FEAT PLM (turing 0x409650) | `0xffffff8f` | 关闭（stock） |
| FEAT SS0 (0x409664) | `0x00300002` | 工具解码 `[r2 . . . . r3 . .]`；出厂值，非全零 |
| FEAT SS1 (0x40966c) | `0x00000007` | 工具解码 `[r7]` |
| FEAT READOUT_1 (0x409668) | `0x00000000` | **full speed**——SS 字段非零但读出为满速 |
| 0x823xxx Ampere/Ada 簇 | 全 `0xbadf5040` | 错 die，预期（TU116 的 FEAT 在 0x4096xx） |

### 熔丝控制与解码

| 项 | 值 | 解读 |
|---|---:|---|
| FUSECTRL (turing bank 0x21000) | `0xc0040000` | 与 0x820000 的 `0x40040000` 是**两个活 bank**（镜像探针同轮记录） |
| FUSEADDR | `0xff` | 保存在 255 行 |
| FUSEWDATA_PLM | `0xffffff8f` | 关闭 |
| FUSECTRL_PLM / FUSEOPT_PLM | `0xffffffff` / `0xffffffff` | **OPEN**（本 die PL0 可读/可写面） |
| PRI/RED 控制行 0/1 | `0x001fd63d` / `0x001fd63d` | fuse0=1（编程使能 primary）、fuse1=0（DISABLE 候选，未证明） |
| 行域 | 256 行两遍一致，地址已还原 | regular 0x000–0x05f（85 非零）、FPF 0x060–0x0b8（33 非零）、IFF 0x0b9–0x0ff（71 非零） |
| IFF 操作 | 34×WRITE_IMM + 1×RMW | 与 TU106/TU104 同族形态 |
| RIR | ABORT | `DEBUGCTRL.RWL` 未锁存，本 die 本轮不可用 |
| STATUS_OPT_GPC 0x21c1c | `0x38` | bit3/4/5 置位 = 按 TU104 口径 GPC3/4/5 关；TU116 只有 GPC0–2，置位落在不存在槽位（3 个 GPC 活） |
| TPC_GPC 0x21c38/3c/40 | `0x31 / 0x30 / 0x30` | — |
| TPC_GPC 0x21c44/48/4c | `0x3f / 0x3f / 0x3f` | 关闭槽位 |
| STAT_FBP 0x21d38 | `0xf8` | bit3–7 置位（按 TU104 口径 = 5 个槽位关）；与 192-bit 的精确映射待核 |
| LTC_FBP 0x21d70+4f | `0 0 0 3 3 3 3 3` | 槽位图；LTC 计数以 LTCNT=6 为准（不要把槽位数当 LTC 数） |
| LTS_L2SLICE 0x14002c+0x2000k | LTC0–5=`0x244`（slices 1111）；LTC6–11=`badf2036..3b` [FLOORSWEPT] | 6 个 LTC 存在、6 个被 floorsweep |
| LTCNT 0x17e000/0x17e27c/0x12006c | `6 / 6 / 6` | LTC 数 = 6 |
| SM_SPEED_SELECT_* 0x215xx | 全 `0` | 速率选择熔丝全 0（满速） |

> `OPT_FEATURE_FUSES_OVERRIDE_DISABLE`（覆盖总开关）在 0.8.22 轮**未采样**：`0x8203f0`
> 在 0x823xxx 面读 `badf5040`（PLM 挡），而 gv11b 的 −0x7FF000 面（`0x213f0`）当时
> 不在扫描清单。0.8.23 已补上显式读取，见下节。

> 表中"0x213f0 面"指 gv11b 命名在 Turing 上的 −0x7FF000 偏移面；本档案只记录读数，
> 不据此改写 `cold-values` 的 TU104 结论。

## 0.8.23 重跑（2026-12-05）

同机同卡、同驱动状态下重跑 `ssdiag inventory`（v0.8.23，984 行，原始输出见
[`ssdiag-inventory-0823.txt`](ssdiag-inventory-0823.txt)）。差异只有工具侧：

| 项 | 0.8.22 | 0.8.23 |
|---|---:|---:|
| `FEATURE_FUSES_OVERRIDE_DISABLE`（0x213f0 面） | 未采样 | **`0x00000000`** |
| 核心/FEAT/熔丝关键行 | — | 逐项一致（PMC_BOOT_0、PSTRAPS、WPR2、SS0/SS1/READOUT、256 行熔丝、LTC 拓扑） |
| `LNKCAP` 0x88084 / `0x009a0bfc` | `0x00453d03` / `0x1b130f17` | `0x00463d03` / `0x0236313c`（运行态差异，未解读） |

0.8.23 还在几行非标准 PLM 值后追加了"vs 0xffffff8f +0x40 …"的基线比较注记，并新增
`XVE-RESET (config 0x700)` 两行（GPU2 = `0x00020ffe`，bit17 = 1 "coupling bit set"）；
本档案只记录，不解读这些新字段。

**`0x213f0 = 0x0` 与 TU104 的 `0x0` 同值**：覆盖总开关未烧，"覆盖域存在"这个前提
在零售 TU116 上成立——这是 TU11x 上第一份一手读数（此前只有 TU104 的 `0x0`）。

本轮 core 块**没有传 `--fuse-window`**；`0x213f0` 来自 0.8.23 新增的显式读取。
整窗扫描见下一节（同日另跑）。

## 0.8.23 `--fuse-window` 整窗扫描（2026-12-05）

同机同卡同日另跑一次只读 `--fuse-window`（Turing 分支自动扫 −0x7FF000 面
`0x21000..0x26ffc`）。粘贴节选只含 sweep 段，逐字保存在
[`fuse-window-0823.txt`](fuse-window-0823.txt)（887 行）；core 块见上一节档案。

工具 summary：`6144` 字中 `5614` 非零；badf 分桶
**priv=410 / undecoded=4864 / floorswept=0 / other=7**。

### 窗口形状

| 区段 | 内容 | 判读 |
|---|---|---|
| `0x21000..0x21fff` | CTRL/ADDR/DATA、PLM 簇、`PCIE_MAGIC_D`/`PCIE_DEVIDB`、GPC/TPC/FBP 拓扑词 | 活选项面主体 |
| `0x22000..0x223ff` | `256/256` 个 `0xbadf1100` | 未解码空洞 |
| `0x22400..0x227ff` | 常量与成组的 gv11b 词典样式词；最后一个非零字 `0x227b0=0x00110015` | 活面尾段 |
| `0x22800..0x26ffc` | `4608/4608` 个 `0xbadf1100` | 未解码尾巴，可读面到此为止 |

两个未解码块合计 `256+4608=4864`，与 summary 的 `undecoded` 计数逐字相等——
`0xbadf1100` 应读作"此址无寄存器解码"，不是熔丝数据。活面
（`0x21000..0x21fff` + `0x22400..0x227ff`，共 1280 字）内另有 530 个零字，故
`5614 = 333 实值 + 410 priv + 7 other + 4864 undecoded`。

### 与已有读数的交叉验证（逐位一致）

| 项 | sweep 值 | 对照 |
|---|---|---|
| `0x21004` FUSEADDR | `0xff` | 0.8.22 行捕获 `saved FUSEADDR 255` |
| `0x21008` DATA | `0x2000000c` | 同卡 0.8.22 `FUSEROW 0xff = 0x2000000c` |
| `0x21050` IFF | `0x00ff00b9` | core 块 `IFF_RECORD 0x00ff00b9: rows 0x0b9..0x0ff`；GA106 同址 `0x023f021e` = rows `0x21e..0x23f` |
| `0x210f4/f8/fc` PLM | `ffffff8f` / `ffffffff` / `ffffffff` | = FUSEWDATA_PLM / FUSECTRL_PLM / FUSEOPT_PLM（core 块三行） |
| `0x21520` PCIE_MAGIC_D | `0x16480000` | 与 TU106 同值（家族常量） |
| `0x2156c` PCIE_DEVIDB | `0x000021c4` | = 本卡 device ID；TU106 `0x1f47`、TU117 `0x1fc3` 同址 |
| `0x21c1c` STATUS_OPT_GPC | `0x38` | core 块同值 |
| `0x21c38..0x21c4c` TPC_GPC | `31 30 30 3f 3f 3f` | core 块同值 |
| `0x21d38` STAT_FBP | `0xf8` | core 块同值 |
| `0x21d70..0x21d8c` LTC_FBP | `0 0 0 3 3 3 3 3` | core 块同值 |
| `0x213f0` FFDO | `0x0` | 零值不在"仅非零"输出；core 块显式读取补上 |

块内偏移（+0 CTRL / +4 ADDR / +8 DATA / +0x50 IFF / +0x60 DEBUG / +0x70 CRC）见
`tools/ssdiag/main.rs` 的 `fuse_*` 辅助函数；本档案引用该布局，不重新定义。

### 七个 `0xbadf510c`（other 桶）

`0x21178`、`0x212d4`、`0x214a8/ac/b0`、`0x21578`、`0x21e08`——正好 7 个，即
summary 的 `other=7`。这 7 个地址 **+0x7FF000 后在 GA106 的 0x82xxxx 扫描里全部
读 `0xbadf510c`**（7/7，
`docs/evidence/ga106-2504/ssdiag-0823-fuserows-3060-unlocked.log`），所以
`0xbadf510c` 不是 TU116 独有形态。反向不成立：GA106 另在
`0x821088/0x82108c/0x821090` 读 `0xbadf510c`，对应 TU116 址是 `0xbadf5040`
——安全别名集合逐族不同。four-die 档案里该码出现在工具标为 `sec-alias` 的行上
（如 `SECURED_BURN_FEAT_EN 0x821108`）；本档案只记读数，不据此改分桶。

### 对 Turing 面的结论

1. **−0x7FF000 的映射在选项面上逐字成立**：IFF 区间、`PCIE_MAGIC_D`、
   `PCIE_DEVIDB`、GPC/TPC/FBP 拓扑词全部对上；七个 `0xbadf510c` 位置也在 GA106
   同址复现。
2. **映射不覆盖熔丝版本寄存器**：`0x824140`（解码 `0x8241c0`）的直接面在 TU116 上
   读 `badf5040`（0.8.23 core 块），移位像 `0x25140/0x251c0` 落在
   `0x22800..0x26ffc` 的未解码尾——**两个面都拿不到熔丝版本/签名槽计数**。TU106
   的直接面同样是 `badf5040`，与该结论自洽。
3. **本窗口没有 floorswept 词**（`floorswept=0`）：拓扑信息以普通位图词存在，不是
   按实例返回的 `0xbadf20xx`。

## 结论 / 本档案能回答什么

1. **TU116 的 FEAT 簇在 0x4096xx**，Ampere 的 `0x823804` 面在 TU116 上读 `badf5040`
   （错 die），与 tu11x 家族路由一致。TU116 的 stock 门是 `0xffffff8f`。
2. **零售 1660 SUPER 的 ReBAR 能力是 256M/128M/64M**，当前 256 MiB；PSTRAPS 的
   strap 默认仍是 **64 MiB**（`BAR1 index 0`），两者不是同一层——本扫描不能用于
   推断"扩展后"的 BAR1 行为。
3. **SS0=`0x00300002`、SS1=`0x7`、READOUT=`0`**：SS 字段非零而 readout 报满速。
   这是本卡的出厂态原始读数；它与"钳制=readout 非零"的 Ampere 形态不同，**不能**
   直接把 Ampere 的 SS 字段语义套到 Turing 0x4096xx 上。
4. **WPR2 空、GSP/SEC2 halted**：这是一张从未跑过 FWSEC/GSP 的卡，符合 pre-GSP
   冷态；`NOT_UNLOCKED` 属于预期而不是异常。
5. **熔丝层**：TU116 的 256 行两遍一致、IFF 起于 0xb9、6 个 LTC 存在且 6 个
   floorswept，与 192-bit 总线形态自洽；`FUSEOPT_PLM/FUSECTRL_PLM` 在 0x210/0x820
   两个面上都读 `0xffffffff`（OPEN）、`FUSEWDATA_PLM` 关闭——这是本 die 的一手读数，
   是否可以按 TU104 的 −0x7FF000 口径整体外推仍需逐项核对。
6. **整窗扫描把"活面"钉死**：−0x7FF000 面有寄存器的面到 `0x227ff`（最后非零字
   `0x227b0`）；`0x22000..0x223ff` 与 `0x22800..0x26ffc` 全是 `0xbadf1100`
   （4864 字，不是熔丝数据）。`0x21050` 的 IFF 记录（`0x00ff00b9`）与行捕获
   `0xb9..0xff` 互证，`PCIE_DEVIDB 0x2156c=0x21c4` 对上卡身份；`FUSE_VER`
   两个面都读不到。

## 未做 / 边界

- 没有事务、没有写操作、没有 U 盘 loader；本档案是只读基线。
- 没有 pre-driver 采样；SS0/SS1/READOUT 是驱动接管后的在线值。
- P100（`15f8`）不在支持族内，未分析。
- 单次扫描、单卡；`STAT_FBP`/`LTC_FBP` 与 6-LTC 拓扑的精确对应仍需 TU116 专用
  SKU 资料核对。
- 整窗已由 0.8.23 `--fuse-window` 补采：活面到 `0x227ff` 为止（最后非零字
  `0x227b0`），`0x22000..0x223ff` 与 `0x22800..0x26ffc` 是 `0xbadf1100`
  未解码块（4864 字；不要当作熔丝数据），`0x213f0` 的显式读取与整窗互证。
