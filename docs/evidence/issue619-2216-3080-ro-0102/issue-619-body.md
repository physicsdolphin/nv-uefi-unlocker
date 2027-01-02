### 工具版本 / Tool version

- SSDiag v0.9.16 (nv-uefi-unlocker v2.3.0-rc8)
- Diagnostic transport: ThrottleStop

### GPU 与平台 / GPU and platform

- **GPU:** Gigabyte AORUS RTX 3080 XTREME 10GB LHR (GA102)
- **PCI ID:** `10de:2216` / SUBSYS `403D1458`
- **VBIOS:** `94.02.71.40.f6`
- **CPU:** Intel Core i9-10850K
- **Motherboard:** ASUS PRIME Z490-A (BIOS 2201)
- **OS:** Windows 10 22H2 (19045.6396)
- **NVIDIA driver:** 591.86 (Legacy mode)
- **ReBAR:** Enabled, 16 GiB BAR1
- **Secure Boot:** ON

### 操作过程 / Procedure

Read-only SSDiag diagnostics. No EFI unlock transaction attempted.

### Findings — TPC/GPC topology

| Parameter | Result |
| --- | --- |
| Active TPCs | 34/42 |
| Active SMs | 68/84 |
| Active CUDA cores | 8,704 |
| Individual OFF candidates | 2 (GPC1.TPC0 and GPC2.TPC0) |
| Entire disabled GPC | GPC0 (6 TPCs / 12 SMs) |
| DEF markers | 0 |
| RECONF cuts | 0 |

All seven GPCs have zero reported TPC DEFECTIVE and DISABLE_CP flags.

<details>
<summary>Expand TPC matrix and raw topology results</summary>

```text
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5
GPC0   [OFF] [OFF] [OFF] [OFF] [OFF] [OFF]
GPC1   [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]
GPC2   [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]
GPC3   [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]
GPC4   [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]
GPC5   [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]
GPC6   [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]

OPT_GPC_DISABLE   = 0x00000001
OPT_GPC_DEFECTIVE = 0x00000000
GPC_DISABLE_CP    = 0x00000000

total: 34/42 TPC active = 68/84 SM

cuts: 2 fuse/OFF (yellow), 0 RECONF (orange),
0 protected defect DEF, 6 TPC in GPC-disabled rows

GR_UNIT_TPC sum=34 (readable 6/6 GPCs)
STATUS_OPT_TPC_GPC active=34/42 (MATCH)

TOPO CHECK: no explicit conflict among readable fields
```

</details>

<details>
<summary>Expand fuse restrictions and memory configuration</summary>

```text
DISABLE_SW_OVR_STAT     0x00820084= 0x00000001
SECURE_FUSE_RESENSE_DIS 0x00821058= 0x00000001

FBP_DISABLE     = 0x00000001
FBP_DEFECTIVE   = 0x00000000
FBP_DISABLE_CP  = 0x00000000

FBIO_DISABLE    = 0x00000001
FBIO_DEFECTIVE  = 0x00000000
FBIO_DISABLE_CP = 0x00000000
```

</details>

### EFI 执行结果 / EFI execution result

Not verified — no EFI unlock transaction attempted.

### 系统内验证 / In-OS verification

- `VERDICT [ampere]: NOT_UNLOCKED`
- TPC scan: PASS (34/42 TPCs, 68/84 SMs)
- ReBAR: PASS (16 GiB BAR1)

### 原始证据 / Raw evidence

<details>
<summary>Expand complete SSDiag v0.9.16 report (redacted)</summary>

