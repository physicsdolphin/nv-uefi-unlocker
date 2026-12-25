# v2.3.0-rc4 (replacement build, 2026-12-25) — pre-release: L2 `guard` replaces the retired `_PRx` contract gate (fixes #331 rc4 GPU disappearance)

**This is a replacement pre-release build for v2.3.0-rc4 (GitHub still marks it Pre-release)**; **the latest stable release remains v2.2.1**. On 2026-12-25 the rc4 assets were rebuilt and replaced with the L2 `guard` implementation: the original rc4 L1.5 power-contract gate that cleared `_PR0.._PR3` was proven in the field to make the GPU drop off the bus (issue #331: `Present: False`, `CM_PROB_PHANTOM`), so that route is retired. `acpi_patch_method = arm_seg+pr3` now only aliases `guard`; `_PR0.._PR3`, `_ON`, and `_STA` remain factory-intact. Release preparation performed zero GPU writes and zero real-hardware transactions.

## 1. Fix and field evidence

- **rc4 field symptom (issue #331, Y9000K 2022 82TD / RTX 3080 Ti Laptop `10de:2460`)**: on the old `v2.3.0-rc4` build the loader reported 15 edits / 4 tables / `FINAL 4/4`, with both `PEG1._PR0` and `PEG1._PR3` rewritten to `Return(Package(0))`; once Windows booted the discrete GPU did not enumerate (`Present: False`, `CM_PROB_PHANTOM`, `no NVIDIA display adapter memory ranges found`), with no `nvlddmkm` error in the event log.
- **Old rc4 root cause**: `_PR0.._PR3` is not merely an "implicit trigger list"; it is the ACPI PowerResource reference protocol. Clearing both `PEG1._PR0`/`_PR3` left `PowerResource.PXP_` unreferenced by any power state, dropping its reference count to zero; OS cleanup of unused power resources or the missing `_ON` power-up path then made the GPU disappear from the bus. rc3 cleared only `_PR3` and kept the GPU present but still relocked; rc4 cleared all `_PRx` and lost the device entirely.
- **New L2 `guard` design**:
  - Every classified target's **public method body** becomes same-length `Return(0)+NoOp`: on Y9000K these are `PXP_._OFF`, `PEG1.POFF`, and `GC6I`. Ambient/implicit ACPI-core D3/`_PRx`, `_OS`/`_PS3`, and driver GC6 entries through public targets are all blocked.
  - **`_PR0.._PR3`, `_ON`, and `_STA` remain factory-intact**: the PowerResource reference protocol stays intact, so the GPU no longer falls off the bus due to a zero reference count.
  - **Explicit `_EJ*` paths keep the original implementation**: reverse reachability from GPU-anchored `_EJ*` roots collects non-root methods on paths to selected targets and copies their original bodies into same-scope private helpers (`G000`..); non-root original bodies are never mutated, only explicit-root call sites are same-length renamed to the private copies, and private copies redirect internal calls to other private copies. On Y9000K: `_EJ0 -> G000(PXP_._OFF) -> G001(POFF)/G002(GC6I)`, 4 internal redirects, 954 B helper AML.
  - **Static allowlist, no runtime token**: AML has no try/finally and an early `Return` cannot leak permission; only explicit roots can reach private copies, while ambient callers of a shared intermediate stay on the public no-op path.
  - **UEFI injection**: copy the last valid SSDT referenced by XSDT into `ACPI_RECLAIM`, apply that table's edits and append helper AML to the copy, then same-length rewrite the XSDT entry to point at the copy; the original table is never overwritten, the whole copy is read back, and failures roll back in reverse order. RSDT-only, no host SSDT, target itself an `_EJ*` root, parse/name conflicts, etc. fail closed with zero writes.

## 2. Verification and build artifacts

- **Host tests**: `cargo xt --offline` -> **547 passed / 0 failed / 1 ignored**; guard-focused tests 8/8, including the Y9000K 19-table golden `real_y9000k_guard` (4 source edits, 3 helpers/G000-G002, 4 internal redirects, `_PR0`/`_PR3` untouched, 954 B helper AML).
- **EFI gates**: `cargo efi --locked` (read-only, one pre-existing `marker_bytes` dead-code warning) and `cargo efi-tx --locked` (TX) both build; `check_efi.py` returns 2 (read-only) and 0 (TX); QEMU/OVMF no-GPU negative control **PASS** (read-only banner / enumerate / no-GPU negative / final line).
- **Assets (after replacement)**:

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc4` | TX gated transaction build (1,584,128 B) | `25708038dfc9acf7d6749aded1b5d83ff67f85182963934be83392a16e3571ad` |
| `BOOTX64.EFI.readonly.2.3.0-rc4` | Read-only negative-control build (637,952 B) | `90fd99b6b2e2f646b5c9ad3e922166ce00fc19f94edd46e7d3a6ab29209411a0` |
| `nv-uefi-unlocker-v2.3.0-rc4.zip` | Bundle (8 members; `EFI/BOOT/BOOTX64.EFI` is the TX build above; 1,635,613 B) | `d4730625a9b75e1208596209a32cfb8d43594e4e1eb6d13806d55249bc5430d3` |
| `ssdiag-x86_64-windows-0.8.33.exe` | In-OS diagnostic (unchanged; 654,336 B) | `12b62fb526d64ef4647ab4d5d2ed5f691a4edec81b86dd183fb05a0c0d29a087` |
| `SHA256SUMS.2.3.0-rc4` | Checksums for the four assets above (386 B) | `c4e120c7b6e1b767826f89df7d69bcb51a3169a98d2afe45dc7bb079fd1fa40e` |

The zip's eight members are `LICENSE`, `README.md`, `SHA256SUMS.txt`, `assets-x86_64-linux`, `assets-x86_64-windows.exe`, `make-usbroot.ps1`, `make-usbroot.sh`, `EFI/BOOT/BOOTX64.EFI`; the inner `SHA256SUMS.txt` covers the other seven members and `sha256sum -c SHA256SUMS.txt` passes after extraction.

## 3. Usage, expected #331 effect, and boundaries

- **Upgrade / retest (#331)**: replace only the USB stick's (or internal ESP's) `EFI/BOOT/BOOTX64.EFI` with the new `BOOTX64.EFI.2.3.0-rc4`, or use the same file inside the new zip; keep `tx.ini` unchanged (`i_know_what_i_am_doing = 5`, `acpi_patch = all`, `acpi_patch_method = arm_seg+pr3`, legacy value maps to `guard` automatically). Secure Boot must re-sign the new EFI.
- **Expected log check**:
  - `tier armed (... method guard ...)`;
  - `NOTE GUARD:` summary should show **3 public targets, 3 private helpers, 1 explicit-root redirect, 954 B helper AML**, plus three `GUARD HELPER` lines for G000/G001/G002;
  - 4 source edits: the public bodies of `PXP_._OFF`, `POFF`, `GC6I` become `Return(0)+NoOp`, and the `_EJ0` call site `_OFF` -> `G000`;
  - must show `PASS ... copied to ACPI_RECLAIM`, `PASS XSDT entry[...]`, and `FINAL ... 1 host SSDT helper copy + 1 XSDT repoint`;
  - no `PR GATE` should appear, and `_PR0`/`_PR3` must not be rewritten.
- **Expected effect on the #331 machine**:
  - **The GPU should enumerate normally again** (fixing rc4's `CM_PROB_PHANTOM`): `_PR0`/`_PR3`/`_ON` are factory-intact and the `PowerResource.PXP_` reference protocol is unbroken.
  - **Ambient relock paths should be blocked**: the public bodies of `PXP_._OFF`, `POFF`, and `GC6I` are no-ops, so ACPI-core D3/implicit entries and driver/ambient calls cannot cut the rail through them; the goal is to retain the unlock in hybrid mode (`UNLOCKED` + canary intact).
  - **Explicit hot-switch remains usable**: `_EJ0` traverses the private `G000`/`G001`/`G002` stock-copy chain instead of losing hot-switch to `full_nop` (including the original `M239`/`HTPL` side effects).
  - **Boundaries**: non-standard power-cut entries outside the `_EJ*` closure (direct EC/SMI/WMI), `_DSD` `FundamentalDeviceResetTriggeredOnD3ToD0` / driver RTD3 resets, etc. are not intercepted by this build; if the GPU is back but the unlock still relocks, please supply `loader.log`, `ssdiag`, and `nvlddmkm` events so the next step can target those paths. The new ACPI_RECLAIM copy + XSDT repoint injection has not yet been verified for Windows acceptance on real hardware — it is validated only on host/simulator and the QEMU no-GPU negative control; real-hardware effect awaits the #331 retest and is not claimed in advance.
- **Rollback**: switch back to `BOOTX64.EFI.2.3.0-rc3`; the ACPI patch is volatile runtime in-memory table repair, replayed every boot, writes neither firmware nor NVRAM; write tiers keep verify-all-before-write / read-back / rollback; after a STOP or fault never retry in the same session.
- This is a pre-release for validation and log collection, not recommended as the sole stable dependency.
