# Issue #367 — 3× RTX 4090（AD102 `2684`）/ EPYC 9654 / Windows 10：同机 stock/unlocked A/B，MMA 指令 1.983×，cuBLAS BF16 1.005–1.114×，三卡并发聚合 1.970×

来源：[Issue #367 "[Report] 3× RTX 4090 / EPYC 9654 / Windows 10 — 1.983× BF16 MMA vs 1.005–1.114× BF16 cuBLAS GEMM"](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/367)（报告者 `xisusu-mutu`，2026-12-28T15:24:51Z 创建；归档时 0 评论、无附件）
归档日期：2026-12-28

## 结论先行

- **3× GeForce RTX 4090 24 GB（AD102 `10de:2684`，SUBSYS `10de:16f3`，每卡 128 SM）** 在 **AMD EPYC 9654 + Supermicro H13SSL-N rev.1.01（AMI BIOS 1.6b）+ Windows 10 Pro 19045 + 驱动 621.47** 上，用官方 **v2.2.1 AD102 USB release build** 一次处理三卡并交棒 Windows。三卡 EFI `HANDOFF-OUT` 均 `ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff canary=intact`，`3 attempted, 0 skipped`。
- 系统内验证：stock 引导（A）三卡均 `VERDICT [ada]: NOT_UNLOCKED`（`PLM=0xffffff8f`、`SS0/SS1=0`、`READOUT_1=0x00410080`、canary cleared）；解锁引导（B）三卡设备状态 OK、CUDA 结果正常；**解锁 boot B 无同 boot 寄存器 dump**，但此前一次解锁引导三卡均 `UNLOCKED`。证据等级 = EFI 三卡读回 + Windows 性能 + 一次历史解锁态 ssdiag，无 B 同 boot 原始 `ssdiag`/`loader.log` 附件。
- **同卡同二进制 A/B（单卡 test 用 GPU 1）**：手写 MMA 微基准（HMMA 16816 等，2048 blocks×128 threads、960 iterations、8 独立累加链、CUDA events）中，`BF16/FP32acc`、`FP16/FP32acc`、`TF32/FP32acc` 全部约 **1.983×**（176.10→349.22、88.06→174.65 TFLOPS），`FP16/FP16acc` 对照 **0.999×**（351.26→351.00）持平；实测两态均采样 2700 MHz。
- **端到端 cuBLAS GEMM（`cublasGemmEx` NN，M=N=K，CUDA 12.6 / cuBLAS `120600`，450 W 默认墙）**：BF16/FP32acc 仅 **1.005–1.114×**（N=4096 152.12→152.94；N=8192 167.47→186.61；N=16384 167.74→184.10），明显低于寄存器 MMA 的 1.983×；FP16/FP32acc 1.331/1.101/1.142×，TF32/FP32acc **1.730/1.732/1.705×**，FP16/FP16acc 0.999–1.004× 平，FP32 pedantic 1.000× 平。这与 [#69](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/69) / [#80](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/80) 的“发射率钳解除 ≠ cuBLAS 全精度线性增益，BF16 路由/选核是瓶颈”方向一致。
- **三卡并发 BF16 MMA**：单卡约 1.970–1.980×，三卡聚合 **526.49→1037.32 TFLOPS（1.970×）**，说明三卡并行几乎线性、无多卡回锁或明显主机侧瓶颈。
- **报告未尝试 Ada TPC/OVR 解锁**；其 4090 仍为 128 SM（缺 16 SM / 8 TPC）。按 [issue #237 的 4090 对照](../../cmp-fuse-shadow.md) 与 rc5 `ssdiag 0.9.5`，典型 4090 缺口形态含 **2 个 plain RECONF 切口**（另加整 GPC 禁用 6 TPC 不可由 OVR 回收）；若该卡矩阵确为 2 个 plain `[REC]`，OVR 三明治理论可到 **132 SM（+3.125%）**。已回复建议先只读扫描逐卡矩阵，再按 rc5 的 AD102 FEAT+RECONFIG 载荷 + `ssdiag 0.9.5 --ovr-race --sync-wpr` 逐卡测试。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `xisusu-mutu` |
| GPU | 3× GeForce RTX 4090 24 GB，AD102 `10de:2684`，SUBSYS `10de:16f3`，每卡 128 SM |
| PCI 顺序 | GPU 0 `01:00.0`（display active）；GPU 1 `02:00.0`（单卡测试用）；GPU 2 `41:00.0` |
| VBIOS / 功耗 | 三卡均为 `95.02.3c.40.40`；默认与配置墙均 450 W/卡 |
| 平台 | AMD EPYC 9654；Supermicro H13SSL-N rev. 1.01，AMI BIOS 1.6b |
| OS / 驱动 | Windows 10 Pro build 19045；NVIDIA 621.47（stock 与解锁两次引导相同） |
| CUDA | 原生 Windows，CUDA Toolkit 12.6，NVRTC targeting `sm_89`，cuBLAS `120600` |
| 固件/BIOS 状态 | UEFI；Secure Boot off；CSM、ReBAR、板卡改造历史未核实 |
| 工具 | nv-uefi-unlocker **v2.2.1**（AD102 USB release build）；`ssdiag 0.8.24`；USB 10 秒自动确认；`BOOTX64.EFI` SHA-256 `3aa2b2c36b2bcc51af8053718df68d5c696b4e7dcad472bd661d72e83deba976`（与 release manifest 一致）；确切制盘命令与额外 marker 未核实 |

## 操作过程

1. **A（stock）**：正常引导，用 `ssdiag` 检查三卡，并跑单卡指令测试、GEMM sweep 与并发 BF16。
2. **B（unlocked）**：一次性启动菜单选 v2.2.1 UEFI USB（10 秒自动确认），loader 处理全部三卡并交棒 Windows Boot Manager；相同驱动、输入与迭代次数重跑。
3. 测试未锁频，功耗墙保持 450 W/卡；结果按每次运行的算术均值给出，倍率用未四舍五入均值计算，乘加按 2 次操作计。

## EFI / 系统内读回（报告者内联摘录）

```text
A / Windows ssdiag, same values on all 3 cards
PLM=0xffffff8f  SS0=0x00000000  SS1=0x00000000  READOUT_1=0x00410080
CANARY_A/B cleared
VERDICT [ada]: NOT_UNLOCKED

B / loader.log, HANDOFF-OUT fields grouped by target
01:00.0  ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff canary=intact
02:00.0  ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff canary=intact
41:00.0  ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff canary=intact
3 attempted, 0 skipped

Single- and three-card MMA cubin SHA-256, both boots
7ad3a3bf4975c4505731d02105022c49df234777bb5bcab31df4251c52bb9806
```

- B 引导 Windows 三卡均设备状态 OK，CUDA 结果正常；**无 B 同 boot 寄存器 dump**。
- 同一台机器的更早一次解锁引导中，三卡 `ssdiag` 均返回 `UNLOCKED`。
- 两态单卡/三卡 MMA cubin SHA-256 相同，排除编译差异。

## 性能数据（报告者表格，A=stock / B=unlocked）

### 1. 单卡 tensor 指令（HMMA 微基准）

条件：2048 blocks × 128 threads，960 loop iterations，每 warp 8 条独立寄存器累加链，循环后写回结果；反汇编确认 `HMMA 16816.F32.BF16`、`16816.F32`、`1688.F32.TF32`、`16816.F16`，并按 lane 校验期望值。每精度每态 3 次，顺序轮换；每 timed run 3200 launches（BF16/FP16-FP32acc）、1600（TF32）、6400（FP16/FP16acc），warm-up 为 timed 数量 20%，CUDA events 同步计时；SM 时钟每 250 ms 采样。

| Input / accumulator | A TFLOP/s（三 run） | B TFLOP/s（三 run） | A 均值 | B 均值 | B/A |
| --- | --- | --- | ---: | ---: | ---: |
| BF16 / FP32 | 176.0887 / 176.1053 / 176.0914 | 349.0516 / 349.2713 / 349.2414 | 176.10 | 349.19 | **1.983×** |
| FP16 / FP32 | 176.0948 / 176.0994 / 176.1005 | 349.1546 / 349.2579 / 349.2327 | 176.10 | 349.22 | **1.983×** |
| TF32 / FP32 | 88.0536 / 88.0579 / 88.0545 | 174.6244 / 174.6350 / 174.6897 | 88.06 | 174.65 | **1.983×** |
| FP16 / FP16 | 351.2563 / 351.2683 / 351.2518 | 351.0151 / 351.0134 / 350.9652 | 351.26 | 351.00 | **0.999×** |

### 2. 三卡并发 BF16（FP32 累加）

条件：每 GPU 一个 context，warm-up 后 barrier 同步；每 GPU 每 trial 8192 launches，每态 2 trials；单卡率用 CUDA events，聚合 = 总工作量 / 最早 worker 开始至最晚同步结束墙钟；最大 start skew 60 µs。

| Device | A TFLOP/s | B TFLOP/s | B/A |
| --- | ---: | ---: | ---: |
| GPU 0 | 175.52 | 345.78 | 1.970× |
| GPU 1 | 176.00 | 348.42 | 1.980× |
| GPU 2 | 175.93 | 348.30 | 1.980× |
| All 3, common wall time | 526.49 | 1037.32 | **1.970×** |

原文字段：`A 12.018174 s 526.9675`、`A 12.039766 s 526.0224`、`B 6.095199 s 1039.0452`、`B 6.115557 s 1035.5863`。

### 3. 稠密方阵 cuBLAS GEMM

条件：`cublasGemmEx`，NN，M=N=K，α=1，β=0，默认算法；每态每 case 两次（正序 + 倒序），按 2N³ FLOPs、CUDA events 计时；SM MHz 为两次运行采样均值（四舍五入）。FP16/BF16/FP32acc 使用 `CUBLAS_COMPUTE_32F`、FP32 输出、`CUBLAS_MATH_DISALLOW_REDUCED_PRECISION_REDUCTION`；TF32 使用 `CUBLAS_COMPUTE_32F_FAST_TF32`；对照使用 `CUBLAS_COMPUTE_16F`+FP16 输出、`CUBLAS_COMPUTE_32F_PEDANTIC`+FP32 输出；`NVIDIA_TF32_OVERRIDE` unset。输入为确定性随机 ±0.25（NumPy default RNG，seed 48290+N），计时前检查 16 列有限性、16×16 样本与 sign-count reference 精确一致；输入驻留 GPU；warm-up 为 timed 次数 1/6 向下取整（至少 3 次）。

| Input / requested compute | N | A TFLOP/s | B TFLOP/s | B/A | SM MHz A → B |
| --- | ---: | ---: | ---: | ---: | ---: |
| BF16 / FP32 | 4096 | 152.12 | 152.94 | 1.005× | 2633 → 2625 |
| BF16 / FP32 | 8192 | 167.47 | 186.61 | 1.114× | 2610 → 2475 |
| BF16 / FP32 | 16384 | 167.74 | 184.10 | 1.098× | 2607 → 2490 |
| FP16 / FP32 | 4096 | 161.55 | 215.06 | 1.331× | 2668 → 2235 |
| FP16 / FP32 | 8192 | 170.41 | 187.69 | 1.101× | 2685 → 2625 |
| FP16 / FP32 | 16384 | 168.86 | 192.91 | 1.142× | 2595 → 2393 |
| TF32 / FP32 | 4096 | 85.56 | 148.02 | 1.730× | 2685 → 2370 |
| TF32 / FP32 | 8192 | 86.85 | 150.41 | 1.732× | 2685 → 2348 |
| TF32 / FP32 | 16384 | 87.10 | 148.51 | 1.705× | 2685 → 2295 |
| FP16 / FP16 | 4096 | 255.76 | 256.78 | 1.004× | 2205 → 2217 |
| FP16 / FP16 | 8192 | 253.22 | 252.97 | 0.999× | 2205 → 2198 |
| FP16 / FP16 | 16384 | 293.54 | 294.39 | 1.003× | 2378 → 2385 |
| FP32 pedantic | 4096 | 54.86 | 54.88 | 1.000× | 2355 → 2355 |
| FP32 pedantic | 8192 | 56.46 | 56.46 | 1.000× | 2309 → 2309 |
| FP32 pedantic | 16384 | 55.36 | 55.38 | 1.000× | 2207 → 2209 |

每次 timed 调用次数：

```text
Input / compute  4096  8192 16384
BF16 / FP32      3484   435    54
FP16 / FP32      3484   435    54
TF32 / FP32      1834   229    29
FP16 / FP16      5959   745    93
FP32 pedantic    1696   212    27
```

### 4. 应用侧 ASR（报告者明确标注：软件优化收益，**不是** UEFI 解锁效果）

两列均在该解锁引导内测量、同 GPU 同输入；不是解锁前后 A/B，不可用于计算 UEFI 收益。

| Workload | Original software | Optimized software | Speedup |
| --- | ---: | ---: | ---: |
| FireRedASR2-AED, FP16, beam 3, 48 s PCM 分 6×8 s 窗口, batch limit 4 | 1.109 s | 0.664 s | 1.67× |
| Qwen3-ASR-1.7B, BF16, 固定 12 条 12 s 片段 batch 重复 12 次 | 17.607 s | 6.487 s | 2.71× |

- FireRed 使用 CUDA Graph decode replay；测过 batch limit 1–4，报道最快优化中位数与相同 batch 的原始值；每种设置 3 trials，输出文本/token/CTC 对齐指纹一致。
- Qwen 使用优化音频处理与 CUDA Graph decode replay；两次 timed trials 复现参考文本与完整 token 序列；Qwen 计时为 2-run mean、CUDA 同步，排除模型加载与初始 graph setup。

## 判读与限制

1. **最强的直接证据**：同机、同驱动、同 cubin、同输入下的 stock/unlocked A/B，寄存器 MMA 三条 FP32acc 路径齐 **1.983×**，FP16acc 对照平，说明 SS 钳制解除在指令层完全生效；相较 [D#175](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/175)（不同卡、对标称峰值、三卡 Linux）这是**同卡实测基线**，并新增 Windows 10 + EPYC 9654 三卡记录。
2. **cuBLAS BF16 落差是本报告最有价值的新现象**：寄存器 loop 1.983× 但 BF16 GEMM 仅 1.005–1.114×（N=4096 几乎完全不动），与 [#69](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/69) / [#80](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/80) 的 cuBLAS 选核/精度路径依赖一致；报告还记录了 B 态 cuBLAS 采样时钟普遍下降（如 FP16 N=4096 2668→2235 MHz、TF32 2685→2370 MHz），但**未测功耗、未记录 throttle reason、未 trace cuBLAS kernel 选择**，因此不能把 BF16 低增益单独归因于功耗降频或选核，二者都可能贡献。后续可用 Nsight/内核名追踪 + `nvidia-smi` 功耗/clocks 采样分离。
3. **三卡扩展性**：并发 BF16 聚合 1.970×、单卡 1.970–1.980×，无多卡掉速，说明三卡同时解锁成功且并发路径线性；但仅两次 trial/态，无长稳、无 ECC/温度/功耗数据。
4. **读回证据缺口**：A 态有同 boot 三卡 `ssdiag` NOT_UNLOCKED；B 态只有 EFI 三卡 HANDOFF-OUT 与性能结果，**没有 B 同 boot ssdiag 寄存器 dump**；仅提到更早一次解锁 boot 三卡 `UNLOCKED`。`ssdiag` 版本为 **0.8.24**，非最新；建议后续同 boot 跑当前 `ssdiag 0.9.9`/对应 release 记录 `UNLOCKED` + canary intact 并保存完整输出。
5. **报告者自报限制**：未追踪 cuBLAS kernel 选择；未记录功耗与限速原因；短时重复试验；仅一对引导；SM 时钟采样不足以单独证明功耗限速；CSM/ReBAR/板卡改造历史未核实；确切 USB 制盘命令与 marker 未验证（`BOOTX64.EFI` SHA-256 已对 release manifest）。
6. **未做 Ada TPC/OVR**：三卡均 128 SM，未做任一 TPC 回收或 OVR race；因此未触及 4090 的 128→132 SM 潜在上限（若逐卡矩阵确为 2 个 plain `[REC]` 切口，且整 GPC 禁用 6 TPC 不可回收）。
7. **归档边界**：issue 无附件、无评论；本档全部数据取自 issue 正文内联表格/文本，未收到原始 `loader.log`、`ssdiag.txt`、CUDA 源码或测量 CSV。

## 后续建议（已回复 issue）

- **升级工具链**：当前 v2.2.1 + `ssdiag 0.8.24` 已落后；最新 rc5 预发布含 **ssdiag 0.9.5**（40 系高 GPC 12 槽地址表补全）和附件 `v67-ad102-feat-reconf-open.bin`（`FEAT_PLM`+`RECONFIG_PLM` 双门 payload）。
- **先只读扫逐卡矩阵**：用 `ssdiag 0.9.5`（默认只读）分别检查三张 4090 的 TPC 矩阵/raw RECONF，确认每卡是否都有 plain `[REC]`、哪些 GPC 被整 GPC 关闭（`GPC_DISABLE` 行不可由 OVR 回收）以及 DEF/CP/OPT 分布；不要假定三张同切割。
- **OVR 路线**：用 rc5 预编译 loader + `make-usbroot.ps1 -Family ad102`，将 `v67-ad102-feat-reconf-open.bin` 放 U 盘根目录并改名为 `\v67-ad102-four-plm.bin`，建空文件 `\tx-ada-feat-only.txt`，**之后不要再跑 make-usbroot**（会覆盖载荷）；loader 日志应显示 `FEAT-ONLY arm present`、`FEAT_PLM=0xffffffff`、`SEC2 MAILBOX0=0x67b00001`、SS `0x88888888/0x8`，交棒 `OVR=0`/`RECONFIG_PLM` 留开。Windows 内运行 `ssdiag 0.9.5 --ovr-race --sync-wpr --select <单卡唯一实例ID>`；工具会先自动 disable 再 arm/触发 enable，默认时序 90 ms drop / 1 ms restore。
- **三卡注意事项**：`--ovr-race` 只允许恰好一张卡匹配 `--select`，三个同 ID 的 `2684` 需用 `pnputil /enum-devices /class Display` 取每卡唯一 DeviceID 后缀（或工具打印的完整 `PCI\VEN_10DE&DEV_2684&SUBSYS_16F310DE...\...` 实例路径）逐卡运行；优先从 **无显示的 GPU 1（`02:00.0`）/ GPU 2（`41:00.0`）** 开始，最后再碰接显示的 GPU 0，因自动 disable 可能让桌面显示切换/黑屏。每卡单独记录矩阵与 `problem=0`、CUDA SM、`%smid` 覆盖。
- **风险与判据**：OVR 只取消 plain `RECONF` 项（`STATUS_OPT_TPC_GPC = OPT_DISABLE | (RECONF & ~GPC_OVR) | CTRL`）；DEF/OPT_DISABLE/CTRL 与整 GPC 禁用都无法回收，不要对受保护位动用 `--ovr-mask`。全部为易失 BAR0 写，断电即失；STOP/异常/未验证 FLR 后同会话不要重试，先完全断电；`RESULT=RACE-OK` 只证明时序/write readback，驱动接受性必须查设备管理器 `problem=0`、`nvidia-smi`、CUDA SM count；出现冻结/Code 43 立即断电恢复。
- **性能补充建议**：在 OVR 前后分别固定频率/功耗记录 4090 的 cuBLAS BF16/FP16/TF32 与 CUDA kernel 名称（Nsight Systems 或 `CUDA_LAUNCH_BLOCKING` + trace），把“1.983× 指令 vs 1.005–1.114× BF16 GEMM”的差距拆成选核/功耗/形状因素；同时补 B 同 boot `ssdiag 0.9.9` 读回。

## 关联

- 同系列 4090 数据：[#69](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/69)、[#80](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/80)、[D#167](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/167)、[D#175](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/175)、[D#217](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/217)
- 机制/理论：[theoretical-uplift.md](../../theoretical-uplift.md) §5/§7；[cmp-fuse-shadow.md](../../cmp-fuse-shadow.md)（Ada OVR 三明治、`RECONFIG_PLM`）；[ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md)；[issue237-2705-ovr-race-1228](../issue237-2705-ovr-race-1228/README.md)
- 文档更新：`docs/community-reports{,.en}.md`（新增 #367 行）、`docs/compatibility{,.en}.md`（AD102 行与 AD102 节）
