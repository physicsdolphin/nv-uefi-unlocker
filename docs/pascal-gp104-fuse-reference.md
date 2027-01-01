# Pascal GP104 熔丝与功能开关语义参考——访问模型、逐类含义、基线与跨 SKU 候选路径（2027-01-02）

> 对象：GTX 1070 / GP104 `10de:1b81`（Gigabyte `1458:3772`），实机 580.105.08；寄存器地址/位域/OTP 别名来自 515.50 `dev_fuse.h`（Pascal `gp104`）。
> 日期：2027-01-02。**状态：研究参考；未写 OTP/熔丝/strap。** 本文是 704 条全表 [pascal-gp104-fuse-catalog.md](pascal-gp104-fuse-catalog.md) 的语义导读，不替代全表；全表含每条的地址、偏移、访问、位域、基线、OTP 别名、门码、风险码、515/580 引用计数和 `dev_fuse.h` 行号。
> 证据口径：**实测**=本卡读回/日志；**公开头文件/反汇编**=515.50 源码/头文件、580 二进制静态扫描；**推断**=明确标注；**未测（UNKNOWN）**=无证据。跨 SKU 的“可能被切”一律是**未测推断/检查建议**，不声称任何具体 SKU 的实际刀法，具体以逐卡读回为准。
>
> 关联：[状态报告](pascal-gp104-status.md) · [方法](pascal-gp104-methods.md) · [熔丝全表](pascal-gp104-fuse-catalog.md) · [冷值表](pascal-gp104-cold-values.md) · [启动链/特权](pascal-gp104-boot-chain.md) · [G2 缺陷/复位](pascal-gp104-gpc2-defect.md) · [证据归档](evidence/gp104-1b81/README.md)

## 0. 结论速览

| 问题 | 结论 | 证据级别 |
|---|---|---|
| 熔丝规模 | 704 条 NV_FUSE 寄存器（`0x21000–0x21f54`），520 base = 512 标量 + 8 数组（192 槽）；703 条可读基线；215 条非零；post4c 唯一变化 `EN_SW_OVERRIDE 0→1` | 实测 + 公开头文件 |
| 写路径 | Host L0 直接写 `EN_SW_OVERRIDE`（PLM `0xCF`）与 FECS PLM（`0x8F`）被挡；**VDE devinit 载荷（≥L3/HS）可写**并实测清 OPT 影子、改 PLM/FECS override | 实测 |
| **⚠ 实现者警示** | **`OPT_*_DEFECTIVE=0` ≠ 硬件健康**：本卡 GPC/TPC/PES DEFECTIVE 全 0，但 GPC2 GPCCS IMEM 实测损坏（见 §3 与 [G2 缺陷文档](pascal-gp104-gpc2-defect.md)） | 实测 |
| 1070 上真正被切的功能 | 除 GPC2 拓扑切 15 SM 外，NVDEC/NVENC/VP8/VP9/显示/HDMI/HDCP/PCIe lane/Gen3 等 disable 均为 0（未切）；ECC 关闭（GeForce 正常）、OpenGL_EN=0、品牌为 GeForce；无第二个可开性能门 | 实测 |
| 其它 GP104 SKU | 全表保留所有 disable/enable/defective/CTRL_OPT/安全位的地址/位域/基线；§2 每类给出“若被切时的检查与候选路径/风险”，**均未在其它卡实测** | 公开头文件 + 推断 |
| 明确禁动 | OTP 写入（`FUSECTRL/FUSEWDATA`）、`OPT_PRIV_*`/`OPT_SECURE_*`、VPR/WPR、PCIe lane、显示 disable、GC6、SPARE、`OPT_MOBILE`、`*_DEFECTIVE` 伪造 | 推断 + 实测基线 |

## 1. 访问模型（先读这一节）

### 1.1 寄存器层次

| 层 | 前缀/kind | 条数 | 语义 | 写效果 |
|---|---|---:|---|---|
| 熔丝控制器 | `fuse_controller` | 12 | `FUSECTRL/FUSEADDR/FUSERDATA/FUSEWDATA/FUSETIME_*/PRIV2INTFC/EN_SW_OVERRIDE/IFF_RECORD` | `EN_SW_OVERRIDE` 是软件影子总开关；其余是 OTP sense/烧写路径（禁写） |
| PLM 掩码 | `plm_config` | 6 | 6 个 `*_PRIV_LEVEL_MASK` | 决定 L0/L1/L2 能否读写对应寄存器组；自身受保护 |
| OPT 影子 | `opt_shadow` / `opt_shadow_spare` / `opt_readonly_fused` | 347 / 71 / 1 | 从 OTP 行 sense 出的 RW 影子（`OPT_*`/`SPARE_BIT_*`）；写影子**不改 OTP** | 条件可写：需 `EN_SW_OVERRIDE=1` 且 OTP `SW_OVERRIDE_FUSE` 未烧（推断/源码门控，见 §1.3） |
| CTRL_OPT 第二层 | `ctrl_opt_shadow` | 141 | 诊断/floorsweep 的 `CTRL_OPT_*`，与 OPT disable 做 OR | Host L0 可写（PLM `0xFF`），但**只能再加禁用**，不能清 OPT 的 disable；实测未用它解锁 |
| STATUS 只读 | `status_readonly` | 126 | `STATUS_OPT_*` 是 OPT/CTRL/硬连线缺失槽位合成后的只读结果 | 只读，写忽略 |

- `OPT_*_CP`（如 `OPT_GPC_DISABLE_CP`、`OPT_TPC_DISABLE_CP`、`OPT_PES_DISABLE_CP`）是 CP 侧镜像；实测 `STATUS_OPT_*` 只看主 OPT、不看 `_CP`，但 downbin/硬件锁存可能 OR 主与 CP（源码：`diag/mods/gpu/fuse/downbin/downbinimpl.cpp`），解锁时六只一起清（step4d）。
- 数组：8 个数组（`STATUS_OPT_TPC_GPC(i)` 32 槽、`STATUS_OPT_PES_GPC(i)` 16 槽、`CTRL_OPT_TPC_GPC(i)` 32、`CTRL_OPT_PES_GPC(i)` 16、`CTRL_OPT_ZCULL_GPC(i)` 32、`STATUS_OPT_ZCULL_GPC(i)` 32、`STATUS_OPT_ROP_L2_FBP(i)` 16、`STATUS_OPT_ROP_L2_FBP` 等，详见全表 §17）。GP104 物理 GPC=4、FBPS=4、每 FBP LTC=2；槽 4/5 的 `0x1f`/`7`/`3` 是硬连线“不存在=禁用”，不是实机被切。
- OTP 别名：全表 `OTP 别名` 列给 `PRI w<word> b<hi>[:<lo>]`（主行）、`RED w…`（冗余行）、`CTL w…`（`_CONTROL__ALIAS` 控制位，如 `OPT_OPENGL_EN` 主 word4 bit30、冗余 word5 bit30、控制位 word4/5 bit31）。读 BAR 得到的是影子，不是 OTP 实时内容。

