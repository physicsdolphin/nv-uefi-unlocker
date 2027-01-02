---- uyujkk @ 2027-01-01T23:13:35Z ----

## Follow-up: same-machine stock vs. unlocked compute A/B (2027-01-01)

I have now completed a stock vs. unlocked comparison on the same ASUS G834JZ / RTX 4080 Laptop (AD104, 10DE:27E0) with NVIDIA 621.40, Windows 11, and the same Python/PyTorch environment. The unlocked run was performed first, during the previously reported successful EFI + OVR session; the stock run was performed afterward on a separate boot without the unlock.

### Driver and topology verification

| Metric | Stock | Unlocked |
|---|---:|---:|
| SM count (PyTorch) | 58 | 60 |
| GPU-Z unified shaders | 7424 | 7680 |
| GPU-Z TMUs | 232 | 240 |
| GPU-Z ROPs | 80 | 80 |

In the unlocked session, direct calls to the NVIDIA CUDA Driver API (`cuInit`, `cuDeviceGet`, `cuDeviceGetAttribute` with `CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT=16`) returned 60 SMs, both from PowerShell/C# P/Invoke and Python ctypes. PyTorch exposed the same driver-reported count. The stock boot subsequently reported 58 SMs in PyTorch and GPU-Z returned to 7424 shaders. This is enumeration evidence, not yet a per-SM execution/coverage test.

### GPU compute benchmark

- PyTorch **2.9.1+cu128**, CUDA runtime **12.8**, Python **3.13.5**.
- Square GEMM (M=N=K=8192), resident GPU matrices, deterministic seed 1234 per run, random normal inputs scaled by 0.1.
- `torch.mm`; TF32 disabled for FP32 control, enabled for the TF32 case. FP16/BF16 cases request `out_dtype=torch.float32`, with FP16 and BF16 reduced-precision reductions disabled. Actual kernel names were not profiled.
- 5 warm-up iterations per precision; 5 timed rounds of 20 GEMMs using CUDA events, synchronized after each round. Reported median throughput calculated as 2N³ / seconds / 10¹². No host/device transfers in timed region.
- All four precision cases on both boots completed; the final output tensor in each case passed the finite-value check (no NaN/Inf). No independent full numerical reference comparison performed.

| Precision / path | Stock (TFLOPS) | Unlocked (TFLOPS) | Gain |
|---|---:|---:|---:|
| FP32 | 20.36 | 21.47 | +5.45% |
| TF32 (TF32 allowed) | 33.29 | 54.02 | +62.27% |
| FP16 inputs → FP32 output | 66.56 | 103.87 | +56.05% |
| BF16 inputs → FP32 output | 67.95 | 109.20 | +60.71% |

Plain FP32 improved modestly; the Tensor-oriented FP16/BF16/TF32 GEMMs improved ~56–62% in this test. The result is consistent with the SS override affecting the limited Tensor paths, rather than suggesting a 56–62% increase in the number of physical cores.

### Time Spy (informal comparison)

The unlocked session also completed 3DMark Time Spy v1.2 with **Graphics score 19,171**, CPU score 17,071, total 18,823 (2027-01-01, green validation indicator). An older stock result from 2026-10-08 also showed Graphics score 19,171 (CPU 18,932, total 19,134), but had a warning indicator, and the 3DMark/SystemInfo versions differed. This is not a controlled graphics A/B, and I am not claiming a measured gaming gain.

### Limitations

- The GEMM runs were on the same machine and software stack but were across boots and were not frequency/power matched. GPU-Z screenshots showed stock configured boost 2330 MHz / memory 2275 MHz versus unlocked boost 2280 MHz / memory 2250 MHz. Actual average load clocks, power, temperature, and utilization were not logged, so the gain is an observed end-to-end comparison, not a per-clock or power-normalized gain.
- Only one batch per state so far (each contains five timed rounds). No long-duration stability test, full numerical correctness test, or independently observed coverage of all physical SMs. FP16-accumulator and raw MMA controls are still unmeasured.
- GPU-Z reported the same driver and VBIOS versions in both states. The raw screenshots and logs include unrelated personal paths/identifiers, so the results are transcribed here rather than posting them unredacted.

**Conclusion:** GPU-Z, CUDA Driver API and PyTorch confirm that the unlocked session exposes the full 60-SM AD104 configuration, and the matched-workload A/B provides practical Tensor/GEMM performance evidence. The normal stock boot restores the 58-SM configuration.
