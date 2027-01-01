# Discussion #502: [Success Report] — RTX 2060 (TU106) TPC Unlock

- Author: @Cielight0
- Created: 2026-12-31T11:48:53Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/502
- State: —
- Labels: —
- Archived: 2027-01-01

## Original body

Success Report — RTX 2060 (TU106) TPC Unlock

1. Executive Summary
The compute unit (TPC/SM) unlock on the RTX 2060 (6 GB, TU106) via nv-uefi-unlocker (v2.3.0-rc7) succeeded: the card went from its stock configuration (1920 shaders) to 2304 shaders (36 SMs) using tpc_unlock = all-off. In-game impact is confirmed in Bright Memory (65 → 70 FPS, roughly +7 to +8%), with real-world performance now constrained by the stock Power Limit and cooling solution rather than core count.

2. Validated Hardware & Software Configuration
Target GPU: NVIDIA GeForce RTX 2060 (TU106 die, 6 GB GDDR6, 192-bit bus)
Tool: nv-uefi-unlocker (v2.3.0-rc7) via EFI USB drive
Retained tx.ini settings (stable profile):
i_know_what_i_am_doing = 5
tpc_unlock = all-off
Verification checkpoints: confirmed via GPU-Z (2304 active shaders) with no blocking errors at boot.

3. Results & Measurements
Metric	Before (stock)	After (all-off)	Delta / Notes
CUDA Shaders	1920	2304	+384 (+20%, matching a non-Super RTX 2070 core count)
FPS (Bright Memory)	65 FPS	70 FPS	~+7.7% (capped by TDP and heatsink)
Memory Subsystem	6 GB / 192-bit	6 GB / 192-bit	Unchanged (remains the main gap vs. an 8 GB / 256-bit 2070)

4. Discarded Attempts & Encountered Limits
ReBAR override via tx.ini (rebar_then_tx = 1): EFI payload refused to boot. 
<img width="382" height="543" alt="image_28b860" src="https://github.com/user-attachments/assets/96bd6b57-5713-4350-a442-d1df5c879629" />

