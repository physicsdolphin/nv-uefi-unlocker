# Issue #356 — Dell 笔记本 Quadro RTX 5000 16 GB（TU104）：4K 屏小字体 + 慢速滚动（核显 GOP 性能问题）

来源：[issue #356](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/356)（2026-12-22 报，报告者 `Black6spdZ`）
归档日期：2026-12-23

## 结论先行

- 报告者使用官方 **v2.2.1** 从 U 盘启动，报告 **Dell 笔记本 + Quadro RTX 5000 16 GB "tu104"** 解锁成功；唯一的问题是 4K 笔记本屏上字体很小、控制台约 0.5 s 才刷新一行，整轮 handoff 前耗时接近 2 分钟。
- 该现象符合已知的 **核显（iGPU）GOP 文本输出极慢** 家族（[#331](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/331#issuecomment-7727407947) 及后续回复、[#356](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/356)）：混合/核显驱动显示时，UEFI console 由核显 GOP 输出，部分笔记本核显 GOP 的文本重绘性能极差；小字体是 4K 面板下固件 console 模式的正常结果，不是解锁事务失败。
- 已回复建议在 U 盘根目录 `tx.ini` 使用 `no_console = true`（配合 `i_know_what_i_am_doing = 5` 等 armed marker；保留 `loader.log` 但不回显），如需更快可加 `output = ultrafast`。

## 平台与报告信息

| 项 | 值 |
| --- | --- |
| 报告者 | `Black6spdZ` |
| 机器 | Dell 笔记本（具体型号未提供） |
| GPU | Quadro RTX 5000 16 GB（TU104；具体设备 ID / 移动版或桌面版未提供）；报告者称 `"tu104"` |
| 工具 | 官方 **v2.2.1** |
| 进入方式 | U 盘启动 |
| 症状 | 4K 屏 `very small font`，文本约 0.5 s/行刷新；从启动到 handoff 接近 2 分钟；解锁本身成功 |
| 证据 | 暂无附件；无 `loader.log`、无 PCI ID / VBIOS、无 `ssdiag`、无性能数据 |

## 问题定性与建议

- **不是事务失败/显卡性能问题**：慢在 UEFI 文本 console 的逐行回显，不是 unlock 或 GPU 计算；核显 GOP 的文本重绘由同步调用完成，日志文件本身仍正常写入。相关机制与案例见 #331、#356 及 `docs/tx-ini.md`。
- **建议配置**：

```ini
i_know_what_i_am_doing = 5
no_console = true
output = ultrafast
```

`no_console = true` 保留 `loader.log` 但彻底关闭 console mirror；`output = ultrafast` 可进一步减少日志细节（保留阶段摘要与读回裁决行）；如后续需要排障证据，不建议使用 `no_log = true` / `log_commit = off`。

## 待补证据（与 Quadro 工作站卡的特殊问题）

1. **完整 `loader.log`**：确认 `device 10de:xxxx -> asset family 'tu10x'`、`TX: execution verified`、`SELECTOR RESULT`、`HANDOFF-OUT` 和 `tu10x:unlock=true`；并核对 GPU 实际 PCI ID、VBIOS、显示由核显还是独显输出（GOP-PROBE / HANDOFF 段）。
2. **原始是否被锁速率（locked baseline）**：`Quadro RTX 5000` 属于工作站卡，理论上可能出厂即全速或使用不同的产品分档钳制；本条目前**没有**解锁前读回或锁定态性能基线。请报告者补充：
   - 正常（未刷 U 盘）启动时在系统内运行 `ssdiag`（或同 boot 解锁前后双态），记录 `PLM` / `SS0` / `SS1` / `FEAT_READOUT_1`，确认出厂态是否 `NOT_UNLOCKED` 以及解锁是否实际改变了选择器；
   - 或同脚本锁定态 vs 解锁态 FP16→FP32accumulate GEMM / `clamp_eval` A/B（FP32 对照），确认是否有可测的速率差。
3. **精确设备身份**：通过 `ssdiag --inventory` / `python3 tools/diag-unlock.py --inventory` 或完整日志补齐 PCI ID、SUBSYS、VBIOS、GPU 型号（Quadro RTX 5000 Mobile 还是桌面版）与笔记本型号。
4. 若 `no_console = true` 后速度恢复，请回报前后耗时，便于归档这一例的 GOP 优化结果。

## 目前定级

暂记为 **社区字段报告（无附件/无系统内读回/无锁定态基线）**，见 `docs/community-reports.md` 与 `docs/compatibility.md` 的 TU104 备注；在补齐日志与基线之前不作为新的已验证设备样本计级。

## 原始信息

- Issue: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/356
- 首次回复（慢 GOP 说明与 `no_console`/`ultrafast` 建议）: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/356#issuecomment-7951905440
- 报告者补充（Dell 笔记本 Quadro RTX 5000 16GB "tu104"）: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/356#issuecomment-7965614996
