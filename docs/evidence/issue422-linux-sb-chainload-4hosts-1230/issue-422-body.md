### 工具版本 / Tool version

nv-uefi-unlocker `v2.3.0-rc6` (pre-release, 2026-12-29), unmodified TX build.

- release zip `nv-uefi-unlocker-v2.3.0-rc6.zip` SHA-256 `d5791793de5dd36eee5cfc8e539c4330c2cea7a3aad8136addcc870b05dabb7c`
- loader `BOOTX64.EFI.2.3.0-rc6` SHA-256 `2fae1de296e2893abf3449875ff8a752cf6bb6e105afe693b906d12f354a67af`
- `diag-unlock.py --inventory`: rc6 release asset, SHA-256 `ede1fdc72203aeff2c0f8fde02df686f4df6310f6aa11ec44f380b928eed2b27`

The loader is signed with each host's Secure Boot `db` key. A `v2.2.1` rollback layout is installed on the same ESP. No local patches to the loader or payloads.

### GPU 与平台 / GPU and platform

4 Linux desktop hosts: Omarchy, kernel `7.3.11-2-omarchy`, NVIDIA open driver `620.85.02` (GSP active). Secure Boot `enabled (user)` with local sbctl keys; systemd-boot `262.2-1-omarchy`. CSM: unknown. ReBAR: BIOS ON on all hosts, BAR1 is already the max native size (8 GiB on every 8 GB card, 32 GiB on the RTX 3090); the `rebar` arm is not set.

| Host | CPU / board / BIOS | GPU (PCI ID) @ BDF | VBIOS | Boot |
|---|---|---|---|---|
| A | Ryzen 7 1700 / ASRock B450M-HDV R4.0 / P4.80 (08/03/2021) | RTX 4060 (10de:2882, AD107) @ 0000:08:00.0 | 95.07.31.00.3F | NVUnlock entry 0000, BootCurrent 0000 |
| B | Ryzen 9 3900X / Gigabyte X470 AORUS ULTRA GAMING-CF / F64a (02/09/2023) | RTX 3060 Ti (10de:2486, GA104) @ 0000:0a:00.0 | 94.04.38.80.6B | NVUnlock entry 0001, BootCurrent 0001 |
| C | i5-9500 / MSI B360-F PRO (MS-7B25) / 1.C0 (07/10/2024) | RTX 3060 Ti (10de:2486) @ 0000:01:00.0; RTX 4060 (10de:2882) @ 0000:0b:00.0; RTX 4060 (10de:2882) @ 0000:0d:00.0 | 94.04.38.80.6B / 95.07.31.00.3F (x2) | NVUnlock entry 0006, BootCurrent 0006 |
| D | Ryzen 9 5950X / MSI MAG X570 TOMAHAWK WIFI (MS-7C84) / 1.K1 (09/10/2025) | RTX 3090 (10de:2204, GA102) @ 0000:2d:00.0 | 94.02.42.80.C2 | NVUnlock entry 0000, BootCurrent 0000 |

Single-GPU hosts: A, B, D. Host C has three GPUs. No hybrid graphics or eGPU. Display connections not recorded. Host D has two ESPs (loader sees 3 SimpleFileSystem volumes); hosts A-C see 1 volume.

### 操作过程 / Procedure

Built the layout from the pinned rc6 release with `omarchy-gpu-unlock` (local helper): loader signed with the host sbctl `db` key, installed at `\EFI\nvunlock\BOOTX64.EFI` on the active ESP, firmware boot entry `NVUnlock` created, rollback layout at `\EFI\nvunlock\v2.2.1-rollback`. One reboot per host into the NVUnlock entry.

Same `\tx.ini` on all 4 hosts (only the `chain_target_disk` value differs):

```ini
i_know_what_i_am_doing = 0
chain_target = \EFI\systemd\systemd-bootx64.efi
chain_target_disk = <active ESP GPT partition GUID>
output = ultrafast
console = off
```

- `i_know_what_i_am_doing = 0`: no wait after read-only prep.
- `chain_target_disk`: GPT partition GUID of each host's active ESP (redacted in the logs below).
- `quadro` not set: rc6 default ON applies.
- `rebar` not set: BIOS ReBAR ON, BAR1 max native.
- `output = ultrafast`, `console = off`: no loader screen; file log still written.

### EFI 执行结果 / EFI execution result

All 4 hosts: `phase=committed`, `last_verify.ok=true`, fresh `/boot/loader.log`, 0 `REFUSED` / `FAILED` / `ERROR` / `CRITICAL` lines.

Transaction (all 6 cards on all 4 hosts):

- `FINAL: transaction complete, all DMA released, bridge BME restored`
- `POST-BOOT: FEAT_PLM=0xffffffff`
- `HANDOFF-OUT: ss0=0x88888888 ss1=0x8 ... feat_plm=0xffffffff ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`
- targets processed: A 1/1, B 1/1, C 3/3, D 1/1

