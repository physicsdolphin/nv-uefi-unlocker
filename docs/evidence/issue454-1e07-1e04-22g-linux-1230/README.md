# Issue #454 — 2× RTX 2080 Ti 22GB Linux workstation: rc7 unlock green, FP16 GEMM +46–59%, INT8 video chain +1.6% (2026-12-30)

Source: [Issue #454](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/454) (reporter `neilzhao-piee`, submitted 2026-12-30T14:02:21Z; archived 2026-12-31)

## Headline

- **Setup**: 2× RTX 2080 Ti Chinese VRAM-mod **22 GB** (68 SM each) on a workstation board (B550 AORUS ELITE AX), **no PCIe switch** (contrast with #240's PEX-switch server mod), NVLink bridge present (NV2). GPU0 `10de:1e07` (NVIDIA reference, SUBSYS `10de:12fa`, VBIOS `90.02.42.00.F9`); GPU1 `10de:1e04` (Leadtek sub-vendor, VBIOS `90.02.30.00.B2`). Power caps fixed 245 W / 235 W.
- Ubuntu 26.04, UEFI GRUB/shim, Secure Boot off, proprietary driver `595.112.07` with GSP firmware, persistence on, `DynamicPowerManagement: 3`. Official **v2.3.0-rc7** TX build; stick generated on target via `make-usbroot.sh --family tu10x --auto-run 10`, `tx.ini` only `i_know_what_i_am_doing = 10`, no chain target pinning (firmware BootOrder chained back to Ubuntu shim).
- **Both cards unlocked on first pass**: per-card loader logs show `FEAT_PLM 0xffffff8f → 0xffffffff`, `SS0=0x88888888`, `SS1=0x8`, `FACTORY READOUT_1=0x00000000`, canary intact, `TX-tu10x: FLR skipped`, `tu10x:unlock=true`, gates handed off open, native-GOP rebuild fine.
- **cuBLAS FP16→FP32acc**: GPU0 4096³ 48.14→76.60 TFLOPS (+59%), 8192³ 63.64→94.31 (+48%); GPU1 4096³ 77.45, 8192³ 63.98→93.32 (+46%). SM clocks up to 1920 MHz, power caps unchanged.
- **Honest negative — INT8-quantized video pipeline**: MiniMax-H3 `fl2va-turbo8` (community CUDA port of MiniMax-H3 for sm_75), `--quant dit=w4a8` + `--quant vae-video-dec=int8`, 1312×736, 121 frames, fixed seed: locked 220.1 s client wall → unlocked 216.5 s server wall (DiT 192.3 + VAE 21.6 + encode 2.2) = **+1.6%**; output `.mp4` byte-identical (`sha256 3f946595aa7f640e…`). INT8/DP4A was never clamped; on 22 GB modded cards INT8 is the only way the big DiT fits (BF16 ≈ 24 GB won't), so on this card+model combo the unlock is real and verified but end-to-end almost pointless. FP16 side workloads (TTS etc.) do benefit.
- **RTD3 footnote**: `NVreg_DynamicPowerManagement=0x00` in `/etc/modprobe.d` had no effect (nvidia loads early from initramfs; `update-initramfs -u` needed). With stock RTD3=3 + persistence on, unlock survived a 2 h session including idle; no D3 stress test.

## Open question recorded

The reporter asks whether headless replay via an OS-admin-created one-shot `efibootmgr` BootNext entry squares with the project's "never write NVRAM / no standing boot entries" discipline:

```
efibootmgr -c -d /dev/sda -p 1 -L nvuu-stick -l '\EFI\BOOT\BOOTX64.EFI'
efibootmgr -n <id>      # BootNext: one-shot
reboot                  # remote
```

The firmware ran the stick once, the app wrote `loader.log`, chained back to Ubuntu via normal BootOrder, and BootNext self-consumed. The reporter keeps the entry at the tail of BootOrder so a future re-unlock is `efibootmgr -n <id> && reboot`; the NVRAM entry is created by the OS admin, not by the loader. Awaiting maintainer position in the issue reply / docs.

## Limitations

- No warm-reboot persistence test; no TPC-unlock arms exercised; no ssdiag (Linux-only host); no D3 stress; single run per configuration.
- Chinese VRAM-mods; GPU0/GPU1 different VBIOS/sub-vendor; no switch topology.

## Files

| File | Description |
| --- | --- |
| `issue-454-body.md` | Issue body snapshot (English, with Chinese summary) |
| `SHA256SUMS.txt` | Archive manifest |
