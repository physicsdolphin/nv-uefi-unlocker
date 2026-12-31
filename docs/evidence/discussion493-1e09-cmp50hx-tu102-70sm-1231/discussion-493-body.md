### Hardware & Software Setup
- **GPU:** NVIDIA CMP 50HX (`10DE:1E09`, subsys `10DE:1554`, `PMC_BOOT_0 = 0x162000a1`, VBIOS `90.02.60.00.1A`, 320-bit 10 GB Micron GDDR6, PG150)
- **Platform:** HUANANZHI X99-TF, Windows 11 x64, NVIDIA driver `621.47` (`TuringGSP=ON`)
- **Unlock path:** 12-write TU10x all-gates SEC2 payload (`v67-tu10x-four-plm.bin`, SHA-256 `91065d95...8b123`) + two-pass PCIe FLR (Pass 1 fuse/GPC/TPC unlock → PCIe FLR topology re-latch → Pass 2 FWSEC/Booter re-ignition)
  - Initially tested via `nv-uefi-unlocker v2.3.0-rc7`, then integrated directly into `AdaUnlockDxe.efi` (stickless DXE driver alongside an `RTX 3070M` GA104 secondary/display GPU)

---

### Factory Fuse / Floorsweeping Map (Stock: 28/36 TPC = 56 SM, 3584 CUDA)
- `STAT_GPC (0x21c1c)` = `0x08` (`GPC3` disabled as `[DEF]`, `PES3 = 0x7`)
- `STATUS_TPC`:
  - `GPC0`: `0x01` → `GPC0.TPC0 [OFF]` (harvested, not marked defective)
  - `GPC1`: `0x20` → `GPC1.TPC5 [DEF]` (marked defective)
  - `GPC2`: `0x00` (all 6 TPCs active)
  - `GPC3`: `0x3f` → entire `GPC3 [DEF]` (all 6 TPCs marked defective / disabled at GPC+PES+TPC level)
  - `GPC4`: `0x00` (all 6 TPCs active)
  - `GPC5`: `0x00` (all 6 TPCs active)
- **Display Engine fuses:** `DISPLAY_DEFECTIVE = 0`, `CP = 0`, `DISP_HEAD_DISABLE = 0`, `STAT_PERLINK = 0`; only `DISPLAY_DISABLE (0x2137c) = 1`.

---

### Test 1 — 70 / 72 SM Unlock (`GPC3` full + `GPC0.TPC0`, keeping `GPC1.TPC5 [DEF]` disabled)
- **Post-FLR topology:** `GR_TOPO = 0xa050006`, `RING_ENUM_GPC = 0x6`, `STAT_GPC = 0x0`, `PES3 = 0x0`, `STATUS_TPC = [0x0, 0x20, 0x0, 0x0, 0x0, 0x0]` → **35/36 TPC = 70 SM (4,480 CUDA cores, 280 TMUs)** — `+25%` compute/texture units over stock `56 SM`, exceeding desktop `RTX 2080 Ti (68 SM)`.
- **GPU-Z / `ssdiag` / `gpu-unlock`:** `4480 Unified`, `80 ROPs / 280 TMUs`, `474.6 GTexel/s`, `TOPO CHECK consistent`, FP16 Tensor unlocked (`60–62 TFLOPS`, `97%` AI cores vs `53 TFLOPS` at 56 SM).
- **Custom CUDA Silicon Torture Test (`stress_70sm.cu`, 2 back-to-back heat-soaked P0 runs under daily UV `+150 MHz / 1650 MHz cap / 185 W` + uncapped stock check):**

