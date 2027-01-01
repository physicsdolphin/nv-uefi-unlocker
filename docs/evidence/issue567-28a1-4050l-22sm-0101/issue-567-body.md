## Summary

Verified full-stack **v2.3.0-rc7** unlock on a **GIGABYTE G6X 9MG (`RTX 4050 Laptop`, `AD107M`, `10de:28a1`)** running **CachyOS Linux (`7.3.6-3-cachyos`) + `nvidia-open 620.73.04` + Limine `12.11.1` + Secure Boot ON (`sbctl`, TPM2 LUKS intact)**:
- **Stage 1 (EFI):** `FEAT_PLM`, `XVE_PLM`, and `RECONFIG_PLM` opened (`0xffffffff`), `SS0=0x88888888`, `SS1=0x8`, `READOUT_1=0x0`, `quadro=false`.
- **Stage 2 (Linux OVR race):** recovered `GPC1.TPC0` (`[REC]`), **`20 -> 22 SM` (`11/12 TPC`, `2560 -> 2816 CUDA`)**, `0 NVIDIA Xid`. `GPC0.TPC0` is `[OFF]` (`OPT=1`, `0 DEF`, `0 CP`) and was left untouched.
- **Unattended workflow:** `efibootmgr --bootnext` + `i_know_what_i_am_doing = 5` + pre-display-manager `nvuu-auto.service` verified end-to-end (cold/warm `gpu-max` -> desktop `MAX 22 SM ACTIVE` with zero key presses).
- **Three notable Linux / `AD107M` findings:**
  1. CachyOS `/etc/mkinitcpio.conf.d/10-chwd.conf` adds `MODULES+=(nvidia nvidia_modeset nvidia_uvm nvidia_drm)`, preloading all 4 modules inside **initramfs** before `/etc/modprobe.d/` blocks take effect.
  2. With zero `nvidia` modules loaded, `0000:01:00.0` sits in `D0 (active)` with `enable=0` (`Control: I/O- Mem- BusMaster-`), causing `BAR0 reads all ones` until `enable=1`.
  3. On this `AD107M` + `620.73.04` stack, `T_gsp -> WPR1_lock` is **`~695–724 ms`** (about 2× desktop AD103): default `--drop-ms 335` drops `360 ms` early and hits **`Xid 109 CTX SWITCH TIMEOUT`** (CUDA stuck at `20 SM` while hardware reaches `tpc_sum=11`), whereas **`--drop-ms 665 --restore-ms 1`** succeeds repeatably (`margin 34.3–58.9 ms`, `22 SM`, `0 Xid`).

---

### 工具版本 / Tool version

- Release: official **v2.3.0-rc7** (unmodified `BOOTX64.EFI`, `make-usbroot.sh`, `diag-unlock.py`)
- `nv-uefi-unlocker-v2.3.0-rc7.zip` SHA-256: `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f`
- `BOOTX64.EFI` (pre-sign) SHA-256: `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`
- `v67-ad102-four-plm.bin` SHA-256: `4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994` (64,000 B)
- `fwimage_ad102.bin` (badge mode `620.73.04`) SHA-256: `0183abe621b687ec39e805e724fdec51056c0e1bfd6d407b598d6333e2c00d24`
- `fwsignature_ad102.bin` (badge mode `620.73.04`) SHA-256: `7f6561c84ae962e09f08192d55b437247ee63849d39a2ca2c896b870293dcb82`
- `gsp_ga10x.bin` ELF SHA-256: `db14c665049472a75bc2f1f1ba8f96345da76188aa9debc287c694445a3f19f2`
- `diag-unlock.py` (rc7) SHA-256: `812145cba0a58a540679ab4c50decaaac087447de4399e8a63a8c18642cf5d83`
- Local wrapper only (no modifications to loader or `diag-unlock.py`): `nvuu-auto.service` + `gpu-max` / `gpu-stock` / `gpu-status` scripts.

---

### GPU 与平台 / GPU and platform

