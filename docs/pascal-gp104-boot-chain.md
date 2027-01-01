# Pascal GP104 启动链与特权模型——从 VBIOS/DEVINIT 到 SEC2/ACR/FECS/GPCCS 与 RM（2027-01-02）

> 对象：GTX 1070 / GP104 `10de:1b81`，实机驱动 580.105.08；源码对照 2022 泄漏的 515.50 `integ` 树（路径下文 `L/` = `drivers/common/inc/hwref/...`、`drivers/resman/...`、`uproc/...`、`pmu_sw/...`）。
> 日期：2027-01-02。**状态：研究记录；基于实机读回 + 515 源码静态分析，非完整固件逆向。**
> 证据口径：**实测**（本卡读回/日志）；**公开头文件/反汇编**（515 源码、580 二进制静态扫描）；**推断**；**未测（UNKNOWN）**。
> **版本声明**：源码/头文件为 515.50，实机是 580.105.08；两者结构结论按 515 源码，具体寄存器行为以 580 实机读回为准；580 仅做符号/立即数启发式扫描，未完整反编译。
>
> 关联：[状态报告](pascal-gp104-status.md) · [方法](pascal-gp104-methods.md) · [熔丝参考](pascal-gp104-fuse-reference.md) · [冷值表](pascal-gp104-cold-values.md) · [G2 缺陷/复位](pascal-gp104-gpc2-defect.md) · [未决](pascal-gp104-open-questions.md) · 上游 [fuc4-gp102-sec2-audit.md](fuc4-gp102-sec2-audit.md)、[gate-inventory.md](gate-inventory.md) §5

## 0. 结论速览

| 阶段/问题 | 结论 | 证据级别 |
|---|---|---|
| VBIOS ROM | 256 KiB，PCIR 链含 legacy VGA、EFI（熵≈8.0、无明文 PE，私有容器，内部 UNKNOWN）、私有子镜像；DEVINIT 是 VDE Falcon 上的 BIP3 字节码脚本（`0x85b9..0xd2ad`，入口 `0x85e1`） | 实测 + 公开头文件 |
| DEVINIT 完整性 | 脚本体 `0x85b9..0xd27d` 由 48 B 尾部（`0xd27d`，H0 16B + H1 16B ×2）校验；改脚本但不更新尾部会在执行后快速失败 `0x31:0xffff:2767`；从 PMU DMEM `0x4c0`/`0x4e0` 捕获硬件算出的 H0/H1 后可生成 final 镜像通过（oracle/final 流程） | 实测 |
| PMU | VBIOS/预驱动阶段已启，早期读 `STATUS_OPT_GPC` 建状态；运行在 HS+lockdown（`SCTL=0x3002`、`SCP_CTL_STAT HSMODE=1`、LOCKDOWN=1）；Host L0 写其内部寄存器被忽略（即使 PLM 允许） | 实测 + 公开头文件 |
| OS 驱动固件 | `nvidia/gp102/sec2/{desc,image,sig}.bin`（旧三元组、明文 fuc4）；SEC2 由 BROM 验签；SEC2/ACR 只搬运/启动目标 falcon，目标（FECS/GPCCS/GPCS 等）由各自 BROM 验签；无 GSP、无 WPR2/FWSEC | 公开头文件 + 上游审计 |
| 特权模型 | L0=Host CPU、L1 未用、L2=LS、L3=HS；PLM bits[2:0] 读允许、bits[6:4] 写允许（**1=允许**），L3 不受 mask 限制；PLM 门控 + falcon HS/lockdown 共同决定写边界 | 公开头文件 + 实测 |
| Host L0 边界 | 直接写 `EN_SW_OVERRIDE`/SEC2 SCTL/PMU 内部 reg 被忽略；`OPT_*` 影子在 `EN_SW=0` 时写被忽略；`CTRL_OPT_*` 可写但只能加禁 | 实测 |
| **VDE 写权限** | 修改后的 DEVINIT 载荷实测可写 PLM `0x8f→0x77`、设 `EN_SW_OVERRIDE=1`、清六只 OPT disable、写 FECS override → 有效权限 **≥L3/HS**；这是本工作全部 OPT/功能 override 的载具 | 实测 |
| 拓扑重锁存 | RM PreInit/StateInit 在 open 时读 `ENUM_GPC/FBP/ROP`、`STATUS_OPT_*`、`GPCCS_FS_GPC`、`PTOP_*`；fresh devinit 重跑 PRI-ring 枚举即可重新锁存；Pascal **无 FLR**，可用 XVE SW_RESET 或 SBR 触发下次 open 重跑 devinit | 实测 + 公开头文件 |
| 攻击面现状 | 可用：VDE devinit 载荷（经易失 VBIOS registry override，无需刷 flash）；已知但未利用：SEC2 ACR 主机 WPR 描述符面、VBIOS EFI 黑盒、品牌 strap；Turing 的 GSP booter 长度漏洞在 Pascal 不存在 | 实测 + 公开头文件 |

