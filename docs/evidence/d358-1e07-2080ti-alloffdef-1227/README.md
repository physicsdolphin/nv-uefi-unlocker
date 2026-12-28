# D#358 评论 20808230 — RTX 2080 Ti ×2（TU102）：`all-off-def` 强开 DEF 核测试（2026-12-27）

来源：
- [Discussion #358 评论 20808230](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20808230)（报告者 `AltairGH`，2026-12-27 19:49:24Z）
- 上下文：[Discussion #358 评论 20776420](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20776420)（同一报告者，2026-12-26 18:35:51Z；两张卡的厂态/`all-off` 矩阵）

归档日期：2026-12-28

## 结论先行

- 两张 RTX 2080 Ti（魔改 22 GB 显存，`10de:1e07`，TU102 Die `0x162`，`PMC_BOOT_0=0x162000a1`，VBIOS `90.02.42.00.8B`，驱动 `620.73.04`；满 die 6 GPC × 6 TPC × 2 SM = 36 TPC / 72 SM），厂态均为 **34/36 TPC = 68/72 SM**，缺口都是 **1 个健康 `[OFF]` + 1 个 `[DEF]`**：
  - GPU0：`GPC0.TPC3 [DEF]` + `GPC1.TPC0 [OFF]`
  - GPU1：`GPC0.TPC0 [OFF]` + `GPC4.TPC1 [DEF]`
- `tpc_unlock = all-off` 回收健康 OFF（各 1 个）→ 35/36 TPC = 70/72 SM；`all-off-def` 进一步强开 DEF → 36/36 TPC = 72/72 SM。
- **强开 DEF 的实测结果：2 个 DEF 中 1 个通过全部测试（GPU0，72 SM）；1 个在压力测试约 37 秒后报错（GPU1：Xid 13 `Graphics SM Warp Exception on (GPC 4, TPC 1, SM 1): PC Overflow` + Xid 43），报错位置与 GPU1 的 DEF 位置 `GPC4.TPC1` 精确对应。**
- 之后改配为 **GPU0 72 SM / GPU1 70 SM**（即 GPU0 保留 DEF 开启、GPU1 退回 `all-off`），多次测试无报错；ComfyUI 生图 136 次、vLLM 聊天补全 711 次无报错。
- 报告者结论（原文）：**“以上，部分DEF核心或许有开启使用的可能。”**
- **业主评注（2026-12-28）**：有的 DEFECTIVE 开出来可能是能用的，但**概率很小**——出厂批量判定一般不太会出低级错误；`all-off-def` 仍只应作为诊断/个案试验臂，不应当作日常默认解锁路径。

## 原文（评论 20808230）

> 关于对DEF核心的测试：
> 对上文中的两张2080ti使用 all-off-def 解开DEF核进行了测试，检查这些DEF核是否会真的引发报错
>
> 解开两张卡的DEF核后，分别测试了两张卡，其中GPU0通过了全部测试，GPU1则在压力测试途中（约37秒）出现报错：
> NVRM: Xid (PCI:0000:02:00): 13 ... Graphics SM Warp Exception
> on (GPC 4, TPC 1, SM 1): PC Overflow
> NVRM: Xid (PCI:0000:02:00): 43 ...
>
> 再将两张显卡配置为 GPU0 72 SM / GPU1 70 SM 后进行多次测试，无报错发生
> 再分别使用ComfyUI和vLLM服务进行实际服务负载（生图 136 次，聊天补全711次），无报错发生
>
> 以上，部分DEF核心或许有开启使用的可能。

## 两张卡的矩阵上下文（评论 20776420）

厂态两张卡均为 `STAT_GPC / OPT_GPC_DISABLE / OPT_GPC_DEFECTIVE = 0x00000000 / 0x00000000 / 0x00000000`（6/6 GPC 活动）。

### GPU0

| 状态 | GPC0.TPC3 | GPC1.TPC0 | TPC / SM |
|---|---|---|---|
| 厂态（before） | `[DEF]` | `[OFF]` | 34 / 68 |
| `tpc_unlock = all-off`（after） | `[DEF]` 保留 | `[ON]`（回收） | 35 / 70 |
| `all-off-def`（强开 DEF，评论 20808230） | `[ON]` | `[ON]` | 36 / 72 |

- `all-off-def` 强开 `GPC0.TPC3` 后 GPU0 通过全部测试。
- 之后配置为 72 SM（DEF 保持开启）重复测试，无报错。

### GPU1

| 状态 | GPC0.TPC0 | GPC4.TPC1 | TPC / SM |
|---|---|---|---|
| 厂态（before） | `[OFF]` | `[DEF]` | 34 / 68 |
| `tpc_unlock = all-off`（after） | `[ON]`（回收） | `[DEF]` 保留 | 35 / 70 |
| `all-off-def`（强开 DEF，评论 20808230） | `[ON]` | `[ON]` | 36 / 72 |

- `all-off-def` 强开 `GPC4.TPC1` 后，GPU1 在压力测试约 37 s 报 Xid 13（GPC 4, TPC 1, SM 1，PC Overflow）+ Xid 43。
- 退回 70 SM（`all-off`，`GPC4.TPC1` 保持 DEF）后重复测试无报错。

## 判读与限制

1. **“DEF 核并非 100% 不可用”获得一份个案证据**：本样本 2 个 DEF 中 GPU0 的 `GPC0.TPC3` 在测试中可用（72 SM）；GPU1 的 `GPC4.TPC1` 则被压测在 37 s 内抓到 Xid 13/43，且故障 SM 坐标与 DEF 位置完全吻合——反过来也验证了 DEF 标记对真实缺陷位置的指向性。
2. **概率预期仍应很低**：DEF 来自出厂/批量筛选与缺陷记录，自动化筛选很少出现低级误标；本报告 n=2 卡，不能外推为“DEF 普遍可开”。业主口径：有的 DEF 可能能用，但概率很小。
3. **原评论未给出测试细节**：GPU0 的“全部测试”具体项目/时长/校验方式、GPU1 的压力测试种类均未展开；无原始 `loader.log`/`ssdiag`/Xid 完整日志/驱动 SM 计数附件归档。
4. **应用负载归属存在表述含糊**：改配为 GPU0 72 SM / GPU1 70 SM 后的“多次测试无报错”，以及 ComfyUI 136 次生图 / vLLM 711 次补全，原文未逐项注明是在 GPU0（DEF 开、72 SM）还是两卡上分别执行；按上下文应是改配后的配置，但不能据此把应用负载稳定归因于 72 SM 单卡。
5. **`all-off-def` 仍只建议诊断使用**：强开 DEF 存在 CUDA 错误、Xid、驱动崩溃/挂死风险（参见 T10 DEF 风险臂证据）；若个案尝试，必须做长时压力 + CUDA 数值校验（NaN/Inf/结果对比）+ Xid/ECC 监控，且不应作为默认解锁目标。

## 关联

- T10 DEF 风险臂（强开 DEF 的失败形态）：[tu102-t10-def-tpc-1225](../tu102-t10-def-tpc-1225/README.md)、[tu102-t10-1226-def-tpc](../tu102-t10-1226-def-tpc/README.md)
- 2080 Ti 2 DEF 无回收样本：[tu102-2080ti-def-tpc-1226](../tu102-2080ti-def-tpc-1226/README.md)
- 2080 Ti 2 OFF → 72 SM 成功样本：[issue362-1e07-2080ti-tpc-legacy](../issue362-1e07-2080ti-tpc-legacy/README.md)
- 2080 Ti 1 OFF + 1 DEF → 70 SM 样本：[issue363-1e07-2080ti-1off-1def](../issue363-1e07-2080ti-1off-1def/README.md)
- 文档更新：`docs/turing-tpc-unlock-matrix.md`（2080 Ti 行与验证要点）、`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`
