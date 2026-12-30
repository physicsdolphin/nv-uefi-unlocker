### 工具版本 / Tool version

Loader v2.3.0-rc5 (tx build), ssdiag 0.9.12

### GPU 与平台 / GPU and platform

**Summary:** the RECONF-cut `GPC0.TPC0` on an RTX 5000 Ada Laptop (AD103) was re-enabled, 76 -> 78 SM / 9,984 shaders. The first two runs reached 78 SM but crashed within about three minutes. The third, with runtime D3 off and the race done before sign-in, has run about 50 minutes including seven 3DMark runs with no driver errors. The GPU power limit was raised from 115 W to 174 W with mVolt+ in the same session.

- GPU: NVIDIA RTX 5000 Ada Generation Laptop GPU, AD103, `10de:2730`, SUBSYS `0C111028`, `PMC_BOOT_0=0x193000a1`, 16 GB GDDR6, hardware unmodified
- VBIOS: 95.03.2a.00.49
- Laptop: Dell Precision 5680, BIOS 1.29.0, i7-13700H
- OS: Windows 11 25H2 (26200.8875), driver 616.92, `EnableGpuFirmware` unset (LEGACY mode)
- Display: hybrid. The internal panel is on the Intel iGPU, the external monitor on the NVIDIA GPU
- Secure Boot off, HVCI clear, ReBAR enabled

Cuts on this card: `GPC0.TPC0` RECONF (recoverable), `GPC3.TPC0` OPT + DEFECTIVE (left alone). The full map is card 1 in #375.

### 操作过程 / Procedure

1. USB boot, `tx-ada-feat-only.txt`, with the `v67-ad102-feat-reconf-open` payload in place of the default `v67-ad102-four-plm.bin`. That is why the loader log has a payload provenance warning. `0x823804` and `0x8200d8` are left open and `OVR=0` at handoff.
2. `chain-target.txt` starts my own ACPI patch, which stops the laptop firmware from forcing the GPU into a low-power state. It is separate from this project. It then starts Windows.
3. In Windows, elevated: `ssdiag --ovr-race --sync-wpr --select 2730 --gpc 0 --ovr-mask 0x1`
4. Run 3 only, after sign-in: mVolt+ 0.50.12 to raise the power limit (see below)

| Run | Runtime D3 | When | External monitor | Result |
|---|---|---|---|---|
| 1, 13:26 | default (allowed) | after sign-in | connected, but taken over by Microsoft Basic Display | RACE-OK, 78 SM, compute correct. **TDR at 13:28:56** |
| 2, 13:37 | default (allowed) | after sign-in | unplugged | RACE-OK, 78 SM. **Bugcheck 0x10E** during the compute check |
| 3, 13:55 | `EnableRuntimePowerManagement=0` for that driver start | before sign-in, one-shot SYSTEM startup task | unplugged, connected later | RACE-OK, 78 SM, **no errors** |

The machine was rebooted, with the EFI stage repeated, before each new run.

### EFI 执行结果 / EFI execution result

Run 3 read-backs, from the attached loader log:

- `SEC2 MAILBOX0=0x67b00001`, `FEAT_PLM=0xffffffff`
- `SS0=0x88888888`, `SS1=0x8`, still set after the FLR
- Canary intact at handoff

This card had no rate limit to begin with (`FEAT_READOUT_1=0` before any write), so the TPC is the only gain.

### 系统内验证 / In-OS verification

Run 3, same boot:

- Before the race: `0x8200d8=0xffffffff`, `0x820a40=0x0`, `0x820c38=0x1`, `0x8205c8=0x0`
- After the race: `OVR=0x1`, `STATUS=0x0`, drop-to-lock margin 34.0 ms (46.6 ms in run 1)
- CUDA reports 78 SMs, and a test kernel ran on 78 distinct SM IDs
- GPU-Z 2.71.0: 9,984 shaders, 312 TMUs
- FP32, FP64, FP16, INT32 and tensor results are bit-identical to the reference recorded on this card at 76 SM
- Four minutes idle: no errors, GPU stayed in D0
- The external monitor was connected during the session, and the 3DMark runs used it. No errors

<img src="https://raw.githubusercontent.com/KenSoft/nv-uefi-unlocker/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/gpuz-78sm.png" width="420" alt="GPU-Z showing 9984 shaders and 312 TMUs">

**Power limit raised at the same time (mVolt+)**

The full chain works together in one boot: EFI unlock, ACPI patch, Windows, 78 SM, then mVolt+.

- With 78 SM already active, mVolt+ raised the GPU limit from 115 W (default) to **174 W** (hardware maximum 175 W), and the CPU+GPU budget from 145 W to 204 W
- The 78 SMs stayed active and there were no driver errors
- `nvidia-smi` reports a 174 W enforced limit. A 15-second compute load averaged 123 W and peaked at 155 W, with all results still correct
- All seven 3DMark runs below were made after this change

**The two crashes**

- **Run 1:** nvlddmkm event 13, `MMU NACK Errors` on GPC 1, TPC 0-3, SM 1 (driver numbering), then a TDR that recovered. It happened while a leftover Microsoft Basic Display output was being removed through the display API.
- **Run 2:** bugcheck `0x10E` (VIDEO_MEMORY_MANAGEMENT_INTERNAL), arg1 `0x2D`. The stack goes through `dxgmms2!VIDMM_GLOBAL::InitPagingProcessVaSpace` to `VIDMM_CPU_HOST_APERTURE::MapRange`. No nvlddmkm event was logged before it.

