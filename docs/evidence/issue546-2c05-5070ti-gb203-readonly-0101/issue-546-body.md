### 工具版本 / Tool version

ssdiag-x86_64-windows-0.9.14-fix492-522.exe from [v2.3.0-rc7](https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.3.0-rc7)

- Asset: https://github.com/physicsdolphin/nv-uefi-unlocker/releases/download/v2.3.0-rc7/ssdiag-x86_64-windows-0.9.14-fix492-522.exe
- SHA256: `c368c9840c3efbd0934ded741851d37b3221c35286faf144b02ca2bfdf10fb30` (matches published digest)
- Commands:
  - `ssdiag-x86_64-windows-0.9.14-fix492-522.exe --inventory` (unelevated)
  - `ssdiag-x86_64-windows-0.9.14-fix492-522.exe --select 2C05` (administrator; default read-only mode)
- No UEFI loader, no `tx`, no `--ovr-race`, no `--reapply`, no firmware flash.

### GPU 与平台 / GPU and platform

- GPU: PNY NVIDIA GeForce RTX 5070 Ti 16 GB (Blackwell GB203), stock / unmodified
- PCI: `10de:2c05` SUBSYS `143C196E` (`196e:143c`) BDF `0d:00.0`
- VBIOS: `98.03.58.00.23`
- Driver: `621.47` (`32.0.16.2147`), dated 11-28-2026; `EnableGpuFirmware` unset (LEGACY mode)
- CPU / board / BIOS: AMD Ryzen 5 5600X; ASUS TUF GAMING X570-PLUS (WI-FI); BIOS 4408 (10/28/2022)
- OS: Windows 10 22H2 build 19045.7943
- Display / multi-GPU: Dual GPU desktop — RTX 5070 Ti + AMD Radeon RX 6500 XT (`1002:743f`). Dump restricted to NVIDIA with `--select 2C05`.
- Boot / security / ReBAR: No UEFI unlock boot attempted. Secure Boot ON; VBS/HVCI not running (ssdiag HVCI runtime clear). PCIe current Gen4 x16 (GPU max Gen5 x16); ReBAR BAR1 16384 MiB.

### 操作过程 / Procedure

1. Downloaded official Windows ssdiag asset from v2.3.0-rc7 and verified SHA-256.
2. Ran unelevated `--inventory`.
3. Ran elevated default read-only dump with `--select 2C05` (NVIDIA only).
4. Confirmed log ends with `driver service removed (remove-when-done)`.

### EFI 执行结果 / EFI execution result

Not attempted (Blackwell transaction path is out of scope; this report is read-only diagnostics only).

### 系统内验证 / In-OS verification

Read-only ssdiag 0.9.14 summary:

- Family: `outside the tu10x/ga10x/ad10x families - OUT-OF-SCOPE`
- Die: `TPC die: GB203 (PMC_BOOT_0=0x1b3000a1 die=0x1b3; 7 GPC x 6 TPC x 2 SM = 42 TPC / 84 SM full die)`
- Active compute: **35/42 TPC = 70/84 SM**
  - All 6 TPCs in GPC3 disabled
  - One additional OFF TPC in GPC0; ssdiag marks that OFF TPC's DEF/CP map as n/a / **not a proven healthy candidate**
  - Verdict line: `0 fuse/OFF, 0 RECONF, 0 DEF (protected), 6 in GPC-disabled rows, 1 OFF with DEF/CP map n/a`
- FEAT / rate gate (matches published GB20x shape):
  - `0x823xxx amp/ada/gb PLM = 0xfffffb8f` (closed, PL3-only writes)
  - `SS0 = 0x13777066`, `SS1 = 0x00003007`
  - `READOUT_1 = 0x00c36180` (fields `0 0 3 0 3 3 0 3 0` — not Ada rate law)
  - `FUSE_SS_FMLA32 = 0x00000003` (~half rate on Blackwell)
  - `FUSE_FEAT_OVR_DIS = 0` / `FUSE_EN_SW_OVERRIDE = 0`
