# Issue #463 — RTX 5080 Laptop GPU（GB203M `10DE:2C59`）/ ASUS Zephyrus G14 GA403WW: read-only topology 30/42 TPC = 60/84 SM (2026-12-30)

Source: [Issue #463](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/463) (reporter `ramglacier88`, submitted 2026-12-30T16:30:49Z; archived 2026-12-31)

## Headline

- **Diagnostic-only Blackwell laptop sample**: NVIDIA GeForce RTX 5080 Laptop GPU, **GB203M (GB203)**, `10DE:2C59`, SUBSYS `39C81043`, VBIOS `98.03.5c.00.86`; ASUS ROG Zephyrus G14 GA403WW, AMD Ryzen AI 9 HX 370, BIOS `GA403WW.312`; Windows 11 26H2 `26300.10253`, driver `621.47`; `ssdiag 0.9.14` full diagnostic from elevated PowerShell.
- **No unlock attempted**: no experimental TPC unlocking transaction, no manual fuse modifications, no VBIOS modification; diagnostic temp probe driver removed on exit. Final verdict `NOT_UNLOCKED`; no CUDA runtime SM verification or benchmarks.
- **Read-only topology**: full die **7 GPCs / 42 TPCs / 84 SMs**; active **6/7 GPCs**, **30/42 TPCs**, **60/84 SMs**. Six `TPC0` positions reported `[OFF]` across the six active GPCs; one additional GPC is completely disabled.
- **Unclassified cuts**: `OPT_TPC_DEFECTIVE` and `DISABLE_CP` returned unreadable `badf5040`; therefore the six disabled TPC0 positions cannot currently be classified as healthy or defective. The completely disabled GPC also remains unclassified.
- **Tensor fuse inspection**: `FUSE_SS_FMLA32 = 3`, `FUSE_SS_IMLA1/2/4 = 3`, other reported selectors 0; ssdiag notes Blackwell selector 3 corresponds to approximately half throughput for the relevant operations.
- **Related**: #237 (Blackwell topology/fuse investigations). Blackwell unlocking is currently unsupported by the transaction mechanism; no hardware mods, performance claims, or successful unlock claimed.

## Follow-up (2026-12-31): second GB203M sample corroborates the topology/fuse pattern

Comment [`8242764978`](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/463#issuecomment-8242764978) from `marpid` adds a second, independent GB203M laptop sample:

- **Platform**: Razer Blade 18 (`RZ09-0529`, board `KI8110`), Intel Core Ultra 9 275HX, 64 GiB RAM (2×32 GiB @ 5600 MT/s), BIOS `4.01` (2026-05-19); RTX 5080 Laptop GPU `10DE:2C59` REV_A1, SUBSYS `300F1A58`, VBIOS `98.03.5C.40.26`, BDF `02:00.0`; Windows 11 26H2 build `26300.10251`, driver `621.47` (`32.0.16.2147`, LEGACY); `ssdiag 0.9.14` read-only.
- **Same topology**: full die **7 GPCs / 42 TPCs / 84 SMs**; active **6/7 GPCs**, **30/42 TPCs**, **60/84 SMs** (7,680/10,752 CUDA cores). `GPC0` is completely disabled; `GPC1`–`GPC6` each have `TPC0 [OFF]` and `TPC1`–`TPC5 [ON]`.
- **Same unreadable masks**: `OPT_TPC_DEFECTIVE`, `DISABLE_CP`, and GPC-level `OPT_GPC_DISABLE`/`OPT_GPC_DEFECTIVE` all read `0xbadf5040`; the six OFF TPCs remain unclassified (not proven defect-free).
- **Register/fuse match**: `PMC_BOOT_0=0x1b3000a1`, `STATUS_OPT_GPC=0x00000f81` (disabled mask `0x1`, active mask `0x7e`), `GR_TOPO=0x08040006`, `FEAT_OVR_PLM=0xfffffb8f`, `FEAT_READOUT_1=0x00c36180`, `FUSE_EN_SW_OVERRIDE=0`, `FUSE_SS_PLM=0xfffffbff`, `FUSE_SS_FMLA32=3`, `FUSE_SS_IMLA1/2/4=3`, `SECURE_FEAT_OVR_QUADRO_WR=2`, `SM_ISSUE_RATE_MODIFIER=1`.
- **L2**: 8 active LTCs (`LTC0`–`LTC7`), each with 3/4 cache slices enabled (`LTS_L2SLICE` masks alternating `1101`/`1110`); `LTC8`–`LTC11` report floorswept — consistent with **48 MiB L2**.
- **BAR1 / platform**: live BAR1 `16384 MiB` (size_idx 14), supported `64MiB..16GiB`; bridge prefetch window `0xa000000000–0xa4ffffffff`; `PLATFORM-REBAR` reports `needs_rebar=no` (usable FB 16,303 MiB, target pair `14/8`).
- **Still stock/read-only**: `VERDICT [blackwell-gb2]: NOT_UNLOCKED`; canary cleared and SS gone after the EFI handoff (expected anonymous relock). No unlock, fuse write, or VBIOS modification; temporary probe driver removed.

This second sample corroborates the first ASUS sample's regular `6×TPC0` + whole-GPC-disabled topology, 3/4 L2 slice pattern, and the `FMLA32=3` / `IMLA1/2/4=3` tensor selector state for #237; the inaccessible `0xbadf5040` defect masks still prevent classifying the six OFF TPCs as physically functional.

## Files

| File | Description |
| --- | --- |
| `issue-463-body.md` | Issue body snapshot |
| `ssdiag-results-redacted.txt` | Full redacted ssdiag 0.9.14 output (57,147 B) |
| `comment-8242764978.md` | Follow-up comment from `marpid` with the Razer Blade 18 sample |
| `5080_laptop_stock_redacted.txt` | Full redacted ssdiag 0.9.14 output for the Razer Blade 18 sample (56,532 B) |
| `SHA256SUMS.txt` | Archive manifest |
