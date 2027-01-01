# Pascal GP104 GPC2 GPCCS IMEM 缺陷与复位层级——4GPC 开核失败根因、`DEFECTIVE=0` 陷阱与复位实测（2027-01-02）

> 对象：GTX 1070 / GP104 `10de:1b81`（Gigabyte `1458:3772`），主题卡实测；驱动 580.105.08；VBIOS 补丁仅经易失 `vbios` registry override（`vbios-step4d-final.bin`，SHA-256 `6d1a7b98…3605ba`）。
> 日期：2027-01-02。**状态：负结果/根因定位；本卡 15→20 SM 未解锁。**
> 证据口径：**实测**（本卡读回/日志）；**公开头文件/反汇编**（515.50、580 扫描）；**推断**；**未测（UNKNOWN）**。
>
> **⚠ 实现者必读**：本卡 `OPT_GPC_DEFECTIVE 0x215c4=0`、`OPT_TPC_DEFECTIVE 0x215c8=0`、`OPT_PES_DEFECTIVE 0x21698=0`，熔丝记录 GPC2 关闭原因是 OPT/OFF 切割、**没有 DEFECT 标记**；但 G2 GPCCS IMEM 实测 bits31:28 损坏，G2 启动即 halt。**`DEFECTIVE=0` ≠ 硬件健康**——后续实现不得仅凭 DEFECTIVE=0 自动开核，必须加入健康检查、健康卡对照、超时与回滚（§6）。
>
> 关联：[状态报告](pascal-gp104-status.md) · [方法](pascal-gp104-methods.md) · [冷值表](pascal-gp104-cold-values.md) · [熔丝参考](pascal-gp104-fuse-reference.md) · [启动链](pascal-gp104-boot-chain.md) · [未决](pascal-gp104-open-questions.md) · [证据归档](evidence/gp104-1b81/README.md)

## 0. 结论速览

| 问题 | 结论 | 证据级别 |
|---|---|---|
| 拓扑重锁存 | step4d VDE 载荷（`EN_SW_OVERRIDE=1` + 清六只 OPT disable/CP 影子）→ fresh devinit 得 `ENUM_GPC=4`、`ENUM_FBP=4`、`ENUM_ROP=8`、`ENUM_SYS=1`；G0..G3 均 `FS_GPC=0x00040005`（各 5 TPC） | 实测 |
| open 失败点 | G0/G1/G3 GPCCS 正常进入 `CPUCTL=0x60`、`MB0=0x87654321`；G2 `CPUCTL=0x50`、`IRQSTAT=0x10`、`RSTAT0=0x40000000`、`EXCI=0x00a0508e`（hot-SBR 后一次 `0x00a070de`，`EXCAUSE=0xA` MISS_INS）、`MB0=0`；FECS 等 mailbox0 到 61 s 超时 `RmInitAdapter failed! (0x25:0x65:1623)`（open EIO 61.07/61.08/61.245 s） | 实测 |
| 根因 | G2 GPCCS IMEM 首个 8 KiB（`0x0000..0x1fff`）的 **bits31:28** 固定坏字 734 个 + 抖动坏字 ~58 个；入口 word@`0x08` `0x017ea4bd` vs 健康 `0x817ea4bd`（`lcall 0x3181→0x3101`）；G0/G1/G3 完全一致稳定（完整 sha256 `51f87e93…55a0`）；已 dump 的 `0x2000..0x33ff` 未发现差异（CFG_FALCON 报 IMEM 0x3800 B，`0x3400..0x37ff` 未 dump）。推断为 GPC2 GPCCS IMEM 或其取指/读出通路的硬件缺陷 | 实测 + 推断 |
| 排除项 | 4GPC 下 G0..G3 的 PCHIPLET_PWR / MMU / LTC 配置相同（`MMU_LTCS=8`、`MMU_CTRL=1`、`CONFIG1=0x00023f01` 等），不支持“G2 缺 L2/供电/时钟配置”假设；G2 TPC/SM/L2 本身健康性因 GPCCS2 无法完成 init 而无法测（UNKNOWN） | 实测（负）+ UNKNOWN |
| **DEFECTIVE 陷阱** | `OPT_GPC/TPC/PES_DEFECTIVE` 全 0，但 G2 实测 IMEM 坏；`DEFECTIVE=0` 只说明熔丝没有记录缺陷，不能证明健康 | 实测 |
| 复位层级 | 保留 override 的最深中间层 **hot-only SBR**（清 cfg `0x700` bit17）已测：保留 `EN_SW=1`/六影子=0、强制 fresh devinit、再次 `ENUM_GPC=4`，但 G2 仍同一缺陷 halt，61.245 s 超时；默认 SBR（bit17=1）= fundamental reset，清 override 回 OTP；`XVE GPU_RESET` 写 `0x201` **卡死主机，禁止重试**；无 FLR；D3hot `NoSoftRst+`；GC6/PGC6 未测（整芯片电源门控） | 实测 + 公开头文件 |

