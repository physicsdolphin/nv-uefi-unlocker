# AD103 RTX 4080 (`10de:2704` / `1043:8900`): 76→78 SM OVR Sandwich Validation (Linux GSP-RM & Windows 11 Legacy, 2026-12-28)

Hardware validation of the 3-phase `GPC_OVR` sandwich (`--ovr-race --sync-wpr`) from issue `#237` on an ASUS GeForce RTX 4080 (AD103), covering signed `AHESASC` (`SEC2_MBOX0 = 0x9F`) isolation, Linux GSP-RM (`621.73.03`) validation and the `ssdiag 0.9.3` fixes, fixed-clock 76 vs. 78 SM A/B scaling, a 100-iteration P8 ↔ P0 boost soak, and Windows 11 WHQL `596.36` Legacy bring-up.

> **Scope:** All writes are **volatile BAR0 registers only** (`FEAT_PLM`, `RECONFIG_PLM`, `GPC1_OVR`) and reset to stock on cold power-off; no eFuses or firmware images were modified. This is a pre-release bring-up evidence record, not a daily-driver stability claim.
>
> **Second AD103 SKU field confirmation (2026-12-28):** mediaizy validated the same OVR sandwich on an MSI RTX 4070 Ti SUPER (`10de:2705`, `GPC2.TPC0`, Windows Legacy driver 621.47) using a pure-SS + open `RECONFIG_PLM (0x8200d8)` handoff and `ssdiag 0.9.4 --ovr-race`, reaching 68 SM / 34 TPC with `problem=0` and no Code 43. See [issue237-2705-ovr-race-1228](../issue237-2705-ovr-race-1228/README.md).

> **Two-cut 4080 field follow-up (2026-12-28):** grayexoc's ASUS RTX 4080 (`10de:2704`, SUBSYS `1043:88a1`, VBIOS `95.03.2b.40.48`, driver 621.01 DCH) moved from 38/40 TPC (76/80 SM) with two plain RECONF cuts (`GPC0.TPC0` + `GPC1.TPC0`) to 40/40 TPC / 80/80 SM after the OVR suggestion; GPU-Z confirms 10240 shaders / 320 TMUs. No raw race log or post-unlock ssdiag text was attached, and 80-SM execution/performance/soak remain unverified. See [d358-2704-4080-ovr-2cut-1228](../d358-2704-4080-ovr-2cut-1228/README.md).

## Hardware & Environment

- **GPU:** ASUS GeForce RTX 4080 (`10de:2704`, subsys `1043:8900`, BDF `0000:01:00.0`, AD103 `PMC_BOOT_0 = 0x193000a1`, VBIOS `95.03.33.00.7d`)
- **Stock floorsweep:** `38/40` TPC (`76/80` SMs), `GR_GPC_WIN = [4, 5, 5, 6, 6, 6, 6]`, `STATUS_OPT_TPC_GPC = [0x1, 0x1, 0x0, 0x30, 0x0, 0x0, 0x0]`
  - `GPC0.TPC0`: `OPT = 0x1`, `RECONF = 0x0` (`[OFF]`)
  - `GPC1.TPC0`: `OPT = 0x0`, `RECONF = 0x1`, `CTRL = 0x0`, `DEFECTIVE = 0`, `DISABLE_CP = 0` (`[REC]`)
- **UEFI handoff:** AD102 `--gate six` payload opening `FEAT_PLM (0x823804) = 0xffffffff` (`SS0 = 0x88888888`, `SS1 = 0x8`) and **`RECONFIG_PLM (0x8200d8) = 0xffffffff` left open with `GPC1_OVR = 0`**; `WPR`/`WPRCFG`/`FBPA` left at stock.
- **Linux host:** Arch Linux (`7.3.8-1-cachyos-bore`), `nvidia-vulkan-open-dkms 621.73.03` Release Build, `iomem=relaxed`, `pci-stub.ids=10de:2704`, `module_blacklist=gpu_unlock`
- **Windows host:** Windows 11 25H2 (build `26200.6584`), WHQL `596.36` DCH (`32.0.15.9636`, `EnableGpuFirmware` unset / Legacy mode), `ssdiag-x86_64-windows-0.9.3.exe` (`pmxdrv`)

---

## 1. Signed `AHESASC` (`SEC2_MBOX0 = 0x9F`) Isolation Matrix

