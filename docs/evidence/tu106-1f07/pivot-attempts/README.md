# Pivot 载荷实机尝试 ×2（TU106 2070 台架，2026-11-30，待 stock 基线定谳）

载荷：`falcgen synth --family tu102 --gate ss --pivot`（split 1 / split 2 两发，
设计见 docs/pivot-research.md；byte 651aa0a4 / 047f5f8f）。

## 失败签名（两发完全一致）

- booter 启动正常：NS 桩 `mbox0=0x31`、sanitize 触达 DMEM[0x600]；
- **`dma_landed=false sanitized_only=true`**——采样器全程未见载荷落入 DMEM；
- SEC2 CPUCTL HALT 位 5s 轮询超时 → ETimeout → 失败 FLR + 回 Windows 正常；
- HANDOFF-OUT 全锁态（plm=0xffffff8f / SS 空 / wpr2_hi=0x1bfe00=FWSEC WPR2 在位）。

## 判读的歧义（stock 基线未跑前不定谳）

- **假说 A（pre-DMA 停滞）**：booter 死在签名 DMA 之前——但 pivot 与 stock
  的字节差只在 walk 帧区（DMA 之后才被消费），pre-DMA 内容敏感面缺失模型；
- **假说 B（采样器盲区 + walk 静默死亡）**：DMA 实际已落、walk 已开始、
  pivot gadget（0x83da）在 prod 上不迁移 → 走链静默死亡 → 无 HALT；
  采样器的 `dma_landed` 语义需要一台 stock 成功日志做对照（本目录两发
  均为 rc7 loader，stock 成功日志若同为 false 则 B 成立且采样器不可用）。
- 两发落点不同（0xBE8C / 0xBEA4）但签名一致 → 若 B 成立，则死点在 jump
  层本身（gadget 迁移），与落点无关。

## 附带冷值（attempt2 normal 模式全量 SAMPLE，TU106 锁定态）

- `FUSE_EN_SW_OVERRIDE 0x820040 = 0`（与镜像轮面读一致；Turing 面可信度
  依 OQ#13 降级注记——跨部件对照见 pivot-research 讨论串）；
- `FBPA_PLM 0x9a0148 = 0xffffffcf`（TU106 消费族已知值）；
- `XP3G PLM0 0x8e1b0 = 0xffffffff`（NO_DECODE；XP3G PLM0 面在锁定态可读
  且呈全开形——XP3G 域的新数据点）；
- FEAT 簇 PL0 全 badf（锁定态预期）；`SM_ISSUE_RATE_MODIFIER = badf1201`
  （BADF_VARIANT 变体码）。

## attempt3（stock 基线）：**UNLOCK 成功**，歧义定谳

- **采样器假阴性实锤**：stock 成功日志的 BOOTER-DIRECT 三行与 pivot 两发
  逐字相同（dma_landed=false sanitized_only=true）——loader 自注 '#14/#90
  field-proven false negatives'；假说 A（pre-DMA 停滞）作废；
- stock 正常终态 = **halted, mailbox0=0x0 + EXPC=0x100 EXCAUSE=0x9
  (INV_INS)**——keychain 已载 'INV_INS@0x100 自毁终态是 TU 代际行为'；
  成功流根本不抵达 b6c 的 park；
- **pivot 两发不 halt 的根因 = 我加的 park 载具帧**（0x7EA4 自循环永不
  停机）——布局 bug 非机理壁垒；
- 附带：POST-BOOT 确认 stock 两写全落（PLM=0xffffffff + WPR2_HI=0x0），
  selector 由 loader 补写（TU10x 形态）。

## L2（修复版，attempt4）：**同签名超时——pivot 判决关闭**

token 载具 + 尾块副本（stock 终端逐字节重定位）依然 5s 无 halt、
wpr2_hi=0x1bfe00 未清。三发三落点全灭 → 死点收敛到 jump 层本身。

## 定谳：canonical 边界约束（2026-11-30 离线复核 + 4 发实机）

stock 已证 gadget 集（0x10B9/0x7C43/0xCBD/0x7EA4/0xb99）**全部 canonical
指令边界**；两发 pivot gadget（0x83da、0x4f21）**全部 mid-entry 非边界**。
mid-entry 对齐下 silicon 解码 ≠ envydis 表（mask 0x7ff 忽略 bit11-15，
硅可能用作真字段），或 prod 字节该处不同——无论哪个子因，
**mid-entry gadget 不迁移**。

TU102 sp 下移全路径穷举（canonical 边界约束下）：

