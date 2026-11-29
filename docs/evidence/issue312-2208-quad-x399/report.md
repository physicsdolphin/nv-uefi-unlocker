# 4× RTX 3080 Ti 12GB（`10de:2208`）+ Threadripper 2950X / X399 四卡同日解锁

2026-11-29，来源 [#312](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/312)。官方 v2.1.11
release zip 原样（`badge mode`，本地 DriverStore GSP），Windows 11 22H2 + 驱动 621.40。
**四张卡在同一次 EFI 事务内全部解锁**，同一引导的系统内 ssdiag 四卡均判 `UNLOCKED`，
canary intact；PyTorch 四卡 FP16/BF16 各 +53%～+74%（单卡对照轮验证收益只出现在目标卡）。

本记录按 issue 正文转录（附件情况见「局限」）。

## 结果

- 第 1 次：`tx-select-bdf.txt=42:00.0`，无 armed marker → CONFIRM 30 s 内无按键，
  `ABORT ... zero GPU writes`，系统内跑分无变化（零写负控成立）。
- 第 2 次：加 `i_know_what_i_am_doing.txt`，单卡 `42:00.0` 解锁成功。
- 第 3 次：删除 `tx-select-bdf.txt`、保留 armed marker → 四卡按枚举顺序全部执行：
  `multi-GPU pass complete (4 target(s): 4 attempted, 0 skipped)`。

每张卡均走完：`fwsec ok (WPR2 verified)` → `booter fired` → `execution verified` →
`SELECTOR RESULT: SS0=0x88888888 SS1=0x8` → `POST-FLR: verified (selectors survive AON)` →
`POST-GOP: unlock intact`；`HANDOFF-OUT` 为 `readout1=0x00000000 feat_plm=0xffffffff
canary=intact ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`。

分卡差异：

- `09` / `43` 观察到 `PLM flip 0xffffff8f -> 0xffffffff`（约 12 ms）；
  `0a` / `42` 为 `PLM already open at the first verdict read ... success`（race 路径）。
- 四张卡的 SEC2 scrubber 都超时：`SCRUB: SEC2 fired but handoff stuck at 1` →
  `proceeding without it (community chain shape)`，后续阶段正常。
- NATIVE-GOP：`09` / `43` 重建成功（3840×2160）；`0a` / `42` 为
  `no GOP child on target - console left to bootmgfw`，不影响进系统。
- 写入前 SS0 / SS1：`09 = 0x12100021 / 0x7`、`0a = 0x60120077 / 0x6`、
  `42 = 0x0 / 0x0`、`43 = 0x52445051 / 0x6`。

## 系统内验证

Windows 正常进入，两台显示器显示正常。ssdiag v0.7.1（管理员，与 loader.log 同一次启动、
中间未重启）四张卡均为 `VERDICT [ampere]: UNLOCKED (override values live)`：

```
0x823xxx：PLM = 0xffffffff (OPEN)，SS0 = 0x88888888，SS1 = 0x00000008，
          READOUT_1 = 0x00000000 [full speed]
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
```

PyTorch 2.11.0+cu128：`torch.cuda.is_available() = True`，四卡均可用。
设备管理器 / 事件日志：未验证。

## 环境

| 项目 | 内容 |
| --- | --- |
| GPU | 4× RTX 3080 Ti 12GB，`10de:2208`，未改卡 |
| 分卡标识 | `09:00.0` SUBSYS `40871458`，VBIOS `94.02.71.40.4b`；`0a:00.0` SUBSYS `40881458`，VBIOS `94.02.71.40.4c`；`42:00.0` SUBSYS `261219DA`，VBIOS 未匹配（EFI 日志 shadowed ROM 164352 B，其余三卡 157696 B）；`43:00.0` SUBSYS `40881458`，VBIOS 未匹配 |
| CPU / 主板 / BIOS | AMD Ryzen Threadripper 2950X / ASUS ROG Zenith Extreme（X399）/ BIOS 2601（2023-07-20） |
| OS / 驱动 | Windows 11 22H2（22621.4317）/ NVIDIA 32.0.16.2140（621.40），`EnableGpuFirmware` 未设置 |
| 显示 | `09:00.0` 与 `43:00.0` 接显示器；`0a`、`42` 无显示输出 |
| 多卡拓扑 | 四卡无 NVLink，分布在 TR 两个 die 的根复合体下（bus `0x00` / `0x40`）；ssdiag 读回链路 `09`/`42` 为 x8、`0a`/`43` 为 x16（读回时为 Gen1 空闲态） |
| 启动 / 固件开关 | Windows 内"重启"后按 F8 一次性选 U 盘；Secure Boot 关（OS Type = Other OS）；CSM 关；ReBAR 未开（BAR1 = 256 MiB） |
| 平台状态 | vulnerable-driver blocklist ON，HVCI runtime clear；`ssdiag` 显示 `ADVISORY: none` |
| 工具 | v2.1.11 release zip，未修改；`make-usbroot.ps1`（PowerShell 7.7，badge mode，本地 DriverStore 32.0.16.2140 的 GSP），NVIDIA-kernel-module-source-610.43.03 校验通过；4 GB U 盘 FAT32，`xcopy usbroot\* E:\ /E /H /Y` |
| 前置 | 原 Legacy/MBR 启动，先 `mbr2gpt` 转 GPT（D 盘原在扩展分区，先转主分区）并关闭 CSM |

## 性能对比

工具：PyTorch 2.11.0+cu128，Windows，`CUDA_DEVICE_ORDER=PCI_BUS_ID`；负载
`torch.matmul` 8192×8192×8192，FP16 / BF16 输入（默认 FP32 累加），3 次预热 + 20 次计时，
`torch.cuda.synchronize` 后取墙钟时间。功耗 / 时钟：默认设置，未超频，未监控。
"前"为解锁前另一次启动；"后"与附件日志属于同一次启动。

| GPU | FP16 前 → 后 (TFLOPS) | BF16 前 → 后 (TFLOPS) |
|---|---|---|
| `09:00.0` | 67.2 → 116.8（+74%） | 70.3 → 108.3（+54%） |
| `0a:00.0` | 70.4 → 117.2（+66%） | 73.5 → 127.4（+73%） |
| `42:00.0` | 70.3 → 107.5（+53%） | 74.4 → 119.9（+61%） |
| `43:00.0` | 70.4 → 117.6（+67%） | 73.7 → 117.3（+59%） |

第 2 次单卡测试作对照：只有 `42:00.0` 从 70.3 / 74.4 升到 108.3 / 117.2，其余三卡不变。

## 局限

- **附件未出现在 issue 中**（2026-11-30 复核：正文只含一张性能截图，无
  `loader.log` / `ssdiag.txt` / `inventory.txt` 的文件链接）。正文声称已附，疑漏传；
  已回帖请求补传。本记录暂按正文转录，附件到位后按原始日志复核。
- 未验证：长时间真实负载稳定性、睡眠 / 休眠、冷启动后直接进 U 盘的路径；
  每次都是从 Windows 重启（warm）进入 U 盘。
- 第 1 次 CONFIRM 未收到按键的原因不确定，改用 armed marker 后正常。
- v2.1.11 zip 下载后被 Windows Defender 报为 `Trojan:Script/Wacatac.B!ml`
  （`!ml` 启发式，报告者判断为对 `make-usbroot.ps1` 的误报）。

## 与既有记录的关系

- `2208` 此前已有 B 站 opus、Dell OEM `1028:389d` + X570（[D#196](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/196)）、
  应用层点 [#231](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/231) 与截图点
  [D#256](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/256)。本条新增：
  **首个四卡同机（4×2208）Windows 记录**、**首个 Threadripper / X399 双根复合体平台点**、
  **首份四卡同机写入前 SS0/SS1 冷值**。
- 四卡分属两个根复合体、链路宽度不同（x8/x16），仍全部完成事务——为多卡/多根复合体
  拓扑提供一个正面样本；交棒后同一 boot 的 ssdiag 四卡均 `UNLOCKED`，说明 621.40
  驱动初始化未回锁（本机 legacy 模式）。

## 复现要点

1. v2.1.11 release zip 原样，`make-usbroot.ps1` 用本地 DriverStore 的 GSP 资产（badge mode）；
2. GPT/FAT32 4 GB U 盘，`xcopy usbroot\* E:\ /E /H /Y`；
3. Windows 重启 → F8 一次性选 U 盘；
4. 首次可先用 `tx-select-bdf.txt` 钉单卡并在无 marker 下跑 30 s 超时负控；
5. 四卡轮删除 `tx-select-bdf.txt`、保留 `i_know_what_i_am_doing.txt`，armed marker 自动执行；
6. 系统内 `ssdiag` 读回四卡 `VERDICT [ampere]: UNLOCKED`，再用同脚本做性能 A/B。
