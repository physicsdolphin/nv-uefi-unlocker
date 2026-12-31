### Phase 3 update — Stock vs. RC5 after cooling maintenance

**MSI RTX 2070 SUPER Gaming X · TU104-410-A1 · Windows**

Both runs used the same cooler after repasting with ARCTIC MX-7, with both fans manually set to **80%**. Stock means a normal Windows boot without the USB loader. The second run used the RC5 USB setup. No NVOC override or GPU limit changes were applied for this comparison.

#### Paired 15-minute runs

Alternating FP16 and FP32 matrix multiplication. Temperatures are HWiNFO peaks. Clock and power are sample averages from the test CSVs.

| Metric | Stock · MX-7 · 80% | RC5 · MX-7 · 80% |
|---|---:|---:|
| Active TPCs / SMs | 20 / 40 | 23 / 46 |
| BAR1 | 256 MiB | 8192 MiB |
| PCIe | Gen 3 ×16 | Gen 3 ×16 |
| SM IDs observed | 0–39 | 0–45 |
| Duration | 900.4 s | 900.9 s |
| GPU peak | 49.4 °C | 50.6 °C |
| Hotspot peak | 59.9 °C | 61.4 °C |
| Average GPU clock | 1933 MHz | 1784 MHz |
| Average sampled GPU power | 197.66 W | 194.53 W |
| FP32 median | 9.125 TFLOPS | 10.200 TFLOPS |
| FP16 median | 38.639 TFLOPS | 64.702 TFLOPS |
| Accuracy checks passed | 62/62 | 62/62 |

With the same fan setting, the unlocked run peaked **1.5 °C higher at the hotspot** and sustained **11.8% higher FP32 and 67.5% higher FP16 throughput**. Both SM-ID checks reached full coverage in the first round and finished eight rounds with zero FP32 mismatches.

**Earlier Phase 3 reference:** The previous hotspot peak was 95.7 °C. The new unlocked peak was 34.3 °C lower. The original fan and ambient conditions were not verified as identical, so the difference cannot be attributed to the paste alone. VRAM and VRM temperatures were not measured.

#### Separate matrix benchmark

Median TFLOPS across five runs per size, with the same post-maintenance setup.

| Precision and square matrix size | Stock | RC5 | Change |
|---|---:|---:|---:|
| FP32 2048 | 9.127 | 9.785 | +7.2% |
| FP32 4096 | 9.229 | 10.320 | +11.8% |
| FP32 8192 | 9.135 | 10.485 | +14.8% |
| FP16 2048 | 34.900 | 64.273 | +84.2% |
| FP16 4096 | 39.192 | 65.799 | +67.9% |
| FP16 8192 | 39.589 | 69.315 | +75.1% |

Has anyone seen a similar FP16 gain on TU104? The SM count rose 15%. The two boots also differed in BAR1 size, so this comparison cannot isolate the cause. Inference results are pending.

Driver 621.47 · VBIOS 90.04.86.00.62 · PCI ID 10DE:1E84 · PyTorch 2.14.1+cu130 · CUDA 13.0.

**Attachment:** Phase-3-results.zip contains the two stability traces, benchmark data, SM-ID summaries and earlier GPC×TPC readbacks. The stock benchmark and both SM-ID summaries were transcribed from console output.


Summary JSON files transcribe console output. Individual runs available only for the unlocked benchmark. BADF denotes unreadable registers. RC5 is the reported setup, EFI build not independently verified.
