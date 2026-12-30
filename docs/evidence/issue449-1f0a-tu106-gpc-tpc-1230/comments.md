## Comment IC_kwDOVXjgVM8AAAAB6hk4dA — @ZuzeTt — 2026-12-30T13:31:22Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449#issuecomment-8222488692

**Update — works with Secure Boot ON as well.**

Same machine/card (`10de:1f0a`, Gigabyte H310M S2H 2.0, Gentoo, driver 620.85.02 GSP), same v2.3.0-rc7 stick (same `tx.ini`: `gpc_unlock = all-off`, `tpc_unlock = all-off`), only difference: `EFI/BOOT/BOOTX64.EFI` signed with the machine's existing firmware **db** key via `sbctl sign` (firmware has custom db keys + Microsoft vendor keys; SecureBoot=1, SetupMode disabled), then Secure Boot re-enabled in BIOS (CSM off).

- Booted from the stick, Space confirm, chain-load into Gentoo worked with `SecureBoot=1`.
- Loader result identical: `TPC-EDIT: RESULT OK - active TPC 7 -> 18, SM 14 -> 36`; `POST-FLR-TU10X: GPC-TPO VERIFIED active_gpcs=3`; `POST-PASS2 FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008`; `FINAL: transaction complete`; `CANARY=intact(0x0164c0de/0x0165cafe)`.
- In OS: `/sys/kernel/security/lockdown` = `[none]` (kernel has `CONFIG_LOCK_DOWN_KERNEL_FORCE_NONE=y`, no EFI lockdown option set); `iomem=relaxed` in cmdline; CUDA reports 36 SM; `mma_bench`: HMMA f32acc 57.35 / f16acc 61.43 TFLOPS, FP32 FFMA 6.45 TFLOPS; no Xid/TDR in dmesg.
- Raw `loader.log` for this SB-on boot is attached to the gist as `loader-1f0a-rc7-run3-sb-on.log`.

Caveat: the signature is bound to this exact `BOOTX64.EFI` binary; any rebuilt/replaced loader must be re-signed (`sbctl sign`) before booting with Secure Boot on.


---

## Comment IC_kwDOVXjgVM8AAAAB6jlsvA — @physicsdolphin — 2026-12-30T14:48:43Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449#issuecomment-8224599228

WTF？！👍👍👍👍👍👍👍👍👍👍👍👍👍👍👍👍

---

## Comment IC_kwDOVXjgVM8AAAAB6kYrYg — @ZuzeTt — 2026-12-30T15:18:21Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449#issuecomment-8225434466

**RT-core note (same machine, after the Secure Boot update)**

Vulkan device query on the unlocked boot (36 SM):
`VK_KHR_acceleration_structure`, `VK_KHR_ray_tracing_pipeline`, `VK_KHR_deferred_host_operations`, `VK_NV_ray_tracing`, `VK_KHR_ray_tracing_maintenance1` (280 device extensions total).

Important caveat from an A/B: a **stock boot without the stick** (14 SM, HMMA 0.81–0.84 TFLOPS, FFMA 3.23 TFLOPS) reports the **exact same RT extension list and 280 extensions** — the NVIDIA 620.85.02 / Vulkan 1.4.357 driver advertises RT extensions on this `10de:1f0a` regardless of the unlock, so extension enumeration does NOT show the unlock.

What the unlock changes in hardware terms: on Turing each SM carries 1 RT Core, and `gpc_unlock=all-off` + `tpc_unlock=all-off` restores 14 → 36 active SMs (7 → 18 TPC, 3/3 GPC), i.e. the active RT-core pool scales 14 → 36 (×2.57) together with the CUDA/Tensor cores. RT throughput itself was **not** benchmarked (no RT workload measured; only extension enumeration and CUDA HMMA/FFMA before/after).


---

## Comment IC_kwDOVXjgVM8AAAAB6kikPQ — @ZuzeTt — 2026-12-30T15:24:09Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449#issuecomment-8225596477

**OptiX addendum — real RT workload A/B**

Ran a quick Blender 5.3.1 Cycles/OptiX benchmark on the same machine (`optix_bench.py`: 64 icospheres + floor, 960×540, 64 samples, no denoise, persistent data; warmup render + 3 measured renders):

| | stock boot (no stick, 14 SM) | unlocked (rc7 stick, 36 SM) | ratio |
|---|---|---|---|
| warmup (kernel compile + BVH build) | 5.660 s | 3.598 s | 1.57× |
| render median (3 runs) | 3.481 s (3.538 / 3.473 / 3.481) | 3.052 s (3.052 / 3.064 / 3.024) | **1.14×** |

