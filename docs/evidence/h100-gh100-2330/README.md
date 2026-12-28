# 双卡 H100（GH100，`10de:2330`）只读扫描（业主采集，2026-12-28）

环境：Ubuntu 24.04.5 LTS（kernel `6.8.0-138-generic` x86_64）/
2 × Intel Xeon Platinum 8488C（96C/192T）/ 1 TiB RAM（32 × 32 GiB）/
OEM T3DMG Rack Server（BIOS `T3DMG_2PE03.00`）/ Secure Boot OFF /
NVIDIA UNIX 580.173.02（GSP firmware active）。两张同型卡
（`10de:2330`，SUBSYS `16C110DE`，BDF `98:00.0` / `d8:00.0`），
只读采集（`python3 diag-unlock.py`，0.9.7），无写入。

原始输出（1293 行，去掉 shell 提示行）：
[diag-unlock-0.9.7-2x.txt](diag-unlock-0.9.7-2x.txt)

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
  此前 0.9.7 对 Hopper 无条件拒绝；本目录归档的扫描本身不含
  `--fuserows` 写入，实际 row dump 需在 H100 上按 0.9.8 显式运行后
  另行归档（写模式守则/两遍校验/地址复原由工具执行）。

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
