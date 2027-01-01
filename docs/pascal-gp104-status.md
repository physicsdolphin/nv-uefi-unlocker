# Pascal GP104（GTX 1070，10de:1b81）解锁研究状态——结论、目标与边界（2027-01-02）

> 对象：NVIDIA GeForce GTX 1070，GP104（`10de:1b81`，Gigabyte `1458:3772`，15/20 SM），测试机，驱动 580.105.08 proprietary。
> 日期：2027-01-01/02（测试会话）。**状态：研究记录，未交付可用开核工具；本卡 SM 数未解锁。**
> 范围：驱动前/驱动加载期硬件锁定面——拓扑/SM、L2、SM 指令发射率、Quadro 特殊管线、其它功能开关与安全边界、复位/重枚举层级；不涉及功耗/频率表、显存超频、OTP 烧写。
> 安全约束：全程未写 OTP/熔丝/strap，未烧 VBIOS；VBIOS 改动只走内核易失 `vbios` registry override；测试机曾因 `XVE GPU_RESET` 卡死并经 BMC 断电恢复。
>
> 一手/二手分层：**实测**=真卡读回/日志（本 PR `docs/evidence/gp104-1b81/`）；**公开头文件/反汇编**=515.50 泄漏源码、硬件头文件、580 二进制静态证据；**推断**=明确标注；**未测**=无证据（UNKNOWN）。
> 冲突裁决：读回 > 泄漏源码 > 参考实现/文档 > 记忆。
>
> 关联：[方法](pascal-gp104-methods.md) · [熔丝语义参考](pascal-gp104-fuse-reference.md) · [熔丝全表](pascal-gp104-fuse-catalog.md) · [冷值表](pascal-gp104-cold-values.md) · [启动链/特权](pascal-gp104-boot-chain.md) · [G2 缺陷与复位](pascal-gp104-gpc2-defect.md) · [未决问题](pascal-gp104-open-questions.md) · [证据归档](evidence/gp104-1b81/README.md)

## 0. 结论速览

