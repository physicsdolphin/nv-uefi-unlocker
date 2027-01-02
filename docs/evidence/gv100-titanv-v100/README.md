# First Volta (GV100) 4-Card Cross-SKU Read-Only Reference Dumps: 2× TITAN V (`10de:1d81`) & 2× Tesla V100-SXM2-16GB (`10de:1db1`)

Captured 2027-01-02 using strictly read-only probes across two hosts:
- **2× NVIDIA TITAN V (`10de:1d81`, 12 GiB HBM2):** Windows Server 2025 Datacenter Evaluation (build `26100`), Xeon E5-2697 v2, NVIDIA driver `582.66` / CUDA `13.0`, via `ssdiag 0.9.16 --raw-io --read-offset ...` (read-only; zero writes, zero `--fuserows`).
- **2× NVIDIA Tesla V100-SXM2-16GB (`10de:1db1`, 16 GiB HBM2):** Ubuntu 26.04.1 LTS (kernel `7.0.0-56-generic`), Xeon E5-2670 v3 (PowerEdge R630), NVIDIA driver `580.196.11` / CUDA `13.0` (GSP inactive, Secure Boot OFF), via `O_RDONLY` / `PROT_READ` mmap of `/sys/bus/pci/devices/.../resource0` and `tools/diag-unlock.py`.

**Scope & safety:** 100% read-only baseline capture. Zero GPU/PCI/driver writes, zero resets, zero unlocks, zero VBIOS/firmware binaries, and no `--fuserows` / PDI / SFK fuse offsets read or included.

## Why These Samples Are Notable

1. **First Volta (`GV100`, `PMC_BOOT_0=0x140000a1`, die `0x140`) entries in the repository** — filling the generation gap between Pascal (`gp104-1bb1-p4000`, `gp102-1b06-ssdiag-0102`) and Turing (`tu10x`).
2. **Exact 4-card cross-SKU die geometry & floorsweeping comparison (`40/42 TPC = 80/84 SM` on all 4 cards):**
   - Full GV100 die from `PTOP` (`0x022430`/`0x022434`): `6 GPC × 7 TPC × 2 SM = 42 TPC / 84 SM`.
   - **Every card disables 2 TPCs**, cross-checked directly against `GR_GPC_WINDOW` (`0x00502608 + 0x8000*g`), and **different TPC positions** appear across the 4 cards:
     - **TITAN V #0 (`02:00.0`):** `GPC0.TPC0` (`0x021c38=0x01`) & `GPC3.TPC6` (`0x021c44=0x40`) → `[6,7,7,6,7,7]`
     - **TITAN V #1 (`06:00.0`):** `GPC3.TPC0` (`0x021c44=0x01`) & `GPC5.TPC0` (`0x021c4c=0x01`) → `[7,7,7,6,7,6]`
     - **V100-SXM2 #0 (`04:00.0`):** `GPC3.TPC1` (`0x021c44=0x02`) & `GPC5.TPC6` (`0x021c4c=0x40`) → `[7,7,7,6,7,6]`
     - **V100-SXM2 #1 (`05:00.0`):** `GPC3.TPC0` (`0x021c44=0x01`) & `GPC5.TPC0` (`0x021c4c=0x01`) → `[7,7,7,6,7,6]`
   - Raw `OPT_*_DEFECTIVE` reads `0x0` at probed offsets on all 4 cards (not a hardware-health proof — see the GP104 counterexample in `diag-unlock.py`).
3. **Clean HBM2 / FBP / ROP-L2 split between 12 GiB TITAN V (`6/8 FBP`) and 16 GiB V100-SXM2 (`8/8 FBP`):**
   - **Both TITAN V cards:** `GR_TOPO_409604 = 0x0c060006` (6 GPC, 6 ROP, 12 FBIO), `RING_ENUM_FBP = 6`, `RING_ENUM_LTC = 12`, `LMR (0x100ce0) = 0x00000308`, `FBHUB (0x100b18) = 0x002effff` (`12288 MiB`).
     - **TITAN V #0 (`02:00.0`):** disables **`FBP4` (`0x21d80=0x3`) + `FBP5` (`0x21d84=0x3`)**.
     - **TITAN V #1 (`06:00.0`):** disables **`FBP6` (`0x21d88=0x3`) + `FBP7` (`0x21d8c=0x3`)**.
   - **Both V100-SXM2-16GB cards:** `GR_TOPO_409604 = 0x10080006` (6 GPC, 8 ROP, 16 FBIO), `RING_ENUM_FBP = 8`, `RING_ENUM_LTC = 16`, `0x21d70..0x21d8c = 0x0`, `LMR (0x100ce0) = 0x00000209`, `FBHUB (0x100b18) = 0x003effff` (`16384 MiB`), all `16 × 4 = 64` L2 slices active (`0x00000044`).
