# Issue #546 comments

## Comment 1 — @micnorian14 — 2027-01-01T03:01:41Z — [8271670297](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/546#issuecomment-8271670297)

<details><summary>ssdiag-full.post.txt (full read-only dump, trimmed)</summary>

```text
===== ssdiag inventory v0.9.14 (read-only; no admin, no driver) =====
OS:      Windows 10 22H2 build 19045.7943
CPU:     AMD Ryzen 5 5600X 6-Core Processor              (family 25 model 0x21 stepping 0, 6 cores / 12 threads)
BOARD:   System manufacturer System Product Name (board: ASUSTeK COMPUTER INC. TUF GAMING X570-PLUS (WI-FI))
BIOS:    4408 (10/28/2022)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 32678 MiB physical, 4 SMBIOS slots
PCI DEV: AMD Radeon RX 6500 XT (1002:743f)
PCI DEV: NVIDIA GeForce RTX 5070 Ti (10de:2c05)
GPU 1: NVIDIA GeForce RTX 5070 Ti
GPU 1 PCI: 10de:2c05 SUBSYS 143C196E BDF 0d:00.0
GPU 1 family: outside the tu10x/ga10x/ad10x families - OUT-OF-SCOPE
GPU 1 VBIOS: 98.03.58.00.23 (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3; caps=0x00000089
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
transport: pmxdrv
1 NVIDIA GPU function(s) discovered
===== GPU 1/1: PCI\VEN_10DE&DEV_2C05&SUBSYS_143C196E&REV_A1\[REDACTED-INSTANCE] =====
ranges:
  f8000000-fbffffff (64 MiB)
  7800000000-7bffffffff (16384 MiB)
  7c12000000-7c13ffffff (32 MiB)
config-space ReBAR (bus 13 dev 0 fn 0): cap @0x0134 - 1 resizable BAR(s)
  BAR1 supported [16G/8G/4G/2G/1G/512M/256M/128M/64M] current 16384 MiB (size_idx 14)
config-space link caps (bus 13 dev 0 fn 0): LnkCap max Gen5 x16 | LnkSta Gen4 x16 | LnkCap2 [Gen1,Gen2,Gen3,Gen4,Gen5] | LnkCtl2 TLS Gen5 | raw lnkcap=0x0047f905 lnkctl/sta=0x11040040 lnkcap2=0x0180003e lnkctl2/sta2=0x001e0005
  ECAM[diag] 0d:00.0 ID=0x2c0510de CMD=0x0407(MEM=1 BME=1) STA=0x0010 CLASS=0x0300 BAR0=0xf8000000(32b) PMCSR=0x0008(D0,NSR=1) LnkCtl=0x0040 LnkSta=0x1104
  ECAM[diag] upstream 00:03.1 ID=0x14831022 CMD=0x0407(MEM=1 BME=1) STA=0x0010 CLASS=0x0604 BAR0=0x00000000(32b) PMCSR=0x0000(D0,NSR=0) LnkCtl=0x0040 LnkSta=0x7104
config-space link caps (upstream port bus 0 dev 3 fn 1): LnkCap max Gen4 x16 DLLLARC+ | LnkSta Gen4 x16 | LnkCap2 [Gen1,Gen2,Gen3,Gen4] | LnkCtl2 TLS Gen4 | raw lnkcap=0x00737904 lnkctl/sta=0x71040040 lnkcap2=0x0180001e lnkctl2/sta2=0x001f0004
XVE-RESET (config 0x700): = 0x00000000 (no XVE reset-control window)
POWER: card PMCSR = D0 (0x0008)
POWER: card power data: caps=0x00000089 (PDCAP_D0_SUPPORTED,PDCAP_D3_SUPPORTED,PDCAP_WAKE_FROM_D3_SUPPORTED)
POWER: card power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3
POWER: power-data note: S4->D3 is hibernate full power-off; S3->D3 is the D3 target - rail loss when platform D3cold/_PR3 engages, not proven by this map alone
POWER: root port 00:03.1 VEN_1022&DEV_1483 PMCSR = D0 (0x0000) -> rail intact (only D3cold of the port runs _OFF)
POWER: RTD3 policy = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1 - EnableRuntimePowerManagement on the adapter driver key
PLATFORM-BRIDGE: 00:03.1 covers 0d-0d NP 0xf8000000-0xfc0fffff PF 0x7800000000-0x7c140fffff
PLATFORM-ACPI: static DSDT _CRS hint confidence=Medium pool - - static template only (no AML eval); hint only; ECAM bridge windows are authoritative
PLATFORM-OCCUPANCY: 34 allocated range(s) enumerated, 1 inside the pool (target BAR1 excluded)
PLATFORM-WINDOW: GPU 0d:00.0 BAR1 base 0x7800000000 live aperture 16384 MiB (size_idx 14); stock cap top 16384 MiB (size_idx 14)
PLATFORM-FIT: base factor 0x800000000 -> ceiling 16384 MiB (size_idx 14), fits=true manageable=true limit=None
PLATFORM-REBAR: GPU 0d:00.0 usable FB 16303 MiB (FB_SIZE_MIB 0x00003faf) needs_rebar=no (live BAR1 16384 MiB vs usable FB 16303 MiB; target pair 14/8 = 16384 MiB)
BAR0: f8000000
--- core/debug block ---
  PMC_BOOT_0             0x00000000= 0x1b3000a1
  PSTRAPS_SET0           0x00101000= 0x00400080
  PSTRAPS_SET1           0x0010100c= 0x02013000
  FB_SIZE_MIB            0x001183a4= 0x00003faf
  GFW_PLM                0x00118128= 0x00008b8f
  GFW_SCRATCH            0x00118234= 0x00000000
  BSI_SCRATCH15          0x001180fc= 0x0000216e
  VGA_WORKSPACE          0x00625f04= 0x00000001
  WPR2_LO                0x001fa824= 0x03fa4800
  WPR2_HI                0x001fa828= 0x03fad000
  MMU_PLM                0x001fa7c8= 0x0884cb8f
  MMU_LOCK_LO            0x001fa82c= 0x000ffff0
  MMU_LOCK_HI            0x001fa830= 0x00000000
  GSP_CPUCTL             0x00110100= 0xbadf5720 [BADF]
  GSP_EXCI               0x001100d0= 0xbadf5720 [BADF]
  SEC2_CPUCTL            0x00840100= 0x00000010
  SEC2_MBOX0             0x00840040= 0x2f346000
  SEC2_MBOX1             0x00840044= 0x94000008
  SEC2_EXCI              0x008400d0= 0xbadf5720 [BADF]
  FUSE_VER_DECODE        0x008241c0= 0x00000002
CANARY_A/B (loader-written)  = 0x00000000/0x00000000 -> cleared
  PSTRAPS: BAR1 index 0 = 64MiB   BAR0 = 16MiB   BAR3 = 2xBAR0   override_en = 0   LTC/FBP(PTOP 0x22450) = 2
  PTOP topology (0x22430/34/38/3c) GPC=7 TPC/GPC=6 FBP=4 FBPA=4
    topology: GB203: 7 GPC x 6 TPC x 2 SM = 42 TPC / 84 SM full die (die table)
  PDI (0x820344/48)      = <redacted chip PDI>
  FUSEPS18_CTRL          0x0011802c= 0xbadf5040 [PRIV_VIOLATION]
--- FEAT cluster (all mapped families, cross-visibility) ---
  turing 0x4096xx      PLM       0x00409650= 0x8087cbcf (closed (non-standard))
  turing 0x4096xx      QUADRO    0x00409654= 0xbadf5040 [PRIV_VIOLATION]
  turing 0x4096xx      ECC       0x00409658= 0xbadf5108 [BADF]
  turing 0x4096xx      ECC_1     0x0040965c= 0xfffffb88
  turing 0x4096xx      READOUT_0 0x00409660= 0xfffffbff [smooth=C3 poly=C3 twosided=C3 tfq=ON ttu=ON]
  turing 0x4096xx      SS0       0x00409664= 0xbadf5040 [. r4 . r5 ?7* ?5* 1/4* 1/8*]
  turing 0x4096xx      READOUT   0x00409668= 0xbadf5040 [PRIV_VIOLATION]
  turing 0x4096xx      SS1       0x0040966c= 0xbadf5040 [.]
  turing 0x4096xx      UNK_670   0x00409670= 0xbadf5040 [PRIV_VIOLATION]
  turing 0x4096xx      UNK_684   0x00409684= 0x00000000
  turing 0x4096xx      UNK_688   0x00409688= 0xffffffcf
  0x823xxx amp/ada/gb  PLM       0x00823804= 0xfffffb8f (closed (PL3-only writes))
  0x823xxx amp/ada/gb  SS0       0x0082381c= 0x13777066 [r6 r6 . r7 r7 r7 r3 r1]
  0x823xxx amp/ada/gb  SS1       0x00823820= 0x00003007 [r7]
  0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00c36180 [fields 0 0 3 0 3 3 0 3 0 - not rates]
--- ampere/ada FEAT tail (0x823830..0x823838 + PLM gates) ---
  GFX_SPEED_SELECT     0x00823830= 0x00000003 [raster=REDUCED_SPEED_128 override=FALSE]
  READOUT_3            0x00823834= 0x00000000 [gfx_raster=SLOW_DOWN memqual_poison=DIS]
  MEMQUAL              0x00823838= 0x00000001 [global_poison=EN override=FALSE]
  GFX_SPEED_PLM        0x00823b04= 0xfffffb8f (closed (PL3-only writes); vs 0xffffff8f +0x0 -0x400 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  MEMQUAL_PLM          0x00823b18= 0xfffffb8f (closed (PL3-only writes); vs 0xffffff8f +0x0 -0x400 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
--- blackwell fuse/aux block (read-only; selectors are fuse mirrors) ---
  TPC_CTRL (0x820838+4g, 12 GPCs): 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  FUSE_EN_SW_OVERRIDE        = 0x00000000
  FUSE_SS_PLM                = 0xfffffbff
  SECURE_FEAT_OVR_QUADRO_WR  = 0x00000002
  FUSE_SS_DP                 = 0x00000000
  FUSE_SS_FFMA               = 0x00000000
  FUSE_SS_FMLA16             = 0x00000000
  FUSE_SS_FMLA32             = 0x00000003
  FUSE_SS_IMLA0              = 0x00000000
  FUSE_SS_IMLA1              = 0x00000003
  FUSE_SS_IMLA2              = 0x00000003
  FUSE_SS_IMLA3              = 0x00000000
  FUSE_SS_IMLA4              = 0x00000003
  SM_ISSUE_RATE_MODIFIER     = 0x00000001
  SEC2_PLM                   = 0x00000b0f
  READOUT_1 fields (imla0 fmla16 fmla32 ffma imla1 imla2 imla3 imla4 DP) = 0 0 3 0 3 3 0 3 0
  note: on Blackwell selector 3 measures ~HALF rate, not the Ada 1/8 - trust the raw word, not the Ada rate law
  note: FUSE_EN_SW_OVERRIDE=0 gates CTRL_OPT floorsweep only; FUSE_FEAT_OVR_DIS=0 leaves the override path open; FUSE_SS_PLM is NOT the effective gate
--- family-specific lines (safe reads; badf on the wrong die is expected) ---
  ada 4-write     WPR_PLM                0x001fa7c4= 0x0884cb8f (closed (non-standard); vs 0xffffff8f +0x0 -0xf77b3400 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ada 4-write     WPR_CFG_PLM            0x001fa7cc= 0x00008b8f (closed (non-standard); vs 0xffffff8f +0x0 -0xffff7400 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ada 4-write     FBPA_PLM               0x009a0148= 0x80842bcf (closed (non-standard); vs 0xffffff8f +0x40 -0x7f7bd400 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ad1x 64g-bar1   AD1X_CYA               0x00088724= 0xbadf1100 [UNDECODED]
  ad1x 64g-bar1   AD1X_CFG               0x00088dcc= 0xbadf1100 [UNDECODED]
  ad1x 64g-bar1   AD1X_XVE_PLM           0x00088ff4= 0xbadf1100 (closed (non-standard); vs 0xffffff8f +0x0 -0x4520ee8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ad1x 64g-bar1   AD1X_BAR1_CAP_MIRROR   0x00088bbc= 0xbadf1100 [UNDECODED]
  ada fuse/tpc    FUSE_CTRL              0x00820000= 0xe0440100
  ada fuse/tpc    FUSE_ADDR              0x00820004= 0x00000000
  ada fuse/tpc    FUSE_REG_50            0x00820050= 0x0459043b
  ada fuse/tpc    FUSE_REG_54            0x00820054= 0x00000118
  ada fuse/tpc    FUSE_DEBUGCTRL         0x00820060= 0x00000000
  ada fuse/tpc    DISABLE_FUSE_PROG      0x0082007c= 0xbadf5040 [PRIV_VIOLATION]
  ada fuse/tpc    OPT_GPC_DISABLE        0x00820350= 0xbadf5040 [PRIV_VIOLATION]
  ada fuse/tpc    OPT_GPC_DEFECTIVE      0x008205c4= 0xbadf5040 [PRIV_VIOLATION]
  ada fuse/tpc    CTRL_OPT_9C8           0x008209c8= 0xbadf5040 [PRIV_VIOLATION]
--- gr_plan (PGRAPH planning plane per active GPC slot, stride 0x10000; Blackwell GB20x layout; read-only) ---
  note: word = base + 0x10000*slot (6 active GPC slot(s) via STATUS_OPT_GPC: slot0->GPC0, slot1->GPC1, slot2->GPC2, slot3->GPC4, slot4->GPC5, slot5->GPC6); STATUS_TPC/PES use physical GPC index (PES at 0x00822a78+4*gpc)
  (0x00820dbc is GA100/Ampere/Ada); 0x50xxxx/0x820c38 reads are the 621 gsp_ga10x HAL footprint
  (trace-only, not a consistency check).
  slot0(GPC0): UNITS 0x00502608=0x144418a5 tpc=5  STATUS_TPC 0x00820c38=0x000000c1  PES 0x00822a78=0x00000008  gate 0x00500420=0x80000000
  slot1(GPC1): UNITS 0x00512608=0x144418c6 tpc=6  STATUS_TPC 0x00820c3c=0x000000c0  PES 0x00822a7c=0x00000008  gate 0x00510420=0x80000000
  slot2(GPC2): UNITS 0x00522608=0x144418c6 tpc=6  STATUS_TPC 0x00820c40=0x000000c0  PES 0x00822a80=0x00000008  gate 0x00520420=0x80000000
  slot3(GPC4): UNITS 0x00532608=0x144418c6 tpc=6  STATUS_TPC 0x00820c48=0x000000c0  PES 0x00822a88=0x00000008  gate 0x00530420=0x80000000
  slot4(GPC5): UNITS 0x00542608=0x144418c6 tpc=6  STATUS_TPC 0x00820c4c=0x000000c0  PES 0x00822a8c=0x00000008  gate 0x00540420=0x80000000
  slot5(GPC6): UNITS 0x00552608=0x144418c6 tpc=6  STATUS_TPC 0x00820c50=0x000000c0  PES 0x00822a90=0x00000008  gate 0x00550420=0x80000000
  plan words, main path (row = offset, cols = slot0..slot5; 8 hex nibbles; badf/0xffffffff red in color mode):
    off      s0       s1       s2       s3       s4       s5      
    00500324 00000000 00000000 00000000 00000000 00000000 00000000
    00500420 80000000 80000000 80000000 80000000 80000000 80000000
    00500880 08000001 08000001 08000001 08000001 08000001 08000001
    00500884 00000000 00000000 00000000 00000000 00000000 00000000
    00500888 00000000 00000000 00000000 00000000 00000000 00000000
    00500890 00000000 00000000 00000000 00000000 00000000 00000000
    00500894 00000000 00000000 00000000 00000000 00000000 00000000
    00500898 00004042 00004042 00004042 00004042 00004042 00004042
    0050089c 00000000 00000000 00000000 00000000 00000000 00000000
    005008a0 49a40a0a 49a40a0a 49a40a0a 49a40a0a 49a40a0a 49a40a0a
    005008a4 03000000 03000000 03000000 03000000 03000000 03000000
    005008a8 09249249 09249249 09249249 09249249 09249249 09249249
    005008b0 00020000 00020000 00020000 00020000 00020000 00020000
    005008bc ff053977 ff053977 ff053977 ff053977 ff053977 ff053977
    00500c00 00000000 00000000 00000000 00000000 00000000 00000000
    00500c04 badf5040 badf5040 badf5040 badf5040 badf5040 badf5040
    00500c08 00000000 00000000 00000000 00000000 00000000 00000000
    00500c74 00000000 00000000 00000000 00000000 00000000 00000000
    00501024 000001fe 000001fe 000001fe 000001fe 000001fe 000001fe
    00501028 80000000 80000000 80000000 80000000 80000000 80000000
    00502400 00000390 00000390 00000390 00000390 00000390 00000390
    00502608 144418a5 144418c6 144418c6 144418c6 144418c6 144418c6
    00502800 00000004 00000004 00000004 00000004 00000004 00000004
    005028c0 00000001 00000001 00000001 00000001 00000001 00000001
    00502c04 00000000 00000000 00000000 00000000 00000000 00000000
    00502c80 00000000 00000000 00000000 00000000 00000000 00000000
    00502c84 00000000 00000000 00000000 00000000 00000000 00000000
    00502c88 00000000 00000000 00000000 00000000 00000000 00000000
    00502c8c 00000000 00000000 00000000 00000000 00000000 00000000
    00502c90 00000000 00000000 00000000 00000000 00000000 00000000
    00502c98 00000000 00000000 00000000 00000000 00000000 00000000
    00502c9c 00000000 00000000 00000000 00000000 00000000 00000000
    00502ca0 00000000 00000000 00000000 00000000 00000000 00000000
    00502ca4 00000000 00000000 00000000 00000000 00000000 00000000
    00502cac 000000fc 000000fc 000000fc 000000fc 000000fc 000000fc
  plan words, branch-taken path (gate 0x500420+0x10000*slot nonzero on some slot):
    off      s0       s1       s2       s3       s4       s5      
    00500400 00e0fe40 00e0fe40 00e0fe40 00e0fe40 00e0fe40 00e0fe40
    00500404 07fcffff 07fcffff 07fcffff 07fcffff 07fcffff 07fcffff
    00500408 00000000 00000000 00000000 00000000 00000000 00000000
    0050040c 00001008 00001008 00001008 00001008 00001008 00001008
    00500410 00000000 00000000 00000000 00000000 00000000 00000000
    00500414 00000000 00000000 00000000 00000000 00000000 00000000
    00500418 00000000 00000000 00000000 00000000 00000000 00000000
    0050041c 00000000 00000000 00000000 00000000 00000000 00000000
    00500434 00000000 00000000 00000000 00000000 00000000 00000000
    00500438 00000000 00000000 00000000 00000000 00000000 00000000
    00500454 00000638 00000776 00000776 00000775 00000775 00000776
    00500460 00016f67 0003864d 0001bff3 0001afae 0002ba7e 0001bfdf
    00500464 00000000 00000000 00000000 00000000 00000000 00000000
    0050046c 84086a94 0df1bdcd ee158f83 a461409f c49b09bb c4e37145
    00500470 00000638 00000776 00000776 00000775 00000775 00000776
    00500480 00000000 00000000 00000000 00000000 00000000 00000000
    00500484 00000000 00000000 00000000 00000000 00000000 00000000
    00500488 00000000 00000000 00000000 00000000 00000000 00000000
    0050048c 00000000 00000000 00000000 00000000 00000000 00000000
    00500490 00000000 00000000 00000000 00000000 00000000 00000000
    00500494 7f003c40 7f003c40 7f003c40 7f003c40 7f003c40 7f003c40
    00500498 00000000 00000000 00000000 00000000 00000000 00000000
    005004a0 4000fefe 4000fefe 4000fefe 4000fefe 4000fefe 4000fefe
    005004d0 00000000 00000000 00000000 00000000 00000000 00000000
    005004d4 00000000 00000000 00000000 00000000 00000000 00000000
    00500500 00004044 00004044 00004044 00004044 00004044 00004044
    00500504 00000000 00000000 00000000 00000000 00000000 00000000
    00500600 0000197f 0000197f 0000197f 0000197f 0000197f 0000197f
    00500604 00000000 00000000 00000000 00000000 00000000 00000000
    0050060c 00000000 00000000 00000000 00000000 00000000 00000000
    00500680 00000000 00000000 00000000 00000000 00000000 00000000
    00500684 00000017 00000017 00000017 00000017 00000017 00000017
    00500688 00004042 00004042 00004042 00004042 00004042 00004042
    0050068c 00000000 00000000 00000000 00000000 00000000 00000000
    00500814 00000000 00000000 00000000 00000000 00000000 00000000
    00500818 00000000 00000000 00000000 00000000 00000000 00000000
    0050081c 00000000 00000000 00000000 00000000 00000000 00000000
    00500824 80000000 80000000 80000000 80000000 80000000 80000000
    00500828 00004042 00004042 00004042 00004042 00004042 00004042
    0050082c 00000000 00000000 00000000 00000000 00000000 00000000
    00500900 80000000 80000000 80000000 80000000 80000000 80000000
    0050090c 00000000 00000000 00000000 00000000 00000000 00000000
    00500910 40040023 40040023 40040023 40040023 40040023 40040023
    00500970 00004042 00004042 00004042 00004042 00004042 00004042
    00500974 00000000 00000000 00000000 00000000 00000000 00000000
    00500b00 0000001e 0000001e 0000001e 0000001e 0000001e 0000001e
    00500bb8 00002303 00002303 00002303 00002303 00002303 00002303
    00500bbc 00004042 00004042 00004042 00004042 00004042 00004042
    00500c80 10102000 10102000 10102000 10102000 10102000 10102000
    00500c84 00000003 00000002 00000002 00000002 00000002 00000003
    00500c88 00000000 00000000 00000000 00000000 00000000 00000000
    00500c90 00000000 00000000 00000000 00000000 00000000 00000000
    00500c94 00000000 00000000 00000000 00000000 00000000 00000000
    00500c98 00000000 00000000 00000000 00000000 00000000 00000000
    00500c9c 00000000 00000000 00000000 00000000 00000000 00000000
    00500cf0 00004044 00004044 00004044 00004044 00004044 00004044
    00500cf4 00000000 00000000 00000000 00000000 00000000 00000000
    00500d00 00000000 00000000 00000000 00000000 00000000 00000000
    00500d10 00000000 00000000 00000000 00000000 00000000 00000000
    00500d14 00000000 00000000 00000000 00000000 00000000 00000000
    00500d18 00000000 00000000 00000000 00000000 00000000 00000000
    00500d1c 00000000 00000000 00000000 00000000 00000000 00000000
    00500d20 ff000000 ff000000 ff000000 ff000000 ff000000 ff000000
--- pcie/gen2 probe (field round 3 union: cmp50hx patch04 + cmpunlocker 0007 + bar1 + L2) ---
  LNKCAP             0x00088084= 0xbadf1100 [UNDECODED]
  LNKCTL_LNKSTA      0x00088088= 0xbadf1100 [UNDECODED]
  LNKCAP2            0x000880a4= 0xbadf1100 [UNDECODED]
  LNKCTL2_LNKSTA2    0x000880a8= 0xbadf1100 [UNDECODED]
  PRIV_MISC_1        0x0008841c= 0xbadf1100 [UNDECODED]
  VSEC_DEVICE        0x0008860c= 0xbadf1100 [UNDECODED]
  VSEC_HIERARCHY     0x00088610= 0xbadf1100 [UNDECODED]
  XVE_OVR_LTSSM      0x0008872c= 0xbadf1100 [UNDECODED]
  XVE_B_PLM          0x00088ab4= 0xbadf1100 (closed (non-standard); vs 0xffffff8f +0x0 -0x4520ee8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XVE_D0_PLM         0x00088fe8= 0xbadf1100 (closed (non-standard); vs 0xffffff8f +0x0 -0x4520ee8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XVE_D4_PLM         0x00088fec= 0xbadf1100 (closed (non-standard); vs 0xffffff8f +0x0 -0x4520ee8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XVE_D8_PLM         0x00088ff0= 0xbadf1100 (closed (non-standard); vs 0xffffff8f +0x0 -0x4520ee8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XVE_C_PLM          0x00088ff8= 0xbadf1100 (closed (non-standard); vs 0xffffff8f +0x0 -0x4520ee8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  LINK_CONFIG_0      0x0008c040= 0xbadf5040 [PRIV_VIOLATION]
  PL_LINK_RATE       0x0008c1c0= 0xbadf5040 [PRIV_VIOLATION]
  CYA_0_DISG2        0x0008c2c0= 0xbadf5040 [PRIV_VIOLATION]
  XP3G_STATUS0       0x0008e100= 0xbadf1100 [UNDECODED]
  XP3G_STATUS3       0x0008e10c= 0xbadf1100 [UNDECODED]
  XP3G_OVR0          0x0008e110= 0xbadf1100 [UNDECODED]
  XP3G_OVR3          0x0008e11c= 0xbadf1100 [UNDECODED]
  XP3G_VAL0          0x0008e120= 0xbadf1100 [UNDECODED]
  XP3G_VAL3          0x0008e12c= 0xbadf1100 [UNDECODED]
  XP3G_PLM0          0x0008e1b0= 0xbadf1100 (closed (non-standard); vs 0xffffff8f +0x0 -0x4520ee8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XP3G_PLM4          0x0008e1b4= 0xbadf1100 [UNDECODED]
  XP3G_PLM8          0x0008e1b8= 0xbadf1100 [UNDECODED]
  XP3G_PLMC          0x0008e1bc= 0xbadf1100 [UNDECODED]
  OPT_GPC_DISABLE    0x00820350= 0xbadf5040 [PRIV_VIOLATION]
  OPT_MAGIC          0x00820520= 0xbadf5040 [PRIV_VIOLATION]
  OPT_GEN23          0x0082057c= 0xbadf5040 [PRIV_VIOLATION]
  OPT_GEN3           0x00820580= 0xbadf5040 [PRIV_VIOLATION]
  L2_CANDIDATE       0x00821200= 0x00000001
  L2_SW_MASK         0x00822080= 0x00000000
  L2_EFF_MASK        0x00822900= 0x00000012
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
 0x000000c1 0x000000c0 0x000000c0 0x000000ff 0x000000c0 0x000000c0 0x000000c0 0x000000ff
--- ampere/ada FEAT sweep (M1 cluster) ---
         0x00823800 0x00823808 0x0082380c 0x00823810 0x00823814 0x00823824 0x00823828 0x0082382c 0x00823b00
   value 0xfffffb8f 0x00000282 0x00888888 0xaa2a2aaa 0x00000233 0x00000003 0x00000001 0x022aaaaa 0xfffffb8f
--- PLM survey (cmp170hx 26-register union) ---
  0x008200d0=0xfffffb8f  0x008200d4=0xfffffbfc
  0x008200d8=0xfffffb8f  0x008200dc=0xfffffb8f
  0x008200e0=0x00800b8f  0x008200e4=0x00800b8f
  0x008200e8=0xfffffbfc  0x008200ec=0xfffffbfc
  0x008200f0=0xfffffbfc  0x008200f4=0x00800b8f
  0x008200fc=0xfffffbff  0x00823800=0xfffffb8f
  0x00823804=0xfffffb8f  0x00823b00=0xfffffb8f
  0x009a0008=0xffffff8f  0x009a000c=0x00004b8f
  0x009a0148=0x80842bcf  0x009a014c=0x82802bcf
  0x009a0168=0xffffffcf  0x009a03f0=0xffffff8f
  0x009a0554=0xffffffcf  0x009a0bfc=0x04322429
  0x00100b10=0xbadf1100  0x00100b38=0xbadf1100
  0x00100b84=0xbadf1100  0x00100b9c=0xbadf1100
  FUSE_OPT_FEATURE_OVR   0x008203f0= 0x00000000
  FUSE_VER               0x00824140= 0x00000002
--- ga100 vfi dictionary (kate-land/ga100vfi; read-only, cross-die probe) ---
  fusectl    FUSECTRL                   0x00820000= 0xe0440100
  fusectl    FUSEADDR                   0x00820004= 0x00000000
  fusectl    EN_SW_OVERRIDE             0x00820040= 0x00000000
  fusectl    FUSEDEBUG                  0x00820060= 0x00000000
  fusectl    CRC_STATUS                 0x00820070= 0x45455555
  fusectl    ENABLE_FUSE_PROG_STAT      0x00820078= 0x00000001
  fusectl    DISABLE_FUSE_PROG_STAT     0x0082007c= 0xbadf5040 [PRIV_VIOLATION]
  fusectl    DISABLE_SW_OVR_STAT        0x00820084= 0x00000001
  fusectl    FUSEWDATA_PLM              0x008200f4= 0x00800b8f (closed (non-standard); vs 0xffffff8f +0x0 -0xff7ff400 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  fusectl    FUSECTRL_PLM               0x008200f8= 0xfffffb8f (closed (PL3-only writes); vs 0xffffff8f +0x0 -0x400 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  fusectl    FUSEOPT_PLM                0x008200fc= 0xfffffbff (closed (non-standard); vs 0xffffff8f +0x70 -0x400 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  fusectl    RING_GLOBAL_CTL            0x00120060= 0x00000000
  fusectl    RING_RESET_PLM             0x001200a0= 0xffffff8f (closed (stock))
  sec-alias  DEBUG_FEAT_SW_OVR_EN       0x00820148= 0x00000000
  sec-alias  IST_DEBUG_FA               0x00820158= 0xbadf510c [BADF]
  sec-alias  PRIV_SEC_EN                0x00820434= 0x00000001
  sec-alias  SECURE_PRI_SRC_ISO_EN      0x00820410= 0x00000001
  sec-alias  PRIVKEY_ACC_DIS            0x00820324= 0x00000004
  sec-alias  SFK_ACC_DIS                0x008205a8= 0x00000001
  sec-alias  SECURE_PMU_DEBUG_DIS       0x00820640= 0x00000001
  sec-alias  SECURE_SECENG_DEBUG_DIS    0x0082063c= 0x00000001
  sec-alias  SECURE_NVDEC_DEBUG_DIS     0x00820644= 0x00000001
  sec-alias  SECURE_MINION_DEBUG_DIS    0x008206fc= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_GSP_DEBUG_DIS       0x0082074c= 0x00000001
  sec-alias  HDCP_RAM_ACCESS_DIS        0x008207f4= 0x00000001
  sec-alias  DEBUG_SW_OVR_EN            0x00820e20= 0x00000000
  sec-alias  XV2CLK_RETIME_DIS          0x00821064= 0x00000000
  sec-alias  SECURE_FUSE_RESENSE_DIS    0x00821058= 0x00000001
  sec-alias  SECURED_BURN_FEAT_EN       0x00821108= 0xbadf510c [BADF]
  sec-alias  SECURE_XUSB_DEBUG_DIS      0x00820b98= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_FUSE_WDATA_WR_SEC   0x0082048c= 0x00000001
  sec-alias  DEVID_SW_OVR_DIS           0x00820584= 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_DP         0x00820224= 0x00000000
  speed-sel  SM_SPEED_SELECT_FFMA       0x0082059c= 0x00000000
  speed-sel  SM_SPEED_SELECT_FMLA16     0x008207d4= 0x00000000
  speed-sel  SM_SPEED_SELECT_FMLA32     0x008207d8= 0x00000003
  speed-sel  SM_SPEED_SELECT_IMLA0      0x008207dc= 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA1      0x008207e0= 0x00000003
  speed-sel  SM_SPEED_SELECT_IMLA2      0x008207e4= 0x00000003
  speed-sel  SM_SPEED_SELECT_IMLA3      0x008207e8= 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA4      0x008207ec= 0x00000003
  status-opt STAT_HALF_FBPA             0x00820c00= 0x00000000
  status-opt STAT_DISPLAY               0x00820c04= 0x00000000
  status-opt STAT_DISP_HEAD             0x00820c08= 0x00000000
  status-opt STAT_NVJPG                 0x00820c0c= 0x0000000d
  status-opt STAT_HALF_LTC              0x00820c10= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_FBIO                  0x00820c14= 0x000000f0
  status-opt STAT_FBPA                  0x00820c18= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_GPC                   0x00820c1c= 0x00000f88
  status-opt STAT_PERLINK               0x00820c20= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_NVDEC                 0x00820c24= 0x0000000e
  status-opt STAT_SEC                   0x00820c28= 0x00000001
  status-opt STAT_PCIE_LANE             0x00820c2c= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_SPARE_FS              0x00820c30= 0x00000000
  status-opt STAT_FB_CONFIG             0x00820c34= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_FBP                   0x00820d38= 0x000000f0
  status-opt STAT_NVENC                 0x00820d68= 0x00000009
  status-opt STAT_GC6_ISLAND            0x00820d6c= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_NVLINK                0x00820db8= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_SYS_PIPE              0x00820e30= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_OFA                   0x00820e34= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBIO_DISABLE               0x0082036c= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBIO_DEFECTIVE             0x008205d4= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBPA_DISABLE               0x00820368= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBPA_DEFECTIVE             0x008205d0= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBP_DISABLE                0x00820364= 0x00000000
  opt-dis    FBP_DEFECTIVE              0x008205cc= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PES_DISABLE                0x00820690= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PES_DEFECTIVE              0x00820698= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    ROP_L2_DISABLE             0x008202c4= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    ROP_L2_DEFECTIVE           0x008205e8= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVDEC_DISABLE              0x00820378= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVDEC_DEFECTIVE            0x008205e0= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVENC_DISABLE              0x00820414= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVENC_DEFECTIVE            0x008205dc= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVJPG_DISABLE              0x00820370= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVJPG_DEFECTIVE            0x008205bc= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    OFA_DISABLE                0x008202d8= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    OFA_DEFECTIVE              0x008202f0= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVLINK_DISABLE             0x00820684= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVLINK_DEFECTIVE           0x0082068c= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    SYS_PIPE_DISABLE           0x008203a4= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    SYS_PIPE_DEFECTIVE         0x008203ac= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    DISPLAY_DISABLE            0x0082037c= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    DISPLAY_DEFECTIVE          0x008205d8= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    DISP_HEAD_DISABLE          0x00820418= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PCIE_LANE_DISABLE          0x00820394= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PCIE_LANE_DEFECTIVE        0x008205e4= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PERLINK_DISABLE            0x008207f0= 0x00000000
  opt-dis    SEC_DISABLE                0x008204fc= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    GC6_ISLAND_DISABLE         0x00820568= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    HALF_FBPA_ENABLE           0x0082049c= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    HALF_LTC_ENABLE            0x0082060c= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FB_CONFIG                  0x00820328= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    GEN3_SPEED_DISABLE         0x00820250= 0x00000001
  opt-dis    OPT_PCIE_BOOT_GEN23_DISABLE 0x0082057c= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    OPT_PCIE_BOOT_GEN3_DISABLE 0x00820580= 0xbadf5040 [PRIV_VIOLATION]
  devid      PCIE_DEVIDA                0x008204d8= 0xbadf5040 [PRIV_VIOLATION]
  devid      PCIE_DEVIDB                0x0082056c= 0xbadf5040 [PRIV_VIOLATION]
  devid      PCIE_MAGIC_A               0x00820558= 0xbadf5040 [PRIV_VIOLATION]
  devid      PCIE_MAGIC_B               0x00820518= 0xbadf5040 [PRIV_VIOLATION]
  devid      PCIE_MAGIC_C               0x0082051c= 0xbadf5040 [PRIV_VIOLATION]
  devid      PCIE_MAGIC_D               0x00820520= 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC0_DEFECTIVE         0x008205c8= 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC1_DEFECTIVE         0x00820508= 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC2_DEFECTIVE         0x0082050c= 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC3_DEFECTIVE         0x00820514= 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC4_DEFECTIVE         0x00820564= 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC5_DEFECTIVE         0x008205ac= 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC6_DEFECTIVE         0x00820b84= 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC7_DEFECTIVE         0x00820b80= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FBP_DISABLE_CP             0x00820234= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  GPC_DISABLE_CP             0x0082022c= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC0_DISABLE_CP        0x00820230= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC1_DISABLE_CP        0x00820504= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC2_DISABLE_CP        0x008205f4= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC3_DISABLE_CP        0x008205a0= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC4_DISABLE_CP        0x008204c4= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC5_DISABLE_CP        0x008204cc= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC6_DISABLE_CP        0x00820b8c= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC7_DISABLE_CP        0x00820b88= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FBIO_DISABLE_CP            0x00820460= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FBPA_DISABLE_CP            0x00820454= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  NVDEC_DISABLE_CP           0x00820458= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  NVENC_DISABLE_CP           0x0082045c= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  NVJPG_DISABLE_CP           0x00820488= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  ROP_L2_DISABLE_CP          0x008202e4= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  OFA_DISABLE_CP             0x008202ec= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  PCIE_LANE_DISABLE_CP       0x00820248= 0x00000000
  cp-shadow  DISPLAY_DISABLE_CP         0x0082024c= 0x00000001
  cp-shadow  DISP_HEAD_DISABLE_CP       0x00820450= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  SYS_PIPE_DISABLE_CP        0x008203a8= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  PES_DISABLE_CP             0x00820694= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  NVLINK_DISABLE_CP          0x00820688= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FB_CONFIG_CP_ANCHOR        0x00820328= 0xbadf5040 [PRIV_VIOLATION]
  PES_GPC        0x00820dbc 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  PES_GPC        0x00820ddc 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  LTC_FBP        0x00820d70 0x00000000 0x00000000 0x00000000 0x00000000 0x00000003 0x00000003 0x00000003 0x00000003
  LTC_FBP        0x00820d90 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC        0x00820c38 0x000000c1 0x000000c0 0x000000c0 0x000000ff 0x000000c0 0x000000c0 0x000000c0 0x000000ff
  TPC_GPC        0x00820c58 0x000000ff 0x000000ff 0x000000ff 0x000000ff 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC        0x00820c78 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC        0x00820c98 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_DIS        0x00820760 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_DIS        0x00820780 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_RECFG_G100 0x00820788 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0x00010301 0x00000000
  TPC_RECFG_G100 0x008207a8 0x00000001 0x00000000 0x00000000 0x00000001
  TPC_RECFG_ADA  0x00822800 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_RECFG_ADA  0x00822820 0x00000000 0x00000000 0x00000000 0x00000000
  ROP_GPC_ADA    0x00822880 0x00000000 0x00000000 0x00000000 0x00000003 0x00000000 0x00000000 0x00000000 0x00000003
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
  OVR_PAIRS  0x00822160 d=0xbadf5040 c=0xbadf5040 d=0x00000000 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040 d=0xbadf5040 c=0xbadf5040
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
  L2_FBP (fbp=0..5; cand 0x821200+4f (not the L2 disable map on GB20x; eff is authoritative) / sw 0x822080+4f / eff 0x822900+4f; pred = active-LTC walk over LTC_FBP enable bits, disabled slot nibble 0xf)
    FBP[0] 0x00821200 cand=0x00000001 sw=0x00000000 eff=0x00000012 pred=0x12 cand=!=pack(0x12) eff=pack
    FBP[1] 0x00821204 cand=0x00000000 sw=0x00000000 eff=0x00000012 pred=0x12 cand=!=pack(0x12) eff=pack
    FBP[2] 0x00821208 cand=0x00000000 sw=0x00000000 eff=0x00000012 pred=0x12 cand=!=pack(0x12) eff=pack
    FBP[3] 0x0082120c cand=0x00000003 sw=0x00000000 eff=0x00000012 pred=0x12 cand=!=pack(0x12) eff=pack
    FBP[4] 0x00821210 cand=0x00000000 sw=0x00000000 eff=0x000000ff pred=0xff cand=!=pack(0xff) eff=pack
    FBP[5] 0x00821214 cand=0x00000000 sw=0x00000000 eff=0x000000ff pred=0xff cand=!=pack(0xff) eff=pack
  L2_CP_FBP 0x821220+4f (per-FBP slice chip-probe disable copy): 0xbadf510c 0xbadf510c 0xbadf510c 0xbadf510c 0xbadf510c 0xbadf510c 0xbadf510c 0xbadf510c
  L2_DEF_FBP 0x821240+4f (per-FBP slice-defect bank, candidate): 0xbadf510c 0xbadf510c 0xbadf510c 0xbadf510c 0xbadf510c 0x00000000 0x00000000 0x00000001
  OBJFUSE_248 (0x557bd4 paths: 0x821224; fbp<2 0x8220c0/c4; fbp>=2 0x822100+4f)
    OBJ248_821224  0x00821224= 0xbadf510c
    OBJ248_FBP0    0x008220c0= 0x00000000
    OBJ248_FBP1    0x008220c4= 0xbadf5040
    OBJ248_FBP2    0x00822100= 0x00000000
    OBJ248_FBP3    0x00822104= 0x00000000
    OBJ248_FBP4    0x00822108= 0x00000000
    OBJ248_FBP5    0x0082210c= 0x00000000
  FBPA_TRIM (0x8211c0..0x821240; per-FBPA mem/PHY trim fuses, ex-L2_DEF_SCAN; DEF hunt stays at OBJFUSE +0x248)
    0x008211c0 0x00000001 0x00000001 0x00000001 0x00000001 0x00000001 0x00000001 0x00000000 0x00000000
    0x008211e0 0xbadf510c 0x00000000 0x00000000 0x00000000 0x000000f0 0x000000f0 0x00000000 0x00000000
    0x00821200 0x00000001 0x00000000 0x00000000 0x00000003 0x00000000 0x00000000 0x00000000 0xbadf510c
    0x00821220 0xbadf510c 0xbadf510c 0xbadf510c 0xbadf510c 0xbadf510c 0xbadf510c 0xbadf510c 0xbadf510c
    0x00821240 0xbadf510c
  APP08_SRC_A (0x00821480..0x00821584, 66 words)
    0x00821480 0x00000001 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
    0x008214a0 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
    0x008214c0 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
    0x008214e0 0x00000001 0x00000000 0x00000000 0x00000000 0x00000001 0x00000001 0x00000000 0x00000000
    0x00821500 0x00000000 0x00000002 0x00000000 0x00000001 0x00000001 0x00000001 0x00000000 0x00000000
    0x00821520 0x00000001 0x00000001 0x00000001 0x00000001 0x00000001 0x00000001 0x00000001 0x00000001
    0x00821540 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000001 0x00000001 0x00000001
    0x00821560 0x00000000 0x00000001 0x00000001 0x00000001 0x00000001 0x00000001 0x00000000 0x00000001
    0x00821580 0x00000001 0x00000001
  APP08_SRC_B (0x00822a48..0x00822c44, 128 words)
    0x00822a48 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0xbadf5040 0xbadf5040
    0x00822a68 0x00000000 0xbadf5040 0x0000000e 0x00000000 0x00000008 0x00000008 0x00000008 0x0000000f
    0x00822a88 0x00000008 0x00000008 0x00000008 0x0000000f 0x0000000f 0x0000000f 0x0000000f 0x0000000f
    0x00822aa8 0x00000000 0x00000000 0x00000000 0x00000000 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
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
  PLM_PL0_WE 0x008200f8 = 0xfffffb8f bit4=0 (FUSECTRL_PLM bit4; 1=host-level writes enabled)
  APP08_GATE_Q1 0x008203f4 = 0x00000000 bit0=0 (OBJFUSE query 0xff000001; retail 0)
  APP08_GATE_Q5 0x008204e4 = 0x00000001 bit0=1 (OBJFUSE query 0xff000005; retail 1)
  APP08_HELPER_944C = BLOCK ((q1&1)!=0 || (q5&1)==0)
  PLM_PL2_WE 0x00823b24 = 0xfffffbff bit6=1 (VBIOS app08 gate)
  PLM_PL2_WE 0x00823b28 = 0x00000a8f bit6=0 (VBIOS app08 gate)
  APP08_WRITE_GATE = CLOSED (PL2 pair bit6=1/1 + helper 0x944c; DMEM8[0x646]/[0x64d] are ROM-internal)
  --- ga100-ff-tools cross round (kprinssu map; read-only) ---
  IFF_RECORD 0x00820050 = 0x0459043b rows=1083..1113 (1114 rows; GA100 domain 222..511 - consumer dies extend)
  MAGIC_D_BITS 0x00820520 = 0xbadf5040 [PRIV_VIOLATION] (bit decode needs a plain word)
  GB20X_PES   (HAL 67-71 relocated face)
   PES_STATUS  0x00000008 0x00000008 0x00000008 0x0000000f 0x00000008 0x00000008 0x00000008 0x0000000f 0x0000000f 0x0000000f 0x0000000f 0x0000000f
   OFA_DISABLE 0x00000000
   FBP_LTC     0x00000012 0x00000012 0x00000012 0x00000012 0x000000ff 0x000000ff 0x000000ff 0x000000ff
  LTS_L2SLICE (per-LTC 4-bit slice mask = (~val>>10)&0xf; flat 0x14002c + 0x2000*K)
    LTC[ 0] 0x0014002c = 0x0000c840 slices=1101 (3/4)
    LTC[ 1] 0x0014202c = 0x0000c440 slices=1110 (3/4)
    LTC[ 2] 0x0014402c = 0x0000c840 slices=1101 (3/4)
    LTC[ 3] 0x0014602c = 0x0000c440 slices=1110 (3/4)
    LTC[ 4] 0x0014802c = 0x0000c840 slices=1101 (3/4)
    LTC[ 5] 0x0014a02c = 0x0000c440 slices=1110 (3/4)
    LTC[ 6] 0x0014c02c = 0x0000c840 slices=1101 (3/4)
    LTC[ 7] 0x0014e02c = 0x0000c440 slices=1110 (3/4)
    LTC[ 8] 0x0015002c = 0xbadf2038 [FLOORSWEPT]
    LTC[ 9] 0x0015202c = 0xbadf2039 [FLOORSWEPT]
    LTC[10] 0x0015402c = 0xbadf203a [FLOORSWEPT]
    LTC[11] 0x0015602c = 0xbadf203b [FLOORSWEPT]
    BCAST     0x0017e02c = 0x0000c840 slices=1101 (3/4)
    LTCNT_LO  0x0017e000 = 0x00000008 ltcnt=8
    LTCNT_HI  0x0017e27c = 0x1ac00008 ltcnt=8
    LTCNT_SRC 0x0012006c = 0x00000008 ltcnt=8
  note: ga100 offsets, NV_FUSE_OPT_ prefix dropped; badf5040 = word exists behind a PLM,
  plain value = read it with GA100 semantics, ffffffff/badf1100 = not decoded here (AD10x fuse-PLM relocation precedent)
--- turing mirror probe (0x820xxx vs -0x800000 vs -0x7FF000; open-questions #13) ---
  word                          0x820xxx     -0x800000     -0x7FF000
  FUSECTRL                    0xe0440100    0xbadf1100    0xbadf1100
  EN_SW_OVERRIDE              0x00000000    0xbadf1100    0xbadf1100
  FUSEDEBUG                   0x00000000    0xbadf1100    0xbadf1100
  CRC_STATUS                  0x45455555    0xbadf1100    0xbadf1100
  FUSEWDATA_PLM               0x00800b8f    0xbadf1100    0xbadf1100
  FUSECTRL_PLM                0xfffffb8f    0xbadf1100    0xbadf1100
  FUSEOPT_PLM                 0xfffffbff    0xbadf1100    0xbadf1100
  DEBUG_FEAT_SW_OVR_EN        0x00000000    0xbadf1100    0xbadf1100
  SM_SPEED_SELECT_DP          0x00000000    0xbadf1100    0xbadf1100
  PRIVKEY_ACC_DIS             0x00000004    0xbadf1100    0xbadf1100
  OPT_GPC_DISABLE             0xbadf5040    0xbadf1100    0xbadf1100
  WDATA_WR_SECURE             0x00000001    0xbadf1100    0xbadf1100
  OPT_GPC_DEFECTIVE           0xbadf5040    0xbadf1100    0xbadf1100
  STAT_GPC                    0x00000f88    0xbadf1100    0xbadf1100
  STAT_TPC_GPC0               0x000000c1    0xbadf1100    0xbadf1100
  SBFE                        0xbadf510c    0xbadf1100    0xbadf5040
  note: mirror == primary means a bit-23 alias (both addresses valid); mirror badf while
  primary is plain means 0x820xxx exclusive; different plain values in two columns = two live banks
--- topology (GR_TOPO / PTOP / PRI ringmaster; read-only) ---
  GR_TOPO_409604 0x00409604 = 0x08040006 (gpc_count=6 bits[4:0], rop_partitions=4 bits[20:16], fbio_slots=8 byte3, byte1=0x00 raw; anchors 06030005/08040003/08040006)
  PTOP topology 0x00022430 / 0x00022434 = GPC=7 (raw=0x00000007) TPC/GPC=6 (raw=0x00000006)
  DIE topology: GB203 = 7 GPC x 6 TPC x 2 SM (7 GPC slots; source=die table)
  STATUS_OPT_GPC 0x00820c1c = 0x00000f88 disabled_mask=0x8 active_mask=0x77 active_gpc=6/7 (full-die slots; bits outside 7 die slots=0xf80 ignored)
  GPC fuse masks: OPT_GPC_DISABLE 0x00820350 = 0xbadf5040 [PRIV_VIOLATION]   OPT_GPC_DEFECTIVE 0x008205c4 = 0xbadf5040 [PRIV_VIOLATION]
  PRI ringmaster (0x0012xxxx; field decode from nvgpu PRI ringmaster hwref; badf bucketed):
    RING_ENUM_GPC 0x00120078 = 0x00000006 count=6    RING_ENUM_FBP 0x00120074 = 0x00000004 count=4
    RING_ENUM_LTC 0x0012006c = 0x00000008 count=8 (L2)    RING_ENUM_SYS 0x00120070 = 0x00100401 count=1 c_count=1
    RING_GLOBAL_CTL 0x00120060 = 0x00000000 ring_reset=0 (DEASSERTED)
    RING_COMMAND 0x0012004c = 0x00000000 cmd=0 (NO_CMD) bc_grp=0 (ALL)
    RING_START_RESULTS 0x00120050 = 0x00000001 connectivity=1 (PASS)
    RING_INTERRUPT_STATUS0 0x00120058 = 0x00000000 faults=none
    RING_INTERRUPT_STATUS1 0x0012005c = 0x00000000 gbl_write_err_gpc=0x00000000 gpc_bits=none
    RING_PRIV_LEVEL_MASK   0x001200a4 = 0xffffff8f read_prot=0xf write_prot=0x8 rd_viol=1 wr_viol=1 src_rd_ctrl=1 src_wr_ctrl=1 src_en=0xfffff (closed (stock))
    RING_RESET_PLM         0x001200a0 = 0xffffff8f read_prot=0xf write_prot=0x8 rd_viol=1 wr_viol=1 src_rd_ctrl=1 src_wr_ctrl=1 src_en=0xfffff (closed (stock))
    RING_DEBUG 0x00120068 = 0x00000000 gpc_rs_map_status=0x000 (INVALID) rs_map_state=0 (INVALID) rs_map_timeout=0
    GPC_RS_MAP 0x001200c0..0x001200ec (12 entries): nonzero=0/12 (all zero)
  GR_GPC_WINDOW 0x00502608+0x10000*g (dense active-GPC index, 0x10000 stride for Blackwell GB20x; UNITS low5=TPC_COUNT bits[4:0], bits[20:16]=UNK_ZCULL_COUNT; +0x0c RED_SWITCH; +0x10 MYINDEX/GPCID; read-only):
     GPC0  UNITS 0x00502608=0x144418a5 tpc=5 w4=4  RED_SWITCH 0x00502614=0x52090aa0 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1 other=0x52090080 raw  MYINDEX/GPCID 0x00502618=0x00000000
     GPC1  UNITS 0x00512608=0x144418c6 tpc=6 w4=4  RED_SWITCH 0x00512614=0x52090aa0 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1 other=0x52090080 raw  MYINDEX/GPCID 0x00512618=0x00000101
     GPC2  UNITS 0x00522608=0x144418c6 tpc=6 w4=4  RED_SWITCH 0x00522614=0x52090aa0 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1 other=0x52090080 raw  MYINDEX/GPCID 0x00522618=0x00000202
     unit3->GPC4  UNITS 0x00532608=0x144418c6 tpc=6 w4=4  RED_SWITCH 0x00532614=0x52090aa0 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1 other=0x52090080 raw  MYINDEX/GPCID 0x00532618=0x00000303
     unit4->GPC5  UNITS 0x00542608=0x144418c6 tpc=6 w4=4  RED_SWITCH 0x00542614=0x52090aa0 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1 other=0x52090080 raw  MYINDEX/GPCID 0x00542618=0x00000404
     unit5->GPC6  UNITS 0x00552608=0x144418c6 tpc=6 w4=4  RED_SWITCH 0x00552614=0x52090aa0 PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1 UNK11=1 other=0x52090080 raw  MYINDEX/GPCID 0x00552618=0x00000505
  GR_UNIT_TPC sum=35 (readable 6/6 GPCs)  STATUS_OPT_TPC_GPC active=35/42 (MATCH)
  TOPO NOTE: GR gpc_count=6 matches STATUS_OPT_GPC active GPC count=6/7 (disabled mask 0x8); below PTOP full-die GPC count=7 as expected for disabled GPC slots
  TOPO NOTE: GR_GPC_WINDOW units are dense over active GPCs (0..6); mapped via STATUS_OPT_GPC active_mask=0x77 (unit0->GPC0,unit1->GPC1,unit2->GPC2,unit3->GPC4,unit4->GPC5,unit5->GPC6)
  TOPO CHECK: no explicit conflict among readable fields (see notes for skipped checks)
--- tpc (per-GPC floorsweep; die-aware; STATUS bit n = TPC n of that GPC fused OFF; read-only) ---
  TPC die: GB203 (PMC_BOOT_0=0x1b3000a1 die=0x1b3; 7 GPC x 6 TPC x 2 SM = 42 TPC / 84 SM full die)
      STATUS=[0x000000c1, 0x000000c0, 0x000000c0, 0x000000ff, 0x000000c0, 0x000000c0, 0x000000c0] OPT=[0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040] CTRL=[0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000] STAT_GPC=0x00000f88
      DEFECTIVE=[0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040] DISABLE_CP=[0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040]
      RECONF=[0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040, 0xbadf5040, 0x00010301] OVR=[0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000]
      OPT_GPC_DISABLE=0xbadf5040 (bit per GPC)  OPT_GPC_DEFECTIVE=0xbadf5040 (bit per GPC)
      layers: STATUS = OPT | (RECONF & ~OVR); matrix splits OFF into yellow fuse/OPT/CTRL and orange RECONF; see TPC_RECFG_G100 (0x820788+4g; live GPC0/1 RECONF on Ada) + Ada GPC6..11 remapped to 0x820B94/0x821218/0x82121C/0x821238/0x82123C/0x82125C + RECONF-cancel OVR island 0x820A40+4g; TPC_RECFG_ADA (0x822800+4g) is the Ada RPR RECONFIG RAM
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
  GPC0  [OFF] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM  [DEF/CP map n/a]
  GPC1  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC2  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC3  [OFF] [OFF] [OFF] [OFF] [OFF] [OFF]   0 TPC / 0 SM (GPC disabled)
  GPC4  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC5  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC6  [ ON] [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  total: 35/42 TPC active = 70/84 SM (GB203: 7 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 0 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF, 6 TPC in GPC-disabled rows, 1 OFF in DEF/CP-unmapped GPCs
  cells: [ ON]=active TPC, [OFF]=fuse/OPT/CTRL disable (yellow), [REC]=RECONF cut (orange), [DEF]=OPT_TPC_DEFECTIVE|DISABLE_CP protected defect (red; orange brackets if RECONF also active), [?? ]=unreadable badf status (red)
  note: OFF cells in DEF/CP-unmapped GPCs (unreadable/unmapped DEF/CP word) are NOT proven defect-free candidates
  bank A 0x008203a0..: 0x00000001 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0x00000000 0x00000000
  bank B 0x008205c0.. (+4 = OPT_GPC_DEFECTIVE above): 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  verdict: 35/42 TPC active = 70/84 SM; 0 fuse/OFF, 0 RECONF, 0 DEF (protected), 6 in GPC-disabled rows, 1 OFF with DEF/CP map n/a
  caveat: 1 OFF TPC(s) sit in GPCs whose DEF/CP masks are unreadable or unmapped - NOT proven candidates
VERDICT [blackwell-gb2]: NOT_UNLOCKED
FAMILY NOTE: Blackwell has no SEC2 stage and no GB20x booter - the transaction path cannot run on this die; the FEAT block is read-only here (docs/blackwell-gb20x-status.md)
FAMILY NOTE: nonzero SS0/SS1 are pre-driver shadow state, not an unlock - enable bits clear means the fused selectors are in force
CANARY: cleared + SS gone - a reset hit this boot after the EFI handoff (expected anonymous relock)
driver service removed (remove-when-done)
```

