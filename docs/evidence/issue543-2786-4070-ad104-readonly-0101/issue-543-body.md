### 工具版本 / Tool version

ssdiag v0.8.24 (from main branch / v2.3.0-rc7)

### GPU 与平台 / GPU and platform

GPU model, PCI ID, VRAM, mods: NVIDIA GeForce RTX 4070 (AD104), 10de:2786 (SUBSYS 180010DE), 12 GB GDDR6X, stock (unmodified)
VBIOS: 95.04.3e.c0.57
CPU, board or system model, BIOS: AMD Ryzen 7 7700, ASUS ROG STRIX X670E-F GAMING WIFI, BIOS 3603
OS, driver version: Windows 11 26H2 (Build 26300.10253), NVIDIA Driver 621.47 (32.0.16.2147, Legacy mode)
Display connections, hybrid graphics, multi-GPU or eGPU: Single GPU, desktop
Boot entry method, Secure Boot, CSM, ReBAR: Read-only Windows run (no UEFI boot attempted yet), Secure Boot OFF, ReBAR ON (16 GiB BAR1)


### 操作过程 / Procedure

Read-only diagnostic run only under Windows 11 (Administrator PowerShell):
`.\ssdiag-x86_64-windows-0.8.24.exe`

No UEFI boot disk created or executed yet, since `ssdiag` reported `write path out of scope` for AD104.


### EFI 执行结果 / EFI execution result

Not verified (no UEFI boot attempted yet).


### 系统内验证 / In-OS verification

Not verified (no unlock attempted yet).

Read-only `ssdiag v0.8.24` summary on stock Windows 11 boot:
- **GPU:** NVIDIA GeForce RTX 4070 (`10de:2786`, AD104, IN-SCOPE)
- **TPC status:** 7 TPCs fused off (6 in GPC0 + 1 in GPC1), all `OPT_*_DEFECTIVE` registers report `0x00000000` (no defect bits set)
- **L2 Cache:** 6 active LTCs with 3/4 slices enabled each (`L2_DEF_FBP` all zeros)
- **Verdict:** `override candidates (write path out of scope)` / `APP08_WRITE_GATE = CLOSED` / `VERDICT [ada]: NOT_UNLOCKED`


### 原始证据 / Raw evidence

No `loader.log` available (read-only Windows diagnostic run only). Full `ssdiag v0.8.24` output attached below:

<details>
<summary>Full ssdiag v0.8.24 output (RTX 4070 / AD104)</summary>

===== ssdiag inventory v0.8.24 (read-only; no admin, no driver) =====
OS:      Windows 11 26H2 build 26300.10253
CPU:     AMD Ryzen 7 7700 8-Core Processor               (family 25 model 0x61 stepping 2, 8 cores / 16 threads)
BOARD:   ASUS System Product Name (board: ASUSTeK COMPUTER INC. ROG STRIX X670E-F GAMING WIFI)
BIOS:    3603 (03/09/2026)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 65186 MiB physical, 4 SMBIOS slots
RAM SLOT: DIMM 1 32768 MiB @ 6200 MT/s (Kingston KF560C36-32)
RAM SLOT: DIMM 1 32768 MiB @ 6200 MT/s (Kingston KF560C36-32)
RAM NOTE: SMBIOS slots total 2 MiB but OS reports 65186 MiB - firmware under-reports slot capacity; trust the OS total
DISK: #0 WDC WD80EFAX-68LHPN0 - 7452.0 GiB
DISK: #1 SanDisk SSD PLUS 240GB - 223.5 GiB
DISK: #2 Lexar SSD NM790 4TB - 3815.4 GiB
PART: disk 0 @ 16 MiB size 7452.0 GiB F: NTFS "Games & CD" free 3480.8 GiB / 7452.0 GiB
PART: disk 1 @ 1 MiB size 223.5 GiB D: NTFS "Treiber" free 37.2 GiB / 223.5 GiB
PART: disk 2 @ 1 MiB size 100 MiB (no letter) FAT32 free 61 MiB / 96 MiB
PART: disk 2 @ 117 MiB size 974.8 GiB C: NTFS "System" free 788.5 GiB / 974.8 GiB
PART: disk 2 @ 974.9 GiB size 1012 MiB (no letter) NTFS free 114 MiB / 1011 MiB
PART: disk 2 @ 975.9 GiB size 2839.5 GiB E: NTFS "Games" free 604.0 GiB / 2839.5 GiB
PCI DEV: AMD PCI (1022:14de)
PCI DEV: AMD PSP 11.0 Device (1022:1649)
PCI DEV: AMD SMBus (1022:790b)
PCI DEV: Downstream-Switchport f├╝r PCI-Express (1022:43f5)
PCI DEV: High Definition Audio-Controller (10de:22bc)
PCI DEV: Intel(R) Ethernet Controller (3) I225-V (8086:15f3)
PCI DEV: MediaTek Wi-Fi 6E MT7922 (RZ616) 160MHz Wireless LAN Card (14c3:0616)
PCI DEV: NVIDIA GeForce RTX 4070 (10de:2786)
PCI DEV: PCI Express-Stammport (1022:14db)
PCI DEV: PCI Express-Stammport (1022:14dd)
PCI DEV: PCI Standard-Host-CPU-Br├╝cke (1022:14d8)
PCI DEV: PCI Standard-Host-CPU-Br├╝cke (1022:14da)
PCI DEV: PCI Standard-Host-CPU-Br├╝cke (1022:14e0)
PCI DEV: PCI Standard-Host-CPU-Br├╝cke (1022:14e1)
PCI DEV: PCI Standard-Host-CPU-Br├╝cke (1022:14e2)
PCI DEV: PCI Standard-Host-CPU-Br├╝cke (1022:14e3)
PCI DEV: PCI Standard-Host-CPU-Br├╝cke (1022:14e4)
PCI DEV: PCI Standard-Host-CPU-Br├╝cke (1022:14e5)
PCI DEV: PCI Standard-Host-CPU-Br├╝cke (1022:14e6)
PCI DEV: PCI Standard-Host-CPU-Br├╝cke (1022:14e7)
PCI DEV: PCI Standard-ISA-Br├╝cke (1022:790e)
PCI DEV: Standardm├ñ├ƒiger NVM Express-Controller (1d97:1602)
PCI DEV: Standardm├ñ├ƒiger SATA AHCI- Controller (1022:43f6)
PCI DEV: USB-xHCI-kompatibler Hostcontroller (1022:15b6)
PCI DEV: USB-xHCI-kompatibler Hostcontroller (1022:15b7)
PCI DEV: USB-xHCI-kompatibler Hostcontroller (1022:15b8)
PCI DEV: USB-xHCI-kompatibler Hostcontroller (1022:43f7)
PCI DEV: Upstream-Switchport f├╝r PCI-Express (1022:43f4)
GPU 1: NVIDIA GeForce RTX 4070
GPU 1 PCI: 10de:2786 SUBSYS 180010DE BDF 01:00.0
GPU 1 family: ad10x (Ada) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 95.04.3e.c0.57 (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1
===== end inventory =====
PLATFORM: vulnerable-driver blocklist = ON
PLATFORM: core isolation (HVCI)       = OFF
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = OFF
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI may still say 2; fail-closed below)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
PLATFORM: blocklist/HVCI gate is ON, but that alone refuses nothing here.
  The pinned pmxdrv hash is NOT on the current Microsoft blocklist (checked
  2026-11 against the OS-delivered and downloadable policies); it loads or
  fails on the signature gate above, not on this one.
