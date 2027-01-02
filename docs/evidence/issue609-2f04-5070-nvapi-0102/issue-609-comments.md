# Issue #609 comments

## Comment 1 — @physicsdolphin — 2027-01-02T03:39:17Z — [8298006885](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/609#issuecomment-8298006885)

Thanks for the detailed cross-check — this is **not a contradiction between two read methods**, but the same topology with opposite bit polarity.

- The archived #237 dump is the raw `TPC_GPC` register (`0x820c38`), where **1 = TPC disabled/absent and 0 = active**. `GPC0=0xE1` has bits 5–7 set as the 5-TPC/GPC absent-slot marker plus bit 0 set (TPC0 off), so `(~0xE1) & 0x1F = 0x1E`. `GPC1–GPC4=0xE0` have only the absent-slot high bits set, so `(~0xE0) & 0x1F = 0x1F`.
- Your NVAPI `GetTPCMaskOnGPC` results are already the active-high enabled mask, so they match the `ssdiag`/BAR0 values exactly after inversion: 4 + 5×4 = 24 TPC = 48 SM, consistent with CUDA and the 8/10/10/10/10 SM scheduling groups.
- Caveat on physical mapping: #237 is a different card (ASUS `1043:89E7`, VBIOS `98.05.28.00.99`, driver 617.42) and your MSI card (`1462:5323`, VBIOS `98.05.4A.00.11`, 621.47) only ran `ssdiag --dry-run`, so this confirms the same visible topology class, not that NVAPI bit *n* equals physical TPC *n* on GB205. A same-card, same-boot pair of NVAPI masks and a full BAR0 `TPC_GPC`/`ssdiag` dump — ideally on a card with a different clear bit — is still the test that would settle physical numbering/remapping.

On defect bits: **known NVAPI topology getters do not expose `OPT_TPC_GPCn_DEFECTIVE` / `DISABLE_CP`.** They return only enabled/effective masks. In the open kernel module, the corresponding GR mask controls serve cached `floorsweepingMasks` (`gpcMask`, `tpcMask[]`, `tpcCount[]`, `physGpcMask`, `physGfxGpcMask`, `numGfxTpc`), which have no defect-reason field — a 0 bit cannot distinguish fuse/OFF, protected DEF, absent slot, RECONF, or whole-GPC disable.

- Internal RM has `GR_GET_TPC_RECONFIG_MASK` / `GPU_GET_TPC_RECONFIG_MASK` (plain reconfigurable-TPC mask, not DEF/CP; debug/develop-gated in the open module), with no known standard NVAPI wrapper.
- `GetPSFloorSweepStatus` / `GetVSFloorSweepStatus` are shared NoImpl stubs in the recent NVAPI dispatch tables.
- `NvAPI_GPU_GetRawFuseData` (`0xE0B1DCE9`) exists as an undocumented entry with its own handler, but there is no public output ABI or evidence that it returns TPC defect bits; treat it as unproven.
- On GB205 the actual DEF/CP words read `0xbadf5040 [PRIV_VIOLATION]` from host BAR0 in the #237 dump, so even a full BAR0/`ssdiag` run cannot classify defects; that needs a PLM/firmware/RM privileged path.

So your readings establish an active-topology match, not fuse state, defect classification, or unlockability — exactly as your limitations section says.

## Comment 2 — @kikuomiku727 — 2027-01-02T10:32:58Z — [8304835487](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/609#issuecomment-8304835487)

Small follow-up regarding NvAPI_GPU_GetRawFuseData (0xE0B1DCE9).

Static inspection of nvapi64_impl.dll from Windows driver
621.47 (32.0.16.2147) confirms that the dedicated handler
is effectively a logging-enabled unsupported stub.

- 16 instructions in the implementation.
- Optional diagnostic path resolves to TraceMessage.
- All normal paths return NVAPI_NOT_SUPPORTED (-104).
- No fuse retrieval or output-buffer population observed.

GetPSFloorSweepStatus, GetVSFloorSweepStatus and GetTPCMask
also resolve to the same two-instruction unsupported stub.

No private functions were invoked during this inspection.

SHA-256 of nvapi64_impl.dll:
ef1299ce201da48d63ca3341c1877a103a1510ee6c77c3572caa3b0ac5a4acb2