## 1. 启动时序（通电到 RM open）

1. **复位/上电**：GPU 从 PCIe 复位释放；VBIOS 由主板固件（UEFI GOP/legacy VBIOS）执行。VBIOS 256 KiB ROM：`0x00000` legacy VGA、`0x0F000` EFI（code type `0x03`）、`0x1FA00`/`0x2D400` 私有子镜像（`0xE0`）、`0x37E00`/`0x38800`（`0x70`）。EFI 容器熵≈8.0、无 `MZ`/`PE`、无常见压缩头，**内部代码/验签边界未解析（UNKNOWN）**。
2. **PMU 启动与 DEVINIT**：VBIOS 中的 PMU/DevInit 固件启动 PMU，并由 VDE Falcon 执行 DEVINIT BIP3 字节码脚本（`0x85b9..0xd2ad`）。脚本做时钟/PLL、热/电源、PCIe、显存/PFB、PRI-ring 枚举（子程序 `0x90c7`）与 PGRAPH 引擎复位（`0x8faa..0x8fcb`），最后写 `PTOP_SCRATCH1`（`0x2240c`）bit1 `DEVINIT_COMPLETED`（`0xCC30`）。脚本主体 `0x85b9..0xd27d` 受 48 B 尾部校验（§2）。PMU 源码 `pmu_sw/prod_app/clk/pascal/pmu_clkcntrgp100.c:212-234` 的 `clkCntrGpcMaskGet_GP100` 在早期读 `NV_FUSE_STATUS_OPT_GPC` 建时钟计数器；因此 **PMU 状态按当时 OPT 影子生成**（实测：devinit 早期清影子后 4 GPC 能起，但热/电源相关状态仍可能来自旧的早期值；PMU 状态重建机制 UNKNOWN）。
3. **PCIe/枚举**：VBIOS 跑完后系统枚举到 GPU；`FLReset-`（无 FLR）。`PTOP_SCRATCH1` bit1=0 时下次 RM open 会跑 devinit；为 2 时跳过（除非先复位/清 scratch）。实测 `root port` SBR 或 `SW_RESET` 后 `PTOP_SCRATCH1`/`ENUM_GPC` 归 0，fresh open 重跑 devinit。
4. **OS 驱动（KMD 580.105.08）**：`modprobe nvidia` 后，open `/dev/nvidia0` 时 RM 初始化：
   - 读取 VBIOS（可被 `/proc/driver/nvidia/registry` 的 `vbios` 二进制键易失覆盖，需先 `rmmod`/无人持有设备）。
   - 加载 SEC2 固件（`nvidia/gp102/sec2/{desc,image,sig}.bin`；`image.bin` 99072 B、`image-1.bin` 109568 B、`desc.bin` 656 B、`sig.bin` 192 B；旧三元组容器，明文 fuc4，`fuc4-gp102-sec2-audit.md` §5a：SEC2 镜像内无软件 SHA/RSA 验签原语，验签在每个 falcon 自己的 BROM）。
   - SEC2 进入 HS（`UCODE_LEVEL==2`、LS/HS、PMB PLM 等检查）；`sec2Raise/LowerPrivLevelMasks_GP10X` 只临时改 SEC2 自己的 `FALCON_RESET/ENGCTL` PLM，不写 `NV_FUSE_OPT_PRIV_LEVEL_MASK`（515 源码；rg 结果无对 `FUSE_OPT_*` 的写）。
   - SEC2 执行 ACR 任务：主机驱动在 FB 的 WPR 区放 `LSF_WPR_HEADER`、LSB 头与固件包；SEC2/ACR 解析头里的 offset/size，经 256 B 对齐块把目标固件搬到 FECS/GPCS/GPCCS 等 falcon 的 IMEM/DMEM；目标 falcon 各自 BROM 验签后启动（`task_acr.c:1118-1260`、`sec2_acrgp10x.c`、上游审计 §5a）。
   - FECS/GPCS/GPCCS 运行；FECS 等待各 GPC 的 GPCCS 初始化（mailbox0=1/`0x87654321` 类握手）。G2 GPCCS 在本卡因 IMEM 缺陷 halt，FECS 等 mailbox0 到 61 s 超时 → `RmInitAdapter failed! (0x25:0x65:1623)`（实测；见 [G2 缺陷文档](pascal-gp104-gpc2-defect.md)）。
   - Bus HAL 读 `STATUS_OPT_GPC/TPC_GPC/PES_GPC` 与 PRI-ring `ENUM_GATE` 结果建拓扑（`busGetGPCMask_GM107` 等；GP104 max GPC=4/TPC=5/PES=3）；PMU/PSEC 等 PLM 被 RM 重锁（实测 held-open：PMU IMEM PLM `0x77→0x8f`、CPUCTL PLM `0x77→0xcf`；PSEC SCTL PLM `0x47→0xcf`）。
   - 驱动在 CUDA 侧报 15 SM、L2 2 MiB（与 3 GPC 拓扑一致）。

