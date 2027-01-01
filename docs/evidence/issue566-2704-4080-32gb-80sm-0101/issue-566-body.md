### 工具版本 / Tool version

v2.3.0-rc7 official release (nv-uefi-unlocker-v2.3.0-rc7.zip sha256: 679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f); Windows ssdiag-x86_64-windows-0.9.14-fix492-522.exe (sha256: c368c9840c3efbd0934ded741851d37b3221c35286faf144b02ca2bfdf10fb30); Linux diag-unlock.py from v2.3.0-rc7 release. No modifications to loader/EFI/payload binaries; custom OS automation wrappers used for startup OVR race on Ubuntu (systemd) and Windows (Task Scheduler).

### GPU 与平台 / GPU and platform

- GPU model, PCI ID, VRAM, modifications: Hardware-modded 32 GB NVIDIA GeForce RTX 4080 (AD103 A1, PMC_BOOT_0=0x193000a1, PCI 10de:2704, SUBSYS 10de:1795, BDF 0000:01:00.0). Clamshell 16x 2 GB Micron GDDR6X = 32,760 MiB on 256-bit bus (716.8 GB/s). Stock power limit fixed at 320.00 W (min 150 W / default 320 W / max 320 W).
- VBIOS: 95.03.33.40.5E (signed 32 GB modded VBIOS)
- CPU, board, BIOS: AMD Ryzen 7 7800X3D (8C/16T, Raphael iGPU 1002:164e present at 0d:00.0) / ASUSTeK PRIME B650M-K / BIOS 3042 (09/30/2024) / 32 GB DDR5-6000 (2x16 GB)
- Dual-OS & drivers:
  - Ubuntu 24.04.4 LTS (kernel 7.0.0-42-generic, CONFIG_IO_STRICT_DEVMEM not set), NVIDIA UNIX Open Kernel Module 595.99.02 (GSP firmware active), RTD3 disabled (NVreg_DynamicPowerManagement=0x00 + udev power/control=on)
  - Windows 11 64-bit, NVIDIA 610.88 WHQL (32.0.16.1088)
- Display connections: dGPU display output (4K monitor connected to RTX 4080); single dGPU desktop (Ryzen iGPU present but unused for primary display).
- Boot entry, Secure Boot, CSM, ReBAR: Pure UEFI (CSM off), Secure Boot OFF, ReBAR ON (BAR1 16,384 MiB, live_idx=14/14). Dedicated 1 GiB internal FAT32 partition on Disk 0 (Samsung 990 PRO, nvme0n1p3, label NVUNLOCK) registered as UEFI Boot0001 -> chainloads Boot0002 (rEFInd 0.13.2) -> Ubuntu 24.04 or Windows 11 (Windows SSD Disk 1 / 970 EVO Plus untouched).

(Attach redacted diag-inventory.txt from github-report-bundle/ below if desired.)

### 操作过程 / Procedure

Summary: Tested stock pre-unlock fuse topology -> built official v2.3.0-rc7 Ada usbroot -> deployed to internal FAT32 partition (nvme0n1p3) -> verified dual-OS boot with UEFI three-gate unlock (FEAT_PLM + XVE_PLM + RECONFIG_PLM) and per-OS OVR sandwich race (76 -> 80 SM).

1. Asset generation (Ubuntu 24.04):
   - Built with official v2.3.0-rc7 `make-usbroot.sh` for family `ad102` using local driver `595.99.02` (`fw_source.route=badge`), producing default `v67-ad102-four-plm.bin` (sha256 `4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994`) and `BOOTX64.EFI` (sha256 `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`).
   - Copied `usbroot/` contents to dedicated 1 GiB FAT32 partition `nvme0n1p3` (`NVUNLOCK`) with `tx.ini` containing `i_know_what_i_am_doing = 3`.
   - Registered UEFI entry `Boot0001* NVUnlock` (`\EFI\BOOT\BOOTX64.EFI`), set `BootOrder: 0001,0002,0000,0006` so NVUnlock runs first and chainloads rEFInd (`Boot0002`).

2. Windows 11 runs (driver 610.88 WHQL):
   - Run W1 (interactive): Ran `ssdiag-x86_64-windows-0.9.14-fix492-522.exe --ovr-race --sync-wpr --select 10de:2704` (default `T_gsp+90ms` drop / `WPR1-lock+1ms` restore) -> verified with GPU-Z and `cuda_sm_probe.py --verify`.
   - Run W2 (automated startup): Registered Task Scheduler `AtStartup` (`NT AUTHORITY\SYSTEM`, highest privileges) wrapper (`auto-ovr.ps1`) running the same `ssdiag` command before user logon (moving from `AtLogOn` eliminated a transient DWM/60Hz stutter caused by PnP disable/enable colliding with desktop startup).