- **Laptop / Platform:** GIGABYTE G6X 9MG (Clevo/Kapok base `1558:0353`), BIOS `FD13` (`11/11/2025`), UEFI (CSM not detected)
- **CPU / RAM:** 13th Gen Intel Core i7-13650HX (14C / 20T), 2×8 GiB Crucial DDR5-5600 @ 4800 MT/s (`15684 MiB`)
- **Storage:** `GIGABYTE AG450E1024-SI` 1 TB NVMe (dual-boot Windows + CachyOS LUKS2 w/ `rd.luks.options=tpm2-device=auto`)
- **GPU:** `NVIDIA GeForce RTX 4050 Laptop GPU` (`AD107M` rev `a1`, `PMC_BOOT_0=0x197000a1`, die `0x197`), `10de:28a1`, Subsystem `1558:0353`, GPU Part `28A1-750-A1`, VBIOS `95.07.41.00.AA`, stock SKU (no mods), `PCIE_DEVIDA=0x28a1`, `PCIE_DEVIDB=0x28e1`
- **VRAM / L2 / Link / ReBAR:** 6 GB GDDR6 96-bit (`8001 MHz`, ~192 GB/s; `HALF_FBPA_ENABLE=1`, `ROP_L2_DISABLE=1`), L2 `24 MiB` (`3/3` LTC × `4/4` slices intact), PCIe `Gen4 x8`, ReBAR `8192 MiB` (`size_idx 13/13`, `cap_idx 13/13`)
- **OS / Kernel / Bootloader:** CachyOS Linux, kernel `7.3.6-3-cachyos` (`CONFIG_STRICT_DEVMEM=y`, `CONFIG_IO_STRICT_DEVMEM=y`, lockdown `[none]`), `Limine 12.11.1` (`ENABLE_ENROLL_LIMINE_CONFIG=yes`), `iomem=relaxed` added via `/etc/default/limine` + `limine-update`
- **Driver / CUDA:** NVIDIA UNIX Open Kernel Module **`620.73.04`** (GSP firmware `620.73.04` active), CUDA UMD `13.5`
- **Display routing:** Hybrid — internal `eDP-1` on Intel UHD (`8086:a78b`); external `HDMI-A-3` wired directly to RTX 4050 (unplugged for unlock/race runs; games run via `prime-run`)
- **Power / RTD3:** Default TGP `70 W`, max `105 W`. `nvidia-powerd.service` was initially masked (`-> /dev/null`); unmasking raised sustained load cap observed under `nvidia-smi` to `80 W` (logs `ERROR! Client (presumably SBIOS) has requested to disable Dynamic Boost DC controller`, harmless on AC). MAX mode passes `NVreg_DynamicPowerManagement=0x00`; normal stock boots keep `0x02`.
- **Secure Boot:** **ON (`user`, `sbctl` owner keys + Microsoft vendor keys)**. Signed USB `EFI/BOOT/BOOTX64.EFI` directly using `sbctl sign` (no `-s`, no `sbsign`). TPM2 LUKS auto-unlock remained intact across all boots.

---

### 操作过程 / Procedure

