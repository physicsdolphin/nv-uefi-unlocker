# NVIDIA Quadro P4000 (`10de:1bb1`, GP104GL): Full GP104 Volatile Unlock (`14 → 20 SM` & `1 → 2 NVENC`) via Row 0/1 Zero-Sense & Two-Pass `XVE SW_RESET`

Captured 2027-01-01 to 2027-01-02 on Ubuntu 26.04.1 LTS (kernel `7.0.0-56-generic`, NVIDIA proprietary driver `580.196.11`, Secure Boot OFF).

- **Phase 1 (PR #607):** 100% read-only `O_RDONLY` / `PROT_READ` baseline capture (`4096 B` PCI config, BAR0, 703-register `NV_FUSE` table, 2-pass `NV_PROM` offline structural analysis).
- **Phase 2 (PR #630):** Volatile Linux `/proc/driver/nvidia/registry` (`vbios=`) VDE/BIP3 `DEVINIT` control testing `EN_SW_OVERRIDE=1` alone (ignored for `OPT_NVENC_DISABLE` / `OPT_TPC_DISABLE`), GP104 `0x40000` (256 KiB) `vbios=` cap, and 2018 VDE `+0x20` PMU DMEM shift.
- **Phase 3 (this update):** Volatile Row 0/1 zero-sense (`FUSECTRL` `PD_CTRL + SENSE_CTRL`, per `@84634E1A607A` / [#653](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/653) and `Muskwak`'s GP104 GTX 1070 replication in [#630](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/630)) plus **two-pass Host `XVE SW_RESET`** unlocking **all six harvested SMs (`14 → 15 → 20 SM`, `2,560` CUDA cores, `4/4` GPCs)** **and** the harvested second hardware video encoder (**`1 → 2 NVENC`**, `NVENC0 + NVENC1`) on the same boot — essentially turning it from a P4000 into an unofficial volatile P5000 with half the VRAM (GP104 compute and dual-NVENC topology — I guess you could call it a P4500?). **Zero VBIOS EEPROM/flash writes, zero OTP/fuse writes (`FUSECTRL CMD=2` and `0x21004..0x2103f` hard-banned), zero `XVE GPU_RESET` (`cfg 0x700` bit 0).** Reset or Fundamental SBR restores stock `14 SM / 1 NVENC`.

> **Correction to earlier Phase 2 draft:** An earlier draft of PR #630 overstated our `EN_SW_OVERRIDE=1`-only negative result as proving `SW_OVERRIDE_FUSE` hard-locked `OPT_*` writes on this card. That conclusion was premature — only `EN_SW_OVERRIDE=1` alone had been tried. Following `physicsdolphin`'s review on #630, `@84634E1A607A` / `KenSoft`'s Row 0/1 zero-sense method in #653, and `Muskwak`'s GP104 GTX 1070 (`15 → 20 SM`) replication, testing Row 0/1 zero-sense on this same Quadro P4000 unlocked all six harvested SMs and (with a second `XVE SW_RESET`) `NVENC1`. This closes the `Quadro P4000 1bb1 | ignored | not reported` row in [pascal-gp106-gp107-0102](../pascal-gp106-gp107-0102/README.md).

## Evidence Tiers

- **Observed (live readback & workload verification):**
  - **Phase 1:** PCI config (`4096 B`), BAR0 baseline registers, 703-register GP104 `NV_FUSE` table (`SFK`/`PDI` redacted without reading), stock CUDA/NVENC baseline, and 2-pass `NV_PROM` readback (`stable=True`).
  - **Phase 2:** Stage 0 stock control, `272,384 B` silent `NV_PROM` fallback vs. `262,144 B` (`0x40000`) window `0.078s EIO` oracle, `EN_SW_OVERRIDE=1` accepted in `0.525s`, and direct `OPT_NVENC_DISABLE` / `OPT_TPC_DISABLE` writes ignored under `EN_SW_OVERRIDE=1` alone (including pre-latched across `XVE SW_RESET`).
  - **Phase 3 (new):**
    - **Stage Z2 (`14 → 15 SM`, 1-pass zero-sense):** `OPT_TPC_DISABLE 0x3f → 0x1f`, `GPC0_FS 0x00040004 → 0x00040005`, `15/15` SMs verified across `480,000` blocks / `61,440,000` FP32+INT32 lanes (`wrong=0`), `+7.07%` clock-normalized FP32 (ideal `15/14 = +7.14%`), stock `NVENC0` healthy, `0 Xid`s.
    - **Stage Z3 (`14 → 20 SM`, 1-pass zero-sense):** `ENUM(gpc=4,fbp=4,rop=8)`, `GPC_FS=[0x00040005 × 4]` (`2,560` cores), verified across **7 consecutive `500 × 65536` runs** (initial + 6-pass thermal soak to `70°C`, **`4,480,000` blocks / `573,440,000` lanes, `224,000` blocks/SM, `wrong=0`**), `+22.7%` raw FP32 (`2783.9` vs. `2269.0 GFLOPS` at ~`4 W` lower board power) and `+41.0%–+43.5%` clock-normalized (ideal `20/14 = +42.86%`), flat `memcpy` (`~202 GB/s`), stock `NVENC0` healthy, `0 Xid`s.
    - **Stage Z1 (`1 → 2 NVENC`, single-pass vs. two-pass `XVE SW_RESET`):** Single-pass `OPT_NVENC_DISABLE=0` populated `PTOP_DEVICE_INFO[24..26]` (`0x041cc08d`), **but** left `NVENC1 (0x1cc000)` returning `0xbadf1301` (`NV_PPRIV_SYS_PRI_ERROR_CODE_FECS_PRI_FLOORSWEEP`) and caused `ffmpeg` to block after `supports NVENC`. A **second Host `XVE SW_RESET` + pure stock VBIOS DEVINIT** (with `EN_SW=1`, `OPT_NVENC=0`, `STAT_NVENC=0`, and all 8 `ROW01` shadows directly observed persisting across `XVE SW_RESET`) woke `NVENC1 (0x1cc000)` to `HWCFG=0x20408040`, lifting `h264_nvenc` `2×` `+53.2%`, `3×` `+77.4%`, `4×` file `+52.3%`, and `hevc_nvenc` `4×` file `+49.1%`, with byte-identical stream sizes, `0` software-decode errors, **both** `NVENC0` and `NVENC1` transitioning `CPUCTL 0x10 → 0x20` (`EXCI=0`), and `0 Xid`s.
    - **Combined Full-Die (`20 SM + 2 NVENC`, 2-ROM two-pass `XVE SW_RESET`):** Pass 1 (`zs-nvenc1`) → `XVE SW_RESET` → Pass 2 (`stage4-full`, `46/100 B` in Slot 1, **no** zero-sense) booted in `0.527s` with `0` GPCCS faults, proving cleared Row 0/1 `SW_OVERRIDE_FUSE` bit 5 also persisted across `XVE SW_RESET`. Same-boot verification passed all `20/20` SMs (`81.92M` lanes `wrong=0`, `2782.1 GFLOPS`, `202.21 GB/s`), `NVENC_2X 374.5 fps`, `h264 4× 460.8 fps` (`1200` frames, `0` decode errors), `hevc 4× 575.9 fps` (`1200` frames, `0` decode errors), both `NVENC0/1 CPUCTL=0x20 EXCI=0`, `FUSECTRL=0xc0040000`, all 8 `ROW01=[1,1,4,1,1,1,1,1]`, and `0 Xid`s.
    - **Restore:** Verified Fundamental SBR restore back to stock OTP fuses (`EN_SW=0`, `OPT(gpc=1,tpc=0x3f,pes=7,nvenc=2)`, `Binary: ""`) after every Phase 2 run and after Stage Z1, Z2, Z3, and Z1-TwoPass (the final Full-Die `20 SM + 2 NVENC` session remained active after verification).
- **Derived (offline analysis & clock normalization):** PCIR/NPDE image chain, BIT tokens, Falcon ucode descriptors, BIP3/DEVINIT layout & `0x71` padding slots (`0xcd5e..0xcdc2` 100 B + `0x8843..0x8862` 31 B), GP104 `0x40000` `vbios=` cap, 703-fuse diff vs. [gp104-1b81](../gp104-1b81/README.md), and per-GHz FP32 scaling ratios.
- **Untested / Not Performed:** 3D/rasterization/graphics workloads (OpenGL/Vulkan), true GPU-time simultaneous CUDA-kernel + dual-NVENC power overlap (in the combined script, the 4.7 s of 4× H.264/HEVC encoding ran during the ~19 s CPU lane-reference precomputation before the 15.84 s GPU CUDA kernel launched), multi-hour sustained stability, Windows driver testing, and direct OTP Row 0/1 reads.

## Key Findings

### Phase 3: Full-Die `14 → 20 SM` & `1 → 2 NVENC` Unlock (New)

1. **Row 0/1 zero-sense unlocks all six harvested SMs on Quadro P4000 (`OPT_SUBREVISION=3`):**
   - Using `@84634E1A607A` / #653's sequence (`FUSECTRL 0x21000 = 0x04000000 → 0x04000003 + 5 ms → 0x0 + 5 ms → EN_SW=1 → OPT_* → restore all 8 Row 0/1 shadows `[1, 1, 4, 1, 1, 1, 1, 1]` with `OPT_PRIV_SEC_EN=1` last`), both `GPC1.TPC0` (`14 → 15 SM`) and the entire disabled `GPC0` (`+5 SMs` + `3 PES`, `14 → 20 SM`) initialized cleanly in a single VDE pass (`0.536s`, `0` GPCCS faults, `FUSECTRL=0xc0040000`, all 8 Row 0/1 shadows verified intact).
   - > **Safety note (`FUSECTRL`):** `FUSECTRL` `CMD=2` burns OTP fuses permanently and is 1 bit away from `CMD=3` (`SENSE_CTRL`). Every patched ROM was independently re-decoded offline and hard-refused if any `FUSECTRL` write fell outside `{0x04000000, 0x04000003, 0x00000000}` or if any write targeted `0x21004..0x2103f` (`FUSEADDR`/`FUSEWDATA`/`FUSETIME_*`/`PRIV2INTFC`).
2. **First documented Pascal `NVENC1` (`OPT_NVENC_DISABLE`) unlock — requires Two-Pass `XVE SW_RESET`:**
   - At stock (`OPT_NVENC_DISABLE=0x2`), `NVENC0 (0x1c8000)` is live (`HWCFG=0x20408040`, `PTOP[21..23]=0x001c80cd`), while `NVENC1 (0x1cc000)` reads `0xbadf1301` (`FECS_PRI_FLOORSWEEP`) and `PTOP[24..26]` is zeroed.
   - **Single-pass `zs-nvenc1` (`OPT_NVENC_DISABLE=0`, `STATUS_OPT_NVENC=0`):** `PTOP[24..26]` immediately populated (`0x9080a63e / 0x8000003b / 0x041cc08d`), **yet `NVENC1 (0x1cc000)` remained `0xbadf1301`**, causing `ffmpeg -loglevel debug` to stall silently after `supports NVENC` (zero `Xid`s; CUDA stayed healthy).
   - **Two-pass `XVE SW_RESET`:** Unloading `nvidia`, running a second Host `XVE SW_RESET` (directly observing `EN_SW=1`, `OPT_NVENC=0`, `STAT_NVENC=0`, and all 8 `ROW01` shadows persist across `SW_RESET`), and opening with **pure stock VBIOS DEVINIT** (`Binary: ""`, `0.759s`) cleared `0xbadf1301` and brought `NVENC1 (0x1cc000)` online (`HWCFG=0x20408040, CPUCTL=0x10, SCTL=0x3000, EXCI=0`).
3. **Cleared Row 0/1 `SW_OVERRIDE_FUSE` bit 5 also persists across `XVE SW_RESET` (2-ROM full-die chain):**
   - Pass 1 (`zs-nvenc1`, zero-sense + `OPT_NVENC=0`) → `XVE SW_RESET` (wakes `NVENC1`) → Pass 2 (`stage4-full`, `46/100 B` in Slot 1, **no** zero-sense: `EN_SW=1, OPT_GPC=0, OPT_TPC=0, OPT_PES=0, OPT_NVENC=0`) cleanly brought up all `20 SMs` (`4 GPCs`) and **both** `NVENC0` and `NVENC1` in `0.527s` with `0` GPCCS faults and all 8 `ROW01` shadows intact.

### Same-Card A/B Compute Verification (`500 × 65536` `sm_61` PTX `%smid` + `libm fmaf` + INT32)

| Configuration | SMs Verified | Blocks / Lanes Checked | Wrong Lanes | FP32 Median (Max) | Mid/End Load Clock, Temp, Power | Clock-Normalized FP32 (vs. Stock) | `memcpy` Control |
|---|---:|---:|---:|---:|---|---:|---:|
| **Stock (`14 SM`, 1 NVENC)** | `14/14` (`32k`/SM) | `448,000` / `57.34M` | `0` | `2269.0` (`2321.8`) GFLOPS | `1657–1683 MHz`, `51–55°C`, `50.3–52.4 W` | `1369.3 GFLOPS/GHz` (`1.000×`) | `201.81 GB/s` |
| **Stage Z2 (`15 SM`, 1 NVENC)** | `15/15` (`32k`/SM) | `480,000` / `61.44M` | `0` | `2392.8` (`2426.2`) GFLOPS | `1632 MHz`, `49–54°C`, `52.0–52.2 W` | `1466.2 GFLOPS/GHz` (**`+7.07%`**, ideal `+7.14%`) | `202.19 GB/s` |
| **Stage Z3 (`20 SM`, initial)** | `20/20` (`32k`/SM) | `640,000` / `81.92M` | `0` | **`2783.9`** (`2838.7`) GFLOPS | `1442–1417 MHz`, `50–55°C`, `47.0–48.3 W` | `1930.6–1964.6 GFLOPS/GHz` (**`+41.0%–+43.5%`**, ideal `+42.86%`) | `201.56 GB/s` |
| **Stage Z3 (`20 SM`, 6-pass soak)** | `20/20` (`192k`/SM) | `3,840,000` / `491.52M` | `0` | `2686.0–2783.7` (`3012.6`) GFLOPS | `1442→1392→1404 MHz`, up to **`70°C`**, `45.6–50.2 W` | `1929.6–1964.5 GFLOPS/GHz` (`+40.9%–+43.5%`) | `199.3–203.1 GB/s` |
| **Full-Die (`20 SM + 2 NVENC`)** | `20/20` (`32k`/SM) | `640,000` / `81.92M` | `0` | **`2782.1`** (`2786.9`) GFLOPS | `1417 MHz`, `54–59°C`, `47.0–49.1 W` | `1963.4 GFLOPS/GHz` (**`+43.4%`**) | `202.21 GB/s` |

*(Cumulative `20 SM` verified compute across Stage Z3 initial + 6-pass soak + 2 Full-Die passes: `5,760,000` blocks / `737,280,000` lanes, **`wrong=0`**, `0 Xid`s. Under `20 SM`, GPU Boost runs at lower voltage/frequency (`1392–1442 MHz` vs. `1657–1683 MHz`), delivering `+22.7%` higher raw FP32 throughput at ~`3–4 W` lower board power.)*

### Same-Card A/B Dual-NVENC Verification (`1920×1080 p4`, `ffmpeg` + Software Decode Check)

| Workload | Stock 1-NVENC (`OPT_NVENC=0x2`) | 2-NVENC (`zs-nvenc1` Two-Pass, `14 SM`) | Full-Die (`20 SM + 2 NVENC`) | Scaling vs. Stock |
|---|---:|---:|---:|---:|
| `h264_nvenc` 1× (180 f, null) | `153.1 fps` (`1.176 s`) | `133.0 fps` (`1.353 s`, cold P8) | `149.3 fps` (`1.206 s`) | ~`1×` (1 stream = 1 engine) |
| **`h264_nvenc` 2× (360 f, null)** | `247.1 fps` (`1.457 s`) | **`378.6 fps`** (`0.951 s`) | **`374.5 fps`** (`0.961 s`) | **`+51.6%` to `+53.2%`** |
| **`h264_nvenc` 3× (540 f, null)** | `240.9 fps` (`2.242 s`) | **`427.3 fps`** (`1.264 s`) | **`362.0 fps`** (`1.492 s`) | **`+50.3%` to `+77.4%`** |
| **`h264_nvenc` 4× (file + decode)** | `263.0 fps` (4s, `1,289,242 B` ×4) | **`400.6 fps`** (4s, `1,289,242 B` ×4, `0` dec err) | **`460.8 fps`** (5s, `1,556,652 B` ×4, `0` dec err) | **`+52.3%`** (matched 4s) |
| **`hevc_nvenc` 4× (file + decode)** | `336.7 fps` (4s, `1,210,740 B` ×4) | **`501.9 fps`** (4s, `1,210,740 B` ×4, `0` dec err) | **`575.9 fps`** (5s, `1,467,523 B` ×4, `0` dec err) | **`+49.1%`** (matched 4s) |

*(Every 2-NVENC stream produced exact stock-matching output byte sizes, decoded `100%` of frames with zero errors, transitioned both `NVENC0 (0x1c8100)` and `NVENC1 (0x1cc100)` `CPUCTL 0x10 → 0x20` with `EXCI=0`, and produced `0 Xid`s. 4× file encoding is partially bounded by 4 concurrent CPU `lavfi testsrc2` generators + disk writes.)*

### Phase 2: Volatile VDE/BIP3 & `EN_SW_OVERRIDE=1`-Only Control (PR #630)

1. **`EN_SW_OVERRIDE=1` alone is insufficient for direct `OPT_*` writes on this P4000 (`OPT_SUBREVISION=3`):**
   - Despite **100% bit-for-bit identical `OPT_SECURE_*` (127/127) and `*_PRIV_LEVEL_MASK` (6/6, including `OPT_PRIV_LEVEL_MASK=0xFF`)** compared to `gp104-1b81`, VDE `≥L3` execution setting `EN_SW_OVERRIDE=1` (`0x21040`), and a two-pass control proving `EN_SW_OVERRIDE=1` was **already latched across `XVE SW_RESET` before VDE started**, both `WR32 0x21414=0x0` (`OPT_NVENC_DISABLE`) and `WR32 0x21354=0x1f` (`OPT_TPC_DISABLE`) were silently ignored (`0x2` and `0x3f` unchanged; `STATUS_OPT_*` unchanged).
2. **GP104 256 KiB (`0x40000`) `/proc/driver/nvidia/registry` `vbios=` cap (`nvidia.ko` 580.196.11):**
   - Dell P4000's full PCIR/NPDE chain is `272,384 B` (`0x42800`), where `0x40000..0x427ff` is `0xFF` padding plus a 16-byte `BI` marker. Writing all `272,384 B` silently fell back to flash `NV_PROM`; writing the exact `0x40000` (256 KiB) prefix (`262,150 B` with `vbios=`) caused RM to load the override immediately.
   - Note: Image #5 (`0x39e00..0x42800`) contains mutable InfoROM BBX counters; immutable VBIOS Images #0..#4 (`0x00000..0x39e00`, SHA-256 `081786f6b7bd24ac8a3101f358e7f20677fb93fd84df9caf627802442592db66`) are invariant across boots.
3. **2018 GP104 VDE (`86.04.A7.00.0D`) oracle behavior & PMU DMEM `+0x20` offset shift:**
   - VDE checks the 48-byte trailer **before** executing BIP3: oracle runs fail in `0.075–0.078s` with `errno=5 (EIO)` (`RmInitAdapter failed! (0x31:0xffff:2780)`), `PTOP_SCRATCH1=0`, `EN_SW=0`, `PMU sctl=0x3000`, `dplm=0x77`.
   - Hardware-computed 16-byte digests appear immediately after `"BRSS"` (`0x04bc..0x04bf`), shifted **`+0x20`** compared to 2016 `gp104-1b81` (`86.04.50.40.4A`): `DMEM[0x04c0]` is an invariant BRSS header digest, `DMEM[0x04e0]` is computed `H0` (`S0`), and `DMEM[0x0500]` is computed `H1` (`S1`/`S2`). Writing `(S0=H0, S1=H1, S2=H1)` passed VDE cleanly across all Phase 2 and Phase 3 final runs (`0.523–0.537s`).
4. **Reset & Linux `udev` race observations (AMD root complex `0000:00:01.1`, `nvidia_drm modeset=1`):**
   - Host `XVE SW_RESET` (`cfg 0x718` bit 0, clearing and verifying `XP_PL_CYA_1` `0x8c300` bit 4) cleanly cleared `PTOP_SCRATCH1=0` / `ENUM_GPC=0` while preserving `EN_SW_OVERRIDE=1`, `OPT_*` shadow overrides, Row 0/1 restored shadows, and cleared Row 0/1 `SW_OVERRIDE_FUSE`.
   - Fundamental SBR (`cfg 0x700` bit 17 = `1`, parent root port `0000:00:01.1` bridge control `cfg 0x3e` bit 6: `0x0012 -> 0x0052 -> 0x0012`, restoring saved 4096 B PCI config/BARs) reliably cleared all overrides back to stock OTP fuses on every run.
   - Pausing the `udev` exec queue (`udevadm control --stop-exec-queue` / `--start-exec-queue`) and runtime-masking `nvidia-persistenced` / `nvidia-cdi-refresh` prevented `nvidia_drm modeset=1` from pre-initializing the GPU before `vbios=` injection.

### Phase 1: Cross-SKU Baseline Summary (vs. GTX 1070 `10de:1b81`)

1. **All `_CP` (wafer-probe) disable fuses are `0`:** Stock active `14/20 SM` (`3/4` GPCs: `GPC0` whole-disabled, `GPC1.TPC0` disabled; `OPT_GPC_DISABLE=0x1`, `OPT_TPC_DISABLE=0x3f`, `OPT_PES_DISABLE=0x7`, all `_CP=0`, all `_DEFECTIVE=0`).
2. **Cross-SKU `NVENC1` cut:** Stock `OPT_NVENC_DISABLE (0x21414)=0x2`, `STATUS_OPT_NVENC (0x21d68)=0x2`, `OPT_NVENC_DISABLE_CP=0x0`, `OPT_NVENC_THROTTLE=0x0`.
3. **Native Quadro GP104 reference values:** `OPT_OPENGL_EN=1`, `OPT_ECC_EN=1`, `PTOP_DEBUG_1=0x00010000` (bit 16 `OPENGL=1`), `OPT_PCIE_DEVIDA/B=0x1bb1/0x1bf1`, held-open `FECS_OVR_DP_SPEED=0x0`, full `2 MiB` L2 (`TSTG_INFO_1=0x00020080`).
4. **703-register fuse diff vs. `gp104-1b81`:** `664/703` identical; `39` differences split into branding/SKU (`5`), floorsweep/NVENC (`15`), and per-die manufacturing/calibration/FW rev/spares (`19`).

## Hardware & Software Configuration

| Field | Value |
|---|---|
| GPU | `NVIDIA Quadro P4000` (GP104GL) |
| PCI ID / SUBSYS | `10de:1bb1` rev `a1` / Dell `1028:11a3` (`PMC_BOOT_0=0x134000a1`) |
| BDF / Parent Root Port | `0000:10:00.0` / `0000:00:01.1` |
| CUDA Topology | Stock `14 SM` / Volatile unlocked **`20 SM`** (CC `6.1`), `L2 = 2,097,152 B` (2 MiB), `256-bit` GDDR5 (`8192 MiB`), `ECC = 0` (`N/A`) |
| Video Encoders | Stock `1 NVENC` (`NVENC0`) / Volatile unlocked **`2 NVENC`** (`NVENC0 + NVENC1`) |
| Link / Power | `PCIe Gen3 x16` active / `105.00 W` default & max |
| VBIOS | `86.04.A7.00.0D` (`GP104 PG410 SKU 501`, build `12/12/18`, `272,384 B` raw `NV_PROM`, 2-pass `stable=True`, immutable Images #0..#4 SHA-256 `081786f6b7bd24ac8a3101f358e7f20677fb93fd84df9caf627802442592db66`; binary not committed) |
| Platform / OS | AMD Ryzen 5 PRO 4650GE (Renoir iGPU) / MSI B350 TOMAHAWK (`MS-7A34`, BIOS `1.QG`) / Ubuntu 26.04.1 LTS (kernel `7.0.0-56-generic`, `CONFIG_IO_STRICT_DEVMEM` not set) |
| Driver / Secure Boot | NVIDIA proprietary `580.196.11` / Secure Boot `OFF` |

## Archived Files

| File | Description |
|---|---|
| [`fuse-dump-p4000-baseline.txt`](fuse-dump-p4000-baseline.txt) | Full 703-register GP104 `NV_FUSE` baseline matching `gp104-1b81` schema (`OPT_PRIV_SFK_0..3` and `OPT_PRIV_PDI_0..1` redacted without reading; 20 KEY poisons `0xbadf5108` and 5 SPEEDO/IDDQ poisons `0xbadf510c` retained as PLM proof) |
| [`p4000-baseline-ro.txt`](p4000-baseline-ro.txt) | Read-only PCI config (`4096 B` key dwords) and BAR0 baseline (`PMC`, `PTOP`, `PRI_ENUM`, `PMU`, `PGC6`, `TSTG_INFO_1`, `FECS`) |
| [`vbios-p4000-offline-structure.txt`](vbios-p4000-offline-structure.txt) | Offline structural metadata of `86.04.A7.00.0D` (PCIR/NPDE chain, BIT tokens, Falcon ucode descriptors, BIP3/DEVINIT offsets & trailer slot hashes; no ROM bytes or serials) |
| [`vde-volatile-runs-summary.txt`](vde-volatile-runs-summary.txt) | Phase 2 sanitized chronological readback log (`EN_SW_OVERRIDE=1`-only control, 256 KiB cap, `+0x20` DMEM shift, pre-latched control) |
| [`vde-zero-sense-runs-summary.txt`](vde-zero-sense-runs-summary.txt) | Phase 3 sanitized chronological readback & benchmark log (Row 0/1 zero-sense `14 → 15 → 20 SM`, 6-pass thermal soak, Two-Pass `XVE SW_RESET` `1 → 2 NVENC`, and combined `20 SM + 2 NVENC` verification) |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | SHA-256 checksums for the archived text files |

## Redaction, Compliance & AI-Assistance Disclosure

- **No proprietary binaries, raw signatures, or secrets:** No `.rom`/`.bin` VBIOS images, firmware blobs, raw PMU DMEM dumps, raw 16-byte trailer/MAC signature bytes, local keys, exploit/patching scripts, or board serial strings are committed. `OPT_PRIV_SFK_0..3` and `OPT_PRIV_PDI_0..1` remain `REDACTED`; all 20 `KEY` registers returned `0xbadf5108` poison under `KEY_PLM=0x88`. Usernames, hostnames, local paths, disk/partition IDs, and unrelated host services/containers are omitted.
- **AI-assistance disclosure (per [CONTRIBUTING.en.md](../../../CONTRIBUTING.en.md) / [README.en.md](../../../README.en.md)):** An AI coding assistant helped author and harden the local read-only and volatile test harnesses, write the unprivileged `sm_61` PTX `%smid` + `libm fmaf` lane verifier, and draft this documentation. Every hardware readback, oracle capture, two-pass `XVE SW_RESET`, CUDA soak, NVENC decode check, and Fundamental SBR restore was executed directly on the contributor's physical Quadro P4000 (`10de:1bb1`) and verified by the contributor; no logs or tests were fabricated.

## Related Docs

- [pascal-gp106-gp107-0102](../pascal-gp106-gp107-0102/README.md) · [gp104-1b81](../gp104-1b81/README.md) · [pascal-gp104-status.md](../../pascal-gp104-status.md) · [pascal-gp104-methods.md](../../pascal-gp104-methods.md) · [pascal-gp104-open-questions.md](../../pascal-gp104-open-questions.md) · [pascal-gp104-cold-values.md](../../pascal-gp104-cold-values.md) · [pascal-gp104-boot-chain.md](../../pascal-gp104-boot-chain.md) · [pascal-gp104-fuse-reference.md](../../pascal-gp104-fuse-reference.md) · [pascal-gp104-gpc2-defect.md](../../pascal-gp104-gpc2-defect.md)
