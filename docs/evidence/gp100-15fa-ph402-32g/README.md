# First GP100 / 32 GiB HBM2 Read-Only Reference Dumps: Dual-Die `NVIDIA PH402 SKU 200` (`10de:15fa`, 64 GiB Total)

Captured 2027-01-02 on Linux Mint 22.3 (kernel `6.14.0-37-generic`, dual Intel Xeon E5-2680 v4, Inspur NF5568M4, Secure Boot OFF, kernel lockdown `none`, NVIDIA driver `580.126.09` / CUDA `13.0`, GSP inactive) using strictly read-only `O_RDONLY` / `PROT_READ` mmap of `/sys/bus/pci/devices/0000:0[56]:00.0/resource0` via `tools/diag-unlock.py` and a supplemental read-only BAR0 probe, alongside `lspci -vvv` and `nvidia-smi -q`.

> **Single-board dual-GPU topology:** Both `0000:05:00.0` and `0000:06:00.0` sit behind an onboard PLX PEX8747 PCIe Gen3 switch (`10b5:8747`: upstream `03:00.0` → downstream `04:08.0` / `04:10.0` → `05:00.0` / `06:00.0`), forming a **single dual-GP100 `PH402 SKU 200` board** totaling **64 GiB HBM2** (`2 × 32 GiB`), `2 × 140 W` TDP, `2 × 48 SM` (`6144 CUDA`), and a consecutive VBIOS `.05`/`.06` primary/secondary pair (with distinct `PGC6_SCI_STRAP` values `0xc0000007` vs `0xc0020f07`).

**Scope & safety:** 100% read-only baseline capture. Zero BAR0/PCI/driver writes, zero unlocks, zero resets, zero driver unloads, zero VBIOS/firmware binaries, and no `--fuserows` / raw PDI / SFK fuse reads. `0x2100c FUSEWDATA` is never read; all 6 `SFK`/`PDI` entries are emitted as `<redacted>`.

## Why These Samples Are Notable

1. **First GP100 (`PMC_BOOT_0=0x130000a1`, die `0x130`) and first 32 GiB HBM2 `PH402 SKU 200` (`10de:15fa`, `SUBSYS 10de:1186`, GPU part `15FA-885-A1`) reference dumps in the repository** — joining Pascal [gp102-1b06-ssdiag-0102](../gp102-1b06-ssdiag-0102/README.md) and [gp104-1bb1-p4000](../gp104-1bb1-p4000/README.md).
2. **Two consecutive VBIOS revisions (`86.00.3B.00.05` vs `.06`) with completely different floorsweeping strategies yielding the same `24/30 TPC = 48/60 SM` (`3072 CUDA`):**
   - Full GP100 die from `PTOP` (`0x022430`/`0x022434`): `6 GPC × 5 TPC × 2 SM = 30 TPC / 60 SM`.
   - **GPU 0 (`05:00.0`, VBIOS `86.00.3B.00.05`) — 6/6 active GPCs, scattered per-TPC cuts:**
     - `STATUS_OPT_GPC = 0x0`, `STATUS_OPT_TPC_GPC[0..5] = [0x18, 0x01, 0x01, 0x01, 0x00, 0x02]` → **`[3, 4, 4, 4, 5, 4]`** active TPCs (matches `GR_GPC_WINDOW`).
     - Disabled TPCs (6): `GPC0.TPC3/4`, `GPC1.TPC0`, `GPC2.TPC0`, `GPC3.TPC0`, `GPC5.TPC1`.
     - Wafer-probe `_CP` cuts: `OPT_GPC_DISABLE_CP = 0x0`, `OPT_TPC_DISABLE_CP = 0x04000018` (`GPC0.TPC3/4` + `GPC5.TPC1`), `OPT_PES_DISABLE_CP = 0x02` (`GPC0.PES1`).
   - **GPU 1 (`06:00.0`, VBIOS `86.00.3B.00.06`) — 5/6 active GPCs, whole-GPC cut:**
     - `STATUS_OPT_GPC = 0x04` (`GPC2` whole-disabled), `STATUS_OPT_TPC_GPC[0..5] = [0x01, 0x00, 0x1f, 0x00, 0x00, 0x00]` → **`[4, 5, 0, 5, 5, 5]`** active TPCs (`GR_GPC_WINDOW` dense slots `0..4` return `[4, 5, 5, 5, 5]`; slot `5` returns `0xbadf2025 [BADF_FLOORSWEPT]`).
     - Disabled TPCs (6): whole `GPC2` (5 TPCs) + `GPC0.TPC0`.
     - Wafer-probe `_CP` cuts: `OPT_GPC_DISABLE_CP = 0x04`, `OPT_TPC_DISABLE_CP = 0x00007c00` (all 5 TPCs of `GPC2`), `OPT_PES_DISABLE_CP = 0x30` (both PES of `GPC2`).
   - All `OPT_*_DEFECTIVE` registers read `0x0` on both cards (not a hardware-health proof — see [pascal-gp104-gpc2-defect.md](../../pascal-gp104-gpc2-defect.md)).