3. Ubuntu 24.04 runs (kernel 7.0.0-42-generic, driver 595.99.02 Open):
   - Held `nvidia` module from early udev autoload (`99-nvidia-ovr-hold.conf`), ran `diag-unlock.py --bdf 0000:01:00.0 --ovr-race --sync-wpr --trigger-cmd "modprobe -C /dev/null nvidia ..."` in a `Before=display-manager.service` systemd oneshot service (`nv-ovr-boot.service`). Disabled pre-existing `gpu_unlock` DKMS module before final runs.
   - Run L1 (2027-01-01 14:43, default `--drop-ms 335`): `T_gsp` at `+1093.557ms`, drop at `+1428.567ms`, `WPR1 LOCK` at `+1616.297ms` (`T_gsp+522.740ms`, `drop->lock margin 187.741ms`). Tool printed `RESULT=RACE-OK`, but dropping 187.7 ms early caused NVRM `Xid 109` (`CTX SWITCH TIMEOUT`), GDM failed to start, and CUDA saw only 76 SM.
   - Runs L2–L6 (2027-01-01 14:47, 15:08, 15:20, 17:37, 17:45 — calibrated `--drop-ms 505 --restore-ms 1`): 5/5 consecutive boots (both cold boots and warm reboots) succeeded cleanly with GDM desktop, 0 Xids, and 80/80 SM active.
   - Note on Run L6 (current boot): Added post-driver-load `nvidia-smi -pm 1`, `-pl 320`, `-lgc 0,2460` at the end of `nv-ovr-boot.sh` for LLM steady-state clock capping.

### EFI 执行结果 / EFI execution result

- Loader v2.3.0-rc7 (built 2026-12-30 17:47:17 +08:00, `v67-ad102-four-plm.bin`, `fnv1a32=0x88990799`) completes all phases cleanly on ASUS PRIME B650M-K (BIOS 3042, pure UEFI, CSM not detected) and chainloads rEFInd (`Boot0002 -> \EFI\refind\refind_x64.efi`).
- Warm reboot observation: Plain OS warm reboot (`sudo reboot` / Windows Restart) on this board cleanly resets WPR2 and OVR so the UEFI transaction replays and leaves all three Ada gates open without requiring a full AC power cycle.
- Key verbatim `loader.log` read-backs (full file attached):
  - `SAMPLE`: `GPU 10de:2704 @ 0000:01:00.0`, `PMC_BOOT_0=0x193000a1`, `FEAT_READOUT_0=0x00000233`, `FEAT_READOUT_1=0x00410080`
  - `POST-BOOT`: `Ada gates FEAT_PLM=0xffffffff XVE_PLM(0x88ff4)=0xffffffff RECONFIG_PLM(0x8200d8)=0xffffffff`
  - `SELECTOR RESULT`: `SS0=0x88888888 SS1=0x8`, `QUADRO 0x823808=0x03900888 (was 0x01100080) READOUT_0 0x823814=0x00000233->0x00000300`
  - `POST-FLR`: `WPR2=0x1ffffe00/0x0`, `ss0=0x88888888 ss1=0x8`, `QUADRO ovr=0x03900888 readout0=0x00000300`, `verified (selectors survive AON)`
  - `POST-GOP`: `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 CANARY=intact(0x0164c0de/0x0165cafe)` and `Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff`
  - `FINAL`: `transaction complete, all DMA released, bridge BME restored`
  - `HANDOFF-OUT`: `ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`, `pmcsr=0x0008 dstate=D0`

### 系统内验证 / In-OS verification

**Pre-unlock stock TPC topology (diag-unlock.py read-only scan):**
- Active: 38/40 TPC = 76/80 SM (AD103: 7 GPC `6/6/6/4/6/6/6`).
- Cuts: 0 `[OFF]` (OPT), 0 `[DEF]` / `DISABLE_CP`, **2 plain `[REC]` (`GPC0.TPC0`, `GPC1.TPC0`)**.
- Both `RECONF` cuts are cleanly recoverable to full-die 40/40 TPC = 80/80 SM (10,240 CUDA).

**Windows 11 (driver 610.88 WHQL) — Verified 80/80 SM:**
- `ssdiag 0.9.14 --ovr-race --sync-wpr`:
  - Run W1: `T_gsp +968.232ms`, drop `T_gsp+90.005ms`, `WPR1 LOCK +1078.732ms` (**drop->lock margin 20.500ms**), restore `+1.005ms` -> `RESULT=RACE-OK`, `problem=0`.
  - Run W2 (`AtStartup` SYSTEM task): `T_gsp +1151.701ms`, drop `T_gsp+90.005ms`, `WPR1 LOCK +1263.205ms` (**drop->lock margin 21.504ms**), restore `+1.005ms` -> `RESULT=RACE-OK`, `problem=0`.