### 1.2 PLM 极性、基线与实测边界

字段定义见 `dev_fuse.h:321-357`。**1=允许**：`[2:0]` = 读允许 L0/L1/L2，`[3]` = 读越权报告；`[6:4]` = 写允许 L0/L1/L2，`[7]` = 写越权报告；L3/HS 不在 mask 位中（默认可越过）。**注意早期文档曾把极性写反，以本表为准**（实测 poison 分布与 ACR 常量 `READ_L0_WRITE_L2=0x47` 佐证）。

| 寄存器 | 地址 | 基线 | L0/L1/L2 读 | L0/L1/L2 写 | 保护对象/实测 |
|---|---|---:|---|---|---|
| `KEY_PRIV_LEVEL_MASK` | `0x217e8` | `0x88` | 0/0/0 | 0/0/0 | 仅 L3 可读写；L0 读 KEY 组得 poison `0xbadf5108`（实测） |
| `SPEEDOINFO_PRIV_LEVEL_MASK` | `0x217ec` | `0xfc` | 0/0/1 | 1/1/1 | L0/L1 能写不能读；L0 读得 poison `0xbadf510c`（实测） |
| `IDDQINFO_PRIV_LEVEL_MASK` | `0x217f0` | `0xfc` | 0/0/1 | 1/1/1 | 同上 |
| `WDATA_PRIV_LEVEL_MASK` | `0x217f4` | `0x8f` | 1/1/1 | 0/0/0 | 保护 `FUSEWDATA`（OTP 写数据）；仅 L3 可写（实测 VDE 写读回） |
| `CTRL_PRIV_LEVEL_MASK` | `0x217f8` | `0xcf` | 1/1/1 | 0/0/1 | 保护 `EN_SW_OVERRIDE`/`FUSECTRL` 等；Host L0 写 `EN_SW_OVERRIDE` 被忽略（实测）；VDE 可写 |
| `OPT_PRIV_LEVEL_MASK` | `0x217fc` | `0xff` | 1/1/1 | 1/1/1 | 所有 `OPT_*` 影子；写另受 `EN_SW_OVERRIDE` + OTP `SW_OVERRIDE_FUSE` 门控（推断/源码） |

- **L0–L3/HS 模型**：Host CPU 访问是 L0；VDE devinit 载荷实测可写 L2+/L3 保护和改 PLM `0x8f→0x77`，有效权限 ≥L3/HS（实测；见 [启动链文档](pascal-gp104-boot-chain.md)）。VDE 先写 `EN_SW_OVERRIDE=1` 后，OPT 影子清 disable 才落地；Host L0 单独做这一步不可行。
- **读保护 poison**：`0xbadf5108`（KEY 组，20 条）与 `0xbadf510c`（SPEEDO/IDDQ 5 条，共 25 条）是 L0 读保护哨兵，不是功能数据；`OPT_PRIV_SFK_*`/`OPT_PRIV_PDI_*` 走 OPT 组，**不是 poison**，本公开文档/全表将其值脱敏为 `<redacted>`，禁止写入或推断密钥。
- **PLM 自保护**：6 个 mask 自身是 `RWE4R`；能否改 PLM 取决于当前 mask 与硬件 fuse 权限。实测只有 VDE（≥L3）能改；Host 不要尝试改 PLM 绕过（会走安全越权路径）。

### 1.3 写门控与风险码

- **影子写条件（推断，源码 + 实测）**：515 `gm10x_fuse.cpp`/`gp10x_fuse.cpp`/`gm10xgpu.cpp` 的 diag 流程先置 `EN_SW_OVERRIDE=1`，再写 OPT；OPT 写入还受 OTP 行 `SW_OVERRIDE_FUSE`（`dev_fuse.h:3229-3235`，主/冗余 bit5）门控。本卡 VDE 置 `EN_SW=1` 后 OPT 影子可写（实测），推断该 OTP 位未烧。`SW_OVERRIDE_FUSE` 是 OTP 行别名而非 BAR0 `NV_FUSE` 寄存器，基线 dump 不直接显示。
- **OTP 烧写被锁**：`OPT_PRIV_SEC_EN 0x21434=1`、`OPT_SECURE_FUSE_WDATA_WR_SECURE 0x2148c=1`、`OPT_SECURE_FUSE_CTRL_WR_SECURE 0x215b4=1`（515 `gp10x_fuse.cpp:112-124` 判据；实测基线）。**任何 OTP 写入（`FUSECTRL.CMD` 烧写、`FUSEWDATA`、`PRIV2INTFC`）均为禁动。**
- 全表门码：`G1` OPT 影子条件写；`G2` CTRL_OPT 第二层（Host 可写但只能加禁用）；`G3` 只读；`G4` FUSE 控制器（PLM `0xCF`/L2+）；`G5` `FUSEWDATA`（PLM `0x8F`/仅 L3，OTP 写入）；`G6` PLM 自保护；`G7` 未分类。
- 全表风险码：`R0 只读`、`R1 受控实验`、`R2 慎动`、`R3 禁动`、`RU 未明`。`security_sensitive`（176 条）是宽泛标记，**不是风险等级**：ECC/MOBILE/OPENGL/CTRL_OPT/STATUS 等标 false 仍可能危险；`OPT_SECURE_*` 标 true 表示安全相关。

## 2. 逐类含义、1070 基线、其它 SKU 与候选路径

各类完整行见全表对应节（§1–16）；下面给类别级语义、关键地址/位域、1070 基线、**若其它 GP104/10 系 SKU 被切一刀**时的检查/候选路径与风险。**所有跨 SKU 路径均未实测。**