## 2. VBIOS DEVINIT 的完整性/“签名”与 oracle

- 脚本体 `0x85b9..0xd27d`（0x4cc4 B）被散列/校验，尾部 48 B（`0xd27d..0xd2ac`）为 3 个 16 B 槽：S0=H0@`0xd27d`，S1=H1@`0xd28d`，S2=H1 重复@`0xd29d`。算法/密钥未逆向（UNKNOWN）。
- **实测 oracle 行为**：保持 stock 尾部、只改脚本体 → devinit 仍执行到载荷（标记寄存器/PLM 写入生效），但在校验阶段失败，open 快速失败（例 `RmInitAdapter failed! (0x31:0xffff:2767)`，~0.13 s）；失败前/后 PMU DMEM `0x4c0`（S0=A）与 `0x4e0`（S1/S2=B）出现硬件算出的 16 B 值。把 A/B 写回尾部（并修 ROM image0 校验和 sink `0x273`）生成 final 镜像后，open 正常通过。
- 含义：① VBIOS DEVINIT 的完整性不是不可改的，硬件 oracle 可被主机流程捕获；② 但需要一次 oracle 启动 + 捕获 + 再 final 启动；**不改 VBIOS flash/芯片**，本次全程走 `/proc/driver/nvidia/registry` 易失覆盖；③ 尾部值按脚本体内容变化，每次改载荷需重新捕获（多波载荷逐波处理）。
- **VBIOS EFI 黑盒**：未解容器，所以 VBIOS 内 UEFI GOP 的签名/执行边界未验证，不把它当作可用写入载具（UNKNOWN）。

## 3. 信任根与固件验签

| 对象 | 验签/信任根 | 证据 |
|---|---|---|
| VBIOS/DEVINIT 脚本体 | 48 B 尾部 H0/H1 校验（由硬件/PMU 计算；算法 UNKNOWN） | 实测 oracle/final |
| VBIOS EFI 容器 | 私有容器/可能的签名，未解析 | 实测熵/结构，UNKNOWN |
| PMU 固件 | 随 VBIOS 启动；PMU 运行于 HS+lockdown（实测 `SCTL=0x3002`、`SCP_CTL_STAT=0x2`、`SCP_CTL_CFG=0x11`） | 实测 + 515 源码 |
| SEC2 | 自身 falcon BROM 验签（`gp102/sec2/{desc,image,sig}.bin`）；镜像内无软件 SHA/RSA | 上游 `fuc4-gp102-sec2-audit.md` §5a；515 源码 |
| ACR/GR/FECS/GPCCS | 目标 falcon 自身 BROM；SEC2/ACR 只搬运（`acrPrivLoadTargetFalcon_GP10X` 256 B 块） | 515 源码 + 上游审计 |
| 无 GSP / WPR2 / FWSEC | Pascal 无 GSP-RM booter（open 模块 “Turing or later”）、无 WPR2/FWSEC；Turing 式“booter 签名长度溢出”对象不存在 | 515 源码 + 上游 `gate-inventory.md` §5 |
| OPT/PLM | OTP fuse sense → OPT 影子；PLM 复位值来自 fuse 信号；`SW_OVERRIDE_FUSE` OTP 门控影子写 | 515 头文件 + 实测 |

