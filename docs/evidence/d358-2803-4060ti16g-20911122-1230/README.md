# D#358 评论 20911122 — RTX 4060 Ti 16GB（AD106 `10de:2803`）：OVR 17→18 TPC / 34→36 SM，显式 FP8 152.68 TFLOPS 与默认路径回退（2026-12-30）

来源：[Discussion #358 评论 20911122](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20911122)（报告者 `tushenCQC`，2026-12-30T12:52:34Z；归档 2026-12-31）

## 结论先行

- **卡与平台**：NVIDIA GeForce RTX 4060 Ti 16GB（桌面，AD106，`10de:2803`，VBIOS `95.06.34.00.83`）；Intel i5-13490F（10C/16T）/ ASUS PRIME B760M-K D4（BIOS 1846）/ 32 GiB（2×16 GiB DDR4-2400）；Windows 11 + NVIDIA 621.47，PyTorch `2.14.1+cu130` / CUDA 13.0；175 W，显存 +200 MHz；机箱 4 风扇全速、显卡风扇手动 100%（未记录 RPM）。
- **拓扑与路径**：原厂 **17/18 TPC = 34/36 SM**（4,352 CUDA），`GPC0.TPC0` 为 plain `[REC]`；官方 **`nv-uefi-unlocker v2.3.0-rc6` + `ssdiag 0.9.13`** 的 OVR race 回收后 **18/18 TPC = 36/36 SM = 4,608 CUDA（+5.88%）**。唯一变化 `GPC0.TPC0` `[REC]→[ON]`，三个 GPC 全部活跃，无 `[OFF]`/`[DEF]`，其余两 GPC 全 6/6 TPC。
- **寄存器读回**（报告者称三组配对读回一致，原始三组未随评论附上）：
  - `OPT_TPC_GPC_DISABLE` 全 0；`OPT_TPC_GPC_RECONFIG = [1,0,0]` 前后不变；`CTRL_OPT_TPC_GPC` 全 0；
  - `GPC_OVR = [0,0,0] → [1,0,0]`；`STATUS_OPT_TPC_GPC = [1,0,0] → [0,0,0]`；
  - 活跃 TPC `GPC0/GPC1/GPC2 = 5/6/6 → 6/6/6`（`GR_GPC_WIN` 同值），`RECONFIG_PLM 0xffffffff` 前后保持，`Tensor UNLOCKED` 前后保持。
- **五时段记录**（2026-12-30 UTC+8）：08:02:35–38（首次 GEMM）、10:19:25–42（原 F）、16:09:07–22（S2/F36a）保留相对毫秒计时且日志 `RESULT=RACE-OK`、完成时 PnP `Problem=0`、无 Code 43；17:57:44–51（S3/Z36/F36b）与 20:05:04–11（U3/Q11–Q13）仅应用退出码 0 和成功摘要，未保存独立阶段输出或 PnP 状态，也未保存完整命令行原文。
- **算力/正确性**：
  - 36 SM 显式 FP8（`cuBLASLt` 算法 ID 35）最高 **152.680 TFLOPS**（Q12）；同轮 Q12 默认路径 135.345，显式 **+12.81%**；六次全开短测显式平均 149.695；Q13 单遍曾 153.43；这些不是新增 256 CUDA 核的收益。
  - 三态八区块均值（同调频曲线、175 W、显存 +200）：仅 Tensor 34 SM → 全开 36 SM，**FP16 +9.87%**（75.56→83.01）、**BF16 +4.08%**（82.49→85.86）、**默认 FP8 −3.20%**（143.52→138.93）、TF32 −0.34%、FP32 +11.19%；相对拔盘 34 SM 则 FP16 +67.02%、BF16 +73.04%、默认 FP8 +47.78%、TF32 +59.89%、FP32 +11.14%。
  - 独立配对 FP8 测试 02（8192³、E4M3 输入、FP32 累加/输出、显式 cuBLASLt ID 35、配对输入交替顺序）：34 SM 调频 默认 144.89 vs 显式 144.74（−0.10%，3/8）；36 SM 调频 138.85 vs 147.69（**+6.37%**，8/8）；36 SM 零偏移 138.72 vs 145.47（**+4.87%**，8/8）。同为调频时 34→36 默认 **−4.17%**、显式 **+2.04%**；显式路径复用输出缓冲区，差值包含分配影响。
  - `%smid`：T34（R27）覆盖 0–33，F36a（R18）覆盖 0–35；各 9,216 个线程块，全部正确；F36a 9 GiB 显存校验累计回读 45 GiB，零错误；10 分钟混合校验通过（但该轮出现以下低频异常）。
- **低频异常（未复现）**：首次全开后 10 分钟混合测试约 6.3 s 起频率骤降；H3 采样均值 **1,119 MHz / 56 W**、整段 12 分 33 秒；另一次启动同调频表恢复后均值 **2,871 MHz / 89 W**、用时 8 分 59 秒；两次视频哈希一致、热降频计时未增加，启动/监控版本有变化，根因未定；慢轮保留。H3 同 boot 36 SM 零偏移 9 分 20 秒，恢复调频省 3.88%；同调频 34→36 SM 省 1.38%。

## 判读与限制

1. **单卡 n=1、175 W、RTX 4060 Ti 16GB AD106 `2803`**；未给其他功率/内存配置或锁定态独立对照。
2. **对照设计非完全隔离**：三态/配对测试跨启动；未随机化、未做同 boot 34→36→34 ABA；显式与默认 FP8 路径不同（输出缓冲区复用/分配不同）；跨 SM 输入抽样哈希不同；`%smid` 两组区间不同；因此默认 FP8 的负收益与显式路径收益只能按报告者观察记录，因果未完全钉死。
3. **原始读回/日志未随评论附上**：三组配对读回、五次 `RACE-OK` 日志、短测原始文件均未作为附件上传；正文给出汇总表和外部 `tushenCQC/gpu-keybench` 钉 commit 链接（该仓库的 MIT 证据包已在本仓 `docs/evidence/issue433-4060ti-2803-sm-power-1230/` 归档）。评论内嵌的 4 张图已从钉 commit URL 下载归档。
4. **风扇 100% 为报告者设置值**，短测文件无逐次 RPM；10 分钟混合测试出现未复现低频；长期满载稳定性仍未验证。
5. **显式 FP8 152.68 TFLOPS 不是新增 SM 的收益**：Q12 同轮默认→显式就高 12.81%；34→36 SM 默认路径反而 −3.20%，显式路径 +2.04%。与 #433 追评的“默认 FP8 回退、显式路径胜出”方向一致，但本评论增加了三态八区块、个人最佳榜与显式 152.68 数据。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `tushenCQC` |
| 评论 | [D#358 评论 20911122](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20911122)（2026-12-30T12:52:34Z） |
| GPU | GeForce RTX 4060 Ti 16GB，AD106 `10de:2803`，VBIOS `95.06.34.00.83`，175 W |
| 平台 | i5-13490F / ASUS PRIME B760M-K D4（BIOS 1846）/ 32 GiB DDR4-2400 |
| 系统/驱动 | Windows 11；NVIDIA 621.47；PyTorch 2.14.1+cu130 / CUDA 13.0 |
| 工具 | nv-uefi-unlocker `v2.3.0-rc6`；`ssdiag 0.9.13`（OVR）；GPU Keybench 自建工具 |
| 结果 | 17→18 TPC；34→36 SM；4,352→4,608 CUDA（+5.88%）；显式 FP8 152.680 TFLOPS |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`comment-20911122.md`](comment-20911122.md) | 评论正文原始快照（GraphQL `body`，含中英全文与数据表） | 16,628 | 见 `SHA256SUMS.txt` |
| [`01-personal-best.png`](01-personal-best.png) | 个人最佳短测汇总图（2400×1800，来自钉 commit `3e85fd6e…`） | 537,441 | 见 `SHA256SUMS.txt` |
| [`02-fp8-152.png`](02-fp8-152.png) | Q12 默认 135.345 vs 显式 152.680 TFLOPS 图（2400×1800） | 480,846 | 见 `SHA256SUMS.txt` |
| [`keybench-zh.png`](keybench-zh.png) | GPU Keybench 中文界面（早期 X2 示例，非图 01/02 原始成绩） | 86,891 | 见 `SHA256SUMS.txt` |
| [`keybench-en.png`](keybench-en.png) | GPU Keybench 英文界面（同上） | 80,938 | 见 `SHA256SUMS.txt` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — | — |

原始评论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20911122>；外部钉 commit：`tushenCQC/gpu-keybench@3e85fd6e70d6c91e2b396c8b7737d06a3421082a`（图 01/02）与 `@b0d98e1f1a5e703073eda5e007221d92bfacb3e6`（keybench 界面、短测/证据）。

## 关联

- 原报告与 2026-12-30 追评复核（含 MIT 证据包）：[issue433-4060ti-2803-sm-power-1230](../issue433-4060ti-2803-sm-power-1230/README.md)。
- 本评论是同一报告者在 D#358 的后续扩展汇总；与 #433 追评共享部分数据，新增三态八区块、显式 FP8 152.68、五时段记录、个人最佳榜和低频记录。
- 兼容性矩阵：`docs/compatibility{,.en}.md` AD106 `2803` 节；社区报告表 `docs/community-reports{,.en}.md`。
