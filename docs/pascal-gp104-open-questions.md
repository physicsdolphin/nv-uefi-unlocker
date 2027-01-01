# Pascal GP104 开放问题与关闭路径——U-520…U-525、遗留项、已关闭与禁止清单（2027-01-02）

> 对象：GTX 1070 / GP104 `10de:1b81`（Gigabyte `1458:3772`），测试机，驱动 580.105.08；研究日期 2027-01-01/02。
> 日期：2027-01-02。**状态：研究记录；下列“未决”均未做/未闭合。**
> 证据口径：**实测**（本卡读回/日志）；**公开头文件/反汇编**；**推断**；**未测（UNKNOWN）**。
>
> 关联：[状态报告](pascal-gp104-status.md) · [方法](pascal-gp104-methods.md) · [熔丝参考](pascal-gp104-fuse-reference.md) · [冷值表](pascal-gp104-cold-values.md) · [启动链](pascal-gp104-boot-chain.md) · [G2 缺陷/复位](pascal-gp104-gpc2-defect.md) · [证据归档](evidence/gp104-1b81/README.md) · 上游 [open-questions.md](open-questions.md) #20
>
> **⚠ 实现者警示**：`OPT_GPC/TPC/PES_DEFECTIVE=0` 不代表 GPC2 健康（本卡 G2 GPCCS IMEM 实测坏）。任何开核实现都必须有健康检查/回滚；见 [G2 缺陷文档](pascal-gp104-gpc2-defect.md) §5。

## 0. 状态速览

| 状态 | 项 |
|---|---|
| **开放（高优先级）** | U-520（G2 缺陷绕过/健康验证）、U-523（PGRAPH 上电后 L2/HS 写点）、U-521（驱动后 PLM 重开） |
| **部分关闭/拆分** | U-522：Quadro 硬件快路径已实测有效（闭）；驱动侧品牌/Quadro tune/strap 未测（开）。U-515：影子写成功 ⇒ 推断 `SW_OVERRIDE_FUSE` 未烧；OTP 行未直接读（禁止/被挡） |
| **明确不做/不重试** | U-524（`XVE GPU_RESET` 卡死主机，禁止重试）；U-525（GC6/PGC6 未测、高风险、低优先） |
| **已关闭** | U-514（拓扑重锁存已打通；仍受 G2 缺陷阻断）；L2 扩容；通用 SM issue-rate 锁；Pascal FLR；靠复位深度修 G2；只清 GPC 一层；`DP_SPEED_SELECT`=DisplayPort；`DEFECTIVE=0`=健康 |
| **遗留（515 审计早期条目）** | U-512、U-513、U-516、U-517、U-518、U-519（多数仍 UNKNOWN；部分已由后续实测收窄） |

## 1. 开放问题表

