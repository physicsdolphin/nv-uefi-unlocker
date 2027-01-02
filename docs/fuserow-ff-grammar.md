# fuserow appendable-FF 记录文法：十卡六 die 复验（2026-11-30）

> 对端（JeusChrit/B 站）给出的一组**可证伪先验**，本仓用自有归档逐条检验。
> 全程未接触任何泄露的 NVIDIA 内部寄存器头文件或其 JSON 派生：所有数字来自
> `docs/evidence/` 里的物理行捕获与 `reference/ga100-fuse-re` 的公开产物。
> 姊妹篇（IFF op 流）：[evidence/fuserow-iff-grammar/README.md](evidence/fuserow-iff-grammar/README.md)。

## 一、先验与判词

| # | 对端先验 | 判词 | 证据 |
|---|---|---|---|
| 1 | FF/IFF 记录 bit5 是类型位（0=FF，1=IFF）；`chain=w[4:0]`、`index=w[15:6]`、`data=w[31:16]` | **确认**（bit5 方向）；字段布局确认 | 全部 IFF op 头 bit5=1，零反例：GA100 9+9、GA106 15、GA102 27×4、AD107 31；FF 窗口内记录除 AD107 的 `0x7fff7fff`×2 外全为 type0，而这两行位于 FPF 填充段（见 §2.3），不是 FF 池 |
| 2 | 同 (chain,index) 多记录时**后写胜** | **确认** | GA102 quad-3：chain2/idx7 行 `0x120`(data 0x0040) 与 `0x124`(data 0x0020) → 生效 0x0020；AD107 真 FF 池 2 对重复键；GA100 两卡 0 重复（规则不冲突） |
| 3 | 30 系 `0x00..0xEE` 是 regular+FPF，`0xEF` 到下一个全零行是 FF 区 | **确认（GA10x）**，但**有单卡反例** | GA106：0x0ef..0x136，首全零 0x137；A6000 quad 0/2/3：0x0ef..0x132/0x134/0x137；quad-1：FPF 尾延伸到 0xf5（常用尾对 `0x20000142/0x002001c2` 出现在 0xf4/0xf5），故 0xf0..0xf3 的 4 个记录带保留位——是 FPF 尾而非坏 FF |
| 4 | 30 系 FF 数据只有 11 位有效：`data[13:3]`，`data[15:14]` 与 `data[2:0]` 保留为 0 | **确认（GA10x）** | `(data & 0xc007)==0`：GA106 72/72；A6000 quad 0/2/3 分别 68/68、70/70、73/73；quad-1 77 行中 4 个违反且正是 FPF 尾行 |
| 5 | 30 系以下用满 16 位数据 | **确认（GA100/Turing）** | GA100 两卡 60/71、60/74 违反 11 位签名；低 3 位取值 0–7、bit15:14 取值 0–3（16 位全用） |
| 6 | `index*11+offset` 拼成完整位图，用跨卡差分对影子寄存器 | **装配机制证实（每张在案卡都把自身 device id 干净编码进负载流）；逐 die 字段表仍缺** | GA100 16 位装配把 0x20c2 精确放回 Kate 图的 593/609；GA102 四卡 11 位装配都在 chain2 bit 531 读出 0x2230（idx0x30=0x0c00 + idx0x31=0x0110）；GA106 在 bit 140/508 读出 0x2504、AD107 在 bit 1253 读出 0x28e0，均为连续 16 位窗口的精确编码。16 位字装配在全部卡上零命中。见 §2.6 |
| 7 | IFF 区由 IFF_RECORD 寄存器定义；FF/IFF 区逐卡不同 | **确认** | GA100 0x1e7；GA102 0x206；GA106 0x21e；AD107 0x2ff；GA100 域 512 行，GA10x 576 行，Ada 832 行 |
| 8 | GA100 与 GA102 熔丝行基本不一致，不可混用 | **确认** | 见 §三 对照表：FPF 尾、FF 起点、数据宽度、IFF 起点、行域五项全不同 |
| 9 | 20 系 fuserow 有 PKC，30 系全 0 | **候选成立，语义未证** | regular 区仅 `0x05a/0x05b` 两行满足「Turing 非零、GA 全零」：TU106 `0x4d7ebc00/0x017be17a`、TU117 `0xe98a5400/0x0000017f`，而 GA100×2、GA106、GA102×4、AD107 全 0；公开头文件无 PKC 熔丝名，不能给这两行钉语义 |
| 10 | KFuse 是主熔丝之外的独立块（带自己的 PLM） | **未验证**（超出当前读取路径） | `--fuserows` 只读主阵列；KFuse 在独立块且受 PLM 门控，本仓尚无读取证据 |

