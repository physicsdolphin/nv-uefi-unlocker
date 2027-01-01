## 摘要 / Summary

在 **华硕 GeForce RTX 4070 SUPER 12 GB**（`10de:2783`、`SUBSYS 89741043`、AD104 A1、Form B 刀法：`GPC0.TPC0` 为 OPT/OFF 刀、`GPC1.TPC0` 为 RECONF 刀、`0 DEF`）+ **精粤（JGINYUE）B650I Night Devil**（AM5 ITX）+ Ryzen 7 7700 + Windows 11 25H2（`HVCI ON`、`Secure Boot OFF`、原生 16 GiB ReBAR）上，使用官方 **`v2.3.0-rc7`** 与 **`ssdiag 0.9.14`** 完成全链路实测：

- **EFI 与系统内解锁**：六写 AD102 事务（`v67-ad102-four-plm.bin`，默认开启 `quadro`）在 U 盘直启、内部 ESP 常驻重启与**完全断电冷开机免 U 盘自启**（`i_know_what_i_am_doing = 2` + `chain_target_disk`，总耗时约 4.5 s）均全部通过。系统内 `ssdiag 0.9.14` 读回 `VERDICT [ada]: UNLOCKED`、`CANARY intact`、`FEAT_PLM=0xffffffff`、`RECONFIG_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0x0`、`QUADRO=0x03900888 / READOUT_0=0x300`。
- **核数恢复（`ovr-race`）**：`ssdiag --ovr-race --sync-wpr --gpc 1 --select 2783` 首次执行即 `RESULT=RACE-OK`（`drop->lock margin 26.000ms`，`problem=0`），活跃拓扑由 `28/30 TPC (56/60 SM)` 恢复为 `29/30 TPC (58/60 SM)`，`GR_UNIT_TPC sum=29 (MATCH)`；`58/58` 个独立 SM 全部通过已知答案 FP16 MMA / FP32 FMA 与 1024 MiB 显存零错校验。
- **同条件三态 PTX 基准**：在匹配频率（`2760–2790 MHz`，功耗均低于 220 W TDP）下测得：仅 SS 解锁使 4 项限速 Tensor 精度（`fp16_fp32acc`、`bf16_fp32acc`、`tf32_fp32acc`、`fp8_fp32acc`）提升 **`1.95×–1.98×`**；叠加 OVR 58 SM 后提升至 **`2.01×–2.04×`**，未限速对照组（`fp32_simt`、`fp16_fp16acc`）同步提升 **`+3.0%–3.4%`**。
- **本报告新增内容**：首个官方 `v2.3.0-rc7` + `ssdiag 0.9.14` 桌面端 RTX 4070 SUPER 实测（已有 `#406`、`#414`、`#419`、`#426` 均为 `v2.3.0-rc6` + `0.9.13`）；新的华硕子卡/VBIOS/驱动组合（`89741043` / `95.04.69.80.55` / `617.42`，区别于 `#414` 的 `899E1043` / `95.04.69.80.4d` / `581.80`）；精粤 B650I Night Devil 主板样本；ESP 独立启动项冷开机免 U 盘链路验证；以及同机三态六精度 PTX 算力缩放数据。

---

### 工具版本 / Tool version

- 发布版本：**`v2.3.0-rc7`**（无任何本地源码修改）
  - `nv-uefi-unlocker-v2.3.0-rc7.zip` SHA-256：`679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f`
  - `EFI/BOOT/BOOTX64.EFI` SHA-256：`c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`
  - `v67-ad102-four-plm.bin` SHA-256：`4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994`（`fnv1a32=0x88990799`）
- 诊断工具：**`ssdiag-x86_64-windows-0.9.14.exe`**
  - SHA-256：`28173cceedc35a68b2794d0096aad07b82b058e2dc90e999d8de49c0429a7c0c`
- GSP 固件来源：本机 Windows DriverStore `nv_dispi.inf_amd64_feedb8c0271ca811`（`32.0.16.1742` / `617.42`，BADGE 模式免版本钉扎）：
  - `fwimage_ad102.bin`（`26,992,640 B`，SHA-256 `37390aee76d1041e0f7b12e11bec666e2a534694995bc0be792fea4ff7d00d7f`）
  - `fwsignature_ad102.bin`（`4,096 B`，SHA-256 `2c134a0187efcac6d307439287328bc9a3a1cb5a11ee2e6a448e1a6b90f2be1b`）
