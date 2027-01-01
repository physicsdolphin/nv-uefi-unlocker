# Discussion #542: 【成功报告】MSI RTX 4070 Ti SUPER（AD103 10de:2705）+ v2.3.0-rc7 + ssdiag 0.9.14：Secure Boot 常开，66→68 SM

- Author: @R-Josef
- Created: 2027-01-01T01:00:21Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/542
- State: —
- Labels: —
- Archived: 2027-01-01

## Original body

## 硬件与环境

- **GPU**：MSI GeForce RTX 4070 Ti SUPER 16GB，AD103（10DE:2705），SUBSYS 1462:513E，VBIOS 95.03.45.40.80，BDF 2d:00.0
- **驱动**：32.0.16.2147（621.47），Legacy（EnableGpuFirmware 未设置）
- **系统**：Windows 11 26H2 build 26300.10251
- **主板/CPU**：MSI MPG X570 GAMING PLUS（MS-7C37），BIOS A.R1；Ryzen 9 5950X
- **平台状态**：Secure Boot ON、HVCI ON、VBS 运行中、SDEV ACPI 表不存在；ReBAR 开启（BAR1 16 GiB，BAR0 16 MiB）
- **工具版本**：nv-uefi-unlocker **v2.3.0-rc7**（release 包，ad102 family 布局，maker 用本地驱动 GSP 621.47 生成资产）；**ssdiag 0.9.14**（SHA-256 28173cce…7c0c）

## 安装方式：内置 ESP + MOK 签名，Secure Boot 全程开启

- 布局写入 D 盘（Kingston SA400S37480G）的 512 MB ESP 根目录，loader 放在 \EFI\NVUNLOCK\；同目录放 Debian 的微软签名 shim（BOOTX64.EFI）、用官方 Route B 脚本（make-secureboot-cert.ps1 -Route B，补 .sbat 并用本机 MOK 证书签名）后的 loader（命名 grubx64.efi）、mmx64.efi 和 MOK.der。
- 用 mokutil --import 登记 MOK（一次，MokManager 完成）；固件 db/PK/KEK 未动。
- 新建独立固件启动项 NVUnlock，指向 \EFI\NVUNLOCK\BOOTX64.EFI；不覆盖原有 debian / Windows 引导文件。tx.ini 里 chain_target = \EFI\debian\shimx64.efi，开核完成后链回 Debian shim → GRUB。
- 在 Debian 的 GRUB 配置里加了 Windows Boot Manager 项，方便开核后从 GRUB 选 Windows 或 Debian。

### 两个顺带踩到的坑

1. GRUB 链 Windows 时，如果只把 bootmgfw.efi 所在的 ESP 存到一个变量、却不把 root 指过去，bootmgfw 会以 Debian 根分区作为自己的设备去读 \EFI\Microsoft\Boot\BCD，报 0xc000000b（BCD missing）。正确写法是 `search --no-floppy --file --set=root /EFI/Microsoft/Boot/bootmgfw.efi` 后 `chainloader /EFI/Microsoft/Boot/bootmgfw.efi`。
2. 主板固件会自动生成一个指向 \EFI\DEBIAN\GRUBX64.EFI 的第二个 debian 启动项（efibootmgr 里带 ..BO，对应 Debian bug #1102182）；删掉后下次开机仍会自己出现，和本工具无关，忽略即可。

## EFI loader 结果（loader.log 摘录）

```
SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01100080) READOUT_0 0x823814=0x00000300
POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)
POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff
HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff ... canary=intact(...) ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
CHAIN: pinned loader found ... \EFI\debian\shimx64.efi
```

## 系统内读回（ssdiag 0.9.14，只读）

- `VERDICT [ada]: UNLOCKED (override values live)`
- `CANARY: intact + SS live`
- 原厂 TPC 矩阵：33/40 TPC = 66/80 SM；切口：2 fuse/OFF（GPC0.TPC0、GPC1.TPC0）、1 plain RECONF（GPC2.TPC0）、4 DEF（GPC3 整组 4 TPC，OPT_GPC_DISABLE/DEFECTIVE=0x8，DEF=CP=0xF）

### OVR 回收 GPC2.TPC0

`ssdiag 0.9.14 --ovr-race --sync-wpr --select 2705`（Windows Legacy 默认时序）：

- Phase 1 arm：GPC2 OVR <- 0x1，回读 0x1，STATUS 0x00000000 → OK
- T_gsp +90 ms drop：OVR <- 0x0，回读 0x0，STATUS 0x00000001 → OK
- WPR1 lock 后 +1 ms restore：OVR <- 0x1，回读 0x1，STATUS 0x00000000 → OK；drop→lock margin **23.000 ms**
- `RESULT=RACE-OK`、`device PnP after trigger: status=0x0180200a problem=0`、trigger exit 0

复跑只读 ssdiag：**34/40 TPC = 68/80 SM**，GPC2 变成 6 TPC / 12 SM；`VERDICT [ada]: UNLOCKED`、`CANARY: intact`。

CUDA driver attribute：**MULTIPROCESSOR_COUNT = 68**（cc 8.9，256-bit 总线）；CUDA `%smid` 探针实际观察到 68 个不同 SM ID（0–67）。

## 本机实测（开核后的本次会话）

- **自写 FP32 PTX 自校验内核**：45.5 s 满载（272 blocks × 256 threads），共 60 轮，每轮输出与首轮逐位一致，0 mismatch；CPU 参考实现校验在压测前后均通过。最高温度 **62.3 °C**，功耗峰值 **263 W**（墙 285 W），SM 频率中位 2775 MHz / 最高 2805 MHz；无降频、无 TDR/WHEA/nvlddmkm 错误。
- **cuBLAS 13.0.2，8192³ GEMM**：FP16→FP32 **161.3 TFLOPS**、BF16→FP32 **166.3 TFLOPS**、TF32 **85.7 TFLOPS**、FP32 SIMT（默认 math，对照）33.0 TFLOPS。注：这里没有做锁定态同机 A/B，对照仓库里同型号的实测基线（~90 / ~90 / ~45 TFLOPS）看，张量路径已回到全速。
- **Strata（engine 0.1.97，Qwen4-35B-A3B UD-Q4_K_XL，context 262144）benchmark**：Conversation 184.8 tok/s（此前 160.7，约 +15%）、Prose 174.2（此前 158.8）、prefill 6795 tok/s（此前 1627）。但前后 seed / context（131072→262144）不同，且 Structured JSON 两次 benchmark 的输出长度完全不同（167 vs 2048 tokens，MTP 命中率差异导致 158→428 tok/s），**不能直接对比**；这些应用侧数字只作参考。

## 限制与说明

- 单机、单卡、单 boot；没有测 S3/S4、长时间稳定性、游戏，也没有同机锁定态的张量 A/B。
- Secure Boot 全程 ON，MOK 只用来信任自签 loader；固件密钥库未改。
- 开核是易失的，重启/断电后需重新从 NVUnlock 启动。OVR 生效期间请勿使用设备管理器的普通禁用/启用或重装/升级驱动（会 Code 43，见 FAQ #416），需要重新初始化时走同一条 `--ovr-race` 流程。

感谢项目的工具与文档，尤其感谢 FAQ 里关于双 ESP、Code 43 和 Secure Boot MOK 路线的说明。