1. **USB prep:** Built `ad102` assets with `make-usbroot.sh --family ad102 --no-install-prompt` (badge mode using local `620.73.04` GSP). Copied layout onto a SanDisk Cruzer Fit 14.9 GiB FAT32 USB stick (leaving existing unrelated files intact) and signed `EFI/BOOT/BOOTX64.EFI` with `sbctl sign`. System `/boot` ESP was untouched by the unlocker layout.
2. **Kernel/BAR0 access:** Added `iomem=relaxed` to `/etc/default/limine` and ran `limine-update` (re-enrolled `BLAKE2B` and signed `limine_x64.efi`). Reason: `kwin_wayland` keeps `/dev/nvidia0` open (7–11 MiB) even after unplugging HDMI, so `--force-diag` would SIGKILL the desktop session.
3. **Stage 1 boot (manual Enter confirm):** `tx.ini` pinned `chain_target = \EFI\limine\limine_x64.efi`, `chain_target_disk = <esp-part5-guid>`, `quadro = false`. Booted via `F12` one-time menu -> `Cruzer Fit (UEFI)` -> pressed `Enter` -> chained directly into CachyOS Limine. Verified `FEAT_PLM=0xffffffff`, `XVE_PLM=0xffffffff`, `RECONFIG_PLM=0xffffffff`, `SS0=0x88888888`, `SS1=0x8`, `READOUT_1=0x0`, and Stage 1 CUDA A/B.
4. **Stage 2 prep (CachyOS initramfs gotcha):** Adding `/etc/modprobe.d/zz-nvuu-ovr-block.conf` (`blacklist` + `alias ... off` for `nvidia`, `nvidia_modeset`, `nvidia_drm`, `nvidia_uvm`, `nouveau`, `char-major-195-*`) alone failed because CachyOS `/etc/mkinitcpio.conf.d/10-chwd.conf` adds `MODULES+=(nvidia nvidia_modeset nvidia_uvm nvidia_drm)`, causing `systemd-modules-load` in initramfs to insert all 4 modules before root mounts. Moved `10-chwd.conf` to `/root/10-chwd.conf.nvuu-bak` and ran `limine-mkinitcpio` (`lsinitcpio` verified 0 `nvidia*.ko` in initramfs).
5. **Unbound BAR0 wake:** On the clean no-nvidia boot, `0000:01:00.0` sat in `D0 (active)` with `enable=0` (`Control: I/O- Mem- BusMaster-`). Writing `on` to `power/control` on `00:01.0` & `01:00.0` and `1` to `0000:01:00.0/enable` exposed BAR0 cleanly while keeping the device unbound.
6. **OVR race runs (3 distinct boots):**
   - **Run 1 (default `--drop-ms 335`):** `diag-unlock.py --bdf 0000:01:00.0 --ovr-race --sync-wpr --gpc 1 --ovr-mask 0x1 --trigger-cmd 'modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00 ...'` -> `drop->lock margin 360.000 ms`, hardware `tpc_sum=11`, CUDA stuck at `20 SM`, `Xid 109 CTX SWITCH TIMEOUT` (matched `ad103-4080-ovr-race-1228` root cause).
   - **Run 2 (`--drop-ms 665 --restore-ms 1`, manual):** `margin 58.923 ms`, `RESULT=RACE-OK`, `LIVE CUDA SMs: 22`, `0 Xid`, ran full CUDA A/B and soak.
   - **Run 3 (`--drop-ms 665 --restore-ms 1`, unattended):** Updated USB `tx.ini` with `i_know_what_i_am_doing = 5`, added `nvuu-auto.service` (`ConditionPathExists=/etc/modprobe.d/zz-nvuu-ovr-block.conf`, `Before=display-manager.service plasmalogin.service nvidia-powerd.service`), armed `efibootmgr --bootnext <USB Boot####>` via `gpu-max`. Booted straight to KDE desktop with `MAX 22 SM ACTIVE`, `0 Xid`, blocklist automatically removed so subsequent normal boots return to stock (`DPM=0x02`).

---

### EFI 执行结果 / EFI execution result

- Loaded cleanly with **Secure Boot ON** (`sbctl`-signed `BOOTX64.EFI`); `	x.ini` honored; pure UEFI boot (no CSM); `0000:01:00.0 10de:28a1` detected (`FLR yes`, `BAR1 8192 MiB size_idx 13`).
- Stage 1 and Stage 2 boots all opened `FEAT_PLM`, `XVE_PLM`, and `RECONFIG_PLM` (`0xffffffff`) and chained directly into `\EFI\limine\limine_x64.efi`.
- Note: Cruzer Fit USB flashed slowly during initial console/log output (~340 ms/line on first run), still completed cleanly without errors.
- Full `loader.log` was not copied off USB for this issue text (available on request).

---

### 系统内验证 / In-OS verification

**Stock TPC topology (Form B: `1 [OFF]` / `1 [REC]` / `0 [DEF]`):**
- `GPC0`: `STATUS=0x31, OPT=0x1, CTRL=0x0, DEF=0x0, CP=0x0, RECONF=0x0, OVR=0x0` -> `GPC0.TPC0 [OFF]` (OPT cut, untouched)
- `GPC1`: `STATUS=0x31, OPT=0x0, CTRL=0x0, DEF=0x0, CP=0x0, RECONF=0x1, OVR=0x0` -> `GPC1.TPC0 [REC]` (**recovered**)
- `GPC2`: `STATUS=0x30` -> `4/4 TPC` ON
- Fuse gates: `EN_SW_OVERRIDE=1`, `DISABLE_SW_OVR_STAT(0x820084)=1`, `SECURE_FUSE_RESENSE_DIS(0x821058)=1`, `FUSECTRL_PLM=0xffffffff`, `FUSEOPT_PLM=0xffffffff`, `FUSEWDATA_PLM=0xffffff8f`, `OPT_FEATURE_FUSES_OVERRIDE_DISABLE(0x8203f0)=0`, `APP08_WRITE_GATE=CLOSED`.