</details>


## Comment 2 — @micnorian14 — 2027-01-01T03:18:59Z — [8271950860](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/546#issuecomment-8271950860)

### 性能对比 / Performance comparison

Follow-up on this card (stock, no unlock attempted): `tools/bench/blackwell_clamp_eval.py` plus the optional `collect_compat.py` triage profile.

- Command: `python tools/bench/blackwell_clamp_eval.py --device 0 --json clamp-eval.json` (defaults: `N=8192`, warmup 8, min 30 iters, min 2.0 s)
- Environment: PyTorch `2.14.1+cu130` (CUDA 13.0), Windows 10 22H2, driver `621.47`, VBIOS `98.03.58.00.23`, 70 SM, stock 300 W power limit; display/desktop on the secondary RX 6500 XT during the run

```text
GPU            : NVIDIA GeForce RTX 5070 Ti (cc 12.0, 70 SMs, arch=blackwell_gb20x)
Driver / VBIOS : 621.47 / 98.03.58.00.23 | PCI 0x2C0510DE
PyTorch / OS   : 2.14.1+cu130 (CUDA 13.0) on Windows 10
Config         : N=8192, warmup=8, min_iters=30, min_s=2.0
case           iters T(FL)OP/s  clk MHz      W  FLOP/c/SM  full  ratio     relL2  verdict
-----------------------------------------------------------------------------------------
fp16_fp16acc     291    152.20     2602  278.3      835.6  1024   0.82  3.27e-03  low-precision-accumulate control (unclamped path)
fp16_fp32acc     183     94.65     2692  300.0      502.3  1024   0.49  1.98e-04  CLAMPED (~half of full tensor rate)
bf16_fp32acc     185     95.78     2722  275.4      502.7  1024   0.49  1.79e-03  CLAMPED (~half of full tensor rate)
tf32_fp32acc      92     50.18     2887  238.9      248.3   512   0.48  2.86e-04  CLAMPED (~half of full tensor rate)
fp8_fp32acc      362    203.26     2887  284.0     1005.8  2048   0.49  1.78e-03  CLAMPED (~half of full tensor rate)
int8             192    105.16     2887  265.8      520.4  2048   0.25         -  informational (PyTorch kernel/shape dependent)
fp32_control      61     33.16     2595  300.0          -     -      -  1.56e-06  SIMT control (unaffected by tensor clamp)

--- Order-balanced FP16 accumulation A/B (off -> on -> on -> off) ---
  block 1 [fp16_acc=OFF]:  93.49 TFLOP/s |  2648 MHz | 300.2 W |  504.5 FLOP/clk/SM | relL2=0.000198
  block 2 [fp16_acc=ON ]: 151.14 TFLOP/s |  2580 MHz | 299.7 W |  836.9 FLOP/clk/SM | relL2=0.003273
  block 3 [fp16_acc=ON ]: 151.03 TFLOP/s |  2580 MHz | 300.0 W |  836.3 FLOP/clk/SM | relL2=0.003273
  block 4 [fp16_acc=OFF]:  94.06 TFLOP/s |  2677 MHz | 300.1 W |  501.9 FLOP/clk/SM | relL2=0.000198
  off->on ratio: raw=1.62x, clock-norm=1.66x | on->off ratio: raw=1.61x, clock-norm=1.67x
```