## 二、逐卡复验

### 2.1 GA100（`reference/ga100-fuse-re`，2 卡 × 512 行）

| 卡 | FF 窗口 | type0 | type1 | 重复键 | 11 位违反 |
|---|---|---|---|---|---|
| card0 Hynix 8G | 0x0de..0x124 | 71 | 0 | 0 | 60（16 位，预期） |
| card1 Samsung 10G | 0x0de..0x127 | 74 | 0 | 0 | 60（16 位，预期） |

### 2.2 GA10x（`docs/evidence/`，5 卡）

| 采集 | FF 窗口（连续非零） | type0 | type1 | 重复键 | 11 位违反 |
|---|---|---|---|---|---|
| GA106 3060（0.8.7） | 0x0ef..0x136 | 72 | 0 | 0 | 0 |
| A6000 quad-0 | 0x0ef..0x132 | 68 | 0 | 0 | 0 |
| A6000 quad-1 | 0x0ef..0x13b | 77 | 0 | 0 | 4（0xf0..0xf3，FPF 尾） |
| A6000 quad-2 | 0x0ef..0x134 | 70 | 0 | 0 | 0 |
| A6000 quad-3 | 0x0ef..0x137 | 73 | 0 | 1（chain2/idx7） | 0 |

### 2.3 Ada（AD107 4060L，832 行）——**0xEF 规则不成立**

AD107 的 FPF 尾明显长于 GA10x：

```
run 0x0ee..0x105  24 行  0x00010001×20、0x007f0001×2、0x7fff7fff×2   ← FPF 填充
run 0x10e..0x113   6 行  0x01010000×2、0x01010101×4                   ← FPF 填充
run 0x142..0x1c2 129 行  真 FF 池：128/129 满足 11 位签名
```

- 把 0xef 当真 FF 起点时，23/23 记录都“违反”11 位规则（实际连续 run 自 0xee 起为
  24/24）；换成真池后只有 `0x148=0x4580` 一个离群（bit14 置位，索引 0x2de 也远离同链其余记录）。
- 真池内重复键 2 对（`chain0/idx0x1f8`、`chain1/idx0x1c`），后写胜。
- 结论：**Ada 的 FPF/FF 边界必须按数据选**（本工具选「11 位有效记录最多的连续
  非零 run」），不能把 GA10x 的 0xef 常量移植过来；Ada 的 11 位拟合是观察，
  不在对端「30 系」断言的覆盖范围内。

### 2.4 Turing（TU106/TU117，256 行）

无 post-FPF FF 窗口（IFF 从 0xb1 起）。regular 区 `0x05a/0x05b` 是唯一
「Turing 非零、GA 全零」的两行（PKC 候选，§一.9）。

### 2.5 单卡边界方差

A6000 quad-1 的 FPF 尾比同批其它三卡长约 7 行，常用尾对落在 0xf4/0xf5；
它 0xef..0x13b 的连续 run 里前 6 行是 FPF 尾。工具因此**不把反例藏起来**：
保留 0xef 起点的 run，逐条报保留位违反，并提示“近窗口头部的违反通常是 FPF 尾”。

### 2.6 位图装配的阳性对照（2026-11-30 补测，全部离线）

先验 #6 此前只有“假设”地位；本日改用**每张卡自己的 PCI device id** 做把柄：
如果 `chunk=data[13:3]` 按 `index*11` 拼出的负载流就是硬件位序，那么一张卡的
device id（16 位）必须作为连续 16 位窗口出现在其中。

