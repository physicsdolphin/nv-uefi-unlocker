Adding a Linux data point alongside #503 and #407. The useful comparison here is that the CUDA scheduler actually assigned blocks to 80 distinct SMs on this board. I’ve included a standalone test for others to check their own results.

### Tool version and implementation

Local Linux build based on [JustAResearcher/gpu-unlock-ada at cdeff40](https://github.com/JustAResearcher/gpu-unlock-ada/commit/cdeff40e57c578897fe3a76cb39ee7815321b07d), module version 1.1.1, with local changes. The commit identifies the base checkout only. Credit to [physicsdolphin/nv-uefi-unlocker](https://github.com/physicsdolphin/nv-uefi-unlocker) for the related Ada work. The local build combines tensor rate and two-TPC topology changes in a Linux pre-driver module. Please classify this as independent hardware evidence, separate from release validation for either project.

### GPU and platform

- Gigabyte GeForce RTX 4080 16 GB, AD103, PCI `10de:2704`, subsystem `1458:40cc`, VBIOS `95.03.1E.40.1D`, power limit 340 W
- ASUS TUF GAMING X570-PLUS (WI-FI), BIOS 5021, Secure Boot disabled
- Ubuntu 26.04.1 LTS, Linux 7.0.0-56-generic, NVIDIA 620.70.10
- PyTorch 2.14.0+cu130, Triton 3.8.0

### Procedure and EFI execution result

No upstream EFI transaction was tested here. After Linux startup I checked CUDA's SM count, sampled hardware SM IDs with 81,920 one-warp blocks, and compared FP16/BF16 GEMMs against FP64 references. A separate 1,800-second FP16 4096³ workload checked for nonfinite results. I completed that run but didn't retain its terminal summary or iteration count. A snapshot during load showed 97% utilization, 67.15 °C and 311.98 W.

### In-OS verification

CUDA reported 80 SMs and the scheduling sample observed **all 80 IDs (0–79)** twice. The nominal RTX 4080 count is 76. The local RM check reported all nine selectors at full rate. The 2048³ numerical tests passed with relative Frobenius errors of 0.000207418 (FP16) and 0.00165844 (BF16). No NVIDIA Xids or GPU disconnect messages were found in the current boot's kernel journal. ID coverage shows scheduling, while the numerical checks cover the GPU as a whole. They cannot certify each SM individually.

### Raw evidence

<details><summary>Sanitized kernel and verifier excerpts, plus journal counts</summary>

```text
gpu_unlock: ovr-race RESULT=RACE-OK
device: NVIDIA GeForce RTX 4080, SMs=80
PASS smid coverage: 80 SMs (0..79), 81920 blocks
PASS RM SM rates: all 9 selectors 0 (full)
PASS float16 2048 matmul: rel_frob_error=0.000207418
PASS bfloat16 2048 matmul: rel_frob_error=0.00165844
BENCH fp16 8192 matmul: median_ms=6.181 TFLOPS=177.88
PASS Stage 2 runtime checks
1702 kernel lines 0 Xids 0 GPU disconnects
```

The 177.88 figure is from a separate short FP16-only check with two warmups and 50 measurements. The PASS line belongs to that follow-up verification, not the original soak.

</details>

### Performance comparison

Absolute results only. No same-card stock measurements were retained. Each column uses 8192³ PyTorch GEMM, 20 warmups, then three groups of 50 CUDA event timings. Throughput uses 2N³ divided by the median of group medians. Clocks were not controlled. The standalone repeat below also checked a 128×128 output sample against FP64.

| Mode | First run TFLOP/s | Standalone repeat TFLOP/s | Repeat group medians (ms) | Sample relative error |
|---|---:|---:|---|---:|
| FP16 | 169.17 | 164.02 | 6.841, 6.703, 6.498 | 2.05e-4 |
| BF16 | 178.27 | 181.84 | 5.994, 6.047, 6.053 | 1.65e-3 |
| TF32 allowed | 87.71 | 84.76 | 12.500, 12.971, 13.275 | 2.94e-4 |
| FP32 | 35.18 | 33.24 | 32.891, 33.548, 33.074 | 1.61e-6 |

### Limitations and related reports

Single card and boot. Both reports describe this same sample. No speedup claim, sleep/resume testing or long-term reliability claim. The code below reproduces the runtime checks and benchmark on an already running GPU. It omits the module-specific RM query and makes no firmware or driver changes.

<details><summary>Standalone validation code — validate_gpu.py</summary>

Save as `validate_gpu.py` and run `python3 validate_gpu.py` with one visible NVIDIA GPU supporting BF16 and the PyTorch/Triton versions above. Optional sustained load via `--soak-seconds 1800`. I tested this copy including a two-second smoke test (1,827 FP16 GEMMs). The longer run used the local verifier.

```python
# validate_gpu.py — run on one visible NVIDIA GPU with PyTorch and Triton
import argparse
import statistics
import time
import torch
import triton
import triton.language as tl

@triton.jit
def sample_ids(out):
    sm = tl.inline_asm_elementwise("mov.u32 $0, %smid;", "=r", [],
                                   dtype=tl.int32, is_pure=True, pack=1)
    tl.store(out + tl.program_id(0), sm)

def check():
    props = torch.cuda.get_device_properties(0)
    count = props.multi_processor_count
    ids = torch.empty(count * 1024, device="cuda", dtype=torch.int32)
    sample_ids[(ids.numel(),)](ids, num_warps=1)
    seen = sorted(set(ids.tolist()))
    print(props.name, "CUDA SMs", count, "distinct", len(seen), "IDs", seen)
    if len(seen) != count:
        raise RuntimeError("Incomplete scheduling sample. Repeat before diagnosing.")
    for dtype, limit in [(torch.float16, 0.002), (torch.bfloat16, 0.01)]:
        a, b = [(torch.randn(2048, 2048) * 0.05).to(dtype).cuda() for _ in range(2)]
        ref = (a.double() @ b.double()).float()
        err = ((a @ b).float() - ref).norm() / ref.norm()
        print(dtype, "relative Frobenius error", err.item())
        if not err.item() <= limit:
            raise RuntimeError("Numerical check failed")

def bench(mode, dtype):
    torch.backends.cuda.matmul.allow_tf32 = mode == "TF32"
    n = 8192
    a, b = [torch.randn(n, n, device="cuda", dtype=dtype) for _ in range(2)]
    c = torch.empty_like(a)
    for _ in range(20):
        torch.mm(a, b, out=c)
    torch.cuda.synchronize()
    times = []
    for _ in range(3):
        events = [torch.cuda.Event(enable_timing=True) for _ in range(51)]
        events[0].record()
        for event in events[1:]:
            torch.mm(a, b, out=c)
            event.record()
        torch.cuda.synchronize()
        times.append(statistics.median(x.elapsed_time(y)
                     for x, y in zip(events, events[1:])))
    if not torch.isfinite(c).all():
        raise RuntimeError("Nonfinite GEMM output")
    ref = a[:128].double() @ b[:, :128].double()
    err = (c[:128, :128].double() - ref).norm() / ref.norm()
    print(mode, "ms", times, "TFLOPS", 2*n**3 / statistics.median(times) / 1e9,
          "sample relative error", err.item())

def soak(seconds):
    a, b = [torch.randn(4096, 4096, device="cuda", dtype=torch.float16)
            for _ in range(2)]
    end = time.monotonic() + seconds
    runs = 0
    while time.monotonic() < end:
        if not torch.isfinite(a @ b).all():
            raise RuntimeError("Nonfinite soak output")
        runs += 1
    print("Completed", runs, "FP16 GEMMs in", seconds, "seconds")

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--soak-seconds", type=int, default=0)
    args = parser.parse_args()
    torch.manual_seed(4080)
    check()
    torch.manual_seed(4080)
    mm = torch.backends.cuda.matmul
    mm.allow_fp16_reduced_precision_reduction = False
    mm.allow_bf16_reduced_precision_reduction = False
    mm.allow_fp16_accumulation = False
    for mode, dtype in [("FP16", torch.float16), ("BF16", torch.bfloat16),
                        ("TF32", torch.float32), ("FP32", torch.float32)]:
        bench(mode, dtype)
    if args.soak_seconds > 0:
        soak(args.soak_seconds)
```

</details>
