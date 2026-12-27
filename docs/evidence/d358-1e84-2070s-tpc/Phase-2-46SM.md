## Phase 2 · RTX 2070 SUPER Gaming X · 27 Dec 2026

🟢 **PASS — 3/3 eligible TPCs recovered.** CUDA reported 46 SM, and all 46 ran the test kernel.  
🔴 **Trade-off — FP32 fell 1.7–3.0% with SS alone.** With the extra six SM, FP32 finished above stock in the 4096² comparison below.  
🟠 **Cooling — 95 °C hotspot** during the 46-SM endurance test at 100% fan speed.

### At a glance · Factory defaults vs. RC5

| Metric | Stock | SS only | SS + TPC | Final vs. stock |
|---|---:|---:|---:|---|
| Active TPC | 20/24 | 20/24 | **23/24** | 🟢 **+3** |
| CUDA SM | 40 | 40 | **46** | 🟢 **+15%** |
| CUDA cores (derived) | 2,560 | 2,560 | **2,944** | 🟢 **+384** |
| FP16 TFLOPS¹ | 38.271 | 60.225 | **63.737** | 🟢 **↑ 66.5%** |
| FP32 TFLOPS¹ | 9.050 | 🔴 8.945 | **9.950** | 🟢 **↑ 9.9%** |
| Active GPC | 6/6 | 6/6 | 6/6 | ⚪ Unchanged |
| VRAM | 8 GB | 8 GB | 8 GB | ⚪ Unchanged |

¹ **Indicative comparison.** All values are 4096 × 4096 PyTorch GEMM medians. Stock used five short runs. Both RC5 columns use alternating 60-second runs at 100% fan speed. The matched tests below isolate each step.

🟢 PASS / improvement · 🔴 FAIL / regression · ⚪ unchanged · 🟠 caution / pending  
A red performance figure marks a measured decline. All completed correctness checks passed.

### Step 1 · Stock → SS only, 40 SM in both runs

Same short benchmark, five runs per matrix size. Throughput increased in FP16 and decreased slightly in FP32.

| Matrix | FP16 TFLOPS | Change | FP32 TFLOPS | Change |
|---|---:|---:|---:|---:|
| 2048² | 35.140 → 55.535 | 🟢 +58.0% | 8.948 → 8.682 | 🔴 −3.0% |
| 4096² | 38.271 → 61.403 | 🟢 +60.4% | 9.050 → 8.874 | 🔴 −1.9% |
| 8192² | 38.618 → 62.204 | 🟢 +61.1% | 8.908 → 8.756 | 🔴 −1.7% |

### Step 2 · SS only → SS + TPC, 40 → 46 SM

Same 60-second workload, 4096² matrices, 100% fans, 215 W limit, no manual overclocking.

| Metric | 40 SM | 46 SM | Change |
|---|---:|---:|---:|
| FP16 median | 60.225 | 63.737 | 🟢 **+5.8%** |
| FP32 median | 8.945 | 9.950 | 🟢 **+11.2%** |
| GPU peak, CSV | 62.6 °C | 61.8 °C | 🟢 −0.8 °C |
| Hotspot, HWiNFO screenshot max | 89.3 °C | 91.7 °C | 🔴 +2.4 °C |

### TPC matrix · 3 recovered, 1 protected

| GPC | TPC0 | TPC1 | TPC2 | TPC3 |
|---|---|---|---|---|
| 0 | ON | ON | ON | 🟠 DEF protected |
| 1 | 🟢 **OFF → ON** | ON | ON | ON |
| 2 | 🟢 **OFF → ON** | ON | ON | ON |
| 3 | 🟢 **OFF → ON** | ON | ON | ON |
| 4 | ON | ON | ON | ON |
| 5 | ON | ON | ON | ON |

TU104 · 10DE:1E84 · VBIOS 90.04.86.00.62 · Windows 11 · driver 621.47 · GSP 620.85.01 · v2.3.0-rc5 · all-gates · `tpc_unlock = all-off`

### Validation · 46 SM

| Check | Status | Evidence |
|---|---|---|
| EFI and Windows readback | 🟢 PASS | 23 TPC / 46 SM, topology consistent, SS live, canary intact |
| CUDA `%smid` coverage | 🟢 PASS | All 46 IDs (0–45) observed in round 1 |
| FP32 probe | 🟢 PASS | 262,144 threads across 8 rounds, 0 mismatches, 0 ID changes between sample points |
| 60-second test | 🟢 PASS | 6/6 CPU/GPU checks |
| 15-minute test | 🟢 PASS | 900.9 s, 957 samples, 62/62 checks, no reported CUDA errors |
| Longer-term stability and inference | 🟠 Pending | One card tested |

**Sustained medians** were 63.328 TFLOPS FP16 and 9.840 TFLOPS FP32. GPU temperature peaked at 66.1 °C in the CSV. I observed a 95 °C hotspot separately in HWiNFO. The earlier 40-SM endurance run used different fan settings.

The periodic correctness checks compared separate 1024² matrices with small integer inputs against a CPU reference. The archive includes selected EFI and ssdiag lines, the SM-ID probe and benchmark logs. I transcribed the SM-ID results from the console.
