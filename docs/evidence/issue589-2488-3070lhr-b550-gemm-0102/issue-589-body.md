**Summary:** Colorful iGame RTX 3070 Ultra W OC LHR (`10de:2488`, GA104) on ASUS ROG STRIX B550-F GAMING (WI-FI) / Ryzen 5 5600X / Windows 11 25H2. `v2.3.0-rc7` ran the unlock transaction from a SanDisk USB stick on a pure-UEFI, Secure Boot OFF boot; the same boot's `ssdiag` (0.9.14 fix build) reports `VERDICT [ampere]: UNLOCKED (override values live)` with canary intact. Same-machine PyTorch 8192³ GEMM A/B: FP16 1.83×, BF16 1.78×, TF32 1.78×, FP32 CUDA-core control 1.04×. One tolerated scrubber timeout occurs during the EFI transaction (details below); power-limit/Afterburner caveats apply to absolute numbers.

**摘要：** Colorful RTX 3070 LHR（`10de:2488`）在 B550-F / 5600X / Win11 25H2 上通过 `v2.3.0-rc7` 从 U 盘完成解锁，同次启动的 ssdiag（0.9.14 fix）判定 `UNLOCKED`、canary 完整；A/B：FP16 1.83×、BF16 1.78×、TF32 1.78×、FP32 对照 1.04×。EFI 阶段有一次被容忍的 scrubber 超时；绝对性能受功耗设置影响，详见下文。

### 工具版本 / Tool version

- Unlocker: nv-uefi-unlocker `v2.3.0-rc7`, built `Wed 2026-12-30 17:47:17 +08:00`; release zip `nv-uefi-unlocker-v2.3.0-rc7.zip` SHA256 `679641CC7588193A4F94A2CD80376BA98EB647175A001BBF61603A84E44ECC5F`; no local changes.
- ssdiag: `ssdiag-x86_64-windows-0.9.14-fix492-522.exe` (GA104 freeze fix build), SHA256 `C368C9840C3EFBD0934DED741851D37B3221C35286FAF144B02CA2BFDF10FB30`.
- Benchmark: PyTorch `2.11.0+cu128`, `bench-tensor.py` (in gist, unchanged after runs).

### GPU 与平台 / GPU and platform

- GPU: Colorful iGame RTX 3070 Ultra W OC LHR, GA104, `10de:2488`, SUBSYS `15017377`, 8 GB, BDF `07:00.0`; no hardware mods.
- VBIOS: `94.04.46.40.d6` on the 00:57:04 ssdiag, inventory, and `nvidia-smi` of the latest boot; earlier unlocked captures 00:45:08 and 00:46:27 reported `94.04.46.40.d5`. Cause not determined.
- CPU/board: Ryzen 5 5600X; ASUS ROG STRIX B550-F GAMING (WI-FI); BIOS 3636 (01/04/2026), updated 1202→3636 via USB Flashback; 32 GB (4×8 GB) DDR4 @ 3200 MT/s (DOCP).
- OS/driver: Windows 11 25H2 build 26200.10251; NVIDIA 621.47 (`32.0.16.2147`, 11-28-2026), `EnableGpuFirmware` unset = LEGACY; driver `EnableRuntimePowerManagement` absent (runtime D3 allowed).
- Display/multi-GPU: single NVIDIA GPU; desktop display normal on unlocked boot; exact port/cable/VRR not recorded (not verified).
- Boot/security/ReBAR: UEFI + GPT; `PREFLIGHT: CSM not detected (pure UEFI boot)`; Secure Boot OFF; ReBAR ON in BIOS (BAR1 8192 MiB, size_idx 13); PCIe Gen4 x16. HVCI ON, vulnerable-driver blocklist ON, VBS status unverified (ssdiag: registry value absent), Secure Launch not provisioned. BitLocker XTS-AES 128 volumes: `manage-bde -status` showed protection on/unlocked; no recovery prompt observed in the tested boots.
- Redacted `ssdiag --inventory` (rows 12–21 redacted; same file in gist):