| 路径 | 结果 |
|---|---|
| mid-entry 大 imm mpopaddret | **实机证伪**（3 发） |
| canonical 大 \|imm\| mpopaddret | 0 个存在 |
| canonical 负 imm mpopadd 族 | 0 个存在 |
| canonical 净负成本 ret-frame 复合 | 0 个存在 |
| `mov \$sp \$rN` | 仅死端区且源寄存器不可控 |
| `add \$sp \$rN` ret 形 | 0 个存在 |

**TU102 pivot 关闭。** Turing 走链的 sp 单调向上是该文法的硬属性——
帧重定位在此 die 无 canonical 载具。2/1/4 为 Turing 终局容量。
GA102（36 个大 imm 候选）同约束待查 canonicality，需求低位。

## attempt5（L3）：CMP50 stockflow 架构逐字复刻（2026-11-30）

挖开 reference/cmp50hx-unlock 的 01-cmp50-stockflow.patch 发现**真正的
第二套架构**（此前 gate-inventory 的出处模糊）：driver 侧合成签名
fill=0xCBD（token 作填充）+ 269 词 PutU32 构造表三块——窗口帧
（0xF9xx：FEAT+SS0）+ **stack-safe pivot**（0xF9C4 pop-r0-r6 载
r6=0xC100 → 0xF9E8 `mov $sp $r6` @0x64EC）+ **次级栈 DMEM 0xC100**
（sig 0xBB00 区：SS1/relock/XP3G×4/WPR2/SEC2 解保护全链 156 词）。

**关键硬件事实（CMP50 注释）**：Booter Load 强制 **0xC000 硬件栈下溢
边界**——attempts 1-2 的落点 0xBE8C/0xBEA4 全在界下，三发失败的真根因
= 落点违界而非 gadget 不迁移；'mid-entry 不迁移'判据降级为未定（被
underflow 混杂）。

L3 = CMP50 构造逐字复刻（269 词全解析，宏+camelCase 局部变量已解，
byte 9ea14179，15 槽核验过）。**风险注记**：链含 XP3G 策略写（CMP
Gen2 门，OVR0/VAL0/PLM0）+ SEC2 解保护 + relock 尾——在 2070 上为
首次活体测试这些门；两 booter blob 字节不同（57%，不同构建）但
0x64EC gadget 流与 gadget 词表（8/8 canonical 或同流）跨构建一致。

## 链回放：CMP50 编舞完整解码（interp --dmem-file/--start-pc/--start-sp）

interp 新增链回放面：--dmem-file（载荷预载 DMEM 0x600..）+
--start-pc/--start-sp（walk 起点 pc=0xcc8 sp=0xf950——首个
mpopaddret $r3 0x4 帧基 0xF938 的 pop 后态）。回放 TU102_run.bin +
CMP50 载荷 2M 步：**12 条目标写全部按序解码**（FEAT 开 / SS0 / SS1 /
relock / XP3G PLM0+策略×3 / WPR2 HI / SEC2 解保护 / WPR2 LO / SEC2
二次）。

**机理发现：特权写走熔丝窗间接 PRI 路径**——FUSEADDR(0x1c100)=目标
PRI 地址、FUSEDATA(0x1c200)=值、FUSECTRL(0x1c000)=0x800000f2 写命令
（keychain GA100 注记 f1 读/f2 写印证）。booter 的特权写从不直接
iowr PLM 保护寄存器——全部经熔丝窗间接写（这解释了 FUSECTRL PLM 开
为何是解锁残留：写路径本身就需要它）。

### 写原语语义（dis 定谳，参数化编译器前置全部齐备）

- **0x10AA writer**（写触发）：输入 **r10=addr, r11=value**；流内
  canary 存取 + lcall 0x1064（写 helper=熔丝窗序列）+ 写后读回，
  尾接自己的帧消费。
- **0x1F89 form-args**（编组+帧消费）：r11←r10、r10←r0（shuffle：
  r10=addr、r11=value 就位），canary check，然后**自己的
  mpopaddret $r2 0x4 消费下一帧（pc 在帧基+0x10，stride 0x14）**。
- **0xCBD token**：r10←r0（值→r10）+ 尾部消费（$r3 0x4 形：pc 在
  +0x14，stride 0x18）。
- **0x5FF pop-r0-r6**：mpopaddret $r6 0x4——7 寄存器恢复（pivot 载
  r6=次级栈址用），pc 在 +0x1C，stride 0x20。
- **0x7D34**：尾帧（退格+停机路径）。

### 次级栈管线（attempt5 trace 实证，逐帧消费序）

