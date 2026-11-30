# dive 双发判决：梯子死在第一跳——对齐墙（2026-11-30 晚）

## 发与失败签名（两发逐字节同型）

dive40（落点 0xF33B，浅）与 dive457（落点 0xC100，深）**同型同点死亡**：

```
poll timeout: reg=0x840100 mask=0x10 expected=0x10 budget_us=5000000
BOOTER forensic: CPUCTL=0x00000000 MAILBOX0=0x35a57000 EXCI=0x00acd59c
transaction failed: ETimeout { tolerated: false }
```

- `MAILBOX0=0x35a57000` = loader 发布的 WprMeta 地址原封未动——payload
  的 marker 从未发布（dive 设计只在 N 跳终点发布）；
- `CPUCTL=0x00000000` = 核心停止但**无 HALT 标志**（成功形 = 0x10）——
  硬故障停机，不是优雅 halt；
- `EXCI=0x00acd59c` —— 异常指纹（见下）；
- 两发死在**同一点**：dive457 的 457 跳根本没轮到出场——第一跳就死。

## 死因定谳：EXCI 指纹 = 对齐掩蔽的相位误读

梯子第一跳落点 L₁ = 0xFF59（≡1 mod 4，不可选择——步距 -0x27 是奇数，
入口 sp=0xFF80 由 writer 尾固定）。整条走链在 L₁ 之前全部 4 对齐
（入口窗、[FF7C] 劫持词、hop-1 的 12 寄存器窗 [FF80..FFB0]）——L₁ 的
pc 取指是全链**第一个非对齐访问**。

指纹比对：对齐掩蔽假设下，硅从 [0xFF58] 取 pc = 字节
[9c, d5, 0c, 00] = **0x000CD59C**；EXCI 锁存 **0x00ACD59C** ——低三
字节逐位族匹配（byte2 差一个 flag 位），wild pc ≈ 0xCD59C 越出 64KiB
IMEM → 取指故障 → 核心故障停机。替代解释（-0x57 imm 被硅按无符号解码
→ sp 上爬到 0xFFB7 → 相位读 fill = 0x00019C00 类）与指纹**不匹配**，
排除。结论（高置信度）：

**本硅的 falcon 从 DMEM 取 pc 按 4 字节对齐掩蔽——落点词在 ≢0 mod 4
时读的是相位漂移字节，梯子必死在第一个非对齐落点。**

留一个残余不确定度：pc=0xCD5 正确取到但 IMEM 取指按 2/4 对齐掩蔽
（0xCD5 是奇数地址，连 2 对齐都不满足）也会以同签名死——两条路的
净结论相同：**奇地址执行在本硅不可达**。EXCI 指纹偏向 DMEM 掩蔽。

## 判决含义

1. **对齐墙 = pivot 关闭的第五墙（硅执行级）**：此前四墙是设计级
   （gcd 扫频、helper 陈旧性、mov-sp 假阳性、大 |imm| 缺席）——本墙
   在它们之前生效：唯一负跳原语的落点天生非对齐（步距奇数），硅上
   连一跳都执行不了。AD102 族 pivot 关闭升级为五墙终局。
2. **dive 深度下界仪器 = 原语级失效**：40 跳浅版同死，下界测定在
   本原语下不可达（对齐落点的下降原语不存在——唯一负跳步距为奇）。
   CMP50 教训的"缺下界"问题在 Ada 上保持未知，且已知不可用本梯子测。
3. **安全模型全程成立**：两发失败**零 PRI 写**（六写首发已证 walk
   入口正常，死点在梯子；mailbox 未动、门全冷）——失败被 FLR 干净
   收尾，Windows 正常链入。
4. **架构事实（新，全家族相关）**：本硅 never tested 非对齐 pc 字
   直到本双发；四 die 所有 FIELD-PROVEN 链（TU102/GA102/AD106/AD107）
   全部是对齐链——这不是巧合，是约束。ROP 设计规则新增：**帧链的
   pc 词必须 4 对齐**。
5. 对齐语义 per-family 未测：GA100/TU102 等 booter 的取指对齐行为
   可能不同（同为 Falcon 架构，预期同掩蔽，但未实测）。

## loader 侧附带发现（需核查）

超时 unwind 路径缺 `stock signature restored` 行（对照 EIO 路径
six-witness 失败有该行）——宪法 §9.5 的"FLR 前必须恢复原厂签名"在
HALT-wait 超时分支疑似未执行。FLR 后 SEC2 全复位使风险窗口趋零，
但不对称性应修（tx_booter 超时分支补 restore）。