**GA100 正控（16 位单元）。** card0 的 0x20c2 在 16 位装配的 bit 593 与 609
（Kate 图 DEVIDA/DEVIDB 位置，相对间隔 16）精确出现；card1 在 593 读出
0x2082、609 读出 0x20c2——同一位置、逐 SKU 的值不同，正是 device-id 字段的
行为。同一份数据按 11 位装配搜索 0x20c2：零命中。`index*单元宽+位偏移` 的
线性装配与 16 位单元宽在 GA100 上成立。

**GA10x/Ada 正控（11 位负载）。**

| 采集 | device id | 命中位 | 参与的 11 位 chunk（`data>>3`） | 拼接 |
|---|---|---|---|---|
| A6000 quad ×4 | 0x2230 | chain2 **531** | idx0x30=0x180, idx0x31=0x022 | 0x180>>3=0x30, 0x022<<8=0x2200 |
| GA106 3060 | 0x2504 | chain2 **140** | idx0x0c=0x4d0, idx0x0d=0x4a0, idx0x0e=0x3a0 | (0x4d0>>8)=4, 0x4a0<<3=0x2500, 低 2 位 0 |
| GA106 3060 | 0x2504 | chain2 **508** | idx0x2e=0x410, idx0x2f=0x212 | (0x410>>2)=0x104, (0x212&0x7f)<<9=0x2400 |
| AD107 4060L | 0x28e0 | chain2 **1253** | idx0x71=0x0a2, idx0x72=0x470, idx0x73=0x002 | 0, 0x470<<1=0x8e0, 2<<12=0x2000 |

- 四张 A6000 的池内容在 `chain2 idx0x30/0x31` 上完全一致（行号逐卡不同：
  0x121、0x129、0x123、0x125），说明这不是单卡巧合；
- 同一批数据按 16 位字装配（保留位随字保留）搜索 device id：**全部零命中**。
  原因清楚——16 位字装配会在每个 11 位负载单元后插入 3 个保留零位，把跨单元的
  16 位值切断；11 位装配把它们去掉，值才连续。这是一次**判别性**实验，不是
  两个模型都能解释的巧合；
- GA106 的两个命中相距 368 位：单卡 `2504` 时语义未定，现已由三卡同 die 差分
  （§2.8：`2520 / 2504 / 2507`）定谳——**bit 508 为 `PCIE_DEVIDA`（`0x8204d8`）**、
  紧邻其后的 **bit 524 为 `PCIE_DEVIDB`（`0x82056c`，间隔 +16 与 GA100 `593/609` 同构）**，
  而 `2504` 的 bit 140 在 `2520`/`2507` 上均不命中，属单卡巧合。

**仍然缺的。** 本测试与 §2.8 的三卡差分现已在 GA106 上钉住首批 7 个字段（含
`TPC_GPC0`、`PES_GPC0`、三组 `OPT_ROP_L2_DISABLE_FBP[0..2]` 与 `DEVIDA/DEVIDB`），
但 GA106 剩余 5 处 `2507` 独有位仍需第四张不同 GPC/FBP 掩码的 GA106 消歧，且
GA102/Ada 仍缺同 die 差分。ssdiag 0.8.20 因此把 device-id 自检做成**每卡可复跑的把柄**
（§四.8），而不是内置跨 die 映射表。

### 2.7 GA100 Kate 图全字段复验（2026-11-30，两卡逐字段）

公开行名表搜索结论先摆明：官方 `open-gpu-kernel-modules` 公开了 tu102/ga100/
gh100 等寄存器头，但**没有 ga102/ad102 的公开行名表**；GA100 那份公开头
也只有 FPF 微码版本、NVDEC disable、GSP debug 几条宏，**没有 floorsweep 行名**。
现在能逐字段对照的 GA100 图来自社区公开的 `cmp170hx-ffcalc/optionmap.py`
（Kate 谱系），本仓用它做全量预测，再用两卡归档验证：