<details>
<summary>inventory-redacted.txt (77 lines)</summary>

```text
===== ssdiag inventory v0.9.14 (read-only; no admin, no driver) =====
OS:      Windows 11 25H2 build 26200.10251
CPU:     AMD Ryzen 5 5600X 6-Core Processor              (family 25 model 0x21 stepping 0, 6 cores / 12 threads)
BOARD:   ASUS System Product Name (board: ASUSTeK COMPUTER INC. ROG STRIX B550-F GAMING (WI-FI))
BIOS:    3636 (01/04/2026)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM:     32680 MiB physical, 4 SMBIOS slots
RAM SLOT: DIMM_A1 8192 MiB @ 3200 MT/s (Corsair CMH16GX4M2E3200C16)
RAM SLOT: DIMM_A2 8192 MiB @ 3200 MT/s (G Skill Intl F4-3600C18-8GTZN)
RAM SLOT: DIMM_B1 8192 MiB @ 3200 MT/s (Corsair CMH16GX4M2E3200C16)
RAM SLOT: DIMM_B2 8192 MiB @ 3200 MT/s (G Skill Intl F4-3600C18-8GTZN)
DISK: #0 <redacted>
DISK: #1 <redacted>
DISK: #2 <redacted>
PART: disk 0 <redacted>
PART: disk 0 <redacted>
PART: disk 1 <redacted>
PART: disk 1 <redacted>
PART: disk 1 <redacted>
PART: disk 1 <redacted>
PART: disk 2 <redacted>
PCI DEV: AMD PCI (1022:1485)
PCI DEV: AMD PCI (1022:148a)
PCI DEV: AMD PSP 11.0 Device (1022:1486)
PCI DEV: AMD SMBus (1022:790b)
PCI DEV: High Definition Audio Controller (1022:1487)
PCI DEV: High Definition Audio Controller (10de:228b)
PCI DEV: Intel(R) Ethernet Controller (2) I225-V (8086:15f3)
PCI DEV: Intel(R) Wi-Fi 6 AX200 160MHz (8086:2723)
PCI DEV: NVIDIA GeForce RTX 3070 (10de:2488)
PCI DEV: PCI standard ISA bridge (1022:790e)
PCI DEV: PCI standard host CPU bridge (1022:1440)
PCI DEV: PCI standard host CPU bridge (1022:1441)
PCI DEV: PCI standard host CPU bridge (1022:1442)
PCI DEV: PCI standard host CPU bridge (1022:1443)
PCI DEV: PCI standard host CPU bridge (1022:1444)
PCI DEV: PCI standard host CPU bridge (1022:1445)
PCI DEV: PCI standard host CPU bridge (1022:1446)
PCI DEV: PCI standard host CPU bridge (1022:1447)
PCI DEV: PCI standard host CPU bridge (1022:1480)
PCI DEV: PCI standard host CPU bridge (1022:1482)
PCI DEV: PCI-to-PCI Bridge (1022:1483)
PCI DEV: PCI-to-PCI Bridge (1022:1484)
PCI DEV: PCI-to-PCI Bridge (1022:43e9)
PCI DEV: PCI-to-PCI Bridge (1022:43ea)
PCI DEV: Standard NVM Express Controller (15b7:5019)
PCI DEV: Standard SATA AHCI Controller (1022:43eb)
PCI DEV: USB xHCI Compliant Host Controller (1022:149c)
PCI DEV: USB xHCI Compliant Host Controller (1022:43ee)
GPU 1: NVIDIA GeForce RTX 3070
GPU 1 PCI: 10de:2488 SUBSYS 15017377 BDF 07:00.0
GPU 1 family: ga10x (Ampere GA103/104/106/107) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 94.04.46.40.d6 (nvapi)
GPU 1 driver: 32.0.16.2147 (621.47), dated 11-28-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3; caps=0x00000089
===== end inventory =====
PLATFORM: vulnerable-driver blocklist = ON
PLATFORM: core isolation (HVCI)       = ON
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = OFF
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent - WMI fallback decides when SDEV is present)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
PLATFORM: blocklist/HVCI gate is ON, but that alone refuses nothing here.
  The pinned pmxdrv hash is NOT on the current Microsoft blocklist (checked
  2026-11 against the OS-delivered and downloadable policies); it loads or
  fails on the signature gate above, not on this one.
NOTE: a signed kernel driver is installed for the duration of the probe; SCM logs
      a driver install (event 7045) and managed/EDR machines may alert on it.
USB4: Usb4HostRouter Start = 3 (Manual)
USB4: Usb4DeviceRouter Start = 3 (Manual)
USB4: no USB4 devnodes enumerated
USB4: device-router driver ENABLED - the takeover will reset the tunnel at bind; a cleared canary is expected
ADVISORY: none of the known pre-flight cautions apply
inventory complete - read-only, nothing was loaded or written
posting this block? review it and redact anything you consider personal first
```