### 2.1 熔丝控制器与 PLM（全表 §1–2，18 条）

- 关键：`FUSECTRL 0x21000`（基线 `0xc0040000`，10 字段 CMD/STATE 等）、`FUSEADDR 0x21004=0xbf`、`FUSERDATA 0x21008`（只读）、`FUSEWDATA 0x2100c`（write-only）、`FUSETIME_* 0x21010..`、`PRIV2INTFC 0x21028`、`EN_SW_OVERRIDE 0x21040`（bit0，`0→1` 唯一 post4c 变化）、`IFF_RECORD 0x21050=0x00bf009b`。
- **1070 基线**：OTP sense 已完成、无待处理命令；`EN_SW_OVERRIDE=0`（post4c=1）。
- **其它 SKU**：没有“开启 L2/开核”的控制器位；不同 SKU 差别只是 OTP 行内容和 OPT 影子。若卡在 `FUSECTRL` 非 `0xc0040000`/`STATE` 非 IDLE，先排查 sense 故障，不写控制器。
- **风险**：写 `FUSECTRL/FUSEADDR/FUSEWDATA/PRIV2INTFC` 可能触发 OTP 烧写或破坏 fuse sense（R3，禁动）。只读观察 `EN_SW_OVERRIDE`/`FUSECTRL` 即可。

### 2.2 拓扑 / GPC / TPC / PES / ZCULL（全表 §3，175 条，21 行主表 + 数组）

- **关键寄存器/位域**：

| 寄存器 | 地址 | 位域 | 1070 基线 | 含义 |
|---|---|---:|---:|---|
| `OPT_GPC_DISABLE` / `_CP` | `0x21350` / `0x2122c` | DATA[5:0]，1=禁 | `0x4` / `0x4` | bit2=GPC2 禁用 |
| `OPT_TPC_DISABLE` / `_CP` | `0x21354` / `0x21230` | DATA[29:0]，每 GPC 5 bit（槽 i=bits 5i+4:5i） | `0x7c00` / `0x7c00` | bits10–14=GPC2 的 5 TPC 禁用 |
| `OPT_PES_DISABLE` / `_CP` | `0x21690` / `0x21694` | DATA[17:0]，每 GPC 3 bit（槽 i=bits 3i+2:3i） | `0x1c0` / `0x1c0` | bits6–8=GPC2 的 3 PES 禁用 |
| `OPT_ZCULL_DISABLE` | `0x2135c` | DATA[23:0] | `0` | 每 GPC ZCULL 禁用（未启用） |
| `OPT_GPC_DEFECTIVE` | `0x215c4` | DATA[5:0] | `0` | 出厂缺陷记录位（1=坏） |
| `OPT_TPC_DEFECTIVE` | `0x215c8` | DATA[29:0] | `0` | 同上（TPC） |
| `OPT_PES_DEFECTIVE` | `0x21698` | DATA[17:0] | `0` | 同上（PES） |
| `OPT_GPC/TPC/PES_DEFECTIVE` 实际含义 | — | — | — | **仅出厂记录，不是健康证明**；`defective=0` 无法证明硬件完好（§3） |
| `STATUS_OPT_GPC` | `0x21c1c` | 每 GPC 1 bit，1=禁用/缺失 | `0x34` | = `OPT_GPC_DISABLE` 与 `0x30`（槽4/5缺失）的 OR |
| `STATUS_OPT_TPC_GPC(i)` | `0x21c38+4i` | DATA[4:0] | (2)=`0x1f`，(4)/(5)=`0x1f`，其余 0 | 槽2=GPC2 全 5 TPC 禁用；槽4/5 缺失 |
| `STATUS_OPT_PES_GPC(i)` | `0x21dbc+4i` | DATA[2:0] | (2)=`7`，(4)/(5)=`7`，其余 0 | 槽2=GPC2 全 3 PES 禁用 |
| `CTRL_OPT_GPC/TPC_GPC(i)/PES_GPC(i)` | `0x2181c` / `0x21838+4i` / `0x219bc+4i` | 同主 OPT 位宽 | 全 0 | 第二层禁用，只能 OR 加禁 |

- **1070 基线**：GPC2 被 OPT 切掉 → 15 SM（3 GPC × 5 TPC）；所有 `*_DEFECTIVE=0`。VDE 清六只 OPT disable（step4d）后 fresh devinit 重枚举 `ENUM_GPC=4`、20 TPC/PES，但 G2 GPCCS 启动即 halt（实际是 IMEM 缺陷，不是拓扑锁没开）。
- **其它 SKU**：GP104 衍生 SKU（如 1070 Ti/1080/1080 Ti 之外的 GP104 刀卡、移动版等）可能切不同 GPC/TPC/PES 槽；检查顺序：读 `OPT_*_DISABLE` 及 `_CP` → 读 `STATUS_OPT_*`/`*_DEFECTIVE` → 确认物理 GPC aperture 与槽位映射（本卡已发现 STATUS present 集合与实际活 GPC aperture 非恒等，映射 UNKNOWN）→ 若被切，**先验证对应 GPC 的 GPCCS 启动健康**，再考虑用 VDE 载荷清 OPT disable + 重新枚举。
- **候选路径**：VDE early 载荷写 `EN_SW_OVERRIDE=1`、六只 `OPT_*_DISABLE(_CP)=0`，让 devinit 重新枚举；Host L0 不可直接完成（EN_SW 被 PLM 挡）。不要只清 GPC 一层（T2：G2 得 `FS_GPC=0x00040000`/0 TPC，open 0.384 s 失败 `0x24:0x51:1590`）。
- **风险/前置条件**：必须检查 GPCCS 启动（`CPUCTL`/`EXCI`/`MB0`）、设置超时与回滚；`DEFECTIVE=0` 不能作为健康证据。不要写 `*_DEFECTIVE` 伪造（无意义且掩蔽诊断）。`CTRL_OPT_*` 只能加禁，不能清 OPT。

### 2.3 L2 / FBP / FBPA / FBIO / ROP / BAR1（全表 §4，63 条）

