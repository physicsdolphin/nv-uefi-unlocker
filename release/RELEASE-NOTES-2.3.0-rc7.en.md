# v2.3.0-rc7 (2026-12-30) — pre-release: whole-GPC two-pass PCIe FLR unlock for Turing (issue #415)

**This is an incremental pre-release on top of v2.3.0-rc6 (GitHub marks it Pre-release)**; **the latest stable release remains v2.2.1**. This release formally brings **whole-GPC unlock for Turing** into the mainline: `gpc_unlock` controls the whole-row GPC/PES latches (explicit `GPCx` lists or `all-off`, which auto-selects every whole-row-disabled GPC that is not all-DEF), and `tpc_unlock` independently resolves the TPC layer afterwards; the standard full-unlock pairing is `gpc_unlock = all-off` + `tpc_unlock = all-off`. On FLR-capable Turing cards the commit path is **stock-signature restore → PCIe FLR → post-FLR topology verification**; TU10x then runs a Pass 2 re-ignition to restore `FEAT_PLM/SS0/SS1/Quadro` wiped by the FLR and **rewrites the ReBAR-related registers** (CFG/CTL or XVE advertise/select) with read-back verification after Pass 2—this is not a full ReBAR/Stage B flow re-run; the Stage B BAR/bridge-window placement is preserved. Any mismatch restores all pre-edit GPC/PES/TPC shadows, issues a corrective FLR and fails closed. This release also folds in #411 multi-root ReBAR and GPU-SBR sibling protection, #425 zero-handle GOP retry, #409 ACPI `_OFF` root-port anchoring, #412 `diag-unlock.py` Ampere verdict fixes, and ssdiag 0.9.14. Release preparation performed zero GPU writes and zero real-hardware transactions. Apart from the #415 external single-card proof and the local TU106 full-die negative control, whole-GPC unlock on the other Turing dies remains a per-card candidate.

