### 工具版本 / Tool version

v2.2.1, unmodified release. Windows ssdiag 0.8.24 in default diagnostic mode.

### GPU 与平台 / GPU and platform

Alienware m15 R4, BIOS 1.36.0, Core i7-10870H, Intel UHD Graphics and NVIDIA GeForce RTX 3080 Laptop GPU 8 GB (10de:24dc, subsystem 0a9a:1028, PCI 01:00.0). Windows 11 25H2 build 26200.9974, NVIDIA driver 621.47, UEFI with Secure Boot off.

### 操作过程 / Procedure

I reused the GA102 files from my desktop report #346, built with `make-usbroot.ps1 -Family localhost -Out <staging> -Work <inputs> -NoInstallPrompt`. I copied the nine files to a separate FAT32 data partition on the laptop’s internal NVMe drive and verified their SHA-256 hashes. F12 initially did not list the partition. I added an EFI file entry in Dell setup. The loader used V67 unlock mode with no optional markers.

I measured the locked baseline after a normal Windows boot, then restarted through the internal loader and repeated the same test.

### EFI 执行结果 / EFI execution result

One target (24dc), one attempted, zero skipped. The console was on another GPU, so the loader skipped the native GOP rebuild. HANDOFF-OUT showed FEAT_PLM=0xffffffff, SS0=0x88888888, SS1=0x8, intact canaries and D0. The loader handed control to Windows Boot Manager.

### 系统内验证 / In-OS verification

Windows loaded and detected the RTX 3080 on both boots. I ran ssdiag immediately before and after each benchmark. Both baseline checks returned NOT_UNLOCKED with cleared canaries. Both checks on the loader boot returned UNLOCKED with intact canaries, about six minutes after Windows started. The card was in D0 for all four checks. I did not use --reapply.

### 原始证据 / Raw evidence

[Alienware-m15-R4-24dc-loader-redacted.log](https://github.com/user-attachments/files/37093771/Alienware-m15-R4-24dc-loader-redacted.log)

EFI log from the unlocked benchmark boot, with device paths and disk identifiers redacted. Selected ssdiag lines and PyTorch output follow. The pre- and post-test readbacks matched within each boot.

**Normal boot**

```text
CANARY_A/B (loader-written)  = 0x00000000/0x00000000 -> cleared
  0x823xxx amp/ada/gb  SS0       0x0082381c= 0x00000000 [. . . . . . . .]
  0x823xxx amp/ada/gb  SS1       0x00823820= 0x00000000 [.]
VERDICT [ampere]: NOT_UNLOCKED

2.6.0+cu126
0 torch.bfloat16 41.21 TFLOPS
0 torch.float16 42.01 TFLOPS
```

**Internal EFI loader boot**

```text
CANARY_A/B (loader-written)  = 0x0164c0de/0x0165cafe -> intact
  0x823xxx amp/ada/gb  SS0       0x0082381c= 0x88888888 [0* 0* 0* 0* 0* 0* 0* 0*]
  0x823xxx amp/ada/gb  SS1       0x00823820= 0x00000008 [0*]
VERDICT [ampere]: UNLOCKED (override values live)

2.6.0+cu126
0 torch.bfloat16 64.63 TFLOPS
0 torch.float16 68.3 TFLOPS
```

### 性能对比 / Performance comparison

| Precision | Locked TFLOPS | Unlocked TFLOPS | Change |
|---|---:|---:|---:|
| FP16 | 42.01 | 68.30 | +62.6% |
| BF16 | 41.21 | 64.63 | +56.8% |

Same laptop, driver and benchmark script across both boots. PyTorch 2.6.0+cu126, random 8192 × 8192 input, `torch.mm(a, a, out=b)`, BF16 then FP16. Each precision had 12 warmups followed by 12 calls timed with CUDA events. FP16 reduced-precision reduction was disabled.

I sampled nvidia-smi at a requested 100 ms interval. These ranges cover samples reporting 100% GPU utilization across both precisions.

| Boot | Samples | SM clock (MHz) | Power (W) | GPU temp (°C) |
|---|---:|---:|---:|---:|
| Locked | 9 | 1695–1740 | 126.52–132.41 | 52.41–55.50 |
| Unlocked | 5 | 1350–1425 | 131.84–140.22 | 55.34–56.28 |

### 限制条件与相关记录 / Limitations and related reports

One short run per state on separate boots. Clocks and power varied, and the telemetry samples are sparse. The percentages describe this matrix multiplication benchmark only. Application performance, long-term stability, sleep and hibernation were not tested. The earlier desktop results in #346 are separate from this laptop comparison.