# Issue #592 — Gigabyte RTX 2060 6GB（TU104 `10de:1e89`）：rc7 两阶段开核 30→40→48 SM / 3072 CUDA，Time Spy +28.4%（2027-01-02）

来源：[Issue #592](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/592)（报告者 `lostneviruoso`，2027-01-01T17:33:17Z 提交，2027-01-02 01:33 +08；labels `documentation`, `report`, `TU10X`, `desktop`；0 条评论；正文英文）。**没有附件**：报告者说明本地 EFI 日志与 CUDA 读回已保留，但完整系统日志/基准链接因会暴露其余私人系统清单而不公开；归档仅含正文与正文数值。

## 结论先行

- **卡与平台**：Gigabyte GeForce RTX 2060 6 GB GDDR6，TU104 A1，`10DE:1E89`；Windows 11 + NVIDIA 617.42，GSP active；未刷 VBIOS；未改 ReBAR 或 Quadro；未动 DEF/CP override；CPU/主板等系统清单刻意省略。
- **过程**：同一官方 v2.3.0-rc7 USB EFI loader 跑两阶段——Stage 1 先回收已启用 GPC 内的健康 TPC，Stage 2 回收整组禁用的 GPC 与 TPC；对照为不插 U 盘的正常冷启动。
- **EFI 执行结果**：厂态 5/6 GPC、15/24 TPC、30/48 SM（1920 CUDA）→ Stage 1 **20/24 TPC、40 SM（2560 CUDA）**，GPC0 仍禁用 → Stage 2 **6/6 GPC、24/24 TPC、48 SM（3072 CUDA）**，+18 SM / +1152 CUDA（+60%）。EFI 日志记录 15→24 TPC、30→48 SM；post-FLR 拓扑验证 6 GPC 且两阶段均完成；无 DEF/CP override。
- **系统内验证**：Windows 正常启动、NVIDIA 驱动加载；CUDA Driver API 直接查询返回 stock 30 SM、Stage 1 40 SM、Stage 2 48 SM；多项图形基准与 Blender OptiX 渲染在满拓扑下完成；未声称长稳。
- **性能**：
  - **3DMark Time Spy Graphics（2560×1440，DX12）**：stock 1920 CUDA 7658；3072 CUDA（不超显存）9507；3072 CUDA + 显存 7800 MHz / 170 W **9834**（较实测 stock **+28.4%**；该结果在 RTX 2060 图形分排行第 33 名；公开 RTX 2070 平均 9071，9834 高 8.4%——仅为基准对比，非所有游戏优越性声明）。
  - **Unigine Superposition 1.1 1080p Extreme**：4541 stock → 4903（2560 CUDA）→ 5071（3072 CUDA）→ 5429（3072 CUDA + 显存调优），最佳 **+19.6%**。
  - **Blender 3.6.21 Cycles OptiX**（同一合成 1920×1080、96 samples，1 次预热 + 3 次计时中位）：4.066 s stock → 3.968 s（2560 CUDA）→ 3.701 s（3072 CUDA，7800 MHz / 170 W），渲染吞吐 **+9.9%**；测量包含不同时钟/功耗配置，非隔离 SM-only A/B。

## 文件清单

| 文件 | 说明 |
| --- | --- |
| `issue-592-body.md` | 正文全文（英文） |
| `SHA256SUMS.txt` | 本目录文件 SHA-256 清单 |

## 限制条件

- **无原始证据附件**：没有 `loader.log`、`ssdiag` 读回、CUDA 查询输出、tx.ini/marker 或基准截图；数值均为报告者正文自述，归档不补造。
- 单机单报告；未做受控时钟/功耗/温度隔离；两阶段的具体门控、载荷 hash、确认方式未留档。
- 显存 8000 MHz 引起基准不稳定；7800 MHz 完成 Time Spy，进一步调优出现伪影，因此不声称额外超频或长期稳定性；未刷 VBIOS。

## 关联

- 同 `1e89` 参考：#415（整组 GPC 复活 30→44 SM / 6/6 GPC）、[D#584](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/584)（直连 PCIe Gen3 x4 eGPU 30→40 SM，GPC0 DEF 跳过）、D#358 评论 20934856（满 24/24 TPC = 48/48 SM）。
- 兼容性矩阵：`docs/compatibility{,.en}.md` 的 TU102/TU104/TU116 节；社区报告：`docs/community-reports{,.en}.md`。