| Run | `RECONFIG_PLM` (`0x8200d8`) | `GPC1_OVR` (`0x820a44`) | `CTRL_OPT_TPC_GPC1` (`0x82083c`) | `STATUS_OPT_TPC_GPC1` (`0x820c3c`) | `tpc_sum` | `AHESASC` (`bin_id=0x0f`) |
|---|---|---|---|---:|---:|---|
| `OVR=1` (78 SM) | open → `0xffffff8f` | `1` | `0` | `0x1 → 0x0` | 39 | FAIL (`SEC2_MBOX0 = 0x9F`) |
| `SWAP` (`TPC0 ↔ TPC1`) | open → `0xffffff8f` | `1` | `2` | `0x1 → 0x2` | 38 | FAIL (`SEC2_MBOX0 = 0x9F`) |
| `NULL-OVR` (stock mask) | open → `0xffffff8f` | `1` | `1` | `0x1` (identical to stock) | 38 | FAIL (`SEC2_MBOX0 = 0x9F`) |
| **Open `RECONFIG_PLM`** | **`0xffffffff` (kept open)** | **`0`** | **`0`** | `0x1` (stock) | 38 | **PASS (`ret=0x0`, `MBOX0=0x0`)** |

- `NULL-OVR` (`OVR=1, CTRL=1`) proves `AHESASC` rejects **`OVR != 0`** directly even when `STATUS_OPT_TPC_GPC` and `GR_GPC_WIN` are bit-for-bit identical to stock.
- Leaving `RECONFIG_PLM (0x8200d8) = 0xffffffff` open with `OVR = 0` passes `AHESASC` cleanly and **survives** UEFI FLR/GOP, `AHESASC`, `ASB`, Linux `GSP-RM`, and Windows Legacy boot.

---

## 2. Linux GSP-RM (`621.73.03`) Validation & `ssdiag 0.9.3` Fixes

Testing upstream `tools/diag-unlock.py` (`471e43aa`) with:
```bash
sudo python3 -B diag-unlock.py --bdf 0000:01:00.0 --ovr-race --sync-wpr \
  --trigger-cmd 'modprobe -C /dev/null nvidia'
```
*(After stopping `display-manager` and unbinding `0000:01:00.0` from `pci-stub`.)*

### Bugs Found & Fixed (Shipped in `ssdiag 0.9.3` / `tools/diag-unlock.py`)
1. **`wait_for_tgsp()` `READ || WRITE` false-trigger:** On Ada, `WPR_ALLOW_WRITE (0x1fa818)` reaches `0x08000800` during `booter_load` while `WPR_ALLOW_READ (0x1fa814)` is still `0x08000e00` (`+429.323 ms`, **105.4 ms** before real `T_gsp` at `+534.754 ms`). The OR logic triggered early, dropping `GPC1_OVR = 0` mid-`OBJGRMGR` init (`118.679 ms` before WPR1 lock), leaving CUDA at `76 SMs` while hardware ended at `tpc_sum = 39` (`Xid 109 CTX SWITCH TIMEOUT`). Requiring **both** `READ && WRITE` to match fixes Ada while preserving Turing Legacy `(0x08000f00, 0x08000800)`.
2. **`OVR_WPR1_LO` constant typo:** Corrected `0x001F_A824` (`WPR2_ADDR_LO`) → `0x001F_A81C` (`WPR1_ADDR_LO`).
3. **`SCHED_FIFO:80` timing margin:** Under `SCHED_FIFO:80`, `T_gsp → WPR1 lock` shortened from `~354–357 ms` (`SCHED_OTHER`) to **`344.1 ms`**, leaving `4.116 ms` margin at `--drop-ms 340`. Lowering the default to **`335 ms`** restores comfortable margin on both sides.
4. **Linux `pci-stub` prerequisite:** `diag-unlock.py` does not unbind `pci-stub`, so `0000:01:00.0` must be unbound before invoking it (or inside `--trigger-cmd`).