Quadro override default ON (all 6 cards):

- `SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was ...) READOUT_0 0x823814=0x00000233->0x00000300`
- `POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300`
- `was` values before write: A `0x00000283`; B `0x00100282`; C `0x00100083`, `0x01100281`, `0x00100181`; D `0x01100080`

Chainload (all 4 hosts):

- `chain_target_disk '<redacted>' narrowed the scan to 1 of 3 volume(s)` on host D (two ESPs); `1 of 1 volume(s)` on hosts A-C
- `CHAIN-BOUNDARY: LoadImage ok - OS loader image resident`
- `CHAIN-BOUNDARY: StartImage enter`

### 系统内验证 / In-OS verification

- All 4 hosts booted Linux normally through systemd-boot. Secure Boot stayed enabled. `nvidia-smi` lists all expected GPUs (A 1, B 1, C 3, D 1) on driver `620.85.02`.
- In-OS register read-back: **not verified**. `diag-unlock.py` (rc6 release asset) read the inventory, PCI ReBAR caps and power state, then stopped at `BAR0 unavailable: [Errno 1] Operation not permitted`. The kernel cmdline has `lockdown=integrity`; the kernel config has `CONFIG_STRICT_DEVMEM=y` and `CONFIG_IO_STRICT_DEVMEM=y`. The cause of the EPERM result was not isolated. EFI read-back is not used here as proof of in-OS state.
- RTD3 note: `diag-unlock.py` printed the runtime-D3 advisory (`DynamicPowerManagement=3`) on hosts A and D. Hosts B and C have `NVreg_DynamicPowerManagement=0x00` and `power/control=on`. On A and D, an idle D3cold could clear volatile state (issue #9); not tested.

### 原始证据 / Raw evidence

Sanitized files (hostnames, usernames, partition GUIDs removed; other content unchanged):

https://gist.github.com/reverb256/5980c50ffc03de043a11b971257b54dd

Per host (`X` = a..d for hosts A..D): `host-X-loader.log`, `host-X-inventory.txt`, `host-X-compat.json`, `host-X-nvidia-smi.csv`.

Representative lines from host D:

```text
[  11727ms] INFO : loader::tx_booter: POST-BOOT: FEAT_PLM=0xffffffff SS0=0x0 SS1=0x0
[  11730ms] INFO : loader::tx: SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01100080) READOUT_0 0x823814=0x00000233->0x00000300
[  12251ms] INFO : loader::tx: POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300
[  13354ms] INFO : loader::tx: FINAL: transaction complete, all DMA released, bridge BME restored
[  13356ms] INFO : loader::tx: HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xbadf5040 ss0=0xbadf5040 ss1=0xbadf5040 readout=0xbadf5040 | tu10x:unlock=false ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
[  13360ms] INFO : loader::chainload: CHAIN: chain_target_disk '<partition-guid-redacted>' narrowed the scan to 1 of 3 volume(s): vol=hd(part1,sig<partition-guid-redacted>)
[  13374ms] INFO : loader::chainload: CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
[  13374ms] INFO : loader::chainload: CHAIN-BOUNDARY: StartImage enter - control passes to the OS loader; ...
```

### 性能对比 / Performance comparison

Not measured. No before/after benchmark was run.

### 限制条件与相关记录 / Limitations and related reports

- In-OS BAR0 read-back is not verified (see above). Only EFI read-back and normal driver load are verified.
- RTD3 is not disabled on hosts A and D (`DynamicPowerManagement=3`); volatile-state retention in the OS is not verified for those hosts.
- The `rebar` arm was not used or tested; BIOS ReBAR is ON and BAR1 is max native on all hosts.
- Secure Boot uses a local sbctl `db` key and direct systemd-boot chainload, no shim. The shim >= 16 GOP finding (#407 / PR #408) does not apply here.
- Host D has two ESPs. On the first rc6 boot without `chain_target_disk`, the loader resolved `\EFI\systemd\systemd-bootx64.efi` on the other ESP first and `LoadImage` failed with `ACCESS_DENIED` under Secure Boot. With `chain_target_disk` (added for #347) it works. No raw log was kept from that first boot (the reinstall overwrote `/boot/loader.log`), so it is not used as evidence here.
- Related reports: #124 (RTX 4060 desktop, Windows), #401 (RTX 4060 Ti 16GB, Windows), #391 (RTX 4060 Ti, Linux CachyOS), #370 (RTX 4090 48GB, Debian Linux, BootNext internal partition), #347 (`chain_target_disk` request).
- What this adds: Linux + Secure Boot + systemd-boot chainload data for desktop RTX 4060 (AD107) and RTX 3060 Ti (GA104), plus RTX 3090 (GA102), on rc6; rc6 default-ON Quadro override read-back on GA102, GA104 and AD107; a 3-GPU Linux host; `chain_target_disk` in use on a two-ESP host.
