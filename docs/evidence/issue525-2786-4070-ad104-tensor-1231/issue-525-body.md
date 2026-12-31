# Issue #525: [Report] ASUS RTX 4070 (AD104) / MSI X870E TOMAHAWK / Kubuntu 26.04 — v2.2.1 Tensor UNLOCKED (+48–55%); 46 SM unchanged

- Author: @SorenVance
- Created: 2026-12-31T17:18:38Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/525
- State: OPEN
- Labels: `documentation`, `report`, `ada`, `desktop`
- Archived: 2027-01-01

## Original body

### 工具版本 / Tool version

v2.2.1 stable — official release binaries, no local source modifications. Used both the read-only and TX EFI builds.

### GPU 与平台 / GPU and platform

- GPU power limit: 215 W
- GPU modifications: None prior to unlock
- Display server: KDE Plasma / Wayland
- Display configuration:
  - RTX 4070: Two 3840×2160 monitors via DisplayPort
  - AMD integrated GPU: One 2560×1440 monitor via motherboard HDMI
- Boot method: Removable FAT32 USB via MSI BIOS Boot Override
- Secure Boot: Disabled
- CSM: Disabled
- ReBAR: Enabled (BAR1 aperture: 16 GiB)
- NVIDIA kernel module: Proprietary
- NVreg_DynamicPowerManagement: 0x00

### 操作过程 / Procedure

Followed the documented staged transaction workflow using the official v2.2.1 release.

**Preparation**

- Verified release archive and read-only EFI binary against SHA256SUMS.2.2.1.
- Disabled NVIDIA RTD3 using the repository's `tools/disable-rtd3.sh` and rebooted.
- Generated USB assets using:

  `bash make-usbroot.sh --family 40 --no-install-prompt`

- Preparation script selected locally installed GSP firmware 580.196.11. The version pin was waived in BADGE mode; format validation passed.
- Copied generated assets to a FAT32 USB drive.
- Used manual confirmation and one-time BIOS Boot Override for each stage. No permanent boot entry or boot-order changes were manually configured.

**Stage 0 — Read-only**

- Used official `BOOTX64.EFI.readonly.2.2.1`.
- Allowed the 30-second confirmation timeout.
- Read-only sampling and Kubuntu chainload successful.

**Stage 1 — Agitate-only**

- Installed the official v2.2.1 TX EFI binary.
- Configured `tx.ini`:

  ```
  chain_target = \EFI\ubuntu\shimx64.efi
  agitate_only = true
  ```

- Manually confirmed with Space.
- Agitate-only transaction and Kubuntu chainload successful.
- No NVIDIA Xid errors observed.

**Stage 2 — Actual transaction**

- Retained the same TX binary and firmware assets.
- Removed `agitate_only` from `tx.ini`, leaving:

  ```
  chain_target = \EFI\ubuntu\shimx64.efi
  ```

- Manually confirmed with Space.
- Transaction and Kubuntu chainload successful.
- No additional transaction markers used.
- No NVIDIA Xid errors observed.

**Performance verification**

Ran `tools/bench/bench_v2.py` before and after the unlock using the same dedicated Python virtual environment, PyTorch 2.11.0+cu128, matrix size 4096, 400 iterations and 3 warmup iterations.

### EFI 执行结果 / EFI execution result

<p><span>All three stages completed successfully.</span></p><ul><li><p><span>Stage 0: Read-only sampling completed; FEAT sweep returned 13 successful reads, zero errors.</span></p></li><li><p><span>Stage 1: Agitate-only control completed with zero BAR0 writes by contract. Entry selector state preserved.</span></p></li><li><p><span>Stage 2: Actual transaction completed successfully. Selectors survived PCIe FLR and native GOP reconstruction.</span></p></li></ul><p><strong><span>Stage 2 register readbacks</span></strong></p>
Register | Cold state | OS handoff
-- | -- | --
FEAT_PLM | 0xffffff8f | 0xffffffff
SS0 | 0x10060161 | 0x88888888
SS1 | 0x00000001 | 0x00000008
FEAT_READOUT_1 | 0x00410080 | 0x00000000

<p><strong><span>Additional verification</span></strong></p><ul><li><p><span>POST-FLR: Selectors verified.</span></p></li><li><p><span>NATIVE-GOP: Display path verified.</span></p></li><li><p><span>POST-GOP: Unlock intact after console rebuild.</span></p></li><li><p><span>Canary: Intact at OS handoff.</span></p></li><li><p><span>GPU power state: D0.</span></p></li><li><p><span>DMA allocations released and bridge BME restored.</span></p></li><li><p><span>CHAIN-MEMMAP:</span></p></li></ul>

### 系统内验证 / In-OS verification

- Kubuntu booted normally following the transaction.
- Proprietary NVIDIA driver 580.196.11 initialized successfully.
- KDE Plasma / Wayland desktop and connected displays operational.
- PyTorch CUDA initialization successful.
- CUDA-reported SM count: 46 before and after unlock.
- No NVIDIA Xid errors observed in the kernel journal.
- Tensor throughput improvement verified through FP16, BF16 and TF32 benchmarks.
- All four benchmark correctness checks passed, with unchanged reported relative errors.
- FP32 throughput effectively unchanged.