## 1. 实验设置：从 3GPC 到 4GPC

**原厂基线**：`OPT_GPC_DISABLE 0x21350=0x4`（bit2=GPC2）、`OPT_TPC_DISABLE 0x21354=0x7c00`（槽2 的 5 TPC）、`OPT_PES_DISABLE 0x21690=0x1c0`（槽2 的 3 PES）及 `_CP` 镜像；`OPT_GPC/TPC/PES_DEFECTIVE` 全 0；`STATUS_OPT_GPC=0x34`、`TPC_GPC(2)=0x1f`、`PES_GPC(2)=7`；stock open 0.740–0.765 s、`ENUM_GPC=3`、15 SM。

**step4d 镜像**（`vbios-step4d-final.bin`）：stock 256 KiB VBIOS 的 DEVINIT 入口 `0x85e1` 改写为 early payload（写 `EN_SW_OVERRIDE 0x21040=1`、六只 OPT disable/CP 影子清 0）→ stock devinit → late payload（本实验无额外 late 写）；尾部 48 B 用 oracle 捕获的 H0/H1 重建（见 [方法](pascal-gp104-methods.md) §3.4）。经 `/proc/driver/nvidia/registry` 易失 `vbios` 键注入，每次实验前确保无 `/dev/nvidia*` holder、`PTOP_SCRATCH1` 归零。

**对照实验**：

| 实验 | 写入 | 结果（实测） | 证据 |
|---|---|---|---|
| 基线 3GPC | 原厂 | `ENUM_GPC=3`、open OK ~0.75 s、15 SM | `baseline-gpc-alive-and-status-map.txt` |
| T1 | 只清 `OPT_TPC_DISABLE`（GPC 仍禁） | `ENUM_GPC=3`、open OK 0.22 s（GPC2 整块仍禁） | 现场读回记录（原始日志未随 PR 提交） |
| T2 | 只清 `OPT_GPC_DISABLE/CP`（TPC/PES 仍禁） | fresh devinit `ENUM_GPC=4`，但 G2 `FS_GPC=0x00040000`（0 TPC）；open 0.384 s 快速失败 `0x24:0x51:1590`（StateInit `NV_ERR_NO_MEMORY`） | 现场读回记录（原始日志未随 PR 提交） |
| **step4d** | 清六只 OPT disable/CP | fresh devinit `ENUM_GPC=4`、20 TPC/PES；G2 GPCCS halt；open 61.07 s `0x25:0x65:1623` | `ev-4gpc-setup.log`、`coldboot-step4d-final-run.log`、`ev-4gpc-step4d-excerpt.txt` |

