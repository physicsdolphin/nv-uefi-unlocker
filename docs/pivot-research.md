# Pivot 重排研究：sp 改写 gadget 普查 + Turing 单跳设计（2026-11-30）

> 状态：**设计已落地，实机验证门控（研究档→设计档）**。全部结论来自五 die
> 解密明文的静态分析（census 全字节偏移 + composite 调用跟随 + isa 编码审计），
> 零实机接触。执行前提仍是里程碑门控 + 用户显式确认。

## 0. 问题

单包容量 2（TU）/ 1（GA102）/ 4（AD）受限于走链窗口 0xFF38–0xFF80（DMA
落点钉死）。pivot = 用 sp 改写 gadget 把走链挪进 payload body（0x1800..0xFF30，
≈57 KB，DMA 全覆盖），窗口约束消失。此前定性"数周级、另一套 ROP 架构"——
本轮用既有工具链把它收敛为具体设计。

## 1. Gadget 存在性（census + composite 定谳）

| 类 | TU102 | TU116 | GA102 | AD102 | GA100 | 判定 |
|---|---|---|---|---|---|---|
| `mov $sp $rN`（寄存器源） | 9 | 0 | 0 | 0 | 11 | **不可用**：TU102 的全在 0x64xx 死端区（pivot 后控制流经条件 bra/lbra 离开 ROP 域，且源 r6 劫持点不可控）；GA100 的形状 viable（pivot→lcall→经新 sp ret）但 GA100 出任务范围 |
| `add $sp $rN` ret 终结 | 0 | 0 | 0 | 0 | 0 | 无 |
| `mpopaddret $rN` **大 \|imm\|** ret 形式 | **8（至 -0x6d3a）** | 0（\|imm\|≤0x57） | **36（-0x4e00/-0x315a/-0x1344）** | 0（\|imm\|≤0xc8） | 29（-0x315a/-0x1344） | **可用**——单指令"恢复寄存器+sp 前跳+从新槽取帧" |

编码背书（isa.rs ↔ envytools falcon.c 669/671 行）：mpopaddret 两形式——
3 字节 IMM8S（±0x7f）、**4 字节 IMM16SOFF（±0x8000）**；`rbf_s` 符号展开
经渲染交叉验证（负值在 census 路径中如实显示 `-0x…`）。**负跳合法且实例存
在**——不依赖未证的 sp wrap 语义。

mid-entry 说明：候选 VA 无须是真实指令边界——帧槽直接指向该字节偏移，硅片
按同一解码表取流（解码器与 envydis 逐条对拍全绿 + 金标 mid-entry gadget
实机背书）。大 \|imm\| 候选多为重叠解码产物，但 imm 值是明文字节的确定函数：
**任意 imm 都产生一个合法落点**，落点迁就跳距即可（见 §3）。

## 2. 走链语义（mpopaddret 帧角色）

interp ABI（trace 实证）：`mpopaddret $rN imm` ≡ 恢复 rN..r0（各 4 字节，
来自帧槽=我们的数据）→ sp += 4*(N+1) + imm → pc = [sp]。即一个帧槽位 =
单指令完成"寄存器装载 + 栈迁移 + 续走"。stock 尾块/帧文法本身就靠它步进
（0x18 = 恢复量+imm 的合成），金标逐字节验证过这套槽角色。

## 3. TU102 单跳设计（最就绪）

```
窗口区（不变）                body 区（新）
0xFF38 活帧                   0x9252-ish 落点帧
0xFF50 写1 帧                 +0x18 写3 帧
0xFF68 写2 帧                 +0x18 写4 帧
0xFF80 pivot 帧（替代 exit）   … 写k 帧
（stock 的 teardown→token      终局 park 帧（0x7EA4，同 stock）
 槽位改指 mpopaddret）
```

- **帧记账更新**：n 写恰需 n 帧的恒等式不变；pivot 帧占用的正是 stock 布局
  的 exit 槽位——窗口内写数不变（2），**增量全部在 body**。
- **落点算术**（占位，synth 实现时精算）：exit 槽执行时 sp≈0xFF68+，
  `mpopaddret $r8 -0x6d3a` → sp ≈ 0xFF8C+0x24−0x6d3a ≈ **0x9252**；
  落点落在 0x1800..0xFF30 body 区 ✓（避开 0x400 meta / 0x1700 scratch /
  0x1660 快照）。
- **容量**：(0xFF30−0x9252−0x200) / 0x18 ≈ **~660 写帧**。约束从窗口变为
  布局审计成本——容量瓶颈实质消失（真实收益：XP3G 第三写等被 2 写封顶卡死
  的门全部放行）。
- **TU116**：无大 \|imm\| 候选 → (a) 小正跳（+0x88×n）爬梯——依赖 sp 16 位
  wrap（未证，envytools 未载明宽度）；(b) -0x57 小负跳链（~240 跳，帧布局
  可行但难看）。次就绪。
- **GA102 / AD102**：GA 线走链由 put-list 解释器驱动（0x21B2/0x256F/0x33FC/
  0x7A02 协议），mpopaddret 插槽需要审计解释器的 sp 轨迹与槽角色——GA102
  候选池最大（36，含三个大负跳），可行性开放；AD102 候选池全小 imm。
  现役 GA102 单写/Ada 四写未被实际需求顶到，pivot 优先级低。

## 4. 语义约束（诚实清单）

1. **helper 栈碰撞**：pivoted sp 下，写 gadget 的 helper 链（0x10B9→0x1064→
   0x8031 引擎握手）在新 sp **下方**推栈——trace 实测深度 ≤0xd0。布局规则：
   落点 +0x200 之内不放帧。stock 不受影响（sp 留在顶部，helper 推栈区 =
   填充区）。
2. **canary**：D[0x6140] 在 DMA 覆盖区（0x600..0xFFFF）内 → 全局与所有保存槽
   同为 fill 常量，V==V 论证与 stock 相同，pivot 不改变。
3. **prod 迁移性未证**：金标 gadget 集（0x10B9/0x7C43/0xCBD/…）有实机工件
   背书；**新 pivot VA 没有**。debug 明文字节 ≠ prod 字节（keychain §7
   caveat 的反向应用：机制可信、具体 VA 未证）。验证=实机单发（门控）。
4. **收尾**：body 尾帧照旧 park——ACR mutex 不释放问题与 stock 相同
   （FLR 多发研究档已登记，不因 pivot 恶化）。
5. **步进纪律**：body 帧间 helper 调用的 sp 波动 ≤0x200 已计；帧间不再需要
   0x18 对齐约束以外的守卫。

## 5. 结论与门控（2026-11-30 attempt5 后**全面反转：TU102 pivot 开启**）

**实机判决（6 发，TU106 台架，docs/evidence/tu106-1f07/pivot-attempts/）**：
attempt5（L3 = CMP50 stockflow 架构逐字复刻，byte 0c65b775）**UNLOCK**——
halted mbox0=0、SS0/SS1 由载荷写落、relock 尾、Windows 正常链入、owner
ssdiag verdict UNLOCKED + canary intact。

**三发失败的真根因（attempt5 互证定谳）**：**0xC000 硬件栈下溢边界**
（CMP50 注释明载）——attempts 1-2 的落点 0xBE8C/0xBEA4 全在界下 → 硬件
陷阱 → 永不 halt。据此：
- ~~"mid-entry gadget 不迁移"~~ **撤销**：attempt5 的 pivot gadget
  0x64EC（mov \$sp \$r6）本身就是 mid-entry，实机执行正确——mid-entry
  对齐可迁移；"canonical 边界约束"降级为相关性非因果（失败的 gadget
  恰好既 mid-entry 又落点违界，两变量混杂）；
