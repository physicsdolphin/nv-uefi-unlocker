### 工具版本 / Tool version

v2.3.0-rc8（预发布版；loader build Sat 2027-01-02 03:40:38 +08:00；`make-usbroot.ps1 -Family tu11x` 生成的 tu11x 资产；无本地修改） - loader：v2.3.0-rc8；`tx.ini` 仅 `tpc_unlock = all-off`（保留 30 秒/Enter 手动确认；未 armed；未写 ESP/NVRAM） - ssdiag 0.9.16（x86_64-windows；运行时临时暂停 ACE-BOOT 后完成，详见系统内验证） - 驱动：NVIDIA 610.88（32.0.16.1088）；`EnableGpuFirmware = 1`（GSP Firmware 610.57.01）

### GPU 与平台 / GPU and platform

GPU：铭瑄 MAXSUN NVIDIA GeForce GTX 1660 SUPER（`10de:21c4`，SUBSYS 21C410DE，BDF 0b:00.0）；显存 6 GiB；VBIOS `90.16.42.00.c6`；未改卡
平台：ASUS CROSSHAIR VI HERO（X370），BIOS 8002 (03/09/2021)；AMD Ryzen 5 3600（6C/12T）；32 GiB DDR4-3200
OS / 驱动：Windows 11 26H2 build 26300.10251；NVIDIA 610.88（32.0.16.1088，2026-07-22）；GSP 模式（`EnableGpuFirmware = 1`，GSP 610.57.01）
显示：单卡桌面直连（无混合输出/iGPU、无多卡/eGPU）；loader 探测到带 384B EDID 的 2560x1440 显示目标
启动：UEFI + CSM 存在（`EFI_LEGACY_BIOS_PROTOCOL installed`）；Secure Boot OFF；VBS/Secure Launch 未启用；ReBAR 未开启（BAR1 256 MiB，cap 仅支持 256M/128M/64M；ssdiag `can_rebar=no`）
RTD3：`EnableRuntimePowerManagement = absent`（驱动默认允许 runtime D3）