| State | `FEAT_PLM` | `SS0` | `SS1` | `READOUT_1` | `XVE_PLM` | `RECONFIG_PLM` | `GPC1 OVR/STATUS` | Active TPC / SM | `CANARY` |
|---|---|---|---|---|---|---|---|---|---|
| Stock | `0xffffff8f` | `0x03011024` | `0x1` | `0x00410080` | `0xffffff8f` | `0xffffff8f` | `0 / 0x31` | `10/12 = 20/24` | `0/0` (cleared) |
| Stage 1 (post-EFI) | `0xffffffff` | `0x88888888` | `0x8` | `0x0` | `0xffffffff` | `0xffffffff` | `0 / 0x31` | `10/12 = 20/24` | `partial (0x0164c0de/0x0167cc52)` |
| **Stage 2 (post-OVR)** | `0xffffffff` | `0x88888888` | `0x8` | `0x0` | `0xffffffff` | `0xffffffff` | **`1 / 0x30`** | **`11/12 = 22/24`** | **`intact (0x0164c0de/0x0165cafe)`** |

**Post-OVR `diag-unlock.py` checks (Run 2):**
- `GR_GPC_WINDOW`: `GPC0=3, GPC1=4, GPC2=4`, `GR_UNIT_TPC sum=11`, `STATUS_OPT_TPC_GPC active=11/12 (MATCH)`, `TOPO CHECK: consistent`
- `VERDICT: UNLOCKED (override values live)`, `CANARY: intact + SS live`
- **Noticeable detail:** Stage 1 (direct `nvidia` load from initramfs) printed `CANARY: partial (0x0164c0de/0x0167cc52)`, whereas Stage 2 (post-OVR race) printed `CANARY: intact (0x0164c0de/0x0165cafe)`.

**OVR race timing summary (all under `nice=-20, SCHED_FIFO:80`):**

| Run | Timing flags | `T_gsp` | Phase 2 drop | `WPR1` lock | `T_gsp->lock` | `drop->lock` margin | Outcome |
|---|---|---:|---:|---:|---:|---:|---|
| 1 | default (`--drop-ms 335`) | `+692.445 ms` | `+1027.452 ms` | `+1387.446 ms` | `695.0 ms` | **`360.000 ms`** | `tpc_sum=11`, CUDA `20 SM`, `Xid 109` |
| 2 | `--drop-ms 665 --restore-ms 1` (manual) | `+728.451 ms` | `+1393.462 ms` | `+1452.374 ms` | `723.9 ms` | **`58.923 ms`** | **`RACE-OK`**, CUDA **`22 SM`**, `0 Xid` |
| 3 | `--drop-ms 665 --restore-ms 1` (`nvuu-auto`) | `+1009.977 ms` | `+1674.993 ms` | `+1709.305 ms` | `699.3 ms` | **`34.328 ms`** | **`RACE-OK`**, CUDA **`22 SM`**, `0 Xid` |

**Unattended Run 3 live check (`gpu-status`):**
- `LIVE CUDA SMs: 22 / 2816 CUDA`, `DynamicPowerManagement: 0`, `nvidia-powerd: active`, `P8 2.46 W / 105 W max, 44.74 °C`, `NVIDIA Xid: 0`, `=== NVUU-AUTO RESULT: MAX 22 SM ACTIVE ===`.

---

### 原始证据 / Raw evidence

<details>
<summary>Run 2 — manual OVR race stdout (<code>--drop-ms 665 --restore-ms 1</code>)</summary>

