### 工具版本 / Tool version

nv-uefi-unlocker-v2.3.0-rc6

### 问题组件 / Affected component

EFI 执行 / EFI execution

### 实际与预期行为 / Actual and expected behavior

Summary
Running nv-uefi-unlocker v2.3.0-rc6 (also reproduced on rc5) in pure UEFI mode bypasses the Windows secure PCI restriction, successfully runs detach/claim -> AUTH-SCAN -> SCRUB -> FWSEC -> booter -> selectors, but consistently fails at the TPC-EDIT preflight stage with ETpcEdit.

Key problem:

TPC-EDIT: DIE unknown (die_id=0x000) 0 GPC x 0 TPC = 0 TPC / 0 SM full-die
Required PLM gates are reported as closed (open_bit=false)
FEAT_PLM 0x00409650 = 0xbadf5040 [PRIV_VIOLATION]
Transaction then unwinds, restores stock signature, and performs emergency FLR.
Although SS0/SS1 selectors were written and read back during the transaction, and rc6 additionally wrote the Quadro override, the final TPC-EDIT stage failed, so the unlock transaction did not complete.

Key loader.log excerpts (v2.3.0-rc6)
SAMPLE: GPU 10de:2717 @ 0000:01:00.0
SAMPLE PMC_BOOT_0 chip-id = 0x193000a1 [ok]
SAMPLE FB_SIZE_MIB 0x1183a4 = 0x00003ff8 [ok]
SAMPLE SEC2_CPUCTL 0x840100 = 0xbadf5620 [BADF_VARIANT]
SAMPLE TU10x FEAT_PLM 0x409650 = 0xbadf5040 [PRIV_VIOLATION]
SAMPLE TU10x FEAT_SS0 0x409664 = 0xbadf5040 [PRIV_VIOLATION]
SAMPLE TU10x FEAT_READOUT 0x409668 = 0xbadf5040 [PRIV_VIOLATION]

TX: device 10de:2717 -> asset family 'ad102'
TX: V67 present - unlock mode ...
TX: Quadro override enabled ...
TX: detach+claim ok
TX: fwsec ok (WPR2 verified)
TX: booter fired
POST-BOOT: FEAT_PLM=0xffffffff SS0=0x60204042 SS1=0x6
POST-BOOT: FACTORY FEAT_READOUT_1=0x00410080
TX: SELECTOR RESULT: SS0=0x88888888 SS1=0x8
TX: SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x00100282) READOUT_0 0x823814=0x00000233->0x00000300

TPC-EDIT: DIE unknown (die_id=0x000) 0 GPC x 0 TPC = 0 TPC / 0 SM full-die
TPC-EDIT: PLAN auto=none ... changed=false
TPC-EDIT: active_tpcs=0->0 active_sms=0->0
TPC-EDIT: CHECK FAILED preflight: recognised TPC die (PMC_BOOT_0), BAR ready, required PLM gates open, FUSE_CTRL IDLE+CMD=0, FUSE_WDATA=0 (Preflight)

TPC-EDIT: GATE_KEEP_OPEN FEAT_PLM addr=0x00409650 value=0xbadf5040 open_bit=false
TPC-EDIT: GATE_KEEP_OPEN DEBUGCTRL_PLM addr=0x000210e0 value=0xbadf5040 open_bit=false
TPC-EDIT: GATE_KEEP_OPEN XVE_B_PLM addr=0x00088ab4 value=0xffffff8f open_bit=false
TPC-EDIT: GATE_KEEP_OPEN XP3G_PLM0 addr=0x0008e1b0 value=0xffffff8f open_bit=false
TPC-EDIT: GATE_KEEP_OPEN FLOORSWEEP_PLM addr=0x000210dc value=0xbadf5040 open_bit=false
TPC-EDIT: GATE_KEEP_OPEN PMGR_E5C8_PLM addr=0x0000e5c4 value=0xffffffcf open_bit=false
TPC-EDIT: GATE_KEEP_OPEN PMGR_E2B0_PLM addr=0x0000e2b0 value=0xffffffcc open_bit=false
TPC-EDIT: GATE_KEEP_OPEN PMGR_E2B4_PLM addr=0x0000e2b4 value=0xffffffcf open_bit=false

TX: stock signature restored (TPC-EDIT failure unwind)
TX: transaction failed: ETpcEdit - NOT retrying this session
FLR: VERIFIED ...
TX: emergency FLR readback VERIFIED

HANDOFF-OUT:
ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff ...
| tu10x: plm=0xbadf5040 ss0=0xbadf5040 ss1=0xbadf5040 readout=0xbadf5040
| tu10x:unlock=false
ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true

Windows-side context (ssdiag v0.9.13)
Before switching to the EFI loader, ssdiag-x86_64-windows-0.9.13 refused the probe with REFUSED because:

SDEV table (ACPI) = PRESENT

VBS status (kernel readback) = unverified (registry value absent)

This happens even though Get-CimInstance -Namespace root\Microsoft\Windows\DeviceGuard -ClassName Win32_DeviceGuard returns VirtualizationBasedSecurityStatus = 0.

This is just background context. The primary issue is the EFI-side TPC-EDIT preflight failure above, since EFI runs before Windows/VBS.

