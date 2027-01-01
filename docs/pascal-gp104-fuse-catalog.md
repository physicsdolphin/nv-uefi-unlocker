# GP104（GTX 1070）熔丝全表——704 条 NV_FUSE 寄存器、位域、基线与访问门（2027-01-02）

> 对象：GTX 1070 / GP104 `10de:1b81`（Gigabyte `1458:3772`），实机驱动 580.105.08，基线 dump 采集于测试机；
> 源码/位域来自 515.50 泄漏树 `drivers/common/inc/hwref/pascal/gp104/dev_fuse.h`（下文 `dev_fuse.h:<line>`）。
>
> **本文件由脚本从机器可读目录生成，不要手改**；源数据为 `fuse-catalog.json`（约 1.3 MB JSON，未随 PR 入库）、`fuse_regs.json`（`dev_fuse.h` 行号）、
> 实机基线 dump `fuse-dump-baseline.txt`（703 行，无表头；`FUSEWDATA` 为 write-only 不在 dump）与 `fuse-dump-post4c.txt`。
> 生成日期 2027-01-02；覆盖范围仅 `NV_FUSE` 块 `0x21000–0x21f54` 的 704 条（520 个 base：512 标量 + 8 个数组 × 槽位共 192），
> **不包含** FECS `0x409650–5c`、`PTOP_DEBUG_1 0x22400`、`PGC6/XVE strap` 等块外寄存器（见 `pascal-gp104-fuse-reference.md` §5）。
>
> 证据口径：**实测**=真卡读回/日志；**公开头文件/反汇编**=可复现静态证据（本表的地址/位域/行号即此类）；**推断**=明确标注；**未测/UNKNOWN**=无证据。
> 与旧工作笔记标签对应：OBSERVED→实测，DERIVED→公开头文件/反汇编+实测推导，INFERRED→推断，UNKNOWN→未测。
>
> 关联：[状态报告](pascal-gp104-status.md) · [方法](pascal-gp104-methods.md) · [熔丝语义参考](pascal-gp104-fuse-reference.md) · [冷值表](pascal-gp104-cold-values.md) · [G2 缺陷/复位](pascal-gp104-gpc2-defect.md) · [证据归档](evidence/gp104-1b81/README.md)

## 0. 结论速览与统计

| 项 | 数值 |
|---|---:|
| 条目总数（entries） | 704 |
| 唯一 base 名（数组展开前） | 520 |
| 标量 / 数组槽位 | 512 / 192（8 个数组） |
| 基线 dump 可读条目 | 703（缺 `NV_FUSE_FUSEWDATA 0x2100c`，write-only） |
| 基线非零条目 | 215 |
| post4c 唯一变化 | `NV_FUSE_EN_SW_OVERRIDE 0x21040: 0x0 → 0x1` |
| kind 计数 | `fuse_controller`=12, `opt_shadow`=347, `opt_readonly_fused`=1, `plm_config`=6, `ctrl_opt_shadow`=141, `status_readonly`=126, `opt_shadow_spare`=71 |
| category 计数 | `fuse_control`=12, `security_plm`=160, `branding_devid`=16, `manufacturing_id`=23, `display_hdcp`=26, `ecc_vpr_wpr`=2, `topology_gr`=175, `l2_fb_rop`=63, `clocks_power_therm`=48, `pcie_io`=27, `video_codec`=13, `memory_config`=52, `misc`=4, `nvlink`=5, `plm_access`=6, `spare`=72 |
| safety-sensitive 标记 | 176 条（宽泛标记，不是风险等级） |
| `OPT_SECURE_*` | 127 条（其中单 bit 基线 1=69、0=57、6-bit offset=0x3f 1 条） |
| OTP alias | 299 条有 PRI 别名；其中 205 条另有 RED；控制位见各行 `CTL` |
| 515 静态引用 / 580 立即数启发式命中 | 307 条 / 77 条（580 仅是启发式，不是消费者证明） |

**读表要点**：

- `OPT_*` 是 fuse sense 出的影子寄存器；写影子不改 OTP。Host L0 直接写 `EN_SW_OVERRIDE`/OPT 的路径见下方门码：L0 直接写 `EN_SW_OVERRIDE` 被 PLM `0xCF` 挡，VDE devinit 载荷（≥L3）可写（实测）。
- `*_DEFECTIVE=0` **不是硬件健康证明**：本卡 `OPT_GPC/TPC/PES_DEFECTIVE` 全 0，但 GPC2 GPCCS IMEM 实测 bits31:28 损坏（见 [gpc2-defect 文档](pascal-gp104-gpc2-defect.md)）。
- 基线里 `0xbadf5108` / `0xbadf510c` 是 L0 读保护 poison，不是可解释的功能数据；`OPT_PRIV_SFK_*`、`OPT_PRIV_PDI_*` 非 poison，其值在本公开表中脱敏为 `<redacted>`。
- 本表风险码是编辑建议：`R0 只读`、`R1 受控实验`、`R2 慎动`、`R3 禁动`、`RU 未明`；`security_sensitive=false` 不代表安全（CTRL_OPT/STATUS/ECC/MOBILE/OPENGL 等为 false 仍可能改变行为）。

**门码（L0 写门 / 可写性）**：`G1` OPT shadow 条件写（需 `EN_SW_OVERRIDE=1` 且 OTP `SW_OVERRIDE_FUSE` 未烧；Host L0 自身过不了 EN_SW 的 PLM）；`G2` CTRL_OPT 第二层（PLM 0xFF 下 Host L0 可写；只加 disable，不能清 OPT）；`G3` 只读；`G4` FUSE_CTRL/FUSEADDR/FUSERDATA/PRIV2INTFC/FUSETIME/IFF_RECORD 等（PLM 0xCF，写仅 L2+）；`G5` FUSEWDATA（PLM 0x8F，写仅 L3，OTP 写入路径，禁动）；`G6` PLM 自保护；`G7` 未分类/UNKNOWN。

**OTP 别名记法**：`PRI w<word> b<hi>[:<lo>]` 主行，`RED w…` 冗余行，`CTL w…` 控制位（`_CONTROL__ALIAS`，从 `dev_fuse.h` 提取；空调 alias 标 `—`）。数组槽位别名不适用，标 `—`。

**目录**：

