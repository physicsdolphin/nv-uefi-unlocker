### Summary

First-try success with `main` (`a284f28`, `cargo efi-tx`) on an older **Haswell / B85 motherboard with NO Above 4G Decoding / NO ReBAR BIOS toggle and CSM present**, combining:
- **Stage C `acpi_widen = auto`** (`_CRS -> WCRS`, SSDT 469 B, window `[0x500000000, 0x604100000)`)
- **Stage B `rebar_realloc = auto`** (expanded root port `00:01.0`, moved `BAR1` -> `0x500000000`, `BAR3` -> `0x600000000`, reclaim tier not needed)
- **`rebar_route = auto`** -> selected `Config` (no SBR; `PciIo` extended config `UNSUPPORTED`, fell back to validated ECAM at `0xf8100000`) -> **4096 MiB BAR1 (`size_idx 12`)**
- **`gpc_unlock = all-off` + `tpc_unlock = all-off` + default `quadro`** (two-pass whole-GPC FLR, Pass 2 re-ignition, ReBAR pair re-applied post-FLR)

Windows `nvidia-smi -q -d MEMORY` confirms **BAR1 `256 MiB -> 4096 MiB`** with full unlock active.

### Hardware & Environment

| Component | Details |
|---|---|
| Motherboard | **JGINYUE B85M VH PLUS** (Intel B85 / Haswell root `8086:0c08`, BIOS `4.6.5` 2019-07-06, **A4G off / no ReBAR option**, CSM present) |
| CPU | Intel Xeon E3-1231 v3 (39-bit physical, 8 enabled threads, MTRR UC/WC OK) |
| GPU | NVIDIA GeForce GTX 1650 **TU106** (`10de:1f0a`, SUBSYS `145C10DE`, `PMC_BOOT_0=0x166000a1`) |
| OS / Driver | Windows 10 Home 22H2 (Build 19045), NVIDIA Driver `617.14` (`32.0.16.1714`) |
| Build | `main` commit `a284f28` (`cargo efi-tx`, release) |
| `BOOTX64.EFI` SHA-256 | `6E607FA2C13C5F7CCB7ABE366934D00EA1911818A1F7F73E4B7835839C9FAF27` |

### `tx.ini`

```ini
i_know_what_i_am_doing = 3
output = quiet
gpc_unlock = all-off
tpc_unlock = all-off
rebar = auto
rebar_route = auto
rebar_realloc = auto
acpi_widen = auto
preserve_log = true
```

### Key Log Milestones

- **Stage C `acpi_widen = auto`:**
  - `AUTO target 0000:01:00.0 usable FB 4096 MiB (LOCAL_MEMORY_RANGE) -> ReBAR rung 12/6 demand 0x100000000 (4096 MiB)`
  - `AUTO selected window [0x500000000, +0x104100000)` (`TOUUD raw=0x41f000001`, 65 samples `page_tables_identity_writable=Some(true)`, all 8 CPUs MTRR UC/WC)
  - `SSDT generated len=469 sha256 c022802eb1155469`, DSDT `_CRS -> WCRS` (`sha256 58962ca9a03f4c6f -> 08d188167171c7dc`), read-back verified
- **Stage B `rebar_realloc = auto`:**
  - `expanding parent pf [0xe0000000, 0xf1ffffff] -> [0x500000000, 0x601ffffff], moving BAR1 0xe0000000 -> 0x500000000, relocating sibling BAR3 0xf0000000 -> 0x600000000`
  - `witness BAR1[0]` at `0x500000000`: marker `0xa5c35a3c` readback & restore **`Pass`**
- **`rebar_route = auto` (Config via ECAM, no SBR):**
  - `PciIo extended config 0x100 unavailable - probing validated ECAM fallback` -> `transport = validated ECAM at 0xf8100000`
  - `cfg 0x610`: `0x00001001 -> 0x00001b01`, `cfg 0xbbc` mask `0x0001fc00`, `cfg 0xbc0`: `0x00000801 -> 0x00000c01` (`size_idx 12` = 4096 MiB)
  - `post-pair base marker verification PASS at 0x500000000`
- **Two-pass whole-GPC unlock + post-FLR ReBAR re-apply:**
  - `POST-FLR-TU10X: GPC-TPO VERIFIED active_gpcs=3 (GR_TOPO=0x4020003 RING_ENUM_GPC=0x3 STAT_GPC=0x38)`
  - `TU10X-PASS2: POST-PASS2 FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008`
  - `GPC-FLR: ReBAR pair re-applied and readback-verified after the two-pass FLR` (`witness Pass`)
  - `QUADRO 0x409654=0x03900888 (was 0x01100080) READOUT_0 0x409660=0x000000f3->0x000003c0`
  - `HANDOFF-OUT: ... tu10x:unlock=true` (canary intact, native GOP `1920x1080` rebuilt)

### Windows Verification

- `nvidia-smi -q -d MEMORY`:
  - `FB Memory Usage: Total 4096 MiB`
  - **`BAR1 Memory Usage: Total 4096 MiB` (up from `256 MiB`)**
- Windows PCI memory resources show relocated `BAR3` at `0x600000000 - 0x601FFFFFF` (`32 MiB`).

### Full Log

- Full `loader.log` (108,831 bytes): https://gist.github.com/rasfsaf/b3fb81d6ae312b4621e4395ab5a694be

*(S3/S4 sleep/resume not yet tested on this build.)*
