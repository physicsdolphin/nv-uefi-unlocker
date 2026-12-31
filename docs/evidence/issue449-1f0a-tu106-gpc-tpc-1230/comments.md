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


## Comment 8232574862 — @ZuzeTt — 2026-12-30T19:43:47Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449#issuecomment-8232574862

**Follow-up: Cyberpunk 2077 built-in benchmark — stock 14 SM vs unlocked 36 SM**

Same machine/card as the report (`10de:1f0a` TU106-based GTX 1650, i5-9400F, Gentoo, driver 620.85.02 GSP, 90 W VBIOS limit, LACT V-F curve unchanged). Stock boot = 14 SM; unlocked = v2.3.0-rc7 stick (`gpc_unlock=all-off` + `tpc_unlock=all-off`, 36 SM).

Game: Cyberpunk 2077 GOG 2.51 via Heroic sideload → UMU → **Proton-CachyOS 11.0** (`cachyos-11.0-20261204-slr`), env `PROTON_ENABLE_NVAPI=1`, `VKD3D_CONFIG=dxr`, GameMode. Settings: 1920×1080 borderless, textures Medium, shadows/fog/clouds/SSR/AO Medium, motion blur off, VSync off; RT = "Ray Tracing" master + **Ray-Traced Lighting Medium** only; DLSS Balanced with CNN (Legacy) or Transformer2 as labelled. Built-in benchmark, one run per mode; MangoHud CSV segments are in the gist.

| # | Mode | Stock Avg (Min–Max) | Unlocked Avg (Min–Max) | Ratio |
|---:|---|---:|---:|---:|
| 1 | DLSS off, RT off | 42.76 (35.08–51.39) | 59.28 (48.54–72.13) | **×1.39** |
| 2 | DLSS Balanced + CNN, RT off | 44.72 (37.87–52.26) | 85.51 (67.71–109.10) | **×1.91** |
| 3 | DLSS Balanced + CNN, RT Medium | 18.04 (13.36–24.60) | 32.39 (22.57–43.71) | **×1.80** |
| 4 | DLSS Balanced + Transformer2, RT off | 20.19 (18.43–21.84) | 71.39 (58.61–88.11) | **×3.54** |
| 5 | DLSS Balanced + Transformer2, RT Medium | 11.87 (9.89–14.28) | 32.41 (26.98–41.01) | **×2.73** |

Observations:
- DLSS alone on stock gives only +5% (42.76 → 44.72) while GPU power drops 86 → 70 W — the benchmark is CPU-bound at ~45 fps on the i5-9400F there. On the unlocked boot DLSS gives +44% (59.3 → 85.5) and ×1.91 vs stock — the Tensor path is clearly alive.
- Transformer2 is dramatic: stock 20.2 fps RT off / 11.9 fps with RT (59–67 W — dead tensor path), unlocked 71.4 (×3.54) / 32.4 (×2.73). On unlocked, CNN vs T2 gap is only −16% (85.5 → 71.4) vs −55% stock (44.7 → 20.2).
- RT Medium fills the 4 GB VRAM in both states (3.96–4.00 GiB) and temps stay 58–67 °C; at 36 SM the 90 W cap pulls clocks down 9–12% (1922–1935 → 1667–1766 MHz), yet scaling remains ×1.8–2.7.
- MangoHud CSV averages (time-weighted over benchmark windows) agree with the game's own Avg within 1–2%.

Caveats: single card, one run per mode, built-in benchmark (not manual gameplay), no S3/S4. Ten result-screen captures exist for all runs (1–5 stock, 6–10 unlocked) if useful.

Report, CSV segments and per-run notes: https://gist.github.com/ZuzeTt/e108f12614ed60b9679f5caeca0c65cf



### Result screenshots (in-game benchmark result screens)

Runs 1–5 = stock (14 SM), runs 6–10 = unlocked (36 SM). Files are also in the gist (`screenshot-run*.{avif,jpg}`).

<details>
<summary>Click to expand — screenshots 1–10</summary>

**1. Stock (14 SM) — DLSS off, RT off — 42.76 avg**

