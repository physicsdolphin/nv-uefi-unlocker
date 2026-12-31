### Tool version
`v2.3.0-rc7` official release zip (`nv-uefi-unlocker-v2.3.0-rc7.zip`, SHA-256 `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f`). No local modifications.

### GPU and platform
- **GPU model, PCI ID, VRAM, modifications:** NVIDIA GeForce GTX 1650 Mobile / Max-Q (`TU117M`, `10de:1f9d`, `SUBSYS 17aa:3a5b`, `PMC_BOOT_0=0x167000a1`), 4 GB GDDR6, stock unmodified hardware.
  - Pre-unlock baseline (`diag-unlock.py` w/ `iomem=relaxed`): `7/8 TPC = 14/16 SM` (`896 CUDA`). Single healthy cut: `GPC0.TPC0` (`OPT=0x01`, `CTRL=0x00`, `DEFECTIVE=0x00`, `DISABLE_CP=0x00`); `GPC1` full (`4/4` TPC). `0` RECONF, `0` DEF. Full L2 (`LTC[0..3]` all `4/4` slices). `SM_SPEED_SELECT_*` all `0x0`, `READOUT 0x409668=0x0`, `GEN3_SPEED_DISABLE=0`.
- **VBIOS:** `90.17.7C.00.09`
- **CPU, board or system model, BIOS:** Intel Core i5-11300H (4c/8t), Lenovo `82K1` (`LNVNB161216`), BIOS `H4CN37WW(V2.06)` (06/18/2024), 24 GB DDR4 (8 GB + 16 GB @ 3200 MT/s).
- **OS, driver version:** Fedora Linux 45 (Workstation Edition), kernel `7.3.11-300.fc45.x86_64`, NVIDIA Open Kernel Module `620.85.02` (`GSP firmware = active`). Dual-boot with Windows (separate NVMe); `BootOrder[0]` is Fedora (`\EFI\fedora\shimx64.efi`).
- **Display connections, hybrid graphics, multiple GPUs or eGPU:** Laptop hybrid/MUXless (`Intel Iris Xe 8086:9a49` primary display + `GTX 1650 Mobile 10de:1f9d` headless `3D controller`), single dGPU, no eGPU/Thunderbolt.
- **Boot entry method, Secure Boot, CSM, ReBAR:** FAT32 USB stick via Lenovo `F12` one-time boot menu, Secure Boot `OFF`, kernel lockdown `[none]`, ReBAR `OFF` (`BAR1 = 256 MiB`, cap advertises `[256M/128M/64M]`). Power limit: `70.00 W` enforced (`50 W` default, `85 W` max).

### Procedure
- Prepared USB stick on the target machine using:
  ```bash
  bash make-usbroot.sh --family 16 --no-install-prompt --no-marker-prompt
  ```
  (Note: `fwimage_tu11x.bin` / `fwsignature_tu11x.bin` staged in badge mode from installed local driver `620.85.02`; `v67-tu11x-four-plm.bin` 64,000 B SHA-256 verified.)
- `tx.ini` (unarmed, manual `Space`/`Enter` confirmation, no ReBAR):
  ```ini
  tpc_unlock = all-off
  preserve_log = true
  select_bdf = 0000:01:00.0
  ```
- **Run #1 (RTD3 default ON):** `NVreg_DynamicPowerManagement=3` (`power/control=auto`). Booted via `F12` -> USB -> pressed `Space` -> chainloaded Fedora (`BootOrder[0]`).
- **Run #2 (RTD3 disabled):** Created `/etc/modprobe.d/99-nvidia-runtimepm.conf` with `options nvidia NVreg_DynamicPowerManagement=0x00` and ran `sudo dracut -f`. Booted via `F12` -> USB -> pressed `Space` -> chainloaded Fedora (`BootOrder[0]`).