**Hypothesis, not proven:** in both failed runs the NVIDIA GPU no longer had an active display and runtime D3 was allowed. If it powered down while idle, the volatile override would be lost while the driver still expected 78 SMs. Run 3 changed two things at once (runtime D3 off, and the race before sign-in), and it is a single run, so I can't say which one mattered. #376 describes similar TDRs on a 4090 Laptop, so checking runtime D3 there may be worthwhile.

### 原始证据 / Raw evidence

- EFI: [loader log, run 3](https://github.com/KenSoft/nv-uefi-unlocker/blob/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/loader-redacted.log)
- Run 1: [race output](https://github.com/KenSoft/nv-uefi-unlocker/blob/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/run1-race-redacted.txt), [driver events](https://github.com/KenSoft/nv-uefi-unlocker/blob/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/run1-driver-events.txt)
- Run 2: [race output](https://github.com/KenSoft/nv-uefi-unlocker/blob/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/run2-race-redacted.txt)
- Run 3: [pre-check](https://github.com/KenSoft/nv-uefi-unlocker/blob/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/run3-precheck-redacted.txt), [race output](https://github.com/KenSoft/nv-uefi-unlocker/blob/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/run3-race-redacted.txt), [task log](https://github.com/KenSoft/nv-uefi-unlocker/blob/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/run3-startup-task-result.txt), [compute check](https://github.com/KenSoft/nv-uefi-unlocker/blob/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/run3-compute-check.txt), [startup script](https://github.com/KenSoft/nv-uefi-unlocker/blob/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/run3-startup-task.ps1), [mVolt+ log](https://github.com/KenSoft/nv-uefi-unlocker/blob/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/run3-mvolt-log.txt), [power under load](https://github.com/KenSoft/nv-uefi-unlocker/blob/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/run3-power-under-load.csv)

PnP instance IDs, drive serials and partition GUIDs are redacted. The startup script is specific to this card's cut, so please don't run it on another card as is.

### 性能对比 / Performance comparison

3DMark, best run of each. The 78 SM runs are from the same boot as the read-backs above. The 76 SM runs are from 2026-12-20.

| | 76 SM | 78 SM | Change |
|---|---|---|---|
| Time Spy | 19,384 | **19,588** | +1.1% |
| Time Spy graphics | 20,576 | **20,749** | +0.8% |
| Speed Way | 5,777 | **5,819** | +0.7% |
| Average GPU clock under load, Time Spy / Speed Way | 1961 / 1891 MHz | 1926 / 1858 MHz | -1.8% / -1.8% |
| Memory clock | 2563 MHz | 2563 MHz | same |

The same mVolt+ profile was loaded for both sets, and the memory clock matches (overclocked, stock 2250 MHz). It is still **not** a fixed-clock A/B: the runs are nine days apart, and background load was not matched. The last two Time Spy runs differ by 0.6% on their own. The lower clock at 78 SM probably means the extra SMs share the same power limit.

<details><summary>All 78 SM runs in this boot</summary>

| Time | Test | Total | Graphics | CPU | NVIDIA App container and overlay |
|---|---|---|---|---|---|
| 14:07 | Time Spy | 18,698 | 19,888 | 13,964 | running |
| 14:10 | Speed Way | 5,788 | 5,788 | - | running |
| 14:16 | Time Spy | 18,994 | 20,058 | 14,606 | running |
| 14:22 | Time Spy | 19,019 | 20,053 | 14,720 | running |
| 14:30 | Time Spy | 19,494 | 20,619 | 14,894 | stopped |
| 14:38 | Time Spy | 19,588 | 20,749 | 14,873 | stopped |
| 14:41 | Speed Way | 5,819 | 5,819 | - | stopped |

From 14:19 a script also kept the Time Spy graphics tests on the P-cores.

</details>

<details><summary>3DMark screenshots</summary>

78 SM:

<img src="https://raw.githubusercontent.com/KenSoft/nv-uefi-unlocker/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/timespy-78sm-19588.png" width="800" alt="Time Spy 19588 at 78 SM">
<img src="https://raw.githubusercontent.com/KenSoft/nv-uefi-unlocker/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/speedway-78sm-5819.png" width="800" alt="Speed Way 5819 at 78 SM">

76 SM:

<img src="https://raw.githubusercontent.com/KenSoft/nv-uefi-unlocker/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/timespy-76sm-19384-dec20.png" width="800" alt="Time Spy 19384 at 76 SM">
<img src="https://raw.githubusercontent.com/KenSoft/nv-uefi-unlocker/b74d8e4f1244c86d4e7a316e07cf7ac4cf712df7/docs/evidence/ad103-2730-ovr-race-1229/speedway-76sm-5777-dec20.png" width="800" alt="Speed Way 5777 at 76 SM">

</details>

### 限制条件与相关记录 / Limitations and related reports

- Not verified: a long stress test, sleep and resume, a repeat of the run 3 recipe, and a full ssdiag dump at 78 SM
- The override is volatile. After a restart the card is back at 76 SM until both stages are repeated
- Related: #365 (RTX 4080 76 -> 78 SM, same die and method), #237, #369 (RTX 4050 Laptop), #376, #375
- What this adds: as far as I could find, the first `10de:2730` TPC result, plus two failed runs next to a clean one on the same laptop

The commands, log analysis and this write-up were done with Claude Code on my own machine. I ran 3DMark and took the screenshots.

