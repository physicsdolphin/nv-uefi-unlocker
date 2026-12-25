# RTX 2060 Mobile（TU106，`10de:1f11`）：Windows 宿主工具移植实现 30→36 SM（2026-12-25）

> 来源：issue #342 comment [`8072066354`](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/342#issuecomment-8072066354)，作者 @avada-z（2026-12-25）。原文摘要与数据如下；操作者说明这是 Windows 自签名宿主驱动/工具移植，未走 UEFI 阶段。

## 结果

- 卡：RTX 2060 Mobile（TU106，`10de:1f11`，原厂 30 SM / 15 TPC）。
- 路径：Windows 宿主工具（legacy CPU-RM 驱动 592.00）移植 Row-0/1 re-sense 序列，使用 12 写 all-gates payload（SHA-256 `91065d95…`），**无 UEFI 阶段**，首次尝试成功。
- 读回：`OPT 1/1/1 → 0/0/0`、`CTRL 0/0/0`、`STATUS 1/1/1 → 0/0/0`，活动 **15→18 TPC / 30→36 SM**。
- 驱动启动后（`nvlddmkm`）读回相同；CUDA 报告 `CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT = 36`，测得 36 个不同 `%smid`（0..35）；INT/FP32 kernel 在每个 SM 上结果一致；3.6M 个 FP16 256×256 乘积逐位一致，抽样与 CPU FP64 参考误差不超过 0.031。
- 性能（两列均开 tensor 解锁，同 ~88 W 限制，36 SM 仅一轮）：

| 负载 | 30 SM | 36 SM |
|---|---:|---:|
| transformer block training, FP16 autocast | 45.0–45.6 it/s | 48.8 it/s |
| FP32 GEMM 4096 | 4.0 TF | 4.5 TF |
| FP16 GEMM, FP16 accumulate | 25.9–26.9 TF | 30.4 TF |
| FP16 GEMM, FP32 accumulate | 24.2–24.5 TF | 23.4 TF |

操作者注：per clock 提升 18–25%，但笔记本受功耗墙限制会降频（最后一行约 920→750 MHz）。

## 操作者原始读回摘录

```text
[start] OPT 1/1/1 CTRL 0/0/0 STATUS 1/1/1 EN=0
  TPC windows: GPC0 TTTTT. GPC1 TTTTT. GPC2 TTTTT.  -> 15 TPC / 30 SM
sec done: halted=1 plm=0xffffffff mailbox=0:0
gate 409650 = ffffffff, 0210e0 = ffffffff, 0210dc = ffffffff
sense rows 0/1: done, FUSECTRL c0040000, DEBUGCTRL 00000000, FUSEWDATA 00000000
  021324 00000004 -> 00000000  (expected, not restorable)
  0215a8 00000001 -> 00000000  (expected, not restorable)
  021410 021434 02163c 021640 021644 0216fc 02174c 021778: 1 -> 0, restored
shadows restored: 8, failed: 0
[after] OPT 0/0/0 CTRL 0/0/0 STATUS 0/0/0 EN=1
  TPC windows: GPC0 TTTTTT GPC1 TTTTTT GPC2 TTTTTT  -> 18 TPC / 36 SM
```

## 边界与待测

- **Optimus 空闲 D3**：操作者预计 dGPU 空闲进入 D3 后，按 36 SM 配置的驱动可能回退到 30 SM；工具因此保持一个小 CUDA context 保活，并设计为退出前恢复 cut。
- **退出恢复路径尚未测试**。
- 该样本证明 Windows 宿主工具移植可行（TU106 + legacy CPU-RM 592.00），不等于所有 16 系/移动平台已可用；TU11x 仍需新 TPC payload 与驱动接受验证。
- 本目录只归档操作者在 issue #342 的文本报告；未附其工具源码或完整日志文件。