- 说明：T2 证明只开 GPC 层不够，G2 需 TPC/PES 影子也清；step4d 清六只后硬件确实重枚举为 4 GPC/20 TPC/PES。`OPT_GPC_DISABLE_CP` 不影响 `STATUS_OPT_GPC`，但 downbin/硬件锁存可能 OR 主与 CP，故六只一起清。
- 4GPC 时间线（`ev-4gpc-step4d-excerpt.txt`）：t≈0.123 s `ENUM_GPC=4`；t≈0.573 s G0/G1/G3 `CPUCTL=0x60`、`MB0=0x87654321`，G2 `CPUCTL=0x50`、`EXCI=0x00a0508e`、`MB0=0`；t≈61.06 s open 返回 EIO，dmesg `(0x25:0x65:1623)`。

## 2. 失败签名：G2 GPCCS halt，FECS 等 mailbox0 超时

- 驱动/固件流程（515/580 GR init；公开头文件 + 实测）：FECS 启动 → 各 GPC GPCCS bootstrap → GPCCS 初始化例程写自己的 mailbox0=`0x87654321` → FECS 聚合所有 GPCCS 初始化完成并写自己的 mailbox0=1 → 驱动 `fecsWaitForUcodeToInitialize_GK104` 轮询，~60 s 超时后报 `RM_INIT_GPU_LOAD_FAILED`/`NV_ERR_TIMEOUT`（`0x25:0x65:1623`）。
- **健康 GPC（G0/G1/G3）**：`FS_GPC=0x00040005`（5 TPC），`ID=0/1/3`，`CPUCTL=0x60`（WAIT/sleep），`IRQSTAT=0`，`EXCI=0`，`MB0=0x87654321`，`MB2=1`，`MB14=0x1b81`（hot-SBR 后读回）。
- **G2**：`FS_GPC=0x00040005`（拓扑上 5 TPC 已分配），`ID=2`，但 `CPUCTL=0x50`（HALTED）、`IRQSTAT=0x10`、`RSTAT0=0x40000000`、`EXCI=0x00a0508e`（coldboot；`EXPC=0x508e`，`EXCAUSE=0xA` = MISS_INS）或 `0x00a070de`（hot-only SBR 后，`EXPC=0x70de`），`MB0=0`、所有 mailbox 0。
- `FS=0x00040005` 说明 G2 的 TPC 拓扑资源配置已存在，不是 T2 那种 0 TPC；G2 在 GPCCS 入口代码即异常，永远到不了写 mailbox 的例程。
- GPCCS ucode 入口（fuc5，G0 反汇编/字节）：
  ```
  0000: mov $r0 0xc00
  0005: mov $sp $r0
  0008: clear b32 $r10        ; 字节 bd a4 7e 81 31 00 ...
  000a: lcall 0x3181
  000e: exit
  ```
  G2 word@`0x08`=`0x017ea4bd` vs G0 `0x817ea4bd`：字节 `0x0b`（bit31..24）从 `0x81` 变 `0x01`，bit31 稳定 0 → `lcall 0x3181` 被读成 `lcall 0x3101`；`0x3101` 处非对齐字节被 `envydis` 判为未知指令（`ff ff 89 ...`）。从损坏入口到 `EXPC=0x508e/0x70de` 的精确取指路径未在硬件追踪（EXCI 字段与缺失 mailbox 的对应是实测，因果链为推断）。

## 3. 排除 L2/供电/MMU 配置缺失

4GPC 状态下对 G0..G3 逐一读回（`ev-4gpc-step4d-excerpt.txt` 的 `PWR_G2@exit`/`GPC*@exit`；完整原始日志未随 PR 提交）：

| 项 | G0/G1/G2/G3 读回 |
|---|---|
| PCHIPLET_PWR | 全相同：`SPLIT_RAIL_PLM=0xcf`、`CONFIG1=0x00023f01`、`RPPG_EN0=0xffffffff`、`RPPG_EN1=0x071f8007`、`PE_STATUS=0x0000ff00`、`IDLE_FILTER=0x10`、`DEBUG1=0x40`、`WEIGHT6=0x0e000022`、`WEIGHT7=0x0800002d`、`PM=0`、`VAT_CTL=0`、`CG1=0` |
| per-GPC MMU | 全相同：`MMU_CTRL=1`、`MMU_LTCS=8`、`MMU_LTCS2=0`、`MMU_PLM=0xcf`、`MMU_LTCS_PLM=0xff` |
| GPCCS 配置 | 全相同类：`CFG_FALCON=0x00000c38`（IMEM 0x3800 B、DMEM 0xc00 B）、`CG=0x427f`、`FALCON_CG=0x7f`、`CG2=0x20008`、`PLM=0xef` |
| 全局 | `GPCS_MMU_LTCS=8`、`BES_ZROP_SET=8`、`BES_CROP_SET=0x38`、`ENUM_ROP=8`、`ENUM_FBP=4` |

