# ssdiag — in-OS NVIDIA register diagnosis and selector repair (Windows)

Reads the NVIDIA registers touched by the EFI unlock stage from Windows. It can restore SS overrides without rebooting on Ampere/Ada when the FEAT PLM gate remains open.

For read-back verdicts, Turing behavior, Linux checks and handoff diagnosis, use the [FAQ](../../docs/faq.en.md#ssdiag). This page covers the tool's register surface, driver lifecycle and build.

## What it dumps

- `--inventory` (0.7.0, widened 0.7.1; no admin, no driver): the issue-report
  hardware block - OS (build-derived Win10/11 + DisplayVersion + UBR), CPU
  with the CPUID topology and F/M/S decode (an ES/QS brand string like
  "Genuine Intel(R) CPU 0000" still yields family/model/cores/threads),
  board and BIOS from the registry, chassis form + RAM slots/capacity/speed
  from the raw SMBIOS table (Type 16/17; serials deliberately skipped;
  handles the AMI flagless-MiB Size quirk and junk ConfiguredSpeed values),
  disks (FriendlyName + geometry size) with their volumes as PART rows
  (offset, size, letters, filesystem, free), the other PCI devices on the
  bus, and per card the DeviceDesc, device id, subsystem id, BDF, VBIOS
  (0.8.32): `DISK:` rows append the GPT disk GUID (`GUID=`) or MBR disk
  signature (`MBR-SIG=`), and `PART:` rows append the partition number plus
  GPT partition GUID (`partN GUID=`). The partition GUID is the loader's
  `chain_target_disk` / `hd(partN,sigGUID)` identity (not the whole-disk
  GUID); FAT32 is not shortened - a GPT partition GUID is always 16 bytes,
  while MBR disks have only the 32-bit signature and no partition GUID. The
  Linux twin emits the same fields from udev data / `/dev/disk/by-partuuid` /
  `lsblk -J` fallback.
  (nvapi `GetVbiosVersionString`, matched by `GetBusId`), the class-key
  DriverVersion (with the WDDM→marketing conversion `32.0.15.6094 → 560.94`)
  and the `EnableGpuFirmware` GSP switch - resolved through the driver's own
  bound-instance list (`Services\nvlddmkm\Enum`, the maker's ghost-free
  source) so a card-swap ghost cannot name the wrong class slot. 0.8.3 adds
  the `GPU n RTD3:` line - the `EnableRuntimePowerManagement` policy DWORD
  from the same class key (0 = the driver will not park this card, the
  unlock-retaining shape; absent/nonzero = runtime D3 allowed, so a cleared
  canary pairs with this line as the #37/#262 rail-off signature).
  Each card gets a device-id family verdict (IN-SCOPE/OUT-OF-SCOPE, the same
  ranges the loader admission table carries; since 0.8.33 Turing splits at
  `0x1F80`: `0x1E02..=0x1F80` is `tu10x`, `0x1F81..=0x1FFF` and
  `0x2182..=0x21D1` are `tu11x`, with a GTX 16 advisory naming the
  `-Family 16` / `tu11x` stick requirement and noting that GTX 16 is the
  die-keyed experimental route with no system-driver-accepted unlock method
  yet - issue #348), and the block ends in
  advisories: Secure Boot on ("may not load" - field reports show the probe
  running on some SB-ON hosts), Turing in legacy GSP mode (the TDR warning),
  laptop chassis. Every other mode prints this
  block first, so a full dump carries its own platform context; the line
  prefixes (`OS:` / `RAM SLOT:` / `DISK:` / `PART:` / `PCI DEV:` /
  `GPU n PCI:` / `GPU n VBIOS:` ...) are the format
  `tools/collect_compat.py` ingests (schema nvuu-compat-profile/2).
- platform window block (0.8.25, read-only; default output since 0.8.31, old
  `--platform-window` flag removed): the loader's Stage A platform
  preflight mirrored in-OS. Per card it prints the parent bridge chain's
  non-prefetchable/prefetchable windows read from ECAM config space (the
  low four bits of `0x24/0x26` are the 64-bit-support flag - decoded with
  the `0xfff0` mask), a **static** DSDT `_CRS` template hint (capped at
  Medium, never High - this is not the loader's EFI-stage AML evaluator, so
  Method `_CRS`/SSDT-resident windows are not evaluated here), the occupancy
  of every PCI devnode's allocated ranges, and the ReBAR ceiling the live
  control aperture / current BAR1 base/pool can host - computed by the same
  `reswin` planner the loader runs. The plan starts from the live control
  `size_idx`; the stock cap list is printed separately so a boot-time
  override is not mistaken for the factory top. Per card it also emits
  `PLATFORM-REBAR:` advice: usable framebuffer from the same strict probe
  the loader's `rebar = auto` uses (`FB_SIZE_MIB`, else Turing
  `LOCAL_MEMORY_RANGE`; no SKU-default guess), whether the card needs
  ReBAR (live BAR1 aperture smaller than usable FB), whether the target
  rung is advertised and can fit (in-place / move inside the live parent
  window / expand into the static DSDT `_CRS` ceiling, with the minimal
  `rebar_realloc` hint), whether to recommend `rebar = auto`, and the
  manual `rebar = <select>/<advertise>` pair. ReBAR advice is independent
  of the TX unlock generation table: a card that cannot run the unlock
  transaction can still be a ReBAR target. This is the block to attach
  for Code 12 / Code 43 / pre-kernel black-screen reports: the advertised
  demand, the pool, the base alignment and the binding limit in one verdict.
  The block is always printed by the default full dump (one per GPU); the
  old `--platform-window` flag now errors with a removal hint.
- POWER (0.8.26, read-only): `CM_DRP_DEVICE_POWER_DATA` (`CM_POWER_DATA`,
  the same blob Device Manager renders as "Power data"): capabilities bitmask
  and S0..S5 -> D0..D3 mapping in the POWER block, plus a compact
  `GPU n power mapping:` inventory line. Example desktop dGPU: S0->D0,
  S3->D3, S4->D3. The map is the OS-requested device D-state: S4 is full
  power-off; S3 rail loss additionally needs platform D3cold/`_PR3` (not
  proven by this map alone).
- coloring (0.8.27-0.8.31): the USB4, POWER, PLATFORM, config-space
  ReBAR/link-cap/XVE-reset lines and `--inventory` block use semantic ANSI
  colors on a console (block tags and KEY prefixes bold cyan; green good,
  yellow caution, red risk; addresses/ranges cyan, hex yellow/cyan; inventory
  quantities such as RAM speed/capacity, core/thread counts and partition
  offsets/sizes yellow). Pipes and `NO_COLOR` keep the exact plain text.
- multi-GPU: every NVIDIA Display-class function is dumped (companion
  audio/USB-C functions excluded), `--select` narrows.
- core/debug block: PMC_BOOT_0, PSTRAPS (decoded BAR1/BAR0/BAR3 sizes),
  FB_SIZE_MIB, GFW PLM/scratch, BSI_SCRATCH15, VGA_WORKSPACE, WPR2 lo/hi,
  MMU PLM + lock window, GSP/SEC2 CPUCTL + mailboxes + EXCI, fuse
  rows — with `badf` bucketing (PRIV_VIOLATION / UNDECODED / FLOORSWEPT).
- FEAT clusters of every mapped family on every chip: Turing gains READOUT
  (0x409668, per nlzy); Ampere/Ada/Blackwell share 0x823xxx. On Blackwell
  (GB20x) the bank is readable but host writes are dropped and no
  transaction exists, so the tool also prints the fuse selectors, the
  override master switch, the empty SEC2 PLM, and `FEAT_READOUT_1` decoded
  with the real non-contiguous bit offsets (fields, not rates — Blackwell 3
  is ~half rate, not the Ada 1/8; [status doc](../../docs/blackwell-gb20x-status.md),
  issue #168). Also: the Ada four-write targets, the AD10x 64G-BAR1 line
  (CYA/CFG/XVE/BAR1 cap mirror), the cmp170hx 26-register PLM survey, and
  the Ampere/Ada FEAT sweep.
- TPC floorsweep on Ampere/Ada (issue #169): per-GPC `STATUS_OPT_TPC_GPC`
  (`0x820c38+4g`, bit n = TPC n, the *effective fused* mask) with CTRL
  (`0x820838+4g`, the writable override nvgpu drives), the GPC-level
  `OPT_GPC_DISABLE`/`OPT_GPC_DEFECTIVE` masks, and the raw OPT/DEFECT banks.
  A verdict says whether the fused-off TPCs sit on GPCs without a defect bit
  (override candidates; the write path itself is out of scope).
- fuse/array evidence (0.8.23, clean-room from public MIT bench data): PDI_0/
  PDI_1, a `FINGERPRINT PDI=... rows_sha256=...` line from `--fuserows`
  (digest defined over rows 0x000..0x2ff), the GA10x array tail
  0x240..0x2ff plus a 0x300+ spot check (report-only; stability is judged
  through 0x2ff), a die-aware GA10x VFI conjunction split into window gates
  and burn readiness (read-only, never a write recipe), PTOP topology counts,
  a fuse-domain SM line, and the FF append budget (pool rows vs free rows;
  claims the 0x201..0x205 reserve only when IFF starts at 0x206).
  Live GA106 (2026-12-03) confirmed the tail shape (0x240..0x2ff 192/192
  nonzero, 0x300..0x33f 0/64); its IFF starts at 0x21e, so the reserve hint
  correctly stays off. The default RIR read now derives its resting-FUSEADDR
  cap from the readable IFF domain (GA106 rests at 0x23f=575; the old
  GA100 512 fallback aborted there). 0.8.24 widens the IFF field decode to
  12 bits: GB20x parts carry 1,114-row domains (0x0459043b = rows
  1083..1113), which the old 10-bit mask printed as rows 59..89.
  `--fuse-window` sweeps the whole 0x820000..0x825fff aperture; on Turing
  (TU10x/TU11x) the same sweep follows the live `-0x7FF000` bank
  (0x21000..0x26ffc) instead of skipping the family, and the shifted
  `FEATURE_FUSES_OVERRIDE_DISABLE` (0x213f0) is printed explicitly so a
  zero cannot vanish from the nonzero-only run output; `--fuse-json`
  writes one schema object per card (now with `window_base`) for offline
  differential work. The GA10x
  window/readiness offsets come from a public GA102 bench line's read-only
  scans (single hardware line) and are printed as bench-derived, unvalidated
  on the local die; the leaked NVIDIA header and its JSON derivatives were
  not imported, and no fuse field map is asserted (same-die differential is
  still the open item). Live TU11x (1660 SUPER, 2026-12-05): the mapped
  surface ends at 0x227ff (last nonzero word 0x227b0); 0x22000..0x223ff and
  0x22800..0x26ffc read 0xbadf1100 on 4864/4864 words (undecoded, not fuse
  data), and the shifted FUSE_VER (0x25140) sits in that tail while the
  direct 0x824140 is PLM-blocked, so the fuse version is not readable
  through either face.

Architecture identification covers Maxwell through Rubin; the FEAT unlock verdict is available for the mapped Turing/Ampere/Ada/Blackwell families (Blackwell read-only: `--reapply` correctly refuses because the PLM only opens from PL3 firmware). Output uses colored addresses and verdicts on a console; pipes or `NO_COLOR` select plain text. Parked GPUs can be woken through NVAPI GC6Control.

## Driver: embedded, strict remove-when-done

`pmxdrv.sys` (Intel-signed, hash-pinned against the nvoc tree by the hardcoded
`PMXDRV_SYS_SHA256` constant and verified at startup, fail-closed; no
`build.rs`) is **bundled in the exe**. On run:

1. If a PMXDRV device is already up (e.g. deployed by nvoc), it is borrowed —
   no service changes.
2. Otherwise the driver is extracted to `%TEMP%\ssdiag-pmxdrv-<pid>.sys`
   (per-process filename; legacy fixed name swept on cleanup), loaded
   under **its own service name `SSDIAG_PMXDRV`** (kernel, demand-start), and
   on exit — every exit path — the service is stopped, deleted and the temp
   file removed. Nothing is left in the user's service list. Cleanup never
   touches services owned by other tools (the name is ours alone).

Elevation is required for the deploy path (`OpenSCManager`); borrowing an
already-running driver works unelevated only if the device ACL allows it.

### ThrottleStop fallback (`--features throttlestop`)

pmxdrv's `DriverEntry` returns win32 31 on some machines. A separate, opt-in
build swaps the whole physical-memory transport to a **bundled**,
SHA-256-pinned `ThrottleStop.sys` (TechPowerUp 3.0.0.0, 50,216 bytes, SHA-256
`16f83f056177c4ec24c7e99d01ca9d9d6713bd0497eeedb777a3ffefa99c97f0`). The
model is the same as the default build's bundled pmxdrv: the binary is
self-contained, the image is re-hashed at startup and refused on any
size/hash drift (the IOCTL ABI is version-specific). The pinned build carries
CVE-2025-7771 (arbitrary physical read/write, exploited in the wild), which is
why it stays an opt-in artifact outside the default build.

Usage is identical to the default binary - the executable selects the
transport; there are no selector or driver-path flags. It is built with the
normal cargo command plus the feature:

```text
cargo build --release --features throttlestop
target/release/ssdiag.exe --select 1F07 --read-offset 0
```

It deploys the embedded driver under **its own service name `SSDIAG_TS`**
(demand-start, temp copy `%TEMP%\ssdiag-throttlestop-<pid>.sys`), tries
`\\.\SSDIAG_TS` and then `\\.\ThrottleStop`, and stops+deletes the service and
removes the copy on every exit path. It needs elevation like the pmxdrv path.
`--safeboot-arm` stages the whitelist entry for `SSDIAG_TS` in this build, so
the Safe Mode workflow is unchanged.

Every access is a bounded physical-address IOCTL (`0x80006498` read,
`0x8000649C` write); there is no mapping, so register dumps work but are much
slower than pmxdrv - `--prom-bit` (262,144 dword reads for 1 MiB) is the
extreme case. Default runs remain read-only; the write modes are the same
explicit, read-back-verified ones described above. Some blocklists/EDR
products may refuse this driver (win32 1275) even when pmxdrv loads; that
failure is reported, not retried.

## Platform gates (preflight)

Before any deploy, the tool prints three platform gates (also via
`ssdiag --dry-run`, which loads nothing):

- **Secure Boot** — informational, not a refusal. The pinned `pmxdrv.sys` is
  Intel/COMODO cross-signed (leaf cert issued 2018-10-24, no Microsoft root),
  and under the older reading of DSE it fit none of the cross-signing
  carve-outs, so loads were expected to be refused. Field reports disprove
  that as a blanket rule: the driver has loaded with Secure Boot ON on
  multiple machines (bailu974 2026-11-09; D#307 2026-11-28 with SB+HVCI+
  blocklist on; an SR-IOV VF guest 2026-11-10). The tool prints a "may not
  load, just try" warning and lets the load decide; the pass criterion is the
  trailing `driver service removed` plus non-badf MMIO reads, not the SB
  state. The one pre-deploy hard refusal is the tier-2/SDEV gate below.
- **Vulnerable-driver blocklist / core isolation (HVCI)** — informational:
  the pinned hash is **not** on the current Microsoft blocklist (verified
  2026-11 against both the OS-delivered `driversipolicy.p7b` and the fuller
  downloadable policy — no `pmxdrv` entry in any hash form, while in-list
  control hashes do match). These gates refuse nothing for this driver until
  Microsoft adds the hash; see issue #40 for the full evidence trail.

The historical "pmxdrv blocked" experience comes from a different binary: the
2010-era file circulating as `pmxdrv.sys` was WinRing0 1.2.2, which the
blocklist denies under its WinRing0 rules. Note also that 1.0.0.1003 is the
pre-fix build of the Eclypsium-disclosed flaw (CVE-2019-11147, compiled
2019-07-16, fix shipped 2019-11-12) — "not blocked" is not "patched".

## Usage

```text
ssdiag                              # dump every NVIDIA display GPU (auto-discovers BAR0 per card)
ssdiag --inventory                  # unelevated hardware block + family verdict + advisories, exit
ssdiag --dry-run                    # print platform gates + discovered cards, load nothing
ssdiag --prom-bit                   # read-only VBIOS PROM (BAR0+0x300000) BIT / ucode table metadata
ssdiag --fuserows                   # guarded fuse-row capture (+GA10x tail, fingerprint)
ssdiag --fuserows --fuse-window --fuse-json fuse.json
                                    # + full 0x820000..0x825fff sweep, archived per card
ssdiag --reapply                    # + SS0=0x88888888 SS1=0x8 per card where the gate is open
ssdiag --target-offset 0x409664 --value 0x88888888   # arbitrary write + readback (works with the driver failed; see help)
ssdiag --select 1F07                # narrow to functions whose DeviceID matches
```

BAR0 is discovered from the OS for each GPU. Manually supplied physical bases are not accepted; the mapping can differ between EFI, Windows and subsequent boots. An unstarted/parked card may have no PnP BAR0-class window; a full run retries BAR0 from config space after the transport is up, before the BAR0 gate. `--dry-run` reports that case but cannot recover (no transport).

## Build

```text
cargo build --release        # run from tools/ssdiag on a Windows MSVC host
cargo build --release --features throttlestop
                             # same artifact name, ThrottleStop transport
```

The default binary has no ThrottleStop code at all (`#[cfg(feature =
"throttlestop")]`); the feature build is a different executable and does not
change the default artifact. The feature is off by default because the
fallback driver carries an active CVE; it is bundled and hash-pinned in that
build exactly like pmxdrv is in the default build, and the two binaries share
one command line.

## Caveats

- Default runs are read-only; `--reapply` writes only SS0/SS1 behind an open
  gate and verifies by read-back (door-opening stays the EFI stage's job).
  Opt-in write modes go further and carry real risk: `--target-offset A
  --value V` performs arbitrary BAR0 writes (can hit PLM/fuse/any offset and
  can hang the box; recovery = hard reset), `--fuserows[=A-B]` runs the
  guarded physical fuse-row capture, and `--bar1-scan-write` flips dwords in
  live driver VRAM. All are explicit, user-approved and read-back-verified;
  none is part of a default run.
- BYOVD caveat applies (cmp50hx precedent): some anti-cheats frown on kernel
  driver use — this one lives for the duration of the probe only, but a
  simultaneous anti-cheat session may still complain.
- The transport protocol is copied byte-for-byte from nvoc
  `core/src/kmd/pmxdrv.rs` (reverse-engineered + live-verified there); the
  transport definitions must match the driver protocol.

## Example output

<img width="750" height="780" alt="ssdiag register dump and unlock verdict" src="https://github.com/user-attachments/assets/d475654e-bc0a-4def-b48a-05ff6095b118" />
