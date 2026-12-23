# v2.3.0-rc4 — pre-release: L1.5 power-contract gate corrected (clear `_PR0.._PR3`, fixing #331 rc3 retest failure)

**This is an incremental pre-release on top of v2.3.0-rc3**; GitHub marks it Pre-release, and **the latest stable release remains v2.2.1**. Relative to rc3 / `4c6fea97`, this release contains one functional correction: the L1.5 power-contract gate of `acpi_patch_method = arm_seg+pr3` changed from "rewrite only `_PR3`" to "clear every `_PR0.._PR3` list that references the rule-a `PowerResource._OFF` target". All other rc3 features (multi-board `_CRS` hardening, chain volume selection `chain_target_disk`, ssdiag 0.8.33) are unchanged. Release preparation performed zero GPU writes and zero real-hardware transactions.

## 1. Fix and field evidence

- **rc3 retest symptom (issue #331, Y9000K / GA104S)**: on `v2.3.0-rc3` the loader log showed `PR3 GATE: \_SB_.PC00.PEG1._PR3 ...` and `FINAL 4/4` (14 edits), yet the in-OS `ssdiag` about 8 minutes later still reported `NOT_UNLOCKED`, `CANARY cleared + SS gone`, `POWER: card PMCSR = D3 (0x000b)`, root port D0, RTD3 absent. The `arm_seg+pr3` gate did not retain the unlock.
- **Root cause**: in the Y9000K `ssdt-0a.aml`, `PEG1` has two power-resource lists referencing `PXP_`:
  - `_PR0` body `0x7d19..0x7d21` = `A4 12 06 01 50 58 50 5F` (`Return(Package(1){PXP_})`)
  - `_PR3` body `0x7d28..0x7d30` = the same bytes
  - rc3 rewrote only `_PR3` to `Return(Package(0))+NoOp`, leaving `_PR0` returning `PXP_`.
  - ACPI power-resource model: `_PR0` lists resources required in D0 and `_PR3` lists resources required in D3hot; on a D0→D3hot transition the core first references target `_PR3` resources and then dereferences the old-state `_PR0` resources (same semantics as Linux `acpi_power_transition`). With the stock `{PXP}` in both lists, D0→D3hot keeps the reference and only D3cold releases `_PR3` and calls `_OFF`. Clearing `_PR3` while leaving `_PR0={PXP}` made D0→D3hot release `_PR0` and still call `PXP._OFF` — the opposite of the gate's intent.
- **Fix**: `plan_pr_gate` now scans `_PR0`, `_PR1`, `_PR2`, and `_PR3` and emits a same-length `Return(Package(0))+NoOp` edit (`A4 12 02 00` + `A3` fill, `synth_pr_gate_edit`) for every simple `Return(Package(1){<NameString>})` method resolving to the target PowerResource; log NOTE prefix is now `PR GATE`. Fail-closed behavior is preserved: no matching `_PR0.._PR3` reference, any `_PRx` mentioning the resource but not shaped as a simple single-element `Return(Package)`, or one list method matching multiple rule-a targets refuses the whole plan with zero writes; a same-scope empty list counts as already gated (an empty list in another scope never masks the target). Explicit `_EJ*` paths keep the stock `PXP._OFF`/`POFF`/`GC6I` bodies. The configuration key remains `acpi_patch_method = arm_seg+pr3` (or `arm_seg+pr3:<list>`); no ini change is needed.
- **Y9000K 19-table golden**: now 15 edits = 13 L1 call-edge edits + 2 contract-gate edits: `PEG1._PR0` (`0x7d19..0x7d21`) and `PEG1._PR3` (`0x7d28..0x7d30`) both change from `A4 12 06 01 50 58 50 5F` to `A4 12 02 00 A3 A3 A3 A3`. The full patch engine verify-before-write/read-back passes; `_PR0`/`_PR3` rename/shape refusal and both-empty idempotence tests pass.

## 2. Verification and build artifacts

- **Host tests**: `cargo xt --locked` -> **498 passed / 0 failed / 1 ignored** (including the updated Y9000K `arm_seg+pr3` golden).
- **EFI gates**: `cargo efi --locked` (read-only) and `cargo efi-tx --locked` (TX) both **0 warnings**; `check_efi.py` returns 2 (read-only) and 0 (TX); QEMU/OVMF no-GPU negative control **PASS** (read-only banner / enumerate / no-GPU negative / final line).
- **Assets**:

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc4` | TX gated transaction build (1,464,320 B) | `961587d8c2f9057eedb2c90754570f21b21397950a7d8ac67b53d8e41bd249f3` |
| `BOOTX64.EFI.readonly.2.3.0-rc4` | Read-only negative-control build (637,440 B) | `493e75a4a211c2650a498dfead4b066151174ae21412e7966633d657691f71dc` |
| `nv-uefi-unlocker-v2.3.0-rc4.zip` | Maker bundle (8 members, includes `EFI/BOOT/BOOTX64.EFI` and the updated README; 1,583,574 B) | `8c8d27845240d29063e6050adb6cc0d20995bc680ef6a854130a843c66b31278` |
| `ssdiag-x86_64-windows-0.8.33.exe` | In-OS read/write diagnostic (unchanged from rc3; 654,336 B) | `12b62fb526d64ef4647ab4d5d2ed5f691a4edec81b86dd183fb05a0c0d29a087` |
| `SHA256SUMS.2.3.0-rc4` | Checksums for the four assets above (382 B) | `fa42861df712c8345693519dbf0fef34c00c02d7f9d979edb3fe43738b102593` |

Only the loader was rebuilt (TX and read-only control); the maker asset executables are identical to rc3. `ssdiag 0.8.33` is unchanged and remains on this page; the other rc1 tool assets (`falcgen` 0.3.3, `pe-sbat` 0.1.0, Secure Boot certificate scripts) remain on the v2.3.0-rc1 release page. The zip's eight members are `LICENSE`, `README.md`, `SHA256SUMS.txt`, `assets-x86_64-linux`, `assets-x86_64-windows.exe`, `make-usbroot.ps1`, `make-usbroot.sh`, `EFI/BOOT/BOOTX64.EFI`; the inner `SHA256SUMS.txt` covers the other seven members and passes `sha256sum -c SHA256SUMS.txt` after extraction.

## 3. Usage, issue #331 retest, and boundaries

- **Upgrade / retest (#331)**: replace only the USB stick's (or internal layout's) `EFI/BOOT/BOOTX64.EFI` with `BOOTX64.EFI.2.3.0-rc4`, or use the same file from `nv-uefi-unlocker-v2.3.0-rc4.zip`; keep `tx.ini` unchanged (`i_know_what_i_am_doing = 5`, `acpi_patch = all`, `acpi_patch_method = arm_seg+pr3`). Secure Boot must re-sign the new EFI.
- **Expected log check**: two `PR GATE` NOTEs for `\_SB_.PC00.PEG1._PR0` and `\_SB_.PC00.PEG1._PR3`, each `Return(Package(1){PXP_}) -> Return(Package(0))`; on Y9000K expect **15 edits, 4 tables, `FINAL 4/4`**. `POWER: card PMCSR = D3` may still appear (runtime D3 itself is allowed) — the goal is that the D3 transition no longer invokes `PXP._OFF` implicitly.
- **If rc4 still relocks**: the `_PR0/_PR3` ACPI-core release path is exonerated; next suspects are the `_DSD` `FundamentalDeviceResetTriggeredOnD3ToD0` / driver RTD3 reset and the `NVJT` `_DSM` GC6 capability surface. Please attach the rc4 `loader.log`, full `ssdiag` output, and Windows `nvlddmkm` event logs; an additional `EnableRuntimePowerManagement=0` A/B is useful. **Real-hardware effect awaits the #331 field retest and is not claimed as verified.**
- **Rollback**: switch back to `BOOTX64.EFI.2.3.0-rc3`; the ACPI patch is volatile runtime in-memory table repair, replayed every boot, writes neither firmware nor NVRAM; write tiers keep verify-all-before-write / read-back / rollback; after a STOP or fault never retry in the same session.
- This is a pre-release for validation and log collection, not recommended as the sole stable dependency.