So a real OptiX path-traced render is ~1.14× faster in this scene after the unlock (warmup/BVH + kernel setup 1.57×), not 2.57×. This Cycles scene is evidently not purely RT-core-bound — shading, scene sync and fixed per-render overhead still dominate. No DXR/Vulkan-RT game benchmark was run. The hardware-side fact from `diag-unlock.py` stands: 14 → 36 active SMs, and Turing has 1 RT core per SM.


---

## Comment IC_kwDOVXjgVM8AAAAB6kn-rA — @violet-dusk — 2026-12-30T15:27:19Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449#issuecomment-8225685164

WTF the GTX card literally turned into an **RTX** CARD???????

翻译翻译什么TM的叫GTX变成RTX了？？？？

---

## Comment IC_kwDOVXjgVM8AAAAB6lakig — @ZuzeTt — 2026-12-30T15:57:32Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449#issuecomment-8226514058

@violet-dusk It's the chip: `10de:1f0a` is the **TU106-based** GTX 1650 SKU — the same TU106 die as the RTX 2060/2070 — not the TU116/TU117 variants. On this card GPC0 (a whole GPC) plus 11 TPCs were disabled by fuse-shadow latches (`DEFECTIVE` masks = 0, so the silicon is a full TU106: 3 GPC × 6 TPC × 2 SM = 18 TPC / 36 SM). On Turing the RT core and Tensor cores sit inside each SM (1 RT core per SM, Tensor cores per SM), so `gpc_unlock = all-off` + `tpc_unlock = all-off` bringing 7 → 18 TPC and 14 → 36 SM automatically brings the RT/Tensor arrays in those SMs back with them — hence "GTX becomes RTX" in capability. The `diag-unlock.py` read-back shows 18/18 TPC active = 36/36 SM, 0 cuts.

Caveats: the card still identifies as `10de:1f0a` GTX 1650, with 4 GB GDDR6 (128-bit) and a 90 W board limit — only the SM/Tensor/RT arrays are now full-TU106; and the RT/Tensor hardware was physically there all along, just latched off. This does not apply to TU116/TU117 GTX 16 models, which really lack RT/Tensor cores.


---

## Comment IC_kwDOVXjgVM8AAAAB6ol6ug — @ZuzeTt — 2026-12-30T17:59:49Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449#issuecomment-8229845690

**Follow-up: end-to-end PyTorch training workload on the same card** (not part of the hardware report, just a practical data point from a side project)

Setup: same machine/card (`10de:1f0a`, TU106, 36 SM unlocked with v2.3.0-rc7 `gpc_unlock=all-off` + `tpc_unlock=all-off`; 90 W VBIOS limit; LACT V-F curve unchanged). Model: 3.02M-param byte-level decoder-only transformer, WikiText-103 raw (UTF-8 bytes), batch 32 × block 256, 6000 steps = 49.15M unique tokens, same seed/architecture/harness, PyTorch 2.14.1+cu126, `torch.compile(reduce-overhead)`. "Before" = stock boot (14 SM), "after" = unlocked boot (36 SM).

The harness's `--precision auto` microbenchmark independently picked **FP32 on stock** (FP16 was slower there) and **FP16 AMP on unlocked**.

| Metric | stock boot, 14 SM | unlocked, 36 SM | ratio |
|---|---:|---:|---:|
| eager FP32, ms/step | 139.71 | 91.39 | 1.53× |
| eager FP16, ms/step | 461.15 | 53.78 | 8.6× |
| compile_reduce FP32, ms/step | 105.57–107.09 | 64.94 | ~1.65× |
| compile_reduce FP16, ms/step | — (FP16 slower than FP32) | 25.55 (full run 25.21) | — |
| **full 6000-step run, total wall** | 663.2 s (11:03) | **162.0 s (2:42)** | **4.09×** |
| steady throughput | 76,499 tok/s | **324,914 tok/s** | 4.25× |
| peak VRAM (allocated) | 685.3 MiB | 399.7 MiB | −42% |
| val_loss (nats/byte) | 1.16583 | 1.16709 | +0.11% (noise) |

Honest decomposition: the **×4.09 full-run speedup combines** the unlock (same-precision FP32 control shows ~1.6× from 36 SM) **and** the FP32→FP16 switch, which only makes sense once the Tensor path is alive — on stock, FP16 was 3.3× *slower* than FP32 (461 vs 140 ms/step); after the unlock it's 2.5× faster at compile_reduce and 1.7× faster even eager.

Full report, sweep and raw JSON/logs: https://gist.github.com/ZuzeTt/bf668353ba70bfc12657064e9ddc7d05