NOTE: a signed kernel driver is installed for the duration of the probe; SCM logs
      a driver install (event 7045) and managed/EDR machines may alert on it.
USB4: Usb4HostRouter Start = 3 (Manual)
USB4: Usb4DeviceRouter Start = 3 (Manual)
USB4: no USB4 devnodes enumerated
USB4: device-router driver ENABLED - the takeover will reset the tunnel at bind; a cleared canary is expected
ADVISORY: none of the known pre-flight cautions apply
transport: pmxdrv
1 NVIDIA GPU function(s) discovered
===== GPU 1/1: PCI\VEN_10DE&DEV_2786&SUBSYS_180010DE&REV_A1\4&1babdf5b&0&0009 =====
ranges:
  de000000-deffffff (16 MiB)
  f800000000-fbffffffff (16384 MiB)
  fc00000000-fc01ffffff (32 MiB)
config-space ReBAR (bus 1 dev 0 fn 0): cap @0x0bb0 - 3 resizable BAR(s)
  BAR0 supported [16M] current 16 MiB (size_idx 4)
  BAR1 supported [16G/8G/4G/2G/1G/512M/256M/128M/64M] current 16384 MiB (size_idx 14)
  BAR3 supported [32M] current 32 MiB (size_idx 5)
config-space link caps (bus 1 dev 0 fn 0): LnkCap max Gen4 x16 | LnkSta Gen4 x16 | LnkCap2 [Gen1,Gen2,Gen3,Gen4] | LnkCtl2 TLS Gen4
XVE-RESET (config 0x700): = 0x00000ffe bit17=0 (hot/fundamental reset decoupled (bench sample; read-only witness))
POWER: card PMCSR = D0 (0x0008)
POWER: root port 00:01.1 VEN_1022&DEV_14DB PMCSR = D0 (0x0000) -> rail intact (only D3cold of the port runs _OFF)
POWER: RTD3 policy = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1 - EnableRuntimePowerManagement on the adapter driver key
BAR0: de000000
--- core/debug block ---
  PMC_BOOT_0             0x00000000= 0x194000a1
  PSTRAPS_SET0           0x00101000= 0x00400080
  PSTRAPS_SET1           0x0010100c= 0x02013000
  FB_SIZE_MIB            0x001183a4= 0x00002ffa
  GFW_PLM                0x00118128= 0x00008b8f
  GFW_SCRATCH            0x00118234= 0x000003ff
  BSI_SCRATCH15          0x001180fc= 0x621011b9
  VGA_WORKSPACE          0x00625f04= 0x00000001
  WPR2_LO                0x001fa824= 0x1ffffe00
  WPR2_HI                0x001fa828= 0x00000000
  MMU_PLM                0x001fa7c8= 0x0045cb8f
  MMU_LOCK_LO            0x001fa82c= 0x1ffffff0
  MMU_LOCK_HI            0x001fa830= 0x00000000
  GSP_CPUCTL             0x00110100= 0x00000020
  GSP_EXCI               0x001100d0= 0x00009f11
  SEC2_CPUCTL            0x00840100= 0x00000020
  SEC2_MBOX0             0x00840040= 0x00000000
  SEC2_MBOX1             0x00840044= 0x00000000
  SEC2_EXCI              0x008400d0= 0x00008b11
  FUSE_VER_DECODE        0x008241c0= 0x00000001
CANARY_A/B (loader-written)  = 0x00000000/0x00000000 -> cleared
  PSTRAPS: BAR1 index 0 = 64MiB   BAR0 = 16MiB   BAR3 = 2xBAR0   override_en = 0   LTC/FBP(PTOP 0x22450) = 2
  PTOP topology (0x22430/34/38/3c) GPC=5 TPC/GPC=6 FBP=3 FBPA=3
  PDI (0x820344/48)      = 0x09f89950/0x9aeda6ec -> 0x9aeda6ec09f89950
  FUSEPS18_CTRL          0x0011802c= 0x00000010
