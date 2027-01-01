# Draft GitHub reply to physicsdolphin/nv-uefi-unlocker

> Suggested venue: a new **Discussion** (if enabled) or **Issue**, titled as below.
> Optionally also drop short "confirmed on my card" comments on the related issue threads.
> (Repo issue/discussion layout could not be verified at draft time — GitHub API was rate-limiting this network.)

---

**Title:** Success report + 2 pitfalls: Tensor unlock on RTX 3070 Laptop (GA104M, `10de:249d`) in a hybrid-graphics laptop

Thanks @physicsdolphin for this tool — the Tensor (FP32-accumulate clamp) unlock works on my machine. Sharing my numbers and the two things that cost me several reboot cycles, in case they save someone else the same grief (and as feedback).

## Setup
- NUC X15 kit, board "Intel Client Systems LAPKC71F" (OEM ACPI `NUCxi7A5`), i7-11800H (Tiger Lake-H)
- dGPU: RTX 3070 Laptop 8 GB (GA104M, PCI `10de:249d`), **hybrid graphics** (dGPU not directly wired to the display)
- 32 GB RAM, Windows 11, NVIDIA driver 581.80 (GSP)
- Tool: nv-uefi-unlocker **v2.3.0-rc7**, family `ga102`

## Result — unlock confirmed
cuBLAS GEMM (N=4096, median TFLOPS), locked → unlocked:

| dtype | locked | unlocked | gain |
|---|---|---|---|
| FP16 | 35.04 | 61.40 | **+75%** (best +90%) |
| BF16 | 34.81 | 61.00 | +75% |
| TF32 | 17.19 | 28.82 | +68% |
| FP32 | 8.42 | 8.67 | **flat** (control anchor) |

FP32 staying flat is the point: the gain is the Tensor path, not an overclock/thermal artifact.

`ssdiag`: `VERDICT [ampere]: UNLOCKED` (PLM `0xffffffff`, SS0 `0x88888888`, SS1 `0x8`, READOUT_1 `0x0`). SM still 40/48 — this is the Tensor clamp, not SM core unlock.

Real-world (llama.cpp-based local server, Qwen4-35B-A3B MoE, IQ3_XXS): prefill **1293 → 2339 tok/s (+81%)** on ~6.5k-token prompts; decode ~flat (bandwidth-bound, as expected).

## Pitfall 1 — family assets must sit at the USB volume ROOT
The release zip ships only `BOOTX64.EFI`. The `ga102` family assets (`booter_load_ga102.bin`, `fwimage_ga102.bin`, `fwsignature_ga102.bin`, `scrubber_ad10x.bin`, `v67-ga102-four-plm.bin`, `gsp_boot_ga102.bin`, `gsp_boot_desc_ga102.bin`) have to be generated (`make-usbroot.ps1`) and placed at the stick's **root**. The loader only reads the root, so without them I got:

```
family 'ga102' assets are NOT at this stick's volume root - this card would be skipped
0 card(s) unlocked
```

Looks related to the asset-at-root reports (e.g. #139, #142). A preflight check that prints the exact missing files + where they must go would save a lot of reboot cycles.

## Pitfall 2 — RTD3 wipes the volatile unlock on hybrid laptops
After a fully green `loader.log` (PLM flip + selectors written + execution verified), Windows re-locked to stock: cuBLAS unchanged and `ssdiag` back to `NOT_UNLOCKED` (PLM `0xffffff8f`). Cause: hybrid graphics + dGPU display disabled + runtime D3 → the dGPU power rails get cut on idle → the volatile unlock registers reset. Fix: disable runtime power management for the dGPU (`EnableRuntimePowerManagement=0` on its class key), or go BIOS/MUX dGPU-direct. Matches the RTD3/re-lock signature (e.g. #37, #171, #262, #266). The `Show-Rtd3Advisory` warning is spot-on — it could be made un-skippable when this signature is detected.

## Minor
- GSP badge mode (using the local DriverStore `gsp_ga10x.bin`) worked great — only the 26 MB kernel-source tarball needed downloading.
- Volatility is as documented (cold boot / S3 / S5 clears it); with RTD3 off it now survives in-OS until the next cold boot.

Hope this helps. Happy to share more detail or logs.
