# Headless / unattended replay: an OS-admin one-shot BootNext (not a resident installer)

[中文](headless-operations.md) | [English](headless-operations.en.md) · [Credits](credits.md) · [README](../README.en.md)

> 2026-12-31, written up from the [#454](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/454) exchange. Scenario: the target has no keyboard, no monitor and nobody on site (home server, remote workstation), while the unlock is **volatile** - every cold boot needs the stick transaction replayed. This document answers one question only: **what is inside the project boundary when there is no physical presence, and how must it be recorded.**

## 0. What "never touches NVRAM" actually covers

The hard rule ([AGENTS.md §1.4](../AGENTS.md)) constrains **the tool**, not the operator:

| Actor | Position |
|---|---|
| the loader (`BOOTX64.EFI`) | never writes NVRAM: no `Boot####` creation, no `BootOrder` change, no resident boot entry, no system-ESP write. Default build is zero-write ([CONTRIBUTING hard rule 2](../CONTRIBUTING.en.md)). |
| the OS administrator (a human, or a script a human wrote) | may create their own boot entry and use a one-shot `BootNext`. This is an **operator-managed recipe**; documenting it here does **not** make it an official installer. |
| the firmware itself | writes NVRAM independently of us: in [#465](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/465) the firmware auto-created a USB UEFI entry and put it **first** in `BootOrder` (`BootCurrent=0002`) while the loader wrote nothing; in [#370](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/370) an ASUS BIOS auto-added a `UEFI OS` entry after the first unlock boot. |

"the loader does not write NVRAM" therefore does **not** mean "this machine's NVRAM is unchanged". After the first run, diff `efibootmgr -v` before/after and **record the firmware-side side effects** instead of assuming there are none. The #454 host is itself an example - after the stick was first booted, its `BootOrder` reads:

```
BootOrder: 0002,0003,0001
Boot0001* nvuu-stick    ← created by the OS admin (efibootmgr -c), kept at the tail
Boot0002* Ubuntu        ← still first: the normal path is untouched
Boot0003* UEFI: WJCP SH2-16G 2427, Partition 1   ← the SAME stick, auto-created by the firmware
```

One volume, two entries: ours and the firmware's. That is exactly why the entry the tool never wrote still shows up in `BootOrder`.

## 1. Three entry shapes, only one of them is inside the discipline

| Shape | NVRAM afterwards | On site needed | Verdict |
|---|---|---|---|
| A. one-time boot menu (F12 / BIOS Boot Override) | unchanged | yes | **default recommendation**, the README path |
| B. the OS admin creates an inert `Boot####` (left at the **tail** of `BootOrder`) and arms a one-shot `BootNext` per replay | one tail entry; `BootNext` self-consumes | no | **inside the boundary**: the tool still writes nothing, the entry is created and deleted by the operator ([#454](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/454), [#370](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/370)) |
| C. the entry is moved to the **head** of `BootOrder`, or every boot replays automatically (including a systemd unit that re-arms `BootNext` after boot) | a resident boot path | no | **deviates from the no-resident-entry discipline**. It may exist as a field record, it is not an official recommendation ([#422 case C](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/422), [staged-tx-workflow §8](staged-tx-workflow.en.md)) |

The discriminator for C is blunt: **does the next ordinary reboot enter the loader again with nobody touching the machine?** If yes, shape B no longer exists in spirit.

## 2. The shape-B recipe (run end-to-end in #454, fully remote)

```bash
# 0) once - create an INERT entry; do not reorder BootOrder
sudo efibootmgr -c -d /dev/sda -p 1 -L nvuu-stick -l '\EFI\BOOT\BOOTX64.EFI'
efibootmgr -v | tee /root/nvuu-boot-before.txt      # archive: OS entry still first, new entry at the tail

# 1) each replay, unattended
sudo efibootmgr -n 0001 && sudo reboot              # BootNext is one-shot and self-consumed

# 2) back in the OS - verify, do not assume
efibootmgr -v                                        # BootNext empty, BootOrder identical to before
sudo python3 tools/diag-unlock.py                    # in-OS read-back, see FAQ #linux (IO_STRICT_DEVMEM needs iomem=relaxed or --force-diag)
```

On the #454 host the post-replay listing shows `BootCurrent: 0001` while `BootOrder` still starts with `Ubuntu` and `BootNext` is gone from the listing: the one-shot entry ran, chained back, and consumed itself - no reordering was involved.

Three prerequisites that are specific to unattended runs - miss one and the trip is wasted:

1. **The confirm gate must already be satisfied**: the stick needs `tx.ini` `i_know_what_i_am_doing = N` (maker `--auto-run N`). Without it, nobody is there to press the key, the countdown expires and the run is a **zero-write ABORT**; the in-OS read-back then says `NOT_UNLOCKED` - do not misread that as "installed and useless". #454 used `--auto-run 10`.
2. **Pin the chain target**: on multi-ESP / stale-cross-disk machines the default BootOrder resolution can land on another disk's old loader ([#204](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/204)). Unattended there is nobody to correct the landing, so pin it with `chain_target` (maker `--chain-target ubuntu|windows|…`).
3. **Secure Boot**: off, or sign the EFI / Route B per [FAQ Secure Boot](faq.en.md#secureboot). An unsigned entry simply does not load on an SB-on firmware, and you will not see the error from the other end of a network link.

## 3. The strict "no standing entry at all" variant

If the policy forbids even a tail entry, create - use - delete (still operator-side, the tool side unchanged):

```bash
sudo efibootmgr -c -d /dev/sda -p 1 -L nvuu-stick -l '\EFI\BOOT\BOOTX64.EFI'   # create
sudo efibootmgr -n <id> && sudo reboot                                         # replay
sudo efibootmgr -b <id> -B                                                     # delete after returning to the OS
```

Cost: **some firmware refuses to create new `Boot####` entries** ([#326](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/326): one Insyde accepts them, bailu974's firmware refuses and had to rewrite an existing entry). On those machines this variant is simply unavailable, and rewriting an existing entry such as `Boot0000` carries much higher risk - see the warnings in the FAQ's internal-ESP section.

## 4. Pre-flight checklist for an unattended replay

- A reboot **is** downtime: this recipe saves the trip, not the outage. Drain jobs on a remote training/inference/video box first.
- Keep a fallback: know how to reach the firmware boot menu, keep a bootable USB reachable. When `BootNext` points at a removed volume, common firmware falls through to `BootOrder` - **verify this on your machine, it is not a guarantee**.
- After the first run, re-check `efibootmgr -v`: firmware may add or reorder entries (#465, #370).
- Windows: changing boot entries/order can trip **BitLocker recovery** - export the recovery key first ([FAQ Secure Boot → BitLocker](faq.en.md#secureboot)).
- Linux: **RTD3/D3cold clears the unlock**, and a saved config file is not proof. A `/etc/modprobe.d` entry can have no effect at all (nvidia loaded early from the initramfs needs `update-initramfs -u`; Fedora/RHEL `dracut -f`) - [#454 footnote](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/454), full triage in [FAQ #linux](faq.en.md#linux). Check `/proc/driver/nvidia/params` and `/sys/bus/pci/devices/<bdf>/power_state=D0`.

## 5. What this recipe does NOT establish (stated honestly)

- **Whether a warm (soft) reboot retains the unlock: still untested.** #454's host has not been rebooted since the transaction; "a normal Restart replays successfully" ≠ "a reboot without replay keeps the unlock" (same wording as [staged-tx-workflow §8](staged-tx-workflow.en.md)).
- #454 ran no D3 stress, no TPC unlock and no `ssdiag` (Linux-only host); surviving a 2 h session including idle time under stock RTD3=3 + persistence is not a D3 conclusion.
- **Convenience ≠ gain**: a 22 GB VRAM-mod card on an INT8/w4a8 large-DiT chain moved +1.6% end-to-end ([#454](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/454), [FAQ #gain](faq.en.md#gain)). Replaying unattended for 1.6% is not worth an outage.
- Firmware behaviour is per-machine: refusing new entries, auto-adding entries, and resetting `BootOrder` at POST (the AMI Aptio V 5.13 `FQ0001` quirk in #422 case C) all exist. Copy any recipe, then re-verify locally.

## 6. Evidence and prior art

| Source | Shape | Point |
|---|---|---|
| [#454](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/454) | B (USB stick + tail entry + `BootNext`) | headless dual 2080 Ti 22G, fully remote, both cards `unlock=true`, `READOUT_1=0`; archive: [docs/evidence/issue454-…](evidence/issue454-1e07-1e04-22g-linux-1230/README.md) |
| [#370](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/370) | B (internal FAT32 partition + `BootNext`, entry deliberately **not** in `BootOrder`) | 48 GB modded 4090 / Debian 13; same report records the BIOS auto-adding a `UEFI OS` entry at position 2 |
| [#422 case C](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/422) | C (unit re-arms `BootNext` after every boot) | AMI Aptio V 5.13 resets `BootOrder` at POST; `BootNext` works reliably; automatic replay explicitly flagged as a deviation |
| [#465](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/465) | A | firmware auto-created the USB entry at `BootOrder` head while the loader wrote no NVRAM - the firmware-side side effect, in the wild |
| [#326](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/326) | - | `bcdedit /application BOOTAPP` cannot load this loader (subsystem 10 vs 16); some firmware refuses new `Boot####` entries |
