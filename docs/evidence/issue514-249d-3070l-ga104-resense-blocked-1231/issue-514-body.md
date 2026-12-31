# Issue #514: [Report] RTX 3070 Laptop (10de:249d, GA104) — GA104 TPC-EDIT die mapping + 6-write / 59-write / forced-sense all blocked at 0x821058 (ResenseBlocked / ResenseNoEffect)

- Author: @YMSWSWDZ
- Created: 2026-12-31T14:00:06Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/514
- State: OPEN
- Labels: `documentation`, `report`, `ampere`, `mobile`
- Archived: 2027-01-01

## Original body

### 工具版本 / Tool version

Base: v2.3.0-rc-ampere-diag (commit fb9cf5c1f81f631dc5264ea589570549163b2a45), BOOTX64.EFI.2.3.0-rc-ampere-diag SHA-256 0635107235f375eabd9343f6bdaf4472357aa06ac194e8a51996bd577de4e0e3  Local diagnostic builds (source modified only for the GA104 TPC-EDIT experiment): - loader/src/cmp_fuse_core.rs: GA10X_TPC_LAYOUTS [TpcDieLayout; 1] -> [TpcDieLayout; 2], added TpcDieLayout { name: "GA104", die_id: 0xB74, gpcs: 6, tpcs_per_gpc: 4, bank: TpcBankKind::Ga10x } - loader/src/cmp_fuse_host.rs: die_name == "GA102" log/diagnostic checks extended with || "GA104" - v1 (15:42 build): SHA-256 33b0dc47f958f28f0e11f0df3f8f188c6521e0f7f32a8b5e0c3770f3db6d44e2 - v2 (16:20 build, sense-probe): added host L0 probes writing 0 to 0x821058 / 0x820084 (restored if read-back != 0) and removed the early return Err(ResenseBlocked) so the host still attempts Row-0/1 sense; the DSOV != 0 -> ResenseNoEffect fail-closed gate with zero target writes is unchanged. SHA-256 506cffcdaf82fbdba0d308f8740f08a511698fee0098e2524a8795f2c8edb742  Payloads: - six-write v67-ga102-four-plm.bin SHA-256 d2a536b090bb07e1be2e2825dd12e45ddc8df88e8e557d7d3e0384d6c249fab8 (FNV-1a32 0x03f94c46) - 59-write fallback v67-ga102-pivot-doors59.bin copied as v67-ga102-four-plm.bin, SHA-256 ede94c3573d9e951708a11208355052fe1ed94626c5717fb6d51e725af5378bc (FNV-1a32 0x16c1113d)  tx.ini: tpc_unlock = GPC0.TPC0,GPC1.TPC0,GPC2.TPC0

### GPU 与平台 / GPU and platform

GPU: NVIDIA GeForce RTX 3070 Laptop GPU, PCI 10de:249d, SUBSYS 11891D05, BDF 01:00.0
VBIOS: 94.04.83.00.5d
PMC_BOOT_0: 0xb74000a1 (die_id 0xB74 = GA104, 6 GPC x 4 TPC x 2 SM = 24 TPC / 48 SM full die)
CPU / board: 12th Gen Intel Core i7-12700H / MECHREVO Kuangshi X Series GM7AG7N (BIOS N.1.13MRO16, 2022-06-24)
OS / driver: Windows 11 26H2 build 26300.10251 / 596.21 (32.0.15.9621), EnableGpuFirmware unset (LEGACY)
Display: laptop hybrid; nvidia-smi display_active=Enabled
Boot: UEFI from FAT32 SD card in USB card reader (VID_067B&PID_2731), Secure Boot disabled, CSM off
ReBAR: BAR1 8192 MiB (size_idx 13), 3 resizable BARs

Stock topology (ssdiag 0.9.13 baseline):
  20/24 TPC active = 40/48 SM
  GPC0 [OFF][ON][ON][ON], GPC1 [OFF][ON][ON][ON], GPC2 [OFF][ON][ON][ON], GPC3 [ON][DEF][ON][ON], GPC4 4/4, GPC5 4/4
  OPT=[0x1,0x1,0x1,0x2,0x0,0x0], DEFECTIVE=[0,0,0,2,0,0], DISABLE_CP=[0,0,0,2,0,0], CTRL=[0,0,0,0,0,0]
  STATUS_OPT_TPC_GPC=[0x31,0x31,0x31,0x32,0x30,0x30]
  SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x1, DISABLE_SW_OVERRIDE_STATUS(0x820084)=0x1, EN_SW_OVERRIDE(0x820040)=0x1

### 操作过程 / Procedure

