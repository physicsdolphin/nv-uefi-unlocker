# Gigabyte GTX 1080 Ti (GP102, 10de:1b06) 30/30 TPC — ssdiag volatile unlock capture

2027-01-02. Screenshot from the maintainer's 8-card 10-series server validation:
`ssdiag --pascal-unlock` readback after the volatile PMU DEVINIT replay, next
to GPU-Z showing the unlocked topology.

## Captured result

| Field | Value |
|---|---|
| GPU | NVIDIA GeForce GTX 1080 Ti, GP102, PCI `10de:1b06` |
| Subsystem / VBIOS | Gigabyte `1458:376b` / `86.02.39.40.59` |
| Driver (GPU-Z) | `32.0.15.8194` (NVIDIA `581.94`) DCH / Server 2025 |
| ssdiag r`--pascal-unlock` | GPC0..GPC5 each `5 TPC / 5 SM` -> **30/30 TPC active**, `0` fuse/OFF, `0` protected defect |
| GPU-Z | **3840 shaders**, **240 TMUs**, **88 ROP**, 11264 MiB, 352-bit |
| Stability / scope | volatile override; bus reset / power cycle restores stock |

The screenshot also shows the context line `GPU 3/8: PCI\VEN_10DE&DEV_...`
from the multi-card server enumeration. No serial numbers, usernames, host
paths, VBIOS bytes, or firmware blobs are included.

## Files

- [`gpuz-ssdiag-30sm-8gpu.jpg`](gpuz-ssdiag-30sm-8gpu.jpg) — original maintainer screenshot (JPEG, 203373 B).
- [`SHA256SUMS.txt`](SHA256SUMS.txt) — checksum for the image.
