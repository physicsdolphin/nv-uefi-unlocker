# NVIDIA Quadro P4000 (`10de:1bb1`, GP104GL): Read-Only Fuse, BAR0 & Offline VBIOS/BIP3 Reference Dump

Captured 2027-01-01 on Ubuntu 26.04.1 LTS (kernel `7.0.0-56-generic`, NVIDIA proprietary driver `580.196.11`, Secure Boot OFF) via strictly read-only `O_RDONLY` / `PROT_READ` mmap of `/sys/bus/pci/devices/0000:10:00.0/resource0` and read-only PCI config reads while the driver remained bound.

**Scope & safety:** 100% read-only baseline capture and offline VBIOS structural inspection. Zero GPU/PCI/driver writes, zero resets, zero VDE overrides, zero unlock attempts, and no VBIOS/firmware binaries, keys, or board serial strings are included.

## Evidence Tiers

- **Observed (live readback):** PCI config (`4096 B`), BAR0 baseline registers, 703-register GP104 `NV_FUSE` table (`SFK`/`PDI` redacted without reading), CUDA device attributes, `nvidia-smi` telemetry, and 2-pass verified `NV_PROM` (`BAR0+0x300000`) readback (`stable=True`).
- **Derived (offline analysis of local ROM & diff vs `gp104-1b81`):** PCIR/NPDE image chain, BIT tokens, Falcon ucode table descriptors, BIP3/DEVINIT layout & padding map, 48-byte trailer distinctness check (`S0 != S1 != S2`), and 703-fuse comparison against [gp104-1b81](../gp104-1b81/README.md).
- **Untested / Not Performed:** No volatile VDE/BIP3 injection, no driver unload, no SW_RESET/SBR, no silicon health verification of disabled GPC0/TPCs/NVENC1.

## Why This Sample Is Notable (Cross-SKU GP104 Comparison vs. GTX 1070 `10de:1b81`)

1. **First Quadro P4000 (`10de:1bb1`, Dell OEM `1028:11a3`) GP104 sample in the repo** — provides a second GP104 SKU alongside [gp104-1b81](../gp104-1b81/README.md) (GTX 1070 `10de:1b81`).
2. **All `_CP` (wafer-probe) disable fuses are `0` (contrasting with `gp104-1b81`):**
   - Active topology: `14/20 SM` (`14/20 TPC`, `3/4` active GPCs: `GPC1` has 4 TPCs, `GPC2`/`GPC3` have 5 TPCs each; `GPC0` whole-disabled and `GPC1.TPC0` disabled).
   - `OPT_GPC_DISABLE=0x00000001`, `OPT_TPC_DISABLE=0x0000003f` (bits 0..5), `OPT_PES_DISABLE=0x00000007`.
   - `OPT_GPC_DISABLE_CP=0x0`, `OPT_TPC_DISABLE_CP=0x0`, `OPT_PES_DISABLE_CP=0x0`, `OPT_NVENC_DISABLE_CP=0x0`, and all `OPT_*_DEFECTIVE=0x0`.
   - By contrast, the repo's GTX 1070 `10de:1b81` (which hit a physical GPC2 GPCCS IMEM defect) had `OPT_GPC/TPC/PES_DISABLE_CP` all set (`0x4 / 0x7c00 / 0x1c0`).
   - **Caution:** Per [pascal-gp104-gpc2-defect.md](../../pascal-gp104-gpc2-defect.md), neither `DEFECTIVE=0` nor `_CP=0` proves silicon health without live bring-up.
3. **Cross-SKU `NVENC1` cut observed (`OPT_NVENC_DISABLE=0x2`):**
   - `OPT_NVENC_DISABLE (0x21414) = 0x00000002`, `STATUS_OPT_NVENC (0x21d68) = 0x00000002`, `OPT_NVENC_DISABLE_CP = 0x0`, `OPT_NVENC_THROTTLE = 0x0` (NVDEC and VP8/VP9 are enabled: `0x0`).
