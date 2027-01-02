# Gigabyte GTX 1080 Ti (GP102, 10de:1b06) — `--pascal-reset-default` 30→28 TPC stock restore

2027-01-02. Screenshot from the maintainer's 8-card 10-series server validation:
`ssdiag --pascal-reset-default --select 09` on one GTX 1080 Ti (other seven
cards disabled), followed by GPU-Z showing the restored stock topology.

## Captured result

| Field | Value |
|---|---|
| GPU | NVIDIA GeForce GTX 1080 Ti, GP102, PCI `10de:1b06` |
| Subsystem / VBIOS | Gigabyte `1458:376b` / `86.02.39.40.59` |
| Driver (GPU-Z) | `32.0.15.8194` (NVIDIA `581.94`) DCH / Server 2025 |
| Selector | `--select 09` (two-hex-digit PCI bus) |
| Persistent override clear | no `vbios` value present — nothing to clear |
| PCI / SBR | endpoint `cmd=0x0147` → SBR via upstream `07:10.0` → post-SBR `cmd=0x0000` |
| PnP | disabled problem=22 → re-enabled `problem=0` |
| Read-back | `EN_SW_OVERRIDE=0x0`, `OPT_TPC_DISABLE=0x2000001`, `GPC_FS` low bytes sum **28** → stock **28 TPC / 28 SM** |
| GPU-Z | **3584 shaders**, **88 / 224 ROPs/TMUs**, 11264 MiB, 352-bit |
| Scope | in-system reset path: persistent overrides cleared, SBR restores volatile stock state |

The first screenshot line is an old local binary rejecting the new flag
(`unknown arg "--pascal-reset-default"`); the immediately following run uses
the rebuilt binary and completes with `PASCAL-RESET-DEFAULT DONE`.

## Files

- [`gpuz-ssdiag-reset-default-28sm.png`](gpuz-ssdiag-reset-default-28sm.png) — original maintainer screenshot (PNG, 1698702 B).
- [`SHA256SUMS.txt`](SHA256SUMS.txt) — checksum for the screenshot.
