# Issue #508 comments

## Comment 1 — @physicsdolphin — 2026-12-31T18:28:39Z

Thanks for the report and the clean `preload = true` workaround. The black screen at `CHAIN: reconnect pass` with ReBAR enabled matches the SBR sibling-function issue: SBR resets all functions on the GPU device, and previously only the target function's config was restored, leaving the sibling functions with reset BARs/COMMAND for the later reconnect pass.\n\nCurrent `main` (commit `ea484587`, not yet in `v2.3.0-rc7`) now snapshots all sibling functions before SBR and restores their BAR/ROM/COMMAND with readback after the reset, plus post-SBR settle polling. Could you retest with a build from current `main` / the next pre-release and check whether ReBAR now boots **without** `preload = true`? A comparison log with `preload = true` as control would also be useful. If it still hangs without preload, the new loader log will show whether the sibling restore verified and where the reconnect stops.

## Comment 2 — @physicsdolphin — 2026-12-31T18:33:42Z

@Rainy-Scenes Prebuilt test binary is now attached to the `v2.3.0-rc7` release page:

**`bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder`**
https://github.com/physicsdolphin/nv-uefi-unlocker/releases/download/v2.3.0-rc7/bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder

SHA-256: `eff9db6520be36e10146361769dfe068a574f40c3e7265955c88cec944571fd1`

Built from `main@ea484587` (includes the A4G-off Stage C auto widening, VRAM marker witness, SBR sibling snapshot/restore + settle polling, and `PackOrder::Before` fix). The in-boot banner still shows base version `2.3.0-rc7` with build timestamp `Fri 2027-01-01 02:32:55 +08:00` — verify the SHA before flashing. Back up your working `EFI/BOOT/BOOTX64.EFI`, replace it with this file under that name, and share the new `loader.log`.

Please retest with `preload = false` (or remove `preload = true`) to exercise the fixed `CHAIN: reconnect pass`; keep `preload = true` as a control run if you like. The log should now show the SBR sibling snapshot/restore readback and post-SBR settle polling. Share both logs if possible.


## Comment 3 — @physicsdolphin — 2026-12-31T18:40:08Z

Follow-up with the concrete rc7 mechanism behind the `CHAIN: reconnect pass` black screen (this also explains why both 512 MiB and 8192 MiB BAR1 hung for you):

1. rc7's `GPU-SBR` (`sbr_gpu_impl`) restores only the target function (`fn0`) from the claim baseline after the Secondary Bus Reset. SBR resets every function on the GPU device, so the sibling functions (audio / USB-C xHCI / PPC) lose their BAR bases, ROM BAR, and `COMMAND` register (MEM/BME decode off).
2. Stage B's sibling relocation can still find those siblings because `platform::scan` derives their BAR ranges from firmware `GetBarAttributes` bookkeeping rather than the reset live registers; it therefore relocates the sibling BAR addresses. However, `rebar_place::begin_dance` saves each sibling's `COMMAND` from the **live post-SBR** register, which is already `0x0000`, and restores that same zero. The end state is: sibling BAR moved, `COMMAND=0`, ROM BAR cleared.
3. `CHAIN: reconnect pass` calls recursive `ConnectController` on every `PciIo` handle except NVIDIA display class `0x03`. A sibling function is not class `0x03`, so firmware drivers (typically UEFI `XhciDxe` for the USB-C xHCI function) are rebound and started against a function whose MMIO decode is disabled. The driver blocks in firmware, the log stops after the display-skip / never reaches `reconnect pass done`, and the machine appears black/frozen.
4. This is independent of BAR1 aperture size: 512 MiB and 8192 MiB both go through the same SBR path, so both reset the sibling config in the same way.
5. `preload = true` works around the failure because `chain_load_bootmgfw` calls `start_preloaded()` before `chain_load_bootmgfw_inner()`, skipping the entire `CHAIN` reconnect pass. (`output = ultrafast` also skips that pass, which is why our own Z170-A ultrafast validation did not expose it.)

The prebuilt `bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder` snapshots every sibling's BAR/ROM/`COMMAND` before SBR and restores all of them with per-register readback before Stage B runs; Stage B then saves and restores the real command instead of zero. Please retest with `preload = false` and share the new log — it will show the sibling restore lines and whether `CHAIN: reconnect pass done` is reached.