Question
Is this expected for AD102 Laptop (10de:2717) on this MSI platform, or is die_id=0x000 plus PLM gates open_bit=false an unsupported/misdetected die mapping or a platform-level PLM lock?

Full loader.log and ssdiag output are attached.

[loader.log](https://github.com/user-attachments/files/36993522/loader.log)

### 运行环境 / Environment

Environment
Laptop / Board: MSI Raider GE78 HX 14VIG (MS-17S1)
BIOS: E17S1IMS.713 (06/22/2026)
OS: Windows 11 26H2 build 26300.10251
CPU: Intel Core i9-14900HX
GPU: NVIDIA GeForce RTX 4090 Laptop GPU
PCI ID: 10de:2717
Subsystem: 14261462
BDF: 0000:01:00.0
VBIOS: 95.03.3e.00.0a
Driver: 32.0.16.1742 (617.42)
GPU family detected by loader: ad10x (Ada), asset family ad102
PMC_BOOT_0 chip-id = 0x193000a1
FB_SIZE_MIB = 0x00003ff8
Platform security state:
Secure Boot: OFF
HVCI: OFF
VBS via WMI: Win32_DeviceGuard.VirtualizationBasedSecurityStatus = 0
VBS registry readback: absent / unverified
ACPI SDEV table: PRESENT

### 复现步骤 / Reproduction steps

1. Prepared a pure-UEFI boot medium with nv-uefi-unlocker v2.3.0-rc6 and the AD102 assets:
   booter_load_ad102.bin, fwimage_ad102.bin, fwsignature_ad102.bin,
   gsp_boot_ad102.bin, gsp_boot_desc_ad102.bin, scrubber_ad10x.bin,
   v67-ad102-four-plm.bin, and tx.ini (present and honored).
2. No armed marker: \i_know_what_i_am_doing.txt was absent; confirmed manually with Space.
   No \tx-select-bdf.txt, no preload arm, no \tx-no-quadro.txt (rc6 Quadro override default ON).
3. Platform: MSI Raider GE78 HX 14VIG (MS-17S1), BIOS E17S1IMS.713, CSM off / pure UEFI.
   Secure Boot OFF, HVCI OFF, VBS WMI VirtualizationBasedSecurityStatus = 0.
   Booted the EFI loader from USB (Boot0001 \EFI\BOOT\BOOTX64.EFI) into Windows chainload path.
4. Loader enumerated internal GPU 0000:01:00.0 (10de:2717), detected asset family 'ad102',
   loaded v67-ad102-four-plm.bin in unlock mode, and executed transaction phases:
   detach+claim -> AUTH-SCAN -> SCRUB -> FWSEC -> booter -> selectors.
5. Transaction stopped at TPC-EDIT preflight and failed with ETpcEdit; reproduced identically on
   both v2.3.0-rc5 and v2.3.0-rc6.

Last completed phase:
Completed successfully: detach+claim, AUTH-SCAN, SCRUB, FWSEC (WPR2 verified),
booter fired, and selector writes (SS0=0x88888888, SS1=0x8; rc6 also wrote Quadro override
0x823808=0x03900888, READOUT_0 0x823814=0x00000233->0x00000300).
Failed at: TPC-EDIT preflight with:
  DIE unknown (die_id=0x000) 0 GPC x 0 TPC = 0 TPC / 0 SM full-die
  FEAT_PLM 0x00409650 = 0xbadf5040 [PRIV_VIOLATION] / open_bit=false
  multiple GATE_KEEP_OPEN ... open_bit=false
  CHECK FAILED preflight: recognised TPC die (PMC_BOOT_0), BAR ready,
  required PLM gates open, FUSE_CTRL IDLE+CMD=0, FUSE_WDATA=0 (Preflight)
Core/TPC unlock phase was NOT reached/completed.

State after recovery, if known:
- Tool restored stock signature after TPC-EDIT failure unwind:
  "TX: stock signature restored (TPC-EDIT failure unwind)"
  "TX: transaction failed: ETpcEdit - NOT retrying this session"
- Emergency FLR executed and verified:
  FLR: VERIFIED cmd=0x0003 devsta=0x0000 (pending=false) gfw_boot=0x1 wpr2=0x1ffffe00/0x0
  post-FLR PMCSR=0x0008 state=D0
- Bridge BME restored after failure FLR.
- Native GOP recovery succeeded (2560x1600) and console rebound.
- Chainloaded Windows Boot Manager successfully; system booted back into Windows normally.
- HANDOFF-OUT shows: canary=cleared(0x00000000/0x00000000), tu10x:unlock=false;
  transaction did not persist any unlock (SS/Quadro writes were volatile and followed by FLR).
- Note: display mode at boot (hybrid vs dGPU-direct/MUX) was not explicitly confirmed.

### 原始日志与证据 / Raw logs and evidence

[loader.log](https://github.com/user-attachments/files/36993552/loader.log)

[ssaig.txt](https://github.com/user-attachments/files/36993577/ssaig.txt)

### 系统侧诊断 / In-OS diagnostics

_No response_

### 已尝试措施与相关记录 / Attempts and related reports

_No response_