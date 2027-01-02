import json, sys, time, subprocess, os
import torch

STATE = sys.argv[1] if len(sys.argv) > 1 else "unknown"
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "results")
os.makedirs(OUT, exist_ok=True)

dev = torch.device("cuda")
print("torch", torch.__version__, "cuda", torch.version.cuda, "device", torch.cuda.get_device_name(0))


def bench(fn, warmup=3, iters=5):
    for _ in range(warmup):
        fn()
    torch.cuda.synchronize()
    ts = []
    for _ in range(iters):
        s = torch.cuda.Event(enable_timing=True)
        e = torch.cuda.Event(enable_timing=True)
        s.record()
        fn()
        e.record()
        torch.cuda.synchronize()
        ts.append(s.elapsed_time(e) / 1000.0)
    return min(ts), sorted(ts)[len(ts) // 2]


def tflops(n, t):
    return 2.0 * n * n * n / t / 1e12


res = {"state": STATE, "torch": torch.__version__, "cuda": torch.version.cuda,
       "device": torch.cuda.get_device_name(0), "tests": {}}

N = 8192
a16 = torch.randn(N, N, device=dev, dtype=torch.float16)
b16 = torch.randn(N, N, device=dev, dtype=torch.float16)
a32 = a16.float()
b32 = b16.float()
abf = a16.bfloat16()
bbf = b16.bfloat16()
a16acc = a16.clone()
b16acc = b16.clone()

cases = []

# FP16 (FP32 accumulate by default in cuBLAS hgemm)
cases.append(("fp16_fp32acc", "FP16 (FP32acc)", lambda: a16 @ b16))
# BF16 (FP32 accumulate)
cases.append(("bf16_fp32acc", "BF16 (FP32acc)", lambda: abf @ bbf))
# FP32 strict (allow_tf32 False)
def fp32_strict_run():
    try:
        torch.backends.cuda.matmul.fp32_precision = "ieee"
    except Exception:
        pass
    torch.backends.cuda.matmul.allow_tf32 = False
    return a32 @ b32

cases.append(("fp32_strict", "FP32 strict (FFMA control)", fp32_strict_run))

# TF32
def tf32_run():
    try:
        torch.backends.cuda.matmul.fp32_precision = "tf32"
    except Exception:
        pass
    torch.backends.cuda.matmul.allow_tf32 = True
    return a32 @ b32

try:
    torch.backends.cuda.matmul.fp32_precision = "tf32"
    print("fp32_precision =", torch.backends.cuda.matmul.fp32_precision)
except Exception as ex:
    print("fp32_precision unsupported:", ex)
cases.append(("tf32", "TF32", tf32_run))
try:
    torch.backends.cuda.matmul.fp32_precision = "ieee"
except Exception:
    pass
torch.backends.cuda.matmul.allow_tf32 = False

# FP8 e4m3 via _scaled_mm (Ada SM89)
fp8_ok = False
try:
    fa = a16.to(torch.float8_e4m3fn)
    fb = b16.t().contiguous().t().to(torch.float8_e4m3fn)  # column-major for _scaled_mm
    sa = torch.tensor(1.0, device=dev)
    sb = torch.tensor(1.0, device=dev)
    # probe signatures
    try:
        out = torch._scaled_mm(fa, fb, scale_a=sa, scale_b=sb, out_dtype=torch.bfloat16)
        sig = "kwargs"
    except TypeError:
        out = torch._scaled_mm(fa, fb, sa, sb, out_dtype=torch.bfloat16)
        sig = "positional"
    torch.cuda.synchronize()
    cases.append(("fp8_e4m3", "FP8 e4m3", lambda: torch._scaled_mm(fa, fb, scale_a=sa, scale_b=sb, out_dtype=torch.bfloat16) if sig == "kwargs" else torch._scaled_mm(fa, fb, sa, sb, out_dtype=torch.bfloat16)))
    fp8_ok = True
except Exception as ex:
    print("FP8 skipped:", repr(ex))

for key, label, fn in cases:
    try:
        tmin, tmed = bench(fn)
        tf = tflops(N, tmin)
        res["tests"][key] = {"label": label, "N": N, "best_s": round(tmin, 4), "median_s": round(tmed, 4), "tflops_best": round(tf, 2)}
        print(f"{label:28s} N={N}  best {tmin:.4f}s  {tf:8.2f} TFLOPS")
    except Exception as ex:
        res["tests"][key] = {"label": label, "error": repr(ex)}
        print(label, "ERROR", repr(ex))

# clock/power snapshot
try:
    smi = subprocess.run(["nvidia-smi", "--query-gpu=clocks.sm,clocks.mem,power.draw,temperature.gpu,pstate", "--format=csv,noheader"],
                         capture_output=True, text=True, timeout=15).stdout.strip()
    res["nvidia_smi_after"] = smi
    print("nvidia-smi after:", smi)
except Exception as ex:
    res["nvidia_smi_after"] = repr(ex)

path = os.path.join(OUT, f"bench-{STATE}.json")
with open(path, "w", encoding="utf-8") as f:
    json.dump(res, f, ensure_ascii=False, indent=1)
print("saved", path)