- ~~"TU102 pivot 关闭"~~ **反转开启**：pivot 经 CMP50 双 gadget 组合
  （pop-7 0x5FF 载 r6 + mid-entry 0x64EC mov \$sp）实机成立，落点全控
  （r6=任意 ≥ 0xC100）；
- mpopaddret 大 imm 单 gadget pivot：机理健全但 TU102 census 候选的
  落点全在界下（0xBE8C/0x926A）→ 经该类仍关闭；双 gadget 组合为
  实证路径。

**容量（attempt5 trace 定谳）**：次级栈管线每写单元 = 0x2C 字节
（VALUE → token[0xCBD] → ADDR → form-args[0x1F89] → writer[0x10AA] →
预存 VALUE_{k+1}），次级栈 [0xC100, 0xFF30] 容量 ≈ **360 写/包**
（stock 2 写的 180 倍）。写机理 = 熔丝窗间接 PRI 路径
（FUSEADDR/FUSEDATA/FUSECTRL 0x800000f2 写命令）。

- synth --gate cmp50：**金标级生成器**（0c65b775 逐字节，FIELD-PROVEN）；
- 参数化编译器（任意写链 → 次级栈帧序）：gadget 语义表 + 每写帧序
  全解（见 evidence README），实现为收尾件；
### 判决史与教训（方法论存档）

探索方向自始正确（mpopaddret 族 = walk 引擎；大 imm pivot 机理成立）；
错的是**缺约束下界**：0xC000 栈下溢边界仅存在于 CMP50 补丁注释
（envytools/公开文档均无载），三发失败在缺该变量的模型下无法与
"gadget 不迁移"区分——判决"关闭"为过度收敛。CMP50 路径的贡献 =
(a) 边界文档化 (b) 合法落点活体证明 (c) 双 gadget 组合绕过单 gadget
落点限制。教训：负结果判决必须枚举"未知约束"类假设并保持路径可重开。

- WPR2 HI 清 + WPR2 LO 恢复 stock 冷值（CMP50 链内置）——对 16 系
  交棒（#246/#280 的 WPR2 态问题）是直接相关的潜力方向。

方法学注记：本轮全部结论由 census/composite/编码审计产出——同一工具链此前
判定"普查+复合=零变量操作数写复合"（stock 文法内 2/1/4 的依据）；pivot 的
发现恰好展示了那条判定的边界：**stock 文法内无解 ≠ 无解**，sp 改写类在
mpopaddret 帧角色里以"帧终结符"形态一直存在，只是此前未按 pivot 语义审计。

## GA10x / AD10x 移植可行性（2026-11-30，pitch 栅格定谳后）

### GA102 文法解码（2026-11-30，bendy2 V67 金标 × interp 链回放）

90HX 参照工件 + 普查 + 链回放三合一，GA102 走链文法当轮解出——**与 TU102
完全同构**（同一 fuc5 帧机制，gadget 地址不同）：

| 角色 | TU102 | GA102 | AD102 |
|---|---|---|---|
| token（`mov $r10 $r0`+卫哨循环） | 0xCBD | **0xd44** | 未逐点 dis |
| form-args（`$r11←$r10; $r10←$r0`） | 0x1F89 | **0x1fce** | 未逐点 dis |
| writer（`add $sp -4; mpush; canary`+熔丝窗） | 0x10AA（尾 0x10ff mpopaddret） | **0x1101**（尾 **0x1156 mpopaddret ✓ 多写成立**；熔丝窗 0x111e-0x1135；canary 0x6140） | **0x256f**（canary **0x5F50**；熔丝窗 0x258c） |
| popper | 0x5FF `$r6 0x4` | 0x860 `$r6 0x4` | 0x1939 `$r7 0x10` |
| mov-sp | 0x64EC `$r6` | 0x124 `$r9`（+mover `mov b32 $r9 $r10` @0xee1） | 0x124 `$r9` |
| fill | 0xCBD（=token，双关） | **0x19c（≠任何 gadget——token pc 须显式写）** | 0x19c（同） |
| 清理尾 | d100=0x8e18 等 | d100=0x18e18 / d400 / 9100 / 5800 | 待 |
| 链回放入口 | pc=0xcc8 sp=0xf950 | **pc=0xd44 sp=0xff3c（已点火 ✓）** | 待 |

- 链回放实测（GA102 金标 2a0aa1f8 × GA102_run.bin）：pc=0xd44 sp=0xff3c →
  **PLM 写全解码**（熔丝窗 `0x1c100=0x823804 / 0x1c200=0xffffffff /
  0x1c000=0x800000f2`）+ GA 线清理尾（d100=0x18e18/d400/9100/5800）；
- **多写结构判据成立**：GA102 writer 尾 `mpopaddret $r3 0x4` @0x1156 =
  TU102 0x10ff 同形——每个写后走链继续弹帧；
- **fill 差异是模板翻译的关键**：TU102 的 fill=0xCBD 恰是 token gadget
  （双关词位）；GA102 的 fill=0x19c（自旋指令）≠任何 gadget——GA102 模板的
  token pc 槽位必须显式写 0xd44，卫哨 cargo 语义需按 0x19c 重新标定；
- GA102 全流程回放（booter 流）未及 ROP 即退（45k 步、256B 签名 DMA、
  mailbox 0xf）——GA 线 meta 校验建模欠深，链回放（直入走链）不受影响；
- **走链 cycle 解码（trace 实证，pc=0xd44 sp=0xff3c 入口）**：帧形与 TU102
  同构（$r3 形 r0@sp+0xC pc@sp+0x14 步 0x18；$r2 形 r0@sp+8 pc@sp+0x10 步
  0x14）。write-k 的 writer 入口 sp = Wsp_k；writer-tail pop（sp 回退到
  Wsp_k-0x14）读 r0←[Wsp_k-0x08]=**V_{k+1} 槽**、pc←[Wsp_k+0x00]=**路由
  槽**（金标 = 0x84c8 canary-save → 拆除级联）。多写拼接点：
  [Wsp-0x08]=V_{k+1}、[Wsp+0x00]=**0xd44（token 重入）** → token pop
  r0←[Wsp+0x10]=A_{k+1}、pc←[Wsp+0x18]=0x1fce → form-args 尾 pc←
  [Wsp+0x28]=0x1101 = writer_{k+1}，**GA102 步距 = Wsp 相对 0x2C**。
  金标标定全对齐：V1@Wsp-0x0C（F948）、A1@Wsp+0x10（F960）、form-pc@
  Wsp-0x04（F97C=0x1101）、路由@Wsp（F980=0x84c8）；
- **GA102 双写回放全绿 + synth 落地（2026-11-30）**：popper 交付版拼接
  （V2@popper-r0 槽 [Wsp+0x1C]，绕开自毁 cargo 槽）回放 = write-1
  （0x823804←0xffffffff 熔丝窗）+ write-2（0x1480←0xC0DE0001 全值正确）+
  teardown 收尾。`synth_ga102_writes` 已实现（capacity 2，in-window；
  writes[0] 结构性固定为 PLM flip），CLI `--family ga102 --gate pivot`
  已接线（无 writes = 金标 2a0aa1f8 ✓）；