| 字段 | Kate 位（chain, bit） | card0 0x20c2（8G Hynix） | card1 0x2082（10G Samsung） | 判词 |
|---|---|---|---|---|
| FBIO_DISABLE | c1, 83, w24 | `0xc0330c` | `0x000c30` | 与 FINDINGS.md 逐卡记录一致 |
| FBPA_DISABLE | c1, 107, w24 | `0xc0330c` | `0x000c30` | 同上 |
| GPC_DISABLE | c1, 131, w8 | `0x23` | `0x23` | 同 compute 配置 |
| TPC_GPC0..7_DISABLE | c1, 187+8i, w8 | `ff,ff,01,00,00,ff,01,01` | 完全相同 | 见缺位说明 |
| PES_DISABLE | c1, 251, w24 | `0x03803f` | `0x03803f` | 缺 3 位 |
| FBP_DISABLE | c1, 307, w12 | `0x852` | `0x024` | 同 die、不同显存配置 |
| ROP_L2_DISABLE | c1, 319, w24 | `0xc0330c` | `0x000c30` | card1 缺 7 位 |
| NVLINK_DISABLE | c1, 368, w3 | `0x7` | `0x7` | — |
| SYS_PIPE_DISABLE | c1, 372, w8 | `0xfe` | `0xfe` | — |
| PCIE_DEVIDA / DEVIDB | c2, 593/609, w16 | `0x20c2 / 0x20c2` | `0x2082 / 0x20c2` | PCI id 自证 |
| GEN3 bits / MAGIC[25] / BOOT_GEN | c2, 625/633/755/790/791 | 全 1 | 全 1 | — |
| FBP_DEFECTIVE（硬行 26/27） | 物理行 | `0x840` | `0x024` | 与 FBP_DISABLE 的差集自洽 |

缺位说明（FF 池是稀疏叠加，未写到的 16 位块按 0 填充，只能当**下界**）：

- TPC_GPC2 缺 3 位、GPC3 缺 8 位、GPC4 缺 5 位、PES 缺 3 位，两卡位置相同
  → 缺的是同一批稀疏块，不是单卡读坏。已捕获的 27 个 disabled TPC 是下界；
  补上缺位后可达 29，正好落回 CMP 170HX 的 70 SM（64−35=29 disabled）。
- card1 的 FBIO/FBPA 只捕获到低 12 位（`0x000c30`），FINDINGS.md 的记录就是
  这个值（不是 `0xc0300c` 的截断错误）；ROP 另有 7 位未捕获，值相同。
- 两卡的 GPC/TPC 掩码逐位相同、FBP 掩码与硬行不同——这正是“同一 70 SM
  compute die、两种显存配置（8G/10G）”的指纹，反过来证明这些位不是噪声。
- 结论：**GA100 图上每个有记录的字段都复验通过**；缺位全部可解释。该图仍
  不能外推到 GA10x/Ada（§三），公开侧也没有 GA10x/Ada 行名表——同 die 差分
  仍是唯一干净路径。

### 2.8 GA106 三卡同 die 清洁室位图差分（2027-01-02：`2520 / 2504 / 2507`）

沿用 §五 / §六 约定的同 die 差分路线，未接触任何泄露头文件或外部字段 JSON：
将本仓已归档的桌面 RTX 3060 12 GB（`10de:2504`，
[ssdiag-0823-fuserows-3060-unlocked.log](evidence/ga106-2504/ssdiag-0823-fuserows-3060-unlocked.log)）
与同机双 GA106 脱敏归档（#685：满血 RTX 3060 Laptop 6 GB `10de:2520`
[ssdiag-0916-fuserows-2520-sanitized.log](evidence/issue685-2507-2520-aon42-0102/ssdiag-0916-fuserows-2520-sanitized.log)
与切 GPC0/FBP1 的 RTX 3050 8 GB `10de:2507`
[ssdiag-0916-fuserows-2507-sanitized.log](evidence/issue685-2507-2520-aon42-0102/ssdiag-0916-fuserows-2507-sanitized.log)；
三卡均为同次 `--fuserows --fuse-window` 读回，2520/2507 脱敏件已移除 PDI/ECID/批次/晶圆/尾行与主机 GUID，
保留完整 FF 池、硬行 `0x018/0x019` 与活体 `0x82xxxx` 影子窗口）按 `index*11` 装配对照：