</details>

### 操作过程 / Procedure

- Stick: SanDisk Cruzer Blade 64 GB, repaired to clean MBR + single FAT32 partition labeled `UNLOCK`; rc7 `ga102` assets (`booter_load_ga102.bin`, `fwimage_ga102.bin`, `fwsignature_ga102.bin`, `gsp_boot_desc_ga102.bin`, `gsp_boot_ga102.bin`, `scrubber_ad10x.bin`, `v67-ga102-four-plm.bin`); `nvuu-stick.json` markers `[]`.
- Mode: rc7 default TX build (`TX BUILD: CONTAINS GPU-WRITE PATHS`; phases `claim->gfw->fwsec->booter->selectors->flr`), asset family `ga102`, V67 payload pinned `fnv1a32=0x0fe485ba`. Unarmed: no `i_know_what_i_am_doing.txt`, no `tx.ini`, no `tx-select-bdf.txt`, no `tx-no-quadro.txt`; Quadro override default ON; no preload arm. Single target `10de:2488`.
- Boot: firmware boot menu (F8) → UEFI USB entry → loader confirmation prompt → Enter at 1745 ms (log line 34). Booting without the stick = stock; unlock is replayed from USB each boot, nothing persistent written to the card.
- Latest unlocked boot: started 00:55:42; ssdiag 00:57:04; benchmarks 00:57:27, 00:57:51, 01:01:00 — all same boot as the loader log.
- Stock A/B boot: full shutdown, USB unplugged, normal Windows boot (00:27:11); benchmarks 00:28:18 and 00:30:10; settled second run used as stock baseline. No stock-side ssdiag was captured.
- Local model server stopped on both sides. One unlocked benchmark run (00:45:17) excluded via FP32 control (see performance).
- Not exercised in this run: Space/30 s no-key abort path, armed-marker 5 s auto-run, marker auto-run. Earlier unlocked boots used the same procedure.

### EFI 执行结果 / EFI execution result

All from the same-boot `E:\loader.log` (664 lines; redacted copy in gist).