pivot 落 sp=0xC100 → 0x64EC 续流 `add $sp 0x4; ret` → [0xC104]=0x5FF
(pop-r0-r6, CMP50 BB04 预放 ✓) → 弹 r0=sig BB20=VALUE、pc=sig BB28=0xCBD
(token: r10←VALUE) → 尾 0xCC8 弹 r0=sig BB38=ADDR、pc=sig BB3C=0x1F89
(form-args: r10←ADDR, r11←VALUE) → 内部 mpopaddret $r2 0x4 弹
r0=sig BB4C=VALUE_{k+1} 预存、pc=sig BB50=0x10AA (writer: [ADDR]←VALUE 落)
→ writer 尾部 $r3 0x4 回到流程 → 下一写。

**每写单元 = 0x2C 字节**（VALUE_k → VALUE_{k+1}）；CMP50 布局次级栈
[sig 0xBB00, 0xF930] 容量 ≈ **360 写/包**（stock 2 写的 180 倍）。

### 每写帧序（FEAT/SS0 对照解出）

  帧V: r0槽=VALUE, pc=0xCBD(token: r10←VALUE)
  帧A: r0槽=ADDR,  pc=0x1F89(shuffle: r10←ADDR, r11←VALUE)
  帧W: pc=0x10AA(writer: [r10]←r11 经熔丝窗) —— 写落
  三帧跨步非均匀（0x18/0x14 交替，取决于中间消费形）；金标逐字节
  对照可提取精确 stride 序列。参数化编译器 = gadget 语义表 +
  walk 调度器（gadget sp/pc 槽位语义已全解，实现为收尾件）。

## attempt6（stock differential，归因定谳 2026-11-30）

stock 载荷（b0ec9029）解锁后同一 findstr PLM 巡检 vs attempt5 后巡检
**逐位对照**：FUSECTRL/FUSEOPT_PLM（0x8200f8/fc + 镜像 0x210f8/fc）
OPEN + PL0-write bit4=1、FUSEWDATA 0x8f closed、XP3G PLM0 OPEN——**两轮
完全相同**。结论：**所有 OPEN 位均为 stock 解锁常规残留**；CMP50 链的
SEC2 解保护写（0x8403c4 ×2）不留任何 PLM 痕迹；**烧写门（FUSEWDATA
0x8f）两种流程下都关着**——熔丝烧写仍只有 VFI 一条路，安全边界未变。
CMP50 架构的价值在结构层（pivot+次级栈 ~660 写容量 + relock-at-end
驱动接受度），不在寄存器残差。唯一差异 = FEAT_PLM 本身：stock
0xffffffff（门开保持）vs CMP50 0xffffff8f（relock 尾）——两者都是
driver 接受的合法解锁形（SS 锁存 + readout 全速）。
归档：attempt6-stock-differential.log（完整成功日志）+ 本 README。

attempt3 stock 基线附带：dma_landed=false 采样器假阴性在成功流同样出现
（#14/#90 类），POST-BOOT 确认 stock 两写全落 + selector 由 loader 补写。

## attempt7（small-WPR + 10 写不关门链，GSP-ON）：**一次成功——Cyridd 放置假设在本台架成立**

Cyridd 配方落进 loader（`\tx-small-wpr.txt` marker：heap 960 KiB / WPR start =
heap −1 MiB / 非 WPR = WPR −1 MiB；layout 与 meta 双分支同参数，commit 9e21561）
+ 载荷换参数化编译器的 **10 写不关门链**（`v67-tu10x-four-plm.bin` 2036fd08：
SS1 / WPR2 HI 清 / LO 恢复 stock 冷值 / SEC2 解保护 ×2 / 五枚 SW_SCRATCH 深度
标记 0xC0DE0001-5 @0x1488-0x1498；**无 relock 尾**，FEAT 开+SS0 走固定窗口）：

- booter **接受 960 KiB heap meta**（无 0x91/0x1c 拒绝）——"我们的 booter 构建
  是否吃小堆"一次排除；
- 全 10 写执行，UNLOCKED，Windows 链回；GSP-ON 交棒照常活；
- layout/meta 两行日志 1 MiB 报告偏移（登记 follow-up，流程无碍）。
- **2026-12-02 证据级别勘误**：本行"GSP-ON 交棒照常活"仅为 **loader 交棒级**
  证据（日志到 HANDOFF-OUT 为止），**没有系统内 ssdiag**；不可作为"small-WPR
  在 GSP 下被接受"的系统内证明。系统内已验证的 GSP 接受全是大 WPR（issue278
  等）；small-WPR×GSP 的首个系统内测试（六写真写集）于 2026-12-02 拒收，见
  [tu106-six-plm-m3-1202](../../tu106-six-plm-m3-1202/report.md)。