**结论（实测负）**：没有寄存器级证据表明 G2 缺 L2/MMU/时钟/供电配置；G2 的失败发生在 GPCCS 启动阶段，早于可测 TPC/SM/L2 功能。G2 的 TPC/SM/L2 是否完全健康仍 UNKNOWN（U-520）。

## 4. G2 GPCCS IMEM 损坏读回（根因）

### 4.1 读回方法与 PLM 限制

- 只读 Falcon host data port：写 `IMEMC(g)=0x02000000`（AINCR bit25）后连续读 `IMEMD(g)` 得 IMEM 字节；`IMEMC`/`DMEMC` 是端口地址指针，不写 SRAM。GPCCS base = `0x500000 + g*0x8000`；`IMEMC +0x2180`、`IMEMD +0x2184`、`DMEMC +0x21c0`、`DMEMD +0x21c4`、`CPUCTL +0x2100`、`IRQSTAT +0x2008`、`EXCI +0x20d0`、`RSTAT0 +0x20d8`、`ID +0x2618`、`FS_GPC +0x2608`。
- 4GPC failed-open 状态各 GPC：`IMEM_PLM=0xaf`（bits2:0=7 → L0 可读；bits6:4=2 → 非 Host 可写）、`DMEM_PLM=0xaa`（读允许仅 bit1；`DMEMC` 写后读回 `DMEMD` 为 `0xbadf548a` poison）。**因此本次没有可用的 DMEM 内容对比**；早先“DMEM 相同”的说法基于 poison 重复值，无效。`ev-gpccs-sbrhot.txt` 中四 GPC 的 DMEM `first16=8a54dfba` 重复正是 `0xbadf548a` 的字节序，不代表读到了 DMEM。
- 读回只写 `IMEMC`/`DMEMC` 指针；Host 写 IMEM 被 PLM 0xaf 挡（早期在 `0x3500` 写读回 0；`0x3500` 在 CFG_FALCON 报告的 0x3800 B 范围内，但本次 dump 只覆盖 `0x0000..0x33ff`，该写回 0 也不能区分“未写入”与“读出为 0”，不能据此判断存储/读出缺陷）。

### 4.2 损坏数据（多个独立快照一致）

来源：`gpccs-imem-stab.txt`、`ev-gpccs-sbrhot.txt`、`gpccs-live-mem2-fresh-excerpt.txt`；对应的原始 IMEM 二进制（`imem_g0/g2_*.bin`）未随 PR 提交，SHA-256 见证据 README。