3. **Full 32 GiB HBM2 subsystem (`8/8 FBP`, `16 LTC`, zero ROP/L2 cuts) and static 32 GiB BAR1:**
   - `PTOP_SCAL_FBPS = 8`, `PTOP_LTC_PER_FBP = 2`, `PTOP_LTCS = 16`, `PTOP_FBPA_PER_FBP = 2`.
   - `RING_ENUM_FBP = 8`, `ENUM_ROP = 16` (`0x10`), `OPT_FBP_DISABLE = 0`, `OPT_FBIO_DISABLE = 0`, `STATUS_OPT_FBP = 0`, and all 8 `STATUS_OPT_ROP_L2_FBP[0..7]` (`0x021d70..0x021d8c`) read `0x0`.
   - `FBHUB (0x100b18) = 0x007effff`, `LMR (0x100ce0) = 0x0000020a` (`32768 MiB` HBM2; `TSTG_INFO_1 = 0x00020080` → `128 KiB × 2 slices`).
   - PCIe `Region 1` BAR1 is a static **`32G` 64-bit prefetchable aperture** (`nvidia-smi` reports `BAR1 Memory Usage Total: 32768 MiB`), with no PCIe `0x15` ReBAR capability.
4. **704-entry `NV_FUSE` catalog comparison (`674/704` identical, `30` differences):**
   - **Floorsweeping (14 regs):** `OPT_GPC_DISABLE{,_CP}`, `OPT_TPC_DISABLE{,_CP}`, `OPT_PES_DISABLE{,_CP}`, `STATUS_OPT_GPC`, `STATUS_OPT_TPC_GPC(0,1,2,3,5)`, `STATUS_OPT_PES_GPC(0,2)`.
   - **Manufacturing / calibration / thermals (16 regs):** `OPT_LOT_CODE_0`, `OPT_WAFER_ID`, `OPT_X_COORDINATE`, `OPT_Y_COORDINATE`, `OPT_TS_CALIBRATE`, `OPT_TMDS_VOLT_CTRL_CYA0` & `STATUS_`, `OPT_THERM_SHUTDOWN_LATCH`, and `OPT_ADC_CAL_{GPC0..5,SHARED,SRAM}_DELTA` (on GPU 1, `OPT_ADC_CAL_GPC2_DELTA = 0x007fffff` alongside the disabled `GPC2`).
   - Notable shared SKU fuses: `OPT_PCIE_DEVIDA = 0x15fa`, `OPT_PCIE_DEVIDB = 0x173a`, `OPT_DEVID_SW_OVERRIDE_DIS = 0x1`, `OPT_OPENGL_EN = 0x1`, `OPT_ECC_EN = 0x1` (though `nvidia-smi -q` reports `ECC Mode: N/A` and `FECS_OVR_ECC = 0x0`), `OPT_DP_SPEED_SELECT = 0x0`, `OPT_NVLINK_DISABLE = 0x0`.
   - Poison summary on both cards: `entries=704 read=703 write_only=1 redacted=6 nonzero=147 zero=453 poison_key=0 poison_speedo_iddq=21 badf_other=76` (`0xbadf510c` × 21, `0xbadf5040` × 76).