**结论**：Pascal 的信任根是“每个 falcon 的 BROM + VBIOS 完整性尾部 + SEC2/ACR 搬运链”，没有 Turing 的单一 GSP booter 无界长度对象；但 VBIOS DEVINIT 脚本载荷在 VDE 上以 ≥L3/HS 运行（§4），形成实际可用的合法写路径，无需攻破 BROM。

## 4. 特权层、PLM 与写边界

### 4.1 层级与 PLM 解码

- 层级（`nv_rtos_extension.h:55-70`）：L0=CPU/host，L1 未用，L2=LS，L3=HS。
- Falcon 有效级：`curLevel = SCTL.UCODE_LEVEL & SCTL1.(CSBLVL_MASK | EXTLVL_MASK)`（复位值 3/3）；SCTL bit0 LSMODE、bit1 HSMODE、bits5:4 UCODE_LEVEL/LSMODE_LEVEL、bit12 RESET_LVLM_EN、bit13 STALLREQ_CLR_EN、bit14 AUTH_EN。
- PLM 字段（`dev_fuse.h:321-357`）：bits[2:0] 读允许 L0/L1/L2，bit3 读越权报告；bits[6:4] 写允许 L0/L1/L2，bit7 写越权报告；**1=允许**；L3/HS 无 mask 位。常见值：`0xFF` 全允许 L0–L2；`0xCF` 读全允许、写仅 L2；`0x8F` 读全允许、写 L0–L2 全禁（仅 L3）；`0x77` 读写 L0–L2 全允许；`0x47` 读 L0–L2、写仅 L2。

### 4.2 关键 PLM 与实测写边界

| 对象 | 寄存器/偏移 | 基线/值 | 写允许 | 实测 Host L0 / VDE |
|---|---|---|---|---|
| FUSE CTRL 组 | `0x217f8` `CTRL_PRIV_LEVEL_MASK` | `0xcf` | 读 L0–L2；写 L2/L3 | Host L0 写 `EN_SW_OVERRIDE 0x21040` 被忽略；VDE 置 1 成功（实测） |
| FUSE WDATA | `0x217f4` `WDATA_PRIV_LEVEL_MASK` | `0x8f` | 读 L0–L2；写仅 L3 | `FUSEWDATA 0x2100c` 禁写；VDE 实测把同为 `0x8f` 保护的 `0x409650`/`0x20324` 改成 `0x77`（未单独写 `WDATA` 自身） |
| FUSE OPT | `0x217fc` `OPT_PRIV_LEVEL_MASK` | `0xff` | 读/写 L0–L2 | 写另受 `EN_SW_OVERRIDE` + OTP `SW_OVERRIDE_FUSE` 门控；`EN_SW=0` 时 Host 写 `OPT_HDCP_EN` 被忽略（实测） |
| FUSE KEY | `0x217e8` `KEY_PRIV_LEVEL_MASK` | `0x88` | 仅 L3 | L0 读 KEY 组得 poison `0xbadf5108`（实测） |
| FUSE SPEEDO/IDDQ | `0x217ec`/`0x217f0` | `0xfc` | 读仅 L2；写 L0–L2 | L0 读得 poison `0xbadf510c`（实测） |
| FECS override 组 | `0x409650` | stock held-open `0x8f`；VDE 写 `0x77` | stock 写仅 L3 | VDE late 写 `0x77`+`0x409654=0x998888` 成功并读回；`0x77` 下 Host L0 写 `0x40965c=0x9` 读回 OK（实测） |
| SEC2 SCTL | `0x87240` / PLM `0x87298` | PLM `0x47` | 写仅 L2 | Host 写 SCTL/PLM 被忽略（实测；SEC2 HALTED 时普通寄存器可写） |
| PMU | `0x10a280..29c` PLM；SCTL PLM `0x47` | 冷态 PLM `0x77`（SCTL `0x47`）；held-open `0x8f`/`0xcf` | — | PMU 在 HS+lockdown 时 Host 写 `BOOTVEC/DMEMC/IMEMC` 全被忽略；DMEM 读 `0xdead5ec2` poison；`PMU_MAILBOX0 0x10a450` 可写（实测） |
| GPCS/GPCCS | `0x41a280..`、`0x500000+g*0x8000 + 0x2280..` | `0x77`（早）/重锁 | — | Host 读 IMEM/DMEM 需 PGRAPH 上电；DMEM 在 PLM `0xaa` 时读 poison（见 G2 文档） |