### EFI execution result
Both Run #1 and Run #2 completed the standard TU11x four-gate + volatile fuse-shadow + `TPC-EDIT` + clean post-Gen3 FLR flow cleanly (manual `Space` confirm, zero errors, `CANARY` intact after console rebuild):
- `TPC-EDIT: DIE TU117 (die_id=0x167 PMC_BOOT_0=0x167000a1) 2 GPC x 4 TPC = 8 TPC / 16 SM full-die`
- `TPC-EDIT: PLAN auto=all-off ... resolved_unlock=[0x1,0x0,0x0,0x0,0x0,0x0,0x0] changed=true`
- `TPC-EDIT: STATUS before=[0x31,0x30,0x0,0x0,0x0,0x0,0x0] after=[0x30,0x30,0x0,0x0,0x0,0x0,0x0] active_tpcs=7->8 active_sms=14->16 STAT_GPC before=0x3c after=0x3c PTOP_FS before=0x1 after=0x0`
- `TPC-EDIT: RESULT OK - active TPC 7 -> 8, SM 14 -> 16; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff`
- `POST-FLR: verified (clean FLR + TU11X-GEN3 fuse shadows active, Gen3 capability present; four PLM gates kept open)`
- `POST-GOP: TU11X-GEN3 gates=[0xffffffff,0xffffff8f,0xffffffff,0xffffffff] open=false (informational) en_sw=0x1 g3=0x0 g23=0x0 bg3=0x0 sm_speed_or=0x0 LCAP=0x00454d04 LCAP2=0x0180001e WPR2=0x1ffffe00/0x0 CANARY=intact(0x0164c0de/0x0165cafe)`
- `FINAL: transaction complete, all DMA released, bridge BME restored`
- Chainloaded `Boot0003` -> `\EFI\fedora\shimx64.efi` cleanly.

### In-OS verification
- **Run #1 (RTD3 ON, `DynamicPowerManagement=3`):** Fedora booted normally with working driver, **but `libcuda.so.1` reported `SM_COUNT=14, TPC_COUNT=7, CUDA_CORES=896`** (expected volatile wipe when RTD3/`D3cold` parked the dGPU; post-boot BAR0 `CANARY` was not separately re-dumped on Run #1).
- **Run #2 (RTD3 OFF, `DynamicPowerManagement=0`):** Fedora booted normally with working `620.85.02` Open Kernel Module + GSP firmware active.
  - `libcuda.so.1` (`CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT`): **`SM_COUNT=16, TPC_COUNT=8, CUDA_CORES=1024`**.
  - **PTX `%smid` + deterministic compute verification** (2,048 blocks × 32 threads, 100,000 integer LCG iterations/block via `cuModuleLoadData`):
    - `UNIQUE_SMIDS (16): [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]`
    - `BLOCKS_PER_SM: 128 each` (uniformly scheduled across all 16 SMs)
    - `MATH_MISMATCHES: 0` (verified 1 block per SM bit-exact against CPU)
  - Post-unlock `diag-unlock.py` BAR0 dump: **not verified** (driver/CUDA functional & `%smid` proof collected instead).
  - Windows in-OS acceptance / `ssdiag`: **not verified** (tested on Fedora Linux only).

### Raw evidence
<details>
<summary>Run #2 key loader.log excerpts (partition GUIDs redacted)</summary>

```text
[  16002ms] INFO : loader::cmp_fuse_host: TPC-EDIT: DIE TU117 (die_id=0x167 PMC_BOOT_0=0x167000a1) 2 GPC x 4 TPC = 8 TPC / 16 SM full-die
[  16042ms] INFO : loader::cmp_fuse_host: TPC-EDIT: STATUS before=[0x31,0x30,0x0,0x0,0x0,0x0,0x0] after=[0x30,0x30,0x0,0x0,0x0,0x0,0x0] active_tpcs=7->8 active_sms=14->16 STAT_GPC before=0x3c after=0x3c PTOP_FS before=0x1 after=0x0
[  16042ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RESULT OK - active TPC 7 -> 8, SM 14 -> 16; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
[  16970ms] INFO : loader::tx: POST-FLR: verified (clean FLR + TU11X-GEN3 fuse shadows active, Gen3 capability present; four PLM gates kept open)
[  17550ms] INFO : loader::tx_booter: POST-GOP: TU11X-GEN3 gates=[0xffffffff,0xffffff8f,0xffffffff,0xffffffff] open=false (informational) en_sw=0x1 g3=0x0 g23=0x0 bg3=0x0 sm_speed_or=0x0 LCAP=0x00454d04 LCAP2=0x0180001e WPR2=0x1ffffe00/0x0 CANARY=intact(0x0164c0de/0x0165cafe) (read-only, after the console rebuild)
[  17590ms] INFO : loader::tx_booter: POST-GOP: TU11X-GEN3 unlock intact after the console rebuild (shadows active, Gen3 capability present)
[  17667ms] INFO : loader::tx: FINAL: transaction complete, all DMA released, bridge BME restored
```
</details>

