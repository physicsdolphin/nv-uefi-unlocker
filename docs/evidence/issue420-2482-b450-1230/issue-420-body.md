### 工具版本 / Tool version

v2.2.1 (read-only and TX builds)

### GPU 与平台 / GPU and platform

Thanks to the maintainers and contributors for the read-only build, detailed boot logs and compatibility reports. They helped me verify the display handoff on my Ryzen system. I hope these measurements are useful to other AM4 users.

- GeForce RTX 3070 Ti, GA104, 8 GiB, PCI 10de:2482, subsystem 1569:2482, VBIOS 94.04.65.00.b8. Card modification history unknown.
- Gigabyte B450 AORUS ELITE, BIOS F68a, AMD Ryzen 5 3600, 32 GiB RAM.
- Windows 11 24H2 build 26100.10251, NVIDIA 621.47, UEFI/GPT, Secure Boot off.

### 操作过程 / Procedure

1. Read-only USB boot via rEFInd. The loader detected CSM, enumerated one GPU and handed off to Windows.
2. The subsequent TX boot reported pure UEFI after I disabled CSM. The USB manifest listed make-usbroot.ps1, family ga102 and no markers. The loader recorded manual confirmation. I did not record the exact preparation command.

### EFI 执行结果 / EFI execution result

The TX run started with one 1024 × 768 GOP display. The loader reported matching selector values before and after the function-level reset. It verified a native 1920 × 1080 GOP display and rebound the console. Despite an empty pre-claim VGA subset, display verification completed. The loader reported DMA cleanup, restoration of bridge bus mastering and transfer to Windows Boot Manager.

### 系统内验证 / In-OS verification

Windows booted. NVIDIA System Management Interface detected the RTX 3070 Ti on driver 621.47. Windows reported ConfigManagerErrorCode 0. Persistence after driver initialization is not verified. I have no post-boot selector readback. The inventory check predates the TX run.

### 原始证据 / Raw evidence

Selected TX log excerpts. I omitted the full logs to keep device identifiers, firmware paths and system details private.

~~~text
PREFLIGHT: CSM not detected (pure UEFI boot)
POST-FLR: verified (selectors survive AON)
NATIVE-GOP: console rebound to the native GOP child
NATIVE-GOP: complete (display path verified)
FINAL: transaction complete, all DMA released, bridge BME restored
CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
~~~

### 性能对比 / Performance comparison

### CUDA GEMM after the TX boot

I recorded these results with cli-stressor-cuda-rs using 4096 × 4096 matrices after unloading the language model. The benchmark summary does not include accumulator type, duration or iteration count. No same-card locked baseline was recorded, so I cannot quantify the speedup.

| Precision | TFLOPS | GPU clock (MHz) | Power (W) | Temp (°C) | Validation failures |
|---|---:|---:|---:|---:|---:|
| FP16 | 81.80 | 1935 | 190 | 64.3 | 0 |
| BF16 | 84.74 | 1935 | 202 | 64.5 | 0 |
| TF32 | 40.20 | 1920 | 240 | 66.5 | 0 |
| FP32 control | 14.44 | 1695 | 265 | 69.8 | 0 |

Separate FP16 peak of 86.46 TFLOPS.

### Ollama 0.40.24

CUDA, Flash Attention enabled, q8_0 KV cache.

| Model | CPU / GPU split | VRAM used (MiB) | Prefill (tokens/s) | Decode (tokens/s) |
|---|---:|---:|---:|---:|
| gpt-oss:20b | 56% / 44% | 7510 | 4009.8 (cached) | 26.41 |
| gemma4:26b-a4b-it-qat | 67% / 33% | 7713 | 713.4 | 28.54 |

Prompt lengths and cache reuse for Gemma are unknown. The cached GPT prefill figure cannot be compared directly to an uncached run. Ollama settings also changed. No game FPS measurements were taken.

### 限制条件与相关记录 / Limitations and related reports

This adds an AMD B450 observation alongside the Intel B860 report #194. That report used another card and a different benchmark. Only one TX boot was tested here. The two boots used different CSM settings, so they cannot isolate the effect of CSM. Repeatability, sleep/resume and long-term stability remain untested.

Is the empty pre-claim VGA subset expected on AM4 when native GOP verification succeeds?
