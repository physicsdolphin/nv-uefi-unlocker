### 工具版本 / Tool version

nv-uefi-unlocker v2.3.0-rc8; ssdiag v0.9.16 (Windows x86_64). Official release files, no source-code modifications. Local NVIDIA DriverStore firmware source (621.40). Tested 2027-01-01.

### GPU 与平台 / GPU and platform

- GPU: NVIDIA GeForce RTX 4080 Laptop GPU, AD104 A1, PCI ID 10DE:27E0, ASUS subsystem 1043:21ED, BDF 01:00.0.
- Platform: ASUS ROG Strix SCAR 18 G834JZ (board G834JZ), Intel Core i9-13980HX, 32 GiB DDR5-4800.
- System BIOS: G834JZ.334; GPU VBIOS: 95.04.3C.00.72. No VBIOS or system BIOS flash was performed.
- OS: Windows 11 26H2, build 26300.10251; NVIDIA driver 621.40 (32.0.16.2140), dated 2026-11-21. ssdiag reported EnableGpuFirmware unset (LEGACY mode).
- Display/MUX: dGPU-direct (Ultimate); internal panel active on the dGPU. Runtime D3 was allowed by the driver default; no RTD3 registry change was made for this test.
- Secure Boot: OFF before the test. CSM setting not verified.
- GPU memory: 12 GiB Samsung GDDR6, 192-bit. ReBAR enabled in GPU-Z.
- Stock topology: 5 GPCs, 29/30 TPCs, 58/60 SMs (7424/7680 CUDA cores).

### 操作过程 / Procedure

1. Ran ssdiag v0.9.16 inventory/dry-run. PCI 10DE:27E0 was identified as ad10x (Ada), within scope. An initial Windows probe failed to start the temporary driver service (Win32 1018); a later attempt worked, with the cause of the initial failure not established.
2. Prepared a FAT32 USB with the v2.3.0-rc8 release, using AD102-family assets (the project’s shared Ada path; the actual GPU is AD104), local NVIDIA DriverStore firmware, and the default payload. Preparation command: ` .\make-usbroot.ps1 -Family ad102 -UtilsSource local -NoInstallPrompt -NoMarkerPrompt `. The archive SHA-256 was 8DB401AF803B3CB2959B07609F132F9182CB1316F2FDF25B0FCD1A74F23AAF40. All 10 staged files (including tx.ini) matched their copies on the USB by SHA-256.
3. tx.ini contained `quadro = false` and `rebar = 0/0`. Used a one-time USB UEFI boot and manually confirmed the transaction; the loader chainloaded Windows. No automatic marker was used and no automatic boot-time replay was tested.
4. After the EFI transaction, checked the live SS/PLM state with ssdiag. GPC0 still had one RECONF-disabled TPC in the initial topology scan.
5. During the same boot, the project's Windows OVR test was run with `ssdiag-x86_64-windows-0.9.16.exe --ovr-race --sync-wpr --gpc 0 --select 27e0`. The three phases completed with matching read-backs, and the NVIDIA device was enabled again successfully. Opened GPU-Z to check the post-test shader count.
6. No clock or power tuning, firmware flash, or additional hardware changes were made.

### EFI 执行结果 / EFI execution result

UEFI transaction completed, and the OS loader handoff succeeded. POST-GOP read-back indicated open FEAT, XVE and RECONFIG PLMs and the SS override remained intact after GOP reconnect / console rebuild.

- FEAT_PLM = 0xffffffff
- SS0 = 0x88888888, SS1 = 0x8, READOUT_1 = 0x00000000
- XVE_PLM = 0xffffffff, RECONFIG_PLM = 0xffffffff
- FINAL: transaction complete, DMA released, bridge BME restored
- Windows chainloader reached StartImage

The subsequent Windows read-back below is separate confirmation that the EFI override survived the OS handoff. Completion of the EFI transaction alone is not being treated as proof of additional CUDA cores.

### 系统内验证 / In-OS verification

Windows booted successfully in dGPU-direct mode with the NVIDIA driver running and display output working.

**After UEFI, before the OVR test:** ssdiag reported the SS override live and the canary intact:
```text
[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000
VERDICT [ada]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
```
RECONFIG_PLM was OPEN. Stock topology scan: GPC0 had RECONF = 0x1 and STATUS = 0x1, with OVR = 0; GPC1–4 had no disabled TPCs. The diagnostic classified the cut as one RECONF TPC, not an OFF/fuse or protected defective TPC. 29/30 active TPCs = 58/60 SMs.