| 目标 / 问题 | 最终结论 | 证据级别 | 关键证据 |
|---|---|---|---|
| **SM 15→20** | **拓扑重锁存已打通，但本卡未开成**：VDE devinit 载荷设 `EN_SW_OVERRIDE=1` 并清六只 OPT disable 影子后，fresh devinit 重枚举 `ENUM_GPC=4`、20 TPC/20 PES；但 GPC2 的 GPCCS 一启动就 halt（MISS_INS），FECS 等 mailbox0 到 61 s 超时 `0x25:0x65:1623`。直接原因是 G2 GPCCS IMEM bits31:28 硬件损坏。 | 实测（负结果） | `ev-4gpc-setup.log`、`coldboot-step4d-final-run.log`、`gpccs-imem-stab.txt`、`ev-gpccs-sbrhot.txt` |
| **实现者警示** | **`OPT_*_DEFECTIVE=0` ≠ 硬件健康**：本卡 `OPT_GPC/TPC/PES_DEFECTIVE` 全 0（熔丝记录为 OPT/OFF 切割，无 defect 标记），但 G2 GPCCS IMEM 实测坏。后续实现不得仅凭 DEFECTIVE 位判断可开核，必须做健康检查/回滚/健康卡对照。 | 实测 + 公开头文件 | 见 §3.1、[G2 缺陷文档](pascal-gp104-gpc2-defect.md) |
| **L2 大小** | **已满配 2 MiB，无扩容空间**：`TSTG_INFO_1 0x14058c=0x00020080`（128 KiB × 2 slice × 8 LTC），8/8 LTC、4/4 FBP、8/8 ROP 活跃；GP104 无 L2 扩容熔丝，FBP/LTC 类只能减不能加。不是没测。 | 实测 + 公开头文件 | `open-control-stock-read.txt`、`fuse-dump-baseline.txt` |
| **指令发射率** | **无 Turing/Ampere 式 SM issue-rate 锁可解**：GP104 没有 7 个 `OPT_SM_SPEED_SELECT_*`，515 `grGetSmIssueRateModifier_HAL` 对 Pascal 返回 NOT_SUPPORTED；`OPT_DP_SPEED_SELECT` 是 Double Precision（FP64，不是 DisplayPort）；FECS `0x40965c` 写 `0x8`/`0x9` 实测 CUDA FP32 ~5933 GFLOPS / FP64 232–234 GFLOPS 不变。 | 实测（负结果）+ 公开头文件 | `dpfull-bench.txt` |
| **Quadro 特殊管线** | **硬件快路径已解锁且功能实测有效**：VDE late payload 写 `FECS_FEATURE_OVERRIDE_QUADRO 0x409654=0x998888` 并开 PLM `0x409650=0x77`；headless OpenGL 4.6 A/B：`GL_LINE_SMOOTH` 20.2→601.6 fps（29.8×）、`GL_LIGHT_MODEL_TWO_SIDE` 79.1→1684.4 fps（21.3×）、CAD 15.6→419.1 fps（26.9×）；devid/渲染器仍 GeForce。 | 实测（正结果） | `quadro-bench-A-stock.txt`、`quadro-bench-B-quadfull.txt`、`plm-fecsquad-full-final-read.txt` |
| **其它功能开关 / 其它 SKU** | **704 条熔丝/16 类已全量编目**；1070 上 NVDEC/NVENC/显示/HDCP/PCIe 等未被切，但文档保留其位置/位域/含义与“若其它 GP104 SKU 被切”的检查/候选路径和风险；除 GPC2 拓扑与 FECS Quadro 外未发现第二个可开性能门；安全/密钥/PLM/OTP/PCIe lane/GC6 等列为禁动。 | 实测基线 + 公开头文件；跨 SKU 未测 | [熔丝参考](pascal-gp104-fuse-reference.md)、[熔丝全表](pascal-gp104-fuse-catalog.md) |
| **复位 / 重枚举层级** | **保留 override 的最深中间层已测，仍不能修 G2**：hot-only SBR（cfg 0x700 bit17=0）清 PCI config/BAR/枚举但保留 `EN_SW/OPT` 影子，fresh devinit 再次 `ENUM_GPC=4`，G2 同样 halt；默认 SBR=fundamental reset 清 override 回 OTP；`XVE GPU_RESET` 写 0x201 立刻卡死主机（**禁止重试**）；无 FLR；D3hot `NoSoftRst+`；GC6 未测。 | 实测 + 公开头文件 | `ev-sbr-pre.txt`、`ev-sbr-hot.txt`、`ev-sbr-fund.txt`、`ev-sbr-hot-deep-excerpt.txt` |
| **HS/VDE 写权限** | VDE devinit 载荷实测可写 Host L0 被 PLM `0xCF`/`0x8F` 阻挡的寄存器（`EN_SW_OVERRIDE`、FUSE/PLM、FECS override），有效写权限 **≥L3/HS**；这是本卡所有 OPT 影子实验的载具。 | 实测 + 公开头文件 | `plm-fecsquad-full-final-read.txt`、`open-control-stock-read.txt` |

## 1. 对象与基线

| 项 | 值 | 级别 |
|---|---|---|
| GPU | GeForce GTX 1070，GP104 `10de:1b81` rev a1，SUBSYS `1458:3772` | 实测 |
| BDF | `0000:03:00.0`（上游根端口/桥 `0000:00:02.0`） | 实测 |
| 驱动 / 内核 | 580.105.08 proprietary；Linux 6.12.113+deb13-amd64；Secure Boot disabled | 实测 |
| 规格读回 | 15 SM，CC 6.1，L2 2 MiB，256-bit 显存，VBIOS `86.04.50.40.4A` | 实测 |
| PCIe | cap Gen3 x16；空闲 LnkSta Gen1 x8（早期一次冷启 Gen3 x8）；`FLReset-`；BAR1 256 MiB | 实测 |
| 基线拓扑 | `PTOP_SCAL_GPCS 0x22430=4`、`TPC_PER_GPC 0x22434=5`、`FBPS 0x22438=4` | 实测 |
| 基线禁用 | `OPT_GPC_DISABLE 0x21350=0x4`（bit2）、`OPT_TPC_DISABLE 0x21354=0x7c00`、`OPT_PES_DISABLE 0x21690=0x1c0` 及 `_CP` 镜像；`STATUS_OPT_GPC 0x21c1c=0x34`、`TPC(2)=0x1f`、`PES(2)=0x7` | 实测 |
| 缺陷标记 | `OPT_GPC_DEFECTIVE 0x215c4=0`、`OPT_TPC_DEFECTIVE 0x215c8=0`、`OPT_PES_DEFECTIVE 0x21698=0`（全部 `*_DEFECTIVE=0`） | 实测 |
| L2 参数 | held-open `TSTG_INFO_1 0x14058c=0x00020080`；`PTOP_LTCS 0x22454=8`、`PTOP_LTC_PER_FBP 0x22450=2`；CUDA `L2_CACHE_SIZE=2097152` | 实测 |
| VBIOS | `86.04.50.40.4A`；试验镜像 `vbios-step4d-final.bin`（256 KiB，SHA-256 `6d1a7b98…3605ba`）仅经易失 registry override 使用 | 实测 |