Tensor throughput unlock verified through performance measurements. Additional SMs were not enabled.

Direct in-OS register verification: Not yet performed.

Quadro feature unlock: Not verified.

Long-term stability, suspend/resume persistence and real-world application performance: Not yet verified.

### 原始证据 / Raw evidence

Attached supporting evidence:

- `nvuu-stage0-public.txt` — Stage 0: Read-only hardware verification.
- `nvuu-stage1-public.txt` — Stage 1: Agitate-only control.
- `nvuu-stage2-public.txt` — Stage 2: Successful unlock transaction.
- `baseline-stock.txt` — Stock GPU benchmark results.
- `baseline-unlocked.txt` — Post-unlock GPU benchmark results.

EFI partition GUIDs, USB disk signatures and any shell prompts containing personal identifiers have been redacted for privacy. All diagnostic data, register readbacks, transaction results and performance measurements remain unchanged.

Direct in-OS register diagnostic output and `compat-profile.json` have not yet been collected.

[nvuu-stage2-public.txt](https://github.com/user-attachments/files/37059650/nvuu-stage2-public.txt)
[nvuu-stage1-public.txt](https://github.com/user-attachments/files/37059651/nvuu-stage1-public.txt)
[nvuu-stage0-public.txt](https://github.com/user-attachments/files/37059649/nvuu-stage0-public.txt)
[baseline-unlocked.txt](https://github.com/user-attachments/files/37059683/baseline-unlocked.txt)
[baseline-stock.txt](https://github.com/user-attachments/files/37059682/baseline-stock.txt)

### 性能对比 / Performance comparison

<p><strong><span>Benchmark methodology</span></strong></p><ul><li><p><span>Tool: Repository-provided </span><code><span>tools/bench/bench_v2.py</span></code></p></li><li><p><span>PyTorch: 2.11.0+cu128</span></p></li><li><p><span>CUDA runtime: 12.8</span></p></li><li><p><span>Workload: Matrix multiplication (4096 × 4096)</span></p></li><li><p><span>Iterations: 400 per precision</span></p></li><li><p><span>Warmup: 3 iterations</span></p></li><li><p><span>Timing: Wall-clock timing with CUDA synchronization; median execution time reported.</span></p></li><li><p><span>GPU power limit: 215 W</span></p></li><li><p><span>No manual clock or voltage adjustments.</span></p></li><li><p><span>Identical benchmark script, Python environment and NVIDIA driver for both runs.</span></p></li></ul><p><span>The stock benchmark was performed before the unlock transaction. The unlocked benchmark was performed during the same boot as the Stage 2 EFI transaction and register readbacks.</span></p><p><strong><span>Computational throughput</span></strong></p>
Precision | Stock TFLOPS | Unlocked TFLOPS | Improvement
-- | -- | -- | --
FP16 | 63.84 | 94.40 | +47.87%
BF16 | 64.25 | 95.30 | +48.33%
TF32 | 31.58 | 48.99 | +55.13%
FP32 | 21.91 | 21.92 | +0.05%

<p><span>All correctness checks passed.</span></p><p><strong><span>Observations</span></strong></p><ul><li><p><span>Tensor throughput increased by approximately 48–55%, despite lower reported median GPU clock speeds.</span></p></li><li><p><span>FP32 throughput remained effectively unchanged.</span></p></li><li><p><span>CUDA-reported SM count remained unchanged at 46.</span></p></li><li><p><span>Reported median power consumption decreased for all three Tensor workloads. Power readings are sampled telemetry rather than integrated energy measurements.</span></p></li><li><p><span>No computational accuracy degradation was detected by the benchmark.</span></p></li></ul>

### 限制条件与相关记录 / Limitations and related reports

**Limitations**

- Direct in-OS register readbacks: Not verified.
- Quadro feature unlock: Not verified.
- Physical SM/TPC/GPC unlock: Not attempted; CUDA-reported SM count remains 46.
- Long-term computational stability: Not verified.
- Suspend/resume persistence: Not verified.
- Real-world application performance: Not yet tested.
- Benchmark repeatability across multiple independent boot cycles: Not yet tested.
- Computational correctness verification is limited to the checks implemented by bench_v2.py.

**Configuration considerations**

- NVIDIA RTD3 was disabled before testing.
- Secure Boot and CSM were disabled.
- ReBAR was enabled.
- GSP firmware remained enabled.
- The proprietary NVIDIA kernel module was used.
- The AMD integrated GPU remained active with a connected display.
- USB4/Thunderbolt configuration was left unchanged.

The necessity of each configuration setting was not independently evaluated.

**Related reports**

- #334 — Followed the documented staged transaction workflow.
- #9 — NVIDIA RTD3 considerations.

**Contribution of this report**

This report documents a successful Ada Tensor throughput unlock on an ASUS RTX 4070 (subsystem 1043:88f3, VBIOS 95.04.3E.80.A2), using the v2.2.1 stable release under Kubuntu 26.04.1 LTS with the proprietary NVIDIA 580.196.11 driver.

It provides complete staged transaction logs, successful EFI-to-Linux handoff, and quantitative before/after performance and correctness measurements.

Follow-up testing is planned for AI-assisted astrophotography workloads, including Seti Astro Suite Pro and PixInsight.
