### Summary / 摘要

On an Intel HM570 / `8086:9a01` root-port platform with a modded **RTX 2080 Ti 22G (`10de:1e07`)**, enabling ReBAR (`rebar = 14/9`, `rebar_realloc = best-effort`, `rebar_then_tx = true`) on **v2.3.0-rc6** halts before the unlock transaction because the built-in Secondary Bus Reset (SBR) reads `vendor 0xffff` after the fixed 2s wait.

Removing ReBAR (`tpc_unlock = all-off` + default Quadro ON) succeeds cleanly on the same boot/ESP/driver: **34→36 TPC / 68→72 SM (4608 CUDA / 576 Tensor)**, SS0/SS1 unlocked, Quadro override live, and `nvcuda.dll` + `ssdiag 0.9.13` both confirm.

在同一台 Intel HM570（根端口 `8086:9a01`）+ 魔改 **RTX 2080 Ti 22G (`10de:1e07`)** 平台上，使用 **v2.3.0-rc6** 开启 ReBAR 会在事务前卡在内置 SBR：释放 SBR 等 2 秒后读 `01:00.0` vendor 返回 `0xffff` 并中止链载。去掉 ReBAR 后其余全部功能一次通过（**34→36 TPC / 68→72 SM** + SS + Quadro 全绿，`nvcuda.dll` 与 `ssdiag 0.9.13` 交叉确认）。

---

### Environment / 环境

- **Motherboard / BIOS**: INTEL HM570, AMI `THM570111` (2023-06-09)
- **CPU**: Intel 11th-gen ES (`Genuine Intel(R) CPU 0000 @ 2.60GHz`), root port `0000:00:01.0` (`8086:9a01`)
- **RAM**: ~24 GiB
- **OS**: Windows 10 IoT Enterprise LTSC (10.0.19044 / build 19044), Secure Boot OFF, HVCI OFF
- **GPU**: RTX 2080 Ti 22G (TU102, `10de:1e07`, `SUBSYS 86681043`, `PMC_BOOT_0=0x162000a1`, VBIOS `90.02.0b.00.90`, `0000:01:00.0`)
- **Driver**: NVIDIA `582.99` (`32.0.15.8299`), GSP mode `EnableGpuFirmware=1` (GSP `580.196.03`)
- **Loader**: `v2.3.0-rc6` (built 2026-12-29 19:08:06 +08:00), 12-write all-gates payload (`v67-tu10x-four-plm.bin`, SHA-256 `91065d95…`), `badge` GSP extracted from host 582.99
- **Diagnostics**: `ssdiag 0.9.13`

---

### Failure 1: ReBAR built-in SBR → `vendor 0xffff`

`tx.ini` (failing attempt):
```ini
i_know_what_i_am_doing = 5
tpc_unlock = all-off
rebar = 14/9
rebar_realloc = best-effort
rebar_then_tx = true
```

Note that dynamic `_CRS` evaluation found a **256 GiB** high MMIO pool and reported 16 GiB as `fits=true`, so the platform window itself is not the blocker:

```text
[   6560ms] INFO : loader::platform: PLATFORM-ACPI: Medium-confidence evaluated _CRS pool Window { start: 274877906944, end: 549755813887 } joins the host aperture candidates
[   6606ms] INFO : loader::platform: PLATFORM-ACPI: _CRS confidence=Medium (method evaluated (root \_SB_.PC00, 16 mem / 1 qword, template_clean=true, osys_override=Some(2015) used=false, steps=662); validated non-prefetchable 64-bit high pool (shape/RAM/OSYS ok; Medium-confidence auto ceiling candidate)) pool Some(Window { start: 274877906944, end: 549755813887 }) - hint only; config-space/root-bridge descriptors are authoritative
[   6636ms] INFO : loader::platform: PLATFORM-FIT: requested select 14 advertise 9 -> static select 14 advertise 9 aperture 16384 MiB fits=false limit=WindowTooSmall adv_clamped=false select_clamped=false (base 0x4000000000 factor 0x4000000000)
[   6655ms] INFO : loader::platform: PLATFORM-FIT-OS: host aperture (EFI-visible ranges; the OS arbiter may re-place - fits=false is NOT a final verdict) -> select 14 advertise 9 aperture 16384 MiB fits=true enforceable=true limit=None place_base=Some(309237645312)
```

SBR sequence and failure:

```text
[   7040ms] INFO : loader::tx_detach: DETACH: config baseline (vendor=0x10de dev=0x1e07 cmd=0x0007 - MEM=true BME=true)
[   7043ms] INFO : loader: REBAR: claimed (GOP off, screen dark by design from here to the Windows driver)
[   7043ms] INFO : loader::revive: GPU-SBR: built-in rebar precondition - Secondary Bus Reset on this card's parent port (disciplined window: drivers detached, console muted, nothing unlocked)
[   7049ms] INFO : loader::revive: GPU-SBR: bookkeeping cross-check - config 4 logical BAR(s), bookkeeping 4 entry(ies)
[   7054ms] INFO : loader::revive: GPU-SBR: bookkeeping BAR0: base=0x50000000 gran=32 vs config base=0x50000000 gran=32 MATCH
[   7059ms] INFO : loader::revive: GPU-SBR: bookkeeping BAR1: base=0x4000000000 gran=64 vs config base=0x4000000000 gran=64 MATCH
[   7062ms] INFO : loader::revive: GPU-SBR: bookkeeping BAR2: base=0x4010000000 gran=64 vs config base=0x4010000000 gran=64 MATCH
[   7068ms] INFO : loader::revive: GPU-SBR: bookkeeping BAR3: base=0x4000 gran=32 vs config base=0x4000 gran=0 MISMATCH
[   7073ms] INFO : loader::revive: GPU-SBR: parent port 0000:00:01.0 (sec=0x01 sub=0x01)
[   7078ms] INFO : loader::revive: GPU-SBR: pre-SBR port state - pmcsr=Some(0) lnkctl=Some(64) lnksta=Some(45313) (D0 ldis=false LA=false spd=x1 w=x16)
[   7081ms] INFO : loader::revive: SLOT-REVIVE: SBR assert bcr 0x0010 -> 0x0050
[   7186ms] INFO : loader::revive: SLOT-REVIVE: SBR de-assert bcr -> 0x0010; waiting 2 s for the link to retrain
[   9192ms] INFO : loader::revive: GPU-SBR: post-reset vendor read 0xffff (want 10de) - the device did not come back; aborting the chain (a reset device without verified life must not be transacted)
[   9196ms] INFO : loader: REBAR: SBR left the device unverifiable - halting without chain-load (power off completely, remove the stick, boot normally)
```

Notable details:
1. Pre-SBR port snapshot already prints `LA=false spd=x1 w=x16` (`lnksta=45313 = 0xb101`).
2. `BAR3` bookkeeping reports `gran=32 vs config gran=0 MISMATCH`.
3. After `bcr 0x0050 -> 0x0010`, the loader waits a fixed 2s and makes a single vendor read without logging post-SBR parent port registers (`sec/sub`, `PMCSR`, `LnkSta`, `bcr`).
4. No GPU unlock or TPC writes occurred on that boot; normal boot restored everything cleanly.

---

### Control Run (ReBAR removed): Everything else works (72 SM + SS + Quadro)

`tx.ini`:
```ini
i_know_what_i_am_doing = 5
tpc_unlock = all-off
```

- `loader.log`:
  - `TPC-EDIT: RESULT OK - active TPC 34 -> 36, SM 68 -> 72; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff`
  - `SELECTOR RESULT: QUADRO 0x409654=0x03900888 (was 0x00000080) READOUT_0 0x409660=0x000002f3->0x000003c0`
  - `SELECTOR RESULT: transaction complete` / `tu10x:unlock=true`
- `ssdiag 0.9.13` (in Windows):
  - `VERDICT [turing]: UNLOCKED (override values live)`
  - `CANARY: intact + SS live` (`0x0164c0de/0x0165cafe`)
  - `SS0=0x88888888 SS1=0x00000008 READOUT=0x00000000 [full speed]`
  - `PLM gates (7/8 OPEN, 1 UNREADABLE, 0 CLOSED)`
  - `total: 36/36 TPC active = 72/72 SM` (`cuts: 0 fuse/OFF, 0 RECONF, 0 protected defect DEF`; both `GPC0.TPC0` and `GPC1.TPC0` had `DEFECTIVE=0 / DISABLE_CP=0`)
  - `QUADRO 0x00409654=0x03900888 READOUT_0 0x00409660=0x000003c0 (QUADRO)`
  - `ReBAR: BAR1 base=0x4000000000 aperture=256 MiB live_idx=8 (0xbc0=0x00000801 cap_idx=8/8)`
- `nvcuda.dll` (`cuDeviceGetAttribute`):
  - `GPU0: NVIDIA GeForce RTX 2080 Ti | SM=72 | CUDA_CORES=4608 | CC=7.5 | MEM=22210.25 MiB`
- Brief FurMark run passed without visible issues (full FP16/Tensor workload soak not yet done).

---

### Feature Request / Diagnostics Suggestion

Could the SBR path in `rebar` arms:
1. Log the post-SBR parent-port snapshot (`sec/sub`, `PMCSR`, `LnkCtl`, `LnkSta`, `bcr`) when `vendor == 0xffff`, to distinguish slow retrain vs. bus-number clearing vs. link drop?
2. Poll for vendor recovery over a longer configurable window (e.g., 5–10s) instead of aborting after a single 2s wait?

Happy to run a diagnostic build or provide more dumps if helpful.
