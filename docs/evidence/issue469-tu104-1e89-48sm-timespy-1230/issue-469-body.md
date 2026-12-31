My ASUS RTX 2060 6 GB completed both Time Spy graphics tests and the CPU test with **48 SM** active. This adds a different board sample to the TU104 results in #415. My best mean Graphics score was **10,441**. I chose Profile 2 as my default because it delivered 99.4% of that score.

### Tool version

The boot log identifies the loader as `v2.3.0-rc7`.

### GPU and platform

ASUS GeForce RTX 2060 6 GB (TU104, PCI ID `10DE:1E89`), Intel Z390, Windows 11, NVIDIA driver 610.88. The board power limit was 192 W.

### Procedure

I checked the boot log and the SM count reported by CUDA in Windows. I then compared five MSI Afterburner profiles in the same boot using 3DMark Time Spy (DX12, 2560 × 1440, full screen). I kept the memory offset at +800 MHz and used the same fan curve and power limit throughout.

### EFI execution result

The loader reported 24 active TPCs and verified all six GPCs after reset.

### In-OS verification

CUDA reported 48 multiprocessors. NVIDIA reported an 8,192 MiB BAR1 window on the 6 GB card. Short FP32, WMMA and VRAM integrity checks returned zero errors.

### Raw evidence

Selected readbacks with identifying details removed.

```text
active TPC 15 -> 24, SM 30 -> 48
GPC-TPO VERIFIED active_gpcs=6
CUDA multiprocessor count = 48
BAR1 total = 8192 MiB
```

### Performance comparison

| Profile | Curve point | Core offset | Mean Time Spy Graphics | Board power under load |
|---|---:|---:|---:|---:|
| 1 · Efficiency | 875 mV | +165 MHz | 10,152.5 | 169 W |
| 2 · Daily default | 925 mV | +165 MHz | 10,374.5 | 185 W |
| 3 · Performance | 950 mV | +165 MHz | 10,388.5 | 188 W |
| 4 · Higher voltage | 962.5 mV | +165 MHz | 10,387.5 | 189 W |
| 5 · Benchmark | 1,000 mV | +180 MHz | 10,441 | 190 W |

Power figures average the per-run medians from graphics-test samples at ≥95% GPU utilization. The voltage column shows the configured curve point. Actual voltage varied with load.

Profiles 3 and 4 finished one point apart. Profile 5 frequently hit the power limit and gained only 0.64% over Profile 2. Profile 1 gave the best score per watt.

### Limitations

All scores above were measured at 48 SM. I have no matched 30 SM baseline for this session, so the table only compares tuning profiles. These are local benchmark results on one card. Long-term stability and suspend/resume behavior remain unverified.