```
（ssdiag --inventory v0.9.16；磁盘/分区 GUID 与 MBR-SIG 已脱敏）
===== ssdiag inventory v0.9.16 (read-only; no admin, no driver) =====
OS:      Windows 11 26H2 build 26300.10251
CPU:     AMD Ryzen 5 3600 6-Core Processor               (family 23 model 0x71 stepping 0, 6 cores / 12 threads)
BOARD:   System manufacturer System Product Name (board: ASUSTeK COMPUTER INC. CROSSHAIR VI HERO)
BIOS:    8002 (03/09/2021)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 32695 MiB physical, 4 SMBIOS slots
RAM SLOT: DIMM_A1 8192 MiB @ 3200 MT/s (Gloway YPT4U3000E16081C)
RAM SLOT: DIMM_A2 8192 MiB @ 3200 MT/s (Gloway TAC4U3600E18082C)
RAM SLOT: DIMM_B1 8192 MiB @ 3200 MT/s (Gloway YPT4U3000E16081C)
RAM SLOT: DIMM_B2 8192 MiB @ 3200 MT/s (Gloway TAC4U3600E18082C)
DISK: #0 faspeed K3-120G - 111.7 GiB  MBR-SIG=<redacted>
DISK: #1 KIOXIA-EXCERIA G2 SSD - 931.5 GiB  GUID=<redacted>
DISK: #2 NORELSYS 1081CS0 USB Device - 59.6 GiB  MBR-SIG=<redacted>
DISK: #3 NORELSYS 1081CS1 USB Device - size unknown  MBR-SIG=<redacted>
PART: disk 0 @ 2 MiB size 111.7 GiB D: NTFS 软件 free 85.4 GiB / 111.7 GiB  part1
PART: disk 1 @ 1 MiB size 300 MiB (no letter) FAT32 free 264 MiB / 299 MiB  part1 GUID=<redacted>
PART: disk 1 @ 317 MiB size 930.1 GiB C: NTFS 系统 free 200.1 GiB / 930.1 GiB  part3 GUID=<redacted>
PART: disk 1 @ 930.4 GiB size 1.0 GiB (no letter) NTFS free 114 MiB / 1.0 GiB  part4 GUID=<redacted>
PART: disk 2 @ 1 MiB size 30.0 GiB F: FAT32 NVUU free 29.9 GiB / 29.9 GiB  part1
PCI DEV: AMD PCI (1022:1485)
PCI DEV: AMD PCI (1022:148a)
PCI DEV: AMD PSP 11.0 Device (1022:1486)
PCI DEV: AMD SMBus (1022:790b)
PCI DEV: High Definition Audio 控制器 (1022:1487)
PCI DEV: High Definition Audio 控制器 (10de:1aeb)
PCI DEV: Intel(R) I211 Gigabit Network Connection (8086:1539)
PCI DEV: NVIDIA GeForce GTX 1660 SUPER (10de:21c4)
PCI DEV: NVIDIA USB Type-C Port Policy Controller (10de:1aed)
PCI DEV: PCI 到 PCI 桥 (1022:1483)
PCI DEV: PCI 到 PCI 桥 (1022:1484)
PCI DEV: PCI 到 PCI 桥 (1022:43b0)
PCI DEV: PCI 到 PCI 桥 (1022:43b4)
PCI DEV: PCI 标准 ISA 桥 (1022:790e)
PCI DEV: PCI 标准主机 CPU 桥 (1022:1440)
PCI DEV: PCI 标准主机 CPU 桥 (1022:1441)
PCI DEV: PCI 标准主机 CPU 桥 (1022:1442)
PCI DEV: PCI 标准主机 CPU 桥 (1022:1443)
PCI DEV: PCI 标准主机 CPU 桥 (1022:1444)
PCI DEV: PCI 标准主机 CPU 桥 (1022:1445)
PCI DEV: PCI 标准主机 CPU 桥 (1022:1446)
PCI DEV: PCI 标准主机 CPU 桥 (1022:1447)
PCI DEV: PCI 标准主机 CPU 桥 (1022:1480)
PCI DEV: PCI 标准主机 CPU 桥 (1022:1482)
PCI DEV: 标准 NVM Express 控制器 (1e0f:0009)
PCI DEV: 标准 SATA AHCI 控制器 (1022:43b5)
PCI DEV: 标准 SATA AHCI 控制器 (1022:7901)
PCI DEV: 符合 USB xHCI 的主机控制器 (1022:149c)
PCI DEV: 符合 USB xHCI 的主机控制器 (1022:43b9)
PCI DEV: 符合 USB xHCI 的主机控制器 (10de:1aec)
PCI DEV: 符合 USB xHCI 的主机控制器 (1b21:1343)
GPU 1: NVIDIA GeForce GTX 1660 SUPER
GPU 1 PCI: 10de:21c4 SUBSYS 21C410DE BDF 0b:00.0
GPU 1 family: tu11x (Turing TU116/117) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 90.16.42.00.c6 (nvapi)
GPU 1 driver: 32.0.16.1088 (610.88), dated 7-22-2026; EnableGpuFirmware = 1 (GSP firmware mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed)
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3; caps=0x00000089
===== end inventory =====
```

### 操作过程 / Procedure

1. 本地生成 v2.3.0-rc8 的 tu11x 资产（`make-usbroot.ps1 -Family tu11x`，正常部署，未 armed）；清空 U 盘后建 30GB FAT32 活动主分区（卷标 NVUU），复制到 U 盘后 SHA-256 全部匹配；`nvuu-stick.json`：`families=["tu11x"]`，`markers=["tx.ini"]`，无 armed marker；`EFI\BOOT\BOOTX64.EFI` 存在。
2. `tx.ini` 仅写：`tpc_unlock = all-off`；保留 30 秒/Enter 手动确认，未设 `i_know_what_i_am_doing`。
3. 先开启 GSP：管理员运行 `enable-turing-unlock.ps1` 写入 `EnableGpuFirmware = 1` 并重启；`nvidia-smi -q` 显示 GSP Firmware Version 610.57.01，`ssdiag --inventory` 显示 `EnableGpuFirmware = 1 (GSP firmware mode)`。
4. 再次重启，按 F8 选 U 盘启动项 `UEFI: NORELSYS1081CS0, Partition 1`（固件 Boot0002）；loader 日志 `INI: \tx.ini present and honored`、`CONFIRM: no armed marker - Space/Enter/30s confirm semantics`，6316ms 按 Enter。
5. loader 完成后自动链回 `\EFI\MICROSOFT\BOOT\BOOTMGFW.EFI`（Boot0000）进入 Windows；同一次启动会话内完成，无重试。

备注：首次重启时 F8 菜单未出现 U 盘项，改插主板后置 USB 2.0 接口后出现。

