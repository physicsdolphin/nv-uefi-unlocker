## 摘要 / Summary

AD102 版 RTX 4070 Ti SUPER 16GB（`10de:2689` / SUBSYS `10DE1771` / VBIOS `95.02.6c.00.39`）的只读 TPC 矩阵：**33/72 TPC = 66/144 SM**。唯一 plain `[REC]` 切口是 **GPC7.TPC0**（`RECONF[7]=1`，`OPT=OVR=CTRL=DEF=CP=0`），也是唯一可走 Ada OVR race 的候选（潜在 66→68 SM / 8448→8704 CUDA）。

**只跑了只读 ssdiag；没有制盘、没有跑 EFI/TX、没有 `--ovr-race` 或任何写入，也不是解锁成功报告。** 之前 2689 的 OVR 成功例切口记录为 GPC8.TPC0；本卡是 GPC7.TPC0，补一个不同切口的只读样本。

## 工具版本 / Tool version

- `ssdiag-x86_64-windows-0.9.14.exe`（v2.3.0-rc7），SHA-256 `28173cce…9a7c0c`
- 管理员只读 `ssdiag --select 2689`，exit 0；另跑了 `ssdiag --inventory`
- 没有 loader / TX payload / `--ovr-race` / 本地修改；未改 VBIOS

## GPU 与平台 / GPU and platform

- GPU：RTX 4070 Ti SUPER 16 GB，`10de:2689`，SUBSYS `10DE1771`，BDF `01:00.0`，GPU part `2689-175-A1`；die **AD102**（`PMC_BOOT_0=0x192000a1`）
- VBIOS `95.02.6c.00.39`；CPU Ryzen 7 9700X；主板 MSI B650M GAMING WIFI（MS-7E30），BIOS 1.80；32 GB DDR5-6000
- Win11 24H2 26100.9711；驱动 610.88（32.0.16.1088，**LEGACY**）；295 W 功耗墙
- ReBAR 未启用（BAR1 256 MiB）；SDEV absent、HVCI runtime clear、blocklist ON；Secure Boot unknown
- 显示：nvidia-smi Disp.A=On；AMD Radeon iGPU（1002:13c0）同时枚举；2560×1440 / 1920×1080 二显示器

## 操作过程 / Procedure

2026-12-30 stock 启动，无 marker / `tx.ini` / EFI：先 `ssdiag --inventory`，再管理员 `ssdiag --select 2689`。首次 `StartService ... win32 31`（360 主动防御在运行）；退出 360 后同命令重跑成功（exit 0），退出即删服务。无重启、无前后对比。

## EFI 执行结果 / EFI execution result

未进行；无 `loader.log`。

## 系统内验证 / In-OS verification

```text
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
  GPC0  [DEF] [OFF] [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  GPC1  [OFF] [OFF] [OFF] [OFF] [DEF] [OFF]   0 TPC / 0 SM (GPC disabled)
  GPC2  [DEF] [DEF] [DEF] [DEF] [DEF] [DEF]   0 TPC / 0 SM (GPC disabled)
  GPC3  [OFF] [OFF] [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  GPC4  [OFF] [OFF] [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  GPC5  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC6  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC7  [REC] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC8  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC9  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC10 [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC11 [OFF] [OFF] [DEF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  total: 33/72 TPC active = 66/144 SM (AD102: 12 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 2 fuse/OFF (yellow), 1 RECONF (orange), 9 protected defect DEF, 27 TPC in GPC-disabled rows
```

- `RECONF=[0,0,0,0,0,0,0,1,0,0,0,0]`，`OVR=[0×12]`；`OPT[5]=OPT[6]=0x1` → **GPC5.TPC0 / GPC6.TPC0 是 OPT OFF**（OVR 不可回收）
- `OPT_GPC_DISABLE=0x81f`（GPC0–4、GPC11 整组禁用）；`OPT_GPC_DEFECTIVE=0x4`（GPC2）；`GR_UNIT_TPC sum=33`，`active=33/72 (MATCH)`
- `SECURE_FUSE_RESENSE_DISABLE 0x821058=1`、`DISABLE_SW_OVR_STAT 0x820084=1`、`EN_SW_OVERRIDE 0x820040=1`
- stock 门态：`FEAT_PLM` / `RECONFIG_PLM` = `0xffffff8f`；`VERDICT [ada]: NOT_UNLOCKED`
- 完整 ssdiag（684 行）：https://gist.github.com/sodiumDB/57c8b596feb778c2d817ae8572af8007

## 原始证据 / Raw evidence

完整只读输出：https://gist.github.com/sodiumDB/57c8b596feb778c2d817ae8572af8007     （磁盘/分区行已省略）。没有 `loader.log`（未跑 EFI）。

## 性能对比 / Performance comparison

未测。

## 限制条件与相关记录 / Limitations and related reports

只读、单次、单卡；`DEF=0` 不等于健康证明，OVR 候选未实机验证。相关：#417、#398（2689 的 33→34 TPC 成功例）；#237（AD102 OVR 机制；其中 2689 的切口记录为 GPC8.TPC0）；#414（AD104 OPT 层负结果，DSOV/resense 门）；#385（作者：当前 40 系 OVR 只能取消 plain RECONF）；#374（Ada 的 `tpc_unlock` 呈 `ETpcEdit`）。