- GPU-Z 2.61.0 (screenshot attached): `10240 Unified` Shaders (stock 9728), `112 / 320` ROPs/TMUs (stock 112/304), Texture Fillrate `801.6 GTexel/s`, `32768 MB GDDR6X`, `256 bit / 716.8 GB/s`, `PCIe x16 4.0 @ x16 4.0`, `ReBAR Enabled`.
- `cuda_sm_probe.py --verify` (6 launches: 1 warmup + 5 verified runs, 4096 blocks x 128 threads): `driver_sms: 80`, `resource.count: 80`, `dry_run_groups: 40`, all 6 runs `distinct: 80, missing: 0, migrated: 0, lane_errors: 0, verified: true`, `median_ms: 0.036864`, initial temp `33.0 C`.

**Ubuntu 24.04.4 LTS (kernel 7.0.0-42-generic, driver 595.99.02 Open) — Verified 80/80 SM:**
- Calibrated `--drop-ms 505 --restore-ms 1` across 5 consecutive boots (L2–L6):
  - Observed `T_gsp -> WPR1 LOCK` interval across all 6 Linux boots: **521.1–529.6 ms** (tight ~8.5 ms spread; explains why default `--drop-ms 335` failed with `Xid 109`).
  - L2–L6 `drop->lock` margins: `21.000 ms`, `24.566 ms`, `18.906 ms`, `16.083 ms`, `21.095 ms` — **5/5 `RESULT=RACE-OK`**, GDM desktop loads cleanly, **0 NVRM Xid errors** in `journalctl -b -k`.
- PyTorch / CUDA (`torch 2.8.0+cu128`): `multi_processor_count = 80`, `L2_cache_size = 64 MB`, `total_memory = 32227 MB`, `power/control = on`.
- Custom Linux PTX Tensor Core probe (`mma.sync.aligned.m16n8k16.row.col.f32.f16.f16.f32` recording `%smid` + exact matrix check): **80/80 distinct SMs (`0..79`)**, 48–56 blocks/SM, **0 mismatches**.
- Post-unlock `diag-unlock.py --bdf 0000:01:00.0` full read-back (same boot L6, full `diag-unlocked-80sm.txt` attached):
  - `VERDICT: UNLOCKED (override values live)`
  - `[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000`
  - `QUADRO`: `0x0823808=0x03900888`, `READOUT_0 (0x0823814)=0x00000300`
  - `RECONFIG_PLM (0x008200d8)=0xffffffff (OPEN)`
  - `RECONF=[0x1, 0x1, 0, 0, 0, 0, 0]`, `OVR=[0x1, 0x1, 0, 0, 0, 0, 0]`, `cuts: 0 fuse/OFF, 0 RECONF, 0 DEF`
  - `GR_UNIT_TPC sum=40 (readable 7/7 GPCs) STATUS_OPT_TPC_GPC active=40/40 (MATCH)`
  - `[PASS] TPC scan: active=40/40 TPC = 80/80 SM (AD103; 7 GPC (6/6/6/4/6/6/6 TPC/GPC) x 2 SM)`
  - `[PASS] ReBAR: BAR1 base=0xf800000000 aperture=16384 MiB live_idx=14`
  - `CANARY_A/B = 0x0164c0de/0x01681c7c -> partial` (CANARY_A intact; CANARY_B rewritten during Linux GSP/devinit)

### 原始证据 / Raw evidence

<img width="904" height="1198" alt="gpuz-4080-80sm-32gb" src="https://github.com/user-attachments/assets/9e93bfc0-d600-40b0-98fb-724116b3d751" />