- Target/assets: `target 1/1: 10de:2488 @ 0000:07:00.0`, family `ga102`; all assets loaded 1:1; V67 `fnv1a32=0x0fe485ba` matches pinned image; Quadro override enabled (default ON; will write `0x823808=0x03900888` and verify `0x823814`).
- PM entry: `PMCSR=0x0008 state=D0`, verified.
- **Not all-green:** scrubber loaded 8264/8264 bytes, then `TX: scrubber did not complete (ETimeout { tolerated: false }) - proceeding without it (community chain shape)` (line 347); transaction continued.
- FWSEC: `WPR2 low=0x1ffe000 high=0x1ffee00`, verified; `fwsec ok`.
- Booter: `wait_plm` flip `0xffffff8f -> 0xffffffff` after ~14100 µs; POST-BOOT `FEAT_PLM=0xffffffff SS0=0x66373107 SS1=0x7`; factory `READOUT_1=0x00400080`; SEC2 MBOX0 `0xc6db9000`.
- Selector result: `SS0=0x88888888 SS1=0x8`; `QUADRO 0x823808 0x01000181 -> 0x03900888`, `READOUT_0 0x823814 0x00000233 -> 0x00000300` (Quadro register = `NV_FUSE_FEATURE_OVERRIDE_QUADRO`).
- FLR: PCIe cap advertises FLR; `PCIe FLR triggered`; PCI state restored/readback verified (`cmd=0x0003`); post-FLR GFW halted cores; WPR2 `0x1ffffe00/0x0`; selectors survive AON (`ss0=0x88888888 ss1=0x8`); `QUADRO ovr=0x03900888 readout0=0x00000300`; PMCSR `0x0008` D0.
- Canary/GOP: pre `a=0 b=0`; `CANARY-SET a=0x0164c0de b=0x0165cafe readback ok`; native GOP LoadImage ok; POST-GOP intact (`FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000`, canary intact).
- Final/handoff: `FINAL: transaction complete, all DMA released, bridge BME restored`; HANDOFF-OUT same selectors, PM D0; `tu10x:unlock=false ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`; multi-GPU pass `1 attempted, 0 skipped`.
- Chainload: BootOrder 2 entries (`Boot0000 Windows Boot Manager`, `Boot0001 UEFI: SanDisk, Partition 1`); self=Boot0001; firmware first Windows target `[0]`; Boot0000 resolved to `\EFI\MICROSOFT\BOOT\BOOTMGFW.EFI` on the firmware volume; LoadImage ok; `StartImage enter`. The EFI log ends here; OS survival is evidenced separately below.

### 系统内验证 / In-OS verification

`ssdiag` 0.9.14 fix build, same boot 00:57:04 (raw 716 lines; redacted full output in gist):

- OS/driver/display: Windows 11 25H2 booted normally to desktop; driver 621.47 LEGACY; single NVIDIA GPU, display active; no Code 12/43 seen in the tested boots.
- Verdict: `VERDICT [ampere]: UNLOCKED (override values live)`; `CANARY: intact + SS live`; `[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000`.
- Fuse state: `EN_SW_OVERRIDE (0x820040)=1`; `OPT_FEATURE_FUSES_OVERRIDE_DISABLE (0x8203f0)=0`; `FUSEWDATA_PLM (0x8200f4)=0xffffff8f (stock)`; `FUSECTRL (0x8200f8)=0xffffffff (OPEN)`; `FUSEOPT/FUSE_SS (0x8200fc)=0xffffffff (OPEN)`.
- QUADRO: `0x00823808=0x03900888` (request smooth/poly/twosided=QUADRO(ovr=ON), tfq=ON, ttu=ON); `READOUT_0 0x00823814=0x00000300`. `GFX_SPEED_SELECT 0x00823830=0x00000003` (raster=REDUCED_SPEED_128, override=FALSE); `GFX_SPEED_PLM`/`MEMQUAL_PLM=0xffffff8f` stock.
- Other PLMs: `XVE_D0/D4/D8_PLM=0xffffffcf` (+0x40 vs stock `0xffffff8f`), `WPR_PLM`/`WPR_CFG_PLM=0x0004cb8f`, `FBPA_PLM=0xffffff0f`; ssdiag labels these non-standard and states "not a verdict".
- TPC/SM: GA104 full die 24 TPC / 48 SM; `23/24 TPC active = 46/48 SM`; `GPC0 TPC0` fuse/OFF, 0 RECONF, 0 protected defect; ssdiag note: `SS unlock does not add SMs`. No TPC unlock requested or attempted.
- ReBAR/PCIe/power: `[PASS] ReBAR: BAR1 base=0x7c00000000 aperture=8192 MiB live_idx=13`; PCIe Gen4 x16; power mapping S0→D0, S3→D3, S4→D3; `RTD3: EnableRuntimePowerManagement absent (driver default: runtime D3 allowed)`; canary still intact at probe time.
- Repeat captures: three unlocked ssdiag dumps (00:45:08, 00:46:27, 00:57:04) all returned `UNLOCKED`; VBIOS `.d5`, `.d5`, `.d6` respectively.
- Not verified: Linux/`diag-unlock.py`, S3 sleep (intentionally avoided), CLPeak, long-duration stress, display-port specifics.

