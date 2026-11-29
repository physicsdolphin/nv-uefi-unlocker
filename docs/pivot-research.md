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

## 5. 结论与门控（2026-11-30 实机后更新：**TU102 pivot 关闭**）

**实机判决（4 发，TU106 台架，docs/evidence/tu106-1f07/pivot-attempts/）**：
split-1 / L1(split-2) / L2(stock 终端重定位) 三发 + stock 基线。三发 pivot
同签名失败——walk 死在 jump 层；stock 基线解锁成功且 BOOTER-DIRECT 采样
逐字相同（dma_landed=false = #14/#90 已证假阴性，采样器不可作判据）；
pivot 正确失败模式（无 halt）由 park 载具误设引发（已修为 stock 终端
重定位，仍超时）。

**根因定谳（离线复核 + 实机互证）**：两发 pivot gadget（0x83da/0x4f21）
均为 **mid-entry 非指令边界**，而 stock 已证 gadget 集全部 canonical 边界
——mid-entry 对齐下 silicon 解码与 envydis 表不一致（或 prod 字节不同），
**mid-entry gadget 不迁移 prod**。canonical 边界约束下的补查：
canonical 大 \|imm\| mpopaddret = 0、canonical 负 imm mpopadd 族 = 0、
canonical 净负成本 ret-frame 复合 = 0、mov \$sp 类仅死端区、
add \$sp ret 形 = 0——**TU102 sp 下移无 canonical 载具，pivot 关闭**。

- 2/1/4 维持为 Turing 终局容量（stock 文法的 sp 单调向上是硬属性）；
- synth --pivot 保留（工具链资产；canonical-gadget 约束已可离线编码：
  pivot gadget 必须 canonical 边界 + 大 \|imm\|——TU102 无解即工具给出
  硬拒）；
- GA102（36 个大 imm 候选）的 canonicality 未查，需求低位；
- 该判决不改变唯一剩余理论路径（pivot 另一套 ROP 架构/FLR 多发，研究档）

方法学注记：本轮全部结论由 census/composite/编码审计产出——同一工具链此前
判定"普查+复合=零变量操作数写复合"（stock 文法内 2/1/4 的依据）；pivot 的
发现恰好展示了那条判定的边界：**stock 文法内无解 ≠ 无解**，sp 改写类在
mpopaddret 帧角色里以"帧终结符"形态一直存在，只是此前未按 pivot 语义审计。