- **关键寄存器**：`OPT_FBP_DISABLE 0x21364` / `_CP 0x21234`（DATA[5:0]）、`OPT_ROP_L2_DISABLE 0x212c4` / `_CP 0x212e4`（DATA[11:0]）、`OPT_FBPA_DISABLE 0x21368` / `_CP`、`OPT_FBIO_DISABLE 0x2136c`/`0x21370`、`OPT_HALF_FBPA_ENABLE 0x2149c`（half-FBPA 模式，不是容量）、`OPT_FB_CONFIG 0x21328`、`OPT_MEMORY_LOCKED_ENABLED 0x21340`；`STATUS_OPT_FBP 0x21d38=0x30`、`STATUS_OPT_ROP_L2_FBP(i) 0x21d80+4i`（槽4/5=3，其余 0）。
- **1070 基线**：全部 disable=0；`STATUS_OPT_FBP=0x30` 仅槽4/5缺失；`TSTG_INFO_1 0x14058c=0x00020080`（128 KiB slice × 2 × 8 LTC = 2 MiB）；`PTOP_LTCS 0x22454=8`、`LTC_PER_FBP 0x22450=2`、`ENUM_FBP=4`、`ENUM_ROP=8`。**L2 已满配。**
- **其它 SKU**：GP104 无 `OPT_L2_DISABLE`/`OPT_LTC_DISABLE`/扩容位；SKU 只能通过 `FBP/ROP_L2/FBPA/FBIO_DISABLE` 或 `*_DEFECTIVE` 减 FBP/LTC。若其它卡 L2 变小：读 `STATUS_OPT_FBP`/`STATUS_OPT_ROP_L2_FBP(i)`/`TSTG_INFO_1`/`ENUM_ROP` 定位被禁 FBP/LTC → **若对应位是 OPT disable 且硬件实际健康**，候选路径是 VDE 清 `FBP/ROP_L2/FBPA/FBIO` disable 并重新枚举；这是“恢复被切的已有 LTC”，不是把 2 MiB 变成 4 MiB（GP104 物理上限 8 LTC）。若 `*_DEFECTIVE` 为 1 或硬件坏，不建议开。
- **风险**：`OPT_MEMORY_LOCKED_ENABLED`、`FB_CONFIG`、RAM SVOP/时序类（§2.4）是显存训练/锁参数，勿动；`RB_L2_MAX_WAYS_SYSMEM` regkey 只改 RM 上报，不改硬件。

### 2.4 内存/显存接口配置（全表 §5，52 条）

- 语义：RAM 的 read/write/termination/keep 参数（`OPT_RAM_RTSEL/WTSEL/MTSEL/RCT/WCT/KP_TSMCSP/TSMCPDP`、SVOP/`OPT_CTRL_OPT_RAM_*_OVERRIDE` 等），由 boot/PMU 显存初始化使用；基线多为制造标定值（如 `RTSEL_TSMCSP=1`、`KP_TSMCDP=4`）。很多是 `CTRL_OPT_*` 或只读 `STATUS_OPT_RAM_*`。
- **1070 基线**：按 1070 的 GDDR5 板型自动 sense；不要改。
- **其它 SKU**：不同显存颗粒/位宽/频率的 SKU 标定不同；**禁止**用本卡值套用或“超频式”改写——错误 RAM 参数会导致显存训练失败/主机 hang。若显存容量/位宽被切，这是 board/strap/显存布线问题，不在驱动前熔丝解锁范围（UNKNOWN）。
- **风险**：R2/R3；无已知性能解锁收益。

### 2.5 时钟 / 电源 / 热 / 校准（全表 §6，48 条）

- 关键：`OPT_SPLIT_RAIL_SD_CLAMP_BYPASS_FUSE 0x21244=1`、`OPT_INT_TS_* 0x2127c..0x21290`（温度传感器校准：`INT_TS_A=0x3f3`、`INT_TS_B=0x3e5`、`TS_CALIBRATE=0x86`、`INT_TS_VALID=1`）、`OPT_FUSE_DEVINIT_REV 0x2128c=1`、`OPT_THERM_SHUTDOWN_LATCH 0x21358=1`、`OPT_XTAL16X_AUTO_ENABLE 0x212e8=1`、`OPT_ROM_DRV_STR 0x213f8=3`、`OPT_SPEEDO/IDDQ*`（L0 读为 poison `0xbadf510c`）、`OPT_CP1/CP2_DVS_COMPLETE`/`COMPLETE`（1）、`OPT_ADC_CAL_*`（0x2164c..0x2166c）、`OPT_SLT_REV 0x214bc=1`、`OPT_GC6_ISLAND_DISABLE 0x21568=0`、`OPT_GC6_NVVDD_OK_THRESHOLD 0x2154c=0`、`OPT_GPC2CLK_CAP 0x2142c=0`、`OPT_SHF_SPEED_SELECT 0x2159c=0`、`OPT_FEATURE_FUSES_OVERRIDE_DISABLE 0x213f0=0`。
- **1070 基线**：工厂校准/热保护/时钟 trim 完整；`OPT_GC6_ISLAND_DISABLE=0`（GC6 未被禁），但 GC6 进入依赖 PMU/SCI，本卡未触发。
- **其它 SKU**：移动/低功耗 SKU 可能有不同 `OPT_MOBILE`、GC6/电源门控、`SPLIT_RAIL`、`GPC2CLK_CAP`/`SHF_SPEED_SELECT` 值。**不要**为“解锁频率/发射率”改这些：`OPT_GPC2CLK_CAP`/`OPT_SHF_SPEED_SELECT` 在 515 中无消费者证据，语义 UNKNOWN；`OPT_FEATURE_FUSES_OVERRIDE_DISABLE` 只可能是“禁 override 机制”，不是速率选择；频率/功耗墙由 PTRIM/PMU/VBIOS 表管理，超出本工作范围且高风险。
- **风险**：热保护/校准/电源 rail 类写错会挂死或损坏硬件；`SPEEDO/IDDQ` 读回 poison 不是 0。R3/禁动（除只读观察）。

### 2.6 显示 / HDMI / HDCP / DP（全表 §7，26 条）

