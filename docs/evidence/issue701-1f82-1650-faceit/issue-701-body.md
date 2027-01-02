### 工具版本 / Tool version

NVUU v2.3.0-rc8 (pre-release, January 2, 2027).  Windows 10 Pro 22H2.  Route B preparation script: make-secureboot-cert-safe.ps1 (local modification: suppressed PFX password output only; signing and EFI preparation logic unchanged).  Native pe-sbat 0.1.0.

### GPU 与平台 / GPU and platform

GPU: NVIDIA GeForce GTX 1650 TU117 A1
PCI ID: 10DE:1F82
Subsystem ID: 1F8210DE
VRAM: 4 GB GDDR6 Micron
VBIOS: 90.17.4d.00.1e

CPU: Intel Core i5-11400F
Motherboard: Gigabyte H510M K V2
BIOS: F5b
OS: Windows 10 Pro 22H2 (Build 19045)
NVIDIA driver: 537.58

Boot mode: UEFI
Secure Boot: Enabled
TPM: 2.0, enabled and ready
HVCI: Disabled

GPU topology: 2 GPC × 4 TPC × 2 SM = 16 SM full-die baseline.

### 操作过程 / Procedure

Used the NVUU v2.3.0-rc8 release archive and prepared the USB using make-usbroot.ps1.

Configuration:
- GPU family: TU11x
- tx.ini:
  tpc_unlock = all-off
  chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
  chain_target_disk = 86e674ef-1c36-44d6-a752-6b654d05536c

Used Secure Boot Route B:
- Generated a local MOK certificate.
- Patched the second-stage EFI loader with SBAT.
- Signed grubx64.efi with the generated MOK certificate.
- Used Ubuntu shim and MokManager.
- Enrolled MOK.der through MokManager.
- Booted the USB in UEFI mode with Secure Boot enabled.

After enrollment, the USB bootloader successfully launched Windows.

### EFI 执行结果 / EFI execution result

The EFI loader successfully executed the TU117 TPC unlock.

loader.log reported:
- Full-die baseline: 8 TPC / 16 SM.
- Active TPCs changed from 7 to 8.
- Active SMs changed from 14 to 16.
- TPC edit result: OK.
- TU11X Gen3 unlock remained intact after console rebuild.

Secure Boot Route B successfully loaded after MOK enrollment. No Verification failed (0x1A) error appeared on subsequent boots.

### 系统内验证 / In-OS verification

Windows booted successfully with Secure Boot enabled.

GPU-Z reports 1024 shaders instead of the stock 896.

ssdiag v0.9.16 --select 1F82 reported:

GPU 1 RTD3: EnableRuntimePowerManagement = 0 (suppressed)
POWER: RTD3 policy = 0 (suppressed)
CANARY_A/B = 0x0164c0de/0x0165cafe -> intact

[PASS] TU11x Gen3 policy
[PASS] TPC reverse shadow:
active_tpcs=8 active_sms=16

VERDICT [turing]: UNLOCKED

Secure Boot verification:
Confirm-SecureBootUEFI = True

FACEIT Anti-Cheat testing:
- Booting through NVUU Route B: FACEIT reports "Failed to validate boot device" when connecting the account.
- Booting directly through Windows Boot Manager: the error disappears, but the GPU returns to 896 shaders.

TPM 2.0 is enabled and ready.

### 原始证据 / Raw evidence

Available evidence:
- Complete NVUU loader.log from the successful unlock.
- ssdiag v0.9.16 output confirming 8 active TPCs and 16 active SMs.
- GPU-Z screenshot showing 1024 shaders.
- Secure Boot status output (True).
- EFI file SHA256 hashes.
- MOK enrollment completed successfully.

Full logs can be attached separately.

No additional experiments have been performed specifically for this report.

### 性能对比 / Performance comparison

A BoosterX benchmark was performed:

Before unlock: 1751 points.
After unlock: 1886 points.
Difference: +135 points (+7.71%).

The user also observed a slight FPS improvement in CS2.

This was a simple benchmark, not a controlled performance evaluation. Detailed clock, temperature and power measurements were not recorded.

### 限制条件与相关记录 / Limitations and related reports

Important compatibility limitation:

Although NVUU Route B successfully retains the GTX 1650 unlock with Secure Boot enabled, FACEIT Anti-Cheat rejects the modified boot chain with "Failed to validate boot device".

Direct Windows Boot Manager boot passes the FACEIT check, but the GPU unlock is lost.

I would like to know whether there is a supported way to retain the TU117 unlock while preserving a boot chain accepted by FACEIT TPM attestation.

FACEIT compatibility is not confirmed by this report. This report documents one tested hardware configuration only.

[loader-public.log](https://github.com/user-attachments/files/37102690/loader-public.log)

[shim-log.txt](https://github.com/user-attachments/files/37102693/shim-log.txt)

[ssdiag-public.txt](https://github.com/user-attachments/files/37102694/ssdiag-public.txt)
