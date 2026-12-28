# 双卡 H100（GH100，`10de:2330`）只读扫描（业主采集，2026-12-28）

环境：Ubuntu 24.04.5 LTS（kernel `6.8.0-138-generic` x86_64）/
2 × Intel Xeon Platinum 8488C（96C/192T）/ 1 TiB RAM（32 × 32 GiB）/
OEM T3DMG Rack Server（BIOS `T3DMG_2PE03.00`）/ Secure Boot OFF /
NVIDIA UNIX 580.173.02（GSP firmware active）。两张同型卡
（`10de:2330`，SUBSYS `16C110DE`，BDF `98:00.0` / `d8:00.0`），
0.9.7 只读采集（`python3 diag-unlock.py`）无写入；两卡另有 0.9.8
owner-approved `--fuserows` 写模式实测（见下）。

原始输出（1293 行，去掉 shell 提示行）：
[diag-unlock-0.9.7-2x.txt](diag-unlock-0.9.7-2x.txt)

H100 卡2（PDI `0x0cff2dc8fbe1474e`，BDF `d8:00.0`）的 `--fuserows` 实测输出（990 行）：
[fuserows-d8-card2.txt](fuserows-d8-card2.txt)

H100 卡1（PDI `0x61cccab42dcd7767`，BDF `98:00.0`）的 `--fuserows` 实测输出（992 行）：
[fuserows-98-card1.txt](fuserows-98-card1.txt)

## 两卡共同读数

| 字段 | 读数 | 解读 |
|---|---|---|
| `PMC_BOOT_0` | `0x180000a1` | die `0x180` = **GH100 / Hopper** |
| `FB_SIZE_MIB` | `0x00013e97` | ≈ 81,559 MiB / 80 GB H100 |
| `GR_TOPO_409604` | `0x140a0008` | `gpc_count=8`、`rop_partitions=10`（bits[20:16]）、`fbio_slots=20`（byte3）；与 H200 的 `0x180c0008`（12/24）不同 |
| `PTOP 0x022430/34/38/3c` | `GPC=8 TPC/GPC=9 FBP=12 FBPA=24` | PTOP 计数器仍是满 die 12 FBP / 24 FBPA |
| `RING_ENUM_GPC/FBP/LTC/SYS` | `8 / 10 / 20 / 1` | 80 GB H100 激活 10 FBP / 20 LTC；H200 为 12 / 24 |
| `STATUS_OPT_GPC 0x00820c1c` | `0x00000000` | 8 GPC 全 active；`OPT_GPC_DISABLE/DEFECTIVE` 读 `badf5040` |
| `FEAT_OVR_PLM 0x00823804` | `0xffffff8f` | closed (stock)，PL0 不可写 |
| `FEAT_READOUT_1 0x00823818` | `0x00000000` | full speed |
| `FUSE_VER_DECODE` / `FUSE_VER` | `0x00000001` / `0x00000001` | — |
| `FUSE_OPT_FEATURE_OVR` | `0x00000000` | override 总开关 0 |
| `FUSECTRL` / `FUSEADDR` | `0xe0040000` / `0x00000000` | idle / 复位态 |
| `FUSEDEBUG` / `CRC_STATUS` | `0x00400000` / `0x54555555` | 低字节 `0x55` |
| `IFF_RECORD 0x00820050` | `0x039b038f` | rows 911..923（报告 924 rows） |
| `FUSEWDATA_PLM 0x008200f4` | `0xffffff8f` | closed (stock) |
| `FUSECTRL_PLM 0x008200f8` | **`0xffffffff`** | **OPEN；bit4=1（PL0/host 写开启）**（两卡均如此） |
| `FUSEOPT_PLM 0x008200fc` | `0xffffffff` | OPEN |
| `ReBAR config` | cap `@0x0134`，1 个 resizable BAR；`BAR2` 支持 128G..64M，current `131072 MiB` (size_idx 17) | 128 GiB 孔径；pipeline 仍打印 BAR1-only `[FAIL]`（已知限制） |
| 链路 / XVE / 电源 | Gen5 x16；XVE config `0x700=0`；PMCSR D0，root port D0，Linux RTD3=auto | 同 H200 采集条件 |

## 两卡差异：PDI、FEAT SS、TPC binning