- **有效级实测**：VDE devinit 是脉冲式、在 `PTOP_SCRATCH1`/devinit 序列中运行于 VDE Falcon；它写 `EN_SW_OVERRIDE`（PLM `0xcf` 挡 L0/L1）与 `0x409650`（`0x8f` 挡 L0–L2）成功 → 视为 ≥L3/HS 有效权限（实测；VDE 自身 SCTL 层级未逐位读回，标“≥L3/HS 行为等价”，精确 UCODE_LEVEL 读回 UNKNOWN）。
- **Host L0 边界**：PLM 允许之外，falcon HS/lockdown 还会硬件忽略写入（PMU 例）；VDE 也必须受 VBIOS 完整性尾部约束。不要试图写 PLM 绕过（Host L0 对 PLM 自身写会被挡；VDE 改 PLM 已够用）。

## 5. 拓扑重锁存时机

| 消费者 | 读什么 | 时机 | 证据 |
|---|---|---|---|
| PMU `clkCntrGpcMaskGet_GP100` | `STATUS_OPT_GPC`、`PTOP_SCAL_NUM_GPCS` | devinit/PMU 早期（在 OS 前） | 515 `pmu_clkcntrgp100.c:212-234`；PMU 状态是否随后重读 UNKNOWN |
| VDE DEVINIT / PRI ring | OPT 影子 → `ENUM_GPC/FBP/ROP/SYS` | 每次 fresh devinit（open 若 `PTOP_SCRATCH1` bit1=0，或经 SW_RESET/SBR 后） | 实测：4GPC step4d fresh devinit 得 `ENUM_GPC=4`；`ENUM_GPC=0x120078` |
| RM Bus HAL | `STATUS_OPT_GPC/TPC/PES`、`ENUM_GPC`、`PTOP` | open 时 PreInit/StateInit，实时读 STATUS | 515 `bus_gm107.c:3047-3075`、`busInitFSState_GM107:3677-3740`；GPC/TPC/PES mask |
| GR | `GPCCS_FS_GPC`、fsState | StateInit/StateLoad | 515 `graphics_manager.c:2195-2249` |
| PMU/PSEC/GPCCS PLM | RM 重锁 | open 过程中 | 实测 held-open PMU/PSEC PLM 变化 |

- **重锁存条件（实测）**：① OPT 影子清 disable；② `EN_SW_OVERRIDE=1`；③ 让 devinit 重新跑（`PTOP_SCRATCH1` bit1 清 0 + fresh open）：XVE `SW_RESET`（cfg `0x718` bit0）或 hot-only SBR（cfg `0x700` bit17=0 后根端口 SBR）均可，且保留 override；默认 SBR（bit17=1）是 fundamental reset，会清 `EN_SW` 回 OTP。④ RM open 在 4 GPC 枚举后因 G2 GPCCS 缺陷失败。
- **无 FLR**：PCIe DevCap `FLReset-`；RM HAL 对 Pascal 用 SW_RESET/SBR 类路径。Turing 的“改 fuse shadow → FLR 重跑 GFW/DevInit”在 GP104 不适用；但 VDE devinit + SW_RESET/hot-only SBR 实测达到同样的“保留 override 重枚举”效果。

## 6. 攻击面（已用/候选/排除）