### 原始证据 / Raw evidence

Public gist (14 files): https://gist.github.com/PengichisOmni/d3af31440fa38fcdfad9d8dbc78ed882

| File | Bytes | SHA256 |
|---|---:|---|
| bench-tensor.py | 2020 | `192EF24165C83DF40121D41EE84930C4568C233BED99D4FCF8DC466A846FB385` |
| compat-profile.json | 14497 | `D04E244431D907AECCA0A3F18D3B9D8F3FDF89EE0BBC75F77C1B4F0F039DDA65` |
| inventory-redacted.txt | 4184 | `6A92C8449E9A269C20B8C9182A31BF1329D7A499C175736A5E515563E86CF245` |
| loader-redacted.log | 69086 | `8A9DBA06411DE4A2B7258015FBD1D4B5199903E2C1467C103AAE81557EB1A65D` |
| ssdiag-redacted.txt | 56472 | `B7A5A87452022E783AA913238FAD197AE7AF75E0130267BD897E60D6B7C6169E` |
| unlocked-2027-01-02_00-12-48.txt | 648 | `4420D6E3B2D97FBAD4655B6241FF0837726363B3F7D44E0257954727FA22BE9C` |
| unlocked-2027-01-02_00-20-00.txt | 648 | `B975663797E3500F58B19DCD9C80E19D7FA941207B7DFC0941F86C7AEE9E31CE` |
| unlocked-2027-01-02_00-45-17.txt | 648 | `2D9DED0EBDC84D1A5FAEE82E84A2F86E9A8B3FC0AED5E69D7C5F8E80E2F8D562` |
| unlocked-2027-01-02_00-46-53.txt | 648 | `3592E619149006D11256FB8356A90EF9BD12C1C628FB6B28B8F64AB15D99BD3A` |
| unlocked-2027-01-02_00-57-27.txt | 648 | `1E8DA8D25E785E552C477CF6EFDB80BEDA4E7B8B8DF8DB3D9847EB8C07128EBF` |
| unlocked-2027-01-02_00-57-51.txt | 648 | `5D2BB808289DFE34BEBAC7238339EB3CD93FD79CD92A3A7EC826E26CD100838B` |
| unlocked-2027-01-02_01-01-00.txt | 648 | `532D7730AE8DABC74B776E854A193F9950662B1403E58C9520EC4CD786A7623D` |
| stock-2027-01-02_00-28-18.txt | 648 | `E2339C1CA610EEC6C65CCDE50A5737A8A704708578597A4EDD9C0E448939566E` |
| stock-2027-01-02_00-30-10.txt | 648 | `C1B963A91A2A311509E0B8ECCA1B8F6721935D228E9A5E476DDC84C8404426FC` |

