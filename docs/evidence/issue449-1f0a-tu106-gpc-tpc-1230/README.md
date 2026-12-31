# Issue #449 — GTX 1650 TU106 build (`10de:1f0a`) / Gentoo Linux: rc7 `gpc_unlock=all-off` + `tpc_unlock=all-off` 14→36 SM（CUDA 核心 +157%），Tensor/RT 路径复活——GTX 变 RTX（2026-12-30）

Source: [Issue #449](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449) (reporter `ZuzeTt`, submitted 2026-12-30T12:25:15Z; archived 2026-12-31)

## Headline

- **First reported TU106-based GTX 1650 (`10de:1f0a`, SUBSYS `1462:8121`, VBIOS `90.06.6F.00.13`) whole-GPC + TPC unlock — "GTX becomes RTX" in usable capability.** Stock 14 SM / 7 TPC → **36 SM / 18 TPC** with official **v2.3.0-rc7**, `tx.ini`: `gpc_unlock = all-off`, `tpc_unlock = all-off`.
- **CUDA cores +157%** (14→36 SM = ×2.57), 7→18 TPC, 3/3 GPC, 0 cuts. Because Turing places the Tensor arrays and **1 RT core per SM** inside each SM, restoring the full 36 SMs also restores the Tensor and RT hardware pool (36 RT cores, full Tensor path): stock Tensor path is effectively dead (HMMA 0.79 TFLOPS; FP16 eager is 3.3× slower than FP32), unlocked HMMA reaches **45.41/48.25 TFLOPS** (Secure Boot rerun 57.35/61.43) and the FP16/AMP training path becomes usable (PyTorch full run 4.09×; Cyberpunk DLSS Transformer2 20.19→71.39 fps). The card still identifies as a 4 GB / 90 W `10de:1f0a` GTX 1650; only TU106-based GTX 1650 SKUs have this hidden full-TU106 hardware — TU116/TU117 GTX 16 parts really lack RT/Tensor cores.
- Silicon is a full TU106 (3 GPC × 6 TPC × 2 SM): stock had **11 missing TPCs total** — GPC0 whole-disabled (`GPC-LEVEL DISABLE 0x1→0x0`, 6 TPCs) plus 5 other TPC fuse-shadow cuts (`STATUS before=[0x3f,0x15,0x5]`); `DEFECTIVE` / `DISABLE_CP` = 0. The rc7 **two-pass PCIe FLR** flow restored GPC0, verified `active_gpcs=3` (`GR_TOPO=0x4020003`, `RING_ENUM_GPC=0x3`), then Pass 2 re-lit FWSEC+Booter and restored FEAT selectors.
- Readback chain (run 2, Secure Boot OFF): payload `fnv1a32=0xa3e49685` matched; `TPC-EDIT RESULT OK - active TPC 7 -> 18, SM 14 -> 36`; `POST-FLR-TU10X: GPC-TPO VERIFIED active_gpcs=3`; `POST-PASS2 FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008`; `SELECTOR RESULT: QUADRO 0x409654=0x03900888 (was 0x01100080) READOUT_0 0x409660=0xf3->0x3c0`; `FINAL` DMA/BME clean; `HANDOFF-OUT` canary intact; `CHAIN-BOUNDARY: LoadImage ok`.
- In-OS (Gentoo, driver `620.85.02` GSP, kernel with `iomem=relaxed`): `diag-unlock.py` reports `GR_TOPO=0x04020003`, 3/3 GPC, **18/18 TPC = 36/36 SM**, 0 cuts, all 8 PLM gates `0xffffffff [OPEN]`, `VERDICT: UNLOCKED (override values live)`; `CANARY: partial` (A intact, B changed to `0x016640c1` after driver/GSP init; loader-side POST-GOP/HANDOFF were both intact, so likely scratch reuse rather than reset). CUDA `multiProcessorCount = 36` (was 14).
- Two `[FAIL]` lines in `diag-unlock.py` are diagnostic-threshold artifacts, not failures: the TPC reverse-shadow predicate assumes `active_sms < full_sms` (false at 36/36), and the ReBAR check requires ≥8192 MiB on a 4 GB card whose BIOS already provides 4096 MiB.

## Performance (same OS/kernel/driver; locked = normal boot, unlocked = stick boot)

| Metric | Locked | Unlocked | Ratio |
| --- | --- | --- | --- |
| CUDA SMs | 14 | 36 | ×2.57 |
| MMA m16n8k8 f32acc | 0.79 TFLOPS | 45.41 TFLOPS | ×57 |
| MMA m16n8k8 f16acc | 0.79 TFLOPS | 48.25 TFLOPS | ×61 |
| cuBLAS FP16→FP32, 4096³ | 0.41 TFLOPS | 16.33 TFLOPS | ×40 |
| cuBLAS FP32, 4096³ | 1.89 TFLOPS | 2.49 TFLOPS | ×1.32 |
| FP32 FFMA raw control | 3.24 TFLOPS | 5.94–6.66 TFLOPS | ×1.8–2.1 |

- 30× cuBLAS 8192³ soak: FP16 12.61 / FP32 4.66 TFLOPS, ~88–92 W (90 W cap), ~52 °C, no Xid/TDR.
- **Blender 5.3.1 Cycles/OptiX** (real RT workload): warmup 5.660→3.598 s (1.57×), render median 3.481→3.052 s (**1.14×**). The reporter notes a stock boot already advertises the **same RT/Vulkan extension list (280 extensions)**, so extension enumeration is not proof; hardware RT-core pool scales 14→36 with active SM count.
- **PyTorch small transformer** (3.02M params, WikiText-103 raw bytes, 6000 steps): full-run wall 663.2→162.0 s (**4.09×**), throughput 76,499→324,914 tok/s (4.25×), val_loss 1.16583→1.16709 (+0.11% noise). Honest decomposition: this includes an FP32→FP16 AMP switch selected only after Tensor path came alive; same-precision FP32 eager improved 139.71→91.39 ms/step (1.53×), `compile_reduce` FP32 ~105.6–107.1→64.94 ms (~1.65×).

## Secure Boot follow-up (comment)

- Same machine/card/stick, only `EFI/BOOT/BOOTX64.EFI` signed with the machine's existing firmware **db** key via `sbctl sign`: boot succeeds with `SecureBoot=1`, identical loader result (36 SM, `POST-FLR-TU10X VERIFIED`, `POST-PASS2`, `FINAL`, canary intact). In-OS `/sys/kernel/security/lockdown = [none]`, CUDA 36 SM, HMMA 57.35/61.43 TFLOPS, no Xid/TDR. Signature is bound to the exact `BOOTX64.EFI`; any rebuilt loader must be re-signed.

## Cyberpunk 2077 built-in benchmark (comment 8232574862, 2026-12-30T19:43:47Z)

Same card/machine (`10de:1f0a` TU106, i5-9400F, Gentoo, driver 620.85.02 GSP, 90 W VBIOS limit, LACT curve unchanged), 1920×1080, RT Medium + DLSS modes, one run per mode. In-game result-screen averages (min–max):

| Mode | Stock 14 SM Avg FPS | Unlocked 36 SM Avg FPS | Ratio |
|---|---:|---:|---:|
| DLSS off, RT off | 42.76 (35.08–51.39) | 59.28 (48.54–72.13) | **×1.39** |
| DLSS Balanced + CNN, RT off | 44.72 (37.87–52.26) | 85.51 (67.71–109.10) | **×1.91** |
| DLSS Balanced + CNN, RT Medium | 18.04 (13.36–24.60) | 32.39 (22.57–43.71) | **×1.80** |
| DLSS Balanced + Transformer2, RT off | 20.19 (18.43–21.84) | 71.39 (58.61–88.11) | **×3.54** |
| DLSS Balanced + Transformer2, RT Medium | 11.87 (9.89–14.28) | 32.41 (26.98–41.01) | **×2.73** |

- Stock DLSS Balanced CNN gives only +5% (42.76→44.72) while GPU power drops 86→70 W — CPU/benchmark ceiling ~45 fps; unlocked DLSS gives +44% (59.3→85.5) and ×1.91 vs stock = Tensor path clearly alive.
- Transformer2 exposes the dead stock Tensor path: stock 20.2 fps RT-off / 11.9 fps RT-Medium (59–67 W) vs unlocked 71.4 / 32.4 fps (**×3.54 / ×2.73**); CNN-vs-T2 gap shrinks from −55% stock to −16% unlocked.
- RT Medium fills the 4 GB VRAM in both states (3.96–4.00 GiB), 58–67 °C; at 36 SM the 90 W cap pulls clocks down 9–12% (1922–1935 → 1667–1766 MHz) yet scaling remains ×1.80–2.71.
- MangoHud CSV time-weighted averages agree with game result averages within 1–2% (stock 42.53/44.73/18.04/20.09/11.95; unlocked 58.63/84.06/32.44/70.61/32.38). Ten result-screen captures and CSV segments are in the Cyberpunk follow-up gist; CSVs + report are archived here.

## Limitations

- Single card, single platform (Gigabyte H310M S2H 2.0 / i5-9400F, no iGPU); no S3/S4 testing (deliberately avoided with `tpc_unlock` active); no long-duration AI/thermal soak beyond short runs.
- Secure Boot result requires re-signing each rebuilt loader; not a release-provided signed binary.
- Card remains a 4 GB / 90 W `10de:1f0a` SKU; only SM/Tensor/RT arrays become full-TU106. Does not apply to TU116/TU117 GTX 16 parts.
- `CANARY: partial` in OS (see above); loader-side readbacks were intact.
- RT extension list is identical stock vs unlocked; OptiX scene is not purely RT-core-bound, so 1.14× is scene-specific. Cyberpunk is a built-in benchmark, one run per mode, single card, no manual gameplay/S3/S4; stock DLSS runs were partly CPU-bound at ~45 fps, so the full-run ratios there are lower bounds on GPU-side scaling.

## Files

| File | Description |
| --- | --- |
| `issue-449-body.md` | Issue body snapshot |
| `comments.md` | Comments snapshot (all 10 comments: Secure Boot update, RT/OptiX addendum, violet-dusk GTX→RTX note, PyTorch follow-up, Cyberpunk 2077 follow-up) |
| `gist-files.tsv` | Main public gist manifest (URL, size, SHA-256) |
| `loader.log` | Run 2 loader log |
| `loader-1f0a-rc7-run3-sb-on.log` | Secure Boot ON run loader log |
| `diag-readback.txt` | `diag-unlock.py` in-OS readback |
| `compat-profile.json` | `tools/collect_compat.py` profile from loader + diag |
| `results.txt` | Benchmark summary |
| `followup-*` | Files from the follow-up PyTorch training gist |
| `gist-followup-files.tsv` | Follow-up gist manifest (URL, size, SHA-256) |
| `cyberpunk-CYBERPUNK_BENCHMARKS.md` | Cyberpunk 2077 benchmark report (comment 8232574862 gist) |
| `cyberpunk-run1..10-*.csv` | Ten MangoHud CSV segments (stock runs 1–5, unlocked runs 6–10) |
| `gist-cyberpunk-files.tsv` | Cyberpunk gist manifest (21 files; 10 result screenshots listed with size/raw URL, not vendored) |
| `SHA256SUMS.txt` | SHA-256 manifest of archived files (excluding README/SHA256SUMS) |
