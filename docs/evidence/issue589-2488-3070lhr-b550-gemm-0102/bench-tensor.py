# bench-tensor.py - matched GEMM workload to measure the SS unlock.
# Run the SAME script on two boots:
#   1) boot FROM the USB stick  -> unlocked state
#   2) boot WITHOUT the stick   -> stock state
# Compare the FP16/BF16/TF32 rows (expect ~2x unlocked); FP32 row is the
# CUDA-core control and should stay FLAT between the two runs.
#
# Usage:  python bench-tensor.py
import torch
import time

assert torch.cuda.is_available(), "CUDA not available in torch"
dev = "cuda"
N = 8192          # 8192x8192 @ 8192x8192  (FAQ-evidence size)
REPS = 15

print(f"GPU      : {torch.cuda.get_device_name(0)}")
print(f"Driver   : {torch.version.cuda} (torch {torch.__version__})")
print(f"Workload : matmul {N}x{N} @ {N}x{N}, median of {REPS}, CUDA-event timed")
print("-" * 64)

def bench(dtype, tf32=None):
    if tf32 is not None:
        torch.backends.cuda.matmul.allow_tf32 = tf32
    a = torch.randn(N, N, device=dev, dtype=dtype)
    b = torch.randn(N, N, device=dev, dtype=dtype)
    # warmup
    for _ in range(3):
        c = a @ b
    torch.cuda.synchronize()
    times = []
    for _ in range(REPS):
        s = torch.cuda.Event(enable_timing=True)
        e = torch.cuda.Event(enable_timing=True)
        s.record()
        c = a @ b
        e.record()
        torch.cuda.synchronize()
        times.append(s.elapsed_time(e))
    times.sort()
    med = times[REPS // 2]
    flops = 2.0 * N * N * N / (med / 1000.0) / 1e12
    del a, b, c
    torch.cuda.empty_cache()
    return med, flops

rows = [
    ("FP16 (tensor)", torch.float16, None),
    ("BF16 (tensor)", torch.bfloat16, None),
    ("TF32 (tensor)", torch.float32, True),
    ("FP32 (CUDA-core CONTROL)", torch.float32, False),
]

results = {}
for name, dt, tf32 in rows:
    med, tf = bench(dt, tf32)
    results[name] = (med, tf)
    print(f"{name:<28} {med:8.2f} ms   {tf:7.2f} TFLOPS")

print("-" * 64)
print("Compare across boots: FP16/BF16/TF32 should rise (~2x unlocked);")
print("FP32 CONTROL should stay flat (rules out clocks/power artifacts).")