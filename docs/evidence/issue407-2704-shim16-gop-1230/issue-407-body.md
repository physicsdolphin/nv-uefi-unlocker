This adds an AD103 RTX 4080 (`10de:2704`, `SUBSYS F2961569`) / ASRock B650 / Windows 11 26H2 / **Secure Boot ON via Debian shim 16.1 + MOK hash** data point, plus two GOP findings from the same boot:

1. **shim 16.x Secure Boot incompatibility with native-GOP rebuild (verified fix on real hardware):** Debian shim 16.1 hooks `gBS->LoadImage`/`StartImage` and frees images when their entry point returns (EFI applications only), so loading a fresh GOP driver causes a use-after-free. Re-binding the resident POST-time option-ROM GOP driver succeeded (`binding Start=SUCCESS`, `console rebound`, `complete (display path verified)`).
2. **Multi-monitor GOP behavior on AD103:** With two monitors attached to the RTX 4080 and no iGPU display, the card's UEFI GOP (`version=0x7000b`) exposes only one child handle (`2560x1440`, `edid=yes(384B)`), and leaves `FrameBufferBase`/`FrameBufferSize` unset (or BltOnly=false with empty fb) right after `Start=SUCCESS` until `ConnectController`, which caused our `lit` check to return `false` across all 3 probes (~500 ms settle). The companion PR adds an EDID fallback and extra probe logging.
3. **In-OS unlock + OVR race:** EFI SS + Quadro unlock survived into Windows (`VERDICT [ada]: UNLOCKED`, canary intact). Same-boot `ssdiag 0.9.13 --ovr-race --sync-wpr --select 2704` recovered `GPC0.TPC0` (`[REC]`) from 76 -> 78 SM / 9,984 shaders (`RESULT=RACE-OK`, `GPC1.TPC1` `[DEF]` untouched); correctness/load stability and performance A/B are **not verified**.

> **This is a locally modified fork build (`Parideboy/nv-uefi-unlocker` at `f4d3b07`), not an unmodified release binary.** EFI execution, in-OS readbacks, `ovr-race`, and performance are separated below.

### 工具版本 / Tool version

- Base: upstream `main` commit `3a2144d` (post-`v2.3.0-rc6`), with local changes from fork `Parideboy/nv-uefi-unlocker` branch `ssd-secureboot-multidisplay` at `f4d3b07` (adds SSD-partition + shim 16.1 installer, shim 16 `SHIM_IMAGE_LOADER` native-GOP fix, and multi-display GOP handling).
- Build: TX build (`cargo efi-tx`, `loader.efi` 1,736,704 bytes; banner reports `nv-uefi-unlocker v2.3.0-rc6 (built Tue 2026-12-29 16:46:08 +01:00)`), with `.sbat` appended via `tools/pe-sbat` and its image hash enrolled in MOK.
- Payload: pinned default `v67-ad102-four-plm.bin` (`64000` bytes, `fnv1a32=0x88990799 matches the pinned image (ad102)`).
- Firmware assets: generated locally via `release/make-usbroot.ps1` (`ad102` family) from installed driver `621.47` and pinned `NVIDIA-kernel-module-source-610.43.03.tar.xz`. No NVIDIA firmware assets or signing keys are attached.
- In-OS tool: upstream `v2.3.0-rc6` pre-release `ssdiag-x86_64-windows-0.9.13.exe` (`pmxdrv` transport; does not include `a8ede0a`, though the driver service cleaned up cleanly).

### GPU 与平台 / GPU and platform