- **AD102 文法全闭环（synth_ad102 put-list + writer dis + trace 三源对齐 +
  chain_replay 回归钉死，2026-11-30）**：token **0x33FC**、form-args **0x7A02**、
  writer **0x256F**（尾 **0x25C4** `mpopaddret $r3 0x4`；canary **0x5F50**；
  body = `r0←r10 / r1←r11` 保存形——**无 r11←r0 自交付**，与 GA102 同，cycle
  必经 popper+token+form 四件套）；V 交付 popper = **0x21B2**（$r3 形，写 1 的
  V1 交付）；**cycle pitch = 0x24**（W 帧 FF6C→FF90→FFB4→FFD8，四写占满
  FF48-FFFC，payload 顶恰满）——**in-window 容量 = 恰好 4（全用，零余量）；
  >4 写 = 次级栈基址重定点**（候选基址 payload 0x8000 → span ≈0x7940 ≈
  **~830 写** @0x24 步距），与 GA102 的 >2 写共用同一设计步（mov-sp 原语
  语境验证 + 低位 DMEM 存活集研究）。AD102 writer body 逐指令表已入档
  （add sp/mpush/canary 0x5F50/保存形/三连 lcall 0x7acc 熔丝窗/校验/
  0x25C4 尾）。**四写链回放测试已钉**（chain_replay ad102：四写全序 +
  熔丝窗三联精确匹配，同 TU102/GA102 车道回归）；
- **AD102 基址 pivot 深度普查（2026-11-30）**：`mpopaddret $r8` 族 7 位点
  （imm 0x8-0xc8，全正向）+ `mpopaddret $r11 -0x57` @0xcd5（唯一负 imm，
  步距 -0x23 = 35B/hop——到 EC48 级落点需 ~86 跳，梯子/栅格内存冲突，
  不可行）；`mov $sp $r9` @0x124 续流未解码（同 GA102 假阳性模式）；
  **AD102 大负 imm popper = 缺失**，基址重定位原语 = 设计步阻塞项。
  四写链已覆盖 cf3566d0（bar1-64g 八卡工件）= 实际用例完备，>4 = 研究
  车道不立项；
- **AD102 hop 梯子冲突机理定谳 + 三重证伪收案（2026-11-30 晚，机制探针
  + census 复核）**。梯子冲突不再是黑盒，是结构性不可调：
  ① **种子格全配撞**——0xcd5 popper 每跳的下一跳 pc 取自 [sp−0x27]（
  pop 12×4B + imm −0x57 + pc 槽 +4 的净步距 −0x23），梯子需要在整条
  下降路径以 35B 步距撒 ~86-140 个 0xcd5 种子；payload 是静态镜像，
  种子字节与 0x24 步距网格帧字必须同一字节共存；35 ≡ −1 (mod 36) 且
  gcd(35,36)=1 → 种子扫过单元内**每一个字节偏移**，路径上每个网格
  单元的承重字（路由/pc/V/A 槽）至少被一枚种子压住；ROP 走链全程
  不写 DMEM，无运行期修复相位——静态镜像不可能同时满足两种约束。
  ② **r15=sp 别名假说证伪**——0x1025 `mov b32 $r15 $r11` 曾被当
  `mov $sp` 候选（popper 弹 r11 + 0x1025 写 r15 的组合链，24 步 trace
  走通到 cleanup 助手 @0x110e：0xD200←r11 / 0xD100←r10 / 0xD000 两
  状态位自旋 / 干净 ret，形态上完美）；但 crypto 大数比较代码
  （四 die census 同构：`ld b32 $r15 D[$sp+0x50]` + sub/sbb/cmp 链）
  同时把 $r15 当数据、$sp 当栈基使用，dis 亦分开渲染——**fuc5 的
  $sp 在 r0-r15 之外，r15≠sp**，0x1025 是数据搬运不是 pivot，interp
  原 sp 模型本就正确（别名补丁全回滚，7 回放全绿复原）。
  ③ **对齐替代全数缺席**——$r15 形 popper 四 die census 均 0 命中；
  `ld $r15 D[$sp+X]` 命中全为 crypto 数据读非 sp 恢复。
  残留原语：`add $sp $r0`（四 die 皆有，续流=早期初始化真码）与
  `mov $sp $r9` @0x124（疑似 all-offsets 假阳性）维持原判。
  **附带发现**：−0x57 使每跳 pc 取指 [sp−0x27] 固有非对齐（≡1 mod
  4；GA102 −0x1344 popper 全对齐），且 0xcd5 在线性流中是 `st b32`
  尾部的中指令伪起点——硅上未验证语义。**AD102 >4 写维持关闭：in-window
  4 已覆盖全部已知用例（解锁 + bar1-64g），任何 >4 车道都阻塞在
  一个四 census 都不存在的 sp 写原语上**；830 写基座重定位保持纯
  设计稿不立项。
- **AD102 cycle 同轮解出（trace，pc=0x33fc sp=0xff40 入口）**：四写全解码
  （WPR_CFG/FBPA/WPR/FEAT 熔丝窗 + marker 0x67b00001 + 收尾 0xf100）。
  cycle = writer(0x256f，尾 0x25c4) → **`mpopaddret $r0 0x4` @0x7a1b**
  （$r0 形极简 V 交付 popper——比 GA102 的 $r6 popper 更省）→
  token(0x33fc) → form(0x7a02) → writer(0x256f)；**Wsp 步距 0x24**。
  AD102 in-window 延展容量 ≈ 1-2 写（四写链已占 FF40-FFFC 的 4 个 pitch），
  bar1-64g 的 CYA/CFG 补写恰好落在容量内；余件 = 写 5+ 的 route 重植
  迭代（同 GA102 方法）；
- **值通道结构缺口（2-write 迭代实证，e48a20d9 → 4946dabf）**：首版拼接
  （V2@Wsp-0x08 / route@Wsp=0xd44 / A2@Wsp+0x10 / form-pc@Wsp+0x18=0x1101）
  回放结果 = write-2 的**地址正确（0x1480 ✓）、值错误（0x00000000）**——
  trace 定位：token 的 r10←r0 读的是 writer-tail cargo 槽 [Wsp-0x08]，而该槽
  被 writer 自己的入口 `mpush $r3`（推 r0..r3 至 [Wsp-0x14..-0x08]）覆盖
  ——**writer-tail cargo 槽是自毁槽，不能载 V**。根因 = GA102 writer 缺少
  TU102 的 `r11←r0` 自交付（TU102 writer body 把入口 cargo（=V_{k+1}）
  直接搬进 r11，尾 pop 后 token 只需送 A）；
- **两条闭合候选（下一迭代）**：(a) **宽 popper `mpopaddret $r11 -0x31`
  @0x4c4d**——一帧同时交付 r10=A / r11=V / pc=writer，周期无需 token/
  form-args（imm 为负 0x31：sp 步距 = 14×4-0x31 = 7，非 4 对齐——帧位需按
  3 字节偏移摆放，回放可验）；(b) `mov b32 $r10 $r0` mover 簇（0x7d2-0x80f
  五连）——需逐一验续流是否 walk-compatible；
- GA102 走链 cycle 解码（trace 实证，pc=0xd44 sp=0xff3c 入口）：帧形与
  TU102 同构（$r3 形 r0@sp+0xC pc@sp+0x14 步 0x18；$r2 形 r0@sp+8
  pc@sp+0x10 步 0x14）。write-k 的 writer 入口 sp = Wsp_k；writer-tail
  pop（sp 回退到 Wsp_k-0x14）读 r0←[Wsp_k-0x08]、pc←[Wsp_k+0x00]
  （金标 = 0x84c8 canary-save → 拆除级联）。金标标定全对齐：V1@Wsp-0x0C
  （F948）、A1@Wsp+0x10（F960）、form-pc@Wsp-0x04（F97C=0x1101）、
  route@Wsp（F980=0x84c8）；