1. [熔丝控制器（FUSECTRL/FUSEADDR/FUSERDATA/FUSEWDATA/PRIV2INTFC/FUSETIME/EN_SW_OVERRIDE/IFF_RECORD）](#cat-1)
2. [PLM 权限掩码（6 个 PRIV_LEVEL_MASK）](#cat-2)
3. [拓扑 / GPC / TPC / PES / ZCULL](#cat-3)
4. [L2 / FBP / FBPA / FBIO / ROP / BAR1](#cat-4)
5. [内存/显存接口配置（RAM SVOP/RTSEL/WTSEL 等）](#cat-5)
6. [时钟 / 电源 / 热 / 校准](#cat-6)
7. [显示 / HDMI / HDCP / DP（注意 DP_SPEED_SELECT 是 FP64）](#cat-7)
8. [视频编解码（NVDEC / NVENC / VP8/VP9）](#cat-8)
9. [PCIe / XP / 3GIO](#cat-9)
10. [NVLink](#cat-10)
11. [品牌 / DevID / OpenGL / SKU](#cat-11)
12. [制造 / 晶圆 / 版本标识](#cat-12)
13. [ECC / VPR / WPR](#cat-13)
14. [安全 / OPT_SECURE_* / 密钥与访问门](#cat-14)
15. [Spare 备用位](#cat-15)
16. [Misc（CP_REV / RESET_DELAY_DISABLE / SEC）](#cat-16)
17. [数组槽位展开（8 组 / 192 槽）](#array-expand)
18. [多字段寄存器明细（20 条）](#multi-field)
19. [非零基线索引（215 条）](#nonzero-index)
20. [数据来源、校验与限制](#source-validation)

<a id="cat-1"></a>

## 1. 熔丝控制器（FUSECTRL/FUSEADDR/FUSERDATA/FUSEWDATA/PRIV2INTFC/FUSETIME/EN_SW_OVERRIDE/IFF_RECORD）

访问模型核心；除 EN_SW_OVERRIDE 观察外，FUSECTRL/FUSEADDR/FUSEWDATA 写入属于 OTP 路径，**不做**。

本类 12 条（数组折叠后 12 行）；非零基线 8 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x21000 (+0x00000) | `FUSECTRL` | RW-4R | 10 字段 → [D-0x21000] | **0xc0040000** | — | G4 | R3 | 515 27p+5o · 580 1H | 熔丝控制器命令/状态（CMD/STATE 等）；写需 L2+；**禁止写入/禁动 OTP** | dev_fuse.h:15 |
| 0x21004 (+0x00004) | `FUSEADDR` | RW-4R | VLDFLD[7:0] | **0x000000bf** | — | G4 | R3 | 515 3p+0o · 580 0H | 熔丝地址寄存器；随 FUSECTRL 使用；**禁止写入 OTP** | dev_fuse.h:69 |
| 0x21008 (+0x00008) | `FUSERDATA` | R--4R | DATA[31:0] | 0x00000000 | — | G4 | R0 | — | 熔丝读数据；只读观察 | dev_fuse.h:73 |
| 0x2100c (+0x0000c) | `FUSEWDATA` | -W-4R | DATA[31:0] | — (write-only) | — | G5 | R3 | 515 1p+0o · 580 0H | 熔丝写数据（write-only，PLM 0x8F 仅 L3）；**禁止写入 OTP** | dev_fuse.h:77 |
| 0x21010 (+0x00010) | `FUSETIME_RD1` | RW-4R | 3 字段 → [D-0x21010] | **0x00030303** | — | G4 | R3 | — | 熔丝控制器（OTP 路径；禁写） | dev_fuse.h:81 |
| 0x21014 (+0x00014) | `FUSETIME_RD2` | RW-4R | TWIDTH_RD[15:0] | **0x0000001e** | — | G4 | R3 | — | 熔丝控制器（OTP 路径；禁写） | dev_fuse.h:92 |
| 0x21018 (+0x00018) | `FUSETIME_PGM1` | RW-4R | 4 字段 → [D-0x21018] | **0x03030301** | — | G4 | R3 | 515 1p+0o · 580 0H | 熔丝控制器（OTP 路径；禁写） | dev_fuse.h:97 |
| 0x2101c (+0x0001c) | `FUSETIME_PGM2` | RW-4R | 2 字段 → [D-0x2101c] | **0x0004007d** | — | G4 | R3 | 515 4p+0o · 580 0H | 熔丝控制器（OTP 路径；禁写） | dev_fuse.h:111 |
| 0x21028 (+0x00028) | `PRIV2INTFC` | RW-4R | 2 字段 → [D-0x21028] | 0x00000000 | — | G4 | R3 | 515 3p+1o · 580 0H | Privilege-to-interface handshake for fuse sense; PLM 0xCF. | dev_fuse.h:119 |
| 0x21040 (+0x00040) | `EN_SW_OVERRIDE` | RW-4R | VAL bit 0 {ENABLE=1, DISABLE=0} | 0x00000000 | — | G4 | R3 | 515 3p+0o · 580 4H | 软件 OPT 覆盖总开关（1=允许影子写）；自身在 PLM 0xCF 下需 L2+（Host L0 写被忽略）；VDE devinit 载荷（≥L3）可写（实测） | dev_fuse.h:125 |
| 0x21050 (+0x00050) | `IFF_RECORD` | R--4R | 2 字段 → [D-0x21050] | **0x00bf009b** | — | G4 | R0 | — | IFF 记录（只读） | dev_fuse.h:131 |
| 0x21054 (+0x00054) | `FUSETIME_RD3` | RW-4R | TSUR_PDCS[15:0] | **0x00000014** | — | G4 | R3 | — | 熔丝控制器（OTP 路径；禁写） | dev_fuse.h:139 |

<a id="cat-2"></a>

## 2. PLM 权限掩码（6 个 PRIV_LEVEL_MASK）

字段 bits[2:0]=读允许 L0/L1/L2，bits[6:4]=写允许 L0/L1/L2，**1=允许**；L3/HS 无 mask 位。6 条自身为 PLM 自保护。

本类 6 条（数组折叠后 6 行）；非零基线 6 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x217e8 (+0x007e8) | `KEY_PRIV_LEVEL_MASK` | RWE4R | 10 字段 → [D-0x217e8] | **0x00000088** | — | G6 | R3 | — | PLM 0x88: read/write bits=0 -> L3-only access to fuse key regs. | dev_fuse.h:216 |
| 0x217ec (+0x007ec) | `SPEEDOINFO_PRIV_LEVEL_MASK` | RWE4R | 10 字段 → [D-0x217ec] | **0x000000fc** | — | G6 | R3 | 515 1p+3o · 580 0H | PLM 0xFC: read only L2 allowed (bit2=1), write all L0-L2 allowed; violation report bits 3/7 set. | dev_fuse.h:286 |
| 0x217f0 (+0x007f0) | `IDDQINFO_PRIV_LEVEL_MASK` | RWE4R | 10 字段 → [D-0x217f0] | **0x000000fc** | — | G6 | R3 | 515 1p+3o · 580 0H | PLM 0xFC: read only L2 allowed, write all L0-L2 allowed. | dev_fuse.h:181 |
| 0x217f4 (+0x007f4) | `WDATA_PRIV_LEVEL_MASK` | RWE4R | 10 字段 → [D-0x217f4] | **0x0000008f** | — | G6 | R3 | 515 1p+0o · 580 0H | PLM 0x8F: read L0-L2 allowed, write bits6:4=0 -> no L0-L2 write (L3 only). | dev_fuse.h:321 |
| 0x217f8 (+0x007f8) | `CTRL_PRIV_LEVEL_MASK` | RWE4R | 10 字段 → [D-0x217f8] | **0x000000cf** | — | G6 | R3 | — | PLM 0xCF: read all, write only L2 (L3) for FUSECTRL/FUSEADDR/FUSERDATA/EN_SW_OVERRIDE etc. | dev_fuse.h:144 |
| 0x217fc (+0x007fc) | `OPT_PRIV_LEVEL_MASK` | RWE4R | 10 字段 → [D-0x217fc] | **0x000000ff** | — | G6 | R3 | — | PLM 0xFF: read/write allowed L0/L1/L2 for all OPT_* shadow regs; OPT writes additionally gated by EN_SW_OVERRIDE=1 and OTP SW_OVERRIDE_FUSE unblown. | dev_fuse.h:251 |

<a id="cat-3"></a>

## 3. 拓扑 / GPC / TPC / PES / ZCULL

1070 基线：GPC_DISABLE=0x4（GPC2）、TPC_DISABLE=0x7c00（GPC2 的 5 TPC）、PES_DISABLE=0x1c0（GPC2 的 3 PES），全部 `*_DEFECTIVE=0`。**DEFECTIVE=0 不等于硬件健康**（本卡 GPC2 GPCCS IMEM 实测损坏）；其它 SKU 的切割以逐卡读回为准。

本类 175 条（数组折叠后 21 行）；非零基线 13 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x2122c (+0x0022c) | `OPT_GPC_DISABLE_CP` | RW-4R | DATA[5:0] | **0x00000004** | — | G1 | R1 | — | CP copy of OPT_GPC_DISABLE; single-domain CP fuse (downbin ORs with OPT); does NOT affect STATUS_OPT_GPC (observed). | dev_fuse.h:796 |
| 0x21230 (+0x00230) | `OPT_TPC_DISABLE_CP` | RW-4R | DATA[29:0] | **0x00007c00** | — | G1 | R1 | — | CP copy; downbin ORs; does not affect STATUS_OPT_TPC_GPC. | dev_fuse.h:800 |
| 0x21350 (+0x00350) | `OPT_GPC_DISABLE` | RW-4R | DATA[5:0] | **0x00000004** | — | G1 | R1 | 515 0p+2o · 580 0H | Topology: bit per GPC, 1=disabled. Baseline bit2=1. STATUS_OPT_GPC follows OPT_GPC_DISABLE live when EN_SW_OVERRIDE=1; CP copy ignored by status. | dev_fuse.h:1134 |
| 0x21354 (+0x00354) | `OPT_TPC_DISABLE` | RW-4R | DATA[29:0] | **0x00007c00** | — | G1 | R1 | — | 30 bits = 6 slots x 5 TPC bits per GPC; 1=disabled. Baseline bits10-14=0x7C00 (GPC2 all 5 TPCs). Feeds STATUS_OPT_TPC_GPC(0..5). | dev_fuse.h:1138 |
| 0x2135c (+0x0035c) | `OPT_ZCULL_DISABLE` | RW-4R | DATA[23:0] | 0x00000000 | — | G1 | R1 | 515 0p+14o · 580 0H | ZCULL disable mask (24 bits, per GPC 4 bits?); baseline 0. Not the SM limiting fuse. | dev_fuse.h:1148 |
| 0x21398 (+0x00398) | `OPT_SPARE_FS` | RW-4R | DATA[7:0] | 0x00000000 | — | G1 | RU | 515 3p+0o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1208 |
| 0x215c4 (+0x005c4) | `OPT_GPC_DEFECTIVE` | RW-4R | DATA[5:0] | 0x00000000 | PRI w80 b31:30 | G1 | R1 | — | 缺陷标记（1=bad）；本卡全 0。**注意：DEFECTIVE=0 ≠ 硬件健康——本卡 GPC2 GPCCS IMEM 实测损坏** | dev_fuse.h:1850 |
| 0x215c8 (+0x005c8) | `OPT_TPC_DEFECTIVE` | RW-4R | DATA[29:0] | 0x00000000 | PRI w81 b31:4 | G1 | R1 | — | 缺陷标记（1=bad）；本卡全 0；不能当健康证明（见 GPC2 GPCCS IMEM 缺陷） | dev_fuse.h:1854 |
| 0x21690 (+0x00690) | `OPT_PES_DISABLE` | RW-4R | DATA[17:0] | **0x000001c0** | — | G1 | R1 | — | 18 bits = 6 slots x 3 PES bits per GPC; 1=disabled. Baseline bits6-8=0x1C0 (GPC2). Feeds STATUS_OPT_PES_GPC(0..5) on GP100 bus HAL. | dev_fuse.h:2052 |
| 0x21694 (+0x00694) | `OPT_PES_DISABLE_CP` | RW-4R | DATA[17:0] | **0x000001c0** | — | G1 | R1 | — | CP copy; downbin ORs; does not affect STATUS_OPT_PES_GPC. | dev_fuse.h:2056 |
| 0x21698 (+0x00698) | `OPT_PES_DEFECTIVE` | RW-4R | DATA[17:0] | 0x00000000 | PRI w83 b31:15 | G1 | R1 | — | 缺陷标记（1=bad）；本卡全 0；不能当健康证明 | dev_fuse.h:2060 |
| 0x2181c (+0x0081c) | `CTRL_OPT_GPC` | RWI4R | DATA[31:0] | 0x00000000 | — | G2 | R2 | — | Second-layer GPC disable override (RWI, PLM 0xFF, host L0 writable); cannot clear OPT disable. Baseline 0. | dev_fuse.h:2689 |
| 0x21830 (+0x00830) | `CTRL_OPT_SPARE_FS` | RWI4R | DATA[31:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2705 |
| 0x21838..0x218b4 (+0x00838..+0x008b4) | `CTRL_OPT_TPC_GPC(i)` | RWI4A | 数组（见 §17） | 全 0 | — | G2 | R2 | 515 1p+2o · 580 0H | 数组 32 槽（i=0..31）；槽位展开见 §17；CTRL_OPT 第二层（可加 disable） | dev_fuse.h:2680 |
| 0x218b8..0x21934 (+0x008b8..+0x00934) | `CTRL_OPT_ZCULL_GPC(i)` | RWI4A | 数组（见 §17） | 全 0 | — | G2 | R2 | 515 0p+0o · 580 8H | 数组 32 槽（i=0..31）；槽位展开见 §17；CTRL_OPT 第二层（可加 disable） | dev_fuse.h:2824 |
| 0x219bc..0x219f8 (+0x009bc..+0x009f8) | `CTRL_OPT_PES_GPC(i)` | RWI4A | 数组（见 §17） | 全 0 | — | G2 | R2 | 515 5p+0o · 580 0H | 数组 16 槽（i=0..15）；槽位展开见 §17；CTRL_OPT 第二层（可加 disable） | dev_fuse.h:2895 |
| 0x21c1c (+0x00c1c) | `STATUS_OPT_GPC` | R-I4R | DATA[31:0] | **0x00000034** | — | G3 | R0 | 515 32p+56o · 580 0H | Read-only live status: bit=1 GPC disabled/absent. Baseline 0x34 = OPT_GPC_DISABLE(4) \| hardwired absent slots 4,5 (0x30). | dev_fuse.h:2991 |
| 0x21c30 (+0x00c30) | `STATUS_OPT_SPARE_FS` | R-I4R | DATA[31:0] | 0x00000000 | — | G3 | R0 | 515 0p+1o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3007 |
| 0x21c38..0x21cb4 (+0x00c38..+0x00cb4) | `STATUS_OPT_TPC_GPC(i)` | R-I4A | 数组（见 §17） | 2:0x1f; 4:0x1f; 5:0x1f | — | G3 | R0 | 515 9p+11o · 580 0H | 数组 32 槽（i=0..31）；槽位展开见 §17；只读状态 | dev_fuse.h:2982 |
| 0x21cb8..0x21d34 (+0x00cb8..+0x00d34) | `STATUS_OPT_ZCULL_GPC(i)` | R-I4A | 数组（见 §17） | 全 0 | — | G3 | R0 | 515 4p+1o · 580 0H | 数组 32 槽（i=0..31）；槽位展开见 §17；只读状态 | dev_fuse.h:3096 |
| 0x21dbc..0x21df8 (+0x00dbc..+0x00df8) | `STATUS_OPT_PES_GPC(i)` | R-I4A | 数组（见 §17） | 2:0x7; 4:0x7; 5:0x7 | — | G3 | R0 | 515 4p+1o · 580 0H | 数组 16 槽（i=0..15）；槽位展开见 §17；只读状态 | dev_fuse.h:3137 |

<a id="cat-4"></a>

## 4. L2 / FBP / FBPA / FBIO / ROP / BAR1

1070 基线：FBP/ROP_L2/FBPA/FBIO disable 全 0，`STATUS_OPT_FBP=0x30`（仅槽 4/5 缺失），`STATUS_OPT_ROP_L2_FBP(0..3)=0`；L2 已满配 8/8 LTC = 2 MiB，无 L2 扩容位（仅能减，不能加）。

本类 63 条（数组折叠后 33 行）；非零基线 3 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x21234 (+0x00234) | `OPT_FBP_DISABLE_CP` | RW-4R | DATA[5:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:804 |
| 0x212c4 (+0x002c4) | `OPT_ROP_L2_DISABLE` | RW-4R | DATA[11:0] | 0x00000000 | — | G1 | R2 | 515 2p+0o · 580 0H | 12-bit (4 FBP x 3?) ROP_L2/LTC disable mask; baseline 0. STATUS_OPT_ROP_L2_FBP(i) derives; only reduces L2/FB. | dev_fuse.h:966 |
| 0x212e4 (+0x002e4) | `OPT_ROP_L2_DISABLE_CP` | RW-4R | DATA[11:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1002 |
| 0x21328 (+0x00328) | `OPT_FB_CONFIG` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | 515 1p+0o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1086 |
| 0x21340 (+0x00340) | `OPT_MEMORY_LOCKED_ENABLED` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w30 b25 / RED w31 b25 | G1 | R2 | 515 0p+2o · 580 1H | Memory locked enable; baseline 0. | dev_fuse.h:1114 |
| 0x21364 (+0x00364) | `OPT_FBP_DISABLE` | RW-4R | DATA[5:0] | 0x00000000 | — | G1 | R2 | 515 2p+0o · 580 0H | FBP disable bits (6 slots); baseline 0. STATUS_OPT_FBP derives from this + CTRL_OPT_FBP; only reduces L2/FB. | dev_fuse.h:1156 |
| 0x21368 (+0x00368) | `OPT_FBPA_DISABLE` | RW-4R | DATA[5:0] | 0x00000000 | — | G1 | R2 | — | FBPA disable; baseline 0. | dev_fuse.h:1160 |
| 0x2136c (+0x0036c) | `OPT_FBIO_DISABLE` | RW-4R | DATA[5:0] | 0x00000000 | — | G1 | R2 | — | FBIO disable; baseline 0. | dev_fuse.h:1164 |
| 0x21370 (+0x00370) | `OPT_FBIO_SHIFT` | RW-4R | DATA[5:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1168 |
| 0x21454 (+0x00454) | `OPT_FBPA_DISABLE_CP` | RW-4R | DATA[5:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1434 |
| 0x21460 (+0x00460) | `OPT_FBIO_DISABLE_CP` | RW-4R | DATA[5:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1448 |
| 0x2149c (+0x0049c) | `OPT_HALF_FBPA_ENABLE` | RW-4R | DATA[5:0] | 0x00000000 | — | G1 | R2 | — | Half-FBPA (32-bit memory interface) enable per FBPA; baseline 0. Memory bus mode, not L2 capacity. | dev_fuse.h:1534 |
| 0x21550 (+0x00550) | `OPT_BAR1_SIZE` | RW-4R | DATA[2:0] | 0x00000000 | — | G1 | R2 | 515 37p+56o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1706 |
| 0x21554 (+0x00554) | `OPT_FB_32B_EN` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w76 b20 / RED w77 b20 / CTL w76 b21 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1710 |
| 0x215cc (+0x005cc) | `OPT_FBP_DEFECTIVE` | RW-4R | DATA[5:0] | 0x00000000 | PRI w82 b7:2 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1858 |
| 0x215d0 (+0x005d0) | `OPT_FBPA_DEFECTIVE` | RW-4R | DATA[5:0] | 0x00000000 | PRI w82 b13:8 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1862 |
| 0x215d4 (+0x005d4) | `OPT_FBIO_DEFECTIVE` | RW-4R | DATA[5:0] | 0x00000000 | PRI w82 b19:14 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1866 |
| 0x215e8 (+0x005e8) | `OPT_ROP_L2_DEFECTIVE` | RW-4R | DATA[11:0] | 0x00000000 | PRI w82 b31:26 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1890 |
| 0x21800 (+0x00800) | `CTRL_OPT_HALF_FBPA` | RWI4R | DATA[31:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2786 |
| 0x2180c (+0x0080c) | `CTRL_OPT_FBIO_SHIFT` | RWI4R | DATA[15:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2920 |
| 0x21810 (+0x00810) | `CTRL_OPT_FBIO_SHIFT_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | 515 0p+0o · 580 1H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2928 |
| 0x21814 (+0x00814) | `CTRL_OPT_FBIO` | RWI4R | DATA[15:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2904 |
| 0x21818 (+0x00818) | `CTRL_OPT_FBPA` | RWI4R | DATA[15:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2697 |
| 0x21834 (+0x00834) | `CTRL_OPT_FB_CONFIG` | RWI4R | DATA[3:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2912 |
| 0x21938 (+0x00938) | `CTRL_OPT_FBP` | RWI4R | DATA[15:0] | 0x00000000 | — | G2 | R2 | 515 5p+3o · 580 0H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2806 |
| 0x21970..0x219ac (+0x00970..+0x009ac) | `CTRL_OPT_ROP_L2_FBP(i)` | RWI4A | 数组（见 §17） | 全 0 | — | G2 | R2 | 515 1p+0o · 580 0H | 数组 16 槽（i=0..15）；槽位展开见 §17；CTRL_OPT 第二层（可加 disable） | dev_fuse.h:2731 |
| 0x21c00 (+0x00c00) | `STATUS_OPT_HALF_FBPA` | R-I4R | DATA[31:0] | 0x00000000 | — | G3 | R0 | 515 4p+7o · 580 2H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3064 |
| 0x21c0c (+0x00c0c) | `STATUS_OPT_FBIO_SHIFT` | R-I4R | DATA[15:0] | 0x00000000 | — | G3 | R0 | 515 26p+15o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3162 |
| 0x21c14 (+0x00c14) | `STATUS_OPT_FBIO` | R-I4R | DATA[15:0] | 0x00000000 | — | G3 | R0 | 515 21p+33o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3146 |
| 0x21c18 (+0x00c18) | `STATUS_OPT_FBPA` | R-I4R | DATA[15:0] | 0x00000000 | — | G3 | R0 | 515 4p+8o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:2999 |
| 0x21c34 (+0x00c34) | `STATUS_OPT_FB_CONFIG` | R-I4R | DATA[3:0] | 0x00000000 | — | G3 | R0 | 515 0p+1o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3154 |
| 0x21d38 (+0x00d38) | `STATUS_OPT_FBP` | R-I4R | DATA[15:0] | **0x00000030** | — | G3 | R0 | 515 34p+59o · 580 0H | Read-only active FBP status; 1=disabled/absent. Baseline 0x30 (bits4,5 absent; FBP0-3 active). | dev_fuse.h:3084 |
| 0x21d70..0x21dac (+0x00d70..+0x00dac) | `STATUS_OPT_ROP_L2_FBP(i)` | R-I4A | 数组（见 §17） | 4:0x3; 5:0x3 | — | G3 | R0 | 515 11p+5o · 580 0H | 数组 16 槽（i=0..15）；槽位展开见 §17；只读状态 | dev_fuse.h:3027 |

<a id="cat-5"></a>

## 5. 内存/显存接口配置（RAM SVOP/RTSEL/WTSEL 等）

1070 基线与各 SKU 的显存接口/时序校准不同；改动可能破坏显存初始化，属高风险的校准/功耗域。

本类 52 条（数组折叠后 52 行）；非零基线 16 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x21384 (+0x00384) | `OPT_RAM_SVOP_DP` | RW-4R | DATA[1:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1188 |
| 0x21388 (+0x00388) | `OPT_RAM_SVOP_PDP` | RW-4R | DATA[1:0] | 0x00000000 | — | G1 | R2 | 515 0p+0o · 580 2H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1192 |
| 0x2138c (+0x0038c) | `OPT_RAM_SVOP_REG` | RW-4R | DATA[1:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1196 |
| 0x21390 (+0x00390) | `OPT_RAM_SVOP_SP` | RW-4R | DATA[1:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1200 |
| 0x21430 (+0x00430) | `OPT_RAM_SVOP_SMPDP` | RW-4R | DATA[1:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1384 |
| 0x2169c (+0x0069c) | `OPT_RAM_RTSEL_TSMCSP` | RW-4R | DATA[1:0] | **0x00000001** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:2064 |
| 0x216a0 (+0x006a0) | `OPT_RAM_WTSEL_TSMCSP` | RW-4R | DATA[2:0] | **0x00000001** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:2068 |
| 0x216a4 (+0x006a4) | `OPT_RAM_RTSEL_TSMCPDP` | RW-4R | DATA[1:0] | **0x00000001** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:2072 |
| 0x216a8 (+0x006a8) | `OPT_RAM_MTSEL_TSMCPDP` | RW-4R | DATA[1:0] | **0x00000001** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:2076 |
| 0x216ac (+0x006ac) | `OPT_RAM_WTSEL_TSMCPDP` | RW-4R | DATA[1:0] | **0x00000001** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:2080 |
| 0x216b0 (+0x006b0) | `OPT_RAM_RCT_TSMCDP` | RW-4R | DATA[1:0] | **0x00000001** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:2084 |
| 0x216b4 (+0x006b4) | `OPT_RAM_WCT_TSMCDP` | RW-4R | DATA[1:0] | **0x00000001** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:2088 |
| 0x216b8 (+0x006b8) | `OPT_RAM_KP_TSMCDP` | RW-4R | DATA[2:0] | **0x00000004** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:2092 |
| 0x2193c (+0x0093c) | `CTRL_OPT_RAM_SVOP_DP` | RWI4R | DATA[1:0] | 0x00000000 | — | G2 | R2 | 515 7p+0o · 580 0H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2740 |
| 0x21940 (+0x00940) | `CTRL_OPT_RAM_SVOP_DP_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | 515 7p+0o · 580 0H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2744 |
| 0x21944 (+0x00944) | `CTRL_OPT_RAM_SVOP_PDP` | RWI4R | DATA[1:0] | 0x00000000 | — | G2 | R2 | 515 7p+0o · 580 0H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2833 |
| 0x21948 (+0x00948) | `CTRL_OPT_RAM_SVOP_PDP_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | 515 7p+0o · 580 0H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2837 |
| 0x2194c (+0x0094c) | `CTRL_OPT_RAM_SVOP_REG` | RWI4R | DATA[1:0] | 0x00000000 | — | G2 | R2 | 515 7p+0o · 580 0H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2962 |
| 0x21950 (+0x00950) | `CTRL_OPT_RAM_SVOP_REG_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | 515 7p+0o · 580 0H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2966 |
| 0x21954 (+0x00954) | `CTRL_OPT_RAM_SVOP_SP` | RWI4R | DATA[1:0] | 0x00000000 | — | G2 | R2 | 515 7p+0o · 580 0H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2849 |
| 0x21958 (+0x00958) | `CTRL_OPT_RAM_SVOP_SP_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | 515 7p+0o · 580 0H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2853 |
| 0x2195c (+0x0095c) | `CTRL_OPT_RAM_SVOP_SMPDP` | RWI4R | DATA[1:0] | 0x00000000 | — | G2 | R2 | 515 4p+0o · 580 0H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2814 |
| 0x21960 (+0x00960) | `CTRL_OPT_RAM_SVOP_SMPDP_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | 515 4p+0o · 580 0H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2818 |
| 0x219fc (+0x009fc) | `CTRL_OPT_RAM_RTSEL_TSMCSP` | RWI4R | DATA[1:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2766 |
| 0x21a00 (+0x00a00) | `CTRL_OPT_RAM_RTSEL_TSMCSP_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2770 |
| 0x21a04 (+0x00a04) | `CTRL_OPT_RAM_WTSEL_TSMCSP` | RWI4R | DATA[2:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2879 |
| 0x21a08 (+0x00a08) | `CTRL_OPT_RAM_WTSEL_TSMCSP_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2883 |
| 0x21a0c (+0x00a0c) | `CTRL_OPT_RAM_RTSEL_TSMCPDP` | RWI4R | DATA[1:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2952 |
| 0x21a10 (+0x00a10) | `CTRL_OPT_RAM_RTSEL_TSMCPDP_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2956 |
| 0x21a14 (+0x00a14) | `CTRL_OPT_RAM_MTSEL_TSMCPDP` | RWI4R | DATA[1:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2942 |
| 0x21a18 (+0x00a18) | `CTRL_OPT_RAM_MTSEL_TSMCPDP_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2946 |
| 0x21a1c (+0x00a1c) | `CTRL_OPT_RAM_WTSEL_TSMCPDP` | RWI4R | DATA[1:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2869 |
| 0x21a20 (+0x00a20) | `CTRL_OPT_RAM_WTSEL_TSMCPDP_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2873 |
| 0x21a24 (+0x00a24) | `CTRL_OPT_RAM_RCT_TSMCDP` | RWI4R | DATA[1:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2972 |
| 0x21a28 (+0x00a28) | `CTRL_OPT_RAM_RCT_TSMCDP_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2976 |
| 0x21a2c (+0x00a2c) | `CTRL_OPT_RAM_WCT_TSMCDP` | RWI4R | DATA[1:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2776 |
| 0x21a30 (+0x00a30) | `CTRL_OPT_RAM_WCT_TSMCDP_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2780 |
| 0x21a34 (+0x00a34) | `CTRL_OPT_RAM_KP_TSMCDP` | RWI4R | DATA[2:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2721 |
| 0x21a38 (+0x00a38) | `CTRL_OPT_RAM_KP_TSMCDP_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2725 |
| 0x21d3c (+0x00d3c) | `STATUS_OPT_RAM_SVOP_DP` | R-I4R | DATA[1:0] | 0x00000000 | — | G3 | R0 | 515 21p+14o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3036 |
| 0x21d44 (+0x00d44) | `STATUS_OPT_RAM_SVOP_PDP` | R-I4R | DATA[1:0] | 0x00000000 | — | G3 | R0 | 515 21p+14o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3105 |
| 0x21d4c (+0x00d4c) | `STATUS_OPT_RAM_SVOP_REG` | R-I4R | DATA[1:0] | 0x00000000 | — | G3 | R0 | 515 21p+14o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3186 |
| 0x21d54 (+0x00d54) | `STATUS_OPT_RAM_SVOP_SP` | R-I4R | DATA[1:0] | 0x00000000 | — | G3 | R0 | 515 21p+14o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3115 |
| 0x21d5c (+0x00d5c) | `STATUS_OPT_RAM_SVOP_SMPDP` | R-I4R | DATA[1:0] | 0x00000000 | — | G3 | R0 | 515 0p+1o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3092 |
| 0x21dfc (+0x00dfc) | `STATUS_OPT_RAM_RTSEL_TSMCSP` | R-I4R | DATA[1:0] | **0x00000001** | — | G3 | R0 | — | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3056 |
| 0x21e04 (+0x00e04) | `STATUS_OPT_RAM_WTSEL_TSMCSP` | R-I4R | DATA[2:0] | **0x00000001** | — | G3 | R0 | — | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3127 |
| 0x21e0c (+0x00e0c) | `STATUS_OPT_RAM_RTSEL_TSMCPDP` | R-I4R | DATA[1:0] | **0x00000001** | — | G3 | R0 | — | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3182 |
| 0x21e14 (+0x00e14) | `STATUS_OPT_RAM_MTSEL_TSMCPDP` | R-I4R | DATA[1:0] | **0x00000001** | — | G3 | R0 | — | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3178 |
| 0x21e1c (+0x00e1c) | `STATUS_OPT_RAM_WTSEL_TSMCPDP` | R-I4R | DATA[1:0] | **0x00000001** | — | G3 | R0 | — | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3123 |
| 0x21e24 (+0x00e24) | `STATUS_OPT_RAM_RCT_TSMCDP` | R-I4R | DATA[1:0] | **0x00000001** | — | G3 | R0 | 515 0p+0o · 580 1H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3190 |
| 0x21e2c (+0x00e2c) | `STATUS_OPT_RAM_WCT_TSMCDP` | R-I4R | DATA[1:0] | **0x00000001** | — | G3 | R0 | — | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3060 |
| 0x21e34 (+0x00e34) | `STATUS_OPT_RAM_KP_TSMCDP` | R-I4R | DATA[2:0] | **0x00000004** | — | G3 | R0 | — | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3023 |

<a id="cat-6"></a>

## 6. 时钟 / 电源 / 热 / 校准

包含工厂校准、SPEEDO/IDDQ（L0 读保护 poison 0xbadf510c）、热/GC6/时钟选择；除观察外不建议写。`OPT_GPC2CLK_CAP`/`OPT_SHF_SPEED_SELECT` 无 515 消费者。

本类 48 条（数组折叠后 48 行）；非零基线 32 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x21244 (+0x00244) | `OPT_SPLIT_RAIL_SD_CLAMP_BYPASS_FUSE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:824 |
| 0x2127c (+0x0027c) | `OPT_INT_TS_OTOB_EN` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:886 |
| 0x21280 (+0x00280) | `OPT_INT_TS_A` | RW-4R | DATA[9:0] | **0x000003f3** | — | G1 | R2 | 515 1p+0o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:892 |
| 0x21284 (+0x00284) | `OPT_INT_TS_B` | RW-4R | DATA[9:0] | **0x000003e5** | — | G1 | R2 | 515 1p+0o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:896 |
| 0x21288 (+0x00288) | `OPT_TS_CALIBRATE` | RW-4R | DATA[7:0] | **0x00000086** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:900 |
| 0x2128c (+0x0028c) | `OPT_FUSE_DEVINIT_REV` | RW-4R | DATA[2:0] | **0x00000001** | PRI w20 b24:22 / RED w21 b24:22 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:904 |
| 0x21290 (+0x00290) | `OPT_INT_TS_VALID` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w20 b25 / RED w21 b25 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:908 |
| 0x212c8 (+0x002c8) | `OPT_CP_BIN` | RW-4R | DATA[3:0] | 0x00000000 | PRI w22 b5:2 / RED w23 b5:2 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:970 |
| 0x212d4 (+0x002d4) | `OPT_IDDQ` | RW-4R | DATA[11:0] | **0xbadf510c** ⚠poison | — | G1 | R2 | 515 0p+8o · 580 2H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:982 |
| 0x212e8 (+0x002e8) | `OPT_XTAL16X_AUTO_ENABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w22 b11 / RED w23 b11 / CTL w22 b12 | G1 | R2 | 515 1p+0o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1006 |
| 0x21358 (+0x00358) | `OPT_THERM_SHUTDOWN_LATCH` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1142 |
| 0x213e0 (+0x003e0) | `OPT_TSOSC_CAL0` | RW-4R | DATA[31:0] | 0x00000000 | PRI w66 b31:29 / RED w67 b31:29 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1280 |
| 0x213e4 (+0x003e4) | `OPT_TSOSC_CAL1` | RW-4R | DATA[31:0] | 0x00000000 | PRI w68 b31:29 / RED w69 b31:29 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1284 |
| 0x213e8 (+0x003e8) | `OPT_TSOSC_CAL2` | RW-4R | DATA[31:0] | 0x00000000 | PRI w70 b31:29 / RED w71 b31:29 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1288 |
| 0x213ec (+0x003ec) | `OPT_TSOSC_CAL_FT_TEMP` | RW-4R | DATA[15:0] | 0x00000000 | PRI w72 b31:29 / RED w73 b31:29 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1292 |
| 0x213f0 (+0x003f0) | `OPT_FEATURE_FUSES_OVERRIDE_DISABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w74 b13 / RED w75 b13 | G1 | RU | — | 禁止 feature-fuse override 机制的名字；515/580 无消费者；不是速率字段 | dev_fuse.h:1296 |
| 0x213f8 (+0x003f8) | `OPT_ROM_DRV_STR` | RW-4R | DATA[1:0] | **0x00000003** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1308 |
| 0x2142c (+0x0042c) | `OPT_GPC2CLK_CAP` | RW-4R | DATA[4:0] | 0x00000000 | — | G1 | RU | — | 515/580 无消费者；与 PTRIM 时钟 capability 不同；语义 UNKNOWN | dev_fuse.h:1380 |
| 0x214a0 (+0x004a0) | `OPT_SPEEDO_REV` | RW-4R | DATA[2:0] | **0x00000001** | — | G1 | R2 | 515 0p+0o · 580 2H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1538 |
| 0x214a4 (+0x004a4) | `OPT_IDDQ_REV` | RW-4R | DATA[2:0] | **0x00000001** | — | G1 | R2 | 515 0p+4o · 580 2H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1542 |
| 0x214a8 (+0x004a8) | `OPT_SPEEDO0` | RW-4R | DATA[11:0] | **0xbadf510c** ⚠poison | — | G1 | R2 | 515 6p+8o · 580 2H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1546 |
| 0x214ac (+0x004ac) | `OPT_SPEEDO1` | RW-4R | DATA[11:0] | **0xbadf510c** ⚠poison | — | G1 | R2 | 515 2p+8o · 580 2H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1550 |
| 0x214b0 (+0x004b0) | `OPT_SPEEDO2` | RW-4R | DATA[11:0] | **0xbadf510c** ⚠poison | — | G1 | R2 | 515 0p+4o · 580 4H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1554 |
| 0x214b4 (+0x004b4) | `OPT_FT_REV` | RW-4R | DATA[10:0] | **0x000000a0** | — | G1 | R2 | 515 0p+2o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1558 |
| 0x214bc (+0x004bc) | `OPT_SLT_REV` | RW-4R | DATA[7:0] | **0x00000001** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1566 |
| 0x214c0 (+0x004c0) | `OPT_TS_TC` | RW-4R | DATA[2:0] | **0x00000004** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1570 |
| 0x214e8 (+0x004e8) | `OPT_SPLIT_RAIL_OVERT_BYPASS_FUSE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1602 |
| 0x214f4 (+0x004f4) | `OPT_FT_DONE` | RW-4R | DATA[9:0] | **0x00000001** | PRI w80 b22:13 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1614 |
| 0x2154c (+0x0054c) | `OPT_GC6_NVVDD_OK_THRESHOLD` | RW-4R | DATA[2:0] | 0x00000000 | PRI w80 b25:23 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1702 |
| 0x2155c (+0x0055c) | `OPT_CP1_DVS_COMPLETE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w80 b26 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1720 |
| 0x21560 (+0x00560) | `OPT_CP2_DVS_COMPLETE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w80 b27 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1726 |
| 0x21568 (+0x00568) | `OPT_GC6_ISLAND_DISABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R2 | 515 5p+1o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1732 |
| 0x21570 (+0x00570) | `OPT_CP1_COMPLETE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w80 b28 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1742 |
| 0x21574 (+0x00574) | `OPT_CP2_COMPLETE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w80 b29 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1748 |
| 0x21578 (+0x00578) | `OPT_IDDQ_CP` | RW-4R | DATA[11:0] | **0xbadf510c** ⚠poison | — | G1 | R2 | 515 0p+4o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1754 |
| 0x21588 (+0x00588) | `OPT_ATE_VMIN` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1776 |
| 0x2159c (+0x0059c) | `OPT_SHF_SPEED_SELECT` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w76 b30 / RED w77 b30 / CTL w76 b31 | G1 | RU | — | 515/580 无消费者；语义/用途 UNKNOWN，不是已证的 SM 发射率开关 | dev_fuse.h:1802 |
| 0x2164c (+0x0064c) | `OPT_ADC_CAL_FUSE_REV` | RW-4R | DATA[1:0] | **0x00000002** | — | G1 | R2 | 515 14p+41o · 580 4H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:2012 |
| 0x21650 (+0x00650) | `OPT_ADC_CAL_GPC0` | RW-4R | 7 字段 → [D-0x21650] | **0x01bf6928** | — | G1 | R2 | 515 32p+64o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:2548 |
| 0x21654 (+0x00654) | `OPT_ADC_CAL_GPC1_DELTA` | RW-4R | 9 字段 → [D-0x21654] | **0x0000b87f** | — | G1 | R2 | 515 29p+18o · 580 5H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:2528 |
| 0x21658 (+0x00658) | `OPT_ADC_CAL_GPC2_DELTA` | RW-4R | 9 字段 → [D-0x21658] | **0x0000d803** | — | G1 | R2 | 515 13p+18o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:2578 |
| 0x2165c (+0x0065c) | `OPT_ADC_CAL_GPC3_DELTA` | RW-4R | 9 字段 → [D-0x2165c] | **0x0000e911** | — | G1 | R2 | 515 13p+18o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:2640 |
| 0x21660 (+0x00660) | `OPT_ADC_CAL_GPC4_DELTA` | RW-4R | 9 字段 → [D-0x21660] | 0x00000000 | — | G1 | R2 | 515 13p+18o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:2660 |
| 0x21664 (+0x00664) | `OPT_ADC_CAL_GPC5_DELTA` | RW-4R | 9 字段 → [D-0x21664] | 0x00000000 | — | G1 | R2 | 515 13p+18o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:2598 |
| 0x21668 (+0x00668) | `OPT_ADC_CAL_SHARED_DELTA` | RW-4R | 9 字段 → [D-0x21668] | **0x0003b852** | — | G1 | R2 | 515 14p+20o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:2558 |
| 0x2166c (+0x0066c) | `OPT_ADC_CAL_SRAM_DELTA` | RW-4R | 9 字段 → [D-0x2166c] | **0x0040992c** | — | G1 | R2 | 515 22p+10o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:2618 |
| 0x2196c (+0x0096c) | `CTRL_OPT_GC6_ISLAND` | RWI4R | DATA bit 0 {ENABLE=0, DISABLE=1} | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2794 |
| 0x21d6c (+0x00d6c) | `STATUS_OPT_GC6_ISLAND` | R-I4R | DATA bit 0 {ENABLE=0, DISABLE=1} | 0x00000000 | — | G3 | R0 | 515 0p+1o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3072 |

<a id="cat-7"></a>

## 7. 显示 / HDMI / HDCP / DP（注意 DP_SPEED_SELECT 是 FP64）

1070 基线：显示/HDMI/DISPLAY disable=0，`OPT_HDCP_EN=1`，`OPT_HDA_DP_MULTI_STREAM_DISABLE=1`，`OPT_DISP_MST_CLONE_ENABLE=1`。**`OPT_DP_SPEED_SELECT` 是 Double Precision（FP64），不是 DisplayPort**。

本类 26 条（数组折叠后 26 行）；非零基线 5 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x21224 (+0x00224) | `OPT_DP_SPEED_SELECT` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w12 b5 / RED w13 b5 / CTL w12 b6 | G1 | R2 | — | Double Precision（FP64）速度/启用熔丝（0=DISABLE/1=ENABLE）；**不是 DisplayPort**；FECS DP override 实测不改吞吐 | dev_fuse.h:784 |
| 0x2124c (+0x0024c) | `OPT_DISPLAY_DISABLE_CP` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:834 |
| 0x212a8 (+0x002a8) | `OPT_DAC_CAL_VALID` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w22 b0 / RED w23 b0 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:934 |
| 0x212ac (+0x002ac) | `OPT_TMDS_VOLT_CTRL_CYA0` | RW-4R | DATA[31:0] | **0x00000031** | — | G1 | R2 | 515 31p+22o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:940 |
| 0x212b0 (+0x002b0) | `OPT_TMDS_CAL_VALID` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w22 b1 / RED w23 b1 | G1 | R2 | 515 0p+0o · 580 1H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:944 |
| 0x212fc (+0x002fc) | `OPT_HDCP_EN` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w30 b13 / RED w31 b13 / CTL w30 b14 | G1 | R2 | 515 56p+43o · 580 3H | HDCP 使能（1070 基线 1）；清 0 无收益且可能影响 HDCP 测试 | dev_fuse.h:1028 |
| 0x21300 (+0x00300) | `OPT_HDCP_TMDSAB_INTERNAL_LCD` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | — | G1 | R2 | 515 20p+13o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1034 |
| 0x21304 (+0x00304) | `OPT_HDCP_TMDSC_INTERNAL_LCD` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | — | G1 | R2 | 515 20p+22o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1040 |
| 0x21308 (+0x00308) | `OPT_HDCP_TMDSD_INTERNAL_LCD` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | — | G1 | R2 | 515 20p+13o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1046 |
| 0x2130c (+0x0030c) | `OPT_HDCP_TMDSE_INTERNAL_LCD` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | — | G1 | R2 | 515 20p+13o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1052 |
| 0x21310 (+0x00310) | `OPT_HDCP_TMDSF_INTERNAL_LCD` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1058 |
| 0x21318 (+0x00318) | `OPT_HDMI_DISABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R2 | 515 2p+0o · 580 0H | HDMI 禁用（1070 基线 0）；高风险 | dev_fuse.h:1064 |
| 0x2134c (+0x0034c) | `OPT_HDA_DP_MULTI_STREAM_DISABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w34 b26 / RED w35 b26 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1128 |
| 0x2137c (+0x0037c) | `OPT_DISPLAY_DISABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R2 | — | 显示引擎禁用（1070 基线 0）；置 1 丢显示，高风险 | dev_fuse.h:1182 |
| 0x21418 (+0x00418) | `OPT_DISP_HEAD_DISABLE` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | — | 显示头禁用（DATA[3:0]）；高风险 | dev_fuse.h:1352 |
| 0x21450 (+0x00450) | `OPT_DISP_HEAD_DISABLE_CP` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1430 |
| 0x214c8 (+0x004c8) | `OPT_DP_DISABLE_PG` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w76 b11 / RED w77 b11 | G1 | R2 | — | 名称中的 DP 按 Double Precision 推断（UNKNOWN），不是 DisplayPort 电源门控已证 | dev_fuse.h:1574 |
| 0x214e4 (+0x004e4) | `OPT_DISP_MST_CLONE_ENABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w76 b12 / RED w77 b12 / CTL w76 b13 | G1 | R2 | 515 24p+24o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1596 |
| 0x215d8 (+0x005d8) | `OPT_DISPLAY_DEFECTIVE` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w82 b20 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1870 |
| 0x21804 (+0x00804) | `CTRL_OPT_DISPLAY` | RWI4R | DATA bit 0 {ENABLE=0, DISABLE=1} | 0x00000000 | — | G2 | R2 | 515 0p+2o · 580 0H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2889 |
| 0x21808 (+0x00808) | `CTRL_OPT_DISP_HEAD` | RWI4R | DATA[3:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2934 |
| 0x219b0 (+0x009b0) | `CTRL_OPT_TMDS_VOLT_CTRL_CYA0` | RWI4R | DATA[31:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2859 |
| 0x219b4 (+0x009b4) | `CTRL_OPT_TMDS_VOLT_CTRL_CYA0_OVERRIDE` | RWI4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2863 |
| 0x21c04 (+0x00c04) | `STATUS_OPT_DISPLAY` | R-I4R | DATA bit 0 {ENABLE=0, DISABLE=1} | 0x00000000 | — | G3 | R0 | 515 30p+51o · 580 4H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3131 |
| 0x21c08 (+0x00c08) | `STATUS_OPT_DISP_HEAD` | R-I4R | DATA[3:0] | 0x00000000 | — | G3 | R0 | 515 0p+1o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3170 |
| 0x21db0 (+0x00db0) | `STATUS_OPT_TMDS_VOLT_CTRL_CYA0` | R-I4R | DATA[31:0] | **0x00000031** | — | G3 | R0 | 515 0p+1o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3119 |

<a id="cat-8"></a>

## 8. 视频编解码（NVDEC / NVENC / VP8/VP9）

1070 基线 NVDEC/NVENC/VP8_VP9 均未禁（=0）；其它 SKU/矿卡可能被切，候选路径是 OPT shadow 清 0 + 相应重初始化（跨 SKU 未测）。

本类 13 条（数组折叠后 13 行）；非零基线 1 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x212cc (+0x002cc) | `OPT_FUSE_UCODE_NVDEC_REV` | RW-4R | DATA[2:0] | **0x00000001** | PRI w22 b8:6 / RED w23 b8:6 | G1 | R2 | 515 396p+56o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:974 |
| 0x21378 (+0x00378) | `OPT_NVDEC_DISABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R2 | 515 0p+10o · 580 0H | NVDEC 禁用（1070 基线 0=未禁）；其它 SKU 可能被切；启用依赖固件/驱动初始化（跨 SKU 未测） | dev_fuse.h:1176 |
| 0x21414 (+0x00414) | `OPT_NVENC_DISABLE` | RW-4R | DATA[1:0] | 0x00000000 | — | G1 | R2 | 515 0p+2o · 580 0H | NVENC 禁用（DATA[1:0]，1070 基线 0=未禁）；其它 SKU 可能被切（跨 SKU 未测） | dev_fuse.h:1348 |
| 0x21458 (+0x00458) | `OPT_NVDEC_DISABLE_CP` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R2 | — | NVDEC 禁用 CP 镜像（1070 基线 0）；语义同 OPT_NVDEC_DISABLE | dev_fuse.h:1438 |
| 0x2145c (+0x0045c) | `OPT_NVENC_DISABLE_CP` | RW-4R | DATA[1:0] | 0x00000000 | — | G1 | R2 | — | NVENC 禁用 CP 镜像 | dev_fuse.h:1444 |
| 0x21500 (+0x00500) | `OPT_VP8_VP9_DISABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w76 b16 / RED w77 b16 / CTL w76 b17 | G1 | R2 | 515 16p+40o · 580 0H | VP8/VP9 解码禁用（1070 基线 0=未禁） | dev_fuse.h:1630 |
| 0x215dc (+0x005dc) | `OPT_NVENC_DEFECTIVE` | RW-4R | DATA[1:0] | 0x00000000 | PRI w82 b22:21 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1876 |
| 0x215e0 (+0x005e0) | `OPT_NVDEC_DEFECTIVE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w82 b23 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1880 |
| 0x21610 (+0x00610) | `OPT_NVENC_THROTTLE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | — | G1 | R2 | 515 17p+40o · 580 0H | NVENC/msenc throttle fuse; baseline 0; read by msencInitCaps_PHYSICAL -> NV0080_CTRL_MSENC_CAPS_FUSE_MSENC_THROTTLE. | dev_fuse.h:1936 |
| 0x21824 (+0x00824) | `CTRL_OPT_NVDEC` | RWI4R | DATA bit 0 {ENABLE=0, DISABLE=1} | 0x00000000 | — | G2 | R2 | 515 0p+0o · 580 3H | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2843 |
| 0x21968 (+0x00968) | `CTRL_OPT_NVENC` | RWI4R | DATA[1:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2758 |
| 0x21c24 (+0x00c24) | `STATUS_OPT_NVDEC` | R-I4R | DATA bit 0 {ENABLE=0, DISABLE=1} | 0x00000000 | — | G3 | R0 | 515 21p+26o · 580 2H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3109 |
| 0x21d68 (+0x00d68) | `STATUS_OPT_NVENC` | R-I4R | DATA[1:0] | 0x00000000 | — | G3 | R0 | 515 22p+5o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3048 |

<a id="cat-9"></a>

## 9. PCIe / XP / 3GIO

1070 基线 lane disable=0，Gen3 speed disable=0；lane/speed 类改动可掉链路，**禁动**；P104 类矿卡的 Gen2 锁定是另一条配置空间车道（与本文档目标不同）。

本类 27 条（数组折叠后 27 行）；非零基线 6 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x21248 (+0x00248) | `OPT_PCIE_LANE_DISABLE_CP` | RW-4R | DATA[1:0] | 0x00000000 | — | G1 | R3 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:830 |
| 0x21250 (+0x00250) | `OPT_DISABLE_GEN3_SPEED` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w14 b11 / RED w15 b11 | G1 | R2 | 515 22p+28o · 580 0H | PCIe Gen3 speed disable; baseline 0. | dev_fuse.h:840 |
| 0x21298 (+0x00298) | `OPT_PCIE_MAGIC_BITS_E` | RW-4R | DATA[31:0] | **0xe0001a00** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:918 |
| 0x2129c (+0x0029c) | `OPT_PCIE_MAGIC_BITS_F` | RW-4R | DATA[31:0] | **0x00000712** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:922 |
| 0x21394 (+0x00394) | `OPT_PCIE_LANE_DISABLE` | RW-4R | DATA[1:0] | 0x00000000 | — | G1 | R3 | — | PCIe lane 禁用；会直接破坏链路，**禁动** | dev_fuse.h:1204 |
| 0x21498 (+0x00498) | `OPT_PCIE_MAGIC_BITS_G` | RW-4R | DATA[31:0] | **0x00006980** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1530 |
| 0x21518 (+0x00518) | `OPT_PCIE_MAGIC_BITS_B` | RW-4R | DATA[31:0] | **0x41000000** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1642 |
| 0x2151c (+0x0051c) | `OPT_PCIE_MAGIC_BITS_C` | RW-4R | DATA[31:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1646 |
| 0x21520 (+0x00520) | `OPT_PCIE_MAGIC_BITS_D` | RW-4R | DATA[31:0] | **0x0003ea00** | — | G1 | R2 | 515 1p+16o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1650 |
| 0x21524 (+0x00524) | `OPT_PEX_PLL_EN_TERM100` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1654 |
| 0x21528 (+0x00528) | `OPT_3GIO_PADCFG_LUT_ADR_R1_1` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1660 |
| 0x2152c (+0x0052c) | `OPT_3GIO_PADCFG_LUT_ADR_R1_0` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1664 |
| 0x21530 (+0x00530) | `OPT_3GIO_PADCFG_LUT_ADR_R2_1` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1668 |
| 0x21534 (+0x00534) | `OPT_3GIO_PADCFG_LUT_ADR_R2_0` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1672 |
| 0x21538 (+0x00538) | `OPT_XP_DFE_ENABLE_CTRL` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1676 |
| 0x2153c (+0x0053c) | `OPT_3GIO_PADCFG_LUT_ADR_R3_0` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1682 |
| 0x21540 (+0x00540) | `OPT_XP_DC_GAIN_ADAPTIVE_CTRL` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1686 |
| 0x21544 (+0x00544) | `OPT_3GIO_PADCFG_LUT_ADR_R3_1` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1692 |
| 0x21548 (+0x00548) | `OPT_XP_DYNAMIC_EQ_TRAINING_CTRL` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1696 |
| 0x21558 (+0x00558) | `OPT_PCIE_MAGIC_BITS_A` | RW-4R | DATA[31:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1716 |
| 0x2157c (+0x0057c) | `OPT_PCIE_BOOT_GEN23_DISABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R2 | 515 23p+29o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1758 |
| 0x21580 (+0x00580) | `OPT_PCIE_BOOT_GEN3_DISABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R2 | 515 12p+31o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1764 |
| 0x2158c (+0x0058c) | `OPT_LTSSM_FAILSAFE_TIMEOUT_DIS` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1780 |
| 0x21594 (+0x00594) | `OPT_ASSR_STICKY_DISABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w76 b26 / RED w77 b26 / CTL w76 b27 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1790 |
| 0x215e4 (+0x005e4) | `OPT_PCIE_LANE_DEFECTIVE` | RW-4R | DATA[1:0] | 0x00000000 | PRI w82 b25:24 | G1 | R3 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1886 |
| 0x2182c (+0x0082c) | `CTRL_OPT_PCIE_LANE` | RWI4R | DATA[1:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2713 |
| 0x21c2c (+0x00c2c) | `STATUS_OPT_PCIE_LANE` | R-I4R | DATA[1:0] | 0x00000000 | — | G3 | R0 | 515 0p+1o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3015 |

<a id="cat-10"></a>

## 10. NVLink

GP104 消费卡无物理 NVLink；基线 disable=0，无反向使能位。

本类 5 条（数组折叠后 5 行）；非零基线 0 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x21684 (+0x00684) | `OPT_NVLINK_DISABLE` | RW-4R | DATA[7:0] | 0x00000000 | — | G1 | R3 | 515 3p+5o · 580 0H | NVLink 禁用（1070 基线 0）；GP104 消费卡无物理 NVLink；这里没有反向使能位，**无增益/禁动** | dev_fuse.h:2040 |
| 0x21688 (+0x00688) | `OPT_NVLINK_DISABLE_CP` | RW-4R | DATA[7:0] | 0x00000000 | — | G1 | R3 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:2044 |
| 0x2168c (+0x0068c) | `OPT_NVLINK_DEFECTIVE` | RW-4R | DATA[7:0] | 0x00000000 | PRI w83 b14:7 | G1 | R3 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:2048 |
| 0x219b8 (+0x009b8) | `CTRL_OPT_NVLINK` | RWI4R | DATA[15:0] | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2750 |
| 0x21db8 (+0x00db8) | `STATUS_OPT_NVLINK` | R-I4R | DATA[15:0] | 0x00000000 | — | G3 | R0 | 515 0p+1o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3040 |

<a id="cat-11"></a>

## 11. 品牌 / DevID / OpenGL / SKU

品牌链依赖 PCI DevID 低 6 位≥0x30、`PTOP_DEBUG_1` bit16、`OPT_NVS_EN`；`OPT_OPENGL_EN` 在 GP104 RM 品牌链不直接读。FECS Quadro 硬件快路径实测有效（见 status.md），品牌/Quadro tune 未改。

本类 16 条（数组折叠后 16 行）；非零基线 5 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x21200 (+0x00200) | `OPT_OPENGL_EN` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w4 b30 / RED w5 b30 / CTL w4 b31 | G1 | R2 | 515 3p+0o · 580 0H | OTP OpenGL 能力熔丝（0=NO/1=YES）；GP104 RM 品牌链不直接读；diag 与 PTOP_DEBUG_1 双重确认；写影子不改变 PTOP_DEBUG_1 bit16（实测） | dev_fuse.h:736 |
| 0x21204 (+0x00204) | `OPT_MCHIP_EN` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w6 b0 / RED w7 b0 / CTL w6 b1 | G1 | R2 | 515 21p+40o · 580 0H | MCHIP enable branding fuse; baseline 1 (live). | dev_fuse.h:742 |
| 0x21208 (+0x00208) | `OPT_3D_CLASS_DIS` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w6 b2 / RED w7 b2 | G1 | R2 | 515 0p+0o · 580 1H | 3D class disable fuse; baseline 0. | dev_fuse.h:748 |
| 0x2120c (+0x0020c) | `OPT_MOBILE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w6 b3 / RED w7 b3 / CTL w6 b4 | G1 | R2 | 515 35p+10o · 580 1H | Notebook/mobile fuse; baseline 0. | dev_fuse.h:754 |
| 0x212c0 (+0x002c0) | `OPT_FAB_ID` | RW-4R | DATA[1:0] | 0x00000000 | — | G1 | R2 | 515 20p+40o · 580 1H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:962 |
| 0x2132c (+0x0032c) | `OPT_SAMPLE_BIN` | RW-4R | DATA[2:0] | 0x00000000 | PRI w30 b19:17 / RED w31 b19:17 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1090 |
| 0x21330 (+0x00330) | `OPT_SAMPLE_TYPE` | RW-4R | DATA[2:0] | 0x00000000 | PRI w30 b22:20 / RED w31 b22:20 | G1 | R2 | 515 21p+40o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1094 |
| 0x2133c (+0x0033c) | `OPT_SUBREVISION` | RW-4R | DATA[3:0] | **0x00000001** | PRI w80 b11:8 | G1 | R2 | 515 8p+3o · 580 1H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1110 |
| 0x213f4 (+0x003f4) | `OPT_INTERNAL_SKU` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | — | G1 | R2 | 515 7p+9o · 580 4H | Internal SKU fuse; baseline 0. If 1 (or devid override enabled) AND gpuReadQuadroSupport true, gpu_features enables all SW features; SEC2 PR HS rejects internal SKU on prod. | dev_fuse.h:1302 |
| 0x214d8 (+0x004d8) | `OPT_PCIE_DEVIDA` | RW-4R | DATA[15:0] | **0x00001b81** | — | G1 | R2 | 515 2p+22o · 580 0H | PCIe Device ID A fuse; baseline 0x1B81 (GTX 1070). | dev_fuse.h:1588 |
| 0x214f0 (+0x004f0) | `OPT_NNE_ID` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w80 b12 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1608 |
| 0x214f8 (+0x004f8) | `OPT_NVS_EN` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w76 b14 / RED w77 b14 / CTL w76 b15 | G1 | R2 | 515 26p+40o · 580 0H | NVIDIA NVS branding fuse; baseline 0. | dev_fuse.h:1618 |
| 0x21510 (+0x00510) | `OPT_VGX_EN` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w76 b18 / RED w77 b18 / CTL w76 b19 | G1 | R2 | 515 23p+40o · 580 0H | VGX/GRID branding fuse; baseline 0. | dev_fuse.h:1636 |
| 0x2156c (+0x0056c) | `OPT_PCIE_DEVIDB` | RW-4R | DATA[15:0] | **0x00001bc1** | — | G1 | R2 | 515 2p+12o · 580 0H | PCIe Device ID B fuse; baseline 0x1BC1. | dev_fuse.h:1738 |
| 0x21584 (+0x00584) | `OPT_DEVID_SW_OVERRIDE_DIS` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w76 b22 / RED w77 b22 | G1 | R2 | 515 29p+44o · 580 3H | DevID override 禁用位（1070 基线 1）；关联 SEC2 PR prod 检查，改动需谨慎 | dev_fuse.h:1770 |
| 0x21634 (+0x00634) | `OPT_REFURBISHED` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w83 b6 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1976 |

<a id="cat-12"></a>

## 12. 制造 / 晶圆 / 版本标识

晶圆/批次/版本/校准标识（身份指纹），通常只读观察，不要写。

本类 23 条（数组折叠后 23 行）；非零基线 10 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x21220 (+0x00220) | `OPT_I2CS_WIDE_EN` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:778 |
| 0x21254 (+0x00254) | `OPT_FUSE_UCODE_ACR_HS_REV` | RW-4R | DATA[2:0] | **0x00000002** | PRI w14 b14:12 / RED w15 b14:12 | G1 | R2 | 515 3p+5o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:846 |
| 0x21258 (+0x00258) | `OPT_FUSE_UCODE_UDE_REV` | RW-4R | DATA[2:0] | **0x00000006** | PRI w14 b17:15 / RED w15 b17:15 | G1 | R2 | 515 0p+3o · 580 0H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:850 |
| 0x2125c (+0x0025c) | `OPT_VENDOR_CODE` | RW-4R | DATA[3:0] | **0x00000001** | PRI w14 b21:18 / RED w15 b21:18 | G1 | R2 | 515 28p+43o · 580 3H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:854 |
| 0x21260 (+0x00260) | `OPT_FAB_CODE` | RW-4R | DATA[5:0] | **0x00000019** | PRI w14 b27:22 / RED w15 b27:22 | G1 | R2 | 515 28p+43o · 580 3H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:858 |
| 0x21264 (+0x00264) | `OPT_LOT_CODE_0` | RW-4R | DATA[31:0] | **0x0c21f0c3** | PRI w14 b31:28 / RED w15 b31:28 | G1 | R2 | 515 28p+43o · 580 3H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:862 |
| 0x21268 (+0x00268) | `OPT_LOT_CODE_1` | RW-4R | DATA[27:0] | 0x00000000 | PRI w16 b31:28 / RED w17 b31:28 | G1 | R2 | 515 29p+44o · 580 3H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:866 |
| 0x2126c (+0x0026c) | `OPT_WAFER_ID` | RW-4R | DATA[5:0] | **0x00000016** | PRI w18 b29:24 / RED w19 b29:24 | G1 | R2 | 515 28p+43o · 580 3H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:870 |
| 0x21270 (+0x00270) | `OPT_X_COORDINATE` | RW-4R | DATA[8:0] | **0x00000003** | PRI w18 b31:30 / RED w19 b31:30 | G1 | R2 | 515 29p+43o · 580 3H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:874 |
| 0x21274 (+0x00274) | `OPT_Y_COORDINATE` | RW-4R | DATA[8:0] | **0x00000006** | PRI w20 b15:7 / RED w21 b15:7 | G1 | R2 | 515 28p+43o · 580 3H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:878 |
| 0x21278 (+0x00278) | `OPT_OPS_RESERVED` | RW-4R | DATA[5:0] | 0x00000000 | PRI w20 b21:16 / RED w21 b21:16 | G1 | R2 | 515 1p+0o · 580 2H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:882 |
| 0x21294 (+0x00294) | `OPT_I2CS_ADDR_SEL` | RW-4R | DATA[1:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:914 |
| 0x212a0 (+0x002a0) | `OPT_FUSE_UCODE_ROM_FLASH_REV` | RW-4R | DATA[2:0] | **0x00000002** | PRI w20 b28:26 / RED w21 b28:26 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:926 |
| 0x212a4 (+0x002a4) | `OPT_FUSE_UCODE_IFR_BOOT_REV` | RW-4R | DATA[2:0] | **0x00000002** | PRI w20 b31:29 / RED w21 b31:29 | G1 | R2 | 515 0p+0o · 580 1H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:930 |
| 0x212b4 (+0x002b4) | `OPT_FIB_REVISION_ID` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:950 |
| 0x212b8 (+0x002b8) | `OPT_MASK_REVISION_ID` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | 515 0p+0o · 580 1H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:954 |
| 0x212bc (+0x002bc) | `OPT_MINOR_EXT_REVISION_ID` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | 515 0p+0o · 580 1H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:958 |
| 0x212d0 (+0x002d0) | `OPT_DONE_MAP` | RW-4R | DATA[7:0] | 0x00000000 | PRI w80 b7:0 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:978 |
| 0x212dc (+0x002dc) | `OPT_PFG` | RW-4R | DATA[6:0] | 0x00000000 | — | G1 | R2 | 515 0p+0o · 580 1H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:992 |
| 0x214d0 (+0x004d0) | `OPT_MAJOR_REVISION_ID` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | 515 0p+0o · 580 1H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1580 |
| 0x214d4 (+0x004d4) | `OPT_MINOR_REVISION_ID` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | 515 0p+0o · 580 1H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1584 |
| 0x214dc (+0x004dc) | `OPT_CUST_ATE_REV` | RW-4R | DATA[3:0] | 0x00000000 | — | G1 | R2 | 515 0p+0o · 580 2H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1592 |
| 0x21590 (+0x00590) | `OPT_FUSE_UCODE_REV` | RW-4R | DATA[2:0] | 0x00000000 | PRI w76 b25:23 / RED w77 b25:23 | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1786 |

<a id="cat-13"></a>

## 13. ECC / VPR / WPR

1070 基线 `OPT_ECC_EN=0`（GeForce 无 ECC）、`OPT_VPR_ENABLED=1`；ECC 开启需 GR/mem_sys 重初始化且改变可用显存/L2，风险高；VPR/WPR 安全链禁动。

本类 2 条（数组折叠后 2 行）；非零基线 1 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x21228 (+0x00228) | `OPT_ECC_EN` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w12 b7 / RED w13 b7 / CTL w12 b8 | G1 | R2 | 515 24p+42o · 580 0H | 全局 ECC 使能（1070 基线 0）；需 GR/mem_sys 重初始化，风险高；其它 SKU 可能不同（未测） | dev_fuse.h:790 |
| 0x2167c (+0x0067c) | `OPT_VPR_ENABLED` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w78 b23 / RED w79 b23 | G1 | R3 | 515 70p+46o · 580 3H | DRM/安全内存策略（1070 基线 1）；改动破坏 HDCP/PR/WPR/安全链，**禁动** | dev_fuse.h:2028 |

<a id="cat-14"></a>

## 14. 安全 / OPT_SECURE_* / 密钥与访问门

127 条 `OPT_SECURE_*` + `OPT_PRIV_*` 密钥/访问门 + `OPT_PMU_SECURED`/`OPT_BSI2PMU_SECURE_TAG`；1070 的单 bit `OPT_SECURE_*` 中 69=1、57=0，1 条 6-bit offset=0x3f。不是 PLM 本身，而是各模块安全写/读/调试策略；**不要作为解锁实验目标**。

本类 160 条（数组折叠后 160 行）；非零基线 102 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x21100 (+0x00100) | `OPT_SECURE_PMGR_I2C0_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b0 / RED w3 b0 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:358 |
| 0x21104 (+0x00104) | `OPT_SECURE_PMGR_I2C0_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b1 / RED w3 b1 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:364 |
| 0x21108 (+0x00108) | `OPT_SECURE_PMGR_I2C1_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b2 / RED w3 b2 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:370 |
| 0x2110c (+0x0010c) | `OPT_SECURE_PMGR_I2C1_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b3 / RED w3 b3 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:376 |
| 0x21110 (+0x00110) | `OPT_SECURE_PMGR_I2C2_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b4 / RED w3 b4 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:382 |
| 0x21114 (+0x00114) | `OPT_SECURE_PMGR_I2C2_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w2 b5 / RED w3 b5 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:388 |
| 0x21118 (+0x00118) | `OPT_SECURE_PMGR_I2C3_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b6 / RED w3 b6 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:394 |
| 0x2111c (+0x0011c) | `OPT_SECURE_PMGR_I2C3_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b7 / RED w3 b7 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:400 |
| 0x21120 (+0x00120) | `OPT_SECURE_PMGR_I2C4_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b8 / RED w3 b8 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:406 |
| 0x21124 (+0x00124) | `OPT_SECURE_PMGR_I2C4_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b9 / RED w3 b9 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:412 |
| 0x21128 (+0x00128) | `OPT_SECURE_PMGR_I2C5_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b10 / RED w3 b10 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:418 |
| 0x2112c (+0x0012c) | `OPT_SECURE_PMGR_I2C5_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b11 / RED w3 b11 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:424 |
| 0x21130 (+0x00130) | `OPT_SECURE_PMGR_I2C6_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b12 / RED w3 b12 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:430 |
| 0x21134 (+0x00134) | `OPT_SECURE_PMGR_I2C6_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b13 / RED w3 b13 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:436 |
| 0x21138 (+0x00138) | `OPT_SECURE_PMGR_I2C7_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b14 / RED w3 b14 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:442 |
| 0x2113c (+0x0013c) | `OPT_SECURE_PMGR_I2C7_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b15 / RED w3 b15 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:448 |
| 0x21140 (+0x00140) | `OPT_SECURE_PMGR_I2C8_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b16 / RED w3 b16 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:454 |
| 0x21144 (+0x00144) | `OPT_SECURE_PMGR_I2C8_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b17 / RED w3 b17 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:460 |
| 0x21148 (+0x00148) | `OPT_SECURE_PMGR_I2C9_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b18 / RED w3 b18 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:466 |
| 0x2114c (+0x0014c) | `OPT_SECURE_PMGR_I2C9_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b19 / RED w3 b19 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:472 |
| 0x21150 (+0x00150) | `OPT_SECURE_PMGR_GPIO_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b20 / RED w3 b20 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:478 |
| 0x21154 (+0x00154) | `OPT_SECURE_PMGR_GPIO_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b21 / RED w3 b21 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:484 |
| 0x21158 (+0x00158) | `OPT_SECURE_PMGR_PWR_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b22 / RED w3 b22 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:490 |
| 0x2115c (+0x0015c) | `OPT_SECURE_PMGR_PWR_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w2 b23 / RED w3 b23 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:496 |
| 0x21160 (+0x00160) | `OPT_SECURE_PMGR_ROM_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b24 / RED w3 b24 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:502 |
| 0x21164 (+0x00164) | `OPT_SECURE_PMGR_ROM_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w2 b25 / RED w3 b25 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:508 |
| 0x21168 (+0x00168) | `OPT_SECURE_PMGR_SECURE_SCRATCH_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w2 b26 / RED w3 b26 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:514 |
| 0x2116c (+0x0016c) | `OPT_SECURE_PMGR_SECURE_SCRATCH_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w2 b27 / RED w3 b27 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:520 |
| 0x21170 (+0x00170) | `OPT_SECURE_PMU_RST_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w2 b28 / RED w3 b28 | G1 | R3 | 515 0p+0o · 580 3H | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:526 |
| 0x21174 (+0x00174) | `OPT_SECURE_PMU_RST_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w2 b29 / RED w3 b29 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:532 |
| 0x21178 (+0x00178) | `OPT_SECURE_PMU_HDCP_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w2 b30 / RED w3 b30 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:538 |
| 0x2117c (+0x0017c) | `OPT_SECURE_PMU_HDCP_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w2 b31 / RED w3 b31 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:544 |
| 0x21180 (+0x00180) | `OPT_SECURE_PMU_SECURE_SCRATCH_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b0 / RED w5 b0 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:550 |
| 0x21184 (+0x00184) | `OPT_SECURE_PMU_SECURE_SCRATCH_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b1 / RED w5 b1 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:556 |
| 0x21188 (+0x00188) | `OPT_SECURE_THERM_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w4 b2 / RED w5 b2 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:562 |
| 0x2118c (+0x0018c) | `OPT_SECURE_THERM_FANTACH_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b3 / RED w5 b3 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:568 |
| 0x21190 (+0x00190) | `OPT_SECURE_FBPA_ECC_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w4 b4 / RED w5 b4 | G1 | R3 | 515 0p+0o · 580 1H | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:574 |
| 0x21194 (+0x00194) | `OPT_SECURE_FBPA_ECC_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b5 / RED w5 b5 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:580 |
| 0x21198 (+0x00198) | `OPT_SECURE_MMU_PLM_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b6 / RED w5 b6 | G1 | R3 | 515 0p+2o · 580 0H | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:586 |
| 0x2119c (+0x0019c) | `OPT_SECURE_THERM_I2CSLAVE_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w4 b7 / RED w5 b7 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:592 |
| 0x211a0 (+0x001a0) | `OPT_SECURE_THERM_INTRUPT_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w4 b8 / RED w5 b8 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:598 |
| 0x211a4 (+0x001a4) | `OPT_SECURE_THERM_ISM_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w4 b9 / RED w5 b9 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:604 |
| 0x211a8 (+0x001a8) | `OPT_SECURE_THERM_PP_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b10 / RED w5 b10 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:610 |
| 0x211ac (+0x001ac) | `OPT_SECURE_THERM_PWRGATE_0_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w4 b11 / RED w5 b11 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:616 |
| 0x211b0 (+0x001b0) | `OPT_SECURE_THERM_PWRGATE_1_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w4 b12 / RED w5 b12 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:622 |
| 0x211b4 (+0x001b4) | `OPT_SECURE_THERM_SLEEPCTL_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w4 b13 / RED w5 b13 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:628 |
| 0x211b8 (+0x001b8) | `OPT_SECURE_GC6_BSI_RAM` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b14 / RED w5 b14 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:634 |
| 0x211bc (+0x001bc) | `OPT_SECURE_THERM_SLOWDOWN_0_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w4 b15 / RED w5 b15 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:640 |
| 0x211c0 (+0x001c0) | `OPT_SECURE_GC6_BSI_DEBUG` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b16 / RED w5 b16 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:646 |
| 0x211c4 (+0x001c4) | `OPT_SECURE_GC6_SCI_FAN` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b17 / RED w5 b17 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:652 |
| 0x211c8 (+0x001c8) | `OPT_SECURE_GC6_SCI_DEBUG` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b18 / RED w5 b18 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:658 |
| 0x211cc (+0x001cc) | `OPT_SECURE_GC6_SCI_SYSTEM` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b19 / RED w5 b19 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:664 |
| 0x211d0 (+0x001d0) | `OPT_SECURE_THERM_SLOWDOWN_1_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w4 b20 / RED w5 b20 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:670 |
| 0x211d4 (+0x001d4) | `OPT_SECURE_THERM_SMARTFAN_0_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w4 b21 / RED w5 b21 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:676 |
| 0x211d8 (+0x001d8) | `OPT_SECURE_THERM_SMARTFAN_1_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b22 / RED w5 b22 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:682 |
| 0x211dc (+0x001dc) | `OPT_SECURE_THERM_THERMAL_LOW_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w4 b23 / RED w5 b23 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:688 |
| 0x211e0 (+0x001e0) | `OPT_SECURE_THERM_THERMAL_MED_HIGH_0_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b24 / RED w5 b24 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:694 |
| 0x211e4 (+0x001e4) | `OPT_SECURE_THERM_THERMAL_MED_HIGH_1_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b25 / RED w5 b25 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:700 |
| 0x211e8 (+0x001e8) | `OPT_SECURE_THERM_VIDCTRL_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b26 / RED w5 b26 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:706 |
| 0x211ec (+0x001ec) | `OPT_SECURE_PMU_SPLIT_RAIL_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b27 / RED w5 b27 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:712 |
| 0x211f0 (+0x001f0) | `OPT_SECURE_GC6_SCI_PWR_SEQ` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b28 / RED w5 b28 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:718 |
| 0x211f4 (+0x001f4) | `OPT_SECURE_GC6_SCI_MAST_FSM` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w4 b29 / RED w5 b29 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:724 |
| 0x211f8 (+0x001f8) | `OPT_JTAGKEY_ACC_DIS` | R--4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w0 b6 / RED w1 b6 | G3 | R0 | — | Read-only fused bit (R--4R), baseline 1; no shadow write. | dev_fuse.h:730 |
| 0x21210 (+0x00210) | `OPT_PRIV_SFK_0` | RW-4R | DATA[31:0] | <redacted> | PRI w6 b31:5 / RED w7 b31:5 | G1 | R3 | 515 0p+1o · 580 0H | 密钥/身份类熔丝（非 poison；公开表值已脱敏）；**禁动** | dev_fuse.h:760 |
| 0x21214 (+0x00214) | `OPT_PRIV_SFK_1` | RW-4R | DATA[31:0] | <redacted> | PRI w8 b31:5 / RED w9 b31:5 | G1 | R3 | 515 0p+1o · 580 0H | 密钥/身份类熔丝（非 poison；公开表值已脱敏）；**禁动** | dev_fuse.h:764 |
| 0x21218 (+0x00218) | `OPT_SECURE_SEC_DEBUG_DIS` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w0 b7 / RED w1 b7 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:768 |
| 0x2121c (+0x0021c) | `OPT_PRIV_SFK_2` | RW-4R | DATA[31:0] | <redacted> | PRI w10 b31:5 / RED w11 b31:5 | G1 | R3 | 515 0p+1o · 580 0H | 密钥/身份类熔丝（非 poison；公开表值已脱敏）；**禁动** | dev_fuse.h:774 |
| 0x21238 (+0x00238) | `OPT_PRIV_SFK_3` | RW-4R | DATA[31:0] | <redacted> | PRI w12 b31:9 / RED w13 b31:9 | G1 | R3 | 515 0p+1o · 580 0H | 密钥/身份类熔丝（非 poison；公开表值已脱敏）；**禁动** | dev_fuse.h:808 |
| 0x2123c (+0x0023c) | `OPT_SECURE_SCC_DIS` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w14 b9 / RED w15 b9 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:812 |
| 0x21240 (+0x00240) | `OPT_SECURE_HDCP_VPR_POLICY_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w14 b10 / RED w15 b10 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:818 |
| 0x212d8 (+0x002d8) | `OPT_SECURE_DISP_SECURE_SCRATCH_RD_SECURE` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w22 b9 / RED w23 b9 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:986 |
| 0x212e0 (+0x002e0) | `OPT_SECURE_SCANDEBUG_ACCESS_DISABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w22 b10 / RED w23 b10 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:996 |
| 0x212ec (+0x002ec) | `OPT_PRIV_PDK_KEY_0` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w22 b31:13 / RED w23 b31:13 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1012 |
| 0x212f0 (+0x002f0) | `OPT_PRIV_PDK_KEY_1` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w24 b31:13 / RED w25 b31:13 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1016 |
| 0x212f4 (+0x002f4) | `OPT_PRIV_PDK_KEY_2` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w26 b31:13 / RED w27 b31:13 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1020 |
| 0x212f8 (+0x002f8) | `OPT_PRIV_PDK_KEY_3` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w28 b31:13 / RED w29 b31:13 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1024 |
| 0x2131c (+0x0031c) | `OPT_SECURE_DISP_SECURE_SCRATCH_WR_SECURE` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w30 b15 / RED w31 b15 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1070 |
| 0x21320 (+0x00320) | `OPT_SECURE_HDCP22_CTRL_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w30 b16 / RED w31 b16 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1076 |
| 0x21324 (+0x00324) | `OPT_PRIVKEY_ACC_DIS` | RW-4R | DATA[2:0] | **0x00000004** | PRI w0 b10:8 / RED w1 b10:8 | G1 | R3 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1082 |
| 0x21334 (+0x00334) | `OPT_SECURE_PRI_SEQUENCER_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w30 b23 / RED w31 b23 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1098 |
| 0x21338 (+0x00338) | `OPT_SECURE_PRI_SEQUENCER_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w30 b24 / RED w31 b24 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1104 |
| 0x21344 (+0x00344) | `OPT_PRIV_PDI_0` | RW-4R | DATA[31:0] | <redacted> | PRI w30 b31:26 / RED w31 b31:26 | G1 | R3 | 515 20p+15o · 580 0H | 密钥/身份类熔丝（非 poison；公开表值已脱敏）；**禁动** | dev_fuse.h:1120 |
| 0x21348 (+0x00348) | `OPT_PRIV_PDI_1` | RW-4R | DATA[31:0] | <redacted> | PRI w32 b31:26 / RED w33 b31:26 | G1 | R3 | 515 20p+15o · 580 0H | 密钥/身份类熔丝（非 poison；公开表值已脱敏）；**禁动** | dev_fuse.h:1124 |
| 0x21360 (+0x00360) | `OPT_PRIV_KEK_0` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w34 b31:27 / RED w35 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1152 |
| 0x21374 (+0x00374) | `OPT_PRIV_KEK_1` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w36 b31:27 / RED w37 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1172 |
| 0x2139c (+0x0039c) | `OPT_PRIV_KEK_2` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w38 b31:27 / RED w39 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1212 |
| 0x213a0 (+0x003a0) | `OPT_PRIV_KEK_3` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w40 b31:27 / RED w41 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1216 |
| 0x213a4 (+0x003a4) | `OPT_PRIV_SBK_0` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w42 b31:27 / RED w43 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1220 |
| 0x213a8 (+0x003a8) | `OPT_PRIV_SBK_1` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w44 b31:27 / RED w45 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1224 |
| 0x213ac (+0x003ac) | `OPT_PRIV_SBK_2` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w46 b31:27 / RED w47 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1228 |
| 0x213b0 (+0x003b0) | `OPT_PRIV_SBK_3` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w48 b31:27 / RED w49 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1232 |
| 0x213b4 (+0x003b4) | `OPT_PRIV_ENDORSEMENT_KEY_0` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w50 b31:27 / RED w51 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1236 |
| 0x213b8 (+0x003b8) | `OPT_PRIV_ENDORSEMENT_KEY_1` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w52 b31:27 / RED w53 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1240 |
| 0x213bc (+0x003bc) | `OPT_PRIV_ENDORSEMENT_KEY_2` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w54 b31:27 / RED w55 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1244 |
| 0x213c0 (+0x003c0) | `OPT_PRIV_ENDORSEMENT_KEY_3` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w56 b31:27 / RED w57 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1248 |
| 0x213c4 (+0x003c4) | `OPT_PRIV_ENDORSEMENT_KEY_4` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w58 b31:27 / RED w59 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1252 |
| 0x213c8 (+0x003c8) | `OPT_PRIV_ENDORSEMENT_KEY_5` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w60 b31:27 / RED w61 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1256 |
| 0x213cc (+0x003cc) | `OPT_PRIV_ENDORSEMENT_KEY_6` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w62 b31:27 / RED w63 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1260 |
| 0x213d0 (+0x003d0) | `OPT_PRIV_ENDORSEMENT_KEY_7` | RW-4R | DATA[31:0] | **0xbadf5108** ⚠poison | PRI w64 b31:27 / RED w65 b31:27 | G1 | R3 | — | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** | dev_fuse.h:1264 |
| 0x213d4 (+0x003d4) | `OPT_SECURE_FUSE_KEY_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w66 b27 / RED w67 b27 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1268 |
| 0x213dc (+0x003dc) | `OPT_SECURE_SE_CONTROL_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w66 b28 / RED w67 b28 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1274 |
| 0x213fc (+0x003fc) | `OPT_SECURE_PFB_AMAP_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b14 / RED w75 b14 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1312 |
| 0x21400 (+0x00400) | `OPT_SECURE_PFB_CYA_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b15 / RED w75 b15 | G1 | R3 | 515 0p+0o · 580 1H | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1318 |
| 0x21404 (+0x00404) | `OPT_SECURE_PFB_NISO_SCRUB_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w74 b16 / RED w75 b16 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1324 |
| 0x21408 (+0x00408) | `OPT_SECURE_PFB_NISO_SCRUB_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b17 / RED w75 b17 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1330 |
| 0x2140c (+0x0040c) | `OPT_SECURE_PFB_HSHUB_CYA_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b18 / RED w75 b18 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1336 |
| 0x21410 (+0x00410) | `OPT_BSI2PMU_SECURE_TAG` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b19 / RED w75 b19 | G1 | R3 | — | BSI->PMU secure tag enable; baseline 1. | dev_fuse.h:1342 |
| 0x2141c (+0x0041c) | `OPT_SECURE_UPSTREAM_CRC_ACCESS_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b20 / RED w75 b20 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1356 |
| 0x21420 (+0x00420) | `OPT_SECURE_UPSTREAM_WBOR_HDCP_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b21 / RED w75 b21 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1362 |
| 0x21424 (+0x00424) | `OPT_SECURE_WBOR0_HDCP_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b22 / RED w75 b22 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1368 |
| 0x21428 (+0x00428) | `OPT_SECURE_PFB_HSHUB_DBG_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b23 / RED w75 b23 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1374 |
| 0x21434 (+0x00434) | `OPT_PRIV_SEC_EN` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w0 b11 / RED w1 b11 | G1 | R3 | 515 159p+66o · 580 4H | OTP/安全写总门之一（1070 基线 1）；**禁动** | dev_fuse.h:1388 |
| 0x21438 (+0x00438) | `OPT_SECURE_PFB_HSHUB_MSCG_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b24 / RED w75 b24 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1394 |
| 0x2143c (+0x0043c) | `OPT_SECURE_PFB_HSHUB_PERF_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b25 / RED w75 b25 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1400 |
| 0x21440 (+0x00440) | `OPT_SECURE_PFB_HSHUB_LTC_CFG_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b26 / RED w75 b26 | G1 | R3 | 515 0p+0o · 580 1H | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1406 |
| 0x21444 (+0x00444) | `OPT_SECURE_PFB_HSHUB_NVL_CFG_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b27 / RED w75 b27 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1412 |
| 0x21448 (+0x00448) | `OPT_SECURE_XBAR_CYA_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b28 / RED w75 b28 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1418 |
| 0x2144c (+0x0044c) | `OPT_SECURE_XBAR_PM_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w74 b29 / RED w75 b29 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1424 |
| 0x21464 (+0x00464) | `OPT_SECURE_PLTS_CBC_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w74 b30 / RED w75 b30 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1452 |
| 0x21468 (+0x00468) | `OPT_SECURE_WBOR1_HDCP_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w74 b31 / RED w75 b31 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1458 |
| 0x2146c (+0x0046c) | `OPT_SECURE_HDCP22_SECRET_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w76 b0 / RED w77 b0 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1464 |
| 0x21470 (+0x00470) | `OPT_SECURE_PLTS_VPR_LEAKAGE_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w76 b1 / RED w77 b1 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1470 |
| 0x21474 (+0x00474) | `OPT_SECURE_PLTS_DSTG_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w76 b2 / RED w77 b2 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1476 |
| 0x21478 (+0x00478) | `OPT_SECURE_PLTS_CYA_ECC_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w76 b3 / RED w77 b3 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1482 |
| 0x2147c (+0x0047c) | `OPT_SECURE_PLTS_CYA_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w76 b4 / RED w77 b4 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1488 |
| 0x21480 (+0x00480) | `OPT_SECURE_PLTS_TSTG_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w76 b5 / RED w77 b5 | G1 | R3 | 515 0p+0o · 580 2H | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1494 |
| 0x21484 (+0x00484) | `OPT_SECURE_PLTS_CGATE_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w76 b6 / RED w77 b6 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1500 |
| 0x21488 (+0x00488) | `OPT_SECURE_FUSE_WDATA_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w76 b7 / RED w77 b7 | G1 | R3 | 515 0p+0o · 580 8H | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1506 |
| 0x2148c (+0x0048c) | `OPT_SECURE_FUSE_WDATA_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w76 b8 / RED w77 b8 | G1 | R3 | 515 2p+0o · 580 0H | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1512 |
| 0x21490 (+0x00490) | `OPT_SECURE_HDCP22_SECRET_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w76 b9 / RED w77 b9 | G1 | R3 | 515 0p+0o · 580 8H | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1518 |
| 0x21494 (+0x00494) | `OPT_SECURE_RAMCHAIN_CMD_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w76 b10 / RED w77 b10 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1524 |
| 0x214fc (+0x004fc) | `OPT_SEC_DISABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R3 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1624 |
| 0x21598 (+0x00598) | `OPT_PMU_SECURED` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w76 b28 / RED w77 b28 / CTL w76 b29 | G1 | R3 | — | PMU secured mode fuse; baseline 1. | dev_fuse.h:1796 |
| 0x215a0 (+0x005a0) | `OPT_SECURE_BA_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b0 / RED w79 b0 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1808 |
| 0x215a4 (+0x005a4) | `OPT_SECURE_BA_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w78 b1 / RED w79 b1 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1814 |
| 0x215a8 (+0x005a8) | `OPT_SECURE_FUSE_OPT_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b2 / RED w79 b2 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1820 |
| 0x215b0 (+0x005b0) | `OPT_SECURE_FUSE_CTRL_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b3 / RED w79 b3 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1826 |
| 0x215b4 (+0x005b4) | `OPT_SECURE_FUSE_CTRL_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w78 b4 / RED w79 b4 | G1 | R3 | 515 2p+0o · 580 0H | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1832 |
| 0x215b8 (+0x005b8) | `OPT_SECURE_FUSE_IDDQINFO_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b5 / RED w79 b5 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1838 |
| 0x215ec (+0x005ec) | `OPT_WPR_ENABLED` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w78 b6 / RED w79 b6 | G1 | R3 | 515 0p+1o · 580 0H | WPR 安全策略（1070 基线 1）；**禁动** | dev_fuse.h:1894 |
| 0x215f8 (+0x005f8) | `OPT_SECURE_DECODE_TRAP_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b7 / RED w79 b7 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1900 |
| 0x215fc (+0x005fc) | `OPT_SECURE_DECODE_TRAP_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w78 b8 / RED w79 b8 | G1 | R3 | 515 0p+0o · 580 1H | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1906 |
| 0x21600 (+0x00600) | `OPT_SECURE_RING_PRIV_LEVEL_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b9 / RED w79 b9 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1912 |
| 0x21604 (+0x00604) | `OPT_SECURE_RING_PRIV_LEVEL_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w78 b10 / RED w79 b10 | G1 | R3 | 515 0p+0o · 580 1H | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1918 |
| 0x21608 (+0x00608) | `OPT_SECURE_RING_PROTECTION_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b11 / RED w79 b11 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1924 |
| 0x2160c (+0x0060c) | `OPT_SECURE_RING_PROTECTION_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w78 b12 / RED w79 b12 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1930 |
| 0x21614 (+0x00614) | `OPT_SECURE_FBPA_MEM_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b13 / RED w79 b13 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1942 |
| 0x21618 (+0x00618) | `OPT_SECURE_FBPA_MEM_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b14 / RED w79 b14 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1948 |
| 0x2161c (+0x0061c) | `OPT_SECURE_FBIO_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b15 / RED w79 b15 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1954 |
| 0x21620 (+0x00620) | `OPT_SECURE_FBIO_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b16 / RED w79 b16 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1960 |
| 0x2162c (+0x0062c) | `OPT_SECURE_DECODE_TRAP_PL_CHECKING_TRAP_SECURE_OFFSET` | RW-4R | DATA[5:0] | **0x0000003f** | — | G1 | R3 | — | 安全策略熔丝（基线=0x3f，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1966 |
| 0x21630 (+0x00630) | `OPT_SECURE_FUSE_SPEEDOINFO_RD_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b17 / RED w79 b17 | G1 | R3 | 515 0p+0o · 580 1H | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1970 |
| 0x21638 (+0x00638) | `OPT_SECURE_JTAG_SECUREID_VALID` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w78 b18 / RED w79 b18 | G1 | R3 | 515 0p+0o · 580 1H | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1982 |
| 0x2163c (+0x0063c) | `OPT_SECURE_SECENGINE_DEBUG_DIS` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w0 b12 / RED w1 b12 | G1 | R3 | 515 199p+32o · 580 3H | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1988 |
| 0x21640 (+0x00640) | `OPT_SECURE_PMU_DEBUG_DIS` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w0 b13 / RED w1 b13 | G1 | R3 | 515 143p+23o · 580 4H | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:1994 |
| 0x21644 (+0x00644) | `OPT_SECURE_NVDEC_DEBUG_DIS` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w0 b14 / RED w1 b14 | G1 | R3 | 515 4p+5o · 580 2H | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:2000 |
| 0x21648 (+0x00648) | `OPT_SECURE_AUDIO_DEBUG_DIS` | RW-4R | DATA bit 0 {NO=0, YES=1} | **0x00000001** | PRI w0 b15 / RED w1 b15 | G1 | R3 | 515 0p+0o · 580 5H | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:2006 |
| 0x21674 (+0x00674) | `OPT_SECURE_UTILSCLK_PRIV_SECURE_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w78 b19 / RED w79 b19 / CTL w78 b20 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:2016 |
| 0x21678 (+0x00678) | `OPT_SECURE_CLOCKS_POISON_PILL_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b21 / RED w79 b21 / CTL w78 b22 | G1 | R3 | — | 安全策略熔丝（基线=0x0，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:2022 |
| 0x21680 (+0x00680) | `OPT_SECURE_HDCP22_CTRL_WR_SECURE` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w78 b24 / RED w79 b24 | G1 | R3 | — | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** | dev_fuse.h:2034 |

<a id="cat-15"></a>

## 15. Spare 备用位

71 条 `SPARE_BIT_*`/`SPARE_BIT_ENDIS_*` + `OPT_SPARE_ADDR_DUMMY`；1070 基线 6 条为 1（SPARE_BIT_0/6/7/13/14/20）；用途 UNKNOWN，**只读观察**。

本类 72 条（数组折叠后 72 行）；非零基线 6 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x21e38 (+0x00e38) | `OPT_SPARE_ADDR_DUMMY` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b1 | G1 | RU | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:2096 |
| 0x21e3c (+0x00e3c) | `SPARE_BIT_0` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w78 b25 | G1 | RU | 515 2p+2o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2102 |
| 0x21e40 (+0x00e40) | `SPARE_BIT_1` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b26 | G1 | RU | 515 5p+30o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2108 |
| 0x21e44 (+0x00e44) | `SPARE_BIT_2` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b27 | G1 | RU | 515 2p+2o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2114 |
| 0x21e48 (+0x00e48) | `SPARE_BIT_3` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b28 | G1 | RU | 515 2p+2o · 580 1H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2120 |
| 0x21e4c (+0x00e4c) | `SPARE_BIT_4` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b29 | G1 | RU | 515 2p+3o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2126 |
| 0x21e50 (+0x00e50) | `SPARE_BIT_5` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w78 b30 | G1 | RU | 515 2p+3o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2132 |
| 0x21e54 (+0x00e54) | `SPARE_BIT_6` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w78 b31 | G1 | RU | 515 2p+3o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2138 |
| 0x21e58 (+0x00e58) | `SPARE_BIT_7` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w79 b25 | G1 | RU | 515 0p+2o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2144 |
| 0x21e5c (+0x00e5c) | `SPARE_BIT_8` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w79 b26 | G1 | RU | 515 0p+2o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2150 |
| 0x21e60 (+0x00e60) | `SPARE_BIT_9` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w79 b27 | G1 | RU | 515 0p+2o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2156 |
| 0x21e64 (+0x00e64) | `SPARE_BIT_10` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w79 b28 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2162 |
| 0x21e68 (+0x00e68) | `SPARE_BIT_11` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w79 b29 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2168 |
| 0x21e6c (+0x00e6c) | `SPARE_BIT_12` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w79 b30 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2174 |
| 0x21e70 (+0x00e70) | `SPARE_BIT_13` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w79 b31 | G1 | RU | 515 26p+0o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2180 |
| 0x21e74 (+0x00e74) | `SPARE_BIT_ENDIS_0` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w84 b2 / CTL w84 b3 | G1 | RU | 515 0p+2o · 580 1H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2186 |
| 0x21e78 (+0x00e78) | `SPARE_BIT_ENDIS_1` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w84 b4 / CTL w84 b5 | G1 | RU | 515 0p+0o · 580 1H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2192 |
| 0x21e7c (+0x00e7c) | `SPARE_BIT_ENDIS_2` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w84 b6 / CTL w84 b7 | G1 | RU | 515 0p+0o · 580 1H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2198 |
| 0x21e80 (+0x00e80) | `SPARE_BIT_ENDIS_3` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w84 b8 / CTL w84 b9 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2204 |
| 0x21e84 (+0x00e84) | `SPARE_BIT_ENDIS_4` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | PRI w84 b10 / CTL w84 b11 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2210 |
| 0x21e88 (+0x00e88) | `SPARE_BIT_14` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w84 b12 | G1 | RU | 515 7p+2o · 580 1H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2216 |
| 0x21e8c (+0x00e8c) | `SPARE_BIT_15` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b13 | G1 | RU | 515 1p+2o · 580 1H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2222 |
| 0x21e90 (+0x00e90) | `SPARE_BIT_16` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b14 | G1 | RU | 515 1p+2o · 580 2H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2228 |
| 0x21e94 (+0x00e94) | `SPARE_BIT_17` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b15 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2234 |
| 0x21e98 (+0x00e98) | `SPARE_BIT_18` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b16 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2240 |
| 0x21e9c (+0x00e9c) | `SPARE_BIT_19` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b17 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2246 |
| 0x21ea0 (+0x00ea0) | `SPARE_BIT_20` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | **0x00000001** | PRI w84 b18 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2252 |
| 0x21ea4 (+0x00ea4) | `SPARE_BIT_21` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b19 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2258 |
| 0x21ea8 (+0x00ea8) | `SPARE_BIT_22` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b20 | G1 | RU | 515 2p+0o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2264 |
| 0x21eac (+0x00eac) | `SPARE_BIT_23` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b21 | G1 | RU | 515 2p+0o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2270 |
| 0x21eb0 (+0x00eb0) | `SPARE_BIT_24` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b22 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2276 |
| 0x21eb4 (+0x00eb4) | `SPARE_BIT_25` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b23 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2282 |
| 0x21eb8 (+0x00eb8) | `SPARE_BIT_26` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b24 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2288 |
| 0x21ebc (+0x00ebc) | `SPARE_BIT_27` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b25 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2294 |
| 0x21ec0 (+0x00ec0) | `SPARE_BIT_28` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b26 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2300 |
| 0x21ec4 (+0x00ec4) | `SPARE_BIT_29` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b27 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2306 |
| 0x21ec8 (+0x00ec8) | `SPARE_BIT_30` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b28 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2312 |
| 0x21ecc (+0x00ecc) | `SPARE_BIT_31` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b29 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2318 |
| 0x21ed0 (+0x00ed0) | `SPARE_BIT_32` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b30 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2324 |
| 0x21ed4 (+0x00ed4) | `SPARE_BIT_33` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w84 b31 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2330 |
| 0x21ed8 (+0x00ed8) | `SPARE_BIT_34` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b0 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2336 |
| 0x21edc (+0x00edc) | `SPARE_BIT_35` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b1 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2342 |
| 0x21ee0 (+0x00ee0) | `SPARE_BIT_36` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b2 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2348 |
| 0x21ee4 (+0x00ee4) | `SPARE_BIT_37` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b3 | G1 | RU | 515 2p+5o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2354 |
| 0x21ee8 (+0x00ee8) | `SPARE_BIT_38` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b4 | G1 | RU | 515 0p+2o · 580 0H | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2360 |
| 0x21eec (+0x00eec) | `SPARE_BIT_39` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b5 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2366 |
| 0x21ef0 (+0x00ef0) | `SPARE_BIT_40` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b6 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2372 |
| 0x21ef4 (+0x00ef4) | `SPARE_BIT_41` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b7 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2378 |
| 0x21ef8 (+0x00ef8) | `SPARE_BIT_42` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b8 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2384 |
| 0x21efc (+0x00efc) | `SPARE_BIT_43` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b9 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2390 |
| 0x21f00 (+0x00f00) | `SPARE_BIT_44` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b10 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2396 |
| 0x21f04 (+0x00f04) | `SPARE_BIT_45` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b11 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2402 |
| 0x21f08 (+0x00f08) | `SPARE_BIT_46` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b12 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2408 |
| 0x21f0c (+0x00f0c) | `SPARE_BIT_47` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b13 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2414 |
| 0x21f10 (+0x00f10) | `SPARE_BIT_48` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b14 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2420 |
| 0x21f14 (+0x00f14) | `SPARE_BIT_49` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b15 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2426 |
| 0x21f18 (+0x00f18) | `SPARE_BIT_50` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b16 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2432 |
| 0x21f1c (+0x00f1c) | `SPARE_BIT_51` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b17 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2438 |
| 0x21f20 (+0x00f20) | `SPARE_BIT_52` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b18 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2444 |
| 0x21f24 (+0x00f24) | `SPARE_BIT_53` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b19 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2450 |
| 0x21f28 (+0x00f28) | `SPARE_BIT_54` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b20 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2456 |
| 0x21f2c (+0x00f2c) | `SPARE_BIT_55` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b21 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2462 |
| 0x21f30 (+0x00f30) | `SPARE_BIT_56` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b22 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2468 |
| 0x21f34 (+0x00f34) | `SPARE_BIT_57` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b23 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2474 |
| 0x21f38 (+0x00f38) | `SPARE_BIT_58` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b24 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2480 |
| 0x21f3c (+0x00f3c) | `SPARE_BIT_59` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b25 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2486 |
| 0x21f40 (+0x00f40) | `SPARE_BIT_60` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b26 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2492 |
| 0x21f44 (+0x00f44) | `SPARE_BIT_61` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b27 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2498 |
| 0x21f48 (+0x00f48) | `SPARE_BIT_62` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b28 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2504 |
| 0x21f4c (+0x00f4c) | `SPARE_BIT_63` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b29 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2510 |
| 0x21f50 (+0x00f50) | `SPARE_BIT_64` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b30 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2516 |
| 0x21f54 (+0x00f54) | `SPARE_BIT_65` | RW-4R | DATA bit 0 {DISABLE=0, ENABLE=1} | 0x00000000 | PRI w85 b31 | G1 | RU | — | 备用 OPT 位；用途 UNKNOWN | dev_fuse.h:2522 |

<a id="cat-16"></a>

## 16. Misc（CP_REV / RESET_DELAY_DISABLE / SEC）

SEC 引擎禁用位（1070 基线 0=未禁）、CP 版本、复位延迟禁用；SEC 禁动。

本类 4 条（数组折叠后 4 行）；非零基线 1 条。

| 地址 (偏移) | 名称（`NV_FUSE_` 省略） | 访问 | 位域 | 基线 | OTP 别名 | 门 | 风险 | 515/580 | 语义/备注 | 源行 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0x214b8 (+0x004b8) | `OPT_CP_REV` | RW-4R | DATA[10:0] | **0x00000080** | — | G1 | R2 | 515 0p+0o · 580 1H | OPT 影子（515 静态引用见计数；功能按名称/位域） | dev_fuse.h:1562 |
| 0x215c0 (+0x005c0) | `OPT_RESET_DELAY_DISABLE` | RW-4R | DATA bit 0 {NO=0, YES=1} | 0x00000000 | — | G1 | R2 | — | OPT 影子；按名称/位域解读；功能未证实 | dev_fuse.h:1844 |
| 0x21828 (+0x00828) | `CTRL_OPT_SEC` | RWI4R | DATA bit 0 {ENABLE=0, DISABLE=1} | 0x00000000 | — | G2 | R2 | — | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 | dev_fuse.h:2800 |
| 0x21c28 (+0x00c28) | `STATUS_OPT_SEC` | R-I4R | DATA bit 0 {ENABLE=0, DISABLE=1} | 0x00000000 | — | G3 | R0 | 515 8p+3o · 580 0H | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 | dev_fuse.h:3078 |

<a id="array-expand"></a>

## 17. 数组槽位展开（8 组 / 192 槽）

主表将 8 个数组各折叠成 1 行（共 520 行）；数组元素合计 192 条（32+32+16+16+32+32+16+16），展开后与 512 标量合计 704 条。数组元素共享基名与字段定义，`IDX(j)` 映射按头文件；基地址递增 4。

### CTRL_OPT_TPC_GPC(i) — 32 槽，0x21838..0x218b4（RWI4A，ctrl_opt_shadow）

| i | BAR0 地址 | 偏移 | 基线 | 门/风险 | 备注 |
|---:|---:|---:|---:|---|---|
| 0 | 0x21838 | +0x00838 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 1 | 0x2183c | +0x0083c | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 2 | 0x21840 | +0x00840 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 3 | 0x21844 | +0x00844 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 4 | 0x21848 | +0x00848 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 5 | 0x2184c | +0x0084c | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 6 | 0x21850 | +0x00850 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 7 | 0x21854 | +0x00854 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 8 | 0x21858 | +0x00858 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 9 | 0x2185c | +0x0085c | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 10 | 0x21860 | +0x00860 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 11 | 0x21864 | +0x00864 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 12 | 0x21868 | +0x00868 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 13 | 0x2186c | +0x0086c | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 14 | 0x21870 | +0x00870 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 15 | 0x21874 | +0x00874 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 16 | 0x21878 | +0x00878 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 17 | 0x2187c | +0x0087c | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 18 | 0x21880 | +0x00880 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 19 | 0x21884 | +0x00884 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 20 | 0x21888 | +0x00888 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 21 | 0x2188c | +0x0088c | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 22 | 0x21890 | +0x00890 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 23 | 0x21894 | +0x00894 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 24 | 0x21898 | +0x00898 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 25 | 0x2189c | +0x0089c | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 26 | 0x218a0 | +0x008a0 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 27 | 0x218a4 | +0x008a4 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 28 | 0x218a8 | +0x008a8 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 29 | 0x218ac | +0x008ac | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 30 | 0x218b0 | +0x008b0 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 31 | 0x218b4 | +0x008b4 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |

### CTRL_OPT_ZCULL_GPC(i) — 32 槽，0x218b8..0x21934（RWI4A，ctrl_opt_shadow）

| i | BAR0 地址 | 偏移 | 基线 | 门/风险 | 备注 |
|---:|---:|---:|---:|---|---|
| 0 | 0x218b8 | +0x008b8 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 1 | 0x218bc | +0x008bc | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 2 | 0x218c0 | +0x008c0 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 3 | 0x218c4 | +0x008c4 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 4 | 0x218c8 | +0x008c8 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 5 | 0x218cc | +0x008cc | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 6 | 0x218d0 | +0x008d0 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 7 | 0x218d4 | +0x008d4 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 8 | 0x218d8 | +0x008d8 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 9 | 0x218dc | +0x008dc | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 10 | 0x218e0 | +0x008e0 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 11 | 0x218e4 | +0x008e4 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 12 | 0x218e8 | +0x008e8 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 13 | 0x218ec | +0x008ec | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 14 | 0x218f0 | +0x008f0 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 15 | 0x218f4 | +0x008f4 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 16 | 0x218f8 | +0x008f8 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 17 | 0x218fc | +0x008fc | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 18 | 0x21900 | +0x00900 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 19 | 0x21904 | +0x00904 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 20 | 0x21908 | +0x00908 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 21 | 0x2190c | +0x0090c | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 22 | 0x21910 | +0x00910 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 23 | 0x21914 | +0x00914 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 24 | 0x21918 | +0x00918 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 25 | 0x2191c | +0x0091c | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 26 | 0x21920 | +0x00920 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 27 | 0x21924 | +0x00924 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 28 | 0x21928 | +0x00928 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 29 | 0x2192c | +0x0092c | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 30 | 0x21930 | +0x00930 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 31 | 0x21934 | +0x00934 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |

### CTRL_OPT_ROP_L2_FBP(i) — 16 槽，0x21970..0x219ac（RWI4A，ctrl_opt_shadow）

| i | BAR0 地址 | 偏移 | 基线 | 门/风险 | 备注 |
|---:|---:|---:|---:|---|---|
| 0 | 0x21970 | +0x00970 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 1 | 0x21974 | +0x00974 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 2 | 0x21978 | +0x00978 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 3 | 0x2197c | +0x0097c | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 4 | 0x21980 | +0x00980 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 5 | 0x21984 | +0x00984 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 6 | 0x21988 | +0x00988 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 7 | 0x2198c | +0x0098c | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 8 | 0x21990 | +0x00990 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 9 | 0x21994 | +0x00994 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 10 | 0x21998 | +0x00998 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 11 | 0x2199c | +0x0099c | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 12 | 0x219a0 | +0x009a0 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 13 | 0x219a4 | +0x009a4 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 14 | 0x219a8 | +0x009a8 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 15 | 0x219ac | +0x009ac | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |

### CTRL_OPT_PES_GPC(i) — 16 槽，0x219bc..0x219f8（RWI4A，ctrl_opt_shadow）

| i | BAR0 地址 | 偏移 | 基线 | 门/风险 | 备注 |
|---:|---:|---:|---:|---|---|
| 0 | 0x219bc | +0x009bc | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 1 | 0x219c0 | +0x009c0 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 2 | 0x219c4 | +0x009c4 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 3 | 0x219c8 | +0x009c8 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 4 | 0x219cc | +0x009cc | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 5 | 0x219d0 | +0x009d0 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 6 | 0x219d4 | +0x009d4 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 7 | 0x219d8 | +0x009d8 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 8 | 0x219dc | +0x009dc | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 9 | 0x219e0 | +0x009e0 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 10 | 0x219e4 | +0x009e4 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 11 | 0x219e8 | +0x009e8 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 12 | 0x219ec | +0x009ec | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 13 | 0x219f0 | +0x009f0 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 14 | 0x219f4 | +0x009f4 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |
| 15 | 0x219f8 | +0x009f8 | 0x00000000 | G2/R2 | 第二层 CTRL_OPT 禁用/覆盖（只 OR 进 disable，不能清 OPT）；1070 基线多为 0 |

### STATUS_OPT_TPC_GPC(i) — 32 槽，0x21c38..0x21cb4（R-I4A，status_readonly）

| i | BAR0 地址 | 偏移 | 基线 | 门/风险 | 备注 |
|---:|---:|---:|---:|---|---|
| 0 | 0x21c38 | +0x00c38 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 1 | 0x21c3c | +0x00c3c | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 2 | 0x21c40 | +0x00c40 | **0x0000001f** | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 3 | 0x21c44 | +0x00c44 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 4 | 0x21c48 | +0x00c48 | **0x0000001f** | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 5 | 0x21c4c | +0x00c4c | **0x0000001f** | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 6 | 0x21c50 | +0x00c50 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 7 | 0x21c54 | +0x00c54 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 8 | 0x21c58 | +0x00c58 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 9 | 0x21c5c | +0x00c5c | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 10 | 0x21c60 | +0x00c60 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 11 | 0x21c64 | +0x00c64 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 12 | 0x21c68 | +0x00c68 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 13 | 0x21c6c | +0x00c6c | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 14 | 0x21c70 | +0x00c70 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 15 | 0x21c74 | +0x00c74 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 16 | 0x21c78 | +0x00c78 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 17 | 0x21c7c | +0x00c7c | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 18 | 0x21c80 | +0x00c80 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 19 | 0x21c84 | +0x00c84 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 20 | 0x21c88 | +0x00c88 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 21 | 0x21c8c | +0x00c8c | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 22 | 0x21c90 | +0x00c90 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 23 | 0x21c94 | +0x00c94 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 24 | 0x21c98 | +0x00c98 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 25 | 0x21c9c | +0x00c9c | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 26 | 0x21ca0 | +0x00ca0 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 27 | 0x21ca4 | +0x00ca4 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 28 | 0x21ca8 | +0x00ca8 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 29 | 0x21cac | +0x00cac | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 30 | 0x21cb0 | +0x00cb0 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |
| 31 | 0x21cb4 | +0x00cb4 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0x1F. |

### STATUS_OPT_ZCULL_GPC(i) — 32 槽，0x21cb8..0x21d34（R-I4A，status_readonly）

| i | BAR0 地址 | 偏移 | 基线 | 门/风险 | 备注 |
|---:|---:|---:|---:|---|---|
| 0 | 0x21cb8 | +0x00cb8 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 1 | 0x21cbc | +0x00cbc | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 2 | 0x21cc0 | +0x00cc0 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 3 | 0x21cc4 | +0x00cc4 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 4 | 0x21cc8 | +0x00cc8 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 5 | 0x21ccc | +0x00ccc | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 6 | 0x21cd0 | +0x00cd0 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 7 | 0x21cd4 | +0x00cd4 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 8 | 0x21cd8 | +0x00cd8 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 9 | 0x21cdc | +0x00cdc | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 10 | 0x21ce0 | +0x00ce0 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 11 | 0x21ce4 | +0x00ce4 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 12 | 0x21ce8 | +0x00ce8 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 13 | 0x21cec | +0x00cec | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 14 | 0x21cf0 | +0x00cf0 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 15 | 0x21cf4 | +0x00cf4 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 16 | 0x21cf8 | +0x00cf8 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 17 | 0x21cfc | +0x00cfc | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 18 | 0x21d00 | +0x00d00 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 19 | 0x21d04 | +0x00d04 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 20 | 0x21d08 | +0x00d08 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 21 | 0x21d0c | +0x00d0c | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 22 | 0x21d10 | +0x00d10 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 23 | 0x21d14 | +0x00d14 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 24 | 0x21d18 | +0x00d18 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 25 | 0x21d1c | +0x00d1c | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 26 | 0x21d20 | +0x00d20 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 27 | 0x21d24 | +0x00d24 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 28 | 0x21d28 | +0x00d28 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 29 | 0x21d2c | +0x00d2c | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 30 | 0x21d30 | +0x00d30 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 31 | 0x21d34 | +0x00d34 | 0x00000000 | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |

### STATUS_OPT_ROP_L2_FBP(i) — 16 槽，0x21d70..0x21dac（R-I4A，status_readonly）

| i | BAR0 地址 | 偏移 | 基线 | 门/风险 | 备注 |
|---:|---:|---:|---:|---|---|
| 0 | 0x21d70 | +0x00d70 | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 1 | 0x21d74 | +0x00d74 | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 2 | 0x21d78 | +0x00d78 | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 3 | 0x21d7c | +0x00d7c | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 4 | 0x21d80 | +0x00d80 | **0x00000003** | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 5 | 0x21d84 | +0x00d84 | **0x00000003** | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 6 | 0x21d88 | +0x00d88 | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 7 | 0x21d8c | +0x00d8c | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 8 | 0x21d90 | +0x00d90 | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 9 | 0x21d94 | +0x00d94 | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 10 | 0x21d98 | +0x00d98 | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 11 | 0x21d9c | +0x00d9c | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 12 | 0x21da0 | +0x00da0 | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 13 | 0x21da4 | +0x00da4 | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 14 | 0x21da8 | +0x00da8 | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |
| 15 | 0x21dac | +0x00dac | 0x00000000 | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonzero -> all enabled. |

### STATUS_OPT_PES_GPC(i) — 16 槽，0x21dbc..0x21df8（R-I4A，status_readonly）

| i | BAR0 地址 | 偏移 | 基线 | 门/风险 | 备注 |
|---:|---:|---:|---:|---|---|
| 0 | 0x21dbc | +0x00dbc | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 1 | 0x21dc0 | +0x00dc0 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 2 | 0x21dc4 | +0x00dc4 | **0x00000007** | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 3 | 0x21dc8 | +0x00dc8 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 4 | 0x21dcc | +0x00dcc | **0x00000007** | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 5 | 0x21dd0 | +0x00dd0 | **0x00000007** | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 6 | 0x21dd4 | +0x00dd4 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 7 | 0x21dd8 | +0x00dd8 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 8 | 0x21ddc | +0x00ddc | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 9 | 0x21de0 | +0x00de0 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 10 | 0x21de4 | +0x00de4 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 11 | 0x21de8 | +0x00de8 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 12 | 0x21dec | +0x00dec | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 13 | 0x21df0 | +0x00df0 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 14 | 0x21df4 | +0x00df4 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 15 | 0x21df8 | +0x00df8 | 0x00000000 | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |

<a id="multi-field"></a>

## 18. 多字段寄存器明细（20 条）

主表中多字段寄存器在“位域”列只写 `N 字段 → [D-0x…]`；以下逐字段列出位域、flags、枚举值（flags 原样引用头文件，不推断未文档化后缀）。

### D-0x21000 `FUSECTRL`

- 地址 `0x21000`（偏移 `+0x00000`），访问 `RW-4R`，kind `fuse_controller`，基线 `**0xc0040000**`，门/风险 `G4/R3`
- 源行 `dev_fuse.h:15`；OTP 别名：`—`
- Host L0 写门说明：no at L0: FUSE_CTRL PRIV_LEVEL_MASK 0x217F8=0xCF allows write only L2 (L3)
- 备注：Fuse macro command/status (SW), sense/program control; PLM 0x217F8=0xCF -> writes only L2+. Baseline 0xC0040000.
- 515 引用样例：`drivers/resman/tools/passthrough/gpu_regs.yml:211`; `drivers/resman/tools/passthrough/specs/gk110_passthrough_spec.yml:974`; `diag/mods/gpu/fuse/gp10x_fuse.cpp:105`; `diag/mods/gpu/fuse/gp10x_fuse.cpp:106`; `diag/mods/gpu/fuse/gm10x_fuse.cpp:111`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `CMD` | [1:0] | `-WIVF` | {IDLE=0, READ=1, WRITE=2, SENSE_CTRL=3} |
| `STATE` | [20:16] | `R--VF` | {RESET=0, POST_RESET=1, LOAD_ROW0=2, LOAD_ROW1=3, IDLE=4, READ_SETUP=5, READ_STROBE=6, SAMPLE_FUSES=7, READ_HOLD=8, FUSE_SRC_SETUP=9, WRITE_SETUP=10, WRITE_ADDR_SETUP=11, …} |
| `MARGIN_READ` | bit 21 | `RWIVF` | {ENABLE=1, DISABLE=0} |
| `RWL` | bit 22 | `RWIVF` | {ENABLE=1, DISABLE=0} |
| `TRCS` | bit 23 | `RWIVF` | {ENABLE=1, DISABLE=0} |
| `AT1` | bit 24 | `RWIVF` | {ENABLE=1, DISABLE=0} |
| `AT0` | bit 25 | `RWIVF` | {ENABLE=1, DISABLE=0} |
| `PD_CTRL` | bit 26 | `RWIVF` | {ENABLE=1, DISABLE=0} |
| `FUSE_SENSE_DONE` | bit 30 | `R--VF` | {NO=0, YES=1} |
| `RECORD_SHIFT_DONE` | bit 31 | `R--VF` | {NO=0, YES=1} |

### D-0x21010 `FUSETIME_RD1`

- 地址 `0x21010`（偏移 `+0x00010`），访问 `RW-4R`，kind `fuse_controller`，基线 `**0x00030303**`，门/风险 `G4/R3`
- 源行 `dev_fuse.h:81`；OTP 别名：`—`
- Host L0 写门说明：no at L0: FUSE_CTRL PRIV_LEVEL_MASK 0x217F8=0xCF allows write only L2 (L3)

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `TSUR_MAX` | [7:0] | `RWIVF` | {INIT=3} |
| `TSUR_FUSEOUT` | [15:8] | `RWIVF` | {INIT=3} |
| `THR_MAX` | [23:16] | `RWIVF` | {INIT=3} |

### D-0x21018 `FUSETIME_PGM1`

- 地址 `0x21018`（偏移 `+0x00018`），访问 `RW-4R`，kind `fuse_controller`，基线 `**0x03030301**`，门/风险 `G4/R3`
- 源行 `dev_fuse.h:97`；OTP 别名：`—`
- Host L0 写门说明：no at L0: FUSE_CTRL PRIV_LEVEL_MASK 0x217F8=0xCF allows write only L2 (L3)
- 515 引用样例：`drivers/resman/kernel/inc/tools/ref2h-fuse.pl:201`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `TSUP_MAX` | [7:0] | `RWIVF` | {INIT=1} |
| `TSUP_ADDR` | [15:8] | `RWIVF` | {INIT=3} |
| `THP_ADDR` | [23:16] | `RWIVF` | {INIT=3} |
| `THP_PS` | [31:24] | `RWIVF` | {INIT=3} |

### D-0x2101c `FUSETIME_PGM2`

- 地址 `0x2101c`（偏移 `+0x0001c`），访问 `RW-4R`，kind `fuse_controller`，基线 `**0x0004007d**`，门/风险 `G4/R3`
- 源行 `dev_fuse.h:111`；OTP 别名：`—`
- Host L0 写门说明：no at L0: FUSE_CTRL PRIV_LEVEL_MASK 0x217F8=0xCF allows write only L2 (L3)
- 515 引用样例：`diag/mods/gpu/fuse/newfuse.cpp:993`; `diag/mods/gpu/fuse/newfuse.cpp:999`; `diag/mods/gpu/fuse/gpufuse.cpp:604`; `diag/mods/gpu/fuse/gpufuse.cpp:611`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `TWIDTH_PGM` | [15:0] | `RWIVF` | {INIT=125} |
| `TSUP_PS` | [23:16] | `RWIVF` | {INIT=4} |

### D-0x21028 `PRIV2INTFC`

- 地址 `0x21028`（偏移 `+0x00028`），访问 `RW-4R`，kind `fuse_controller`，基线 `0x00000000`，门/风险 `G4/R3`
- 源行 `dev_fuse.h:119`；OTP 别名：`—`
- Host L0 写门说明：no at L0: FUSE_CTRL PRIV_LEVEL_MASK 0x217F8=0xCF allows write only L2 (L3)
- 备注：Privilege-to-interface handshake for fuse sense; PLM 0xCF.
- 515 引用样例：`diag/mods/gpu/fuse/gp10x_fuse.cpp:110`; `diag/mods/gpu/fuse/gp10x_fuse.cpp:111`; `diag/mods/gpu/fuse/gp10x_fuse.cpp:113`; `diag/mods/gpu/fuse/hwaccess/ga10xfuseaccessor.cpp:180`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `START_DATA` | bit 0 | `RWIVF` | {INIT=0} |
| `SKIP_RECORDS_DATA` | bit 1 | `RWIVF` | {INIT=0} |

### D-0x21050 `IFF_RECORD`

- 地址 `0x21050`（偏移 `+0x00050`），访问 `R--4R`，kind `fuse_controller`，基线 `**0x00bf009b**`，门/风险 `G4/R0`
- 源行 `dev_fuse.h:131`；OTP 别名：`—`
- Host L0 写门说明：no at L0: IFF_RECORD is R--4R and FUSE_CTRL PLM 0x217F8=0xCF allows writes only at L2
- 备注：IFF (In-Field Fuse?) record read-only register; baseline 0x00BF009B.

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `START` | [7:0] | `R-IVF` | {NONE=0} |
| `LAST` | [23:16] | `R-IVF` | {NONE=0} |

### D-0x21650 `OPT_ADC_CAL_GPC0`

- 地址 `0x21650`（偏移 `+0x00650`），访问 `RW-4R`，kind `opt_shadow`，基线 `**0x01bf6928**`，门/风险 `G1/R2`
- 源行 `dev_fuse.h:2548`；OTP 别名：`—`
- Host L0 写门说明：conditional: requires EN_SW_OVERRIDE=1 (0x21040) and OTP SW_OVERRIDE_FUSE unblown; writes OPT shadow only, not OTP
- 515 引用样例：`drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp10x.c:60`; `drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp10x.c:62`; `drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp10x.c:133`; `drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp10x.c:135`; `drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp100.c:164`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `INTERCEPT_FRAC_DATA` | [15:14] | `RWIVF` | {INIT=0} |
| `SLOPE_FRAC_DATA` | [9:0] | `RWIVF` | {INIT=0} |
| `SLOPE_INT_DATA` | [13:10] | `RWIVF` | {INIT=0} |
| `INTERCEPT_INT_DATA` | [27:16] | `RWIVF` | {INIT=0} |
| `DATA` | [27:0] | `` | — |
| `INTERCEPT_DATA` | [27:14] | `` | — |
| `SLOPE_DDATA` | [13:0] | `` | — |

### D-0x21654 `OPT_ADC_CAL_GPC1_DELTA`

- 地址 `0x21654`（偏移 `+0x00654`），访问 `RW-4R`，kind `opt_shadow`，基线 `**0x0000b87f**`，门/风险 `G1/R2`
- 源行 `dev_fuse.h:2528`；OTP 别名：`—`
- Host L0 写门说明：conditional: requires EN_SW_OVERRIDE=1 (0x21040) and OTP SW_OVERRIDE_FUSE unblown; writes OPT shadow only, not OTP
- 515 引用样例：`drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp10x.c:76`; `drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp10x.c:78`; `drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp10x.c:150`; `drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp10x.c:152`; `drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp100.c:221`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `INTERCEPT_INT_DATA` | [21:14] | `RWIVF` | {INIT=0} |
| `SLOPE_SIGN_DATA` | bit 11 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `INTERCEPT_FRAC_DATA` | [13:12] | `RWIVF` | {INIT=0} |
| `INTERCEPT_SIGN_DATA` | bit 22 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `SLOPE_FRAC_DATA` | [9:0] | `RWIVF` | {INIT=0} |
| `SLOPE_INTEGER_DATA` | bit 10 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `DATA` | [22:0] | `` | — |
| `INTERCEPT_DATA` | [21:12] | `` | — |
| `SLOPE_DATA` | [10:0] | `` | — |

### D-0x21658 `OPT_ADC_CAL_GPC2_DELTA`

- 地址 `0x21658`（偏移 `+0x00658`），访问 `RW-4R`，kind `opt_shadow`，基线 `**0x0000d803**`，门/风险 `G1/R2`
- 源行 `dev_fuse.h:2578`；OTP 别名：`—`
- Host L0 写门说明：conditional: requires EN_SW_OVERRIDE=1 (0x21040) and OTP SW_OVERRIDE_FUSE unblown; writes OPT shadow only, not OTP
- 515 引用样例：`drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp100.c:226`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:145`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:146`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:147`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:148`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `SLOPE_FRAC_DATA` | [9:0] | `RWIVF` | {INIT=0} |
| `INTERCEPT_SIGN_DATA` | bit 22 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `INTERCEPT_FRAC_DATA` | [13:12] | `RWIVF` | {INIT=0} |
| `INTERCEPT_INT_DATA` | [21:14] | `RWIVF` | {INIT=0} |
| `SLOPE_SIGN_DATA` | bit 11 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `SLOPE_INTEGER_DATA` | bit 10 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `DATA` | [22:0] | `` | — |
| `INTERCEPT_DATA` | [21:12] | `` | — |
| `SLOPE_DATA` | [10:0] | `` | — |

### D-0x2165c `OPT_ADC_CAL_GPC3_DELTA`

- 地址 `0x2165c`（偏移 `+0x0065c`），访问 `RW-4R`，kind `opt_shadow`，基线 `**0x0000e911**`，门/风险 `G1/R2`
- 源行 `dev_fuse.h:2640`；OTP 别名：`—`
- Host L0 写门说明：conditional: requires EN_SW_OVERRIDE=1 (0x21040) and OTP SW_OVERRIDE_FUSE unblown; writes OPT shadow only, not OTP
- 515 引用样例：`drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp100.c:231`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:150`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:151`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:152`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:153`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `INTERCEPT_FRAC_DATA` | [13:12] | `RWIVF` | {INIT=0} |
| `SLOPE_INTEGER_DATA` | bit 10 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `INTERCEPT_SIGN_DATA` | bit 22 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `SLOPE_FRAC_DATA` | [9:0] | `RWIVF` | {INIT=0} |
| `INTERCEPT_INT_DATA` | [21:14] | `RWIVF` | {INIT=0} |
| `SLOPE_SIGN_DATA` | bit 11 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `DATA` | [22:0] | `` | — |
| `INTERCEPT_DATA` | [21:12] | `` | — |
| `SLOPE_DATA` | [10:0] | `` | — |

### D-0x21660 `OPT_ADC_CAL_GPC4_DELTA`

- 地址 `0x21660`（偏移 `+0x00660`），访问 `RW-4R`，kind `opt_shadow`，基线 `0x00000000`，门/风险 `G1/R2`
- 源行 `dev_fuse.h:2660`；OTP 别名：`—`
- Host L0 写门说明：conditional: requires EN_SW_OVERRIDE=1 (0x21040) and OTP SW_OVERRIDE_FUSE unblown; writes OPT shadow only, not OTP
- 515 引用样例：`drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp100.c:236`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:155`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:156`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:157`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:158`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `INTERCEPT_SIGN_DATA` | bit 22 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `INTERCEPT_INT_DATA` | [21:14] | `RWIVF` | {INIT=0} |
| `SLOPE_SIGN_DATA` | bit 11 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `SLOPE_FRAC_DATA` | [9:0] | `RWIVF` | {INIT=0} |
| `INTERCEPT_FRAC_DATA` | [13:12] | `RWIVF` | {INIT=0} |
| `SLOPE_INTEGER_DATA` | bit 10 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `DATA` | [22:0] | `` | — |
| `INTERCEPT_DATA` | [21:12] | `` | — |
| `SLOPE_DATA` | [10:0] | `` | — |

### D-0x21664 `OPT_ADC_CAL_GPC5_DELTA`

- 地址 `0x21664`（偏移 `+0x00664`），访问 `RW-4R`，kind `opt_shadow`，基线 `0x00000000`，门/风险 `G1/R2`
- 源行 `dev_fuse.h:2598`；OTP 别名：`—`
- Host L0 写门说明：conditional: requires EN_SW_OVERRIDE=1 (0x21040) and OTP SW_OVERRIDE_FUSE unblown; writes OPT shadow only, not OTP
- 515 引用样例：`drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp100.c:241`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:160`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:161`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:162`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:163`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `SLOPE_INTEGER_DATA` | bit 10 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `INTERCEPT_INT_DATA` | [21:14] | `RWIVF` | {INIT=0} |
| `INTERCEPT_FRAC_DATA` | [13:12] | `RWIVF` | {INIT=0} |
| `SLOPE_FRAC_DATA` | [9:0] | `RWIVF` | {INIT=0} |
| `INTERCEPT_SIGN_DATA` | bit 22 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `SLOPE_SIGN_DATA` | bit 11 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `DATA` | [22:0] | `` | — |
| `INTERCEPT_DATA` | [21:12] | `` | — |
| `SLOPE_DATA` | [10:0] | `` | — |

### D-0x21668 `OPT_ADC_CAL_SHARED_DELTA`

- 地址 `0x21668`（偏移 `+0x00668`），访问 `RW-4R`，kind `opt_shadow`，基线 `**0x0003b852**`，门/风险 `G1/R2`
- 源行 `dev_fuse.h:2558`；OTP 别名：`—`
- Host L0 写门说明：conditional: requires EN_SW_OVERRIDE=1 (0x21040) and OTP SW_OVERRIDE_FUSE unblown; writes OPT shadow only, not OTP
- 515 引用样例：`drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp100.c:246`; `drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp100.c:278`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:170`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:171`; `drivers/resman/src/physical/gpu/fuse/arch/pascal/fuse_gp107.c:172`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `INTERCEPT_FRAC_DATA` | [13:12] | `RWIVF` | {INIT=0} |
| `SLOPE_SIGN_DATA` | bit 11 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `INTERCEPT_SIGN_DATA` | bit 22 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `INTERCEPT_INT_DATA` | [21:14] | `RWIVF` | {INIT=0} |
| `SLOPE_INTEGER_DATA` | bit 10 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `SLOPE_FRAC_DATA` | [9:0] | `RWIVF` | {INIT=0} |
| `DATA` | [22:0] | `` | — |
| `INTERCEPT_DATA` | [21:12] | `` | — |
| `SLOPE_DATA` | [10:0] | `` | — |

### D-0x2166c `OPT_ADC_CAL_SRAM_DELTA`

- 地址 `0x2166c`（偏移 `+0x0066c`），访问 `RW-4R`，kind `opt_shadow`，基线 `**0x0040992c**`，门/风险 `G1/R2`
- 源行 `dev_fuse.h:2618`；OTP 别名：`—`
- Host L0 写门说明：conditional: requires EN_SW_OVERRIDE=1 (0x21040) and OTP SW_OVERRIDE_FUSE unblown; writes OPT shadow only, not OTP
- 515 引用样例：`drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp10x.c:87`; `drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp10x.c:89`; `drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp100.c:251`; `drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp100.c:477`; `drivers/resman/src/physical/gpu/clk/arch/pascal/clk_avfs_gp100.c:479`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `INTERCEPT_INT_DATA` | [21:13] | `RWIVF` | {INIT=0} |
| `SLOPE_SIGN_DATA` | bit 11 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `INTERCEPT_FRAC_DATA` | bit 12 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `SLOPE_INTEGER_DATA` | bit 10 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `SLOPE_FRAC_DATA` | [9:0] | `RWIVF` | {INIT=0} |
| `INTERCEPT_SIGN_DATA` | bit 22 | `RWIVF` | {DISABLE=0, ENABLE=1} |
| `DATA` | [22:0] | `` | — |
| `INTERCEPT_DATA` | [21:12] | `` | — |
| `SLOPE_DATA` | [10:0] | `` | — |

### D-0x217e8 `KEY_PRIV_LEVEL_MASK`

- 地址 `0x217e8`（偏移 `+0x007e8`），访问 `RWE4R`，kind `plm_config`，基线 `**0x00000088**`，门/风险 `G6/R3`
- 源行 `dev_fuse.h:216`；OTP 别名：`—`
- Host L0 写门说明：no/self-protected: PLM regs; CTRL PLM 0x217F8=0xCF restricts FUSE_CTRL writes to L2/L3
- 备注：PLM 0x88: read/write bits=0 -> L3-only access to fuse key regs.

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `READ_PROTECTION` | [2:0] | `RWEVF` | {ALL_LEVELS_ENABLED_FUSE0=7, ALL_LEVELS_DISABLED_FUSE1=0, ALL_LEVELS_ENABLED=7, ALL_LEVELS_DISABLED=0} |
| `READ_PROTECTION_LEVEL0` | bit 0 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `READ_PROTECTION_LEVEL1` | bit 1 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `READ_PROTECTION_LEVEL2` | bit 2 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `READ_VIOLATION` | bit 3 | `RWEVF` | {REPORT_ERROR=1, SOLDIER_ON=0} |
| `WRITE_PROTECTION` | [6:4] | `RWEVF` | {DEFAULT_PRIV_LEVEL=0, ALL_LEVELS_ENABLED=7, ALL_LEVELS_DISABLED=0} |
| `WRITE_PROTECTION_LEVEL0` | bit 4 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_PROTECTION_LEVEL1` | bit 5 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_PROTECTION_LEVEL2` | bit 6 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_VIOLATION` | bit 7 | `RWEVF` | {REPORT_ERROR=1, SOLDIER_ON=0} |

### D-0x217ec `SPEEDOINFO_PRIV_LEVEL_MASK`

- 地址 `0x217ec`（偏移 `+0x007ec`），访问 `RWE4R`，kind `plm_config`，基线 `**0x000000fc**`，门/风险 `G6/R3`
- 源行 `dev_fuse.h:286`；OTP 别名：`—`
- Host L0 写门说明：no/self-protected: PLM regs; CTRL PLM 0x217F8=0xCF restricts FUSE_CTRL writes to L2/L3
- 备注：PLM 0xFC: read only L2 allowed (bit2=1), write all L0-L2 allowed; violation report bits 3/7 set.
- 515 引用样例：`uproc/spark/ucode/pub/c_code/utilities/vcast/coverage_reports/pub_aggregate_report.html:2472`; `uproc/spark/ucode/pub/spark_code/src/common/tu10x/pub_pmu_bar0_reg_rd_wr_instances.ads:55`; `uproc/spark/ucode/pub/spark_code/src/common/tu10x/pub_pmu_bar0_reg_rd_wr_instances.ads:110`; `uproc/spark/ucode/pub/spark_code/src/common/tu10x/update_pmu_plms_tu10x.adb:370`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `READ_PROTECTION` | [2:0] | `RWEVF` | {ALL_LEVELS_ENABLED_FUSE0=7, ALL_LEVELS_ENABLED=7, ALL_LEVELS_DISABLED=0} |
| `READ_PROTECTION_LEVEL0` | bit 0 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `READ_PROTECTION_LEVEL1` | bit 1 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `READ_PROTECTION_LEVEL2` | bit 2 | `RW-VF` | {ENABLED_FUSE1=4, ENABLE=1, DISABLE=0} |
| `READ_VIOLATION` | bit 3 | `RWEVF` | {REPORT_ERROR=1, SOLDIER_ON=0} |
| `WRITE_PROTECTION` | [6:4] | `RWEVF` | {DEFAULT_PRIV_LEVEL=7, ALL_LEVELS_ENABLED=7, ALL_LEVELS_DISABLED=0} |
| `WRITE_PROTECTION_LEVEL0` | bit 4 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_PROTECTION_LEVEL1` | bit 5 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_PROTECTION_LEVEL2` | bit 6 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_VIOLATION` | bit 7 | `RWEVF` | {REPORT_ERROR=1, SOLDIER_ON=0} |

### D-0x217f0 `IDDQINFO_PRIV_LEVEL_MASK`

- 地址 `0x217f0`（偏移 `+0x007f0`），访问 `RWE4R`，kind `plm_config`，基线 `**0x000000fc**`，门/风险 `G6/R3`
- 源行 `dev_fuse.h:181`；OTP 别名：`—`
- Host L0 写门说明：no/self-protected: PLM regs; CTRL PLM 0x217F8=0xCF restricts FUSE_CTRL writes to L2/L3
- 备注：PLM 0xFC: read only L2 allowed, write all L0-L2 allowed.
- 515 引用样例：`uproc/spark/ucode/pub/c_code/utilities/vcast/coverage_reports/pub_aggregate_report.html:2422`; `uproc/spark/ucode/pub/spark_code/src/common/tu10x/pub_pmu_bar0_reg_rd_wr_instances.ads:49`; `uproc/spark/ucode/pub/spark_code/src/common/tu10x/pub_pmu_bar0_reg_rd_wr_instances.ads:104`; `uproc/spark/ucode/pub/spark_code/src/common/tu10x/update_pmu_plms_tu10x.adb:322`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `READ_PROTECTION` | [2:0] | `RWEVF` | {ALL_LEVELS_ENABLED_FUSE0=7, ALL_LEVELS_ENABLED=7, ALL_LEVELS_DISABLED=0} |
| `READ_PROTECTION_LEVEL0` | bit 0 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `READ_PROTECTION_LEVEL1` | bit 1 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `READ_PROTECTION_LEVEL2` | bit 2 | `RW-VF` | {ENABLED_FUSE1=4, ENABLE=1, DISABLE=0} |
| `READ_VIOLATION` | bit 3 | `RWEVF` | {REPORT_ERROR=1, SOLDIER_ON=0} |
| `WRITE_PROTECTION` | [6:4] | `RWEVF` | {DEFAULT_PRIV_LEVEL=7, ALL_LEVELS_ENABLED=7, ALL_LEVELS_DISABLED=0} |
| `WRITE_PROTECTION_LEVEL0` | bit 4 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_PROTECTION_LEVEL1` | bit 5 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_PROTECTION_LEVEL2` | bit 6 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_VIOLATION` | bit 7 | `RWEVF` | {REPORT_ERROR=1, SOLDIER_ON=0} |

### D-0x217f4 `WDATA_PRIV_LEVEL_MASK`

- 地址 `0x217f4`（偏移 `+0x007f4`），访问 `RWE4R`，kind `plm_config`，基线 `**0x0000008f**`，门/风险 `G6/R3`
- 源行 `dev_fuse.h:321`；OTP 别名：`—`
- Host L0 写门说明：no/self-protected: PLM regs; CTRL PLM 0x217F8=0xCF restricts FUSE_CTRL writes to L2/L3
- 备注：PLM 0x8F: read L0-L2 allowed, write bits6:4=0 -> no L0-L2 write (L3 only).
- 515 引用样例：`diag/mods/gpu/fuse/gm10x_fuse.cpp:523`

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `READ_PROTECTION` | [2:0] | `RWEVF` | {ALL_LEVELS_ENABLED_FUSE0=7, ALL_LEVELS_ENABLED=7, ALL_LEVELS_DISABLED=0} |
| `READ_PROTECTION_LEVEL0` | bit 0 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `READ_PROTECTION_LEVEL1` | bit 1 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `READ_PROTECTION_LEVEL2` | bit 2 | `RW-VF` | {ENABLED_FUSE1=4, ENABLE=1, DISABLE=0} |
| `READ_VIOLATION` | bit 3 | `RWEVF` | {REPORT_ERROR=1, SOLDIER_ON=0} |
| `WRITE_PROTECTION` | [6:4] | `RWEVF` | {ALL_LEVELS_ENABLED_FUSE0=7, ALL_LEVELS_DISABLED_FUSE1=0, ALL_LEVELS_ENABLED=7, ALL_LEVELS_DISABLED=0} |
| `WRITE_PROTECTION_LEVEL0` | bit 4 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_PROTECTION_LEVEL1` | bit 5 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_PROTECTION_LEVEL2` | bit 6 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_VIOLATION` | bit 7 | `RWEVF` | {REPORT_ERROR=1, SOLDIER_ON=0} |

### D-0x217f8 `CTRL_PRIV_LEVEL_MASK`

- 地址 `0x217f8`（偏移 `+0x007f8`），访问 `RWE4R`，kind `plm_config`，基线 `**0x000000cf**`，门/风险 `G6/R3`
- 源行 `dev_fuse.h:144`；OTP 别名：`—`
- Host L0 写门说明：no/self-protected: PLM regs; CTRL PLM 0x217F8=0xCF restricts FUSE_CTRL writes to L2/L3
- 备注：PLM 0xCF: read all, write only L2 (L3) for FUSECTRL/FUSEADDR/FUSERDATA/EN_SW_OVERRIDE etc.

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `READ_PROTECTION` | [2:0] | `RWEVF` | {ALL_LEVELS_ENABLED_FUSE0=7, ALL_LEVELS_ENABLED=7, ALL_LEVELS_DISABLED=0} |
| `READ_PROTECTION_LEVEL0` | bit 0 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `READ_PROTECTION_LEVEL1` | bit 1 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `READ_PROTECTION_LEVEL2` | bit 2 | `RW-VF` | {ENABLED_FUSE1=4, ENABLE=1, DISABLE=0} |
| `READ_VIOLATION` | bit 3 | `RWEVF` | {REPORT_ERROR=1, SOLDIER_ON=0} |
| `WRITE_PROTECTION` | [6:4] | `RWEVF` | {ALL_LEVELS_ENABLED_FUSE0=7, ALL_LEVELS_ENABLED=7, ALL_LEVELS_DISABLED=0} |
| `WRITE_PROTECTION_LEVEL0` | bit 4 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_PROTECTION_LEVEL1` | bit 5 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_PROTECTION_LEVEL2` | bit 6 | `RW-VF` | {ENABLED_FUSE1=4, ENABLE=1, DISABLE=0} |
| `WRITE_VIOLATION` | bit 7 | `RWEVF` | {REPORT_ERROR=1, SOLDIER_ON=0} |

### D-0x217fc `OPT_PRIV_LEVEL_MASK`

- 地址 `0x217fc`（偏移 `+0x007fc`），访问 `RWE4R`，kind `plm_config`，基线 `**0x000000ff**`，门/风险 `G6/R3`
- 源行 `dev_fuse.h:251`；OTP 别名：`—`
- Host L0 写门说明：no/self-protected: PLM regs; CTRL PLM 0x217F8=0xCF restricts FUSE_CTRL writes to L2/L3
- 备注：PLM 0xFF: read/write allowed L0/L1/L2 for all OPT_* shadow regs; OPT writes additionally gated by EN_SW_OVERRIDE=1 and OTP SW_OVERRIDE_FUSE unblown.

| 字段 | 位 [hi:lo] | flags | 枚举 / 值 |
|---|---|---|---|
| `READ_PROTECTION` | [2:0] | `RWEVF` | {ALL_LEVELS_ENABLED_FUSE0=7, ALL_LEVELS_ENABLED=7, ALL_LEVELS_DISABLED=0} |
| `READ_PROTECTION_LEVEL0` | bit 0 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `READ_PROTECTION_LEVEL1` | bit 1 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `READ_PROTECTION_LEVEL2` | bit 2 | `RW-VF` | {ENABLED_FUSE1=4, ENABLE=1, DISABLE=0} |
| `READ_VIOLATION` | bit 3 | `RWEVF` | {REPORT_ERROR=1, SOLDIER_ON=0} |
| `WRITE_PROTECTION` | [6:4] | `RWEVF` | {DEFAULT_PRIV_LEVEL=7, ALL_LEVELS_ENABLED=7, ALL_LEVELS_DISABLED=0} |
| `WRITE_PROTECTION_LEVEL0` | bit 4 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_PROTECTION_LEVEL1` | bit 5 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_PROTECTION_LEVEL2` | bit 6 | `RW-VF` | {ENABLE=1, DISABLE=0} |
| `WRITE_VIOLATION` | bit 7 | `RWEVF` | {REPORT_ERROR=1, SOLDIER_ON=0} |

<a id="nonzero-index"></a>

## 19. 非零基线索引（215 条）

按地址排序；数组元素逐槽列出。poison / 脱敏规则同主表。

| 地址 | 名称 | 访问 | 基线 | 类别 | 门/风险 | 备注 |
|---|---|---|---|---|---|---|
| 0x21000 | `FUSECTRL` | RW-4R | **0xc0040000** | fuse_control | G4/R3 | 熔丝控制器命令/状态（CMD/STATE 等）；写需 L2+；**禁止写入/禁动 OTP** |
| 0x21004 | `FUSEADDR` | RW-4R | **0x000000bf** | fuse_control | G4/R3 | 熔丝地址寄存器；随 FUSECTRL 使用；**禁止写入 OTP** |
| 0x21010 | `FUSETIME_RD1` | RW-4R | **0x00030303** | fuse_control | G4/R3 | 熔丝控制器（OTP 路径；禁写） |
| 0x21014 | `FUSETIME_RD2` | RW-4R | **0x0000001e** | fuse_control | G4/R3 | 熔丝控制器（OTP 路径；禁写） |
| 0x21018 | `FUSETIME_PGM1` | RW-4R | **0x03030301** | fuse_control | G4/R3 | 熔丝控制器（OTP 路径；禁写） |
| 0x2101c | `FUSETIME_PGM2` | RW-4R | **0x0004007d** | fuse_control | G4/R3 | 熔丝控制器（OTP 路径；禁写） |
| 0x21050 | `IFF_RECORD` | R--4R | **0x00bf009b** | fuse_control | G4/R0 | IFF 记录（只读） |
| 0x21054 | `FUSETIME_RD3` | RW-4R | **0x00000014** | fuse_control | G4/R3 | 熔丝控制器（OTP 路径；禁写） |
| 0x21114 | `OPT_SECURE_PMGR_I2C2_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2115c | `OPT_SECURE_PMGR_PWR_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21164 | `OPT_SECURE_PMGR_ROM_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21168 | `OPT_SECURE_PMGR_SECURE_SCRATCH_RD_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2116c | `OPT_SECURE_PMGR_SECURE_SCRATCH_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21174 | `OPT_SECURE_PMU_RST_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21178 | `OPT_SECURE_PMU_HDCP_RD_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2117c | `OPT_SECURE_PMU_HDCP_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21180 | `OPT_SECURE_PMU_SECURE_SCRATCH_RD_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21184 | `OPT_SECURE_PMU_SECURE_SCRATCH_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2118c | `OPT_SECURE_THERM_FANTACH_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21194 | `OPT_SECURE_FBPA_ECC_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21198 | `OPT_SECURE_MMU_PLM_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211a8 | `OPT_SECURE_THERM_PP_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211b8 | `OPT_SECURE_GC6_BSI_RAM` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211c0 | `OPT_SECURE_GC6_BSI_DEBUG` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211c4 | `OPT_SECURE_GC6_SCI_FAN` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211c8 | `OPT_SECURE_GC6_SCI_DEBUG` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211cc | `OPT_SECURE_GC6_SCI_SYSTEM` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211d8 | `OPT_SECURE_THERM_SMARTFAN_1_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211e0 | `OPT_SECURE_THERM_THERMAL_MED_HIGH_0_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211e4 | `OPT_SECURE_THERM_THERMAL_MED_HIGH_1_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211e8 | `OPT_SECURE_THERM_VIDCTRL_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211ec | `OPT_SECURE_PMU_SPLIT_RAIL_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211f0 | `OPT_SECURE_GC6_SCI_PWR_SEQ` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211f4 | `OPT_SECURE_GC6_SCI_MAST_FSM` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x211f8 | `OPT_JTAGKEY_ACC_DIS` | R--4R | **0x00000001** | security_plm | G3/R0 | Read-only fused bit (R--4R), baseline 1; no shadow write. |
| 0x21204 | `OPT_MCHIP_EN` | RW-4R | **0x00000001** | branding_devid | G1/R2 | MCHIP enable branding fuse; baseline 1 (live). |
| 0x21210 | `OPT_PRIV_SFK_0` | RW-4R | <redacted> | security_plm | G1/R3 | 密钥/身份类熔丝（非 poison；公开表值已脱敏）；**禁动** |
| 0x21214 | `OPT_PRIV_SFK_1` | RW-4R | <redacted> | security_plm | G1/R3 | 密钥/身份类熔丝（非 poison；公开表值已脱敏）；**禁动** |
| 0x21218 | `OPT_SECURE_SEC_DEBUG_DIS` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2121c | `OPT_PRIV_SFK_2` | RW-4R | <redacted> | security_plm | G1/R3 | 密钥/身份类熔丝（非 poison；公开表值已脱敏）；**禁动** |
| 0x2122c | `OPT_GPC_DISABLE_CP` | RW-4R | **0x00000004** | topology_gr | G1/R1 | CP copy of OPT_GPC_DISABLE; single-domain CP fuse (downbin ORs with OPT); does NOT affect STATUS_OPT |
| 0x21230 | `OPT_TPC_DISABLE_CP` | RW-4R | **0x00007c00** | topology_gr | G1/R1 | CP copy; downbin ORs; does not affect STATUS_OPT_TPC_GPC. |
| 0x21238 | `OPT_PRIV_SFK_3` | RW-4R | <redacted> | security_plm | G1/R3 | 密钥/身份类熔丝（非 poison；公开表值已脱敏）；**禁动** |
| 0x21240 | `OPT_SECURE_HDCP_VPR_POLICY_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21244 | `OPT_SPLIT_RAIL_SD_CLAMP_BYPASS_FUSE` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x21254 | `OPT_FUSE_UCODE_ACR_HS_REV` | RW-4R | **0x00000002** | manufacturing_id | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21258 | `OPT_FUSE_UCODE_UDE_REV` | RW-4R | **0x00000006** | manufacturing_id | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x2125c | `OPT_VENDOR_CODE` | RW-4R | **0x00000001** | manufacturing_id | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21260 | `OPT_FAB_CODE` | RW-4R | **0x00000019** | manufacturing_id | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21264 | `OPT_LOT_CODE_0` | RW-4R | **0x0c21f0c3** | manufacturing_id | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x2126c | `OPT_WAFER_ID` | RW-4R | **0x00000016** | manufacturing_id | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21270 | `OPT_X_COORDINATE` | RW-4R | **0x00000003** | manufacturing_id | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21274 | `OPT_Y_COORDINATE` | RW-4R | **0x00000006** | manufacturing_id | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x2127c | `OPT_INT_TS_OTOB_EN` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x21280 | `OPT_INT_TS_A` | RW-4R | **0x000003f3** | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21284 | `OPT_INT_TS_B` | RW-4R | **0x000003e5** | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21288 | `OPT_TS_CALIBRATE` | RW-4R | **0x00000086** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x2128c | `OPT_FUSE_DEVINIT_REV` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x21290 | `OPT_INT_TS_VALID` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x21298 | `OPT_PCIE_MAGIC_BITS_E` | RW-4R | **0xe0001a00** | pcie_io | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x2129c | `OPT_PCIE_MAGIC_BITS_F` | RW-4R | **0x00000712** | pcie_io | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x212a0 | `OPT_FUSE_UCODE_ROM_FLASH_REV` | RW-4R | **0x00000002** | manufacturing_id | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x212a4 | `OPT_FUSE_UCODE_IFR_BOOT_REV` | RW-4R | **0x00000002** | manufacturing_id | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x212ac | `OPT_TMDS_VOLT_CTRL_CYA0` | RW-4R | **0x00000031** | display_hdcp | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x212cc | `OPT_FUSE_UCODE_NVDEC_REV` | RW-4R | **0x00000001** | video_codec | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x212d4 | `OPT_IDDQ` | RW-4R | **0xbadf510c** ⚠poison | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x212d8 | `OPT_SECURE_DISP_SECURE_SCRATCH_RD_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x212e0 | `OPT_SECURE_SCANDEBUG_ACCESS_DISABLE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x212e8 | `OPT_XTAL16X_AUTO_ENABLE` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x212ec | `OPT_PRIV_PDK_KEY_0` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x212f0 | `OPT_PRIV_PDK_KEY_1` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x212f4 | `OPT_PRIV_PDK_KEY_2` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x212f8 | `OPT_PRIV_PDK_KEY_3` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x212fc | `OPT_HDCP_EN` | RW-4R | **0x00000001** | display_hdcp | G1/R2 | HDCP 使能（1070 基线 1）；清 0 无收益且可能影响 HDCP 测试 |
| 0x2131c | `OPT_SECURE_DISP_SECURE_SCRATCH_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21320 | `OPT_SECURE_HDCP22_CTRL_RD_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21324 | `OPT_PRIVKEY_ACC_DIS` | RW-4R | **0x00000004** | security_plm | G1/R3 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x21338 | `OPT_SECURE_PRI_SEQUENCER_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2133c | `OPT_SUBREVISION` | RW-4R | **0x00000001** | branding_devid | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21344 | `OPT_PRIV_PDI_0` | RW-4R | <redacted> | security_plm | G1/R3 | 密钥/身份类熔丝（非 poison；公开表值已脱敏）；**禁动** |
| 0x21348 | `OPT_PRIV_PDI_1` | RW-4R | <redacted> | security_plm | G1/R3 | 密钥/身份类熔丝（非 poison；公开表值已脱敏）；**禁动** |
| 0x2134c | `OPT_HDA_DP_MULTI_STREAM_DISABLE` | RW-4R | **0x00000001** | display_hdcp | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x21350 | `OPT_GPC_DISABLE` | RW-4R | **0x00000004** | topology_gr | G1/R1 | Topology: bit per GPC, 1=disabled. Baseline bit2=1. STATUS_OPT_GPC follows OPT_GPC_DISABLE live when |
| 0x21354 | `OPT_TPC_DISABLE` | RW-4R | **0x00007c00** | topology_gr | G1/R1 | 30 bits = 6 slots x 5 TPC bits per GPC; 1=disabled. Baseline bits10-14=0x7C00 (GPC2 all 5 TPCs). Fee |
| 0x21358 | `OPT_THERM_SHUTDOWN_LATCH` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x21360 | `OPT_PRIV_KEK_0` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x21374 | `OPT_PRIV_KEK_1` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x2139c | `OPT_PRIV_KEK_2` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213a0 | `OPT_PRIV_KEK_3` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213a4 | `OPT_PRIV_SBK_0` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213a8 | `OPT_PRIV_SBK_1` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213ac | `OPT_PRIV_SBK_2` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213b0 | `OPT_PRIV_SBK_3` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213b4 | `OPT_PRIV_ENDORSEMENT_KEY_0` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213b8 | `OPT_PRIV_ENDORSEMENT_KEY_1` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213bc | `OPT_PRIV_ENDORSEMENT_KEY_2` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213c0 | `OPT_PRIV_ENDORSEMENT_KEY_3` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213c4 | `OPT_PRIV_ENDORSEMENT_KEY_4` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213c8 | `OPT_PRIV_ENDORSEMENT_KEY_5` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213cc | `OPT_PRIV_ENDORSEMENT_KEY_6` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213d0 | `OPT_PRIV_ENDORSEMENT_KEY_7` | RW-4R | **0xbadf5108** ⚠poison | security_plm | G1/R3 | 密钥类熔丝（L0 读保护 poison 0xbadf5108，非真实值）；**禁动** |
| 0x213d4 | `OPT_SECURE_FUSE_KEY_RD_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x213dc | `OPT_SECURE_SE_CONTROL_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x213f8 | `OPT_ROM_DRV_STR` | RW-4R | **0x00000003** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x213fc | `OPT_SECURE_PFB_AMAP_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21400 | `OPT_SECURE_PFB_CYA_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21408 | `OPT_SECURE_PFB_NISO_SCRUB_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2140c | `OPT_SECURE_PFB_HSHUB_CYA_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21410 | `OPT_BSI2PMU_SECURE_TAG` | RW-4R | **0x00000001** | security_plm | G1/R3 | BSI->PMU secure tag enable; baseline 1. |
| 0x2141c | `OPT_SECURE_UPSTREAM_CRC_ACCESS_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21420 | `OPT_SECURE_UPSTREAM_WBOR_HDCP_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21424 | `OPT_SECURE_WBOR0_HDCP_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21428 | `OPT_SECURE_PFB_HSHUB_DBG_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21434 | `OPT_PRIV_SEC_EN` | RW-4R | **0x00000001** | security_plm | G1/R3 | OTP/安全写总门之一（1070 基线 1）；**禁动** |
| 0x21438 | `OPT_SECURE_PFB_HSHUB_MSCG_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2143c | `OPT_SECURE_PFB_HSHUB_PERF_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21440 | `OPT_SECURE_PFB_HSHUB_LTC_CFG_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21444 | `OPT_SECURE_PFB_HSHUB_NVL_CFG_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21448 | `OPT_SECURE_XBAR_CYA_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21468 | `OPT_SECURE_WBOR1_HDCP_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2146c | `OPT_SECURE_HDCP22_SECRET_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21470 | `OPT_SECURE_PLTS_VPR_LEAKAGE_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21474 | `OPT_SECURE_PLTS_DSTG_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21478 | `OPT_SECURE_PLTS_CYA_ECC_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2147c | `OPT_SECURE_PLTS_CYA_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2148c | `OPT_SECURE_FUSE_WDATA_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21490 | `OPT_SECURE_HDCP22_SECRET_RD_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21494 | `OPT_SECURE_RAMCHAIN_CMD_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21498 | `OPT_PCIE_MAGIC_BITS_G` | RW-4R | **0x00006980** | pcie_io | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x214a0 | `OPT_SPEEDO_REV` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x214a4 | `OPT_IDDQ_REV` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x214a8 | `OPT_SPEEDO0` | RW-4R | **0xbadf510c** ⚠poison | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x214ac | `OPT_SPEEDO1` | RW-4R | **0xbadf510c** ⚠poison | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x214b0 | `OPT_SPEEDO2` | RW-4R | **0xbadf510c** ⚠poison | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x214b4 | `OPT_FT_REV` | RW-4R | **0x000000a0** | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x214b8 | `OPT_CP_REV` | RW-4R | **0x00000080** | misc | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x214bc | `OPT_SLT_REV` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x214c0 | `OPT_TS_TC` | RW-4R | **0x00000004** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x214d8 | `OPT_PCIE_DEVIDA` | RW-4R | **0x00001b81** | branding_devid | G1/R2 | PCIe Device ID A fuse; baseline 0x1B81 (GTX 1070). |
| 0x214e4 | `OPT_DISP_MST_CLONE_ENABLE` | RW-4R | **0x00000001** | display_hdcp | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x214f4 | `OPT_FT_DONE` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x21518 | `OPT_PCIE_MAGIC_BITS_B` | RW-4R | **0x41000000** | pcie_io | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x21520 | `OPT_PCIE_MAGIC_BITS_D` | RW-4R | **0x0003ea00** | pcie_io | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21548 | `OPT_XP_DYNAMIC_EQ_TRAINING_CTRL` | RW-4R | **0x00000001** | pcie_io | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x2155c | `OPT_CP1_DVS_COMPLETE` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x21560 | `OPT_CP2_DVS_COMPLETE` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x2156c | `OPT_PCIE_DEVIDB` | RW-4R | **0x00001bc1** | branding_devid | G1/R2 | PCIe Device ID B fuse; baseline 0x1BC1. |
| 0x21570 | `OPT_CP1_COMPLETE` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x21574 | `OPT_CP2_COMPLETE` | RW-4R | **0x00000001** | clocks_power_therm | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x21578 | `OPT_IDDQ_CP` | RW-4R | **0xbadf510c** ⚠poison | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21584 | `OPT_DEVID_SW_OVERRIDE_DIS` | RW-4R | **0x00000001** | branding_devid | G1/R2 | DevID override 禁用位（1070 基线 1）；关联 SEC2 PR prod 检查，改动需谨慎 |
| 0x21598 | `OPT_PMU_SECURED` | RW-4R | **0x00000001** | security_plm | G1/R3 | PMU secured mode fuse; baseline 1. |
| 0x215a4 | `OPT_SECURE_BA_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x215b4 | `OPT_SECURE_FUSE_CTRL_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x215ec | `OPT_WPR_ENABLED` | RW-4R | **0x00000001** | security_plm | G1/R3 | WPR 安全策略（1070 基线 1）；**禁动** |
| 0x215fc | `OPT_SECURE_DECODE_TRAP_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21604 | `OPT_SECURE_RING_PRIV_LEVEL_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2160c | `OPT_SECURE_RING_PROTECTION_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2162c | `OPT_SECURE_DECODE_TRAP_PL_CHECKING_TRAP_SECURE_OFFSET` | RW-4R | **0x0000003f** | security_plm | G1/R3 | 安全策略熔丝（基线=0x3f，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21638 | `OPT_SECURE_JTAG_SECUREID_VALID` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2163c | `OPT_SECURE_SECENGINE_DEBUG_DIS` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21640 | `OPT_SECURE_PMU_DEBUG_DIS` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21644 | `OPT_SECURE_NVDEC_DEBUG_DIS` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21648 | `OPT_SECURE_AUDIO_DEBUG_DIS` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2164c | `OPT_ADC_CAL_FUSE_REV` | RW-4R | **0x00000002** | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21650 | `OPT_ADC_CAL_GPC0` | RW-4R | **0x01bf6928** | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21654 | `OPT_ADC_CAL_GPC1_DELTA` | RW-4R | **0x0000b87f** | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21658 | `OPT_ADC_CAL_GPC2_DELTA` | RW-4R | **0x0000d803** | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x2165c | `OPT_ADC_CAL_GPC3_DELTA` | RW-4R | **0x0000e911** | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21668 | `OPT_ADC_CAL_SHARED_DELTA` | RW-4R | **0x0003b852** | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x2166c | `OPT_ADC_CAL_SRAM_DELTA` | RW-4R | **0x0040992c** | clocks_power_therm | G1/R2 | OPT 影子（515 静态引用见计数；功能按名称/位域） |
| 0x21674 | `OPT_SECURE_UTILSCLK_PRIV_SECURE_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x2167c | `OPT_VPR_ENABLED` | RW-4R | **0x00000001** | ecc_vpr_wpr | G1/R3 | DRM/安全内存策略（1070 基线 1）；改动破坏 HDCP/PR/WPR/安全链，**禁动** |
| 0x21680 | `OPT_SECURE_HDCP22_CTRL_WR_SECURE` | RW-4R | **0x00000001** | security_plm | G1/R3 | 安全策略熔丝（基线=0x1，按实际基线；非全部=1）;改动可能触发 HS/ACR 校验/开门，**禁动** |
| 0x21690 | `OPT_PES_DISABLE` | RW-4R | **0x000001c0** | topology_gr | G1/R1 | 18 bits = 6 slots x 3 PES bits per GPC; 1=disabled. Baseline bits6-8=0x1C0 (GPC2). Feeds STATUS_OPT_ |
| 0x21694 | `OPT_PES_DISABLE_CP` | RW-4R | **0x000001c0** | topology_gr | G1/R1 | CP copy; downbin ORs; does not affect STATUS_OPT_PES_GPC. |
| 0x2169c | `OPT_RAM_RTSEL_TSMCSP` | RW-4R | **0x00000001** | memory_config | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x216a0 | `OPT_RAM_WTSEL_TSMCSP` | RW-4R | **0x00000001** | memory_config | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x216a4 | `OPT_RAM_RTSEL_TSMCPDP` | RW-4R | **0x00000001** | memory_config | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x216a8 | `OPT_RAM_MTSEL_TSMCPDP` | RW-4R | **0x00000001** | memory_config | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x216ac | `OPT_RAM_WTSEL_TSMCPDP` | RW-4R | **0x00000001** | memory_config | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x216b0 | `OPT_RAM_RCT_TSMCDP` | RW-4R | **0x00000001** | memory_config | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x216b4 | `OPT_RAM_WCT_TSMCDP` | RW-4R | **0x00000001** | memory_config | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x216b8 | `OPT_RAM_KP_TSMCDP` | RW-4R | **0x00000004** | memory_config | G1/R2 | OPT 影子；按名称/位域解读；功能未证实 |
| 0x217e8 | `KEY_PRIV_LEVEL_MASK` | RWE4R | **0x00000088** | plm_access | G6/R3 | PLM 0x88: read/write bits=0 -> L3-only access to fuse key regs. |
| 0x217ec | `SPEEDOINFO_PRIV_LEVEL_MASK` | RWE4R | **0x000000fc** | plm_access | G6/R3 | PLM 0xFC: read only L2 allowed (bit2=1), write all L0-L2 allowed; violation report bits 3/7 set. |
| 0x217f0 | `IDDQINFO_PRIV_LEVEL_MASK` | RWE4R | **0x000000fc** | plm_access | G6/R3 | PLM 0xFC: read only L2 allowed, write all L0-L2 allowed. |
| 0x217f4 | `WDATA_PRIV_LEVEL_MASK` | RWE4R | **0x0000008f** | plm_access | G6/R3 | PLM 0x8F: read L0-L2 allowed, write bits6:4=0 -> no L0-L2 write (L3 only). |
| 0x217f8 | `CTRL_PRIV_LEVEL_MASK` | RWE4R | **0x000000cf** | plm_access | G6/R3 | PLM 0xCF: read all, write only L2 (L3) for FUSECTRL/FUSEADDR/FUSERDATA/EN_SW_OVERRIDE etc. |
| 0x217fc | `OPT_PRIV_LEVEL_MASK` | RWE4R | **0x000000ff** | plm_access | G6/R3 | PLM 0xFF: read/write allowed L0/L1/L2 for all OPT_* shadow regs; OPT writes additionally gated by EN |
| 0x21c1c | `STATUS_OPT_GPC` | R-I4R | **0x00000034** | topology_gr | G3/R0 | Read-only live status: bit=1 GPC disabled/absent. Baseline 0x34 = OPT_GPC_DISABLE(4) \| hardwired ab |
| 0x21c40 | `STATUS_OPT_TPC_GPC(2)` | R-I4A | **0x0000001f** | topology_gr | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0 |
| 0x21c48 | `STATUS_OPT_TPC_GPC(4)` | R-I4A | **0x0000001f** | topology_gr | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0 |
| 0x21c4c | `STATUS_OPT_TPC_GPC(5)` | R-I4A | **0x0000001f** | topology_gr | G3/R0 | Read-only array per GPC slot (0..5); 5 TPC bits, 1=disabled/absent. Baseline slots: 0,1,3=0; 2,4,5=0 |
| 0x21d38 | `STATUS_OPT_FBP` | R-I4R | **0x00000030** | l2_fb_rop | G3/R0 | Read-only active FBP status; 1=disabled/absent. Baseline 0x30 (bits4,5 absent; FBP0-3 active). |
| 0x21d80 | `STATUS_OPT_ROP_L2_FBP(4)` | R-I4A | **0x00000003** | l2_fb_rop | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonze |
| 0x21d84 | `STATUS_OPT_ROP_L2_FBP(5)` | R-I4A | **0x00000003** | l2_fb_rop | G3/R0 | Read-only per-FBP ROP/L2 status; 1=disabled/absent. Slots 4,5=3 baseline; 0..3 not in baseline nonze |
| 0x21db0 | `STATUS_OPT_TMDS_VOLT_CTRL_CYA0` | R-I4R | **0x00000031** | display_hdcp | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 0x21dc4 | `STATUS_OPT_PES_GPC(2)` | R-I4A | **0x00000007** | topology_gr | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 0x21dcc | `STATUS_OPT_PES_GPC(4)` | R-I4A | **0x00000007** | topology_gr | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 0x21dd0 | `STATUS_OPT_PES_GPC(5)` | R-I4A | **0x00000007** | topology_gr | G3/R0 | Read-only array per GPC slot (0..5); 3 PES bits, 1=disabled/absent. Baseline slots 0,1,3=0; 2,4,5=7. |
| 0x21dfc | `STATUS_OPT_RAM_RTSEL_TSMCSP` | R-I4R | **0x00000001** | memory_config | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 0x21e04 | `STATUS_OPT_RAM_WTSEL_TSMCSP` | R-I4R | **0x00000001** | memory_config | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 0x21e0c | `STATUS_OPT_RAM_RTSEL_TSMCPDP` | R-I4R | **0x00000001** | memory_config | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 0x21e14 | `STATUS_OPT_RAM_MTSEL_TSMCPDP` | R-I4R | **0x00000001** | memory_config | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 0x21e1c | `STATUS_OPT_RAM_WTSEL_TSMCPDP` | R-I4R | **0x00000001** | memory_config | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 0x21e24 | `STATUS_OPT_RAM_RCT_TSMCDP` | R-I4R | **0x00000001** | memory_config | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 0x21e2c | `STATUS_OPT_RAM_WCT_TSMCDP` | R-I4R | **0x00000001** | memory_config | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 0x21e34 | `STATUS_OPT_RAM_KP_TSMCDP` | R-I4R | **0x00000004** | memory_config | G3/R0 | 只读合成状态（OPT+CTRL_OPT/缺失槽）；1=禁用/缺失 |
| 0x21e3c | `SPARE_BIT_0` | RW-4R | **0x00000001** | spare | G1/RU | 备用 OPT 位；用途 UNKNOWN |
| 0x21e54 | `SPARE_BIT_6` | RW-4R | **0x00000001** | spare | G1/RU | 备用 OPT 位；用途 UNKNOWN |
| 0x21e58 | `SPARE_BIT_7` | RW-4R | **0x00000001** | spare | G1/RU | 备用 OPT 位；用途 UNKNOWN |
| 0x21e70 | `SPARE_BIT_13` | RW-4R | **0x00000001** | spare | G1/RU | 备用 OPT 位；用途 UNKNOWN |
| 0x21e88 | `SPARE_BIT_14` | RW-4R | **0x00000001** | spare | G1/RU | 备用 OPT 位；用途 UNKNOWN |
| 0x21ea0 | `SPARE_BIT_20` | RW-4R | **0x00000001** | spare | G1/RU | 备用 OPT 位；用途 UNKNOWN |

<a id="source-validation"></a>

## 20. 数据来源、校验与限制

| 输入 | SHA-256 | 说明 |
|---|---|---|
| `fuse-catalog.json`（生成中间数据） | `90ea1c22ae0c3efb5e77841e33df61af1e82e8e8cb209c791a6d1ee359250419` | 704 条机器可读目录（未随 PR 提交） |
| `fuse_regs.json`（生成中间数据） | `805fcb4df1dbd33c19e8929415acd4c2b6d27104b5b9c0bdeb4b812c57258eed` | 704 条地址/名/access/`dev_fuse.h` 行号（未随 PR 提交） |
| `dev_fuse.h`（515.50 泄漏树） | `9d554d2da2406b5728dc0f7a8a0aaa1f1e7a494cc149a6c5d723a88775672423` | 位域/枚举/OTP alias/控制位来源 |
| 原始 baseline dump（未脱敏） | `b55fc28e4f6d36c0a58d8aa1bb61a34c9e29f7a541c7c5deecac341f1eb70bb6` | 703 行无表头，逐项与目录核对一致（未随 PR 提交；PR 归档副本已脱敏，SHA-256 见证据 README 文件表） |
| 原始 post4c dump（未脱敏） | `5b04122f64c3ee591a8a0290612ba471d1c6da19baac9eee02f98c67a68dec5f` | 唯一变化 `EN_SW_OVERRIDE 0→1`（未随 PR 提交；PR 归档副本已脱敏） |

**校验/限制**：

- 704 条地址唯一、按地址升序 `0x21000..0x21f54`；520 base = 512 标量 + 8 数组；192 数组槽。
- `fuse-dump-baseline.txt` 实际 703 行、无表头；703/703 的 name/acc/value 与目录逐项一致；缺的唯一项是 `NV_FUSE_FUSEWDATA 0x2100c`（`-W-4R` write-only）。
- 基线非零 215 条；post4c 唯一变化 `NV_FUSE_EN_SW_OVERRIDE 0x21040: 0x0 → 0x1`。
- `security_sensitive` 是宽泛标记（176 条），**不是风险等级**；本表 `R*` 为编辑建议，按类别/名称/只读性标注，不等于硬件安全证明。
- 515 引用计数来自离线临时抽取（515.50 `stage_rel` 文本引用；含少量非代码文件，仅作静态线索，不代表全部消费者）；580 计数来自 `.text` 32-bit 立即数启发式扫描，已过滤明显非 `_nv*rm` 噪声，**不是消费者证明**。515/580 版本差不代表硬件不存在该功能。
- 位域 flags/枚举原样来自 `dev_fuse.h`；`values` 仅有 `INIT:0` 的字段不表示真实取值只有 0。ADC CAL 8 条无 per-field flags/enum（数据与子域重叠），仅列字段名与位域。
- 已知勘误已在本表修正：`OPT_DP_SPEED_SELECT` 为 FP64 Double Precision（不是 DisplayPort）；`OPT_SECURE_*` 不笼统写 baseline 1；KEY 组 20 条 `0xbadf5108` + SPEEDO/IDDQ 5 条 `0xbadf510c` 共 25 条 poison；PLM 极性 1=允许。
- 本表不覆盖：块外寄存器（FECS `0x409650–5c`、`PTOP_DEBUG_1 0x22400`、`PGC6_SCI_STRAP* 0x10ebb0/b4/b8`、`XVE_CYA_3 cfg 0x708` 等），见 `pascal-gp104-fuse-reference.md`。
- 上表 baseline/post4c dump 的 SHA-256 是原始未脱敏文件（未随 PR 提交）；本 PR 的 `docs/evidence/gp104-1b81/fuse-dump-{baseline,post4c}.txt` 将 `OPT_PRIV_SFK_*`/`OPT_PRIV_PDI_*` 共 6 行值替换为 `REDACTED`，因此 SHA-256 不同（见 `docs/evidence/gp104-1b81/README.md` 文件表），其余行逐字节相同。