- 关键：`OPT_DISPLAY_DISABLE 0x2137c` / `_CP 0x2124c`（1=禁显示）、`OPT_DISP_HEAD_DISABLE 0x21418` / `_CP 0x21450`（DATA[3:0] 每头）、`OPT_HDMI_DISABLE 0x21318`、`OPT_HDCP_EN 0x212fc=1`、`OPT_HDCP_TMDS*_INTERNAL_LCD 0x21300..`、`OPT_HDA_DP_MULTI_STREAM_DISABLE 0x2134c=1`、`OPT_DISP_MST_CLONE_ENABLE 0x214e4=1`、`OPT_TMDS_VOLT_CTRL_CYA0 0x212ac=0x31`、**`OPT_DP_SPEED_SELECT 0x21224=0` 是 Double Precision（FP64）速度，不是 DisplayPort**、`OPT_DP_DISABLE_PG 0x214c8=0`（DP=double precision，推断）。
- **1070 基线**：显示/HDMI 未被禁（disable=0）；`HDCP_EN=1`；HDA DP 多流 disable=1、MST clone=1 是 board/显示配置默认。
- **其它 SKU**：若某 SKU/移动版显示输出被切：读 `OPT_DISPLAY_DISABLE`/`OPT_DISP_HEAD_DISABLE`/`OPT_HDMI_DISABLE`/`OPT_HDCP_EN`（及 `_CP`、`STATUS_OPT_DISPLAY`、`CTRL_OPT_DISPLAY`）确认是 OPT 切还是硬连线缺失/无接口。候选路径（未测）：VDE 清对应 OPT disable + 重新枚举/重初始化显示引擎；需真实显示器/HDMI sink 与 EDID，可能依赖 VBIOS display table/strap，不保证成功。
- **风险**：禁用显示会丢输出；HDCP/HDMI 涉及密钥/安全路径，不要改 HDCP 密钥或 `OPT_SECURE_HDCP*`；显示类改动 R2/R3，非性能目标不建议。

### 2.7 视频编解码 NVDEC / NVENC / VP8 / VP9（全表 §8，13 条）

- 关键：`OPT_NVDEC_DISABLE 0x21378` / `_CP 0x21458`（1=禁 NVDEC）、`OPT_NVENC_DISABLE 0x21414` / `_CP 0x2145c`（DATA[1:0]，1=禁 NVENC）、`OPT_VP8_VP9_DISABLE 0x21500`（1=禁）、`OPT_NVENC_THROTTLE 0x21610`（1=加 throttle cap）、`OPT_FUSE_UCODE_NVDEC_REV 0x212cc=1`、`CTRL_OPT_NVDEC/NVENC/VP8_VP9`、`STATUS_OPT_NVDEC/NVENC/VP8_VP9`。
- **1070 基线**：NVDEC/NVENC/VP8/VP9 disable 均 0（未被切）；`NVENC_THROTTLE=0`。1070 的 NVENC 支持/会话数还受驱动/产品门与 VBIOS 限制，熔丝只是一位 disable。
- **其它 SKU**：低端/矿卡/移动 SKU 可能把 NVDEC/NVENC 置 1 或仅留部分实例；检查 `OPT_*_DISABLE`（及 `_CP`）、`STATUS_OPT_*`、`CTRL_OPT_*` 与 GPU 实际引擎枚举。候选路径（未测）：VDE 清 OPT disable + 重新初始化引擎；若固件/驱动还检查 VBIOS/产品 SKU 或 `OPT_SECURE_*_DEBUG_DIS`，可能需一起满足但**不要动安全位**。VP8/VP9 同理；若被切是因为硬件缺失则无解。
- **风险**：禁 video 无收益；改 `OPT_NVENC_THROTTLE` 只会加限制；动 NVDEC/NVENC 固件加载/权限位可能影响 ACR/NVDEC 驱动初始化（R1/R2）。

### 2.8 PCIe / IO / XP / 3GIO（全表 §9，27 条）

- 关键：`OPT_PCIE_LANE_DISABLE 0x21394` / `_CP 0x21248`（DATA[1:0]）、`OPT_PCIE_LANE_DEFECTIVE`、`OPT_DISABLE_GEN3_SPEED 0x21250=0`、`OPT_PCIE_BOOT_GEN3_DISABLE 0x21580=0`、`OPT_PCIE_BOOT_GEN23_DISABLE 0x2157c=0`、`OPT_PCIE_DEVIDA 0x214d8=0x1b81`、`OPT_PCIE_DEVIDB 0x2156c=0x1bc1`、`OPT_PCIE_MAGIC_BITS_*`、`OPT_XP_DYNAMIC_EQ_TRAINING_CTRL 0x21548=1`、`OPT_LTSSM_FAILSAFE_TIMEOUT_DIS`、`OPT_ASSR_STICKY_DISABLE`、`OPT_PEX_PLL_EN_TERM100`。
- **1070 基线**：lane disable=0（x16 链路）；Gen3 disable=0；空闲链路训练到 Gen1 x8 是插槽/电源状态，不是熔丝锁；`FLReset-` 见启动链。
- **其它 SKU**：矿卡/低端 SKU 可能切 PCIe lane 或限制 Gen 速率（本卡基线未切）。检查 `lspci -vv` LnkCap/LnkSta、`OPT_PCIE_LANE_DISABLE`/`_CP`、`OPT_DISABLE_GEN3_SPEED`/`BOOT_GEN3_DISABLE`、`STATUS_OPT_PCIE_LANE`。**若 lane 被 OPT 切且物理 lane 存在**，候选路径理论上也是 VDE 清 disable + fundamental reset/SBR 重训练，但风险极高（掉链路/主机无法枚举）；**默认不做**。Gen3 disable 同理，改错会掉到 Gen1/Gen2 或无法训练（R3/禁动）。
- **风险**：PCIe lane/Gen/PHY 校准任何误写都可能使 GPU 从总线消失，需要 BMC 冷启恢复；本卡无 FLR。**不要把 PCIe 当解锁目标。**

### 2.9 NVLink（全表 §10，5 条）

- 关键：`OPT_NVLINK_DISABLE 0x21684`（DATA[7:0]，8 link 位）、`_CP 0x21688`、`CTRL_OPT_NVLINK`、`STATUS_OPT_NVLINK`、`OPT_NVLINK_DEFECTIVE 0x2168c`。
- **1070 基线**：disable=0（默认未禁），但 GP104 消费卡无物理 NVLink connector/PHY；无法凭空产生 NVLink。
- **其它 SKU**：无物理 NVLink 的卡即使 disable=0 也无链路；带 NVLink 的 SKU 若被 disable，可检查 OPT/CP/STATUS 与物理桥接，但 NVLink 还需 VBIOS/board/驱动支持，是否可仅靠清 OPT 恢复未测（推断：需复位/重枚举，且安全）。**不编造具体 SKU**。
- **风险**：写 NVLink 配置可能影响 PCIe/拓扑训练；非本卡目标，R2。