```text
ovr-race: Linux preflight OK: nvidia modules unloaded; target unbound (trigger can perform the probe)
ovr-race: 0000:01:00.0 PMC_BOOT_0=0x197000a1 family=ada mode=ada-reconf RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
  GPC scan: gpc  OPT_DIS    RECONF     CTRL       OVR        STATUS     [OPT_DIS 0x820760+4g (GPC10/11 0x820BA0/A4), RECONF per-GPC map, CTRL 0x820838+4g, OVR 0x820A40+4g, STATUS 0x820C38+4g]
  GPC 0  0x00000001 0x00000000 0x00000000 0x00000000 0x00000031
  GPC 1  0x00000000 0x00000001 0x00000000 0x00000000 0x00000031
  GPC 2  0x00000000 0x00000000 0x00000000 0x00000000 0x00000030
  GPC 3  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 4  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 5  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 6  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 7  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 8  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 9  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC10  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC11  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  plan: GPC1 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x31 -> drop 0x1 / target 0x0 | experimental_opt=False
  PHASE 1 arm: GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000030 -> OK
  timing: WPR-SYNC T_gsp+665ms -> drop, WPR1-lock+1ms -> restore (offset 0x1fa814, value 0x08000800, lock_mask 0x80, timeout 15000ms)
  priority: nice=-20, SCHED_FIFO:80 (Linux CFS/RT preemption can still interrupt polling)
  trigger: modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00 NVreg_PreserveVideoMemoryAllocations=1 NVreg_EnableS0ixPowerManagement=1 NVreg_InitializeSystemMemoryAllocations=0
  [+0.000ms] trigger spawned: modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00 NVreg_PreserveVideoMemoryAllocations=1 NVreg_EnableS0ixPowerManagement=1 NVreg_InitializeSystemMemoryAllocations=0
  [+0.000ms] WPR baseline: READ(0x1fa814)=0x08000000 WRITE(0x1fa818)=0x08000000 WPR1_LO=0x1ffffe00
  [+591.512ms] WPR sync reg(0x1fa814) 0x08000000 -> 0x08000e00
  [+591.512ms] WPR_ALLOW_WRITE(0x1fa818) 0x08000000 -> 0x08000800
  [+728.451ms] WPR sync reg(0x1fa814) 0x08000e00 -> 0x08000800
  [+728.451ms] T_gsp DETECTED: READ(0x1fa814)=0x08000800 WRITE(0x1fa818)=0x08000800
  [+1393.462ms] PHASE 2 drop (T_gsp+665.010ms): GPC1 OVR <- 0x0 readback=0x00000000 STATUS=0x00000031 OK
  [+1452.374ms] WPR sync reg(0x1fa814) 0x08000800 -> 0x08000880
  [+1452.374ms] WPR_ALLOW_WRITE(0x1fa818) 0x08000800 -> 0x08000880
  [+1452.374ms] WPR1_LO(0x1fa81c) 0x1ffffe00 -> 0x01736000
  [+1452.374ms] WPR1 LOCK DETECTED: READ(0x1fa814)=0x08000880 WRITE(0x1fa818)=0x08000880 (drop->lock margin 58.923ms)
  [+1453.383ms] PHASE 3 restore (WPR1-lock+1.009ms): GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000030 OK
  [+1887.863ms] trigger exit: exit=0
  final: OVR=0x00000001 STATUS=0x00000030 PMC_BOOT_0=0x197000a1 OK
  final driver binding: nvidia
ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check nvidia-smi / dmesg for driver acceptance)
```
</details>

<details>
<summary>Run 3 — unattended <code>nvuu-auto.service</code> log (<code>BootNext</code> + <code>i_know_what_i_am_doing = 5</code>)</summary>