4. **Register-map position between Pascal and Turing (no FEAT unlock track):**
   - All GA10x/Ada offsets (`0x820040`, `0x8200f0`, `0x8200f4`, `0x821058`, `0x823804..0x823820`) return `0xbadf1100 [UNDECODED]` on V100-SXM2 (same as Pascal).
   - Legacy `0x409650` and `0x409670` read `0x0000008f` (read-only across all privilege levels) on **all 4 cards**; `0x409668`/`0x40966c` return `0xbadf5040 [PRIV_VIOLATION]` on **all 4 cards**.
   - **`0x409664` takes 4 distinct raw values across the 4 GV100 cards:**
     - TITAN V #0: **`0x00000011`**
     - TITAN V #1: **`0x00000100`**
     - V100-SXM2 #0: **`0x00000111`**
     - V100-SXM2 #1: **`0x00000110`**
     - Recorded strictly as raw observed values without claiming Turing `SS0` semantics.
   - `RING_PRIV_LEVEL_MASK (0x1200a4) = 0x000000cf` on all 4 cards.
5. **No ReBAR capability:** V100-SXM2 cards have no PCIe `0x15` cap; TITAN V cards report static `256 MiB` BAR1 (`nvidia-smi -q`).

## Side-by-Side 4-Card Summary

| Field | TITAN V #0 (`02:00.0`) | TITAN V #1 (`06:00.0`) | V100-SXM2 #0 (`04:00.0`) | V100-SXM2 #1 (`05:00.0`) |
|---|---|---|---|---|
| `PCI ID` / `SUBSYS` | `10de:1d81` / `10de:1218` | `10de:1d81` / `10de:1218` | `10de:1db1` / `10de:1212` | `10de:1db1` / `10de:1212` |
| Board / GPU Part | `900-1G500-2500-000` / `1D81-400-A1` | `900-1G500-2500-000` / `1D81-400-A1` | `900-2G503-0000-000` / `1DB1-895-A1` | `900-2G503-0000-000` / `1DB1-895-A1` |
| VBIOS / Driver | `88.00.36.00.01` / `582.66` | `88.00.5a.00.01` / `582.66` | `88.00.4F.00.09` / `580.196.11` | `88.00.4F.00.09` / `580.196.11` |
| `PMC_BOOT_0` / `_42` | `0x140000a1` / `0x140a1000` | `0x140000a1` / `0x140a1000` | `0x140000a1` / `0x140a1000` | `0x140000a1` / `0x140a1000` |
| `GR_TOPO_409604` | `0x0c060006` | `0x0c060006` | `0x10080006` | `0x10080006` |
| Active GPC / TPC (`SM`) | `6/6` / `40/42` (**80 SM**) | `6/6` / `40/42` (**80 SM**) | `6/6` / `40/42` (**80 SM**) | `6/6` / `40/42` (**80 SM**) |
| `GR_GPC_WINDOW` TPCs | `[6,7,7,6,7,7]` | `[7,7,7,6,7,6]` | `[7,7,7,6,7,6]` | `[7,7,7,6,7,6]` |
| Disabled TPCs | `GPC0.TPC0`, `GPC3.TPC6` | `GPC3.TPC0`, `GPC5.TPC0` | `GPC3.TPC1`, `GPC5.TPC6` | `GPC3.TPC0`, `GPC5.TPC0` |
| `RING_ENUM` GPC/FBP/LTC | `6` / `6` / `12` | `6` / `6` / `12` | `6` / `8` / `16` | `6` / `8` / `16` |
| Disabled FBP (`0x21d70..8c`) | `FBP4`, `FBP5` (`0x3`) | `FBP6`, `FBP7` (`0x3`) | None (`0x0` × 8) | None (`0x0` × 8) |
| `LMR (0x100ce0)` / VRAM | `0x00000308` / `12 GiB` | `0x00000308` / `12 GiB` | `0x00000209` / `16 GiB` | `0x00000209` / `16 GiB` |
| `0x409650` / `0x409670` | `0x8f` / `0x8f` | `0x8f` / `0x8f` | `0x8f` / `0x8f` | `0x8f` / `0x8f` |
| `0x409664` (raw) | `0x00000011` | `0x00000100` | `0x00000111` | `0x00000110` |
| `0x0214b4` / `0x0214b8` | `0x41` / `0x40` | `0x41` / `0x60` | `0x1a0` / `0x141` | `0x180` / `0x140` |
| `0x021c30` / `0x021d44` | `0x31` / `0x2d` | `0x36` / `0x32` | `0x33` / `0x32` | `0x32` / `0x2e` |
| PCIe Link (Cap / Sta) | `Gen3 x16` / `Gen3 x8` | `Gen3 x16` / `Gen3 x8` | `Gen3 x16` / `Gen3 x8` | `Gen3 x16` / `Gen3 x8` |