| Item | Observed configuration |
| --- | --- |
| GPU | NVIDIA GeForce RTX 4080, AD103 (`PMC_BOOT_0=0x193000a1`), `10de:2704`, `SUBSYS F2961569`, `REV_A1`, BDF `01:00.0` |
| VBIOS | `95.03.2b.00.74` (nvapi) |
| CPU / Board | AMD Ryzen 7 9800X3D (8C/16T, F26/M44/S0) / ASRock B650 PG Lightning |
| BIOS | `4.43` (`06/24/2026`) |
| RAM | 32,374 MiB physical (2x16 GiB Patriot 6000 C36 @ 6000 MT/s) |
| OS / Driver | Windows 11 26H2 build `26300.10253` / NVIDIA `32.0.16.2147` (`621.47`, dated `11-28-2026`, `EnableGpuFirmware` unset / LEGACY mode) |
| Power limit | Custom ~449 W (stock default 340 W); RTD3 `EnableRuntimePowerManagement` absent (driver default: allowed) |
| Displays | Two monitors attached to the RTX 4080, no iGPU display; firmware GOP exposes 1 child handle (`2560x1440`, `edid=yes(384B)`) |
| PCIe / ReBAR | Gen4 x16 (`LnkSta`); pre-existing 16,384 MiB BAR1 (`live_idx=14`, unchanged) |
| Boot | Internal 512 MiB FAT32 partition (`NVUNLOCK`, disk 5 part 2) via firmware boot entry (`Boot0001`), chaining `\EFI\Microsoft\Boot\bootmgfw.efi` (`Boot0000`) |
| Secure Boot / CSM | Secure Boot **ON** via unmodified Debian `shim 16.1` (`BOOTX64.EFI`, Microsoft UEFI CA 2011) + `mmx64.efi` + MOK hash of `grubx64.efi` (no custom PK/KEK/db, no FFS); CSM **not detected** (pure UEFI) |
| Security gates | HVCI OFF, vulnerable-driver blocklist OFF, VBS unverified (reg absent), Secure Launch not provisioned, ACPI `SDEV` absent, no USB4 devnodes |

### 操作过程 / Procedure

- **Run 1 (unlock + readback):**
  1. Installed `ad102` layout onto an internal 512 MiB FAT32 partition using `tools/windows/install-ssd-partition.ps1` with Debian shim 16.1 + `mmx64.efi` + `pe-sbat`-stamped `loader.efi` (`grubx64.efi`). Enrolled `grubx64.efi` hash (`3797c0e3...`) via MokManager.
  2. Booted the entry (`Boot0001`, confirmed unarmed with Space at `5498 ms`). Default `tx.ini`/markers (no `tx-native-gop.txt`, no `tx-gop-hide.txt`, no `tx-no-quadro.txt`, no `tx-prom-sha256.txt`, default `quadro = true`).
  3. In Windows (same boot, elevated), ran `ssdiag-x86_64-windows-0.9.13.exe`.
- **Run 2 (same boot, volatile OVR race):**
  1. Elevated: `ssdiag-x86_64-windows-0.9.13.exe --ovr-race --sync-wpr --select 2704`.
  2. Checked Device Manager, CUDA SM count, monitors, and event logs afterward (idle check only, no stress run).

*(Note: an earlier install accidentally staged the read-only `cargo efi` binary before `cargo efi-tx` overwrote the same output path; that was caught before boot and replaced with the TX build above.)*

### EFI 执行结果 / EFI execution result

All EFI phases succeeded, including shim 16.1 detection, resident option-ROM GOP re-bind, console rebind, post-FLR/post-GOP selector and gate survival, canary intact, and chain-load into Windows (`loader.log` 76,555 bytes):