4. **Native Quadro GP104 reference values:**
   - `OPT_OPENGL_EN (0x21200) = 0x1`, `OPT_ECC_EN (0x21228) = 0x1`, `PTOP_DEBUG_1 (0x22400) = 0x00010000` (bit 16 `OPENGL=1`), `OPT_PCIE_DEVIDA/B = 0x1bb1 / 0x1bf1`.
   - Held-open `FECS_OVR_DP_SPEED (0x40965c) = 0x00000000` (vs `0x00000001` on `gp104-1b81`).
   - L2/FBP/ROP full GP104: `TSTG_INFO_1 (0x14058c) = 0x00020080` (`128 KiB × 2 slices × 8 LTC = 2 MiB`), `ENUM_FBP=4`, `STATUS_OPT_FBP=0x30`.
5. **703-register fuse diff vs `gp104-1b81`:** `664/703` rows bit-for-bit identical; `39` differences cleanly split into branding/SKU (`5`), floorsweep/NVENC (`15`), and per-die manufacturing/calibration/FW rev/spares (`19`).
6. **Offline VBIOS (`86.04.A7.00.0D`) BIP3/DEVINIT finding — 3 distinct 16-byte trailer slots:**
   - Same 6-image PCIR/NPDE layout (`272,384 B` / `266 KiB`, `0x42800`), same opaque entropy-`8.00` EFI GOP container, same `0x1fa00` `0xE0` expansion boundary (`adjust=0x10800`), and 1:1 structural match for the 20-byte BIP3 entry stub (`0x8689`), PRI-ring enumeration (`0x9188`), PGRAPH reset (`0x9067..0x908c`), and `PTOP_SCRATCH1` bit 1 write (`0xcd4f`).
   - **Key difference vs `gp104-1b81` (`86.04.50.40.4A`):** In the 48-byte DEVINIT integrity trailer (`0xd40e..0xd43e`, `3 × 16 B`), **all three 16-byte slots are distinct (`S0 != S1 != S2`)**, whereas `gp104-1b81` had `S1 == S2` (`H0, H1, H1`). Future Pascal oracle/final tooling should not assume `S2 == S1` across all GP104 VBIOS revisions.

## Hardware & Software Configuration

| Field | Value |
|---|---|
| GPU | `NVIDIA Quadro P4000` (GP104GL) |
| PCI ID / SUBSYS | `10de:1bb1` rev `a1` / Dell `1028:11a3` (`PMC_BOOT_0=0x134000a1`) |
| BDF | `0000:10:00.0` |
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
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | SHA-256 checksums for the archived text files |

## Redaction, Compliance & AI-Assistance Disclosure

- **No proprietary binaries or secrets:** No `.rom`/`.bin` VBIOS images, firmware blobs, keys, raw trailer signature bytes, or board serial strings are committed. `OPT_PRIV_SFK_0..3` (`0x21210/14/1c/38`) and `OPT_PRIV_PDI_0..1` (`0x21344/48`) were emitted as `REDACTED` without reading from BAR0; all 20 `KEY` registers returned `0xbadf5108` poison under `KEY_PLM=0x88`. Hostnames, local paths, and disk/partition identifiers are omitted.
- **AI-assistance disclosure (per [CONTRIBUTING.en.md](../../../CONTRIBUTING.en.md) / [README.en.md](../../../README.en.md)):** An AI coding assistant helped author the read-only Python capture/analysis scripts, run the offline VBIOS/fuse diff, and draft this documentation. All hardware register and `NV_PROM` readbacks were captured directly on the contributor's physical Quadro P4000 (`10de:1bb1`) and reviewed by the contributor; no logs or tests were fabricated.

## Related Docs

- [pascal-gp104-status.md](../../pascal-gp104-status.md) · [pascal-gp104-cold-values.md](../../pascal-gp104-cold-values.md) · [pascal-gp104-boot-chain.md](../../pascal-gp104-boot-chain.md) · [pascal-gp104-fuse-reference.md](../../pascal-gp104-fuse-reference.md) · [pascal-gp104-gpc2-defect.md](../../pascal-gp104-gpc2-defect.md) · [gp104-1b81](../gp104-1b81/README.md)