**Reading:** every FP32-accumulate tensor path (FP16, BF16, TF32, FP8) sits at 0.48–0.49 of architectural full rate (~502 / 248 / 1006 FLOP/clk/SM), while the unclamped FP16-accumulate control reaches ~836 FLOP/clk/SM (0.82). The order-balanced A/B holds at 1.66–1.67× clock-normalized, matching the published GB20x half-rate clamp shape on a desktop GB203. FP32 SIMT control unaffected. Stock single-state sample only (no unlocked-state comparison possible on Blackwell).

<details><summary>clamp-eval.json (SHA-256 <code>5c350e39f9b86a1a94126936a4acf27314855b6a6fb3904d2b4d56e2beb39d55</code>)</summary>

```json
{
  "schema": "nvuu-clamp-eval/1",
  "timestamp_utc": "2027-01-01T03:10:26Z",
  "info": {
    "os": "Windows",
    "os_release": "10",
    "torch": "2.14.1+cu130",
    "cuda": "13.0",
    "gpu": "NVIDIA GeForce RTX 5070 Ti",
    "compute_capability": [
      12,
      0
    ],
    "sm_count": 70,
    "arch_key": "blackwell_gb20x",
    "total_mem_mib": 16276,
    "driver": "621.47",
    "vbios": "98.03.58.00.23",
    "pci_device_id": "0x2C0510DE",
    "power_limit": "300.00 W",
    "power_max_limit": "330.00 W"
  },
  "config": {
    "device": 0,
    "n": 8192,
    "warmup": 8,
    "min_iters": 30,
    "min_seconds": 2.0,
    "max_iters": 400,
    "seed": 1234
  },
  "results": [
    {
      "case": "fp16_fp16acc",
      "n": 8192,
      "sample_finite": true,
      "sample_relative_l2_error": 0.003272772815328425,
      "iters": 291,
      "median_ms": 7.223904132843018,
      "p10_ms": 7.1440958976745605,
      "p90_ms": 7.234176158905029,
      "tflops": 152.20462613521417,
      "sm_clock_mhz": 2602.0,
      "sm_clock_peak_mhz": 2790.0,
      "power_w": 278.29999999999995,
      "power_peak_w": 300.0,
      "temperature_peak_c": 67.87,
      "utilization_gpu_median_pct": 100.0,
      "throttle_reasons_mask": null,
      "telemetry_samples": 7,
      "telemetry_active_samples": 6,
      "throttle_reasons": [],
      "flop_clk_sm": 835.6463497047006,
      "full_rate_flop_clk_sm": 1024,
      "ratio_of_full": 0.8160608883834967,
      "verdict": "low-precision-accumulate control (unclamped path)"
    },
    {
      "case": "fp16_fp32acc",
      "n": 8192,
      "sample_finite": true,
      "sample_relative_l2_error": 0.00019753522179958823,
      "iters": 183,
      "median_ms": 11.61689567565918,
      "p10_ms": 11.545184135437012,
      "p90_ms": 11.635231971740723,
      "tflops": 94.64762863281977,
      "sm_clock_mhz": 2692.0,
      "sm_clock_peak_mhz": 2925.0,
      "power_w": 300.0,
      "power_peak_w": 300.96,
      "temperature_peak_c": 66.04,
      "utilization_gpu_median_pct": 100.0,
      "throttle_reasons_mask": null,
      "telemetry_samples": 8,
      "telemetry_active_samples": 7,
      "throttle_reasons": [],
      "flop_clk_sm": 502.2693092380587,
      "full_rate_flop_clk_sm": 1024,
      "ratio_of_full": 0.4904973723027917,
      "verdict": "CLAMPED (~half of full tensor rate)"
    },
    {
      "case": "bf16_fp32acc",
      "n": 8192,
      "sample_finite": true,
      "sample_relative_l2_error": 0.0017906164702713708,
      "iters": 185,
      "median_ms": 11.479711532592773,
      "p10_ms": 11.387552261352539,
      "p90_ms": 11.494048118591309,
      "tflops": 95.77868090624987,
      "sm_clock_mhz": 2722.0,
      "sm_clock_peak_mhz": 2842.0,
      "power_w": 275.4,
      "power_peak_w": 302.61,
      "temperature_peak_c": 67.44,
      "utilization_gpu_median_pct": 100.0,
      "throttle_reasons_mask": null,
      "telemetry_samples": 7,
      "telemetry_active_samples": 6,
      "throttle_reasons": [],
      "flop_clk_sm": 502.66968041487286,
      "full_rate_flop_clk_sm": 1024,
      "ratio_of_full": 0.4908883597801493,
      "verdict": "CLAMPED (~half of full tensor rate)"
    },
    {
      "case": "tf32_fp32acc",
      "n": 8192,
      "sample_finite": true,
      "sample_relative_l2_error": 0.00028567218093794355,
      "iters": 92,
      "median_ms": 21.913199424743652,
      "p10_ms": 21.69001579284668,
      "p90_ms": 21.917312622070312,
      "tflops": 50.175768789584794,
      "sm_clock_mhz": 2887.0,
      "sm_clock_peak_mhz": 2902.0,
      "power_w": 238.89499999999998,
      "power_peak_w": 252.02,
      "temperature_peak_c": 66.53,
      "utilization_gpu_median_pct": 100.0,
      "throttle_reasons_mask": null,
      "telemetry_samples": 7,
      "telemetry_active_samples": 6,
      "throttle_reasons": [],
      "flop_clk_sm": 248.28427329202236,
      "full_rate_flop_clk_sm": 512,
      "ratio_of_full": 0.4849302212734812,
      "verdict": "CLAMPED (~half of full tensor rate)"
    },
    {
      "case": "fp8_fp32acc",
      "n": 8192,
      "sample_finite": true,
      "sample_relative_l2_error": 0.0017796528328153187,
      "iters": 362,
      "median_ms": 5.40937614440918,
      "p10_ms": 5.408063888549805,
      "p90_ms": 5.4185919761657715,
      "tflops": 203.26033879385372,
      "sm_clock_mhz": 2887.0,
      "sm_clock_peak_mhz": 2895.0,
      "power_w": 284.03,
      "power_peak_w": 290.0,
      "temperature_peak_c": 70.58,
      "utilization_gpu_median_pct": 100.0,
      "throttle_reasons_mask": null,
      "telemetry_samples": 7,
      "telemetry_active_samples": 6,
      "throttle_reasons": [],
      "flop_clk_sm": 1005.7911761782063,
      "full_rate_flop_clk_sm": 2048,
      "ratio_of_full": 0.4911089727432648,
      "verdict": "CLAMPED (~half of full tensor rate)"
    },
    {
      "case": "int8",
      "n": 8192,
      "sample_finite": null,
      "sample_relative_l2_error": null,
      "iters": 192,
      "median_ms": 10.455696105957031,
      "p10_ms": 10.452608108520508,
      "p90_ms": 10.458751678466797,
      "tflops": 105.15910338571948,
      "sm_clock_mhz": 2887.0,
      "sm_clock_peak_mhz": 2902.0,
      "power_w": 265.77,
      "power_peak_w": 273.33,
      "temperature_peak_c": 68.78,
      "utilization_gpu_median_pct": 100.0,
      "throttle_reasons_mask": null,
      "telemetry_samples": 7,
      "telemetry_active_samples": 6,
      "throttle_reasons": [],
      "flop_clk_sm": 520.3577781469616,
      "full_rate_flop_clk_sm": 2048,
      "ratio_of_full": 0.25408094636082107,
      "verdict": "informational (PyTorch kernel/shape dependent)"
    },
    {
      "case": "fp32_control",
      "n": 8192,
      "sample_finite": true,
      "sample_relative_l2_error": 1.5606944976811733e-06,
      "iters": 61,
      "median_ms": 33.15340805053711,
      "p10_ms": 33.115745544433594,
      "p90_ms": 33.1789436340332,
      "tflops": 33.16436204989753,
      "sm_clock_mhz": 2595.0,
      "sm_clock_peak_mhz": 2610.0,
      "power_w": 300.025,
      "power_peak_w": 307.38,
      "temperature_peak_c": 72.35,
      "utilization_gpu_median_pct": 100.0,
      "throttle_reasons_mask": null,
      "telemetry_samples": 7,
      "telemetry_active_samples": 6,
      "throttle_reasons": [],
      "flop_clk_sm": null,
      "full_rate_flop_clk_sm": null,
      "ratio_of_full": null,
      "verdict": "SIMT control (unaffected by tensor clamp)"
    }
  ],
  "paired_fp16_accumulation": {
    "order": [
      "off",
      "on",
      "on",
      "off"
    ],
    "allow_fp16_reduced_precision_reduction": true,
    "blocks": [
      {
        "allow_fp16_accumulation": false,
        "flop_clk_sm": 504.4852236264564,
        "sample_finite": true,
        "sample_relative_l2_error": 0.00019753522179958823,
        "iters": 170,
        "median_ms": 11.760272026062012,
        "p10_ms": 11.743871688842773,
        "p90_ms": 11.836031913757324,
        "tflops": 93.49372406857303,
        "sm_clock_mhz": 2647.5,
        "sm_clock_peak_mhz": 2662.0,
        "power_w": 300.17499999999995,
        "power_peak_w": 300.28,
        "temperature_peak_c": 70.9,
        "utilization_gpu_median_pct": 100.0,
        "throttle_reasons_mask": null,
        "telemetry_samples": 7,
        "telemetry_active_samples": 6,
        "throttle_reasons": []
      },
      {
        "allow_fp16_accumulation": true,
        "flop_clk_sm": 836.8537395426936,
        "sample_finite": true,
        "sample_relative_l2_error": 0.003272772815328425,
        "iters": 272,
        "median_ms": 7.274991989135742,
        "p10_ms": 7.2679362297058105,
        "p90_ms": 7.281216144561768,
        "tflops": 151.13578536141046,
        "sm_clock_mhz": 2580.0,
        "sm_clock_peak_mhz": 2587.0,
        "power_w": 299.73,
        "power_peak_w": 300.0,
        "temperature_peak_c": 74.15,
        "utilization_gpu_median_pct": 100.0,
        "throttle_reasons_mask": null,
        "telemetry_samples": 7,
        "telemetry_active_samples": 6,
        "throttle_reasons": []
      },
      {
        "allow_fp16_accumulation": true,
        "flop_clk_sm": 836.2854271987917,
        "sample_finite": true,
        "sample_relative_l2_error": 0.003272772815328425,
        "iters": 273,
        "median_ms": 7.279935836791992,
        "p10_ms": 7.273087978363037,
        "p90_ms": 7.287231922149658,
        "tflops": 151.03314815210177,
        "sm_clock_mhz": 2580.0,
        "sm_clock_peak_mhz": 2587.0,
        "power_w": 299.985,
        "power_peak_w": 300.01,
        "temperature_peak_c": 74.52,
        "utilization_gpu_median_pct": 100.0,
        "throttle_reasons_mask": null,
        "telemetry_samples": 7,
        "telemetry_active_samples": 6,
        "throttle_reasons": []
      },
      {
        "allow_fp16_accumulation": false,
        "flop_clk_sm": 501.94365624717636,
        "sample_finite": true,
        "sample_relative_l2_error": 0.00019753522179958823,
        "iters": 170,
        "median_ms": 11.689567565917969,
        "p10_ms": 11.679360389709473,
        "p90_ms": 11.697823524475098,
        "tflops": 94.05922174415838,
        "sm_clock_mhz": 2677.0,
        "sm_clock_peak_mhz": 2677.0,
        "power_w": 300.145,
        "power_peak_w": 300.28,
        "temperature_peak_c": 72.87,
        "utilization_gpu_median_pct": 100.0,
        "throttle_reasons_mask": null,
        "telemetry_samples": 7,
        "telemetry_active_samples": 6,
        "throttle_reasons": []
      }
    ],
    "pair_off_then_on": {
      "raw_tflops_ratio": 1.6165340173053735,
      "clock_normalized_ratio": 1.658827058455805
    },
    "pair_on_then_off": {
      "raw_tflops_ratio": 1.6057239827362468,
      "clock_normalized_ratio": 1.666094225498036
    }
  }
}
```