### Patched `diag-unlock.py` Live Run (`RESULT=RACE-OK`, Fresh Cold Boot)
```text
ovr-race: 0000:01:00.0 PMC_BOOT_0=0x193000a1 family=ada RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
  plan: GPC1 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x1 -> drop 0x1 / target 0x0
  PHASE 1 arm: GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK
  timing: WPR-SYNC T_gsp+340ms -> drop, WPR1-lock+1ms -> restore (offset 0x1fa814, value 0x08000800, lock_mask 0x80, timeout 15000ms)
  priority: nice=-20, SCHED_FIFO:80 (Linux CFS/RT preemption can still interrupt polling)
  trigger: modprobe -C /dev/null nvidia
  [+0.000ms] trigger spawned: modprobe -C /dev/null nvidia
  [+0.000ms] WPR baseline: READ(0x1fa814)=0x08000000 WRITE(0x1fa818)=0x08000000 WPR1_LO=0x1ffffe00
  [+417.628ms] WPR sync reg(0x1fa814) 0x08000000 -> 0x08000e00
  [+417.628ms] WPR_ALLOW_WRITE(0x1fa818) 0x08000000 -> 0x08000800
  [+517.600ms] WPR sync reg(0x1fa814) 0x08000e00 -> 0x08000800
  [+517.600ms] T_gsp DETECTED: WPR_ALLOW_READ(0x1fa814)=0x08000800 WRITE(0x1fa818)=0x08000800
  [+857.607ms] PHASE 2 drop (T_gsp+340.007ms): OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK
  [+861.716ms] WPR sync reg(0x1fa814) 0x08000800 -> 0x08000880
  [+861.716ms] WPR_ALLOW_WRITE(0x1fa818) 0x08000800 -> 0x08000880
  [+861.716ms] WPR1_LO(0x1fa81c) 0x1ffffe00 -> 0x03f30000
  [+861.716ms] WPR1 LOCK DETECTED: WPR_ALLOW_READ(0x1fa814)=0x08000880 WRITE=0x08000880 (drop->lock margin 4.116ms)
  [+862.723ms] PHASE 3 restore (WPR1-lock+1.007ms): OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
  [+1142.144ms] trigger exit: exit=0
  final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x193000a1 OK
  final driver binding: nvidia
ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check nvidia-smi / dmesg for driver acceptance)
```

| Post-Run Check | Value |
|---|---|
| `WPR1_ADDR_LO / HI` | `0x03f30000 / 0x03f35800` |
| `WPR_ALLOW_READ / WRITE` | `0x08000880 / 0x08000880` |
| `SEC2 / FECS / GPCCS[0..6] SCTL` | all `0x00007021` (`SEC2 MBOX0 = 0x0`, `RING_INTR0/1 = 0x0`) |
| `STATUS_OPT_TPC_GPC[0..6]` | `[0x1, 0x0, 0x0, 0x30, 0x0, 0x0, 0x0]` |
| `GR_GPC_WIN[0..6]` (`tpc_sum`) | `[4, 5, 6, 6, 6, 6, 6]` (`39`) |
| CUDA SM count / `%nsmid` / `%smid` | `78 (39 TPCs)` / `78` / `78` unique (`0..77`), `32..32` blocks/SM |
| Compute check (`2496` blocks × `256` thr) | `0/2496` INT32 & `0/2496` FP32 bit-exact mismatches (`34.117 ms`, `14.98 TFLOPS`) |
| `dmesg` / KMS desktop | Clean load (zero Xids / NVRM assertions); Plasma running on `nvidia_drm` |

---

## 3. Fixed-Clock 76 vs. 78 SM A/B Scaling & 100-Iteration Soak (Linux)

Locked clocks on both boots: `2100 MHz` graphics / `11201 MHz` memory (`nvidia-smi -lgc 2100,2100 -lmc 11201,11201`, `lactd` stopped), `grid = 5928` (`2 × lcm(76, 78)`, zero tail-wave bias), `repeats = 10`, both boots SS-unlocked (`SS0 = 0x88888888`, `SS1 = 0x8`). Theoretical `78 / 76` scaling: **`+2.63%`**.

| Kernel | Unit | 76 SMs (median) | 78 SMs (median) | Delta | Mismatches (76/78) |
|---|---|---:|---:|---:|---:|
| `fp32_fma` (CUDA cores, +256) | TFLOPS | 39.328 | **40.364** | **`+2.64%`** | 0 / 0 |
| `tensor_fp16_mma` (4th-gen Tensor, +8) | TFLOPS | 163.417 | **167.717** | **`+2.63%`** | 0 / 0 |
| `int32_mad` (INT32 ALUs, +128) | TOPS | 20.422 | **20.959** | **`+2.63%`** | 0 / 0 |
| `smem_bw` (per-SM SRAM) | TB/s | 5.107 | **5.241** | **`+2.63%`** | 0 / 0 |
| `vram_bw` (256 MiB full-verify control) | GB/s | 568.642 | **571.285** | `+0.46%` | 0 / 0 |

Compute kernel median-to-best jitter was `< 0.002 ms` on both boots. Post-run telemetry: `76 SM` = `2100 / 11201 MHz, 83.8 W, 53.2 °C`; `78 SM` = `2100 / 11201 MHz, 82.3 W, 44.0 °C`.

**100-iteration P8 ↔ P0 boost soak (unlocked clocks, 18 min):**
- `100 / 100` PASS, `0` failures, `0` total mismatches across FP32, Tensor FP16 MMA, INT32, 32 KiB SMEM, and full 256 MiB VRAM verification
- `(sms, hw_nsmid, active_sms) = (78, 78, 78)` on all 100 cycles
- Clocks: `210 MHz` idle → **`2835 MHz`** boost | max **`169.2 W`** | max **`62.0 °C`**