```text
[  5498ms] INFO : loader::keywait: CONFIRM: Space pressed, proceeding
[  7039ms] INFO : loader::tx_booter: POST-BOOT: FEAT_PLM=0xffffffff SS0=0x0 SS1=0x0
[  7039ms] INFO : loader::tx_booter: POST-BOOT: FACTORY FEAT_READOUT_1=0x00410080 (0 = full speed; badf5040 = PLM still closed)
[  7040ms] INFO : loader::tx_booter: POST-BOOT: Ada gates FEAT_PLM=0xffffffff XVE_PLM(0x88ff4)=0xffffffff RECONFIG_PLM(0x8200d8)=0xffffffff
[  7041ms] INFO : loader::tx: SELECTOR RESULT: SS0=0x88888888 SS1=0x8
[  7041ms] INFO : loader::tx: SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01000281) READOUT_0 0x823814=0x00000233->0x00000300
[  7532ms] INFO : loader::tx: POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300
[  7532ms] INFO : loader::tx: POST-FLR: verified (selectors survive AON)
[  7532ms] INFO : loader::tx: CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok (armed after the last reset in the chain)
[  7540ms] INFO : loader::gop_native: NATIVE-GOP: shim image loader owns LoadImage/StartImage (Secure Boot via shim >= 16) - it frees an image when its entry returns, so a fresh GOP driver cannot stay resident; re-binding the card's resident option-ROM GOP driver instead
[  7541ms] INFO : loader::gop_native: NATIVE-GOP: resident option-ROM driver binding Handle(0x7ef08718) (image Handle(0x7ef08718))
[  7541ms] INFO : loader::gop_native: NATIVE-GOP: unique binding Handle(0x7ef08718) version=0x7000b - Supported next
[  7541ms] INFO : loader::gop_native: NATIVE-GOP: binding Supported=SUCCESS
[  7727ms] INFO : loader::gop_native: NATIVE-GOP: binding Start=SUCCESS
[  7727ms] INFO : loader::gop_native: NATIVE-GOP: probe 0: GOP handle Handle(0x7c9eb898) idx 0/1 path 36 bytes belongs_to_target=true edid= yes(384B)
[  7728ms] INFO : loader::gop_native: NATIVE-GOP: probe 0: 1 target GOP child(ren), none lit yet - settling before the next probe
[  7978ms] INFO : loader::gop_native: NATIVE-GOP: probe 1: GOP handle Handle(0x7c9eb898) idx 0/1 path 36 bytes belongs_to_target=true edid= yes(384B)
[  7978ms] INFO : loader::gop_native: NATIVE-GOP: probe 1: 1 target GOP child(ren), none lit yet - settling before the next probe
[  8229ms] INFO : loader::gop_native: NATIVE-GOP: probe 2: GOP handle Handle(0x7c9eb898) idx 0/1 path 36 bytes belongs_to_target=true edid= yes(384B)
[  8229ms] INFO : loader::gop_native: NATIVE-GOP: verified GOP child Handle(0x7c9eb898) (2560x1440) after 2 probe(s)
[  8569ms] INFO : loader::gop_native: NATIVE-GOP: console rebound to the native GOP child
[  8570ms] INFO : loader::gop_native: NATIVE-GOP: complete (display path verified)
[  8571ms] INFO : loader::gop_order: GOP-REORDER: console child already first - nothing to do
[  8582ms] INFO : loader::tx_booter: POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe) (read-only, after the console rebuild)
[  8596ms] INFO : loader::tx_booter: POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff (gates intact after GOP reconnect)
[  8626ms] INFO : loader::tx: FINAL: transaction complete, all DMA released, bridge BME restored
[  8640ms] INFO : loader::tx: HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xbadf5040 ss0=0xbadf5040 ss1=0xbadf5040 readout=0xbadf5040 | tu10x:unlock=false ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
[ 10521ms] INFO : loader::chainload: CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
[ 10530ms] INFO : loader::chainload: CHAIN-BOUNDARY: StartImage enter - control passes to the OS loader
```

### 系统内验证 / In-OS verification

#### Run 1: `ssdiag 0.9.13` readback (same boot, pre-race)

- Windows booted cleanly; both monitors active; no NVIDIA/display/hardware errors logged; `pmxdrv` service removed automatically on exit.
- Note: `turing 0x4096xx` reads return `0xbadf5040` as expected on Ada; `TOPO WARN` reflects numbering-order mismatch while totals match (`38/40` TPC = `76/80` SM); generic USB4 advisory does not apply (no USB4 devices).

```text
CANARY_A/B (loader-written)  = 0x0164c0de/0x0165cafe -> intact
0x823xxx amp/ada/gb  PLM       0x00823804= 0xffffffff (OPEN)
0x823xxx amp/ada/gb  SS0       0x0082381c= 0x88888888 [0* 0* 0* 0* 0* 0* 0* 0*]
0x823xxx amp/ada/gb  SS1       0x00823820= 0x00000008 [0*]
0x823xxx amp/ada/gb  READOUT_1 0x00823818= 0x00000000 [full speed]
QUADRO 0x00823808=0x03900888 [request: smooth=QUADRO(ovr=ON) poly=QUADRO(ovr=ON) twosided=QUADRO(ovr=ON) tfq=ON(ovr=ON) ttu=ON(ovr=ON)]  READOUT_0 0x00823814=0x00000300 [smooth=QUADRO poly=QUADRO twosided=QUADRO tfq=ON ttu=ON] (QUADRO)
ad1x 64g-bar1   AD1X_XVE_PLM           0x00088ff4= 0xffffffff (OPEN)
FUSE PLM block 0x8200d0..0x8200f0: ... 0x008200d8=0xffffffff (OPEN) ...
FUSE PLM: FUSEWDATA(0x8200f4)=0xffffff8f (closed (stock)) FUSECTRL(0x8200f8)=0xffffffff (OPEN) FUSEOPT/FUSE_SS(0x8200fc)=0xffffffff (OPEN)
[PASS] TPC scan: active=38/40 TPC = 76/80 SM (AD103; 7 GPC (6/6/6/4/6/6/6 TPC/GPC) x 2 SM)
  GPC0  [REC] [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  GPC1  [ ON] [DEF] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
[PASS] ReBAR: BAR1 base=0xf800000000 aperture=16384 MiB live_idx=14 (0xbc0=0x00000e01 cap_idx=14/14)
VERDICT [ada]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
driver service removed (remove-when-done)
```

