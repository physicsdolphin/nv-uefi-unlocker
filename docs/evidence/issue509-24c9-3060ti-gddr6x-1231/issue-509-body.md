# Issue #509: ASUS RTX 3060 Ti GDDR6X (GA104) – Successful EFI unlock and Tensor Core benchmark

- Author: @regitfez
- Created: 2026-12-31T13:07:05Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/509
- State: OPEN
- Labels: `documentation`, `report`, `ampere`, `desktop`
- Archived: 2027-01-01

## Original body

### 工具版本 / Tool version

nv-uefi-unlocker v2.2.1

### GPU 与平台 / GPU and platform

GPU: ASUS DUAL-RTX3060TI-O8GD6X
GPU architecture: NVIDIA Ampere GA104
PCI ID: 10DE:24C9
Subsystem ID: 1043:88AE
VRAM: 8GB GDDR6X
CPU: AMD Ryzen 5 5600X
Motherboard: MSI MAG B550M Bazooka (MS-7C95)
RAM: 32GB DDR4-3200
OS: Windows 11 26H2 (Build 26300.10251)
NVIDIA driver: 621.47 (32.0.16.2147)
Secure Boot: Enabled
Boot mode: UEFI



### 操作过程 / Procedure

Used the v2.2.1 release with generated GA102-family assets.

Asset generation:
make-usbroot.ps1 -Family 30

Transaction mode: TX
Family: GA102 asset route (Ampere GA10x)
Boot method: UEFI USB via MSI F11 boot menu.
Secure Boot remained enabled; the EFI image was enrolled through BIOS Key Management.

Manual confirmation was used (Space).
No VBIOS flashing, GPU overclocking or undervolting.

### EFI 执行结果 / EFI execution result

Successful transaction.

GPU detected: 10DE:24C9 at 0000:2B:00.0.

FWSEC: WPR2 verified.
Booter: payload execution verified.
Selectors:
SS0 = 0x88888888
SS1 = 0x8

FLR completed and PCI state restored.
Post-FLR selectors survived.
Post-GOP verification reported unlock intact.

FEAT_PLM = 0xFFFFFFFF
FEAT_READOUT_1 = 0x00000000
WPR2 = 0x1FFFFE00 / 0x0

Final result:
transaction complete, all DMA released, bridge BME restored.

### 系统内验证 / In-OS verification

Windows booted normally after EFI execution.

NVIDIA driver 621.47 loaded successfully.
GPU detected normally by nvidia-smi.
No Code 12 or Code 43 observed.

GPU: RTX 3060 Ti
Memory: 8192 MiB
Display: Active
CUDA: 12.6
PyTorch: 2.14.1+cu126

No separate ssdiag register readback performed.

### 原始证据 / Raw evidence

Full loader.log available.
nvidia-smi output available.
PyTorch benchmark output available.

### 性能对比 / Performance comparison

Benchmark: tensor_baseline.py
Matrix: 8192 x 8192
PyTorch: 2.14.1+cu126
CUDA: 12.6

BEFORE UNLOCK (single run):

FP16 (FP32 accumulation): 37.42 TFLOPS
BF16 (FP32 accumulation): 37.09 TFLOPS
TF32:                     18.45 TFLOPS
Ordinary FP32:            12.87 TFLOPS

AFTER UNLOCK (three runs):

Run 1:
FP16: 65.09
BF16: 63.31
TF32: 32.43
FP32: 12.89

Run 2:
FP16: 64.11
BF16: 63.99
TF32: 32.75
FP32: 12.95

Run 3:
FP16: 64.65
BF16: 63.20
TF32: 32.46
FP32: 12.90

POST-UNLOCK AVERAGE:

FP16: 64.62 TFLOPS (+72.7%)
BF16: 63.50 TFLOPS (+71.1%)
TF32: 32.55 TFLOPS (+76.4%)
FP32: 12.91 TFLOPS (+0.3%)

Stock GPU clocks and 100% power limit.
No overclocking or undervolting.

Post-unlock benchmark runs were performed during the same boot
as the successful EFI transaction.

### 限制条件与相关记录 / Limitations and related reports

Three successful post-unlock benchmark runs completed.

The unlock is applied through the UEFI boot process and is not
a permanent VBIOS modification.

In-OS register readback has not been independently performed.
Performance results are based on PyTorch/cuBLAS measurements.

[loader.log](https://github.com/user-attachments/files/37053390/loader.log)

[tensorpy.txt](https://github.com/user-attachments/files/37053393/tensorpy.txt)

[nvidia-smi.txt](https://github.com/user-attachments/files/37053394/nvidia-smi.txt)
