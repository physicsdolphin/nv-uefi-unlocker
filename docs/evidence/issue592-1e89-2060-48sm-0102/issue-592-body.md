### 工具版本 / Tool version

v2.3.0-rc7 official release, unmodified EFI loader.

### GPU 与平台 / GPU and platform

Gigabyte GeForce RTX 2060 6 GB GDDR6, TU104 A1, PCI ID 10DE:1E89. No VBIOS flash. Windows 11, NVIDIA driver 617.42, GSP active. CPU and other system inventory intentionally omitted for privacy.

### 操作过程 / Procedure

Two separate stages with the same rc7 USB EFI loader: first healthy TPCs in already-active GPCs, then healthy disabled GPC and TPCs. No protected DEF or CP overrides, no ReBAR or Quadro changes. The stock comparison used a normal cold boot without the USB unlock.

### EFI 执行结果 / EFI execution result

Stock topology: 5/6 GPCs, 15/24 TPCs, 30/48 SMs (1920 CUDA cores).
Stage 1: 20/24 TPCs, 40 SMs (2560 CUDA), GPC0 remained disabled.
Stage 2: 6/6 GPCs, 24/24 TPCs, 48 SMs (3072 CUDA), a gain of 18 SMs / 1152 CUDA cores (+60%).
The EFI log recorded a successful transition from 15 to 24 active TPCs and 30 to 48 SMs; post-FLR topology verified all 6 GPCs and both passes completed. No DEF/CP overrides.

### 系统内验证 / In-OS verification

Windows booted and the NVIDIA driver loaded. Direct CUDA Driver API queries returned 30 SM stock, 40 SM in stage 1 and 48 SM after stage 2. Multiple graphics benchmarks and Blender OptiX renders completed with the full topology. No long-duration stability claim.

### 原始证据 / Raw evidence

Local EFI logs and CUDA readbacks were retained; full system logs and benchmark links are not attached because they disclose the rest of the private system inventory. Verified values are summarized above.

### 性能对比 / Performance comparison

**3DMark Time Spy, graphics score (2560×1440, DX12)**

| Configuration | Graphics score |
|---|---:|
| Stock 1920 CUDA | 7658 |
| 3072 CUDA, without memory OC | 9507 |
| 3072 CUDA, memory 7800 MHz, 170 W | 9834 |

The best result is +28.4% versus the measured stock result. It was observed at rank 33 in the RTX 2060 graphics-score ranking. For context, the observed public RTX 2070 average was 9071 graphics points; 9834 is 8.4% higher. This is a benchmark comparison, not a claim of superiority in every game or a stock-only population.

**UNIGINE Superposition 1.1, 1080p Extreme:** 4541 stock → 4903 (2560 CUDA) → 5071 (3072 CUDA) → 5429 (3072 CUDA + memory tuning), best +19.6%.

**Blender 3.6.21 Cycles OptiX**, same synthetic 1920×1080 scene, 96 samples, one warm-up and median of three timed runs: 4.066 s stock → 3.968 s at 2560 CUDA → 3.701 s at 3072 CUDA (7800 MHz memory, 170 W), +9.9% rendering throughput. These measurements include different clock and power profiles; they are not an isolated SM-only A/B.

### 限制条件与相关记录 / Limitations and related reports

8000 MHz memory caused benchmark instability. 7800 MHz completed Time Spy; further memory tuning produced artifacts, so no additional overclock or long-term stability is claimed. No VBIOS flash was performed. The sample provides an additional full TU104 recovery datapoint for 10de:1e89, including independently confirmed 48 CUDA SMs and cross-boot benchmark results. Thanks for your work on the project!