| 项 | G0/G1/G3（健康对照） | G2 |
|---|---|---|
| IMEM dump 长度 | 13312 B（0x3400，3328 word）；CFG_FALCON 报 IMEM_SZ 0x3800 B；`0x3400..0x37ff` 未读 | 同 |
| 完整 sha256 | `51f87e93f945ab26ba458850af9ec1ef2caad4689ad503dde37d6cdf6fb155a0`（G0/G1/G3 相同） | 每次读都不同；例：fresh cold `4f4f19cf…`（t=0.567）、`d71b3e20…`（t=61.087）；hot-SBR 后 `299b067899f7d312473113be969dae75360e8ee15454931d9dc3619b4f942930` |
| 前 0x2000 B sha 前缀 | `77bb698917b1`（6 次 full pass 全同） | 6 次 pass：`652964e85485`、`1909e8c702df`、`77e4334cecbd`、`34369a3d2423`、`08f4037d2655`、`73f2ac3b130d` |
| 差异位置 | — | **仅 `0x0000..0x1fff`（前 8 KiB）内 32-bit word 的 bits31:28**；低 28 位逐字相同；`0x2000` 以上无差异 |
| 差异规模 | — | 每个快照 762–774 / 2048 word（t=0.567 快照 766/764/759/763/765）；**734 word 在 8 个采样中固定错**（固定 XOR 掩码），**~58 word 抖动**；跨两个 SW_RESET 重载周期几乎相同（729 vs 763；727 个共同坏字，717/727 同掩码）；hot-SBR 后一次快照 665/3328 word 不同 |
| word@`0x08` | `0x817ea4bd` ×20/×30 | `0x017ea4bd` ×20/×30（bit31 稳定 0） |
| word@`0x0098` | `0x9fa00007` ×30 | `0x9fa00007` / `0x1fa00007` 交替（~50/50；例 9/21、17/13） |
| word@`0x1040` / `0x1044` / `0x1ff8` | `0x3e00f9fa` / `0xbf001016` / `0xa0aebcd4` | `0xbe00f9fa` / `0x1f001016` / `0x20aebcd4`（稳定） |
| 备用端口 1..3 | — | `IMEMC` 写回 `0x0`/失败（仅端口 0 可用） |

- 入口 word@`0x08` 的 bit31 属于 bits31:28 损坏的一部分：`lcall 0x3181` → `lcall 0x3101`；G0/G1/G3 的入口与完整 IMEM 完全一致，说明不是加载顺序/镜像差异（同一镜像、同一 open 序列）。
- 抖动字导致每次读的完整 sha 与 `EXPC` 不同（`0x508e` vs `0x70de`），但缺陷签名（bits31:28、首 8 KiB、固定坏字基干）每次相同。

### 4.3 解释与边界

- 固定错误位 + 边缘抖动 + 严格局限于 bits31:28/首 8 KiB + 多次重载/复位复现 → **硬件缺陷**（IMEM 存储单元或取指/读出数据通路），不是软件配置/加载顺序错误（推断，强实测支持）。
- 不能区分“存储单元坏”还是“读出通路坏”（Host 写 IMEM 被 PLM 挡；早期窗口 Host 写也读回 0，见 §4.4）；也不能确认 G2 的 TPC/SM/L2 数据通路完全健康（GPCCS2 无法完成 init）。已 dump 的 `0x2000..0x33ff` 在所有快照中与 G0 一致（未发现差异）；`0x3400..0x37ff` 未 dump。这为“搬迁 ucode 到上部”的候选提供了一线空间，但未验证可执行性，且需先确认目标区可写、可执行。
- `EXCI` 到入口损坏的精确因果路径未在硬件追踪；`EXPC=0x508e/0x70de` 可能落在被损坏的入口/跳转路径上，属推断。

### 4.4 早期窗口与后续写点（负结果）

- 早期窗口探针（原始日志未随 PR 提交）：G2 PLM 在 t=0.123..0.553 s 为 `0x77` 且 `CPUCTL=0x10`，但 Host L0 在此时写 IMEM 读回 0（SRAM 未上电/未 clocked）；t=0.5539 s ACR 拉 PLM `0xef` 后随即变 `0xaf/0xaa/0xef/0xcf`，同时启动 G2 GPCCS；**未观察到加载后 Host L0 可写窗口**。Host L0 写 PLM 自身也只会清 L0 允许位，不能开权限。
- 结论：Host L0 无法修复 IMEM；若继续，需找 PGRAPH 上电后/PMU 或 SEC2/HS 级写点、或从 VDE/ACR 加载路径绕过（U-520/U-523，未验证）。

## 5. `OPT_*_DEFECTIVE` 陷阱（实现者要求）

