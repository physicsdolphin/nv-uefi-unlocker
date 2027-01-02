# 门清单与砸烂边界——横向扩展盘点（2026-11-21）

> 动机：falcgen（[falcon-booter-payload-gen](../tools/falcgen/)）把"写链 → payload"做成了第一性
> 原理工具（G0–G3 金标逐字节复现 + TU116 首例），写链是 payload 唯一的政策输入——于是
> "砸哪扇门"可以参数化。本文回答三个问题：**除了 SS0/SS1 还有哪些门值得砸**、**砸烂的
> 边界在哪里**、**一包载荷物理上能砸几扇门**。判据纪律不变：读回是唯一判据；改常量不
> 构成已验证移植。
>
> 关联：[chain-walkthrough](chain-walkthrough.md)（事务逐步）、
> [first-principles-payload-generator](development/first-principles-payload-generator.md)（生成器底稿）、
> [cmp-gen2-sm-unlock-assessment](research/cmp-gen2-sm-unlock-assessment.md)（Gen2/SM/BAR1 评估）、
> [blackwell-gb20x-status](blackwell-gb20x-status.md)（50 系为何关闭）、
> [open-questions](open-questions.md)、[cold-values](cold-values.md)。

## 0. 结论速览

| 门 | 层级 | 家族 | 收益 | 状态 |
|---|---|---|---|---|
| SS0/SS1 SM 速率 | 配置层 | tu10x/tu11x/ga102/ad102 | FP16/BF16/TF32 1.5–2.6× 实测 | **在树**（四族预设已进 falcgen `--gate ss`，钉 SHA 自测） |
| Quadro hardware graphics (`0x823808`; Turing `0x409654`) | Config layer (reuses `FEAT_OVR_PLM` `0x823804` / Turing `0x409650`, host write, 0 payload budget) | ga10x (verified) / tu10x (host write + OpenGL A/B verified; EFI arm in tree) / ad10x (untested on silicon) | OpenGL `GL_LINE_SMOOTH` 27.95× / `GL_LIGHT_MODEL_TWO_SIDE` 25.68× / combined wireframe 30.50× (GA102 consumer driver `621.47`, same-boot A/B); Turing RTX 2070 A/B 26–36× (`0x409660: 0x2f3->0x3c0`, [evidence](evidence/tu106-1f07/quadro-409654-20261229/README.md)) | **Default-on arm in tree since rc6** (reverse gate: `quadro = false` / `\tx-no-quadro.txt` opts out; legacy `\tx-quadro.txt` explicit-on alias; GA102 `10de:2208` verified `0x823814: 0x233->0x300` survives FLR; Turing verified `0x409660: 0x2f3->0x3c0` with no-FLR pre-handoff readback; master-disable guard `0x8203f0` GA/Ada vs `0x213f0` Turing; 16-series standard TU11x flow skips — FEAT_PLM not opened and no `0x21xxx` fuse-shadow-row equivalent; other SKUs untested; #169/#373) |
| AD102 BAR1 size（2^n） | 配置层 | ad102 | BAR1 上限 24/48G → 64G（vLLM TP8 实证） | 构造已并入 falcgen `--gate bar1`（64G=实证档；其余 2^n 档 UNPROVEN）；**实机仍欠 2684 卡验证（M5 门）** |
| CMP PCIe Gen2 | 配置层 | Turing CMP（50HX 实证） | 链路 Gen1→Gen2 2× | 研究档：Turing 帧预算 2 写封顶，第三写（XP3G）进不去——突破=pivot 重排（数周级） |
| Turing BAR1 (ReBAR) | strap 层 | tu10x/tu11x | BAR1 至 64GiB | **已交付（2026-11-24 TU106 实机全链）**：loader `\tx-rebar.txt`（claim+SBR 窗口内 XVE 镜像写 0x610 advertise+0xBC0 select，NV_30_DXE 模板）→ Windows 仲裁器按 advertisement 取最大可容纳档（TU106 8GB 卡实测拿到 idx15=32G，#211 GA102 同形终态）——PSTRAPS DXE 路线之外的第二载具，免 BIOS 改、每次引导重放；发布公告 [D#293](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/293)。**平台窗口预检（2026-12-10，Stage A）**：claim/SBR 之前只读解析父桥 64-bit prefetch 窗口 + `_CRS` 提示 + 占用，`reswin` 计划器按广告需求窗给出可放置档（预检固定只读；旧 `rebar_fit` 已移除）；拒绝码/算法见 [platform-window-preflight.md](platform-window-preflight.md)；in-OS 镜像：`ssdiag` 默认输出的 PLATFORM-* 块 |
| XP3G 域 | 配置层 | GA102 拒写 / TU102 可开 | 未定 | 采样登记（OQ#12） |
| TPC/L2 影子复活 | 熔丝层 | 全族（TU106 CMP 40HX 例外） | — | GA100/AD102 等关闭：eff=熔丝\|软件，软件只能**加**禁用（aajax L2 复活实验失败）；**TU106 CMP 40HX** 2026-12-24 上游实机 +2 SM/TPC 34→36（FLOORSWEEP 门 + EN_SW_OVERRIDE；Cyridd/cmpunlocker）；本仓 deferred、未实现 |
| SM 数量 | 熔丝层（TU106 CMP 40HX 为易失 fuse-shadow 例外） | 全族；TU106 CMP 40HX 单列 | TU106 CMP: 34→36 SM（2304 CUDA） | GA100 PR #55/AD102 等关闭（无公开验证/旧反证）；**TU106 CMP 40HX** 2026-12-24 上游实机 36/36 SM + CUDA FMA 验证（Cyridd/cmpunlocker）；本仓 deferred、未实现 |
| PCIe Gen3/4 | 熔丝层+DevInit 抑制+RM 重推导 | 全族（TU106 CMP 40HX 例外） | TU106 CMP: Gen3 x16 | 其余族关闭（四重独立墙，每重有实测）；**TU106 CMP 40HX** 上游 2026-12-19/24 实机 Gen3 x16（volatile fuse-shadow：3 门基础，4 门扩展含 FLOORSWEEP）；本仓仅离线最小 Gen3 阶段实现，待 1f0b 实机门控验证（[cmp-fuse-shadow](cmp-fuse-shadow.md)） |
| Blackwell GB20x | PL3-only 门 `0xfffffb8f` | GB20x | — | 关闭：引导链**无 SEC2 段**，载具不存在 |
| 专业卡模板 | FEAT_OVR_PLM 写使能 nibble [7:4]=0 | pro AD102（#237） | — | 结构性关闭：载荷写不能 latch；等第二张 pro 卡对照 |
| Pascal（10 系） | FWSEC=V1 描述符；无 FEAT selector 记载 | GP1x | 未定 | 未来研究行（见 §5） |

## 1. 复盘：攻击原理精确版与载荷物理约束

### 1.1 原理（一句话精确版）

**验签从未被骗。** booter 镜像永远是原厂签名的 stock image——RSA/hash 照过；
`booter_patch_v67()` 只是把 0xFA00 的 V67 镜像盖进 patch 槽。真正的洞在签名**搬运**
这一步：签名段拷贝进 SEC2 DMEM 的**长度**取自 WprMeta+0x50，主机可控且无上界。
主机把"签名长度"报成 0xFA00，booter 就把 64000 字节（真签名只占很小一段，其余全是
我们的 fill 字+帧链）原样 DMA 进自己的 DMEM 栈区 → 溢出。V67 段全程**不被验**——
它是数据不是代码；哈佛架构 IMEM 不可写，它也永远不可能变成代码，执行的始终是
booter 自己的指令（ROP 只是重排调用序）。

**canary 均匀性攻法**（用户常表述为"执行段末端检验位和检验源被覆写成相同 pattern"
——正确）：stack protector 的全局参考字（GA102 @ DMEM 0x6140 / AD102 @ 0x5F50）与
所有保存槽都在同一次溢出的可及范围内，用同一常量覆盖两处 → 每个尾声的 V==V 校验
必然通过。论文 *A Canary in the Crypto Mine*（DOI 10.5281/zenodo.20916112）把这从
经验规律升格为机制解释："secrecy and entropy are irrelevant"——参考字不需要猜，
它和被覆写的槽位在同一块可写 DMEM 里。

配套纪律：FLR 前**签名复原**（绝不让 V67 留给后续原厂引导）+ 读回三证
（marker/HALT/PLM；GA10x 为 PLM-flip，Turing 为 PLM-flip+relock 尾）。

### 1.2 载荷物理约束

- **尺寸钉死在 0xFA00 = 64000 字节**（四族一律；代码常量 `PAYLOAD_SIZE`，#246 实物
  64000B 证实）。溢出 DMA 的目的基是 booter 代码行为、**固定不可控**（我们唯一的
  自由度就是长度），终点必须精确落在 SEC2 DMEM 顶 0x10000——帧链住在顶部
  0xFF38–0xFFFC。短于 ~0xF938 够不着帧区；长于 0xFA00 越过 DMEM 顶（行为未验证）。
  **更大尺寸买不到任何东西**——可写窗口被 64 KiB DMEM 钉死。
- **写数上限 = 帧预算（逐 die）**，现已是 falcgen 的机械校验（`write_budget`，
  超限硬拒并打印全表）：

  | 族 | 上限 | 依据 |
  |---|---|---|
  | tu102 / tu11x | **2 写** | 链帧区 (0xFF80−0xFF50)/0x18 = 2 帧；第三帧必与 mutex 尾块碰撞（cmp-gen2 §1 的碰撞算术） |
  | ga102 | **1 写** | 19 词 put-list 模板容量 |
  | ad102 | **4 写** | 25 词 put-list 模板容量（bar1-64g 现役即 4 写）；固定六写文法预设（`--gate ss`/`six`）走专用 `synth_six_ad102` 路径豁免此原始链上限 |

  **这些是走链饱和的物理界，不是模板人为容量**（2026-11-30 复核，synth 几何 +
  interp 实证活帧链）：sp 线性 ret-chain 从活帧到 park 的每个槽位都已被占用或
  有必需角色（canary/mutex/marker/返回址），fill 词落进走链 = 自循环挂死。逐族
  判定：① Turing n 条写恰需 n 个 0x18 链帧槽（n−1 操作数帧 + 1 exit 帧），窗口
  恰容 2；② GA102 写块 4 槽（v/g/a/g @FF48/FF50/FF60/FF68），到级联（FF74 起）
  之间只有 pop-through 数据槽、没有新 gadget 槽可插——插入第二条写需要改变 sp
  前进量的新 gadget；③ AD102 走链 FF48..FFFC 46 槽饱和，块间空隙各仅 2 槽且同为
  pop-through，5 槽写块无处安放。
  **升级路径全部是 gadget 形状问题，scan 一次定谳**（扫描器 mid-entry 全覆盖 +
  `MmioWrite` tag 已具备）：更紧帧形写 gadget（Turing 0x18→0x10 → 3 写、→0xC →
  4 写）；写+teardown 复合 gadget（exit 帧双用 → Turing 3 写）；单 gadget
  pop-pop-write（GA102 的 3 槽数据 run 恰容 3 词块 → 2 写）。现役四 gadget 族
  （0x10B9/0x7C43、0xD44/0x1FCE、0x21B2/0x33FC/0x256F/0x7A02）即 TU102 明文普查
  结果。

  **穷举普查已跑（2026-11-30，五 die 明文 × 全字节偏移 mid-entry，`scan --dump`
  全路径落盘，25–27k 候选/die）**：判据=「pop/帧操作数来源 → 寄存器间址 I/O 写
  → pop-return」的帧 gadget 契约。**可见面上零命中**——五 die 共 1546 个
  MmioWrite 现场写候选（AD102 418 / GA102 296 / TU102 253 / TU116 284 /
  GA100 299），其中 ret 终结的 109 个全部在 AD102，且无一从栈帧取操作数
  （prov 全空=可见路径无 `ld D[$sp+..]`/mpop 族）；**pop 族与可见 I/O 写共现
  = 0**。最干净的 ret 叶子 = AD102 `0x1192: iowrs I[$r9] $r15; ret`（2 条），
  但 census 无任何调用者向其馈送寄存器——用它组链需要额外的 pop→reg 装载
  gadget，复合成本 ≈ 现役 6 词块，无净赢。TU102/TU116/GA102/GA100 的 I/O 写
  全部藏在 lcall/lbra 之后（ret 终结写叶子 = 0），Turing 0x18 帧契约与 GA
  单写模板在可见面上无替代。**残余盲区已闭合（2026-11-30 `falcgen composite`）**：
  按 interp 精确调用 ABI（lcall push / ret pop / mpopaddret imm+帧槽直读）
  跟随调用、逐偏移核算净帧成本——五 die **变量操作数写复合 = 0**；唯一
  ret-frame 命中 = AD102 服务邮箱门铃族（cost=8，固定立即数
  0xd400/0x100000/0x80000，27 个为同一序列 mid-entry 重叠解码），无法携带
  解锁写。真实写 gadget 全部 **canary 守护**（0x6140/0x5f50 比对）——静态
  路径在墙前终止，墙后只有 interp 动态执行可判（payload 均匀 canary 让比对
  通过，即 stock 链的用法）。预算结论维持 **TU 2 / GA102 1 / AD102 4**（原始自定义链；固定预设 `--gate ss`/`six` 走专用六写文法豁免）；
  提升只剩 pivot 重排与 FLR 间隔多发两条研究档。明文再生 + census 方法：
  解密明文由 pinned 610.43.03 bindata + 公开 debug key（钥匙链 §2/§7 公式，
  KAT 双对自验）离线再生，全流程零实机接触。

- **主机侧补写不占预算**：FEAT PLM 开后的 SS0/SS1 写、XP3G 开后的 7 项策略写都由
  主机/EFI 完成——"一包载荷砸门数"与"端到端解锁门数"是两个口径。
- **突破路径两条**：
  1. **pivot 重排**：~~实机证伪关闭~~ → **判决反转：实机验证开启（2026-11-30，6 发，[pivot-research.md](pivot-research.md) §5 + evidence/tu106-1f07/pivot-attempts/）**：
     attempt5（CMP50 stockflow 架构逐字复刻，byte 0c65b775）**UNLOCK**——
     pivot（pop-7 载 r6=0xC100 → mid-entry 0x64EC mov \$sp \$r6）+ 次级栈
     0xC100 全链实机成立，容量 **328 写/包**（0x30 步距，`PIVOT_MAX_WRITES=328`，
     stock 2 写的 164 倍；旧 ~360 写为早期 0x2C 估算；replay 实证 150 写，
     硅上 depth-328 完成）。
     三发失败的真根因 = **0xC000 硬件栈下溢边界**（CMP50 注记）：落点
     0xBE8C/0xBEA4 违界 → 硬件陷阱；~~"mid-entry 不迁移"~~撤销（0x64EC
     本身 mid-entry 实机执行正确）；~~"canonical 边界约束"~~降级为相关性。
     mpopaddret 大 imm 单 gadget 路径：census 候选落点全在界下 → 该子类
     关闭；双 gadget 组合（CMP50）为实证路径。relock 尾 = 驱动接受度解。
     `synth_pivot()` / `falcgen synth --family tu102 --gate pivot`（不带 `--writes` 即此金标）已入库（金标 SHA `0c65b775…`；旧 `--gate cmp50` 名已不存在）。
  2. **FLR 间隔多发**：门开在 AON 岛、FLR 打不回去（OQ#13 实测），FLR 又清 WPR2/
     复位冷态（bar1 报告）——原理上"一发一扇门、FLR、再发"可绕开单包预算。但
     **AD102 双发第二发超时有实测反例**（bar1 报告："早期重复 Booter 方案在第二次
     调用超时"），最可能死因=第一发最小链 park 自循环不释放 ACR mutex（全 parity
     尾帧的 mutex 级联就是为干净收尾存在的）；且 loader 的 WPR2/plm 冷态守卫会把
     第二发判 EBUSY/EALREADY（守卫语义需分级改造）。若未来立项，验收=每发读回
     三证 + 第二发起全 parity 干净收尾 + FLR 后逐门存活读回。

## 2. 门清单（全量展开）

### 2.1 SS0/SS1 SM 速率门（在树）

- 寄存器：Turing FEAT 块在 **0x4096xx**（PLM=0x409650/SS0=0x409664/READOUT=0x409668/
  SS1=0x40966c，cmp50hx 定址；OQ#1 的答案改写）；GA10x/Ada 在 **0x8238xx**
  （FEAT_OVR_PLM=0x823804/SS0=0x82381c/SS1=0x823820/READOUT_1=0x823818）。
- 写链：tu10x/tu11x = FEAT PLM 开 + WPR2_HI=0（2 写）；ga102 = FEAT PLM 单写+
  主机写 SS（1 写）；ad102 = 默认 6 写 FEAT_PLM/XVE_PLM/RECONFIG_PLM/FEAT_PLM_0/XVE_D4_PLM/XVE_D0_PLM 链（历史 WPR_CFG 0xfffff0ff → FBPA → WPR → FEAT 四写链由 `synth_ad102` 保留）。
- 收益：FP16/BF16/TF32 出厂半速 → 2×；逐卡实测见[兼容性矩阵](compatibility.md)与
  [theoretical-uplift](theoretical-uplift.md)。
- 判据：GA10x = wait-PLM flip；Ada = marker/HALT/读回三件套；Turing = PLM-flip+
  SS 读回（**relock 尾见 §3.7**）。

### 2.1b Ampere/Ada 默认六写门的 Turing 对照（2027-01-02 调查，只读）

目标：为 Ampere/Ada 默认六写（FEAT_PLM `0x823804` / XVE_PLM `0x88ff4` /
RECONFIG_PLM `0x8200d8` / FEAT_PLM_0 `0x823800` / XVE_D4_PLM `0x88fec` / XVE_D0_PLM `0x88fe8`）找 Turing 的对应门。结论：
Turing **没有** `0x8238xx` FEAT 簇、**没有** `0x88ff4` XVE_PLM、也**没有**
`0x820xxx` RECONF/OVR 平面；对应功能分散在 Turing 自己的三组地址：

- **FEAT / ECC**：Turing FECS FEATURE 块在 `0x4096xx`，单一 PLM
  `0x409650`（`FEATURE_OVERRIDE_ECC 0x409658`、`FEATURE_READOUT 0x409660`
  bit16 ECC_DRAM、SS0 `0x409664`、READOUT_1 `0x409668`、SS1 `0x40966c`；
  Quadro 覆写 `0x409654` 共用此门）。没有独立 ECC PLM/FEAT_PLM_0；开
  `0x409650` 同时覆盖 FEAT/ECC/Quadro。TU106 上 `0x823800..0x82382f` 冷态
  全 `0xbadf5040` 的一手负控见 [community-reports](community-reports.md) #123。
- **XVE**：`0x88ff4` 在 TU106/TU102 读回 `0xbadf5040`（不存在）；Turing
  XVE 门是 `XVE_B_PLM 0x88ab4`（stock `0xffffff8f`，TU11x 标准金标与
  TU10x all-gates 均开）。Ampere/Ada 的 XVE_D0/D4/D8/C
  `0x88fe8/8fec/8ff0/8ff8` 在 Turing 同样 `0xbadf5040`；Turing ReBAR 走
  `0x88610/0x88bc0` 或 config 路线，不需要 `0x88ff4`。
- **RECONF / 熔丝影子**：Turing 无 RECONF/OVR 平面（[ssdiag README](../tools/ssdiag/README.md)）；
  Ampere/Ada 的 `0x820xxx` 熔丝/PML 带在 Turing 落在 `0x021xxx` 带
  （`0x8200d8 − 0x7ff000 = 0x0210d8` 恰在实测 PLM 带内）。Turing 等效功能门是
  `FLOORSWEEP_PLM 0x0210dc` 与 `DEBUGCTRL_PLM 0x0210e0`（GPC/TPC 影子
  OPT `0x021760+4g`、CTRL `0x021838+4g`、STATUS `0x021c38+4g`）。`0x0210d8`
  是带内一个未命名 PLM（stock `0xffffff8f`，probe v3 已可开），但角色未证；
  带内其余 PLM 见 [cmp-fuse-shadow §14.6](cmp-fuse-shadow.md)。
- **可操作门集**：Turing 侧对应 `0x409650`（FEAT/ECC/Quadro）、`0x88ab4`
  （XVE_B）、`0x210dc`/`0x210e0`（FLOORSWEEP/DEBUGCTRL）；不存在与
  `0x823800`/`0x88ff4`/`0x8200d8` 一一对应的地址，`0x210d8` 角色待实机
  功能读回验证。以上为寄存器图、既有读回记录与参考仓交叉核对，未做 Turing
  ECC 新写操作。

### 2.2 AD102 BAR1 size 门（2^n，构造已工具化）

- 寄存器与构造（[gpu-unlock-bar1](https://github.com/84634E1A607A/gpu-unlock-4090-48g-64g-bar1) 的 `docs/bar1-64g-report.md`
  八卡实证；PR #95 分支落地）：CYA 0x88724=0x30、CFG 0x88dcc=0x8000000a、
  XVE PLM 0x88ff4=0xffffffff、FEAT 0x823804=0xffffffff；marker 0x67b00004；
  **SEC2 必须直写 CYA/CFG**（主机写即使开 PLM 也被拒，八卡实测）。
- **尺寸编码是 2^n 表**（`64MiB<<i`），三点交叉验证：TU106 stock CFG 0x02=256MiB
  （i=2）、AD102 stock CFG 0x9=32GiB（i=9，bar1 报告 FLR "restore to 32 GiB"）、
  64GiB=0xa（i=10）。CYA 两点拟合 `(index-4)<<3`（0x28@32G、0x30@64G）。
  **只有 64G 是实证档**；32G/128G 等按同一规则可构造，产 manifest 标 UNPROVEN。
  48G 不是 2^n，不在表内。
- falcgen `--gate bar1 --bar1-size 64` 产物 = cf3566d0（八卡工件 SHA）逐字节复现
  （tests/goldens.rs 钉死）；128G 产 UNPROVEN 构造。
- 平台侧配套（桥窗口分配/放置）已在仓内：`reswin` planner（根 workspace 成员，
  `loader/src/platform.rs` 的 Stage A 只读预检；同一规划器被 loader 与 ssdiag
  默认输出的 PLATFORM-* 块复用）；拒绝码/算法见 [platform-window-preflight.md](platform-window-preflight.md)。

### 2.3 CMP PCIe Gen2 门（研究档）

- 机制已完整实证（Turing 侧，cmp50hx patch 04 + [cmp-gen2 §1](research/cmp-gen2-sm-unlock-assessment.md)）：
  载荷内开 **XP3G PLM 0x8e1b0** ← 0xffffffff，主机侧 7 项策略写
  （0x8841c/0x8e120/0x8e110/0x88610/0x8c2c0/0x8c040/0x8c1c0）+ LTSSM kick 0x8872c←6 +
  配置空间 LNKCTL2 TLS=Gen2；**LnkSta 才是判据**（LnkCap 会说谎）。
  **2026-12-09 新证据（xrip/cmp50hx-unlock#78，CMP 50HX Windows/B760/621.47，BYOVD）**：
  XP3G_PLM0 在 user-mode 始终 `0xffffff8f`（150 s / 107,852 次 1 ms 轮询 + 驱动重启后
  55,186 次，0 个 open 窗口；唯一 all-ones 是 PnP teardown 时 BAR0 未映射，BOOT_0 也
  全 F），且未写 XP3G_VAL0/OVR0；实测生效序列 = pnputil **D3→D0**（清 `PL_LINK_RATE`
  bit20/bit16 latch、重新武装 one-shot）→ 5 项 policy（0x8841c/0x88610/0x8c2c0/
  0x8c040/0x8c1c0）+ 两端 TLS=2/retrain → kick **0x8872c=6**（capability adoption：
  LnkCap 0x453d01→0x453d02、LnkCap2 2→6）→ TLS=2+retrain → Gen2 x16，3/3 复现。
  **修正旧论断**：①“载荷内先开 XP3G 门”只对 XP3G VAL/OVR 写成立，50HX 的 policy+kick
  路线不需要门开（XP3G PLM 保护寄存器 host 直写仍全拒——边界 9；policy 寄存器本身 host
  可写）；②“slot0=矿卡 50HX 抬限 override”工作假设降权（该轮未用 slot0）；③ kick 必须在
  D3 重初始化之后发，无 D3 先 kick 会烧掉本上电周期 one-shot（写清 latch 位无效，须断电
  重来）；④ `PLM0==0xffffffff` 判 OPEN 必须同时校验 `PMC_BOOT_0` 有效（ssdiag 已加守卫）。
- 收益：矿卡 Gen1→Gen2 2× 链路带宽（P104-100 先例 p104-gen2-unlock 同理 2×；
  该先例走 PCI 配置空间+PL 内部寄存器运行期写——**正交车道**，不经 PLM）。
- 卡点：Turing 帧预算 2 写封顶，XP3G 第三写进不去——**falcgen 的预算校验把这条
  边界变成了机械拒绝**（`--family tu102 --writes 0x8e1b0=…,0x409650=…,0x1fa828=…`
  → exit 2）。落地路径=pivot 重排（§1.2）或 stockflow 载荷审计。
- 门控纪律：仅矿卡设备 ID（30/40/50HX=1exx/21xx、90HX=22xx），永不按"任意 Gen1
  钳制卡"放宽。
- **TU106 consumer 机制探针（2026-11-24 三轮，已收口）**：XP3G PLM0 原生 OPEN 的
  台架上，主机侧 9 写（50HX patch04 移植）全粘含 **config 镜像写穿透**（0x880a8←
  TLS=Gen2，config space 读回跨轮持有）但速率不动（同读数 TLS=Gen2+LnkSta=Gen3
  共存；Gen1/Gen2 观测=空闲 PM，P5/P8 节能，同轮 config Gen1→MMIO Gen3 动态可证）。
  **第三轮翻案**：补 OVR3(0x8e11c)←4 + VAL3(0x8e12c)←**0x16480000**（=本卡
  PCIE_MAGIC_D/XP3G_STATUS3 值，非 A100 的 0x200000——"VAL3=MAGIC_D 值"模式逐
  die 映射）+ kick → **链路上限被钳到 Gen2**。"无压低机制/no gen3 override
  register"（170HX #978 谱系）**不迁移到 Turing consumer**：slot3 就是活体 gen3
  天花板旋钮。工作假设（待更多 die 验证；2026-12-09 降权）：slot0=Gen2 侧 override
  （#78 的 50HX 未写 slot0 即经 policy+kick 抬限成功，slot0 作用待重评）、slot3=Gen3
  侧 override（consumer 压限用它，TU106 实证）。可逆性（OVR3←0+kick 是否回 Gen3）与跨重启持久性
  待测。evidence：docs/evidence/tu106-gen2-policy-probe/（三轮全录）。原生开归因
  （本卡冷态纯读）与 40HX 对照仍待 Phase 0。
  **轮四（同日）**：可逆性负结果——OVR3←0+kick 不回 Gen3，禁用-启用设备也不行
  （MMIO config 寄存器无复位不洗）；config 头行 **LnkCap max Gen2 +
  LnkCap2 [Gen1,Gen2]**=旋钮把 Gen3 从**能力向量**里摘除，作用层深于 TLS/MaxRate
  ——同时解释轮一九写为何不动链路（那些写不治理，能力广告才是治理层）。
  OVR3←0 只关使能，VAL3（0x16480000）与轮一全组仍脏。全量回退清单（首轮 dump
  原值）：`0x8841c←0x20b40500 / 0x8e110←0 / 0x88610←0x1001 / 0x8c040←0x80045800 /
  0x8c1c0←0x130036 / 0x880a8←0x1f0003 / 0x8e12c←0 / 0x8e11c←0 / 0x8872c←0`；
  仍 Gen2 → 温重启（devinit/固件启动期改写=保证恢复路径）。
  **轮五（同日 S4 休眠轮）**：rail-off 后 Gen3 能力向量全恢复（旋钮=power-cycle-
  volatile，无持久损害）；XP3G 策略寄存器全组回原值；残余=驱动从休眠镜像重放
  链路策略（LINK_CONFIG_0 [19:18]=2、LnkSta 暂挂 Gen2），禁用-启用自愈。
  **Phase 0 同轮收口**：本 boot payload 只写 FEAT——XP3G PLM0 与 FUSECTRL/FUSEOPT
  PLM 在 rail-off 后仍 0xffffffff = **TU106 consumer 原生开**（scan 副作用假设
  作废）。TU11x 对照待社区探针（ssdiag gen2 face 已印 XP3G_PLM0，一行读数即可
  扩格）。**轮五b 负控→轮六/七二分到底**：slot3 单打不钳，但经逐级消减，**终极
  配方 = 3 态写 + 驱动重初始化**：`0x88610←0x1（VSEC_HIERARCHY 清 bit12=武装位）+
  0x8e12c←0x16480000（VAL3=本卡 PCIE_MAGIC_D 值，逐 die 映射）+ 0x8e11c←4
  （slot3 使能）`，然后 `nvoc-cli restart-display-driver`（驱动重 init 重读能力
  向量；设备管理器禁用-启用同效；硬件层 idle 重协商与带内 kick 不算触发）；回
  3.0 = 三项回原值（0x88610←0x1001 等）+ 同触发。原 50HX 十二写链 consumer 化
  压缩到 3 写。九写中的 TLS/PRIV_MISC_1/MAX_RATE/PL_LINK_RATE/OVR0/VAL0/CYA_0
  与 kick 全部退役；power-cycle-volatile。**双向边界（轮八）**：旋钮只降不升——
  Gen1 锁在已知字段不可达（MAX_RATE=00 无效，GEN1 需未知的 VAL 编码，搁置）；
  Gen4 广告不可抬（LnkCap/LnkCap2 PRI 镜像写拒=capability 广告 host 只读，
  MAX_RATE=11b 顶在 Gen3 硅顶）。evidence：docs/evidence/tu106-gen2-
  policy-probe/（八轮全录）。

### 2.3b TU106 CMP 40HX 最小 Gen3 fuse-shadow（2026-12-25 入树；上游实机证据；本仓待 1f0b）

- 机制：CMP 40HX（`10de:1f0b`）三条 Gen3 禁用 fuse-shadow（`0x021250`
  `OPT_DISABLE_GEN3_SPEED`、`0x02157c` `OPT_PCIE_BOOT_GEN23_DISABLE`、`0x021580`
  `OPT_PCIE_BOOT_GEN3_DISABLE`）stock 读 `1`，受 `DISABLE_SW_OVERRIDE` 锁存；
  `DEBUGCTRL`（`0x021060`）bit 5（`0x20`）触发 fuse Row 0/1 以零重感应清锁存，
  `EN_SW_OVERRIDE`（`0x021040`）=1 使软件影子覆盖生效。宿主阶段先快照 960 个
  影子（`0x021100..0x021ffc`），在 `EN_SW_OVERRIDE=1` 下恢复非屏蔽影子（跳过
  `0xbadf*`/`0xffffffff`），只清上述三条禁用影子；安全影子读回要求
  `PRIV_SEC_EN 0x021434=1`、`GSP_DEBUG_DIS 0x02174c=1`、SEC2/GSP
  `SCP_CTL_STAT` bit20 `DEBUG_MODE=0`，且 `FUSE_WDATA 0x02100c` 始终为 0
  （永不写 WDATA、不发 `CMD_WRITE`）。
- 门集合（最小 3 门）：`DEBUGCTRL_PLM 0x000210e0`、`XVE_B_PLM 0x00088ab4`、
  `XP3G_PLM0 0x0008e1b0` ← `0xffffffff`（falcgen 载荷开；**host 不关门**，
  FEAT_PLM 与三扇 Gen3 门全部保持 open 交棒）。**本 cut 不开 `FLOORSWEEP_PLM 0x000210dc`**，也不做
  TPC/+2 SM、RT/TTU、SM_SPEED_SELECT、DEVID swap。
- 宿主侧：Booter 原生完成/selector 校验后、原厂签名复原与交棒前执行。六写载荷
  只开 `FEAT_PLM` 供宿主 selector 阶段写 SS0/SS1；既有 selector 阶段写完后，
  宿主不写回 `FEAT_PLM`（keep-open 交棒，open `0xffffffff` 读回判据），再进入 fuse-shadow 阶段。Gen3 策略写
  `0x088610=(hier&~(1<<12))|1`、`0x08841c=0x60b4ad00`、`0x08e120=0`、
  `0x08e110=1`、`0x08c2c0=cya&~((1<<2)|(1<<3))`、`0x08c040=(cfg&~0xc0000)|0xc0000`、
  `0x08c1c0=(pl&~0x60000)|0x60000`，+200 us；然后两端 PCIe cap
  `LnkCtl2.TLS=3`（`cap+0x30`，GPU 端点 + 上游端口；端口要求 LnkCap max>=3 且
  LnkCap2 bit3 置位，否则跳过）。读回判据：WDATA=0 / EN_SW=1 / 三禁用=0 /
  PRIV_SEC_EN=1 / GSP_DEBUG_DIS=1 / SCP_DEBUG_MODE=0 / XVE LCAP 0x088084
  low4>=3 & LCAP2 0x0880a4 bit3!=0 / native FULL（SS0=0x88888888、SS1=8、
  WPR2_HI=0、WPR2_LO=0x1ffffe00、SEC2 CPU halt、mbox0=0、
  FEAT_PLM=0xffffffff、GSP CPU halt）。宿主阶段对四扇 PLM 门均**不做关门写**
  （成功/失败均保持 open，keep-open）；失败路径还恢复 `EN_SW_OVERRIDE` 到入口值并复原原厂签名、按普通
  失败退出，不半交棒、不同会话重试。
- 载荷：falcgen `--gate cmp40hx`（别名 `40hx`/`cmp-gen3`）最小六写 TU102 six-stackpivot 全解锁（SS+Gen3）payload（3 门），
  64000B，SHA-256 `237cb5b014412080036bcdddde85d81ee09855bd801a9f1e5840f41e887640fa`，
  FNV-1a32 `0xab0614e5`，fill `0x4A7`。六写 = FEAT_PLM open（0x409650，宿主 selector 阶段写 SS0/SS1）、
  DEBUGCTRL_PLM（0x0210e0）、XVE_B_PLM（0x088ab4）、XP3G_PLM0（0x08e1b0）、
  WPR2_HI=0、WPR2_LO=0x1ffffe00；**无 SS0/SS1、无 FEAT stock close、无
  FLOORSWEEP**。proven six-stackpivot 终端 D27/1CDD/7C43 只做 PRI cleanup +
  mailbox + halt，不触碰 FEAT_PLM 与三扇门（falcgen golden + ignored
  recipes6_probe 六写 replay + sim 链测试验证）。
- 门控：tx.ini `cmp_gen3`（marker `\tx-cmp-gen3.txt`），默认 OFF；键+marker 同设 =
  `INI-REFUSED`；仅 `10de:1f0b`，其他设备（含 consumer TU106 `1f06`/`1f07`/
  `2189`）零写拒绝；armed 需 tx 构建 + `\v67-cmp40hx-gen3.bin` 长度/SHA pin，缺失/
  不符/不可读零写拒绝。未 armed 时 `plan=Off`，既有 payload 选择、FEAT 期望与
  路径不变。
- 上游证据：Cyridd/cmpunlocker HEAD `5ab796e`（MIT）
  `windows/efi-rust/core/src/gen3.rs` + `docs/research/PCIE_GEN3_CMP40HX_RESEARCH.md`
  （2026-12-19 Gen3 x16；2026-12-24 扩展 4 门：FLOORSWEEP +2 SM/TPC、RT/TTU、
  speed-select、可选 DEVID swap；16 份 dump 中 14 份 `GPC0.TPC0` 为 binning，
  34→36 SM/2304 CUDA，CUDA FMA 36/36，VBIOS `90.06.67.00.06`，Linux 620.70.06 /
  Windows 621.01）。
- 本仓状态：**仅离线实现**（`loader/src/cmp_fuse_core.rs` + `cmp_fuse_host.rs`，
  16 个 host/mock 测试全绿）；**未接触真机**；自产 `237cb5b0…` 载荷与宿主阶段
  待门控 10de:1f0b 硅片验证。**明确 deferred**：FLOORSWEEP_PLM/+2 SM/TPC、RT/TTU、
  SM_SPEED_SELECT、DEVID swap、驱动侧策略、Linux preboot。设计/裁决/风险见
  [cmp-fuse-shadow](cmp-fuse-shadow.md)。

### 2.4 Turing BAR1 ReBAR（strap 层，不需要载荷）

PSTRAPS SET0[15:14]+SET1[22:20]（BAR0+0x101000/0x10100c，和值编码 0=64MiB…10=64GiB）
在平台 DXE PCIe 枚举期写（NvStrapsReBar 实证，OQ#11）——**与 SEC2 载荷正交**，载具是
主板 UEFI 镜像内 DXE 驱动。app 期改 straps 需自重配 PCI 窗口，若做须单独立项。
**in-OS 分叉（2026-11-24 TU106 台架，两轮）**：PSTRAPS 主机直写**粘住**且经设备
管理器禁用-启用循环保留——载具问题重开。轮二实测：SET1（part2=7+bit31）全粘，
**SET0[15:14]（part1）被硅写掩码**（写入含位、读回无，二次确认）→ **in-OS 可达
BAR1 index 上限=7=8GiB**（16/32/64G 需 part1，host 拿不到；8GB 显存卡 8GiB 恰是
经典 ReBAR 目标）；override_en=1 生效后 **config ReBAR cap 0x15 整个消失**——
straps override 下设备改呈固定尺寸 BAR，可调 BAR 机制被抑制（cap 广告=straps
派生的机制 datum）。现态：BAR1 straps index 7=8GiB + override_en=1（SET0=
0x80400080 含原 bit22、SET1=0x82713000）。**S4 判别完成（同日轮三）**：rail-off
后 straps 全回厂值（override_en=0、index 0）+ ReBAR cap 0x15 回归——reset-reload
模型确认，**in-OS PSTRAPS 写不活过断电，载具革命不成立**：in-OS 写定性=会话内
诊断工具；ReBAR 载具维持 DXE（NvStrapsReBar），in-OS 活窗增长留给 0x610 型
FB override 思路（#211）。轮二的机制 datum（part1 硅掩码→in-OS 上限 8GiB；
override_en 抑制 cap 广告）保持。evidence：docs/evidence/tu106-pstraps-inos-probe/。
注意 §2.2 的尺寸表与这里是同一张 64MiB<<i 表的两个消费方。

**ReBAR 激活矩阵（2027-01-01 分层重构，host/sim 已验证、实机门控未执行）**：

| 代际 | 访问路径 | 激活/能力 | 复位策略 | 状态 |
|---|---|---|---|---|
| Turing TU10x/TU11x | PCIe config `0x610/0xbbc/0xbc0`（`rebar_route = config`，PciIo 扩展配置优先、严格校验 ECAM 回退） | 主机可写 FB override + control；`0xbbc` mask guard + 读回 + base marker 复验，失败恢复 config | **不 SBR、不碰 BAR0 XVE 页**（#558 MSI X299/Z690 SBR 死锁绕行） | `config` 已在 Z170-A + TU106 实机验证（2027-01-02，含 ECAM 回退与 S4 恢复）；默认仍 `xve_pair`；`rebar_route = auto` 在 Turing 先只读探测 `config`→`xve_pair`→`cya_cfg` |
| Ampere GA10x | XVE `0x88610/0x88bc0` 或 CFG `0x88dcc` | `rebar_cap` 写 `XVE_CFG_DCC 0x88dcc`（`XVE_ED0_PLM 0x88ed0` 默认 all-AON payload 已打开），`0x88bbc` 读回；失败恢复读回验证、失败停机 | SBR（XVE 页 reset-gated） | `rebar_cap` + active pair 自动延后到 POST-FLR cap 扩档后再写 pair（要求 `xve_pair` + `rebar_then_tx`）；GA102 16→256GiB 有历史实测，pair 后置顺序未实机验证 |
| Ada AD10x | 默认 payload 解锁后 XVE pair（`xve_pair` 唯一允许路线） | `FEAT_PLM/XVE_PLM/RECONFIG_PLM` 读回复查 fail-closed；post-pair unlock/PLM 变化返回错误；CYA/CFG 主机写被忽略 | unlock-first + post-FLR SBR + Stage B + pair | `sec2_cfg`（SEC2 payload 写 CYA `0x30`/CFG `0x8000000a`，falcgen `--gate bar1` 64G）仅保留显式 opt-in 占位，本构建零写拒绝；需钉 SHA-256 payload 与硬件门控 |

### 2.5 登记行（证据在库、无落地路径或无收益）

- **XP3G 域**（OQ#12）：cmp90hx 实证 GA102 拒写、TU102 可开；语义未定，采样面已进
  ssdiag（M1 采样扩展清单）。
- **TPC/L2 floorsweep 复活**（OQ#13/#19）：Ada 熔丝控制器 12 个 PLM 实址已定位、
  V67 开的 PLM 过 FLR 存活；GA100 先例（170hx-rir-tool）有 `_CP` 影子易失改写——
  但 aajax 在 AD102 上的 L2 复活实验**失败**：effective disable = 熔丝层|软件掩码，
  软件只能加禁用，**GA100/AD102 等族关闭**。**TU106 CMP 40HX 例外**：上游
  2026-12-24 在 FLOORSWEEP 门下实证 TPC 非缺陷开核 34→36 SM（见 §2.3b）；本仓
  deferred、未实现。
- **SM 数量**：PR #55 "+4 SM" 无公开验证；GA100 专属机制；决定性反证同上。关闭
  （GA100/AD102 等）。**TU106 CMP 40HX 例外**：上游 2026-12-24 实证 34→36 SM
  （2304 CUDA cores，CUDA FMA 36/36）+ 可选 DEVID swap；本仓 deferred、未实现。
- **PCIe Gen3/4**：其余族四重独立墙（无写端口熔丝反射 / RM 每次重训练重推导 /
  签名 DevInit 抑制位 / GSP-RM 策略层），24 条被驳方法目录在 cmp-gen2 §7。关闭。
  **TU106 CMP 40HX 例外**：volatile fuse-shadow 路径上游 2026-12-19/24 实机 Gen3 x16
  （见 §2.3b）；本仓仅离线实现最小 3 门 Gen3 阶段，待 1f0b 硅片验证。
- **Blackwell GB20x**：门全测绘（FEAT_OVR_PLM=0xfffffb8f，PL3-only）但引导链
  FSP→GSP BootROM→FMC→GSP-RM **没有 SEC2 段**，签名 booter 溢出载具不存在；
  debug FMC 与 prod 逐字节同密文、MD5-IV 置换族 16! 全搜负结果。详见
  [blackwell-gb20x-status](blackwell-gb20x-status.md)。等 PL3 执行原语出现前不立项。

## 3. 砸烂边界（判据清单，exe 逐条机械化）

1. **层级尺**（cmp-gen2 §7）：配置层钳制（DevInit 落进可重写寄存器）→ 可破
   （SS 速率 ✓ / Gen2 ✓ / 170HX 显存几何 ✓）；熔丝层配置（无写端口反射 / 签名固件 /
   RM 运行期重推导）→ 不可破（SM 数量 ✗ / Gen3-4 ✗ / L2 切片 ✗）。**例外
   （2026-12-25）**：TU106 CMP 40HX 的 Gen3/TPC/TTU/DEVID 走**易失 fuse-shadow**
   层（Row 0/1 重感应清 `DISABLE_SW_OVERRIDE` + `EN_SW_OVERRIDE=1`，三条/四条
   影子覆盖），上游实机已破（§2.3b）；不改变其余族熔丝层边界。
2. **PLM 写使能 nibble**：冷读 FEAT_OVR_PLM [7:4] 必须 =8（L3-write-only）；=0 是
   专业卡模板（#237 Willian-Zhang AD102）——载荷写不能 latch，结构性关闭。已进
   manifest 前置条件行。
3. **无 SEC2 段的族**（GB20x）→ 无载具，不在 family 白名单（`write_budget=0`）。
4. **帧预算**：§1.2 上限表；falcgen 硬拒 + 全表打印。
5. **debug key 硬边界**：没有 debug 明文的族，生成器无输入（GA=#37 族/TU=#6 族已破，
   AD/GA100 明文在库）——这是"不是工程缺口"的硬边界。
6. **熔丝总开关**：OPT_FEATURE_FUSES_OVERRIDE_DISABLE（0x8203f0）=0 是解锁域存在
   前提（GB20x 亦为 0=未关，唯一墙是特权级）。
7. **OS 侧接受度（2026-12-02 修订：小-WPR×GSP 经 B/B' 轮接受；六写 stocktail 载荷是反例变量）**：驱动模式×
   交棒形态矩阵（TU10x=TU106 台架+TU102 实机；TU11x 每格 n=1，结论按实验阶段
   处理）——开门×GSP：活/解锁保留（keep-open bench + #12/#103/#125/#240，**均
   为大 WPR**）；**attempt7 的 GSP+小 WPR 仅为 loader 交棒级证据（无系统内
   ssdiag），不再作为本格支撑**；**2026-12-02 首个系统内小-WPR×GSP 反例**：
   TU106 台架，六写 stocktail 真写集，loader 全绿（六写读回 + mbox0=0 + HALT）
   但 Windows 拒收 → 级联 TDR → FEAT 洗回厂；**同日 B 轮判别闭合**：同栈换
   field-proven 10 写 pivot 载荷（完整 `0xD27` 清理 + INV_INS）→ Windows 接受，
   **small-WPR×GSP 几何排除**，反例变量=六写载荷终端（跳过 `0xD27` PRI 清理，
   首要嫌疑）；**B' 轮（pivot-6w-nofill `f7cd0778`）系统内绿**——同写集 + pivot
   完整 `0xD27` 终端被接受，嫌疑收敛到六写终端；**B''-stackpivot 单变量轮
   2026-12-03 系统内绿**（`six-stackpivot`：FF38 派发逐字节不变 + 二次栈第六写 +
   完整 `0xD27` 清理；与失败轮仅 68 字节之差）——**H2 定谳：stocktail 缺 `0xD27`
   PRI 清理是唯一根因**；`--gate six`（tu102）自 2026-12-03 默认输出 stackpivot
   （[evidence](evidence/tu106-six-stackpivot-1203/report.md)）；**同一"终端必须
   完整"原则已应用到 TU11x**：`--gate six`（tu11x）自 2026-12-03 起继承 TU116 自带
   stock 完成块 `0x7E62`（块首 `lcall 0xD66` 自降栈 → 原生 `0x8E04`/`0x8E18`/`0x8E08`
   释放 → `0xCCB` 成功直落 `0xD27` → `0x1CDD` → `0x7EC6 exit`），interp 绿（7,337 步
   / 78 IO，`falcgen sim --family 16 --param 0x8e04=1` 复现），**INTERP-ONLY 待硅**；旧
   Cascade（frame 6→`0x7E9A` 尾巴）= TU116 版 stocktail，退役
   （[分析](research/six-terminal-inheritance-2026-12-03.md)）；
   **`--gate four`（2026-12-02 引入，2026-12-09 恢复 CLI）给出不依赖 pivot 的 4 写范式**：N-stop 六写法停在
   第 4 写，终端改用各族自带 stock handoff（tu102 = 0x802F→0x7EA4 金标终端，
   tu11x = 0x1F89→0x7E9A 双胞胎，ad102 = 0x7A02→0x31B5→0x771E Ada marker 终端）；
   4 执行时终端帧在 DMEM 0xFF98（Ada 为 0xFF9C）、余量 0x4C/0x3C/0x40；
   interp 三族绿（4 写 + 清理/marker + exit）；16 系现行 `--gate ss` 为四门标准金标
   `56e5addb…`（2026-12-29 起，配合宿主 fuse-shadow + clean post-Gen3 FLR）；**TU102 台架 FIELD-RED 2026-12-02**：四写全落（FEAT_PLM=0xffffffff +
   0x1480/0x1484/0x1488 三 witness）但 0x7EA4 的 0xCCB selector-3 读回与仍被
   booter 持有的 service slot 不符（mbox0=0x35），`0xD27` 四笔 release 未执行 →
   Windows GSP 拒收；金标终端自带 token 前缀，不可单独移植；interp 已修
   （0x8E0C..=0x8E18 未释放时读非零、write-type release 清零），四写回放改为
   field-consistent 0x35；tu11x/ad102 仍未上硅，FIELD-UNPROVEN；
   TU11x 未测；**`--gate four-d27`（2026-12-09，tu11x 专属；0.3.3 入口重锚）**：
   同 4 写头寸 + **写型 `0xD27`** 终端（`0x8E18`/`0x8E08` 两笔 fire-and-forget
   submit → `0xCBD` → `0x1CDD` → exit），刻意跳过 `0xD66` 表头读与 `0xCCB`
   ACK——e33c2c23 的 `0x7E62` stock 完成段在 TU117 1f83 硅上 5 s 不 HALT
   （读型 service doorbell 饥饿，#286）。**0.3.2 的 FF40-$r2 入口已被同一
   硅轮证伪**：`mbox0=0x47`、`plm=0xffffff8f`、不 halt——`__stack_chk_fail`
   自旋（r3=fill），与 TU106 round #4 同签名；sim 盲区 = `detect_lane` 对
   FF40 硬编码 r3=0x6140，现改为 `r3=w(0xF938)` 并默认复现该失败。0.3.3
   重锚场证 **$r3 入口**（r3@`0xF938`、V1@`0xF940`、A1@`0xF944`）：two-d27
   `a09fd699`、four-d27 `65688370`，全读饿死 sim 仍绿（`tests/sim_lane.rs`）；
   **2026-12-09/10 TU116 21c4 实机（C1/W2/D1/D2）：$r3 入口 4/4、D1/D2 clean halt
   `mbox0=0`、PLM=`0xffffffff`、WPR2_HI=0、selectors/canary/POST-GOP/HANDOFF
   全绿（[evidence](evidence/tu116-21c4-d27-1210/README.md)）；TU117 #286
   comment-14 同样派发开火+干净 halt+release 提交；这些是旧两写 SS 链
   `a09fd699` 的历史证据。**2026-12-29 起 TU11x 标准金标改为四门 64 KB 载荷
   `56e5addb…`**（DEBUGCTRL_PLM/FLOORSWEEP_PLM/XVE_B_PLM/XP3G_PLM0，`$r3` + 写型
   0xD27 终端；`--gate ss` 现输出它）→ loader 宿主易失 fuse-shadow Row-0/1
   re-sense + clean post-Gen3 FLR（四门保持 OPEN）；下游 cmp30hx-unlocker 实测打通
   Windows 接受，旧路线的 Windows 拒绝（TU116 legacy 死锁 / GSP Code 43）仅为历史；
   回锁×GSP：活/SS 完好时
   保留（#99 家族），TU11x Code 43（#280，TU116 21c4）；开门×legacy：**大
   WPR=Code 43（TU106 台架两载具代一致）/ 小 WPR=接受（attempt8，2026-11-30：
   TU106 2070，legacy 621.01，`GSP Firmware=N/A`，不关门终态跨 init 存活 +
   FP16 57.48 TFLOPS 端到端）**；TU11x 同形于大 WPR（#286，TU117 1f83：
   启用驱动→Code 43、开机绑定→疑似 TDR 挂死，621.24/617.42 双代同果）；
   回锁门关×legacy：大 WPR=TDR 风暴洗回厂（TU106 台架）/ 小 WPR=Cyridd 40HX
   接受形（回锁）；TU11x 疑似同域待确认。→ **legacy 拒绝不是 Turing 固有
   属性，是大 WPR 几何下的经验现象**（[turing-cpu-rm-gsp-off](turing-cpu-rm-gsp-off-2026-11-30.md)
   §9 实测定谳；small-WPR 已落 loader 的 Turing 默认）；#286 关键观察=Code 43
   后解锁态不丢（legacy init 早期拒绝继续而非洗状态，工作假设）。零写负控：
   TU117 replay 死签名域（`mailbox0=0x0b`）不可作负控——用 agitate-only
   （#286 已用对）。谱系：#246（open 形拒）→ #280（relock 形也拒 → 形态
   无关）→ sticky 位勘误（relock 写值本就是 `0xffffff8f`，0xef 为写后读回=
   硅 sticky，PLM 位非写值可控轴，"全厂回锁 knob"提案撤销）→ #286（legacy 格
   两 die 同形填充）→ **attempt7/8（几何轴反转定谳 + "relock 尾=唯一已证
   Turing 交棒形"收窄为 TU11x/GSP-RM 专属）**。**派生推论（owner，
   2026-11-30，待判别）**：专业卡跨代门变化 + 几何反转共同指向"驱动拒绝的
   形态很可能从来与门无关——任何单纯门形态都不会导致驱动拒绝"；判别载荷 =
   13 写门砸链 `v67-tu10x-cmp50-doors13.bin`（d9359dce，实证 10 写 + GFW
   0x118128 / FUSEWDATA 0x210f4 / XVE_B 0x88ab4 ←0xffffffff，interp 链回放
   全绿），实机一轮定谳。GA10x = PLM-flip verdict；Ada = marker/HALT。
   manifest 按 family 打印对应提示。
8. **逐芯片几何**：booter 尺寸/gadget 地址/签名段名逐族不同——跨族移植=重抽取重审计
   （宪法 §9.1）；falcgen 把"新 die 边际成本"降到一把 debug key + 一条命令，但
   **不降低审计义务**。
9. **PLM 寄存器自身写域（2026-11-24 TU106 台架 11 点实测）**：可读 ≠ 可写——
   11 个 closed-stock PLM（GFW 0x118128、XVE 0x88ab4、FUSE-WDATA 0x210f4/
   0x8200e0/0x8200e4、PMU 0x100b10/0x100b38/0x100b84、FBPA 0x9a0148/0x9a0168/
   0x9a0554）host 写 0xffffffff 全部静默丢弃，读回逐位保持原值（0xffffff8f/
   0xffffff88/0xffffffcf 三形状一致，无 sticky 位——与 FEAT 0xef erratum 形成
   closed/open 两态对照；三值的**位图级含义**——写 nibble 各保留哪些层级——见
   [plm-and-rate-decode.md](plm-and-rate-decode.md)）。**"开门只能由 payload 干"从推断变为实测边界**：
   系统内级联开门不存在；寄存器按所在块 PLM 过滤（SS0/SS1 bench 的粘住面），
   而 PLM 寄存器本身恒 L3。顺带含义：§2.3 矿卡 gen2 的"载荷内开 XP3G PLM0"
   没有免 payload 替代路径。evidence：docs/evidence/tu106-plm-cascade-probe/。
   第三格补齐（同日）：closed PLM 后普通寄存器同拒（GFW_SCRATCH 0x118234←0 读回
   0x3ff）+ GR_TOPO 0x409604 host 写拒（可读不可写）——写域四格矩阵闭合：PLM
   寄存器 closed=拒/open=部分 sticky（0xef erratum）；普通寄存器 open 门后=粘/
   closed 门后=拒。**2026-12-25 T10 补格**：heavy-secure L3 payload 直写
   `GR_TOPO 0x409604=0x08040006` 与 `RING_ENUM_GPC 0x120078=6` 也全部弹回
   （8 门全开、payload 执行完成；host GPC/TPC fuse-shadow 同一轮仍生效）——
   两字是复位/DevInit 锁存的只读结果字，无 fuse shadow/写入口，非权限问题；
   证据 `docs/evidence/tu102-t10-gpc0-topology-1225/`。
10. **PLM 写方向单向（2026-12-03 增补）**：PLM 的使能位不是普通 RW——GA102
    台架的 `PLM_FUSEWDATA` 写 `0xffffffff` 读回 `0xfffffe8e`（bits 0/8 清，
    保护位不动），写回原值不恢复；FEAT_OVR_PLM 则是反方向 sticky（bits 5:6
    开了写 0 不回，门清单 §3.7 的 0xef erratum）。共同判据：**同一上电周期
    内写不能恢复本卡冷值，只有冷启动/PEX_RST 能**。推论：①"回锁"不能靠再写
    stock 值实现，任何 PLM 写在本次上电内都是单向门；②冷值表必须逐块逐卡
    记录出厂形态——`0xffffff8f` 与 `0xfffffffc`（bits 1:0 清）在本仓
    2860/AD102/AD103/A6000 读档中都是出厂值，不能互判为"被动过"；③ssdiag
    0.8.23 的 PLM 行只打印与 `0xffffff8f` 的差并注明对照本卡冷值，差不是
    判决。出处见 [fuserow-ff-grammar](fuserow-ff-grammar.md) §六-6。

## 4. falcgen 工具面（本轮落地）

```bash
# 各族 SS 解锁链（四预设被钉 SHA 逐字节验收）
falcgen synth --family tu11x --gate ss            # = 56e5addb…（pinned；四门标准金标 DEBUGCTRL/FLOORSWEEP/XVE_B/XP3G，$r3 入口 + 写型 D27 终端；loader 走 fuse-shadow + clean post-Gen3 FLR，四门保持 OPEN）
falcgen synth --family tu11x --gate four-d27 --writes 0x210e0=0xffffffff,0x210dc=0xffffffff,0x88ab4=0xffffffff,0x8e1b0=0xffffffff  # 同一份 56e5addb…（等价命令）
# AD102 BAR1 64G（= cf3566d0… 八卡工件，PROVEN）
falcgen synth --family ad102 --gate bar1 --bar1-size 64 --out v67-bar1-64g.bin
# 128G 实验构造（UNPROVEN：CFG=0x8000000b/CYA=0x38，manifest 明示）
falcgen synth --family ad102 --gate bar1 --bar1-size 128
# 原始写链（预算校验；gen2 三写链在 Turing 被硬拒 = 边界 4 的机械证据）
falcgen synth --family tu102 --writes 0x8e1b0=0xffffffff,0x409650=0xffffffff,0x1fa828=0
```

- `--out` 落 manifest 侧车（写链/marker/预期读回/前置条件/UNPROVEN 标记）；
  产物与金标永不入库。
- 行为级验证：`sim::run_payload_chain`（FakeGpu  privilege 模型）接受任意写链，
  载荷写按 heavy-secure 落地、主机写按 PLM 过滤——预设链的"开门→主机收割"语义
  有场景测试。
- 集成深度：**仅离线产物**。loader/maker 零改动；产物进 U 盘属用户后续门控决策，
  实机执行仍走里程碑门控 + 显式确认。

## 5. 未来行（登记，不承诺）

- **Pascal（10 系）/ Volta**（2026-11-24 考察修正，证据=open-gpu-kernel-modules
  615.78.08 + linux-firmware + nova 内核文档）：**有 SEC2 与硬件安全引导链**（此前
  "SEC2 是 Turing 引入"的表述错误——linux-firmware `nvidia/gp102/sec2/` =
  desc/image/sig 三元组旧容器格式、`acr/` 161 条、`gr/` fecs/gpccs 签名固件；nova
  文档的 HS/LS 模型与 BROM 硬件验签适用到 Ampere 或更早）。**无 GSP**（open 模块
  README："Turing or later"；gsp/sec2 arch 实现树无 Pascal/Volta 目录；swref
  pascal/gp102 仅 6 头文件，连 dev_sec2.h 都没有）——GSP-RM、WPR2/FRTS、FEAT
  cluster 全为 Turing+ 语义。**falcgen 车道不适用，三前提全断**：①sec2 固件
  公开可下载但容器是旧格式且加密状态未证、GP10x debug key 无公开破解（硬边界 5）；
  ②无界签名 DMA 未证实存在（Turing booter 特定形状，Pascal sec2 无人审计）；③
  FEAT selector 轴不存在（结构性缺失）。ISA 层 fuc4≠fuc5（envydis 变体表齐全
  =解码器可转录，但 CRYPT 特性/参数表/环境模型需平行实现）——**falcgen 定位
  保持"GSP 时代 SEC2 booter RE 工具"，Pascal falcon 审计是独立 RE 项目（未立项）**。
  候选门：①PCIe Gen2（P104 先例=配置空间+PL 寄存器运行期写，正交车道，无需
  SEC2 载荷）；②FP64 速率机理未知。先做只读词典轮（ssdiag GA100VFI 词典路径），
  再谈载体。
  - **2027-01-02 实机补录（GTX 1070 / GP104 `10de:1b81`，独立研究贡献，非本仓解锁工具）**：
    测试机 + 580.105.08 完成 Pascal 驱动前攻面研究：VBIOS DEVINIT 是 VDE 上的 BIP3 字节码，
    经 48 B 尾部 oracle/final 流程可注入 early/late 载荷（仅易失 `vbios` registry override，不刷 flash），
    载荷有效写权限 ≥L3/HS；置 `EN_SW_OVERRIDE=1` 并清六只 OPT disable 影子后 fresh devinit 重枚举
    `ENUM_GPC=4` / 20 TPC/PES。本卡因 GPC2 GPCCS IMEM 首 8 KiB bits31:28 硬件损坏而 G2 halt、
    open 61 s 超时（`0x25:0x65:1623`）；hot-only SBR（cfg 0x700 bit17=0）保留 override 并重枚举仍不能修复，
    默认 SBR=fundamental reset，`XVE GPU_RESET` 0x201 卡死主机（禁动），无 FLR。
    **实现者警示：本卡 `OPT_GPC/TPC/PES_DEFECTIVE=0` 但 G2 GPCCS IMEM 实测坏——`DEFECTIVE=0` 不能当健康证明，
    自动开核必须带健康检查/回滚。** 另完成 704 条熔丝全表（16 类）、L2=2 MiB 已满配（无扩容熔丝）、
    SM issue-rate 无 Pascal 通用锁、FECS Quadro override `0x409654=0x998888` 的 OpenGL A/B
    （LINE_SMOOTH 29.8× / TWO_SIDED_LIGHT 21.3× / CAD 26.9×）与跨 SKU 候选面。
    文档：`docs/pascal-gp104-status.md`（总览）、`-methods.md`、`-fuse-reference.md`、`-fuse-catalog.md`、
    `-cold-values.md`、`-boot-chain.md`、`-gpc2-defect.md`、`-open-questions.md`；证据：`docs/evidence/gp104-1b81/`。
- **TU106 CMP 40HX 扩展 fuse-shadow**（本仓 deferred，2026-12-25）：+2 SM/TPC
  （FLOORSWEEP_PLM）、RT/TTU、SM_SPEED_SELECT、DEVID swap 上游已有实机证据
  （§2.3b），但本仓当前 cut 只做最小 Gen3；扩展需单独立项并先过 10de:1f0b 门控验证。
- **Gen2 pivot**（§1.2 路径 1）：envdis 审计 cmp50hx stockflow 载荷 + falcgen pivot
  文法，单独立项。
- **FLR 间隔多发**（§1.2 路径 2）：需守卫语义分级 + 全 parity 干净收尾先行，单独立项。
- **BAR1 非 64G 档**：2^n 规则已可构造（128G manifest 标 UNPROVEN）；任何实机使用前
  需先拿该档 stock 读回对照 CYA/CFG 规则，并补 ReBAR capability 证据。

## 6. 来源

实测：本仓 evidence 树（per-issue/die 捕获）、bar1-64g-report（八卡）、#246/#237/
#168 issue 记录、ssdiag 0.8.x 寄存器面。社区/reference：cmp50hx-unlock（Gen2 实证）、
gpu-unlock-bar1（BAR1 构造）、p104-gen2-unlock（Pascal Gen2 先例）、cmp170hx +
*Canary in the Crypto Mine*（机制层）、Cyridd/cmpunlocker（HEAD `5ab796e`，
TU106 CMP 40HX volatile fuse-shadow Gen3/扩展实机证据，MIT）。裁决顺序照任务书 §10：
open-gpu-kernel-modules > 参考仓库实现 > 文档 > 记忆。