- AD102 派生资产（全部通过钉扎 SHA-256 校验）：`booter_load_ad102.bin`（`6ee05b20...`）、`gsp_boot_ad102.bin`（`45d6335a...`）、`gsp_boot_desc_ad102.bin`（`83f8f3f1...`）、`scrubber_ad10x.bin`（`1cfc7813...`）。

---

### GPU 与平台 / GPU and platform

<details>
<summary>ssdiag --inventory v0.9.14（已脱敏：移除磁盘/分区 GUID 与卷标）</summary>

```text
===== ssdiag inventory v0.9.14 (read-only; no admin, no driver) =====
OS:      Windows 11 25H2 build 26200.9974
CPU:     AMD Ryzen 7 7700 8-Core Processor               (family 25 model 0x61 stepping 2, 8 cores / 16 threads)
BOARD:   JGINYUE B650I Night Devil (board: JGINYUE B650I Night Devil)
BIOS:    AM5IB018 (07/03/2025)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 64630 MiB physical, 2 SMBIOS slots
RAM SLOT: DIMM 0 32768 MiB @ 4800 MT/s (SK Hynix HMCG88MEBUA081N)
RAM SLOT: DIMM 0 32768 MiB @ 4800 MT/s (SK Hynix HMCG88MEBUA081N)
DISK: #0 ZHITAI TiPlus7100 1TB - 953.8 GiB  GUID=<REDACTED>
PART: disk 0 @ 1 MiB size 200 MiB (no letter) FAT32 free 133 MiB / 196 MiB  part1 GUID=<REDACTED>
PART: disk 0 @ 217 MiB size 249.0 GiB C: NTFS "<REDACTED>" free 15.9 GiB / 249.0 GiB  part3 GUID=<REDACTED>
PART: disk 0 @ 249.2 GiB size 979 MiB (no letter) NTFS free 152 MiB / 978 MiB  part4 GUID=<REDACTED>
PART: disk 0 @ 250.2 GiB size 250.0 GiB D: NTFS "<REDACTED>" free 215.9 GiB / 249.9 GiB  part5 GUID=<REDACTED>
PART: disk 0 @ 500.2 GiB size 250.0 GiB E: NTFS "<REDACTED>" free 210.4 GiB / 249.9 GiB  part6 GUID=<REDACTED>
PART: disk 0 @ 750.2 GiB size 203.6 GiB F: NTFS "<REDACTED>" free 9 MiB / 203.6 GiB  part7 GUID=<REDACTED>
PCI DEV: AMD Audio CoProcessor (1022:15e2)
PCI DEV: AMD Radeon(TM) Graphics (1002:164e)
PCI DEV: AMD SMBus (1022:790b)
PCI DEV: High Definition Audio Controller (1002:1640)
PCI DEV: High Definition Audio Controller (1002:15e3)
PCI DEV: High Definition Audio Controller (10de:22bc)
PCI DEV: Intel(R) Wi-Fi 6 AX200 160MHz (8086:2723)
PCI DEV: NVIDIA GeForce RTX 4070 SUPER (10de:2783)
PCI DEV: PCI Express Downstream Switch Port (1022:43f5)
PCI DEV: PCI Express Root Port (1022:14db)
PCI DEV: PCI Express Root Port (1022:14dd)
PCI DEV: PCI Express Upstream Switch Port (1022:43f4)
PCI DEV: PCI standard ISA bridge (1022:790e)
PCI DEV: PCI standard host CPU bridge (1022:14d8)
PCI DEV: PCI standard host CPU bridge (1022:14da)
PCI DEV: PCI standard host CPU bridge (1022:14e0)
PCI DEV: PCI standard host CPU bridge (1022:14e1)
PCI DEV: PCI standard host CPU bridge (1022:14e2)
PCI DEV: PCI standard host CPU bridge (1022:14e3)
PCI DEV: PCI standard host CPU bridge (1022:14e4)
PCI DEV: PCI standard host CPU bridge (1022:14e5)
PCI DEV: PCI standard host CPU bridge (1022:14e6)
PCI DEV: PCI standard host CPU bridge (1022:14e7)
PCI DEV: PCI 加密/解密控制器 (1022:1649)
PCI DEV: Realtek Gaming 2.5GbE Family Controller (10ec:8125)
PCI DEV: Standard NVM Express Controller (1e49:0071)
PCI DEV: Standard SATA AHCI Controller (1022:43f6)
PCI DEV: USB xHCI Compliant Host Controller (1022:15b6)
PCI DEV: USB xHCI Compliant Host Controller (1022:15b7)
PCI DEV: USB xHCI Compliant Host Controller (1022:15b8)
PCI DEV: USB xHCI Compliant Host Controller (1022:43f7)
GPU 1: NVIDIA GeForce RTX 4070 SUPER
GPU 1 PCI: 10de:2783 SUBSYS 89741043 BDF 01:00.0
GPU 1 family: ad10x (Ada) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 95.04.69.80.55 (nvapi)
GPU 1 driver: 32.0.16.1742 (617.42), dated 9-30-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3; caps=0x00000019
===== end inventory =====
PLATFORM: vulnerable-driver blocklist = ON
PLATFORM: core isolation (HVCI)       = ON
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = OFF
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI fallback decides when SDEV is present)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
USB4: Usb4HostRouter Start = 3 (Manual)
USB4: Usb4DeviceRouter Start = 3 (Manual)
USB4: no USB4 devnodes enumerated
ADVISORY: none of the known pre-flight cautions apply
```