### EFI 执行结果 / EFI execution result

- 目标 `10de:21c4 @ 0000:0b:00.0`，family `tu11x`；`TX-TU11X: standard unlock flow`（four-gate golden → volatile fuse-shadow Gen3 host stage → stock signature restore → clean post-Gen3 FLR → post-FLR read-back）。
- 四门金标：`v67-tu11x-four-plm.bin` 64000 B，`fnv1a32=0xe85c5bef`；`POST-BOOT: TU11X-GEN3 four gates DEBUGCTRL_PLM=0xffffffff FLOORSWEEP_PLM=0xffffffff XVE_B_PLM=0xffffffff XP3G_PLM0=0xffffffff`；`TU11X-GEN3: SUCCESS - volatile PCIe Gen3 x16 capability active, four PLM gates open`；`RESULT Ok(()) LCAP=0x01453d03 LCAP2=0x0000000e VSEC=0x00001801 XP0=0x00000000`。
- TPC-EDIT：正常进入并解析 `auto=all-off`，但 `changed=false`（`resolved_unlock=[0x0,0x0,0x0,0x0,0x0,0x0,0x0]`）。TU116 `3 GPC x 4 TPC = 12 TPC / 24 SM`；`STATUS before=[0x32,0x30,0x30,0,0,0,0]`、`OPT before=[0x2,0,0,0,0,0,0]`、`DEFECTIVE before=[0x2,0,0,0,0,0,0]`、`DISABLE_CP before=[0x2,0,0,0,0,0,0]`；GPC0.TPC0 为熔丝标记的 `[DEF]`，all-off 保护缺陷位。`active_tpcs=11->11 active_sms=22->22`；`TPC-EDIT: RESULT OK`。
- clean post-Gen3 FLR：`POST-FLR: verified (clean FLR + TU11X-GEN3 fuse shadows active, Gen3 capability present; four PLM gates kept open)`；`POST-FLR: PMCSR=0x0008 state=D0`。
- Canary：`CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok`；GOP 重建后 `POST-GOP: TU11X-GEN3 unlock intact after the console rebuild`，`CANARY=intact(0x0164c0de/0x0165cafe)`。
- 链载：`CHAIN-BOOT: firmware's first Windows target = [0] Boot0000` → `LoadImage ok` → `StartImage enter` 进入 Windows。
- ReBAR：`ACPI-WIDEN: AUTO skipped - no selected NVIDIA GPU has an active ReBAR pair/auto arm - zero writes`。

### 系统内验证 / In-OS verification

- 正常进入 Windows 11 26H2；显示正常，无黑屏/Code 43；驱动 610.88 正常加载（GSP 开启）。
- `ssdiag 0.9.16`（管理员，同一次启动会话内）：
  - 首次运行失败：`StartService failed for SSDIAG_TS: win32 31 (ERROR_GEN_FAILURE)`。排查为腾讯 ACE 反作弊内核驱动 `ACE-BOOT`（`C:\Program Files\AntiCheatExpert\ACE-BOOT.sys`，SYSTEM_START，RUNNING）拦截临时探针驱动；按 FAQ / `docs/ssdiag-platform-gates.md` #388 说明，临时 `sc stop ACE-BOOT` 后重跑成功，随后立即 `sc start ACE-BOOT` 恢复 RUNNING（未卸载、未改 ACE 文件）。
  - 判定：`VERDICT [turing]: UNLOCKED (TU11x fuse-shadow state live; FEAT SS0/SS1 are not the carrier; effective SM rate needs a benchmark)`；`CANARY: intact + TU11x fuse-shadow state live - no reset since handoff`；`CANARY_A/B (loader-written) = 0x0164c0de/0x0165cafe -> intact`。
  - 关键读回：`[PASS] TU11x fuse-shadow: EN_SW_OVERRIDE=0x00000001 GEN3_SPEED_DISABLE=0x00000000 BOOT_GEN23_DIS=0x00000000 BOOT_GEN3_DIS=0x00000000 SM_SPEED_SELECT_OR=0x00000000 PRIV_SEC_EN=0x00000001 GSP_DEBUG_DIS=0x00000001 FUSE_WDATA=0x00000000`；`[PASS] TU11x Gen3 policy: XP3G_OVR0=0x00000001 PRIV_MISC_1=0x20b48d00 LNKCAP=0x01453d03 LNKCAP2=0x0000000e`；`[PASS] TPC reverse shadow: active_tpcs=11 active_sms=22`。
  - 拓扑：GPC0 `[ON][DEF][ON][ON]` = 3 TPC/6 SM，GPC1 4/8，GPC2 4/8；`total: 11/12 TPC active = 22/24 SM`，`cuts: 0 fuse/OFF, 0 RECONF, 1 protected defect DEF`；GPC0 `STATUS=0x32 OPT=0x2 DEFECTIVE=0x2 DISABLE_CP=0x2`；`TOPO CHECK` 一致。
  - `[FAIL] ReBAR: BAR1 base=0xe0000000 aperture=256 MiB live_idx=8`（平台/卡上限，非解锁故障）。
  - 平台：`Secure Boot = OFF`、`HVCI runtime = clear`、`blocklist = ON`、`VBS unverified (registry absent)`、`RTD3 policy = absent (driver default: runtime D3 allowed)`；`PLATFORM-REBAR can_rebar=no`。
  - 完整输出见附件 `ssdiag-0.9.16-unlocked-20270102-1415.txt`。