**Credits (issue #415, 2026-12-30)**: The whole-GPC two-pass PCIe FLR unlock method was first reported and proven on a Palit GeForce RTX 2060 GamingPro OC 6 GB (TU104-150-A1, `10de:1e89`, VBIOS `90.04.63.00.F7`) by **[@Tamat21](https://github.com/Tamat21)** (external repository: [Tamat21/tu104-gpc0-software-unlock](https://github.com/Tamat21/tu104-gpc0-software-unlock), GPL-2.0). The reporter revived the factory whole-row-disabled **GPC0** (volatile): **30 SM / 1,920 CUDA / 5-of-6 GPCs → 44 SM / 2,816 CUDA / 6-of-6 GPCs**, with stage-by-stage register readback, failure boundaries, and reproducible experimental records. Thank you for the report, the complete readback evidence and the open contribution. The mainline implements the behavior independently and generalizes it to generic `GPCx` / `all-off` with orthogonal GPC/PES/TPC layers; it does not copy the reporter's code or firmware assets.

## 1. What changed

- **Whole-GPC two-pass unlock formalized for Turing (orthogonal GPC/TPC layers; TU102/TU104/TU106/TU116/TU117)**:
  - `gpc_unlock` accepts explicit `GPCx` lists or `all-off` (the two may be combined as a union); suffixes such as `+def`/`:def` are refused. `all-off` auto-selects every `STATUS_OPT_GPC`-disabled whole row whose TPC row is not all-DEF (at least one healthy `[OFF]` TPC recoverable); all-DEF rows stay closed. The GPC layer only clears the selected GPC's `OPT_GPC_DISABLE`/`OPT_GPC_DISABLE_CP`/`OPT_GPC_DEFECTIVE`/`CTRL_OPT_GPC` target bits and target PES shadows (`OPT_PES_DISABLE`/`OPT_PES_DISABLE_CP`/`CTRL_OPT_PES_GPCx`; field width derived from TPC geometry: 4 TPC/GPC = 2 PES, 6 TPC/GPC = 3 PES; factory `[DEF]`/CP preserved), and **never writes TPC shadows**.
  - The TPC layer is resolved independently afterwards: `tpc_unlock`/`tpc_lock` apply only to active GPCs and to the GPC target mask resolved by this layer; explicit `GPCx.TPCy` may only select within an already-selected whole GPC. The standard pairing `gpc_unlock = all-off` + `tpc_unlock = all-off` unlocks every healthy `[OFF]` TPC in active GPCs and newly opened whole GPCs (preserving factory `[DEF]`/CP); `tpc_lock` overrides auto; giving `gpc_unlock` without a TPC layer leaves the target GPC with zero live TPCs and triggers `GpcWithoutTpc` rollback.
  - **Commit path (TU10x)**: GPC/PES/TPC edit + readback of `STAT_*`/`OPT_*`/`DEF`/`CP`/`CTRL` → stock signature restore → **PCIe FLR** (`EN_SW_OVERRIDE` and fuse shadows survive; VBIOS GFW/DevInit re-runs and re-latches topology from the new shadows) → post-FLR verification of `EN_SW/STAT_GPC/OPT/CP/DEF/CTRL/STATUS_TPC/PES/GR_TOPO/RING_ENUM_GPC` + the last active GPC's `GR_GPC_UNIT` (accepts `0xbadf1200`, rejects `0xbadf2025`; never read across a `STAT_GPC`/`RING_ENUM_GPC` mismatch) → **Pass 2**: re-arm BME, re-ignite FWSEC if WPR2 was wiped, rebuild WprMeta/radix/boot with fresh DMA buffers, re-fire the same Booter/V67 payload, verify execution, write `SS0/SS1`, restore the stock signature → rewrite the ReBAR-related registers (CFG/CTL or XVE advertise/select; Stage B placement is preserved, not a full ReBAR flow re-run) and replay the Quadro override, both with read-back verification → handoff.
  - **Commit path (TU11x)**: keeps the standard clean post-Gen3 FLR and needs no Pass 2; GPC edits use the same core and `GpcWithoutTpc` guard, re-verify topology and shadows after `post_flr_verify`, and restore pre-edit shadows + issue a corrective FLR on failure.
  - **Fail-closed rollback**: any post-FLR verification or Pass 2 mismatch → restore all pre-edit GPC/PES/TPC shadows → corrective FLR → verify the original active-GPC count → return `ETpcEdit`; never hand off a half-applied state and never retry in the same session. `TPC-EDIT` validates the die and unlock mode twice from raw `PMC_BOOT_0` (after detach+claim and before any MMIO/FLR); unknown/unsupported dies take the skip-class zero-write `ETpcUnsupported` path instead of reading the Turing gate table.
  - **Same assets**: TU10x continues to use the default all-gates 12-write `v67-tu10x-four-plm.bin` (64,000 B, SHA-256 `91065d9543d3f35b41a9dfef78ed6afcf7599d2c0aa19bfd2feb9aedb388b123`, FNV-1a32 `0xa3e49685`); TU11x uses the four-gate `v67-tu11x-four-plm.bin` (SHA-256 `56e5addb…`). No custom two-pass payload is required; `FUSE_WDATA`/`CMD_WRITE` are never touched.
- **Evidence and boundaries (#415 + local negative control)**:
  - **#415 external first proof**: TU104 RTX 2060 `10de:1e89`, 30 → 44 SM, 5 → 6 GPCs; `STAT_GPC 0x1→0x0`, `RING_ENUM_GPC 5→6`, `GR_TOPO 0x06030005→0x06030006`, `PPRIV_GPC5 0xbadf2025→0x0`; factory `[DEF]` `GPC4.TPC0`/`GPC5.TPC1` stay disabled, so 44 SM is that card's healthy ceiling; WMMA FP16→FP32 29.76 → 77.83 TFLOPS. Stock signature restored before FLR and after Pass 2; a full power-off for ~5 s returns it to 30 SM (volatile).
  - **Local negative control (TU106 RTX 2070 `10de:1f07`, full die 3 GPC × 6 TPC = 18 TPC / 36 SM)**: with zero target shadow writes, the full chain `TPC-EDIT → FLR → post-FLR verification → Pass 2 → ReBAR register rewrite/Quadro replay → Windows handoff` passed. Post-FLR `EN_SW=0x1`, `STAT_GPC=0x38` and all shadows survived; `GR_TOPO 0x08040003`/`RING_ENUM_GPC 0x3` remained consistent; `FEAT_PLM/SS0/SS1` were wiped by FLR and restored by Pass 2 to `0xffffffff/0x88888888/0x8`; the log shows that after the two-pass reset the XVE `CFG 0x88dcc`/`CAP 0x88bbc` returned to stock while `CTL 0x88bc0` kept `0xd01`, after which the loader rewrote CFG/CTL and verified read-back; Windows booted with PnP ProblemCode 0. This negative control validates only the two-pass mechanism itself (topology stayed 3 GPC / 18 TPC / 36 SM), not a real whole-GPC unlock.
  - **T10 / non-FLR boundary**: #415 and mainline re-check confirmed T10 (`10de:1e37`) has `PCIe DEVCAP = 0x00648de1`, bit28=0 (no FLR advertised); under PVE VFIO a guest FLR write does not trigger a real reset. The default-OFF experimental marker `\tx-gpc-sbr-test.txt` replaces the post-edit FLR with a parent-port SBR: SBR resets the device but clears `EN_SW_OVERRIDE`/fuse shadows and does not re-run DevInit to refresh `GR_TOPO`/`RING_ENUM_GPC`; the loader then fails closed and rolls back. T10 and other non-FLR cards cannot use the two-pass path yet; SBR is not an FLR substitute.
- **Other changes since rc6**:
  - **#411 (multi-root ReBAR / SBR sibling protection)**: isolate root complexes by `PciRootBridgeIo` Bus descriptors (accept non-bus-0 Root Ports; prevent cross-root pool/config sharing within a segment); before GPU-SBR, disconnect firmware drivers on all sibling PCI functions sharing the same `(seg,bus,dev)` (e.g. VirtualLink xHCI fn2) and prove detachment with `OpenProtocol(Exclusive)`; fail closed as `Failed` without asserting SBR if detach is not proven. This prevents the ExitBootServices xHCI callback hang. PCI capability walking is unified into a shared cycle-/range-checked implementation with 10 new host tests.
  - **#425 (zero-handle GOP retry)**: after Start on a no-iGPU single-GPU host, `LocateHandleBuffer` returning `EFI_NOT_FOUND` (zero GOP handles) is no longer a first-attempt fatal error; retry up to 8 × 250 ms and distinguish "0 GOP handles system-wide" from "GOP handles exist but no target child".
  - **#409 (ACPI `_OFF` root-port anchoring)**: prefer exact `_ADR == bus<<16`; fall back to device-number matching only when no exact match exists, requiring a unique single-`_ADR` scope with a GPU marker; ambiguous/markerless/multi-`_ADR` scopes fail closed. Rust loader and Python `acpi_autoscan` stay in parity with regression tests.
  - **#412 / #392 / #435 (Linux `diag-unlock.py`)**: implement the missing Ampere `_goldilocks_verdict` / `_goldilocks_verdict_ga10x` helpers and GA10X window/burn checks (fixes a NameError during the report phase on Linux Ampere); fix `_bound_driver_name()` reporting `"driver"` for an unbound device; explain Secure Boot lockdown BAR0 `mmap` EPERM; `tools/tests` updated.
  - **ssdiag 0.9.14**: #418 SDEV+VBS WMI fallback (only when registry value is absent and the SDEV table is present; absolute-path PowerShell, 4 s timeout, per-process cache; WMI 0/1 clears, 2/unexpected/failed stays fail-closed, normal path never queries WMI); #388 cleanup of failed temporary pmxdrv deploys (arm `DRIVER_TOUCHED` before the first temp write/SCM touch, delete `%TEMP%\ssdiag-pmxdrv-<pid>.sys`, reuse the already-open exclusive handle to avoid failing a second open); human-readable `StartService` hints (1450/31/577/1275/1084 etc.); #429 clarify OVR-race BAR0 teardown on headless/hybrid/OCuLink/eGPU after PnP disable; #423 FINAL line reports the real transaction state; docs/evidence updates (#169 ZOTAC 3080 whole-GPC6, #432 GB203 read-only topology, etc.).

## 2. Mechanisms and boundaries

### 2.1 Why two-pass FLR refreshes topology while in-place writes cannot

The earlier T10 negative results (`docs/evidence/tu102-t10-gpc0-topology-1225/`) showed that `GR_TOPO` / `RING_ENUM_GPC` are reset/DevInit-latched result registers: host PL0 writes, PRI ring re-enumeration commands, and heavy-secure L3 payload direct writes cannot change them in place. The key correction from issue #415 is: **FLR preserves the software override state (`EN_SW_OVERRIDE=1` + fuse-shadow overrides) while causing VBIOS GFW/DevInit to re-run**; DevInit reads the already-edited fuse shadows, re-enumerates/powers the whole GPC, and re-latches `RING_ENUM_GPC` / `GR_TOPO` / `PPRIV` / `THERM` / `GR_UNIT`.

Boundaries that must be kept:
- **Do not hand-write PLM-protected `THERM_206F0`**: the reporter measured `RING_INTR0=0x100` after hand-writing it; let post-FLR DevInit update `THERM` itself.
- **Do not read `GR_GPC_UNIT` across a `STAT_GPC` / `RING_ENUM_GPC` mismatch**: otherwise the PRI ring can hang with `0xbad00100`; both the readback path and post-FLR verification enforce this.
- **DEF TPCs are not usable SMs**: on the #415 card, separately forcing its two `[DEF]` TPCs to reach 46/48 SM crashed after 5–6 s (`nvlddmkm #153`) or produced 5,224 errors in 15 s; the mainline only recovers healthy `[OFF]` TPCs and preserves factory `[DEF]`/CP.
- **Only a full power cycle truly rolls back**: the state is 100% volatile; a warm reboot keeps `EN_SW_OVERRIDE`, while a full power-off for ~5 s restores stock. `FUSE_WDATA`/`CMD_WRITE` are never written and VBIOS is untouched.

### 2.2 TU10x Pass 2 order and necessity

Turing's `FEAT_PLM`/`SS0`/`SS1` are cleared by FLR (#415 post-FLR readback: `RING_PLM=0xffffff8f`, `SS0=SS1=0x0`), so a second ignition is required:
1. Re-arm PCI BME (`cmd 0x0003 → 0x0007`);
2. Re-ignite FWSEC (`WPR2_HI=0 → WPR2` rebuilt; skipped if WPR2 already exists);
3. Rebuild WprMeta/radix/boot descriptor with fresh DMA buffers and re-fire the same Booter/V67 payload → `FEAT_PLM=0xffffffff`, `SS0=0x88888888`, `SS1=0x8`;
4. Restore the stock signature on the Pass 2 meta page; rewrite the ReBAR-related registers (CFG/CTL or XVE advertise/select) and read them back, then replay and verify the Quadro override;
5. Pass 2 always runs before the verdict, whether or not post-FLR verification passed—FLR also closes the fuse PLM gates, so Pass 2 is what lets the fail-closed rollback write shadows back. This path does not trigger the later "FLR skipped" branch's second reset.

### 2.3 TU11x: standard clean post-Gen3 FLR, no Pass 2

GTX 16 / CMP 30HX (TU116/TU117) already use the rc6 four-gate 64 KB golden payload + Row-0/1 re-sense + clean post-Gen3 FLR; their FEAT block is not the unlock carrier, so `gpc_unlock` edits commit via post-Gen3 FLR + `post_flr_verify` and topology verification without TU10x Pass 2. The `gpc_unlock = all-off` + `tpc_unlock = all-off` layer semantics are identical on TU11x; `GpcWithoutTpc` and fail-closed rollback apply too.

### 2.4 T10 / SBR negative result: not an FLR substitute

- Tesla T10 (TU102 `10de:1e37`) reports PCIe DevCap `0x00648de1`, bit28=0 (no FLR); a same-host TU102 RTX 2080 Ti reports `0x10008de1` (bit28=1). This is a function/VBIOS capability difference, not PVE/BIOS/kernel masking.
- Linux VFIO only calls `pci_try_reset_function()` when `DEVCAP_FLR` is set; a guest "force FLR" on T10 is a no-op.
- The default-OFF `\tx-gpc-sbr-test.txt` tests whether SBR could substitute: on T10, SBR succeeded but cleared `EN_SW_OVERRIDE`/fuse shadows and did not refresh `GR_TOPO`/`RING_ENUM_GPC`; the loader ran fail-closed rollback, Pass 2 restored the base FEAT/SS state, and the transaction returned `ETpcEdit`. **SBR is not FLR**; do not use SBR or D3hot as a substitute for the FLR path, and do not place this marker in normal use.
- FLR-capable TU102/TU106/TU116/TU117 are candidates for the two-pass path; first read `STATUS_OPT_GPC` and `DEVCAP bit28` and verify per card. TU106/TU102 are 6 TPC/GPC (3 PES), so their PES field width is derived geometrically and has not yet been hardware-verified in a real whole-GPC unlock sample (TU104's 4 TPC/GPC = 2 PES was verified by #415).

### 2.5 Runtime and rollback

- All unlock state (PLM gates, fuse-shadow overrides, topology/TPC/Gen3 policy) is volatile and replayed by the loader every boot; a full power cycle restores stock.
- S3 resume bypasses the loader/UEFI, so the GPU reverts to the fuse topology while the driver still remembers the unlocked SM count (the #359 mismatch family); whole-GPC / `tpc_unlock` users should use S4 (replays the loader) or cold boot, not S3.
- Never retry in the same session after STOP/exception/an unverified FLR; fully power off and boot Windows normally.
- The mainline does not write ESP/VBIOS/NVRAM; rollback is simply restoring the previous `BOOTX64.EFI` (e.g. rc6) and removing/adjusting `gpc_unlock`/`tpc_unlock` in `tx.ini`.

## 3. Turing whole-GPC unlock status and evidence

| Die / model (device ID) | Observation / configuration | Status and evidence |
|---|---|---|
| TU104 RTX 2060 6 GB (`10de:1e89`, Palit GamingPro OC) | Factory whole-row-disabled GPC0; #415 reporter hardware run | **Proven (external single-card n=1)**: 30→44 SM / 5→6 GPCs; healthy ceiling 44 SM (2 DEF TPCs preserved); WMMA 29.76→77.83 TFLOPS; full power-off returns 30 SM. Mainline did not copy the patch; it independently implements the generic `GPCx` path from the behavior |
| TU106 RTX 2070 (`10de:1f07`, full die) | 3 GPC × 6 TPC = 18 TPC / 36 SM; local negative control | **Mechanism negative control passed**: zero target shadow writes passed FLR + post-FLR verification + Pass 2 + ReBAR register rewrite/Quadro replay; topology stayed 3 GPC / 18 TPC / 36 SM and Windows booted; does not prove a real whole-GPC unlock |
| TU102 Tesla T10 (`10de:1e37`) | Factory whole-row-disabled GPC0; `DEVCAP bit28=0` | **Not applicable**: no FLR; PVE VFIO force FLR is a no-op; SBR is negative (clears shadows, does not refresh topology). Requires full power cycle; cannot use the two-pass path |
| Other FLR-capable TU102/TU106/TU116/TU117 | Has a whole-GPC disable bit and at least one healthy OFF TPC resolvable by `GpcWithoutTpc` | **Candidate, verify per card**: read `STATUS_OPT_GPC` / `DEVCAP bit28` / TPC matrix first; TU102/TU106 3-PES width and TU116/TU117 whole-GPC paths have no hardware unlock sample yet; this release does not claim full-family validation |
| GA10x / Ada / Blackwell | Not applicable | GA10x `SECURE_FUSE_RESENSE_DISABLE=1` blocks Row-0/1 re-sense; Ada/Blackwell have a different architecture; this method is Turing-only and requires FLR |

**Recommended config (TX build)**:

```ini
i_know_what_i_am_doing = 5
gpc_unlock = all-off
tpc_unlock = all-off
```

Setting `gpc_unlock = all-off` without `tpc_unlock`/`tpc_lock` leaves the target GPC with zero live TPCs and triggers `GpcWithoutTpc` rollback; use explicit `gpc_unlock = GPCx` or `gpc_unlock = GPCx` + `tpc_unlock = GPCx.TPCy` for minimal unlock. The Turing whole-GPC path requires the TX build and the matching golden payload; `quadro` remains ON by default and can be disabled with `quadro = false` / `\tx-no-quadro.txt`.

## 4. Verification and build artifacts

- **Host tests**: `cargo xt --offline` → **669 passed / 0 failed / 1 ignored** (including two-pass GPC/PES/TPC edit and rollback, post-FLR positive/per-field mismatch, `GpcWithoutTpc`, DEF-preserving PES, the TU11x standard flow, and the new PCI cap/SBR host tests).
- **EFI builds**: `cargo efi --locked` and `cargo efi-tx --locked` both succeed with zero warnings; `check_efi.py` returns 2 (read-only, `VERDICT: read-only build`) and 0 (TX, `VERDICT: TX build (gated artifact)`); QEMU/OVMF no-GPU negative control **PASS** (read-only banner / enumerate / no-GPU negative / final line).
- **ssdiag regression**: `cargo test --manifest-path tools/ssdiag/Cargo.toml --locked` → **166 passed / 0 failed**; `cargo build --release --manifest-path tools/ssdiag/Cargo.toml --locked` succeeds (0.9.14).
- **Python regression**: `python -m unittest discover -s tools/tests -t tools/tests -p "test_*.py"` → **205 tests OK**.
- **Asset tools**: Windows (`cargo build --release -p assets --locked`) and Linux (WSL `--target x86_64-unknown-linux-gnu`) both rebuilt; `generate-tu11x` → 64,000 B / `56e5addb…`, `generate-ad102` → 64,000 B / `4964b490…`, and `generate-tu10x --golden all-gates` → 64,000 B / `91065d95…` all match the pinned goldens.
- **Maker scripts**: `bash -n release/make-usbroot.sh` passes; the PowerShell AST parser returns `PS_OK`.
- **Release preparation**: zero GPU writes and zero real-hardware transactions; all hardware facts come from the archived #415 external report, the local TU106 negative control and the T10 negative result.

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.3.0-rc7` | TX gated transaction build (1,816,576 B; includes two-pass whole-GPC, GPC/PES/TPC rollback, SBR experimental marker default OFF) | `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47` |
| `BOOTX64.EFI.readonly.2.3.0-rc7` | Read-only negative-control build (675,840 B) | `4a59debb786d200e9c9dc1c08d2ea789c35420da859de26cef0e5a47de89677f` |
| `nv-uefi-unlocker-v2.3.0-rc7.zip` | Bundle (8 members; `EFI/BOOT/BOOTX64.EFI` is the TX build above; 1,736,399 B) | `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f` |
| `ssdiag-x86_64-windows-0.9.14.exe` | In-OS diagnostic (968,192 B; #418 WMI fallback, #388 cleanup, StartService hints) | `28173cceedc35a68b2794d0096aad07b82b058e2dc90e999d8de49c0429a7c0c` |
| `diag-unlock.py` | Linux in-OS diagnostic script (418,027 B; includes #412 Ampere verdict fixes; run `python3 diag-unlock.py`) | `812145cba0a58a540679ab4c50decaaac087447de4399e8a63a8c18642cf5d83` |
| `SHA256SUMS.2.3.0-rc7` | Checksums for the five assets above (463 B) | `2f475ea394c76d6d8f2f6173f687f2381f944f5d28a47db401a32f5bee250e77` |

The zip's eight members are `LICENSE`, `README.md`, `SHA256SUMS.txt`, `assets-x86_64-linux`, `assets-x86_64-windows.exe`, `make-usbroot.ps1`, `make-usbroot.sh`, `EFI/BOOT/BOOTX64.EFI`; the inner `SHA256SUMS.txt` covers the other seven members and `sha256sum -c SHA256SUMS.txt` passes after extraction. The zip's `assets-x86_64-windows.exe` and `assets-x86_64-linux` were rebuilt from rc7 sources (different hashes from rc6); the README version badge is updated to rc7.

## 5. Usage and boundaries

- **Turing whole-GPC users**: build the USB stick with the rc7 zip's `make-usbroot.ps1` / `make-usbroot.sh`, make sure you use the TX build (`BOOTX64.EFI.2.3.0-rc7`) and the matching golden payload (TU10x default all-gates 12-write `v67-tu10x-four-plm.bin`, SHA-256 `91065d95…`; TU11x four-gate `v67-tu11x-four-plm.bin`, SHA-256 `56e5addb…`), and set `gpc_unlock = all-off` + `tpc_unlock = all-off` in `tx.ini` (or explicit `GPCx` / `GPCx.TPCy`). First confirm FLR support (`DEVCAP bit28=1`) and a recoverable whole-row `STATUS_OPT_GPC`; non-FLR cards such as T10 will refuse/fail-closed rollback—do not use `\tx-gpc-sbr-test.txt` on the normal path.
- **Existing rc6 features unchanged**: 16-series standard unlock, Quadro default ON for 20/30/40 series, 40-series default six-write payload and reversed OVR/ReBAR path, dual ReBAR routes, ACPI `guard`, etc. are preserved; see the `v2.3.0-rc6` notes and `docs/tx-ini.md` / `docs/faq.md`.
- **In-OS verification**: on Windows use `ssdiag-x86_64-windows-0.9.14.exe`; on Linux use the release asset `diag-unlock.py` (`python3 diag-unlock.py`; root is required for read-only BAR0 access). After whole-GPC unlock, expect the new active GPC/TPC counts and `STATUS_OPT_GPC`/`RING_ENUM_GPC`/`GR_TOPO` to match the post-FLR log, and confirm the SM count and `%smid` in CUDA/driver reports; do not rely on `RESULT OK` alone—readback and in-OS verification are the criteria. On the #415 TU104 card, GPU-Z counts TPCs only for some GPCs (reporting 2304 CUDA/144 TMU), while nvapi64/nvcuda/ssdiag/3D report 44 SM/2816 CUDA; trust the driver/CUDA/ssdiag.
- **Known limitations**:
  - Real whole-GPC unlock has only the #415 external TU104 RTX 2060 single-card n=1; the local TU106 RTX 2070 is a full-die negative control and does not prove TU106/TU102/TU116/TU117 unlock. TU102/TU106 3-PES geometry and the TU11x whole-GPC path need per-card readback validation.
  - Only healthy `[OFF]` TPCs are recovered; `[DEF]`/CP are preserved. Forcing DEF TPCs crashes the driver or raises illegal-address errors; the #415 card's healthy ceiling is 44 SM.
  - T10 (`10de:1e37`) has no FLR; PVE VFIO force FLR is ineffective; SBR does not preserve shadows or refresh topology and is not a substitute. `\tx-gpc-sbr-test.txt` is experimental and default OFF; a failed/skipped SBR rolls back.
  - All state is volatile; S3 is incompatible with the topology refresh (use S4/cold boot); after STOP/exception/an unverified FLR never retry in the same session—fully power off and boot Windows normally.
  - Rollback: restore the previous `BOOTX64.EFI` (rc6/rc5), remove `gpc_unlock`/`tpc_unlock` (and `tpc_lock`) from `tx.ini`, and remove `\tx-gpc-sbr-test.txt`; no persistent ESP/VBIOS/NVRAM changes.
- This is a pre-release for validation and log collection, not recommended as the sole stable dependency.
