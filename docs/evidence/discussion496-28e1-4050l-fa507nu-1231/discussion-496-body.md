## 机器与环境

| 项 | 值 |
|---|---|
| 机型 | ASUS TUF Gaming A15 FA507NU（BIOS FA507NU.316，2024-11-04） |
| CPU | AMD Ryzen 7 7735H |
| GPU | NVIDIA GeForce RTX 4050 Laptop GPU，`10de:28e1`，SUBSYS `14C31043`，VBIOS `95.07.24.00.3f`，`PMC_BOOT_0=0x197000a1`（AD107 Rev A1） |
| 系统 / 驱动 | Windows 11 26H2（26300.10248）；NVIDIA 617.42（32.0.16.1742），LEGACY（`EnableGpuFirmware` 未设） |
| 显示模式 | MUX 独显直连（内屏挂在 NVIDIA 适配器上） |
| 其他 | Secure Boot 原为 ON（解锁操作时关闭）；HVCI ON（CodeIntegrity runtime clear）；ReBAR 8192 MiB（size_idx 13）；PCIe Gen4 x8；RTD3 `EnableRuntimePowerManagement` 未设（默认允许） |

## 解锁前（ssdiag 0.9.14 只读）

```
FEAT_PLM=0xffffff8f   SS0=0x61466064   SS1=0x0   READOUT_1=0x00410080
TPC die: AD107 — 3 GPC × 4 TPC × 2 SM = 12 TPC / 24 SM
STATUS=[0x31, 0x31, 0x30]  OPT=[0,0,0]  CTRL=[0,0,0]
DEFECTIVE=[0,0,0]  DISABLE_CP=[0,0,0]
RECONF=[1,1,0]  OVR=[0,0,0]
             TPC0  TPC1  TPC2  TPC3   active
GPC0        [REC] [ ON] [ ON] [ ON]   3 TPC / 6 SM
GPC1        [REC] [ ON] [ ON] [ ON]   3 TPC / 6 SM
GPC2        [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
total: 10/12 TPC active = 20/24 SM
cuts: 0 fuse/OFF, 2 RECONF, 0 DEF
VERDICT [ada]: NOT_UNLOCKED
```

`GPC0.TPC0`、`GPC1.TPC0` 均为 plain `[REC]`，0 fuse/OFF、0 DEF/CP 保护 —— 与 #369 那台同型号 FA507NU 的 TPC 状态一致。

## 解锁（EFI）+ 开核（OVR）

1. **制盘 / 启动**：`nv-uefi-unlocker v2.3.0-rc7` 发布包，`make-usbroot.ps1 -Family 40`（默认 40 系载荷 `v67-ad102-four-plm.bin`：FEAT+XVE+RECONF 三开门；未写 `tx.ini` / marker），FAT32 U 盘。一次性启动菜单选 U 盘，界面出现后按回车确认（约 21 s）。

2. **loader.log 摘要**（U 盘根目录）：

```
TX: ===== target 1/1: 10de:28e1 @ 0000:01:00.0 =====
TX: execution verified
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
POST-FLR: verified (selectors survive AON)
POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact
POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff (gates intact after GOP reconnect)
FINAL: transaction complete, all DMA released, bridge BME restored
HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
CHAIN-BOOT: ... -> '\EFI\MICROSOFT\BOOT\BOOTMGFW.EFI' ...
CHAIN: LoadImage (FromDevicePath) → LoadImage ok → StartImage enter
```

3. **回到 Windows（ssdiag 0.9.14 只读）**：`VERDICT [ada]: UNLOCKED (override values live)`；`CANARY: intact + SS live`；`[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000`；TPC 仍 10/12。

4. **OVR 开核**：`ssdiag.exe --ovr-race --sync-wpr --select 28e1`

```
RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
plan: GPC0 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x31 -> drop 0x1 / target 0x0
plan: GPC1 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x31 -> drop 0x1 / target 0x0
PHASE 1 arm: GPC0 OVR <- 0x1 readback=0x00000001 STATUS=0x30 OK
PHASE 1 arm: GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x30 OK
[+1409.159ms] WPR sync reg 0x08000000 -> 0x08000800  (T_gsp)
[+1499.161ms] PHASE 2 drop (T_gsp+90.002ms): GPC0/GPC1 OVR <- 0x0 readback=0x0 STATUS=0x31 OK
[+1543.659ms] WPR1 LOCK DETECTED (sync=0x08000880, drop->lock margin 44.500ms)
[+1544.662ms] PHASE 3 restore (WPR1-lock+1.002ms): GPC0/GPC1 OVR <- 0x1 readback=0x1 STATUS=0x30 OK
final: GPC0 OVR=0x1 STATUS=0x30 OK; GPC1 OVR=0x1 STATUS=0x30 OK PMC_BOOT_0=0x197000a1 OK
RESULT=RACE-OK
```

