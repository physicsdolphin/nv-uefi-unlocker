# Issue #363 + D#358 评论 20801892 — RTX 2080 Ti 11GB（TU102）：1 个健康 OFF + 1 个 DEF → 34→35 TPC / 68→70 SM + SS 解锁

来源（同一报告者 `Pinkyswear-heart`，同一张卡；业主确认两条合并录入）：
- [Discussion #358 评论 20801892](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20801892)（2026-12-27 14:49:24Z）：Windows `ssdiag 0.9.0` 只读矩阵与解锁前后读回
- [Issue #363 "2080ti unlock some SM !"](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/363)（2026-12-27 15:09:48Z）：解锁后 CUDA 12.9 / cuBLAS 8192×8192 短时性能

归档日期：2026-12-28

## 结论先行

- **RTX 2080 Ti 11 GB（TU102，未提供 PCI ID / SUBSYS / VBIOS / 主板 / 驱动版本）**，厂态 **34/36 TPC = 68/72 SM**：6/6 GPC 活动，缺口为 **GPC0.TPC0 健康 `[OFF]`** + **GPC5.TPC1 `[DEF]`**。
- Windows `ssdiag 0.9.0` 只读基线判 `NOT_UNLOCKED`，拓扑校验通过（36 格全部可读）。解锁后用 Windows 侧 **ssdiag + CUDA + NVML 三方确认**：SS 速率限制解除；`all-off` 回收 GPC0.TPC0 → **35/36 TPC = 70/72 SM**，CUDA 核心 4352→4480，GPC5.TPC1 `[DEF]` 保持保护；显存 352-bit / 11 GB 不变。
- Issue #363 补充短时性能：CUDA 12.9 / cuBLAS 8192×8192，6 轮中位 **FP16 Tensor（FP16 累加）95.76 TFLOPS**、**FP16 Tensor（FP32 累加）94.41 TFLOPS**、普通 FP32 13.50 TFLOPS；两种 Tensor 累加模式比例 **94.41/95.76 = 98.6%**（方向与半速钳解除一致）；最高采样温度 39 °C、最高采样功耗 303.4 W；计算正确性抽检通过。**无锁定态同条件基线**，故不能计算提升百分比；长期稳定性仍待验证。
- 与 #362（原厂 2080 Ti，2 个健康 OFF，34→36 TPC / 68→72 SM）及 [tu102-2080ti-def-tpc-1226](../tu102-2080ti-def-tpc-1226/README.md)（2 个 DEF，34/36 无回收）构成 2080 Ti 的三类缺口形态：**2 OFF / 1 OFF+1 DEF / 2 DEF**；`all-off` 只回收健康 OFF，DEF 保留。

## 后续形态（Issue #363 原文）

> 实测算力明显提升，SS 解锁已经生效！
> 刚刚用 CUDA 12.9、cuBLAS 在你的 RTX 2080 Ti 上完成了 6 轮 8192×8192 矩阵运算测试。
>
> 测试项目 | 解锁后实测中位数
> -- | --
> FP16 Tensor（FP16 累加） | 95.76 TFLOPS
> FP16 Tensor（FP32 累加） | 94.41 TFLOPS
> 普通 FP32 | 13.50 TFLOPS
> 测试期间最高采样温度 | 39°C
> 测试期间最高采样功耗 | 303.4 W
> 计算正确性抽检 | ✅ 通过
>
> 由于解锁前没有保存同条件跑分，无法准确计算实际提升百分比。
> 最关键的证据是两种 Tensor 累加模式的算力已经非常接近，达到 98.6% 的比例，符合半速限制解除后的表现。
> 目前短时测试正常，长期稳定性仍待验证

## 厂态 TPC 矩阵与解锁读回（D#358 评论 20801892）

`ssdiag 0.9.0` 只读基线（Windows）：

```text
       TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   启用 SM
GPC0   [OFF] [ON]  [ON]  [ON]  [ON]  [ON]    10
GPC1   [ON]  [ON]  [ON]  [ON]  [ON]  [ON]    12
GPC2   [ON]  [ON]  [ON]  [ON]  [ON]  [ON]    12
GPC3   [ON]  [ON]  [ON]  [ON]  [ON]  [ON]    12
GPC4   [ON]  [ON]  [ON]  [ON]  [ON]  [ON]    12
GPC5   [ON]  [DEF] [ON]  [ON]  [ON]  [ON]    10
```

- 缺口分类：**OFF ×1**（GPC0.TPC0，无缺陷标记）；**DEF ×1**（GPC5.TPC1，缺陷保护）；拓扑校验通过，全部 36 格可读；解锁前 SS 状态 `NOT_UNLOCKED`。
- 解锁后（Windows `ssdiag`、CUDA、NVML 三方读回）：

| 项 | 解锁前 | 解锁后 |
| --- | ---: | ---: |
| SS 算力限制 | 锁定 | ✅ 解除 |
| TPC | 34 | **35** |
| SM | 68 | **70** |
| CUDA 核心（推算） | 4352 | **4480** |
| GPC0.TPC0 | OFF | ✅ ON |
| GPC5.TPC1 | DEF | ✅ 保持 DEF |
| 显存位宽 | 352 bit | 352 bit |
| 显存容量 | 11 GB | 11 GB |

解锁后矩阵：GPC0–GPC4 全 `[ON]`，GPC5 仅 TPC1 为 `[DEF]`（其余 `[ON]`）；共 **35/36 TPC = 70/72 SM**。

## 判读与限制

1. **这是 1 OFF + 1 DEF 的中间形态**：`all-off` 回收唯一健康 OFF（GPC0.TPC0），保留 DEF（GPC5.TPC1），所以停在 35/36 TPC / 70/72 SM；这与同型号 2 OFF（#362→36/36）和 2 DEF（`tu102-2080ti-def-tpc-1226`→无回收）的对照一致。**DEF 不可当日常解锁目标**；此前 T10 强开 DEF 的实验出现 CUDA 错误/Xid/PRI 挂死。
2. **性能口径限制**：仅有解锁后单边短时测试；无锁定态同条件基线、无时钟记录、无方差/长稳/应用负载；普通 FP32 13.50 TFLOPS 与 2080 Ti 正常 FP32 量级一致，但无同机对照。最高温度 39 °C 为短时/采样读数，不能代表长期热稳态；最高功耗 303.4 W 接近常见 2080 Ti 300 W 墙（具体 power limit 未报）。
3. **报告未提供**：PCI ID/SUBSYS/VBIOS/主板/驱动版本、工具版本、`tx.ini`、`loader.log`、完整 `ssdiag`（含 BAR1/ReBAR 段）、锁定态 A/B、长期稳定性结果。当前证据等级：**用户内联 ssdiag 矩阵 + 解锁前后读回 + CUDA 短测数据**（无原始附件归档）。
4. **ReBAR 未提及**：评论/issue 未给 BAR1 aperture 或 ReBAR 状态；如需确认可在同 boot `ssdiag` 中查看（若仍是 256 MiB，可参考 #362 / D#358 的 `rebar = auto` + `rebar_realloc = best-effort` 建议，注意易失 XVE 的 S3 风险）。

## 关联

- 同型号 2 OFF 成功样本：[issue #362](../issue362-1e07-2080ti-tpc-legacy/README.md)（Gigabyte 原厂 2080 Ti 11GB，34→36 TPC / 68→72 SM）
- 同型号 2 DEF 无回收样本：[tu102-2080ti-def-tpc-1226](../tu102-2080ti-def-tpc-1226/README.md)
- 文档更新：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（TU102 行与 TU102/TU104/TU116 节）、`docs/turing-tpc-unlock-matrix.md`（2080 Ti 行与现场样本）