- 归档：attempt7-smallwpr-10write-GSPON-SUCCESS.log（7b09dd8）。

## attempt8（同载荷 × legacy 交棒，2026-11-30）：**一次成功——CPU-RM（GSP OFF）全盘接受**

同载荷同配置，Windows 侧 `EnableGpuFirmware=0`（LEGACY，驱动 621.01）+ 完整重启：

- `nvidia-smi`：**GSP Firmware Version = N/A**——legacy CPU-RM 真接管；
- FEAT_PLM=0xffffffff OPEN / SS0=0x88888888 / READOUT=0 全速 / SS1=0x8——
  **不关门终态跨 legacy init 存活，驱动 init 未改写任何 override**；无 Code 43、
  无 TDR；CANARY intact；WPR2_LO=0x1ffffe00 / HI=0 = stock 同形末态；
- **算力端到端**：FP16 GEMM 8192³（cublasLt 13.4）best 57.82 / 稳态 57.48
  TFLOPS = TU106 满速张量带（候选扫描 6 档全 45+，峰值即理论带）——解锁在
  legacy RM 下全链有效；
- ssdiag 的 "Turing+LEGACY 解锁 WILL TDR" 静态 ADVISORY 在本形态被实机证伪
  （该 advisory 对默认大 WPR 流仍正确——attempt8 只豁免 small-WPR 车道，
  字符串已补注）。

**判决对齐**：#246 的"relock 尾 = 唯一已证 Turing 交棒形"收窄为 TU11x/GSP-RM
专属——TU106 上 **legacy（attempt8）系统内接受**不关门形；GSP-ON（attempt7）
只有交棒级证据（2026-12-02 勘误，见 attempt7 节），其系统内接受未被验证。
归因注记：相对旧 legacy 失败（开门×legacy Code 43 / 回锁×legacy TDR
风暴，均大 WPR），本轮同时更换了 WPR 几何与载荷代（2 写 V67 → 10 写 CMP50
架构）——放置假设未被单变量隔离（Step-1 ZERO 对照未跑），复合有效是定谳、
单变量归因留白；台架带 UHD 630 iGPU，显示链是否由 2070 承担未见日志。
归档：attempt8-smallwpr-10write-LEGACY-SUCCESS.log（完整 ssdiag 巡检）。

## >10 写：pitch 栅格拼接落地（falcgen，2026-11-30 离线）

链回放（interp --dmem-file/--start-pc/--start-sp）逐帧解码出完整走链语法，
>10 写拼接两处硬约束：

- **pitch 续接点是 `V10+0x30 = 0xBCFC`，不是 0xBD00**——差 4 字节相位即死
  （首拼把 value 词喂给了 pc 槽，"pc ran off the image at <value>"）；
- **尾块必须从 BCFC 整体上移**（含 W_末 r0slot/pad/pc 三词 + pop7 帧 +
  0xD27 真码 bootstrap + park），新 pitch 以 12 词模板
  `[V,CBD,10AA,CBD,0,0,0,A,CBD,1F89,0,0]` 逐 0x30 续写，末 pitch 恰好
  顶住尾块首三词（走链词位双重身份全部对齐）。

实证容量：**≤150 写全链全火**（11/13/30/60/100/150 全数解码 + stock 清理 +
park 同金标）；150-328 几何可放但走链 sp 爬进 booter 高位 DMEM（E000+）后
writer 开始跳写——interp 熔丝读回模型粗糙区与真机高位区未知域双重未定，
manifest 按写数打印 proven 级别。首发生成：**13 写门砸链**
`v67-tu10x-cmp50-doors13.bin`（d9359dce）= 实证 10 写 + GFW_PLM 0x118128 /
FUSEWDATA_PLM 0x210f4 / XVE_B_PLM 0x88ab4 ←0xffffffff——"驱动拒绝与门形态
无关"推论的判别载荷（见 gate-inventory 行 7）。

## attempt9（depth-150 深度验证链，2026-11-30）：**150 写实机定谳——一次成功**

owner 提出的仪器化验证：同一安全寄存器循环写、大周期值编码深度（P=32）。
`cmp50-cycle --cycle-count 150`（5ab833dd）= 实证 10 写前缀 + 140 次
`0x1480 ← 0xC0DE1000+(j mod 32)`，H 盘 ini 化（`wpr = small` 进 tx.ini，
loader 换 small-WPR 默认构建）后一发：

