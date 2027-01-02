# nv-uefi-unlocker: Revert Gimpvidia's limit · [FAQ](docs/faq.en.md) · [Documentation](docs/README.en.md) · [Wiki](https://github.com/physicsdolphin/nv-uefi-unlocker/wiki)

## UPDATE: 2027-01-02 Pascal TPC core unlock (GeForce 10-series tested; GP104 whole-GPC release; GP102 unlocks to TITAN XP (GTX 1080 Ti 28→30 SM, tested); full release for all 10-series/Pascal dies incl. MX150/GP108, P104-100, P100; untested SKUs pending physical validation) (Principle: https://aajax.top/2027/01/02/AGhostInTheFuseBox/)
## UPDATE: 2026/12/31 UTC+8 GTX 1650 (TU106 build `1f0a`) unlocks to a full TU106: 14→36 SM (**+157% CUDA cores**), 7→18 TPC, 3/3 GPC; the Tensor/RT arrays come back with the SMs and the Tensor path goes from dead to alive (HMMA 0.79→45.41/61.43 TFLOPS; Cyberpunk DLSS/RT ×1.39–3.54) — a GTX becomes RTX! ([#449](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449))
## UPDATE: 2026/12/29 UTC+8 The TPC-Unlock Championship officially kicks off today! (Full support for the 16/20/40 series — try your luck in the silicon lottery!)
## UPDATE: 2026/11/12 UTC+8 Bro, how did you even revert Jensen's title too??!!
## UPDATE: 2026/11/24 UTC+8 Turns out writing 0x88888888 to Jensen makes him resign — writing 0x00000000 gets him back

[中文](README.md) | [English](README.en.md) | [Türkçe](README.tr.md) | [Русский](README.ru.md)

**Your core-castrated GeForce runs AI at half speed — this fixes it before the driver even loads.**

## **["U SAY WHAT? — Gimpvidia's limit can be reverted???"](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html)**