- **务实车道（即刻可做）**：小 N 多写走**窗口内延展**——write-1 之后走链
  向上爬过拆除级联区（FFA4-FFFC，payload F9A4-F9EC ≈ 0x48 字节 ≈ 2-6 写），
  无需 pivot 原语；GA102 实际用例（PLM+SS+Gen2 策略）<10 写即可覆盖；
  终止条件需替换级联（0x81ee 路径保留或 INV_INS 式自毁）；
- **pivot 原语缺口（诚实边界）**：GA/AD 的唯一 `mov $sp $r9` 候选（0x124）
  续流是未解码数据（疑似 all-offsets 假阳性）；`add $sp $r0` 四 die 皆有
  但续流为 booter 早期初始化真码（0x91008900 = falcon 配置——中断风险）。
  **大 N（328 级）pivot 需候选语境验证（composite walk-depth + 实机），
  超出静态普查能定谳的范围**；
- GA102 全流程回放（booter 流）未及 ROP 即退（45k 步、256B 签名 DMA、
  mailbox 0xf）——GA 线 meta 校验建模欠深，链回放（直入走链）不受影响；
- **synth_pivot_ga102 的实现材料齐备**：入口 pc=0xd44 sp=0xff3c 回放验证
  就绪；余件 = 值通道闭合（候选 a/b 之一）+ GA 清理尾块提取。

- **pivot 原语缺口（诚实边界）**：GA/AD 的唯一 `mov $sp $r9` 候选（0x124）
  续流是未解码数据（疑似 all-offsets 假阳性）；`add $sp $r0` 四 die 皆有
  但续流为 booter 早期初始化真码（0x91008900 = falcon 配置——中断风险）。
  **大 N（328 级）pivot 需候选语境验证（composite walk-depth + 实机），
  超出静态普查能定谳的范围**；
- **务实车道（即刻可做）**：小 N 多写走**窗口内延展**——write-1 之后走链
  向上爬过拆除级联区（FFA4-FFFC，payload F9A4-F9EC ≈ 0x48 字节 ≈ 2-6 写），
  无需 pivot 原语；GA102 实际用例（PLM+SS+Gen2 策略）<10 写即可覆盖；
  终止条件需替换级联（0x81ee 路径保留或 INV_INS 式自毁）；
- GA102 全流程回放（booter 流）未及 ROP 即退（45k 步、256B 签名 DMA、
  mailbox 0xf）——GA 线 meta 校验建模欠深，链回放（直入走链）不受影响；
- **synth_pivot_ga102 的实现材料齐备**：12 词模板换地址（token 0xd44 显式 /
  writer 0x1101 / form 0x1fce / fill 0x19c）+ GA 清理尾块提取 + 入口
  pc=0xd44 sp=0xff3c 回放验证；次级栈基址/净空区沿用同仪器实机定。

- **synth_pivot_ga102 的实现材料齐备**：12 词模板换地址（token 0xd44 显式 /
  writer 0x1101 / form 0x1fce / fill 0x19c）+ GA 清理尾块提取 + 入口
  pc=0xd44 sp=0xff3c 回放验证；次级栈基址/净空区沿用同仪器实机定。

### 90HX 考察（2026-11-30，本地 cmp90hx-unlock clone + 网搜）

90HX（GA102）生态的载荷类型盘点——回答"有没有不同类型的载荷"：

1. **bendy2 V67**（github.com/bendy2/cmp90hx，580.159.03 实证）：GA102 单写
   ROP 的源头。96 词窗口表（0xf948=PLM 值 / 0xf960=FEAT 地址 / 0x81ee 终结符），
   fill=0x19c——结构与本项目 synth_ga102 金标逐位一致。
2. **pearlfortune/cmpunlocker v0.1.28 90hx-stockflow**（610.x）：同一张表
   （gadget 按 610.x 移位）+ **驱动侧 15 发实验补丁系列**（probe0/rejoin1-15/
   two-stage-booter/early-plm-handoff）。"stockflow" 是其驱动补丁流程命名，
   **不是多写载荷**——全部 20 次 PutU32 均为同一 V67 表。
3. **无多写类型**：网搜 + 全树 PutU32 搜索均未发现第二类载荷。

对 GA102 pivot 移植的意义（缺口收窄）：

- **walk gadget 角色可锚定**：0xd44（写器形）/0x1fce（推进形，三现）/
  0x84c8×2+0x8e18 / 0xd52 / 0x81ee（终结）——与普查的 popper 0x860、
  mov-sp 0x124 合并，GA102 文法推导有了骨架；
- **GADGET_ANALYSIS 的 580→610 gadget 移位表** = "文法逐 booter 构建不同"
  的又一实证——所有 per-die 文法必须钉 booter 版本（本项目钉 610.43.03 资产
  即天然对齐 pearlfortune 的 610.x 分支）；
- 剩余工作不变：census 语境验证 + 窗口文法重推 + 次级栈净空区（实机仪器就绪）；
- 附带收益信号：90HX 农场实测 Gen2 +12% decode（Reddit r/LocalLLM）——
  GA102 pivot+Gen2 同包的收益方向被第三方数据支持。

### recipes.c 六写链验证（2026-11-30 深夜，解释器回放定谳）

#### GA10x no-FLR 车道关闭（attempt B 系列 + B7，2026-11-30）

3060 台架在解锁全绿（B1-B4 四发全通，`unlock=true`）之后，围绕
no-FLR 交棒做了六发差分实验（六写/restore v1-v4），全部 Code 43，
最终 **B7 定谳：no-FLR 在 GA10x 架构性不可达**（B7 证据链在 legacy；**GSP 模式同测拒绝**，2026-12-10 台架业主补记——两模式均不接受）：

- 修复尝试链：载荷内 mailbox 清 → 载荷内 ENG_RESET → host ENG_RESET
  脉冲 → host CPUCTL halt —— 逐层全部失效。
- **最终判据（B7）**：`cleanup done: SEC2 CPUCTL=0x10 MBOX0=0x15`——
  CPUCTL 写落了但清 START 停不掉已发射的 heavy-secure 核心；ENG_RESET
  被 RESET 块 PLM 全锁（0xffffffff）+ ready 永不置位（HW bug 3419321）；
  运行中的固件以微秒级重写 mailbox 阶段码。
- **架构结论**：已发射的 heavy-secure SEC2 只能被 FLR（PCIe 层复位，
  低于一切 PLM）或断电停止。GA10x 车道的 FLR = 必需品。legacy 驱动
  接受 FLR 后的交棒态（B1-B4 4/4 + 解锁全绿），no-FLR 无需求侧。
- **多头收获**：(a) GA106 PL0 全可读（FEAT sweep 13/13，对比 TU106
  全 badf）；(b) small-WPR meta 在 ga102 可用（WPR2 verified 全链绿）；
  (c) 熔丝窗写 = PLM 免疫、任意地址落点实证（0x1480/0x1fa824/28/
  0x8203f0/0x820040/0x8200fc 全部落）；(d) 见证仪器化（loader 的
  pre-FLR `POST-BOOT: WITNESS` 行）+ 判别式六写（A1..A5 递增值 =
  走深签名）——B5 canary 6/6、B6 WITNESS 59/59 两个铁证由此而来。
- **生产**：ga102 车道 = FLR 模式 + 任意写车道（pivot ≤59 / six ≤6）。
  `	x-no-flr.txt` = 取证限定。30 系台架转入解锁应用验证阶段。
- **负控收口（B8）**：最大还原（44 门锁回冷值）+ FLR = 系统内正常 SS
  解锁（操作员确认）。机制图闭合：系统级 SS 解锁 = FEAT_PLM 翻转
  （heavy-secure、AON 过 FLR）+ 宿主侧 SS 写入（经敞开的门），与全部
  44 门冷值还原零干涉、与 FLR 零干涉——GA10x 解锁面 = 一扇门 + 两个
  选择器写，别无他物。

