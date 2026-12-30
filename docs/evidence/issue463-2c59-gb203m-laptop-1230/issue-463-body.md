### 工具版本 / Tool version

ssdiag 0.9.14 – Windows x64 nv-uefi-unlocker v2.3.0-rc7

### GPU 与平台 / GPU and platform

GPU: NVIDIA GeForce RTX 5080 Laptop GPU
GPU die: GB203M (GB203)
PCI Device ID: 10DE:2C59
Subsystem ID: 39C81043

Laptop: ASUS ROG Zephyrus G14 GA403WW
CPU: AMD Ryzen AI 9 HX 370
BIOS: GA403WW.312
VBIOS: 98.03.5c.00.86

OS: Windows 11 26H2, build 26300.10253
NVIDIA driver: 621.47

### 操作过程 / Procedure

Diagnostic-only submission.

Executed the Windows ssdiag 0.9.14 full diagnostic from an elevated PowerShell session.

No experimental TPC unlocking transaction or manual fuse modifications were attempted. No VBIOS modification was performed.

The diagnostic installed its temporary probe driver, which was reported as removed upon completion.

### EFI 执行结果 / EFI execution result

Not applicable as an unlocking transaction was not performed.

No successful EFI unlocking operation is claimed.

The final ssdiag diagnostic verdict was NOT_UNLOCKED.

### 系统内验证 / In-OS verification

GPU correctly identified as GB203M.

Topology:
- Full die: 7 GPCs, 42 TPCs, 84 SMs.
- Active GPCs: 6/7.
- Active TPCs: 30/42.
- Active SMs: 60/84.
- Six TPC0 positions reported OFF across the six active GPCs.
- One additional GPC is completely disabled.

The OPT_TPC_DEFECTIVE and DISABLE_CP registers returned unreadable values (badf5040).

Consequently, the six disabled TPC positions cannot currently be classified as healthy or defective.

Tensor fuse inspection:
- FUSE_SS_FMLA32 = 3.
- FUSE_SS_IMLA1/2/4 = 3.
- Other reported selectors include 0.
- The diagnostic notes that Blackwell selector 3 corresponds to approximately half throughput for the relevant operations.

Final verdict: NOT_UNLOCKED.

No CUDA runtime SM verification or performance benchmarks were performed.

### 原始证据 / Raw evidence

[ssdiag-results-redacted.txt](https://github.com/user-attachments/files/37018745/ssdiag-results-redacted.txt)


### 性能对比 / Performance comparison

Not measured. This submission contains hardware diagnostics only.

### 限制条件与相关记录 / Limitations and related reports

This is an additional GB203M laptop hardware sample.

The six TPC0 positions reported OFF across active GPCs are potentially interesting for further research, but cannot be classified as recoverable because the relevant defective/control masks are unreadable.

The completely disabled GPC also remains unclassified.

Blackwell unlocking is currently unsupported by the project's transaction mechanism.

No hardware modifications, performance claims or successful unlocks are being reported.

Related research: Issue #237 – Blackwell GPU topology and fuse investigations.