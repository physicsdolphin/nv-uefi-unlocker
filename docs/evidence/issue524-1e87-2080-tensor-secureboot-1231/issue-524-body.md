# Issue #524: [Report] RTX 2080 TU104 (10de:1e87) / ASUS B850-G Win11 25H2 — Tensor UNLOCKED under Secure Boot ON (custom db cert), FP16 70 TFLOPS, link stays Gen3 x16

- Author: @napfkuchen1
- Created: 2026-12-31T17:11:26Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/524
- State: OPEN
- Labels: `documentation`, `report`, `TU10X`, `desktop`
- Archived: 2027-01-01

## Original body

## Summary

RTX 2080 (TU104, `10de:1e87`) tensor unlock **confirmed in-OS** on an AMD AM5 desktop with **Secure Boot left ON** (custom per-machine `db` certificate, no stock-key clear). FEAT override is live (`SS0=0x88888888`, `SS1=0x8`, half-rate readout cleared), ssdiag verdict `UNLOCKED`, no Code 43 / no TDR. PCIe link stays **Gen3 x16** after the run. FP16/FP32-accumulate tensor GEMM measures **70.1 TFLOPS** (clamped ceiling for this card ≈ 42) in the same boot as the read-back.

This card has no floor-swept SMs, so this is a **tensor-clamp** report, not an SM/TPC unlock.

## Tool version

- Release **v2.2.1** (`nv-uefi-unlocker-v2.2.1.zip`).
- Stick built with `make-usbroot.ps1 -Family 20` (tu10x), four-PLM all-gates payload, **unarmed** (kept the 30 s keypress confirmation, no auto-run). Firmware assets from the local Windows DriverStore (BADGE mode).

## GPU and platform

- **GPU:** NVIDIA GeForce RTX 2080, TU104, PCI `10de:1e87` SUBSYS `1E8710DE`, BDF `01:00.0`, 8 GB GDDR6, REV A1
- **VBIOS:** `90.04.0b.00.95`
- **CPU / board / BIOS:** AMD Ryzen 7 9800X3D / ASUS ROG STRIX B850-G GAMING WIFI / BIOS `1670` (2026-04-23)
- **OS / driver:** Windows 11 25H2 build 26200.5761 / NVIDIA `621.01` (32.0.16.2101), GSP firmware mode (`EnableGpuFirmware=1`)
- **Boot / Secure Boot / ReBAR:** UEFI (CSM off). **Secure Boot ON** throughout — signed `BOOTX64.EFI` with a per-machine self-signed cert and enrolled the `.cer` into `db`. ReBAR enabled in BIOS beforehand (BAR1 = 8192 MiB). No BitLocker (OS volume unencrypted), so no PCR7 recovery prompt from the `db` change.

## Procedure

1. `enable-turing-unlock.ps1` (elevated) → `EnableGpuFirmware=1` on the Turing display-class key, then a **full restart** (not hibernate). Turing legacy mode TDR-loops on the open PLM; GSP mode is required.
2. Signed the stick's `EFI\BOOT\BOOTX64.EFI` with a per-machine cert (`signtool`), enrolled the `.cer` into UEFI `db` (Key Management → Authorized Signatures → Append, Input File Format = *Public Key Certificate*).
3. Booted the stick (Secure Boot still ON), confirmed the keypress, chained into Windows.

## EFI execution result

Stick booted under Secure Boot ON and chained into Windows (card initialized, desktop up). **`loader.log` was not captured** this run (no file/serial capture of the EFI stage) — the in-OS read-back below is the downstream evidence that the pre-OS FEAT write landed; it is not a substitute for the EFI log.

## In-OS verification

`ssdiag 0.8.24`, elevated (pmxdrv **did** load under Secure Boot ON). Boot-to-stock vs. post-unlock, same card:

| Register | Stock (pre-unlock) | Post-unlock |
|---|---|---|
| turing PLM `0x409650` | `0xffffff8f` closed | `0xffffffff` OPEN |
| SS0 `0x409664` | `0x20000000` | `0x88888888` |
| SS1 `0x40966c` | `0x00000006` | `0x00000008` |
| READOUT `0x409668` | `0x00400080` | `0x00000000` [full speed] |
| CANARY_A/B | `0x0 / 0x0` cleared | `0x0164c0de / 0x0165cafe` intact |
| driver mode | LEGACY | GSP firmware |
| ssdiag verdict | closed (stock) | **UNLOCKED (override values live)** |

- **PCIe link: `LnkSta Gen3 x16`** after unlock (BAR1 still 8192 MiB) — full width retained.
- No Code 43, no TDR, display + driver normal.

(Stock column is the pre-unlock elevated ssdiag on the same card; post-unlock is the attached scrubbed dump.)

## Raw evidence

- `ssdiag-NACHHER-scrubbed.txt` attached — full post-unlock dump, system inventory (disks, volume labels, RAM part numbers) redacted; GPU/FEAT/platform lines intact.
- No `loader.log` (not captured this run).

## Performance comparison

FP16 tensor GEMM, PyTorch 2.6.0+cu124, square `n=8192`, 50 iterations, CUDA-event timed, median. **Same boot** as the read-back above.

| Path | Value | Note |
|---|---|---|
| FP16 in / FP32-accumulate (the clamped path) | **70.1 TFLOPS** | vs. clamped ceiling ≈ 42 (84.8 peak / 2) → clamp lifted |
| FP16 in / FP16-accumulate | 68.9 TFLOPS | never clamped; ≈ FP32-acc = clamped path runs full |
| BF16 in / FP32-accumulate | 6.1 TFLOPS | **excluded** — Turing SM75 has no BF16 tensor cores; non-tensor fallback |

No relocked-reboot baseline was measured, so a *locked* FP16 number is not reported (would be ≈ half). The internal check (FP32-acc ≈ FP16-acc, both ~70) and the `READOUT=full speed` register together confirm the clamp is off.

## Limitations and related reports

- No `loader.log` and no locked-vs-unlocked reboot A/B — the locked figure is derived, not measured.
- **Secure Boot ON via a custom `db` cert** is a working path here (did not clear stock keys); `pmxdrv` also loaded under SB ON.
- **Link width stayed Gen3 x16.** Related: #518 reports RTX 2080 TU104 ReBAR transaction dropping x16→x8 on **v2.3.0-rc7** — this run was **v2.2.1** and did **not** exercise that ReBAR transaction (ReBAR was set in BIOS), so it is a contrast point, not a refutation.
- Related TU104 reports: #508 (RTX 2070 SUPER, 2944 cores), #495.