</details>

- **GPU**：华硕 RTX 4070 SUPER 12 GB，`10de:2783`，`SUBSYS 89741043`，BDF `01:00.0`，`PMC_BOOT_0=0x194000a1`（AD104 A1），可用显存 `12282 MiB`，原厂未改卡，VBIOS `95.04.69.80.55`。
- **CPU / 主板 / BIOS / 内存**：AMD Ryzen 7 7700 / 精粤 B650I Night Devil（`AM5IB018`，2025-07-03）/ 64 GiB DDR5（2×32 GiB 海力士 `HMCG88MEBUA081N`，4800 MT/s）。
- **显示连接与多卡**：显示器（`2560×1440`，`edid=yes(384B)`）直连 RTX 4070 SUPER；系统内同时启用了 Ryzen 7 7700 核显（`AMD Radeon(TM) Graphics`，`1002:164e`）。
- **启动方式与安全项**：原生 UEFI（未在 BIOS 菜单单独核对 CSM 开关，但 `NATIVE-GOP` 正常恢复且 `pre-claim VGA subset empty raw=0x300`），Secure Boot OFF，BitLocker OFF，HVCI / 易受攻击驱动程序阻止列表 ON（`SDEV` 表不存在，`pmxdrv` 可正常加载），原生 ReBAR ON（`16384 MiB`，`size_idx 14`）。Windows 快速启动（`HiberbootEnabled`）在 Run 1–4 期间为 `1`，Run 5 起手动关闭为 `0`。

---

### 操作过程 / Procedure

#### 资产准备
1. 使用官方 `v2.3.0-rc7` 在 Windows 下运行 `.\make-usbroot.ps1 -Family ad102 -Out E:\nv-uefi-unlocker\usbroot -NoInstallPrompt -NoMarkerPrompt`（`NVIDIA-kernel-module-source-610.43.03.tar.xz` 校验 SHA-256 `7e118923...`，`gsp_ga10x.bin` / `gsp_tu10x.bin` 来自本机 DriverStore `617.42` BADGE 模式，`scrubber_ad10x.bin` 校验通过），并配合同包内的 `assets-x86_64-linux`（WSL Ubuntu）与 `assets-x86_64-windows.exe` 完成 AD102 派生资产、ELF 签名节导出与 `v67-ad102-four-plm.bin` 生成，所有文件均通过钉扎 SHA-256 校验。