- **loader.log 自带见证**（第 462 行）：`CANARY-PRE: a=0xc0de100b (as found
  before any write)`——loader 武装自家 canary **之前**从 0x1480 读到的正是
  深度链末写值 = **150 写全部走完，末写精确落位**；走链 + 拼接 + 尾块重定位
  在真硅上全链正确；
- 0x1480 恰是 loader canary 寄存器（SW_SCRATCH 块）——CANARY-PRE 天然是
  每轮自带的深度见证行，诊断仪与 boot 自证合一；
- POST-GOP：FEAT OPEN + SS live + READOUT 全速 + CANARY intact；UNLOCKED；
  **owner 报告休眠恢复成功**（恢复后标记链仍读回 C0DE0001-5）；
- 附带发现：banner 的 build 日期停在 11-28（build.rs `rerun-if-changed` 只
  钉自身、源码改动不刷新 BUILD_TS——自败设计，已修为 `rerun-if-changed=src`）；
  layout 行 tag（"(Turing default, Cyridd recipe)"）才是新代码的真标记。
归档：attempt9-depth150-SUCCESS.log。**容量阶梯现状：10（attempt7/8）→
150（attempt9）实机全绿**；150-328 区间待同仪器的阶梯推进（200/250/328
三发即可把 interp 丢写区切开）。

## attempt10（depth-328 满容量链，2026-11-30）：**328 写真硅全火——几何界即硬件界**

`cmp50-cycle --cycle-count 328`（4d241f72）一发到位：

- **CANARY-PRE: a=0xc0de101d**（loader.log 第 465 行）= 全 traversal 期望值
  （317 mod 32 = 29）——**318 个扩展 pitch 全部走完，末写精确落位**；实机
  没有写数墙，attempt9 的 150 只是 interp 模型边界不是硬件边界；
- UNLOCKED + 标记链完好 + 干净交棒；banner 同时验证了 build.rs 日期修复
  （`built Mon 2026-11-30 07:03:50`）；
- **反向校准第一轮（负结果，如实记录）**：把 interp 的 I[0x1c000]/I[0x9100]
  建模为 badf 形状态字（"physically plausible" 猜测）→ writer 全数进错误
  续延（0x1000 mailbox 循环 9089 条）→ 猜测被实机证伪——高位丢写与熔丝
  读回模型无关，缺口在 writer body 的未建模深度（已撤回并在 interp 留注）；
  模拟器对齐该区间需要 writer body 逐指令深化，实机权威边界已钉：**328 =
  布局几何上限（pitch 区须止于 0xF910 窗口下界），非硬件上限**；
- 超越 328 的路径已识别：**次级栈基址重定点**（窗口词 0xF9C8 的 0xC100 →
  更低基址）——候选基址 payload 0x8000（DMEM 0x8600，IMEM 拷贝顶之上）给
  出 span ≈0x7910 ≈ **~1000 写**；前置 = booter 低位 DMEM 存活集研究
  （canary 0x6140 / meta 工作区不可撞）+ 同仪器阶梯。属下一设计步。
归档：attempt10-depth328-SUCCESS.log。

## attempt11（doors-13 门砸链，2026-11-30）：**三写全落 + 交棒照收——门形态推论第二枚实钉**

`v67-tu10x-cmp50-doors13.bin`（d9359dce = 实证 10 写 + GFW 0x118128 /
FUSEWDATA 0x210f4 / XVE_B 0x88ab4 ←0xffffffff）一发：

- ssdiag：**GFW_PLM 0xffffffff OPEN**（stock 0xffffff8f → 被 payload 砸开）、
  **XVE_B_PLM 0xffffffff OPEN**、**FUSEWDATA_PLM（Turing 库 0x210f4）
  0xffffffff OPEN**——三条扩展门写全部落位；FEAT OPEN + 交棒照常接受
  （UNLOCKED + canary intact）——**"驱动拒绝与门形态无关"推论第二枚实钉**；
- **新数据点（OQ#13 镜像族）**：FUSEWDATA_PLM 镜像三列跑后 =
  `0x820f4=0xffffff8f / 0x00010000 / 0x210f4=0xffffffff`——0x820f4 与
  0x210f4 **是两个独立活库**（镜像探测的"不同明文值=两个活库"判据首次
  有了写后对照：写 Turing 库只开该库，0x820 库原样）；
- CANARY-PRE a=0x00000000：冷启动后 SW_SCRATCH 归零（前轮 loader canary
  被清）——scratch 非跨冷启动载体，符合"每引导重放"模型。
归档：attempt11-doors13-SUCCESS.log。
