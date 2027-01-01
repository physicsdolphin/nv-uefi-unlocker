# Issue #545 — RTX 4070（AD104，200 W）LLM 实测：NVFP4 MoE 解锁前后无显著增益（2027-01-01）

来源：[Issue #545](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/545)（报告者 `Milor123`，2027-01-01T02:48:02Z 提交；labels `documentation`/`report`/`ada`/`desktop`；归档 2027-01-01，0 条评论）

## 结论先行

- **完整解锁 + 真实应用 A/B，结果是中性/无显著增益**：RTX 4070 12 GB（AD104，200 W；**正文未列 PCI ID / VBIOS / CPU / 主板 / Windows 11 build**），驱动 621.47，CUDA 13.5，48 GB 系统内存。官方 **v2.3.0-rc7** TX build，USB 启动，Secure Boot OFF（自签证书签名），`ssdiag`：`VERDICT [ada]: UNLOCKED (override values live)`，`CANARY intact and SS live`，SS0=`0x88888888`、SS1=`0x8`、Quadro `0x823808→0x03900888`、`FEAT_PLM/XVE_PLM/RECONFIG_PLM=0xffffffff`。
- **拓扑**：AD104 5 GPC × 6 TPC × 2 SM = 60 SM；`23/30 TPC active = 46/60 SM`；GPC0 被实际 fuse 行禁用（不可由 OVR 回收），另有 **1 个 TPC 处于 RECONF**（报告者未运行 OVR race，未指定其 GPC 位置）。
- **A/B 方法**：Basalt-Ada `v0.12.0-ada.3`，Qwen4-35B-A3B NVFP4（稀疏 MoE，3B active），100K context，服务每阶段单独起停、端口 39461；同脚本/同 prompt/同 seed 42，功率墙固定 200 W；每阶段单次测量，无重复/交错。
- **结果（锁态 → 解锁态）**：100K summary prefill 4758→4804 tok/s（**+1.0%**）、decode 148→144（**−2.7%**）；100K needle prefill 6476→6623（**+2.3%**）、decode 150→147（**−2.0%**）；短 prose 424→437（**+2.9%**）、code 196→203（**+3.2%**）。draft acceptance 两阶段相同（58/67/97/78%），输出文本与 needle 答案相同；显存 26.8 GiB（9.7 VRAM + 17.1 RAM）相同；prefill 177–186 W、decode 131–146 W（均低于 200 W 墙），SM 2430–2745 MHz；解锁后 cuBLAS FP32 SGEMM 4096³ 21.50 TFLOPS（约 74% 峰值，健康对照）。
- **结论**：prefill 平均 +1.7%、decode 约 0，均在单次测量噪声内；decode 受 504 GB/s 带宽限制，prefill 热门路径为已全速的 int8/dp4a，且 200 W 墙无余量；与 README “int8/dp4a 已全速、典型 1.5–2× 仅适用于 Tensor 速率墙”一致。未尝试 OVR 回收第 2 个 SM（46→48 SM，理论 +4.3%），报告者认为在 200 W 墙下端到端接近零。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Milor123` |
| Issue | [#545](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/545)（2027-01-01T02:48:02Z；labels `documentation`/`report`/`ada`/`desktop`；0 评论） |
| GPU | RTX 4070 12 GB（AD104，200 W 功耗墙；PCI ID/SUBSYS/VBIOS 未记录） |
| 平台/系统 | Windows 11（build 未记录）；NVIDIA 621.47 / CUDA 13.5；48 GB 系统 RAM；CPU/主板未记录 |
| 工具 | 官方 `nv-uefi-unlocker v2.3.0-rc7` TX build（USB，Secure Boot OFF，自签证书；无 SHA/构建时间）；`ssdiag` 版本未注明 |
| 结果 | `UNLOCKED` + canary intact/SS live；23/30 TPC = 46/60 SM（GPC0 fuse 禁用 + 1 TPC RECONF 未 OVR）；LLM A/B 无显著增益（+1.0~+3.2% prefill/短探针，decode −2~−3%）；cuBLAS FP32 21.50 TFLOPS |

## 判读与限制

1. **身份不完整**：正文只写 RTX 4070 12 GB AD104 / 200 W，未给 PCI ID（常见 `10de:2786`，不能据此确认，也不能排除其他 4070 SKU）、SUBSYS、VBIOS、CPU/主板、Windows 11 build 与 `loader.log`/`tx.ini`；归档按“AD104 RTX 4070 12 GB 200 W”记录。
2. **无原始寄存器抓取**：`ssdiag` 的 UNLOCKED/拓扑数值仅来自正文转述，未附原始 dump；无 in-OS TPC 逐行矩阵/`%smid` 复核；GPC0 fuse 禁用与 1 个 RECONF 的 GPC 位置无法从本档案复原。
3. **A/B 强度**：每阶段仅一次测量、跨 boot、无重复方差/交错；decode 波动约 2–3%，prefill +1–3% 不能视为显著增益；功耗/SM 时钟为 `nvidia-smi` 0.5 s 采样区间，非积分能量；200 W 墙下结论外推到其他卡/模型需谨慎。
4. **应用与工具范围**：仅一个 NVFP4 MoE 推理引擎/模型/100K 上下文；未测 Tensor GEMM 基准、`--ovr-race`、S3/S4、长稳、游戏或图形；未在正文给出 OVR 候选的具体 GPC/TPC。
5. **价值**：作为“解锁正确但真实 LLM 负载收益接近零”的负向/中性兼容性记录，补充 FAQ 所述 int8/dp4a 已全速与功耗墙边界的应用层证据。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-545-body.md`](issue-545-body.md) | Issue #545 正文快照（UTF-8，LF） | 5,794 | `0c795c342f12bfe1225bb6ca761534943061995c50ef4fb4ff0790efd4c7cc8b` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/545>