5. **No FEAT unlock track (Pascal GP100):**
   - GA10x/Ada offsets (`0x820040`, `0x823804`) return `0xbadf1100 [UNDECODED]`.
   - `FECS_OVR_PLM (0x409650) = 0x0000008f` (read L0/L1/L2, write none); `0x409664..0x409670` return `0xbadf5040 [PRIV_VIOLATION]`.
   - Observed card-to-card differences outside `NV_FUSE`: `FECS_OVR_QUADRO (0x409654)` reads `0x00001020` on GPU 0 vs `0x00000000` on GPU 1; `PGC6_SCI_STRAP (0x10ebb0)` reads `0xc0000007` on GPU 0 vs `0xc0020f07` on GPU 1.

## Side-by-Side 2-Card Summary

| Field | GPU 0 (`0000:05:00.0`) | GPU 1 (`0000:06:00.0`) |
|---|---|---|
| Product / Brand / Arch | `NVIDIA PH402 SKU 200` / `Tesla` / `Pascal` | `NVIDIA PH402 SKU 200` / `Tesla` / `Pascal` |
| `PCI ID` / `SUBSYS` / Part | `10de:15fa` / `10de:1186` / `15FA-885-A1` | `10de:15fa` / `10de:1186` / `15FA-885-A1` |
| VBIOS / Driver / CUDA | `86.00.3B.00.05` / `580.126.09` / `13.0` | `86.00.3B.00.06` / `580.126.09` / `13.0` |
| `PMC_BOOT_0` / `PMC_BOOT_42` | `0x130000a1` / `0x130a1000` | `0x130000a1` / `0x130a1000` |
| `GR_TOPO_409604` | `0x10080006` | `0x10080005` |
| Active GPC / TPC (`SM`) | `6/6` / `24/30` (**48 SM**) | `5/6` / `24/30` (**48 SM**) |
| `GR_GPC_WINDOW` TPCs | `[3, 4, 4, 4, 5, 4]` | `[4, 5, 5, 5, 5]` (slot 5 `0xbadf2025`) |
| `STATUS_OPT_GPC` | `0x00000000` | `0x00000004` (`GPC2` disabled) |
| `STATUS_OPT_TPC_GPC[0..5]` | `[0x18, 0x01, 0x01, 0x01, 0x00, 0x02]` | `[0x01, 0x00, 0x1f, 0x00, 0x00, 0x00]` |
| `OPT_GPC_DISABLE` / `_CP` | `0x0` / `0x0` | `0x4` / `0x4` |
| `OPT_TPC_DISABLE` / `_CP` | `0x04008438` / `0x04000018` | `0x00007c01` / `0x00007c00` |
| `OPT_PES_DISABLE` / `_CP` | `0x2` / `0x2` | `0x30` / `0x30` |
| `OPT_*_DEFECTIVE` (GPC/TPC/PES) | `0x0` / `0x0` / `0x0` | `0x0` / `0x0` / `0x0` |
| `RING_ENUM` SYS/FBP/GPC/ROP | `1` / `8` / `6` / `16` | `1` / `8` / `5` / `16` |
| `STATUS_OPT_ROP_L2_FBP[0..7]` | All `0x0` (8/8 FBPs active) | All `0x0` (8/8 FBPs active) |
| `FBHUB (0x100b18)` / `LMR (0x100ce0)` | `0x007effff` / `0x0000020a` | `0x007effff` / `0x0000020a` |
| VRAM / BAR1 (`nvidia-smi -q`) | `32768 MiB` / `32768 MiB` | `32768 MiB` / `32768 MiB` |
| Max Clocks (Gfx / SM / Mem) | `1050 / 1050 / 715 MHz` | `1050 / 1050 / 715 MHz` |
| Power Limit (Min / Default / Max) | `120 / 140 / 140 W` | `120 / 140 / 140 W` |
| `FECS_OVR_QUADRO (0x409654)` | `0x00001020` | `0x00000000` |
| `PGC6_SCI_STRAP (0x10ebb0)` | `0xc0000007` | `0xc0020f07` |
| PCIe Link (Cap / Active) | `Gen3 x16` / `Gen3 x16` (no ReBAR `0x15`) | `Gen3 x16` / `Gen3 x16` (no ReBAR `0x15`) |

