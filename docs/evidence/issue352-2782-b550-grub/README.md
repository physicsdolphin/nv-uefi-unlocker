# Issue #352 — Gigabyte RTX 4070 Ti（AD104 `2782`）+ MSI B550-A PRO：Win11/Ubuntu 双系统经 GRUB，v2.2.1 解锁 + 1 h 稳定测试

来源：[issue #352](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/352)（2026-12-19 报，报告者 `fyrestormx`）
归档日期：2026-12-20

## 结论先行

- 官方 **v2.2.1** 源码构建（commit `e19a254b70998c98d35cbddf0cd87eaa5d7dbf82`，无改动）在 **Gigabyte RTX 4070 Ti 12 GB（`10de:2782`，SUBSYS `1458:40d2`）** + MSI B550-A PRO 上完成解锁；启动形态为 **Windows 11 / Ubuntu 双系统，经 GRUB 菜单进入 Windows**。
- **新 `2782` 样本/新板卡厂商**：此前 `2782` 记录为 ASUS TUF OC（[D#140](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/140)、[D#243](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/243)）；本条补上 Gigabyte 子设备 ID（`1458:40d2`）与 MSI B550-A PRO 平台，并首次记录 GRUB 链载后的 EFI 摘录与 1 小时压力测试。
- EFI 摘录显示全链通过（布局→FWSEC→booter→selector 写→原厂签名复原→POST-FLR 存活→native-GOP 重建→POST-GOP 读回→HANDOFF-OUT），`SS0=0x88888888` / `SS1=0x8`，canary intact。**报告者明确未运行 ssdiag，无系统内寄存器读回**；性能与 60 分钟压力测试是唯一系统内证据。
- 30 s 超时负控实测生效：Boot 1 无 marker、错过 Enter 提示 → 超时零 GPU 写并继续进入 GRUB。

## 平台与身份

| 项 | 值 |
| --- | --- |
| GPU | Gigabyte RTX 4070 Ti 12 GB（AD104），`10de:2782`，SUBSYS `1458:40d2`，未改卡；VBIOS `95.04.31.00.bd` |
| 主机 | AMD Ryzen 9 5900X，MSI B550-A PRO (MS-7C56)，BIOS `A.L1` |
| OS / 驱动 | Windows 11 Pro build `26200`；NVIDIA 621.47；另装 Ubuntu 双系统 |
| 显示 | 3 台显示器，全部 DisplayPort 直连 4070 Ti，无 iGPU；混合 1080p/1440p |
| 平台设置 | 一次性启动菜单选 U 盘；Secure Boot off；loader 未检出 CSM；Windows 内 BAR1 为 16 GiB（平台 ReBAR，非本项目 `rebar = auto` 结果） |
| 工具 | 官方 **v2.2.1** 源码（commit `e19a254b70998c98d35cbddf0cd87eaa5d7dbf82`），无源码改动；WSL Ubuntu 26.04 构建 |
| 构建命令 | `make-usbroot.sh --family 40 --utils-source arch`，复制到 FAT32 U 盘 |

构建说明：`--utils-source run` 失败，脚本提示该 assets build 不支持 `fw-run`；改用 `arch` 成功（与当前 assets/发布包能力一致，非解锁故障）。

## 启动流程与负控

- **Boot 1（无 marker）**：错过 Enter 提示，30 s 超时后 **零 GPU 写**中止，随后继续进入正常 GRUB 菜单——负控按设计工作。
- **Boot 2（`i_know_what_i_am_doing.txt` = 10）**：全链解锁 → 交回 GRUB → Windows。

## EFI 链（报告者提供的 `loader.log` 摘录，非完整日志）

报告者说明：摘录省略了 boot-entry 段和诊断 dump，**不是完整 `loader.log`**；因此本目录无可校验附件，仅归档原文摘录。

```text
[  15771ms] INFO : loader::tx: TX: detach+claim ok
[  15907ms] INFO : loader::tx: TX: layout ok (frts=0x2ff800000)
[  17360ms] INFO : loader::tx: TX: fwsec ok (WPR2 verified)
[  17549ms] INFO : loader::tx: TX: booter fired
[  17559ms] INFO : loader::tx_booter: POST-BOOT: FEAT_PLM=0xffffffff SS0=0x7134164 SS1=0x1
[  17570ms] INFO : loader::tx_booter: POST-BOOT: FACTORY FEAT_READOUT_1=0x00410080 (0 = full speed; badf5040 = PLM still closed)
[  17610ms] INFO : loader::tx: TX: execution verified
[  17646ms] INFO : loader::tx_booter: selector read: SS0=0x7134164 expected_unlock=0x88888888
[  17646ms] INFO : loader::tx_booter: selector write: SS0=0x88888888
[  17646ms] INFO : loader::tx_booter: selector read: SS1=0x1 expected_unlock=0x8
[  17646ms] INFO : loader::tx_booter: selector write: SS1=0x8
[  17646ms] INFO : loader::tx: SELECTOR RESULT: SS0=0x88888888 SS1=0x8
[  17656ms] INFO : loader::tx: TX: stock signature restored
[  18141ms] INFO : loader::tx_booter: POST-FLR: GFW halted the cores
[  18868ms] INFO : loader::tx_booter: POST-FLR: WPR2=0x1ffffe00/0x0
[  18878ms] INFO : loader::tx_booter: POST-FLR selectors: ss0=0x88888888 ss1=0x8 (0 = locked, expected in replay)
[  18908ms] INFO : loader::tx: POST-FLR: verified (selectors survive AON)
[  20064ms] INFO : loader::gop_native: NATIVE-GOP: binding Supported=SUCCESS
[  20315ms] INFO : loader::gop_native: NATIVE-GOP: binding Start=SUCCESS
[  21143ms] INFO : loader::gop_native: NATIVE-GOP: verified GOP child Handle(0xd50cff18) (2560x1440) after 0 probe(s)
[  21453ms] INFO : loader::gop_native: NATIVE-GOP: console rebound to the native GOP child
[  22228ms] INFO : loader::gop_native: NATIVE-GOP: complete (display path verified)
[  22355ms] INFO : loader::tx_booter: POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe) (read-only, after the console rebuild)
[  22375ms] INFO : loader::tx_booter: POST-GOP: unlock intact after the console rebuild (FEAT_PLM=0xffffffff = gate handed off open (default since the 2026-11-08 bench))
[  22418ms] INFO : loader::tx: FINAL: transaction complete, all DMA released, bridge BME restored
[  22436ms] INFO : loader: SELECTOR RESULT: transaction complete
[  22948ms] INFO : loader::tx: HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xbadf5040 ss0=0xbadf5040 ss1=0xbadf5040 readout=0xbadf5040 | tu10x:unlock=false ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
[  22982ms] INFO : loader: TX: multi-GPU pass complete (1 target(s): 1 attempted, 0 skipped - per-card verdicts above)
```

## 显示观测（GRUB 画面偏中，原因未确认）

解锁后 GRUB 画面看起来偏离中心。日志显示固件起始 console 为 **1920x1080**，native-GOP 重建返回 **2560x1440**；报告者环境为混合 1080p/1440p 多屏，并明确未确认该分辨率变化就是 GRUB 偏移的原因。该现象不影响进入 Windows（报告者将其描述为显示布局观测，而非解锁失败）；若复现，可在 `tx.ini` 测试 `reconnect = off` 对比，或仅作为固件/GRUB 显示模式的良性行为记录。

## 系统内验证与性能

未运行 ssdiag；无系统内 `FEAT_PLM`/SS/READOUT/BAR 读回。唯一系统内证据为性能 A/B 与 60 分钟压力测试。

**性能 A/B**：同一脚本前后对比，PyTorch 2.7.1+cu128，dense 8192×8192 matmul，3 轮取最好，285 W 功耗墙；**after 与日志摘录为同一次 boot**（before 为解锁前基线，跨 boot）。

| 测试 | Before (TFLOPS) | After (TFLOPS) | 变化 |
| --- | ---: | ---: | ---: |
| FP16 | 83.4 | 146.4 | **+76%** |
| BF16 | 83.4 | 149.0 | **+79%** |
| TF32 | 41.2 | 73.6 | **+79%** |
| FP32 control | 28.2 | 29.0 | +3% |

**60 分钟压力测试（解锁态，同 boot）**：连续 8192×8192 BF16/FP16/TF32 matmul，285 W 墙下维持约 **145 / 141 / 72 TFLOPS**，峰值温度 69 °C；每 30 个乘积与参考值逐位比对，**11,502 次校验 0 mismatch**；Windows 事件日志无 nvlddmkm 或 WHEA 事件。

## 限制与未验证

- **无 ssdiag / 系统内寄存器读回**：解锁状态仅由 EFI 摘录 + 性能与压力结果佐证；GPU-Z 与寄存器级读回未提供。
- **日志非完整版**：只提供 boot 2 的摘录（省略 boot-entry 与诊断段），无法核对冷态枚举、`FEAT_READOUT_1` 初值与完整 Stage 流程。
- 性能为跨 boot A/B（before 另一次 boot）；after 与摘录同 boot，但未说明 before 是否同一驱动/温度条件，无方差统计。
- 未测睡眠/恢复、热重启、Ubuntu 下性能；目前仅一机一次成功解锁 boot。
- 显示设置中 Windows 侧 BAR1 为 16 GiB（平台 BIOS ReBAR），本项目 `rebar = auto` 未在此次报告中启用/验证；显示分辨率变化仅记录为观察，因果未确认。
- 报告者为单卡（`TX: multi-GPU pass complete (1 target(s): 1 attempted, 0 skipped)`）。

## 归档说明

报告未附带可下载附件；本目录 README 中的日志摘录按 issue 原文转存。原 issue 交叉引用 `2782` 既往记录：[#105](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/105)、[Discussion #140](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/140)。