完整寄存器/熔丝基线见 [冷值表](pascal-gp104-cold-values.md) 与 [熔丝全表](pascal-gp104-fuse-catalog.md)。**版本差声明**：源码/头文件分析基于 2022 泄漏的 515.50 `integ` 树，实机驱动为 580.105.08；关键寄存器行为均以 580 实机读回为准，580 二进制只做了符号/立即数静态扫描（启发式），未做完整反编译核对。

## 2. 启动链与写入能力（摘要）

- **VBIOS POST/DEVINIT**：VBIOS（256 KiB ROM，PCIR 链含 legacy VGA/EFI/私有子镜像；EFI 容器熵≈8.0、无明文 PE，内部实现未解析）在开机阶段运行；DEVINIT 是 VDE Falcon 上的 BIP3 字节码脚本（`0x85b9..0xd2ad`，入口 `0x85e1`），包含时钟/PLL、热/电源、PCIe、PRI-ring 枚举（`0x90c7`）与 PGRAPH 引擎复位序列（`0x8faa..0x8fcb`）。详见 [启动链文档](pascal-gp104-boot-chain.md)。
- **PMU/SEC2/ACR**：PMU 在 VBIOS 阶段已启动并按 `NV_FUSE_STATUS_OPT_GPC` 建状态；OS 驱动加载 `nvidia/gp102/sec2/{desc,image,sig}.bin`（旧三元组容器，明文 fuc4）与 `acr`、`gr` 固件；每个 falcon 由自身 BROM 硬件验签，SEC2/ACR 负责搬运/启动目标固件（与上游 [fuc4-gp102-sec2-audit.md](fuc4-gp102-sec2-audit.md) 结论一致：无 Turing 式单一无界长度 booter 对象，无 GSP/WPR2/FWSEC）。
- **VDE devinit 载荷的写权限**：我们用修改 VBIOS 的 VDE 脚本注入早期/晚期载荷（early 约 133 B + late 最多 256 B 代码空间；通过 `/proc/driver/nvidia/registry` 的 `vbios` 二进制键在下次 open 生效，不写 flash）。实测载荷能写 Host L0 被 PLM 阻挡的寄存器（`0x20324`/`0x409650` 等从 `0x8f` 改到 `0x77`；写 `EN_SW_OVERRIDE=1`、清六只 OPT 影子、写 `FECS_OVERRIDE_QUADRO`），证明 VDE 有效权限 ≥L3/HS。Host L0 直接写 `EN_SW_OVERRIDE` 被忽略（PLM `0x217f8=0xCF`，写仅 L2+）。
- **特权门**：PLM 字段 bits[2:0]=读允许 L0/L1/L2、bits[6:4]=写允许 L0/L1/L2，**1=允许**；L3/HS 不在 mask 中。关键 mask：`FUSE_OPT_PRIV_LEVEL_MASK 0x217fc=0xff`（OPT 读写放行，但写另受 `EN_SW_OVERRIDE` 与 OTP `SW_OVERRIDE_FUSE` 门控）、`FUSE_CTRL_PRIV_LEVEL_MASK 0x217f8=0xcf`、`FUSE_WDATA_PRIV_LEVEL_MASK 0x217f4=0x8f`。PLM/写边界详见 [启动链/特权文档](pascal-gp104-boot-chain.md) 与 [熔丝参考](pascal-gp104-fuse-reference.md)。