---

## 4. Windows 11 WHQL `596.36` (Legacy Mode) Validation via `ssdiag v0.9.3`

### Windows Legacy Findings
- **Baseline:** `CANARY_A/B = 0x0164c0de / 0x0165cafe` intact, `FEAT_PLM = 0xffffffff`, `SS0 = 0x88888888`, `SS1 = 0x8`, **`RECONFIG_PLM = 0xffffffff (OPEN)`**, `WPR2_LO / HI = 0x1ffffe00 / 0x00000000`.
- **Sync register (`--raw-watch 8000`):** In Windows Legacy mode, `WPR_ALLOW_READ (0x1fa814)` transitions `0x08000000 -> 0x08000e00 -> 0x08000e80 -> 0x08000080` and **never hits `0x08000800`**. Only **`WPR_ALLOW_WRITE (0x1fa818)`** hits `0x08000800 -> 0x08000880`, with a **`111.675 ms`** delta (`+1864.950 ms -> +1976.625 ms`), so `--sync-offset 0x1fa818 --drop-ms 90 --restore-ms 1` is required.
- **Trigger behavior:** Default `pnputil /restart-device` against a live `nvlddmkm.sys` froze during driver stop/teardown after Phase 1 armed `GPC1_OVR = 1`. Disabling at stock `OVR = 0` first (`pnputil /disable-device`), verifying BAR0 stayed mapped (`0x0 = 0x193000a1`, `0x8200d8 = 0xffffffff`), and triggering `pnputil /enable-device` via a batch wrapper (avoiding `cmd.exe /C` splitting on `&`) succeeded first try. Note `--select 2704` is required on Windows PnP IDs (`VEN_10DE&DEV_2704`).

### Windows Pass Log (`ssdiag v0.9.3`, `RESULT=RACE-OK`)
```text
ovr-race: PCI\VEN_10DE&DEV_2704&SUBSYS_89001043&REV_A1\<instance> BAR0=de000000 PMC_BOOT_0=0x193000a1 family=ada RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
  plan: GPC1 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x1 -> drop 0x1 / target 0x0
  PHASE 1 arm: GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK
  timing: WPR-SYNC T_gsp+90ms -> drop, WPR1-lock+1ms -> restore (offset 0x1fa818, value 0x8000800, lock_mask 0x80, timeout 15000ms)
  priority: process=HIGH_PRIORITY_CLASS thread=TIME_CRITICAL (Windows quantum/preemption can still interrupt user-mode polling)
  trigger: cmd /C enable-4080.bat
  [+0.000ms] trigger spawned: cmd /C enable-4080.bat
  [+0.000ms] WPR baseline: sync(0x1fa818)=0x08000000 WPR1_LO=0x1ffffe00
  [+506.751ms] WPR sync reg(0x1fa818) 0x08000000 -> 0x08000800
  [+506.751ms] T_gsp DETECTED: sync(0x1fa818)=0x08000800
  [+596.753ms] PHASE 2 drop (T_gsp+90.002ms): GPC1 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK
  [+617.751ms] WPR sync reg(0x1fa818) 0x08000800 -> 0x08000880
  [+617.751ms] WPR1_LO(0x1fa81c) 0x1ffffe00 -> 0x03fb0600
  [+617.751ms] WPR1 LOCK DETECTED: WPR_ALLOW_READ(0x1fa818)=0x08000880 WRITE=None (drop->lock margin 21.000ms)
  [+618.753ms] PHASE 3 restore (WPR1-lock+1.002ms): GPC1 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
  [+618.762ms] trigger exit: Some(0)
  final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x193000a1 OK
  device PnP after trigger: status=0x0180200a problem=0
ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check Device Manager / nvidia-smi for driver acceptance)
```

| GPU-Z `2.72.0` Metric | Stock RTX 4080 | Unlocked (`GPC1_OVR = 1`) |
|---|---|---|
| **Shaders** | `9728 Unified` (`76 SMs` / `38 TPCs`) | **`9984 Unified`** (`78 SMs` / `39 TPCs`) |
| **ROPs / TMUs** | `112 / 304` | **`112 / 312`** |
| **Texture Fillrate** | `788.9 GTexel/s` | **`809.6 GTexel/s`** |
| **Pixel Fillrate** | `290.6 GPixel/s` | `290.6 GPixel/s` |

---

## 5. Pending Validation
- Sustained 3D / Vulkan rasterization
- RT core workload
- Suspend / resume
