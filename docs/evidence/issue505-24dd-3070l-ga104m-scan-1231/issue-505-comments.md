# Issue #505 comments

## Comment 1 — @YMSWSWDZ — 2026-12-31T14:41:05Z

Related EFI-side data point for the same laptop GPU family: #514 — RTX 3070 Laptop (10de:249d, GA104, 0xb74000a1; note your report body mentions 10DE:24DD, so different SKU). We added GA104 (0xB74, 6 GPC x 4 TPC) to GA10X_TPC_LAYOUTS and ran the full TPC-EDIT path:
- six-write payload -> SECURE_FUSE_RESENSE_DISABLE(0x821058)=1 -> ResenseBlocked
- 59-write fallback with all 12 OPTB PLMs open -> still ResenseBlocked
- forced host Row-0/1 sense -> DEBUGCTRL bit5 does not latch, FUSE_CTRL idle, shadows_changed=0, DSOV=1 -> ResenseNoEffect
- host L0 write0 to 0x821058/0x820084 rejected; TPC stayed 20/24 = 40/48 SM (3 OPT [OFF] + 1 [DEF])

Full logs + ssdiag dumps are attached in #514. Might be useful context for your 24DD read-only sample.

## Comment 2 — @Tamat21 — 2026-12-31T16:22:35Z

@Algis123-prog Great diagnostic report — and confirming your exact question: there is **no turnkey/supported Ampere TPC/SM unlock yet**, because as you and #514 confirmed, `SECURE_FUSE_RESENSE_DISABLE (0x821058) = 1` and `DSOV (0x820084) = 1` block the standard 6/27/59-write re-sense paths on every consumer `GA104M`.

However, since you're on a **GIGABYTE Intel laptop (`AERO 15 XC`, `i7-10870H` + `GA104M`)**, you might be very interested in our active **pure-software zero-solder PCH GPIO power-glitch** breakthrough on a fellow **GIGABYTE Intel laptop (`AORUS 17 XE4`, `GA104M 10de:24a0`)**:
- On GIGABYTE's AMI BIOS + Intel PCH design, both dGPU power-enable (`P1PE`) and reset (`P1RE`) are wired directly to unlocked-TX Intel PCH GPIO pads (`PADCFG_LOCK_TX = 0`, discoverable dynamically from ACPI `GNVS`).
- Using a bounded UEFI `cli + rdtsc` power-ramp pulse (zero solder, zero external hardware, zero OTP burn, zero SPI writes), we already **proved 4 of 5 milestones on real `GA104M` silicon**:
  1. Repeatable shot-1 **`DSOV=0, PRIV_SEC_EN=0, CRC=0x4555`** glitch,
  2. **Live volatile `46 -> 48 SM` (`6,144 CUDA`) unlock** (`G0..G5 STAT = 0x30`, survives PCIe FLR),
  3. **Live PL3 `HSMODE` (`SCTL=0x3002, DBG=0xda550000`) `GSP` Falcon `FWSEC` execution via PIO** with `48/48 SM` intact,
  4. Verified **Zero-Code-43 `SAFE_STOCK` auto-recovery** fallback.
- Only **Step 5** remains (completing `GFW_BOOT = 0x03ff` + `FB_SIZE_MIB = 0x2000` via `FWSEC-SB cmd=0x19 + READ_VBIOS_DESC` without resetting `G0_STAT = 0x30`).

Full code, reports, and raw dumps are tracked here: **[Tamat21/ga104m-ampere-unlock-research#1](https://github.com/Tamat21/ga104m-ampere-unlock-research/issues/1)**. If your AERO 15 XC's Comet Lake-H PCH also has `PADCFG_LOCK_TX = 0` on its ACPI `P1PE`/`P1RE` dGPU pads (safe to check read-only from DSDT + PCH GPIO MMIO), your 4-cut `10de:249d` (`40 -> 48 SM`) is a prime candidate to reproduce this once Step 5 lands!