## 3. 逐目标结果

### 3.1 SM 数量（15→20）

**做过什么**：用 VDE devinit 载荷四组实验：

| 实验 | 写入/动作 | 结果（实测） |
|---|---|---|
| 基线 3GPC | 原厂 | `STATUS_GPC=0x34`、`TPC2=0x1f`、`PES2=7`、`ENUM_GPC=3`、open OK ~0.75 s，15 SM |
| T1 | 只清 `OPT_TPC_DISABLE`（GPC 仍禁） | `ENUM_GPC=3`、open OK 0.22 s（TPC 清 0 但整 GPC 仍禁用） |
| T2 | 只清 `OPT_GPC_DISABLE/CP`（TPC/PES 保持禁） | fresh devinit `ENUM_GPC=4`，但 G2 `FS_GPC=0x00040000`（0 TPC）；open 0.384 s 快速失败 `0x24:0x51:1590`（StateInit `NV_ERR_NO_MEMORY`） |
| **step4d** | 清六只 OPT disable 影子（GPC/TPC/PES + `_CP`） | fresh devinit `ENUM_GPC=4`（G0..G3 均 `FS_GPC=0x00040005`、5 TPC）；G2 GPCCS 启动即 halt，open **61.07 s** 超时 `0x25:0x65:1623` |

**为什么失败**：4GPC 下 G0/G1/G3 的 GPCCS 正常进入 `CPUCTL=0x60`、`MB0=0x87654321`；G2 为 `CPUCTL=0x50`、`IRQSTAT=0x10`、`EXCI=0x00a0508e`（`EXCAUSE=MISS_INS`，`EXPC=0x508e`；hot-only SBR 后一次为 `0x00a070de`）、`MB0=0`。G2 的 GPCCS 永远不写自己的 mailbox0（`0x87654321`），FECS 初始化聚合不完成（FECS 自己的 mailbox0 保持 0），直到 61 s 超时。Host 读回 G2 GPCCS IMEM 发现仅首 8 KiB（`0x0000..0x1fff`）的 **bits31:28** 存在固定坏字（734 word）与抖动坏字（~58 word），入口 `lcall 0x3181` 被读成 `lcall 0x3101`；G0/G1/G3 IMEM 完全一致且稳定（完整 sha256 `51f87e93…55a0`）。G2 的 PCHIPLET_PWR/L2/MMU 配置与其它 GPC 一致（`MMU_LTCS=8` 等），排除了“缺 L2/供电配置”。详见 [G2 缺陷与复位文档](pascal-gp104-gpc2-defect.md)。

> **⚠ 实现者必须注意：没有 DEFECT 标记 ≠ 硬件健康。**
> 本卡 `OPT_GPC_DEFECTIVE` / `OPT_TPC_DEFECTIVE` / `OPT_PES_DEFECTIVE` 全为 0，熔丝只把 GPC2 的关闭记录为 OPT/OFF 切割；但 G2 GPCCS IMEM 实测损坏（本卡是反例）。
> 因此：不得把 `DEFECTIVE=0` 当作可安全开核的证明；后续实现应在开启被 OPT 禁用的 GPC/TPC 前加入健康判别/保护：健康 1070 对照验证、开核后检查 GPCCS 启动（`CPUCTL=0x60`/`MB0=0x87654321` vs `0x50`/`EXCI`）、保留失败回滚与超时策略、不要对 `DEFECTIVE=0` 的卡自动整 GPC 强开。

**修复/绕过候选（均未验证）**：① 在 PGRAPH 上电后找 L2/HS 写点重写/搬迁 GPCCS ucode 到 IMEM 上部（CFG_FALCON 报 0x3800 B；已 dump 的 `0x2000..0x33ff` 与健康 GPC 一致，`0x3400..0x37ff` 未 dump）；② 验证另一张 GPC2 健康的 1070；③ 绕过 GPCCS2 只用 GPC2 TPC/SM（可能不支持上下文切换）。见 [未决问题](pascal-gp104-open-questions.md)。