1. Prepared stick with official make-usbroot.ps1 -Family 30 (rc6 zip) and replaced EFI/BOOT/BOOTX64.EFI with the diag build above; root payload = diag six-write; tx.ini as above.
2. Booted UEFI one-shot entry "UEFI: SD Card Reader" -> pressed Space at the 30 s confirm prompt.
3. Run A (15:27 local): stock diag loader + six-write payload.
4. Run B (15:56 local): custom v1 loader (GA104 die table) + six-write payload.
5. Run C (16:05 local, after full cold power-off): custom v1 loader + 59-write fallback payload.
6. Run D (16:37 local, after full cold power-off): custom v2 sense-probe loader + 59-write fallback payload.
7. After Run D, booted Windows and ran ssdiag 0.9.13 read-only (output below). No extra hardware experiments were performed.

### EFI 执行结果 / EFI execution result

Run A - stock diag loader, six-write payload:
```
TPC-EDIT: ARMED for 10de:249d: unlock=[0x1,0x1,0x1,0x0,0x0,0x0,0x0] ...
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
TPC-EDIT: DIE unknown (die_id=0x000) 0 GPC x 0 TPC = 0 TPC / 0 SM full-die
TPC-EDIT: CHECK FAILED preflight: recognised TPC die (PMC_BOOT_0), BAR ready, required PLM gates open, FUSE_CTRL IDLE+CMD=0, FUSE_WDATA=0 (Preflight)
TX: transaction failed: ETpcEdit - NOT retrying this session
```
Same run read SAMPLE PMC_BOOT_0 chip-id = 0xb74000a1 [ok]. Root cause: GA10X_TPC_LAYOUTS in the diag build only registers GA102 (die_id 0xB72), so GA104 (0xB74) is rejected as UnsupportedDie at preflight. No TPC writes.

Run B - custom v1 loader (GA104 added), six-write payload:
```
TPC-EDIT: DIE GA104 (die_id=0xb74) 6 GPC x 4 TPC = 24 TPC / 48 SM full-die
TPC-EDIT: PLAN auto=none requested_unlock=[0x1,0x1,0x1,0x0,0x0,0x0,0x0] resolved_unlock=[0x1,0x1,0x1,0x0,0x0,0x0,0x0] changed=false
TPC-EDIT: STATUS before=[0x31,0x31,0x31,0x32,0x30,0x30,0x0] after=[0x31,0x31,0x31,0x32,0x30,0x30,0x0] active_tpcs=20->20 active_sms=40->40
TPC-EDIT: REGS OPT before=[0x1,0x1,0x1,0x2,0x0,0x0,0x0] after=[0x1,0x1,0x1,0x2,0x0,0x0,0x0] CTRL before=[0x0,...] after=[0x0,...]
TPC-EDIT: GA10X-RESENSE SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x00000001 (payload heavy-secure clear probe: 0=gate cleared, 1=still locked) FUSE_CTRL=0xe0040000 DEBUGCTRL=0x00000000 DSOV=0x00000001
TPC-EDIT: CHECK FAILED GA102 experimental: SECURE_FUSE_RESENSE_DISABLE (0x821058) did not read 0 after the payload probe (heavy-secure clear rejected); host Row-0/1 sense and target writes were not attempted (ResenseBlocked)
TX: transaction failed: ETpcEdit - NOT retrying this session
```
Required GA10x gates open after payload: OPTB_D0/D8/E0, FUSECTRL, FUSEOPT, FEAT_OVR = 0xffffffff. OPTB_DC/E4/F4 still 0xffffff8f in this run (not opened by the six-write payload).

Run C - custom v1 loader + 59-write fallback payload (loader logged "TX: payload fnv1a32=0x16c1113d != pinned image 0x0fe485ba (ga102) - PROVENANCE MISMATCH ... continuing for debug", expected for the fallback payload):
```
ADA_GATE OPTB_D0_PLM 0x8200d0=0xffffffff open_bit=true
ADA_GATE OPTB_D4_PLM 0x8200d4=0xffffffff open_bit=true
ADA_GATE OPTB_D8_PLM 0x8200d8=0xffffffff open_bit=true
ADA_GATE OPTB_DC_PLM 0x8200dc=0xffffffff open_bit=true
ADA_GATE OPTB_E0_PLM 0x8200e0=0xffffffff open_bit=true
ADA_GATE OPTB_E4_PLM 0x8200e4=0xffffffff open_bit=true
ADA_GATE OPTB_E8_PLM 0x8200e8=0xffffffff open_bit=true
ADA_GATE OPTB_EC_PLM 0x8200ec=0xffffffff open_bit=true
ADA_GATE OPTB_F0_PLM 0x8200f0=0xffffffff open_bit=true
ADA_GATE OPTB_F4_PLM 0x8200f4=0xffffffff open_bit=true
ADA_GATE FUSECTRL_PLM 0x8200f8=0xffffffff open_bit=true
ADA_GATE FUSEOPT_PLM 0x8200fc=0xffffffff open_bit=true
ADA_GATE FEAT_OVR_PLM 0x823804=0xffffffff open_bit=true
TPC-EDIT: GA10X-RESENSE SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x00000001 ... DSOV=0x00000001
TPC-EDIT: CHECK FAILED ... (ResenseBlocked)
```
Result identical to Run B: 0x821058 still 1, 0x820084 (DSOV) still 1, STATUS/OPT/DEF unchanged, zero target writes.

