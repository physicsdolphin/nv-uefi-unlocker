//! Post-0.9.14 (2027-01-02): Pascal/10-series (0x130..0x13F) read-only full
//! scan. The default dump prints key PTOP/ENUM/FECS/PGC6/PLM registers,
//! GPCCS status, topology/OPT status and all 704 NV_FUSE catalog entries
//! (0x21000..0x21f54; FUSEWDATA write-only, SFK/PDI redacted, KEY and
//! SPEEDO/IDDQ poison bucketed). --fuse-window sweeps 0x21000..0x21f54 and
//! skips write-only FUSEWDATA; --fuserows/--reapply refuse on Pascal.
//! ssdiag v0.9.13 (2026-12-29): TU11x (GTX 16 / CMP 30HX, TU116/TU117)
//! unlock verdict follows the standard four-gate fuse-shadow route: it checks
//! the volatile fuse-shadow readback (EN_SW_OVERRIDE, three Gen3-disable
//! shadows, seven OPT_SM_SPEED_SELECT_* shadows, safety shadows, FUSE_WDATA)
//! plus the XVE/XP Gen3 policy/capability and TPC matrix, instead of the
//! Turing FEAT SS0/SS1 values that never mirror those fuse rows. FEAT SS and
//! PLM-gate states are printed as informational on TU11x; the output notes
//! that SM rate effect needs a benchmark. The shifted fuse dump also prints
//! OPT_PCIE_BOOT_GEN23_DISABLE / OPT_PCIE_BOOT_GEN3_DISABLE (0x2157c/580).
//! ssdiag v0.9.12 (2026-12-29): experimental GA10x (RTX 30-series, die 0xb7x)
//! OVR probe for issue #169. `--ovr-race` accepts GA10x only with explicit
//! `--gpc N --ovr-mask M` (nonzero 6-bit subset of OPT_DISABLE, no DEF/CP/CTRL
//! overlap; `--all-rec`/auto stay Ada-only). Before any driver trigger it
//! writes target and drop OVR once, verifies OVR readback, and reads STATUS;
//! if the masked OPT STATUS bits do not follow OVR it restores OVR and exits
//! `RESULT=PROBE-OK` without touching the driver; if they follow, the
//! measured statuses seed the normal timed sandwich.
//! ssdiag v0.9.11 (2026-12-29): add the consumer Blackwell GB20x die table
//! (GB202 12x8 = 96 TPC/192 SM, GB203 7x6 = 42/84, GB205 5x5 = 25/50,
//! GB206 3x6 = 18/36, GB207 2x5 = 10/20; GB202 RM-dump form 0x211 is
//! normalized to 0x1B2) so PTOP/TPC/gr_plan summaries name the die instead
//! of falling back to "no die-table entry".
//! ssdiag v0.9.10 (2026-12-28): PTOP 0x22430/0x22434 summary in dump_debug
//! now names the known die and its widths from the die table (AD103 prints
//! 7 GPC 6/6/6/4/6/6/6 = 40 TPC / 80 SM instead of the misleading uniform
//! "GA102-class (7 GPC x 6 TPC)" 42-TPC label); unknown dies fall back to
//! the raw PTOP GPC/TPC fields. Blackwell GB20x GR_GPC_WINDOW/gr_plan at
//! the 0x10000 stride use dense active-GPC slots mapped through
//! STATUS_OPT_GPC (5070 Ti active_mask=0x7e: slots 0..5 -> GPC1..6), with
//! gr_plan STATUS_TPC/PES read at the physical GPC index.
//! ssdiag v0.9.9 (2026-12-28): Blackwell GB20x GR_GPC_WINDOW uses the
//! 0x10000 physical-slot stride observed in the field (7 GPC x 6 TPC read
//! 36 TPC/MISMATCH and false odd-slot GPC warnings under the dense 0x8000
//! sweep); physical-slot scan covers all full-die slots with unit == GPC,
//! and PTOP 7x6 on Blackwell no longer prints the GA102-class label. The
//! Blackwell default report also enables gr_plan (PTOP GPC-slot count,
//! 0x10000 stride, PES at 0x822a78+4*slot) and a standalone die-aware TPC
//! matrix block (PTOP geometry, 5070 Ti 35/42 status-vector regression).
//! ssdiag v0.9.8 (2026-12-28): owner-approved H100 GH100 (10de:2330)
//! fuse-row capture: Hopper --fuserows is allowed only when the device id
//! is the approved H100 0x2330 AND FUSECTRL_PLM bit4=1; H200 (10de:2335)
//! and closed-PLM Hopper cards stay refused with zero writes.
//! ssdiag v0.9.7 (2026-12-28): H200 GH100 field-scan corrections: Hopper
//! GR_GPC_WINDOW uses the 0x10000 physical-slot stride (the dense 0x8000
//! stride aliases onto garbage on odd slots), Hopper gr_plan uses the
//! legacy 0x10000 layout, a FUSEROWS PRECHECK line reports FUSECTRL_PLM
//! bit4, --fuserows refusal names the PLM state, and a canary "other" state
//! without an unlock no longer prints as unreadable.
//! ssdiag v0.9.6 (2026-12-28): Hopper GH100 (H100/H200, die 0x180) maps to
//! the shared 0x823xxx FEAT bank with the GH100 8 GPC x 9 TPC layout for a
//! read-only full scan; no unlock transaction path (inventory recognizes
//! 0x2300..0x23FF as OUT-OF-SCOPE Hopper; --reapply refuses).
//! ssdiag v0.9.5 (2026-12-28): 40-series (Ada AD10x) high-GPC fuse-map fix.
//! Ada uses 12-slot tables: GPC7..11 DEF/CP, relocated RECONF for GPC6..11
//! (0x820B94, 0x821218, 0x82121C, 0x821238, 0x82123C, 0x82125C), GPC8/9
//! DISABLE at 0x820780/84 and GPC10/11 DISABLE at 0x820BA0/A4. The TPC
//! matrix, raw sweep and --ovr-race scanner/selector now read those slots
//! correctly instead of reading the old contiguous array or marking GPC8..11
//! protection-unmapped.
//! ssdiag v0.9.4 (2026-12-28): timed OVR race mode for Ada AD10x TPC
//! RECONF unlock (issue #237) plus timing-safe raw helpers. `--ovr-race`
//! performs the 3-phase GPC_OVR sandwich around a driver probe: Phase 1 arms
//! OVR=RECONF&~OVR (read-back + STATUS verified) so OBJGRMGR/OBJGR caches the
//! expanded TPC topology; Phase 2 drops OVR=0 so signed SEC2 AHESASC sees
//! stock topology; Phase 3 restores OVR=target before OBJGR loads FECS/GPCCS.
//! Multiple targets: without --gpc the default selects every GPC with plain
//! stock RECONF bits (RECONF minus DEF/CP and OPT/CTRL overlaps; whole-GPC
//! disabled rows excluded) and sandwiches all of them in the same three
//! phases; repeatable --gpc N selects an explicit subset, --all-rec is kept
//! as an explicit compatibility spelling.
//! Blind mode uses --drop-ms/--restore-ms (or --hold-ms) from trigger spawn.
//! Windows Legacy defaults: `--sync-wpr` anchors on WPR_ALLOW_WRITE
//! (0x1fa818), whose 0x08000800 -> 0x08000880 transition is ~111.7 ms before
//! WPR1 lock (READ goes 0x0e00 -> 0x0e80 and never hits 0x08000800 in
//! Legacy); default drop is T_gsp+90ms (lock+1ms restore), leaving ~21ms
//! before lock. Explicit `--sync-offset 0x1fa814` selects the GSP-RM
//! READ+WRITE pair, requires BOTH registers to match the T_gsp marker
//! (rejecting Ada's early READ=0x08000e00/WRITE=0x08000800 transient) and
//! keeps the T_gsp+335ms default. The WPR1 mirror reads WPR1_ADDR_LO
//! 0x1fa81c (not WPR2_ADDR_LO 0x1fa824). Requires loader-opened RECONFIG_PLM
//! (0x8200d8); only Ada is accepted, GPC auto-selection rejects
//! non-plain/out-of-width slots (Ada GPC6..11 RECONF map applied), writes are
//! read-back verified and every phase re-checks PMC_BOOT_0. The default
//! Windows workflow auto-prepares the safe window: if the card is live,
//! ssdiag runs `pnputil /disable-device <id>` at stock OVR=0 and waits for
//! `CM_PROB_DISABLED`, then arms OVR and triggers `pnputil /enable-device
//! <id>`; a card already disabled is used directly. Every unlock/diagnostic
//! flow prints the endpoint + upstream ECAM config state (ID/CMD/BAR0/PMCSR/
//! Lnk) by default. On headless/hybrid/OCuLink/eGPU hosts Windows PnP
//! disable can tear the device down; #472 identified the common config-level
//! case: Windows clears PCI CMD MEM+BME while PMCSR stays D0, the link is up
//! and BAR0 keeps its address. When BAR0 then reads all-ones/all-zero,
//! ssdiag automatically attempts an ECAM rescue (identity-checked config
//! page: PMCSR wake to D0, BAR0 restore, CMD MEM+BME, upstream 0x0604 bridge
//! CMD) and re-verifies PMC_BOOT_0 before Phase 1; failure prints the exact
//! reason and keeps the fail-closed refusal (never blind-writes). If the
//! device is in D3cold/link-down (ECAM unreadable) it cannot be rescued; the
//! display-path workaround (dummy plug / MUX / direct mode) still applies.
//! If Windows relocates BAR0 when re-enabling, the race tracker follows the
//! ECAM BAR0 register, verifies PMC_BOOT_0 on the new window and remaps
//! transparently (`ECAM-BAR0: BAR0 relocated ...`). A live card is never
//! armed - touching OVR while the driver is live causes a TPC-topology
//! mismatch freeze (AD103 #237), and `restart-device` offers no window
//! between stop and the new probe.
//! `--trigger-cmd` overrides only the trigger command. The polling thread is
//! raised to
//! HIGH_PRIORITY_CLASS + TIME_CRITICAL. `--raw-io` skips the full diagnostic
//! dump for explicit raw writes/reads with per-write read-back; `--raw-watch`
//! is the read-only timestamped register-change probe.
//! ssdiag v0.9.0 layout/CLI (2026-12-25): the one-shot pipeline check is
//! now part of the default per-card probe output; `--pipeline-check` and its
//! `=N` target assertion were removed (old invocations print a removal hint
//! and exit 2). Unreadable badf* gate/TPC states are rendered red.
//! ssdiag v0.9.0 TPC/topology matrix (2026-12-25): the default `tpc` section and
//! `--pipeline-check` now cover Ampere GA10x/GA100 and Ada AD10x, not just
//! Turing. Die layouts from PMC_BOOT_0: GA100 8x8, GA102 7x6, GA103 6x5,
//! GA104 6x4, GA106 3x5, GA107 2x5, AD102 12x6, AD103 mixed 6/6/6/4/6/6/6,
//! AD104 5x6, AD106 3x6, AD107 3x4 (2 SM/TPC). Per-GPC widths honor the
//! hardwired STATUS sentinels (4-TPC bits[5:4], 5-TPC bit5), whole-GPC cuts
//! (STAT_GPC) and absent GPC slots. OFF/DEF classification uses the 8-word
//! GA10x table and the 12-word Ada table (GPC7..11 DEF/CP plus the relocated
//! RECONF map from binulahi/ad102-fuse-map, independently cross-checked on
//! public dumps where STATUS == DISABLE | RECONF closes 12/12 GPCs). Unreadable
//! or unmapped DEF/CP words are flagged protection-unmapped.
//! `--pipeline-check=N` accepts even 6..=144 (144-SM AD102); Ampere/Ada runs
//! print FEAT SS, fuse PLM state, the matrix and an experimentability summary.
//! ssdiag v0.8.39 (2026-12-25): `--pipeline-check` TPC block matrix now
//! distinguishes active/software/SKU disables from protected defects using
//! the upstream CMP 40HX rule `safe = opt_dis & (defective | disable_cp)`:
//! STATUS-off with OPT_TPC_DEFECTIVE or OPT_TPC_DISABLE_CP clear is a yellow
//! `OFF`, while a bit in either protected mask is a red `DEF`. Raw
//! DEFECTIVE/DISABLE_CP words are printed alongside STATUS/OPT/CTRL.
//! ssdiag v0.8.38 (2026-12-25): `--pipeline-check` identifies the Turing die
//! from PMC_BOOT_0 (TU102/TU104/TU106/TU116/TU117), reads all of that die's
//! GPCs with the correct 4- or 6-TPC mask width, and prints a per-GPC x per-TPC
//! block matrix of active/disabled TPCs plus the active TPC/SM totals. The
//! optional target SM assertion widens to 6..=72 for the 72-SM TU102.
//! ssdiag v0.8.34 (2026-12-25): adds opt-in `--cmp40hx-gen3`, the OS-side
//! CMP 40HX (10de:1f0b) PCIe Gen3 activation that genuinely works in user
//! mode after the pre-driver EFI cmp_gen3 stage: strict 1f0b PnP identity
//! gate, read-back-verified RMPcieLinkSpeed=0x5 on the adapter Control\Class
//! key, and NV2080_CTRL_CMD_BUS_SET_PCIE_SPEED (0x20801805) speed 2 then 3
//! through nvlddmkm.sys via \\.\NvAdminDevice (D3DKMTEscape fallback),
//! matching the card by RM IDs and retrying transient RM statuses. It is a
//! standalone user-mode path: no pmxdrv, no BAR0/fuse writes, no third-party
//! driver, no scheduled tasks and no ESP edits; the EFI cmp_gen3 stage stays
//! the volatile pre-driver fuse-shadow source.
//! ssdiag v0.8.33 (2026-12-18): inventory device-ID family verdict now splits
//! Turing at 0x1F80 like the loader (0x1E02..=0x1F80 = tu10x, 0x1F81..=0x1FFF
//! and 0x2182..=0x21D1 = tu11x) so GTX 16 cards such as 10de:1f95 report
//! `tu11x`, plus a GTX 16 advisory naming the `-Family 16` / `tu11x` stick
//! requirement (`all` now includes tu11x) and the standard four-gate +
//! fuse-shadow + clean post-Gen3 FLR route (issue #348).
//! ssdiag v0.8.32 (2026-12-18): inventory `DISK:`/`PART:` rows now carry the
//! GPT disk GUID (`GUID=`) and partition GUID (`partN GUID=`), or the MBR
//! disk signature (`MBR-SIG=`), read unelevated via
//! IOCTL_DISK_GET_DRIVE_LAYOUT_EX. FAT32 is not a special case: the partition
//! GUID comes from the GPT partition entry and is 16 bytes for every
//! filesystem (MBR has only a 32-bit disk signature and no partition GUID).
//! `partN` is the partition number needed by the loader's
//! `hd(partN,sigGUID)` selector; the GUID matches `chain_target_disk`.
//! ssdiag v0.8.31 (2026-12-17): the platform-window block (Stage A in-OS
//! mirror: bridge windows, occupancy, _CRS hint, ReBAR advice) is now part
//! of the default output; the --platform-window flag was removed (an old
//! invocation prints a removal hint and exits).
//! ssdiag v0.8.30 (2026-12-16): inventory quantity values are colored
//! (memory capacity/speed, core/thread counts, disk capacity, partition
//! start/size/free) while model/version identifiers stay plain.
//! ssdiag v0.8.29 (2026-12-16): USB4 Start values are colored too (Boot/
//! System/Automatic/Manual yellow, Disabled red) - the numbers were the last
//! plain tokens in the USB4 block.
//! ssdiag v0.8.28 (2026-12-16): semantic coloring extends to the config-space
//! ReBAR / link-cap / XVE-reset lines and the entire --inventory block (bold
//! cyan KEY prefixes, cyan values/addresses, green/yellow/red verdicts; plain
//! output on pipes/NO_COLOR stays byte-identical).
//! ssdiag v0.8.27 (2026-12-16): semantic coloring for the USB4, POWER and
//! PLATFORM blocks (block tags bold cyan; green good / yellow caution / red
//! risk; addresses/ranges cyan, badf-style hex yellow/cyan). Plain output on
//! pipes/NO_COLOR is byte-identical to v0.8.26.
//! ssdiag v0.8.26 (2026-12-16): read-only CM_POWER_DATA readout in the
//! POWER block / --inventory: the same blob Device Manager shows as
//! "Power data" (capabilities bitmask + S0..S5 -> D0..D3 mapping), e.g.
//! S3->D3 / S4->D3 on the desktop dGPU.
//! ssdiag v0.8.23 (2026-12-03): GA10x fuse/array coverage derived from the
//! 90hx-vfi MIT bench artifacts, implemented clean-room (the leaked vendor
//! register header and its JSON derivatives were not used). Read-only additions:
//! --fuse-window sweeps 0x820000..0x825fff; --fuse-json writes a per-card
//! schema for offline differential work; PDI_0/PDI_1 plus a defined row
//! digest pin card identity; the VFI conjunction gains a GA10x profile
//! (window vs burn-readiness split, bit-masked aliases, CRC bits[7:4], only
//! PLM_FUSECTRL as a window gate); PTOP topology and a fuse-domain SM line
//! are printed. The existing --fuserows write class now also reads the
//! GA10x array tail 0x240..0x2ff (report-only, never programmed) and
//! spot-checks 0x300+. Decode side: append-budget line, PLM stock variant /
//! cold-baseline diff, alternate word split on reserved-bit violations.
//! ssdiag v0.8.22 (2026-12-01): an opt-in `--features throttlestop` build
//! replaces the physical-memory transport with a bundled, SHA-256-pinned
//! ThrottleStop.sys (one bounded IOCTL per dword). It is invoked exactly like
//! the default pmxdrv build - no extra flags; the driver is still loaded only
//! for the probe and stopped+deleted on every exit path. Also in v0.8.22:
//! config-space BAR0 recovery now runs after the transport is up and before
//! the >=16 MiB gate, so an unstarted/parked card is not discarded before the
//! probe written for it can run (#314 round 5).
//! ssdiag v0.8.21 (2026-11-30): the RIR macro read becomes default-on with
//! --fuserows (owner decision, no die gate): 8 rows via DEBUGCTRL.RWL, 16
//! slots decoded, DEBUGCTRL/FUSEADDR restored+verified; --no-rir opts out,
//! an aborted/disagreeing row dump still skips the second write class.
//! ssdiag v0.8.20 (2026-11-30): the --fuserows FUSE DECODE layers for the
//! appendable-FF pool - bit5 type split, last-writer-wins overlay, GA10x
//! 11-bit data signature ((data & 0xc007)==0), GA100 16-bit contrast, FF-run
//! detection (the 30-series 0xef rule, with Ada's real pool auto-selected at
//! 0x142 because its FPF extends past 0xee), the index*11 bitmap hypothesis
//! with a device-id self-check (the card's own PCI id must appear in the
//! packed stream) and the 0x05a/0x05b PKC-candidate note. Read-only decode;
//! see docs/fuserow-ff-grammar.md.
//! ssdiag v0.8.12 - in-OS NVIDIA register diagnosis + separate-lock re-apply.
//! v0.8.12 adds --bar1-scan (READ-ONLY): config control 0xBC0 (the hardware
//! aperture the device decodes) + a 0xff-saturation boundary scan across the
//! BAR1 aperture (16 dwords at 15 offsets, 256 MiB..31 GiB, through mapped
//! windows) - measures the REAL usable BAR1 vs what the driver believes,
//! for loader-side ReBAR writes followed by hibernate resumes.
//! v0.8.11: --read-offset accepts range form A-B (inclusive, word step,
//! cap 512) and printed reads are sorted+deduped.
//! v0.8.10 adds --read-offset A (READ-ONLY probe, repeatable): read BAR0
//! offset A and print - the arbitrary-read counterpart of --target-offset.
//! v0.8.9 adds --target-offset A --value V (ARBITRARY WRITE MODE, repeatable
//! ordered pairs): raw BAR0 writes through the same pmxdrv transport the
//! diagnostics use, each followed by a read-back print. Lands regardless of
//! the NVIDIA driver's state (the #286 bench: Code 43 + basic display driver
//! + an open gate) - the in-vivo selector/PLM experiment vehicle: poke an
//! SS0/SS1 candidate, flip the device (disable/enable does not FLR on
//! Turing, the AON domain persists), watch the driver accept or refuse.
//! Guardrails: pairs must be explicit, multi-GPU boxes require --select,
//! every write is printed with its read-back. Same write class as
//! --fuserows: user-approved, a wrong offset can hang the box (recovery =
//! hard reset; the unlock state survives reboots, rail-off clears it).
//! v0.8.8 opens --fuserows to Turing: the same fuse-controller block lives
//! at 0x21000 there (envytools pfuse; family-auto base, --fusebase override
//! for probing the second base). Turing runs degraded but honest: CRC_STATUS
//! reads badf at PL0 so the CRC guard is off (announced; latch checks, two
//! passes and address restore remain), IFF is unreadable so an explicit
//! --fuserows=A-B range is required (capped at 512 rows, "domain unverified"
//! warning). Same write class as before: row numbers + CMD_READ only.
//! v0.8.7 adds --fuserows[=A-B] (WRITE MODE, user-approved): physical
//! v0.8.7 adds --fuserows[=A-B] (WRITE MODE, user-approved): physical
//! fuse-row capture ported from ga100-ff-tools read_rows - FUSEADDR row
//! select + FUSECTRL CMD_READ only, idle/CRC_STATUS/FUSEDEBUG guards on
//! every row (consumer-die values: CRC low byte 0x55 - GA100 reads bare
//! 0x55, every consumer die 0x4555; FUSEDEBUG 0 GA100/GA10x or 0x400000
//! Ada - strict GA100 equality aborted GA106/AD10x on the first real run),
//! address latch verified, two passes compared, original address
//! restored+verified on every path. Guard failure = diagnosed abort with
//! zero writes; Turing self-refuses (CRC_STATUS badf, IFF PL0-blocked).
//! Purpose: rison1337's desktop-4060 vs our 4060L FF-record pool comparison
//! (rows 0x2ff..0x33f).
//! v0.8.6 (#237 round 6, JeusChrit 11-21): GA100_SM_OVR face widened to the
//! full 0x820a00..0x820b1c region (the live decoded island 0x820a40..0x820abc
//! on AD102/AD103 - the RECONF-cancel layer per cmpunlocker PR#55/#58); new
//! OBJFUSE_248 face sweeps the +0x248 companion words (0x821224, 0x8220c0/c4,
//! 0x822100..0x82210c) so cut-L2 captures classify them; bank A relabeled
//! die-constant (NOT GPC0 disable - 4090/4080 identical despite different
//! GPC0 masks, coincidence proven).
//! v0.8.5 fixes the tpc face semantics label (five-die SM-count check,
//! #237 formula verification 2026-11-21): STATUS bit SET = TPC fused OFF,
//! not present. The verdict lines already counted it this way (and matched
//! GA102 82SM / GA106 28SM / AD107 24SM / AD102 128SM exactly); only the
//! header and the const doc said the opposite.
//! v0.8.4 renames the ex-L2_DEF_SCAN face to FBPA_TRIM with the round-5
//! identity in the header (#237): 0x8211e8..0x8211fc is per-FBPA memory/PHY
//! trim fuse data (consumer chain: app08 PC 0x3e00..0x3ffb merges into
//! NV_PFB_FBPA_n + 0x3d50), so nobody hunts OPT_ROP_L2_DEFECTIVE_FBP here
//! again - that hunt returns to OBJFUSE +0x248 only.
//! v0.8.3 adds a read-only RTD3 policy line to the POWER block (issue #266):
//! the per-adapter `EnableRuntimePowerManagement` DWORD under the NVIDIA
//! display adapter's driver key, resolved at run time through the Enum key.
//! 0 = the driver will not park this card (the unlock-retaining shape);
//! absent/nonzero = runtime D3 allowed, so a cleared canary after the handoff
//! pairs with this line as the #37/#262 rail-off signature. Also printed
//! per-GPU in --inventory (no admin, no driver). Registry read, unelevated.
//! v0.8.2 makes the tier-2 gate genuinely fail-closed (field-closed on the
//! #244 T14s): the DeviceGuard registry VirtualizationBasedSecurityStatus is
//! ABSENT on some VBS-running machines (reporter's machine: WMI says 2, the
//! value is not in the registry), so requiring registry Some(2) - as 0.8.0
//! and 0.8.1 both did - silently disarms the gate exactly where the tier is
//! live. The unknown state is now explicit: SDEV table present + VBS state
//! unreadable -> refuse (the cost of a miss is a whole-machine bugcheck; the
//! cost of this refusal is reading the printed WMI command). VBS definitively
//! off / configured-not-running still passes. Mock-able branches: SDEV
//! present, registry absent, VBS=2.
//! v0.8.1 re-grounds the tier-2 gate in the DOCUMENTED trigger (correction
//! round, 2026-11-15): "secure PCI" keys on an SDEV (Secure Devices) ACPI
//! table + VBS running - since Windows 10 2004 (19041.423) unsupported
//! config-space access is blocked (MCFG parsing + mapping named explicitly)
//! and a blocked access bugchecks; the secure kernel parses SDEV (MS
//! KB4568831 ThinkPad troubleshoot page, ESS doc, CHIPSEC install doc). The
//! previous SystemGuard-registry heuristic has no documented tie to secure
//! PCI and is demoted to a conservative secondary signal; the SDEV check is
//! a GetSystemFirmwareTable('ACPI','SDEV') presence probe. The documented
//! off-switch is firmware (Enhanced Windows Biometric Security / ESS), not a
//! Windows reinstall - the refusal text now says so.
//! v0.8.0 refuses the ECAM probes on the "secure PCI" tier (issue #244): when
//! System Guard Secure Launch is provisioned (DeviceGuard\Scenarios\SystemGuard
//! or the SecureLaunch alias) and VBS is running, a raw config-space read does
//! not come back as a denied map (win32 5) - the hypervisor enforces it behind
//! the map and the access is a whole-machine bugcheck 0x1EA
//! (SECURE_PCI_CONFIG_SPACE_ACCESS_VIOLATION). The platform gates gain a VBS
//! status readback and a Secure Launch line, and the HVCI wording is corrected
//! against field data: HVCI-on hosts run the probe fine (#188/#204/#218) - it
//! is the Secure Launch tier that bluescreens.
//! v0.7.9 lands the issue #237 disassembly round (JeusChrit, 595.44.15 GSP +
//! VBIOS Falcon): GPC-indexed arrays extended to 12 slots (AD102-class),
//! per-GPC ROP mask 0x822880+4g and the Ada TPC RECONFIG RAM 0x822800+4g
//! (our old 0x820788 was the GA100 layout), ClockManager VF/Speedo trims
//! 0x8213a0-3ac (10-bit s6-temp+s4-volt words - the #147 UV-relevant knobs),
//! the VBIOS app08 override-pair regions 0x822148-1fc/0x822300-444, the
//! PLM write-enable bits (0x8200f8 bit4 = PL0 enable per the TU102/116
//! OBJBSP writer; 0x823b24/28 bit6 = PL2, the app08 gate - which also
//! settles stock EN_SW_OVERRIDE=1 as routine VBIOS behavior), and the GB20x
//! HAL 67-71 PES/OFA relocation 0x822a78/0x822a68 (why 0x820dbc reads
//! all-badf on GB206).
//! Same-version round 4 (2026-11-20, after the AD102 4090 first live LTS
//! readout): the per-FBP L2 arrays on Ada (cand 0x821200+4f / sw 0x822080+4f
//! / eff 0x822900+4f, fbp=0..5) with the (LTC[2f+1]<<4)|LTC[2f] packing
//! cross-check against the LTS_L2SLICE nibbles (the 4090 proves the identity:
//! nibbles 1/8/2/4... pack to 0x81/0x42/0x24/0x18), the 0x8211c0-0x821240
//! scan for Ada's OPT_ROP_L2_DEFECTIVE_FBP (GA100 dict had 0x8205e8), the
//! app08 0x6ae4 source tables 0x821480-584 / 0x822a48-2c44, the complete
//! app08 write gate (helper 0x944c over the two OBJFUSE query words
//! 0x8203f4/0x8204e4 + both PL2 write-enable bits), the two LTC broadcast
//! words 0x17e000/0x17e27c (active-LTC-count copies of 0x12006c low 5 bits),
//! and the stale-GA100-label fixes on Ada (SM_OVR/STAT banks, TPC_RECFG,
//! SYS_PIPE -> TPC-disable bank A, Ada GPC7..11 relocated, 0x8203f0 dedupe).
//! Same-version UI/inventory round (2026-11-13): all-ones cells render
//! green everywhere so the PLM survey's OPEN marker needs no text tag and
//! two-column rows keep their alignment, and --inventory now runs with no
//! NVIDIA GPU present - it then prints the system facts alone.
//! v0.7.8 fixes two more inventory bugs, both field-caught on a ROG Strix
//! G614JV (i7-13650HX + 2x32G DDR5 SODIMM): hybrid CPUs broke the
//! logical/tpc core division (E-cores are single-threaded - a 6P+8E 14-core
//! chip printed "10 cores"; now RelationProcessorCore entries from
//! GetLogicalProcessorInformationEx are counted across all groups, with a
//! self-validating variable-length walk and the division kept as fallback),
//! and DDR5 >=32GiB SODIMMs overflow the 15-bit MiB form of the SMBIOS
//! Type 17 size field, so the extended size @0x1D is now preferred whenever
//! it carries a real value ("128 MiB" slots -> 32768).
//! v0.7.7 adds the GB206 TPC CTRL row (0x820838+4g, 12 GPCs, read-only) to
//! the blackwell branch - the writable-override sibling of the 0x820c38
//! STATUS pair already captured as GA100_SM_STAT; requested on discussion
//! #216 (desktop 5060 Ti vs 460 laptop floorsweep comparison).
//! v0.7.6 fixes two inventory bugs field-caught on a Huananzhi X99-F8D dual
//! E5-2699v3: the CPU line counted only the calling thread's processor group
//! (GetNativeSystemInfo is group-scoped - 8 threads shown on a 72-thread
//! box; now GetActiveProcessorCount(ALL_PROCESSOR_GROUPS)), and the SMBIOS
//! Type 17 ConfiguredMemoryClockSpeed was read at 0x21 - one past the spec's
//! 0x20 - stitching 0x08 + a string byte into "29704 MT/s" on DDR4-2133
//! (most boards' short Type 17 records never reached the misaligned read;
//! offset fixed, plausibility gate kept).
//! v0.7.5 moves the GR topology anchor (0x409604) out of the turing gate to
//! every family - three-point calibrated (TU104 KO 0x06030005, TU106 2070
//! 0x08040003, TU106 1e93 0x08040006: byte3 = die GPC slots, byte0 = active
//! GPC count) - making it the open-questions #19 polarity discriminator on
//! Ampere (GA106 byte0 4 = masks bit=off, 7 = bit=on).
//! v0.7.4 adds the GA100 VFI dictionary round (reading-notes 2026-11-11),
//! three read-only sections in one build: (1) the kate-land/ga100vfi
//! dictionary - fuse-controller core, the 17 row0/1 security aliases, the
//! fused SM_SPEED_SELECT family, STATUS_OPT_* effective words - probed on
//! every die at the GA100 offsets; (2) the Turing mirror probe (16 words x
//! {0x820xxx, -0x800000, -0x7FF000}) that settled where the option VALUES
//! live on TU106: -0x7FF000 is the real bank (#187/TU104), 0x820xxx decodes
//! a control-agreeing surface with empty option slots; (3) for turing dies
//! the whole dictionary printed a second time at the shifted base, plus the
//! GR-topology 0x409604 cross-check anchor. The alias table carries
//! FEATURE_FUSES_OVR_DIS (FFDO, 0x8203f0 primary / 0x213f0 shifted).
//! Coverage completion (2026-11-12, same version): the repo's option map
//! holds 672 words and the first pass swept 29 - the fuse-side
//! _DISABLE/_DEFECTIVE pairs, the _CP shadow family (volatile
//! floorsweep-reversal candidates), the TPC per-GPC disable/reconfig/
//! defective words and the PCIE devid/magic words are now swept too
//! (~120/672; the ~550 GA100-specific blocks stay excluded by design).
//! v0.7.1 widens the inventory block: physical RAM total + per-module
//! the kate-land/ga100vfi fuse-controller map is cross-family shared IP
//! (0x8203f0 identical on GA100 and TU106), so the controller core, the 17
//! row0/1 security aliases behind the goldilocks glitch state, the fused
//! SM_SPEED_SELECT family and the STATUS_OPT_* effective words (scalars +
//! PES/ROP_L2/TPC arrays) are probed read-only on every die. badf5040 =
//! word exists behind a PLM; ffffffff/badf1100 = not decoded here - the
//! per-die existence answer IS the experiment (open question #SBFE).
//! v0.7.1 widens the inventory block: physical RAM total + per-module
//! SMBIOS Type 17 rows (slot / capacity / MT/s, no serials), disk models
//! with volumes and partition offsets (unelevated volume extents), and the
//! other PCI devices on the bus. The Secure Boot note now says "may not
//! load" - field reports show the probe running on some SB-ON hosts. The
//! per-card driver / GSP read anchors on the driver's own bound-instance list
//! (Services\nvlddmkm\Enum, the maker's ghost-free source) instead of the
//! devnode property walk, which a card-swap ghost can mislead. The #99
//! PF-FLR driver advisory is withdrawn - not verified beyond one issue.
//! v0.7.0 adds the unelevated `--inventory` block (the issue-report hardware
//! snapshot): OS/CPU/board/BIOS/chassis from the registry + raw SMBIOS,
//! per-card driver / VBIOS / EnableGpuFirmware from the class key + nvapi,
//! and a device-id family verdict with pre-flight advisories (Turing GSP
//! legacy mode, the #99 PF-FLR driver family, Secure Boot, laptop chassis).
//! Every mode prints the block first, so a full dump carries its own platform
//! context; `--inventory` prints it alone - no admin, no driver, nothing
//! written.
//! v0.6.14 adds a reference-map line to the TPC block: a STATUS vector
//! byte-identical to the two independent RTX 3070 samples (#169/#54) prints
//! the match, so future reports self-classify as standard binning.
//! v0.6.13 adds the read-only `USB4:` block (issue #54): both Microsoft
//! connection-manager service start types plus the USB4 devnode IDs, and a
//! verdict on whether the device-router takeover reset is suppressed. The
//! per-GPC TPC block, the POWER block and every probe value are unchanged.
//! v0.6.12 redesigns the 0.6.11 arm to a REGISTRY-ONLY lifecycle: --safeboot-arm
//! writes just the two SafeBoot whitelist subkeys (the check is name-based);
//! no binary and no service are staged, and the safe-mode run extracts to
//! %TEMP% and builds the service exactly as a normal-mode run does, so the
//! driver copy exists only for the seconds of each probe run (the 0.6.11
//! persistent %ProgramData% copy + demand-start service was a ready-made
//! BYOVD slot). The proof round uses that same temp layout.
//! v0.6.11 adds --safeboot-arm / --safeboot-disarm (issue #37): stage and
//! remove the pmxdrv vehicle for Safe Mode - the SafeBoot\Minimal/Network
//! whitelist that StartService checks (win32 1084), with an in-session
//! self-heal attempt on 1084 and boot-frozen fallback instructions.
//! v0.6.10 adds the read-only per-GPC TPC floorsweep block for Ampere/Ada
//! (issue #169): STATUS/CTRL pair, GPC-level disable/defect masks, raw
//! OPT/DEFECT banks, and a defect-vs-override-candidate verdict.
//! v0.6.9 maps the Blackwell (GB20x) families onto the FEAT bank and dumps
//! their fuse/selector words read-only (issue #168): a gapped READOUT_1
//! decoder, a PL3-only PLM verdict, and a family note saying the re-apply
//! cannot open the gate because no GB20x payload exists. Also prints the
//! "closed (PL3-only writes)" PLM state.
//! v0.6.8 adds the read-only POWER section: the card's and its upstream root
//! port's PMCSR / D-state, the register-side witness of the platform's
//! `_PR3`/`_OFF` rail path (issue #164/#165).
//! v0.6.3 adds the HVCI runtime probe (SystemCodeIntegrityInformation) to the
//! platform gates and a denied-map precondition breakdown (issue #118).
//! v0.6.2 adds cumulative per-stage [+ms] timing lines (the loader's issue#38
//! convention) so a slow run shows where its time went, and tightens the
//! exit-side temp-file retry grain.
//! v0.6.1 replaces the powershell.exe GPU discovery (~5 s paid every run)
//! with a native CfgMgr32 walk - same OS sources, no spawned process, works
//! unelevated.
//! v0.5.0 adds a read-only config-space ReBAR probe (ECAM via MCFG; the
//! BAR1-resize answer board A4G/ReBAR settings can and cannot provide).
//!
//! Reads the registers the EFI unlock stage touches, from inside the running
//! OS, and - where the EFI chain left the FEAT PLM gate open (Ampere/Ada AON
//! behavior, issue #6) - re-applies the SS override values without a reboot.
//! On Blackwell everything is read-only: the 0x823xxx FEAT words ARE readable
//! there, but the gate admits only PL3 writes (signed firmware) and there is
//! no booter to run, so --reapply refuses instead of pretending.
//!
//! Driver lifecycle (strict, cmp50hx "remove-when-done" model): the
//! Intel-signed pmxdrv.sys is EMBEDDED, extracted to %TEMP% on demand,
//! loaded under its own service name (SSDIAG_PMXDRV), and STOPPED + DELETED
//! on exit - nothing stays in the user's service list. If a PMXDRV-class
//! driver is already running (e.g. deployed by nvoc), it is borrowed and
//! left untouched. Requires elevation for the deploy path.
//!
//! Usage:
//!   ssdiag --bar0 0x50000000             # debug dump + FEAT verdict
//!   ssdiag --bar0 0x50000000 --reapply   # + SS0=0x88888888 SS1=0x8 when open
//!
//! Read-back of written values is the only success criterion (const. 1.1).

#![windows_subsystem = "console"]

use sha2::{Digest, Sha256};
use std::ptr;

mod fuse_decode;
mod cmp_gen3;
mod rm_pcie;

// ---------------------------------------------------------------- embedded driver

/// In-tree copy of nvoc `core/src/kmd/pmxdrv.sys` (Intel 2019 Authenticode
/// build). Pinned hash must equal nvoc's `PMXDRV_SYS_SHA256`; startup
/// verifies and fails closed on any mismatch. Compiled out of the opt-in
/// ThrottleStop build, which carries its own pinned image instead.
#[cfg(not(feature = "throttlestop"))]
const PMXDRV_SYS: &[u8] = include_bytes!("pmxdrv.sys");
#[cfg(not(feature = "throttlestop"))]
const PMXDRV_SYS_SHA256: &str =
    "b1a8ee1222eea5f199028d90b9b77c2acf46d6d84a9e125403b2888c6f681c72";

const SERVICE_NAME: &str = "SSDIAG_PMXDRV";
#[cfg(not(feature = "throttlestop"))]
const TEMP_SYS: &str = "ssdiag-pmxdrv.sys";

/// One line of the runtime help: which driver this binary carries. The two
/// builds share one command line, so only this paragraph differs.
#[cfg(feature = "throttlestop")]
const DRIVER_HELP: &str =
    "ThrottleStop.sys embedded (TechPowerUp 3.0.0.0, hash-pinned; CVE-2025-7771),
    deployed as its own service on demand and stopped+deleted on every exit
    path. The command line is identical to the default pmxdrv build - the
    executable selects the transport; no selector flags exist.";
#[cfg(not(feature = "throttlestop"))]
const DRIVER_HELP: &str =
    "pmxdrv.sys embedded (Intel-signed, hash-pinned), deployed as its own service
    on demand and stopped+deleted on every exit path. A separate --features
    throttlestop build bundles ThrottleStop.sys as a drop-in transport instead,
    with the same command line.";

// ---------------------------------------------------------------- win32

#[allow(non_snake_case)]
mod win {
    use std::ffi::c_void;
    pub type Handle = *mut c_void;
    #[link(name = "advapi32")]
    extern "system" {
        pub fn OpenSCManagerW(
            machine: *const u16,
            db: *const u16,
            access: u32,
        ) -> Handle;
        pub fn OpenServiceW(h: Handle, name: *const u16, access: u32) -> Handle;
        pub fn CreateServiceW(
            h: Handle,
            name: *const u16,
            display: *const u16,
            access: u32,
            svc_type: u32,
            start_type: u32,
            err_type: u32,
            path: *const u16,
            order: *const u16,
            tag: *const u32,
            deps: *const u16,
            account: *const u16,
            password: *const u16,
        ) -> Handle;
        pub fn StartServiceW(h: Handle, argc: u32, argv: *const *const u16) -> i32;
        pub fn ControlService(
            h: Handle,
            code: u32,
            status: *mut ServiceStatus,
        ) -> i32;
        pub fn QueryServiceStatus(h: Handle, status: *mut ServiceStatus) -> i32;
        pub fn DeleteService(h: Handle) -> i32;
        pub fn CloseServiceHandle(h: Handle) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            sa: *const c_void,
            disposition: u32,
            flags: u32,
            template: *const c_void,
        ) -> Handle;
        pub fn DeviceIoControl(
            h: Handle,
            ioctl: u32,
            inbuf: *const c_void,
            inlen: u32,
            outbuf: *mut c_void,
            outlen: u32,
            returned: *mut u32,
            overlapped: *const c_void,
        ) -> i32;
        pub fn CloseHandle(h: Handle) -> i32;
        pub fn GetLastError() -> u32;
        pub fn GetSystemFirmwareTable(
            provider: u32,
            table_id: u32,
            buffer: *mut u8,
            buffer_size: u32,
        ) -> u32;
        pub fn LoadLibraryW(name: *const u16) -> Handle;
        pub fn GetProcAddress(h: Handle, name: *const u8) -> *const c_void;
        pub fn GetStdHandle(nStdHandle: u32) -> Handle;
        pub fn GetConsoleMode(hConsole: Handle, mode: *mut u32) -> i32;
        pub fn SetConsoleMode(hConsole: Handle, mode: u32) -> i32;
        pub fn SetConsoleCtrlHandler(
            handler: Option<unsafe extern "system" fn(u32) -> i32>,
            add: i32,
        ) -> i32;
        pub fn GlobalMemoryStatusEx(buf: *mut c_void) -> i32;
        pub fn FindFirstVolumeW(buf: *mut u16, len: u32) -> Handle;
        pub fn FindNextVolumeW(h: Handle, buf: *mut u16, len: u32) -> i32;
        pub fn FindVolumeClose(h: Handle) -> i32;
        pub fn GetVolumePathNamesForVolumeNameW(
            name: *const u16,
            buf: *mut u16,
            len: u32,
            ret: *mut u32,
        ) -> i32;
        #[link_name = "GetVolumeInformationW"]
        pub fn GetVolumeInformationW(
            root: *const u16,
            vol_buf: *mut u16,
            vol_len: u32,
            serial: *mut u32,
            maxlen: *mut u32,
            flags: *mut u32,
            fs_buf: *mut u16,
            fs_len: u32,
        ) -> i32;
        pub fn GetDiskFreeSpaceExW(
            dir: *const u16,
            free_avail: *mut u64,
            total: *mut u64,
            total_free: *mut u64,
        ) -> i32;
        pub fn GetNativeSystemInfo(info: *mut SystemInfo) -> i32;
        pub fn GetActiveProcessorCount(GroupNumber: u16) -> u32;
        pub fn GetLogicalProcessorInformationEx(
            relationship: u32,
            buffer: *mut u8,
            return_length: *mut u32,
        ) -> i32;
        pub fn GetCurrentProcess() -> Handle;
        pub fn GetCurrentThread() -> Handle;
        pub fn SetPriorityClass(hProcess: Handle, priority_class: u32) -> i32;
        pub fn SetThreadPriority(hThread: Handle, priority: i32) -> i32;
    }

    /// Field layout matches winnt.h SYSTEM_INFO for x64 (ULONG_PTR fields
    /// are 8 bytes here - active_mask as u32 silently shifted everything
    /// after it and num_processors read as 0).
    #[repr(C)]
    pub struct SystemInfo {
        pub arch: u16,
        pub reserved: u16,
        pub page_size: u32,
        pub min_addr: *mut c_void,
        pub max_addr: *mut c_void,
        pub active_mask: usize,
        pub num_processors: u32,
        pub processor_type: u32,
        pub alloc_granularity: u32,
        pub processor_level: u16,
        pub processor_revision: u16,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct ServiceStatus {
        pub service_type: u32,
        pub current_state: u32,
        pub controls_accepted: u32,
        pub win32_exit: u32,
        pub specific_exit: u32,
        pub checkpoint: u32,
        pub wait_hint: u32,
    }
}

/// One HKEY_LOCAL_MACHINE DWORD, read for the platform pre-flight. Kept as a
/// separate tiny module so the main `win` block stays kernel32-only.
mod reg {
    use std::ffi::c_void;
    #[link(name = "advapi32")]
    extern "system" {
        pub fn RegGetValueW(
            hkey: isize,
            subkey: *const u16,
            value: *const u16,
            flags: u32,
            typ: *mut u32,
            data: *mut core::ffi::c_void,
            cbdata: *mut u32,
        ) -> i32;
        // SafeMode whitelist staging (--safeboot-arm / self-heal on 1084)
        pub fn RegCreateKeyExW(
            hkey: isize,
            subkey: *const u16,
            reserved: u32,
            class: *const u16,
            options: u32,
            sam: u32,
            sec: *const c_void,
            out: *mut isize,
            disp: *mut u32,
        ) -> i32;
        pub fn RegSetValueExW(
            hkey: isize,
            name: *const u16,
            reserved: u32,
            typ: u32,
            data: *const u16,
            cb: u32,
        ) -> i32;
        pub fn RegOpenKeyExW(
            hkey: isize,
            subkey: *const u16,
            options: u32,
            sam: u32,
            out: *mut isize,
        ) -> i32;
        pub fn RegDeleteTreeW(hkey: isize, subkey: *const u16) -> i32;
        pub fn RegCloseKey(hkey: isize) -> i32;
    }
}

// ---------------------------------------------------------------- code integrity (HVCI runtime state)

// HVCI runtime probe: NtQuerySystemInformation(SystemCodeIntegrityInformation = 103) -
// the authoritative *runtime* HVCI state. The registry value under
// HVCI\Scenario reads back as the CONFIGURED policy (often absent on
// machines where Windows 11 enabled memory integrity by default, which
// `gate_word` prints as "unknown"). HVCI running = bit 0x10 (KMCI strict
// mode); bit 0x2 = test signing. Issue #118 originally pinned this bit as
// the gate behind a MAP_PHYS `win32 error 5` on an otherwise healthy,
// elevated run; field data has since corrected that - HVCI-on hosts run the
// probe fine (#188/#204/#218), and the #118/B-station refusals were AV
// kernel filters. The hard ECAM gate sits one tier up: with System Guard
// Secure Launch provisioned, the same read is a whole-machine bugcheck
// 0x1EA, refused before any deployment (issue #244, v0.8.0).
#[link(name = "ntdll")]
extern "system" {
    fn NtQuerySystemInformation(
        class: u32, // SYSTEM_INFORMATION_CLASS
        buffer: *mut core::ffi::c_void,
        length: u32,
        returned: *mut u32,
    ) -> i32;
}

const SYSTEM_CODEINTEGRITY_INFORMATION: u32 = 103;
const CI_OPTION_HVCI_KMCI_ENABLED: u32 = 0x10;

// Some(true) = HVCI running; Some(false) = clear; None = query refused
// (treat as unknown, never as a verdict).
fn hvci_runtime() -> Option<bool> {
    #[repr(C)]
    struct CiInfo {
        // SYSTEM_CODEINTEGRITY_INFORMATION opens with the struct Length -
        // the kernel validates it and returns STATUS_INVALID_PARAMETER
        // otherwise (the original probe left it out and read as "refused"
        // even elevated).
        length: u32,
        options: u32,
    }
    let mut info = CiInfo {
        length: core::mem::size_of::<CiInfo>() as u32,
        options: 0,
    };
    let mut returned: u32 = 0;
    // Safety: buffer/length describe the struct; class and sizes are the
    // documented pair for SystemCodeIntegrityInformation.
    let rc = unsafe {
        NtQuerySystemInformation(
            SYSTEM_CODEINTEGRITY_INFORMATION,
            (&mut info as *mut CiInfo).cast(),
            core::mem::size_of::<CiInfo>() as u32,
            &mut returned,
        )
    };
    if rc != 0 || (returned as usize) < core::mem::size_of::<CiInfo>() {
        return None;
    }
    Some(info.options & CI_OPTION_HVCI_KMCI_ENABLED != 0)
}

static MAP_DENIED_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Issue #118 (Catnip's point, adopted): a raw `win32 error 5` plus
/// "card skipped" reads like a verdict on the card, while the identical
/// output is produced by at least four preconditions. Printed once, on
/// the first denied map, so the user knows which gate to suspect.
fn map_denied_guidance() {
    if MAP_DENIED_SHOWN.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    println!("{}", yellow("MAP denied (win32 error 5) - candidate preconditions, most likely first:"));
    let hvci = hvci_runtime();
    match hvci {
        Some(true) => println!(
            "  1. HVCI (memory integrity) is RUNNING on this kernel - code-integrity
     gates are up, but on its own HVCI does not refuse these maps (field:
     #188/#204/#218 all ran with HVCI on), so treat this as background and
     keep reading. The separate tier to know about: with the SDEV table
     present and VBS running, the same read is a whole-machine bugcheck
     0x1EA - this tool refuses that case before deploying anything
     (issue #244)."
        ),
        Some(false) => println!("  1. HVCI is not running - mapping itself is not policy-blocked;"),
        None => println!("  1. HVCI runtime state could not be queried (treat as unknown);"),
    }
    println!("  2. a kernel-mode AV/EDR filter driver vetoing the map (user-mode AV processes");
    println!("     being closed does NOT unload it - temporarily remove the AV kernel");
    println!("     component instead of pausing protection);");
    println!("  3. the driver never actually loaded (SCM event 7045 says installed, but");
    println!("     CodeIntegrity events 3077/3089 say refused - check the System log).");
}

// ---------------------------------------------------------------- cfgmgr32 (GPU discovery)

/// CfgMgr32 - the layer Win32_PnPAllocatedResource / Get-PnpDevice wrap.
/// Used directly for GPU discovery so the run does not pay for a powershell.exe
/// spawn (~5 s measured) on every startup. Read-only, works unelevated.
#[allow(non_snake_case)]
mod cm {
    use std::ffi::c_void;
    pub type ConfigRet = u32; // CONFIGRET = RETURN_TYPE
    pub type DevInst = u32; // DEVINST = DWORD
    // DWORD_PTR: on x64 these handles are pointer-sized - declaring them u32
    // truncates the handle and CM_Get_Next_Res_Des fails CR_INVALID_RES_DES
    pub type LogConf = usize; // LOG_CONF = DWORD_PTR
    pub type ResDes = usize; // RES_DES = DWORD_PTR

    pub const CR_SUCCESS: u32 = 0x0000_0000;
    pub const CM_GETIDLIST_FILTER_CLASS: u32 = 0x0000_0200;
    pub const CM_GETIDLIST_FILTER_ENUMERATOR: u32 = 0x0000_0001;
    pub const ALLOC_LOG_CONF: u32 = 0x0000_0002; // the allocated (boot-assigned) config
    // Remaining CM_Get_First_Log_Conf priorities. An unstarted device (safe
    // mode blocks nvlddmkm, so PnP leaves it Stopped) can lack the ALLOC
    // config while a lower priority still carries the firmware-assigned
    // ranges - issue #37 field report.
    pub const BOOT_LOG_CONF: u32 = 0x0000_0003;
    pub const FORCED_LOG_CONF: u32 = 0x0000_0004;
    pub const OVERRIDE_LOG_CONF: u32 = 0x0000_0005;
    pub const BASIC_LOG_CONF: u32 = 0x0000_0006;
    pub const RES_TYPE_MEM: u32 = 0x0000_0001;
    pub const RES_TYPE_MEM_LARGE: u32 = 0x0000_0007; // >= 4 GiB descriptors
    // CM_DRP numbering field-verified with a live devnode probe (values ARE
    // 1-based here, not the 0-based layout some headers suggest):
    // 1=DeviceDesc, 10=Driver class slot, 14=LocationInformation, 22=BusNumber
    pub const CM_DRP_DEVICEDESC: u32 = 0x0000_0001;
    pub const CM_DRP_DRIVER: u32 = 0x0000_000A;
    pub const CM_DRP_LOCATION_INFORMATION: u32 = 0x0000_000E;
    pub const CM_DRP_BUSNUMBER: u32 = 0x0000_0016;
    pub const CM_DRP_ADDRESS: u32 = 0x0000_001D;
    // CM_POWER_DATA REG_BINARY property (Device Manager "Power data").
    pub const CM_DRP_DEVICE_POWER_DATA: u32 = 0x0000_001F;

    #[link(name = "cfgmgr32")]
    extern "system" {
        pub fn CM_Get_Device_ID_List_SizeW(len: *mut u32, filter: *const u16, flags: u32) -> ConfigRet;
        pub fn CM_Get_Device_ID_ListW(filter: *const u16, buf: *mut u16, buflen: u32, flags: u32) -> ConfigRet;
        pub fn CM_Locate_DevNodeW(devinst: *mut DevInst, id: *mut u16, flags: u32) -> ConfigRet;
        // upstream bridge of a devnode - the _PR3/_OFF owner (POWER section)
        pub fn CM_Get_Parent(parent: *mut DevInst, devinst: DevInst, flags: u32) -> ConfigRet;
        pub fn CM_Get_Device_IDW(devinst: DevInst, buf: *mut u16, buflen: u32, flags: u32)
            -> ConfigRet;
        // the log-conf family has no W export: the plain name IS the wide entry
        pub fn CM_Get_First_Log_Conf(logconf: *mut LogConf, devinst: DevInst, priority: u32) -> ConfigRet;
        pub fn CM_Get_Next_Res_Des(
            rd: *mut ResDes,
            cur: ResDes,
            restype: u32,
            out_type: *mut u32,
            flags: u32,
        ) -> ConfigRet;
        pub fn CM_Get_Res_Des_Data(rd: ResDes, buf: *mut c_void, buflen: u32, flags: u32) -> ConfigRet;
        pub fn CM_Free_Res_Des_Handle(rd: ResDes) -> ConfigRet;
        pub fn CM_Free_Log_Conf_Handle(lc: LogConf) -> ConfigRet;
        pub fn CM_Get_DevNode_Registry_PropertyW(
            devinst: DevInst,
            prop: u32,
            regtype: *mut u32,
            buf: *mut c_void,
            len: *mut u32,
            flags: u32,
        ) -> ConfigRet;
        // PnP devnode state/problem code (Device Manager Code 43 etc.) after
        // a restart-device trigger.
        pub fn CM_Get_DevNode_Status(
            status: *mut u32,
            problem: *mut u32,
            devinst: DevInst,
            flags: u32,
        ) -> ConfigRet;
        // device -> its disk interface paths (\\?\scsi#...), the documented
        // bridge from a PnP devnode to a PhysicalDrive number
        pub fn CM_Get_Device_Interface_ListW(
            guid: *const u8,
            device_id: *const u16,
            buffer: *mut u16,
            buffer_len: u32,
            flags: u32,
        ) -> ConfigRet;
    }
}

const HKEY_LOCAL_MACHINE: isize = 0x8000_0002;
const RRF_RT_REG_DWORD: u32 = 0x0000_0010;

/// None = the value is absent (or unreadable), which the caller must print as
/// "unknown" rather than as a pass.
fn hklm_dword(subkey: &str, value: &str) -> Option<u32> {
    let sub = wide(subkey);
    let val = wide(value);
    let mut data: u32 = 0;
    let mut cb: u32 = 4;
    let rc = unsafe {
        reg::RegGetValueW(
            HKEY_LOCAL_MACHINE,
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_DWORD,
            core::ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut cb,
        )
    };
    if rc == 0 && cb == 4 {
        Some(data)
    } else {
        None
    }
}

/// Write one HKLM DWORD under an existing key (RegOpenKeyExW, never creates a
/// key) and verify the value by read-back. Used by the opt-in CMP 40HX Gen3
/// path for the NVIDIA RM `RMPcieLinkSpeed` policy; a read-back mismatch is
/// an error, never a silent success.
fn hklm_set_dword_verified(subkey: &str, value: &str, data: u32) -> Result<(), String> {
    let sub = wide(subkey);
    let val = wide(value);
    let mut hk: isize = 0;
    let rc = unsafe {
        reg::RegOpenKeyExW(HKEY_LOCAL_MACHINE, sub.as_ptr(), 0, KEY_WRITE, &mut hk)
    };
    if rc != 0 {
        return Err(format!("RegOpenKeyEx({subkey}) failed: win32 {rc}"));
    }
    let rc = unsafe {
        reg::RegSetValueExW(
            hk,
            val.as_ptr(),
            0,
            REG_DWORD,
            (&data as *const u32).cast(),
            4,
        )
    };
    unsafe {
        reg::RegCloseKey(hk);
    }
    if rc != 0 {
        return Err(format!("RegSetValueEx({subkey}\\{value}) failed: win32 {rc}"));
    }
    match hklm_dword(subkey, value) {
        Some(got) if got == data => Ok(()),
        Some(got) => Err(format!(
            "read-back mismatch for {subkey}\\{value}: got {got:#x}, want {data:#x}"
        )),
        None => Err(format!(
            "read-back missing for {subkey}\\{value} after write"
        )),
    }
}

const CI_CONFIG: &str = "SYSTEM\\CurrentControlSet\\Control\\CI\\Config";
const HVCI_SCENARIO: &str =
    "SYSTEM\\CurrentControlSet\\Control\\DeviceGuard\\Scenarios\\HypervisorEnforcedCodeIntegrity";
/// `UEFISecureBootEnabled`: 1 = Secure Boot on, 0 = off; readable unelevated.
const SECUREBOOT_STATE: &str = r"SYSTEM\CurrentControlSet\Control\SecureBoot\State";
/// System Guard Secure Launch (DRTM) provisioning knob - the documented
/// registry path (learn.microsoft.com System Guard Secure Launch and SMM
/// protection); GPO/MDM/Windows Security "Firmware protection" and OEM
/// image-time provisioning land here.
const SYSTEMGUARD_SCENARIO: &str =
    r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\SystemGuard";
/// Alias key some GPO/MDM guides report; read defensively - whichever
/// exists counts as provisioned.
const SECURELAUNCH_SCENARIO: &str =
    r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\SecureLaunch";
/// `VirtualizationBasedSecurityStatus` under the DeviceGuard key:
/// kernel-written at boot - 2 = configured AND running, 1 = configured but
/// not running, 0 = off. The WMI Win32_DeviceGuard field mirrors it.
const DEVICEGUARD_KEY: &str = r"SYSTEM\CurrentControlSet\Control\DeviceGuard";

fn gate_word(v: Option<u32>) -> &'static str {
    match v {
        Some(0) => "OFF",
        Some(_) => "ON",
        None => "unknown (value absent - the Windows default applies)",
    }
}

/// gate_word, colored: OFF = green (nothing gates the probe here), ON = red,
/// unknown = yellow. Platform-block polish (2026-11-12 user feedback).
fn gate_word_c(v: Option<u32>) -> String {
    match v {
        Some(0) => green("OFF"),
        Some(_) => red("ON"),
        None => yellow(gate_word(v)),
    }
}

/// Some(true) = a Secure Launch / System Guard scenario key is set to 1
/// (tier-2 provisioned); Some(false) = a key exists and reads 0; None = no
/// key at all (the common case on machines without OEM/GPO provisioning).
fn securelaunch_provisioned() -> Option<bool> {
    let a = hklm_dword(SYSTEMGUARD_SCENARIO, "Enabled");
    let b = hklm_dword(SECURELAUNCH_SCENARIO, "Enabled");
    match (a, b) {
        (None, None) => None,
        (Some(1), _) | (_, Some(1)) => Some(true),
        _ => Some(false),
    }
}

/// VBS runtime readback: 2 = running, 1 = configured not running, 0 = off.
/// "Kernel-written at boot" was the 0.8.0 assumption - field-corrected on
/// the #244 T14s (build 26300): the value is ABSENT there while WMI
/// Win32_DeviceGuard still reports 2, so None means UNVERIFIED, not off.
fn vbs_status() -> Option<u32> {
    hklm_dword(DEVICEGUARD_KEY, "VirtualizationBasedSecurityStatus")
}

/// WMI fallback for the registry-absent case (#244/#418): the registry value
/// is missing on some machines whether VBS is running (#244) or genuinely off
/// (#418), so when it is None AND the SDEV table is present, query the same
/// `Win32_DeviceGuard` WMI class the user verification command reads.
/// 0 = off, 1 = configured-not-running, 2 = running. Any spawn failure,
/// timeout, non-zero exit, or unparseable/extra output yields None, which the
/// gate treats as unverified and refuses (fail-closed).
///
/// This runs ONLY on the rare fallback branch (registry None + SDEV present),
/// never on the normal platform-gate path. The answer (including failure) is
/// cached for the process lifetime, so the repeated `secure_pci_armed()` calls
/// in preflight / ensure_driver / ensure_pmx pay at most one PowerShell start.
const WMI_VBS_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(4);

const WMI_VBS_QUERY: &str = r#"$ErrorActionPreference='Stop'; (Get-CimInstance -Namespace 'root\Microsoft\Windows\DeviceGuard' -ClassName Win32_DeviceGuard -ErrorAction Stop).VirtualizationBasedSecurityStatus"#;

static WMI_VBS_CACHE: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();

/// Parse the single integer printed by the WMI fallback query. `Some(v)` is a
/// single parsed integer token (valid VBS values are 0/1/2; the gate refuses
/// anything else); empty, whitespace-only, non-numeric, or multi-token/extra
/// output is None (fail-closed).
fn parse_wmi_vbs_status(out: &str) -> Option<u32> {
    let mut tokens = out.split_whitespace();
    let value = tokens.next()?;
    if tokens.next().is_some() {
        return None;
    }
    value.parse::<u32>().ok()
}

/// Resolve PowerShell only through an absolute Windows system path: an
/// elevated ssdiag run must not load a planted `powershell.exe` from its
/// working directory or PATH. Returns None if neither SystemRoot nor windir
/// yields an existing `System32\WindowsPowerShell\v1.0\powershell.exe`, and
/// the caller fails closed instead of falling back to the bare name.
fn powershell_exe() -> Option<std::path::PathBuf> {
    let mut roots = Vec::new();
    for key in ["SystemRoot", "windir"] {
        if let Some(raw) = std::env::var_os(key).filter(|v| !v.is_empty()) {
            let p = std::path::PathBuf::from(raw);
            if p.is_absolute() && !roots.contains(&p) {
                roots.push(p);
            }
        }
    }
    roots.into_iter().find_map(|root| {
        let full = root
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        full.is_file().then_some(full)
    })
}

fn wmi_vbs_status() -> Option<u32> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    let mut cmd = Command::new(powershell_exe()?);
    cmd.args([
        "-NoLogo",
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        WMI_VBS_QUERY,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().ok()?;
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    // Drain stdout on a helper thread so a hung query cannot fill the pipe and
    // block the child (or us). The child itself is polled to a hard deadline.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = String::new();
        let read_ok = stdout.read_to_string(&mut buf).is_ok();
        let _ = tx.send(read_ok.then_some(buf));
    });

    let deadline = Instant::now() + WMI_VBS_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                // Timeout or wait error: terminate and reap, never leave a
                // PowerShell process hanging behind a platform-gate check.
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let status = status?;
    if !status.success() {
        return None;
    }
    // The child has exited, so its stdout pipe normally reaches EOF at once;
    // give the reader thread a short bounded grace period and fail closed if
    // inherited handles keep the pipe open.
    let out = rx
        .recv_timeout(Duration::from_millis(500))
        .ok()
        .flatten()?;
    parse_wmi_vbs_status(&out)
}

/// Process-wide cache for the WMI fallback. `OnceLock<Option<u32>>` caches
/// failures/timeouts too (the inner None is a value, not "uninitialized").
fn wmi_vbs_status_cached() -> Option<u32> {
    *WMI_VBS_CACHE.get_or_init(wmi_vbs_status)
}

/// SDEV (Secure Devices) ACPI table present? This is the documented trigger
/// half of the "secure PCI" tier: with the table present and VBS running,
/// Windows restricts unsupported PCI config-space access - parsing the MCFG
/// table and mapping config space to virtual memory is named explicitly -
/// and a blocked access is a whole-machine bugcheck (MS troubleshoot page
/// for the KB4568831 ThinkPad stop errors; the ESS doc says the secure
/// kernel parses SDEV; CHIPSEC ships a PCI filter driver for the same
/// condition). Read via GetSystemFirmwareTable - unelevated, read-only, and
/// the query itself cannot trigger the bugcheck.
fn sdev_present() -> Option<bool> {
    let need =
        unsafe { win::GetSystemFirmwareTable(ACPI_PROVIDER, SDEV_TABLE, core::ptr::null_mut(), 0) };
    if need == 0 {
        return sdev_table_present(need, &[]);
    }
    let mut buf = vec![0u8; need as usize];
    let got = unsafe {
        win::GetSystemFirmwareTable(ACPI_PROVIDER, SDEV_TABLE, buf.as_mut_ptr(), need)
    };
    // 两次查询的大小不一致时，保留原有的切片越界检查。
    let signature = if got < 4 { &[] } else { &buf[..4] };
    sdev_table_present(need, signature)
}

fn sdev_table_present(need: u32, table: &[u8]) -> Option<bool> {
    if need == 0 {
        Some(false) // 系统未枚举到该表
    } else if table.starts_with(b"SDEV") {
        Some(true)
    } else {
        None // 读取失败、表头过短或签名不符
    }
}

/// Tier-2 armed. The DOCUMENTED trigger (issue #244 correction round): an
/// SDEV ACPI table plus VBS actually running. The registry VBS read-back is
/// not trustworthy as a NEGATIVE signal (absent on VBS-running machines -
/// the #244 T14s), so the unknown state fails CLOSED on the documented
/// trigger half: SDEV present + unreadable VBS state -> refuse. Only a
/// definitive "VBS not running" (0, or 1 = configured-not-running) clears
/// the gate, since without the hypervisor there is no enforcement face.
/// Since #418, when the registry value is absent AND SDEV is present, the
/// WMI `Win32_DeviceGuard.VirtualizationBasedSecurityStatus` field is queried
/// as a fallback: WMI 0/1 clears the gate, while WMI 2, an unexpected value,
/// or any query failure/timeout stays fail-closed. That query is only made in
/// this exact combination and is cached once per process; none of the other
/// branches call WMI.
/// The SystemGuard/SecureLaunch keys stay as a conservative secondary
/// signal, but only on a POSITIVE VBS=2 read - on an SDEV-less machine the
/// documented condition cannot be met, so unknown VBS there must not refuse
/// (that would misfire on ordinary machines).
fn secure_pci_armed() -> bool {
    secure_pci_armed_with(
        vbs_status,
        sdev_present,
        securelaunch_provisioned,
        wmi_vbs_status_cached,
    )
}

fn secure_pci_armed_with(
    vbs_status: impl FnOnce() -> Option<u32>,
    sdev_present: impl FnOnce() -> Option<bool>,
    securelaunch_provisioned: impl FnOnce() -> Option<bool>,
    wmi_vbs_status: impl FnOnce() -> Option<u32>,
) -> bool {
    match vbs_status() {
        Some(2) => sdev_present() == Some(true) || securelaunch_provisioned() == Some(true),
        // Registry value absent: keep #244 fail-closed on the SDEV trigger
        // half, but resolve only that ambiguous combination with the WMI
        // runtime field (#418). WMI 0/1 is a definitive "VBS not running";
        // WMI 2, an unexpected value, or a failed/timeout query (None) stays
        // armed. SDEV absent/unknown never queries WMI.
        None => match sdev_present() {
            Some(true) => !matches!(wmi_vbs_status(), Some(0) | Some(1)),
            _ => false,
        },
        _ => false, // 0 = off, 1 = configured-not-running: no enforcement
    }
}

const SECURE_PCI_REFUSAL: &str = "REFUSED: the Windows \"secure PCI\" tier is armed on this machine - the documented\ntrigger pair is present: an SDEV (Secure Devices) ACPI table plus VBS RUNNING\n(registry VirtualizationBasedSecurityStatus = 2, or the registry value is absent\nand the WMI Win32_DeviceGuard.VirtualizationBasedSecurityStatus fallback reports\n2). When the registry value is absent and SDEV is present, WMI 0/1 clears the\ngate, while WMI 2, an unexpected value, or a failed/timed-out query is refused\nfail-closed, since the value is absent on some VBS-running machines (issues\n#244/#418).\nIn this tier the secure kernel blocks unsupported PCI config-space access -\nparsing the MCFG table and mapping config space to virtual memory is named\nexplicitly in the docs - and the access does not come back as a denied map\n(win32 5): it is a whole-machine bugcheck 0x1EA\n(SECURE_PCI_CONFIG_SPACE_ACCESS_VIOLATION).\nThis refusal has no override flag on purpose.\n  - `ssdiag --inventory` still works (PnP only: no driver, no config-space read);\n  - the SS/PLM readback belongs on the EFI side (the read-only sampler);\n  - to confirm the runtime VBS state independently, run:\n      Get-CimInstance -Namespace root\\Microsoft\\Windows\\DeviceGuard -ClassName Win32_DeviceGuard | Select-Object VirtualizationBasedSecurityStatus, SecurityServicesRunning\n    (2 = running, 0 = off, 1 = configured-not-running; the registry read-back\n    above is NOT the authority - it is absent on some running and off machines).\n    Only a definitive \"VBS not running\" clears this gate;\n  - the documented off-switch is FIRMWARE: the UEFI option that publishes the\n    SDEV table (Enhanced Windows Biometric Security / Enhanced Sign-in\n    Security; on the Lenovo page it sits under Security > Virtualization).\n    Disabling it removes the SDEV+VBS restrictions; a Windows reinstall does\n    NOT - the table lives in firmware, so if the tier \"disappeared\" after a\n    reinstall, VBS is most likely no longer running.\n";

/// The platform gates that decide whether the pinned pmxdrv can load at all,
/// plus what installing it looks like from the outside. All values are
/// readable without the driver, so this runs before anything is deployed -
/// and `--dry-run` can print it on a machine where the real run would only
/// fail with a raw win32 code.
///
/// Gate semantics (issue #40 analysis, softened 2026-11-08 per field data):
/// - Secure Boot ON was expected to refuse THIS driver (the pinned pmxdrv.sys
///   is Intel/COMODO cross-signed, no Microsoft root, post-2015 leaf cert -
///   none of the DSE carve-outs), but field reports show the probe loading
///   and running on some SB-ON hosts, so the tool now says "may not load"
///   instead of a verdict and asks the user to simply try.
/// - The Microsoft vulnerable-driver blocklist does NOT list this hash (file
///   SHA256, authentihashes and imphash all absent from both the OS-delivered
///   and the downloadable policies, with in-list control hashes verified), so
///   blocklist/HVCI being ON refuses nothing until Microsoft adds the hash.
fn preflight() {
    let blocklist = hklm_dword(CI_CONFIG, "VulnerableDriverBlocklistEnable");
    let hvci = hklm_dword(HVCI_SCENARIO, "Enabled");
    let secure_boot = hklm_dword(SECUREBOOT_STATE, "UEFISecureBootEnabled");
    let vbs = vbs_status();
    let securelaunch = securelaunch_provisioned();
    let sdev = sdev_present();
    println!("{} vulnerable-driver blocklist = {}", tag("PLATFORM:"), gate_word_c(blocklist));
    println!("{} core isolation (HVCI)       = {}", tag("PLATFORM:"), gate_word_c(hvci));
    match hvci_runtime() {
        Some(true) => println!(
            "{} HVCI runtime (CodeIntegrity) = {} - code-integrity gates are up;\n     on its own this does NOT refuse the probe (field: #188/#204/#218 all ran\n     with HVCI on) - the hard ECAM gate is the Secure Launch tier below",
            tag("PLATFORM:"),
            red("RUNNING")
        ),
        Some(false) => println!("{} HVCI runtime (CodeIntegrity) = {}", tag("PLATFORM:"), green("clear")),
        None => println!("{} HVCI runtime (CodeIntegrity) = {}", tag("PLATFORM:"), yellow("unknown (query refused)")),
    }
    println!("{} Secure Boot                 = {}", tag("PLATFORM:"), gate_word_c(secure_boot));
    println!(
        "{} VBS status (kernel readback)  = {}",
        tag("PLATFORM:"),
        match vbs {
            Some(2) => red("RUNNING"),
            Some(1) => yellow("configured, not running"),
            Some(0) => green("off"),
            _ => yellow("unverified (registry value absent - WMI fallback decides when SDEV is present)"),
        }
    );
    println!(
        "{} Secure Launch (SystemGuard)   = {}",
        tag("PLATFORM:"),
        match securelaunch {
            Some(true) => red("PROVISIONED"),
            Some(false) => green("explicitly disabled"),
            None => green("not provisioned"),
        }
    );
    println!(
        "{} SDEV table (ACPI)             = {}",
        tag("PLATFORM:"),
        match sdev {
            Some(true) => red("PRESENT - the documented secure-PCI trigger half"),
            Some(false) => green("absent"),
            None => yellow("query failed"),
        }
    );
    // #418: only the registry-absent + SDEV-present combination queries WMI;
    // the result (including a failure/timeout) is cached process-wide so
    // ensure_driver()/ensure_pmx() never pay a second query. Every other
    // combination keeps the existing gate behavior and never starts PowerShell.
    let wmi_fallback = if vbs.is_none() && sdev == Some(true) {
        let result = wmi_vbs_status_cached();
        let status = match result {
            Some(0) => green("OFF (0) - VBS not running; gate cleared"),
            Some(1) => green("configured, not running (1) - no enforcement; gate cleared"),
            Some(2) => red("RUNNING (2) - gate stays armed"),
            Some(v) => yellow(&format!(
                "unexpected value {v} - fail-closed (gate stays armed)"
            )),
            None => yellow(
                "unverified (query failed, timed out, or unparseable) - fail-closed (gate stays armed)",
            ),
        };
        println!(
            "{} WMI VBS status (fallback)      = {}",
            tag("PLATFORM:"),
            status
        );
        Some(result)
    } else {
        None
    };
    let armed = secure_pci_armed_with(
        || vbs,
        || sdev,
        || securelaunch,
        wmi_vbs_status_cached,
    );
    if armed {
        if wmi_fallback.is_some() {
            println!(
                "{} {}",
                tag("PLATFORM:"),
                yellow("the \"secure PCI\" tier is armed (SDEV table PRESENT + registry VBS absent; the WMI fallback did not report VBS 0/1 - fail-closed).")
            );
        } else {
            println!(
                "{} {}",
                tag("PLATFORM:"),
                yellow("the \"secure PCI\" tier is armed (SDEV table + VBS RUNNING, per the docs).")
            );
        }
        println!("  In this tier a raw config-space read is NOT a denied map (win32 5): the");
        println!("  secure kernel blocks unsupported access (MCFG mapping named explicitly),");
        println!("  and the result is a whole-machine bugcheck 0x1EA");
        println!("  (SECURE_PCI_CONFIG_SPACE_ACCESS_VIOLATION, issue #244).");
        println!("  The probe refuses before deploying anything; --inventory and the EFI-side");
        println!("  read-only sampler are the driver-free paths. The documented off-switch is");
        println!("  firmware (Enhanced Windows Biometric Security / Enhanced Sign-in");
        println!("  Security) - a Windows reinstall does not remove the SDEV table.");
    } else if wmi_fallback.is_some() {
        println!(
            "{} {}",
            tag("PLATFORM:"),
            green("SDEV table PRESENT + registry VBS absent, but the WMI fallback reports VBS not running (0/1) - gate cleared.")
        );
        println!("  The WMI runtime field is authoritative for this fallback; a raw");
        println!("  config-space read is safe only while VBS remains off / not running.");
    }
    if secure_boot == Some(1) {
        println!(
            "{} {}",
            tag("PLATFORM:"),
            yellow("Secure Boot is ON - the pinned pmxdrv.sys may not load here.")
        );
        println!("  It is cross-signed (Intel/COMODO, no Microsoft root, signing cert issued");
        println!("  after the 2015-07-29 cutoff), which fits none of the DSE carve-outs - but");
        println!("  field reports show the probe running on some Secure Boot ON hosts, so this");
        println!("  is a caution, not a verdict: just try. If the load fails, the driver-free");
        println!("  path is the EFI read-only sampler.");
    }
    if blocklist == Some(1) || hvci == Some(1) {
        println!(
            "{} {}",
            tag("PLATFORM:"),
            yellow("blocklist/HVCI gate is ON, but that alone refuses nothing here.")
        );
        println!("  The pinned pmxdrv hash is NOT on the current Microsoft blocklist (checked");
        println!("  2026-11 against the OS-delivered and downloadable policies); it loads or");
        println!("  fails on the signature gate above, not on this one.");
    }
    println!("{} a signed kernel driver is installed for the duration of the probe; SCM logs", tag("NOTE:"));
    println!("      a driver install (event 7045) and managed/EDR machines may alert on it.");
    usb4_config();
}

/// Issue #54: the USB4/Thunderbolt connection manager resets the tunnel domain
/// when its device-router driver binds, which closes the FEAT gate; disabling
/// only `Usb4DeviceRouter` (the tunnel side) while leaving `Usb4HostRouter`
/// running suppresses that reset and was reported working on two hosts. This
/// block is read-only and exists so every report carries its own configuration
/// instead of the reporter having to describe it - `Start` 4/3 is the working
/// shape, and the two words are also the first thing to blame when a TB report
/// shows a cleared canary.
fn usb4_config() {
    const SVC: &str = "SYSTEM\\CurrentControlSet\\Services\\";
    let host = hklm_dword(&format!("{SVC}Usb4HostRouter"), "Start");
    let dev = hklm_dword(&format!("{SVC}Usb4DeviceRouter"), "Start");
    // a service that never existed (pure TB3 controller, non-Microsoft CM)
    if host.is_none() && dev.is_none() {
        println!("{} neither Usb4HostRouter nor Usb4DeviceRouter is installed here", tag("USB4:"));
        return;
    }
    let word = |v: Option<u32>| match v {
        Some(0) => yellow("0 (Boot)").to_string(),
        Some(1) => yellow("1 (System)").to_string(),
        Some(2) => yellow("2 (Automatic)").to_string(),
        Some(3) => yellow("3 (Manual)").to_string(),
        Some(4) => red("4 (Disabled)").to_string(),
        Some(n) => yellow(&format!("{n} (unknown)")),
        None => yellow("absent").to_string(),
    };
    println!("{} Usb4HostRouter Start = {}", tag("USB4:"), word(host));
    println!("{} Usb4DeviceRouter Start = {}", tag("USB4:"), word(dev));
    // instance IDs make the router silicon visible (ASMedia/Intel; #54 had both)
    if let Ok(ids) = enum_filtered("USB4") {
        if ids.is_empty() {
            println!("{} no USB4 devnodes enumerated", tag("USB4:"));
        }
        for id in ids.iter().take(6) {
            println!("{} node {}", tag("USB4:"), paint("36", id));
        }
    }
    match (host, dev) {
        (_, Some(4)) if host != Some(4) => println!(
            "{} {}",
            tag("USB4:"),
            green("device-router driver DISABLED - the takeover reset is suppressed; expect the unlock to survive the handoff")
        ),
        (Some(4), Some(4)) => println!(
            "{} {}",
            tag("USB4:"),
            yellow("both routers disabled - the takeover is suppressed, but the tunnel may not come up at all")
        ),
        (Some(4), _) => println!(
            "{} {}",
            tag("USB4:"),
            yellow("host router disabled only - the device router cannot bind; the tunnel may not come up")
        ),
        (_, Some(2) | Some(3) | Some(0) | Some(1)) => println!(
            "{} {}",
            tag("USB4:"),
            red("device-router driver ENABLED - the takeover will reset the tunnel at bind; a cleared canary is expected")
        ),
        _ => println!(
            "{} {}",
            tag("USB4:"),
            yellow("device-router Start unreadable - treat as unknown")
        ),
    }
}

// ---------------------------------------------------------------- inventory (v0.7.0)

/// The unelevated machine/GPU snapshot every mode prints first, and that
/// `--inventory` prints alone: the hardware block the issue templates ask
/// for, collected from the registry / raw SMBIOS / nvapi instead of the
/// reporter's memory. Nothing here needs the probe driver or elevation, and
/// nothing is written anywhere. No hostname, username or serials are read.
const OS_CURVER: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const SMBIOS_BIOS_KEY: &str = r"HARDWARE\DESCRIPTION\System\BIOS";
const CPU0_KEY: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
const ENUM_ROOT: &str = r"SYSTEM\CurrentControlSet\Enum";
const NV_ENUM_KEY: &str = r"SYSTEM\CurrentControlSet\Services\nvlddmkm\Enum";
const CLASS_ROOT: &str = r"SYSTEM\CurrentControlSet\Control\Class";

/// One named HKLM string value (reg_value_string takes the wide value name).
fn hklm_string(subkey: &str, value: &str) -> Option<String> {
    let v = wide(value);
    reg_value_string(HKEY_LOCAL_MACHINE, subkey, v.as_ptr())
}

/// Chassis class from the raw SMBIOS table (GetSystemFirmwareTable 'RSMB'):
/// walk the DMTF structures ({u8 type, u8 len, u16 handle} + formatted area +
/// double-NUL string set); System Enclosure (type 3) carries the chassis type
/// byte at struct offset 5. The registry has no chassis type, and the CIM
/// route would cost a spawn (the thing v0.6.1 removed).
fn chassis_class() -> Option<(&'static str, u8)> {
    const RSMB: u32 = 0x5253_4D42; // 'RSMB'
    let need = unsafe { win::GetSystemFirmwareTable(RSMB, 0, core::ptr::null_mut(), 0) };
    if need == 0 {
        return None;
    }
    let mut buf = vec![0u8; need as usize];
    let got = unsafe { win::GetSystemFirmwareTable(RSMB, 0, buf.as_mut_ptr(), need) };
    if got == 0 {
        return None;
    }
    // RAW_SMBIOS_DATA: u8 calling, u8 major, u8 minor, u8 dmi_rev, u32 len
    if buf.len() < 8 {
        return None;
    }
    let data_len = u32::from_le_bytes(buf[4..8].try_into().ok()?) as usize;
    if data_len == 0 || buf.len() < 8 + data_len {
        return None;
    }
    let data = &buf[8..8 + data_len];
    let mut off = 0usize;
    while off + 4 <= data.len() {
        let typ = data[off];
        let len = data[off + 1] as usize;
        if len < 4 || off + len > data.len() {
            break;
        }
        // Win32_SystemEnclosure.ChassisTypes encoding (portable set only)
        if typ == 3 && len >= 8 {
            let chassis = data[off + 5];
            let word = match chassis {
                8 | 9 | 10 | 11 | 14 | 30 | 31 | 32 => "laptop/portable",
                3 | 4 | 5 | 6 | 7 | 13 | 15 | 16 | 17 | 23 | 24 | 28 | 35 => "desktop/tower",
                _ => "other/unknown",
            };
            return Some((word, chassis));
        }
        // skip the formatted area, then the double-NUL string set
        let mut p = off + len;
        let mut nul = 0usize;
        while p < data.len() && nul < 2 {
            if data[p] == 0 {
                nul += 1;
            } else {
                nul = 0;
            }
            p += 1;
        }
        off = p;
    }
    None
}

/// WDDM DriverVersion "32.0.15.6094" -> the marketing number "560.94"
/// (part[2] drops its leading digit, part[3] splits 2+2; anchors: 15.3742 ->
/// 537.42, 16.2101 -> 621.01). None when the shape does not fit - callers
/// then print the raw version only.
fn marketing_driver_version(raw: &str) -> Option<String> {
    let p: Vec<&str> = raw.split('.').collect();
    if p.len() != 4 || p[2].len() != 2 || p[3].len() != 4 {
        return None;
    }
    let d2 = *p[2].as_bytes().get(1)? as char;
    let (maj, min) = p[3].split_at(2);
    if !d2.is_ascii_digit() || !maj.bytes().chain(min.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(format!("{d2}{maj}.{min}"))
}

/// Instance paths the NVIDIA driver is actually bound to THIS boot - the
/// numbered values of Services\nvlddmkm\Enum, the maker's authoritative
/// ghost-free source (make-usbroot.ps1 Get-BoundNvidiaInstancePaths): PnP
/// maintains this list for started devnodes only, so card-swap residue
/// disappears the boot after the card is pulled.
fn nvlddmkm_bound() -> Vec<String> {
    let mut out = Vec::new();
    if let Some(count) = hklm_dword(NV_ENUM_KEY, "Count") {
        for i in 0..count.min(16) {
            if let Some(p) = hklm_string(NV_ENUM_KEY, &i.to_string()) {
                out.push(p);
            }
        }
    }
    out
}

/// Per-adapter driver facts from the class key: DriverVersion/DriverDate and
/// the EnableGpuFirmware GSP switch. The class slot is resolved the way the
/// maker resolves it (Get-InstanceRegistryProps): when this instance is on
/// the driver's bound list, the live slot is Enum\<instance>\Driver - the
/// devnode CM_DRP_DRIVER walk can land on a card-swap ghost when two
/// devnodes share one location string, which read the wrong slot in the
/// field (LEGACY shown for a GSP-mode card). None = no bound driver.
struct CardDriver {
    version: String,
    date: Option<String>,
    gsp: Option<u32>,
    rtd3: Option<u32>,
}

/// Verdict wording shared by the --inventory line and the POWER-block line
/// (issue #266): the display-adapter DWORD EnableRuntimePowerManagement is
/// the Windows-side RTD3 policy - 0 keeps the driver from parking the card,
/// which is the unlock-retaining shape.
fn rtd3_verdict(v: Option<u32>) -> String {
    match v {
        Some(0) => format!(
            "{} - the driver will not park this card; the unlock-retaining shape (#254/#266)",
            green("0 (suppressed)")
        ),
        Some(n) => format!(
            "{} - the driver may initiate runtime D3; a cleared canary after the handoff is the expected rail-off signature",
            yellow(&n.to_string())
        ),
        None => format!(
            "{} - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1",
            yellow("absent (driver default: runtime D3 allowed)")
        ),
    }
}

/// The adapter's Control\Class driver key this boot (same resolution as
/// card_driver: the driver's bound list first, otherwise the devnode's own
/// Driver property). Used by the read-only driver facts and by the opt-in
/// CMP 40HX RMPcieLinkSpeed write.
fn driver_class_key(instance: &str, devinst: u32) -> Option<String> {
    let slot = if nvlddmkm_bound().iter().any(|b| b.eq_ignore_ascii_case(instance)) {
        hklm_string(&format!(r"{ENUM_ROOT}\{instance}"), "Driver")
    } else {
        cm_string(devinst, cm::CM_DRP_DRIVER)
            .or_else(|| hklm_string(&format!(r"{ENUM_ROOT}\{instance}"), "Driver"))
    }?;
    Some(format!(r"{CLASS_ROOT}\{slot}"))
}

fn card_driver(instance: &str, devinst: u32) -> Option<CardDriver> {
    let key = driver_class_key(instance, devinst)?;
    let version = hklm_string(&key, "DriverVersion")?;
    Some(CardDriver {
        version,
        date: hklm_string(&key, "DriverDate"),
        gsp: hklm_dword(&key, "EnableGpuFirmware"),
        rtd3: hklm_dword(&key, "EnableRuntimePowerManagement"),
    })
}

/// "PCI\VEN_10DE&DEV_1F07&SUBSYS_8671043..." -> "8671043" (Windows writes
/// subsystem device first, subsystem vendor second).
fn subsys_from(instance: &str) -> Option<String> {
    let up = instance.to_uppercase();
    let i = up.find("SUBSYS_")? + 7;
    let s = up.get(i..i + 8)?;
    if s.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(s.to_string())
    } else {
        None
    }
}

/// Transaction-family admission by PCI device id - the same ranges the
/// loader's admission table and tools/collect_compat.py carry. The inventory
/// verdict is a pre-answer, not the unlock verdict: the register-level FEAT
/// read still needs the elevated run.
fn family_verdict_by_devid(devid: u16) -> (&'static str, bool) {
    match devid {
        0x2600..=0x28FF => ("ad10x (Ada)", true),
        0x2400..=0x25FF => ("ga10x (Ampere GA103/104/106/107)", true),
        0x2200..=0x223F => ("ga102 (Ampere)", true),
        0x1E02..=0x1F80 => ("tu10x (Turing)", true),
        0x1F81..=0x1FFF | 0x2182..=0x21D1 => ("tu11x (Turing TU116/117)", true),
        // Recognized read-only family (H100/H200 GH100); no unlock route.
        0x2300..=0x23FF => ("hopper (GH100 H100/H200)", false),
        _ => ("outside the tu10x/ga10x/ad10x families", false),
    }
}

// ---- v0.7.1 inventory additions: RAM / disks / partitions / other PCI ----

/// nth (1-based) NUL-terminated string of a structure's string block
/// (starts right after the formatted area, ends at the double NUL).
fn smbios_string(data: &[u8], mut p: usize, idx: u8) -> String {
    if idx == 0 {
        return String::new();
    }
    let mut cur = 1u8;
    while p < data.len() && data[p] != 0 {
        let start = p;
        while p < data.len() && data[p] != 0 {
            p += 1;
        }
        let s = String::from_utf8_lossy(&data[start..p]).to_string();
        p += 1; // its NUL
        if cur == idx {
            return s;
        }
        cur += 1;
    }
    String::new()
}

/// Physical RAM total via GlobalMemoryStatusEx.
fn physical_total_mib() -> Option<u64> {    #[repr(C)]
    struct MsEx {
        length: u32,
        load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page: u64,
        avail_page: u64,
        total_virt: u64,
        avail_virt: u64,
        avail_ext: u64,
    }
    let mut ms = MsEx {
        length: core::mem::size_of::<MsEx>() as u32,
        load: 0,
        total_phys: 0,
        avail_phys: 0,
        total_page: 0,
        avail_page: 0,
        total_virt: 0,
        avail_virt: 0,
        avail_ext: 0,
    };
    let ok = unsafe { win::GlobalMemoryStatusEx((&mut ms as *mut MsEx).cast()) };
    if ok != 0 && ms.total_phys > 0 {
        Some(ms.total_phys >> 20)
    } else {
        None
    }
}

/// CPUID topology: "family X model Y stepping Z, N cores / M threads" - the
/// brand string alone is useless on ES/QS CPUs ("Genuine Intel(R) CPU 0000").
/// The logical count comes from the OS (all sockets), threads-per-core from
/// CPUID leaf 0x0B sub-leaf 0, cores = logical / tpc; F/M/S per the standard
/// display-family/model decode.
#[cfg(target_arch = "x86_64")]
fn cpu_topology() -> Option<String> {
    use core::arch::x86_64::__cpuid_count;
    let mut si = win::SystemInfo {
        arch: 0,
        reserved: 0,
        page_size: 0,
        min_addr: ptr::null_mut(),
        max_addr: ptr::null_mut(),
        active_mask: 0,
        num_processors: 0,
        processor_type: 0,
        alloc_granularity: 0,
        processor_level: 0,
        processor_revision: 0,
    };
    unsafe { win::GetNativeSystemInfo((&mut si as *mut win::SystemInfo).cast()) };
    // GetNativeSystemInfo.num_processors is scoped to the CALLING thread's
    // processor group (Win7+ splits >64-thread sockets into groups: a dual
    // E5-2699v3 is 36+36, and one group is not the machine). The inventory
    // line must be the whole box - GetActiveProcessorCount(ALL_PROCESSOR_
    // GROUPS) sums every group. Field-observed (Huananzhi X99-F8D, 2026-11-12):
    // the group-scoped count printed 8 threads on a 72-thread box.
    const ALL_PROCESSOR_GROUPS: u16 = 0xFFFF;
    let all: u32 = unsafe { win::GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
    let logical = if all > si.num_processors { all } else { si.num_processors };
    if logical == 0 {
        return None;
    }
    let tpc = __cpuid_count(0x0B, 0).ebx & 0xFFFF;
    let tpc = if tpc == 0 || tpc > logical { 1 } else { tpc };
    // Hybrid (Intel 12th-gen+) breaks the logical/tpc division: E-cores are
    // single-threaded, so 20 threads / tpc=2 printed "10 cores" on a 14-core
    // i7-13650HX (6P+8E, field-caught 2026-11-12). Count physical cores
    // directly from the OS instead - RelationProcessorCore entries cover P
    // and E alike, across all groups. Self-validating walk; the division
    // stays as the fallback and SSDIAG_WALK_DEBUG exposes which path ran.
    let cores = match count_cores_slpiex() {
        Some(n) => {
            debug_walk(&format!("slpiex walk cores={n}"));
            n
        }
        None => {
            let c = logical / tpc;
            debug_walk(&format!("walk failed, division fallback cores={c}"));
            c
        }
    };
    let leaf1 = __cpuid_count(1, 0);
    let family = (leaf1.eax >> 8) & 0xF;
    let ext_family = (leaf1.eax >> 20) & 0xFF;
    let ext_model = (leaf1.eax >> 16) & 0xF;
    let model_low = (leaf1.eax >> 4) & 0xF;
    let display_family = if family == 0xF {
        family + ext_family
    } else {
        family
    };
    let display_model = if family == 0xF || family == 0x6 {
        (ext_model << 4) | model_low
    } else {
        model_low
    };
    let stepping = leaf1.eax & 0xF;
    Some(format!(
        "family {display_family} model {display_model:#04x} stepping {stepping}, {cores} cores / {logical} threads"
    ))
}

/// Physical-core count from GetLogicalProcessorInformationEx (Relation-
/// ProcessorCore=0). Layout settled EMPIRICALLY (ctypes dump on Win11
/// 26200, 2026-11-13): every EX record carries its own byte length at
/// offset +4 - core records are 48 bytes and 8 of them tile the 384-byte
/// buffer of the 8C/16T bench exactly (Numa/Package=48, Cache=56, Group=80,
/// all self-consistent). Walk by that field; no struct guessing. A guessed
/// GroupCount-based walk (v0.7.8 first cut) overran on every machine and
/// silently fell back to the division - which is indistinguishable from
/// success on uniform-SMT boxes and wrong only on hybrid, i.e. the worst
/// possible failure mode; the SSDIAG_WALK_DEBUG env hook exists so the
/// taken path is always observable. Builds whose records lack the size
/// field fail the walk and fall back to the logical/tpc division.
#[cfg(target_arch = "x86_64")]
fn count_cores_slpiex() -> Option<u32> {
    unsafe {
        let mut len: u32 = 0;
        // pass 1: size query (fails with ERROR_INSUFFICIENT_BUFFER by design)
        if win::GetLogicalProcessorInformationEx(0, core::ptr::null_mut(), &mut len) != 0
            || len == 0
            || len > 1 << 20
        {
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        if win::GetLogicalProcessorInformationEx(0, buf.as_mut_ptr(), &mut len) == 0 {
            return None;
        }
        let len = len as usize;
        let mut off = 0usize;
        let mut cores = 0u32;
        while off + 8 <= len {
            let rel = u32::from_le_bytes(buf[off..off + 4].try_into().unwrap());
            let size = u32::from_le_bytes(buf[off + 4..off + 8].try_into().unwrap()) as usize;
            if size < 8 || off + size > len {
                return None;
            }
            if rel == 0 {
                cores += 1;
            }
            off += size;
        }
        if off == len && cores > 0 {
            Some(cores)
        } else {
            None
        }
    }
}

/// Opt-in observability for the core-count path (SSDIAG_WALK_DEBUG=1):
/// without it a walk failure is invisible whenever the division fallback
/// agrees on uniform-SMT machines - the exact trap the first 0.7.8 cut
/// fell into.
#[cfg(target_arch = "x86_64")]
fn debug_walk(msg: &str) {
    if std::env::var_os("SSDIAG_WALK_DEBUG").is_some() {
        eprintln!("WALK: {msg}");
    }
}

/// Decode the SMBIOS Type 17 Extended Size dword into MiB, three forms:
/// spec MiB (bit30 set), spec KiB (else, /1024), and the bare-MiB
/// convention the G614JV firmware uses (0x00008000 = 32GiB written as plain
/// 32768, no flag). Plausibility: real DIMMs are >=512 MiB, so junk like
/// the Z170 table's extended word of 1 decodes to None and callers keep
/// their legacy value.
fn ext_size_mib(ext: u32) -> Option<u32> {
    let v = ext & 0x3FFF_FFFF;
    if v == 0 {
        return None;
    }
    if ext & 0x4000_0000 != 0 {
        Some(v) // spec MiB form
    } else if v >= 512 {
        Some(v) // bare-MiB convention (ASUS DDR5 firmware)
    } else if v / 1024 >= 512 {
        Some(v / 1024) // spec KiB form
    } else {
        None // junk
    }
}

/// Slot capacity from the raw Size field (+ optional Extended Size), MiB.
/// The pure part of ram_summary's decode, kept standalone so the real
/// field bytes are unit-testable.
fn slot_size_mib(raw: u16, ext: Option<u32>) -> Option<u32> {
    match raw {
        0 => None, // slot empty
        0x7FFF => ext.and_then(ext_size_mib), // sentinel: value in the extended field
        0x8000..=0xFFFF => Some((raw & 0x7FFF) as u32), // already MiB
        _ => {
            // Field-observed AMI quirk (ASUS Z170, SMBIOS 3.0): 16 GiB DIMMs
            // written as 0x4000 - plain MiB WITHOUT the bit15 flag - so a
            // spec-literal KiB read yields "16 MiB". No module sold this
            // millennium is smaller than 128 MiB, so a KiB reading that
            // small is really MiB. When the extended slot decodes bigger,
            // the firmware under-reported the legacy field (a DDR5 gap
            // form) - take it.
            let kib = raw as u32;
            let legacy = if kib < 131_072 { kib } else { kib / 1024 };
            match ext.and_then(ext_size_mib) {
                Some(v) if v > legacy => Some(v),
                _ => Some(legacy),
            }
        }
    }
}

/// Populated SMBIOS Type 17 modules: slot locator, capacity, speed (the
/// configured speed when the firmware records one), manufacturer + part
/// number. Serials are deliberately NOT read. Offsets are the spec's
/// formatted area; string indexes point into the trailing string block.
fn ram_summary() -> (Option<u32>, Vec<String>) {
    let rsmb: u32 = 0x5253_4D42; // 'RSMB'
    let mut out = Vec::new();
    let need = unsafe { win::GetSystemFirmwareTable(rsmb, 0, core::ptr::null_mut(), 0) };
    if need == 0 {
        return (None, out);
    }
    let mut buf = vec![0u8; need as usize];
    if unsafe { win::GetSystemFirmwareTable(rsmb, 0, buf.as_mut_ptr(), need) } == 0 {
        return (None, out);
    }
    if buf.len() < 8 {
        return (None, out);
    }
    let data_len = u32::from_le_bytes(buf[4..8].try_into().unwrap_or([0; 4])) as usize;
    if data_len == 0 || buf.len() < 8 + data_len {
        return (None, out);
    }
    let data = &buf[8..8 + data_len];
    let mut slots = None;
    let mut off = 0usize;
    while off + 4 <= data.len() {
        let typ = data[off];
        let len = data[off + 1] as usize;
        if len < 4 || off + len > data.len() {
            break;
        }
        if typ == 16 && len >= 0x11 {
            // physical memory array: populated device count @0x0D
            slots = Some(u16::from_le_bytes(data[off + 0x0D..off + 0x0F].try_into().unwrap()) as u32);
        }
        if typ == 17 && len >= 0x17 {
            // AMI-shifted Type 17 layout, settled by raw byte dumps (Z170
            // 2026-11-12, G614JV 2026-11-13): spec puts Device Locator @0x0F
            // right after Form Factor @0x0E; this board family (ASUS Z170
            // AMI, Huananzhi X99, ASUS laptops - every table we have sampled)
            // pads 0x00 at 0x0F and shifts everything from the locator onward
            // by +1: Speed @0x15, Manufacturer @0x17, Part @0x1A, Extended
            // Size @0x1C, Configured Speed @0x20. Detect via the pad byte and
            // address both layouts - the shift applies to the extended-size
            // read too, which is what the G614JV "128 MiB" (2x32G DDR5)
            // tracing finally hinged on: its Size field is the 0x7FFF
            // sentinel, the real value sits in the shifted extended slot as
            // bare 0x8000 = 32768 MiB (32GiB, no bit30 flag), and the old
            // unshifted sentinel read at 0x1D stitched 0xC0000080 out of it
            // - whose bit30 happens to decode as the MiB form of exactly 128.
            let shift: usize = (data[off + 0x0F] == 0) as usize;
            let ext_at = 0x1B + shift;
            let ext_raw = if len >= ext_at + 4 {
                Some(u32::from_le_bytes(
                    data[off + ext_at..off + ext_at + 4].try_into().unwrap(),
                ))
            } else {
                None
            };
            let raw = u16::from_le_bytes(data[off + 0x0C..off + 0x0E].try_into().unwrap());
            let mib: Option<u32> = slot_size_mib(raw, ext_raw);
            if let Some(mib) = mib {
                let sp =
                    u16::from_le_bytes(data[off + 0x14 + shift..off + 0x16 + shift].try_into().unwrap());
                // Trust the configured value only when it is physically
                // plausible; everything real is >= 200 MT/s.
                let cs = if len >= 0x21 + shift {
                    u16::from_le_bytes(data[off + 0x1F + shift..off + 0x21 + shift].try_into().unwrap())
                } else {
                    0
                };
                let mt = if cs >= 200 { cs } else { sp };
                let locator = smbios_string(data, off + len, data[off + 0x0F + shift]);
                let man = smbios_string(data, off + len, data[off + 0x16 + shift]);
                let part = smbios_string(data, off + len, data[off + 0x19 + shift]);
                let mut line = format!(
                    "RAM SLOT: {} {} MiB",
                    if locator.is_empty() { "?" } else { &locator },
                    mib
                );
                if mt != 0 {
                    line.push_str(&format!(" @ {mt} MT/s"));
                }
                let tag = format!("{man} {part}").trim().to_string();
                if !tag.is_empty() {
                    line.push_str(&format!(" ({tag})"));
                }
                out.push(line);
            }
        }
        // skip the formatted area, then the double-NUL string set
        let mut p = off + len;
        let mut nul = 0usize;
        while p < data.len() && nul < 2 {
            if data[p] == 0 {
                nul += 1;
            } else {
                nul = 0;
            }
            p += 1;
        }
        off = p;
    }
    (slots, out)
}

const GUID_DEVINTERFACE_DISK: [u8; 16] = [
    0x07, 0x63, 0xf5, 0x53, 0xbf, 0xb6, 0xd0, 0x11, 0x94, 0xf2, 0x00, 0xa0, 0xc9, 0x1e, 0xfb, 0x8b,
];
const DISK_CLASS: &str = "{4d36e967-e325-11ce-bfc1-08002be10318}";
const IOCTL_DISK_GET_DRIVE_GEOMETRY: u32 = 0x0007_0000;
// CTL_CODE(IOCTL_DISK_BASE=0x07, 0x0014, METHOD_BUFFERED=0, FILE_ANY_ACCESS=0)
const IOCTL_DISK_GET_DRIVE_LAYOUT_EX: u32 = 0x0007_0050;
// CTL_CODE(0x2d, 0x420, METHOD_BUFFERED, FILE_ANY_ACCESS) - the misremembered
// 0x2d0048 is an unassigned function and fails with win32 1
const IOCTL_STORAGE_GET_DEVICE_NUMBER: u32 = 0x002D_1080;
const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
// DRIVE_LAYOUT_INFORMATION_EX on x64 (winnt.h GUID + ntdddisk.h with
// IsServicePartition): style@0, count@4, union@8 (GPT DiskId bytes
// 8..24 / MBR Signature u32 @8), PartitionEntry[] @48, 144 bytes each.
// PARTITION_INFORMATION_EX: style@0, start@8, length@16, number@24,
// union@32 (GPT PartitionType@32, PartitionId@48; MBR type@32).
const DRIVE_LAYOUT_HEADER_SIZE: usize = 48;
const PARTITION_INFORMATION_EX_SIZE: usize = 144;
const PARTITION_STYLE_MBR: u32 = 0;
const PARTITION_STYLE_GPT: u32 = 1;

/// PnP devnodes of one setup class (CM_GETIDLIST_FILTER_CLASS).
fn enum_class(class: &str) -> Vec<String> {
    unsafe {
        let filter = wide(class);
        let mut len = 0u32;
        let cr = cm::CM_Get_Device_ID_List_SizeW(&mut len, filter.as_ptr(), cm::CM_GETIDLIST_FILTER_CLASS);
        if cr != cm::CR_SUCCESS || len == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u16; len as usize];
        let cr = cm::CM_Get_Device_ID_ListW(filter.as_ptr(), buf.as_mut_ptr(), len, cm::CM_GETIDLIST_FILTER_CLASS);
        if cr != cm::CR_SUCCESS {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut rest: &[u16] = &buf;
        while let Some(nul) = rest.iter().position(|&c| c == 0) {
            let id_w = &rest[..nul];
            rest = &rest[nul + 1..];
            if id_w.is_empty() {
                break;
            }
            out.push(String::from_utf16_lossy(id_w));
        }
        out
    }
}

/// \\?\scsi#... interface paths of one devnode's disk interface.
fn disk_interface_paths(instance: &str) -> Vec<String> {
    let verbose = std::env::var_os("SSDIAG_VERBOSE_DISCOVERY").is_some();
    let mut id = wide(instance);
    id.push(0);
    let mut buf = [0u16; 2048];
    let cr = unsafe {
        cm::CM_Get_Device_Interface_ListW(
            GUID_DEVINTERFACE_DISK.as_ptr(),
            id.as_ptr(),
            buf.as_mut_ptr(),
            buf.len() as u32,
            0, // CM_GET_DEVICE_INTERFACE_LIST_PRESENT
        )
    };
    if cr != cm::CR_SUCCESS {
        if verbose {
            eprintln!("[discover] disk interface list CR_{cr:04x} for {instance}");
        }
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut rest: &[u16] = &buf;
    while let Some(nul) = rest.iter().position(|&c| c == 0) {
        let p = &rest[..nul];
        rest = &rest[nul + 1..];
        if p.is_empty() {
            break;
        }
        out.push(String::from_utf16_lossy(p));
    }
    if verbose {
        let first = out.first().map(|s| s.chars().take(48).collect::<String>()).unwrap_or_default();
        eprintln!("[discover] disk interface list for {instance}: {cr:04x} paths={} first={first:?}", out.len());
    }
    out
}

/// Open a device with zero access (works unelevated) and run one ioctl.
fn dev_ioctl(path: &str, ioctl: u32, out: &mut [u8]) -> bool {
    let verbose = std::env::var_os("SSDIAG_VERBOSE_DISCOVERY").is_some();
    let w = wide(path);
    let h = unsafe {
        win::CreateFileW(w.as_ptr(), 0, 3, ptr::null(), OPEN_EXISTING, 0, ptr::null())
    };
    if h as isize == -1 {
        if verbose {
            eprintln!("[discover] ioctl open failed ({path}): win32 {}", last_err());
        }
        return false;
    }
    let mut returned = 0u32;
    let ok = unsafe {
        win::DeviceIoControl(h, ioctl, ptr::null(), 0, out.as_mut_ptr().cast(), out.len() as u32, &mut returned, ptr::null())
    };
    if ok == 0 && verbose {
        eprintln!("[discover] ioctl {ioctl:#x} on {path}: win32 {}", last_err());
    }
    unsafe { win::CloseHandle(h) };
    ok != 0
}

/// Render a 16-byte Windows/UEFI GUID (Data1/Data2/Data3 little-endian,
/// Data4 byte-exact) in lowercase canonical form, matching the loader's
/// volume tags and tx.ini `chain_target_disk`. An all-zero GUID is absent.
fn guid_text(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 16 || bytes[..16].iter().all(|&b| b == 0) {
        return None;
    }
    let d1 = u32::from_le_bytes(bytes[0..4].try_into().ok()?);
    let d2 = u16::from_le_bytes(bytes[4..6].try_into().ok()?);
    let d3 = u16::from_le_bytes(bytes[6..8].try_into().ok()?);
    Some(format!(
        "{d1:08x}-{d2:04x}-{d3:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    ))
}

#[derive(Clone)]
struct DiskLayoutPart {
    start: i64,
    len: i64,
    number: u32,
    guid: Option<String>,
}

#[derive(Clone, Default)]
struct DiskLayout {
    style: Option<u32>,
    disk_guid: Option<String>,
    mbr_sig: Option<u32>,
    parts: Vec<DiskLayoutPart>,
}

/// Parse DRIVE_LAYOUT_INFORMATION_EX (x64). Header: style@0, count@4,
/// GPT DiskId bytes @8..24 / MBR Signature u32 @8; entries start @48,
/// 144 bytes each: style@0, start@8, len@16, number@24, GPT PartitionId
/// bytes @48..64.
fn parse_drive_layout(buf: &[u8]) -> Option<DiskLayout> {
    if buf.len() < DRIVE_LAYOUT_HEADER_SIZE {
        return None;
    }
    let style = u32::from_le_bytes(buf[0..4].try_into().ok()?);
    let count = u32::from_le_bytes(buf[4..8].try_into().ok()?) as usize;
    let mut layout = DiskLayout {
        style: Some(style),
        ..Default::default()
    };
    match style {
        PARTITION_STYLE_GPT => layout.disk_guid = guid_text(&buf[8..24]),
        PARTITION_STYLE_MBR => {
            layout.mbr_sig = Some(u32::from_le_bytes(buf[8..12].try_into().ok()?));
        }
        _ => {}
    }
    let avail = (buf.len() - DRIVE_LAYOUT_HEADER_SIZE) / PARTITION_INFORMATION_EX_SIZE;
    for i in 0..count.min(avail) {
        let base = DRIVE_LAYOUT_HEADER_SIZE + i * PARTITION_INFORMATION_EX_SIZE;
        let pstyle = u32::from_le_bytes(buf[base..base + 4].try_into().ok()?);
        let start = i64::from_le_bytes(buf[base + 8..base + 16].try_into().ok()?);
        let len = i64::from_le_bytes(buf[base + 16..base + 24].try_into().ok()?);
        let number = u32::from_le_bytes(buf[base + 24..base + 28].try_into().ok()?);
        let guid = if pstyle == PARTITION_STYLE_GPT {
            guid_text(&buf[base + 48..base + 64])
        } else {
            None
        };
        layout.parts.push(DiskLayoutPart {
            start,
            len,
            number,
            guid,
        });
    }
    Some(layout)
}

/// Unelevated zero-access read of a disk's GPT/MBR layout (disk GUID +
/// per-partition GUID/number). Returns None on refusal so the report keeps
/// working without identities.
fn read_drive_layout(path: &str) -> Option<DiskLayout> {
    let verbose = std::env::var_os("SSDIAG_VERBOSE_DISCOVERY").is_some();
    let w = wide(path);
    let h = unsafe { win::CreateFileW(w.as_ptr(), 0, 3, ptr::null(), OPEN_EXISTING, 0, ptr::null()) };
    if h as isize == -1 {
        if verbose {
            eprintln!("[discover] layout open failed ({path}): win32 {}", last_err());
        }
        return None;
    }
    // GPT allows 128 entries on a normal disk; grow on ERROR_INSUFFICIENT_BUFFER
    // for unusual layouts (dynamic disks / larger entry tables).
    let mut size = DRIVE_LAYOUT_HEADER_SIZE + 128 * PARTITION_INFORMATION_EX_SIZE;
    for _ in 0..6 {
        let mut buf = vec![0u8; size];
        let mut returned = 0u32;
        let ok = unsafe {
            win::DeviceIoControl(
                h,
                IOCTL_DISK_GET_DRIVE_LAYOUT_EX,
                ptr::null(),
                0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut returned,
                ptr::null(),
            )
        };
        if ok != 0 {
            unsafe { win::CloseHandle(h) };
            if verbose {
                eprintln!("[discover] layout {path}: returned={returned} bytes");
            }
            return parse_drive_layout(&buf);
        }
        let err = last_err();
        if err == ERROR_INSUFFICIENT_BUFFER && size < 4 * 1024 * 1024 {
            size *= 2;
            continue;
        }
        if verbose {
            eprintln!(
                "[discover] layout ioctl {IOCTL_DISK_GET_DRIVE_LAYOUT_EX:#x} on {path}: win32 {err}"
            );
        }
        unsafe { win::CloseHandle(h) };
        return None;
    }
    unsafe { win::CloseHandle(h) };
    None
}

fn fmt_size(bytes: u64) -> String {
    let mib = bytes >> 20;
    if mib >= 1024 {
        let gib_x10 = (mib * 10 / 1024) as u64;
        format!("{}.{} GiB", gib_x10 / 10, gib_x10 % 10)
    } else {
        format!("{mib} MiB")
    }
}

/// Disks with model + size, volumes mapped onto them via disk extents
/// (partition offset/size), filesystem/label/free. All queries work
/// unelevated (zero-access opens + buffered ioctls); no serials read.
fn disk_report() -> Vec<String> {
    let mut disks: Vec<(u32, String, u64, Option<DiskLayout>)> = Vec::new(); // (number, name, bytes, layout)
    for id in enum_class(DISK_CLASS) {
        let mut idw = wide(&id);
        idw.push(0);
        let mut devinst = 0u32;
        if unsafe { cm::CM_Locate_DevNodeW(&mut devinst, idw.as_mut_ptr(), 0) } != cm::CR_SUCCESS {
            continue; // phantom (card-swap style residue)
        }
        let name = hklm_string(&format!(r"{ENUM_ROOT}\{id}"), "FriendlyName") // the model line
            .or_else(|| cm_string(devinst, 0x0B)) // CM_DRP_FRIENDLYNAME
            .or_else(|| cm_string(devinst, cm::CM_DRP_DEVICEDESC))
            .unwrap_or_else(|| id.clone());
        let number = disk_interface_paths(&id).iter().find_map(|p| {
            let mut out = [0u8; 12];
            if dev_ioctl(p, IOCTL_STORAGE_GET_DEVICE_NUMBER, &mut out) {
                let n = u32::from_le_bytes(out[4..8].try_into().unwrap());
                if n != 0xFFFF_FFFF {
                    return Some(n);
                }
            }
            None
        });
        let Some(number) = number else {
            if std::env::var_os("SSDIAG_VERBOSE_DISCOVERY").is_some() {
                eprintln!("[discover] disk {id}: no storage device number resolved");
            }
            continue;
        };
        let mut geo = [0u8; 24];
        let bytes = if dev_ioctl(&format!(r"\\.\PhysicalDrive{number}"), IOCTL_DISK_GET_DRIVE_GEOMETRY, &mut geo) {
            // DISK_GEOMETRY: {LI cylinders @0, MEDIA_TYPE @8, tpc @12,
            // spt @16, bps @20} - the DWORDs sit one slot later than a
            // naive layout guess (field-verified: [8..12] reads the
            // MediaType, FixedMedia=12)
            let cyl = u64::from_le_bytes(geo[0..8].try_into().unwrap());
            let tpc = u32::from_le_bytes(geo[12..16].try_into().unwrap()) as u64;
            let spt = u32::from_le_bytes(geo[16..20].try_into().unwrap()) as u64;
            let bps = u32::from_le_bytes(geo[20..24].try_into().unwrap()) as u64;
            if std::env::var_os("SSDIAG_VERBOSE_DISCOVERY").is_some() {
                eprintln!("[discover] disk {id} -> #{number} cyl={cyl} tpc={tpc} spt={spt} bps={bps}");
            }
            cyl * tpc * spt * bps
        } else {
            if std::env::var_os("SSDIAG_VERBOSE_DISCOVERY").is_some() {
                eprintln!("[discover] disk {id} -> #{number}: geometry refused");
            }
            0
        };
        let layout = read_drive_layout(&format!(r"\\.\PhysicalDrive{number}"));
        disks.push((number, name, bytes, layout));
    }
    disks.sort_by_key(|(n, _, _, _)| *n);

    // volumes: extents give (disk, offset, length); letters/fs/free from the
    // volume APIs - every step unelevated
    let mut vols: Vec<(u32, i64, u64, String, String, String, Option<(u64, u64)>)> = Vec::new();
    let mut buf = [0u16; 512];
    let h = unsafe { win::FindFirstVolumeW(buf.as_mut_ptr(), buf.len() as u32) };
    if h as isize != -1 {
        let handle = h;
        loop {
            let nul = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let vol = String::from_utf16_lossy(&buf[..nul]); // \\?\Volume{guid}\
            if !vol.is_empty() {
                let root_w = wide(&vol); // with trailing backslash: volume APIs
                let mut letters = [0u16; 512];
                let letters = if unsafe {
                    win::GetVolumePathNamesForVolumeNameW(root_w.as_ptr(), letters.as_mut_ptr(), letters.len() as u32, ptr::null_mut())
                } != 0 {
                    let n = letters.iter().position(|&c| c == 0).unwrap_or(0);
                    String::from_utf16_lossy(&letters[..n])
                        .split('\0')
                        .filter(|s| !s.is_empty())
                        .map(|s| s.trim_end_matches('\\').to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                } else {
                    String::new()
                };
                let mut fs = [0u16; 64];
                let mut label = [0u16; 128];
                let (fs_s, label_s) = if unsafe {
                    win::GetVolumeInformationW(root_w.as_ptr(), label.as_mut_ptr(), label.len() as u32, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), fs.as_mut_ptr(), fs.len() as u32)
                } != 0 {
                    let f = {
                        let n = fs.iter().position(|&c| c == 0).unwrap_or(0);
                        String::from_utf16_lossy(&fs[..n])
                    };
                    let l = {
                        let n = label.iter().position(|&c| c == 0).unwrap_or(0);
                        String::from_utf16_lossy(&label[..n])
                    };
                    (f, l)
                } else {
                    (String::new(), String::new())
                };
                let mut free = 0u64;
                let mut total = 0u64;
                let mut tfree = 0u64;
                let sizes = if unsafe {
                    win::GetDiskFreeSpaceExW(root_w.as_ptr(), &mut free, &mut total, &mut tfree)
                } != 0 {
                    Some((free, total))
                } else {
                    None
                };
                // extents via the volume device (no trailing backslash)
                let dev_w = wide(vol.trim_end_matches('\\'));
                let vh = unsafe { win::CreateFileW(dev_w.as_ptr(), 0, 3, ptr::null(), OPEN_EXISTING, 0, ptr::null()) };
                if vh as isize == -1 {
                    if std::env::var_os("SSDIAG_VERBOSE_DISCOVERY").is_some() {
                        eprintln!("[discover] volume open failed ({vol}): win32 {}", last_err());
                    }
                }
                if vh as isize != -1 {
                    let mut out = [0u8; 1024];
                    let mut returned = 0u32;
                    let ok = unsafe {
                        win::DeviceIoControl(vh, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, ptr::null(), 0, out.as_mut_ptr().cast(), out.len() as u32, &mut returned, ptr::null())
                    };
                    unsafe { win::CloseHandle(vh) };
                    if ok != 0 && out.len() >= 8 {
                        // VOLUME_DISK_EXTENTS: ULONG count, then DISK_EXTENTS -
                        // which carry LARGE_INTEGERs, so extent[0] sits at
                        // offset 8 (4-byte count + 4-byte alignment pad), 24
                        // bytes each: {disk u32, offset i64, length i64}
                        let n = u32::from_le_bytes(out[0..4].try_into().unwrap()) as usize;
                        let n = n.min((out.len() - 8) / 24);
                        for e in 0..n {
                            let base = 8 + e * 24;
                            let dnum = u32::from_le_bytes(out[base..base + 4].try_into().unwrap());
                            let soff = i64::from_le_bytes(out[base + 8..base + 16].try_into().unwrap());
                            let slen = i64::from_le_bytes(out[base + 16..base + 24].try_into().unwrap());
                            if slen > 0 {
                                vols.push((dnum, soff, slen as u64, letters.clone(), fs_s.clone(), label_s.clone(), sizes));
                                break; // first extent = partition start
                            }
                        }
                    }
                }
            }
            if unsafe { win::FindNextVolumeW(handle, buf.as_mut_ptr(), buf.len() as u32) } == 0 {
                break;
            }
        }
        unsafe { win::FindVolumeClose(handle) };
    }

    let mut out = Vec::new();
    for (n, name, bytes, layout) in &disks {
        let mut line = format!(
            "DISK: #{n} {name} - {}",
            if *bytes > 0 {
                yellow(&fmt_size(*bytes))
            } else {
                yellow("size unknown")
            }
        );
        if let Some(l) = layout {
            match l.style {
                Some(PARTITION_STYLE_GPT) => {
                    if let Some(g) = &l.disk_guid {
                        line.push_str(&format!("  GUID={g}"));
                    }
                }
                Some(PARTITION_STYLE_MBR) => {
                    if let Some(sig) = l.mbr_sig {
                        line.push_str(&format!("  MBR-SIG={sig:08x}"));
                    }
                }
                _ => {}
            }
        }
        out.push(line);
    }
    vols.sort_by_key(|(d, o, _, _, _, _, _)| (*d, *o));
    for (d, soff, slen, letters, fs, label, sizes) in &vols {
        let letter = if letters.is_empty() { "(no letter)" } else { &letters };
        let fs_s = if fs.is_empty() { "?" } else { fs };
        let mut line = format!(
            "PART: disk {d} @ {} size {} {letter} {fs_s}",
            yellow(&fmt_size(*soff as u64)),
            yellow(&fmt_size(*slen))
        );
        if !label.is_empty() {
            line.push_str(&format!(" \"{label}\""));
        }
        if let Some((free, total)) = sizes {
            line.push_str(&format!(
                " free {} / {}",
                yellow(&fmt_size(*free)),
                yellow(&fmt_size(*total))
            ));
        }
        let layout = disks
            .iter()
            .find(|(n, _, _, _)| n == d)
            .and_then(|(_, _, _, l)| l.as_ref());
        let part = layout.and_then(|l| {
            l.parts
                .iter()
                .find(|p| p.start == *soff && p.len as u64 == *slen)
                .or_else(|| l.parts.iter().find(|p| p.start == *soff))
        });
        if let Some(p) = part {
            line.push_str(&format!("  part{}", p.number));
            if let Some(g) = &p.guid {
                line.push_str(&format!(" GUID={g}"));
            }
        }
        out.push(line);
    }
    out
}

/// Every PCI function on the bus (desc + ven:dev), sorted; capped so a
/// dense bus does not flood the report. Includes the NVIDIA companions
/// (audio/USB-C functions) already excluded from the GPU rows.
fn pci_lines() -> Vec<String> {
    let mut rows = Vec::new();
    if let Ok(ids) = enum_filtered("PCI") {
        for id in &ids {
            let mut idw = wide(id);
            idw.push(0);
            let mut devinst = 0u32;
            if unsafe { cm::CM_Locate_DevNodeW(&mut devinst, idw.as_mut_ptr(), 0) } != cm::CR_SUCCESS {
                continue;
            }
            let desc = cm_string(devinst, cm::CM_DRP_DEVICEDESC).unwrap_or_else(|| id.clone());
            let up = id.to_uppercase();
            let part = |tag: &str| -> String {
                up.find(tag)
                    .and_then(|i| up.get(i + 4..i + 8))
                    .filter(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
                    .map(|s| s.to_lowercase())
                    .unwrap_or_else(|| "????".into())
            };
            rows.push(format!("{} ({}:{})", desc, part("VEN_"), part("DEV_")));
        }
    }
    rows.sort();
    rows.dedup();
    let cap = 48;
    let mut out: Vec<String> = rows.iter().take(cap).map(|r| format!("PCI DEV: {r}")).collect();
    if rows.len() > cap {
        out.push(format!("PCI DEV: ... +{} more", rows.len() - cap));
    }
    out
}

/// Facts the advisories need once the header is printed.
struct InventorySummary {
    secure_boot: Option<u32>,
    chassis_laptop: bool,
}

/// Print the inventory block (stable `KEY:` line prefixes - the block is
/// what tools/collect_compat.py ingests) and return the advisory inputs.
fn inventory_header(gpus: &[Gpu], skipped: &[String]) -> InventorySummary {
    println!(
        "{}",
        tag(&format!(
            "===== ssdiag inventory v{} (read-only; no admin, no driver) =====",
            env!("CARGO_PKG_VERSION")
        ))
    );
    // ProductName stays "Windows 10 ..." on many Win11 installs, so the major
    // is derived from the build number (>= 22000 = 11) and shown with
    // DisplayVersion + build.UBR.
    let build = hklm_string(OS_CURVER, "CurrentBuildNumber");
    let disp = hklm_string(OS_CURVER, "DisplayVersion")
        .or_else(|| hklm_string(OS_CURVER, "ReleaseId"));
    let ubr = hklm_dword(OS_CURVER, "UBR");
    let os_line = match &build {
        Some(b) => {
            let major: u32 = b.parse().unwrap_or(0);
            let win = if major >= 22000 {
                "Windows 11"
            } else if major > 0 {
                "Windows 10"
            } else {
                "Windows"
            };
            let dv = disp.as_deref().map(|v| format!(" {v}")).unwrap_or_default();
            match ubr {
                Some(u) => format!("{win}{dv} build {b}.{u}"),
                None => format!("{win}{dv} build {b}"),
            }
        }
        None => "unknown".into(),
    };
    println!("{}", inv_line(&format!("OS:      {os_line}")));
    let cpu = hklm_string(CPU0_KEY, "ProcessorNameString").unwrap_or_else(|| "unknown".into());
    match cpu_topology() {
        Some(t) => {
            let t_c = match t.split_once(", ") {
                Some((ids, counts)) => format!("{ids}, {}", yellow(counts)),
                None => yellow(&t),
            };
            println!("{}", inv_line(&format!("CPU:     {cpu} ({t_c})")));
        }
        None => println!("{}", inv_line(&format!("CPU:     {cpu}"))),
    }
    let sys_man = hklm_string(SMBIOS_BIOS_KEY, "SystemManufacturer").unwrap_or_default();
    let sys_prod = hklm_string(SMBIOS_BIOS_KEY, "SystemProductName").unwrap_or_default();
    let bb_man = hklm_string(SMBIOS_BIOS_KEY, "BaseBoardManufacturer").unwrap_or_default();
    let bb_prod = hklm_string(SMBIOS_BIOS_KEY, "BaseBoardProduct").unwrap_or_default();
    let board = if !sys_prod.is_empty() {
        format!("{sys_man} {sys_prod} (board: {bb_man} {bb_prod})")
    } else if !bb_prod.is_empty() {
        format!("{bb_man} {bb_prod}")
    } else {
        "unknown".to_string()
    };
    println!("{}", inv_line(&format!("BOARD:   {}", board.trim())));
    let bios_v = hklm_string(SMBIOS_BIOS_KEY, "BIOSVersion").unwrap_or_else(|| "unknown".into());
    match hklm_string(SMBIOS_BIOS_KEY, "BIOSReleaseDate") {
        Some(d) => println!("{}", inv_line(&format!("BIOS:    {bios_v} ({d})"))),
        None => println!("{}", inv_line(&format!("BIOS:    {bios_v}"))),
    }
    let (chassis, ctype) = chassis_class().unwrap_or(("unknown", 0));
    println!("{}", inv_line(&format!("CHASSIS: {chassis} (SMBIOS chassis type {ctype})")));

    // v0.7.1: memory, disks/partitions, other PCI devices
    let total = physical_total_mib();
    let (slots, slot_lines) = ram_summary();
    let slots_s = slots
        .map(|s| format!(", {} SMBIOS slots", yellow(&s.to_string())))
        .unwrap_or_default();
    match total {
        Some(mib) => println!(
            "{}",
            inv_line(&format!(
                "RAM: {} physical{slots_s}",
                yellow(&format!("{mib} MiB"))
            ))
        ),
        None => println!(
            "{}",
            inv_line(&format!(
                "RAM: {} (GlobalMemoryStatusEx refused){slots_s}",
                yellow("unknown")
            ))
        ),
    }
    for l in &slot_lines {
        println!("{}", inv_line(&ram_slot_c(l)));
    }
    if slot_lines.is_empty() {
        println!(
            "{}",
            inv_line(&format!(
                "RAM SLOT: {}",
                yellow("none decoded (SMBIOS Type 17 absent or unreadable)")
            ))
        );
    }
    // Under-report honesty note (DDR5 gap): when every populated slot's
    // decoded capacity totals far below the OS-visible physical total, the
    // firmware's Type 17 numbers cannot be trusted for capacity (field case:
    // 2x32G DDR5 SODIMMs reported as "128 MiB" each, G614JV 2026-11-12).
    // Say so instead of letting the bad numbers stand unmarked.
    if let Some(mib) = total {
        let slot_total: u32 = slot_lines
            .iter()
            .filter_map(|l| l.split_whitespace().nth(3).and_then(|w| w.parse::<u32>().ok()))
            .sum();
        if slot_total > 0 && slot_total as u64 * 4 < mib as u64 {
            println!(
                "{} {}",
                tag("RAM NOTE:"),
                yellow(&format!(
                    "SMBIOS slots total {slot_total} MiB but OS reports {mib} MiB - \
                     firmware under-reports slot capacity; trust the OS total"
                ))
            );
        }
    }
    for l in disk_report() {
        println!("{}", inv_line(&l));
    }
    for l in pci_lines() {
        println!("{}", inv_line(&l));
    }

    // nvapi VBIOS strings keyed by PCI bus number (handles are opaque)
    let nvapi_cards = nvapi_wake::vbios_by_bus().ok();

    // No NVIDIA card is not a reason to withhold the system block: the issue
    // templates also ask for hardware from machines where the card is absent
    // or disabled (GPU removed for RMA, hybrid/headless box, VM).
    if gpus.is_empty() {
        println!(
            "{}",
            inv_line(&format!(
                "GPU:     {} - no NVIDIA display adapter with a memory range ({} skipped VEN_10DE devnode(s))",
                yellow("none"),
                skipped.len()
            ))
        );
        for line in skipped {
            println!("{}", inv_line(&format!("GPU SKIPPED: {line}")));
        }
    }

    for (i, g) in gpus.iter().enumerate() {
        let n = i + 1;
        let desc = cm_string(g.devinst, cm::CM_DRP_DEVICEDESC).unwrap_or_else(|| "unknown".into());
        println!("{}", inv_line(&format!("GPU {n}: {desc}")));
        let devid = dev_id_from(&g.id);
        let mut pci_line = match devid {
            Some(d) => format!("10de:{d:04x}"),
            None => "10de:????".to_string(),
        };
        if let Some(s) = subsys_from(&g.id) {
            pci_line.push_str(&format!(" SUBSYS {s}"));
        }
        if let Some((b, d, f)) = g.bdf {
            pci_line.push_str(&format!(" BDF {b:02x}:{d:02x}.{f}"));
        }
        println!("{}", inv_line(&format!("GPU {n} PCI: {pci_line}")));
        if let Some(d) = devid {
            let (fam, in_scope) = family_verdict_by_devid(d);
            let verdict = if in_scope {
                green("IN-SCOPE (unlock transaction family)")
            } else {
                red("OUT-OF-SCOPE")
            };
            println!("{}", inv_line(&format!("GPU {n} family: {fam} - {verdict}")));
        }
        // VBIOS via nvapi bus match; unavailable without the NVIDIA driver
        let vbios = g
            .bdf
            .and_then(|(b, _, _)| {
                nvapi_cards
                    .as_ref()?
                    .iter()
                    .find(|c| c.bus == b)
                    .map(|c| c.vbios.clone())
            });
        match vbios {
            Some(v) => println!("{}", inv_line(&format!("GPU {n} VBIOS: {v} (nvapi)"))),
            None => println!(
                "{}",
                inv_line(&format!(
                    "GPU {n} VBIOS: {} (nvapi unavailable or no bus match)",
                    yellow("unknown")
                ))
            ),
        }
        if let Some(cd) = card_driver(&g.id, g.devinst) {
            let mkt = marketing_driver_version(&cd.version)
                .map(|m| format!(" ({m})"))
                .unwrap_or_default();
            let date = cd.date.map(|d| format!(", dated {d}")).unwrap_or_default();
            let gsp = match cd.gsp {
                Some(1) => "EnableGpuFirmware = 1 (GSP firmware mode)".to_string(),
                Some(_) => red("EnableGpuFirmware = 0 (LEGACY mode)"),
                None => yellow("EnableGpuFirmware unset (LEGACY mode)").to_string(),
            };
            println!("{}", inv_line(&format!("GPU {n} driver: {}{mkt}{date}; {gsp}", cd.version)));
            println!(
                "{}",
                inv_line(&format!(
                    "GPU {n} RTD3: EnableRuntimePowerManagement = {}",
                    rtd3_verdict(cd.rtd3)
                ))
            );
        } else {
            println!(
                "{}",
                inv_line(&format!(
                    "GPU {n} driver: {}",
                    yellow("no bound NVIDIA class key (driver not installed / never started this boot?)")
                ))
            );
        }
        match read_cm_power_data(g.devinst) {
            Some(pd) => println!(
                "{}",
                inv_line(&format!(
                    "GPU {n} power mapping: {}; caps={}",
                    pd_mapping_summary(&pd),
                    hx32(pd.capabilities)
                ))
            ),
            None => println!(
                "{}",
                inv_line(&format!(
                    "GPU {n} power mapping: {}",
                    yellow("unknown (CM_DRP_DEVICE_POWER_DATA unreadable)")
                ))
            ),
        }
    }
    println!("{}", tag("===== end inventory ====="));
    InventorySummary {
        secure_boot: hklm_dword(SECUREBOOT_STATE, "UEFISecureBootEnabled"),
        chassis_laptop: chassis.starts_with("laptop"),
    }
}

/// Pre-flight cautions derived from the inventory facts. Short by design -
/// each names its fix and where it is explained; none of these block
/// anything (this is a report, not a gate).
fn inventory_advisories(gpus: &[Gpu], inv: &InventorySummary) {
    let mut any = false;
    if inv.secure_boot == Some(1) {
        any = true;
        println!(
            "{}",
            yellow(
                "ADVISORY: Secure Boot ON - the EFI stick needs the FFS/driver form or a db-signed EFI; the in-OS ssdiag probe may not load here (field reports show it running on some SB-ON machines - just try it) (FAQ: Secure Boot)"
            )
        );
    }
    for g in gpus {
        let Some(d) = dev_id_from(&g.id) else { continue };
        let (fam, in_scope) = family_verdict_by_devid(d);
        if !in_scope {
            continue;
        }
        let Some(cd) = card_driver(&g.id, g.devinst) else { continue };
        if fam.starts_with("tu") && cd.gsp != Some(1) {
            any = true;
            println!(
                "{}",
                yellow(
                    "ADVISORY: Turing adapter in LEGACY driver mode - the big-WPR geometry historically TDRs here (Code 43 / watchdog storm); run tools/windows/enable-turing-unlock.ps1 and fully RESTART first (a hibernate resume does not apply it); rc11+ ships small-WPR as the Turing default, legacy-accepted on the TU106 bench 2026-11-30 (attempt8)"
                )
            );
        }
        if fam.starts_with("tu11x") {
            any = true;
            println!(
                "{}",
                yellow(
                    "ADVISORY: GTX 16 / tu11x card - build the stick with the tu11x asset family (make-usbroot -Family 16 or make-usbroot.sh --family 16, or omit -Family/--family on the target machine); -Family all / --family all now includes tu11x (GTX 16 / CMP 30HX). Standard flow: four-gate golden payload + volatile fuse-shadow Gen3 host stage (Row-0/1 re-sense) + clean post-Gen3 FLR before Windows handoff (downstream cmp30hx-unlocker-proven; FAQ: Turing)"
                )
            );
        }
    }
    if inv.chassis_laptop {
        any = true;
        println!(
            "{}",
            yellow(
                "ADVISORY: laptop chassis - the volatile unlock can drop on sleep/RTD3/MUX events; note the display mode (hybrid vs dGPU-direct) when reporting (FAQ: losing the unlock)"
            )
        );
    }
    if !any {
        println!(
            "{}",
            inv_line(&format!(
                "ADVISORY: {}",
                green("none of the known pre-flight cautions apply")
            ))
        );
    }
}

/// NUL-separated device instance IDs for one enumerator (`CM_Get_Device_ID_ListW`).
fn enum_filtered(enumerator: &str) -> Result<Vec<String>, String> {
    let filter = wide(enumerator);
    unsafe {
        let mut len = 0u32;
        let cr = cm::CM_Get_Device_ID_List_SizeW(
            &mut len,
            filter.as_ptr(),
            cm::CM_GETIDLIST_FILTER_ENUMERATOR,
        );
        if cr != cm::CR_SUCCESS || len == 0 {
            return Err(format!("list size CR_{cr:04x}"));
        }
        let mut buf = vec![0u16; len as usize];
        let cr = cm::CM_Get_Device_ID_ListW(
            filter.as_ptr(),
            buf.as_mut_ptr(),
            len,
            cm::CM_GETIDLIST_FILTER_ENUMERATOR,
        );
        if cr != cm::CR_SUCCESS {
            return Err(format!("list CR_{cr:04x}"));
        }
        let mut out = Vec::new();
        let mut rest: &[u16] = &buf;
        while let Some(nul) = rest.iter().position(|&c| c == 0) {
            if nul == 0 {
                break;
            }
            out.push(String::from_utf16_lossy(&rest[..nul]));
            rest = &rest[nul + 1..];
        }
        Ok(out)
    }
}

const GENERIC_RW: u32 = 0xC000_0000;
const OPEN_EXISTING: u32 = 3;
const SC_MANAGER_CREATE_SERVICE: u32 = 0x0002;
const SERVICE_ALL_ACCESS: u32 = 0x000F_01FF;
const SERVICE_KERNEL_DRIVER: u32 = 1;
const SERVICE_DEMAND_START: u32 = 3;
const SERVICE_ERROR_NORMAL: u32 = 0;
const SERVICE_CONTROL_STOP: u32 = 1;
const SERVICE_STOPPED: u32 = 1;
#[cfg(not(feature = "throttlestop"))]
const ERROR_NOT_SAFEBOOT_SERVICE: u32 = 1084;
#[cfg(not(feature = "throttlestop"))]
const ERROR_SERVICE_MARKED_FOR_DELETE: u32 = 1072;
const ERROR_FILE_NOT_FOUND: u32 = 2;
const ERROR_PATH_NOT_FOUND: u32 = 3;
const KEY_WRITE: u32 = 0x0002_0006;
const REG_SZ: u32 = 1;
const REG_DWORD: u32 = 4;
const REG_OPTION_NON_VOLATILE: u32 = 0;
const RRF_RT_REG_SZ: u32 = 0x0000_0002;
const RRF_RT_REG_EXPAND_SZ: u32 = 0x0000_0004;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn last_err() -> u32 {
    unsafe { win::GetLastError() }
}

// ---------------------------------------------------------------- color
// Light ANSI colorizer: 0x prefix yellow + digits cyan, UNLOCKED green,
// NOT_UNLOCKED red, badf buckets red, OPEN green. Enabled only on a real
// console after flipping ENABLE_VIRTUAL_TERMINAL_PROCESSING (Win10+); a
// pipe/redirect or NO_COLOR degrades to plain text automatically.

static COLOR_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn color_init() {
    if std::env::var_os("NO_COLOR").is_some() {
        return;
    }
    // SSDIAG_COLOR=force pins colors on (for testing through pipes).
    let forced = std::env::var("SSDIAG_COLOR").is_ok_and(|v| v == "force");
    if !forced {
        const STD_OUTPUT_HANDLE: u32 = u32::MAX - 10; // (DWORD)-11
        const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
        unsafe {
            let h = win::GetStdHandle(STD_OUTPUT_HANDLE);
            let mut mode = 0u32;
            // GetConsoleMode fails on a redirected handle - no console, no color
            if win::GetConsoleMode(h, &mut mode) == 0 {
                return;
            }
            win::SetConsoleMode(h, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
        }
    }
    COLOR_ON.store(true, std::sync::atomic::Ordering::Relaxed);
}

fn paint_with(on: bool, code: &str, s: &str) -> String {
    if on {
        format!("\x1b[{code}m{s}\x1b[0m")
    } else {
        s.to_string()
    }
}

fn paint(code: &str, s: &str) -> String {
    paint_with(COLOR_ON.load(std::sync::atomic::Ordering::Relaxed), code, s)
}

/// The --help renderer: section headers cyan, option names yellow, the
/// `ssdiag` command green. A no-op when color is off, so piped help stays
/// byte-clean. Operates line by line on the help literal below.
fn help_render(text: &str) -> String {
    if !COLOR_ON.load(std::sync::atomic::Ordering::Relaxed) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + text.len() / 4);
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(pos) = header_colon(trimmed) {
            let indent = &line[..line.len() - trimmed.len()];
            out.push_str(indent);
            out.push_str(&paint("1;36", &trimmed[..pos]));
            out.push_str(&trimmed[pos..]);
        } else if let Some(rest) = line.strip_prefix("  ") {
            let end = rest.find(' ').unwrap_or(rest.len());
            let tok = &rest[..end];
            if tok.starts_with("--") {
                out.push_str("  ");
                out.push_str(&paint("33", tok));
                out.push_str(&color_flags(&rest[end..]));
            } else if tok == "ssdiag" {
                out.push_str("  ");
                out.push_str(&paint("1;32", tok));
                out.push_str(&color_flags(&rest[end..]));
            } else {
                out.push_str(&color_flags(line));
            }
        } else if let Some(rest) = line.strip_prefix("ssdiag ") {
            out.push_str(&paint("1;32", "ssdiag"));
            out.push(' ');
            out.push_str(&color_flags(rest));
        } else {
            out.push_str(&color_flags(line));
        }
        out.push('\n');
    }
    out
}

/// End index (exclusive, colon included) of an ALL-CAPS section header
/// like `USAGE:` / `WHAT IT DOES:` / `COLORS:`.
fn header_colon(t: &str) -> Option<usize> {
    let pos = t.find(':')?;
    let head = &t[..pos];
    let mut chars = head.chars();
    let first = chars.next()?;
    let rest_ok = chars.all(|c| {
        c.is_ascii_uppercase() || c.is_ascii_digit() || c == ' ' || c == '-' || c == '/'
    });
    (first.is_ascii_uppercase() && rest_ok).then_some(pos + 1)
}

/// Color `--flag` occurrences inside an otherwise plain fragment yellow.
fn color_flags(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len() + 16);
    let mut i = 0;
    while i < s.len() {
        if b[i] == b'-'
            && i + 2 < b.len()
            && b[i + 1] == b'-'
            && b[i + 2].is_ascii_lowercase()
        {
            let start = i;
            i += 2;
            while i < s.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'-') {
                i += 1;
            }
            out.push_str(&paint("33", &s[start..i]));
        } else {
            out.push_str(&s[i..i + 1]);
            i += 1;
        }
    }
    out
}

/// Multi-column cell value: badf reads colored red when ANSI is on, and
/// '!' replaces the '0x' prefix when it is not - a redirected/piped run or
/// a console without VT still shows the bucket at a glance, and the cell
/// stays exactly 10 characters either way. All-ones (0xffffffff) is the
/// wide-open marker (OPEN on a PLM, unmapped bank elsewhere) and goes green
/// over the whole cell.


/// ClockManager trim word decode (#237-verified against AD103 captures):
/// 10-bit fields split at bit 6 - bits[5:0] signed 6-bit two's complement,
/// bits[9:6] signed 4-bit. 0x0040 -> (0,+1), 0x003f -> (-1,0),
/// 0x003d -> (-3,0), 0x007e -> (-2,+1).
fn trim_decode(v: u32) -> (i32, i32) {
    let low6 = (v & 0x3f) as u32;
    let temp = if low6 & 0x20 != 0 { (low6 | 0xffff_ffc0) as i32 } else { low6 as i32 };
    let hi4 = (v >> 6) & 0xf;
    let volt = if hi4 & 0x8 != 0 { (hi4 | 0xffff_fff0) as i32 } else { hi4 as i32 };
    (temp, volt)
}

/// IFF_RECORD (0x820050) row-range decode per the ga100-ff-tools map.
/// ff-tools documents 9-bit fields [8:0]/[24:16] for the 512-row GA100;
/// consumer dies widen them. 10-bit covered GA106/GA102 (LAST 575) and
/// AD107 (LAST 831); GB20x needs 12-bit - GB202/GB203M/GB205 read
/// 0x04590434/0x0459043b, i.e. START [11:0] = 0x434/0x43b and inclusive
/// LAST [27:16] = 0x459 (1076/1083..1113). Mask 0xfff on both halves on
/// every die: the narrower masks only ever truncated a wider field.
fn iff_decode(v: u32) -> (u32, u32) {
    (v & 0xfff, (v >> 16) & 0xfff)
}

/// Offset column for `name = value` rows, house style: yellow 0x + cyan
/// digits (same as the PLM survey gutter). Always 10 visible chars.
fn off_h(off: u32) -> String {
    format!("{}{}", paint("96", "0x"), paint("93", &format!("{off:08x}")))
}

fn red_hex(v: u32) -> String {
    if COLOR_ON.load(std::sync::atomic::Ordering::Relaxed) {
        // bright red over the whole 10-char cell (0x + digits)
        format!("\x1b[91m0x{v:08x}\x1b[0m")
    } else {
        format!("{v:#010x}") // plain: the badf value itself is the marker
    }
}

fn cell_val(v: u32) -> String {
    if v == 0xFFFF_FFFF {
        // all-ones = OPEN marker on the value itself (green), so a
        // multi-column row keeps its cells side by side without a text tag
        // breaking the gap
        green(&format!("{v:#010x}"))
    } else if badf_bucket(v).is_some() {
        red_hex(v)
    } else {
        hx32(v) // normal values keep the house yellow-0x + cyan-digits style
    }
}

/// TPC register-table value: unlike `cell_val`, all-ones is unreadable in this
/// context too, so both badf* poison and 0xffffffff are red.
fn cell_val_unreadable(v: u32) -> String {
    if v == 0xFFFF_FFFF || badf_bucket(v).is_some() {
        red_hex(v)
    } else {
        hx32(v)
    }
}

/// 0x-prefixed 8-digit u32: prefix yellow, digits cyan.
fn hx32(v: u32) -> String {
    if COLOR_ON.load(std::sync::atomic::Ordering::Relaxed) {
        format!("\x1b[33m0x\x1b[36m{v:08x}\x1b[0m")
    } else {
        format!("{v:#010x}")
    }
}

/// 0x-prefixed u64 address: prefix bright cyan, digits bright yellow.
/// Width = minimal even nibble count (no leading-zero padding: a 32-bit
/// BAR reads 0xc0000000, a >4GiB BAR1 reads 0x6200000000).
fn hxaddr(v: u64) -> String {
    let digits = format!("{v:x}");
    let pad = digits.len() + (digits.len() & 1);
    if COLOR_ON.load(std::sync::atomic::Ordering::Relaxed) {
        format!("\x1b[96m0x\x1b[93m{digits:0>pad$}\x1b[0m")
    } else {
        format!("{digits:0>pad$}")
    }
}

/// Block tag (`PLATFORM:`, `USB4:`, `POWER:`): bold cyan when color is on.
fn tag(s: &str) -> String {
    paint("1;36", s)
}

/// Inventory row (`KEY: value`): color the KEY prefix bold cyan, keep the
/// rest untouched. A no-op when color is off, so plain output stays exact.
fn inv_line(s: &str) -> String {
    if !COLOR_ON.load(std::sync::atomic::Ordering::Relaxed) {
        return s.to_string();
    }
    if s.starts_with('\x1b') {
        return s.to_string();
    }
    match s.find(':') {
        Some(pos) => format!("{}{}", tag(&s[..=pos]), &s[pos + 1..]),
        None => s.to_string(),
    }
}

/// Color quantity tokens on a plain `RAM SLOT:` line: the `<n> MiB` capacity
/// and the `<n> MT/s` configured speed. The slot locator and the vendor/part
/// string stay plain because they are identifiers, not measurements.
fn ram_slot_c(line: &str) -> String {
    if !COLOR_ON.load(std::sync::atomic::Ordering::Relaxed) {
        return line.to_string();
    }
    let mut out = line.to_string();
    for unit in [" MiB", " MT/s"] {
        if let Some(pos) = out.find(unit) {
            let start = out[..pos].rfind(' ').map(|i| i + 1).unwrap_or(0);
            let end = pos + unit.len();
            let seg = out[start..end].to_string();
            out.replace_range(start..end, &yellow(&seg));
        }
    }
    out
}

fn green(s: &str) -> String {
    paint("92", s)
}

fn red(s: &str) -> String {
    paint("91", s)
}

fn yellow(s: &str) -> String {
    paint("93", s)
}

/// 256-color orange used by the TPC matrix to separate RECONF cuts from
/// plain yellow fuse/OPT/CTRL disables.
fn orange(s: &str) -> String {
    paint("38;5;208", s)
}

/// Protected-defect cell: red `DEF` text; when the same TPC also has an
/// active RECONF bit (`RECONF & ~OVR`), the outer brackets turn orange.
fn tpc_def_cell_colored(also_reconf: bool, on: bool) -> String {
    let inner = paint_with(on, "91", "DEF");
    if also_reconf {
        format!(
            "{}{}{}",
            paint_with(on, "38;5;208", "["),
            inner,
            paint_with(on, "38;5;208", "]")
        )
    } else {
        format!("[{inner}]")
    }
}

fn tpc_def_cell(also_reconf: bool) -> String {
    tpc_def_cell_colored(
        also_reconf,
        COLOR_ON.load(std::sync::atomic::Ordering::Relaxed),
    )
}

// ---------------------------------------------------------------- NVAPI GC6 wake
// Hybrid-laptop idle parks the dGPU in GC6/GCOFF (RTD3): BARs stop decoding
// and every read degenerates. GC6 exit is a DRIVER-mediated firmware sequence
// (link wake, VRAM retrain, context restore) - a raw PMCSR flip cannot do it.
// The lightweight path is the driver's own control: NvAPI_GPU_GC6Control
// (NDA 0xD387D414; nvoc nvapi-rs reverse - cmd 0=query/1=sleep/2=wake, state
// GC6_IDLE=2 / D0_ACTIVE=3, struct v1 12 bytes, version word 0x1000C).
mod nvapi_wake {
    use super::win;
    use std::ffi::c_void;

    const NVAPI_OK: i32 = 0;
    const GC6_VERSION_V1: u32 = 0x0001_000C; // ver 1, 12-byte struct
    const GC6_CMD_QUERY: u32 = 0;
    const GC6_CMD_WAKE: u32 = 2;
    const GC6_STATE_D0_ACTIVE: u32 = 3;

    type QueryInterfaceFn = unsafe extern "system" fn(u32) -> *mut c_void;
    type InitializeFn = unsafe extern "system" fn() -> i32;
    // NvPhysicalGpuHandle is a pointer-sized opaque handle on x64 (NvHandle
    // is a 64-bit pointer in nvapi64.dll); modeling it as u32 truncated
    // every handle and passed garbage to GC6Control/GetBusId.
    type NvHandle = *mut c_void;
    type EnumFn = unsafe extern "system" fn(*mut NvHandle, *mut u32) -> i32;
    type Gc6Fn = unsafe extern "system" fn(NvHandle, *mut c_void) -> i32;

    /// Wake every physical GPU out of GC6. Returns a human summary; errors
    /// mean nvapi.dll is unusable (driver not installed) - callers degrade
    /// gracefully.
    pub fn wake_all() -> Result<String, String> {
        fn encode16(name: &str) -> Vec<u16> {
            name.encode_utf16().chain([0]).collect()
        }
        unsafe {
            // x64 NVIDIA installs ship the export library as
            // System32\nvapi64.dll; there is no System32\nvapi.dll (that
            // name only exists in SysWOW64 for 32-bit callers), so loading
            // by the bare name failed on every x64 machine (both #118 and
            // the second field report hit "nvapi.dll not loadable").
            // nvapi64.dll first, bare name as a legacy fallback.
            let mut lib = win::LoadLibraryW(encode16("nvapi64.dll").as_ptr());
            if lib.is_null() {
                lib = win::LoadLibraryW(encode16("nvapi.dll").as_ptr());
            }
            if lib.is_null() {
                return Err("nvapi64.dll not loadable - NVIDIA driver installed?".into());
            }
            let qip = win::GetProcAddress(lib, b"nvapi_QueryInterface\0".as_ptr());
            if qip.is_null() {
                return Err("nvapi_QueryInterface missing".into());
            }
            let qi: QueryInterfaceFn = std::mem::transmute(qip);
            let init: InitializeFn = std::mem::transmute(qi(0x0150_E828));
            let st = init();
            if st != NVAPI_OK {
                return Err(format!("NvAPI_Initialize failed ({st:#x})"));
            }
            let enumf: EnumFn = std::mem::transmute(qi(0xE5AC_921F));
            let mut handles = [std::ptr::null_mut::<c_void>(); 64];
            let mut count = 0u32;
            if enumf(handles.as_mut_ptr(), &mut count) != NVAPI_OK {
                return Err("NvAPI_EnumPhysicalGPUs failed".into());
            }
            let gc6: Gc6Fn = std::mem::transmute(qi(0xD387_D414));

            let mut report = String::new();
            for (gi, &h) in handles[..count.min(64) as usize].iter().enumerate() {
                let mut d = [0u32; 3];
                d[0] = GC6_VERSION_V1;
                d[1] = GC6_CMD_QUERY;
                if gc6(h, d.as_mut_ptr().cast()) != NVAPI_OK {
                    continue; // desktop GPU / no RTD3 support: nothing to wake
                }
                match d[2] {
                    GC6_STATE_D0_ACTIVE => report.push_str(&format!("gpu{gi}: D0; ")),
                    2 => {
                        // parked in GC6 - force-wake and poll the exit
                        d[1] = GC6_CMD_WAKE;
                        if gc6(h, d.as_mut_ptr().cast()) != NVAPI_OK {
                            report.push_str(&format!("gpu{gi}: wake-call failed; "));
                            continue;
                        }
                        let mut woken = false;
                        for _ in 0..10 {
                            std::thread::sleep(std::time::Duration::from_millis(300));
                            let mut q = [0u32; 3];
                            q[0] = GC6_VERSION_V1;
                            q[1] = GC6_CMD_QUERY;
                            if gc6(h, q.as_mut_ptr().cast()) == NVAPI_OK
                                && q[2] == GC6_STATE_D0_ACTIVE
                            {
                                woken = true;
                                break;
                            }
                        }
                        report.push_str(&format!(
                            "gpu{gi}: GC6 -> {}; ",
                            if woken {
                                super::green("D0")
                            } else {
                                super::red("wake timeout")
                            }
                        ));
                    }
                    s => report.push_str(&format!("gpu{gi}: state {s}; ")),
                }
            }
            Ok(report)
        }
    }

    /// One read-only VBIOS fact per nvapi physical GPU.
    pub struct NvCardFact {
        pub bus: u32,
        pub vbios: String,
    }

    /// VBIOS strings keyed by PCI bus number (NvAPI handles are opaque; the
    /// bus id correlates them with the CfgMgr32 devnodes). Read-only; needs
    /// the NVIDIA driver present - callers degrade gracefully.
    /// Query ids from the nvapi-rs reverse table (the same source as the GC6
    /// control id above): GetBusId 0x1BE0B8E5, GetVbiosVersionString
    /// 0xA561FD7D (out param is an NvAPI_ShortString, 64 bytes).
    pub fn vbios_by_bus() -> Result<Vec<NvCardFact>, String> {
        fn encode16(name: &str) -> Vec<u16> {
            name.encode_utf16().chain([0]).collect()
        }
        type BusIdFn = unsafe extern "system" fn(NvHandle, *mut u32) -> i32;
        type VbiosFn = unsafe extern "system" fn(NvHandle, *mut i8) -> i32;
        unsafe {
            let mut lib = win::LoadLibraryW(encode16("nvapi64.dll").as_ptr());
            if lib.is_null() {
                lib = win::LoadLibraryW(encode16("nvapi.dll").as_ptr());
            }
            if lib.is_null() {
                return Err("nvapi64.dll not loadable - NVIDIA driver installed?".into());
            }
            let qip = win::GetProcAddress(lib, b"nvapi_QueryInterface\0".as_ptr());
            if qip.is_null() {
                return Err("nvapi_QueryInterface missing".into());
            }
            let qi: QueryInterfaceFn = std::mem::transmute(qip);
            let init: InitializeFn = std::mem::transmute(qi(0x0150_E828));
            if init() != NVAPI_OK {
                return Err("NvAPI_Initialize failed".into());
            }
            let enumf: EnumFn = std::mem::transmute(qi(0xE5AC_921F));
            let mut handles = [std::ptr::null_mut::<c_void>(); 64];
            let mut count = 0u32;
            if enumf(handles.as_mut_ptr(), &mut count) != NVAPI_OK {
                return Err("NvAPI_EnumPhysicalGPUs failed".into());
            }
            let bus_p = qi(0x1BE0_B8E5);
            let vbios_p = qi(0xA561_FD7D);
            if bus_p.is_null() || vbios_p.is_null() {
                return Err("VBIOS query ids not resolved by this driver version".into());
            }
            let busf: BusIdFn = std::mem::transmute(bus_p);
            let vbiosf: VbiosFn = std::mem::transmute(vbios_p);
            let mut out = Vec::new();
            for &h in &handles[..count.min(64) as usize] {
                let mut bus = 0u32;
                if busf(h, &mut bus) != NVAPI_OK {
                    continue;
                }
                let mut s = [0i8; 64];
                if vbiosf(h, s.as_mut_ptr()) != NVAPI_OK {
                    continue;
                }
                let bytes: Vec<u8> = s
                    .iter()
                    .take_while(|&&c| c != 0)
                    .map(|&c| c as u8)
                    .collect();
                let vbios = String::from_utf8_lossy(&bytes).to_string();
                if !vbios.is_empty() {
                    out.push(NvCardFact { bus, vbios });
                }
            }
            Ok(out)
        }
    }
}

// ---------------------------------------------------------------- pmxdrv transport
// Byte layout copied verbatim from nvoc core/src/kmd/pmxdrv.rs (reverse-
// engineered + live-verified there; the code table was mis-derived once by
// hand - do NOT re-derive).

const DEVICE_PATH: &str = r"\\.\PMXDRV";
const IOCTL_MAP_PHYS: u32 = 0x222A_B8;
const IOCTL_UNMAP_PHYS: u32 = 0x222A_BC;
const INPUT_LEN: usize = 16; // [u64 user-mode request ptr][u32 aux][u32 pad]
const REQ_LEN: u32 = 24; // request tag = struct length
const MAP_FAIL_MARK: u64 = 0xBEEF;

struct PmxDrv {
    handle: win::Handle,
}

impl PmxDrv {
    fn try_open() -> Option<Self> {
        let wide = wide(DEVICE_PATH);
        let h = unsafe {
            win::CreateFileW(
                wide.as_ptr(),
                GENERIC_RW,
                3,
                ptr::null(),
                OPEN_EXISTING,
                0,
                ptr::null(),
            )
        };
        if h as isize == -1 {
            None
        } else {
            Some(Self { handle: h })
        }
    }

    fn forward(&self, ioctl: u32, request: &mut [u8]) -> Result<(), u32> {
        let mut input = [0u8; INPUT_LEN];
        input[..8].copy_from_slice(&(request.as_ptr() as u64).to_le_bytes());
        let mut returned: u32 = 0;
        let ok = unsafe {
            win::DeviceIoControl(
                self.handle,
                ioctl,
                input.as_ptr().cast(),
                input.len() as u32,
                ptr::null_mut(),
                0,
                &mut returned,
                ptr::null(),
            )
        };
        if ok == 0 {
            return Err(last_err());
        }
        Ok(())
    }

    fn map_va(&self, pa: u64, pages: u32) -> Result<u64, String> {
        let mut request = [0u8; 24];
        request[0..4].copy_from_slice(&REQ_LEN.to_le_bytes());
        request[4..12].copy_from_slice(&pa.to_le_bytes());
        request[12..16].copy_from_slice(&pages.to_le_bytes());
        self.forward(IOCTL_MAP_PHYS, &mut request)
            .map_err(|e| {
                if e == 5 {
                    map_denied_guidance();
                }
                format!("MAP_PHYS ioctl failed (win32 error {e})")
            })?;
        let va = u64::from_le_bytes(request[16..24].try_into().unwrap());
        if va == 0 || va == MAP_FAIL_MARK {
            return Err("map rejected by driver".into());
        }
        Ok(va)
    }

    fn unmap_va(&self, va: u64) {
        let mut request = [0u8; 24];
        request[0..4].copy_from_slice(&REQ_LEN.to_le_bytes());
        request[16..24].copy_from_slice(&va.to_le_bytes());
        let _ = self.forward(IOCTL_UNMAP_PHYS, &mut request);
    }
}

impl Phys for PmxDrv {
    fn map_physical<'a>(&'a self, pa: u64, pages: u32) -> Result<PhysWindow<'a>, String> {
        let va = self.map_va(pa, pages)?;
        Ok(PhysWindow {
            base: pa,
            len: (pages as u64) << 12,
            backend: WindowBackend::Mapped { va, drv: self },
        })
    }

    fn transport_name(&self) -> &'static str {
        "pmxdrv"
    }
}

impl Drop for PmxDrv {
    fn drop(&mut self) {
        unsafe {
            win::CloseHandle(self.handle);
        }
    }
}

// ---------------------------------------------------------------- transport surface

/// One physical window, read/written as dwords. The probe code never sees a
/// raw VA: the pmxdrv backend maps once (the original behaviour), while the
/// ThrottleStop backend has no mapping and turns every access into a bounded
/// physical-address IOCTL. Out-of-window accesses answer all-ones (reads) or
/// are ignored (writes), preserving the probe's old last-resort guard.
struct PhysWindow<'a> {
    // Only the ThrottleStop backend needs the physical base (the mapped
    // backend already carries a VA); keep it for both so a window always
    // describes the physical range it was asked for.
    #[allow(dead_code)]
    base: u64,
    len: u64,
    backend: WindowBackend<'a>,
}

enum WindowBackend<'a> {
    Mapped { va: u64, drv: &'a PmxDrv },
    #[cfg(feature = "throttlestop")]
    ThrottleStop { drv: &'a ts::ThrottleStop },
}

impl PhysWindow<'_> {
    #[inline]
    fn in_range(&self, off: u32) -> bool {
        (off as u64)
            .checked_add(4)
            .map_or(false, |end| end <= self.len)
    }

    #[inline]
    fn read32(&self, off: u32) -> u32 {
        if !self.in_range(off) {
            return 0xFFFF_FFFF;
        }
        match &self.backend {
            WindowBackend::Mapped { va, .. } => unsafe {
                ((*va + off as u64) as *const u32).read_volatile()
            },
            #[cfg(feature = "throttlestop")]
            WindowBackend::ThrottleStop { drv } => drv.read32(self.base + off as u64),
        }
    }

    #[inline]
    fn write32(&self, off: u32, val: u32) {
        if !self.in_range(off) {
            return;
        }
        match &self.backend {
            WindowBackend::Mapped { va, .. } => unsafe {
                ((*va + off as u64) as *mut u32).write_volatile(val)
            },
            #[cfg(feature = "throttlestop")]
            WindowBackend::ThrottleStop { drv } => drv.write32(self.base + off as u64, val),
        }
    }

}

impl Drop for PhysWindow<'_> {
    fn drop(&mut self) {
        match &self.backend {
            WindowBackend::Mapped { va, drv } => drv.unmap_va(*va),
            #[cfg(feature = "throttlestop")]
            // No mapping to release: each ThrottleStop access was a
            // self-contained IOCTL.
            WindowBackend::ThrottleStop { .. } => {}
        }
    }
}

/// The probe needs exactly one operation from a transport: claim a physical
/// window. The returned object owns the unmap for the mapped backend.
trait Phys {
    fn map_physical<'a>(&'a self, pa: u64, pages: u32) -> Result<PhysWindow<'a>, String>;
    fn transport_name(&self) -> &'static str;
}

// ---------------------------------------------------------------- driver lifecycle

fn service_stop_and_wait(svc: win::Handle) -> Result<(), String> {
    let mut st = win::ServiceStatus::default();
    let sent = unsafe { win::ControlService(svc, SERVICE_CONTROL_STOP, &mut st) };
    if sent == 0 && st.current_state != SERVICE_STOPPED {
        return Err(format!("stop refused (win32 {}, state {})", last_err(), st.current_state));
    }
    for _ in 0..25 {
        let mut st = win::ServiceStatus::default();
        if unsafe { win::QueryServiceStatus(svc, &mut st) } != 0 && st.current_state == SERVICE_STOPPED {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Err("stop still pending after 5s".into())
}

/// Remove a temp driver image, tolerating the short window in which the kernel
/// still holds the image mapping after a stop or a failed StartService. A
/// missing file returns at once: cleanup runs on failure paths that never
/// wrote a file too, and must not burn the 2 s retry budget on them.
fn remove_temp_sys(path: &std::path::Path) {
    for attempt in 0..40 {
        match std::fs::remove_file(path) {
            Ok(()) => return,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => {
                if attempt == 39 {
                    eprintln!(
                        "warning: could not remove temp driver {} ({e}) - delete it manually after reboot",
                        path.display()
                    );
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
        }
    }
}

/// The embedded payload's pinned-hash gate, shared by the deploy path and the
/// safe-mode staging (both refuse to touch anything on a mismatch).
#[cfg(not(feature = "throttlestop"))]
fn verify_embedded_hash() -> Result<(), String> {
    let mut h = Sha256::new();
    h.update(PMXDRV_SYS);
    let got = format!("{:x}", h.finalize());
    if got != PMXDRV_SYS_SHA256 {
        return Err(format!("embedded pmxdrv.sys hash mismatch ({got}) - refusing to load"));
    }
    Ok(())
}

/// Human-readable English explanation for common Win32 `StartService` errors on
/// the temporary probe driver. Pure so the mapping is unit-tested without
/// touching the SCM.
fn start_service_error_message(service: &str, err: u32) -> String {
    let code = match err {
        2 => "ERROR_FILE_NOT_FOUND",
        3 => "ERROR_PATH_NOT_FOUND",
        5 => "ERROR_ACCESS_DENIED",
        31 => "ERROR_GEN_FAILURE",
        577 => "ERROR_INVALID_IMAGE_HASH",
        1058 => "ERROR_SERVICE_DISABLED",
        1084 => "ERROR_NOT_SAFEBOOT_SERVICE",
        1275 => "ERROR_DRIVER_BLOCKED",
        1450 => "ERROR_NO_SYSTEM_RESOURCES",
        _ => "",
    };
    let head = if code.is_empty() {
        format!("StartService failed for {service}: win32 {err}")
    } else {
        format!("StartService failed for {service}: win32 {err} ({code})")
    };
    let hint = match err {
        1450 => format!(
            "Meaning: Windows SCM/kernel refused to start the temporary probe driver.\n\
             This is not a GPU or unlock failure, and it is not necessarily a RAM shortage.\n\
             Common causes and what to try:\n\
             - Security software blocked the driver: e.g. Huorong's \"vulnerable-driver block\" can block ssdiag-pmxdrv-<pid>.sys; adding the exe/folder to its trust zone is not enough. Add the pmxdrv SHA1 exception 9e5fcaea33c9a181c56f7d0e4d9c42f8edead252 (SHA-256 b1a8ee1222eea5f199028d90b9b77c2acf46d6d84a9e125403b2888c6f681c72) and retry.\n\
             - A leftover service or device from an earlier run: check `sc query {service}`, `%TEMP%\\ssdiag-pmxdrv-*.sys`, and the \\Device\\Pmxdrv / \\DosDevices\\PMXDRV device names (pmxdrv build).\n\
             - Resource pressure: reboot and retry."
        ),
        31 => format!(
            "Meaning: the driver's DriverEntry failed or the kernel refused to load it.\n\
             Common causes and what to try:\n\
             - A stale device/symlink or leftover service from an earlier crashed run: reboot to clear, check `sc query {service}`, then retry.\n\
             - Another tool already owns the PMXDRV device/symlink; do not run concurrent probe drivers.\n\
             - If pmxdrv DriverEntry consistently returns 31 on this machine, try the opt-in ThrottleStop build (`cargo build --release --features throttlestop`)."
        ),
        577 => "Meaning: Windows code-integrity policy rejected the driver signature (ERROR_INVALID_IMAGE_HASH).
What to try: Secure Boot/code-integrity policy does not trust this exact driver image; use a host/policy that accepts the pinned driver or the signed normal build.".to_string(),
        1275 => "Meaning: Windows or a security product blocked this driver (ERROR_DRIVER_BLOCKED).
What to try: check Microsoft's vulnerable-driver blocklist, HVCI and AV/EDR quarantine logs; the opt-in ThrottleStop fallback is especially likely to be blocked by policy.".to_string(),
        1084 => "Meaning: Windows refused the service in Safe Mode because it is not on the SafeBoot whitelist (ERROR_NOT_SAFEBOOT_SERVICE).
What to try: run ssdiag from normal mode, or stage the Safe Mode whitelist with `ssdiag --safeboot-arm`, reboot to Safe Mode, then `ssdiag --safeboot-disarm` when done.".to_string(),
        5 => "Meaning: access denied (ERROR_ACCESS_DENIED).
What to try: run ssdiag from an elevated Administrator prompt; if already elevated, security policy or AV/EDR may be refusing the service start.".to_string(),
        1058 => format!(
            "Meaning: the service is disabled (ERROR_SERVICE_DISABLED).
What to try: remove any stale {service} service and check service/driver policy before retrying."
        ),
        2 | 3 => "Meaning: the extracted temporary driver image was not found (ERROR_FILE_NOT_FOUND/ERROR_PATH_NOT_FOUND).
What to try: check AV/EDR quarantine or temp-directory cleanup policies, then retry from an elevated prompt.".to_string(),
        _ => "Meaning: Windows refused to start the temporary probe driver.
What to try: check the service/driver state and AV/EDR logs, then retry from an elevated prompt.".to_string(),
    };
    format!("{head}
{hint}")
}

/// Extract + service-create + start. Service name is OURS (SSDIAG_PMXDRV) so
/// cleanup never touches a driver another tool deployed.
///
/// The extraction target carries the process id (2026-11-24: two ssdiag
/// processes racing one fixed Temp path made the loser fail with os error 32
/// while the winner's service held the file; a per-pid name lets concurrent
/// invocations coexist and each cleanup remove only its own copy).
#[cfg(not(feature = "throttlestop"))]
fn deploy_driver() -> Result<(), String> {
    verify_embedded_hash()?;
    // Arm the shared cleanup before the first filesystem/SCM touch: if
    // StartService, CreateService or the write itself fails, main() still
    // calls cleanup_driver() on this early return and removes the partial
    // temp image and any service this attempt left behind (the old flag was
    // set only after deploy_driver returned Ok, so every failure leaked
    // %TEMP%\ssdiag-pmxdrv-<pid>.sys). ts::ensure() arms the same flag before
    // its deploy for the same reason.
    DRIVER_TOUCHED.store(true, std::sync::atomic::Ordering::Relaxed);

    let sys_path = std::env::temp_dir().join(format!("ssdiag-pmxdrv-{}.sys", std::process::id()));
    std::fs::write(&sys_path, PMXDRV_SYS)
        .map_err(|e| format!("extract to {} failed: {e}", sys_path.display()))?;
    let readback = std::fs::read(&sys_path).map_err(|e| format!("re-read failed: {e}"))?;
    if readback != PMXDRV_SYS {
        return Err("extract re-read mismatch (partial write?)".into());
    }

    // ImagePath: \??\ + plain absolute path (canonicalize's \\?\ prefix stacks
    // into an illegal name - nvoc lesson).
    let abs = if sys_path.is_absolute() {
        sys_path
    } else {
        std::env::current_dir().unwrap().join(&sys_path)
    };
    let path_w = wide(format!(r"\??\{}", abs.to_string_lossy()).as_str());
    let name_w = wide(SERVICE_NAME);

    unsafe {
        let mgr = win::OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CREATE_SERVICE);
        if mgr.is_null() {
            return Err(format!(
                "OpenSCManager failed (admin required): win32 {}",
                last_err()
            ));
        }
        // leftover of our own previous run: stop, delete, wait
        let existing = win::OpenServiceW(mgr, name_w.as_ptr(), SERVICE_ALL_ACCESS);
        if !existing.is_null() {
            if let Err(e) = service_stop_and_wait(existing) {
                eprintln!("warning: stop of leftover {SERVICE_NAME} failed: {e}");
            }
            if win::DeleteService(existing) == 0 {
                let err = last_err();
                if err != ERROR_SERVICE_MARKED_FOR_DELETE {
                    eprintln!(
                        "warning: DeleteService({SERVICE_NAME}) failed: win32 {err} (leftover service may block CreateService)"
                    );
                }
            }
            win::CloseServiceHandle(existing);
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        let svc = win::CreateServiceW(
            mgr,
            name_w.as_ptr(),
            name_w.as_ptr(),
            SERVICE_ALL_ACCESS,
            SERVICE_KERNEL_DRIVER,
            SERVICE_DEMAND_START,
            SERVICE_ERROR_NORMAL,
            path_w.as_ptr(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
        );
        if svc.is_null() {
            let err = last_err();
            win::CloseServiceHandle(mgr);
            return Err(format!("CreateService failed: win32 {err}"));
        }
        if win::StartServiceW(svc, 0, ptr::null()) == 0 {
            let err = last_err();
            if err == ERROR_NOT_SAFEBOOT_SERVICE {
                // Safe mode: the whitelist gate (SCM layer; the kernel's own
                // loader enforces the same list one floor down - ZwLoadDriver
                // documented to silently fail, modern builds 0xC000035F).
                // The check is NAME-based (the SafeBoot subkey's default
                // value is a label; no path data anywhere), so an in-session
                // self-heal is just: write the two whitelist keys and start
                // this very service again - the temp-path deploy is exactly
                // what a staged safe-mode run does. If the gate is
                // boot-snapshotted on this build the retry stays refused and
                // the message tells the user how to stage for real. The keys
                // persist beyond this session - only --safeboot-disarm
                // removes them; service + temp copy still die at exit.
                println!("StartService refused: win32 1084 (ERROR_NOT_SAFEBOOT_SERVICE) - safe-mode whitelist gate");
                println!("attempting in-session self-heal: writing the SafeBoot whitelist keys ...");
                let healed = stage_safeboot_keys().and_then(|()| {
                    if win::StartServiceW(svc, 0, ptr::null()) == 0 {
                        Err(format!("retry StartService failed: win32 {}", last_err()))
                    } else {
                        Ok(())
                    }
                });
                return match healed {
                    Ok(()) => {
                        println!("self-heal accepted - whitelist keys live, probe may proceed.");
                        println!("the service and its temp copy are removed on exit as usual; the two");
                        println!("registry keys persist: run 'ssdiag --safeboot-disarm' from a NORMAL-mode");
                        println!("elevated prompt when done (leaving them is a known EDR-flagged state).");
                        win::CloseServiceHandle(svc);
                        win::CloseServiceHandle(mgr);
                        Ok(())
                    }
                    Err(e) => {
                        win::DeleteService(svc);
                        win::CloseServiceHandle(svc);
                        win::CloseServiceHandle(mgr);
                        println!("self-heal refused: {e}");
                        println!("the whitelist is consumed at boot on this build - stage it for real:");
                        println!("  1. boot NORMAL mode, elevated: ssdiag --safeboot-arm");
                        println!("  2. reboot into Safe Mode, run ssdiag elevated");
                        println!("  3. back in NORMAL mode: ssdiag --safeboot-disarm");
                        Err("StartService failed: win32 1084 (safe-mode whitelist; see staging steps above)".into())
                    }
                };
            }
            win::DeleteService(svc);
            win::CloseServiceHandle(svc);
            win::CloseServiceHandle(mgr);
            return Err(start_service_error_message(SERVICE_NAME, err));
        }
        win::CloseServiceHandle(svc);
        win::CloseServiceHandle(mgr);
    }
    Ok(())
}

/// Teardown on the paths that never reach `cleanup_driver()` in `main`.
///
/// The release profile is `panic = "abort"`, so a panic runs no destructors and
/// `?`/`unwrap` sites in the probe would leave the kernel service installed and
/// started, with the extracted `pmxdrv.sys` still in %TEMP%. Hooks are the only
/// place that code runs on those paths: the panic hook fires before the abort,
/// and a console control handler fires before the console teardown kills us.
/// True once this process installed or borrowed the driver. The teardown line in
/// main() keys off it so a --dry-run does not claim to have removed something it
/// never loaded.
static DRIVER_TOUCHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn install_crash_cleanup() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        cleanup_driver();
        default_hook(info);
    }));
    // Safety: the handler only calls cleanup_driver(), which re-opens the SCM
    // itself and is idempotent; it runs on the process's control thread. It can
    // race an in-flight ensure_driver() (Ctrl-C mid-deploy runs cleanup
    // concurrently with StartService/retry-open); the worst case is the old
    // behavior - a stale service - so the race is accepted, not synchronized.
    unsafe {
        win::SetConsoleCtrlHandler(Some(console_ctrl), 1);
    }
}

/// CTRL_C_EVENT / CTRL_BREAK_EVENT / CTRL_CLOSE_EVENT / logoff / shutdown.
/// Returns 0 so the default handler still terminates the process afterwards.
unsafe extern "system" fn console_ctrl(_event: u32) -> i32 {
    cleanup_driver();
    0
}

/// Own-the-service cleanup: stop + delete + remove the temp .sys (retry a
/// short while - the kernel releases the image mapping with a small delay).
fn cleanup_driver() {
    // The ThrottleStop build owns a different service name and temp file; its
    // cleanup is a no-op unless this process actually touched it.
    #[cfg(feature = "throttlestop")]
    ts::cleanup();
    // pmxdrv cleanup exists only in the build that can deploy pmxdrv: in the
    // ThrottleStop build the service is never created and the temp file never
    // exists, so this would only add a 2 s retry loop to every exit.
    #[cfg(not(feature = "throttlestop"))]
    {
        unsafe {
            let mgr = win::OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CREATE_SERVICE);
            if !mgr.is_null() {
                let name_w = wide(SERVICE_NAME);
                let svc = win::OpenServiceW(mgr, name_w.as_ptr(), SERVICE_ALL_ACCESS);
                if !svc.is_null() {
                    if let Err(e) = service_stop_and_wait(svc) {
                        eprintln!("warning: stopping {SERVICE_NAME} during cleanup failed: {e}");
                    }
                    if win::DeleteService(svc) == 0 {
                        let err = last_err();
                        if err != ERROR_SERVICE_MARKED_FOR_DELETE {
                            eprintln!(
                                "warning: DeleteService({SERVICE_NAME}) during cleanup failed: win32 {err}"
                            );
                        }
                    }
                    win::CloseServiceHandle(svc);
                }
                win::CloseServiceHandle(mgr);
            }
        }
        let sys_path = std::env::temp_dir().join(format!("ssdiag-pmxdrv-{}.sys", std::process::id()));
        remove_temp_sys(&sys_path);
        // Best-effort sweep of the legacy fixed name (pre-0.8.14 builds left it
        // behind when a racing invocation died before cleanup).
        let _ = std::fs::remove_file(std::env::temp_dir().join(TEMP_SYS));
    }
}

#[cfg(not(feature = "throttlestop"))]
fn ensure_pmx(preopened: Option<PmxDrv>) -> Result<PmxDrv, String> {
    // Tier-2 refusal sits before the borrow path too: an already-running
    // PMXDRV-class driver would take the same ECAM read into the same
    // bugcheck, so borrowing is no safer than deploying here.
    if secure_pci_armed() {
        return Err(SECURE_PCI_REFUSAL.to_string());
    }
    // require_admin_or_borrowed() may already hold the device handle: the
    // device is exclusive, so reusing it avoids a close/reopen race.
    if let Some(d) = preopened.or_else(PmxDrv::try_open) {
        println!("PMXDRV device already running - borrowing it (no service changes)");
        DRIVER_TOUCHED.store(true, std::sync::atomic::Ordering::Relaxed);
        return Ok(d);
    }
    deploy_driver()?;
    // DRIVER_TOUCHED is armed inside deploy_driver() before the first touch;
    // any failure from here on still returns through main()'s cleanup.
    // the kernel can take a beat between StartService and the device symlink;
    // 50 ms grain keeps the same 2 s worst-case budget but stops paying
    // multiples of 200 ms for a symlink that shows up in tens of ms
    for _ in 0..40 {
        if let Some(d) = PmxDrv::try_open() {
            return Ok(d);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    PmxDrv::try_open().ok_or_else(|| "service started but \\\\.\\PMXDRV never appeared".into())
}

// ---------------------------------------------------------------- ThrottleStop fallback
//
// A second physical-memory transport, compiled only with
// `--features throttlestop`. pmxdrv's DriverEntry returns win32 31 on some
// machines; this path keeps the read-only probe alive there with a different
// signed driver. The pin is the exact TechPowerUp 3.0.0.0 build used by the
// cmp50hx tool (CVE-2025-7771) - the IOCTL ABI is version-specific, so any
// other file is refused.
//
// Deployment model mirrors pmxdrv: the pinned driver is bundled inside the
// feature build, SHA-256 re-verified at startup, extracted under our own
// `SSDIAG_TS` service (demand-start), and stopped+deleted with the temp copy
// removed on every exit path. There is no transport flag and no driver-path
// flag - this build is the ThrottleStop drop-in for the default pmxdrv build.
// The driver exposes arbitrary physical R/W, so the PhysWindow wrapper bounds
// every access to the discovered BAR/ECAM range; the default probe stays
// read-only.
#[cfg(feature = "throttlestop")]
mod ts {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    pub const SERVICE_NAME: &str = "SSDIAG_TS";
    pub const SYS_SHA256: &str =
        "16f83f056177c4ec24c7e99d01ca9d9d6713bd0497eeedb777a3ffefa99c97f0";
    pub const SYS_SIZE: usize = 50_216;
    /// Bundled copy; the feature build is self-contained like the pmxdrv path.
    const SYS_IMAGE: &[u8] = include_bytes!("ThrottleStop.sys");
    const IOCTL_READ: u32 = 0x8000_6498;
    const IOCTL_WRITE: u32 = 0x8000_649C;
    const DEVICE_PATHS: [&str; 2] = [r"\\.\SSDIAG_TS", r"\\.\ThrottleStop"];

    static TOUCHED: AtomicBool = AtomicBool::new(false);
    static IO_ERROR_REPORTED: AtomicBool = AtomicBool::new(false);

    pub struct ThrottleStop {
        handle: win::Handle,
    }

    impl ThrottleStop {
        #[inline]
        pub(super) fn read32(&self, pa: u64) -> u32 {
            match read_phys(self.handle, pa) {
                Ok(v) => v,
                Err(e) => {
                    io_error("read", pa, &e);
                    0xFFFF_FFFF
                }
            }
        }

        #[inline]
        pub(super) fn write32(&self, pa: u64, val: u32) {
            if let Err(e) = write_phys(self.handle, pa, val) {
                io_error("write", pa, &e);
            }
        }
    }

    impl Phys for ThrottleStop {
        fn map_physical<'a>(&'a self, pa: u64, pages: u32) -> Result<PhysWindow<'a>, String> {
            if pages == 0 {
                return Err("zero-page physical window".into());
            }
            Ok(PhysWindow {
                base: pa,
                len: (pages as u64) << 12,
                backend: WindowBackend::ThrottleStop { drv: self },
            })
        }

        fn transport_name(&self) -> &'static str {
            "ThrottleStop"
        }
    }

    impl Drop for ThrottleStop {
        fn drop(&mut self) {
            unsafe {
                win::CloseHandle(self.handle);
            }
        }
    }

    fn io_error(op: &str, pa: u64, e: &str) {
        if !IO_ERROR_REPORTED.swap(true, Ordering::Relaxed) {
            eprintln!(
                "ThrottleStop {op} at {pa:#x} failed ({e}) - later failures suppressed; affected reads/writes are invalid"
            );
        }
    }

    fn read_phys(handle: win::Handle, pa: u64) -> Result<u32, String> {
        let input = pa.to_le_bytes();
        let mut out = [0u8; 4];
        let mut returned: u32 = 0;
        let ok = unsafe {
            win::DeviceIoControl(
                handle,
                IOCTL_READ,
                input.as_ptr().cast(),
                input.len() as u32,
                out.as_mut_ptr().cast(),
                out.len() as u32,
                &mut returned,
                ptr::null(),
            )
        };
        if ok == 0 {
            return Err(format!("DeviceIoControl failed (win32 {})", last_err()));
        }
        if returned < 4 {
            return Err(format!("short read ({returned} bytes)"));
        }
        Ok(u32::from_le_bytes(out))
    }

    fn write_phys(handle: win::Handle, pa: u64, val: u32) -> Result<(), String> {
        let mut input = [0u8; 12];
        input[..8].copy_from_slice(&pa.to_le_bytes());
        input[8..].copy_from_slice(&val.to_le_bytes());
        let mut returned: u32 = 0;
        let ok = unsafe {
            win::DeviceIoControl(
                handle,
                IOCTL_WRITE,
                input.as_ptr().cast(),
                input.len() as u32,
                ptr::null_mut(),
                0,
                &mut returned,
                ptr::null(),
            )
        };
        if ok == 0 {
            return Err(format!("DeviceIoControl failed (win32 {})", last_err()));
        }
        Ok(())
    }

    fn temp_path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("ssdiag-throttlestop-{}.sys", std::process::id()))
    }

    fn verify_image(bytes: &[u8], source: &str) -> Result<(), String> {
        if bytes.len() != SYS_SIZE {
            return Err(format!(
                "{source} is {} bytes, pinned build is {SYS_SIZE} - version/ABI drift, refusing",
                bytes.len()
            ));
        }
        let mut h = Sha256::new();
        h.update(bytes);
        let got = format!("{:x}", h.finalize());
        if got != SYS_SHA256 {
            return Err(format!(
                "{source} SHA-256 {got} != pinned {SYS_SHA256} - refusing to load"
            ));
        }
        Ok(())
    }

    /// Embedded by default, exactly like pmxdrv: no path flag, hash-gated at
    /// startup, extracted to %TEMP% only for the probe.
    fn load_embedded() -> Result<&'static [u8], String> {
        verify_image(SYS_IMAGE, "embedded ThrottleStop.sys")?;
        Ok(SYS_IMAGE)
    }

    unsafe fn stop_delete(name: &str) {
        let mgr = win::OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CREATE_SERVICE);
        if mgr.is_null() {
            return;
        }
        let name_w = wide(name);
        let svc = win::OpenServiceW(mgr, name_w.as_ptr(), SERVICE_ALL_ACCESS);
        if !svc.is_null() {
            let _ = service_stop_and_wait(svc);
            win::DeleteService(svc);
            win::CloseServiceHandle(svc);
        }
        win::CloseServiceHandle(mgr);
    }

    /// Stop+delete our service (if any) and remove this process's temp copy.
    /// Called before a deploy (stale leftovers) and from the shared cleanup.
    pub fn cleanup() {
        if !TOUCHED.load(Ordering::Relaxed) {
            return;
        }
        unsafe {
            stop_delete(SERVICE_NAME);
        }
        // Give the SCM a beat to finish the delete before CreateService may
        // reuse the name; the kernel also releases the image mapping lazily.
        std::thread::sleep(std::time::Duration::from_millis(300));
        let sys_path = temp_path();
        remove_temp_sys(&sys_path);
    }

    fn deploy(bytes: &[u8]) -> Result<(), String> {
        let sys_path = temp_path();
        std::fs::write(&sys_path, bytes)
            .map_err(|e| format!("extract to {} failed: {e}", sys_path.display()))?;
        let readback =
            std::fs::read(&sys_path).map_err(|e| format!("re-read failed: {e}"))?;
        if readback != bytes {
            return Err("extract re-read mismatch (partial write?)".into());
        }
        let abs = if sys_path.is_absolute() {
            sys_path
        } else {
            std::env::current_dir().unwrap().join(&sys_path)
        };
        let path_w = wide(format!(r"\??\{}", abs.to_string_lossy()).as_str());
        let name_w = wide(SERVICE_NAME);

        unsafe {
            let mgr =
                win::OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CREATE_SERVICE);
            if mgr.is_null() {
                return Err(format!(
                    "OpenSCManager failed (admin required): win32 {}",
                    last_err()
                ));
            }
            let svc = win::CreateServiceW(
                mgr,
                name_w.as_ptr(),
                name_w.as_ptr(),
                SERVICE_ALL_ACCESS,
                SERVICE_KERNEL_DRIVER,
                SERVICE_DEMAND_START,
                SERVICE_ERROR_NORMAL,
                path_w.as_ptr(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
            );
            if svc.is_null() {
                let err = last_err();
                win::CloseServiceHandle(mgr);
                return Err(format!("ThrottleStop CreateService failed: win32 {err}"));
            }
            if win::StartServiceW(svc, 0, ptr::null()) == 0 {
                let err = last_err();
                win::DeleteService(svc);
                win::CloseServiceHandle(svc);
                win::CloseServiceHandle(mgr);
                return Err(super::start_service_error_message(SERVICE_NAME, err));
            }
            win::CloseServiceHandle(svc);
            win::CloseServiceHandle(mgr);
        }
        Ok(())
    }

    fn open_device() -> Result<win::Handle, String> {
        let mut errors = Vec::new();
        for path in DEVICE_PATHS {
            let w = wide(path);
            let h = unsafe {
                win::CreateFileW(
                    w.as_ptr(),
                    GENERIC_RW,
                    3,
                    ptr::null(),
                    OPEN_EXISTING,
                    0,
                    ptr::null(),
                )
            };
            if h as isize != -1 {
                return Ok(h);
            }
            errors.push(format!("{path}: win32 {}", last_err()));
        }
        Err(format!(
            "ThrottleStop service started but no device opened ({})",
            errors.join("; ")
        ))
    }

    pub fn ensure() -> Result<ThrottleStop, String> {
        let bytes = load_embedded()?;
        println!(
            "ThrottleStop driver: embedded ({} B, SHA-256 pinned)",
            bytes.len()
        );
        // Arm cleanup before the first SCM touch: a failure between here and
        // the open still leaves no service/temp copy behind. The parent flag
        // makes main() run the shared cleanup on every early return too.
        TOUCHED.store(true, Ordering::Relaxed);
        DRIVER_TOUCHED.store(true, std::sync::atomic::Ordering::Relaxed);
        cleanup();
        deploy(bytes)?;
        let handle = open_device()?;
        println!("ThrottleStop transport ready - one physical-address IOCTL per dword (no mapping)");
        Ok(ThrottleStop { handle })
    }
}

// ---------------------------------------------------------------- transport selection

/// One transport per build, exactly like the pmxdrv-only binary: the default
/// build deploys the embedded pmxdrv, the `throttlestop` feature build deploys
/// the embedded ThrottleStop copy. No selector flags.
fn ensure_driver(preopened: Option<PmxDrv>) -> Result<Box<dyn Phys>, String> {
    // Tier-2 refusal sits before every transport: an already-running kernel
    // mapping of the same ECAM would take the same read into the same
    // bugcheck, so the fallback is no safer than pmxdrv here.
    if secure_pci_armed() {
        return Err(SECURE_PCI_REFUSAL.to_string());
    }
    #[cfg(feature = "throttlestop")]
    {
        // The ThrottleStop build never uses the pmxdrv handle; the borrow gate
        // returns None there, so this is only a type-level placeholder.
        let _ = preopened;
        ts::ensure().map(|d| Box::new(d) as Box<dyn Phys>)
    }
    #[cfg(not(feature = "throttlestop"))]
    {
        ensure_pmx(preopened).map(|d| Box::new(d) as Box<dyn Phys>)
    }
}

// ---------------------------------------------------------------- safe mode staging

/// Safe mode starts only what is whitelisted under
/// `HKLM\SYSTEM\CurrentControlSet\Control\SafeBoot\<Minimal|Network>` - the
/// gate behind win32 1084 (ERROR_NOT_SAFEBOOT_SERVICE). Enforcement is
/// layered: SMSS/kernel for boot drivers at boot, SCM at StartService, and
/// the kernel's own loader for runtime loads (ZwLoadDriver documented to
/// return STATUS_SUCCESS when it silently declines in safe mode; modern
/// builds answer 0xC000035F STATUS_NOT_SAFE_MODE_DRIVER). All layers read
/// the same registry data, so staging the two subkeys is the one fix that
/// covers every door. See docs/diag-2.1.11-diag1-protocol.md §1b.
const SAFEBOOT_BASE: &str = r"SYSTEM\CurrentControlSet\Control\SafeBoot";
const SAFEBOOT_MODES: [&str; 2] = ["Minimal", "Network"];

/// The driver service this build deploys. The SafeBoot whitelist is keyed by
/// that exact name, so the feature build stages `SSDIAG_TS` and the default
/// build stages `SSDIAG_PMXDRV` - both are invoked with the same `--safeboot-arm`.
#[cfg(feature = "throttlestop")]
const ACTIVE_SERVICE_NAME: &str = ts::SERVICE_NAME;
#[cfg(not(feature = "throttlestop"))]
const ACTIVE_SERVICE_NAME: &str = SERVICE_NAME;

/// Every service name this tool has ever used; disarm cleans all of them so a
/// machine armed with the other build is not left with residue.
fn known_service_names() -> Vec<&'static str> {
    let mut names = vec![ACTIVE_SERVICE_NAME];
    #[cfg(feature = "throttlestop")]
    names.push(SERVICE_NAME);
    #[cfg(not(feature = "throttlestop"))]
    names.push("SSDIAG_TS");
    names
}

/// Legacy (0.6.11) staged copy home - arm no longer writes there; only the
/// disarm path (and a cleanup sweep in arm) still look, so a state armed by
/// an older build gets fully removed instead of outliving its purpose.
fn armed_sys_path() -> std::path::PathBuf {
    let base = std::env::var_os("ProgramData")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("nv-uefi-unlocker").join("pmxdrv.sys")
}

fn safeboot_key_path(mode: &str) -> String {
    format!(r"{SAFEBOOT_BASE}\{mode}\{ACTIVE_SERVICE_NAME}")
}

fn safeboot_key_path_for(mode: &str, name: &str) -> String {
    format!(r"{SAFEBOOT_BASE}\{mode}\{name}")
}

/// True when the Minimal whitelist entry for any known service reads back as
/// "Service".
fn safeboot_armed() -> bool {
    known_service_names().iter().any(|name| {
        reg_value_string(
            HKEY_LOCAL_MACHINE,
            &safeboot_key_path_for("Minimal", name),
            ptr::null(),
        )
        .map(|v| v == "Service")
        .unwrap_or(false)
    })
}

/// One string value via RegGetValueW; value name NULL reads the default.
fn reg_value_string(hkey: isize, subkey: &str, value: *const u16) -> Option<String> {
    let sub_w = wide(subkey);
    let mut buf = [0u16; 512];
    let mut cb = (buf.len() * 2) as u32;
    let cr = unsafe {
        reg::RegGetValueW(
            hkey,
            sub_w.as_ptr(),
            value,
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut cb,
        )
    };
    if cr != 0 {
        return None;
    }
    let chars = (cb as usize / 2).min(buf.len());
    let s = String::from_utf16_lossy(&buf[..chars]);
    let s = s.trim_end_matches('\0').to_string();
    if s.is_empty() { None } else { Some(s) }
}

/// Create `SafeBoot\<mode>\<SERVICE_NAME>` with default value "Service" and
/// read it back - the read-back IS the verdict.
fn stage_safeboot_key(mode: &str) -> Result<(), String> {
    let path = safeboot_key_path(mode);
    let sub_w = wide(&path);
    let val_w = wide("Service");
    unsafe {
        let mut hk: isize = 0;
        let cr = reg::RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            sub_w.as_ptr(),
            0,
            ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            ptr::null(),
            &mut hk,
            ptr::null_mut(),
        );
        if cr != 0 {
            return Err(format!("RegCreateKey {path} failed: win32 {cr}"));
        }
        let cr = reg::RegSetValueExW(hk, ptr::null(), 0, REG_SZ, val_w.as_ptr(), (val_w.len() * 2) as u32);
        reg::RegCloseKey(hk);
        if cr != 0 {
            return Err(format!("RegSetValue {path} failed: win32 {cr}"));
        }
    }
    match reg_value_string(HKEY_LOCAL_MACHINE, &path, ptr::null()) {
        Some(v) if v == "Service" => Ok(()),
        other => Err(format!("{path} readback got {other:?}, want \"Service\"")),
    }
}

fn remove_safeboot_keys() -> Result<(), String> {
    for name in known_service_names() {
        for mode in SAFEBOOT_MODES {
            let path = safeboot_key_path_for(mode, name);
            let sub_w = wide(&path);
            let cr = unsafe { reg::RegDeleteTreeW(HKEY_LOCAL_MACHINE, sub_w.as_ptr()) };
            if cr != 0 && cr != ERROR_FILE_NOT_FOUND as i32 && cr != ERROR_PATH_NOT_FOUND as i32 {
                return Err(format!("RegDeleteTree {path} failed: win32 {cr}"));
            }
            if reg_value_string(HKEY_LOCAL_MACHINE, &path, ptr::null()).is_some() {
                return Err(format!("{path} still readable after delete"));
            }
        }
    }
    Ok(())
}

/// Write BOTH whitelist subkeys with their read-backs. This is the entire
/// arm: the check is name-based, so no binary and no service are staged - the
/// safe-mode run extracts to %TEMP% and builds the service exactly as a
/// normal-mode run does, and both die at exit (remove-when-done). The only
/// persistent artifact is the pair of registry keys.
fn stage_safeboot_keys() -> Result<(), String> {
    for mode in SAFEBOOT_MODES {
        stage_safeboot_key(mode)?;
    }
    Ok(())
}

/// `--safeboot-arm`: registry-only staging - write the two whitelist keys,
/// sweep any legacy (0.6.11) staged copy, then prove the vehicle with a real
/// deploy/start/verify round in NORMAL mode using the SAME temp layout a
/// safe-mode run will use. The proof's service and temp copy are removed by
/// the normal exit cleanup; the only thing left behind is the key pair.
fn safeboot_arm() -> i32 {
    println!("safeboot-arm: staging the probe driver for Safe Mode (v0.6.12)");
    println!("lifecycle: registry-only - no binary, no service; the driver copy exists only for the");
    println!("seconds of each probe run (safe mode included), deleted on exit as in normal mode");
    let mgr = unsafe { win::OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CREATE_SERVICE) };
    if mgr.is_null() {
        eprintln!("OpenSCManager failed (admin required): win32 {} - arm needs an elevated prompt", last_err());
        return 2;
    }
    unsafe { win::CloseServiceHandle(mgr) }; // only used as the admin probe
    if safeboot_armed() {
        println!("state: already armed - restaging (idempotent; verifies every piece)");
    }
    if let Err(e) = stage_safeboot_keys() {
        eprintln!("arm failed: {e}");
        return 1;
    }
    for mode in SAFEBOOT_MODES {
        println!("whitelist: {} = \"Service\" (readback ok)", safeboot_key_path(mode));
    }
    // legacy sweep: a 0.6.11 arm left a persistent copy + service behind;
    // neither is needed anymore, remove them on sight
    let legacy = armed_sys_path();
    if legacy.exists() {
        match std::fs::remove_file(&legacy) {
            Ok(()) => {
                if let Some(dir) = legacy.parent() {
                    let _ = std::fs::remove_dir(dir);
                }
                println!("legacy sweep: removed stale staged copy {}", legacy.display());
            }
            Err(e) => println!("legacy sweep: could not remove {} ({e}) - --safeboot-disarm will retry", legacy.display()),
        }
    }

    // proof round: the exact path a safe-mode run takes (temp extract ->
    // create service -> start -> device), so the user does not spend a
    // safe-mode boot on a vehicle this machine would refuse anyway
    println!("proof round: deploy -> start -> the {ACTIVE_SERVICE_NAME} device (temp layout; removed on exit)");
    let mut start_ok = true;
    match ensure_driver(None) {
        Ok(_) => println!("proof: driver started and the device opened (vehicle works on this machine)"),
        Err(e) => {
            println!("proof failed: {e}");
            println!("the whitelist keys stay staged (inert without the vehicle) - fix the cause or disarm");
            start_ok = false;
        }
    }

    println!();
    println!("ARMED. Safe Mode procedure:");
    println!("  1. reboot into Safe Mode (bcdedit /set {{current}} safeboot minimal; BitLocker may ask for the key)");
    println!("  2. elevated: ssdiag (no flags) - the whitelist lets the vehicle start; discovery +");
    println!("     CANARY/POWER readback run as usual, and the service/temp copy are removed on exit");
    println!("  3. back in NORMAL mode, elevated: ssdiag --safeboot-disarm (removes the two keys)");
    println!("NOTE: SafeBoot whitelist entries are a known persistence technique (T1112); managed/EDR");
    println!("      machines may alert on this registry write - same class as the event-7045 note.");
    if !start_ok {
        return 1;
    }
    0
}

/// `--safeboot-disarm`: remove everything the arm (or self-heal) staged, with
/// a read-back proving each piece is gone.
fn safeboot_disarm() -> i32 {
    println!("safeboot-disarm: removing the Safe Mode staging");
    if !safeboot_armed() {
        println!("state: no Minimal whitelist entry found - nothing (or already) disarmed");
    }
    let mut rc = 0;
    match remove_safeboot_keys() {
        Ok(()) => println!("whitelist: SafeBoot\\Minimal+Network entries removed (readback: absent)"),
        Err(e) => {
            eprintln!("{e}");
            rc = 1;
        }
    }
    unsafe {
        let mgr = win::OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CREATE_SERVICE);
        if mgr.is_null() {
            eprintln!("OpenSCManager failed (admin required): win32 {}", last_err());
            return 2;
        }
        let mut deleted: Vec<&'static str> = Vec::new();
        for name in known_service_names() {
            let name_w = wide(name);
            let svc = win::OpenServiceW(mgr, name_w.as_ptr(), SERVICE_ALL_ACCESS);
            if !svc.is_null() {
                let _ = service_stop_and_wait(svc);
                win::DeleteService(svc);
                win::CloseServiceHandle(svc);
                deleted.push(name);
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
        }
        win::CloseServiceHandle(mgr);
        // read back through fresh handles: each deleted service must now not open
        for name in deleted {
            let name_w = wide(name);
            let probe_mgr =
                win::OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CREATE_SERVICE);
            let gone = win::OpenServiceW(probe_mgr, name_w.as_ptr(), SERVICE_ALL_ACCESS);
            if !gone.is_null() {
                eprintln!("service {name} still opens after DeleteService - disarm incomplete");
                win::CloseServiceHandle(gone);
                rc = 1;
            } else {
                println!("service: {name} removed (readback: no longer opens)");
            }
            win::CloseServiceHandle(probe_mgr);
        }
    }
    let sys_path = armed_sys_path();
    match std::fs::remove_file(&sys_path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            eprintln!("remove {} failed: {e}", sys_path.display());
            rc = 1;
        }
    }
    if let Some(dir) = sys_path.parent() {
        let _ = std::fs::remove_dir(dir); // best effort; only complains below if the file lingered
    }
    if sys_path.exists() {
        eprintln!("{} still present - disarm incomplete", sys_path.display());
        rc = 1;
    } else {
        println!("file: {} removed (readback: absent)", sys_path.display());
    }
    if rc == 0 {
        println!("disarm complete - zero residue");
    }
    rc
}


// ---------------------------------------------------------------- BAR0 discovery

/// --select matcher: substring of the Win32 PnP DeviceID (e.g. "2704" or
/// "VEN_10DE&DEV_2704") or the common vendor:device shorthand "10de:2704"
/// (Windows IDs spell that as VEN_10DE&DEV_2704, so a raw colon substring
/// never matches).
fn gpu_id_matches_select(id: &str, select: &str) -> bool {
    let idu = id.to_ascii_uppercase();
    let sel = select.trim().to_ascii_uppercase();
    if sel.is_empty() {
        return false;
    }
    if idu.contains(&sel) {
        return true;
    }
    let Some((ven, dev)) = sel.split_once(':') else {
        return false;
    };
    let hex4 = |t: &str| t.len() == 4 && t.bytes().all(|b| b.is_ascii_hexdigit());
    if !(hex4(ven) && hex4(dev)) {
        return false;
    }
    idu.contains(&format!("VEN_{ven}")) && idu.contains(&format!("&DEV_{dev}"))
}

/// One NVIDIA PCI function and its MMIO ranges this boot.
struct Gpu {
    /// Win32_PnPEntity DeviceID (identifies the function; safe for --select).
    id: String,
    /// sorted (start, end) memory ranges
    ranges: Vec<(u64, u64)>,
    /// PCI (bus, device, function) from the PnP bus/address properties, with
    /// the LocationInfo string as fallback - None if neither parsed.
    bdf: Option<(u32, u32, u32)>,
    /// devnode the discovery walk landed on; the POWER section walks up from
    /// it to the root port (cfgmgr32 rather than an ECAM bridge scan).
    devinst: u32,
}

impl Gpu {
    /// BAR0 candidates, SMALLEST-SIZE first (BAR0 is 16 MiB << idx per
    /// straps; a ReBAR BAR1 can start at a lower address and must not win -
    /// 2026-10-28: address-min picked the 256 MiB BAR1 aperture). The
    /// caller walks the list and lets the PMC sanity read arbitrate.
    fn bar0_candidates(&self) -> Vec<u64> {
        let mut c: Vec<(u64, u64)> = self
            .ranges
            .iter()
            .copied()
            .filter(|(a, b)| b - a + 1 >= 0x100_0000)
            .collect();
        c.sort_by_key(|(a, b)| b - a + 1);
        c.into_iter().map(|(a, _)| a).collect()
    }
}

/// Discover the NVIDIA PCI functions' MMIO ranges from the OS itself.
/// Physical assignments change every boot (UEFI assigns one layout, Windows
/// re-assigns another) - a base remembered from any previous session is a
/// hazard, not a shortcut (2026-10-28: a stale UEFI-era address mapped a
/// foreign MMIO window and the first read hard-hung the machine).
fn discover_gpus() -> Result<(Vec<Gpu>, Vec<String>), String> {
    // Native CfgMgr32 walk (v0.6.1; was a powershell.exe spawn costing ~5 s
    // per run). Display-class filter keeps companion functions (audio/USB-C)
    // out; phantom (not-present) IDs fail CM_Locate_DevNodeW and drop out,
    // which is the same net filter the old "allocated resources" join had.
    // BusNumber/Address come from the devnode registry properties (the PCI
    // Address packs (device << 16) | function) with the LocationInformation
    // string as fallback - LocationInformation is NOT guaranteed to exist
    // (field-verified absent on one TU106 machine, where BusNumber was also
    // empty and the LocationInfo string saved the BDF), so every layer being
    // missing just means bdf stays None.
    const DISPLAY_CLASS: &str = "{4d36e968-e325-11ce-bfc1-08002be10318}";
    const VENDOR: &str = "VEN_10DE";
    unsafe {
        let filter = wide(DISPLAY_CLASS);
        let mut len = 0u32;
        let cr = cm::CM_Get_Device_ID_List_SizeW(
            &mut len,
            filter.as_ptr(),
            cm::CM_GETIDLIST_FILTER_CLASS,
        );
        if cr != cm::CR_SUCCESS {
            return Err(format!("device ID list size failed: CR_{cr:04x}"));
        }
        let mut buf = vec![0u16; len as usize];
        let cr = cm::CM_Get_Device_ID_ListW(
            filter.as_ptr(),
            buf.as_mut_ptr(),
            len,
            cm::CM_GETIDLIST_FILTER_CLASS,
        );
        if cr != cm::CR_SUCCESS {
            return Err(format!("device ID list failed: CR_{cr:04x}"));
        }

        let mut gpus: Vec<Gpu> = Vec::new();
        // Every dropped candidate plus why: an empty result is otherwise
        // indistinguishable between "no card", "not started" and "our query
        // is wrong", which is exactly the ambiguity issue #37 hit.
        let mut skipped: Vec<String> = Vec::new();
        // one NUL-terminated ID per entry, double NUL ends the list
        let mut rest: &[u16] = &buf;
        while let Some(nul) = rest.iter().position(|&c| c == 0) {
            let id_w = &rest[..nul];
            rest = &rest[nul + 1..];
            if id_w.is_empty() {
                break;
            }
            let id = String::from_utf16_lossy(id_w);
            if !id.to_uppercase().contains(VENDOR) {
                continue;
            }
            let mut id_mut = id_w.to_vec();
            id_mut.push(0);
            let mut devinst = 0u32;
            let cr = cm::CM_Locate_DevNodeW(&mut devinst, id_mut.as_mut_ptr(), 0);
            if cr != cm::CR_SUCCESS {
                skipped.push(format!("{id}: CM_Locate_DevNode CR_{cr:04x}"));
                continue;
            }

            // allocated (boot-assigned) hardware resources: walk every
            // descriptor, keep the memory ones. MEM_DES and MEM_LARGE_DES
            // share one layout {count u32, type u32, base u64, end u64, ...},
            // so a single parse covers 32-bit and >= 4 GiB descriptors alike.
            //
            // Priorities are tried in order because an unstarted device can
            // have no ALLOC config at all (safe mode); the first priority
            // that yields ranges wins.
            let mut ranges: Vec<(u64, u64)> = Vec::new();
            let mut conf_ret = cm::CR_SUCCESS;
            for prio in [
                cm::ALLOC_LOG_CONF,
                cm::BOOT_LOG_CONF,
                cm::FORCED_LOG_CONF,
                cm::OVERRIDE_LOG_CONF,
                cm::BASIC_LOG_CONF,
            ] {
                let mut logconf = 0usize;
                let cr = cm::CM_Get_First_Log_Conf(&mut logconf, devinst, prio);
                if cr != cm::CR_SUCCESS {
                    conf_ret = cr;
                    continue;
                }
                // one walk per memory descriptor type - CM_Get_Next_Res_Des takes
                // a concrete type on the first call (ResType_All is not accepted
                // there: CR_INVALID_RES_DES, field-verified) and the same type on
                // continuation; cur is only borrowed, never the logconf handle
                for want in [cm::RES_TYPE_MEM, cm::RES_TYPE_MEM_LARGE] {
                    let mut cur = logconf;
                    loop {
                        let mut rd = 0usize;
                        // the pResourceID out-param comes back 0 regardless of the
                        // requested type - and is unneeded: the walk is type-scoped
                        // by construction (first call + continuation both pass
                        // `want`)
                        let cr = cm::CM_Get_Next_Res_Des(
                            &mut rd,
                            cur,
                            want,
                            core::ptr::null_mut(),
                            0,
                        );
                        if cur != logconf {
                            cm::CM_Free_Res_Des_Handle(cur);
                        }
                        if cr != cm::CR_SUCCESS {
                            break; // NO_MORE_RES_DES ends the walk; anything else ends it too
                        }
                        cur = rd;
                        // one MEM_LARGE descriptor is 32 bytes; 256 is generous (the
                        // buffer is zero-filled, and a successful Mem descriptor read
                        // is >= 32 bytes by struct definition)
                        let mut data = [0u8; 256];
                        if cm::CM_Get_Res_Des_Data(rd, data.as_mut_ptr().cast(), 256, 0)
                            != cm::CR_SUCCESS
                        {
                            continue;
                        }
                        let base = u64::from_le_bytes(data[8..16].try_into().unwrap());
                        let end = u64::from_le_bytes(data[16..24].try_into().unwrap());
                        if base != 0 && end >= base {
                            ranges.push((base, end));
                        }
                    }
                }
                cm::CM_Free_Log_Conf_Handle(logconf);
                if !ranges.is_empty() {
                    break;
                }
            }
            // keep the node even without ranges: config-space recovery needs
            // the bdf, and a stopped device still has one
            if ranges.is_empty() {
                skipped.push(format!("{id}: no memory ranges (log conf CR_{conf_ret:04x})"));
            }
            ranges.sort();
            ranges.dedup();

            let bus = cm_dword(devinst, cm::CM_DRP_BUSNUMBER);
            let addr = cm_dword(devinst, cm::CM_DRP_ADDRESS);
            let loc = cm_string(devinst, cm::CM_DRP_LOCATION_INFORMATION);
            let bdf = match (bus, addr) {
                (Some(b), Some(a)) if b <= 0xFF => {
                    let d = (a >> 16) & 0x1F;
                    let fn_ = a & 0xF;
                    if fn_ <= 7 { Some((b, d, fn_)) } else { None }
                }
                _ => None,
            };
            let bdf = bdf.or_else(|| loc.as_deref().and_then(bdf_from_location));
            gpus.push(Gpu { id, ranges, bdf, devinst });
        }
        // deterministic order (the old CIM join had no ordering guarantee)
        gpus.sort_by(|x, y| x.id.cmp(&y.id));
        Ok((gpus, skipped))
    }
}

/// One DWORD devnode registry property; None when absent or another type.
fn cm_dword(devinst: u32, prop: u32) -> Option<u32> {
    let mut v = 0u32;
    let mut len = 4u32;
    let cr = unsafe {
        cm::CM_Get_DevNode_Registry_PropertyW(
            devinst,
            prop,
            core::ptr::null_mut(),
            (&mut v as *mut u32).cast(),
            &mut len,
            0,
        )
    };
    if cr == cm::CR_SUCCESS && len == 4 {
        Some(v)
    } else {
        None
    }
}

/// One string devnode registry property; None when absent or empty.
fn cm_string(devinst: u32, prop: u32) -> Option<String> {
    let mut buf = [0u16; 512];
    let mut len = (buf.len() * 2) as u32;
    let cr = unsafe {
        cm::CM_Get_DevNode_Registry_PropertyW(
            devinst,
            prop,
            core::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
            0,
        )
    };
    if cr != cm::CR_SUCCESS || len < 2 {
        return None;
    }
    let chars = (len as usize / 2).min(buf.len());
    let s = String::from_utf16_lossy(&buf[..chars]);
    let s = s.trim_end_matches('\0').trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

// ---------------------------------------------------------------- config-space ReBAR (ECAM)

const ACPI_PROVIDER: u32 = 0x4143_5049; // 'ACPI'
const MCFG_TABLE: u32 = 0x4746_434D; // 'MCFG'
const SDEV_TABLE: u32 = 0x5645_4453; // 'SDEV'

/// Parse the device ID (DID) hex out of a PCI DeviceID string
/// ("PCI\VEN_10DE&DEV_2504&..." -> 0x2504).
fn dev_id_from(instance: &str) -> Option<u16> {
    let i = instance.to_uppercase().find("&DEV_")? + 5;
    u16::from_str_radix(instance.get(i..i + 4)?, 16).ok()
}

/// bus/device/function out of the registry LocationInformation
/// ("PCI bus 1, device 0, function 0" - the format string keeps the
/// bus/device/function argument order across UI languages, so the first
/// three integer runs are taken positionally).
fn bdf_from_location(loc: &str) -> Option<(u32, u32, u32)> {
    let mut nums: Vec<u32> = Vec::new();
    let mut cur: Option<u32> = None;
    for ch in loc.chars() {
        if ch.is_ascii_digit() {
            let v = cur.unwrap_or(0);
            cur = if v > 10_000 { None } else { Some(v * 10 + (ch as u32 - '0' as u32)) };
        } else if let Some(v) = cur.take() {
            nums.push(v);
        }
    }
    if let Some(v) = cur.take() {
        nums.push(v);
    }
    if nums.len() < 3 {
        return None;
    }
    let (bus, dev, func) = (nums[0], nums[1], nums[2]);
    if bus > 0xFF || dev > 0x1F || func > 0x7 {
        return None;
    }
    Some((bus, dev, func))
}

/// Parse an MCFG table buffer and return the first valid ECAM base for
/// segment 0 covering `bus`. Mirrors the loader's validation: table length
/// within ACPI bounds, rangeless start <= end, base >= 0x1000 and 1 MiB
/// aligned. Returns None on malformed metadata instead of mapping a bogus
/// address through a driver.
fn parse_mcfg_base(buf: &[u8], bus: u32) -> Option<u64> {
    if buf.len() < 44 {
        return None;
    }
    let len = u32::from_le_bytes(buf[4..8].try_into().ok()?) as usize;
    if !(44..=1024 * 1024).contains(&len) || len > buf.len() {
        return None;
    }
    let mut off = 44;
    while off + 16 <= len {
        let base = u64::from_le_bytes(buf[off..off + 8].try_into().ok()?);
        let seg = u16::from_le_bytes(buf[off + 8..off + 10].try_into().ok()?);
        let (sb, eb) = (buf[off + 10], buf[off + 11]);
        if seg == 0
            && sb <= eb
            && bus >= sb as u32
            && bus <= eb as u32
            && base >= 0x1000
            && base & 0xf_ffff == 0
        {
            return Some(base);
        }
        off += 16;
    }
    None
}

/// MCFG base address for segment 0 covering `bus`, or None (no MMCONFIG).
fn mcfg_base_for(bus: u32) -> Option<u64> {
    let need = unsafe {
        win::GetSystemFirmwareTable(ACPI_PROVIDER, MCFG_TABLE, core::ptr::null_mut(), 0)
    };
    if need == 0 {
        return None;
    }
    let mut buf = vec![0u8; need as usize];
    let got = unsafe {
        win::GetSystemFirmwareTable(ACPI_PROVIDER, MCFG_TABLE, buf.as_mut_ptr(), need)
    };
    if got == 0 || got as usize > buf.len() {
        return None;
    }
    parse_mcfg_base(&buf[..got as usize], bus)
}

// ------------------------------------------------- platform window (Stage A mirror)

/// One ECAM page for a PCI function (read-only). None when the bus has no
/// MCFG/MMCONFIG window or the page answers no device.
fn ecam_page<'a>(drv: &'a dyn Phys, (bus, dev, func): (u32, u32, u32)) -> Option<PhysWindow<'a>> {
    let mcfg = mcfg_base_for(bus)?;
    let ecam = mcfg + ((bus as u64) << 20) + ((dev as u64) << 15) + ((func as u64) << 12);
    let win = drv.map_physical(ecam, 1).ok()?;
    let id = win.read32(0);
    let vid = id & 0xffff;
    if vid == 0xffff || vid == 0 {
        return None;
    }
    Some(win)
}

/// Bridge memory windows (config 0x20/0x22 and 0x24/0x26/0x28/0x2c), as
/// inclusive ranges. A disabled window (base field 0xfff0) or a sub-1MiB /
/// inverted range is None - the same shape the loader's platform.rs reads.
fn bridge_windows(w: &PhysWindow<'_>) -> (Option<(u64, u64)>, Option<(u64, u64)>) {
    // The low nibble of 0x24/0x26 is the 64-bit-support flag, never
    // address - the old manual decode OR'd it in and shifted every 64-bit
    // window up by 4 GiB (Z170-A root port printed [0x2100000000, ...]
    // instead of [0x2000000000, ...]). Shared decode in reswin::bridge.
    let mem = w.read32(0x20);
    let pref = w.read32(0x24);
    let np = reswin::bridge::mem_window(
        (mem & 0xffff) as u16,
        (mem >> 16) as u16,
    )
    .map(|x| (x.start, x.end));
    let pf = reswin::bridge::prefetch_window(
        (pref & 0xffff) as u16,
        (pref >> 16) as u16,
        w.read32(0x28),
        w.read32(0x2c),
    )
    .map(|x| (x.start, x.end));
    (np, pf)
}

// ------------------------------------------------------------ FPB (cap 0x15)
//
// Intel Barlow Ridge USB4/TB5 bridges implement PCI Flattening Portal Bridge
// (cap 0x15). Windows pci.sys clears the FPB routing vectors on PnP disable,
// so a GPU behind the bridge loses BAR0 decode even after the endpoint CMD
// MEM+BME bits are restored (issue #522). These helpers snapshot the vectors
// through FPBVAC/FPBVAD before disable and restore only changed entries after
// disable, with read-back verification.

#[derive(Clone, Debug, PartialEq, Eq)]
struct FpbVectorEntry {
    select: u8,
    offset: u8,
    value: u32,
}

#[derive(Clone, Debug)]
struct FpbBridgeSnapshot {
    bdf: (u32, u32, u32),
    id: u32,
    cap_off: u32,
    caps: u32,
    vac: u32,
    vectors: Vec<FpbVectorEntry>,
}

/// DWORD offsets to snapshot/restore for the supported FPB vector mechanisms.
/// Cap bits 0..2 enable RID / MEM Low / MEM High (bits 3..7 are NumSecDev and
/// do not size the vector tables); their size codes (bits 8..10, 16..18,
/// 24..26) are 0..=5 => 256 bits..8 Kbit (8..=256 DWORDs).
fn fpb_vector_plan(caps: u32) -> Result<Vec<(u8, u8)>, String> {
    let mut out = Vec::new();
    for select in 0u8..=2 {
        if caps & (1 << select) == 0 {
            continue;
        }
        let code = (caps >> (8 + 8 * select as u32)) & 0x7;
        if code > 5 {
            return Err(format!(
                "FPB select {select} advertises reserved vector size code {code} (caps={caps:#010x})"
            ));
        }
        let dwords = 8u32 << code;
        for offset in 0..dwords {
            out.push((select, offset as u8));
        }
    }
    Ok(out)
}

/// FPBVAC value: preserve reserved bits, set VectorSelect [15:14] and
/// VectorAccessOffset [7:0].
fn fpb_vac_select(vac: u32, select: u8, offset: u8) -> u32 {
    (vac & !0x0000_c0ff) | (((select as u32) & 0x3) << 14) | (offset as u32)
}

fn fpb_capture_on(
    bdf: (u32, u32, u32),
    cap_off: u32,
    rd: &dyn Fn(u32) -> u32,
    wr: &dyn Fn(u32, u32),
) -> Result<Option<FpbBridgeSnapshot>, String> {
    if cap_off + 0x24 > 0x100 {
        return Err(format!(
            "FPB cap at {cap_off:#x} does not fit in standard config space"
        ));
    }
    if rd(cap_off) & 0xff != 0x15 {
        return Err(format!("FPB cap signature mismatch at {cap_off:#x}"));
    }
    let caps = rd(cap_off + 0x04);
    let plan = fpb_vector_plan(caps)?;
    if plan.is_empty() {
        return Ok(None);
    }
    let vac_orig = rd(cap_off + 0x1c);
    let mut vectors = Vec::with_capacity(plan.len());
    let mut err: Option<String> = None;
    for (select, offset) in plan {
        let want = fpb_vac_select(vac_orig, select, offset);
        wr(cap_off + 0x1c, want);
        let vac_rb = rd(cap_off + 0x1c);
        if (vac_rb & 0x0000_c0ff) != (want & 0x0000_c0ff) {
            err = Some(format!(
                "FPB VAC select {select}/{offset} write {want:#010x} readback {vac_rb:#010x}"
            ));
            break;
        }
        vectors.push(FpbVectorEntry {
            select,
            offset,
            value: rd(cap_off + 0x20),
        });
    }
    wr(cap_off + 0x1c, vac_orig);
    let vac_back = rd(cap_off + 0x1c);
    if let Some(e) = err {
        return Err(e);
    }
    if vac_back != vac_orig {
        return Err(format!(
            "FPB VAC restore {vac_orig:#010x} readback {vac_back:#010x}"
        ));
    }
    Ok(Some(FpbBridgeSnapshot {
        bdf,
        id: rd(0),
        cap_off,
        caps,
        vac: vac_orig,
        vectors,
    }))
}

fn fpb_restore_on(
    snap: &FpbBridgeSnapshot,
    rd: &dyn Fn(u32) -> u32,
    wr: &dyn Fn(u32, u32),
    lines: &mut Vec<String>,
) -> Result<(), String> {
    let id = rd(0);
    if id != snap.id {
        return Err(format!(
            "config ID changed {:#010x} -> {:#010x}",
            snap.id, id
        ));
    }
    if rd(snap.cap_off) & 0xff != 0x15 {
        return Err(format!("FPB cap missing at {:#x}", snap.cap_off));
    }
    let caps_now = rd(snap.cap_off + 0x04);
    if caps_now != snap.caps {
        return Err(format!(
            "FPB capabilities changed {:#010x} -> {:#010x}",
            snap.caps, caps_now
        ));
    }
    let vac_now = rd(snap.cap_off + 0x1c);
    let mut changed = 0usize;
    for v in &snap.vectors {
        let want = fpb_vac_select(vac_now, v.select, v.offset);
        wr(snap.cap_off + 0x1c, want);
        let vac_rb = rd(snap.cap_off + 0x1c);
        if (vac_rb & 0x0000_c0ff) != (want & 0x0000_c0ff) {
            return Err(format!(
                "FPB VAC select {}/{} write {want:#010x} readback {vac_rb:#010x}",
                v.select, v.offset
            ));
        }
        let cur = rd(snap.cap_off + 0x20);
        if cur == v.value {
            continue;
        }
        wr(snap.cap_off + 0x20, v.value);
        let rb = rd(snap.cap_off + 0x20);
        if rb != v.value {
            return Err(format!(
                "FPB vector select={} offset={} restore {:#010x} -> {:#010x} readback {:#010x}",
                v.select, v.offset, cur, v.value, rb
            ));
        }
        lines.push(format!(
            "ECAM-FPB-RESTORE upstream {} cap@{:#x} sel={:#x}: {:#010x} -> {:#010x} (rb={:#010x})",
            bdf_str(snap.bdf),
            snap.cap_off,
            want,
            cur,
            v.value,
            rb
        ));
        changed += 1;
    }
    wr(snap.cap_off + 0x1c, snap.vac);
    let vac_rb = rd(snap.cap_off + 0x1c);
    if vac_rb != snap.vac {
        return Err(format!(
            "FPB VAC restore {:#010x} readback {vac_rb:#010x}",
            snap.vac
        ));
    }
    if changed == 0 {
        lines.push(format!(
            "ECAM-FPB: upstream {} cap@{:#x} vectors unchanged (0 restored; VAC {:#010x})",
            bdf_str(snap.bdf),
            snap.cap_off,
            snap.vac
        ));
    } else {
        lines.push(format!(
            "ECAM-FPB-RESTORE upstream {} cap@{:#x}: {changed} vector dword(s) restored; VAC {vac_now:#010x} -> {:#010x} (rb {vac_rb:#010x})",
            bdf_str(snap.bdf),
            snap.cap_off,
            snap.vac
        ));
    }
    Ok(())
}

/// Snapshot FPB vectors on every PCIe bridge above the GPU. Call before a
/// PnP disable that can clear routing vectors (issue #522). Non-FPB parents
/// and unreadable ancestors are skipped; an FPB bridge whose vectors cannot
/// be read/restored fails closed.
fn capture_parent_fpb_snapshots(
    drv: &dyn Phys,
    devinst: u32,
) -> Result<Vec<FpbBridgeSnapshot>, String> {
    let mut out = Vec::new();
    for pbdf in parent_chain_bdfs(devinst) {
        let pwin = match ecam_config_window(drv, pbdf) {
            Ok(w) => w,
            Err(_) => continue,
        };
        let prd = |off: u32| pwin.read32(off);
        let pwr = |off: u32, v: u32| pwin.write32(off, v);
        let pcfg = read_pci_cfg_view(pbdf, &prd);
        if pcfg.id == 0xffff_ffff || pcfg.id == 0 || (pcfg.id & 0xffff) == 0xffff {
            continue;
        }
        if !pcfg.is_bridge() {
            break;
        }
        let Some(cap_off) = find_cap_by_id(&prd, 0x15) else {
            continue;
        };
        if let Some(snap) = fpb_capture_on(pbdf, cap_off, &prd, &pwr)? {
            let nonzero = snap.vectors.iter().filter(|v| v.value != 0).count();
            println!(
                "  FPB-SNAPSHOT upstream {} cap@{:#x} caps={:#010x}: {} vector dword(s), {} nonzero",
                bdf_str(pbdf),
                cap_off,
                snap.caps,
                snap.vectors.len(),
                nonzero
            );
            out.push(snap);
        }
    }
    Ok(out)
}

/// True when a devnode instance ID belongs to the PCI bus enumerator.
/// ACPI root-bridge / HAL ancestors can expose `CM_DRP_BUSNUMBER` and
/// `CM_DRP_ADDRESS` with non-BDF meanings; issue #492 showed that turning
/// those into raw ECAM reads can lock an older root complex (X79).
fn pci_ancestor_id(id: &str) -> bool {
    id.len() >= 4 && id[..4].eq_ignore_ascii_case("PCI\\")
}

/// Decode a PCI devnode's `(CM_DRP_BUSNUMBER, CM_DRP_ADDRESS)` pair.
/// Windows encodes the PCI address as `(device << 16) | function`; any bit
/// outside those fields is not a PCI function address and is refused rather
/// than probed through ECAM.
fn pci_bdf_from_props(bus: Option<u32>, addr: Option<u32>) -> Option<(u32, u32, u32)> {
    let (b, a) = (bus?, addr?);
    if b > 0xff || a & !0x001f_0007 != 0 {
        return None;
    }
    Some((b, (a >> 16) & 0x1f, a & 0x7))
}

/// PCI parent devnode chain's BDFs, nearest first (CM_Get_Parent, same walk
/// print_power_state uses for the root port). Stops at the first non-PCI
/// ancestor instead of treating ACPI root-complex/HAL nodes as PCI functions.
fn parent_chain_bdfs(devinst: u32) -> Vec<(u32, u32, u32)> {
    let mut out = Vec::new();
    let mut cur = devinst;
    for _ in 0..16 {
        let mut parent = 0u32;
        if unsafe { cm::CM_Get_Parent(&mut parent, cur, 0) } != cm::CR_SUCCESS {
            break;
        }
        let Some(id) = cm_device_id(parent) else { break };
        if !pci_ancestor_id(&id) {
            break;
        }
        let Some(bdf) = pci_bdf_from_props(
            cm_dword(parent, cm::CM_DRP_BUSNUMBER),
            cm_dword(parent, cm::CM_DRP_ADDRESS),
        ) else {
            break;
        };
        out.push(bdf);
        cur = parent;
    }
    out
}

// ------------------------------------------------------- ECAM config diagnostics / rescue
//
// Issue #472 (AD107 28a1 hybrid laptop): after `pnputil /disable-device`
// Windows clears the endpoint's PCI Command MEM/BME bits while PMCSR stays D0,
// the link stays up, BAR0 keeps its address and ECAM remains readable. Every
// BAR0 read then returns 0xffffffff although the pmxdrv mapping is intact.
// Writing CMD |= MEM|BME back over ECAM revives the existing mapping and made
// the OVR race succeed. The helpers below make that classification default
// output and perform the restore automatically whenever a PnP-disabled card's
// BAR0 reads degenerate (all-ones/all-zero). They only use standard PCI config
// space; no model-specific addresses.

fn bdf_str((bus, dev, func): (u32, u32, u32)) -> String {
    format!("{bus:02x}:{dev:02x}.{func}")
}

fn find_cap_by_id(rd: &dyn Fn(u32) -> u32, want: u8) -> Option<u32> {
    let mut p = (rd(0x34) & 0xfc) as u32;
    for _ in 0..48 {
        if p == 0 || p > 0xfc || p + 4 > 0x100 {
            break;
        }
        let hdr = rd(p);
        if hdr == 0xffff_ffff {
            break;
        }
        if (hdr & 0xff) as u8 == want {
            return Some(p);
        }
        p = (hdr >> 8) & 0xfc;
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PciCfgView {
    bdf: (u32, u32, u32),
    id: u32,
    cmd: u16,
    status: u16,
    class_rev: u32,
    bar0_lo: u32,
    bar0_hi: u32,
    bar0_is64: bool,
    pmcsr: Option<u16>,
    lnkctl: Option<u16>,
    lnksta: Option<u16>,
}

impl PciCfgView {
    fn bar0_base(&self) -> u64 {
        ((self.bar0_lo & !0xf) as u64) | ((self.bar0_hi as u64) << 32)
    }
    fn has_mem_bme(&self) -> bool {
        self.cmd & 0x6 == 0x6
    }
    fn pm_is_d0(&self) -> bool {
        self.pmcsr.map_or(true, |v| v & 0x3 == 0)
    }
    fn is_bridge(&self) -> bool {
        ((self.class_rev >> 16) & 0xffff) == 0x0604
    }
}

fn read_pci_cfg_view(bdf: (u32, u32, u32), rd: &dyn Fn(u32) -> u32) -> PciCfgView {
    let id = rd(0);
    let cs = rd(0x04);
    let class_rev = rd(0x08);
    let bar0_lo = rd(0x10);
    let bar0_is64 = (bar0_lo & 0x1) == 0 && ((bar0_lo >> 1) & 0x3) == 0x2;
    let bar0_hi = if bar0_is64 { rd(0x14) } else { 0 };
    let pmcsr = find_cap_by_id(rd, 0x01).map(|p| (rd(p + 4) & 0xffff) as u16);
    let (lnkctl, lnksta) = match find_pcie_cap_off(rd) {
        Some(p) => {
            let v = rd(p + 0x10);
            (Some((v & 0xffff) as u16), Some((v >> 16) as u16))
        }
        None => (None, None),
    };
    PciCfgView {
        bdf,
        id,
        cmd: (cs & 0xffff) as u16,
        status: (cs >> 16) as u16,
        class_rev,
        bar0_lo,
        bar0_hi,
        bar0_is64,
        pmcsr,
        lnkctl,
        lnksta,
    }
}

fn pmcsr_state_desc(raw: u16) -> String {
    let state = match raw & 0x3 {
        0 => "D0",
        1 => "D1",
        2 => "D2",
        _ => "D3hot",
    };
    if raw & 0x8 != 0 {
        format!("{state},NSR=1")
    } else {
        format!("{state},NSR=0")
    }
}

fn pci_cfg_desc(v: &PciCfgView) -> String {
    let bar0 = if v.bar0_is64 {
        format!("BAR0={:#010x}/{:#010x}", v.bar0_lo, v.bar0_hi)
    } else {
        format!("BAR0={:#010x}(32b)", v.bar0_lo)
    };
    let mut s = format!(
        "{} ID={:#010x} CMD={:#06x}(MEM={} BME={}) STA={:#06x} CLASS={:#06x} {bar0}",
        bdf_str(v.bdf),
        v.id,
        v.cmd,
        (v.cmd >> 1) & 1,
        (v.cmd >> 2) & 1,
        v.status,
        (v.class_rev >> 16) & 0xffff,
    );
    match v.pmcsr {
        Some(raw) => s.push_str(&format!(" PMCSR={:#06x}({})", raw, pmcsr_state_desc(raw))),
        None => s.push_str(" PMCSR=none"),
    }
    if let (Some(c), Some(st)) = (v.lnkctl, v.lnksta) {
        s.push_str(&format!(" LnkCtl={c:#06x} LnkSta={st:#06x}"));
    }
    s
}

fn ecam_config_window<'a>(
    drv: &'a dyn Phys,
    (bus, dev, func): (u32, u32, u32),
) -> Result<PhysWindow<'a>, String> {
    let mcfg = mcfg_base_for(bus)
        .ok_or_else(|| format!("no MCFG/ECAM range covers PCI bus {bus}"))?;
    let ecam = mcfg + ((bus as u64) << 20) + ((dev as u64) << 15) + ((func as u64) << 12);
    drv.map_physical(ecam, 1)
        .map_err(|e| format!("map ECAM page {bus:02x}:{dev:02x}.{func} failed: {e}"))
}

fn read_pci_cfg_ecam(drv: &dyn Phys, bdf: (u32, u32, u32)) -> Result<PciCfgView, String> {
    let win = ecam_config_window(drv, bdf)?;
    let rd = |off: u32| win.read32(off);
    let v = read_pci_cfg_view(bdf, &rd);
    if v.id == 0xffff_ffff || v.id == 0 || (v.id & 0xffff) == 0xffff {
        return Err(format!(
            "ECAM config reads ID={:#010x} at {} - link down, power-gated, or device absent",
            v.id,
            bdf_str(bdf)
        ));
    }
    Ok(v)
}

/// Default ECAM diagnostic block for one card: endpoint config state plus the
/// upstream bridge chain (stopping after the first bridge whose class is not a
/// PCI-to-PCI bridge). Always printed by unlock flows so BAR0 teardown class
/// (CMD decode vs D3hot vs link/power) is visible without a special flag.
fn print_ecam_dump(drv: &dyn Phys, g: &Gpu, label: &str) {
    let Some(bdf) = g.bdf else {
        println!(
            "  ECAM[{label}] {}: GPU BDF unknown - ECAM config unavailable",
            g.id
        );
        return;
    };
    match read_pci_cfg_ecam(drv, bdf) {
        Ok(v) => println!("  ECAM[{label}] {}", pci_cfg_desc(&v)),
        Err(e) => {
            println!("  ECAM[{label}] {}: {e}", bdf_str(bdf));
            return;
        }
    }
    for pbdf in parent_chain_bdfs(g.devinst) {
        match read_pci_cfg_ecam(drv, pbdf) {
            Ok(v) => {
                let bridge = v.is_bridge();
                println!("  ECAM[{label}] upstream {}", pci_cfg_desc(&v));
                if !bridge {
                    break;
                }
            }
            Err(e) => {
                println!(
                    "  ECAM[{label}] upstream {}: {e} (chain walk stopped)",
                    bdf_str(pbdf)
                );
                break;
            }
        }
    }
}

struct EcamRescueReport {
    lines: Vec<String>,
    error: Option<String>,
}

impl EcamRescueReport {
    fn fail(reason: impl Into<String>, lines: Vec<String>) -> Self {
        Self {
            lines,
            error: Some(reason.into()),
        }
    }
}

fn layer_covers(win: Option<(u64, u64)>, start: u64, end: u64) -> bool {
    win.map_or(false, |(lo, hi)| lo <= start && end <= hi)
}

/// Restore PMCSR=D0 (if needed), BAR0=expected_bar0 (if missing/moved) and
/// PCI CMD MEM+BME on one function's config page. Pure over rd/wr so tests can
/// drive a fake config space.
fn rescue_pci_config_io(
    bdf: (u32, u32, u32),
    rd: &dyn Fn(u32) -> u32,
    wr: &dyn Fn(u32, u32),
    expected_bar0: u64,
    expected_did: Option<u16>,
    lines: &mut Vec<String>,
) -> Result<PciCfgView, String> {
    let before = read_pci_cfg_view(bdf, rd);
    if before.id == 0xffff_ffff || before.id == 0 || (before.id & 0xffff) == 0xffff {
        return Err(format!(
            "ECAM config unreadable (ID={:#010x}) - link down, power-gated, or device absent; cannot restore MEM decode",
            before.id
        ));
    }
    if before.id & 0xffff != 0x10de {
        return Err(format!(
            "ECAM config ID={:#010x} at {} is not an NVIDIA function - refusing to write",
            before.id,
            bdf_str(bdf)
        ));
    }
    if let Some(did) = expected_did {
        let got = ((before.id >> 16) & 0xffff) as u16;
        if got != did {
            return Err(format!(
                "ECAM config ID {} = 10de:{got:04x} does not match target 10de:{did:04x} - refusing to write",
                bdf_str(bdf)
            ));
        }
    }
    lines.push(format!(
        "ECAM-RESCUE target {} before: {}",
        bdf_str(bdf),
        pci_cfg_desc(&before)
    ));

    // 1. PMCSR -> D0 when the device is in D1/D2/D3hot but ECAM is reachable.
    if let Some(p) = find_cap_by_id(rd, 0x01) {
        let raw = rd(p + 4);
        let ps = raw & 0x3;
        if ps != 0 {
            wr(p + 4, raw & !0x3);
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(200);
            let mut rb;
            loop {
                rb = rd(p + 4);
                if rb & 0x3 == 0 || std::time::Instant::now() >= deadline {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            if rb & 0x3 != 0 {
                return Err(format!(
                    "PMCSR power-state write D{} -> D0 did not take (raw {:#06x} -> {:#06x}); device may be D3cold/power-gated",
                    ps,
                    raw & 0xffff,
                    rb & 0xffff
                ));
            }
            lines.push(format!(
                "ECAM-RESCUE PMCSR power state D{} -> D0 (raw {:#06x} -> {:#06x})",
                ps,
                raw & 0xffff,
                rb & 0xffff
            ));
        } else {
            lines.push(format!(
                "ECAM-RESCUE PMCSR already D0 (raw {:#06x})",
                raw & 0xffff
            ));
        }
    } else {
        lines.push("ECAM-RESCUE no PM capability found (cannot wake PMCSR)".to_string());
    }

    let cur = read_pci_cfg_view(bdf, rd);
    let target = if expected_bar0 != 0 {
        expected_bar0
    } else {
        cur.bar0_base()
    };
    if target == 0 || target & 0xf != 0 {
        return Err(format!(
            "no valid BAR0 base to restore (mapped/expected {:#x}, config BAR0={:#010x}/{:#010x})",
            expected_bar0, cur.bar0_lo, cur.bar0_hi
        ));
    }
    let is64 = cur.bar0_is64 || target > 0xffff_ffff;
    let cur_base = cur.bar0_base();
    if cur_base != target {
        // Drop MEM decode while rewriting BAR0 so the device cannot decode a
        // half-written address; never touch the status half-word.
        let cmd_now = (rd(0x04) & 0xffff) as u16;
        if cmd_now & 0x2 != 0 {
            wr(0x04, (cmd_now & !0x2) as u32);
        }
        let lo = (target as u32 & !0xf) | (cur.bar0_lo & 0xf);
        let hi = (target >> 32) as u32;
        wr(0x10, lo);
        if is64 {
            wr(0x14, hi);
        }
        let rb_lo = rd(0x10);
        let rb_hi = if is64 { rd(0x14) } else { 0 };
        let rb_base = ((rb_lo & !0xf) as u64) | ((rb_hi as u64) << 32);
        if rb_base != target {
            return Err(format!(
                "BAR0 register restore {:#x} -> {:#x} did not stick (readback {:#x})",
                cur_base, target, rb_base
            ));
        }
        lines.push(format!(
            "ECAM-RESCUE BAR0 register restored {:#x} -> {:#x} (64-bit={})",
            cur_base, target, is64
        ));
    } else {
        lines.push(format!("ECAM-RESCUE BAR0 register already {:#x}", cur_base));
    }

    // 2. PCI Command: MEM decode + BME back on, preserving the other command
    //    bits. The upper status word is written as 0 so RW1C bits are not
    //    cleared by write-1 semantics.
    let cmd = (rd(0x04) & 0xffff) as u16;
    if cmd & 0x6 != 0x6 {
        let want = (cmd | 0x6) as u32;
        wr(0x04, want);
        let rb = (rd(0x04) & 0xffff) as u16;
        if rb & 0x6 != 0x6 {
            return Err(format!(
                "PCI CMD write {cmd:#06x} -> {:#06x} did not stick (readback {rb:#06x})",
                cmd | 0x6
            ));
        }
        lines.push(format!(
            "ECAM-RESCUE endpoint CMD {cmd:#06x} -> {rb:#06x} (MEM+BME enabled)"
        ));
    } else {
        lines.push(format!(
            "ECAM-RESCUE endpoint CMD {cmd:#06x} already has MEM+BME"
        ));
    }

    let after = read_pci_cfg_view(bdf, rd);
    let mut why = Vec::new();
    if !after.has_mem_bme() {
        why.push(format!("CMD={:#06x} lacks MEM+BME", after.cmd));
    }
    if after.bar0_base() != target {
        why.push(format!(
            "BAR0={:#x} != expected {:#x}",
            after.bar0_base(),
            target
        ));
    }
    if !after.pm_is_d0() {
        why.push(format!(
            "PMCSR={:#06x} not D0",
            after.pmcsr.unwrap_or(0)
        ));
    }
    if !why.is_empty() {
        return Err(format!(
            "endpoint config readback mismatch after rescue: {}",
            why.join("; ")
        ));
    }
    lines.push(format!(
        "ECAM-RESCUE target {} after: {}",
        bdf_str(bdf),
        pci_cfg_desc(&after)
    ));
    Ok(after)
}

/// Restore MEM decode on a disabled GPU through ECAM: endpoint PMCSR/BAR0/CMD
/// first, then upstream PCIe bridge command bits and window coverage. Only the
/// target's own function and its 0x0604 bridge ancestors are ever written.
fn ecam_rescue_card(
    drv: &dyn Phys,
    g: &Gpu,
    expected_bar0: u64,
    fpb_snapshots: &[FpbBridgeSnapshot],
) -> EcamRescueReport {
    let mut lines = Vec::new();
    let Some(bdf) = g.bdf else {
        return EcamRescueReport::fail(
            "GPU BDF unknown (PnP location missing); cannot address the ECAM config page",
            lines,
        );
    };
    let win = match ecam_config_window(drv, bdf) {
        Ok(w) => w,
        Err(e) => return EcamRescueReport::fail(e, lines),
    };
    let rd = |off: u32| win.read32(off);
    let wr = |off: u32, v: u32| win.write32(off, v);
    let did = dev_id_from(&g.id);
    let after_endpoint = match rescue_pci_config_io(bdf, &rd, &wr, expected_bar0, did, &mut lines) {
        Ok(v) => v,
        Err(e) => {
            return EcamRescueReport {
                lines,
                error: Some(e),
            }
        }
    };
    let target = after_endpoint.bar0_base();
    let end = target.saturating_add((OVR_BAR0_PAGES as u64) * 4096 - 1);
    let mut parent_error: Option<String> = None;
    for pbdf in parent_chain_bdfs(g.devinst) {
        let pwin = match ecam_config_window(drv, pbdf) {
            Ok(w) => w,
            Err(e) => {
                parent_error = Some(format!("upstream {} unreadable: {e}", bdf_str(pbdf)));
                break;
            }
        };
        let prd = |off: u32| pwin.read32(off);
        let pwr = |off: u32, v: u32| pwin.write32(off, v);
        let pcfg = read_pci_cfg_view(pbdf, &prd);
        if pcfg.id == 0xffff_ffff || pcfg.id == 0 || (pcfg.id & 0xffff) == 0xffff {
            parent_error = Some(format!(
                "upstream {} config unreadable (ID={:#010x})",
                bdf_str(pbdf),
                pcfg.id
            ));
            break;
        }
        if !pcfg.is_bridge() {
            break; // host bridge / non-bridge parent
        }
        if !pcfg.has_mem_bme() {
            pwin.write32(0x04, (pcfg.cmd | 0x6) as u32);
            let rb = (prd(0x04) & 0xffff) as u16;
            if rb & 0x6 != 0x6 {
                parent_error = Some(format!(
                    "upstream {} CMD {:#06x} -> {:#06x} did not stick (readback {rb:#06x})",
                    bdf_str(pbdf),
                    pcfg.cmd,
                    pcfg.cmd | 0x6
                ));
                break;
            }
            lines.push(format!(
                "ECAM-RESCUE upstream {} CMD {:#06x} -> {rb:#06x} (MEM+BME enabled)",
                bdf_str(pbdf),
                pcfg.cmd
            ));
        } else {
            lines.push(format!(
                "ECAM-RESCUE upstream {} CMD {:#06x} already has MEM+BME",
                bdf_str(pbdf),
                pcfg.cmd
            ));
        }
        let (np, pf) = bridge_windows(&pwin);
        let covered = layer_covers(np, target, end) || layer_covers(pf, target, end);
        lines.push(format!(
            "ECAM-RESCUE upstream {} bridge windows np={:?} pf={:?} -> {}",
            bdf_str(pbdf),
            np,
            pf,
            if covered {
                "covers BAR0"
            } else {
                "DOES NOT cover BAR0 (warning; final BAR0 readback decides)"
            }
        ));
        if let Some(snap) = fpb_snapshots.iter().find(|s| s.bdf == pbdf) {
            if let Err(e) = fpb_restore_on(snap, &prd, &pwr, &mut lines) {
                parent_error = Some(format!("upstream {} FPB restore failed: {e}", bdf_str(pbdf)));
                break;
            }
        } else if find_cap_by_id(&prd, 0x15).is_some() {
            lines.push(format!(
                "ECAM-FPB: upstream {} has FPB cap but no pre-disable snapshot - routing vectors cannot be reconstructed",
                bdf_str(pbdf)
            ));
        }
    }
    match parent_error {
        Some(e) => EcamRescueReport {
            lines,
            error: Some(e),
        },
        None => EcamRescueReport {
            lines,
            error: None,
        },
    }
}

/// Automatic ECAM rescue for a PnP-disabled card whose BAR0 reads all-ones or
/// all-zero. Returns the re-read BAR0 word (the input unchanged when no
/// rescue was applicable or it failed). The caller still owns the final
/// identity/readback gate.
fn maybe_auto_rescue_dead_bar0(
    drv: &dyn Phys,
    g: &Gpu,
    bar0: u64,
    boot0: u32,
    win: &PhysWindow<'_>,
) -> u32 {
    if boot0 != 0xFFFF_FFFF && boot0 != 0 {
        return boot0;
    }
    let disabled = pnp_devnode_status_by_id(&g.id)
        .map_or(false, |(_, problem)| pnp_problem_is_disabled(problem));
    if !disabled {
        return boot0;
    }
    println!(
        "  ECAM-RESCUE: {}: PnP-disabled and BAR0 reads {} at {} - attempting automatic MEM-decode restore ...",
        g.id,
        hx32(boot0),
        hxaddr(bar0)
    );
    let rep = ecam_rescue_card(drv, g, bar0, &[]);
    for line in &rep.lines {
        println!("  {line}");
    }
    if let Some(err) = &rep.error {
        eprintln!("  ECAM-RESCUE FAILED: {err}");
    } else {
        std::thread::sleep(std::time::Duration::from_millis(50));
        let after = win.read32(0);
        if after != 0xFFFF_FFFF && after != 0 {
            println!(
                "  ECAM-RESCUE: BAR0 re-read PMC_BOOT_0={} at {} -> ALIVE (MEM decode restored)",
                hx32(after),
                hxaddr(bar0)
            );
            print_ecam_dump(drv, g, "after-rescue");
            return after;
        }
        eprintln!(
            "  ECAM-RESCUE FAILED: config readback OK but BAR0 still reads {} (link/power-level teardown or upstream routing mismatch)",
            hx32(after)
        );
    }
    print_ecam_dump(drv, g, "after-rescue");
    boot0
}

/// Allocated memory ranges (inclusive) of one devnode: walk every log-conf
/// priority and both memory descriptor types. Empty for an unstarted node.
fn devnode_mem_ranges(devinst: u32) -> (Vec<(u64, u64)>, u32) {
    let mut ranges: Vec<(u64, u64)> = Vec::new();
    let mut conf_ret = cm::CR_SUCCESS;
    for prio in [
        cm::ALLOC_LOG_CONF,
        cm::BOOT_LOG_CONF,
        cm::FORCED_LOG_CONF,
        cm::OVERRIDE_LOG_CONF,
        cm::BASIC_LOG_CONF,
    ] {
        let mut logconf = 0usize;
        let cr = unsafe { cm::CM_Get_First_Log_Conf(&mut logconf, devinst, prio) };
        if cr != cm::CR_SUCCESS {
            conf_ret = cr;
            continue;
        }
        for want in [cm::RES_TYPE_MEM, cm::RES_TYPE_MEM_LARGE] {
            let mut cur = logconf;
            loop {
                let mut rd = 0usize;
                let cr = unsafe {
                    cm::CM_Get_Next_Res_Des(&mut rd, cur, want, core::ptr::null_mut(), 0)
                };
                if cur != logconf {
                    unsafe { cm::CM_Free_Res_Des_Handle(cur) };
                }
                if cr != cm::CR_SUCCESS {
                    break;
                }
                cur = rd;
                let mut data = [0u8; 256];
                if unsafe { cm::CM_Get_Res_Des_Data(rd, data.as_mut_ptr().cast(), 256, 0) }
                    != cm::CR_SUCCESS
                {
                    continue;
                }
                let base = u64::from_le_bytes(data[8..16].try_into().unwrap());
                let end = u64::from_le_bytes(data[16..24].try_into().unwrap());
                if base != 0 && end >= base {
                    ranges.push((base, end));
                }
            }
        }
        unsafe { cm::CM_Free_Log_Conf_Handle(logconf) };
        if !ranges.is_empty() {
            break;
        }
    }
    ranges.sort();
    ranges.dedup();
    (ranges, conf_ret)
}

/// Occupancy: allocated memory ranges of every devnode on the PCI
/// enumerator (bridges included; the caller drops the target BAR1 window).
fn pci_occupancy() -> Vec<(u64, u64)> {
    let filter = wide("PCI");
    let mut len = 0u32;
    if unsafe {
        cm::CM_Get_Device_ID_List_SizeW(
            &mut len,
            filter.as_ptr(),
            cm::CM_GETIDLIST_FILTER_ENUMERATOR,
        )
    } != cm::CR_SUCCESS
    {
        return Vec::new();
    }
    let mut buf = vec![0u16; len as usize];
    if unsafe {
        cm::CM_Get_Device_ID_ListW(
            filter.as_ptr(),
            buf.as_mut_ptr(),
            len,
            cm::CM_GETIDLIST_FILTER_ENUMERATOR,
        )
    } != cm::CR_SUCCESS
    {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut rest: &[u16] = &buf;
    while let Some(nul) = rest.iter().position(|&c| c == 0) {
        let id_w = &rest[..nul];
        rest = &rest[nul + 1..];
        if id_w.is_empty() {
            break;
        }
        let mut id_mut = id_w.to_vec();
        id_mut.push(0);
        let mut devinst = 0u32;
        if unsafe { cm::CM_Locate_DevNodeW(&mut devinst, id_mut.as_mut_ptr(), 0) }
            != cm::CR_SUCCESS
        {
            continue;
        }
        let (r, _) = devnode_mem_ranges(devinst);
        out.extend(r);
    }
    out.sort();
    out.dedup();
    out
}

/// Raw ACPI table via GetSystemFirmwareTable (read-only, unelevated).
fn acpi_table_bytes(sig: u32) -> Option<Vec<u8>> {
    let need = unsafe { win::GetSystemFirmwareTable(ACPI_PROVIDER, sig, core::ptr::null_mut(), 0) };
    if need == 0 {
        return None;
    }
    let mut buf = vec![0u8; need as usize];
    let got = unsafe { win::GetSystemFirmwareTable(ACPI_PROVIDER, sig, buf.as_mut_ptr(), need) };
    if got == 0 || got as usize > buf.len() {
        return None;
    }
    buf.truncate(got as usize);
    Some(buf)
}

/// Static DSDT `_CRS` template hint for the target bus (hint only - ECAM
/// bridge windows are authoritative). This is the legacy static template
/// walker, not the loader's EFI-stage AML evaluator: results are capped at
/// Medium (never High) and DSDT only (GetSystemFirmwareTable returns one
/// table per signature, so an SSDT-resident root _CRS is not visible here).
fn acpi_crs_hint(bus: u8) -> (reswin::crs::Confidence, Option<(u64, u64)>) {
    let Some(table) = acpi_table_bytes(u32::from_le_bytes(*b"DSDT")) else {
        return (reswin::crs::Confidence::Low, None);
    };
    if table.len() < 36 {
        return (reswin::crs::Confidence::Low, None);
    }
    match reswin::best_static_crs(&table, Some(bus)) {
        Some(c) => {
            let wins = reswin::crs::prefetch64_windows(&c);
            let best = wins.into_iter().max_by_key(|w| w.len());
            (c.confidence, best.map(|w| (w.start, w.end)))
        }
        None => (reswin::crs::Confidence::Low, None),
    }
}

/// BAR1 ReBAR pair from extended capability 0x15:
/// `(current size_idx, advertised top size_idx, supported mask)`.
fn rebar_bar1(w: &PhysWindow<'_>) -> Option<(u8, u8, u32)> {
    let mut off = 0x100u32;
    for _ in 0..48 {
        let hdr = w.read32(off);
        let cid = (hdr & 0xffff) as u16;
        if cid == 0 || cid == 0xffff {
            return None;
        }
        if cid == 0x15 {
            let first_ctrl = w.read32(off + 8);
            let n = ((first_ctrl >> 5) & 0x7) as u32;
            for b in 0..n {
                let cap = w.read32(off + 4 + 8 * b);
                let ctrl = w.read32(off + 8 + 8 * b);
                if ctrl & 0x7 == 1 {
                    let cur = ((ctrl >> 8) & 0x1f) as u8;
                    let mask = cap & 0x00ff_fff0;
                    let top = if mask == 0 {
                        0
                    } else {
                        let hi = 31 - mask.leading_zeros();
                        if hi < 4 { 0 } else { (hi - 4) as u8 }
                    };
                    return Some((cur, top, mask));
                }
            }
            return None;
        }
        let next = (hdr >> 20) & 0xfff;
        if next < 0x100 || next > 0xffc {
            return None;
        }
        off = next;
    }
    None
}

/// Usable framebuffer probe from the mapped BAR0 (same sources as the
/// loader's strict `rebar = auto` probe): FB_SIZE_MIB (0x0011_83a4) when
/// readable/plausible, else Turing LOCAL_MEMORY_RANGE (0x0010_0ce0) via
/// the shared reswin decoder. No SKU-default guess and no TX-family gate:
/// a card that cannot run the unlock transaction can still be a ReBAR
/// target.
struct FbProbe {
    value: Option<(u32, &'static str, u32)>,
    turing: bool,
    fb_raw: u32,
    lmr_raw: Option<u32>,
}

fn probe_usable_fb(drv: &dyn Phys, g: &Gpu) -> FbProbe {
    const FB_SIZE_MIB: u32 = 0x0011_83a4;
    const LOCAL_MEMORY_RANGE: u32 = 0x0010_0ce0;
    let poison = |v: u32| v == 0xffff_ffff || (v & 0xffff_0000) == 0xbadf_0000;
    let Some((_bar0, win, boot0)) = walk_candidates(drv, g) else {
        return FbProbe {
            value: None,
            turing: false,
            fb_raw: 0xffff_ffff,
            lmr_raw: None,
        };
    };
    let turing = boot0 != 0
        && boot0 != 0xffff_ffff
        && family_of(boot0).is_some_and(|(f, _)| f == "turing");
    let fb_raw = win.read32(FB_SIZE_MIB);
    if !poison(fb_raw) && (256..=(1 << 19)).contains(&fb_raw) {
        return FbProbe {
            value: Some((fb_raw, "FB_SIZE_MIB", fb_raw)),
            turing,
            fb_raw,
            lmr_raw: None,
        };
    }
    let mut lmr_raw = None;
    if turing {
        let lmr = win.read32(LOCAL_MEMORY_RANGE);
        lmr_raw = Some(lmr);
        if !poison(lmr) {
            if let Some((mib, _ecc)) = reswin::decode_turing_local_memory_range(lmr) {
                return FbProbe {
                    value: Some((mib, "LOCAL_MEMORY_RANGE", lmr)),
                    turing,
                    fb_raw,
                    lmr_raw,
                };
            }
        }
    }
    FbProbe {
        value: None,
        turing,
        fb_raw,
        lmr_raw,
    }
}

/// PCIe ReBAR capability bitmap test: bit `size_idx + 4` marks the
/// supported aperture rung (same encoding as the loader's guard).
fn rebar_mask_supports(mask: u32, size_idx: u32) -> bool {
    size_idx + 4 < 32 && mask & (1u32 << (size_idx + 4)) != 0
}

/// Pure per-card ReBAR verdict used by the default platform-window block
/// (kept free of hardware I/O so the decision table is unit-tested).
#[derive(Debug, Clone, PartialEq, Eq)]
struct RebarAdvice {
    fb_mib: Option<u32>,
    fb_source: Option<&'static str>,
    target_pair: Option<(u8, u8)>,
    needs_rebar: Option<bool>,
    supported: Option<bool>,
    can_rebar: Option<bool>,
    placement: Option<&'static str>,
    realloc_hint: Option<&'static str>,
    place_base: Option<u64>,
    ceiling_hint: Option<(u64, u64, &'static str)>,
    limit: Option<reswin::plan::Limit>,
    best_idx: Option<u8>,
    recommend_auto: bool,
    manual: Option<(u8, u8)>,
}

#[allow(clippy::too_many_arguments)]
fn rebar_advice(
    fb: Option<(u32, &'static str)>,
    cap: Option<(u8, u8, u32)>,
    bar1_base: u64,
    current_pool: Option<(reswin::map::Window, reswin::crs::Confidence)>,
    ceiling: Option<(reswin::map::Window, reswin::crs::Confidence, &'static str)>,
    used: &[reswin::map::Window],
    turing: bool,
) -> RebarAdvice {
    use reswin::crs::Confidence;
    let mut out = RebarAdvice {
        fb_mib: None,
        fb_source: None,
        target_pair: None,
        needs_rebar: None,
        supported: None,
        can_rebar: None,
        placement: None,
        realloc_hint: None,
        place_base: None,
        ceiling_hint: None,
        limit: None,
        best_idx: None,
        recommend_auto: false,
        manual: None,
    };
    let Some((fb_mib, src)) = fb else {
        return out;
    };
    out.fb_mib = Some(fb_mib);
    out.fb_source = Some(src);
    let Some((cur_idx, top_idx, mask)) = cap else {
        out.can_rebar = Some(false);
        out.limit = Some(reswin::plan::Limit::Unsupported);
        return out;
    };
    let Some((sel, adv)) = reswin::pair_for_vram_mib(fb_mib) else {
        out.can_rebar = Some(false);
        return out;
    };
    out.target_pair = Some((sel, adv));
    let cur_size = if cur_idx > 0 {
        reswin::aperture_from_idx(cur_idx)
    } else {
        0
    };
    let fb_bytes = u64::from(fb_mib) << 20;
    out.needs_rebar = if cur_size == 0 {
        None
    } else {
        Some(cur_size < fb_bytes)
    };
    if out.needs_rebar == Some(false) {
        return out;
    }
    let supported = rebar_mask_supports(mask, u32::from(sel));
    out.supported = Some(supported);
    if !supported {
        out.can_rebar = Some(false);
        out.limit = Some(reswin::plan::Limit::Unsupported);
        return out;
    }
    let plan_one = |pools: &[reswin::map::Window],
                    conf: Confidence,
                    allow_relocate: bool| {
        reswin::plan::plan_rung(&reswin::plan::PlanInput {
            requested_select: sel,
            requested_adv: adv,
            bar1_base,
            current_top_idx: top_idx.max(sel),
            pools,
            used,
            factory_select: 8,
            factory_adv: 2,
            turing,
            confidence: conf,
            allow_relocate,
        })
    };
    let exact = |p: &reswin::plan::RungPlan| {
        p.fits && p.select_idx == sel && p.adv_field == adv
    };
    let auto_source = src == "FB_SIZE_MIB" || (src == "LOCAL_MEMORY_RANGE" && turing);
    let accept = |out: &mut RebarAdvice,
                      placement: &'static str,
                      realloc: Option<&'static str>,
                      place_base: Option<u64>,
                      ceiling_hint: Option<(u64, u64, &'static str)>| {
        out.can_rebar = Some(true);
        out.placement = Some(placement);
        out.realloc_hint = realloc;
        out.place_base = place_base;
        out.ceiling_hint = ceiling_hint;
        out.manual = Some((sel, adv));
        out.recommend_auto = auto_source && out.needs_rebar == Some(true);
    };

    let in_place = current_pool.map(|(pool, conf)| {
        let pools = [pool];
        plan_one(&pools, conf, false)
    });
    if in_place.as_ref().is_some_and(&exact) {
        accept(&mut out, "in-place", None, None, None);
        return out;
    }
    let move_plan = current_pool.map(|(pool, conf)| {
        let pools = [pool];
        plan_one(&pools, conf, true)
    });
    if let Some(p) = move_plan.as_ref().filter(|p| exact(p)) {
        accept(&mut out, "move", Some("shift-only"), p.place_base, None);
        return out;
    }
    if let Some((ceil, conf, src_name)) = ceiling {
        let pools = [ceil];
        let p = plan_one(&pools, conf, true);
        if exact(&p) {
            accept(
                &mut out,
                "expand",
                Some("best-effort"),
                p.place_base,
                Some((ceil.start, ceil.end, src_name)),
            );
            return out;
        }
        out.limit = Some(p.limit);
        if p.fits && p.select_idx < sel {
            out.best_idx = Some(p.select_idx);
        }
    } else if let Some(p) = move_plan.as_ref() {
        out.limit = Some(p.limit);
        if p.fits && p.select_idx < sel {
            out.best_idx = Some(p.select_idx);
        }
    }
    out.can_rebar = Some(false);
    out
}

/// The Stage A platform preflight's in-OS mirror: parent bridge chain
/// windows (ECAM truth), DSDT `_CRS` hint, PCI-devnode occupancy, and the
/// ReBAR ceiling computed by the same `reswin` planner the loader runs.
fn print_platform_window(drv: &dyn Phys, g: &Gpu, occupancy: &[(u64, u64)]) {
    use reswin::crs::Confidence;
    let Some(bdf) = g.bdf else {
        println!("{} {}", tag("PLATFORM-WINDOW:"), yellow("no bdf for this devnode - skipped"));
        return;
    };
    let (bus, dev, func) = bdf;
    let (bar1_base, cap) = match ecam_page(drv, bdf) {
        Some(w) => {
            let lo = w.read32(0x14);
            let hi = w.read32(0x18);
            let base = ((hi as u64) << 32) | (lo as u64 & 0xffff_fff0);
            match rebar_bar1(&w) {
                Some((cur, top, mask)) => (base, Some((cur, top, mask))),
                None => {
                    println!(
                        "{} {}",
                        tag("PLATFORM-WINDOW:"),
                        yellow("no ReBAR 0x15 cap for BAR1 - nothing to size")
                    );
                    (base, None)
                }
            }
        }
        None => {
            println!(
                "{} {}",
                tag("PLATFORM-WINDOW:"),
                yellow("target ECAM page unreadable (no MCFG?) - skipped")
            );
            return;
        }
    };
    let (cur_idx, top_idx) = match cap {
        Some((cur, top, _mask)) => (cur, top),
        None => (0, 0),
    };
    let cur_size = if cur_idx > 0 { 1u64 << (cur_idx + 20) } else { 0 };
    let cur_window = if cur_size != 0 && bar1_base != 0 {
        reswin::map::Window::from_start_len(bar1_base, cur_size)
    } else {
        None
    };

    let parents = parent_chain_bdfs(g.devinst);
    let mut chain_pf: Option<reswin::map::Window> = None;
    let mut bridges = 0usize;
    for pbdf in parents {
        let Some(w) = ecam_page(drv, pbdf) else { continue };
        let hdr = (w.read32(0x0c) >> 16) & 0xff;
        if hdr & 0x7f != 0x01 {
            continue;
        }
        let buses = w.read32(0x18);
        let (sec, sub) = (((buses >> 8) & 0xff) as u8, ((buses >> 16) & 0xff) as u8);
        let (np, pf) = bridge_windows(&w);
        let range_c = |r: Option<(u64, u64)>| match r {
            Some((a, b)) => paint("36", &format!("{a:#x}-{b:#x}")),
            None => String::from("-"),
        };
        println!(
            "{} {:02x}:{:02x}.{} covers {sec:02x}-{sub:02x} NP {} PF {}",
            tag("PLATFORM-BRIDGE:"),
            pbdf.0,
            pbdf.1,
            pbdf.2,
            range_c(np),
            range_c(pf)
        );
        if let Some((s, e)) = pf {
            if let Some(win) = reswin::map::Window::new(s, e) {
                chain_pf = Some(match chain_pf {
                    None => win,
                    Some(p) => reswin::map::Window::new(
                        p.start.max(win.start),
                        p.end.min(win.end),
                    )
                    .unwrap_or(win),
                });
            }
        }
        bridges += 1;
    }
    if bridges == 0 {
        println!(
            "{} {}",
            tag("PLATFORM-BRIDGE:"),
            yellow("no PCIe bridge devnode in the parent chain - the static DSDT _CRS hint is the only pool source (root-complex attached?)")
        );
    }

    let (crs_conf, crs_pool) = acpi_crs_hint(bus as u8);
    let conf_c = match crs_conf {
        Confidence::High => green("High"),
        Confidence::Medium => yellow("Medium"),
        Confidence::Low => red("Low"),
    };
    let pool_c = match crs_pool {
        Some((a, b)) => paint("36", &format!("{a:#x}-{b:#x}")),
        None => String::from("-"),
    };
    println!(
        "{} static DSDT _CRS hint confidence={} pool {} - static template only (no AML eval); hint only; ECAM bridge windows are authoritative",
        tag("PLATFORM-ACPI:"),
        conf_c,
        pool_c
    );

    let pools: Vec<reswin::map::Window> = match chain_pf {
        Some(w) => vec![w],
        None => crs_pool
            .and_then(|(s, e)| reswin::map::Window::new(s, e))
            .into_iter()
            .collect(),
    };
    let confidence = if chain_pf.is_some() {
        Confidence::High
    } else if !pools.is_empty() {
        crs_conf
    } else {
        Confidence::Low
    };

    // Occupancy: every PCI devnode range, minus the target's own BAR1
    // aperture (the plan would replace it).
    let used: Vec<reswin::map::Window> = occupancy
        .iter()
        .filter_map(|&(s, e)| reswin::map::Window::new(s, e))
        .filter(|w| match cur_window {
            Some(bar) => !w.overlaps(&bar),
            None => true,
        })
        .collect();
    let inside = used
        .iter()
        .filter(|w| pools.iter().any(|p| p.overlaps(w)))
        .count();
    println!(
        "{} {} allocated range(s) enumerated, {} inside the pool (target BAR1 excluded)",
        tag("PLATFORM-OCCUPANCY:"),
        yellow(&used.len().to_string()),
        yellow(&inside.to_string())
    );

    // The plan starts from the live control aperture, not the stock cap
    // top: the cap mask is the post-driver factory list (256 MiB on this
    // TU106), while the live CTRL reflects what the loader opened on this
    // boot (32 GiB after rung 10/9). Planning from the stock top reported
    // fits=false for an aperture the OS was actively running.
    let plan_idx = if cur_idx > 0 { cur_idx } else { top_idx };
    let plan = reswin::plan::plan_rung(&reswin::plan::PlanInput {
        requested_select: plan_idx,
        requested_adv: reswin::adv_from_top_idx(plan_idx),
        bar1_base,
        current_top_idx: plan_idx,
        pools: &pools,
        used: &used,
        factory_select: 8,
        factory_adv: 2,
        // The tamper rule needs the die family; a top_idx plan never stops
        // at the factory select, so it cannot trigger.
        turing: false,
        confidence,
        allow_relocate: false,
    });
    println!(
        "{} GPU {bus:02x}:{dev:02x}.{func} BAR1 base {} live aperture {} MiB (size_idx {cur_idx}); stock cap top {} MiB (size_idx {top_idx})",
        tag("PLATFORM-WINDOW:"),
        paint("36", &format!("{bar1_base:#x}")),
        paint("93", &(cur_size >> 20).to_string()),
        paint("93", &(reswin::aperture_from_idx(top_idx) >> 20).to_string())
    );
    let fits_c = if plan.fits { green("true") } else { red("false") };
    let mg_c = if plan.enforceable { green("true") } else { red("false") };
    let limit_c = match plan.limit {
        reswin::plan::Limit::None => green("None"),
        other => yellow(&format!("{other:?}")),
    };
    println!(
        "{} base factor {} -> ceiling {} MiB (size_idx {}), fits={} manageable={} limit={}",
        tag("PLATFORM-FIT:"),
        paint("36", &format!("{:#x}", reswin::largest_pow2_factor(bar1_base))),
        paint("93", &(plan.aperture >> 20).to_string()),
        paint("93", &plan.select_idx.to_string()),
        fits_c,
        mg_c,
        limit_c
    );
    let note = |s: &str| println!("{} {}", tag("PLATFORM-NOTE:"), yellow(s));
    match plan.limit {
        reswin::plan::Limit::None => {}
        reswin::plan::Limit::NoAbove4G | reswin::plan::Limit::BarDowngraded => note(
            "BAR1 is below 4G or no 64-bit window exists. Enable the BIOS \
             'Above 4GB MMIO BIOS assignment' (separate from Above 4G Decoding) / Above 4G \
             Decoding; a firmware/DSDT patch is the layer if the board has neither"
        ),
        reswin::plan::Limit::WindowTooSmall => note(
            "the pool cannot host the advertised demand; lower the advertise \
             field or use a board with a larger 64-bit MMIO window"
        ),
        reswin::plan::Limit::Fragmented => note(
            "total free bytes exist but no size-aligned hole; a resource \
             re-layout (BIOS/rebar tool) is required"
        ),
        reswin::plan::Limit::Alignment => note(
            "the BAR1 base's power-of-two factor caps the aperture; move the \
             base at the firmware/BIOS layer"
        ),
        reswin::plan::Limit::Unsupported => note(
            "the target size is not advertised by this device"
        ),
        reswin::plan::Limit::Unknown => note(
            "low-confidence platform model; treat the ceiling as advisory"
        ),
        reswin::plan::Limit::Tamper | reswin::plan::Limit::BridgeNotContained => {}
    }

    // Per-card ReBAR decision: does the card need ReBAR to expose its usable
    // VRAM, can the requested rung fit, should the loader use `rebar = auto`,
    // and what manual pair should the operator pin when auto is unsuitable?
    // Deliberately independent of the TX unlock family set: a card that
    // cannot run TX may still be a ReBAR target.
    let crs_win = crs_pool.and_then(|(s, e)| reswin::map::Window::new(s, e));
    let current_pool: Option<(reswin::map::Window, Confidence)> = match chain_pf {
        Some(w) => Some((w, Confidence::High)),
        None => crs_win.map(|w| (w, crs_conf)),
    };
    let ceiling: Option<(reswin::map::Window, Confidence, &'static str)> =
        match (chain_pf, crs_win) {
            (Some(cp), Some(cw))
                if crs_conf != Confidence::Low && cw.len() > cp.len() =>
            {
                Some((cw, crs_conf, "static DSDT _CRS hint"))
            }
            _ => None,
        };
    let fb_probe = probe_usable_fb(drv, g);
    let advice = rebar_advice(
        fb_probe.value.map(|(mib, src, _raw)| (mib, src)),
        cap,
        bar1_base,
        current_pool,
        ceiling,
        &used,
        fb_probe.turing,
    );
    let bdf_s = format!("{bus:02x}:{dev:02x}.{func}");
    match advice.fb_mib {
        Some(mib) => {
            let (src, raw) = match fb_probe.value {
                Some((_, src, raw)) => (src, raw),
                None => (advice.fb_source.unwrap_or("?"), 0),
            };
            let need_s = match advice.needs_rebar {
                Some(true) => yellow("yes"),
                Some(false) => green("no"),
                None => yellow("unknown"),
            };
            let live_s = if cur_idx > 0 {
                format!("{} MiB", cur_size >> 20)
            } else {
                String::from("unknown")
            };
            let pair_s = match advice.target_pair {
                Some((s, a)) => format!(
                    "; target pair {s}/{a} = {} MiB",
                    reswin::aperture_from_idx(s) >> 20
                ),
                None => String::new(),
            };
            println!(
                "{} GPU {bdf_s} usable FB {} MiB ({src} {raw:#010x}) needs_rebar={need_s} (live BAR1 {live_s} vs usable FB {} MiB{pair_s})",
                tag("PLATFORM-REBAR:"),
                paint("93", &mib.to_string()),
                paint("93", &mib.to_string())
            );
        }
        None => {
            let lmr_s = match fb_probe.lmr_raw {
                Some(v) => format!(", LOCAL_MEMORY_RANGE {v:#010x}"),
                None => String::new(),
            };
            println!(
                "{} GPU {bdf_s} usable FB {} (FB_SIZE_MIB {:#010x}{lmr_s}) needs_rebar={} - cannot size target pair or recommend rebar=auto",
                tag("PLATFORM-REBAR:"),
                red("unreadable"),
                fb_probe.fb_raw,
                yellow("unknown")
            );
        }
    }
    match cap {
        None => {
            println!(
                "{} GPU {bdf_s} can_rebar={} (device has no ReBAR 0x15 capability); recommend_auto={}",
                tag("PLATFORM-REBAR:"),
                red("no"),
                red("no")
            );
        }
        Some((_, top_idx, mask)) => {
            if advice.fb_mib.is_some() && advice.needs_rebar != Some(false) {
                if let Some((sel, adv)) = advice.target_pair {
                    if advice.supported == Some(false) {
                        println!(
                            "{} GPU {bdf_s} can_rebar={} (target rung {sel}/{adv} not advertised in mask {mask:#010x}, top size_idx {top_idx}); recommend_auto={}",
                            tag("PLATFORM-REBAR:"),
                            red("no"),
                            red("no")
                        );
                    } else if advice.can_rebar == Some(true) {
                        let mode = advice.placement.unwrap_or("?");
                        let realloc = match advice.realloc_hint {
                            Some("shift-only") => String::from(
                                " (rebar_realloc = shift-only; zero bridge writes)",
                            ),
                            Some("best-effort") => String::from(
                                " (rebar_realloc = best-effort; bridge-window expansion)",
                            ),
                            _ => String::from(" (no rebar_realloc needed)"),
                        };
                        let place = advice
                            .place_base
                            .map(|b| format!(" at {b:#x}"))
                            .unwrap_or_default();
                        let ceil = advice
                            .ceiling_hint
                            .map(|(s, e, why)| {
                                format!(
                                    "; ceiling {s:#x}-{e:#x} from {why} (static hint only - loader evaluates _CRS at boot)"
                                )
                            })
                            .unwrap_or_default();
                        let rec = if advice.recommend_auto {
                            green("yes")
                        } else {
                            red("no")
                        };
                        let manual = match advice.manual {
                            Some((s, a)) => format!("rebar = {s}/{a}"),
                            None => String::from("none"),
                        };
                        println!(
                            "{} GPU {bdf_s} can_rebar={} via {mode}{place}{realloc}{ceil}; recommend_auto={rec}; manual: {manual}",
                            tag("PLATFORM-REBAR:"),
                            green("yes")
                        );
                    } else if advice.can_rebar == Some(false) {
                        let lim = advice
                            .limit
                            .map(|l| format!("{l:?}"))
                            .unwrap_or_else(|| String::from("WindowTooSmall"));
                        let best = advice
                            .best_idx
                            .map(|b| {
                                format!(
                                    "; best fitting size_idx {b} = {} MiB",
                                    reswin::aperture_from_idx(b) >> 20
                                )
                            })
                            .unwrap_or_default();
                        println!(
                            "{} GPU {bdf_s} can_rebar={} (limit={lim}{best}); recommend_auto={}",
                            tag("PLATFORM-REBAR:"),
                            red("no"),
                            red("no")
                        );
                    }
                }
            }
        }
    }
}

/// Read-only ReBAR extended-capability probe through ECAM. The driver only
/// \--bar1-scan (v0.8.12, 2026-11-24 rebar bench line): measure the REAL
/// usable BAR1 - the question "does the hardware aperture match what the
/// driver believes" after loader-side ReBAR writes and hibernate resumes.
/// Three read-only probes through the existing ECAM page + per-offset
/// physical maps:
///   1. config control 0xBC0 -> the hardware-selected aperture (the truth
///      the device decodes), vs the driver's belief (nvidia-smi/GPU-Z);
///   2. config 0x610 override -> whether the vendor advertise bits are
///      still set or were cleared by driver init (the #211 end-state);
///   3. aperture boundary scan: read 16 dwords at 15 offsets from 256 MiB
///      to 31 GiB through mapped BAR1 windows - decoded VRAM reads back
///      actual content, reads beyond the decode come back as master-abort
///      0xffffffff on desktop x86; the 0xff-saturation point marks the real
///      decode end. Read-only: never writes VRAM, so a resumed/live driver
///      cannot be disturbed.
/// \--bar1-scan-write (v0.8.13, 2026-11-24): the write-differentiate probe,
/// LIVE-GPU version (no device disable). Four sample points spread across
/// the aperture (+1G/+8G/+16G/+31G; the MAP is page-aligned and the probe
/// dword sits at +0x800 INSIDE that page - page middles are data/filler
/// territory, descriptor/page-table allocations prefer page starts).
/// Per point: read original -> write ~original -> read back -> while the
/// marker is still in flight, read the OTHER probe points (an aliased
/// aperture shows the marker at another point too) -> restore original ->
/// confirm. Single dword in flight, tens of microseconds between the two
/// reads of each point; the driver is never stalled. Decode+write
/// discrimination: points decode if the flip sticks; points are INDEPENDENT
/// storage only if no other probe point observes the in-flight marker. The
/// old cross-point flip-value comparison was invalid because each point was
/// restored before the next one was touched and the XOR keys differed.
/// Corrupts at most 4 bytes of driver-managed VRAM for microseconds
/// (restore-verified); a TDR during the window is the same recovery as any
/// GPU fault (disable-enable / reboot).
const BAR1_PROBE_OFF: u32 = 0x800;

/// True when `[pa, pa + len)` lies inside one OS-reported PCI memory range.
fn range_covers(ranges: &[(u64, u64)], pa: u64, len: u64) -> bool {
    let Some(end) = pa.checked_add(len) else { return false };
    ranges.iter().any(|&(start, stop)| {
        pa >= start && stop.checked_add(1).is_some_and(|r_end| end <= r_end)
    })
}

/// Bounded probe list: PAGE-ALIGNED physical page bases (`bar1 + mib*MiB`)
/// wholly inside both the decoded aperture and the OS-assigned resource
/// range; the probe dword is at +BAR1_PROBE_OFF within that page.
fn bar1_probe_points(
    bar1: u64,
    aperture_mib: u64,
    ranges: &[(u64, u64)],
) -> Vec<(u64, u64)> {
    const POINTS: [u64; 4] = [1024, 8192, 16384, 31744];
    let mut out = Vec::new();
    if bar1 == 0 || aperture_mib == 0 || bar1 & 0xfff != 0 {
        return out;
    }
    let Some(aperture_bytes) = aperture_mib.checked_mul(1 << 20) else {
        return out;
    };
    let Some(aperture_end) = bar1.checked_add(aperture_bytes) else {
        return out;
    };
    for mib in POINTS {
        if mib >= aperture_mib {
            continue;
        }
        let Some(page_pa) = bar1.checked_add(mib.checked_mul(1 << 20).unwrap_or(u64::MAX)) else {
            continue;
        };
        let Some(page_end) = page_pa.checked_add(4096) else {
            continue;
        };
        if page_pa & 0xfff != 0 || page_end > aperture_end {
            continue;
        }
        if !range_covers(ranges, page_pa, 4096) {
            continue;
        }
        out.push((mib, page_pa));
    }
    out
}

fn bar1_scan_write(
    drv: &dyn Phys,
    instance: &str,
    bdf: Option<(u32, u32, u32)>,
    ranges: &[(u64, u64)],
) -> bool {
    let Some(did) = dev_id_from(instance) else {
        println!("BAR1-SCAN-W: no DEV_ in DeviceID - skipped");
        return true;
    };
    let Some((bus, dev, func)) = bdf else {
        println!("BAR1-SCAN-W: bdf not derivable - skipped");
        return true;
    };
    let Some(mcfg) = mcfg_base_for(bus) else {
        println!("BAR1-SCAN-W: no MCFG/MMCONFIG for bus {bus} - skipped");
        return true;
    };
    let ecam = mcfg + ((bus as u64) << 20) + ((dev as u64) << 15) + ((func as u64) << 12);
    let win = match drv.map_physical(ecam, 1) {
        Ok(win) => win,
        Err(e) => {
            println!("BAR1-SCAN-W: ECAM map failed ({e}) - skipped");
            return true;
        }
    };
    let rd = |off: u32| win.read32(off);
    let idword = rd(0);
    if (idword & 0xffff) != 0x10de || ((idword >> 16) & 0xffff) != did as u32 {
        println!("BAR1-SCAN-W: ECAM page mismatch - skipped");
        return true;
    }
    let lo = rd(0x14);
    let hi = rd(0x18);
    let ctl = rd(0xbc0);
    let idx = (ctl >> 8) & 0x1f;
    drop(win);
    let bar1 = (((hi as u64) << 32) | (lo as u64 & 0xffff_fff0)) & !0xf;
    if bar1 == 0 || idx >= 44 {
        println!("BAR1-SCAN-W: BAR1 base {bar1:#x} aperture size_idx {idx} invalid/unassigned - skipped (no write)");
        return true;
    }
    let aperture_mib = 1u64 << idx;
    println!(
        "BAR1-SCAN-W: BAR1 base {bar1:#x}, aperture {} MiB (size_idx {idx}) - LIVE-GPU write-differentiate, bounded points inside aperture + OS range",
        aperture_mib
    );
    let points = bar1_probe_points(bar1, aperture_mib, ranges);
    if points.is_empty() {
        println!("BAR1-SCAN-W: no probe point inside both the decoded aperture and the OS-assigned BAR ranges - skipped (no write)");
        return true;
    }
    // Pre-read every point's original value (needed to pick a marker that
    // cannot collide with another point's expected content).
    let mut origs: Vec<Option<u32>> = Vec::with_capacity(points.len());
    for (mib, page_pa) in &points {
        match drv.map_physical(*page_pa, 1) {
            Ok(w) => origs.push(Some(w.read32(BAR1_PROBE_OFF))),
            Err(e) => {
                println!("BAR1-SCAN-W: +{mib:5} MiB: map failed ({e})");
                origs.push(None);
            }
        }
    }
    let mut flipped: Vec<(u64, u32)> = Vec::new();
    let mut aliased: Option<(u64, u64)> = None;
    let mut restore_failed = false;
    for (i, (mib, page_pa)) in points.iter().enumerate() {
        let Some(_) = origs[i] else { continue };
        let Ok(pwin) = drv.map_physical(*page_pa, 1) else {
            println!("BAR1-SCAN-W: +{mib:5} MiB: map failed");
            continue;
        };
        let orig = pwin.read32(BAR1_PROBE_OFF);
        // Pick a flip value different from orig and from every other
        // point's pre-read original, so observing it at another point is
        // unambiguous evidence of aliasing.
        let other_has = |v: u32, skip: usize| {
            points
                .iter()
                .enumerate()
                .any(|(j, _)| j != skip && origs.get(j) == Some(&Some(v)))
        };
        let mut flip_opt = None;
        for salt in 0..=64u32 {
            let key = 0x9E37_79B9u32
                ^ (*mib as u32)
                ^ salt.wrapping_mul(0x85EB_CA6B);
            let cand = orig ^ key;
            if cand != orig && !other_has(cand, i) {
                flip_opt = Some(cand);
                break;
            }
        }
        let Some(flip) = flip_opt else {
            println!("BAR1-SCAN-W: +{mib:5} MiB: no collision-free marker value - skipped (no write)");
            continue;
        };
        pwin.write32(BAR1_PROBE_OFF, flip);
        let rb = pwin.read32(BAR1_PROBE_OFF);
        let stuck = rb == flip;
        let mut alias_mib: Option<u64> = None;
        if stuck {
            // While this point's marker is in flight, read every OTHER
            // probe point: shared/aliased storage shows the marker there.
            for (j, (mib2, page2)) in points.iter().enumerate() {
                if j == i || origs[j].is_none() {
                    continue;
                }
                let Ok(w2) = drv.map_physical(*page2, 1) else {
                    continue;
                };
                let seen = w2.read32(BAR1_PROBE_OFF);
                if seen == flip && origs[j] != Some(flip) {
                    alias_mib = Some(*mib2);
                    break;
                }
            }
        }
        pwin.write32(BAR1_PROBE_OFF, orig);
        let back = pwin.read32(BAR1_PROBE_OFF);
        let restored = back == orig;
        let alias_note = match alias_mib {
            Some(other) => format!(" [ALIASED: marker also visible at +{other} MiB]"),
            None => String::new(),
        };
        println!(
            "BAR1-SCAN-W: +{mib:5} MiB: orig {orig:#010x} -> flip {flip:#010x} -> rb {rb:#010x} -> restore {back:#010x} {} {}{alias_note}",
            if stuck { "[flip STUCK = decode+write]" } else { "[flip lost = abort/RO/aliased-to-ro]" },
            if restored { "[restore OK]" } else { "[RESTORE FAILED - 4 bytes altered]" }
        );
        if !restored {
            restore_failed = true;
        }
        if stuck {
            flipped.push((*mib, flip));
            if let (Some(a), None) = (alias_mib, aliased) {
                aliased = Some((*mib, a));
            }
        }
    }
    if let Some((a, b)) = aliased {
        println!(
            "BAR1-SCAN-W: verdict: SHARED storage - marker written at +{a} MiB was visible at +{b} MiB (aliased/truncated aperture)"
        );
    } else if flipped.len() >= 2 {
        println!(
            "BAR1-SCAN-W: verdict: {}/{} points decode+write; no other probe point observed an in-flight marker -> INDEPENDENT storage per point - real decoded aperture (no cross-point aliasing)",
            flipped.len(),
            points.len()
        );
    } else {
        println!("BAR1-SCAN-W: verdict: fewer than 2 points accepted the flip - cannot discriminate aliasing; the aperture may be RO-mapped by the driver (BAR1 as write-combined display surface) or entirely windowed");
    }
    if restore_failed {
        println!("BAR1-SCAN-W: CRITICAL - at least one restore readback failed; VRAM may be altered - power cycle before trusting the card");
        return false;
    }
    true
}

fn bar1_scan_probe(drv: &dyn Phys, instance: &str, bdf: Option<(u32, u32, u32)>) {
    let Some(did) = dev_id_from(instance) else {
        println!("BAR1-SCAN: no DEV_ in DeviceID - skipped");
        return;
    };
    let Some((bus, dev, func)) = bdf else {
        println!("BAR1-SCAN: bdf not derivable - skipped");
        return;
    };
    let Some(mcfg) = mcfg_base_for(bus) else {
        println!("BAR1-SCAN: no MCFG/MMCONFIG for bus {bus} - skipped");
        return;
    };
    let ecam = mcfg + ((bus as u64) << 20) + ((dev as u64) << 15) + ((func as u64) << 12);
    let win = match drv.map_physical(ecam, 1) {
        Ok(win) => win,
        Err(e) => {
            println!("BAR1-SCAN: ECAM map failed ({e}) - skipped");
            return;
        }
    };
    let rd = |off: u32| win.read32(off);
    let idword = rd(0);
    let (vid, cdid) = (idword & 0xffff, (idword >> 16) & 0xffff);
    if vid != 0x10de || cdid != did as u32 {
        println!("BAR1-SCAN: ECAM page reads {vid:04x}:{cdid:04x}, expected 10de:{did:04X} - skipped");
        return;
    }
    let ctl = rd(0xbc0);
    let idx = (ctl >> 8) & 0x1f;
    println!(
        "BAR1-SCAN: config control 0xbc0 = {ctl:#010x} -> hardware aperture {} MiB (size_idx {idx})",
        1u32 << idx
    );
    println!("BAR1-SCAN: config 0x610 override = {:#010x} (cleared by driver init if not 0x?c80)", rd(0x610));
    let lo = rd(0x14);
    let hi = rd(0x18);
    drop(win);
    let bar1 = (((hi as u64) << 32) | (lo as u64 & 0xffff_fff0)) & !0xf;
    println!("BAR1-SCAN: BAR1 base = {bar1:#x} (cfg 0x14={lo:#010x} 0x18={hi:#010x})");
    if bar1 == 0 {
        println!("BAR1-SCAN: BAR1 unassigned - boundary scan skipped");
        return;
    }
    println!("BAR1-SCAN: aperture boundary scan (16 dwords per offset; all-ff = beyond decode):");
    let offs_mib: [u64; 15] = [256, 384, 512, 768, 1024, 1536, 2048, 3072, 4096, 6144, 8192, 12288, 16384, 24576, 31744];
    let aperture_mib = 1u64 << idx;
    println!("BAR1-SCAN: content samples below are NON-AUTHORITATIVE for decode: all-ff may be unwritten VRAM (ff content), and reads beyond the aperture may alias (address bits truncated, aperture repeats) or return non-ff abort data. The control 0xbc0 readback above is the authoritative aperture.");
    for &mib in &offs_mib {
        let probe_pa = bar1 + (mib << 20);
        let Ok(pwin) = drv.map_physical(probe_pa, 1) else {
            println!("BAR1-SCAN: +{mib:5} MiB: map failed");
            continue;
        };
        let mut ff = 0usize;
        for i in 0..16 {
            if pwin.read32(i * 4) == 0xffff_ffff {
                ff += 1;
            }
        }
        let in_aperture = mib < aperture_mib;
        let zone = if in_aperture { "inside" } else { "beyond" };
        let verdict = if ff == 16 { "content=ff (unwritten VRAM or undecoded - ambiguous)" } else if ff == 0 { "content non-ff (aliasing/abort data possible beyond aperture - not decode proof)" } else { "mixed content" };
        println!("BAR1-SCAN: +{mib:5} MiB [{zone}]: {verdict} ({ff}/16 ff)");
    }
    println!("BAR1-SCAN: authoritative aperture = the control 0xbc0 readback above; content samples are informational only (field-proven: +384 MiB inside a 512 MiB aperture read all-ff while +31 GiB beyond it read non-ff)");
}

/// PCIe capability pointer: standard capability chain (0x34) first, then
/// the extended chain (0x100..0xffc, all-FF terminated) as fallback.
fn find_pcie_cap_off(rd: &dyn Fn(u32) -> u32) -> Option<u32> {
    let mut p = (rd(0x34) & 0xFF) as u32;
    for _ in 0..48 {
        if p == 0 || p > 0xFC {
            break;
        }
        let hdr = rd(p);
        if hdr == 0xFFFF_FFFF {
            break;
        }
        let id = hdr & 0xFF;
        let next = (hdr >> 8) & 0xFF;
        if id == 0x10 {
            return Some(p);
        }
        p = next;
    }
    let mut off: u32 = 0x100;
    for _ in 0..48 {
        let hdr = rd(off);
        let cid = (hdr & 0xffff) as u16;
        if cid == 0 || cid == 0xffff {
            break;
        }
        if cid == 0x0010 {
            return Some(off);
        }
        let next = (hdr >> 20) & 0xfff;
        if next < 0x100 || next > 0xffc {
            break;
        }
        off = next;
    }
    None
}

/// One decoded PCIe link-caps line (endpoint or upstream port), including
/// the raw four config words so readers can compare against field logs.
fn print_link_caps_line(rd: &dyn Fn(u32) -> u32, poff: u32, label: &str) {
    let lnkcap = rd(poff + 0x0C);
    let ctl_sta = rd(poff + 0x10);
    let cap2 = rd(poff + 0x2C);
    let ctl2_sta2 = rd(poff + 0x30);
    let mls = lnkcap & 0xF;
    let mlw = (lnkcap >> 4) & 0x3F;
    let dlllarc = lnkcap & (1 << 20) != 0;
    let sta = (ctl_sta >> 16) & 0xFFFF;
    let cls = sta & 0xF;
    let nlw = (sta >> 4) & 0x3F;
    let tls = ctl2_sta2 & 0xF;
    let mut speeds = String::new();
    for bit in 1..=7u32 {
        if cap2 & (1 << bit) != 0 {
            if !speeds.is_empty() {
                speeds.push(',');
            }
            speeds.push_str(&gen_name(bit));
        }
    }
    if speeds.is_empty() {
        speeds = "none".into();
    }
    let downgrade = if nlw != 0 && nlw != mlw { " (downgraded)" } else { "" };
    let cap_s = format!(
        "{} x{mlw}{}",
        gen_name(mls),
        if dlllarc { " DLLLARC+" } else { "" }
    );
    let sta_s = format!("{} x{nlw}{downgrade}", gen_name(cls));
    let sta_c = if downgrade.is_empty() {
        green(&sta_s)
    } else {
        red(&sta_s)
    };
    println!(
        "{} LnkCap max {} | LnkSta {} | LnkCap2 [{}] | LnkCtl2 TLS {} | raw lnkcap={lnkcap:#010x} lnkctl/sta={ctl_sta:#010x} lnkcap2={cap2:#010x} lnkctl2/sta2={ctl2_sta2:#010x}",
        tag(&format!("config-space link caps ({label}):")),
        paint("36", &cap_s),
        sta_c,
        paint("36", &speeds),
        paint("36", &gen_name(tls)),
    );
}

/// Upstream port (parent bridge) config-space link caps, immediately after
/// the endpoint line. xrip/cmp50hx-unlock#78 (2026-12-09) showed Gen2
/// adoption needs TLS=2 on both ends and the upstream bridge can retain a
/// Gen2 mirror after a GPU-side restore - this line makes that visible.
fn print_root_port_link(drv: &dyn Phys, devinst: u32, gpu_bdf: Option<(u32, u32, u32)>) {
    let parents = parent_chain_bdfs(devinst);
    if parents.is_empty() {
        println!(
            "{} {}",
            tag("config-space link caps (upstream port):"),
            yellow("no parent bridge devnode - skipped")
        );
        return;
    }
    let mut had_bridge = false;
    for (bus, dev, func) in parents {
        if Some((bus, dev, func)) == gpu_bdf {
            continue;
        }
        had_bridge = true;
        let Some(mcfg) = mcfg_base_for(bus) else {
            continue;
        };
        let ecam = mcfg + ((bus as u64) << 20) + ((dev as u64) << 15) + ((func as u64) << 12);
        let win = match drv.map_physical(ecam, 1) {
            Ok(w) => w,
            Err(_) => continue,
        };
        let rd = |off: u32| win.read32(off);
        let idword = rd(0);
        let vid = idword & 0xffff;
        if idword == 0xFFFF_FFFF || vid == 0xffff || vid == 0 {
            continue;
        }
        let Some(poff) = find_pcie_cap_off(&rd) else {
            continue;
        };
        print_link_caps_line(
            &rd,
            poff,
            &format!("upstream port bus {bus} dev {dev} fn {func}"),
        );
        return;
    }
    if had_bridge {
        println!(
            "{} {}",
            tag("config-space link caps (upstream port):"),
            yellow("no PCIe capability (0x10) on parent bridge(s) - skipped")
        );
    } else {
        println!(
            "{} {}",
            tag("config-space link caps (upstream port):"),
            yellow("no parent bridge devnode - skipped")
        );
    }
}

/// All-ones PLM is also the signature of an unmapped BAR0 (PnP teardown /
/// D3 window): verify PMC_BOOT_0 still reads the same non-degenerate chip
/// constant before trusting any PLM/capability verdict or doing writes.
fn bar0_alive(rd: &dyn Fn(u32) -> u32, boot0: u32) -> bool {
    let now = rd(0);
    now != 0xFFFF_FFFF && now != 0 && now == boot0
}

/// PL_LINK_RATE (0x8C1C0) decode from xrip/cmp50hx-unlock#78 (2026-12-09):
/// bits[18:17] rate selector (Gen2=2), bit20 policy latch, bit16 gen1 latch.
/// A 0x8872C=6 adoption kick while either latch is set adopts the locked set
/// and burns the one-shot for the power cycle; a full D3->D0 clears them.
fn decode_pl_link_rate(v: u32) -> String {
    let rate = (v >> 17) & 0x3;
    let bit20 = (v >> 20) & 1;
    let bit16 = (v >> 16) & 1;
    let mut s = format!("rate_sel={rate}(Gen2=2) bit20_latch={bit20} bit16_latch={bit16}");
    if bit20 != 0 || bit16 != 0 {
        s.push_str(" - latch set: 0x8872c=6 kick would adopt locked set / burn one-shot (D3->D0 first)");
    }
    s
}

/// XVE_OVR_LTSSM (0x8872C) decode; 6 is the one-shot capability-adoption
/// kick whose latch survives until the next power cycle (#78).
fn decode_xve_ovr_ltssm(v: u32) -> String {
    match v {
        6 => "XVE_LTSSM=6: capability-adoption kick latched (one-shot per power cycle)".into(),
        0 => "no kick latched".into(),
        _ => format!("XVE_LTSSM={v} (6=adoption kick)"),
    }
}

/// TU106 Gen2 clamp recipe (docs/evidence/tu106-gen2-policy-probe):
/// VAL3 must equal this card's XP3G_STATUS3 / PCIE_MAGIC_D value.
fn xp3g_val3_hint(status3: u32, val3: u32) -> String {
    if status3 == 0 && val3 == 0 {
        return String::new();
    }
    if badf_bucket(status3).is_some() || badf_bucket(val3).is_some() {
        return String::new();
    }
    format!(
        "XP3G_VAL3 ({val3:#010x}) vs XP3G_STATUS3/PCIE_MAGIC_D ({status3:#010x}) - {}",
        if status3 == val3 {
            "match".to_string()
        } else {
            "differ (TU106 Gen2 clamp recipe uses VAL3 := this card's STATUS3 value)".to_string()
        }
    )
}

/// offers physical map/unmap, and config space on every modern x64 machine
/// IS memory-mapped (MCFG/ECAM), so the probe needs no new driver surface:
/// it maps exactly one 4 KiB page - the target function's own config space
/// (bdf resolved at discovery time from the PnP bus/address properties) and
/// validates the DeviceID's VID/DID before anything is decoded. Nothing
/// outside that page is ever touched (no bus scanning - unclaimed ECAM reads
/// are the one platform quirk this avoids). Register layout identical to the
/// loader's corrected decode (eb2bff5): {CAP, CTRL} pairs at +4/+8, count in
/// first CTRL[7:5], per-pair CTRL[2:0] index / CTRL[12:8] size (1 MiB << n),
/// CAP = supported-sizes bitmap (raw bit n = 2^n MB).
fn print_config_rebar(drv: &dyn Phys, instance: &str, bdf: Option<(u32, u32, u32)>) {
    let Some(did) = dev_id_from(instance) else {
        println!(
            "{} {}",
            tag("config-space ReBAR:"),
            yellow("no DEV_ in DeviceID - skipped")
        );
        return;
    };
    let Some((bus, dev, func)) = bdf else {
        println!(
            "{} {}",
            tag("config-space ReBAR:"),
            yellow("bdf not derivable from PnP bus/address properties - skipped")
        );
        return;
    };
    let Some(mcfg) = mcfg_base_for(bus) else {
        println!(
            "{} {}",
            tag("config-space ReBAR:"),
            yellow(&format!("no MCFG/MMCONFIG for bus {bus} - unavailable on this firmware"))
        );
        return;
    };
    let ecam = mcfg + ((bus as u64) << 20) + ((dev as u64) << 15) + ((func as u64) << 12);
    let win = match drv.map_physical(ecam, 1) {
        Ok(win) => win,
        Err(e) => {
            println!(
                "{} {}",
                tag("config-space ReBAR:"),
                yellow(&format!("ECAM map failed ({e}) - skipped"))
            );
            return;
        }
    };
    let rd = |off: u32| win.read32(off);
    let idword = rd(0);
    let (vid, cdid) = (idword & 0xffff, (idword >> 16) & 0xffff);
    if vid != 0x10de || cdid != did as u32 {
        println!(
            "{} {}",
            tag("config-space ReBAR:"),
            red(&format!(
                "ECAM page reads {vid:04x}:{cdid:04x}, expected 10de:{did:04X} - bdf mismatch, skipped"
            ))
        );
        return;
    }
    let rebar_hdr = || {
        tag(&format!(
            "config-space ReBAR (bus {bus} dev {dev} fn {func}):"
        ))
    };
    let mut off: u32 = 0x100;
    let mut found = false;
    let mut ff_stop: Option<u32> = None;
    let mut pcie_off: Option<u32> = None;
    for _ in 0..48 {
        // An SR-IOV VF's extended space (vfio-pci guest, e.g. geforce-sriov)
        // reads all-FF: cid=0xffff carries next=0xfff, which would step off to
        // 0xfff and read a u32 straddling the one mapped page - silent access
        // violation, nothing printed past the ranges block. Bare metal never
        // hits it (real chains end with next < 0x100 or cid == 0). Treat all-FF
        // as a terminator and keep every read inside [0x100, 0xffc].
        let hdr = rd(off);
        let cid = (hdr & 0xffff) as u16;
        if cid == 0 {
            break;
        }
        if cid == 0xffff {
            ff_stop = Some(off);
            break;
        }
        let next = (hdr >> 20) & 0xfff;
        if cid == 0x0010 && pcie_off.is_none() {
            pcie_off = Some(off);
        }
        if cid == 0x0015 {
            let first_ctrl = rd(off + 8);
            let n_bars = ((first_ctrl >> 5) & 0x7) as u32;
            println!(
                "{} cap @{} - {} resizable BAR(s)",
                rebar_hdr(),
                paint("36", &format!("{off:#06x}")),
                if n_bars > 0 {
                    green(&n_bars.to_string())
                } else {
                    yellow(&n_bars.to_string())
                }
            );
            for b in 0..n_bars {
                let cap = rd(off + 4 + 8 * b);
                let ctrl = rd(off + 8 + 8 * b);
                let size_idx = (ctrl >> 8) & 0x1f;
                let mut supported = String::new();
                for bit in (4..=23).rev() {
                    if cap & (1 << bit) != 0 {
                        if !supported.is_empty() {
                            supported.push('/');
                        }
                        // raw bit (n+4) = 2^n MiB (linux bytes_to_size =
                        // log2(bytes) - 20); CTRL[12:8] size_idx likewise -
                        // field round 2: 1f07 reads size_idx 4/8/5 with live
                        // windows 16/256/32 MiB, confirming 2^n MiB
                        let mib = 1u64 << (bit - 4);
                        if mib >= 1024 {
                            supported.push_str(&format!("{}G", mib / 1024));
                        } else {
                            supported.push_str(&format!("{}M", mib));
                        }
                    }
                }
                println!(
                    "  {} supported [{}] current {} MiB (size_idx {})",
                    paint("1;36", &format!("BAR{}", ctrl & 0x7)),
                    paint("36", &supported),
                    paint("93", &format!("{}", 1u64 << size_idx)),
                    paint("93", &size_idx.to_string())
                );
            }
            found = true;
            break;
        }
        if next < 0x100 {
            break;
        }
        if next > 0xffc {
            ff_stop = Some(next);
            break;
        }
        off = next;
    }
    if let Some(w) = ff_stop {
        println!(
            "{} {}",
            rebar_hdr(),
            yellow(&format!(
                "extended config reads all-FF at {w:#06x} - SR-IOV VF / virtualized function, extended caps unreadable here"
            ))
        );
    } else if !found {
        println!(
            "{} {}",
            rebar_hdr(),
            yellow("no 0x15 capability - card does not advertise resizable BAR (A4G/ReBAR board settings cannot resize this card's BAR1)")
        );
    }
    // Link capability line (field round 3): the OS-side Gen2 verification
    // pair. LnkSta is THE criterion (cmp170hx rule #1: LnkCap can read Gen2
    // while the link still trains Gen1; sysfs max_link_speed lies too).
    // Config offsets: LnkCap +0x0C, LnkCtl|LnkSta +0x10 (Sta in high word),
    // LnkCap2 +0x2C, LnkCtl2|LnkSta2 +0x30 (Sta2 in high word).
    // The PCIe capability usually lives in STANDARD space on NVIDIA (0x78,
    // not 0x60 - cmp170hx pcie-subsystem) - the extended walk above never
    // sees it. find_pcie_cap_off walks the standard chain first and the
    // extended chain as fallback; relative offsets are identical.
    if pcie_off.is_none() {
        pcie_off = find_pcie_cap_off(&rd);
    }
    if let Some(poff) = pcie_off {
        print_link_caps_line(&rd, poff, &format!("bus {bus} dev {dev} fn {func}"));
    } else {
        println!(
            "{} {}",
            tag("config-space link caps:"),
            yellow("no PCIe capability (0x10) found in the chain - skipped")
        );
    }
    drop(win);
}

/// Read-only XVE reset-control witness at PCI config 0x700. The GA102 bench
/// samples read 0xFFE with bit17=0 (hot reset and fundamental reset
/// decoupled) and bit17 not writable through config space. This is an
/// observation line only: ssdiag never writes config space here.
fn print_xve_reset_ctrl(drv: &dyn Phys, instance: &str, bdf: Option<(u32, u32, u32)>) {
    let Some(did) = dev_id_from(instance) else {
        return;
    };
    let Some((bus, dev, func)) = bdf else {
        return;
    };
    let Some(mcfg) = mcfg_base_for(bus) else {
        return;
    };
    let ecam = mcfg + ((bus as u64) << 20) + ((dev as u64) << 15) + ((func as u64) << 12);
    let Ok(win) = drv.map_physical(ecam, 1) else {
        return;
    };
    let rd = |off: u32| win.read32(off);
    let idw = rd(0);
    if idw & 0xffff != 0x10de || (idw >> 16) as u16 != did {
        println!(
            "{} {}",
            tag("XVE-RESET (config 0x700):"),
            yellow("ECAM page is not this function - skipped")
        );
        return;
    }
    let v = rd(0x700);
    if v == 0xFFFF_FFFF || v == 0 {
        println!(
            "{} = {} ({})",
            tag("XVE-RESET (config 0x700):"),
            hx32(v),
            yellow("no XVE reset-control window")
        );
        return;
    }
    let decoupled = (v >> 17) & 1 == 0;
    println!(
        "{} = {} bit17={} ({})",
        tag("XVE-RESET (config 0x700):"),
        hx32(v),
        paint("93", &((v >> 17) & 1).to_string()),
        if decoupled {
            green("hot/fundamental reset decoupled (bench sample; read-only witness)")
        } else {
            yellow("coupling bit set")
        }
    );
}

/// PCIe speed nibble -> human name (LnkCap[3:0] / LnkSta[3:0] / LnkCtl2[3:0]
/// share the encoding; LnkCap2 uses bit n = Gen n).
fn gen_name(g: u32) -> String {
    match g {
        1 => "Gen1".into(),
        2 => "Gen2".into(),
        3 => "Gen3".into(),
        4 => "Gen4".into(),
        5 => "Gen5".into(),
        0 => "Gen1?0".into(),
        _ => format!("Gen?{g}"),
    }
}

// ---------------------------------------------------------------- POWER (D-state witness)

/// Device instance ID of a devnode (the POWER section prints the root port).
fn cm_device_id(devinst: u32) -> Option<String> {
    let mut buf = [0u16; 256];
    let cr = unsafe { cm::CM_Get_Device_IDW(devinst, buf.as_mut_ptr(), buf.len() as u32, 0) };
    if cr != cm::CR_SUCCESS {
        return None;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..n]);
    if s.is_empty() { None } else { Some(s) }
}

/// PMCSR of one function as (raw, PowerState) - None when the config page is
/// unreadable or the chain carries no PM capability. `did` of None skips the
/// DeviceID check (bridges: the vendor ID alone identifies a real function).
fn read_pmcsr(drv: &dyn Phys, (bus, dev, func): (u32, u32, u32), did: Option<u16>) -> Option<(u32, u32)> {
    let mcfg = mcfg_base_for(bus)?;
    let ecam = mcfg + ((bus as u64) << 20) + ((dev as u64) << 15) + ((func as u64) << 12);
    let win = drv.map_physical(ecam, 1).ok()?;
    let rd = |off: u32| win.read32(off);
    let idw = rd(0);
    let real = match did {
        Some(d) => idw & 0xffff == 0x10de && (idw >> 16) as u16 == d,
        None => (idw & 0xffff) != 0xffff && (idw & 0xffff) != 0,
    };
    if !real {
        return None;
    }
    let mut p = (rd(0x34) & 0xfc) as u32;
    let mut out = None;
    for _ in 0..24 {
        if p == 0 || p > 0xfc || p + 0x10 > 0x100 {
            break;
        }
        let hdr = rd(p);
        if hdr & 0xff == 0x01 {
            // PMCSR needs a version >= 2 capability (word PMCAP+2 bits [2:0]);
            // a non-zero power state is only meaningful once PME-capable
            let ver = (rd(p) >> 16) & 0x7;
            if ver >= 2 {
                let raw = rd(p + 4);
                out = Some((raw, raw & 0x3));
            }
            break;
        }
        p = (hdr >> 8) & 0xfc;
    }
    out
}

fn dstate(s: u32) -> &'static str {
    match s {
        0 => "D0",
        1 => "D1",
        2 => "D2",
        _ => "D3",
    }
}

/// Colored D-state: D0 green (alive), D1/D2 yellow (intermediate), D3 red.
fn dstate_c(s: u32) -> String {
    match s {
        0 => green("D0"),
        1 | 2 => yellow(dstate(s)),
        _ => red("D3"),
    }
}

/// Decoded `CM_POWER_DATA` (CM_DRP_DEVICE_POWER_DATA / 0x1F) - the same
/// binary blob Device Manager renders under "Power data". x64 layout:
/// PD_Size@0, PD_MostRecentPowerState@4, PD_Capabilities@8, D1/D2/D3
/// latency@12/16/20, PD_PowerStateMapping[7]@24..52 (index 0 =
/// Unspecified, 1..6 = S0..S5), PD_DeepestSystemWake@52.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CmPowerData {
    size: u32,
    capabilities: u32,
    mapping: [u32; 7],
    deepest_wake: u32,
}

fn decode_cm_power_data(buf: &[u8]) -> Option<CmPowerData> {
    if buf.len() < 56 {
        return None;
    }
    let leaf = |off: usize| u32::from_le_bytes(buf[off..off + 4].try_into().unwrap());
    let size = leaf(0);
    if size < 56 || size as usize > buf.len() {
        return None;
    }
    let mut mapping = [0u32; 7];
    for (i, v) in mapping.iter_mut().enumerate() {
        *v = leaf(24 + i * 4);
    }
    Some(CmPowerData {
        size,
        capabilities: leaf(8),
        mapping,
        deepest_wake: leaf(52),
    })
}

/// Read-only devnode property read; None when absent/unreadable.
fn read_cm_power_data(devinst: u32) -> Option<CmPowerData> {
    let mut buf = [0u8; 64];
    let mut len = buf.len() as u32;
    let cr = unsafe {
        cm::CM_Get_DevNode_Registry_PropertyW(
            devinst,
            cm::CM_DRP_DEVICE_POWER_DATA,
            core::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
            0,
        )
    };
    if cr != cm::CR_SUCCESS || len < 56 {
        return None;
    }
    decode_cm_power_data(&buf[..(len as usize).min(buf.len())])
}

fn pd_state_name(s: u32) -> &'static str {
    match s {
        0 => "unspecified",
        1 => "D0",
        2 => "D1",
        3 => "D2",
        4 => "D3",
        _ => "?",
    }
}

fn pd_caps_summary(caps: u32) -> String {
    const BITS: [(u32, &str); 9] = [
        (0x001, "PDCAP_D0_SUPPORTED"),
        (0x002, "PDCAP_D1_SUPPORTED"),
        (0x004, "PDCAP_D2_SUPPORTED"),
        (0x008, "PDCAP_D3_SUPPORTED"),
        (0x010, "PDCAP_WAKE_FROM_D0_SUPPORTED"),
        (0x020, "PDCAP_WAKE_FROM_D1_SUPPORTED"),
        (0x040, "PDCAP_WAKE_FROM_D2_SUPPORTED"),
        (0x080, "PDCAP_WAKE_FROM_D3_SUPPORTED"),
        (0x100, "PDCAP_WARM_EJECT_SUPPORTED"),
    ];
    let mut names: Vec<&str> = Vec::new();
    for (bit, name) in BITS {
        if caps & bit != 0 {
            names.push(name);
        }
    }
    if names.is_empty() {
        String::from("none")
    } else {
        names.join(",")
    }
}

/// `S0->D0 S1->unspecified ... S5->D3` (PD_PowerStateMapping[1..7]).
/// D0 green; unspecified/intermediate yellow; D3 red (rail-off risk).
fn pd_mapping_summary(pd: &CmPowerData) -> String {
    let mut out = String::new();
    for (i, label) in ["S0", "S1", "S2", "S3", "S4", "S5"].iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let st = pd.mapping[i + 1];
        let shown = match st {
            1 => green("D0"),
            2 | 3 => yellow(pd_state_name(st)),
            4 => red("D3"),
            _ => yellow(pd_state_name(st)),
        };
        out.push_str(&format!("{label}->{shown}"));
    }
    out
}

fn print_cm_power_data(devinst: u32) {
    match read_cm_power_data(devinst) {
        Some(pd) => {
            println!(
                "{} card power data: caps={} ({})",
                tag("POWER:"),
                hx32(pd.capabilities),
                pd_caps_summary(pd.capabilities)
            );
            println!("{} card power mapping: {}", tag("POWER:"), pd_mapping_summary(&pd));
            println!(
                "{} {}",
                tag("POWER:"),
                yellow("power-data note: S4->D3 is hibernate full power-off; S3->D3 is the D3 target - rail loss when platform D3cold/_PR3 engages, not proven by this map alone")
            );
        }
        None => println!(
            "{} {}",
            tag("POWER:"),
            yellow("card power data unreadable (CM_DRP_DEVICE_POWER_DATA)")
        ),
    }
}

/// POWER section (v0.6.8, read-only): the card's PMCSR and the PMCSR of its
/// upstream root port. The platform SSDT puts `_PR3` on the PEG ports and
/// `_OFF` is PERST# + slot-rail-off (docs/evidence/tu106-1f07-acpi-dump/
/// ANALYSIS-ssdt02-power.md), so a port parked in D3 names a mechanism that
/// costs the unlock with no register write at all - and the same path is a
/// candidate for a card "vanishing" (#165). The PowerState bits [1:0] are
/// R/W, but nothing here writes them.
fn print_power_state(drv: &dyn Phys, devinst: u32, instance: &str, bdf: Option<(u32, u32, u32)>) {
    let card = match (dev_id_from(instance), bdf) {
        (Some(did), Some(bdf)) => read_pmcsr(drv, bdf, Some(did)),
        _ => None,
    };
    let card_msg = match card {
        Some((raw, s)) => format!("{} card PMCSR = {} ({raw:#06x})", tag("POWER:"), dstate_c(s)),
        None => format!(
            "{} {}",
            tag("POWER:"),
            yellow(&format!(
                "card config space unreadable ({})",
                if bdf.is_none() { "no bdf" } else { "no answer / no PM capability" }
            ))
        ),
    };
    println!("{card_msg}");
    print_cm_power_data(devinst);

    let mut parent = 0u32;
    if unsafe { cm::CM_Get_Parent(&mut parent, devinst, 0) } != cm::CR_SUCCESS {
        println!("{} {}", tag("POWER:"), yellow("root port: devnode has no parent - skipped"));
        return;
    }
    let pid = cm_device_id(parent).unwrap_or_default();
    let (pbus, paddr) = (
        cm_dword(parent, cm::CM_DRP_BUSNUMBER),
        cm_dword(parent, cm::CM_DRP_ADDRESS),
    );
    let Some((b, a)) = pbus.zip(paddr) else {
        println!(
            "{} {}",
            tag("POWER:"),
            yellow(&format!("root port {pid}: bus/address properties missing - skipped"))
        );
        return;
    };
    let pbdf = (b, (a >> 16) & 0x1F, a & 0xF);
    let ptag = pid.strip_prefix("PCI\\").unwrap_or(&pid)
        .split("&SUBSYS").next().unwrap_or("")
        .to_string();
    match read_pmcsr(drv, pbdf, None) {
        Some((raw, 3)) => println!(
            "{} root port {:02x}:{:02x}.{} {ptag} PMCSR = {} ({raw:#06x}) -> {}",
            tag("POWER:"),
            pbdf.0, pbdf.1, pbdf.2,
            red(dstate(3)),
            red("the platform _PR3/_OFF path is ENGAGED: PERST# asserted, slot rail off - the unlock cannot survive this state")
        ),
        Some((raw, s)) => println!(
            "{} root port {:02x}:{:02x}.{} {ptag} PMCSR = {} ({raw:#06x}) -> {}",
            tag("POWER:"),
            pbdf.0, pbdf.1, pbdf.2,
            dstate_c(s),
            green("rail intact (only D3cold of the port runs _OFF)")
        ),
        None => println!(
            "{} {}",
            tag("POWER:"),
            yellow(&format!("root port {:02x}:{:02x}.{} {ptag} PMCSR unreadable - skipped", pbdf.0, pbdf.1, pbdf.2))
        ),
    }
}

// ---------------------------------------------------------------- register dump

/// RTD3 policy read (v0.8.3, read-only, pairs with the POWER block): the
/// per-adapter Windows power-policy DWORD `EnableRuntimePowerManagement`
/// under the NVIDIA display adapter's driver key (issue #266). 0 = the
/// driver will not initiate runtime D3 for this card - the unlock-retaining
/// shape; absent or nonzero = the driver may park it, and a cleared canary +
/// factory SS after the handoff is the expected rail-off signature
/// (#37/#262) until the key is set (docs/faq.md#relock-winrtd3,
/// tools/disable-rtd3.ps1). Pure registry read, unelevated; the key index
/// under Control\Class changes whenever a driver is installed, so it is
/// resolved through the Enum key at run time, never hardcoded.
fn print_rtd3_key(instance: &str, devinst: u32) {
    match card_driver(instance, devinst) {
        Some(cd) => println!(
            "{} RTD3 policy = {} - EnableRuntimePowerManagement on the adapter driver key",
            tag("POWER:"),
            rtd3_verdict(cd.rtd3)
        ),
        None => println!(
            "{} {}",
            tag("POWER:"),
            yellow("RTD3 policy: driver key unresolvable (device not started / driver never installed this boot?)")
        ),
    }
}

// ---------------------------------------------------------------- register dump

const SS0_UNLOCK: u32 = 0x8888_8888;
const SS1_UNLOCK: u32 = 0x8;

/// TU11x (TU116/TU117) standard unlock state lives in the volatile fuse
/// shadow bank, not in Turing's `FEAT_OVR_SM_SPD` (SS0/SS1). The payload
/// opens four PLM gates and the host stage re-senses Row 0/1, enables
/// `EN_SW_OVERRIDE`, clears the three Gen3-disable shadows and the seven
/// `OPT_SM_SPEED_SELECT_*` shadows, then applies the XVE/XP Gen3 policy and
/// leaves the gates open. After the clean post-Gen3 FLR the FEAT block resets
/// to factory values (SS0/SS1 never mirror the fuse rows), so the OS-side
/// verdict must read the shadow/policy state instead.
const TU11X_FUSE_WDATA: u32 = 0x0002_100C;
const TU11X_EN_SW_OVERRIDE: u32 = 0x0002_1040;
const TU11X_OPT_DISABLE_GEN3_SPEED: u32 = 0x0002_1250;
const TU11X_OPT_PRIV_SEC_EN: u32 = 0x0002_1434;
const TU11X_OPT_PCIE_BOOT_GEN23_DIS: u32 = 0x0002_157C;
const TU11X_OPT_PCIE_BOOT_GEN3_DIS: u32 = 0x0002_1580;
const TU11X_OPT_GSP_DEBUG_DIS: u32 = 0x0002_174C;
const TU11X_OPT_SM_SPEED_SELECT_START: u32 = 0x0002_17D4;
const TU11X_OPT_SM_SPEED_SELECT_COUNT: u32 = 7;
const TU11X_XVE_PRIV_MISC1: u32 = 0x0008_841C;
const TU11X_XVE_LINK_CAP: u32 = 0x0008_8084;
const TU11X_XVE_LINK_CAP2: u32 = 0x0008_80A4;
const TU11X_XP3G_OVR0: u32 = 0x0008_E110;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Tu11xFuseState {
    en_sw: u32,
    gen3_speed_disable: u32,
    boot_gen23_dis: u32,
    boot_gen3_dis: u32,
    sm_speed_select_or: u32,
    priv_sec_en: u32,
    gsp_debug_dis: u32,
    fuse_wdata: u32,
    xp3g_ovr0: u32,
    priv_misc1: u32,
    lcap: u32,
    lcap2: u32,
}

impl Tu11xFuseState {
    fn shadows_ok(&self) -> bool {
        let is = |v: u32, want: u32| reg_readable(v) && v == want;
        is(self.fuse_wdata, 0)
            && is(self.en_sw, 1)
            && is(self.gen3_speed_disable, 0)
            && is(self.boot_gen23_dis, 0)
            && is(self.boot_gen3_dis, 0)
            && reg_readable(self.sm_speed_select_or)
            && self.sm_speed_select_or == 0
            && is(self.priv_sec_en, 1)
            && is(self.gsp_debug_dis, 1)
    }

    /// Gen3 policy witness: XP3G_OVR0=1 is written by the host policy stage
    /// and survives the clean FLR/driver init on the #382 field sample; the
    /// PRIV_MISC_1 policy bits (0x8800) are the fallback when OVR0 is
    /// unreadable. Stock TU117 reads both 0 before the transaction.
    fn policy_ok(&self) -> bool {
        (reg_readable(self.xp3g_ovr0) && self.xp3g_ovr0 == 1)
            || (reg_readable(self.priv_misc1)
                && (self.priv_misc1 & 0x0000_8800) == 0x0000_8800)
    }

    fn capability_ok(&self) -> bool {
        reg_readable(self.lcap)
            && reg_readable(self.lcap2)
            && (self.lcap & 0xF) >= 3
            && (self.lcap2 & 0x8) != 0
    }

    fn unlocked(&self) -> bool {
        self.shadows_ok() && self.policy_ok() && self.capability_ok()
    }
}

fn tu11x_fuse_state(rd: &dyn Fn(u32) -> u32) -> Tu11xFuseState {
    let mut sm_speed_select_or = 0u32;
    for index in 0..TU11X_OPT_SM_SPEED_SELECT_COUNT {
        sm_speed_select_or |= rd(TU11X_OPT_SM_SPEED_SELECT_START + index * 4);
    }
    Tu11xFuseState {
        en_sw: rd(TU11X_EN_SW_OVERRIDE),
        gen3_speed_disable: rd(TU11X_OPT_DISABLE_GEN3_SPEED),
        boot_gen23_dis: rd(TU11X_OPT_PCIE_BOOT_GEN23_DIS),
        boot_gen3_dis: rd(TU11X_OPT_PCIE_BOOT_GEN3_DIS),
        sm_speed_select_or,
        priv_sec_en: rd(TU11X_OPT_PRIV_SEC_EN),
        gsp_debug_dis: rd(TU11X_OPT_GSP_DEBUG_DIS),
        fuse_wdata: rd(TU11X_FUSE_WDATA),
        xp3g_ovr0: rd(TU11X_XP3G_OVR0),
        priv_misc1: rd(TU11X_XVE_PRIV_MISC1),
        lcap: rd(TU11X_XVE_LINK_CAP),
        lcap2: rd(TU11X_XVE_LINK_CAP2),
    }
}

fn is_tu11x_die(boot0: u32) -> bool {
    matches!(turing_die(boot0), Some(d) if d.name == "TU116" || d.name == "TU117")
}

// READOUT at 0x409668 per nlzy turing-unlock (TU_FEAT_READOUT).
// Turing Quadro override: 0x409654 = FEAT_OVR_QUADRO (same field layout as
// Ampere/Ada 0x823808), 0x409660 = FECS_FEATURE_READOUT (same role as 0x823814).
// 0x409658/0x40965C are the ECC-shaped override words (same relative layout as
// 0x82380C/0x823810). The last three have no public TU10x header name: 670/688
// read 0xffffff8f (PLM-shaped) and 684 is per-card variable.
const FEAT_TURING: [(&str, u32); 11] = [
    ("PLM", 0x0040_9650),
    ("QUADRO", 0x0040_9654),
    ("ECC", 0x0040_9658),
    ("ECC_1", 0x0040_965C),
    ("READOUT_0", 0x0040_9660),
    ("SS0", 0x0040_9664),
    ("READOUT", 0x0040_9668),
    ("SS1", 0x0040_966C),
    ("UNK_670", 0x0040_9670),
    ("UNK_684", 0x0040_9684),
    ("UNK_688", 0x0040_9688),
];
const FEAT_AMPADA: [(&str, u32); 4] = [
    ("PLM", 0x0082_3804),
    ("SS0", 0x0082_381C),
    ("SS1", 0x0082_3820),
    ("READOUT_1", 0x0082_3818),
];
/// Hopper GH100 (H100/H200, die 0x180) is mapped to this same bank for the
/// read-only full scan (2026-12-28 H200 inventory, 10de:2335); no unlock path.
/// Blackwell GB20x uses the *same* 0x823xxx bank as Ampere/Ada (issue #168,
/// GB206 `10de:2d04`: PLM `0xfffffb8f`, SS0 `0x06277073`, SS1 `0x00025005`,
/// READOUT_1 `0x00c36180`). Kept as its own table because the readout decode
/// and the rate law differ (§1 of docs/blackwell-gb20x-status.md) and the
/// transaction can never run on this die (no GB20x SEC2 booter).
const FEAT_BLACKWELL: [(&str, u32); 4] = [
    ("PLM", 0x0082_3804),
    ("SS0", 0x0082_381C),
    ("SS1", 0x0082_3820),
    ("READOUT_1", 0x0082_3818),
];
/// Blackwell-only read-only surface: the fuse selectors behind the bank, the
/// override master switch, the Quadro secure-write word, the inert issue-rate
/// modifier and the empty SEC2 PLM. On Ampere/Ada these read different (or are
/// absent) values, so they are printed only for a blackwell die.
const BLACKWELL_ROWS: [(&str, u32); 14] = [
    ("FUSE_EN_SW_OVERRIDE", 0x0082_0040),
    ("FUSE_SS_PLM", 0x0082_00FC),
    ("SECURE_FEAT_OVR_QUADRO_WR", 0x0082_038C),
    ("FUSE_SS_DP", 0x0082_0224),
    ("FUSE_SS_FFMA", 0x0082_059C),
    ("FUSE_SS_FMLA16", 0x0082_07D4),
    ("FUSE_SS_FMLA32", 0x0082_07D8),
    ("FUSE_SS_IMLA0", 0x0082_07DC),
    ("FUSE_SS_IMLA1", 0x0082_07E0),
    ("FUSE_SS_IMLA2", 0x0082_07E4),
    ("FUSE_SS_IMLA3", 0x0082_07E8),
    ("FUSE_SS_IMLA4", 0x0082_07EC),
    ("SM_ISSUE_RATE_MODIFIER", 0x0050_4204),
    ("SEC2_PLM", 0x0084_03C4),
];
/// `FEAT_READOUT_1` is NOT nine contiguous 3-bit fields: the fields sit at
/// these bit offsets, with gaps at bit 6 and bits 27:25 (measured on GB202,
/// reproduced byte-identically on GB206/GB203M). The contiguous decode yields
/// out-of-range 6s. Field order imla0 fmla16 fmla32 ffma imla1 imla2 imla3
/// imla4 DP.
const READOUT1_SHIFT: [u32; 9] = [0, 3, 7, 10, 13, 16, 19, 22, 28];
/// Readable-at-PL0 core/debug block. Data-driven on purpose: add rows here
/// as the debug surface grows. VGA/MMU_PLM/FUSE_VER_DECODE from the loader
/// M1 sample table; the rest cross-checked against the reference unlockers.
const CORE_ROWS: [(&str, u32); 20] = [
    ("PMC_BOOT_0", 0x0000_0000),
    ("PSTRAPS_SET0", 0x0010_1000),
    ("PSTRAPS_SET1", 0x0010_100C),
    ("FB_SIZE_MIB", 0x0011_83A4),
    ("GFW_PLM", 0x0011_8128),
    ("GFW_SCRATCH", 0x0011_8234),
    ("BSI_SCRATCH15", 0x0011_80FC),
    ("VGA_WORKSPACE", 0x0062_5F04),
    ("WPR2_LO", 0x001F_A824),
    ("WPR2_HI", 0x001F_A828),
    ("MMU_PLM", 0x001F_A7C8),
    ("MMU_LOCK_LO", 0x001F_A82C),
    ("MMU_LOCK_HI", 0x001F_A830),
    ("GSP_CPUCTL", 0x0011_0100),
    ("GSP_EXCI", 0x0011_00D0),
    ("SEC2_CPUCTL", 0x0084_0100),
    ("SEC2_MBOX0", 0x0084_0040),
    ("SEC2_MBOX1", 0x0084_0044),
    ("SEC2_EXCI", 0x0084_00D0),
    ("FUSE_VER_DECODE", 0x0082_41C0),
];
/// Privileged block - usually badf at PL0, still worth the record.
const PRIV_ROWS: [(&str, u32); 2] =
    [("FUSE_OPT_FEATURE_OVR", 0x0082_03F0), ("FUSE_VER", 0x0082_4140)];

/// Reset canary (issues #164/#165). The loader writes these two PBUS
/// software-scratch words AFTER its FLR; any FLR, SBR or rail-off clears
/// them, and the open driver never writes this pair (only index 0x1E, in the
/// drain path). Read together with the FEAT values: canary intact + SS gone
/// = a plain write with no reset; canary cleared + SS intact = a reset the
/// AON island survived (FLR/SBR class); both gone = rail-off / full-chip
/// reset, or a write that merely looks like one.
///
/// Offsets follow `NV_PBUS_SW_SCRATCH(i) = 0x1400 + i*4` (dev_bus.h; same
/// formula on Turing/Ampere/Ada), i.e. 0x1480/0x1484 = indices 0x20/0x21.
/// The first build used 0x140020/0x140024 - a mix-up with the register
/// *block* base 0x140000 - and read 0xbadf5040 even from a healthy chip.
const CANARY_A: u32 = 0x0000_1480;
const CANARY_B: u32 = 0x0000_1484;
const CANARY_MAGIC_A: u32 = 0x0164_C0DE;
const CANARY_MAGIC_B: u32 = 0x0165_CAFE;

/// `intact` / `cleared` / `partial` / `other` / `unreadable`. `partial` is a
/// half-surviving pair - a narrow-domain reset, or a devinit that rewrote
/// one of the two words.
fn canary_state(rd: &dyn Fn(u32) -> u32) -> &'static str {
    let (a, b) = (rd(CANARY_A), rd(CANARY_B));
    let poison = |v: u32| v == 0xFFFF_FFFF || v >> 16 == 0xBADF;
    if poison(a) && poison(b) {
        return "unreadable";
    }
    match (a == CANARY_MAGIC_A, b == CANARY_MAGIC_B) {
        (true, true) => "intact",
        (false, false) if a == 0 && b == 0 => "cleared",
        (false, false) => "other",
        _ => "partial",
    }
}
/// Ada four-write chain targets (WPR_CFG -> FBPA -> WPR -> FEAT).
const ADA_ROWS: [(&str, u32); 3] = [
    ("WPR_PLM", 0x001F_A7C4),
    ("WPR_CFG_PLM", 0x001F_A7CC),
    ("FBPA_PLM", 0x009A_0148),
];
/// AD10x 64G-BAR1 line (CYA/CFG must go through SEC2; host writes dropped).
const AD1X_ROWS: [(&str, u32); 4] = [
    ("AD1X_CYA", 0x0008_8724),
    ("AD1X_CFG", 0x0008_8DCC),
    ("AD1X_XVE_PLM", 0x0008_8FF4),
    ("AD1X_BAR1_CAP_MIRROR", 0x0008_8BBC),
];
/// Ada fuse-controller / TPC-disable block (KohakUnlock issue #16 map, 2026-11-02:
/// 12 fuse PLMs live at 0x8200d0..fc on AD10x — unlike GA100's 0x820050/54;
/// DEBUGCTRL bit1 switches FUSECTRL to the RIR macro per ga100_rir.c). Read-only
/// probe for the soft-disable question: cut-down TPCs with DEFECT=0 are
/// candidates for the _CP shadow path (GA100 precedent) — see
/// docs/open-questions.md. badf on non-Ada dies is expected and is data.
/// The per-GPC TPC words themselves are in the `tpc` section (dump_tpc).
const ADA_FUSE_ROWS: [(&str, u32); 9] = [
    ("FUSE_CTRL", 0x0082_0000),
    ("FUSE_ADDR", 0x0082_0004),
    ("FUSE_REG_50", 0x0082_0050),
    ("FUSE_REG_54", 0x0082_0054),
    ("FUSE_DEBUGCTRL", 0x0082_0060),
    ("DISABLE_FUSE_PROG", 0x0082_007C),
    ("OPT_GPC_DISABLE", 0x0082_0350),
    ("OPT_GPC_DEFECTIVE", 0x0082_05C4),
    ("CTRL_OPT_9C8", 0x0082_09C8),
];
/// Per-GPC TPC floorsweep surface. STATUS at 0x820c38+4g is the effective
/// fused mask — bit n SET = TPC n of GPC g fused OFF (five-die SM-count
/// verified 2026-11-21: GA102 82SM/GA106 28SM/AD107 24SM/AD102 128SM exact;
/// the verdict lines always counted it this way). CTRL at 0x820838+4g is the
/// writable override — exactly the pair nvgpu drives in tpc_gv11b.c (write
/// CTRL, poll STATUS until equal), so the pair semantics are driver-sourced,
/// not inferred. The OPT/DEFECT banks are printed raw: 0x820350/0x8205c4 are
/// documented GPC-level masks (gpcprobe/Consensus-Protocol, 15-card
/// validation), while a per-GPC assignment inside the banks is still
/// probe-derived (KohakUnlock#16) — see docs/open-questions.md #13.
const TPC_CTRL_BASE: u32 = 0x0082_0838;
const TPC_STATUS_BASE: u32 = 0x0082_0C38;
const TPC_BANK_A: u32 = 0x0082_03A0;
const TPC_BANK_B: u32 = 0x0082_05C0;
const OPT_GPC_DISABLE: u32 = 0x0082_0350;
const OPT_GPC_DEFECTIVE: u32 = 0x0082_05C4;
const TPC_MAX_GPC: u32 = 8;
/// cmp170hx 26-register PLM survey (union across references; GA100-era
/// addresses - on other dies expect badf or benign values, that IS data).
const PLM_SURVEY: [u32; 26] = [
    0x0082_00D0, 0x0082_00D4, 0x0082_00D8, 0x0082_00DC, 0x0082_00E0, 0x0082_00E4,
    0x0082_00E8, 0x0082_00EC, 0x0082_00F0, 0x0082_00F4, 0x0082_00FC,
    0x0082_3800, 0x0082_3804, 0x0082_3B00,
    0x009A_0008, 0x009A_000C, 0x009A_0148, 0x009A_014C, 0x009A_0168, 0x009A_03F0,
    0x009A_0554, 0x009A_0BFC,
    0x0010_0B10, 0x0010_0B38, 0x0010_0B84, 0x0010_0B9C,
];
/// Ampere/Ada FEAT sweep (loader M1 cluster) minus rows FEAT_AMPADA has.
const AMPADA_SWEEP: [u32; 9] = [
    0x0082_3800, 0x0082_3808, 0x0082_380C, 0x0082_3810, 0x0082_3814, 0x0082_3824,
    0x0082_3828, 0x0082_382C, 0x0082_3B00,
];
/// Ampere/Ada FEAT tail (ga102 dev_fuse.h:7618-7650): the GFX speed select,
/// its readout, MEMQUAL and the two separate PLM gates (0x823b04/0x823b18).
/// Printed by default so the full 0x823800..0x823838 block plus gates is
/// covered without needing --fuse-window.
const AMPADA_FEAT_TAIL: [(&str, u32); 5] = [
    ("GFX_SPEED_SELECT", 0x0082_3830),
    ("READOUT_3", 0x0082_3834),
    ("MEMQUAL", 0x0082_3838),
    ("GFX_SPEED_PLM", 0x0082_3B04),
    ("MEMQUAL_PLM", 0x0082_3B18),
];
/// PCIe link block, BAR0 mirrors of XVE config space (field round 3 union:
/// cmp50hx patch04 + cmpunlocker 0007 + gpu-unlock-bar1 + AD102 L2 research).
/// XVE shadow base 0x88000, so config CAP_EXP+0x0C (LnkCap) maps to 0x88084
/// and so on; the policy registers are the endpoint-side half of CMP Gen2
/// upgrades (docs/research/cmp-gen2-sm-unlock-assessment.md §1). 2026-12-09
/// xrip/cmp50hx-unlock#78 added the capability-adoption semantics:
/// XVE_OVR_LTSSM=6 is a one-shot kick, PL_LINK_RATE bit20/bit16 are latches
/// cleared by a full D3->D0, and the XP3G gate is not required for the
/// policy+kick route. On a consumer die these read stock/benign - that IS
/// the family answer.
const PCIE_LINK_ROWS: [(&str, u32); 16] = [
    ("LNKCAP", 0x0008_8084),
    ("LNKCTL_LNKSTA", 0x0008_8088),
    ("LNKCAP2", 0x0008_80A4),
    ("LNKCTL2_LNKSTA2", 0x0008_80A8),
    ("PRIV_MISC_1", 0x0008_841C),
    ("VSEC_DEVICE", 0x0008_860C),
    ("VSEC_HIERARCHY", 0x0008_8610),
    ("XVE_OVR_LTSSM", 0x0008_872C),
    ("XVE_B_PLM", 0x0008_8AB4),
    ("XVE_D0_PLM", 0x0008_8FE8),
    ("XVE_D4_PLM", 0x0008_8FEC),
    ("XVE_D8_PLM", 0x0008_8FF0),
    ("XVE_C_PLM", 0x0008_8FF8),
    ("LINK_CONFIG_0", 0x0008_C040),
    ("PL_LINK_RATE", 0x0008_C1C0),
    ("CYA_0_DISG2", 0x0008_C2C0),
];
/// XP3G fuse-override block: status base 0x8e100, override-enable 0x8e110,
/// value 0x8e120 (slot n at base+4n), PLMs 0x8e1b0..bc. XP3G_PLM0 gates the
/// XP3G VAL/OVR writes only: xrip/cmp50hx-unlock#78 (2026-12-09) showed the
/// 50HX policy+kick adoption succeeds with XP3G_PLM0 closed and VAL0/OVR0
/// untouched (the gate never opened in user-mode). An all-ones PLM read
/// during a PnP teardown is an unmapped BAR0, not OPEN - check BOOT_0.
const XP3G_ROWS: [(&str, u32); 10] = [
    ("XP3G_STATUS0", 0x0008_E100),
    ("XP3G_STATUS3", 0x0008_E10C),
    ("XP3G_OVR0", 0x0008_E110),
    ("XP3G_OVR3", 0x0008_E11C),
    ("XP3G_VAL0", 0x0008_E120),
    ("XP3G_VAL3", 0x0008_E12C),
    ("XP3G_PLM0", 0x0008_E1B0),
    ("XP3G_PLM4", 0x0008_E1B4),
    ("XP3G_PLM8", 0x0008_E1B8),
    ("XP3G_PLMC", 0x0008_E1BC),
];
/// Fuse/OPT region union: the Gen2 fuse wall (OPT_GEN23 = pure OTP sense,
/// no write port; OPT_GEN3/MAGIC logged-never-written by 0007), the
/// GPC-disable shadow, the AD102 L2 disable-mask layer (aajax.top research:
/// effective = fuse layer | SW mask), plus where the consumer TPC/GPC
/// disable would live if a PR#55-style shadow override exists at all.
const OPT_FUSE_ROWS: [(&str, u32); 7] = [
    ("OPT_GPC_DISABLE", 0x0082_0350),
    ("OPT_MAGIC", 0x0082_0520),
    ("OPT_GEN23", 0x0082_057C),
    ("OPT_GEN3", 0x0082_0580),
    ("L2_CANDIDATE", 0x0082_1200),
    ("L2_SW_MASK", 0x0082_2080),
    ("L2_EFF_MASK", 0x0082_2900),
];
/// cmpunlocker PR#55's GA100 per-GPC SM override/status banks (0xff to
/// 0x820a40+4*gpc, status at 0x820c38+4*gpc). On 20-40 series expect badf -
/// the existence/nonexistence answer per die, read-only. Round 6 (JeusChrit
/// 11-21): the OVR role in `RECONF & ~OVR` is THIS bank (0x820a40+4g),
/// not the CTRL 0x820838 pair - and AD102/AD103 6-page dumps show a live
/// decoded island 0x820a40..0x820abc (32 words, zero) between badf5040
/// strips, so the face sweeps the full 0x820a00..0x820b1c region.
const GA100_SM_OVR_BASE: u32 = 0x0082_0A00;
const GA100_SM_OVR_ISLAND: u32 = 0x0082_0A40; // live decoded strip on Ada
const GA100_SM_OVR_REGION_WORDS: u32 = 72; // 0x820a00..0x820b1c inclusive
const GA100_SM_STATUS_BASE: u32 = 0x0082_0C38;
/// #237 round 6: OBJFUSE +0x248 companion words (0x557bd4, called right
/// after OBJFUSE +0x228 in 0x6c7334) - dispatch on fbp: 0x821224 one path,
/// 0x8220c0/c4 for fbp<2, 0x822100+4*fbp for fbp>=2. All 0 on the AD103
/// capture; swept here so cut-L2 captures (4090/3060) classify them.
const OBJFUSE_248_ROWS: [(&str, u32); 7] = [
    ("OBJ248_821224", 0x0082_1224),
    ("OBJ248_FBP0", 0x0082_20C0),
    ("OBJ248_FBP1", 0x0082_20C4),
    ("OBJ248_FBP2", 0x0082_2100),
    ("OBJ248_FBP3", 0x0082_2104),
    ("OBJ248_FBP4", 0x0082_2108),
    ("OBJ248_FBP5", 0x0082_210C),
];

/// GA100 VFI dictionary round (docs/reading-notes.md "GA100 电压故障注入
/// (VFI) 考据", 2026-11-11). kate-land/ga100vfi published the GA100
/// fuse-controller map and the block is cross-family shared IP - the
/// published `NV_FUSE_OPT_FEATURE_FUSES_OVERRIDE_DISABLE` sits at 0x8203f0
/// exactly like our TU106 PRIV_ROWS word, and the SM_SPEED_SELECT offsets
/// match BLACKWELL_ROWS bit-for-bit - so the whole dictionary is a Rosetta
/// probe for consumer dies. badf5040 = word exists behind a PLM; a plain
/// value = read it with GA100 semantics; 0xffffffff/badf1100 = not decoded
/// here (the AD10x fuse-PLM relocation precedent says absence != relocated
/// never). `NV_FUSE_OPT_` prefix dropped throughout.
const GA100_FUSECTL_ROWS: [(&str, u32); 13] = [
    ("FUSECTRL", 0x0082_0000),
    ("FUSEADDR", 0x0082_0004),
    ("EN_SW_OVERRIDE", 0x0082_0040),
    ("FUSEDEBUG", 0x0082_0060),
    ("CRC_STATUS", 0x0082_0070),
    ("ENABLE_FUSE_PROG_STAT", 0x0082_0078),
    ("DISABLE_FUSE_PROG_STAT", 0x0082_007C),
    ("DISABLE_SW_OVR_STAT", 0x0082_0084),
    ("FUSEWDATA_PLM", 0x0082_00F4),
    ("FUSECTRL_PLM", 0x0082_00F8),
    ("FUSEOPT_PLM", 0x0082_00FC),
    ("RING_GLOBAL_CTL", 0x0012_0060),
    ("RING_RESET_PLM", 0x0012_00A0),
];
/// The 17 row0/1-derived security aliases behind the "goldilocks" glitch
/// state (glitch-loop/EXAMPLES.md) plus the two words the write route needs
/// (SECURE_FUSE_WDATA_WR_SECURE is the last PLM the GA100VFI chain clears;
/// DEVID_SW_OVERRIDE_DIS gates the PCI ID override). FEATURE_FUSES_OVERRIDE
/// _DISABLE (0x8203f0) is NOT listed here: it is already probed as PRIV_ROWS
/// FUSE_OPT_FEATURE_OVR and used to print twice (#237 round-4 dedupe).
const GA100_SEC_ALIAS_ROWS: [(&str, u32); 19] = [
    ("DEBUG_FEAT_SW_OVR_EN", 0x0082_0148),
    ("IST_DEBUG_FA", 0x0082_0158),
    ("PRIV_SEC_EN", 0x0082_0434),
    ("SECURE_PRI_SRC_ISO_EN", 0x0082_0410),
    ("PRIVKEY_ACC_DIS", 0x0082_0324),
    ("SFK_ACC_DIS", 0x0082_05A8),
    ("SECURE_PMU_DEBUG_DIS", 0x0082_0640),
    ("SECURE_SECENG_DEBUG_DIS", 0x0082_063C),
    ("SECURE_NVDEC_DEBUG_DIS", 0x0082_0644),
    ("SECURE_MINION_DEBUG_DIS", 0x0082_06FC),
    ("SECURE_GSP_DEBUG_DIS", 0x0082_074C),
    ("HDCP_RAM_ACCESS_DIS", 0x0082_07F4),
    ("DEBUG_SW_OVR_EN", 0x0082_0E20),
    ("XV2CLK_RETIME_DIS", 0x0082_1064),
    ("SECURE_FUSE_RESENSE_DIS", 0x0082_1058),
    ("SECURED_BURN_FEAT_EN", 0x0082_1108),
    ("SECURE_XUSB_DEBUG_DIS", 0x0082_0B98),
    ("SECURE_FUSE_WDATA_WR_SEC", 0x0082_048C),
    ("DEVID_SW_OVR_DIS", 0x0082_0584),
];
/// Fused per-op-class SM speed selects - the fuse-level siblings of our
/// runtime SS0/SS1 (`FEAT_OVR_SM_SPD`): same segmentation semantics, two
/// implementation layers. Offsets identical to BLACKWELL_ROWS FUSE_SS_*;
/// this table prints for every die so Turing/Ampere/Ada get the answer too.
const GA100_SPEED_SEL_ROWS: [(&str, u32); 9] = [
    ("SM_SPEED_SELECT_DP", 0x0082_0224),
    ("SM_SPEED_SELECT_FFMA", 0x0082_059C),
    ("SM_SPEED_SELECT_FMLA16", 0x0082_07D4),
    ("SM_SPEED_SELECT_FMLA32", 0x0082_07D8),
    ("SM_SPEED_SELECT_IMLA0", 0x0082_07DC),
    ("SM_SPEED_SELECT_IMLA1", 0x0082_07E0),
    ("SM_SPEED_SELECT_IMLA2", 0x0082_07E4),
    ("SM_SPEED_SELECT_IMLA3", 0x0082_07E8),
    ("SM_SPEED_SELECT_IMLA4", 0x0082_07EC),
];
/// STATUS_OPT_* effective-value scalars (the words the GA100VFI loop
/// monitors for glitch-state classification). Arrays print as bases below.
const GA100_STATUS_OPT_ROWS: [(&str, u32); 20] = [
    ("STAT_HALF_FBPA", 0x0082_0C00),
    ("STAT_DISPLAY", 0x0082_0C04),
    ("STAT_DISP_HEAD", 0x0082_0C08),
    ("STAT_NVJPG", 0x0082_0C0C),
    ("STAT_HALF_LTC", 0x0082_0C10),
    ("STAT_FBIO", 0x0082_0C14),
    ("STAT_FBPA", 0x0082_0C18),
    ("STAT_GPC", 0x0082_0C1C),
    ("STAT_PERLINK", 0x0082_0C20),
    ("STAT_NVDEC", 0x0082_0C24),
    ("STAT_SEC", 0x0082_0C28),
    ("STAT_PCIE_LANE", 0x0082_0C2C),
    ("STAT_SPARE_FS", 0x0082_0C30),
    ("STAT_FB_CONFIG", 0x0082_0C34),
    ("STAT_FBP", 0x0082_0D38),
    ("STAT_NVENC", 0x0082_0D68),
    ("STAT_GC6_ISLAND", 0x0082_0D6C),
    ("STAT_NVLINK", 0x0082_0DB8),
    ("STAT_SYS_PIPE", 0x0082_0E30),
    ("STAT_OFA", 0x0082_0E34),
];
/// STATUS_OPT_* arrays (GA100 16 PES words, 16 ROP/L2 words, 32 per-GPC TPC
/// mask words). TPC words 0..7 sit on dump_tpc's STATUS base - that section
/// only runs for ampere/ada, this one covers every die, which is the point.
const GA100_PES_STATUS_BASE: u32 = 0x0082_0DBC;
/// Per-FBP LTC (L2 partition) mask, 2-bit per FBP: G(fbp) = (~word) &
/// ((1<<N)-1), N = LTCs/FBP from PTOP 0x22450 low 5 bits (#237: MemorySystem
/// +0x930 0x4a94d4; the label "ROP_L2" was a misnomer - no ROP here).
const GA100_LTC_FBP_STATUS_BASE: u32 = 0x0082_0D70;
const GA100_TPC_STATUS_BASE: u32 = 0x0082_0C38;

/// Issue #237 round (JeusChrit, 595.44.15 GSP + VBIOS disassembly, AD103
/// 6-page capture; docs/evidence/ad103-2704/): GPC-indexed arrays run
/// gpc = 0..11 on AD102-class dies (12 GPC slots) - all GPC arrays here now
/// sweep 12. New faces, disassembly-sourced: per-GPC ROP mask (Graphics-
/// Manager +0x138, query type 10), TPC RECONFIG RAM (RPR v2: the Ada RPR
/// layout is 0x822800+4g; 0x820788+4g is the separate RECONF fuse layer,
/// live on Ada GPC0/1, per #237's OPT/RECONF/OVR model), the VF/Speedo trims
/// (ClockManager +0x2f0, 10-bit words = signed 6-bit + 4-bit fields - the
/// UV-relevant knobs, issue #147), the VBIOS app08 override-pair region
/// (0x6ae4 writes 64 (Data, Control|=1) pairs at PL2 after checking
/// 0x823b24/28 bit6 - which also settles the stock EN_SW_OVERRIDE=1
/// mystery: app08 writes 0x820040=1 itself on every boot), and the PLM
/// write-enable bits (0x8200f8 bit4 = PL0 write enable, checked by the
/// TU102/TU116 OBJBSP writer 0x215ca0; 0x823b24/28 bit6 = PL2).
const AD10X_ROP_PER_GPC_BASE: u32 = 0x0082_2880;
const AD10X_TPC_RECONFIG_BASE: u32 = 0x0082_2800;
const CLK_VF_SPEEDO_TRIMS: [u32; 7] = [
    0x0082_13A0, 0x0082_13A4, 0x0082_13A8, 0x0082_13AC, 0x0082_13B0, 0x0082_13B4, 0x0082_13B8,
];
const VBIOS_OVR_PAIR_REGIONS: [(u32, u32); 2] = [(0x0082_2148, 23), (0x0082_2300, 41)];
const PLM_PL0_WE: u32 = 0x0082_00F8; // bit4 = PL0 write enable
const HOPPER_FUSEROWS_APPROVED_DEVID: u16 = 0x2330; // H100 GH100, owner-approved 2026-12-28

/// Gate Hopper `--fuserows` (WRITE MODE): H100 only, host-write gate open.
/// The owner approved fuse-row scanning for H100 GH100 (10de:2330) on
/// 2026-12-28. Keep H200 (10de:2335) and other/closed-PLM Hopper cards
/// refused with zero writes.
fn hopper_fuserows_gate(fcp: u32, devid: Option<u16>) -> Result<(), String> {
    let pl0_we = (fcp >> 4) & 1;
    if devid == Some(HOPPER_FUSEROWS_APPROVED_DEVID) {
        if pl0_we != 0 {
            return Ok(());
        }
        return Err(format!(
            "FUSECTRL_PLM {} bit4={} - PL0-write CLOSED: FUSEADDR writes are PLM-gated, row dump blocked",
            hx32(fcp),
            pl0_we
        ));
    }
    let label = match devid {
        Some(0x2335) => "H200 GH100 (10de:2335) remains refused".to_string(),
        Some(d) => format!("10de:{d:04x} is not the owner-approved H100 (10de:2330)"),
        None => "device id unknown; not the owner-approved H100 (10de:2330)".to_string(),
    };
    Err(format!(
        "{label}; FUSECTRL_PLM {} bit4={} ({})",
        hx32(fcp),
        pl0_we,
        if pl0_we != 0 {
            "host-write open"
        } else {
            "PL0-write CLOSED: FUSEADDR writes are PLM-gated"
        }
    ))
}
const PLM_PL2_WE: [u32; 2] = [0x0082_3B24, 0x0082_3B28]; // bit6 = PL2 write enable
/// GB20x PES/OFA moved house (HAL 67-71): 0x820dbc is GA100/Ampere/Ada
/// only - which is exactly why our GB206 sweeps read all-badf there.
const GB20X_PES_STATUS_BASE: u32 = 0x0082_2A78;
const GB20X_OFA_DISABLE: u32 = 0x0082_2A68;

/// #237 round 3 (2026-11-16): the 4090 L2-slice cut is FLAT BAR0 after all
/// - the "mapped aperture +0x2c" record path resolves to NV_LTC_PRI_BASE
/// 0x00140000 + 0x2000*K, so the per-LTC 4-bit LTS (L2 slice) mask is
/// (~(val >> 10)) & 0xf at 0x0014002c + 0x2000*K (K = LTC index, 0..11 on
/// AD102 / 0..7 on AD103), broadcast word at 0x0017e02c (NV_PLTCG_LTCS).
/// Other HAL readers on the same register: bits 9:8, complemented bits
/// 15:10 & 0x3f. No writers found in app01/07/08 or GSP - boot-static.
const LTS_LTC0_SLICE: u32 = 0x0014_002C;
const LTS_LTC_STRIDE: u32 = 0x2000;
const LTS_LTC_SLOTS: u32 = 12;
const LTS_BROADCAST: u32 = 0x0017_E02C;

/// #237 round 4 (2026-11-20, AD102 4090 first live LTS readout): the per-FBP
/// L2 arrays on Ada are the (LTC[2f+1]<<4)|LTC[2f] packing of the per-LTC
/// disable nibbles at 0x14002c+0x2000*K bits[13:10] - the 4090 proves the
/// identity (nibbles 1/8/2/4... pack to 0x81/0x42/0x24/0x18 = the words at
/// 0x821200/0x822900). MemorySystem +0x940 (0x4ab728 on AD102/AD103) builds
/// exactly this byte; GH100/GB20x (0x4ac6ec) read 0x822900+4*fbp directly.
/// sw/eff sit +0x880 apart - the Page-2 rule (same as per-GPC ROP
/// 0x822000 -> 0x822880). GA100 dict's 0x8202c4/0x8205e8 moved on Ada.
const AD10X_L2_CAND_FBP: u32 = 0x0082_1200; // OPT_ROP_L2_DISABLE_FBP[0..5] (stage-1 fuse; GB20x caveat below)
const AD10X_L2_SW_FBP: u32 = 0x0082_2080; // CTRL_OPT_ROP_L2_FBP[0..5] (RPR 37-42, OBJFUSE +0x228)
const AD10X_L2_EFF_FBP: u32 = 0x0082_2900; // STATUS_OPT_ROP_L2_FBP[0..5] (OBJFUSE +0x270)
/// Round-5 solve (was mislabeled the OPT_ROP_L2_DEFECTIVE_FBP hunt): the
/// nonzero core 0x8211e8..0x8211fc is per-FBPA memory/PHY trim fuse data -
/// JeusChrit's app08 consumer copy (PC 0x3e00..0x3ffb) merges into
/// NV_PFB_FBPA_n + 0x3d50. Word counts scale 0/2/4 with populated FBPAs
/// (per-card data, not a floorsweep mask); the 4090's six words
/// f1/20/00/10/e1/10 are the AD102 reference row. DEFective-FBP hunting
/// returns to OBJFUSE +0x248 only.
const AD10X_FBPA_TRIM_BASE: u32 = 0x0082_11C0;
const AD10X_FBPA_TRIM_WORDS: u32 = 33;
/// app08 0x6ae4 source tables (what it WOULD write if the four gates pass):
/// 0x821480..0x821584 and 0x822a48..0x822c44 - do they carry the 4090 slice
/// pattern [0x0444/0x2044/0x0844/0x1044] or stay at the AD103 values?
const APP08_SRC_A_BASE: u32 = 0x0082_1480;
const APP08_SRC_A_WORDS: u32 = 66; // 0x821480..0x821584 inclusive, the reporter's stated end
const APP08_SRC_B_BASE: u32 = 0x0082_2A48;
const APP08_SRC_B_WORDS: u32 = 128; // 0x822a48..0x822c44 inclusive
/// The two OBJFUSE query words helper 0x944c tests: pass iff
/// (q1 & 1) != 0 || (q5 & 1) == 0. Retail: q1 (query 0xff000001) = 0,
/// q5 (query 0xff000005) = 1 -> helper BLOCKS unless overridden.
const APP08_GATE_Q1: u32 = 0x0082_03F4;
const APP08_GATE_Q5: u32 = 0x0082_04E4;
/// app08 65b1..6647 copies 0x12006c low 5 bits (active LTC count) into both
/// LTC broadcast words; GSP MemorySystem +0x740/+0x638 also read/write
/// bits[4:0] of 0x17e27c.
const LTS_BCAST_LOW: u32 = 0x0017_E000;
const LTS_BCAST_HIGH: u32 = 0x0017_E27C;
const RING_LTC_COUNT: u32 = 0x0012_006C;

/// Per-LTC RAW disable nibble (bits[13:10] as stored - NOT complemented;
/// the complement is the active-slice mask the LTS_L2SLICE face prints) +
/// the per-FBP byte packing (round-4 identity): the 0x821200/0x822900
/// disable masks pack the raw nibbles directly, 0xff = all 8 disabled
/// (absent FBP).
fn lts_disable_nibble(v: u32) -> u32 {
    (v >> 10) & 0xf
}
fn l2_pack_fbp(nibs: &[u32]) -> Vec<u32> {
    (0..nibs.len() / 2)
        .map(|f| (nibs[2 * f + 1] << 4) | nibs[2 * f])
        .collect()
}

/// #237 round 12 (JeusChrit, `MemorySystem +0x940`): the per-FBP slot
/// nibbles are NOT `LTC[2f+1]<<4 | LTC[2f]` - a single active-LTC index K
/// walks the FBPs and advances only on ENABLED bits of `LTC_FBP[fbp]`
/// (0x820d70+4f); a disabled slot contributes nibble 0xf and consumes no
/// LTC. The 4050L half-FBP capture (LTC_FBP=[0x02,0x00,0x03,0x03,0x03,0x03],
/// LTC[0..2] clean) predicts 0xf0/0x00/0xff/... - matching cand=eff where
/// the old fixed-index form printed `pred=0x00 !=pack(0xf0)` and `n/a` on
/// absent FBPs. `None` per FBP when an enabled slot's LTC read is badf (or
/// LTC_FBP itself is unreadable).
fn l2_pred_fbps(ltc_fbp: &[u32; 6], ltc_nibble: &dyn Fn(u32) -> Option<u32>) -> [Option<u32>; 6] {
    let mut k = 0u32;
    let mut out = [None; 6];
    for (f, &fbp) in ltc_fbp.iter().enumerate() {
        if badf_bucket(fbp).is_some() {
            continue;
        }
        let mut nibs = [0xfu32; 2];
        let mut ok = true;
        for j in 0..2u32 {
            if (fbp >> j) & 1 == 0 {
                match ltc_nibble(k) {
                    Some(n) => {
                        nibs[j as usize] = n;
                        k += 1;
                    }
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
        }
        if ok {
            out[f] = Some(l2_pack_fbp(&nibs)[0]);
        }
    }
    out
}

/// Turing mirror probe (open-questions #13 Turing arm + reading-notes §10).
/// TU104 field data (#187) put the option-status bank at 0x021xxx
/// (-0x7FF000 from the GA10x/GA100 layout) and derived the controller words
/// at 0x020xxx (-0x800000); the v0.7.4 dictionary round then decoded the
/// same words AT 0x820xxx on TU106 (13 plain + 112 badf5040, zero absent).
/// Alias (PRI decode ignoring bit 23), per-die layout, or two live banks -
/// one run, three addresses per word, settles it. On GA10x/Ada the mirror
/// columns should read badf (the control). 16 words x 3 addresses, ordered
/// by primary offset.
const GA100_MIRROR_WORDS: [(&str, u32); 16] = [
    ("FUSECTRL", 0x0082_0000),
    ("EN_SW_OVERRIDE", 0x0082_0040),
    ("FUSEDEBUG", 0x0082_0060),
    ("CRC_STATUS", 0x0082_0070),
    ("FUSEWDATA_PLM", 0x0082_00F4),
    ("FUSECTRL_PLM", 0x0082_00F8),
    ("FUSEOPT_PLM", 0x0082_00FC),
    ("DEBUG_FEAT_SW_OVR_EN", 0x0082_0148),
    ("SM_SPEED_SELECT_DP", 0x0082_0224),
    ("PRIVKEY_ACC_DIS", 0x0082_0324),
    ("OPT_GPC_DISABLE", 0x0082_0350),
    ("WDATA_WR_SECURE", 0x0082_048C),
    ("OPT_GPC_DEFECTIVE", 0x0082_05C4),
    ("STAT_GPC", 0x0082_0C1C),
    ("STAT_TPC_GPC0", 0x0082_0C38),
    ("SBFE", 0x0082_1108),
];

/// Coverage-completion round (2026-11-12, same pinned v0.7.4): the first
/// dictionary pass swept 29 of the 672 published option words - the status
/// and core maps were 100% covered, the option map was not. These tables add
/// the segmentation carriers: the fuse-side _DISABLE/_DEFECTIVE pairs (the
/// words the STATUS_OPT_* values project from and the FF-burn targets of the
/// GA100VFI chain), the _CP shadow layer (the soft-disable copies - the GA100
/// 170hx-rir-tool precedent has them volatile-writable after EN_SW_OVERRIDE;
/// open-questions #13 Ada arm), and the PCIe/devid words. Excluded on
/// purpose: ~550 GA100-specific blocks (XUSB/AZA audio/ADCS/clock trees/
/// Tegra legacy/FPF spares at 0x8242xx) - low cross-die value. HALF_FBPA/
/// HALF_LTC are _ENABLE polarity (1=on). GPC pair skipped (already probed
/// as OPT_GPC_DISABLE/DEFECTIVE in the mirror and OPT_FUSE tables).
const GA100_OPT_DIS_ROWS: [(&str, u32); 36] = [
    ("FBIO_DISABLE", 0x0082_036C),
    ("FBIO_DEFECTIVE", 0x0082_05D4),
    ("FBPA_DISABLE", 0x0082_0368),
    ("FBPA_DEFECTIVE", 0x0082_05D0),
    ("FBP_DISABLE", 0x0082_0364),
    ("FBP_DEFECTIVE", 0x0082_05CC),
    ("PES_DISABLE", 0x0082_0690),
    ("PES_DEFECTIVE", 0x0082_0698),
    ("ROP_L2_DISABLE", 0x0082_02C4),
    ("ROP_L2_DEFECTIVE", 0x0082_05E8),
    ("NVDEC_DISABLE", 0x0082_0378),
    ("NVDEC_DEFECTIVE", 0x0082_05E0),
    ("NVENC_DISABLE", 0x0082_0414),
    ("NVENC_DEFECTIVE", 0x0082_05DC),
    ("NVJPG_DISABLE", 0x0082_0370),
    ("NVJPG_DEFECTIVE", 0x0082_05BC),
    ("OFA_DISABLE", 0x0082_02D8),
    ("OFA_DEFECTIVE", 0x0082_02F0),
    ("NVLINK_DISABLE", 0x0082_0684),
    ("NVLINK_DEFECTIVE", 0x0082_068C),
    ("SYS_PIPE_DISABLE", 0x0082_03A4),
    ("SYS_PIPE_DEFECTIVE", 0x0082_03AC),
    ("DISPLAY_DISABLE", 0x0082_037C),
    ("DISPLAY_DEFECTIVE", 0x0082_05D8),
    ("DISP_HEAD_DISABLE", 0x0082_0418),
    ("PCIE_LANE_DISABLE", 0x0082_0394),
    ("PCIE_LANE_DEFECTIVE", 0x0082_05E4),
    ("PERLINK_DISABLE", 0x0082_07F0),
    ("SEC_DISABLE", 0x0082_04FC),
    ("GC6_ISLAND_DISABLE", 0x0082_0568),
    ("HALF_FBPA_ENABLE", 0x0082_049C),
    ("HALF_LTC_ENABLE", 0x0082_060C),
    ("FB_CONFIG", 0x0082_0328),
    ("GEN3_SPEED_DISABLE", 0x0082_0250),
    ("OPT_PCIE_BOOT_GEN23_DISABLE", 0x0082_057C),
    ("OPT_PCIE_BOOT_GEN3_DISABLE", 0x0082_0580),
];
const GA100_DEVID_ROWS: [(&str, u32); 6] = [
    ("PCIE_DEVIDA", 0x0082_04D8),
    ("PCIE_DEVIDB", 0x0082_056C),
    ("PCIE_MAGIC_A", 0x0082_0558),
    ("PCIE_MAGIC_B", 0x0082_0518),
    ("PCIE_MAGIC_C", 0x0082_051C),
    ("PCIE_MAGIC_D", 0x0082_0520),
];
/// GA100 per-GPC TPC fuse words: DISABLE contiguous 0x820760+4g, RECONFIG
/// contiguous 0x820788+4g, DEFECTIVE scattered (printed one by one). Ada
/// uses ADA_TPC_DISABLE/RECONFIG/DEFECTIVE/DISABLE_CP above.
const GA100_TPC_DISABLE_BASE: u32 = 0x0082_0760;
const GA100_TPC_RECONFIG_BASE: u32 = 0x0082_0788;
const GA100_TPC_DEF_ROWS: [(&str, u32); 8] = [
    ("TPC_GPC0_DEFECTIVE", 0x0082_05C8),
    ("TPC_GPC1_DEFECTIVE", 0x0082_0508),
    ("TPC_GPC2_DEFECTIVE", 0x0082_050C),
    ("TPC_GPC3_DEFECTIVE", 0x0082_0514),
    ("TPC_GPC4_DEFECTIVE", 0x0082_0564),
    ("TPC_GPC5_DEFECTIVE", 0x0082_05AC),
    ("TPC_GPC6_DEFECTIVE", 0x0082_0B84),
    ("TPC_GPC7_DEFECTIVE", 0x0082_0B80),
];
/// The _CP shadow family (24 on GA100): soft-disable copies behind
/// EN_SW_OVERRIDE - the volatile floorsweep-reversal candidates (OQ#13).
/// FB_CONFIG appears twice across the tables (pair table + CP anchor) - the
/// second read is the consistency check.
const GA100_CP_ROWS: [(&str, u32); 24] = [
    ("FBP_DISABLE_CP", 0x0082_0234),
    ("GPC_DISABLE_CP", 0x0082_022C),
    ("TPC_GPC0_DISABLE_CP", 0x0082_0230),
    ("TPC_GPC1_DISABLE_CP", 0x0082_0504),
    ("TPC_GPC2_DISABLE_CP", 0x0082_05F4),
    ("TPC_GPC3_DISABLE_CP", 0x0082_05A0),
    ("TPC_GPC4_DISABLE_CP", 0x0082_04C4),
    ("TPC_GPC5_DISABLE_CP", 0x0082_04CC),
    ("TPC_GPC6_DISABLE_CP", 0x0082_0B8C),
    ("TPC_GPC7_DISABLE_CP", 0x0082_0B88),
    ("FBIO_DISABLE_CP", 0x0082_0460),
    ("FBPA_DISABLE_CP", 0x0082_0454),
    ("NVDEC_DISABLE_CP", 0x0082_0458),
    ("NVENC_DISABLE_CP", 0x0082_045C),
    ("NVJPG_DISABLE_CP", 0x0082_0488),
    ("ROP_L2_DISABLE_CP", 0x0082_02E4),
    ("OFA_DISABLE_CP", 0x0082_02EC),
    ("PCIE_LANE_DISABLE_CP", 0x0082_0248),
    ("DISPLAY_DISABLE_CP", 0x0082_024C),
    ("DISP_HEAD_DISABLE_CP", 0x0082_0450),
    ("SYS_PIPE_DISABLE_CP", 0x0082_03A8),
    ("PES_DISABLE_CP", 0x0082_0694),
    ("NVLINK_DISABLE_CP", 0x0082_0688),
    ("FB_CONFIG_CP_ANCHOR", 0x0082_0328),
];

fn badf_bucket(v: u32) -> Option<&'static str> {
    if v >> 16 != 0xBADF {
        return None;
    }
    Some(match v {
        0xBADF_5040 => "PRIV_VIOLATION",
        0xBADF_1100 => "UNDECODED",
        _ if (v & 0xFF00) == 0x2000 => "FLOORSWEPT",
        _ => "BADF",
    })
}

/// Die id = PMC_BOOT_0 bits [31:20]; nvchip series per open-gpu-kernel-modules
/// nv_arch.h implementation numbers (GP104=NV124, GA102F=NV17F, AD107=NV197 -
/// the latter two confirmed against 1f07/AD106/AD107 field reads).
/// Die id = PMC_BOOT_0 bits [31:20]; nvchip series per open-gpu-kernel-modules
/// nv_arch.h GPU_ARCHITECTURE table (MAXWELL=0x110, MAXWELL2=0x120, PASCAL=0x130,
/// VOLTA=0x140, VOLTA2=0x150, TURING=0x160, AMPERE=0x170, HOPPER=0x180,
/// ADA=0x190, GB1XX=0x1A0, GB2XX=0x1B0, RUBIN=0x1C0) + implementation numbers
/// (GP104=4, GA102F=F, AD107=7). Field anchors: TU106 0x166, AD106 0x196,
/// AD107 0x197, GA100 0x170, GA106 0xb76 (GA10x quirk).
fn family_of(boot0: u32) -> Option<(&'static str, &'static [(&'static str, u32)])> {
    let die = (boot0 >> 20) & 0xFFF;
    if (0x110..=0x11F).contains(&die) {
        // GM200=0x110 GM204=0x114 GM206=0x116 GM107=0x117 GM108=0x118
        Some(("maxwell", &FEAT_NONE))
    } else if (0x120..=0x12F).contains(&die) {
        Some(("maxwell2", &FEAT_NONE))
    } else if (0x130..=0x13F).contains(&die) {
        // GP100=0x130 GP102=0x132 GP104=0x134 GP106=0x136 GP107=0x137 GP108=0x138
        Some(("pascal", &FEAT_NONE))
    } else if (0x140..=0x14F).contains(&die) {
        // GV100=0x140 GV11B=0x14B
        Some(("volta", &FEAT_NONE))
    } else if (0x150..=0x15F).contains(&die) {
        Some(("volta2", &FEAT_NONE))
    } else if (0x160..=0x16F).contains(&die) {
        Some(("turing", &FEAT_TURING))
    } else if (0x170..=0x17F).contains(&die) {
        // GA100 reads 0x170000a1 plainly (cmp170hx register-reference)
        Some(("ampere", &FEAT_AMPADA))
    } else if (0x180..=0x18F).contains(&die) {
        // GH100=0x180 (H100/H200): read-only scan maps to the shared
        // 0x823xxx FEAT bank (Ampere/Ada/Blackwell); no unlock path.
        Some(("hopper", &FEAT_AMPADA))
    } else if (0x190..=0x19F).contains(&die) {
        // Ada is NV19x (AD106 field read 0x196000a1) - NOT 0x22x (device ids)
        Some(("ada", &FEAT_AMPADA))
    } else if (0x1A0..=0x1AF).contains(&die) {
        // GB100=0x1A0 GB102=0x1A2 - same FEAT bank as GB20x, untested sample
        Some(("blackwell-gb1", &FEAT_BLACKWELL))
    } else if (0x1B0..=0x1BF).contains(&die) {
        // GB202-class (50-series); GB206=0x1B6 field-read (issue #168)
        Some(("blackwell-gb2", &FEAT_BLACKWELL))
    } else if (0x210..=0x21F).contains(&die) {
        // GB202 also surfaces as 0x21120000 in an RM debug dump (issue #12);
        // the nv_arch.h scheme puts it at 0x1B2, so accept both forms
        Some(("blackwell-gb2", &FEAT_BLACKWELL))
    } else if (0x1C0..=0x1CF).contains(&die) {
        Some(("rubin", &FEAT_NONE))
    } else if (0xB70..=0xB7F).contains(&die) {
        // GA10x BOOT_0 quirk: 0xb7xx00a1 (GA102=0xb72, GA104=0xb74,
        // GA106=0xb76). GA100 reports 0x170 instead.
        Some(("ampere", &FEAT_AMPADA))
    } else {
        None
    }
}

/// Families whose FEAT-cluster addresses we have not mapped: diagnosis
/// proceeds, the verdict degrades to a family note.
const FEAT_NONE: [(&str, u32); 0] = [];

fn decode_plm(v: u32) -> &'static str {
    match v {
        0xFFFF_FFFF => "OPEN",
        0xFFFF_FF8F => "closed (stock)",
        // Our own archived read dumps (2860, AD102, AD103, A6000 quad) show
        // the 0x8200d4/0xe8/0xec/0xf0 PLMs shipping at this value - bits 0-1
        // clear, the rest set. It is a shipped state, not a fault signature,
        // hence its own name instead of the generic diff branch.
        0xFFFF_FFFC => "closed (stock variant)",
        0xFFFF_FB8F => "closed (PL3-only writes)",
        0xFFFF_FFEF => "closed (relock+drift)",
        _ => "closed (non-standard)",
    }
}

/// decode_plm, colored: OPEN green, stock-closed plain (the shipped state,
/// nothing to alarm about), every other closed form red. Platform polish
/// (2026-11-12 user feedback: the fuse-dictionary PLM notes read flat).
fn paint_plm(v: u32) -> String {
    match decode_plm(v) {
        "OPEN" => format!(" ({})", green("OPEN")),
        "closed (stock)" => format!(" ({})", decode_plm(v)),
        "closed (stock variant)" => format!(" ({})", decode_plm(v)),
        other => {
            // Show the diff against the most common cold word, but do not
            // read it as "this bit was cleared by a write": shipped PLM
            // forms differ per block (0xfffffffc on the blocks above is a
            // shipped state, named above). What does hold
            // across the observed PLMs is direction: a write cannot restore
            // the cold baseline (RW1C enable bits on PLM_FUSEWDATA-class
            // blocks; sticky-open bits on FEAT_OVR_PLM) - only a rail cycle
            // does. Hence "compare against this card's cold baseline".
            let set_vs_stock = v & !0xFFFF_FF8F;
            let cleared_vs_stock = !v & 0xFFFF_FF8F;
            format!(
                " ({}; vs 0xffffff8f +{set_vs_stock:#x} -{cleared_vs_stock:#x} [not a verdict: compare with this card's cold baseline; a write cannot put it back, only a rail cycle])",
                red(other)
            )
        }
    }
}

/// Readout fields (not rates) for a Blackwell `FEAT_READOUT_1` word.
fn decode_readout1(v: u32) -> String {
    READOUT1_SHIFT
        .iter()
        .map(|s| ((v >> s) & 7).to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Decode Ampere/Ada `NV_FUSE_FEATURE_READOUT` (0x00823814) and Turing
/// `FECS_FEATURE_READOUT` (0x00409660) Quadro graphics fields (same layout:
/// bits 1:0 SMOOTHLINE, 3:2 POLYMODE, 5:4 TWOSIDED_LIGHT, 8 TFQ, 9 SM_TTU;
/// 0 = QUADRO, 1..3 = CONSUMER1..3). Turing bits 6/7 are outside the Quadro
/// field mask and ignored here.
fn decode_quadro_readout0(v: u32) -> String {
    let tier = |f: u32| match f & 3 {
        0 => "QUADRO",
        1 => "C1",
        2 => "C2",
        _ => "C3",
    };
    let smooth = tier(v);
    let poly = tier(v >> 2);
    let twosided = tier(v >> 4);
    let tfq = if (v >> 8) & 1 != 0 { "ON" } else { "off" };
    let ttu = if (v >> 9) & 1 != 0 { "ON" } else { "off" };
    format!("smooth={smooth} poly={poly} twosided={twosided} tfq={tfq} ttu={ttu}")
}

/// Decode the raw Quadro override request register (`NV_FUSE_FEATURE_OVERRIDE_
/// QUADRO` 0x00823808, Turing 0x00409654) - NOT the effective state. Each
/// field is paired with its own override bit: SMOOTHLINE bit3, POLYMODE bit7,
/// TWOSIDED_LIGHT bit11, TFQ bit23, SM_TTU bit25. A field value is ignored
/// unless its override bit is ON; the resolved state is in READOUT_0 (0x823814
/// / 0x409660). Prints `request:` so it cannot be mistaken for READOUT_0.
fn decode_quadro_override(v: u32) -> String {
    let tier = |f: u32| match f & 3 {
        0 => "QUADRO",
        1 => "C1",
        2 => "C2",
        _ => "C3",
    };
    let ovr = |bit: u32| if (v >> bit) & 1 != 0 { "ON" } else { "off" };
    let smooth = tier(v);
    let poly = tier(v >> 4);
    let twosided = tier(v >> 8);
    let tfq = if (v >> 20) & 1 != 0 { "ON" } else { "off" };
    let ttu = if (v >> 24) & 1 != 0 { "ON" } else { "off" };
    format!(
        "request: smooth={smooth}(ovr={}) poly={poly}(ovr={}) twosided={twosided}(ovr={}) tfq={tfq}(ovr={}) ttu={ttu}(ovr={})",
        ovr(3),
        ovr(7),
        ovr(11),
        ovr(23),
        ovr(25)
    )
}

/// `NV_FUSE_FEATURE_OVERRIDE_GFX_SPEED_SELECT` / `FEATURE_READOUT_3` raster
/// field (ga102 dev_fuse.h:7620-7633): 0 = SLOW_DOWN, 1/2/3 = reduced speed.
fn decode_gfx_speed_raster(v: u32) -> &'static str {
    match v & 3 {
        0 => "SLOW_DOWN",
        1 => "REDUCED_SPEED_32",
        2 => "REDUCED_SPEED_64",
        _ => "REDUCED_SPEED_128",
    }
}

/// Ampere/Ada `NV_FUSE_FEATURE_OVERRIDE_GFX_SPEED_SELECT` (0x823830):
/// RASTER[1:0] + RASTER_OVERRIDE bit2.
fn decode_gfx_speed_select(v: u32) -> String {
    format!(
        "raster={} override={}",
        decode_gfx_speed_raster(v),
        if (v >> 2) & 1 != 0 { "TRUE" } else { "FALSE" }
    )
}

/// Ampere/Ada `NV_FUSE_FEATURE_READOUT_3` (0x823834): effective GFX raster
/// field [1:0] + MEMQUAL_GLOBAL_POISON bit2.
fn decode_feat_readout3(v: u32) -> String {
    format!(
        "gfx_raster={} memqual_poison={}",
        decode_gfx_speed_raster(v),
        if (v >> 2) & 1 != 0 { "EN" } else { "DIS" }
    )
}

/// Ampere/Ada `NV_FUSE_FEATURE_OVERRIDE_MEMQUAL` (0x823838):
/// GLOBAL_POISON bit0 + override bit1.
fn decode_memqual(v: u32) -> String {
    format!(
        "global_poison={} override={}",
        if v & 1 != 0 { "EN" } else { "DIS" },
        if (v >> 1) & 1 != 0 { "TRUE" } else { "FALSE" }
    )
}

/// Die-aware read-only GPC/TPC scan shared by the default `tpc` section
/// (Ampere/Ada) and `--pipeline-check` (Ampere/Ada). Reads STATUS, OPT,
/// CTRL, the per-GPC DEFECTIVE/DISABLE_CP pair, STAT_GPC, and (Ampere/Ada)
/// RECONF/OVR; never writes.
struct TpcScan {
    boot0: u32,
    die_id: u32,
    name: String,
    widths: Vec<u8>,
    known: Option<DieLayout>,
    layout_note: Option<String>,
    is_turing: bool,
    status: Vec<u32>,
    opt: Vec<u32>,
    ctrl: Vec<u32>,
    /// Raw OPT_TPC_GPC_RECONFIG per GPC (Ada GPC6..11 relocated); empty on Turing.
    reconf: Vec<u32>,
    /// Raw GPC_OVR (0x820a40+4g) per GPC; empty on Turing.
    ovr: Vec<u32>,
    defective: Vec<u32>,
    disable_cp: Vec<u32>,
    stat_gpc_raw: u32,
    opt_gpc_disable: u32,
    opt_gpc_defective: u32,
    matrix: TpcMatrix,
    full_tpcs: usize,
    full_sms: u32,
    bank_a: Vec<u32>,
    bank_b: Vec<u32>,
}

fn read_tpc_scan(rd: &dyn Fn(u32) -> u32) -> TpcScan {
    let boot0 = rd(0);
    let die_id = (boot0 >> 20) & 0xFFF;
    let known = die_by_boot0(boot0);
    let (name, widths, layout_note) = match known {
        Some(d) => (d.name.to_string(), d.widths.to_vec(), None),
        None => {
            // Unknown die id: fall back to the read-only PTOP topology
            // (0x22430 GPC count, 0x22434 TPC/GPC) instead of inventing a
            // layout. If that is unreadable too, scan the legacy 8x6 window
            // and say so loudly.
            let gpc = rd(0x0002_2430);
            let tpc = rd(0x0002_2434);
            let sane = (1..=16).contains(&gpc)
                && (1..=16).contains(&tpc)
                && badf_bucket(gpc).is_none()
                && badf_bucket(tpc).is_none();
            if sane {
                (
                    format!("die-0x{die_id:03x}"),
                    vec![tpc as u8; gpc as usize],
                    Some(format!(
                        "PMC_BOOT_0={} die=0x{die_id:03x} is not in the known Turing/Ampere/Ada table; using PTOP topology GPC={} TPC/GPC={}",
                        hx32(boot0),
                        gpc,
                        tpc
                    )),
                )
            } else {
                (
                    "die-unknown".to_string(),
                    vec![6u8; 8],
                    Some(format!(
                        "PMC_BOOT_0={} die=0x{die_id:03x} unknown and PTOP topology unreadable (GPC={} TPC/GPC={}); using legacy 8 GPC x 6 TPC window",
                        hx32(boot0),
                        hx32(gpc),
                        hx32(tpc)
                    )),
                )
            }
        }
    };
    let is_turing = matches!(known.map(|d| d.family), Some(DieFamily::Turing));
    let is_ada = matches!(known.map(|d| d.family), Some(DieFamily::Ada));
    let (status_base, opt_base, ctrl_base, stat_gpc_reg, gpc_dis_reg, gpc_def_reg) =
        if is_turing {
            (
                0x0002_1c38u32,
                0x0002_1760u32,
                0x0002_1838u32,
                0x0002_1c1cu32,
                TURING_OPT_GPC_DISABLE,
                TURING_OPT_GPC_DEFECTIVE,
            )
        } else {
            (
                TPC_STATUS_BASE,
                GA100_TPC_DISABLE_BASE,
                TPC_CTRL_BASE,
                0x0082_0c1c,
                OPT_GPC_DISABLE,
                OPT_GPC_DEFECTIVE,
            )
        };
    let (def_addrs, cp_addrs): (&[u32], &[u32]) = if is_turing {
        (&TURING_TPC_DEFECTIVE[..], &TURING_TPC_DISABLE_CP[..])
    } else if is_ada {
        (&ADA_TPC_DEFECTIVE[..], &ADA_TPC_DISABLE_CP[..])
    } else {
        (&AMPADA_TPC_DEFECTIVE[..], &AMPADA_TPC_DISABLE_CP[..])
    };
    let mut status = Vec::with_capacity(widths.len());
    let mut opt = Vec::with_capacity(widths.len());
    let mut ctrl = Vec::with_capacity(widths.len());
    let mut defective = Vec::with_capacity(widths.len().min(def_addrs.len()));
    let mut disable_cp = Vec::with_capacity(widths.len().min(cp_addrs.len()));
    for gpc in 0..widths.len() {
        let off = 4 * gpc as u32;
        status.push(rd(status_base + off));
        // ad102-fuse-map (issue #328 + high-GPC map): Ada GPC10/11 raw
        // OPT_TPC_GPCn_DISABLE live at 0x820BA0/0x820BA4 because 0x820788/
        // 0x82078C are GPC0/1 _RECONFIG on Ada; GPC8/9 stay at 0x820780/84.
        let opt_addr = if is_ada && gpc < ADA_TPC_DISABLE.len() {
            ADA_TPC_DISABLE[gpc]
        } else {
            opt_base + off
        };
        opt.push(rd(opt_addr));
        ctrl.push(rd(ctrl_base + off));
        if gpc < def_addrs.len() && gpc < cp_addrs.len() {
            defective.push(rd(def_addrs[gpc]));
            disable_cp.push(rd(cp_addrs[gpc]));
        }
    }
    let stat_gpc_raw = rd(stat_gpc_reg);
    let (reconf, ovr) = if is_turing {
        (Vec::new(), Vec::new())
    } else {
        let mut reconf = Vec::with_capacity(widths.len());
        let mut ovr = Vec::with_capacity(widths.len());
        for gpc in 0..widths.len() {
            let off = 4 * gpc as u32;
            let reconf_addr = if is_ada && gpc < ADA_TPC_RECONFIG.len() {
                ADA_TPC_RECONFIG[gpc]
            } else {
                GA100_TPC_RECONFIG_BASE + off
            };
            reconf.push(rd(reconf_addr));
            ovr.push(rd(GA100_SM_OVR_ISLAND + off));
        }
        (reconf, ovr)
    };
    let matrix = build_tpc_matrix_with_planes(
        &name,
        &widths,
        &status,
        &defective,
        &disable_cp,
        stat_gpc_raw,
        &opt,
        &ctrl,
        &reconf,
        &ovr,
    );
    let full_tpcs: usize = widths.iter().map(|&w| w as usize).sum();
    let (bank_a, bank_b) = if is_turing {
        (Vec::new(), Vec::new())
    } else {
        (
            (0..TPC_MAX_GPC).map(|g| rd(TPC_BANK_A + g * 4)).collect(),
            (0..TPC_MAX_GPC).map(|g| rd(TPC_BANK_B + g * 4)).collect(),
        )
    };
    TpcScan {
        boot0,
        die_id,
        name,
        widths,
        known,
        layout_note,
        is_turing,
        status,
        opt,
        ctrl,
        reconf,
        ovr,
        defective,
        disable_cp,
        stat_gpc_raw,
        opt_gpc_disable: rd(gpc_dis_reg),
        opt_gpc_defective: rd(gpc_def_reg),
        matrix,
        full_tpcs,
        full_sms: (full_tpcs * 2) as u32,
        bank_a,
        bank_b,
    }
}

fn print_tpc_scan(scan: &TpcScan, print_raw_banks: bool) {
    println!(
        "  TPC die: {} (PMC_BOOT_0={} die=0x{:03x}; {} = {} TPC / {} SM full die)",
        scan.name,
        hx32(scan.boot0),
        scan.die_id,
        layout_desc(&scan.widths),
        scan.full_tpcs,
        scan.full_sms
    );
    if let Some(note) = &scan.layout_note {
        println!("  note: {note}");
    }
    let hx_list = |v: &[u32]| {
        v.iter()
            .map(|&x| hx32(x))
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!(
        "      STATUS=[{}] OPT=[{}] CTRL=[{}] STAT_GPC={}{}",
        hx_list(&scan.status),
        hx_list(&scan.opt),
        hx_list(&scan.ctrl),
        hx32(scan.stat_gpc_raw),
        if scan.matrix.stat_gpc_bad { " [unreadable]" } else { "" }
    );
    let unmapped = if scan.widths.len() > scan.defective.len() {
        format!(
            "  (GPC{}..{} DEF/CP map n/a)",
            scan.defective.len(),
            scan.widths.len() - 1
        )
    } else {
        String::new()
    };
    println!(
        "      DEFECTIVE=[{}] DISABLE_CP=[{}]{}",
        hx_list(&scan.defective),
        hx_list(&scan.disable_cp),
        unmapped
    );
    if !scan.is_turing {
        println!(
            "      RECONF=[{}] OVR=[{}]",
            hx_list(&scan.reconf),
            hx_list(&scan.ovr)
        );
    }
    println!(
        "      OPT_GPC_DISABLE={} (bit per GPC)  OPT_GPC_DEFECTIVE={} (bit per GPC)",
        hx32(scan.opt_gpc_disable),
        hx32(scan.opt_gpc_defective)
    );
    if !scan.is_turing {
        println!(
            "      layers: STATUS = OPT | (RECONF & ~OVR) | CTRL. Orange REC requires readable planes and clear OPT/CTRL bits. See TPC_RECFG_G100 (0x820788+4g; live GPC0/1 RECONF on Ada) + Ada GPC6..11 remapped to 0x820B94/0x821218/0x82121C/0x821238/0x82123C/0x82125C + RECONF-cancel OVR island 0x820A40+4g; TPC_RECFG_ADA (0x822800+4g) is the Ada RPR RECONFIG RAM"
        );
    }
    if scan.die_id == 0x192 && scan.widths.len() >= 12 {
        println!(
            "      note: Ada GPC10/11 OPT_TPC_GPCn_DISABLE relocated to 0x820BA0/0x820BA4; GPC8/9 DISABLE at 0x820780/84 (0x3F on a whole-cut GPC, 0 when cut via RECONF); GPC6..11 RECONF mapped to 0x820B94/0x821218/0x82121C/0x821238/0x82123C/0x82125C"
        );
    }
    for line in &scan.matrix.lines {
        println!("{line}");
    }
    if scan.matrix.bad_gpcs > 0 {
        println!(
            "  note: {} GPC status word(s) unreadable; active_tpcs is a lower-bound/partial count",
            scan.matrix.bad_gpcs
        );
    }
    if print_raw_banks && !scan.is_turing {
        print!("  bank A {:#010x}..:", TPC_BANK_A);
        for v in &scan.bank_a {
            print!(" {}", hx32(*v));
        }
        println!();
        print!("  bank B {:#010x}.. (+4 = OPT_GPC_DEFECTIVE above):", TPC_BANK_B);
        for v in &scan.bank_b {
            print!(" {}", hx32(*v));
        }
        println!();
    }
    if scan.matrix.stat_gpc_bad {
        println!("  verdict: STAT_GPC unreadable - active counts and cut classification unavailable");
        return;
    }
    let full = scan.full_tpcs as u32;
    let active = scan.matrix.active_tpcs;
    if scan.matrix.bad_gpcs > 0 {
        println!(
            "  verdict: {} GPC status word(s) unreadable - active count is partial, rerun before judging",
            scan.matrix.bad_gpcs
        );
    } else if active == full {
        println!(
            "  verdict: full die active - {active}/{full} TPC = {}/{} SM; no TPC cut",
            active * 2,
            scan.full_sms
        );
    } else {
        let mut extra = String::new();
        if scan.matrix.gpc_disabled_tpcs > 0 {
            extra.push_str(&format!(
                ", {} in GPC-disabled rows",
                scan.matrix.gpc_disabled_tpcs
            ));
        }
        if scan.matrix.unknown_prot_tpcs > 0 {
            extra.push_str(&format!(
                ", {} OFF with DEF/CP map n/a",
                scan.matrix.unknown_prot_tpcs
            ));
        }
        println!(
            "  verdict: {active}/{full} TPC active = {}/{} SM; {} fuse/OFF, {} RECONF, {} DEF (protected){extra}",
            active * 2,
            scan.full_sms,
            scan.matrix.fuse_off_tpcs,
            scan.matrix.reconf_off_tpcs,
            scan.matrix.defect_tpcs
        );
        if scan.matrix.disable_off_tpcs > 0 {
            println!(
                "  candidate note: {} TPC(s) are STATUS-off with no DEF/CP marker ({} fuse/OFF yellow, {} RECONF orange) - surface candidates for an OPT/OVR experiment (read-only scan; DEFECT=0 is not a defect-free certificate, write path out of scope)",
                scan.matrix.disable_off_tpcs,
                scan.matrix.fuse_off_tpcs,
                scan.matrix.reconf_off_tpcs
            );
        }
        if scan.matrix.defect_tpcs > 0 && scan.matrix.disable_off_tpcs == 0 {
            println!(
                "  candidate note: every per-TPC cut carries a DEF/CP marker - no non-defect candidate in this scan"
            );
        }
        if scan.matrix.unknown_prot_tpcs > 0 {
            println!(
                "  caveat: {} OFF TPC(s) sit in GPCs whose DEF/CP masks are unreadable or unmapped - NOT proven candidates",
                scan.matrix.unknown_prot_tpcs
            );
        }
    }
}

// ---------------------------------------------------------------- GR plan plane
//
// GSP-RM GR-init planning-plane read-only face (issue #237 follow-up).
//
// The Ampere/Ada floorsweep HAL instance of 621.01 gsp_ga10x.bin (capstone
// RISC-V disasm, file offsets ~0x6126a0..0x613c00) loops over 8 GPC slots:
// each iteration advances s3 by 0x10000 (0x613324 c.lui a5,0x10; 0x613330
// c.add s3,a5) and reads the fuse-plane words STATUS_OPT_TPC_GPC
// (0x820c38+4*slot) / PES_GPC (0x820dbc+4*slot) plus a PGRAPH per-slot block
// rooted at 0x500000 + 0x10000*slot. The offsets below are the exact
// constants the loop adds to s3 (mechanically extracted from the disasm).
//
// Why this exists: after an OVR write (0x820a40+4g) the fuse-plane readout
// moves (STATUS = OPT | (RECONF & ~OVR): 33 -> 34 TPC on AD103) while a
// pre-existing planning-plane word can still hold the stock layout; the
// #237 AD103 / RTX 4080 reports show GSP-RM aborting in software
// (GMCAPI_CMD_GSP_INIT -> 0xFFFF) before FECS is started (FECS_CPUCTL=0x10).
// Dumping the same words the RM reads, stock vs OVR, makes the disagreeing
// register visible. Read-only. The RM slot stride is 0x10000 physical-slot
// addressing, NOT the 0x8000 GR_GPC_WINDOW dense index.
const GR_PLAN_SLOT_STRIDE: u32 = 0x0001_0000;
/// Turing GR per-GPC window stride: 0x8000 dense over the active GPCs (same
/// window GR_GPC_WINDOW uses). Field-proven: TU106 0x512608 reads GPC2 at
/// tpc=6 while 0x522608 is the first floorswept window; TU102 MYINDEX runs
/// 0..active-1. NOT the 0x10000 Ampere/Ada physical-slot stride.
const GR_PLAN_TURING_STRIDE: u32 = GR_GPC_UNIT_STRIDE;
/// Legacy Ampere physical-slot sweep width.
const GR_PLAN_SLOTS: usize = 8;
/// Dense Turing/Ada windows are indexed over active GPCs: AD102 has 12 GPCs
/// (the 621 image's 12-slot Ada capture variant), so the dense sweep must not
/// inherit the legacy 8-slot Ampere cap.
const GR_PLAN_DENSE_SLOTS: usize = 12;
const GR_PLAN_UNITS_OFF: u32 = 0x0050_2608; // GPC+0x2608 UNITS, low5 = TPC_COUNT
const GR_PLAN_GATE_OFF: u32 = 0x0050_0420; // branch gate read before the block
const GR_PLAN_STATUS_BASE: u32 = TPC_STATUS_BASE; // 0x00820c38
const GR_PLAN_PES_BASE: u32 = 0x0082_0dbc; // PES_GPC (Ampere/Ada layout)

/// Unconditional per-slot reads of the loop (sorted).
const GR_PLAN_MAIN: &[u32] = &[
    0x0050_0324, 0x0050_0420, 0x0050_0880, 0x0050_0884, 0x0050_0888, 0x0050_0890, 0x0050_0894,
    0x0050_0898, 0x0050_089c, 0x0050_08a0, 0x0050_08a4, 0x0050_08a8, 0x0050_08b0, 0x0050_08bc,
    0x0050_0c00, 0x0050_0c04, 0x0050_0c08, 0x0050_0c74, 0x0050_1024, 0x0050_1028, 0x0050_2400,
    0x0050_2608, 0x0050_2800, 0x0050_28c0, 0x0050_2c04, 0x0050_2c80, 0x0050_2c84, 0x0050_2c88,
    0x0050_2c8c, 0x0050_2c90, 0x0050_2c98, 0x0050_2c9c, 0x0050_2ca0, 0x0050_2ca4, 0x0050_2cac,
];

/// Reads taken when the per-slot gate word 0x500420+0x10000*slot is nonzero
/// (0x6128ce bnez a0 -> 0x6135f4); listed on the same per-slot base.
const GR_PLAN_COND: &[u32] = &[
    0x0050_0400, 0x0050_0404, 0x0050_0408, 0x0050_040c, 0x0050_0410, 0x0050_0414, 0x0050_0418,
    0x0050_041c, 0x0050_0434, 0x0050_0438, 0x0050_0454, 0x0050_0460, 0x0050_0464, 0x0050_046c,
    0x0050_0470, 0x0050_0480, 0x0050_0484, 0x0050_0488, 0x0050_048c, 0x0050_0490, 0x0050_0494,
    0x0050_0498, 0x0050_04a0, 0x0050_04d0, 0x0050_04d4, 0x0050_0500, 0x0050_0504, 0x0050_0600,
    0x0050_0604, 0x0050_060c, 0x0050_0680, 0x0050_0684, 0x0050_0688, 0x0050_068c, 0x0050_0814,
    0x0050_0818, 0x0050_081c, 0x0050_0824, 0x0050_0828, 0x0050_082c, 0x0050_0900, 0x0050_090c,
    0x0050_0910, 0x0050_0970, 0x0050_0974, 0x0050_0b00, 0x0050_0bb8, 0x0050_0bbc, 0x0050_0c80,
    0x0050_0c84, 0x0050_0c88, 0x0050_0c90, 0x0050_0c94, 0x0050_0c98, 0x0050_0c9c, 0x0050_0cf0,
    0x0050_0cf4, 0x0050_0d00, 0x0050_0d10, 0x0050_0d14, 0x0050_0d18, 0x0050_0d1c, 0x0050_0d20,
];

fn gr_plan_cell(v: u32) -> String {
    if badf_bucket(v).is_some() || v == 0xFFFF_FFFF {
        red(&format!("{v:08x}"))
    } else {
        format!("{v:08x}")
    }
}

fn print_gr_plan_matrix(rd: &dyn Fn(u32) -> u32, offs: &[u32], stride: u32, cols: usize) {
    print!("    off     ");
    for slot in 0..cols {
        print!(" s{slot}      ");
    }
    println!();
    for &off in offs {
        print!("    {off:08x}");
        for slot in 0..cols {
            print!(" {}", gr_plan_cell(rd(off + stride * slot as u32)));
        }
        println!();
    }
}

/// Turing GR-plan columns: (dense unit, physical GPC) plus the fuse-plane
/// STATUS_OPT_GPC read. Returns (cols, status_gpc_raw, mask_known, active_mask,
/// full_gpcs). Dense units map to physical GPCs through the active-GPC mask,
/// exactly like GR_GPC_WINDOW in the topology block. `status_gpc_addr` is
/// 0x00021c1c on Turing and 0x00820c1c on Ada/Ampere.
fn dense_gr_plan_cols(
    rd: &dyn Fn(u32) -> u32,
    status_gpc_addr: u32,
) -> (Vec<(usize, usize)>, u32, bool, u32, usize) {
    let boot0 = rd(0);
    let ptop_gpc_raw = rd(PTOP_SCAL_NUM_GPCS);
    let ptop_tpc_raw = rd(PTOP_SCAL_TPC_GPC);
    let ptop_gpc = if topo_plain_readable(ptop_gpc_raw) {
        let n = ptop_gpc_raw & 0x1f;
        (1..=16).contains(&n).then_some(n)
    } else {
        None
    };
    let ptop_tpc = if topo_plain_readable(ptop_tpc_raw) {
        let n = ptop_tpc_raw & 0x1f;
        (1..=16).contains(&n).then_some(n)
    } else {
        None
    };
    let geometry = topology_geometry(boot0, ptop_gpc, ptop_tpc);
    let full = geometry.as_ref().map_or(GR_PLAN_DENSE_SLOTS, |g| g.full_gpcs);
    let full_mask = if full >= 32 {
        u32::MAX
    } else if full == 0 {
        0
    } else {
        (1u32 << full) - 1
    };
    let status_gpc = rd(status_gpc_addr);
    let mask_known = topo_plain_readable(status_gpc);
    let active_mask = if mask_known {
        full_mask & !status_gpc
    } else {
        full_mask
    };
    let active = (active_mask.count_ones() as usize).min(GR_PLAN_DENSE_SLOTS);
    let mut cols: Vec<(usize, usize)> = Vec::new();
    for bit in 0..32u32 {
        if cols.len() == active {
            break;
        }
        if (active_mask >> bit) & 1 != 0 {
            cols.push((cols.len(), bit as usize));
        }
    }
    (cols, status_gpc, mask_known, active_mask, full)
}

/// Blackwell GB20x gr_plan full-die slot count follows PTOP 0x22430; fall
/// back to the legacy 8-slot sweep when PTOP is unreadable.
fn gr_plan_blackwell_slots(rd: &dyn Fn(u32) -> u32) -> usize {
    let raw = rd(PTOP_SCAL_NUM_GPCS);
    if topo_plain_readable(raw) {
        let n = raw & 0x1f;
        if (1..=16).contains(&n) {
            return n as usize;
        }
    }
    GR_PLAN_SLOTS
}

/// Blackwell GB20x gr_plan columns: (dense active slot, physical GPC).
/// Window addresses advance by 0x10000 per dense active slot, while
/// STATUS_TPC/PES are indexed by physical GPC (issue #237 5070 Ti).
fn blackwell_gr_plan_cols(rd: &dyn Fn(u32) -> u32) -> Vec<(usize, usize)> {
    let slots = gr_plan_blackwell_slots(rd);
    let full_mask = if slots >= 32 {
        u32::MAX
    } else if slots == 0 {
        0
    } else {
        (1u32 << slots) - 1
    };
    let status = rd(AMPADA_STATUS_OPT_GPC);
    let active_mask = if topo_plain_readable(status) {
        full_mask & !status
    } else {
        full_mask
    };
    let active = (active_mask.count_ones() as usize).min(slots);
    let mut cols = Vec::new();
    for bit in 0..32u32 {
        if cols.len() == active {
            break;
        }
        if (active_mask >> bit) & 1 != 0 {
            cols.push((cols.len(), bit as usize));
        }
    }
    cols
}

/// Read-only PGRAPH planning-plane per-slot sweep. Nothing is written; see
/// the block comment above the tables for provenance.
///
/// Turing and Ada use 0x8000 dense GR windows over the active GPCs (same
/// index as GR_GPC_WINDOW), with dense units mapped to physical GPCs via
/// STATUS_OPT_GPC. The 621 gsp_ga10x image has a 12-slot Ada capture variant
/// advancing the window base by 0x8000 (c.lui a5,8 at FO 0x61181a) alongside
/// the 8-slot 0x10000 variant the offsets were extracted from (~0x6126xx,
/// a trace-only register-capture loop). Field proof on AD107: a 0x10000 sweep
/// reads 0x502608 (GPC0), 0x512608 (dense unit2 = GPC2) and 0x522608 (dense
/// unit4 beyond 3 active GPCs = floorswept), exactly the TU106 aliasing.
/// Ampere keeps the legacy 0x10000 8-slot layout until a GA10x sample decides
/// its stride. Blackwell GB20x uses the 0x10000 window stride with dense
/// active-GPC slots mapped through STATUS_OPT_GPC (5070 Ti active_mask=0x7e:
/// slots 0..5 = GPC1..6) and PES relocated to 0x00822a78+4*physical_gpc
/// (HAL 67-71).
fn dump_gr_plan(rd: &dyn Fn(u32) -> u32, fam: &str) {
    if fam.starts_with("blackwell") {
        let cols = blackwell_gr_plan_cols(rd);
        let slots = cols.len();
        let pes_base = GB20X_PES_STATUS_BASE;
        println!("--- gr_plan (PGRAPH planning plane per active GPC slot, stride 0x10000; Blackwell GB20x layout; read-only) ---");
        let map_txt = cols
            .iter()
            .map(|&(slot, gpc)| format!("slot{slot}->GPC{gpc}"))
            .collect::<Vec<_>>()
            .join(", ");
        println!(
            "  note: word = base + 0x10000*slot ({slots} active GPC slot(s) via STATUS_OPT_GPC: {map_txt}); STATUS_TPC/PES use physical GPC index (PES at 0x{pes_base:08x}+4*gpc)"
        );
        println!("  (0x00820dbc is GA100/Ampere/Ada); 0x50xxxx/0x820c38 reads are the 621 gsp_ga10x HAL footprint");
        println!("  (trace-only, not a consistency check).");
        if cols.is_empty() {
            println!("  note: STATUS_OPT_GPC active_mask=0 - no active GPC window to dump");
            return;
        }
        let mut gate_any = false;
        for &(slot, gpc) in &cols {
            let s = GR_PLAN_SLOT_STRIDE * slot as u32;
            let units = rd(GR_PLAN_UNITS_OFF + s);
            let gate = rd(GR_PLAN_GATE_OFF + s);
            let status_addr = GR_PLAN_STATUS_BASE + 4 * gpc as u32;
            let status = rd(status_addr);
            if gate != 0 && gate != 0xFFFF_FFFF && badf_bucket(gate).is_none() {
                gate_any = true;
            }
            let tpc = if units == 0xFFFF_FFFF || badf_bucket(units).is_some() {
                "??".to_string()
            } else {
                format!("{}", units & 0x1f)
            };
            let pes_addr = pes_base + 4 * gpc as u32;
            let pes = rd(pes_addr);
            println!(
                "  slot{slot}(GPC{gpc}): UNITS 0x{:08x}={} tpc={tpc}  STATUS_TPC 0x{:08x}={}  PES 0x{:08x}={}  gate 0x{:08x}={}",
                GR_PLAN_UNITS_OFF + s,
                hx32(units),
                status_addr,
                hx32(status),
                pes_addr,
                hx32(pes),
                GR_PLAN_GATE_OFF + s,
                hx32(gate)
            );
        }
        println!(
            "  plan words, main path (row = offset, cols = slot0..slot{}; 8 hex nibbles; badf/0xffffffff red in color mode):",
            slots - 1
        );
        print_gr_plan_matrix(rd, GR_PLAN_MAIN, GR_PLAN_SLOT_STRIDE, slots);
        if gate_any {
            println!("  plan words, branch-taken path (gate 0x500420+0x10000*slot nonzero on some slot):");
            print_gr_plan_matrix(rd, GR_PLAN_COND, GR_PLAN_SLOT_STRIDE, slots);
        } else {
            println!("  note: gate(0x500420+0x10000*slot)=0 on all slots - RM takes the main path, conditional cluster not dumped");
        }
        return;
    }
    if fam == "turing" || fam == "ada" {
        let turing = fam == "turing";
        let (fam_label, status_base, status_gpc_addr, pes_base) = if turing {
            (
                "Turing",
                TURING_STATUS_OPT_TPC_GPC0,
                TURING_STATUS_OPT_GPC,
                None,
            )
        } else {
            (
                "Ada",
                GR_PLAN_STATUS_BASE,
                AMPADA_STATUS_OPT_GPC,
                Some(GR_PLAN_PES_BASE),
            )
        };
        let (cols, status_gpc, mask_known, active_mask, full) =
            dense_gr_plan_cols(rd, status_gpc_addr);
        let active = cols.len();
        println!("--- gr_plan (PGRAPH planning plane per active GPC, {fam_label} dense 0x8000 stride; read-only) ---");
        println!("  note: word = base + 0x8000*unit; {fam_label} GR per-GPC windows are dense over the active GPCs");
        println!("  (GR_GPC_WINDOW index; observed AD107/TU106: 0x512608=GPC2, 0x522608=unit4 floorswept). Columns");
        println!(
            "  are dense units mapped to physical GPCs via STATUS_OPT_GPC(0x{:08x})={}{}.",
            status_gpc_addr,
            hx32(status_gpc),
            if mask_known {
                format!(" active_mask=0x{active_mask:x} active={active}/{full}")
            } else {
                " [unreadable; assuming full die]".to_string()
            }
        );
        println!("  note: the 0x50xxxx offsets come from the 621 gsp_ga10x GR register-capture HAL loop");
        println!("  (~0x6126xx; trace-only reads, not a fuse/planning consistency check); STATUS_TPC read per");
        println!(
            "  physical GPC at 0x{:08x}+4*g{}.",
            status_base,
            if pes_base.is_some() {
                ", PES at 0x00820dbc+4*g"
            } else {
                ""
            }
        );
        if cols.is_empty() {
            println!("  note: STATUS_OPT_GPC active_mask=0 - no active GPC window to dump");
            return;
        }
        let mut gate_any = false;
        for &(slot, gpc) in &cols {
            let s = GR_PLAN_TURING_STRIDE * slot as u32;
            let units = rd(GR_PLAN_UNITS_OFF + s);
            let gate = rd(GR_PLAN_GATE_OFF + s);
            let status_addr = status_base + 4 * gpc as u32;
            let status = rd(status_addr);
            if gate != 0 && gate != 0xFFFF_FFFF && badf_bucket(gate).is_none() {
                gate_any = true;
            }
            let tpc = if units == 0xFFFF_FFFF || badf_bucket(units).is_some() {
                "??".to_string()
            } else {
                format!("{}", units & 0x1f)
            };
            if let Some(pb) = pes_base {
                let pes_addr = pb + 4 * gpc as u32;
                let pes = rd(pes_addr);
                println!(
                    "  slot{slot}(GPC{gpc}): UNITS 0x{:08x}={} tpc={tpc}  STATUS_TPC 0x{:08x}={}  PES 0x{:08x}={}  gate 0x{:08x}={}",
                    GR_PLAN_UNITS_OFF + s,
                    hx32(units),
                    status_addr,
                    hx32(status),
                    pes_addr,
                    hx32(pes),
                    GR_PLAN_GATE_OFF + s,
                    hx32(gate)
                );
            } else {
                println!(
                    "  slot{slot}(GPC{gpc}): UNITS 0x{:08x}={} tpc={tpc}  STATUS_TPC 0x{:08x}={}  gate 0x{:08x}={}",
                    GR_PLAN_UNITS_OFF + s,
                    hx32(units),
                    status_addr,
                    hx32(status),
                    GR_PLAN_GATE_OFF + s,
                    hx32(gate)
                );
            }
        }
        println!(
            "  plan words, main path (row = offset, cols = dense unit0..{}; 8 hex nibbles; badf/0xffffffff red in color mode):",
            active - 1
        );
        print_gr_plan_matrix(rd, GR_PLAN_MAIN, GR_PLAN_TURING_STRIDE, active);
        if gate_any {
            println!("  plan words, branch-taken path (gate 0x500420+0x8000*unit nonzero on some unit):");
            print_gr_plan_matrix(rd, GR_PLAN_COND, GR_PLAN_TURING_STRIDE, active);
        } else {
            println!("  note: gate(0x500420+0x8000*unit)=0 on all units - RM takes the main path, conditional cluster not dumped");
        }
        return;
    }
    let status_base = GR_PLAN_STATUS_BASE;
    println!("--- gr_plan (PGRAPH planning plane per GPC slot, stride 0x10000; legacy Ampere layout; read-only) ---");
    println!("  note: word = base + 0x10000*slot (8 slots); the 0x50xxxx/0x820c38/0x820dbc reads are the");
    println!("  621 gsp_ga10x register-capture HAL footprint (trace-only, not a consistency check).");
    if fam == "hopper" {
        println!("  note: Hopper GH100 uses this 0x10000 physical-slot stride (H200 2026-12-28 field:");
        println!("  0x502608/0x512608/0x522608/0x532608 valid; the 0x8000 dense stride aliases onto garbage)");
    }
    let mut gate_any = false;
    for slot in 0..GR_PLAN_SLOTS {
        let s = GR_PLAN_SLOT_STRIDE * slot as u32;
        let units = rd(GR_PLAN_UNITS_OFF + s);
        let gate = rd(GR_PLAN_GATE_OFF + s);
        let status = rd(status_base + 4 * slot as u32);
        if gate != 0 && gate != 0xFFFF_FFFF && badf_bucket(gate).is_none() {
            gate_any = true;
        }
        let tpc = if units == 0xFFFF_FFFF || badf_bucket(units).is_some() {
            "??".to_string()
        } else {
            format!("{}", units & 0x1f)
        };
        let pes = rd(GR_PLAN_PES_BASE + 4 * slot as u32);
        println!(
            "  slot{slot}: UNITS 0x{:08x}={} tpc={tpc}  STATUS_TPC 0x{:08x}={}  PES 0x{:08x}={}  gate 0x{:08x}={}",
            GR_PLAN_UNITS_OFF + s,
            hx32(units),
            status_base + 4 * slot as u32,
            hx32(status),
            GR_PLAN_PES_BASE + 4 * slot as u32,
            hx32(pes),
            GR_PLAN_GATE_OFF + s,
            hx32(gate)
        );
    }
    println!("  plan words, main path (row = offset, cols = slot0..slot7; 8 hex nibbles; badf/0xffffffff red in color mode):");
    print_gr_plan_matrix(rd, GR_PLAN_MAIN, GR_PLAN_SLOT_STRIDE, GR_PLAN_SLOTS);
    if gate_any {
        println!("  plan words, branch-taken path (gate 0x500420+0x10000*slot nonzero on some slot):");
        print_gr_plan_matrix(rd, GR_PLAN_COND, GR_PLAN_SLOT_STRIDE, GR_PLAN_SLOTS);
    } else {
        println!("  note: gate(0x500420+0x10000*slot)=0 on all slots - RM takes the main path, conditional cluster not dumped");
    }
}

/// Standalone read-only TPC matrix block (diag-unlock.py `dump_tpc` parity;
/// used by the Blackwell default report where no one-shot pipeline check runs).
fn dump_tpc(rd: &dyn Fn(u32) -> u32) {
    println!("--- tpc (per-GPC floorsweep; die-aware; STATUS bit n = TPC n of that GPC fused OFF; read-only) ---");
    let scan = read_tpc_scan(rd);
    print_tpc_scan(&scan, true);
}

/// Read-only one-shot Ampere/Ada GPC/TPC checklist: FEAT SS state, fuse
/// controller/PLM reads, die-aware GPC x TPC matrix, fault-injection-free
/// experimentability summary and ReBAR aperture. Prints PASS/FAIL for the
/// scan integrity and optional target SM count; writes nothing.
fn print_ampada_pipeline_check(
    rd: &dyn Fn(u32) -> u32,
    drv: &dyn Phys,
    g: &Gpu,
    expected_sms: Option<u32>,
) {
    println!("--- ampere/ada/hopper one-shot GPC/TPC check (read-only) ---");
    let ok = |b: bool| if b { green("PASS") } else { red("FAIL") };
    let plm = rd(0x0082_3804);
    let ss0 = rd(0x0082_381c);
    let ss1 = rd(0x0082_3820);
    let readout = rd(0x0082_3818);
    let ss_ok = plm == 0xffff_ffff && ss0 == SS0_UNLOCK && ss1 == SS1_UNLOCK;
    println!(
        "  [{}] SS: FEAT_PLM={} SS0={} SS1={} READOUT_1={}",
        ok(ss_ok),
        hx32(plm),
        hx32(ss0),
        hx32(ss1),
        hx32(readout)
    );
    println!(
        "  FUSE state: EN_SW_OVERRIDE(0x820040)={} OPT_FEATURE_FUSES_OVERRIDE_DISABLE(0x8203f0)={} FUSECTRL={} FUSEADDR={}",
        hx32(rd(0x0082_0040)),
        hx32(rd(0x0082_03f0)),
        hx32(rd(0x0082_0000)),
        hx32(rd(0x0082_0004))
    );
    let wdata_plm = rd(0x0082_00f4);
    let fctrl_plm = rd(0x0082_00f8);
    let fopt_plm = rd(0x0082_00fc);
    println!(
        "  FUSE PLM: FUSEWDATA(0x8200f4)={}{} FUSECTRL(0x8200f8)={}{} FUSEOPT/FUSE_SS(0x8200fc)={}{}",
        hx32(wdata_plm),
        paint_plm(wdata_plm),
        hx32(fctrl_plm),
        paint_plm(fctrl_plm),
        hx32(fopt_plm),
        paint_plm(fopt_plm)
    );
    println!("  FUSE PLM block 0x8200d0..0x8200f0 (9 OPTB words; per-word guards mostly undocumented, raw read-only):");
    for chunk in (0..9u32).step_by(4) {
        print!("   ");
        for i in chunk..(chunk + 4).min(9) {
            let off = 0x0082_00d0 + i * 4;
            let v = rd(off);
            print!(" {}={} ({})", off_h(off), hx32(v), decode_plm(v));
        }
        println!();
    }

    println!("--- tpc (per-GPC floorsweep; die-aware; STATUS bit n = TPC n of that GPC fused OFF; read-only) ---");
    let scan = read_tpc_scan(rd);
    print_tpc_scan(&scan, true);
    print_ampada_tpc_summary(&scan, expected_sms);
    print_rebar_check(drv, g);
}

fn print_ampada_tpc_summary(scan: &TpcScan, expected_sms: Option<u32>) {
    let ok = |b: bool| if b { green("PASS") } else { red("FAIL") };
    if scan.matrix.stat_gpc_bad {
        println!("  [{}] TPC scan: STAT_GPC unreadable", ok(false));
        return;
    }
    if scan.known.map(|d| d.name) == Some("GA104")
        && scan.matrix.active_tpcs == 23
        && scan.status[..] == [0x30, 0x30, 0x30, 0x30, 0x31, 0x30]
    {
        println!(
            "  ref: STATUS vector matches the standard RTX 3070 (2484) binning map - byte-identical on two independent samples (#169 aston89, #54 GWASDW123); 1 TPC cut (GPC4.TPC0) -> 23 active = the 46-SM SKU (STATUS[5:4] sentinel ignored)"
        );
    }
    let active_sms = scan.matrix.active_sms;
    let expected_ok = expected_sms.map_or(true, |e| active_sms == e);
    let scan_ok = scan.matrix.bad_gpcs == 0 && expected_ok;
    let expected_note = match expected_sms {
        Some(e) => format!(" expected {} SM", e),
        None => String::new(),
    };
    println!(
        "  [{}] TPC scan: active={}/{} TPC = {}/{} SM{} ({}; {})",
        ok(scan_ok),
        scan.matrix.active_tpcs,
        scan.full_tpcs,
        active_sms,
        scan.full_sms,
        expected_note,
        scan.name,
        layout_desc(&scan.widths)
    );
    if scan.matrix.bad_gpcs > 0 {
        println!(
            "      note: {} GPC status word(s) unreadable; totals are partial, rerun before judging",
            scan.matrix.bad_gpcs
        );
    }
    println!(
        "  experimentability: {} OFF candidate(s) [{} fuse/OFF yellow, {} RECONF orange], {} DEF protected, {} TPC in GPC-disabled rows, {} DEF/CP-unmapped",
        scan.matrix.disable_off_tpcs,
        scan.matrix.fuse_off_tpcs,
        scan.matrix.reconf_off_tpcs,
        scan.matrix.defect_tpcs,
        scan.matrix.gpc_disabled_tpcs,
        scan.matrix.unknown_prot_tpcs
    );
    if scan.matrix.disable_off_tpcs > 0 {
        println!(
            "      OFF = STATUS-off TPC with no DEF/CP marker -> candidate surface; read-only verdict, no write path in scope (DEFECT=0 is not a defect-free certificate)"
        );
    }
    if scan.matrix.unknown_prot_tpcs > 0 {
        println!(
            "      DEF/CP-unmapped GPCs (unreadable/unmapped DEF/CP word): those OFF cells cannot be counted as candidates without a located defect/CP word"
        );
    }
}

fn decode_ss(v: u32, width: u32) -> String {
    let names = [".", "1/2", "1/4", "1/8"];
    (0..width)
        .map(|i| {
            let nib = (v >> (4 * i)) & 0xF;
            if nib == 0 {
                ".".to_string()
            } else if nib & 0x8 != 0 {
                // rates 4-7 exist in the field but have no documented meaning
                let rate = match nib & 7 {
                    0 => "0".to_string(), // override + full rate
                    r @ 1..=3 => names[r as usize].to_string(),
                    r => return format!("?{r:x}*"),
                };
                format!("{rate}*")
            } else {
                format!("r{}", nib & 7)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}


/// Silicon die layout shared by Turing, Ampere GA10x and Ada AD10x.
/// `widths[g]` is the physical TPC count of GPC g; every TPC is 2 SM on all
/// three families. Die id = PMC_BOOT_0 bits [31:20]. Uniform-width dies are
/// described by one number; AD103 is mixed (GPC3 has 4 TPC, six GPCs have 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DieFamily {
    Turing,
    Ampere,
    Ada,
    Hopper,
    Blackwell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DieLayout {
    name: &'static str,
    die_id: u32,
    family: DieFamily,
    widths: &'static [u8],
}

impl DieLayout {
    fn gpcs(self) -> usize {
        self.widths.len()
    }

    fn width(self, gpc: usize) -> u32 {
        self.widths[gpc] as u32
    }

    fn tpc_mask(self, gpc: usize) -> u32 {
        (1u32 << self.width(gpc)) - 1
    }

    fn full_tpcs(self) -> usize {
        self.widths.iter().map(|&w| w as usize).sum()
    }

    fn full_sms(self) -> u32 {
        (self.full_tpcs() * 2) as u32
    }

}

/// Human-readable topology description ("3 GPC x 6 TPC x 2 SM" for a uniform
/// die, "7 GPC (6/6/6/4/6/6/6 TPC/GPC) x 2 SM" for a mixed-width die).
fn layout_desc(widths: &[u8]) -> String {
    let Some(&first) = widths.first() else {
        return "no GPC layout".to_string();
    };
    if widths.iter().all(|&w| w == first) {
        format!("{} GPC x {} TPC x 2 SM", widths.len(), first)
    } else {
        let list = widths
            .iter()
            .map(|w| w.to_string())
            .collect::<Vec<_>>()
            .join("/");
        format!("{} GPC ({} TPC/GPC) x 2 SM", widths.len(), list)
    }
}

/// PTOP 0x22430/0x22434 summary for `dump_debug`: when PMC_BOOT_0 matches the
/// die table, name the die and use its physical widths (AD103 is mixed
/// 6/6/6/4/6/6/6 = 40 TPC / 80 SM, not a uniform 7x6 = 42 TPC GA102-class
/// part). Unknown dies fall back to the raw PTOP fields when readable.
fn ptop_topology_summary(boot0: u32, fam: &str, gpc: u32, tpc: u32) -> Option<String> {
    if let Some(die) = die_by_boot0(boot0) {
        return Some(format!(
            "{}: {} = {} TPC / {} SM full die (die table)",
            die.name,
            layout_desc(die.widths),
            die.full_tpcs(),
            die.full_sms()
        ));
    }
    if gpc == 0 || tpc == 0 || !topo_plain_readable(gpc) || !topo_plain_readable(tpc) {
        return None;
    }
    if fam.starts_with("blackwell") {
        Some(format!(
            "PTOP GPC={gpc} TPC/GPC={tpc} (Blackwell GB20x; no die-table entry)"
        ))
    } else {
        Some(format!(
            "PTOP GPC={gpc} TPC/GPC={tpc} (no die-table entry; per-GPC widths unknown)"
        ))
    }
}

/// Fallback for a Turing die whose PMC_BOOT_0 id is not one of the five known
/// parts. Keep the historical TU106 3x6 window so old logs remain comparable.
const TURING_FALLBACK: DieLayout = DieLayout {
    name: "TU10x-unknown",
    die_id: 0,
    family: DieFamily::Turing,
    widths: &[6, 6, 6],
};

/// TU102=0x162, TU104=0x164, TU106=0x166, TU116=0x168, TU117=0x167.
/// Layouts are the full-die configurations: 6/6/3/3/2 GPCs and 6/4/6/4/4
/// TPCs per GPC, i.e. 72/48/36/24/16 SMs (envytools GPU table; field
/// anchors: TU106 0x166=36 SM, TU104 0x164 KO 30 of 48 SM, TU116 0x168
/// 1660 Super 22 of 24 SM, TU117 0x167 GTX 1630 8 of 16 SM).
const TURING_DIES: [DieLayout; 5] = [
    DieLayout { name: "TU102", die_id: 0x162, family: DieFamily::Turing, widths: &[6, 6, 6, 6, 6, 6] },
    DieLayout { name: "TU104", die_id: 0x164, family: DieFamily::Turing, widths: &[4, 4, 4, 4, 4, 4] },
    DieLayout { name: "TU106", die_id: 0x166, family: DieFamily::Turing, widths: &[6, 6, 6] },
    DieLayout { name: "TU116", die_id: 0x168, family: DieFamily::Turing, widths: &[4, 4, 4] },
    DieLayout { name: "TU117", die_id: 0x167, family: DieFamily::Turing, widths: &[4, 4] },
];

/// Ampere consumer/compute dies (PMC_BOOT_0 ids):
/// GA100=0x170 (8 GPC x 8 TPC = 64 TPC / 128 SM, field anchor 0x170000a1);
/// GA102=0xB72 (7 x 6 = 42 / 84 SM; 3090 82 SM = GPC6 one TPC cut, PTOP
/// GPC=7 TPC/GPC=6); GA103=0xB73 (6 x 5 = 30 / 60 SM; RTX 3080 Ti Laptop
/// 58 SM = GPC2 one TPC cut, STAT_GPC=0x40, PTOP GPC=6 TPC/GPC=5);
/// GA104=0xB74 (6 x 4 = 24 / 48 SM; 3070 STATUS vector 0x30/0x31 evidence,
/// STATUS[5:4] hardwired sentinel); GA106=0xB76 (3 x 5 = 15 / 30 SM;
/// 3060 12GB 28 SM = GPC0.TPC3 defect, TPC_DEF/CP=0x8, STATUS[5] sentinel);
/// GA107=0xB77 (2 x 5 = 10 / 20 SM; 3050 Laptop 16 SM = GPC0.TPC2 defect +
/// GPC1.TPC0 trim, STAT_GPC=0x7c, STATUS[5] sentinel).
const AMPERE_DIES: [DieLayout; 6] = [
    DieLayout { name: "GA100", die_id: 0x170, family: DieFamily::Ampere, widths: &[8, 8, 8, 8, 8, 8, 8, 8] },
    DieLayout { name: "GA102", die_id: 0xB72, family: DieFamily::Ampere, widths: &[6, 6, 6, 6, 6, 6, 6] },
    DieLayout { name: "GA103", die_id: 0xB73, family: DieFamily::Ampere, widths: &[5, 5, 5, 5, 5, 5] },
    DieLayout { name: "GA104", die_id: 0xB74, family: DieFamily::Ampere, widths: &[4, 4, 4, 4, 4, 4] },
    DieLayout { name: "GA106", die_id: 0xB76, family: DieFamily::Ampere, widths: &[5, 5, 5] },
    DieLayout { name: "GA107", die_id: 0xB77, family: DieFamily::Ampere, widths: &[5, 5] },
];

/// Ada dies (PMC_BOOT_0 ids):
/// AD102=0x192 (12 GPC x 6 TPC = 72 / 144 SM; 4090 128 SM = GPC0 whole-GPC
/// cut + GPC1/2 one TPC each, STAT_GPC=1, PTOP GPC=7 quirk on some dumps);
/// AD103=0x193 (7 GPCs, GPC3 physically 4 TPC, six GPCs 6 TPC = 40 / 80 SM;
/// 4080 76 SM = GPC0/1 one TPC each, GPC3 reads 0x30 sentinel; 4070 Ti
/// Super 66 SM = GPC3 whole cut (STAT_GPC bit3) + GPC0/1/6 one each);
/// AD104=0x194 (5 x 6 = 30 / 60 SM; 4070 Super 56 SM = GPC0.TPC0 trim +
/// GPC4.TPC2 defect DEF/CP=0x4, STAT_GPC=0xfe0);
/// AD106=0x196 (3 x 6 = 18 / 36 SM; 4070 Laptop GPC0-2=0, STAT_GPC=0xff8);
/// AD107=0x197 (3 x 4 = 12 / 24 SM; 4060 Laptop 24 SM full, 4050 Laptop
/// 20 SM = GPC0/1 one TPC each, STATUS[5:4] sentinel 0x30).
const ADA_DIES: [DieLayout; 5] = [
    DieLayout { name: "AD102", die_id: 0x192, family: DieFamily::Ada, widths: &[6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6] },
    DieLayout { name: "AD103", die_id: 0x193, family: DieFamily::Ada, widths: &[6, 6, 6, 4, 6, 6, 6] },
    DieLayout { name: "AD104", die_id: 0x194, family: DieFamily::Ada, widths: &[6, 6, 6, 6, 6] },
    DieLayout { name: "AD106", die_id: 0x196, family: DieFamily::Ada, widths: &[6, 6, 6] },
    DieLayout { name: "AD107", die_id: 0x197, family: DieFamily::Ada, widths: &[4, 4, 4] },
];

/// Hopper GH100: 8 GPC x 9 TPC x 2 SM = 72 TPC / 144 SM full die. Field
/// anchors from the 2026-12-28 H200 10de:2335 scan: PMC_BOOT_0=0x180000a1
/// (die 0x180), PTOP 0x22430=8 GPC, 0x22434=9 TPC/GPC, GR_TOPO=0x180c0008.
const HOPPER_DIES: [DieLayout; 1] = [
    DieLayout { name: "GH100", die_id: 0x180, family: DieFamily::Hopper, widths: &[9, 9, 9, 9, 9, 9, 9, 9] },
];

/// Blackwell consumer GB20x (RTX 50-series) full-die layouts: 2 SM/TPC.
/// GB202=0x1B2 (12 GPC x 8 TPC = 96 TPC / 192 SM; an RM debug dump can also
/// report 0x21120000, normalized to 0x1B2 below); GB203=0x1B3 (7 x 6 = 42 /
/// 84); GB205=0x1B5 (5 x 5 = 25 / 50); GB206=0x1B6 (3 x 6 = 18 / 36);
/// GB207=0x1B7 (2 x 5 = 10 / 20). The field-confirmed GB203/GB206 samples
/// (issue #168/#237) anchor the table; PTOP agrees 7x6 on GB203.
const BLACKWELL_DIES: [DieLayout; 5] = [
    DieLayout { name: "GB202", die_id: 0x1B2, family: DieFamily::Blackwell, widths: &[8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8] },
    DieLayout { name: "GB203", die_id: 0x1B3, family: DieFamily::Blackwell, widths: &[6, 6, 6, 6, 6, 6, 6] },
    DieLayout { name: "GB205", die_id: 0x1B5, family: DieFamily::Blackwell, widths: &[5, 5, 5, 5, 5] },
    DieLayout { name: "GB206", die_id: 0x1B6, family: DieFamily::Blackwell, widths: &[6, 6, 6] },
    DieLayout { name: "GB207", die_id: 0x1B7, family: DieFamily::Blackwell, widths: &[5, 5] },
];

/// Turing per-GPC TPC defect words (`OPT_TPC_GPCn_DEFECTIVE`) and their
/// CP shadows (`OPT_TPC_GPCn_DISABLE_CP`). Offsets are non-contiguous and were
/// calibrated from the -0x7FF000 Turing bank (verified readable on TU106:
/// 0x215c8/0x21508/0x2150c/0x21514/0x21564/0x215ac and
/// 0x21230/0x21504/0x215f4/0x215a0/0x214c4/0x214cc).
const TURING_TPC_DEFECTIVE: [u32; 6] = [
    0x0002_15c8,
    0x0002_1508,
    0x0002_150c,
    0x0002_1514,
    0x0002_1564,
    0x0002_15ac,
];
const TURING_TPC_DISABLE_CP: [u32; 6] = [
    0x0002_1230,
    0x0002_1504,
    0x0002_15f4,
    0x0002_15a0,
    0x0002_14c4,
    0x0002_14cc,
];

/// GA100/GA10x per-GPC TPC defect words and CP shadows (8 slots; GPC0..6
/// are shared with Ada, GPC7 is the GA100 pair at 0x820B80/0x820B88). Ada
/// uses the relocated 12-slot tables below instead.
const AMPADA_TPC_DEFECTIVE: [u32; 8] = [
    0x0082_05c8,
    0x0082_0508,
    0x0082_050c,
    0x0082_0514,
    0x0082_0564,
    0x0082_05ac,
    0x0082_0b84,
    0x0082_0b80,
];
const AMPADA_TPC_DISABLE_CP: [u32; 8] = [
    0x0082_0230,
    0x0082_0504,
    0x0082_05f4,
    0x0082_05a0,
    0x0082_04c4,
    0x0082_04cc,
    0x0082_0b8c,
    0x0082_0b88,
];

/// Ada (AD10x) per-GPC TPC fuse tables — 12 slots. GPC0..6 share the
/// GA100/GA10x DEF/CP entries above; GPC7..11 were located by
/// binulahi/ad102-fuse-map and independently checked against the public
/// nvmmonkey/ad102-fuse-map dumps: STATUS == DISABLE | RECONF closes 12/12
/// GPCs; GPC10 DEF/CP (0x8210AC/0x82126C) is nonzero on 4090 81ca, GPC11
/// DISABLE+DEF/CP (0x820BA4/0x8210B0/0x821270) on 2689 addc/d245, and
/// 0x820780/84 are GPC8/9 DISABLE (0x3F on whole-cut 37c3). RECONFIG is
/// non-contiguous on Ada: 0x820788+4g for GPC0..5, then 0x820B94, 0x821218,
/// 0x82121C, 0x821238, 0x82123C, 0x82125C for GPC6..11.
const ADA_TPC_DEFECTIVE: [u32; 12] = [
    0x0082_05c8,
    0x0082_0508,
    0x0082_050c,
    0x0082_0514,
    0x0082_0564,
    0x0082_05ac,
    0x0082_0b84,
    0x0082_10a0,
    0x0082_10a4,
    0x0082_10a8,
    0x0082_10ac,
    0x0082_10b0,
];
const ADA_TPC_DISABLE_CP: [u32; 12] = [
    0x0082_0230,
    0x0082_0504,
    0x0082_05f4,
    0x0082_05a0,
    0x0082_04c4,
    0x0082_04cc,
    0x0082_0b8c,
    0x0082_1260,
    0x0082_1264,
    0x0082_1268,
    0x0082_126c,
    0x0082_1270,
];
const ADA_TPC_RECONFIG: [u32; 12] = [
    0x0082_0788,
    0x0082_078c,
    0x0082_0790,
    0x0082_0794,
    0x0082_0798,
    0x0082_079c,
    0x0082_0b94,
    0x0082_1218,
    0x0082_121c,
    0x0082_1238,
    0x0082_123c,
    0x0082_125c,
];
const ADA_TPC_DISABLE: [u32; 12] = [
    0x0082_0760,
    0x0082_0764,
    0x0082_0768,
    0x0082_076c,
    0x0082_0770,
    0x0082_0774,
    0x0082_0778,
    0x0082_077c,
    0x0082_0780,
    0x0082_0784,
    0x0082_0ba0,
    0x0082_0ba4,
];

fn die_by_boot0(boot0: u32) -> Option<DieLayout> {
    let die_id = (boot0 >> 20) & 0xFFF;
    // The GB202 RM debug dump form 0x21120000 carries the 0x211 die-id
    // alias; normalize it to the nv_arch.h GB202 implementation 0x1B2.
    let die_id = if die_id == 0x211 { 0x1B2 } else { die_id };
    TURING_DIES
        .iter()
        .chain(AMPERE_DIES.iter())
        .chain(ADA_DIES.iter())
        .chain(HOPPER_DIES.iter())
        .chain(BLACKWELL_DIES.iter())
        .copied()
        .find(|d| d.die_id == die_id)
}

fn turing_die(boot0: u32) -> Option<DieLayout> {
    let die_id = (boot0 >> 20) & 0xFFF;
    TURING_DIES.iter().copied().find(|d| d.die_id == die_id)
}


/// Pure matrix-builder for the TPC floorsweep view: one row per GPC, one
/// column per physical TPC of that GPC (per-die widths; AD103 GPC3 is 4 while
/// its six siblings are 6). Cell classification follows upstream CMP 40HX:
/// its unlock keeps `safe = opt_dis & (defective | disable_cp)` and clears
/// only non-defective/non-CP bits, so a bit in OPT_TPC_DEFECTIVE or
/// OPT_TPC_DISABLE_CP is a protected defect (`[DEF]`, red), while an active
/// STATUS bit without either is an active/SKU/override disable (`[OFF]`,
/// yellow). `gpc_disable_mask` is STATUS_OPT_GPC (bit set = whole GPC off).
/// DEF/CP words beyond the mapped array length (unknown die), or a badf
/// word, are treated as protection-unmapped: the cut
/// is shown as OFF but never counted as a proven candidate.
#[derive(Default)]
struct TpcMatrix {
    lines: Vec<String>,
    /// 整 GPC 掩码不可读时不生成矩阵，所有计数均不可用。
    stat_gpc_bad: bool,
    active_tpcs: u32,
    active_sms: u32,
    bad_gpcs: usize,
    /// Total non-defect, non-GPC-disabled, protection-mapped OFF TPCs.
    disable_off_tpcs: u32,
    /// Subset of `disable_off_tpcs`: yellow fuse/OPT/CTRL (or unknown) disable.
    fuse_off_tpcs: u32,
    /// Subset of `disable_off_tpcs`: orange RECONF cut (`RECONF & ~OVR`).
    reconf_off_tpcs: u32,
    defect_tpcs: u32,
    gpc_disabled_tpcs: u32,
    unknown_prot_tpcs: u32,
}

fn build_tpc_matrix(
    die: DieLayout,
    status: &[u32],
    defective: &[u32],
    disable_cp: &[u32],
    gpc_disable_mask: u32,
) -> TpcMatrix {
    build_tpc_matrix_named(
        die.name,
        die.widths,
        status,
        defective,
        disable_cp,
        gpc_disable_mask,
    )
}

fn build_tpc_matrix_named(
    name: &str,
    widths: &[u8],
    status: &[u32],
    defective: &[u32],
    disable_cp: &[u32],
    gpc_disable_mask: u32,
) -> TpcMatrix {
    build_tpc_matrix_with_planes(
        name,
        widths,
        status,
        defective,
        disable_cp,
        gpc_disable_mask,
        &[],
        &[],
        &[],
        &[],
    )
}

fn build_tpc_matrix_with_planes(
    name: &str,
    widths: &[u8],
    status: &[u32],
    defective: &[u32],
    disable_cp: &[u32],
    gpc_disable_mask: u32,
    opt: &[u32],
    ctrl: &[u32],
    reconf: &[u32],
    ovr: &[u32],
) -> TpcMatrix {
    let unreadable = |v: u32| v == u32::MAX || badf_bucket(v).is_some();
    // 未知掩码不能按全开处理，否则整 GPC 禁用会被误报为独立的 TPC 切口。
    if unreadable(gpc_disable_mask) {
        return TpcMatrix {
            stat_gpc_bad: true,
            ..Default::default()
        };
    }
    let max_width = widths.iter().copied().max().unwrap_or(0) as u32;
    let mut lines = Vec::new();
    let mut header = String::from("        ");
    for t in 0..max_width {
        header.push_str(&format!("TPC{t:<2} "));
    }
    header.push_str(" active");
    lines.push(header);

    let mut active_tpcs = 0u32;
    let mut bad_gpcs = 0usize;
    let mut disable_off_tpcs = 0u32;
    let mut fuse_off_tpcs = 0u32;
    let mut reconf_off_tpcs = 0u32;
    let mut defect_tpcs = 0u32;
    let mut gpc_disabled_tpcs = 0u32;
    let mut unknown_prot_tpcs = 0u32;
    for gpc in 0..widths.len() {
        let width = widths[gpc] as u32;
        let wmask = (1u32 << width) - 1;
        let s = status.get(gpc).copied().unwrap_or(0);
        let gpc_off = (gpc_disable_mask >> gpc) & 1 != 0;
        // A whole-GPC cut in STATUS_OPT_GPC dominates any per-TPC word (an
        // absent slot may even read badf); show the row as off, not unreadable.
        let bad = !gpc_off && unreadable(s);
        if bad {
            bad_gpcs += 1;
        }
        // Empty arrays in unit tests / callers that only supply STATUS mean
        // "no defect markers known"; a short array means the high GPCs have
        // no located DEF/CP offsets.
        let (def, cp, prot_known) = if defective.is_empty() && disable_cp.is_empty() {
            (0u32, 0u32, true)
        } else {
            match (
                defective.get(gpc).copied(),
                disable_cp.get(gpc).copied(),
            ) {
                (Some(d), Some(c)) => {
                    let db = unreadable(d);
                    let cb = unreadable(c);
                    (if db { 0 } else { d }, if cb { 0 } else { c }, !db && !cb)
                }
                _ => (0, 0, false),
            }
        };
        let protected = (def | cp) & wmask;
        let plane_word = |words: &[u32]| words.get(gpc).copied().filter(|&v| !unreadable(v));
        // DEF 的橙色括号只表示 RECONF 有效。拒绝超出本 GPC 位宽的尾部读数。
        let rec_eff = match (plane_word(reconf), plane_word(ovr)) {
            (Some(r), Some(o)) if r & !wmask == 0 => r & !o,
            _ => 0,
        };
        // 归因于 RECONF 还需确认 OPT 和 CTRL 对应位均为零。缺失或不可读时保留 OFF。
        let rec_only = match (plane_word(opt), plane_word(ctrl)) {
            (Some(o), Some(c)) => rec_eff & !(o | c),
            _ => 0,
        };
        let mut row = format!("  GPC{gpc:<2} ");
        let mut active = 0u32;
        let mut row_unknown_off = false;
        for t in 0..width {
            let bit = 1u32 << t;
            let off = bad || gpc_off || (s & bit) != 0;
            let cell = if bad {
                format!("[{}]", red("?? "))
            } else if !off {
                active += 1;
                format!("[{}]", green(" ON"))
            } else if protected & bit != 0 {
                defect_tpcs += 1;
                tpc_def_cell((rec_eff & bit) != 0)
            } else if gpc_off {
                gpc_disabled_tpcs += 1;
                format!("[{}]", yellow("OFF"))
            } else if prot_known {
                disable_off_tpcs += 1;
                if (rec_only & bit) != 0 {
                    reconf_off_tpcs += 1;
                    format!("[{}]", orange("REC"))
                } else {
                    fuse_off_tpcs += 1;
                    format!("[{}]", yellow("OFF"))
                }
            } else {
                unknown_prot_tpcs += 1;
                row_unknown_off = true;
                format!("[{}]", yellow("OFF"))
            };
            row.push_str(&cell);
            row.push(' ');
        }
        for _ in width..max_width {
            row.push_str("      ");
        }
        active_tpcs += active;
        if bad {
            row.push_str(" unreadable");
        } else if gpc_off {
            row.push_str("  0 TPC / 0 SM (GPC disabled)");
        } else if row_unknown_off {
            row.push_str(&format!("  {active} TPC / {} SM  [DEF/CP map n/a]", active * 2));
        } else {
            row.push_str(&format!("  {active} TPC / {} SM", active * 2));
        }
        lines.push(row);
    }

    let full_tpcs: usize = widths.iter().map(|&w| w as usize).sum();
    let full_sms = (full_tpcs * 2) as u32;
    lines.push(format!(
        "  total: {}/{} TPC active = {}/{} SM ({}: {}; 1 TPC = 2 SM)",
        active_tpcs,
        full_tpcs,
        active_tpcs * 2,
        full_sms,
        name,
        layout_desc(widths)
    ));
    let mut cuts = format!(
        "  cuts: {fuse_off_tpcs} fuse/OFF (yellow), {reconf_off_tpcs} RECONF (orange), {defect_tpcs} protected defect DEF"
    );
    if gpc_disabled_tpcs > 0 {
        cuts.push_str(&format!(", {gpc_disabled_tpcs} TPC in GPC-disabled rows"));
    }
    if unknown_prot_tpcs > 0 {
        cuts.push_str(&format!(
            ", {unknown_prot_tpcs} OFF in DEF/CP-unmapped GPCs"
        ));
    }
    lines.push(cuts);
    lines.push(format!(
        "  cells: [{}]=active TPC, [{}]=fuse/OPT/CTRL or unknown (yellow), [{}]=RECONF cut (orange), [{}]=OPT_TPC_DEFECTIVE|DISABLE_CP protected defect (red; orange brackets if RECONF also active), [{}]=unreadable badf status (red)",
        green(" ON"),
        yellow("OFF"),
        orange("REC"),
        red("DEF"),
        red("?? ")
    ));
    if unknown_prot_tpcs > 0 {
        lines.push(
            "  note: OFF cells in DEF/CP-unmapped GPCs (unreadable/unmapped DEF/CP word) are NOT proven defect-free candidates"
                .to_string(),
        );
    }
    let all_width = |w: u8| !widths.is_empty() && widths.iter().all(|&x| x == w);
    if all_width(4) {
        lines.push(
            "  note: 4-TPC/GPC die - STATUS bits [5:4] are hardwired 1 and ignored"
                .to_string(),
        );
    } else if all_width(5) {
        lines.push(
            "  note: 5-TPC/GPC die - STATUS bit 5 is hardwired 1 and ignored".to_string(),
        );
    } else {
        for (gpc, &w) in widths.iter().enumerate() {
            if w == 4 {
                lines.push(format!(
                    "  note: GPC{gpc} has 4 TPC - STATUS bits [5:4] are hardwired 1 and ignored"
                ));
            } else if w == 5 {
                lines.push(format!(
                    "  note: GPC{gpc} has 5 TPC - STATUS bit 5 is hardwired 1 and ignored"
                ));
            }
        }
    }

    TpcMatrix {
        lines,
        stat_gpc_bad: false,
        active_tpcs,
        active_sms: active_tpcs * 2,
        bad_gpcs,
        disable_off_tpcs,
        fuse_off_tpcs,
        reconf_off_tpcs,
        defect_tpcs,
        gpc_disabled_tpcs,
        unknown_prot_tpcs,
    }
}

/// Read-only one-shot Turing pipeline checklist: FEAT SS (TU10x) or the
/// TU11x fuse-shadow/policy state + ReBAR aperture + reverse TPC fuse shadow
/// (variable target SM, 6..=144 even). Prints PASS/FAIL per item plus the
/// per-die GPC x TPC block matrix; writes nothing.
fn print_turing_pipeline_check(
    rd: &dyn Fn(u32) -> u32,
    drv: &dyn Phys,
    g: &Gpu,
    expected_sms: Option<u32>,
) {
    println!("--- turing one-shot pipeline check (read-only) ---");
    let tu11x_route = is_tu11x_die(rd(0));
    const GATES: [(&str, u32); 8] = [
        ("FEAT_PLM", 0x0040_9650),
        ("DEBUGCTRL_PLM", 0x0002_10e0),
        ("XVE_B_PLM", 0x0008_8ab4),
        ("XP3G_PLM0", 0x0008_8e1b0),
        ("FLOORSWEEP_PLM", 0x0002_10dc),
        ("PMGR_E5C8_PLM", 0x0000_e5c4),
        ("PMGR_E2B0_PLM", 0x0000_e2b0),
        ("PMGR_E2B4_PLM", 0x0000_e2b4),
    ];
    let ok = |b: bool| if b { green("PASS") } else { red("FAIL") };

    let plm = rd(0x0040_9650);
    let ss0 = rd(0x0040_9664);
    let ss1 = rd(0x0040_966c);
    let readout = rd(0x0040_9668);
    let ss_ok = plm == 0xffff_ffff && ss0 == SS0_UNLOCK && ss1 == SS1_UNLOCK;
    if tu11x_route {
        println!(
            "  [INFO] SS: FEAT_PLM={} SS0={} SS1={} READOUT={} - TU11x fuse-shadow route: FEAT SS is not the carrier (factory values expected; SS0/SS1 never mirror OPT_SM_SPEED_SELECT_*)",
            hx32(plm),
            hx32(ss0),
            hx32(ss1),
            hx32(readout)
        );
    } else {
        println!(
            "  [{}] SS: FEAT_PLM={} SS0={} SS1={} READOUT={}",
            ok(ss_ok),
            hx32(plm),
            hx32(ss0),
            hx32(ss1),
            hx32(readout)
        );
    }

    let mut open = 0u32;
    let mut unreadable = 0u32;
    let mut closed = 0u32;
    let mut gate_lines = Vec::with_capacity(GATES.len());
    for (name, off) in GATES {
        let v = rd(off);
        let is_open = v == 0xffff_ffff || ((v & 0xffff_0000) != 0xbadf_0000 && (v & 0x10) != 0);
        let (label, is_unreadable) = if is_open {
            open += 1;
            ("OPEN".to_string(), false)
        } else if let Some(bucket) = badf_bucket(v) {
            // badf* is a bus/decode readback poison (e.g. 0xbadf1100
            // UNDECODED), not a hardware PLM closed value. The EFI handoff
            // readback is authoritative; OS-side we can only mark it
            // unreadable.
            unreadable += 1;
            (format!("UNREADABLE:{bucket}"), true)
        } else {
            closed += 1;
            ("CLOSED".to_string(), false)
        };
        // One gate per aligned row (name width = longest gate name,
        // FLOORSWEEP_PLM): readable and diffable instead of one long line.
        // Keep the main-body hex coloring: all-ones OPEN is green, badf*
        // readback poison is bright red over the whole 10-char hex (0x
        // included), normal values are yellow-0x + cyan-digits.
        let value = cell_val(v);
        let state = format!("[{label}]");
        let state_s = if is_unreadable || label == "CLOSED" {
            red(&state)
        } else {
            green(&state)
        };
        gate_lines.push(format!("      {name:<14} = {value} {state_s}"));
    }
    let gates_ok = closed == 0 && open + unreadable == GATES.len() as u32 && open > 0;
    if tu11x_route {
        println!(
            "  [INFO] PLM gates ({open}/8 OPEN, {unreadable} UNREADABLE, {closed} CLOSED; post-FLR/OS state is informational - the TU11x fuse-shadow route has no gate-open requirement and the EFI handoff readback is authoritative):"
        );
    } else {
        println!(
            "  [{}] PLM gates ({open}/8 OPEN, {unreadable} UNREADABLE, {closed} CLOSED):",
            ok(gates_ok)
        );
    }
    for line in gate_lines {
        println!("{line}");
    }
    if unreadable > 0 {
        println!(
            "      note: UNREADABLE = badf* OS readback poison (e.g. 0xbadf1100 UNDECODED), NOT a closed PLM; the EFI handoff readback is authoritative for those gates"
        );
    }

    if tu11x_route {
        let fs = tu11x_fuse_state(rd);
        println!(
            "  [{}] TU11x fuse-shadow: EN_SW_OVERRIDE={} GEN3_SPEED_DISABLE={} BOOT_GEN23_DIS={} BOOT_GEN3_DIS={} SM_SPEED_SELECT_OR={} PRIV_SEC_EN={} GSP_DEBUG_DIS={} FUSE_WDATA={}",
            ok(fs.shadows_ok()),
            hx32(fs.en_sw),
            hx32(fs.gen3_speed_disable),
            hx32(fs.boot_gen23_dis),
            hx32(fs.boot_gen3_dis),
            hx32(fs.sm_speed_select_or),
            hx32(fs.priv_sec_en),
            hx32(fs.gsp_debug_dis),
            hx32(fs.fuse_wdata)
        );
        println!(
            "  [{}] TU11x Gen3 policy: XP3G_OVR0={} PRIV_MISC_1={} LNKCAP={} LNKCAP2={}",
            ok(fs.policy_ok() && fs.capability_ok()),
            hx32(fs.xp3g_ovr0),
            hx32(fs.priv_misc1),
            hx32(fs.lcap),
            hx32(fs.lcap2)
        );
        println!(
            "      note: OPT_SM_SPEED_SELECT_* shadows do not mirror into FEAT_OVR_SM_SPD (SS0/SS1); read-back proves the shadow write/state only - effective SM rate needs a benchmark"
        );
    }

    let boot0 = rd(0);
    let die_id = (boot0 >> 20) & 0xFFF;
    let die = match turing_die(boot0) {
        Some(d) => d,
        None => {
            println!(
                "  note: PMC_BOOT_0={} die 0x{die_id:03x} is not one of TU102/TU104/TU106/TU116/TU117; using the legacy 3 GPC x 6 TPC layout",
                hx32(boot0)
            );
            TURING_FALLBACK
        }
    };
    println!(
        "  TPC die: {} (PMC_BOOT_0={} die=0x{die_id:03x}; {} = {} TPC / {} SM full die)",
        die.name,
        hx32(boot0),
        layout_desc(die.widths),
        die.full_tpcs(),
        die.full_sms()
    );

    let mut st = Vec::with_capacity(die.gpcs());
    let mut opt = Vec::with_capacity(die.gpcs());
    let mut ctrl = Vec::with_capacity(die.gpcs());
    let mut defective = Vec::with_capacity(die.gpcs());
    let mut disable_cp = Vec::with_capacity(die.gpcs());
    for gpc in 0..die.gpcs() {
        let off = 4 * gpc as u32;
        st.push(rd(0x0002_1c38 + off));
        opt.push(rd(0x0002_1760 + off));
        ctrl.push(rd(0x0002_1838 + off));
        defective.push(rd(TURING_TPC_DEFECTIVE[gpc]));
        disable_cp.push(rd(TURING_TPC_DISABLE_CP[gpc]));
    }
    let st_bad = st
        .iter()
        .any(|&v| v == u32::MAX || badf_bucket(v).is_some());
    let en_sw = rd(0x0002_1040);
    let stat_gpc = rd(0x0002_1c1c);
    let matrix = build_tpc_matrix(die, &st, &defective, &disable_cp, stat_gpc);
    let active_tpcs = matrix.active_tpcs;
    let active_sms = matrix.active_sms;
    let masks_consistent = !st_bad
        && !matrix.stat_gpc_bad
        && (0..die.gpcs()).all(|gpc| {
            let gpc_off = (stat_gpc >> gpc) & 1 != 0;
            let wmask = die.tpc_mask(gpc);
            gpc_off || (st[gpc] & wmask) == ((opt[gpc] | ctrl[gpc]) & wmask)
        });
    let reverse_shadow = active_sms > 0 && active_sms < die.full_sms();
    let tpc_consistent = masks_consistent
        && en_sw == 1
        && active_sms >= 6
        && active_sms % 2 == 0
        // The local TU106 reverse probe historically requires a cut below the
        // 36-SM full die. Other dies may be factory-binned below full SM; for
        // them the matrix is still read-only evidence even if already cut.
        && (die.die_id != 0x166 || reverse_shadow);
    let target_ok = expected_sms.map_or(true, |e| active_sms == e);
    let tpc_ok = tpc_consistent && target_ok;
    let expected_note = match expected_sms {
        Some(e) => format!(" expected {} SM", e),
        None => String::new(),
    };
    if matrix.stat_gpc_bad {
        println!("  [{}] TPC reverse shadow: STAT_GPC unreadable", ok(false));
    } else {
        println!(
            "  [{}] TPC reverse shadow: active_tpcs={} active_sms={}{} (EN_SW_OVERRIDE={}; {} full-die baseline {} SM)",
            ok(tpc_ok),
            active_tpcs,
            active_sms,
            expected_note,
            hx32(en_sw),
            die.name,
            die.full_sms()
        );
    }
    println!(
        "      {:<5}  {:<10}  {:<10}  {:<10}  {:<10}  {:<10}",
        "GPC", "STATUS", "OPT", "CTRL", "DEFECTIVE", "DISABLE_CP"
    );
    for gpc in 0..die.gpcs() {
        println!(
            "      {:<5}  {}  {}  {}  {}  {}",
            format!("GPC{gpc}"),
            cell_val_unreadable(st[gpc]),
            cell_val_unreadable(opt[gpc]),
            cell_val_unreadable(ctrl[gpc]),
            cell_val_unreadable(defective[gpc]),
            cell_val_unreadable(disable_cp[gpc])
        );
    }
    println!(
        "      STAT_GPC={}{}",
        cell_val_unreadable(stat_gpc),
        if matrix.stat_gpc_bad { " [unreadable]" } else { "" }
    );
    let ptop_fs = rd(0x0002_2470);
    println!(
        "      PTOP_FS_STATUS(0x022470)={}{}",
        cell_val_unreadable(ptop_fs),
        badf_bucket(ptop_fs)
            .map(|b| format!(" [{}]", red(b)))
            .unwrap_or_default()
    );
    for line in &matrix.lines {
        println!("{line}");
    }
    if matrix.bad_gpcs > 0 {
        println!(
            "  note: {} GPC status word(s) unreadable; active_tpcs is a lower-bound/partial count",
            matrix.bad_gpcs
        );
    }

    print_rebar_check(drv, g);
}

// ---------------------------------------------------------------- topology diagnostics
// Read-only GR / PTOP / PRI-ringmaster topology decode (whole-GPC adjudication).
// Field definitions:
//   - GR_TOPO 0x00409604 = envytools gf100_hub_ctxctl UNITS:
//       bits[4:0] GPC_COUNT, bits[20:16] ROP_COUNT. byte3 is the FBIO slot
//       count (bus/32, field-calibrated), byte1 is raw/unknown (normally 0).
//   - GR GPC unit 0x00502608 + STRIDE*g = gf100_gpc_ctxctl UNITS (GA100
//       offset +0x2608): bits[4:0] TPC_COUNT, bits[20:16] UNK_ZCULL_COUNT
//       (labeled raw/unknown here; nvgpu GR init reads it as record +4).
//   - Per-GPC window (P0 GPC0 power/routing probe, read-only):
//       +0x0c = 0x00502614 + STRIDE*g gf100_gpc_ctxctl RED_SWITCH
//         (PAUSE_GPC bit1, POWER_GPC bit5, ENABLE_GPC bit9, UNK11 bit11);
//       +0x10 = 0x00502618 + STRIDE*g MYINDEX/GPCID (envytools MYINDEX,
//         ctxctl intro: "GPCID - the id of containing GPC").
//   - PRI ringmaster 0x0012xxxx: field decode follows the nvgpu hwref
//       PRI ringmaster definitions (RING_ENUM_*, RING_COMMAND, RING_DEBUG,
//       GPC_RS_MAP, etc.). Every word is bucket-checked before decoding.
const GR_TOPO_UNITS: u32 = 0x0040_9604;
const PTOP_SCAL_NUM_GPCS: u32 = 0x0002_2430;
const PTOP_SCAL_TPC_GPC: u32 = 0x0002_2434;
const GR_GPC_UNIT_BASE: u32 = 0x0050_2608;
const GR_GPC_RED_SWITCH_BASE: u32 = 0x0050_2614;
const GR_GPC_MYINDEX_BASE: u32 = 0x0050_2618;
const GR_GPC_UNIT_STRIDE: u32 = 0x0000_8000;
/// Hopper GH100 and Blackwell GB20x use the 0x10000 physical-slot stride for
/// GR_GPC_WINDOW (H200 2026-12-28 and GB20x 2026-12-28 field scans:
/// 0x502608/0x512608/... valid records; the 0x8000 dense stride aliases onto
/// garbage on odd units and misses the upper physical slots).
const GR_GPC_UNIT_STRIDE_PHYSICAL: u32 = 0x0001_0000;

const TURING_STATUS_OPT_GPC: u32 = 0x0002_1c1c;
const TURING_STATUS_OPT_TPC_GPC0: u32 = 0x0002_1c38;
// Turing OPT maps GA100-class 0x820xxx - 0x7FF000 -> 0x21xxx:
// 0x820350 -> 0x21350 and 0x8205c4 -> 0x215c4 (loader cmp_fuse_core.rs).
const TURING_OPT_GPC_DISABLE: u32 = 0x0002_1350;
const TURING_OPT_GPC_DEFECTIVE: u32 = 0x0002_15c4;
const AMPADA_STATUS_OPT_GPC: u32 = 0x0082_0c1c;

const RING_COMMAND: u32 = 0x0012_004c;
const RING_START_RESULTS: u32 = 0x0012_0050;
const RING_INTERRUPT_STATUS0: u32 = 0x0012_0058;
const RING_INTERRUPT_STATUS1: u32 = 0x0012_005c;
const RING_GLOBAL_CTL: u32 = 0x0012_0060;
const RING_DEBUG: u32 = 0x0012_0068;
const RING_ENUM_LTC: u32 = 0x0012_006c;
const RING_ENUM_SYS: u32 = 0x0012_0070;
const RING_ENUM_FBP: u32 = 0x0012_0074;
const RING_ENUM_GPC: u32 = 0x0012_0078;
const RING_RESET_PLM: u32 = 0x0012_00a0;
const RING_PRIV_LEVEL_MASK: u32 = 0x0012_00a4;
const GPC_RS_MAP_BASE: u32 = 0x0012_00c0;
const GPC_RS_MAP_COUNT: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TopoFamily {
    Turing,
    AmpAda,
    Unknown,
}

impl TopoFamily {
    fn label(self) -> &'static str {
        match self {
            TopoFamily::Turing => "turing",
            TopoFamily::AmpAda => "ampere/ada/blackwell/hopper",
            TopoFamily::Unknown => "unmapped",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TopoGeometry {
    label: String,
    widths: Vec<u8>,
    full_gpcs: usize,
    source: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TopoGrUnit {
    /// Dense GR unit ordinal (register window index).
    unit: usize,
    /// Physical GPC index resolved via the STATUS_OPT_GPC active mask (equals
    /// `unit` when no mask is available or the mask is dense/full).
    gpc: usize,
    addr: u32,
    raw: u32,
    readable: bool,
    tpc_count: Option<u32>,
    word4: Option<u32>,
    /// Per-GPC window P0 probe: RED_SWITCH and MYINDEX/GPCID.
    red_switch_addr: u32,
    red_switch_raw: u32,
    red_switch_readable: bool,
    pause_gpc: Option<bool>,
    power_gpc: Option<bool>,
    enable_gpc: Option<bool>,
    myindex_addr: u32,
    myindex_raw: u32,
    myindex_readable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TopoRingWords {
    command: u32,
    start_results: u32,
    intr0: u32,
    intr1: u32,
    global_ctl: u32,
    debug: u32,
    enum_ltc: u32,
    enum_sys: u32,
    enum_fbp: u32,
    enum_gpc: u32,
    reset_plm: u32,
    priv_level_mask: u32,
    gpc_rs_map: Vec<u32>,
}

impl TopoRingWords {
    fn read(rd: &dyn Fn(u32) -> u32) -> Self {
        let mut gpc_rs_map = Vec::with_capacity(GPC_RS_MAP_COUNT);
        for i in 0..GPC_RS_MAP_COUNT {
            gpc_rs_map.push(rd(GPC_RS_MAP_BASE + 4 * i as u32));
        }
        Self {
            command: rd(RING_COMMAND),
            start_results: rd(RING_START_RESULTS),
            intr0: rd(RING_INTERRUPT_STATUS0),
            intr1: rd(RING_INTERRUPT_STATUS1),
            global_ctl: rd(RING_GLOBAL_CTL),
            debug: rd(RING_DEBUG),
            enum_ltc: rd(RING_ENUM_LTC),
            enum_sys: rd(RING_ENUM_SYS),
            enum_fbp: rd(RING_ENUM_FBP),
            enum_gpc: rd(RING_ENUM_GPC),
            reset_plm: rd(RING_RESET_PLM),
            priv_level_mask: rd(RING_PRIV_LEVEL_MASK),
            gpc_rs_map,
        }
    }
}

#[derive(Clone, Debug)]
struct TopologyReport {
    boot0: u32,
    die_id: u32,
    family: TopoFamily,
    geometry: Option<TopoGeometry>,
    ptop_gpc_raw: u32,
    ptop_gpc: Option<u32>,
    ptop_tpc_raw: u32,
    ptop_tpc: Option<u32>,
    gr_raw: u32,
    gr_gpc_count: Option<u32>,
    gr_rop_partitions: Option<u32>,
    gr_fbio_slots: Option<u32>,
    gr_byte1: Option<u32>,
    status_gpc_addr: Option<u32>,
    status_gpc_raw: u32,
    status_gpc_readable: bool,
    status_disabled_mask: Option<u32>,
    status_active_mask: Option<u32>,
    status_ignored_bits: Option<u32>,
    expected_active_gpc: Option<u32>,
    opt_gpc_disable_addr: Option<u32>,
    opt_gpc_disable_raw: u32,
    opt_gpc_defective_addr: Option<u32>,
    opt_gpc_defective_raw: u32,
    gr_units: Vec<TopoGrUnit>,
    gr_unit_stride: u32,
    gr_tpc_sum_readable: u32,
    gr_tpc_sum: Option<u32>,
    status_active_tpcs: Option<u32>,
    status_active_tpcs_partial: bool,
    per_gpc_tpc_mismatch: bool,
    ring: TopoRingWords,
    warnings: Vec<String>,
    notes: Vec<String>,
}

impl TopologyReport {
    fn gr_tpc_comparison(&self) -> &'static str {
        match (
            self.gr_tpc_sum,
            self.status_active_tpcs,
            self.status_active_tpcs_partial,
        ) {
            (Some(gr), Some(status), false) if gr != status => "MISMATCH",
            (Some(_), Some(_), false) if self.per_gpc_tpc_mismatch => "SUM MATCH, PER-GPC MISMATCH",
            (Some(_), Some(_), false) => "MATCH",
            _ => "SKIPPED",
        }
    }
}

/// Readable word: not badf poison and not the all-ones teardown/fill value.
fn topo_plain_readable(v: u32) -> bool {
    badf_bucket(v).is_none() && v != 0xFFFF_FFFF
}

fn topo_unreadable_label(v: u32) -> Option<&'static str> {
    if let Some(b) = badf_bucket(v) {
        return Some(b);
    }
    if v == 0xFFFF_FFFF {
        return Some("ALL_ONES_UNREADABLE");
    }
    None
}

fn topo_word_fmt(v: u32) -> String {
    match topo_unreadable_label(v) {
        Some(tag) => format!("{} [{}]", hx32(v), red(tag)),
        None => hx32(v),
    }
}

fn topology_family(boot0: u32, fam: &str) -> TopoFamily {
    if let Some(d) = die_by_boot0(boot0) {
        return match d.family {
            DieFamily::Turing => TopoFamily::Turing,
            DieFamily::Ampere
            | DieFamily::Ada
            | DieFamily::Hopper
            | DieFamily::Blackwell => TopoFamily::AmpAda,
        };
    }
    if fam == "turing" {
        TopoFamily::Turing
    } else if fam == "ampere" || fam == "ada" || fam == "hopper" || fam.starts_with("blackwell") {
        TopoFamily::AmpAda
    } else {
        TopoFamily::Unknown
    }
}

/// GR_GPC_WINDOW window stride: Hopper GH100 and Blackwell GB20x use 0x10000
/// window spacing instead of the Turing/Ada 0x8000 spacing.
fn gr_window_stride(fam: &str) -> u32 {
    if fam == "hopper" || fam.starts_with("blackwell") {
        GR_GPC_UNIT_STRIDE_PHYSICAL
    } else {
        GR_GPC_UNIT_STRIDE
    }
}

/// Only Hopper GH100 keeps physical-slot ordering (its field sample has all
/// 8 GPCs active). Blackwell GB20x packs active GPCs densely into window
/// slots 0..active-1 and maps them through STATUS_OPT_GPC (issue #237
/// 5070 Ti active_mask=0x7e: slots 0..5 = GPC1..6, slot6 floorswept).
fn gr_window_is_physical_slot(fam: &str) -> bool {
    fam == "hopper"
}

/// Known die table first (reuses die_by_boot0); otherwise a sane PTOP
/// topology (0x22430 GPC count / 0x22434 TPC/GPC) as a conservative uniform
/// fallback. Unknown + unreadable PTOP returns None (never assume 8x6 here).
fn topology_geometry(
    boot0: u32,
    ptop_gpc: Option<u32>,
    ptop_tpc: Option<u32>,
) -> Option<TopoGeometry> {
    if let Some(d) = die_by_boot0(boot0) {
        return Some(TopoGeometry {
            label: d.name.to_string(),
            widths: d.widths.to_vec(),
            full_gpcs: d.gpcs(),
            source: "die table",
        });
    }
    let (g, t) = (ptop_gpc?, ptop_tpc?);
    if !(1..=16).contains(&g) || !(1..=16).contains(&t) {
        return None;
    }
    Some(TopoGeometry {
        label: format!("die-0x{:03x}", (boot0 >> 20) & 0xfff),
        widths: vec![t as u8; g as usize],
        full_gpcs: g as usize,
        source: "PTOP",
    })
}

fn ring_cmd_name(cmd: u32) -> &'static str {
    match cmd {
        0 => "NO_CMD",
        1 => "START_RING",
        2 => "ACK_INTERRUPT",
        3 => "ENUMERATE_STATIONS",
        4 => "ENUMERATE_AND_START_RING",
        5 => "NO_TAG_ENUMERATE_AND_START_RING",
        _ => "UNKNOWN",
    }
}

fn ring_bc_grp_name(group: u32) -> &'static str {
    match group {
        0 => "ALL",
        1 => "GPC",
        2 => "FBP",
        3 => "SYS",
        4 => "L2",
        6 => "SYSC",
        8 => "NO_TAG_ALL",
        9 => "NO_TAG_GPC",
        10 => "NO_TAG_FBP",
        11 => "NO_TAG_SYS",
        12 => "NO_TAG_L2",
        14 => "NO_TAG_SYSC",
        _ => "UNKNOWN",
    }
}

fn ring_intr0_fault_names(v: u32) -> Vec<&'static str> {
    let mut out = Vec::new();
    for (bit, name) in [
        (0u32, "RING_START_CONN_FAULT"),
        (1, "DISCONNECT_FAULT"),
        (2, "OVERFLOW_FAULT"),
        (3, "RING_ENUMERATION_FAULT"),
        (4, "GPC_RS_MAP_CONFIG_FAULT"),
        (8, "GBL_WRITE_ERROR_SYS"),
        (10, "GBL_WRITE_ERROR_SYSC"),
    ] {
        if (v >> bit) & 1 != 0 {
            out.push(name);
        }
    }
    if (v >> 16) & 0xffff != 0 {
        out.push("GBL_WRITE_ERROR_FBP");
    }
    out
}

fn decode_ring_intr0(v: u32) -> String {
    let mut parts: Vec<String> = ring_intr0_fault_names(v)
        .into_iter()
        .map(|n| n.to_string())
        .collect();
    let fbp = (v >> 16) & 0xffff;
    if fbp != 0 {
        parts.push(format!("GBL_WRITE_ERROR_FBP=0x{fbp:04x}"));
    }
    let other = v & !0xffff_051f;
    if other != 0 {
        parts.push(format!("other=0x{other:08x} raw"));
    }
    if parts.is_empty() {
        "faults=none".to_string()
    } else {
        format!("faults=[{}]", parts.join(","))
    }
}

fn ring_gpc_bits(mask: u32) -> String {
    let bits: Vec<String> = (0..32)
        .filter(|b| (mask >> b) & 1 != 0)
        .map(|b| b.to_string())
        .collect();
    if bits.is_empty() {
        "none".to_string()
    } else {
        format!("[{}]", bits.join(","))
    }
}

fn decode_ring_plm_fields(v: u32) -> String {
    format!(
        "read_prot=0x{:x} write_prot=0x{:x} rd_viol={} wr_viol={} src_rd_ctrl={} src_wr_ctrl={} src_en=0x{:05x}",
        v & 0xf,
        (v >> 4) & 0xf,
        (v >> 8) & 1,
        (v >> 9) & 1,
        (v >> 10) & 1,
        (v >> 11) & 1,
        (v >> 12) & 0xfffff
    )
}

fn decode_ring_debug(v: u32) -> String {
    let map_status = v & 0xfff;
    let state = (v >> 28) & 0x7;
    let timeout = (v >> 24) & 0xf;
    let other = v & !0x7f00_0fff;
    let mut out = format!("gpc_rs_map_status=0x{map_status:03x}");
    if map_status == 0 {
        out.push_str(" (INVALID)");
    }
    out.push_str(&format!(" rs_map_state={state}"));
    if state == 0 {
        out.push_str(" (INVALID)");
    } else {
        out.push_str(" (raw)");
    }
    out.push_str(&format!(" rs_map_timeout={timeout}"));
    if other != 0 {
        out.push_str(&format!(" other=0x{other:08x} raw"));
    }
    out
}

fn decode_gpc_red_switch(v: u32) -> String {
    let pause = (v >> 1) & 1;
    let power = (v >> 5) & 1;
    let enable = (v >> 9) & 1;
    let unk11 = (v >> 11) & 1;
    let known = (1u32 << 1) | (1u32 << 5) | (1u32 << 9) | (1u32 << 11);
    let other = v & !known;
    let mut out = format!("PAUSE_GPC={pause} POWER_GPC={power} ENABLE_GPC={enable}");
    if unk11 != 0 {
        out.push_str(&format!(" UNK11={unk11}"));
    }
    if other != 0 {
        out.push_str(&format!(" other=0x{other:08x} raw"));
    }
    out
}

fn decode_gpc_rs_map_entry(v: u32) -> String {
    let smc_en = (v >> 31) & 1;
    let engine_id_b8 = (v >> 8) & 1;
    let local_cluster = v & 0xf;
    let other = v & !((1u32 << 31) | (1u32 << 8) | 0xf);
    format!(
        "smc_en={smc_en} smc_engine_id_b8={engine_id_b8} local_cluster={local_cluster} other=0x{other:08x} raw"
    )
}

fn analyze_topology(rd: &dyn Fn(u32) -> u32, boot0: u32, fam: &str) -> TopologyReport {
    let die_id = (boot0 >> 20) & 0xfff;
    let family = topology_family(boot0, fam);

    let ptop_gpc_raw = rd(PTOP_SCAL_NUM_GPCS);
    let ptop_tpc_raw = rd(PTOP_SCAL_TPC_GPC);
    let ptop_gpc = if topo_plain_readable(ptop_gpc_raw) {
        let n = ptop_gpc_raw & 0x1f;
        if (1..=16).contains(&n) { Some(n) } else { None }
    } else {
        None
    };
    let ptop_tpc = if topo_plain_readable(ptop_tpc_raw) {
        let n = ptop_tpc_raw & 0x1f;
        if (1..=16).contains(&n) { Some(n) } else { None }
    } else {
        None
    };
    let geometry = topology_geometry(boot0, ptop_gpc, ptop_tpc);

    let gr_raw = rd(GR_TOPO_UNITS);
    let gr_readable = topo_plain_readable(gr_raw);
    let gr_gpc_count = gr_readable.then(|| gr_raw & 0x1f);
    let gr_rop_partitions = gr_readable.then(|| (gr_raw >> 16) & 0x1f);
    let gr_fbio_slots = gr_readable.then(|| (gr_raw >> 24) & 0xff);
    let gr_byte1 = gr_readable.then(|| (gr_raw >> 8) & 0xff);

    let (status_gpc_addr, status_tpc_base, opt_gpc_disable_addr, opt_gpc_defective_addr) =
        match family {
            TopoFamily::Turing => (
                Some(TURING_STATUS_OPT_GPC),
                Some(TURING_STATUS_OPT_TPC_GPC0),
                Some(TURING_OPT_GPC_DISABLE),
                Some(TURING_OPT_GPC_DEFECTIVE),
            ),
            TopoFamily::AmpAda => (
                Some(AMPADA_STATUS_OPT_GPC),
                Some(TPC_STATUS_BASE),
                Some(OPT_GPC_DISABLE),
                Some(OPT_GPC_DEFECTIVE),
            ),
            TopoFamily::Unknown => (None, None, None, None),
        };

    let status_gpc_raw = status_gpc_addr.map_or(0, |a| rd(a));
    let status_gpc_readable =
        status_gpc_addr.is_some() && topo_plain_readable(status_gpc_raw);
    let opt_gpc_disable_raw = opt_gpc_disable_addr.map_or(0, |a| rd(a));
    let opt_gpc_defective_raw = opt_gpc_defective_addr.map_or(0, |a| rd(a));

    let mut status_disabled_mask = None;
    let mut status_active_mask = None;
    let mut status_ignored_bits = None;
    let mut expected_active_gpc = None;
    if status_gpc_readable {
        if let Some(geom) = &geometry {
            let full = geom.full_gpcs as u32;
            let limit = if full >= 32 {
                u32::MAX
            } else if full == 0 {
                0
            } else {
                (1u32 << full) - 1
            };
            let disabled = status_gpc_raw & limit;
            let active = limit & !disabled;
            status_disabled_mask = Some(disabled);
            status_active_mask = Some(active);
            let ignored = status_gpc_raw & !limit;
            if ignored != 0 {
                status_ignored_bits = Some(ignored);
            }
            expected_active_gpc = Some(active.count_ones());
        }
    }

    let mut gr_units = Vec::new();
    let mut gr_tpc_sum_readable = 0u32;
    let mut gr_tpc_partial = false;
    let mut status_active_tpcs = None;
    let mut status_active_tpcs_partial = false;
    let mut status_active_per_gpc: Vec<Option<u32>> = Vec::new();
    let physical_slots = gr_window_is_physical_slot(fam);
    let gr_unit_stride = gr_window_stride(fam);

    if let Some(geom) = &geometry {
        // nvdriver's GR init loops `index in 0..RING_ENUM_GPC` and resolves
        // each dense GR unit index to a physical GPC via the nth set bit of
        // the active-GPC fuse mask (`gr_init.rs` `_nv033435rm`). Reading all
        // full-die windows instead makes units past the active count look
        // like floor-swept "missing GPCs" and mislabels shifted masks.
        // Hopper GH100 keeps physical-slot indexing (all-active field
        // sample); Blackwell GB20x packs active GPCs densely (5070 Ti
        // active_mask=0x7e: slots 0..5 = GPC1..6, slot6 floorswept).
        let scan_count = if physical_slots {
            geom.full_gpcs
        } else if let Some(active) = expected_active_gpc {
            (active as usize).min(geom.full_gpcs)
        } else if let Some(gr_n) = gr_gpc_count {
            if gr_n > 0 {
                (gr_n as usize).min(geom.full_gpcs)
            } else {
                0
            }
        } else {
            geom.full_gpcs
        };
        let physical_gpc_for_unit = |unit: usize| -> usize {
            if physical_slots {
                return unit;
            }
            if let Some(mask) = status_active_mask {
                let mut seen = 0usize;
                for bit in 0..32u32 {
                    if (mask >> bit) & 1 != 0 {
                        if seen == unit {
                            return bit as usize;
                        }
                        seen += 1;
                    }
                }
                unit
            } else {
                unit
            }
        };
        for unit in 0..scan_count {
            let addr = GR_GPC_UNIT_BASE + gr_unit_stride * unit as u32;
            let raw = rd(addr);
            let readable = topo_plain_readable(raw);
            let (tpc_count, word4) = if readable {
                (Some(raw & 0x1f), Some((raw >> 16) & 0x1f))
            } else {
                (None, None)
            };
            if let Some(t) = tpc_count {
                gr_tpc_sum_readable += t;
            } else {
                gr_tpc_partial = true;
            }
            let red_switch_addr = GR_GPC_RED_SWITCH_BASE + gr_unit_stride * unit as u32;
            let red_switch_raw = rd(red_switch_addr);
            let red_switch_readable = topo_plain_readable(red_switch_raw);
            let (pause_gpc, power_gpc, enable_gpc) = if red_switch_readable {
                (
                    Some((red_switch_raw >> 1) & 1 != 0),
                    Some((red_switch_raw >> 5) & 1 != 0),
                    Some((red_switch_raw >> 9) & 1 != 0),
                )
            } else {
                (None, None, None)
            };
            let myindex_addr = GR_GPC_MYINDEX_BASE + gr_unit_stride * unit as u32;
            let myindex_raw = rd(myindex_addr);
            let myindex_readable = topo_plain_readable(myindex_raw);
            gr_units.push(TopoGrUnit {
                unit,
                gpc: physical_gpc_for_unit(unit),
                addr,
                raw,
                readable,
                tpc_count,
                word4,
                red_switch_addr,
                red_switch_raw,
                red_switch_readable,
                pause_gpc,
                power_gpc,
                enable_gpc,
                myindex_addr,
                myindex_raw,
                myindex_readable,
            });
        }
        if let Some(tpc_base) = status_tpc_base {
            if status_gpc_readable {
                let mut total = 0u32;
                let mut partial = false;
                for (g, &w) in geom.widths.iter().enumerate() {
                    let width = w as u32;
                    if width == 0 {
                        status_active_per_gpc.push(Some(0));
                        continue;
                    }
                    let gpc_disabled = status_disabled_mask
                        .map_or(false, |m| (m >> g) & 1 != 0);
                    if gpc_disabled {
                        status_active_per_gpc.push(Some(0));
                        continue;
                    }
                    let raw = rd(tpc_base + 4 * g as u32);
                    if !topo_plain_readable(raw) {
                        status_active_per_gpc.push(None);
                        partial = true;
                        continue;
                    }
                    let mask = if width >= 32 {
                        u32::MAX
                    } else {
                        (1u32 << width) - 1
                    };
                    let off = (raw & mask).count_ones();
                    let active = width.saturating_sub(off);
                    total += active;
                    status_active_per_gpc.push(Some(active));
                }
                status_active_tpcs = Some(total);
                status_active_tpcs_partial = partial;
            }
        }
    }
    let gr_tpc_sum = if !gr_units.is_empty() && !gr_tpc_partial {
        Some(gr_tpc_sum_readable)
    } else {
        None
    };

    let ring = TopoRingWords::read(rd);
    let ring_gpc = if topo_plain_readable(ring.enum_gpc) {
        Some(ring.enum_gpc & 0x1f)
    } else {
        None
    };

    let mut warnings = Vec::new();
    let mut notes = Vec::new();

    if status_gpc_addr.is_none() {
        notes.push(format!(
            "STATUS_OPT_GPC address not mapped for family {}; active GPC/TPC count from status unavailable",
            family.label()
        ));
    } else if !status_gpc_readable {
        let addr = status_gpc_addr.unwrap();
        let tag = topo_unreadable_label(status_gpc_raw).unwrap_or("UNREADABLE");
        notes.push(format!(
            "STATUS_OPT_GPC 0x{addr:08x} unreadable [{tag}]; active GPC/TPC count from status unavailable"
        ));
    }
    if ptop_gpc.is_none() {
        let tag = topo_unreadable_label(ptop_gpc_raw).unwrap_or("IMPLAUSIBLE");
        notes.push(format!(
            "PTOP 0x00022430 raw=0x{:08x} [{tag}]; full-die GPC count unavailable",
            ptop_gpc_raw
        ));
    }
    if !gr_readable {
        let tag = topo_unreadable_label(gr_raw).unwrap_or("UNREADABLE");
        notes.push(format!(
            "GR_TOPO 0x00409604 unreadable [{tag}]; GR gpc_count/rop decode skipped"
        ));
    }
    if geometry.is_none() {
        notes.push(format!(
            "die layout unknown (PMC_BOOT_0=0x{boot0:08x} die=0x{die_id:03x}); GR unit TPC scan skipped (conservative)"
        ));
    }
    if let Some(geom) = &geometry {
        if geom.source == "die table" {
            if let Some(ptop) = ptop_gpc {
                if ptop as usize != geom.full_gpcs {
                    notes.push(format!(
                        "PTOP full-die GPC count={ptop} differs from die-table layout {} ({} GPC slots)",
                        geom.label, geom.full_gpcs
                    ));
                }
            }
        }
    }

    if let Some(gr_gpc) = gr_gpc_count {
        if gr_gpc == 0 {
            warnings.push("GR gpc_count=0 (no active GPC reported)".to_string());
        }
        if let Some(ptop) = ptop_gpc {
            let active_matches = expected_active_gpc == Some(gr_gpc) && gr_gpc < ptop;
            if gr_gpc != ptop && !active_matches {
                warnings.push(format!(
                    "GR gpc_count={gr_gpc} != PTOP full-die GPC count (0x22430)={ptop}"
                ));
            }
        }
        if let Some(rg) = ring_gpc {
            if gr_gpc != rg {
                warnings.push(format!(
                    "GR gpc_count={gr_gpc} != RING_ENUM_GPC (0x120078)={rg}"
                ));
            }
        }
        if let Some(active) = expected_active_gpc {
            if gr_gpc != active {
                let full = geometry.as_ref().map_or(0, |g| g.full_gpcs);
                warnings.push(format!(
                    "GR gpc_count={gr_gpc} != STATUS_OPT_GPC active GPC count={active}/{full}"
                ));
            }
        }
    }
    if let Some(rg) = ring_gpc {
        if let Some(active) = expected_active_gpc {
            if rg != active {
                let full = geometry.as_ref().map_or(0, |g| g.full_gpcs);
                warnings.push(format!(
                    "RING_ENUM_GPC (0x120078)={rg} != STATUS_OPT_GPC active GPC count={active}/{full}"
                ));
            }
        }
        if let Some(ptop) = ptop_gpc {
            let active_matches = expected_active_gpc == Some(rg) && rg < ptop;
            if rg != ptop
                && gr_gpc_count.map_or(true, |g| g != rg)
                && !active_matches
            {
                warnings.push(format!(
                    "RING_ENUM_GPC (0x120078)={rg} != PTOP full-die GPC count (0x22430)={ptop}"
                ));
            }
        }
    }
    if let (Some(gr_gpc), Some(rg)) = (gr_gpc_count, ring_gpc) {
        if gr_gpc == rg {
            if let Some(active) = expected_active_gpc {
                if gr_gpc != active {
                    notes.push(format!(
                        "GR gpc_count={gr_gpc} and RING_ENUM_GPC={rg} agree, but both differ from STATUS_OPT_GPC active GPC count={active}"
                    ));
                }
            }
        }
    }
    if let (Some(gr_gpc), Some(active), Some(geom)) = (
        gr_gpc_count,
        expected_active_gpc,
        geometry.as_ref(),
    ) {
        if gr_gpc == active {
            if let Some(ptop) = ptop_gpc {
                if active < ptop {
                    notes.push(format!(
                        "GR gpc_count={active} matches STATUS_OPT_GPC active GPC count={active}/{} (disabled mask 0x{:x}); below PTOP full-die GPC count={ptop} as expected for disabled GPC slots",
                        geom.full_gpcs,
                        status_disabled_mask.unwrap_or(0)
                    ));
                }
            }
        }
    }
    if !physical_slots {
        if let (Some(active), Some(mask), Some(geom)) =
            (expected_active_gpc, status_active_mask, geometry.as_ref())
        {
            let full_mask = if geom.full_gpcs >= 32 {
                u32::MAX
            } else if geom.full_gpcs == 0 {
                0
            } else {
                (1u32 << geom.full_gpcs) - 1
            };
            if active < geom.full_gpcs as u32 || mask != full_mask {
                let map_txt = gr_units
                    .iter()
                    .map(|u| format!("unit{}->GPC{}", u.unit, u.gpc))
                    .collect::<Vec<_>>()
                    .join(",");
                notes.push(format!(
                    "GR_GPC_WINDOW units are dense over active GPCs (0..{active}); mapped via STATUS_OPT_GPC active_mask=0x{mask:x} ({map_txt})"
                ));
            }
        }
    }

    let mut per_gpc_tpc_mismatch = false;
    if !gr_units.is_empty() {
        for u in &gr_units {
            if !u.readable {
                let tag = topo_unreadable_label(u.raw).unwrap_or("UNREADABLE");
                warnings.push(format!(
                    "GPC{} UNITS 0x{:08x} unreadable [{}]",
                    u.gpc, u.addr, tag
                ));
            }
            if !u.red_switch_readable {
                let tag = topo_unreadable_label(u.red_switch_raw).unwrap_or("UNREADABLE");
                warnings.push(format!(
                    "GPC{} RED_SWITCH 0x{:08x} unreadable [{}]",
                    u.gpc, u.red_switch_addr, tag
                ));
            } else {
                let pause = u.pause_gpc.unwrap_or(false);
                let power = u.power_gpc.unwrap_or(false);
                let enable = u.enable_gpc.unwrap_or(false);
                if !power || !enable {
                    warnings.push(format!(
                        "GPC{} RED_SWITCH 0x{:08x}=0x{:08x} PAUSE_GPC={} POWER_GPC={} ENABLE_GPC={} (not powered/enabled)",
                        u.gpc,
                        u.red_switch_addr,
                        u.red_switch_raw,
                        pause as u8,
                        power as u8,
                        enable as u8
                    ));
                }
                if pause {
                    warnings.push(format!(
                        "GPC{} RED_SWITCH 0x{:08x}=0x{:08x} PAUSE_GPC=1 (paused)",
                        u.gpc, u.red_switch_addr, u.red_switch_raw
                    ));
                }
            }
            if !u.myindex_readable {
                let tag = topo_unreadable_label(u.myindex_raw).unwrap_or("UNREADABLE");
                warnings.push(format!(
                    "GPC{} MYINDEX/GPCID 0x{:08x} unreadable [{}]",
                    u.gpc, u.myindex_addr, tag
                ));
            }
        }
        let mut zero_gpcs = Vec::new();
        for u in &gr_units {
            if let Some(t) = u.tpc_count {
                if t == 0 {
                    zero_gpcs.push(u.gpc);
                    let disabled = status_disabled_mask
                        .map_or(false, |m| (m >> u.gpc) & 1 != 0);
                    warnings.push(format!(
                        "GR unit GPC{} TPC_COUNT=0 (raw=0x{:08x}) [GPC {} in STATUS_OPT_GPC]",
                        u.gpc,
                        u.raw,
                        if disabled { "disabled" } else { "not marked disabled" }
                    ));
                }
            }
        }
        if zero_gpcs.len() == gr_units.len() {
            warnings.push(format!(
                "all {} GR GPC units report TPC_COUNT=0",
                gr_units.len()
            ));
        }
        if gr_tpc_partial {
            let unread = gr_units.iter().filter(|u| !u.readable).count();
            notes.push(format!(
                "{unread} GR unit word(s) unreadable; GR TPC sum is partial and sum mismatch check skipped"
            ));
        }
        if let (Some(sum), Some(status_tpcs)) = (gr_tpc_sum, status_active_tpcs) {
            if !status_active_tpcs_partial {
                if sum != status_tpcs {
                    warnings.push(format!(
                        "GR unit TPC sum={sum} != STATUS_OPT_TPC_GPC active TPC count={status_tpcs} (GPC disable mask applied)"
                    ));
                }
            } else {
                notes.push(format!(
                    "STATUS_OPT_TPC_GPC active TPC count is partial; GR unit TPC sum={sum} comparison skipped"
                ));
            }
        } else if status_active_tpcs.is_none() && status_gpc_readable {
            notes.push(
                "STATUS_OPT_TPC_GPC active TPC count unavailable; GR unit TPC sum comparison skipped"
                    .to_string(),
            );
        }
        for u in &gr_units {
            if let (Some(gt), Some(Some(st))) =
                (u.tpc_count, status_active_per_gpc.get(u.gpc))
            {
                if gt != *st {
                    per_gpc_tpc_mismatch = true;
                    warnings.push(format!(
                        "GR unit GPC{} TPC_COUNT={gt} != STATUS_OPT_TPC_GPC active={st}",
                        u.gpc
                    ));
                }
            }
        }
    }

    if topo_plain_readable(ring.global_ctl) && (ring.global_ctl & 1) != 0 {
        warnings.push("RING_GLOBAL_CTL (0x120060) ring_reset=1 (ASSERTED)".to_string());
    }
    if topo_plain_readable(ring.start_results) && (ring.start_results & 1) == 0 {
        warnings.push("RING_START_RESULTS (0x120050) connectivity=0 (FAIL)".to_string());
    }
    if topo_plain_readable(ring.intr0) {
        let faults = ring_intr0_fault_names(ring.intr0);
        if !faults.is_empty() {
            warnings.push(format!(
                "RING_INTERRUPT_STATUS0 (0x120058) faults set: {}",
                faults.join(",")
            ));
        }
    }
    if topo_plain_readable(ring.intr1) && ring.intr1 != 0 {
        warnings.push(format!(
            "RING_INTERRUPT_STATUS1 (0x12005c) GBL_WRITE_ERROR_GPC=0x{:08x}",
            ring.intr1
        ));
    }

    TopologyReport {
        boot0,
        die_id,
        family,
        geometry,
        ptop_gpc_raw,
        ptop_gpc,
        ptop_tpc_raw,
        ptop_tpc,
        gr_raw,
        gr_gpc_count,
        gr_rop_partitions,
        gr_fbio_slots,
        gr_byte1,
        status_gpc_addr,
        status_gpc_raw,
        status_gpc_readable,
        status_disabled_mask,
        status_active_mask,
        status_ignored_bits,
        expected_active_gpc,
        opt_gpc_disable_addr,
        opt_gpc_disable_raw,
        opt_gpc_defective_addr,
        opt_gpc_defective_raw,
        gr_units,
        gr_unit_stride,
        gr_tpc_sum_readable,
        gr_tpc_sum,
        status_active_tpcs,
        status_active_tpcs_partial,
        per_gpc_tpc_mismatch,
        ring,
        warnings,
        notes,
    }
}

fn print_topology_diag(rd: &dyn Fn(u32) -> u32, fam: &str) {
    let boot0 = rd(0);
    let rep = analyze_topology(rd, boot0, fam);
    println!("--- topology (GR_TOPO / PTOP / PRI ringmaster; read-only) ---");

    if let (Some(gpc), Some(rop), Some(fbio), Some(b1)) = (
        rep.gr_gpc_count,
        rep.gr_rop_partitions,
        rep.gr_fbio_slots,
        rep.gr_byte1,
    ) {
        println!(
            "  GR_TOPO_409604 {} = {} (gpc_count={gpc} bits[4:0], rop_partitions={rop} bits[20:16], fbio_slots={fbio} byte3, byte1=0x{b1:02x} raw; anchors 06030005/08040003/08040006)",
            off_h(GR_TOPO_UNITS),
            hx32(rep.gr_raw)
        );
    } else {
        let tag = topo_unreadable_label(rep.gr_raw).unwrap_or("UNREADABLE");
        println!(
            "  GR_TOPO_409604 {} = {} [{}] (decode skipped; anchors 06030005/08040003/08040006)",
            off_h(GR_TOPO_UNITS),
            hx32(rep.gr_raw),
            red(tag)
        );
    }

    let ptop_fmt = |raw: u32, dec: Option<u32>, name: &str| match dec {
        Some(n) => format!("{name}={n} (raw={})", hx32(raw)),
        None => format!("{name}=n/a ({})", topo_word_fmt(raw)),
    };
    println!(
        "  PTOP topology {} / {} = {} {}",
        off_h(PTOP_SCAL_NUM_GPCS),
        off_h(PTOP_SCAL_TPC_GPC),
        ptop_fmt(rep.ptop_gpc_raw, rep.ptop_gpc, "GPC"),
        ptop_fmt(rep.ptop_tpc_raw, rep.ptop_tpc, "TPC/GPC")
    );

    if let Some(geom) = &rep.geometry {
        println!(
            "  DIE topology: {} = {} ({} GPC slots; source={})",
            geom.label,
            layout_desc(&geom.widths),
            geom.full_gpcs,
            geom.source
        );
    } else {
        println!(
            "  DIE topology: unknown (PMC_BOOT_0={} die=0x{:03x}); GR unit scan skipped (conservative)",
            hx32(rep.boot0),
            rep.die_id
        );
    }

    match (rep.status_gpc_addr, rep.status_gpc_readable) {
        (Some(addr), true) => {
            if let (Some(active), Some(dis), Some(amask), Some(geom)) = (
                rep.expected_active_gpc,
                rep.status_disabled_mask,
                rep.status_active_mask,
                rep.geometry.as_ref(),
            ) {
                let mut extra = String::new();
                if let Some(bits) = rep.status_ignored_bits {
                    extra.push_str(&format!(
                        "; bits outside {} die slots=0x{bits:x} ignored",
                        geom.full_gpcs
                    ));
                }
                println!(
                    "  STATUS_OPT_GPC {} = {} disabled_mask=0x{dis:x} active_mask=0x{amask:x} active_gpc={active}/{} (full-die slots{extra})",
                    off_h(addr),
                    hx32(rep.status_gpc_raw),
                    geom.full_gpcs
                );
            } else {
                println!(
                    "  STATUS_OPT_GPC {} = {} (die geometry unknown; active GPC count not computed)",
                    off_h(addr),
                    hx32(rep.status_gpc_raw)
                );
            }
        }
        (Some(addr), false) => {
            let tag = topo_unreadable_label(rep.status_gpc_raw).unwrap_or("UNREADABLE");
            println!(
                "  STATUS_OPT_GPC {} = {} [{}] (active GPC count unavailable)",
                off_h(addr),
                hx32(rep.status_gpc_raw),
                red(tag)
            );
        }
        (None, _) => println!(
            "  STATUS_OPT_GPC: address not mapped for family {} (active GPC count unavailable)",
            rep.family.label()
        ),
    }

    if let (Some(da), Some(fa)) = (rep.opt_gpc_disable_addr, rep.opt_gpc_defective_addr) {
        println!(
            "  GPC fuse masks: OPT_GPC_DISABLE {} = {}   OPT_GPC_DEFECTIVE {} = {}",
            off_h(da),
            topo_word_fmt(rep.opt_gpc_disable_raw),
            off_h(fa),
            topo_word_fmt(rep.opt_gpc_defective_raw)
        );
    }

    println!("  PRI ringmaster (0x0012xxxx; field decode from nvgpu PRI ringmaster hwref; badf bucketed):");
    let fmt_ring = |name: &str, off: u32, raw: u32, decoded: &str| -> String {
        match topo_unreadable_label(raw) {
            Some(tag) => format!("{name} {} = {} [{}]", off_h(off), hx32(raw), red(tag)),
            None => format!("{name} {} = {} {decoded}", off_h(off), hx32(raw)),
        }
    };

    let gpc_dec = format!("count={}", rep.ring.enum_gpc & 0x1f);
    let fbp_dec = format!("count={}", rep.ring.enum_fbp & 0x1f);
    let ltc_dec = format!("count={} (L2)", rep.ring.enum_ltc & 0x1f);
    let sys_dec = format!(
        "count={} c_count={}",
        rep.ring.enum_sys & 0x1f,
        (rep.ring.enum_sys >> 20) & 0x1f
    );
    println!(
        "    {}    {}",
        fmt_ring("RING_ENUM_GPC", RING_ENUM_GPC, rep.ring.enum_gpc, &gpc_dec),
        fmt_ring("RING_ENUM_FBP", RING_ENUM_FBP, rep.ring.enum_fbp, &fbp_dec)
    );
    println!(
        "    {}    {}",
        fmt_ring("RING_ENUM_LTC", RING_ENUM_LTC, rep.ring.enum_ltc, &ltc_dec),
        fmt_ring("RING_ENUM_SYS", RING_ENUM_SYS, rep.ring.enum_sys, &sys_dec)
    );

    let gctl = rep.ring.global_ctl;
    let gctl_other = if gctl & !1 != 0 {
        format!(" other=0x{:08x} raw", gctl & !1)
    } else {
        String::new()
    };
    let gctl_dec = format!(
        "ring_reset={} ({}){gctl_other}",
        gctl & 1,
        if gctl & 1 != 0 { "ASSERTED" } else { "DEASSERTED" }
    );
    println!(
        "    {}",
        fmt_ring("RING_GLOBAL_CTL", RING_GLOBAL_CTL, gctl, &gctl_dec)
    );

    let cmd_v = rep.ring.command;
    let cmd = cmd_v & 0x3f;
    let bc_grp = (cmd_v >> 6) & 0xf;
    let cmd_other = if cmd_v & !0x3ff != 0 {
        format!(" other=0x{:08x} raw", cmd_v & !0x3ff)
    } else {
        String::new()
    };
    let cmd_dec = format!(
        "cmd={cmd} ({}) bc_grp={bc_grp} ({}){cmd_other}",
        ring_cmd_name(cmd),
        ring_bc_grp_name(bc_grp)
    );
    println!(
        "    {}",
        fmt_ring("RING_COMMAND", RING_COMMAND, cmd_v, &cmd_dec)
    );

    let sr = rep.ring.start_results;
    let sr_other = if sr & !1 != 0 {
        format!(" other=0x{:08x} raw", sr & !1)
    } else {
        String::new()
    };
    let sr_dec = format!(
        "connectivity={} ({}){sr_other}",
        sr & 1,
        if sr & 1 != 0 { "PASS" } else { "FAIL" }
    );
    println!(
        "    {}",
        fmt_ring("RING_START_RESULTS", RING_START_RESULTS, sr, &sr_dec)
    );

    println!(
        "    {}",
        fmt_ring(
            "RING_INTERRUPT_STATUS0",
            RING_INTERRUPT_STATUS0,
            rep.ring.intr0,
            &decode_ring_intr0(rep.ring.intr0)
        )
    );

    let intr1 = rep.ring.intr1;
    let intr1_dec = format!(
        "gbl_write_err_gpc=0x{intr1:08x} gpc_bits={}",
        ring_gpc_bits(intr1)
    );
    println!(
        "    {}",
        fmt_ring(
            "RING_INTERRUPT_STATUS1",
            RING_INTERRUPT_STATUS1,
            intr1,
            &intr1_dec
        )
    );

    for (name, off, raw) in [
        ("RING_PRIV_LEVEL_MASK", RING_PRIV_LEVEL_MASK, rep.ring.priv_level_mask),
        ("RING_RESET_PLM", RING_RESET_PLM, rep.ring.reset_plm),
    ] {
        match badf_bucket(raw) {
            Some(b) => println!(
                "    {name:<22} {} = {} [{}]",
                off_h(off),
                hx32(raw),
                red(b)
            ),
            None => println!(
                "    {name:<22} {} = {} {} ({})",
                off_h(off),
                hx32(raw),
                decode_ring_plm_fields(raw),
                decode_plm(raw)
            ),
        }
    }

    println!(
        "    {}",
        fmt_ring(
            "RING_DEBUG",
            RING_DEBUG,
            rep.ring.debug,
            &decode_ring_debug(rep.ring.debug)
        )
    );

    let map = &rep.ring.gpc_rs_map;
    let unreadable = map.iter().filter(|&&v| !topo_plain_readable(v)).count();
    let readable = GPC_RS_MAP_COUNT - unreadable;
    let nonzero = map
        .iter()
        .filter(|&&v| topo_plain_readable(v) && v != 0)
        .count();
    if nonzero == 0 && unreadable == 0 {
        println!(
            "    GPC_RS_MAP 0x001200c0..0x001200ec (12 entries): nonzero=0/12 (all zero)"
        );
    } else {
        let mut line = format!(
            "    GPC_RS_MAP 0x001200c0..0x001200ec (12 entries): nonzero={nonzero}/12 readable={readable}/12"
        );
        if unreadable > 0 {
            let mut buckets: Vec<(&'static str, usize)> = Vec::new();
            let mut indices: Vec<usize> = Vec::new();
            for (i, &v) in map.iter().enumerate() {
                if topo_plain_readable(v) {
                    continue;
                }
                indices.push(i);
                let tag = topo_unreadable_label(v).unwrap_or("UNREADABLE");
                if let Some(entry) = buckets.iter_mut().find(|(b, _)| *b == tag) {
                    entry.1 += 1;
                } else {
                    buckets.push((tag, 1));
                }
            }
            let bucket_text = buckets
                .iter()
                .map(|(tag, n)| format!("{} x{n}", red(tag)))
                .collect::<Vec<_>>()
                .join(", ");
            line.push_str(&format!(
                " unreadable={unreadable}/12 [{bucket_text}] idx={indices:?}"
            ));
        }
        println!("{line}");
        for (i, &v) in map.iter().enumerate() {
            if topo_plain_readable(v) && v != 0 {
                let addr = GPC_RS_MAP_BASE + 4 * i as u32;
                println!(
                    "      GPC_RS_MAP[{i}] {} = {} {}",
                    off_h(addr),
                    hx32(v),
                    decode_gpc_rs_map_entry(v)
                );
            }
        }
    }

    if rep.gr_units.is_empty() {
        let stride = gr_window_stride(fam);
        println!(
            "  GR_GPC_WINDOW 0x00502608/14/18+0x{stride:04x}*g: skipped (die GPC count unknown)"
        );
        println!(
            "  GR_UNIT_TPC 0x00502608+0x{stride:04x}*g: skipped (die GPC count unknown)"
        );
    } else {
        let gr_desc = if rep.gr_unit_stride == GR_GPC_UNIT_STRIDE {
            "dense active-GPC unit index per nvdriver"
        } else if fam == "hopper" {
            "physical-slot stride for Hopper GH100"
        } else if fam.starts_with("blackwell") {
            "dense active-GPC index, 0x10000 stride for Blackwell GB20x"
        } else {
            "physical-slot stride"
        };
        println!(
            "  GR_GPC_WINDOW 0x00502608+0x{:04x}*g ({gr_desc}; UNITS low5=TPC_COUNT bits[4:0], bits[20:16]=UNK_ZCULL_COUNT; +0x0c RED_SWITCH; +0x10 MYINDEX/GPCID; read-only):",
            rep.gr_unit_stride
        );
        for u in &rep.gr_units {
            let unit = if let (Some(t), Some(w4)) = (u.tpc_count, u.word4) {
                format!(
                    "UNITS {}={} tpc={} w4={}",
                    off_h(u.addr),
                    hx32(u.raw),
                    t,
                    w4
                )
            } else {
                let tag = topo_unreadable_label(u.raw).unwrap_or("UNREADABLE");
                format!(
                    "UNITS {}={} [{}]",
                    off_h(u.addr),
                    hx32(u.raw),
                    red(tag)
                )
            };
            let rs = if u.red_switch_readable {
                format!(
                    "RED_SWITCH {}={} {}",
                    off_h(u.red_switch_addr),
                    hx32(u.red_switch_raw),
                    decode_gpc_red_switch(u.red_switch_raw)
                )
            } else {
                let tag = topo_unreadable_label(u.red_switch_raw).unwrap_or("UNREADABLE");
                format!(
                    "RED_SWITCH {}={} [{}]",
                    off_h(u.red_switch_addr),
                    hx32(u.red_switch_raw),
                    red(tag)
                )
            };
            let idx = if u.myindex_readable {
                format!(
                    "MYINDEX/GPCID {}={}",
                    off_h(u.myindex_addr),
                    hx32(u.myindex_raw)
                )
            } else {
                let tag = topo_unreadable_label(u.myindex_raw).unwrap_or("UNREADABLE");
                format!(
                    "MYINDEX/GPCID {}={} [{}]",
                    off_h(u.myindex_addr),
                    hx32(u.myindex_raw),
                    red(tag)
                )
            };
            let label = if u.unit == u.gpc {
                format!("GPC{}", u.gpc)
            } else {
                format!("unit{}->GPC{}", u.unit, u.gpc)
            };
            println!("     {label}  {unit}  {rs}  {idx}");
        }
        let readable_count = rep.gr_units.iter().filter(|u| u.readable).count();
        let full_tpcs: u32 = rep
            .geometry
            .as_ref()
            .map_or(0, |g| g.widths.iter().map(|&w| w as u32).sum());
        let active_str = match (rep.status_active_tpcs, rep.status_active_tpcs_partial) {
            (Some(v), false) => format!("{v}/{full_tpcs}"),
            (Some(v), true) => format!("{v}/{full_tpcs} (partial)"),
            (None, _) => "n/a".to_string(),
        };
        let sum_str = match rep.gr_tpc_sum {
            Some(s) => format!("{s}"),
            None => format!("{} (partial)", rep.gr_tpc_sum_readable),
        };
        let cmp = rep.gr_tpc_comparison();
        println!(
            "  GR_UNIT_TPC sum={sum_str} (readable {readable_count}/{} GPCs)  STATUS_OPT_TPC_GPC active={active_str} ({cmp})",
            rep.gr_units.len()
        );
    }

    for w in &rep.warnings {
        println!("  TOPO WARN: {w}");
    }
    for n in &rep.notes {
        println!("  TOPO NOTE: {n}");
    }
    if rep.warnings.is_empty() {
        if rep.notes.is_empty() {
            println!("  TOPO CHECK: GR/PTOP/ring/status GPC counts and GR-unit/status TPC counts consistent");
        } else {
            println!("  TOPO CHECK: no explicit conflict among readable fields (see notes for skipped checks)");
        }
    }
}

/// Shared ReBAR aperture read-only line (same ECAM/BAR1 probe for Turing and
/// Ampere/Ada checklists).
fn print_rebar_check(drv: &dyn Phys, g: &Gpu) {
    let ok = |b: bool| if b { green("PASS") } else { red("FAIL") };
    let mut rebar_ok = false;
    let mut rebar_detail = String::from("no bdf / ECAM unavailable");
    if let Some(bdf) = g.bdf {
        if let Some(w) = ecam_page(drv, bdf) {
            let ctl = w.read32(0xbc0);
            let lo = w.read32(0x14);
            let hi = w.read32(0x18);
            let base = ((hi as u64) << 32) | (lo as u64 & 0xffff_fff0);
            let cap = rebar_bar1(&w);
            let ctl_idx = (ctl >> 8) & 0x1f;
            let (cap_cur, cap_top) = cap.map(|(c, t, _)| (u32::from(c), u32::from(t))).unwrap_or((0, 0));
            let live_idx = if ctl_idx > 0 { ctl_idx } else { cap_cur };
            let aperture_mib = if live_idx < 24 { 1u64 << live_idx } else { 0 };
            rebar_ok = base != 0 && aperture_mib >= 8192;
            rebar_detail = format!(
                "BAR1 base={base:#x} aperture={aperture_mib} MiB live_idx={live_idx} (0xbc0={ctl:#010x} cap_idx={cap_cur}/{cap_top})"
            );
        }
    }
    println!("  [{}] ReBAR: {rebar_detail}", ok(rebar_ok));
}

fn dump_debug(rd: &dyn Fn(u32) -> u32, fam: &str) {
    // PMC_BOOT_0 (BAR0 offset 0) gates the GA100-only read-only verdicts.
    let die_id = (rd(0) >> 20) & 0xfff;
    let mut ga100_probe: Vec<(&str, u32)> = Vec::new();
    println!("--- core/debug block ---");
    for (name, off) in CORE_ROWS {
        let v = rd(off);
        match badf_bucket(v) {
            Some(b) => println!("  {name:<22} {}= {} [{}]", off_h(off), hx32(v), red(b)),
            None => println!("  {name:<22} {}= {}", off_h(off), hx32(v)),
        }
    }
    println!(
        "CANARY_A/B (loader-written)  = {}/{} -> {}",
        hx32(rd(CANARY_A)),
        hx32(rd(CANARY_B)),
        canary_state(rd)
    );
    if fam == "pascal" {
        dump_pascal(rd);
        return;
    }
    // PSTRAPS decode (loader sample.rs fields, NvStrapsReBar-verified)
    let s0 = rd(0x0010_1000);
    let s1 = rd(0x0010_100C);
    const BAR1_SIZES: [&str; 11] = [
        "64MiB", "128MiB", "256MiB", "512MiB", "1GiB", "2GiB", "4GiB", "8GiB", "16GiB", "32GiB",
        "64GiB",
    ];
    let ltc_per_fbp = rd(0x0002_2450) & 0x1f; // PTOP: N = LTCs per FBP (#237)
    let bar1_idx = ((s0 >> 14) & 0x3) + ((s1 >> 20) & 0x7);
    let bar0_idx = (s1 >> 17) & 0x7;
    println!(
        "  PSTRAPS: BAR1 index {bar1_idx} = {}   BAR0 = {}MiB   BAR3 = {}xBAR0   override_en = {}   LTC/FBP(PTOP 0x22450) = {ltc_per_fbp}",
        BAR1_SIZES.get(bar1_idx as usize).copied().unwrap_or("reserved(>10)"),
        16 << bar0_idx,
        if s1 & 0x0080_0000 != 0 { 1 } else { 2 },
        s0 >> 31
    );
    if fam == "ampere" || fam == "ada" || fam == "hopper" || fam.starts_with("blackwell") {
        // PTOP topology counters (read-only). These gate die identity:
        // GA102 reads 7 GPC x 6 TPC, while GA100 and the smaller GA10x dies
        // differ, so a field map must never be applied without this line.
        let (gpc, tpc) = (rd(0x0002_2430), rd(0x0002_2434));
        let (fbp, fbpa) = (rd(0x0002_2438), rd(0x0002_243C));
        let topo_field = |v: u32| match badf_bucket(v) {
            Some(b) => format!("{} [{}]", hx32(v), red(b)),
            None => v.to_string(),
        };
        println!(
            "  PTOP topology (0x22430/34/38/3c) GPC={} TPC/GPC={} FBP={} FBPA={}",
            topo_field(gpc),
            topo_field(tpc),
            topo_field(fbp),
            topo_field(fbpa)
        );
        if let Some(line) = ptop_topology_summary(rd(0), fam, gpc, tpc) {
            println!("    topology: {line}");
        }
        // PDI_0/PDI_1: 64-bit per-card identity, only where the GA100-layout
        // fuse block actually answers. Nothing here keys off the value.
        let fctl = rd(0x0082_0000);
        if reg_readable(fctl) {
            let (lo, hi) = (rd(0x0082_0344), rd(0x0082_0348));
            println!(
                "  PDI (0x820344/48)      = {}/{} -> {:#018x}",
                hx32(lo),
                hx32(hi),
                ((hi as u64) << 32) | lo as u64
            );
        }
        // GA10x power-state fuse register: GA100 reads badf/absent, GA102
        // reads 0x10 (wall-power bench observation). Raw value only.
        let ps18 = rd(0x0011_802C);
        println!(
            "  FUSEPS18_CTRL          {}= {}",
            off_h(0x0011_802C),
            match badf_bucket(ps18) {
                Some(b) => format!("{} [{}]", hx32(ps18), red(b)),
                None => hx32(ps18),
            }
        );
    }
    println!("--- FEAT cluster (all mapped families, cross-visibility) ---");
    let blackwell = fam.starts_with("blackwell");
    for (label, regs) in [
        ("turing 0x4096xx", &FEAT_TURING[..]),
        ("0x823xxx amp/ada/gb", &FEAT_AMPADA[..]),
    ] {
        for (name, off) in regs {
            let v = rd(*off);
            let note = match *name {
                "PLM" => {
                    let d = decode_plm(v);
                    let d = if d == "OPEN" { green("OPEN") } else { d.to_string() };
                    format!(" ({d})")
                }
                "SS0" => format!(" [{}]", decode_ss(v, 8)),
                "SS1" => format!(" [{}]", decode_ss(v, 1)),
                "QUADRO" => match badf_bucket(v) {
                    Some(b) => format!(" [{}]", red(b)),
                    None => format!(" [{}]", decode_quadro_override(v)),
                },
                "READOUT_0" => match badf_bucket(v) {
                    Some(b) => format!(" [{}]", red(b)),
                    None => {
                        let state = if (v & 0x0000_033f) == 0x0000_0300 {
                            format!(" ({})", green("QUADRO"))
                        } else {
                            String::new()
                        };
                        format!(" [{}]{state}", decode_quadro_readout0(v))
                    }
                },
                "READOUT" | "READOUT_1" => match badf_bucket(v) {
                    Some(b) => format!(" [{}]", red(b)),
                    None if v == 0 => format!(" [{}]", green("full speed")),
                    None if blackwell => {
                        format!(" [fields {} - not rates]", decode_readout1(v))
                    }
                    None => String::new(),
                },
                _ => match badf_bucket(v) {
                    Some(b) => format!(" [{}]", red(b)),
                    None => String::new(),
                },
            };
            println!("  {label:<20} {name:<9} {}= {}{note}", off_h(*off), hx32(v));
        }
    }
    println!("--- ampere/ada FEAT tail (0x823830..0x823838 + PLM gates) ---");
    for (name, off) in AMPADA_FEAT_TAIL {
        let v = rd(off);
        let note = if let Some(b) = badf_bucket(v) {
            format!(" [{}]", red(b))
        } else {
            match name {
                "GFX_SPEED_SELECT" => format!(" [{}]", decode_gfx_speed_select(v)),
                "READOUT_3" => format!(" [{}]", decode_feat_readout3(v)),
                "MEMQUAL" => format!(" [{}]", decode_memqual(v)),
                n if n.ends_with("_PLM") => paint_plm(v),
                _ => String::new(),
            }
        };
        println!("  {name:<20} {}= {}{note}", off_h(off), hx32(v));
    }
    if blackwell {
        println!("--- blackwell fuse/aux block (read-only; selectors are fuse mirrors) ---");
        // GB206 TPC CTRL overrides (0x820838+4g, the writable pair sibling of
        // the 0x820c38 STATUS row below = GA100_SM_STAT; discussion #216
        // asks for exactly these three from a desktop 5060 Ti - read-only).
        print!("  TPC_CTRL (0x820838+4g, 12 GPCs):");
        for gpc in 0..12u32 {
            print!(" {}", cell_val(rd(TPC_CTRL_BASE + gpc * 4)));
        }
        println!();
        for (name, off) in BLACKWELL_ROWS {
            let v = rd(off);
            let note = badf_bucket(v).map(|b| format!(" [{}]", red(b))).unwrap_or_default();
            println!("  {name:<26} = {}{note}", hx32(v));
        }
        println!(
            "  READOUT_1 fields (imla0 fmla16 fmla32 ffma imla1 imla2 imla3 imla4 DP) = {}",
            decode_readout1(rd(0x0082_3818))
        );
        println!("  note: on Blackwell selector 3 measures ~HALF rate, not the Ada 1/8 - trust the raw word, not the Ada rate law");
        println!("  note: FUSE_EN_SW_OVERRIDE=0 gates CTRL_OPT floorsweep only; FUSE_FEAT_OVR_DIS=0 leaves the override path open; FUSE_SS_PLM is NOT the effective gate");
    }
    println!("--- family-specific lines (safe reads; badf on the wrong die is expected) ---");
    for (label, regs) in [
        ("ada 4-write", &ADA_ROWS[..]),
        ("ad1x 64g-bar1", &AD1X_ROWS[..]),
        ("ada fuse/tpc", &ADA_FUSE_ROWS[..]),
    ] {
        for (name, off) in regs {
            let v = rd(*off);
            let note = match *name {
                n if n.ends_with("PLM") => format!("{}", paint_plm(v)),
                _ => match badf_bucket(v) {
                    Some(b) => format!(" [{}]", red(b)),
                    None => String::new(),
                },
            };
            println!("  {label:<15} {name:<22} {}= {}{note}", off_h(*off), hx32(v));
        }
    }
    if fam == "ampere" || fam == "ada" || fam == "hopper" || fam.starts_with("blackwell") {
        // The per-GPC TPC matrix is printed once by the default one-shot
        // pipeline check (print_ampada_pipeline_check); printing it here as
        // well duplicated it right before gr_plan on 4060.
        dump_gr_plan(rd, fam);
    } else if fam == "turing" {
        dump_gr_plan(rd, fam);
    }
    println!("--- pcie/gen2 probe (field round 3 union: cmp50hx patch04 + cmpunlocker 0007 + bar1 + L2) ---");
    for (name, off) in PCIE_LINK_ROWS
        .iter()
        .chain(XP3G_ROWS.iter())
        .chain(OPT_FUSE_ROWS.iter())
    {
        let v = rd(*off);
        let note = match *name {
            n if n.ends_with("_PLM") || n.ends_with("PLM0") => format!("{}", paint_plm(v)),
            "PL_LINK_RATE" => match badf_bucket(v) {
                Some(b) => format!(" [{}]", red(b)),
                None => format!(" [{}]", decode_pl_link_rate(v)),
            },
            "XVE_OVR_LTSSM" => match badf_bucket(v) {
                Some(b) => format!(" [{}]", red(b)),
                None => format!(" [{}]", decode_xve_ovr_ltssm(v)),
            },
            _ => match badf_bucket(v) {
                Some(b) => format!(" [{}]", red(b)),
                None => String::new(),
            },
        };
        println!("  {name:<18} {}= {}{note}", off_h(*off), hx32(v));
    }
    let val3_hint = xp3g_val3_hint(rd(0x0008_E10C), rd(0x0008_E12C));
    if !val3_hint.is_empty() {
        println!("  note: {val3_hint}");
    }
    // GA100 PR#55 SM banks: 8 dwords per row, badf values colored red (no
    // per-cell bucket text - columns stay aligned). On consumer dies the
    // whole row is the per-die existence answer. #237 round 4: on Ada the
    // Round 6: full OVR region sweep - guard strip / live island / tail
    // strip, so the per-die island boundary maps itself. The island IS the
    // OVR layer of `STATUS = OPT | (RECONF & ~OVR)` (cmpunlocker PR#55/#58
    // wrote 0x820a40+4g to cancel RECONF cuts on GA100, +4 SM); the CTRL
    // 0x820838 pair ORs disables and is not the OVR role.
    println!(
        "  GA100_SM_OVR_RGN {}..{} (guard/island/tail; island 0x820a40+4g = RECONF-cancel OVR per cmpunlocker#55/#58)",
        off_h(GA100_SM_OVR_BASE),
        off_h(GA100_SM_OVR_BASE + (GA100_SM_OVR_REGION_WORDS - 1) * 4)
    );
    for chunk in (0..GA100_SM_OVR_REGION_WORDS).step_by(8) {
        let start = GA100_SM_OVR_BASE + chunk as u32 * 4;
        let zone = if start < GA100_SM_OVR_ISLAND {
            "guard"
        } else if start < GA100_SM_OVR_ISLAND + 32 * 4 {
            "island"
        } else {
            "tail"
        };
        print!("    [{zone}] {}", off_h(start));
        for i in chunk..(chunk + 8).min(GA100_SM_OVR_REGION_WORDS) {
            print!(" {}", cell_val(rd(GA100_SM_OVR_BASE + i as u32 * 4)));
        }
        println!();
    }
    println!("  GA100_SM_STAT {}", off_h(GA100_SM_STATUS_BASE));
    for gpc in 0..8u32 {
        print!(" {}", cell_val(rd(GA100_SM_STATUS_BASE + gpc * 4)));
    }
    println!();
    println!("--- ampere/ada FEAT sweep (M1 cluster) ---");
    print!("{: >8}", "");
    for off in AMPADA_SWEEP {
        print!(" {}{}", paint("96", "0x"), paint("93", &format!("{off:08x}")));
    }
    println!();
    print!("{: >8}", "value");
    for off in AMPADA_SWEEP {
        print!(" {}", hx32(rd(off)));
    }
    println!();
    if !blackwell {
        let q_ovr = rd(0x0082_3808);
        let q_ro0 = rd(0x0082_3814);
        if badf_bucket(q_ro0).is_none() {
            let state = if (q_ro0 & 0x0000_033f) == 0x0000_0300 {
                format!(" ({})", green("QUADRO"))
            } else {
                String::new()
            };
            println!(
                "  QUADRO 0x00823808={} [{}]  READOUT_0 0x00823814={} [{}]{state}",
                hx32(q_ovr),
                decode_quadro_override(q_ovr),
                hx32(q_ro0),
                decode_quadro_readout0(q_ro0),
            );
        }
    }
    if fam == "turing" {
        let q_ovr = rd(0x0040_9654);
        let q_ro0 = rd(0x0040_9660);
        if badf_bucket(q_ro0).is_none() {
            let state = if (q_ro0 & 0x0000_033f) == 0x0000_0300 {
                format!(" ({})", green("QUADRO"))
            } else {
                String::new()
            };
            println!(
                "  QUADRO 0x00409654={} [{}]  READOUT_0 0x00409660={} [{}]{state}",
                hx32(q_ovr),
                decode_quadro_override(q_ovr),
                hx32(q_ro0),
                decode_quadro_readout0(q_ro0),
            );
        }
    }
    println!("--- PLM survey (cmp170hx 26-register union) ---");
    // Two-column layout: same multi-column rule as the arrays - no bucket
    // text per cell; badf values marked red (ANSI on) / plain (no marker
    // needed, the badf value itself is), all-ones green (OPEN), so the
    // columns stay aligned either way.
    for (i, off) in PLM_SURVEY.iter().enumerate() {
        let v = rd(*off);
        let off_s = off_h(*off);
        print!("  {off_s}={}", cell_val(v));
        if i % 2 == 1 {
            println!();
        }
    }
    if PLM_SURVEY.len() % 2 == 1 {
        println!();
    }
    for (name, off) in PRIV_ROWS {
        let v = rd(off);
        let note = badf_bucket(v).map(|b| format!(" [{}]", red(b))).unwrap_or_default();
        println!("  {name:<22} {}= {}{note}", off_h(off), hx32(v));
    }
    println!("--- ga100 vfi dictionary (kate-land/ga100vfi; read-only, cross-die probe) ---");
    for (label, regs) in [
        ("fusectl", &GA100_FUSECTL_ROWS[..]),
        ("sec-alias", &GA100_SEC_ALIAS_ROWS[..]),
        ("speed-sel", &GA100_SPEED_SEL_ROWS[..]),
        ("status-opt", &GA100_STATUS_OPT_ROWS[..]),
        ("opt-dis", &GA100_OPT_DIS_ROWS[..]),
        ("devid", &GA100_DEVID_ROWS[..]),
        ("tpc-def", &GA100_TPC_DEF_ROWS[..]),
        ("cp-shadow", &GA100_CP_ROWS[..]),
    ] {
        for (name, off) in regs {
            let v = rd(*off);
            if die_id == 0x170 && (label == "fusectl" || label == "sec-alias") {
                ga100_probe.push((*name, v));
            }
            let note = if name.ends_with("PLM") {
                format!("{}", paint_plm(v))
            } else {
                match badf_bucket(v) {
                    Some(b) => format!(" [{}]", red(b)),
                    None => String::new(),
                }
            };
            // #237 round 4 stale-GA100-label fixes, corrected round 6: bank A
            // is NOT the GPC0 disable mask - 4090/4080 read identical
            // 1,0,1,0 despite different GPC0 masks (0x3f vs 0x01), a proven
            // coincidence - it is die-constant data of unknown role. The GPC7
            // defective/CP pair at 0x820B80/88 is the GA100 layout; Ada's
            // relocated GPC7..11 words are in the 12-slot tables.
            let ada_note = if fam == "ada" {
                if (0x0082_03A0..=0x0082_03B8).contains(off) {
                    " [Ada bank A: die-constant, NOT GPC0 disable]"
                } else if *name == "TPC_GPC7_DEFECTIVE" || *name == "TPC_GPC7_DISABLE_CP" {
                    " [GA100-only]"
                } else {
                    ""
                }
            } else {
                ""
            };
            println!("  {label:<10} {name:<26} {}= {}{note}{ada_note}", off_h(*off), hx32(v));
        }
    }
    if fam == "ampere" && die_id == 0x170 {
        goldilocks_verdict(&ga100_probe);
    } else if fam == "ampere" {
        // GA10x (0xb7xx BOOT_0 die ids): the GA100 conjunction is the wrong
        // table here (different alias set, CRC nibble, PLM expectations).
        goldilocks_verdict_ga10x(rd);
    }
    // STATUS_OPT arrays, 8 dwords per line, badf-bucketed inline (GA100_SM
    // bank idiom). The whole block is the per-die existence answer.
    for (label, base, count) in [
        ("PES_GPC", GA100_PES_STATUS_BASE, 12u32),
        ("LTC_FBP", GA100_LTC_FBP_STATUS_BASE, 16u32),
        ("TPC_GPC", GA100_TPC_STATUS_BASE, 32u32),
        ("TPC_DIS", GA100_TPC_DISABLE_BASE, 12u32),
        // #237: 0x820788+4g is the RECONF fuse layer of
        // STATUS = OPT | (RECONF & ~OVR), live on Ada GPC0/1 (0x820788/
        // 0x82078c); tail slots beyond the die domain hold other data.
        // 0x822800+4g below is the separate Ada RPR RECONFIG RAM.
        ("TPC_RECFG_G100", GA100_TPC_RECONFIG_BASE, 12u32),
        ("TPC_RECFG_ADA", AD10X_TPC_RECONFIG_BASE, 12u32),
        // #237: per-GPC ROP mask - a different face from the per-FBP group
        // mask (0x820d70+4f, ROP_L2_FBP above).
        ("ROP_GPC_ADA", AD10X_ROP_PER_GPC_BASE, 12u32),
    ] {
        for chunk in (0..count).step_by(8) {
            print!("  {label:<14} {}", off_h(base + chunk * 4));
            for i in chunk..(chunk + 8).min(count) {
                print!(" {}", cell_val(rd(base + i * 4)));
            }
            println!();
        }
    }
    if fam == "ada" {
        // ad102-fuse-map (issue #328 + high-GPC map): GPC10/11's raw
        // OPT_TPC_GPCn_DISABLE moved to 0x820BA0/0x820BA4 because 0x820788/
        // 0x82078C are GPC0/1 _RECONFIG on AD10x; GPC8/9 stay at
        // 0x820780/84 (0x3F on a whole-cut GPC, 0 when the cut is RECONFIG
        // only). The contiguous 0x820760+4g TPC_DIS row above therefore reads
        // the GPC0/1 RECONF words at the GPC10/11 slots. GPC6..11 RECONF
        // also moved off the contiguous 0x820788 array.
        print!("  TPC_DIS_ADA    {}", off_h(0x0082_0BA0));
        for i in 0..2u32 {
            print!(" {}", cell_val(rd(0x0082_0BA0 + i * 4)));
        }
        println!("  (GPC10/11 raw disable, relocated)");
        print!("  TPC_RECFG_MAP");
        for g in 0..6usize {
            print!(" {}", cell_val(rd(ADA_TPC_RECONFIG[g])));
        }
        println!("  (GPC0..5 @0x820788+4g)");
        print!("  TPC_RECFG_MAP");
        for g in 6..12usize {
            print!(" {}", cell_val(rd(ADA_TPC_RECONFIG[g])));
        }
        println!("  (GPC6..11 @0x820B94,0x821218,0x82121C,0x821238,0x82123C,0x82125C)");
    }
    if fam == "ampere" {
        // Fuse-domain capability summary (read-only). STATUS bit SET = TPC
        // fused OFF (v0.8.5), SM = 2 x enabled TPC on Ampere. This is what
        // the fuses allow, NOT an SS-unlock effect: the segmentation lock
        // never adds SMs, so the delta is informational only.
        let (gpc, tpc) = (rd(0x0002_2430), rd(0x0002_2434));
        let sane = gpc >= 1 && gpc <= 16 && tpc >= 1 && tpc <= 32;
        if sane {
            let mask = if tpc == 32 { u32::MAX } else { (1u32 << tpc) - 1 };
            let mut off = 0u32;
            let mut readable = true;
            for g in 0..gpc {
                let m = rd(GA100_TPC_STATUS_BASE + g * 4);
                if !reg_readable(m) {
                    readable = false;
                    break;
                }
                off += (m & mask).count_ones();
            }
            if readable {
                let total_tpc = gpc * tpc;
                let enabled_tpc = total_tpc.saturating_sub(off);
                println!(
                    "  CAPABILITY (fuse-domain): SM enabled={} die-full={} delta={} [{} TPC on, {} off; STATUS bit set = TPC fused off; SS unlock does not add SMs]",
                    enabled_tpc * 2,
                    total_tpc * 2,
                    (total_tpc - enabled_tpc) * 2,
                    enabled_tpc,
                    off
                );
            }
        }
    }
    println!("  --- i237 disassembly round (595.44.15-sourced; read-only) ---");
    {
        // ClockManager +0x2f0 VF/Speedo trims: 10-bit words = signed 6-bit
        // temperature trim + 4-bit voltage trim (issue #147 UV relevance).
        println!("  CLK_TRIMS (10-bit words: bits[5:0] signed-6 temp, bits[9:6] signed-4 volt)");
        for t in CLK_VF_SPEEDO_TRIMS {
            let v = rd(t);
            // badf words must not enter the signed decode - 0xbadf5040's low
            // bits would masquerade as a plausible (0,+1) trim (TU106 round).
            match badf_bucket(v) {
                Some(b) => println!("    {} = {} [{}]", off_h(t), cell_val(v), red(b)),
                None => {
                    let (t6, v4) = trim_decode(v);
                    println!("    {} = {} temp={t6:+} volt={v4:+}", off_h(t), hx32(v));
                }
            }
        }
        // VBIOS app08 override-pair regions: 0x6ae4 writes (Data, Control|=1)
        // pairs here at PL2. Word pairs, 4 per line, non-zero ones only.
        for (base, pairs) in VBIOS_OVR_PAIR_REGIONS {
            let mut printed = 0;
            for chunk in 0..pairs {
                let off = base + chunk * 8;
                let (d, c) = (rd(off), rd(off + 4));
                if d == 0 && c == 0 {
                    continue;
                }
                if printed % 4 == 0 {
                    if printed > 0 {
                        println!();
                    }
                    // row header = this line's first pair address (the pairs
                    // step +8 through the region; the region base repeated on
                    // every line read as a re-read of the same address)
                    print!("  OVR_PAIRS  {}", off_h(off));
                }
                print!(" d={} c={}", cell_val(d), cell_val(c));
                printed += 1;
            }
            if printed > 0 {
                println!();
            }
        }
        // #237 round 4: the per-FBP L2 arrays on Ada + the packing identity.
        // cand 0x821200+4f = OPT_ROP_L2_DISABLE_FBP (stage-1 fuse), sw
        // 0x822080+4f = CTRL_OPT_ROP_L2_FBP (RPR 37-42, OBJFUSE +0x228), eff
        // 0x822900+4f = STATUS_OPT_ROP_L2_FBP (OBJFUSE +0x270); the 4090
        // capture predicts 0x81/0x42/0x24/0x18/0x81/0x42 for cand+eff.
        // GB20x caveat (2026-12-03): GB203M and GB205 read the same
        // cand 0x1/0/0/0x3 while their eff maps differ (0x12x4 vs 0x00x3),
        // so on Blackwell the word is NOT the L2 disable map - keep it raw
        // and let eff/pred carry the identity.
        // Round-12 pred (JeusChrit, MemorySystem +0x940): a single active-LTC
        // index K walks the FBPs and advances only on ENABLED bits of
        // LTC_FBP[fbp] (0x820d70+4f); a disabled slot contributes nibble 0xf
        // and consumes no LTC - the 4050L half-FBP capture predicts 0xf0
        // where the old fixed-index form printed !=pack(0xf0).
        let mut ltc_fbp = [0u32; 6];
        for (f, w) in ltc_fbp.iter_mut().enumerate() {
            *w = rd(GA100_LTC_FBP_STATUS_BASE + f as u32 * 4);
        }
        let preds = l2_pred_fbps(&ltc_fbp, &|k| {
            let v = rd(LTS_LTC0_SLICE + k * LTS_LTC_STRIDE);
            if badf_bucket(v).is_none() { Some(lts_disable_nibble(v)) } else { None }
        });
        let cand_note = if fam.starts_with("blackwell") {
            "cand 0x821200+4f (not the L2 disable map on GB20x; eff is authoritative)"
        } else {
            "cand 0x821200+4f"
        };
        println!("  L2_FBP (fbp=0..5; {cand_note} / sw 0x822080+4f / eff 0x822900+4f; pred = active-LTC walk over LTC_FBP enable bits, disabled slot nibble 0xf)");
        for f in 0..6u32 {
            let (c, s, e) = (
                rd(AD10X_L2_CAND_FBP + f * 4),
                rd(AD10X_L2_SW_FBP + f * 4),
                rd(AD10X_L2_EFF_FBP + f * 4),
            );
            let (pred_s, marks) = match preds[f as usize] {
                Some(p) => {
                    let mut m = String::new();
                    for (nm, w) in [("cand", c), ("eff", e)] {
                        if badf_bucket(w).is_none() {
                            let tag = if w == p { "pack".to_string() } else { format!("!=pack({p:#04x})") };
                            m.push_str(&format!(" {nm}={tag}"));
                        }
                    }
                    (format!("{p:#04x}"), m)
                }
                None => ("n/a".to_string(), String::new()),
            };
            println!(
                "    FBP[{f}] {} cand={} sw={} eff={} pred={pred_s}{marks}",
                off_h(AD10X_L2_CAND_FBP + f * 4),
                cell_val(c),
                cell_val(s),
                cell_val(e)
            );
        }
        // Round 12 (4050L capture): slice mask array immediately after the
        // 0x821200 DISABLE_FBP words - 4050L FBP0 reads 0x20 (bit 5 = slice 1
        // inside the half-FBP dead-LTC nibble bits[7:4]=0xf0); L2-clean parts
        // (4090/4080/4070S/4060L) read all-zero.
        // 2026-12-07 calibration (ad102-fuse-map, issue #328): 0x821220 is
        // the chip-probe DISABLE copy, not the defect bank - the Gigabyte
        // 2689 whose FBP3 was probe-disabled reads 0xFF here while the DEF
        // bank at 0x821240 stays zero. The earlier "DEF" label was a
        // GA100-era carry-over; both banks are printed now, DEF as a
        // candidate (populated cases so far: a 4090 FBP5 slice and a 2689
        // GPC11 cut, both defect-driven).
        print!("  L2_CP_FBP 0x821220+4f (per-FBP slice chip-probe disable copy):");
        for f in 0..8u32 {
            print!(" {}", cell_val(rd(0x0082_1220 + f * 4)));
        }
        println!();
        print!("  L2_DEF_FBP 0x821240+4f (per-FBP slice-defect bank, candidate):");
        for f in 0..8u32 {
            print!(" {}", cell_val(rd(0x0082_1240 + f * 4)));
        }
        println!();
        // #237 round 6: OBJFUSE +0x248 companion words (0x557bd4 dispatch on
        // fbp) - swept so cut-L2 captures classify them (all 0 on the AD103
        // reference; nonzero on the 4090/3060 would make them the DEF-array
        // candidate that round 4 failed to find at the DEF window).
        println!("  OBJFUSE_248 (0x557bd4 paths: 0x821224; fbp<2 0x8220c0/c4; fbp>=2 0x822100+4f)");
        for (name, off) in OBJFUSE_248_ROWS {
            println!("    {name:<14} {}= {}", off_h(off), cell_val(rd(off)));
        }
        // Round-5 solve: FBPA_TRIM - the nonzero core 0x8211e8..0x8211fc is
        // per-FBPA mem/PHY trim fuses (app08 consumer copy merges into
        // NV_PFB_FBPA_n + 0x3d50), NOT the DEFective array - that stays
        // hunted at OBJFUSE +0x248. Trim words are per-card data; compare
        // same-die captures only.
        println!("  FBPA_TRIM (0x8211c0..0x821240; per-FBPA mem/PHY trim fuses, ex-L2_DEF_SCAN; DEF hunt stays at OBJFUSE +0x248)");
        for chunk in (0..AD10X_FBPA_TRIM_WORDS).step_by(8) {
            print!("    {}", off_h(AD10X_FBPA_TRIM_BASE + chunk * 4));
            for i in chunk..(chunk + 8).min(AD10X_FBPA_TRIM_WORDS) {
                print!(" {}", cell_val(rd(AD10X_FBPA_TRIM_BASE + i * 4)));
            }
            println!();
        }
        // #237 round 4 sweep: the app08 0x6ae4 SOURCE tables (what it would
        // write if the four gates pass) - do they carry the 4090 slice
        // pattern [0x0444/0x2044/0x0844/0x1044] or the AD103 values
        // [0x0044/0x0840/0x0080]?
        for (name, base, words) in [
            ("APP08_SRC_A", APP08_SRC_A_BASE, APP08_SRC_A_WORDS),
            ("APP08_SRC_B", APP08_SRC_B_BASE, APP08_SRC_B_WORDS),
        ] {
            println!("  {name} ({}..{}, {} words)", off_h(base), off_h(base + (words - 1) * 4), words);
            for chunk in (0..words).step_by(8) {
                print!("    {}", off_h(base + chunk * 4));
                for i in chunk..(chunk + 8).min(words) {
                    print!(" {}", cell_val(rd(base + i * 4)));
                }
                println!();
            }
        }
        // PLM write-enable bits (disassembly-proven semantics): FUSECTRL_PLM
        // bit4 = PL0 write enable (checked by the TU102/TU116 OBJBSP writer),
        // 0x823b24/28 bit6 = PL2 (checked by VBIOS app08 before its 64 pairs).
        let pl0we = rd(PLM_PL0_WE);
        println!(
            "  PLM_PL0_WE {} = {} bit4={} (FUSECTRL_PLM bit4; 1=host-level writes enabled)",
            off_h(PLM_PL0_WE),
            hx32(pl0we),
            (pl0we >> 4) & 1
        );
        // #237 round 4: the complete app08 0x6ae4 write gate. Helper 0x944c
        // tests two OBJFUSE query words: pass iff (q1&1)!=0 || (q5&1)==0
        // (retail q1=0, q5=1 -> BLOCK unless overridden); plus both PL2
        // write-enable bits. DMEM8[0x646]/[0x64d] are ROM-internal.
        let q1 = rd(APP08_GATE_Q1);
        let q5 = rd(APP08_GATE_Q5);
        println!(
            "  APP08_GATE_Q1 {} = {} bit0={} (OBJFUSE query 0xff000001; retail 0)",
            off_h(APP08_GATE_Q1),
            hx32(q1),
            q1 & 1
        );
        println!(
            "  APP08_GATE_Q5 {} = {} bit0={} (OBJFUSE query 0xff000005; retail 1)",
            off_h(APP08_GATE_Q5),
            hx32(q5),
            q5 & 1
        );
        // bit6 read from a badf word is the POISON's bit, not the register's
        // (0xbadf5040 bit6 = 1 - caught on the 2026-11-20 stock TU106 dump):
        // degrade to "?" and never let a poison bit decide the gate.
        let pl2_bits = PLM_PL2_WE.map(|p| {
            let v = rd(p);
            if badf_bucket(v).is_none() { Some((v >> 6) & 1) } else { None }
        });
        let (helper, gate) = if badf_bucket(q1).is_some() || badf_bucket(q5).is_some() {
            ("?", "?")
        } else {
            let h = (q1 & 1) != 0 || (q5 & 1) == 0;
            if !h {
                ("BLOCK", "CLOSED")
            } else if pl2_bits == [Some(1), Some(1)] {
                ("PASS", "OPEN")
            } else if pl2_bits.iter().any(|b| b.is_none()) {
                ("PASS", "?")
            } else {
                ("PASS", "CLOSED")
            }
        };
        println!("  APP08_HELPER_944C = {helper} ((q1&1)!=0 || (q5&1)==0)");
        for (p, b) in PLM_PL2_WE.iter().zip(pl2_bits.iter()) {
            let v = rd(*p);
            let b6 = b.map(|x| x.to_string()).unwrap_or_else(|| "?".into());
            println!("  PLM_PL2_WE {} = {} bit6={} (VBIOS app08 gate)", off_h(*p), hx32(v), b6);
        }
        println!(
            "  APP08_WRITE_GATE = {gate} (PL2 pair bit6=1/1 + helper 0x944c; DMEM8[0x646]/[0x64d] are ROM-internal)"
        );
    }
    println!("  --- ga100-ff-tools cross round (kprinssu map; read-only) ---");
    {
        // IFF_RECORD (0x820050): writable current FF execution range.
        // GA100 uses 9-bit fields (START [8:0], inclusive LAST [24:16],
        // domain 222..511); consumer dies widen them. Our captures decode
        // LAST=575 (GA106/GA102), 831 (AD107) and 1113 (GB202/GB203M/GB205:
        // 0x04590434/0x0459043b) - the row space is per-die configured
        // (reading-notes 6l). The decode masks 12 bits on both halves.
        let iff = rd(0x0082_0050);
        match badf_bucket(iff) {
            Some(b) => println!(
                "  IFF_RECORD {} = {} [{}] (row-range decode needs a plain word; TU106 PL0-blocks it)",
                off_h(0x0082_0050),
                hx32(iff),
                red(b)
            ),
            None => {
                let (start, last) = iff_decode(iff);
                let fa = rd(0x0082_0004);
                let agree = if badf_bucket(fa).is_none() && fa == last {
                    " ; == FUSE_ADDR"
                } else {
                    ""
                };
                println!(
                    "  IFF_RECORD {} = {} rows={}..{} ({} rows; GA100 domain 222..511 - consumer dies extend{agree})",
                    off_h(0x0082_0050),
                    hx32(iff),
                    start,
                    last,
                    last + 1
                );
            }
        }
        // PCIE_MAGIC_D (0x820520) dual-bit display: bit21 = the word VBIOS
        // app08 0x73a4 writes when DEBUG_FEAT_SW_OVR_EN&1 (#237), bit25 =
        // the Gen4 restriction bit (ga100-ff-tools: chain2 blk47 bit3; A100
        // vBIOS checks the whole word, 0x14680000 reported live).
        let magic = rd(0x0082_0520);
        match badf_bucket(magic) {
            Some(b) => println!(
                "  MAGIC_D_BITS {} = {} [{}] (bit decode needs a plain word)",
                off_h(0x0082_0520),
                hx32(magic),
                red(b)
            ),
            None => println!(
                "  MAGIC_D_BITS {} = {} bit21(app08 target)={} bit25(gen4 restriction)={}",
                off_h(0x0082_0520),
                hx32(magic),
                (magic >> 21) & 1,
                (magic >> 25) & 1
            ),
        }
    }
    if fam.starts_with("blackwell") {
        // GB20x HAL 67-71 PES/OFA relocation: 0x820dbc is GA100/Ampere/Ada.
        println!("  GB20X_PES   (HAL 67-71 relocated face)");
        print!("   PES_STATUS ");
        for gpc in 0..12u32 {
            print!(" {}", cell_val(rd(GB20X_PES_STATUS_BASE + gpc * 4)));
        }
        println!();
        let ofa = rd(GB20X_OFA_DISABLE);
        let b = badf_bucket(ofa).map(|b| format!(" [{}]", red(b))).unwrap_or_default();
        println!("   OFA_DISABLE {}{b}", hx32(ofa));
        // #237: per-FBP sub-unit/LTC disable on HAL 67-71 (MemorySystem +0x940
        // 0x4ac6ec; absent FBP4..5 on 4-FBP parts read the 0xff,0xff pair).
        print!("   FBP_LTC    ");
        for fbp in 0..8u32 {
            print!(" {}", cell_val(rd(0x0082_2900 + fbp * 4)));
        }
        println!();
    }
    // #237 round 3: per-LTC LTS (L2 slice) masks - flat BAR0, every family.
    println!("  LTS_L2SLICE (per-LTC 4-bit slice mask = (~val>>10)&0xf; flat 0x14002c + 0x2000*K)");
    for k in 0..LTS_LTC_SLOTS {
        let a = LTS_LTC0_SLICE + k * LTS_LTC_STRIDE;
        let v = rd(a);
        match badf_bucket(v) {
            Some(b) => println!("    LTC[{k:>2}] {} = {} [{b}]", off_h(a), hx32(v)),
            None => {
                let active = (!(v >> 10)) & 0xf;
                println!(
                    "    LTC[{k:>2}] {} = {} slices={:04b} ({}/4)",
                    off_h(a),
                    hx32(v),
                    active,
                    active.count_ones()
                );
            }
        }
    }
    {
        let v = rd(LTS_BROADCAST);
        match badf_bucket(v) {
            Some(b) => println!("    BCAST     {} = {} [{b}]", off_h(LTS_BROADCAST), hx32(v)),
            None => {
                let active = (!(v >> 10)) & 0xf;
                println!(
                    "    BCAST     {} = {} slices={:04b} ({}/4)",
                    off_h(LTS_BROADCAST),
                    hx32(v),
                    active,
                    active.count_ones()
                );
            }
        }
    }
    // #237 round 4: the other two LTC broadcast words - app08 65b1..6647
    // copies 0x12006c low 5 bits (active LTC count) into both; GSP
    // MemorySystem +0x740/+0x638 also read/write bits[4:0] of 0x17e27c.
    for (name, off) in [
        ("LTCNT_LO", LTS_BCAST_LOW),
        ("LTCNT_HI", LTS_BCAST_HIGH),
        ("LTCNT_SRC", RING_LTC_COUNT),
    ] {
        let v = rd(off);
        match badf_bucket(v) {
            Some(b) => println!("    {name:<9} {} = {} [{b}]", off_h(off), hx32(v)),
            None => println!("    {name:<9} {} = {} ltcnt={}", off_h(off), hx32(v), v & 0x1f),
        }
    }
    println!("  note: ga100 offsets, NV_FUSE_OPT_ prefix dropped; badf5040 = word exists behind a PLM,");
    println!("  plain value = read it with GA100 semantics, ffffffff/badf1100 = not decoded here (AD10x fuse-PLM relocation precedent)");
    if fam == "turing" {
        // Mirror-round verdict: on TU106 the GA100-layout option VALUES live at
        // -0x7FF000 (the #187/TU104 bank), while 0x820xxx decodes a surface whose
        // control/PLM words agree but option words read zero or badf. Print the
        // whole dictionary once more at the shifted base - that is where the
        // real bits are on this family. GR topology 0x409604 rides along as the
        // independent cross-check anchor (TU104 KO: 5 active GPCs read 0x06030005).
        println!("--- turing fuse bank (ga100 dictionary at -0x7FF000; #13 / cold-values TU104) ---");
        // The shift is defined only inside the 0x82xxxx option bank. Rows
        // outside it - the two PRI-ring words at 0x1200xx - must NOT be
        // shifted: 0x120060 - 0x7FF000 underflows u32, a release build wraps
        // silently (no overflow checks), and the volatile load lands ~4 GiB
        // past the 16 MiB mapping into unassigned PCI space - which froze
        // the Z170 bench on 2026-11-11. They are already printed flat in
        // the dictionary section above.
        let t = |off: u32| rd(off - 0x7FF_000);
        for (label, regs) in [
            ("fusectl", &GA100_FUSECTL_ROWS[..]),
            ("sec-alias", &GA100_SEC_ALIAS_ROWS[..]),
            ("speed-sel", &GA100_SPEED_SEL_ROWS[..]),
            ("status-opt", &GA100_STATUS_OPT_ROWS[..]),
            ("opt-dis", &GA100_OPT_DIS_ROWS[..]),
            ("devid", &GA100_DEVID_ROWS[..]),
            ("tpc-def", &GA100_TPC_DEF_ROWS[..]),
            ("cp-shadow", &GA100_CP_ROWS[..]),
        ] {
            for (name, off) in regs {
                if *off < 0x800_000 {
                    continue; // not an option-bank row (the two RING words)
                }
                let v = t(*off);
                let note = if name.ends_with("PLM") {
                    format!("{}", paint_plm(v))
                } else {
                    match badf_bucket(v) {
                        Some(b) => format!(" [{}]", red(b)),
                        None => String::new(),
                    }
                };
                println!("  {label:<10} {name:<26} {}= {}{note}", off_h(*off - 0x7FF_000), hx32(v));
            }
        }
        // The GA100 dictionaries above omit FEATURE_FUSES_OVERRIDE_DISABLE
        // (0x8203f0): the flat section probes that address as a PRIV row on
        // the 0x820 surface. On Turing the live copy is the shifted 0x213f0,
        // and a zero there is exactly the answer we want (the override
        // domain exists) - read it explicitly, because the nonzero-only
        // window sweep would silently drop a zero.
        {
            let off = 0x0082_03F0u32;
            let v = t(off);
            let note = match badf_bucket(v) {
                Some(b) => format!(" [{}]", red(b)),
                None => String::new(),
            };
            println!(
                "  {:<10} {:<26} {}= {}{note}",
                "opt-dis",
                "FEATURE_FUSES_OVERRIDE_DISABLE",
                off_h(off - 0x7FF_000),
                hx32(v)
            );
        }
        for (label, base, count) in [
            ("PES_GPC", GA100_PES_STATUS_BASE, 12u32),
            ("LTC_FBP", GA100_LTC_FBP_STATUS_BASE, 16u32),
            ("TPC_GPC", GA100_TPC_STATUS_BASE, 32u32),
        ] {
            for chunk in (0..count).step_by(8) {
                print!("  {label:<14} {}", off_h(base - 0x7FF_000 + chunk * 4));
                for i in chunk..(chunk + 8).min(count) {
                    print!(" {}", cell_val(t(base + i * 4)));
                }
                println!();
            }
        }
    }
    println!("--- turing mirror probe (0x820xxx vs -0x800000 vs -0x7FF000; open-questions #13) ---");
    println!("  {:<24} {:>13} {:>13} {:>13}", "word", "0x820xxx", "-0x800000", "-0x7FF000");
    for (name, off) in GA100_MIRROR_WORDS {
        print!("  {name:<24}");
        for base in [0u32, 0x800_000, 0x7FF_000] {
            let v = if base == 0 { rd(off) } else { rd(off - base) };
            let cell = cell_val(v);
            let pad = 13usize.saturating_sub(10); // visible cell width is 10
            print!(" {:>pad$}{cell}", "");
        }
        println!();
    }
    println!("  note: mirror == primary means a bit-23 alias (both addresses valid); mirror badf while");
    println!("  primary is plain means 0x820xxx exclusive; different plain values in two columns = two live banks");
    // GR/PTOP/PRI ringmaster topology block, every family (read-only):
    // GR_TOPO_409604 field decode, expected active GPC count from
    // STATUS_OPT_GPC, explicit cross-checks vs PTOP/ring enum/status and
    // per-GPC GR unit TPC counts vs STATUS_OPT_TPC_GPC.
    print_topology_diag(rd, fam);
}

/// GA100VFI's Goldilocks success criterion as a read-only conjunction over
/// the words dump_debug already probes.  This states the glitch-state
/// signature, not an unlock recipe: a met conjunction still needs readback
/// after any write, and a stock card is expected to fail most checks.
fn goldilocks_verdict(vals: &[(&str, u32)]) -> usize {
    let get = |name: &str| {
        vals.iter()
            .find(|(n, _)| *n == name)
            .map(|&(_, v)| v)
    };
    let hx = |v: Option<u32>| match v {
        Some(v) => format!("{v:#010x}"),
        None => "not captured".to_string(),
    };
    let mut nonzero = Vec::new();
    let mut missing = Vec::new();
    for (name, _) in &GA100_SEC_ALIAS_ROWS[..17] {
        match get(name) {
            Some(0) => {}
            Some(v) => nonzero.push(format!("{name}={v:#010x}")),
            None => missing.push(*name),
        }
    }
    let aliases_ok = nonzero.is_empty() && missing.is_empty();
    let aliases_detail = if !missing.is_empty() {
        format!("not captured: {}", missing.join(","))
    } else if !nonzero.is_empty() {
        format!("nonzero: {}", nonzero.join(" "))
    } else {
        "all 17 read 0".to_string()
    };
    let plms = ["FUSEWDATA_PLM", "FUSECTRL_PLM", "FUSEOPT_PLM"];
    let plm_ok = plms
        .iter()
        .all(|n| get(n).is_some_and(|v| decode_plm(v) == "OPEN"));
    let plm_detail = plms
        .iter()
        .map(|n| format!("{n}={}", hx(get(n))))
        .collect::<Vec<_>>()
        .join(" ");
    let checks: [(&str, bool, String); 9] = [
        (
            "17 row0/1-derived aliases all zero",
            aliases_ok,
            aliases_detail,
        ),
        (
            "FUSECTRL = IDLE (0xe0040000)",
            get("FUSECTRL") == Some(0xe004_0000),
            hx(get("FUSECTRL")),
        ),
        (
            "CRC_STATUS = 0x55",
            get("CRC_STATUS") == Some(0x55),
            hx(get("CRC_STATUS")),
        ),
        (
            "DSOV = 0",
            get("DISABLE_SW_OVR_STAT") == Some(0),
            hx(get("DISABLE_SW_OVR_STAT")),
        ),
        (
            "SBFE = 0",
            get("SECURED_BURN_FEAT_EN") == Some(0),
            hx(get("SECURED_BURN_FEAT_EN")),
        ),
        (
            "EFP = 1",
            get("ENABLE_FUSE_PROG_STAT") == Some(1),
            hx(get("ENABLE_FUSE_PROG_STAT")),
        ),
        (
            "EN_SW_OVERRIDE = 1",
            get("EN_SW_OVERRIDE") == Some(1),
            hx(get("EN_SW_OVERRIDE")),
        ),
        ("three fuse PLMs OPEN", plm_ok, plm_detail),
        (
            "SECURE_FUSE_WDATA_WR_SECURE = 0",
            get("SECURE_FUSE_WDATA_WR_SEC") == Some(0),
            hx(get("SECURE_FUSE_WDATA_WR_SEC")),
        ),
    ];
    let met = checks.iter().filter(|(_, ok, _)| *ok).count();
    println!(
        "  GOLDILOCKS read-only conjunction (GA100VFI signature): {met}/{} checks",
        checks.len()
    );
    for (label, ok, detail) in &checks {
        println!(
            "    [{}] {label} ({detail})",
            if *ok { green("ok") } else { red("--") }
        );
    }
    println!(
        "    note: this is the VFI glitch-state signature, not a write recipe; readback remains the only success criterion"
    );
    met
}

/// GA10x VFI conjunction constants (read-only). Offsets are measurements
/// cross-confirmed on five GA102 cards by the 90hx-vfi scan artifacts (MIT);
/// names reuse the ssdiag vocabulary. They are NOT the GA100 table: on
/// GA10x SECURED_BURN_FEAT_EN lives at 0x820314 (GA100: 0x821108) and
/// IST_DEBUG_FA 0x820158 does not exist, so applying the 17-row GA100 list
/// to a GA10x die would false-fail on ROP_DISABLE and a missing word.
/// PRIVKEY_ACC_DIS is a 3-bit field; the other aliases are 1-bit enables.
const GA10X_ALIAS_ROWS: [(&str, u32, u32); 15] = [
    ("DEBUG_FEAT_SW_OVR_EN", 0x0082_0148, 0x1),
    ("PRIV_SEC_EN", 0x0082_0434, 0x1),
    ("SECURE_PRI_SRC_ISO_EN", 0x0082_0410, 0x1),
    ("PRIVKEY_ACC_DIS", 0x0082_0324, 0x7),
    ("SFK_ACC_DIS", 0x0082_05A8, 0x1),
    ("SECURE_PMU_DEBUG_DIS", 0x0082_0640, 0x1),
    ("SECURE_SECENG_DEBUG_DIS", 0x0082_063C, 0x1),
    ("SECURE_NVDEC_DEBUG_DIS", 0x0082_0644, 0x1),
    ("SECURE_MINION_DEBUG_DIS", 0x0082_06FC, 0x1),
    ("SECURE_GSP_DEBUG_DIS", 0x0082_074C, 0x1),
    ("HDCP_RAM_ACCESS_DIS", 0x0082_07F4, 0x1),
    ("DEBUG_SW_OVR_EN", 0x0082_0E20, 0x1),
    ("XV2CLK_RETIME_DIS", 0x0082_1064, 0x1),
    ("SECURE_FUSE_RESENSE_DIS", 0x0082_1058, 0x1),
    ("SECURE_XUSB_DEBUG_DIS", 0x0082_0B98, 0x1),
];
const GA10X_SBFE: u32 = 0x0082_0314;
const GA10X_WDATA_WR_SECURE: u32 = 0x0082_048C;

struct GateCheck {
    label: &'static str,
    ok: bool,
    detail: String,
}

/// A badf/undecoded word is never "zero": it carries no permission answer.
fn reg_readable(v: u32) -> bool {
    v & 0xffff_0000 != 0xbadf_0000 && v != 0xFFFF_FFFF
}

/// Window half of the GA10x conjunction: the four hard gates a glitch must
/// reach. DSOV is bit0-only; CRC is the bits[7:4] nibble (0x55 and 0x4555
/// both pass); only PLM_FUSECTRL is required open - FUSEWDATA_PLM ships
/// closed (0xffffff8f) on GA102 and is NOT a window gate.
fn ga10x_window_checks(dsov: u32, crc: u32, ctrl: u32, plm: u32) -> [GateCheck; 4] {
    [
        GateCheck {
            label: "DSOV bit0 == 0",
            ok: reg_readable(dsov) && dsov & 1 == 0,
            detail: format!("{dsov:#010x} bit0={}", dsov & 1),
        },
        GateCheck {
            label: "CRC_STATUS bits[7:4] == 5",
            ok: reg_readable(crc) && (crc >> 4) & 0xF == 5,
            detail: format!("{crc:#010x} H0={:#x}", (crc >> 4) & 0xF),
        },
        GateCheck {
            label: "PLM_FUSECTRL == 0xffffffff",
            ok: plm == 0xFFFF_FFFF,
            detail: format!("{plm:#010x}"),
        },
        GateCheck {
            label: "FUSECTRL idle (state=4, cmd=0)",
            ok: reg_readable(ctrl) && (ctrl >> 16) & 31 == 4 && ctrl & 3 == 0,
            detail: format!(
                "{ctrl:#010x} state={} cmd={}",
                (ctrl >> 16) & 31,
                ctrl & 3
            ),
        },
    ]
}

/// Burn-readiness half: every alias bit-masked to zero, WDATA_WR_SECURE and
/// SBFE bit0 zero. Meaningful only once the window is met; a badf alias is
/// reported as unknown, never as "clear".
fn ga10x_burn_checks(aliases: &[(&'static str, u32, u32)], wdata: u32, sbfe: u32) -> Vec<GateCheck> {
    let mut out = Vec::with_capacity(aliases.len() + 2);
    for &(name, v, mask) in aliases {
        let ok = reg_readable(v) && v & mask == 0;
        out.push(GateCheck {
            label: "row0/1 security alias clear",
            ok,
            detail: format!("{name}={v:#010x} mask={mask:#x}"),
        });
    }
    out.push(GateCheck {
        label: "WDATA_WR_SECURE bit0 == 0",
        ok: reg_readable(wdata) && wdata & 1 == 0,
        detail: format!("{wdata:#010x} bit0={}", wdata & 1),
    });
    out.push(GateCheck {
        label: "SBFE bit0 == 0",
        ok: reg_readable(sbfe) && sbfe & 1 == 0,
        detail: format!("{sbfe:#010x} bit0={}", sbfe & 1),
    });
    out
}

fn goldilocks_verdict_ga10x(rd: &dyn Fn(u32) -> u32) -> usize {
    let dsov = rd(0x0082_0084);
    let crc = rd(0x0082_0070);
    let ctrl = rd(0x0082_0000);
    let plm = rd(0x0082_00F8);
    let wdata = rd(GA10X_WDATA_WR_SECURE);
    let sbfe = rd(GA10X_SBFE);
    let alias_vals: Vec<(&'static str, u32, u32)> = GA10X_ALIAS_ROWS
        .iter()
        .map(|&(name, off, mask)| (name, rd(off), mask))
        .collect();
    let window = ga10x_window_checks(dsov, crc, ctrl, plm);
    let burn = ga10x_burn_checks(&alias_vals, wdata, sbfe);
    let wmet = window.iter().filter(|c| c.ok).count();
    let bmet = burn.iter().filter(|c| c.ok).count();
    println!(
        "  GOLDILOCKS GA10x profile (window {wmet}/{}): read-only, GA102 bench-derived, unvalidated on this die",
        window.len()
    );
    for c in &window {
        println!(
            "    [{}] {} ({})",
            if c.ok { green("ok") } else { red("--") },
            c.label,
            c.detail
        );
    }
    println!(
        "    burn readiness: {bmet}/{} (only meaningful once the window is met)",
        burn.len()
    );
    for c in &burn {
        println!(
            "    [{}] {} ({})",
            if c.ok { green("ok") } else { red("--") },
            c.label,
            c.detail
        );
    }
    println!(
        "    note: offsets from a GA102 stock bench line (read-only, single line); this is the VFI glitch-state signature, not a write recipe - readback remains the only success criterion"
    );
    wmet
}

// ---------------------------------------------------------------- stage timing

// Cumulative stage timing, the loader's issue#38 `[+ms]` convention: each
// stage prints one cumulative-elapsed line, so a slow run shows exactly
// where its time went without a second instrumented build. Opt-in since
// v0.6.3: the release default output stays clean, `--timing` (or the
// SSDIAG_TIMING env var) turns the lines on for slow-run diagnosis.
static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
static TIMING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn t0_set() {
    let _ = T0.set(std::time::Instant::now());
}

fn stage(label: &str) {
    if !TIMING.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let ms = T0.get().map(|t| t.elapsed().as_millis()).unwrap_or(0);
    println!("[+{ms}ms] {label}");
}

fn main() {
    t0_set();
    color_init();
    install_crash_cleanup();
    let code = run();
    // strict remove-when-done: our own service and temp file never outlive
    // this process - cleanup runs on every path that got past arg parsing.
    // Gated on DRIVER_TOUCHED: a --dry-run (or any exit before deploy) has
    // nothing to remove and must not burn the retry loop on a temp .sys
    // that never existed.
    if DRIVER_TOUCHED.load(std::sync::atomic::Ordering::Relaxed) {
        cleanup_driver();
        println!("driver service removed (remove-when-done)");
        stage("driver removed");
    }
    stage("total");
    std::process::exit(code);
}

/// --fuserows range spec: A-B, hex (0x-prefix) or decimal.
fn parse_row_range(spec: &str) -> Option<(u32, u32)> {
    let (a, b) = spec.split_once('-')?;
    let parse = |s: &str| -> Option<u32> {
        let s = s.trim();
        if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
            u32::from_str_radix(h, 16).ok()
        } else {
            s.parse::<u32>().ok()
        }
    };
    let (a, b) = (parse(a)?, parse(b)?);
    (a <= b).then_some((a, b))
}

/// Fuse-controller block bases - the same IP layout lives at two addresses:
/// GA10x/Ada/Blackwell at 0x820000, Turing at 0x21000 (envytools pfuse:
/// PFUSE array 0x021000 G80+; both bases read a plausible idle CTRL on the
/// 2070 - 0x40040000 / 0xc0040000, state nibble 4, cmd 0 - and the block
/// PLM 0x210f8 is OPEN there). Offsets inside the block are identical:
/// +0 ctrl, +4 addr, +8 data, +0x50 iff, +0x60 debug, +0x70 crc.
const FUSE_BASE_GA100_LAYOUT: u32 = 0x0082_0000;
const FUSE_BASE_TURING: u32 = 0x0002_1000;
const FUSE_CMD_READ: u32 = 0x1;
const FUSE_CMD_MASK: u32 = 0x3;
/// Bounded busy-wait per row: volatile MMIO reads are ~ns, so 2^20 without
/// idle means the controller is not following the protocol - abort, not spin.
const FUSE_SPIN_LIMIT: u32 = 1 << 20;
/// Address-field sanity cap for dies with NO readable IFF (envytools-era
/// 9-bit fuse address; GA100 512). Dies WITH a readable IFF_RECORD use the
/// per-die decoded bound instead - Ada IFF reaches row 831 (0x33f), and a
/// hardcoded 512 here aborted exactly the AD102 IFF-pool capture it was
/// meant to guard (issue #237 round 9: FUSEROWS 831 outside the 512-row
/// address field).
const FUSE_MAX_ROWS: u32 = 512;

fn fuse_ctrl(base: u32) -> u32 { base }
fn fuse_addr(base: u32) -> u32 { base + 0x4 }
fn fuse_data(base: u32) -> u32 { base + 0x8 }
fn fuse_iff(base: u32) -> u32 { base + 0x50 }
fn fuse_debug(base: u32) -> u32 { base + 0x60 }
fn fuse_crc(base: u32) -> u32 { base + 0x70 }

/// One ff-tools guard round (idle + CRC + debug); Err = controller does not
/// look like the read_rows protocol expects. `crc_readable=false` (Turing:
/// CRC_STATUS reads badf at PL0) skips the CRC check - that degradation is
/// decided once, before any write, and announced in the header.
fn fuse_guard_ok(rd: &dyn Fn(u32) -> u32, base: u32, crc_readable: bool) -> Result<(), String> {
    let ctrl = rd(fuse_ctrl(base));
    if ctrl & 0xffff0000 == 0xbadf0000 {
        return Err(format!("FUSECTRL reads {ctrl:#010x} (PRI error) - controller not accessible"));
    }
    if ctrl == 0xFFFF_FFFF {
        return Err("FUSECTRL reads all-ones - not decoded/accessible here".into());
    }
    if (ctrl >> 16) & 31 != 4 || ctrl & FUSE_CMD_MASK != 0 {
        return Err(format!(
            "FUSECTRL {ctrl:#010x} not idle (state={} cmd={})",
            (ctrl >> 16) & 31,
            ctrl & FUSE_CMD_MASK
        ));
    }
    let crc = rd(fuse_crc(base));
    if crc_readable {
        // GA100 reads bare 0x55 (ff-tools full-word check); EVERY consumer
        // die observed reads 0x4555 (GA106 live 2026-11-22 user run +
        // GA102/AD103/AD107/AD102 archived) - the low byte is the ready
        // signature, upper bits carry die-dependent status. Strict equality
        // was GA100-tuned and aborted GA10x/Ada before any row.
        if crc & 0xff != 0x55 {
            return Err(format!("CRC_STATUS {crc:#010x} - low byte != 0x55"));
        }
    }
    let dbg = rd(fuse_debug(base));
    if dbg & 0xffff0000 == 0xbadf0000 || dbg == 0xFFFF_FFFF {
        return Err(format!("FUSEDEBUG {dbg:#010x} unreadable - debug state unknown"));
    }
    // Two observed-normal values: 0 on GA100/GA10x, 0x400000 on Ada
    // (4060L/4090/2860, identical locked and unlocked). Anything else is an
    // unknown debug state - ff-tools's concern stands: row data could be
    // falsified, so abort rather than guess bit semantics we don't have.
    if dbg != 0 && dbg != 0x0040_0000 {
        return Err(format!(
            "FUSEDEBUG {dbg:#010x} not a known-normal value (0 GA100/GA10x, 0x400000 Ada) - possible debug mode, row data could be falsified"
        ));
    }
    Ok(())
}

fn fuse_wait_idle(rd: &dyn Fn(u32) -> u32, base: u32) -> Result<(), String> {
    for _ in 0..FUSE_SPIN_LIMIT {
        let ctrl = rd(fuse_ctrl(base));
        if (ctrl >> 16) & 31 == 4 && ctrl & FUSE_CMD_MASK == 0 {
            return Ok(());
        }
    }
    Err("controller never returned to idle within the spin limit".into())
}

/// #237 round 6 (--fuserows, WRITE MODE): physical fuse-row capture, ported
/// from ga100-ff-tools read_rows (kate-land public capture) with every
/// guard. Writes are ONLY: row numbers to FUSEADDR (latch-verified) and
/// CMD_READ to FUSECTRL - no programming command exists on this path, and
/// the original FUSEADDR is restored + verified on every exit path. Any
/// guard failure aborts with a diagnosis; the gathered pass-1 prefix prints
/// with an INCOMPLETE marker. Returns (rows, complete) - complete means both
/// passes finished AND the address was restored; the caller bumps rc on
/// false. `base` selects the controller block (0.8.8: Turing at 0x21000,
/// family-auto, --fusebase override). Turing degradations: CRC_STATUS reads
/// badf at PL0 -> CRC guard disabled (announced; latch + two-pass + restore
/// remain active) and IFF is unreadable -> explicit range required, capped
/// at FUSE_MAX_ROWS with a "domain unverified" warning.
fn fuse_row_dump(
    rd: &dyn Fn(u32) -> u32,
    wr: &dyn Fn(u32, u32),
    range: Option<(u32, u32)>,
    base: u32,
) -> (Vec<(u32, u32)>, bool, bool) {
    fuse_row_dump_ext(rd, wr, range, base, None)
}

/// `fuse_row_dump` plus an optional read-only array-tail extension: when
/// `tail_end` is set and no explicit range was requested, the same guarded
/// two-pass pass continues past the IFF boundary. GA10x bench data (MIT scan
/// artifacts, 5 GA102 cards) reports a 768-row array: rows 0x240..0x2FF are
/// stable per-card material and 0x300+ reads zero. The extension is
/// observation only - rows are read, never programmed - and stability for
/// `passes_match` is judged on the 0..0x2FF array; the 0x300+ spot check is
/// reported separately so unstable pad reads cannot suppress the RIR step.
fn fuse_row_dump_ext(
    rd: &dyn Fn(u32) -> u32,
    wr: &dyn Fn(u32, u32),
    range: Option<(u32, u32)>,
    base: u32,
    tail_end: Option<u32>,
) -> (Vec<(u32, u32)>, bool, bool) {
    println!("--- FUSE ROW DUMP (WRITE MODE) - writes: FUSEADDR row numbers + FUSECTRL CMD_READ only; no programming command; address restored after ---");
    println!("  protocol: ga100-ff-tools read_rows (two passes, latch checks); a bound kernel driver is a concurrency risk - pass mismatches mark rows unreliable");
    println!("  controller base: {base:#010x} (block-relative registers)");
    let mut fail: Option<String> = None;
    // Preconditions, zero writes so far.
    // CRC readability is decided once: badf/all-ones = degraded mode.
    let crc_word = rd(fuse_crc(base));
    let crc_readable = !(crc_word & 0xffff0000 == 0xbadf0000 || crc_word == 0xFFFF_FFFF);
    if let Err(e) = fuse_guard_ok(rd, base, crc_readable) {
        println!("  {} {e} - no writes performed", red("FUSEROWS ABORT:"));
        return (Vec::new(), false, false);
    }
    if !crc_readable {
        println!(
            "  {}: CRC_STATUS {crc_word:#010x} unreadable at this base (Turing: undecoded/PLM-blocked at PL0) - proceeding WITHOUT the CRC guard; latch verification, two passes and address restore remain active",
            red("FUSEROWS DEGRADED:")
        );
    }
    let saved = rd(fuse_addr(base));
    if saved & 0xffff0000 == 0xbadf0000 || saved == 0xFFFF_FFFF {
        println!("  {} FUSEADDR {saved:#010x} unreadable - no writes performed", red("FUSEROWS ABORT:"));
        return (Vec::new(), false, false);
    }
    // IFF first: the per-die decoded bound is the sane pre-check for the
    // resting FUSEADDR - a hardcoded 512-row cap aborted Ada's 832-row
    // domain at the exact capture it exists to enable (issue #237 round 9).
    let iff = rd(fuse_iff(base));
    let iff_readable = !(iff & 0xffff0000 == 0xbadf0000 || iff == 0xFFFF_FFFF);
    let (first, last_row) = if iff_readable {
        let (_, last) = iff_decode(iff);
        if saved > last {
            println!(
                "  {} FUSEADDR {saved} outside the IFF domain 0..{last} - controller not in the expected state, no writes performed",
                red("FUSEROWS ABORT:")
            );
            return (Vec::new(), false, false);
        }
        match range {
            None => (0, last),
            Some((a, b)) if b <= last => (a, b),
            // Explicit over-domain range: read-class, rows past LAST come
            // back junk (or mirror), never harm - the latch check still
            // catches a controller that refuses addresses. Owner bench
            // question (issue #237 round 9 follow-up): let it through with
            // a loud notice instead of refusing.
            Some((a, b)) => {
                println!(
                    "  {}: explicit range {a:#x}-{b:#x} extends past the IFF domain 0..{last} - out-of-domain rows read junk, not harm",
                    red("FUSEROWS DEGRADED:")
                );
                (a, b)
            }
        }
    } else {
        // No IFF on this die: domain unverified. The resting FUSEADDR gets
        // only the conservative cap (no per-die bound exists to check it
        // against), an explicit range is mandatory; out-of-domain rows read
        // junk, not harm (read-class), and the latch check catches a
        // controller that refuses addresses.
        if saved >= FUSE_MAX_ROWS {
            println!(
                "  {} FUSEADDR {saved} outside the {FUSE_MAX_ROWS}-row address cap (IFF unreadable, no per-die bound) - controller not in the expected state, no writes performed",
                red("FUSEROWS ABORT:")
            );
            return (Vec::new(), false, false);
        }
        let Some((a, b)) = range else {
            println!("  {} IFF_RECORD {iff:#010x} unreadable and no explicit range given - pass --fuserows=A-B (capped at {FUSE_MAX_ROWS} rows); no writes performed", red("FUSEROWS ABORT:"));
            return (Vec::new(), false, false);
        };
        if b >= FUSE_MAX_ROWS {
            println!("  {} range {a:#x}-{b:#x} exceeds the {FUSE_MAX_ROWS}-row address cap", red("FUSEROWS ABORT:"));
            return (Vec::new(), false, false);
        }
        println!(
            "  {}: IFF_RECORD {iff:#010x} unreadable - row domain UNVERIFIED, dumping the requested {a:#x}..{b:#x}; out-of-domain rows read junk, not harm",
            red("FUSEROWS DEGRADED:")
        );
        (a, b)
    };
    // Array-tail extension (GA10x only; caller gates it). An explicit range
    // always wins - never append rows the user did not ask for.
    let appended = match (tail_end, range) {
        (Some(t), None) if t > last_row => Some((last_row + 1, t)),
        _ => None,
    };
    let read_last = appended.map_or(last_row, |(_, t)| t);
    let tail_note = appended
        .map(|(a, b)| {
            format!(
                "; array-tail extension {a:#x}..{b:#x} appended (read-only, stability judged through 0x2ff)"
            )
        })
        .unwrap_or_default();
    println!(
        "  domain: rows {first}..{last_row} (IFF {}{saved_note}) - two passes{tail_note}",
        hx32(iff),
        saved_note = format!(", saved FUSEADDR {saved}")
    );
    let mut passes: [Vec<u32>; 2] = [Vec::new(), Vec::new()];
    'passes: for (p, buf) in passes.iter_mut().enumerate() {
        for row in first..=read_last {
            if let Err(e) = fuse_guard_ok(rd, base, crc_readable) {
                fail = Some(format!("pass {} row {row}: {e}", p + 1));
                break 'passes;
            }
            wr(fuse_addr(base), row);
            if rd(fuse_addr(base)) != row && row != 0 {
                // Distinguish the two failure shapes: a PLM-gated fuse block
                // (GB20x: FUSECTRL_PLM write nibble closes PL0 - host writes
                // dropped, row 0 only "works" because the resting address
                // already is 0) vs a controller-state anomaly.
                let fcp = rd(base + 0xF8);
                let fcp_readable = !(fcp & 0xffff0000 == 0xbadf0000 || fcp == 0xFFFF_FFFF);
                if fcp_readable && (fcp >> 4) & 1 == 0 {
                    fail = Some(format!(
                        "pass {} row {row}: FUSEADDR did not latch - FUSECTRL_PLM {fcp:#010x} has PL0-write CLOSED: the fuse-block registers are PLM-gated against host writes (observed on GB20x professional parts; the row dump needs a controller with host-write enabled, e.g. GA10x/Turing)",
                        p + 1
                    ));
                } else {
                    fail = Some(format!("pass {} row {row}: FUSEADDR did not latch", p + 1));
                }
                break 'passes;
            }
            wr(fuse_ctrl(base), FUSE_CMD_READ);
            if let Err(e) = fuse_wait_idle(rd, base) {
                fail = Some(format!("pass {} row {row}: {e}", p + 1));
                break 'passes;
            }
            let v = rd(fuse_data(base));
            if v & 0xffff0000 == 0xbadf0000 {
                fail = Some(format!("pass {} row {row}: FUSEDATA {v:#010x} (PRI error)", p + 1));
                break 'passes;
            }
            buf.push(v); // all-ones is a legal OTP word, kept verbatim
        }
    }
    // Restore + verify on every path - the one line that must never be silent.
    wr(fuse_addr(base), saved);
    let restored = rd(fuse_addr(base)) == saved;
    if !restored {
        println!(
            "  {}: original FUSEADDR {saved} DID NOT RESTORE (reads {}) - investigate before trusting anything else",
            red("FUSEROWS RESTORE FAILED"),
            hx32(rd(fuse_addr(base)))
        );
    }
    let complete = fail.is_none() && restored;
    match (&fail, complete) {
        (Some(f), _) => println!("  {} {f} - gathered prefix below, INCOMPLETE", red("FUSEROWS ABORT:")),
        (None, true) => println!("  {} both passes complete, address restored", green("FUSEROWS OK:")),
        _ => {}
    }
    // Post-dump controller state: this path only ever wrote FUSEADDR and
    // CMD_READ, so a non-idle controller here is a protocol anomaly worth
    // seeing explicitly (informational; the restore line remains the hard
    // gate for `complete`).
    let ctrl_after = rd(fuse_ctrl(base));
    let ctrl_idle = reg_readable(ctrl_after) && (ctrl_after >> 16) & 31 == 4 && ctrl_after & 3 == 0;
    println!(
        "  post-dump FUSECTRL = {} ({}){}",
        hx32(ctrl_after),
        if ctrl_idle { green("idle") } else { red("NOT IDLE") },
        if restored { ", FUSEADDR restored" } else { ", FUSEADDR NOT restored" }
    );
    // Stability is judged on the real array (0..0x2ff) when the tail extension
    // ran; a noisy out-of-array pad must not suppress RIR or fail the dump.
    let core_len = if appended.is_some() {
        ((0x2ffu32.saturating_sub(first) + 1) as usize).min(passes[0].len())
    } else {
        passes[0].len()
    };
    let mismatches: Vec<usize> = if complete {
        (0..core_len).filter(|&i| passes[0][i] != passes[1][i]).collect()
    } else {
        Vec::new()
    };
    let tail_diff = if complete && appended.is_some() {
        (core_len..passes[0].len())
            .filter(|&i| passes[0][i] != passes[1][i])
            .count()
    } else {
        0
    };
    if complete && mismatches.is_empty() {
        println!("  two passes match ({} rows)", passes[0].len());
    } else if complete {
        println!(
            "  {} {} row(s) differ between passes - treat as unreliable",
            red("PASS MISMATCH:"),
            mismatches.len()
        );
        for &i in mismatches.iter().take(16) {
            println!(
                "    row {:#x}: pass1 {} pass2 {}",
                first + i as u32,
                hx32(passes[0][i]),
                hx32(passes[1][i])
            );
        }
    }
    let passes_match = complete && mismatches.is_empty();
    if let (true, Some((tail_start, tail_stop))) = (complete, appended) {
        // GA10x array-tail observation (MIT scan artifacts, 5 GA102 cards):
        // 0x240..0x2ff is stable per-card material, 0x300+ reads zero. Both
        // lines are reported as measured; neither is a law for this die.
        let count_nonzero = |lo: u32, hi: u32| -> (usize, u32) {
            let a = lo.saturating_sub(first) as usize;
            let b = ((hi.saturating_sub(first)) as usize + 1).min(passes[0].len());
            if a >= b {
                return (0, 0);
            }
            (
                passes[0][a..b].iter().filter(|&&v| v != 0).count(),
                (b - a) as u32,
            )
        };
        if tail_start <= 0x2ff {
            let hi = tail_stop.min(0x2ff);
            let (nz, n) = count_nonzero(tail_start, hi);
            println!(
                "  FUSE_TAIL rows {tail_start:#x}..{hi:#x}: nonzero={nz}/{n} ({})",
                if nz == 0 { "all zero" } else { "per-card material present" }
            );
        }
        if tail_stop >= 0x300 {
            let lo = tail_start.max(0x300);
            let (nz, n) = count_nonzero(lo, tail_stop);
            println!(
                "  FUSE_TAIL_END rows {lo:#x}..{tail_stop:#x}: nonzero={nz}/{n}{}",
                if nz == 0 {
                    " (matches the 0x300+ reads-zero bench observation)"
                } else {
                    " (unexpected vs the 0x300+ reads-zero bench observation)"
                }
            );
        }
        if tail_diff > 0 {
            println!(
                "  {} {tail_diff} out-of-array row(s) differ between passes - pad reads unstable, core dump unaffected",
                red("TAIL MISMATCH:")
            );
        }
    }
    for (i, &v) in passes[0].iter().enumerate() {
        // IFF op-grammar annotation (issue #237 round 10): the pool words are
        // an op stream - op = w & 0x3f (0x3d = 2-word WRITE_IMM, 0x3c =
        // 3-word RMW_MODIFY), addr = (w & 0xffffffc0) >> 4. Decoding runs as
        // a sequential stream over the captured rows; each printed row gets
        // its role in the current op. Verified across five dies (AD102
        // reporter decode + AD107/GA106/TU106/TU117 archives): the CYA_0_DISG2
        // RMW is bit-identical on three, the PLM writes group per generation.
        // A partial --fuserows range can start mid-op; the walker resyncs at
        // op heads, so a truncated first op prints bare until the next head.
        let ann = iff_op_annotate(&passes[0], i, v);
        match ann {
            Some(a) => println!("FUSEROW {:#x} = {}   {}", first + i as u32, hx32(v), a),
            None => println!("FUSEROW {:#x} = {}", first + i as u32, hx32(v)),
        }
    }
    (passes[0].iter().enumerate().map(|(i, &v)| (first + i as u32, v)).collect(), complete, passes_match)
}

/// Role of row `i` (value `v`) in the sequential IFF op stream `rows`.
/// Walks from the row start resyncing at every op head, so an
/// undecodable head only orphans itself, never a whole window. None =
/// this row is not part of any complete op in the stream (bare padding
/// or a pool-prologue word).
fn iff_op_annotate(rows: &[u32], i: usize, v: u32) -> Option<String> {
    let op = v & 0x3f;
    if op != 0x3d && op != 0x3c {
        // Potential operand of a preceding op head: find a resync point.
        // Scan back at most 3 (longest op) for a head whose operand window
        // covers i, taking the LATEST such head (stream order).
        let mut covered: Option<(usize, String)> = None;
        let lo = i.saturating_sub(2);
        for h in lo..i {
            let hw = rows.get(h).copied().unwrap_or(0);
            let hop = hw & 0x3f;
            let haddr = (hw & 0xffffffc0) >> 4;
            let len = if hop == 0x3d { 2 } else if hop == 0x3c { 3 } else { 0 };
            if len > 0 && h + len > i {
                // i is an operand of the head at h - but only valid if the
                // head itself was in-stream (annotated by recursion of the
                // same rule). Mark the operand role.
                let which = if i == h + 1 {
                    if hop == 0x3d { "value" } else { "and-mask" }
                } else {
                    "or-mask"
                };
                covered = Some((h, format!("[{} of {} {:#010x}]", which,
                    if hop == 0x3d { "WRITE_IMM" } else { "RMW" }, haddr)));
            }
        }
        return covered.map(|(_, s)| s);
    }
    // Op head: label it with the address it targets. Operands print via the
    // back-scan above when their turn comes.
    let addr = (v & 0xffffffc0) >> 4;
    // Semantic tag for the known-target heads (issue #237 rounds 10-11):
    // the pool writes PLM-class registers with classic permission values,
    // the PJTAG priv-content chain, and a few recurring config registers.
    // Unknown addresses stay untagged - the tag is a reading aid, not a
    // decode claim.
    let tag = if op == 0x3d {
        match addr {
            // PLM-class writes: the value operand is a classic permission
            // word.  0x21068 is a PRI register-file address per
            // docs/plm-and-rate-decode.md, so keep the tag a candidate.
            0x0000e224 | 0x00021068 | 0x00118fec | 0x00118ffc => " (PRI/PLM candidate)",
            // GC6_AON pair, always <- 0 in the observed pools
            0x0011839c | 0x001183a0 => " (GC6_AON)",
            _ => "",
        }
    } else {
        match addr {
            // CYA_0_DISG2 close: bit-identical mask on AD102/AD107/GA106
            0x0008c2c0 => " (CYA_0_DISG2)",
            _ => "",
        }
    };
    Some(format!("[{} {:#010x}{}]", if op == 0x3d { "WRITE_IMM" } else { "RMW" }, addr, tag))
}

/// RIR-macro read (--rir, WRITE MODE, same class as --fuserows).
///
/// Ported from ga100-fuse-re/tools/fuse_rir_dump.py: set DEBUGCTRL.RWL
/// (bit1) to route the fuse controller at the 8-row RIR macro, issue
/// CMD_READ at FUSEADDR 0..7, then clear RWL and restore FUSEADDR.  The
/// write set is FUSECTRL (cancel/CMD_READ), FUSEADDR (0..7, latch-checked),
/// and DEBUGCTRL.RWL - no programming command, no FUSEWDATA write.
///
/// Validation is GA100-only: the 8x32-bit / 16x16-bit macro and the
/// [15:2]=absolute bit address layout are verified on GA100 captures.
/// Other dies share the fuse-controller IP; since 0.8.21 the read runs
/// default-on for every die (owner decision, no gate), guarded by the
/// latch/read-back checks below rather than by a die whitelist.
/// Leaving RWL set can wedge the controller, so every exit path restores
/// DEBUGCTRL and FUSEADDR, and success is only returned after both
/// read-backs match the saved values.
fn fuse_rir_read(
    rd: &dyn Fn(u32) -> u32,
    wr: &dyn Fn(u32, u32),
    base: u32,
) -> Result<Vec<(u32, u32)>, String> {
    println!("--- RIR MACRO READ (WRITE MODE) - writes: FUSECTRL, FUSEADDR 0..7, DEBUGCTRL.RWL; no programming command ---");
    let crc_word = rd(fuse_crc(base));
    let crc_readable = !(crc_word & 0xffff_0000 == 0xbadf_0000 || crc_word == 0xFFFF_FFFF);
    fuse_guard_ok(rd, base, crc_readable)?;
    let dc0 = rd(fuse_debug(base));
    let addr0 = rd(fuse_addr(base));
    if addr0 & 0xffff_0000 == 0xbadf_0000 || addr0 == 0xFFFF_FFFF {
        return Err(format!("FUSEADDR {addr0:#010x} unreadable - no RIR read performed"));
    }
    // The resting FUSEADDR bound follows the per-die IFF domain when the
    // record is readable. The GA100 fallback (512) aborted the default RIR
    // read on the live GA106 (2026-12-03): Windows left FUSEADDR at the IFF
    // end 0x23f=575, which is inside the GA10x 576-row domain but outside
    // the GA100 cap. Same rule as the row dump's pre-check.
    let iff = rd(fuse_iff(base));
    let iff_readable = !(iff & 0xffff_0000 == 0xbadf_0000 || iff == 0xFFFF_FFFF);
    let (cap, cap_src) = if iff_readable {
        (iff_decode(iff).1 + 1, "IFF domain")
    } else {
        (FUSE_MAX_ROWS, "GA100 fallback")
    };
    if addr0 >= cap {
        return Err(format!(
            "FUSEADDR {addr0} outside the {cap}-row address cap ({cap_src}) - controller not in the expected state"
        ));
    }
    if dc0 & 0x2 != 0 {
        // fuse_guard_ok already refuses unknown debug values, but keep the
        // explicit check: RWL set at entry means someone left the RIR gate on.
        return Err(format!(
            "DEBUGCTRL {dc0:#010x} already has RWL set - refusing to stack a second RIR gate"
        ));
    }

    struct Restore<'a> {
        wr: &'a dyn Fn(u32, u32),
        base: u32,
        dc0: u32,
        addr0: u32,
    }
    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            (self.wr)(fuse_debug(self.base), self.dc0);
            (self.wr)(fuse_addr(self.base), self.addr0);
        }
    }

    let mut out = Vec::with_capacity(8);
    {
        let _restore = Restore { wr, base, dc0, addr0 };
        // Cancel any stale command, then route reads to the RIR macro.
        wr(fuse_ctrl(base), 0);
        fuse_wait_idle(rd, base)?;
        wr(fuse_debug(base), dc0 | 0x2);
        let latched = rd(fuse_debug(base));
        if latched & 0x2 == 0 {
            return Err(format!(
                "DEBUGCTRL.RWL did not latch (reads {latched:#010x}) - RIR dump unavailable"
            ));
        }
        for row in 0..8u32 {
            wr(fuse_addr(base), row);
            if rd(fuse_addr(base)) != row {
                return Err(format!("FUSEADDR {row} did not latch during RIR read"));
            }
            wr(fuse_ctrl(base), FUSE_CMD_READ);
            fuse_wait_idle(rd, base)?;
            let v = rd(fuse_data(base));
            if v & 0xffff_0000 == 0xbadf_0000 {
                return Err(format!(
                    "FUSEDATA row {row} reads {v:#010x} (PRI error) during RIR read"
                ));
            }
            out.push((row, v)); // all-ones is a legal spent record
        }
    } // Restore::drop rewrites DEBUGCTRL and FUSEADDR

    let dc1 = rd(fuse_debug(base));
    if dc1 != dc0 {
        return Err(format!(
            "DEBUGCTRL did not restore: {dc0:#010x} -> {dc1:#010x} (RWL clear?)"
        ));
    }
    let addr1 = rd(fuse_addr(base));
    if addr1 != addr0 {
        return Err(format!(
            "FUSEADDR did not restore: {addr0:#010x} -> {addr1:#010x}"
        ));
    }
    println!("  RIR OK: 8 rows read, DEBUGCTRL/FUSEADDR restored and verified");
    Ok(out)
}

// ---- timed OVR race mode (issue #237, AD10x TPC RECONF unlock) ----
//
// STATUS_OPT_TPC_GPC = OPT_DISABLE | (RECONF & ~OVR) | CTRL on Ada.  The
// 3-phase sandwich leaves OVR=1 for OBJGRMGR (so the driver caches the
// expanded topology), drops OVR=0 while AHESASC runs (SEC2 HS binary 0x0f
// returns 0x9F when the readout overlay disagrees with stock topology), and
// restores OVR=1 before OBJGR loads FECS/GPCCS.  The write itself is only
// possible because the loader left RECONFIG_PLM (0x8200d8) open.
const OVR_GPC_MAX: usize = 12;
const OVR_GPC_BASE: u32 = 0x0082_0A40; // GPC_OVR[g]
const OVR_CTRL_BASE: u32 = 0x0082_0838; // CTRL_OPT_TPC_GPC[g]
const OVR_STATUS_BASE: u32 = 0x0082_0C38; // STATUS_OPT_TPC_GPC[g]
const OVR_RECONFIG_PLM: u32 = 0x0082_00D8;
const OVR_STATUS_OPT_GPC: u32 = 0x0082_0C1C; // bit set = whole GPC disabled
const OVR_WPR_ALLOW_READ: u32 = 0x001F_A814;
const OVR_WPR_ALLOW_WRITE: u32 = 0x001F_A818;
const OVR_WPR1_LO: u32 = 0x001F_A81C; // WPR1_ADDR_LO (WPR2_ADDR_LO is 0x1fa824)
// Windows Legacy (backaround AD103, #237): WRITE hits 0x08000800 and locks
// 111.675 ms later; READ goes 0x08000e00 -> 0x08000e80 and never hits
// 0x08000800, so Legacy defaults to the WRITE anchor with a 90 ms drop
// (~21 ms before lock). The GSP-RM READ+WRITE pair keeps the 335 ms default.
const OVR_DEFAULT_SYNC_DROP_MS_WRITE: u64 = 90;
const OVR_DEFAULT_SYNC_DROP_MS_GSPRM: u64 = 335;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GpcOvrRegs {
    gpc: usize,
    reconf: u32,
    ctrl: u32,
    ovr: u32,
    status: u32,
    opt: u32,
    defective: u32,
    disable_cp: u32,
    def_cp_known: bool,
    gpc_disabled: bool,
    gpc_disable_known: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct OvrPlan {
    gpc: usize,
    reconf: u32,
    ovr_orig: u32,
    opt: u32,
    ctrl: u32,
    status_orig: u32,
    mask: u32,
    drop_ovr: u32,
    target_ovr: u32,
    status_drop: u32,
    status_target: u32,
    /// Experimental GA10x (RTX 30-series) OPT-plane probe. RECONF is 0 on
    /// these dies, so this plan is selected only with an explicit
    /// `--gpc N --ovr-mask M`; the runtime measures whether the OVR write
    /// changes STATUS on the masked OPT bits before starting any driver race.
    experimental_opt: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OvrRaceTiming {
    /// Delays are measured from trigger spawn start.
    Blind { drop_ms: u64, restore_ms: u64 },
    /// Drop is measured from the detected T_gsp marker; restore from WPR1 lock.
    Sync { drop_after_tgsp_ms: u64, restore_after_lock_ms: u64 },
}

#[derive(Clone, Debug)]
struct OvrRaceCfg {
    timing: OvrRaceTiming,
    sync_wpr: bool,
    /// Explicit target GPCs (repeatable --gpc); empty = auto.
    gpc: Vec<usize>,
    /// Select all plain stock RECONF-cut GPCs (--all-rec).
    all_rec: bool,
    /// Process every matching target card sequentially in one invocation.
    all_cards: bool,
    mask: Option<u32>,
    sync_offset: u32,
    sync_value: u32,
    sync_lock_mask: u32,
    sync_timeout_ms: u64,
    trigger_cmd: Option<String>,
}

fn ovr_word_readable(v: u32) -> bool {
    v != 0xFFFF_FFFF && (v & 0xFFFF_0000) != 0xBADF_0000
}

fn ovr_status_word(opt: u32, reconf: u32, ovr: u32, ctrl: u32) -> u32 {
    opt | (reconf & !ovr) | ctrl
}

fn read_gpc_ovr_regs(rd: &dyn Fn(u32) -> u32, gpc: usize) -> GpcOvrRegs {
    let d = 4 * gpc as u32;
    let (defective, disable_cp, def_cp_known) = if gpc < ADA_TPC_DEFECTIVE.len()
        && gpc < ADA_TPC_DISABLE_CP.len()
    {
        (
            rd(ADA_TPC_DEFECTIVE[gpc]),
            rd(ADA_TPC_DISABLE_CP[gpc]),
            true,
        )
    } else {
        (0, 0, false)
    };
    let status_gpc = rd(OVR_STATUS_OPT_GPC);
    let gpc_disable_known = ovr_word_readable(status_gpc);
    let gpc_disabled = gpc_disable_known && (status_gpc & (1u32 << gpc)) != 0;
    GpcOvrRegs {
        gpc,
        reconf: if gpc < ADA_TPC_RECONFIG.len() {
            rd(ADA_TPC_RECONFIG[gpc])
        } else {
            0
        },
        ctrl: rd(OVR_CTRL_BASE + d),
        ovr: rd(OVR_GPC_BASE + d),
        status: rd(OVR_STATUS_BASE + d),
        opt: if gpc < ADA_TPC_DISABLE.len() {
            rd(ADA_TPC_DISABLE[gpc])
        } else {
            0
        },
        defective,
        disable_cp,
        def_cp_known,
        gpc_disabled,
        gpc_disable_known,
    }
}

fn build_ovr_plan(r: &GpcOvrRegs, mask_override: Option<u32>) -> Result<OvrPlan, String> {
    if r.gpc >= OVR_GPC_MAX {
        return Err(format!("GPC{} is outside the {OVR_GPC_MAX}-slot scan", r.gpc));
    }
    for (name, v) in [
        ("RECONF", r.reconf),
        ("CTRL", r.ctrl),
        ("OVR", r.ovr),
        ("STATUS", r.status),
        ("OPT_DISABLE", r.opt),
    ] {
        if !ovr_word_readable(v) {
            return Err(format!("GPC{} {name}={v:#010x} is unreadable (badf/all-ones)", r.gpc));
        }
    }
    if r.reconf & !0x3F != 0 {
        return Err(format!(
            "GPC{} RECONF={:#010x} has bits outside the 6-TPC mask - this slot is not a plain Ada RECONF row",
            r.gpc, r.reconf
        ));
    }
    if r.ovr & r.reconf != 0 {
        return Err(format!(
            "GPC{} OVR={:#x} already overrides RECONF={:#x} bits; restart/clear OVR before a fresh race",
            r.gpc, r.ovr, r.reconf
        ));
    }
    if r.reconf == 0 {
        return Err(format!(
            "GPC{} has no RECONF-disabled TPC bits (RECONF=0); nothing to enable via OVR",
            r.gpc
        ));
    }
    if !r.gpc_disable_known {
        return Err(format!(
            "GPC{} STATUS_OPT_GPC({:#x}) is unreadable; cannot verify whole-GPC state",
            r.gpc, OVR_STATUS_OPT_GPC
        ));
    }
    if r.gpc_disabled {
        return Err(format!(
            "GPC{} is whole-GPC disabled (STATUS_OPT_GPC bit set); OVR cannot restore whole-GPC cuts",
            r.gpc
        ));
    }
    if !r.def_cp_known {
        return Err(format!(
            "GPC{} DEF/CP map unavailable for this slot; refusing protection-unmapped TPCs",
            r.gpc
        ));
    }
    if !ovr_word_readable(r.defective) || !ovr_word_readable(r.disable_cp) {
        return Err(format!(
            "GPC{} DEFECTIVE/DISABLE_CP={:#010x}/{:#010x} is unreadable; refusing to arm protected TPCs",
            r.gpc, r.defective, r.disable_cp
        ));
    }
    let protected = (r.defective | r.disable_cp) & 0x3F;
    let fused = (r.opt | r.ctrl) & 0x3F;
    let usable = r.reconf & !protected & !fused;
    let mask = match mask_override {
        Some(m) => {
            if m == 0 {
                return Err(format!("GPC{} --ovr-mask must be nonzero", r.gpc));
            }
            if m & !r.reconf != 0 {
                return Err(format!(
                    "GPC{} --ovr-mask {m:#x} is not a subset of RECONF {:#x}",
                    r.gpc, r.reconf
                ));
            }
            if m & protected != 0 {
                return Err(format!(
                    "GPC{} --ovr-mask {m:#x} overlaps OPT_TPC_DEFECTIVE({:#x})/DISABLE_CP({:#x}); refusing protected defects",
                    r.gpc, r.defective, r.disable_cp
                ));
            }
            if m & fused != 0 {
                return Err(format!(
                    "GPC{} --ovr-mask {m:#x} overlaps OPT_DISABLE({:#x})/CTRL({:#x}); OVR can only enable plain RECONF bits",
                    r.gpc, r.opt, r.ctrl
                ));
            }
            m
        }
        None => {
            if usable == 0 {
                return Err(format!(
                    "GPC{} RECONF={:#x} overlaps OPT_DISABLE({:#x})/CTRL({:#x}) or protected DEF/CP({:#x}); no plain RECONF bits to target",
                    r.gpc, r.reconf, r.opt, r.ctrl, protected
                ));
            }
            usable
        }
    };
    // Compare only the bits being toggled: non-full GPCs can carry sentinel
    // bits above their physical TPC width (AD103 GPC3 reads STATUS=0x30 with
    // OPT/RECONF/CTRL=0 - see reading-notes 6o).
    let expected_orig = ovr_status_word(r.opt, r.reconf, r.ovr, r.ctrl);
    if (r.status & mask) != (expected_orig & mask) {
        return Err(format!(
            "GPC{} stock STATUS&{:#x}={:#010x} != (OPT|(RECONF&~OVR)|CTRL)&{:#x}={:#010x} (STATUS={:#010x} OPT={:#x} RECONF={:#x} OVR={:#x} CTRL={:#x}); refusing to assume the OVR layer layout for these bits",
            r.gpc, mask, r.status & mask, mask, expected_orig & mask,
            r.status, r.opt, r.reconf, r.ovr, r.ctrl
        ));
    }
    let drop_ovr = r.ovr & !mask;
    let target_ovr = r.ovr | mask;
    let status_drop = ovr_status_word(r.opt, r.reconf, drop_ovr, r.ctrl);
    let status_target = ovr_status_word(r.opt, r.reconf, target_ovr, r.ctrl);
    Ok(OvrPlan {
        gpc: r.gpc,
        reconf: r.reconf,
        ovr_orig: r.ovr,
        opt: r.opt,
        ctrl: r.ctrl,
        status_orig: r.status,
        mask,
        drop_ovr,
        target_ovr,
        status_drop,
        status_target,
        experimental_opt: false,
    })
}

/// GA10x experimental OVR probe plan: target currently disabled bits in the
/// OPT_DISABLE plane (RECONF is 0 on consumer 30-series samples). OVR has
/// never been observed to change an OPT cut; the probe measures the hardware
/// instead of assuming it. Explicit `--gpc` + `--ovr-mask` only; protected
/// DEF/CP bits and CTRL bits are refused.
fn build_ga10x_ovr_probe_plan(r: &GpcOvrRegs, mask_override: Option<u32>) -> Result<OvrPlan, String> {
    if r.gpc >= OVR_GPC_MAX {
        return Err(format!("GPC{} is outside the {OVR_GPC_MAX}-slot scan", r.gpc));
    }
    for (name, v) in [
        ("RECONF", r.reconf),
        ("CTRL", r.ctrl),
        ("OVR", r.ovr),
        ("STATUS", r.status),
        ("OPT_DISABLE", r.opt),
    ] {
        if !ovr_word_readable(v) {
            return Err(format!("GPC{} {name}={v:#010x} is unreadable (badf/all-ones)", r.gpc));
        }
    }
    if !r.gpc_disable_known {
        return Err(format!(
            "GPC{} STATUS_OPT_GPC({:#x}) is unreadable; cannot verify whole-GPC state",
            r.gpc, OVR_STATUS_OPT_GPC
        ));
    }
    if r.gpc_disabled {
        return Err(format!(
            "GPC{} is whole-GPC disabled (STATUS_OPT_GPC bit set); OVR probe cannot touch whole-GPC cuts",
            r.gpc
        ));
    }
    if !r.def_cp_known {
        return Err(format!(
            "GPC{} DEF/CP map unavailable for this slot; refusing protection-unmapped TPCs",
            r.gpc
        ));
    }
    if !ovr_word_readable(r.defective) || !ovr_word_readable(r.disable_cp) {
        return Err(format!(
            "GPC{} DEFECTIVE/DISABLE_CP={:#010x}/{:#010x} is unreadable; refusing protected TPCs",
            r.gpc, r.defective, r.disable_cp
        ));
    }
    let mask = mask_override.ok_or_else(|| {
        format!(
            "GPC{}: GA10x experimental OVR probe requires explicit --gpc N --ovr-mask M (OPT-plane cut; no default selection)",
            r.gpc
        )
    })?;
    if mask == 0 || mask & !0x3F != 0 {
        return Err(format!(
            "GPC{} --ovr-mask {mask:#x} must be a nonzero 6-bit TPC mask",
            r.gpc
        ));
    }
    let protected = (r.defective | r.disable_cp) & 0x3F;
    if mask & protected != 0 {
        return Err(format!(
            "GPC{} --ovr-mask {mask:#x} overlaps OPT_TPC_DEFECTIVE({:#x})/DISABLE_CP({:#x}); refusing protected defects",
            r.gpc, r.defective, r.disable_cp
        ));
    }
    if mask & r.ctrl != 0 {
        return Err(format!(
            "GPC{} --ovr-mask {mask:#x} overlaps CTRL_OPT_TPC_GPC({:#x}); refusing software-disabled bits",
            r.gpc, r.ctrl
        ));
    }
    if mask & !r.opt != 0 {
        return Err(format!(
            "GPC{} --ovr-mask {mask:#x} is not a subset of OPT_DISABLE({:#x}); GA10x probe targets OPT-plane cuts only",
            r.gpc, r.opt
        ));
    }
    if (r.status & mask) != mask {
        return Err(format!(
            "GPC{} STATUS={:#010x} does not show every masked OPT bit disabled (mask={mask:#x}); nothing to probe",
            r.gpc, r.status
        ));
    }
    let expected_orig = ovr_status_word(r.opt, r.reconf, r.ovr, r.ctrl);
    if (r.status & mask) != (expected_orig & mask) {
        return Err(format!(
            "GPC{} stock STATUS&{mask:#x}={:#010x} != (OPT|(RECONF&~OVR)|CTRL)&{mask:#x}={:#010x} (STATUS={:#010x} OPT={:#x} RECONF={:#x} OVR={:#x} CTRL={:#x}); refusing to assume the layer layout for these bits",
            r.gpc, r.status & mask, expected_orig & mask,
            r.status, r.opt, r.reconf, r.ovr, r.ctrl
        ));
    }
    let drop_ovr = r.ovr & !mask;
    let target_ovr = r.ovr | mask;
    Ok(OvrPlan {
        gpc: r.gpc,
        reconf: r.reconf,
        ovr_orig: r.ovr,
        opt: r.opt,
        ctrl: r.ctrl,
        status_orig: r.status,
        mask,
        drop_ovr,
        target_ovr,
        // Nominal formula values; the runtime probe overwrites both with
        // the measured STATUS readbacks before any trigger is started.
        status_drop: expected_orig,
        status_target: expected_orig,
        experimental_opt: true,
    })
}

/// Select explicit GA10x experimental OVR probe plans. No default/auto
/// selection: every target needs both --gpc and --ovr-mask.
fn select_ga10x_ovr_probe_plans(
    regs: &[GpcOvrRegs],
    requested: &[usize],
    all_rec: bool,
    mask_override: Option<u32>,
) -> Result<Vec<OvrPlan>, String> {
    if all_rec {
        return Err("--all-rec is Ada RECONF-only; GA10x experimental OVR probe needs explicit --gpc N --ovr-mask M".to_string());
    }
    if requested.is_empty() {
        return Err("GA10x experimental OVR probe requires explicit --gpc N --ovr-mask M (no default selection; RECONF is 0 on 30-series)".to_string());
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut plans = Vec::new();
    for &g in requested {
        if !seen.insert(g) {
            return Err(format!("duplicate --gpc {g}"));
        }
        let r = regs
            .iter()
            .find(|r| r.gpc == g)
            .ok_or_else(|| format!("GPC{g} not present in scan (0..{})", OVR_GPC_MAX - 1))?;
        plans.push(build_ga10x_ovr_probe_plan(r, mask_override)?);
    }
    plans.sort_by_key(|p| p.gpc);
    Ok(plans)
}

/// Pick the target GPC(s). A plain stock RECONF cut has readable regs,
/// <=6-bit RECONF nonzero, STATUS matching the documented formula, no OVR
/// override already set, a readable DEF/CP pair with no protected overlap,
/// and is not a whole-GPC-disabled row (STATUS_OPT_GPC). The default selects
/// every such GPC; each mask is RECONF minus DEF/CP and OPT_DISABLE/CTRL
/// overlap. Non-plain/out-of-width slots and any protection-unmapped slots
/// are rejected.
fn select_ovr_plans(
    regs: &[GpcOvrRegs],
    requested: &[usize],
    all_rec: bool,
    mask_override: Option<u32>,
) -> Result<Vec<OvrPlan>, String> {
    if all_rec && !requested.is_empty() {
        return Err("--all-rec and --gpc are mutually exclusive".to_string());
    }
    if !requested.is_empty() {
        let mut seen = std::collections::BTreeSet::new();
        let mut plans = Vec::new();
        for &g in requested {
            if !seen.insert(g) {
                return Err(format!("duplicate --gpc {g}"));
            }
            let r = regs
                .iter()
                .find(|r| r.gpc == g)
                .ok_or_else(|| format!("GPC{g} not present in scan (0..{})", OVR_GPC_MAX - 1))?;
            plans.push(build_ovr_plan(r, mask_override)?);
        }
        plans.sort_by_key(|p| p.gpc);
        return Ok(plans);
    }
    // Default (and explicit --all-rec): every GPC with usable plain RECONF
    // bits. build_ovr_plan excludes whole-GPC-disabled rows, DEF/CP-protected
    // bits, OPT/CTRL overlaps, unreadable/tail slots and protection-unmapped
    // high GPCs; each plan's mask is RECONF minus those excluded bits.
    let mut plans = Vec::new();
    for r in regs {
        if let Ok(p) = build_ovr_plan(r, mask_override) {
            plans.push(p);
        }
    }
    if plans.is_empty() {
        return Err(
            "no GPC with a plain stock RECONF cut found (need readable RECONF/OVR/STATUS matching the formula, no whole-GPC disable, and readable DEF/CP with no protected overlap)"
                .to_string(),
        );
    }
    let _ = all_rec;
    Ok(plans)
}

/// Single-target compatibility wrapper (existing tests/tooling).
#[cfg(test)]
fn select_ovr_plan(
    regs: &[GpcOvrRegs],
    requested: Option<usize>,
    mask_override: Option<u32>,
) -> Result<OvrPlan, String> {
    let req: Vec<usize> = requested.into_iter().collect();
    let plans = select_ovr_plans(regs, &req, false, mask_override)?;
    plans
        .into_iter()
        .next()
        .ok_or_else(|| "no OVR plan selected".to_string())
}

fn default_ovr_sync_offset() -> u32 {
    OVR_WPR_ALLOW_WRITE
}

fn default_ovr_sync_drop_ms(sync_offset: u32) -> u64 {
    if sync_offset == OVR_WPR_ALLOW_WRITE {
        OVR_DEFAULT_SYNC_DROP_MS_WRITE
    } else {
        OVR_DEFAULT_SYNC_DROP_MS_GSPRM
    }
}

fn resolve_ovr_race_timing(
    sync_wpr: bool,
    drop_ms: Option<u64>,
    restore_ms: Option<u64>,
    hold_ms: Option<u64>,
    default_drop_ms: u64,
) -> Result<OvrRaceTiming, &'static str> {
    if sync_wpr {
        if hold_ms.is_some() {
            return Err("--hold-ms is blind-mode only; with --sync-wpr use --restore-ms (delay after WPR1 lock)");
        }
        Ok(OvrRaceTiming::Sync {
            drop_after_tgsp_ms: drop_ms.unwrap_or(default_drop_ms),
            restore_after_lock_ms: restore_ms.unwrap_or(1),
        })
    } else {
        let d = drop_ms.ok_or(
            "blind --ovr-race requires --drop-ms D and --restore-ms R (or --hold-ms H), or use --sync-wpr for automatic T_gsp/WPR1-lock timing",
        )?;
        let r = match (restore_ms, hold_ms) {
            (Some(_), Some(_)) => {
                return Err("--restore-ms and --hold-ms are mutually exclusive");
            }
            (Some(r), None) => r,
            (None, Some(h)) => {
                if h == 0 {
                    return Err("--hold-ms must be greater than 0");
                }
                d.checked_add(h)
                    .ok_or("--drop-ms + --hold-ms overflows")?
            }
            (None, None) => {
                return Err(
                    "blind --ovr-race requires --restore-ms R (absolute from trigger) or --hold-ms H",
                );
            }
        };
        if r <= d {
            return Err("blind --ovr-race requires restore later than drop");
        }
        Ok(OvrRaceTiming::Blind {
            drop_ms: d,
            restore_ms: r,
        })
    }
}

fn validate_ovr_race_flags(
    ovr_race: bool,
    tuning_given: bool,
    has_conflict: bool,
    sync_wpr: bool,
    drop_ms: Option<u64>,
    restore_ms: Option<u64>,
    hold_ms: Option<u64>,
    default_drop_ms: u64,
) -> Result<Option<OvrRaceTiming>, &'static str> {
    if !ovr_race {
        if tuning_given {
            return Err("--gpc/--all-rec/--all-cards/--ovr-mask/--drop-ms/--restore-ms/--hold-ms/--sync-*/--trigger-cmd require --ovr-race");
        }
        return Ok(None);
    }
    if has_conflict {
        return Err("--ovr-race is a standalone timed write mode: only --select, --all-cards, --timing, --gpc/--all-rec/--ovr-mask, timing flags and --trigger-cmd may accompany it");
    }
    resolve_ovr_race_timing(sync_wpr, drop_ms, restore_ms, hold_ms, default_drop_ms).map(Some)
}

fn parse_dec_or_hex_u64(s: &str) -> Option<u64> {
    let t = s.trim();
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u64::from_str_radix(h, 16).ok()
    } else {
        t.parse::<u64>().ok()
    }
}

fn parse_hex_u32(s: &str) -> Option<u32> {
    let t = s
        .trim()
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    u32::from_str_radix(t, 16).ok()
}

fn validate_prom_bit_flags(
    prom_bit: bool,
    reapply: bool,
    fuserows: bool,
    has_pokes: bool,
    bar1_scan_write: bool,
) -> Result<(), &'static str> {
    if prom_bit && (reapply || fuserows || has_pokes || bar1_scan_write) {
        return Err("--prom-bit is strictly read-only and cannot be combined with --reapply, --target-offset/--value, --fuserows, or --bar1-scan-write");
    }
    Ok(())
}

/// `--cmp40hx-gen3` is deliberately a standalone user-mode OS-side path
/// (registry + RM only; no pmxdrv, no BAR0 access, no other probe modes), so
/// mixing it with another action flag is refused up front.
fn validate_cmp40hx_gen3_flags(
    cmp40hx_gen3: bool,
    prom_bit: bool,
    reapply: bool,
    fuserows: bool,
    has_pokes: bool,
    bar1_scan_write: bool,
    dry: bool,
    inv_only: bool,
    read_offset: bool,
    bar1_scan: bool,
    fuse_window: bool,
    fuse_json: bool,
    safeboot: bool,
) -> Result<(), &'static str> {
    if !cmp40hx_gen3 {
        return Ok(());
    }
    if prom_bit || reapply || fuserows || has_pokes || bar1_scan_write {
        return Err("--cmp40hx-gen3 is standalone and cannot be combined with --prom-bit, --reapply, --fuserows, --target-offset/--value, or --bar1-scan-write");
    }
    if dry
        || inv_only
        || read_offset
        || bar1_scan
        || fuse_window
        || fuse_json
        || safeboot
    {
        return Err("--cmp40hx-gen3 is standalone (only optional --select) and cannot be combined with --dry-run, --inventory, --read-offset, --bar1-scan, --fuse-window, --fuse-json, or --safeboot-*; it loads no pmxdrv and performs no BAR0 access");
    }
    Ok(())
}

/// `--raw-io` is the timing-sensitive fast path: it skips the full diagnostic
/// dump and pipeline poll and executes only the requested raw BAR0
/// writes/reads. It is standalone except for --select and --timing.
fn validate_raw_io_flags(
    raw_io: bool,
    has_pokes: bool,
    has_reads: bool,
    reapply: bool,
    cmp40hx_gen3: bool,
    prom_bit: bool,
    fuserows: bool,
    bar1_scan: bool,
    bar1_scan_write: bool,
    fuse_window: bool,
    fuse_json: bool,
    safeboot: bool,
    dry: bool,
    inv_only: bool,
) -> Result<(), &'static str> {
    if !raw_io {
        return Ok(());
    }
    if !has_pokes && !has_reads {
        return Err("--raw-io requires at least one --target-offset/--value or --read-offset");
    }
    if reapply
        || cmp40hx_gen3
        || prom_bit
        || fuserows
        || bar1_scan
        || bar1_scan_write
        || fuse_window
        || fuse_json
        || safeboot
        || dry
        || inv_only
    {
        return Err("--raw-io is standalone: only --select and --timing may accompany it (no --reapply/--prom-bit/--fuserows/--bar1-*/--fuse-*/--safeboot-*/--dry-run/--inventory/--cmp40hx-gen3)");
    }
    Ok(())
}

/// `--raw-watch` is the read-only timeline probe for the raw fast path:
/// map BAR0 once, poll the requested --read-offset words and print changes
/// with elapsed timestamps. Standalone except for --select/--timing.
fn validate_raw_watch_flags(
    raw_watch: bool,
    raw_io: bool,
    has_reads: bool,
    has_pokes: bool,
    reapply: bool,
    cmp40hx_gen3: bool,
    prom_bit: bool,
    fuserows: bool,
    bar1_scan: bool,
    bar1_scan_write: bool,
    fuse_window: bool,
    fuse_json: bool,
    safeboot: bool,
    dry: bool,
    inv_only: bool,
) -> Result<(), &'static str> {
    if !raw_watch {
        return Ok(());
    }
    if raw_io {
        return Err("--raw-watch cannot be combined with --raw-io");
    }
    if !has_reads {
        return Err("--raw-watch requires at least one --read-offset");
    }
    if has_pokes
        || reapply
        || cmp40hx_gen3
        || prom_bit
        || fuserows
        || bar1_scan
        || bar1_scan_write
        || fuse_window
        || fuse_json
        || safeboot
        || dry
        || inv_only
    {
        return Err("--raw-watch is read-only standalone: only --read-offset, --select and --timing may accompany it");
    }
    Ok(())
}

/// Fast capability gate shared by the full probe and the raw-io fast path:
/// deploying the driver needs SC_MANAGER_CREATE_SERVICE access, and this is
/// the very call deploy_driver() makes. A borrowing PMXDRV-class device needs
/// no SCM access.
///
/// Returns the opened handle when a device is already running so ensure_pmx()
/// can use it directly: pmxdrv creates the device with Exclusive=1, and
/// opening/closing it here and reopening a moment later in ensure_pmx() can
/// fail the second open. The ThrottleStop build never uses the pmxdrv
/// transport, so it only performs the SCM admin gate and returns None.
fn require_admin_or_borrowed() -> Result<Option<PmxDrv>, i32> {
    #[cfg(not(feature = "throttlestop"))]
    if let Some(d) = PmxDrv::try_open() {
        return Ok(Some(d));
    }
    let mgr = unsafe { win::OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CREATE_SERVICE) };
    if mgr.is_null() {
        eprintln!(
            "OpenSCManager failed (admin required): win32 {} - re-run from an elevated prompt",
            last_err()
        );
        return Err(2);
    }
    unsafe {
        win::CloseServiceHandle(mgr);
    }
    Ok(None)
}

fn run() -> i32 {
    let mut reapply = false;
    let mut cmp40hx_gen3 = false;
    let mut raw_io = false;
    let mut raw_watch_ms: Option<u64> = None;
    let mut ovr_race = false;
    let mut ovr_tuning_given = false;
    let mut ovr_gpc: Vec<usize> = Vec::new();
    let mut ovr_all_rec = false;
    let mut ovr_all_cards = false;
    let mut ovr_mask: Option<u32> = None;
    let mut ovr_drop_ms: Option<u64> = None;
    let mut ovr_restore_ms: Option<u64> = None;
    let mut ovr_hold_ms: Option<u64> = None;
    let mut ovr_sync_wpr = false;
    let mut ovr_sync_offset: Option<u32> = None;
    let mut ovr_sync_value: Option<u32> = None;
    let mut ovr_sync_lock_mask: Option<u32> = None;
    let mut ovr_sync_timeout_ms: Option<u64> = None;
    let mut ovr_trigger_cmd: Option<String> = None;
    let mut prom_bit = false;
    let mut bar1_scan = false;
    let mut bar1_scan_write_flag = false;
    let mut pokes: Vec<(u32, u32)> = Vec::new();
    let mut poke_off: Option<u32> = None;
    let mut read_offsets: Vec<u32> = Vec::new();
    let mut dry = false;
    let mut inv_only = false;
    let mut sb_arm = false;
    let mut sb_disarm = false;
    let mut fuserows: Option<Option<(u32, u32)>> = None;
    let mut fuse_base: Option<u32> = None;
    let mut fuse_window = false;
    let mut fuse_json: Option<String> = None;
    // 0.8.21: the RIR macro read is default-on with --fuserows (owner
    // decision 2026-11-30 - "no gate").  --no-rir opts out; the old
    // --rir/--rir-force spellings remain accepted for existing scripts.
    let mut rir = true;
    let mut select: Option<String> = None;
    let mut args = std::env::args().skip(1);
    if std::env::var_os("SSDIAG_TIMING").is_some() {
        TIMING.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    while let Some(a) = args.next() {
        match a.as_str() {
            "--reapply" => reapply = true,
            "--cmp40hx-gen3" => cmp40hx_gen3 = true,
            "--raw-io" => raw_io = true,
            "--raw-watch" => {
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--raw-watch requires a duration in milliseconds, e.g. --raw-watch 5000");
                    std::process::exit(2);
                });
                match v.parse::<u64>() {
                    Ok(ms) if (1..=60000).contains(&ms) => raw_watch_ms = Some(ms),
                    _ => {
                        eprintln!("bad --raw-watch {v:?}; need milliseconds 1..=60000");
                        std::process::exit(2);
                    }
                }
            }
            other if other.starts_with("--raw-watch=") => {
                let v = &other["--raw-watch=".len()..];
                match v.parse::<u64>() {
                    Ok(ms) if (1..=60000).contains(&ms) => raw_watch_ms = Some(ms),
                    _ => {
                        eprintln!("bad --raw-watch {v:?}; need milliseconds 1..=60000");
                        std::process::exit(2);
                    }
                }
            }
            "--ovr-race" => ovr_race = true,
            "--gpc" => {
                ovr_tuning_given = true;
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--gpc requires a GPC index (e.g. --gpc 1)");
                    std::process::exit(2);
                });
                match parse_dec_or_hex_u64(&v) {
                    Some(n) if n < OVR_GPC_MAX as u64 => {
                        let g = n as usize;
                        if ovr_gpc.contains(&g) {
                            eprintln!("duplicate --gpc {g}");
                            std::process::exit(2);
                        }
                        ovr_gpc.push(g);
                    }
                    _ => {
                        eprintln!("bad --gpc {v:?}; need 0..={}", OVR_GPC_MAX - 1);
                        std::process::exit(2);
                    }
                }
            }
            "--all-rec" => {
                ovr_tuning_given = true;
                ovr_all_rec = true;
            }
            "--all-cards" => {
                ovr_tuning_given = true;
                ovr_all_cards = true;
            }
            "--ovr-mask" => {
                ovr_tuning_given = true;
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--ovr-mask requires a hex TPC mask (e.g. --ovr-mask 0x1)");
                    std::process::exit(2);
                });
                match parse_hex_u32(&v) {
                    Some(m) => ovr_mask = Some(m),
                    None => {
                        eprintln!("bad --ovr-mask {v:?}; need a 32-bit hex value");
                        std::process::exit(2);
                    }
                }
            }
            "--drop-ms" => {
                ovr_tuning_given = true;
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--drop-ms requires milliseconds (0..=60000)");
                    std::process::exit(2);
                });
                match v.parse::<u64>() {
                    Ok(ms) if ms <= 60000 => ovr_drop_ms = Some(ms),
                    _ => {
                        eprintln!("bad --drop-ms {v:?}; need milliseconds 0..=60000");
                        std::process::exit(2);
                    }
                }
            }
            "--restore-ms" => {
                ovr_tuning_given = true;
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--restore-ms requires milliseconds (0..=60000)");
                    std::process::exit(2);
                });
                match v.parse::<u64>() {
                    Ok(ms) if ms <= 60000 => ovr_restore_ms = Some(ms),
                    _ => {
                        eprintln!("bad --restore-ms {v:?}; need milliseconds 0..=60000");
                        std::process::exit(2);
                    }
                }
            }
            "--hold-ms" => {
                ovr_tuning_given = true;
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--hold-ms requires milliseconds (1..=60000)");
                    std::process::exit(2);
                });
                match v.parse::<u64>() {
                    Ok(ms) if (1..=60000).contains(&ms) => ovr_hold_ms = Some(ms),
                    _ => {
                        eprintln!("bad --hold-ms {v:?}; need milliseconds 1..=60000");
                        std::process::exit(2);
                    }
                }
            }
            "--sync-wpr" => {
                ovr_tuning_given = true;
                ovr_sync_wpr = true;
            }
            "--sync-offset" => {
                ovr_tuning_given = true;
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--sync-offset requires a hex BAR0 offset (e.g. 0x1fa814)");
                    std::process::exit(2);
                });
                match parse_hex_u32(&v) {
                    Some(o) if o < 0x0100_0000 => ovr_sync_offset = Some(o),
                    _ => {
                        eprintln!("bad --sync-offset {v:?}; need a BAR0-relative hex offset inside the 16 MiB aperture");
                        std::process::exit(2);
                    }
                }
            }
            "--sync-value" => {
                ovr_tuning_given = true;
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--sync-value requires a hex 32-bit value (e.g. 0x08000800)");
                    std::process::exit(2);
                });
                match parse_hex_u32(&v) {
                    Some(val) => ovr_sync_value = Some(val),
                    None => {
                        eprintln!("bad --sync-value {v:?}; need a 32-bit hex value");
                        std::process::exit(2);
                    }
                }
            }
            "--sync-lock-mask" => {
                ovr_tuning_given = true;
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--sync-lock-mask requires a hex mask (e.g. 0x80)");
                    std::process::exit(2);
                });
                match parse_hex_u32(&v) {
                    Some(m) if m != 0 => ovr_sync_lock_mask = Some(m),
                    _ => {
                        eprintln!("bad --sync-lock-mask {v:?}; need a nonzero 32-bit hex mask");
                        std::process::exit(2);
                    }
                }
            }
            "--sync-timeout-ms" => {
                ovr_tuning_given = true;
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--sync-timeout-ms requires milliseconds (100..=60000)");
                    std::process::exit(2);
                });
                match v.parse::<u64>() {
                    Ok(ms) if (100..=60000).contains(&ms) => ovr_sync_timeout_ms = Some(ms),
                    _ => {
                        eprintln!("bad --sync-timeout-ms {v:?}; need milliseconds 100..=60000");
                        std::process::exit(2);
                    }
                }
            }
            "--trigger-cmd" => {
                ovr_tuning_given = true;
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--trigger-cmd requires a shell command");
                    std::process::exit(2);
                });
                if v.trim().is_empty() {
                    eprintln!("--trigger-cmd must not be empty");
                    std::process::exit(2);
                }
                ovr_trigger_cmd = Some(v);
            }
            "--pipeline-check" => {
                eprintln!("--pipeline-check was removed: the one-shot pipeline check is now part of the default ssdiag output (no flag needed; the old =N target assertion is gone)");
                return 2;
            }
            other if other.starts_with("--pipeline-check=") => {
                eprintln!("--pipeline-check was removed: the one-shot pipeline check is now part of the default ssdiag output (no flag needed; the old =N target assertion is gone)");
                return 2;
            }
            "--prom-bit" => prom_bit = true,
            "--bar1-scan" => bar1_scan = true,
            "--bar1-scan-write" => bar1_scan_write_flag = true,
            "--platform-window" => {
                eprintln!("--platform-window was removed in v0.8.31: the Stage A platform window block is now part of the default output (no flag needed)");
                return 2;
            }
            "--target-offset" => {
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--target-offset requires a hex BAR0 offset, e.g. --target-offset 0x409664");
                    std::process::exit(2);
                });
                match u32::from_str_radix(v.trim_start_matches("0x").trim_start_matches("0X"), 16) {
                    Ok(b) if b < 0x0100_0000 => poke_off = Some(b),
                    _ => {
                        eprintln!("bad --target-offset {v:?}; need a BAR0-relative hex offset inside the 16 MiB aperture");
                        std::process::exit(2);
                    }
                }
            }
            "--value" => {
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--value requires a hex 32-bit value, e.g. --value 0x88888888");
                    std::process::exit(2);
                });
                let val = match u32::from_str_radix(v.trim_start_matches("0x").trim_start_matches("0X"), 16) {
                    Ok(x) => x,
                    Err(_) => {
                        eprintln!("bad --value {v:?}; need a hex 32-bit value");
                        std::process::exit(2);
                    }
                };
                match poke_off.take() {
                    Some(off) => pokes.push((off, val)),
                    None => {
                        eprintln!("--value without a preceding --target-offset");
                        std::process::exit(2);
                    }
                }
            }
            "--read-offset" => {
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--read-offset requires a hex BAR0 offset, e.g. --read-offset 0x8e114, or a range --read-offset 0x8e110-0x8e140");
                    std::process::exit(2);
                });
                if let Some((a, b)) = v.split_once('-') {
                    // range form A-B: inclusive, 32-bit word step, capped
                    let pa = u32::from_str_radix(a.trim_start_matches("0x").trim_start_matches("0X"), 16);
                    let pb = u32::from_str_radix(b.trim_start_matches("0x").trim_start_matches("0X"), 16);
                    match (pa, pb) {
                        (Ok(lo), Ok(hi)) if lo < 0x0100_0000 && hi < 0x0100_0000 && lo <= hi => {
                            let n = ((hi - lo) / 4 + 1) as usize;
                            if n > 512 {
                                eprintln!("--read-offset range {v:?} spans {n} words; cap is 512");
                                std::process::exit(2);
                            }
                            let mut off = lo;
                            while off <= hi {
                                read_offsets.push(off);
                                off += 4;
                            }
                        }
                        _ => {
                            eprintln!("bad --read-offset range {v:?}; need hex A-B with A<=B inside the 16 MiB aperture");
                            std::process::exit(2);
                        }
                    }
                } else {
                    match u32::from_str_radix(v.trim_start_matches("0x").trim_start_matches("0X"), 16) {
                        Ok(b) if b < 0x0100_0000 => read_offsets.push(b),
                        _ => {
                            eprintln!("bad --read-offset {v:?}; need a BAR0-relative hex offset inside the 16 MiB aperture");
                            std::process::exit(2);
                        }
                    }
                }
            }
            "--fusebase" => {
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--fusebase requires a hex offset, e.g. --fusebase 0x21000");
                    std::process::exit(2);
                });
                match u32::from_str_radix(v.trim_start_matches("0x").trim_start_matches("0X"), 16) {
                    Ok(b) if b > 0 && b + 0x100 < 0x0100_0000 => fuse_base = Some(b),
                    _ => {
                        eprintln!("bad --fusebase {v:?}; need a BAR0-relative hex offset inside the 16 MiB aperture");
                        std::process::exit(2);
                    }
                }
            }
            "--fuserows" => fuserows = Some(None),
            "--fuse-window" => fuse_window = true,
            "--fuse-json" => {
                let v = args.next().unwrap_or_else(|| {
                    eprintln!("--fuse-json requires an output path, e.g. --fuse-json card.json");
                    std::process::exit(2);
                });
                if v.is_empty() {
                    eprintln!("--fuse-json path must not be empty");
                    std::process::exit(2);
                }
                fuse_json = Some(v);
            }
            other if other.starts_with("--fuse-json=") => {
                let v = &other["--fuse-json=".len()..];
                if v.is_empty() {
                    eprintln!("--fuse-json path must not be empty");
                    std::process::exit(2);
                }
                fuse_json = Some(v.to_string());
            }
            // No-ops kept for old invocations: RIR is now default-on.
            "--rir" | "--rir-force" => {}
            "--no-rir" => rir = false,
            other if other.starts_with("--fuserows=") => {
                let spec = &other["--fuserows=".len()..];
                match parse_row_range(spec) {
                    Some(r) => fuserows = Some(Some(r)),
                    None => {
                        eprintln!("bad range {spec:?}; use A-B, hex or decimal (e.g. --fuserows=0x2ff-0x33f)");
                        std::process::exit(2);
                    }
                }
            }
            "--safeboot-arm" => sb_arm = true,
            "--safeboot-disarm" => sb_disarm = true,
            "--timing" => TIMING.store(true, std::sync::atomic::Ordering::Relaxed),
            "--help" | "-h" => {
                print!(
                    "{}",
                    help_render(&format!(
                        r#"ssdiag {ver} - in-OS NVIDIA register diagnosis + separate-lock re-apply

USAGE:
  ssdiag [--reapply] [--prom-bit] [--target-offset A --value V ...] [--select <substr>]
         [--safeboot-arm|--safeboot-disarm]
  ssdiag --raw-io [--read-offset A] [--target-offset A --value V ...] [--select <substr>]
  ssdiag --ovr-race --drop-ms D --restore-ms R [--gpc N ... | --all-rec] [--all-cards] [--select <substr>]
  ssdiag --ovr-race --sync-wpr [--drop-ms 90] [--restore-ms 1] [--gpc N ... | --all-rec] [--all-cards] [--select <substr>]
  ssdiag --fuserows[=A-B] [--fuse-window] [--fuse-json <path>] [--select <substr>]
  ssdiag --cmp40hx-gen3 [--select <substr>]

OPTIONS:
  --reapply        per card with an OPEN FEAT gate: write SS0=0x88888888, SS1=0x8 and verify by
                   read-back (separate-lock method - restores an unlock the driver re-derived,
                   no reboot)
  --cmp40hx-gen3   CMP 40HX (10de:1f0b, TU106) OS-side PCIe Gen3 activation, opt-in and
                   10de:1f0b-only (other cards refused, zero writes). Runs in user mode BEFORE
                   any pmxdrv/probe path: loads no driver, maps no BAR0, performs NO BAR0/fuse
                   writes, edits no ESP and creates no tasks. Administrator required.
                   After the pre-driver EFI cmp_gen3 stage unlocked the volatile fuse-shadow
                   state this boot: (1) writes RMPcieLinkSpeed=0x5 to the adapter's validated
                   Control\Class key and reads it back (MatchingDeviceId must name 10de:1f0b;
                   only that key is touched), (2) issues NV2080_CTRL_CMD_BUS_SET_PCIE_SPEED
                   (0x20801805) speed 2 then 3 through the loaded nvlddmkm.sys via
                   \\.\NvAdminDevice (D3DKMTEscape fallback), matching the CMP 40HX by RM IDs
                   (NV2080_CTRL_CMD_BUS_GET_PCI_INFO devID 0x1f0b10de), retrying transient RM
                   statuses, and prints the before/after link speed and width read-backs.
                   The EFI fuse-shadow unlock remains volatile per boot - rerun the EFI stage
                   each boot; this command cannot substitute for it on a normal boot.
                   Standalone: only --select may be combined with it
  --prom-bit       READ-ONLY per card: read BAR0+0x300000 (1 MiB NV_PROM) and walk PCI ROM
                   headers -> BIT -> token 0x70 v2 ucode table; prints structural metadata only
                   (app/target IDs, descriptor version/size/enc bit2, stored_size, empty/OOB
                   counts; no firmware byte dumps). Runs on ANY NVIDIA-class die (the PROM walk
                   does not depend on the FEAT cluster, so it also fires on unknown/unmapped-
                   family dies). Cannot be combined with --reapply, --target-offset/--value,
                   or --fuserows
  --target-offset A --value V
                   ARBITRARY WRITE MODE, repeatable pairs (executed in order, per selected card):
                   write V to BAR0 offset A, read back and print. Works while the NVIDIA driver
                   is failed/unbound - the pmxdrv transport is independent of nvlddmkm. A wrong
                   offset can hang the box (recovery = hard reset; the unlock state survives
                   reboots, rail-off clears it). On multi-GPU boxes pass --select or the writes
                   hit every card
  --read-offset A  READ-ONLY probe, repeatable: read BAR0 offset A and print. Range form A-B
                   also accepted (inclusive, 32-bit word step, cap 512, e.g. 0x8e110-0x8e140).
                   Same transport/risks class as --target-offset minus the write (reads at
                   parked/gated offsets return badf poison, never hangs)
  --raw-io         TIMING-SENSITIVE FAST PATH: standalone with --target-offset/--value and/or
                   --read-offset (plus --select/--timing). Skips inventory, platform gates,
                   the full register dump and the one-shot pipeline poll; maps the transport/
                   BAR0 once and executes only the requested raw writes/reads with buffered
                   output. Every write keeps its own read-back; PMC_BOOT_0 is checked once
                   before entering the sequence (no blind writes). Not combinable with
                   --reapply/--prom-bit/--fuserows/--bar1-*/--fuse-*/--safeboot-*/--dry-run/
                   --inventory/--cmp40hx-gen3
  --raw-watch <ms> READ-ONLY timeline probe (standalone with --read-offset and optional
                   --select/--timing): maps BAR0 once and polls the requested offsets,
                   printing every value change with an elapsed-ms timestamp for the given
                   duration. No writes; used to observe restart-device / driver-init timelines
                   without the full diagnostic dump
  --ovr-race       TIMED WRITE MODE (Ada AD10x, issue #237): 3-phase GPC_OVR sandwich around
                   a driver probe. Phase 1 sets OVR=RECONF&~OVR (read-back verified) so
                   OBJGRMGR/OBJGR caches the expanded TPC topology; Phase 2 drops OVR=0 so
                   signed SEC2 AHESASC sees stock topology; Phase 3 restores OVR=target before
                   OBJGR loads FECS/GPCCS. Requires the loader to have left RECONFIG_PLM
                   (0x8200d8) OPEN. Writes are read-back verified; PMC_BOOT_0/STATUS checked
                   at every phase. Windows workflow: if the card is live, the tool first
                   disables it at stock OVR=0 with pnputil /disable-device "<instance>" and
                   waits for CM_PROB_DISABLED. BAR0 stays mapped while disabled only when
                   the display path is active / the platform does not teardown the device
                   (AD103 #237); headless or unconnected hybrid/OCuLink/eGPU setups may
                   clear MEM decode / power-gate the link and read all-ones after PnP
                   disable (#409/#429) - bar0_alive/PMC_BOOT_0 refuses before Phase 1.
                   An already disabled card is used directly. Touching OVR while the driver
                   is live causes a TPC-topology mismatch freeze (AD103 #237), so a live
                   card is never armed.
                   The default trigger is pnputil /enable-device <instance>; --trigger-cmd
                   overrides only the trigger command (auto-disable still applies when needed).
                   Trigger/disable/reenable pnputil output is saved to
                   %TEMP%\ssdiag-ovr-{{trigger,disable,reenable}}-<pid>-<n>.log and the trigger
                   log path/tail is printed. The timing loop polls the trigger child for its
                   real exit time/code and polls the card PnP state for transitions; a trigger
                   that exits nonzero, or exits 0 with error text while the device is still
                   CM_PROB_DISABLED (e.g. pnputil "Access is denied."), aborts the race early
                   with that log path instead of reporting a misleading WPR timeout.
                   Blind mode: --drop-ms D --restore-ms R
                   (both absolute from trigger spawn) or --hold-ms H. Automatic timing:
                   --sync-wpr on Windows defaults to WPR_ALLOW_WRITE (0x1fa818), whose
                   0x08000800 -> 0x08000880 transition is ~111.7ms before WPR1 lock in Legacy
                   mode (READ goes 0x0e00 -> 0x0e80 and never hits 0x08000800); drops OVR at
                   T_gsp+--drop-ms (default 90ms with this anchor) and restores at WPR1 lock
                   (lock bit 0x80) +--restore-ms (default 1ms). Explicit --sync-offset
                   0x1fa814 selects the GSP-RM READ+WRITE pair (both must match 0x08000800,
                   rejecting the READ=0x0e00 transient) with a 335ms drop default. Multiple
                   plain [REC] GPCs are sandwiched together by default (e.g. AD102
                   GPC1+GPC2); use repeatable --gpc N to select an explicit subset. Whole-GPC
                   disabled rows, DEF/CP-protected TPCs, OPT/CTRL overlaps and unreadable/
                   protection-unmapped slots are excluded. Standalone (only --select/--all-cards/
                   --timing tuning flags); raises process/thread priority for the race.
                   With --all-cards every matching card is processed sequentially in one
                   invocation: all targets must pass read-only preflight before any BAR0
                   write; each card then runs its own disable/arm/enable/race/verify
                   transaction. On the first failure the batch stops, remaining cards are
                   skipped, and earlier successful cards remain unlocked (no same-session
                   retry). Discovery order is used; run headless or narrow with --select
                   when a target card drives the primary display
  --gpc <N>        with --ovr-race: target GPC index 0..=11; repeatable to sandwich several
                   explicit GPCs. Without --gpc the default selects every GPC whose plain
                   stock RECONF cut matches STATUS=OPT|(RECONF&~OVR)|CTRL while excluding
                   DEF/CP-protected bits and whole-GPC-disabled rows
  --all-rec        with --ovr-race: explicit compatibility spelling for the default all-plain-
                   RECONF-GPC selection (i.e. AD102 GPC1+GPC2 on 4090, multi-cut AD104 4070S);
                   mutually exclusive with --gpc
  --all-cards      with --ovr-race: process every card matching --select (or all discovered
                   NVIDIA GPU functions without --select) sequentially in one invocation.
                   Each card gets its own read-only preflight, plan, PnP disable/enable,
                   WPR race and result; any preflight failure refuses the whole batch before
                   any BAR0 write. Without --all-cards multi-GPU still requires --select and
                   exactly one matching card
  --ovr-mask <hex> with --ovr-race: TPC bits to toggle (subset of each target GPC's RECONF);
                   default = that GPC's RECONF
  --drop-ms <ms>   with --ovr-race: blind = delay from trigger spawn to OVR=0 write;
                   --sync-wpr = delay after T_gsp (default 90ms with the default Windows
                   Legacy WPR_ALLOW_WRITE anchor; 335ms with --sync-offset 0x1fa814 / GSP-RM)
  --restore-ms <ms> with --ovr-race: blind = absolute delay from trigger spawn to OVR=target
                   restore (must be > --drop-ms); --sync-wpr = delay after WPR1 lock (default 1ms)
  --hold-ms <ms>   blind only: hold OVR=0 for <ms> after the drop (restore at D+H)
  --sync-wpr       use WPR_ALLOW_WRITE transitions as the automatic probe timing anchor by
                   default (Windows Legacy: 0x08000800 -> 0x08000880), or the READ+WRITE pair
                   with --sync-offset 0x1fa814 (both must match; GSP-RM), instead of blind
                   fixed delays
  --sync-offset <hex> default 0x1fa818 (WPR_ALLOW_WRITE, Windows Legacy clean anchor);
                   passing 0x1fa814 (WPR_ALLOW_READ) also polls the adjacent 0x1fa818 and
                   requires BOTH registers to match the T_gsp marker (GSP-RM pair)
  --sync-value <hex>  default 0x08000800 (T_gsp marker; also matches observed WPR2-nibble
                   variant 0x08000f00 at the default; custom values are exact)
  --sync-lock-mask <hex> default 0x80 (WPR1 lock bit added on top of --sync-value bits:
                   0x08000880 or 0x08000f80 observed, 0x08000080/0x08000e00 rejected)
  --sync-timeout-ms <ms> default 15000 (T_gsp/lock timeout from trigger spawn)
  --trigger-cmd <cmd> override the default Windows pnputil /enable-device <instance>
                   trigger with a cmd.exe /C command (e.g. a batch file); a live card is
                   still auto-disabled at stock OVR=0 before Phase 1. With --all-cards the
                   custom command must be a per-card template containing {{instance}} or {{id}}
                   (replaced by the current PnP device instance; quote it in the command,
                   e.g. 'pnputil /enable-device "{{instance}}"')
  --bar1-scan      READ-ONLY: measure the real usable BAR1 - config control 0xBC0 (hardware
                   aperture) vs the 0xff-saturation boundary of the decoded region (16 dwords
                   read at 15 offsets from 256 MiB to 31 GiB through mapped BAR1 windows).
                   Answers whether the hardware aperture matches what the driver believes,
                   after loader-side ReBAR writes + hibernate resumes
  --bar1-scan-write LIVE-GPU write-differentiate (corrupts <=16 bytes of driver VRAM for
                   microseconds, restore-verified): flips one dword at 4 offsets
                   (+1G/+8G/+16G/+31G, page-middles) and compares the flipped values across
                   points - distinct values = independent decoded storage, shared value =
                   aliased window. Recovery on fault = disable-enable/reboot
  --fuserows[=A-B] WRITE MODE per card: physical fuse-row capture via the guarded ga100-ff-tools
                   read_rows protocol (FUSEADDR row select + FUSECTRL CMD_READ only, latch
                   checks, two passes, original address restored+verified). Range A-B accepts
                   hex/decimal; default = whole IFF row domain. Guard failures abort with zero
                   writes (#237 round 6). Hopper: only owner-approved H100 GH100 (10de:2330)
                   with FUSECTRL_PLM bit4=1; H200 (10de:2335) and closed-PLM cards refuse
  --fusebase <hex> controller block base override (default: family-auto - Turing 0x21000,
                   GA10x+/Ada 0x820000; same block layout). Turing runs degraded: CRC_STATUS
                   unreadable at PL0 (CRC guard off, announced) and IFF unreadable (explicit
                   --fuserows=A-B required, capped at 512 rows)
  --rir            default-on since 0.8.21 (kept as a no-op spelling): the 8-row RIR repair
                   macro is read automatically with --fuserows via DEBUGCTRL.RWL, then the 16
                   slots decoded. Saves/restores DEBUGCTRL and FUSEADDR, verifies both; skipped
                   after an aborted/disagreeing row dump
  --no-rir         opt out of the default RIR read (keeps --fuserows purely on the row-dump
                   write set)
  --rir-force      no-op since 0.8.21 (the die gate was removed by owner decision; latch/restore
                   checks still guard every row)
  --fuse-window    READ-ONLY: sweep 0x820000..0x825fff (Turing 0x21000..0x26ffc; Pascal
                   0x21000..0x21f54, skipping write-only FUSEWDATA) and print contiguous
                   nonzero runs (the full fuse/FEAT aperture net for words the named
                   tables do not know). Badf words are kept and bucket-counted; zero gaps
                   are represented by run headers
  --fuse-json <p>  write one JSON object per selected card (schema nvuu-ssdiag-fuse/1: die,
                   device id, PDI, row hash, rows, optional window sweep). Multi-GPU runs insert
                   -gpuN before the extension. Raw rows may be device-unique
  --select <s>     only cards whose DeviceID contains <s> (multi-GPU; with --all-cards
                   selects every matching card); also accepts
                   vendor:device shorthand such as 10de:2704
  --safeboot-arm   stage the probe driver for Safe Mode: hash-checked copy to %ProgramData%,
                   persistent service, and SafeBoot Minimal+Network whitelist entries (elevated,
                   NORMAL mode; includes a start/stop proof round). Undo: --safeboot-disarm
  --safeboot-disarm  remove that staging completely (SafeBoot keys, service, persistent copy) -
                   run elevated in NORMAL mode
  --dry-run        print the platform gates + discovered cards, load nothing
  --inventory      print the unelevated read-only hardware inventory block (OS, CPU, board,
                   BIOS, chassis, RAM slots/speeds, disks and partitions, other PCI devices,
                   per-GPU driver / VBIOS / family verdict + advisories) and exit - the block
                   the issue templates ask for; no admin, no driver, no writes. Works without
                   an NVIDIA GPU too: the block then carries the system facts alone (GPU: none)
  --help           this text

WHAT IT DOES:
  1. discovers every NVIDIA Display-class GPU and its MMIO ranges from the OS itself
     (assignments change every boot - stale addresses are refused)
  2. wakes GC6/GCOFF-parked GPUs via the driver's own NVAPI GC6Control (on demand: only when a
     card reads degenerate)
  3. per-GPU register dump, badf-bucketed and colored:
       - core/debug block: PMC_BOOT_0, PSTRAPS (decoded BAR1/BAR0/BAR3 sizes), FB_SIZE_MIB,
         GFW PLM/scratch, BSI_SCRATCH15, VGA workspace, WPR2 lo/hi, MMU PLM + lock window,
         GSP/SEC2 CPUCTL + mailboxes + EXCI, fuse rows
       - FEAT clusters of all mapped families (Turing 0x4096xx incl. READOUT, Ampere/Ada/
         Blackwell 0x823xxx). On Blackwell the block reads fine but the transaction cannot
         run: the fuse selectors, override master switch and the non-contiguous READOUT_1
         fields are printed with the Blackwell rate-law caveat (issue #168)
       - Ada four-write targets (WPR/WPR_CFG/FBPA PLMs), AD10x 64G-BAR1 line (CYA/CFG/XVE/
         BAR1 cap), 26-register PLM survey, Ampere FEAT sweep
       - pcie/gen2 probe union (field round 3): XVE link block + policy registers
         (0x8808x/0x8841c/0x886xx/0x8872c/0x8c040/0x8c1c0/0x8c2c0), XVE PLMs, XP3G override
         block + PLMs, fuse/OPT wall (OPT_GEN23/GEN3/MAGIC, OPT_GPC_DISABLE), GA100 PR#55 SM
         banks, AD102 L2 mask layer - read-only existence evidence per die
       - config-space link caps: LnkCap/LnkSta/LnkCap2/LnkCtl2 decoded (LnkSta is the only
         trustworthy link-speed criterion)
       - POWER: card and upstream root-port PMCSR / D-state - the register-side witness of the
         platform _PR3/_OFF rail path
       - POWER: CM_POWER_DATA system-state -> device-state map (Device Manager "Power data":
         capabilities + S0..S5 -> D0..D3; S3->D3 / S4->D3 on a desktop dGPU)
       - POWER: RTD3 policy - the per-adapter EnableRuntimePowerManagement driver-key DWORD
         (0 = the driver will not park this card)
       - PLATFORM (default, read-only; old --platform-window flag removed in 0.8.31): the
         Stage A in-OS mirror - parent-chain ECAM bridge windows, PCI devnode occupancy,
         static DSDT _CRS template hint (no AML eval), ReBAR ceiling via the shared reswin
         planner, and per-card PLATFORM-REBAR advice (usable FB probe, needs/can_rebar,
         in-place/move/expand + rebar_realloc hint, recommend_auto, manual `rebar = s/a`)
  4. one-shot pipeline check (default, read-only; old --pipeline-check flag removed): Turing
     prints PASS/FAIL for FEAT SS unlock, all 8 PLM gates (Gen3 + FLOORSWEEP + 3 PMGR),
     reverse TPC fuse shadow (EN_SW_OVERRIDE=1), die layout and the GPC x TPC block matrix
     (OFF/DEF separated). Ampere/Ada (30/40 series) prints FEAT SS state, fuse controller/
     PLM reads, die layout from PMC_BOOT_0, the GPC x TPC matrix and an experimentability
     summary. Both print the live ReBAR BAR1 aperture via ECAM; writes nothing.
  5. unlock verdict: FEAT SS0/SS1 == 0x88888888/0x8 => UNLOCKED (field-proven to persist in
     Windows on the Turing relock chain)

FAMILIES: maxwell..rubin recognized (incl. the GA10x 0xb7xx00a1 BOOT_0 quirk); FEAT verdict
where the cluster is mapped (Turing/Ampere/Ada/Blackwell). Blackwell GB20x maps to the same
0x823xxx bank, but only for reads: there is no GB20x SEC2 booter, so no transaction runs on it.

DRIVER: {driver}

COLORS: auto on real consoles (VT), pipes/NO_COLOR degrade to plain, SSDIAG_COLOR=force pins on.
"#,
                        ver = env!("CARGO_PKG_VERSION"),
                        driver = DRIVER_HELP
                    ))
                );
                std::process::exit(0);
            }
            "--dry-run" => {
                dry = true;
            }
            "--inventory" => {
                inv_only = true;
            }
            "--select" => {
                select = Some(args.next().unwrap_or_else(|| {
                    eprintln!("--select needs a DeviceID substring (e.g. 1F07 or 4&38d5f52c)");
                    std::process::exit(2);
                }));
            }
            "--bar0" => {
                eprintln!("--bar0 was removed in v0.3: physical assignments change every boot, so                            the tool discovers each GPU's ranges from the OS itself. Use --select                            to narrow multi-GPU systems.");
                std::process::exit(2);
            }
            other => {
                eprintln!("unknown arg {other:?}; usage: ssdiag [--reapply] [--prom-bit] [--select <substr>] [--fuserows[=A-B]]");
                eprintln!("unknown arg {other:?}; usage: ssdiag [--reapply] [--target-offset A --value V ...] [--select <substr>] [--fuserows[=A-B]]");
                return 2;
            }
        }
    }
    if poke_off.is_some() {
        eprintln!("--target-offset without a following --value (each offset needs exactly one value)");
        return 2;
    }
    // RIR is default-on and only ever runs inside the --fuserows path, so a
    // plain read-only invocation never touches the fuse controller.
    read_offsets.sort_unstable();
    read_offsets.dedup();

    if let Err(msg) = validate_prom_bit_flags(
        prom_bit,
        reapply,
        fuserows.is_some(),
        !pokes.is_empty(),
        bar1_scan_write_flag,
    ) {
        eprintln!("{msg}");
        return 2;
    }
    if let Err(msg) = validate_cmp40hx_gen3_flags(
        cmp40hx_gen3,
        prom_bit,
        reapply,
        fuserows.is_some(),
        !pokes.is_empty(),
        bar1_scan_write_flag,
        dry,
        inv_only,
        !read_offsets.is_empty(),
        bar1_scan,
        fuse_window,
        fuse_json.is_some(),
        sb_arm || sb_disarm,
    ) {
        eprintln!("{msg}");
        return 2;
    }

    if let Err(msg) = validate_raw_io_flags(
        raw_io,
        !pokes.is_empty(),
        !read_offsets.is_empty(),
        reapply,
        cmp40hx_gen3,
        prom_bit,
        fuserows.is_some(),
        bar1_scan,
        bar1_scan_write_flag,
        fuse_window,
        fuse_json.is_some(),
        sb_arm || sb_disarm,
        dry,
        inv_only,
    ) {
        eprintln!("{msg}");
        return 2;
    }

    if let Err(msg) = validate_raw_watch_flags(
        raw_watch_ms.is_some(),
        raw_io,
        !read_offsets.is_empty(),
        !pokes.is_empty(),
        reapply,
        cmp40hx_gen3,
        prom_bit,
        fuserows.is_some(),
        bar1_scan,
        bar1_scan_write_flag,
        fuse_window,
        fuse_json.is_some(),
        sb_arm || sb_disarm,
        dry,
        inv_only,
    ) {
        eprintln!("{msg}");
        return 2;
    }

    let ovr_has_conflict = !pokes.is_empty()
        || !read_offsets.is_empty()
        || reapply
        || cmp40hx_gen3
        || prom_bit
        || fuserows.is_some()
        || bar1_scan
        || bar1_scan_write_flag
        || fuse_window
        || fuse_json.is_some()
        || sb_arm
        || sb_disarm
        || dry
        || inv_only
        || raw_io
        || raw_watch_ms.is_some();
    if ovr_all_rec && !ovr_gpc.is_empty() {
        eprintln!("--all-rec and --gpc are mutually exclusive");
        return 2;
    }
    let ovr_sync_offset_eff = ovr_sync_offset.unwrap_or_else(default_ovr_sync_offset);
    let ovr_default_drop_ms = default_ovr_sync_drop_ms(ovr_sync_offset_eff);
    let ovr_timing = match validate_ovr_race_flags(
        ovr_race,
        ovr_tuning_given,
        ovr_has_conflict,
        ovr_sync_wpr,
        ovr_drop_ms,
        ovr_restore_ms,
        ovr_hold_ms,
        ovr_default_drop_ms,
    ) {
        Ok(t) => t,
        Err(msg) => {
            eprintln!("{msg}");
            return 2;
        }
    };

    // CMP 40HX OS-side Gen3 activation is a standalone user-mode path:
    // PnP identity gate + RMPcieLinkSpeed registry policy + RM speed request
    // through the loaded nvlddmkm.sys. It never maps BAR0, never loads
    // pmxdrv, and never touches the ESP/tasks/third-party drivers.
    if cmp40hx_gen3 {
        return cmp_gen3::run_standalone(select.as_deref());
    }

    // safe-mode staging commands run before every other path - they touch
    // only the SCM and the SafeBoot whitelist, never the probe itself
    if sb_arm {
        return safeboot_arm();
    }
    if sb_disarm {
        return safeboot_disarm();
    }

    // v0.7.0: discovery sits ABOVE the admin gate. It is unelevated CfgMgr32
    // (fast since 0.6.1) and both the inventory header and --inventory need
    // it first; an unelevated full run now prints its inventory block before
    // reporting "admin required".
    let (mut gpus, mut skipped) = match discover_gpus() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    if gpus.is_empty() && !inv_only {
        eprintln!("no NVIDIA display adapter memory ranges found");
        eprintln!(
            "display-class devnodes carrying VEN_10DE: {}",
            gpus.len() + skipped.len()
        );
        for line in &skipped {
            eprintln!("  skipped {line}");
        }
        return 2;
    }
    if dry || std::env::var_os("SSDIAG_VERBOSE_DISCOVERY").is_some() {
        for line in &skipped {
            eprintln!("[discover] skipped {line}");
        }
    }
    if let Some(sel) = &select {
        if !gpus.is_empty() {
            let mut dropped: Vec<String> = Vec::new();
            gpus.retain(|g| {
                let keep = gpu_id_matches_select(&g.id, sel);
                if !keep {
                    dropped.push(g.id.clone());
                }
                keep
            });
            if gpus.is_empty() {
                if !inv_only {
                    eprintln!("--select {sel:?}: no NVIDIA function matches");
                    return 2;
                }
                // the system block is still worth printing (same shape as a
                // machine without a card)
                eprintln!("--select {sel:?}: no NVIDIA function matches - inventory continues");
                skipped.extend(
                    dropped
                        .drain(..)
                        .map(|id| format!("{id}: filtered out by --select")),
                );
            }
        }
    }

    if let Some(timing) = ovr_timing {
        let cfg = OvrRaceCfg {
            timing,
            sync_wpr: ovr_sync_wpr,
            gpc: ovr_gpc,
            all_rec: ovr_all_rec,
            all_cards: ovr_all_cards,
            mask: ovr_mask,
            sync_offset: ovr_sync_offset_eff,
            sync_value: ovr_sync_value.unwrap_or(0x0800_0800),
            sync_lock_mask: ovr_sync_lock_mask.unwrap_or(0x80),
            sync_timeout_ms: ovr_sync_timeout_ms.unwrap_or(15000),
            trigger_cmd: ovr_trigger_cmd,
        };
        return run_ovr_race_fast(gpus, &cfg, select.is_some());
    }

    if raw_io {
        // Timing-sensitive callers must not pay the full diagnostic dump and
        // pipeline poll before every raw access. This path maps once and
        // executes only the requested writes/reads.
        return run_raw_io_fast(gpus, &pokes, &read_offsets, select.is_some());
    }
    if let Some(ms) = raw_watch_ms {
        return run_raw_watch_fast(gpus, &read_offsets, ms);
    }

    let inv = inventory_header(&gpus, &skipped);
    stage("inventory");
    if inv_only {
        preflight();
        inventory_advisories(&gpus, &inv);
        println!("inventory complete - read-only, nothing was loaded or written");
        println!("posting this block? review it and redact anything you consider personal first");
        return 0;
    }

    // Fast capability gate: deploying the driver needs SC_MANAGER_CREATE_SERVICE
    // access, and this probe is the very call deploy_driver() makes - failing
    // here predicts that failure exactly (same token, same access mask).
    // The borrow path (a PMXDRV-class driver already running) needs no SCM
    // access and stays open to a non-elevated run; --dry-run loads nothing.
    let mut preopened = None;
    if !dry {
        match require_admin_or_borrowed() {
            Ok(d) => preopened = d,
            Err(code) => return code,
        }
    }

    // A function with no BAR0-class window is not dropped yet: an unstarted
    // device can have no PnP log config at all (safe mode, issue #37), and
    // bar0_from_config() needs the transport. Keep it through ensure_driver(),
    // recover, then gate. --dry-run cannot load the transport, so it still
    // gates up front and says what a real run would attempt.
    let no_bar0 = gpus.iter().filter(|g| g.bar0_candidates().is_empty()).count();
    if dry {
        if no_bar0 > 0 {
            eprintln!(
                "DRY-RUN: {no_bar0} NVIDIA function(s) have no PnP BAR0-class window; a real run will try config-space recovery after loading the transport"
            );
        }
        gpus.retain(|g| !g.bar0_candidates().is_empty());
        if gpus.is_empty() {
            eprintln!("no NVIDIA function with a BAR0-class (>=16 MiB) window found");
            return 2;
        }
        stage(&format!("discovery: {} card(s)", gpus.len()));
        for g in &gpus {
            println!("DRY-RUN card: {} ({} range(s), bdf {:?})", g.id, g.ranges.len(), g.bdf);
        }
        preflight();
        inventory_advisories(&gpus, &inv);
        println!("DRY-RUN: {} NVIDIA range set(s) discovered, nothing was loaded or written", gpus.len());
        return 0;
    }

    preflight();
    inventory_advisories(&gpus, &inv);
    stage("platform gates");
    let drv = match ensure_driver(preopened) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    stage("driver ready");
    println!("transport: {}", drv.transport_name());

    // The transport is up: recover BAR0 for functions PnP left without a
    // BAR0-class window, THEN apply the gate. The ECAM probe needs the
    // transport, so the old up-front gate discarded exactly the devnodes this
    // recovery was written for (#314 round 5).
    let dropped = recover_bar0_and_gate(&mut gpus, |g| {
        bar0_from_config(drv.as_ref(), &g.id, g.bdf)
    });
    if gpus.is_empty() {
        eprintln!("no NVIDIA function with a BAR0-class (>=16 MiB) window found");
        for id in &dropped {
            eprintln!("  {id}: no BAR0-class range after config-space recovery");
        }
        return 2;
    }
    stage(&format!("discovery: {} card(s)", gpus.len()));

    println!("{ } NVIDIA GPU function(s) discovered", gpus.len());
    if (!pokes.is_empty() || bar1_scan_write_flag) && gpus.len() > 1 && select.is_none() {
        eprintln!(
            "REFUSED: {} NVIDIA GPUs discovered and no --select given - write modes would hit every card; pass --select <substr>",
            gpus.len()
        );
        return 2;
    }
    // Stage A platform mirror (default output): occupancy must be collected
    // before the mutable per-GPU loop (it walks every PCI devnode's log conf
    // once).
    let platform_occupancy = pci_occupancy();

    let mut rc = 0;
    let total = gpus.len();
    for (i, g) in gpus.iter_mut().enumerate() {
        if i > 0 {
            println!();
        }
        println!("===== GPU {}/{}: {} =====", i + 1, total, g.id);
        // BAR0 recovery for empty-range devnodes already ran above, before
        // the gate; every card here has at least one candidate.
        println!("ranges:");
        for (a, b) in &g.ranges {
            println!("  {}-{} ({} MiB)", hxaddr(*a), hxaddr(*b), (b - a + 1) >> 20);
        }
        // works even for a parked card (config space answers regardless of
        // D0/MEM decode) - hence before the BAR0 walk, not after
        print_config_rebar(drv.as_ref(), &g.id, g.bdf);
        print_ecam_dump(drv.as_ref(), g, "diag");
        print_root_port_link(drv.as_ref(), g.devinst, g.bdf);
        print_xve_reset_ctrl(drv.as_ref(), &g.id, g.bdf);
        if bar1_scan {
            bar1_scan_probe(drv.as_ref(), &g.id, g.bdf);
        }
        if bar1_scan_write_flag {
            if !bar1_scan_write(drv.as_ref(), &g.id, g.bdf, &g.ranges) {
                rc = 1;
            }
        }
        print_power_state(drv.as_ref(), g.devinst, &g.id, g.bdf);
        print_rtd3_key(&g.id, g.devinst);
        print_platform_window(drv.as_ref(), g, &platform_occupancy);
        let mut picked = walk_candidates(drv.as_ref(), g);
        // degenerate reads (GC6/GCOFF park, D3, MEM decode off) -> one NVAPI
        // driver-mediated wake, then a single re-walk
        if picked.as_ref().map_or(true, |(_, _, b)| *b == 0 || *b == 0xFFFF_FFFF) {
            match nvapi_wake::wake_all() {
                Ok(r) if !r.is_empty() => println!("NVAPI GC6 wake: {r}"),
                Ok(_) => println!("NVAPI GC6 wake: all GPUs already D0"),
                Err(e) => println!("NVAPI wake unavailable: {e}"),
            }
            picked = walk_candidates(drv.as_ref(), g);
        }
        let Some((bar0, win, mut boot0)) = picked else {
            println!("no candidate range decoded as an NVIDIA PMC - card skipped");
            rc = 1;
            continue;
        };
        println!("BAR0: {}", hxaddr(bar0));

        if boot0 == 0xFFFF_FFFF || boot0 == 0 {
            boot0 = maybe_auto_rescue_dead_bar0(drv.as_ref(), g, bar0, boot0, &win);
        }
        if boot0 == 0xFFFF_FFFF || boot0 == 0 {
            println!(
                "BAR0 reads {} - still degenerate after GC6 wake/rescue attempt: device D3 / MEM decode off / power-gated / disabled; nothing to diagnose",
                red(if boot0 == 0 { "all zeros" } else { "all ones" })
            );
            rc = 1;
            continue;
        }

        // Host-side last-resort net: every table offset lives inside the
        // 16 MiB BAR0 aperture (PAGES=4096 in walk_candidates), so anything
        // at or past that bound is an arithmetic bug upstream - e.g. a
        // shifted-base subtraction underflowing u32, which release builds
        // wrap silently and then volatile-load ~4 GiB past the mapping
        // (froze the Z170 bench on 2026-11-11 reading unassigned PCI space).
        // Answer all-ones instead of touching the bus: a data point, not a
        // stalled host. The same net guards wr - an out-of-aperture write
        // would corrupt foreign physical pages.
        let rd = |off: u32| win.read32(off);
        let wr = |off: u32, v: u32| win.write32(off, v);

        // PnP teardown / D3 window: BAR0 unmaps and every read becomes
        // all-ones (including PMC_BOOT_0), which would otherwise masquerade
        // as PLM OPEN / capability state (#78 diagnostic note). Re-verify
        // PMC_BOOT_0 before trusting any probe or write.
        if !bar0_alive(&rd, boot0) {
            println!(
                "{}: PMC_BOOT_0 now reads {} (expected {}; all-ones = BAR0 unmapped / PnP teardown) - skipping card, values would be fill",
                red("BAR0 LOST"),
                hx32(rd(0)),
                hx32(boot0)
            );
            rc = 1;
            continue;
        }

        // SR-IOV VF shape (geforce-sriov / vfio-pci guests): the window serves
        // a synthetic chipset id on BOOT0 and hard-wired zeros on every other
        // page. Reads succeed but carry no state - the badf encoder lives on
        // the PF's PRI and the VF window has none - so "(closed (non-standard))"
        // below would be a fill artifact and a known-family VERDICT void.
        // First seen on a geforce-sriov RTXA6000-8Q guest over a host 3090
        // (BOOT0 0x1fa52a02, die 0x1fa - no known die segment; docs/evidence/
        // sriov-vf-guest-2230/). Probes span four banks to keep the bare-metal
        // false-positive risk at zero (a bound driver leaves WPR2 HI != 0 and
        // FUSE_VER != 0 on real silicon).
        let zero_fill = [0x00118128u32, 0x001fa828, 0x00840100, 0x00823804, 0x00824140]
            .iter()
            .all(|&off| rd(off) == 0);
        if zero_fill {
            println!(
                "NOTE: register window reads flat-zero behind a non-zero BOOT0 ({}) - virtualized / SR-IOV VF window: values below are fill, not silicon state",
                hx32(boot0)
            );
        }

        let Some((fam_name, regs)) = family_of(boot0) else {
            println!("PMC_BOOT_0={} - NVIDIA-class but unknown die; diagnosis-only pass (FEAT addresses unmapped for this family)", hx32(boot0));
            dump_debug(&rd, "unknown");
            if prom_bit {
                dump_prom_bit(&rd);
            }
            rc = 1;
            continue;
        };
        dump_debug(&rd, fam_name);

        if !bar0_alive(&rd, boot0) {
            println!(
                "{}: BAR0 went away during the debug dump (PMC_BOOT_0 now {}, expected {}) - verdict skipped",
                red("BAR0 LOST"),
                hx32(rd(0)),
                hx32(boot0)
            );
            rc = 1;
            continue;
        }

        // Default output: the one-shot pipeline check is no longer an opt-in
        // flag (--pipeline-check removed). No SM target assertion by default.
        match fam_name {
            "turing" => print_turing_pipeline_check(&rd, drv.as_ref(), g, None),
            "ampere" | "ada" | "hopper" => {
                print_ampada_pipeline_check(&rd, drv.as_ref(), g, None)
            }
            f if f.starts_with("blackwell") => dump_tpc(&rd),
            _ => {}
        }

        if regs.is_empty() {
            if fam_name == "pascal" {
                println!(
                    "VERDICT [pascal]: read-only scan only - no FEAT SS/OVR unlock track; VBIOS DEVINIT/VDE injection is research-only"
                );
                if reapply {
                    println!(
                        "{}: Pascal has no FEAT SS0/SS1 override track; --reapply performs no write",
                        red("reapply REFUSED")
                    );
                    rc = 1;
                }
                if fuserows.is_some() {
                    println!(
                        "{}: Pascal scan is read-only; --fuserows is not enabled for Pascal",
                        red("fuserows REFUSED")
                    );
                    rc = 1;
                }
            } else {
                println!(
                    "VERDICT [{fam_name}]: family recognized - FEAT addresses not mapped for this family (diagnosis only)"
                );
            }
            if prom_bit {
                dump_prom_bit(&rd);
            }
            let mut pascal_window: Vec<(u32, u32)> = Vec::new();
            if fuse_window {
                pascal_window = dump_fuse_window(&rd, fam_name);
            }
            if let Some(path) = fuse_json.as_deref() {
                if fam_name == "pascal" {
                    if let Err(e) = write_fuse_json(
                        path,
                        i,
                        total,
                        &FuseJson {
                            die: "pascal",
                            device_id: dev_id_from(&g.id),
                            pdi: None,
                            rows: &[],
                            rows_sha256: None,
                            scope: "partial",
                            window_base: fuse_window_base(fam_name),
                            window: &pascal_window,
                        },
                    ) {
                        eprintln!("FUSE JSON: {path}: {e}");
                        rc = 1;
                    }
                }
            }
            continue;
        }
        let get = |name: &str| regs.iter().find(|(n, _)| *n == name).unwrap().1;
        let plm = rd(get("PLM"));
        let ss0 = rd(get("SS0"));
        let ss1 = rd(get("SS1"));
        let is_tu11x = is_tu11x_die(boot0);
        let tu11x_state = if is_tu11x { Some(tu11x_fuse_state(&rd)) } else { None };
        let unlocked = match tu11x_state {
            Some(fs) => fs.unlocked(),
            None => ss0 == SS0_UNLOCK && ss1 == SS1_UNLOCK,
        };
        let verdict = if let Some(fs) = tu11x_state {
            if fs.unlocked() {
                format!(
                    "{} (TU11x fuse-shadow state live; FEAT SS0/SS1 are not the carrier; effective SM rate needs a benchmark)",
                    green("UNLOCKED")
                )
            } else {
                format!(
                    "{} (TU11x fuse-shadow checklist incomplete; FEAT SS0/SS1 are not the verdict)",
                    red("NOT_UNLOCKED")
                )
            }
        } else if unlocked {
            format!("{} (override values live)", green("UNLOCKED"))
        } else {
            red("NOT_UNLOCKED")
        };
        println!("VERDICT [{fam_name}]: {verdict}");
        if fam_name.starts_with("blackwell") {
            println!(
                "{}: Blackwell has no SEC2 stage and no GB20x booter - the transaction path cannot run on this die; the FEAT block is read-only here (docs/blackwell-gb20x-status.md)",
                red("FAMILY NOTE")
            );
            println!("FAMILY NOTE: nonzero SS0/SS1 are pre-driver shadow state, not an unlock - enable bits clear means the fused selectors are in force");
        }
        if fam_name == "hopper" {
            println!(
                "{}: Hopper GH100 (H100/H200) has no supported unlock transaction path - read-only scan of the shared 0x823xxx FEAT/fuse surface",
                red("FAMILY NOTE")
            );
            let fcp = rd(0x0082_00F8);
            let pl0_we = (fcp >> 4) & 1;
            println!(
                "  FUSEROWS PRECHECK: FUSECTRL_PLM 0x008200f8={} bit4={} -> {}",
                hx32(fcp),
                pl0_we,
                if pl0_we == 0 {
                    "host FUSEADDR writes CLOSED (PLM-gated): row dump cannot latch (GB20x-style)"
                } else {
                    "host FUSEADDR writes OPEN"
                }
            );
        }
        let can_msg = if is_tu11x {
            match (canary_state(&rd), unlocked) {
                ("intact", true) => "CANARY: intact + TU11x fuse-shadow state live - no reset since handoff; FEAT SS0/SS1 factory values are expected (not the carrier)",
                ("intact", false) => "CANARY: intact - no reset since handoff; TU11x FEAT SS0/SS1 factory values are expected (not the carrier) - see the TU11x fuse-shadow checklist",
                ("cleared", true) => "CANARY: cleared + TU11x fuse-shadow state live - a reset happened but the shadow overrides survived (FLR/SBR class, or arm-skipped run)",
                ("cleared", false) => "CANARY: cleared + TU11x fuse-shadow state gone - a reset hit this boot after the EFI handoff (expected after power loss/relock)",
                ("partial", _) => "CANARY: partial - narrow-domain reset, or a devinit rewrote one of the two words",
                ("other", _) => "CANARY: rewritten to third values - a devinit/BIOS pass ran over the pair",
                _ => "CANARY: unreadable - BAR0 reads poisoned here (parked function / no MEM decode?)",
            }
        } else {
            match (canary_state(&rd), unlocked) {
                ("intact", true) => "CANARY: intact + SS live - no reset, nothing rewrote the state after handoff",
                ("intact", false) => "CANARY: intact + SS gone - no reset; something WROTE the FEAT block (driver init / devinit replay, not a power event)",
                // 0/0 is ambiguous between "a reset cleared an armed pair" and
                // "the loader never armed it" (	x-no-canary.txt, arm skipped) -
                // issue #286 hit this false positive twice. Disambiguate when
                // possible: an OPEN FEAT gate at 0/0 is the arm-skipped
                // signature (the loader arms AFTER opening the gate, so
                // gate-open + never-armed cannot happen on a real run).
                ("cleared", true) if plm == 0xFFFF_FFFF =>
                    "CANARY: 0/0 with an OPEN gate - most likely the loader never armed it (\tx-no-canary.txt / arm-skipped run), NOT a reset; check the loader log's CANARY lines",
                ("cleared", true) => "CANARY: cleared + SS live - a reset happened but the AON island survived it (FLR/SBR class, not a rail-off)",
                ("cleared", false) => "CANARY: cleared + SS gone - a reset hit this boot after the EFI handoff (expected anonymous relock)",
                ("partial", _) => "CANARY: partial - narrow-domain reset, or a devinit rewrote one of the two words",
                ("other", _) => "CANARY: rewritten to third values - a devinit/BIOS pass ran over the pair",
                _ => "CANARY: unreadable - BAR0 reads poisoned here (parked function / no MEM decode?)",
            }
        };
        println!("{can_msg}");

        if reapply {
            if fam_name == "hopper" {
                println!(
                    "{}: Hopper GH100 is read-only here - no unlock transaction path; --reapply performs no write",
                    red("reapply REFUSED")
                );
                rc = 1;
            } else if fam_name.starts_with("blackwell") {
                println!(
                    "{}: Blackwell has no SEC2 stage and no GB20x booter - the FEAT block is read-only on this die; --reapply performs no write",
                    red("reapply REFUSED")
                );
                rc = 1;
            } else if !bar0_alive(&rd, boot0) {
                println!(
                    "{}: BAR0 unmapped/teardown (PMC_BOOT_0={}) - refusing to write",
                    red("reapply REFUSED"),
                    hx32(rd(0))
                );
                rc = 1;
            } else if plm != 0xFFFF_FFFF {
                println!("{}: FEAT PLM gate is closed - re-run the USB unlock instead", red("reapply REFUSED"));
                rc = 1;
            } else {
                wr(get("SS0"), SS0_UNLOCK);
                wr(get("SS1"), SS1_UNLOCK);
                let rb0 = rd(get("SS0"));
                let rb1 = rd(get("SS1"));
                let ok = rb0 == SS0_UNLOCK && rb1 == SS1_UNLOCK;
                println!(
                    "reapply: SS0={} SS1={} -> {}",
                    hx32(rb0),
                    hx32(rb1),
                    if ok { green("OK") } else { red("READBACK MISMATCH") }
                );
                if !ok {
                    rc = 1;
                }
            }
        }
        if !pokes.is_empty() || !read_offsets.is_empty() {
            let (op_rc, lines) =
                execute_raw_actions(&rd, &wr, boot0, &pokes, &read_offsets, true);
            for line in lines {
                println!("{line}");
            }
            if op_rc != 0 {
                rc = 1;
            }
        }
        // Per-card fuse capture outputs, filled by --fuserows and shared with
        // --fuse-json. Empty when the row path did not run.
        let mut fuse_rows: Vec<(u32, u32)> = Vec::new();
        let mut fuse_hash: Option<String> = None;
        let mut fuse_scope: &'static str = "partial";
        let fuse_block = fam_name == "ampere"
            || fam_name == "ada"
            || fam_name == "hopper"
            || fam_name.starts_with("blackwell");
        // PDI_0/PDI_1: 64-bit per-card identity. Read once per card (2 MMIO
        // reads) so a JSON-only run still carries it; the die gate keeps
        // Turing's 0x21000 block away from these offsets.
        let mut fuse_pdi: Option<u64> = None;
        if fuse_block && reg_readable(rd(0x0082_0000)) {
            let (lo, hi) = (rd(0x0082_0344), rd(0x0082_0348));
            fuse_pdi = Some(((hi as u64) << 32) | lo as u64);
        }
        if fam_name == "hopper" && fuserows.is_some() {
            let fcp = rd(0x0082_00F8);
            match hopper_fuserows_gate(fcp, dev_id_from(&g.id)) {
                Ok(()) => println!(
                    "  fuserows: H100 GH100 (10de:2330) precheck OPEN - FUSECTRL_PLM {} bit4={} (host-write open; owner-approved write path)",
                    hx32(fcp),
                    (fcp >> 4) & 1
                ),
                Err(reason) => {
                    println!(
                        "{}: Hopper GH100 --fuserows refused: {}; no write performed",
                        red("fuserows REFUSED"),
                        reason
                    );
                    fuserows = None;
                    rc = 1;
                }
            }
        }
        if let Some(range) = fuserows {
            // 0.8.8: the fuse-controller block moved between generations -
            // Turing carries it at 0x21000 (envytools pfuse), GA10x+ at
            // 0x820000. Family-auto with --fusebase override (both bases
            // read plausible idle CTRL on the 2070; the override exists
            // exactly to probe the second base).
            let base = fuse_base
                .unwrap_or(if fam_name == "turing" { FUSE_BASE_TURING } else { FUSE_BASE_GA100_LAYOUT });
            let die_id = (boot0 >> 20) & 0xfff;
            let die = match fam_name {
                "ampere" if die_id == 0x170 => fuse_decode::Die::Ga100,
                "ampere" => fuse_decode::Die::Ga10x,
                "ada" => fuse_decode::Die::Ada,
                "turing" => fuse_decode::Die::Turing,
                _ => fuse_decode::Die::Other,
            };
            // GA10x array-tail extension: the 0x240..0x2ff material and the
            // 0x300+ zero check are observations from a GA102 bench scan
            // (MIT scan doc, single card), not a law for every GA10x die. Only
            // the default whole-domain capture gets it; an explicit range
            // stays exactly what the user asked for.
            let tail_end = if die == fuse_decode::Die::Ga10x && range.is_none() {
                Some(0x33f)
            } else {
                None
            };
            let (rows, complete, passes_match) = if tail_end.is_some() {
                fuse_row_dump_ext(&rd, &wr, range, base, tail_end)
            } else {
                fuse_row_dump(&rd, &wr, range, base)
            };
            if !complete {
                rc = 1;
            }
            // RIR shares the fuse controller with the row dump.  An aborted
            // dump or disagreeing passes means the controller/read path is
            // not trustworthy: no second write class in the same session
            // (constitution #2, no same-session retry after a STOP/anomaly).
            let rir_rows = if rir {
                if !complete {
                    println!("{} row dump did not complete - RIR read SKIPPED (no second write class after an abort)", red("RIR SKIPPED:"));
                    None
                } else if !passes_match {
                    println!("{} row-dump passes disagreed - RIR read SKIPPED (controller/read path unreliable)", red("RIR SKIPPED:"));
                    None
                } else {
                    // Default-on on every die (0.8.21).  Geometry is
                    // GA100-validated; the shared fuse-controller IP and the
                    // latch/restore checks carry the other dies.
                    match fuse_rir_read(&rd, &wr, base) {
                        Ok(v) => Some(v),
                        Err(e) => {
                            println!("{} {e}", red("RIR ABORT:"));
                            rc = 1;
                            None
                        }
                    }
                }
            } else {
                None
            };
            let iff = rd(fuse_iff(base));
            // Decode only the IFF-bounded domain: the appended tail is
            // array material and must not enter FF run selection.
            let report_rows: Vec<(u32, u32)> = if tail_end.is_some() {
                let iff_ok = !(iff & 0xffff_0000 == 0xbadf_0000) && iff != 0xFFFF_FFFF;
                if iff_ok {
                    let last = iff_decode(iff).1;
                    rows.iter().copied().filter(|&(r, _)| r <= last).collect()
                } else {
                    rows.clone()
                }
            } else {
                Vec::new()
            };
            let rows_for_report: &[(u32, u32)] =
                if tail_end.is_some() { &report_rows } else { &rows };
            fuse_decode::report(&fuse_decode::Input {
                rows: rows_for_report,
                iff,
                die,
                rir: rir_rows.as_deref(),
                devid: dev_id_from(&g.id),
            });
            // Deterministic per-card row digest: "ssdiag-fuserows-v1\0" +
            // LE(row,value) for every captured row through 0x2ff. The tail
            // spot check (0x300+) is deliberately excluded; AON/per-card
            // rows are included because comparing them is the point.
            if complete && passes_match {
                let mut h = Sha256::new();
                h.update(b"ssdiag-fuserows-v1\0");
                let mut n = 0usize;
                for &(r, v) in &rows {
                    if r > 0x2FF {
                        continue;
                    }
                    h.update(r.to_le_bytes());
                    h.update(v.to_le_bytes());
                    n += 1;
                }
                let digest = format!("{:x}", h.finalize());
                fuse_scope = if range.is_none() { "full" } else { "partial" };
                println!(
                    "  FINGERPRINT PDI={} rows_sha256={digest} scope={fuse_scope} rows={n}",
                    fuse_pdi
                        .map(|p| format!("{p:#018x}"))
                        .unwrap_or_else(|| "unreadable".to_string())
                );
                fuse_hash = Some(digest);
            }
            fuse_rows = rows;
        }
        if prom_bit {
            dump_prom_bit(&rd);
        }
        let mut window_hits: Vec<(u32, u32)> = Vec::new();
        if fuse_window {
            window_hits = dump_fuse_window(&rd, fam_name);
        }
        if let Some(path) = fuse_json.as_deref() {
            let die_label = match fam_name {
                "ampere" if (boot0 >> 20) & 0xfff == 0x170 => "ga100",
                "ampere" => "ga10x",
                "ada" => "ada",
                "turing" => "turing",
                other => other,
            };
            match write_fuse_json(
                path,
                i,
                total,
                &FuseJson {
                    die: die_label,
                    device_id: dev_id_from(&g.id),
                    pdi: fuse_pdi,
                    rows: &fuse_rows,
                    rows_sha256: fuse_hash.as_deref(),
                    scope: fuse_scope,
                    window_base: fuse_window_base(fam_name),
                    window: &window_hits,
                },
            ) {
                Ok(()) => {}
                Err(e) => {
                    eprintln!("FUSE JSON: {path}: {e}");
                    rc = 1;
                }
            }
        }
    }
    stage("probe complete");
    rc
}

// ---------------------------------------------------------------- PROM BIT table enumeration (read-only metadata)

const PROM_BASE: u32 = 0x0030_0000;
const PROM_SIZE: usize = 0x0010_0000; // 1 MiB NV_PROM aperture (0x300000..0x3ffffc)

#[derive(Debug, Clone, PartialEq, Eq)]
struct PromRomImage {
    offset: usize,
    tag: [u8; 4],
    code_type: u8,
    image_len: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PromDescMeta {
    V2 {
        imem_load: u32,
        sec_base: u32,
        sec_size: u32,
        dmem_load: u32,
    },
    V3 {
        pkc_off: u32,
        engine_mask: u16,
        ucode_id: u8,
        sig_count: u8,
        sig_versions: u16,
    },
    V6 {
        image_start: usize,
    },
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PromUcodeEntry {
    Readable {
        app_id: u8,
        target_id: u8,
        desc_off: usize,
        desc_ver: u8,
        desc_size: u16,
        encrypted: bool,
        stored_size: Option<u32>,
        meta: PromDescMeta,
    },
    OutOfBounds {
        app_id: u8,
        target_id: u8,
        desc_rel: u32,
        abs_off: Option<usize>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PromUcodeTable {
    table_off: usize,
    ver: u8,
    hdr_size: u8,
    entry_size: u8,
    slot_count: usize,
    empty_slots: usize,
    entries: Vec<PromUcodeEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PromBitReport {
    first_word: u32,
    rom_images: Vec<PromRomImage>,
    bit_off: usize,
    bit_hdr_size: u8,
    bit_stride: u8,
    bit_token_count: u8,
    image_base: usize,
    expansion_off: Option<usize>,
    adjust: usize,
    ucode_tables: Vec<PromUcodeTable>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PromBitError {
    Unreadable(&'static str),
    NoBitHeader,
    UnsupportedStride(u8),
    NoUcodeToken,
}

fn prom_app_name(app: u8) -> &'static str {
    match app {
        0x01 => "PRE_OS",
        0x05 => "FIRMWARE_SEC_LIC",
        0x08 => "LS_UDE",
        0x23 => "APP_0x23",
        0x45 => "FWSEC_DBG",
        0x49 => "SCRUBBER",
        0x85 => "FWSEC_PROD",
        _ => "-",
    }
}

fn prom_le16(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?))
}

fn prom_le32(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}

fn prom_pcir_info(rom: &[u8], off: usize) -> Option<PromRomImage> {
    if rom.get(off..off + 2) != Some(&[0x55, 0xAA]) {
        return None;
    }
    let pcir_rel = prom_le16(rom, off + 0x18)? as usize;
    let p = off.checked_add(pcir_rel)?;
    let pci = rom.get(p..p + 0x16)?;
    let tag: [u8; 4] = pci[0..4].try_into().ok()?;
    match &tag {
        b"PCIR" | b"NPDS" | b"RGIS" => {}
        _ => return None,
    }
    let slen = prom_le16(pci, 0x0A)? as usize;
    let mut sub = prom_le16(pci, 0x10)? as usize;
    let code_type = pci[0x14];
    let npde_at = (p.checked_add(slen)?.checked_add(0xF)?) & !0xF;
    if rom.get(npde_at..npde_at + 4) == Some(b"NPDE".as_slice()) {
        if let (Some(len), Some(sub_len)) = (prom_le16(rom, npde_at + 6), prom_le16(rom, npde_at + 8)) {
            let len = len as usize;
            if len >= 10 && npde_at.checked_add(len).map_or(false, |e| e <= rom.len()) {
                sub = sub_len as usize;
            }
        }
    }
    Some(PromRomImage {
        offset: off,
        tag,
        code_type,
        image_len: sub.saturating_mul(512),
    })
}

fn prom_find_expansion(image: &[u8]) -> Option<usize> {
    let mut curr = 0usize;
    let mut base_size: Option<usize> = None;
    for _ in 0..16 {
        let info = prom_pcir_info(image, curr)?;
        if info.code_type == 0xE0 {
            return curr.checked_sub(base_size?);
        }
        if info.code_type == 0x00 && base_size.is_none() {
            base_size = Some(info.image_len);
        }
        if info.image_len == 0 {
            return None;
        }
        let next = curr.checked_add(info.image_len)?;
        if next >= image.len() {
            return None;
        }
        curr = next;
    }
    None
}

fn parse_prom_bit(rom: &[u8]) -> Result<PromBitReport, PromBitError> {
    if rom.len() < 4 {
        return Err(PromBitError::Unreadable("aperture shorter than 4 bytes"));
    }
    let first_word = prom_le32(rom, 0).unwrap_or(0);
    if (first_word >> 16) == 0xBADF {
        return Err(PromBitError::Unreadable("PRI error (0xBADF) at PROM+0x0"));
    }
    let all_zero = rom.chunks_exact(4).all(|c| c == [0, 0, 0, 0]);
    let all_ones = rom.chunks_exact(4).all(|c| c == [0xFF, 0xFF, 0xFF, 0xFF]);
    if all_zero {
        return Err(PromBitError::Unreadable("all-zero PROM aperture"));
    }
    if all_ones {
        return Err(PromBitError::Unreadable("all-ones PROM aperture"));
    }

    // Verified PCI option-ROM headers only (PCIR/NPDS/RGIS), skipping bogus
    // 0x55AA sequences such as Blackwell's 0x33c00 header with PCIR offset 0.
    let mut rom_images = Vec::new();
    let mut off = 0usize;
    while off + 0x1A <= rom.len() {
        if let Some(info) = prom_pcir_info(rom, off) {
            rom_images.push(info);
        }
        off += 0x200;
    }

    // Checksum-validated BIT header scan (0xB8FF + "BIT\0").
    let mut bit_off = None;
    let mut a = 0usize;
    while a + 12 <= rom.len() {
        if prom_le16(rom, a) == Some(0xB8FF) && rom.get(a + 2..a + 6) == Some(b"BIT\0") {
            let hs = rom[a + 8] as usize;
            if hs >= 12 && a + hs <= rom.len() {
                let sum: u32 = rom[a..a + hs].iter().map(|&b| b as u32).sum();
                if sum & 0xFF == 0 {
                    bit_off = Some(a);
                    break;
                }
            }
        }
        a += 2;
    }
    let bit_off = bit_off.ok_or(PromBitError::NoBitHeader)?;
    let bit_hdr_size = rom[bit_off + 8];
    let bit_stride = rom[bit_off + 9];
    let bit_token_count = rom[bit_off + 10];
    if !(6..=8).contains(&bit_stride) {
        return Err(PromBitError::UnsupportedStride(bit_stride));
    }

    // Containing verified option-ROM image for BIT token data pointers.
    let image_base = rom_images
        .iter()
        .rev()
        .find(|img| img.offset <= bit_off && img.code_type == 0x00)
        .or_else(|| rom_images.iter().rev().find(|img| img.offset <= bit_off))
        .map(|img| img.offset)
        .unwrap_or(0);

    let expansion_off = prom_find_expansion(&rom[image_base..]);
    let adjust = match expansion_off {
        Some(e) => image_base.saturating_add(e),
        None => image_base,
    };

    let mut found_0x70 = false;
    let mut ucode_tables = Vec::new();
    for t in 0..bit_token_count as usize {
        let tok = bit_off + bit_hdr_size as usize + t * bit_stride as usize;
        if rom.get(tok..tok + 2) != Some(&[0x70, 0x02]) {
            continue;
        }
        found_0x70 = true;
        let raw_ptr = if bit_stride >= 8 {
            prom_le32(rom, tok + 4).unwrap_or(0) as usize
        } else {
            prom_le16(rom, tok + 4).unwrap_or(0) as usize
        };
        let Some(data_ptr) = image_base.checked_add(raw_ptr) else {
            continue;
        };
        let Some(table_rel) = prom_le32(rom, data_ptr) else {
            continue;
        };
        let Some(table_off) = adjust.checked_add(table_rel as usize) else {
            continue;
        };
        if table_off + 6 > rom.len() {
            continue;
        }
        let ver = rom[table_off];
        let hdr_size = rom[table_off + 1];
        let entry_size = rom[table_off + 2];
        let slot_count = rom[table_off + 3] as usize;
        if ver != 1 || hdr_size < 6 || entry_size < 6 {
            continue;
        }

        let mut empty_slots = 0usize;
        let mut entries = Vec::new();
        for e in 0..slot_count {
            let at = table_off + hdr_size as usize + e * entry_size as usize;
            if at + 6 > rom.len() {
                break;
            }
            let app_id = rom[at];
            let target_id = rom[at + 1];
            let desc_rel = prom_le32(rom, at + 2).unwrap_or(0);
            if app_id == 0 && target_id == 0 && desc_rel == 0 {
                empty_slots += 1;
                continue;
            }
            let abs_off = adjust.checked_add(desc_rel as usize);
            let Some(desc_off) = abs_off.filter(|&d| d + 4 <= rom.len()) else {
                entries.push(PromUcodeEntry::OutOfBounds {
                    app_id,
                    target_id,
                    desc_rel,
                    abs_off,
                });
                continue;
            };
            let vdesc = prom_le32(rom, desc_off).unwrap_or(0);
            let desc_ver = ((vdesc >> 8) & 0xFF) as u8;
            let desc_size = (vdesc >> 16) as u16;
            let encrypted = (vdesc & (1 << 2)) != 0;
            let stored_size = prom_le32(rom, desc_off + 4);
            let meta = if desc_ver == 2 && desc_size >= 60 && desc_off + 52 <= rom.len() {
                // V2 field map (verified against the NVOC TU106 decode, where
                // IMEMLoad 0x9600 = sec 0x300 + secSize 0x9300 self-checks):
                // +24=IMEMLoadSize +32=IMEMSecBase +36=IMEMSecSize
                // +48=DMEMLoadSize (NOT DMEMPhysBase, which sits at +44).
                PromDescMeta::V2 {
                    imem_load: prom_le32(rom, desc_off + 24).unwrap_or(0),
                    sec_base: prom_le32(rom, desc_off + 32).unwrap_or(0),
                    sec_size: prom_le32(rom, desc_off + 36).unwrap_or(0),
                    dmem_load: prom_le32(rom, desc_off + 48).unwrap_or(0),
                }
            } else if desc_ver == 3 && desc_size >= 44 && desc_off + 42 <= rom.len() {
                PromDescMeta::V3 {
                    pkc_off: prom_le32(rom, desc_off + 8).unwrap_or(0),
                    engine_mask: prom_le16(rom, desc_off + 36).unwrap_or(0),
                    ucode_id: rom[desc_off + 38],
                    sig_count: rom[desc_off + 39],
                    sig_versions: prom_le16(rom, desc_off + 40).unwrap_or(0),
                }
            } else if desc_ver == 6 && desc_size >= 80 {
                PromDescMeta::V6 {
                    image_start: desc_off + desc_size as usize,
                }
            } else {
                PromDescMeta::Other
            };
            entries.push(PromUcodeEntry::Readable {
                app_id,
                target_id,
                desc_off,
                desc_ver,
                desc_size,
                encrypted,
                stored_size,
                meta,
            });
        }
        ucode_tables.push(PromUcodeTable {
            table_off,
            ver,
            hdr_size,
            entry_size,
            slot_count,
            empty_slots,
            entries,
        });
    }

    if !found_0x70 {
        return Err(PromBitError::NoUcodeToken);
    }

    Ok(PromBitReport {
        first_word,
        rom_images,
        bit_off,
        bit_hdr_size,
        bit_stride,
        bit_token_count,
        image_base,
        expansion_off,
        adjust,
        ucode_tables,
    })
}

fn dump_prom_bit(rd: &dyn Fn(u32) -> u32) {
    println!("\n--- PROM BIT TABLE ENUMERATION (BAR0+0x300000, read-only metadata) ---");
    let mut rom = vec![0u8; PROM_SIZE];
    for i in 0..(PROM_SIZE / 4) {
        let off = PROM_BASE + (i as u32) * 4;
        rom[i * 4..i * 4 + 4].copy_from_slice(&rd(off).to_le_bytes());
    }
    // Fingerprint of the 1 MiB PROM aperture (not the whole flash part): the
    // buffer is already here, so the hash is free. Pairs with PDI and the
    // fuse-row hash for per-card identity pinning (constitution §5).
    let mut h = Sha256::new();
    h.update(&rom);
    println!("PROM_APERTURE_SHA256 = {:x}", h.finalize());
    match parse_prom_bit(&rom) {
        Err(PromBitError::Unreadable(reason)) => {
            println!("PROM unreadable: {reason} (device parked / no ROM shadow)");
        }
        Err(PromBitError::NoBitHeader) => {
            println!("PROM-BIT: no checksum-valid BIT header found in 1 MiB aperture");
        }
        Err(PromBitError::UnsupportedStride(s)) => {
            println!("PROM-BIT: BIT token stride {s} outside expected range 6..=8");
        }
        Err(PromBitError::NoUcodeToken) => {
            println!("PROM-BIT: BIT header parsed, but token 0x70 v2 (falcon ucode table) is absent");
        }
        Ok(rep) => {
            println!("PROM first word: {}", hx32(rep.first_word));
            println!("verified PCI ROM images ({}):", rep.rom_images.len());
            for img in &rep.rom_images {
                let tag = std::str::from_utf8(&img.tag).unwrap_or("????");
                println!(
                    "  PROM+{:#07x}: tag=\"{}\" code_type={:#04x} len={:#x}",
                    img.offset, tag, img.code_type, img.image_len
                );
            }
            match rep.expansion_off {
                Some(exp) => println!(
                    "BIT at PROM+{:#07x} (hdr={} stride={} tokens={}) | image_base={:#x} expansion={:#x} adjust={:#x}",
                    rep.bit_off, rep.bit_hdr_size, rep.bit_stride, rep.bit_token_count,
                    rep.image_base, exp, rep.adjust
                ),
                None => println!(
                    "BIT at PROM+{:#07x} (hdr={} stride={} tokens={}) | image_base={:#x} expansion=none adjust={:#x}",
                    rep.bit_off, rep.bit_hdr_size, rep.bit_stride, rep.bit_token_count,
                    rep.image_base, rep.adjust
                ),
            }
            for tbl in &rep.ucode_tables {
                println!(
                    "ucode table at PROM+{:#07x}: ver={} hdr={} entry_size={} slots={}",
                    tbl.table_off, tbl.ver, tbl.hdr_size, tbl.entry_size, tbl.slot_count
                );
                println!(
                    "  {:>4}  {:>6}  {:>16}  {:>10}  {:>4}  {:>9}  {:>9}  {}",
                    "APP", "TARGET", "NAME", "DESC_OFF", "VER", "ENC(bit2)", "DESC_SIZE", "STORED_SIZE"
                );
                println!("  {}", "-".repeat(82));
                let mut readable = 0usize;
                let mut oob = 0usize;
                for entry in &tbl.entries {
                    match entry {
                        PromUcodeEntry::OutOfBounds { app_id, target_id, desc_rel, abs_off } => {
                            oob += 1;
                            let abs_s = abs_off
                                .map(|v| format!("{v:#x}"))
                                .unwrap_or_else(|| "overflow".to_string());
                            println!(
                                "  {:#04x}  {:#04x}  {:>16}  OOB(rel={:#x}, abs={})",
                                app_id, target_id, prom_app_name(*app_id), desc_rel, abs_s
                            );
                        }
                        PromUcodeEntry::Readable {
                            app_id,
                            target_id,
                            desc_off,
                            desc_ver,
                            desc_size,
                            encrypted,
                            stored_size,
                            meta,
                        } => {
                            readable += 1;
                            let enc_str = if *encrypted { red("YES") } else { green("no") };
                            let stored_s = stored_size
                                .map(|s| format!("{s:#x} ({} KiB)", s / 1024))
                                .unwrap_or_else(|| "-".to_string());
                            println!(
                                "  {:#04x}  {:#04x}  {:>16}  {:#010x}  v{:<3}  {:>9}  {:>6} B  {}",
                                app_id, target_id, prom_app_name(*app_id), desc_off, desc_ver, enc_str, desc_size, stored_s
                            );
                            match meta {
                                PromDescMeta::V2 { imem_load, sec_base, sec_size, dmem_load } if !encrypted => {
                                    println!(
                                        "    V2: imemLoad={:#x} secBase={:#x} secSize={:#x} dmemLoad={:#x}",
                                        imem_load, sec_base, sec_size, dmem_load
                                    );
                                }
                                PromDescMeta::V3 { pkc_off, engine_mask, ucode_id, sig_count, sig_versions } => {
                                    println!(
                                        "    V3: pkcOff={:#x} engineMask={:#x} ucodeId={} sigCount={} sigVersions={:#x}",
                                        pkc_off, engine_mask, ucode_id, sig_count, sig_versions
                                    );
                                }
                                PromDescMeta::V6 { image_start } => {
                                    println!(
                                        "    V6: desc_size={} image_start=PROM+{:#x}",
                                        desc_size, image_start
                                    );
                                }
                                _ => {}
                            }
                        }
                    }
                }
                println!(
                    "  summary: {} slot(s) ({} non-empty: {} readable, {} out-of-aperture; {} empty)",
                    tbl.slot_count,
                    readable + oob,
                    readable,
                    oob,
                    tbl.empty_slots
                );
            }
            println!("note: metadata-only read-only scan; raw firmware bytes are intentionally omitted");
        }
    }
    println!("--- END PROM BIT ---");
}

/// Read-only sweep of the whole 0x820000..0x825fff fuse/FEAT aperture. The
/// 90hx-vfi GA102 scan artifacts carry this full non-zero window (5400
/// words on one sample); it is the discovery net for words the named
/// tables do not know yet. Prints contiguous nonzero runs only; zero words
/// are represented by the gap between run headers. badf words are values
/// here, with a bucket summary at the end.
///
/// Turing (TU10x/TU11x) keeps the same GA100 dictionary at -0x7FF000: on
/// those dies 0x820000..0x825fff decodes a control-agreeing surface whose
/// option words read zero/badf, while the real bits live at
/// 0x21000..0x26ffc (#187/TU104, mirror probe in this tool). The sweep
/// follows the live bank there instead of skipping the family - the
/// discovery net the TU116 scan was missing (2026-12-05 evidence note).
const PASCAL_FUSE_BASE: u32 = 0x0002_1000;
const PASCAL_FUSE_END: u32 = 0x0002_1F54;
const PASCAL_FUSE_WRITE_ONLY: u32 = 0x0002_100C;
const PASCAL_FUSE_CATALOG: &str = include_str!("pascal_fuse_catalog.tsv");

#[derive(Clone, Copy)]
struct PascalDie {
    name: &'static str,
    die_id: u32,
    widths: &'static [u8],
    sm_per_tpc: u32,
}

const PASCAL_DIES: [PascalDie; 6] = [
    PascalDie { name: "GP100", die_id: 0x130, widths: &[5, 5, 5, 5, 5, 5], sm_per_tpc: 2 },
    PascalDie { name: "GP102", die_id: 0x132, widths: &[5, 5, 5, 5, 5, 5], sm_per_tpc: 1 },
    PascalDie { name: "GP104", die_id: 0x134, widths: &[5, 5, 5, 5], sm_per_tpc: 1 },
    PascalDie { name: "GP106", die_id: 0x136, widths: &[5, 5], sm_per_tpc: 1 },
    PascalDie { name: "GP107", die_id: 0x137, widths: &[3, 3], sm_per_tpc: 1 },
    PascalDie { name: "GP108", die_id: 0x138, widths: &[3], sm_per_tpc: 1 },
];

const PASCAL_KEY_ROWS: [(&str, u32); 33] = [
    ("PTOP_DEBUG_1", 0x0002_2400),
    ("PTOP_SCRATCH0", 0x0002_2408),
    ("PTOP_SCRATCH1", 0x0002_240C),
    ("PTOP_SCAL_GPCS", 0x0002_2430),
    ("PTOP_SCAL_TPC_PER_GPC", 0x0002_2434),
    ("PTOP_SCAL_FBPS", 0x0002_2438),
    ("PTOP_LTC_PER_FBP", 0x0002_2450),
    ("PTOP_LTCS", 0x0002_2454),
    ("ENUM_SYS", 0x0012_0070),
    ("ENUM_FBP", 0x0012_0074),
    ("ENUM_GPC", 0x0012_0078),
    ("ENUM_ROP", 0x0012_006C),
    ("PMC_ENABLE", 0x0000_0200),
    ("TSTG_INFO_1", 0x0014_058C),
    ("PGC6_SCI_STRAP", 0x0010_EBB0),
    ("PGC6_SCI_STRAP_RESENSE", 0x0010_EBB4),
    ("PGC6_SCI_STRAP_OVERRIDE", 0x0010_EBB8),
    ("FECS_OVR_PLM", 0x0040_9650),
    ("FECS_OVR_QUADRO", 0x0040_9654),
    ("FECS_OVR_ECC", 0x0040_9658),
    ("FECS_OVR_DP_SPEED", 0x0040_965C),
    ("FECS_CPUCTL", 0x0040_9100),
    ("FECS_SCTL", 0x0040_9240),
    ("FECS_IMEM_PLM", 0x0040_9280),
    ("FECS_CPUCTL_PLM", 0x0040_9288),
    ("FECS_SCTL_PLM", 0x0040_9298),
    ("PMU_SCTL", 0x0010_A240),
    ("PMU_CPUCTL", 0x0010_A100),
    ("PMU_IMEM_PLM", 0x0010_A280),
    ("PMU_CPLM", 0x0010_A288),
    ("PMU_SCTL_PLM", 0x0010_A298),
    ("PRI_RING_PROT", 0x0012_009C),
    ("PSEC_SCTL_PLM", 0x0008_7298),
];

const PASCAL_STATUS_ROWS: [(&str, u32); 13] = [
    ("OPT_GPC_DISABLE", 0x0002_1350),
    ("OPT_GPC_DISABLE_CP", 0x0002_122C),
    ("OPT_GPC_DEFECTIVE", 0x0002_15C4),
    ("OPT_TPC_DISABLE", 0x0002_1354),
    ("OPT_TPC_DISABLE_CP", 0x0002_1230),
    ("OPT_TPC_DEFECTIVE", 0x0002_15C8),
    ("OPT_PES_DISABLE", 0x0002_1690),
    ("OPT_PES_DISABLE_CP", 0x0002_1694),
    ("OPT_PES_DEFECTIVE", 0x0002_1698),
    ("CTRL_OPT_GPC", 0x0002_181C),
    ("STATUS_OPT_GPC", 0x0002_1C1C),
    ("STATUS_OPT_FBP", 0x0002_1D38),
    ("STATUS_OPT_SEC", 0x0002_1C28),
];

const PASCAL_ARRAYS: [(&str, u32, usize); 4] = [
    ("STATUS_OPT_TPC_GPC", 0x0002_1C38, 6),
    ("STATUS_OPT_PES_GPC", 0x0002_1DBC, 6),
    ("STATUS_OPT_ROP_L2_FBP", 0x0002_1D70, 6),
    ("STATUS_OPT_ZCULL_GPC", 0x0002_1CB8, 6),
];

fn pascal_die_by_boot0(boot0: u32) -> Option<PascalDie> {
    let die_id = (boot0 >> 20) & 0xfff;
    PASCAL_DIES.iter().copied().find(|d| d.die_id == die_id)
}

fn pascal_badf_tag(v: u32) -> Option<&'static str> {
    match v {
        0xFFFF_FFFF => Some("NO_DECODE"),
        0xBADF_5108 => Some("KEY_READ_PROTECT"),
        0xBADF_510C => Some("SPEEDO_IDDQ_READ_PROTECT"),
        _ => badf_bucket(v),
    }
}

fn pascal_fuse_redacted(short_name: &str) -> bool {
    short_name.starts_with("OPT_PRIV_SFK_")
        || short_name.starts_with("OPT_PRIV_PDI_")
}

fn pascal_plm_note(v: u32) -> String {
    if !reg_readable(v) {
        return pascal_badf_tag(v)
            .map(|b| red(b))
            .unwrap_or_default();
    }
    let levels = |mask: u32| {
        let mut out: Vec<&str> = Vec::new();
        for (bit, name) in [(1u32, "L0"), (2, "L1"), (4, "L2")] {
            if mask & bit != 0 {
                out.push(name);
            }
        }
        if out.is_empty() {
            "none".to_string()
        } else {
            out.join("/")
        }
    };
    format!(
        "read {}, write {} (PLM bits: 1=allow)",
        levels(v & 0x7),
        levels((v >> 4) & 0x7)
    )
}

fn pascal_val(v: u32) -> String {
    match pascal_badf_tag(v) {
        Some(b) => format!("{} [{}]", hx32(v), red(b)),
        None => hx32(v),
    }
}

/// Read-only Pascal/10-series scan: key blocks, topology/OPT state, GPCCS
/// status and all 704 NV_FUSE catalog entries. No FEAT SS/OVR path exists on
/// Pascal, and no register write is performed here.
fn dump_pascal(rd: &dyn Fn(u32) -> u32) {
    let boot0 = rd(0);
    let die_id = (boot0 >> 20) & 0xfff;
    let die = pascal_die_by_boot0(boot0);
    let die_name = die
        .map(|d| d.name.to_string())
        .unwrap_or_else(|| format!("die-0x{die_id:03x}"));
    println!(
        "--- Pascal/10-series full scan (read-only; PMC_BOOT_0={} die=0x{die_id:03x} {die_name}) ---",
        hx32(boot0)
    );
    if let Some(d) = die {
        let full_tpc: usize = d.widths.iter().map(|&w| w as usize).sum();
        let width_txt = if d.widths.iter().all(|&w| w == d.widths[0]) {
            d.widths[0].to_string()
        } else {
            d.widths.iter().map(|w| w.to_string()).collect::<Vec<_>>().join("/")
        };
        println!(
            "  PASCAL DIE {}: {} GPC x {} TPC x {} SM = {} TPC / {} SM full die (Pascal table; per-card cuts come from fuse/status readback)",
            d.name,
            d.widths.len(),
            width_txt,
            d.sm_per_tpc,
            full_tpc,
            full_tpc * d.sm_per_tpc as usize
        );
    } else {
        println!("  PASCAL DIE: die 0x{die_id:03x} not in GP10x table; raw PTOP/ENUM fields below");
    }

    println!("  --- Pascal key registers (BAR0; read-only) ---");
    for (name, off) in PASCAL_KEY_ROWS {
        let v = rd(off);
        let mut notes: Vec<String> = Vec::new();
        if let Some(b) = pascal_badf_tag(v) {
            notes.push(red(b));
        } else {
            match name {
                "PTOP_DEBUG_1" => notes.push(format!("OPENGL={}", (v >> 16) & 1)),
                "PTOP_SCRATCH1" => notes.push(format!("DEVINIT_COMPLETED={}", (v >> 1) & 1)),
                "PMC_ENABLE" => notes.push(format!("PGRAPH={}", (v >> 12) & 1)),
                "FECS_OVR_QUADRO" => notes.push("FEATURE_OVERRIDE_QUADRO".to_string()),
                "FECS_OVR_DP_SPEED" => notes.push(format!(
                    "SM={} SM_OVERRIDE={} (DP=FP64)",
                    v & 1,
                    (v >> 3) & 1
                )),
                "TSTG_INFO_1" => notes.push(format!(
                    "slice={}KiB x {} slices",
                    v & 0xffff,
                    (v >> 16) & 0x1f
                )),
                n if n.ends_with("_PLM") || n == "PMU_CPLM" => notes.push(pascal_plm_note(v)),
                _ => {}
            }
        }
        let note_s = if notes.is_empty() {
            String::new()
        } else {
            format!(" [{}]", notes.join("; "))
        };
        println!("  {name:<26} {off:#010x} = {}{note_s}", hx32(v));
    }

    println!("  --- Pascal topology status/OPT (read-only; STATUS bit=1 disabled/absent) ---");
    for (name, off) in PASCAL_STATUS_ROWS {
        println!("  {name:<26} {off:#010x} = {}", pascal_val(rd(off)));
    }
    for (name, base, count) in PASCAL_ARRAYS {
        let mut cells = String::new();
        for i in 0..count {
            cells.push_str(&format!(" {}", pascal_val(rd(base + 4 * i as u32))));
        }
        println!("  {name}[0..{}]:{cells}", count - 1);
    }

    let ptop_gpc = rd(PTOP_SCAL_NUM_GPCS);
    let ptop_tpc = rd(PTOP_SCAL_TPC_GPC);
    let enum_gpc = rd(RING_ENUM_GPC);
    if let Some(d) = die {
        if reg_readable(ptop_gpc) && reg_readable(ptop_tpc) && reg_readable(enum_gpc) {
            let gpc_n = enum_gpc & 0x1f;
            let tpc_n = ptop_tpc & 0x1f;
            if gpc_n != 0 {
                let active_tpc = gpc_n * tpc_n;
                println!(
                    "  PASCAL ENUM: ENUM_GPC={gpc_n} x PTOP TPC/GPC={tpc_n} -> active {active_tpc} TPC / {} SM ({} SM/TPC; ENUM=0 before PGRAPH open is expected)",
                    active_tpc * d.sm_per_tpc,
                    d.sm_per_tpc
                );
            } else {
                println!("  PASCAL ENUM: ENUM_GPC=0 (pre-open or PGRAPH not initialized)");
            }
        }
    }

    let slots = die.map(|d| d.widths.len()).unwrap_or(6).min(6);
    println!("  --- Pascal GPCCS status (GPC base 0x500000+g*0x8000; read-only status, no pointer writes) ---");
    for g in 0..slots {
        let base = 0x0050_0000u32 + (g as u32) * 0x8000;
        let regs = [
            ("ID", 0x2618u32),
            ("FS_GPC", 0x2608),
            ("CPUCTL", 0x2100),
            ("IRQSTAT", 0x2008),
            ("RSTAT0", 0x20D8),
            ("EXCI", 0x20D0),
        ];
        let mut parts: Vec<String> = Vec::new();
        for (nm, rel) in regs {
            let v = rd(base + rel);
            let bad = pascal_badf_tag(v)
                .map(|b| format!("[{}]", red(b)))
                .unwrap_or_default();
            parts.push(format!("{nm}={}{bad}", hx32(v)));
        }
        println!("  GPC{g}: {}", parts.join(" "));
    }

    println!("  --- Pascal NV_FUSE catalog (read-only; 704 named entries, 0x21000..0x21f54; names omit NV_FUSE_) ---");
    let mut entries_n = 0usize;
    let mut read_n = 0usize;
    let mut write_only_n = 0usize;
    let mut redacted_n = 0usize;
    let mut nonzero_n = 0usize;
    let mut zero_n = 0usize;
    let mut key_poison_n = 0usize;
    let mut speedo_poison_n = 0usize;
    let mut badf_other_n = 0usize;
    for line in PASCAL_FUSE_CATALOG.lines() {
        let mut it = line.split('|');
        let (Some(a), Some(acc), Some(name)) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        let Ok(addr) = u32::from_str_radix(a, 16) else {
            continue;
        };
        entries_n += 1;
        let short = name.strip_prefix("NV_FUSE_").unwrap_or(name);
        if addr == PASCAL_FUSE_WRITE_ONLY {
            write_only_n += 1;
            println!("  {addr:#010x} {short:<53} {acc:<6} = <write-only: not read>");
            continue;
        }
        let v = rd(addr);
        if pascal_fuse_redacted(short) {
            redacted_n += 1;
            read_n += 1;
            println!("  {addr:#010x} {short:<53} {acc:<6} = <redacted>");
            continue;
        }
        if let Some(b) = pascal_badf_tag(v) {
            read_n += 1;
            match b {
                "KEY_READ_PROTECT" => key_poison_n += 1,
                "SPEEDO_IDDQ_READ_PROTECT" => speedo_poison_n += 1,
                _ => badf_other_n += 1,
            }
            println!("  {addr:#010x} {short:<53} {acc:<6} = {} [{}]", hx32(v), red(b));
            continue;
        }
        read_n += 1;
        if v == 0 {
            zero_n += 1;
        } else {
            nonzero_n += 1;
        }
        println!("  {addr:#010x} {short:<53} {acc:<6} = {}", hx32(v));
    }
    println!(
        "  PASCAL FUSE SUMMARY: entries={entries_n} read={read_n} write_only={write_only_n} redacted={redacted_n} nonzero={nonzero_n} zero={zero_n} poison_key={key_poison_n} poison_speedo_iddq={speedo_poison_n} badf_other={badf_other_n}"
    );
    println!("  note: 0x2100c FUSEWDATA is write-only and is not read; SFK/PDI values are redacted");
    println!("  note: 0xbadf5108 (KEY group) / 0xbadf510c (SPEEDO/IDDQ) are L0 read-protect poison, not data");
    println!("  note: OPT_*_DEFECTIVE=0 is NOT a hardware-health proof (GP104 G2 GPCCS IMEM defect counterexample)");
    println!("  note: Pascal has no FEAT SS0/SS1/OVR unlock path and no FLR; VBIOS DEVINIT/VDE injection remains research-only");
}

fn fuse_window_base(fam: &str) -> u32 {
    if fam == "turing" || fam == "pascal" {
        0x0002_1000
    } else {
        0x0082_0000
    }
}

fn dump_fuse_window(rd: &dyn Fn(u32) -> u32, fam: &str) -> Vec<(u32, u32)> {
    const BASE: u32 = 0x0082_0000;
    const END: u32 = 0x0082_5FFC;
    let turing = fam == "turing";
    let pascal = fam == "pascal";
    if !(turing || pascal || fam == "ampere" || fam == "ada" || fam == "hopper" || fam.starts_with("blackwell")) {
        println!(
            "\n--- FUSE WINDOW SWEEP (read-only) {BASE:#010x}..{:#010x} ---",
            END + 3
        );
        println!("  skipped: the 0x820000 fuse/FEAT aperture is not mapped on this family");
        return Vec::new();
    }
    let (base, end, scanned) = if pascal {
        (
            PASCAL_FUSE_BASE,
            PASCAL_FUSE_END,
            ((PASCAL_FUSE_END - PASCAL_FUSE_BASE) / 4) as usize, // minus 0x2100c write-only
        )
    } else {
        let b = fuse_window_base(fam);
        (b, b + (END - BASE), ((END - BASE) / 4 + 1) as usize)
    };
    println!("\n--- FUSE WINDOW SWEEP (read-only) {base:#010x}..{:#010x} ---", end + 3);
    if turing {
        println!(
            "  note: Turing option bank is the GA100 layout at -0x7FF000; 0x820000..0x825fff is not the live option surface on this family"
        );
    }
    if pascal {
        println!(
            "  note: Pascal NV_FUSE block (704 named entries in the default scan); 0x2100c FUSEWDATA is write-only and is not read"
        );
    }
    let probe = rd(base);
    if !reg_readable(probe) {
        println!(
            "  skipped: {base:#010x} reads {} (fuse window absent or blanked on this card)",
            hx32(probe)
        );
        return Vec::new();
    }
    let mut hits: Vec<(u32, u32)> = Vec::new();
    let mut priv_n = 0usize;
    let mut undec = 0usize;
    let mut swept = 0usize;
    let mut other = 0usize;
    for off in (base..=end).step_by(4) {
        if pascal && off == PASCAL_FUSE_WRITE_ONLY {
            continue;
        }
        let v = rd(off);
        if v == 0 {
            continue;
        }
        hits.push((off, v));
        let tag = if pascal { pascal_badf_tag(v) } else { badf_bucket(v) };
        match tag {
            Some("PRIV_VIOLATION") => priv_n += 1,
            Some("UNDECODED") => undec += 1,
            Some("FLOORSWEPT") => swept += 1,
            Some("KEY_READ_PROTECT") | Some("SPEEDO_IDDQ_READ_PROTECT") => {}
            Some("NO_DECODE") => {}
            Some(_) => other += 1,
            None => {}
        }
    }
    let mut i = 0usize;
    while i < hits.len() {
        let run_start = i;
        let mut j = i + 1;
        while j < hits.len() && hits[j].0 == hits[j - 1].0 + 4 {
            j += 1;
        }
        let run = &hits[run_start..j];
        println!(
            "  WIN {}..{} ({} nonzero word(s))",
            off_h(run[0].0),
            off_h(run[run.len() - 1].0),
            run.len()
        );
        for chunk in run.chunks(8) {
            print!("    {}", off_h(chunk[0].0));
            for &(_, v) in chunk {
                print!(" {}", cell_val(v));
            }
            println!();
        }
        i = j;
    }
    println!(
        "  summary: {}/{} nonzero; badf buckets: priv={priv_n} undecoded={undec} floorswept={swept} other={other}",
        hits.len(),
        scanned
    );
    hits
}

struct FuseJson<'a> {
    die: &'a str,
    device_id: Option<u16>,
    pdi: Option<u64>,
    rows: &'a [(u32, u32)],
    rows_sha256: Option<&'a str>,
    scope: &'a str,
    window_base: u32,
    window: &'a [(u32, u32)],
}

/// One JSON object per card, for offline differential work. Raw rows are
/// device-unique material: the note says so, and no automatic upload exists.
fn write_fuse_json(
    base_path: &str,
    gpu_index: usize,
    total: usize,
    data: &FuseJson<'_>,
) -> std::io::Result<()> {
    let path = if total <= 1 {
        base_path.to_string()
    } else {
        match base_path.rfind('.') {
            Some(p) if p > 0 => format!(
                "{}-gpu{}{}",
                &base_path[..p],
                gpu_index + 1,
                &base_path[p..]
            ),
            _ => format!("{base_path}-gpu{}", gpu_index + 1),
        }
    };
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str("  \"schema\": \"nvuu-ssdiag-fuse/1\",\n");
    s.push_str(&format!(
        "  \"tool\": \"ssdiag\",\n  \"version\": \"{}\",\n  \"gpu_index\": {},\n",
        env!("CARGO_PKG_VERSION"),
        gpu_index
    ));
    s.push_str(&format!("  \"die\": \"{}\",\n", data.die));
    match data.device_id {
        Some(d) => s.push_str(&format!("  \"device_id\": \"{d:#06x}\",\n")),
        None => s.push_str("  \"device_id\": null,\n"),
    }
    match data.pdi {
        Some(p) => s.push_str(&format!("  \"pdi\": \"{p:#018x}\",\n")),
        None => s.push_str("  \"pdi\": null,\n"),
    }
    match data.rows_sha256 {
        Some(h) => s.push_str(&format!("  \"rows_sha256\": \"{h}\",\n")),
        None => s.push_str("  \"rows_sha256\": null,\n"),
    }
    s.push_str(&format!("  \"rows_scope\": \"{}\",\n", data.scope));
    s.push_str(&format!(
        "  \"window_base\": \"{:#010x}\",\n",
        data.window_base
    ));
    s.push_str("  \"note\": \"raw row values may be device-unique; share the hash/PDI alone if unsure\",\n");
    s.push_str("  \"rows\": [");
    for (i, (row, val)) in data.rows.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "\n    {{\"row\": \"{row:#05x}\", \"value\": \"{val:#010x}\"}}"
        ));
    }
    if !data.rows.is_empty() {
        s.push_str("\n  ");
    }
    s.push_str("],\n");
    s.push_str("  \"window\": [");
    for (i, (off, val)) in data.window.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "\n    {{\"offset\": \"{off:#010x}\", \"value\": \"{val:#010x}\"}}"
        ));
    }
    if !data.window.is_empty() {
        s.push_str("\n  ");
    }
    s.push_str("]\n}\n");
    std::fs::write(&path, s)?;
    println!("FUSE JSON: wrote {} ({} rows, {} window words)", path, data.rows.len(), data.window.len());
    Ok(())
}

/// Walk the card's BAR0 candidates smallest-size first; the PMC sanity read
/// arbitrates. A non-degenerate BOOT_0 on an unknown die still wins as a
/// fallback (diagnosis-only) - the die table must not veto a card. A
/// degenerate pick (all-0/all-1) is remembered only as a last resort.
/// BAR0 for a device PnP handed us no log config for: read it from config
/// space via ECAM and size it with the standard all-ones probe (restored
/// immediately). Reached for a known bdf only; the full run calls it after
/// the transport is up, before the BAR0 gate, for every function PnP left
/// without a BAR0-class window. Capped at 16 MiB - that is all
/// `walk_candidates` maps anyway.
fn bar0_from_config(drv: &dyn Phys, instance: &str, bdf: Option<(u32, u32, u32)>) -> Option<(u64, u64)> {
    let did = dev_id_from(instance)?;
    let (bus, dev, func) = bdf?;
    let mcfg = mcfg_base_for(bus)?;
    let ecam = mcfg + ((bus as u64) << 20) + ((dev as u64) << 15) + ((func as u64) << 12);
    let win = drv.map_physical(ecam, 1).ok()?;
    let rd = |off: u32| win.read32(off);
    let wr = |off: u32, v: u32| win.write32(off, v);
    let idw = rd(0);
    if idw & 0xffff != 0x10de || (idw >> 16) as u16 != did {
        return None;
    }
    let lo = rd(0x10);
    let is64 = (lo >> 1) & 0x3 == 0x2;
    let hi = if is64 { rd(0x14) } else { 0 };
    if lo == 0 || lo == 0xFFFF_FFFF || lo & 0x1 != 0 {
        return None; // unassigned or not a memory BAR
    }
    // Save Command and disable memory decode while sizing the BAR, then
    // restore both BAR and Command and read back-verify the restore. A
    // failed restore must not leave the device decoding a probe address.
    let cmd = rd(0x04);
    let cmd_probe = cmd & !0x0002;
    if cmd_probe != cmd {
        wr(0x04, cmd_probe);
    }
    wr(0x10, 0xFFFF_FFFF);
    let mask = rd(0x10);
    wr(0x10, lo);
    if cmd_probe != cmd {
        wr(0x04, cmd);
    }
    let cmd_rb = rd(0x04);
    let bar_rb = rd(0x10);
    if (cmd_rb & 0xffff) != (cmd & 0xffff) || ((bar_rb ^ lo) & !0xf) != 0 {
        eprintln!(
            "CRITICAL: BAR0 config probe restore verification FAILED for {instance} at {bus:02x}:{dev:02x}.{func}: command {cmd:#06x}->{cmd_rb:#06x}, bar0 {lo:#010x}->{bar_rb:#010x}"
        );
        return None;
    }
    if mask == 0 || mask == 0xFFFF_FFFF {
        return None;
    }
    // size mask: the low 4 bits are flags and always read back 0
    let size = ((!(mask & !0xf)).wrapping_add(1) as u64).clamp(0x1_0000, 0x100_0000);
    let base = (lo & !0xf) as u64 | ((hi as u64) << 32);
    if base == 0 {
        return None;
    }
    Some((base, base + size - 1))
}

/// Recover BAR0 from config space for every function PnP left without a
/// BAR0-class window, then drop the ones still without one. The recovery
/// callback is the transport-dependent ECAM probe; keeping it a parameter
/// lets the ordering (recover, then gate) be tested without a driver.
/// Returns the IDs dropped by the gate.
fn recover_bar0_and_gate<F>(gpus: &mut Vec<Gpu>, mut recover: F) -> Vec<String>
where
    F: FnMut(&Gpu) -> Option<(u64, u64)>,
{
    for g in gpus.iter_mut() {
        if !g.bar0_candidates().is_empty() {
            continue;
        }
        match recover(g) {
            Some(r) => {
                println!(
                    "{}: no PnP BAR0-class window - recovered from config space: {}-{} ({} MiB)",
                    g.id,
                    hxaddr(r.0),
                    hxaddr(r.1),
                    (r.1 - r.0 + 1) >> 20
                );
                g.ranges.push(r);
            }
            None => println!(
                "{}: no PnP BAR0-class window and config-space recovery failed",
                g.id
            ),
        }
    }
    let mut dropped = Vec::new();
    gpus.retain(|g| {
        let keep = !g.bar0_candidates().is_empty();
        if !keep {
            dropped.push(g.id.clone());
        }
        keep
    });
    dropped
}

/// Execute the explicitly requested raw BAR0 operations (in argument order
/// for writes, then reads), collecting output so a timing-sensitive caller
/// can run the sequence without console I/O in the middle. `guard_alive`
/// keeps the historical per-operation PMC_BOOT_0 check for the full probe;
/// the raw fast path verifies PMC_BOOT_0 once before entering and lets the
/// per-write read-back catch a vanished window.
fn execute_raw_actions(
    rd: &dyn Fn(u32) -> u32,
    wr: &dyn Fn(u32, u32),
    boot0: u32,
    pokes: &[(u32, u32)],
    read_offsets: &[u32],
    guard_alive: bool,
) -> (i32, Vec<String>) {
    let mut rc = 0;
    let mut lines: Vec<String> = Vec::new();
    if !pokes.is_empty() {
        // 0.8.9: arbitrary in-vivo writes through the same pmxdrv transport
        // the diagnostics use - lands regardless of the NVIDIA driver's state
        // (the #286 bench: Code 43 + basic display, gate open, SS/PLM
        // editable). Read-back is the only success criterion (constitution
        // #1); a mismatch means the write was dropped (PLM filter) or masked,
        // never that it "probably worked".
        lines.push(format!(
            "{}: {} write(s), executed in order - a wrong offset can hang the box (recovery = hard reset; unlock state survives reboots, rail-off clears)",
            yellow("poke"),
            pokes.len()
        ));
        for &(off, val) in pokes {
            if guard_alive && !bar0_alive(rd, boot0) {
                lines.push(format!(
                    "poke {off:#x} <- {val:#x} REFUSED: BAR0 unmapped/teardown (PMC_BOOT_0={})",
                    hx32(rd(0))
                ));
                rc = 1;
                break;
            }
            wr(off, val);
            if guard_alive && !bar0_alive(rd, boot0) {
                lines.push(format!(
                    "poke {off:#x} <- {val:#x} readback INVALID: BAR0 unmapped/teardown after write (PMC_BOOT_0={})",
                    hx32(rd(0))
                ));
                rc = 1;
                break;
            }
            let rb = rd(off);
            let ok = rb == val;
            lines.push(format!(
                "poke {:#x} <- {:#x} -> readback {}",
                off,
                val,
                if ok {
                    green("OK")
                } else {
                    red(&format!("MISMATCH {rb:#x} (dropped or masked - PLM filter?)"))
                }
            ));
            if !ok {
                rc = 1;
            }
        }
    }
    if !read_offsets.is_empty() {
        lines.push(format!("read: {} offset(s), read-only", read_offsets.len()));
        for &off in read_offsets {
            if guard_alive {
                let alive = bar0_alive(rd, boot0);
                let v = rd(off);
                if !alive {
                    lines.push(format!(
                        "read {off:#x} = {} [BAR0 UNMAPPED/TEARDOWN: PMC_BOOT_0={} - fill, not silicon state]",
                        hx32(v),
                        hx32(rd(0))
                    ));
                    rc = 1;
                } else {
                    lines.push(format!("read {:#x} = {}", off, hx32(v)));
                }
            } else {
                let v = rd(off);
                lines.push(format!("read {:#x} = {}", off, hx32(v)));
            }
        }
    }
    (rc, lines)
}

/// Read-only raw timeline probe (`--raw-watch`): map BAR0 once and poll the
/// requested --read-offset words, printing every value change with an elapsed
/// millisecond timestamp. Used to observe driver-restart timelines without the
/// full diagnostic dump; performs no writes.
fn run_raw_watch_fast(mut gpus: Vec<Gpu>, read_offsets: &[u32], duration_ms: u64) -> i32 {
    use std::io::Write;
    let preopened = match require_admin_or_borrowed() {
        Ok(d) => d,
        Err(code) => return code,
    };
    let drv = match ensure_driver(preopened) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let dropped = recover_bar0_and_gate(&mut gpus, |g| {
        bar0_from_config(drv.as_ref(), &g.id, g.bdf)
    });
    if gpus.is_empty() {
        eprintln!("no NVIDIA function with a BAR0-class (>=16 MiB) window found");
        for id in &dropped {
            eprintln!("  {id}: no BAR0-class range after config-space recovery");
        }
        return 2;
    }
    let mut rc = 0;
    for g in gpus.iter_mut() {
        let Some((bar0, win, boot0)) = walk_candidates(drv.as_ref(), g) else {
            eprintln!("raw-watch: {}: no candidate range decoded as an NVIDIA PMC - skipped", g.id);
            rc = 1;
            continue;
        };
        print_ecam_dump(drv.as_ref(), g, "raw-watch");
        if boot0 == 0xFFFF_FFFF || boot0 == 0 {
            eprintln!(
                "raw-watch: {}: BAR0 reads {} - device not accessible (D3 / MEM decode off / disabled); no poll",
                g.id,
                if boot0 == 0 { "all zeros" } else { "all ones" }
            );
            rc = 1;
            continue;
        }
        let rd = |off: u32| win.read32(off);
        if !bar0_alive(&rd, boot0) {
            eprintln!(
                "raw-watch: {}: BAR0 identity changed (PMC_BOOT_0={}, expected {}) - skipped",
                g.id,
                hx32(rd(0)),
                hx32(boot0)
            );
            rc = 1;
            continue;
        }
        println!(
            "raw-watch: {} BAR0={} PMC_BOOT_0={} duration={}ms offsets={}",
            g.id,
            hxaddr(bar0),
            hx32(boot0),
            duration_ms,
            read_offsets.len()
        );
        let mut prev: Vec<u32> = read_offsets.iter().map(|&off| rd(off)).collect();
        for (off, &v) in read_offsets.iter().zip(prev.iter()) {
            println!("[+0.000ms] read 0x{off:08x} = {}", hx32(v));
        }
        let _ = std::io::stdout().flush();
        let start = std::time::Instant::now();
        let deadline = std::time::Duration::from_millis(duration_ms);
        while start.elapsed() < deadline {
            for (i, &off) in read_offsets.iter().enumerate() {
                let v = rd(off);
                if v != prev[i] {
                    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
                    println!(
                        "[+{elapsed:.3}ms] read 0x{off:08x} = {} (was {})",
                        hx32(v),
                        hx32(prev[i])
                    );
                    let _ = std::io::stdout().flush();
                    prev[i] = v;
                }
            }
            std::hint::spin_loop();
        }
        println!("raw-watch: done ({} ms)", duration_ms);
    }
    rc
}

/// Timing-sensitive raw fast path (`--raw-io`): skip inventory, platform
/// gates, the full register dump and the one-shot pipeline poll; ensure the
/// transport, recover/map BAR0 and execute only the requested raw writes and
/// reads. Output is buffered across the action sequence so console I/O cannot
/// skew the timing between operations. Every write still gets its own
/// read-back, and the BAR0 identity is checked once at entry.
fn run_raw_io_fast(
    mut gpus: Vec<Gpu>,
    pokes: &[(u32, u32)],
    read_offsets: &[u32],
    select_given: bool,
) -> i32 {
    let preopened = match require_admin_or_borrowed() {
        Ok(d) => d,
        Err(code) => return code,
    };
    let drv = match ensure_driver(preopened) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let dropped = recover_bar0_and_gate(&mut gpus, |g| {
        bar0_from_config(drv.as_ref(), &g.id, g.bdf)
    });
    if gpus.is_empty() {
        eprintln!("no NVIDIA function with a BAR0-class (>=16 MiB) window found");
        for id in &dropped {
            eprintln!("  {id}: no BAR0-class range after config-space recovery");
        }
        return 2;
    }
    if !pokes.is_empty() && gpus.len() > 1 && !select_given {
        eprintln!(
            "REFUSED: {} NVIDIA GPUs discovered and no --select given - write modes would hit every card; pass --select <substr>",
            gpus.len()
        );
        return 2;
    }
    let mut rc = 0;
    for g in gpus.iter_mut() {
        let Some((bar0, win, mut boot0)) = walk_candidates(drv.as_ref(), g) else {
            eprintln!("raw-io: {}: no candidate range decoded as an NVIDIA PMC - skipped", g.id);
            rc = 1;
            continue;
        };
        print_ecam_dump(drv.as_ref(), g, "raw-io");
        if boot0 == 0xFFFF_FFFF || boot0 == 0 {
            boot0 = maybe_auto_rescue_dead_bar0(drv.as_ref(), g, bar0, boot0, &win);
        }
        if boot0 == 0xFFFF_FFFF || boot0 == 0 {
            eprintln!(
                "raw-io: {}: BAR0 reads {} - device not accessible (D3 / MEM decode off / disabled / power-gated); no blind write",
                g.id,
                if boot0 == 0 { "all zeros" } else { "all ones" }
            );
            rc = 1;
            continue;
        }
        let rd = |off: u32| win.read32(off);
        let wr = |off: u32, v: u32| win.write32(off, v);
        if !bar0_alive(&rd, boot0) {
            eprintln!(
                "raw-io: {}: PMC_BOOT_0 now reads {} (expected {}) - BAR0 unmapped/teardown, skipping",
                g.id,
                hx32(rd(0)),
                hx32(boot0)
            );
            rc = 1;
            continue;
        }
        println!(
            "raw-io: {} BAR0={} PMC_BOOT_0={}",
            g.id,
            hxaddr(bar0),
            hx32(boot0)
        );
        let (op_rc, lines) = execute_raw_actions(&rd, &wr, boot0, pokes, read_offsets, false);
        for line in lines {
            println!("{line}");
        }
        if op_rc != 0 {
            rc = 1;
        }
    }
    rc
}

const HIGH_PRIORITY_CLASS: u32 = 0x0000_0080;
const THREAD_PRIORITY_TIME_CRITICAL: i32 = 15;
const THREAD_PRIORITY_HIGHEST: i32 = 2;

/// Raise the polling/write thread for the sub-second OVR race. Windows'
/// default client quantum can preempt a normal-priority user thread for
/// several milliseconds; HIGH_PRIORITY_CLASS + TIME_CRITICAL keeps the
/// busy-poll loop scheduled contiguously. This does not change kernel/PnP
/// worker priority, so the timing margins still matter.
fn raise_race_priority() -> String {
    unsafe {
        let p = win::SetPriorityClass(win::GetCurrentProcess(), HIGH_PRIORITY_CLASS);
        let p_msg = if p != 0 {
            "process=HIGH_PRIORITY_CLASS".to_string()
        } else {
            format!("process=HIGH failed(win32 {})", last_err())
        };
        let t = win::SetThreadPriority(win::GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        if t != 0 {
            format!("{p_msg} thread=TIME_CRITICAL")
        } else {
            let e = last_err();
            if win::SetThreadPriority(win::GetCurrentThread(), THREAD_PRIORITY_HIGHEST) != 0 {
                format!("{p_msg} thread=HIGHEST (TIME_CRITICAL failed {e})")
            } else {
                format!("{p_msg} thread=priority failed({e})")
            }
        }
    }
}

const CM_PROB_DISABLED: u32 = 0x16;

fn pnp_problem_is_disabled(problem: u32) -> bool {
    problem == CM_PROB_DISABLED
}

fn pnp_devnode_status_by_id(id: &str) -> Option<(u32, u32)> {
    let mut idw = wide(id);
    let mut devinst = 0u32;
    let cr = unsafe { cm::CM_Locate_DevNodeW(&mut devinst, idw.as_mut_ptr(), 0) };
    if cr != cm::CR_SUCCESS {
        return None;
    }
    let mut status = 0u32;
    let mut problem = 0u32;
    let cr = unsafe { cm::CM_Get_DevNode_Status(&mut status, &mut problem, devinst, 0) };
    if cr == cm::CR_SUCCESS {
        Some((status, problem))
    } else {
        None
    }
}

struct OvrTimeline {
    t0: std::time::Instant,
    sync_offset: u32,
    last_sync: u32,
    // Default sync polls the adjacent WPR_ALLOW_WRITE register too: on
    // Windows Turing legacy the READ register reports 0x08000f00 at T_gsp
    // while WRITE reports 0x08000800, and lock is 0xf80 / 0x880.
    sync2_offset: Option<u32>,
    last_sync2: Option<u32>,
    wpr1_lo: u32,
    next_poll: std::time::Instant,
    events: Vec<String>,
}

impl OvrTimeline {
    fn new(
        t0: std::time::Instant,
        sync_offset: u32,
        sync_start: u32,
        sync2: Option<(u32, u32)>,
        wpr1_start: u32,
    ) -> Self {
        let (sync2_offset, last_sync2) = match sync2 {
            Some((off, val)) => (Some(off), Some(val)),
            None => (None, None),
        };
        Self {
            t0,
            sync_offset,
            last_sync: sync_start,
            sync2_offset,
            last_sync2,
            wpr1_lo: wpr1_start,
            next_poll: t0,
            events: Vec::new(),
        }
    }

    fn rel(&self, at: std::time::Instant) -> String {
        let ms = at.saturating_duration_since(self.t0).as_secs_f64() * 1000.0;
        format!("[+{ms:.3}ms]")
    }

    fn note(&mut self, at: std::time::Instant, msg: String) {
        let rel = self.rel(at);
        self.events.push(format!("{rel} {msg}"));
    }

    /// Human-readable polled sync state: pair mode names READ/WRITE, and
    /// single/custom mode prints `sync(...)` instead of mislabelling the
    /// offset as WPR_ALLOW_READ with a debug `WRITE=None`.
    fn sync_status_desc(&self) -> String {
        match (self.sync2_offset, self.last_sync2) {
            (Some(off2), Some(v2)) => format!(
                "READ({:#x})={:#010x} WRITE({off2:#x})={v2:#010x}",
                self.sync_offset, self.last_sync
            ),
            _ => format!("sync({:#x})={:#010x}", self.sync_offset, self.last_sync),
        }
    }

    fn poll(&mut self, rd: &dyn Fn(u32) -> u32, now: std::time::Instant) {
        if now < self.next_poll {
            return;
        }
        self.next_poll = now + std::time::Duration::from_micros(500);
        let v = rd(self.sync_offset);
        if v != self.last_sync {
            let old = self.last_sync;
            self.last_sync = v;
            let msg = format!(
                "WPR sync reg({:#x}) {:#010x} -> {:#010x}",
                self.sync_offset, old, v
            );
            self.note(now, msg);
        }
        if let Some(off2) = self.sync2_offset {
            let v2 = rd(off2);
            if Some(v2) != self.last_sync2 {
                let old = self.last_sync2.unwrap_or(0);
                self.last_sync2 = Some(v2);
                let msg = format!(
                    "WPR_ALLOW_WRITE({off2:#x}) {old:#010x} -> {v2:#010x}"
                );
                self.note(now, msg);
            }
        }
        let lo = rd(OVR_WPR1_LO);
        if lo != self.wpr1_lo {
            let old = self.wpr1_lo;
            self.wpr1_lo = lo;
            let msg = format!("WPR1_LO({OVR_WPR1_LO:#x}) {old:#010x} -> {lo:#010x}");
            self.note(now, msg);
        }
    }

    fn wait_until(
        &mut self,
        rd: &dyn Fn(u32) -> u32,
        deadline: std::time::Instant,
        mon: &mut OvrMonitor,
    ) -> Result<(), String> {
        loop {
            let now = std::time::Instant::now();
            if now >= deadline {
                break;
            }
            self.poll(rd, now);
            mon.poll(self, now);
            if let Some(reason) = mon.abort_reason() {
                return Err(reason);
            }
            std::hint::spin_loop();
        }
        let now = std::time::Instant::now();
        self.poll(rd, now);
        mon.poll(self, now);
        if let Some(reason) = mon.abort_reason() {
            return Err(reason);
        }
        Ok(())
    }

    fn wait_for_tgsp(
        &mut self,
        rd: &dyn Fn(u32) -> u32,
        deadline: std::time::Instant,
        target: u32,
        start: u32,
        start2: Option<u32>,
        mon: &mut OvrMonitor,
    ) -> Result<Option<std::time::Instant>, String> {
        let start_match = ovr_tgsp_pair_seen(start, start2, target);
        let mut saw_nonmatch = !start_match;
        loop {
            let now = std::time::Instant::now();
            if now >= deadline {
                self.poll(rd, now);
                mon.poll(self, now);
                if let Some(reason) = mon.abort_reason() {
                    return Err(reason);
                }
                return Ok(None);
            }
            self.poll(rd, now);
            mon.poll(self, now);
            if let Some(reason) = mon.abort_reason() {
                return Err(reason);
            }
            let matched = ovr_tgsp_pair_seen(self.last_sync, self.last_sync2, target);
            if matched && (!start_match || saw_nonmatch) {
                return Ok(Some(now));
            }
            if !matched {
                saw_nonmatch = true;
            }
            std::hint::spin_loop();
        }
    }

    fn lock_seen(&self, sync_value: u32, lock_mask: u32) -> bool {
        ovr_lock_seen(self.last_sync, sync_value, lock_mask)
            || self
                .last_sync2
                .map_or(false, |v| ovr_lock_seen(v, sync_value, lock_mask))
    }

    fn wait_for_lock(
        &mut self,
        rd: &dyn Fn(u32) -> u32,
        deadline: std::time::Instant,
        sync_value: u32,
        lock_mask: u32,
        mon: &mut OvrMonitor,
    ) -> Result<Option<std::time::Instant>, String> {
        loop {
            let now = std::time::Instant::now();
            self.poll(rd, now);
            mon.poll(self, now);
            if let Some(reason) = mon.abort_reason() {
                return Err(reason);
            }
            if self.lock_seen(sync_value, lock_mask) {
                return Ok(Some(now));
            }
            if now >= deadline {
                return Ok(None);
            }
            std::hint::spin_loop();
        }
    }
}

struct OvrTriggerState {
    child: std::process::Child,
    /// Default pnputil trigger: parse known error text that can accompany exit
    /// code 0. Custom --trigger-cmd wrappers are judged by exit code only.
    pnputil: bool,
    log_path: std::path::PathBuf,
    exit: Option<std::process::ExitStatus>,
    exit_at: Option<std::time::Instant>,
    output: Option<String>,
    hint: Option<&'static str>,
    wait_error: Option<String>,
    next_check: std::time::Instant,
}

impl OvrTriggerState {
    fn new(
        child: std::process::Child,
        pnputil: bool,
        log_path: std::path::PathBuf,
        now: std::time::Instant,
    ) -> Self {
        Self {
            child,
            pnputil,
            log_path,
            exit: None,
            exit_at: None,
            output: None,
            hint: None,
            wait_error: None,
            next_check: now,
        }
    }

    fn load_output(&mut self) {
        let text = std::fs::read_to_string(&self.log_path).unwrap_or_default();
        if self.pnputil {
            self.hint = pnputil_failure_hint(&text);
        }
        self.output = Some(text);
    }

    fn exited(&self) -> bool {
        self.exit.is_some()
    }

    fn exit_code(&self) -> Option<i32> {
        self.exit.as_ref().and_then(|st| st.code())
    }

    fn success(&self) -> bool {
        self.exit.as_ref().map_or(false, |st| st.success())
    }

    fn poll(&mut self, now: std::time::Instant) -> Option<String> {
        if self.exit.is_some() || self.wait_error.is_some() {
            return None;
        }
        if now < self.next_check {
            return None;
        }
        self.next_check = now + std::time::Duration::from_millis(2);
        match self.child.try_wait() {
            Ok(Some(st)) => {
                self.exit = Some(st);
                self.exit_at = Some(now);
                self.load_output();
                Some(format!(
                    "trigger exit: {:?} (real exit detected during poll; success={})",
                    st.code(),
                    st.success()
                ))
            }
            Ok(None) => None,
            Err(e) => {
                let msg = format!("trigger wait error: {e}");
                self.wait_error = Some(msg.clone());
                Some(msg)
            }
        }
    }

    fn wait_blocking(&mut self) -> Option<String> {
        if self.exit.is_some() || self.wait_error.is_some() {
            return None;
        }
        match self.child.wait() {
            Ok(st) => {
                self.exit = Some(st);
                self.exit_at = Some(std::time::Instant::now());
                self.load_output();
                Some(format!(
                    "trigger exit: {:?} (waited after timing loop; success={})",
                    st.code(),
                    st.success()
                ))
            }
            Err(e) => {
                let msg = format!("trigger wait error: {e}");
                self.wait_error = Some(msg.clone());
                Some(msg)
            }
        }
    }
}

struct OvrMonitor {
    t0: std::time::Instant,
    id: String,
    last_pnp: Option<(u32, u32)>,
    next_pnp: std::time::Instant,
    trigger: Option<OvrTriggerState>,
    abort: Option<String>,
}

impl OvrMonitor {
    fn new(
        t0: std::time::Instant,
        id: &str,
        trigger: Option<OvrTriggerState>,
        baseline_pnp: Option<(u32, u32)>,
    ) -> Self {
        Self {
            t0,
            id: id.to_string(),
            last_pnp: baseline_pnp,
            next_pnp: t0,
            trigger,
            abort: None,
        }
    }

    fn poll_pnp(&mut self, tl: &mut OvrTimeline, now: std::time::Instant) {
        let current = pnp_devnode_status_by_id(&self.id);
        if current != self.last_pnp {
            let old = self.last_pnp;
            self.last_pnp = current;
            tl.note(
                now,
                format!(
                    "PnP state: {} -> {}",
                    pnp_state_desc(old),
                    pnp_state_desc(current)
                ),
            );
        }
    }

    fn poll(&mut self, tl: &mut OvrTimeline, now: std::time::Instant) {
        let mut trigger_event = None;
        if let Some(t) = self.trigger.as_mut() {
            trigger_event = t.poll(now);
        }
        if let Some(msg) = trigger_event {
            tl.note(now, msg);
            // Refresh PnP immediately when the trigger exits (or errors), and
            // evaluate whether the exit is already a hard failure.
            self.poll_pnp(tl, now);
            self.next_pnp = now + std::time::Duration::from_millis(50);
            if let Some(t) = self.trigger.as_ref() {
                if let Some(err) = &t.wait_error {
                    self.abort = Some(format!("{err}; log: {}", t.log_path.display()));
                } else if t.exited() {
                    let elapsed_ms = t
                        .exit_at
                        .map(|at| at.saturating_duration_since(self.t0).as_secs_f64() * 1000.0)
                        .unwrap_or(0.0);
                    if let Some(reason) = trigger_abort_reason(
                        t.exit_code(),
                        t.success(),
                        t.hint,
                        self.last_pnp,
                        &t.log_path,
                        elapsed_ms,
                    ) {
                        self.abort = Some(reason);
                    }
                }
            }
        } else if now >= self.next_pnp {
            self.next_pnp = now + std::time::Duration::from_millis(50);
            self.poll_pnp(tl, now);
        }
    }

    fn abort_reason(&self) -> Option<String> {
        self.abort.clone()
    }

    fn context(&self) -> String {
        let pnp = pnp_state_desc(self.last_pnp);
        let trigger = match &self.trigger {
            Some(t) => {
                let exit = if let Some(err) = &t.wait_error {
                    format!("error ({err})")
                } else if let Some(st) = &t.exit {
                    let at_ms = t
                        .exit_at
                        .map(|at| at.saturating_duration_since(self.t0).as_secs_f64() * 1000.0)
                        .unwrap_or(0.0);
                    format!("exit {:?} at +{at_ms:.3}ms", st.code())
                } else {
                    "still running".to_string()
                };
                let hint = t.hint.map(|h| format!(", output hint={h}")).unwrap_or_default();
                format!("; trigger: {exit}{hint}; log: {}", t.log_path.display())
            }
            None => String::new(),
        };
        format!("PnP: {pnp}{trigger}")
    }

    fn trigger_output(&self) -> Option<(std::path::PathBuf, String)> {
        let t = self.trigger.as_ref()?;
        let text = t.output.clone().unwrap_or_else(|| {
            std::fs::read_to_string(&t.log_path).unwrap_or_default()
        });
        Some((t.log_path.clone(), text))
    }

    fn finish_trigger(&mut self, tl: &mut OvrTimeline) -> (String, bool) {
        if let Some(t) = self.trigger.as_mut() {
            if !t.exited() && t.wait_error.is_none() {
                if let Some(msg) = t.wait_blocking() {
                    let now = std::time::Instant::now();
                    tl.note(now, msg);
                }
            }
            if let Some(err) = &t.wait_error {
                return (err.clone(), false);
            }
            if let Some(st) = &t.exit {
                return (format!("{:?}", st.code()), st.success());
            }
        }
        ("not spawned".to_string(), false)
    }
}

/// T_gsp pair match: when both WPR_ALLOW_READ and WPR_ALLOW_WRITE are polled,
/// every polled register must match. Ada's early booter-load transient
/// (READ=0x08000e00, WRITE=0x08000800) must not trigger; the real pair is
/// (0x08000800, 0x08000800) or Turing's (0x08000f00, 0x08000800).
fn ovr_tgsp_pair_seen(v1: u32, v2: Option<u32>, target: u32) -> bool {
    ovr_tgsp_seen(v1, target) && v2.map_or(true, |v| ovr_tgsp_seen(v, target))
}

/// T_gsp marker match. Exact --sync-value always matches; the default
/// 0x08000800 also accepts the WPR2 secure-nibble variants observed on
/// Windows: Turing legacy READ reports 0x08000f00 while WRITE reports
/// 0x08000800 (Ada Linux READ reports 0x08000800 directly). The pre-T_gsp
/// Ada transient 0x08000e00 has nibble 0xe and is deliberately NOT matched.
fn ovr_tgsp_seen(v: u32, target: u32) -> bool {
    if v == target {
        return true;
    }
    target == 0x0800_0800
        && ovr_word_readable(v)
        && (v & 0x80) == 0
        && ((v & 0x0F00) == 0x0800 || (v & 0x0F00) == 0x0F00)
}

/// WPR1-lock match: all bits of sync_value must still be present and the
/// lock_mask bit(s) must be set. This accepts 0x08000880 and the Turing READ
/// variant 0x08000f80 while rejecting 0x08000080 and 0x08000e00.
fn ovr_lock_seen(v: u32, sync_value: u32, lock_mask: u32) -> bool {
    let need = sync_value | lock_mask;
    ovr_word_readable(v) && (v & need) == need
}

fn ovr_write_verified(
    rd: &dyn Fn(u32) -> u32,
    wr: &dyn Fn(u32, u32),
    boot0: u32,
    ovr_addr: u32,
    status_addr: u32,
    status_mask: u32,
    value: u32,
    expected_status: u32,
) -> Result<(u32, u32), String> {
    if !bar0_alive(rd, boot0) {
        return Err(format!(
            "BAR0 unmapped/teardown before write (PMC_BOOT_0={})",
            hx32(rd(0))
        ));
    }
    wr(ovr_addr, value);
    let ovr_rb = rd(ovr_addr);
    let status_rb = rd(status_addr);
    if ovr_rb != value {
        return Err(format!(
            "OVR write {value:#010x} readback {ovr_rb:#010x} MISMATCH (PLM filter? RECONFIG_PLM closed?)"
        ));
    }
    if (status_rb & status_mask) != (expected_status & status_mask) {
        return Err(format!(
            "STATUS after OVR={value:#010x} readback {status_rb:#010x}, expected&{:#x}={:#010x}",
            status_mask,
            expected_status & status_mask
        ));
    }
    Ok((ovr_rb, status_rb))
}

/// Write one phase value to every selected GPC OVR register and read back
/// both OVR and the masked STATUS word. Multi-GPC phases stop on the first
/// mismatch; the caller unwinds all targets to their original OVR on failure.
#[derive(Clone, Copy)]
enum OvrPhase {
    Drop,
    Target,
}

fn ovr_plan_addrs(plan: &OvrPlan) -> (u32, u32) {
    (
        OVR_GPC_BASE + 4 * plan.gpc as u32,
        OVR_STATUS_BASE + 4 * plan.gpc as u32,
    )
}

fn ovr_write_plans_phase(
    rd: &dyn Fn(u32) -> u32,
    wr: &dyn Fn(u32, u32),
    boot0: u32,
    plans: &[OvrPlan],
    phase: OvrPhase,
) -> Result<Vec<(u32, u32)>, String> {
    let mut results = Vec::with_capacity(plans.len());
    for plan in plans {
        let (ovr_addr, status_addr) = ovr_plan_addrs(plan);
        let (value, expected_status) = match phase {
            OvrPhase::Drop => (plan.drop_ovr, plan.status_drop),
            OvrPhase::Target => (plan.target_ovr, plan.status_target),
        };
        let res = ovr_write_verified(
            rd,
            wr,
            boot0,
            ovr_addr,
            status_addr,
            plan.mask,
            value,
            expected_status,
        )
        .map_err(|e| format!("GPC{}: {e}", plan.gpc))?;
        results.push(res);
    }
    Ok(results)
}

fn restore_original_ovrs(
    rd: &dyn Fn(u32) -> u32,
    wr: &dyn Fn(u32, u32),
    boot0: u32,
    plans: &[OvrPlan],
) -> String {
    if !bar0_alive(rd, boot0) {
        return format!(
            "cleanup: BAR0 unmapped/teardown (PMC_BOOT_0={}) - OVR not restored",
            hx32(rd(0))
        );
    }
    let mut parts = Vec::new();
    for plan in plans {
        let (ovr_addr, _) = ovr_plan_addrs(plan);
        wr(ovr_addr, plan.ovr_orig);
        let rb = rd(ovr_addr);
        if rb == plan.ovr_orig {
            parts.push(format!(
                "GPC{} OVR restored to {:#x} (readback {:#x})",
                plan.gpc, plan.ovr_orig, rb
            ));
        } else {
            parts.push(format!(
                "GPC{} OVR restore MISMATCH wrote {:#x}, readback {:#x}",
                plan.gpc, plan.ovr_orig, rb
            ));
        }
    }
    format!("cleanup: {}", parts.join("; "))
}

const OVR_DISABLE_TIMEOUT_MS: u64 = 10000;

fn pnputil_path() -> std::path::PathBuf {
    let root = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
    root.join("System32").join("pnputil.exe")
}

/// pnputil can print a failure such as "Access is denied." and still return
/// exit code 0 (field report #484). Treat known failure text as a signal, not
/// as a replacement for the PnP state query.
fn pnputil_failure_hint(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    if lower.contains("access is denied")
        || text.contains("拒绝访问")
        || lower.contains("отказано в доступе")
    {
        Some("access denied")
    } else if lower.contains("failed to") || lower.contains("error:") {
        Some("pnputil reported an error")
    } else {
        None
    }
}

fn output_tail(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return "(empty)".to_string();
    }
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let mut chars: Vec<char> = trimmed.chars().collect();
    let start = chars.len().saturating_sub(max_chars);
    chars.drain(..start);
    format!("...{}", chars.into_iter().collect::<String>())
}

fn pnp_state_desc(state: Option<(u32, u32)>) -> String {
    match state {
        Some((status, problem)) if pnp_problem_is_disabled(problem) => {
            format!("status={status:#010x} problem={problem} (CM_PROB_DISABLED)")
        }
        Some((status, problem)) => format!("status={status:#010x} problem={problem}"),
        None => "unavailable".to_string(),
    }
}

static OVR_LOG_SEQ: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0);

fn ovr_log_path(kind: &str) -> std::path::PathBuf {
    let n = OVR_LOG_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("ssdiag-{kind}-{}-{n}.log", std::process::id()))
}

fn write_ovr_log(kind: &str, header: &str, body: &str) -> std::path::PathBuf {
    let path = ovr_log_path(kind);
    let mut text = format!("# {header}\n");
    text.push_str(body);
    if !text.ends_with('\n') {
        text.push('\n');
    }
    if let Err(e) = std::fs::write(&path, text) {
        eprintln!("  WARNING: could not write {}: {e}", path.display());
    }
    path
}

fn combined_output(stdout: &[u8], stderr: &[u8]) -> String {
    let mut text = String::from_utf8_lossy(stdout).into_owned();
    let err = String::from_utf8_lossy(stderr);
    if !err.is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&err);
    }
    text
}

fn trigger_abort_reason(
    exit_code: Option<i32>,
    success: bool,
    hint: Option<&str>,
    pnp: Option<(u32, u32)>,
    log_path: &std::path::Path,
    elapsed_ms: f64,
) -> Option<String> {
    if !success {
        return Some(format!(
            "trigger exited with {exit_code:?} at +{elapsed_ms:.3}ms before the race timing completed; log: {}",
            log_path.display()
        ));
    }
    if let Some(hint) = hint {
        if pnp.map_or(true, |(_, problem)| pnp_problem_is_disabled(problem)) {
            return Some(format!(
                "trigger exited 0 but its output reports {hint} and the device PnP state is still {} at +{elapsed_ms:.3}ms; log: {}",
                pnp_state_desc(pnp),
                log_path.display()
            ));
        }
    }
    None
}

/// Auto-disable a live card at stock OVR=0 before arming, then wait until
/// Windows reports CM_PROB_DISABLED. Returns the final (status, problem).
/// Captures pnputil output to a log file and does not trust exit code 0 alone
/// (pnputil can fail with "Access is denied." and still exit 0).
fn disable_device_for_ovr_race(id: &str) -> Result<(u32, u32), String> {
    use std::process::Command;
    let pnputil = pnputil_path();
    let out = Command::new(&pnputil)
        .args(["/disable-device", id])
        .output()
        .map_err(|e| format!("spawn pnputil /disable-device failed: {e}"))?;
    let text = combined_output(&out.stdout, &out.stderr);
    let path = write_ovr_log(
        "ovr-disable",
        &format!(
            "pnputil /disable-device {id} (exit {:?})",
            out.status.code()
        ),
        &text,
    );
    if !out.stdout.is_empty() {
        print!("{}", String::from_utf8_lossy(&out.stdout));
    }
    if !out.stderr.is_empty() {
        eprint!("{}", String::from_utf8_lossy(&out.stderr));
    }
    let code = out.status.code();
    if !out.status.success() {
        return Err(format!(
            "pnputil /disable-device exited with {code:?}; log: {}; output: {}",
            path.display(),
            output_tail(&text, 400)
        ));
    }
    let pnp_now = pnp_devnode_status_by_id(id);
    if let Some((st, prob)) = pnp_now {
        if pnp_problem_is_disabled(prob) {
            std::thread::sleep(std::time::Duration::from_millis(200));
            return Ok((st, prob));
        }
    }
    if let Some(hint) = pnputil_failure_hint(&text) {
        return Err(format!(
            "pnputil /disable-device reported {hint} (exit {code:?}) and the device is not CM_PROB_DISABLED (PnP: {}); log: {}; output: {}",
            pnp_state_desc(pnp_now),
            path.display(),
            output_tail(&text, 400)
        ));
    }
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_millis(OVR_DISABLE_TIMEOUT_MS);
    loop {
        let pnp_now = pnp_devnode_status_by_id(id);
        if let Some((st, prob)) = pnp_now {
            if pnp_problem_is_disabled(prob) {
                std::thread::sleep(std::time::Duration::from_millis(200));
                return Ok((st, prob));
            }
        }
        if std::time::Instant::now() >= deadline {
            return Err(format!(
                "device did not report CM_PROB_DISABLED within {OVR_DISABLE_TIMEOUT_MS} ms after pnputil /disable-device (last PnP: {}; pnputil exit {code:?} is not a success proof); log: {}; output: {}",
                pnp_state_desc(pnp_now),
                path.display(),
                output_tail(&text, 400)
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// Best-effort cleanup after a failed auto-disabled run: only when the card
/// is still disabled, issue pnputil /enable-device so the next boot is not
/// left with a disabled display adapter. Returns a log line on success.
/// pnputil output is captured and the PnP state is re-checked because exit
/// code 0 alone does not prove the device left CM_PROB_DISABLED.
fn reenable_device_if_disabled(id: &str) -> Option<String> {
    let (st, prob) = pnp_devnode_status_by_id(id)?;
    if !pnp_problem_is_disabled(prob) {
        return None;
    }
    println!("  cleanup: device still disabled (status={st:#010x} problem={prob}); running pnputil /enable-device ...");
    let pnputil = pnputil_path();
    match std::process::Command::new(&pnputil)
        .args(["/enable-device", id])
        .output()
    {
        Ok(out) => {
            let text = combined_output(&out.stdout, &out.stderr);
            let path = write_ovr_log(
                "ovr-reenable",
                &format!(
                    "pnputil /enable-device {id} (exit {:?})",
                    out.status.code()
                ),
                &text,
            );
            if !out.status.success() {
                if !out.stdout.is_empty() {
                    print!("{}", String::from_utf8_lossy(&out.stdout));
                }
                if !out.stderr.is_empty() {
                    eprint!("{}", String::from_utf8_lossy(&out.stderr));
                }
                eprintln!(
                    "  cleanup WARNING: pnputil /enable-device failed (exit {:?}); log: {}; output: {}; re-enable manually with pnputil /enable-device \"{id}\"",
                    out.status.code(),
                    path.display(),
                    output_tail(&text, 400)
                );
                return None;
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            let mut last = Some((st, prob));
            loop {
                if let Some((st2, prob2)) = pnp_devnode_status_by_id(id) {
                    if prob2 == 0 {
                        return Some(format!(
                            "cleanup: pnputil /enable-device succeeded (status={st2:#010x} problem=0)"
                        ));
                    }
                    last = Some((st2, prob2));
                }
                if std::time::Instant::now() >= deadline {
                    if let Some((_, prob2)) = last {
                        if !pnp_problem_is_disabled(prob2) {
                            eprintln!(
                                "  cleanup WARNING: pnputil /enable-device exited 0 and the device left CM_PROB_DISABLED but reports problem={prob2} ({}) - driver/device is not healthy; check Device Manager; log: {}; output: {}",
                                pnp_state_desc(last),
                                path.display(),
                                output_tail(&text, 400)
                            );
                            return None;
                        }
                    }
                    eprintln!(
                        "  cleanup WARNING: pnputil /enable-device exited 0 but the device is still CM_PROB_DISABLED ({}); log: {}; output: {}; re-enable manually with pnputil /enable-device \"{id}\"",
                        pnp_state_desc(last),
                        path.display(),
                        output_tail(&text, 400)
                    );
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        Err(e) => {
            eprintln!(
                "  cleanup WARNING: spawn pnputil /enable-device failed: {e}; re-enable manually with pnputil /enable-device \"{id}\""
            );
            None
        }
    }
}

fn ovr_restore_message_ok(msg: &str) -> bool {
    !msg.contains("MISMATCH") && !msg.contains("not restored")
}

/// Validate `--trigger-cmd` for a batch invocation. In `--all-cards` mode a
/// custom command must be a per-card template (`{instance}` or `{id}`), so one
/// card's PnP enable can never silently re-trigger the whole set.
fn validate_ovr_trigger_cmd(custom: Option<&str>, batch: bool) -> Result<(), String> {
    if batch {
        if let Some(c) = custom {
            if !c.contains("{instance}") && !c.contains("{id}") {
                return Err(
                    "--all-cards with --trigger-cmd requires the {instance} or {id} placeholder so each card gets its own PnP enable; e.g. --trigger-cmd 'pnputil /enable-device \"{instance}\"'"
                        .to_string(),
                );
            }
        }
    }
    Ok(())
}

/// Expand the per-card trigger template. Single-card mode keeps a literal
/// custom command unchanged (placeholders, if present, are still expanded);
/// batch mode requires a placeholder via validate_ovr_trigger_cmd.
fn ovr_expand_trigger_cmd(
    instance: &str,
    custom: Option<&str>,
    batch: bool,
) -> Result<Option<String>, String> {
    validate_ovr_trigger_cmd(custom, batch)?;
    Ok(custom.map(|c| c.replace("{instance}", instance).replace("{id}", instance)))
}

fn spawn_ovr_trigger(
    instance: &str,
    custom: Option<&str>,
) -> Result<(std::process::Child, String, std::path::PathBuf), String> {
    use std::process::{Command, Stdio};
    let mut cmd;
    let desc;
    if let Some(c) = custom {
        cmd = Command::new("cmd.exe");
        cmd.args(["/C", c]);
        desc = format!("cmd /C {c}");
    } else {
        let pnputil = pnputil_path();
        cmd = Command::new(&pnputil);
        cmd.args(["/enable-device", instance]);
        desc = format!("pnputil /enable-device {instance}");
    }
    let path = write_ovr_log(
        "ovr-trigger",
        &format!("ssdiag OVR trigger: {desc} (pid {})", std::process::id()),
        "",
    );
    let out = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .map_err(|e| format!("open trigger log {}: {e}", path.display()))?;
    let err = out
        .try_clone()
        .map_err(|e| format!("clone trigger log {}: {e}", path.display()))?;
    cmd.stdin(Stdio::null())
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err));
    let child = cmd.spawn().map_err(|e| format!("spawn {desc}: {e}"))?;
    Ok((child, desc, path))
}

/// OVR family gate: Ada AD10x is the field-proven RECONF path; GA10x
/// consumer 30-series (die 0xb7x) is the experimental OPT-plane probe.
fn ovr_family_kind(boot0: u32) -> Option<&'static str> {
    let fam = family_of(boot0).map(|f| f.0)?;
    if fam == "ada" {
        return Some("ada");
    }
    let die = (boot0 >> 20) & 0xfff;
    if fam == "ampere" && (0xb70..=0xb7f).contains(&die) {
        return Some("ga10x");
    }
    None
}


#[derive(Clone, Debug, PartialEq, Eq)]
struct OvrCardSnapshot {
    boot0: u32,
    fam: &'static str,
    family_kind: &'static str,
    plm: u32,
    regs: Vec<GpcOvrRegs>,
    plans: Vec<OvrPlan>,
}

#[derive(Clone, Debug)]
struct OvrCardPreflight {
    gpu_id: String,
    bar0: u64,
    snapshot: OvrCardSnapshot,
}

const OVR_BAR0_PAGES: u32 = 4096; // 16 MiB BAR0

#[derive(Debug)]
enum OvrSnapshotError {
    Inaccessible(String),
    Unsupported(String),
    Plan(String),
}

impl OvrSnapshotError {
    fn code(&self) -> i32 {
        match self {
            OvrSnapshotError::Inaccessible(_) | OvrSnapshotError::Plan(_) => 1,
            OvrSnapshotError::Unsupported(_) => 2,
        }
    }

    fn print(&self, id: &str) {
        match self {
            OvrSnapshotError::Inaccessible(m) | OvrSnapshotError::Unsupported(m) => {
                eprintln!("ovr-race: {id}: {m}");
            }
            OvrSnapshotError::Plan(m) => {
                eprintln!("ovr-race REFUSED: {id}: {m}");
            }
        }
    }
}

/// Read one card's OVR-relevant state and select its plans. Read-only: used by
/// preflight for every target before any BAR0 write, and re-run by the
/// per-card executor to detect state changes between the two phases.
fn read_ovr_card_snapshot(
    rd: &dyn Fn(u32) -> u32,
    cfg: &OvrRaceCfg,
) -> Result<OvrCardSnapshot, OvrSnapshotError> {
    let boot0 = rd(0);
    if boot0 == 0xFFFF_FFFF || boot0 == 0 {
        return Err(OvrSnapshotError::Inaccessible(format!(
            "BAR0 reads {} - device not accessible (D3 / MEM decode off / disabled); no blind write",
            if boot0 == 0 { "all zeros" } else { "all ones" }
        )));
    }
    let fam = family_of(boot0).map(|f| f.0).unwrap_or("unknown");
    let family_kind = match ovr_family_kind(boot0) {
        Some(k) => k,
        None => {
            return Err(OvrSnapshotError::Unsupported(format!(
                "family={} die={:#05x} supported only on Ada AD10x (RECONF path) or experimental GA10x 0xb7x (30-series OPT probe; explicit --gpc N --ovr-mask M)",
                fam,
                (boot0 >> 20) & 0xfff
            )));
        }
    };
    let ga10x_experimental = family_kind == "ga10x";
    let plm = rd(OVR_RECONFIG_PLM);
    let regs: Vec<GpcOvrRegs> = (0..OVR_GPC_MAX)
        .map(|gpc| read_gpc_ovr_regs(rd, gpc))
        .collect();
    let plans = match if ga10x_experimental {
        select_ga10x_ovr_probe_plans(&regs, &cfg.gpc, cfg.all_rec, cfg.mask)
    } else {
        select_ovr_plans(&regs, &cfg.gpc, cfg.all_rec, cfg.mask)
    } {
        Ok(p) => p,
        Err(e) => return Err(OvrSnapshotError::Plan(e)),
    };
    Ok(OvrCardSnapshot {
        boot0,
        fam,
        family_kind,
        plm,
        regs,
        plans,
    })
}

/// Full-batch read-only preflight: every target must map BAR0, identify a
/// supported family, select a valid plan, and (in --all-cards mode) have
/// RECONFIG_PLM open. Any failure refuses the whole batch before any write.
fn preflight_ovr_cards(
    drv: &dyn Phys,
    gpus: &[Gpu],
    cfg: &OvrRaceCfg,
) -> Result<Vec<OvrCardPreflight>, i32> {
    let mut out = Vec::with_capacity(gpus.len());
    let mut failed = 0usize;
    let mut first_fail_code: Option<i32> = None;
    for g in gpus {
        let Some((bar0, win, _boot0)) = walk_candidates(drv, g) else {
            eprintln!(
                "ovr-race: {}: no candidate range decoded as an NVIDIA PMC",
                g.id
            );
            failed += 1;
            first_fail_code.get_or_insert(1);
            continue;
        };
        let rd = |off: u32| win.read32(off);
        let snapshot = match read_ovr_card_snapshot(&rd, cfg) {
            Ok(s) => s,
            Err(e) => {
                e.print(&g.id);
                failed += 1;
                first_fail_code.get_or_insert(e.code());
                continue;
            }
        };
        if cfg.all_cards && snapshot.plm != 0xFFFF_FFFF {
            eprintln!(
                "ovr-race REFUSED: {}: RECONFIG_PLM({:#010x})={} is not OPEN - --all-cards requires loader-opened RECONFIG_PLM on every target before any write",
                g.id,
                OVR_RECONFIG_PLM,
                hx32(snapshot.plm)
            );
            failed += 1;
            first_fail_code.get_or_insert(2);
            continue;
        }
        out.push(OvrCardPreflight {
            gpu_id: g.id.clone(),
            bar0,
            snapshot,
        });
    }
    if let Some(code) = first_fail_code {
        if cfg.all_cards || gpus.len() > 1 {
            eprintln!(
                "ovr-race REFUSED: preflight failed for {} of {} target card(s) - zero GPU writes",
                failed,
                gpus.len()
            );
        }
        return Err(code);
    }
    Ok(out)
}

/// Live BAR0 window used by the OVR race. Normally it just wraps the
/// pre-disable mapping, but Windows may relocate BAR0 when it re-enables a
/// device (`pnputil /enable-device`; #429 USB4 eGPU observed 0xbb000000 ->
/// 0xb9000000). The tracker watches the endpoint's ECAM BAR0/CMD registers and
/// transparently switches to the new base once it verifies PMC_BOOT_0; while
/// the BAR register points at an unverified base it refuses to touch the stale
/// mapping (a stale physical address can hit a foreign device).
struct Bar0Tracker<'a> {
    drv: &'a dyn Phys,
    ecam: Option<PhysWindow<'a>>,
    base: u64,
    expected_boot0: u32,
    win: PhysWindow<'a>,
    stale: bool,
    next_check: std::time::Instant,
    events: Vec<(std::time::Instant, String)>,
}

impl<'a> Bar0Tracker<'a> {
    fn new(
        drv: &'a dyn Phys,
        bdf: Option<(u32, u32, u32)>,
        base: u64,
        expected_boot0: u32,
    ) -> Result<Self, String> {
        let win = drv.map_physical(base, OVR_BAR0_PAGES)?;
        let ecam = bdf.and_then(|b| ecam_config_window(drv, b).ok());
        Ok(Self {
            drv,
            ecam,
            base,
            expected_boot0,
            win,
            stale: false,
            next_check: std::time::Instant::now(),
            events: Vec::new(),
        })
    }

    fn base(&self) -> u64 {
        self.base
    }

    fn read32(&mut self, off: u32) -> u32 {
        self.follow();
        if self.stale {
            0xFFFF_FFFF
        } else {
            self.win.read32(off)
        }
    }

    fn write32(&mut self, off: u32, val: u32) {
        self.follow();
        if !self.stale {
            self.win.write32(off, val);
        }
    }

    fn follow(&mut self) {
        let now = std::time::Instant::now();
        if now < self.next_check {
            return;
        }
        self.next_check = now + std::time::Duration::from_micros(200);
        let (id, cmd, lo, hi) = match self.ecam.as_ref() {
            Some(ecam) => {
                let id = ecam.read32(0);
                if id == 0xFFFF_FFFF || (id & 0xffff) != 0x10de {
                    return; // ECAM unreachable (link down / power-gated)
                }
                let cmd = ecam.read32(0x04) & 0xffff;
                let lo = ecam.read32(0x10);
                let is64 = (lo & 0x1) == 0 && ((lo >> 1) & 0x3) == 0x2;
                let hi = if is64 { ecam.read32(0x14) } else { 0 };
                (id, cmd, lo, hi)
            }
            None => return,
        };
        let _ = id;
        if cmd & 0x2 == 0 {
            // MEM decode off: reads of the mapped BAR0 would only return
            // all-ones; keep the current mapping and wait for decode.
            return;
        }
        let new_base = ((lo & !0xf) as u64) | ((hi as u64) << 32);
        if new_base == 0 {
            return;
        }
        if new_base == self.base {
            self.stale = false;
            return;
        }
        // Different base: map and verify the chip identity before switching.
        if let Ok(new_win) = self.drv.map_physical(new_base, OVR_BAR0_PAGES) {
            let b0 = new_win.read32(0);
            if b0 == self.expected_boot0 {
                let old = self.base;
                self.win = new_win;
                self.base = new_base;
                self.stale = false;
                self.events.push((
                    now,
                    format!(
                        "ECAM-BAR0: BAR0 relocated {old:#x} -> {new_base:#x} (PMC_BOOT_0={}); remapped live window",
                        hx32(b0)
                    ),
                ));
                return;
            }
        }
        if !self.stale {
            self.events.push((
                now,
                format!(
                    "ECAM-BAR0: BAR0 register {:#x} differs from tracked {:#x} but is not readable yet; waiting for the new window",
                    new_base, self.base
                ),
            ));
        }
        self.stale = true;
        self.next_check = now + std::time::Duration::from_millis(1);
    }
}

fn run_ovr_card_race(
    drv: &dyn Phys,
    g: &Gpu,
    pre: &OvrCardPreflight,
    cfg: &OvrRaceCfg,
    batch: bool,
) -> i32 {
    use std::io::Write;
    let bar0 = pre.bar0;
    let boot0 = pre.snapshot.boot0;
    let tracker = match Bar0Tracker::new(drv, g.bdf, bar0, boot0) {
        Ok(t) => std::cell::RefCell::new(t),
        Err(e) => {
            eprintln!(
                "ovr-race: {}: map BAR0@{:#x} failed after preflight: {e}",
                g.id, bar0
            );
            return 1;
        }
    };
    let rd = |off: u32| tracker.borrow_mut().read32(off);
    let wr = |off: u32, v: u32| tracker.borrow_mut().write32(off, v);
    if !bar0_alive(&rd, boot0) {
        eprintln!(
            "ovr-race: {}: BAR0 identity changed after preflight (PMC_BOOT_0={} expected {}) - refusing to arm OVR",
            g.id,
            hx32(rd(0)),
            hx32(boot0)
        );
        return 1;
    }
    let snapshot = match read_ovr_card_snapshot(&rd, cfg) {
        Ok(s) => s,
        Err(e) => {
            e.print(&g.id);
            return e.code();
        }
    };
    if snapshot != pre.snapshot {
        eprintln!(
            "ovr-race REFUSED: {}: OVR/RECONFIG state changed after preflight - refusing to arm OVR",
            g.id
        );
        return 1;
    }
    let OvrCardSnapshot {
        fam,
        family_kind,
        plm,
        regs,
        plans,
        ..
    } = snapshot;
    let mut plans = plans;
    let ga10x_experimental = family_kind == "ga10x";
    let trigger_custom = match ovr_expand_trigger_cmd(&g.id, cfg.trigger_cmd.as_deref(), batch) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("ovr-race REFUSED: {e}");
            return 2;
        }
    };
    let trigger_desc = match &trigger_custom {
        Some(c) => format!("cmd /C {c}"),
        None => format!("pnputil /enable-device {}", g.id),
    };
    println!(
        "ovr-race: {} BAR0={} PMC_BOOT_0={} family={} mode={} RECONFIG_PLM({:#010x})={} ({})",
        g.id,
        hxaddr(bar0),
        hx32(boot0),
        fam,
        if ga10x_experimental { "ga10x-experimental-opt-probe" } else { "ada-reconf" },
        OVR_RECONFIG_PLM,
        hx32(plm),
        decode_plm(plm)
    );
    println!(
        "  GPC scan: gpc  OPT_DIS    RECONF     CTRL       OVR        STATUS     [OPT_DIS 0x820760+4g (GPC10/11 0x820BA0/A4), RECONF per-GPC map, CTRL 0x820838+4g, OVR 0x820A40+4g, STATUS 0x820C38+4g]"
    );
    for r in &regs {
        println!(
            "  GPC{:>2}  {:>10} {:>10} {:>10} {:>10} {:>10}",
            r.gpc,
            format_args!("{:#010x}", r.opt),
            format_args!("{:#010x}", r.reconf),
            format_args!("{:#010x}", r.ctrl),
            format_args!("{:#010x}", r.ovr),
            format_args!("{:#010x}", r.status),
        );
    }
    if plm != 0xFFFF_FFFF {
        println!(
            "  WARNING: RECONFIG_PLM is not OPEN; the loader must open 0x8200d8 first or Phase 1 read-back will refuse"
        );
    }
    for plan in &plans {
        println!(
            "  plan: GPC{} mask={:#x} OVR {} -> drop {} / target {} | STATUS {} -> drop {} / target {} | experimental_opt={}",
            plan.gpc,
            plan.mask,
            format_args!("{:#x}", plan.ovr_orig),
            format_args!("{:#x}", plan.drop_ovr),
            format_args!("{:#x}", plan.target_ovr),
            format_args!("{:#x}", plan.status_orig),
            format_args!("{:#x}", plan.status_drop),
            format_args!("{:#x}", plan.status_target),
            plan.experimental_opt,
        );
    }

    // Safe Windows window: never arm OVR while the driver is live (touching
    // OVR under a live driver caused an immediate TPC-topology mismatch freeze
    // on AD103 #237; pnputil /restart-device has no stop->arm window). If the
    // card is already disabled, proceed directly; if live, disable it at stock
    // OVR=0, wait for CM_PROB_DISABLED, then arm and use the default
    // enable-device trigger. The disabled window's ECAM config state is always
    // printed; if BAR0 then reads all-ones (PCI CMD MEM/BME cleared, #472
    // class), the automatic ECAM rescue restores PMCSR/BAR0/CMD and upstream
    // bridge decode and re-verifies PMC_BOOT_0 before Phase 1. Failure keeps
    // the old fail-closed refusal and reports the exact reason. Auto-disable
    // is not skipped by --trigger-cmd because Phase 1 still writes before the
    // trigger.
    let mut auto_disabled = false;
    let mut pre_trigger_pnp = pnp_devnode_status_by_id(&g.id);
    match pre_trigger_pnp {
        Some((status, problem)) if pnp_problem_is_disabled(problem) => {
            println!(
                "  device PnP before trigger: already disabled (status={status:#010x} problem={problem}) - default trigger is pnputil /enable-device"
            );
        }
        Some((status, problem)) => {
            println!(
                "  device PnP: live (status={status:#010x} problem={problem}); disabling at stock OVR=0 with pnputil /disable-device ..."
            );
            print_ecam_dump(drv, g, "live");
            let fpb_snapshots = match capture_parent_fpb_snapshots(drv, g.devinst) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!(
                        "ovr-race REFUSED: FPB snapshot before disable failed: {e}; no OVR write was performed"
                    );
                    return 2;
                }
            };
            match disable_device_for_ovr_race(&g.id) {
                Ok((st, prob)) => {
                    auto_disabled = true;
                    pre_trigger_pnp = Some((st, prob));
                    println!(
                        "  device PnP before trigger: disabled (status={st:#010x} problem={prob}) - default trigger is pnputil /enable-device"
                    );
                }
                Err(e) => {
                    if let Some(note) = reenable_device_if_disabled(&g.id) {
                        println!("  {note}");
                    }
                    eprintln!("ovr-race REFUSED: {e}; no OVR write was performed");
                    return 2;
                }
            }
            print_ecam_dump(drv, g, "disabled");
            if !bar0_alive(&rd, boot0) {
                println!(
                    "  ECAM-RESCUE: BAR0 dead after disable (PMC_BOOT_0={} expected {}) - attempting automatic MEM-decode restore ...",
                    hx32(rd(0)),
                    hx32(boot0)
                );
                let rep = ecam_rescue_card(drv, g, bar0, &fpb_snapshots);
                for line in &rep.lines {
                    println!("  {line}");
                }
                print_ecam_dump(drv, g, "after-rescue");
                if let Some(err) = &rep.error {
                    eprintln!("  ECAM-RESCUE FAILED: {err}");
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    if bar0_alive(&rd, boot0) {
                        println!(
                            "  ECAM-RESCUE: BAR0 re-read PMC_BOOT_0={} (expected {}) -> ALIVE - MEM decode restored; proceeding to Phase 1",
                            hx32(rd(0)),
                            hx32(boot0)
                        );
                    } else {
                        eprintln!(
                            "  ECAM-RESCUE FAILED: config readback OK but BAR0 still reads {} (expected {}; link/power-level teardown or upstream routing mismatch)",
                            hx32(rd(0)),
                            hx32(boot0)
                        );
                    }
                }
            }
            if !bar0_alive(&rd, boot0) {
                eprintln!(
                    "ovr-race: BAR0 identity changed after disable (PMC_BOOT_0={} expected {}) - refusing to arm OVR",
                    hx32(rd(0)),
                    hx32(boot0)
                );
                if let Some(note) = reenable_device_if_disabled(&g.id) {
                    println!("  {note}");
                }
                return 1;
            }
        }
        None => {
            eprintln!(
                "ovr-race REFUSED: cannot read PnP state for {} - refusing to arm OVR without confirming the card is disabled (run as Administrator / check PnP)",
                g.id
            );
            return 2;
        }
    }

    // GA10x experimental OPT-plane probe: measure OVR target/drop STATUS
    // readbacks before any driver trigger. The documented formula with
    // RECONF=0 predicts no STATUS change (OVR cannot cancel an OPT cut); if
    // the silicon instead changes STATUS on the masked OPT bits, the
    // measured statuses become the timed-race expectations and the full
    // sandwich proceeds. A no-effect probe restores OVR and exits cleanly
    // without touching the driver.
    let ga10x_probe = plans.iter().any(|p| p.experimental_opt);
    if ga10x_probe {
        let mut no_effect = true;
        let mut probe_failure: Option<String> = None;
        for plan in plans.iter_mut() {
            let (ovr_addr, status_addr) = ovr_plan_addrs(plan);
            if !bar0_alive(&rd, boot0) {
                probe_failure = Some(
                    "BAR0 identity changed before GA10x OVR probe".to_string(),
                );
                break;
            }
            wr(ovr_addr, plan.target_ovr);
            let t_ovr = rd(ovr_addr);
            let t_status = rd(status_addr);
            if t_ovr != plan.target_ovr || !ovr_word_readable(t_status) {
                probe_failure = Some(format!(
                    "GPC{} OVR probe write {:#x} -> readback {} MISMATCH (PLM filter/RECONFIG_PLM closed or unreadable STATUS={})",
                    plan.gpc,
                    plan.target_ovr,
                    hx32(t_ovr),
                    hx32(t_status)
                ));
                break;
            }
            wr(ovr_addr, plan.drop_ovr);
            let d_ovr = rd(ovr_addr);
            let d_status = rd(status_addr);
            if d_ovr != plan.drop_ovr || !ovr_word_readable(d_status) {
                probe_failure = Some(format!(
                    "GPC{} OVR probe drop write {:#x} -> readback {} MISMATCH (STATUS={})",
                    plan.gpc,
                    plan.drop_ovr,
                    hx32(d_ovr),
                    hx32(d_status)
                ));
                break;
            }
            println!(
                "  GA10X-OVR-PROBE: GPC{} OVR write latched {:#x} -> {:#x} (readback {}), drop -> {} (readback {}); STATUS&{:#x}: stock={:#x} target(OVR={:#x})={:#x} drop(OVR={:#x})={:#x}",
                plan.gpc,
                plan.ovr_orig,
                plan.target_ovr,
                hx32(t_ovr),
                plan.drop_ovr,
                hx32(d_ovr),
                plan.mask,
                plan.status_orig & plan.mask,
                plan.target_ovr,
                t_status & plan.mask,
                plan.drop_ovr,
                d_status & plan.mask,
            );
            if (t_status & plan.mask) != (d_status & plan.mask) {
                no_effect = false;
                plan.status_target = (plan.status_orig & !plan.mask) | (t_status & plan.mask);
                plan.status_drop = (plan.status_orig & !plan.mask) | (d_status & plan.mask);
                println!(
                    "  GA10X-OVR-PROBE: OVR CHANGED STATUS on masked OPT bits - override active; updated expectations drop={:#x} target={:#x}",
                    plan.status_drop, plan.status_target
                );
            } else {
                wr(ovr_addr, plan.ovr_orig);
            }
        }
        if let Some(err) = probe_failure {
            let msg = restore_original_ovrs(&rd, &wr, boot0, &plans);
            println!("  {msg}");
            if auto_disabled && ovr_restore_message_ok(&msg) {
                if let Some(note) = reenable_device_if_disabled(&g.id) {
                    println!("  {note}");
                }
            }
            eprintln!("ovr-race REFUSED: {err}");
            return 1;
        }
        if no_effect {
            let msg = restore_original_ovrs(&rd, &wr, boot0, &plans);
            println!("  {msg}");
            if auto_disabled && ovr_restore_message_ok(&msg) {
                if let Some(note) = reenable_device_if_disabled(&g.id) {
                    println!("  {note}");
                }
            }
            println!(
                "ovr-race: GA10X-OVR-PROBE NO-STATUS-EFFECT: OVR write/readback latched but masked STATUS bits are unchanged (OVR does not override the OPT cut on this die; expected with RECONF=0) - no driver trigger started"
            );
            println!("ovr-race: RESULT=PROBE-OK (OVR write/readback verified and restored; OPT cut unchanged)");
            return 0;
        }
    }

    // Phase 1: arm OVR=target before the driver probe so OBJGRMGR/OBJGR
    // caches the expanded topology. All selected GPCs are armed and read back
    // before the trigger starts.
    if !bar0_alive(&rd, boot0) {
        eprintln!("ovr-race: BAR0 identity changed before Phase 1");
        return 1;
    }
    let mut p1_ok = true;
    for plan in &plans {
        let (ovr_addr, status_addr) = ovr_plan_addrs(plan);
        wr(ovr_addr, plan.target_ovr);
        let p1_ovr = rd(ovr_addr);
        let p1_status = rd(status_addr);
        let ok = p1_ovr == plan.target_ovr
            && (p1_status & plan.mask) == (plan.status_target & plan.mask);
        println!(
            "  PHASE 1 arm: GPC{} OVR <- {:#x} readback={} STATUS={} -> {}",
            plan.gpc,
            plan.target_ovr,
            hx32(p1_ovr),
            hx32(p1_status),
            if ok { green("OK") } else { red("MISMATCH") }
        );
        p1_ok &= ok;
    }
    if !p1_ok {
        let msg = restore_original_ovrs(&rd, &wr, boot0, &plans);
        println!("  {msg}");
        if auto_disabled && ovr_restore_message_ok(&msg) {
            if let Some(note) = reenable_device_if_disabled(&g.id) {
                println!("  {note}");
            }
        }
        eprintln!(
            "ovr-race REFUSED: Phase 1 read-back failed (PLM filter/RECONFIG_PLM closed or unexpected STATUS); trigger not started"
        );
        return 1;
    }

    let prio = raise_race_priority();
    let timing_desc = match cfg.timing {
        OvrRaceTiming::Blind { drop_ms, restore_ms } => format!(
            "BLIND trigger-anchored drop=+{drop_ms}ms restore=+{restore_ms}ms"
        ),
        OvrRaceTiming::Sync {
            drop_after_tgsp_ms,
            restore_after_lock_ms,
        } => format!(
            "WPR-SYNC T_gsp+{drop_after_tgsp_ms}ms -> drop, WPR1-lock+{restore_after_lock_ms}ms -> restore (offset {:#x}, value {:#010x}, lock_mask {:#x}, timeout {}ms)",
            cfg.sync_offset, cfg.sync_value, cfg.sync_lock_mask, cfg.sync_timeout_ms
        ),
    };
    println!("  timing: {timing_desc}");
    if cfg.sync_wpr {
        println!(
            "  priority: {prio} (Windows quantum/preemption can still interrupt user-mode polling)"
        );
    } else {
        println!("  priority: {prio}");
    }
    println!("  trigger: {trigger_desc}");
    let _ = std::io::stdout().flush();

    // Baseline WPR state is captured immediately before spawning so the
    // timeline logs the restart's actual register transitions.
    let sync_start = rd(cfg.sync_offset);
    let sync2 = if cfg.sync_offset == OVR_WPR_ALLOW_READ {
        Some((OVR_WPR_ALLOW_WRITE, rd(OVR_WPR_ALLOW_WRITE)))
    } else {
        None
    };
    let sync2_start = sync2.map(|(_, v)| v);
    let wpr1_start = rd(OVR_WPR1_LO);
    let t0 = std::time::Instant::now();
    let (child, trig_desc, trig_log_path) = match spawn_ovr_trigger(&g.id, trigger_custom.as_deref()) {
        Ok(v) => v,
        Err(e) => {
            let msg = restore_original_ovrs(&rd, &wr, boot0, &plans);
            if auto_disabled && ovr_restore_message_ok(&msg) {
                if let Some(note) = reenable_device_if_disabled(&g.id) {
                    println!("  {note}");
                }
            }
            eprintln!("ovr-race: trigger failed: {e}; {msg}");
            return 1;
        }
    };
    let mut tl = OvrTimeline::new(t0, cfg.sync_offset, sync_start, sync2, wpr1_start);
    tl.note(t0, format!("trigger spawned: {trig_desc}"));
    tl.note(t0, format!("trigger log: {}", trig_log_path.display()));
    let baseline = match sync2 {
        Some((off2, v2)) => format!(
            "WPR baseline: READ({:#x})={:#010x} WRITE({off2:#x})={v2:#010x} WPR1_LO={:#010x}",
            cfg.sync_offset, sync_start, wpr1_start
        ),
        None => format!(
            "WPR baseline: sync({:#x})={:#010x} WPR1_LO={:#010x}",
            cfg.sync_offset, sync_start, wpr1_start
        ),
    };
    tl.note(t0, baseline);
    let trigger_state = OvrTriggerState::new(
        child,
        trigger_custom.is_none(),
        trig_log_path,
        t0,
    );
    let mut mon = OvrMonitor::new(t0, &g.id, Some(trigger_state), pre_trigger_pnp);

    let mut failure: Option<String> = None;
    let mut timing_ok = false;
    let mut drop_done = false;
    let mut armed = false;

    match cfg.timing {
        OvrRaceTiming::Blind { drop_ms, restore_ms } => {
            let drop_at = t0 + std::time::Duration::from_millis(drop_ms);
            match tl.wait_until(&rd, drop_at, &mut mon) {
                Err(e) => failure = Some(e),
                Ok(()) => {
                    let now = std::time::Instant::now();
                    if tl.lock_seen(cfg.sync_value, cfg.sync_lock_mask) {
                        tl.note(
                            now,
                            format!(
                                "PHASE 2 WARN: WPR1 lock bits already set at blind drop time ({}); still firing",
                                tl.sync_status_desc()
                            ),
                        );
                    }
                    match ovr_write_plans_phase(&rd, &wr, boot0, &plans, OvrPhase::Drop) {
                        Ok(results) => {
                            drop_done = true;
                            for (plan, (rb, st)) in plans.iter().zip(results.iter()) {
                                tl.note(
                                    now,
                                    format!(
                                        "PHASE 2 drop: GPC{} OVR <- {:#x} readback={} STATUS={} OK",
                                        plan.gpc,
                                        plan.drop_ovr,
                                        hx32(*rb),
                                        hx32(*st)
                                    ),
                                );
                            }
                        }
                        Err(e) => failure = Some(format!("Phase 2 drop failed: {e}")),
                    }
                    if failure.is_none() {
                        let restore_at = t0 + std::time::Duration::from_millis(restore_ms);
                        match tl.wait_until(&rd, restore_at, &mut mon) {
                            Err(e) => failure = Some(e),
                            Ok(()) => {
                                let now = std::time::Instant::now();
                                match ovr_write_plans_phase(
                                    &rd,
                                    &wr,
                                    boot0,
                                    &plans,
                                    OvrPhase::Target,
                                ) {
                                    Ok(results) => {
                                        armed = true;
                                        timing_ok = true;
                                        for (plan, (rb, st)) in plans.iter().zip(results.iter()) {
                                            tl.note(
                                                now,
                                                format!(
                                                    "PHASE 3 restore: GPC{} OVR <- {:#x} readback={} STATUS={} OK",
                                                    plan.gpc,
                                                    plan.target_ovr,
                                                    hx32(*rb),
                                                    hx32(*st)
                                                ),
                                            );
                                        }
                                    }
                                    Err(e) => {
                                        failure = Some(format!("Phase 3 restore failed: {e}"))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        OvrRaceTiming::Sync {
            drop_after_tgsp_ms,
            restore_after_lock_ms,
        } => {
            let timeout_at = t0 + std::time::Duration::from_millis(cfg.sync_timeout_ms);
            match tl.wait_for_tgsp(
                &rd,
                timeout_at,
                cfg.sync_value,
                sync_start,
                sync2_start,
                &mut mon,
            ) {
                Err(e) => failure = Some(e),
                Ok(None) => {
                    failure = Some(format!(
                        "T_gsp marker {:#010x} not detected before --sync-timeout-ms {} (last: {}; {})",
                        cfg.sync_value,
                        cfg.sync_timeout_ms,
                        tl.sync_status_desc(),
                        mon.context()
                    ));
                }
                Ok(Some(gsp_at)) => {
                    let note = format!("T_gsp DETECTED: {}", tl.sync_status_desc());
                    tl.note(gsp_at, note);
                    let drop_at = gsp_at + std::time::Duration::from_millis(drop_after_tgsp_ms);
                    if drop_at >= timeout_at {
                        failure = Some(format!(
                            "T_gsp+{drop_after_tgsp_ms}ms drop point exceeds --sync-timeout-ms {}",
                            cfg.sync_timeout_ms
                        ));
                    } else if let Err(e) = tl.wait_until(&rd, drop_at, &mut mon) {
                        failure = Some(e);
                    } else {
                        let now = std::time::Instant::now();
                        if tl.lock_seen(cfg.sync_value, cfg.sync_lock_mask) {
                            failure = Some(format!(
                                "WPR1 lock observed before scheduled drop ({}) - timing too late, detection/restore not attempted",
                                tl.sync_status_desc()
                            ));
                        } else {
                            match ovr_write_plans_phase(&rd, &wr, boot0, &plans, OvrPhase::Drop) {
                                Ok(results) => {
                                    drop_done = true;
                                    let elapsed_ms =
                                        now.saturating_duration_since(gsp_at).as_secs_f64() * 1000.0;
                                    for (plan, (rb, st)) in plans.iter().zip(results.iter()) {
                                        tl.note(
                                            now,
                                            format!(
                                                "PHASE 2 drop (T_gsp+{elapsed_ms:.3}ms): GPC{} OVR <- {:#x} readback={} STATUS={} OK",
                                                plan.gpc,
                                                plan.drop_ovr,
                                                hx32(*rb),
                                                hx32(*st)
                                            ),
                                        );
                                    }
                                }
                                Err(e) => failure = Some(format!("Phase 2 drop failed: {e}")),
                            }
                        }
                    }
                    if failure.is_none() {
                        match tl.wait_for_lock(
                            &rd,
                            timeout_at,
                            cfg.sync_value,
                            cfg.sync_lock_mask,
                            &mut mon,
                        ) {
                            Err(e) => failure = Some(e),
                            Ok(None) => {
                                failure = Some(format!(
                                    "WPR1 lock not detected before --sync-timeout-ms {} (last: {}; {})",
                                    cfg.sync_timeout_ms,
                                    tl.sync_status_desc(),
                                    mon.context()
                                ));
                            }
                            Ok(Some(lock_at)) => {
                                let sync_desc = tl.sync_status_desc();
                                tl.note(
                                    lock_at,
                                    format!(
                                        "WPR1 LOCK DETECTED: {sync_desc} (drop->lock margin {:.3}ms)",
                                        lock_at.saturating_duration_since(drop_at).as_secs_f64()
                                            * 1000.0
                                    ),
                                );
                                let restore_at = lock_at
                                    + std::time::Duration::from_millis(restore_after_lock_ms);
                                if let Err(e) = tl.wait_until(&rd, restore_at, &mut mon) {
                                    failure = Some(e);
                                } else {
                                    let now = std::time::Instant::now();
                                    match ovr_write_plans_phase(
                                        &rd,
                                        &wr,
                                        boot0,
                                        &plans,
                                        OvrPhase::Target,
                                    ) {
                                        Ok(results) => {
                                            armed = true;
                                            timing_ok = true;
                                            let elapsed_ms = now
                                                .saturating_duration_since(lock_at)
                                                .as_secs_f64()
                                                * 1000.0;
                                            for (plan, (rb, st)) in
                                                plans.iter().zip(results.iter())
                                            {
                                                tl.note(
                                                    now,
                                                    format!(
                                                        "PHASE 3 restore (WPR1-lock+{elapsed_ms:.3}ms): GPC{} OVR <- {:#x} readback={} STATUS={} OK",
                                                        plan.gpc,
                                                        plan.target_ovr,
                                                        hx32(*rb),
                                                        hx32(*st)
                                                    ),
                                                );
                                            }
                                        }
                                        Err(e) => {
                                            failure =
                                                Some(format!("Phase 3 restore failed: {e}"))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Use the real exit time observed while the timing loop was polling. If
    // the trigger outlived the timing sequence, wait for it now and record
    // that completion time instead of pretending it exited at the timeout.
    let (trig_exit, trig_success) = mon.finish_trigger(&mut tl);

    // On failure restore the original OVR so the next retry starts from the
    // stock baseline; on success leave OVR=target for the running driver.
    let mut restore_ok = true;
    if !timing_ok {
        let msg = restore_original_ovrs(&rd, &wr, boot0, &plans);
        restore_ok = ovr_restore_message_ok(&msg);
        tl.note(std::time::Instant::now(), msg);
    }
    if auto_disabled && !timing_ok && restore_ok {
        if let Some(note) = reenable_device_if_disabled(&g.id) {
            tl.note(std::time::Instant::now(), note);
        }
    }
    let _ = drop_done;
    let _ = armed;

    // Surface any ECAM-tracked BAR0 relocation discovered while polling.
    {
        let t = tracker.borrow();
        for (at, msg) in t.events.iter() {
            tl.note(*at, msg.clone());
        }
    }
    for line in &tl.events {
        println!("  {line}");
    }
    if let Some((path, text)) = mon.trigger_output() {
        println!("  trigger log: {}", path.display());
        let trimmed = text.trim();
        if trimmed.is_empty() {
            println!("  trigger output: (empty)");
        } else {
            let lines: Vec<&str> = trimmed.lines().collect();
            let shown = lines.len().min(40);
            if lines.len() > shown {
                println!(
                    "  trigger output (last {} of {} lines; full log at path above):",
                    shown,
                    lines.len()
                );
            } else {
                println!("  trigger output:");
            }
            for line in &lines[lines.len() - shown..] {
                let clipped: String = line.chars().take(400).collect();
                if line.chars().count() > 400 {
                    println!("    {clipped}...");
                } else {
                    println!("    {clipped}");
                }
            }
        }
    }
    let final_boot0 = rd(0);
    let final_bar0 = tracker.borrow().base();
    let mut final_ok = final_boot0 == boot0;
    let mut final_parts = Vec::new();
    let mut mismatch_parts = Vec::new();
    if final_boot0 != boot0 {
        mismatch_parts.push(format!(
            "PMC_BOOT_0={:#x} expected {:#x}",
            final_boot0, boot0
        ));
    }
    for plan in &plans {
        let (ovr_addr, status_addr) = ovr_plan_addrs(plan);
        let final_ovr = rd(ovr_addr);
        let final_status = rd(status_addr);
        let ok = final_ovr == plan.target_ovr
            && (final_status & plan.mask) == (plan.status_target & plan.mask);
        if !ok {
            final_ok = false;
            mismatch_parts.push(format!(
                "GPC{} expected OVR={:#x} STATUS&{:#x}={:#x}, got OVR={:#x} STATUS={:#x}",
                plan.gpc,
                plan.target_ovr,
                plan.mask,
                plan.status_target & plan.mask,
                final_ovr,
                final_status
            ));
        }
        if plans.len() == 1 {
            final_parts.push(format!("OVR={} STATUS={}", hx32(final_ovr), hx32(final_status)));
        } else {
            final_parts.push(format!(
                "GPC{} OVR={} STATUS={} {}",
                plan.gpc,
                hx32(final_ovr),
                hx32(final_status),
                if ok { "OK" } else { "MISMATCH" }
            ));
        }
    }
    println!(
        "  final: {} PMC_BOOT_0={} BAR0={} {}",
        final_parts.join("; "),
        hx32(final_boot0),
        hxaddr(final_bar0),
        if final_ok {
            green("OK")
        } else {
            red("MISMATCH")
        }
    );
    if let Some((st, prob)) = pnp_devnode_status_by_id(&g.id) {
        let note = if prob == 43 {
            " (Code 43 = CM_PROB_FAILED_POST_START)"
        } else if pnp_problem_is_disabled(prob) {
            " (CM_PROB_DISABLED - device remains disabled; re-enable with pnputil /enable-device \"<instance>\")"
        } else if st & 0x0000_0400 != 0 {
            " (DN_HAS_PROBLEM)"
        } else {
            ""
        };
        println!("  device PnP after trigger: status={st:#010x} problem={prob}{note}");
    } else {
        println!("  device PnP after trigger: unavailable");
    }
    print_ecam_dump(drv, g, "final");
    if trig_success && timing_ok && final_ok {
        println!(
            "ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check Device Manager / nvidia-smi for driver acceptance)"
        );
        println!("ovr-race: IMPORTANT - this OVR TPC unlock is runtime-only and timing-sensitive:");
        println!("ovr-race:   - Do NOT use S3 sleep/suspend while it is active (wake does not replay the loader; TPC topology mismatch can bugcheck/hang).");
        println!("ovr-race:   - Do NOT plain disable/re-enable the device, run pnputil /restart-device, or update/reinstall/reload the driver; ANY driver re-initialization must rerun --ovr-race, or the driver sees OVR=1 during SEC2 AHESASC and fails (Windows Code 43).");
        println!("ovr-race:   - If Code 43 appears with basic display output, rerun this same --ovr-race command to recover; if BAR0 is unmapped or RECONFIG_PLM is closed, replay the UEFI loader transaction.");
        0
    } else {
        if let Some(f) = &failure {
            eprintln!("ovr-race: FAIL: {f}");
        }
        if !trig_success {
            eprintln!(
                "ovr-race: trigger failed: exit {trig_exit} (expected Some(0)); {}",
                mon.context()
            );
        }
        if !final_ok {
            eprintln!(
                "ovr-race: final read-back mismatch ({})",
                mismatch_parts.join("; ")
            );
        }
        println!("ovr-race: RESULT=FAIL");
        1
    }
}

fn run_ovr_race_fast(mut gpus: Vec<Gpu>, cfg: &OvrRaceCfg, select_given: bool) -> i32 {
    if let Err(msg) = validate_ovr_trigger_cmd(cfg.trigger_cmd.as_deref(), cfg.all_cards) {
        eprintln!("ovr-race REFUSED: {msg}");
        return 2;
    }
    let preopened = match require_admin_or_borrowed() {
        Ok(d) => d,
        Err(code) => return code,
    };
    let drv = match ensure_driver(preopened) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let dropped = recover_bar0_and_gate(&mut gpus, |g| {
        bar0_from_config(drv.as_ref(), &g.id, g.bdf)
    });
    if gpus.is_empty() {
        eprintln!("no NVIDIA function with a BAR0-class (>=16 MiB) window found");
        for id in &dropped {
            eprintln!("  {id}: no BAR0-class range after config-space recovery");
        }
        return 2;
    }
    if !cfg.all_cards && gpus.len() > 1 {
        if !select_given {
            eprintln!(
                "REFUSED: {} NVIDIA GPUs discovered and no --select given - --ovr-race is a write mode",
                gpus.len()
            );
        } else {
            eprintln!(
                "REFUSED: --ovr-race needs exactly one card but {} matched --select - narrow it",
                gpus.len()
            );
        }
        return 2;
    }
    if cfg.all_cards && !dropped.is_empty() {
        for id in &dropped {
            eprintln!(
                "ovr-race REFUSED: {id}: no BAR0-class range after config-space recovery"
            );
        }
        eprintln!(
            "ovr-race REFUSED: --all-cards preflight failed for {} target(s) without BAR0 - zero GPU writes",
            dropped.len()
        );
        return 2;
    }
    // Default ECAM diagnostics for every target, plus automatic MEM-decode
    // rescue when a card is already PnP-disabled and its BAR0 reads all-ones
    // (e.g. left disabled by an earlier run or disabled by the user). A live
    // card is never touched here.
    for g in &gpus {
        print_ecam_dump(drv.as_ref(), g, "preflight");
        if let Some((bar0, win, boot0)) = walk_candidates(drv.as_ref(), g) {
            let _ = maybe_auto_rescue_dead_bar0(drv.as_ref(), g, bar0, boot0, &win);
        }
    }
    let preflights = match preflight_ovr_cards(drv.as_ref(), &gpus, cfg) {
        Ok(v) => v,
        Err(code) => return code,
    };
    if cfg.all_cards {
        let ids: Vec<&str> = preflights.iter().map(|p| p.gpu_id.as_str()).collect();
        println!(
            "ovr-race-batch: {} target card(s) in discovery order: {}",
            preflights.len(),
            ids.join(", ")
        );
    }
    let total = preflights.len();
    let mut ok = 0usize;
    let mut failed = 0usize;
    let mut skipped = 0usize;
    let mut first_fail_code = 0i32;
    for (i, pre) in preflights.iter().enumerate() {
        if cfg.all_cards && total > 1 {
            println!();
            println!("=== ovr-race-batch [{}/{}] {} ===", i + 1, total, pre.gpu_id);
        }
        let code = run_ovr_card_race(
            drv.as_ref(),
            &gpus[i],
            pre,
            cfg,
            cfg.all_cards || total > 1,
        );
        if !cfg.all_cards {
            return code;
        }
        if code == 0 {
            ok += 1;
            continue;
        }
        failed += 1;
        first_fail_code = code;
        for rem in &preflights[i + 1..] {
            skipped += 1;
            println!(
                "ovr-race-batch: {} SKIPPED (batch stopped after {} failed)",
                rem.gpu_id, pre.gpu_id
            );
        }
        break;
    }
    println!();
    println!(
        "ovr-race-batch: {} target card(s): ok={} failed={} skipped={}",
        total, ok, failed, skipped
    );
    if failed == 0 && skipped == 0 {
        println!("ovr-race-batch: RESULT=ALL-OK");
        0
    } else {
        if ok > 0 {
            println!(
                "ovr-race-batch: WARNING: {} earlier card(s) remain unlocked; no same-session retry",
                ok
            );
        }
        println!("ovr-race-batch: RESULT=FAIL");
        first_fail_code
    }
}

fn walk_candidates<'a>(drv: &'a dyn Phys, g: &Gpu) -> Option<(u64, PhysWindow<'a>, u32)> {
    let mut picked: Option<(u64, PhysWindow<'a>, u32)> = None; // (bar0, window, boot0)
    for bar0 in g.bar0_candidates() {
        const PAGES: u32 = 4096; // 16 MiB BAR0
        let win = match drv.map_physical(bar0, PAGES) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("map BAR0@{bar0:#x} failed: {e}");
                continue;
            }
        };
        let boot0 = win.read32(0);
        if boot0 == 0xFFFF_FFFF || boot0 == 0 {
            if picked.is_none() {
                picked = Some((bar0, win, boot0));
            }
            continue;
        }
        match family_of(boot0) {
            Some(_) => {
                picked = Some((bar0, win, boot0));
                break;
            }
            None => {
                if let Some((_, _, old_b)) = &picked {
                    if *old_b != 0 && *old_b != 0xFFFF_FFFF {
                        continue;
                    }
                }
                picked = Some((bar0, win, boot0));
            }
        }
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcfg_entry_validation_matches_loader_rules() {
        fn mcfg(entries: &[(u64, u16, u8, u8)]) -> Vec<u8> {
            let len = 44 + entries.len() * 16;
            let mut b = vec![0u8; len];
            b[0..4].copy_from_slice(b"MCFG");
            b[4..8].copy_from_slice(&(len as u32).to_le_bytes());
            for (i, &(base, seg, sb, eb)) in entries.iter().enumerate() {
                let o = 44 + i * 16;
                b[o..o + 8].copy_from_slice(&base.to_le_bytes());
                b[o + 8..o + 10].copy_from_slice(&seg.to_le_bytes());
                b[o + 10] = sb;
                b[o + 11] = eb;
            }
            b
        }
        let good = mcfg(&[(0xE000_0000, 0, 0x00, 0xFF)]);
        assert_eq!(parse_mcfg_base(&good, 1), Some(0xE000_0000));
        assert_eq!(parse_mcfg_base(&good, 0xFF), Some(0xE000_0000));
        // misaligned, zero, inverted bus range, out-of-range length and
        // truncated buffers are all refused without mapping anything.
        assert_eq!(parse_mcfg_base(&mcfg(&[(0xE000_1000, 0, 0, 0xFF)]), 1), None);
        assert_eq!(parse_mcfg_base(&mcfg(&[(0, 0, 0, 0xFF)]), 1), None);
        assert_eq!(parse_mcfg_base(&mcfg(&[(0xE000_0000, 0, 5, 2)]), 4), None);
        assert_eq!(parse_mcfg_base(&mcfg(&[(0xE000_0000, 0, 0, 0xFF)]), 0x100), None);
        assert_eq!(parse_mcfg_base(&good[..40], 1), None);
        let mut bad_len = good.clone();
        bad_len[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(parse_mcfg_base(&bad_len, 1), None);
    }

    #[test]
    fn parent_chain_rejects_non_pci_ancestors_and_bad_bdfs() {
        assert!(pci_ancestor_id("PCI\\VEN_8086&DEV_0E04&SUBSYS_00000000&REV_07\\4&1&0&0010"));
        assert!(!pci_ancestor_id("ACPI\\PNP0A08\\0"));
        assert!(!pci_ancestor_id("ACPI_HAL\\PNP0C08\\0"));
        assert!(!pci_ancestor_id("ROOT\\ACPI_HAL\\0000"));
        assert!(!pci_ancestor_id(""));
        assert_eq!(pci_bdf_from_props(Some(0), Some(0x0002_0000)), Some((0, 2, 0)));
        assert_eq!(pci_bdf_from_props(Some(1), Some(0x0000_0000)), Some((1, 0, 0)));
        assert_eq!(pci_bdf_from_props(Some(0), Some(0x0000_0007)), Some((0, 0, 7)));
        // out-of-range bus, function bit 3, device bit 5, and high junk bits
        // must never become an ECAM address.
        assert_eq!(pci_bdf_from_props(Some(0x100), Some(0)), None);
        assert_eq!(pci_bdf_from_props(Some(0), Some(0x0000_0008)), None);
        assert_eq!(pci_bdf_from_props(Some(0), Some(0x0020_0000)), None);
        assert_eq!(pci_bdf_from_props(Some(0), Some(0xffff_ffff)), None);
        assert_eq!(pci_bdf_from_props(None, Some(0)), None);
        assert_eq!(pci_bdf_from_props(Some(0), None), None);
    }

    #[test]
    fn fpb_plan_and_vac_match_barlow_ridge_caps() {
        let caps = 0x0001_0207u32;
        let plan = fpb_vector_plan(caps).unwrap();
        assert_eq!(plan.len(), 56);
        assert_eq!(plan.iter().filter(|(s, _)| *s == 0).count(), 32);
        assert_eq!(plan.iter().filter(|(s, _)| *s == 1).count(), 16);
        assert_eq!(plan.iter().filter(|(s, _)| *s == 2).count(), 8);
        assert!(plan.contains(&(1, 5)));
        assert!(plan.contains(&(2, 6)));
        assert!(plan.contains(&(2, 7)));
        assert_eq!(fpb_vac_select(0x0000_400f, 1, 5), 0x4005);
        assert_eq!(fpb_vac_select(0x0000_400f, 2, 7), 0x8007);
        // A cap with only RID + MEM Low supported emits no MEM High offsets.
        let p2 = fpb_vector_plan(0x0000_0003).unwrap();
        assert_eq!(p2.len(), 16);
        assert!(p2.iter().all(|(s, _)| *s <= 1));
        // Reserved size codes must fail closed rather than silently truncate.
        assert!(fpb_vector_plan(0x0000_0701).is_err());
    }

    #[test]
    fn fpb_capture_and_restore_round_trip() {
        use std::cell::RefCell;
        use std::collections::HashMap;
        let cfg = RefCell::new(vec![0u32; 256]);
        {
            let mut c = cfg.borrow_mut();
            c[0] = 0x5786_8086; // bridge ID
            c[0x50 / 4] = 0x0000_0015; // FPB header, next=0
            c[0x54 / 4] = 0x0001_0207; // caps (as in #522)
            c[0x6c / 4] = 0x0000_400f; // FPBVAC
        }
        let vecs: RefCell<HashMap<(u8, u8), u32>> = RefCell::new(HashMap::from([
            ((1, 5), 0x0080_ff00),
            ((2, 6), 0xffff_ffff),
            ((2, 7), 0xffff_ffff),
        ]));
        let rd = |off: u32| -> u32 {
            if off == 0x70 {
                let vac = cfg.borrow()[0x6c / 4];
                let sel = ((vac >> 14) & 3) as u8;
                let ofs = (vac & 0xff) as u8;
                *vecs.borrow().get(&(sel, ofs)).unwrap_or(&0)
            } else {
                cfg.borrow()[(off / 4) as usize]
            }
        };
        let wr = |off: u32, val: u32| {
            if off == 0x6c {
                cfg.borrow_mut()[0x6c / 4] = val;
            } else if off == 0x70 {
                let vac = cfg.borrow()[0x6c / 4];
                let sel = ((vac >> 14) & 3) as u8;
                let ofs = (vac & 0xff) as u8;
                vecs.borrow_mut().insert((sel, ofs), val);
            } else {
                cfg.borrow_mut()[(off / 4) as usize] = val;
            }
        };
        let bdf = (0x61, 0, 0);
        let snap = fpb_capture_on(bdf, 0x50, &rd, &wr).unwrap().unwrap();
        assert_eq!(snap.caps, 0x0001_0207);
        assert_eq!(snap.vac, 0x400f);
        assert_eq!(snap.vectors.len(), 56);
        assert_eq!(cfg.borrow()[0x6c / 4], 0x400f);

        // Simulate Windows pci.sys disable: selector moved, vectors cleared.
        cfg.borrow_mut()[0x6c / 4] = 0x8007;
        vecs.borrow_mut().insert((1, 5), 0x0080_0000);
        vecs.borrow_mut().insert((2, 6), 0);
        vecs.borrow_mut().insert((2, 7), 0);
        let mut lines = Vec::new();
        fpb_restore_on(&snap, &rd, &wr, &mut lines).unwrap();
        let v = vecs.borrow();
        assert_eq!(v.get(&(1, 5)), Some(&0x0080_ff00));
        assert_eq!(v.get(&(2, 6)), Some(&0xffff_ffff));
        assert_eq!(v.get(&(2, 7)), Some(&0xffff_ffff));
        assert_eq!(cfg.borrow()[0x6c / 4], 0x400f);
        assert!(lines.iter().any(|l| l.contains("ECAM-FPB-RESTORE upstream 61:00.0")));
        assert!(lines.iter().any(|l| l.contains("sel=0x8006")));
    }

    // ---- ECAM rescue core (issue #472: CMD MEM/BME clear after PnP disable)

    fn fake_pci_cfg(
        id: u32,
        cmd: u16,
        status: u16,
        bar0_lo: u32,
        bar0_hi: u32,
        pmcsr: u16,
    ) -> std::cell::RefCell<Vec<u32>> {
        let mut regs = vec![0u32; 256];
        regs[0] = id;
        regs[1] = ((status as u32) << 16) | cmd as u32;
        regs[2] = 0x0300_00a1; // class 0x030000, rev a1
        regs[4] = bar0_lo;
        if (bar0_lo & 0x6) == 0x4 {
            regs[5] = bar0_hi;
        }
        regs[0x34 / 4] = 0x40; // PM cap
        regs[0x40 / 4] = 0x01 | (0x50 << 8); // PM -> PCIe cap
        regs[0x44 / 4] = pmcsr as u32; // PMCSR
        regs[0x50 / 4] = 0x10; // PCIe cap, end of chain
        regs[0x60 / 4] = 0x0140 | (0x1081 << 16); // LnkCtl/LnkSta
        std::cell::RefCell::new(regs)
    }

    fn fake_rd(cfg: &std::cell::RefCell<Vec<u32>>, off: u32) -> u32 {
        cfg.borrow().get((off / 4) as usize).copied().unwrap_or(0xffff_ffff)
    }

    fn fake_wr(cfg: &std::cell::RefCell<Vec<u32>>, off: u32, v: u32) {
        let mut r = cfg.borrow_mut();
        match off {
            // Command low half-word only; status high half-word keeps RW1C
            // semantics (writing 0 does not clear bits).
            0x04 => r[1] = (r[1] & 0xffff_0000) | (v & 0xffff),
            _ => {
                let i = (off / 4) as usize;
                if i < r.len() {
                    r[i] = v;
                }
            }
        }
    }

    #[test]
    fn ecam_rescue_restores_cmd_decode_and_preserves_status() {
        let cfg = fake_pci_cfg(0x28a1_10de, 0x0000, 0x0010, 0x7500_0000, 0, 0x0008);
        let rd = |off: u32| fake_rd(&cfg, off);
        let wr = |off: u32, v: u32| fake_wr(&cfg, off, v);
        let mut lines = Vec::new();
        let after = rescue_pci_config_io(
            (1, 0, 0),
            &rd,
            &wr,
            0x7500_0000,
            Some(0x28a1),
            &mut lines,
        )
        .expect("CMD-only teardown must be rescued");
        assert_eq!(after.cmd, 0x0006);
        assert_eq!(after.bar0_base(), 0x7500_0000);
        assert_eq!(after.status, 0x0010, "RW1C status bits must survive CMD write");
        assert_eq!(after.pmcsr, Some(0x0008));
        assert_eq!(after.lnkctl, Some(0x0140));
        assert_eq!(after.lnksta, Some(0x1081));
        assert!(lines.iter().any(|l| l.contains("endpoint CMD 0x0000 -> 0x0006")));
    }

    #[test]
    fn ecam_rescue_wakes_d3hot_and_keeps_no_soft_reset() {
        let cfg = fake_pci_cfg(0x28a1_10de, 0x0000, 0, 0x7500_0000, 0, 0x000b);
        let rd = |off: u32| fake_rd(&cfg, off);
        let wr = |off: u32, v: u32| fake_wr(&cfg, off, v);
        let mut lines = Vec::new();
        let after = rescue_pci_config_io(
            (1, 0, 0),
            &rd,
            &wr,
            0x7500_0000,
            Some(0x28a1),
            &mut lines,
        )
        .expect("D3hot with reachable ECAM must wake");
        assert_eq!(after.pmcsr, Some(0x0008), "D0 + NSR=1 preserved");
        assert_eq!(after.cmd, 0x0006);
        assert!(lines.iter().any(|l| l.contains("PMCSR power state D3 -> D0")));
    }

    #[test]
    fn ecam_rescue_restores_zeroed_32bit_bar0() {
        let cfg = fake_pci_cfg(0x28a1_10de, 0x0000, 0, 0x0000_0000, 0, 0x0008);
        let rd = |off: u32| fake_rd(&cfg, off);
        let wr = |off: u32, v: u32| fake_wr(&cfg, off, v);
        let mut lines = Vec::new();
        let after = rescue_pci_config_io(
            (1, 0, 0),
            &rd,
            &wr,
            0x7500_0000,
            Some(0x28a1),
            &mut lines,
        )
        .expect("zeroed BAR0 must be restored from the probed base");
        assert_eq!(after.bar0_base(), 0x7500_0000);
        assert_eq!(after.cmd, 0x0006);
        assert!(lines.iter().any(|l| l.contains("BAR0 register restored")));
    }

    #[test]
    fn ecam_rescue_restores_64bit_bar0_pair() {
        let cfg = fake_pci_cfg(
            0x28a1_10de,
            0x0000,
            0,
            0x1000_0004,
            0x0000_0001,
            0x0008,
        );
        let rd = |off: u32| fake_rd(&cfg, off);
        let wr = |off: u32, v: u32| fake_wr(&cfg, off, v);
        let mut lines = Vec::new();
        let after = rescue_pci_config_io(
            (1, 0, 0),
            &rd,
            &wr,
            0x2_2000_0000,
            Some(0x28a1),
            &mut lines,
        )
        .expect("64-bit BAR0 pair must restore both halves");
        assert_eq!(after.bar0_base(), 0x2_2000_0000);
        assert_eq!(after.bar0_lo & 0xf, 0x4, "BAR type bits preserved");
        assert_eq!(after.cmd, 0x0006);
    }

    #[test]
    fn ecam_rescue_refuses_wrong_identity_without_writes() {
        let cfg = fake_pci_cfg(0x28a0_10de, 0x0000, 0, 0x7500_0000, 0, 0x000b);
        let before = cfg.borrow().clone();
        let rd = |off: u32| fake_rd(&cfg, off);
        let wr = |off: u32, v: u32| fake_wr(&cfg, off, v);
        let mut lines = Vec::new();
        let err = rescue_pci_config_io(
            (1, 0, 0),
            &rd,
            &wr,
            0x7500_0000,
            Some(0x28a1),
            &mut lines,
        )
        .expect_err("device-id mismatch must refuse");
        assert!(err.contains("does not match target"), "{err}");
        assert_eq!(*cfg.borrow(), before, "no config write on identity refusal");
    }

    #[test]
    fn ecam_rescue_refuses_unreadable_config_and_non_nvidia() {
        let all_ones = fake_pci_cfg(0xffff_ffff, 0, 0, 0, 0, 0xffff);
        let rd = |off: u32| fake_rd(&all_ones, off);
        let wr = |off: u32, v: u32| fake_wr(&all_ones, off, v);
        let mut lines = Vec::new();
        let err = rescue_pci_config_io((1, 0, 0), &rd, &wr, 0x7500_0000, Some(0x28a1), &mut lines)
            .expect_err("all-ones config must fail closed");
        assert!(err.contains("ECAM config unreadable"), "{err}");

        let other = fake_pci_cfg(0x28a1_8086, 0x0000, 0, 0x7500_0000, 0, 0x0008);
        let rd = |off: u32| fake_rd(&other, off);
        let wr = |off: u32, v: u32| fake_wr(&other, off, v);
        let mut lines = Vec::new();
        let err = rescue_pci_config_io((1, 0, 0), &rd, &wr, 0x7500_0000, None, &mut lines)
            .expect_err("non-NVIDIA vendor must fail closed");
        assert!(err.contains("not an NVIDIA function"), "{err}");
    }

    #[test]
    fn ecam_rescue_clears_mem_while_rewriting_bar0() {
        let cfg = fake_pci_cfg(0x28a1_10de, 0x0006, 0, 0x1000_0000, 0, 0x0008);
        let rd = |off: u32| fake_rd(&cfg, off);
        let wr = |off: u32, v: u32| fake_wr(&cfg, off, v);
        let mut lines = Vec::new();
        let after = rescue_pci_config_io(
            (1, 0, 0),
            &rd,
            &wr,
            0x7500_0000,
            Some(0x28a1),
            &mut lines,
        )
        .expect("BAR0 move must restore");
        assert_eq!(after.bar0_base(), 0x7500_0000);
        assert_eq!(after.cmd, 0x0006);
    }

    #[test]
    fn bridge_window_coverage_helper() {
        assert!(layer_covers(Some((0x7000_0000, 0x7fff_ffff)), 0x7500_0000, 0x75ff_ffff));
        assert!(!layer_covers(Some((0x8000_0000, 0x8fff_ffff)), 0x7500_0000, 0x75ff_ffff));
        assert!(!layer_covers(None, 0x7500_0000, 0x75ff_ffff));
    }

    #[test]
    fn bar0_recovery_runs_before_the_gate() {
        fn gpu(id: &str, ranges: Vec<(u64, u64)>) -> Gpu {
            Gpu {
                id: id.into(),
                ranges,
                bdf: Some((1, 0, 0)),
                devinst: 0,
            }
        }
        let empty_id = "PCI\\VEN_10DE&DEV_25E2&SUBSYS_382D17AA";
        let small_id = "PCI\\VEN_10DE&DEV_25A2&SUBSYS_00000000";
        let full_id = "PCI\\VEN_10DE&DEV_2504&SUBSYS_00000000";
        let mut gpus = vec![
            // parked/unstarted: no PnP range at all -> recovery must run
            gpu(empty_id, vec![]),
            // a PnP range exists but is not BAR0-class -> recovery must run
            gpu(small_id, vec![(0x1000_0000, 0x1000_ffff)]),
            // already BAR0-class -> recovery must NOT run
            gpu(full_id, vec![(0x2000_0000, 0x20ff_ffff)]),
        ];
        let mut seen = Vec::new();
        let dropped = recover_bar0_and_gate(&mut gpus, |g| {
            seen.push(g.id.clone());
            if g.id == empty_id {
                Some((0x3000_0000, 0x30ff_ffff))
            } else {
                None
            }
        });
        assert_eq!(seen, vec![empty_id.to_string(), small_id.to_string()]);
        assert_eq!(gpus.len(), 2);
        assert_eq!(gpus[0].id, empty_id);
        assert_eq!(gpus[0].bar0_candidates(), vec![0x3000_0000]);
        assert_eq!(gpus[1].id, full_id);
        assert_eq!(dropped, vec![small_id.to_string()]);
    }

    #[test]
    fn secure_pci_gate_matrix() {
        // Four-input matrix: registry VBS × SDEV × SystemGuard × WMI fallback.
        // Covers #244/#265/#267 fail-closed semantics plus the #418 WMI
        // fallback: WMI is queried ONLY when registry VBS is None AND SDEV is
        // Some(true); 0/1 clears the gate, 2/other/None stays armed.
        let vbs_cases = [None, Some(0), Some(1), Some(2), Some(7)];
        let sdev_cases = [Some(true), Some(false), None];
        let guard_cases = [Some(true), Some(false), None];
        let wmi_cases = [Some(0), Some(1), Some(2), Some(9), None];
        for vbs in vbs_cases {
            for sdev in sdev_cases {
                for guard in guard_cases {
                    for wmi in wmi_cases {
                        let expected_armed = match vbs {
                            Some(2) => sdev == Some(true) || guard == Some(true),
                            Some(_) => false,
                            None => {
                                if sdev == Some(true) {
                                    !matches!(wmi, Some(0) | Some(1))
                                } else {
                                    false
                                }
                            }
                        };
                        let expect_wmi_calls =
                            u32::from(vbs.is_none() && sdev == Some(true));
                        let wmi_calls = std::cell::Cell::new(0u32);
                        let got = secure_pci_armed_with(
                            || vbs,
                            || sdev,
                            || guard,
                            || {
                                wmi_calls.set(wmi_calls.get() + 1);
                                wmi
                            },
                        );
                        assert_eq!(
                            got, expected_armed,
                            "registry VBS={vbs:?}, SDEV={sdev:?}, SystemGuard={guard:?}, WMI={wmi:?}"
                        );
                        assert_eq!(
                            wmi_calls.get(),
                            expect_wmi_calls,
                            "WMI closure calls for registry VBS={vbs:?}, SDEV={sdev:?}, SystemGuard={guard:?}, WMI={wmi:?}"
                        );
                    }
                }
            }
        }
        // Named regression anchors from the issue history.
        // #244/#265: registry value absent + SDEV present + WMI unavailable
        // (None) -> fail-closed regardless of SystemGuard.
        for guard in [Some(true), Some(false), None] {
            assert!(secure_pci_armed_with(|| None, || Some(true), || guard, || None));
            assert!(secure_pci_armed_with(|| None, || Some(true), || guard, || Some(2)));
            assert!(secure_pci_armed_with(|| None, || Some(true), || guard, || Some(9)));
        }
        // #418: registry value absent + SDEV present + WMI reports off (0) or
        // configured-not-running (1) -> pass.
        for wmi in [Some(0), Some(1)] {
            for guard in [Some(true), Some(false), None] {
                assert!(!secure_pci_armed_with(|| None, || Some(true), || guard, || wmi));
            }
        }
        // #265/#267: registry 0/1 and SDEV absent/unknown branches never query WMI.
        for vbs in [Some(0), Some(1), Some(2)] {
            for sdev in [Some(false), None] {
                let calls = std::cell::Cell::new(0u32);
                let _ = secure_pci_armed_with(
                    || vbs,
                    || sdev,
                    || Some(true),
                    || {
                        calls.set(calls.get() + 1);
                        Some(0)
                    },
                );
                assert_eq!(calls.get(), 0, "WMI queried for registry VBS={vbs:?}, SDEV={sdev:?}");
            }
        }
    }

    #[test]
    fn powershell_exe_is_absolute_if_found() {
        if let Some(path) = powershell_exe() {
            assert!(path.is_absolute(), "bare/path fallback not allowed: {path:?}");
            assert!(path.is_file(), "resolved PowerShell must exist: {path:?}");
        }
    }

    #[test]
    fn parse_wmi_vbs_status_output() {
        assert_eq!(parse_wmi_vbs_status("0"), Some(0));
        assert_eq!(parse_wmi_vbs_status("0\r\n"), Some(0));
        assert_eq!(parse_wmi_vbs_status(" 1 \r\n"), Some(1));
        assert_eq!(parse_wmi_vbs_status("\t2\n"), Some(2));
        // A single integer outside the documented 0/1/2 is parsed but the
        // gate treats it as unexpected and stays armed.
        assert_eq!(parse_wmi_vbs_status("9\n"), Some(9));
        assert_eq!(parse_wmi_vbs_status(""), None);
        assert_eq!(parse_wmi_vbs_status(" \r\n\t"), None);
        assert_eq!(parse_wmi_vbs_status("garbage"), None);
        assert_eq!(parse_wmi_vbs_status("VBS=0"), None);
        assert_eq!(parse_wmi_vbs_status("-1"), None);
        assert_eq!(parse_wmi_vbs_status("0 1"), None);
        assert_eq!(parse_wmi_vbs_status("0\r\n2\r\n"), None);
        assert_eq!(parse_wmi_vbs_status("0\r\ngarbage"), None);
    }

    #[test]
    fn secure_pci_sdev_table() {
        assert_eq!(sdev_table_present(0, b""), Some(false));
        assert_eq!(sdev_table_present(8, b""), None);
        assert_eq!(sdev_table_present(8, b"SDE"), None);
        assert_eq!(sdev_table_present(4, b"MCFG"), None);
        assert_eq!(sdev_table_present(4, b"SDEV"), Some(true));
        assert_eq!(sdev_table_present(8, b"SDEVdata"), Some(true));
    }

    #[test]
    fn secure_pci_refusal_guidance() {
        let message = SECURE_PCI_REFUSAL
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        for required in [
            "SECURE_PCI_CONFIG_SPACE_ACCESS_VIOLATION",
            "SDEV (Secure Devices) ACPI table plus VBS RUNNING",
            "fail-closed",
            "Win32_DeviceGuard.VirtualizationBasedSecurityStatus",
            "WMI 0/1 clears the gate",
            "failed/timed-out query is refused fail-closed",
            "issues #244/#418",
            r"Get-CimInstance -Namespace root\Microsoft\Windows\DeviceGuard -ClassName Win32_DeviceGuard | Select-Object VirtualizationBasedSecurityStatus, SecurityServicesRunning",
            "off-switch is FIRMWARE",
            "UEFI option that publishes the SDEV table",
        ] {
            assert!(message.contains(required), "missing {required:?}");
        }
    }

    #[test]
    fn readout1_uses_the_gapped_offsets() {
        // GB206/GB202/GB203M stock word: imla0 fmla16 fmla32 ffma imla1
        // imla2 imla3 imla4 DP = 0 0 3 0 3 3 0 3 0. A contiguous 3-bit
        // decode prints four out-of-range 6s here.
        assert_eq!(decode_readout1(0x00C3_6180), "0 0 3 0 3 3 0 3 0");
        assert!(decode_readout1(0x00C3_6180)
            .split(' ')
            .all(|f| f.parse::<u32>().unwrap() <= 7));
    }

    #[test]
    fn blackwell_plm_is_recognised() {
        assert_eq!(decode_plm(0xFFFF_FB8F), "closed (PL3-only writes)");
        assert_eq!(decode_plm(0xFFFF_FF8F), "closed (stock)");
        assert_eq!(decode_plm(0xFFFF_FFFF), "OPEN");
    }

    #[test]
    fn boot0_liveness_rejects_all_ones_teardown() {
        let expected = 0x1660_00a1;
        let rd_ok = |_off: u32| expected;
        let rd_ff = |_off: u32| 0xFFFF_FFFF;
        let rd_changed = |_off: u32| expected ^ 1;
        let rd_zero = |_off: u32| 0u32;
        assert!(bar0_alive(&rd_ok, expected));
        assert!(!bar0_alive(&rd_ff, expected));
        assert!(!bar0_alive(&rd_changed, expected));
        assert!(!bar0_alive(&rd_zero, expected));
    }

    #[test]
    fn pcie_cap_finder_handles_standard_and_extended_chains() {
        // Standard chain: 0x40 PM -> 0x50 PCIe (cap id 0x10).
        let rd = |off: u32| match off {
            0x34 => 0x40,
            0x40 => 0x0000_0001 | (0x50 << 8),
            0x50 => 0x0000_0010,
            _ => 0,
        };
        assert_eq!(find_pcie_cap_off(&rd), Some(0x50));
        // Root ports whose PCIe cap lives in the extended chain.
        let rd_ext = |off: u32| match off {
            0x34 => 0,
            0x100 => 0x0000_0013 | (0x200 << 20), // extended cap 0x0013 -> next 0x200
            0x200 => 0x0000_0010,                 // PCIe extended cap
            _ => 0,
        };
        assert_eq!(find_pcie_cap_off(&rd_ext), Some(0x200));
        // All-FF teardown window must terminate without looping.
        let rd_ff = |_off: u32| 0xFFFF_FFFF;
        assert_eq!(find_pcie_cap_off(&rd_ff), None);
    }

    #[test]
    fn pl_link_rate_and_kick_decode() {
        // 50HX #78 cold 0x310036: rate_sel=0, bit20/bit16 latches set.
        let cold = decode_pl_link_rate(0x0031_0036);
        assert!(cold.contains("rate_sel=0"));
        assert!(cold.contains("bit20_latch=1"));
        assert!(cold.contains("bit16_latch=1"));
        assert!(cold.contains("burn one-shot"));
        // #78 post-D3 0x220036: latches clear, rate_sel=1.
        let d3 = decode_pl_link_rate(0x0022_0036);
        assert!(d3.contains("rate_sel=1"));
        assert!(d3.contains("bit20_latch=0"));
        assert!(d3.contains("bit16_latch=0"));
        assert!(!d3.contains("burn one-shot"));
        // #78 post-policy 0x240036: Gen2 selector 2.
        let gen2 = decode_pl_link_rate(0x0024_0036);
        assert!(gen2.contains("rate_sel=2(Gen2=2)"));
        assert!(gen2.contains("bit20_latch=0"));
        // TU106 stock 0x130036 has the same cold latches, rate_sel=1.
        let tu106 = decode_pl_link_rate(0x0013_0036);
        assert!(tu106.contains("rate_sel=1"));
        assert!(tu106.contains("bit20_latch=1"));
        assert!(tu106.contains("bit16_latch=1"));

        assert!(decode_xve_ovr_ltssm(6).contains("one-shot per power cycle"));
        assert_eq!(decode_xve_ovr_ltssm(0), "no kick latched");
        assert!(decode_xve_ovr_ltssm(2).contains("XVE_LTSSM=2"));

        assert!(xp3g_val3_hint(0x1648_0000, 0x1648_0000).contains("match"));
        assert!(xp3g_val3_hint(0x1648_0000, 0x200000).contains("differ"));
        assert!(xp3g_val3_hint(0, 0).is_empty());
        assert!(xp3g_val3_hint(0xbadf_5040, 0).is_empty());
    }

    #[test]
    fn blackwell_dump_renders_without_panicking() {
        // The two PR-added side-evidence rows must stay in BLACKWELL_ROWS
        // (docs/blackwell-gb20x-status.md lists both; they went missing from
        // the source once already).
        assert!(
            BLACKWELL_ROWS
                .iter()
                .any(|&(n, o)| n == "SM_ISSUE_RATE_MODIFIER" && o == 0x0050_4204)
        );
        assert!(
            BLACKWELL_ROWS
                .iter()
                .any(|&(n, o)| n == "SEC2_PLM" && o == 0x0084_03C4)
        );
        let rd = |off: u32| match off {
            0x0082_3800 | 0x0082_3804 => 0xFFFF_FB8F,
            0x0082_3818 => 0x00C3_6180,
            0x0082_381C => 0x0627_7073,
            0x0082_3820 => 0x0002_5005,
            0x0050_4204 => 5,
            0x0084_03C4 => 0x0000_0B0F,
            _ => 0,
        };
        dump_debug(&rd, "blackwell-gb2");
    }

    #[test]
    fn tpc_matrix_blackwell_gb203_5070ti_real_status_vector() {
        // Issue #237 comment 8155027215 (Gigabyte RTX 5070 Ti, 10de:2c05,
        // PMC_BOOT_0=0x1b3000a1): 7 GPC x 6 TPC = 42/84 SM full die;
        // STATUS_OPT_GPC=0x00000f81 disables GPC0 (bit0; bits7..11 sentinel),
        // STATUS_TPC = ff/c1/c0/c0/c0/c0/c0 -> GPC1.TPC0 off, GPC2..6 full,
        // giving 35/42 TPC = 70/84 SM.
        let boot0 = 0x1b30_00a1;
        let mut regs: Vec<(u32, u32)> = vec![
            (0x0000_0000, boot0),
            (PTOP_SCAL_NUM_GPCS, 7),
            (PTOP_SCAL_TPC_GPC, 6),
            (AMPADA_STATUS_OPT_GPC, 0x0000_0f81),
        ];
        let rows = [0xffu32, 0xc1, 0xc0, 0xc0, 0xc0, 0xc0, 0xc0];
        for (g, &row) in rows.iter().enumerate() {
            let g = g as u32;
            regs.push((TPC_STATUS_BASE + 4 * g, row));
            regs.push((TPC_CTRL_BASE + 4 * g, 0));
        }
        for g in 0..8u32 {
            regs.push((AMPADA_TPC_DEFECTIVE[g as usize], 0xbadf_5040));
            regs.push((AMPADA_TPC_DISABLE_CP[g as usize], 0xbadf_5040));
        }
        let rd = |off: u32| {
            regs.iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        let scan = read_tpc_scan(&rd);
        assert_eq!(scan.name, "GB203");
        assert_eq!(scan.widths, vec![6u8; 7]);
        assert_eq!(scan.matrix.active_tpcs, 35);
        assert_eq!(scan.matrix.active_sms, 70);
        assert_eq!(scan.full_tpcs, 42);
        assert_eq!(scan.full_sms, 84);
        assert_eq!(scan.matrix.gpc_disabled_tpcs, 6);
        assert_eq!(scan.matrix.unknown_prot_tpcs, 1);
        assert_eq!(scan.matrix.bad_gpcs, 0);
        print_tpc_scan(&scan, true);
        dump_tpc(&rd);
    }

    #[test]
    fn tpc_dump_renders_without_panicking() {
        // 4080-shaped (AD103): GPC0/GPC1 one TPC off, GPC3 4-TPC sentinel, absent
        // GPC7..11 reads 0x3f. The die-aware scan must ignore the absent slots.
        let rd = |off: u32| match off {
            0x0000_0000 => 0x1930_00a1,
            0x0082_0C38 => 1,
            0x0082_0C3C => 1,
            0x0082_0C44 => 0x30,
            0x0082_0C1C => 0x0000_0f80,
            0x0082_0C54..=0x0082_0C60 => 0x3f,
            _ => 0,
        };
        let scan = read_tpc_scan(&rd);
        print_tpc_scan(&scan, true);
    }

    #[test]
    fn gr_plan_blackwell_maps_active_slots_and_relocated_pes() {
        // Issue #237 5070 Ti: PTOP 7 GPCs, STATUS_OPT_GPC=0x0f81 disables
        // GPC0; dense window slots 0..5 map to GPC1..6. STATUS_TPC/PES use
        // the physical GPC index (GB20x PES 0x822a78+4*gpc, not 0x820dbc).
        let rd = |off: u32| match off {
            0x0000_0000 => 0x1b30_00a1,
            PTOP_SCAL_NUM_GPCS => 7,
            PTOP_SCAL_TPC_GPC => 6,
            AMPADA_STATUS_OPT_GPC => 0x0000_0f81,
            GR_PLAN_UNITS_OFF => 0x1444_18a5,
            o if (1..6u32).any(|s| o == GR_PLAN_UNITS_OFF + GR_PLAN_SLOT_STRIDE * s) => {
                0x1444_18c6
            }
            o if (1..=6u32).any(|g| o == GB20X_PES_STATUS_BASE + 4 * g) => 4,
            _ => 0,
        };
        assert_eq!(gr_plan_blackwell_slots(&rd), 7);
        assert_eq!(
            blackwell_gr_plan_cols(&rd),
            vec![(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6)]
        );
        dump_gr_plan(&rd, "blackwell-gb2");
    }

    #[test]
    fn gr_plan_ampere_legacy_slots_render_without_panicking() {
        // Legacy Ampere 0x10000 per-slot sweep: UNITS follows the fuse plane
        // (5/5/6), gate 0 on all slots so only the main-path matrix is printed.
        let rd = |off: u32| match off {
            0x0050_2608 => 0x0044_0005,
            0x0051_2608 => 0x0044_0005,
            0x0052_2608 => 0x0044_0006,
            0x0082_0C38 => 1,
            0x0082_0C3C => 1,
            _ => 0,
        };
        dump_gr_plan(&rd, "ampere");
    }

    #[test]
    fn gr_plan_turing_uses_21c38_status_base_and_skips_pes() {
        // TU106 full 2070 shape: 3 active GPCs, 0x8000 dense windows.
        let rd = |off: u32| match off {
            0x0000_0000 => 0x1660_00A1,
            0x0002_1C1C => 0,
            0x0002_1C44 => 0x3f,
            0x0050_2608 => 0x0004_0006,
            0x0050_A608 => 0x0004_0006,
            0x0051_2608 => 0x0004_0006,
            0x0052_2608 => 0xBADF_2024,
            _ => 0,
        };
        dump_gr_plan(&rd, "turing");
        let (cols, status_gpc, mask_known, active_mask, full) =
            dense_gr_plan_cols(&rd, TURING_STATUS_OPT_GPC);
        assert_eq!((status_gpc, mask_known, active_mask, full), (0, true, 0x7, 3));
        assert_eq!(cols, vec![(0usize, 0usize), (1, 1), (2, 2)]);
        // Physical GPC0 disabled -> dense units 0/1 map to physical GPC1/GPC2.
        let rd_masked = |off: u32| match off {
            0x0002_1C1C => 0x1,
            _ => rd(off),
        };
        let (cols2, _, _, active_mask2, _) =
            dense_gr_plan_cols(&rd_masked, TURING_STATUS_OPT_GPC);
        assert_eq!(active_mask2, 0x6);
        assert_eq!(cols2, vec![(0usize, 1usize), (1, 2)]);
        dump_gr_plan(&rd_masked, "turing");
    }

    #[test]
    fn gr_plan_ada_uses_dense_8000_stride_and_reads_pes_per_physical_gpc() {
        // AD107 full 4060 shape: 3 active GPC x 4 TPC, 0x8000 dense windows.
        let rd = |off: u32| match off {
            0x0000_0000 => 0x1970_00A1,
            0x0082_0C1C => 0,
            0x0082_0C38 => 0x30,
            0x0082_0C3C => 0x30,
            0x0082_0C40 => 0x30,
            0x0050_2608 => 0x0044_0004,
            0x0050_A608 => 0x0044_0004,
            0x0051_2608 => 0x0044_0004,
            0x0052_2608 => 0xBADF_2024,
            0x0082_0DBC => 4,
            0x0082_0DC0 => 4,
            0x0082_0DC4 => 4,
            _ => 0,
        };
        dump_gr_plan(&rd, "ada");
        let (cols, status_gpc, mask_known, active_mask, full) =
            dense_gr_plan_cols(&rd, AMPADA_STATUS_OPT_GPC);
        assert_eq!((status_gpc, mask_known, active_mask, full), (0, true, 0x7, 3));
        assert_eq!(cols, vec![(0usize, 0usize), (1, 1), (2, 2)]);
        let rd_masked = |off: u32| match off {
            0x0082_0C1C => 0x1,
            _ => rd(off),
        };
        let (cols2, _, _, active_mask2, _) =
            dense_gr_plan_cols(&rd_masked, AMPADA_STATUS_OPT_GPC);
        assert_eq!(active_mask2, 0x6);
        assert_eq!(cols2, vec![(0usize, 1usize), (1, 2)]);
        dump_gr_plan(&rd_masked, "ada");
    }

    #[test]
    fn gr_plan_ada_dense_covers_all_12_gpcs() {
        // AD102 4090 shape: 12 GPCs. Dense columns must span all active GPCs,
        // not inherit the legacy 8-slot Ampere cap.
        let rd = |off: u32| match off {
            0x0000_0000 => 0x1920_00A1,
            0x0082_0C1C => 0,
            0x0050_2608 => 0x0044_0006,
            _ => 0,
        };
        let (cols, status_gpc, mask_known, active_mask, full) =
            dense_gr_plan_cols(&rd, AMPADA_STATUS_OPT_GPC);
        assert_eq!((status_gpc, mask_known, active_mask, full), (0, true, 0xfff, 12));
        assert_eq!(cols.len(), 12);
        assert_eq!(cols[11], (11, 11));

        // One whole-GPC disabled (GPC4, mask 0x10): 11 active dense units map
        // around the hole and must still reach slot10 -> GPC11.
        let rd_masked = |off: u32| match off {
            0x0082_0C1C => 0x10,
            _ => rd(off),
        };
        let (cols2, _, _, active_mask2, _) =
            dense_gr_plan_cols(&rd_masked, AMPADA_STATUS_OPT_GPC);
        assert_eq!(active_mask2, 0xfef);
        assert_eq!(cols2.len(), 11);
        assert_eq!(cols2[4], (4, 5));
        assert_eq!(cols2[10], (10, 11));
        dump_gr_plan(&rd_masked, "ada");
    }

    #[test]
    fn gr_plan_gate_taken_prints_conditional_cluster_and_tables_are_the_extracted_sets() {
        assert_eq!(GR_PLAN_MAIN.len(), 35);
        assert_eq!(GR_PLAN_COND.len(), 63);
        let rd = |off: u32| if off == 0x0050_0420 { 1 } else { 0 };
        dump_gr_plan(&rd, "ampere");
    }

    #[test]
    fn ampere_and_ada_die_layouts_cover_ga10x_and_ad10x() {
        let cases: [(u32, &str, usize, usize, u32); 12] = [
            (0x170, "GA100", 8, 64, 128),
            (0xB72, "GA102", 7, 42, 84),
            (0xB73, "GA103", 6, 30, 60),
            (0xB74, "GA104", 6, 24, 48),
            (0xB76, "GA106", 3, 15, 30),
            (0xB77, "GA107", 2, 10, 20),
            (0x192, "AD102", 12, 72, 144),
            (0x193, "AD103", 7, 40, 80),
            (0x194, "AD104", 5, 30, 60),
            (0x196, "AD106", 3, 18, 36),
            (0x197, "AD107", 3, 12, 24),
            (0x180, "GH100", 8, 72, 144),
        ];
        for (id, name, gpcs, full_tpc, full_sm) in cases {
            let d = die_by_boot0((id << 20) | 0x00a1).expect(name);
            assert_eq!(d.name, name);
            assert_eq!(d.die_id, id);
            assert_eq!(d.gpcs(), gpcs, "{name}");
            assert_eq!(d.full_tpcs(), full_tpc, "{name}");
            assert_eq!(d.full_sms(), full_sm, "{name}");
        }
        // AD103 is the mixed-width die: GPC3 has 4 TPC, the six others 6.
        let ad103 = die_by_boot0(0x1930_00a1).unwrap();
        assert_eq!(ad103.widths, &[6, 6, 6, 4, 6, 6, 6]);
        assert_eq!(layout_desc(ad103.widths), "7 GPC (6/6/6/4/6/6/6 TPC/GPC) x 2 SM");
        // Family tags stay disjoint across the shared die-id lookup.
        assert_eq!(die_by_boot0(0xB720_00a1).unwrap().family, DieFamily::Ampere);
        assert_eq!(die_by_boot0(0x1920_00a1).unwrap().family, DieFamily::Ada);
        assert_eq!(die_by_boot0(0x1660_00a1).unwrap().family, DieFamily::Turing);
        assert_eq!(die_by_boot0(0x1800_00a1).unwrap().family, DieFamily::Hopper);
        assert_eq!(die_by_boot0(0x1800_00a1).unwrap().widths, &[9; 8]);
    }

    #[test]
    fn tpc_matrix_ad107_ignores_sentinel_and_absent_gpcs() {
        // 4060 Laptop stock: 3 GPC x 4 TPC, STATUS 0x30 = bits[5:4] sentinel.
        // This is the case the old 8-GPC raw scanner misread as 36 TPCs off.
        let ad107 = die_by_boot0(0x1970_00a1).unwrap();
        let m = build_tpc_matrix(
            ad107,
            &[0x30, 0x30, 0x30],
            &[0, 0, 0],
            &[0, 0, 0],
            0x0000_0ff8,
        );
        assert_eq!(m.active_tpcs, 12);
        assert_eq!(m.active_sms, 24);
        assert_eq!(m.disable_off_tpcs, 0);
        assert_eq!(m.defect_tpcs, 0);
        assert!(m.lines.iter().any(|l| l.contains("AD107: 3 GPC x 4 TPC")));
        assert!(m.lines.iter().any(|l| l.contains("4-TPC/GPC die")));
        assert!(m.lines.iter().any(|l| l.contains("12/12 TPC active = 24/24 SM")));

        // 4050 Laptop: GPC0.TPC0 SKU trim (DEF/CP=0) + GPC1.TPC0 RECONF cut.
        let m = build_tpc_matrix(
            ad107,
            &[0x31, 0x31, 0x30],
            &[0, 0, 0],
            &[0, 0, 0],
            0x0000_0ff8,
        );
        assert_eq!(m.active_tpcs, 10);
        assert_eq!(m.active_sms, 20);
        assert_eq!(m.disable_off_tpcs, 2);
        assert_eq!(m.defect_tpcs, 0);
    }

    #[test]
    fn tpc_matrix_ga104_3070_sentinel_and_cut() {
        // RTX 3070 (2484) standard vector; GPC4.TPC0 is the only physical cut.
        let ga104 = die_by_boot0(0xB740_00a1).unwrap();
        let m = build_tpc_matrix(
            ga104,
            &[0x30, 0x30, 0x30, 0x30, 0x31, 0x30],
            &[0; 6],
            &[0; 6],
            0x0000_0040,
        );
        assert_eq!(m.active_tpcs, 23);
        assert_eq!(m.active_sms, 46);
        assert_eq!(m.disable_off_tpcs, 1);
        assert_eq!(m.defect_tpcs, 0);
        let gpc4 = m.lines.iter().find(|l| l.starts_with("  GPC4")).unwrap();
        assert_eq!(gpc4.matches("[OFF]").count(), 1, "{gpc4}");
        assert_eq!(gpc4.matches("[ ON]").count(), 3, "{gpc4}");
        assert!(m.lines.iter().any(|l| l.contains("GA104: 6 GPC x 4 TPC")));
    }

    // 桌面 RTX 3060 12 GB（10de:2487，#169 / #482）的只读采样。
    // 两条路径只共享实际都读取的地址。直接使用采样偏移，避免与解码器共用错误的地址或步长。
    fn ga104_2487_common_rd(off: u32) -> u32 {
        match off {
            0 => 0xb740_00a1,
            0x0082_0350 => 0x03, // OPT_GPC_DISABLE
            0x0082_05c4 => 0,    // OPT_GPC_DEFECTIVE
            0x0082_0c1c => 0x43, // STATUS_OPT_GPC
            0x0082_0c40 | 0x0082_0c44 => 0x31,
            0x0082_0c48 | 0x0082_0c4c => 0x30,
            _ => panic!("unexpected GA104 2487 register read at {off:#010x}"),
        }
    }

    fn ga104_2487_tpc_rd(off: u32) -> u32 {
        match off {
            0x0082_0c38 | 0x0082_0c3c => 0x3f, // 已禁用的 GPC0/1
            0x0082_0760 | 0x0082_0764 => 0x0f,
            0x0082_0768 | 0x0082_076c => 0x01,
            0x0082_0770 | 0x0082_0774 => 0,
            0x0082_0838..=0x0082_084c if off & 3 == 0 => 0, // CTRL
            0x0082_0788..=0x0082_079c if off & 3 == 0 => 0, // RECONF
            0x0082_0a40..=0x0082_0a54 if off & 3 == 0 => 0, // OVR
            // GPC0..5 的 DEFECTIVE 和 DISABLE_CP 地址不连续。
            0x0082_05c8 | 0x0082_0508 | 0x0082_050c | 0x0082_0514 | 0x0082_0564 | 0x0082_05ac => 0,
            0x0082_0230 | 0x0082_0504 | 0x0082_05f4 | 0x0082_05a0 | 0x0082_04c4 | 0x0082_04cc => 0,
            // 原始 A/B 两组各 8 个字。B[1]、B[2] 与 GPC、TPC 的 DEFECTIVE 重叠。
            0x0082_03a0 | 0x0082_03a8 | 0x0082_05c0 => 1,
            0x0082_03a4 | 0x0082_03ac | 0x0082_03b0 | 0x0082_03b8 => 0,
            0x0082_05cc | 0x0082_05d4 | 0x0082_05d8 | 0x0082_05dc => 0,
            0x0082_03b4 | 0x0082_05d0 => 0xbadf_5040,
            0x0082_03bc => 0x0600,
            _ => ga104_2487_common_rd(off),
        }
    }

    fn ga104_2487_topology_rd(off: u32) -> u32 {
        match off {
            0x0002_2430 => 6, // PTOP_SCAL_NUM_GPCS
            0x0002_2434 => 4, // PTOP_SCAL_TPC_GPC
            0x0040_9604 => 0x0603_0004,
            // PRI ringmaster 和 GPC_RS_MAP（最后 5 项不可读）。
            0x0012_004c | 0x0012_0058 | 0x0012_005c | 0x0012_0060 | 0x0012_0068 => 0,
            0x0012_0050 => 1,
            0x0012_006c => 6,
            0x0012_0070 => 0x0010_0001,
            0x0012_0074 => 3,
            0x0012_0078 => 4,
            0x0012_00a0 | 0x0012_00a4 => 0xffff_ff8f,
            0x0012_00c0..=0x0012_00d8 if off & 3 == 0 => 0,
            0x0012_00dc..=0x0012_00ec if off & 3 == 0 => 0xbadf_5040,
            // 仅四个活动 GR 单元的 UNITS、RED_SWITCH、MYINDEX。
            0x0050_2608 | 0x0050_a608 => 0x0044_0003,
            0x0051_2608 | 0x0051_a608 => 0x0044_0004,
            0x0050_2614 | 0x0050_a614 | 0x0051_2614 | 0x0051_a614 => 0x0a20,
            0x0050_2618 => 0,
            0x0050_a618 => 0x0101,
            0x0051_2618 => 0x0202,
            0x0051_a618 => 0x0303,
            _ => ga104_2487_common_rd(off),
        }
    }

    #[test]
    fn tpc_scan_ga104_2487_separates_whole_gpcs_from_opt_cuts() {
        let (family, in_scope) = family_verdict_by_devid(0x2487);
        assert!(in_scope && family.starts_with("ga10x"), "{family}");
        let scan = read_tpc_scan(&ga104_2487_tpc_rd);
        assert_eq!(scan.name, "GA104");
        assert_eq!(scan.die_id, 0xb74);
        assert_eq!(scan.widths, [4; 6]);
        assert_eq!((scan.full_tpcs, scan.full_sms), (24, 48));
        assert_eq!(scan.stat_gpc_raw, 0x43);
        assert_eq!(scan.opt_gpc_disable, 0x03);
        assert_eq!(scan.opt_gpc_defective, 0);
        assert_eq!(scan.status, [0x3f, 0x3f, 0x31, 0x31, 0x30, 0x30]);
        assert_eq!(scan.opt, [0x0f, 0x0f, 1, 1, 0, 0]);
        assert_eq!(scan.ctrl, [0; 6]);
        assert_eq!(scan.defective, [0; 6]);
        assert_eq!(scan.disable_cp, [0; 6]);
        assert_eq!(scan.reconf, [0; 6]);
        assert_eq!(scan.ovr, [0; 6]);

        let m = &scan.matrix;
        assert_eq!((m.active_tpcs, m.active_sms), (14, 28));
        assert_eq!(m.gpc_disabled_tpcs, 8);
        assert_eq!(m.disable_off_tpcs, 2);
        assert_eq!((m.fuse_off_tpcs, m.reconf_off_tpcs), (2, 0));
        assert_eq!(m.defect_tpcs, 0);
        assert_eq!(m.unknown_prot_tpcs, 0);
        assert_eq!(m.bad_gpcs, 0);
        for gpc in 0..6 {
            let label = format!("  GPC{gpc} ");
            let row = m.lines.iter().find(|l| l.starts_with(&label)).unwrap();
            let cells = match gpc {
                0 | 1 => "[OFF] [OFF] [OFF] [OFF]",
                2 | 3 => "[OFF] [ ON] [ ON] [ ON]",
                _ => "[ ON] [ ON] [ ON] [ ON]",
            };
            assert!(row.contains(cells), "{row}");
            assert_eq!(row.contains("GPC disabled"), gpc < 2, "{row}");
        }
    }

    #[test]
    fn tpc_matrix_ga106_3060_marks_defect_and_ignores_bit5() {
        // 3060 12GB: GPC0=0x28 (TPC3 off + bit5 sentinel), GPC1/2=0x20 sentinel;
        // GPC0.TPC3 is a true defect (DEF=CP=0x8).
        let ga106 = die_by_boot0(0xB760_00a1).unwrap();
        let m = build_tpc_matrix(
            ga106,
            &[0x28, 0x20, 0x20],
            &[0x08, 0, 0],
            &[0x08, 0, 0],
            0x0000_0078,
        );
        assert_eq!(m.active_tpcs, 14);
        assert_eq!(m.active_sms, 28);
        assert_eq!(m.defect_tpcs, 1);
        assert_eq!(m.disable_off_tpcs, 0);
        let gpc0 = m.lines.iter().find(|l| l.starts_with("  GPC0")).unwrap();
        assert_eq!(gpc0.matches("[DEF]").count(), 1, "{gpc0}");
        assert_eq!(gpc0.matches("[ ON]").count(), 4, "{gpc0}");
        assert!(m.lines.iter().any(|l| l.contains("GA106: 3 GPC x 5 TPC")));
        assert!(m.lines.iter().any(|l| l.contains("5-TPC/GPC die")));
    }

    #[test]
    fn tpc_matrix_ga102_ga103_and_ga107_cases() {
        // 3090: GPC6=0x04 one TPC cut; 7 GPC x 6 TPC = 84 SM full, 82 SM SKU.
        let ga102 = die_by_boot0(0xB720_00a1).unwrap();
        let m = build_tpc_matrix(ga102, &[0, 0, 0, 0, 0, 0, 4], &[0; 7], &[0; 7], 0);
        assert_eq!(m.active_tpcs, 41);
        assert_eq!(m.active_sms, 82);
        assert_eq!(m.disable_off_tpcs, 1);

        // GA103 RTX 3080 Ti Laptop (58 SM): GPC2.TPC2 defect (DEF=CP=4);
        // STATUS 0x20 sentinel bit5, 0x24 = TPC2 off + sentinel.
        let ga103 = die_by_boot0(0xB730_00a1).unwrap();
        let m = build_tpc_matrix(
            ga103,
            &[0x20, 0x20, 0x24, 0x20, 0x20, 0x20],
            &[0, 0, 4, 0, 0, 0],
            &[0, 0, 4, 0, 0, 0],
            0x0000_0040,
        );
        assert_eq!(m.active_tpcs, 29);
        assert_eq!(m.active_sms, 58);
        assert_eq!(m.defect_tpcs, 1);
        assert_eq!(m.disable_off_tpcs, 0);

        // GA107 3050 Laptop (16 SM): GPC0.TPC2 defect + GPC1.TPC0 trim.
        let ga107 = die_by_boot0(0xB770_00a1).unwrap();
        let m = build_tpc_matrix(
            ga107,
            &[0x24, 0x21],
            &[4, 0],
            &[4, 0],
            0x0000_007c,
        );
        assert_eq!(m.active_tpcs, 8);
        assert_eq!(m.active_sms, 16);
        assert_eq!(m.defect_tpcs, 1);
        assert_eq!(m.disable_off_tpcs, 1);
    }

    #[test]
    fn tpc_matrix_ad103_mixed_width_4080_and_4070tis() {
        // 4080: GPC0/GPC1 one TPC each; GPC3 has 4 TPC and reads 0x30 sentinel;
        // GPC0..6 domains only (absent GPC7.. read 0x3f, not included).
        let ad103 = die_by_boot0(0x1930_00a1).unwrap();
        let m = build_tpc_matrix(
            ad103,
            &[1, 1, 0, 0x30, 0, 0, 0],
            &[0; 7],
            &[0; 7],
            0x0000_0f80,
        );
        assert_eq!(m.active_tpcs, 38);
        assert_eq!(m.active_sms, 76);
        assert_eq!(m.disable_off_tpcs, 2);
        let gpc3 = m.lines.iter().find(|l| l.starts_with("  GPC3")).unwrap();
        assert_eq!(gpc3.matches("[ ON]").count(), 4, "{gpc3}");
        assert!(!gpc3.contains("TPC4"), "{gpc3}");
        assert!(m.lines.iter().any(|l| l.contains("AD103: 7 GPC (6/6/6/4/6/6/6 TPC/GPC)")));
        assert!(m.lines.iter().any(|l| l.contains("GPC3 has 4 TPC")));

        // 4070 Ti Super: GPC3 whole-GPC disabled (STAT_GPC bit3), GPC0/1/6
        // one TPC each -> 33 TPC / 66 SM.
        let m = build_tpc_matrix(
            ad103,
            &[1, 1, 0, 0x3f, 0, 0, 2],
            &[0; 7],
            &[0; 7],
            0x0000_0f88,
        );
        assert_eq!(m.active_tpcs, 33);
        assert_eq!(m.active_sms, 66);
        assert_eq!(m.disable_off_tpcs, 3);
        assert_eq!(m.gpc_disabled_tpcs, 4);
        let gpc3 = m.lines.iter().find(|l| l.starts_with("  GPC3")).unwrap();
        assert_eq!(gpc3.matches("[OFF]").count(), 4, "{gpc3}");
        assert!(gpc3.contains("GPC disabled"));
    }

    #[test]
    fn tpc_matrix_ad104_4070super_trim_and_defect() {
        // 4070 Super: GPC0.TPC0 SKU trim (RECONF), GPC4.TPC2 factory defect
        // (OPT/DEF/CP=4) -> 28 TPC / 56 SM.
        let ad104 = die_by_boot0(0x1940_00a1).unwrap();
        let m = build_tpc_matrix(
            ad104,
            &[1, 0, 0, 0, 4],
            &[0, 0, 0, 0, 4],
            &[0, 0, 0, 0, 4],
            0x0000_0fe0,
        );
        assert_eq!(m.active_tpcs, 28);
        assert_eq!(m.active_sms, 56);
        assert_eq!(m.disable_off_tpcs, 1);
        assert_eq!(m.defect_tpcs, 1);
        let gpc4 = m.lines.iter().find(|l| l.starts_with("  GPC4")).unwrap();
        assert_eq!(gpc4.matches("[DEF]").count(), 1, "{gpc4}");
        assert!(m.lines.iter().any(|l| l.contains("AD104: 5 GPC x 6 TPC")));
    }

    #[test]
    fn tpc_matrix_ad102_4090_and_high_gpc_located() {
        // 4090: GPC0 whole-GPC cut (STAT_GPC bit0), GPC1/2 one TPC each ->
        // 64 TPC / 128 SM. The 12-slot Ada DEF/CP tables cover GPC0..11 now.
        let ad102 = die_by_boot0(0x1920_00a1).unwrap();
        let mut st = [0u32; 12];
        st[0] = 0x3f;
        st[1] = 1;
        st[2] = 1;
        let m = build_tpc_matrix(ad102, &st, &[0; 12], &[0; 12], 1);
        assert_eq!(m.active_tpcs, 64);
        assert_eq!(m.active_sms, 128);
        assert_eq!(m.disable_off_tpcs, 2);
        assert_eq!(m.gpc_disabled_tpcs, 6);
        assert_eq!(m.unknown_prot_tpcs, 0);
        assert!(m.lines.iter().any(|l| l.contains("AD102: 12 GPC x 6 TPC")));

        // A cut in GPC11 is now classifiable: zero DEF/CP makes it a known
        // OFF candidate, not a protection-unmapped slot.
        let mut st = [0u32; 12];
        st[0] = 0x3f;
        st[1] = 1;
        st[2] = 1;
        st[11] = 1;
        let m = build_tpc_matrix(ad102, &st, &[0; 12], &[0; 12], 1);
        assert_eq!(m.active_tpcs, 63);
        assert_eq!(m.active_sms, 126);
        assert_eq!(m.disable_off_tpcs, 3);
        assert_eq!(m.unknown_prot_tpcs, 0);
        let gpc11 = m.lines.iter().find(|l| l.starts_with("  GPC11")).unwrap();
        assert!(gpc11.contains("[OFF]"), "{gpc11}");
        assert!(!gpc11.contains("n/a"), "{gpc11}");
        assert!(!m.lines.iter().any(|l| l.contains("DEF/CP-unmapped GPCs")));

        // The relocated GPC11 DEF/CP slot protects the same bit.
        let mut def = [0u32; 12];
        def[11] = 1;
        let m = build_tpc_matrix(ad102, &st, &def, &[0; 12], 1);
        assert_eq!(m.defect_tpcs, 1);
        assert_eq!(m.disable_off_tpcs, 2);
        let gpc11 = m.lines.iter().find(|l| l.starts_with("  GPC11")).unwrap();
        assert!(gpc11.contains("[DEF]"), "{gpc11}");
    }

    #[test]
    fn tpc_scan_ga104_2487_requires_readable_gpc_mask() {
        // #482 的 GA104 状态行，其余辅助寄存器模拟为零。只替换整 GPC 掩码。
        let scan = |mask| {
            read_tpc_scan(&|off| match off {
                0 => 0xb740_00a1,
                0x0082_0c1c => mask,
                0x0082_0350 => 3,
                0x0082_0c38 | 0x0082_0c3c => 0x3f,
                0x0082_0c40 | 0x0082_0c44 => 0x31,
                0x0082_0c48 | 0x0082_0c4c => 0x30,
                0x0082_0760 | 0x0082_0764 => 0x0f,
                0x0082_0768 | 0x0082_076c => 1,
                0x0082_0770 | 0x0082_0774 => 0,
                o if AMPADA_TPC_DEFECTIVE[..6].contains(&o)
                    || AMPADA_TPC_DISABLE_CP[..6].contains(&o) => 0,
                0x0082_0838..=0x0082_084c | 0x0082_0788..=0x0082_079c
                | 0x0082_0a40..=0x0082_0a54 | 0x0082_03a0..=0x0082_03bc
                | 0x0082_05c0..=0x0082_05dc if off & 3 == 0 => 0,
                _ => panic!("unexpected GA104 register read at {off:#010x}"),
            })
        };
        let stock = scan(0x43);
        assert!(!stock.matrix.stat_gpc_bad);
        assert_eq!(stock.matrix.active_tpcs, 14);
        assert_eq!(stock.matrix.gpc_disabled_tpcs, 8);
        assert_eq!(stock.matrix.disable_off_tpcs, 2);

        for mask in [0xbadf_5040, u32::MAX] {
            let failed = scan(mask);
            assert_eq!(failed.stat_gpc_raw, mask);
            assert!(failed.matrix.stat_gpc_bad);
            assert_eq!(failed.status, stock.status);
            assert_eq!(failed.matrix.disable_off_tpcs, 0);
            assert!(failed.matrix.lines.is_empty());
            print_tpc_scan(&failed, true);
            print_ampada_tpc_summary(&failed, Some(28));
        }
    }

    #[test]
    fn tpc_scan_reads_ad102_high_gpc_maps() {
        let rd = |off: u32| match off {
            0x0000_0000 => 0x1920_00a1,
            0x0082_0c1c => 0,          // no whole-GPC disable
            0x0082_0788 => 1,          // GPC0 RECONFIG (low contiguous)
            0x0082_07a0 => 0x0001_0301, // old wrong GPC6 slot - must not be read
            0x0082_0b94 => 0,          // GPC6 RECONFIG relocated
            0x0082_0c58 => 1,          // GPC8 STATUS
            0x0082_121c => 1,          // GPC8 RECONFIG relocated
            0x0082_0c60 => 0x3f,       // GPC10 STATUS
            0x0082_0ba0 => 0x3f,       // GPC10 DISABLE relocated
            0x0082_10ac => 0x3f,       // GPC10 DEFECTIVE relocated
            0x0082_126c => 0x0c,       // GPC10 DISABLE_CP relocated
            0x0082_0ba4 => 0x01,       // GPC11 DISABLE relocated
            0x0082_10b0 => 0x02,       // GPC11 DEFECTIVE relocated
            0x0082_1270 => 0x02,       // GPC11 DISABLE_CP relocated
            _ => 0,
        };
        let scan = read_tpc_scan(&rd);
        assert!(matches!(scan.known.map(|d| d.family), Some(DieFamily::Ada)));
        assert_eq!(scan.reconf[0], 1);
        assert_eq!(scan.reconf[6], 0, "GPC6 must read 0x820B94, not 0x8207A0");
        assert_eq!(scan.reconf[8], 1);
        assert_eq!(scan.opt[10], 0x3f);
        assert_eq!(scan.defective[10], 0x3f);
        assert_eq!(scan.disable_cp[10], 0x0c);
        assert_eq!(scan.opt[11], 0x01);
        assert_eq!(scan.defective[11], 0x02);
        assert_eq!(scan.disable_cp[11], 0x02);
        assert_eq!(scan.matrix.reconf_off_tpcs, 1);
        assert_eq!(scan.matrix.defect_tpcs, 6); // GPC10 all six bits DEF
    }

    #[test]
    fn tpc_scan_reads_ad107_4060l_from_registers() {
        // End-to-end scan read path with the 4060L stock register values:
        // PMC_BOOT_0=0x197000a1, statuses 0x30 x3, STAT_GPC=0xff8.
        let rd = |off: u32| match off {
            0x0000_0000 => 0x1970_00a1,
            0x0082_0C38..=0x0082_0C40 => 0x30,
            0x0082_0C1C => 0x0000_0ff8,
            0x0082_05C8..=0x0082_05D0 => 0,
            0x0082_0230..=0x0082_0238 => 0,
            _ => 0,
        };
        let scan = read_tpc_scan(&rd);
        assert_eq!(scan.name, "AD107");
        assert_eq!(scan.matrix.active_tpcs, 12);
        assert_eq!(scan.matrix.active_sms, 24);
        assert_eq!(scan.matrix.disable_off_tpcs, 0);
        assert_eq!(scan.matrix.defect_tpcs, 0);
    }

    #[test]
    fn tpc_matrix_splits_fuse_off_from_reconf_cut() {
        // AD103 4080 stock image: GPC0.TPC0 fused OPT_DISABLE (yellow),
        // GPC1.TPC0 RECONF cut with OVR=0 (orange), GPC3 4-TPC sentinel.
        let widths = [6u8, 6, 6, 4, 6, 6, 6];
        let status = [1u32, 1, 0, 0x30, 0, 0, 0];
        let opt = [1u32, 0, 0, 0, 0, 0, 0];
        let ctrl = [0u32; 7];
        let reconf = [0u32, 1, 0, 0, 0, 0, 0];
        let ovr = [0u32; 7];
        let m = build_tpc_matrix_with_planes(
            "AD103",
            &widths,
            &status,
            &[0; 7],
            &[0; 7],
            0x0f80,
            &opt,
            &ctrl,
            &reconf,
            &ovr,
        );
        assert_eq!(m.active_tpcs, 38);
        assert_eq!(m.disable_off_tpcs, 2);
        assert_eq!(m.fuse_off_tpcs, 1);
        assert_eq!(m.reconf_off_tpcs, 1);
        let gpc0 = m.lines.iter().find(|l| l.starts_with("  GPC0")).unwrap();
        assert_eq!(gpc0.matches("[OFF]").count(), 1, "{gpc0}");
        assert_eq!(gpc0.matches("[REC]").count(), 0, "{gpc0}");
        let gpc1 = m.lines.iter().find(|l| l.starts_with("  GPC1")).unwrap();
        assert_eq!(gpc1.matches("[REC]").count(), 1, "{gpc1}");
        assert_eq!(gpc1.matches("[OFF]").count(), 0, "{gpc1}");
        assert!(m.lines.iter().any(|l| l.contains(
            "cuts: 1 fuse/OFF (yellow), 1 RECONF (orange), 0 protected defect DEF"
        )));
        assert!(m.lines.iter().any(|l| l.contains("[REC]=RECONF cut (orange)")));
    }

    #[test]
    fn tpc_def_cell_orange_brackets_only_when_reconf_also_active() {
        assert_eq!(tpc_def_cell_colored(false, false), "[DEF]");
        assert_eq!(tpc_def_cell_colored(true, false), "[DEF]");
        assert_eq!(
            tpc_def_cell_colored(false, true),
            "[\x1b[91mDEF\x1b[0m]"
        );
        assert_eq!(
            tpc_def_cell_colored(true, true),
            "\x1b[38;5;208m[\x1b[0m\x1b[91mDEF\x1b[0m\x1b[38;5;208m]\x1b[0m"
        );
        // DEF + active RECONF stays a protected-defect count (not a RECONF
        // unlock candidate); with OVR masking RECONF the cell is still DEF.
        let m = build_tpc_matrix_with_planes(
            "AD-test",
            &[6],
            &[1],
            &[1],
            &[1],
            0x300,
            &[0],
            &[0],
            &[1],
            &[0],
        );
        assert_eq!(m.active_tpcs, 5);
        assert_eq!(m.defect_tpcs, 1);
        assert_eq!(m.reconf_off_tpcs, 0);
        assert_eq!(m.fuse_off_tpcs, 0);
        let row = m.lines.iter().find(|l| l.starts_with("  GPC0")).unwrap();
        assert_eq!(row.matches("[DEF]").count(), 1, "{row}");
        let m_ovr = build_tpc_matrix_with_planes(
            "AD-test",
            &[6],
            &[1],
            &[1],
            &[1],
            0x300,
            &[0],
            &[0],
            &[1],
            &[1],
        );
        assert_eq!(m_ovr.defect_tpcs, 1);
        assert_eq!(m_ovr.reconf_off_tpcs, 0);
    }

    #[test]
    fn tpc_matrix_ga104_reconf_requires_readable_planes() {
        // #482 的 GA104 STATUS 和整 GPC 掩码。把两处单独的 OPT 裁剪换成模拟的
        // RECONF 位，验证 GPC3 的缺失读数不会影响 GPC2 的判定。
        let die = die_by_boot0(0xb740_00a1).unwrap();
        let status = [0x3f, 0x3f, 0x31, 0x31, 0x30, 0x30];
        let zero = [0; 6];
        let reconf = [0, 0, 1, 1, 0, 0];
        let planes = [zero, zero, reconf, zero];
        let cases = [(0xbadf_5040, 6, 1), (u32::MAX, 6, 1), (0, 3, 1), (0, 0, 0)];
        for (i, name) in ["OPT", "CTRL", "RECONF", "OVR"].iter().enumerate() {
            let mut words = planes[i];
            for (value, len, expected) in cases {
                words[3] = value;
                let mut inputs = planes.each_ref().map(|p| p.as_slice());
                inputs[i] = &words[..len];
                let [opt, ctrl, rec, ovr] = inputs;
                let m = build_tpc_matrix_with_planes(
                    die.name, die.widths, &status, &zero, &zero, 0x43, opt, ctrl, rec, ovr,
                );
                assert_eq!((m.active_tpcs, m.gpc_disabled_tpcs), (14, 8));
                assert_eq!(m.disable_off_tpcs, 2);
                assert_eq!(m.reconf_off_tpcs, expected, "{name}={:?}", inputs[i]);
                assert_eq!(m.fuse_off_tpcs, 2 - expected);
                let gpc3 = m.lines.iter().find(|l| l.starts_with("  GPC3")).unwrap();
                assert!(gpc3.contains("[OFF]"), "{gpc3}");
            }
        }
    }

    #[test]
    fn tpc_matrix_reconf_respects_ovr_fuse_precedence_and_tail_noise() {
        let widths = [6u8, 6];
        let status = [1u32, 0];
        let opt = [0u32; 2];
        let ctrl = [0u32; 2];
        let def = [0u32; 2];
        let cp = [0u32; 2];
        // OVR=1 masks RECONF in STATUS = OPT | (RECONF & ~OVR) | CTRL, so the
        // OFF cell must not be attributed to RECONF.
        let reconf = [1u32, 0];
        let ovr = [1u32, 0];
        let m = build_tpc_matrix_with_planes(
            "AD-test", &widths, &status, &def, &cp, 0x300, &opt, &ctrl, &reconf, &ovr,
        );
        assert_eq!((m.fuse_off_tpcs, m.reconf_off_tpcs), (1, 0));
        let gpc0 = m.lines.iter().find(|l| l.starts_with("  GPC0")).unwrap();
        assert_eq!(gpc0.matches("[OFF]").count(), 1, "{gpc0}");
        assert_eq!(gpc0.matches("[REC]").count(), 0, "{gpc0}");

        // OPT_DISABLE shares the bit with RECONF: fuse-plane disable wins the
        // yellow label (OR formula has both terms).
        let reconf2 = [1u32, 0];
        let ovr2 = [0u32; 2];
        let opt2 = [1u32, 0];
        let m2 = build_tpc_matrix_with_planes(
            "AD-test", &widths, &status, &def, &cp, 0x300, &opt2, &ctrl, &reconf2, &ovr2,
        );
        assert_eq!((m2.fuse_off_tpcs, m2.reconf_off_tpcs), (1, 0));

        // An out-of-width RECONF word (e.g. legacy AD103 GPC6 tail read
        // 0x00010301) has bits outside the 6-bit TPC mask and is rejected.
        let reconf3 = [0x0001_0301u32, 0];
        let ovr3 = [0u32; 2];
        let status3 = [1u32, 0];
        let m3 = build_tpc_matrix_with_planes(
            "AD-test",
            &widths,
            &status3,
            &def,
            &cp,
            0x300,
            &opt,
            &ctrl,
            &reconf3,
            &ovr3,
        );
        assert_eq!((m3.fuse_off_tpcs, m3.reconf_off_tpcs), (1, 0));
        // The same TPC with a clean RECONF bit is orange.
        let reconf4 = [1u32, 0];
        let m4 = build_tpc_matrix_with_planes(
            "AD-test",
            &widths,
            &status3,
            &def,
            &cp,
            0x300,
            &opt,
            &ctrl,
            &reconf4,
            &ovr3,
        );
        assert_eq!((m4.fuse_off_tpcs, m4.reconf_off_tpcs), (0, 1));
    }

    #[test]
    fn tpc_scan_reads_ad103_reconf_and_ovr_planes() {
        // End-to-end AD103 scan: GPC0 OPT_DISABLE=1 (yellow), GPC1 RECONF=1
        // (orange), GPC3 sentinel 0x30, GPC6 mapped RECONF out-of-width
        // sentinel 0x00010301 ignored (old 0x8207a0 slot must not be read).
        let rd = |off: u32| match off {
            0x0000_0000 => 0x1930_00a1,
            0x0082_0c38 => 1,
            0x0082_0c3c => 1,
            0x0082_0c44 => 0x30,
            0x0082_0c1c => 0x0000_0f80,
            0x0082_0760 => 1,
            0x0082_078c => 1,
            0x0082_07a0 => 0xdead_beef,
            0x0082_0b94 => 0x0001_0301,
            _ => 0,
        };
        let scan = read_tpc_scan(&rd);
        assert_eq!(scan.name, "AD103");
        assert_eq!(scan.matrix.active_tpcs, 38);
        assert_eq!(scan.matrix.disable_off_tpcs, 2);
        assert_eq!(scan.matrix.fuse_off_tpcs, 1);
        assert_eq!(scan.matrix.reconf_off_tpcs, 1);
        assert_eq!(scan.reconf.len(), 7);
        assert_eq!(scan.ovr.len(), 7);
        assert_eq!(scan.reconf[1], 1);
        assert_eq!(scan.reconf[6], 0x0001_0301);
        assert_eq!(scan.ovr[0], 0);
        let gpc0 = scan
            .matrix
            .lines
            .iter()
            .find(|l| l.starts_with("  GPC0"))
            .unwrap();
        assert_eq!(gpc0.matches("[OFF]").count(), 1, "{gpc0}");
        let gpc1 = scan
            .matrix
            .lines
            .iter()
            .find(|l| l.starts_with("  GPC1"))
            .unwrap();
        assert_eq!(gpc1.matches("[REC]").count(), 1, "{gpc1}");
    }

    #[test]
    fn turing_die_layouts_cover_all_five_silicon_dies() {
        let cases = [
            (0x162u32, "TU102", 6usize, 6u32, 36usize, 72u32),
            (0x164, "TU104", 6, 4, 24, 48),
            (0x166, "TU106", 3, 6, 18, 36),
            (0x168, "TU116", 3, 4, 12, 24),
            (0x167, "TU117", 2, 4, 8, 16),
        ];
        for (id, name, gpcs, tpc, full_tpc, full_sm) in cases {
            let d = turing_die((id << 20) | 0x00a1).expect(name);
            assert_eq!(d.name, name);
            assert_eq!(d.die_id, id);
            assert_eq!(d.gpcs(), gpcs);
            assert!(d.widths.iter().all(|&w| w == tpc as u8));
            assert_eq!(d.full_tpcs(), full_tpc);
            assert_eq!(d.full_sms(), full_sm);
        }
        // 0x160 is not one of the five production Turing dies.
        assert!(turing_die(0x1600_00a1).is_none());
    }

    #[test]
    fn tpc_matrix_marks_tu106_18sm_reverse_shadow() {
        let die = turing_die(0x1660_00a1).unwrap();
        let m = build_tpc_matrix(die, &[7, 7, 7], &[], &[], 0x38);
        assert_eq!(m.active_tpcs, 9);
        assert_eq!(m.active_sms, 18);
        assert_eq!(m.bad_gpcs, 0);
        let rows: Vec<&str> = m
            .lines
            .iter()
            .map(String::as_str)
            .filter(|l| l.starts_with("  GPC"))
            .collect();
        assert_eq!(rows.len(), 3);
        for row in &rows {
            assert_eq!(row.matches("[OFF]").count(), 3, "{row}");
            assert_eq!(row.matches("[ ON]").count(), 3, "{row}");
            assert!(row.contains("3 TPC / 6 SM"), "{row}");
        }
        assert!(m.lines.iter().any(|l| l.contains("TU106: 3 GPC x 6 TPC")));
        assert!(m.lines.iter().any(|l| l.contains("9/18 TPC active = 18/36 SM")));
        assert!(m
            .lines
            .iter()
            .any(|l| l.contains("cuts: 9 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF")));
    }

    #[test]
    fn tpc_matrix_marks_tu106_34sm_reverse_shadow() {
        let die = turing_die(0x1660_00a1).unwrap();
        let m = build_tpc_matrix(die, &[1, 0, 0], &[], &[], 0x38);
        assert_eq!(m.active_tpcs, 17);
        assert_eq!(m.active_sms, 34);
        let rows: Vec<&str> = m
            .lines
            .iter()
            .map(String::as_str)
            .filter(|l| l.starts_with("  GPC"))
            .collect();
        assert_eq!(rows[0].matches("[OFF]").count(), 1);
        assert_eq!(rows[0].matches("[ ON]").count(), 5);
        assert_eq!(rows[1].matches("[OFF]").count(), 0);
        assert_eq!(rows[2].matches("[OFF]").count(), 0);
    }

    #[test]
    fn tpc_matrix_handles_four_tpc_dies_and_high_mask_bits() {
        // TU104 KO: 5 live GPCs each lose TPC0; GPC3 is disabled at GPC level.
        let tu104 = turing_die(0x1640_00a1).unwrap();
        let m = build_tpc_matrix(
            tu104,
            &[0x31, 0x31, 0x31, 0x3f, 0x31, 0x31],
            &[],
            &[],
            0x08,
        );
        assert_eq!(m.active_tpcs, 15);
        assert_eq!(m.active_sms, 30);
        assert!(m.lines[0].contains("TPC3"));
        assert!(!m.lines[0].contains("TPC4"));
        assert!(m.lines.iter().any(|l| l.contains("4-TPC/GPC die")));
        let gpc3 = m
            .lines
            .iter()
            .find(|l| l.starts_with("  GPC3"))
            .expect("GPC3 row");
        assert_eq!(gpc3.matches("[OFF]").count(), 4, "{gpc3}");
        assert!(gpc3.contains("GPC disabled"));

        // TU116 GFX 1660 Super: 0x31/0x30/0x30 -> 11 active TPC = 22 SM.
        let tu116 = turing_die(0x1680_00a1).unwrap();
        let m = build_tpc_matrix(tu116, &[0x31, 0x30, 0x30], &[], &[], 0x38);
        assert_eq!(m.active_tpcs, 11);
        assert_eq!(m.active_sms, 22);

        // TU117 GTX 1630: GPC1 disabled, GPC0 has all 4 TPC active.
        let tu117 = turing_die(0x1670_00a1).unwrap();
        let m = build_tpc_matrix(tu117, &[0x30, 0x3f], &[], &[], 0x3e);
        assert_eq!(m.active_tpcs, 4);
        assert_eq!(m.active_sms, 8);

        // TU102 2080 Ti-shaped: GPC5 loses two TPCs -> 34 TPC / 68 SM.
        let tu102 = turing_die(0x1620_00a1).unwrap();
        let m = build_tpc_matrix(tu102, &[0, 0, 0, 0, 0, 3], &[], &[], 0);
        assert_eq!(m.active_tpcs, 34);
        assert_eq!(m.active_sms, 68);
    }

    #[test]
    fn tpc_matrix_marks_unreadable_gpc_status() {
        let die = turing_die(0x1660_00a1).unwrap();
        let m = build_tpc_matrix(die, &[0, 0xbadf_5040, 0], &[], &[], 0x38);
        assert_eq!(m.active_tpcs, 12);
        assert_eq!(m.active_sms, 24);
        assert_eq!(m.bad_gpcs, 1);
        let row = m
            .lines
            .iter()
            .find(|l| l.starts_with("  GPC1"))
            .expect("GPC1 row");
        assert_eq!(row.matches("[?? ]").count(), 6, "{row}");
        assert!(row.contains("unreadable"));
    }

    #[test]
    fn tpc_matrix_separates_active_disable_from_defect_cut() {
        let die = turing_die(0x1660_00a1).unwrap();
        // Status says 9 TPC off; GPC0.TPC0 is a protected defect and
        // GPC2.TPC2 is a CP-shadow-protected defect; the other 7 are active
        // disable (our reverse probe) -> 7 yellow OFF, 2 red DEF.
        let m = build_tpc_matrix(
            die,
            &[7, 7, 7],
            &[0x01, 0x00, 0x00],
            &[0x00, 0x00, 0x04],
            0x38,
        );
        assert_eq!(m.active_tpcs, 9);
        assert_eq!(m.active_sms, 18);
        let rows: Vec<&str> = m
            .lines
            .iter()
            .map(String::as_str)
            .filter(|l| l.starts_with("  GPC"))
            .collect();
        assert_eq!(rows[0].matches("[DEF]").count(), 1, "{}", rows[0]);
        assert_eq!(rows[0].matches("[OFF]").count(), 2, "{}", rows[0]);
        assert_eq!(rows[0].matches("[ ON]").count(), 3, "{}", rows[0]);
        assert_eq!(rows[1].matches("[DEF]").count(), 0, "{}", rows[1]);
        assert_eq!(rows[1].matches("[OFF]").count(), 3, "{}", rows[1]);
        assert_eq!(rows[2].matches("[DEF]").count(), 1, "{}", rows[2]);
        assert_eq!(rows[2].matches("[OFF]").count(), 2, "{}", rows[2]);
        assert!(m
            .lines
            .iter()
            .any(|l| l.contains("cuts: 7 fuse/OFF (yellow), 0 RECONF (orange), 2 protected defect DEF")));
    }

    #[test]
    fn ada_dump_renders_with_4090_capture() {
        // #237 round 4: walks every ada-gated section with the reporter's
        // 4090 values - the new L2_FBP face must pack the LTS nibbles to the
        // predicted per-FBP words, the DEF scan / app08 source tables render
        // multi-column, and the stale-GA100 annotations print.
        let lts = [
            0x0444u32, 0x2044, 0x0844, 0x1044, 0x1044, 0x0844, 0x2044, 0x0444, 0x0444, 0x2044,
            0x0844, 0x1044,
        ];
        let rd = |off: u32| match off {
            o if (0x0014_0000..0x0016_0000).contains(&o) && (o - 0x0014_0000) % 0x2000 == 0x2C => {
                lts[((o - 0x0014_0000) / 0x2000) as usize]
            }
            0x0017_E02C => 0x0444,
            0x0017_E000 | 0x0017_E27C => 0x000C,
            0x0012_006C => 0x000C,
            0x0082_1200 => 0x81,
            0x0082_1204 => 0x42,
            0x0082_1208 => 0x24,
            0x0082_120C => 0x18,
            0x0082_1210 => 0x81,
            0x0082_1214 => 0x42,
            0x0082_2900 => 0x81,
            0x0082_2904 => 0x42,
            0x0082_2908 => 0x24,
            0x0082_290C => 0x18,
            0x0082_2910 => 0x81,
            0x0082_2914 => 0x42,
            0x0082_2080..=0x0082_2094 => 0,
            0x0082_3B24 | 0x0082_3B28 => 0xFFFF_FBFF,
            0x0082_03F4 => 0,
            0x0082_04E4 => 1,
            _ => 0,
        };
        dump_debug(&rd, "ada");
    }

    #[test]
    fn ptop_topology_summary_prefers_die_table_and_falls_back_to_ptop() {
        assert_eq!(
            ptop_topology_summary(0x1930_00a1, "ada", 7, 6).as_deref(),
            Some("AD103: 7 GPC (6/6/6/4/6/6/6 TPC/GPC) x 2 SM = 40 TPC / 80 SM full die (die table)")
        );
        assert_eq!(
            ptop_topology_summary(0xb720_00a1, "ampere", 7, 6).as_deref(),
            Some("GA102: 7 GPC x 6 TPC x 2 SM = 42 TPC / 84 SM full die (die table)")
        );
        assert_eq!(
            ptop_topology_summary(0x1b30_00a1, "blackwell-gb2", 7, 6).as_deref(),
            Some("GB203: 7 GPC x 6 TPC x 2 SM = 42 TPC / 84 SM full die (die table)")
        );
        assert_eq!(
            ptop_topology_summary(0x1f00_00a1, "unknown", 4, 5).as_deref(),
            Some("PTOP GPC=4 TPC/GPC=5 (no die-table entry; per-GPC widths unknown)")
        );
        // Known dies resolve from the table even if PTOP is unreadable; an
        // unknown die still needs readable nonzero PTOP fields.
        assert_eq!(
            ptop_topology_summary(0x1b30_00a1, "blackwell-gb2", 0xbadf_1100, 6).as_deref(),
            Some("GB203: 7 GPC x 6 TPC x 2 SM = 42 TPC / 84 SM full die (die table)")
        );
        assert_eq!(ptop_topology_summary(0x1f00_00a1, "unknown", 0xbadf_1100, 6), None);
        assert_eq!(ptop_topology_summary(0x1f00_00a1, "unknown", 0, 0), None);
    }

    #[test]
    fn blackwell_gb_dies_are_in_die_table() {
        let cases = [
            (0x1B2, "GB202", 12usize, 96usize, 192u32),
            (0x1B3, "GB203", 7, 42, 84),
            (0x1B5, "GB205", 5, 25, 50),
            (0x1B6, "GB206", 3, 18, 36),
            (0x1B7, "GB207", 2, 10, 20),
        ];
        for (die_id, name, gpcs, full_tpcs, full_sms) in cases {
            let d = die_by_boot0((die_id << 20) | 0x00A1).unwrap();
            assert_eq!(d.name, name);
            assert_eq!(d.family, DieFamily::Blackwell);
            assert_eq!(d.gpcs(), gpcs);
            assert_eq!(d.full_tpcs(), full_tpcs);
            assert_eq!(d.full_sms(), full_sms);
            assert_eq!(
                ptop_topology_summary((die_id << 20) | 0x00A1, "blackwell-gb2", gpcs as u32, 6),
                Some(format!(
                    "{name}: {} GPC x {} TPC x 2 SM = {} TPC / {} SM full die (die table)",
                    gpcs,
                    full_tpcs / gpcs,
                    full_tpcs,
                    full_sms
                ))
            );
        }
        // RM debug-dump form 0x21120000 normalizes to GB202 (nv_arch.h 0x1B2).
        let rm = die_by_boot0(0x2112_0000).unwrap();
        assert_eq!(rm.name, "GB202");
        assert_eq!(rm.full_sms(), 192);
        assert_eq!(
            ptop_topology_summary(0x2112_0000, "blackwell-gb2", 12, 8).as_deref(),
            Some("GB202: 12 GPC x 8 TPC x 2 SM = 96 TPC / 192 SM full die (die table)")
        );
    }

    fn tu11x_fake_regs(overrides: &'static [(u32, u32)]) -> impl Fn(u32) -> u32 {
        let base = move |off: u32| match off {
            TU11X_EN_SW_OVERRIDE => 1,
            TU11X_OPT_PRIV_SEC_EN => 1,
            TU11X_OPT_GSP_DEBUG_DIS => 1,
            TU11X_XVE_LINK_CAP => 0x0045_3d03,
            TU11X_XVE_LINK_CAP2 => 0x0000_000e,
            TU11X_XP3G_OVR0 => 1,
            TU11X_XVE_PRIV_MISC1 => 0x2034_0500,
            _ => 0,
        };
        move |off: u32| {
            overrides
                .iter()
                .find(|(o, _)| *o == off)
                .map(|(_, v)| *v)
                .unwrap_or_else(|| base(off))
        }
    }

    #[test]
    fn tu11x_fuse_state_accepts_shadow_and_gen3_policy_shape() {
        let rd = tu11x_fake_regs(&[]);
        let st = tu11x_fuse_state(&rd);
        assert!(st.shadows_ok(), "{st:?}");
        assert!(st.policy_ok(), "{st:?}");
        assert!(st.capability_ok(), "{st:?}");
        assert!(st.unlocked(), "{st:?}");
    }

    #[test]
    fn tu11x_fuse_state_rejects_stock_policy_despite_factory_ss() {
        // #286 stock TU117: shadows/EN_SW look like the unlocked shape, FEAT
        // SS0/SS1 hold factory values (0x64245144/0x5) and XP3G_OVR0=0.
        let rd = tu11x_fake_regs(&[
            (TU11X_XP3G_OVR0, 0),
            (TU11X_XVE_PRIV_MISC1, 0x2034_0500),
        ]);
        let st = tu11x_fuse_state(&rd);
        assert!(st.shadows_ok(), "the stock shape must still satisfy the shadow fields: {st:?}");
        assert!(!st.policy_ok(), "stock XP3G_OVR0=0 must fail the policy witness: {st:?}");
        assert!(!st.unlocked(), "FEAT SS is not the TU11x carrier: {st:?}");
    }

    #[test]
    fn tu11x_fuse_state_rejects_nonzero_or_poisoned_speed_rows() {
        for (row, bad) in [
            (TU11X_OPT_SM_SPEED_SELECT_START, 2u32),
            (TU11X_OPT_SM_SPEED_SELECT_START + 4 * 3, 0x0000_0002),
            (
                TU11X_OPT_SM_SPEED_SELECT_START + 4 * (TU11X_OPT_SM_SPEED_SELECT_COUNT - 1),
                0xbadf_5040,
            ),
        ] {
            let overrides: &'static [(u32, u32)] = Box::leak(
                vec![(row, bad)].into_boxed_slice(),
            );
            let rd = tu11x_fake_regs(overrides);
            assert!(!tu11x_fuse_state(&rd).shadows_ok(), "row {row:#x} = {bad:#x}");
        }
    }

    #[test]
    fn tu11x_fuse_state_rejects_unreadable_policy_and_missing_capability() {
        let rd_ovr0 = tu11x_fake_regs(&[
            (TU11X_XP3G_OVR0, 0xbadf_5040),
            (TU11X_XVE_PRIV_MISC1, 0x2034_0500),
        ]);
        assert!(!tu11x_fuse_state(&rd_ovr0).policy_ok());
        let rd_misc = tu11x_fake_regs(&[
            (TU11X_XP3G_OVR0, 0xbadf_5040),
            (TU11X_XVE_PRIV_MISC1, 0x20b4_8d00),
        ]);
        assert!(tu11x_fuse_state(&rd_misc).policy_ok());
        let rd_cap = tu11x_fake_regs(&[(TU11X_XVE_LINK_CAP, 0x0045_3d01)]);
        assert!(!tu11x_fuse_state(&rd_cap).capability_ok());
        assert!(!tu11x_fuse_state(&rd_cap).unlocked());
    }

    #[test]
    fn tu11x_die_gate_matches_tu116_tu117_only() {
        assert!(is_tu11x_die(0x1670_00a1));
        assert!(is_tu11x_die(0x1680_00a1));
        assert!(!is_tu11x_die(0x1660_00a1));
        assert!(!is_tu11x_die(0x1620_00a1));
    }

    #[test]
    fn turing_dump_renders_without_panicking() {
        // Walks every turing-gated section: the FEAT cluster, the GA100
        // dictionary, the -0x7FF000 shifted bank and the mirror probe. The
        // 2026-11-11 Z170 freeze lived exactly here - shifting the two
        // PRI-ring rows (0x1200xx, not option-bank rows) underflowed u32 and
        // a release build volatile-loaded ~4 GiB past the BAR0 mapping.
        // Debug builds panic on that overflow; this test is the net.
        let rd = |off: u32| match off {
            0x0040_9650 => 0xFFFF_FFFF,
            0x0040_9664 => 0x8888_8888,
            0x0040_966C => 8,
            _ => 0,
        };
        dump_debug(&rd, "turing");
    }

    #[test]
    fn default_feat_scan_covers_ampada_tail_and_turing_rows() {
        for off in [0x0082_3830, 0x0082_3834, 0x0082_3838, 0x0082_3B04, 0x0082_3B18] {
            assert!(
                AMPADA_FEAT_TAIL.iter().any(|&(_, o)| o == off),
                "default display misses Ampere/Ada FEAT address {off:#010x}"
            );
        }
        for off in [0x0040_9658, 0x0040_965C, 0x0040_9670, 0x0040_9684, 0x0040_9688] {
            assert!(
                FEAT_TURING.iter().any(|&(_, o)| o == off),
                "default display misses Turing FEAT address {off:#010x}"
            );
        }
    }

    #[test]
    fn trim_decode_matches_ad103_capture() {
        // #237 comment values (AD103 passive capture 0x8213a0..b8): every
        // word unpacks to a small signed trim, not arbitrary large ints.
        assert_eq!(trim_decode(0x0040), (0, 1));
        assert_eq!(trim_decode(0x003f), (-1, 0));
        assert_eq!(trim_decode(0x003d), (-3, 0));
        assert_eq!(trim_decode(0x007e), (-2, 1));
        assert_eq!(trim_decode(0x0000), (0, 0));
        assert_eq!(trim_decode(0x003e), (-2, 0));
    }

    #[test]
    fn iff_decode_matches_real_captures() {
        // 12-bit fields (START[11:0]/LAST[27:16]) against our own stock
        // captures: GA106/GA102 read 0x023f021e (rows 0..575 = 576 rows,
        // beyond GA100's 512), AD107 reads 0x033f02ff (0x33f = 831, so
        // rows 0..831 = 832 rows), and GB202/GB203M/GB205 read
        // 0x04590434/0x0459043b (0x434/0x43b..0x459 = 1076/1083..1113,
        // a 1,114-row domain). The old 10-bit mask printed the GB20x
        // captures as 52/59..89 (issue #237, 2026-12-03).
        assert_eq!(iff_decode(0x023f_021e), (0x21e, 0x23f));
        assert_eq!(iff_decode(0x023f_021e), (542, 575));
        assert_eq!(iff_decode(0x033f_02ff), (0x2ff, 0x33f));
        assert_eq!(iff_decode(0x033f_02ff), (767, 831));
        assert_eq!(iff_decode(0x0459_043b), (0x43b, 0x459));
        assert_eq!(iff_decode(0x0459_043b), (1083, 1113));
        assert_eq!(iff_decode(0x0459_0434), (0x434, 0x459));
        // a GA100-domain word stays inside the 222..511 window
        let (s, l) = iff_decode(0x0000_0122_00de);
        assert!(s <= l);
    }

    #[test]
    fn l2_pack_matches_ad102_4090_capture() {
        // #237 round 4 (AD102 4090, 12 LTCs all 3/4): the raw LTS_L2SLICE
        // words' disable nibbles (bits[13:10]) pack per FBP as
        // (LTC[2f+1]<<4)|LTC[2f] and reproduce the reporter's prediction
        // 0x81/0x42/0x24/0x18/0x81/0x42 - the identity behind the words at
        // 0x821200/0x822900.
        let raw = [
            0x0444u32, 0x2044, 0x0844, 0x1044, 0x1044, 0x0844, 0x2044, 0x0444, 0x0444, 0x2044,
            0x0844, 0x1044,
        ];
        let nibs: Vec<u32> = raw.iter().map(|&v| lts_disable_nibble(v)).collect();
        assert_eq!(
            nibs,
            vec![1, 8, 2, 4, 4, 2, 8, 1, 1, 8, 2, 4],
            "disabled slice per LTC = [0,3,1,2 | 2,1,3,0 | 0,3,1,2]"
        );
        assert_eq!(l2_pack_fbp(&nibs), vec![0x81, 0x42, 0x24, 0x18, 0x81, 0x42]);
        // and the single-pair form used by the live print face
        assert_eq!(l2_pack_fbp(&[lts_disable_nibble(0x0444), lts_disable_nibble(0x2044)])[0], 0x81);
        // round 12: the full-die shape survives the active-LTC walk unchanged
        // (all LTC_FBP bits enabled -> K walks 0..11 in order)
        let nib = |k: u32| -> Option<u32> { Some(lts_disable_nibble(raw[k as usize])) };
        assert_eq!(
            l2_pred_fbps(&[0u32; 6], &nib),
            [Some(0x81), Some(0x42), Some(0x24), Some(0x18), Some(0x81), Some(0x42)]
        );
    }

    #[test]
    fn l2_pred_walk_matches_4050l_half_fbp_capture() {
        // #237 round 12 (RTX 4050 Laptop AD107 28e1, 96-bit/24MiB half-FBP):
        // LTC_FBP=[0x02,0x00,0x03,0x03,0x03,0x03] (FBP0 upper LTC wafer-dead,
        // FBPs 2-5 absent), LTCNT=3 all 4/4 slices -> the walk predicts
        // 0xf0/0x00/0xff matching cand=eff; the old LTC[2f+1]<<4|LTC[2f]
        // form printed pred=0x00 !=pack(0xf0) on FBP0 and n/a on absent FBPs.
        let ltc_fbp = [0x02u32, 0x00, 0x03, 0x03, 0x03, 0x03];
        let nib = |k: u32| -> Option<u32> { if k < 3 { Some(0) } else { None } };
        let p = l2_pred_fbps(&ltc_fbp, &nib);
        assert_eq!(p[0], Some(0xf0), "FBP0 slot1 disabled -> nibble 0xf, no LTC consumed");
        assert_eq!(p[1], Some(0x00), "FBP1 slots consume LTC[1]/LTC[2]");
        assert_eq!(p[2], Some(0xff), "absent FBP (both bits set) -> 0xff, no LTC consumed");
        assert_eq!(p[5], Some(0xff));
        // an enabled slot pointing at a badf/overflow LTC degrades that FBP
        // to n/a without poisoning the walk's earlier entries
        let nib2 = |k: u32| -> Option<u32> { if k < 2 { Some(0) } else { None } };
        let p2 = l2_pred_fbps(&[0u32, 0u32, 0, 0, 0, 0], &nib2);
        assert_eq!(p2[0], Some(0x00));
        assert_eq!(p2[1], None);
    }

    #[test]
    fn cell_val_width_stable_across_buckets() {
        // Multi-column contract (final, 2026-11-13): badf keeps the plain
        // 0xbadf5040 text in colorless mode (identical width to a normal
        // cell - columns never shift; the bright-red color IS the marker
        // when ANSI is on).
        let plain_len = format!("{:#010x}", 0x1234_5678u32).len();
        assert_eq!(cell_val(0x1234_5678).len(), plain_len);
        assert_eq!(cell_val(0xBADF_5040).len(), plain_len, "colorless badf keeps the plain form");
        assert_eq!(cell_val(0xFFFF_FFFF), format!("{:#010x}", 0xFFFF_FFFFu32)); // all-ones: green when ANSI, plain text when not
    }

    #[test]
    fn slot_sizes_decode_from_real_field_bytes() {
        // Z170 (raw dump 2026-11-12): raw MiB form, extended word is junk 1.
        assert_eq!(slot_size_mib(0x4000, Some(1)), Some(16384));
        // G614JV (raw dump 2026-11-13): Size is the 0x7FFF sentinel, the
        // shifted extended slot carries bare 0x00008000 = 32768 MiB (32GiB,
        // no bit30 flag). The pre-0.7.8 unshifted sentinel read at 0x1D
        // stitched 0xC0000080 out of these bytes - bit30 set - and printed
        // exactly "128 MiB". 14C/20T hybrid CPU line and this one come from
        // the same machine.
        assert_eq!(slot_size_mib(0x7FFF, Some(0x0000_8000)), Some(32768));
        assert_eq!(slot_size_mib(0x7FFF, None), None);
        // Legacy small-KiB quirk (spec KiB form reads absurdly small -> MiB).
        assert_eq!(slot_size_mib(0x0080, None), Some(128));
        // Spec MiB form in the extended slot overrides only when bigger.
        assert_eq!(slot_size_mib(0x4000, Some(0x4000_0000 | 32768)), Some(32768));
        // Slot empty.
        assert_eq!(slot_size_mib(0, Some(0x4000_0000 | 16384)), None);
    }

    #[test]
    fn pascal_fuse_catalog_has_704_entries_and_write_only() {
        let rows: Vec<&str> = PASCAL_FUSE_CATALOG.lines().collect();
        assert_eq!(rows.len(), 704);
        assert_eq!(rows[0], "00021000|RW-4R|NV_FUSE_FUSECTRL");
        assert_eq!(rows[3], "0002100c|-W-4R|NV_FUSE_FUSEWDATA");
        assert_eq!(
            rows.iter().filter(|l| l.contains("NV_FUSE_FUSEWDATA")).count(),
            1
        );
        let redacted = rows
            .iter()
            .filter(|l| {
                let name = l.split('|').nth(2).unwrap();
                let short = name.strip_prefix("NV_FUSE_").unwrap_or(name);
                pascal_fuse_redacted(short)
            })
            .count();
        assert_eq!(redacted, 6);
    }

    #[test]
    fn pascal_die_poison_and_plm_helpers() {
        let gp104 = pascal_die_by_boot0(0x1340_00a1).unwrap();
        assert_eq!(gp104.name, "GP104");
        assert_eq!(gp104.widths, &[5, 5, 5, 5]);
        assert_eq!(gp104.sm_per_tpc, 1);
        let gp107 = pascal_die_by_boot0(0x1370_00a1).unwrap();
        assert_eq!(gp107.widths, &[3, 3]);
        assert_eq!(pascal_die_by_boot0(0x1660_00a1).map(|d| d.name), None);
        assert_eq!(pascal_badf_tag(0xBADF_5108), Some("KEY_READ_PROTECT"));
        assert_eq!(pascal_badf_tag(0xBADF_510C), Some("SPEEDO_IDDQ_READ_PROTECT"));
        assert_eq!(pascal_badf_tag(0xBADF_5040), Some("PRIV_VIOLATION"));
        assert_eq!(pascal_badf_tag(0xFFFF_FFFF), Some("NO_DECODE"));
        assert_eq!(pascal_plm_note(0x8F), "read L0/L1/L2, write none (PLM bits: 1=allow)");
        assert_eq!(pascal_plm_note(0xCF), "read L0/L1/L2, write L2 (PLM bits: 1=allow)");
        assert_eq!(pascal_plm_note(0x88), "read none, write none (PLM bits: 1=allow)");
    }

    #[test]
    fn pascal_dump_renders_and_window_skips_write_only() {
        let rd = |off: u32| match off {
            0x0000_0000 => 0x1340_00a1,
            0x0002_2430 => 4,
            0x0002_2434 => 5,
            0x0012_0078 => 3,
            0x0002_1000 => 0xc004_0000,
            0x0002_1040 => 1,
            0x0002_1210 => 0xdead_beef,
            0x0002_12ec => 0xbadf_5108,
            _ => 0,
        };
        dump_pascal(&rd);
        dump_debug(&rd, "pascal");
        let hits = dump_fuse_window(&rd, "pascal");
        assert_eq!(fuse_window_base("pascal"), 0x0002_1000);
        assert!(hits.iter().all(|&(off, _)| off != PASCAL_FUSE_WRITE_ONLY));
        assert!(hits.iter().any(|&(off, v)| off == 0x0002_1040 && v == 1));
    }

    #[test]
    fn blackwell_families_map_to_the_823_bank() {
        for boot0 in [0x1B5_000A1u32, 0x1B6_000A1, 0x1A0_000A1, 0x2112_0000, 0x1B2_000A1] {
            let (_, regs) = family_of(boot0).unwrap();
            assert_eq!(regs.len(), 4);
            assert_eq!(regs[0].1, 0x0082_3804);
        }
        // Turing keeps its own block.
        let (fam, regs) = family_of(0x166_000A1).unwrap();
        assert_eq!(fam, "turing");
        assert_eq!(regs[0].1, 0x0040_9650);
    }

    #[test]
    fn hopper_maps_to_the_shared_823_bank_for_read_only_scan() {
        // GH100 (H100/H200, die 0x180) read-only scan surface (2026-12-28 H200).
        let (fam, regs) = family_of(0x180_000A1).unwrap();
        assert_eq!(fam, "hopper");
        assert_eq!(regs.len(), 4);
        assert_eq!(regs[0], ("PLM", 0x0082_3804));
        assert_eq!(regs[1], ("SS0", 0x0082_381C));
        assert_eq!(regs[2], ("SS1", 0x0082_3820));
        assert_eq!(regs[3], ("READOUT_1", 0x0082_3818));
        assert_eq!(
            family_verdict_by_devid(0x2335),
            ("hopper (GH100 H100/H200)", false)
        );
        let d = die_by_boot0(0x1800_00a1).unwrap();
        assert_eq!(d.name, "GH100");
        assert_eq!(d.family, DieFamily::Hopper);
        assert_eq!(d.full_tpcs(), 72);
        assert_eq!(d.full_sms(), 144);
        assert_eq!(layout_desc(d.widths), "8 GPC x 9 TPC x 2 SM");
    }

    #[test]
    fn hopper_fuserows_gate_allows_only_h100_with_open_plm() {
        assert!(hopper_fuserows_gate(0xffff_ffff, Some(0x2330)).is_ok());
        let e = hopper_fuserows_gate(0xffff_ffff, Some(0x2335)).unwrap_err();
        assert!(e.contains("10de:2335"), "unexpected: {e}");
        let e = hopper_fuserows_gate(0xffff_ff8f, Some(0x2330)).unwrap_err();
        assert!(e.contains("PL0-write CLOSED"), "unexpected: {e}");
        assert!(hopper_fuserows_gate(0xffff_ffff, None).is_err());
    }

    #[test]
    fn hopper_dump_renders_without_panicking() {
        let rd = |off: u32| match off {
            0x0000_0000 => 0x1800_00A1,
            0x0002_2430 => 8,
            0x0002_2434 => 9,
            0x0040_9604 => 0x180C_0008,
            0x0012_0078 => 8,
            0x0012_0074 => 12,
            0x0012_006C => 24,
            0x0012_0070 => 0x0010_0401,
            0x0012_0050 => 1,
            0x0012_00A4 => 0xFFFF_FF8F,
            0x0012_00A0 => 0xFFFF_FF8F,
            0x0082_3804 => 0xFFFF_FF8F,
            0x0082_3818 => 0x0041_0080,
            0x0082_381C => 0x1234_5678,
            0x0082_3820 => 5,
            _ => 0,
        };
        dump_debug(&rd, "hopper");
        dump_gr_plan(&rd, "hopper");
        let scan = read_tpc_scan(&rd);
        assert!(scan.known.is_some_and(|d| d.name == "GH100"));
        assert_eq!(scan.widths.len(), 8);
        assert!(scan.widths.iter().all(|&w| w == 9));
    }

    /// Behavior-level fuse-controller mock (ff-tools capture_io's "tests
    /// inject an in-memory adapter, never a real device" idiom). FUSEDATA
    /// reads derive from the latched FUSEADDR; CMD_READ makes FUSECTRL busy
    /// for `busy_ticks` reads. Writes are asserted to the two permitted
    /// forms only - the mock IS the write-discipline oracle.
    struct FuseMock {
        base: u32,
        mem: std::cell::RefCell<std::collections::HashMap<u32, u32>>,
        writes: std::cell::RefCell<Vec<(u32, u32)>>,
        busy: std::cell::RefCell<u32>,
        busy_ticks_init: u32,
        latch_broken: bool,
    }
    impl FuseMock {
        fn new(base: u32, saved_addr: u32, last_row: u32, busy_ticks: u32) -> Self {
            let mut mem = std::collections::HashMap::new();
            mem.insert(fuse_ctrl(base), (4 << 16) | 0); // idle: state 4, cmd IDLE
            mem.insert(fuse_addr(base), saved_addr);
            mem.insert(fuse_debug(base), 0);
            mem.insert(fuse_crc(base), 0x55);
            mem.insert(fuse_iff(base), (last_row << 16) | 0x2ff);
            Self {
                base,
                mem: std::cell::RefCell::new(mem),
                writes: std::cell::RefCell::new(Vec::new()),
                busy: std::cell::RefCell::new(0),
                busy_ticks_init: busy_ticks,
                latch_broken: false,
            }
        }
        fn rd(&self, off: u32) -> u32 {
            if off == fuse_ctrl(self.base) {
                let mut b = self.busy.borrow_mut();
                if *b > 0 {
                    *b -= 1;
                    return (0 << 16) | FUSE_CMD_READ; // busy: state != 4
                }
                return (4 << 16) | 0;
            }
            if off == fuse_data(self.base) {
                let a = *self.mem.borrow().get(&fuse_addr(self.base)).unwrap_or(&0);
                return 0xAA00_0000 ^ a;
            }
            *self.mem.borrow().get(&off).unwrap_or(&0xFFFF_FFFF)
        }
        fn wr(&self, off: u32, v: u32) {
            self.writes.borrow_mut().push((off, v));
            assert!(
                off == fuse_addr(self.base)
                    || (off == fuse_ctrl(self.base) && v == FUSE_CMD_READ),
                "mock refuses any write beyond row-select/CMD_READ: ({off:#x}, {v:#x})"
            );
            if off == fuse_ctrl(self.base) {
                *self.busy.borrow_mut() = self.busy_ticks_init;
            }
            if off == fuse_addr(self.base) && self.latch_broken {
                return; // write silently ignored: latch failure simulation
            }
            self.mem.borrow_mut().insert(off, v);
        }
        fn cmd_read_writes(&self) -> usize {
            self.writes.borrow().iter().filter(|&&(o, v)| o == fuse_ctrl(self.base) && v == FUSE_CMD_READ).count()
        }
    }

    #[test]
    fn fuserows_happy_path_two_passes_and_restore() {
        let m = FuseMock::new(FUSE_BASE_GA100_LAYOUT, 8, 9, 1); // domain 0..=9, saved addr 8
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let (rows, complete, passes_match) = fuse_row_dump(&rd, &wr, None, FUSE_BASE_GA100_LAYOUT);
        assert!(complete);
        assert!(passes_match);
        assert_eq!(rows.len(), 10);
        assert_eq!(rows[3], (3, 0xAA00_0000 ^ 3));
        assert_eq!(m.cmd_read_writes(), 20); // 10 rows x 2 passes
        assert_eq!(*m.mem.borrow().get(&fuse_addr(FUSE_BASE_GA100_LAYOUT)).unwrap(), 8); // restored
        // Last write is the address restore.
        assert_eq!(*m.writes.borrow().last().unwrap(), (fuse_addr(FUSE_BASE_GA100_LAYOUT), 8));
    }

    #[test]
    fn fuserows_range_subset() {
        let m = FuseMock::new(FUSE_BASE_GA100_LAYOUT, 0, 0x33f, 1);
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let (rows, complete, _) = fuse_row_dump(&rd, &wr, Some((0x2ff, 0x303)), FUSE_BASE_GA100_LAYOUT);
        assert!(complete);
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0].0, 0x2ff);
        assert_eq!(rows[4].0, 0x303);
        assert_eq!(m.cmd_read_writes(), 10);
    }

    #[test]
    fn fuserows_precondition_failure_performs_zero_writes() {
        let m = FuseMock::new(FUSE_BASE_GA100_LAYOUT, 8, 9, 1);
        m.mem.borrow_mut().insert(fuse_crc(FUSE_BASE_GA100_LAYOUT), 0x54); // guard breaks
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let (rows, complete, _) = fuse_row_dump(&rd, &wr, None, FUSE_BASE_GA100_LAYOUT);
        assert!(!complete);
        assert!(rows.is_empty());
        assert_eq!(m.writes.borrow().len(), 0, "no write may precede the guards");
    }

    #[test]
    fn fuserows_latch_failure_aborts_after_row0_fake_pass() {
        let mut m = FuseMock::new(FUSE_BASE_GA100_LAYOUT, 8, 9, 1);
        m.latch_broken = true;
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let (rows, complete, _) = fuse_row_dump(&rd, &wr, None, FUSE_BASE_GA100_LAYOUT);
        assert!(!complete);
        // 0.8.17 contract: row 0 is read despite the vacuous latch check
        // (resting-0 makes the readback 0==0 regardless), one CMD_READ fires
        // for it, then the row-1 latch failure aborts with the gathered
        // prefix (exactly row 0) returned for the print.
        assert_eq!(rows.len(), 1);
        assert_eq!(m.cmd_read_writes(), 1);
        let writes = m.writes.borrow();
        assert_eq!(writes[0], (fuse_addr(FUSE_BASE_GA100_LAYOUT), 0));
        assert_eq!(*writes.last().unwrap(), (fuse_addr(FUSE_BASE_GA100_LAYOUT), 8));
    }

    #[test]
    fn fuserows_row_range_spec_parser() {
        assert_eq!(parse_row_range("0x2ff-0x33f"), Some((0x2ff, 0x33f)));
        assert_eq!(parse_row_range("10-20"), Some((10, 20)));
        assert_eq!(parse_row_range("5-5"), Some((5, 5)));
        assert_eq!(parse_row_range("9-3"), None);
        assert_eq!(parse_row_range("0x2ff"), None);
        assert_eq!(parse_row_range("x-y"), None);
    }

    #[test]
    fn fuserows_consumer_die_guard_values_pass() {
        // The observed consumer-die normal state: CRC_STATUS 0x4555 (GA106
        // live run + GA102/AD103/AD107/AD102 archived), FUSEDEBUG 0x400000
        // on Ada. 0.8.7's first real run aborted on GA106's 0x4555 because
        // the equality was GA100-tuned.
        let m = FuseMock::new(FUSE_BASE_GA100_LAYOUT, 8, 9, 1);
        m.mem.borrow_mut().insert(fuse_crc(FUSE_BASE_GA100_LAYOUT), 0x0000_4555);
        m.mem.borrow_mut().insert(fuse_debug(FUSE_BASE_GA100_LAYOUT), 0x0040_0000);
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let (rows, complete, _) = fuse_row_dump(&rd, &wr, None, FUSE_BASE_GA100_LAYOUT);
        assert!(complete);
        assert_eq!(rows.len(), 10);
    }

    #[test]
    fn fuserows_h100_observed_guard_values_pass() {
        let m = FuseMock::new(FUSE_BASE_GA100_LAYOUT, 8, 9, 1);
        m.mem.borrow_mut().insert(fuse_crc(FUSE_BASE_GA100_LAYOUT), 0x5455_5555);
        m.mem.borrow_mut().insert(fuse_debug(FUSE_BASE_GA100_LAYOUT), 0x0040_0000);
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let (rows, complete, passes_match) =
            fuse_row_dump(&rd, &wr, None, FUSE_BASE_GA100_LAYOUT);
        assert!(complete);
        assert!(passes_match);
        assert_eq!(rows.len(), 10);
    }

    #[test]
    fn fuserows_unknown_debug_state_rejects_with_zero_writes() {
        let m = FuseMock::new(FUSE_BASE_GA100_LAYOUT, 8, 9, 1);
        m.mem.borrow_mut().insert(fuse_debug(FUSE_BASE_GA100_LAYOUT), 0x1); // not 0, not the Ada constant
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let (rows, complete, _) = fuse_row_dump(&rd, &wr, None, FUSE_BASE_GA100_LAYOUT);
        assert!(!complete);
        assert!(rows.is_empty());
        assert_eq!(m.writes.borrow().len(), 0);
    }

    #[test]
    fn fuserows_turing_degraded_guards_proceed_with_explicit_range() {
        // The observed 2070 shifted-base state: CRC_STATUS badf (guard off,
        // announced), IFF badf (explicit range mandatory). Latch + two-pass
        // + restore stay active.
        let m = FuseMock::new(FUSE_BASE_TURING, 0xff, 0x2ff, 1);
        m.mem.borrow_mut().insert(fuse_crc(FUSE_BASE_TURING), 0xbadf_5040);
        m.mem.borrow_mut().insert(fuse_iff(FUSE_BASE_TURING), 0xbadf_5040);
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let (rows, complete, _) = fuse_row_dump(&rd, &wr, Some((0, 3)), FUSE_BASE_TURING);
        assert!(complete);
        assert_eq!(rows.len(), 4);
        assert_eq!(m.cmd_read_writes(), 8); // 4 rows x 2 passes
        assert_eq!(*m.mem.borrow().get(&fuse_addr(FUSE_BASE_TURING)).unwrap(), 0xff); // restored
    }

    #[test]
    fn fuserows_turing_iff_unreadable_requires_explicit_range() {
        let m = FuseMock::new(FUSE_BASE_TURING, 0xff, 0x2ff, 1);
        m.mem.borrow_mut().insert(fuse_crc(FUSE_BASE_TURING), 0xbadf_5040);
        m.mem.borrow_mut().insert(fuse_iff(FUSE_BASE_TURING), 0xbadf_5040);
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let (rows, complete, _) = fuse_row_dump(&rd, &wr, None, FUSE_BASE_TURING);
        assert!(!complete);
        assert!(rows.is_empty());
        assert_eq!(m.writes.borrow().len(), 0, "no range, no writes");
    }

    /// RIR-specific write-discipline oracle: the only permitted writes are
    /// FUSEADDR (0..7 + restore), FUSECTRL 0/CMD_READ, and DEBUGCTRL with
    /// only RWL (bit1) toggled.  FUSEDATA is read-only.
    struct RirMock {
        base: u32,
        mem: std::cell::RefCell<std::collections::HashMap<u32, u32>>,
        writes: std::cell::RefCell<Vec<(u32, u32)>>,
        busy: std::cell::RefCell<u32>,
        data: [u32; 8],
        latch_broken: bool,
    }
    impl RirMock {
        fn new(base: u32, saved_addr: u32, data: [u32; 8]) -> Self {
            let mut mem = std::collections::HashMap::new();
            mem.insert(fuse_ctrl(base), 4 << 16); // idle
            mem.insert(fuse_addr(base), saved_addr);
            mem.insert(fuse_debug(base), 0);
            mem.insert(fuse_crc(base), 0x55);
            mem.insert(fuse_iff(base), (0x1ff << 16) | 0);
            Self {
                base,
                mem: std::cell::RefCell::new(mem),
                writes: std::cell::RefCell::new(Vec::new()),
                busy: std::cell::RefCell::new(0),
                data,
                latch_broken: false,
            }
        }
        fn addr(&self) -> u32 {
            *self.mem.borrow().get(&fuse_addr(self.base)).unwrap_or(&0)
        }
        fn rd(&self, off: u32) -> u32 {
            if off == fuse_ctrl(self.base) {
                let mut b = self.busy.borrow_mut();
                if *b > 0 {
                    *b -= 1;
                    return FUSE_CMD_READ; // busy: state 0, cmd 1
                }
                return 4 << 16;
            }
            if off == fuse_data(self.base) {
                return self
                    .data
                    .get(self.addr() as usize)
                    .copied()
                    .unwrap_or(0xdead_beef);
            }
            *self.mem.borrow().get(&off).unwrap_or(&0)
        }
        fn wr(&self, off: u32, v: u32) {
            self.writes.borrow_mut().push((off, v));
            let allowed = if off == fuse_addr(self.base) {
                true
            } else if off == fuse_ctrl(self.base) {
                v == 0 || v == FUSE_CMD_READ
            } else if off == fuse_debug(self.base) {
                // only RWL (bit1) may differ from the saved value
                (v & !0x2) == 0 || (v & !0x2) == 0x0040_0000
            } else {
                false
            };
            assert!(
                allowed,
                "RIR mock refuses write beyond address/CMD_READ/RWL: ({off:#x}, {v:#x})"
            );
            if off == fuse_ctrl(self.base) {
                if v == FUSE_CMD_READ {
                    *self.busy.borrow_mut() = 1;
                }
                return;
            }
            if off == fuse_addr(self.base) && self.latch_broken {
                return;
            }
            self.mem.borrow_mut().insert(off, v);
        }
    }

    #[test]
    fn rir_read_decodes_and_restores() {
        let base = FUSE_BASE_GA100_LAYOUT;
        let mut data = [0xffff_ffffu32; 8];
        data[7] = 0xffff_0923; // row7 low half = the live slot; row18 bit8
        let m = RirMock::new(base, 8, data);
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let rows = fuse_rir_read(&rd, &wr, base).expect("RIR read should succeed");
        assert_eq!(rows.len(), 8);
        assert_eq!(rows[7], (7, 0xffff_0923));
        assert_eq!(m.addr(), 8, "FUSEADDR restored");
        assert_eq!(
            *m.mem.borrow().get(&fuse_debug(base)).unwrap(),
            0,
            "DEBUGCTRL.RWL cleared"
        );
        let writes = m.writes.borrow();
        assert_eq!(
            writes
                .iter()
                .filter(|&&(o, v)| o == fuse_ctrl(base) && v == FUSE_CMD_READ)
                .count(),
            8
        );
        assert_eq!(
            writes
                .iter()
                .filter(|&&(o, v)| o == fuse_ctrl(base) && v == 0)
                .count(),
            1
        );
        assert_eq!(
            writes
                .iter()
                .filter(|&&(o, _v)| o == fuse_debug(base))
                .count(),
            2,
            "one RWL set, one restore"
        );
        // Drop order: DEBUGCTRL restore, then FUSEADDR restore.
        assert_eq!(writes[writes.len() - 2], (fuse_debug(base), 0));
        assert_eq!(writes[writes.len() - 1], (fuse_addr(base), 8));
    }

    #[test]
    fn rir_accepts_ga10x_iff_end_address() {
        // Live GA106 2026-12-03: the driver rested FUSEADDR at the IFF end
        // 575 (0x23f). The GA100 fallback cap (512) aborted the default RIR
        // read even though 575 is a legal row in the GA10x 576-row domain.
        let base = FUSE_BASE_GA100_LAYOUT;
        let m = RirMock::new(base, 575, [0x1234_5678; 8]);
        m.mem.borrow_mut().insert(fuse_iff(base), 0x023f_021e);
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let rows =
            fuse_rir_read(&rd, &wr, base).expect("GA10x IFF-end FUSEADDR must not abort RIR");
        assert_eq!(rows.len(), 8);
        assert_eq!(m.addr(), 575, "FUSEADDR restored");

        // One past the decoded domain still aborts (the guard is not gone).
        let m2 = RirMock::new(base, 576, [0; 8]);
        m2.mem.borrow_mut().insert(fuse_iff(base), 0x023f_021e);
        let rd2 = |off: u32| m2.rd(off);
        let wr2 = |off: u32, v: u32| m2.wr(off, v);
        let err = fuse_rir_read(&rd2, &wr2, base).unwrap_err();
        assert!(err.contains("576-row address cap"), "{err}");
        assert_eq!(m2.writes.borrow().len(), 0);
    }

    #[test]
    fn rir_guard_failure_performs_zero_writes() {
        let base = FUSE_BASE_GA100_LAYOUT;
        let m = RirMock::new(base, 8, [0; 8]);
        m.mem.borrow_mut().insert(fuse_debug(base), 1); // unknown debug state
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let err = fuse_rir_read(&rd, &wr, base).unwrap_err();
        assert!(err.contains("not a known-normal"), "{err}");
        assert_eq!(m.writes.borrow().len(), 0, "no write may precede the guard");
    }

    #[test]
    fn rir_latch_failure_restores_rwl_gate() {
        let base = FUSE_BASE_GA100_LAYOUT;
        let mut m = RirMock::new(base, 8, [0; 8]);
        m.latch_broken = true;
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let err = fuse_rir_read(&rd, &wr, base).unwrap_err();
        assert!(err.contains("did not latch"), "{err}");
        // The drop guard clears RWL even on the error path; the address
        // write is also ignored by this mock, so the saved 8 stays put.
        assert_eq!(*m.mem.borrow().get(&fuse_debug(base)).unwrap(), 0);
        assert_eq!(m.addr(), 8);
    }

    fn write_le16(buf: &mut [u8], off: usize, v: u16) {
        buf[off..off + 2].copy_from_slice(&v.to_le_bytes());
    }

    fn write_le32(buf: &mut [u8], off: usize, v: u32) {
        buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn write_pci_rom(buf: &mut [u8], off: usize, tag: &[u8; 4], code_type: u8, blocks_512: u16) {
        buf[off] = 0x55;
        buf[off + 1] = 0xAA;
        write_le16(buf, off + 0x18, 0x20);
        let p = off + 0x20;
        buf[p..p + 4].copy_from_slice(tag);
        write_le16(buf, p + 0x0A, 0x18);
        write_le16(buf, p + 0x10, blocks_512);
        buf[p + 0x14] = code_type;
    }

    fn write_bit(buf: &mut [u8], bit_off: usize, token_data_raw_ptr: u16) {
        write_le16(buf, bit_off, 0xB8FF);
        buf[bit_off + 2..bit_off + 6].copy_from_slice(b"BIT\0");
        write_le16(buf, bit_off + 6, 0x0100);
        buf[bit_off + 8] = 12; // hdr_size
        buf[bit_off + 9] = 6;  // stride
        buf[bit_off + 10] = 1; // token_count
        let sum: u32 = buf[bit_off..bit_off + 11].iter().map(|&b| b as u32).sum();
        buf[bit_off + 11] = ((256 - (sum & 0xFF)) & 0xFF) as u8;
        let tok = bit_off + 12;
        buf[tok] = 0x70;
        buf[tok + 1] = 0x02;
        write_le16(buf, tok + 2, 4);
        write_le16(buf, tok + 4, token_data_raw_ptr);
    }

    #[test]
    fn prom_bit_flags_reject_write_modes() {
        assert!(validate_prom_bit_flags(false, false, false, false, false).is_ok());
        assert!(validate_prom_bit_flags(true, false, false, false, false).is_ok());
        assert!(validate_prom_bit_flags(true, true, false, false, false).is_err());
        assert!(validate_prom_bit_flags(true, false, true, false, false).is_err());
        // the 0.8.9 arbitrary-write pairs are a write mode too
        assert!(validate_prom_bit_flags(true, false, false, true, false).is_err());
        assert!(validate_prom_bit_flags(true, false, false, false, true).is_err());
        // and write modes among themselves stay unaffected by the guard
        assert!(validate_prom_bit_flags(false, true, false, true, false).is_ok());

        // --cmp40hx-gen3 is standalone: only --select may accompany it.
        // Args: cmp, prom_bit, reapply, fuserows, pokes, bar1_write, dry,
        //       inv_only, read_offset, bar1_scan, fuse_window, fuse_json, safeboot
        assert!(validate_cmp40hx_gen3_flags(
            false, true, true, true, true, true, true, true, true, true, true, true, true
        )
        .is_ok());
        assert!(validate_cmp40hx_gen3_flags(
            true, false, false, false, false, false, false, false, false, false, false, false, false
        )
        .is_ok());
        for idx in 1..13 {
            let mut flags = [false; 13];
            flags[0] = true;
            flags[idx] = true;
            assert!(
                validate_cmp40hx_gen3_flags(
                    flags[0], flags[1], flags[2], flags[3], flags[4], flags[5], flags[6],
                    flags[7], flags[8], flags[9], flags[10], flags[11], flags[12]
                )
                .is_err(),
                "flag {idx} must not combine with --cmp40hx-gen3"
            );
        }
        // bounded points stay inside aperture and OS range, page-aligned,
        // and each page covers the +0x800 probe offset inside the aperture
        let ranges = [(0x10_0000_0000u64, 0x10_8FFF_FFFFu64)];
        let pts = bar1_probe_points(0x10_0000_0000, 32768, &ranges);
        assert!(!pts.is_empty());
        assert!(pts.iter().all(|(mib, pa)| {
            *mib < 32768
                && pa % 4096 == 0
                && *pa >= 0x10_0000_0000
                && *pa + u64::from(BAR1_PROBE_OFF) + 4 <= 0x10_0000_0000 + (32768u64 << 20)
                && range_covers(&ranges, *pa, 4096)
        }));
        assert!(bar1_probe_points(0, 512, &ranges).is_empty());
        assert!(bar1_probe_points(0x10_0000_0000, 0, &ranges).is_empty());
        assert!(bar1_probe_points(0x10_0000_0800, 32768, &ranges).is_empty());
    }

    #[test]
    fn prom_bit_parses_blackwell_v6_with_ff_padding_bogus_55aa_null_slots_and_oob() {
        let mut rom = vec![0xFFu8; 0x4000];
        // Bogus 0x55AA at 0x400 with PCIR ptr = 0 (like GB205's 0x33c00 header)
        rom[0x400] = 0x55;
        rom[0x401] = 0xAA;
        write_le16(&mut rom, 0x418, 0);

        // Main x86 image at 0x600 (len = 2 * 512 = 0x400)
        write_pci_rom(&mut rom, 0x600, b"PCIR", 0x00, 2);
        // EFI image at 0xA00 (len = 2 * 512 = 0x400)
        write_pci_rom(&mut rom, 0xA00, b"PCIR", 0x03, 2);
        // Expansion 0xE0 image at 0xE00 (len = 4 * 512 = 0x800)
        // expansion_off = (0xE00 - 0x600) - 0x400 = 0x400 -> adjust = 0xA00
        write_pci_rom(&mut rom, 0xE00, b"NPDS", 0xE0, 4);

        // BIT header inside main image at 0x680; token 0x70 v2 raw_ptr = 0x100 -> 0x700
        write_bit(&mut rom, 0x680, 0x0100);
        // table_rel = 0x600 -> table_off = adjust(0xA00) + 0x600 = 0x1000
        write_le32(&mut rom, 0x700, 0x0600);

        // ucode table at 0x1000: ver=1, hdr=6, esz=6, count=4 (2 empty + 1 V6 + 1 OOB)
        let tbl = 0x1000;
        rom[tbl] = 1;
        rom[tbl + 1] = 6;
        rom[tbl + 2] = 6;
        rom[tbl + 3] = 4;
        // Slot 0: empty (0, 0, 0)
        rom[tbl + 6..tbl + 12].fill(0);
        // Slot 1: app 0x23 target 0x0e -> rel 0x1000 -> abs 0x1A00 (V6, 80B, enc=1)
        rom[tbl + 12] = 0x23;
        rom[tbl + 13] = 0x0E;
        write_le32(&mut rom, tbl + 14, 0x1000);
        // Slot 2: empty (0, 0, 0)
        rom[tbl + 18..tbl + 24].fill(0);
        // Slot 3: app 0x24 target 0x0f -> rel 0x5000 -> abs 0x5A00 (OOB > 0x4000)
        rom[tbl + 24] = 0x24;
        rom[tbl + 25] = 0x0F;
        write_le32(&mut rom, tbl + 26, 0x5000);

        // V6 descriptor at 0x1A00: desc_size=80 (0x50), desc_ver=6, enc bit2=1
        let vdesc_v6: u32 = (80u32 << 16) | (6u32 << 8) | 0x1F;
        write_le32(&mut rom, 0x1A00, vdesc_v6);
        write_le32(&mut rom, 0x1A04, 0x0002_7000);

        let rep = parse_prom_bit(&rom).expect("synthetic Blackwell PROM should parse");
        assert_eq!(rep.rom_images.len(), 3, "bogus 0x400 55AA must be excluded");
        assert_eq!(rep.image_base, 0x600);
        assert_eq!(rep.expansion_off, Some(0x400));
        assert_eq!(rep.adjust, 0xA00);
        assert_eq!(rep.ucode_tables.len(), 1);
        let t = &rep.ucode_tables[0];
        assert_eq!(t.slot_count, 4);
        assert_eq!(t.empty_slots, 2);
        assert_eq!(t.entries.len(), 2);
        assert_eq!(
            t.entries[0],
            PromUcodeEntry::Readable {
                app_id: 0x23,
                target_id: 0x0E,
                desc_off: 0x1A00,
                desc_ver: 6,
                desc_size: 80,
                encrypted: true,
                stored_size: Some(0x27000),
                meta: PromDescMeta::V6 { image_start: 0x1A50 },
            }
        );
        assert_eq!(
            t.entries[1],
            PromUcodeEntry::OutOfBounds {
                app_id: 0x24,
                target_id: 0x0F,
                desc_rel: 0x5000,
                abs_off: Some(0x5A00),
            }
        );
    }

    #[test]
    fn prom_bit_parses_v2_and_v3_descriptors() {
        let mut rom = vec![0u8; 0x2000];
        write_pci_rom(&mut rom, 0x000, b"PCIR", 0x00, 4);
        write_bit(&mut rom, 0x100, 0x0200);
        write_le32(&mut rom, 0x200, 0x0300);
        let tbl = 0x300;
        rom[tbl] = 1;
        rom[tbl + 1] = 6;
        rom[tbl + 2] = 6;
        rom[tbl + 3] = 2;
        // Slot 0: V2 plaintext FWSEC_PROD (0x85) at 0x400
        rom[tbl + 6] = 0x85;
        rom[tbl + 7] = 0x01;
        write_le32(&mut rom, tbl + 8, 0x400);
        write_le32(&mut rom, 0x400, (60u32 << 16) | (2u32 << 8));
        write_le32(&mut rom, 0x404, 0x8000);
        write_le32(&mut rom, 0x400 + 24, 0x1200);
        write_le32(&mut rom, 0x400 + 32, 0x400);
        write_le32(&mut rom, 0x400 + 36, 0xE00);
        write_le32(&mut rom, 0x400 + 48, 0x600);
        // Slot 1: V3 encrypted FWSEC_DBG (0x45) at 0x500
        rom[tbl + 12] = 0x45;
        rom[tbl + 13] = 0x01;
        write_le32(&mut rom, tbl + 14, 0x500);
        write_le32(&mut rom, 0x500, (44u32 << 16) | (3u32 << 8) | 0x04);
        write_le32(&mut rom, 0x504, 0x9000);
        write_le32(&mut rom, 0x508, 0x200);
        write_le16(&mut rom, 0x500 + 36, 0x0400);
        rom[0x500 + 38] = 5;
        rom[0x500 + 39] = 2;
        write_le16(&mut rom, 0x500 + 40, 0x0003);

        let rep = parse_prom_bit(&rom).expect("V2/V3 PROM should parse");
        assert_eq!(rep.expansion_off, None);
        assert_eq!(rep.adjust, 0);
        let t = &rep.ucode_tables[0];
        assert_eq!(t.empty_slots, 0);
        assert_eq!(
            t.entries[0],
            PromUcodeEntry::Readable {
                app_id: 0x85,
                target_id: 0x01,
                desc_off: 0x400,
                desc_ver: 2,
                desc_size: 60,
                encrypted: false,
                stored_size: Some(0x8000),
                meta: PromDescMeta::V2 {
                    imem_load: 0x1200,
                    sec_base: 0x400,
                    sec_size: 0xE00,
                    dmem_load: 0x600,
                },
            }
        );
        assert_eq!(
            t.entries[1],
            PromUcodeEntry::Readable {
                app_id: 0x45,
                target_id: 0x01,
                desc_off: 0x500,
                desc_ver: 3,
                desc_size: 44,
                encrypted: true,
                stored_size: Some(0x9000),
                meta: PromDescMeta::V3 {
                    pkc_off: 0x200,
                    engine_mask: 0x0400,
                    ucode_id: 5,
                    sig_count: 2,
                    sig_versions: 0x0003,
                },
            }
        );
    }

    #[test]
    fn prom_bit_rejects_unreadable_and_bad_checksum() {
        assert!(matches!(parse_prom_bit(&vec![0u8; 64]), Err(PromBitError::Unreadable(_))));
        assert!(matches!(parse_prom_bit(&vec![0xFFu8; 64]), Err(PromBitError::Unreadable(_))));
        let mut badf = vec![0u8; 64];
        write_le32(&mut badf, 0, 0xBADF_5040);
        assert!(matches!(parse_prom_bit(&badf), Err(PromBitError::Unreadable(_))));

        let mut bad_cksum = vec![0u8; 0x200];
        write_bit(&mut bad_cksum, 0x40, 0x80);
        bad_cksum[0x40 + 11] ^= 0x01; // corrupt checksum
        assert_eq!(parse_prom_bit(&bad_cksum), Err(PromBitError::NoBitHeader));
    }

    #[test]
    fn goldilocks_conjunction_detects_the_glitch_signature() {
        let mut vals: Vec<(&str, u32)> = GA100_SEC_ALIAS_ROWS[..17]
            .iter()
            .map(|(name, _)| (*name, 0))
            .collect();
        vals.extend([
            ("FUSECTRL", 0xe004_0000),
            ("CRC_STATUS", 0x55),
            ("DISABLE_SW_OVR_STAT", 0),
            ("ENABLE_FUSE_PROG_STAT", 1),
            ("EN_SW_OVERRIDE", 1),
            ("FUSEWDATA_PLM", 0xffff_ffff),
            ("FUSECTRL_PLM", 0xffff_ffff),
            ("FUSEOPT_PLM", 0xffff_ffff),
            ("SECURE_FUSE_WDATA_WR_SEC", 0),
        ]);
        assert_eq!(goldilocks_verdict(&vals), 9);
        // Stock card: SBFE=1, DSOV=1, fuse PLMs closed.
        for (name, v) in vals.iter_mut() {
            match *name {
                "SECURED_BURN_FEAT_EN" => *v = 1,
                "DISABLE_SW_OVR_STAT" => *v = 1,
                "FUSEWDATA_PLM" | "FUSECTRL_PLM" | "FUSEOPT_PLM" => *v = 0xffff_ff8f,
                _ => {}
            }
        }
        assert!(goldilocks_verdict(&vals) < 9);
    }

    #[test]
    fn ga10x_window_accepts_bench_crc_and_plm_shape() {
        // GA102 stock bench values: DSOV=1 fails, CRC 0x4555 passes the
        // bits[7:4]==5 gate, FUSECTRL/PLM are benign.
        let c = ga10x_window_checks(1, 0x4555, 0xe004_0000, 0xffff_ffff);
        assert_eq!(
            c.iter().map(|c| c.ok).collect::<Vec<_>>(),
            vec![false, true, true, true]
        );
        // The window shape: DSOV bit0 clear + CRC nibble 5.
        let c = ga10x_window_checks(0, 0x55, 0xe004_0000, 0xffff_ffff);
        assert!(c.iter().all(|c| c.ok));
        // badf is unreadable, never a pass (0xbadf5040 has bit0 clear).
        let c = ga10x_window_checks(0xbadf_5040, 0xbadf_5040, 0xbadf_5040, 0xbadf_5040);
        assert!(c.iter().all(|c| !c.ok));
    }

    #[test]
    fn ga10x_burn_masks_width_and_badf() {
        let zero: Vec<(&'static str, u32, u32)> =
            GA10X_ALIAS_ROWS.iter().map(|&(n, _, m)| (n, 0, m)).collect();
        assert!(ga10x_burn_checks(&zero, 0, 0).iter().all(|c| c.ok));
        let mut v = zero.clone();
        let i = v
            .iter()
            .position(|(n, _, _)| *n == "PRIVKEY_ACC_DIS")
            .unwrap();
        // 3-bit field: bit3 is outside the mask and still clears the gate.
        v[i].1 = 0x8;
        assert!(ga10x_burn_checks(&v, 0, 0).iter().all(|c| c.ok));
        v[i].1 = 0x2;
        assert!(!ga10x_burn_checks(&v, 0, 0).iter().all(|c| c.ok));
        // badf is unknown, not clear.
        v[i].1 = 0xbadf_5040;
        assert!(!ga10x_burn_checks(&v, 0, 0).iter().all(|c| c.ok));
        // WDATA_WR_SECURE and SBFE are dedicated bit0 gates.
        assert!(!ga10x_burn_checks(&zero, 1, 0).iter().all(|c| c.ok));
        assert!(!ga10x_burn_checks(&zero, 0, 1).iter().all(|c| c.ok));
    }

    #[test]
    fn plm_stock_variant_and_cold_baseline_diff() {
        assert_eq!(decode_plm(0xffff_fffc), "closed (stock variant)");
        // GA102 bench shape: a host write of 0xffffffff to a PLM enable
        // register reads back 0xfffffe8e (bits 0 and 8 cleared, the
        // protection bits unchanged). The diff is shown, no bit semantics
        // invented; the note points at the card's own cold baseline.
        let s = paint_plm(0xffff_fe8e);
        assert!(s.contains("vs 0xffffff8f +0x0 -0x101"), "{s}");
        assert!(s.contains("cold baseline"), "{s}");
    }

    #[test]
    fn fuserows_tail_extension_reads_past_iff() {
        let m = FuseMock::new(FUSE_BASE_GA100_LAYOUT, 0, 0x23f, 1);
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let (rows, complete, passes_match) =
            fuse_row_dump_ext(&rd, &wr, None, FUSE_BASE_GA100_LAYOUT, Some(0x33f));
        assert!(complete);
        assert!(passes_match);
        assert_eq!(rows.len(), 0x340);
        assert_eq!(rows[0x240].0, 0x240);
        assert_eq!(rows[0x33f].0, 0x33f);
        assert_eq!(m.cmd_read_writes(), 0x340 * 2);
        assert_eq!(
            *m.mem
                .borrow()
                .get(&fuse_addr(FUSE_BASE_GA100_LAYOUT))
                .unwrap(),
            0
        );
    }

    #[test]
    fn fuserows_explicit_range_is_never_extended() {
        let m = FuseMock::new(FUSE_BASE_GA100_LAYOUT, 0, 0x23f, 1);
        let rd = |off: u32| m.rd(off);
        let wr = |off: u32, v: u32| m.wr(off, v);
        let (rows, complete, _) =
            fuse_row_dump_ext(&rd, &wr, Some((0x10, 0x12)), FUSE_BASE_GA100_LAYOUT, Some(0x33f));
        assert!(complete);
        assert_eq!(rows.len(), 3);
        assert_eq!(m.cmd_read_writes(), 6);
    }

    #[test]
    fn fuse_window_base_is_shifted_on_turing() {
        assert_eq!(fuse_window_base("turing"), 0x0002_1000);
        assert_eq!(fuse_window_base("ampere"), 0x0082_0000);
        assert_eq!(fuse_window_base("ada"), 0x0082_0000);
        assert_eq!(fuse_window_base("blackwell-gb2"), 0x0082_0000);
    }

    #[test]
    fn fuse_window_sweep_turing_reads_the_shifted_bank_only() {
        // Turing's live option bank is 0x21000..0x26ffc; the 0x820000
        // surface is the control-agreeing/empty-option one and must not be
        // touched by the sweep (#187/TU104).
        let rd = |off: u32| match off {
            0x0002_1000 => 0x1111_2222,
            0x0082_0000 => panic!("turing sweep touched the 0x820000 surface"),
            _ => 0,
        };
        let hits = dump_fuse_window(&rd, "turing");
        assert!(
            hits.iter()
                .any(|&(off, v)| off == 0x0002_1000 && v == 0x1111_2222)
        );
        assert!(hits.iter().all(|&(off, _)| off < 0x0008_0000));
    }
    #[test]
    fn rebar_advice_needs_and_expands_into_static_crs_ceiling() {
        use reswin::crs::Confidence;
        use reswin::map::Window;
        let pool = Window::from_start_len(0xc000_0000, 288 << 20).unwrap();
        let ceiling = Window::new(0x20_0000_0000, 0x2f_ffff_ffff).unwrap();
        let used = [
            Window::new(0xd000_0000, 0xd0ff_ffff).unwrap(),
            Window::new(0xd200_0000, 0xd201_ffff).unwrap(),
        ];
        let a = rebar_advice(
            Some((8192, "LOCAL_MEMORY_RANGE")),
            Some((8, 13, 0x0003_fc00)),
            0xc000_0000,
            Some((pool, Confidence::High)),
            Some((ceiling, Confidence::Medium, "static DSDT _CRS hint")),
            &used,
            true,
        );
        assert_eq!(a.needs_rebar, Some(true));
        assert_eq!(a.target_pair, Some((13, 7)));
        assert_eq!(a.supported, Some(true));
        assert_eq!(a.can_rebar, Some(true));
        assert_eq!(a.placement, Some("expand"));
        assert_eq!(a.realloc_hint, Some("best-effort"));
        assert_eq!(a.place_base, Some(0x20_0000_0000));
        assert_eq!(a.ceiling_hint, Some((0x20_0000_0000, 0x2f_ffff_ffff, "static DSDT _CRS hint")));
        assert!(a.recommend_auto);
        assert_eq!(a.manual, Some((13, 7)));
    }

    #[test]
    fn rebar_advice_no_need_when_live_aperture_covers_vram() {
        let a = rebar_advice(
            Some((8192, "LOCAL_MEMORY_RANGE")),
            Some((13, 13, 0x0003_fc00)),
            0x20_0000_0000,
            None,
            None,
            &[],
            true,
        );
        assert_eq!(a.needs_rebar, Some(false));
        assert_eq!(a.can_rebar, None);
        assert!(!a.recommend_auto);
        assert_eq!(a.manual, None);
    }

    #[test]
    fn rebar_advice_refuses_unadvertised_rung() {
        let a = rebar_advice(
            Some((12288, "FB_SIZE_MIB")),
            Some((8, 13, 0x0003_fc00)),
            0xc000_0000,
            None,
            None,
            &[],
            false,
        );
        assert_eq!(a.target_pair, Some((14, 8)));
        assert_eq!(a.needs_rebar, Some(true));
        assert_eq!(a.supported, Some(false));
        assert_eq!(a.can_rebar, Some(false));
        assert_eq!(a.limit, Some(reswin::plan::Limit::Unsupported));
        assert!(!a.recommend_auto);
        assert_eq!(a.manual, None);
    }

    #[test]
    fn rebar_advice_in_place_and_move_modes() {
        use reswin::crs::Confidence;
        use reswin::map::Window;
        let pool = Window::new(0x1_0000_0000, 0x2_ffff_ffff).unwrap();
        let in_place = rebar_advice(
            Some((4096, "FB_SIZE_MIB")),
            Some((8, 13, 0x0003_fc00)),
            0x1_0000_0000,
            Some((pool, Confidence::High)),
            None,
            &[],
            false,
        );
        assert_eq!(in_place.needs_rebar, Some(true));
        assert_eq!(in_place.can_rebar, Some(true));
        assert_eq!(in_place.placement, Some("in-place"));
        assert_eq!(in_place.realloc_hint, None);
        assert!(in_place.recommend_auto);
        assert_eq!(in_place.manual, Some((12, 6)));
        let moved = rebar_advice(
            Some((4096, "FB_SIZE_MIB")),
            Some((8, 13, 0x0003_fc00)),
            0x2000_0000,
            Some((pool, Confidence::High)),
            None,
            &[],
            false,
        );
        assert_eq!(moved.can_rebar, Some(true));
        assert_eq!(moved.placement, Some("move"));
        assert_eq!(moved.realloc_hint, Some("shift-only"));
        assert_eq!(moved.place_base, Some(0x1_0000_0000));
        assert!(moved.recommend_auto);
    }

    #[test]
    fn rebar_advice_no_room_or_no_cap() {
        use reswin::crs::Confidence;
        use reswin::map::Window;
        let pool = Window::from_start_len(0x1_0000_0000, 288 << 20).unwrap();
        let no_room = rebar_advice(
            Some((8192, "LOCAL_MEMORY_RANGE")),
            Some((8, 13, 0x0003_fc00)),
            0x1_0000_0000,
            Some((pool, Confidence::High)),
            None,
            &[],
            true,
        );
        assert_eq!(no_room.can_rebar, Some(false));
        assert_eq!(no_room.limit, Some(reswin::plan::Limit::WindowTooSmall));
        assert!(!no_room.recommend_auto);
        assert_eq!(no_room.manual, None);
        let no_cap = rebar_advice(Some((8192, "FB_SIZE_MIB")), None, 0, None, None, &[], false);
        assert_eq!(no_cap.can_rebar, Some(false));
        assert_eq!(no_cap.recommend_auto, false);
        assert_eq!(no_cap.manual, None);
        let unknown = rebar_advice(None, None, 0xc000_0000, None, None, &[], false);
        assert_eq!(unknown.needs_rebar, None);
        assert_eq!(unknown.can_rebar, None);
        assert!(!unknown.recommend_auto);
    }

    #[test]
    fn guid_text_formats_windows_guid_bytes_like_powershell() {
        let disk2 = [
            0x62, 0x30, 0x16, 0x85, 0xd8, 0x94, 0xed, 0x11, 0x9b, 0x57, 0x80, 0x45, 0xdd, 0x06,
            0x20, 0xa1,
        ];
        assert_eq!(
            guid_text(&disk2).as_deref(),
            Some("85163062-94d8-11ed-9b57-8045dd0620a1")
        );
        assert_eq!(guid_text(&[0u8; 16]), None);
        assert_eq!(guid_text(&[1u8; 15]), None);
    }

    #[test]
    fn parse_drive_layout_decodes_gpt_disk_and_partition_guids() {
        let mut b = vec![0u8; 48 + 2 * 144];
        b[0..4].copy_from_slice(&1u32.to_le_bytes()); // PARTITION_STYLE_GPT
        b[4..8].copy_from_slice(&2u32.to_le_bytes());
        // DiskId 85163062-94d8-11ed-9b57-8045dd0620a1
        b[8..24].copy_from_slice(&[
            0x62, 0x30, 0x16, 0x85, 0xd8, 0x94, 0xed, 0x11, 0x9b, 0x57, 0x80, 0x45, 0xdd, 0x06,
            0x20, 0xa1,
        ]);
        // Partition 1: ESP GUID 288b90c1-26d8-4bc0-bb96-9cc03997723e
        let p0 = 48;
        b[p0..p0 + 4].copy_from_slice(&1u32.to_le_bytes());
        b[p0 + 8..p0 + 16].copy_from_slice(&(1_048_576i64).to_le_bytes());
        b[p0 + 16..p0 + 24].copy_from_slice(&(104_857_600i64).to_le_bytes());
        b[p0 + 24..p0 + 28].copy_from_slice(&1u32.to_le_bytes());
        b[p0 + 48..p0 + 64].copy_from_slice(&[
            0xc1, 0x90, 0x8b, 0x28, 0xd8, 0x26, 0xc0, 0x4b, 0xbb, 0x96, 0x9c, 0xc0, 0x39, 0x97,
            0x72, 0x3e,
        ]);
        // Partition 3: C: GUID 2136fb28-e8b2-4fd1-bfd0-aa20ec260e98
        let p1 = 48 + 144;
        b[p1..p1 + 4].copy_from_slice(&1u32.to_le_bytes());
        b[p1 + 8..p1 + 16].copy_from_slice(&(122_683_392i64).to_le_bytes());
        b[p1 + 16..p1 + 24].copy_from_slice(&(498_871_009_280i64).to_le_bytes());
        b[p1 + 24..p1 + 28].copy_from_slice(&3u32.to_le_bytes());
        b[p1 + 48..p1 + 64].copy_from_slice(&[
            0x28, 0xfb, 0x36, 0x21, 0xb2, 0xe8, 0xd1, 0x4f, 0xbf, 0xd0, 0xaa, 0x20, 0xec, 0x26,
            0x0e, 0x98,
        ]);
        let l = parse_drive_layout(&b).expect("layout");
        assert_eq!(l.style, Some(1));
        assert_eq!(
            l.disk_guid.as_deref(),
            Some("85163062-94d8-11ed-9b57-8045dd0620a1")
        );
        assert_eq!(l.mbr_sig, None);
        assert_eq!(l.parts.len(), 2);
        assert_eq!(l.parts[0].number, 1);
        assert_eq!(l.parts[0].start, 1_048_576);
        assert_eq!(l.parts[0].len, 104_857_600);
        assert_eq!(
            l.parts[0].guid.as_deref(),
            Some("288b90c1-26d8-4bc0-bb96-9cc03997723e")
        );
        assert_eq!(l.parts[1].number, 3);
        assert_eq!(
            l.parts[1].guid.as_deref(),
            Some("2136fb28-e8b2-4fd1-bfd0-aa20ec260e98")
        );
        assert!(parse_drive_layout(&b[..47]).is_none());
        // A truncated buffer keeps only the entries it actually holds.
        assert_eq!(parse_drive_layout(&b[..48 + 144]).unwrap().parts.len(), 1);
    }

    #[test]
    fn parse_drive_layout_decodes_mbr_signature_without_partition_guid() {
        let mut b = vec![0u8; 48 + 144];
        b[0..4].copy_from_slice(&0u32.to_le_bytes()); // PARTITION_STYLE_MBR
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..12].copy_from_slice(&0x1a2b_3c4du32.to_le_bytes());
        b[48..52].copy_from_slice(&0u32.to_le_bytes());
        b[48 + 8..48 + 16].copy_from_slice(&32_256i64.to_le_bytes());
        b[48 + 16..48 + 24].copy_from_slice(&(2_048_000i64).to_le_bytes());
        b[48 + 24..48 + 28].copy_from_slice(&1u32.to_le_bytes());
        let l = parse_drive_layout(&b).expect("layout");
        assert_eq!(l.style, Some(0));
        assert_eq!(l.disk_guid, None);
        assert_eq!(l.mbr_sig, Some(0x1a2b_3c4d));
        assert_eq!(l.parts.len(), 1);
        assert_eq!(l.parts[0].number, 1);
        assert_eq!(l.parts[0].guid, None);
        assert_eq!(IOCTL_DISK_GET_DRIVE_LAYOUT_EX, 0x0007_0050);
    }

    #[test]
    fn family_verdict_splits_turing_tu10x_and_tu11x_at_1f80() {
        assert_eq!(family_verdict_by_devid(0x1e02), ("tu10x (Turing)", true));
        assert_eq!(family_verdict_by_devid(0x1f80), ("tu10x (Turing)", true));
        assert_eq!(
            family_verdict_by_devid(0x1f81),
            ("tu11x (Turing TU116/117)", true)
        );
        assert_eq!(
            family_verdict_by_devid(0x1f95),
            ("tu11x (Turing TU116/117)", true)
        );
        assert_eq!(
            family_verdict_by_devid(0x1fff),
            ("tu11x (Turing TU116/117)", true)
        );
        assert_eq!(
            family_verdict_by_devid(0x2182),
            ("tu11x (Turing TU116/117)", true)
        );
        assert_eq!(
            family_verdict_by_devid(0x21c4),
            ("tu11x (Turing TU116/117)", true)
        );
        assert_eq!(
            family_verdict_by_devid(0x21d1),
            ("tu11x (Turing TU116/117)", true)
        );
        assert!(!family_verdict_by_devid(0x1e01).1);
        assert!(!family_verdict_by_devid(0x21d2).1);
    }

    #[test]
    fn cm_power_data_decodes_device_manager_power_data() {
        // Screenshot layout: caps 0x19 = D0|D3|wake-from-D0; S0->D0,
        // S1/S2 unspecified, S3/S4/S5 -> D3.
        let mut b = [0u8; 56];
        b[0..4].copy_from_slice(&56u32.to_le_bytes());
        b[4..8].copy_from_slice(&1u32.to_le_bytes()); // most recent D0
        b[8..12].copy_from_slice(&0x19u32.to_le_bytes());
        for (i, v) in [0u32, 1, 0, 0, 4, 4, 4].iter().enumerate() {
            let off = 24 + i * 4;
            b[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }
        let pd = decode_cm_power_data(&b).expect("decode");
        assert_eq!(pd.size, 56);
        assert_eq!(pd.capabilities, 0x19);
        assert_eq!(pd.mapping, [0, 1, 0, 0, 4, 4, 4]);
        assert_eq!(pd.deepest_wake, 0);
        assert_eq!(
            pd_caps_summary(pd.capabilities),
            "PDCAP_D0_SUPPORTED,PDCAP_D3_SUPPORTED,PDCAP_WAKE_FROM_D0_SUPPORTED"
        );
        let map = pd_mapping_summary(&pd);
        assert_eq!(
            map,
            "S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3"
        );
        assert!(decode_cm_power_data(&b[..52]).is_none());
        let mut bad = b;
        bad[0..4].copy_from_slice(&48u32.to_le_bytes());
        assert!(decode_cm_power_data(&bad).is_none());
    }

    #[test]
    fn topology_decodes_clean_tu102_and_cross_checks() {
        let boot0 = 0x1620_00a1;
        let mut regs: Vec<(u32, u32)> = vec![
            (0x0000_0000, boot0),
            (GR_TOPO_UNITS, 0x0b06_0006), // gpc=6 rop=6 fbio=11 byte1=0
            (PTOP_SCAL_NUM_GPCS, 6),
            (PTOP_SCAL_TPC_GPC, 6),
            (TURING_STATUS_OPT_GPC, 0),
            (TURING_OPT_GPC_DISABLE, 0),
            (TURING_OPT_GPC_DEFECTIVE, 0),
            (RING_ENUM_GPC, 6),
            (RING_ENUM_FBP, 11),
            (RING_ENUM_LTC, 16),
            (RING_ENUM_SYS, 0x0010_0001),
            (RING_GLOBAL_CTL, 0),
            (RING_COMMAND, 0),
            (RING_START_RESULTS, 1),
            (RING_INTERRUPT_STATUS0, 0),
            (RING_INTERRUPT_STATUS1, 0),
            (RING_PRIV_LEVEL_MASK, 0xffff_ff8f),
            (RING_RESET_PLM, 0xffff_ff8f),
            (RING_DEBUG, 0),
        ];
        for g in 0..6u32 {
            regs.push((GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE * g, 0x0004_0006));
            regs.push((GR_GPC_RED_SWITCH_BASE + GR_GPC_UNIT_STRIDE * g, 0x0000_0220));
            regs.push((GR_GPC_MYINDEX_BASE + GR_GPC_UNIT_STRIDE * g, g));
            regs.push((TURING_STATUS_OPT_TPC_GPC0 + 4 * g, 0));
        }
        let rd = |off: u32| {
            regs.iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        let rep = analyze_topology(&rd, boot0, "turing");
        assert_eq!(rep.gr_gpc_count, Some(6));
        assert_eq!(rep.gr_rop_partitions, Some(6));
        assert_eq!(rep.gr_fbio_slots, Some(11));
        assert_eq!(rep.gr_byte1, Some(0));
        assert_eq!(rep.expected_active_gpc, Some(6));
        assert_eq!(rep.gr_tpc_sum, Some(36));
        assert_eq!(rep.status_active_tpcs, Some(36));
        assert_eq!(rep.ring.enum_gpc, 6);
        assert_eq!(rep.gr_units[0].power_gpc, Some(true));
        assert_eq!(rep.gr_units[0].enable_gpc, Some(true));
        assert_eq!(rep.gr_units[0].pause_gpc, Some(false));
        assert_eq!(rep.gr_units[0].myindex_raw, 0);
        assert!(rep.warnings.is_empty(), "unexpected warnings: {:?}", rep.warnings);
        print_topology_diag(&rd, "turing");
    }

    #[test]
    fn topology_flags_tu102_t10_gpc_count_conflict() {
        // Mirror the T10 adjudication shape: fuse GPC0 disabled in the raw
        // OPT word, STATUS_OPT_GPC cleared (expected active 6), while GR
        // gpc_count and RING_ENUM_GPC stay at 5 and GR unit GPC0 is zero.
        let boot0 = 0x1620_00a1;
        let mut regs: Vec<(u32, u32)> = vec![
            (0x0000_0000, boot0),
            (GR_TOPO_UNITS, 0x0b06_0005), // gpc=5 rop=6 fbio=11
            (PTOP_SCAL_NUM_GPCS, 6),
            (PTOP_SCAL_TPC_GPC, 6),
            (TURING_STATUS_OPT_GPC, 0), // cleared -> active expected = 6
            (TURING_OPT_GPC_DISABLE, 1), // raw fuse GPC0 disable
            (TURING_OPT_GPC_DEFECTIVE, 0),
            (RING_ENUM_GPC, 5),
            (RING_ENUM_FBP, 11),
            (RING_ENUM_LTC, 16),
            (RING_ENUM_SYS, 0x0010_0001),
            (RING_GLOBAL_CTL, 0),
            (RING_COMMAND, 0),
            (RING_START_RESULTS, 1),
            (RING_INTERRUPT_STATUS0, 0),
            (RING_INTERRUPT_STATUS1, 0),
            (RING_PRIV_LEVEL_MASK, 0xffff_ff8f),
            (RING_RESET_PLM, 0xffff_ff8f),
            (RING_DEBUG, 0),
            (GR_GPC_UNIT_BASE, 0x0004_0000), // GPC0 TPC_COUNT=0
            (GR_GPC_RED_SWITCH_BASE, 0), // GPC0 window not powered/enabled
            (GR_GPC_MYINDEX_BASE, 0),
            (TURING_STATUS_OPT_TPC_GPC0, 0x3f), // GPC0 all TPC off
        ];
        for g in 1..6u32 {
            regs.push((GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE * g, 0x0004_0006));
            regs.push((GR_GPC_RED_SWITCH_BASE + GR_GPC_UNIT_STRIDE * g, 0x0000_0220));
            regs.push((GR_GPC_MYINDEX_BASE + GR_GPC_UNIT_STRIDE * g, g));
            regs.push((TURING_STATUS_OPT_TPC_GPC0 + 4 * g, 0));
        }
        let rd = |off: u32| {
            regs.iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        let rep = analyze_topology(&rd, boot0, "turing");
        assert_eq!(rep.gr_gpc_count, Some(5));
        assert_eq!(rep.expected_active_gpc, Some(6));
        assert_eq!(rep.opt_gpc_disable_raw, 1);
        assert_eq!(rep.gr_tpc_sum, Some(30));
        assert_eq!(rep.status_active_tpcs, Some(30));
        let has = |needle: &str| rep.warnings.iter().any(|w| w.contains(needle));
        assert!(has("GR gpc_count=5 != PTOP full-die GPC count (0x22430)=6"));
        assert!(has("GR gpc_count=5 != STATUS_OPT_GPC active GPC count=6/6"));
        assert!(has("RING_ENUM_GPC (0x120078)=5 != STATUS_OPT_GPC active GPC count=6/6"));
        assert!(has("GR unit GPC0 TPC_COUNT=0"));
        assert!(has("GPC0 RED_SWITCH"));
        assert!(has("POWER_GPC=0 ENABLE_GPC=0"));
        assert_eq!(rep.gr_units[0].power_gpc, Some(false));
        assert_eq!(rep.gr_units[0].enable_gpc, Some(false));
        assert_eq!(rep.gr_units[1].power_gpc, Some(true));
        assert!(rep
            .notes
            .iter()
            .any(|n| n.contains("GR gpc_count=5 and RING_ENUM_GPC=5 agree")));
        print_topology_diag(&rd, "turing");
    }

    #[test]
    fn topology_tu102_t10_dense_gr_units_map_active_gpcs() {
        // Sample T10 #1 (2026-12-25): physical GPC4 fused off
        // (STATUS_OPT_GPC=0x10), active GPCs 0,1,2,3,5. The five GR unit
        // windows are dense 0..4 and nvdriver resolves them through the
        // active mask to physical 0,1,2,3,5 (TPC counts 5,5,6,6,6 = 28).
        // Active cuts: GPC0.TPC3 defect + GPC1.TPC0 OFF. Unit5 must not be
        // scanned (past RING_ENUM_GPC -> FLOORSWEPT), and PTOP's full-die 6
        // is expected, not a conflict.
        let boot0 = 0x1620_00a1;
        let mut regs: Vec<(u32, u32)> = vec![
            (0x0000_0000, boot0),
            (GR_TOPO_UNITS, 0x0804_0005), // gpc=5 rop=4 fbio=8
            (PTOP_SCAL_NUM_GPCS, 6),
            (PTOP_SCAL_TPC_GPC, 6),
            (TURING_STATUS_OPT_GPC, 0x10), // GPC4 whole disabled
            (TURING_OPT_GPC_DISABLE, 0x10),
            (TURING_OPT_GPC_DEFECTIVE, 0),
            (RING_ENUM_GPC, 5),
            (RING_ENUM_FBP, 8),
            (RING_ENUM_LTC, 16),
            (RING_ENUM_SYS, 0x0010_0001),
            (RING_GLOBAL_CTL, 0),
            (RING_COMMAND, 0),
            (RING_START_RESULTS, 1),
            (RING_INTERRUPT_STATUS0, 0),
            (RING_INTERRUPT_STATUS1, 0),
            (RING_PRIV_LEVEL_MASK, 0xffff_ff8f),
            (RING_RESET_PLM, 0xffff_ff8f),
            (RING_DEBUG, 0),
        ];
        // Per-physical-GPC STATUS_OPT_TPC_GPC: GPC0.TPC3 DEF, GPC1.TPC0 OFF.
        regs.push((TURING_STATUS_OPT_TPC_GPC0, 0x08));
        regs.push((TURING_STATUS_OPT_TPC_GPC0 + 4, 0x01));
        regs.push((TURING_STATUS_OPT_TPC_GPC0 + 8, 0));
        regs.push((TURING_STATUS_OPT_TPC_GPC0 + 12, 0));
        regs.push((TURING_STATUS_OPT_TPC_GPC0 + 16, 0x3f)); // GPC4 row all off
        regs.push((TURING_STATUS_OPT_TPC_GPC0 + 20, 0));
        let dense_counts = [5u32, 5, 6, 6, 6];
        for (unit, &count) in dense_counts.iter().enumerate() {
            let u = unit as u32;
            regs.push((
                GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE * u,
                0x0004_0000 | count,
            ));
            regs.push((GR_GPC_RED_SWITCH_BASE + GR_GPC_UNIT_STRIDE * u, 0x0000_0220));
            regs.push((
                GR_GPC_MYINDEX_BASE + GR_GPC_UNIT_STRIDE * u,
                [0u32, 1, 2, 3, 5][unit],
            ));
        }
        regs.push((
            GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE * 5,
            0xbadf_2025, // unit beyond active count: FLOORSWEPT, must not be read
        ));
        let rd = |off: u32| {
            regs.iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        let rep = analyze_topology(&rd, boot0, "turing");
        assert_eq!(rep.opt_gpc_disable_addr, Some(0x0002_1350));
        assert_eq!(rep.opt_gpc_defective_addr, Some(0x0002_15c4));
        assert_eq!(rep.opt_gpc_disable_raw, 0x10);
        assert_eq!(rep.status_active_mask, Some(0x2f));
        assert_eq!(rep.expected_active_gpc, Some(5));
        assert_eq!(rep.gr_units.len(), 5, "unit5 past active count must be skipped");
        assert_eq!(
            rep.gr_units.iter().map(|u| u.gpc).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 5]
        );
        assert_eq!(rep.gr_tpc_sum, Some(28));
        assert_eq!(rep.status_active_tpcs, Some(28));
        assert!(rep.warnings.is_empty(), "unexpected warnings: {:?}", rep.warnings);
        assert!(rep.notes.iter().any(|n| n.contains(
            "GR_GPC_WINDOW units are dense over active GPCs (0..5)"
        ) && n.contains("active_mask=0x2f")
            && n.contains("unit4->GPC5")));
        assert!(rep.notes.iter().any(|n| n.contains(
            "GR gpc_count=5 matches STATUS_OPT_GPC active GPC count=5/6"
        )));
        print_topology_diag(&rd, "turing");
    }

    #[test]
    fn topology_tu102_t10_gpc0_disabled_maps_units_1_to_5() {
        // Sample T10 #3: GPC0 whole disabled (mask 0x01), active physical
        // GPCs 1..5; active OFF cuts GPC1.TPC0 + GPC2.TPC0 -> 5,5,6,6,6.
        let boot0 = 0x1620_00a1;
        let mut regs: Vec<(u32, u32)> = vec![
            (0x0000_0000, boot0),
            (GR_TOPO_UNITS, 0x0804_0005),
            (PTOP_SCAL_NUM_GPCS, 6),
            (PTOP_SCAL_TPC_GPC, 6),
            (TURING_STATUS_OPT_GPC, 0x01),
            (TURING_OPT_GPC_DISABLE, 0x01),
            (TURING_OPT_GPC_DEFECTIVE, 0),
            (RING_ENUM_GPC, 5),
            (RING_ENUM_FBP, 8),
            (RING_ENUM_LTC, 16),
            (RING_ENUM_SYS, 0x0010_0001),
            (RING_GLOBAL_CTL, 0),
            (RING_COMMAND, 0),
            (RING_START_RESULTS, 1),
            (RING_INTERRUPT_STATUS0, 0),
            (RING_INTERRUPT_STATUS1, 0),
            (RING_PRIV_LEVEL_MASK, 0xffff_ff8f),
            (RING_RESET_PLM, 0xffff_ff8f),
            (RING_DEBUG, 0),
        ];
        regs.push((TURING_STATUS_OPT_TPC_GPC0, 0x3f)); // GPC0 row all off
        regs.push((TURING_STATUS_OPT_TPC_GPC0 + 4, 0x01)); // GPC1.TPC0 OFF
        regs.push((TURING_STATUS_OPT_TPC_GPC0 + 8, 0x01)); // GPC2.TPC0 OFF
        regs.push((TURING_STATUS_OPT_TPC_GPC0 + 12, 0));
        regs.push((TURING_STATUS_OPT_TPC_GPC0 + 16, 0));
        regs.push((TURING_STATUS_OPT_TPC_GPC0 + 20, 0));
        for (unit, &count) in [5u32, 5, 6, 6, 6].iter().enumerate() {
            let u = unit as u32;
            regs.push((
                GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE * u,
                0x0004_0000 | count,
            ));
            regs.push((GR_GPC_RED_SWITCH_BASE + GR_GPC_UNIT_STRIDE * u, 0x0000_0220));
            regs.push((
                GR_GPC_MYINDEX_BASE + GR_GPC_UNIT_STRIDE * u,
                [1u32, 2, 3, 4, 5][unit],
            ));
        }
        let rd = |off: u32| {
            regs.iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        let rep = analyze_topology(&rd, boot0, "turing");
        assert_eq!(rep.gr_units.len(), 5);
        assert_eq!(
            rep.gr_units.iter().map(|u| u.gpc).collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5]
        );
        assert_eq!(rep.gr_tpc_sum, Some(28));
        assert_eq!(rep.status_active_tpcs, Some(28));
        assert!(rep.warnings.is_empty(), "unexpected warnings: {:?}", rep.warnings);
        assert!(rep.notes.iter().any(|n| n.contains(
            "GR_GPC_WINDOW units are dense over active GPCs (0..5)"
        ) && n.contains("unit0->GPC1")
            && n.contains("unit4->GPC5")));
        print_topology_diag(&rd, "turing");
    }

    #[test]
    fn topology_ga104_2487_dense_gr_units_map_to_gpc2_through_5() {
        let boot0 = ga104_2487_topology_rd(0);
        let (family, _) = family_of(boot0).unwrap();
        assert_eq!(family, "ampere");
        let rep = analyze_topology(&ga104_2487_topology_rd, boot0, family);
        assert_eq!(rep.ptop_gpc, Some(6));
        assert_eq!(rep.gr_gpc_count, Some(4));
        assert_eq!(rep.ring.enum_gpc, 4);
        assert_eq!(rep.status_disabled_mask, Some(0x03));
        assert_eq!(rep.status_active_mask, Some(0x3c));
        assert_eq!(rep.status_ignored_bits, Some(0x40));
        assert_eq!(rep.expected_active_gpc, Some(4));
        assert_eq!(rep.gr_unit_stride, 0x8000);
        let units: Vec<_> = rep
            .gr_units
            .iter()
            .map(|u| (u.unit, u.gpc, u.tpc_count))
            .collect();
        assert_eq!(
            units,
            [(0, 2, Some(3)), (1, 3, Some(3)), (2, 4, Some(4)), (3, 5, Some(4))]
        );
        assert_eq!(rep.gr_tpc_sum, Some(14));
        assert_eq!(rep.status_active_tpcs, Some(14));
        assert!(!rep.status_active_tpcs_partial);
        assert!(rep.warnings.is_empty(), "unexpected warnings: {:?}", rep.warnings);
    }

    #[test]
    fn topology_hopper_gh100_uses_10000_physical_slot_stride() {
        // H200 2026-12-28: Hopper GR_GPC_WINDOW windows are physical-slot
        // indexed with 0x10000 stride (dense 0x8000 reads garbage on odd
        // units). Active TPCs sum 66/72 = H200 132 SM.
        let boot0 = 0x1800_00a1;
        let mut regs: Vec<(u32, u32)> = vec![
            (0x0000_0000, boot0),
            (GR_TOPO_UNITS, 0x180c_0008),
            (PTOP_SCAL_NUM_GPCS, 8),
            (PTOP_SCAL_TPC_GPC, 9),
            (AMPADA_STATUS_OPT_GPC, 0),
            (RING_ENUM_GPC, 8),
            (RING_ENUM_FBP, 12),
            (RING_ENUM_LTC, 24),
            (RING_ENUM_SYS, 0x0010_0401),
            (RING_START_RESULTS, 1),
        ];
        let active_per_gpc = [9u32, 8, 8, 8, 8, 9, 8, 8];
        for (g, &active) in active_per_gpc.iter().enumerate() {
            let g = g as u32;
            regs.push((TPC_STATUS_BASE + 4 * g, if active == 9 { 0 } else { 1 }));
            regs.push((
                GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE_PHYSICAL * g,
                0x0004_0000 | active,
            ));
            regs.push((
                GR_GPC_RED_SWITCH_BASE + GR_GPC_UNIT_STRIDE_PHYSICAL * g,
                0x0000_0220,
            ));
            regs.push((GR_GPC_MYINDEX_BASE + GR_GPC_UNIT_STRIDE_PHYSICAL * g, g));
        }
        // Garbage at the aliased dense odd-slot stride must not be read.
        for g in [1u32, 3, 5, 7] {
            regs.push((GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE * g, 0xbadf_5040));
        }
        let rd = |off: u32| {
            regs.iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        let rep = analyze_topology(&rd, boot0, "hopper");
        assert_eq!(rep.gr_unit_stride, GR_GPC_UNIT_STRIDE_PHYSICAL);
        assert_eq!(rep.gr_units.len(), 8);
        assert_eq!(
            rep.gr_units.iter().map(|u| u.unit).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 5, 6, 7]
        );
        assert_eq!(
            rep.gr_units.iter().map(|u| u.gpc).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 5, 6, 7]
        );
        assert_eq!(
            rep.gr_units.iter().map(|u| u.tpc_count.unwrap()).collect::<Vec<_>>(),
            active_per_gpc.to_vec()
        );
        assert_eq!(rep.gr_tpc_sum, Some(66));
        assert_eq!(rep.status_active_tpcs, Some(66));
        assert!(rep.warnings.is_empty(), "unexpected warnings: {:?}", rep.warnings);
        assert!(!rep.notes.iter().any(|n| n.contains("dense over active GPCs")));
        print_topology_diag(&rd, "hopper");
    }

    #[test]
    fn topology_blackwell_gb20x_full_die_uses_10000_dense_stride() {
        // Full-die GB203 (RTX 5080 full scan): 7 active GPCs x 6 TPC =
        // 42 TPC / 84 SM; dense slots 0..6 equal physical GPC0..6 when
        // active_mask is full. The old 0x8000 sweep aliased odd slots and
        // produced a false sum=36 vs STATUS 42.
        let boot0 = 0x1b30_00a1; // GB203 die 0x1b3 (die table)
        let mut regs: Vec<(u32, u32)> = vec![
            (0x0000_0000, boot0),
            (GR_TOPO_UNITS, 0x0804_0007),
            (PTOP_SCAL_NUM_GPCS, 7),
            (PTOP_SCAL_TPC_GPC, 6),
            (AMPADA_STATUS_OPT_GPC, 0),
            (RING_ENUM_GPC, 7),
            (RING_ENUM_FBP, 8),
            (RING_ENUM_LTC, 16),
            (RING_ENUM_SYS, 0x0010_0401),
            (RING_START_RESULTS, 1),
        ];
        for g in 0..7u32 {
            regs.push((TPC_STATUS_BASE + 4 * g, 0));
            regs.push((
                GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE_PHYSICAL * g,
                0x1444_18c6,
            ));
            regs.push((
                GR_GPC_RED_SWITCH_BASE + GR_GPC_UNIT_STRIDE_PHYSICAL * g,
                0x5209_0aa0,
            ));
            regs.push((
                GR_GPC_MYINDEX_BASE + GR_GPC_UNIT_STRIDE_PHYSICAL * g,
                (g << 8) | g,
            ));
        }
        // Garbage at the aliased dense odd-slot stride must not be read.
        for (g, raw) in [(1u32, 0x23u32), (3, 0x24), (5, 0x25)] {
            regs.push((GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE * g, raw));
        }
        let rd = |off: u32| {
            regs.iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        let rep = analyze_topology(&rd, boot0, "blackwell-gb2");
        assert_eq!(rep.gr_unit_stride, GR_GPC_UNIT_STRIDE_PHYSICAL);
        assert_eq!(rep.gr_units.len(), 7);
        assert_eq!(
            rep.gr_units.iter().map(|u| u.unit).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 5, 6]
        );
        assert_eq!(
            rep.gr_units.iter().map(|u| u.gpc).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 5, 6]
        );
        assert_eq!(
            rep.gr_units.iter().map(|u| u.addr).collect::<Vec<_>>(),
            (0..7u32)
                .map(|g| GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE_PHYSICAL * g)
                .collect::<Vec<_>>()
        );
        assert!(rep.gr_units.iter().all(|u| u.tpc_count == Some(6)));
        assert_eq!(rep.gr_tpc_sum, Some(42));
        assert_eq!(rep.status_active_tpcs, Some(42));
        assert!(rep.warnings.is_empty(), "unexpected warnings: {:?}", rep.warnings);
        assert!(!rep.notes.iter().any(|n| n.contains("dense over active GPCs")));
        print_topology_diag(&rd, "blackwell-gb2");
    }

    #[test]
    fn topology_blackwell_gb20x_5070ti_dense_active_slots_map_gpc1_to_6() {
        // Issue #237 comment 8155470735: 5070 Ti (PMC_BOOT_0=0x1b3000a1),
        // STATUS_OPT_GPC=0x0f81 -> active_mask=0x7e (GPC0 disabled).
        // GR_GPC_WINDOW slots 0..5 are dense GPC1..6 at 0x10000 stride
        // (tpc 5,6,6,6,6,6); slot6 is floorswept. Old physical mapping
        // flagged GPC6 unreadable and mismatched GPC0/GPC1.
        let boot0 = 0x1b30_00a1;
        let mut regs: Vec<(u32, u32)> = vec![
            (0x0000_0000, boot0),
            (GR_TOPO_UNITS, 0x0804_0006),
            (PTOP_SCAL_NUM_GPCS, 7),
            (PTOP_SCAL_TPC_GPC, 6),
            (AMPADA_STATUS_OPT_GPC, 0x0000_0f81),
            (RING_ENUM_GPC, 6),
            (RING_ENUM_FBP, 8),
            (RING_ENUM_LTC, 16),
            (RING_ENUM_SYS, 0x0010_0401),
            (RING_START_RESULTS, 1),
            (TPC_STATUS_BASE, 0xff),
            (TPC_STATUS_BASE + 4, 0xc1),
            (TPC_STATUS_BASE + 8, 0xc0),
            (TPC_STATUS_BASE + 12, 0xc0),
            (TPC_STATUS_BASE + 16, 0xc0),
            (TPC_STATUS_BASE + 20, 0xc0),
            (TPC_STATUS_BASE + 24, 0xc0),
            (GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE_PHYSICAL * 6, 0xbadf_2026),
        ];
        let tpc_by_slot = [5u32, 6, 6, 6, 6, 6];
        for (slot, &tpc) in tpc_by_slot.iter().enumerate() {
            let slot = slot as u32;
            regs.push((
                GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE_PHYSICAL * slot,
                0x1444_1800 | tpc,
            ));
            regs.push((
                GR_GPC_RED_SWITCH_BASE + GR_GPC_UNIT_STRIDE_PHYSICAL * slot,
                0x5209_0aa0,
            ));
            regs.push((
                GR_GPC_MYINDEX_BASE + GR_GPC_UNIT_STRIDE_PHYSICAL * slot,
                (slot << 8) | slot,
            ));
        }
        let rd = |off: u32| {
            regs.iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        let rep = analyze_topology(&rd, boot0, "blackwell-gb2");
        assert_eq!(rep.gr_unit_stride, GR_GPC_UNIT_STRIDE_PHYSICAL);
        assert_eq!(rep.gr_units.len(), 6);
        assert_eq!(
            rep.gr_units.iter().map(|u| u.unit).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 5]
        );
        assert_eq!(
            rep.gr_units.iter().map(|u| u.gpc).collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5, 6]
        );
        assert_eq!(
            rep.gr_units.iter().map(|u| u.tpc_count.unwrap()).collect::<Vec<_>>(),
            vec![5, 6, 6, 6, 6, 6]
        );
        assert_eq!(rep.gr_tpc_sum, Some(35));
        assert_eq!(rep.status_active_tpcs, Some(35));
        assert!(rep.warnings.is_empty(), "unexpected warnings: {:?}", rep.warnings);
        assert!(rep
            .notes
            .iter()
            .any(|n| n.contains("dense over active GPCs (0..6)")
                && n.contains("active_mask=0x7e")
                && n.contains("unit0->GPC1")));
        print_topology_diag(&rd, "blackwell-gb2");
    }

    #[test]
    fn topology_ampere_tpc_comparison_checks_each_gpc() {
        // 只模拟拓扑比较所需的字段，STATUS 按物理 GPC 编号，GR 按活动单元编号。
        let analyze = |boot0, disabled: u32, status: &[u32], units: &[u32]| {
            let die = die_by_boot0(boot0).unwrap();
            let mut regs = std::collections::HashMap::from([
                (PTOP_SCAL_NUM_GPCS, status.len() as u32),
                (PTOP_SCAL_TPC_GPC, die.widths[0] as u32),
                (GR_TOPO_UNITS, units.len() as u32),
                (AMPADA_STATUS_OPT_GPC, disabled),
                (OPT_GPC_DISABLE, disabled & ((1 << status.len()) - 1)),
                (OPT_GPC_DEFECTIVE, 0),
                (RING_ENUM_GPC, units.len() as u32),
                (RING_START_RESULTS, 1),
                (RING_COMMAND, 0),
                (RING_INTERRUPT_STATUS0, 0),
                (RING_INTERRUPT_STATUS1, 0),
                (RING_GLOBAL_CTL, 0),
                (RING_DEBUG, 0),
                (RING_ENUM_LTC, 0),
                (RING_ENUM_SYS, 0),
                (RING_ENUM_FBP, 0),
                (RING_RESET_PLM, 0),
                (RING_PRIV_LEVEL_MASK, 0),
            ]);
            for i in 0..GPC_RS_MAP_COUNT {
                regs.insert(GPC_RS_MAP_BASE + 4 * i as u32, 0);
            }
            for (gpc, &word) in status.iter().enumerate() {
                if disabled & (1 << gpc) == 0 {
                    regs.insert(TPC_STATUS_BASE + 4 * gpc as u32, word);
                }
            }
            for (unit, &count) in units.iter().enumerate() {
                let offset = GR_GPC_UNIT_STRIDE * unit as u32;
                regs.insert(GR_GPC_UNIT_BASE + offset, count);
                regs.insert(GR_GPC_RED_SWITCH_BASE + offset, 0x0a20);
                regs.insert(GR_GPC_MYINDEX_BASE + offset, unit as u32 * 0x101);
            }
            let rd = |off| {
                *regs
                    .get(&off)
                    .unwrap_or_else(|| panic!("unexpected read {off:#x}"))
            };
            analyze_topology(&rd, boot0, "ampere")
        };

        // #482 GA104 的 14 个 TPC 分布一致。模拟互换、总数变化及两种缺失读数。
        let status = [0x3f, 0x3f, 0x31, 0x31, 0x30, 0x30];
        let ga104 = |units: &[u32]| analyze(0xb740_00a1, 0x43, &status, units);
        let original = ga104(&[3, 3, 4, 4]);
        assert_eq!(original.gr_tpc_sum, Some(14));
        assert_eq!(original.gr_tpc_comparison(), "MATCH");
        let swapped = ga104(&[4, 3, 3, 4]);
        assert_eq!(swapped.gr_tpc_comparison(), "SUM MATCH, PER-GPC MISMATCH");
        assert_eq!(ga104(&[4, 3, 4, 4]).gr_tpc_comparison(), "MISMATCH");
        assert_eq!(ga104(&[4, 3, 3, u32::MAX]).gr_tpc_comparison(), "SKIPPED");
        let partial = [0x3f, 0x3f, 0x31, 0x31, 0x30, 0xbadf_5040];
        let rep = analyze(0xb740_00a1, 0x43, &partial, &[4, 3, 3, 4]);
        assert_eq!(rep.gr_tpc_comparison(), "SKIPPED");

        // #421 GA102 的两个差值相抵，总数均为 34。
        let status = [0x3f, 1, 0, 0, 0, 8, 0];
        let rep = analyze(0xb720_00a1, 1, &status, &[5, 5, 6, 6, 6, 6]);
        assert_eq!(rep.gr_tpc_sum, Some(34));
        assert_eq!(rep.status_active_tpcs, Some(34));
        assert_eq!(rep.gr_tpc_comparison(), "SUM MATCH, PER-GPC MISMATCH");
    }

    #[test]
    fn topology_gpc_window_buckets_badf_fields() {
        let boot0 = 0x1620_00a1;
        let mut regs: Vec<(u32, u32)> = vec![
            (0x0000_0000, boot0),
            (GR_TOPO_UNITS, 0x0b06_0006),
            (PTOP_SCAL_NUM_GPCS, 6),
            (PTOP_SCAL_TPC_GPC, 6),
            (TURING_STATUS_OPT_GPC, 0),
            (TURING_OPT_GPC_DISABLE, 0),
            (TURING_OPT_GPC_DEFECTIVE, 0),
            (RING_ENUM_GPC, 6),
            (RING_START_RESULTS, 1),
            (GR_GPC_RED_SWITCH_BASE, 0xbadf_5040),
            (GR_GPC_MYINDEX_BASE, 0xffff_ffff),
        ];
        for g in 0..6u32 {
            regs.push((GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE * g, 0x0004_0006));
            regs.push((TURING_STATUS_OPT_TPC_GPC0 + 4 * g, 0));
            if g != 0 {
                regs.push((GR_GPC_RED_SWITCH_BASE + GR_GPC_UNIT_STRIDE * g, 0x0000_0220));
                regs.push((GR_GPC_MYINDEX_BASE + GR_GPC_UNIT_STRIDE * g, g));
            }
        }
        let rd = |off: u32| {
            regs.iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        let rep = analyze_topology(&rd, boot0, "turing");
        assert!(!rep.gr_units[0].red_switch_readable);
        assert!(!rep.gr_units[0].myindex_readable);
        assert!(rep.gr_units[1].red_switch_readable);
        assert_eq!(rep.gr_tpc_comparison(), "MATCH");
        let has = |needle: &str| rep.warnings.iter().any(|w| w.contains(needle));
        assert!(has("GPC0 RED_SWITCH 0x00502614 unreadable [PRIV_VIOLATION]"));
        assert!(has("GPC0 MYINDEX/GPCID 0x00502618 unreadable [ALL_ONES_UNREADABLE]"));
        print_topology_diag(&rd, "turing");
    }

    #[test]
    fn topology_unknown_die_uses_ptop_and_badf_renders_safely() {
        let boot0 = 0x1230_00a1;
        let mut regs: Vec<(u32, u32)> = vec![
            (0x0000_0000, boot0),
            (GR_TOPO_UNITS, 0x0805_0004),
            (PTOP_SCAL_NUM_GPCS, 4),
            (PTOP_SCAL_TPC_GPC, 5),
            (RING_ENUM_GPC, 4),
            (RING_START_RESULTS, 1),
        ];
        for g in 0..4u32 {
            regs.push((GR_GPC_UNIT_BASE + GR_GPC_UNIT_STRIDE * g, 0x0004_0005));
            regs.push((GR_GPC_RED_SWITCH_BASE + GR_GPC_UNIT_STRIDE * g, 0x0000_0220));
            regs.push((GR_GPC_MYINDEX_BASE + GR_GPC_UNIT_STRIDE * g, g));
        }
        let rd = |off: u32| {
            regs.iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        let rep = analyze_topology(&rd, boot0, "unknown");
        let geom = rep.geometry.as_ref().expect("PTOP geometry");
        assert_eq!(geom.source, "PTOP");
        assert_eq!(geom.widths, vec![5, 5, 5, 5]);
        assert_eq!(rep.status_gpc_addr, None);
        assert_eq!(rep.expected_active_gpc, None);
        assert_eq!(rep.gr_tpc_sum, Some(20));
        assert_eq!(rep.status_active_tpcs, None);
        assert!(rep
            .notes
            .iter()
            .any(|n| n.contains("STATUS_OPT_GPC address not mapped")));
        assert!(rep.warnings.is_empty(), "warnings: {:?}", rep.warnings);
        print_topology_diag(&rd, "unknown");

        // All-badf words must bucket instead of decoding nonsense.
        let rd_badf = |_off: u32| 0xbadf_5040u32;
        let rep = analyze_topology(&rd_badf, boot0, "unknown");
        assert!(rep.geometry.is_none());
        assert!(rep.gr_units.is_empty());
        assert_eq!(rep.gr_gpc_count, None);
        assert!(rep.warnings.is_empty(), "warnings: {:?}", rep.warnings);
        print_topology_diag(&rd_badf, "unknown");
    }

    #[test]
    fn topology_ring_decode_helpers_match_hwref_fields() {
        assert_eq!(ring_cmd_name(0), "NO_CMD");
        assert_eq!(ring_cmd_name(1), "START_RING");
        assert_eq!(ring_cmd_name(5), "NO_TAG_ENUMERATE_AND_START_RING");
        assert_eq!(ring_cmd_name(9), "UNKNOWN");
        assert_eq!(ring_bc_grp_name(1), "GPC");
        assert_eq!(ring_bc_grp_name(4), "L2");
        assert_eq!(ring_bc_grp_name(14), "NO_TAG_SYSC");
        assert_eq!(ring_bc_grp_name(15), "UNKNOWN");

        assert_eq!(decode_ring_intr0(0), "faults=none");
        let faults = decode_ring_intr0((1 << 0) | (1 << 2) | (1 << 8) | (1 << 16));
        assert!(faults.contains("RING_START_CONN_FAULT"));
        assert!(faults.contains("OVERFLOW_FAULT"));
        assert!(faults.contains("GBL_WRITE_ERROR_SYS"));
        assert!(faults.contains("GBL_WRITE_ERROR_FBP=0x0001"));

        let dbg0 = decode_ring_debug(0);
        assert!(dbg0.contains("gpc_rs_map_status=0x000 (INVALID)"));
        assert!(dbg0.contains("rs_map_state=0 (INVALID)"));
        assert!(dbg0.contains("rs_map_timeout=0"));
        let dbg = decode_ring_debug(0x005 | (3 << 24) | (2 << 28));
        assert!(dbg.contains("gpc_rs_map_status=0x005"));
        assert!(dbg.contains("rs_map_state=2 (raw)"));
        assert!(dbg.contains("rs_map_timeout=3"));

        let plm = decode_ring_plm_fields(0xffff_ff8f);
        assert!(plm.contains("read_prot=0xf"));
        assert!(plm.contains("write_prot=0x8"));
        assert!(plm.contains("src_en=0xfffff"));

        let map = decode_gpc_rs_map_entry(0x8000_0001);
        assert!(map.contains("smc_en=1"));
        assert!(map.contains("local_cluster=1"));

        assert_eq!(
            decode_gpc_red_switch(0x0000_0220),
            "PAUSE_GPC=0 POWER_GPC=1 ENABLE_GPC=1"
        );
        let rs = decode_gpc_red_switch(0x0000_0a22 | 0x0000_1000);
        assert!(rs.contains("PAUSE_GPC=1"));
        assert!(rs.contains("POWER_GPC=1"));
        assert!(rs.contains("ENABLE_GPC=1"));
        assert!(rs.contains("UNK11=1"));
        assert!(rs.contains("other=0x00001000 raw"));
    }


    #[test]
    fn raw_io_flags_are_standalone_and_need_an_action() {
        // Non-raw-io invocations stay unaffected even with every other flag set.
        assert!(validate_raw_io_flags(
            false, false, false, true, true, true, true, true, true, true, true, true, true, true
        )
        .is_ok());
        // raw-io needs at least one raw write or read.
        assert!(validate_raw_io_flags(
            true, false, false, false, false, false, false, false, false, false, false, false,
            false, false
        )
        .is_err());
        assert!(validate_raw_io_flags(
            true, true, false, false, false, false, false, false, false, false, false, false,
            false, false
        )
        .is_ok());
        assert!(validate_raw_io_flags(
            true, false, true, false, false, false, false, false, false, false, false, false,
            false, false
        )
        .is_ok());
        // Args after has_reads: reapply, cmp40hx_gen3, prom_bit, fuserows,
        // bar1_scan, bar1_scan_write, fuse_window, fuse_json, safeboot, dry,
        // inv_only. Each must be refused with raw-io.
        for idx in 3..14 {
            let mut flags = [false; 14];
            flags[0] = true;
            flags[1] = true;
            flags[idx] = true;
            assert!(
                validate_raw_io_flags(
                    flags[0], flags[1], flags[2], flags[3], flags[4], flags[5], flags[6],
                    flags[7], flags[8], flags[9], flags[10], flags[11], flags[12], flags[13]
                )
                .is_err(),
                "flag {idx} must not combine with --raw-io"
            );
        }
    }

    #[test]
    fn raw_actions_execute_writes_in_order_then_reads_and_verify_readback() {
        let boot0 = 0x1970_00a1u32;
        let regs = std::cell::RefCell::new(vec![(0u32, boot0)]);
        let writes = std::cell::RefCell::new(Vec::<(u32, u32)>::new());
        let rd = |off: u32| {
            regs.borrow()
                .iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        let wr = |off: u32, val: u32| {
            writes.borrow_mut().push((off, val));
            let mut regs = regs.borrow_mut();
            if let Some(e) = regs.iter_mut().find(|(o, _)| *o == off) {
                e.1 = val;
            } else {
                regs.push((off, val));
            }
        };
        let pokes = [(0x820a44u32, 1u32), (0x82083c, 2)];
        let reads = [0x82083cu32, 0x820a44];
        let (rc, lines) = execute_raw_actions(&rd, &wr, boot0, &pokes, &reads, false);
        assert_eq!(rc, 0);
        assert_eq!(*writes.borrow(), vec![(0x820a44, 1), (0x82083c, 2)]);
        assert!(lines.iter().any(|l| l.contains("poke 0x820a44 <- 0x1 -> readback")));
        assert!(lines.iter().any(|l| l.contains("poke 0x82083c <- 0x2 -> readback")));
        assert!(lines.iter().any(|l| l.contains("read 0x82083c = 0x00000002")));
        assert!(lines.iter().any(|l| l.contains("read 0x820a44 = 0x00000001")));
    }

    #[test]
    fn raw_actions_keep_readback_failure_as_error() {
        let boot0 = 0x1970_00a1u32;
        let rd = |off: u32| if off == 0 { boot0 } else { 0 };
        let wr = |_off: u32, _val: u32| {}; // dropped write
        let pokes = [(0x820a44u32, 1u32)];
        let (rc, lines) = execute_raw_actions(&rd, &wr, boot0, &pokes, &[], false);
        assert_eq!(rc, 1);
        assert!(lines.iter().any(|l| l.contains("MISMATCH")));
    }


    #[test]
    fn raw_watch_flags_require_reads_and_stay_read_only_standalone() {
        // Args: raw_watch, raw_io, has_reads, has_pokes, reapply, cmp40hx,
        // prom, fuserows, bar1_scan, bar1_write, fuse_window, fuse_json,
        // safeboot, dry, inv_only
        let base = [false; 15];
        let mut ok = base;
        ok[0] = true;
        ok[2] = true;
        assert!(validate_raw_watch_flags(
            ok[0], ok[1], ok[2], ok[3], ok[4], ok[5], ok[6], ok[7], ok[8], ok[9], ok[10], ok[11],
            ok[12], ok[13], ok[14]
        )
        .is_ok());
        let mut no_read = base;
        no_read[0] = true;
        assert!(!validate_raw_watch_flags(
            no_read[0], no_read[1], no_read[2], no_read[3], no_read[4], no_read[5], no_read[6],
            no_read[7], no_read[8], no_read[9], no_read[10], no_read[11], no_read[12], no_read[13],
            no_read[14]
        )
        .is_ok());
        let mut with_raw_io = ok;
        with_raw_io[1] = true;
        assert!(!validate_raw_watch_flags(
            with_raw_io[0], with_raw_io[1], with_raw_io[2], with_raw_io[3], with_raw_io[4],
            with_raw_io[5], with_raw_io[6], with_raw_io[7], with_raw_io[8], with_raw_io[9],
            with_raw_io[10], with_raw_io[11], with_raw_io[12], with_raw_io[13], with_raw_io[14]
        )
        .is_ok());
        for idx in 3..15 {
            let mut f = ok;
            f[idx] = true;
            assert!(
                !validate_raw_watch_flags(
                    f[0], f[1], f[2], f[3], f[4], f[5], f[6], f[7], f[8], f[9], f[10], f[11],
                    f[12], f[13], f[14]
                )
                .is_ok(),
                "flag {idx} must not combine with --raw-watch"
            );
        }
    }

    fn ad103_ovr_table() -> Vec<GpcOvrRegs> {
        let mut regs: Vec<GpcOvrRegs> = (0..OVR_GPC_MAX)
            .map(|gpc| GpcOvrRegs {
                gpc,
                reconf: 0,
                ctrl: 0,
                ovr: 0,
                status: 0,
                opt: 0,
                defective: 0,
                disable_cp: 0,
                def_cp_known: true,
                gpc_disabled: false,
                gpc_disable_known: true,
            })
            .collect();
        // #237 AD103 post-compute table: GPC0 DISABLE cut, GPC1 RECONF cut,
        // GPC3 4-TPC high-bit sentinel 0x30, GPC6 out-of-width sentinel 0x00010301.
        regs[0].opt = 0x1;
        regs[0].status = 0x1;
        regs[1].reconf = 0x1;
        regs[1].status = 0x1;
        regs[3].status = 0x30;
        regs[6].reconf = 0x0001_0301;
        regs[6].status = 0;
        regs
    }

    #[test]
    fn ovr_plan_matches_ad103_table_and_selects_gpc1() {
        let regs = ad103_ovr_table();
        let plan = select_ovr_plan(&regs, None, None).expect("GPC1 is the single RECONF cut");
        assert_eq!(plan.gpc, 1);
        assert_eq!(plan.mask, 0x1);
        assert_eq!(plan.ovr_orig, 0);
        assert_eq!(plan.drop_ovr, 0);
        assert_eq!(plan.target_ovr, 1);
        assert_eq!(plan.status_orig, 0x1);
        assert_eq!(plan.status_drop, 0x1);
        assert_eq!(plan.status_target, 0x0);

        let explicit = select_ovr_plan(&regs, Some(1), Some(0x1)).unwrap();
        assert_eq!(explicit, plan);
        // mask must be a subset of RECONF, never zero.
        assert!(select_ovr_plan(&regs, Some(1), Some(0x2)).is_err());
        assert!(select_ovr_plan(&regs, Some(1), Some(0)).is_err());
        // GPC0 is not a RECONF cut, GPC6 has out-of-width RECONF bits.
        assert!(select_ovr_plan(&regs, Some(0), None).is_err());
        assert!(select_ovr_plan(&regs, Some(6), None).is_err());
    }

    #[test]
    fn ovr_plan_selects_all_plain_rec_and_accepts_sentinel_bits() {
        let mut regs = ad103_ovr_table();
        regs[2].reconf = 0x1;
        regs[2].status = 0x1;
        let plans = select_ovr_plans(&regs, &[], false, None).unwrap();
        assert_eq!(
            plans.iter().map(|p| p.gpc).collect::<Vec<_>>(),
            vec![1, 2]
        );

        // AD103 GPC3-like high bits outside the mask must not veto a GPC
        // whose toggled bits satisfy STATUS=OPT|(RECONF&~OVR)|CTRL.
        let mut r = ad103_ovr_table()[1].clone();
        r.status = 0x31;
        let plan = build_ovr_plan(&r, None).unwrap();
        assert_eq!(plan.status_orig, 0x31);
        assert_eq!(plan.status_target, 0x0);
    }

    #[test]
    fn ovr_default_all_rec_excludes_def_cp_and_whole_gpc_disabled() {
        let mut regs = ad103_ovr_table();
        // GPC2 has RECONF bits 0 and 1; bit0 is DEF/CP-protected, so the
        // default plan must target only bit1.
        regs[2].reconf = 0x3;
        regs[2].status = 0x3;
        regs[2].defective = 0x1;
        let plans = select_ovr_plans(&regs, &[], false, None).unwrap();
        assert_eq!(
            plans.iter().map(|p| (p.gpc, p.mask)).collect::<Vec<_>>(),
            vec![(1, 0x1), (2, 0x2)]
        );
        assert_eq!(plans[1].status_orig, 0x3);
        assert_eq!(plans[1].status_drop, 0x3);
        assert_eq!(plans[1].status_target, 0x1);
        assert!(build_ovr_plan(&regs[2], Some(0x1)).is_err());

        // Protected bits cannot be targeted explicitly; no plain bits left.
        regs[2].disable_cp = 0x2;
        let only_gpc1 = select_ovr_plans(&regs, &[], false, None).unwrap();
        assert_eq!(only_gpc1.len(), 1);
        assert_eq!(only_gpc1[0].gpc, 1);
        let err = build_ovr_plan(&regs[2], None).unwrap_err();
        assert!(err.contains("no plain RECONF bits"), "{err}");
        regs[2].defective = 0;
        regs[2].disable_cp = 0;

        // Whole-GPC disabled row: excluded from default, refused explicitly.
        regs[2].gpc_disabled = true;
        let only_gpc1 = select_ovr_plans(&regs, &[], false, None).unwrap();
        assert_eq!(only_gpc1.len(), 1);
        let err = build_ovr_plan(&regs[2], None).unwrap_err();
        assert!(err.contains("whole-GPC disabled"), "{err}");
        regs[2].gpc_disabled = false;

        // Unknown whole-GPC state, missing high-GPC DEF/CP map, and badf
        // DEF/CP are all refused for explicit targets and skipped by default.
        regs[2].gpc_disable_known = false;
        assert_eq!(
            select_ovr_plans(&regs, &[], false, None).unwrap().len(),
            1
        );
        assert!(build_ovr_plan(&regs[2], None)
            .unwrap_err()
            .contains("STATUS_OPT_GPC"));
        regs[2].gpc_disable_known = true;
        regs[2].def_cp_known = false;
        assert_eq!(
            select_ovr_plans(&regs, &[], false, None).unwrap().len(),
            1
        );
        assert!(build_ovr_plan(&regs[2], None)
            .unwrap_err()
            .contains("DEF/CP map unavailable"));
        regs[2].def_cp_known = true;
        regs[2].defective = 0xBADF_5040;
        assert_eq!(
            select_ovr_plans(&regs, &[], false, None).unwrap().len(),
            1
        );
        assert!(build_ovr_plan(&regs[2], None)
            .unwrap_err()
            .contains("unreadable"));
    }

    #[test]
    fn ovr_high_gpc_addresses_and_selection() {
        let rd = |off: u32| match off {
            0x0082_0c1c => 0,          // no whole-GPC disable
            0x0082_0788 => 1,          // GPC0 RECONF (must not leak into GPC10 opt)
            0x0082_0ba0 => 0x3f,       // GPC10 OPT_DISABLE relocated
            0x0082_0ba4 => 0x02,       // GPC11 OPT_DISABLE relocated
            0x0082_0c58 => 1,          // GPC8 STATUS
            0x0082_121c => 1,          // GPC8 RECONF relocated
            0x0082_10a4 => 0,          // GPC8 DEFECTIVE relocated
            0x0082_1264 => 0,          // GPC8 DISABLE_CP relocated
            _ => 0,
        };
        let regs: Vec<_> = (0..OVR_GPC_MAX)
            .map(|gpc| read_gpc_ovr_regs(&rd, gpc))
            .collect();
        assert_eq!(regs[8].reconf, 1);
        assert!(regs[8].def_cp_known);
        assert_eq!(regs[10].opt, 0x3f);
        assert_eq!(regs[11].opt, 0x02);
        assert_eq!(regs[8].defective, 0);
        assert_eq!(regs[8].disable_cp, 0);
        let plans = select_ovr_plans(&regs, &[], false, None).unwrap();
        assert_eq!(plans.iter().map(|p| p.gpc).collect::<Vec<_>>(), vec![8]);
        assert_eq!(plans[0].mask, 1);

        // Relocated GPC8 DEF/CP protects the bit just like a low GPC.
        let rd_def = |off: u32| {
            if off == 0x0082_10a4 {
                1
            } else {
                rd(off)
            }
        };
        let regs_def: Vec<_> = (0..OVR_GPC_MAX)
            .map(|gpc| read_gpc_ovr_regs(&rd_def, gpc))
            .collect();
        assert!(build_ovr_plan(&regs_def[8], None)
            .unwrap_err()
            .contains("no plain RECONF bits"));
    }

    #[test]
    fn ovr_multi_plan_selection_selects_all_plain_rec_cuts() {
        let mut regs = ad103_ovr_table();
        // AD102/AD104-style second plain RECONF cut on GPC2.
        regs[2].reconf = 0x1;
        regs[2].status = 0x1;
        let all = select_ovr_plans(&regs, &[], true, None).unwrap();
        assert_eq!(
            all.iter().map(|p| p.gpc).collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert_eq!(all[0].target_ovr, 1);
        assert_eq!(all[1].target_ovr, 1);
        // Default (no --gpc/--all-rec) selects every plain RECONF GPC too.
        let default_all = select_ovr_plans(&regs, &[], false, None).unwrap();
        assert_eq!(
            default_all.iter().map(|p| p.gpc).collect::<Vec<_>>(),
            vec![1, 2]
        );
        let explicit = select_ovr_plans(&regs, &[2, 1], false, None).unwrap();
        assert_eq!(
            explicit.iter().map(|p| p.gpc).collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert!(select_ovr_plans(&regs, &[1, 1], false, None).is_err());
        assert!(select_ovr_plans(&regs, &[1], true, None).is_err());
        assert!(select_ovr_plans(&regs, &[0], false, None).is_err());
        // A RECONF bit held off by OPT_DISABLE/CTRL cannot be enabled by OVR;
        // --all-rec must exclude that GPC rather than report a fake plan.
        regs[2].opt = 0x1;
        let only_gpc1 = select_ovr_plans(&regs, &[], true, None).unwrap();
        assert_eq!(only_gpc1.len(), 1);
        assert_eq!(only_gpc1[0].gpc, 1);
        assert!(select_ovr_plans(&regs, &[2], false, None).is_err());
    }

    #[test]
    fn ovr_multi_plan_phase_writes_verify_and_restore() {
        let plans = vec![
            build_ovr_plan(
                &GpcOvrRegs {
                    gpc: 1,
                    reconf: 1,
                    ctrl: 0,
                    ovr: 0,
                    status: 1,
                    opt: 0,
                    defective: 0,
                    disable_cp: 0,
                    def_cp_known: true,
                    gpc_disabled: false,
                    gpc_disable_known: true,
                },
                None,
            )
            .unwrap(),
            build_ovr_plan(
                &GpcOvrRegs {
                    gpc: 2,
                    reconf: 2,
                    ctrl: 0,
                    ovr: 0,
                    status: 2,
                    opt: 0,
                    defective: 0,
                    disable_cp: 0,
                    def_cp_known: true,
                    gpc_disabled: false,
                    gpc_disable_known: true,
                },
                None,
            )
            .unwrap(),
        ];
        let boot0 = 0x1930_00a1u32;
        let ovr1 = OVR_GPC_BASE + 4;
        let ovr2 = OVR_GPC_BASE + 8;
        let st1 = OVR_STATUS_BASE + 4;
        let st2 = OVR_STATUS_BASE + 8;
        let regs = std::cell::RefCell::new(vec![
            (0u32, boot0),
            (ovr1, 0u32),
            (st1, 1u32),
            (ovr2, 0u32),
            (st2, 2u32),
        ]);
        let rd = |off: u32| {
            regs.borrow()
                .iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        let wr = |off: u32, val: u32| {
            let mut r = regs.borrow_mut();
            if let Some(e) = r.iter_mut().find(|(o, _)| *o == off) {
                e.1 = val;
            } else {
                r.push((off, val));
            }
            if off == ovr1 {
                if let Some(e) = r.iter_mut().find(|(o, _)| *o == st1) {
                    e.1 = if val & 1 != 0 { 0 } else { 1 };
                }
            } else if off == ovr2 {
                if let Some(e) = r.iter_mut().find(|(o, _)| *o == st2) {
                    e.1 = if val & 2 != 0 { 0 } else { 2 };
                }
            }
        };
        let res = ovr_write_plans_phase(&rd, &wr, boot0, &plans, OvrPhase::Target).unwrap();
        assert_eq!(res, vec![(1, 0), (2, 0)]);
        assert_eq!(rd(ovr1), 1);
        assert_eq!(rd(ovr2), 2);
        let res = ovr_write_plans_phase(&rd, &wr, boot0, &plans, OvrPhase::Drop).unwrap();
        assert_eq!(res, vec![(0, 1), (0, 2)]);
        assert_eq!(rd(ovr1), 0);
        assert_eq!(rd(ovr2), 0);
        let msg = restore_original_ovrs(&rd, &wr, boot0, &plans);
        assert!(msg.contains("GPC1 OVR restored"), "{msg}");
        assert!(msg.contains("GPC2 OVR restored"), "{msg}");
        assert_eq!(rd(ovr1), 0);
        assert_eq!(rd(ovr2), 0);
    }

    #[test]
    fn ovr_multi_plan_partial_failure_reports_gpc_and_restores_all() {
        let plans = vec![
            build_ovr_plan(
                &GpcOvrRegs {
                    gpc: 1,
                    reconf: 1,
                    ctrl: 0,
                    ovr: 0,
                    status: 1,
                    opt: 0,
                    defective: 0,
                    disable_cp: 0,
                    def_cp_known: true,
                    gpc_disabled: false,
                    gpc_disable_known: true,
                },
                None,
            )
            .unwrap(),
            build_ovr_plan(
                &GpcOvrRegs {
                    gpc: 2,
                    reconf: 1,
                    ctrl: 0,
                    ovr: 0,
                    status: 1,
                    opt: 0,
                    defective: 0,
                    disable_cp: 0,
                    def_cp_known: true,
                    gpc_disabled: false,
                    gpc_disable_known: true,
                },
                None,
            )
            .unwrap(),
        ];
        let boot0 = 0x1930_00a1u32;
        let ovr1 = OVR_GPC_BASE + 4;
        let ovr2 = OVR_GPC_BASE + 8;
        let st1 = OVR_STATUS_BASE + 4;
        let st2 = OVR_STATUS_BASE + 8;
        let regs = std::cell::RefCell::new(vec![
            (0u32, boot0),
            (ovr1, 0u32),
            (st1, 1u32),
            (ovr2, 0u32),
            (st2, 1u32),
        ]);
        let rd = |off: u32| {
            regs.borrow()
                .iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        // GPC2 write is dropped (simulates a partial PLM filter).
        let wr = |off: u32, val: u32| {
            if off == ovr2 {
                return;
            }
            let mut r = regs.borrow_mut();
            if let Some(e) = r.iter_mut().find(|(o, _)| *o == off) {
                e.1 = val;
            } else {
                r.push((off, val));
            }
            if off == ovr1 {
                if let Some(e) = r.iter_mut().find(|(o, _)| *o == st1) {
                    e.1 = if val & 1 != 0 { 0 } else { 1 };
                }
            }
        };
        let err = ovr_write_plans_phase(&rd, &wr, boot0, &plans, OvrPhase::Target)
            .unwrap_err();
        assert!(err.contains("GPC2"), "{err}");
        assert!(err.contains("MISMATCH"), "{err}");
        assert_eq!(rd(ovr1), 1); // GPC1 had already been written
        let msg = restore_original_ovrs(&rd, &wr, boot0, &plans);
        assert!(msg.contains("GPC1 OVR restored"), "{msg}");
        assert!(msg.contains("GPC2 OVR restored"), "{msg}");
        assert_eq!(rd(ovr1), 0);
        assert_eq!(rd(st1), 1);
        assert_eq!(rd(ovr2), 0);
    }

    #[test]
    fn select_matcher_accepts_win_pnp_substrings_and_vendor_device() {
        let id = r"PCI\VEN_10DE&DEV_2704&SUBSYS_89001043&REV_A1\4&d0bdf66&0&0009";
        assert!(gpu_id_matches_select(id, "2704"));
        assert!(gpu_id_matches_select(id, "10de:2704"));
        assert!(gpu_id_matches_select(id, "10DE:2704"));
        assert!(gpu_id_matches_select(id, r"VEN_10DE&DEV_2704"));
        assert!(gpu_id_matches_select(id, "10de"));
        assert!(!gpu_id_matches_select(id, "2705"));
        assert!(!gpu_id_matches_select(id, "10de:2705"));
        assert!(!gpu_id_matches_select(id, ""));
        // Malformed colon selectors stay non-matching, not accidentally broad.
        assert!(!gpu_id_matches_select(id, "10de:"));
        assert!(!gpu_id_matches_select(id, "10de:27040"));
    }

    #[test]
    fn pnp_disabled_problem_code_is_cm_prob_disabled() {
        assert_eq!(CM_PROB_DISABLED, 0x16);
        assert!(pnp_problem_is_disabled(CM_PROB_DISABLED));
        assert!(!pnp_problem_is_disabled(0));
        assert!(!pnp_problem_is_disabled(43));
    }

    #[test]
    fn ovr_trigger_output_hints_and_tails() {
        assert_eq!(
            pnputil_failure_hint("Microsoft PnP Utility\nFailed to disable device: X\nAccess is denied.\n"),
            Some("access denied")
        );
        assert_eq!(pnputil_failure_hint("拒绝访问。"), Some("access denied"));
        assert_eq!(
            pnputil_failure_hint("Failed to disable device"),
            Some("pnputil reported an error")
        );
        assert!(pnputil_failure_hint("Microsoft PnP Utility\nSuccessfully enabled device").is_none());
        assert_eq!(output_tail("", 10), "(empty)");
        assert_eq!(output_tail("  short  ", 10), "short");
        assert_eq!(output_tail("0123456789", 4), "...6789");
        assert!(pnp_state_desc(Some((0x0180_2400, 22))).contains("CM_PROB_DISABLED"));
        assert!(pnp_state_desc(None).contains("unavailable"));
    }

    #[test]
    fn ovr_trigger_abort_distinguishes_exit_zero_access_denied() {
        let p = std::path::Path::new(r"C:\tmp\ssdiag-ovr-trigger.log");
        let nonzero = trigger_abort_reason(Some(1), false, None, Some((0, 22)), p, 12.0).unwrap();
        assert!(nonzero.contains("exited with Some(1)"));
        let denied =
            trigger_abort_reason(Some(0), true, Some("access denied"), Some((0x0180_2400, 22)), p, 25.0)
                .unwrap();
        assert!(denied.contains("exited 0"));
        assert!(denied.contains("access denied"));
        assert!(denied.contains("CM_PROB_DISABLED"));
        // Exit 0 + access-denied text is not an abort if the device actually left disabled,
        // and exit 0 with no error hint keeps the normal WPR timeout path.
        assert!(trigger_abort_reason(Some(0), true, Some("access denied"), Some((0x0180_2000, 0)), p, 25.0)
            .is_none());
        assert!(trigger_abort_reason(Some(0), true, None, Some((0x0180_2400, 22)), p, 25.0).is_none());
    }

    #[test]
    fn ovr_restore_message_ok_checks_readback_status() {
        assert!(ovr_restore_message_ok(
            "cleanup: GPC1 OVR restored to 0x0 (readback 0x0)"
        ));
        assert!(!ovr_restore_message_ok(
            "cleanup: GPC1 OVR restore MISMATCH wrote 0x0, readback 0x1"
        ));
        assert!(!ovr_restore_message_ok(
            "cleanup: BAR0 unmapped/teardown (PMC_BOOT_0=0xffffffff) - OVR not restored"
        ));
    }

    #[test]
    fn ovr_sync_status_desc_handles_single_and_pair_registers() {
        let now = std::time::Instant::now();
        let single = OvrTimeline::new(now, OVR_WPR_ALLOW_WRITE, 0x0800_0880, None, 0);
        assert_eq!(single.sync_status_desc(), "sync(0x1fa818)=0x08000880");
        let pair = OvrTimeline::new(
            now,
            OVR_WPR_ALLOW_READ,
            0x0800_0880,
            Some((OVR_WPR_ALLOW_WRITE, 0x0800_0880)),
            0,
        );
        assert_eq!(
            pair.sync_status_desc(),
            "READ(0x1fa814)=0x08000880 WRITE(0x1fa818)=0x08000880"
        );
    }

    #[test]
    fn ovr_wpr_markers_match_ada_and_windows_turing_observations() {
        // Ada Linux #237: pre-T_gsp 0x08000e00 -> T_gsp 0x08000800 ->
        // lock 0x08000880.
        assert!(!ovr_tgsp_seen(0x0800_0000, 0x0800_0800));
        assert!(!ovr_tgsp_seen(0x0800_0E00, 0x0800_0800));
        assert!(ovr_tgsp_seen(0x0800_0800, 0x0800_0800));
        assert!(!ovr_tgsp_seen(0x0800_0880, 0x0800_0800));
        assert!(ovr_lock_seen(0x0800_0880, 0x0800_0800, 0x80));
        // Windows Turing legacy local watch: READ 0x08000f00 -> 0x08000f80,
        // WRITE 0x08000800 -> 0x08000880.
        assert!(!ovr_tgsp_seen(0x0800_0080, 0x0800_0800));
        assert!(ovr_tgsp_seen(0x0800_0F00, 0x0800_0800));
        assert!(ovr_tgsp_seen(0x0800_0800, 0x0800_0800));
        assert!(!ovr_lock_seen(0x0800_0080, 0x0800_0800, 0x80));
        assert!(!ovr_lock_seen(0x0800_0E00, 0x0800_0800, 0x80));
        assert!(ovr_lock_seen(0x0800_0F80, 0x0800_0800, 0x80));
        assert!(ovr_lock_seen(0x0800_0880, 0x0800_0800, 0x80));
        assert!(!ovr_tgsp_seen(0xBADF_5040, 0x0800_0800));
        assert!(!ovr_lock_seen(0xBADF_5040, 0x0800_0800, 0x80));
        // Custom exact --sync-value keeps exact semantics for the T_gsp match.
        assert!(ovr_tgsp_seen(0x1234_5678, 0x1234_5678));
        assert!(!ovr_tgsp_seen(0x0800_0F00, 0x1234_5678));

        // Paired READ/WRITE matching (backaround AD103 report): Ada's early
        // (READ=0x08000e00, WRITE=0x08000800) transient must NOT trigger;
        // only the later (0x08000800, 0x08000800) pair is T_gsp.
        assert!(!ovr_tgsp_pair_seen(
            0x0800_0E00,
            Some(0x0800_0800),
            0x0800_0800
        ));
        assert!(!ovr_tgsp_pair_seen(
            0x0800_0000,
            Some(0x0800_0800),
            0x0800_0800
        ));
        assert!(ovr_tgsp_pair_seen(
            0x0800_0800,
            Some(0x0800_0800),
            0x0800_0800
        ));
        // Turing Windows legacy READ/WRITE pair and single-register custom.
        assert!(ovr_tgsp_pair_seen(
            0x0800_0F00,
            Some(0x0800_0800),
            0x0800_0800
        ));
        assert!(ovr_tgsp_pair_seen(0x0800_0800, None, 0x0800_0800));
        assert!(!ovr_tgsp_pair_seen(0x0800_0E00, None, 0x0800_0800));
        assert_eq!(OVR_WPR1_LO, 0x001F_A81C);
    }

    #[test]
    fn ovr_timing_resolution_covers_blind_and_sync_modes() {
        // Windows Legacy defaults to WPR_ALLOW_WRITE (0x1fa818) and its
        // 90 ms drop; the GSP-RM READ pair keeps 335 ms.
        assert_eq!(default_ovr_sync_offset(), OVR_WPR_ALLOW_WRITE);
        assert_eq!(default_ovr_sync_drop_ms(OVR_WPR_ALLOW_WRITE), 90);
        assert_eq!(default_ovr_sync_drop_ms(OVR_WPR_ALLOW_READ), 335);
        assert_eq!(
            resolve_ovr_race_timing(true, None, None, None, 90).unwrap(),
            OvrRaceTiming::Sync {
                drop_after_tgsp_ms: 90,
                restore_after_lock_ms: 1
            }
        );
        assert_eq!(
            resolve_ovr_race_timing(true, None, None, None, 335).unwrap(),
            OvrRaceTiming::Sync {
                drop_after_tgsp_ms: 335,
                restore_after_lock_ms: 1
            }
        );
        assert_eq!(
            resolve_ovr_race_timing(true, Some(300), Some(2), None, 90).unwrap(),
            OvrRaceTiming::Sync {
                drop_after_tgsp_ms: 300,
                restore_after_lock_ms: 2
            }
        );
        assert_eq!(
            resolve_ovr_race_timing(false, Some(1000), Some(1020), None, 90).unwrap(),
            OvrRaceTiming::Blind {
                drop_ms: 1000,
                restore_ms: 1020
            }
        );
        assert_eq!(
            resolve_ovr_race_timing(false, Some(1000), None, Some(20), 90).unwrap(),
            OvrRaceTiming::Blind {
                drop_ms: 1000,
                restore_ms: 1020
            }
        );
        assert!(resolve_ovr_race_timing(true, None, None, Some(5), 90).is_err());
        assert!(resolve_ovr_race_timing(false, None, Some(20), None, 90).is_err());
        assert!(resolve_ovr_race_timing(false, Some(20), Some(20), None, 90).is_err());
        assert!(resolve_ovr_race_timing(false, Some(20), None, Some(0), 90).is_err());
        assert!(resolve_ovr_race_timing(false, Some(20), Some(30), Some(10), 90).is_err());
    }

    #[test]
    fn ovr_race_flags_are_standalone_and_require_delays() {
        // Tuning flags without --ovr-race are refused.
        assert!(
            validate_ovr_race_flags(false, true, false, false, None, None, None, 90).is_err()
        );
        assert_eq!(
            validate_ovr_race_flags(false, false, true, false, None, None, None, 90).unwrap(),
            None
        );
        // Race cannot mix with other actions.
        assert!(
            validate_ovr_race_flags(true, false, true, false, Some(10), Some(20), None, 90)
                .is_err()
        );
        assert_eq!(
            validate_ovr_race_flags(true, false, false, true, None, None, None, 90).unwrap(),
            Some(OvrRaceTiming::Sync {
                drop_after_tgsp_ms: 90,
                restore_after_lock_ms: 1
            })
        );
        assert_eq!(
            validate_ovr_race_flags(true, false, false, true, None, None, None, 335).unwrap(),
            Some(OvrRaceTiming::Sync {
                drop_after_tgsp_ms: 335,
                restore_after_lock_ms: 1
            })
        );
        assert!(
            validate_ovr_race_flags(true, false, false, false, None, None, None, 90).is_err()
        );
        assert_eq!(
            validate_ovr_race_flags(true, true, false, false, Some(10), Some(20), None, 90)
                .unwrap(),
            Some(OvrRaceTiming::Blind {
                drop_ms: 10,
                restore_ms: 20
            })
        );
    }

    #[test]
    fn ovr_batch_trigger_template_requires_placeholder_and_expands() {
        assert!(validate_ovr_trigger_cmd(None, false).is_ok());
        assert!(validate_ovr_trigger_cmd(None, true).is_ok());
        assert!(validate_ovr_trigger_cmd(Some("pnputil /enable-device X"), false).is_ok());
        let err = validate_ovr_trigger_cmd(Some("pnputil /enable-device X"), true).unwrap_err();
        assert!(err.contains("{instance}"), "{err}");
        assert!(validate_ovr_trigger_cmd(
            Some("pnputil /enable-device \"{instance}\""),
            true
        )
        .is_ok());
        assert!(validate_ovr_trigger_cmd(Some("echo {id}"), true).is_ok());

        let inst = r"PCI\VEN_10DE&DEV_2704&SUBSYS_89001043\4&d0bdf66&0&0009";
        let expanded = ovr_expand_trigger_cmd(
            inst,
            Some("pnputil /enable-device \"{instance}\""),
            true,
        )
        .unwrap()
        .unwrap();
        assert_eq!(expanded, format!("pnputil /enable-device \"{inst}\""));
        let expanded_id = ovr_expand_trigger_cmd(inst, Some("echo {id}"), true)
            .unwrap()
            .unwrap();
        assert!(expanded_id.contains(inst), "{expanded_id}");
        assert_eq!(ovr_expand_trigger_cmd(inst, None, true).unwrap(), None);
        // Single-card mode still accepts a literal command (and expands a
        // placeholder if the user supplied one).
        assert_eq!(
            ovr_expand_trigger_cmd(inst, Some("pnputil /enable-device X"), false).unwrap(),
            Some("pnputil /enable-device X".to_string())
        );
        assert_eq!(
            ovr_expand_trigger_cmd(inst, Some("echo {instance}"), false).unwrap(),
            Some(format!("echo {inst}"))
        );
    }

    #[test]
    fn ovr_card_snapshot_reads_plan_and_detects_state_changes() {
        let cfg = OvrRaceCfg {
            timing: OvrRaceTiming::Sync {
                drop_after_tgsp_ms: 90,
                restore_after_lock_ms: 1,
            },
            sync_wpr: true,
            gpc: Vec::new(),
            all_rec: false,
            all_cards: true,
            mask: None,
            sync_offset: OVR_WPR_ALLOW_WRITE,
            sync_value: 0x0800_0800,
            sync_lock_mask: 0x80,
            sync_timeout_ms: 15000,
            trigger_cmd: None,
        };
        let rd_ad104 = |off: u32| match off {
            0 => 0x1940_00a1,
            OVR_RECONFIG_PLM => 0xFFFF_FFFF,
            0x0082_0788 => 1, // GPC0 RECONF
            0x0082_0C38 => 1, // GPC0 STATUS
            0x0082_0C1C => 0, // no whole-GPC disable
            _ => 0,
        };
        let snap = read_ovr_card_snapshot(&rd_ad104, &cfg).unwrap();
        assert_eq!(snap.boot0, 0x1940_00a1);
        assert_eq!(snap.fam, "ada");
        assert_eq!(snap.family_kind, "ada");
        assert_eq!(snap.plm, 0xFFFF_FFFF);
        assert_eq!(snap.plans.len(), 1);
        assert_eq!((snap.plans[0].gpc, snap.plans[0].mask), (0, 1));
        assert_eq!(snap, read_ovr_card_snapshot(&rd_ad104, &cfg).unwrap());

        // A changed OVR/STATUS layout yields a different snapshot, which is
        // what makes the per-card executor refuse after a stale preflight.
        let rd_changed = |off: u32| match off {
            0x0082_0788 => 2,
            0x0082_0C38 => 2,
            _ => rd_ad104(off),
        };
        let changed = read_ovr_card_snapshot(&rd_changed, &cfg).unwrap();
        assert_ne!(snap, changed);
        assert_eq!((changed.plans[0].mask, changed.plans[0].status_drop), (2, 2));

        let rd_turing = |_off: u32| 0x1660_00a1;
        let err = read_ovr_card_snapshot(&rd_turing, &cfg).unwrap_err();
        assert!(matches!(err, OvrSnapshotError::Unsupported(_)));
        assert_eq!(err.code(), 2);
        let rd_zero = |_off: u32| 0;
        let err = read_ovr_card_snapshot(&rd_zero, &cfg).unwrap_err();
        assert!(matches!(err, OvrSnapshotError::Inaccessible(_)));
        assert_eq!(err.code(), 1);
    }

    #[test]
    fn ovr_family_gate_allows_ada_reconf_and_ga10x_experimental_probe() {
        assert_eq!(ovr_family_kind(0x1930_00a1), Some("ada"));
        assert_eq!(ovr_family_kind(0xb720_00a1), Some("ga10x"));
        assert_eq!(ovr_family_kind(0xb760_00a1), Some("ga10x"));
        assert_eq!(ovr_family_kind(0x1700_00a1), None); // GA100 is not 30-series
        assert_eq!(ovr_family_kind(0x1f07_0000 | 0x1660_00a1), None);
    }

    #[test]
    fn ga10x_ovr_probe_plan_requires_explicit_opt_mask() {
        let mut r = GpcOvrRegs {
            gpc: 0,
            reconf: 0,
            ctrl: 0,
            ovr: 0,
            status: 0x1,
            opt: 0x1,
            defective: 0,
            disable_cp: 0,
            def_cp_known: true,
            gpc_disabled: false,
            gpc_disable_known: true,
        };
        let plan = build_ga10x_ovr_probe_plan(&r, Some(0x1)).unwrap();
        assert!(plan.experimental_opt);
        assert_eq!(plan.mask, 0x1);
        assert_eq!(plan.ovr_orig, 0);
        assert_eq!(plan.drop_ovr, 0);
        assert_eq!(plan.target_ovr, 1);
        assert_eq!(plan.status_orig, 1);
        assert_eq!(plan.status_drop, 1);
        assert_eq!(plan.status_target, 1);

        assert!(build_ga10x_ovr_probe_plan(&r, None).is_err());
        assert!(build_ga10x_ovr_probe_plan(&r, Some(0)).is_err());
        assert!(build_ga10x_ovr_probe_plan(&r, Some(0x2)).is_err());
        assert!(build_ga10x_ovr_probe_plan(&r, Some(0x40)).is_err());
        r.ctrl = 1;
        assert!(build_ga10x_ovr_probe_plan(&r, Some(0x1)).is_err());
        r.ctrl = 0;
        r.defective = 1;
        assert!(build_ga10x_ovr_probe_plan(&r, Some(0x1)).is_err());
        r.defective = 0;
        r.disable_cp = 1;
        assert!(build_ga10x_ovr_probe_plan(&r, Some(0x1)).is_err());
        r.disable_cp = 0;
        r.status = 0;
        assert!(build_ga10x_ovr_probe_plan(&r, Some(0x1)).is_err());
        r.status = 1;
        r.gpc_disabled = true;
        assert!(build_ga10x_ovr_probe_plan(&r, Some(0x1)).is_err());
        r.gpc_disabled = false;
        r.def_cp_known = false;
        assert!(build_ga10x_ovr_probe_plan(&r, Some(0x1)).is_err());
        r.def_cp_known = true;

        let regs: Vec<GpcOvrRegs> = (0..OVR_GPC_MAX)
            .map(|gpc| {
                let mut x = r.clone();
                x.gpc = gpc;
                if gpc != 0 {
                    x.opt = 0;
                    x.status = 0;
                }
                x
            })
            .collect();
        let plans = select_ga10x_ovr_probe_plans(&regs, &[0], false, Some(1)).unwrap();
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].gpc, 0);
        assert!(plans[0].experimental_opt);
        assert!(select_ga10x_ovr_probe_plans(&regs, &[], false, Some(1)).is_err());
        assert!(select_ga10x_ovr_probe_plans(&regs, &[0], true, Some(1)).is_err());
        assert!(select_ga10x_ovr_probe_plans(&regs, &[0], false, None).is_err());
        assert!(select_ga10x_ovr_probe_plans(&regs, &[0, 0], false, Some(1)).is_err());
    }

    #[test]
    fn ovr_write_verified_checks_readback_and_masked_status() {
        let boot0 = 0x1930_00a1u32;
        let ovr_addr = OVR_GPC_BASE + 4;
        let status_addr = OVR_STATUS_BASE + 4;
        let regs = std::cell::RefCell::new(vec![
            (0u32, boot0),
            (ovr_addr, 0u32),
            (status_addr, 0x31u32), // sentinel high bits + TPC0 off
        ]);
        let rd = |off: u32| {
            regs.borrow()
                .iter()
                .find(|&&(o, _)| o == off)
                .map(|&(_, v)| v)
                .unwrap_or(0)
        };
        let wr_ok = |off: u32, val: u32| {
            let mut r = regs.borrow_mut();
            if let Some(e) = r.iter_mut().find(|(o, _)| *o == off) {
                e.1 = val;
            } else {
                r.push((off, val));
            }
            if off == ovr_addr {
                let st = if val & 1 != 0 { 0x30 } else { 0x31 };
                if let Some(e) = r.iter_mut().find(|(o, _)| *o == status_addr) {
                    e.1 = st;
                }
            }
        };
        let (rb, st) = ovr_write_verified(
            &rd,
            &wr_ok,
            boot0,
            ovr_addr,
            status_addr,
            0x1,
            0x1,
            0x0,
        )
        .unwrap();
        assert_eq!(rb, 1);
        assert_eq!(st, 0x30);
        assert!(ovr_write_verified(
            &rd,
            &wr_ok,
            boot0,
            ovr_addr,
            status_addr,
            0x1,
            0x0,
            0x1
        )
        .is_ok());

        // A PLM-dropped write must be reported as MISMATCH.
        let rd_drop = |off: u32| if off == 0 { boot0 } else { 0x0 };
        let wr_drop = |_off: u32, _val: u32| {};
        let err = ovr_write_verified(
            &rd_drop,
            &wr_drop,
            boot0,
            ovr_addr,
            status_addr,
            0x1,
            0x1,
            0x0,
        )
        .unwrap_err();
        assert!(err.contains("MISMATCH"), "{err}");

        // An unmapped/all-ones BAR0 window must refuse before the write.
        let rd_dead = |_off: u32| 0xFFFF_FFFFu32;
        let err = ovr_write_verified(
            &rd_dead,
            &wr_drop,
            boot0,
            ovr_addr,
            status_addr,
            0x1,
            0x1,
            0x0,
        )
        .unwrap_err();
        assert!(err.contains("unmapped"), "{err}");
    }

    #[test]
    fn quadro_readout0_decode_stock_unlocked_and_ecc() {
        assert_eq!(
            decode_quadro_readout0(0x0000_0233),
            "smooth=C3 poly=QUADRO twosided=C3 tfq=off ttu=ON"
        );
        assert_eq!(
            decode_quadro_readout0(0x0000_0300),
            "smooth=QUADRO poly=QUADRO twosided=QUADRO tfq=ON ttu=ON"
        );
        // ECC bits in [31:12] must not alter the Quadro field decode.
        assert_eq!(
            decode_quadro_readout0(0x0001_0300),
            "smooth=QUADRO poly=QUADRO twosided=QUADRO tfq=ON ttu=ON"
        );
        // Turing stock 0x2f3 -> unlock 0x3c0 (bits 6/7 preserved, ignored).
        assert_eq!(
            decode_quadro_readout0(0x0000_02f3),
            "smooth=C3 poly=QUADRO twosided=C3 tfq=off ttu=ON"
        );
        assert_eq!(
            decode_quadro_readout0(0x0000_03c0),
            "smooth=QUADRO poly=QUADRO twosided=QUADRO tfq=ON ttu=ON"
        );
    }

    #[test]
    fn quadro_override_decode_request_bits() {
        // Turing stock 0x409654 = 0x00100080: poly override ON (value QUADRO),
        // tfq value ON but override OFF, other overrides OFF.
        assert_eq!(
            decode_quadro_override(0x0010_0080),
            "request: smooth=QUADRO(ovr=off) poly=QUADRO(ovr=ON) twosided=QUADRO(ovr=off) tfq=ON(ovr=off) ttu=off(ovr=off)"
        );
        // Target 0x03900888: all five fields QUADRO/ON with overrides ON.
        assert_eq!(
            decode_quadro_override(0x0390_0888),
            "request: smooth=QUADRO(ovr=ON) poly=QUADRO(ovr=ON) twosided=QUADRO(ovr=ON) tfq=ON(ovr=ON) ttu=ON(ovr=ON)"
        );
    }

    #[test]
    fn gfx_speed_and_memqual_decoders_match_ga102_fields() {
        assert_eq!(decode_gfx_speed_select(0x0000_0003), "raster=REDUCED_SPEED_128 override=FALSE");
        assert_eq!(decode_gfx_speed_select(0x0000_0004), "raster=SLOW_DOWN override=TRUE");
        assert_eq!(decode_feat_readout3(0x0000_0000), "gfx_raster=SLOW_DOWN memqual_poison=DIS");
        assert_eq!(decode_feat_readout3(0x0000_0004), "gfx_raster=SLOW_DOWN memqual_poison=EN");
        assert_eq!(decode_memqual(0x0000_0000), "global_poison=DIS override=FALSE");
        assert_eq!(decode_memqual(0x0000_0003), "global_poison=EN override=TRUE");
    }

    #[test]
    fn start_service_error_messages_are_human_readable() {
        let m1450 = start_service_error_message(SERVICE_NAME, 1450);
        assert!(m1450.contains("ERROR_NO_SYSTEM_RESOURCES"), "{m1450}");
        assert!(m1450.contains("not a GPU or unlock failure"), "{m1450}");
        assert!(m1450.contains("Huorong"), "{m1450}");
        assert!(m1450.contains("9e5fcaea33c9a181c56f7d0e4d9c42f8edead252"), "{m1450}");
        assert!(m1450.contains("sc query SSDIAG_PMXDRV"), "{m1450}");

        let m31 = start_service_error_message(SERVICE_NAME, 31);
        assert!(m31.contains("ERROR_GEN_FAILURE"), "{m31}");
        assert!(m31.contains("DriverEntry"), "{m31}");
        assert!(m31.contains("ThrottleStop"), "{m31}");
        assert!(m31.contains("sc query SSDIAG_PMXDRV"), "{m31}");

        let m577 = start_service_error_message(SERVICE_NAME, 577);
        assert!(m577.contains("ERROR_INVALID_IMAGE_HASH"), "{m577}");
        let m1275 = start_service_error_message(SERVICE_NAME, 1275);
        assert!(m1275.contains("ERROR_DRIVER_BLOCKED"), "{m1275}");
        assert!(m1275.contains("blocklist"), "{m1275}");
        let m1084 = start_service_error_message(SERVICE_NAME, 1084);
        assert!(m1084.contains("ERROR_NOT_SAFEBOOT_SERVICE"), "{m1084}");
        let m5 = start_service_error_message(SERVICE_NAME, 5);
        assert!(m5.contains("ERROR_ACCESS_DENIED"), "{m5}");
        let m999 = start_service_error_message("SSDIAG_TS", 999);
        assert!(m999.contains("SSDIAG_TS"), "{m999}");
        assert!(m999.contains("win32 999"), "{m999}");
        assert!(m999.contains("Meaning:"), "{m999}");
    }

    #[test]
    fn temp_driver_removal_handles_present_and_missing_files() {
        let path = std::env::temp_dir()
            .join(format!("ssdiag-remove-test-{}.tmp", std::process::id()));
        std::fs::write(&path, b"partial").unwrap();
        remove_temp_sys(&path);
        assert!(!path.exists());
        // A deploy that failed before writing anything must not burn the
        // retry budget on a missing file.
        let start = std::time::Instant::now();
        remove_temp_sys(&path);
        assert!(start.elapsed() < std::time::Duration::from_millis(500));
    }

}