- Raw files (withheld from publication): `E:\loader.log` 69,228 B / 664 lines / SHA256 `FA59F851B4E08A8DD8FDA3D97764CBCDFC3A4D6AE32AFD6F50C5F75AFD1AA41D`; `ssdiag-latest.txt` 57,316 B / 716 lines / SHA256 `2A99BB20996A31C7CFEAC4C5B7DC0D209C42AF4796A0A763650FB5553E916901`; `inventory-raw.txt` 5,012 B / 77 lines / SHA256 `DE28CAB136F9F60A396A50E0831C98699D9B1E4CAD819DADBA7A7C99A5603439`.
- Redactions (line counts preserved 664 / 716 / 77): loader lines 25, 651, 652, 659, 660 (boot-volume device path, disk signatures, partition GUIDs); ssdiag lines 12–21 (DISK/PART rows) and 130 (PDI value); inventory lines 12–21 (DISK/PART rows). Placeholders: `<redacted-device-path>`, `<redacted-disk-signature>`, `<redacted-partition-guid>`, `<redacted>`, `<redacted-pdi>`. Public UEFI protocol GUIDs (loader lines 239–263) retained. Local scan of published copies found no usernames or storage model/serial/label/GUID data.
- `compat-profile.json`: generated from the redacted same-boot inputs with `python tools/collect_compat.py --redact-local --log loader-redacted.log --log ssdiag-redacted.txt --note "..." --out compat-profile.json`; `nvuu-compat-profile/2`, 14,028 chars, 1 GPU, 94 fields, 18 loader verdicts, 8 platform keys. `sources` = `log-1` hash `8a9dba…a65d` and `log-2` hash `b7a5a8…6169e`, matching the redacted files (not the withheld raw files).
- Same-boot pairing: loader log boot 00:55:42 + ssdiag 00:57:04 + benchmark runs 00:57:27 / 00:57:51 / 01:01:00. The Desktop copy of `loader.log` is an earlier boot (same build, 664 lines, Enter at 10,936 ms) and is not attached.
- The only failure-like line in the loader transaction is the tolerated scrubber timeout quoted above.

### 性能对比 / Performance comparison

- Tool/workload: PyTorch `2.11.0+cu128`, `torch.matmul` 8192×8192 @ 8192×8192; FP16, BF16, TF32 tensor (`allow_tf32=True`) + FP32 CUDA-core control (`allow_tf32=False`); 3 warm-up + 15 timed reps, median, CUDA events.
- Conditions: same machine, local model server stopped on both sides. Unlocked = latest boot with USB unlock (same boot as loader log, ssdiag, 00:57/01:01 runs). Stock = full shutdown, USB unplugged, normal boot; settled run 00:30:10 used as baseline. Power/OC caveat below applies.

| Run | FP16 TFLOPS | BF16 TFLOPS | TF32 TFLOPS | FP32 control TFLOPS |
|---|---:|---:|---:|---:|
| Stock 00:28:18 (first) | 39.81 | 44.86 | 22.32 | 15.63 |
| **Stock 00:30:10 (settled baseline)** | **44.13** | **45.12** | **22.48** | **15.61** |
| Unlocked 00:12:48 | 78.88 | 78.31 | 39.44 | 15.67 |
| Unlocked 00:20:00 | 78.85 | 78.25 | 39.11 | 15.64 |
| Unlocked 00:46:53 | 78.85 | 78.30 | 39.03 | 15.75 |
| Unlocked 00:57:27 | 80.89 | 80.34 | 40.36 | 16.14 |
| Unlocked 00:57:51 | 81.21 | 80.35 | 40.38 | 16.11 |
| Unlocked 01:01:00 (latest) | 80.95 | 80.36 | 40.06 | 16.19 |
| ~~Unlocked 00:45:17~~ (excluded) | 34.69 | 32.04 | 17.32 | 7.61 |

| Latest pair (unlocked 01:01:00 vs stock 00:30:10) | FP16 | BF16 | TF32 | FP32 control |
|---|---:|---:|---:|---:|
| Stock | 44.13 TFLOPS / 24.92 ms | 45.12 / 24.37 ms | 22.48 / 48.90 ms | 15.61 / 70.41 ms |
| Unlocked | 80.95 TFLOPS / 13.58 ms | 80.36 / 13.68 ms | 40.06 / 27.45 ms | 16.19 / 67.92 ms |
| Ratio | **1.83×** | **1.78×** | **1.78×** | **1.04×** |