Run D - custom v2 sense-probe loader + 59-write payload (bypass early ResenseBlocked, force host sense):
```
TPC-EDIT: L0-PROBE RESENSE_LATCH addr=0x00821058 pre=0x00000001 write0_rb=0x00000001 restored=0x00000001
TPC-EDIT: L0-PROBE DSOV          addr=0x00820084 pre=0x00000001 write0_rb=0x00000001 restored=0x00000001
TPC-EDIT: DIE GA104 (die_id=0xb74) 6 GPC x 4 TPC = 24 TPC / 48 SM full-die
TPC-EDIT: PLAN ... resolved_unlock=[0x1,0x1,0x1,0x0,0x0,0x0,0x0] changed=true
TPC-EDIT: SENSE DEBUGCTRL before=0x00000000 armed_rb=0x00000000 used=0x00000020 after_rb=0x00000000 FUSE_CTRL after_cmd=0xe0040000 at_idle=0xe0040000 nonidle=false polls=6 shadows_changed=0 resense_cleared=false resense_restore_ok=None
TPC-EDIT: GA10X-RESENSE SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x00000001 ... FUSE_CTRL=0xe0040000 DEBUGCTRL=0x00000000 DSOV=0x00000001
TPC-EDIT: SHADOWS restored=0 failed=0 non_overridable_dropped=0 non_overridable_after=[0x0,0x0] EN_SW 0x1 -> 0x1 DSOV=0x1 (forced=false) SECURITY priv_sec=0x1 gsp_dbg=0x1 sec2_scp=0x00000000 gsp_scp=0x00000000 wdata=0x0 en_sw_error_safe=Some(true) target_error_restore=None
TPC-EDIT: CHECK FAILED GA102 experimental: Row-0/1 sense did not clear DISABLE_SW_OVERRIDE_STATUS (0x820084); no target writes were attempted (ResenseNoEffect)
TPC-EDIT: RESENSE-REGS SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x00000001 XV2CLK_RETIME_DISABLE(0x821064)=0x00000000
TX: transaction failed: ETpcEdit - NOT retrying this session
```

Key observations:
- Host L0 write 0 to both 0x821058 and 0x820084 is dropped (read-back 1, restored 1).
- The DEBUGCTRL |= 0x20 write itself does not latch (armed_rb=0x00000000), FUSE_CTRL=3 returns to IDLE with nonidle=false, shadows_changed=0, resense_cleared=false, DSOV=1 -> ResenseNoEffect, zero target writes.
- All four runs ended with stock signature restore, FLR, and normal chain-load into Windows Boot Manager; no STOP, no black screen, no hang.

### 系统内验证 / In-OS verification

Windows booted normally after all four runs (driver 596.21, display OK; 15:27, 15:56, 16:05, 16:37 local boots). An elevated read-only ssdiag 0.9.13 dump was captured after Run A (15:27); Runs B-D were not followed by another ssdiag run, their EFI logs show the same end state (STATUS unchanged, SS0=0x88888888 / SS1=0x8 set).

