# Linux OVR hot reload: mechanism and #555 field evidence

[中文](linux-ovr-hot-reload.md) · [FAQ Linux OVR procedure](faq.en.md#ovr-linux)

This is a mechanism and field-evidence companion to the [FAQ: How do I do the OVR TPC unlock
on Linux?](faq.en.md#ovr-linux), not a second set of operator commands. The current one-command
transaction is `tools/diag-unlock.py --ovr-race` (since #556): it chains service quiescing,
module unload, secondary bus reset, PCI CMD fix, the OVR race, module reload and verification.
Use the FAQ for the procedure, preconditions and limits.

## Loader-side prerequisites (how to write `tx.ini`)

The in-OS race can succeed only if the UEFI loader opened the required gates in this boot and left them at unlock values. The current mainline (rc6+) default Ada 6-write payload `v67-ad102-four-plm.bin` (SHA-256 `703f922c…`, `fnv1a32=0xbb7366d9`) opens `FEAT_PLM`, `XVE_PLM`, `RECONFIG_PLM(0x8200d8)`, `FEAT_PLM_0(0x823800)`, `XVE_D4_PLM(0x88fec)`, and `XVE_D0_PLM(0x88fe8)`; the loader writes `SS0=0x88888888`, `SS1=0x8`, and hands off with the gates open. Configuration boundaries:

- **Do not enable `relock`**: it closes `FEAT_PLM` post-FLR, which makes the Linux `--ovr-race` preflight refuse immediately.
- **Leave `tpc_unlock` / `tpc_lock` / `gpc_unlock` / `ring_enum` unset**: these are the Turing loader TPC-EDIT path, not OVR configuration; on Ada `tpc_unlock`/`gpc_unlock` are isolated and skipped with `UnlockUnsupported`, and the `OPT/CTRL` bits written by `tpc_lock` are rejected by the OVR plan.
- **Omit `rebar` or set `rebar = 0/0`**: the complete Linux transaction performs SBR, and SBR clears the XVE ReBAR pair in the reset domain, so a loader-written ReBAR pair does not survive; `quadro` defaults ON and is independent of OVR (use `quadro = false` if not needed); `acpi_patch` is not an OVR prerequisite.
- **Linux preflight gates**: `RECONFIG_PLM==0xffffffff`, `FEAT_PLM==0xffffffff`, `SS0==0x88888888`, `SS1==0x8`, and all 12 `GPC_OVR` slots free of stale values; the direct Windows single-card `ssdiag --ovr-race` gates are mainly family and `RECONFIG_PLM`/OVR state and do not also require FEAT/SS.

Full key descriptions, minimal templates, and field profiles are in the [tx-ini OVR guide](tx-ini.en.md#ovr-race); procedure and limits are in [FAQ Linux OVR](faq.en.md#ovr-linux).

## Why CUDA still reports only 20 SM after the loader

The UEFI loader opens `FEAT_PLM=0xffffffff`, `SS0=0x88888888`, `SS1=0x8` and
`RECONFIG_PLM(0x8200d8)=0xffffffff` during firmware boot. Those gates live in the always-on
(AON) domain and survive FLR/SBR (diag still reports `VERDICT: UNLOCKED`). But the TPC RECONF
`GPC_OVR` override must happen **inside the nvidia driver's (GSP) topology-enumeration window**
(the three-phase OVR sandwich implemented by `--ovr-race`). On a normal Linux boot the driver
has already enumerated the stock topology (10/12 TPC = 20 SM); writing OVR afterwards does not
make CUDA/NVML recount the SMs. Within the same boot you therefore need to: stop GPU clients
and services that reload nvidia -> unload the modules -> **secondary bus reset** -> run the OVR
race in the driver-rebind window -> reload in the #237 order and verify.

## #555 field comparison

Environment: AD107 RTX 4050 Laptop (`10de:28a1`, BDF `0000:01:00.0`), Ubuntu 26.04.1 /
kernel 7.0.0-56-generic, nvidia 620.85.02 (open kernel module with GSP), loader v2.3.0-rc7.
Static topology: 10/12 TPC, with `GPC0.TPC0` a plain `[REC]` cut (recoverable through OVR) and
`GPC1.TPC0` a protected `[DEF]` cut (not recoverable), so the ceiling is **11/12 TPC = 22 SM /
2816 CUDA cores**. The same boot differed only in the reset step after the unload:

| Step | Register layer | CUDA `multiProcessorCount` | Result |
|---|---|---|---|
| No reset (plain `modprobe -r` + reload) | 11 TPC | 20 | `TOPO WARN: GR unit GPC0 TPC_COUNT=3 != STATUS_OPT_TPC_GPC active=4` (symmetric warning on GPC1) |
| FLR only (`reset_method=flr`) | 11 TPC residual | — | race failed: `T_gsp marker 0x08000800 not detected before --sync-timeout-ms 20000` (WPR stayed at `0x08000800`) - FLR did not trigger a full GSP reset |
| **secondary bus reset** | 11 TPC | **22 (2816 cores)** | race OK, `Xid=0` in the same boot |

The SBR is not the goal by itself: it triggers a full GSP reset, and only after GSP walks
through initialization again does the driver's GR devinit accept the OVR-expanded topology.
That also explains the GR-unit versus STATUS count mismatch seen with a plain module reload.

## Field pitfalls now handled by the automatic transaction

- `nvidia-cdi-refresh.service` is often stuck in a `Restart=on-failure` loop after
  `nvidia-ctk cdi generate` fails; every restart runs `--load-kernel-modules` and pulls nvidia
  back in, so the race preflight reports `NVIDIA kernel module(s) already loaded ... bound to
  driver 'nvidia'`. Stop `nvidia-cdi-refresh.path` too; set `power/control` back to `on` and
  pass `NVreg_DynamicPowerManagement=0x00` to disable driver RTD3.
- Driver unload can clear the PCI command register from `0x0007` to `0x0003` (#472), making
  BAR0 read all ones and fail with `BAR0 reads all ones`; the automatic transaction fixes and
  reads back MEM+BME before the post-reset checks.
- A stale `GPC_OVR` from a previous race makes the next plan refuse with `already overrides
  RECONF bits`; inspect all 12 slots (`0x820a40 + 4*g`, `g=0..11`), not only GPC0.
- Restore the exact prior `reset_method` (for example `flr bus`) instead of always writing
  `default`; an SBR also resets unrelated devices behind the upstream bridge, so the automatic
  transaction refuses those and can fall back to the parent bridge's `reset_subordinate` with
  the same topology gate.
- Reload in the #237 order: `nvidia` -> `nvidia_modeset` -> `nvidia_uvm` -> `nvidia_drm
  modeset=1 fbdev=1`; restore `nvidia_peermem` too when it was in the original module set.
- On hosts that blacklist nvidia or set `alias nvidia off`, the trigger must use
  `modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00`; the automatic transaction's
  own reload retries `-C /dev/null` automatically.

## Related

- [#555 report and full logs](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/555)
- Linux OVR procedure and limits: [FAQ](faq.en.md#ovr-linux)
- Loader-side prerequisites and `tx.ini` configuration: [tx-ini OVR guide](tx-ini.en.md#ovr-race)
- Earlier Linux OVR mechanism and precedent: [issue391-ad106-2805-linux-ovr](evidence/issue391-ad106-2805-linux-ovr/README.md) (#391)
- AD104 Linux precedent: [issue237-2786-ad104-linux-ovr-1228](evidence/issue237-2786-ad104-linux-ovr-1228/README.md)
- `_bound_driver_name()` fix: [PR #392](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/392)
- SBR and AON persistence: [RELEASE-NOTES-2.3.0-rc6](../release/RELEASE-NOTES-2.3.0-rc6.md)
