# Deployment agent guide

nv-uefi-unlocker is a UEFI pre-driver unlocker for GTX 16 and RTX 20/30/40 series. Deploy the existing tool for the user's GPU; do not turn deployment into firmware development. [AGENTS.md](AGENTS.md) governs development. Keep its safety constraints; its historical milestone/environment snapshots are not current deployment status.

## Read and decide

| Need | Source |
| --- | --- |
| Normal release/source workflow | [English README](README.en.md#get-started) |
| Device routing, evidence, exceptions | [Compatibility](docs/compatibility.en.md) |
| Required files and optional markers | [USB reference](docs/faq.en.md#usb) |
| Turing GSP prerequisites | [Turing](docs/faq.en.md#turing) |
| Linux RTD3 / hybrid display / eGPU | [RTD3](docs/faq.en.md#linux), [display](docs/faq.en.md#display), [Thunderbolt](docs/faq.en.md#thunderbolt) |
| In-OS read-back and recovery | [ssdiag](docs/faq.en.md#ssdiag), [recovery](docs/faq.en.md#recovery) |
| Green log but Windows will not start (`0xc000009a`) | [Handoff memory](docs/handoff-lowmem.en.md), [FAQ](docs/faq.en.md#handoff) |

1. Discover the **target** GPU model, PCI vendor:device, BDF, OS, driver, display mode, Secure Boot state and intended USB volume. On Windows use `nvidia-smi -q` and device/volume inventory; on Linux also use `lspci -nn` and `lsblk -f`. Distinguish the build host from the target. Ask only for facts you cannot discover. Never infer a USB drive letter/device or overwrite an unidentified volume.
2. Map the target using the compatibility document, not the model number alone. RTX 20 → `tu10x`; GTX 16 (TU116/117) → `tu11x` (RE-derived experimental route, issue #151); RTX 30 GA10x → `ga102`; RTX 40 → `ad102`. GA100, pre-Turing and Blackwell are unsupported. Record unresolved model/platform issues, particularly TU10x 0x91, before proposing a hardware attempt; do not claim an unverified card was tested.
3. For multi-GPU systems identify the intended card. Default loader behavior processes every supported GPU. To target one, write its actual BDF (`bb:dd.f` or `dddd:bb:dd.f`) to USB-root `tx-select-bdf.txt`; a missing/unparsable match aborts selection. Do not substitute another card.

## Prepare

- Prefer an extracted release from [Releases](https://github.com/physicsdolphin/nv-uefi-unlocker/releases). It contains `BOOTX64.EFI`, maker scripts and platform assets executables; NVIDIA firmware is regenerated locally. Keep generated firmware/payloads out of git.
- Target must boot in UEFI mode, with Secure Boot disabled or the EFI signed and trusted. Explain any required firmware setting to the user; a configuration check does not establish that the firmware accepted a change. For Secure Boot Route B (MOK + shim), `tools/make-secureboot-cert.ps1` / `.sh` (`-Route B` / `--route B`) prepares the `.sbat` patch, signature and EFI/BOOT staging. Windows prefers the native `pe-sbat.exe` (`-PeSbatPath`, or next to the script/in `OutDir`/on PATH) and falls back to WSL binutils only for the patch; signing is native `signtool`. The bash script takes `--pe-sbat PATH` and otherwise keeps `objcopy`. See [FAQ Secure Boot](docs/faq.en.md#secureboot).
- **Windows Turing:** on the target, run `enable-turing-unlock.ps1` as administrator, then **Restart**. Verify `EnableGpuFirmware=1` and a non-N/A GSP firmware version in `nvidia-smi -q`. Hibernate resume does not apply the change. `-Remove` reverses the registry setting. **Linux Turing:** verify running GSP-RM; do not apply the Windows registry script.
- Linux: inspect effective `DynamicPowerManagement` and GPU power state; RTD3/D3cold clears the unlock. Follow the FAQ's distro-specific configuration and initramfs instructions only when applicable, then verify runtime state after reboot. Do not assume a saved config is effective.
- Prefer dGPU-direct and entry through Restart/one-time boot menu. D3cold/offline BARs require a different entry path, not blind MMIO or bypassing guards. Thunderbolt handoff can erase the state even when EFI succeeded.

## Generate assets

Run the maker on the TARGET machine with no family argument: it enumerates the machine's NVIDIA GPUs (display-class registry on Windows, `nvidia-smi`/`lspci` on Linux) and builds exactly the RTX 20/30/40 families found:

```powershell
.\make-usbroot.ps1
```

```bash
bash make-usbroot.sh
```

Only when the maker runs on a DIFFERENT machine than the target, pass the identified family explicitly (`-Family ad102|ga102|tu10x`, aliases `40`/`30`/`20`) — or, **when the target holds cards from several generations, comma-list them** (`-Family 30,40`) — or `-Family all` / `--family all` to build all three families onto one stick.

Default output/work directories are `usbroot` / `inputs`. Windows needs PowerShell 5+; the prebuilt Linux assets binary needs glibc ≥ 2.34 (bash maker also requires bash 4+, GNU utilities, curl or wget). On Windows TLS failures, consult the FAQ's WSL/Git Bash alternative. A pinned input download/hash failure is a hard stop: do not replace versions or disable validation.

`-SkipGspCheck` / `--skip-gsp-check` is only for generating on a different machine; it does not waive target GSP prerequisites. Offline Turing proven-blob selection uses `-ProvenBlob` / `--proven-blob` with the pinned archive. The Turing GSP gate **warns, never blocks**: stick regeneration does not gate on the build host's state, the warning text carries the target-side fix, and the target machine's GSP prerequisites are what matter. Host card detection reads the driver's bound-device list (`Services\nvlddmkm\Enum`) first, so display-class registry keys orphaned by previously removed cards (repair benches) are ignored, with the trimmed ids reported as ghost warnings.

If building from source is needed, follow [Build](README.en.md#build-from-source-optional): `rustup target add x86_64-unknown-uefi`, `cargo build --release`, `cargo efi-tx`, `cargo xt`. Pass `target/release/assets[.exe]` and `target/x86_64-unknown-uefi/release/loader.efi` explicitly to the maker using `-AssetsExe`/`-BootEfi` or `--assets`/`--boot-efi`. `cargo efi` is read-only and cannot unlock. The ssdiag crate is separate: build it on Windows with `cargo build --release --manifest-path tools/ssdiag/Cargo.toml` if it is not obtained from a release. The Secure Boot helper is also separate: `cargo build --release --manifest-path tools/pe-sbat/Cargo.toml`.

## Assemble and check the USB

Use an identified FAT32 USB volume; preserve existing files and back up any destination `EFI/BOOT/BOOTX64.EFI`. Do not format a volume without explicit authorization. Generate into a local staging directory by default: maker removes matching earlier assets from its output directory. Passing a mounted stick root (`-Out G:\` / `--out /media/stick`) is also fine - the maker detects it, only matching asset names are refreshed, and it prints "nothing to copy".

After generating, the maker probes for EXISTING FAT32 partitions and offers a one-click install: an internal (non-USB) disk's **non-boot** data FAT32 partition (persistent install, booted afterwards only from the one-time boot menu) or a USB stick's FAT32 partition. On a foreign target the install only appends files - identical files are skipped and a differing same-name file refuses the whole target with the list; an in-place upgrade (overwriting old files and pruning obsolete config/intermediates) is allowed only when the target root's `nvuu-stick.json` identifies a previous nv-uefi-unlocker layout. No partition is created, resized or reformatted, the system ESP is never touched, and no NVRAM boot entry is written. `-NoInstallPrompt` / `--no-install-prompt` skips the offer; `-InstallTo D:\` / `--install-to <mountpoint>` names a target explicitly (same eligibility checks). A layout on an internal partition boots through the firmware's one-time boot menu, and not every firmware lists internal FAT volumes - the stick stays the universal path. Internal persistent-install caveats: the files remain on the internal disk (unplugging USB does not restore stock), the FAT32 data partition is OS-writable with no integrity protection, and firmware itself may auto-enumerate or remember a boot entry even though the tool writes no NVRAM - inspect the firmware menu/boot order after first boot, keep one-time-menu-only entry, and remove the layout when finished. Back up data and confirm the BitLocker recovery key before any manual shrink/create-partition step; never perform partition operations as part of deployment. Windows classification is BusType-based: a SATA-attached enclosure counts as internal; USB counts as removable.

The maker output contains only the runtime set (`EFI/BOOT/BOOTX64.EFI` plus the flat asset files; extraction intermediates and forensic dumps are no longer emitted - set `ASSETS_DEBUG_C=1` for forensics). Use its final `expected` list. Required destination files (`F` = normalized family, `tu11x` for GTX 16):

| Destination | Source / condition |
| --- | --- |
| `EFI/BOOT/BOOTX64.EFI` | generated `BOOTX64.EFI` (source build: maker copies `loader.efi` under this name) |
| USB root | `booter_load_F.bin`, `gsp_boot_desc_F.bin`, `gsp_boot_F.bin`, `fwimage_F.bin`, `fwsignature_F.bin`, `v67-F-four-plm.bin` |
| USB root, `ad102` / `ga102` | `scrubber_ad10x.bin` |
| USB root, `tu10x` / `tu11x` | `sec2_bl_<family>.bin`; preserve generated `gsp-gate.txt` as the build record |

Verify the destination set, the exact `EFI/BOOT/BOOTX64.EFI` path and family against maker output before calling media preparation complete, and confirm Secure Boot is off or the self-signed EFI is trusted; a stick that flashes and bounces back to the menu with no `loader.log` never ran the EFI (see the FAQ's no-boot entry). A single-family build must not be used on a mixed-generation target; the sanctioned multi-family forms are the exact comma list (`-Family 30,40`) or `-Family all` / `--family all` shipped as the full expected union. Do not copy extraction intermediates as loader assets. Missing `v67-F-four-plm.bin` means replay, which still performs GPU writes/firmware execution/reset; it is not read-only diagnosis.

Do not write the system ESP, change NVRAM BootOrder, install a resident boot entry or format/repartition disks as part of the default workflow. If the optional internal persistent install is used, do not set it as the default boot entry; verify the firmware did not auto-add an unwanted entry, treat the OS-writable FAT32 partition as untrusted storage, and remove the layout when finished. Never describe an internal persistent install as leaving the machine stock after unplugging a USB stick. Inspect existing markers before handoff; normal deployment must leave the armed state absent - `i_know_what_i_am_doing` unset in `\tx.ini` (default since the ini layout, issue #290) and no `i_know_what_i_am_doing.txt` on legacy-layout sticks (it enables automatic execution after 5 seconds). The maker's end-of-build config ask (issue #259/#290) shares this default: its plain-Enter answers write nothing, armed mode requires answering `1` (or passing `-AutoRun`/`--auto-run`), and the `markers` field of `nvuu-stick.json` records what a build wrote (the ini counts as one entry) - check it instead of listing the volume root. The maker writes `\tx.ini` by default; the interactive layout question stays on tx.ini with plain Enter and accepts `L` only for pre-tx.ini binaries, and `-LegacyMarkers`/`--legacy-markers` restores the individual-file layout non-interactively. A rebuild clears the five menu-managed config files (`tx.ini` plus the four markers) before writing, so ini stays completely ini and legacy stays completely legacy - never mix the two shapes on one stick (an ini arm plus its marker file is a boot refusal). Back up an existing armed marker (or ini) outside the USB root before removing it; retain armed mode only for an explicit unattended-operation request. Preserve normal manual confirmation. Advanced markers such as `gop-disconnect-all.txt` need a matching FAQ symptom; do not blanket-enable workarounds.

## Handoff and acceptance

1. Give the user the exact target, prepared USB volume, one-time boot instructions and recovery route. Physical GPU execution requires explicit user intent; preparing media alone does not establish that the transaction ran.
2. Normal TX screen: **Space or Enter proceeds**; another key or 30-second timeout aborts to the bootloader without a GPU transaction. Target display can freeze/go black during GOP detach. Default chainload searches Windows first, then supported Linux loaders; custom `chain-target.txt` is documented in the FAQ.
3. After OS boot, preserve USB-root `loader.log` before another run. Inspect family-specific execution/selector read-backs and final handoff, not just a zero status or a generic all-green verdict. Ampere uses the PLM-flip verdict; do not impose Ada's marker/HALT criteria on it. Turing relocks PLM and skips FLR on the unlock path; a closed gate alone is not a failed unlock.
4. **Windows:** run `ssdiag-x86_64-windows.exe` (administrator if driver deployment is needed). **Linux:** from the checkout, run `sudo python3 tools/diag-unlock.py --bdf ACTUAL_TARGET_BDF`, substituting the inventoried BDF. Compare in-OS SS0/SS1 read-backs (`0x88888888` / low nibble `0x8`) and the family verdict. Do not reuse a physical BAR0 address from EFI or a previous boot.
5. If Ampere/Ada's gate is open but selectors reverted, explain the FAQ's `--reapply` write operation before using it; it cannot open a closed gate or restore a powered-off GPU. Keep initial diagnosis read-only. Turing remains read-only in ssdiag.
6. Compare the same workload, dimensions, precision, power settings and measurement method before/after. Report firmware execution, OS survival and performance separately. nvoc tuning is optional and requires its own appropriate settings; do not copy extreme benchmark voltages/power values onto another card.
7. STOP/fault/stuck black screen: **no retry in the same session**. Fully power off using the vendor's procedure, remove the USB stick / skip that one-time entry (for an internal persistent install boot the stock OS entry, removing the layout first if residue is suspected), boot normally and inspect driver/device state. Archive the failed log, then consult recovery/known issues. Do not turn a failed run into an automatic retry loop.

Final report: target identity; chosen release/build and family; prepared files/volume; steps requiring physical/user action; actual EFI read-back evidence; OS verdict and measurements if available; unresolved issues. If only media is prepared, say exactly that. Unlock state is volatile; cold boot/power loss requires replay. The current loader routes by family and logs PROM CRC32; per-card ROM/PROM SHA-256 enforcement remains pending, so do not claim it was performed by the loader.