### 3.2 L2 大小

- 实测 held-open `TSTG_INFO_1 0x14058c=0x00020080`：`SLICE_SIZE_IN_KB[15:0]=0x80=128 KiB`，`SLICES_PER_L2[20:16]=2`；`PTOP_LTCS=8`、`PTOP_LTC_PER_FBP=2`、`ENUM_FBP=4`、`ENUM_ROP=8`。
- 515 `mem_sys_gp100.c` 公式：`numActiveLTCs × SLICE_SIZE_IN_KB × SLICES_PER_L2 × 1024` → 8×128 KiB×2 = **2 MiB**；CUDA `L2_CACHE_SIZE=2097152` 一致。所有 FBP/ROP_L2/FBPA/FBIO disable 基线为 0，`STATUS_OPT_FBP=0x30` 仅不存在槽 4/5。
- 结论：GP104 只有减 L2 的 disable 位，没有 L2/LTC 扩容熔丝；`RM_L2_MAX_WAYS_SYSMEM` 只改 RM 上报的一半容量，不改硬件。**L2 目标已闭合（最大 2 MiB）。**

### 3.3 指令发射率

- 源码：515 `subdeviceCtrlCmdKGrGetSmIssueRateModifier_IMPL` → `grGetSmIssueRateModifier_HAL` 仅 TURING→TU102、AMPERE→GA100 分支，Pascal 落到 `NV_ERR_NOT_SUPPORTED`；GP104 头文件没有 TU/GA 的 `FEATURE_READOUT_1`/`OPT_SM_SPEED_SELECT_*` 族。
- Pascal 仅有两颗相近 1-bit 熔丝：`OPT_DP_SPEED_SELECT 0x21224=0`（Double Precision/FP64，不是 DisplayPort）与 `OPT_SHF_SPEED_SELECT 0x2159c=0`（515/580 无消费者，语义未测）；`OPT_GPC2CLK_CAP 0x2142c=0`、`OPT_FEATURE_FUSES_OVERRIDE_DISABLE 0x213f0=0` 同样无消费者证据。
- 实测：VDE/Host 写 FECS `FEATURE_OVERRIDE_DP_SPEED_SELECT 0x40965c` 为 `0x8`（FULL+OVR）或 `0x9`（REDUCED+OVR）均读回、open 正常；手写 PTX CUDA 基准 FP32 ~5933 GFLOPS、FP64 232–234 GFLOPS，两者都不变（`dpfull-bench.txt`）。**未发现可解锁的通用发射率增益。**

### 3.4 Quadro 特殊管线

- 寄存器：`0x409654` `FEATURE_OVERRIDE_QUADRO`（字段 SETUP_SMOOTHLINE[1:0]+OVR[3]、SETUP_POLYMODE[5:4]+OVR[7]、SETUP_TWOSIDED_LIGHT[9:8]+OVR[11]、PD_GRAPHICS[13:12]+OVR[15]、CLASS_3D[16]+OVR[19]、TFQ[20]+OVR[23]）；PLM `0x409650` stock held-open `0x8f`。
- 实测：VDE late payload 写 `0x409650=0x77`、`0x409654=0x998888`，open 0.574 s 成功并保持（`plm-fecsquad-full-final-read.txt`）；stock 对照 open 0.765 s、`0x409650=0x8f`、`0x409654=0x80`（`open-control-stock-read.txt`）。
- 功能 A/B（headless EGL OpenGL 4.6，1920×1080 FBO，`NVIDIA GeForce GTX 1070/PCIe/SSE2`，10 iters）：

| workload | stock `0x80` fps | override `0x998888` fps | 比值 |
|---|---:|---:|---:|
| baseline_flat_tris（控制） | 2178.1 | 2176.4 | 1.00× |
| smooth_lines_960k（`GL_LINE_SMOOTH`） | 20.2 | 601.6 | **29.8×** |
| polymode_wire_640k（控制；stock 已 QUADRO） | 951.3 | 775.4 | 0.82× |
| twosided_lit_640k（`GL_LIGHT_MODEL_TWO_SIDE`） | 79.1 | 1684.4 | **21.3×** |
| cad_twosided_smooth_wire | 15.6 | 419.1 | **26.9×** |

