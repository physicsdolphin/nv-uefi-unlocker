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

## L2（修复版）：stock 终端重定位

body 末帧后接 **token 载具帧**（r0=0、pc=stock token 0xCBD——stock 末帧
同形）+ **尾块 0x70 字节副本**（级联数据 sp 相对、可重定位）——终端流与
stock 逐字节同构，自毁停机路径保持。byte b2eeed9f。