5. **OVR 后读回**：

```
RECONF=[0x00000001, 0x00000001, 0x00000000]  OVR=[0x00000001, 0x00000001, 0x00000000]
GPC0/GPC1/GPC2 全部 4 TPC [ON] → total: 12/12 TPC active = 24/24 SM
GR_UNIT_TPC sum=12 ... STATUS_OPT_TPC_GPC active=12/12 (MATCH)
TOPO CHECK: GR/PTOP/ring/status ... consistent
VERDICT [ada]: UNLOCKED (override values live)   CANARY: intact + SS live
```

GPU-Z 2.72.0 显示 **Shaders 3072 Unified**、Device ID `10DE 28E1 - 1043 14C3`、6144 MB GDDR6 96-bit 192 GB/s、ReBAR Enabled；GPU Keybench 的 `gpu_status` 报 **SM 24 / cores 3072**（解锁前 20 / 2560）。

## 性能 A/B（GPU Keybench 1.0.1）

- 工具：**GPU Keybench**（MIT）https://github.com/tushenCQC/gpu-keybench — 状态 + GEMM 短测（FP16/BF16/FP8 8192³，TF32/FP32 4096³；CUDA Event；5 预热 + 20 次中位数 × 2 轮均值；抽样 CPU FP64 校验；FP8 额外试一个 cuBLASLt 候选，逐元素相等才采用）。
  注：本机常驻 python 进程会触发它的 busy 守卫，所以数据由发布包内的 `worker.py` 直接运行得到（参数同其 MCP 调用：`-X utf8 -I -B worker.py`），是工具原样输出。
- 环境：Python 3.12 + PyTorch **2.14.1+cu130**（CUDA 13.0）；驱动 617.42；enforced power limit ≈ 79.8–80.0 W；温度 ≈ 49–51 °C；独显直连；解锁前后同一台机同一环境。

| 精度 | 原厂（20 SM，半速锁） | 解锁+OVR（24 SM）第 1 次 | 第 2 次（重跑） | 提升（第 1 次 / 原厂） |
|---|---:|---:|---:|---:|
| FP16（FP32 累加） | 23.07 | **40.25** | 41.21 | **+74.5%** |
| BF16（FP32 累加） | 23.21 | **41.37** | 42.20 | **+78.2%** |
| FP8（E4M3→FP32） | 44.39 | **75.92** | 78.97 | **+71.0%** |
| TF32（FP32 累加） | 10.93 | **19.89** | 18.61 | **+81.9%** |
| FP32（对照组） | 6.12 | 6.42 | 6.69 | +4.8% |

单位 TFLOPS。原厂 FP8 记为 44.39：默认 45.23，cuBLASLt 候选通过逐元素校验但略慢，工具按规则记 44.39。

- **独立交叉验证**：另用一个不在 GPU Keybench 里的简单 `torch.mm` 脚本（4096³，CUDA Event 20 次中位数）：FP16 40.93 / BF16 41.53 / TF32 20.24 / FP32 6.45 TFLOPS，与上表一致。
- **正确性**：worker 抽样校验误差 0.00032（阈值 0.01）；另做 4096³ FP16 vs FP32 参考：max|err|/max|ref| = 4×10⁻⁴，RMS 2×10⁻⁴，两次运行逐位相同。
- **解读**：速率锁 2× × 开核 24/20 = 理论上限 2.4×；约 80 W 的 enforced 功耗墙下实测 1.7–1.9×。FP32 对照基本持平，说明不是整卡时钟/环境变化。3072 核 = 与 4060 Laptop / 4060 桌面同级的完整 AD107 计算阵列，但显存仍是 4050 的 6 GB / 96-bit / 192 GB/s。

## 边界与备注

- 单机单次；只跑了 GEMM 微基准，没有做 ComfyUI 等端到端计时、长稳、S3/S4 测试。
- 解锁状态易失；本次在独显直连、RTD3 未改（默认允许）下约 40+ 分钟未掉。睡眠/休眠/重启后的保留未验证。
- Secure Boot 为执行事务关闭（解锁后未恢复）；HVCI 开着。

## 参考

- 项目 release：v2.3.0-rc7（含 `ssdiag-x86_64-windows-0.9.14.exe`）
- 测试工具：GPU Keybench — https://github.com/tushenCQC/gpu-keybench （v1.0.1）
- 同型号先前记录：#369（FA507NU 28e1 OVR 20→24 SM）