**事实（实测）**：本卡 `OPT_GPC_DEFECTIVE 0x215c4=0`、`OPT_TPC_DEFECTIVE 0x215c8=0`、`OPT_PES_DEFECTIVE 0x21698=0`；全部 12 个 `OPT_*_DEFECTIVE`（GPC/TPC/FBP/FBPA/FBIO/DISPLAY/NVENC/NVDEC/PCIE_LANE/ROP_L2/NVLINK）基线均为 0。熔丝把 GPC2 的关闭记录为 OPT/OFF（`OPT_GPC/TPC/PES_DISABLE`），没有 DEFECT 标记；但 G2 GPCCS IMEM 实测损坏。**这是“无 DEFECT 标记 ≠ 健康”的直接反例。**

**实现要求**：

1. **不得自动**因 `DEFECTIVE=0` 就开放被 OPT 禁用的 GPC/TPC/PES；不得写 `*_DEFECTIVE` 或把 `STATUS_OPT_*` 当作物理存在/健康证明。
2. 开核流程必须包含健康判别：先在健康 1070 上做对照验证；开启后主动检查各 GPCCS 启动状态（`CPUCTL=0x60` + `MB0=0x87654321` vs `0x50` + `EXCI` 非 0 + `IRQSTAT`/`RSTAT0`），发现异常立即标记并在安全时间（远小于 61 s FECS 超时）回滚。
3. 失败回滚：OPT 影子只经易失 VDE 注入；失败时 `rmmod` + SW_RESET/SBR（或断电）恢复 OTP 影子；不要烧 OTP、不要为了通过而改 PLM/安全位。
4. 该陷阱同样适用于其它 `*_DEFECTIVE`（FBP/FBPA/FBIO/DISPLAY/NVENC/NVDEC/PCIE_LANE/ROP_L2/NVLINK）；`DEFECTIVE=1` 应视为强负面信号，`DEFECTIVE=0` 只能说明“无记录”，不能证明健康。

## 6. 复位层级实测

### 6.1 总表（浅 → 深）

