# Tesla T10（TU102）第 5 张样本：GPC2 整 GPC 禁用 + 双 DEF，all-off 零收益（2026-12-26）

> 结论：该卡 `STAT_GPC=0x00000004`（GPC2 整行禁用），活动 GPC 内两个缺口 **GPC3.TPC2** 与 **GPC4.TPC2** 都是 `[DEF]`；`cuts: 0 active-disable OFF, 8 protected defect DEF`。`tpc_unlock = all-off` 没有任何健康 `[OFF]` 可回收（28→28 TPC），属于旧 T10 同类的“双活动缺口均 DEF”零收益样本。**不要用 `all-off-def` 强开 DEF。**

## 原始读回文本（ssdiag TPC 矩阵）

```text
STAT_GPC=0x00000004
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
  GPC0  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC1  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC2  [DEF] [DEF] [DEF] [DEF] [DEF] [DEF]   0 TPC / 0 SM (GPC disabled)
  GPC3  [ ON] [ ON] [DEF] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC4  [ ON] [ ON] [DEF] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC5  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  total: 28/36 TPC active = 56/72 SM (TU102: 6 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 0 active-disable OFF, 8 protected defect DEF
  cells: [ ON]=active TPC, [OFF]=active/SKU/OPT+CTRL disable (yellow), [DEF]=OPT_TPC_DEFECTIVE|DISABLE_CP protected defect (red), [?? ]=unreadable badf status
```

## 判读

- Die：TU102，满 die 36 TPC / 72 SM（6 GPC × 6 TPC × 2 SM）。
- 整 GPC 禁用：`STAT_GPC=0x00000004` → GPC2（bit2）整行禁用，6 个 TPC 槽位全为 `[DEF]`；整 GPC 的拓扑锁存在 EFI/运行时无法刷新，不能补回。
- 活动 GPC 缺口：GPC3.TPC2 `[DEF]`、GPC4.TPC2 `[DEF]`；合计 28/36 TPC active = 56/72 SM。
- `all-off` 保护边界：`safe = opt_dis & (defective | disable_cp)`；本卡 2 个活动缺口都有 DEF/CP 保护位，所以无健康 OFF 可清，`all-off` 结果仍是 28/36 TPC。
- 风险边界：`all-off-def` 会打开 DEF/整 GPC 缺陷位，按既有 T10 证据会很快触发 `CUDA_ERROR_ILLEGAL_ADDRESS` / 驱动事件；本卡不要尝试。
- 放进 T10 样本分布看：目前 5 张 T10 都保持“1 个整 GPC 禁用 + 2 个活动 TPC 缺口”的 28/36 TPC 基线；其中 3 张有 1/1/2 个健康 OFF（`../tu102-t10-tpc-unlock-samples-1225/`），本卡与旧 T10 为 0 OFF（两活动缺口均 DEF）。`all-off` 收益为 0/0/1/1/2 个 TPC，说明 TPC 缺口是 OFF 还是 DEF 随卡体质变化。

## 证据

- 来源：2026-12-26 操作者提供的 ssdiag TPC 矩阵文本（本目录未附原始截图/loader.log；仅有上述文本读回）。
- 同系列多卡证据：[`../tu102-t10-tpc-unlock-samples-1225/README.md`](../tu102-t10-tpc-unlock-samples-1225/README.md)。
