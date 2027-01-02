## Comment 1 — physicsdolphin @ 2026-12-30T09:48:51Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/445#issuecomment-8216944986

First, the CPU/ES is not the issue. On these platforms the PCIe root port is directly attached to the CPU (the same is true for laptop 11800H-class parts); this is not a fundamentally different topology. Our own TU106 bench with the RTX 2070 also runs on a 10980HK ES system. So I would not attribute the SBR behavior to the 11th-gen ES.

On the SBR log itself: the current log does not yet prove the card is dead, and I would definitely not blind-fire the transaction/MMIO against the `0xffff` read.

A few observations from your log:

1. **The pre-SBR `LA=false` line is a logging bug on our side, not a dead link.** `lnksta=0xb101` decodes as speed code 1 (Gen1 2.5 GT/s), width x16, and DLLLA (Link Active) bit 13 (`0x2000`) is set. The `GPU-SBR: pre-SBR port state` print tests bit 14 (`0x4000`, Link Bandwidth Management Status) instead of bit 13 — we will fix that log decode. So the port link was up before the reset; `ldis=false`, `D0`.
2. **The BAR3 bookkeeping mismatch is informational only.** `BAR3: gran=32 vs config gran=0` comes from the `GetBarAttributes` cross-check (the config walk sees that slot as an I/O BAR, `gran=0`, while firmware reports 32). It does not gate or abort SBR and is not the cause of the `0xffff`.
3. The SBR assert/deassert itself read back cleanly (`bcr 0x0010 -> 0x0050 -> 0x0010`, bit 6 cleared), so the bridge is not still holding the bus in reset. After deassert we wait a fixed 2 s and make exactly one vendor read, with no post-SBR parent-port snapshot.

That leaves three possibilities that this log cannot distinguish:

- **Link/device needs longer than 2 s on this board** (or the root port needs an explicit retrain / link-disable toggle after SBR). 2 s is normally plenty for PCIe link training, so I would not assume this is the most likely one, but a single read cannot rule it out.
- **Link did retrain but config traffic is not reaching the device** (e.g. the parent port's secondary/subordinate bus numbering changed like the #276 routing-isolation family, or the port ended in a non-L0 state). This is why the post-SBR port snapshot matters.
- **The card really did not come back after hot reset on this modded HM570 platform** (rail/reset sequencing quirk etc.). The fact that a normal cold boot brings it back cleanly means the card is not electrically dead; it says the post-SBR recovery path on this platform needs diagnosis.

**Do not skip the vendor check and blind-fire the transaction.** After SBR the device config space is reset: BARs and command are unassigned, and the loader aborts before restoring the claim baseline. With `vendor=0xffff` there is no verified device to write to — config writes are master-aborted, and MMIO at the old BAR0/BAR1 base has no valid decode. At best every readback fails; at worst it hangs the fabric or leaves a dirty state that is harder to recover. The readback-is-the-only-criterion rule applies here exactly: a reset device without verified life must not be transacted.

The clean next step is a **diagnostic SBR build**, and your suggested items are exactly right:

- After `sbr_cycle`, poll vendor ID every ~100 ms for a configurable window (default 10 s, or 5 s first) with timestamps instead of a single read at 2 s.
- At the same time dump the parent port `buses` (sec/sub), `PMCSR`, `LnkCtl`, `LnkSta` (decode DLLLA bit 13, speed, width, Link Training bit 11), `LnkCap`, `BCR`, and ideally `Slot Control/Status` at each poll.
- If vendor appears only after >2 s, we were too fast and can extend/configure the timeout.
- If link is up (DLLLA=1, trained width) but vendor is still `0xffff`, check whether `sec/sub` no longer matches the recorded GPU bus and restore it if so (#276 family) before blaming the card.
- If link stays down (DLLLA=0 / width 0 / training stuck), try one standard Link Retrain (LnkCtl bit 5) or Link Disable 1→0 after the snapshot; if it still never comes back, report the post-SBR port state and we treat it as a platform/SBR limitation on this board — not a reason to blind-write.

Until then, the safe configuration on this HM570 board is the ReBAR-disabled one you already proved (`rebar = 0/0` or the current control run), which preserves the 72 SM + SS + Quadro result.



## Comment 2 — physicsdolphin @ 2026-12-31T18:28:41Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/445#issuecomment-8262264177

A quick status update: current `main` (not in `v2.3.0-rc7`) now contains the SBR recovery/diagnostic work discussed earlier, plus two more fixes from this cycle:\n\n- post-SBR vendor polling over a configurable grace window with parent-port snapshots (including the DLLLA bit-13 decode fix), bus-number restore fallback, and a one-shot Link Retrain fallback when the link stays down;\n- sibling-function config snapshot/restore after SBR and post-SBR WPR2/GFW settle polling.\n\nCould you retest your HM570 + modded RTX 2080 Ti 22G ReBAR config (`rebar = 14/9`, `rebar_realloc = best-effort`) with a build from current `main` / the next pre-release and share the new `loader.log`? We are particularly interested in the `GPU-SBR: post-SBR recovery snapshot` / `post-SBR settle poll` lines and whether the card returns to `vendor 0x10de` within the grace window or after the one-shot Retrain. Keep your proven ReBAR-disabled config as the fallback if it still does not recover.

## Comment 3 — physicsdolphin @ 2026-12-31T18:33:45Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/445#issuecomment-8262370279

@clfr41 Prebuilt test binary is now attached to the `v2.3.0-rc7` release page:

**`bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder`**
https://github.com/physicsdolphin/nv-uefi-unlocker/releases/download/v2.3.0-rc7/bootx64.efi.2.3.0-rc7-rebar-noA4G-fix-PackOrder

SHA-256: `eff9db6520be36e10146361769dfe068a574f40c3e7265955c88cec944571fd1`

Built from `main@ea484587` (includes the A4G-off Stage C auto widening, VRAM marker witness, SBR sibling snapshot/restore + settle polling, and `PackOrder::Before` fix). The in-boot banner still shows base version `2.3.0-rc7` with build timestamp `Fri 2027-01-01 02:32:55 +08:00` — verify the SHA before flashing. Back up the existing `EFI/BOOT/BOOTX64.EFI`, replace it with this file under that name, and share the new `loader.log`.

Please retest your same configuration. This build includes the #445 post-SBR grace polling, sibling snapshots/restore with readback, bus restore, and one-shot Link Retrain. The new log should show the pre-SBR port state, sibling restore results, and the final settle state.


## Comment 4 — physicsdolphin @ 2027-01-01T20:02:41Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/445#issuecomment-8289733699

@clfr41 `v2.3.0-rc8` is now published: https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.3.0-rc8 (use `nv-uefi-unlocker-v2.3.0-rc8.zip` / `BOOTX64.EFI.2.3.0-rc8`; back up the old `BOOTX64.EFI` first).

rc8 contains both the SBR recovery work (post-SBR vendor grace polling, parent-port snapshots with the fixed DLLLA bit-13 decode, bus restore, one-shot Link Retrain, sibling BAR/ROM/COMMAND snapshot/restore and WPR2/GFW settle polling) and the new Turing config-space ReBAR route that does not touch BAR0 XVE and **does not send SBR**.

Please retest your HM570 + modded RTX 2080 Ti 22G with official rc8 and add:

```ini
rebar = 14/9
rebar_route = auto
rebar_realloc = best-effort
rebar_then_tx = true
```

(keep your proven tpc/unlock settings otherwise; rc8 still defaults `rebar_route` to `xve_pair`, so the `auto` line is required). On Turing `auto` probes config first (PciIo extended config, validated ECAM fallback): if the probe passes, the log should show `REBAR-ROUTE-AUTO: config read-only probe OK` → `selected Config` and `REBAR: SBR skipped by route policy`, so no SBR and no `vendor 0xffff` at all. If the probe refuses, `auto` falls back to `xve_pair` and exercises the new post-SBR grace/retrain path. Please share the new `loader.log` and in-Windows ReBAR/BAR1 + unlock status; keep your ReBAR-disabled config as the safe fallback.


## Comment 5 — clfr41 @ 2027-01-02T04:22:48Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/445#issuecomment-8298752236

### rc8 retest: Config avoids the SBR halt, but Windows reports Code 43 with 16 GiB BAR1

@physicsdolphin Thanks for adding the Config route and the SBR diagnostics. Sorry I missed the rc7 test build. I tested the official **v2.3.0-rc8** on the same HM570 (root port 8086:9a01) + modded RTX 2080 Ti 22 GB (10de:1e07), Windows 10 build 19044, NVIDIA 582.99. **The new route got past the original failure and reached Windows.** Since Config skipped SBR, this run did not test the SBR recovery logic itself.

Both loader runs used the same EFI (SHA-256 `cac3d08f2389c835d1129c3dbf61b3acbfccf23f5ec08973bc87dd77bf32ceac`), same TU10x all-gates payload and driver. One run per configuration, in this order:

| Boot | EFI result | Windows result |
|---|---|---|
| rc8, requested 14/9 + auto route | Config via PciIo, no SBR, 16 GiB marker PASS, 68 → 72 SM, TX complete | GPU Code 43; NVIDIA driver unavailable |
| Windows Boot Manager directly | Loader bypassed | GPU problem code 0, BAR1 256 MiB |
| rc8, only the four ReBAR keys removed | 68 → 72 SM, TX complete | GPU problem code 0, BAR1 256 MiB, **CUDA reports 72 SM** |

**Failing configuration** (the control retained just the first two lines):

~~~ini
i_know_what_i_am_doing = 5
tpc_unlock = all-off
rebar = 14/9
rebar_route = auto
rebar_realloc = best-effort
rebar_then_tx = true
~~~

**ReBAR boot — selected loader.log excerpts** (timestamps and module prefixes omitted):

~~~text
REBAR-ROUTE-AUTO: config read-only probe OK - zero writes; config eligible (no SBR; no post-write SBR-route retry)
REBAR-ROUTE-AUTO: selected Config (same-reset fallback chain [])
REBAR: SBR skipped by route policy (config-space route does not touch the reset-gated BAR0 XVE page)
REBAR-CONFIG: transport = PciIo extended config (0x100=0x25010002, no ECAM needed)
REBAR-CONFIG: cfg 0xbc0 wrote 0x00000e01 (BAR1, size_idx 14) -> readback 0x00000e01 OK
REBAR-CONFIG: FINAL mask 0x000ffc00 -> 0x000ffc00, ctl 0x00000e01 - config-space override verified
REBAR-CONFIG: post-pair base marker verification PASS at 0x4800000000 (aperture 0x400000000)
TPC-EDIT: RESULT OK - active TPC 34 -> 36, SM 68 -> 72, expected_active_gpcs=6 lock_emptied_gpcs=0x0 refresh_pending=false; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff
SELECTOR RESULT: transaction complete
~~~

Stage B expanded the parent prefetch window to `0x4800000000–0x50020fffff`. The placement demand was 32 GiB, but **the selected aperture was 16 GiB**. BAR1 moved from 0x4000000000 to 0x4800000000. Three sibling BARs moved: 0x4010000000 → 0x5000000000, 0x4012000000 → 0x5002000000, 0x4012040000 → 0x5002040000. Both loader boots reported SS0=0x88888888, SS1=0x8, Quadro readout 0x3c0 and an intact canary at handoff.

**Windows on the failing boot:** 01:00.0 reported `CM_PROB_FAILED_POST_START` (43), ProblemStatus=0. The NVIDIA audio, xHCI and USB-C policy functions all reported problem code 0. `nvlddmkm` was stopped; `nvidia-smi` exited 9. No in-driver BAR1 or unlock verification was possible on this boot.

CfgMgr32 returned these **BOOT_LOG_CONF** ranges for the GPU (not live driver allocations; ALLOC_LOG_CONF returned 0x0e):

~~~text
0x50000000–0x50ffffff      16 MiB
0x4800000000–0x4bffffffff  16 GiB (large memory)
0x5000000000–0x5001ffffff  32 MiB
~~~

**rc8 control, ReBAR disabled:** `nvlddmkm` running, GSP 580.196.03, 22528 MiB VRAM. Windows CUDA Driver API `cuDeviceGetAttribute(MULTIPROCESSOR_COUNT)` for 01:00.0 returned 72.

This narrows the failure to the ReBAR-enabled combination on this system, but does not distinguish aperture size, resource relocation, or driver behavior. Both logs are saved locally. Which additional log sections or read-only diagnostics would help distinguish those cases?

## Comment 6 — physicsdolphin @ 2027-01-02T04:33:36Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/445#issuecomment-8298925279

Thanks for the detailed rc8 retest. Good to confirm the config route does what it was intended to do on this system: it bypasses the SBR (so it does not test the SBR recovery path) and the EFI transaction reaches a clean unlock state (68→72 SM, SS0/SS1/Quadro/canary intact, 16 GiB marker PASS). The remaining failure is specifically the Windows driver failing to start after the ReBAR-enabled boot, so this issue stays open.

What the current data does **not** yet distinguish:
- whether the NVIDIA driver rejects the 16 GiB BAR1 aperture itself (size / 32 GiB demand mismatch on the 22 GB modded card),
- whether it is the BAR1/sibling **relocation** above 0x4800000000 / 0x5000000000,
- or an interaction between the unlock transaction and the ReBAR-enabled state.

The most useful next evidence, in order:

1. **Full failing `loader.log`** (not only excerpts), especially the `REBAR-ROUTE-AUTO`, `REBAR-CONFIG`, and Stage B placement/selection lines (supported size mask, demand, selected window, BAR1/sibling addresses, parent window).
2. **Minimal A/B on the config route** (still no SBR):
   - `rebar = 13/9` instead of `14/9` (8 GiB BAR1, if that index is advertised by your supported mask) — if this boots with Code 0, the failure follows the 16 GiB aperture/size; if it also lands Code 43, it points to relocation or driver interaction rather than size alone.
   - **ReBAR-only** control: remove `tpc_unlock` but keep the four ReBAR keys — isolates whether TPC unlock + ReBAR interaction is required for Code 43.
   - If your supported mask advertises a larger index and you want to test 32 GiB, check the mask first; do not retry the SBR route on this board.
3. **Windows-side logs from the failing boot**:
   - `Get-PnpDevice -PresentOnly | ? InstanceId -like 'PCI\VEN_10DE*'` plus `Get-PnpDeviceProperty` for `DEVPKEY_Device_ProblemStatus`, `DEVPKEY_Device_LogConf`, `DEVPKEY_Device_BootLogConf`.
   - `pnputil /enum-devices /instanceid "<GPU instance id>" /problems` and the driver install/start section from `C:\Windows\INF\setupapi.dev.log`.
   - Event Viewer System (`Get-WinEvent`) entries around that boot for `nvlddmkm`, `Display`, and `Kernel-PnP` (especially resource allocation / Code 43 events).
   - If `ssdiag` can still run read-only on that boot, its PLM/SS/canary/BAR readback would confirm whether the firmware state survived to the driver start failure.
4. **Card context**: has this modded 22 GB 2080 Ti ever booted Windows with a >256 MiB BAR1 (e.g. under NvStrapsReBar or another tool), and is the VBIOS modified for 22 GB? That tells us whether this is a known-good driver/aperture combination or the first time the driver sees this BAR1 size on this card.

With those we should be able to separate aperture-size refusal, relocation/resource assignment, and unlock+ReBAR interaction. Please keep the ReBAR-disabled 72 SM config as your working fallback.


## Comment 7 — clfr41 @ 2027-01-02T05:20:48Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/445#issuecomment-8299683626

### rc8 follow-up: 32 GiB BAR1 works with 72 SM on both cold boot and restart; 8/16 GiB failed

@physicsdolphin Thanks for the guidance. **We now have a working large BAR1 on this HM570 + modded RTX 2080 Ti 22 GB.** Windows 10 build 19044, NVIDIA 582.99, same official rc8 EFI and TU10x payload as before. All ReBAR runs below used Config via PciIo extended config, **no SBR**. The original 16 GiB run used `auto` which selected Config; subsequent runs pinned `config`.

| Requested BAR1 | Boot | EFI control readback | Windows result |
|---|---|---|---|
| 16 GiB (14/9) | Original report | 0xe01 | Code 43; BOOT resource 16 GiB. A matching graphics live dump was found (below). |
| 8 GiB (13/9) | Follow-up | 0xd01 | Code 43 again; ssdiag still read **8192 MiB** and the unlock state in Windows. |
| **32 GiB (15/9)** | **Full power-off, then boot** | 0xf01 | **Code 0, nvlddmkm running, nvidia-smi BAR1 32768 MiB, FB 22528 MiB, CUDA 72 SM** |
| **32 GiB (15/9)** | **Normal restart immediately following success** | 0xf01 | **Same successful result, including NVML and CUDA** |
| 16 GiB (14/9) | Full power-off, then boot | 0xe01 | EFI passed; BSOD during login. NVIDIA module already in the unloaded list. No confirmed PnP code for this run. |

**Working configuration** (restored on disk after the last test):

~~~ini
i_know_what_i_am_doing = 5
tpc_unlock = all-off
rebar = 15/9
rebar_route = config
rebar_realloc = best-effort
rebar_then_tx = true
~~~

**Placement comparison:** All five runs had the same supported mask (0x000ffc00), 32 GiB planning demand, BAR1 base (0x4800000000), parent PF window (0x4800000000–0x50020fffff) and three sibling destinations (0x5000000000, 0x5002000000, 0x5002040000). All five reported 68→72 SM in EFI. The working 32 GiB restart had the same pre-transaction SS0 (0) and pre-override Quadro value (0x01100080) as the earlier 8/16 GiB failures. This makes the relocated addresses alone a less likely explanation. The selected aperture relative to VRAM or the advertised maximum looks relevant, but these tests do not prove a driver requirement. I did not test with TPC unlock removed.

**8 GiB failure in Windows:** PnPUtil confirmed CM_PROB_FAILED_POST_START (43), ProblemStatus=0. CfgMgr32 BOOT_LOG_CONF had a large memory resource 0x4800000000–0x49ffffffff; ALLOC_LOG_CONF returned 0x0e. Audio, xHCI and Type-C functions reported no problem. nvlddmkm stopped and nvidia-smi exited 9. No corresponding new SetupAPI device install section or NVIDIA-specific System event was found for this boot. ssdiag 0.9.13 nevertheless completed (exit 0):

~~~text
[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT=0x00000000
[PASS] PLM gates (7/8 OPEN, 1 UNREADABLE, 0 CLOSED)
[PASS] TPC reverse shadow: active_tpcs=36 active_sms=72
[PASS] ReBAR: BAR1 base=0x4800000000 aperture=8192 MiB live_idx=13 (0xbc0=0x00000d01 cap_idx=13/15)
VERDICT [turing]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
~~~

**Two distinct dump findings:**

- At the first 16 GiB Code 43 boot, 8.96 s uptime: WATCHDOG **VIDEO_MINIPORT_FAILED_LIVEDUMP 0x1B0**, Arg1=2 (Start device failed), Arg2=0xC000009A (STATUS_INSUFFICIENT_RESOURCES). This does not identify which resource was unavailable.
- At the later 16 GiB cold boot, 17.34 s uptime: **PFN_LIST_CORRUPT 0x4E/7**, GPU-Z.exe, GPU-Z-v2.sys+0x1ecf → MmUnmapLockedPages → MiDoubleUnlockMdlPage. nvlddmkm.sys appears in the unloaded module list at crash time. An older dump **predating these rc8 tests** has the same GPU-Z driver offset, subcode and PFN. I would not attribute this BSOD directly to ReBAR or count it as another confirmed Code 43.

**Card context:** ASUS DUAL-RTX2080TI-A11G, VBIOS 90.02.0B.00.90. No prior successful Windows BAR1 >256 MiB on this card before the 32 GiB tests; no prior NvStrapsReBar use. The motherboard ReBAR option by itself left BAR1 at 256 MiB. The current VBIOS contains a Samsung 16 Gbit GDDR6 profile (RAMCFG 0x06) with timing entries, consistent with a memory-chip/strap-only upgrade. I cannot verify the modder's flash history or whether the ROM is byte-identical to factory stock.

<details>
<summary>Original 16 GiB failure: loader.log — platform, route selection and Stage B / CONFIG records (lines 269–283, 332–334, 385–424)</summary>

~~~text
[   7757ms] INFO : loader::platform: PLATFORM-ACPI: root bridge 00:00.0 config preloaded via PciRootBridgeIo (0x60=0xc0000001, PXSZ=0)
[   7861ms] INFO : loader::platform: PLATFORM-ROOTBRIDGE: segment 0 bus 0x01 memory 0x50000000-0x51603fff (0x16 MiB) type_flags 0x00 non-prefetchable (excluded from host_pools)
[   7874ms] INFO : loader::platform: PLATFORM-ROOTBRIDGE: segment 0 bus 0x01 memory 0x4012100000-0x4012232fff (0x1 MiB) type_flags 0x00 non-prefetchable (excluded from host_pools)
[   7887ms] INFO : loader::platform: PLATFORM-ROOTBRIDGE: segment 0 bus 0x01 memory 0x4000000000-0x40120fffff (0x121 MiB) type_flags 0x06 prefetchable
[   7902ms] INFO : loader::platform: PLATFORM-ACPI: Medium-confidence evaluated _CRS pool Window { start: 274877906944, end: 549755813887 } joins the host aperture candidates
[   7916ms] INFO : loader::platform: PLATFORM-BRIDGE: 0000:00:01.0 primary 00 covers 01-01 prefetch Some(Window { start: 274877906944, end: 275180945407 })
[   7925ms] INFO : loader::platform: PLATFORM-WINDOW: GPU 0000:01:00.0 bus 1 chain 1 assigned pool Some(Window { start: 274877906944, end: 275180945407 }) host aperture Some(Window { start: 274877906944, end: 549755813887 }) occupancy 2 merged windows (target BAR1 Some(Window { start: 274877906944, end: 275146342399 }))
[   7949ms] INFO : loader::platform: PLATFORM-ACPI: _CRS confidence=Medium (method evaluated (root \_SB_.PC00, 16 mem / 1 qword, template_clean=true, osys_override=Some(2015) used=false, steps=662); validated non-prefetchable 64-bit high pool (shape/RAM/OSYS ok; Medium-confidence auto ceiling candidate)) pool Some(Window { start: 274877906944, end: 549755813887 }) - hint only; config-space/root-bridge descriptors are authoritative
[   7978ms] INFO : loader::platform: PLATFORM-FIT: requested select 14 advertise 9 -> static select 14 advertise 9 aperture 16384 MiB fits=false limit=WindowTooSmall adv_clamped=false select_clamped=false (base 0x4000000000 factor 0x4000000000)
[   7997ms] INFO : loader::platform: PLATFORM-FIT-OS: host aperture (EFI-visible ranges; the OS arbiter may re-place - fits=false is NOT a final verdict) -> select 14 advertise 9 aperture 16384 MiB fits=true enforceable=true limit=None place_base=Some(309237645312)
[   9752ms] INFO : loader: REBAR-ROUTE-AUTO: requested auto - family "tu10x" candidates [Config, XvePair, CyaCfg] (legacy ecam/sec2_cfg never auto; family filtering applied)
[   9766ms] INFO : loader::config_access: REBAR-CONFIG: transport = PciIo extended config (0x100=0x25010002, no ECAM needed)
[   9776ms] INFO : loader: REBAR-ROUTE-AUTO: config read-only probe OK - zero writes; config eligible (no SBR; no post-write SBR-route retry)
[   9785ms] INFO : loader: REBAR-ROUTE-AUTO: selected Config (same-reset fallback chain [])
[   9794ms] INFO : loader: TX: rebar pair arm (target size_idx 14, advertise field 9, route config-space override (PciIo/ECAM, no SBR), SBR skipped (config-space route)) - claiming first (11-22 discipline), NO FLR, NO post-write reset; recovery = power-off (0 = that side is NOT written)
[  10228ms] INFO : loader: REBAR: claimed (GOP off, screen dark by design from here to the Windows driver)
[  10228ms] INFO : loader: REBAR: SBR skipped by route policy (config-space route does not touch the reset-gated BAR0 XVE page)
[  10228ms] INFO : loader::rebar_place: REBAR-PLACE: mode BestEffort (auto = best-effort InPlace -> Move -> Expand, then best-effort-with-reclaim sibling shrink if still unplaced; shift-only = legacy/manual InPlace/Move only; best-effort = InPlace -> Move -> Expand with the validated ceiling)
[  10257ms] INFO : loader::platform: PLATFORM-ACPI: root bridge 00:00.0 config preloaded via PciRootBridgeIo (0x60=0xc0000001, PXSZ=0)
[  10354ms] INFO : loader::rebar_place: REBAR-PLACE: evaluated _CRS ceiling candidate Window { start: 274877906944, end: 549755813887 } (confidence Medium)
[  10354ms] INFO : loader::rebar_place: REBAR-PLACE: ceiling from evaluated _CRS = Window { start: 274877906944, end: 549755813887 } (allocations, not capacity - expansion stays conservative)
[  10354ms] INFO : loader::rebar_place: REBAR-PLACE: planning demand 0x800000000 (select 0x400000000 size_idx 14, advertise top 0x800000000 field 9) at live base 0x4000000000 (len 0x10000000); pool Some(Window { start: 274877906944, end: 275180945407 }); chain 1 bridge(s); occupancy 38 window(s); avoid 5 window(s); behind-BARs 3
[  10357ms] INFO : loader::rebar_place: REBAR-PLACE: expanding parent pf [Some(Window { start: 274877906944, end: 275180945407 })] -> [0x4800000000,0x50020fffff], moving BAR1 0x4000000000 -> 0x4800000000 for demand 0x800000000, relocating 3 sibling BAR(s) 0x4010000000->0x5000000000 0x4012000000->0x5002000000 0x4012040000->0x5002040000
[  10357ms] INFO : loader::rebar_place: REBAR-PLACE: saved gpu cmd 0x0007 BAR1 0x0000000c/0x00000040 3 sibling(s) bridge cmd 0x0007 pf 0x12010001 hi 0x00000040/0x00000040
[  10357ms] INFO : loader::rebar_place: REBAR-PLACE: gpu cmd -> 0x0001 (readback 0x0001) OK
[  10357ms] INFO : loader::rebar_place: REBAR-PLACE: sibling-fn cmd at 0x10 -> 0x0000 (readback 0x0000) OK
[  10357ms] INFO : loader::rebar_place: REBAR-PLACE: bridge cmd -> 0x0005 (readback 0x0005) OK
[  10357ms] INFO : loader::rebar_place: REBAR-PLACE: pf limit-upper cleared (window disabled for the move)
[  10357ms] INFO : loader::rebar_place: REBAR-PLACE: pf window wrote [0x4800000000,0x50020fffff] -> readback Some(Window { start: 309237645312, end: 343631986687 }) OK
[  10357ms] INFO : loader::rebar_place: REBAR-PLACE: bridge cmd restored 0x0007 (readback 0x0007) OK
[  10357ms] INFO : loader::rebar_place: REBAR-PLACE: sibling BAR 0x1c [0x4010000000,0x4011ffffff] -> 0x5000000000 (64 bit, readback 0x0000000c) OK
[  10357ms] INFO : loader::rebar_place: REBAR-PLACE: sibling BAR 0x10 [0x4012000000,0x401203ffff] -> 0x5002000000 (64 bit, readback 0x0200000c) OK
[  10357ms] INFO : loader::rebar_place: REBAR-PLACE: sibling BAR 0x1c [0x4012040000,0x401204ffff] -> 0x5002040000 (64 bit, readback 0x0204000c) OK
[  10357ms] INFO : loader::rebar_place: REBAR-PLACE: BAR1 wrote 0x4800000000 (cfg 0x14=0x0000000c 0x18=0x00000048, readback 0x0000000c/0x00000048) OK
[  10362ms] INFO : loader::rebar_place: REBAR-PLACE: sibling-fn cmd at 0x10 restored 0x0006 (readback 0x0006) OK
[  10362ms] INFO : loader::rebar_place: REBAR-PLACE: gpu cmd restored 0x0007 (readback 0x0007) OK
[  10363ms] INFO : loader::rebar_place: REBAR-PLACE: BAR0 identity probe skipped by route policy (config-space route); config VID/DID 0x1e0710de valid NVIDIA function
[  10363ms] INFO : loader::rebar_place: REBAR-PLACE: placed base=0x4800000000 aperture=0x800000000 live window=Some(Window { start: 309237645312, end: 343631986687 }) expanded=true contained=true - the XVE pair may now select the size without flooring out of the window
[  10363ms] INFO : loader::rebar_place: REBAR-PLACE: witness BAR1[0] pre-state at new base 0x4800000000: saved 0x00000000 (identity-mapped 4-level page tables, writable)
[  10363ms] INFO : loader::rebar_place: REBAR-PLACE: witness BAR1[0] at new base 0x4800000000: saved 0x00000000 marker 0xa5c35a3c marker_readback 0xa5c35a3c restored 0x00000000 verdict Pass
[  10363ms] INFO : loader::rebar_place: REBAR-PLACE: witness OK - new BAR1 base 0x4800000000 decoded marker 0xa5c35a3c and restored saved 0x00000000 via identity-mapped MMIO
[  10363ms] INFO : loader::config_access: REBAR-CONFIG: transport = PciIo extended config (0x100=0x25010002, no ECAM needed)
[  10363ms] INFO : loader::tx: REBAR-CONFIG: BEGIN (config-space override route, transport pciio; size_idx 14, advertise field 9; no BAR0 XVE, no SBR)
[  10363ms] INFO : loader::tx: REBAR-CONFIG: BAR1 base 0x4800000000 (cfg 0x14=0x0000000c 0x18=0x00000048)
[  10371ms] INFO : loader::tx: REBAR-CONFIG: cfg 0x610 read 0x00001001 (pre-write)
[  10371ms] INFO : loader::tx: REBAR-CONFIG: cfg 0x610 wrote 0x00001c81 -> readback 0x00001c81 OK
[  10371ms] INFO : loader::tx: REBAR-CONFIG: cfg 0xbbc BAR1 supported mask 0x000ffc00 (10 sizes)
[  10371ms] INFO : loader::tx: REBAR-CONFIG: cfg 0xbc0 read 0x00000801 (pre-write)
[  10371ms] INFO : loader::tx: REBAR-CONFIG: cfg 0xbc0 wrote 0x00000e01 (BAR1, size_idx 14) -> readback 0x00000e01 OK
[  10374ms] INFO : loader::tx: REBAR-CONFIG: FINAL mask 0x000ffc00 -> 0x000ffc00, ctl 0x00000e01 - config-space override verified
[  10378ms] INFO : loader::tx: REBAR-CONFIG: post-pair far boundary 0x4bfffffffc page-table identity+writable OK (no MMIO write beyond VRAM issued; oversized BAR1 apertures can exceed VRAM)
[  10378ms] INFO : loader::rebar_place: REBAR-PLACE: witness BAR1[0] pre-state at new base 0x4800000000: saved 0x00000000 (identity-mapped 4-level page tables, writable)
[  10378ms] INFO : loader::rebar_place: REBAR-PLACE: witness BAR1[0] at new base 0x4800000000: saved 0x00000000 marker 0xa5c35a3c marker_readback 0xa5c35a3c restored 0x00000000 verdict Pass
[  10378ms] INFO : loader::rebar_place: REBAR-PLACE: witness OK - new BAR1 base 0x4800000000 decoded marker 0xa5c35a3c and restored saved 0x00000000 via identity-mapped MMIO
[  10378ms] INFO : loader::tx: REBAR-CONFIG: post-pair base marker verification PASS at 0x4800000000 (aperture 0x400000000)
[  10378ms] INFO : loader: REBAR: Stage B placed the aperture (base 0x4800000000, expanded=true) - pair ran inside the saved placement transaction
[  10383ms] INFO : loader: SELECTOR RESULT: rebar pair written and readback-verified - combined rebar_then_tx: intermediate console rebuild skipped - the TX tail rebuilds the console after the transaction (reconnect default ON)
[  10388ms] INFO : loader: REBAR: rebar_then_tx arm - claim released, FALLING THROUGH to the full unlock transaction (fresh claim inside; tu10x skips FLR so the pair survives the chain, TU11x re-applies the pair after its clean post-Gen3 FLR)
~~~

</details>

I retained the full logs locally. The block above includes the placement and config readbacks rather than unrelated device inventories, boot identifiers or raw Windows dumps. Thanks again — 15/9 with Config is the working setting here.
