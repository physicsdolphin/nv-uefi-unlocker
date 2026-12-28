# RTX 2080 Ti（TU102）TPC 矩阵实读：GPC1.TPC3 + GPC4.TPC3 均为 `[DEF]`（2026-12-26）

> 结论：这张 RTX 2080 Ti 的 2 个缺失 TPC 都是受保护的缺陷屏蔽（`[DEF]`），不是可回收的健康 SKU/OPT 裁剪；`tpc_unlock = all-off` 会跳过 `[DEF]`，因此本卡没有 TPC 可回收。**这是个例，不代表所有 2080 Ti 都是缺陷屏蔽**——公开样本中仍有带健康 `[OFF]` 缺口、可 68→70/72 SM 的卡；结论仍是“必须逐卡读回 OFF/DEF”。

## 读回结果

- Die：TU102，满 die 36 TPC / 72 SM（6 GPC × 6 TPC × 2 SM）
- 拓扑：`STATUS_OPT_GPC = 0x00000000`（6/6 GPC 全活，无整 GPC 禁用）、`OPT_GPC_DISABLE = 0x00000000`、`OPT_GPC_DEFECTIVE = 0x00000000`
- `GR_GPC_WINDOW` 活动 TPC 计数：GPC0=6、GPC1=5、GPC2=6、GPC3=6、GPC4=5、GPC5=6；`GR_UNIT_TPC sum=34`，`STATUS_OPT_TPC_GPC active=34/36 (MATCH)`
- TPC 矩阵（截图）：

```text
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5  active
GPC0  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
GPC1  [ ON] [ ON] [ ON] [DEF] [ ON] [ ON]   5 TPC / 10 SM
GPC2  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
GPC3  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
GPC4  [ ON] [ ON] [ ON] [DEF] [ ON] [ ON]   5 TPC / 10 SM
GPC5  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
total: 34/36 TPC active = 68/72 SM (TU102: 6 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
```

- 两个缺口位置：**GPC1.TPC3 `[DEF]`** 与 **GPC4.TPC3 `[DEF]`**；其余 34 个 TPC 全部 `[ ON]`。
- 无整 GPC 禁用行，无 `[??]` 不可读状态。此前同卡 topology dump 中 `0x0823xxx=0xbadf5040` 是 TU102 对 Ampere/Ada 偏移的跨代探针读数，不代表 TPC 状态。

## 判读

- `[DEF]` 表示 `OPT_TPC_DEFECTIVE | DISABLE_CP` 保护位存在；`all-off` 的 `safe = opt_dis & (defective | disable_cp)` 会保留这些位，所以本卡 `tpc_unlock = all-off` **不能**从 34/36 提到 36/36（68→72 SM 不可行）。
- 这与公开样本趋势不矛盾：公开 6 份 2080 Ti dump 中“至少有一个非缺陷禁用 TPC”是概率/样本观察，不是每张 2080 Ti 都保证可回收；本卡两个缺口均为 DEF，属个例，再次说明必须逐卡 `ssdiag` 读回 OFF/DEF。
- `[DEF]` 通常代表真实缺陷，不能用 `all-off-def` 强开作为常规可用 SM（既有 T10 证据：开 DEF 后 CUDA 首核 `CUDA_ERROR_ILLEGAL_ADDRESS`）。**2026-12-27 补充个案**：D#358 评论 20808230 的 2 张 2080 Ti 中，1 个 DEF（GPU0 `GPC0.TPC3`）强开后 72 SM 测试通过，另 1 个 DEF（GPU1 `GPC4.TPC1`）压测约 37 s 报 Xid 13/43——极少数 DEF 可能可用但概率很小（出厂批量判定通常可靠），详见 [d358-1e07-2080ti-alloffdef-1227](../d358-1e07-2080ti-alloffdef-1227/README.md)；不改变“逐卡读回、`all-off` 为默认、`all-off-def` 仅诊断”的结论。

## 文件

| 文件 | 内容 | 尺寸/字节 | SHA-256 |
|---|---|---|---|
| [`ssdiag-tpc-2080ti-def.png`](ssdiag-tpc-2080ti-def.png) | 2080 Ti TPC 矩阵截图：GPC1.TPC3 `[DEF]`、GPC4.TPC3 `[DEF]`，34/36 TPC / 68/72 SM | 1078×208 / 173756 B | `3093c1970fcebed2159af8635a081f0d98fb7d2b73e1c16bab3800e5ee329331` |