```text
===== ssdiag inventory v0.9.16 (read-only; no admin, no driver) =====
OS:      Windows 10 22H2 build 19045.6396
CPU:     Intel(R) Core(TM) i9-10850K CPU @ 3.60GHz (family 6 model 0xa5 stepping 5, 10 cores / 20 threads)
BOARD:   ASUS System Product Name (board: ASUSTeK COMPUTER INC. PRIME Z490-A)
BIOS:    2201 (05/03/2021)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 32685 MiB physical, 4 SMBIOS slots
RAM SLOT: ChannelA-DIMM2 16384 MiB @ 3400 MT/s (Kingston KHX3000C16D4/16GX)
RAM SLOT: ChannelB-DIMM2 16384 MiB @ 3400 MT/s (Kingston KHX3000C16D4/16GX)
PCI DEV: High Definition Audio Controller (10de:1aef)
PCI DEV: Intel(R) 400 Series Chipset Family SATA AHCI Controller (8086:06d2)
PCI DEV: Intel(R) Ethernet Controller (2) I225-V (8086:15f3)
PCI DEV: Intel(R) Host Bridge/DRAM Registers - 9B33 (8086:9b33)
PCI DEV: Intel(R) LPC Controller (Z490) - 0685 (8086:0685)
PCI DEV: Intel(R) Management Engine Interface #1 (8086:06e0)
PCI DEV: Intel(R) PCI Express Root Port #1 - 06B8 (8086:06b8)
PCI DEV: Intel(R) PCI Express Root Port #17 - 06C0 (8086:06c0)
PCI DEV: Intel(R) PCI Express Root Port #5 - 06BC (8086:06bc)
PCI DEV: Intel(R) PCI Express Root Port #8 - 06BF (8086:06bf)
PCI DEV: Intel(R) PCI Express Root Port #9 - 06B0 (8086:06b0)
PCI DEV: Intel(R) PCIe Controller (x16) - 1901 (8086:1901)
PCI DEV: Intel(R) SMBus - 06A3 (8086:06a3)
PCI DEV: Intel(R) SPI (flash) Controller - 06A4 (8086:06a4)
PCI DEV: Intel(R) Serial IO I2C Host Controller - 06E8 (8086:06e8)
PCI DEV: Intel(R) Serial IO I2C Host Controller - 06E9 (8086:06e9)
PCI DEV: Intel(R) Shared SRAM - 06EF (8086:06ef)
PCI DEV: NVIDIA GeForce RTX 3080 (10de:2216)
PCI DEV: Samsung NVMe Controller (144d:a804)
PCI DEV: Sound Blaster Audio Controller (1102:0012)
PCI DEV: Standard NVM Express Controller (15b7:5030)
PCI DEV: USB xHCI Compliant Host Controller (8086:06ed)
GPU 1: NVIDIA GeForce RTX 3080
GPU 1 PCI: 10de:2216 SUBSYS 403D1458 BDF 01:00.0
GPU 1 family: ga102 (Ampere) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 94.02.71.40.f6 (nvapi)
GPU 1 driver: 32.0.15.9186 (591.86), dated 1-20-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3; caps=0x00000019
===== end inventory =====
PLATFORM: vulnerable-driver blocklist = unknown (value absent - the Windows default applies)
PLATFORM: core isolation (HVCI)       = unknown (value absent - the Windows default applies)
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = ON
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI fallback decides when SDEV is present)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
PLATFORM: Secure Boot is ON - the pinned pmxdrv.sys may not load here.
  It is cross-signed (Intel/COMODO, no Microsoft root, signing cert issued
  after the 2015-07-29 cutoff), which fits none of the DSE carve-outs - but
  field reports show the probe running on some Secure Boot ON hosts, so this
  is a caution, not a verdict: just try. If the load fails, the driver-free
  path is the EFI read-only sampler.
NOTE: a signed kernel driver is installed for the duration of the probe; SCM logs
      a driver install (event 7045) and managed/EDR machines may alert on it.
USB4: neither Usb4HostRouter nor Usb4DeviceRouter is installed here
ADVISORY: Secure Boot ON - the EFI stick needs the FFS/driver form or a db-signed EFI; the in-OS ssdiag probe may not load here (field reports show it running on some SB-ON machines - just try it) (FAQ: Secure Boot)
ThrottleStop driver: embedded (50216 B, SHA-256 pinned)
ThrottleStop transport ready - one physical-address IOCTL per dword (no mapping)
transport: ThrottleStop
1 NVIDIA GPU function(s) discovered
===== GPU 1/1: PCI\VEN_10DE&DEV_2216&SUBSYS_403D1458&REV_A1\[instance redacted] =====
ranges:
  90000000-90ffffff (16 MiB)
  4000000000-43ffffffff (16384 MiB)
  4400000000-4401ffffff (32 MiB)
config-space ReBAR (bus 1 dev 0 fn 0): cap @0x0bb0 - 3 resizable BAR(s)
  BAR0 supported [16M] current 16 MiB (size_idx 4)
  BAR1 supported [16G/8G/4G/2G/1G/512M/256M/128M/64M] current 16384 MiB (size_idx 14)
  BAR3 supported [32M] current 32 MiB (size_idx 5)
config-space link caps (bus 1 dev 0 fn 0): LnkCap max Gen3 x16 | LnkSta Gen1 x16 | LnkCap2 [Gen1,Gen2,Gen3,Gen4] | LnkCtl2 TLS Gen3 | raw lnkcap=0x00453d03 lnkctl/sta=0x11010140 lnkcap2=0x0180001e lnkctl2/sta2=0x001f0003
  ECAM[diag] 01:00.0 ID=0x221610de CMD=0x0407(MEM=1 BME=1) STA=0x0010 CLASS=0x0300 BAR0=0x90000000(32b) PMCSR=0x0008(D0,NSR=1) LnkCtl=0x0140 LnkSta=0x1101
  ECAM[diag] upstream 00:01.0 ID=0x19018086 CMD=0x0407(MEM=1 BME=1) STA=0x0010 CLASS=0x0604 BAR0=0x00000000(32b) PMCSR=0x0008(D0,NSR=1) LnkCtl=0x0040 LnkSta=0xd101
config-space link caps (upstream port bus 0 dev 1 fn 0): LnkCap max Gen3 x16 | LnkSta Gen1 x16 | LnkCap2 [Gen1,Gen2,Gen3] | LnkCtl2 TLS Gen3 | raw lnkcap=0x0261ad03 lnkctl/sta=0xd1010040 lnkcap2=0x0000000e lnkctl2/sta2=0x001e0043
XVE-RESET (config 0x700): = 0x00000ffe bit17=0 (hot/fundamental reset decoupled (bench sample; read-only witness))
POWER: card PMCSR = D0 (0x0008)
POWER: card power data: caps=0x00000019 (PDCAP_D0_SUPPORTED,PDCAP_D3_SUPPORTED,PDCAP_WAKE_FROM_D0_SUPPORTED)
POWER: card power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3
POWER: power-data note: S4->D3 is hibernate full power-off; S3->D3 is the D3 target - rail loss when platform D3cold/_PR3 engages, not proven by this map alone
POWER: root port 00:01.0 VEN_8086&DEV_1901 PMCSR = D0 (0x0008) -> rail intact (only D3cold of the port runs _OFF)
POWER: RTD3 policy = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1 - EnableRuntimePowerManagement on the adapter driver key
PLATFORM-BRIDGE: 00:01.0 covers 01-01 NP 0x90000000-0x910fffff PF 0x4000000000-0x4401ffffff
PLATFORM-ACPI: static DSDT _CRS hint confidence=Medium pool - - static template only (no AML eval); hint only; ECAM bridge windows are authoritative
PLATFORM-OCCUPANCY: 24 allocated range(s) enumerated, 1 inside the pool (target BAR1 excluded)
PLATFORM-WINDOW: GPU 01:00.0 BAR1 base 0x4000000000 live aperture 16384 MiB (size_idx 14); stock cap top 16384 MiB (size_idx 14)
PLATFORM-FIT: base factor 0x4000000000 -> ceiling 16384 MiB (size_idx 14), fits=true manageable=true limit=None
PLATFORM-REBAR: GPU 01:00.0 usable FB 10240 MiB (FB_SIZE_MIB 0x00002800) needs_rebar=no (live BAR1 16384 MiB vs usable FB 10240 MiB; target pair 14/8 = 16384 MiB)
BAR0: 90000000
--- core/debug block ---
  PMC_BOOT_0             0x00000000= 0xb72000a1
  PSTRAPS_SET0           0x00101000= 0x00400080
  PSTRAPS_SET1           0x0010100c= 0x02013000
  FB_SIZE_MIB            0x001183a4= 0x00002800
  GFW_PLM                0x00118128= 0x00008b8f
  GFW_SCRATCH            0x00118234= 0x000003ff
  BSI_SCRATCH15          0x001180fc= 0x621009bf
  VGA_WORKSPACE          0x00625f04= 0x00000001
  WPR2_LO                0x001fa824= 0x1ffffe00
  WPR2_HI                0x001fa828= 0x00000000
  MMU_PLM                0x001fa7c8= 0x0045cb8f
  MMU_LOCK_LO            0x001fa82c= 0x1ffffff0
  MMU_LOCK_HI            0x001fa830= 0x00000000
  GSP_CPUCTL             0x00110100= 0x00000020
  GSP_EXCI               0x001100d0= 0x00002911
  SEC2_CPUCTL            0x00840100= 0x00000020
  SEC2_MBOX0             0x00840040= 0x00000000
  SEC2_MBOX1             0x00840044= 0x00000000
  SEC2_EXCI              0x008400d0= 0x00008811
  FUSE_VER_DECODE        0x008241c0= 0x00000003
CANARY_A/B (loader-written)  = 0x00000000/0x00000000 -> cleared
  PSTRAPS: BAR1 index 0 = 64MiB   BAR0 = 16MiB   BAR3 = 2xBAR0   override_en = 0   LTC/FBP(PTOP 0x22450) = 2
  PTOP topology (0x22430/34/38/3c) GPC=7 TPC/GPC=6 FBP=6 FBPA=6
    topology: GA102: 7 GPC x 6 TPC x 2 SM = 42 TPC / 84 SM full die (die table)
  PDI (0x820344/48)      = [redacted]
  FUSEPS18_CTRL          0x0011802c= 0x00000010
--- FEAT cluster (all mapped families, cross-visibility) ---
  turing 0x4096xx      PLM       0x00409650= 0xbadf5040 (closed (non-standard))
  turing 0x4096xx      QUADRO    0x00409654= 0xbadf5040 [PRIV_VIOLATION]
  turing 0x4096xx      ECC       0x00409658= 0xbadf5040 [PRIV_VIOLATION]
  turing 0x4096xx      ECC_1     0x0040965c= 0xbadf5040 [PRIV_VIOLATION]
  turing 0x4096xx      READOUT_0 0x00409660= 0xbadf5040 [PRIV_VIOLATION]
  turing 0x4096xx      SS0       0x00409664= 0xbadf5040 [. r4 . r5 ?7* ?5* 1/4* 1/8*]
  turing 0x4096xx      READOUT   0x00409668= 0xbadf5040 [PRIV_VIOLATION]
  turing 0x4096xx      SS1       0x0040966c= 0xbadf5040 [.]
  turing 0x4096xx      UNK_670   0x00409670= 0xbadf5040 [PRIV_VIOLATION]
  turing 0x4096xx      UNK_684   0x00409684= 0x00000215
  turing 0x4096xx      UNK_688   0x00409688= 0xffffffcf
  0x823xxx amp/ada/gb  PLM       0x00823804= 0xffffff8f (closed (stock))
  0x823xxx amp/ada/gb  SS0       0x0082381c= 0x16715043 [r3 r4 . r5 r1 r7 r6 r1]
  0x823xxx amp/ada/gb  SS1       0x00823820= 0x00000006 [r6]
  0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00400080
--- ampere/ada FEAT tail (0x823830..0x823838 + PLM gates) ---
  GFX_SPEED_SELECT     0x00823830= 0x00000001 [raster=REDUCED_SPEED_32 override=FALSE]
  READOUT_3            0x00823834= 0x00000000 [gfx_raster=SLOW_DOWN memqual_poison=DIS]
  MEMQUAL              0x00823838= 0x00000001 [global_poison=EN override=FALSE]
  GFX_SPEED_PLM        0x00823b04= 0xffffff8f (closed (stock))
  MEMQUAL_PLM          0x00823b18= 0xffffff8f (closed (stock))
--- family-specific lines (safe reads; badf on the wrong die is expected) ---
  ada 4-write     WPR_PLM                0x001fa7c4= 0x0004cb8f (closed (non-standard); vs 0xffffff8f +0x0 -0xfffb3400 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ada 4-write     WPR_CFG_PLM            0x001fa7cc= 0x0004cb8f (closed (non-standard); vs 0xffffff8f +0x0 -0xfffb3400 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ada 4-write     FBPA_PLM               0x009a0148= 0xffffff0f (closed (non-standard); vs 0xffffff8f +0x0 -0x80 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ad1x 64g-bar1   AD1X_CYA               0x00088724= 0x00000028
  ad1x 64g-bar1   AD1X_CFG               0x00088dcc= 0x80000008
  ad1x 64g-bar1   AD1X_XVE_PLM           0x00088ff4= 0xffffff8f (closed (stock))
  ad1x 64g-bar1   AD1X_BAR1_CAP_MIRROR   0x00088bbc= 0x0007fc00
  ada fuse/tpc    FUSE_CTRL              0x00820000= 0xe0040000
  ada fuse/tpc    FUSE_ADDR              0x00820004= 0x0000023f
  ada fuse/tpc    FUSE_REG_50            0x00820050= 0x023f021e
  ada fuse/tpc    FUSE_REG_54            0x00820054= 0xbadf5040 [PRIV_VIOLATION]
  ada fuse/tpc    FUSE_DEBUGCTRL         0x00820060= 0x00000000
  ada fuse/tpc    DISABLE_FUSE_PROG      0x0082007c= 0xbadf5040 [PRIV_VIOLATION]
  ada fuse/tpc    OPT_GPC_DISABLE        0x00820350= 0x00000001
  ada fuse/tpc    OPT_GPC_DEFECTIVE      0x008205c4= 0x00000000
  ada fuse/tpc    CTRL_OPT_9C8           0x008209c8= 0x00000000
--- gr_plan (PGRAPH planning plane per GPC slot, stride 0x10000; legacy Ampere layout; read-only) ---
  note: word = base + 0x10000*slot (8 slots); the 0x50xxxx/0x820c38/0x820dbc reads are the
  621 gsp_ga10x register-capture HAL footprint (trace-only, not a consistency check).
  slot0: UNITS 0x00502608=0x00440005 tpc=5  STATUS_TPC 0x00820c38=0x0000003f  PES 0x00820dbc=0x00000007  gate 0x00500420=0x80000000
  slot1: UNITS 0x00512608=0x00440006 tpc=6  STATUS_TPC 0x00820c3c=0x00000001  PES 0x00820dc0=0x00000000  gate 0x00510420=0x80000000
  slot2: UNITS 0x00522608=0x00440006 tpc=6  STATUS_TPC 0x00820c40=0x00000001  PES 0x00820dc4=0x00000000  gate 0x00520420=0x80000000
  slot3: UNITS 0x00532608=0xbadf2026 tpc=??  STATUS_TPC 0x00820c44=0x00000000  PES 0x00820dc8=0x00000000  gate 0x00530420=0xbadf2026
  slot4: UNITS 0x00542608=0xbadf1100 tpc=??  STATUS_TPC 0x00820c48=0x00000000  PES 0x00820dcc=0x00000000  gate 0x00540420=0xbadf1100
  slot5: UNITS 0x00552608=0xbadf1100 tpc=??  STATUS_TPC 0x00820c4c=0x00000000  PES 0x00820dd0=0x00000000  gate 0x00550420=0xbadf1100
  slot6: UNITS 0x00562608=0xbadf1100 tpc=??  STATUS_TPC 0x00820c50=0x00000000  PES 0x00820dd4=0x00000000  gate 0x00560420=0xbadf1100
  slot7: UNITS 0x00572608=0xbadf1100 tpc=??  STATUS_TPC 0x00820c54=0x00000000  PES 0x00820dd8=0x00000000  gate 0x00570420=0xbadf1100
  plan words, main path (row = offset, cols = slot0..slot7; 8 hex nibbles; badf/0xffffffff red in color mode):
    off      s0       s1       s2       s3       s4       s5       s6       s7      
    00500324 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500420 80000000 80000000 80000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500880 08000001 08000001 08000001 badf2026 badf1100 badf1100 badf1100 badf1100
    00500884 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500888 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500890 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500894 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500898 00004042 00004042 00004042 badf2026 badf1100 badf1100 badf1100 badf1100
    0050089c 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    005008a0 49a40a0a 49a40a0a 49a40a0a badf2026 badf1100 badf1100 badf1100 badf1100
    005008a4 03000000 03000000 03000000 badf2026 badf1100 badf1100 badf1100 badf1100
    005008a8 09249249 09249249 09249249 badf2026 badf1100 badf1100 badf1100 badf1100
    005008b0 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    005008bc ff053977 ff053977 ff053977 badf2026 badf1100 badf1100 badf1100 badf1100
    00500c00 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500c04 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500c08 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500c74 ffffff80 ffffff80 ffffff80 badf2026 badf1100 badf1100 badf1100 badf1100
    00501024 000001fe 000001fe 000001fe badf2026 badf1100 badf1100 badf1100 badf1100
    00501028 c0000000 c0000000 c0000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00502400 00000310 00000310 00000310 badf2026 badf1100 badf1100 badf1100 badf1100
    00502608 00440005 00440006 00440006 badf2026 badf1100 badf1100 badf1100 badf1100
    00502800 00000001 00000001 00000001 badf2026 badf1100 badf1100 badf1100 badf1100
    005028c0 00000001 00000001 00000001 badf2026 badf1100 badf1100 badf1100 badf1100
    00502c04 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00502c80 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00502c84 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00502c88 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00502c8c 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00502c90 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00502c98 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00502c9c 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00502ca0 badf5040 badf5040 badf5040 badf2026 badf1100 badf1100 badf1100 badf1100
    00502ca4 badf5040 badf5040 badf5040 badf2026 badf1100 badf1100 badf1100 badf1100
    00502cac badf5040 badf5040 badf5040 badf2026 badf1100 badf1100 badf1100 badf1100
  plan words, branch-taken path (gate 0x500420+0x10000*slot nonzero on some slot):
    off      s0       s1       s2       s3       s4       s5       s6       s7      
    00500400 00e01e00 00e01e00 00e01e00 badf2026 badf1100 badf1100 badf1100 badf1100
    00500404 003cffff 003cffff 003cffff badf2026 badf1100 badf1100 badf1100 badf1100
    00500408 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    0050040c 00001008 00001008 00001008 badf2026 badf1100 badf1100 badf1100 badf1100
    00500410 1fff0fff 1fff0fff 1fff0fff badf2026 badf1100 badf1100 badf1100 badf1100
    00500414 0fff0fff 0fff0fff 0fff0fff badf2026 badf1100 badf1100 badf1100 badf1100
    00500418 07ff1fff 07ff1fff 07ff1fff badf2026 badf1100 badf1100 badf1100 badf1100
    0050041c e00ffbff e00ffbff e00ffbff badf2026 badf1100 badf1100 badf1100 badf1100
    00500434 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500438 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500454 0000004c 0000005c 0000005c badf2026 badf1100 badf1100 badf1100 badf1100
    00500460 00000000 00013327 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500464 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    0050046c f2a83d1c 70ddb2bb 50d8bd4e badf2026 badf1100 badf1100 badf1100 badf1100
    00500470 0000004c 0000005c 0000005c badf2026 badf1100 badf1100 badf1100 badf1100
    00500480 79a00000 b6e00000 5f400000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500484 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500488 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    0050048c 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500490 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500494 badf5040 badf5040 badf5040 badf2026 badf1100 badf1100 badf1100 badf1100
    00500498 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    005004a0 40000000 40000000 40000000 badf2026 badf1100 badf1100 badf1100 badf1100
    005004d0 badf5040 badf5040 badf5040 badf2026 badf1100 badf1100 badf1100 badf1100
    005004d4 badf5040 badf5040 badf5040 badf2026 badf1100 badf1100 badf1100 badf1100
    00500500 00004044 00004044 00004044 badf2026 badf1100 badf1100 badf1100 badf1100
    00500504 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500600 0000197f 0000197f 0000197f badf2026 badf1100 badf1100 badf1100 badf1100
    00500604 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    0050060c 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500680 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500684 00000017 00000017 00000017 badf2026 badf1100 badf1100 badf1100 badf1100
    00500688 00004042 00004042 00004042 badf2026 badf1100 badf1100 badf1100 badf1100
    0050068c 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500814 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500818 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    0050081c 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500824 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500828 00000044 00000044 00000044 badf2026 badf1100 badf1100 badf1100 badf1100
    0050082c 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500900 80000000 80000000 80000000 badf2026 badf1100 badf1100 badf1100 badf1100
    0050090c 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500910 40040022 40040022 40040022 badf2026 badf1100 badf1100 badf1100 badf1100
    00500970 00004042 00004042 00004042 badf2026 badf1100 badf1100 badf1100 badf1100
    00500974 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500b00 0000009e 0000009e 0000009e badf2026 badf1100 badf1100 badf1100 badf1100
    00500bb8 00002203 00002203 00002203 badf2026 badf1100 badf1100 badf1100 badf1100
    00500bbc 00004042 00004042 00004042 badf2026 badf1100 badf1100 badf1100 badf1100
    00500c80 50102000 50102000 50102000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500c84 00000001 00000003 00000002 badf2026 badf1100 badf1100 badf1100 badf1100
    00500c88 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500c90 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500c94 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500c98 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500c9c 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500cf0 00004044 00004044 00004044 badf2026 badf1100 badf1100 badf1100 badf1100
    00500cf4 fffffff0 fffffff0 fffffff0 badf2026 badf1100 badf1100 badf1100 badf1100
    00500d00 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500d10 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500d14 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500d18 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500d1c 00000000 00000000 00000000 badf2026 badf1100 badf1100 badf1100 badf1100
    00500d20 ff000004 ff000004 ff000004 badf2026 badf1100 badf1100 badf1100 badf1100
--- pcie/gen2 probe (field round 3 union: cmp50hx patch04 + cmpunlocker 0007 + bar1 + L2) ---
  LNKCAP             0x00088084= 0x00453d03
  LNKCTL_LNKSTA      0x00088088= 0x11010140
  LNKCAP2            0x000880a4= 0x0180001e
  LNKCTL2_LNKSTA2    0x000880a8= 0x001f0003
  PRIV_MISC_1        0x0008841c= 0x20b60500
  VSEC_DEVICE        0x0008860c= 0x00001801
  VSEC_HIERARCHY     0x00088610= 0x00001001
  XVE_OVR_LTSSM      0x0008872c= 0x00000000 [no kick latched]
  XVE_B_PLM          0x00088ab4= 0xffffff8f (closed (stock))
  XVE_D0_PLM         0x00088fe8= 0xffffffcf (closed (non-standard); vs 0xffffff8f +0x40 -0x0 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XVE_D4_PLM         0x00088fec= 0xffffffcf (closed (non-standard); vs 0xffffff8f +0x40 -0x0 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XVE_D8_PLM         0x00088ff0= 0xffffffcf (closed (non-standard); vs 0xffffff8f +0x40 -0x0 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XVE_C_PLM          0x00088ff8= 0xffffff8f (closed (stock))
  LINK_CONFIG_0      0x0008c040= 0x800c5800
  PL_LINK_RATE       0x0008c1c0= 0x00130000 [rate_sel=1(Gen2=2) bit20_latch=1 bit16_latch=1 - latch set: 0x8872c=6 kick would adopt locked set / burn one-shot (D3->D0 first)]
  CYA_0_DISG2        0x0008c2c0= 0x00002000
  XP3G_STATUS0       0x0008e100= 0x00000001
  XP3G_STATUS3       0x0008e10c= 0x10a80000
  XP3G_OVR0          0x0008e110= 0x00000000
  XP3G_OVR3          0x0008e11c= 0x00000000
  XP3G_VAL0          0x0008e120= 0x00000000
  XP3G_VAL3          0x0008e12c= 0x00000000
  XP3G_PLM0          0x0008e1b0= 0xffffff8f (closed (stock))
  XP3G_PLM4          0x0008e1b4= 0xffffffcf
  XP3G_PLM8          0x0008e1b8= 0xffffffcf
  XP3G_PLMC          0x0008e1bc= 0xffffffcf
  OPT_GPC_DISABLE    0x00820350= 0x00000001
  OPT_MAGIC          0x00820520= 0x10a80000
  OPT_GEN23          0x0082057c= 0x00000000
  OPT_GEN3           0x00820580= 0x00000000
  L2_CANDIDATE       0x00821200= 0x000000ff
  L2_SW_MASK         0x00822080= 0x00000000
  L2_EFF_MASK        0x00822900= 0x000000ff
  note: XP3G_VAL3 (0x00000000) vs XP3G_STATUS3/PCIE_MAGIC_D (0x10a80000) - differ (TU106 Gen2 clamp recipe uses VAL3 := this card's STATUS3 value)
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
 0x0000003f 0x00000001 0x00000001 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
--- ampere/ada FEAT sweep (M1 cluster) ---
         0x00823800 0x00823808 0x0082380c 0x00823810 0x00823814 0x00823824 0x00823828 0x0082382c 0x00823b00
   value 0xffffff8f 0x00000283 0x00888888 0x002aaaaa 0x00000233 0x00000000 0x00000000 0x00000008 0x00004b8f
  QUADRO 0x00823808=0x00000283 [request: smooth=C3(ovr=off) poly=QUADRO(ovr=ON) twosided=C2(ovr=off) tfq=off(ovr=off) ttu=off(ovr=off)]  READOUT_0 0x00823814=0x00000233 [smooth=C3 poly=QUADRO twosided=C3 tfq=off ttu=ON]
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
  0x009a0168=0x82006bcf  0x009a03f0=0xbadf5040
  0x009a0554=0xffffffcf  0x009a0bfc=0x04013a3e
  0x00100b10=0xffffff8f  0x00100b38=0xffffff8f
  0x00100b84=0xffffff88  0x00100b9c=0xffffffcf
  FUSE_OPT_FEATURE_OVR   0x008203f0= 0x00000000
  FUSE_VER               0x00824140= 0x00000003
--- ga100 vfi dictionary (kate-land/ga100vfi; read-only, cross-die probe) ---
  fusectl    FUSECTRL                   0x00820000= 0xe0040000
  fusectl    FUSEADDR                   0x00820004= 0x0000023f
  fusectl    EN_SW_OVERRIDE             0x00820040= 0x00000001
  fusectl    FUSEDEBUG                  0x00820060= 0x00000000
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
  speed-sel  SM_SPEED_SELECT_IMLA2      0x008207e4= 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA3      0x008207e8= 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA4      0x008207ec= 0x00000001
  status-opt STAT_HALF_FBPA             0x00820c00= 0x00000000
  status-opt STAT_DISPLAY               0x00820c04= 0x00000000
  status-opt STAT_DISP_HEAD             0x00820c08= 0x00000000
  status-opt STAT_NVJPG                 0x00820c0c= 0x00000001
  status-opt STAT_HALF_LTC              0x00820c10= 0x00000000
  status-opt STAT_FBIO                  0x00820c14= 0x00000001
  status-opt STAT_FBPA                  0x00820c18= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_GPC                   0x00820c1c= 0x00000001
  status-opt STAT_PERLINK               0x00820c20= 0x00000000
  status-opt STAT_NVDEC                 0x00820c24= 0x00000002
  status-opt STAT_SEC                   0x00820c28= 0x00000000
  status-opt STAT_PCIE_LANE             0x00820c2c= 0x00000000
  status-opt STAT_SPARE_FS              0x00820c30= 0x00000001
  status-opt STAT_FB_CONFIG             0x00820c34= 0x00000000
  status-opt STAT_FBP                   0x00820d38= 0x00000001
  status-opt STAT_NVENC                 0x00820d68= 0x00000000
  status-opt STAT_GC6_ISLAND            0x00820d6c= 0x00000000
  status-opt STAT_NVLINK                0x00820db8= 0x00000001
  status-opt STAT_SYS_PIPE              0x00820e30= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_OFA                   0x00820e34= 0x00000000
  opt-dis    FBIO_DISABLE               0x0082036c= 0x00000001
  opt-dis    FBIO_DEFECTIVE             0x008205d4= 0x00000000
  opt-dis    FBPA_DISABLE               0x00820368= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBPA_DEFECTIVE             0x008205d0= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBP_DISABLE                0x00820364= 0x00000001
  opt-dis    FBP_DEFECTIVE              0x008205cc= 0x00000000
  opt-dis    PES_DISABLE                0x00820690= 0x00000007
  opt-dis    PES_DEFECTIVE              0x00820698= 0x00000000
  opt-dis    ROP_L2_DISABLE             0x008202c4= 0x00000003
  opt-dis    ROP_L2_DEFECTIVE           0x008205e8= 0x00000002
  opt-dis    NVDEC_DISABLE              0x00820378= 0x00000002
  opt-dis    NVDEC_DEFECTIVE            0x008205e0= 0x00000000
  opt-dis    NVENC_DISABLE              0x00820414= 0x00000000
  opt-dis    NVENC_DEFECTIVE            0x008205dc= 0x00000000
  opt-dis    NVJPG_DISABLE              0x00820370= 0x00000000
  opt-dis    NVJPG_DEFECTIVE            0x008205bc= 0x00000000
  opt-dis    OFA_DISABLE                0x008202d8= 0x00000000
  opt-dis    OFA_DEFECTIVE              0x008202f0= 0x00000000
  opt-dis    NVLINK_DISABLE             0x00820684= 0x00000001
  opt-dis    NVLINK_DEFECTIVE           0x0082068c= 0x00000000
  opt-dis    SYS_PIPE_DISABLE           0x008203a4= 0x00000000
  opt-dis    SYS_PIPE_DEFECTIVE         0x008203ac= 0x00000000
  opt-dis    DISPLAY_DISABLE            0x0082037c= 0x00000000
  opt-dis    DISPLAY_DEFECTIVE          0x008205d8= 0x00000000
  opt-dis    DISP_HEAD_DISABLE          0x00820418= 0x00000000
  opt-dis    PCIE_LANE_DISABLE          0x00820394= 0x00000000
  opt-dis    PCIE_LANE_DEFECTIVE        0x008205e4= 0x00000000
  opt-dis    PERLINK_DISABLE            0x008207f0= 0x00000000
  opt-dis    SEC_DISABLE                0x008204fc= 0x00000000
  opt-dis    GC6_ISLAND_DISABLE         0x00820568= 0x00000000
  opt-dis    HALF_FBPA_ENABLE           0x0082049c= 0x00000000
  opt-dis    HALF_LTC_ENABLE            0x0082060c= 0x00000000
  opt-dis    FB_CONFIG                  0x00820328= 0x00000000
  opt-dis    GEN3_SPEED_DISABLE         0x00820250= 0x00000000
  opt-dis    OPT_PCIE_BOOT_GEN23_DISABLE 0x0082057c= 0x00000000
  opt-dis    OPT_PCIE_BOOT_GEN3_DISABLE 0x00820580= 0x00000000
  devid      PCIE_DEVIDA                0x008204d8= 0x00002216
  devid      PCIE_DEVIDB                0x0082056c= 0x00002256
  devid      PCIE_MAGIC_A               0x00820558= 0x00000001
  devid      PCIE_MAGIC_B               0x00820518= 0x00000000
  devid      PCIE_MAGIC_C               0x0082051c= 0x0001fbe0
  devid      PCIE_MAGIC_D               0x00820520= 0x10a80000
  tpc-def    TPC_GPC0_DEFECTIVE         0x008205c8= 0x00000000
  tpc-def    TPC_GPC1_DEFECTIVE         0x00820508= 0x00000000
  tpc-def    TPC_GPC2_DEFECTIVE         0x0082050c= 0x00000000
  tpc-def    TPC_GPC3_DEFECTIVE         0x00820514= 0x00000000
  tpc-def    TPC_GPC4_DEFECTIVE         0x00820564= 0x00000000
  tpc-def    TPC_GPC5_DEFECTIVE         0x008205ac= 0x00000000
  tpc-def    TPC_GPC6_DEFECTIVE         0x00820b84= 0x00000000
  tpc-def    TPC_GPC7_DEFECTIVE         0x00820b80= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FBP_DISABLE_CP             0x00820234= 0x00000000
  cp-shadow  GPC_DISABLE_CP             0x0082022c= 0x00000000
  cp-shadow  TPC_GPC0_DISABLE_CP        0x00820230= 0x00000000
  cp-shadow  TPC_GPC1_DISABLE_CP        0x00820504= 0x00000000
  cp-shadow  TPC_GPC2_DISABLE_CP        0x008205f4= 0x00000000
  cp-shadow  TPC_GPC3_DISABLE_CP        0x008205a0= 0x00000000
  cp-shadow  TPC_GPC4_DISABLE_CP        0x008204c4= 0x00000000
  cp-shadow  TPC_GPC5_DISABLE_CP        0x008204cc= 0x00000000
  cp-shadow  TPC_GPC6_DISABLE_CP        0x00820b8c= 0x00000000
  cp-shadow  TPC_GPC7_DISABLE_CP        0x00820b88= 0xbadf5040 [PRIV_VIOLATION]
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
  cp-shadow  SYS_PIPE_DISABLE_CP        0x008203a8= 0x00000001
  cp-shadow  PES_DISABLE_CP             0x00820694= 0x00000000
  cp-shadow  NVLINK_DISABLE_CP          0x00820688= 0x00000000
  cp-shadow  FB_CONFIG_CP_ANCHOR        0x00820328= 0x00000000
  GOLDILOCKS GA10x profile (window 3/4): read-only, GA102 bench-derived, unvalidated on this die
    [--] DSOV bit0 == 0 (0x00000001 bit0=1)
    [ok] CRC_STATUS bits[7:4] == 5 (0x00004555 H0=0x5)
    [ok] PLM_FUSECTRL == 0xffffffff (0xffffffff)
    [ok] FUSECTRL idle (state=4, cmd=0) (0xe0040000 state=4 cmd=0)
    burn readiness: 3/17 (only meaningful once the window is met)
    [ok] row0/1 security alias clear (DEBUG_FEAT_SW_OVR_EN=0x00000000 mask=0x1)
    [--] row0/1 security alias clear (PRIV_SEC_EN=0x00000001 mask=0x1)
    [--] row0/1 security alias clear (SECURE_PRI_SRC_ISO_EN=0x00000001 mask=0x1)
    [--] row0/1 security alias clear (PRIVKEY_ACC_DIS=0x00000004 mask=0x7)
    [--] row0/1 security alias clear (SFK_ACC_DIS=0x00000001 mask=0x1)
    [--] row0/1 security alias clear (SECURE_PMU_DEBUG_DIS=0x00000001 mask=0x1)
    [--] row0/1 security alias clear (SECURE_SECENG_DEBUG_DIS=0x00000001 mask=0x1)
    [--] row0/1 security alias clear (SECURE_NVDEC_DEBUG_DIS=0x00000001 mask=0x1)
    [--] row0/1 security alias clear (SECURE_MINION_DEBUG_DIS=0x00000001 mask=0x1)
    [--] row0/1 security alias clear (SECURE_GSP_DEBUG_DIS=0x00000001 mask=0x1)
    [--] row0/1 security alias clear (HDCP_RAM_ACCESS_DIS=0x00000001 mask=0x1)
    [ok] row0/1 security alias clear (DEBUG_SW_OVR_EN=0x00000000 mask=0x1)
    [ok] row0/1 security alias clear (XV2CLK_RETIME_DIS=0x00000000 mask=0x1)
    [--] row0/1 security alias clear (SECURE_FUSE_RESENSE_DIS=0x00000001 mask=0x1)
    [--] row0/1 security alias clear (SECURE_XUSB_DEBUG_DIS=0x00000001 mask=0x1)
    [--] WDATA_WR_SECURE bit0 == 0 (0x00000001 bit0=1)
    [--] SBFE bit0 == 0 (0x00000001 bit0=1)
    note: offsets from a GA102 stock bench line (read-only, single line); this is the VFI glitch-state signature, not a write recipe - readback remains the only success criterion
  PES_GPC        0x00820dbc 0x00000007 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  PES_GPC        0x00820ddc 0x00000000 0x00000000 0x00000000 0x00000000
  LTC_FBP        0x00820d70 0x00000003 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  LTC_FBP        0x00820d90 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC        0x00820c38 0x0000003f 0x00000001 0x00000001 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC        0x00820c58 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC        0x00820c78 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC        0x00820c98 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_DIS        0x00820760 0x0000003f 0x00000001 0x00000001 0x00000000 0x00000000 0x00000000 0x00000000 0xbadf5040
  TPC_DIS        0x00820780 0xbadf5040 0xbadf5040 0x00000000 0x00000000
  TPC_RECFG_G100 0x00820788 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00010301 0x00000004
  TPC_RECFG_G100 0x008207a8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_RECFG_ADA  0x00822800 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_RECFG_ADA  0x00822820 0x00000000 0x00000000 0x00000000 0x00000000
  ROP_GPC_ADA    0x00822880 0x00000003 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  ROP_GPC_ADA    0x008228a0 0x00000000 0x00000000 0x00000000 0x00000000
  CAPABILITY (fuse-domain): SM enabled=68 die-full=84 delta=16 [34 TPC on, 8 off; STATUS bit set = TPC fused off; SS unlock does not add SMs]
  --- i237 disassembly round (595.44.15-sourced; read-only) ---
  CLK_TRIMS (10-bit words: bits[5:0] signed-6 temp, bits[9:6] signed-4 volt)
    0x008213a0 = 0x00000000 temp=+0 volt=+0
    0x008213a4 = 0x00000000 temp=+0 volt=+0
    0x008213a8 = 0x00000000 temp=+0 volt=+0
    0x008213ac = 0x00000000 temp=+0 volt=+0
    0x008213b0 = 0x00000000 temp=+0 volt=+0
    0x008213b4 = 0x00000000 temp=+0 volt=+0
    0x008213b8 = 0x00000000 temp=+0 volt=+0
  OVR_PAIRS  0x00822148 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822168 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822188 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x008221a8 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x008221c8 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x008221e8 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822300 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822320 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822340 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822360 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822380 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x008223a0 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x008223c0 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x008223e0 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822400 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822420 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
  OVR_PAIRS  0x00822440 d=0xbadf5040 c=0xbadf5040
  L2_FBP (fbp=0..5; cand 0x821200+4f / sw 0x822080+4f / eff 0x822900+4f; pred = active-LTC walk over LTC_FBP enable bits, disabled slot nibble 0xf)
    FBP[0] 0x00821200 cand=0x000000ff sw=0x00000000 eff=0x000000ff pred=0xff cand=pack eff=pack
    FBP[1] 0x00821204 cand=0x00000000 sw=0x00000000 eff=0x00000000 pred=0x00 cand=pack eff=pack
    FBP[2] 0x00821208 cand=0x00000000 sw=0x00000000 eff=0x00000000 pred=0x00 cand=pack eff=pack
    FBP[3] 0x0082120c cand=0x00000000 sw=0x00000000 eff=0x00000000 pred=0x00 cand=pack eff=pack
    FBP[4] 0x00821210 cand=0x00000000 sw=0x00000000 eff=0x00000000 pred=0x00 cand=pack eff=pack
    FBP[5] 0x00821214 cand=0x00000000 sw=0x00000000 eff=0x00000000 pred=0x00 cand=pack eff=pack
  L2_CP_FBP 0x821220+4f (per-FBP slice chip-probe disable copy): 0x00000010 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0xbadf5040 0xbadf5040
  L2_DEF_FBP 0x821240+4f (per-FBP slice-defect bank, candidate): 0x000000f0 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0xbadf5040 0xbadf5040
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
    0x008211e0 0x00000800 0x00000000 0x00000049 0x00000041 0x00000041 0x00000041 0x00000041 0x00000000
    0x00821200 0x000000ff 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0xbadf5040 0xbadf5040
    0x00821220 0x00000010 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0xbadf5040 0xbadf5040
    0x00821240 0x000000f0
  APP08_SRC_A (0x00821480..0x00821584, 66 words)
    0x00821480 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x008214a0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x008214c0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x008214e0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821500 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821520 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821540 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821560 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821580 0xbadf5040 0xbadf5040
  APP08_SRC_B (0x00822a48..0x00822c44, 128 words)
    0x00822a48 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822a68 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822a88 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822aa8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822ac8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822ae8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822b08 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822b28 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822b48 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822b68 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822b88 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822ba8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822bc8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822be8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822c08 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00822c28 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  PLM_PL0_WE 0x008200f8 = 0xffffffff bit4=1 (FUSECTRL_PLM bit4; 1=host-level writes enabled)
  APP08_GATE_Q1 0x008203f4 = 0x00000000 bit0=0 (OBJFUSE query 0xff000001; retail 0)
  APP08_GATE_Q5 0x008204e4 = 0x00000001 bit0=1 (OBJFUSE query 0xff000005; retail 1)
  APP08_HELPER_944C = BLOCK ((q1&1)!=0 || (q5&1)==0)
  PLM_PL2_WE 0x00823b24 = 0xbadf5040 bit6=? (VBIOS app08 gate)
  PLM_PL2_WE 0x00823b28 = 0xbadf5040 bit6=? (VBIOS app08 gate)
  APP08_WRITE_GATE = CLOSED (PL2 pair bit6=1/1 + helper 0x944c; DMEM8[0x646]/[0x64d] are ROM-internal)
  --- ga100-ff-tools cross round (kprinssu map; read-only) ---
  IFF_RECORD 0x00820050 = 0x023f021e rows=542..575 (576 rows; GA100 domain 222..511 - consumer dies extend ; == FUSE_ADDR)
  MAGIC_D_BITS 0x00820520 = 0x10a80000 bit21(app08 target)=1 bit25(gen4 restriction)=0
  LTS_L2SLICE (per-LTC 4-bit slice mask = (~val>>10)&0xf; flat 0x14002c + 0x2000*K)
    LTC[ 0] 0x0014002c = 0x00000044 slices=1111 (4/4)
    LTC[ 1] 0x0014202c = 0x00000044 slices=1111 (4/4)
    LTC[ 2] 0x0014402c = 0x00000044 slices=1111 (4/4)
    LTC[ 3] 0x0014602c = 0x00000044 slices=1111 (4/4)
    LTC[ 4] 0x0014802c = 0x00000044 slices=1111 (4/4)
    LTC[ 5] 0x0014a02c = 0x00000044 slices=1111 (4/4)
    LTC[ 6] 0x0014c02c = 0x00000044 slices=1111 (4/4)
    LTC[ 7] 0x0014e02c = 0x00000044 slices=1111 (4/4)
    LTC[ 8] 0x0015002c = 0x00000044 slices=1111 (4/4)
    LTC[ 9] 0x0015202c = 0x00000044 slices=1111 (4/4)
    LTC[10] 0x0015402c = 0xbadf203a [FLOORSWEPT]
    LTC[11] 0x0015602c = 0xbadf203b [FLOORSWEPT]
    BCAST     0x0017e02c = 0x00000044 slices=1111 (4/4)
    LTCNT_LO  0x0017e000 = 0x0000000a ltcnt=10
    LTCNT_HI  0x0017e27c = 0x0a80000a ltcnt=10
    LTCNT_SRC 0x0012006c = 0x0000000a ltcnt=10
  note: ga100 offsets, NV_FUSE_OPT_ prefix dropped; badf5040 = word exists behind a PLM,
  plain value = read it with GA100 semantics, ffffffff/badf1100 = not decoded here (AD10x fuse-PLM relocation precedent)
--- turing mirror probe (0x820xxx vs -0x800000 vs -0x7FF000; open-questions #13) ---
  word                          0x820xxx     -0x800000     -0x7FF000
  FUSECTRL                    0xe0040000    0xbadf5040    0xffffffcf
  EN_SW_OVERRIDE              0x00000001    0x20000000    0xffffffff
  FUSEDEBUG                   0x00000000    0x00000000    0xffffffcf
  CRC_STATUS                  0x00004555    0xc0001658    0xffffffcf
  FUSEWDATA_PLM               0xffffff8f    0x00010000    0xbadf1002
  FUSECTRL_PLM                0xffffffff    0x00000000    0xbadf1002
  FUSEOPT_PLM                 0xffffffff    0x310581f0    0xbadf1002
  DEBUG_FEAT_SW_OVR_EN        0x00000000    0xbadf5720    0xbadf1002
  SM_SPEED_SELECT_DP          0x00000000    0x22582245    0x00000000
  PRIVKEY_ACC_DIS             0x00000004    0xffffff8f    0xbadf1002
  OPT_GPC_DISABLE             0x00000001    0xbadf5040    0xbadf1002
  WDATA_WR_SECURE             0x00000001    0xbadf5040    0x00000039
  OPT_GPC_DEFECTIVE           0x00000000    0xbadf5108    0xbadf1002
  STAT_GPC                    0x00000001    0xbadf5040    0xbadf1002
  STAT_TPC_GPC0               0x0000003f    0xbadf5040    0xbadf1002
  SBFE                        0x00000003    0xbadf1002    0xbadf1100
  note: mirror == primary means a bit-23 alias (both addresses valid); mirror badf while
  primary is plain means 0x820xxx exclusive; different plain values in two columns = two live banks
--- topology (GR_TOPO / PTOP / PRI ringmaster; read-only) ---
  GR_TOPO_409604 0x00409604 = 0x0a050006 (gpc_count=6 bits[4:0], rop_partitions=5 bits[20:16], fbio_slots=10 byte3, byte1=0x00 raw; anchors 06030005/08040003/08040006)
  PTOP topology 0x00022430 / 0x00022434 = GPC=7 (raw=0x00000007) TPC/GPC=6 (raw=0x00000006)
  DIE topology: GA102 = 7 GPC x 6 TPC x 2 SM (7 GPC slots; source=die table)
  STATUS_OPT_GPC 0x00820c1c = 0x00000001 disabled_mask=0x1 active_mask=0x7e active_gpc=6/7 (full-die slots)
  GPC fuse masks: OPT_GPC_DISABLE 0x00820350 = 0x00000001   OPT_GPC_DEFECTIVE 0x008205c4 = 0x00000000
  PRI ringmaster (0x0012xxxx; field decode from nvgpu PRI ringmaster hwref; badf bucketed):
    RING_ENUM_GPC 0x00120078 = 0x00000006 count=6    RING_ENUM_FBP 0x00120074 = 0x00000005 count=5
    RING_ENUM_LTC 0x0012006c = 0x0000000a count=10 (L2)    RING_ENUM_SYS 0x00120070 = 0x00100001 count=1 c_count=1
    RING_GLOBAL_CTL 0x00120060 = 0x00000000 ring_reset=0 (DEASSERTED)
    RING_COMMAND 0x0012004c = 0x00000000 cmd=0 (NO_CMD) bc_grp=0 (ALL)
    RING_START_RESULTS 0x00120050 = 0x00000001 connectivity=1 (PASS)
    RING_INTERRUPT_STATUS0 0x00120058 = 0x00000000 faults=none
    RING_INTERRUPT_STATUS1 0x0012005c = 0x00000000 gbl_write_err_gpc=0x00000000 gpc_bits=none
    RING_PRIV_LEVEL_MASK   0x001200a4 = 0xffffff8f read_prot=0xf write_prot=0x8 rd_viol=1 wr_viol=1 src_rd_ctrl=1 src_wr_ctrl=1 src_en=0xfffff (closed (stock))
    RING_RESET_PLM         0x001200a0 = 0xffffff8f read_prot=0xf write_prot=0x8 rd_viol=1 wr_viol=1 src_rd_ctrl=1 src_wr_ctrl=1 src_en=0xfffff (closed (stock))
    RING_DEBUG 0x00120068 = 0x00000000 gpc_rs_map_status=0x000 (INVALID) rs_map_state=0 (INVALID) rs_map_timeout=0
    GPC_RS_MAP 0x001200c0..0x001200ec (12 entries): nonzero=0/12 readable=7/12 unreadable=5/12 [PRIV_VIOLATION x5] idx=[7, 8, 9, 10, 11]
  GR_GPC_WINDOW 0x00502608+0x8000*g (dense active-GPC unit index per nvdriver; UNITS low5=TPC_COUNT bits[4:0], bits[20:16]=UNK_ZCULL_COUNT; +0x0c RED_SWITCH; +0x10 MYINDEX/GPCID; read-only):
     unit0->GPC1  UNITS 0x00502608=0x00440005 tpc=5 w4=4  RED_SWITCH 0x00502614=0x00000a20 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1  MYINDEX/GPCID 0x00502618=0x00000000
     unit1->GPC2  UNITS 0x0050a608=0x00440005 tpc=5 w4=4  RED_SWITCH 0x0050a614=0x00000a20 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1  MYINDEX/GPCID 0x0050a618=0x00000101
     unit2->GPC3  UNITS 0x00512608=0x00440006 tpc=6 w4=4  RED_SWITCH 0x00512614=0x00000a20 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1  MYINDEX/GPCID 0x00512618=0x00000202
     unit3->GPC4  UNITS 0x0051a608=0x00440006 tpc=6 w4=4  RED_SWITCH 0x0051a614=0x00000a20 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1  MYINDEX/GPCID 0x0051a618=0x00000303
     unit4->GPC5  UNITS 0x00522608=0x00440006 tpc=6 w4=4  RED_SWITCH 0x00522614=0x00000a20 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1  MYINDEX/GPCID 0x00522618=0x00000404
     unit5->GPC6  UNITS 0x0052a608=0x00440006 tpc=6 w4=4  RED_SWITCH 0x0052a614=0x00000a20 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1  MYINDEX/GPCID 0x0052a618=0x00000505
  GR_UNIT_TPC sum=34 (readable 6/6 GPCs)  STATUS_OPT_TPC_GPC active=34/42 (MATCH)
  TOPO NOTE: GR gpc_count=6 matches STATUS_OPT_GPC active GPC count=6/7 (disabled mask 0x1); below PTOP full-die GPC count=7 as expected for disabled GPC slots
  TOPO NOTE: GR_GPC_WINDOW units are dense over active GPCs (0..6); mapped via STATUS_OPT_GPC active_mask=0x7e (unit0->GPC1,unit1->GPC2,unit2->GPC3,unit3->GPC4,unit4->GPC5,unit5->GPC6)
  TOPO CHECK: no explicit conflict among readable fields (see notes for skipped checks)
--- ampere/ada/hopper one-shot GPC/TPC check (read-only) ---
  [FAIL] SS: FEAT_PLM=0xffffff8f SS0=0x16715043 SS1=0x00000006 READOUT_1=0x00400080
  FUSE state: EN_SW_OVERRIDE(0x820040)=0x00000001 OPT_FEATURE_FUSES_OVERRIDE_DISABLE(0x8203f0)=0x00000000 FUSECTRL=0xe0040000 FUSEADDR=0x0000023f
  FUSE PLM: FUSEWDATA(0x8200f4)=0xffffff8f (closed (stock)) FUSECTRL(0x8200f8)=0xffffffff (OPEN) FUSEOPT/FUSE_SS(0x8200fc)=0xffffffff (OPEN)
  FUSE PLM block 0x8200d0..0x8200f0 (9 OPTB words; per-word guards mostly undocumented, raw read-only):
    0x008200d0=0xffffff8f (closed (stock)) 0x008200d4=0xfffffffc (closed (stock variant)) 0x008200d8=0xffffff8f (closed (stock)) 0x008200dc=0xffffff8f (closed (stock))
    0x008200e0=0xffffff8f (closed (stock)) 0x008200e4=0xffffff8f (closed (stock)) 0x008200e8=0xfffffffc (closed (stock variant)) 0x008200ec=0xfffffffc (closed (stock variant))
    0x008200f0=0xfffffffc (closed (stock variant))
--- tpc (per-GPC floorsweep; die-aware; STATUS bit n = TPC n of that GPC fused OFF; read-only) ---
  TPC die: GA102 (PMC_BOOT_0=0xb72000a1 die=0xb72; 7 GPC x 6 TPC x 2 SM = 42 TPC / 84 SM full die)
      STATUS=[0x0000003f, 0x00000001, 0x00000001, 0x00000000, 0x00000000, 0x00000000, 0x00000000] OPT=[0x0000003f, 0x00000001, 0x00000001, 0x00000000, 0x00000000, 0x00000000, 0x00000000] CTRL=[0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000] STAT_GPC=0x00000001
      DEFECTIVE=[0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000] DISABLE_CP=[0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000]
      RECONF=[0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00010301] OVR=[0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000]
      OPT_GPC_DISABLE=0x00000001 (bit per GPC)  OPT_GPC_DEFECTIVE=0x00000000 (bit per GPC)
      layers: STATUS = OPT | (RECONF & ~OVR) | CTRL. Orange REC requires readable planes and clear OPT/CTRL bits. See TPC_RECFG_G100 (0x820788+4g; live GPC0/1 RECONF on Ada) + Ada GPC6..11 remapped to 0x820B94/0x821218/0x82121C/0x821238/0x82123C/0x82125C + RECONF-cancel OVR island 0x820A40+4g; TPC_RECFG_ADA (0x822800+4g) is the Ada RPR RECONFIG RAM
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
  GPC0  [OFF] [OFF] [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  GPC1  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC2  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC3  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC4  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC5  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC6  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  total: 34/42 TPC active = 68/84 SM (GA102: 7 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 2 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF, 6 TPC in GPC-disabled rows
  cells: [ ON]=active TPC, [OFF]=fuse/OPT/CTRL or unknown (yellow), [REC]=RECONF cut (orange), [DEF]=OPT_TPC_DEFECTIVE|DISABLE_CP protected defect (red; orange brackets if RECONF also active), [?? ]=unreadable badf status (red)
  bank A 0x008203a0..: 0x00000001 0x00000000 0x00000001 0x00000000 0x00000000 0xbadf5040 0x00000000 0x00000600
  bank B 0x008205c0.. (+4 = OPT_GPC_DEFECTIVE above): 0x00000001 0x00000000 0x00000000 0x00000000 0xbadf5040 0x00000000 0x00000000 0x00000000
  verdict: 34/42 TPC active = 68/84 SM; 2 fuse/OFF, 0 RECONF, 0 DEF (protected), 6 in GPC-disabled rows
  candidate note: 2 TPC(s) are STATUS-off with no DEF/CP marker (2 fuse/OFF yellow, 0 RECONF orange) - surface candidates for an OPT/OVR experiment (read-only scan; DEFECT=0 is not a defect-free certificate, write path out of scope)
  [PASS] TPC scan: active=34/42 TPC = 68/84 SM (GA102; 7 GPC x 6 TPC x 2 SM)
  experimentability: 2 OFF candidate(s) [2 fuse/OFF yellow, 0 RECONF orange], 0 DEF protected, 6 TPC in GPC-disabled rows, 0 DEF/CP-unmapped
      OFF = STATUS-off TPC with no DEF/CP marker -> candidate surface; read-only verdict, no write path in scope (DEFECT=0 is not a defect-free certificate)
  [PASS] ReBAR: BAR1 base=0x4000000000 aperture=16384 MiB live_idx=14 (0xbc0=0x00000e01 cap_idx=14/14)
VERDICT [ampere]: NOT_UNLOCKED
CANARY: cleared + SS gone - a reset hit this boot after the EFI handoff (expected anonymous relock)
driver service removed (remove-when-done)
```

</details>


### 限制条件与相关记录 / Limitations and related reports

The latest diagnostics confirm my previous SSDiag v0.8.24 findings, with improved classification of individual TPC cuts and the entirely disabled GPC0.

The theoretical full-die potential is **84 SMs / 10,752 CUDA cores (+23.53%)**, assuming all disabled units can be recovered and are functional. The absence of defect markers does not guarantee functional silicon, and the fuse-resense restrictions remain active.

Related research: #368, #601.

I'm willing to participate in future controlled experimental testing, provide additional diagnostic dumps, and perform stability and gaming performance comparisons.

Thanks for your continued work on Ampere support!