| 机制 | 触发 | 范围 | 对 `EN_SW`/OPT 影子 | 重枚举/结果 | 证据 |
|---|---|---|---|---|---|
| PRI ring 重枚举 | 写 `0x12004c CMD=3`（stock devinit `0x90c7` 已做） | 刷新 `ENUM_*` | 保留当前影子 | 读当前影子；step4d 得 `ENUM_GPC=4` | 515 devinit 反汇编；实测 |
| PGRAPH 引擎复位 | `NV_PMC_ENABLE 0x200` | 整个 PGRAPH（无 per-GPC 位） | 保留 | devinit 已做；不重锁存拓扑 | ROM `0x8faa..0x8fcb`；实测 |
| XVE `SW_RESET` | cfg `0x718` bit0=1→0（host 释放） | Fn0 除 XVE（PMU/VDE halted；XVE 保持） | **保留** `EN_SW=1`/影子 | `ENUM=0`、`PTOP_SCRATCH1=0`；下次 open 重跑 devinit，step4d 再得 `ENUM_GPC=4` | 实测（现场 SW_RESET 探针读回；原始日志未随 PR 提交） |
| **hot-only SBR** | 清 cfg `0x700` bit17=0，再根端口 bridge `0x3e` bit6 脉冲 | PCIe 链路 + PCI config/BAR + core Fn0 复位，full devinit 重跑；fuse shadow 域保留 | **保留** `EN_SW=1`、六影子=0、`STATUS_GPC=0x30` | raw `cmd=0/bar0=0`；恢复后 `ENUM=0`、`PTOP=0`；fresh open `ENUM_GPC=4`，G2 同样 halt；open 61.245 s `0x25:0x65:1623` | `ev-sbr-pre.txt`、`ev-sbr-hot.txt`、`ev-sbr-hot-deep-excerpt.txt`、`ev-gpccs-sbrhot.txt` |
| 默认 SBR（bit17=1）= **fundamental reset** | 保持 cfg `0x700=0x00020ffe`，根端口 SBR | 整个 GPU 重锁存 | **清 override**：`EN_SW=0`，影子回 OTP `4/4/0x7c00/0x7c00/0x1c0/0x1c0`、`STATUS_GPC=0x34` | `ENUM=0`；随后 stock open 0.740 s、`ENUM_GPC=3` | `ev-sbr-fund.txt` |
| 冷重启 / BMC 断电 | BMC power cycle | 整个 GPU + XVE | 清 override，回 OTP | 下次 open 若再用 step4d 镜像仍可重枚举 4 GPC，同样失败 | `ev-4gpc-setup.log` |
| **XVE `GPU_RESET`** | cfg `0x700` 写 `0x201`（bit0 GPU_RESET + counter 256） | 诊断称 “XVE suicide reset”；精确范围未测 | **未测**（主机立即卡死） | **禁止重试**：执行后主机立刻失联（SSH `No route to host`）；journal 在 07:39:01 突断、无 panic；BMC 仍 power on；只能 BMC `power off/on` 冷启恢复（~3 min）；脚本 post-reset 恢复未执行 |`pci_xve_gpu_reset.py` 运行记录（摘要） |
| PCIe FLR | DevCtl FLR | function + XVE | n/a | 硬件 `FLReset-`，RM HAL 无实现 | 现场 PCIe 配置空间读回（原始输出未随 PR 提交） |
| D3hot→D0 | PMCSR | 无软复位（`D0 NoSoftRst+`，PMCSR bit3=1） | n/a | 不是更深复位；未做 live 实验 | 现场 PCIe 配置空间读回（原始输出未随 PR 提交） |
| PGC6/GC6 | PMU BSI `MODE=GC6` + PGC6 `SCI_CNTL 0x10e800` ENTRY_TRIGGER=2 | 整芯片/核心电源门控（full-reset 级） | 预期清/丢 override（未测） | 未测；BSI host 读 poison `0xbadf5108`；退出依赖 PMU/SCI，风险高 | `pgc6-dump.txt`；515 `pmu_gc6gm10x.c`/`pgisland_gp102.c` |
| RPPG | `NV_PPWR_PMU_RPPG_CTRL 0x10a6e4`、`RPPG_PARTITION_EN_0/1 0x10a70c/0x10a734` | graphics SRAM/partition 门控 | 不是逻辑复位 | 不重锁存 | `pgc6-dump.txt`；515 `pmu_grgp10x.c` |

### 6.2 hot-only SBR 细节（本工作新增）

1. 先建立 step4d 4GPC 状态：`EN_SW=1`、六影子=0、`STATUS_GPC=0x30`、`STATUS_TPC2=0`、`STATUS_PES2=0`、`ENUM_GPC=4`、`PTOP_SCRATCH1=2`、cfg `0x700=0x00020ffe`。
2. hot-only SBR 探针（未随 PR 提交）按以下步骤执行：保存 4096 B config；cfg `0x700` 清 bit17：`0x00020ffe→0x00000ffe`；根端口 `0000:00:02.0` bridge control `0x0013` 写 `|0x40` 保持 2 ms 再清 bit6；等 500 ms。
3. SBR 后 GPU raw PCI config：`vid=0x1b8110de cmd=0x0000 bar0=0x00000000`；从保存的 config 恢复 command/BARs/ROM（`cmd=0x0143`、`bar0=0xfa000000`）。
4. 读回：`EN_SW=1`、六影子=0、`STATUS_GPC=0x30`、`ENUM_GPC=0`、`PTOP_SCRATCH1=0`、`FUSECTRL=0xc0040000`；cfg `0x700=0x00000ffe` 保持。**fuse override 域在 hot-only SBR 后保留**；PCI config/BAR/枚举与 DEVINIT 完成位被清 → 下次 open 跑 fresh devinit。
5. fresh open（step4d）：`ENUM_GPC=4`、`ENUM_FBP=4`、`ENUM_ROP=8`、`ENUM_SYS=1`；G0/G1/G3 `CPUCTL=0x60`、`MB0=0x87654321`；G2 `CPUCTL=0x50`、`IRQSTAT=0x10`、`RSTAT0=0x40000000`、`EXCI=0x00a070de`、`MB0=0`；G2 IMEM sha `299b0678…2930` vs G0 `51f87e93…55a0`，665/3328 word 差、全部 bits31:28/首 8 KiB，word@`0x08` `0x017ea4bd` vs `0x817ea4bd`；open 61.245 s `0x25:0x65:1623`。
6. 结论：hot-only SBR 确实是“比 SW_RESET 更深、比 fundamental reset 浅”的中间复位，证明“复位不够深”不是 G2 失败原因；缺陷是持久的。