| 字段 | 卡1 `98:00.0` | 卡2 `d8:00.0` |
|---|---|---|
| PDI (`0x820344/48`) | `0x61cccab42dcd7767` | `0x0cff2dc8fbe1474e` |
| `FEAT_OVR_SM_SPD 0x0082381c` | `0x22400001` | `0x32415142` |
| `FEAT_OVR_SM_SPD_1 0x00823820` | `0x00000000` | `0x00000006` |
| `CANARY_A/B` | `0x00000000/0xf2c8fec3` → `other` | `0x00000000/0xb9115142` → `other` |
| TPC 矩阵合计 | **66/72 TPC = 132/144 SM** | **66/72 TPC = 132/144 SM** |
| 每 GPC active TPC (`STATUS`) | `[7,8,8,8,8,9,9,9]` | `[9,8,8,8,8,9,8,8]` |
| GR_GPC_WINDOW tpc | `[7,8,8,8,8,9,9,9]` | `[9,8,8,8,8,8,8,9]` |
| 逐 GPC 检查 | **MATCH / TOPO CHECK consistent** | `GPC5: GR 8 != STATUS 9`、`GPC7: GR 9 != STATUS 8`（总数 66 MATCH） |

两卡的 OFF TPC 分布不同但都正好少 6 个 TPC：

- 卡1：GPC0 的 `STATUS=0x108`（TPC3 + TPC8 OFF → 7 TPC）；GPC1..4
  `STATUS=0x40`（TPC6 OFF → 8 TPC）；GPC5..7 全 9 TPC。
  其 GR 窗口与 STATUS 逐 GPC 完全一致，无 TOPO WARN。
- 卡2：GPC0 9 TPC；GPC1,2,3,6,7 `STATUS=0x40`；GPC4 `STATUS=0x80`
  （TPC7 OFF）；GPC5 9 TPC。GR 窗口为 `[9,8,8,8,8,8,8,9]`，与 STATUS
  只在 GPC5/GPC7 两槽互换（同上 H200 两张卡的观测）。

**GPC5/GPC7 交叉验证**：H100 卡2 与两张 H200 都呈现同一固定模式
（`STATUS` 的 GPC5/GPC7 计数与 GR 窗口互换，合计仍 66）；H100 卡1
因 GPC5 与 GPC7 都是 9 TPC 而不显现。三张卡的观测支持 GH100 的
GR_GPC_WINDOW 与 `STATUS_OPT_TPC_GPC` 数组在 GPC5/GPC7 存在固定槽位
置换（或对应编号顺序差异），不是随机硬件缺陷。该置换不影响总数
`66/72 TPC = 132/144 SM`。

## 熔丝写门观察（与 H200 的关键区别）

两张 H100 均读到：

- `FUSECTRL_PLM 0x008200f8 = 0xffffffff`，**bit4=1**；
  `FUSEROWS PRECHECK` 行给出 `host FUSEADDR writes OPEN`。
- H200 同地址是 `0xffffff8f` / bit4=0，`FUSEROWS PRECHECK` 为 CLOSED；
  这是两代采集样本间最显著的保密状态差异。
- 但本卡 `FUSEWDATA_PLM=0xffffff8f` 仍 closed；FEAT `PLM=0xffffff8f`
  仍 closed，SS0/SS1 均不是目标值，`READOUT_1=0`，`VERDICT: not unlocked`。
  因此“FUSECTRL_PLM 开放”不等于 FEAT 解锁；原因可能是 H100 默认熔丝
  策略或该机先前状态，只读取样无法区分，按原值记录。
- 结论：业主已在 2026-12-28 授权扫描 H100 fuserow；0.9.8 起 `--fuserows`
  仅对 H100 GH100（`10de:2330`，且 `FUSECTRL_PLM` bit4=1）放行，
  H200（`10de:2335`）与其他 closed-PLM Hopper 卡仍 `REFUSED` 零写入。
  此前 0.9.7 对 Hopper 无条件拒绝；`diag-unlock-0.9.7-2x.txt` 本身不含
  `--fuserows` 写入。0.9.8 的 H100 实测结果见下节。

## H100 `--fuserows` 实测（两卡，2026-12-28）

原始输出：

- 卡2 `d8:00.0`（PDI `0x0cff2dc8fbe1474e`）：
  [fuserows-d8-card2.txt](fuserows-d8-card2.txt)
- 卡1 `98:00.0`（PDI `0x61cccab42dcd7767`）：
  [fuserows-98-card1.txt](fuserows-98-card1.txt)

### 两卡共同结果

- **行 dump 成功**：precheck `FUSECTRL_PLM 0xffffffff bit4=1`；
  domain 0..923（IFF_RECORD `0x039b038f`，saved FUSEADDR 0）；
  `FUSEROWS OK: both passes complete, address restored`；
  `post-dump FUSECTRL = 0xe0040000 (idle), FUSEADDR restored`；
  `two passes match (924 rows)`。两卡均 924 行、两遍一致。