```text
=== nvuu-auto 2027-01-01T15:15:24+03:00 ===
Gate check (rc=0): boot0=0x197000a1 reconf_plm=0xffffffff feat_plm=0xffffffff gpc1_reconf=0x1 gpc1_ovr=0x0
Gates OPEN! Running OVR race (GPC1.TPC0 -> 22 SM, drop-ms=665, restore-ms=1)...
ovr-race: Linux preflight OK: nvidia modules unloaded; target unbound (trigger can perform the probe)
ovr-race: 0000:01:00.0 PMC_BOOT_0=0x197000a1 family=ada mode=ada-reconf RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
  GPC scan: gpc  OPT_DIS    RECONF     CTRL       OVR        STATUS     [OPT_DIS 0x820760+4g (GPC10/11 0x820BA0/A4), RECONF per-GPC map, CTRL 0x820838+4g, OVR 0x820A40+4g, STATUS 0x820C38+4g]
  GPC 0  0x00000001 0x00000000 0x00000000 0x00000000 0x00000031
  GPC 1  0x00000000 0x00000001 0x00000000 0x00000000 0x00000031
  GPC 2  0x00000000 0x00000000 0x00000000 0x00000000 0x00000030
  GPC 3  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 4  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 5  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 6  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 7  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 8  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC 9  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC10  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  GPC11  0x00000000 0x00000000 0x00000000 0x00000000 0x0000003f
  plan: GPC1 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x31 -> drop 0x1 / target 0x0 | experimental_opt=False
  PHASE 1 arm: GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000030 -> OK
  timing: WPR-SYNC T_gsp+665ms -> drop, WPR1-lock+1ms -> restore (offset 0x1fa814, value 0x08000800, lock_mask 0x80, timeout 15000ms)
  priority: nice=-20, SCHED_FIFO:80 (Linux CFS/RT preemption can still interrupt polling)
  trigger: modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00 NVreg_PreserveVideoMemoryAllocations=1 NVreg_EnableS0ixPowerManagement=1 NVreg_InitializeSystemMemoryAllocations=0
  [+0.000ms] trigger spawned: modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00 NVreg_PreserveVideoMemoryAllocations=1 NVreg_EnableS0ixPowerManagement=1 NVreg_InitializeSystemMemoryAllocations=0
  [+0.000ms] WPR baseline: READ(0x1fa814)=0x08000000 WRITE(0x1fa818)=0x08000000 WPR1_LO=0x1ffffe00
  [+878.340ms] WPR sync reg(0x1fa814) 0x08000000 -> 0x08000e00
  [+878.340ms] WPR_ALLOW_WRITE(0x1fa818) 0x08000000 -> 0x08000800
  [+1009.977ms] WPR sync reg(0x1fa814) 0x08000e00 -> 0x08000800
  [+1009.977ms] T_gsp DETECTED: READ(0x1fa814)=0x08000800 WRITE(0x1fa818)=0x08000800
  [+1674.993ms] PHASE 2 drop (T_gsp+665.015ms): GPC1 OVR <- 0x0 readback=0x00000000 STATUS=0x00000031 OK
  [+1709.305ms] WPR sync reg(0x1fa814) 0x08000800 -> 0x08000880
  [+1709.305ms] WPR_ALLOW_WRITE(0x1fa818) 0x08000800 -> 0x08000880
  [+1709.305ms] WPR1_LO(0x1fa81c) 0x1ffffe00 -> 0x01736000
  [+1709.305ms] WPR1 LOCK DETECTED: READ(0x1fa814)=0x08000880 WRITE(0x1fa818)=0x08000880 (drop->lock margin 34.328ms)
  [+1710.322ms] PHASE 3 restore (WPR1-lock+1.016ms): GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000030 OK
  [+2110.330ms] trigger exit: exit=0
  final: OVR=0x00000001 STATUS=0x00000030 PMC_BOOT_0=0x197000a1 OK
  final driver binding: nvidia
ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check nvidia-smi / dmesg for driver acceptance)
RACE-OK! Loading nvidia_modeset / nvidia_drm / nvidia_uvm...
=== NVUU-AUTO RESULT: MAX 22 SM ACTIVE ===
```
</details>

*(Note: raw `loader.log` and full `stage1_after_diag.txt` / `stage2_after_diag.txt` dumps are preserved locally and can be uploaded if helpful. `r8169 ... XID 541` in dmesg is Realtek Ethernet chip ID, unrelated to NVIDIA. Minor telemetry quirk: `nvidia-smi` briefly reports `590.01 W` for ~1–2 samples when waking into `P0`.)*

---

### 性能对比 / Performance comparison

Custom CUDA 13.5 `cuBLAS` / `cuBLASLt` benchmark (`gemm_bench_v2`, identical binary across all 3 states on the same machine/day, finite input patterns, 5 warmup + 20-iter median; `FP32_IEEE` 15 iters; CUDA Event timing). Stage 1 & Stage 2 read-backs match their respective boots.

