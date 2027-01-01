# NVIDIA GeForce GTX 1080 Ti (`10de:1b06`, GP102): Read-Only ssdiag 0.9.15 Reference Dump

Captured 2027-01-02 on Windows 10 22H2 (build 19045.7417) with `ssdiag 0.9.15`
(read-only register probe; the signed `pmxdrv` transport was installed for the
probe and removed at the end — no register writes performed, no `--fuserows` /
raw PDI dump included).

## Why this sample is notable

- **First GP102 / GTX 1080 Ti full Pascal read-only scan in the repo**
  (`PMC_BOOT_0=0x132000a1`, die `0x132`).
- **Topology matches the retail GTX 1080 Ti:** GP102 full die is `6 GPC x 5
  TPC x 1 SM = 30 TPC / 30 SM`; `STATUS_OPT_TPC_GPC[0..5] = [0x1, 0x1, 0, 0,
  0, 0]` disables `GPC0.TPC0` and `GPC1.TPC0` — with `OPT_TPC_DISABLE=0x21`
  and `OPT_TPC_DEFECTIVE=0` — giving **28/30 TPC active = 28/30 SM = 3584
  CUDA cores**.
- **ROP/L2 cut also matches retail spec:** `STATUS_OPT_ROP_L2_FBP[5]=0x2`
  (one slice in FBP5 disabled), `ENUM_ROP=11` vs raw `PTOP_LTCS=12` → 11
  active ROP/L2 slices = 88 ROPs and 2816 KiB L2 (11 × 128 KiB × 2 from
  `TSTG_INFO_1=0x00020080`).
- **Pascal has no FEAT unlock track:** `FEAT` registers read `0xbadf1100
  [UNDECODED]` (wrong-family block); `FECS_OVR_PLM=0x0000008f` is read-only
  all levels; no SS0/SS1/FLR/OVR path. `PMC_ENABLE=0x5c6cf1e1` (PGRAPH=1),
  `PTOP_SCRATCH1=0x2` (DEVINIT_COMPLETED=1), and all six GPCCS apertures
  respond (`CPUCTL=0x60`, `RSTAT0=0x20002000`).
- **No ReBAR capability:** endpoint has no PCIe `0x15` capability; the Z97
  root port (00:01.0) trains the card at `Gen1 x8` while the endpoint
  advertises `Gen3 x16`. `FB_SIZE_MIB` is a Turing+ register and reads
  `0xbadf1100` here (expected on Pascal).

## Captured topology / fuse snapshot

| Field | Value |
|---|---|
| GPU / PCI ID | `NVIDIA GeForce GTX 1080 Ti` / `10de:1b06` (`SUBSYS 120F10DE`, BDF `01:00.0`, REV A1) |
| VBIOS / driver | `86.02.39.00.01` / `32.0.15.7283 (572.83)` — `EnableGpuFirmware` unset (legacy mode; Pascal has no GSP) |
| Host | i7-4790K, Gigabyte Z97X-Gaming 5 (BIOS F6, 04/21/2015), 32 GiB RAM, Windows 10 22H2 19045.7417 |
| `PMC_BOOT_0` | `0x132000a1` → GP102 |
| PTOP | `GPCS=6`, `TPC/GPC=5`, `FBPS=6`, `LTC/FBP=2`, `LTCS=12` (raw); `ENUM_SYS/FBP/GPC/ROP = 1/6/6/11` |
| Topology OPT | `OPT_GPC_DISABLE=0`, `OPT_GPC_DEFECTIVE=0`, `OPT_TPC_DISABLE=0x21`, `OPT_TPC_DISABLE_CP=0`, `OPT_TPC_DEFECTIVE=0` |
| Topology STATUS | `STATUS_OPT_GPC=0`, `STATUS_OPT_TPC_GPC=[1,1,0,0,0,0]`, `STATUS_OPT_PES_GPC`/`ZCULL_GPC` all 0 |
| TPC matrix (28/30) | `GPC0 [OFF][ON][ON][ON][ON]`, `GPC1 [OFF][ON][ON][ON][ON]`, `GPC2..5` all 5 ON |
| ROP/L2 | `STATUS_OPT_ROP_L2_FBP=[0,0,0,0,0,2]` → 11 active slices |
| GPCCS | GPC0/1 `FS_GPC=0x00040004`, GPC2..5 `FS_GPC=0x00040005`; all `CPUCTL=0x60`, `IRQSTAT=0`, `RSTAT0=0x20002000`, `EXCI=0` |
| `PASCAL FUSE SUMMARY` | `entries=704 read=703 write_only=1 redacted=6 nonzero=178 zero=493 poison_key=20 poison_speedo_iddq=5 badf_other=1` |

### TPC matrix output (added after this capture)

The raw log was captured with `ssdiag 0.9.15` before the Pascal core TPC matrix
was added. Its old `PASCAL ENUM` line multiplies `ENUM_GPC=6 x PTOP TPC/GPC=5
-> active 30 TPC / 30 SM`, which ignores the two per-TPC STATUS cuts. The
matrix output added in 0.9.16 (both `ssdiag` and `tools/diag-unlock.py`) reports
the status-aware count:

```text
--- Pascal core TPC matrix (STATUS_OPT_TPC_GPC readback; read-only) ---
        TPC0  TPC1  TPC2  TPC3  TPC4   active
  GPC0  [OFF] [ ON] [ ON] [ ON] [ ON]   4 TPC / 4 SM
  GPC1  [OFF] [ ON] [ ON] [ ON] [ ON]   4 TPC / 4 SM
  GPC2  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  GPC3  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  GPC4  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  GPC5  [ ON] [ ON] [ ON] [ ON] [ ON]   5 TPC / 5 SM
  total: 28/30 TPC active = 28/30 SM (GP102: 6 GPC x 5 TPC x 1 SM; 1 TPC = 1 SM)
  cuts: 2 fuse/OFF (yellow), 0 protected defect DEF
```

`PASCAL ENUM` is updated to show `grid 30 TPC / 30 SM, STATUS cuts -> active
28 TPC / 28 SM` when the two disagree. `OPT_TPC_DISABLE_CP=0` is the CP-side
mirror and is not a defect flag; `OPT_TPC_DEFECTIVE=0` is not a hardware-health
proof (GP104 G2 GPCCS IMEM counterexample).

## Files & Redactions

All files are normalized UTF-8 (no BOM, LF line endings):

| File | Lines | Bytes | SHA-256 |
|---|---:|---:|---|
| [`gp102-1b06-ssdiag-0.9.15-redacted.txt`](gp102-1b06-ssdiag-0.9.15-redacted.txt) | 882 | 75197 | `4f17835f1ae745b9bdcf72a1e30bddbe243812bff49e14bcd466455f6e21ed3b` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 1 | — | — |

Redactions applied:
- Removed the PowerShell prompt line (`PS C:\Users\...\Desktop> .\ssdiag.exe`).
- Removed all `DISK:` (11) and `PART:` (13) inventory lines (disk GUIDs, models, volume labels).
- Replaced RAM DIMM part numbers with `([REDACTED])`.
- No `--fuserows` / raw PDI dump is included; `0x2100c FUSEWDATA` was never read and SFK/PDI values were already `<redacted>` by the tool.