- **RIR 宏读取失败（非致命，两卡相同）**：默认 RIR 尝试写
  `DEBUGCTRL.RWL` 后
  `RIR ABORT: DEBUGCTRL.RWL did not latch (reads 0x00400000) - RIR dump unavailable`；
  `DEBUGCTRL=0x00400000` 的 bit1 在 H100 上没有锁存/可能使用不同
  RIR 控制位。行 dump 已完成并恢复；工具因此返回码为 1（RIR abort），
  下次只做行 dump 可加 `--no-rir`。
- **control row0/1**：两卡均为 `0x0eaabe87/0x0eaabe87`（PRI/RED copies
  equal）；`row0=1`（fuse0 primary/OPT_ENABLE_FUSE_PROGRAM）/
  `row1=1`（redundant）。
- **IFF 0x38f..0x39b**：两卡逐字一致，13/13 captured，11 nonzero：
  `0x38f=0x0091216c, 0x391=0x00000a07, 0x392=0x0021412d,
  0x393=0x020588a5, 0x394=0x00212168, 0x395=0x00004000,
  0x396=0x00004000, 0x397=0x212181ae, 0x398=0x605800ee,
  0x399=0x00212168, 0x39a=0x00004000`（0x390/0x39b=0）。
- **generic decode（die gate `other`，因 fuse_decode 尚未建 GH100 映射）**：
  `PRI/RED` 配对按 GA100/消费卡通用假设，卡1 报 71/119 对相等、卡2 报
  72/119 对相等；不应在缺少 GH100 厂商 fuse 表时直接判为损坏。原始
  924 行两卡均已完整保存。

### 逐卡差异

| 项目 | 卡1 `98:00.0` | 卡2 `d8:00.0` |
|---|---|---|
| PDI | `0x61cccab42dcd7767` | `0x0cff2dc8fbe1474e` |
| `rows_sha256` | `ec469f9ba07219827d74ca043b6e950cf6ce2a975c431d54b07dfe6340a0b607` | `552bbf179f0b13adc25eb658cfdcf59de2ab02ce3e27d68be9a0577d195c0661` |
| regular 0x000..0x05f nonzero | 77/96 | 82/96 |
| FPF 0x060..0x0ee nonzero | 128/143 | 127/143 |
| post-FPF 0x0ef..0x38e nonzero | 229/672 | 222/672 |
| PRI/RED 0x000..0x0ee | 71/119 equal, 48 mismatch | 72/119 equal, 47 mismatch |
| generic FF records / type=1 | 229 / 12 | 222 / 13 |
| family differential 0x05a/0x05b | `0x0123a16f` / `0x370cd1b0` | `0x4f592665` / `0xe3b0ec87` |

- 两卡 924 行中有 230 行数值不同（分布于 0x000..0x1fb 的若干区间，如
  0x008..0x00f、0x058..0x06d、0x084..0x09e、0x0a3..0x0bc、0x189..0x1fb）；
  其中 0x000..0x14f 有 114 行不同、222 行相同，0x150..0x1fb 有 116 行不同。
  相同部分包括 control row0/1 与 IFF 0x38f..0x39b（逐字一致）。
- post-FPF 非零分布（两卡同为两段）：0x0ef..0x14f 97 行连续非零；
  第二段卡1 为 0x178..0x1fb（132 行）、卡2 为 0x178..0x1f4（125 行）；
  0x150..0x177 与各自第二段之后至 0x38e 为 0。两卡 `0x150` 均为首个
  全零行（FF used run 97 行），第二段是独立非零记录。
- 本目录保存双卡只读扫描与两卡 `--fuserows` 实测（卡1
  `fuserows-98-card1.txt`，卡2 `fuserows-d8-card2.txt`）。

## 其他工具观测

- 0.9.7 读取面均正常：`GR_GPC_WINDOW 0x10000` 物理槽、`gr_plan` legacy
  8 槽、`FUSEOPT_PLM 0xffffffff (OPEN)` 无 `[NO_DECODE]`、`FUSEROWS
  PRECHECK` 行、`CANARY` 的 `("other", False)` 文案均符合预期。
- `[FAIL] SS` 与 `[FAIL] ReBAR` 均为预期输出：前者是未解锁状态，
  后者是 pipeline 仅检查 BAR1 的已知限制（H100 config-space 可调 BAR 为
  `BAR2` 128 GiB）。
- 两卡 `RECONF` 都只有 GPC6 读到 `0x00010301`，其余 `badf5040`；
  `OVR` 全 0；`STAT_GPC`/`TPC_DIS`/`OPT`/`DEF`/`CP` 仍为 `badf5040`
  （PL0 不可读或未映射），只读态不能判定任何 TPC 为可恢复 DEF/CP 候选。
- 本目录的两卡原始输出已完整归档；H200 原始输出见
  [../h200-gh100-2335/](../h200-gh100-2335/README.md)。