| Precision | Stock (`20 SM`, locked) | Stage 1 (`20 SM`, SS unlock) | **Stage 2 (`22 SM`, SS+OVR)** | Total Gain |
|---|---:|---:|---:|---:|
| `FP16 -> FP32acc` (`8192^3`) | `25.55 TFLOPS` (`43.034 ms`) | `40.15 TFLOPS` (`27.382 ms`) | **`43.49 TFLOPS`** (`25.279 ms`) | **`+70.2%` (`1.70x`)** |
| `BF16 -> FP32acc` (`8192^3`) | `25.55 TFLOPS` (`43.040 ms`) | `41.35 TFLOPS` (`26.588 ms`) | **`44.95 TFLOPS`** (`24.462 ms`) | **`+75.9%` (`1.76x`)** |
| `FP8 E4M3 -> FP32acc` (`8192^3`) | `50.18 TFLOPS` (`21.913 ms`) | `83.19 TFLOPS` (`13.217 ms`) | **`88.24 TFLOPS`** (`12.460 ms`) | **`+75.8%` (`1.76x`)** |
| `TF32 -> FP32acc` (`4096^3`) | `12.34 TFLOPS` (`11.135 ms`) | `20.06 TFLOPS` (`6.851 ms`) | **`21.01 TFLOPS`** (`6.542 ms`) | **`+70.3%` (`1.70x`)** |
| `FP16 -> FP16acc` (`8192^3`, control) | `43.39 TFLOPS` (`25.343 ms`) | `43.39 TFLOPS` (`25.341 ms`) | **`45.81 TFLOPS`** (`24.004 ms`) | **`+5.6%`** |
| `FP32 IEEE` (`4096^3`, control) | `6.89 TFLOPS` (`19.948 ms`) | `6.89 TFLOPS` (`19.948 ms`) | **`7.29 TFLOPS`** (`18.853 ms`) | **`+5.8%`** |

**22-SM Correctness & Sustained Soak (Run 2, same boot):**
- `SMID` check: `22` unique `%smid` (`0..21`), `math errors=0`
- All-SM INT32 + FP32 + shared-memory soak (`400 rounds × 1408 blocks`): `active_sms=22/22` (`hits min=25600 max=25600`), **`errors=0`**
- VRAM XOR check (`4.5 GiB`): **`errors=0`**
- Sustained `FP16 -> FP32acc` (`600 × 8192^3` in `15.44 s`): **`42.72 TFLOPS avg`**, **`bitwise mismatches=0/4096`**
- Soak telemetry (`nvidia-smi` 500 ms polling, 590 W wakeup glitch filtered): `71.5 W` avg / `80.8 W` peak, `2000 MHz` avg / `2535 MHz` max, `8001 MHz` mem, **`62.1 °C` max**
- Kernel log after soak: **`0 NVIDIA Xid`**

---

### 限制条件与相关记录 / Limitations and related reports

- Single laptop / single card (`n=1`).
- `GPC0.TPC0` (`OPT=1, DEF=0, CP=0`) remains disabled (not recoverable via OVR; `DSOV=1`, `0x821058=1`).
- Memory remains `6 GB / 96-bit / ~192 GB/s`.
- Not yet tested: controlled gaming FPS A/B, multi-hour soak, S3/S4 sleep/resume (`RTD3` is disabled via `NVreg_DynamicPowerManagement=0x00` in MAX mode to prevent D3cold relock), stock/unlocked `22 SM` comparison with `loader.log` archived.
- **Related records & what this adds:**
  - Complements #555 (`AD107 10de:28a1` Ubuntu 26.04, Secure Boot OFF, `GPC0.TPC0 [REC] / GPC1.TPC0 [DEF]`, custom hot-reload+SBR): here we verify **unmodified rc7 + `diag-unlock.py`**, **Secure Boot ON via `sbctl`** (TPM2 LUKS intact), **Form B (`GPC0 [OFF] / GPC1 [REC] / 0 [DEF]`)**, **CachyOS `10-chwd.conf` initramfs gotcha**, **`enable=0` unbound BAR0 wake**, **`~695–724 ms` `T_gsp->lock` calibration (`--drop-ms 665`)**, and **unattended `BootNext` + `nvuu-auto.service`**.
  - Matches the `Xid 109` early-drop root cause documented in `docs/evidence/ad103-4080-ovr-race-1228/`.
  - Complements #369, #483, #496, #552 (`AD107` 4050 Laptop `28e1`/`28a1` Windows records) and #237 CachyOS Linux notes (comment 8157925166).