| ID | 问题 | 当前状态/已知 | 关闭路径 / 所需实验 | 风险/备注 |
|---|---|---|---|---|
| **U-520** | **GPC2 GPCCS IMEM bits31:28 缺陷能否绕开以启用 GPC2 的 5 个 SM（15→20）？** 涉及：(a) 缺陷在存储阵列还是取指/读出通路；(b) 能否用 VDE/HS 写 IMEM 或搬迁/补丁 GPCCS ucode；(c) 能否跳过 GPCCS2 只用 GPC2 TPC/SM/L2；(d) G2 的 TPC/SM/L2 本身是否健康；(e) 换健康 1070 是否能完整跑通 | **未决**。已实测：4GPC 重枚举成功（`ENUM_GPC=4`、`FS_GPC=0x00040005`）；G2 GPCCS 入口 halt（`EXCI=0x00a0508e/0x00a070de` MISS_INS），IMEM 首 8 KiB bits31:28 固定坏字 734 + 抖动 ~58（入口 `lcall 0x3181→0x3101`）；G0/G1/G3 一致稳定；热/电源/MMU/L2 配置相同；hot-only SBR、SW_RESET、冷启均不能修复。G2 的 TPC/SM/L2 健康性无法在 GPCCS2 完成 init 前测出。 | ① 健康 1070 对照：同一 step4d + oracle 流程在 GPC2 正常的卡上验证 20 SM 与驱动行为（最高优先）；② 取得 PGRAPH 上电后 L2/HS 写点（U-523）后测 G2 IMEM 写-保持（不同地址/位模式）区分存储 vs 读出；③ 尝试把 GPCCS ucode 重写/搬迁到 IMEM 上部（`0x2000..0x37ff`；已 dump 的 `0x2000..0x33ff` 与 G0 一致，`0x3400..0x37ff` 未 dump）并自写 init stub；④ 跳过 GPCCS2 的可行性评估（无 context-switch 时 GR 几乎不可用，需先证能否运行 TPC/SM）；⑤ 若确认本卡个体缺陷，换健康卡闭环 | 高：需改 OPT 影子/复位，写错可能挂驱动；避免写 OTP。**不要从 `DEFECTIVE=0` 推断健康** |
| **U-521** | **如何在 RM/ACR/SEC2 完成初始化之后（而非 devinit 结束时）打开 PMU/PSEC 等被后续覆盖的 PLM 寄存器？** | **部分实测、未闭合**。VDE late payload 可写 PLM（实测 `THERM 0x20324`/`PRI 0x12009c` 等被开到 `0x77` 并在 held-open 部分保持；FECS override PLM `0x409650` 可保持 `0x77`）；但 PMU IMEM/CPUCTL PLM 从 `0x77` 被 RM/ACR 重锁为 `0x8f`/`0xcf`，PSEC SCTL PLM 从 `0x47` 重锁为 `0xcf`；G2 GPCCS PLM 被 ACR 重锁为 `0xaf/0xaa`。**未实现“一次性全 Host 可读”**。 | 找 RM 初始化后仍解释的 VBIOS/PMU 输入（IOD/IED 脚本、ACR/PMU sequencer 命令）、或修改驱动让 RM 不再重写 PLM、或利用已开的 THERM/RING/其它块寄存器形成二次写原语；每次读回 held-open PLM 值。先做低风险 always-on 块（THERM/PRI/PTRIM/PGC6/FB/PFB/PRIV SYS/XBAR/SE 等），避开 `FUSE_WDATA`/OTP | 中：写 PLM 是越权面，需避免触发安全越权/挂死；不写 `FUSE_OPT`/OTP |
| **U-522** | **Quadro 硬件管线是否真的生效，以及能否同时把品牌/devid 变 Quadro 以打开驱动侧 Quadro caps/Quadro tune？** | **硬件功能已关闭（正结果）；品牌/驱动侧未测**。`FECS_FEATURE_OVERRIDE_QUADRO 0x409654=0x998888` + `0x409650=0x77` via VDE：headless OpenGL 4.6 A/B，`GL_LINE_SMOOTH` 29.8×、`GL_LIGHT_MODEL_TWO_SIDE` 21.3×、CAD 26.9×，控制项 flat tris 1.00×；devid 仍 `0x1b81`、渲染器仍 GeForce、`PTOP_DEBUG_1=0`；驱动 Quadro caps/tune 未变。品牌 strap（`PGC6_SCI_STRAP_OVERRIDE 0x10ebb8` bit18、`XVE_CYA_3` cfg `0x708` bits19/20、`OPT_OPENGL_EN`/`OPT_NVS_EN`/`OPT_DEVID_SW_OVERRIDE_DIS`）未测。 | 若需要驱动侧 Quadro caps/tune：先只读/实验 `0x10ebb8` bit18 或 cfg `0x708` bits19/20 写后 SW_RESET/冷启，读回 `PTOP_DEBUG_1` bit16、PCI devid、渲染器/驱动 caps；评估 SEC2 prod HS 检查（`OPT_INTERNAL_SKU`/`OPT_DEVID_SW_OVERRIDE_DIS`）失败风险。若只需硬件快路径，已无需品牌 | 中：改 devid/strap 可能导致 SEC2/ACR HS 校验失败、显示/功耗分支变化或驱动异常；可 SW_RESET/断电回退 |
| **U-523** | **在 RM/ACR 完成 GPCCS 初始化之后，是否存在任何 L2/HS 执行点可向 G2 GPCCS 的 IMEM/PLM 写入？** | **未决**（U-520 的子问题）。已知：Host L0 在 PLM `0xaf`/`0xaa` 下被拒；早期窗口 PLM `0x77` 时 Host L0 写 IMEM 读回 0（SRAM 未上电）；ACR 随后把 PLM 锁到 `0xaf`；VDE late payload 在该时点写 G2 域无效（未 clocked/早于 ACR）。候选：PMU IED/DISP L2 写（若驱动 open 后仍能触发，见 U-517）、改驱动/RM 不重锁 PLM、ACR/PMU 输入面（见 U-519）。 | 需要驱动 open 后仍可执行的 L2/HS 写原语，或让 RM 初始化后 PLM 保持 `0x77` 的注入点；找到后在 G2 GPCCS IMEM 写入已知 pattern，读回多次、跨复位并重启 GPCCS | 中高：需改驱动/固件路径或 PMU 命令，可能挂死；优先在可 BMC 恢复的测试机上做 |
| **U-524** | **XVE `GPU_RESET`（PCI config `0x700` bit0）的确切复位范围是什么？** | **关闭为“危险，不测”**。实测写 `0x201` 后主机立刻失联（SSH `No route to host`），journal 在 07:39:01 突断无 panic，BMC 仍 power on；只能 BMC 断电恢复（~3 min）。复位域（XVE/Fn0/core/是否含 fuse shadow）**未测**；主机为何卡死未测。 | 不建议在该测试机重试；若研究需在可恢复实验平台、带 SOL/串口与 BMC 预算，或从 515/580 源码确认 `GPU_RESET` 硬件语义与复位域；在 hot-only SBR/fundamental/SW_RESET 已覆盖需求的前提下优先级低 | **禁止重试**（会卡死主机） |
| **U-525** | **PGC6/GC6 整芯片电源门控能否由 host/VDE/HS 触发，触发后 `EN_SW_OVERRIDE` 与 OPT 影子是保持还是重锁？** | **未测**。结构：GC6 由 PMU BSI `MODE=GC6` + PGC6 `SCI_CNTL 0x10e800` ENTRY_TRIGGER=2 驱动；`pgc6-dump.txt` 见 `SCI_FSM_CFG=0x35`、38 条 `PWR_SEQ_INST`、PLM `0x10ebd8..=0xcf`；BSI host 读 poison `0xbadf5108`；VDE 只能写无保护 PLM。预期 full-reset 类（丢 override）且退出需 PMU/SCI 唤醒/状态恢复。 | 若仍探索：先在 HS/VDE 侧审计 PGC6/BSI 写入面，构造可唤醒的 GC6 entry/exit 序列并准备 BMC 冷重启回退；鉴于 hot-only SBR 已证明重枚举不能修 G2，此路线对开核无直接帮助 | 高：整芯片电源门控/退出失败可能挂死；未测 |
| U-512（遗留） | PMU `SCTL=0x3002`（HSMODE=1、UCODE_LEVEL=0）是何运行态？PMU 任务/sequencer 有效级是否 ≥L2/HS？ | **已收窄/部分更新**：后续 live 状态观察到 idle/parked `0x3002`（DMEM poison/写拒、BOOTVEC=0x10000、PLM 0x77）与 active LS2 `0x7021`（保持设备 open；UCODE_LEVEL=2、AUTH_EN=1、BOOTVEC=0x5e00、PLM 0x8f/0xcf），与 515 LS/L2 预期一致；580 加载者身份仍见 U-518。 | 解包 580 nvidia.ko，确认 PMU 镜像/加载者/签名/有效级；用只读/不动 PMU 状态实验核对 idle/active 切换 | 只读为主；改 PMU 固件/加载链风险高 |
| U-513（遗留） | PMU sequencer 的 `WRITE_REG` 路径能否写 `EN_SW_OVERRIDE`/OPT_*/SCTL/PLM？ | **未决**。已知 `pmuBar0Wr32Safe` 只拦 SCTL1；SEQ 任务有效级、任务切换/临时提权、host 是否可控脚本字节（改驱动后？）均需确认。 | 解包 580 PMU 固件对照 515 `pmu_sw`；在 HS/LS 状态读回任务级；先只读审计再考虑受控写测试 | 高：PMU HS/lockdown 路径，错误会挂死/触发安全遮挡 |
| U-514（遗留） | 拿到 `EN_SW_OVERRIDE=1` + OPT 写后，无 FLR 的 Pascal 能否让拓扑重锁存？ | **已关闭**：SW_RESET 和新发现的 hot-only SBR（cfg 0x700 bit17=0）均保留 override 并让 fresh open 重跑 devinit，实测 `ENUM_GPC=4`、20 TPC/PES；默认 SBR=fundamental reset 清 override 回 OTP。仍受 G2 缺陷阻断（U-520）。 | — | 见 [G2 缺陷/复位文档](pascal-gp104-gpc2-defect.md) §6 |
| U-515（遗留） | OTP `SW_OVERRIDE_FUSE` 是否已烧？若烧了是否还能用 `EN_SW_OVERRIDE=1` 改 OPT 影子？ | **部分关闭（推断）**：VDE 置 `EN_SW_OVERRIDE=1` 后成功清六只 OPT disable 影子并改 OPT/FECS PLM（实测），说明该卡 `SW_OVERRIDE_FUSE` 未烧或未阻止软件覆盖（推断）；未直接读 OTP row（Host L0 读需写 `FUSECTRL`，被 PLM 0xCF 挡；OTP 烧写禁止）。 | 如必须确认，只能在合规的只读/HS 工具里读 OTP 行（不烧写）；否则保持“行为上可覆盖”的实测结论 | OTP 路径禁动 |
| U-516（遗留） | PMU big-hammer lockdown 何时/如何解除，能否由合法 host 流程触发（detach→降 PLM→reset→bootstrap）？ | **未决/未测**。515 `cmdmgmt_detach.c` 有 detach 降 PLM 逻辑；580 是否/何时发 DETACH（卸载/suspend/D-state）未验证。 | 查 580 驱动 suspend/unload 路径与 PMU detach RPC；先只读/追踪寄存器变化，确认不改 PMU 状态安全后再试 | 高：涉及 PMU 生命周期，错误会挂死 |
| U-517（遗留） | 能否在测试机触发 PMU DISP/BSOD 路径（PBI→IED→L2 写）？ | **未闭合**：前期 live 观察到 headless 下 `Disp.pPmsBsodCtx` 为 NULL、无 DP/eDP sink 时路径在 AUX 前失败；需验证接 DP 假负载/改驱动/改 VBIOS 能否打开；IED 的 24-bit BAR0 写在 PMU L2 下仅拦 SCTL1（若可达，可作 U-523 的候选写点）。 | 只读取证 580 PMU 固件 DISP/DISP EXT 级；无头环境加 DP 假负载/显示器；若改驱动注入，先审计 IED 脚本内存/边界 | 高：PMU DISP/BSOD 路径，可能 halt |
| U-518（遗留） | 580.105.08 的 GP10x ACR/PMU 固件与 515.50 泄漏树是否一致？PMU/SEC2 加载者是谁？ | **未闭合（版本差已知）**：本工作关键行为以 580 实机读回为准；580 `nvidia.ko` 只做了符号/立即数启发式扫描（77 条熔丝命中）与有限符号确认（如 `_nv031083rm` 读 `PTOP_DEBUG_1`），未做完整固件解包/对照。 | 离线解包 580 `nvidia.ko` 提取 PMU/SEC2/ACR 镜像与 515 对照；核对 `SEC2 task_acr`、ACR depMap、PMU IED/PBI/`SW_OVERRIDE` 逻辑；确认 open 时间线中 0x3000 窗口加载者（U-512/U-519） | 只读分析；不把 515 结构直接当 580 事实 |
| U-519（遗留） | 若用 attacker 提供的 WPR/LSB 触发 GP10x ACR load overlay（depMap 溢出），可用的触发/注入路径是什么？ | **未决**。上游 `fuc4-gp102-sec2-audit.md` 已定位 SEC2 TLV 解析面（`image.bin` 偏移 `0x1597`）；515 prod SEC2 `task_acr` 未编入（Features.pm），580 SEC2 实测 halted/全 0；候选注入：PMU runtime ACR RPC（需队列/FBQ）、改驱动 ACR/LSFM、host 直载/VBIOS、UEFI。 | 先读 580 ACR/PMU 固件与调用点；再做无破坏触发实验（目标 falcon 选安全目标、只读观测）；审计 DMEM >0x3fff wrap/fault 与 BROM AUTH_EN 覆盖 | 中偏低但研究成本高；改驱动/固件与 PMU 命令路径有挂死/安全风险 |