#### 各次运行记录（按启动方式与配置分列）
- **Run 0 — 锁态冷基线**：原生 Windows 启动后只读运行 `ssdiag --inventory` 与 `ssdiag --select 2783`。
- **Run 1 — U 盘经 GRUB2 二次 chainload（`HiberbootEnabled=1`）**：借用现成 MemTest86 FAT32 U 盘的 GRUB2 菜单引导 `BOOTX64.EFI`（`tx.ini` 设 `chain_target = \EFI\Microsoft\Boot\bootmgfw.efi`、`chain_target_disk = <ESP_GUID>`，交互按空格确认，`quadro` 默认开启）。EFI 事务全绿完成，但进入 Windows 时触发 BugCheck `0x1A` 重启回到锁态；随后改为去除 GRUB2 直启 `BOOTX64.EFI`。
- **Run 2 — U 盘直启 `BOOTX64.EFI`（`HiberbootEnabled=1`）**：移除 GRUB2，由固件直接引导 U 盘 `\EFI\BOOT\BOOTX64.EFI`。EFI 全绿（`HANDOFF-OUT` 于 `8.86 s`、`StartImage` 于 `10.1 s`），但因 Windows 开启快速启动，交棒后尝试休眠恢复触发 `0xA0 (0x10e, 0xa)` 并自动重启绕过 U 盘，回到锁态。
- **Run 3 — U 盘直启 → WinRE**：EFI 全绿完成，但挂起的 Windows 更新触发 WinRE 自动回退并重启，回到锁态。
- **Run 4 — U 盘直启 + 干净重启 + OVR-race + 三态基准**：
  1. 先在紧邻的前一次锁态启动下跑完锁态 56 SM 基准（`ptx_tensor_bench.py --tag stock_locked_56sm`）。
  2. 执行干净“重启”进入 U 盘直启 `BOOTX64.EFI`（`quadro` 默认开，`chain_target_disk = <ESP_GUID>`），顺利进 Windows，系统日志零 GPU/WHEA 错误。
  3. 管理员运行 `ssdiag --select 2783` 确认 56 SM 解锁态，跑 `ptx_tensor_bench.py --tag unlocked_56sm`。
  4. 执行 `ssdiag-x86_64-windows-0.9.14.exe --ovr-race --sync-wpr --gpc 1 --select 2783`，一次成功（`RESULT=RACE-OK`）。
  5. 再次运行 `ssdiag --select 2783` 确认 58 SM 拓扑一致，随后在同一启动中跑完 `ptx_tensor_bench.py --tag unlocked_58sm` 与 `verify_58sm.py`。
- **Run 5 — 内部 ESP 常驻免 U 盘重启验证（`HiberbootEnabled=0`）**：
  - 将 7 个校验通过的 `.bin` 资产放入内部 NVMe ESP 根目录、`BOOTX64.EFI` 放入 `\EFI\NVUNLOCK\BOOTX64.EFI`（原厂 `\EFI\Microsoft\Boot\bootmgfw.efi` 不做任何替换；ESP 剩余 `133.6 / 196 MiB`）。
  - 通过 `bcdedit /copy {bootmgr}` 创建独立固件启动项 `NV-UEFI-Unlocker (4070S)` 置于 `{fwbootmgr} displayorder` 首位，保留原 `{bootmgr}` 在第二位。
  - ESP 根目录 `tx.ini`（UTF-8 无 BOM）：
    ```ini
    i_know_what_i_am_doing = 2
    output = quiet
    chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
    chain_target_disk = <ESP_GUID>
    ```
  - 拔掉 U 盘干净重启，全程免干预进桌面。
- **Run 6 — 内部 ESP 常驻完全断电冷开机验证（`HiberbootEnabled=0`）**：
  - 隔夜完全关机断电后冷开机，固件自动运行 `Boot0003`（`NV-UEFI-Unlocker (4070S)`），免干预 `4.49 s` 交棒进 Windows，`ssdiag 0.9.14` 再次复核全绿。

---

### EFI 执行结果 / EFI execution result

Run 1–6 的 EFI 阶段全部绿灯通过，关键读回一致：
- **载荷与选择器**：`payload fnv1a32=0x88990799 matches the pinned image (ad102)`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01100181) READOUT_0 0x823814=0x00000233->0x00000300`；`TX: stock signature restored`。
- **FLR 与 AON 存活**：`PCIe FLR triggered` → `FLR: pci state restored and readback verified (cmd=0x0003)` → `POST-FLR: GFW halted the cores`、`WPR2=0x1ffffe00/0x0`、`POST-FLR selectors: ss0=0x88888888 ss1=0x8`、`POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300`、`POST-FLR: verified (selectors survive AON)`、`CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok`。
- **Native GOP 恢复**：`PciIo RomImage (150528 bytes)` → `EFI image at 0xfc00 len 0x15000` → `verified GOP child (2560x1440) edid=yes(384B)` → `NATIVE-GOP: complete (display path verified)`。
- **POST-GOP 与 HANDOFF-OUT（Run 6 完全冷开机 ESP 日志 `loader-esp-coldboot.log`，707 行）**：
  - `[559ms]` `i_know_what_i_am_doing = 2` 倒计时 → `[2567ms]` 自动继续 → `[4179ms]` `POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)`；
  - `[4181ms]` `POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff`；
  - `[4194ms]` `HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；
  - `[4487ms]` `CHAIN-BOUNDARY: StartImage enter` 交棒 `\EFI\Microsoft\Boot\bootmgfw.efi`（冷开机总计 4.49 s）。

---

### 系统内验证 / In-OS verification