- 边界：PCI devid 仍 `0x1b81`、`PTOP_DEBUG_1 0x22400=0`、渲染器字符串仍 GeForce；驱动侧 Quadro caps/Quadro tune（品牌门）未改。品牌 strap 路线（`PGC6_SCI_STRAP_OVERRIDE 0x10ebb8` bit18 / `XVE_CYA_3` cfg 0x708 bits19/20）未测。

### 3.5 其它功能开关与其它 SKU

- 704 条熔丝/16 类已全量编目（[全表](pascal-gp104-fuse-catalog.md)）；1070 基线上 NVDEC/NVENC/VP8/VP9/显示/HDMI/HDCP/PCIe lane/PCIe Gen3 均未被禁（disable=0），`OPT_HDCP_EN=1`，`OPT_VPR_ENABLED=1`、`OPT_WPR_ENABLED=1`、`OPT_PRIV_SEC_EN=1`、`OPT_DEVID_SW_OVERRIDE_DIS=1`、`OPT_ECC_EN=0`、`OPT_OPENGL_EN=0`、`OPT_MOBILE=0`、`OPT_INTERNAL_SKU=0`。
- **给其它 GP104/10 系卡的检查与候选面**（均未在其它卡实测，标未测/推断；不编造具体 SKU 刀法）：
  - 若其它 SKU 的 `OPT_NVDEC_DISABLE`/`OPT_NVENC_DISABLE`/`OPT_VP8_VP9_DISABLE` 等被置 1：先在 `EN_SW_OVERRIDE=1` 下清对应 OPT 影子（VDE 载荷路径，Host L0 自身被 EN_SW PLM 挡），再重新初始化/重启相应引擎；是否只靠影子即可让固件接受需逐卡验证。
  - 若 ECC 被切或要开：`OPT_ECC_EN 0x21228` + FECS `0x409658`/ECC 配置；需 GR/mem_sys 重初始化，会改变可用显存/L2，风险高，未测。
  - 若显示/HDCP 被切：`OPT_DISPLAY_DISABLE`/`OPT_DISP_HEAD_DISABLE`/`OPT_HDMI_DISABLE`/`OPT_HDCP_EN` 等；需要显示 sink 与重初始化，未测。
  - 若 PCIe lane 被切：**不要动**（`OPT_PCIE_LANE_DISABLE` 禁动，会掉链路）；PCIe Gen2/Gen3 速率是另一条配置空间/PLM 车道，不是本文目标。
  - 品牌/OpenGL：`OPT_OPENGL_EN 0x21200` 在 GP104 RM 品牌链不直接读；`PTOP_DEBUG_1` bit16 与 `OPT_NVS_EN`/`OPT_DEVID_SW_OVERRIDE_DIS` 才在品牌链上；FECS Quadro 快路径已独立做到硬件功能，无需品牌。其它 SKU 的 DevID/brand strap 路线未测。
  - 其它开关含义/位域/风险见 [熔丝参考](pascal-gp104-fuse-reference.md) 与 [全表](pascal-gp104-fuse-catalog.md)。

### 3.6 复位 / 重枚举层级