#### TU102 台架实测轮（attempt12-15，2026-11-30；meta 键控理论证伪）

recipes 六写的 TU102 上硅四连败 + stockflow 六写一击即中，随后 meta
键控假设被决定性实验证伪。最终幸存的分界线：

- **attempt12/13**（FF38-$r3 契约，fill 0xcbd/0x4a7 两版）：逐字节同型失败——
  mbox0=0x31 @sample0、签名 DMA 观测不到、SEC2 永不 HALT（5s 超时）、
  PLM 关闭（写 1 未发射）。两版 fill 同败 ⟹ fill 非变量。
- **attempt14**（stockflow 文法 6 写，3b39384c）：一击全绿——halted
  mbox0=0、PLM=0xffffffff、SS0/SS1 live、CANARY intact、免 FLR、原生
  GOP 重建后 unlock intact。
- **attempt15（meta 键控理论证伪）**：控制词 EXP-D2（recipes + 4 低区
  控制词，bbc2b8fb）同型失败 → 控制词理论出局；金标 b0ec9029 +
  driver-exact 大 WPR meta（layout 88 MiB driver-exact 确认部署）=
  **同型死亡** → 键控假设出局；且 10w stockflow 在大 WPR 下 = 绿。
  **幸存分界线 = 是否 pivot 逃离窗口**：今日所有活载荷（10w/6w
  stockflow，两 meta 下）写 1 后立即 pivot 到 C100 空区；所有死载荷
  （金标/recipes×3，两 meta 下）在 FF50-FFFC 窗口内向上爬。解读 =
  本机 booter 派发点的活栈比窗口内帧假设的深，上爬帧的路由字与活栈
  碰撞 → 野跑 → 自旋；pivot 载荷躲开碰撞区。与 attempt3 时代（同一
  金标窗口内成功）的差异 = 派发栈深漂移，嫌疑 = loader 版本演进
  （#198 preload 路径移除后 SEC2 DMEM 初态不同）/booter 分支——定界
  需"真 meta 全流程 replay 建模"（已知缺口）。
- **结论**：TU102 实用侧 = stockflow 全覆盖且全今日实证（6 写
  attempt14 / 10 写 / 328 深度），**--gate six tu102 与金标文法的
  窗口内上爬在本机当日不可用**（FIELD-FAILED 警示已挂）；recipes
  缺项定界 = 深挖车道（真 meta 全流程建模）。30/40 系**不能外推**
  任何方向：ga102 recipes = kmod 生产级验证（其环境），但 GA102
  金标 2a0aa1f8 同为窗口内文法——I 盘首秀若同型失败，GA10x 车道
  也需 pivot 化，这是 I 盘头号观察点。

### recipes.c 六写链验证（2026-11-30 深夜，解释器回放定谳）

Zagitta gpu-unlock `kernel/gpu_unlock/recipes.c` 的 Petri Krohn 六写链
（本考察早前"无多写类型"结论的**更正**：多写类型存在，在 kmod 谱系，
不在 Windows cmpunlocker 谱系——两个生态的载荷类型并不互通）。对钉版
610.x 同构建 booter（image_size 60416 / patch_loc 0x8a10 与本项目资产
逐位同源）解释器回放：

- **ga102_v67 = 真**。六写全按链序穿过熔丝窗
  （FUSEADDR=addr / FUSEDATA=val / FUSECTRL=0x800000f2），走链以
  `reason=exit` 干净收尾（含 stock d100/d400 cleanup 两轮）。回归钉
  `tests/recipes6_probe.rs`（六写全序 + 无 0x47 毒标记 + exit 终态）。
- **机制**（比本项目 V67 文法更省的第三种 GA10x 文法）：
  ① 入口 = stock 签名尾声 `mpopaddret $r3 0x4` @ sp=0xFF3C——弹
  r3←0x6140（canary 指针）/r1←V1/r0←A1/pc←[0xFF50]=0x1110，落
  sp=0xFF54（本构建该尾声 = 0x1156 族；recipes 发布地址 0x686 在本
  构建不解码，疑为 Petri 构建标签差异）；
  ② 写体 = stock writer **中体重入 @0x1110**（`mov $r11 0x800000f1`
  起——跳过 prologue 与 0x1fce 参数洗牌，A/V 走 r0/r1 寄存器直递）；
  ③ 链 = 尾 0x1156 弹 r3..r0 + pc（步距 0x18），**弹出的 r0/r1 即
  下一写的 A/V**——自交付链，无需 popper/token/form 三件套；
  ④ canary = 均匀性攻法的自然形：r3→0x6140，r9 == [r3]（填充常量
  级）；⑤ 容量恰 6（0xFF54+6×0x18=0xFFE4，第 7 帧需 0x1000C 越顶）；
  ⑥ 清理 = 0x576b（SE/CSB 握手）→0x84c8（r10←r0=3）→0xd52→0x81ee。
- **AD102 移植（fwmap 版）= 按发布即坏**。入口 0x1e02 在本构建是
  $r6 形 popper（pc@[sp+0x20]）——"帧布局不变"的假设不成立，走链
  pc 落进 plant 值词、第 2 步 0 解码死（回归钉同样入
  recipes6_probe：断言其保持死态）。AD102 六写需从 0x256F/0x25C4
  writer 本体重新推导（中体重入点 + 入口尾声 + 偏移三件都要重配）。
- **对本项目车道的影响**：GA10x in-window 容量改写——`synth_ga102`
  文法（popper/token/form 链）= 2 写，recipes 文法（中体直入）=
  **6 写**；>6 仍走基座 pivot 车道（bisect 钉 59）。TU102 六写版
  （0x10b9 入口 + 0x7ea4 干净交棒尾）与本项目 10 写 no-close 链
  并存：kmod 批量语义（写表按 6 一组、末项重复填满）值得在
  loader 侧对比验证。
- **"驱动不接受"的定位**：载荷机制回放为真 → 拒收不在 payload。
  attempt11 门形态判据（门态不门控驱动接受）+ Turing 小 WPR 实证
  指向接受侧=驱动车道/WPR 几何/写表内容，30 系台架（I 盘
  depth59/3w 件）正是回答它的实证路径。

TU102 上 pivot = stockflow 文法 + pitch 栅格拼接，实机定谳 328 写全火
（attempt9/10）。移植到 30/40 系的四个前提逐 die 审视：

| 前提 | TU102（现役） | GA10x（30 系） | AD10x（40 系） |
|---|---|---|---|
| 溢出原语（签名 DMA 长度无界） | ✓ | ✓（V67 链同洞，ga102/ad102 金标即证） | ✓（同） |
| 明文可查（census 输入） | ✓（TU=#6 族 key 已破） | ✓（GA=#37 族 key 已破） | ✓（明文已在库） |
| pop-many gadget（mpop 宽 pop） | ✓ 0x5FF `mpopaddret $r6 0x4` | ✓ 0x860 同形（+$r8 popper 0x7a1） | ✓ 0x1939 `mpopaddret $r7 0x10`（+$r6 0x1e02 等） |
| `mov $sp $rN`（栈重定） | ✓ 0x64EC（$r6 直连） | ✓ 0x124，仅 $r9 形 | ✓ 0x124，仅 $r9 形 |
| r9 装载路径（$r9 形 mov-sp 的前置） | —（不需） | ✓ `mov b32 $r9 $r10` @0xee1 等（r10 由 token gadget 装载） | ✓ 同（多处） |
| 次级栈净空区 | DMEM C100-FF10（stockflow 参照锚定） | 需查 GA102 booter 低位存活集（canary 0x6140 同址、meta 工作区不同布局） | 同左 |
| 参照工件 | CMP50 stockflow patch（159 词全解） | **有（2026-11-30 考察更正）**：bendy2 V67（580.159.03 实证）+ pearlfortune cmpunlocker 90hx-stockflow（610.x，96 词表与本项目 ga102 金标 2a0aa1f8 逐位一致——金标即此谱系产物）；均为单写 V67，非多写类型 | 无 |
| 现行写数需求 | — | 1 写（PLM flip）+ host SS×2 | 4 写（bar1-64g 四写链） |