- **`2520`（满血 GA106）**：FF 窗口 `0x0ef..0x12f`（65 条，0 违反；chain1=2 块、chain2=63 块），
  3/3 GPC、15/15 TPC、3/3 PES、3/3 FBP、24/24 L2 切片（3.0 MiB）全开；
- **`2504`（桌面 3060 12G）**：FF 窗口 `0x0ef..0x136`（72 条，0 违反；chain1=6 块、chain2=66 块），
  仅关 GPC0 的 TPC3（14/15 TPC）与每 LTC 各 1 片 L2（18/24 切片 = 2.25 MiB）；
- **`2507`（桌面 3050 8G）**：FF 窗口 `0x0ef..0x13a`（76 条，0 违反；chain1=10 块、chain2=66 块），
  关整颗 GPC0（0 缺陷：5 TPC + 3 PES）与整颗缺陷 FBP1（2 LTC + 8 L2 切片），另在 FBP0/FBP2
  各关 2 片 L2（12/24 切片 = 1.5 MiB）。

**① 三卡精确钉住的 7 个字段（与同次读回的活体 `0x82xxxx` 影子寄存器逐位一致）：**

| 字段 | 位位置（chain, bit, 宽） | 对应活体寄存器 | `2520`（满血） | `2504`（3060） | `2507`（3050） | 判词 |
|---|---|---|---|---|---|---|
| `OPT_TPC_GPC0_DISABLE` | `c1, 103..107, w5`（`idx 0x09`） | `0x820760` | `0x00` | `0x08`（bit 106 = TPC3） | `0x1f` | **三卡单比特钉住** |
| `OPT_PES_GPC0_DISABLE` | `c1, 145..147, w3`（`idx 0x0d`） | `0x820690` / `0x820dbc` | `0x0` | `0x0` | `0x7` | 3-bit 掩码与宽度精确吻合 |
| `OPT_ROP_L2_DISABLE_FBP0` | `c1, 226..233, w8`（`idx 0x14..0x15`） | `0x821200` | `0x00` | `0x81` | `0x81` | **24 位连续 L2 块三卡逐位吻合** |
| `OPT_ROP_L2_DISABLE_FBP1` | `c1, 234..241, w8`（`idx 0x15`） | `0x821204` | `0x00` | `0x42` | `0xff` | 同上（FBP1 全关） |
| `OPT_ROP_L2_DISABLE_FBP2` | `c1, 242..249, w8`（`idx 0x16`） | `0x821208` | `0x00` | `0x24` | `0x42` | 同上 |
| `PCIE_DEVIDA` | `c2, 508..523, w16`（`idx 0x2e..0x2f`） | `0x8204d8` | `0x2520` | `0x2504` | `0x2507` | **三卡自证**（否决 `2504` bit 140） |
| `PCIE_DEVIDB` | `c2, 524..539, w16`（`idx 0x2f..0x31`） | `0x82056c` | `0x2560` | `0x2544` | `0x2547` | **紧邻 `+16`**（与 GA100 同构） |

说明：
- 三组 8 位 `OPT_ROP_L2_DISABLE_FBP[0..2]` 在 `chain 1` 的 `226..249` 零填充紧邻排布，
  三卡共 72 位实测（含 48 位非零差分）全部逐位匹配活体 `0x821200/04/08`，排除偶然巧合。