## 2. 已关闭 / 已排除（不再作为开放问题）

| 问题 | 结论 | 证据 |
|---|---|---|
| L2 目标（原 #2） | **已闭合**：held-open `TSTG_INFO_1 0x14058c=0x00020080` = 8 LTC × 128 KiB × 2 = 2 MiB；8/8 LTC、4/4 FBP、8/8 ROP 活跃；GP104 无 L2 扩容熔丝，FBP/LTC 类只能减不能加；`RM_L2_MAX_WAYS_SYSMEM` 只改 RM 上报 | [状态报告](pascal-gp104-status.md) §3.2；`open-control-stock-read.txt` |
| 通用 SM 指令发射率（原 #3） | **已闭合（负）**：GP104 无 7 个 `OPT_SM_SPEED_SELECT_*`/`FEATURE_READOUT`；515 `grGetSmIssueRateModifier_HAL` 对 Pascal 返回 NOT_SUPPORTED；`OPT_DP_SPEED_SELECT 0x21224` 是 Double Precision（FP64），不是 DisplayPort；FECS `0x40965c` 写 `0x8`/`0x9` 不改变 CUDA FP32/FP64 吞吐（~5933 / 232–234 GFLOPS） | [状态报告](pascal-gp104-status.md) §3.3；`dpfull-bench.txt` |
| “GPC2 关掉是因为有 defect 标记” / “DEFECTIVE=0 所以健康” | **已推翻**：`OPT_GPC/TPC/PES_DEFECTIVE=0`，但 G2 GPCCS IMEM 实测损坏；`DEFECTIVE=0` 只表示无记录，不证明健康 | [G2 缺陷文档](pascal-gp104-gpc2-defect.md) §5 |
| 只清 GPC 层即可开 G2 | **已排除**：T2 只清 `OPT_GPC_DISABLE`/`_CP` 得 `ENUM_GPC=4` 但 G2 `FS_GPC=0x00040000`（0 TPC），open 0.384 s 失败 `0x24:0x51:1590`；需同时清 TPC/PES（step4d） | [G2 缺陷文档](pascal-gp104-gpc2-defect.md) §1 |
| “复位不够深”导致 G2 失败 | **已排除**：hot-only SBR（cfg 0x700 bit17=0，保留 override 的最深中间层）保留 `EN_SW=1`/清影子，强制 fresh devinit 并再次 `ENUM_GPC=4`，G2 仍 halt（`EXCI=0x00a070de`），open 61.245 s `0x25:0x65:1623` | [G2 缺陷文档](pascal-gp104-gpc2-defect.md) §6 |
| Pascal 有 FLR | **已排除**：PCIe DevCap `FLReset-`；RM HAL 对 Pascal 走 SW_RESET/SBR 类路径 | 冷值表；现场 PCIe 配置空间读回（未随 PR 提交） |
| `OPT_DP_SPEED_SELECT` 是 DisplayPort 开关 | **已纠正**：是 Double Precision（FP64）速度/使能（515 `gpuctrl.c`/`lpwrgk110.c`；Turing 同名 `OPT_SM_SPEED_SELECT_DP`）；`DP_DISABLE_PG` 也可能指 double precision（推断） | [熔丝参考](pascal-gp104-fuse-reference.md) §2.6 |
| 1070 上还有其它被切的性能开关 | **已枚举**：704 条熔丝/16 类；1070 上 NVDEC/NVENC/VP8/VP9/显示/HDMI/HDCP/PCIe lane/Gen3 均未被切；ECC 关闭（GeForce 正常）；`OPENGL_EN=0`；除 GPC2 拓扑与 FECS Quadro override 外未发现第二个可开性能门 | [熔丝全表](pascal-gp104-fuse-catalog.md)；[熔丝参考](pascal-gp104-fuse-reference.md) §2 |
| Quadro 特殊管线是否有效 | **已关闭（正）**：`0x409654=0x998888` 功能 A/B 29.8×/21.3×/26.9×；品牌仍 GeForce（品牌路线归 U-522 剩余部分） | [状态报告](pascal-gp104-status.md) §3.4 |
| `XVE GPU_RESET` 可当复位用 | **关闭为危险**：写 `0x201` 卡死主机，BMC 断电恢复；禁止重试（U-524） | [G2 缺陷文档](pascal-gp104-gpc2-defect.md) §6 |
| PMU 在 HS 下 Host L0 可写其内部寄存器 | **已排除**：PMU HS+lockdown 时 Host 写 `BOOTVEC/DMEMC/IMEMC` 被忽略、DMEM 读 `0xdead5ec2`；`PMU_MAILBOX0` 可写但不足以改内部寄存器 | [启动链](pascal-gp104-boot-chain.md) §4.2 |

