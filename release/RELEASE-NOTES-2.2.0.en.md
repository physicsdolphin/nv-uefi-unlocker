# v2.2.0 — Full changelog from v2.1.11 (509 commits; rc1–rc10 promoted to stable)

**This release = everything since the previous stable v2.1.11 (2026-11-08)**: ten pre-releases (rc1–rc10) in full, plus the bench-season increments. 509 commits by component: loader 80 / falcgen 58 / ssdiag 57 / maker+release 43 / docs 341 (incl. evidence 141) / sim 24 / txini 10 / assets 6 / bench 4. Assets: `BOOTX64.EFI.2.2.0` (TX transaction build), `BOOTX64.EFI.readonly.2.2.0` (read-only negative control), `nv-uefi-unlocker-v2.2.0.zip` (maker kit, **ssdiag not included** — antivirus false-positive isolation policy), `ssdiag-x86_64-windows-0.8.21.exe`, `falcgen-x86_64-windows-0.3.1.exe` + `falcgen-x86_64-linux-0.3.1`. Verify with `SHA256SUMS.2.2.0`. 中文全文见上方 Chinese section。

---

## 1. Loader (BOOTX64.EFI): 2.1.11 → 2.2.0, release by release

### rc1/rc2 — two fully-automatic fallbacks: the FWSEC stage and the booter stage (machine-specific failures at different pipeline stages)
- **FWSEC stage (FWSEC-FALLBACK, [#89](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/89)/[#275](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/275); folded into the automatic family at rc5)**: the failure hits the earliest stage of the chain — FWSEC ignition (the first firmware stage that builds WPR2 on the GSP). Trigger fingerprint = WPR2-never + the empty-window residue `0x1ffffe00/0` + `CPUCTL=0` + EXCI low-16 `0x3ff`, meaning **that machine's GSP Falcon FBIF→sysmem aperture does not deliver**; the action = one marker-free function-level FLR + BME re-arm + a re-ignition of FWSEC **switched to VRAM staging**.
- **Booter stage (STAGING-FALLBACK, [#74](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/74)/[#156](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/156)/[#191](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/191))**: the failure hits the later booter-load stage — SEC2 reading the host-DMA'd WPR meta over the ≥4GiB HIGH band. Trigger = dead at `0x89` (the second magic compare failed) while the host-side meta magic is intact = **our write landed, the read did not deliver** (the unreachable HIGH staging band); the action = one **function-level FLR + FWSEC re-ignition + a LOW-band re-stage** before firing again — rc2 fixed the retry vehicle after the naive same-run LOW retry was field-falsified at 1e93 (after one completed booter run the engine reset no longer hands the FBIF write surface back: deterministic EIO; the correct vehicle must FLR to a cold engine first). `0x91` (the reverse sub-4GB read lock, #16) and a corrupt host magic never trigger it; at the trigger point the PLM never opened and zero payload writes happened, so the FLR has nothing to destroy.
- Shared shape: **one retry, no loops**; a failed retry takes the canonical failure path. The manual marker trio retired 2026-11-25 (the automatic ladders cover all their failure classes).

### rc3 — #146 handoff diagnostics
- **winload's static 1024-entry descriptor pool identified**: hard WARNING when the handoff map exceeds 950 descriptors (the real cause of 0xc000009a), plus a per-type descriptor histogram; first resolution datapoint (#146: 1047-dead → 668-boot) and the FFc→FHc BIOS round closed.
- #99 handoff-relock fix; GOP ordering default-on; maker one-key install.

### rc4 — Diagnostic handoff and the Turing verdict
- `\tx-no-flr.txt`: marker-gated FLR-skip handoff (#242 ablation vehicle). **Per-family semantics settled**: 20-series **must NOT FLR** — the Turing FEAT PLM does not survive an FLR (it relocks to 0xffffff8f after; 13th fire evidence), and the loader's Turing lane skips FLR unconditionally (the booter sanitize 0xdead5ec2 is the cleanup — the cmp50hx chain shape). 30-series **must FLR** — B7 ruled no-FLR architecturally unreachable (a fired heavy-secure SEC2 can only be stopped by FLR or power loss). 40-series **both work** — without the FLR, the Windows driver FLRs the function itself during init and rescues the card (#99 field record: the AON unlock survives that driver-initiated FLR).
- stop-on-failure safety add-on (retired in the rc8 sweep); Turing legacy four-quadrant verdict (both gate states die on the non-GSP path).

### rc5 — Handoff blind-spot observers
- agitate-only zero-write control, EBS watch (wrapper/checkpoints/selftest), CHAIN-BOUNDARY log lines — #239 pinned the Thunderbolt hang to the late-EBS fanout.

### rc6 — Dead-slot revival kit
- **PORT-DIAG** (unconditional port diagnostics at enumeration), **SLOT-REVIVE** revival ladder (path-based parent matching + bus-restore lever; two field-caught fixes: DLLLA = LnkSta bit14, 64-bit BAR type in bits[2:1]), **FORCE-SBR** (paradoxical ports), disciplined-window **GPU-SBR** + GetBarAttributes bookkeeping restore.

### rc7 — #276 renumbered-family fix
- Path-based parent-port matching + total-line routing-recovery lever; #278 fixed end-to-end on the **original BIOS**; the family splits into two classes. #239 agitate verdict archived (the hang is the loader surgery, not the unlock).

### rc8 — \tx.ini consolidated config + 19-arm retirement + Turing rebar
- **txini crate**: the `\tx.ini` consolidated config layer (markers fully compatible; an arm set in BOTH ini and marker = boot refused with INI-REFUSED listing; parse/value errors refuse; bench/ablation knobs stay marker-only). Spec: docs/tx-ini.md.
- **19 zero-effect dead arms removed at the root** (legacy recursive-reconnect trio, stop-on-failure, keep-assets, staging trio merged into automatic ladders, meta-in-vram, sec2-c-load, sec-base/bootvec-sec, no-bridge-master, pre-flr-on, accept-warm-wpr2/require-d0, sbr-gpu → SBR built-in, gop-reorder/free-assets) — three owner-review rounds (#296).
- `reconnect` key becomes on/off with the rebar-aware default; `tu10x-no-reconnect` renamed `tx-no-reconnect`.
- Maker: tx.ini generated by default + the three-way output ask + bidirectional conflict sweep + `--legacy-markers`; zip layout fix (nested `EFI/BOOT/BOOTX64.EFI` only, #142 closed).
- falcgen 0.2.0 first shipped with a release (FUC4 variant); ssdiag 0.8.14.

### rc9/rc10 — D#297 discrimination-round ablations
- `agitate_stage` five-level zero-write surgery ladder (rc9 rebuilt the claim-first arm + per-driver reference-count inventory + banner version self-report fix).
- Chain-phase triple switch: `no-early-reconnect` / `no-input-settle` / `no-chain-dumps` (two pre-surgery actions v2.1.5 never ran + kill switches for the completed-read dumps).

### rc10 → 2.2.0 (bench-season increments)
- **Failure-face double fix** (a87e613): ① constitution §9.5 completed — the booter-wait HALT-poll timeout propagated via `?` past the restore block; both fire branches now restore-on-propagate; ② failure-path native-GOP rebuild — the failure unwind (after emergency FLR) silently skipped the rebuild block; it now runs the same `gop_native::recover` (reconnect=off arm first; a failed rebuild leaves the console exactly as bootmgfw left it). This is the only CSM-safe recovery for failed boots (generic ConnectController hangs under CSM, #107) and the fix path for the "internal-panel brightness locked at 100%" class observed on the G614JV. The EBUSY-refusal path keeps the dark handoff (deliberate). Honest boundary: both fixes live on failure paths disjoint from the success path (zero behavior change on normal boots); the failure-boot silicon A/B waits for the next G614JV round.
- **small-WPR becomes the Turing default** (960 KiB heap, the [Cyridd cmpunlocker](https://github.com/Cyridd/cmpunlocker) 40HX CPU-RM recipe — the original material; our gap analysis vs it = [docs/turing-cpu-rm-gsp-off-2026-11-30.md](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/docs/turing-cpu-rm-gsp-off-2026-11-30.md); accepted by both driver stacks on silicon, attempts 7/8). **In theory Turing no longer needs forced GSP mode**: the earlier "legacy init TDR/Code 43" matrices were all produced under the big-WPR geometry — the rejection was an empirical artifact of the large-heap placement, not gate-state dependent; under small WPR, both the legacy stack (`EnableGpuFirmware=0`) and GSP-ON accepted the unlock end-state first try. **Our finding: 13 writes + small WPR all green — the driver does not reject the card over the PLM gate state** (attempt11, the doors-13 chain: all three door writes landed and the handoff was still accepted — the second silicon nail for the gate-shape inference). `wpr = big` kept for TU11x discrimination/regression control.
- native-GOP rebuild skipped when the target never owned a console child (#261, harmless no-child probe silenced).
- diag feature profile: surgery + observers compiled in, payload excluded at compile time (#279).
- PR #161 (community): SAMPLE identity gate + STOP selector knob + BridgeMaster fixes (STOP retired in the rc8 sweep, identity gate retained).

## 2. rebar promoted to supported (introduced rc8 → stable this release, [D#293](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/293))

**Turing rebar + unlock one-shot boot is now a supported feature** (no BIOS mod, replayed every boot, no persistent DXE; announcement and field results in [D#293](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/293)).

- **Mechanism**: `rebar = <target>/<advertise>` (always the slash form, 0 = don't write that side) writes 0x610 (advertise) + 0xBC0 (select) via the XVE MMIO mirrors inside the claim+SBR window — the NV_30_DXE template, address identity proven (config 0x610 == BAR0 0x88610); ECAM-direct fallback route (RSDP→XSDT→MCFG). **SBR is built into every rebar arm** (the XVE page is reset-gated; without SBR the boot hard-hangs, measured). TU106 bench full chain: **SS unlock + 32G BAR1 in one boot** (VERDICT UNLOCKED + canary intact + 32G live).
- **21 bench rounds of mechanism knowledge** (archived in [D#293](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/293) + evidence): the four-boundary safety domain (select ≥4096M Code 43 / select ≠ factory 256M / advertise ≤32G / advertise overflow = allocation corruption); the Code-12 causal chain closed (the root-port A167 57.7G residue window was a false suspect; the budget rule = placement demand follows advertise); the CPU-render-fallback criterion = "factory BAR layout unmodified" (only the factory 256M retains it); GSP mode = same Code-12 family as legacy; the rebar_then_tx combined-delivery path (a second SBR re-latches the written pair away — field lesson).
- **Hibernate (S4), stated honestly**: on the maintainer's own bench (ASUS Z170-A + QTJ1 + 2070 — a board without native rebar support), rebar-state S4 resume hung (Kernel-Power 41, n≈2, 100%); **community evidence (D#293, OmoriRay: RTX 2080 Ti / Z790M / Win11 26200 / 621.40 / GSP 620.73.04, rc8) shows dual unlock → S4 → resume to desktop succeeding**, including the strictest cell (dual unlock before hibernate → dual unlock on the resume boot, EFI log unlock=true + canary=intact). With both sides on the table, the hang looks like a bench-specific edge case (suspects: an old rebar-incapable platform + a modded CPU), not a property of the feature — under continued observation; new data points welcome in [D#293](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/293).
- **Family coverage**: the code path is open to all families (no family gate; MMIO/ECAM routes); silicon-proven on TU106; the register face exists on all four families (0x88bbc cold reads: TU106/GA106/multiple AD106 rigs/AD107); GA/AD write-side has zero silicon rounds (30/40 series have official ReBAR and this pair is the standard capability control face — expected no worse than Turing, but treat as unverified until proven). AD10x beyond-table sizes (the 4090 64G class) do NOT use this lane — the CYA/CFG internal decode requires the SEC2 payload (falcgen `--gate bar1`).

## 3. falcgen 0.1.0 → 0.3.1 (payload generator, first shipped at rc8)

> **This is a fully-automatic attack-surface generator: write chain in, payload out.** Feed it one line of arbitrary `addr=value` pairs; it emits a bootable 64000-byte payload — frame grammar, gadget addresses, canary discipline and per-die frame budgets are all resolved by the generator; the human only writes policy.
> **Any target writable at ANY privilege level PL0–3 is theoretically generatable** — no matter which layer the PLM gate blocks host writes at: the write path is the signed firmware itself writing from inside heavy-secure through the fuse window — PLM-immune with arbitrary-address landing (eight address classes proven landed on the GA106 bench: 0x1480/0x1fa824/28/0x8203f0/0x820040/0x8200fc).
> **One boot attacks many targets**: up to **328 writes** per payload on the 20-series, **59** on the 30-series, **6** on the 40-series, plus unlimited host-side follow-up writes once the door is open — one shot = the whole chain, no loop-the-boot cycles.
> The four-family × three-mode matrix below is executed cell by cell, FIELD status labeled per cell — every cell behind the proclamation carries silicon evidence or an honest label.

- **0.1.0** (in-project G0–G3): position-independent fuc5 decoder (five dies, zero disagreements vs envydis) + gadget scanner + narrow interpreter (booter service protocol decoded end-to-end; the sig_size mystery closed = stock signature exactly 0x1000) + the synth frame-grammar engine (TU102/GA102/AD102 goldens reproduced byte-for-byte; TU116 = the first fully first-principles die) + gate presets (ss / bar1 2^n) + per-die frame-budget mechanical refusal + manifest sidecars + the manual.
- **0.2.0** (rc8): the FUC4 variant (bit-verified against the gp102 SEC2 plaintext oracle; OQ#20 closed — the Pascal lane has its input).
- **0.3.0**: composite walk census; the chain-replay harness (`--dmem-file/--start-pc/--start-sp`); the **pivot parameterized compiler** (CMP50 stockflow with arbitrary write chains, capacity 328 = the geometric bound IS the hardware bound, silicon-proven on TU106); pivot-cycle depth validators (tu102/ga102); the **six direct-entry grammar on four families**; the ga102 base-pivot (59); the restore gate (46-write cold-restore); the dive gate (FIELD-FAILED, marked deprecated); `--all-offsets` / `scan --dump` five-die exhaustive census; the `--marker` structural guard; per-die budget tables.
- **0.3.1** (2026-12-03 addendum assets): **TU11x ss golden terminal fix** — `Geometry::tu11x()` terminal word 0x7E9A→0x7E62 (the stock-completion block entry), the V67 dispatch byte-identical, restoring the full D66/CCB/D27 PRI/service release; the old park tail c79208ac read the 0x8E18 slot but never released it — unlock-green yet rejected by both legacy and GSP drivers (#286/#246/#280); the fix e33c2c23 is replay-green (6638 steps, clean 0x7EC6 exit + the full release IO), **FIELD-UNPROVEN pending a 16-series silicon round**. **tu10x `--gate six` upgraded to FIELD-PROVEN** (six-stackpivot: FF38 six-write dispatch + the full pivot terminal incl. 0xD27; TU106 bench H2 single-variable verdict, Windows GSP accepted). **sim defect fix**: `detect_lane` now auto-seeds the TU11x V67 grammar correctly (it previously used the six/four entry slots and swapped r0/r1 → run-away); `falcgen sim --family 16 --payload <ss golden>` replays faithfully with no manual flags.

### The four-family payload-mode matrix (every cell command executed; FIELD status per cell)

| Series | Family | Traditional | recipes six-write `--gate six` | pivot `--gate pivot` |
|---|---|---|---|---|
| 20 | tu102 | **2 writes** (golden b0ec9029) | **6 writes + pivot-terminal graft, FIELD-PROVEN** (TU106 bench H2 single-variable verdict 2026-12-03: six-stackpivot six writes read back + Windows GSP accepted; `--gate six` supports tu10x) | **2..=328 writes, FIELD-PROVEN** (TU106 bench unlocked) |
| 16 | tu11x | **2 writes** (golden e33c2c23, **0x7E62 stock-terminal fix 2026-12-03**; the old c79208ac park tail skipped the D27 release and was OS-rejected; replay-green / FIELD-UNPROVEN pending silicon) | **6 writes, replay-green / FIELD-UNPROVEN** (new this release; bench card staged for its first shot) | **0: census-closed on four paths** (no mov-sp carrier, no big-imm hop, all negative strides odd, positive strides can't clear the uncontrolled gap) |
| 30 | ga102 | **1 write** (golden 2a0aa1f8) | **6 writes, FIELD-PROVEN** (GA106 B5: canary 6/6) | **2..=59 writes, FIELD-PROVEN** (GA106 B6: depth59 59/59; write 1 structurally the PLM flip) |
| 40 | ad102 | **exactly 4 writes** (golden 44c36b2d; three AD106 rigs + family granularity) | **6 writes, FIELD-PROVEN** (AD107 G614JV first shot, all three proofs) | **0: five-wall closure** (four design walls + the silicon alignment wall EXCI=0x00acd59c) |

**PR #95 closed (superseded)**: the BAR1 capability is covered by `--gate bar1` (64G = the eight-card artifact cf3566d0; other 2^n sizes get UNPROVEN manifests) + arbitrary `--writes` + the `--gate six` combined package; loader unchanged (swapping the stick's family-slot file swaps the payload). The PR's loader-side automatic gating retires; the rails are the manifest preconditions + the bench identity-pinning discipline.

## 4. ssdiag 0.7.1 → 0.8.21

> **ssdiag and falcgen are the two ends of the same attack surface**: falcgen "writes" in the pre-driver window (payload synthesis); ssdiag "**reads anywhere and writes anywhere**" in-OS — `--target-offset/--value` arbitrary writes (write + readback verification), `--read-offset A/A-B` arbitrary reads over the same register faces with instant verification, and the in-OS replay of an unlocked state (`--reapply`) in one command.
> **Mechanism-research milestone: we found that `0x88899888` alone drops Turing FP16 (fp32acc) and FP32 back to half speed** — all eight 4-bit SS0 fields override-enabled with two fields set to the half-rate code (9 = enable bit + rate 1): a single value reproducing the factory cap shape — field-level controllability of the unlocked state, proven.
> **On those two paths, Turing in theory reaches full speed with SS0 alone** (SS1 is irrelevant to them).

- **Late 0.7.x**: output engineering (badf coloring that survives colorless consoles, offset columns everywhere, multi-column refactor); the G614JV full-dictionary first sample (the first complete Ada capture); GB206 TPC CTRL row; SLPIEX/RAM layout forensics; the #237 disassembly round (12-GPC arrays, Ada RECONFIG/ROP faces, clock trims, override pairs, PLM bits, the first GB20x PES decode).
- **0.8.0-0.8.3**: the VBS secure-PCI tier gate (ECAM probes refused, 0x1EA, #244; grounded in SDEV+VBS; fail-closed when the VBS value is absent); the RTD3 policy line + `disable-rtd3.ps1`; IFF_RECORD row ranges + MAGIC_D dual-bit faces.
- **0.8.4-0.8.6**: FBPA_TRIM rename (#237 round-5 DEF-window closure); TPC face-semantics erratum (formula verified on five dies); the SM_OVR sweep + OBJFUSE_248 face + bank-A relabel.
- **0.8.7-0.8.8**: `--fuserows` physical fuse-row capture (GA106 first → consumer-die guards → `--fusebase` opens Turing; the AD107 832-row first capture; the three-generation row domain closed).
- **0.8.9-0.8.11**: `--target-offset/--value` arbitrary write (write + readback verification, the #286 in-vivo vehicle) + `--read-offset A` / `A-B` arbitrary reads.
- **0.8.12-0.8.13**: `--bar1-scan` (real usable BAR1 measurement: config 0xBC0 + 0x610 readback + a 15-offset saturation boundary scan); `--bar1-scan-write` (live-GPU write-differentiate probe, ≤16 bytes for microseconds).
- **0.8.14**: per-pid driver extraction (concurrency race fix).
- **0.8.15-0.8.18**: per-die IFF domain bounds + over-domain degrade; IFF op-grammar roles; the GB20x fuse-block PLM-gate verdict (wording scoped to professional parts); IFF semantic tags.
- **0.8.19**: L2_FBP predicate walks enabling LTC_FBP bits (the 4050L half-FBP 0xf0 solved) + OPT_ROP_L2_DEFECTIVE_FBP@0x821220 decode + the ada-trim two-layer verdict (_CP mirror = OPT∩DEFECTIVE).
- **0.8.20**: the fuserow FF grammar verified byte-identical on 10 cards / 6 dies + device-id packing controls.
- **0.8.21**: RIR macro read default-on (`--no-rir` opt-out, no die gate) + GA100 Kate map full-field verification.
- Companion `diag-unlock.py`: the arbitrary-write mode, the IFF bound port, the full FUSE DECODE port (FF/IFF grammar, 11-bit device-id control, GA100 Kate fields; byte-identical on 8 archived captures).

## 5. Maker / assets / txini / sim / bench

- **Maker**: one-key install (`-InstallTo`); the build-time marker menu; GSP payload provenance records (gsp-gate.txt + nvuu-stick.json); tx.ini generated by default + the three-way ask + bidirectional conflict sweep + `--legacy-markers`; the dual-layout BOOTX64 probe + intermediate cleanup (#270/#271); the nested-only zip layout (#142); family aliases (ga10x/ad10x) + `--family` comma lists; the staleness guard; tty-gated colors; maker-tests.
- **Assets**: verified_line coloring + the generate-step lines; the rc4 dual rebuild; rebuilt dual-platform at 2.2.0 (zero code changes since rc8).
- **txini**: new workspace crate (no_std, marker-conflict resolver, 17 host tests).
- **Sim**: payload write-chain scenarios through the PLM privilege model (24 commits).
- **Bench**: bench_v2 multi-GPU (`BENCH_GPU_ID` pinning + empty-sample guards, community PR #313 merged).

## 6. Compatibility matrix and community records (the docs bulk)

- **Family coverage**: the first 16-series unlock (1f82, #151) → **GTX 16 promoted to all-models asset-level support** (OS-side acceptance pending); the 20-series verdict tightened to **fully compatible**; new hardware points: 2482×3 / 2486×2 / 2487 / 2488 / 24a0 / 27e0 / 2717 / 2757 / 2782 / 2860 / 28a0 / the GB205 professional card; 2208 quad-card on ThreadRipper 2950X/X399 (#312 verification round); the 2205 VM/VFIO first point (#310); the 2204 Linux OC-recovery control.
- **Platform side**: X470 / B550M-K / A520M / B450 / Z77 / Z170 / X99 / B850 / H610M recorded; the Secure Boot + BitLocker three-act experiment (the MOK hash-enrollment route) + the first Riot Vanguard coexistence proof (D#243); the TB eGPU dual proof (#244) and the **tunnel-eGPU model overturn** (D#297: FINAL completes with the tunnel attached; the hang relocated to the post-Exit FWBM phase).
- **Persistence knowledge**: firmware ACPI-D3-off 100% retention (G614JV hybrid) + the RTD3-key boundary (tri-mode hot-switch machines lose the iGPU-only mode); the S0ix 249D counterexample (#99 layering); unlock surviving a driver upgrade (610→621.40); Linux rebind+RmInitAdapter leaves AON intact (the GA102 desktop = the first GA10x Linux-persistence datapoint); Windows restart drops the unlock, replay restores it (#269); #148 re-characterized (the "devinit rewrite" misnomer corrected + the no-reset timing).
- **FAQ expansions**: quantised LLM/VLM expected gain ≈0 and the W4A16/Marlin path (#301); FP16acc/FP32acc errata (#306); tflops chart corrections (the Ampere column doubled, GA100 rows were half rate, the invented FP8 row removed, the RTX 5050 added); the brightness-failure two-form archive (dark handoff → 100% lock vs legacy reconnect → 0% black) with the stale "use reconnect=off" advice corrected.

## 7. Research verdicts archived (evidence, 141 commits)

- **The TU106 pivot season (15 attempts)**: the CMP50 stockflow architecture FIELD-PROVEN (attempt5 unlock; attempts 9/10 depth 150/328 — the geometric bound IS the hardware bound); attempt14 delivered stockflow six-write capability; attempt15 falsified the meta-keying hypothesis; the 0xC000 stack-underflow boundary lesson (documented only in the CMP50 patch comments — closing a lane without its constraint floor = over-convergence).
- **The GA106 bench season (B1-B8)**: unlock 4/4; six-write canary 6/6; pivot WITNESS 59/59; **no-FLR ruled architecturally unreachable** (B7: a fired heavy-secure SEC2 can only be stopped by FLR or power loss); negative control B8 (the 44-gate cold restore = a normal in-system SS unlock → **the GA10x unlock face = one gate + two selector writes, nothing else**).
- **The AD10x bench season**: the six-write lane FIELD-PROVEN (AD107 G614JV first shot, all three proofs; family-portable AD102→AD106×3/AD107); the AD102 pivot **five-wall closure** (four design walls + the silicon alignment wall — falcon pc fetch masks the low 2 bits, a core-level behavior not Ada-specific); the dive probe FIELD-FAILED; the depth-bound instrument primitive-dead; the die attribution corrected (the 40-series bench = G614JV AD107 0x197000a1).
- **gen2/XP3G probes**: the knob is down-only (Gen4 advertisement unraisable; Turing Gen4 = hardware non-support); S4-volatile (Gen3 fully restored); the Gen1 direction closed.
- **PSTRAPS probes**: the in-OS SET0[15:14] silicon mask (the 8GiB ceiling); driver reload retains straps but never re-assigns the BAR1 window; warm reboots wash straps → the DXE vehicle is the sole path.
- **Blackwell**: the GB202 PLM gate + the SW_SCRATCH[0x21] writer adjudication (Blackwell internal firmware; the host never touches index 0x21); the GB205 prom-bit walker (#289).
- **Pascal**: the gp102 SEC2 = plaintext fuc4 (OQ#20 closed); the TLV parser identified.
- **fuserow**: the three-generation row domain closed (3060/4060L/2070); the quad-A6000 same-SKU variance map; GA100 Goldilocks/Kate maps.

## 8. Documentation

New documents: tx-ini.md (the ini spec + retirement tables), plm-and-rate-decode.md (the PLM bitmap / SS0 rate-code / fuse-permission explainer), pivot-research.md (five walls / the alignment wall / the TU116 census §8), gate-inventory.md (five-die census + the eight smashing boundaries + write-budget physics), falcgen-manual.md (the four-family matrix); the bilingual readme/faq/csm-compat expanded substantially. PRs merged: #258 (collect_compat hardening), #309 (tflops keyboard focus), #310 (2205 VFIO), #313 (bench_v2 multi-GPU). PR #95 closed (superseded).

## 9. Known issues and boundaries

- **Handoff EBS-stage hang (a small number of special machines)**: a few users on specific machines report a hang at the ExitBootServices handoff stage with a fully-green transaction ([#198](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/198)/[#239](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/239)/[#242](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/242) Lenovo cluster; #242's zero-write A/B — the timeout boot ran both OSes fine while the confirmed boot hung — narrowed the suspicion to "the unlock state + post-FLR device state × that machine's firmware/EC"). **Multiple ablation rounds have not yet directly isolated the real difference** (the ablation ladder, the D#297 model overturn, and the EBS watch are all archived). **Affected users should temporarily use v2.1.5** — multiple users report that v2.1.5 has no problem on these special machines. No damage is possible (volatile overlay + full unwind + short power-press recovery).
- S4 hibernate: the rebar-state hang looks bench-specific (stated honestly in §2); pure-SS hibernate is unaffected.
- TU11x legacy handoff dies in both shapes and GSP-RM rejects PLM-open (#246/#280) — 16-series OS-side acceptance is the top observation point; the six-witness discriminator is unaffected.
- The EBUSY-refusal path keeps the dark handoff (deliberate: no FLR, no MMIO writes, the display engine never left the boot-GOP state).
- GB20x has no SEC2 carrier (structurally closed); 16-series pivot census-closed; 40-series pivot closed by five walls.

## 10. Upgrading

- From 2.1.x: swap `EFI/BOOT/BOOTX64.EFI`; old marker sticks are fully compatible; migrating to `\tx.ini` is recommended (an arm set in both ini and marker refuses to boot and lists the conflict). From pre-2.1.11 sticks: rebuild with the new maker first (the zip layout was fixed, #142).
- Stick building: `make-usbroot.ps1 -Family all` (all three families) or `-Family 30,40` as needed; NVIDIA firmware is not distributed — regenerate from the pinned public packages at build time.

---

## Addendum (2026-12-01): Secure Boot certificate kit

`tools/make-secureboot-cert.ps1` / `.sh` (attached as v2.2.0 assets, checksums appended to `SHA256SUMS.2.2.0`): one command generates a per-machine code-signing certificate, exports the DER `.cer` for db enrollment, optionally signs `BOOTX64.EFI` in the same step, and prints the walkthrough. The certificate/signing chain was exercised locally (PowerShell 5.1 native + Git-Bash); the firmware db-append itself remains unreproduced. See FAQ #secureboot, "Step 0 automation".