1. **Run 0 — 锁态冷基线（`ssdiag 0.9.14 --select 2783`）**：
   - `VERDICT [ada]: NOT_UNLOCKED`、`CANARY: cleared`；
   - `FEAT_PLM=0xffffff8f`、`SS0=0x11402026`、`SS1=0x3`、`READOUT_1=0x00410080`、`RECONFIG_PLM (0x8200d8)=0xffffff8f`、`QUADRO (0x823808)=0x01100181`、`READOUT_0 (0x823814)=0x00000233`；
   - 拓扑：`GR_UNIT_TPC sum=28`、`STATUS_OPT_TPC_GPC active=28/30 (MATCH)`、`56/60 SM`（`GPC0.TPC0=[OFF]`、`GPC1.TPC0=[REC]`、`0 DEF`）；
   - ReBAR：`[PASS] ReBAR: BAR1 base=0xf800000000 aperture=16384 MiB live_idx=14`。

2. **Run 1–3 — 早期启动配置排障记录**：
   - Run 1（经 GRUB2 二次 chainload）：进 Windows 触发 `0x1A` 重启回锁态；
   - Run 2（快速启动 `HiberbootEnabled=1`）：休眠恢复 `0xA0` 重启回锁态；
   - Run 3（挂起更新进 WinRE）：自动回退重启回锁态。

3. **Run 4（OVR 前）— U 盘直启，56 SM 解锁态**：
   - 正常进桌面，显示 `2560×1440` 正常，驱动 `617.42` 正常（`ErrorCode=0`），零 `nvlddmkm` / WHEA 错误；
   - `ssdiag 0.9.14`：`VERDICT [ada]: UNLOCKED (override values live)`、`CANARY_A/B=0x0164c0de/0x0165cafe -> intact`、`FEAT_PLM=0xffffffff (OPEN)`、`RECONFIG_PLM=0xffffffff (OPEN)`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0x00000000 [full speed]`、`QUADRO 0x823808=0x03900888`、`READOUT_0 0x823814=0x00000300 (QUADRO)`、`28/30 TPC = 56/60 SM`。

4. **Run 4（OVR 后）— `ssdiag --ovr-race --sync-wpr --gpc 1 --select 2783`，58 SM 解锁态**：
   - 首次执行即 `RESULT=RACE-OK`：
     - `T_gsp`（`0x1fa818: 0x08000000 -> 0x08000800`）于 `+444.825ms`
     - `PHASE 2 drop`（`OVR <- 0x0`，`STATUS=0x1`）于 `+534.827ms`（`T_gsp+90.002ms`）
     - `WPR1 LOCK`（`0x1fa818 -> 0x08000880`，`WPR1_LO -> 0x02fc2600`）于 `+560.825ms`（`drop->lock margin 26.000ms`）
     - `PHASE 3 restore`（`OVR <- 0x1`，`STATUS=0x0`）于 `+561.827ms`（`WPR1-lock+1.002ms`）
     - `trigger exit: Some(0)`，PnP `status=0x0180200a problem=0`，RTX 4070 SUPER 与核显均为 `OK / ErrorCode=0`。
   - OVR 后 `ssdiag 0.9.14`：
     - `GR_UNIT_TPC sum=29 (readable 5/5 GPCs)  STATUS_OPT_TPC_GPC active=29/30 (MATCH)`
     - `GPC0: [OFF] + 5 ON (10 SM)`、`GPC1..4: 各 6 ON (12 SM)` → `29/30 TPC = 58/60 SM`，`cuts: 1 fuse/OFF, 0 RECONF, 0 DEF`；
     - `VERDICT [ada]: UNLOCKED`、`CANARY intact`、`QUADRO 0x03900888 / READOUT_0 0x300` 保持完好。
   - 正确性校验（`verify_58sm.py`，同次启动）：
     - CUDA `driver_SM=58`，通过 `%smid` 实测 `observed_distinct_SM=58 (min=0, max=57)`；
     - 已知答案 FP16 MMA + FP32 FMA（`64 blocks/SM × 128 threads × 50,000 rounds`）：`covered_SM=58/58`、`total_mismatches=0`、`elapsed=0.02s`、`PASS=True`；
     - 1024 MiB 显存模式读写往返：`mismatches=0`、`PASS=True`；
     - Windows 事件日志零 `nvlddmkm` / WHEA 错误。

5. **Run 5 & Run 6 — 内部 ESP 免 U 盘重启与完全冷开机（`HiberbootEnabled=0`，56 SM）**：
   - 两次启动（重启 & 断电冷启）均无报错正常进桌面，`ssdiag 0.9.14` 读回 `VERDICT [ada]: UNLOCKED`、`CANARY intact`、`FEAT_PLM=0xffffffff`、`RECONFIG_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0x0`、`QUADRO=0x03900888 / READOUT_0=0x300`、`GR_UNIT_TPC sum=28 (MATCH)`。（这两次启动未执行 OVR-race。）

---

### 原始证据 / Raw evidence

完整脱敏原始日志与 `collect_compat.py` 分诊 JSON 已全部公开托管于 Gist：https://gist.github.com/XiNian-dada/c7552d0d92d6d5d278b7aa0d4a2c6159 （包含 Run 4 与 Run 6 的完整 `loader.log`、四态完整 `ssdiag` dump、`ovr-race.log`、三态 `bench-*.json`，以及 `compat-profile-run4-58sm.json` 与 `compat-profile-run6-esp.json`；已脱敏磁盘/分区 GUID、卷标、芯片 `PDI` 与个人 U 盘名称）。

<details>
<summary>ovr-race 原始完整输出（Run 4，ssdiag 0.9.14 --ovr-race --sync-wpr --gpc 1 --select 2783）</summary>

```text
ovr-race: PCI\VEN_10DE&DEV_2783&SUBSYS_89741043&REV_A1\4&d0bdf66&0&0009 BAR0=f5000000 PMC_BOOT_0=0x194000a1 family=ada mode=ada-reconf RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
  GPC scan: gpc  OPT_DIS    RECONF     CTRL       OVR        STATUS     [OPT_DIS 0x820760+4g (GPC10/11 0x820BA0/A4), RECONF per-GPC map, CTRL 0x820838+4g, OVR 0x820A40+4g, STATUS 0x820C38+4g]
  GPC 0  0x00000001 0x00000000 0x00000000 0x00000000 0x00000001
  GPC 1  0x00000000 0x00000001 0x00000000 0x00000000 0x00000001
  GPC 2  0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  GPC 3  0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  GPC 4  0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  GPC 5  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 6  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 7  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 8  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 9  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC10  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC11  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  plan: GPC1 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x1 -> drop 0x1 / target 0x0 | experimental_opt=false
  device PnP: live (status=0x0180200a problem=0); disabling at stock OVR=0 with pnputil /disable-device ...
