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
  `-Family 16` / `tu11x` stick requirement, now noting that `all` includes
  tu11x and that GTX 16 / CMP 30HX uses the standard four-gate golden +
  volatile fuse-shadow Row-0/1 re-sense + clean post-Gen3 FLR route
  (downstream cmp30hx-unlocker-proven) - issue #348), and the block ends in
  advisories: Secure Boot on ("may not load" - field reports show the probe
  running on some SB-ON hosts), Turing in legacy GSP mode (the TDR warning),
  laptop chassis, and running Tencent ACE anti-cheat services
  (`ACE-BOOT`/`ACE-BASE`/`ACE-GUARD`, issues #388/#510; the same statuses
  appear in the `PLATFORM:` block as `ACE anti-cheat services = ...`).
  Every other mode prints this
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
  audio/USB-C functions excluded), `--select` narrows. Besides DeviceID
  substrings and `10de:xxxx` it accepts a two-hex-digit PCI bus (e.g. `09`,
  `5A`; exact bus match, no DeviceID substring fallback), `bus:09`, or a full
  BDF (`09:00.0`, `0000:5A:00.0`). `--dry-run` prints the resolved BDF per
  card.
- core/debug block: PMC_BOOT_0, PSTRAPS (decoded BAR1/BAR0/BAR3 sizes),
  FB_SIZE_MIB, GFW PLM/scratch, BSI_SCRATCH15, VGA_WORKSPACE, WPR2 lo/hi,
  MMU PLM + lock window, GSP/SEC2 CPUCTL + mailboxes + EXCI, fuse
  rows — with `badf` bucketing (PRIV_VIOLATION / UNDECODED / FLOORSWEPT).
- Pascal/10-series (0x130..0x13F, 0.9.15, TPC matrix 0.9.16; read-only): the
  default report detects GP100/GP102/GP104/GP106/GP107/GP108 and prints key
  PTOP/ENUM/FECS/PGC6/PLM registers, GPCCS status, topology/OPT status, a
  core GPC x TPC matrix (`STATUS_OPT_TPC_GPC` cells, `OPT_TPC_DEFECTIVE`
  `[DEF]`, `[?? ]` badf, GP100 2 SM/TPC, status-aware `PASCAL ENUM` active
  count), and all 704 `NV_FUSE` catalog entries (0x21000..0x21f54, names
  omit `NV_FUSE_`; `FUSEWDATA` write-only is shown but not read,
  `OPT_PRIV_SFK_*`/`PDI_*` values are redacted, `0xbadf5108` KEY /
  `0xbadf510c` SPEEDO/IDDQ poison are bucketed). `STATUS_OPT_ROP_L2_FBP`
  length follows readable `PTOP_SCAL_FBPS` (0x22438) when in (6,16], with
  GP100/die 0x130 falling back to 8 slots (PR #655: FBP6/7 at
  0x21d88/0x21d8c) and other dies to 6. Pascal has no FEAT SS/OVR
  unlock path and no FLR; `--reapply`/`--fuserows` refuse and
  `--fuse-window` sweeps the Pascal NV_FUSE block. Maxwell/maxwell2
  (GM10x/GM20x, die 0x110..0x12F) likewise have no FEAT SS/OVR track;
  `--reapply`/`--fuserows` refuse and `--fuse-window` does a RAW-only sweep
  of the shared 0x21000 option-bank page (`0x21000..0x21ffc`, write-only
  FUSEWDATA skipped) - no Maxwell fuse catalog exists, so Pascal names are
  NOT applied (printed as scout anchors only); `--fuse-json` records the
  partial sweep with `die=maxwell`/`maxwell2`.