- Earlier unlocked cluster (00:12:48, 00:20:00, 00:46:53) vs same stock baseline: FP16 1.79×, BF16 1.73–1.74×, TF32 1.74–1.75×, FP32 control 1.00–1.01× (15.64–15.75 vs 15.61 = +0.2–0.9%, flat).
- Latest boot (three runs): FP16 1.83–1.84×, BF16 1.78×, TF32 1.78–1.80×; FP32 control 16.11–16.19 (+3.2–3.7%), i.e. a small uplift on the control too in this boot. Tensor gains remain far above it; the earlier cluster's control is flat.
- Excluded 00:45:17: all rows dropped, FP32 control 7.61 vs 15.61 (background GPU load); excluded from ratios, file kept in gist.
- Excluded 00:45:17: GPU Power Limit Set to 41%, GPU Temp. Limit Set to 65.
- Power/clock caveat: MSI Afterburner was running (process started 01/02/2027 00:56:40). After the benchmark `nvidia-smi` reported Current/Requested PL 260.00 W vs Default 240.00 W, idle graphics 1770 MHz, memory 7201 MHz, default max graphics 2100 MHz / memory 7001 MHz. Afterburner's stored profile for this subsystem (`VEN_10DE&DEV_2488&SUBSYS_15017377`) contains `PowerLimit=108`, `CoreClkBoost=100000`, `MemClkBoost=800000`; a second profile (`...SUBSYS_150A7377`) has `PowerLimit=109`, boosts 0, `FanSpeed=100`. Which profile/offsets were active during each run, and the stock boot's PL/clocks, were not captured → **unverified**; these are not claimed as factory-default-clock results. Both sides ran with the same background apps; FP32 control is the guard.
- vs discussion #234 (same GPU): it reports PyTorch 40→72 TFLOPS (1.80×) and CLPeak FP16 43.3→88.1, BF16 43.3→90.5, "TF16" 21.8→46. Here PyTorch 44.13→80.95 (1.83×): 91.9% of #234's FP16 peak, 88.8% of BF16, 87.1% of "TF16" (I read #234's "TF16" as TF32; CLPeak has no TF16 row), and +12.4% over #234's unlocked PyTorch figure. Different tools (PyTorch vs CLPeak), so not a like-for-like peak comparison.

### 限制条件与相关记录 / Limitations and related reports

- Untested/unverified: Linux + `diag-unlock.py`; CLPeak/other benchmarks; TPC/SM count unlock (not requested/attempted; 23/24 TPC confirmed); S3 sleep (intentionally avoided, untested); exact active Afterburner profile/clocks and stock-boot PL/clocks; cause of VBIOS `.d5` vs `.d6`; no-key/30 s timeout abort and armed-marker 5 s auto-run; display port/VRR specifics; long-term stability beyond tested boots.
- Working settings here: pure UEFI (CSM off), Secure Boot OFF, ReBAR ON in BIOS, driver 621.47 legacy, MBR/FAT32 USB with `ga102` assets, unarmed confirm via Enter, Quadro override default ON, single GPU, no `tx-select-bdf.txt`.
- Related:
  - Discussion #234 — same Colorful `10de:2488` card (X99/Xeon, Win10, driver 621.14, v2.1.11, VBIOS d5); CLPeak/PyTorch/TensorCore numbers above.
  - #494 (closed) — RTX 3070 `10de:2484`, B760M, Win11 26H2, reports 78.15 TFLOPS FP16.
  - #492 (closed) — ssdiag freeze on GA104; this report uses the 0.9.14 fix build.
  - #164 (open) GA104/3070 relock; #384 (open) TPC unlock request; #169 (open) TPC floorsweep diagnostics; #232 (closed) Dell OEM 16 GB 3070.
- What this report adds: A/B with same-boot `loader.log` + `ssdiag` + benchmark on AM4/B550 + Win11 25H2 + driver 621.47 using v2.3.0-rc7 (newer stack than #234), a reproducible PyTorch script with raw result files, an FP32 control with one excluded run disclosed, explicit power-limit/OC caveats, and a documented tolerated scrubber `ETimeout` in an otherwise successful rc7 transaction.