Microsoft PnP 工具

正在禁用设备:          PCI\VEN_10DE&DEV_2783&SUBSYS_89741043&REV_A1\4&d0bdf66&0&0009
已成功禁用设备。

  device PnP before trigger: disabled (status=0x01802400 problem=22) - default trigger is pnputil /enable-device
  PHASE 1 arm: GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK
  timing: WPR-SYNC T_gsp+90ms -> drop, WPR1-lock+1ms -> restore (offset 0x1fa818, value 0x08000800, lock_mask 0x80, timeout 15000ms)
  priority: process=HIGH_PRIORITY_CLASS thread=TIME_CRITICAL (Windows quantum/preemption can still interrupt user-mode polling)
  trigger: pnputil /enable-device PCI\VEN_10DE&DEV_2783&SUBSYS_89741043&REV_A1\4&d0bdf66&0&0009
  [+0.000ms] trigger spawned: pnputil /enable-device PCI\VEN_10DE&DEV_2783&SUBSYS_89741043&REV_A1\4&d0bdf66&0&0009
  [+0.000ms] WPR baseline: sync(0x1fa818)=0x08000000 WPR1_LO=0x1ffffe00
  [+444.825ms] WPR sync reg(0x1fa818) 0x08000000 -> 0x08000800
  [+444.825ms] T_gsp DETECTED: sync(0x1fa818)=0x08000800
  [+534.827ms] PHASE 2 drop (T_gsp+90.002ms): GPC1 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK
  [+560.825ms] WPR sync reg(0x1fa818) 0x08000800 -> 0x08000880
  [+560.825ms] WPR1_LO(0x1fa81c) 0x1ffffe00 -> 0x02fc2600
  [+560.825ms] WPR1 LOCK DETECTED: sync(0x1fa818)=0x08000880 (drop->lock margin 26.000ms)
  [+561.827ms] PHASE 3 restore (WPR1-lock+1.002ms): GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
  [+561.838ms] trigger exit: Some(0)
  final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x194000a1 OK
  device PnP after trigger: status=0x0180200a problem=0
ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check Device Manager / nvidia-smi for driver acceptance)
driver service removed (remove-when-done)
```

</details>

<details>
<summary>关键读回摘录（Run 6 ESP 冷开机 loader.log + Run 4 OVR 后 ssdiag + verify_58sm）</summary>

```text
# Run 6 ESP 冷开机 loader-esp-coldboot.log 关键行（完整 707 行见附件）
[    559ms] INFO : loader: CONFIRM: armed mode (i_know_what_i_am_doing, marker or tx.ini) - 2s countdown auto-runs, ANY key aborts
[   2567ms] INFO : loader::tx_prep: CONFIRM: 2s armed countdown elapsed - PROCEED (marker file opted in)
[   4179ms] INFO : loader::tx_booter: POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe) (read-only, after the console rebuild)
[   4181ms] INFO : loader::tx_booter: POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff (gates intact after GOP reconnect)
[   4194ms] INFO : loader::tx: HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xbadf5040 ss0=0xbadf5040 ss1=0xbadf5040 readout=0xbadf5040 | tu10x:unlock=false ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
[   4386ms] INFO : loader::chainload: CHAIN-BOOT: [0] Boot0003: attrs=0x1 desc="fNV-UEFI-Unlocker (4070S)" path= hd(part1,sig2:<REDACTED>) file:"\EFI\NVUNLOCK\BOOTX64.EFI" END
[   4467ms] INFO : loader::chainload: CHAIN: pinned loader found on Handle(0x82a87b98) (vol=hd(part1,sig<REDACTED>)): \EFI\Microsoft\Boot\bootmgfw.efi
[   4487ms] INFO : loader::chainload: CHAIN-BOUNDARY: StartImage enter - control passes to the OS loader

