# Issue #517 comments

## Comment 1 — @Tamat21 — 2026-12-31T16:17:57Z

@a1785917204-dotcom Huge congrats on unlocking a **full 6/6 GPC, 48/48 SM (3,072 CUDA)** retail TU104 RTX 2060 with `v2.3.0-rc7`! Seeing a second independent retail TU104 card (and a 0-DEF full die!) pass the two-pass whole-GPC FLR flow cleanly is awesome — and thanks for capturing the `rebar = auto` + `rebar_realloc = best-effort` `CHAIN: reconnect` hang data point alongside it.

## Comment 2 — @physicsdolphin — 2026-12-31T18:28:37Z

Thanks for the very detailed Run 1/Run 2 A/B and the xHCI sibling observation. The Run 2 hang shape (SBR disconnected sibling `26:00.2` xHCI and restored only `26:00.0`, then `CHAIN: reconnect pass` stalls on the reset sibling) is addressed in current `main` (commit `ea484587`, not in `v2.3.0-rc7`):\n\n- SBR now snapshots every sibling function's BARs, ROM BAR and COMMAND **before** reset, disconnects drivers, and restores all siblings with per-register readback after the target baseline is restored (failure aborts the chain instead of handing a reset sibling to the reconnect pass).\n- The post-SBR vendor check also polls/dumps parent-port state and the GPU WPR2/GFW state is allowed to settle before Stage B/TX proceeds.\n\nCould you retest the same Run 2 (`rebar = auto` + `rebar_realloc = best-effort`, without needing any other changes) using a build from current `main` / the next pre-release, and share the new `loader.log`? If the reconnect hang was the reset xHCI sibling, it should now reach `CHAIN: reconnect pass done` / `StartImage`. Keep the existing ReBAR-disabled config as the safe fallback until the retest confirms it.

## Comment 3 — @physicsdolphin — 2026-12-31T18:33:43Z

@a1785917204-dotcom Prebuilt test binary is now attached to the `v2.3.0-rc7` release page:

**`bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder`**
https://github.com/physicsdolphin/nv-uefi-unlocker/releases/download/v2.3.0-rc7/bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder

SHA-256: `eff9db6520be36e10146361769dfe068a574f40c3e7265955c88cec944571fd1`

Built from `main@ea484587` (includes the A4G-off Stage C auto widening, VRAM marker witness, SBR sibling snapshot/restore + settle polling, and `PackOrder::Before` fix). The in-boot banner still shows base version `2.3.0-rc7` with build timestamp `Fri 2027-01-01 02:32:55 +08:00` — verify the SHA before flashing. Back up the existing `EFI/BOOT/BOOTX64.EFI`, replace it with this file under that name, and share the new `loader.log`.

Please retest the same configuration that previously hung at `CHAIN: reconnect pass` after the sibling xHCI function was reset. The new log should show the pre-SBR sibling snapshot and post-SBR BAR/ROM/COMMAND restore readback, then whether `CHAIN: reconnect pass done` is reached. Share the full `loader.log`.


## Comment 4 — @physicsdolphin — 2026-12-31T18:40:10Z

Follow-up with the concrete rc7 mechanism behind the Run 2 `CHAIN: reconnect pass` hang. Your report has the cleanest A/B evidence for it: Run 1 without ReBAR completes `CHAIN: reconnect pass`; Run 2 with `rebar = auto` + `rebar_realloc = best-effort` runs GPU-SBR and hangs in the same pass.

1. rc7's `GPU-SBR` (`sbr_gpu_impl`) restores only the target function (`26:00.0`) from the claim baseline after the Secondary Bus Reset. SBR resets every function on the GPU device, so sibling functions lose their BAR bases, ROM BAR, and `COMMAND` register (MEM/BME decode off).
2. Stage B's sibling relocation can still find the siblings because `platform::scan` derives their BAR ranges from firmware `GetBarAttributes` bookkeeping, not from the reset live registers. It relocates the sibling BAR addresses. But `rebar_place::begin_dance` saves each sibling's `COMMAND` from the **live post-SBR** register, which is already `0x0000`, and restores that same zero. The end state is: sibling BAR moved, `COMMAND=0`, ROM BAR cleared.
3. `CHAIN: reconnect pass` calls recursive `ConnectController` on every `PciIo` handle except NVIDIA display class `0x03`. Your `26:00.2` USB-C xHCI function is class `0x0c0330`, so the UEFI `XhciDxe` binding is re-attempted against a controller whose MMIO decode is disabled; it blocks in firmware, the log stops after the display-skip line, and `reconnect pass done` / `StartImage` is never reached.
4. Your Run 2 log matches this shape exactly: `GPU-SBR` disconnected `26:00.1/2/3`, restored `26:00.0` only, and the final line is the NVIDIA-display skip inside the reconnect pass.
5. Note that your parent prefetch window also expanded to `[0xa00000000..0x7ff20fffff]` (about 472 GiB) in Run 2, which is a separate variable worth watching on the B450M. But the reset sibling `COMMAND`/ROM state is sufficient to explain the hang, and the new prebuilt test binary fixes that first.

The prebuilt `bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder` snapshots every sibling's BAR/ROM/`COMMAND` before SBR and restores all of them with per-register readback before Stage B runs; Stage B then saves and restores the real command instead of zero. Please retest the same Run 2 configuration and share the new `loader.log` — the log will show the sibling restore readback and whether the reconnect pass now completes. If it still hangs, the log will show whether the large expanded window or another `ConnectController` target is involved.
