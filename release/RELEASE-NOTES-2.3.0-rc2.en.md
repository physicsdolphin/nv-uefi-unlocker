# v2.3.0-rc2 — pre-release: root-bridge `_CRS` evaluator supports AML Increment/Decrement (B550I high-MMIO window fix)

**This is an incremental pre-release on top of v2.3.0-rc1**; GitHub marks it Pre-release, and **the latest stable release remains v2.2.1**. The feature set is unchanged from rc1 (full notes: [`RELEASE-NOTES-2.3.0-rc1.en.md`](RELEASE-NOTES-2.3.0-rc1.en.md)); rc2 only fixes the loader's root-bridge `_CRS` AML evaluator, addressing issue #315 where `_CRS` evaluation failed on B550I, Stage B saw only the 288 MiB EFI window, and therefore refused 32 GiB.

## 1. Fix

- **Root cause**: in the Gigabyte B550I AORUS PRO AX official firmware (FHd/FHa; FHc has been removed from the download page), the DSDT's `PCI0._CRS` is a Method that builds `_MAX = base + (len - 1)` with the AML `Decrement` opcode (`0x76`). rc1's `loader/src/acpi_crs_core.rs` returned `increment/decrement opcode unsupported` for `0x75/0x76`, so `_CRS` evaluation failed and fell back to the static template (`Medium`, `pool=None`); Stage B's ceiling was then only the 288 MiB currently allocated in the EFI descriptors, and the 32 GiB demand was refused with `WindowTooSmall` (zero writes).
- **Fix**: implement AML `Increment`/`Decrement` (`0x75/0x76`): read the target's current value, add/subtract one, write it back, and return the new value (matching `_MAX = MIN + LEN - 1`). Added host regression test `increment_decrement_operators_return_new_value_and_update_target`.
- **Verification**: all five DSDT variants extracted from the official FHd firmware (filled with runtime-shaped `BRB/BRL/MBB/MBL/MAB/MAL/MAM` values) now evaluate successfully to the QWordMemory high window; before the fix all failed with `decrement opcode unsupported`. `cargo xt --locked` -> **485 passed / 0 failed**; `cargo efi --locked` and `cargo efi-tx --locked` -> **0 warnings**; `check_efi.py` returned 2 (read-only) and 0 (TX) respectively.
- **Boundary**: B550I does have a high-MMIO ACPI window; the static DSDT's `MBB/MBL/MAB/MAL/MAM` are placeholders patched at runtime by the firmware's `PciRootBridge` DXE driver. Linux dmesg on the same board with Above 4G enabled shows `root bus resource [mem 0x...-0xffffffffff window]`. This release only proves the evaluator can now read the `_CRS` high window; **whether rc2 can actually place a 32 GiB BAR1 and boot Windows on that machine still requires field logs**, so rc2 does not claim 32 GiB success in advance. Release preparation performed zero GPU writes and zero real-hardware transactions.

## 2. Assets

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc2` | TX gated transaction build (1,359,872 B) | `15860dc9cb56b15c27bf1056ddb9f023a9d9e10bde961cc02af32f7e95d20813` |
| `BOOTX64.EFI.readonly.2.3.0-rc2` | Read-only negative-control build (607,744 B) | `50473de89b293674dd8fdfed8e243aa4a493a85b723d0c146776058a2a99e1db` |
| `nv-uefi-unlocker-v2.3.0-rc2.zip` | Maker bundle (8 members, includes `EFI/BOOT/BOOTX64.EFI`; 1,534,072 B) | `e45bc9ba4a09285751f41eb38a250f8b1543b5e33b905739d0be9adad37df5d0` |
| `SHA256SUMS.2.3.0-rc2` | Checksums for the three assets above (283 B) | `9d2f583dc8372699b3d93777284ac2fa45d000403ceb6e2cbd1c5ccb6a15e525` |

Only the loader changed in rc2; **the rc1 tool assets are unchanged** (`ssdiag-x86_64-windows-0.8.31.exe`, `falcgen` 0.3.3, `pe-sbat` 0.1.0, Secure Boot certificate scripts) and remain available on the v2.3.0-rc1 release page. The zip's eight members are `LICENSE`, `README.md`, `SHA256SUMS.txt`, `assets-x86_64-linux`, `assets-x86_64-windows.exe`, `make-usbroot.ps1`, `make-usbroot.sh`, `EFI/BOOT/BOOTX64.EFI`; the inner `SHA256SUMS.txt` covers the other seven members and passes `sha256sum -c SHA256SUMS.txt` after extraction.

## 3. Usage and boundaries

- Upgrade: replace only the USB stick's `EFI/BOOT/BOOTX64.EFI` with `BOOTX64.EFI.2.3.0-rc2`, or use the same file from `nv-uefi-unlocker-v2.3.0-rc2.zip`; rc1 asset/booter/GSP/payload configurations remain valid. Secure Boot must re-sign the new EFI.
- Retest #315 with the same configuration: `i_know_what_i_am_doing = 5`, `rebar = 15/9`, `rebar_realloc = best-effort`, `rebar_then_tx`, `reconnect = off`. Please capture the loader.log `PLATFORM-ACPI`, `PLATFORM-WINDOW`, `REBAR-PLACE` lines and the post-boot `ssdiag` output.
- Rollback: switch back to `BOOTX64.EFI.2.3.0-rc1`; `_CRS` evaluation is read-only and writes neither firmware nor NVRAM; Stage B writes remain under the original transaction discipline.
- This is a pre-release for validation and log collection, not recommended as the sole stable dependency.
