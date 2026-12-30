## 摘要 / Summary

RTX 4070（AD104，`10de:2786`）桌面卡 + ASUS PRIME B550M-K（BIOS 4304）+ Win11 26H2：rc6 六写 payload 事务全绿 → 系统内 `ssdiag 0.9.13 --ovr-race --sync-wpr` 一次开出 GPC0 唯一 plain `[REC]` 切：**23→24 TPC / 46→48 SM（5,888→6,144 CUDA）**，`RESULT=RACE-OK`，PnP problem=0、无 Code 43、无 TDR、无冻结。

**对 #396 的补充报告**（同卡型 Windows OVR 闭环已有先例，本报告的增量维度）：
1. **fp16bench A/B 实测**（release §2.3 点名缺的性能数据）：功耗墙下 FP16 GEMM 增益 ≈ 平（+1~2%，运行方差内）
2. **TMUs/ROPs 伴随增长观察**（待 GPU-Z 截图补数字）
3. **自动化方案**：登录计划任务 + 引擎启动脚本预钩（幂等预检），供项目参考/收编

## 工具版本 / Tool version

- nv-uefi-unlocker **v2.3.0-rc6**：ESP 六写金标 payload `v67-ad102-four-plm.bin`（SHA-256 `4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994`），`make-usbroot.ps1 -Family 40` 本地再生，2026-12-30 ESP 全量资产替换（替换后 ESP 侧哈希复核逐字对官方）
- ssdiag **0.9.13**（in-OS 验证 + OVR race）

## GPU 与平台 / Platform

- GPU：NVIDIA GeForce RTX 4070 12GB，`10DE:2786`，SUBSYS `1462:5137`，VBIOS `95.04.3e.80.66`，BDF 0b:00.0
- 主板：ASUS PRIME B550M-K，**BIOS 4304（2026-08-19）**
- CPU：AMD Ryzen 7 3700X；内存：112GB DDR4 3000（32+32+16+32 混插）
- 系统：Windows 11 26H2（build 26300.10253）；驱动：621.40（LEGACY，EnableGpuFirmware unset）
- 前置状态：张量解锁自 v2.1.11 起 ESP 免按键稳定重放（#305，已录入社区矩阵 commit `ec20cb7`）；ReBAR 平台侧不可用（NoAbove4G limit，与本报告无关未动）

## OVR 操作与 race 日志

命令（管理员、GPU 空闲、引擎已停）：
```
ssdiag-x86_64-windows-0.9.13.exe --ovr-race --sync-wpr --select 2786
```

- GPC 扫描前态：**GPC0 `OPT_DIS=0 RECONF=1 CTRL=0 OVR=0 STATUS=1`**（唯一 plain `[REC]` 切，即 GPC0.TPC0）；GPC4 `OPT_DIS=0x3f`（整 GPC 禁用，OVR 不可恢复——本卡 48 SM 即硬件上限）
- race 时序（Windows Legacy `--sync-wpr` 默认）：Phase1 arm `GPC0 OVR←0x1` 读回 OK → `T_gsp` 检测（+460.7ms，sync 0x1fa818: 0x08000000→0x08000800）→ Phase2 drop（T_gsp+90.0ms，OVR←0x0，STATUS=1 让签名 SEC2 见 stock 拓扑）→ WPR1 lock 检测（+572.7ms，drop→lock margin 22ms）→ Phase3 restore（lock+1.0ms，OVR←0x1，STATUS=0）→ final `OVR=0x1 STATUS=0x0` → **`RESULT=RACE-OK`**
- PnP：disable/enable 全程正常（status 0x0180200a→0x01802400→0x0180200a，problem=0）；驱动接受，无 Code 43

## 验证

- ssdiag 读回：`slot0(GPC0)` **tpc 5→6**（其余 GPC 保持 6）；4 活动 GPC × 6 TPC × 2 SM = **48 SM**
- GPU-Z：Shaders **5,888→6,144**（用户确认）；TMUs/ROPs 观察：待补（184 TMU 基线 → 按 4 TMU/SM 推导应 +8；用户报"ROPs/TMUs 也涨了"，截图后补确切数字）
- **fp16bench 8192³ FP16(FP32acc) 中位**：46SM = **86.27** TFLOPS → 48SM = **87.16 / 87.95**（两次独立运行）TFLOPS

### A/B 解读（功耗墙数据点）

+2 SM 的 FP16 GEMM 增益仅 **+1~2%，在运行方差（77-89 TFLOPS 波动）内**——200W 功耗墙压缩增益（+2 SM → 频率回落吃掉大部分理论 +4.3%），与 theoretical-uplift 的 4090 定频曲线（低功耗 +55% → 自由加速 +15%）及"unlocked 76-88 TFLOPS power-limited"区间一致。**SM 数以寄存器读回为准（GPC0 tpc=6），非 TFLOPS。** 推论：功耗受限形态下 OVR 的 FP16 GEMM 实益趋近于零；收益要在非功耗墙场景（低功耗档/散热余量/计算受限负载）才体现。

## 易失性与自动化（向维护者提问）

OVR 不跨重启/睡眠唤醒/驱动重置持久（每 boot 需重跑 race；payload 每 boot 自动重开 RECONFIG_PLM 门，但 GPC_OVR 写入是 Windows 运行时步骤，§2.3 已说明 boot 路径早置 OVR=1 会 Code 43）。

当前自建方案（供参考/收编）：
1. **登录计划任务**（Highest、延迟 15s）：`ensure-48sm.ps1` 幂等预检——GPC0 tpc=6 秒退；tpc=5 且 GPU 空闲才 race；忙等 30s 后放弃（防砸引擎）
2. **引擎启动脚本预钩**：cleanup（杀旧引擎）之后、新引擎启动之前调用同一脚本

问题：项目推荐这种自动化形态吗？是否考虑官方收编（如文档化 ensure 模式）？

## 交叉引用

- #305（2786 张量解锁，closed + 已录入矩阵 ec20cb7）——本机前置状态
- **#396（2786 X570-P/Win10 Windows OVR 闭环 + ReBAR）——先例报告；本报告为补充维度（B550M-K/Win11 平台点 + fp16bench A/B + 自动化）**
- #419 / #406（4070 SUPER 2783 Windows OVR）——同族数据点