## 3. 明确 deferred / 不做清单

| 项 | 原因 |
|---|---|
| **OTP/熔丝烧写**（`FUSECTRL.CMD` 写、`FUSEWDATA`、`FUSEADDR`/`PRIV2INTFC` 烧写路径） | 不可逆；`OPT_PRIV_SEC_EN=1`/`OPT_SECURE_FUSE_WDATA_WR_SECURE=1`/`OPT_SECURE_FUSE_CTRL_WR_SECURE=1`；本工作全部易失 |
| **`XVE GPU_RESET`**（cfg `0x700` bit0，写 `0x201`） | 实测卡死主机，禁止重试（U-524） |
| **`OPT_SECURE_*`/`OPT_PRIV_*`/密钥组**、`OPT_VPR_ENABLED`/`OPT_WPR_ENABLED`、`OPT_PRIV_SEC_EN`、`OPT_PMU_SECURED` | 安全/DRM/WPR 链；KEY 组读为 poison，SFK/PDI 非 poison 但值脱敏且禁写 |
| **PCIe lane / Gen 速率 / PHY 校准**（`OPT_PCIE_LANE_DISABLE`、`OPT_DISABLE_GEN3_SPEED`、`OPT_PCIE_BOOT_GEN3_DISABLE`、`_BOOT_GEN23_DISABLE`、pad/DFE 校准） | 改错掉链路/需 BMC 恢复；无计算收益 |
| **显示 / HDMI / HDCP disable 写入** | 丢输出；HDCP 涉及安全链；仅在其它 SKU 上确认被 OPT 切且有显示 sink 时才考虑（未测） |
| **ECC 首试**（`OPT_ECC_EN` + FECS `0x409658`） | 需完整 GR/mem_sys 重初始化，改变显存/L2，失败可能 open 挂；低收益（建议仅专业卡有 ECC 能力时再评估，未测） |
| **GC6/PGC6 触发** | PMU/SCI 依赖；整芯片电源门控，退出失败挂死；未测（U-525） |
| **`SPARE_BIT_*`/`CTRL_OPT_SPARE_FS`** | 用途 UNKNOWN，可能被 PMU/未来 SKU 消费 |
| **制造/晶圆/校准/热保护/时钟 trim**（`OPT_FAB_CODE`/`LOT`/`WAFER`/`OPT_ADC_CAL_*`/`OPT_TS_*`/`OPT_THERM_*`/`OPT_MOBILE`/`OPT_GPC2CLK_CAP`/`OPT_SHF_SPEED_SELECT`） | 身份/校准/功耗安全，写错挂死或改变功耗策略；无解锁收益；`GPC2CLK_CAP`/`SHF_SPEED_SELECT` 无消费者证据 |
| **写 `*_DEFECTIVE` 或仅凭 `DEFECTIVE=0` 自动开核** | 掩盖诊断；本卡反例证明 `DEFECTIVE=0` ≠ 健康 |
| **向本仓提交 VBIOS/固件/密钥/解密产物**（`*.rom`/`*.bin`/`payload_*`） | CONTRIBUTING 与 `.gitignore` 禁止；证据归档只含文本/日志/摘录与哈希 |