- FEAT clusters of every mapped family on every chip: Turing gains READOUT
  (0x409668, per nlzy); Ampere/Ada/Blackwell share 0x823xxx. Hopper GH100
  (H100/H200, die 0x180, 0.9.6) maps to the same 0x823xxx bank for a read-only
  full scan (GH100 8 GPC x 9 TPC layout; no unlock transaction path, and
  `--reapply` refuses; `0x2300..=0x23FF` inventory rows name it Hopper
  OUT-OF-SCOPE). 0.9.7 uses the 0x10000 physical-slot GR stride from the
  H200 field scan and prints a FUSEROWS PRECHECK line (FUSECTRL_PLM bit4);
  0.9.9 applies the same 0x10000 GR window stride to Blackwell GB20x
  (the GB20x field scan showed the dense 0x8000 sweep aliasing odd slots and
  reporting a false TPC mismatch), enables the Blackwell `gr_plan` block
  (PTOP GPC-slot count, stride 0x10000, relocated PES at `0x822a78+4*slot`),
  and prints the standalone die-aware TPC matrix block in the Blackwell
  default report (PTOP 7x6 GB203 -> 42 TPC / 84 SM; 5070 Ti status vector
  `ff/c1/c0..c0` + `STATUS_OPT_GPC=0x0f81` gives 35/42 TPC = 70/84 SM).
  0.9.14 adds the #418 SDEV+VBS WMI fallback (only when the registry value is
  absent and the SDEV table is present: query
  `Win32_DeviceGuard.VirtualizationBasedSecurityStatus` via an absolute
  PowerShell path with a 4 s timeout, cached once per process; 0/1 clears the
  gate, 2/unexpected/failed stays fail-closed, and the normal path never
  queries WMI), cleans up failed temporary pmxdrv deploys and reuses the
  already-opened exclusive handle (#388), adds human-readable `StartService`
  error hints, and documents the BAR0 teardown workaround for headless /
  hybrid / OCuLink / eGPU OVR-race attempts (#429).
  0.9.15: endpoint + upstream ECAM config diagnostics (`ECAM[...]`
  ID/CMD/BAR0/PMCSR/Lnk) are now default output on every unlock/diagnostic
  flow. When a PnP-disabled card's BAR0 reads all-ones/all-zero (the #472
  CMD MEM/BME-clear shape, also seen on headless/eGPU hosts), ssdiag
  automatically restores PMCSR D0, BAR0 address, endpoint CMD MEM+BME and
  upstream 0x0604 bridge decode through ECAM, then re-verifies `PMC_BOOT_0`
  before Phase 1; on failure it prints the exact reason and stays fail-closed.
  The OVR race also tracks ECAM BAR0/CMD changes across `pnputil
  /enable-device` and remaps/verifies a relocated BAR0 automatically (#429).
  OVR trigger/disable/cleanup pnputil output is captured to
  `%TEMP%\ssdiag-ovr-{trigger,disable,reenable}-<pid>-<n>.log`; the race polls
  the trigger child for its real exit time/code and polls the card's PnP state
  through the trigger window. Exit-0 pnputil failures such as `Access is
  denied.` (#484) are surfaced with the log path and abort the race early
  instead of being misreported as a plain WPR timeout.
  0.9.15 FPB rescue (#522): before `--ovr-race` disables a live card, the
  ECAM rescue now snapshots PCI Flattening Portal Bridge (cap `0x15`) routing
  vectors on every upstream PCIe bridge via FPBVAC/FPBVAD. Windows `pci.sys`
  clears those vectors on disable on Intel Barlow Ridge (`8086:5786`) USB4/TB5
  bridges; `ECAM-RESCUE` restores only changed entries with readback and then
  re-checks `PMC_BOOT_0`, covering the #429/#522 topology. Bridge window reads
  are now aligned dwords (`0x20`/`0x24` shifted), and the PM capability version
  read (`read_pmcsr`) uses the aligned high half-word too.
  0.9.15 parent-chain safety (#492): the upstream ECAM walk now stops at
  the first non-PCI devnode (`ACPI\...` root bridge / `ACPI_HAL\...`) and
  rejects malformed `CM_DRP_ADDRESS` values instead of treating every
  ancestor's bus/address properties as a PCI BDF. Older platforms without
  ECAM/UR containment (X79/C600) can hard-lock on a phantom ECAM read; only
  PCI-enumerated bridge ancestors are read now.
  0.9.13 fixes the TU11x (GTX 16 / CMP 30HX) unlock verdict: the standard
  route writes volatile fuse-shadow rows (and touches neither FEAT_PLM nor
  FEAT_OVR_SM_SPD), so SS0/SS1 stay at factory values and never mirror
  `OPT_SM_SPEED_SELECT_*`. The verdict now checks the shifted fuse-shadow
  readback (`EN_SW_OVERRIDE=1`, three Gen3-disable shadows = 0, seven
  `OPT_SM_SPEED_SELECT_*` shadows = 0, `PRIV_SEC_EN=1`, `GSP_DEBUG_DIS=1`,
  `FUSE_WDATA=0`), the XVE/XP Gen3 policy/capability (`XP3G_OVR0`,
  `PRIV_MISC_1`, `LNKCAP`/`LNKCAP2`) and the TPC matrix; FEAT SS and PLM-gate
  states print as informational on TU11x, the canary text no longer claims
  "SS gone", and the output states that the shadow readback proves state only
  - effective SM rate needs a benchmark. The shifted fuse dump also prints
  `OPT_PCIE_BOOT_GEN23_DISABLE` / `OPT_PCIE_BOOT_GEN3_DISABLE`
  (`0x2157c`/`0x21580`). `tools/diag-unlock.py` mirrors the same logic.
  0.9.16 adds the Pascal core TPC matrix (GPC x TPC cells from
  `STATUS_OPT_TPC_GPC`, `[DEF]` from `OPT_TPC_DEFECTIVE`, `[?? ]` badf,
  GP100 2 SM/TPC, `OPT_TPC_DISABLE_CP` documented as a CP mirror, not a
  defect) and makes `PASCAL ENUM` status-aware (GTX 1080 Ti `GPC0.TPC0` /
  `GPC1.TPC0` cuts -> `grid 30 ... STATUS cuts -> active 28 TPC / 28 SM`);
  `PRI_RING_PROT` is annotated with the same PLM helper as other PLM rows.
  `tools/diag-unlock.py` mirrors the matrix, prints the shared core/debug
  block before its Pascal scan, and matches the refusal wording.
  Unreleased: ACE anti-cheat service detection (`PLATFORM:` line + advisory)
  and dynamic `StartService` 31/1450 hints; error text is now backend-aware
  (the ThrottleStop build no longer tells the user to try the ThrottleStop
  build); explicit opt-in `--pause-ace` stops running known ACE services only
  around the probe driver's `StartService` call and restores/verifies them
  immediately, with cleanup retries on failure.
  0.9.15 Pascal/10-series read-only full scan (GP100/102/104/106/107/108):
  the default report adds key PTOP/ENUM/FECS/PGC6/PLM registers, GPCCS status,
  topology/OPT status, and all 704 `NV_FUSE` catalog entries from
  `docs/pascal-gp104-fuse-catalog.md` (`0x21000..0x21f54`; FUSEWDATA
  write-only is shown but not read, SFK/PDI values are redacted, KEY
  `0xbadf5108` and SPEEDO/IDDQ `0xbadf510c` poison are bucketed). The report
  states that `OPT_*_DEFECTIVE=0` is not a hardware-health proof. On Pascal
  `--fuse-window` sweeps `0x21000..0x21f54`, `--fuserows` and `--reapply`
  refuse (the scan is read-only), and `--fuse-json` records the Pascal sweep.
  `tools/diag-unlock.py` mirrors the same scan.
  0.9.12 adds the experimental GA10x (RTX 30-series, die 0xb7x) OPT-plane
  OVR probe for issue #169 (`--ovr-race --gpc N --ovr-mask M`; explicit only,
  target/drop OVR measured before any driver trigger, clean `RESULT=PROBE-OK`
  when STATUS is unchanged). See the timed OVR section below.
  0.9.11 adds the consumer Blackwell GB20x die table (`GB202` 12x8 =
  96 TPC/192 SM, `GB203` 7x6 = 42/84, `GB205` 5x5 = 25/50, `GB206` 3x6 =
  18/36, `GB207` 2x5 = 10/20; the GB202 RM-dump form `0x21120000` is
  normalized to `0x1B2`), so PTOP/TPC/`gr_plan` summaries print the die name
  and full-die widths instead of `(Blackwell GB20x; no die-table entry)`
  (issue #237 comment 8156098230).
  0.9.10 replaces the PTOP 7x6 `GA102-class (7 GPC x 6 TPC)` summary with a
  die-table summary (AD103: 7 GPC 6/6/6/4/6/6/6 = 40 TPC / 80 SM) and falls
  back to the raw PTOP GPC/TPC fields for unknown dies; Blackwell GB20x
  `GR_GPC_WINDOW`/`gr_plan` at the 0x10000 stride now use dense active-GPC
  slots mapped through `STATUS_OPT_GPC` (5070 Ti: active_mask=0x7e -> slots
  0..5 = GPC1..6, slot6 floorswept), with `gr_plan` STATUS_TPC/PES read at
  the physical GPC index.
  0.9.8 allows `--fuserows` only on the owner-approved H100 GH100
  (10de:2330) with FUSECTRL_PLM bit4=1; H200 (10de:2335) and closed-PLM
  Hopper cards stay refused. On Blackwell
  (GB20x) the bank is readable but host writes are dropped and no
  transaction exists, so the tool also prints the fuse selectors, the
  override master switch, the empty SEC2 PLM, and `FEAT_READOUT_1` decoded
  with the real non-contiguous bit offsets (fields, not rates — Blackwell 3
  is ~half rate, not the Ada 1/8; [status doc](../../docs/blackwell-gb20x-status.md),
  issue #168). Also: the Ada four-write targets, the AD10x 64G-BAR1 line
  (CYA/CFG/XVE/BAR1 cap mirror), the cmp170hx 26-register PLM survey, and
  the Ampere/Ada FEAT sweep.
- TPC floorsweep on Ampere/Ada (issue #169, 0.9.0): per-GPC
  `STATUS_OPT_TPC_GPC` (`0x820c38+4g`, bit n = TPC n, the *effective fused*
  mask) with CTRL (`0x820838+4g`, the writable override nvgpu drives), the
  GPC-level `OPT_GPC_DISABLE`/`OPT_GPC_DEFECTIVE` masks, and the raw
  OPT/DEFECT banks. Dies are identified from `PMC_BOOT_0` (GA100/102/103/104/
  106/107, AD102/103/104/106/107) with per-GPC physical TPC widths; the block
  matrix marks active `[ ON]`, cuts `[OFF]` (yellow, fuse/OPT/CTRL or unknown),
  RECONF cuts `[REC]` (orange; Ampere/Ada `RECONF & ~OVR`), protected defects
  `[DEF]` and unreadable/absent slots, using the 12-slot Ada DEF/CP/RECONF map
  (GPC7..11 relocated; see below). The write path itself is out of scope.
  If the whole-GPC mask (`STATUS_OPT_GPC`, printed as `STAT_GPC`) reads
  `0xbadfxxxx` or `0xffffffff`, the scan retains the raw words and withholds
  the matrix, active counts and cut classification. The pipeline marks the
  TPC scan as failed because it cannot distinguish a disabled GPC from
  individual TPC cuts.
  The matrix resolves the `STATUS = OPT | (RECONF & ~OVR) | CTRL` layer for
  Ampere/Ada by reading per-GPC `OPT_TPC_GPC_RECONFIG` (`0x820788+4g` for
  GPC0..5, then `0x820B94, 0x821218, 0x82121C, 0x821238, 0x82123C, 0x82125C`
  for Ada GPC6..11) and `GPC_OVR` (`0x820a40+4g`) alongside STATUS/OPT/CTRL. A
  RECONF word with bits above the GPC's TPC width is rejected.
  A non-defect cut in an active GPC is orange `[REC]` only when all four
  words are readable, both OPT and CTRL bits are clear, and the unmasked
  RECONF bit is set. A missing or unreadable word leaves the cut yellow
  `[OFF]` on that GPC. The yellow count includes cuts of unknown origin.
  A protected `[DEF]` cell keeps red `DEF` text. Its brackets turn orange
  when the same TPC has an active RECONF bit (`RECONF & ~OVR`), even if
  OPT or CTRL is unreadable. It counts only as a protected defect.
  Turing has no mapped RECONF/OVR plane (`STATUS = OPT | CTRL`), so its OFF cells
  stay yellow and no RECONF/OVR registers are read. The `tpc` block prints
  raw `RECONF=[...] OVR=[...]` rows on Ampere/Ada, a `layers:` note, and the
  raw `TPC_RECFG_G100`, `TPC_RECFG_ADA` (`0x822800+4g`, Ada RPR RECONFIG RAM)
  and `GA100_SM_OVR_RGN` words.
- GR planning plane (issue #237 follow-up, read-only): the `gr_plan` block
  dumps the per-GPC-slot PGRAPH planning-plane words of the 621 gsp_ga10x
  register-capture HAL loop (per-slot UNITS/STATUS_TPC/PES/gate summary plus
  the main-path 35 offsets and the gated 63-offset conditional cluster, all
  extracted from the `0x6126xx` disassembly). The `0x6126xx` function is a
  trace-only capture routine (values serialized to GSP trace buffers, never
  compared), not a fuse-vs-planning consistency check; the #237 reject is
  SEC2 `AHESASC` `MBOX0=0x9F`, which fires before GSP-RM GR init.
  On Turing, consumer Ampere (GA10x), and Ada the GR per-GPC windows are
  0x8000 dense over the active GPCs (field proof: TU106, AD107, and desktop
  GA104 `10de:2487` — four active GPCs at `0x500420/0x508420/0x510420/0x518420`
  with four distinct `0x500480+0x8000*unit` values and `0x520420=0xbadf2024`
  floorswept, matching archived GA102/GA104/GA107 `UNITS` captures; the 621
  image's 12-slot capture variant advances the base by 0x8000, `c.lui a5,8` at
  FO `0x61181a`). These branches walk dense units `0..active-1`, map each to
  its physical GPC via `STATUS_OPT_GPC` (0x00021c1c Turing / 0x00820c1c
  Ampere/Ada), and read `STATUS_OPT_TPC_GPC` per physical GPC (0x00021c38 /
  0x00820c38; Turing skips PES, Ampere GA10x and Ada read PES at
  0x00820dbc+4*g). GA100 (`0x170`) stays on the legacy 0x10000 8-slot sweep
  until measured directly.
  Blackwell GB20x uses the 0x10000 window stride with dense active-GPC
  slots mapped through `STATUS_OPT_GPC` (5070 Ti: active_mask=0x7e -> slots
  0..5 = GPC1..6), and PES relocated to `0x822a78+4*physical_gpc`; Hopper
  keeps the 0x10000 stride with physical-slot ordering and the legacy PES
  offset.
- topology block (default, read-only): `GR_TOPO` `0x409604` decoded as the
  envytools `gf100_hub_ctxctl UNITS` word (`gpc_count` bits[4:0],
  `rop_partitions` bits[20:16], byte3 FBIO slots, byte1 raw) and
  cross-checked against PTOP `0x22430` full-die GPC count, `RING_ENUM_GPC`
  `0x120078`, and the family-appropriate `STATUS_OPT_GPC` effective mask
  (`0x021c1c` Turing, `0x820c1c` Ampere/Ada/Blackwell). The PRI ringmaster
  read-only words (`RING_ENUM_GPC/FBP/LTC/SYS`, `RING_GLOBAL_CTL`,
  `RING_COMMAND`, `RING_START_RESULTS`, `RING_INTERRUPT_STATUS0/1`,
  `RING_PRIV_LEVEL_MASK`, `RING_RESET_PLM`, `RING_DEBUG`, `GPC_RS_MAP[0..11]`)
  are decoded with badf bucketing, and per-GPC GR unit TPC counts
  (`0x00502608+STRIDE*g`; Turing/Ampere/Ada 0x8000 dense, Hopper/Blackwell 0x10000
  window stride; Blackwell dense active-GPC slots, Hopper physical slot) are summed and compared with the `STATUS_OPT_TPC_GPC`
  active TPC count (GPC disable mask applied). The `GR_UNIT_TPC` summary
  reports `MATCH` when the totals and per-GPC counts agree. For example,
  [GA104 #482](../../docs/evidence/issue482-2487-ga104-tpc-map-1231/GA104.txt#L664-L668)
  has 3, 3, 4 and 4 active TPCs on GPC2 through GPC5, for a total of 14.
  Equal totals with different per-GPC counts give `SUM MATCH, PER-GPC MISMATCH`.
  In [GA102 #421](../../docs/evidence/issue421-2216-ga102-quadro-resense-1230/ssdiag-0.9.13-10de2216-20261230.txt#L675-L677),
  both totals are 34. Under the reported mapping, GR counts one fewer TPC
  on GPC2 and one more on GPC5. The per-GPC warnings show the affected rows.
  Unequal totals give `MISMATCH`. Incomplete comparisons give `SKIPPED`.
  A `GR_GPC_WINDOW` block (P0 GPC0 power/routing probe) prints every GPC's `UNITS`
  (`0x00502608+STRIDE*g`), `RED_SWITCH` (`0x00502614+STRIDE*g`: `PAUSE_GPC`
  bit1, `POWER_GPC` bit5, `ENABLE_GPC` bit9, `UNK11` bit11) and
  `MYINDEX/GPCID` (`0x00502618+STRIDE*g`), so a disabled GPC0 can be compared directly with
  the active GPCs. Explicit warnings cover GR-vs-PTOP/ring/status GPC-count
  disagreements, zero-GPC GR units, TPC-sum mismatches, unreadable per-GPC
  window words, `RED_SWITCH` not powered/enabled or paused, ring
  reset/connectivity/fault bits, and unreadable or unknown-die cases are
  reported conservatively without decoding.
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
  zero cannot vanish from the nonzero-only run output; on Maxwell/maxwell2
  (unreleased) it reads the shared 0x21000 option-bank page
  (0x21000..0x21ffc, FUSEWDATA skipped) RAW ONLY with no name catalog;
  `--fuse-json` writes one schema object per card (now with `window_base`)
  for offline differential work. The GA10x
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
- Ampere barrier telemetry (issue #169, read-only; Ampere family only):
  prints the Samsung 8N security monitors (`SEC_MON` `0x825800`, `SCPM`/`POD`
  `0x825894..a0`, extended PLMs `0x823b00..1c` including `SECURITY_MONITOR_PLM`
  and stock-open `0x823b14`; `0x825c00..0x825fff` `KFUSE` is deliberately
  skipped), `GC6_AON` (`0x11839c`), `BSI_PGOOD` (`0x118020..2c`), `BSI_OVR`
  (`0x1182ac/b0`), `PBUS_SW_SCRATCH[05/21/25]`, `FPF_GSP_UCODE9` (`0x8241e0`),
  `OPT_SECURE_{PMGR_ROM,CTRL,DEBUGCTRL}_WR_SECURE` (`0x820164/5b4/b7c`),
  `PRI_RING_TPC` (`0x124054+0x800*g`, cross-checked against
  `STATUS_OPT_TPC_GPC`), and the read-only `PMGR_I2C` PLM/timing/override +
  `GPIO0_OUTPUT_CNTL` (`0x21200`, `VID_PWM` `sel=0x5d`) board power-control
  surface. All blocks fail closed on `0xbadfxxxx` and all-ones (`0xffffffff`)
  unreadable reads. `tools/diag-unlock.py` mirrors the same output.
- Ampere/Ada FEAT ECC / READOUT_3 / XVE capability diagnostics (read-only,
  Ampere/Ada only; mirrors `tools/diag-unlock.py` `print_ampada_ecc_diag()`):
  prints `FEAT_PLM_0`, `OPT_ECC_EN`/`OPT_OVR_DIS`, `FEAT_OVR_ECC/ECC_1/ECC_2`,
  `ROW_REMAP`, `READOUT_0/2/3`, `OVR30/38`, decoded `dram_b16` / SRAM ECC units
  (`SM_LRF`, `SM_L1_DATA`, `SM_L1_TAG`, `LTC`, `SM_CBU`), `FBPA_CSTATUS` /
  `FBHUB_TOP` / `LMR`, `LTC0_LTS0` ECC status/counters/INTR3, and the XVE hidden
  capability decode (MSI-X present/hidden/linked/vectors, SR-IOV hidden/linked/
  totalVFs, ReBAR max/current MiB) plus `XVE_C/D0/D4/ED0` PLMs. All decode paths
  fail closed on `0xbadfxxxx` and all-ones reads; no writes.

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

### StartService error hints

When service creation or start fails, ssdiag prints both the raw win32 code
and an English explanation with common causes. Frequent codes: 1450
(`ERROR_NO_SYSTEM_RESOURCES`: SCM/kernel refused to start the temporary probe
driver; not a GPU/unlock failure and not necessarily a RAM shortage—check
security-software vulnerable-driver blocking such as Huorong, add the bundled
driver's SHA1/SHA-256 exception (default pmxdrv SHA1
`9e5fcaea33c9a181c56f7d0e4d9c42f8edead252`; ThrottleStop build SHA-256
`16f83f056177c4ec24c7e99d01ca9d9d6713bd0497eeedb777a3ffefa99c97f0`), inspect
stale service/device/temp files, or reboot), 31 (`ERROR_GEN_FAILURE`:
DriverEntry or kernel load refusal—stale device/symlink/service, concurrent
probe driver, or (default pmxdrv build only) try the ThrottleStop build),
577 (`ERROR_INVALID_IMAGE_HASH`), 1275 (`ERROR_DRIVER_BLOCKED`), 1084
(`ERROR_NOT_SAFEBOOT_SERVICE`; use `--safeboot-arm`/`--safeboot-disarm`), 5
(`ERROR_ACCESS_DENIED`), 1058 (`ERROR_SERVICE_DISABLED`), and 2/3 (temporary
image missing/quarantined). The hints are backend-aware: the ThrottleStop
build no longer suggests trying the ThrottleStop build.

Kernel-mode blocking is not limited to antivirus/EDR: anti-cheat drivers can
block the temporary probe driver at the same `StartService` stage (issues
#388/#510). Tencent ACE (Anti-Cheat Expert)'s `ACE-BOOT` kernel driver was
confirmed across multiple field reports: while it is running, ssdiag can fail
with `win32 31` (sometimes `1450`) with no CodeIntegrity/Defender block
events; `sc stop ACE-BOOT` made the scan succeed immediately and `sc start
ACE-BOOT` reproduced the failure. ssdiag now detects known ACE services
(`ACE-BOOT`, `ACE-BASE`, `ACE-GUARD`) read-only in the `PLATFORM:` block and
inventory advisory, and the 31/1450 error path re-queries them and appends an
ACE-specific hint. This is a temporary conflict - **do not uninstall ACE or
the game, and no ACE files are modified**: exit the game/ACE client, stop the
running service(s) from an elevated prompt (`sc stop ACE-BOOT`), run ssdiag,
then `sc start ACE-BOOT` (or reboot) to restore them. Explicit opt-in
`--pause-ace` automates that best-effort pause/restore only around the
temporary probe driver's `StartService` call (startup types/files are never
changed; each stop/restore is printed and verified; a failed restore is
retried by the cleanup hooks). It requires elevation and still cannot defeat
service ACLs/self-protection; if the ACE client auto-restarts the service,
fully exit it first (one #388 report only passed after a temporary
uninstall/reinstall). See
[`docs/ssdiag-platform-gates.md` §2b](../../docs/ssdiag-platform-gates.md).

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

- **tier-2 "secure PCI" (SDEV + VBS)** — the one pre-deploy hard refusal.
  With the SDEV (Secure Devices) ACPI table present and VBS running (registry
  `VirtualizationBasedSecurityStatus = 2`, or registry value absent and the
  WMI `Win32_DeviceGuard.VirtualizationBasedSecurityStatus` fallback = 2), a
  raw config-space read is a machine-wide bugcheck
  `0x1EA SECURE_PCI_CONFIG_SPACE_ACCESS_VIOLATION`, so the tool refuses before
  deploying anything. When the registry value is absent and SDEV is present,
  `preflight` queries that WMI field once (cached for the process, 4 s timeout)
  and prints `WMI VBS status (fallback)`: `0` (off) / `1` (configured-not-
  running) clears the gate, while `2`, an unexpected value, or a failed/
  timed-out query stays fail-closed (issues #244/#418). The query runs only in
  this rare fallback combination, never on the normal path. On Windows 11
  24H2/26H2, turning off `EnableVirtualizationBasedSecurity`, HVCI, SystemGuard
  and Secure Boot does not necessarily stop VBS: the Windows Hello/ESS
  DeviceGuard scenarios (`Scenarios\WindowsHello`, `Scenarios\SecureBiometrics`)
  can keep VBS running, so with SDEV present the WMI status stays RUNNING (2)
  and the gate correctly refuses (issue #528 - not a false positive). Trust the
  WMI runtime status, not the config switches; OS-side troubleshooting is in
  [platform gates §2a](../../docs/ssdiag-platform-gates.md) and the
  [FAQ](../../docs/faq.en.md#ssdiag).
- **Secure Boot** — informational, not a refusal. The pinned `pmxdrv.sys` is
  Intel/COMODO cross-signed (leaf cert issued 2018-10-24, no Microsoft root),
  and under the older reading of DSE it fit none of the cross-signing
  carve-outs, so loads were expected to be refused. Field reports disprove
  that as a blanket rule: the driver has loaded with Secure Boot ON on
  multiple machines (bailu974 2026-11-09; D#307 2026-11-28 with SB+HVCI+
  blocklist on; an SR-IOV VF guest 2026-11-10). The tool prints a "may not
  load, just try" warning and lets the load decide; the pass criterion is the
  trailing `driver service removed` plus non-badf MMIO reads, not the SB
  state.
- **Vulnerable-driver blocklist / core isolation (HVCI)** — informational:
  the pinned hash is **not** on the current Microsoft blocklist (verified
  2026-11 against both the OS-delivered `driversipolicy.p7b` and the fuller
  downloadable policy — no `pmxdrv` entry in any hash form, while in-list
  control hashes do match). These gates refuse nothing for this driver until
  Microsoft adds the hash; see issue #40 for the full evidence trail.
- **ACE anti-cheat services** — informational/advisory: `preflight` queries the
  known Tencent ACE services (`ACE-BOOT`, `ACE-BASE`, `ACE-GUARD`) read-only
  and prints `ACE anti-cheat services = ...` when any are installed; a running
  service triggers an advisory because `ACE-BOOT` can make `StartService`
  fail with win32 31/1450 (issues #388/#510). This is never a hard gate.
  `--pause-ace` is an explicit opt-in that stops running known ACE services
  only around the temporary probe driver's `StartService` call and restores
  them immediately afterwards (see StartService error hints above).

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
ssdiag --pause-ace                  # explicit opt-in: pause running ACE services only around driver start
ssdiag --prom-bit                   # read-only VBIOS PROM (BAR0+0x300000) BIT / ucode table metadata
ssdiag --fuserows                   # guarded fuse-row capture (+GA10x tail, fingerprint)
ssdiag --fuserows --fuse-window --fuse-json fuse.json
                                    # + full 0x820000..0x825fff sweep, archived per card
ssdiag --reapply                    # + SS0=0x88888888 SS1=0x8 per card where the gate is open
ssdiag --target-offset 0x409664 --value 0x88888888   # arbitrary write + readback (works with the driver failed; see help)
ssdiag --cmp40hx-gen3               # CMP 40HX (10de:1f0b) OS-side Gen3 activation (see below)
ssdiag --pascal-unlock              # Pascal volatile TPC unlock (allowlist; GP100 experimental; see below)
ssdiag --select 1F07                # narrow to functions whose DeviceID matches
ssdiag --select 09                  # or select by two-hex-digit PCI bus (09 / 5A / bus:09 / 09:00.0)
```

The one-shot pipeline check is part of the default `ssdiag` probe output
(read-only, normal pmxdrv/BAR0 path, no writes); the old `--pipeline-check`
flag and its `=N` exact-SM target assertion were removed (an old invocation
prints a removal hint and exits 2). On Turing it prints PASS/FAIL lines for
FEAT SS unlock, the eight PLM gates (`FEAT_PLM`, `DEBUGCTRL_PLM`, `XVE_B_PLM`,
`XP3G_PLM0`, `FLOORSWEEP_PLM`, `PMGR_E5C8_PLM`, `PMGR_E2B0_PLM`,
`PMGR_E2B4_PLM`), the reverse TPC fuse shadow (active TPC/SM count,
per-GPC status/OPT/CTRL masks, `EN_SW_OVERRIDE=1`), the live ReBAR BAR1
aperture via ECAM, and a per-GPC x per-TPC block matrix of the floorsweep
state. On Ampere (GA10x/GA100) and Ada (AD10x) it prints FEAT SS state, fuse
controller/PLM reads, the die-aware per-GPC x per-TPC matrix, an
experimentability summary (OFF candidates vs protected defects) and the same
ReBAR aperture line.

The default `ssdiag` dump on Ampere/Ada also prints the same die-aware `tpc`
scan instead of the old fixed 8-GPC raw window, so a normal run already gives
the complete GPC/TPC map.

The TPC section identifies the die from `PMC_BOOT_0[31:20]` and applies that
die's full-die layout (all dies use 2 SM per TPC). Turing:

| die | PMC_BOOT_0 die | GPC | TPC/GPC | full TPC | full SM | notes |
|---|---:|---:|---:|---:|---:|---|
| TU102 | `0x162` | 6 | 6 | 36 | 72 | Titan RTX / 2080 Ti class |
| TU104 | `0x164` | 6 | 4 | 24 | 48 | 4-TPC/GPC: STATUS[5:4] hardwired 1, ignored |
| TU106 | `0x166` | 3 | 6 | 18 | 36 | RTX 2070 / CMP 40HX class (local bench) |
| TU116 | `0x168` | 3 | 4 | 12 | 24 | GTX 1660 Ti / 1660 Super class |
| TU117 | `0x167` | 2 | 4 | 8 | 16 | GTX 1650 / 1630 class |

Ampere (30 series) and Ada (40 series):

| die | PMC_BOOT_0 die | GPC x TPC/GPC | full TPC | full SM | field anchors / notes |
|---|---:|---|---:|---:|---|
| GA100 | `0x170` | 8 x 8 | 64 | 128 | compute die; GPC7 DEF/CP pair is GA100-only |
| GA102 | `0xB72` | 7 x 6 | 42 | 84 | 3090 82 SM = GPC6 one TPC cut |
| GA103 | `0xB73` | 6 x 5 | 30 | 60 | 3080 Ti Laptop 58 SM = GPC2.TPC2 defect; STATUS bit 5 sentinel |
| GA104 | `0xB74` | 6 x 4 | 24 | 48 | 3070 46 SM = GPC4.TPC0 cut; STATUS[5:4] sentinel |
| GA106 | `0xB76` | 3 x 5 | 15 | 30 | 3060 12GB 28 SM = GPC0.TPC3 defect (DEF/CP=0x8); STATUS bit 5 sentinel |
| GA107 | `0xB77` | 2 x 5 | 10 | 20 | 3050 Laptop 16 SM = GPC0.TPC2 defect + GPC1.TPC0 trim; STATUS bit 5 sentinel |
| AD102 | `0x192` | 12 x 6 | 72 | 144 | 4090 128 SM = GPC0 whole cut + GPC1/2 one TPC each; GPC7..11 DEF/CP + GPC6..11 RECONF mapped (ad102-fuse-map) |
| AD103 | `0x193` | `6/6/6/4/6/6/6` | 40 | 80 | mixed width: GPC3 has 4 TPC; 4080 76 SM, 4070 Ti Super 66 SM |
| AD104 | `0x194` | 5 x 6 | 30 | 60 | 4070 Super 56 SM = GPC0.TPC0 trim + GPC4.TPC2 defect |
| AD106 | `0x196` | 3 x 6 | 18 | 36 | 4070 Laptop 36 SM full; 4060 Ti 34 SM cut |
| AD107 | `0x197` | 3 x 4 | 12 | 24 | 4060 Laptop 24 SM full; 4050 Laptop 20 SM = GPC0/1 one TPC each; STATUS[5:4] sentinel |

On GA10x/Ada GPC0..6 the per-GPC DEF/CP words are the shared GA100 dictionary
family (`0x8205c8/0x820508/0x82050c/0x820514/0x820564/0x8205ac/0x820b84` and
`0x820230/0x820504/0x8205f4/0x8205a0/0x8204c4/0x8204cc/0x820b8c`); the GA100
GPC7 pair (`0x820b80/0x820b88`) is **not** the Ada slot. Ada uses the relocated
12-slot tables from `binulahi/ad102-fuse-map` (cross-checked on public
`nvmmonkey/ad102-fuse-map` dumps; `STATUS == DISABLE | RECONF` closes 12/12
GPCs):

| GPC | OPT_TPC_GPCn_DEFECTIVE | OPT_TPC_GPCn_DISABLE_CP | OPT_TPC_GPCn_RECONFIG | OPT_TPC_GPCn_DISABLE |
|---:|---|---|---|---|
| 0..5 | `0x8205c8/508/50c/514/564/5ac` | `0x820230/504/5f4/5a0/4c4/4cc` | `0x820788/78c/790/794/798/79c` | `0x820760+4g` |
| 6 | `0x820b84` | `0x820b8c` | `0x820b94` | `0x820778` |
| 7 | `0x8210a0` | `0x821260` | `0x821218` | `0x82077c` |
| 8 | `0x8210a4` | `0x821264` | `0x82121c` | `0x820780` |
| 9 | `0x8210a8` | `0x821268` | `0x821238` | `0x820784` |
| 10 | `0x8210ac` | `0x82126c` | `0x82123c` | `0x820ba0` |
| 11 | `0x8210b0` | `0x821270` | `0x82125c` | `0x820ba4` |

Absent GPC slots beyond the die domain are never scanned (`STAT_GPC`
whole-GPC disables dominate the row). Only an unreadable/unmapped DEF/CP word
(unknown die or badf) is shown as `[DEF/CP map n/a]` and excluded from the
proven candidate count. If any individual cut has unknown protection, the
report keeps the caveat and omits the claim that every cut has a DEF/CP marker.

Example (TU106, 18-SM reverse target: `[7,7,7]` disables TPC0..2 in every
GPC; `[ ON]` = active TPC = 2 SM, yellow `[OFF]` = fuse/OPT/CTRL disable,
orange `[REC]` = RECONF cut (Ampere/Ada only), red `[DEF]` = protected defect):

```text
       TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
  GPC0 [OFF] [OFF] [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
  GPC1 [OFF] [OFF] [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
  GPC2 [OFF] [OFF] [OFF] [ ON] [ ON] [ ON]   3 TPC / 6 SM
  total: 9/18 TPC active = 18/36 SM (TU106: 3 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 9 fuse/OFF (yellow), 0 RECONF (orange), 0 protected defect DEF
```

Cell classification follows upstream CMP 40HX: its TPC unlock preserves
`safe = opt_dis & (defective | disable_cp)` and clears only non-defective,
non-CP bits. Accordingly, when the effective `STATUS_OPT_TPC_GPC` bit is set
(TPC off):
- a bit in `OPT_TPC_GPCn_DEFECTIVE` or `OPT_TPC_GPCn_DISABLE_CP` is a
  protected defect -> red `[DEF]` (Turing GPC0..5: `0x0215c8/0x021508/0x02150c/
  0x021514/0x021564/0x0215ac` and `0x021230/0x021504/0x0215f4/0x0215a0/0x0214c4/
  0x0214cc`; GA10x/Ada addresses in the table above);
- otherwise, on Ampere/Ada, if the OPT/CTRL bit is clear and the unmasked
  `RECONF` bit (`RECONF & ~OVR`) is set -> orange `[REC]` (the cut is in the
  RECONF plane, not an OPT/CTRL shadow);
- otherwise it is an active fuse/OPT/CTRL disable (factory SKU binning, or the
  loader's volatile reverse shadow writing OPT/CTRL) -> yellow `[OFF]`.
  If the DEF/CP word is unreadable (badf) or the die/GPC map is unknown, the
  OFF cell is flagged as protection-unmapped and excluded from the proven
  candidate count.
The raw per-GPC `STATUS`/`OPT`/`CTRL`/`DEFECTIVE`/`DISABLE_CP` words are printed as an aligned table above the matrix (one row per GPC); Ampere/Ada also prints `RECONF=[...] OVR=[...]`, followed by `STAT_GPC` and `PTOP_FS_STATUS`.

Scope of DEF/CP markers: `OPT_GPC_DEFECTIVE=0`, `GPC_DISABLE_CP=0`, and
per-TPC `DEFECTIVE=0`/`DISABLE_CP=0` record only the absence of a readable
defect/CP marker at that granularity — they do not prove functional silicon
health, and an in-OS register or topology readout alone does not establish
functional operation, which requires independent validated execution evidence
(see the [#652 assessment](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/652#issuecomment-8298814244),
where `OPT_GPC_DEFECTIVE=0` and `GPC_DISABLE_CP=0` coexisted with per-TPC
`GPC5.TPC2 [DEF]`, and [`docs/pascal-gp104-gpc2-defect.md`](../../docs/pascal-gp104-gpc2-defect.md)).
Conversely, an unknown or unreadable protection word (including inside a
whole-GPC-disabled row where the matrix prints `[OFF] ... (GPC disabled)`
without a `[DEF/CP map n/a]` row tag) or a coarse GPC/TPC `[DEF]` marker
does not by itself prove permanent failure of every sub-unit; sub-TPC defect
classification on Ampere remains open ([#651](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/651)).

The mutating loader marker supports `sm=34` (default, GPC0.TPC0 disabled) or
`sm=18` (3 TPCs disabled in each of GPC0..2); the default ssdiag pipeline
check reports any consistent reverse-shadow target (the old
`--pipeline-check=N` exact-active-SM assertion was removed with the flag).
A `badf*` gate read (for example `0xbadf1100`, UNDECODED) is reported as
`UNREADABLE` in red, not `CLOSED`: OS-side readback poison is not a hardware
closed PLM, and the EFI handoff readback is authoritative for those gates.

### Export unlock status (`--unlock-json`)

```text
ssdiag --unlock-json unlock.json
ssdiag --select 10de:2488 --unlock-json=-
```

The export is read-only unless `--reapply` is passed, and writes one
`nvuu-unlock/v1` document with a `gpus` array for all selected cards. Use a new
file or `-` for JSON on stdout and diagnostics on stderr. The probe skips
automatic wake and BAR0 recovery. If you also request `--reapply`, the report
samples the final readback together after the write. `--unlock-json` conflicts
with standalone modes including `--dry-run`, `--inventory`, `--safeboot-*`,
`--cmp40hx-gen3`, `--raw-io`, `--raw-watch`, `--pascal-unlock`,
`--pascal-unlock-clear`, `--pascal-reset-default`, `--pascal-pmu-dmem-dump`,
`--pascal-pmu-imem-dump`, `--target-offset`/`--value`, `--bar1-scan-write`, and
`--fuserows`.

Top-level fields:

- `schema`: always `"nvuu-unlock/v1"`.
- `tool`: always `"ssdiag"`.
- `version`: `ssdiag` package version string.
- `gpus`: array of per-GPU objects in discovery order.

Per-GPU fields (missing or unreadable values are `null`):

- `pci_bdf`: normalized BDF string with a fixed `0000:` domain prefix (for example `"0000:01:00.0"`).
- `pci_id`: lowercase `10de:<device>` string.
- `subsys_id`: lowercase `<vendor>:<device>` subsystem ID (converted from Windows `SUBSYS_<dev><ven>`), or `null` when absent/`00000000`/`FFFFFFFF`.
- `arch`: lowercase die name when matched via `PMC_BOOT_0` (for example `"ga104"`, `"tu106"`, `"gp106"`), falling back to the detected family name.
- `name`: adapter display name from Windows inventory.
- `pmc_boot_0`: 8-hex-digit `PMC_BOOT_0` value (`"0x..."`), or `null`.
- `feat_plm`: 8-hex-digit FEAT `PLM` register value (`0xffffffff` means open on Turing/Ampere/Ada), or `null` when poisoned/unreadable.
- `ss0`: 8-hex-digit FEAT `SS0` register value, or `null` when poisoned/unreadable.
- `ss1`: 8-hex-digit FEAT `SS1` register value, or `null` when poisoned/unreadable.
- `readout1`: 8-hex-digit `READOUT` (Turing) or `READOUT_1` (Ampere/Ada/Hopper/Blackwell) register value, or `null` when poisoned/unreadable. Bits `[26:0]` encode the active rate-limit state; `0` means no rate limit bits remain set.
- `bar1_mib`: live BAR1 aperture in MiB decoded from ECAM `0xbc0` (when readable and index is in `1..23`) with fallback to the PCIe ReBAR capability current size index (`0..23`), or `null` when BAR1 base is `0` or neither index is valid.
- `status`: `"unlocked"`, `"partial"`, `"locked"`, or `"unknown"`.
  - Turing (non-TU11x)/Ampere/Ada: `"unlocked"` when `feat_plm == 0xffffffff`, `ss0 == 0x88888888`, `ss1 == 0x00000008`, and `readout1 & 0x07ffffff == 0`; `"partial"` when any of `feat_plm == 0xffffffff`, `ss0 == 0x88888888`, or `ss1 == 0x00000008` holds without meeting all four conditions; `"locked"` when all four are readable and none of those match; `"unknown"` when any of the four is missing/unreadable.
  - TU116/TU117 (`is_tu11x_die`): evaluated from the fuse-shadow and Gen3 policy checks (`tu11x_fuse_state`): `"unlocked"` when `unlocked()` passes, `"unknown"` when unreadable or missing, `"partial"` when either shadow or Gen3 policy passes, otherwise `"locked"`.
  - All other families (including Pascal, Hopper, and Blackwell): `"unknown"`.
- `die_tpc`: full die TPC count from the known die table, or `null` when unknown.
- `stock_tpc`: always `null` because `ssdiag` has no factory SKU TPC baseline table.
- `active_tpc`: exact live TPC count only when `die_tpc` is known and every GPC status read succeeded without poison; otherwise `null`.
- `tpc_exact`: `true` iff `active_tpc` is non-`null`.

For benchmarks, see [nvbench releases](https://github.com/Skyworks-Neo/nvoc/releases)
and [bench.skyw.top](https://bench.skyw.top). ssdiag uploads nothing.

## CMP 40HX OS-side PCIe Gen3 activation (`--cmp40hx-gen3`)

This is the user-mode half of the CMP 40HX (`10de:1f0b`, TU106) PCIe Gen3
path; it is **not** the pre-driver fuse-shadow stage. It runs as a standalone
Administrator-only path before any pmxdrv/probe work: it loads no kernel
driver, maps no BAR0, performs **zero BAR0/fuse writes**, edits no ESP file
and creates no scheduled task. A normal Windows boot with closed PLM gates
cannot be unlocked this way - boot through the pre-driver EFI cmp_gen3 stage
first, then run this command after the NVIDIA driver has loaded.

What it does, in order:

1. strict PnP identity gate: only `VEN_10DE&DEV_1F0B` is acted on; every other
   selected adapter prints an explicit refusal with zero writes (no
   `10de:1f0b` selected => exit 2, zero writes);
2. `RMPcieLinkSpeed=0x5` (Gen2+Gen3 policy) is written to the adapter's
   validated `Control\Class` key after checking `MatchingDeviceId` names
   `VEN_10DE&DEV_1F0B`, and read back (already `0x5` = no write). This is a
   load-time `nvlddmkm`/RM policy: a newly written value only affects the next
   driver load, so the same-boot RM request below may return `0x56` until a
   reboot (through the EFI cmp_gen3 stage) reloads the driver;
3. `NV2080_CTRL_CMD_BUS_SET_PCIE_SPEED` (`0x20801805`) speed 2 then 3 is
   issued through the loaded `nvlddmkm.sys` via `\\.\NvAdminDevice`
   (`0x08DE0004` enum adapters, `0x08DE0008` escape, NVOS21/NVOS62/NVOS63
   envelopes), with a `D3DKMTEscape` fallback. The card is matched through RM
   IDs (`NV2080_CTRL_CMD_BUS_GET_PCI_INFO` devID `0x1F0B10DE`), transient RM
   statuses (`0x03`/`0x55`/`0x63`, and `0x56` only while speed changes are
   not disabled) are retried, and the before/after link speed and width from
   `NV2080_CTRL_CMD_BUS_GET_INFO_V2` are read back and printed as the verdict.

Exit codes: `0` registry + RM verdict verified, `1` registry/RM incomplete,
`2` identity/admin/usage refusal (zero writes). The EFI cmp_gen3 fuse-shadow
unlock is volatile per boot and this command performs no BAR0/fuse writes;
rerun the pre-driver EFI stage every boot. BAR0/PLM gate read-back is skipped
on this path deliberately (no pmxdrv load). Only `--select` may accompany
`--cmp40hx-gen3`; other action flags are refused up front.

## Terminal on the target GPU (Pascal unlock / OVR race)

Before `--pascal-unlock` (non-dry-run), `--pascal-reset-default`, and
`--ovr-race` enter their unlock write phase, ssdiag checks whether its terminal
host (`WindowsTerminal.exe`, `conhost.exe`, or another ancestor window host)
appears to render on the target GPU. If so, it warns that the unlock may
complete while the terminal window disappears or freezes. When a distinct
other display adapter exists and Windows is 11 22H2+ (build 22621+), it offers
to temporarily bind the terminal executable to that other GPU through the
Windows Graphics Settings per-app preference:

```text
HKCU\Software\Microsoft\DirectX\UserGpuPreferences
  <full terminal exe path> = SpecificAdapter=<VEN>&<DEV>&<SUBSYS>;GpuPreference=1073741824;
```

`SpecificAdapter` is the `VendorId&DeviceId&SubSysId` form used by Windows 11
Settings, not a UUID or LUID; unrelated preference tokens (for example
`AutoHDREnable`) are preserved. Windows applies the preference only when the
terminal process starts, so answering `y` writes and read-back-verifies the
new value, backs up the original to
`%TEMP%\ssdiag-terminal-gpu-restore.txt`, prints the rerun instruction, and
**exits with code 2 before any OVR/Pascal unlock writes**. Close and reopen the
terminal, then rerun the same command; the new terminal should start on the
other GPU. That rerun reloads the backup file and restores the original
registry value automatically when it exits (or via its panic/console cleanup
hooks). If the user declines, or no other GPU/interactive console/build 22621+
is available, ssdiag leaves the registry unchanged and continues with the
window-risk warning. Binding rendering to another GPU does not help if the
physical monitor showing the window is itself driven by the target GPU: a
reset/disable of that GPU may still blank that monitor.

## Pascal volatile TPC unlock (`--pascal-unlock`, PR #653/#665/#630/#674)

`--pascal-unlock` is a standalone WRITE MODE for the allowlisted Pascal
cards:

| Card | Device ID | Die | Evidence / status |
|---|---|---|---|
| GTX 1060 3GB | `10de:1c02` | GP106 (0x136) | PR #653 (9->10 SM) |
| GTX 1080 Ti | `10de:1b06` | GP102 (0x132) | PR #665 / #578 (28->30 SM, stock `OPT_TPC_DISABLE=0x21`) |
| GTX 1070 | `10de:1b81` | GP104 (0x134) | PR #630 comments; whole-GPC 15->20 SM |
| Quadro P4000 | `10de:1bb1` | GP104 (0x134) | PR #674: 14->20 SM + 1->2 NVENC (two-pass XVE SW_RESET; requires `--pascal-force-multi-tpc` for 6 TPCs) |
| P100 | `10de:15f0/15f7/15f8/15f9/15fa` | GP100 (0x130) | **EXPERIMENTAL allowlist**; read-only evidence `docs/evidence/gp100-15fa-ph402-32g/`, zero-sense physical validation pending |

GP108 (die 0x138) has topology/read-only support only and is **not** in the
unlock allowlist. P104-100 1b87 remains out of the allowlist (#661 is read-only
topology only; #704 is a community self-report with external scripts/payload
and no repository-side ROM extraction/audit yet).

The device ID and the PMC_BOOT_0 die must both match the allowlist entry
(identity mismatch is refused). The sequence is the same for all:
Row 0/1 zero-sense (`FUSECTRL` `0x21000` = `0x04000000` -> `0x04000003` ->
`0`, 5 ms sleeps), `EN_SW_OVERRIDE` `0x21040` = 1, `OPT_TPC_DISABLE`
`0x21354` = 0, optionally `OPT_NVENC_DISABLE` `0x21414` (PR #674: when stock
has non-defective NVENC disable bits, e.g. 0x2 -> 0; `OPT_NVENC_DEFECTIVE`
bits stay disabled), the Row 0/1 shadows restored to their stock snapshot,
then the stock devinit re-enumerating with the override active.
The change is volatile: a bus reset or power cycle restores stock (no
OTP/flash write). With the NVENC write present in single-pass modes, the four
consecutive 0x2163c..0x21648 shadows are written with one `0x58` sequence
(118 B); the normal TPC payload stays the validated 123-byte shape. Payload
chunk seams use `0x5B CALL` + `0x71 DONE` (the real PMU DEVINIT VM was
observed to hang on a `0x5C JUMP` seam); chunks are split only on instruction
boundaries and the patcher fails closed (listing the provably-free 0x71 runs)
if capacity is insufficient - it never silently omits writes.

**GP104 surface release**: when a fuse-disabled GPC is a clean whole-GPC cut
(full 5-bit TPC slot, full 3-bit PES slot, stock/mirrors/status consistent,
no GPC/PES/TPC DEFECTIVE overlap), the payload clears `OPT_GPC_DISABLE` +
`OPT_GPC_DISABLE_CP`, the TPC bits + `OPT_TPC_DISABLE_CP`, and the PES bits +
`OPT_PES_DISABLE_CP` as three contiguous `0x58` pairs: 142 B without NVENC,
151 B with NVENC. CP mirrors may be subsets of the main masks (GP104 P4000
has all `_CP=0`, PR #674) but never supersets; per-GPC STATUS values must
agree with the disable masks. Partial `--pascal-release-mask` diagnostics
keep TPC-only semantics and the legacy 123 B payload.

**GP100/P100 (experimental)**: 6 GPC x 5 TPC x 2 SM/TPC, 64 CUDA cores/SM
(30 TPC / 60 SM / 3840 cores full die), 5-bit TPC and 2-bit PES slots.
Local 15fa evidence shows the CP mirrors can be strict subsets of the main
disable masks (GPU0 `OPT_TPC_DISABLE_CP=0x04000018` vs
`OPT_TPC_DISABLE=0x04008438`). The planner requires subset-only mirrors and
per-GPC `STATUS_OPT_GPC/TPC/PES` agreement with the disable masks, refuses
supersets/inconsistencies/DEFECTIVE overlap, and supports whole-GPC/PES
release when the slot is full (GPU1 GPC2) plus TPC-only release (GPU0).
GP100 always uses the surface payload so zero-sense-reset GPC/PES shadows are
restored and the CP mirror is updated. The read-only `OPT_JTAGKEY_ACC_DIS`
shadow `0x211f8` (R--4R, no shadow write) reads `0xbadf5040
[PRIV_VIOLATION]` at L0 on both evidence cards: the tool accepts exactly that
poison as a documented constraint, omits its shadow write and skips its
readback (any other poison is refused; a readable value is verified
unchanged). GP100 surface payload is therefore 133 B (142 B with NVENC).
GP100 full releases touch more than one TPC, so `--pascal-force-multi-tpc` is
required. This path is **fail-closed but physical zero-sense validation on
P100 is still pending** - do not treat a successful plan as proof of a
working P100 unlock.

**NVENC two-pass (PR #674, automated in replay/full)**: clearing
`OPT_NVENC_DISABLE` alone only populates `PTOP_DEVICE_INFO[24..26]`;
NVENC1 still reads `0xbadf1301` until a second pass. For
`--pascal-delivery replay` with full payload and NVENC release, the tool
automatically builds two images: pass 1 (109 B GP104 / 100 B GP100:
zero-sense + EN_SW + NVENC + shadow restore), then after stage1 readback
(EN_SW/NVENC/shadows; TPC/GPC/PES still stock) performs the upstream
`bifDoFullChipReset_GP10X`-equivalent Host `XVE SW_RESET` (clear valid
`PMC_ENABLE` engine bits via `0x402cd1d0`, set `XP_PL_CYA_1 0x8c300` bit4,
pulse PCI config `0x718` bit0 for 4 ms and release with defined mask
`0x0ffffff7`, clear bit4; verify cold scratch while EN_SW/OPT/shadows
persist), then pass 2 (60 B GP104 surface / 27 B non-surface: final
GPC/TPC/PES/CP/NVENC writes with no zero-sense and no bus reset). Both images
are cold-probed for their own H0/H1 oracle before final pass 1. This split
fits the P4000 100+31 B padding slots (123 B usable after CALL+DONE seams),
where the 151 B single-pass payload fails closed. Registry/vbios/romoverride
lanes remain single-pass and print a NOTE; never write XVE GPU_RESET (PCI
config `0x700` bit0): it hangs the host (PR #630). `STATUS_OPT_NVENC=0` alone
is not a functional NVENC1 proof.

Per-die geometry derives the read-back expectations: GP100/GP102/GP104/GP106
use 5-bit slots (GP104 PES 3-bit; GP100 PES 2-bit), GP107/GP108 use 3-bit
slots. GP100/P100 is 2 SM/TPC and 64 cores/SM; GeForce GP10x is 1 SM/TPC and
128 cores/SM. GP102 `0x21` and GP100 full releases touch >1 TPC, so
`--pascal-force-multi-tpc` is required. A new SKU needs a fresh extraction +
audit, never a constant patch.

Only the three FUSECTRL values above are ever written; `CMD_WRITE=2` burns
OTP permanently and is refused at build time and again on the final image
re-decode before upload. `FUSEWDATA`/`FUSEADDR`/`FUSETIME_*` are never
written.

Two delivery lanes:

- `--pascal-delivery replay` (default, PR run3 path): 4 KiB endpoint config
  snapshot -> PnP disable (`pnputil /disable-device`; the GPU must report
  problem code 22 / CM_PROB_DISABLED before any reset) -> PR #665 companion
  audio handling (disable same bus/device NVIDIA HDMI-audio functions; if one
  is in use, pause `Audiosrv` for the reset window and retry; restored by an
  RAII guard on every exit path) -> optional ECAM rescue if BAR0 dies under
  the disable -> upstream PCIe slot check (Hot-Plug Capable / Surprise slots
  are refused) -> secondary bus reset pulsed on the upstream bridge ->
  endpoint config restored from snapshot -> `PTOP_SCRATCH1` cold assert ->
  PMU DEVINIT probe following nouveau `gm200_devinit_post` (PMU Falcon reset;
  upload the VBIOS PMU DEVINIT app 0x04, BIT 'I' devinit tables and boot
  scripts to the PMU 0x10a000 block, kick `0x10a040=0x5000`, `pmu_exec`,
  wait mailbox bit 0x2000). The PMU reset before every upload follows nouveau
  `gm200_flcn_disable`/`enable` (clear 0x048 mask, 0x014=0xffffffff, wait
  PMC_ENABLE.PMU low then high, scrub wait) and adds the GP102+ PRI reset
  0x10a3c0 hold/release with ten readbacks each; after cutting the app data
  image the tool reads back the app args word and aborts on scrub fill
  `0xdead5ec2` (DEAD5EC*) before uploading tables/scripts or touching the
  mailbox, printing PMU SCTL/CPUCTL/PMC/PLM state. The PMU checks the 48 B trailer before running
  the script: probe = patched script + stock trailer -> expected refusal
  mailbox 0x7000 -> capture computed H0/H1 from PMU DMEM (`BRSS+0x24` /
  `+0x44`) -> rebuild final image with the new trailer -> second SBR ->
  upload final image (expected mailbox 0x40007007; optional PRE_OS app 0x01)
  -> read-back verdict -> `pnputil /enable-device`. Two SBR cycles, no
  reboot. If any post-upload step fails while the GPU is still disabled, the
  recovery path first pulses a third SBR (`sbr[recovery]`, cold assertions),
  then tries `pnputil /enable-device`; if PnP does not report problem=0 it
  runs `pnputil /remove-device "<instance>"` + `pnputil /scan-devices` and
  polls for rebind (20 s). The PMU app normally halts with CPUCTL bit4 = 1
  (0x10) after reporting mailbox completion bit 0x2000, so 0x10 is the
  stopped-after-run state; the recovery SBR clears the volatile GPU/PMU
  state before the next driver init. Host L0 direct writes to `EN_SW_OVERRIDE`/`OPT_*` are dropped by
  PLM; the PMU application runs the patched BIP3 scripts in HS.
  Before the probe the tool runs an untouched stock DEVINIT control
  (`stock-check`, expected mailbox 0x40007007) to separate PMU reset/upload
  failures from payload issues, and on stock-snapshot refusal `GPC*_FS
  unreadable` it runs one automatic disable -> enable PnP cycle and retries
  once before any write. A fuse-disabled/absent GP104/GP100 GPC whose
  aperture reads FLOORSWEPT (`0xbadf20xx`, e.g. GP104 GPC3 `0xbadf2023`,
  issue #703) is accepted as an unverifiable slot; a transient active-GPC
  BADF after a PnP restart (`0xbadf1300` on GP104 GPC0) is not accepted and
  is retried read-only for 10 s after re-enable. `--dry-run` never performs
  the PnP disable/enable cycle (read-only poll/derived expectations only).
  Pascal BAR0 access uses the same ECAM BAR0/CMD
  tracker as the OVR race (200 us poll, relocated-base remap only after
  `PMC_BOOT_0` identity verification, stale reads/writes fail closed); an
  already PnP-disabled all-ones/all-zero BAR0 is auto-rescued through ECAM,
  the preflight disable captures the parent FPB snapshot first, and the
  post-enable read-back (replay late GPC_FS, reset-default, registry/
  romoverride final verify) waits for the tracked BAR0 to become alive.
  Dead-BAR0 failures print the endpoint/upstream `ECAM[...]` dump. `GPC_FS` is only checked while `PMC_ENABLE.PGRAPH`
  (bit 12) is on; DEVINIT leaves PGRAPH off, so the immediate readback defers
  GPC_FS and re-verifies it after the driver re-enable. The recovery tail
  adds one extra disable -> enable cycle so the next stock snapshot starts
  clean, and the final DEVINIT wait is 10 s with CPUCTL/UC_BLOCK/SCTL/EXCI/
  shadow/PMC diagnostics on failure.
  The read-back verdict is the only success criterion: `EN_SW_OVERRIDE=1`,
  `OPT_TPC_DISABLE=0` (or `stock & ~release_mask` for partial diagnostics),
  `OPT_NVENC_DISABLE`/`STATUS_OPT_NVENC` (when the snapshot is readable),
  per-GPC `STATUS_OPT_TPC_GPCg` and `GPCg_FS` (expected values derived from
  stock and the die geometry; a released whole GPC expects the full-width
  TPC count, e.g. 0x40005 on GP104; unreadable stock GPC_FS of a fuse-
  disabled GPC is allowed as `None` on GP104/GP100 when at least one GPC_FS
  is readable), the Row 0/1 shadows (GP100 omits 0x211f8 per the read-only
  policy above), `FUSECTRL` idle, `PTOP_SCRATCH1` DEVINIT_COMPLETED, and on
  GP104/GP100 the surface fields: `OPT_GPC_DISABLE`/`_CP`,
  `OPT_TPC_DISABLE_CP`, `OPT_PES_DISABLE`/`_CP`, `STATUS_OPT_GPC`, and
  per-GPC `STATUS_OPT_PES_GPCg`. The plan line also prints the expected
  active TPC / SM / CUDA-core counts using the die's SM/TPC ratio and
  cores/SM (GP100: 2 and 64; GeForce GP10x: 1 and 128) for GPU-Z/CUDA
  verification. The registry capture step (both replay and registry lanes)
  locates the oracle slots relative to the PMU DMEM `BRSS` marker
  (`H0 = BRSS+0x24`, `H1 = BRSS+0x44`; PR #665 GP102: BRSS 0x48c ->
  0x4b0/0x4d0).
- `--pascal-delivery registry` (nvoc-style, EXPERIMENTAL): writes the patched
  image to the display driver class key `vbios` REG_BINARY (read-back
  verified). Non-GSP Pascal consumes the value only at driver load.
  `--pascal-phase arm` writes the patched+stock-trailer probe image;
  `--pascal-phase auto-apply` disables the GPU + SBR and runs our own PMU
  probe upload of the patched image (expected refusal mailbox 0x7000) to
  capture H0/H1 from PMU DMEM, writes the final image, then reloads the
  driver via PnP disable + SBR + enable and verifies
  EN_SW/OPT/STATUS/GPC_FS/shadows by read-back. The oracle is captured by our
  PMU probe rather than after a driver refusal: on Windows, the failed driver
  start (code 43) resets the PMU to cold scrub fill (DMEM `DEAD5EC2`, IMEM
  `F0A00040`, `IMEMC` bit31 scrubber active) before auto-apply can read it.
  Auto-apply still needs a healthy stock driver at startup for the GPC_FS
  preflight snapshot; if an already-armed override has left the GPU in code
  43, first run `--pascal-reset-default --select <bus>`, then
  `--pascal-phase arm`, then auto-apply. Finish with
  `--pascal-unlock-clear`, which deletes `vbios`
  and all `romOverride` fragments it owns - uppercase two-digit hex
  `romOverride00..FF` plus legacy three-digit `romOverride000..999` - restores
  any backed-up pre-existing vbios/fragment chain, and verifies the result
  (works with the GPU in code 43; needs no BAR0 access; delete failures are
  reported).
- `--pascal-delivery romoverride` (nvoc fragment style, EXPERIMENTAL,
  single-pass): diffs the pinned stock ROM against the patched/final image
  and writes `romOverride00..FF` fragments (10+N B: BE u32 version gate A,
  u8 gate B, LE u32 offset, u8 len, <=246 B data; wildcard gates) instead of
  the whole `vbios` value. It refuses to coexist with a whole `vbios` value,
  reads the existing chain fail-closed (malformed values, trailing bytes or a
  gap with a higher live index are refused), preserves non-overlapping
  existing fragments by offset (same offset replaced; overlap refused), backs
  up the prior chain to a per-GPU temp file, writes and verifies the exact
  chain read-back (rolling back the prior chain on error), and uses the same
  arm -> auto-apply flow. `--pascal-unlock-clear`
  restores the backed-up chain after clearing. Single-pass only: P4000's
  full NVENC release needs the replay two-pass path.
- `--pascal-reset-default` (in-system stock restore): first clears all
  persistent `vbios`/`romOverride*` overrides for the target GPU (restoring
  backed-up prior chains and verifying the restored state), then PnP-disables
  the GPU with the HDMI-audio guard, pulses the upstream bridge SBR, restores
  the 4 KiB endpoint config, asserts the cold state (`EN_SW_OVERRIDE=0`,
  `PTOP_SCRATCH1.DEVINIT_COMPLETED=0`, BAR0 alive), re-enables the device,
  waits for the tracked BAR0 (relocation-safe) and verifies by read-back that
  `EN_SW_OVERRIDE` is 0 and `GPC_FS` matches the
  fuse-loaded stock `OPT_TPC_DISABLE` topology. It is standalone (only
  `--select`), requires exactly one matched card and uses the same card/die
  allowlist identity gate as `--pascal-unlock`; unlike reboot/power-cycle it
  does not leave the OS.
- `--pascal-pmu-dmem-dump A-B` / `--pascal-pmu-imem-dump A-B` (standalone,
  read-only): Falcon host-data-port diagnostics that work while the GPU is in
  the code-43 probe-refusal state (no stock snapshot, no device-state writes).
  Both require exactly one card and print the PMU state
  (`CPUCTL`/`DMACTL`/`SCTL`/`PMC_ENABLE`/`EN_SW_OVERRIDE`/`PTOP_SCRATCH1`;
  IMEM also prints `HWCFG`/`HWCFG2`/`ENGINE_RESET`/PLM). DMEM scans
  `0x0..0x1000` for `BRSS`/`SSRB` across the four shift/aincr port encodings
  and dumps `A-B` in the marker encoding (fallback shift=0 aincr=0). IMEM
  dumps `A-B` in both the non-secure bank and the secure bank (bit 28), once
  with per-dword `IMEMC` pointer writes and once with the canonical
  `READ_AUTOINCR` (bit 25) streaming read, compares them, and prints
  `IMEMC` raw status bits plus nonzero/`DEAD5EC2` counts.

Flags: `--pascal-delivery replay|registry|romoverride`, `--pascal-phase arm|auto-apply`,
`--pascal-rom <dump>`, `--pascal-devinit-entry <hex>`,
`--pascal-trailer-offset <hex>`, `--pascal-ram-group-count N` (offline
decode group count; default comes from the BIT 'M' ramcfg token, else 1),
`--pascal-ram-group N` (compatibility only; the PMU executes the script
natively), `--pascal-force-multi-tpc`, `--pascal-release-tpc LIST` (human-readable
TPC selection: one or more `GPC<g>,TPC<t>` / `GPC<g>.TPC<t>` selectors, e.g.
`--pascal-release-tpc GPC0,TPC1` or `--pascal-release-tpc "GPC0.TPC1,GPC5.TPC0"`;
repeatable, alias `--pascal-release-tpcs`, only stock-disabled/non-defective TPCs;
mutually exclusive with the raw mask), `--pascal-release-mask HEX` (release
only a subset of stock-disabled TPCs; diagnostic), `--pascal-payload-file PATH`
(replace the built-in payload builder with a raw BIP3 write/RMW/delay stream
from e.g. `falcgen bip3-gen --out payload.bin`; no trailing DONE; still checked
by the ROM free-0x71 fit, stock fuse baseline/FUSECTRL gates, release plan and
read-back; single-pass only and mutually exclusive with `--pascal-payload-mode`),
`--pascal-payload-mode
full|noop|fuse|ensw|shadows` (payload subset for isolating the PMU injection
  chain; `full` is 123 B legacy, 118 B with NVENC compact shadows, 142/151 B
  GP104 surface, 133/142 B GP100 surface, or the two-pass 109+60 B / 100+27 B
  split in replay/full with NVENC), `--dry-run` (validates the PMU
upload plan, trailer location and oracle plan, and prints the expected
PMU-block write count - writes only, not comparable one-to-one with PR step
counts - before touching the GPU; the transport helper may still be
deployed).
Standalone: only `--select` plus the `--pascal-*` options above may
accompany it. `OPT_*_DEFECTIVE=0` is not a health proof - full-load per-SM
validation is the holder's responsibility.

The BIP3 engine lives in `tools/falcgen/src/bip3.rs` and is reused here via
`#[path]` (`falcgen bip3-dis` / `bip3-walk` expose the same decoder offline).

## Timed OVR race (`--ovr-race`, Ada AD10x / experimental GA10x, issue #237/#169)

`--ovr-race` is a standalone timed write mode for the Ada TPC RECONF unlock
mechanism. It assumes the loader left `RECONFIG_PLM` (`0x8200d8`) open and the
card booted with stock `OVR=0`. On Ada:

`STATUS_OPT_TPC_GPC = OPT_TPC_GPC_DISABLE | (OPT_TPC_GPC_RECONFIG & ~GPC_OVR) | CTRL_OPT_TPC_GPC`

With no target flags the tool selects every GPC with plain stock RECONF bits:
the mask is `RECONF` reduced by DEF/CP-protected bits and `OPT_DISABLE`/`CTRL`
overlaps, while whole-GPC-disabled rows (`STATUS_OPT_GPC`, bit set = GPC off),
unreadable/tail slots, and unreadable/unmapped DEF/CP slots are excluded. Ada
GPC7..11 use the relocated DEF/CP/RECONF addresses (and GPC10/11 use relocated
OPT_DISABLE at `0x820BA0/A4`), so high-GPC RECONF cuts are included like any
other plain cut.
Repeatable `--gpc N` selects an explicit subset; `--all-rec` is kept as an
explicit compatibility spelling for the default all-plain-RECONF selection;
optional `--ovr-mask HEX` narrows a mask (overlap with DEF/CP or OPT/CTRL is
refused). It prints the 12-slot scan, then performs (for every selected target):

1. **Phase 1 (pre-probe arm):** write `GPC_OVR = RECONF` to every target and
   verify both `OVR` and the toggled `STATUS` bits by read-back. This makes
   OBJGRMGR / OBJGR cache the expanded TPC topology.
2. **Trigger (Windows workflow: disable -> arm -> enable, automatic):** if the
   card is live, the tool first disables it at stock `OVR=0` with
   `pnputil /disable-device "<instance>"` and waits for `CM_PROB_DISABLED`
   (= 22); if the card is already disabled, it proceeds directly. Every
   unlock/diagnostic flow prints the endpoint and upstream ECAM config state by
   default (`ECAM[...] ID/CMD/BAR0/PMCSR/LnkCtl/LnkSta`, including whether MEM
   decode is on and the PM state). BAR0 stays mapped while the card is
   disabled when the platform leaves decode enabled (the AD103 #237 case). On
   headless / unconnected hybrid / OCuLink / eGPU topologies Windows PnP
   disable can tear the device down. Issue #472 identified the common
   config-level shape: Windows clears the endpoint PCI Command MEM/BME bits
   while PMCSR stays D0, the link is up, BAR0 keeps its address and ECAM stays
   readable — every BAR0 read then returns `0xffffffff` although the mapping
   is intact. When BAR0 reads all-ones/all-zero after disable (or at preflight
   for a card that is already PnP-disabled), ssdiag **automatically attempts
   an ECAM rescue**: verify ECAM config ID against the target, wake PMCSR
   D1/D2/D3hot → D0, restore BAR0 from the probed base if missing/moved
   (64-bit pair handled), write PCI Command MEM+BME back (low half-word
   only; status RW1C bits untouched), restore upstream 0x0604 bridge Command
   bits and report window coverage, then re-verify `PMC_BOOT_0` before Phase
   1. The old `bar0_alive` / `PMC_BOOT_0` identity gate remains the final
   judge; if rescue fails the exact reason is printed (ECAM unreadable /
   link-down or power-gated / wrong identity / CMD or BAR write not sticking
   / upstream routing) and the tool still refuses safely without arming OVR.
   The equivalent rescue is attempted for PnP-disabled cards in the default
   per-card flow (`--reapply` / raw pokes) and `--raw-io`; `--raw-watch` prints
   diagnostics only. For a card that cannot be rescued (D3cold / power rail
   off / link down), the display-path workaround (dummy plug / direct mode /
   MUX) still applies. If Windows relocates BAR0 when it re-enables the
   device (observed on USB4 eGPUs, #429), the race's BAR0 tracker watches the
   endpoint ECAM BAR0/CMD registers, maps the new base, verifies `PMC_BOOT_0`
   and switches before continuing the WPR timeline (`ECAM-BAR0: BAR0
   relocated ...`); it never touches a stale window whose BAR0 register has
   moved. A live card is never armed. This is required because touching OVR
   while the driver is live caused an immediate TPC-topology mismatch freeze
   (AD103 #237), and `pnputil /restart-device` has no user-space window to arm
   OVR between driver stop and the new probe. The default trigger is
   `pnputil /enable-device <instance>`; `--trigger-cmd` overrides only the
   trigger command (auto-disable still applies when the card is live). Every
   default pnputil call (trigger, auto-disable, cleanup re-enable) captures
   stdout/stderr to `%TEMP%\ssdiag-ovr-{trigger,disable,reenable}-<pid>-<n>.log`
   and prints the path; the trigger log is also echoed as a bounded tail after
   the timeline. During the race the tool polls the trigger child (every ~2 ms)
   to log its real exit time and exit code as soon as it happens, and polls the
   card's PnP status (every ~50 ms) to log state transitions (`PnP state: ...
   -> ...`). pnputil is not trusted by exit code alone: `Access is denied.`
   plus an unchanged `CM_PROB_DISABLED` state (field report #484, where
   pnputil printed the error but still exited 0) aborts the race immediately
   with the captured output/log path instead of running to a WPR-timeout
   message. If disable fails or the PnP state cannot be verified, the tool
   refuses before Phase 1. On a failed run the original OVRs are restored and,
   when the card was auto-disabled and is still disabled, the tool best-effort
   re-enables it with `pnputil /enable-device`; the final PnP line also prints
   the manual recovery command if it remains disabled. A blind run still prints
   the observed WPR timeline so the next run can tune delays.
   - **Windows Legacy automatic timing:** `--sync-wpr` defaults to
     `WPR_ALLOW_WRITE` (`0x1fa818`). The #237 Legacy watch showed WRITE
     `0x08000000 -> 0x08000800 -> 0x08000880` with `T_gsp -> WPR1 lock =
     111.675 ms`, while READ went `0x08000000 -> 0x08000e00 -> 0x08000e80 ->
     0x08000080` and never hit `0x08000800`. The tool drops at
     `T_gsp + --drop-ms` (default **90 ms** for the WRITE anchor, ~21 ms
     before lock) and restores `GPC_OVR=RECONF` at WPR1 lock (lock bit `0x80`)
     + `--restore-ms` (default **1 ms**).
   - **GSP-RM READ+WRITE pair:** passing `--sync-offset 0x1fa814` (also the
     Linux twin's default) polls both `WPR_ALLOW_READ` (`0x1fa814`) and
     `WPR_ALLOW_WRITE` (`0x1fa818`) and requires **both** registers to match
     the `T_gsp` marker `0x08000800`. That rejects Ada's early booter-load
     transient (`READ=0x08000e00`, `WRITE=0x08000800`, ~105 ms before real
     `T_gsp`; backaround AD103 report) and keeps the **335 ms** default
     (`SCHED_FIFO:80` shortens `T_gsp`->lock to ~344 ms, leaving only ~4 ms at
     340 ms). On a local Windows RTX 2070 legacy restart READ reported
     `0x08000f00` while WRITE reported `0x08000800`, lock `0x08000f80` /
     `0x08000880`; the matcher accepts `0x08000f00` paired with `0x08000800`
     but rejects `0x08000e00`.
   - **WPR1 mirror:** `WPR1_ADDR_LO` (`0x1fa81c`), not `WPR2_ADDR_LO`
     (`0x1fa824`).
   - **Blind mode:** `--drop-ms D --restore-ms R` (both absolute from trigger
     spawn; calibrate against your own `T_gsp`/lock timestamps - the sync-mode
     defaults are not spawn-relative and must not be copied into blind mode) or
     `--hold-ms H`.
3. **Phase 2 (AHESASC window):** read-back verifies `OVR=0` and the restored
   stock `STATUS` bits for every target; signed SEC2 `AHESASC` then sees a
   stock topology instead of returning `SEC2_MBOX0=0x9F`.
4. **Phase 3 (post-lock restore):** read-back verifies `OVR=RECONF` and the
   expanded `STATUS` bits for every target before OBJGR loads FECS/GPCCS.

> **Safety warning - plain disable/enable after a successful OVR unlock (added 2026-12-31, issue #416):**
> `RESULT=RACE-OK` leaves `GPC_OVR=RECONF` and `RECONFIG_PLM` open. A plain
> Device Manager disable/enable, `pnputil /restart-device`, driver
> update/reinstall, or any other driver re-initialization starts the driver
> with `OVR=1` visible to the signed `SEC2 AHESASC` check; it returns
> `SEC2_MBOX0=0x9F` and Windows reports Code 43 (`CM_PROB_FAILED_POST_START`).
> The card is not bricked: with basic display output the PCI function/BAR0 is
> usually still mapped and `RECONFIG_PLM` remains open, so rerun the same
> `--ovr-race --sync-wpr --select <id>` command to recover (verdict: final
> `device PnP after trigger: ... problem=0`). Every driver re-init after an OVR
> unlock must go through `--ovr-race`; never use the plain PnP toggle. If the
> race preflight refuses (BAR0 identity/mapping gone or `RECONFIG_PLM` closed),
> stop and replay the loader transaction instead.

Only plain RECONF cuts are selected: whole-GPC-disabled rows and
unreadable/unmapped DEF/CP slots are excluded; DEF/CP-protected bits and
`OPT_DISABLE`/`CTRL` overlaps are removed from the default mask (an explicit
`--ovr-mask` overlapping them is rejected; OVR only cancels the RECONF term).
Every
phase re-checks `PMC_BOOT_0` (no blind writes when BAR0 is unmapped or
all-ones). Any failure or timeout restores all original OVRs and reports
`RESULT=FAIL`; success leaves `OVR=RECONF` in place for the running driver and
reports `RESULT=RACE-OK`. That verdict covers only the timing/write read-backs
- driver acceptance (Device Manager / `nvidia-smi` / CUDA SM count) must be
checked separately. The Windows polling thread is raised to
`HIGH_PRIORITY_CLASS` + `THREAD_PRIORITY_TIME_CRITICAL`; the pnputil
enable-device still runs in the kernel/PnP worker, whose scheduling is not
controlled by this process. A blind run also prints the observed WPR timeline
so the next run can tune delays or switch to `--sync-wpr`.

### Multi-card Windows batch (`--all-cards`)

`--all-cards` keeps the existing single-card default: without the flag,
multi-GPU systems still require `--select` to match exactly one card. With the
flag, one invocation processes **every matching card sequentially** (all
discovered NVIDIA display functions, or all cards matching `--select`) in
discovery order. Windows PnP is per-device, so each card keeps its own
`pnputil /disable-device` -> Phase 1 arm -> `pnputil /enable-device` ->
WPR-synced race -> final read-back transaction.

Batch safety and output semantics:

- **All-card read-only preflight before any BAR0 write.** Every target must map
  BAR0, identify a supported family, select a valid plan, and (in
  `--all-cards` mode) have `RECONFIG_PLM == 0xffffffff`. Any failure prints
  per-card diagnostics, reports `preflight failed ... zero GPU writes`, and
  exits nonzero without disabling or writing any card. Use `--select` to run
  a subset.
- **Per-card state revalidation.** Before disabling/writing a card, the tool
  remaps its BAR0 and compares the fresh boot0/PLM/registers/plan snapshot
  with preflight; a changed state refuses the card. Each card gets its own
  plan, PnP state, WPR timeline and final read-back; no global "all cards
  same cut" assumption.
- **Stop on first failure.** The failing card restores its original OVRs and
  best-effort re-enables itself if auto-disabled. Remaining cards are printed
  as `SKIPPED` and are not touched. Earlier `RACE-OK` cards remain unlocked;
  no same-session retry is attempted. The batch summary reports
  `ok=... failed=... skipped=...` and ends with `RESULT=ALL-OK` or
  `RESULT=FAIL`.
- **Custom trigger template.** In batch mode `--trigger-cmd` must contain the
  `{instance}` or `{id}` placeholder, which is replaced with that card's PnP
  device instance and executed as `cmd.exe /C <expanded>`; e.g.
  `--trigger-cmd 'pnputil /enable-device "{instance}"'`. A literal command
  with no placeholder is refused so it cannot silently enable the wrong card
  or all cards.
- **Display-card ordering.** Cards run in discovery order; the tool does not
  detect the primary display adapter. For a machine whose desktop is on a
  target NVIDIA card, run headless/remote or narrow the target set with
  `--select` (disabling a live display card can freeze the console). The
  preflight prints the ordered target list before any write.

The default trigger is still per-card `pnputil /enable-device <instance>`;
`--all-cards` does not use Windows concurrent PnP probes. Example:

```text
ssdiag --ovr-race --sync-wpr --all-cards --select 2786
ssdiag --ovr-race --sync-wpr --all-cards --select 10de:2704
```

### Experimental GA10x (RTX 30-series) OPT-plane probe (issue #169)

GA10x consumer dies (`PMC_BOOT_0` die `0xb7x`) have `RECONF=0` in every
archived sample, so the documented Ada formula
`STATUS = OPT | (RECONF & ~OVR) | CTRL` predicts that OVR cannot cancel an
`OPT_TPC_GPC_DISABLE` cut. Because the hardware headers still name
`0x820a40` `RECONF_OVERRIDE_OPT_TPC_GPC`, ssdiag 0.9.12 accepts GA10x on
`--ovr-race` as an **explicit-only probe**:

- `--gpc N --ovr-mask M` are both required; `--all-rec` and implicit/default
  selection remain Ada-only and are refused on GA10x.
- The mask must be a nonzero 6-bit TPC mask, a subset of `OPT_DISABLE`, with
  no overlap against `OPT_TPC_DEFECTIVE`/`DISABLE_CP` or `CTRL_OPT_TPC_GPC`;
  the masked bits must currently show disabled in `STATUS`.
- Before Phase 1 and before any driver trigger, the tool writes the target
  `OVR`, reads back `OVR` and `STATUS`, writes the drop `OVR`, and reads both
  back again. Both OVR writes must latch (PLM/RECONFIG gate open).
- If the masked `STATUS` bits differ between target and drop, the measured
  statuses become the Phase 1/2/3 expectations and the normal timed sandwich
  proceeds (`RESULT=RACE-OK`/`FAIL`).
- If the masked `STATUS` bits are identical in both states, the tool restores
  the original OVR, re-enables the card if it auto-disabled it, prints
  `GA10X-OVR-PROBE NO-STATUS-EFFECT ...` and exits `RESULT=PROBE-OK` without
  starting the driver trigger. This is a successful **measurement** (OVR write
  latched, signed OPT cut unaffected), not an unlock claim.
- Failure to latch either OVR write restores all OVRs and exits `REFUSED`
  (usually `RECONFIG_PLM` closed or `RECONFIG_PLM` reset by FLR).

The Linux twin (`tools/diag-unlock.py --ovr-race`) implements the same plan,
timing modes, read-backs and output; it keeps the GSP-RM READ+WRITE pair and
`T_gsp+335ms` default. Stop the display manager and unbind the card from
`pci-stub` (or any other driver) before invoking it so the probe can bind
`nvidia` while BAR0 stays mapped; it requires `--trigger-cmd` (e.g.
`modprobe -C /dev/null nvidia`) and raises itself to `SCHED_FIFO:80`
(falling back to `nice -20`) with sleep/spin waits to respect the default RT
bandwidth cap.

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
  none is part of a default run. `--raw-io` (standalone with
  `--target-offset/--value` and/or `--read-offset`) is the timing-sensitive
  fast path: it skips the inventory, platform gates, full register dump and
  pipeline poll, maps BAR0 once and executes only the requested raw
  writes/reads with buffered output. Every write still keeps its own
  read-back, and PMC_BOOT_0 is verified once before any write (no blind
  writes when BAR0 is unmapped/all-ones; a disable/enable may move BAR0, so
  re-discover and read back instead of assuming the old mapping). `--raw-watch <ms>` is the read-only companion: map BAR0 once and poll the
  requested `--read-offset` words, printing every value change with an
  elapsed-ms timestamp (used to observe restart-device / driver-init
  timelines without the full dump). `--ovr-race` is the timed Ada OVR
  sandwich mode (see the section above): it requires loader-opened
  `RECONFIG_PLM`, writes/read-back-verifies `GPC_OVR` in three phases around a
  driver probe, and leaves `GPC_OVR=RECONF` on `RESULT=RACE-OK` (failure
  restores the original OVR). `--cmp40hx-gen3` is a separate user-mode
  path (Administrator, 10de:1f0b only): it writes one adapter registry DWORD
  (`RMPcieLinkSpeed=0x5`) with read-back and asks nvlddmkm RM for PCIe Gen3;
  it performs no BAR0/fuse writes and has no effect without the pre-driver EFI
  cmp_gen3 stage having run this boot.
- BYOVD caveat applies (cmp50hx precedent): some anti-cheats frown on kernel
  driver use — this one lives for the duration of the probe only, but a
  simultaneous anti-cheat session may still complain. The default run never
  stops third-party services; `--pause-ace` is the explicit opt-in and still
  requires exiting the game/ACE client first when the client self-protects or
  auto-restarts its services.
- The transport protocol is copied byte-for-byte from nvoc
  `core/src/kmd/pmxdrv.rs` (reverse-engineered + live-verified there); the
  transport definitions must match the driver protocol.

## Example output

<img width="750" height="780" alt="ssdiag register dump and unlock verdict" src="https://github.com/user-attachments/assets/d475654e-bc0a-4def-b48a-05ff6095b118" />
