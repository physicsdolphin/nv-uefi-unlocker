# D#358 评论 20831450 — GTX 1650 SUPER（TU116）：两个缺失 TPC 均为 DEF（20/24 SM，开核失败）

来源：[Discussion #358 评论 20831450](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20831450)（报告者 `SODIUMWATER`，2026-12-28T12:15:19Z）
归档日期：2026-12-28

## 结论先行

- 报告者自述 **GTX 1650 SUPER**（TU116，满 die 3 GPC × 4 TPC × 2 SM = **12 TPC / 24 SM**），给出只读 TPC 矩阵并称「GTX1650SUPER开核失败，都是DEF」。
- **两个缺口均为受保护缺陷 `[DEF]`**：`GPC0.TPC3` 与 `GPC2.TPC3`；每个对应 GPC 的 `OPT_TPC_GPC_DISABLE=0x08`、`CTRL_OPT_TPC_GPC=0x00000000`、`OPT_TPC_DEFECTIVE=0x08`、`DISABLE_CP=0x08`（`OPT=DEFECTIVE=DISABLE_CP=0x08`）；`STATUS=0x38`（含 4-TPC/GPC 固定高位）。GPC1 为四 TPC 全 ON（`STATUS=0x30`，`OPT=CTRL=DEFECTIVE=DISABLE_CP=0`）。
- 矩阵合计 **10/12 TPC active = 20/24 SM**（`GPC0`/`GPC2` 各 3 TPC / 6 SM，`GPC1` 4 TPC / 8 SM）；`cuts: 0 fuse/OFF (yellow), 0 RECONF (orange), 2 protected defect DEF`。
- **没有健康 `[OFF]` 或 `[RECONF]` 候选可回收**：即便未来补齐 `tu11x` 的 TPC 门 payload 与驱动接受问题，`tpc_unlock = all-off` 也会保留 DEF 位，不能从本卡回收这 2 个 TPC；`all-off-def` 只属诊断/强开臂（T10 等证据显示 DEF 强开有 CUDA 错误/Xid/挂死风险），不应作为日常解锁目标。
- 限制：评论未提供 PCI ID、SUBSYS、VBIOS、主板、OS/驱动版本、工具版本或是否实际运行过 EFI/事务；无原始日志附件，仅有内联只读矩阵。不能仅凭评论确认该卡 device ID 与 `docs/turing-tpc-unlock-matrix.md` 中 GTX 1650 Super 的 `2187` 对应关系。

## 报告原文

> GTX1650SUPER开核失败，都是DEF
> ```
>       GPC    STATUS      OPT         CTRL        DEFECTIVE   DISABLE_CP
>       GPC0   0x00000038  0x00000008  0x00000000  0x00000008  0x00000008
>       GPC1   0x00000030  0x00000000  0x00000000  0x00000000  0x00000000
>       GPC2   0x00000038  0x00000008  0x00000000  0x00000008  0x00000008
>       STAT_GPC=0x00000038
>       PTOP_FS_STATUS(0x022470)=0x0000001d
>         TPC0  TPC1  TPC2  TPC3   active
>   GPC0  [ ON] [ ON] [ ON] [DEF]   3 TPC / 6 SM
>   GPC1  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
>   GPC2  [ ON] [ ON] [ ON] [DEF]   3 TPC / 6 SM
>   total: 10/12 TPC active = 20/24 SM (TU116: 3 GPC x 4 TPC x 2 SM; 1 TPC = 2 SM)
>   cuts: 0 fuse/OFF (yellow), 0 RECONF (orange), 2 protected defect DEF
>   cells: [ ON]=active TPC, [OFF]=fuse/OPT/CTRL disable (yellow), [REC]=RECONF cut (orange), [DEF]=OPT_TPC_DEFECTIVE|DISABLE_CP protected defect (red; orange brackets if RECONF also active), [?? ]=unreadable badf status (red)
>   note: 4-TPC/GPC die - STATUS bits [5:4] are hardwired 1 and ignored
> ```

## 矩阵判读

| 项 | GPC0 | GPC1 | GPC2 |
| --- | --- | --- | --- |
| `STATUS_OPT_TPC_GPC` | `0x38` | `0x30` | `0x38` |
| `OPT_TPC_GPCx_DISABLE` | `0x08` | `0x00` | `0x08` |
| `CTRL_OPT_TPC_GPCx` | `0x00` | `0x00` | `0x00` |
| `OPT_TPC_GPCx_DEFECTIVE` | `0x08` | `0x00` | `0x08` |
| `DISABLE_CP` | `0x08` | `0x00` | `0x08` |
| TPC 矩阵 | TPC3 `[DEF]` | 4× `[ON]` | TPC3 `[DEF]` |
| 活动 | 3 TPC / 6 SM | 4 TPC / 8 SM | 3 TPC / 6 SM |

- 两个缺口都同时出现在 `OPT_TPC_DISABLE`、`OPT_TPC_DEFECTIVE`、`DISABLE_CP` 三个字段，且 `CTRL=0`，属于保护性缺陷屏蔽而不是可清除的软禁用/健康 OFF；没有 RECONF 位。
- `STATUS_OPT_TPC_GPC` 的高位 `[5:4]` 在这张 4-TPC/GPC die 上按工具注释为硬连 1、忽略；有效信息是 `0x08` 对应的 TPC3 屏蔽位（`0x30` 为 4 TPC 全开）。
- `STAT_GPC=0x38` 与 `PTOP_FS_STATUS(0x022470)=0x1d` 原样保留；评论未解释这两个值，本档案也不对其额外推断。
- 与现有 `docs/turing-tpc-unlock-matrix.md` 的 GTX 1650 SUPER 行一致：原名称为 20/24 TPC = 20 SM（2 TPC / 4 SM 缺口），本报告补充了 `GPC0.TPC3` + `GPC2.TPC3` 双 DEF 的具体形态；但型号/ID 仅来自报告者自述，未给 device ID，不能确认是 `2187` 还是其他 TU116 SKU。

## 判读与限制

1. **只读矩阵，不是完整事务记录**：评论没有给出工具版本、`ssdiag` 完整输出、`loader.log`、EFI 事务结果或错误码；「开核失败」可能只是根据只读矩阵判断无可回收 OFF，也可能包含此前未展示的尝试，无法区分。
2. **身份信息缺失**：未给 PCI ID/SUBSYS/VBIOS/平台/OS/驱动版本；只能按报告者自述视为 GTX 1650 SUPER / TU116 几何。
3. **全 DEF 结论的适用范围**：仅代表本卡（n=1）的缺口形态；同型号不同批次可能是健康 OFF、整 GPC 禁用或其他组合，必须以逐卡 `ssdiag`/`diag-unlock.py` 读回为准。
4. **TU11x 路径仍未解**：如 [tu116-21c4-d27-1210](../tu116-21c4-d27-1210/README.md) 与 `docs/turing-tpc-unlock-matrix.md` 所述，TU116/TU117 尚缺 TPC 门 payload 且 Windows 驱动接受问题未解；本报告不改变该结论。即使路径补齐，本卡的两个 DEF 也不在 `all-off` 的可回收集合内。
5. **`all-off-def` 风险**：强开 DEF 不是常规路径；对照 [tu102-t10-def-tpc-1225](../tu102-t10-def-tpc-1225/README.md)、[tu102-t10-1226-def-tpc](../tu102-t10-1226-def-tpc/README.md) 的 CUDA 错误 / Xid / 挂死风险，以及 D#358 评论 20808230 的 2×2080 Ti `all-off-def` 个案（工程上仅作诊断）。

## 关联

- TU116 EFI 事务与 Windows 驱动拒绝基线：[tu116-21c4-d27-1210](../tu116-21c4-d27-1210/README.md)
- Turing TPC 解锁潜力表 GTX 1650 SUPER 行与判定规则：[docs/turing-tpc-unlock-matrix.md](../../turing-tpc-unlock-matrix.md)
- DEF 强开风险样本：[tu102-t10-def-tpc-1225](../tu102-t10-def-tpc-1225/README.md)、[tu102-t10-1226-def-tpc](../tu102-t10-1226-def-tpc/README.md)
- 文档更新：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（TU102/TU104/TU116 节）、`docs/turing-tpc-unlock-matrix.md`（GTX 1650 SUPER 行）
