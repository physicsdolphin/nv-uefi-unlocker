---- Retried @ 2027-01-01T17:16:59Z ----

**Stability follow-up (same boot as boot B: 48 SM, ReBAR 8 GiB, LEGACY mode, stock 215 W limit)**

OCCT **3D Adaptive, 30 minutes: completed, no errors detected.**

HWiNFO readings (min/avg/max cover the whole logging session, so the averages may include idle time):

| | Average | Maximum |
|---|---:|---:|
| GPU temperature | 59.2 °C | 68.0 °C |
| GPU hotspot | 70.9 °C | **79.5 °C** |
| GPU power | 130.0 W | 222.4 W |
| GPU clock | 1325 MHz | 1815 MHz |
| GPU core load | 89 % | 99 % |
| Fan 1 | 1218 RPM | 1768 RPM |

- Windows System log since boot (about 1 hour, including the Time Spy runs and OCCT): no nvlddmkm, WHEA or Display warnings/errors. Display device status OK.
- PCIe link Gen3 x16. HWiNFO's collapsed "PCI Express Error Counters" group shows a maximum of 11; I did not expand it, so the counter type is unknown. `nvidia-smi` reports 0 replays and 0 rollovers.

Limits of this test: 3D Adaptive is a variable load, so this is not 30 minutes at the full 215 W. VRM temperature was not measured, and multi-day stability and S3/S4 remain unverified.