### 2.10 品牌 / DevID / OpenGL / SKU（全表 §11，16 条）

- 关键：`OPT_OPENGL_EN 0x21200`（bit0，NO=0/YES=1，基线 0）、`OPT_NVS_EN 0x214f8=0`、`OPT_VGX_EN 0x21510=0`、`OPT_3D_CLASS_DIS 0x21208=0`、`OPT_MCHIP_EN 0x21204=1`、`OPT_MOBILE 0x2120c=0`、`OPT_INTERNAL_SKU 0x213f4=0`、`OPT_DEVID_SW_OVERRIDE_DIS 0x21584=1`、`OPT_PCIE_DEVIDA 0x214d8=0x1b81`、`OPT_PCIE_DEVIDB 0x2156c=0x1bc1`、`OPT_SUBREVISION 0x2133c=1`。
- **1070 基线**：GeForce，`OPENGL_EN=0`、`NVS_EN=0`、`VGX_EN=0`、`MOBILE=0`、`INTERNAL_SKU=0`、`DEVID_SW_OVERRIDE_DIS=1`（禁 devid 软件覆盖）。
- **RM 品牌链（515 GP104，公开头文件）**：`gpuDetectQuadroDevid_GK104` 看 PCI devid 低 6 位 ≥0x30 → 0x1b81 不过；`gpuReadQuadroSupport_GM107` 读 `PTOP_DEBUG_1 0x22400` bit16 `OPENGL`（本卡 0）；`OPT_OPENGL_EN` 在 GP104 RM 品牌链不直接读（diag 同时看影子与 `PTOP_DEBUG_1`）。`OPT_NVS_EN=0` 才继续走 Quadro 分支。
- **其它 SKU**：若其它 SKU 是 Quadro/专业卡：devid 在 0x30+ 段、`PTOP_DEBUG_1` bit16=1、可能 `OPT_OPENGL_EN=1` 或 `OPT_NVS_EN` 不同；驱动会按品牌开 Quadro caps/Quadro tune。把 GeForce 变 Quadro 的候选路径（**未测**）：① 改 devid 测试（PCI config 0x5c `XVE_OVERRIDE_ID`/`XVE_CYA_3 cfg 0x708` bits19/20，或 VBIOS devid override 表，但 `OPT_DEVID_SW_OVERRIDE_DIS=1` 阻止软件 override，且 SEC2 PR 对 prod 有 HS 检查）；② 改 `PGC6_SCI_STRAP_OVERRIDE 0x10ebb8` bit18（`DEVID_SEL=REBRAND`）或 `XVE_CYA_3` bits19/20 后强复位重锁存；③ 只开硬件快路径（已实测有效，见 [状态报告](pascal-gp104-status.md) §3.4）而不动品牌。
- **风险**：改 devid/strap/`OPT_OPENGL_EN`/`OPT_DEVID_SW_OVERRIDE_DIS`/`OPT_INTERNAL_SKU` 可能触发 SEC2/ACR HS 校验失败（prod 检查 `OPT_INTERNAL_SKU`/`OPT_DEVID_SW_OVERRIDE_DIS`）、驱动签名/WHQL 行为变化、显示/电源管理分支变化；`OPT_MOBILE=1` 会改变功耗策略。R2/R3；品牌路线 `PTOP_DEBUG_1` 精确来源仍 UNKNOWN。

### 2.11 制造 / 晶圆 / 版本身份（全表 §12，23 条）

- 关键：`OPT_VENDOR_CODE 0x2125c=1`、`OPT_FAB_CODE 0x21260=0x19`、`OPT_LOT_CODE_0 0x21264=0x0c21f0c3`、`OPT_WAFER_ID 0x2126c=0x16`、`OPT_X/Y_COORDINATE 0x21270/74=3/6`、`OPT_FUSE_UCODE_{ACR_HS,UDE,ROM_FLASH,IFR_BOOT}_REV 0x21254/58/2a0/2a4`、`OPT_SUBREVISION 0x2133c=1`、`OPT_CP_REV 0x214b8=0x80`、`OPT_FT_REV/DONE/SLT_REV` 等。
- **1070 基线**：身份/版本为 Gigabyte 1070 板；只读参考（部分为 RW 影子但属制造信息）。
- **其它 SKU/风险**：**禁止改写**制造/晶圆/修订/微码版本字段；可能影响固件选择/兼容性或安全校验，且无解锁收益（R2/R3）。

### 2.12 ECC / VPR / WPR（全表 §13，2 条）

- 关键：`OPT_ECC_EN 0x21228`（DATA[0]，0=禁，1=使能；1070 基线 0）、`OPT_VPR_ENABLED 0x2167c=1`、`OPT_WPR_ENABLED 0x215ec=1`（二者归 security 类；基线使能）。
- **1070 基线**：ECC 关闭（GeForce 无 ECC 显存配置）；VPR/WPR 使能（安全内存区域策略）。
- **其它 SKU**：专业卡/Tesla 类 SKU 可能 `OPT_ECC_EN=1` 且显存带 ECC；若低端 SKU 把 ECC 切掉，想打开需 `OPT_ECC_EN` 影子 + FECS `0x409658` ECC override + GR/mem_sys 按 ECC 重新初始化，通常还需 VBIOS/mem 配置与显存 ECC 能力，会改变可用显存/L2，失败可能 open 挂；**未测、风险高、收益低**（性能无增益，只增加 RAS 能力）。**不要动 VPR/WPR/`OPT_PRIV_SEC_EN`/`OPT_SECURE_*`**：破坏 DRM/安全启动/WPR 链，可能触发 SEC2/ACR 错误。
- **风险**：ECC 类 R2（需完整重初始化，非首试）；VPR/WPR R3。

### 2.13 安全 / `OPT_SECURE_*` / 密钥与访问门（全表 §14，160 条）