Pre-unlock `diag-unlock.py` TPC matrix (`iomem=relaxed`, stock 14 SM):
```text
TPC die: TU117 (PMC_BOOT_0=0x167000a1 die=0x167; 2 GPC x 4 TPC x 2 SM = 8 TPC / 16 SM full die)
      GPC    STATUS      OPT         CTRL        DEFECTIVE   DISABLE_CP
      GPC0   0x00000031  0x00000001  0x00000000  0x00000000  0x00000000
      GPC1   0x00000030  0x00000000  0x00000000  0x00000000  0x00000000
        TPC0  TPC1  TPC2  TPC3   active
  GPC0  [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
  GPC1  [ ON] [ ON] [ ON] [ ON]   4 TPC / 8 SM
  total: 7/8 TPC active = 14/16 SM (1 fuse/OFF, 0 RECONF, 0 DEF)
```

*(Note: I can attach the full redacted `loader.log` as a follow-up comment if helpful.)*

### Performance comparison
Note: **No Tensor Cores on TU117**, and a locked 14-SM benchmark baseline was **not** recorded in the same session. All measurements below are from **Run #2 (unlocked 16 SM, stock clocks `1785 / 6000 MHz`)**:
- **Sustained FP32 FMA soak** (`1024 blocks × 256 threads × 200,000 iters × 8 FMAs × 40 rounds`, ~9.5 s, PTX `fma.rn.f32`):
  - **`3.67–3.68 TFLOPS`** sustained (`3.54 TF/s` avg incl. round 1 ramp), **`1785 MHz` SM / `6000 MHz` mem**, `~33 W`, peak `45.1°C`, **`total_mismatches=0`**.
  - Theoretical ceiling comparison at identical `1785 MHz`:
    - `14 SM (896 CUDA)`: `896 × 2 × 1.785 = 3.20 TFLOPS`
    - `16 SM (1024 CUDA)`: `1024 × 2 × 1.785 = 3.66 TFLOPS` (**measured throughput beats the 14-SM theoretical ceiling by ~15%**)
- **30 s combined CPU (8 threads `i5-11300H`) + GPU (16-SM FP32 FMA) thermal check:**
  - CPU held flat `4000 MHz` (`89.0°C` peak), GPU held flat `1785 / 6000 MHz` (`56.0°C` peak, `34.85 W`, `clocks_event_reasons.active=0x0`).
- **Separate post-unlock note (stock vs. LACT OC — not part of unlock validation):** Stock 16-SM VRAM D2D bandwidth measured `170.84 GB/s` (`6000 MHz`, `0` integrity errors); with LACT `mem_clock_offsets: {0: 1200}` (`6600 MHz`), measured `189.54 GB/s` (`+10.9%`, `0` errors).

### Limitations and related reports
- **What this report adds:** First field report for mobile **GTX 1650 `10de:1f9d` (`TU117M`, `SUBSYS 17aa:3a5b`)** on Linux (**Fedora 45**, Open Kernel Module `620.85.02`, GSP active) confirming `tpc_unlock = all-off` (`7→8 TPC / 14→16 SM`) survives clean post-Gen3 FLR and executes bit-exact FP32/INT32 compute across all 16 `%smid`s when RTD3 is disabled (`NVreg_DynamicPowerManagement=0`). Complements desktop `10de:1f82` (#382) in `v2.3.0-rc6`.
- **Not verified:**
  - Windows boot / `ssdiag` acceptance on `10de:1f9d`
  - Post-unlock `diag-unlock.py` BAR0 read-back
  - ReBAR (`256 MiB` left stock)
  - S3 sleep/resume survival (expected to clear volatile state)
  - Extended gaming/VRAM stress testing (only compute + D2D copy integrity checks run so far)
- **Observation:** `gates` read `[0xffffffff, 0xffffff8f, 0xffffffff, 0xffffffff]` post-FLR (`XVE_B_PLM` returned to `0xffffff8f` while the other three stayed `0xffffffff`), and the card still passed `POST-FLR: verified`, `POST-GOP`, and Fedora Open Kernel Module `620.85.02` init with all 16 SMs active.

