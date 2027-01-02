# Issue #550 body

来源: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/550
报告者: StormAlexZhang

### 工具版本 / Tool version

nv-uefi-unlocker-v2.3.0-rc7.zip sha256:679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f

### 问题组件 / Affected component

GOP 重连或系统交接 / GOP reconnect or OS handoff

### 实际与预期行为 / Actual and expected behavior

预期:使用nv-uefi-unlocker-v2.3.0-rc7.zip 解锁 tpc 和 rebar可以同时解锁并且兼容
实际: 只能解锁tpc，解锁rebar会导致进入系统后黑屏

### 运行环境 / Environment

===== ssdiag inventory v0.9.14 (read-only; no admin, no driver) =====
OS:      Windows 10 21H2 build 19044.7943
CPU:     Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz (family 6 model 0x9e stepping 10, 6 cores / 12 threads)
BOARD:   System manufacturer System Product Name (board: ASUSTeK COMPUTER INC. ROG STRIX Z370-F GAMING)
BIOS:    3004 (07/12/2021)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 32704 MiB physical, 4 SMBIOS slots
RAM SLOT: ChannelA-DIMM2 16384 MiB @ 3600 MT/s (0B92)
RAM SLOT: ChannelB-DIMM2 16384 MiB @ 3600 MT/s (0B92)
DISK: #0 PLEXTOR PX-512M9PeG - 476.9 GiB  GUID=d5f4535b-15d2-4044-9fbb-f92481eb750b
DISK: #1 CT500P2SSD8 - 465.7 GiB  GUID=dfbf6c2e-c6ec-4f5a-820f-01cda68b443a
DISK: #2 PLEXTOR PX-256M8VC - 238.4 GiB  GUID=2c93c13b-a0ea-4152-9d9d-3a86a598928f
DISK: #3 WDC  WDS250G2B0A-00SM50 - 232.8 GiB  GUID=58c7424b-6173-45d2-b4ce-8d19822083b3
DISK: #4 SanDisk SDSSDH3 250G - 232.8 GiB  GUID=375aee90-d2c4-43fb-bd09-dd04fee4c5be
PART: disk 0 @ 0 MiB size 200 MiB (no letter) FAT32 "EFI" free 196 MiB / 196 MiB  part1 GUID=79f2fcc0-f0df-40cf-8564-c54922cf80c1
PART: disk 1 @ 2 MiB size 300 MiB (no letter) FAT32 free 295 MiB / 296 MiB  part1 GUID=04d0ad56-77da-47bf-9e0b-dc9537876336
PART: disk 1 @ 430 MiB size 465.3 GiB E: NTFS "File" free 129.3 GiB / 465.3 GiB  part3 GUID=3282d091-e5a8-4555-becb-da4215dbfe0d
PART: disk 2 @ 318 MiB size 237.1 GiB C: NTFS "系统" free 168.7 GiB / 237.1 GiB  part2 GUID=6894b5c5-8448-4088-b5ce-4a9383edb300
PART: disk 2 @ 237.4 GiB size 1.0 GiB (no letter) FAT32 free 958 MiB / 1021 MiB  part3 GUID=ebf5cce6-9da1-4fcc-a905-f8eb539334b2
PART: disk 3 @ 2 MiB size 300 MiB (no letter) FAT32 free 299 MiB / 299 MiB  part1 GUID=2e40807c-305f-40b0-919e-7013b6d28f1b
PART: disk 3 @ 318 MiB size 232.5 GiB D: NTFS free 103.2 GiB / 232.5 GiB  part3 GUID=85406c7b-4d59-4f95-87ca-78c0fd525c56
PCI DEV: High Definition Audio 控制器 (10de:10f8)
PCI DEV: High Definition Audio 控制器 (8086:a2f0)
PCI DEV: Intel(R) 300 Series Chipset Family LPC Controller (Z370) - A2C9 (8086:a2c9)
PCI DEV: Intel(R) 300 Series Chipset Family SATA AHCI Controller (8086:a282)
PCI DEV: Intel(R) Ethernet Connection (2) I219-V (8086:15b8)
PCI DEV: Intel(R) Host Bridge/DRAM Registers - 3EC2 (8086:3ec2)
PCI DEV: Intel(R) Management Engine Interface #1 (8086:a2ba)
PCI DEV: Intel(R) PCI Express Root Port #1 - A290 (8086:a290)
PCI DEV: Intel(R) PCI Express Root Port #17 - A2E7 (8086:a2e7)
PCI DEV: Intel(R) PCI Express Root Port #5 - A294 (8086:a294)
PCI DEV: Intel(R) PCI Express Root Port #8 - A297 (8086:a297)
PCI DEV: Intel(R) PCI Express Root Port #9 - A298 (8086:a298)
PCI DEV: Intel(R) PCIe Controller (x16) - 1901 (8086:1901)
PCI DEV: Intel(R) PMC - A2A1 (8086:a2a1)
PCI DEV: Intel(R) SMBUS - A2A3 (8086:a2a3)
PCI DEV: Intel(R) Wi-Fi 6E AX210 160MHz (8086:2725)
PCI DEV: NVIDIA GeForce RTX 2070 SUPER (10de:1e84)
PCI DEV: NVIDIA USB Type-C Port Policy Controller (10de:1ad9)
PCI DEV: 标准 NVM Express 控制器 (14a4:23f1)
PCI DEV: 标准 NVM Express 控制器 (c0a9:540a)
PCI DEV: 符合 USB xHCI 的主机控制器 (10de:1ad8)
PCI DEV: 符合 USB xHCI 的主机控制器 (1b21:2142)
PCI DEV: 符合 USB xHCI 的主机控制器 (8086:a2af)
GPU 1: NVIDIA GeForce RTX 2070 SUPER
GPU 1 PCI: 10de:1e84 SUBSYS 87081043 BDF 01:00.0
GPU 1 family: tu10x (Turing) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 90.04.76.00.c4 (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware = 1 (GSP firmware mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3; caps=0x00000089
===== end inventory =====
PLATFORM: vulnerable-driver blocklist = OFF
PLATFORM: core isolation (HVCI)       = OFF
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = OFF
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI fallback decides when SDEV is present)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
NOTE: a signed kernel driver is installed for the duration of the probe; SCM logs
      a driver install (event 7045) and managed/EDR machines may alert on it.
USB4: neither Usb4HostRouter nor Usb4DeviceRouter is installed here
ADVISORY: none of the known pre-flight cautions apply
inventory complete - read-only, nothing was loaded or written
posting this block? review it and redact anything you consider personal first

### 复现步骤 / Reproduction steps

使用参数:
```
# \tx.ini - consolidated stick config (docs/tx-ini.md; marker files stay valid for arms not set here)
# NV-UEFI-Unlocker tx.ini — RTX 2070 Super (TU104)
# 组合路径：ReBAR + TX 核心解锁，reconnect 关闭

i_know_what_i_am_doing = 5

tpc_unlock = all-off

# ReBAR：auto 会为 8GB 的 2070 Super 自动选择 13/7 (8GB/8GB)
rebar = auto
rebar_realloc = best-effort

# 关键修正：布尔臂单独一行 = 开启
rebar_then_tx

# 关闭 reconnect，组合路径下走“暗交棒”
reconnect = off

output = normal
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
```

步骤: 使用此参数直接启动就会黑屏

### 原始日志与证据 / Raw logs and evidence

[loader.log](https://github.com/user-attachments/files/37071303/loader.log)

### 系统侧诊断 / In-OS diagnostics

GPU信息:

[GPU_info.txt](https://github.com/user-attachments/files/37071336/GPU_info.txt)
这个是因为开rebar黑屏，所以就正常启动后的检测报告，并非解锁的

### 已尝试措施与相关记录 / Attempts and related reports

_No response_
