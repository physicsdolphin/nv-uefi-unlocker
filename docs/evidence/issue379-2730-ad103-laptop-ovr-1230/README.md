# Issue #379 — RTX 5000 Ada Laptop（AD103 `10de:2730`）/ Dell Precision 5680：OVR-race 76→78 SM；前两次崩溃、关闭 RTD3 后稳定约 50 分钟（2026-12-29）

来源：[Issue #379](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/379)（报告者 `KenSoft`，2026-12-29T05:50:26Z 提交；归档日期 2026-12-30）
原始证据仓库：`KenSoft/nv-uefi-unlocker` @ `b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7`，目录 `docs/evidence/ad103-2730-ovr-race-1229/`（全部 17 个原始文件已逐字节下载，另附 issue 正文与 die-map 评论快照）

## 结论先行

- **NVIDIA RTX 5000 Ada Generation Laptop GPU（AD103 `10de:2730`，SUBSYS `0C111028`，`PMC_BOOT_0=0x193000a1`，16 GB GDDR6，VBIOS `95.03.2a.00.49`）** 装在 Dell Precision 5680（BIOS `1.29.0`）+ i7-13700H，Windows 11 25H2 `26200.8875` + 驱动 `616.92`（`EnableGpuFirmware` 未设，LEGACY），Secure Boot off、HVCI clear、ReBAR enabled；混合输出（内屏 Intel iGPU、外接显示器 NVIDIA）。
- **切口与结果**：厂态 38/40 TPC = 76/80 SM；`GPC0.TPC0` 为 plain `[REC]`（可回收），`GPC3.TPC0` 为 OPT + DEFECTIVE（保留未动，0 fuse/OFF、1 RECONF、1 DEF）。通过 rc5 tx build + `tx-ada-feat-only.txt` + 自定义 `v67-ad102-feat-reconf-open` payload（因此 loader 日志出现预期内的 provenance mismatch）及报告者自有 ACPI patch，同 boot 运行 `ssdiag 0.9.12 --ovr-race --sync-wpr --select 2730 --gpc 0 --ovr-mask 0x1`，三次均 `RACE-OK` 且达 **78 SM / 9,984 shaders / 312 TMUs**。
- **三次运行差异**：

| 运行 | Runtime D3 | 时机 / 外接屏 | 结果 |
|---|---|---|---|
| Run 1（13:26） | 默认允许 | 登录后；外接屏连接但被 Microsoft Basic Display 接管 | `RACE-OK`、78 SM、计算正确；**13:28:56 TDR**：nvlddmkm event 13，GPC1 TPC0–3 SM1 `MMU NACK Errors`，随后 TDR 恢复 |
| Run 2（13:37） | 默认允许 | 登录后；外接屏拔掉 | `RACE-OK`、78 SM；compute check 期间 **bugcheck `0x10E`**（`VIDEO_MEMORY_MANAGEMENT_INTERNAL`, arg1 `0x2D`） |
| Run 3（13:55） | 仅该次 driver start 设 `EnableRuntimePowerManagement=0` | 登录前，一次性 SYSTEM startup task 执行 race；先拔外接屏，后续接回 | `RACE-OK`、78 SM；**约 50 分钟稳定**（含 7 次 3DMark），无驱动错误；4 分钟 idle 无错误、GPU 保持 D0 |

- **Run 3 读回与计算验证**：
  - EFI：`SEC2 MAILBOX0=0x67b00001`、`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`，POST-FLR 后保留、canary `0x0164c0de/0x0165cafe` intact；该卡 `FEAT_READOUT_1=0`（无速率限制，TPC 是唯一增益）。
  - 系统内：race 前 `0x8200d8=0xffffffff`、`0x820a40=0`、`0x820c38=1`；race 后 `OVR=1`、`STATUS=0`；run3 `T_gsp +863.516 ms`、drop→lock margin **34.016 ms**（run1 为 46.6 ms）、restore `lock+1.003 ms`、`final OVR=1 STATUS=0 PMC_BOOT_0=0x193000a1 OK`、PnP `problem=0`。
  - 计算：CUDA 报告 78 SM；测试 kernel 跑过 78 个不同 SM ID；FP32/FP64/FP16/INT32/tensor 与 76 SM 参考结果逐位一致；`run3-compute-check.txt` 为 `RESULT: ALL CORRECT`，fp32/fp64/fp16/int32/tensor 全 0 wrong blocks。
  - GPU-Z 2.71.0：9,984 shaders、312 TMUs。
- **同 session 功耗修改（mVolt+ 0.50.12）**：78 SM 激活状态下，GPU limit 从 115 W 提高到 **174 W**（硬件上限 175 W），CPU+GPU budget 145 W→204 W；`nvidia-smi` 报 174 W enforced；15 秒计算负载平均 123 W、峰值 155 W，结果仍正确；78 SM 保持激活，无驱动错误。
- **3DMark 最佳成绩（非定频 A/B）**：76 SM → 78 SM：Time Spy 19,384 → **19,588（+1.1%）**；Time Spy graphics 20,576 → 20,749（+0.8%）；Speed Way 5,777 → **5,819（+0.7%）**；平均 GPU 时钟 1961/1891 → 1926/1858 MHz（−1.8%），显存时钟均 2563 MHz。报告者明确说明两组相隔 9 天、背景负载未匹配、最后两次 Time Spy 自身相差 0.6%；时钟下降可能与额外 SM 共享功耗上限一致。

## 判读与限制

1. **RTD3 假说未单变量证实**：Run 1/2 同时满足「外接屏不再由 NVIDIA 输出 / runtime D3 允许 / race 在登录后」；Run 3 同时改变 RTD3 与 race 时机（登录前），且只有一次。报告者把它作为假说，并指出 #376（4090 Laptop TPC 后 TDR）也值得检查 RTD3。
2. **自定义载荷**：EFI 使用 `v67-ad102-feat-reconf-open` + `tx-ada-feat-only.txt`，loader 日志 `payload fnv1a32=0x21859b7e != pinned image 0xeee86a93 (ad102) - PROVENANCE MISMATCH` 是预期行为；不是官方默认 `v67-ad102-four-plm.bin` 路径。
3. **平台侧 ACPI patch 是报告者自有脚本**，与项目无关；`chain-target.txt` 先启该 patch 再进 Windows。
4. **未验证**：完整 `ssdiag` 78 SM dump、长时间压力测试、睡眠/恢复、Run 3 配方重复；观测窗口约 50 分钟；3DMark 非定频 A/B。该卡无 FEAT 速率限制，收益仅来自 TPC。
5. **数据完整性**：原始文件由报告者在其 fork 中做脱敏（PnP 实例 ID、盘序列号、分区 GUID）；本档逐字节下载，未改动；`SHA256SUMS.txt` 覆盖本档除 `README.md`/自身之外的所有文件。

## 归档文件

| 文件 | 内容 |
|---|---|
| [`loader-redacted.log`](loader-redacted.log) | Run 3 完整 EFI 日志（59,692 B；SHA-256 `d87459bf464d25849f40f21d1b1d020b320a131734c77e91c483300d909b73f5`） |
| [`run1-race-redacted.txt`](run1-race-redacted.txt)、[`run1-driver-events.txt`](run1-driver-events.txt) | Run 1 race 输出与 TDR 驱动事件 |
| [`run2-race-redacted.txt`](run2-race-redacted.txt) | Run 2 race 输出 |
| [`run3-precheck-redacted.txt`](run3-precheck-redacted.txt)、[`run3-race-redacted.txt`](run3-race-redacted.txt)、[`run3-startup-task-result.txt`](run3-startup-task-result.txt)、[`run3-startup-task.ps1`](run3-startup-task.ps1) | Run 3 预检查、race、启动任务结果与一次性脚本 |
| [`run3-compute-check.txt`](run3-compute-check.txt) | 78 SM 计算/一致性检查（`RESULT: ALL CORRECT`） |
| [`run3-mvolt-log.txt`](run3-mvolt-log.txt)、[`run3-power-under-load.csv`](run3-power-under-load.csv) | mVolt+ 功耗设置与负载功耗采样 |
| [`gpuz-78sm.png`](gpuz-78sm.png)、`timespy-*/speedway-*.png` | GPU-Z 与 76/78 SM 对应 3DMark 截图 |
| [`issue-379-body.md`](issue-379-body.md)、[`comment-8176120256-die-map.md`](comment-8176120256-die-map.md) | issue 正文与报告者补充 die map 快照 |
| [`reporter-README.md`](reporter-README.md) | 报告者 fork 证据目录原始说明 |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上全部原始/快照文件 SHA-256 |

## 关联

- 同卡型 AD103 OVR：[#365](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/365)、[ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md)、[#407](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/407)
- 类似移动端 TDR / RTD3 记录：[#376](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/376)、[#369](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/369)
- 相关：AD103 `2730` 的首个 TPC OVR 结果（报告者自述；#375 为同卡矩阵）；#237、#401
- 维护者回复：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/379#issuecomment-8215981207>