#### Run 2: `ssdiag 0.9.13 --ovr-race --sync-wpr --select 2704` (same boot)

- Stock cuts:
  - `GPC 0`: `OPT_DIS=0x0 RECONF=0x1 CTRL=0x0 OVR=0x0 STATUS=0x1` (`GPC0.TPC0` plain `[REC]`, targeted)
  - `GPC 1`: `OPT_DIS=0x2 RECONF=0x0 CTRL=0x0 OVR=0x0 STATUS=0x2` (`GPC1.TPC1` `[DEF]`, untouched)
  - `GPC 2, 4, 5, 6`: `0x0`; `GPC 3`: `STATUS=0x30` (4-TPC GPC); `GPC 7..11`: `STATUS=0x3f` (absent)
- Race result: `RESULT=RACE-OK`, `T_gsp` `+479.009ms`, `PHASE 2 drop` (`T_gsp+90.000ms`) `+569.009ms`, `WPR1 LOCK` `+589.025ms` (`drop->lock margin 20.017ms`), `PHASE 3 restore` (`WPR1-lock+1.002ms`) `+590.027ms`, `final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x193000a1 OK`, PnP `status=0x0180200a problem=0`, `driver service removed (remove-when-done)`.
- Post-race check (idle, ~17:22:29, same boot since `17:03:49`):
  ```text
  CUDA device 0: NVIDIA GeForce RTX 4080  SMs=78  shaders=9984
  NVIDIA GeForce RTX 4080, 621.47, P0, 27.86, 45.57 W, 448.80 W, 340.00 W, 630 MHz, 11201 MHz, 844 MiB
  NVIDIA GeForce RTX 4080 OK     CM_PROB_NONE
  active monitors: 2
  GPU/driver warnings and errors since boot:
    none
  ```

### 原始证据 / Raw evidence

Sanitized excerpts (disk/partition GUIDs, `dp=`, `sig2:`, and `PDI` redacted). Full `loader.log` and `ssdiag` output are omitted/trimmed here only where they contain identifying GUIDs or `PDI`.

<details>
<summary>ssdiag --inventory (redacted GUIDs)</summary>

```text
OS:      Windows 11 26H2 build 26300.10253
CPU:     AMD Ryzen 7 9800X3D 8-Core Processor (family 26 model 0x44 stepping 0, 8 cores / 16 threads)
BOARD:   ASRock B650 PG Lightning
BIOS:    4.43 (06/24/2026)
RAM:     32374 MiB physical (2x 16384 MiB @ 6000 MT/s Patriot 6000 C36 Series)
GPU 1:   NVIDIA GeForce RTX 4080 (10de:2704 SUBSYS F2961569 BDF 01:00.0)
GPU 1 family: ad10x (Ada) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 95.03.2b.00.74 (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed)
PLATFORM: vulnerable-driver blocklist = OFF
PLATFORM: core isolation (HVCI)       = OFF
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = ON
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
```

</details>

<details>
<summary>ovr-race output (full)</summary>