| Phase | Workload | Run 1 | Run 2 (Heat-soaked) | Errors / Diffs |
|---|---|---:|---:|---|
| **1. Per-SM Logic** | ALU, FP32 FMA, SFU (`sin/cos`), 48 KB SMEM, warp shuffle pinned per `%smid` | `70/70 SMs` (`2522–2585` blocks/SM) | `70/70 SMs` (`2530–2583` blocks/SM) | **`0` errors (PASS)** |
| **2. Per-SM Tensor WMMA** | Native `wmma::mma_sync m16n16k16` per `%smid` | `70/70 SMs` (`1890–1942` blocks/SM) | `70/70 SMs` (`~1920` blocks/SM) | **`0` errors (PASS)** |
| **3A. `FP16 → FP32` Tensor** | `200 × 8192³` non-uniform matrices (`cuBLAS`) | **`87.34 TFLOPS`** (`97.1–99.1` uncapped) | **`86.78 TFLOPS`** | `cpu_errs=0/64`, `bit_diffs=0` (**PASS**) |
| **3B. `INT8 → INT32` IMMA** | `200 × 8192³` (`cuBLAS`) | **`33.24 TOPS`** | **`32.48 TOPS`** | `cpu_errs=0/64`, `bit_diffs=0` (**PASS**) |
| **3C. `FP32` SGEMM** | `120 × 8192³` full CUDA load (`cuBLAS`) | **`13.60 TFLOPS`** (`14.54–14.89` uncapped) | **`13.41 TFLOPS`** | `cpu_errs=0/64`, `bit_diffs=0` (**PASS**) |
| **4. GDDR6 / L2 Crossbar** | `7.5 GiB × 6` patterns across all 70 SMs (write + verify) | **`237.8 GB/s`** | **`237.4 GB/s`** | **`0` bit errors (PASS)** |

- **Windows Event Log (`nvlddmkm` / `Display` / `WHEA`):** `0` errors / `0` TDRs.
- **Verdict for 70 SM:** The entire `[DEF]`-marked **`GPC3` (+12 SM)** and `[OFF]`-marked **`GPC0.TPC0` (+2 SM)** are **100% healthy, bit-exact silicon** — purely fused off for CMP 50HX binning.

---

### Test 2 — 72 / 72 SM Unlock (also enabling `GPC1.TPC5 [DEF]`)
- **Boot:** Booted into Windows cleanly at full `36/36 TPC = 72 SM (4,608 CUDA)` at stock P0 (`1890 MHz / 225 W`).
- **Stress test result:** Immediately caught a genuine factory silicon defect isolated specifically to `GPC1.TPC5` (`SM 62`):
  - **Phase 1 (`0.4 s`):** `[FAIL P1] SM 62: 52914 errors!` (all other `71/72` SMs reported `0` errors).
  - **Phase 2 (`WMMA`):** Crashed with `CUDA ERR unspecified launch failure (719)`.
- **Verdict for 72 SM:** `GPC1.TPC5 [DEF]` (`SM 62`) is genuinely defective silicon. **`70 / 72 SM` (`4,480 CUDA`)** is the exact clean physical ceiling of this TU102 die.

---

### Additional Note on PCIe Gen3 + 70 SM Interaction (Windows `621.47`, `TuringGSP=ON`)
- Clearing the 3 Gen3 fuse shadows + applying BAR0 Gen3 policy + `XVE_LTSSM=6` inside UEFI after Pass 2 successfully promotes `LNKCAP` to `0x453d03 (Gen3)` / `LNKCAP2 = 0xe` prior to OS handoff.
- However, once Windows loads `nvlddmkm 621.47` with `TuringGSP=ON`, GSP reverts `PRIV_MISC_1` (`0x20342d00 → 0xe0b46d00`), `FUSE_GEN23` (`0 → 1`), and `LNKCAP` (`0x453d03 → 0x453d01`) at `gsp-ready`, consuming the one-shot `XVE_LTSSM` adoption latch.
- Attempting a post-boot Windows Root Port Link Disable (Hot Reset) workaround while 6 GPCs (`70 SM`) are active results in `Code 43` (`CM_PROB_FAILED_POST_START`) and can trigger a `Vid.sys` `0x1a (0x5100)` bugcheck if WSL2/Hyper-V (`vmmemWSL`) is active; avoid OS Hot Reset on whole-GPC unlocked Turing cards.