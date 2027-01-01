## Comment IC_kwDOVXjgVM8AAAAB66CtGA — @PartyCloud-Tech — 2026-12-31T07:54:50Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/491#issuecomment-8248143128

<img width="393" height="550" alt="my gpu " src="https://github.com/user-attachments/assets/203c4ff4-fbb7-4b97-84f2-1bd15ab2873d" />

this is my GPU Z screenshot, i bleive your mod will change highest performance output for this (i can only imagine going from 1792 cuda cores to 2.5k cuda cores :)  )

## Comment IC_kwDOVXjgVM8AAAAB67veIg — @physicsdolphin — 2026-12-31T09:19:53Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/491#issuecomment-8249925154

Thanks for the report. One important clarification first: the RTX 3050 4 GB Ada Laptop GPU (RTX 3050A) is an **AD107 Ada** die, not an Ampere GA10x 30-series die, even though it carries a 30-series name. That matters for what is and is not unlockable.

**Why disabled CUDA cores cannot currently be unlocked (30-series / fused-off SM limit):**

- On Ampere 30-series, disabled TPCs/SMs are protected by the fuse/OPT floorsweep layer. To recover them the host has to re-sense the volatile fuse shadows, which requires clearing `SECURE_FUSE_RESENSE_DISABLE (0x821058)` and `DISABLE_SW_OVERRIDE_STATUS (DSOV)`. On retail 30-series silicon `0x821058=1` / `DSOV=1` rejects the heavy-secure clear; our 6-, 27- and 59-write payload attempts (even with 13/13 PLM gates open) all stop at `ResenseBlocked`, and direct OPT-shadow writes are dropped. It is a hardware/OTP-level write rejection, not a missing PLM gate, so there is currently no working software path to add SMs/cores on 30-series.
- On Ada AD107, the standard UEFI loader path supports explicit `tpc_lock` only, not an unlock. Ada's experimental `ssdiag --ovr-race` route can only try to cancel **plain RECONF** cuts; it cannot recover fuse/OFF/DEF cuts, and it is not a general core-unlock solution. Without an `ssdiag` readback of `OPT/DEFECTIVE/RECONF/OVR` we also cannot tell which cut shape this 3050A has — a laptop 3050A usually has several disabled TPCs/whole-GPC rows, and expecting 1792 → ~2.5k CUDA cores is not something the current tool can promise.

**What can still be executed:**

The other unlock features are separate from core-count unlocking and are available on the standard path: SS0/SS1 selector/rate (Tensor) unlock, Quadro feature override, and ReBAR on platforms that expose a usable BAR window. For an AD107 Ada card they run through the standard ADA (`ad102` asset family) flow; the loaders/UEFI transaction, Windows handoff, and readback diagnostics (`ssdiag`) can all be executed as usual. ReBAR support in particular is laptop/platform-dependent and is not guaranteed.

If you would like a concrete answer on the 3050A's cut shape, please attach a read-only `ssdiag 0.9.14` output for this GPU (the TPC matrix plus `STATUS_OPT_GPC`, `OPT/DEFECTIVE/DISABLE_CP/RECONF/OVR`, `PMC_BOOT_0`, and exact PCI ID/SUBSYS). GPU-Z alone does not distinguish RECONF from fuse/OFF/DEF cuts. That will tell us whether there is even an experimental OVR-race candidate, while the standard SS/Tensor/Quadro/ReBAR unlocks can still be tested normally.

## Comment IC_kwDOVXjgVM8AAAAB67xo4A — @physicsdolphin — 2026-12-31T09:21:34Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/491#issuecomment-8249960672

@PartyCloud-Tech  **Correction/follow-up** after re-checking the Ada side: yes — the RTX 3050 4 GB **Ada** Laptop GPU ("RTX 3050A") does exist and uses the **AD107 Ada** die (same die family as the RTX 4050 Laptop), although it is branded as a 30-series part. My earlier blanket statement was too pessimistic for this specific card.

Please first run the read-only `ssdiag 0.9.14` scan on this GPU and attach the **TPC matrix / REC scan** (especially `STATUS_OPT_GPC`, per-GPC `STATUS/OPT/DEFECTIVE/DISABLE_CP/RECONF/OVR`, `PMC_BOOT_0`, and the exact PCI ID/SUBSYS). We need to see how many **plain `[REC]`** cuts it has. If the disabled TPCs are plain RECONF cuts without OPT/DEF/CP overlap, the recovery should follow the **RTX 4050 Laptop AD107 OVR-race recipe** (issue #369): likely **1 or 2 REC TPCs** on this 14-SM 3050A, i.e. 2 or 4 SM / 256 or 512 CUDA cores recovered, which for this class of card typically translates to roughly **10–20% performance gain** depending on workload and power limit.

The 4050-style route is:

1. Build/boot the Ada UEFI flow with the dual-gate payload that leaves `RECONFIG_PLM` open (`v67-ad102-feat-reconf-open.bin` placed as `\v67-ad102-four-plm.bin`, plus empty `\tx-ada-feat-only.txt`), as documented for #369.
2. In Windows (Administrator), run `ssdiag --ovr-race --sync-wpr --select <your-device-id>` (use the exact PCI ID, or an explicit `--gpc`/`--ovr-mask` subset from the scan). The tool will print the 12-slot REC scan and perform the timed OVR race.
3. After a successful OVR race, `GPC_OVR` stays in `RECONF` and `RECONFIG_PLM` stays open. Do **not** use Device Manager disable/enable, `pnputil /restart-device`, or driver reinstall directly — that can produce Code 43 (`SEC2_MBOX0=0x9F`); every later device/driver reinitialization must go through `ssdiag --ovr-race --sync-wpr --select <id>` (see issue #416 warning).

The standard non-core unlocks (SS/Tensor rate unlock, Quadro override, ReBAR where the platform supports it) can still be executed normally through the Ada `ad102` asset family. If you send the full `ssdiag` dump/TPC matrix first, we can confirm whether there are 1 or 2 REC cuts and whether the OVR-race path is applicable before you run it.

## Comment IC_kwDOVXjgVM8AAAAB68f04w — @PartyCloud-Tech — 2026-12-31T09:57:15Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/491#issuecomment-8250717411

thanks for the response i shall reply you with these scans soon

## Comment IC_kwDOVXjgVM8AAAAB69dPFg — @PartyCloud-Tech — 2026-12-31T10:43:50Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/491#issuecomment-8251723542

[Download RTX3050A-Diagnostic-Redacted.txt](https://github.com/user-attachments/files/37048352/Download.RTX3050A-Diagnostic-Redacted.txt)

waiting for your incredible work and reply thanks!

also one thing to mention [GPU's 14 active SMs are correctly detected, and the TPC scan reports [PASS]. That means we have useful diagnostic evidence ]

personally i little disappointed after reading the report ;/  but i guess you r the magic person soo...  
but overall it is what it is but i hope this help u in research purpose of some sort also i have Redacted some info that i think would be a little personal though its not related to the gpu. thanks for your attention
