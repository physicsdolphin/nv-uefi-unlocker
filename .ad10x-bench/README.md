# 40 系（AD10x）台架包 —— 2026-11-30

生成：`tools/falcgen`（钉版 610.43.03 资产，第一性原理 synth）。
全部 FIELD-UNPROVEN 除 four-plm（逐字节 = 金标 44c36b2d，gpu-unlock-bar1
八卡同谱系）。**实机点火走里程碑门控 + 用户显式确认（宪法 §10）。**

## 首发序列（每发一记录，evidence-as-commits）

| # | 件 | 预期读回 | 失败语义 |
|---|---|---|---|
| 0 | ssdiag 冷采样 | PCI ID + ROM hash 钉死；FEAT 簇/PLM 冷值 | — |
| 1 | v67-ad102-dive40 | mbox0=0x67b00001，**零 PRI 写**；PLM 全冷 | mbox=0 → DMA/入口死；mbox=0x47 → canary 失败；mbox=0x19c 级 → 落点相位问题；永不 HALT → 落点越界 |
| 2 | v67-ad102-four-plm | mbox0=0x67b00001 + FLR 后 FEAT PLM 可写 + SS0/SS1 host 写生效 | 同上分类 |
| 3 | v67-ad102-six-witness | 0x1480/0x1484/0x1488 = 0xC0DE0100..105 六连（走深签名） | 同上 |
| 4 | v67-ad102-dive457 | 同 #1；#1 过 #4 死 → 下界在 F33B..C100 之间（二分） | — |

## 身份钉死（宪法 §5）

首采必须记录：PCI `vendor:device`（期望 10de:26xx/27xx 族）、ROM hash、
板卡 SKU。换卡/换 ROM = 拒绝继续。payload 目标 = AD102 族 booter 几何
（钉版 610.43.03 gsp 抽取）；AD103/AD104 die 若 booter 不同构，需先重抽取
重审计（宪法 §9.1 逐芯片几何），six/dive 件不得跨 die 直用。

## 已知开放项

- -0x57 的硅上语义与非对齐 pc 取指 = dive 探针本身就是判决实验。
- 六写链判据寄存器用 0x1480 族（GA102 实证地址）；AD102 上的对应 witness
  地址若不可读，改用 FEAT_READOUT 或其他 PL0 可读寄存器重生成。
- dive 永不 HALT 的分支：栈下溢硬件陷阱（CMP50 先验 0xC000）——下界
  测定的意思就在这。

## 首发结果（2026-11-30 晚）

#3 six-witness 已打：**三证全中**（mbox0=0x67b00001 + WITNESS
0xc0de0103/04/05 + 干净 unwind）→ 六写车道 FIELD-PROVEN，AD10x
family-portable 实证（AD106 die，10de:28e0）。证据与冷基线：
docs/evidence/ad106-28e0/。loader 的 unlock=false/EIO = 预期非事件
（判别式件不含 PLM flip）。

下一发：**先把 four-plm.bin 内容恢复为 -golden 副本**（本次为让选择器
拾取，该文件名装的是 six-witness 字节），再打真解锁件。dive40/457 可选。

## dive 双发结果（2026-11-30 深夜）

dive40/dive457 **同型同点死亡**（第一跳非对齐落点，EXCI=0x00acd59c
指纹 = 相位漂移误读）：硅 pc 取指 4 字节对齐掩蔽 → 奇步距梯子不可执
行。零 PRI 写安全模型全程成立（两发门全冷，FLR 干净，Windows 正常）。
判决 + 指纹分析：docs/evidence/ad107-28e0/dive-verdict-FIRSTHOP-DEAD.md。
six-witness 判据不受影响（标准 cycle 文法全对齐）。`--gate dive` 已标
FIELD-FAILED + deprecated（未来 booter/他族取指语义未测时保留）。