**结论分层**：

1. **可行性 = 高（2026-11-30 普查升级）**。普查（all-offsets dis，四 die
   同日完成）：GA102/AD102/TU116 三 die 的 pop-many 与 mov-sp 双原语俱在，
   且 r9 形 mov-sp 的装载路径闭合（popper 载 r0..r8 → token 载 r10 →
   `mov b32 $r9 $r10` → `mov $sp $r9`）——pivot 序言比 TU102
   多一帧，模板机制可直接吃。TU116 的 `mpopaddret $r6 0x4` 甚至与
   TU102 同址（0x5FF，booter 代码布局同源）。剩余缺口收敛为：
   census 候选的语境验证（composite walk-depth，TU102 五模普查同一工序）+
   文法重推（窗口形状/步进/gadget 序列逐 booter 构建不同——TU102 的
   159 词表是现场工件复刻得来的捷径，GA/AD 没有对应工件，要走
   第一性原理推导）+ 每 die 次级栈净空区定位（实机仪器就绪）。
2. **收益 = 低到中**。GA10x 现行 1 写 + host 补写已闭环，328 写买到的是
   单载荷完整事务（PLM+SS+Gen2 策略+标记同包，去掉 host 补写依赖）与
   研究探针（L2/TPC 域一次引导普查），不是解锁必需；AD10x 的 bar1-64g
   四写 + CYA/CFG 同包化是**真收益**（现在分载荷/分引导）。
3. **成本 = 每 die 数周级**（census 1-2 天、文法重推+回放 3-5 天、实机
   阶梯 1 轮）。
4. **优先级建议**：若立项，先 **TU11x**（同为 Turing 文法族、判别价值
   最高——#246/#280 的 legacy 格 + WPR2 态方向；TU116 booter 几何不同
   但 census/文法工作与 GA/AD 同量级）→ AD102（bar1 同包化收益）→
   GA102（收益最薄）。CMP50 教训适用：每 die 的约束下界（栈下溢边界
   类注释）必须先从该 die 的参照材料里找，不要在缺下界的模型下判死。

## AD102 pivot 重考察收案：四墙结构证明 + 零写 dive 探针（2026-11-30，40 系台架就位触发）

40 系实验环境到位，AD102 pivot 从"设计稿不立项"状态重开。本轮用
`nv-uefi-re` 明文 + interp 全轨迹回放把设计空间走完，结论：**AD102
pivot 维持关闭，但从"原语缺失"升级为四条独立的结构性死墙**；考察
副产品 = 一个可实机的零写走链健康探针（`--gate dive`；CLI 已退役——AD 指令不对齐，尝试无效，结论保留为考察记录）。

### 0. 前提复核（census 重跑）

- `mpopaddret` 全 imm 域（all-offsets 去重）：负 imm 唯一 =
  `mpopaddret $r11 -0x57` @0xCD5（另有字节级同型副本 @0xBD5，同 imm
  无增益）；其余全正向（$r3/$r1/$r0 0x4 族 + $r8 0x8-0xc8 族）。
  大 |imm|（IMM16SOFF ±0x8000 编码）= 0——GA102 的 -0x1344 单跳在
  AD102 不存在。
- `mov $sp $rN` 全镜像唯一 @0x124（sec_plain 0x24）：真指令边界
  （`mov $r9 0x10000; mov $sp $r9`——booter 早期 init 的栈顶初始化），
  但续流 0x27..0x6A 是 0x44 字节数据表（全 `???` 未定义编码）——
  进入即死，假阳性判定维持。
- `add $sp $rN` = 0；`ld $r15 D[$sp+X]` 命中全为 crypto 数据读（旧判）。

### 1. cycle 文法全轨迹钉死（trace 实证，四写链 pc/sp 全程）

入口 pc=0x33FC sp=0xFF40：token（$r2 形 pop：r0 槽=V@[T+8]、route@[T+0x10]）
→ popper 0x21B2（r10←r0=V；canary r15←[sp+0x10]；pop r3..r0，A 走 r0@[W+0x20]；
route@[W+0x18]）→ token（r11←r10=V，r10←r0=A）→ writer 0x256F @X+0x20
（写 FuseWindow←(r10,r11)；mpush 存 r0=V_{k+1}；canary save @[E-4]；
尾 0x25C4 pop r0=V_{k+1} 还原；pc←[E]=form route）→ form 0x7A02 @X+0x10
（canary r15←[sp+4]；r10←r0=V 还原值；pop r0←[X+0x10]=A；route@[X+0x18]）
→ token → writer……**cycle pitch 0x24，槽位表**（X=A 槽）：
A@[X] / form-canary@[X+4] / 0x33FC@[X+8] / V_{k+1}@[X+0x14] /
0x256F@[X+0x1C] / 0x7A02@[X+0x20]（= writer 入口 sp 词 = 尾 route，
"尾 route = 入口 sp 词"对所有 gadget 成立）。补全段：writer-4 尾 →
form @FFF0 → 0x31B5 @FFFC（canary save @[E-4]=[FFF8] 覆盖 form route
词——已消费，良性；r11←r10=marker；publish I[0x1000]；尾 pop pc←[E]
=0x771E）→ DMEM 全擦 + exit。

### 2. 四墙（每条独立致死于多写拓扑）

梯子机制（trace 验证）：`mpopaddret $r11 -0x57` ≡ pop r11..r0（12 字，
r9/r15 不可及）→ sp += 0x30-0x57 → **pc←[sp-0x27]**（落点词）；净步距
-0x23，落点序列 L_k = L_1 - 0x23(k-1)，mod 4 相位循环 1→0→3→2。

1. **gcd(35,36)=1 扫频墙**（杀 form/token/writer-landing + 栅格）：
   落点步距 35 与 cycle 节距 36 互素 → 多跳梯子的落点扫遍全部 36 个
   字节类；致命类（V 槽字节、三条 route 词）不可全避。实测逐拓扑：
   form-landing 死于 m=1（落点恒在 cycle-1 字节 31 = writer-route MSB
   + form-route 低 3 字节 → form-route 被迫 = 0x?000_0cd5 → 唯一解
   0xCD5 再臂 → pitch-5 相移 → A 值被迫 ≈0x000702xx）；token-landing
   死于 m=2（V 槽低字节被迫 0xd5/0x0c）；writer-landing 死于 j=3
   （token-route MSB 字节类）。
2. **helper 陈旧性墙**（杀 writer-chain pitch-0x1B 自传播）：writer
   gadget 每次调用的 0x2529→lcall 0x7b0c 链在 [E-0x20] 留陈旧返回址
   0x253a（bytes 3a 25 00 00），与下一跳落点 [E-0x1F] 的字节 0..2 重叠
   → 落点被迫 = 0x00000025/fill 变体 = 无效 pc。fill 常量无论取何值
   都无法同时满足 canary 均匀性与落点字节（0x256F-fill 修落点 MSB 但
   byte0 仍 25/6f 错位）。
3. **mov-sp 假阳性墙**（旧判维持）：唯一 `mov $sp $r9` 续流为数据表。
4. **对齐替代缺席墙**（旧判维持）：$r15 形 popper 0、ld $r15 恢复形 0。