## 4. 优先下一步（建议顺序）

1. **健康 1070 对照**（U-520e）：验证 step4d + oracle 流程在 GPC2 健康的 1070 上能否完成 20 SM open；这是区分“卡个体缺陷”与“方法问题”的最快路径。
2. **U-523/U-520b**：找 PGRAPH 上电后 L2/HS 写点，测 G2 IMEM 写入-保持；若可写，评估重写/搬迁 ucode 到 `0x2000..0x37ff` 未损坏区。
3. **U-521**：扩大 VDE late payload 对 always-on 块 PLM（THERM/PRI/PTRIM/PGC6/FB/PFB/PRIV SYS/XBAR/SE/NVDEC 等）的 `0x77` 覆盖，实现尽量多的 Host 只读（避开 OTP/`FUSE_WDATA`）。
4. **U-522 剩余**：若需要驱动侧 Quadro caps/tune，再测 `PGC6_SCI_STRAP_OVERRIDE 0x10ebb8` bit18 / `XVE_CYA_3` cfg 0x708 bits19/20 + 强复位后的 `PTOP_DEBUG_1`/devid/品牌；否则不必。
5. **U-518/U-519/U-512/U-513/U-516/U-517**：580 固件解包对照与 PMU/ACR 触发面（只读审计优先，实验需 BMC 回退预算）。

## 5. 证据与限制

- 本 PR 证据归档 [docs/evidence/gp104-1b81/README.md](evidence/gp104-1b81/README.md)；全量 153 文件/6.2 MB 原始归档（含二进制/大日志）未随 PR 提交。
- 开放问题来自单卡（一张 GTX 1070）、单驱动（580.105.08）、单板型；跨 SKU/跨卡结论需逐卡验证。515.50 源码与 580 存在版本差（U-518）。

## 修订记录

- 2027-01-02 初版：U-520…U-525、遗留 U-512/513/515–519、已关闭/排除与禁止清单。
