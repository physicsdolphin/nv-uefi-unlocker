# Dual GA100 Read-Only Reference Dumps: `10de:20b4` (48 GiB, 124 SM) & `10de:20bb` (32 GiB DRIVE-PG199-PROD)

Captured 2027-01-02 on Windows 11 (driver `581.80`) using `ssdiag 0.8.24 --select <id> --fuse-window` (read-only; no writes performed, no `--fuserows` / raw PDI dump).

## Why these samples are useful

1. **First `10de:20b4` (48 GiB GA100) sample in the repo**: `62/64` active TPCs (`124` SMs) and `24` active LTCs (`GR_TOPO=0x180c0008`), with only `GPC1.TPC0` and `GPC3.TPC0` disabled and zero defect bits.
2. **Windows + different-VBIOS counterpart to #513 (`10de:20bb`)**: #513 logged `10de:20bb` (`NVIDIA DRIVE-PG199-PROD`) on Ubuntu 26.04 with VBIOS `92.00.A0.00.01`; this card runs Windows 11 (`581.80`) with VBIOS `92.00.55.00.04`.
3. **Cross-die GA100 vs GA102 control points** (for #169 / GA10x resense discussions):
   - Both GA100 cards show **`EN_SW_OVERRIDE (0x820040) = 0x00000000`** (whereas retail GA102 reads `1`).
   - Both GA100 cards still show **`SECURE_FUSE_RESENSE_DIS (0x821058) = 0x00000001`** and **`FUSEWDATA_PLM (0x8200f4) = 0xffffff8f`**, while `FUSECTRL_PLM` / `FUSEOPT_PLM` read `0xffffffff`.
   - `READOUT_1 (0x823818) = 0x00000000 [full speed]` on both, yet `SS0`/`SS1` differ markedly (`20b4`: `0x03020004` / `0x4`; `20bb`: `0x50063031` / `0x2`).
4. **Minor `ssdiag 0.8.24` display bug noted**: both `10de:20b4` (48 GiB) and `10de:20bb` (32 GiB) are printed as `GPU 1: NVIDIA A100-PCIE-40GB` in the `ssdiag 0.8.24` inventory header.

## Side-by-Side Summary

| Field | GPU 0 (`10de:20b4`) | GPU 1 (`10de:20bb`) |
|---|---|---|
| `nvidia-smi` Name | `NVIDIA Graphics Device` | `NVIDIA DRIVE-PG199-PROD` |
| `SUBSYS` / VRAM | `10de:1480` / **48 GiB** | `10de:14a1` / **32 GiB** |
| Driver / VBIOS | `581.80` / `92.00.19.00.07` | `581.80` / `92.00.55.00.04` |
| `PMC_BOOT_0` | `0x170000a1` (GA100 A1) | `0x170000a1` (GA100 A1) |
| `PTOP` Topology | `8 GPC × 8 TPC`, `FBP=12`, `FBPA=24` | `8 GPC × 8 TPC`, `FBP=12`, `FBPA=24` |
| Active GPC / TPC | **8/8 GPC, 62/64 TPC (124 SM)** | **6/8 GPC, 48/64 TPC (96 SM)** |
| Disabled TPCs | `GPC1.TPC0`, `GPC3.TPC0` (2, no DEF) | `GPC1` + `GPC5` whole-GPC (16, no DEF) |
| `OPT_GPC_DISABLE` / `DEFECTIVE` | `0x00000000` / `0x00000000` | `0x00000022` / `0x00000000` |
| `LTCNT` / `GR_TOPO_409604` | `24` / `0x180c0008` | `16` / `0x10080006` |
| `SS0` / `SS1` | `0x03020004` / `0x00000004` | `0x50063031` / `0x00000002` |
| `READOUT_1 (0x823818)` | `0x00000000 [full speed]` | `0x00000000 [full speed]` |
| `EN_SW_OVERRIDE (0x820040)` | `0x00000000` | `0x00000000` |
| `SECURE_FUSE_RESENSE_DIS (0x821058)` | `0x00000001` | `0x00000001` |
| `FUSEWDATA_PLM` / `CTRL` / `OPT` | `0xffffff8f` / `0xffffffff` / `0xffffffff` | `0xffffff8f` / `0xffffffff` / `0xffffffff` |
| `--fuse-window` summary | `5512/6144 nonzero; priv=5133 undecoded=0 floorswept=0 other=10` | `5538/6144 nonzero; priv=5133 undecoded=0 floorswept=0 other=10` |

## Files & Redactions

All files are normalized UTF-8 (no BOM, LF line endings):

| File | Lines | Bytes | SHA-256 |
|---|---:|---:|---|
| [`ga100-20b4-ssdiag-0.8.24-fuse-window-redacted.txt`](ga100-20b4-ssdiag-0.8.24-fuse-window-redacted.txt) | 1440 | 115399 | `6366cb2858d1e36eb021e24ca53d9e3f02e75301c985e510c223484d7dc74c93` |
| [`ga100-20bb-ssdiag-0.8.24-fuse-window-redacted.txt`](ga100-20bb-ssdiag-0.8.24-fuse-window-redacted.txt) | 1477 | 116919 | `6c6248d9f2590bc1f7a0d292e0e661cccf68b92e6bfeaceccff9d64d92e675ec` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 2 | — | — |

Redactions applied:
- Removed `DISK:` / `PART:` inventory lines.
- Redacted RAM DIMM part numbers (`([REDACTED])`).
- No `--fuserows` / raw PDI dump is included.
