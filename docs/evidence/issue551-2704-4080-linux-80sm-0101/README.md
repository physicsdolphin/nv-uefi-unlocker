# Issue #551 — Gigabyte RTX 4080（AD103 `10de:2704`）Linux 独立实现：80/80 SM IDs 观测，OVR-race（2027-01-01）

来源：[Issue #551](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/551)（报告者 `thextictac`，2027-01-01T07:08:48Z 提交；labels `documentation`, `report`, `ada`, `desktop`；0 条评论；无附件，正文内联代码与日志摘录）

## 结论先行

- **独立 Linux 硬件证据，不是本仓上游 EFI 发布验证**：报告者明确将其归类为独立证据，与两个项目的 release validation 分开。实现基于 [`JustAResearcher/gpu-unlock-ada` @ `cdeff40`](https://github.com/JustAResearcher/gpu-unlock-ada/commit/cdeff40e57c578897fe3a76cb39ee7815321b07d)（module version 1.1.1）加本地修改，在 Linux pre-driver module 中合并 tensor rate 与 two-TPC topology changes；作者称 credit 本仓相关 Ada 工作，但**未测试上游 EFI 事务**（"No upstream EFI transaction was tested here"）。
- **卡与平台**：Gigabyte GeForce RTX 4080 16 GB，AD103 `10de:2704`，SUBSYS `1458:40cc`，VBIOS `95.03.1E.40.1D`，340 W；ASUS TUF GAMING X570-PLUS (WI-FI)，BIOS 5021，Secure Boot disabled；Ubuntu 26.04.1 LTS / Linux `7.0.0-56-generic` / NVIDIA `620.70.10`；PyTorch `2.14.0+cu130`、Triton `3.8.0`。
- **解锁与执行观测**：
  - `gpu_unlock: ovr-race RESULT=RACE-OK`；`device: NVIDIA GeForce RTX 4080, SMs=80`（标称 76 SM）。
  - 用 81,920 个 one-warp blocks 采样 `%smid`，**两次观测到全部 80 个 ID（0–79）**；`PASS smid coverage: 80 SMs (0..79), 81920 blocks`。作者注明 ID 覆盖证明调度覆盖，不证明每个 SM 单独通过数值校验。
  - RM 读回 `PASS RM SM rates: all 9 selectors 0 (full)`（9 个 selector 全速）。
  - 2048³ 数值检查（对 FP64 reference）：`PASS float16 2048 matmul: rel_frob_error=0.000207418`；`PASS bfloat16 2048 matmul: rel_frob_error=0.00165844`。
  - 1800 秒 FP16 4096³ 持续负载完成且无非有限结果，但报告者**未保留该次终端摘要/迭代次数**；过程中快照显示 97% 利用率、67.15 °C、311.98 W。
  - 当前 boot kernel journal：1702 行 kernel 记录，0 Xids、0 GPU disconnect；`PASS Stage 2 runtime checks`。
- **独立短基准（绝对结果，无同卡 stock 对照）**：8192³ PyTorch GEMM，20 warmups + 3 组 × 50 CUDA event timings，取组中位的中位数；频率未控制。另做 128×128 输出样本与 FP64 对照：

  | 模式 | 首次运行 TFLOP/s | 独立重复 TFLOP/s | 重复组中位 (ms) | 样本 relative error |
  | --- | ---: | ---: | --- | ---: |
  | FP16 | 169.17 | 164.02 | 6.841, 6.703, 6.498 | 2.05e-4 |
  | BF16 | 178.27 | 181.84 | 5.994, 6.047, 6.053 | 1.65e-3 |
  | TF32 allowed | 87.71 | 84.76 | 12.500, 12.971, 13.275 | 2.94e-4 |
  | FP32 | 35.18 | 33.24 | 32.891, 33.548, 33.074 | 1.61e-6 |

  另有独立 FP16-only 短测：8192² median 6.181 ms、177.88 TFLOPS（2 warmups + 50 measurements）；该 PASS 属于后续复核，不是上述 1800 s soak。

## 判读与限制

1. **实现来源独立**：Linux 本地修改版（基于 `gpu-unlock-ada@cdeff40`，module 1.1.1）并非本仓官方 EFI loader/ssdiag 产物；本仓只按独立硬件证据收录。作者的 "combines tensor rate and two-TPC topology changes in a Linux pre-driver module" 与上游 Ada 行为方向一致（4080 AD103 76→80 SM），但**不能替代上游 EFI 发布验证**，也不能据此推断本仓代码未经修改的发布包验证状态。
2. **单卡 / 单 boot / 无同卡基线**：报告者明确无同卡 stock 测量，不声称加速倍数；未做 sleep/resume 或长期可靠性测试。性能时钟未控制；每列仅一组短基准，重复仅指同配置重复测量。
3. **执行证据边界**：`%smid` 全 80 ID 覆盖证明 CUDA 调度确实使用 80 个 SM，数值测试覆盖整卡精度；报告者明言"ID coverage shows scheduling, while numerical checks cover the GPU as a whole. They cannot certify each SM individually."；1800 s soak 的终端摘要/迭代数丢失，只保留完成陈述与中途快照。
4. **来源关系**：作者将其定位为 #503（Colorful RTX 4080 Windows rc7 OVR 76→80）与 #407（RTX 4080 ASRock/win shim 16，OVR 76→78）之外的 Linux 数据点；本记录为 2704 在 Linux 独立实现下的一次 80 SM 样品，未测试 #407 的 Secure Boot/shim 或双屏 GOP 路径。
5. **代码快照**：正文内嵌 `validate_gpu.py`（跑在已解锁 GPU 上的运行期检查/基准脚本，不含模块 RM 查询、不改固件/驱动）；本归档只保存 issue 正文原文，未单独抽取脚本。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `thextictac` |
| Issue | [#551](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/551)（2027-01-01T07:08:48Z；labels `documentation`, `report`, `ada`, `desktop`；0 评论；无附件） |
| GPU | Gigabyte GeForce RTX 4080 16 GB，AD103 `10de:2704`（SUBSYS `1458:40cc`，VBIOS `95.03.1E.40.1D`，340 W） |
| 平台 | ASUS TUF GAMING X570-PLUS (WI-FI)（BIOS 5021，Secure Boot disabled）；Ubuntu 26.04.1 LTS / Linux `7.0.0-56-generic` / NVIDIA `620.70.10`；PyTorch `2.14.0+cu130`、Triton `3.8.0` |
| 实现 | 本地 Linux build，基于 `gpu-unlock-ada@cdeff40`（module 1.1.1）+ 本地修改；合并 tensor rate 与 two-TPC topology changes；非本仓 EFI/ssdiag 发布物 |
| 结果 | `gpu_unlock: ovr-race RESULT=RACE-OK`；CUDA 80 SM（标称 76）；`%smid` 80/80（0..79，81,920 blocks，两次）；RM 9 selectors full；FP16/BF16 2048³ 数值 PASS；1800 s FP16 4096³ 完成（无终端摘要）；0 Xid / 0 disconnect；性能仅绝对单点无 stock A/B |

## 归档文件

| 文件 | 内容 | 字节 | 行数 | SHA-256 |
| --- | --- | ---: | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | — | 见 `SHA256SUMS.txt` |
| [`issue-551-body.md`](issue-551-body.md) | Issue #551 正文原始快照（UTF-8，无结尾换行；含内联 `ovr-race`/校验摘录/`validate_gpu.py`） | 7,667 | 147 | `7f0fb91a1af91e959ec8b6d9ec25fd6a8db03c738b5287e2bffc3b35c9652757` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/551>

## 关联

- 同 ID `2704` Windows 现场：#503（Colorful RTX 4080，rc7 + `ssdiag 0.9.14 --ovr-race` 76→80 SM，`%smid` 0–79、0/1280 mismatch）；#407（ASRock B650 / 本地 fork shim 16.1 Secure Boot ON，OVR `GPC0.TPC0` 76→78 SM，双屏 GOP 行为）；#527（MSI RTX 4080 SUPRIM，SS+Quadro，未对唯一 RECONF 执行 OVR）；D#358 评论 20839364/20841222（ASUS 双 plain RECONF 76→80 SM）。
- 独立实现来源：[`JustAResearcher/gpu-unlock-ada`](https://github.com/JustAResearcher/gpu-unlock-ada) `cdeff40`；本仓未验证该本地修改版二进制或发布物。