# Run 4 OVR 后 ssdiag-post-ovr-58sm.txt 关键行（完整 675 行见附件）
CANARY_A/B (loader-written)  = 0x0164c0de/0x0165cafe -> intact
QUADRO 0x00823808=0x03900888 [request: smooth=QUADRO(ovr=ON) poly=QUADRO(ovr=ON) twosided=QUADRO(ovr=ON) tfq=ON(ovr=ON) ttu=ON(ovr=ON)]  READOUT_0 0x00823814=0x00000300 [smooth=QUADRO poly=QUADRO twosided=QUADRO tfq=ON ttu=ON] (QUADRO)
GR_UNIT_TPC sum=29 (readable 5/5 GPCs)  STATUS_OPT_TPC_GPC active=29/30 (MATCH)
[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000
0x008200d0=0xffffff8f (closed (stock)) 0x008200d4=0xfffffffc (closed (stock variant)) 0x008200d8=0xffffffff (OPEN) 0x008200dc=0xffffff8f (closed (stock))
  GPC0  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC1  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC2  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC3  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC4  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
cuts: 1 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF
verdict: 29/30 TPC active = 58/60 SM; 1 fuse/OFF, 0 RECONF, 0 DEF (protected)
[PASS] TPC scan: active=29/30 TPC = 58/60 SM (AD104; 5 GPC x 6 TPC x 2 SM)
VERDICT [ada]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff

# Run 4 verify_58sm.py 校验输出
MATH_VERIFY: driver_SM=58 covered_SM=58/58 (min_blocks_per_SM=64, max=64) total_mismatches=0 elapsed=0.02s PASS=True
VRAM_VERIFY: 1024 MiB pattern round-trip mismatches=0 PASS=True
```

</details>

---

### 性能对比 / Performance comparison

- **工具与方法**：零依赖 Python 3.11 + CUDA Driver API（`nvcuda.dll`，驱动 `617.42`）自定义 PTX 8.4（`sm_89`）微基准脚本（`ptx_tensor_bench.py`），在寄存器内展开执行 SIMT FMA（`fp32_simt`）及 `mma.sync` Tensor Core 循环（`fp16_fp16acc`、`fp16_fp32acc`、`bf16_fp32acc`、`tf32_fp32acc`、`fp8_fp32acc`），使用 GPU 端计时并同步以 `nvidia-smi` 采样稳态核心频率与整板功耗（全程远低于 220 W 原厂功耗墙）。
- **与读回对应关系**：
  - `stock_locked_56sm`：采自紧邻 Run 4 之前的一次锁态启动（`driver_SM=56`，`observed_distinct_SM=56`）；
  - `unlocked_56sm` 与 `unlocked_58sm`：均采自 **Run 4 同一次启动** 的 OVR-race 前后（`observed_distinct_SM=56` → `58`，`%smid` `0..57`），与上方 `ssdiag` 读回同次对应。

| 精度 / 内核 | 锁态 56 SM（TFLOPS / MHz / W / %full） | 解锁 56 SM（TFLOPS / MHz / W / %full） | 解锁+OVR 58 SM（TFLOPS / MHz / W / %full） | 倍率（56U / 锁态） | 倍率（58U / 锁态） |
| --- | --- | --- | --- | --- | --- |
| `fp32_simt`（未限速对照） | 34.24 / 2775 / 144.6 W / 86.1% | 34.12 / 2775 / 172.4 W / 85.8% | **35.27** / 2760 / 183.7 W / 86.1% | 0.996× | **1.030×** |
| `fp16_fp16acc`（未限速对照） | 153.40 / 2782 / 142.0 W / 96.1% | 153.88 / 2790 / 137.1 W / 96.2% | **158.51** / 2775 / 147.2 W / 96.2% | 1.003× | **1.033×** |
| `fp16_fp32acc`（原厂半速） | 79.19 / 2775 / 107.7 W / 49.8% | **156.86** / 2790 / 120.1 W / 98.0% | **161.59** / 2775 / 127.3 W / 98.0% | **1.981×** | **2.041×** |
| `bf16_fp32acc`（原厂半速） | 79.17 / 2775 / 88.8 W / 49.7% | **156.79** / 2790 / 119.0 W / 98.0% | **161.56** / 2775 / 125.1 W / 98.0% | **1.980×** | **2.041×** |
| `tf32_fp32acc`（原厂半速） | 39.59 / 2775 / 90.5 W / 49.8% | **78.42** / 2790 / 115.4 W / 98.0% | **80.79** / 2775 / 118.7 W / 98.0% | **1.981×** | **2.041×** |
| `fp8_fp32acc`（原厂半速） | 158.26 / 2775 / 90.4 W / 49.7% | **308.00** / 2790 / 119.4 W / 96.3% | **317.31** / 2775 / 124.4 W / 96.3% | **1.946×** | **2.005×** |

- 56 → 58 SM 切换前后单 SM 每周期吞吐（`FLOP/clk/SM`）完全持平（FP32 `219.6→220.3`、FP16-FP16 `984.9→984.8`、FP16-FP32 `1004.0→1004.0`、FP8-FP32 `1971.3→1971.5`），扣除频率 `-0.5%` 波动（`2790→2775 MHz`）后与理论 SM 比值 `58/56 = 1.0357×` 吻合，证明恢复的 `GPC1.TPC0`（+2 SM）全速参与计算。

---

### 限制条件与相关记录 / Limitations and related reports

- **未验证项（显式标明）**：
  - 58 SM 长时间高负载计算/3D/热稳定性烤机：**未验证**（仅完成短时 `0.02s` 逐 SM 精确算术与 1024 MiB 显存校验）。
  - Quadro 实际图形/OpenGL 框线性能（如 SPECviewperf）：**未验证**（仅验证寄存器 `QUADRO 0x03900888` / `READOUT_0 0x300` 读回）。
  - 同条件 3D / 游戏性能 A/B 对比：**未验证**。
  - S3 睡眠 / S4 休眠后状态存活：**未验证**（Windows 快速启动 `HiberbootEnabled=1` 在 Run 2 中导致休眠恢复 `0xA0`，已关闭）。
  - 上游 PyTorch `bench_v2.py` / `blackwell_clamp_eval.py`：**未验证**（本报告使用自定义 CUDA Driver API PTX 8.4 基准）。
- **适用与必要配置**：
  - 需由 UEFI 固件直接启动 `BOOTX64.EFI`（避免经 GRUB2 二次 chainload）。
  - 需关闭 Windows 快速启动（`HiberbootEnabled=0`）。
  - 本机未配置 `EnableRuntimePowerManagement`（保持 `absent`），在独显直连显示器条件下 `CANARY` 保持 `intact`。
- **相关 Issue**：
  - `#406`、`#414`、`#419`、`#426`（均为桌面端 RTX 4070 SUPER `10de:2783` 在 `v2.3.0-rc6` + `ssdiag 0.9.13` 下的 `56→58 SM` 报告；其中 `#414` 同为华硕卡但 SUBSYS `899E1043` / VBIOS `95.04.69.80.4d` / 驱动 `581.80` / ASRock B450）。
  - `#374`（印证 Ada RECONF 路径走 `ovr-race`，而非 `tx.ini` 的 `tpc_unlock`）。
  - `#486`（4070 SUPER Win11 `ssdiag 0.9.14` 在 Secure Boot ON 下失败；对比本机 `Secure Boot OFF` + `HVCI ON` + `SDEV absent` 下 `pmxdrv` 正常加载）。
