# 桌面 RTX 5070（GB203，10de:2c09）只读拓扑

这张卡启用了 **24/42 个 TPC，合计 48/84 个 SM**。项目已有的
[GB205 桌面 RTX 5070 样本](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/02f2895f3990c1f2614cccd8b8199bab66d28c25/docs/evidence/issue237-0821-batch/README.md)（`10de:2f04`）
启用了 24/25 个 TPC。两张卡都报告 48 个 SM，但芯片和完整拓扑不同。

## 样本与读数

单卡，Windows，NVIDIA 驱动 621.40，`ssdiag 0.9.13`。设备清单给出
`10de:2c09`，拓扑输出给出 `PMC_BOOT_0=0x1b3000a1`（GB203）。
本次仅在系统内采集只读数据，未测试解锁或性能。

[ssdiag 输出节选](ssdiag-0.9.13-redacted.txt)按物理 GPC 编号排列。
每个 GPC 有 6 个 TPC。`STATUS` 的低 6 位依次对应 TPC0 至 TPC5，1 表示关闭。
`STAT_GPC` 低 7 位为 `0x09`，对应 GPC0、GPC3 整组关闭。

| 物理 GPC | 每组 STATUS | 每组关闭的 TPC | 每组启用的 TPC |
| --- | --- | --- | ---: |
| 0、3 | `0xff` | 整组 | 0 |
| 1 | `0xc5` | TPC0、TPC2 | 4 |
| 2、4、5、6 | `0xc1` | TPC0 | 5 |

完整芯片的 42 个 TPC 中，24 个启用，12 个随 GPC 整组关闭，另有 6 个在工作中的 GPC 内关闭。
每个 TPC 含 2 个 SM。另用 CUDA 驱动接口读到 48 个 SM，用 NVML 读到 6,144 个 CUDA 核心，与矩阵合计一致。

## 判读边界

这 6 个局部关闭的 TPC 所在行均标为 `DEF/CP map n/a`。例如，GPC1 的
`DEFECTIVE`、`DISABLE_CP` 和 `RECONF` 均返回 `0xbadf5040`（`PRIV_VIOLATION`）。
因此 `0 RECONF` 和 `0 DEF` 只表示本次没有确认相应类别。
无法据此区分产品裁剪与硬件缺陷，也不能认定 GPC1.TPC2 可恢复。

## 证据范围

附件仅保留 `ssdiag` 的拓扑、分类与判读警告。设备清单、环境信息和独立的 CUDA、NVML 读数未附在节选中。
所选行的内容和顺序保持不变，统一为 UTF-8、LF 换行。下列校验值只对应脱敏节选。

- 20 行，2,141 字节
- SHA-256 `8b9434845971be01839f3a17826ddba277fbfafbd15c2955e42dbfd4b75ac916`