### 6.3 危险边界

- **`XVE GPU_RESET`（cfg `0x700` bit0=1，写 `0x201`）在测试机实测卡死整个主机**，恢复只能 BMC 断电；**任何情况下不要重试**（U-524 关闭为“危险，不测”）。
- GC6/PGC6 未测；进入路径依赖 PMU BSI/SCI，且 `pgc6-dump.txt` 显示 `SCI_CNTL 0x10e800`、`SCI_FSM_CFG 0x10e808=0x35`、`ENTRY_VEC0..3 0x10e870..0x10e87c`、`OVERRIDE_SEQ_STATE 0x10e9bc=0x10000000`、`ARMED_SEQ_STATE 0x10e9c0=0x10`、`PWR_SEQ_STATE 0x10e9c8=0`、38 条非零 `PWR_SEQ_INST @0x10e880`、delay 表 `@0x10e980`、PLM `0x10ebd8..=0xcf`；host 读 BSI poison。预期 full-reset 级且退出依赖 PMU，不把它当作“保留 override 的复位”。
- D3hot 虽可写 PMCSR 但 `NoSoftRst+` 表示退出 D3hot 不发软复位；不构成更深复位。RPPG 仅电源门控。FLR 硬件不支持。

## 7. 后续可行方向（均未验证）

见 [开放问题](pascal-gp104-open-questions.md)：① 找 PGRAPH 上电后/PMU/SEC2 的 L2/HS 写点，测试 G2 IMEM 写入/保持，区分存储 vs 读出缺陷并尝试重写；② 将 GPCCS ucode 搬迁/补丁到 IMEM 上部（`0x2000..0x37ff`；其中 `0x3400..0x37ff` 未 dump）+ 自写 init stub；③ 绕过 GPCCS2 只用 GPC2 TPC/SM（可能不支持上下文切换，几乎不可行）；④ 换一张 GPC2 健康的 1070 验证 15→20 SM 全流程；⑤ 品牌 strap/Quadro tune（U-522）；⑥ 其它 SKU 的跨卡检查（[熔丝参考](pascal-gp104-fuse-reference.md) §2）。

## 8. 证据与限制

- 本 PR 归档：`gpccs-imem-stab.txt`、`ev-gpccs-sbrhot.txt`、`ev-sbr-pre.txt`、`ev-sbr-hot.txt`、`ev-sbr-fund.txt`、`coldboot-step4d-final-run.log`、`ev-4gpc-setup.log`、`pgc6-dump.txt`、派生摘录 `ev-4gpc-step4d-excerpt.txt`、`ev-sbr-hot-deep-excerpt.txt`、`gpccs-live-mem2-fresh-excerpt.txt`。原始大日志/二进制 IMEM dump（153 文件/6.2 MB）未随 PR 提交。
- 限制：单卡单次硬件；“硬件缺陷”是基于读回模式的强推断，未做芯片级故障定位；DMEM 不可读；已 dump 的 `0x2000..0x33ff` 虽未见差异但未做写入/执行验证（`0x3400..0x37ff` 未 dump）；固定/抖动坏字计数来自有限快照（734 固定、~58 抖动）；host `GPU_RESET` 精确范围未测且禁止重试。

## 修订记录

- 2027-01-02 初版：合并 GPC2 GPCCS IMEM 缺陷定位、`DEFECTIVE=0` 陷阱与完整复位层级实测。