</details>

<details><summary>compat-profile.json (from the trimmed ssdiag log; SHA-256 <code>4b39783f8383c33464da62b52f593a838d02b345717957a0df06133b56411677</code>)</summary>

```json
{
  "schema": "nvuu-compat-profile/2",
  "created_utc": "2027-01-01T03:09:42Z",
  "sources": [
    {
      "file": "ssdiag-full.trimmed.txt",
      "sha256": "5ccf5b0ed1eb295c0c064ad48e092810ac2f3d19980345ba05b674e0e0ba1f8e"
    }
  ],
  "platform": {
    "os": "Windows 10 22H2 build 19045.7943",
    "cpu": "AMD Ryzen 5 5600X 6-Core Processor              (family 25 model 0x21 stepping 0, 6 cores / 12 threads)",
    "board": "System manufacturer System Product Name (board: ASUSTeK COMPUTER INC. TUF GAMING X570-PLUS (WI-FI))",
    "bios": "4408 (10/28/2022)",
    "chassis": "desktop/tower (SMBIOS chassis type 3)",
    "ram": "32678 MiB physical, 4 SMBIOS slots",
    "pci_devices": [
      "AMD Radeon RX 6500 XT (1002:743f)",
      "NVIDIA GeForce RTX 5070 Ti (10de:2c05)"
    ]
  },
  "platform_note": "",
  "gpus": [
    {
      "device_id": "10de:2c05",
      "family": "outside the tu10x/ga10x/ad10x families",
      "family_verdict": "OUT-OF-SCOPE",
      "desc": "NVIDIA GeForce RTX 5070 Ti",
      "subsys": "143C196E",
      "vbios": "98.03.58.00.23",
      "driver": "621.47",
      "bdf": "0d:00.0",
      "fields": {
        "PMC_BOOT_0": {
          "value": 456130721,
          "bucket": ""
        },
        "PSTRAPS_SET0": {
          "value": 4194432,
          "bucket": ""
        },
        "PSTRAPS_SET1": {
          "value": 33632256,
          "bucket": ""
        },
        "FB_SIZE_MIB": {
          "value": 16303,
          "bucket": ""
        },
        "GFW_PLM": {
          "value": 35727,
          "bucket": ""
        },
        "GFW_SCRATCH": {
          "value": 0,
          "bucket": ""
        },
        "VGA_WORKSPACE": {
          "value": 1,
          "bucket": ""
        },
        "WPR2_LO": {
          "value": 66734080,
          "bucket": ""
        },
        "WPR2_HI": {
          "value": 66768896,
          "bucket": ""
        },
        "GSP_CPUCTL": {
          "value": 3135199008,
          "bucket": ""
        },
        "SEC2_CPUCTL": {
          "value": 16,
          "bucket": ""
        },
        "turing 0x4096xx      READOUT_0": {
          "value": 4294966271,
          "bucket": ""
        },
        "turing 0x4096xx      SS0": {
          "value": 3135197248,
          "bucket": ""
        },
        "turing 0x4096xx      READOUT": {
          "value": 3135197248,
          "bucket": ""
        },
        "turing 0x4096xx      SS1": {
          "value": 3135197248,
          "bucket": ""
        },
        "0x823xxx amp/ada/gb  SS0": {
          "value": 326594662,
          "bucket": ""
        },
        "0x823xxx amp/ada/gb  SS1": {
          "value": 12295,
          "bucket": ""
        },
        "0x823xxx amp/ada/gb  READOUT_1": {
          "value": 12804480,
          "bucket": ""
        },
        "READOUT_3": {
          "value": 0,
          "bucket": ""
        },
        "SECURE_FEAT_OVR_QUADRO_WR": {
          "value": 2,
          "bucket": ""
        },
        "ada 4-write     WPR_CFG_PLM": {
          "value": 35727,
          "bucket": ""
        },
        "ad1x 64g-bar1   AD1X_CYA": {
          "value": 3135181056,
          "bucket": ""
        },
        "ad1x 64g-bar1   AD1X_CFG": {
          "value": 3135181056,
          "bucket": ""
        },
        "ad1x 64g-bar1   AD1X_BAR1_CAP_MIRROR": {
          "value": 3135181056,
          "bucket": ""
        },
        "LNKCAP": {
          "value": 3135181056,
          "bucket": ""
        },
        "LNKCTL_LNKSTA": {
          "value": 3135181056,
          "bucket": ""
        },
        "LNKCAP2": {
          "value": 3135181056,
          "bucket": ""
        },
        "LNKCTL2_LNKSTA2": {
          "value": 3135181056,
          "bucket": ""
        },
        "CYA_0_DISG2": {
          "value": 3135197248,
          "bucket": ""
        },
        "XP3G_STATUS0": {
          "value": 3135181056,
          "bucket": ""
        },
        "XP3G_STATUS3": {
          "value": 3135181056,
          "bucket": ""
        },
        "XP3G_OVR0": {
          "value": 3135181056,
          "bucket": ""
        },
        "XP3G_OVR3": {
          "value": 3135181056,
          "bucket": ""
        },
        "XP3G_VAL0": {
          "value": 3135181056,
          "bucket": ""
        },
        "XP3G_VAL3": {
          "value": 3135181056,
          "bucket": ""
        },
        "XP3G_PLM0": {
          "value": 3135181056,
          "bucket": ""
        },
        "XP3G_PLM4": {
          "value": 3135181056,
          "bucket": ""
        },
        "XP3G_PLM8": {
          "value": 3135181056,
          "bucket": ""
        },
        "XP3G_PLMC": {
          "value": 3135181056,
          "bucket": ""
        },
        "FUSE_OPT_FEATURE_OVR": {
          "value": 0,
          "bucket": ""
        },
        "sec-alias  DEBUG_FEAT_SW_OVR_EN": {
          "value": 0,
          "bucket": ""
        },
        "sec-alias  SECURED_BURN_FEAT_EN": {
          "value": 3135197452,
          "bucket": ""
        },
        "TPC_RECFG_G100": {
          "value": 8521608,
          "bucket": ""
        },
        "TPC_RECFG_ADA": {
          "value": 8529920,
          "bucket": ""
        },
        "DEBUG_FEAT_SW_OVR_EN": {
          "value": 0,
          "bucket": ""
        }
      }
    }
  ],
  "loader_verdicts": [],
  "note": "desktop PNY RTX 5070 Ti, read-only ssdiag 0.9.14 (issue #546)"
}
```

</details>

