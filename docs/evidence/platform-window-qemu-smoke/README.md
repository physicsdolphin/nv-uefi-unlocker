# QEMU/OVMF negative control — Stage A preflight no-op (2026-12-10)

Purpose: prove the platform-window preflight (loader `platform.rs`, gated `diag`/`tx`)
is inert when no NVIDIA device exists, and that the read-only build still enumerates
and chains unchanged.

## Setup

- Binary: default (read-only) build, `loader.efi` v2.2.1, built 2026-12-10 00:49:58.
- Firmware: `sim/qemu/edk2-x86_64-code.fd` (OVMF code flash, copied out of QEMU's share).
- Machine: `-machine q35 -m 512 -net none`, xHCI + USB-storage exposing a VVFAT
  directory with `\EFI\BOOT\BOOTX64.EFI` + `startup.nsh` (no NVIDIA device, no
  bootmgfw on the volume).
- Serial capture 50 s (the loader's 30 s confirm timeout runs first).

## Observed (serial.log)

```
[  30726ms] INFO : loader::pci: PHASE: ENUMERATE (read-only)
[  30741ms] INFO : loader::pci: ENUMERATE: 6 PciIo handles
[  30825ms] INFO : loader: SAMPLE: no NVIDIA GPU selected or present, skipped (negative control path)
[  30839ms] INFO : loader::chainload: CHAIN-PRE: no preload arm ...
[  30857ms] INFO : loader::chainload: PHASE: CHAIN
```

- `PLATFORM-` line count in the whole log: **0**.
- Conclusion: the preflight cannot run without a selected NVIDIA target and performs
  no work on a GPU-less boot; the read-only binary proceeds to the unchanged chain
  path. (The full-chain positive path is covered by the real-machine evidence.)

## Reproduce

Any QEMU/OVMF setup exposing a FAT volume with `\EFI\BOOT\BOOTX64.EFI` and a
`startup.nsh` that launches it, no NVIDIA passthrough, serial to stdio. The harness
used here is the same shape as `docs/evidence/ebswatch-qemu-smoke/harness.py`.