--- FEAT cluster (all mapped families, cross-visibility) ---
  turing 0x4096xx      PLM       0x00409650= 0xbadf5040 (closed (non-standard))
  turing 0x4096xx      SS0       0x00409664= 0xbadf5040 [. r4 . r5 ?7* ?5* 1/4* 1/8*]
  turing 0x4096xx      READOUT   0x00409668= 0xbadf5040 [PRIV_VIOLATION]
  turing 0x4096xx      SS1       0x0040966c= 0xbadf5040 [.]
  0x823xxx amp/ada/gb  PLM       0x00823804= 0xffffff8f (closed (stock))
  0x823xxx amp/ada/gb  SS0       0x0082381c= 0x62402006 [r6 . . r2 . r4 r2 r6]
  0x823xxx amp/ada/gb  SS1       0x00823820= 0x00000000 [.]
  0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00410080
--- family-specific lines (safe reads; badf on the wrong die is expected) ---
  ada 4-write     WPR_PLM                0x001fa7c4= 0x0004cb8f (closed (non-standard); vs 0xffffff8f +0x0 -0xfffb3400 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ada 4-write     WPR_CFG_PLM            0x001fa7cc= 0x0004cb8f (closed (non-standard); vs 0xffffff8f +0x0 -0xfffb3400 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ada 4-write     FBPA_PLM               0x009a0148= 0xffffff0f (closed (non-standard); vs 0xffffff8f +0x0 -0x80 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ad1x 64g-bar1   AD1X_CYA               0x00088724= 0x00000028
  ad1x 64g-bar1   AD1X_CFG               0x00088dcc= 0x80000008
  ad1x 64g-bar1   AD1X_XVE_PLM           0x00088ff4= 0xffffff8f (closed (stock))
  ad1x 64g-bar1   AD1X_BAR1_CAP_MIRROR   0x00088bbc= 0x0007fc00
  ada fuse/tpc    FUSE_CTRL              0x00820000= 0xe0040000
  ada fuse/tpc    FUSE_ADDR              0x00820004= 0x0000033f
  ada fuse/tpc    FUSE_REG_50            0x00820050= 0x033f02e3
  ada fuse/tpc    FUSE_REG_54            0x00820054= 0x00000118
  ada fuse/tpc    FUSE_DEBUGCTRL         0x00820060= 0x00400000
  ada fuse/tpc    DISABLE_FUSE_PROG      0x0082007c= 0xbadf5040 [PRIV_VIOLATION]
  ada fuse/tpc    OPT_GPC_DISABLE        0x00820350= 0x00000001
  ada fuse/tpc    OPT_GPC_DEFECTIVE      0x008205c4= 0x00000000
  ada fuse/tpc    CTRL_OPT_9C8           0x008209c8= 0x00000000
--- tpc (per-GPC floorsweep; STATUS bit set = TPC fused OFF; SM-count verified 5-die 2026-11-21) ---
  GPC0 CTRL=0x00000000 STATUS=0x0000003f [TPC0 TPC1 TPC2 TPC3 TPC4 TPC5]
  GPC1 CTRL=0x00000000 STATUS=0x00000001 [TPC0]
  GPC2 CTRL=0x00000000 STATUS=0x00000000 []
  GPC3 CTRL=0x00000000 STATUS=0x00000000 []
  GPC4 CTRL=0x00000000 STATUS=0x00000000 []
  GPC5 CTRL=0x00000000 STATUS=0x0000003f [TPC0 TPC1 TPC2 TPC3 TPC4 TPC5]
  GPC6 CTRL=0x00000000 STATUS=0x0000003f [TPC0 TPC1 TPC2 TPC3 TPC4 TPC5]
  GPC7 CTRL=0x00000000 STATUS=0x0000003f [TPC0 TPC1 TPC2 TPC3 TPC4 TPC5]
  OPT_GPC_DISABLE=0x00000001 (bit per GPC)  OPT_GPC_DEFECTIVE=0x00000000 (bit per GPC)
  bank A 0x008203a0..: 0x00000001 0x00000000 0x00000001 0x00000000 0x00000000 0xbadf5040 0x00000000 0x00000000
  bank B 0x008205c0.. (+4 = OPT_GPC_DEFECTIVE above): 0x00000001 0x00000000 0x00000000 0x00000000 0xbadf5040 0x00000000 0x00000000 0x00000000
  verdict: 25 TPC(s) fused off in 5 GPC(s), no defect bit on them - override candidates (write path out of scope)
--- pcie/gen2 probe (field round 3 union: cmp50hx patch04 + cmpunlocker 0007 + bar1 + L2) ---
  LNKCAP             0x00088084= 0x00457904
  LNKCTL_LNKSTA      0x00088088= 0x11040040
  LNKCAP2            0x000880a4= 0x0180001e
  LNKCTL2_LNKSTA2    0x000880a8= 0x001f0004
  PRIV_MISC_1        0x0008841c= 0x20b60500
  VSEC_DEVICE        0x0008860c= 0x00001801
  VSEC_HIERARCHY     0x00088610= 0x00001001
  XVE_OVR_LTSSM      0x0008872c= 0x00000000
  XVE_B_PLM          0x00088ab4= 0xffffff8f (closed (stock))
  XVE_D0_PLM         0x00088fe8= 0xffffffcf (closed (non-standard); vs 0xffffff8f +0x40 -0x0 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XVE_D4_PLM         0x00088fec= 0xffffffcf (closed (non-standard); vs 0xffffff8f +0x40 -0x0 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XVE_D8_PLM         0x00088ff0= 0xffffffcf (closed (non-standard); vs 0xffffff8f +0x40 -0x0 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XVE_C_PLM          0x00088ff8= 0xffffff8f (closed (stock))
  LINK_CONFIG_0      0x0008c040= 0x80004c00
  PL_LINK_RATE       0x0008c1c0= 0x00040000
  CYA_0_DISG2        0x0008c2c0= 0x00000000
  XP3G_STATUS0       0x0008e100= 0x00000001
  XP3G_STATUS3       0x0008e10c= 0x00a0000c
  XP3G_OVR0          0x0008e110= 0x00000000
  XP3G_OVR3          0x0008e11c= 0x00000000
  XP3G_VAL0          0x0008e120= 0x00000000
  XP3G_VAL3          0x0008e12c= 0x00000000
  XP3G_PLM0          0x0008e1b0= 0xffffff8f (closed (stock))
  XP3G_PLM4          0x0008e1b4= 0xffffffcf
  XP3G_PLM8          0x0008e1b8= 0xffffffcf
  XP3G_PLMC          0x0008e1bc= 0xffffffcf
  OPT_GPC_DISABLE    0x00820350= 0x00000001
  OPT_MAGIC          0x00820520= 0x00a0000c
  OPT_GEN23          0x0082057c= 0x00000000
  OPT_GEN3           0x00820580= 0x00000000
  L2_CANDIDATE       0x00821200= 0x00000081
  L2_SW_MASK         0x00822080= 0x00000000
  L2_EFF_MASK        0x00822900= 0x00000081
  GA100_SM_OVR_RGN 0x00820a00..0x00820b1c (guard/island/tail; island 0x820a40+4g = RECONF-cancel OVR per cmpunlocker#55/#58)
    [guard] 0x00820a00 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [guard] 0x00820a20 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [island] 0x00820a40 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
    [island] 0x00820a60 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
    [island] 0x00820a80 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
    [island] 0x00820aa0 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
    [tail] 0x00820ac0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [tail] 0x00820ae0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [tail] 0x00820b00 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  GA100_SM_STAT 0x00820c38
 0x0000003f 0x00000001 0x00000000 0x00000000 0x00000000 0x0000003f 0x0000003f 0x0000003f
--- ampere/ada FEAT sweep (M1 cluster) ---
         0x00823800 0x00823808 0x0082380c 0x00823810 0x00823814 0x00823824 0x00823828 0x0082382c 0x00823b00
   value 0xffffff8f 0x00100180 0x00888888 0x00aaaaaa 0x00000233 0x00000000 0x00000001 0x0000000a 0x00004b8f
--- PLM survey (cmp170hx 26-register union) ---
  0x008200d0=0xffffff8f  0x008200d4=0xfffffffc
  0x008200d8=0xffffff8f  0x008200dc=0xffffff8f
  0x008200e0=0xffffff8f  0x008200e4=0xffffff8f
  0x008200e8=0xfffffffc  0x008200ec=0xfffffffc
  0x008200f0=0xfffffffc  0x008200f4=0xffffff8f
  0x008200fc=0xffffffff  0x00823800=0xffffff8f
  0x00823804=0xffffff8f  0x00823b00=0x00004b8f
  0x009a0008=0xbadf5040  0x009a000c=0x00004b8f
  0x009a0148=0xffffff0f  0x009a014c=0xffffff8f
  0x009a0168=0xffffffcf  0x009a03f0=0xbadf5040
  0x009a0554=0xffffffcf  0x009a0bfc=0x081d2726
  0x00100b10=0xffffff8f  0x00100b38=0xffffff8f
  0x00100b84=0xffffff88  0x00100b9c=0xffffffcf
  FUSE_OPT_FEATURE_OVR   0x008203f0= 0x00000000
  FUSE_VER               0x00824140= 0x00000001
--- ga100 vfi dictionary (kate-land/ga100vfi; read-only, cross-die probe) ---
  fusectl    FUSECTRL                   0x00820000= 0xe0040000
  fusectl    FUSEADDR                   0x00820004= 0x0000033f
  fusectl    EN_SW_OVERRIDE             0x00820040= 0x00000001
  fusectl    FUSEDEBUG                  0x00820060= 0x00400000
  fusectl    CRC_STATUS                 0x00820070= 0x00004555
  fusectl    ENABLE_FUSE_PROG_STAT      0x00820078= 0x00000001
  fusectl    DISABLE_FUSE_PROG_STAT     0x0082007c= 0xbadf5040 [PRIV_VIOLATION]
  fusectl    DISABLE_SW_OVR_STAT        0x00820084= 0x00000001
  fusectl    FUSEWDATA_PLM              0x008200f4= 0xffffff8f (closed (stock))
  fusectl    FUSECTRL_PLM               0x008200f8= 0xffffffff (OPEN)
  fusectl    FUSEOPT_PLM                0x008200fc= 0xffffffff (OPEN)
  fusectl    RING_GLOBAL_CTL            0x00120060= 0x00000000
  fusectl    RING_RESET_PLM             0x001200a0= 0xffffff8f (closed (stock))
  sec-alias  DEBUG_FEAT_SW_OVR_EN       0x00820148= 0x00000000
  sec-alias  IST_DEBUG_FA               0x00820158= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  PRIV_SEC_EN                0x00820434= 0x00000001
  sec-alias  SECURE_PRI_SRC_ISO_EN      0x00820410= 0x00000001
  sec-alias  PRIVKEY_ACC_DIS            0x00820324= 0x00000004
  sec-alias  SFK_ACC_DIS                0x008205a8= 0x00000001
  sec-alias  SECURE_PMU_DEBUG_DIS       0x00820640= 0x00000001
  sec-alias  SECURE_SECENG_DEBUG_DIS    0x0082063c= 0x00000001
  sec-alias  SECURE_NVDEC_DEBUG_DIS     0x00820644= 0x00000001
  sec-alias  SECURE_MINION_DEBUG_DIS    0x008206fc= 0x00000001
  sec-alias  SECURE_GSP_DEBUG_DIS       0x0082074c= 0x00000001
  sec-alias  HDCP_RAM_ACCESS_DIS        0x008207f4= 0x00000001
  sec-alias  DEBUG_SW_OVR_EN            0x00820e20= 0x00000000
  sec-alias  XV2CLK_RETIME_DIS          0x00821064= 0x00000000
  sec-alias  SECURE_FUSE_RESENSE_DIS    0x00821058= 0x00000001
  sec-alias  SECURED_BURN_FEAT_EN       0x00821108= 0x00000003
  sec-alias  SECURE_XUSB_DEBUG_DIS      0x00820b98= 0x00000001
  sec-alias  SECURE_FUSE_WDATA_WR_SEC   0x0082048c= 0x00000001
  sec-alias  DEVID_SW_OVR_DIS           0x00820584= 0x00000001
  speed-sel  SM_SPEED_SELECT_DP         0x00820224= 0x00000000
  speed-sel  SM_SPEED_SELECT_FFMA       0x0082059c= 0x00000000
  speed-sel  SM_SPEED_SELECT_FMLA16     0x008207d4= 0x00000000
  speed-sel  SM_SPEED_SELECT_FMLA32     0x008207d8= 0x00000001
  speed-sel  SM_SPEED_SELECT_IMLA0      0x008207dc= 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA1      0x008207e0= 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA2      0x008207e4= 0x00000001
  speed-sel  SM_SPEED_SELECT_IMLA3      0x008207e8= 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA4      0x008207ec= 0x00000001
  status-opt STAT_HALF_FBPA             0x00820c00= 0x00000000
  status-opt STAT_DISPLAY               0x00820c04= 0x00000000
  status-opt STAT_DISP_HEAD             0x00820c08= 0x00000000
  status-opt STAT_NVJPG                 0x00820c0c= 0x0000000f
  status-opt STAT_HALF_LTC              0x00820c10= 0x00000000
  status-opt STAT_FBIO                  0x00820c14= 0x00000038
  status-opt STAT_FBPA                  0x00820c18= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_GPC                   0x00820c1c= 0x00000fe1
  status-opt STAT_PERLINK               0x00820c20= 0x00000001
  status-opt STAT_NVDEC                 0x00820c24= 0x0000000e
  status-opt STAT_SEC                   0x00820c28= 0x00000000
  status-opt STAT_PCIE_LANE             0x00820c2c= 0x00000000
  status-opt STAT_SPARE_FS              0x00820c30= 0x00000008
  status-opt STAT_FB_CONFIG             0x00820c34= 0x00000000
  status-opt STAT_FBP                   0x00820d38= 0x00000038
  status-opt STAT_NVENC                 0x00820d68= 0x00000005
  status-opt STAT_GC6_ISLAND            0x00820d6c= 0x00000000
  status-opt STAT_NVLINK                0x00820db8= 0x00000001
  status-opt STAT_SYS_PIPE              0x00820e30= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_OFA                   0x00820e34= 0x00000000
  opt-dis    FBIO_DISABLE               0x0082036c= 0x00000000
  opt-dis    FBIO_DEFECTIVE             0x008205d4= 0x00000000
  opt-dis    FBPA_DISABLE               0x00820368= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBPA_DEFECTIVE             0x008205d0= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBP_DISABLE                0x00820364= 0x00000000
  opt-dis    FBP_DEFECTIVE              0x008205cc= 0x00000000
  opt-dis    PES_DISABLE                0x00820690= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PES_DEFECTIVE              0x00820698= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    ROP_L2_DISABLE             0x008202c4= 0x00000000
  opt-dis    ROP_L2_DEFECTIVE           0x008205e8= 0x00000000
  opt-dis    NVDEC_DISABLE              0x00820378= 0x0000000e
  opt-dis    NVDEC_DEFECTIVE            0x008205e0= 0x00000000
  opt-dis    NVENC_DISABLE              0x00820414= 0x00000001
  opt-dis    NVENC_DEFECTIVE            0x008205dc= 0x00000000
  opt-dis    NVJPG_DISABLE              0x00820370= 0x0000000f
  opt-dis    NVJPG_DEFECTIVE            0x008205bc= 0x00000000
  opt-dis    OFA_DISABLE                0x008202d8= 0x00000000
  opt-dis    OFA_DEFECTIVE              0x008202f0= 0x00000000
  opt-dis    NVLINK_DISABLE             0x00820684= 0x00000000
  opt-dis    NVLINK_DEFECTIVE           0x0082068c= 0x00000000
  opt-dis    SYS_PIPE_DISABLE           0x008203a4= 0x00000000 [Ada bank A: die-constant, NOT GPC0 disable]
  opt-dis    SYS_PIPE_DEFECTIVE         0x008203ac= 0x00000000 [Ada bank A: die-constant, NOT GPC0 disable]
  opt-dis    DISPLAY_DISABLE            0x0082037c= 0x00000000
  opt-dis    DISPLAY_DEFECTIVE          0x008205d8= 0x00000000
  opt-dis    DISP_HEAD_DISABLE          0x00820418= 0x00000000
  opt-dis    PCIE_LANE_DISABLE          0x00820394= 0x00000000
  opt-dis    PCIE_LANE_DEFECTIVE        0x008205e4= 0x00000000
  opt-dis    PERLINK_DISABLE            0x008207f0= 0x00000001
  opt-dis    SEC_DISABLE                0x008204fc= 0x00000000
  opt-dis    GC6_ISLAND_DISABLE         0x00820568= 0x00000000
  opt-dis    HALF_FBPA_ENABLE           0x0082049c= 0x00000000
  opt-dis    HALF_LTC_ENABLE            0x0082060c= 0x00000000
  opt-dis    FB_CONFIG                  0x00820328= 0x00000000
  opt-dis    GEN3_SPEED_DISABLE         0x00820250= 0x00000000
  devid      PCIE_DEVIDA                0x008204d8= 0x00002786
  devid      PCIE_DEVIDB                0x0082056c= 0x000027c6
  devid      PCIE_MAGIC_A               0x00820558= 0x00000001
  devid      PCIE_MAGIC_B               0x00820518= 0x00000000
  devid      PCIE_MAGIC_C               0x0082051c= 0x0001fbe0
  devid      PCIE_MAGIC_D               0x00820520= 0x00a0000c
  tpc-def    TPC_GPC0_DEFECTIVE         0x008205c8= 0x00000000
  tpc-def    TPC_GPC1_DEFECTIVE         0x00820508= 0x00000000
  tpc-def    TPC_GPC2_DEFECTIVE         0x0082050c= 0x00000000
  tpc-def    TPC_GPC3_DEFECTIVE         0x00820514= 0x00000000
  tpc-def    TPC_GPC4_DEFECTIVE         0x00820564= 0x00000000
  tpc-def    TPC_GPC5_DEFECTIVE         0x008205ac= 0x00000000
  tpc-def    TPC_GPC6_DEFECTIVE         0x00820b84= 0x00000000
  tpc-def    TPC_GPC7_DEFECTIVE         0x00820b80= 0xbadf5040 [PRIV_VIOLATION] [GA100-only]
  cp-shadow  FBP_DISABLE_CP             0x00820234= 0x00000000
  cp-shadow  GPC_DISABLE_CP             0x0082022c= 0x00000000
  cp-shadow  TPC_GPC0_DISABLE_CP        0x00820230= 0x00000000
  cp-shadow  TPC_GPC1_DISABLE_CP        0x00820504= 0x00000000
  cp-shadow  TPC_GPC2_DISABLE_CP        0x008205f4= 0x00000000
  cp-shadow  TPC_GPC3_DISABLE_CP        0x008205a0= 0x00000000
  cp-shadow  TPC_GPC4_DISABLE_CP        0x008204c4= 0x00000000
  cp-shadow  TPC_GPC5_DISABLE_CP        0x008204cc= 0x00000000
  cp-shadow  TPC_GPC6_DISABLE_CP        0x00820b8c= 0x00000000
  cp-shadow  TPC_GPC7_DISABLE_CP        0x00820b88= 0xbadf5040 [PRIV_VIOLATION] [GA100-only]
  cp-shadow  FBIO_DISABLE_CP            0x00820460= 0x00000000
  cp-shadow  FBPA_DISABLE_CP            0x00820454= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  NVDEC_DISABLE_CP           0x00820458= 0x00000000
  cp-shadow  NVENC_DISABLE_CP           0x0082045c= 0x00000000
  cp-shadow  NVJPG_DISABLE_CP           0x00820488= 0x00000000
  cp-shadow  ROP_L2_DISABLE_CP          0x008202e4= 0x00000000
  cp-shadow  OFA_DISABLE_CP             0x008202ec= 0x00000000
  cp-shadow  PCIE_LANE_DISABLE_CP       0x00820248= 0x00000000
  cp-shadow  DISPLAY_DISABLE_CP         0x0082024c= 0x00000000
  cp-shadow  DISP_HEAD_DISABLE_CP       0x00820450= 0x00000000
  cp-shadow  SYS_PIPE_DISABLE_CP        0x008203a8= 0x00000001 [Ada bank A: die-constant, NOT GPC0 disable]
  cp-shadow  PES_DISABLE_CP             0x00820694= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  NVLINK_DISABLE_CP          0x00820688= 0x00000000
  cp-shadow  FB_CONFIG_CP_ANCHOR        0x00820328= 0x00000000
  PES_GPC        0x00820dbc 0x00000007 0x00000000 0x00000000 0x00000000 0x00000000 0x00000007 0x00000007 0x00000007
  PES_GPC        0x00820ddc 0x00000007 0x00000007 0x00000007 0x00000007
  LTC_FBP        0x00820d70 0x00000000 0x00000000 0x00000000 0x00000003 0x00000003 0x00000003 0x00000000 0x00000000
  LTC_FBP        0x00820d90 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC        0x00820c38 0x0000003f 0x00000001 0x00000000 0x00000000 0x00000000 0x0000003f 0x0000003f 0x0000003f
  TPC_GPC        0x00820c58 0x0000003f 0x0000003f 0x0000003f 0x0000003f 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC        0x00820c78 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC        0x00820c98 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_DIS        0x00820760 0x0000003f 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_DIS        0x00820780 0x00000000 0x00000000 0x00000000 0x00000001
  TPC_RECFG_G100 0x00820788 0x00000000 0x00000001 0x00000000 0x00000000 0x00000000 0x00000000 0x00010301 0xbadf5040
  TPC_RECFG_G100 0x008207a8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_RECFG_ADA  0x00822800 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_RECFG_ADA  0x00822820 0x00000000 0x00000000 0x00000000 0x00000000
  ROP_GPC_ADA    0x00822880 0x00000003 0x00000000 0x00000000 0x00000000 0x00000000 0x00000003 0x00000003 0x00000003
  ROP_GPC_ADA    0x008228a0 0x00000003 0x00000003 0x00000003 0x00000003
  --- i237 disassembly round (595.44.15-sourced; read-only) ---
  CLK_TRIMS (10-bit words: bits[5:0] signed-6 temp, bits[9:6] signed-4 volt)
    0x008213a0 = 0x00000000 temp=+0 volt=+0
    0x008213a4 = 0x00000000 temp=+0 volt=+0
    0x008213a8 = 0x00000000 temp=+0 volt=+0
    0x008213ac = 0x00000000 temp=+0 volt=+0
    0x008213b0 = 0x00000000 temp=+0 volt=+0
    0x008213b4 = 0x00000000 temp=+0 volt=+0
    0x008213b8 = 0x00000000 temp=+0 volt=+0
  L2_FBP (fbp=0..5; cand 0x821200+4f / sw 0x822080+4f / eff 0x822900+4f; pred = active-LTC walk over LTC_FBP enable bits, disabled slot nibble 0xf)
    FBP[0] 0x00821200 cand=0x00000081 sw=0x00000000 eff=0x00000081 pred=0x81 cand=pack eff=pack
    FBP[1] 0x00821204 cand=0x00000042 sw=0x00000000 eff=0x00000042 pred=0x42 cand=pack eff=pack
    FBP[2] 0x00821208 cand=0x00000024 sw=0x00000000 eff=0x00000024 pred=0x24 cand=pack eff=pack
    FBP[3] 0x0082120c cand=0x00000000 sw=0x00000000 eff=0x000000ff pred=0xff cand=!=pack(0xff) eff=pack
    FBP[4] 0x00821210 cand=0x00000000 sw=0x00000000 eff=0x000000ff pred=0xff cand=!=pack(0xff) eff=pack
    FBP[5] 0x00821214 cand=0x00000000 sw=0x00000000 eff=0x000000ff pred=0xff cand=!=pack(0xff) eff=pack
  L2_DEF_FBP 0x821220+4f (per-FBP slice-defect): 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  OBJFUSE_248 (0x557bd4 paths: 0x821224; fbp<2 0x8220c0/c4; fbp>=2 0x822100+4f)
    OBJ248_821224  0x00821224= 0x00000000
    OBJ248_FBP0    0x008220c0= 0xbadf5040
    OBJ248_FBP1    0x008220c4= 0xbadf5040
    OBJ248_FBP2    0x00822100= 0xbadf5040
    OBJ248_FBP3    0x00822104= 0xbadf5040
    OBJ248_FBP4    0x00822108= 0xbadf5040
    OBJ248_FBP5    0x0082210c= 0xbadf5040
  FBPA_TRIM (0x8211c0..0x821240; per-FBPA mem/PHY trim fuses, ex-L2_DEF_SCAN; DEF hunt stays at OBJFUSE +0x248)
    0x008211c0 0x00000000 0x00000000 0x00000000 0x00000000 0x00000001 0x00000001 0x00000000 0x00000000
    0x008211e0 0x00000800 0x00000000 0x0000000f 0x0000000f 0x00000010 0x00000000 0x00000000 0x00000000
    0x00821200 0x00000081 0x00000042 0x00000024 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
    0x00821220 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
    0x00821240 0x00000000
  APP08_SRC_A (0x00821480..0x00821584, 66 words)
    0x00821480 0x00000080 0x00000080 0x00000080 0x00000080 0x00000080 0x00000080 0x00000080 0x00000080
    0x008214a0 0x00000044 0x00000044 0x00000044 0x00000044 0x00000044 0x00000044 0x00000044 0x00000044
    0x008214c0 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840
    0x008214e0 0x00000840 0x00000840 0xbadf5040 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840
    0x00821500 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840
    0x00821520 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840
    0x00821540 0x00000840 0xbadf5040 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840 0x00000840
    0x00821560 0x00000840 0x00000840 0x00000044 0x00000044 0x00000044 0x00000044 0x00000044 0x00000044
    0x00821580 0x00000044 0x00000044
  APP08_SRC_B (0x00822a48..0x00822c44, 128 words)
    0x00822a48 0x00000080 0xbadf5040 0x00000080 0xbadf5040 0x00000080 0xbadf5040 0x00000080 0xbadf5040
    0x00822a68 0x00000080 0xbadf5040 0x00000080 0xbadf5040 0x00000080 0xbadf5040 0x00000080 0xbadf5040
    0x00822a88 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040
    0x00822aa8 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040
    0x00822ac8 0x00000044 0xbadf5040 0x00000044 0xbadf5040 0x00000044 0xbadf5040 0x00000044 0xbadf5040
    0x00822ae8 0x00000044 0xbadf5040 0x00000044 0xbadf5040 0x00000044 0xbadf5040 0x00000044 0xbadf5040
    0x00822b08 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040
    0x00822b28 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040
    0x00822b48 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040
    0x00822b68 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040
    0x00822b88 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040
    0x00822ba8 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040
    0x00822bc8 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040
    0x00822be8 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040 0x00000840 0xbadf5040
    0x00822c08 0x00000044 0xbadf5040 0x00000044 0xbadf5040 0x00000044 0xbadf5040 0x00000044 0xbadf5040
    0x00822c28 0x00000044 0xbadf5040 0x00000044 0xbadf5040 0x00000044 0xbadf5040 0x00000044 0xbadf5040
  PLM_PL0_WE 0x008200f8 = 0xffffffff bit4=1 (FUSECTRL_PLM bit4; 1=host-level writes enabled)
  APP08_GATE_Q1 0x008203f4 = 0x00000000 bit0=0 (OBJFUSE query 0xff000001; retail 0)
  APP08_GATE_Q5 0x008204e4 = 0x00000001 bit0=1 (OBJFUSE query 0xff000005; retail 1)
  APP08_HELPER_944C = BLOCK ((q1&1)!=0 || (q5&1)==0)
  PLM_PL2_WE 0x00823b24 = 0xffffff0f bit6=0 (VBIOS app08 gate)
  PLM_PL2_WE 0x00823b28 = 0xffffff8f bit6=0 (VBIOS app08 gate)
  APP08_WRITE_GATE = CLOSED (PL2 pair bit6=1/1 + helper 0x944c; DMEM8[0x646]/[0x64d] are ROM-internal)
  --- ga100-ff-tools cross round (kprinssu map; read-only) ---
  IFF_RECORD 0x00820050 = 0x033f02e3 rows=739..831 (832 rows; GA100 domain 222..511 - consumer dies extend ; == FUSE_ADDR)
  MAGIC_D_BITS 0x00820520 = 0x00a0000c bit21(app08 target)=1 bit25(gen4 restriction)=0
  LTS_L2SLICE (per-LTC 4-bit slice mask = (~val>>10)&0xf; flat 0x14002c + 0x2000*K)
    LTC[ 0] 0x0014002c = 0x00000444 slices=1110 (3/4)
    LTC[ 1] 0x0014202c = 0x00002044 slices=0111 (3/4)
    LTC[ 2] 0x0014402c = 0x00000844 slices=1101 (3/4)
    LTC[ 3] 0x0014602c = 0x00001044 slices=1011 (3/4)
    LTC[ 4] 0x0014802c = 0x00001044 slices=1011 (3/4)
    LTC[ 5] 0x0014a02c = 0x00000844 slices=1101 (3/4)
    LTC[ 6] 0x0014c02c = 0xbadf2036 [FLOORSWEPT]
    LTC[ 7] 0x0014e02c = 0xbadf2037 [FLOORSWEPT]
    LTC[ 8] 0x0015002c = 0xbadf2038 [FLOORSWEPT]
    LTC[ 9] 0x0015202c = 0xbadf2039 [FLOORSWEPT]
    LTC[10] 0x0015402c = 0xbadf203a [FLOORSWEPT]
    LTC[11] 0x0015602c = 0xbadf203b [FLOORSWEPT]
    BCAST     0x0017e02c = 0x00000444 slices=1110 (3/4)
    LTCNT_LO  0x0017e000 = 0x00000006 ltcnt=6
    LTCNT_HI  0x0017e27c = 0x0a800006 ltcnt=6
    LTCNT_SRC 0x0012006c = 0x00000006 ltcnt=6
  note: ga100 offsets, NV_FUSE_OPT_ prefix dropped; badf5040 = word exists behind a PLM,
  plain value = read it with GA100 semantics, ffffffff/badf1100 = not decoded here (AD10x fuse-PLM relocation precedent)
--- turing mirror probe (0x820xxx vs -0x800000 vs -0x7FF000; open-questions #13) ---
  word                          0x820xxx     -0x800000     -0x7FF000
  FUSECTRL                    0xe0040000    0xbadf5040    0xffffffcf
  EN_SW_OVERRIDE              0x00000001    0x20000000    0xffffffff
  FUSEDEBUG                   0x00400000    0x00000000    0xffffffcf
  CRC_STATUS                  0x00004555    0xbadf5040    0xffffffcf
  FUSEWDATA_PLM               0xffffff8f    0x00010000    0xbadf5040
  FUSECTRL_PLM                0xffffffff    0x00000000    0xbadf5040
  FUSEOPT_PLM                 0xffffffff    0x310581f8    0xbadf5040
  DEBUG_FEAT_SW_OVR_EN        0x00000000    0xff000000    0xbadf5040
  SM_SPEED_SELECT_DP          0x00000000    0x22582244    0x00004000
  PRIVKEY_ACC_DIS             0x00000004    0xffffff8f    0xbadf5040
  OPT_GPC_DISABLE             0x00000001    0xbadf5040    0xbadf5040
  WDATA_WR_SECURE             0x00000001    0xbadf5040    0x020588a1
  OPT_GPC_DEFECTIVE           0x00000000    0xbadf5108    0xbadf5040
  STAT_GPC                    0x00000fe1    0x00010000    0xbadf5040
  STAT_TPC_GPC0               0x0000003f    0x00000000    0xbadf5040
  SBFE                        0x00000003    0xbadf5040    0xbadf1100
  note: mirror == primary means a bit-23 alias (both addresses valid); mirror badf while
  primary is plain means 0x820xxx exclusive; different plain values in two columns = two live banks
  GR_TOPO_409604 0x00409604 = 0x06030004 (byte3 GPC-slots 6 / byte0 active-GPC 4; anchors 06030005/08040003/08040006)
VERDICT [ada]: NOT_UNLOCKED
CANARY: cleared + SS gone - a reset hit this boot after the EFI handoff (expected anonymous relock)
driver service removed (remove-when-done)

</details>


### 性能对比 / Performance comparison

_No response_

### 限制条件与相关记录 / Limitations and related reports

_No response_