GA102 为何活着：它的 -0x1344 popper 是**单跳且全对齐**（-0x1344 ≡ 0
mod 4，落点 0xE674 ≡ 0），落点只有一个、无扫频；AD102 的唯一负跳
-0x57 ≡ 1（mod 4）强迫多跳且相位漂移——两 die 的差异 = "有没有大
|imm| 单跳原语"，这就是普查表那格的全部含义。

### 3. 副产品：零写 dive 探针（`--gate dive`，CLI 已退役，FIELD-UNPROVEN 待实机）

考察中发现的 fill=0xCD5 自传播性（每个 fill 词都是合法落点）不可用于
栅格（墙 1），但给出了台架仪器：**入口复刻四写形状（FIELD-PROVEN 的
dispatch 契约），token route 劫持 0xCD5，在任何 PRI 写之前下沉 N 跳**
（显式落点种值，fill 保持 0x19C——发散 pc 落在可观察自旋而非野跑），
终点 form-介导补全（hop 的 r0 pop 交付 marker → form 修 r15/r9 canary
对 → 0x31B5 publish I[0x1000] → 0x771E 全擦退出）。

**判据 = mailbox 0 收到 0x67b00001 且零 fuse-window 三联** = 签名 DMA
溢出、ROP 入口、-0x57 步距、非对齐 pc 取指全部硅上成立；跳数即
stack-underflow 下界仪器（CMP50 教训：每 die 下界必须实测）。实现
`synth_ad102_dive(hops)` + chain_replay 回归（hops=2/8/40/100/457 全绿：
exit 干净 + 零 PRI 写 + marker 发布；457 跳落点恰 0xC100 = TU102 先验
下界）。三个回放期修复入档：hop 的 12 寄存器 pop 会覆 r9（r15 不可及）
→ canary 对失衡 → form 必须先行；form 的 canary 词 [L_f+8] 处于非对齐
相位（读值 ≠ fill）→ 显式种对齐常量；0x31B5 尾弹 pc←[自身入口 sp 词]
（stock trace FFFC 实证）。min hops=2（completion 不得覆盖入口窗口活词）。

### 4. 40 系台架包（.ad10x-bench/，未点火，门控照旧）

| 件 | sha256 前缀 | 角色 |
|---|---|---|
| v67-ad102-four-plm.bin | 44c36b2d | 生产件：逐字节复现金标（SS 解锁四写链） |
| v67-ad102-six-witness.bin | 5341363d | 容量验证件：六写判别式（0x1480/0x1484/0x1488 递增值） |
| v67-ad102-dive40.bin | b55947f5 | 首发安全探针：40 跳（落点 0xF33B，浅）零 PRI 写 |
| v67-ad102-dive457.bin | e25f6da0 | 下界探针：457 跳（落点 0xC100 = TU102 先验） |

台架序列：① ssdiag 冷采样 + 身份钉死（PCI vendor:device + ROM hash）；
② dive40（零写，最安全首发——只验证攻击面不碰任何门）；③ four-plm
（生产解锁）；④ six-witness（容量上界实测）；⑤ dive457（下界测定，
可选）。首秀前注意：40 系新机 = 新 GOP/新 ACPI 路径，loader 载具问题
（GOP 断连/交棒）与 payload 无关，首用 tx 载具按 H/I 盘同流程。

### 5. 40 系首发判读（2026-11-30 晚，AD107 10de:28e0 = G614JV + 4060L，docs/evidence/ad107-28e0/）

用户在 G614JV 笔记本台架（MUX 独显直连，**AD107 die**，chip-id 0x197000a1；4060L）直接点燃
six-witness 判别式链：**三证全中**——SEC2 mbox0=0x67b00001（stock
marker = 六写全序 + 发布 + 干净退出）、pre-FLR WITNESS
0x1480/0x1484/0x1488 = 0xc0de0103/04/05（写 4-6 落地且 PL0 可读）、
failure-path unwind 干净（签名复原 + emergency FLR + 正常链入 Windows）。
loader 的 unlock=false = 预期非事件（判别式载荷不含 PLM flip）。

判决前置修正：真解锁（four-plm）此前已在 AD106 die 三台硅上成立（ad106-asus-z790 unlock1/2/3、ad106-4060ti-desktop、ad106-2805-nuc13，plm_open=true），无需重试——本首发补的是 **AD107 die 域宽**。两个超出新判据的收获：① **AD10x = family-portable 实证**——AD102 抽取
资产 + AD102 文法 synth 在 AD106 die 全链绿（scrub → FWSEC small-WPR
→ WPR2 verified → booter fired → 六写 → marker），宪法 §9.1 的逐芯片
几何在 Ada 家族内以 family 粒度成立；② **六写车道 FIELD-PROVEN**
（Ada 首例硅证据，此前仅 GA102 有）。witness 块 0x1480 族 AD106 PL0
可读（同 GA106 反 TU106）。冷基线全记录入 evidence README
（FEAT_READOUT_1=0x00410080 非零 = 出厂限速在位，解锁目标成立）。
本机 BAR1 已被固件开到 8G 支持上限（size_idx 13），bar1 车道无增益。待补打：dive40/457（走链健康 + 下界测定；-0x57 语义与非对齐 pc 取指的硅上判决）。附带归档：native GOP 跳过后内屏亮度卡 100%（brightness-gop-skip-OBSERVATION.md，对照 B 站联想卡 0%，handoff craft 车道首条 MUX 笔记本代价实测）。

### 6. dive 双发判决：对齐墙（第五墙，硅执行级）+ 深度仪器失效（2026-11-30 深夜，docs/evidence/ad107-28e0/dive-verdict-FIRSTHOP-DEAD.md）

dive40（落点 0xF33B）与 dive457（落点 0xC100）**同型同点死亡**：HALT
轮询 5s 超时、`CPUCTL=0x00000000`（无 HALT 标志的故障停机）、
`MAILBOX0=0x35a57000`（WprMeta 原封 = marker 从未发布）、
**`EXCI=0x00acd59c`**。两发死在同一点 = 第一跳，457 跳从未出场。

定谳（EXCI 指纹）：对齐掩蔽假设下硅从 [0xFF58] 取 pc = 字节
[9c,d5,0c,00] = 0x000CD59C——与 EXCI 低三字节逐位族匹配（byte2 差
flag 位）；wild pc 越出 IMEM → 取指故障 → 故障停机。替代解释
（imm 无符号误解码 → 相位读 fill 0x00019C00 类）与指纹不匹配，排除。
**本硅 falcon 从 DMEM 取 pc 按 4 字节对齐掩蔽——步距奇数（-0x27）的
唯一负跳原语，落点天生非对齐，硅上连一跳都执行不了。**

- **第五墙（对齐墙）**：在四条设计墙之前生效——AD102 族 pivot 关闭
  升级为五墙终局（四设计 + 一硅执行）。ROP 设计规则新增：帧链 pc 词
  必须 4 对齐（四 die 所有 FIELD-PROVEN 链全部对齐链 = 这不是巧合）。
- **深度下界仪器 = 原语级失效**：40 跳浅版同死，下界测定在本原语下
  不可达（对齐落点的下降原语不存在）。CMP50 教训的"缺下界"问题在
  Ada 保持未知且已知不可用梯子测。
- **安全模型成立**：两发失败零 PRI 写（mailbox 未动、门全冷），FLR
  干净收尾，Windows 正常链入。
- per-family 残余：GA100/TU102 等的取指对齐行为未实测（同架构预期
  同掩蔽）。
