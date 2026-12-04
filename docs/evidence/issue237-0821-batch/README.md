# #237 三卡只读批次：GB203M 5080M / GB205 5070 / GA106M 3060M（2026-12-03）

[issue #237 评论 7395924852](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237#issuecomment-7395924852)
附三份 `ssdiag v0.8.21` 全量 dump（报告者注明 `--no-rir`；只读、零写、无 EFI/事务）。
读数是**驱动已绑定、D0 的在线读**，不是 pre-bind 冷采样：3060M 的
`WPR2_LO/HI = 0x0178b000/0x017fee00` 非空，即本 boot 已初始化过 WPR2；熔丝/拓扑
本身 boot-static，故这些数值仍等于冷值，SS0/SS1 只代表本 boot 驱动接管后的状态。

原始文件逐字保存（`.gitattributes` 对 `docs/evidence/**` 已标 `-text`）：

| 文件 | 行数 | 编码 | SHA-256 |
|---|---:|---|---|
| [`5080m_ssdiag.txt`](5080m_ssdiag.txt) | 487 | UTF-16LE（PowerShell 重定向，含 BOM） | `59557ae5c3dfba5d328f72ca48072359e96b10c56205774687b97f415b0129a9` |
| [`5070_dump.txt`](5070_dump.txt) | 505 | UTF-8 | `52edd2b03cfa68a9b32b7ade2cf59df7e0c4becdd33028c79cb3036de46028ea` |
| [`3060m_ssdiag.txt`](3060m_ssdiag.txt) | 492 | UTF-16LE | `da0d29d83df9d426a855cb05c386ff5215d870152dc0529d2968ef8491549270` |

## 平台与身份

| 项 | 5080M | 5070 | 3060M |
|---|---|---|---|
| GPU | RTX 5080 Laptop（GB203M） | RTX 5070（GB205） | RTX 3060 Laptop（GA106M） |
| ID / SUBSYS | `10de:2c59` / `17aa:8056` | `10de:2f04` / `1043:89e7` | `10de:2520` / `1043:1a7c` |
| BDF | 01:00.0 | 01:00.0 | 01:00.0 |
| VBIOS | 98.03.a2.00.2e | 98.05.28.00.99 | 94.06.2b.00.55 |
| 驱动 | 621.40（32.0.16.2140），LEGACY | 617.42（32.0.16.1742），LEGACY | 616.56（32.0.16.1656），LEGACY |
| 平台 | Lenovo 83RU，9955HX3D，32 GB，Win11 26H2 26300.10075 | MSI MS-7E62（B850 EDGE TI），7800X3D，32 GB，Win11 26H2 26300.9550 | ASUS ROG Zephyrus M16 GU603ZM，i7-12700H，24 GB，Win11 24H2 26100.9711 |
| Secure Boot | OFF | **ON + Secure Launch PROVISIONED**，BAR0 读取正常 | OFF |

## 关键读数（逐字）

| 行 | 5080M | 5070 | 3060M |
|---|---|---|---|
| `PMC_BOOT_0` | `0x1b3000a1` | `0x1b5000a1` | `0xb76000a1`（GA106 quirk） |
| `GR_TOPO` 0x409604 | `0x08040006`（8 槽 / 6 活 GPC） | `0x06030005`（6 槽 / 5 活） | `0x06030003`（6 槽 / 3 活） |
| `STAT_GPC` 0x820c1c | `0x0f81` | `0x0fe0` | `0x00000078` |
| `TPC_GPC`（0x820c38 起） | `ff c1×6 ff×5` | `e1 e0×4 ff×7` | `20 20 20 3f 3f 3f 3f 00 (+0×4)` |
| `PES_STATUS`（GB20X 面） | `0f 08×6 0f×5` | `08×5 0f×7` | —（Ampere 用 `PES_GPC`：`0 0 0 7 7 7 7 0 (+0×4)`） |
| `ROP_GPC_ADA` 0x822880+4g | `3 0×6 3×5` | `0×5 3×7` | `0 0 0 3 3 3 3 0 (+0×4)` |
| `STAT_NVDEC` / `STAT_NVENC` | `0x0a` / `0x09` | `0x0e` / `0x0e` | `0x02` / `0x00` |
| `SM_ISSUE_RATE_MODIFIER` | 5 | 1 | — |
| `LTCNT`（0x17e000/0x17e27c/0x12006c） | 8 | 6 | 6 |
| `LTS_L2SLICE` | LTC0–7：`c840/c440` 交替（3/4）；LTC8–11 `badf2038..3b` | LTC0–5 `c040`（4/4）；LTC6–11 `badf2036..3b` | LTC0–5 `0044`（4/4）；LTC6–11 `badf2036..3b` |
| `L2_FBP` eff 0x822900+4f | `12 12 12 12 ff ff` | `00 00 00 ff ff ff` | `00 00 00 ff ff ff` |
| `IFF_RECORD` 0x820050 | `0x0459043b`（0.8.21 打印 `rows=59..89`） | `0x0459043b`（同） | `0x023f021e`（`rows=542..575`，`==FUSE_ADDR`） |
| `FUSECTRL_PLM` 0x8200f8 | `0xfffffb8f`（bit4=0） | 同 | `0xffffffff`（OPEN，bit4=1） |
| `0x823b24` / `0x823b28` | `0xfffffbff` bit6=1 / `0x00000a8f` bit6=0 | 同 | `badf5040` / `badf5040` |
| SM OVR island 0x820a40..0x820abc | 32 字全 `0` | 32 字全 `0` | 32 字全 `0` |

FEAT（0x823xxx）：5080M `PLM=0xfffffb8f`、`SS0=0x57420062`、`SS1=0x00072007`、
`READOUT_1=0x00c36180`；5070 `PLM` 同、`SS0=0x37072017`、`SS1=0x00013000`、
`READOUT_1` 同。两卡 `FUSE_SS_FMLA32=3`、`IMLA1/2/4=3`、`IMLA0/3=0`，
`FUSE_EN_SW_OVERRIDE=0`、`FUSE_FEAT_OVR_DIS=0`。

## 几何与 L2（按报告的 packing 恒等式复核）

- **5080M（GB203M，256-bit，4 FBP，8 LTC）**：`LTC[0,2,4,6]=0xc840`（3/4，禁片 2）、
  `LTC[1,3,5,7]=0xc440`（3/4，禁片 1）；FBP 打包 `(LTC[2f+1]<<4)|LTC[2f]=0x12`，
  与 `L2_FBP` eff 的 `0x12`×4 逐字一致 → **8×3×2 MiB = 48 MiB**（die 满 64 MiB）。
  拓扑：6 活 GPC × 6 TPC = 36 物理 TPC；`TPC_GPC=0xc1`（`0xc0`=TPC6/7 缺席，
  `0x01`=每个 GPC 的 TPC0 被切）→ **30 TPC = 60 SM = 7,680 核**；报告计 96 ROP、
  2 NVDEC、2 NVENC。
- **5070（GB205，192-bit，3 FBP，6 LTC）**：`LTC[0..5]=0xc040` 全 4/4，
  `L2_FBP` eff `0x00`×3 → **6×4×2 MiB = 48 MiB**（满）。
  `TPC_GPC=0xe1`（`0xe0`=TPC5–7 缺席，`0x01`=GPC0/TPC0 切）→
  **24 TPC = 48 SM = 6,144 核**；报告计 80 ROP、1 NVDEC、1 NVENC。
- **3060M（GA106M，192-bit，3 FBP，6 LTC）**：`LTC[0..5]=0x44` 全 4/4（24/24 片），
  `L2_FBP` eff `0x00`×3 → **6×4×128 KiB = 3 MiB**（满；桌面 3060 是 18/24 片 =
  2.25 MiB）。`TPC_GPC=0x20`×3 + `0x3f`×4：`0x20`=TPC5 缺席，GPC0–2 各 5 TPC 全活
  → **15 TPC = 30 SM**。

## 本批次带出的四个事实

1. **IFF 行域超过 1,024**：`0x0459043b` 的低 12 位 / 高 12 位分别是 `0x43b` /
   `0x459`（rows 1083..1113，31 行 IFF 池；行域 1,114 行）。0.8.21 按 10 位掩码
   打印 `59..89`（90 行）——两张 GB20x 卡逐字复现。报告者据此判工具 10 位解码为
   bug；本档案保留 0.8.21 原输出，0.8.24 已按 12 位修正。
2. **3/4 切片 L2 的首个 Blackwell 移动样本**：5080M 每 LTC 3/4、48 MiB；
   5070 每 LTC 4/4、48 MiB——两种切口到同一容量。
3. **`0x821200+4f` 在 GB20x 不再是 L2 disable 图**：两张卡 `cand` 同为
   `0x1,0,0,0x3`（FBP0=1 / FBP3=3），而 eff 分别是 `0x12×4` 与 `0x00×3`；
   工具的 `cand=!=pack` 已自证不匹配。eff（`0x822900`）仍是唯一与 LTC 打包
   一致的面。
4. **`0x821220+4f`（L2_DEF_FBP）两卡均读 `0xbadf510c`**（8 字全同）——该低码
   也出现在 four-die 档案的 `sec-alias` 行（如 `SECURED_BURN_FEAT_EN 0x821108`），
   本档案只记读数，不判语义。

## GA106M 30-SM 样本：`0x20` 是缺席槽，不是熔断

- 3060M 是一张**未切**的 GA106M：15/15 TPC、24/24 L2 片全活，三个 GPC 的
  `TPC_GPC` 都是 `0x20`，且 `TPC_DIS(0x820760)=0`、`RECONF(0x820788)=0`。
  三个条件同时成立时，`0x20`（TPC5）只能是 **5-TPC/GPC 的缺席物理槽**。
- 桌面 3060 的 `TPC_GPC[0]=0x28`、`[1..2]=0x20`、`OPT=0x08`：`0x28 =
  0x20（缺席）| 0x08（OPT 软关）`——GPC0 的 TPC3 是 OPT 层切割，不是第二个
  熔断层；GPC1/2 的 `0x20` 同样是缺席位。28 SM = 15 物理 TPC − 1（GPC0/TPC3）。
- 推论：`0x20`（5-TPC/GPC）、`0x30`（4-TPC/GPC，AD107）、`0xc0`（6-TPC/GPC，
  GB203）、`0xe0`（5-TPC/GPC，GB205）都是同一"缺席槽"约定的高位后缀，不能计入
  "fused off"。

## 读数注意（工具输出本身）

- 3060M 的 `tpc` 段 verdict 打印 **"27 TPC(s) fused off in 7 GPC(s) ...
  override candidates"**：它把 `0x3f` 的 4 个整关 GPC 和 `0x20` 缺席位一起计数；
  实际 0 个熔断（15/15 全活）。同形误读在仓库既有的桌面 3060 档案里是
  "28 TPC(s) ... 7 GPC(s)"。本档案不改工具，只记录该输出与真实几何的差。
- `IFF_RECORD` 的 `rows=59..89` 同属上一条（10 位掩码）；0.8.24 已修正为
  `1083..1113`。

## 边界

- 只读：无事务、无 EFI、无写（`--no-rir`；canary 全 0 是"从未武装"的默认态）。
- 5080M / 5070 属 `tu10x/ga10x/ad10x` 之外，无解锁路径；本档案不改变
  `blackwell-gb20x-status` 的"PL3-only 门"结论。
- 3060M 的 WPR2 非空，说明本 boot 已初始化过 WPR2；熔丝/拓扑是 boot-static，
  但 SS0/SS1 只代表本 boot 驱动接管后的状态。
- L2 / ROP / NVDEC 计数含报告者的算术；本档案已用原始 LTC/eff 行复核到逐字。
