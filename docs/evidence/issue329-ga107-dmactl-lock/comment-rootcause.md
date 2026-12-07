**Root cause identified — a v2.2.0 regression in the loader's Falcon reset ordering, not a GA107 or Q370 platform incompatibility.**

## Mechanism

Your log pins it down precisely:

- Before the reset, GSP is fully readable: `BCR=0x1` (Falcon core selected, VALID), `CPUCTL=0x10` (halted), `DMACTL=0x80`.
- Right after the reset pulse, `DMACTL 0x11010c` reads `0xbadf5620` → `poll inaccessible` → fatal `EIO`.

`0xbadf5620` is the Falcon PRI **privilege-lockdown** poison. On GA10x the engine reset wipes BCR back to `0x110` (RISC-V core selected), and while RISC-V is selected the Falcon register block reads locked. Upstream `kflcnSwitchToFalcon_GA102` (open-gpu-kernel-modules, `kernel_falcon_ga102.c`) is documented as: *"Switch the core to FALCON. **Releases priv lockdown.** Should not be called while in reset. See bug 200586493."* — the BCR→Falcon switch is exactly what re-opens the block.

v2.2.0 carries a DMACTL scrub poll added 2026-12-01 for a Turing scrub race (gpu-unlock PR [#294](https://github.com/Zagitta/gpu-unlock/pull/294)). It runs **before** the BCR switch. On your GA107 the post-reset Falcon block is locked, so the poll reads `0xbadf5620`, which the poll classifies as a hard `EIO` (inaccessible) rather than a tolerated timeout — `falcon_reset` aborts before it ever reaches the BCR switch that would release the lockdown. Same shape on SEC2 (tolerated there, "proceeding without it"), fatal on the GSP/FWSEC path.

## Why no 30-series card hit this before

- #195 (v2.1.10) and #277 (v2.1.12-rc4) predate the DMACTL poll entirely.
- The lock-after-reset behavior is die-specific: our #323 archive (GA102 2216 / Z690, **the same v2.2.0**) shows post-reset `BCR=0x110` with DMACTL still readable — the poll passes there and the full chain completes. GA107 locks the block where GA102 does not.
- The kernel's GA102 scrub wait (`kflcnWaitForResetToFinish_GA102`) polls **HWCFG2 only**; the DMACTL poll is a TU102-specific workaround that should not have been applied unconditionally. In your log the HWCFG2 bit12 wait already passed silently (scrub done, engine out of reset) — the abort is purely the poll ordering.

So: no missing GA107 initialization prerequisite, no RTD3/cold-boot/SEC2-scrubber root cause on your side. Your diagnostics were consistent with a healthy card.

## Fix

Move the DMACTL scrub poll **after** the BCR→Falcon switch (safe per bug 200586493: the switch only runs once HWCFG2 confirms the reset finished). Turing semantics are preserved. We are implementing this locally and will follow up here once a fixed build is staged; a retest on your machine is welcome but optional.

## State of your card

The abort happened before any selector write; your HANDOFF-OUT confirms the card stayed locked and Windows took over normally. Nothing was left half-written — a normal power cycle is all that is needed, and the no-same-session-retry rule was correctly observed. The earlier `scrubber did not complete` line is non-fatal on GA10x (community chain shape; the scrubber handoff is not a GA10x prerequisite).

Thanks for the complete log — the AUTH-SCAN differential plus the pre/post-reset DMACTL contrast is exactly what pinned this down.
