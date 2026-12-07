# RTX 2080 Ti 22GB 魔改（TU102-300 非 A，`10de:1e04`）D#324：四组同曲线 A/B + ComfyUI FP16/INT8 全遥测

来源：[discussion #324](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/324)，
2026-12-05，作者 huyuuc（分类 Show and tell）。报告正文完整存档为
[`report.md`](report.md)（104 行，UTF-8，SHA-256
`7d73205fb44774c6d08daae88282a92f14166def2bbfb5d356e02a5fc715bd1e`）；
讨论无评论、无附件，硬件清单与 ssdiag 读回均以内嵌代码块给出。

## 配置

| 项 | 值 |
|---|---|
| GPU | RTX 2080 Ti **22 GB 魔改**，TU102-300 **非 A** 核心，`10de:1e04`，SUBSYS `1E0410DE`，BDF `01:00.0`，VBIOS `90.02.33.00.3f`，**280 W 功耗墙上限（112%）**，显存 `6800 MHz`（P2） |
| CPU / 板 / BIOS | Intel i9-13900HK（ES，14C/20T）+ Intel Z790I DDR4 PLUS，BIOS `By Leo-Final`（2023-11-23，非官方串）+ 32 GB DDR4-3200（2×16 GB） |
| OS / 驱动 | Windows 11 25H2 `26200.9974`，NVIDIA `596.21`（`32.0.15.9621`，2026-04-13），**GSP 模式**（`EnableGpuFirmware=1`） |
| 工具 / 框架 | nv-uefi-unlocker **v2.2.0**（U 盘引导）+ ssdiag **0.8.21**；PyTorch 2.9.1+cu130 / CUDA 13.0 / ComfyUI `v0.46.0` |
| 链路 | PCIe **Gen3 x8**（LnkCap x16，训练降宽） |
| 安全栈 | Secure Boot OFF、HVCI OFF、vulnerable-driver blocklist OFF；RTD3 策略 absent |
| 待机 | 干净后台解锁态可进 **P8（~26 W / 37 °C）**；全程 0 TDR / 0 驱动重置；S3/S4 未测 |

## 四组 A/B 设计（同卡、同 280 W 墙、同显存 6800 MHz）

| 组 | 状态 | 曲线 | 角色 |
|---|---|---|---|
| 1 | 未解锁 | 低压优化 `700–800 mV`，`800 mV @ 1740 MHz` 封顶 | 锁定基线（低压） |
| 2 | 未解锁 | 日常生图最优 `875 mV @ 1875 MHz` 封顶 | 锁定基线（高频） |
| 3 | 解锁 | 同组 1 低压曲线 | 理论最佳（GEMM 烤机） |
| 4 | 解锁 | 同组 2 高频曲线 | 实际最佳（ComfyUI 生图） |

隔离方式：组 1/2 为**彻底关机断电（rail-off）后从硬盘冷启**；组 3/4 为**重启从
U 盘引导解锁**后进入 Windows。因此这是跨引导 A/B，但每组配对（1→3、2→4）保持
同一条电压/频率曲线，把"解锁"做成唯一变量。

## 浮点算力（PyTorch cuBLAS GEMM，TFLOPS）

| 测试项 | 组 1 低压锁定 | 组 2 高频锁定 | 组 3 低压解锁 | 组 4 高频解锁 | 1→3 | 2→4 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| FP32 `4096³`（对照） | 13.41 (`1725MHz/248W`) | 13.04 (`1740MHz/254W`) | 13.33 (`1740MHz/249W`) | 13.28 (`1650MHz/254W`) | 0.994× | 1.018× |
| FP32 `8192³`（对照） | 13.66 (`1725MHz/247W`) | 13.40 (`1725MHz/255W`) | 13.58 (`1725MHz/244W`) | 13.72 (`1665MHz/258W`) | 0.994× | 1.024× |
| `4096³` FP16→FP32 | **54.65** (`1740MHz/806mV/202W`) | **58.65** (`1875MHz/875mV/247W`) | **90.56** (`1620MHz/793mV/245W`) | **85.97** (`1545MHz/800mV/245W`) | **1.66×** (+65.7%) | **1.47×** (+46.6%) |
| `4096³` FP16→FP16 | 54.65 (`1740MHz/806mV/202W`) | 58.12 (`1875MHz/875mV/245W`) | **90.06** (`1605MHz/750mV/244W`) | 86.12 (`1530MHz/750mV/247W`) | **1.65×** (+64.8%) | **1.48×** (+48.2%) |
| `8192³` FP16→FP32 | **54.17** (`1740MHz/806mV/226W`) | **58.47** (`1875MHz/875mV/277W`) | **83.98** (`1545MHz/737mV/251W`) | **85.24** (`1425MHz/737mV/250W`) | **1.55×** (+55.0%) | **1.46×** (+45.8%) |
| `8192³` FP16→FP16 | 54.30 (`1725MHz/806mV/212W`) | 58.93 (`1875MHz/875mV/266W`) | 84.56 (`1530MHz/737mV/248W`) | **86.00** (`1440MHz/737mV/243W`) | **1.56×** (+55.7%) | **1.46×** (+45.9%) |
| 每 GHz（4096³/8192³） | 31.41 / 31.13 | 31.28 / 31.18 | **55.90** / **54.35** | **55.65** / **59.82** | **1.78× / 1.75×** | **1.78× / 1.92×** |
| 每瓦（4096³/8192³） | 0.271 / 0.240 | 0.238 / 0.211 | **0.369** / **0.334** | **0.351** / **0.341** | **+36.2% / +39.2%** | **+47.5% / +61.6%** |
| 满载温度（4096³/8192³） | 50 / 53 °C | 50 / 55 °C | 49 / 52 °C | 51 / 55 °C | −1 / −1 °C | +1 / 持平 |

TL;DR 另报 **峰值 `95.19 TFLOPS`**；本表最高为 `90.56`，峰值未给采样口径/时长，
档案以表中值为准，`95.19` 仅作瞬时参考。

## ComfyUI 端到端（同 `PyTorch 2.9.1+cu130` 严格单变量，0.25 s 遥测）

Anima = `anima-turbo-v1.1`（FP16 / 8 步 / CFG 1.0 / `euler_ancestral` / 6 LoRA；
1.0 MP 取冷启后 15 张热机均值，2.0 MP 取第 2 张热机）；Krea2 =
`krea2_turbo_int8_convrot`（INT8 / `1080×1920` / 10 步，取第 2 张热机）。

| 工作流 / 精度 | 组 1 | 组 2 | 组 3 | 组 4 | 1→3 | 2→4 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| Anima `1.0 MP`（FP16） | 4.92 s (`1725MHz/806mV/197W`) | 4.67 s (`1860MHz/875mV/239W`) | **4.36 s** (`1725MHz/800mV/212W`) | **4.02 s**（最快 **3.93 s**）(`1875MHz/875mV/255W`) | **+12.8%**（−11.4% 时间） | **+16.2%**（−13.9% 时间） |
| Anima `2.0 MP`（FP16） | 11.50 s (`1725MHz/806mV/209W`) | 10.91 s (`1860MHz/875mV/246W`) | **10.13 s** (`1725MHz/800mV/222W`) | **9.58 s** (`1852MHz/868mV/250W`) | **+13.5%**（−11.9% 时间） | **+13.9%**（−12.2% 时间） |
| Krea2 `1080×1920`（INT8 负对照） | 41.21 s (`1725MHz/806mV/235W`) | 41.28 s (`1785MHz/868mV/255W`) | 40.76 s (`1725MHz/800mV/236W`) | 40.67 s (`1785MHz/868mV/258W`) | +1.1%（持平） | +1.5%（持平） |

## ssdiag 0.8.21 读回（解锁态，管理员）

```text
===== GPU 1/1: PCI\VEN_10DE&DEV_1E04&SUBSYS_1E0410DE&REV_A1 =====
config-space link caps (bus 1 dev 0 fn 0): LnkCap max Gen3 x16 | LnkSta Gen3 x8 (downgraded) | LnkCap2 [Gen1,Gen2,Gen3] | LnkCtl2 TLS Gen3
POWER: card PMCSR = D0 (0x0008)
POWER: root port 00:01.0 VEN_8086&DEV_A70D PMCSR = D0 (0x0000) -> rail intact
POWER: RTD3 policy = absent (driver default: runtime D3 allowed)
CANARY_A/B (loader-written)  = 0x0164c0de/0x0165cafe -> intact
--- FEAT cluster (Turing 0x4096xx) ---
  turing 0x4096xx      PLM       0x00409650= 0xffffffff (OPEN)
  turing 0x4096xx      SS0       0x00409664= 0x88888888 [0* 0* 0* 0* 0* 0* 0* 0*]
  turing 0x4096xx      READOUT   0x00409668= 0x00000000 [full speed]
  turing 0x4096xx      SS1       0x0040966c= 0x00000008 [0*]
---
  GR_TOPO_409604 0x00409604 = 0x0b060006
VERDICT [turing]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
```

即：Turing FEAT 簇 PLM `0xffffffff`、SS0 `0x88888888`、SS1 `0x8`、READOUT `0`
（全速）、canary intact、卡与根口双 D0；`GR_TOPO_409604=0x0b060006`。未给锁定态
ssdiag（组 1/2 只有性能基线）。

## 判读与数字复核

- **同曲线配对**：1→3（低压）与 2→4（高频）把解锁做成单变量。FP16 原始增益
  **1.46–1.66×**；FP32 对照 **0.994–1.024×**（平），符合"门开只恢复张量路径"。
- **每 GHz**：锁定 31.1–31.4 → 解锁 54.4–59.8 TFLOPS/GHz，**1.75–1.92×**；
  说明增益不只是频率，而是每时钟发射率翻倍（Turing 限速解除的指纹）。
- **每瓦**：最高 **0.369 TF/W**（组 3 `4096³`），相对同组锁定 +36.2%～+61.6%。
- **非 A 280 W 墙的形态**：解锁后 GEMM 很快触发 `SW Power Cap`（~250 W），频率
  被压到 `1425–1620 MHz`，反而低于锁定时能跑到的 `1875 MHz`；但吞吐仍大幅上升
  ——"同时钟做更多功"的直接证据。ComfyUI 不撞墙，组 4 仍可维持 `1852–1875 MHz`。
- **INT8 负对照**：Krea2 `int8_convrot` 端到端 `41.28→40.67 s`（+1.5%）/
  `41.21→40.76 s`（+1.1%），基本持平；与 FP16 的 +12.8%～+16.2% 形成清晰对照。
  报告者据此判"Turing 限速只作用于 FP16 累加、不作用于 INT8"。这与既有"钳制在
  张量发射率"的模型一致，但仍是**单模型/单工作流**的证据，不外推到全部 INT8 负载。
- **数字复核**：表中倍率、每 GHz、每瓦、ComfyUI 净提升均可由原始数值复算
  （差值在四舍五入内；如 4.92→4.36 吞吐 +12.84%，报告写 +12.8%）。
- **300A 外推**：报告称若换 `1e07`（300A）+ 320–380 W+ 魔改 VBIOS，按本机
  `~55.5 TFLOPS/GHz` 推算、稳态 1800–1850 MHz 有望 **>100 TFLOPS**。这是**外推，
  不是实测**；前提是功耗墙与每 GHz 效率同时成立。
- **调校取舍**：GEMM 烤机最强在组 3 的低压曲线（737–793 mV），ComfyUI 生图最快
  在组 4 的高频曲线（868–875 mV）；报告建议把两段拼成一条曲线兼顾。

## 意义

- 台账中 `1e04`（2080 Ti 22GB 魔改）此前有 #177/#185 判据与 #74 的 TB4 eGPU
  记录；本报告是该 ID **首个四组同曲线、GEMM + ComfyUI + INT8 负对照的完整
  端到端数据集**，也是 Turing 段少见的"理论峰值 → 应用 wall-clock → 负对照"三层
  同机证据。
- 与 `1e07` 22G 官改（#240，PEX88000 switch、260 W）和双卡 22G（D#225）互补：
  本卡是非 A 核心、280 W 墙的形态，给出"功率墙限制解锁后频率"的清晰样本。
- INT8 端到端负对照是档案内首个（据现有记录）：把"限速只打 FP16 累加"从寄存器
  语义推进到应用层可观察差异。

## 后续评论（2026-12-06，作者 huyuuc）

原评论完整存档：[`follow-up-20261206.md`](follow-up-20261206.md)（61 行，SHA-256
`b773f8c409e5d7df630bb61d93bcea5da754f4cb97f1aa07dabad8516735143c`）。
第二轮回传（2026-12-07，破局）完整存档：
[`follow-up-20261207.md`](follow-up-20261207.md)（44 行，2,723 B，SHA-256
`8aaf109feb2309799b54e44d1fd2df3b6dc2d6f30c23b9c8085ecd5f39a69bad`）。

### nvoc 动态放开功耗/电流墙（原 >100 TFLOPS 外推已成实测）

- `nvoc-cli get-vbios --verbose` 定位此前 ~250 W 撞墙为 `#13 nvvdd-current = 216 A`
  电流墙；用 nvoc 动态 `romOverride` 把 TGP 上限放开到 **375 W（150%）**、NVVDD OCP
  到 **330 A**，保留原厂单路 8-pin `172 W` / PCIe `76 W` 保护墙。
- 实测持续满载仍被单路保护压在 **~300 W**（瞬时 310–316 W）；比 216 A 墙的 ~250 W
  多释放约 50 W。
- 同曲线 A/B（850 mV @ 1815–1830 MHz，Mem 7300 MHz，~300 W；warmup 5 / iters 25，
  中位 + 峰值）：
  - 4096³ FP16→FP32：57.50 → **98.26 TFLOPS**（中位；峰值 102.50），1.71×；
    FP16→FP16 57.51 → 97.83（1.70×）。
  - 8192³ FP16→FP32：60.41 → **97.26**（峰 101.68），1.61×；
    FP16→FP16 60.77 → 98.93（1.63×）。
  - 每 GHz 31.42/33.28 → 56.47/58.42 TF/GHz（1.80×/1.76×）；FP32 对照 1.014×/0.995×。
  - 同日 350 W/310 A 轮 4096³ 峰值 **109.48 TFLOPS**（850 mV 中位最高 103.24）。
- ComfyUI Anima 1.0MP（850 mV @ 1815 MHz，Mem 7500）：4.22 → **3.33 s**（+26.7%），
  稳态 234.6 → 270.6 W。
- 结论：原档案的 "300A >100 TFLOPS 外推" 在**同卡 + nvoc 动态 VBIOS override** 下
  已成实测；但受单路 8-pin/PCIe 保护，持续 ~300 W 是这块板的物理上限，不是策略上限。

### tx-rebar 在 Q1HY 魔改板上的边界（2 GB 失败 → 2026-12-07 破局）

- 现状：`BAR1 supported [256M/128M/64M] current 256 MiB (size_idx 8)`；主板
  （Intel Z790I DDR4 PLUS / `By Leo-Final` 11/23/2023）已开 Above 4G + Re-Size BAR、
  关 CSM，但固件仍把 BAR1 放在 **32 位低地址 `0x50000000`**。
- `tx.ini`：`i_know_what_i_am_doing=5` / `rebar=11/9` / `rebar_then_tx` /
  `reconnect=off`。
  - EFI 阶段 ReBAR + 解锁全绿（PLM `0xffffffff`、SS0 `0x88888888`、canary intact）。
  - `0x50000000` 不满足 2 GB（size_idx 11）对齐；扩大后硬件截断低位，
    `HANDOFF-PCI cfg14=0000000c cfg18=00000000`（BAR1 base = `0x0`）→ Windows
    启动阶段硬死锁（CapsLock 无响应）。
  - 删除 `tx.ini` + 断电重启无损恢复；该魔改板无双 BIOS、菜单无强制 64-bit MMIO
    选项，跳过大 BAR。
- **机制判读（本档案）**：这是 `tx-rebar` 的**基址对齐缺口**，不是固件"算错"——
  固件按 VBIOS 开机广告的 256M 分配给了一个 256M 对齐的低地址；XVE 广告位把 GPU 的
  ReBAR 能力开到 2 GB，但基址仍在 `0x50000000`。2 GB 对齐要求 base 是 `0x80000000`
  的倍数，`0x50000000` 不满足 → 硬件把低位截掉后 base 变 0。当前 `run_rebar_mmio`
  只读回**控制寄存器**（`ctl_ok`），没有读回**BAR1 基址/父桥窗口**，所以
  "readback-verified" 通过了，交棒后才挂。2026-12-06 起两条 rebar 路由
  （`mmio`/`ecam`）在**任何写之前**读 BAR1 base（cfg `0x14`/`0x18`），target
  不整除基址时直接 `REBAR: REFUSED`、广告与控制器零写。
- **能不能给固件擦屁股**：不建议在 boot app 里直接搬 BAR1。要搬就得同时改 GPU BAR1
  base（0x14/0x18）、父根口/宿主桥的 memory base/limit，并保证新窗口 2 GB 对齐、
  不撞 ECAM/其他 BAR、被固件资源表和 Windows 启动枚举接受——这是整条 PCI 资源
  重平衡，不是一次 config 写；该板又无强制 64-bit MMIO 选项，32 位窗口很难腾出
  2 GB。正确层是 **VBIOS/固件侧**（NvStrapsReBar 式 strap/cap 修改，让固件开机就
  分配大窗口）或 BIOS 的 64-bit MMIO 选项；loader 能做的是**护栏 + 只读窗口诊断**，
  可选再做一个"窗口已存在才搬"的实验臂。**2026-12-07 现场已证实正确层就是
  BIOS/固件**：开启隐藏的 `Above 4GB MMIO BIOS assignment` 后 BAR1 到
  `0x6000000000`，`11/9` 即可用；loader 侧仍只做护栏，不搬 BAR。
- **通用对齐规则（2026-12-06 维护者补充）**：可用尺寸 ≤ min(广告上限, BAR1 基址的
  最大 2 的幂因子, 父桥窗口容量)。`0x50000000 = 5 × 256M`，5 是奇数，所以基址最大
  只能被 **256M** 整除；512M/1G/2G/4G 都不对齐，2G 的对齐 floor = `0x0`（与实测
  `cfg14/18=0` 一致），512M/1G 的 floor = `0x40000000`（能否用取决于父桥窗口是否
  覆盖）。维护者自机（2026-12-06）实测 512M/1G/2G 可用、4G 暴死，符合"基址
  2G 对齐而非 4G 对齐"的同一规则；4G 的对齐 floor 落在窗口外即挂。
  `0x6000000000 = 3 × 128G`，对 `2G–128G` 全部整除（32G 也整除）；但同一
  target 15 在 EFI 阶段仍然失败，说明除对齐外还有 EFI 资源/交棒窗口约束（见下）。

### 破局（2026-12-07）：BIOS 隐藏项抬高 BAR1 + Windows arbiter 扩到 32 GB

原评论完整存档：[`follow-up-20261207.md`](follow-up-20261207.md)（44 行，2,723 B，
SHA-256 `8aaf109feb2309799b54e44d1fd2df3b6dc2d6f30c23b9c8085ecd5f39a69bad`）。

1. **8/9 与 8/6 的负实证（本档案建议的安全实验）**：冷启均安全进入 Windows，
   不再死锁；但设备管理器报 **Code 43**，Windows 没有把 BAR1 从 `0x50000000`
   搬走——4G 以下没有足够空间完成大 BAR 分配，失败以 Code 43 呈现而不是挂死。
   即"只把广告开大、让 OS arbiter 自己搬"在**基址仍在 4G 以下**时不成立。
2. **破局层是 BIOS 隐藏选项，不是 loader 搬 BAR**：反编译主板
   `Q1HY-Final.rom` 的 IFR，在 `Graphics Configuration`（`SaSetup / 0x7E`）下
   发现默认 `Disabled` 的 **`Above 4GB MMIO BIOS assignment`**（独立于
   `Above 4G Decoding`）。开启后固件把 BAR1 放到 **`0x6000000000`**
   （`3 × 128 GB`，对 `2G–128G` 天然对齐）。
3. **工作配置**：`rebar = 11/9` + `rebar_then_tx` + `reconnect = off`。
   EFI 阶段 target 11（2G）在新基址对齐、不再截断；交棒后 Windows PCI
   arbiter 把 BAR3 挪到 `0x7880000000`，给 2080 Ti 分配
   **`0x7000000000–0x77ffffffff`（32768 MiB / size_idx 15）**。ssdiag 读回：
   `BAR1 current 32768 MiB (size_idx 15)`、`CANARY intact`、
   `VERDICT [turing]: UNLOCKED`。**`15/9` 一步到位仍进不去系统**（与本机实验
   一致：EFI 阶段直接要 32G 太大）；正确路径是"EFI target 11（2G）+ advertise 9
   （9+6=idx15）→ Windows 扩到 32G"，不能把 target 直接设 15。
4. **性能零负作用**（同曲线 850 mV @ 1815–1830 MHz，Mem 1825/7299，375 W/330 A）：

   | 测试 | 256M 解锁态 | 32G ReBAR 解锁态 | 变化 |
   |---|---:|---:|---|
   | 4096³ FP16→FP32 | 98.26（峰 102.50） | 97.16（峰 102.14） | 持平 |
   | 8192³ FP16→FP32 | 97.26（峰 101.68） | 97.21 | 持平，59.45 TF/GHz |
   | Pinned H2D / D2H | — | **6.16 / 6.13 GB/s** | PCIe 3.0 x8 跑满 |
   | ComfyUI Anima 1.0MP | 3.33 s | **3.296 s**（最快 3.28） | −0.034 s（+1.0%） |

5. **判读**：对齐规则成立，且给出了正确的修复层——loader 护栏阻止挂死，
   BIOS 的 64 位 MMIO 赋值给 OS arbiter 提供可扩展基址；BIOS 无该项的机器
   仍应保持 256M 并放弃大 BAR。8/9 的 Code 43 说明"广告开大"单独不够，
   父桥/基址必须先到位。
6. **一个读数口径待核**：ssdiag 的 `BAR1 supported [256M/128M/64M]` 仍显示
   原厂三项，而 `current 32768 MiB`。supported 列表与 loader 的 0x610 广告位/
   PCIe cap 之间的关系可能是 ssdiag 解码口径问题，也可能是交棒后 cap 镜像的
   表现；不影响"current + readback 是判据"，但后续值得对照。

## 边界

- **无 EFI loader 日志**：解锁判定依赖系统内 ssdiag（PLM/SS/READOUT/canary 全绿），
  不是 EFI 侧全链日志；也没有锁定态 ssdiag 对照（组 1/2 仅性能基线，状态由
  "未解锁 + rail-off 冷启"构造）。
- **无原始日志/附件**：只有内嵌 ssdiag 块与报告表格；GEMM 未给预热/迭代次数与
  统计口径（ComfyUI 给了取样张数）。
- 22 GB 魔改 VBIOS（`90.02.33.00.3f`）、非官方 BIOS 串（`By Leo-Final`）、
  PCIe Gen3 x8 都是平台变量；SUBSYS `1E0410DE` 为通用 NVIDIA 子系统。
- 未测 S3/S4、多小时长稳、驱动重载；报告称全程 0 TDR、P8 待机 ~26 W/37 °C。
- 单卡、单平台；INT8 只有 Krea2 一个工作流。
- 后续 nvoc 数字为报告者自测（同卡同曲线、中位+峰值口径已给）；持续 ~300 W 受
  单路 8-pin/PCIe 保护限制，不是策略上限。
- **建议的下一轮（8/9，保守 8/6）→ 2026-12-07 已实测**：两次冷启均安全不挂，
  但设备管理器报 `Code 43`——4G 以下空间不足，Windows 未搬 BAR1；说明该实验
  在低基址机器上的负结果是 Code 43 而非挂死（安全但不满足）。后续破局见上
  （BIOS 隐藏项 + 11/9）。失败恢复路径同前：删 `tx.ini` + 完全断电。
- tx-rebar 的 2 GB 失败已于 2026-12-07 破局：隐藏 BIOS 项抬高 BAR1 后 11/9
  正常、Windows 扩到 32G；8/9 与 8/6 在低基址下仅 Code 43（不挂）。写前对齐
  护栏已于 2026-12-06 实现（`rebar_check_target`，`mmio`/`ecam` 两条路由同一
  道闸），只读父桥窗口诊断 + 可选搬运臂仍为建议。
- 8/9、8/6、11/9、15/9 各一次冷启（n=1）；Code 43 判读来自设备管理器，
  没有 PCI arbiter 决策日志。32G 性能 A/B 为同曲线单轮，无长稳。
- BIOS IFR 修改在非官方 `Q1HY-Final.rom`（BIOS 串 `By Leo-Final`）上进行，
  换 BIOS 版本即失效；`Above 4GB MMIO BIOS assignment` 与 `Above 4G Decoding`
  是两个独立项。