ssdiag 0.9.13 after Run A (read-only):
```
VERDICT [ampere]: UNLOCKED (override values live)
  0x823xxx amp/ada/gb  SS0 0x0082381c = 0x88888888
  0x823xxx amp/ada/gb  SS1 0x00823820 = 0x00000008
  0x823xxx amp/ada/gb  READOUT_1 0x00823818 = 0x00000000 [full speed]
  TPC die: GA104 (PMC_BOOT_0=0xb74000a1 die=0xb74; 6 GPC x 4 TPC x 2 SM = 24 TPC / 48 SM full die)
  total: 20/24 TPC active = 40/48 SM; 3 fuse/OFF, 0 RECONF, 1 DEF (protected)
  [PASS] TPC scan: active=20/24 TPC = 40/48 SM (GA104; 6 GPC x 4 TPC x 2 SM)
CANARY_A/B (loader-written) = 0x00000000/0x00000000 -> cleared
```
- In-OS state: only SS/Tensor override live (SS0=0x88888888, SS1=0x8, READOUT_1=0); TPC count unchanged at 20/24 = 40/48 SM (GPC0/1/2.TPC0 still [OFF], GPC3.TPC1 still [DEF]). No TPC unlock occurred; this is not a successful unlock report.
- Baseline before any attempt (same card, cold, 2026-12-30): VERDICT [ampere]: NOT_UNLOCKED, same TPC matrix.

### 原始证据 / Raw evidence

Exact verbatim key lines from the full loader logs are quoted in "EFI 执行结果 / EFI execution result" and "系统内验证 / In-OS verification" above.

Full logs/outputs (local test machine):
- loader-20261231-1527.log (Run A, 63,452 B)
- loader-20261231-1556-ga104-resenseblocked.log (Run B, 66,070 B)
- loader-20261231-1605 Run C log (66,080 B)
- loader-20261231-1637-v2-senseprobe.log (Run D, 66,581 B)
- ssdiag-baseline-20261230.txt (56,998 B, stock baseline before any attempt, 2026-12-30)
- ssdiag-after.txt (read-only dump captured after Run A, 2026-12-31 15:31)

Reason full logs are not attached: the GitHub web form in this session had no working file-upload channel; the quoted lines above are copied verbatim from those files. Happy to paste any full log or additional lines on request.

Baseline ssdiag 0.9.13 key lines:
```
VERDICT [ampere]: NOT_UNLOCKED
TPC die: GA104 (PMC_BOOT_0=0xb74000a1 die=0xb74; 6 GPC x 4 TPC x 2 SM = 24 TPC / 48 SM full die)
GPC0 [OFF][ ON][ ON][ ON], GPC1 [OFF][ ON][ ON][ ON], GPC2 [OFF][ ON][ ON][ ON], GPC3 [ ON][DEF][ ON][ ON], GPC4/GPC5 4/4
total: 20/24 TPC active = 40/48 SM; 3 fuse/OFF, 0 RECONF, 1 DEF (protected)
```

### 性能对比 / Performance comparison

No TPC change occurred, so no post-unlock performance comparison is claimed.
Reference baseline recorded on the same card before the attempts (hand-written PTX FP32 FFMA kernel, 160 blocks x 256 threads, 8,000,000 iters/thread, SM clock locked to 1500 MHz with nvidia-smi -lgc 300,1500): median 12.635 TFLOPS (40 SM), load power avg 62.7 W / max 66.3 W, 51 C. Not re-run after Run D because the TPC matrix was unchanged (active_tpcs=20->20 in EFI log and ssdiag).

### 限制条件与相关记录 / Limitations and related reports

Related: #169 (GA102 RTX 3080 Ti 10de:2208), #368 (GA102 RTX 3080 10GB 10de:2206), #505 (RTX 3070 Laptop GA104M 10DE:24DD read-only diagnostic report), #400 (RTX 3070 Laptop NUC X15, unlock shown but no effect), and the v2.3.0-rc-ampere-diag release notes (GA102/GA10x resense + OVR experimental).

- This card is GA104 (10de:249d, PMC_BOOT_0=0xb74000a1). docs/cmp-fuse-shadow.md section 12.3 notes 30-series had not yet been tested for CMD_SENSE_CTRL / heavy-secure clear probe; this report adds that data: on this GA104 sample, both heavy-secure payload paths (6-write and 59-write with all 12 OPTB PLMs open) and the forced host Row-0/1 sense are blocked at SECURE_FUSE_RESENSE_DISABLE (0x821058)=1 / DSOV (0x820084)=1, same as the AD107 result in section 12.2.
- Custom loader modifications (GA104 die entry, L0 probes, sense-probe) are local unverified changes for this experiment only; they are not proposed as upstream changes in this report. The 59-write fallback payload is used as documented for the ResenseBlocked fallback (FNV mismatch warning is expected).
- Untested/not verified: persistence after S3/S4, RTD3, driver reload; no performance A/B; no OVR-race test (OVR only masks RECONF, and this card's 3 OFF TPCs are OPT-layer [OFF], so OVR is not applicable per the status formula).
- Conclusion (observation, not claim): this GA104 sample's software-accessible TPC re-sense path appears closed; recovery = full cold power-off (volatile state only, VBIOS/ESP/NVRAM untouched).