- 构成：127 条 `OPT_SECURE_*`（占位/门控，不是 PLM 本身）、`OPT_PRIV_*` 密钥/访问位（`OPT_PRIV_SEC_EN 0x21434=1`、`OPT_PRIVKEY_ACC_DIS 0x21324=4`、`OPT_PRIV_SFK_0..3`、`OPT_PRIV_PDI_0/1`、`OPT_PRIV_{PDK,KEK,SBK,ENDORSEMENT}_KEY_*`）、`OPT_PMU_SECURED 0x21598=1`、`OPT_BSI2PMU_SECURE_TAG 0x21410=1`、`OPT_WPR_ENABLED 0x215ec=1`、`OPT_VPR_ENABLED 0x2167c=1`、`OPT_SECURE_FUSE_*` 等。
- **1070 基线**：`OPT_SECURE_*` 127 条中 69 条单 bit=1、57 条=0、1 条 6-bit `0x3f`；`OPT_PRIV_SEC_EN=1`、`OPT_PMU_SECURED=1`、`OPT_BSI2PMU_SECURE_TAG=1`；KEY 组 L0 读为 poison `0xbadf5108`，SFK/PDI 脱敏 `<redacted>`，NOT poison。
- **含义**：硬件/HS 固件用它判 secure/prod 模式、各目标块（PMGR/THERM/PFB/FBPA/FBIO/HDCP/DECODE/RING/PMU/FUSE/GC6 等）的 secure 读写门与 debug 禁用；很多精确消费点 UNKNOWN，但命名和对称结构清楚。
- **其它 SKU**：无解锁意义；不同 SKU 的 prod/dev 熔丝值可能不同。**禁止**把 1 清 0“降安全等级”或写 `OPT_SECURE_*` 尝试绕过 ACR/HS；不要把 KEY 组 poison 当密钥读出/写入。`OPT_PRIV_SFK`/`PDI` 公开值已脱敏，不要推测。R3。

### 2.14 Spare（全表 §15，72 条）

- 71 条 `SPARE_BIT_*`/`SPARE_BIT_ENDIS_*`（`0x21e3c` 起）+ `CTRL_OPT_SPARE_FS 0x21830`/`STATUS_OPT_SPARE_FS 0x21c30`（floorsweep 备用槽）。1070 非零：`SPARE_BIT_0/6/7/13/14/20=1`。用途 UNKNOWN，可能被 PMU/未来 SKU 逻辑消费；只读，R2/RU，不建议写。

### 2.15 Misc（全表 §16，4 条）

- `OPT_CP_REV 0x214b8=0x80`、`OPT_RESET_DELAY_DISABLE`、`OPT_SEC_DISABLE 0x214fc` 等；`OPT_SEC_DISABLE=0`（SEC 引擎使能）、`CTRL_OPT_SEC=0`、`STATUS_OPT_SEC=0`。**不要禁 SEC**（安全引擎）；R2/R3。

## 3. `OPT_*_DEFECTIVE` 语义陷阱（实现者必读）

**实测反例（本卡）**：`OPT_GPC_DEFECTIVE 0x215c4=0`、`OPT_TPC_DEFECTIVE 0x215c8=0`、`OPT_PES_DEFECTIVE 0x21698=0`，且 GPC2 的关闭在熔丝上只是 OPT/OFF 切割；但 GPC2 GPCCS IMEM `0x0000..0x1fff` 的 bits31:28 存在固定坏字（734 word）+抖动坏字（~58 word），入口 `lcall 0x3181` 读成 `lcall 0x3101`，导致 G2 启动 halt、open 61 s 超时。**`DEFECTIVE=0` 只表示“没有出厂缺陷标记”，不等于硬件健康，也不等于所有被 OPT 屏蔽的资源都可用。**

实现要求：

1. **不得**仅凭 `DEFECTIVE=0` 自动开放被 OPT 禁用的 GPC/TPC/PES；不要自动写 `*_DEFECTIVE` 或把 `STATUS_OPT_*` 当作物理存在证明。
2. 开核前/后做健康检查：先在健康 1070 上验证流程；开启后轮询 GPCCS 启动（`CPUCTL=0x60`、MB0=`0x87654321` vs `0x50`、`EXCI` 非 0、`IRQSTAT`），对缺失/异常 GPC 做超时回滚，不要等到 61 s FECS 超时。
3. 保留安全回滚：OPT 影子只经 VDE 易失注入；失败时 `rmmod`/断电回 OTP，不烧 OTP；不要为了“通过”去改 PLM/安全位。
4. 其它 `*_DEFECTIVE`（FBP/FBPA/FBIO/DISPLAY/NVENC/NVDEC/PCIE_LANE/ROP_L2/NVLINK，均见全表 §3/§4/§7–10）同样不能反向证明健康；若为 1，通常是真实熔断/禁用，解锁前必须额外验证。

## 4. 跨 SKU 检查顺序（建议，均未在其它卡实测）

1. 只读基线：PCI config（板型/devid/subsys/`0x700`/`0x708`/`0x718`）、BAR0 内 `STATUS_OPT_*`、`OPT_*` 影子、`*_DEFECTIVE`、`TSTG_INFO_1`/`PTOP_*`、FECS/PLM、`PTOP_DEBUG_1`、`PGC6` strap、`XVE_CYA_3`。
2. 映射目标：SM/L2 → 拓扑/FBP 类；video/display → 对应 OPT disable；品牌 → devid/`PTOP_DEBUG_1`/strap；不要用别的 SKU 的值覆盖本卡自动 sense 的 RAM/时钟/安全位。
3. 若确有被 OPT 切的资源且物理健康假设可检验：用**本卡已验证的 VDE devinit 载荷路径**（易失 registry override）设 `EN_SW_OVERRIDE=1` + 清对应 OPT disable，fresh 重枚举，按 §3 健康检查；失败回滚（SW_RESET/SBR 或断电）。
4. 风险门：OTP 烧写、PLM 改权限、`OPT_SECURE_*`/密钥、PCIe lane/Gen、GC6/PGC6、显示 disable、`OPT_MOBILE`、`OPT_*_DEFECTIVE` 写入一律不做。

## 5. 块外相关寄存器（不属于 `NV_FUSE` 块 `0x21000–0x21f54`）

