# NVIDIA Quadro P4000 (`10de:1bb1`, GP104GL): Read-Only Fuse/VBIOS Baseline & Volatile VDE `EN_SW_OVERRIDE` / `OPT_*` Study

Captured 2027-01-01 on Ubuntu 26.04.1 LTS (kernel `7.0.0-56-generic`, NVIDIA proprietary driver `580.196.11`, Secure Boot OFF).

- **Phase 1 (PR #607):** 100% read-only `O_RDONLY` / `PROT_READ` baseline capture (`4096 B` PCI config, BAR0, 703-register `NV_FUSE` table, 2-pass `NV_PROM` offline structural analysis).
- **Phase 2 (this update):** Volatile Linux `/proc/driver/nvidia/registry` (`vbios=`) VDE/BIP3 `DEVINIT` experiments testing `EN_SW_OVERRIDE=1`, `OPT_NVENC_DISABLE`, `OPT_TPC_DISABLE`, Host `XVE SW_RESET`, and Fundamental SBR restore — **zero VBIOS EEPROM/flash writes, zero OTP/fuse writes, zero `XVE GPU_RESET` (`cfg 0x700` bit 0)**.

## Evidence Tiers

- **Observed (live readback):**
  - Phase 1: PCI config (`4096 B`), BAR0 baseline registers, 703-register GP104 `NV_FUSE` table (`SFK`/`PDI` redacted without reading), CUDA device attributes, `nvidia-smi` telemetry, stock `h264_nvenc` baseline, and 2-pass `NV_PROM` readback (`stable=True`).
  - Phase 2: Stage 0 stock control, Stage 1A (`272,384 B` silent `NV_PROM` fallback vs. `262,144 B` `0x40000` window `0.078s EIO` oracle), Stage 1B (`EN_SW_OVERRIDE=1` accepted in `0.525s`), Stage 2A/2B (`OPT_NVENC_DISABLE=0` stayed `0x2`), Stage 3A/3B (`OPT_TPC_DISABLE=0x1f` stayed `0x3f`), a two-pass control with `EN_SW_OVERRIDE=1` pre-latched across `XVE SW_RESET` (`OPT_TPC_DISABLE` still stayed `0x3f`), and verified Fundamental SBR stock restores (`EN_SW=0`, `Binary: ""`) after every run.
- **Derived (offline analysis of local ROM, `nvidia.ko` 580.196.11 VBIOS loader, & diff vs. `gp104-1b81`):** PCIR/NPDE image chain, BIT tokens, Falcon ucode table descriptors, BIP3/DEVINIT layout & `0x71` padding map, 48-byte trailer distinctness check (`S0 != S1 != S2`), GP104 `0x40000` (256 KiB) `vbios=` registry buffer cap, and 703-fuse comparison against [gp104-1b81](../gp104-1b81/README.md).
- **Scope / Hypothesis (Not Proven):** Direct VDE `OPT_*` shadow writes failed with `EN_SW_OVERRIDE=1` alone despite matching `gp104-1b81` across all 127 `OPT_SECURE_*` and 6 PLM registers (`OPT_PRIV_LEVEL_MASK=0xFF`). While consistent with an un-bypassed `SW_OVERRIDE_FUSE` gate (`dev_fuse.h:3229-3235`), the OTP fuse itself was **not read** and the Row 0/1 zero-sense (`FUSECTRL` `PD_CTRL` + `SENSE_CTRL`) path was **not attempted**, so this experiment does **not** prove `SW_OVERRIDE_FUSE` is blown or that `OPT_*` overrides are hard-blocked on this card.
- **Untested / Not Performed:** Direct OTP Row 0/1 read via `FUSECTRL`, Row 0/1 zero-sense re-sense via `FUSECTRL` (`0x021000..0x021fff` was excluded by the test runner/patcher allowlist; GP104/GP106 zero-sense evidence exists in #653), Stage 4 (`GPC0` full unlock, skipped because `EN_SW_OVERRIDE=1`-only `OPT_*` writes were ignored and Row 0/1 re-sense was not attempted), and silicon health testing of disabled `GPC0`/`GPC1.TPC0`/`NVENC1`.

## Key Findings

### Phase 2: Volatile VDE/BIP3 & `EN_SW_OVERRIDE=1`-Only Control (New)

1. **`EN_SW_OVERRIDE=1` alone is insufficient for direct `OPT_*` writes on this P4000 ([pascal-gp104-open-questions.md](../../pascal-gp104-open-questions.md)):**
   - Despite **100% bit-for-bit identical `OPT_SECURE_*` (127/127) and `*_PRIV_LEVEL_MASK` (6/6, including `OPT_PRIV_LEVEL_MASK=0xFF`)** compared to `gp104-1b81`, VDE `≥L3` execution setting `EN_SW_OVERRIDE=1` (`0x21040`), and a two-pass control proving `EN_SW_OVERRIDE=1` was **already latched across `XVE SW_RESET` before VDE started**, both `WR32 0x21414=0x0` (`OPT_NVENC_DISABLE`) and `WR32 0x21354=0x1f` (`OPT_TPC_DISABLE`) were silently ignored (`0x2` and `0x3f` unchanged; `STATUS_OPT_*` unchanged).
   - Stock P4000 DEVINIT never writes `FUSECTRL` or `OPT_*` disable registers.
   - **Measured scope:** On this Quadro P4000 (`OPT_SUBREVISION=3`, `OPT_CP_REV=0x102`, `OPT_FT_REV=0x120`, vs. `gp104-1b81` `OPT_SUBREVISION=1`, `CP_REV=0x80`, `FT_REV=0xa0`), direct VDE `OPT_*` writes are ignored with **`EN_SW_OVERRIDE=1` alone** — even when `EN_SW_OVERRIDE=1` is pre-latched across `XVE SW_RESET`. Because the runner/patcher allowlist blocked `0x021000..0x021fff`, neither direct OTP Row 0/1 reads nor the Row 0/1 zero-sense (`FUSECTRL` `PD_CTRL` + `SENSE_CTRL`) path were tested; this experiment therefore does **not** prove `SW_OVERRIDE_FUSE` is blown or that `OPT_*` overrides are hard-blocked (see GP104/GP106 zero-sense evidence in #653).
2. **GP104 256 KiB (`0x40000`) `/proc/driver/nvidia/registry` `vbios=` cap (`nvidia.ko` 580.196.11):**
   - Dell P4000's full PCIR/NPDE chain is `272,384 B` (`0x42800`), where `0x40000..0x427ff` is `0xFF` padding plus a 16-byte `BI` marker.
   - Writing all `272,384 B` to `vbios=` returned `Binary: "vbios"` on readback, **yet RM silently rejected the oversized buffer against GP104's `0x40000` max-ROM limit and fell back to flash `NV_PROM`** (`open` succeeded in `0.757s` with `EN_SW=0` even with a stock trailer on a patched body).
   - Writing the exact `0x40000` (256 KiB) prefix (`262,150 B` with `vbios=`) caused RM to load the override immediately.
3. **2018 GP104 VDE (`86.04.A7.00.0D`) oracle behavior & PMU DMEM `+0x20` offset shift:**
   - VDE checks the 48-byte trailer **before** executing BIP3: oracle runs fail in `0.075–0.078s` with `errno=5 (EIO)` (`RmInitAdapter failed! (0x31:0xffff:2780)`), `PTOP_SCRATCH1=0`, `EN_SW=0`, `PMU sctl=0x3000`, `dplm=0x77`.
   - Hardware-computed 16-byte digests appear immediately after `"BRSS"` (`0x04bc..0x04bf`), shifted **`+0x20`** compared to 2016 `gp104-1b81` (`86.04.50.40.4A`):
     - `DMEM[0x04c0]`: invariant VDE DMEM digest (constant across all 3 presets)
     - `DMEM[0x04e0]`: computed `H0` (`S0`)
     - `DMEM[0x0500]`: computed `H1` (with `0x04d0` and `0x04f0` zero-padded)
   - Although stock `86.04.A7.00.0D` has three distinct trailer slots (`S0 != S1 != S2`), populating `(S0=H0, S1=H1, S2=H1)` passed VDE cleanly across all three final runs (`0.523–0.527s` open, `EN_SW=1`).
4. **Reset & Linux `udev` race observations (AMD root complex `0000:00:01.1`, `nvidia_drm modeset=1`):**
   - Host `XVE SW_RESET` (`cfg 0x718` bit 0, explicitly clearing and verifying `XP_PL_CYA_1` `0x8c300` bit 4 afterward) cleanly cleared `PTOP_SCRATCH1=0` / `ENUM_GPC=0` while **preserving `EN_SW_OVERRIDE=1`**.
   - Fundamental SBR (`cfg 0x700` bit 17 = `1`, parent root port `0000:00:01.1` bridge control `cfg 0x3e` bit 6: `0x0012 -> 0x0052 -> 0x0012`, restoring saved 4096 B PCI config/BARs) reliably cleared `EN_SW_OVERRIDE` back to `0x0` on every run with zero host hangs or reboots.
   - On Ubuntu with `nvidia_drm modeset=1` + `71-nvidia.rules`, `udev` auto-loads `nvidia_drm` and initializes the GPU (`PTOP_SCRATCH1=2`) between `modprobe nvidia` and writing `/proc/driver/nvidia/registry`. Pausing the `udev` exec queue (`udevadm control --stop-exec-queue` / `--start-exec-queue`) and runtime-masking `nvidia-persistenced` / `nvidia-cdi-refresh` cleanly guarantees a cold `PTOP_SCRATCH1=0, ENUM_GPC=0` handoff before `vbios=` injection.

### Phase 2 Volatile Run Matrix

| Run | Preset / Early BIP3 (`0xcd5e`) | `vbios=` Size | Pre-Open `EN_SW` | Open Result | Post-Open Readback | SBR Restore |
|---|---|---:|---:|---|---|---|
| Stage 0 | Stock control (no patch) | 272,384 B | `0` | OK `0.736s` | `SCRATCH1=2, EN_SW=0, ENUM_GPC=3` | PASS (`EN_SW=0`) |
| Stage 1A (neg. ctrl) | `0x21040=1` (stock trailer) | 272,384 B | `0` | OK `0.757s` (silent `NV_PROM` fallback) | `SCRATCH1=2, EN_SW=0` (cap exceeded) | PASS (`EN_SW=0`) |
| Stage 1A (oracle) | `0x21040=1` (stock trailer) | 262,144 B | `0` | `EIO` `0.078s` (`0x31:0xffff:2780`) | `SCRATCH1=0, EN_SW=0`; `DMEM[0x04e0/0x0500]` captured | PASS (`EN_SW=0`) |
| Stage 1B (final) | `0x21040=1` (`S0=H0, S1=S2=H1`) | 262,144 B | `0` | OK `0.525s` | `SCRATCH1=2, EN_SW=1`, stock 14 SM | PASS (`EN_SW=0`) |
| Stage 2A / 2B | `0x21040=1; 0x21414=0` (`OPT_NVENC_DISABLE`) | 262,144 B | `0` | Oracle `0.078s EIO` / Final OK `0.523s` | `EN_SW=1`, **`OPT_NVENC_DISABLE=0x2` unchanged** | PASS (`EN_SW=0`) |
| Stage 3A / 3B | `0x21040=1; 0x21354=0x1f` (`OPT_TPC_DISABLE`) | 262,144 B | `0` | Oracle `0.075s EIO` / Final OK `0.525s` | `EN_SW=1`, **`OPT_TPC_DISABLE=0x3f` unchanged** | PASS (`EN_SW=0`) |
| **Two-Pass Control** | Stage 1B (`keep-active`) → `SW_RESET` → Stage 3B | 262,144 B | **`1` (pre-latched)** | Final OK `0.527s` | `EN_SW=1`, **`OPT_TPC_DISABLE=0x3f` still unchanged** | PASS (`EN_SW=0`) |

### Phase 1: Cross-SKU Baseline Summary (vs. GTX 1070 `10de:1b81`)

1. **All `_CP` (wafer-probe) disable fuses are `0`:** Active `14/20 SM` (`3/4` GPCs: `GPC0` whole-disabled, `GPC1.TPC0` disabled; `OPT_GPC_DISABLE=0x1`, `OPT_TPC_DISABLE=0x3f`, `OPT_PES_DISABLE=0x7`, all `_CP=0`, all `_DEFECTIVE=0`).
2. **Cross-SKU `NVENC1` cut:** `OPT_NVENC_DISABLE (0x21414)=0x2`, `STATUS_OPT_NVENC (0x21d68)=0x2`, `OPT_NVENC_DISABLE_CP=0x0`, `OPT_NVENC_THROTTLE=0x0`.
3. **Native Quadro GP104 reference values:** `OPT_OPENGL_EN=1`, `OPT_ECC_EN=1`, `PTOP_DEBUG_1=0x00010000` (bit 16 `OPENGL=1`), `OPT_PCIE_DEVIDA/B=0x1bb1/0x1bf1`, held-open `FECS_OVR_DP_SPEED=0x0`, full `2 MiB` L2 (`TSTG_INFO_1=0x00020080`).
4. **703-register fuse diff vs. `gp104-1b81`:** `664/703` identical; `39` differences split into branding/SKU (`5`), floorsweep/NVENC (`15`), and per-die manufacturing/calibration/FW rev/spares (`19`).

## Testing Methodology & Safety Discipline

To minimize hardware risk on a single production card without a spare, all Phase 2 tests followed a strict staged, fail-closed methodology aligned with [AGENTS.md](../../../AGENTS.md) §1 and [pascal-gp104-methods.md](../../pascal-gp104-methods.md):
- **Single-variable progression:** Stock control (Stage 0) → `EN_SW_OVERRIDE=1` only (Stage 1) → `NVENC1` only (Stage 2) → single TPC inside an already-active GPC (Stage 3) → pre-latched `EN_SW=1` two-pass control.
- **Hard-enforced write boundaries:** Offline BIP3 bytecode patching with strict register allowlisting, monotonic-clear bitmasks, cross-layer GPC/TPC/PES checks, and independent bytecode verification; live runner restricted to a minimal 8-register BAR0 allowlist (hard-blocking `0x021000..0x021fff` and `XVE GPU_RESET` `cfg 0x700` bit 0).
- **Readback-only verdicts & fail-closed restore:** Every run verified register readback rather than return codes and automatically returned the GPU to verified stock OTP fuses via Fundamental SBR (bounded 2-attempt check; halt on mismatch). Research scripts and local ROMs are intentionally omitted per repository policy.

## Hardware & Software Configuration

| Field | Value |
|---|---|
| GPU | `NVIDIA Quadro P4000` (GP104GL) |
| PCI ID / SUBSYS | `10de:1bb1` rev `a1` / Dell `1028:11a3` (`PMC_BOOT_0=0x134000a1`) |
| BDF / Parent Root Port | `0000:10:00.0` / `0000:00:01.1` |
| CUDA Topology | `14 SM` (CC `6.1`), `L2 = 2,097,152 B` (2 MiB), `256-bit` GDDR5 (`8192 MiB`), `ECC = 0` (`N/A`) |
| Link / Power | `PCIe Gen3 x16` active / `105.00 W` default & max |
| VBIOS | `86.04.A7.00.0D` (`GP104 PG410 SKU 501`, build `12/12/18`, `272,384 B` raw `NV_PROM`, 2-pass `stable=True`, SHA-256 `1bd64cc159e37badfbc38db3e887f773081fe4309b4cf17881237aad69bdfa06`; binary not committed) |
| Platform / OS | AMD Ryzen 5 PRO 4650GE (Renoir iGPU) / MSI B350 TOMAHAWK (`MS-7A34`, BIOS `1.QG`) / Ubuntu 26.04.1 LTS (kernel `7.0.0-56-generic`, `CONFIG_IO_STRICT_DEVMEM` not set) |
| Driver / Secure Boot | NVIDIA proprietary `580.196.11` / Secure Boot `OFF` |

## Archived Files

| File | Description |
|---|---|
| [`fuse-dump-p4000-baseline.txt`](fuse-dump-p4000-baseline.txt) | Full 703-register GP104 `NV_FUSE` baseline matching `gp104-1b81` schema (`OPT_PRIV_SFK_0..3` and `OPT_PRIV_PDI_0..1` redacted without reading; 20 KEY poisons `0xbadf5108` and 5 SPEEDO/IDDQ poisons `0xbadf510c` retained as PLM proof) |
| [`p4000-baseline-ro.txt`](p4000-baseline-ro.txt) | Read-only PCI config (`4096 B` key dwords) and BAR0 baseline (`PMC`, `PTOP`, `PRI_ENUM`, `PMU`, `PGC6`, `TSTG_INFO_1`, `FECS`) |
| [`vbios-p4000-offline-structure.txt`](vbios-p4000-offline-structure.txt) | Offline structural metadata of `86.04.A7.00.0D` (PCIR/NPDE chain, BIT tokens, Falcon ucode descriptors, BIP3/DEVINIT offsets & trailer slot hashes; no ROM bytes or serials) |
| [`vde-volatile-runs-summary.txt`](vde-volatile-runs-summary.txt) | Sanitized chronological readback log of all Phase 2 volatile VDE/BIP3, `SW_RESET`, `OPT_*`, pre-latched `EN_SW=1` control, and Fundamental SBR restore runs |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | SHA-256 checksums for the archived text files |

## Redaction, Compliance & AI-Assistance Disclosure

- **No proprietary binaries, raw signatures, or secrets:** No `.rom`/`.bin` VBIOS images, firmware blobs, raw PMU DMEM dumps, raw 16-byte trailer/MAC signature bytes, local keys, exploit/patching scripts, or board serial strings are committed. `OPT_PRIV_SFK_0..3` and `OPT_PRIV_PDI_0..1` remain `REDACTED`; all 20 `KEY` registers returned `0xbadf5108` poison under `KEY_PLM=0x88`. Usernames, hostnames, local paths, disk/partition IDs, and unrelated host services are omitted.
- **AI-assistance disclosure (per [CONTRIBUTING.en.md](../../../CONTRIBUTING.en.md) / [README.en.md](../../../README.en.md)):** An AI coding assistant helped author and security-harden the local read-only and volatile test scripts, analyze the `nvidia.ko` 256 KiB VBIOS loader limit, and draft this documentation. Every hardware readback, oracle capture, two-pass control, and SBR restore was executed directly on the contributor's physical Quadro P4000 (`10de:1bb1`) and verified by the contributor; no logs or tests were fabricated.

## Related Docs

- [pascal-gp104-status.md](../../pascal-gp104-status.md) · [pascal-gp104-methods.md](../../pascal-gp104-methods.md) · [pascal-gp104-open-questions.md](../../pascal-gp104-open-questions.md) · [pascal-gp104-cold-values.md](../../pascal-gp104-cold-values.md) · [pascal-gp104-boot-chain.md](../../pascal-gp104-boot-chain.md) · [pascal-gp104-fuse-reference.md](../../pascal-gp104-fuse-reference.md) · [pascal-gp104-gpc2-defect.md](../../pascal-gp104-gpc2-defect.md) · [gp104-1b81](../gp104-1b81/README.md)