## Note on Overlapping Probe Labels & Raw Ordering

- In `gv100-1d81-titanv-ro-probe-ssdiag-0.9.16-redacted.txt`, `ssdiag --raw-io` enumerates `06:00.0` (TITAN V #1) **before** `02:00.0` (TITAN V #0); the table above aligns each entry by BDF (`02:00.0` = #0, `06:00.0` = #1).
- In `gv100-1db1-v100-ro-probe-redacted.txt`, Pascal-offset labels `OPT_FBP_DISABLE`/`STATUS_OPT_FBP` (`0x02143c`/`0x021c3c`) overlap with `GPC[1]` TPC masks (`0x021438 + 4*g`, `0x021c38 + 4*g`). Per-GPC TPC counts above are cross-checked directly against `GR_GPC_WINDOW` (`0x00502608 + 0x8000*g`), which is independent of fuse label aliases.

## Files & Redactions

All files are normalized UTF-8 (no BOM, LF line endings):

| File | Lines | Bytes | SHA-256 |
|---|---:|---:|---|
| [`gv100-1d81-titanv-ro-probe-ssdiag-0.9.16-redacted.txt`](gv100-1d81-titanv-ro-probe-ssdiag-0.9.16-redacted.txt) | 169 | 5234 | `dad3f75b7b9128f9c68644e65be1aba5fe97f585a3c987b51c0ee80d0fd1a7e2` |
| [`gv100-1d81-titanv-nvidia-smi-q-redacted.txt`](gv100-1d81-titanv-nvidia-smi-q-redacted.txt) | 558 | 30739 | `a97f7276c313da81a03d2186be108d5db1ced5f65849cf27258ed6830497104b` |
| [`gv100-1db1-v100-diag-redacted.txt`](gv100-1db1-v100-diag-redacted.txt) | 152 | 12483 | `74d66e74f55169be8df60f7030c4ce4c27232b20615c1791a5069d79e27268f2` |
| [`gv100-1db1-v100-ro-probe-redacted.txt`](gv100-1db1-v100-ro-probe-redacted.txt) | 386 | 25056 | `7ffabb18361ef0d96cf0346bf681e5ed472b433d5c1c24aab250bcec2809b966` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 4 | — | — |

Notes on provenance & redactions:
- `gv100-1db1-v100-diag-redacted.txt` is a single combined dump covering **both** V100-SXM2 GPUs (`0000:04:00.0` and `0000:05:00.0`), deduped from the two byte-identical files produced by the pre-#655 `diag-unlock.py --bdf` fan-out bug.
- TITAN V host metadata (`Windows Server 2025 Datacenter Evaluation`, build `26100`, `Xeon E5-2697 v2`) was observed directly on the contributor's host and is not embedded inside the raw `ssdiag --raw-io` register file.
- Removed `DISK:` / `PART:` inventory lines and GUIDs from `diag-unlock.py` outputs.
- Redacted RAM slot vendor/part codes (`[REDACTED]`).
- Redacted `GPU UUID`, `GPU PDI`, `Serial Number` (`[REDACTED]`), and local Windows process paths (`[REDACTED-PATH]`) in `nvidia-smi -q` outputs.
- Zero PDI/SFK fuse offsets read; zero `--fuserows` dump included; zero IPs, hostnames, or credentials included.