**After the GPC0 OVR test:** ssdiag returned RACE-OK, with final OVR = 0x1 and STATUS = 0x0. Device PnP status = 0x0180600a, problem = 0. The temporary probe driver service was removed on completion.

GPU-Z 2.60.0 subsequently displayed the RTX 4080 Laptop GPU with **7680 Unified shaders**, 80 ROPs / 240 TMUs, 12 GiB Samsung GDDR6, 192-bit bus and 432.0 GB/s bandwidth. The driver appeared to accept the device at the time of the screenshot; GPU-Z also showed CUDA, OpenCL and DirectCompute checked. The 7680 count corresponds to 60 SMs (128 CUDA cores/SM); no independent CUDA compute correctness or throughput test has been performed yet.

The raw register results and GPU-Z count establish different things: the SS/PLM override survived handoff, and the OVR test subsequently reported an additional active TPC. Neither result alone demonstrates application-level performance or long-term stability.

### 原始证据 / Raw evidence

Selected, redacted log excerpts (paths, PnP instance suffixes, disk GUIDs and unrelated hardware identifiers omitted).

**EFI loader:**
```text
POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000
POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff (gates intact after GOP reconnect)
POST-GOP: unlock intact after the console rebuild
FINAL: transaction complete, all DMA released, bridge BME restored
SELECTOR RESULT: transaction complete
CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
CHAIN-BOUNDARY: StartImage enter - control passes to the OS loader
```

**Initial Windows GPC scan and OVR result:**
```text
family=ada mode=ada-reconf RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
GPC    OPT_DIS     RECONF      CTRL        OVR         STATUS
0      00000000    00000001    00000000    00000000    00000001
1      00000000    00000000    00000000    00000000    00000000
2      00000000    00000000    00000000    00000000    00000000
3      00000000    00000000    00000000    00000000    00000000
4      00000000    00000000    00000000    00000000    00000000
5–11: STATUS=0x0000003f (outside the five-GPC AD104 topology)
PHASE 1 arm: GPC0 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK
[+2817.685ms] PHASE 2 drop (T_gsp+90.000ms): GPC0 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK
[+2855.202ms] WPR1 LOCK DETECTED: sync(0x1fa818)=0x08000880 (drop->lock margin 37.517ms)
[+2856.212ms] PHASE 3 restore (WPR1-lock+1.010ms): GPC0 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x194000a1 BAR0=86000000 OK
device PnP after trigger: status=0x0180600a problem=0
ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check Device Manager / nvidia-smi for driver acceptance)
driver service removed (remove-when-done)
```

The full unredacted loader.log / Windows logs and original GPU-Z screenshot are not attached in this initial report because they contain unrelated personal information. The report includes the relevant excerpts and the observed GPU-Z fields instead.

### 性能对比 / Performance comparison

No before/after performance benchmark has been run yet.

| Metric | Before OVR | After OVR |
|---|---:|---:|
| Active TPCs (topology/read-back) | 29/30 | 30/30 |
| SMs (inferred from shader count/topology) | 58 | 60 |
| CUDA cores / shaders | 7424 (calculated from stock topology) | 7680 (GPU-Z) |

This is a 3.45% increase in the reported shader count, not a measured performance gain. No Tensor/AI benchmark, gaming benchmark, thermal comparison, or power-normalized comparison is available. The SS override is a register read-back result, not proof of increased application-level Tensor throughput.

### 限制条件与相关记录 / Limitations and related reports

- One successful test on this specific AD104 10DE:27E0 / ASUS 1043:21ED laptop; not a general compatibility guarantee for all 4080 Laptop GPUs.
- Runtime-only OVR and EFI state. Persistence after shutdown/reboot, sleep/RTD3/MUX transitions, driver reload/reinitialization or automatic replay has not been verified. I did not test those transitions with the modified topology active.
- Long-duration stability, rendering artifacts, CUDA correctness, Tensor performance and benchmarks not yet verified. There is no claim that the originally disabled TPC is defect-free or that this state is suitable for daily use.
- Initially observed Win32 1018 starting the temporary probe driver; subsequent successful run does not establish the earlier error's cause.
- Related reports: #242 (another 27E0 laptop with handoff trouble), #252 (MSI laptop SS result), #396 (desktop AD104 OVR), and [discussion #307](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/307) (another ASUS laptop with 27E0 SS result).
- New contribution: this G834JZ configuration reached Windows with SS/PLM override intact, then recorded RACE-OK for its only RECONF-disabled TPC and GPU-Z reported 7680 shaders.
