# Staged transaction workflow: read-only → agitate-only → TX (community practice, issue #334)

[中文](staged-tx-workflow.md) · [community record #334](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/334) · [evidence](evidence/2786-b550-334/README.md)

> This page turns the field workflow in [#334](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/334) into a reusable tutorial. The core is three stages: **read-only sampling → agitate-only zero-write control → real TX**. The fourth stage, "internal FAT32 partition + automatic replay", is a resident deployment shape chosen by the reporter; it **deviates from the project's no-resident-boot-entry stance**, is recorded here as a field report, and is not an official recommendation. Use it at your own risk.
>
> Intended audience: users who already have the official USB / one-time Boot Override flow working and want to validate or deploy **the same machine** systematically. It is not a cross-model or cross-BIOS guarantee.

## 0. Preconditions and stop rules

- Official v2.2.1 or newer; every asset passes SHA-256; `BOOTX64.EFI` matches the release.
- Get the **USB + one-time Boot Override** flow working first; do not start with an internal partition.
- Pin the card identity: PCI ID, SUBSYS, VBIOS, BDF. On multi-GPU machines use `tx-select-bdf.txt` to pin the target.
- Firmware: UEFI, CSM off; Secure Boot handled per the project routes; on Gigabyte B550 use **BIOS → Save & Exit → Boot Override**, not F12 (#146's 1024-descriptor pool and the BBS-popup path).
- Save `loader.log` after every run. After a failure, **do not retry in the same session**; power off and recover through the local Windows boot path.
- The unlock is a volatile override: it is replayed by the loader on every boot. Power loss, Fast Startup resume, S3/S4 all lose it.

## 1. Stage 0: read-only sampling (zero writes)

Boot the official **read-only EFI** (e.g. `BOOTX64.EFI.readonly.2.2.1`) from USB / Boot Override. With no key for 30 s it proceeds in read-only mode.

Check the log for:

- `PREFLIGHT: CSM not detected (pure UEFI boot)`;
- `SAMPLE PMC_BOOT_0`, `FEAT 0x823804` (cold PLM, usually `0xffffff8f`; **GA/Ada address** — the generic flow assumes GA/Ada; on Turing/20-series the real FEAT_PLM is `0x409650`, not `0x823804`), `FEAT_READOUT_1`, `WPR2_LO/HI`;
- the `FEAT sweep` ok / badf / all-ones counts;
- the `CHAIN-MEMMAP` total descriptor count and largest block;
- `CHAIN-BOOT: firmware's first Windows target` and `StartImage`;
- Windows booting normally.

This stage writes nothing to the GPU. Its value is the machine's **cold baseline and memory map**, plus proof that the loader can chain back to Windows.

## 2. Stage 1: agitate-only zero-write control

Use the TX build with only the control arm enabled:

```ini
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
agitate_only = true
```

Confirm with Space (or an armed marker per your team's policy). This stage performs the real detach / claim / DMA / GOP rebuild "full surgery", but the contract is **zero BAR0 writes**.

Check the log:

```text
TX-AGITATE: FINAL: surgery complete, all DMA released, bridge BME restored - ZERO BAR0 writes performed (contract)
SELECTOR RESULT: agitate-only control complete (zero GPU writes by contract)
```

`HANDOFF-OUT` SS0/SS1/PLM/READOUT should match **that boot's entry values** (do not treat cross-boot SS values as a fixed stock baseline); Windows should boot normally.

Distinguish the two zero-write controls:

- **30 s no-key ABORT**: the confirmation gate aborts before any surgery;
- **agitate-only**: full surgery, zero BAR0 writes. This is the stronger pre-flight control for a real TX.

If this stage fails, stop; do not proceed to a real TX.

## 3. Stage 2: manual real TX

Remove `agitate_only` from `tx.ini`, keep `chain_target`, and confirm with Space.

Check the log in order:

```text
TX: fwsec ok (WPR2 verified)
TX: booter fired
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
POST-FLR: verified (selectors survive AON)
CANARY-SET ... readback ok
NATIVE-GOP: complete (display path verified)
POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact
HANDOFF-OUT: ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
CHAIN-BOUNDARY: StartImage enter
```

> **Turing / 20-series exception:** the log template above assumes GA/Ada. Turing skips FLR by default, so there is normally no `POST-FLR` line (it appears only with the explicit `\tx-force-flr.txt` control arm, which does not guarantee the unlock survives); Turing's real FEAT_PLM is at `0x409650` (see Stage 0).

After Windows boots, run a **same-script A/B** if you have a locked baseline: FP16/BF16/TF32 should rise, strict FP32 should stay flat. Without `ssdiag`, this is performance evidence only, not an in-OS register read-back; if you are willing to load the temporary driver, `ssdiag` is the stronger criterion.

## 4. Stage 3 (optional): internal FAT32 data partition

> This stage is the **resident shape chosen by the #334 reporter**, not an official project recommendation. Whether firmware enumerates a non-ESP FAT32 partition is vendor-dependent; if it does not, go back to USB.

Preconditions: read-only disk inspection, a full backup, and a recovery medium. **Do not** shrink C:, move Recovery, or reuse an undersized Windows ESP for this.

What #334 did:

- The Windows SSD already had **1,732 MiB unallocated** at its end; a **512 MiB GPT Basic Data partition, FAT32**, label `NVUU_TEST`, was created there, leaving 1,220 MiB unallocated; existing Windows partitions kept their sizes, offsets, types and identifiers.
- The Windows ESP was only 100 MiB with ~58 MiB free, less than the ~**81.1 MiB** TX runtime layout, so the ESP was not used.
- Volume-root layout (`*.bin` and `tx.ini` must be at the **root of the volume containing the loader**, not in `usbroot/` or beside the EFI executable):

```text
volume root/
  EFI/BOOT/BOOTX64.EFI
  booter_load_ad102.bin
  fwimage_ad102.bin
  fwsignature_ad102.bin
  gsp_boot_ad102.bin
  gsp_boot_desc_ad102.bin
  scrubber_ad10x.bin
  v67-ad102-four-plm.bin
  nvuu-stick.json
  tx.ini
```

- Read back every copied file's SHA-256; keep the reference USB untouched and physically disconnected.
- Enter firmware Setup and check for `UEFI OS (<your disk>)`; in Windows, `bcdedit /enum firmware /v` must show it pointing at the new volume and `\EFI\BOOT\BOOTX64.EFI`. **If firmware does not list the partition, stop and keep using USB.**
- From that entry, repeat Stages 0–2 using **one-time Boot Override**; save every log and check `SELECTOR RESULT`, `HANDOFF-OUT`, `CHAIN-BOUNDARY: StartImage enter`.

## 5. Stage 4 (optional): automatic replay

Only after Stages 0–2 pass from the internal partition and the manual-TX Windows performance check passes, switch to automatic:

```ini
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
i_know_what_i_am_doing = 10
```

- **Any key during the 10 s countdown aborts**; no key means automatic replay, then the pinned Windows loader.
- Before changing boot order, use `bcdedit /enum firmware /v` to identify every entry by **target volume + EFI path**; adjust with `bcdedit /set {fwbootmgr} displayorder ...` using the actual IDs and read it back.
- Keep Windows Boot Manager second; do not delete or rewrite any existing entry; do not convert it into an `osloader`/`BOOTAPP` entry.
- Recovery: Setup → Save & Exit → Boot Override → Windows Boot Manager, bypassing the unlocker; keep the USB and a backup.
- Test both **automatic cold boot** (Shift + Shut down, 30 s power removal, then power on) and a normal Windows **Restart**. For both, read the log for `CONFIRM: 10s armed countdown elapsed - PROCEED`, `TX: fwsec ok`, `SELECTOR RESULT`, `POST-FLR`, `HANDOFF-OUT`, `StartImage`; do not judge by "Windows came up" alone.

## 6. Acceptance checklist

- EFI: `WPR2 verified`, `booter fired`, `SELECTOR RESULT`, `POST-FLR verified` (Turing/20-series skips FLR by default, so no `POST-FLR` line; it appears only under the `\tx-force-flr.txt` control arm and does not guarantee unlock survival), `CANARY intact`, `NATIVE-GOP complete`, full `POST-GOP`, `HANDOFF-OUT` three booleans true, `StartImage`.
- Memory map: record the total descriptor count and largest block; #146's 1024-entry pool is a hard line, and the >950 WARNING must be read. On Gigabyte B550 keep using Boot Override; do not treat F12 as equivalent.
- Performance: same script, same driver, same power limit; strict FP32 control should stay flat; label cross-boot baselines honestly.
- Safety: SB/BitLocker state, recovery key, backup, USB, and the direct Windows boot path all within reach.

## 7. The #334 worked example

| SSD stage | Entry | Descriptors / largest block | Result |
|---|---|---:|---|
| 1 read-only | Boot Override | 352 / 2670 MiB | sampling + Windows normal |
| 2 agitate-only | Boot Override | 439 / 2423 MiB | full surgery, zero BAR0 writes + Windows normal |
| 3 manual TX | Boot Override | 361 / 2423 MiB | selectors/canary good at handoff + Windows normal |
| 4 automatic cold | internal partition + 10 s | 324 / 2712 MiB | automatic TX + Windows normal |
| 5 normal Restart | internal partition + 10 s | 324 / 2712 MiB | automatic TX + Windows normal |

Performance (8192² GEMM, PyTorch 2.14.1+cu130, 10 warm-up + 100 iterations, median of three series; locked baseline 12-11, unlocked values 12-12):

| Mode | Locked | Manual SSD TX | Automatic cold | Automatic vs locked |
|---|---:|---:|---:|---:|
| FP16 TFLOPS | 62.41 | 86.95 | 86.94 | +39.3% |
| BF16 TFLOPS | 62.97 | 90.14 | 90.45 | +43.6% |
| TF32 TFLOPS | 31.10 | 45.75 | 45.58 | +46.6% |
| FP32 strict TFLOPS | 20.39 | 20.56 | 20.52 | +0.6% (control) |

Automatic cold boot reached `StartImage` ~**13.2 s** after loader start (including the 10 s countdown), not total desktop startup time. After `StartImage`, driver 621.47 was healthy with problem code 0; there was no in-OS register read-back, so the performance remains application-level evidence.

## 8. Boundaries

- One machine, one card, one BIOS; whether firmware enumerates an internal FAT32 partition is vendor/model-dependent, not a general guarantee.
- Resident BootOrder + automatic replay is the reporter's chosen shape and **deviates from the project's no-resident-entry discipline**; it is a field record, not an official recommendation.
- Untested: S3/S4, normal Shut down + Fast Startup resume, long-term stability, Ubuntu boot after the final order change, out-of-band recovery.
- A successful normal Restart proves "Restart replays"; it does not prove "reboot without replay retains the unlock", and does not answer the Fast Startup/S3/S4 loss questions.
- No `ssdiag` / kernel-driver register read-back; performance is an A/B, not an `UNLOCKED` register verdict.
- No VBIOS flash, no Windows ESP payload write, no NVIDIA driver modification.

## 9. Related

- [#334](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/334): original report + 2026-12-12 follow-up; evidence zip SHA-256 `9d6cc6413571c8d96748a17eac899f73225e86e61ccef59291bfea4c2a419e10`.
- [Evidence](evidence/2786-b550-334/README.md): original four-run logs and follow-up summary.
- [#146](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/146) / [handoff-lowmem](handoff-lowmem.en.md): 1024-descriptor pool and boot-entry path.
- [CSM compatibility](csm-compat.en.md), [`tx.ini`](tx-ini.md), [FAQ safety](faq.en.md#safety).