- `chain 1` 完整 10 块中，所有卡共有 `bit 67`（`idx 0x06`, `0x002`）与 `bit 281`
  （`idx 0x19`, `0x040`）；其余仅在 `2507` 置位的 5 处尚未凭单张切 FBP/GPC 卡做一对一消歧，
  列为**收窄候选**（待第四张不同 GPC/FBP 掩码的 GA106 复验）：
  - 单比特置位：`bit 47`（`idx 0x04+3`）、`bit 52`（`idx 0x04+8`，与前者相距 +5 位）、
    `bit 209`（`idx 0x13+0`）——对应 `2507` 独有的 1-bit 活体禁用掩码
    `OPT_GPC_DISABLE`（`0x820350=0x01`）、`OPT_FBP_DISABLE`（`0x820364=0x02`）、
    `OPT_FBIO_DISABLE`（`0x82036c=0x02`）；
  - 双比特置位：`bits 166..167`（`idx 0x0f`，`[169:164]=0x0c`）与
    `bits 216..217`（`idx 0x13`，`[219:214]=0x0c`）——对应 `2507` 独有的 `0x0c` 活体掩码
    `OPT_ROP_L2_DISABLE`（`0x8202c4=0x0c`）与 `0x8202e4=0x0c`。
- **② 硬行 PRI/RED 缺陷锚（`0x018/0x019`）**：与 GA100 的硬行 `FBP_DEFECTIVE` 类似，
  GA106 的缺陷位落在一对 PRI/RED 硬行 `0x018/0x019` 上：
  `2520 = 0x00000000`（0 缺陷），`2504 = 0x00000008`（`[4:0]` = `OPT_TPC_GPC0_DEFECTIVE 0x8205c8`），
  `2507 = 0x0c002080`（`[29:24]` = `OPT_ROP_L2_DEFECTIVE 0x8205e8 = 0x0c`，另 `[14:12]` 与 `[8:6]`
  各为 `0x02`，对应 `FBP/FBIO/FBPA_DEFECTIVE = 0x02`）。
- 上述 7 个三卡钉住字段已作为离线回归单测纳入 `tools/tests/test_diag_unlock_ffdecode.py`。


## 三、GA100 vs GA10x 对照（不可混用的量化）

| 项 | GA100 | GA10x | Ada（观察） |
|---|---|---|---|
| 行域 | 512 | 576 | 832 |
| FPF 尾 | 0x0dd | 0x0ee | ≥0x113（本卡） |
| FF 起点 | 0x0de | 0x0ef | 0x142（本卡，自动选） |
| FF 数据宽度 | 16 位 | 11 位（[13:3]） | 11 位拟合（128/129） |
| IFF 起点 | 0x1e7 | 0x206 / 0x21e | 0x2ff |
| Kate chain-bit 图 | 适用 | **不适用**（位置逐 die） | 不适用 |

## 四、ssdiag 0.8.20/0.8.21 的落地

`--fuserows` 的 `FUSE DECODE` 段新增（仍然只读、只解码已捕获数据；0.8.21 只改
RIR 读取的默认可达性，不改解码规则）：

1. **FF 文法全 die 启用**（GA100/GA10x/Ada；Turing/未知 die 仍关闭）；
2. **FF run 检测**：连续非零段的起止、首个全零行、窗口长度；
3. **数据宽度签名**：GA10x 报 `(data & 0xc007)==0` 的通过/违反逐行；GA100 报
   16 位对照（违反数是预期而非错误）；Ada 报拟合观察；
4. **后写胜覆盖表**：重复 (chain,index) 的行号与生效值；
5. **位图假设**：`chunk=data[13:3]` 放到 `index*11`，零填充；稀疏链出 chunk
   列表、稠密链出压缩后的 32 位字；违反保留位的记录不进位图；
6. **区域自动选择**（Ada/GA10x）：窗口内按「11 位有效记录数」选 run，其余非零
   run 列为未解码的 FPF/填充段；
7. **家族对照与差分**：GA100/GA10x 边界对照行；`0x05a/0x05b` PKC 候选行；
   KFuse 越界声明；Kate 图仅在 GA100 应用；
8. **device-id 自检**：把本卡 PCI device id 当作 16 位窗口在装配位图里搜索，
   打印命中位、总位数与随机基线；命中是装配正确的阳性信号，零命中只作弱提示
   （id 可能不在本池/本 die 图内）。`--fuserows` 一次运行即可同时拿到活体
   寄存器与熔丝行，自检结果随该次运行落盘。