---

<details>
<summary>Full post-unlock ssdiag 0.8.24 dump (scrubbed: disks / volume labels / RAM part numbers removed)</summary>

```
===== ssdiag inventory v0.8.24 (read-only; no admin, no driver) =====
OS:      Windows 11 25H2 build 26200.5761
CPU:     AMD Ryzen 7 9800X3D 8-Core Processor            (family 26 model 0x44 stepping 0, 8 cores / 16 threads)
BOARD:   ASUS System Product Name (board: ASUSTeK COMPUTER INC. ROG STRIX B850-G GAMING WIFI)
BIOS:    1670 (04/23/2026)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
PCI DEV: AMD PCI (1022:14de)
PCI DEV: AMD PSP 11.0 Device (1022:1649)
PCI DEV: AMD SMBUS (1022:790b)
PCI DEV: Downstream-Switchport f├╝r PCI-Express (1022:43f5)
PCI DEV: High Definition Audio-Controller (1022:15e3)
PCI DEV: High Definition Audio-Controller (10de:10f8)
PCI DEV: Intel(R) Ethernet Controller I226-V (8086:125c)
PCI DEV: NVIDIA GeForce RTX 2080 (10de:1e87)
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
PCI DEV: PCI-Ger├ñt (10de:1ad9)
PCI DEV: Realtek 8922AE WiFi 7 PCI-E NIC (10ec:8922)
PCI DEV: Standardm├ñ├ƒiger NVM Express-Controller (144d:a80d)
PCI DEV: Standardm├ñ├ƒiger NVM Express-Controller (15b7:5002)
PCI DEV: Standardm├ñ├ƒiger NVM Express-Controller (c0a9:5419)
PCI DEV: Standardm├ñ├ƒiger SATA AHCI- Controller (1022:43f6)
PCI DEV: USB-xHCI-kompatibler Hostcontroller (1022:15b6)
PCI DEV: USB-xHCI-kompatibler Hostcontroller (1022:15b7)
PCI DEV: USB-xHCI-kompatibler Hostcontroller (1022:15b8)
PCI DEV: USB-xHCI-kompatibler Hostcontroller (1022:43fc)
PCI DEV: USB-xHCI-kompatibler Hostcontroller (10de:1ad8)
PCI DEV: Upstream-Switchport f├╝r PCI-Express (1022:43f4)
GPU 1: NVIDIA GeForce RTX 2080
GPU 1 PCI: 10de:1e87 SUBSYS 1E8710DE BDF 01:00.0
GPU 1 family: tu10x (Turing) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 90.04.0b.00.95 (nvapi)
GPU 1 driver: 32.0.16.2101 (621.01), dated 10-19-2026; EnableGpuFirmware = 1 (GSP firmware mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1
===== end inventory =====
PLATFORM: vulnerable-driver blocklist = ON
PLATFORM: core isolation (HVCI)       = ON
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = ON
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI may still say 2; fail-closed below)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
PLATFORM: Secure Boot is ON - the pinned pmxdrv.sys may not load here.
  It is cross-signed (Intel/COMODO, no Microsoft root, signing cert issued
  after the 2015-07-29 cutoff), which fits none of the DSE carve-outs - but
  field reports show the probe running on some Secure Boot ON hosts, so this
  is a caution, not a verdict: just try. If the load fails, the driver-free
  path is the EFI read-only sampler.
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
ADVISORY: Secure Boot ON - the EFI stick needs the FFS/driver form or a db-signed EFI; the in-OS ssdiag probe may not load here (field reports show it running on some SB-ON machines - just try it) (FAQ: Secure Boot)
transport: pmxdrv
1 NVIDIA GPU function(s) discovered
===== GPU 1/1: PCI\VEN_10DE&DEV_1E87&SUBSYS_1E8710DE&REV_A1\4&1babdf5b&0&0009 =====
ranges:
  de000000-deffffff (16 MiB)
  fa00000000-fbffffffff (8192 MiB)
  fc00000000-fc01ffffff (32 MiB)
config-space ReBAR (bus 1 dev 0 fn 0): cap @0x0bb0 - 3 resizable BAR(s)
  BAR0 supported [16M] current 16 MiB (size_idx 4)
  BAR1 supported [8G/4G/2G/1G/512M/256M/128M/64M] current 8192 MiB (size_idx 13)
  BAR3 supported [32M] current 32 MiB (size_idx 5)
config-space link caps (bus 1 dev 0 fn 0): LnkCap max Gen3 x16 | LnkSta Gen3 x16 | LnkCap2 [Gen1,Gen2,Gen3] | LnkCtl2 TLS Gen3
XVE-RESET (config 0x700): = 0x00020ffe bit17=1 (coupling bit set)
POWER: card PMCSR = D0 (0x0008)
POWER: root port 00:01.1 VEN_1022&DEV_14DB PMCSR = D0 (0x0000) -> rail intact (only D3cold of the port runs _OFF)
POWER: RTD3 policy = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1 - EnableRuntimePowerManagement on the adapter driver key
BAR0: de000000
--- core/debug block ---
  PMC_BOOT_0             0x00000000= 0x164000a1
  PSTRAPS_SET0           0x00101000= 0x80400080
  PSTRAPS_SET1           0x0010100c= 0x82513000
  FB_SIZE_MIB            0x001183a4= 0xbadf5040 [PRIV_VIOLATION]
  GFW_PLM                0x00118128= 0xffffff8f
  GFW_SCRATCH            0x00118234= 0x000003ff
  BSI_SCRATCH15          0x001180fc= 0x6a2001bf
  VGA_WORKSPACE          0x00625f04= 0x00000001
  WPR2_LO                0x001fa824= 0x01fce000
  WPR2_HI                0x001fa828= 0x01ffee00
  MMU_PLM                0x001fa7c8= 0xbadf5040 [PRIV_VIOLATION]
  MMU_LOCK_LO            0x001fa82c= 0x1ffffff0
  MMU_LOCK_HI            0x001fa830= 0x00000000
  GSP_CPUCTL             0x00110100= 0x00000010
  GSP_EXCI               0x001100d0= 0x00000000
  SEC2_CPUCTL            0x00840100= 0x00000020
  SEC2_MBOX0             0x00840040= 0x00000000
  SEC2_MBOX1             0x00840044= 0x00000000
  SEC2_EXCI              0x008400d0= 0x00003911
  FUSE_VER_DECODE        0x008241c0= 0xbadf5040 [PRIV_VIOLATION]
CANARY_A/B (loader-written)  = 0x0164c0de/0x0165cafe -> intact
  PSTRAPS: BAR1 index 5 = 2GiB   BAR0 = 16MiB   BAR3 = 2xBAR0   override_en = 1   LTC/FBP(PTOP 0x22450) = 2
--- FEAT cluster (all mapped families, cross-visibility) ---
  turing 0x4096xx      PLM       0x00409650= 0xffffffff (OPEN)
  turing 0x4096xx      SS0       0x00409664= 0x88888888 [0* 0* 0* 0* 0* 0* 0* 0*]
  turing 0x4096xx      READOUT   0x00409668= 0x00000000 [full speed]
  turing 0x4096xx      SS1       0x0040966c= 0x00000008 [0*]
  0x823xxx amp/ada/gb  PLM       0x00823804= 0xbadf5040 (closed (non-standard))
  0x823xxx amp/ada/gb  SS0       0x0082381c= 0xbadf5040 [. r4 . r5 ?7* ?5* 1/4* 1/8*]
  0x823xxx amp/ada/gb  SS1       0x00823820= 0xbadf5040 [.]
  0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0xbadf5040 [PRIV_VIOLATION]
--- family-specific lines (safe reads; badf on the wrong die is expected) ---
  ada 4-write     WPR_PLM                0x001fa7c4= 0xbadf5040 (closed (non-standard); vs 0xffffff8f +0x40 -0x4520af8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ada 4-write     WPR_CFG_PLM            0x001fa7cc= 0xbadf5040 (closed (non-standard); vs 0xffffff8f +0x40 -0x4520af8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ada 4-write     FBPA_PLM               0x009a0148= 0xffffffcf (closed (non-standard); vs 0xffffff8f +0x40 -0x0 [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ad1x 64g-bar1   AD1X_CYA               0x00088724= 0x0000000d
  ad1x 64g-bar1   AD1X_CFG               0x00088dcc= 0x00000002
  ad1x 64g-bar1   AD1X_XVE_PLM           0x00088ff4= 0xbadf5040 (closed (non-standard); vs 0xffffff8f +0x40 -0x4520af8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  ad1x 64g-bar1   AD1X_BAR1_CAP_MIRROR   0x00088bbc= 0x0003fc00
  ada fuse/tpc    FUSE_CTRL              0x00820000= 0x40040000
  ada fuse/tpc    FUSE_ADDR              0x00820004= 0x00000000
  ada fuse/tpc    FUSE_REG_50            0x00820050= 0xbadf5040 [PRIV_VIOLATION]
  ada fuse/tpc    FUSE_REG_54            0x00820054= 0x00000015
  ada fuse/tpc    FUSE_DEBUGCTRL         0x00820060= 0x00000000
  ada fuse/tpc    DISABLE_FUSE_PROG      0x0082007c= 0xbadf5040 [PRIV_VIOLATION]
  ada fuse/tpc    OPT_GPC_DISABLE        0x00820350= 0xbadf5040 [PRIV_VIOLATION]
  ada fuse/tpc    OPT_GPC_DEFECTIVE      0x008205c4= 0xbadf5040 [PRIV_VIOLATION]
  ada fuse/tpc    CTRL_OPT_9C8           0x008209c8= 0xbadf5040 [PRIV_VIOLATION]
--- pcie/gen2 probe (field round 3 union: cmp50hx patch04 + cmpunlocker 0007 + bar1 + L2) ---
  LNKCAP             0x00088084= 0x00454d03
  LNKCTL_LNKSTA      0x00088088= 0x11030140
  LNKCAP2            0x000880a4= 0x0000000e
  LNKCTL2_LNKSTA2    0x000880a8= 0x001f0003
  PRIV_MISC_1        0x0008841c= 0x20b40500
  VSEC_DEVICE        0x0008860c= 0x00001801
  VSEC_HIERARCHY     0x00088610= 0x00001001
  XVE_OVR_LTSSM      0x0008872c= 0x00000000
  XVE_B_PLM          0x00088ab4= 0xffffff8f (closed (stock))
  XVE_D0_PLM         0x00088fe8= 0xbadf5040 (closed (non-standard); vs 0xffffff8f +0x40 -0x4520af8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XVE_D4_PLM         0x00088fec= 0xbadf5040 (closed (non-standard); vs 0xffffff8f +0x40 -0x4520af8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XVE_D8_PLM         0x00088ff0= 0xbadf5040 (closed (non-standard); vs 0xffffff8f +0x40 -0x4520af8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  XVE_C_PLM          0x00088ff8= 0xbadf5040 (closed (non-standard); vs 0xffffff8f +0x40 -0x4520af8f [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])
  LINK_CONFIG_0      0x0008c040= 0x80045800
  PL_LINK_RATE       0x0008c1c0= 0x00130036
  CYA_0_DISG2        0x0008c2c0= 0x060731b2
  XP3G_STATUS0       0x0008e100= 0x00000000
  XP3G_STATUS3       0x0008e10c= 0x16480000
  XP3G_OVR0          0x0008e110= 0x00000000
  XP3G_OVR3          0x0008e11c= 0x00000000
  XP3G_VAL0          0x0008e120= 0x00000000
  XP3G_VAL3          0x0008e12c= 0x00000000
  XP3G_PLM0          0x0008e1b0= 0xffffffff (OPEN)
  XP3G_PLM4          0x0008e1b4= 0xbadf5040 [PRIV_VIOLATION]
  XP3G_PLM8          0x0008e1b8= 0xbadf5040 [PRIV_VIOLATION]
  XP3G_PLMC          0x0008e1bc= 0xbadf5040 [PRIV_VIOLATION]
  OPT_GPC_DISABLE    0x00820350= 0xbadf5040 [PRIV_VIOLATION]
  OPT_MAGIC          0x00820520= 0xbadf5040 [PRIV_VIOLATION]
  OPT_GEN23          0x0082057c= 0xbadf5040 [PRIV_VIOLATION]
  OPT_GEN3           0x00820580= 0xbadf5040 [PRIV_VIOLATION]
  L2_CANDIDATE       0x00821200= 0xbadf5040 [PRIV_VIOLATION]
  L2_SW_MASK         0x00822080= 0xbadf5040 [PRIV_VIOLATION]
  L2_EFF_MASK        0x00822900= 0xbadf5040 [PRIV_VIOLATION]
  GA100_SM_OVR_RGN 0x00820a00..0x00820b1c (guard/island/tail; island 0x820a40+4g = RECONF-cancel OVR per cmpunlocker#55/#58)
    [guard] 0x00820a00 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [guard] 0x00820a20 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [island] 0x00820a40 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [island] 0x00820a60 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [island] 0x00820a80 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [island] 0x00820aa0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [tail] 0x00820ac0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [tail] 0x00820ae0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    [tail] 0x00820b00 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  GA100_SM_STAT 0x00820c38
 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
--- ampere/ada FEAT sweep (M1 cluster) ---
         0x00823800 0x00823808 0x0082380c 0x00823810 0x00823814 0x00823824 0x00823828 0x0082382c 0x00823b00
   value 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
--- PLM survey (cmp170hx 26-register union) ---
  0x008200d0=0xbadf5040  0x008200d4=0xbadf5040
  0x008200d8=0xbadf5040  0x008200dc=0xbadf5040
  0x008200e0=0xffffff8f  0x008200e4=0xffffff8f
  0x008200e8=0xbadf5040  0x008200ec=0xbadf5040
  0x008200f0=0xbadf5040  0x008200f4=0xffffff8f
  0x008200fc=0xffffffff  0x00823800=0xbadf5040
  0x00823804=0xbadf5040  0x00823b00=0xbadf5040
  0x009a0008=0x49a40a0a  0x009a000c=0xff053977
  0x009a0148=0xffffffcf  0x009a014c=0xbadf5040
  0x009a0168=0xffffffcf  0x009a03f0=0xbadf5040
  0x009a0554=0xffffffcf  0x009a0bfc=0x0d041f27
  0x00100b10=0xffffff8f  0x00100b38=0xffffff8f
  0x00100b84=0xffffff88  0x00100b9c=0xbadf5040
  FUSE_OPT_FEATURE_OVR   0x008203f0= 0xbadf5040 [PRIV_VIOLATION]
  FUSE_VER               0x00824140= 0xbadf5040 [PRIV_VIOLATION]
--- ga100 vfi dictionary (kate-land/ga100vfi; read-only, cross-die probe) ---
  fusectl    FUSECTRL                   0x00820000= 0x40040000
  fusectl    FUSEADDR                   0x00820004= 0x00000000
  fusectl    EN_SW_OVERRIDE             0x00820040= 0x00000000
  fusectl    FUSEDEBUG                  0x00820060= 0x00000000
  fusectl    CRC_STATUS                 0x00820070= 0xbadf5040 [PRIV_VIOLATION]
  fusectl    ENABLE_FUSE_PROG_STAT      0x00820078= 0xbadf5040 [PRIV_VIOLATION]
  fusectl    DISABLE_FUSE_PROG_STAT     0x0082007c= 0xbadf5040 [PRIV_VIOLATION]
  fusectl    DISABLE_SW_OVR_STAT        0x00820084= 0xbadf5040 [PRIV_VIOLATION]
  fusectl    FUSEWDATA_PLM              0x008200f4= 0xffffff8f (closed (stock))
  fusectl    FUSECTRL_PLM               0x008200f8= 0xffffffff (OPEN)
  fusectl    FUSEOPT_PLM                0x008200fc= 0xffffffff (OPEN)
  fusectl    RING_GLOBAL_CTL            0x00120060= 0x00000000
  fusectl    RING_RESET_PLM             0x001200a0= 0xffffff8f (closed (stock))
  sec-alias  DEBUG_FEAT_SW_OVR_EN       0x00820148= 0x00000000
  sec-alias  IST_DEBUG_FA               0x00820158= 0x00000000
  sec-alias  PRIV_SEC_EN                0x00820434= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_PRI_SRC_ISO_EN      0x00820410= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  PRIVKEY_ACC_DIS            0x00820324= 0x00000000
  sec-alias  SFK_ACC_DIS                0x008205a8= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_PMU_DEBUG_DIS       0x00820640= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_SECENG_DEBUG_DIS    0x0082063c= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_NVDEC_DEBUG_DIS     0x00820644= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_MINION_DEBUG_DIS    0x008206fc= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_GSP_DEBUG_DIS       0x0082074c= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  HDCP_RAM_ACCESS_DIS        0x008207f4= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  DEBUG_SW_OVR_EN            0x00820e20= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  XV2CLK_RETIME_DIS          0x00821064= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_FUSE_RESENSE_DIS    0x00821058= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURED_BURN_FEAT_EN       0x00821108= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_XUSB_DEBUG_DIS      0x00820b98= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_FUSE_WDATA_WR_SEC   0x0082048c= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  DEVID_SW_OVR_DIS           0x00820584= 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_DP         0x00820224= 0x00000000
  speed-sel  SM_SPEED_SELECT_FFMA       0x0082059c= 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_FMLA16     0x008207d4= 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_FMLA32     0x008207d8= 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_IMLA0      0x008207dc= 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_IMLA1      0x008207e0= 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_IMLA2      0x008207e4= 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_IMLA3      0x008207e8= 0xbadf5040 [PRIV_VIOLATION]
  speed-sel  SM_SPEED_SELECT_IMLA4      0x008207ec= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_HALF_FBPA             0x00820c00= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_DISPLAY               0x00820c04= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_DISP_HEAD             0x00820c08= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_NVJPG                 0x00820c0c= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_HALF_LTC              0x00820c10= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_FBIO                  0x00820c14= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_FBPA                  0x00820c18= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_GPC                   0x00820c1c= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_PERLINK               0x00820c20= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_NVDEC                 0x00820c24= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_SEC                   0x00820c28= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_PCIE_LANE             0x00820c2c= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_SPARE_FS              0x00820c30= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_FB_CONFIG             0x00820c34= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_FBP                   0x00820d38= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_NVENC                 0x00820d68= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_GC6_ISLAND            0x00820d6c= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_NVLINK                0x00820db8= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_SYS_PIPE              0x00820e30= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_OFA                   0x00820e34= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBIO_DISABLE               0x0082036c= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBIO_DEFECTIVE             0x008205d4= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBPA_DISABLE               0x00820368= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBPA_DEFECTIVE             0x008205d0= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBP_DISABLE                0x00820364= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBP_DEFECTIVE              0x008205cc= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PES_DISABLE                0x00820690= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PES_DEFECTIVE              0x00820698= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    ROP_L2_DISABLE             0x008202c4= 0x00000000
  opt-dis    ROP_L2_DEFECTIVE           0x008205e8= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVDEC_DISABLE              0x00820378= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVDEC_DEFECTIVE            0x008205e0= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVENC_DISABLE              0x00820414= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVENC_DEFECTIVE            0x008205dc= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVJPG_DISABLE              0x00820370= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVJPG_DEFECTIVE            0x008205bc= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    OFA_DISABLE                0x008202d8= 0x00000000
  opt-dis    OFA_DEFECTIVE              0x008202f0= 0x00000000
  opt-dis    NVLINK_DISABLE             0x00820684= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVLINK_DEFECTIVE           0x0082068c= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    SYS_PIPE_DISABLE           0x008203a4= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    SYS_PIPE_DEFECTIVE         0x008203ac= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    DISPLAY_DISABLE            0x0082037c= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    DISPLAY_DEFECTIVE          0x008205d8= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    DISP_HEAD_DISABLE          0x00820418= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PCIE_LANE_DISABLE          0x00820394= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PCIE_LANE_DEFECTIVE        0x008205e4= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    PERLINK_DISABLE            0x008207f0= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    SEC_DISABLE                0x008204fc= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    GC6_ISLAND_DISABLE         0x00820568= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    HALF_FBPA_ENABLE           0x0082049c= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    HALF_LTC_ENABLE            0x0082060c= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FB_CONFIG                  0x00820328= 0x00000000
  opt-dis    GEN3_SPEED_DISABLE         0x00820250= 0x00000003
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
  cp-shadow  FBP_DISABLE_CP             0x00820234= 0x00000000
  cp-shadow  GPC_DISABLE_CP             0x0082022c= 0x00000000
  cp-shadow  TPC_GPC0_DISABLE_CP        0x00820230= 0x00000000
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
  cp-shadow  ROP_L2_DISABLE_CP          0x008202e4= 0x00000000
  cp-shadow  OFA_DISABLE_CP             0x008202ec= 0x00000000
  cp-shadow  PCIE_LANE_DISABLE_CP       0x00820248= 0x00000003
  cp-shadow  DISPLAY_DISABLE_CP         0x0082024c= 0x00000001
  cp-shadow  DISP_HEAD_DISABLE_CP       0x00820450= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  SYS_PIPE_DISABLE_CP        0x008203a8= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  PES_DISABLE_CP             0x00820694= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  NVLINK_DISABLE_CP          0x00820688= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FB_CONFIG_CP_ANCHOR        0x00820328= 0x00000000
  PES_GPC        0x00820dbc 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  PES_GPC        0x00820ddc 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  LTC_FBP        0x00820d70 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  LTC_FBP        0x00820d90 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_GPC        0x00820c38 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_GPC        0x00820c58 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_GPC        0x00820c78 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_GPC        0x00820c98 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_DIS        0x00820760 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_DIS        0x00820780 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_RECFG_G100 0x00820788 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_RECFG_G100 0x008207a8 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_RECFG_ADA  0x00822800 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  TPC_RECFG_ADA  0x00822820 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  ROP_GPC_ADA    0x00822880 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  ROP_GPC_ADA    0x008228a0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  --- i237 disassembly round (595.44.15-sourced; read-only) ---
  CLK_TRIMS (10-bit words: bits[5:0] signed-6 temp, bits[9:6] signed-4 volt)
    0x008213a0 = 0xbadf5040 [PRIV_VIOLATION]
    0x008213a4 = 0xbadf5040 [PRIV_VIOLATION]
    0x008213a8 = 0xbadf5040 [PRIV_VIOLATION]
    0x008213ac = 0xbadf5040 [PRIV_VIOLATION]
    0x008213b0 = 0xbadf5040 [PRIV_VIOLATION]
    0x008213b4 = 0xbadf5040 [PRIV_VIOLATION]
    0x008213b8 = 0xbadf5040 [PRIV_VIOLATION]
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
    FBP[0] 0x00821200 cand=0xbadf5040 sw=0xbadf5040 eff=0xbadf5040 pred=n/a
    FBP[1] 0x00821204 cand=0xbadf5040 sw=0xbadf5040 eff=0xbadf5040 pred=n/a
    FBP[2] 0x00821208 cand=0xbadf5040 sw=0xbadf5040 eff=0xbadf5040 pred=n/a
    FBP[3] 0x0082120c cand=0xbadf5040 sw=0xbadf5040 eff=0xbadf5040 pred=n/a
    FBP[4] 0x00821210 cand=0xbadf5040 sw=0xbadf5040 eff=0xbadf5040 pred=n/a
    FBP[5] 0x00821214 cand=0xbadf5040 sw=0xbadf5040 eff=0xbadf5040 pred=n/a
  L2_DEF_FBP 0x821220+4f (per-FBP slice-defect): 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
  OBJFUSE_248 (0x557bd4 paths: 0x821224; fbp<2 0x8220c0/c4; fbp>=2 0x822100+4f)
    OBJ248_821224  0x00821224= 0xbadf5040
    OBJ248_FBP0    0x008220c0= 0xbadf5040
    OBJ248_FBP1    0x008220c4= 0xbadf5040
    OBJ248_FBP2    0x00822100= 0xbadf5040
    OBJ248_FBP3    0x00822104= 0xbadf5040
    OBJ248_FBP4    0x00822108= 0xbadf5040
    OBJ248_FBP5    0x0082210c= 0xbadf5040
  FBPA_TRIM (0x8211c0..0x821240; per-FBPA mem/PHY trim fuses, ex-L2_DEF_SCAN; DEF hunt stays at OBJFUSE +0x248)
    0x008211c0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x008211e0 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821200 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821220 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040 0xbadf5040
    0x00821240 0xbadf5040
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
  APP08_GATE_Q1 0x008203f4 = 0xbadf5040 bit0=0 (OBJFUSE query 0xff000001; retail 0)
  APP08_GATE_Q5 0x008204e4 = 0xbadf5040 bit0=0 (OBJFUSE query 0xff000005; retail 1)
  APP08_HELPER_944C = ? ((q1&1)!=0 || (q5&1)==0)
  PLM_PL2_WE 0x00823b24 = 0xbadf5040 bit6=? (VBIOS app08 gate)
  PLM_PL2_WE 0x00823b28 = 0xbadf5040 bit6=? (VBIOS app08 gate)
  APP08_WRITE_GATE = ? (PL2 pair bit6=1/1 + helper 0x944c; DMEM8[0x646]/[0x64d] are ROM-internal)
  --- ga100-ff-tools cross round (kprinssu map; read-only) ---
  IFF_RECORD 0x00820050 = 0xbadf5040 [PRIV_VIOLATION] (row-range decode needs a plain word; TU106 PL0-blocks it)
  MAGIC_D_BITS 0x00820520 = 0xbadf5040 [PRIV_VIOLATION] (bit decode needs a plain word)
  LTS_L2SLICE (per-LTC 4-bit slice mask = (~val>>10)&0xf; flat 0x14002c + 0x2000*K)
    LTC[ 0] 0x0014002c = 0x00000044 slices=1111 (4/4)
    LTC[ 1] 0x0014202c = 0x00000044 slices=1111 (4/4)
    LTC[ 2] 0x0014402c = 0x00000044 slices=1111 (4/4)
    LTC[ 3] 0x0014602c = 0x00000044 slices=1111 (4/4)
    LTC[ 4] 0x0014802c = 0x00000044 slices=1111 (4/4)
    LTC[ 5] 0x0014a02c = 0x00000044 slices=1111 (4/4)
    LTC[ 6] 0x0014c02c = 0x00000044 slices=1111 (4/4)
    LTC[ 7] 0x0014e02c = 0x00000044 slices=1111 (4/4)
    LTC[ 8] 0x0015002c = 0xbadf2038 [FLOORSWEPT]
    LTC[ 9] 0x0015202c = 0xbadf2039 [FLOORSWEPT]
    LTC[10] 0x0015402c = 0xbadf203a [FLOORSWEPT]
    LTC[11] 0x0015602c = 0xbadf203b [FLOORSWEPT]
    BCAST     0x0017e02c = 0x00000044 slices=1111 (4/4)
    LTCNT_LO  0x0017e000 = 0x00000008 ltcnt=8
    LTCNT_HI  0x0017e27c = 0x02000008 ltcnt=8
    LTCNT_SRC 0x0012006c = 0x00000008 ltcnt=8
  note: ga100 offsets, NV_FUSE_OPT_ prefix dropped; badf5040 = word exists behind a PLM,
  plain value = read it with GA100 semantics, ffffffff/badf1100 = not decoded here (AD10x fuse-PLM relocation precedent)
--- turing fuse bank (ga100 dictionary at -0x7FF000; #13 / cold-values TU104) ---
  fusectl    FUSECTRL                   0x00021000= 0xc0040000
  fusectl    FUSEADDR                   0x00021004= 0x000000ff
  fusectl    EN_SW_OVERRIDE             0x00021040= 0x00000000
  fusectl    FUSEDEBUG                  0x00021060= 0x00000000
  fusectl    CRC_STATUS                 0x00021070= 0xbadf5040 [PRIV_VIOLATION]
  fusectl    ENABLE_FUSE_PROG_STAT      0x00021078= 0xbadf5040 [PRIV_VIOLATION]
  fusectl    DISABLE_FUSE_PROG_STAT     0x0002107c= 0xbadf5040 [PRIV_VIOLATION]
  fusectl    DISABLE_SW_OVR_STAT        0x00021084= 0xbadf5040 [PRIV_VIOLATION]
  fusectl    FUSEWDATA_PLM              0x000210f4= 0xffffff8f (closed (stock))
  fusectl    FUSECTRL_PLM               0x000210f8= 0xffffffff (OPEN)
  fusectl    FUSEOPT_PLM                0x000210fc= 0xffffffff (OPEN)
  sec-alias  DEBUG_FEAT_SW_OVR_EN       0x00021148= 0x00000001
  sec-alias  IST_DEBUG_FA               0x00021158= 0x00000000
  sec-alias  PRIV_SEC_EN                0x00021434= 0x00000001
  sec-alias  SECURE_PRI_SRC_ISO_EN      0x00021410= 0x00000001
  sec-alias  PRIVKEY_ACC_DIS            0x00021324= 0x00000004
  sec-alias  SFK_ACC_DIS                0x000215a8= 0x00000001
  sec-alias  SECURE_PMU_DEBUG_DIS       0x00021640= 0x00000001
  sec-alias  SECURE_SECENG_DEBUG_DIS    0x0002163c= 0x00000001
  sec-alias  SECURE_NVDEC_DEBUG_DIS     0x00021644= 0x00000001
  sec-alias  SECURE_MINION_DEBUG_DIS    0x000216fc= 0x00000001
  sec-alias  SECURE_GSP_DEBUG_DIS       0x0002174c= 0x00000001
  sec-alias  HDCP_RAM_ACCESS_DIS        0x000217f4= 0x00000001
  sec-alias  DEBUG_SW_OVR_EN            0x00021e20= 0x00000000
  sec-alias  XV2CLK_RETIME_DIS          0x00022064= 0xbadf1100 [UNDECODED]
  sec-alias  SECURE_FUSE_RESENSE_DIS    0x00022058= 0xbadf1100 [UNDECODED]
  sec-alias  SECURED_BURN_FEAT_EN       0x00022108= 0xbadf1100 [UNDECODED]
  sec-alias  SECURE_XUSB_DEBUG_DIS      0x00021b98= 0xbadf5040 [PRIV_VIOLATION]
  sec-alias  SECURE_FUSE_WDATA_WR_SEC   0x0002148c= 0x00000001
  sec-alias  DEVID_SW_OVR_DIS           0x00021584= 0x00000001
  speed-sel  SM_SPEED_SELECT_DP         0x00021224= 0x00000000
  speed-sel  SM_SPEED_SELECT_FFMA       0x0002159c= 0x00000000
  speed-sel  SM_SPEED_SELECT_FMLA16     0x000217d4= 0x00000000
  speed-sel  SM_SPEED_SELECT_FMLA32     0x000217d8= 0x00000001
  speed-sel  SM_SPEED_SELECT_IMLA0      0x000217dc= 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA1      0x000217e0= 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA2      0x000217e4= 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA3      0x000217e8= 0x00000000
  speed-sel  SM_SPEED_SELECT_IMLA4      0x000217ec= 0x00000001
  status-opt STAT_HALF_FBPA             0x00021c00= 0x00000000
  status-opt STAT_DISPLAY               0x00021c04= 0x00000000
  status-opt STAT_DISP_HEAD             0x00021c08= 0x00000000
  status-opt STAT_NVJPG                 0x00021c0c= 0x00000001
  status-opt STAT_HALF_LTC              0x00021c10= 0x00000000
  status-opt STAT_FBIO                  0x00021c14= 0x00000000
  status-opt STAT_FBPA                  0x00021c18= 0x00000000
  status-opt STAT_GPC                   0x00021c1c= 0x00000000
  status-opt STAT_PERLINK               0x00021c20= 0x00000000
  status-opt STAT_NVDEC                 0x00021c24= 0x00000004
  status-opt STAT_SEC                   0x00021c28= 0x00000000
  status-opt STAT_PCIE_LANE             0x00021c2c= 0x00000000
  status-opt STAT_SPARE_FS              0x00021c30= 0x00000000
  status-opt STAT_FB_CONFIG             0x00021c34= 0x00000000
  status-opt STAT_FBP                   0x00021d38= 0x000000f0
  status-opt STAT_NVENC                 0x00021d68= 0x00000002
  status-opt STAT_GC6_ISLAND            0x00021d6c= 0x00000000
  status-opt STAT_NVLINK                0x00021db8= 0x00000000
  status-opt STAT_SYS_PIPE              0x00021e30= 0xbadf5040 [PRIV_VIOLATION]
  status-opt STAT_OFA                   0x00021e34= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    FBIO_DISABLE               0x0002136c= 0x00000000
  opt-dis    FBIO_DEFECTIVE             0x000215d4= 0x00000000
  opt-dis    FBPA_DISABLE               0x00021368= 0x00000000
  opt-dis    FBPA_DEFECTIVE             0x000215d0= 0x00000000
  opt-dis    FBP_DISABLE                0x00021364= 0x00000000
  opt-dis    FBP_DEFECTIVE              0x000215cc= 0x00000000
  opt-dis    PES_DISABLE                0x00021690= 0x00000000
  opt-dis    PES_DEFECTIVE              0x00021698= 0x00000000
  opt-dis    ROP_L2_DISABLE             0x000212c4= 0x00000000
  opt-dis    ROP_L2_DEFECTIVE           0x000215e8= 0x00000000
  opt-dis    NVDEC_DISABLE              0x00021378= 0x00000000
  opt-dis    NVDEC_DEFECTIVE            0x000215e0= 0x00000000
  opt-dis    NVENC_DISABLE              0x00021414= 0x00000000
  opt-dis    NVENC_DEFECTIVE            0x000215dc= 0x00000000
  opt-dis    NVJPG_DISABLE              0x00021370= 0x00000000
  opt-dis    NVJPG_DEFECTIVE            0x000215bc= 0x00000000
  opt-dis    OFA_DISABLE                0x000212d8= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    OFA_DEFECTIVE              0x000212f0= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    NVLINK_DISABLE             0x00021684= 0x00000000
  opt-dis    NVLINK_DEFECTIVE           0x0002168c= 0x00000000
  opt-dis    SYS_PIPE_DISABLE           0x000213a4= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    SYS_PIPE_DEFECTIVE         0x000213ac= 0xbadf5040 [PRIV_VIOLATION]
  opt-dis    DISPLAY_DISABLE            0x0002137c= 0x00000000
  opt-dis    DISPLAY_DEFECTIVE          0x000215d8= 0x00000000
  opt-dis    DISP_HEAD_DISABLE          0x00021418= 0x00000000
  opt-dis    PCIE_LANE_DISABLE          0x00021394= 0x00000000
  opt-dis    PCIE_LANE_DEFECTIVE        0x000215e4= 0x00000000
  opt-dis    PERLINK_DISABLE            0x000217f0= 0x00000000
  opt-dis    SEC_DISABLE                0x000214fc= 0x00000000
  opt-dis    GC6_ISLAND_DISABLE         0x00021568= 0x00000000
  opt-dis    HALF_FBPA_ENABLE           0x0002149c= 0x00000000
  opt-dis    HALF_LTC_ENABLE            0x0002160c= 0x00000000
  opt-dis    FB_CONFIG                  0x00021328= 0x00000000
  opt-dis    GEN3_SPEED_DISABLE         0x00021250= 0x00000000
  devid      PCIE_DEVIDA                0x000214d8= 0x00001e87
  devid      PCIE_DEVIDB                0x0002156c= 0x00001ec7
  devid      PCIE_MAGIC_A               0x00021558= 0x00000000
  devid      PCIE_MAGIC_B               0x00021518= 0x00000000
  devid      PCIE_MAGIC_C               0x0002151c= 0x00000000
  devid      PCIE_MAGIC_D               0x00021520= 0x16480000
  tpc-def    TPC_GPC0_DEFECTIVE         0x000215c8= 0x00000000
  tpc-def    TPC_GPC1_DEFECTIVE         0x00021508= 0x00000000
  tpc-def    TPC_GPC2_DEFECTIVE         0x0002150c= 0x00000000
  tpc-def    TPC_GPC3_DEFECTIVE         0x00021514= 0x00000000
  tpc-def    TPC_GPC4_DEFECTIVE         0x00021564= 0x00000000
  tpc-def    TPC_GPC5_DEFECTIVE         0x000215ac= 0x00000000
  tpc-def    TPC_GPC6_DEFECTIVE         0x00021b84= 0xbadf5040 [PRIV_VIOLATION]
  tpc-def    TPC_GPC7_DEFECTIVE         0x00021b80= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FBP_DISABLE_CP             0x00021234= 0x00000000
  cp-shadow  GPC_DISABLE_CP             0x0002122c= 0x00000000
  cp-shadow  TPC_GPC0_DISABLE_CP        0x00021230= 0x00000000
  cp-shadow  TPC_GPC1_DISABLE_CP        0x00021504= 0x00000000
  cp-shadow  TPC_GPC2_DISABLE_CP        0x000215f4= 0x00000000
  cp-shadow  TPC_GPC3_DISABLE_CP        0x000215a0= 0x00000000
  cp-shadow  TPC_GPC4_DISABLE_CP        0x000214c4= 0x00000000
  cp-shadow  TPC_GPC5_DISABLE_CP        0x000214cc= 0x00000000
  cp-shadow  TPC_GPC6_DISABLE_CP        0x00021b8c= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  TPC_GPC7_DISABLE_CP        0x00021b88= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  FBIO_DISABLE_CP            0x00021460= 0x00000000
  cp-shadow  FBPA_DISABLE_CP            0x00021454= 0x00000000
  cp-shadow  NVDEC_DISABLE_CP           0x00021458= 0x00000000
  cp-shadow  NVENC_DISABLE_CP           0x0002145c= 0x00000000
  cp-shadow  NVJPG_DISABLE_CP           0x00021488= 0x00000000
  cp-shadow  ROP_L2_DISABLE_CP          0x000212e4= 0x00000000
  cp-shadow  OFA_DISABLE_CP             0x000212ec= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  PCIE_LANE_DISABLE_CP       0x00021248= 0x00000000
  cp-shadow  DISPLAY_DISABLE_CP         0x0002124c= 0x00000000
  cp-shadow  DISP_HEAD_DISABLE_CP       0x00021450= 0x00000000
  cp-shadow  SYS_PIPE_DISABLE_CP        0x000213a8= 0xbadf5040 [PRIV_VIOLATION]
  cp-shadow  PES_DISABLE_CP             0x00021694= 0x00000000
  cp-shadow  NVLINK_DISABLE_CP          0x00021688= 0x00000000
  cp-shadow  FB_CONFIG_CP_ANCHOR        0x00021328= 0x00000000
  opt-dis    FEATURE_FUSES_OVERRIDE_DISABLE 0x000213f0= 0x00000000
  PES_GPC        0x00021dbc 0x00000004 0x00000004 0x00000004 0x00000004 0x00000004 0x00000004 0x00000000 0x00000000
  PES_GPC        0x00021ddc 0x00000000 0x00000000 0x00000000 0x00000000
  LTC_FBP        0x00021d70 0x00000000 0x00000000 0x00000000 0x00000000 0x00000003 0x00000003 0x00000003 0x00000003
  LTC_FBP        0x00021d90 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC        0x00021c38 0x00000031 0x00000030 0x00000030 0x00000030 0x00000030 0x00000030 0x00000000 0x00000000
  TPC_GPC        0x00021c58 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC        0x00021c78 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  TPC_GPC        0x00021c98 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
--- turing mirror probe (0x820xxx vs -0x800000 vs -0x7FF000; open-questions #13) ---
  word                          0x820xxx     -0x800000     -0x7FF000
  FUSECTRL                    0x40040000    0xbadf5040    0xc0040000
  EN_SW_OVERRIDE              0x00000000    0x20000000    0x00000000
  FUSEDEBUG                   0x00000000    0x00000000    0x00000000
  CRC_STATUS                  0xbadf5040    0xbadf5040    0xbadf5040
  FUSEWDATA_PLM               0xffffff8f    0x00000000    0xffffff8f
  FUSECTRL_PLM                0xffffffff    0x00000000    0xffffffff
  FUSEOPT_PLM                 0xffffffff    0x71058113    0xffffffff
  DEBUG_FEAT_SW_OVR_EN        0x00000000    0xff000000    0x00000001
  SM_SPEED_SELECT_DP          0x00000000    0x22582245    0x00000000
  PRIVKEY_ACC_DIS             0x00000000    0xffffff8f    0x00000004
  OPT_GPC_DISABLE             0xbadf5040    0xbadf5040    0x00000000
  WDATA_WR_SECURE             0xbadf5040    0x00000000    0x00000001
  OPT_GPC_DEFECTIVE           0xbadf5040    0xbadf5108    0x00000000
  STAT_GPC                    0xbadf5040    0xbadf5040    0x00000000
  STAT_TPC_GPC0               0xbadf5040    0xbadf5040    0x00000031
  SBFE                        0xbadf5040    0x00000087    0xbadf1100
  note: mirror == primary means a bit-23 alias (both addresses valid); mirror badf while
  primary is plain means 0x820xxx exclusive; different plain values in two columns = two live banks
  GR_TOPO_409604 0x00409604 = 0x08040006 (byte3 GPC-slots 8 / byte0 active-GPC 6; anchors 06030005/08040003/08040006)
VERDICT [turing]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
driver service removed (remove-when-done)
EXITCODE=0

```

