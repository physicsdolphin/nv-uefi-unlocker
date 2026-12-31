# D#358 评论 20901887 — MSI RTX 2070 SUPER Gaming X（TU104 `10de:1e84`）：MX-7 复涂后 Stock vs RC5，20→23 TPC / 40→46 SM，FP32 +11.8% / FP16 +67.5%（2026-12-30）

来源：[Discussion #358 评论 20901887](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20901887)（报告者 `Talgitian`，2026-12-30T07:22:15Z，回复于评论 20789009 线程；归档 2026-12-31）

## 结论先行

- **卡与平台**：MSI RTX 2070 SUPER Gaming X，TU104-410-A1，`10de:1e84`；VBIOS `90.04.86.00.62`；驱动 621.47；Windows；PyTorch `2.14.1+cu130` / CUDA 13.0。两侧使用同一散热器，复涂 ARCTIC MX-7 后双风扇手动 80%；Stock 为不经 U 盘 loader 的正常 Windows 引导，RC5 为 U 盘安装；未施加 NVOC override 或修改 GPU 功耗/电压/温度限制。
- **配对 15 分钟交替 FP16/FP32 矩阵乘**（温度 HWiNFO 峰值；时钟/功耗为 CSV 采样均值）：

| 指标 | Stock · MX-7 · 80% | RC5 · MX-7 · 80% |
| --- | ---: | ---: |
| 活跃 TPC / SM | 20 / 40 | **23 / 46** |
| BAR1 | 256 MiB | **8192 MiB** |
| PCIe | Gen3 ×16 | Gen3 ×16 |
| 观测到的 SM ID | 0–39 | 0–45 |
| 时长 | 900.4 s | 900.9 s |
| GPU 峰值 | 49.4 °C | 50.6 °C |
| Hotspot 峰值 | 59.9 °C | 61.4 °C |
| 平均 GPU 时钟 | 1933 MHz | 1784 MHz |
| 平均采样 GPU 功耗 | 197.66 W | 194.53 W |
| FP32 中位数 | 9.125 TFLOPS | 10.200 TFLOPS |
| FP16 中位数 | 38.639 TFLOPS | 64.702 TFLOPS |
| 校验通过 | 62/62 | 62/62 |

  同风扇设置下 RC5 热点峰值高 **1.5 °C**，持续吞吐 **FP32 +11.8%、FP16 +67.5%**；两次 SM-ID 检查均第一轮全覆盖、八轮 FP32 0 mismatch。报告称此前热点峰值为 95.7 °C，复涂后 61.4 °C（降低 34.3 °C）；原装 Twin Frozr 7 散热总成/热管/风扇/机箱风道未变，未改功耗/电压/温度限制，但 **zip 内 README 注明原始风扇/环境条件未验证完全一致，不能把 34.3 °C 全归因于硅脂**；VRAM/VRM 温度未单独测量。

- **独立矩阵基准**（每种尺寸 5 次中位数，同维护后配置）：

| 精度/方阵 | Stock | RC5 | 变化 |
| --- | ---: | ---: | ---: |
| FP32 2048 | 9.127 | 9.785 | +7.2% |
| FP32 4096 | 9.229 | 10.320 | +11.8% |
| FP32 8192 | 9.135 | 10.485 | +14.8% |
| FP16 2048 | 34.900 | 64.273 | **+84.2%** |
| FP16 4096 | 39.192 | 65.799 | **+67.9%** |
| FP16 8192 | 39.589 | 69.315 | **+75.1%** |

  报告者明确：SM 数增加 15%，但两次引导的 BAR1 大小也不同（256 MiB vs 8192 MiB），因此该对比**不能隔离原因**；推理结果待补。

- **附件 `Phase-3-results.zip` 读回**（9 文件，解压到 [`Phase-3-results/`](Phase-3-results/README.md)）：
  - `stock-matrix.txt`：`STATUS_OPT_GPC=0`、`active_gpc=6/6`；GPC0 `[ON][ON][ON][DEF]` 3 TPC / 6 SM；GPC1–GPC3 各 `[OFF][ON][ON][ON]` 3 TPC / 6 SM；GPC4/GPC5 各 4 TPC / 8 SM；合计 **20 TPC / 40 SM**。GPC 级 `OPT_GPC_DISABLE 0x20350=0xbadf5040`、`OPT_GPC_DEFECTIVE 0x205c4=0xbadf5108`（BADF 不可读）；`RING_ENUM_GPC=6`、`RING_ENUM_FBP=4`、`STAT_GPC=0`、`PTOP_FS_STATUS=1`。
  - `unlocked-matrix.txt`：GPC0 仍 3 TPC（`DEF` 保留），GPC1–GPC5 各 4 TPC / 8 SM；合计 **23 TPC / 46 SM**。即 GPC1/GPC2/GPC3 的 TPC0 三个健康 `[OFF]` 被回收，GPC0.TPC3 的 `[DEF]` 保留；GPC0 `STATUS=0x38/OPT=0x8/DEF=0x8/CP=0x8` 不变。
  - `stock-stability.csv` / `unlocked-stability.csv`：15 分钟配对稳定性时间序列（字段 `Seconds,Precision,TFLOPS,Temp_C,Power_W,GPU_MHz,Memory_MHz,GPU_Usage`）；`stock-smid-summary.json` / `unlocked-smid-summary.json`： transcribed console 输出，40/46 SM、8 轮全覆盖、0 错误；`unlocked-benchmark.json`：5 次运行明细（FP32/FP16 × 2048/4096/8192，含峰值与遥测）；`stock-benchmark-summary.json`：console 转录的 stock 中位数/峰值，无逐次运行（标注 source: Console summary, rounded, individual runs unavailable）。

## 判读与限制

1. **同卡配对但非单变量**：Stock 20/40 SM + BAR1 256 MiB vs RC5 23/46 SM + BAR1 8192 MiB；SM 数、BAR1、loader/驱动初始化状态同时变化，不能把 FP16 +67.5% 全归于多出的 6 个 SM 或 Fuse-shadow 解锁；报告者也明确如是说。
2. **FP16 增益高于 SM 数比例**：SM +15%（40→46）与 FP16 +67.5%（配对 15 min）/ 矩阵基准 +67.9–84.2% 不一致；同时平均时钟从 1933 降至 1784 MHz、平均功耗从 197.66 降至 194.53 W（同风扇设置，功耗/限制未改）。这符合 Turing 解锁后 FP32-累加路径每时钟吞吐提升的指纹，但 BAR1/启动差异仍需独立实验隔离。
3. **只用热点温度维护前后对比**：原 95.7 °C → 61.4 °C 降 34.3 °C，但环境/风扇未验证完全一致；不能归因于 MX-7 单独作用；VRAM/VRM 未测。
4. **部分转录非原始数据**：stock benchmark 与两侧 SM-ID summary 为 console 输出转录，只有 RC5 benchmark 保留逐次运行和遥测；zip 附件 README 注释 “Summary JSON files transcribe console output... RC5 is the reported setup, EFI build not independently verified.”
5. **单卡 n=1**；未提供 `loader.log`/完整 `ssdiag`/`tx.ini`；未做 S3/S4、长时间游戏/持续满载稳定性、推理结果或跨卡样本；未改功耗墙（197.66/194.53 W 平均采样）下得到该结果。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Talgitian` |
| 评论 | [D#358 评论 20901887](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20901887)（2026-12-30T07:22:15Z，回复评论 20789009） |
| GPU | MSI RTX 2070 SUPER Gaming X，TU104-410-A1，`10de:1e84`，VBIOS `90.04.86.00.62` |
| 平台 | Windows；驱动 621.47；PyTorch 2.14.1+cu130 / CUDA 13.0；ARCTIC MX-7、双风扇 80% |
| 工具 | RC5 U 盘（报告自述；EFI 构建未独立验证） |
| 结果 | 20/40 → 23/46 TPC/SM；BAR1 256→8192 MiB；15 min FP32 +11.8%、FP16 +67.5%；矩阵基准 FP32 +7.2–14.8%、FP16 +67.9–84.2% |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`comment-20901887.md`](comment-20901887.md) | 评论正文原始快照（GraphQL `body`，含全部表格） | 3,091 | 见 `SHA256SUMS.txt` |
| [`Phase-3-results.zip`](Phase-3-results.zip) | 报告者原始附件（9 个文本/JSON 文件） | 25,975 | 见 `SHA256SUMS.txt` |
| [`Phase-3-results/`](Phase-3-results/README.md) | 解压目录（README.md、两套 stability CSV、benchmark JSON、SM-ID summary JSON、两份 matrix TXT） | 9 文件 | 见顶层 `SHA256SUMS.txt` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件及解压目录全量 SHA-256 清单 | — | — |

原始附件链接：[Phase-3-results.zip](https://github.com/user-attachments/files/36999473/Phase-3-results.zip)。解压目录内保留 zip 原始相对路径。

## 关联

- 同 `1e84` 的另一张 MSI 2070 SUPER（D#358 评论 20905591，4 个健康 OFF/0 DEF → 20→24 TPC / 40→48 SM，见 [d358-1e84-truelysia02-4off-1230](../d358-1e84-truelysia02-4off-1230/README.md)）：本卡为 **3 个健康 OFF + 1 个受保护 DEF**，回收至 23/46 TPC/SM（DEF 保留），缺口构成不同。
- 兼容性矩阵：`docs/compatibility{,.en}.md` TU104 `1e84` 行；`docs/turing-tpc-unlock-matrix.md` RTX 2070 SUPER 条。
- 相关 `1e89` TU104 卡样本：[d358-1e89-2060-galaxy-20934856-1231](../d358-1e89-2060-galaxy-20934856-1231/README.md) 等。
