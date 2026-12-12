# v2.2.1 — Emergency patch: Insyde handoff-hang family (`\usbroot` retry) and GA107 GSP reset EIO

**This is a patch release on top of v2.2.0 (2026-12-01, `cf5f5c2`).** It carries only the two loader fixes already completed on main, plus the marker-gated/diagnostic increments that landed after 2.2.0; there is **no firmware-format, asset-format, or default write-path change**. The two fix commits are `164b1f8` (retire the issue-#139 `\usbroot` subfolder retry) and `c560b5e` (move the DMACTL scrub poll after the BCR→Falcon switch, issue #329).

Assets: `BOOTX64.EFI.2.2.1` (TX transaction build), `BOOTX64.EFI.readonly.2.2.1` (read-only negative control), `nv-uefi-unlocker-v2.2.1.zip` (maker kit, **ssdiag not included** — antivirus false-positive isolation policy), `ssdiag-x86_64-windows-0.8.24.exe`, `falcgen-x86_64-windows-0.3.1.exe` + `falcgen-x86_64-linux-0.3.1`, and the two Secure Boot certificate scripts. Verify with `SHA256SUMS.2.2.1`.

---

## 1. Fix 1: retire the `\usbroot` subfolder retry (Insyde handoff-hang family)

**Affected machines**: Insyde-firmware laptops in [#198](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/198) / [#239](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/239) / [#242](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/242) / [#327](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/327) / [D#297](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/297). The common symptom is a fully green transaction followed by a black screen/freeze at the OS-loader handoff.

**Root cause**: the `\usbroot` subfolder retry introduced in the 2.1.9→2.1.10 window (`2ba4d37`) re-entered the reader while the outer exclusive `SimpleFileSystem` open was still held; the inner open returned `EFI_ACCESS_DENIED`. That Insyde firmware then left a state invisible in the log, which only bit when the OS loader performed its own filesystem/protocol operations. The #242 negative control (arm B, retry removed) differs from the clean build by exactly **three `\usbroot\... fs open failed ACCESS_DENIED` lines** — a clean single-variable localization.

**Fix**: `164b1f8` retires the retry entirely. It could never succeed structurally (the outer exclusive open was still held), and no stick in the field ever succeeded through it. A stick that still carries the folder one level down is now named by the family-asset precheck in `main.rs` ("assets are NOT at this stick's volume root … copy the CONTENTS"); the card is then skipped, **no transaction is attempted at the wrong location and no register is written**.

**Field status**: the #242 reporter's self-built main (retry retired) first reached Linux `VERDICT: UNLOCKED` (PLM/SS0/SS1 all correct), while the same build's Windows side relocked; ssdiag reported `RTD3 policy = absent` + canary cleared, matching **RTD3 runtime D3**. He then retested the **official v2.2.1**: both Linux and Windows read `UNLOCKED` (2026-12-08; issue closed). The two runs were not a controlled A/B — display mode, cold/warm/S4 boot, RTD3 key state, and the self-build commit/asset provenance were all uncontrolled — so we do not attribute the self-build's Windows relock to the usbroot fix or to the loader version. The handoff hang itself is fixed by v2.2.1. **#327 (Acer PHN16-72, AD107 `28e0`, Insyde V1.16) was retested on the official v2.2.1 in both hybrid and dGPU-direct modes on 2026-12-12 and passed**: both boot Windows 11 with `VERDICT [ada]: UNLOCKED` and canary intact; the large left-third corruption in the dGPU-direct round is gone. The other Insyde machines ([D#297](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/297)/[#198](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/198)) have not yet returned retests, but the mechanism is the same.

**Action**: users on 2.2.0 with these machines only need to replace `BOOTX64.EFI` with `BOOTX64.EFI.2.2.1`; **staying on v2.1.5 is no longer the recommendation**. For the Windows relock, follow the FAQ's RTD3 routes (Nvidia-only display mode + `EnableRuntimePowerManagement=0` under the correct display-adapter key).

## 2. Fix 2: GA107 GSP reset EIO (DMACTL poll ordering)

**Affected machine**: [#329](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/329), Yeston RTX 3050 6GB (GA107, `10de:2584`), Dell OptiPlex 5060 / Q370 bare metal. The symptom is `Falcon reset begin: base=0x110000` followed by `poll inaccessible: reg=0x11010c last=0xbadf5620` → `TX: transaction failed: EIO`, aborting before any selector write.

**Root cause**: the DMACTL scrub poll shipped in 2.2.0 (`6c1d36b`, offset corrected by `8eced5c`) ran **before** the BCR→Falcon switch. On GA107 the engine reset leaves BCR at `0x110` (RISC-V selected); while RISC-V is selected the Falcon PRI block reads `0xbadf5620`; `poll_us` treats any badf read as a hard EIO (`timeout_is_failure=false` only covers budget exhaustion), so `falcon_reset` aborted before the one operation that releases the lockdown. The SEC2 scrubber path hit the same EIO but its caller tolerates it; the GSP/FWSEC path is fatal.

**Why 2.1.11 and earlier were fine**: v2.1.11's `falcon_reset` had no DMACTL poll — reset pulse → HWCFG2 bit12 scrub wait → read hwcfg → BCR switch/park → chip id. #195 (v2.1.10) and #277 (v2.1.12-rc4, 2026-11-18) both predate the 12-01 poll commit. GA102 does not trip on the same v2.2.0 (#323 is fully green) because its DMACTL is readable post-reset; GA107 is the die that locks.

**Theoretical confirmation (basis for this release)**:

1. The upstream HAL table maps GA107 to `kflcnSwitchToFalcon_GA102` (`g_kernel_falcon_nvoc.c`), whose comment reads **"Switch the core to FALCON. Releases priv lockdown. Should not be called while in reset. See bug 200586493."** (`kernel_falcon_ga102.c:123-127`).
2. The kernel's `kflcnReset_TU102` order is PreResetWait → ResetHw → WaitForResetToFinish → **SwitchToFalcon** → write FALCON_RM (`kernel_falcon_tu102.c:174-192`); the GA102 scrub wait reads HWCFG2 only (`kernel_falcon_ga102.c:254-269`) — the DMACTL poll is a Turing-only add-on.
3. v2.1.11's own `falcon_dma_unblock` already wrote and read back `base+0x10c` right after `falcon_reset`; #277's GA107 completed the full chain on that code — **post-switch DMACTL readability on GA107 was already field-proven by 2.1.11 itself**.
4. `c560b5e` moves only that poll after the BCR switch block. Before the switch there are still only the HWCFG2 wait, the `hwcfg` read and the BCR reads/writes — all readable under the lock (the #329 log shows this). The Turing `switch_to_falcon=false` path parks BCR and stalls 10 ms, covering the ~20 µs scrub window measured in PR #294; the poll stays before the first ucode write. All five reset call sites are covered.

**Verification**: `cargo xt` is green; the sim library has 175 tests including the new causal pair **t47** (fixed order → switch releases the lock → poll reads a real value → full-chain green) and **t48** (old order → `poll inaccessible reg=0x84010c last=0xbadf5620` → phase EIO). `cargo efi-tx` builds. **The #329 reporter has since confirmed the official v2.2.1 on the same machine**: both Falcon resets passed, FWSEC/WPR2 verified, the selectors survived the PCIe FLR and Windows driver init; FP16 14.25→23.61, BF16 13.13→24.52, TF32 6.08→11.80 TFLOPS, numerics identical to stock. The Secure Boot + BitLocker reproduction uses FAQ **Route B (MOK + shim, key enrollment)**: the firmware `db` verifies the Microsoft-signed shim only, the shim verifies the loader with the user's MOK in `MokList`; `PK/KEK/db/dbx` untouched, Secure Boot stays on, BitLocker stays on. Field record and reproduction-package summary: `docs/evidence/issue329-ga107-dmactl-lock/`.

**Action**: 30-series users (especially GA107/RTX 3050 6GB) should replace `BOOTX64.EFI` with `BOOTX64.EFI.2.2.1`. Expected log: `Falcon reset: BCR before = 0x00000110` → `BCR after switch = 0x00000001` **before** any DMACTL polling; no `0xbadf5620` at `0x11010c`/`0x84010c`; the transaction proceeds to `fwsec ok (WPR2 verified)` → booter → selector readback.

## 3. Other loader increments from 2.2.0 to 2.2.1 (no default-behavior change)

- `\tx-tolerate-spin.txt` (#286): when the booter wedges on a starved read-type service doorbell but the pre-FLR readback shows the PLM write landed, explicitly skip the emergency FLR and hand the unlock + release to the OS; **marker-only, default off**.
- **tx-rebar divisibility guard + pre-write BAR1 readback ([D#324](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/324))**: both the `mmio` and `ecam` routes read BAR1 base (cfg `0x14`/`0x18`) **before any write**, and the target aperture must **divide** the base (`base & (size-1) == 0`); otherwise they emit `REBAR: REFUSED`, log the base plus its largest power-of-two factor, and leave **advertisement and control completely untouched**. [D#324](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/324)'s `0x50000000` (5×256M) was floored to 0 by a 2G target while the old implementation only read the control register, so "readback-verified" passed and the handoff hung; the guard moves the identification before the write. Active only in the tx-rebar arm; the parent-bridge window capacity is still not read — a base-aligned but window-starved machine can still fail (noted in `docs/tx-ini.md`).
- POST-BOOT WITNESS-TU10X: `0x1480-0x148c` reset-witness readback (diagnostic).
- #286 pre-FLR ss readback: one extra selector readback before the emergency FLR on the booter failure path (diagnostic).
- Maker/asset tools rebuilt at 2.2.1; `falcgen 0.3.1` and the Secure Boot certificate scripts are byte-identical to 2.2.0 (same hashes).
- **falcgen 0.3.2 addendum (2026-12-09, #286)**: `--gate four` restored and the tu11x-only `--gate four-d27` added - the write-only `0xD27` release terminal (`0x8E18`/`0x8E08` as two fire-and-forget submits -> `0xCBD` -> `0x1CDD` -> `exit`, skipping the D66 header read and the CCB ack wait). two-d27 (PLM+WPR2_HI, `ed6e294a`) carries byte-identical writes to e33c2c23, terminal the only variable; it halts cleanly under total read starvation in the interp (667/1047 steps). Replay-green, FIELD-UNPROVEN.
- **falcgen 0.3.3 correction (2026-12-09, #286 round 2)**: 0.3.2's `four-d27` used the FF40-$r2 entry (`0xF938` left as fill); on TU117 silicon that dispatch never fired - `mbox0=0x47`, `plm=0xffffff8f`, no halt, the `__stack_chk_fail` spin (r3=fill), the same signature as TU106 round #4. `detect_lane` hardcoding `r3=0x6140` for FF40 was the sim blind spot; it now reads `r3=w(0xF938)` and reproduces the failure by default. 0.3.3 re-anchors four/four-d27 and the tu11x six to the field-proven **$r3 entry** (r3@`0xF938`, V1@`0xF940`, A1@`0xF944`); two-d27 `a09fd699`, four-d27 `65688370`, green under total read starvation (667/1047 steps).

## 4. Assets and verification

| Asset | Description | SHA-256 |
|---|---|---|
| `BOOTX64.EFI.2.2.1` | TX gated transaction build | `3aa2b2c36b2bcc51af8053718df68d5c696b4e7dcad472bd661d72e83deba976` |
| `BOOTX64.EFI.readonly.2.2.1` | Read-only negative control | `f3d3c1d188ee1b7364423d88b5eee3331665fe0df9e7c5b24f12059f2b959573` |
| `nv-uefi-unlocker-v2.2.1.zip` | Maker kit (8 members, incl. `EFI/BOOT/BOOTX64.EFI`) | `581fb4106a884c38f5a3b5049dab4aef88f32c3c396c35744068806eac19584e` |
| `ssdiag-x86_64-windows-0.8.24.exe` | In-OS read/write diagnostics (current main) | `38efa4da231ebbd38c39fd0c4a79857f1b1a3b18f0484a58ec39ddb69ccd32de` |
| `falcgen-x86_64-windows-0.3.1.exe` | Payload generator (same as 2.2.0) | `836fbf492d707e1cbb2e01045f50d6ec814430cd234f431cdc982213dc449634` |
| `falcgen-x86_64-linux-0.3.1` | Payload generator (same as 2.2.0) | `4f97a58b66b8b5a4da03f04221269b779b7be1d16e63a1e48828f11e5f4ea74b` |
| `falcgen-x86_64-windows-0.3.2.exe` | Payload generator (2026-12-09 addendum: four/four-d27) | `c6248a9ef14770e0163cb75c54212063d53313d67504ad50828ddbaa680f6b75` |
| `falcgen-x86_64-linux-0.3.2` | Payload generator (2026-12-09 addendum: four/four-d27) | `ac1c6ae76946e81bc3c1227f6d5318dd405644fe9201f670058fc4d01e2e8c58` |
| `falcgen-x86_64-windows-0.3.3.exe` | Payload generator (2026-12-09 correction: $r3 entry + sim blind spot) | `7b923574675d081c6db2d64b653ebdf5bc75e407c70492e85bf50c42034200f1` |
| `falcgen-x86_64-linux-0.3.3` | Payload generator (2026-12-09 correction: $r3 entry + sim blind spot) | `4d508e11f117b968ae15875a7fd9bf622bf1fb898ddb559c1d31914680ea896c` |
| `make-secureboot-cert.ps1` | Secure Boot certificate kit (same as 2.2.0) | `33d23673607d7d597c6973823908c19a9f0e2f17965c96268677d7aeffe7b526` |
| `make-secureboot-cert.sh` | Secure Boot certificate kit (same as 2.2.0) | `de59cdcb7d9769850943e80526cea29e359858ada731ce1944ca28b83c474a33` |

`SHA256SUMS.2.2.1` covers every asset above (not itself). `SHA256SUMS.txt` inside `nv-uefi-unlocker-v2.2.1.zip` covers the seven extracted members; the zip itself is verified by the GitHub release asset digest.

**Build and verification**: source is the v2.2.1 tag commit (same commit as these notes); `cargo xt` is green across the workspace (sim 175 tests incl. t47/t48; assets/txini/romcore green); `cargo efi` (read-only) and `cargo efi-tx` (TX) both build with the banner self-reporting `v2.2.1`; TX binary string audit: `\usbroot{`, `absent at the volume root`, and `assets sit in a subfolder` all have zero hits. Release preparation touched no GPU and ran no real-hardware transaction.

## 5. Upgrade and rollback

- **Loader only**: replace the stick's `EFI/BOOT/BOOTX64.EFI` with `BOOTX64.EFI.2.2.1`, or use the identical file nested in `nv-uefi-unlocker-v2.2.1.zip`. The 2.2.0 asset set remains compatible; no need to rebuild the stick.
- **Secure Boot**: machines with SB enabled must re-sign the new EFI (or use the firmware's per-file trust route); do not mix in the old signed file.
- **Rollback**: replace it with `BOOTX64.EFI.2.2.0`; this release has no NVRAM/firmware/asset-format changes.
- **Verify**: the banner self-reports `nv-uefi-unlocker v2.2.1`; the first `loader.log` line proves which binary ran.

## 6. Known issues and boundaries

- **Windows relock after handoff (RTD3 / power event, a different mechanism)**: the EFI unlock is real, but Windows runtime D3 or a platform power/resume event can clear it; use the ssdiag `POWER: RTD3 policy` and canary lines as the discriminator. Follow the FAQ's relock section (Nvidia-only + `EnableRuntimePowerManagement=0` under the correct display-adapter key). #242's self-built package showed a Windows relock, but the official v2.2.1 read `UNLOCKED` on both Linux and Windows on the same machine; the runs did not control display mode, cold/warm/S4 boot, or RTD3 key state, so a single relock should not be attributed to the loader version. The maintainer bench (G614JV, AD107, hybrid mode) also sees cold reboot unlock but hibernate-resume no unlock — the volatile unlock is cleared by the resume/power path, and the loader only replays it on the boot path.
- **EBS-watch boot rows (not a defect)**: if small yellow/green (or blue) blocks appear during the Windows boot animation, check whether `\tx-ebs-watch.txt` is still on the stick root; yellow=EBS-NOTIFY, green=real `ExitBootServices` returned success. The green row is positive proof that the OS loader took over and completed EBS, not screen corruption; delete the marker (and optionally `\ebs-watch.log`) to remove it. See `docs/evidence/issue327-acer-phn16-28e0/`.
- **S4 hibernate**: the rebar-state hang still looks bench-specific; pure-SS unlock hibernate is unaffected (meaning no hang; for retention see the previous bullet — G614JV hybrid mode does not retain the unlock across hibernate resume).
- **TU11x (GTX 16 series)**: legacy/GSP OS acceptance still awaits 16-series silicon; the six-witness discriminator is unaffected.
- **EBUSY refusal path** keeps the dark handoff (deliberate: no FLR, no MMIO writes).
- If an Insyde machine still hangs on 2.2.1, that means a second mechanism — attach `loader.log`. If a GA107 still reports `0xbadf5620` EIO, attach the full log; readback is the only verdict.

---

## Relation to v2.2.0

The full 509-commit v2.2.0 changelog, four-family payload matrix, and maker/ssdiag/falcgen notes remain at the [v2.2.0 release notes](https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.2.0). This release is only the delivery vehicle for the two emergency fixes; v2.2.0's historical notes are not rewritten, and v2.2.0 remains available for rollback.