| 机制 | 触发 | 对 EN_SW/OPT 影子 | 结果 |
|---|---|---|---|
| PRI ring 重枚举 | `0x12004c CMD=3`（stock devinit 0x90c7） | 保留 | 重读当前影子；step4d 得 `ENUM_GPC=4` |
| PGRAPH 引擎复位 | `NV_PMC_ENABLE 0x200` | 保留 | 整个 PGRAPH（无 per-GPC 位）；devinit 已做 |
| XVE SW_RESET | cfg 0x718 bit0=1→0 | 保留 `EN_SW=1`/OPT 影子 | Fn0 除 XVE；`ENUM_GPC=0`；下次 open 重跑 devinit、再得 `ENUM_GPC=4` |
| **hot-only SBR** | 清 cfg 0x700 bit17=0 后根端口 bridge 0x3e bit6 | **保留** `EN_SW=1`、六影子=0、`STATUS=0x30` | 清 PCI config/BAR、`ENUM=0`、`PTOP=0`；fresh open `ENUM_GPC=4`，G2 仍 halt；open 61.245 s `0x25:0x65:1623` |
| **默认 SBR = fundamental reset** | cfg 0x700 bit17=1（init `0x00020ffe`） | **清 override**：`EN_SW=0`，影子恢复 OTP `4/0x7c00/0x1c0`，`STATUS=0x34` | 整个 GPU 重锁存；随后 stock open 0.740 s、`ENUM_GPC=3` |
| 冷重启 / BMC 断电 | BMC power cycle | 清 override，同 OTP | 下次 open 若再用 step4d payload 仍可重枚举 4 GPC，同样 61.07 s 失败 |
| **XVE GPU_RESET** | cfg 0x700 bit0=1（写 `0x201`） | 未测（主机立即卡死） | **禁止重试**：SSH 失联、journal 突断、BMC 仍 power on；只能 BMC 断电恢复 |
| D3hot→D0 | PMCSR | — | `NoSoftRst+`（PMCSR bit3=1）：不产生软复位，不是更深复位；未做 live 实验 |
| PGC6/GC6 | PMU BSI `MODE=GC6` + PGC6 `SCI_CNTL.ENTRY_TRIGGER=2` | 预期 full-reset 级（未测） | 整芯片/核心电源门控，PLM L2+、BSI 读 host poison `0xbadf5108`；退出依赖 PMU/SCI，未测 |
| RPPG | `NV_PPWR_PMU_RPPG_CTRL 0x10a6e4` 等 | 非逻辑复位 | 仅 SRAM/partition 门控 |
| PCIe FLR | DevCtl FLR | n/a | 硬件 `FLReset-`，RM HAL 无实现 |

完整实验与危险记录见 [G2 缺陷与复位文档](pascal-gp104-gpc2-defect.md)。

## 4. 方法与复现（摘要）

- 平台：测试机（Linux，Secure Boot 关闭，`iomem=relaxed iommu=pt nvcanary=1`，GRUB 串口 console 到 SOL；`nvidia-persistenced` 禁用）。BDF 每轮重新按 `10de`/`030000` 解析，不沿用固定地址；/dev/nvidia* 在冷启后手动 `mknod`。
- 易失 VBIOS override：将 256 KiB VBIOS 镜像（含 BIP3/VDE 补丁）写入 `/proc/driver/nvidia/registry` 的 `vbios` 二进制键，再 open `/dev/nvidia0`；`rmmod nvidia` 即清除。VBIOS 补丁保持镜像/PCI ROM 校验和，且不触碰 VBIOS 芯片。
- 写权限/复位实验：Host L0 只读探针（sysfs BAR0 mmap + PCI config）与 `sw_reset_probe`（XVE SW_RESET）、`pci_sbr_reset`（hot-only/fundamental SBR）；`XVE GPU_RESET` 只记录危险，禁止重试。恢复：BMC `ipmitool ... chassis power off/on`；卡死时不做软重启。
- GPCCS 读回：Falcon host data port（只写 `IMEMC`/`DMEMC` 指针，读 `IMEMD`/`DMEMD`），只在 `PMC_ENABLE.PGRAPH` 使能时读取；同时记录 `CPUCTL`/`IRQSTAT`/`EXCI` 与 mailboxes。
- 基准：CUDA 手写 PTX 微基准（`dpfull-bench.txt`）与 headless EGL/OpenGL 4.6 FBO 基准（`quadro-bench-*.txt`）；同机同驱动 A/B。
- 完整命令、payload/ oracle 流程、恢复与禁止项见 [方法文档](pascal-gp104-methods.md) 与 `docs/evidence/gp104-1b81/README.md`。
- **工具集成（2027-01-02，Post-0.9.14）**：`tools/ssdiag`（Windows）与 `tools/diag-unlock.py`（Linux）的默认报告已接入 Pascal/10-series（GP100/102/104/106/107/108）只读全量扫描：PTOP/ENUM/FECS/PGC6/PLM 关键寄存器、GPCCS 状态、拓扑/OPT 状态，以及 704 条 `NV_FUSE` 目录（`0x21000..0x21f54`；`FUSEWDATA` 只写不读、`OPT_PRIV_SFK_*`/`PDI_*` 脱敏、`0xbadf5108`/`0xbadf510c` poison 分桶）。Pascal 上 `--fuse-window` 扫 `0x21000..0x21f54` 并跳过只写寄存器，`--fuserows`/`--reapply` 拒绝写路径；输出固定提示 `OPT_*_DEFECTIVE=0` 不等于硬件健康。