9. **RIR 宏默认读（0.8.21）**：`--fuserows` 完成后自动走 DEBUGCTRL.RWL 读
   8 行 RIR 宏并解码 16 个 16 位槽；写集仅 FUSECTRL、FUSEADDR 0..7、
   DEBUGCTRL.RWL，退出路径还原并读回校验。`--no-rir` 退出；行转储中止或
   两遍不一致时跳过（同会话不加第二次写类）。不再按 die 门控——几何仍是
   GA100 验证的，其他 die 靠 latch/还原检查兜底。Linux 端 `diag-unlock.py`
   同步同一行为。
10. **Linux 全量同步（同日）**：0.8.20 的整段 FUSE DECODE 已原样移植进
    `diag-unlock.py`（FF/IFF 文法、11 位装配与 device-id 自检、后写胜、run
    自动选择、GA100 Kate 图、FBP 掩码、IFF op 流）。八份归档逐字节比对
    Rust 解码器输出全部零差异：GA100 两卡（含 RIR 槽）、A6000 四卡、
    GA106 3060、AD107 4060L。新增 9 条离线单测（bit5 类型位、后写胜、
    11 位装配的 bit 531 device-id 命中、保留位跳过、跨块字段、GA100
    两卡 Kate 锚点），Python 侧共 19 条全绿。

## 五、仍开放

- **逐 die 行名表**：装配位序已由 device-id 阳性对照钉住（§2.6），GA100 的
  社区图已全字段复验（§2.7），**GA106 首批 7 个字段（`TPC_GPC0`、`PES_GPC0`、
  `OPT_ROP_L2_DISABLE_FBP[0..2]`、`DEVIDA/DEVIDB`）现已通过 `2520/2504/2507`
  三卡同 die 差分钉住（§2.8）**；但 GA106 的 `GPC/FBP/FBIO/ROP_L2` 候选位尚需
  第四张不同掩码的 GA106 消歧，GA102/Ada 仍缺同 die 不同 floorsweep 的两卡位图差分
  （同一次 `--fuserows` 运行已同时包含活体寄存器段与熔丝行段，存完整 stdout 即可）。
- Ada 真池 `0x148` 离群：`0x4580b781` 的 data=0x4580 置了 bit14，是唯一违反
  11 位签名的记录（16 位记录、非 FF 字、还是索引域另有含义，未定）。
- PKC 行语义：`0x05a/0x05b` 的值逐卡唯一，但公开材料没有行名表；只能叫候选。
- KFuse：需要独立于主阵列的读取路径与 PLM 评估，不在 `--fuserows` 范围；
  公开资料里的 `KFUSE_CTL` 读取会触发 SFK load（有副作用），不能当普通读。


## 六、2026-12-03 增补：90hx-vfi（GA102）的 clean-room 吸收