![run 1](https://gist.githubusercontent.com/ZuzeTt/e108f12614ed60b9679f5caeca0c65cf/raw/ea23b60154b28fe7deeb2a5154ce2212eb07b8b2/screenshot-run1-stock.avif)

**2. Stock (14 SM) — DLSS Balanced + CNN, RT off — 44.72 avg**

![run 2](https://gist.githubusercontent.com/ZuzeTt/e108f12614ed60b9679f5caeca0c65cf/raw/ea23b60154b28fe7deeb2a5154ce2212eb07b8b2/screenshot-run2-stock.avif)

**3. Stock (14 SM) — DLSS Balanced + CNN, RT Medium — 18.04 avg**

![run 3](https://gist.githubusercontent.com/ZuzeTt/e108f12614ed60b9679f5caeca0c65cf/raw/ea23b60154b28fe7deeb2a5154ce2212eb07b8b2/screenshot-run3-stock.jpg)

**4. Stock (14 SM) — DLSS Balanced + Transformer2, RT off — 20.19 avg**

![run 4](https://gist.githubusercontent.com/ZuzeTt/e108f12614ed60b9679f5caeca0c65cf/raw/ea23b60154b28fe7deeb2a5154ce2212eb07b8b2/screenshot-run4-stock.jpg)

**5. Stock (14 SM) — DLSS Balanced + Transformer2, RT Medium — 11.87 avg**

![run 5](https://gist.githubusercontent.com/ZuzeTt/e108f12614ed60b9679f5caeca0c65cf/raw/ea23b60154b28fe7deeb2a5154ce2212eb07b8b2/screenshot-run5-stock.jpg)

**6. Unlocked (36 SM) — DLSS off, RT off — 59.28 avg**

![run 6](https://gist.githubusercontent.com/ZuzeTt/e108f12614ed60b9679f5caeca0c65cf/raw/ea23b60154b28fe7deeb2a5154ce2212eb07b8b2/screenshot-run6-unlocked.avif)

**7. Unlocked (36 SM) — DLSS Balanced + CNN, RT off — 85.51 avg**

![run 7](https://gist.githubusercontent.com/ZuzeTt/e108f12614ed60b9679f5caeca0c65cf/raw/ea23b60154b28fe7deeb2a5154ce2212eb07b8b2/screenshot-run7-unlocked.avif)

**8. Unlocked (36 SM) — DLSS Balanced + CNN, RT Medium — 32.39 avg**

![run 8](https://gist.githubusercontent.com/ZuzeTt/e108f12614ed60b9679f5caeca0c65cf/raw/ea23b60154b28fe7deeb2a5154ce2212eb07b8b2/screenshot-run8-unlocked.jpg)

**9. Unlocked (36 SM) — DLSS Balanced + Transformer2, RT off — 71.39 avg**

![run 9](https://gist.githubusercontent.com/ZuzeTt/e108f12614ed60b9679f5caeca0c65cf/raw/ea23b60154b28fe7deeb2a5154ce2212eb07b8b2/screenshot-run9-unlocked.jpg)

**10. Unlocked (36 SM) — DLSS Balanced + Transformer2, RT Medium — 32.41 avg**

![run 10](https://gist.githubusercontent.com/ZuzeTt/e108f12614ed60b9679f5caeca0c65cf/raw/ea23b60154b28fe7deeb2a5154ce2212eb07b8b2/screenshot-run10-unlocked.jpg)

</details>

---

## Comment 8242004782 — @violet-dusk — 2026-12-31T02:37:01Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449#issuecomment-8242004782

For GTX 16 series cards that happen to use TU10x cores, this project can not only unlock additional TPCs but also enable the Tensor Cores and RT Cores that were originally completely disabled. That is truly crazy. I think this is even crazier than unlocking the full cores on the GA102-based 3070 Ti and the AD102-based 4070 Ti Super (if future projects can support it lol), because it upgrades a GTX card that originally did not support DLSS, hardware ray tracing, or the full DX12 Ultimate feature set into an RTX card with hardware support for DLSS, ray tracing, and the full DX12 Ultimate feature set.

Unfortunately, though, after a quick check, I found that it seems only certain GTX 1650s use this special TU106-125 core variant, while other models such as the GTX 1660 Super still use only TU11x cores; otherwise something even more interesting might have happened.

---