| 寄存器 | 地址/位置 | 访问/基线 | 语义与实测 |
|---|---|---|---|
| `FEATURE_OVERRIDE_PRIV_LEVEL_MASK` | BAR0 `0x409650` | 实测 stock held-open `0x8f`；VDE 写 `0x77` 可保持 | FECS override 组 PLM；写位在 stock 下仅 L3/HS 可过（与 `0x40965x` 一起）；`0x77` 后 Host L0 写 `0x40965c=0x9` 实测读回 OK |
| `FEATURE_OVERRIDE_QUADRO` | `0x409654` | 实测 stock held-open `0x80`；override `0x998888` | 字段：`SETUP_SMOOTHLINE[1:0]`+OVR[3]、`SETUP_POLYMODE[5:4]`+OVR[7]、`SETUP_TWOSIDED_LIGHT[9:8]`+OVR[11]、`PD_GRAPHICS[13:12]`+OVR[15]、`CLASS_3D[16]`+OVR[19]、`TFQ[20]`+OVR[23]。`0x998888` 打开全部 override；A/B 见状态报告 §3.4（LINE_SMOOTH 29.8×等） |
| `FEATURE_OVERRIDE_ECC` | `0x409658` | 基线 0 | ECC override（SM_LRF/SHM/TEX/LTC/DRAM 及 OVR 位，`dev_graphics_nobundle.h:5259-5289`）；515/580 只读它，未写；**未测**，ECC 高风险 |
| `FEATURE_OVERRIDE_DP_SPEED_SELECT` | `0x40965c` | stock held-open `0x1`；VDE/Host 写 `0x8`/`0x9` 读回 OK | `SM[0]`（0=FULL，1=REDUCED）+`SM_OVERRIDE[3]`；**DP=Double Precision（FP64），不是 DisplayPort**；实测写 0x8/0x9 不改变 CUDA FP32/FP64 吞吐（`dpfull-bench.txt`） |
| `PTOP_DEBUG_1` | `0x22400` | `0x00000000`（只读） | bit16 `OPENGL`（515 `gpuReadQuadroSupport_GM107` 判据）；本卡 0；来源（OTP/strap）UNKNOWN；Host 写 `OPT_OPENGL_EN=1` 后仍 0（推断需强复位/OTP） |
| `PGC6_SCI_STRAP` | `0x10ebb0` | `0x40210f01` | bit18 `DEVID_SEL`（0=ORIGINAL，1=REBRAND）；strap 状态 |
| `PGC6_SCI_STRAP_OVERRIDE` | `0x10ebb8` | `0x00000000` | bit18 可写 override（diag `SetBootStraps` 用它做 `-openGL` REBRAND）；Host 可写性/所需复位/对 `PTOP_DEBUG_1`/devid 的效果**未测** |
| `PGC6_SCI_STRAP_RESENSE` | `0x10ebb4` | 未单独读 | bit18 resense；未测 |
| `XVE_CYA_3` | PCI cfg `0x708` | `0x0001e1ed` | bit19 `STRAP_DEVID_SEL_OVERRIDE_EN`、bit20 `..._VAL`；基线 0；改后需复位重枚举，未测 |
| `XVE_OVERRIDE_ID` | PCI cfg `0x5c` | `0x00000000` | devid/rev override 使能位 [7:4]；`0xab4` PLM `0x8f`；VBIOS 还有 devid override 表（BIT/FWSECLIC），本卡 `DEVID_SW_OVERRIDE_DIS=1` |
| `XVE_RESET_CTRL` | PCI cfg `0x700` | `0x00020ffe` | bit17 `ASSERT_FUNDAMENTAL_RESET_ON_HOT_RESET`（默认 1）；清 0 后 SBR=hot-only（保留 override）；bit0 `GPU_RESET` 写 `0x201` **实测卡死主机，禁止重试** |
| `XVE_SW_RESET` | PCI cfg `0x718` | `0x001480a2` | bit0 `RESET`：SW_RESET，保留 EN_SW/OPT 影子，ENUM=0，下次 open 重跑 devinit |
| `NV_FUSE_EN_SW_OVERRIDE` | BAR0 `0x21040` | 基线 0；post4c 1 | OPT 影子软件覆盖总开关；PLM `0xCF`（Host L0 写忽略，VDE ≥L3 可写） |

更多块外 PLM/寄存器（PGRAPH GPCCS/GPCS、PMU、THERM、PRI ring、PSEC 等）见 [冷值表](pascal-gp104-cold-values.md) 与 [启动链文档](pascal-gp104-boot-chain.md)。

## 6. 数据来源、校验与限制

- 704 条/520 base/512 标量/8 数组 192 槽/215 非零/16 类/7 kind/20 多字段，与生成用机器可读目录（未随 PR）、寄存器清单（未随 PR）及实机 `fuse-dump-baseline.txt`（703 行）逐项校验；`fuse-dump-post4c.txt` 唯一差异 `EN_SW_OVERRIDE 0x0→0x1`（实测）。全表 §20 有完整校验与数据源 SHA-256。
- **限制**：515.50 源码 vs 580.105.08 实机存在版本差；580 静态扫描是启发式（77 条立即数命中，可能假阳/漏检）；`usage_515_count` 只是源码引用计数，不等于行为证明。所有 `OPT_*` 语义按字段名/位域/515 消费点推断，未逐条实测；未列出的跨 SKU 行为均 UNKNOWN。本卡是单卡、单驱动、单板型，结论外推需逐卡验证。
- 公开文档不含密钥材料：KEY 组基线只记 poison `0xbadf5108`，SFK/PDI 值脱敏 `<redacted>`；不含 VBIOS/固件二进制。

## 互链与修订记录

- 互链：[状态报告](pascal-gp104-status.md) · [熔丝全表](pascal-gp104-fuse-catalog.md) · [方法](pascal-gp104-methods.md) · [冷值表](pascal-gp104-cold-values.md) · [启动链](pascal-gp104-boot-chain.md) · [G2 缺陷/复位](pascal-gp104-gpc2-defect.md) · [未决](pascal-gp104-open-questions.md) · [证据归档](evidence/gp104-1b81/README.md) · 上游 [gate-inventory.md](gate-inventory.md) §5 · [open-questions.md](open-questions.md) #20
- 2027-01-02 初版：访问模型、16 类语义、1070 基线、其它 SKU 候选路径、DEFECTIVE 陷阱与块外寄存器。