### 原始证据 / Raw evidence

完整原始证据以附件形式上传（仅对磁盘/分区的唯一标识做了脱敏，其余原样；附件 markdown 链接会插入在本段下方）：
- `loader-20270102-141110.log`：完整 loader.log（`sigN` 硬盘分区签名替换为 `<redacted>`）
- `ssdiag-0.9.16-unlocked-20270102-1415.txt`：完整 ssdiag 0.9.16 输出（GUID / MBR-SIG 替换为 `<redacted>`）
- `compat-profile.json`：`python tools/collect_compat.py --log loader.log --log ssdiag.txt --note "..." --redact-local --out compat-profile.json` 生成

附件：

[loader-20270102-141110.log](https://github.com/user-attachments/files/37095434/loader-20270102-141110.log)
[ssdiag-0.9.16-unlocked-20270102-1415.txt](https://github.com/user-attachments/files/37095432/ssdiag-0.9.16-unlocked-20270102-1415.txt)
[compat-profile.json](https://github.com/user-attachments/files/37095433/compat-profile.json)

### 性能对比 / Performance comparison

未测基准/游戏性能（无前后数据）。
预期无实际提升：`tpc_unlock = all-off` 因 GPC0.TPC0 为熔丝 `[DEF]` 保护了缺陷位，`active_tpcs=11->11`、`active_sms=22->22`，活跃计算单元仍是 22/24 SM；TU116 标准路线仅解锁熔丝影子/Gen3 策略，不改变 SM 数量。
（ssdiag 提示 `effective SM rate needs a benchmark`；未强开缺陷 TPC，未使用 `all-off-def` / 显式 `GPC0.TPC0`。）

### 限制条件与相关记录 / Limitations and related reports

- 本报告补充的数据点：一张 GPC0.TPC0 为熔丝 `[DEF]` 的 GTX 1660 SUPER（10de:21c4），在 v2.3.0-rc8 标准 TU11x + `tpc_unlock = all-off` 下 EFI 与系统内验证均通过（VERDICT UNLOCKED），但 all-off 按设计保护缺陷位，SM 保持 22/24。与 #636、#497、#490 中健康 OFF 的 GTX 1660 SUPER 获得 +1 TPC（+2 SM，约 6–7%）不同；未尝试高风险强开缺陷 TPC。
- 同时记录：CSM present、Secure Boot OFF、GSP 开启（610.57.01）下成功；GTX 1660 SUPER GSP 开启在 610.88 未复现 #280 的 Code 43（驱动版本不同）。
- `ssdiag 0.9.16` 被运行中的腾讯 `ACE-BOOT` 内核驱动拦截（win32 31），按 `docs/ssdiag-platform-gates.md` / FAQ #388 临时停止后成功，结束后已恢复；使用支持 TU11x 标准路线的 ssdiag 0.9.16，未使用旧版 0.8.24。
- 未验证：未测性能；未测重启/关机/S3/S4/RTD3 后的掉锁或重放；仅完成一次解锁启动会话，未做第二次启动。
- 相关记录：#636（Gigabyte GTX 1660 SUPER 成功解锁）、#497（技嘉 GTX 1660 SUPER 解锁 +1 TPC）、#490（GTX 1660 Super Win11 26H2 解锁 6%）、#280（GTX 1660 SUPER TU11x + GSP 621.14 Code 43；本机 610.88 正常）。