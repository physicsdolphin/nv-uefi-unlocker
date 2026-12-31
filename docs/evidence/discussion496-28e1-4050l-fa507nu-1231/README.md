# Discussion #496 — ASUS TUF FA507NU RTX 4050 Laptop（AD107 `10de:28e1`）：v2.3.0-rc7 解锁 + OVR 20→24 SM，GPU Keybench A/B FP16 +74.5% / BF16 +78.2% / FP8 +71.0% / TF32 +81.9%（2026-12-31）

来源：[Discussion #496](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/496)（报告者 `sux-dl`，2026-12-31T10:14:17Z 提交，2026-12-31T10:15:00Z 更新；Show and tell；归档 2026-12-31，0 条评论；无附件）

## 结论先行

- **机器与身份**：ASUS TUF Gaming A15 FA507NU（BIOS `FA507NU.316`，2024-11-04）+ AMD Ryzen 7 7735H；NVIDIA GeForce RTX 4050 Laptop GPU，AD107 Rev A1，`10de:28e1`，SUBSYS `14C31043`，VBIOS `95.07.24.00.3f`，`PMC_BOOT_0=0x197000a1`，6 GB GDDR6 96-bit / 192 GB/s；Windows 11 26H2 `26300.10248`；NVIDIA 617.42（`32.0.16.1742`）LEGACY（`EnableGpuFirmware` 未设）；MUX 独显直连（内屏挂在 NVIDIA 适配器上）；Secure Boot 原为 ON（解锁操作时关闭，解锁后未恢复）；HVCI ON（CodeIntegrity runtime clear）；ReBAR 8192 MiB（size_idx 13）；PCIe Gen4 x8；RTD3 `EnableRuntimePowerManagement` 未设（默认允许）。
- **解锁前（ssdiag 0.9.14 只读，正文摘录）**：`FEAT_PLM=0xffffff8f`、`SS0=0x61466064`、`SS1=0x0`、`READOUT_1=0x00410080`；AD107 3 GPC × 4 TPC × 2 SM = 12 TPC / 24 SM 满 die；`STATUS=[0x31,0x31,0x30]`、`OPT=[0,0,0]`、`CTRL=[0,0,0]`、`DEFECTIVE=[0,0,0]`、`DISABLE_CP=[0,0,0]`、`RECONF=[1,1,0]`、`OVR=[0,0,0]`；`GPC0.TPC0` 与 `GPC1.TPC0` 为 plain `[REC]`（GPC2 全开），合计 **10/12 TPC = 20/24 SM**，`cuts: 0 fuse/OFF, 2 RECONF, 0 DEF`，`VERDICT [ada]: NOT_UNLOCKED`。报告者指出与 [#369](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/369) 同型号 FA507NU 的 TPC 状态一致。
- **EFI 解锁（正文摘录，无原始 `loader.log` 附件）**：`nv-uefi-unlocker v2.3.0-rc7` 官方发布包，`make-usbroot.ps1 -Family 40`（默认 40 系载荷 `v67-ad102-four-plm.bin`：FEAT+XVE+RECONF 三开门；未写 `tx.ini` / marker），FAT32 U 盘一次性启动，界面出现后按回车确认（约 21 s）。正文给出的 `loader.log` 摘要：`TX target 1/1: 10de:28e1 @ 0000:01:00.0`、`TX: execution verified`、`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`、`POST-FLR: verified (selectors survive AON)`、`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact`、`POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff`、`FINAL: transaction complete ... bridge BME restored`、`HANDOFF-OUT ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`、`CHAIN-BOOT ... -> '\EFI\MICROSOFT\BOOT\BOOTMGFW.EFI'`、`LoadImage ok -> StartImage enter`。
- **回到 Windows（ssdiag 0.9.14 只读）**：`VERDICT [ada]: UNLOCKED (override values live)`；`CANARY: intact + SS live`；`[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000`；TPC 仍 10/12（尚未 OVR）。
- **OVR 开核**：`ssdiag.exe --ovr-race --sync-wpr --select 28e1`（正文记录）：
  - `RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)`；`plan: GPC0 mask=0x1 ... STATUS 0x31 -> drop 0x1 / target 0x0`，GPC1 同形。
  - Phase 1 arm：GPC0/GPC1 `OVR <- 0x1`，readback `0x00000001`、`STATUS=0x30` OK；`[+1409.159ms] WPR sync reg 0x08000000 -> 0x08000800 (T_gsp)`；`[+1499.161ms] PHASE 2 drop (T_gsp+90.002ms)`，readback `0x0`、`STATUS=0x31` OK；`[+1543.659ms] WPR1 LOCK DETECTED (sync=0x08000880, drop->lock margin 44.500ms)`；`[+1544.662ms] PHASE 3 restore (WPR1-lock+1.002ms)`，readback `0x1`、`STATUS=0x30` OK；final GPC0/GPC1 `OVR=0x1 STATUS=0x30`、`PMC_BOOT_0=0x197000a1 OK`、`RESULT=RACE-OK`。
  - OVR 后读回：`RECONF=[0x00000001,0x00000001,0x00000000]`、`OVR=[0x00000001,0x00000001,0x00000000]`；GPC0/GPC1/GPC2 全部 4 TPC `[ON]` → **12/12 TPC = 24/24 SM**；`GR_UNIT_TPC sum=12`、`STATUS_OPT_TPC_GPC active=12/12` MATCH；`TOPO CHECK ... consistent`；`VERDICT [ada]: UNLOCKED (override values live)`；`CANARY: intact + SS live`。
  - GPU-Z 2.72.0：`Shaders 3072 Unified`、Device ID `10DE 28E1 - 1043 14C3`、6144 MB GDDR6 96-bit 192 GB/s、ReBAR Enabled；GPU Keybench `gpu_status` 报 **24 SM / 3072 cores**（解锁前 20 / 2560）。
- **性能 A/B（GPU Keybench 1.0.1，MIT；https://github.com/tushenCQC/gpu-keybench ）**：状态 + GEMM 短测（FP16/BF16/FP8 8192³，TF32/FP32 4096³；CUDA Event；5 预热 + 20 次中位数 × 2 轮均值；抽样 CPU FP64 校验；FP8 额外试一个 cuBLASLt 候选，逐元素相等才采用）。本机常驻 python 进程会触发 busy 守卫，数据由发布包内 `worker.py` 直接运行得到（`-X utf8 -I -B worker.py`，参数同其 MCP 调用）；报告者称是工具原样输出。环境：Python 3.12 + PyTorch **2.14.1+cu130**（CUDA 13.0）；驱动 617.42；enforced power limit ≈ **79.8–80.0 W**；温度 ≈ 49–51 °C；独显直连；前后同一台机同一环境。

| 精度（单位 TFLOPS） | 原厂（20 SM，半速锁） | 解锁+OVR（24 SM）第 1 次 | 第 2 次（重跑） | 提升（第 1 次 / 原厂） |
| --- | ---: | ---: | ---: | ---: |
| FP16（FP32 累加） | 23.07 | **40.25** | 41.21 | **+74.5%** |
| BF16（FP32 累加） | 23.21 | **41.37** | 42.20 | **+78.2%** |
| FP8（E4M3→FP32） | 44.39 | **75.92** | 78.97 | **+71.0%** |
| TF32（FP32 累加） | 10.93 | **19.89** | 18.61 | **+81.9%** |
| FP32（对照组） | 6.12 | 6.42 | 6.69 | +4.8% |

- 原厂 FP8 记为 44.39：默认 45.23，cuBLASLt 候选通过逐元素校验但略慢，工具按规则记 44.39。
- **独立交叉验证**：另用不在 GPU Keybench 里的 `torch.mm` 脚本（4096³，CUDA Event 20 次中位数）：FP16 40.93 / BF16 41.53 / TF32 20.24 / FP32 6.45 TFLOPS，与上表一致。
- **正确性**：worker 抽样校验误差 0.00032（阈值 0.01）；另做 4096³ FP16 vs FP32 参考：`max|err|/max|ref| = 4×10⁻⁴`、RMS `2×10⁻⁴`，两次运行逐位相同。
- **报告者解读**：速率锁 2× × 开核 24/20 = 理论上限 2.4×；约 80 W 的 enforced 功耗墙下实测 1.7–1.9×；FP32 对照基本持平，说明不是整卡时钟/环境变化；3072 核 = 与 4060 Laptop / 4060 桌面同级的完整 AD107 计算阵列，但显存仍是 4050 的 6 GB / 96-bit / 192 GB/s。

## 判读与限制

1. **无原始附件**：讨论正文未附 `loader.log`、原始 `ssdiag` 输出、OVR 完整控制台输出或 GPU Keybench JSON/CSV；上述 EFI/OVR/性能数据均为报告者正文转录与摘要。归档只保存正文原字节（`discussion-496-body.md`），无独立文件可哈希复核。
2. **单机单次、仅 GEMM 微基准**：未做 ComfyUI 等端到端计时、长稳、S3/S4；只在独显直连、RTD3 未改（默认允许）下约 40+ 分钟未掉锁；睡眠/休眠/重启后的保留未验证；未测试混合输出模式（本机为 MUX 直连）。
3. **Secure Boot 状态**：执行事务时关闭（原为 ON），解锁后未恢复；HVCI 保持开启。报告未记录 Secure Boot 关闭是否影响 EFI 启动路径，不外推到 Secure Boot ON 的 EFI 启动。
4. **同型号对照与独立性**：与 [#369](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/369) 同为 FA507NU / `28e1` / 10/12 TPC（2 个 plain RECONF），但本次首次给出 OVR 后寄存器读回、RACE-OK 时序、GPU Keybench 精度谱 A/B 与独立 GEMM 交叉验证；仍为单卡、单机、报告者自报。
5. **性能测量边界**：GPU Keybench 为 GEMM 微基准，非应用端到端；性能功耗由工具/环境记录（约 80 W，49–51 °C），未提供逐次功耗/时钟遥测；FP32 对照组 +4.8% 提示存在少量环境/时钟波动，但远小于 1.7–1.9× 的主效应；未做锁态（20 SM 全速）单独对照，故倍率同时包含半速锁解除、SM 20→24 与 OVR 影响。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `sux-dl` |
| 讨论 | [D#496](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/496)（Show and tell；2026-12-31T10:14:17Z；0 评论；无附件） |
| 机型 | ASUS TUF Gaming A15 FA507NU（BIOS `FA507NU.316`，2024-11-04）+ AMD Ryzen 7 7735H |
| GPU | NVIDIA GeForce RTX 4050 Laptop GPU，AD107 Rev A1 `10de:28e1`（SUBSYS `14C31043`，VBIOS `95.07.24.00.3f`，`PMC_BOOT_0=0x197000a1`，6 GB GDDR6 96-bit / 192 GB/s） |
| 系统/驱动 | Windows 11 26H2 `26300.10248`；NVIDIA 617.42（`32.0.16.1742`，LEGACY，`EnableGpuFirmware` 未设）；MUX 独显直连；ReBAR 8192 MiB；PCIe Gen4 x8；RTD3 默认允许；HVCI ON；Secure Boot 解锁时关闭未恢复 |
| 工具 | `nv-uefi-unlocker v2.3.0-rc7`（`make-usbroot.ps1 -Family 40`，默认 `v67-ad102-four-plm.bin`）；`ssdiag 0.9.14`（只读 + `--ovr-race --sync-wpr --select 28e1`）；GPU Keybench 1.0.1；PyTorch 2.14.1+cu130 |
| 结果 | 解锁后 `UNLOCKED`；OVR `RESULT=RACE-OK`；20→24 SM / 2560→3072 CUDA；GPU Keybench FP16 +74.5% / BF16 +78.2% / FP8 +71.0% / TF32 +81.9% / FP32 对照 +4.8%（单机、单次） |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`discussion-496-body.md`](discussion-496-body.md) | Discussion 正文原始快照（GraphQL `body` 原字节，UTF-8，含全部表格与代码块） | 6,900 | `4b3dcd8fe1a861e20efcc1b3b9a07fea24b9438397f6f61f5bcf165b73e3083d` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始讨论：<https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/496>（归档时无附件、无评论）。

## 关联

- 同型号先前现场：[#369](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/369)（ASUS TUF FA507NU `28e1`，首个 AD107 OVR 20→24 SM，只有 GPU-Z/文字，无 OVR 后原始日志）；本讨论补 OVR 时序/读回、GPU-Z 2.72.0 与 GPU Keybench A/B。
- 同 ID `28e1` 的其他 AD107 记录：兼容性矩阵 `docs/compatibility{,.en}.md` 的 AD107 `28e1` 行/小节；同族 `28a1` 的 [D#483](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/483)（MSI GF63，20→24 SM，无性能 A/B）。
- 社区报告表：`docs/community-reports{,.en}.md` D#496 行。