- `VERDICT [blackwell-gb2]: NOT_UNLOCKED`
- Family notes: no SEC2 / no GB20x booter; FEAT block read-only here; nonzero SS0/SS1 are pre-driver shadow state, not an unlock
- `CANARY: cleared + SS gone` expected (no prior unlocker run)

Related docs: `docs/blackwell-gb20x-status.md`, Discussion #216 style GB20x floorsweep sampling.

### 原始证据 / Raw evidence

Logs trimmed to GPU-relevant lines (RAM/disk/partition and non-GPU PCI device lines removed; device instance ID redacted). The full read-only dump (`ssdiag-full.post.txt`, chip `PDI` line redacted) is too long for the issue body, so it's posted as the first comment.

<details><summary>ssdiag-inventory.txt (trimmed)</summary>

```text
===== ssdiag inventory v0.9.14 (read-only; no admin, no driver) =====
OS:      Windows 10 22H2 build 19045.7943
CPU:     AMD Ryzen 5 5600X 6-Core Processor              (family 25 model 0x21 stepping 0, 6 cores / 12 threads)
BOARD:   System manufacturer System Product Name (board: ASUSTeK COMPUTER INC. TUF GAMING X570-PLUS (WI-FI))
BIOS:    4408 (10/28/2022)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 32678 MiB physical, 4 SMBIOS slots
PCI DEV: AMD Radeon RX 6500 XT (1002:743f)
PCI DEV: NVIDIA GeForce RTX 5070 Ti (10de:2c05)
GPU 1: NVIDIA GeForce RTX 5070 Ti
GPU 1 PCI: 10de:2c05 SUBSYS 143C196E BDF 0d:00.0
GPU 1 family: outside the tu10x/ga10x/ad10x families - OUT-OF-SCOPE
GPU 1 VBIOS: 98.03.58.00.23 (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3; caps=0x00000089
===== end inventory =====
PLATFORM: vulnerable-driver blocklist = unknown (value absent - the Windows default applies)
PLATFORM: core isolation (HVCI)       = unknown (value absent - the Windows default applies)
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = ON
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI fallback decides when SDEV is present)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
PLATFORM: Secure Boot is ON - the pinned pmxdrv.sys may not load here.
  It is cross-signed (Intel/COMODO, no Microsoft root, signing cert issued
  after the 2015-07-29 cutoff), which fits none of the DSE carve-outs - but
  field reports show the probe running on some Secure Boot ON hosts, so this
  is a caution, not a verdict: just try. If the load fails, the driver-free
  path is the EFI read-only sampler.
NOTE: a signed kernel driver is installed for the duration of the probe; SCM logs
      a driver install (event 7045) and managed/EDR machines may alert on it.
USB4: neither Usb4HostRouter nor Usb4DeviceRouter is installed here
ADVISORY: Secure Boot ON - the EFI stick needs the FFS/driver form or a db-signed EFI; the in-OS ssdiag probe may not load here (field reports show it running on some SB-ON machines - just try it) (FAQ: Secure Boot)
inventory complete - read-only, nothing was loaded or written
posting this block? review it and redact anything you consider personal first
```

</details>

Optional triage JSON was not generated yet; happy to add `tools/collect_compat.py` output if useful.

### 性能对比 / Performance comparison

Skipped for this report (no clamp A/B this pass). Can follow up with `tools/bench/blackwell_clamp_eval.py` on this desktop GB203 / 5070 Ti if wanted.

### 限制条件与相关记录 / Limitations and related reports

- Read-only contribution only; no unlock attempt.
- Adds a **desktop PNY RTX 5070 Ti / GB203 (`10de:2c05`)** sample alongside existing GB205 laptop / GB206 / GB202 / GB203M FEAT/fuse readbacks.
- Dual-GPU host; AMD RX 6500 XT present but not probed.
- Secure Boot was ON; temporary Intel-signed diagnostic driver still loaded and removed cleanly.
