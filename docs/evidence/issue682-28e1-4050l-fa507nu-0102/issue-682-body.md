### Summary

ASUS TUF Gaming A15 **FA507NU** (Ryzen 7 7735HS, BIOS `FA507NU.318`), RTX 4050 Laptop GPU **`10de:28e1`** (AD107, SUBSYS `14C31043`, VBIOS `95.07.24.00.3f`), Windows 11 26H2 `26300.10251`, driver `566.26` (legacy RM), MUX in **Ultimate / dGPU-direct**.

Official **v2.2.1 (stable)** USB unlock with the staged workflow (read-only → agitate-only → real TX): all three stages pass; in-OS `ssdiag 0.9.16` reads **`VERDICT [ada]: UNLOCKED (override values live)`** with canary intact.

Cross-boot GEMM 8192² A/B (PyTorch 2.11.0+cu128): FP16 23.59 → 37.93 TF (**1.61×**), BF16 23.73 → 38.51 (1.62×), TF32 11.83 → 20.20 (1.71×), FP8 e4m3 47.38 → 80.08 (1.69×), FP32 strict control 6.30–6.56 → 6.95 (1.06–1.10×).

Adds to the existing 28e1 / FA507NU records (#369, D#496): **v2.2.1 stable** (previous FA507NU records used rc5/rc7), **full raw loader.log for all three staged runs + same-boot ssdiag + bench JSON** (the earlier FA507NU reports had no raw attachments), and a FA507NU sample whose TPC topology is **1 RECONF + 1 protected DEF** (not the 2-RECONF shape of #369 / D#496), i.e. OVR ceiling 22 SM, not 24.

### Tool version

- `nv-uefi-unlocker v2.2.1` (stable release; zip SHA-256 `581fb4106a884c38f5a3b5049dab4aef88f32c3c396c35744068806eac19584e`), unmodified.
- `BOOTX64.EFI.2.2.1` SHA-256 `3aa2b2c36b2bcc51af8053718df68d5c696b4e7dcad472bd661d72e83deba976` (TX build);
  `BOOTX64.EFI.readonly.2.2.1` `f3d3c1d188ee1b7364423d88b5eee3331665fe0df9e7c5b24f12059f2b959573`;
  `v67-ad102-four-plm.bin` `44c36b2d6b3424e53e18f3e55db85c833655de071ce66ce42749588a4a7dc8cb`.
- `ssdiag-x86_64-windows-0.9.16.exe` SHA-256 `c1f7446339df1240cf57c5010715fffb1608b65be4996b5d1b447a79d5c2cb0e`.
- Layout built on the target: `make-usbroot.ps1 -NoMarkerPrompt -NoInstallPrompt` → localhost `10de:28e1 -> ad102`; fw from local DriverStore (badge mode, `32.0.15.6626`) + pinned `NVIDIA-kernel-module-source-610.43.03.tar.xz`.

### GPU and platform

```text
===== ssdiag inventory v0.9.16 (read-only; no admin, no driver) =====
OS:      Windows 11 26H2 build 26300.10251
CPU:     AMD Ryzen 7 7735HS with Radeon Graphics         (family 25 model 0x44 stepping 1, 8 cores / 16 threads)
BOARD:   ASUSTeK COMPUTER INC. ASUS TUF Gaming A15 FA507NU_FA507NU (board: ASUSTeK COMPUTER INC. FA507NU)
BIOS:    FA507NU.318 (01/21/2026)
CHASSIS: laptop/portable (SMBIOS chassis type 10)
RAM: 15610 MiB physical, 2 SMBIOS slots
RAM SLOT: DIMM 0 8192 MiB @ 4800 MT/s (Micron Technology MTC4C10163S1SC48BA1)
RAM SLOT: DIMM 0 8192 MiB @ 4800 MT/s (Micron Technology MTC4C10163S1SC48BA1)
DISK: #0 Micron_2400_MTFDKBA512QFM - 476.9 GiB  GUID=<redacted-guid>
DISK: #1 General USB Device - 14.6 GiB  MBR-SIG=<redacted>
PART: disk 0 @ 1 MiB size 100 MiB (no letter) FAT32 free 29 MiB / 96 MiB  part1 GUID=<redacted-guid>
PART: disk 0 @ 117 MiB size 475.8 GiB C: NTFS free 117.7 GiB / 475.8 GiB  part3 GUID=<redacted-guid>
PART: disk 0 @ 475.9 GiB size 986 MiB (no letter) NTFS free 114 MiB / 985 MiB  part4 GUID=<redacted-guid>
PART: disk 1 @ 0 MiB size 14.6 GiB D: FAT32 "SMARTBUY" free 14.5 GiB / 14.6 GiB  part1
GPU 1: NVIDIA GeForce RTX 4050 Laptop GPU
GPU 1 PCI: 10de:28e1 SUBSYS 14C31043 BDF 01:00.0
GPU 1 family: ad10x (Ada) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 95.07.24.00.3f (nvapi)
GPU 1 driver: 32.0.15.6626 (566.26), dated 11-24-2024; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed)
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->unspecified S4->D3 S5->D3; caps=0x00000019
===== end inventory =====
PLATFORM: vulnerable-driver blocklist = ON
PLATFORM: core isolation (HVCI)       = ON
PLATFORM: HVCI runtime (CodeIntegrity) = clear
PLATFORM: Secure Boot                 = OFF
PLATFORM: VBS status (kernel readback)  = unverified (registry value absent)
PLATFORM: Secure Launch (SystemGuard)   = not provisioned
PLATFORM: SDEV table (ACPI)             = absent
USB4: Usb4HostRouter Start = 3 (Manual); Usb4DeviceRouter Start = 3 (Manual); node USB4\ROOT_DEVICE_ROUTER&VID_1022&PID_162E
```

- Display mode: **Ultimate / dGPU-direct** (MUX `gpu_mux_mode=0`, `dgpu_disable=0`; display 1920×1080@144 on the NVIDIA adapter). Set without Armoury Crate/G-Helper through the ASUS ATKACPI device (`\\.\ATKACPI`, ioctl `0x0022240C`): `DEVS` `GPUMux` (`0x00090016`) = 0 with `GPUEco` (`0x00090020`) = 0; applied at the next reboot; read back `eco=0 mux=0` afterwards. Hybrid (Optimus) mode was **not** tested (FA507UV `28e0` #292 relocked in hybrid; we went straight to dGPU-direct).
- Power plan: only Modern Standby (S0ix) is available — S3/S4 unsupported by firmware; hibernation disabled; Fast Startup unavailable.
- Boot: UEFI (pure, CSM not detected), Secure Boot OFF (was already off, not changed), ReBAR 8192 MiB live (`size_idx 13`), PCIe Gen4 x8, VBS=2 + HVCI ON, SDEV absent.

### Procedure

1. **Ultimate (dGPU-direct)**: ATKACPI `GPUMux=0` → Restart → read back `eco=0 mux=0`. Baseline `ssdiag 0.9.16` taken in that boot (same boot as the unlock runs' reference).
2. **USB stick**: 16 GB FAT32; layout copied to the stick root (`EFI/BOOT/BOOTX64.EFI` + `.bin` assets). Boot via **Restart → Esc → one-time boot menu → "UEFI: General 5.00"** (Boot0007, added by firmware).
3. **Stage 0 — read-only** (`BOOTX64.EFI.readonly.2.2.1`, no `tx.ini`): no key → 30 s timeout → read-only sampling → chain to Windows.
4. **Stage 1 — agitate-only** (TX EFI + `tx.ini`: `chain_target = \EFI\Microsoft\Boot\bootmgfw.efi`, `agitate_only = true`): **Space** at CONFIRM.
5. **Stage 2 — real TX** (TX EFI + `tx.ini`: `chain_target` only): **Space** at CONFIRM.
6. After each run the stick's `loader.log` was copied off before the next run. `loader.log` for all three stages, `ssdiag` outputs and bench JSON are in the gist (Raw evidence).

### EFI execution result

**Stage 0 (read-only)** — `PREFLIGHT: CSM not detected (pure UEFI boot)`; `CONFIRM: timeout, proceeding (read-only default)`; `SAMPLE: GPU 10de:28e1 @ 0000:01:00.0`, `PMC_BOOT_0=0x197000a1`; **`SAMPLE FEAT sweep 0x823800-0x82382f+0x823b00: 13 ok / 0 badf / 0 all-ones / 0 read-errors`**; `FEAT 0x823804=0xffffff8f`, `0x82381c=0x76017140`, `0x823820=0x5`, `READOUT_1=0x00410080`, `WPR2_LO=0x1ffffe00`; `CHAIN-MEMMAP 83 descriptors, largest block 1333 MiB`; `CHAIN-BOOT: [0] Boot0000 Windows Boot Manager … identity match` → `LoadImage ok` → `CHAIN-BOUNDARY: StartImage enter`.

**Stage 1 (agitate-only, zero BAR0 writes)** — `TX-AGITATE: BEGIN stage=Full`; detach+claim ok (DisconnectController + EXCLUSIVE claim + COMMAND `0x0007`); `layout reads ok (frts=0x17fb00000)`; DMA allocs ok (booter/sig/meta/stock/boot/radix); bridge BME `0x0003→0x0007` (restored); `NATIVE-GOP: complete (display path verified)` (shadowed ROM 150016 B → decompress → LoadImage/StartImage → GOP driver → Supported/Start SUCCESS → verified GOP child 1920×1080); `TX-AGITATE: FINAL: surgery complete, all DMA released, bridge BME restored - ZERO BAR0 writes performed (contract)`; `SELECTOR RESULT: agitate-only control complete (zero GPU writes by contract)`; `HANDOFF-OUT: ss0=0x76017140 ss1=0x5 readout1=0x00410080 feat_plm=0xffffff8f wpr2_lo=0x1ffffe00 canary=cleared(0x0/0x0) pmcsr=0x0008 D0` — identical to entry; `CHAIN-BOUNDARY: StartImage enter`.

**Stage 2 (real TX)** — key read-backs:
```text
TX: BEGIN (phases: detach claim pre-flr scrub gfw layout fwsec booter verify selectors restore flr)
TX: detach+claim ok
SCRUB: handoff DONE - SEC2/GSP domains un-gated
FWSEC: WPR2 low=0x17fb000 high=0x17fbe00 expected_page=0x17fb00 end=0x17fc00000
FWSEC: WPR2 verified
TX: fwsec ok (WPR2 verified)
TX: booter sig fuse_ver=1 (payload_mode=true)
TX: WprMeta published (payload_mode=true)
BOOTER fire: sec-imem 0x100+0x7d00@dest0 dmem 0x7e00+0x6000 sig@0x10 meta=0x36c000 cpuctl=0x50
TX: booter fired
POST-BOOT: FEAT_PLM=0xffffffff SS0=0x76017140 SS1=0x5
POST-BOOT: SEC2 MAILBOX0=0x67b00001 WPR2_HI=0x17fbe00
TX: execution verified
selector write: SS0=0x88888888
selector write: SS1=0x8
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
TX: stock signature restored
PCIe FLR triggered
POST-FLR selectors: ss0=0x88888888 ss1=0x8
POST-FLR: verified (selectors survive AON)
CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok (armed after the last reset in the chain)
NATIVE-GOP: complete (display path verified)
POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0 CANARY=intact(0x0164c0de/0x0165cafe)
FINAL: transaction complete, all DMA released, bridge BME restored
SELECTOR RESULT: transaction complete
HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=intact(0x0164c0de/0x0165cafe) pmcsr=0x0008 dstate=D0 | ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
CHAIN-BOUNDARY: StartImage enter
```
No errors, no fallback, no staging retry; `TX-ASSET-CACHE: cleared 11 entries, 47078372 bytes`.

### In-OS verification

`ssdiag-x86_64-windows-0.9.16.exe` elevated, **same boot as Stage 2** (full output in gist `ssdiag-after-tx.utf8.txt`):
```text
[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000
CANARY_A/B (loader-written)  = 0x0164c0de/0x0165cafe -> intact
[PASS] TPC scan: active=10/12 TPC = 20/24 SM (AD107; 3 GPC x 4 TPC x 2 SM)
        STATUS=[0x00000031, 0x00000034, 0x00000030] OPT=[0,4,0] DEFECTIVE=[0,4,0] DISABLE_CP=[0,4,0]
        RECONF=[0x00000001, 0x00000000, 0x00000000] OVR=[0,0,0]
        GPC0: [REC][ON][ON][ON]  GPC1: [ON][ON][DEF][ON]  GPC2: [ON][ON][ON][ON]
[PASS] ReBAR: BAR1 base=0x7c00000000 aperture=8192 MiB live_idx=13
VERDICT [ada]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
```
Power: `card PMCSR = D0`, `root port 00:01.1 PMCSR = D0 -> rail intact`, RTD3 policy absent (driver default).

After a **normal reboot without the stick** (cross-boot A/B locked side): `VERDICT [ada]: NOT_UNLOCKED`, `FEAT_PLM=0xffffff8f SS0=0x00000000 SS1=0x00000000 READOUT_1=0x00410080`, `CANARY: cleared` — expected volatile relock.

TPC note: this FA507NU sample is **10/12 TPC (20 SM) with `RECONF=[1,0,0]` and `DEFECTIVE/DISABLE_CP=[0,4,0]` (GPC1.TPC2 protected DEF)** — different from #369 and D#496 (2 plain RECONF → 24 SM after OVR). Here the OVR candidate surface is 1 TPC (GPC0.TPC0) → ceiling 22 SM. **OVR was not attempted** (would need the v2.3.0-rc6+ 6-write payload that opens `RECONFIG_PLM` + `ssdiag --ovr-race`).

### Raw evidence

Gist (all files): https://gist.github.com/AlexPistolero/b91ee6a2a9a2890e552164123e0cf5a8

- `stage0-readonly-loader.log` (266 lines), `stage1-agitate-loader.log` (478 lines), `stage2-tx-loader.log` (639 lines) — full `loader.log` of each run
- `ssdiag-baseline-ultimate.utf8.txt` — full ssdiag 0.9.16 baseline in Ultimate (locked, `NOT_UNLOCKED`)
- `ssdiag-after-tx.utf8.txt` — full ssdiag 0.9.16 same-boot post-TX (`UNLOCKED`)
- `ssdiag-locked-ab.utf8.txt` — full ssdiag after normal reboot (`NOT_UNLOCKED`, locked side of the A/B)
- `compat-profile.json` — `tools/collect_compat.py` output for stage2 loader.log + ssdiag-after-tx
- `bench_gemm.py`, `bench-locked.json`, `bench-locked2.json`, `bench-unlocked.json` — benchmark script and results

No personal data in the logs (no hostname/username/serials; partition/disk GUIDs left as-is).

### Performance comparison

- Tool: `bench_gemm.py` (in the gist) — PyTorch **2.11.0+cu128** (CUDA runtime 12.8, driver 566.26 via CUDA minor-version compatibility), RTX 4050 Laptop, dGPU-direct, **N=8192 square GEMM**, 3 warm-up + 5 timed iterations, best of 5 (CUDA events). FP32 strict: `torch.backends.cuda.matmul.fp32_precision="ieee"`; TF32: `"tf32"`; FP8 e4m3: `torch._scaled_mm(..., out_dtype=bfloat16)`.
- Conditions: GPU power limit default **80 W** (nvidia-smi: default 80 W, max 140 W), SM 2550 MHz, 64–69 °C, P0; **cross-boot A/B** — unlocked side = the Stage-2 unlock boot; locked side = after a normal reboot (2 runs, `bench-locked` and `bench-locked2`); same script/machine.

| Precision | locked (TFLOPS) | unlocked (TFLOPS) | ratio |
|---|---|---|---|
| FP16 (FP32acc) | 23.59 / 23.95 | **37.93** | **1.61×** |
| BF16 (FP32acc) | 23.73 / 24.06 | **38.51** | **1.62×** |
| TF32 | 11.83 / 11.75 | **20.20** | **1.71×** |
| FP8 e4m3 | 47.38 / 47.48 | **80.08** | **1.69×** |
| FP32 strict (control) | 6.30 / 6.33 (6.56 best of 10) | 6.95 | 1.06–1.10× |

The FP32 control moved slightly (+6–10%), above the flat expectation; not attributed to the unlock (tensor-path-only model) — likely run-to-run/clock state on a single short measurement. Tensor paths are 1.61–1.71×. Power after the unlocked run 88.6 W vs 72–76 W locked (the unlocked card draws more until the 80 W cap).

### Limitations and related reports

- **Not verified**: OVR TPC unlock (needs rc6+ 6-write payload); hybrid/Optimus mode (all runs dGPU-direct); sleep/hibernate retention (S3/S4 unavailable on this firmware — S0ix only; not tested); soak/stability beyond the short GEMM runs; end-to-end application workloads; Secure Boot ON path (SB was already off and was not changed); newer drivers (566.26 is older than the 610–621 branch used in most records; GSP not used — legacy RM).
- **Single machine, single unlocked boot** (A/B is cross-boot: 2 locked runs, 1 unlocked run); GEMM microbenchmark only.
- **Related**: #369 (FA507NU 28e1, rc5 dual-gate payload + ssdiag 0.9.12 OVR 20→24 SM), D#496 (FA507NU 28e1, v2.3.0-rc7 unlock + OVR 20→24 SM, Keybench A/B), #570 (Lenovo LOQ 28e1, rc7, OVR 20→22 SM), #567 (4050 28a1 CachyOS rc7 + OVR), #555 (28a1 Linux OVR), #472 / #484 (28a1 OVR-race issues), #1 (28e1 early booter 0x89).
- **What this adds**: first **stable v2.2.1** full-chain record for 28e1/FA507NU with the staged read-only → agitate-only → TX evidence; complete raw `loader.log` ×3 + same-boot `ssdiag` + locked/unlocked bench JSON (previous FA507NU reports had no raw attachments); and a FA507NU sample with **1 RECONF + 1 protected DEF** (OVR ceiling 22 SM, not 24).