| 面 | 状态 | 说明/证据 |
|---|---|---|
| VBIOS DEVINIT 载荷（VDE） | **已用于实测** | 通过易失 registry override，无需刷 flash；可写 PLM/EN_SW/OPT/FECS override；受 48 B 尾部 oracle 约束但可解；VDE 有效权限 ≥L3/HS（实测） |
| VBIOS EFI 容器 | 已知输入面，未解 | 熵 8.0、无明文 PE；容器格式/签名 UNKNOWN；不当作可用载具 |
| SEC2/ACR 主机 WPR 头解析 | 主机可控面，未发现可利用 | `task_acr.c:1118-1260` 的 offset/size 主机可控；上游 `fuc4-gp102-sec2-audit.md` 定位 TLV 解析器（`image.bin` 偏移 `0x1597`），无完整越界结论；即使拿到 SEC2 代码执行，能否写 `FUSE_OPT_*` 仍未证（PLM `0xff` 挡 L0–L2；HS 是否越过 PLM 未实测） |
| GSP booter / WPR2 / FWSEC | **不存在** | Pascal 无 GSP；Turing 漏洞不适用 |
| PMU 命令/BSI/GC6 | 锁定/未测 | PMU HS+lockdown；Host 写 PMU 内部寄存器被忽略；BSI host 读 poison `0xbadf5108`；GC6 未测且高风险 |
| FECS feature override | **已用于实测** | Quadro `0x409654=0x998888` 功能有效（GL A/B 29.8×等）；DP_SPEED_SELECT `0x40965c` 写 0x8/0x9 无 CUDA 吞吐变化；PLM `0x409650` stock `0x8f` 需 VDE 先写 `0x77` |
| OPT 影子 / 拓扑 | **已用于实测** | VDE 清六只 disable → `ENUM_GPC=4`；受 G2 IMEM 缺陷阻断 |
| PCIe 复位（SW_RESET/hot-only SBR/fundamental/GPU_RESET） | 已测 | hot-only SBR 保留 override 并重枚举；`GPU_RESET 0x201` 卡死主机**禁动**；见 [G2/复位文档](pascal-gp104-gpc2-defect.md) |
| Brand strap（`PGC6_SCI_STRAP_OVERRIDE`/`XVE_CYA_3`） | 候选，未测 | 需强复位重锁存；`PTOP_DEBUG_1` 来源 UNKNOWN；改 devid 触发 SEC2 prod HS 检查风险 |
| 驱动后 L2/HS 写点（绕过 GPCCS 缺陷） | 未找到 | 待 U-520/U-523；PMU IED/DISP、ACR 输入面等未闭合 |

## 7. 与 Turing（上游 `fuc4-gp102-sec2-audit.md` / `gate-inventory.md` §5）差异

| 能力 | Turing（20 系，上游工作） | Pascal GP104（本卡） |
|---|---|---|
| GSP/GSP-RM booter | 有 | **无** |
| WPR2/FWSEC | 有 | 无 |
| 主机可控 booter 签名长度溢出 | 有（Turing 的核心洞） | 不存在该对象 |
| FEAT selector / OVR PLM | 有（`0x40xxxx`/`0x82xxxx`） | 无 FEAT；FUSE OPT PLM `0x217fc` + FECS override PLM `0x409650` |
| FLR | 有 | **无**（`FLReset-`） |
| 固件验签根 | booter 自验 + BROM | 每个 falcon 自身 BROM；SEC2/ACR 只搬运 |
| VBIOS DEVINIT | 有（GFW） | 有（BIP3/VDE 字节码 + 48 B 尾部） |
| 本工作可用写路径 | （上游未涉及） | VDE 载荷（≥L3/HS）+ 易失 registry override |
| 拓扑重锁存 | FLR 重跑 GFW/DevInit | SW_RESET/hot-only SBR + fresh open 重跑 devinit；无 FLR |

## 8. 未解与边界

- VDE 自身精确特权级/SCTL 读回、VBIOS EFI 容器、DEVINIT 48 B 尾部算法、PMU 早期状态是否在 devinit 后重建、SEC2/ACR 是否存在可利用越界、HS 是否可越过 `FUSE_OPT_*` PLM：均 UNKNOWN；详见 [未决问题](pascal-gp104-open-questions.md) 与上游 [fuc4-gp102-sec2-audit.md](fuc4-gp102-sec2-audit.md)。
- 本文不包含固件/密钥/解密产物；引用的上游审计和本 PR 证据归档见 [docs/evidence/gp104-1b81/README.md](evidence/gp104-1b81/README.md)。

## 修订记录

- 2027-01-02 初版：启动时序、信任根、DEVINIT oracle、PLM/特权写边界、拓扑重锁存、攻击面与 Turing 对比。