## Notes on Tooling Output & Capture Provenance

- **Per-BDF extraction:** On this multi-GPU host, `tools/diag-unlock.py` emitted all four installed GPUs in sequence; the two archived diag files contain the shared sanitized inventory plus the exact `0000:05:00.0` and `0000:06:00.0` sections only (co-installed non-PH402 GPU sections omitted).
- **8-FBP readout:** `tools/diag-unlock.py`'s Pascal block prints `STATUS_OPT_ROP_L2_FBP[0..5]` (6 slots); `gp100-15fa-ph402-ro-supplement-redacted.txt` explicitly reads all 8 GP100 slots (`0x021d70..0x021d8c`) to confirm `0x0` across all 8 FBPs.
- **Label overlap in supplemental probe:** In the supplemental script, lines labeled `OPT_FBP_DISABLE_0x2143c` / `STATUS_OPT_FBP_0x21c3c` alias the `GPC1` TPC mask in the GP100 `NV_FUSE` table (`0x021c3c = STATUS_OPT_TPC_GPC(1)`). Canonical FBP status is `0x021d38 = 0x0` and `STATUS_OPT_ROP_L2_FBP[0..7] = 0x0`.
- **Note on `nvidia-smi` memory usage:** At capture time GPU 1 had active user compute processes (executable path redacted); all register probes remained strictly read-only with zero interruption.

## Files & Redactions

All files are normalized UTF-8 (no BOM, LF line endings):

| File | Lines | Bytes | SHA-256 |
|---|---:|---:|---|
| [`gp100-15fa-ph402-gpu0-diag-redacted.txt`](gp100-15fa-ph402-gpu0-diag-redacted.txt) | 898 | 75937 | `19c8e87f1a83594e9d00c4feb23bc09df6a88c2d03b47d588396a535b776e205` |
| [`gp100-15fa-ph402-gpu1-diag-redacted.txt`](gp100-15fa-ph402-gpu1-diag-redacted.txt) | 898 | 76085 | `742704abd71d28d3b9e79f1a04c4d0a8d63c2f2a78e3e07c3ca13b6bec67a54e` |
| [`gp100-15fa-ph402-ro-supplement-redacted.txt`](gp100-15fa-ph402-ro-supplement-redacted.txt) | 561 | 25878 | `1771039295d8e698092a6d1d73ec2f5978796d507cc2f0035b8f79fa0fab76e4` |
| [`gp100-15fa-ph402-nvidia-smi-q-redacted.txt`](gp100-15fa-ph402-nvidia-smi-q-redacted.txt) | 555 | 30105 | `7326401fa2418d3c5cb9bb10727ee7f4dff913ee5af3aa98105a7f1b9ed20aff` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 4 | — | — |

Redactions applied:
- Removed `DISK:` / `PART:` inventory lines and GUIDs; replaced RAM DIMM vendor/part strings with `([REDACTED])`.
- Omitted co-installed non-PH402 GPU sections from the diag files and summary row from the supplement.
- Redacted hostname (`[REDACTED-HOST]`), local user/process path (`[REDACTED-PATH]`), and `GPU UUID` fields (`[REDACTED]`).
- Zero PDI/SFK fuse offsets read; zero `--fuserows` dump, VBIOS binaries, IPs, or credentials included.
- **AI-assistance disclosure (per [CONTRIBUTING.en.md](../../../CONTRIBUTING.en.md)):** An AI coding assistant helped run the read-only capture/sanitization scripts, compute the 704-register card-to-card diff, and draft this README. All register and `nvidia-smi` readbacks were captured directly from physical `PH402 SKU 200` hardware and reviewed by the contributor; no logs were fabricated.

## Related Docs

- [gp102-1b06-ssdiag-0102](../gp102-1b06-ssdiag-0102/README.md) · [gp104-1bb1-p4000](../gp104-1bb1-p4000/README.md) · [pascal-gp104-gpc2-defect.md](../../pascal-gp104-gpc2-defect.md) · [pascal-gp104-fuse-reference.md](../../pascal-gp104-fuse-reference.md)
