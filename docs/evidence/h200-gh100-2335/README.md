# 双卡 H200（GH100，`10de:2335`）只读扫描——家族识别与拓扑首采（业主采集，2026-12-28）

环境：Ubuntu 24.04.5 LTS（kernel `7.0.0-44-generic` x86_64）/
2 × Intel Xeon Platinum 8568Y+（96C/192T）/ 2 TiB RAM /
Lenovo WenTian WA5480 G3（BIOS `t8e104u-1.86`）/ Secure Boot OFF /
NVIDIA UNIX 580.173.02（GSP firmware active）。两张同型卡
（SUBSYS `18BE10DE`，BDF `16:00.0` / `38:00.0`），只读采集，无写入。
原始输出见 [diag-unlock-2x.txt](diag-unlock-2x.txt)。

## 只读面要点（两卡逐字节一致）

| 字段 | 读数 | 解读 |
|---|---|---|
| `PMC_BOOT_0` | `0x180000a1` | die `0x180` = **GH100 / Hopper**（`nv_arch.h` HOPPER=0x180） |
| `GR_TOPO_409604` | `0x180c0008` | `gpc_count=8`（bits[4:0]）、`rop_partitions=12`（bits[20:16]）、`fbio_slots=24`（byte3）、byte1=0；与 PTOP GPC=8 一致。解码锚只在 TU10x/GA10x/AD10x 定标过，Hopper 语义按原始字保留 |
| `PTOP 0x022430/0x022434` | `8` / `9` | GPC=8；TPC/GPC 原始值 **9**，工具旧边界 `1..=8` 把它印成 `n/a`。8 GPC × 9 TPC × 2 SM = 144 SM 满 die（GH100 满血几何；H200 产品 SKU 132 SM 留待下一轮 TPC status 确认） |
| `RING_ENUM_GPC/FBP/LTC/SYS` | `8 / 12 / 24 / 1` | `0x00120070 = 0x00100401`（count=1, c_count=1）；GR/ring 枚举都报 8 GPC |
| `RING_START_RESULTS` | `0x00000001` | connectivity PASS；`RING_GLOBAL_CTL/COMMAND/INTR0/INTR1` 全 0，`RING_DEBUG` INVALID |
| `RING_PRIV_LEVEL_MASK` / `RING_RESET_PLM` | `0xffffff8f` / `0xffffff8f` | 均 closed (stock)，读 0xf / 写 0x8 |
| `GPC_RS_MAP 0x1200c0..ec` | 可读 8/12，idx **8,9,10,11** = `PRIV_VIOLATION`（`0xbadf5040`） | 12 槽是 Ada 宽度；GH100 只有 8 GPC，后半 4 槽不存在/无解码 |
| config-space ReBAR | cap `@0x0134`，1 个 resizable BAR；`BAR2` 支持 256G..64M，current `262144 MiB` (size_idx 18) | 256 GiB 孔径；与 H200 141 GiB HBM 的驱动/产品层显存划分是不同测量面（同 GB202 的 nvidia-smi BAR 与 cap 空间辨析） |
| 链路 | `LnkCap` max Gen5 x16，`LnkSta` Gen5 x16，`LnkCtl2` TLS Gen5 | — |
| XVE reset window | config `0x700 = 0x00000000` | 无 XVE reset-control 窗口 |
| 电源 | 两卡 PMCSR D0，root port 15:01.0 / 37:01.0 D0 | 导轨在位；Linux `power/control=auto`，`DynamicPowerManagement=3`（RTD3 提示照常打印；本卡无解锁态可丢） |

## 本轮限制（工具侧，已在同日修正）

本轮 `diag-unlock.py` 的 `family_of()` 把 Hopper 映射为 `("hopper", None)`，
因此打印 `VERDICT: family recognized - FEAT addresses not mapped for this family
(diagnosis only)`，只走到拓扑块；核心 / FEAT 簇 / 熔丝探测都没有采集。
`family_verdict_by_devid()` 也把 `0x2335` 标成 "outside the tu10x/ga10x/ad10x
families - OUT-OF-SCOPE"（事务范围结论正确，但缺少 Hopper 名称）。

同日工具改动（die 0x180 只读完整扫描面）：

- `diag-unlock.py` / `ssdiag`：Hopper 映射到与 Ampere/Ada/Blackwell 共用的
  `0x823xxx` FEAT 簇（`FEAT_OVR_PLM 0x00823804`、`SS0 0x0082381C`、
  `SS1 0x00823820`、`READOUT_1 0x00823818`）；仅诊断/只读，**无解锁事务路径**，
  `--reapply` 对 Hopper 显式拒绝。
- 新增 GH100 die 布局（`0x180`，8 GPC × 9 TPC × 2 SM = 72 TPC / 144 SM），
  PTOP TPC/GPC 解码边界放宽到 16（接受 9）；拓扑 family 归入 AmpAda 解码。
- inventory 识别 Hopper `0x2300..=0x23FF` 为 OUT-OF-SCOPE 家族名（不进入
  `IN-SCOPE` 事务家族）。
- 同步放开 Hopper 的 `--fuse-window` / `FUSE_PDI` 读取门，并把全部只读面接入
  Hopper：PTOP/PDI、FEAT 簇、TPC 矩阵（`read_tpc_scan`，GH100 8x9 几何）、
  `gr_plan`（dense 0x8000 分支，Hopper 标签）、拓扑 GR unit/STATUS_OPT_TPC 扫描。
- 写类路径保持拒绝：`--reapply`、`--fuserows`/RIR 对 Hopper 显式 REFUSED。

**下一轮采集**：在 H200 上重跑 `sudo python3 tools/diag-unlock.py`
（以及可选的 `--prom-bit`、`--fuse-window`）即可获得 FEAT 簇/熔丝/核心块完整只读面，
以验证 `0x823xxx` 共享假设并补全 GH100 的 PLM/SS/READOUT 冷值。