调研对象：[aubrey3281/90hx-vfi](https://github.com/aubrey3281/90hx-vfi)（MIT；
例外物为 `vendor/hwref` 下的 NVIDIA 机密寄存器头与 MSI boardview）。该仓是
CMP 90HX（GA102）的 VFI 熔丝点火研究，**未解锁、未烧丝**，goldilocks 窗口从未
命中，因此其程序性结论零验证；可迁移的只有只读测量。本节记录 0.8.23 吸收了
什么、以及为什么仍未越过本文开头的 clean-room 线。

- **未使用**：该仓 `scripts/ga102_ff_field_map.json` 自述 authority 为
  “NVIDIA internal SDK driver tree (leaked material)”；其字段位置/名称一律未
  导入、未转抄。`vendor/hwref/**` 下的机密头文件同样未读入代码。
- **已吸收（可在原始扫描数据上独立复现）**：
  1. **GA10x 阵列尾段**：GA102 实测 768 行（0x000..0x2ff），`0x240..0x2ff`
     逐卡稳定、`0x300+` 读 0。0.8.23 的 `--fuserows` 在 GA10x 默认全域采集时
     追加 0x240..0x33f 的只读复读；稳定性只按 0..0x2ff 判定，0x300+ 单列
     spot-check，避免越界杂读压掉 RIR。**GA106 已同构确认（3060 实跑
     2026-12-03）**：IFF 0x023f021e（起点 0x21e、末行 0x23f=575），
     `0x240..0x2ff` 192/192 非零、`0x300..0x33f` 0/64、两遍 832 行全等。
     因此 `0x201..0x205` 保留提示只在 IFF 起点恰为 0x206 的 GA102 布局出现，
     GA106 上不触发是对的（其 FF 池一直延伸到 0x21d）。同一轮还暴露了默认
     RIR 的静态 512 行上限：GA106 的驱动把 FUSEADDR 停在 IFF 末行 575，
     旧上限在写前就中止；现已改为读得到 IFF 时按每 die 域取上限（575 合法，
     576 仍拒绝），与行 dump 的预检同一规则。Linux `diag-unlock.py` 同日补齐
     同一 per-die 规则（2026-12-28）：AD102 的 832 行域接受 resting
     FUSEADDR 831（IFF `0x033f02e3`）。
  2. **PDI_0/PDI_1 (0x820344/48)** 作为逐卡 64 位身份；`--fuserows` 输出
     `FINGERPRINT PDI=… rows_sha256=…`，摘要定义为
     `ssdiag-fuserows-v1\0` + 逐行 LE(row,value)（0x000..0x2ff）。
  3. **VFI 判据分层**：窗口 4 门（DSOV bit0、CRC bits[7:4]==5、仅
     PLM_FUSECTRL==0xffffffff、FUSECTRL idle）与烧写就绪分开（14 条
     1-bit 别名 + PRIVKEY 3-bit + SBFE，共 16 条行0/1 派生别名；
     另加 WDATA_WR_SECURE bit0）。GA10x 的
     SBFE 在 0x820314、无 IST_DEBUG_FA——GA100 的 17 别名表不可套用。
     15 条别名地址取自该仓 MIT 分类脚本的只读表（其注释称这些是 OTP
     row0/row1 的派生影子），未从该机密头文件或字段表 JSON 转抄。
     0.8.23 仍为只读合取，不构成写配方。
  4. **FF 行预算**：池内已用行/记录 + 池末到 IFF 的空闲行；仅当 IFF 起点
     确为 0x206 时提示 `0x201..0x205` 为编码器保留（观察，不强制）。
  5. **备用 32-bit 切分**：7-bit chain（含 w[31:30]）+ type w[5] + 13-bit
     block + 11-bit data，仅在本文法命中保留位时打印对照，不进入位图/字段图。
  6. **PLM 写方向单向**：该仓对 GA102 `PLM_FUSEWDATA` 的实测语义是写 1
     清使能位、写回原值不恢复，同一上电周期只有 `PEX_RST`/冷启动复位
     （host 写 `0xffffffff` 读回 `0xfffffe8e`：bits 0/8 清、保护位不动）。
     本仓 FEAT_OVR_PLM 的对应现象是反方向 sticky（TU106 台架 relock 后
     `0xffffffef`，bits 5:6 开了写 0 不回）。两者的共同判据是方向：
     **写不能恢复本卡冷值，只有断电重启能**。0.8.23 的 PLM 行据此打印
     对 `0xffffff8f` 的差，并注明必须与本卡冷值对照、差不是“某位被写过”
     的判决。
- **仍未做**：GA10x 逐 index 字段名表。上表 JSON 被污染，不能作为来源；
  本文 §五 的同 die 差分路线不变。0.8.23 新增 `--fuse-json` 与
  `--fuse-window` 正是为这条路提供可归档的同次运行数据（活体影子掩码 +
  熔丝行 + 全窗寄存器在同一份输出里）。
- **安全边界**：吸收的全部是读；该仓的 `ff_burn_probe.py`（FUSEWDATA 烧写）
  不移植、不加 flag。宪法 §1 的“读回是唯一判据”不受影响。