```text
ovr-race: PCI\VEN_10DE&DEV_2704&SUBSYS_F2961569&REV_A1\4&d0bdf66&0&0009 BAR0=0xde000000 PMC_BOOT_0=0x193000a1 family=ada mode=ada-reconf RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
  GPC scan: gpc  OPT_DIS    RECONF     CTRL       OVR        STATUS     [OPT_DIS 0x820760+4g (GPC10/11 0x820BA0/A4), RECONF per-GPC map, CTRL 0x820838+4g, OVR 0x820A40+4g, STATUS 0x820C38+4g]
  GPC 0  0x00000000 0x00000001 0x00000000 0x00000000 0x00000001
  GPC 1  0x00000002 0x00000000 0x00000000 0x00000000 0x00000002
  GPC 2  0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  GPC 3  0x00000000 0x00000000 0x00000000 0x00000000 0x00000030
  GPC 4  0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  GPC 5  0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  GPC 6  0x00000000 0x00000000 0x00000000 0x00000000 0x00000000
  GPC 7  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 8  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 9  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC10  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC11  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  plan: GPC0 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x1 -> drop 0x1 / target 0x0 | experimental_opt=false
  PHASE 1 arm: GPC0 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK
  timing: WPR-SYNC T_gsp+90ms -> drop, WPR1-lock+1ms -> restore (offset 0x1fa818, value 0x08000800, lock_mask 0x80, timeout 15000ms)
  trigger: pnputil /enable-device PCI\VEN_10DE&DEV_2704&SUBSYS_F2961569&REV_A1\4&d0bdf66&0&0009
  [+0.000ms] trigger spawned: pnputil /enable-device PCI\VEN_10DE&DEV_2704&SUBSYS_F2961569&REV_A1\4&d0bdf66&0&0009
  [+0.000ms] WPR baseline: sync(0x1fa818)=0x08000000 WPR1_LO=0x1ffffe00
  [+479.009ms] WPR sync reg(0x1fa818) 0x08000000 -> 0x08000800
  [+479.009ms] T_gsp DETECTED: sync(0x1fa818)=0x08000800
  [+569.009ms] PHASE 2 drop (T_gsp+90.000ms): GPC0 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK
  [+589.025ms] WPR sync reg(0x1fa818) 0x08000800 -> 0x08000880
  [+589.025ms] WPR1_LO(0x1fa81c) 0x1ffffe00 -> 0x03fb0400
  [+589.025ms] WPR1 LOCK DETECTED: sync(0x1fa818)=0x08000880 (drop->lock margin 20.017ms)
  [+590.027ms] PHASE 3 restore (WPR1-lock+1.002ms): GPC0 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
  [+590.041ms] trigger exit: Some(0)
  final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x193000a1 OK
  device PnP after trigger: status=0x0180200a problem=0
ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check Device Manager / nvidia-smi for driver acceptance)
driver service removed (remove-when-done)
```

</details>

### 性能对比 / Performance comparison

Not verified (no matched before/after FP16/BF16, Quadro, or 76 vs. 78 SM benchmark run was performed).

### 限制条件与相关记录 / Limitations and related reports

- **What this report adds:**
  - First hardware-verified run of the shim 16.x `SHIM_IMAGE_LOADER` native-GOP fix (Debian shim 16.1 + MOK hash, Secure Boot ON, no custom db/FFS). Earlier Route B reports used shim <= 15.8, which passed `StartImage` through to firmware.
  - Real-hardware observation on AD103 (`10de:2704`, option-ROM GOP `0x7000b`): `Mode->Info` (`2560x1440`) and EDID (`384B`) are populated right after `binding Start=SUCCESS`, while `FrameBufferBase`/`FrameBufferSize` stay unset until `ConnectController` (so our `lit` check returned `false` on all 3 probes). Companion PR fixes this with an EDID fallback and probe diagnostics.
  - Additional AD103 RTX 4080 (`10de:2704` / `SUBSYS F2961569`) cut pattern (`GPC0.TPC0` `[REC]` + `GPC1.TPC1` `[DEF]`) and driver `621.47` Legacy `ovr-race` readback (`drop->lock margin 20.017 ms`), distinct from #365 (`ad103-4080-ovr-race-1228`: `1043:8900`, `GPC1.TPC0` `[REC]`, `596.36`) and D#358 (`1043:88a1`, two `[REC]` cuts).
- **Not verified:**
  - Multi-output GOP mirroring on real hardware (this RTX 4080's UEFI GOP only exposes 1 child handle even with two monitors connected).
  - Compute correctness on the recovered `GPC0.TPC0` (78 SM), sustained load/gaming stability, S3/S4/sleep persistence, Quadro functional A/B, and power/clock-matched performance benchmarks.
  - The post-17:03 EDID-fallback refinement in the companion PR has been host-tested (`cargo xt`) and EFI-build-checked (`check_efi.py`), not yet booted on hardware.
- **Custom build notice:** The tested binary came from fork branch `ssd-secureboot-multidisplay` (`f4d3b07`), which also includes an SSD-partition + shim 16.1 installer script (kept out of the companion PR).
- **Related issues / PRs:** #228 (GOP handle-order reorder), #237 (Ada OVR/floorsweep), #365 (`ad103-4080-ovr-race-1228`), #379 (AD103 `2730` OVR stability notes), #401 (B650 + Win11 26H2 + `621.47` + Secure Boot ON).

*(AI-assisted log redaction and drafting; all runs, logs, and readbacks were executed on real hardware.)*