</details>

<details>
<summary>FP16 bench raw JSON (torch 2.6.0+cu124, n=8192, 50 iters)</summary>

```json
{
  "label": "unlocked",
  "device": "NVIDIA GeForce RTX 2080",
  "sm": "75",
  "torch": "2.6.0+cu124",
  "cuda": "12.4",
  "results": {
    "fp16_fp32acc": {
      "n": 8192,
      "iters": 50,
      "dtype": "torch.float16",
      "acc": "fp32-accumulate (clamped path)",
      "median_ms": 15.6836,
      "best_ms": 15.3162,
      "median_tflops": 70.11,
      "best_tflops": 71.79
    },
    "fp16_fp16acc": {
      "n": 8192,
      "iters": 50,
      "dtype": "torch.float16",
      "acc": "fp16-accumulate",
      "median_ms": 15.9641,
      "best_ms": 15.7147,
      "median_tflops": 68.87,
      "best_tflops": 69.97
    },
    "bf16_fp32acc": {
      "n": 8192,
      "iters": 50,
      "dtype": "torch.bfloat16",
      "acc": "fp32-accumulate",
      "median_ms": 180.5881,
      "best_ms": 179.8504,
      "median_tflops": 6.09,
      "best_tflops": 6.11
    }
  }
}
```

</details>

