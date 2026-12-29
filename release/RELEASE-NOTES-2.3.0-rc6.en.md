# v2.3.0-rc6 (2026-12-29) — pre-release: standard TU11x unlock flow for GTX 16 / CMP 30HX, ssdiag 0.9.13 fixes the 16-series verdict

**This is an incremental pre-release on top of v2.3.0-rc5 (GitHub marks it Pre-release)**; **the latest stable release remains v2.2.1**. It formally brings the 16 series (GTX 16 / CMP 30HX, TU116/TU117) into the mainline standard flow: four-gate 64 KB golden payload + volatile fuse-shadow Row-0/1 re-sense + clean post-Gen3 FLR, with all four PLM gates kept OPEN; it also folds in main work since 2026-12-25 (Quadro override, slow-GOP auto mute, ReBAR fixes) and ssdiag 0.9.13. Release preparation performed zero GPU writes and zero real-hardware transactions.

## 1. What changed

- **Standard TU11x unlock flow for GTX 16 / CMP 30HX (now included in mainline)**:
  - The golden payload is the downstream-proven `v67-tu11x-four-plm.bin`: 64,000 B, SHA-256 `56e5addb843e5562db9fa7b6dade7b2badea08b4d03822bccabcd09c26ced9d8`, four writes to `DEBUGCTRL_PLM 0x0210e0` / `FLOORSWEEP_PLM 0x0210dc` / `XVE_B_PLM 0x088ab4` / `XP3G_PLM0 0x08e1b0` (all `0xffffffff`); no gate is closed.
  - Standard host stage: snapshot 960 fuse shadows (`0x021100..0x021ffc`) → `DEBUGCTRL.SENSE_ZERO` + `FUSE_CTRL=3` Row-0/1 re-sense → `EN_SW_OVERRIDE=1` → restore readable non-masked shadows → clear the three Gen3-disable shadows (`0x021250`/`0x02157c`/`0x021580`) and seven `OPT_SM_SPEED_SELECT_*` shadows (`0x0217d4..0x0217ec`) → verify safety shadows (`PRIV_SEC_EN=1`, `GSP_DEBUG_DIS=1`, SCP not in debug mode, `FUSE_WDATA=0`) → apply XVE/XP Gen3 policy + GPU/upstream-port `LnkCtl2.TLS=3` → read back `LNKCAP`/`LNKCAP2`. `FUSE_WDATA`/`CMD_WRITE` are never touched; no OTP/NVRAM/VBIOS writes.
  - All four PLM gates stay OPEN (keep-open, same as 20/30-series; no gate-close writes). The handoff acceptance mechanism is **stock-signature restore → clean post-Gen3 FLR** (same shape as 30-series), followed by re-applying XVE/XP policy/TLS and capability readback; when `rebar_then_tx` is enabled, the verified ReBAR pair is re-applied after the FLR.
  - TU11x `tpc_unlock` uses the 20-series standard `cmp_fuse_core`/`cmp_fuse_host` logic; required gates are only `DEBUGCTRL_PLM + FLOORSWEEP_PLM` (no `FEAT_PLM`), with the same `all-off`/explicit-list/`tpc_lock` semantics.
  - `make-usbroot.ps1` / `make-usbroot.sh` and `-Family all` now include `tu11x`; `-Family 16` builds a 16-series-only stick (including CMP 30HX `10de:2189`). Rebuilt `assets` verifies `generate-tu11x` produces the pinned `56e5addb…` golden.
  - First mainline field report (issue #382, GTX 1650 `10de:1f82`, TU117, driver 610.88 Legacy): the loader transaction passed (`TPC-EDIT: RESULT OK - active TPC 7 -> 8, SM 14 -> 16`), clean post-FLR and `POST-GOP` intact; in-OS `ssdiag` readback shows 8 TPC / 16 SM. `exit_fw=true` then let Windows boot normally (the default `bootmgfw.efi` chain-load black-screen hang on that host is a separate issue to investigate; `exit_fw` + `BootNext` is a host-specific workaround, not a mandatory upstream configuration).
- **ssdiag 0.9.13: TU11x unlock verdict fixed**:
  - The 16-series route does not write `FEAT_OVR_SM_SPD` (SS0/SS1) and does not open `FEAT_PLM`; SS0/SS1 keeping factory values after FLR (e.g. `0x64245144`/`0x5`) is expected. FEAT SS is not the carrier for TU11x.
  - The TU11x verdict now checks fuse-shadow readback (`EN_SW_OVERRIDE=1`, three Gen3-disable shadows = 0, seven `OPT_SM_SPEED_SELECT_*` shadows = 0, `PRIV_SEC_EN=1`, `GSP_DEBUG_DIS=1`, `FUSE_WDATA=0`) + XVE/XP Gen3 policy/capability (`XP3G_OVR0`/`PRIV_MISC_1`/`LNKCAP`/`LNKCAP2`) + TPC matrix; FEAT SS and 8-gate state print as `[INFO]` on TU11x; the `CANARY` line now says FEAT SS factory values are expected (not the carrier).
  - The output explicitly notes that `OPT_SM_SPEED_SELECT_*` shadows do not mirror into SS0/SS1; readback proves the shadow state/write only and the **effective SM rate still needs a benchmark**.
  - The Turing shifted fuse dump now also prints `OPT_PCIE_BOOT_GEN23_DISABLE 0x02157c` / `OPT_PCIE_BOOT_GEN3_DISABLE 0x021580`.
  - `tools/diag-unlock.py` mirrors the same TU11x verdict, output and CANARY text.
- **Other mainline changes since rc5**:
  - Opt-in Quadro override arms: Turing `0x409654`, Ampere/Ada `0x823808` (off by default); ssdiag default dump covers the full Ampere/Ada FEAT tail and decodes raw override request bits.
  - `console = on|auto|off`: slow-GOP auto mute (median/timeout detection, mutes only the screen mirror, file log continues) for slow-iGPU GOP hang reports.
  - ReBAR: `cya_cfg` activation route (CFG selector derived from advertise), prefer DXE GCD free-MMIO ceiling with `_CRS` fallback; `DLLLA` bit 13 and 32-bit LnkCap fixes.
  - ssdiag 0.9.1–0.9.13 folded in: OVR race multi-GPC/all-RECONF selection and `--all-cards` batch, Hopper GH100 read-only scan, Blackwell GB20x die table/dense slots/TPC matrix fixes, Windows Legacy trigger and `diag-unlock.py` driver-unloaded fixes; docs/evidence archives (e.g. issue #370).

## 2. Verification and build artifacts

- **Host tests**: `cargo xt --offline` → **640 passed / 0 failed / 1 ignored**.
- **EFI builds**: `cargo efi --locked` and `cargo efi-tx --locked` both succeed with zero warnings; `check_efi.py` returns 2 (read-only, `VERDICT: read-only build`) and 0 (TX, `VERDICT: TX build (gated artifact)`); QEMU/OVMF no-GPU negative control **PASS** (read-only banner / enumerate / no-GPU negative / final line).
- **ssdiag regression**: `cargo test --manifest-path tools/ssdiag/Cargo.toml --locked` → **162 passed / 0 failed**; `cargo build --release --manifest-path tools/ssdiag/Cargo.toml --locked` succeeds.
- **Python regression**: `python -m unittest discover -s tools/tests -t tools/tests -p "test_*.py"` → **191 passed** (including new TU11x verdict regression tests).
- **Asset tools**: Windows (`cargo build --release -p assets --locked`) and Linux (WSL `--target x86_64-unknown-linux-gnu`) both rebuilt; `generate-tu11x` produces a 64,000 B file and self-verifies SHA-256 `56e5addb…`.
- **Maker scripts**: `bash -n release/make-usbroot.sh` passes; PowerShell AST parser returns `PS_OK`.

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc6` | TX gated transaction build (1,700,352 B) | `eb0c41d12dec2595a253d0ff69042dea287f1a7f4b03f145eaefd65f5e861054` |
| `BOOTX64.EFI.readonly.2.3.0-rc6` | Read-only negative-control build (647,680 B) | `cfc066aac926546dad62c94b71889963d735b4a2dc86c432e146641f22e29238` |
| `nv-uefi-unlocker-v2.3.0-rc6.zip` | Bundle (8 members; `EFI/BOOT/BOOTX64.EFI` is the TX build above; 1,689,365 B) | `9382d05b1bd15e66ac3c27291a9cd3dffb2f95ff20328633681256bbb7e1961a` |
| `ssdiag-x86_64-windows-0.9.13.exe` | In-OS diagnostic (933,376 B; TU11x verdict fix) | `12ba7dac7bbe6ba4884cdcb309c8c839687c47ee6b59ab131cb57f1f86b4ddea` |
| `SHA256SUMS.2.3.0-rc6` | Checksums for the four assets above (382 B) | `661f01b68b9290f127e8600c6879a96cd607110ca557de951ef5613f1cda5c5e` |

The zip's eight members are `LICENSE`, `README.md`, `SHA256SUMS.txt`, `assets-x86_64-linux`, `assets-x86_64-windows.exe`, `make-usbroot.ps1`, `make-usbroot.sh`, `EFI/BOOT/BOOTX64.EFI`; the inner `SHA256SUMS.txt` covers the other seven members and `sha256sum -c SHA256SUMS.txt` passes after extraction.

## 3. Usage and boundaries

- **16-series users**: use the rc6 zip's `make-usbroot.ps1` / `make-usbroot.sh`; default `-Family all` now includes `tu11x` (or use `-Family 16`). Payloads are generated locally by `assets` or extracted from the pinned driver assets; `v67-tu11x-four-plm.bin` must match SHA-256 `56e5addb…`. Secure Boot requires re-signing the EFI. `tpc_unlock = all-off` is optional and card-dependent per the TPC matrix; `rebar = auto` / `rebar_then_tx` are supported and the verified ReBAR pair is re-applied after FLR.
- **In-OS verification**: use `ssdiag-x86_64-windows-0.9.13.exe`; a TU11x card should show `[PASS] TU11x fuse-shadow:`, `[PASS] TU11x Gen3 policy:` and the TPC matrix, with `VERDICT [turing]: UNLOCKED (TU11x fuse-shadow state live; ...)`. If TPC unlock was not armed but the fuse-shadow state is valid, the overall verdict still holds; `VERDICT` no longer requires FEAT SS0/SS1 or all 8 gates open.
- **Known limitations**:
  - On the issue #382 host, default `bootmgfw.efi` chain-load hung black after `CHAIN-BOUNDARY: StartImage enter`; `exit_fw = true` handed back to firmware and booted Windows normally. `exit_fw` requires Windows Boot Manager before the loader in persistent `BootOrder`; `BootNext` auto-rearm is host-specific. The chain-load hang is tracked separately.
  - The actual SM-rate effect of the `OPT_SM_SPEED_SELECT_*` shadow edits has not been quantified by a benchmark in this repo; ssdiag verifies shadow/policy state only, not clock/throughput deltas.
  - All state (PLM gate changes, fuse-shadow overrides, TPC/Gen3 policy) is volatile and replayed by the loader every boot; a full power cycle restores stock. After STOP/fault/unverified FLR never retry in the same session; fully power off and boot Windows normally.
  - Rollback: restore the previous `BOOTX64.EFI` (e.g. rc5) and remove/restore `tpc_unlock`/`rebar` entries in `tx.ini`; no ESP/VBIOS/NVRAM persistent configuration is changed.
- This is a pre-release for validation and log collection, not recommended as the sole stable dependency.