> New here? Start from the [Wiki navigation](https://github.com/physicsdolphin/nv-uefi-unlocker/wiki): install entry, per-model GPU lookup ([GPU-Lookup](https://github.com/physicsdolphin/nv-uefi-unlocker/wiki/GPU-Lookup)), troubleshooting and the glossary all live there.

[![version](https://img.shields.io/badge/version-2.3.0--rc8-brightgreen)](https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.3.0-rc8)
[![GeForce](https://img.shields.io/badge/GeForce-GTX%2016%20%7C%20RTX%2020%2F30%2F40-green)](docs/compatibility.en.md)
[![platform](https://img.shields.io/badge/platform-UEFI%20pre%20driver%20%7C%20Win%20%2F%20Linux%20%2F%20Hackintosh-blue)](docs/faq.en.md)
[![license](https://img.shields.io/badge/license-GPL--2.0-blue)](LICENSE)
[![stars](https://img.shields.io/github/stars/physicsdolphin/nv-uefi-unlocker?label=stars&color=yellow)](https://github.com/physicsdolphin/nv-uefi-unlocker/stargazers)

## Agent-assisted deployment

Hand the [agent deployment guide](AGENTS.deploy.md) to your agent, or copy this request directly:

> Follow https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/AGENTS.deploy.md to install nv-uefi-unlocker and set it up to unlock my GPU.

> **Note**: We have seen community feedback that some AI models such as Claude and Codex may refuse parts of the assistance for safety reasons; this is normal. We recommend using models with lower review strictness such as Antigravity, Kimi, GLM, DeepSeek, and Qwen, or a locally deployed model.

## A UEFI pre-driver NVIDIA GPU unlocker for the GTX 16 + RTX 20 + RTX 30 + RTX 40 series ##

Unlock your NVIDIA GPU’s Tensor compute performance. Boot from a USB stick, unlock, and continue into Windows, Linux, or any other operating system. No VBIOS flashing is needed; powering off clears the unlock.

**Read first → [the FAQ](docs/faq.en.md)** (USB file layout / relock and sleep / Thunderbolt and eGPU / Secure Boot / safety - most operational questions already have answers there; for the background concepts see [what are UEFI / DXE / chain loading](docs/faq.en.md#uefi-primer))

[Watch the project trailer ↗](https://www.bilibili.com/video/BV1d6xN66ECM/) (Simplified Chinese)
[Official videos: tool overview ↗](https://www.youtube.com/watch?v=y11Pluqoqhg) · [full unedited walkthrough ↗](https://www.youtube.com/watch?v=hrw1KBTM1EQ)

**Measured up to ~2.6× FP16 / BF16 / TF32 tensor throughput · FP8 up to ~1.9× · +14–75% image / video generation · up to +94% DirectML inference kernels · LLM inference prefill up to +19% (decode +5%) · no VBIOS flashing, cleared by power-off** (per-board data in the [compatibility matrix](docs/compatibility.en.md); gains are bounded by power limits and precision paths — the LLM row is a dual-GPU MoE end-to-end measurement, not a microbenchmark extrapolation)

[![Unlock capability table](docs/tools/unlock-capability.en.png)](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html?page=unlock&lang=en)

*Unlock capability table — [open the interactive version](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html?page=unlock&lang=en): issue / discussion core-unlock records plus isomorphic workstation cards, enumerating possible SM counts at TPC granularity (bold = observed) with bars showing stock → possible maximum.*

[![Theoretical post-unlock ceiling chart](docs/tools/tflops-ceiling.en.svg)](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html)

*Theoretical post-unlock ceiling chart (FP16 · desktop) — [open the interactive version](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html): five precision tabs (FP32/TF32/FP16/BF16/FP8), the full GTX 9 – RTX 50 desktop / laptop / pro / mobile-workstation / mining / datacenter lineup, a toggle for as-shipped values; [`?k=fp8`](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html?k=fp8) deep-links a precision. This is a theoretical yardstick and differs from the measured figures above; see [the theoretical uplift analysis](docs/theoretical-uplift.en.md).*

## Compatibility at a glance

> Unlock compatibility table: what each generation can unlock and where the boundaries still are (all four families cover laptops and desktops). Per-card evidence and limitations live in the [full compatibility matrix](docs/compatibility.en.md).

| Series · family | Compute rate (SM / Tensor) | Core unlock (SM / TPC / GPC) | Quadro hardware graphics | ReBAR / large BAR1 |
| --- | --- | --- | --- | --- |
| **GTX 16**<br>Turing TU116/TU117<br>(incl. CMP 30HX)<br>exception: TU106 GTX 1650<br>`1f0a` | ✅ Volatile fuse-shadow clear of `OPT_SM_SPEED_SELECT_*` (readback proven; measured throughput gain pending benchmark) | ✅ `tpc_unlock` recovers healthy `[OFF]` TPCs (GTX 1650 14→16 SM; 1650 SUPER 20→24 SM); whole-GPC two-pass `gpc_unlock` is a candidate; **TU106-based GTX 1650 `1f0a` succeeded: rc7 whole-GPC0 + all TPCs revived 14→36 SM (+157% CUDA cores), Tensor/RT arrays restored with the full TU106 (GTX→RTX capability), [#449]** | ❌ Not supported (standard flow skips it) | ✅ Loader XVE pair (Turing ReBAR, `rebar = auto`) |
| **RTX 20**<br>Turing TU102/104/106<br>(incl. CMP 40HX/50HX) | ✅ FEAT `SS0/SS1`: FP16·FP32acc tensor half-rate lifted (up to ~2×) | ✅ `tpc_unlock` (2080 Ti 34→36 TPC / 68→72 SM; 2060 Mobile 30→34 SM); ✅ whole-GPC two-pass FLR `gpc_unlock` (RTX 2060 30→44 SM first proof; other TU102/TU106 per-card candidates, non-FLR cards excluded) | ✅ Default ON (RTX 2070 OpenGL paths 26–36×) | ✅ Loader XVE pair, BAR1 up to 64 GiB |
| **RTX 30**<br>Ampere GA10x<br>(incl. CMP 90HX) | ✅ FEAT `SS0/SS1`: FP16/BF16/TF32 half-rate lifted (up to ~2×) | ❌ Not recoverable today (DSOV blocks Row-0/1 re-sense; GA102 experimental arm has no silicon success, field readback is `ResenseBlocked`) | ✅ Default ON (3080 Ti FE 27.95×, etc.) | ✅ Native ReBAR; loader can place/expand the window |
| **RTX 40**<br>Ada AD10x | ✅ FEAT `SS0/SS1`: FP16/BF16/TF32/FP8 half-rate lifted (up to ~2×) | ⚠️ Plain `[REC]` cuts only: in-OS `ssdiag --ovr-race` three-phase OVR revival (4050 20→24 SM, 4080 76→80 SM, 4090 128→130 SM, etc.); `tpc_unlock`/whole-GPC not applicable | ✅ Default ON (same register path as 30 series; Ada silicon verification pending) | ✅ Native ReBAR; reversed-order XVE pair after the unlock transaction (4090 48G can try the 64 GiB tier when the platform window allows) |
| **Pascal**<br>GP100/102/104/106<br>GP107/GP108<br>GTX 10-series / Quadro / Tesla P<br>`--pascal-unlock` | ❌ (no FEAT rate clamp on Pascal) | ✅ **Tested** (GeForce 10-series): volatile Row 0/1 zero-sense + PMU DEVINIT replay unlocks TPCs (GTX 1080 Ti 28→30 SM, GTX 1060 3GB 9→10 SM, GTX 1070 15→20 SM; 30/30 verified on an 8-card 10-series server); GP104 also supports self-consistent whole-GPC/PES/CP release, and Quadro P4000 reaches 20 SM + 2 NVENC via two-pass Host XVE SW_RESET (automated in replay/full); Windows image delivery also supports nvoc-format `romOverride00..FF` fragments (experimental, single-pass). **Since 2027-01-02 every `10de` ID on a Pascal die (GP100/102/104/106/107/108) is allowed, including MX150/GP108, P104-100 1b87, P106, and P100; physical zero-sense validation is still pending for untested SKUs.** Reference cards and boundaries in [Pascal docs](docs/pascal-gp106-unlock.md) | ◐ Pending (FECS Quadro override has Linux evidence) | ❌ No ReBAR |
| **Volta / Maxwell 2**<br>GV100 / GM20x | ❌ | 🟡 **Theoretical**: same BIP3/DEVINIT structure (Volta read-only scans archived #649/#666; Maxwell 2 GM20x uses the `gm200_devinit_post` PMU DEVINIT path, fuse map pending audit); TPC unlock awaiting hardware | ❌ | ❌ |
| Maxwell 1 / Kepler and older<br>GA100 / Hopper / RTX 50 | ❌ | ❌ | ❌ | — |

**Table notes**

- **Special note for the TU106-based GTX 1650 `1f0a`**: it carries the GTX 16 brand but uses the RTX 20-series **TU106 die**. rc7 `gpc_unlock=all-off` + `tpc_unlock=all-off` revives the whole GPC0 row plus 5 extra TPCs (14→36 SM, **+157% CUDA cores**, 3/3 GPC, 0 cuts); the per-SM Tensor arrays and 1 RT core per SM come back with the SMs, giving a consumer GTX card full Tensor/RT hardware capability for the first time (stock Tensor path is effectively dead: HMMA 0.79 TFLOPS, FP16 3.3× slower than FP32; unlocked HMMA 45–61 TFLOPS, Cyberpunk DLSS Transformer2 20.19→71.39 fps, RT Medium 11.87→32.41 fps). The card still identifies as a 4 GB / 90 W `10de:1f0a` GTX 1650; only TU106-based 1650 SKUs have this hidden hardware, and TU116/TU117 really lack RT/Tensor cores ([#449](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449)). **Driver-stack note**: unlocking this particular model currently appears to require the GSP driver mode — on the legacy stack (`EnableGpuFirmware=0`) Windows raises Code 43. That does not mean all Turing cards require GSP (legacy operation has been validated in-system on the TU106 bench, an RTX 2070 — see the Turing driver-stack notes below), and Code 43 does not mean this card cannot be unlocked.

- **Special note for the RTX 3050A Laptop `28e3`**: it carries the RTX 30 brand but uses the **Ada AD107 die** (14 SM / 1792 CUDA, 24 SM full die; the RTX 3050A is not GA10x); the standard rate / Quadro / ReBAR paths use the Ada `ad102` asset family. The [#491](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/491) read-only TPC scan shows GPC0's whole group disabled by OPT/DEF/CP (`OPT_GPC_DISABLE=OPT_GPC_DEFECTIVE=GPC_DISABLE_CP=1`) plus GPC1.TPC2 DEF/CP, 0 RECONF, 0 fuse/OFF and 5 protected DEF → **no core-unlock candidate** (Ada `--ovr-race` only cancels plain `[REC]`, so it does not apply). Evidence: [issue491-3050a-28e3-ad107-readonly-1231](docs/evidence/issue491-3050a-28e3-ad107-readonly-1231/README.md).

- Every unlock state is volatile, replayed by the loader on each boot and cleared by a full power-off. `tpc_unlock`/`gpc_unlock` and ReBAR topology changes are incompatible with S3 (S3 resume bypasses the loader) — use S4 or a cold boot.
- Compute rate: on 20/30/40 series the unlock lifts the factory-half-rate FP32-accumulate tensor paths; FP16 (FP16acc) / INT8 / INT16 / INT32 / FP32 / FP64 are full-rate from the factory and are not unlock targets. CMP mining cards additionally carry ÷32 clamps on all paths (32× ceiling).
- Core unlock recovers only healthy `[OFF]` TPCs and preserves factory `[DEF]`/DISABLE_CP; forcing `[DEF]` crashes the driver or raises illegal-address errors (see the [Turing TPC unlock matrix](docs/turing-tpc-unlock-matrix.md)). Ada OVR is run in-OS by `ssdiag --ovr-race` (Linux `diag-unlock.py --ovr-race`; steps in the [FAQ](docs/faq.en.md#ovr-linux)) inside the driver-enable window, and only cancels plain `[REC]` cuts; `[OPT]`/`[DEF]`/whole-GPC disables are not recoverable.
- The 16-series standard flow = four-gate 64 KB golden + volatile fuse-shadow Row-0/1 re-sense + clean post-Gen3 FLR (four gates stay OPEN; Windows acceptance proven by downstream cmp30hx-unlocker), also clearing the three Gen3-disable shadows and applying the XVE/XP Gen3 policy/TLS. CMP 40HX's separate Gen3 stage is default-OFF and offline-only (+2 SM/TPC extension deferred), and CMP 50HX Gen2 is research-tier.
- Quadro override is default ON (20/30/40 series; 16 series skips it) and only affects specific hardware paths such as `GL_LINE_SMOOTH`, `GL_LIGHT_MODEL_TWO_SIDE` and CAD wireframe (~26–39×), not general compute; disable it with `quadro = false` or `\tx-no-quadro.txt`.
- Pascal unlock runs in the host OS via `ssdiag --pascal-unlock` / `diag-unlock.py --pascal-unlock` (volatile Row 0/1 zero-sense + PMU DEVINIT replay; no EFI loader track; reset/power-cycle restores stock). Since 2027-01-02 the device-ID allowlist is gone: all Pascal dies are allowed (all 10-series SKUs, MX150/GP108, P104-100, P106, P100, etc.; non-Pascal dies are refused); reference cards and boundaries in the [Pascal docs](docs/pascal-gp106-unlock.md). GP104 supports whole-GPC/PES/CP release (CP subsets allowed, fail-closed payload capacity), P4000 (`1bb1`, requires `--pascal-force-multi-tpc`) automates NVENC two-pass in replay/full (109+60 B payloads, stage1 readback, preserving Host XVE SW_RESET verification), Windows `--pascal-delivery romoverride` provides nvoc-format fragment chains (experimental, single-pass, backup/restore/chain readback), P100/GP100 and GP108 physical zero-sense validation is still pending (P100 requires `--pascal-force-multi-tpc`; read-only `0x211f8` shadow policy), and `OPT_*_DEFECTIVE=0` is not a health proof.
- Volta (GV100) and Maxwell 2 (GM20x) are theoretical support: same BIP3/DEVINIT structure, not yet hardware-audited; only read-only scans / RAW `--fuse-window` are available. Unsupported families: Maxwell 1 / Kepler and older / GA100 / Hopper / RTX 50 (Blackwell has no SEC2 segment in its boot chain, so no carrier exists).

## Community success reports and reproductions

The **hardware/model groups** below let you scan straight for your own card name and see whether a success precedent exists (you may not know the PCI ID or chip codename up front!). Sources are partly the [video comment section](https://www.bilibili.com/video/BV1d6xN66ECM/), partly the [community validation archive](docs/community-reports.md); the comment-section portion consists of viewer reports — some viewers may be unable to access GitHub due to related restrictions, so we helped collect and share their results. Where a model has several reports, the most informative one is kept. Current support and known limitations remain in the full [compatibility matrix](docs/compatibility.en.md).

The table distinguishes before/after measurements, post-unlock-only screenshots and text-only reports. Benchmark gains are not application gains; reports involving overclocking or different power settings are marked accordingly.

| Reported hardware | Community report / conditions | Sources |
| --- | --- | --- |
| RTX 2050 Laptop 4GB | Full EFI chain passes and Windows-side ssdiag reports UNLOCKED (PLM open, SS overrides live); preliminary PyTorch peaks FP16 25.13 / BF16 25.33 TFLOPS, no strict locked-state A/B yet | [#142](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/142) |
| RTX 3050 Laptop 6GB (MUXless) | Second in-OS model of the GA107 family: v2.1.10 full chain and Windows ssdiag `UNLOCKED`; same-machine A/B FP16 16.03 → 29.14 (**+82%**), BF16 +75%, TF32 +72%, both FP32 controls flat; **survives driver init but S3/S5 clear it** - hybrid laptops should expect a per-boot replay | [#188](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/188) |
| RTX 3050 Laptop 4GB (dGPU-direct) | First complete closure of `25a2` (75 W cap): full chain plus same-boot ssdiag `UNLOCKED`/canary intact/both D0; same-machine A/B TF32 1.76x (2.03x per GHz), BF16 1.77x, FP16 1.44–1.51x, FP32 control 1.00x; the new console-rebind NOT_FOUND deviation does not affect the unlock | [#236](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/236) |
| GTX 1650 / 1660 SUPER / CMP 30HX (TU117/TU116) | GTX 16 and CMP 30HX now use the standard TU11x route: four-gate 64 KB golden + volatile fuse-shadow Row-0/1 re-sense + clean post-Gen3 FLR (all four gates stay OPEN; ReBAR and 20-series-standard `tpc_unlock` available). Windows acceptance is field-proven by downstream [cmp30hx-unlocker](https://github.com/rommel193911-sudo/cmp30hx-unlocker); mainline's `1f82` placement proof and `21c4` EFI/in-OS records are in [#151](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/151)/[#280](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/280), with per-card field records accumulating | [#151](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/151) · [#280](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/280) |
| RTX 2060 12GB | Passes after the fix; six single-variable rounds and offline PROM analysis placed staging exactly on the 4 GiB boundary (no performance numbers) | [#89](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/89) |
| RTX 2060 Super 8GB | Full chain passes ([#12](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/12)); same-die `1f06` second machine (Z390, 617.42/GSP 615.78.05) stays `UNLOCKED` through 12 min in-OS + a heavy ComfyUI diffusion run (1024²/30 steps) with 0 TDRs: 55 s → 33 s/image ≈ **1.67x** ([#99](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/99)) | [#12](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/12) · [#99](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/99) |
| RTX 2070 Laptop 8GB | Passes on v2.1.3; first Turing laptop success, and its cross-chip signature drove the >4G allocation fix (no performance numbers) | [#16](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/16) |
| RTX 2070 8GB (developer's own test) | Full chain passes (FWSEC → BOOT_DIRECT booter → PLM open → SS0/SS1 readback); FP32-accumulate GEMM 36 → 60–63 TFLOPS (+67–75%), GSP mode required at the time (no longer mandatory under small-WPR) | [final result](docs/evidence/m3-tu106/host-and-final-result.md) |
| RTX 2070 Super Max-Q (laptop) | First `1ed1` in-OS: same-stick two-round A/B - the default HIGH staging always ends 0x89, `\tx-low-staging.txt` turns it green; PyTorch FP16 26.63 → 35.15 TFLOPS (**+32%**), FP32 control flat; `UNLOCKED` under the Linux proprietary driver | [#191](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/191) |
| RTX 2070 SUPER 8GB (desktop) | `1e84`: ssdiag `UNLOCKED (override values live)` + a Forge Neo Qwen-Image 1024² end-to-end run (215 W 169.4 s / 219 W 134.8 s, informal); follow-up record FP16 56.06 TFLOPS at PCIe x16 (an earlier x8 attempt was bandwidth-limited); no locked-state A/B | [D#174](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/174) · [D#197](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/197) |
| RTX 2080 8GB | Passes after the v2.1.8 fix; reporter pinned 0x91 with eight single-variable rounds and a bitwise diff against a working machine (no performance numbers) | [#62](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/62) |
| RTX 2080 Super 8GB | Retest passes after the 0x91 fix: 46 → 68 TFLOPS (+47.8%); first success in that fix chain | [#14](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/14) |
| RTX 2080 Ti | Exact A/B on one card: FP16 (FP32 accumulate) sustained 58.70 → 94.97 TFLOPS (+62%), FLOP/clk ×1.80, 60 s soak with 30,287 GEMMs and zero stalls, no TDR/WHEA; FP32/INT8/bandwidth unchanged (300 W cap, GSP on) | [#125](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/125) |
| RTX 2080 Ti 22GB factory mod (PEX88000 switch) | v2.1.12-rc3, GSP mode, zero markers; downstream of a switch (Gen3 x8) the EFI chain is fully green with STAGING-FALLBACK untriggered, same-boot ssdiag `UNLOCKED` (PLM open, canary intact, both D0); cross-boot A/B FP16 56.11 → 86.27 (**1.54x**, 2.07x per clock), all controls flat, 0.344 TF/W; first rc3 Turing field proof. 260 W cap, S3/S4 untested | [#240](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/240) |
| RTX 3060 12GB | v2.1.11 on an iGPU-less H610M; after a 30 s zero-write negative control the chain is fully green (PLM ~14.6 ms, survives POST-FLR, canary intact, POST-GOP gate held); range-style A/B against two independent stock baselines: FP16 1.63–1.76x, BF16 1.80–1.94x, TF32 2.05–2.10x, both FP32 controls flat. **Readback unverified** (pending elevated ssdiag); 113 descriptors, far below the winload 1024 pool | [#238](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/238) |
| RTX 3060 Ti (Lenovo OEM desktop) | First per-precision locked-state A/B: FP16 30.25 → 56.41 (1.86x, 1.96x per clock), BF16 1.84x, TF32 1.85x, FP32 SIMT control flat at 0.95–1.01x; the locked state sits at 46.7% of theoretical peak - a direct confirmation that the clamp is exactly one half. Also: v2.1.0 full chain (PLM flip readback, Inno3D Ice Dragon VBIOS cross-flashed) | [#199](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/199) · [#11](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/11) |
| RTX 3070 8GB (desktop) | First `2488` field unit, official v2.1.11, no overclock; EFI chain fully green (claim guard resolves the race, survives POST-FLR, canary intact, shadow-ROM rebuild verified) with the full loader.log archived; CLPeak FP16 43.3 → 88.1 / BF16 43.3 → 90.5 TFLOPS; no in-OS readback | [D#234](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/234) |
| RTX 3070 16GB (Dell OEM modded card) | EFI chain fully green with every readback on the log (PLM flip, SS0/SS1, selectors surviving FLR, native-GOP rebuild); same-machine four-precision A/B: FP16 +79.9%, BF16 +78.8%, TF32 +81.2%, FP32 control +3.9% flat; unlocked SM clocks are *lower* = the emission-rate fingerprint. Card-side prerequisite: **the power mode must be "performance-preferred", otherwise a black screen**; no in-OS readback | [#232](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/232) |
| RTX 3070 Ti (desktop) | v2.1.10 full chain and **retained in Windows** (ssdiag readback: gate open, SS live); same-script A/B: FP16 33.69 → 71.99 (**2.14x**), BF16 2.09x, TF32 2.20x, FP32/bandwidth controls flat - a desktop data point for the factory-clamped GA10x TF32 | [#194](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/194) |
| RTX 3070 Laptop 8GB | FP16 42.05 → 82.06 TFLOPS; 150W VBIOS and overclocked setup | [S12](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318487921761&comment_secondary_id=318487921761) · [screenshots](docs/community-success.md#s12) |
| RTX 3070 Ti Laptop | WMMA FP16 45.51 → 88.84 TFLOPS; cuBLAS FP16 largely unchanged | [S36](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322484248128&comment_secondary_id=322484248128) |
| RTX 3080 10GB | First `2206` bare-metal Linux: full chain plus in-OS diag `UNLOCKED` held for ≥1.5 h; same-session zero-write negative control and same-boot A/B 60.42 → 106.89 TFLOPS (**1.77x**, 2.05x per SM clock, 99.67 at 280 W), 340 W; no ssdiag readback, sleep untested | [#230](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/230) |
| RTX 3080 12G LHR | Cleanest same-shape A/B of the FP32-accumulate limiter removal (8192³ at a fixed SM 1740 MHz): FP16-accum 114.37 / FP32-accum 111.06 TFLOPS, ratio 0.971 (~57 if the limiter were live); 936 FLOP/clk/SM = 91% of the architecture's 1024, stock 350 W wall, no OC | [D#227](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/227) |
| RTX 3080 20G | **First complete closure with Secure Boot on** (shim + self-signed MOK, hand-patched `.sbat`): TF32 1.84–1.87x, FP16/BF16 1.65–1.74x, FP32 flat, video pipeline end-to-end -30.0% with **byte-identical output**; BF16 GEMM 65 → 110–113 (275 W cap) | [#210](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/210) |
| RTX 3080 Laptop | Reports success and ~33% higher BF16; no absolute before/after values | [S18](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318503929089&comment_secondary_id=318523189905) |
| RTX 3080 Ti Laptop | v2.1.0 success report; another reports BF16 45 → 72 TFLOPS with overclocking also mentioned | [S04](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322101380288&comment_secondary_id=322138152256) · [S09](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322187811968&comment_secondary_id=322187811968) |
| RTX 3080 Ti 20G (native Tongde) | Unlock succeeds; device ID/VBIOS pending (native Tongde is not necessarily ES — could be a repaired card or ES bare die; no performance numbers) | [community archive](docs/community-reports.md) |
| RTX 3080 Ti (desktop, B850) | Three same-seed PNG pairs byte-identical: ComfyUI Krea 2 Turbo INT8 warm run 43.31 → 38.87 s (**-10.3%**), KSampler -15.0%; first B850 platform. Application tier only - no EFI log/readback, tool version unrecorded | [#231](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/231) |
| RTX 3090 | Headless four-GPU server (ASUS C621E + truncated BMC): transaction 4/4 green (PLM ~72 ms, SS write/read, survives POST-FLR, canary intact); the post-handoff bootmgr/grub black screen was concluded as GOP handle order, fixed by `673b8b9` and default-ON in rc3, with `\tx-gop-no-reorder.txt` as the exit | [#228](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/228) |
| RTX 3090 20GB OEM (reporter label) | FP16 77.36 → 115.20 TFLOPS; reporter also notes unlock loss after sleep/resume | [S46](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322654906480&comment_secondary_id=322654906480) · [screenshots](docs/community-success.md#s46) |
| RTX 3090 Ti | v2.1.10 marker-free full chain plus an **output-hash-level A/B** (SM 1440 → 1015 MHz doing more work at the same power): BF16 **1.66x**, TF32 +58% / FP16 +44% at 273 W undervolt, 300 s steady-state +38%; HWiNFO shows nothing running hotter after the unlock. Also: H3 INT8 workflow at the same 418.5W, total 123.47 → 108.08 s/item | [#195](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/195) · [S25](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322309028240&comment_secondary_id=322309028240) · [screenshots](docs/community-success.md#s25) |
| RTX 4050 Laptop 6GB | Success report; post-unlock FP16 39.15 TFLOPS only, with overclock settings | [S34](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322434523792&comment_secondary_id=322434523792) · [screenshots](docs/community-success.md#s34) |
| RTX 4060 Laptop | v2.1.11, hybrid output, built-in ESP-typed partition (no USB stick): full chain plus ssdiag `UNLOCKED`/canary intact; A/B TF32 +81%, FP16 +77–84%, BF16 +78–87%, FP8 58.63 → 103.24 (**1.76x**), FP32 control -0.3% flat; runtime relock held for 12 min 6/6 samples via CUDA context keep-alive + ASPM off | [D#229](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/229) |
| RTX 4060 Ti 8GB | First 8GB `2803` data point: readback passes (PLM open, SS0/SS1, READOUT_1=0); cuBLAS 4096³ medians FP16 45.59 → 77.36 (+69.7%), BF16 45.64 → 77.74 (+70.3%), TF32 20.06 → 41.91 (+108.9%), FP32 control at noise level | [PR #87](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/87) |
| RTX 4060 Ti 16GB | Two reporters describe successful unlocks and faster generation, including ASUS B550M | [S05](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318384860033&comment_secondary_id=318425336033) · [S50](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318780355665&comment_secondary_id=318780355665) |
| RTX 4060 8GB (form factor unspecified) | MOSS Image, 1024×1536, 30 steps: ~240 → ~200 s | [S31](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318678373665&comment_secondary_id=318678373665) |
| RTX 4070 Laptop (`2860` · ASUS TUF F16) | FP16 N=4096: 33.296 → 64.005 TFLOPS; another success report; a `2860` same-boot EFI chain + ssdiag UNLOCKED (no A/B) | [S21](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322273213728&comment_secondary_id=322273213728) · [S39](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322525434896&comment_secondary_id=322525434896) · [#202](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/202) · [screenshots](docs/community-success.md#s21) |
| RTX 4070 desktop | FP16 61.99 → 76.32–87.82 TFLOPS (150W/200W conditions); generation 35 → 27 s | [S13](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322202417520&comment_secondary_id=322202417520) · [screenshots](docs/community-success.md#s13) |
| RTX 4070 (form factor unspecified) | Pony 1024²: 11.1 → 9.0 s; Wan2.2 5B / 49 frames: 96 → 78.2 s | [S44](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318864603793&comment_secondary_id=318864603793) |
| RTX 4070M mod | AD106 / 10de:2820; success after an update, FP16 40 → 70 (unit unspecified) | [S02](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322092618224&comment_secondary_id=322120397328) |
| RTX 4070 SUPER | After the bridge BME fix, replay/unlock passes and marker, SS0/SS1 and post-FLR exit readbacks are correct; cuBLAS 8192 medians over seven runs: FP16→FP32 accumulate 70.5 → 100.1, BF16 71.0 → 107.0, TF32 35.5 → 48.4, while FP16 accumulate and FP32 SIMT controls stay flat (220 W) | [#3](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/3#issuecomment-6434240012) |
| RTX 4070 Ti (ASUS TUF OC) | Local modified v2.1.9: full readback passes (POST-FLR verified, HANDOFF-OUT all correct); cuBLAS 8192³: FP16 80.35 → 137.97 (1.72×), BF16 80.44 → 144.13 (1.79×), FP32 control 1.01× | [Discussion #140](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/140) |
| RTX 4070 Ti SUPER | Includes an OS-side UNLOCKED screenshot; the 57.00 → 150.93 TFLOPS report also changed overclocking | [S07](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318434036593&comment_secondary_id=318434036593) · [S10](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322192703296&comment_secondary_id=322192703296) · [S23](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318588984337&comment_secondary_id=318588984337) · [S51](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318800216993&comment_secondary_id=318800216993) · [screenshots](docs/community-success.md#s23) |
| RTX 4080 Laptop | Reports FP16 ~57 → ~80 TFLOPS | [S08](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318467714081&comment_secondary_id=318467714081) |
| RTX 4080 16GB | Cold boot passes first try: WPR2 → marker → PLM flip → four writes → selector readback → selectors survive AON after FLR → bootmgfw handoff; two independent A/Bs FP16 4096³ 100.53 → 185.50/185.24 (1.85×), BF16 4096³ 100.37 → 192.18/189.44 (1.91×), FP32 control unchanged (340 W cap) | [#53](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/53) · [Discussion #72](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/72) |
| RTX 4080 SUPER | Reports success and ~1.85×; no application timing | [S24](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318597571313&comment_secondary_id=318597571313) |
| RTX 4080 SUPER 32GB mod | Includes dual GPUs on TRX40; BF16 107.1 → 191.1, prefill +16.4%/+19.1%, decode +5.5%. Also: the SUBSYS `8986` form gives FP16 1.81x / BF16 1.83x / TF32 1.58x (cross-boot comparison) and **keeps the unlock through driver init with HVCI on** | [S11](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318394280177&comment_secondary_id=318482856705) · [S32](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318683830785&comment_secondary_id=318683830785) · [S43](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322585313104&comment_secondary_id=322585313104) · [#204](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/204) · [context with incomplete test conditions](docs/community-success.md#s32) |
| RTX 4090 | Screenshot: TF32 79.4 → 148.5 (unit unspecified); reporter also describes ~15–20% faster MOSS BF16 | [S40](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322535665616&comment_secondary_id=322535665616) · [S45](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322634742704&comment_secondary_id=322634742704) · [screenshots](docs/community-success.md#s45) |
| RTX 4090 Laptop (`2757`, BIOS dGPU-direct) | v2.1.5: two independent successes (reboot and cold power-off), HANDOFF booleans all correct plus ssdiag `UNLOCKED`, with a locked baseline from the same OS archived; same-script A/B BF16 1.53x, TF32 1.47x, FP32 1.000x control. v2.1.10/11 hang at the logo on this machine (preload now default-off); issue stays open | [#198](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/198) |
| RTX 5060 Ti 16GB (as display primary) | Blackwell `2d04` has no asset-family mapping and is safely skipped in a dual-GPU machine while the system stays normal (the secondary 4060 Ti passes the full chain); **not an unlock of the 5060 Ti itself**. Since [#168](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/168) ssdiag / diag-unlock / the EFI SAMPLE record its FEAT block and fuses (read-only; the gate is PL3-only and all 3 writes are dropped) — mechanism and exploration status in [docs/blackwell-gb20x-status.md](docs/blackwell-gb20x-status.md) | [#56](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/56) · [#168](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/168) |
| GTX 1080 Ti (old EFI-path negative control) | The three units were correctly skipped by the EFI loader (Pascal is not an EFI transaction target); Pascal is now supported in-OS via `--pascal-unlock`: GTX 1080 Ti 28→30 SM, 30/30 on an 8-card 10-series server — see [evidence](docs/evidence/gp102-1b06-30sm-ssdiag-0102/README.md) | [#69](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/69) · [evidence](docs/evidence/gp102-1b06-30sm-ssdiag-0102/README.md) |
| Tesla V100-SXM2-16GB (negative control) | Excluded via `tx-select-bdf.txt` on a dual-GPU machine; the target card unlocks normally | [Discussion #140](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/140) |
| Quadro P600 (display secondary) | Used as display secondary in an X99 machine without iGPU and correctly skipped with zero writes (negative control); the target 3060 12GB unlocks normally | [Discussion #131](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/131) |
| Quadro RTX 5000 | Listed by the reporter as a follow-up plan, no measurement yet | [S01](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318379087793&comment_secondary_id=318379087793) |

### Screenshot examples

Click an example for its source and conditions. [All 22 images from 15 reporters, with attribution and notes (Chinese)](docs/community-success.md) · [Source and SHA-256 index](docs/evidence/bilibili-2026-11-02/sources.json).

<table>
<tr>
<td align="center" valign="top" width="50%">
<b>RTX 3060 12GB</b><br>
<a href="docs/community-success.md#s30"><img src="docs/evidence/bilibili-2026-11-02/318661261937-1.png" width="420" alt="RTX 3060 12GB community report"></a><br>
<a href="docs/community-success.md#s30">original, source and conditions</a>
</td>
<td align="center" valign="top" width="50%">
<b>RTX 3080 10GB / UNLOCKED</b><br>
<a href="docs/community-success.md#s28"><img src="docs/evidence/bilibili-2026-11-02/322392362704-2.png" width="420" alt="RTX 3080 10GB / UNLOCKED community report"></a><br>
<a href="docs/community-success.md#s28">original, source and conditions</a>
</td>
</tr>
<tr>
<td align="center" valign="top" width="50%">
<b>RTX 4060 Laptop</b><br>
<a href="docs/community-success.md#s16"><img src="docs/evidence/bilibili-2026-11-02/318513166865-1.png" width="420" alt="RTX 4060 Laptop community report"></a><br>
<a href="docs/community-success.md#s16">original, source and conditions</a>
</td>
<td align="center" valign="top" width="50%">
<b>RTX 4070 Laptop</b><br>
<a href="docs/community-success.md#s21"><img src="docs/evidence/bilibili-2026-11-02/322273213728-1.png" width="420" alt="RTX 4070 Laptop community report"></a><br>
<a href="docs/community-success.md#s21">original, source and conditions</a>
</td>
</tr>
</table>

## Field cases

Beyond the matrix, these closed cases show the engineering depth behind the tool — each with full logs and an evidence chain:

- **Compute-class P8 lock from a modded VBIOS ([#90](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/90))**: a 2080 Ti's EFI transaction was proven **successful at source level** by disassembling the booter to plain text — the real culprit behind the Windows-side black screen and low clocks was a kingpin-class extreme-testing BIOS flashed onto the card (special BIOS NVIDIA ships to OEM OC labs, with a separate P-state policy for compute workloads). The fingerprint: a `nvidia-smi` power reading far above the retail wall. Four misleading layers (a false-negative verdict line, a WHEA hardware red herring, clean stress tests, a shunt-resistance suspicion) were peeled one by one; the final blow came from years of hands-on card-modding experience recognizing that one number. → [full five-layer chain](docs/community-reports.en.md) · [mechanism open question](docs/open-questions.md)
- **The X99 + CSM handoff law ([#35](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/35)/[#61](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/61))**: "transaction green but Windows lands Code 12" survived four conclusion reversals before becoming the handoff console-ownership law — independent of the unlock, chip family and topology; CSM off fixes it. Later independently reproduced by an upstream (Zagitta) user on X99. → [the law](docs/faq.en.md#recovery)
- **Thunderbolt unlocks = low staging ([#74](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/74))**: pinned down the ≥4 GiB DMA unreachability three-death shape on TB platforms with single-variable proof on two machines and two implementations, which made sub-4 GB staging the v2.1.8 default (zero counterexamples since). → [forensics matrix](docs/tu10x-booter-0x91-matrix.md)

Per-precision theoretical uplift (simple classification; for the mechanism derivation, per-generation SM diagrams, and the stressor tool reconciliation see [theoretical uplift](docs/theoretical-uplift.en.md)):

| Precision | Execution unit | Shipped clamp (RTX 20–40) | Ceiling |
| --- | --- | --- | --- |
| FP16 · BF16 · TF32 (FP32-accumulate tensor paths) | gen-2–4 Tensor Cores | shipped at half rate | **2×** |
| FP8 (E4M3/E5M2) | gen-4 Tensor Cores (SM89+) | shipped at half rate | **2×** |
| FP16 (FP16acc) / INT8 / INT16 / INT32 / FP32 / FP64 | Tensor Cores / CUDA cores / FP64 units | none (factory full-rate) | 1× |

Real-world multiples are bounded by power limits, memory bandwidth, and per-die binning (typically 1.5–2×, approaching 2× when clock-normalized); CMP mining cards are the exception (÷32 clamps across all paths, 32× ceiling).

[Full compatibility matrix and field results](docs/compatibility.en.md) (incl. 4090M 2757 / Alienware m18 R1 ~2x) · [FAQ](docs/faq.en.md)

## Get started

### 1. Get the tools and check prerequisites

Download and extract a package from [Releases](https://github.com/physicsdolphin/nv-uefi-unlocker/releases). NVIDIA firmware is not bundled; the setup script downloads the specified versions, verifies them and generates the required files.

Prepare a FAT32 USB stick and back up its files. The target must boot in UEFI mode, with Secure Boot disabled or a self-signed EFI certificate trusted (for Secure Boot on, see the [FAQ Secure Boot section](docs/faq.en.md#secureboot), including the `make-secureboot-cert` A/B/AB automation). On laptops, prefer dGPU-only display mode and choose **Restart** in the OS before entering the one-time boot menu.

**Turing users (RTX 20 / GTX 16):** since v2.2.0 the default small-WPR (960 KiB heap) **removes the old hard requirement for GSP mode** — on the TU106 bench (the 2070 is a display-output card), both the legacy stack (`EnableGpuFirmware=0`, `GSP Firmware: N/A`) and GSP-ON accepted the unlock end-state in-system (under legacy, all three terminals — stock / six-write pivot tail / pure pivot — work; on GSP use the pivot terminals, not the six-write stocktail); the earlier "legacy init TDR/Code 43" matrix was all produced under the big-WPR geometry (`wpr = big` in `tx.ini` is the regression control).

GSP remains the most field-validated recommended path. If you choose it, run this once in an administrator PowerShell on the target Windows machine and reboot; confirm GSP firmware is running before making the stick:

```powershell
.\enable-turing-unlock.ps1
```

Legacy users can skip this step. Linux Turing targets likewise no longer have a hard GSP-RM prerequisite under small-WPR (Cyridd's 40HX ran CPU-RM on Linux 610/615/620; this project's in-system legacy validation is on the TU106 Windows bench); still check [RTD3](docs/faq.en.md#linux) to prevent power loss from clearing the unlock after handoff.

### 2. Prepare the bootable USB stick

Run from the extracted package directory. With no `-Family` the script detects this machine's cards and builds exactly the families it finds. Building on another host: `40` for the 40 series, `30` for the 30 series, `20` for the 20 series, and `16` (`tu11x`, including CMP 30HX) for the 16 series. **When one machine holds cards from several generations, comma-list them** (`-Family 30,40` builds exactly those two without dragging unrelated assets; for a mix that includes GTX 16 use e.g. `-Family 16,30,40`). `-Family all` puts all four families (`tu10x,tu11x,ga102,ad102`) on one stick. A generation left off the stick is skipped at boot and named in `loader.log`. The maker probes for `BOOTX64.EFI` both next to itself and under its `EFI/BOOT/` subdirectory (release zips ship the latter layout, a repo checkout the former; if neither exists the error names both candidates).

For the 20-series TU10x family the maker can select either pinned golden: default `-Tu10xPayload all-gates` / `--tu10x-payload all-gates` (12 writes: SS0/SS1, Gen3/TPC/PMGR PLM gates and WPR2; required by `tpc_unlock`/`tpc_lock`), or `ss` for the conservative historical 2-write golden (`FEAT_PLM`+`WPR2_HI`, host writes SS0/SS1; no extra gates, and if armed with a TPC stage the loader refuses before any GPU transaction). The selection is recorded as `tu10x_payload` in `nvuu-stick.json`; the 40-series maker path has no such option and uses the fixed six-write default golden (`FEAT_PLM + XVE_PLM + RECONFIG_PLM + FEAT_PLM_0 + XVE_D4_PLM + XVE_D0_PLM`, SHA-256 `703f922c…`, FNV-1a32 `0xbb7366d9`, serving SS/OVR/XVE/ECC and SR-IOV unhide).

For the 30-series GA102 family the maker can select two pinned goldens: default `-Ga102Payload aon-all` / `--ga102-payload aon-all` (the 44-write PLM-only all-AON golden, SHA-256 `632b6828…`, FNV-1a32 `0x96010201`; the #686 fix removes the old 42-write image's hardcoded Quadro/SS0/SS1/witness writes, which was silicon-verified 2027-01-02 [#660](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/660), generated by `falcgen synth --family ga102 --gate aon-all` / `assets generate-ga102 --golden aon-all`): it opens the GA102 AON-surviving FEAT/XVE/XP3G/PTRIM/P2P/PMGR PLM gates only (44 gates; the six added FEAT-tail gates are 0x823b04 GFX_SPEED_SELECT, 0x823b08 KFUSE, 0x823b0c/0x823b10 GPC reshift, 0x823b18 MEMQUAL, and 0x823b1c SECURITY_MONITOR; 0x823b14 is stock-open and omitted); the loader writes SS0/SS1 and, when enabled, Quadro host-side behind the opened FEAT gate (so `quadro = false` stays authoritative), making the opt-in `ecc` / `rebar_cap` / `sriov` arms usable. It does **not** write the SR-IOV/ReBAR/ECC/row-remap values — those remain explicit `tx.ini` arms with PLM readback before use. The historical field-proven 1-write `2a0aa1f8…` golden remains selectable via `-Ga102Payload default` / `--ga102-payload default`. The pivot tail retains PR #479's cleanup (the last writer dynamically releases SE mutex 3 and exits cleanly at `0x81EE`); the 44-write PLM-only chain is pinned separately as SHA-256 `632b6828…`. The selection is recorded as `ga102_payload` in `nvuu-stick.json`.

Windows PowerShell:

```powershell
.\make-usbroot.ps1
```

Linux / WSL / Git Bash:

```bash
bash make-usbroot.sh
```

Windows requires PowerShell 5+; the Linux binary requires glibc ≥ 2.34 (for example, Ubuntu 22.04+ / Debian 12+). Initial generation needs internet access. Resolve download or verification failures without substituting another firmware version.

Files are generated in the local `usbroot/` directory, which already contains `EFI/BOOT/BOOTX64.EFI` and only the runtime-needed files. Copy the **contents** of `usbroot/` to the stick root (do not copy the directory itself as `U:\usbroot\`).

```text
USB stick (FAT32)
├── EFI/BOOT/BOOTX64.EFI
└── Firmware files (.bin files listed by the script)
```

Keep the generated `v67-*.bin` unlock file. [Full file list and purposes](docs/faq.en.md#usb).

**No-manual-copy install (optional)**: after generating, the script probes for EXISTING FAT32 partitions and asks whether to install in one click - an internal disk's **non-boot** data FAT32 partition is offered as a persistent install (boot that volume only from the firmware's one-time boot menu afterwards, no stick needed; not every firmware lists internal FAT partitions - the stick remains the universal path), and a USB stick's FAT32 partition for the same copy. On a foreign target the install only appends files: identical files are skipped and a differing same-name file refuses the whole target with the list; an in-place upgrade (overwriting old files and pruning obsolete config/intermediates) is allowed only when a root `nvuu-stick.json` marks a previous nv-uefi-unlocker layout. No partition is ever created/resized/reformatted, the system ESP is never touched, and no NVRAM boot entry is written.

**Internal persistent-install caveats**: the files stay on the internal disk, so unplugging the USB stick does not restore stock - remove this tool's layout from that data partition (at least `EFI/BOOT/BOOTX64.EFI` and the root assets) when you are done; the FAT32 partition is normally readable/writable from the OS and has no integrity protection, so keep untrusted users/programs from changing it; firmware itself may auto-enumerate or remember the internal FAT volume as a boot entry (the tool never writes NVRAM, but cannot stop the firmware from doing so) - check the firmware boot menu/boot order after first boot and remove unwanted entries, and keep entering only through the one-time boot menu; back up data and confirm your BitLocker recovery key before shrinking a system volume or creating a partition yourself (the tool never touches partition tables). With no eligible target at all, the script prints how to prepare either route. For scripted runs use `-NoInstallPrompt` / `--no-install-prompt`, or `-InstallTo D:\` / `--install-to <mountpoint>` for an existing target.

Back up an existing `EFI/BOOT/BOOTX64.EFI` before replacing it. Do not copy into the system ESP or change the permanent boot order. See [USB files and options](docs/faq.en.md#usb) for file details, building on another host, GPU selection and advanced options.

Unsure about the machine or driver state? Run the read-only pre-flight first: `ssdiag-x86_64-windows.exe --inventory` on Windows (the separate release asset, no admin) or `python3 tools/diag-unlock.py --inventory` on Linux (no root). It prints the family admission verdict (IN-SCOPE/OUT-OF-SCOPE) plus known cautions (Secure Boot, Turing GSP mode, the relocking driver families) - and it is the no-lookups source of the hardware block an issue report asks for.

### 3. Boot and verify

1. Select the USB stick in the firmware’s one-time boot menu.
2. Press **Space or Enter** at the version screen. Any other key or 30 seconds without input aborts the transaction and returns to the OS bootloader. A temporary black screen or frozen frame on the target GPU is expected.
3. Wait for the automatic OS handoff. The log is `loader.log` at the stick root.
4. On Windows, run the `ssdiag-x86_64-windows.exe` that ships as its **own release asset** to check the in-OS state (it is no longer inside the zip - an unsigned host wrapping a kernel driver makes some engines flag the whole package, see [antivirus false positives](docs/faq.en.md#av-fp)), then compare performance using the same workload. On Linux, run `sudo python3 tools/diag-unlock.py` from a source checkout. See [verification and repair](docs/faq.en.md#ssdiag). Replay after each cold boot.

If picking the stick flashes and bounces back to the boot menu (or straight into the OS) with no `loader.log`, the EFI never executed - and nothing was written; usually `EFI/BOOT/BOOTX64.EFI` is missing or Secure Boot is still on. Work through [the no-boot checks](docs/faq.en.md#no-boot).

On STOP, a fault or a stuck black screen, **do not retry in the same session**. Fully power off, remove the stick and skip that one-time entry (for an internal persistent install boot the stock OS entry directly, or remove this tool's layout from that data partition first); follow the [recovery instructions](docs/faq.en.md#recovery).

Unlock log green but Windows will not start (`0xc000009a` Recovery screen)? The mechanism and the now-default fix are in [low memory at handoff](docs/handoff-lowmem.en.md).

Want to validate or deploy in stages ("read-only → agitate-only → real TX")? See the [staged transaction workflow](docs/staged-tx-workflow.en.md) (community practice; the resident internal-partition shape is not an official recommendation).

EFI transaction green but no unlock once the OS is up? **Read [why an unlocked card gets locked again once it reaches the OS](docs/faq.en.md#relock) before opening an issue** - most cases are a platform-side reset or power-removal event, not the driver countering us; that section has the triage, which log lines to copy, and what still helps.

## Build from source (optional)

Skip this section if you use a release package. Install Rust; choose the MSVC toolchain on Windows. From the repository root:

```text
rustup target add x86_64-unknown-uefi
cargo build --release
cargo efi-tx
```

The EFI program is generated at `target/x86_64-unknown-uefi/release/loader.efi`. Prepare the boot files with the following commands (40-series example; use `-Family 30` for the 30 series, `-Family 20` for the 20 series, or `-Family 16` for the GTX 16 series):

```powershell
.\release\make-usbroot.ps1 -Family 40 -AssetsExe .\target\release\assets.exe -BootEfi .\target\x86_64-unknown-uefi\release\loader.efi
```

```bash
bash release/make-usbroot.sh --family 40 \
  --assets ./target/release/assets \
  --boot-efi ./target/x86_64-unknown-uefi/release/loader.efi
```
**Why `-AssetsExe`/`-BootEfi` (or `--assets`/`--boot-efi`) are mandatory here**: without them the maker falls back to the **bundled copies in `release/`**, which only change when the release packaging refreshes them. On a self-built checkout, omitting the flags can run an OLDER assets tool and EFI - the maker now detects this staleness (a yellow `[stale]` warning naming the right flags); follow the warning.

Then copy to the USB stick using the layout above. [Read-only diagnosis, tests and development notes](docs/faq.en.md#layout).

## falcgen: the first-principles payload generator (development tool)

> **This is a fully-automatic attack-surface generator: write chain in, payload out.** Feed it one line of arbitrary `addr=value` pairs; it emits a bootable 64000-byte payload — frame grammar, gadget addresses, canary discipline and per-die frame budgets are all resolved by the generator; the human only writes policy.
> **Any target writable at ANY privilege level PL0–3 is theoretically generatable** — no matter which layer the PLM gate blocks host writes at: the write path is the signed firmware itself writing from inside heavy-secure through the fuse window — PLM-immune with arbitrary-address landing (eight address classes proven landed on the GA106 bench: 0x1480/0x1fa824/28/0x8203f0/0x820040/0x8200fc).
> **One boot attacks many targets**: up to **328 writes** per payload on the 20-series, **59** on the 30-series, **6** on the 40-series, plus unlimited host-side follow-up writes once the door is open — one shot = the whole chain, no loop-the-boot cycles.
> The four-family × three-mode matrix is executed cell by cell with per-cell FIELD labels: see [falcgen-manual §4.5](docs/falcgen-manual.md) — every cell behind the proclamation carries silicon evidence or an honest label.

[tools/falcgen](tools/falcgen/README.en.md) is this repo's research/generation
toolchain for unlock payloads: a position-independent fuc5 decoder + narrow
interpreter + gadget scanner + payload synthesizer — it consumes only a
decrypted booter plaintext, derives the stack geometry automatically, and
synthesizes a byte-verifiable V67 payload (the write chain is the payload's
only policy input). The three golden tables (TU102/GA102/AD102) are
reproduced byte-for-byte; the GTX 16 series (TU116) is the first die produced
entirely first-principles with no upstream table. The per-family SS unlock
chains and the AD102 BAR1 (2^n size table) ship as gate presets (outputs
pinned byte-for-byte to the pinned SHAs); the per-die write budget
(TU102/TU11x=2, GA102=1, AD102=4) is a mechanical boundary — over-budget
chains are refused.

**Fully offline, zero GPU contact**: synth needs no NVIDIA assets; payloads
and goldens never enter git; regular unlock users do not need this tool —
hardware execution is always a separately gated decision. Read more:
[falcgen README](tools/falcgen/README.en.md) ·
[manual](docs/falcgen-manual.md) ·
[gate inventory and smashing-boundary ledger](docs/gate-inventory.md).

## pe-sbat: native `.sbat` patcher for Secure Boot Route B (development tool)

[tools/pe-sbat](tools/pe-sbat/README.en.md) is a zero-dependency host tool
that appends the `.sbat` section required by shim ≥ 15.3, verifies the result
semantically or byte-for-byte, and prints the shim/MokManager PE image hash
used by hash enrollment. `make-secureboot-cert.ps1` prefers an auto-detected
`pe-sbat.exe` (WSL `objcopy` is only the fallback); the bash script takes
`--pe-sbat PATH`. It does not sign, touch keys/MOK/shim/USB/NVRAM, or access
the GPU/firmware; signing stays with `signtool`/`sbsign`. Build:
`cargo build --release --manifest-path tools/pe-sbat/Cargo.toml`. See the
[charter and implementation record](docs/development/native-pe-sbat-tool.md).

## Combine with nvoc

This tool unlocks Tensor compute performance. [nvoc](https://github.com/Skyworks-Neo/nvoc) provides in-OS power, voltage and overclocking controls; the two can be combined.

1. Unlock with this tool, verify the in-OS state and record a baseline.
2. Follow the [nvoc documentation](https://github.com/Skyworks-Neo/nvoc#readme) for controls supported by your GPU. The kmd power-wall unlock works on mobile GPUs; its performance effects on 10/20-series desktop cards remain unverified. `set-volt-rail-limit` voltage-wall control applies to 10-series and newer GPUs.
3. Compare the same workload with [cli-stressor-cuda-rs](https://github.com/Skyworks-Neo/nvoc/tree/main/cli-stressor-cuda-rs), monitoring power, Hot Spot and throttle reasons.

Combined operation can substantially exceed stock power and thermal envelopes; check cooling and power-delivery headroom. [Combined test results and risks](docs/faq.en.md#nvoc-results).

## About the author and team

The author is a long-time hardware-overclocking and GPU-modding enthusiast
who has overclocked, modded, serviced and operated several hundred NVIDIA
cards (mining and modded cards included), with years of experience across
laptop, desktop and server operations, hardware repair, UEFI BIOS modding
and hardware debugging.

This project is a student-run hobby research effort with the author's
classmates. Accordingly, every write path in the
tool is built on a "read-back verification + archived evidence" discipline;
recovery procedures for failure scenarios are documented under
[safety constraints](docs/faq.en.md#safety).

AI coding assistants were used during development. As with all code in
this repository, nothing they produced is trusted by default: the
transaction core is a behavior-level port of the upstream GPL-2.0
implementation, must pass the behavioral simulator before touching
hardware, and every release claim is backed by real-machine read-back —
the same rule for human- and AI-written code alike.

## References and repositories

This project is a direct beneficiary and derivative of community work;
full credits in [docs/credits.md](docs/credits.md) (verified against
each item's actual role in the repo history).

**Special thanks — GTX 16 / CMP 30HX Windows-acceptance path**:

- **[cmp30hx-unlocker](https://github.com/rommel193911-sudo/cmp30hx-unlocker) (rommel193911)**:
  the first public project to turn the TU116 / CMP 30HX Windows-acceptance path into a reproducible proof — the 64,000-byte four-gate V67 golden (`56e5addb…`: `DEBUGCTRL_PLM` / `FLOORSWEEP_PLM` / `XVE_B_PLM` / `XP3G_PLM0`, `$r3` entry + write-only D27 terminal), the host volatile fuse-shadow Row-0/1 re-sense (clears three Gen3 disables and seven `SM_SPEED_SELECT` shadows), the XVE/XP Gen3 policy and GPU/upstream-port TLS seeding, stock-signature restore, and the clean post-Gen3 FLR sequence. This project folded that route into the mainline on the 20-series standard (behavior-level independent Rust implementation, GPL-2.0-only; all four PLM gates remain OPEN per this project's default and the clean FLR is the acceptance criterion), without copying its code or assets. Its upstream methodology comes from **[Cyridd/cmpunlocker](https://github.com/Cyridd/cmpunlocker)**; the driver patcher it recommends is **[dartraiden/NVIDIA-patcher](https://github.com/dartraiden/NVIDIA-patcher)** (this project's flow does not require that patcher — credited as ecosystem context). See the 16-series section in [credits.md](docs/credits.md).

**Three contributions get their own line** (the full list is [credits.md §6](docs/credits.md)):

- **[8bit2qubit](https://github.com/8bit2qubit) (PR #5)**: diagnosed the true root cause of booter `0x89` — the GPU's upstream PCI bridge had Bus Master disabled, so device DMA got Master Aborts — and supplied the fix (`BridgeMaster`: enable before the transaction, restore on exit) plus a fourth verification card. The desktop-wide failure pattern closed there, and the guard is a mandatory precondition of every transaction to this day. The issue #98 record erratum is also theirs: they checked the source at every release tag and re-ran two builds on the same machine to pin the defect to `4b7e955` rather than the original implementation. See the [bridge-BME root-cause record](docs/bridge-bme-root-cause.md).
- **[seti9585](https://github.com/seti9585) (#107)**: the native-GOP console rebuild that is the default display-recovery path since v2.1.10 (extract the card's own unmodified stock GOP from its shadowed Option ROM and start it explicitly) was their proposal — their own [RTX4080SUPER-Tensor-Core-Unlocker](https://github.com/seti9585/RTX4080SUPER-Tensor-Core-Unlocker) proved the mechanism first, and their source review of our initial implementation caught the misplaced field in the `EFI_DECOMPRESS` protocol struct (the root cause of the #128 freeze, `edecba5`). Credited in the release notes too; the implementation is behavior-borrowed and independently written (their repository carries no license header).
- **[cmpunlocker](https://github.com/Cyridd/cmpunlocker) (Cyridd)**: the first dual-OS, reproducible proof of the Turing no-GSP (CPU-RM) path — on 40HX a 960 KiB (Windows) / 1 MiB (Linux) heap moves the WPR start outside the native ACR landing zone. This repo's 2026-11-30 small-WPR default takes that geometry as its prior (TU106 attempt8 accepted legacy in-system), and `wpr = big` is the explicit fallback. Gap analysis and geometry comparison: [docs/turing-cpu-rm-gsp-off-2026-11-30.md](docs/turing-cpu-rm-gsp-off-2026-11-30.md). The repo also references their alternative CYA/CFG ReBAR activation route as a backup (`rebar_route = cya_cfg`); for ReBAR Stage B, it draws on their DXE GCD free-MMIO allocation probing as another way to probe placement space beside ACPI `_CRS`; and for TPC unlock, it follows their fuse-row re-sense methodology and combines it with this repo's `falcgen`-generated 12-write pivot/all-gates payload to optimize the attack budget, stabilize the unlock flow, pin down the TPC/GPC `[DEF]`/`[OFF]` masking mechanism, and validate and extend it across the entire TU10X GPU family.

The repositories actually studied and cited during development are cloned
into a local, untracked `reference/` directory, grouped by role:

**Transaction-chain sources and first-hand authority**

- [gpu-unlock](https://github.com/Zagitta/gpu-unlock) (GPL-2.0) — the
  transaction-chain porting source; `unlock_610.c` read section by
  section, and the blueprint for this repo's mock tests
- [gpu-unlock-ada](https://github.com/JustAResearcher/gpu-unlock-ada)
  (GPL-2.0) — the AD10x four-write chain origin; the 28e1 report
  (Windroid234) is this project's direct basis and drove three verdict
  corrections here (FBPA `0xffffff0f` acceptance, non-fatal scrubber,
  EALREADY without FLR)
- [gpu-unlock-bar1](https://github.com/84634E1A607A/gpu-unlock-4090-48g-64g-bar1) —
  AD10x large-BAR1 reference line (not merged into the mainline)
- [cmp90hx-unlock](https://github.com/WildFlash1st/cmp90hx-unlock) — the
  V67 payload-chain origin
- [open-gpu-kernel-modules](https://github.com/NVIDIA/open-gpu-kernel-modules)
  (MIT) — first-hand authority on the boot path: all four Turing
  generational differences (BOOT_DIRECT, register-portal loading,
  RM_RISCV_UCODE_DESC v4, FWSEC generic-BL) were verified here and
  landed in the code
- [AD103_win_unlocker](https://huggingface.co/TOTORONG/AD103_win_unlocker)
  (TOTORONG) — the Windows EFI carrier-craft precedent (GOP
  disconnect/chain-load handoff/transaction-log conventions)

**Turing lineage and addressing (the 0x4096xx FEAT block)**

- [cmp170hx](https://github.com/Consensus-Protocol/cmp170hx) — PLM
  semantics, the booter 0x89/0x91 status-code dictionary and
  verification methodology
- [cmp50hx-unlock](https://github.com/xrip/cmp50hx-unlock) — the
  hardware-proven origin of the Turing lineage: 31.7× measured on 50HX
  (TU102); 40HX/50HX share the TU102 booter archive, which is the
  field evidence behind TU106 full-chain feasibility; also the source
  of the FEAT block `0x409650/64/6c` addressing
- [turing-unlock](https://github.com/nlzy/turing-unlock) (nlzy) — the
  official Turing adaptation of the Zagitta kmod (Dell 2080 Ti 22GB,
  ~1.6× FP16); source of the TU102 gadget/stack geometry tables and
  the GSP IDA database; the `TU_FEAT_READOUT 0x409668` citation source
  (ssdiag and the loader share this constant)
- [travis-mcdevitt/nv-uefi-unlocker](https://github.com/travis-mcdevitt/nv-uefi-unlocker) —
  a downstream fork of this project; its successful Turing chain logs
  feed the 0x91 forensics cross-check
- [tu102-22g-uefi-unlock](https://github.com/chenxluo/tu102-22g-uefi-unlock) —
  UEFI approach for TU102 22G modded cards (peer reference for the 22G
  support line)

**Prior Windows/UEFI work of the same kind**

- [cmp30hx-unlocker](https://github.com/rommel193911-sudo/cmp30hx-unlocker)
  (rommel193911) — field-proven TU116 / CMP 30HX Windows-acceptance path:
  four-gate 64 KB golden, host volatile fuse-shadow Row-0/1 re-sense, and
  clean post-Gen3 FLR; the behavior reference and special-thanks recipient
  for this repo's standard 16-series flow
- [rtx30-unlock](https://github.com/craftingmod/rtx30-unlock) — the
  Windows/UEFI port of the Zagitta kmod (GA10x predecessor)
- [rtx30-unlock-windows-toolkit](https://github.com/Siselea/rtx30-unlock-windows-toolkit) —
  companion toolkit for the above (single-GPU, single-display)
- [rtx3080-unlock-public](https://github.com/rough2515-hub/rtx3080-unlock-public) —
  earlier RTX 3080 10GB UEFI experiment (Korean)
- [KohakUnlock](https://github.com/KohakuBlueleaf/KohakUnlock) —
  source-first research covering the Turing lineage (boot-hook form)
  and a 4090 Windows/UEFI unlock
- [Turing-unlock](https://github.com/haohervchb/Turing-unlock) (haohervchb) —
  volatile unlock on a 2080 Ti (TU102), one successful physical run
  2026-10-22
- [nv_unlock_win](https://github.com/mirabarukaso/nv_unlock_win) —
  Titan RTX in-kernel Windows attempt (a different route to the same
  goal)
- [gpuunlock](https://github.com/miounet11/gpuunlock) — merged
  distribution for 4090 / 4070 Ti SUPER

**Community downstream/companion tools (unofficial, not endorsed)**

- [NV-Unlock View](https://github.com/Doc-Brown33/NV-Unlock-View) (Doc-Brown33, MIT) — independent Windows companion GUI: wraps official releases / `make-usbroot.ps1` / `ssdiag` for USB creation and updates, parses `loader.log` and live readbacks, and offers an on-demand Tensor Core benchmark plus AI/CUDA settings; not project code or an official release — see [D#583](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/583) (author reports hardware testing on RTX A4000/3060; Turing/Ada paths await community validation).

**Register/fuse side lines**

- [ReBarUEFI](https://github.com/xCuri0/ReBarUEFI) (xCuri0, MIT) — the
  platform-side authority for ReBAR on RTX 30+ (enumeration-time hook +
  PCIe ReBAR extended capability) and the catalog of platform large-BAR
  limitation patches; [NvStrapsReBar](https://github.com/terminatorul/NvStrapsReBar)
  is its Turing fork — overturned this project's earlier "Turing BAR1 is
  not expandable" assumption; direct basis of the M1 sample PSTRAPS
  decoding
- [ga100-fuse-re](https://github.com/ahnguyen17/ga100-fuse-re) ·
  [gpcprobe](https://github.com/matstatman/gpcprobe) ·
  [170hx-rir-tool](https://github.com/lixiangwuxian/170hx-rir-tool) —
  GA100 fuse/RIR architecture (fuse-semantics reference line)
- [p104-gen2-unlock](https://github.com/skbskhud/p104-gen2-unlock) —
  P104 PCIe Gen2 link tool (PCI config-space operation reference,
  orthogonal to the compute unlock)
- **CMP clamp prehistory** — [FluidX3D #8](https://github.com/ProjectPhysX/FluidX3D/issues/8)
  (2023-10-27, `FP_CONTRACT OFF`: the earliest public behavioral evidence
  of per-instruction-type issue-rate throttling) → [NVIDIA-patcher #73](https://github.com/dartraiden/NVIDIA-patcher/issues/73)
  (2023-12-06, jetcat8848: 170HX FP32 0.395→6.285 TFLOPS 15.9× + the efuse
  1/2^n hypothesis — the embryo of the nine-selector model, and the thread
  that led to the 2026 register-level crack); see [docs/credits.md](docs/credits.md)
  and the prehistory footnote in [theoretical-uplift](docs/theoretical-uplift.en.md) §2

**Reverse-engineering toolchain**

- [envytools](https://github.com/envytools/envytools) — envydis (fuc5
  Falcon disassembler; the production booter secure segment is
  ciphertext and only decodes with the key in hand) + nvbios
- [faucon](https://github.com/vbe0201/faucon) — alternative fuc5
  disassembler (could not decode the production booter in practice)

**Post-unlock software-stack adaptation research**

- [unlocked-ada-gemm](https://github.com/Harry-Chen/unlocked-ada-gemm) (Harry Chen)
  with the [companion blog post](https://harrychen.xyz/2026/11/17/unlocked-rtx-4090-gemm-perf/) —
  the first systematic GEMM performance analysis of the unlocked state, on 8×RTX
  4090: with the instruction-level doubling confirmed, end-to-end cuBLAS gains
  only +12–34%, because CUDA libraries pick kernels through a fully static
  heuristic calibrated for the stock half-speed hardware (it cannot sense the
  unlock; spoofing device properties does nothing) — the best kernels exist
  in-library but rank low. Walking the heuristic candidates per shape and timing
  them (autotune) recovers FP8 1.17–1.93× and asymmetric large-N FP16/BF16
  1.3–1.64×; very large K needs a CUTLASS swizzle. Tuning methods and
  per-precision recommended configurations live in the repo and the blog; our
  own reading is in the [performance FAQ](docs/faq.en.md#gain) and
  [theoretical-uplift §7, wall 4](docs/theoretical-uplift.en.md)

**Platform-side companion tool (unrelated to this project)**

- [gsetupmod](https://github.com/MikeWuPing/gsetupmod) (MikeWuPing; free for
  personal use, commercial use needs the author) — UEFI setup browser: parses
  the firmware HII/IFR data, shows `SUPPRESS_IF`-hidden options as editable
  and writes back via UEFI variables; referenced by this project's relock
  remedy (locating the firmware ACPI D3 switch, hidden options included) —
  measured on a G614JV as equivalent to unlocking the hidden BIOS menu
  (requires Secure Boot off). See the [field record in the FAQ relock
  section](docs/faq.en.md#relock-acpid3)

License: **GPL-2.0-only** (`LICENSE`). NVIDIA firmware and VBIOS remain
NVIDIA property; regenerate them locally from pinned public packages
under their own license terms — they are not distributed in this
repository.

- How it works (Simplified Chinese): [power-user edition](https://www.bilibili.com/opus/1264436370549506065) · [beginner edition](https://www.bilibili.com/opus/1264493051219279872)
- TPC-core unlock related media coverage (after 2026-12-24; language and publication date tagged per item):
  - **Video benchmarks and gaming comparisons**: [NJ Tech「GTX 1650 Stock vs. Unlocked CUDA Cores (+35% FPS BOOST)」](https://www.youtube.com/watch?v=OMZ1aJK0KLU) (EN, 2026-12-30) ·
    [NJ Tech「GTX 1650 Stock vs. Unlocked CUDA Cores (896 vs 1024 Benchmark)」](https://www.youtube.com/watch?v=jzzkj_-3fFA) (EN, 2026-12-29) ·
    [NJ Tech「RTX 2070 SUPER: Stock vs. Unlocked CUDA Cores (2560 vs 2944 Benchmark)」](https://www.youtube.com/watch?v=rBBm32Pdm-Y) (EN, 2026-12-30) ·
    [NJ Tech「RTX 4060 Ti Stock vs. Unlocked CUDA Cores (4352 vs 4608 Benchmark)」](https://www.youtube.com/watch?v=iZKnSbsAaDY) (EN, 2026-12-31) ·
    [TechCat「GTX 1650 Unlock: Which €100 Card Hides an RTX 2070?」](https://www.youtube.com/watch?v=5VadDMC2kUI) (EN, 2026-12-31) ·
    [Undocumented Behavior「Your GTX 1650 Might Be Hiding an RTX 2070 Chip」](https://www.youtube.com/watch?v=k1hOOPLVhgU) (EN, 2026-12-31) ·
    [TechLinked「Your GPU Has Secret Cores」](https://www.youtube.com/watch?v=6kRqlStNnzg) (EN, 2026-12-30) ·
    [Gamer Meld「Unlock FREE GPU Cores!」](https://www.youtube.com/watch?v=EA4-cmfLkGs) (EN, 2026-12-28) ·
    [Amplify Imagination「NV UEFI Unlocker: GTX 1650 Gains 157% More CUDA Cores」](https://www.youtube.com/watch?v=OK1dHkxOiLc) (EN, 2026-12-31) ·
    [Amplify Imagination「NV UEFI Unlocker: RTX 4050 Laptop Gains 512 CUDA Cores」](https://www.youtube.com/watch?v=s72vvU8D7Hk) (EN, 2026-12-31) ·
    [Amplify Imagination「Modders Are Unlocking NVIDIA's Hidden GPU Power」](https://www.youtube.com/watch?v=ef5MosaTz6c) (EN, 2026-12-30) ·
    [Repo_AI_Review「nv-uefi-unlocker: Free 2.6x NVIDIA RTX Unlock [2026]」](https://www.youtube.com/watch?v=aQ--epfzB2E) (EN, 2026-12-31) ·
    [轻兵日记「N卡20系解锁核心！提升多少看你运气！40系也可以」](https://www.youtube.com/watch?v=x_76N7daStY) (ZH, 2026-12-30) ·
    [芝士华莱士「多款N卡实现开核：核心数量最高增加20%｜显卡日报12月31」](https://www.youtube.com/watch?v=uarty_fdaOM) (ZH, 2026-12-30) ·
    [二哈是個拆家能手「【遠古時代裝機猿】這次開核玩法有成磚的風險嗎？」](https://www.youtube.com/watch?v=mifQCkGzA8w) (ZH, 2026-12-30) ·
    [Bilibili「两天前说整组GPC开不了，今天直接被打脸！nv-uefi-unlocker rc6/rc7全系开核最新战报」](https://www.bilibili.com/video/BV1PT2QzpE5B/) (ZH, 2026-12-31) ·
    [Bilibili「被老黄刀掉的cuda开核优盘怎么做？4070TiS开核全步骤+踩坑实录」](https://www.bilibili.com/video/BV1Vv2kzGE96/) (ZH, 2026-12-30) ·
    [Bilibili「nv-uefi-unlocker-显卡解锁算力工具,覆盖20到40系显卡」](https://www.bilibili.com/video/BV1gz2kzzEp7/) (ZH, 2026-12-30) ·
    [InRecord「How Modders Unlocked Hidden Cores Inside Nvidia GPUs」](https://www.youtube.com/watch?v=7cY2b4Mptgk)(EN, 2026-12-30) ·
    [The Off The Spec「Hackers Just Unlocked Hidden CUDA Cores on NVIDIA GPUs (Full Guide & Benchmarks)」](https://www.youtube.com/watch?v=d6Njs5v0WEI)(EN, 2027-01-01) ·
    [Jitsumi「Free Tool Unlocks Hidden CUDA Cores on Nvidia RTX 40-Series GPUs」](https://www.youtube.com/shorts/3OvvK9lQrek)(EN, 2026-12-31) ·
    [Mike Gaming「RTX 4070 SUPER - nv-uefi-unlocker - 256 shaders unlocked - 3.8% performance gained!」](https://www.youtube.com/watch?v=gB-vDme9Uxc)(EN, 2026-12-31) ·
    [Inmersión Profunda「Nv Uefi Unlocker: Cómo Desbloquean Núcleos CUDA Ocultos en Tarjetas Nvidia」](https://www.youtube.com/watch?v=Ab-nB_MHuFA)(ES, 2026-12-31) ·
    [每日开源要闻「老黄刀法被撤回！GitHub 榜首神器 nv-uefi-unlocker 实测让 GTX 1650 开核变 RTX，免刷 BIOS 算力翻倍！」](https://www.youtube.com/watch?v=50hsO6YRKRY)(ZH, 2027-01-01)
  - **Chinese-language media and communities**: [IT之家「英伟达 GTX 1650 显卡上演“开核”奇迹：成功解锁 RT 与 Tensor 核心，2304 核追平 RTX 2070」](https://www.ithome.com/1/050/665.htm) (ZH, 2026-12-31) ·
    [IT之家「AI 开核：英伟达 RTX 40 系列显卡现可解锁隐藏 SM，4090 核心数从 16384 个增至 16896 个」](https://www.ithome.com/1/049/406.htm) (ZH, 2026-12-29) ·
    [少数派「三代四系 全民狂欢 N卡开核大赛开始了」](https://sspai.com/post/121968) (ZH, 2026-12-30) ·
    [小众软件「破解 RTX 20 和 40 系显卡，不刷 VBIOS 就能开核，提升算力｜nv-uefi-unlocker」](https://www.appinn.com/nv-uefi-unlocker/) (ZH, 2026-12-30) ·
    [Chiphell「nv-uefi-unlocker现已支持20系整组关闭GPC解锁和TU10x的16系解锁TensorCore和RTcore」](https://www.chiphell.com/thread-2929578-1-1.html) (ZH, 2026-12-30) ·
    [知乎专栏「三代四系 全民狂欢 N卡开核大赛开始了」](https://zhuanlan.zhihu.com/p/2121712507261919549) (ZH, 2026-12-30) ·
    [什么值得买「RTX显卡免费开核刷屏：核心最高+20%，功耗墙一瓦没涨」](https://post.smzdm.com/p/a955d660/) (ZH, 2026-12-31) ·
    [腾讯新闻「免费工具解锁 GTX 1650 核心：CUDA 内核增至 2304 个」](https://news.qq.com/rain/a/20261231A073J800) (ZH, 2026-12-31) ·
    [腾讯新闻「模组开发者成功解锁 RTX 40 系列显卡禁用单元」](https://news.qq.com/rain/a/20261228A0IWPY00) (ZH, 2026-12-28) ·
    [阿里云开发者社区「显卡 Tensor 解锁工具 nv-uefi-unlocker 使用教程」](https://developer.aliyun.com/article/1809916) (ZH, 2026-12-31) ·
    [掘金「显卡 Tensor 解锁工具 nv-uefi-unlocker 使用教程」](https://juejin.cn/post/7725308084436713491) (ZH, 2026-12-31) ·
    [CSDN「nv-uefi-unlocker 工作原理全解：PLM 特权等级与 UEFI 预驱动时窗」](https://blog.csdn.net/gitblog_00104/article/details/170046727) (ZH, 2026-12-30) ·
    [什么值得买「N卡开核刷屏：帧率没动，30系倒白捡一倍AI算力」](https://post.smzdm.com/p/a822oz4n/)(ZH, 2027-01-01) ·
    [什么值得买「闲置N卡插个U盘就涨算力？开核谁该试、谁千万别碰」](https://post.smzdm.com/p/a822o6rn/)(ZH, 2027-01-01) ·
    [什么值得买「开核追平2070的GTX1650：本就装着2070同款芯片」](https://post.smzdm.com/p/az88klq0/)(ZH, 2027-01-01) ·
    [巴哈姆特「【討論】GTX1650被開核了，一張原本定位尷尬的卡忽然間變成刮刮樂」](https://forum.gamer.com.tw/C.php?bsn=60030&snA=689521)(ZH-TW, 2027-01-01) ·
    [凤凰网科技「英伟达 GTX 1650 显卡上演开核：成功解锁 RT 与 Tensor 核心，2304 核追平 RTX 2070」](https://tech.ifeng.com/c/8zJWRLil1Fh)(ZH, 2026-12-31) ·
    [搜狐/IT时代网「GTX 1650 上演开核奇迹 896 核心解锁至 2304 个追平 RTX 2070」](https://www.sohu.com/a/1122563946_121423427)(ZH, 2027-01-01)
  - **International media and communities**: [TweakTown「New update to UEFI unlocker successfully unlocks disabled cores on RTX 4090, RTX 4080 and RTX 2080 Ti」](https://www.tweaktown.com/news/115483/new-update-to-uefi-unlocker-successfully-unlocks-disabled-cores-on-rtx-4090-rtx-4080-and-rtx-2080-ti/index.html) (EN, 2026-12-30) ·
    [TechPowerUp「"Ada Lovelace" Unlocked: Modders Enable Disabled CUDA Cores on Nvidia GeForce RTX 40 Series」](https://www.techpowerup.com/356194/ada-lovelace-unlocked-modders-enable-disabled-cuda-cores-on-nvidia-geforce-rtx-40-series) (EN, 2026-12-29) ·
    [TechPowerUp「NVIDIA GTX 1650 Gets Its Disabled RT and Tensor Cores Back Through a Free Tool」](https://www.techpowerup.com/356276/nvidia-gtx-1650-gets-its-disabled-rt-and-tensor-cores-back-through-a-free-tool) (EN, 2026-12-31) ·
    [Tom’s Hardware「Free tool unlocks disabled CUDA cores on RTX 40-series GPUs without a VBIOS flash」](https://www.tomshardware.com/pc-components/gpus/free-tool-unlocks-disabled-cuda-cores-on-rtx-40-series-gpus-without-a-vbios-flash-rtx-4080-hits-rtx-4080-super-core-count-while-rtx-4050-laptop-gains-20-percent-more-cores) (EN, 2026-12-29) ·
    [Notebookcheck「Free tool unlocks 256 disabled CUDA cores on the Nvidia GeForce RTX 4080 without a BIOS flash」](https://www.notebookcheck.net/Free-tool-unlocks-256-disabled-CUDA-cores-on-the-Nvidia-GeForce-RTX-4080-without-a-BIOS-flash.1490308.0.html) (EN, 2026-12-29) ·
    [Notebookcheck「Free tool unlocks all 2,304 CUDA cores on an Nvidia GTX 1650, as many as the RTX 2070 has」](https://www.notebookcheck.net/Free-tool-unlocks-all-2-304-CUDA-cores-on-an-Nvidia-GTX-1650-as-many-as-the-RTX-2070-has.1492325.0.html) (EN, 2026-12-31) ·
    [Wccftech「NVIDIA GeForce RTX 4080 Gets 256 Extra CUDA Cores, Reaching RTX 4080 SUPER Spec」](https://wccftech.com/modder-unlocks-additional-256-cuda-cores-on-nvidia-geforce-rtx-4080/) (EN, 2026-12-29) ·
    [VideoCardz「Modders successfully unlock disabled CUDA cores on NVIDIA GeForce RTX 40 GPUs」](https://videocardz.com/newz/modders-successfully-unlock-disabled-cuda-cores-on-nvidia-geforce-rtx-40-gpus) (EN, 2026-12-29) ·
    [VideoCardz「Overclocker unlocks all 10,240 CUDA cores on GeForce RTX 4080」](https://videocardz.com/newz/overclocker-unlocks-all-10240-cuda-cores-on-geforce-rtx-4080) (EN, 2026-12-30) ·
    [VideoCardz「Gamers are now unlocking CUDA cores to match higher-end GeForce GPUs, one RTX 2060 gains nearly 50% more cores」](https://videocardz.com/newz/gamers-are-now-unlocking-cuda-cores-to-match-higher-end-geforce-gpus-one-rtx-2060-gains-nearly-50-more-cores) (EN, 2026-12-31) ·
    [HotHardware「GeForce GTX 1650 Mod Unleashes Hidden RTX Hardware And 157% More Cores」](https://hothardware.com/news/geforce-gtx-1650-mod-unleashes-hidden-rtx-hardware-and-157-more-cores) (EN, 2026-12-31) ·
    [Gizmochina「Free tool unlocks all 2,304 CUDA cores on GeForce GTX 1650, matching RTX 2070」](https://www.gizmochina.com/2026/12/31/free-tool-unlocks-all-2304-cuda-cores-on-geforce-gtx-1650-matching-rtx-2070/) (EN, 2026-12-31) ·
    [Overclocking.com「NVIDIA: Users Unlock CUDA Cores on GTX 1650 and RTX 4050 Laptop Graphics Cards」](https://en.overclocking.com/nvidia-users-unlock-cuda-cores-on-gtx-1650-and-rtx-4050-laptop-graphics-cards/) (EN, 2026-12-31) ·
    [TheFPSReview「Gamers Continue to Post Success Stories in Activating Unused Cores on Older Cards, with One Unlocking the Full TU106 Die on GTX 1650 Matching the RTX 2070」](https://www.thefpsreview.com/2026/12/31/gamers-continue-to-post-success-stories-in-activating-unused-cores-on-older-cards-with-one-unlocking-the-full-tu106-die-on-gtx-1650-matching-the-rtx-2070/) (EN, 2026-12-31) ·
    [Quasarzone「UEFI 언라커 업데이트, RTX 4090/RTX 4080/RTX 2080 Ti 비활성 코어 해제 성공」](https://quasarzone.com/bbs/qn_hardware/views/2114610) (KO, 2026-12-31) ·
    [GameGPU「nv-uefi-unlocker utility enabled additional SM blocks on GeForce RTX 4090 and RTX 4080」](https://en.gamegpu.com/news/zhelezo/utilita-nv-uefi-unlocker-aktivirovala-dopolnitelnye-bloki-sm-na-geforce-rtx-4090-i-rtx-4080) (EN, 2026-12-29) ·
    [Tom’s Hardware「Budget GTX 1650 unlocked to full RTX 2070 core count via USB tool — salvaged TU106 GPU hits up to 3.5X the performance in Cyberpunk 2077 with DLSS, 1.4X without」](https://www.tomshardware.com/pc-components/gpus/gtx-1650-owner-unlocks-full-rtx-2070-core-count-from-salvaged-tu106-silicon-on-budget-card-software-tool-takes-card-from-896-to-2-304-cuda-cores-and-wakes-up-dormant-tensor-cores)(EN, 2026-12-31) ·
    [Andro-News「Old GTX 1650 unlocked to RTX 2070 cores」](https://andro-news.com/en/gtx-1650-unlocked-to-rtx-2070-cores-dlss-nv-uefi-unlocker/)(EN, 2027-01-01) ·
    [Drone Association Thailand「Unlocking CUDA cores on RTX 40 Series with a free tool」](https://droneth.or.th/en/unlock-cuda-cores-rtx-40-series/)(EN, 2027-01-01) ·
    [FPSNews「RTX 4080 et RTX 4090 : nv-uefi-unlocker réactive des CUDA Cores」](https://www.fpsnews.net/hardware/rtx-4080-et-rtx-4090-nv-uefi-unlocker-reactive-des-cuda-cores/)(FR, 2026-12-31) ·
    [Reddit r/overclocking「NV UEFI unlocked all 2304 cores on my GTX 1650」](https://www.reddit.com/r/overclocking/comments/1yystgb/nv_uefi_unlocked_all_2304_cores_on_my_gtx_1650/)(EN, 2027-01-01) ·
    [Reddit r/overclocking「NV UEFI Unlocker is a nice christmas present」](https://www.reddit.com/r/overclocking/comments/1yyfs5c/nv_uefi_unlocker_is_a_nice_christmas_present/)(EN, 2027-01-01) ·
    [Reddit r/overclocking「Has anyone unlocked hidden CUDA cores for RTX 3060…」](https://www.reddit.com/r/overclocking/comments/1yxz0h0/has_anyone_unlocked_hidden_cuda_cores_for_rtx/)(EN, 2027-01-01) ·
    [X/ZackShutt「It’s called nv-uefi-unlocker, free on GitHub」](https://x.com/ZackShutt/status/2139015054498336849)(EN, 2027-01-01) ·
    [Facebook/Tom’s Hardware「A GeForce GTX 1650 owner has used the free nv-uefi-unlocker tool to enable 2,304 CUDA cores…」](https://www.facebook.com/tomshardware/posts/a-geforce-gtx-1650-owner-has-used-the-free-nv-uefi-unlocker-tool-to-enable-2304/1607923281372084/)(EN, 2026-12-31)
- Tensor-core UEFI unlock discussions and coverage (language tagged per item):
  - **Video benchmarks and explainers**: [YouTube/Max Herrera](https://www.youtube.com/shorts/AMhmWjjpgFk) (EN)
    [YouTube/究極完全体ガジェモン](https://www.youtube.com/watch?v=Lc9cadT9Qk0) (JA)
    [YouTube/Kempinator Gaming](https://www.youtube.com/watch?v=TulzjBvbdjo)（EN）
    [YouTube/duffytechnology – overview](https://www.youtube.com/watch?v=y11Pluqoqhg)(EN)
    [YouTube/duffytechnology – full walkthrough](https://www.youtube.com/watch?v=hrw1KBTM1EQ)(EN)
    [YouTube/TechSpark](https://www.youtube.com/watch?v=XowbBF98DW0) (EN)
    [YouTube/true visuals](https://www.youtube.com/watch?v=I77YCGEurxk) (EN, RTX 3060 vs 5050 ComfyUI benchmark)
    [YouTube/Jake Bonbrake](https://www.youtube.com/watch?v=gzw_DaTXSQ4) (EN, 14K+ views)
    [YouTube/Dofu AI](https://www.youtube.com/watch?v=O8pV33e3_AY) (EN)
    [YouTube/Swarowsky Tech](https://www.youtube.com/watch?v=4IJes3iL2Os) (EN, 10K+ views)
    [YouTube/Star_Owal](https://www.youtube.com/watch?v=uOJfnTNOm1U) (ZH-TW)
    [YouTube/terminal-max (Shorts)](https://www.youtube.com/shorts/Uu8vnPtKroM) (EN)
  - **Chinese-language media and communities (incl. HK/TW)**: [HKEPC](https://www.hkepc.com/27140/) (ZH-HK)
    [TechNews](https://technews.tw/2026/11/02/open-source-usb-tool-unlocks-nvidias-half-speed-gpu-ai-limiter-on-windows/) (ZH-HK)
    [KOCPC](https://www.kocpc.com.tw/archives/701745) (ZH-HK)
    [Coolaler](https://www.coolaler.com/nv-uefi-unlocker-%E8%AE%93-rtx-20-30-40-%E9%A1%AF%E5%8D%A1-ai-%E6%95%88%E8%83%BD75%EF%BC%8C%E5%85%8D%E5%88%B7-vbios/) (ZH-HK)
    [GameApps.hk](https://www.gameapps.hk/news/71358/nvidia-rtx-gpu-uefi-unlocker-ai-performance-boost/) (ZH-HK)
    [HyperAI](https://hyper.ai/cn/stories/e969128a0f35dc33e44aeee493d8a16a) (ZH)
    [VGover](https://www.vgover.com/news/243692) (ZH) ·[DreamDigi](https://dreamdigi.tw/35957-2/) (ZH-HK)
    [AHAN](https://news.ahan.net/article/55430) (ZH)
    [WORLDTECH](https://worldtech.news/story/cluster:99a2191612e071705d677715e85a108e87a0c329b66b40e4d2b79d07284014b8?lang=zh) (ZH)
    [Sohu](https://m.sohu.com/a/1095783758_163726) (ZH)
    [NetEase](https://www.163.com/dy/article/LAM8N7DS05527PMU.html) (ZH)
    [NetEase](https://www.163.com/dy/article/LALVCN6L0556OH4N.html) (ZH)
    [GamerSky](https://www.gamersky.com/news/202611/2238729.shtml) (ZH)
    [XFastest](https://news.xfastest.com/169478/nvidia-rtx-20%ef%bc%8f30%ef%bc%8f40-%e9%a1%af%e5%8d%a1%e9%96%8b%e6%ba%90-uefi-%e5%b7%a5%e5%85%b7%e8%a7%a3%e9%8e%96-ai-%e7%ae%97%e5%8a%9b%ef%bc%9artx-4060-%e7%ad%86%e9%9b%bb-fp16-%e6%b8%ac%e8%a9%a6/) (ZH-HK)
    [Tencent News](https://view.inews.qq.com/a/20261101A0AMKJ00) (ZH)
    [Zhihu column "Open-source RTX unlock tool lifts AI performance up to 2.6×"](https://zhuanlan.zhihu.com/p/2100883316778053689) (ZH)
    [Zhihu column "NVIDIA's compute shackle, broken by a USB stick"](https://zhuanlan.zhihu.com/p/2100646007063236973) (ZH)
    [Zhihu Q&A "Tool claims 75% compute unlock without touching the driver"](https://www.zhihu.com/question/2100561991928760186/answer/2100657469844370279) (ZH)
    [Sohu "No VBIOS flash: open-source NV UEFI Unlocker released"](https://www.sohu.com/a/1095795487_100111861) (ZH)
    [Sohu "Developer releases NV UEFI Unlocker"](https://www.sohu.com/a/1095793774_122066678) (ZH)
    [ifeng "One stick lifts RTX 20/30/40 compute by 75%"](https://feng.ifeng.com/c/8xhitqODZUN) (ZH)
    [Sina Finance](https://finance.sina.cn/stock/jdts/2026-11-01/detail-inixfvpr2855473.d.html) (ZH)
    [360game](https://360game.360.cn/article/content?id=6ae7488ae1b470df104a7375) (ZH)
    [Wmzhe "nv-uefi-unlocker removes the RTX tensor throttle"](https://tech.wmzhe.com/article/nv-uefi-unlocker-tensor-unlock.html) (ZH)
    [cbge.top](https://cbge.top/archives/196307) (ZH) ·[Cool3c](https://www.cool3c.com/article/253681) (ZH-TW)
    [SMZDM "your RTX has always been running at half speed"](https://post.smzdm.com/p/aqrzlpev/) (ZH)
    [Sohu/Jianming Kexue "RTX performance +75%"](https://m.sohu.com/a/1096476767_120573081) (ZH)
    [UNIKO's Hardware](https://unikoshardware.com/2026/11/nv-uefi-unlocker-ai-compute.html) (ZH-TW)
  - **International media and communities**: [TechPowerUp](https://www.techpowerup.com/354316/new-uefi-tool-lifts-nvidias-tensor-cap-on-rtx-20-to-40-series-cards-in-windows?type=Tools) (EN)
    [Wccftech](https://wccftech.com/new-nvidia-uefi-gpu-unlocker-brings-up-to-75-higher-ai-compute-performance-to-rtx-20-30-40-series-gpus-on-windows/) (EN)
    [NotebookCheck](https://www.notebookcheck.net/UEFI-level-pre-driver-Nvidia-GPU-unlocker-now-available-for-RTX-2xxx-3xxx-and-4xxx-GPUs-on-Windows-and-Linux.1438153.0.html) (EN)
    [ProfesionalReview](https://www.profesionalreview.com/2026/11/01/nv-uefi-unlocker-75-mas-rendimiento-ia-rtx-20-30-40/) (ES)
    [Tom's Hardware](https://www.tomshardware.com/pc-components/gpus/open-source-usb-tool-unlocks-nvidias-half-speed-gpu-ai-limiter-on-windows-lifts-gpus-fp16-math-performance-up-to-65-percent-uefi-unlocker-covers-rtx-20-30-and-40-series-desktops-and-laptops) (EN)
    [VideoCardz](https://videocardz.com/newz/modders-create-automated-tool-to-unlock-ai-performance-on-nvidia-geforce-rtx-20-30-and-40-series-gpus) (EN)
    [Guru3D](https://www.guru3d.com/story/modders-report-up-to-higher-ai-compute-on-geforce-rtx-20-30-and-40-cards/)（EN）
    [Frandroid](https://www.frandroid.com/marques/3306125_ce-logiciel-debride-les-nvidia-geforce-rtx-20-30-et-40)(FR)
    [Mezha Media](https://mezha.net/eng/news/mezha-2ffa1478104cdc175bc0e096_uefi_pre-driver_nvidia/) (EN; [Chinese](https://mezha.net/ch/news/mezha-2ffa1478104cdc175bc0e096_uefi-pre-driver-nvidia-gpu-unlocker/))
    [Digg](https://digg.com/tech/vfyuouiy) (EN)
    [XenoSpectrum](https://xenospectrum.com/en/nvidia-uefi-windows-tensor-unlock/) (EN)
    [HotRepo](https://hotrepo.ai/physicsdolphin/nv-uefi-unlocker) (EN)
    [HardwareCooking](https://www.hardwarecooking.fr/nv-uefi-unlocker-tensor-cores-rtx-20-30-40-windows/) (FR)
    [Playground.ru](https://www.playground.ru/misc/news/novaya_utilita_pozvolyaet_uvelichit_proizvoditelnost_videokart_nvidia_rtx_do_75_v_zadachah_ii-1886614) (RU)
    [FanaticosDelHardware](https://fanaticosdelhardware.com/nv-uefi-unlocker-multiplica-hasta-265-veces-el-rendimiento-tensor-de-las-geforce-rtx-en-windows/) (ES)
    [OMGPU](https://www.omgpu.com/nvidia-luefi-gpu-unlocker-dope-de-75-lia-des-rtx-20-a-40-sur-windows/) (FR)
    [PauseHardware](https://pausehardware.com/nvidia-tensor-rtx-debridees-sous-windows/) (FR)
    [HardwarePremium](https://www.hardwarepremium.com/noticias/78275/uefi-nvidia-desbloqueador-rtx-2000-3000-4000/) (ES)
    [Gaming-ST](https://gaming-st.com/gpu/nv-uefi-unlocker-windows-rtx20-30-40-tensor-unlock/) (JA)
    [GECID](https://ua.gecid.com/news/novij_nstrument_podvoyu_produktivn_st_tenzornih_yader_dlya_v_deokart_rtx_20_40_u_windows/) (UK)
    [DicasPC](https://dicaspc.com.br/noticias/nv-uefi-unlocker-libere-ate-75-mais-ia-na-sua-rtx/) (PT-BR)
    [Diario da Midia](https://diariodamidia.com.br/autor/thiago-nogueira) (PT-BR)
    [GPU-Unlock.net](https://gpu-unlock.net/windows) (EN) ·[IT-SVR](https://it-svr.com/svrforum-news-3234984/) (KO)
    [ShiftDelete](https://shiftdelete.net/en/nv-uefi-unlocker) (EN)
    [GizNewsDaily](https://giznewsdaily.com/nvidia-gpu-unlocker-at-uefi-pre-driver-level-released-for-rtx-2xxx-4xxx/) (EN)
    [PixLib](https://pixlib.ru/article/nv-uefi-unlocker-kak-uskorit-tenzornye-yadra-rtx-do-75-v-zadachakh-ii) (RU)
    [ShiftDelete forum](https://shiftdelete.net/forum/konular/eski-rtx-kartlara-yapay-zeka-takviyesi-nv-uefi-unlocker.5000006) (TR)
    [Telset.id](https://telset.id/laptop-pc/tool-usb-unlock-tensor-nvidia-rtx-20-30-40-tanpa-flash-vbios/) (ID)
    [Silicon Report](https://www.siliconreport.com/open-source-uefi-tool-unlocks-nvidia-gpu-tensor-performance)(EN)
    [Kantan.News](https://kantan.news/news/new-uefi-tool-removes-ai-speed-limitation-on-nvidia-graphics-cards)(EN)
    [digitalcitizen.life](https://www.digitalcitizen.life/new-nvidia-gpu-unlocker-boosts-rtx-20-30-and-40-series-ai-performance-by-up-to-75-on-windows/)(EN)
    [PC Test Bench](https://www.pctestbench.com/nv-uefi-unlocker-rtx-tensor-windows/)(EN)
    [Hooshware](https://hooshware.net/news/7b49fb54-b7ab-4779-b799-01958b7601c9)(EN)
    [SECNews](https://www.secnews.gr/en/745864/geforce-rtx-tensor-unlock/) (EN)
    [Shahrsakhtafzar](https://www.shahrsakhtafzar.com/fa/news/graphic-card/62809-nvidia-geforce-rtx-tensor-unlock-windows-tool) (FA)
    [the9.pro](https://news.the9.pro/pt/models/nv-uefi-unlocker/)(PT-BR)
    [TrashExpert](https://trashexpert.ru/news/hardware-news/rtx-uefi-usb-tensor-unlocker-windows)(RU)
    [PBX Science](https://pbxscience.com/open-source-nv-uefi-unlocker-lifts-tensor-core-limits-on-rtx-20-30-and-40-gpus-with-gains-of-up-to-75-in-tests/)（EN）
    [Fosswire](https://fosswire.org/news/open-source-nv-uefi-unlocker-tool-removes-nvidia-tensor-limi)（EN）
    [zod.kr](https://zod.kr/news/8983775)(KO)
    [SoftAntenna](https://softantenna.com/blog/nvidia-geforce-ai-performance-unlocker/) (JA)
    [Modders Inc](https://www.modders-inc.com/uefi-gpu-unlocker-rtx-windows/) (EN)
    [Pureinfotech](https://pureinfotech.com/nvidia-gpu-ai-performance-unlocker-rtx-20-30-40/) (EN)
    [remio](https://www.remio.ai/post/nvidia-tensor-unlock-reaches-windows-through-a-bootable-usb-tool) (EN)
    [Sesame Disk](https://sesamedisk.com/nvidia-rtx-20-30-40-firmware-linux-ai/) (EN)
    [Technwz](https://technwz.com/nvidia-gpu-unlocker-fp16-windows/) (EN)
    [IndieRaiders](https://indieraiders.com/en/products/nv-uefi-unlocker-5949) (EN)
    [PCGH](https://www.pcgameshardware.de/Grafikkarten-Grafikkarte-97980/News/Nv-Uefi-Unlocker-Modder-schalten-zusaetzliche-KI-Leistung-bei-aelteren-Geforce-GPUs-frei-1558504/) (DE)
    [overclocking.com](https://overclocking.com/nv-uefi-unlocker-libere-puissance-ia-rtx-20-30-40/) (FR)
    [geekus.fr](https://geekus.fr/projets/nv-uefi-unlocker/) (FR)
    [LaRevueGeek](https://www.larevuegeek.com/articles/actualites-geforce-rtx-cet-outil-sur-cle-usb-debloque-certains-calculs-ia-sous-windows-article151918) (FR)
    [PCNews.ru](https://pcnews.ru/news/nv_uefi_unlocker_dla_windows_povysaet_ii_proizvoditelnost_rtx_20_rtx_30_i_rtx_40_do_75-1852242.html) (RU)
    [insidepc.tech](https://insidepc.tech/news/hardware-news/nv-uefi-unlocker-rtx-windows-tensor-unlock) (RU)
    [newgadget.club](https://newgadget.club/vidkrytyi-uefi-instrument-znimaie-polovynnyi-ai-limiter-na-gpu-nvidia-u-windows/) (UA)
    [streberi.rs](https://www.streberi.rs/nv-uefi-unlocker-do-75-vise-ai-performansi-na-rtx-20-30-40/) (SR)
    [Vmodtech](https://www.vmodtech.com/th/news/modder-nv-uefi-unlocker) (TH)
    [ChatNews.id](https://chatnews.id/nv-uefi-unlocker-gpu-nvidia) (ID)
    [KOCPC English](https://en.kocpc.com.tw/archives/26737) (EN)
  - **Forums and social platforms**: [Reddit](https://www.reddit.com/r/overclocking/comments/1xj5jp3/new_uefi_gpu_unlocking_tool_revealed_for_windows/) (EN)
    [WindowsForum](https://windowsforum.com/news/nv-uefi-unlocker-lifts-rtx-20-30-and-40-tensor-core-limits-ai-gains-and-secure-boot-risks.450453/) (EN)
    [eTeknix](https://www.eteknix.com/nv-uefi-unlocker-boosts-ai-performance-by-up-to-75-on-rtx-20-30-and-40-gpus/) (EN)
    [FreeLLM](https://freellm.vip/sites/nv-uefi-unlocker)(EN)
    [X/RoundtableSpace](https://x.com/RoundtableSpace/status/2115749232980140458) (EN)
    [X/Pirat_Nation](https://x.com/Pirat_Nation/status/2116303886604739008) (EN)
    [DNS Club](https://club.dns-shop.ru/amp/digest/187732-instrument-nv-uefi-unlocker-povyishaet-ii-proizvoditelnost-kart/) (RU)
    [Quasar Zone](https://quasarzone.com/bbs/qn_hardware/views/2085634) (KO)
    [GiggleHD](https://gigglehd.com/gg/hard/19358883) (KO)
    [Facebook/PCMR HUB](https://www.facebook.com/PCMRHUB/posts/nv-uefi-unlocker-is-an-open-source-uefi-level-pre-driver-tool-that-removes-nvidi/1546978424130406/) (EN)
    [Facebook/ComfyUI community](https://www.facebook.com/groups/comfyui/posts/1122947967144569/) (EN)
    [X/NFT_Chen](https://x.com/NFT_Chen/status/2116389085682241717) (ZH)
    [Instagram](https://www.instagram.com/p/DfKvpmvgUoO/) (ZH-HK)
    [X/xiax0603](https://x.com/xiax0603/status/2116550883018494257) (ZH)
    [Facebook/老N顯示卡](https://www.facebook.com/61579313407097/posts/122190692660977113/) (ZH-HK)
    [Facebook/Coolaler fans](https://www.facebook.com/coolalerfans/posts/1706720778130729/) (ZH-HK)
    [Facebook/Fier De Mon PC](https://www.facebook.com/FierDeMonPC/posts/1457447876541008/)(FR)
    [PCGH Extreme forum](https://extreme.pcgameshardware.de/threads/nv-uefi-unlocker-modder-schalten-zusaetzliche-ki-leistung-bei-aelteren-geforce-gpus-frei.679185/) (DE)
    [Hacker News](https://news.ycombinator.com/item?id=50272846) (EN)
    [Global Computer Community](https://globalcomputercommunity.com/index.php?/forums/topic/75-nv-uefi-unlocker-tensor-caps-lifted-in-windows-but-watch-the-board-power/)(EN)
    [Inven](https://www.inven.co.kr/board/party/6292/2046)(KO)
    [Bahamut forum "RTX 20/30/40 AI unlock compilation"](https://forum.gamer.com.tw/C.php?bsn=85831&snA=66) (ZH-TW, continuously updated thread)
    [Threads/so_budget_pc](https://www.threads.com/@so_budget_pc/post/DfRoUFpk_iA/) (ZH-TW)
    [Threads/PCDIY!](https://www.threads.com/@pc_market/post/DfPj-cQk4Kg/) (ZH-TW)
    [Threads/5min_ai](https://www.threads.com/@5min_ai/post/DfQgHJwmM9Q/) (ZH-TW, RTX 4060 laptop hands-on)
    [Instagram/PCDIY!](https://www.instagram.com/p/DfPj-eCE-HJ/) (ZH-TW)
    [Facebook/HKEPC](https://www.facebook.com/hkepc/posts/1573603334784893) (ZH-HK, 2080+ reactions)
    [Facebook/TangComputer](https://www.facebook.com/TangComputer/posts/1749128727213602) (ZH-TW)
    [Facebook/Vibe Coding Taiwan (3080 Ti hands-on)](https://www.facebook.com/groups/vibecodingtaiwan/posts/1102733862615084/) (ZH-TW)
    [X/hkepcmedia](https://x.com/hkepcmedia/status/2116590211350335552) (ZH-HK)
    [Reddit/r/DIY_Geeks](https://www.reddit.com/r/DIY_Geeks/comments/1xlbyh8/opensource_nv_uefi_unlocker_lifts_tensor_core/) (EN)
    [Reddit/r/NewMaxx](https://www.reddit.com/r/NewMaxx/comments/1xjratw/new_uefi_tool_lifts_nvidias_tensor_cap_on_rtx_20/) (EN)
    [Reddit/r/fosswire](https://www.reddit.com/r/fosswire/comments/1xl79do/opensource_nvuefiunlocker_tool_removes_nvidia/) (EN)
    [Reddit/r/Amd_Intel_Nvidia](https://www.reddit.com/r/Amd_Intel_Nvidia/comments/1xf014g/modders_unlock_hidden_ai_performance_on_nvidia/) (EN)
    [Reddit/r/LocalLLaMA "GPU unlocks (FP32 accumulation)"](https://www.reddit.com/r/LocalLLaMA/comments/1xgaapw/gpu_unlocks_fp32_accumulation_why_can_it_be/) (EN)
    [X/Pureinfotech](https://x.com/Pureinfotech/status/2117291128051700105) (EN)
    [X/qwerty__cs](https://x.com/qwerty__cs/status/2116136655719371131) (EN)
    [Instagram/ufd_tech](https://www.instagram.com/reel/De-ToVCgoRJ/) (EN, 120K+ likes)
    [Instagram/moddersinc](https://www.instagram.com/p/DfPiPqrG1CO/) (EN)
    [Instagram/code_signals](https://www.instagram.com/p/DfNV9ywFWPG/) (EN)
    [Instagram/classified.ai](https://www.instagram.com/reel/DfhO_Axgs2-/) (EN)
    [Guru3D forum thread](https://forums.guru3d.com/threads/modders-report-up-to-75-higher-ai-compute-on-geforce-rtx-20-30-and-40-cards.462390/) (EN)
    [Reddit/r/tomshardware](https://www.reddit.com/r/tomshardware/comments/1xl6s42/opensource_usb_tool_unlocks_nvidias_halfspeed_gpu/) (EN)
    [Reddit/r/HighVRAMHardwareWatch](https://www.reddit.com/r/HighVRAMHardwareWatch/comments/1xltzjg/opensource_usb_tool_unlocks_nvidias_halfspeed_gpu/) (EN)
    [Facebook/Tom's Hardware](https://www.facebook.com/tomshardware/posts/an-open-source-uefi-tool-nv-uefi-unlocker-lifts-nvidias-tensor-rate-cap-on-rtx-2/1542242557940157/) (EN)
    [Threads/@pzman3d](https://www.threads.com/@pzman3d/post/Df8zQyikyuj/) (ZH-TW)
  - **Personal practice records and independent writeups**: [Xiaoluobo blog "Unlocking FP16 compute on NVIDIA GPUs"](https://www.milobo.moe/2026/1966/) (ZH, personal practice write-up)
    [bailu974 "Secure Boot laptop practice record"](https://github.com/bailu974/nv-uefi-unlocker-on-SecureBoot) (ZH, stuck-key patch + Insyde per-file trust + ESP-resident deployment)
    [shisa84 "RTX 3060 unlocked vs RTX 5050: ComfyUI benchmark"](https://shisa84.github.io/rtx3060-unlocked-vs-rtx5050-comfyui/) (EN, v2.1.11 how-to + time/energy A/B across three workflows)
    [GitCode blog "Black screen or BSOD after unlock: full recovery & troubleshooting guide"](https://blog.gitcode.com/bf3d0aaaa2d69cfd458f5cdbf0942826.html) (ZH, troubleshooting-focused)
    [Bilibili "RTX 3080 Ti unlock — full walkthrough"](https://www.bilibili.com/opus/1266090375307591685) (ZH, viewer practice write-up)
    [GitCode blog "nv-uefi-unlocker community lineage and acknowledgements"](https://blog.gitcode.com/378fd52307292b3b145d70b50deba70b.html) (ZH)
    [CSDN blog "how to verify the unlock actually took effect"](https://blog.csdn.net/gitblog_00215/article/details/161440400) (ZH)

## Star History

<a href="https://www.star-history.com/?repos=physicsdolphin%2Fnv-uefi-unlocker&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=physicsdolphin/nv-uefi-unlocker&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=physicsdolphin/nv-uefi-unlocker&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=physicsdolphin/nv-uefi-unlocker&type=date&legend=top-left" />
 </picture>
</a>
