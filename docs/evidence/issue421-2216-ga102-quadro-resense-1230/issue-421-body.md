豆包AI生成
### Summary

RTX 3080 10GB (`10de:2216`, GA102 die `0xb72`, 68 SM stock) on v2.3.0-rc6. SS (tensor) + Quadro (`0x823808`) unlock cleanly and survive into Windows. GA102 experimental `tpc_unlock` with a falcgen six-write payload reaches the **first real register readout** on this card (all PLM gates open, `active_tpcs=34->34`), but stops at the same wall as #404 / #169: `SECURE_FUSE_RESENSE_DISABLE (0x821058)=0x1` after the clear probe → `ResenseBlocked`. The readout shows a cut shape not yet reported for `2216`: GPC0 is a whole-GPC disable (6 TPCs off, `STAT_GPC=0x1`), GPC1.TPC0 is the only healthy OPT cut, GPC5.TPC3 is DEF+CP. Adds before/after benchmarks (AI GEMM + OpenGL) across three states, including proof that SS + Quadro survive the failed `ETpcEdit` unwind + emergency FLR.

### 工具版本 / Tool version

- `nv-uefi-unlocker v2.3.0-rc6` prebuilt release (`BOOTX64.EFI` SHA-256 `2fae1de296e2893abf3449875ff8a752cf6bb6e105afe693b906d12f354a67af`, matches `SHA256SUMS`).
- Assets generated with the release's `make-usbroot.ps1 -Family 30` (badge host-driver GSP `32.0.16.2147`).
- `falcgen` built from the rc6 source tree (`tools/falcgen`, `cargo build --release`), used to synthesize the six-write payload:
  `falcgen synth --family ga102 --gate six --writes 0x00823804=0xffffffff,0x008200d8=0xffffffff,0x008200d0=0xffffffff,0x008200e0=0xffffffff,0x00821058=0x0,0x00820760=0x0 --out v67-ga102-six.bin`
  → 64000 B, SHA-256 `d2a536b090bb07e1be2e2825dd12e45ddc8df88e8e557d7d3e0384d6c249fab8`, fnv1a32 `0x03f94c46` (same bytes as the payload used in #404).
- `ssdiag 0.9.13`: `--inventory` only (see In-OS verification for why no kernel dump).

### GPU 与平台 / GPU and platform

- **GPU**: MSI GeForce RTX 3080 10GB, `10de:2216`, SUBSYS `48853842`, BDF `26:00.0`, 10240 MiB, 320-bit. Stock, single desktop dGPU. VBIOS `94.02.71.40.b4`.
- **CPU / board / BIOS**: AMD Ryzen 5 5600; MSI B450M MORTAR MAX (MS-7B89); BIOS `2.O0` (2025-09-02); 2×8 GiB DDR4-3600.
- **OS / driver**: Windows 11 26H2 build 26300.9974; NVIDIA `32.0.16.2147` (621.47, 2026-11-28); `EnableGpuFirmware` unset (**LEGACY** mode, no GSP).
- **Boot**: 8 GB USB stick (FAT32) selected via the board's UEFI boot menu; Secure Boot **OFF**; HVCI ON; ReBAR ON (BAR1 16384 MiB); CSM not used.
- `ssdiag --inventory` block:

```
===== ssdiag inventory v0.9.13 (read-only; no admin, no driver) =====
OS:      Windows 11 26H2 build 26300.9974
CPU:     AMD Ryzen 5 5600 6-Core Processor               (family 25 model 0x21 stepping 2, 6 cores / 12 threads)
BOARD:   Micro-Star International Co., Ltd. MS-7B89 (board: Micro-Star International Co., Ltd. B450M MORTAR MAX (MS-7B89))
BIOS:    2.O0 (09/02/2025)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 16309 MiB physical, 4 SMBIOS slots
GPU 1: NVIDIA GeForce RTX 3080
GPU 1 PCI: 10de:2216 SUBSYS 48853842 BDF 26:00.0
GPU 1 family: ga102 (Ampere) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 94.02.71.40.b4 (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
PLATFORM: vulnerable-driver blocklist = ON
PLATFORM: core isolation (HVCI)       = ON
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = OFF
PLATFORM: Secure Launch (SystemGuard)   = PROVISIONED
```

### 操作过程 / Procedure

1. The stick previously carried `v2.1.6-diag.1` (SS/tensor-only deployment); backed up first, then re-imaged with v2.3.0-rc6 `make-usbroot.ps1 -Family 30`, hashes verified.
2. `F:\tx.ini` (UTF-8 no BOM):

```ini
i_know_what_i_am_doing = 5
tpc_unlock = GPC1.TPC0, GPC2.TPC0
```

3. Boot 1 (release `v67-ga102-four-plm.bin` as shipped): TPC-EDIT armed, `CHECK FAILED preflight: required PLM gates open` — `OPTB_D0/D8/E0` still `0xffffff8f`. Consistent with the release payload not being the six-write image the GA102 experimental arm needs; SS + Quadro still applied.
4. Replaced `F:\v67-ga102-four-plm.bin` with the falcgen six-write payload above (release payload kept as backup), same `tx.ini`.
5. Boot 2 (the log reproduced below): payload fnv1a32 `0x03f94c46` ≠ pinned `0x0fe485ba` → `PROVENANCE MISMATCH ... continuing for debug`; transaction proceeds to TPC-EDIT and fails with `ResenseBlocked` (details below).
6. Note on boot behavior: the first Windows restart after loading the six-write payload reached the password screen and then black-screened while the password was being typed; a forced power-off and cold boot came up normally. Unknown whether related to the failed transaction / emergency FLR; the stick keeps only the latest boot's `loader.log`, so the cold-boot log is the one reproduced below.
7. After collecting the results, `tx.ini` and the payload were rolled back to clean rc6 (no `tpc_unlock`, release payload) so the stick no longer runs the failing transaction every boot.

### EFI 执行结果 / EFI execution result

**SS + Quadro (PASS, same boot):**

```
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01000380) READOUT_0 0x823814=0x00000233->0x00000300
```

**Payload (six writes) executed:** `ADA_GATE` reads `OPTB_D0/D8/E0`, `FUSECTRL`, `FUSEOPT`, `FEAT_OVR` = `0xffffffff` (`open_bit=true`); `D4/E8/EC/F0` = `0xfffffffc`; `DC/E4/F4` = `0xffffff8f` (untouched, as expected).

**TPC-EDIT (FAILED, `ResenseBlocked`):**

- Die: GA102 (`die_id=0xb72`), 7 GPC × 6 TPC = 42 TPC / 84 SM full-die.
- Real fuse readout (first time reached on this card):
  - `STATUS/OPT = [0x3f, 0x1, 0x0, 0x0, 0x0, 0x8, 0x0]`
  - `DEFECTIVE = DISABLE_CP = [0x2, 0x0, 0x0, 0x0, 0x0, 0x8, 0x0]`
  - `CTRL = [0,…,0]`, `STAT_GPC = 0x1`, `active_tpcs 34->34`, `68 SM`.
  - Reading: **GPC0 = whole-GPC disable** (all 6 TPCs off, `STAT_GPC` bit0 set, GPC0.TPC1 also DEF/CP); **GPC1.TPC0 = healthy OPT cut** (`DEF=0 CP=0` — the only healthy OFF TPC on this card); **GPC5.TPC3 = DEF=1 & CP=1** (defective). Requested `GPC1.TPC0` is that single healthy cut, so the ceiling here would have been +1 TPC / +2 SM (68→70); `GPC2.TPC0` was already active (`OPT[2]=0x0`, no-op).
- Gate: `GA10X-RESENSE SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x00000001`, `FUSE_CTRL=0xe0040000`, `DEBUGCTRL=0`, `DSOV=0x1`, `EN_SW 0x1->0x1`, `SHADOWS restored=0`.
  → `CHECK FAILED GA102 experimental: SECURE_FUSE_RESENSE_DISABLE (0x821058) did not read 0 after the payload probe (heavy-secure clear rejected); host Row-0/1 sense and target writes were not attempted (ResenseBlocked)`.
- `PLMSCAN FUSE 0x820000..0x8200fc`: readable=31, plm_candidates=12, badf5040=33; `PLMSCAN RESENSE 0x821000..0x8210fc`: readable=34, plm_candidates=0, badf5040=27.

**Unwind / handoff (clean):** `stock signature restored (TPC-EDIT failure unwind)` → `TX: transaction failed: ETpcEdit - NOT retrying this session` → `post-FLR PMCSR=0x0008 state=D0` → native-GOP console rebuild → `TX-FAIL: BME already clear at handoff` → `HANDOFF-OUT: ss0=0x88888888 ss1=0x8 ... feat_plm=0xffffffff ... canary=cleared pmcsr=0x0008 dstate=D0` → `CHAIN-BOUNDARY: LoadImage ok` / `StartImage enter`.

### 系统内验证 / In-OS verification

- Windows 11 26H2 booted normally after the failed transaction; display fine, driver 621.47 active, no Code 43 / Code 12.
- **No ssdiag kernel dump**: elevated `ssdiag --raw-io` loads `%TEMP%\ssdiag-pmxdrv-*.sys`; Huorong (火绒) AV blocked the driver load as `BYOVD_memory_rw` and `StartService` failed with Win32 1450. The driver was not whitelisted, so the in-OS register readout is missing for this report.
- CUDA driver view (custom script calling `cuDeviceGetAttribute` via `nvcuda.dll`, same boot as the EFI log): `NVIDIA GeForce RTX 3080`, `cc 8.6`, **`multiProcessorCount 68`** (`TPC_count 34` derived), `maxThreadsPerMultiProcessor 1536`, `clockRate 1755 MHz`, `memoryClockRate 9501 MHz`, `memoryBusWidth 320`, `l2CacheSize 5242880`, `cudaDriverVersion 13050` — unchanged, as expected.
- Functional evidence that SS + Quadro are alive after the unwind: AI GEMM and OpenGL numbers below equal the clean rc6 boot (see table, state C).

### 原始证据 / Raw evidence

Only the cold-boot `loader.log` (72,817 B) exists — the stick keeps the latest boot only, so the boot-1 log (release payload preflight fail) and the first restart's log are gone. Key lines of the six-write boot (AUTH-SCAN / ROOT-DIR / DIAG noise omitted; full log available and can be pasted or attached on request):

```
[    217ms] INFO : loader::logging: nv-uefi-unlocker v2.3.0-rc6 (tx builds carry the gated transaction; readonly = console output only)
[    261ms] INFO : loader::config: INI: \tx.ini present and honored; marker files remain valid for every arm not set here (docs/tx-ini.md)
[   1093ms] INFO : loader: CONFIRM: armed mode (i_know_what_i_am_doing, marker or tx.ini) - 5s countdown auto-runs, ANY key aborts
[   6395ms] INFO : loader: TPC-EDIT: ARMED for 10de:2216: auto=None unlock=[0x0,0x1,0x1,0x0,0x0,0x0,0x0] lock=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] gpc=[false,false,false,false,false,false,false] ring_steps=0 ring_cmds=[0x0,0x0,0x0,0x0]
[   6567ms] WARN : loader: TX: payload fnv1a32=0x03f94c46 != pinned image 0x0fe485ba (ga102) - PROVENANCE MISMATCH (foreign, corrupted or hand-edited payload; issue #341 shape) - continuing for debug, read-back is the only verdict
[   7855ms] INFO : loader::tx_fwsec: SCRUB: BSI_SCRATCH15=0x201009bf handoff=1 (DONE=3)
[  12962ms] INFO : loader::tx_fwsec: SCRUB: SEC2 fired but handoff stuck at 1
[  14781ms] INFO : loader::tx: SELECTOR RESULT: SS0=0x88888888 SS1=0x8
[  14798ms] INFO : loader::tx: SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01000380) READOUT_0 0x823814=0x00000233->0x00000300
[  14815ms] INFO : loader::cmp_fuse_host: TPC-EDIT: BEGIN TPC unlock/lock-back (no PCI ID gate; die from PMC_BOOT_0; FUSE_WDATA=0, no OTP write; ...)
[  14833ms] INFO : loader::cmp_fuse_host: TPC-EDIT: DIE GA102 (die_id=0xb72) 7 GPC x 6 TPC = 42 TPC / 84 SM full-die
[  14833ms] INFO : loader::cmp_fuse_host: TPC-EDIT: PLAN auto=none requested_unlock=[0x0,0x1,0x1,0x0,0x0,0x0,0x0] requested_lock=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] resolved_unlock=[0x0,0x1,0x1,0x0,0x0,0x0,0x0] resolved_lock=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] changed=false
[  14833ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GPC-LEVEL DISABLE before=0x0 after=0x0 CP before=0x0 after=0x0 DEF before=0x0 after=0x0 CTRL before=0x0 after=0x0 touched=false
[  14833ms] INFO : loader::cmp_fuse_host: TPC-EDIT: STATUS before=[0x3f,0x1,0x0,0x0,0x0,0x8,0x0] after=[0x3f,0x1,0x0,0x0,0x0,0x8,0x0] active_tpcs=34->34 active_sms=68->68 STAT_GPC before=0x1 after=0x1 PTOP_FS before=0x0 after=0x0
[  14873ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GR-TOPO 0x409604 before=0x0 after=0x0 RING_ENUM_GPC before=0x0 after=0x0 GPC_UNIT_TPC before=[0,0,0,0,0,0,0] after=[0,0,0,0,0,0,0] readback_topo=0x0
[  14873ms] INFO : loader::cmp_fuse_host: TPC-EDIT: REGS OPT before=[0x3f,0x1,0x0,0x0,0x0,0x8,0x0] after=[0x3f,0x1,0x0,0x0,0x0,0x8,0x0] CTRL before=[0x0,0x0,0x0,0x0,0x0,0x0,0x0] after=[0x0,0x0,0x0,0x0,0x0,0x0,0x0]
[  14873ms] INFO : loader::cmp_fuse_host: TPC-EDIT: DEFECTIVE before=[0x2,0x0,0x0,0x0,0x0,0x8,0x0] after=[0x2,0x0,0x0,0x0,0x0,0x8,0x0] DISABLE_CP before=[0x2,0x0,0x0,0x0,0x0,0x8,0x0] after=[0x2,0x0,0x0,0x0,0x0,0x8,0x0]
[  14873ms] INFO : loader::cmp_fuse_host: TPC-EDIT: GA10X-RESENSE SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x00000001 (payload heavy-secure clear probe: 0=gate cleared, 1=still locked) FUSE_CTRL=0xe0040000 DEBUGCTRL=0x00000000 DSOV=0x00000001 (host Row-0/1 sense runs only when the gate reads 0 and a target shadow change is requested)
[  14873ms] INFO : loader::cmp_fuse_host: TPC-EDIT: SHADOWS restored=0 failed=0 non_overridable_dropped=0 non_overridable_after=[0x0,0x0] EN_SW 0x1 -> 0x1 DSOV=0x1 (forced=false) SECURITY priv_sec=0x1 gsp_dbg=0x1 sec2_scp=0x00000000 gsp_scp=0x00000000 wdata=0x0 en_sw_error_safe=Some(true) target_error_restore=None
[  14873ms] INFO : loader::cmp_fuse_host: TPC-EDIT: CHECK FAILED GA102 experimental: SECURE_FUSE_RESENSE_DISABLE (0x821058) did not read 0 after the payload probe (heavy-secure clear rejected); host Row-0/1 sense and target writes were not attempted (ResenseBlocked)
[  14890ms] INFO : loader::cmp_fuse_host: TPC-EDIT: ADA_GATE OPTB_D0_PLM addr=0x008200d0 value=0xffffffff open_bit=true
[  14890ms] INFO : loader::cmp_fuse_host: TPC-EDIT: ADA_GATE OPTB_D8_PLM addr=0x008200d8 value=0xffffffff open_bit=true
[  14890ms] INFO : loader::cmp_fuse_host: TPC-EDIT: ADA_GATE OPTB_E0_PLM addr=0x008200e0 value=0xffffffff open_bit=true
[  14921ms] INFO : loader::cmp_fuse_host: TPC-EDIT: ADA_GATE FUSECTRL_PLM addr=0x008200f8 value=0xffffffff open_bit=true
[  14921ms] INFO : loader::cmp_fuse_host: TPC-EDIT: ADA_GATE FUSEOPT_PLM addr=0x008200fc value=0xffffffff open_bit=true
[  14921ms] INFO : loader::cmp_fuse_host: TPC-EDIT: ADA_GATE FEAT_OVR_PLM addr=0x00823804 value=0xffffffff open_bit=true
[  14921ms] INFO : loader::cmp_fuse_host: TPC-EDIT: PLMSCAN FUSE range=0x00820000..0x008200fc readable=31 plm_candidates=12 badf5040=33 badf1100=0 (read-only)
[  14961ms] INFO : loader::cmp_fuse_host: TPC-EDIT: PLMSCAN RESENSE range=0x00821000..0x008210fc readable=34 plm_candidates=0 badf5040=27 badf1100=0 (read-only)
[  14961ms] INFO : loader::cmp_fuse_host: TPC-EDIT: RESENSE-REGS SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x00000001 XV2CLK_RETIME_DISABLE(0x821064)=0x00000000
[  14961ms] INFO : loader::tx: TX: stock signature restored (TPC-EDIT failure unwind)
[  14978ms] INFO : loader: TX: transaction failed: ETpcEdit - NOT retrying this session
[  15156ms] INFO : loader::tx: PM: post-FLR PMCSR=0x0008 state=D0 (entry 0x0008)
[  15207ms] INFO : loader::gop_native: NATIVE-GOP: recovery begin (default console rebuild)
[  16558ms] INFO : loader::tx: TX-FAIL: BME already clear at handoff (cmd=0x0003)
[  16593ms] INFO : loader::tx: HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=cleared(0x00000000/0x00000000) pmcsr=0x0008 dstate=D0 | tu10x: plm=0xbadf5040 ss0=0xbadf5040 ss1=0xbadf5040 readout=0xbadf5040 | tu10x:unlock=false ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
[  19870ms] INFO : loader::chainload: CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
[  19904ms] INFO : loader::chainload: CHAIN-BOUNDARY: StartImage enter - control passes to the OS loader; ...
```

### 性能对比 / Performance comparison

One representative round per state (the baseline state was run 5 times before rc6; run-to-run spread there was < 1 %, so only one round of it is listed). All rounds are separate boots; each boot's benchmarks were taken in the same boot as that boot's EFI log.

Method: custom Python scripts.
- **AI GEMM**: cuBLAS 12 (`cublas64_12.dll`), `N=4096` square GEMM, 3 warm-up + 30 timed iterations, median TFLOPS. FP16/BF16 with FP32 accumulate, TF32 (fast TF32 math mode), FP32 SGEMM control, FP16-accumulate control. Short runs, no clock lock; `nvidia-smi` sampled at end: ~2055 MHz SM, 131 W, 53 °C.
- **OpenGL**: PyOpenGL FBO 1920×1080, 640 k tris (smooth_lines: 960 k), fps over fixed iterations; `flat` and `polymode_wire` are controls (unaffected by the Quadro unlock), `smooth_lines`, `twosided_lit`, `cad_twosided_smooth_wire` are the Quadro-affected paths.
- **SM/TPC**: CUDA runtime attributes (`cuDeviceGetAttribute`).

| State | AI FP16 | AI BF16 | AI TF32 | AI FP32 ctrl | SM / TPC | GL smooth_lines | GL twosided_lit | GL cad | GL polymode (ctrl) | GL flat (ctrl) |
|---|---|---|---|---|---|---|---|---|---|---|
| **A. Old stick v2.1.6-diag.1** (SS/tensor unlocked, Quadro locked) | 108.69 | 108.69 | 60.11 | 22.65 | 68 / 34 | **37.9 fps** | **132.3 fps** | **23.3 fps** | 1379.7 fps | 4492.4 fps |
| **B. v2.3.0-rc6, clean** (SS + Quadro unlocked, no `tpc_unlock`) | 108.77 | 108.59 | 54.64* | 22.67 | 68 / 34 | **1384.9 fps** | **4554.1 fps** | **905.3 fps** | 1369.0 fps | 4214.3 fps |
| **C. v2.3.0-rc6 + six-write `tpc_unlock`** (this log, `ResenseBlocked` + emergency FLR) | 108.77 | 108.68 | 61.18* | 22.84 | 68 / 34 | **1367.9 fps** | **4465.0 fps** | **917.4 fps** | 1402.7 fps | 4677.0 fps |

\* TF32 is bimodal across rounds on this box (54.6–61.2 TFLOPS); FP16/BF16 (~108.6–108.8) is stable. State C equals state B within noise on every metric → Quadro + SS both survive the failed `ETpcEdit` unwind / emergency FLR, and TPC did not change (68 SM / 34 TPC, as expected).

A→B is the Quadro unlock effect: smooth_lines ×36.5, twosided_lit ×34.4, cad ×38.9, with the controls flat/polymode unchanged. (An intermediate boot of state B with the release payload preflight-failing also gave 108.59 / 108.59 / 59.39 / 22.68 and 1389.2 / 4616.3 / 908.1 fps, i.e. identical.)

### 限制条件与相关记录 / Limitations and related reports

- Related: #404 (RTX 3080 10GB `10de:2206`, same six-write payload, `ResenseBlocked` at `GPC0.TPC0`), #169 (Ampere TPC floorsweep diagnostics thread, incl. 3080 Ti `2208` doors59 `ResenseBlocked`), #368 (RTX 3080 TPC unlock request), #373 (3080 Ti FE SS + Quadro). Also matches CaldurG's GA104 comment in #404: six / pivot / 59-write all rejected.
- What this adds: (1) first TPC fuse readout on `10de:2216` (different cut shape: whole-GPC0 disable + one healthy OPT cut GPC1.TPC0 + DEF/CP GPC5.TPC3; ceiling +1 TPC / +2 SM on this card); (2) benchmark A/B across Quadro-locked, Quadro+SS, and post-failed-TPC states; (3) evidence that SS + Quadro survive `ETpcEdit` unwind + emergency FLR into Windows.
- Not tested: 59-write `pivot-doors59` payload, `gpc_unlock`, S3/S4 sleep, and no ssdiag kernel readout (Huorong AV blocks `pmxdrv`, see above). No further escalation rounds planned — 6-write and 59-write field data already agree that `0x821058` rejects the heavy-secure clear on GA102.
- Current stick state: rolled back to clean rc6 (`tx.ini` only has `i_know_what_i_am_doing = 5`, release payload), so SS + Quadro load without attempting the failing TPC transaction.