## 5. 未决与下一步

开放问题表、关闭路径和“不做清单”见 [pascal-gp104-open-questions.md](pascal-gp104-open-questions.md)。核心未决：G2 IMEM 写入/搬迁或绕过（驱动后 L2/HS 写点未找到）；换健康 1070 验证拓扑路线；品牌 strap（Quadro tune）；GC6/PGC6 行为；`GPU_RESET` 确切范围（不建议试）。**已关闭/不成立**：只靠 GPC 级清 disable（T2 得 0 TPC）；靠复位深度修 G2；L2 扩容；通用 SM issue-rate 锁；Pascal FLR。

## 6. 文档与证据索引

建议阅读顺序：本报告（结论与边界）→ [启动链/特权](pascal-gp104-boot-chain.md)（原理）→ [G2 缺陷/复位](pascal-gp104-gpc2-defect.md)（失败根因）→ [方法](pascal-gp104-methods.md)（复现）→ [熔丝参考](pascal-gp104-fuse-reference.md)/[全表](pascal-gp104-fuse-catalog.md) → [冷值表](pascal-gp104-cold-values.md) 与 [证据归档](evidence/gp104-1b81/README.md)。

- [pascal-gp104-methods.md](pascal-gp104-methods.md) — 方法、工具、复现、安全/危险
- [pascal-gp104-fuse-reference.md](pascal-gp104-fuse-reference.md) — 熔丝访问模型、逐类含义/位域/写路径/风险、跨 SKU 面
- [pascal-gp104-fuse-catalog.md](pascal-gp104-fuse-catalog.md) — 704 条全表（脚本生成）
- [pascal-gp104-cold-values.md](pascal-gp104-cold-values.md) — 基线/冷值/关键寄存器
- [pascal-gp104-boot-chain.md](pascal-gp104-boot-chain.md) — 启动链、信任根、特权/攻击面
- [pascal-gp104-gpc2-defect.md](pascal-gp104-gpc2-defect.md) — G2 GPCCS IMEM 缺陷与复位层级
- [pascal-gp104-open-questions.md](pascal-gp104-open-questions.md) — 未决/下一步
- [docs/evidence/gp104-1b81/README.md](evidence/gp104-1b81/README.md) — 本 PR 证据归档（README + 精选日志）
- 上游既有 Pascal 相关文档：[fuc4-gp102-sec2-audit.md](fuc4-gp102-sec2-audit.md)（SEC2 fuc4 审计）、[gate-inventory.md](gate-inventory.md) §5（未来行补录）、[open-questions.md](open-questions.md) #20（Pascal/Volta 车道）。

## 7. 来源与修订记录

- 实机来源：本 PR `docs/evidence/gp104-1b81/` 的精选日志/摘录；全量 153 文件/6.2 MB 含二进制原始归档未随 PR 提交（关键文件 SHA-256 见证据 README）。
- 静态来源：515.50 泄漏树 `drivers/common/inc/hwref/pascal/gp104/{dev_fuse.h,dev_graphics_nobundle.h,dev_gc6_island.h,dev_nv_xve.h,dev_master.h}`、`drivers/resman/src/physical/gpu/...`、`uproc/sec2/...`、`pmu_sw/prod_app/...`；580.105.08 `nvidia.ko` 静态符号/立即数扫描（启发式，已在熔丝表标明）。
- 修订：2027-01-02 初版（整理 2027-01-01 研究结果；包含 L2/发射率/Quadro/其它开关/复位/实现者警示）；同日补记 ssdiag/diag-unlock Pascal 只读全量扫描集成。
