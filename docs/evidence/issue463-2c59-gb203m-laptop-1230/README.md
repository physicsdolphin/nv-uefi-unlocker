# Issue #463 — RTX 5080 Laptop GPU（GB203M `10DE:2C59`）/ ASUS Zephyrus G14 GA403WW: read-only topology 30/42 TPC = 60/84 SM (2026-12-30)

Source: [Issue #463](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/463) (reporter `ramglacier88`, submitted 2026-12-30T16:30:49Z; archived 2026-12-31)

## Headline

- **Diagnostic-only Blackwell laptop sample**: NVIDIA GeForce RTX 5080 Laptop GPU, **GB203M (GB203)**, `10DE:2C59`, SUBSYS `39C81043`, VBIOS `98.03.5c.00.86`; ASUS ROG Zephyrus G14 GA403WW, AMD Ryzen AI 9 HX 370, BIOS `GA403WW.312`; Windows 11 26H2 `26300.10253`, driver `621.47`; `ssdiag 0.9.14` full diagnostic from elevated PowerShell.
- **No unlock attempted**: no experimental TPC unlocking transaction, no manual fuse modifications, no VBIOS modification; diagnostic temp probe driver removed on exit. Final verdict `NOT_UNLOCKED`; no CUDA runtime SM verification or benchmarks.
- **Read-only topology**: full die **7 GPCs / 42 TPCs / 84 SMs**; active **6/7 GPCs**, **30/42 TPCs**, **60/84 SMs**. Six `TPC0` positions reported `[OFF]` across the six active GPCs; one additional GPC is completely disabled.
- **Unclassified cuts**: `OPT_TPC_DEFECTIVE` and `DISABLE_CP` returned unreadable `badf5040`; therefore the six disabled TPC0 positions cannot currently be classified as healthy or defective. The completely disabled GPC also remains unclassified.
- **Tensor fuse inspection**: `FUSE_SS_FMLA32 = 3`, `FUSE_SS_IMLA1/2/4 = 3`, other reported selectors 0; ssdiag notes Blackwell selector 3 corresponds to approximately half throughput for the relevant operations.
- **Related**: #237 (Blackwell topology/fuse investigations). Blackwell unlocking is currently unsupported by the transaction mechanism; no hardware mods, performance claims, or successful unlock claimed.

## Files

| File | Description |
| --- | --- |
| `issue-463-body.md` | Issue body snapshot |
| `ssdiag-results-redacted.txt` | Full redacted ssdiag 0.9.14 output (57,147 B) |
| `SHA256SUMS.txt` | Archive manifest |