- 附带发现（已修）：超时 unwind 缺 `stock signature restored`（宪法
  §9.5 在 HALT-wait 分支未执行）——tx_booter.rs:710 `?` 直传绕过
  tx.rs 恢复块；两 fire 分支已补 restore-on-propagate。
- 附带修复（失败 handoff 重建，见 §7）。

### 7. 失败 handoff 补 native-GOP 重建（2026-11-30 深夜，操作员两问触发的行为修正）

**问**：紧急停机后缺 native-gop 恢复走暗交棒是刻意设计吗？CSM 用户走到紧急停机不恢复会出问题吧？

**判读**：半刻意。NVIDIA 重连跳过 = 有据设计（三失败形态 #105/#55/R7000
实证族 + 公理"错误重连不如不连"）；但失败 unwind 提前 return 绕过了
native-GOP 重建块——**重建是 merge 后的默认行为，失败 boot 静默不跑**
= 实现缺口非设计决定。代价已实测：G614JV 的 100% 亮度锁死正是失败
boot（six-witness EIO）。CSM 上更尖锐：**重建本来就是 CSM 类的唯一
安全恢复**（generic ConnectController 在 CSM 挂死，#107）——失败路径
跳过它 = CSM 失败 boot 全盲（BiosVideo 断开 + FLR 清场 + 零恢复），
而 CSM/矿卡受众恰是研究载荷失败率最高的人群。

**修复**（main.rs 失败处理器，紧急 FLR **之后**——卡是全新重置态 =
GOP init 的 native 级初始化面）：失败路径补跑同款 `gop_native::recover`
（`reconnect = off` 臂仍最优先；重建自身公理兜底：内部失败即保持 boot
原样交给 bootmgfw）。claim 的 gop_seen/attrs 上下文在失败路径已不可
得 → 混合接屏机型付 ~2s 的 no-child 空试（#261：无害 SUCCESS-without-
child）。EBUSY 拒绝路径保持暗交棒（刻意：无 FLR、无 MMIO 写、显示
引擎从未离开 boot-GOP 态）。§9.5 签名恢复缺口同批已修（上节）。

### 8. TU116 pivot census 定谳：四路关闭，？ = 0（2026-11-30 深夜，16 系台架卡就位触发）

16 系实验卡就位，TU116 pivot 按 AD102 同工序普查 + 算术定界。结论：
**无需实机探针即关闭**，`--gate pivot` 对 tu11x 硬拒：

| 路 | TU116 census 事实（all-offsets 全偏移去重） | 判决 |
|---|---|---|
| `mov $sp` 载具（TU10x stockflow 的唯一搬运原语） | **0 处**（TU102 有 9 处） | 死——FIELD-PROVEN 的 CMP50 架构在 TU116 无载具 |
| 大 \|imm\| 单跳（GA102 -0x1344 类，IMM16SOFF ±0x8000） | **0 处**（最大 \|imm\| = +0x88） | 死 |
| 负 imm 梯子（下行） | 仅 3 例：`$r11 -0x57` 净 -0x27（≡1 mod 4）@0x6e9a、`$r11 -0x31` 净 **-1**（≡3）×3、`$r11 -0x21` 净 +15（≡3，实为上行） | 死——全部奇净步距。对齐墙类（AD107 硅证 pc 取指 4 字节掩蔽；TU116 未实测，同核预期同掩蔽）；且净 -1 = gcd(1,0x18)=1 **全字节扫频**，即使取指容忍非对齐也独立致死 |
| 对齐正步距 + sp wrap 上行 | 全部对齐（净 +8..+0xAC），但跨 0x10000 的落点必落在非控区 [0x000,0x600)——单跳清空该区需净步距 ≥ 0x604，普查最大仅 0xAC；wrap 语义本身未证 | 死——**无需先证 wrap：即使良性 wrap，梯子也到不了控制区**（DMA 覆盖 0x600..0x10000，落进非控区即取指死亡） |

per-family 残余同 AD102 判决口径：对齐掩蔽 = falcon 核微架构行为，非
Ada 特有——AD107 只是首个硅上实测点（dive 探针存在的理由恰是 AD10x
只有奇步距负跳原语）；TU102/GA102 的 FIELD-PROVEN pivot 从未触题，
因为它们的搬运原语天然对齐（mov $sp r6=0xC100 / -0x1344 ≡ 0 mod 4）。
四 die 所有 FIELD-PROVEN 链的帧链 pc 词无一例外 4 对齐。

**副产品 = TU116 six（recipes 直入文法）落地**：TU102 v3 派发契约逐
gadget 形状核对（body 0x10b9 / shuffle 0x1f89 / 清理入口 0x1bdc =
TU102 0xccb 同形 / writer 尾 0x10ff 同形——TU10x 金标只差 park 一词的
结论成立到 six 全链）；唯一真分叉 = 完成段：TU116 的 0x7ea4 是无关码
（`mov $r1 -0x70; ???`），0x7e9a 是 TU102 park 的双胞胎（`r0←r10; lbra 0x7eaa`）
但它是 TU116 版 stocktail（跳过 `0xD66`/`0xCCB`/`0xD27` 整段释放）。**2026-12-03
起 synth_six_tu11x 改继承 TU116 stock 完成块 `0x7E62`**：frame 6 pc 落 `0x7E62`，
块首 `lcall 0xD66` 把 sp 自降到 `0xFFDC`（D66 的 0x24 帧在 DMEM 顶内闭合），
随后原生 `0x8E04`/`0x8E18`/`0x8E08` 释放 → `0xCCB` 成功直落 `0xD27` →
`0x1BDC` → `0x1CDD` → `0x7EC6 exit`；旧 Cascade（exit `0x7e9a` + 种 3
@0xF9F8）退役。replay probe（TU116_image_dbg[..0x100]+sec_plain 拼接，
配方字节级验证自 TU102 run == img[:0x100]+sec）：**7,337 步 exit 干净、
六写全序、78 IO**（chain-replay 须 seed `0x8e04=1`，`falcgen sim --family 16
--param 0x8e04=1` 复现），四族 8 probe 全绿。FIELD-UNPROVEN：16 系硅上零轮次；
[分析](six-terminal-inheritance-2026-12-03.md)。

16 系矩阵：**传统 2 写**（e33c2c23 金标，0x7E62 stock 终端修复；原 c79208ac park 尾缺 D27 释放、OS 全拒；**2026-12-09 现场回卷**：e33c2c23 在 TU117 1f83 上 hash 核对通过、booter 5 s 不 HALT（`0x840100` bit4 超时）→ loader ETimeout、原厂签名复原、原厂态交棒——stock 完成段的读型 service doorbell 在 pre-driver 窗口饥饿，单字修正在 TU11x 硅上不成立）/ **four-d27 写型 release 探针**（2026-12-09：第一轮 0.3.2 的 FF40-$r2 入口派发未开火——`mbox0=0x47`、`plm=0xffffff8f`、不 halt，`__stack_chk_fail` 自旋，与 TU106 round #4 同签名；sim 盲区 = `detect_lane` 对 FF40 硬编码 r3=0x6140，现改为 `w(0xF938)` 并默认复现；0.3.3 重锚场证 **$r3 入口** + `0xD27` 两笔 fire-and-forget submit → `0xCBD` → `0x1CDD` → exit，跳过 D66/CCB 读；two-d27 `a09fd699` 与 e33c2c23 写集逐字相同；全读饿死 sim 绿 667 步，FIELD-UNPROVEN）/ **six 6 写**（replay 绿，
台架待首秀——判别式先行，同 AD107 惯例；#246/#280 交棒 caveat 是
SS 门链的头号观察点，six-witness 零门写不受影响）/ **pivot 0**。
