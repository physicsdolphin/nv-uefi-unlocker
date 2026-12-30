# D#216 评论 20797059 — 桌面 RTX 5060 Ti（GB206 `2d04`）Linux 595.99.02 只读样本（2026-12-27）

来源：[Discussion #216 评论 20797059](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/216#discussioncomment-20797059)（报告者 `dyalanmunsami-pixel`，2026-12-27T11:09:13Z；归档日期 2026-12-30）

## 结论先行

- 在双 GPU Linux 主机上运行 `collect_gb206_comparison.py`，非 root（euid 1000），只读、无寄存器写；GPU 为 NVIDIA GeForce RTX 5060 Ti（桌面），`10de:2d04`（GB206），BDF `0000:09:00.0`，minor 0；驱动 `595.99.02`（与 DRIVER 匹配）；内核 `7.0.0-44-generic`（Zorin OS 18.1，Ubuntu noble base）。
- 采集时显卡正在服务 LLM 推理负载，请求完成、状态 `0x0`，未观察到扰动。
- **结果**：控制字 `0x820c38/3c/40 = 0xc0/0xc0/0xc0`，status `0x0`；候选字 `0x820838/3c/40` status `0x4`（已记录的 valid partial-result 形态）；无寄存器写（`"register_writes": false`）。
- 报告者指出多 GPU 主机需给采集器打补丁：`identify()` 拒绝任何多于一张 NVIDIA GPU 的主机；他在脚本中过滤 `nvidia-smi` 行到 GB206 ID（`0x2D5910DE`, `0x2D0410DE`），六次固定读与控制调用未改。

## 判读与限制

1. 这是 D#216 征集的桌面 GB206 只读样本之一（与 X99 #168 桌面样本独立）；数值支持 GB206 桌面 `0x820c38/3c/40=0xc0`（全 6 TPC）与候选 CTRL 字 `status=0x4` 的形态。
2. 采集走旧 `collect_gb206_comparison.py` 只读路径，不是 ssdiag；非 root、单次；无完整 ssdiag/矩阵/PLM dump，无解锁事务（Blackwell 事务路径未支持）。
3. 维护者已于 2026-12-28 在 #216 回复，说明 ssdiag 0.9.12 的 GB20x 解码修正并请报告者用新工具复跑；本条为原始只读样本留档。

## 关联

- 文档：`docs/blackwell-gb20x-status.md`（§1 只读面 / §1.4 三卡批次）
- 原讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/216#discussioncomment-20797059>