[cuda_sm_probe_verify.json](https://github.com/user-attachments/files/37077358/cuda_sm_probe_verify.json)
[diag-inventory.txt](https://github.com/user-attachments/files/37077357/diag-inventory.txt)
[diag-unlocked-80sm.txt](https://github.com/user-attachments/files/37077359/diag-unlocked-80sm.txt)
[loader.log](https://github.com/user-attachments/files/37077362/loader.log)
[nv-ovr-boot.log](https://github.com/user-attachments/files/37077364/nv-ovr-boot.log)
[nvuu-stick.json](https://github.com/user-attachments/files/37077363/nvuu-stick.json)
[windows-last-ovr.log](https://github.com/user-attachments/files/37077360/windows-last-ovr.log)

### 性能对比 / Performance comparison

**Important note:** Unlocked-only measurements on Ubuntu (same boot L6, 80 SM active, `nvidia-smi -pm 1 -pl 320 -lgc 0,2460`). No matched locked-state baseline A/B was recorded on this v2.3.0-rc7 build.

- Environment: Ubuntu 24.04.4 LTS, NVIDIA Open 595.99.02, PyTorch 2.8.0+cu128, dense square GEMM (`torch.mm` / `torch._scaled_mm`), CUDA events timing after warmup, 320 W VBIOS power limit, peak GPU core temp 48–52 C (manual case/cooler fan PWM=190 / ~2789 RPM).
- Reference stock RTX 4080 official dense theoretical peaks (76 SM @ 2505 MHz): FP32 48.7 / TF32 48.7 / FP16(FP32-acc) 97.5 / BF16(FP32-acc) 97.5 / FP16(FP16-acc) 194.9 / FP8(FP32-acc) 194.9 / FP8(FP16-acc) 389.9 TFLOPS.

| Precision (Dense GEMM) | 4096^3 Measured (TFLOPS) | 8192^3 Measured (TFLOPS) | Avg Clock / Power (8192^3) | Notes |
| --- | :---: | :---: | :---: | --- |
| FP32 (CUDA Core, no TF32) | 34.80 | 33.03 | 2218 MHz / 302.9 W | Expected ~70% Ada dual-issue efficiency |
| TF32 (FP32 acc) | 81.46 | 77.78 | 1997 MHz / 317.1 W | Exceeds stock 4080 ceiling (48.7) by 1.67x |
| FP16 (FP32 acc) | 169.51 | 146.78 | 1849 MHz / 298.2 W | Matches FP16(FP16-acc) at 4096^3 (169.51 vs 168.68) |
| FP16 (FP16 acc) | 168.68 | 160.93 | 2117 MHz / 286.2 W | Control path (unthrottled on stock) |
| BF16 (FP32 acc) | 177.13 | 173.06 | 2258 MHz / 299.8 W | Exceeds stock 4080 ceiling (97.5) by 1.82x (4096^3) |
| FP8 e4m3 (FP32 acc) | 297.05 | 276.54 | 1923 MHz / 320.1 W | Exceeds stock 4080 ceiling (194.9) by 1.52x |
| FP8 e4m3 (fast_accum) | 328.05 | 313.77 | 1959 MHz / 314.1 W | ~95%+ utilization at 320 W power-limited clock |

- VRAM copy bandwidth (512 MiB tensor copy, CUDA P2 state 10801 MHz): 602.8 GB/s (84.1% of 716.8 GB/s rated / 87.2% of P2 clock).

### 限制条件与相关记录 / Limitations and related reports

**What this report adds:**
1. First reported **hardware-modded 32 GB RTX 4080 (`10de:2704`, VBIOS `95.03.33.40.5E`)** achieving full-die **76 -> 80 SM (10,240 CUDA)** via OVR race alongside Tensor 2x unlock (previously #204 covered a 32 GB modded 4080 SUPER `2702` without OVR).
2. **Linux 595.99.02 Open + 32 GB VRAM timing data point:** `T_gsp -> WPR1 LOCK` consistently measures **521–530 ms** across 6 boots (vs ~355 ms assumed by default `--drop-ms 335`). Default `--drop-ms 335` triggered `Xid 109` / GDM failure; calibrating `--drop-ms 505 --restore-ms 1` produced **5/5 consecutive clean boots** (`16.1–24.6 ms` drop->lock margin, 0 Xids).
3. Verified dual-OS (Windows 11 + Ubuntu 24.04) unattended boot flow via internal non-ESP FAT32 partition + rEFInd, with warm-reboot persistence on ASUS PRIME B650M-K (BIOS 3042).

**Untested / Limitations:**
- No same-boot locked vs unlocked A/B benchmark on `v2.3.0-rc7`.
- S3 sleep / S4 hibernation intentionally untested (disabled per OVR caveat).
- Quadro OpenGL application benchmark not run (register read-back only).
- Long-duration (multi-hour) gaming stability untested; CUDA/Tensor stability verified via `cuda_sm_probe.py --verify`, custom PTX `mma.sync` 80-SM check, and repeated cuBLAS GEMM runs.

**Related reports:** #204 (32 GB modded 4080S `2702`), #407 (4080 `2704` 76->78 SM), #503 (Colorful 4080 `2704` 76->80 SM), #527 (MSI 4080 SUPRIM `2704`), #551 (Gigabyte 4080 `2704` Linux 80 SM), D#358 & D#468 (4080 `2704` 76->80 SM).
