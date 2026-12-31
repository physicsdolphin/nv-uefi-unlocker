# Issue #433 — RTX 4060 Ti 16GB（`10de:2803`，AD106）：34 vs 36 SM / 175 W 的 FP16 +3.04% 与默认 FP8 −5.29%（含 2026-12-30 追评复核）

来源：[issue #433](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/433)（2026-12-30T04:40:47Z 报，报告者 `tushenCQC`；中英双语，AI 协助整理；2026-12-30 追评评论 `8220816779`）
外部压测仓库：<https://github.com/tushenCQC/gpu-keybench>（原报告钉 commit `50e8ed27c0acc2df5c763fc63207079e4eaebf1e`；追评复核钉 commit `b0d98e1f1a5e703073eda5e007221d92bfacb3e6`，软件 commit `2b1b5c860e89c5323096c085e140f8c8e403a683`）
归档日期：2026-12-30（2026-12-31 补录追评评论与 MIT 证据包）

## 结论先行

- **2026-12-30 追评复核（评论 8220816779，详下节）**：
  - **反序复核**：先测 36 SM（F36a）、重启后测 34 SM（T34）——03 的 FP16 75.711→81.752 TFLOPS（36 相对 34，**+7.98%**）、默认 FP8 144.193→138.065（**−4.25%**），与原 F 组（34 先 36 后，+3.04% / −5.29%）方向一致；仍未做随机化或同 boot 34→36→34 ABA。
  - **同显式 cuBLASLt 算法（02，E4M3→FP32，8192³，算法 ID 35，每状态 2 输入集×4 交替对）**：T34 默认→显式 144.890→144.739（**−0.10%**，3/8）；F36a 138.846→147.686（**+6.37%**，8/8）；Z36 138.718→145.467（**+4.87%**，8/8）。同为 F 曲线：36 vs 34 默认路径 **−4.17%**、显式路径 **+2.04%**；显式路径仍复用输出缓冲，含分配效应。
  - **逐块时钟/功耗、读回与平台已补**：03 默认 FP8 在 T34/F36a 平均 2307/2108 MHz、174.66/174.85 W；Z36 新增 8 blocks、Z34 仍为历史 4 blocks。平台为 i5-13490F / ASUS PRIME B760M-K D4（BIOS 1846）/ 2×16 GiB DDR4-2400 / Win11 26H2 `26300.10253` / 驱动 621.47（`32.0.16.2147`）/ VBIOS `95.06.34.00.83`；`ssdiag 0.9.13` 两 boot 摘录：34 SM = 17/18 TPC（34/36 SM），36 SM = 18/18 TPC（36/36 SM, full die active），两者 `VERDICT [ada]: UNLOCKED`；另附 S3 loader POST-BOOT/POST-FLR/POST-GOP/HANDOFF 摘录。
  - **稳定性/H3**：五次 10 分钟混合测试通过 11,608 批末校验；S3 的 H3 顺序 T34 546.233 s → Z36 560.418 s → F36b 538.699 s；F 曲线下 36 SM 比 34 省 1.38%，36 SM 下恢复调频比零偏移省 3.88%；每态一次成功计时，长期满载与 L3 全候选仍未测。
  - **低频异常单列**：首次 F36a 混合负载约 6.3 s 起持续低频（H3 采样均值 1119 MHz / 56.22 W / 753.292 s），同曲线 F36b 复测 2871 MHz / 89.10 W / 538.699 s 未复现；遥测互相矛盾（软件功率限制计时 +493.7 s 但 1346 条瞬时采样无功率位；R10/R32 出现反向不一致），根因未定。
  - **许可与证据包**：作者已将软件与补充证据按标准 **MIT** 重新发布并欢迎转载（保留 LICENSE）；本档归档 34 文件 `Issue433-evidence-MIT.zip`（`06cfe848…`），其中 `legacy-blocks.csv` 与旧钉 commit 的 `blocks.csv` 逐字节相同。
- **单卡台式机**：NVIDIA GeForce RTX 4060 Ti 16GB，AD106 **`10de:2803`**，VBIOS `95.06.34.00.83`；Intel Core i5-13490F，ASUS PRIME B760M-K D4（BIOS 1846），2×16 GiB DDR4-2400；Windows 11 26H2 build `26300.10253`，NVIDIA 621.47（`32.0.16.2147`），PyTorch `2.14.1+cu130`，CUDA 13.0；nv-uefi-unlocker **v2.3.0-rc6** + `ssdiag 0.9.13`。
- **同卡 34 SM → 36 SM（同一 Windows 会话、同一调频曲线、同一 175 W 上限、Tensor 加速状态）**，8192³ GEMM，F 组每配置/精度 8 区块：
  - **FP16**：77.549 → **79.908 TFLOPS（+3.04%）**；平均 SM 时钟 2478 → 2410 MHz；平均板卡功耗 174.49 → 174.68 W；
  - **FP8 E4M3→FP32（PyTorch 默认路径）**：141.503 → **134.011 TFLOPS（−5.29%）**；平均 SM 时钟 2407 → 2318 MHz；功耗 174.60 → 174.56 W；
  - 两精度在 34/36 SM 下的数值范围均不重叠；8 blocks。
- **36 SM 下显式 cuBLASLt 算法对照**（8 对配对轮，同输入、输出逐元素一致；算法 35 / tile 20 / stages 15 / split-K 1 / swizzle 1 / FastAccum off）：
  - FP32 输出 L1：默认 133.101 → 显式 **143.474 TFLOPS（+7.79%，8/8 胜）**；
  - FP32 输出 L2（均预分配）：132.823 → 143.250（+7.85%，8/8）；
  - FP16 输出 L3：117.422 → 146.485（+24.75%，8/8；仅测第一个候选）。
- **EFI / 系统内**：引导日志显示执行验证、post-FLR、post-GOP 与交棒均通过；Windows 报告 34 SM / 4,352 核与 36 SM / 4,608 核；后续两次重启均确认 **36 SM + 175 W**（与 F 组计时分开的检查）。原厂基线 165 W，加 `X2` 短测是另一次运行，界面总增幅含功耗/曲线/SM/算法变化。
- **边界**：单卡；F 组按 34 SM 先、36 SM 后顺序测，可能有运行顺序效应；FP8 时钟下降只是相关性（零偏移组差仅 −0.21%）；未在 34 SM 下测同一显式算法；L3 未筛选最优，未验证 H3 端到端或长期稳定性；完整引导/诊断日志含设备标识未公开（已脱敏数据与重绘截图公开）。

## 数据与测量方法

- **F 组**：同一 Windows 会话；34 SM 先测，36 SM 后测；两配置使用同一频率偏移 profile，显存时钟 8951 MHz，核心动态；175 W 上限；每配置每精度 8 个区块，每区块为 6 组 × 20 次 CUDA-event 计时的中位数，再对 8 个区块取均值。**归档时已下载钉 commit 的 `blocks.csv`，复核 F 组 34/36 SM 均值与正文一致**（FP16 77.549/79.908、FP8 141.503/134.011；时钟/功耗均值亦一致）。
- **L 组**：36 SM；8 对配对轮/行；FP8 E4M3 输入、FP32 累加；同对输入/输出格式相同、输出逐元素一致；显式 cuBLASLt 参数如上。默认 PyTorch 路径也可能调用 cuBLASLt，差异在显式选定算法。
- **工具**：报告者自开发 GPU Keybench v1.0.1（公开版只检测/跑分，不执行解锁）；多轮实验由独立脚本完成。初版许可为 MIT + NO CLAUDE（MITNC-1.0）；2026-12-30 追评中作者已将软件与补充证据按标准 **MIT** 重新发布（保留随包 LICENSE），本档归档 `Issue433-evidence-MIT.zip`（含中英 PDF/MD、数据 CSV、脱敏读回、`Low-clocks.md`、短测与 verify 脚本）。`legacy-blocks.csv` 与旧钉 commit 的 `blocks.csv` 逐字节相同。
- **X2 面板**：不同短测；总增幅相对 165 W 原厂，包含功耗、曲线、SM 数与算法变化，不能当单项收益。

## 2026-12-30 追评复核明细（评论 8220816779）

- **顺序效应（部分完成）**：原 F 为 34→36（FP16 +3.04%、默认 FP8 −5.29%）；本次 F36a 先测、重启后 T34，按 36 相对 34：03 的 FP16 75.711→81.752 TFLOPS（+7.98%）、默认 FP8 144.193→138.065（−4.25%）。方向一致；尚未随机化或做同 boot 34→36→34。
- **同显式 cuBLASLt（02，E4M3→FP32，8192³，算法 ID 35，每状态 2 输入集×4 交替对）**：T34 144.890→144.739（−0.10%，3/8）；F36a 138.846→147.686（+6.37%，8/8）；Z36 138.718→145.467（+4.87%，8/8）。同为 F：36 vs 34 默认路径 −4.17%、显式路径 +2.04%；显式路径仍含输出缓冲复用/分配影响。
- **时钟/功耗逐块**：03 默认 FP8 在 T34/F36a 平均 2307/2108 MHz、174.66/174.85 W；Z36 新增 8 blocks，Z34 仍为历史 4 blocks；同种子跨 SM 的输入抽样哈希不同，因果未定。
- **设备/读回**：脱敏摘录给出平台（VBIOS `95.06.34.00.83`，i5-13490F，ASUS PRIME B760M-K D4 BIOS 1846，2×16 GiB DDR4-2400，Win11 26H2 `26300.10253`，驱动 621.47 / `32.0.16.2147`）。两次 boot 的 34/36 SM 摘录一致：34 SM = 17/18 TPC active（34/36 SM, AD106 3×6×2），36 SM = 18/18 TPC（36/36 SM, full die active），两者 `VERDICT [ada]: UNLOCKED`。另附 S3 loader：`POST-BOOT FEAT_PLM=0xffffffff SS0=0 SS1=0` → `TX: execution verified` → `POST-FLR selectors ss0=0x88888888 ss1=0x8` → `POST-GOP` → `HANDOFF-OUT` → `LoadImage ok` / `StartImage enter`；该摘录仅对应 S3 boot，不能替代原 F/F36a 启动记录；完整机器日志未发布。
- **稳定性/H3/L3**：五次 10 分钟混合测试共 11,608 批末校验通过；S3 的 H3 执行顺序 T34 546.233 s → Z36 560.418 s → F36b 538.699 s；F 曲线下 36 SM 比 34 省 1.38%（7.534 s），36 SM 下恢复调频比零偏移省 3.88%（21.719 s）；每态一次成功计时，长期满载与 L3 全候选扫描仍未完成。
- **桌面短测（独立）**：13 次均有效；为每组 3 次按测后规则剔除 34 SM 四次组中波动最大的 Q09；末次 boot 34→36 默认 FP8 −4.62%、显式 +3.72%（含 Q09 为 −4.76% / +3.78%）；未存每次调频表摘要，不并入八区块实验。
- **首次 F36a 低频异常（未复现）**：混合负载约 6.3 s（批次 27→28/29）从 2535 MHz 降至 1860/1005 MHz；H3 采样均值 1119 MHz / 56.22 W / 753.292 s；F36b 同曲线复测 2871 MHz / 89.10 W / 538.699 s（不同 boot/监控版本，F36b 只覆盖 07/08）。遥测相互矛盾：R21 软件功率限制计时 +493.7 s 但 1346 条瞬时采样无对应功率位；R20 自第 28 批起 1609 个批末读数 ≤1860 MHz 且批次耗时约 146→304 ms；R10/R32 出现相反不一致。不能归因于开核/调频/驱动；报告者询问这类分段负载优先追加哪些只读遥测。
- **MIT 证据包**：`Issue433-evidence-MIT.zip`（34 文件，SHA-256 `06cfe848c73895cc73722aafbc43972155931d294abf71a1417b7c20f786a612`）含 `Report-ZH/EN.pdf/md`、`data/blocks.csv`、`data/legacy-blocks.csv`、`data/group-samples.csv`、`data/sensors.csv`、`data/mixed-batches.csv`、`data/summary.csv`、`logs/device-and-boot.md`、`logs/monitor-stop.md`、`Low-clocks.md`、`short-tests/*`、`verify.py` 与 `LICENSE`。

## 边界与未决

- **单卡 n=1**；仅这一张 4060 Ti 16GB / 175 W 配置，无锁定态或其他功率/内存配置对照。
- **顺序效应只做了跨 boot 反序**（F36a 先、T34 重启后），两次方向一致但未随机化、未做同 boot 34→36→34 ABA。
- **FP8 默认路径负增益**在两次顺序对照中均出现（−5.29%、−4.25%）；同显式算法在 36 SM 的两个 profile 均为 8/8 胜、34 SM 约 −0.10%；但显式路径含输出缓冲复用/分配差异，且默认 vs 显式及不同 SM 的时钟/输入抽样哈希不同，因果仍未完全隔离。
- **平台/日志**：平台细节、脱敏 34/36 SM 读回与 S3 loader 摘录已补；完整 loader/ssdiag 日志仍未公开（含设备标识），S3 摘录仅覆盖 S3 boot、不替代原 F/F36a 启动记录；无 GPU-Z、无原始温度曲线。
- **稳定性/性能范围**：五次 10 分钟混合测试通过（11,608 批末校验），H3 每种状态仅一次成功计时；无长期满载/热稳、无 L3 全候选、无多卡样本。
- **首次 F36a 低频异常未复现**：H3 753.292 s vs F36b 538.699 s；遥测冲突（软件功率限制计时与瞬时功率位不一致，R10/R32 亦有反向不一致），根因未定；F36b 仅覆盖 07/08。
- **设备 ID**：`2803` 非新 ID，兼容性矩阵已有 ✅（#33/#51 等）；本报告不改变 ID 支持层级，只补充 34/36 SM 性能、功耗与复核细节。
- **相关**：#33（RTX 4060 Ti）、#401（RTX 4060 Ti 16GB）；算法思路参考 Harry Chen `unlocked-ada-gemm`（`docs/credits.md` §3b）。

## 归档文件与哈希

本档归档 issue 正文快照、2026-12-30 追评评论与 MIT 证据包。旧钉 commit `50e8ed27…` 的文件未转载（仅保留 2026-12-30 计算的 SHA-256 供追溯）；追评钉 commit `b0d98e1f…` 已按标准 MIT 重新发布并归档为 `Issue433-evidence-MIT.zip`。以下为旧钉 commit 文件 SHA-256（文件名对应仓根）：

| 文件 | 位置 | SHA-256 |
|---|---|---|
| [`issue-433-body.md`](issue-433-body.md) | 本档（公开正文快照） | `cc1e8d6c1763adbd9fee1f423ba489770a0a9098f09bd0a7f5393979bf877317` |
| [`comment-8220816779.md`](comment-8220816779.md) | 本档（2026-12-30 追评快照） | `9d1b2b2c5fc56a4f9f86b68f3d17641f87a049f2a3988ebab98f3423f07c2f4c` |
| [`Issue433-evidence-MIT.zip`](Issue433-evidence-MIT.zip) | 本档（追评 34 文件证据包，标准 MIT，含 LICENSE；SHA 与评论给定一致） | `06cfe848c73895cc73722aafbc43972155931d294abf71a1417b7c20f786a612` |
| `blocks.csv` | 外部 `tushenCQC/gpu-keybench@50e8ed27…` | `002972f61f83c5715aed269dda1ffacf7c5385b159cc9660750df9a976ff3073` |
| `short-tests.csv` | 外部 | `8ddd9b9881bcfb7d465d72c6a36c76b001b755f5bdcc105c61dac1fef650f2e9` |
| `desktop-history.csv` | 外部 | `9f2a6c1111fb2f7c898d5812b5676581ced046897b049a40a86f89c536b98907` |
| `stress.csv` | 外部 | `e412f34ab27d31c302e6179dff6e184cb11904adab0a82bc705143d1924866ca` |
| `GPU-Keybench-ZH.pdf` | 外部 | `759e21bad3f6dfc4f2704f8b92cc44998d674b37b9e9bedca7aa47152d6620d5` |
| `GPU-Keybench-EN.pdf` | 外部 | `c50f4b90479d965bbb929f1b0660b90d68f678dc06676e1bd1504a713177c092` |
| `GPU-Keybench-ZH.md` | 外部 | `0cdb8c66c6ea9172b5208944264bf0889da8ee9742f0e0aaee44d2062e3f4ddd` |
| `GPU-Keybench-EN.md` | 外部 | `9e9cb4d31288a20abe26e75f4a0d8bc5a8d23ecd3ec102662654b307592aa9c8` |
| `assets/dashboard-en.png`、`assets/dashboard-zh.png`、`assets/panel-fp8.png` | 外部（报告者重绘截图） | 未下载/未归档（在钉 commit 内，见正文链接） |

`SHA256SUMS.txt` 覆盖本档 `issue-433-body.md`、`comment-8220816779.md`、`Issue433-evidence-MIT.zip`。追评钉 commit：<https://github.com/tushenCQC/gpu-keybench/commit/b0d98e1f1a5e703073eda5e007221d92bfacb3e6>；追评评论：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/433#issuecomment-8220816779>；原始 issue：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/433>。

## 关联

- 既有 4060 Ti 记录：#33、#51、#401；Ada GEMM 算法对照灵感：Harry Chen `unlocked-ada-gemm`。
- 本次无共享文档改动；社区记录草稿见 triage 报告。
