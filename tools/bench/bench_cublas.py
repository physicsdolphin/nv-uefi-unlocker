#!/usr/bin/env python3
"""
bench_cublas.py - zero-dependency cuBLAS GEMM benchmark (FP16/BF16/TF32 + controls)

Directly calls CUDA runtime + cuBLAS (CUDA 12 or 13) via Python's built-in ctypes,
removing the need to install multi-gigabyte frameworks such as PyTorch just to verify
the FP32-accumulated Tensor Core unlock (SS0/SS1) on GeForce Turing/Ampere/Ada GPUs.

Searches for CUDA 12/13 libraries automatically across:
  - Explicit --cuda-dir / CUDA_LIB_DIR
  - Standard NVIDIA CUDA Toolkit paths (Windows & Linux)
  - Existing local installs (Ollama bundled cuda_v12/cuda_v13, Python site-packages torch/nvidia)
  - System PATH / LD_LIBRARY_PATH

Measures five 4096^3 (configurable) GEMM modes per selected GPU:
  1. fp16_fp32acc : FP16 inputs, FP32 accumulation  (GeForce half-rate -> ~1.5-2.0x unlocked)
  2. bf16_fp32acc : BF16 inputs, FP32 accumulation  (Ampere/Ada half-rate -> ~1.5-2.0x unlocked)
  3. tf32         : FP32 inputs, TF32 Tensor Cores  (Ampere/Ada half-rate -> ~1.5-2.0x unlocked)
  4. fp32_control : FP32 SIMT control               (unthrottled -> ~1.00x before/after)
  5. fp16_fp16acc : FP16 inputs, FP16 accumulation  (unthrottled -> ~1.00x before/after)

Every precision runs an analytical sanity check on the output matrix (C[0] vs the
exact power-of-2 reference n*(1/64)^2, pass threshold rel_err < 2%) and samples SM
clock, power draw, and GPU temperature from nvidia-smi during the measurement window.

Usage:
  python bench_cublas.py --tag stock --out bench_stock.json
  python bench_cublas.py --tag unlocked --out bench_unlocked.json
  python bench_cublas.py --compare bench_stock.json bench_unlocked.json
  python bench_cublas.py --gpu 0 --n 4096 --iters 80
  python bench_cublas.py --gpu 10de:2507 --n 4096 --iters 80
  python bench_cublas.py --gpu 04:00.0 --n 4096 --iters 80

SPDX-License-Identifier: GPL-2.0-only
"""
import argparse
import ctypes
import glob
import json
import os
import platform
import re
import statistics
import struct
import subprocess
import sys
import threading
import time

# Keep Windows os.add_dll_directory() handles alive for the process lifetime
# so GC never unregisters the CUDA DLL search directory.
_DLL_DIR_HANDLES = []

# CUDA data types (library_types.h)
CUDA_R_32F = 0
CUDA_R_16F = 2
CUDA_R_16BF = 14

# cuBLAS enums (cublas_api.h)
CUBLAS_OP_N = 0
CUBLAS_COMPUTE_16F = 64
CUBLAS_COMPUTE_32F = 68
CUBLAS_COMPUTE_32F_FAST_TF32 = 77
CUBLAS_GEMM_DEFAULT = -1
CUBLAS_GEMM_DEFAULT_TENSOR_OP = 99

CUDA_MEMCPY_HOST_TO_DEVICE = 1
CUDA_MEMCPY_DEVICE_TO_HOST = 2


def candidate_cuda_dirs(explicit_dir: str = ""):
    dirs = []
    if explicit_dir:
        dirs.append(explicit_dir)
    env_dir = os.environ.get("CUDA_LIB_DIR", "").strip()
    if env_dir:
        dirs.append(env_dir)

    is_win = platform.system() == "Windows"
    if is_win:
        localapp = os.environ.get("LOCALAPPDATA", "")
        progfiles = os.environ.get("ProgramFiles", r"C:\Program Files")
        # 1. Official NVIDIA CUDA Toolkit installations (newest first)
        for pat in (
            os.path.join(progfiles, "NVIDIA GPU Computing Toolkit", "CUDA", "v13.*", "bin"),
            os.path.join(progfiles, "NVIDIA GPU Computing Toolkit", "CUDA", "v12.*", "bin"),
        ):
            dirs.extend(sorted(glob.glob(pat), reverse=True))
        # 2. Ollama bundled CUDA libraries (very common on local AI boxes)
        if localapp:
            for sub in ("cuda_v12", "cuda_v13"):
                dirs.append(os.path.join(localapp, "Programs", "Ollama", "lib", "ollama", sub))
        # 3. Existing Python site-packages (nvidia/cublas/bin, torch/lib)
        for base in set(sys.path):
            if base and os.path.isdir(base):
                dirs.append(os.path.join(base, "torch", "lib"))
                dirs.append(os.path.join(base, "nvidia", "cublas", "bin"))
                dirs.append(os.path.join(base, "nvidia", "cuda_runtime", "bin"))
        # 4. PATH entries
        for p in os.environ.get("PATH", "").split(os.pathsep):
            if p and os.path.isdir(p):
                dirs.append(p)
    else:
        for d in (
            "/usr/local/cuda/lib64",
            "/usr/local/cuda-13/lib64",
            "/usr/local/cuda-12/lib64",
            "/usr/lib/x86_64-linux-gnu",
            "/usr/lib64",
            "/usr/lib",
            "/usr/local/lib/ollama/cuda_v12",
            "/usr/local/lib/ollama/cuda_v13",
            "/opt/cuda/lib64",
        ):
            dirs.append(d)
        for pat in (
            "/usr/local/cuda-13.*/lib64",
            "/usr/local/cuda-12.*/lib64",
        ):
            dirs.extend(sorted(glob.glob(pat), reverse=True))
        # Python site-packages (torch/lib, nvidia/cublas/lib, nvidia/cuda_runtime/lib)
        for base in dict.fromkeys(sys.path):
            if base and os.path.isdir(base):
                dirs.append(os.path.join(base, "torch", "lib"))
                dirs.append(os.path.join(base, "nvidia", "cublas", "lib"))
                dirs.append(os.path.join(base, "nvidia", "cuda_runtime", "lib"))
        for p in os.environ.get("LD_LIBRARY_PATH", "").split(os.pathsep):
            if p and os.path.isdir(p):
                dirs.append(p)

    # Deduplicate preserving order (realpath collapses symlinks consistently with Path.resolve())
    seen = set()
    uniq = []
    for d in dirs:
        if not os.path.isdir(d):
            continue
        norm = os.path.normcase(os.path.realpath(d))
        if norm not in seen:
            seen.add(norm)
            uniq.append(d)
    return uniq


def load_cuda_libs(explicit_dir: str = ""):
    is_win = platform.system() == "Windows"
    pairs = (
        [("cudart64_12.dll", "cublas64_12.dll", "12"), ("cudart64_13.dll", "cublas64_13.dll", "13")]
        if is_win
        else [("libcudart.so.12", "libcublas.so.12", "12"), ("libcudart.so.13", "libcublas.so.13", "13"), ("libcudart.so", "libcublas.so", "sys")]
    )

    dirs = candidate_cuda_dirs(explicit_dir)
    for rt_name, blas_name, ver in pairs:
        rt_path, blas_path, chosen_dir = None, None, None
        for d in dirs:
            cand_rt = os.path.join(d, rt_name)
            cand_blas = os.path.join(d, blas_name)
            if os.path.isfile(cand_rt) and os.path.isfile(cand_blas):
                rt_path, blas_path, chosen_dir = cand_rt, cand_blas, d
                break
        if rt_path and blas_path:
            if is_win and hasattr(os, "add_dll_directory"):
                _DLL_DIR_HANDLES.append(os.add_dll_directory(chosen_dir))
            cudart = ctypes.CDLL(rt_path)
            cublas = ctypes.CDLL(blas_path)
            return cudart, cublas, chosen_dir, ver

    # Fallback: try bare library names (Linux ld.so cache / Windows PATH)
    for rt_name, blas_name, ver in pairs:
        try:
            cudart = ctypes.CDLL(rt_name)
            cublas = ctypes.CDLL(blas_name)
            return cudart, cublas, "<system>", ver
        except OSError:
            continue

    raise RuntimeError(
        "Could not locate CUDA 12/13 runtime and cuBLAS libraries.\n"
        "Pass --cuda-dir <dir> pointing to a directory containing cudart64_12.dll + cublas64_12.dll "
        "(or libcudart.so.12 + libcublas.so.12 on Linux)."
    )


def float_to_fp16_bits(val: float) -> int:
    return struct.unpack("<H", struct.pack("<e", val))[0]


def float_to_bf16_bits(val: float) -> int:
    bits = struct.unpack("<I", struct.pack("<f", val))[0]
    return (bits >> 16) & 0xFFFF


def query_nvsmi_gpus():
    try:
        out = subprocess.check_output(
            [
                "nvidia-smi",
                "--query-gpu=index,name,pci.bus_id,pci.device_id,memory.total,driver_version",
                "--format=csv,noheader,nounits",
            ],
            text=True,
            timeout=10,
        ).strip()
    except Exception:
        return []
    gpus = []
    for line in out.splitlines():
        parts = [p.strip() for p in line.split(",")]
        if len(parts) < 6:
            continue
        raw_dev = parts[3].lower().replace("0x", "")
        # Convert 0x250710DE -> 10de:2507
        pci_id = f"{raw_dev[4:8]}:{raw_dev[0:4]}" if len(raw_dev) == 8 else parts[3]
        gpus.append({
            "smi_index": int(parts[0]),
            "name": parts[1],
            "bus_id": parts[2].upper(),
            "device_id": parts[3],
            "pci_id": pci_id,
            "vram_mib": int(parts[4]) if parts[4].isdigit() else 0,
            "driver": parts[5],
        })
    return gpus


def sample_clock_power(smi_idx: int):
    try:
        r = subprocess.run(
            [
                "nvidia-smi",
                f"--id={smi_idx}",
                "--query-gpu=clocks.sm,power.draw,temperature.gpu",
                "--format=csv,noheader,nounits",
            ],
            capture_output=True,
            text=True,
            timeout=5,
        )
        line = r.stdout.strip().splitlines()[0]
        parts = [x.strip() for x in line.split(",")]
        clk = int(parts[0]) if parts[0].isdigit() else 0
        try:
            pwr = float(parts[1])
        except ValueError:
            pwr = 0.0
        try:
            tmp = int(float(parts[2]))
        except ValueError:
            tmp = 0
        return clk, pwr, tmp
    except Exception:
        return None


def make_host_matrix(n: int, dtype_code: int, val: float) -> bytes:
    if dtype_code == CUDA_R_32F:
        unit = struct.pack("<f", val)
    elif dtype_code == CUDA_R_16F:
        unit = struct.pack("<H", float_to_fp16_bits(val))
    elif dtype_code == CUDA_R_16BF:
        unit = struct.pack("<H", float_to_bf16_bits(val))
    else:
        raise ValueError(f"Unsupported dtype {dtype_code}")
    return unit * (n * n)


def get_cc(cudart, dev: int):
    major = ctypes.c_int(0)
    minor = ctypes.c_int(0)
    # cudaDevAttrComputeCapabilityMajor = 75, Minor = 76
    rc1 = cudart.cudaDeviceGetAttribute(ctypes.byref(major), 75, dev)
    rc2 = cudart.cudaDeviceGetAttribute(ctypes.byref(minor), 76, dev)
    if rc1 == 0 and rc2 == 0:
        return major.value, minor.value
    return 0, 0


def configure_signatures(cudart, cublas):
    cublas.cublasCreate_v2.argtypes = [ctypes.POINTER(ctypes.c_void_p)]
    cublas.cublasCreate_v2.restype = ctypes.c_int
    cublas.cublasDestroy_v2.argtypes = [ctypes.c_void_p]
    cublas.cublasDestroy_v2.restype = ctypes.c_int
    cublas.cublasGemmEx.argtypes = [
        ctypes.c_void_p, ctypes.c_int, ctypes.c_int,
        ctypes.c_int, ctypes.c_int, ctypes.c_int,
        ctypes.c_void_p, ctypes.c_void_p, ctypes.c_int, ctypes.c_int,
        ctypes.c_void_p, ctypes.c_int, ctypes.c_int,
        ctypes.c_void_p, ctypes.c_void_p, ctypes.c_int, ctypes.c_int,
        ctypes.c_int, ctypes.c_int,
    ]
    cublas.cublasGemmEx.restype = ctypes.c_int

    cudart.cudaGetDeviceCount.argtypes = [ctypes.POINTER(ctypes.c_int)]
    cudart.cudaGetDeviceCount.restype = ctypes.c_int
    cudart.cudaSetDevice.argtypes = [ctypes.c_int]
    cudart.cudaSetDevice.restype = ctypes.c_int
    cudart.cudaDeviceGetPCIBusId.argtypes = [ctypes.c_char_p, ctypes.c_int, ctypes.c_int]
    cudart.cudaDeviceGetPCIBusId.restype = ctypes.c_int
    cudart.cudaDeviceGetAttribute.argtypes = [ctypes.POINTER(ctypes.c_int), ctypes.c_int, ctypes.c_int]
    cudart.cudaDeviceGetAttribute.restype = ctypes.c_int
    cudart.cudaMalloc.argtypes = [ctypes.POINTER(ctypes.c_void_p), ctypes.c_size_t]
    cudart.cudaMalloc.restype = ctypes.c_int
    cudart.cudaFree.argtypes = [ctypes.c_void_p]
    cudart.cudaFree.restype = ctypes.c_int
    cudart.cudaMemcpy.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int]
    cudart.cudaMemcpy.restype = ctypes.c_int
    cudart.cudaDeviceSynchronize.argtypes = []
    cudart.cudaDeviceSynchronize.restype = ctypes.c_int


_PCI_ID_RE = re.compile(r"^[0-9a-f]{4}:[0-9a-f]{4}$")
_BDF_RE = re.compile(r"^(?:([0-9a-f]{1,8}):)?([0-9a-f]{2}):([0-9a-f]{2})\.([0-7])$")


def normalize_bdf(bdf: str) -> str:
    """Normalize PCI BDF strings such as 00000000:04:00.0 or 04:00.0.

    Returns 'dddd:bb:dd.f' (4-hex domain, lower-case) when domain is present,
    'bb:dd.f' when domain is omitted, or '' for empty/unparseable input.
    """
    s = (bdf or "").strip().lower()
    m = _BDF_RE.match(s)
    if not m:
        return ""
    dom, bus, dev, fn = m.groups()
    if dom is None:
        return f"{bus}:{dev}.{fn}"
    return f"{int(dom, 16):04x}:{bus}:{dev}.{fn}"


def match_smi_by_bus(bus_id: str, smi_by_bus: dict):
    """Match a CUDA PCI bus ID against an nvidia-smi dict keyed by bus_id.

    Returns None when bus_id is empty or unparseable instead of matching
    arbitrary entries via endswith('').
    """
    norm_bus = normalize_bdf(bus_id)
    if not norm_bus:
        return None
    for k, v in smi_by_bus.items():
        norm_k = normalize_bdf(k)
        if not norm_k:
            continue
        if norm_k == norm_bus or norm_k.endswith(":" + norm_bus) or norm_bus.endswith(":" + norm_k):
            return v
    return None


def select_gpus(discovered, selector: str):
    """Filter discovered (cuda_dev, info) tuples by --gpu selector.

    Matching rules:
      - 'all'                        : all discovered GPUs
      - pure integer (e.g. '0', '1') : exact CUDA device index (int(sel) == dev)
      - PCI ID (e.g. '10de:2507')    : exact vendor:device match
      - PCI BDF ('04:00.0' or full)  : exact normalized BDF or ':bb:dd.f' suffix match
      - anything else                : case-insensitive substring match on GPU name only
    """
    sel = (selector or "").strip().lower()
    if not sel or sel == "all":
        return list(discovered)
    if sel.isdigit():
        wanted = int(sel)
        return [(dev, info) for dev, info in discovered if dev == wanted]
    if _PCI_ID_RE.match(sel):
        return [(dev, info) for dev, info in discovered if info.get("pci_id", "").lower() == sel]
    norm_sel_bdf = normalize_bdf(sel)
    if norm_sel_bdf:
        out = []
        for dev, info in discovered:
            norm_info = normalize_bdf(info.get("bus_id", ""))
            if not norm_info:
                continue
            if norm_info == norm_sel_bdf or norm_info.endswith(":" + norm_sel_bdf):
                out.append((dev, info))
        return out
    return [(dev, info) for dev, info in discovered if sel in info.get("name", "").lower()]


def validate_bench_params(n: int, iters: int, warmup: int):
    if n < 1:
        raise ValueError(f"--n must be >= 1 (got {n})")
    if iters < 1:
        raise ValueError(f"--iters must be >= 1 (got {iters})")
    if warmup < 0:
        raise ValueError(f"--warmup must be >= 0 (got {warmup})")


def bench_gpu(cudart, cublas, cuda_dev: int, smi_info: dict, n: int, iters: int, warmup: int):
    validate_bench_params(n, iters, warmup)
    rc = cudart.cudaSetDevice(cuda_dev)
    if rc != 0:
        raise RuntimeError(f"cudaSetDevice({cuda_dev}) failed: rc={rc}")

    cc_maj, cc_min = get_cc(cudart, cuda_dev)
    handle = ctypes.c_void_p()
    rc = cublas.cublasCreate_v2(ctypes.byref(handle))
    if rc != 0:
        raise RuntimeError(f"cublasCreate_v2 failed: rc={rc}")

    cases = [
        ("fp16_fp32acc", CUDA_R_16F, CUDA_R_16F, CUBLAS_COMPUTE_32F, CUBLAS_GEMM_DEFAULT_TENSOR_OP, 2, 70),
        ("bf16_fp32acc", CUDA_R_16BF, CUDA_R_16BF, CUBLAS_COMPUTE_32F, CUBLAS_GEMM_DEFAULT_TENSOR_OP, 2, 80),
        ("tf32",         CUDA_R_32F, CUDA_R_32F, CUBLAS_COMPUTE_32F_FAST_TF32, CUBLAS_GEMM_DEFAULT_TENSOR_OP, 4, 80),
        ("fp32_control", CUDA_R_32F, CUDA_R_32F, CUBLAS_COMPUTE_32F, CUBLAS_GEMM_DEFAULT, 4, 0),
        ("fp16_fp16acc", CUDA_R_16F, CUDA_R_16F, CUBLAS_COMPUTE_16F, CUBLAS_GEMM_DEFAULT_TENSOR_OP, 2, 70),
    ]

    cc_code = cc_maj * 10 + cc_min
    val = 0.015625  # 1/64: exact binary power-of-2 in FP32, FP16, and BF16
    expected_c = n * val * val

    print(
        f"\n=== GPU cuda:{cuda_dev} | {smi_info['name']} | {smi_info['pci_id']} | "
        f"PCI {smi_info['bus_id']} | CC {cc_maj}.{cc_min} | N={n} ==="
    )

    results = []
    for name, ab_type, c_type, comp_type, algo, elem_bytes, min_cc in cases:
        if min_cc and cc_code and cc_code < min_cc:
            print(f"  {name:14s}: skipped (requires SM {min_cc/10:.1f}+, GPU is SM {cc_maj}.{cc_min})")
            continue

        nbytes = n * n * elem_bytes
        d_a, d_b, d_c = ctypes.c_void_p(), ctypes.c_void_p(), ctypes.c_void_p()
        for ptr in (d_a, d_b, d_c):
            rc = cudart.cudaMalloc(ctypes.byref(ptr), nbytes)
            if rc != 0:
                raise RuntimeError(f"cudaMalloc({nbytes}) failed: rc={rc}")

        h_buf = make_host_matrix(n, ab_type, val)
        cudart.cudaMemcpy(d_a, h_buf, nbytes, CUDA_MEMCPY_HOST_TO_DEVICE)
        cudart.cudaMemcpy(d_b, h_buf, nbytes, CUDA_MEMCPY_HOST_TO_DEVICE)

        if comp_type == CUBLAS_COMPUTE_16F:
            alpha = ctypes.c_uint16(float_to_fp16_bits(1.0))
            beta = ctypes.c_uint16(float_to_fp16_bits(0.0))
        else:
            alpha = ctypes.c_float(1.0)
            beta = ctypes.c_float(0.0)

        clocks, powers, temps = [], [], []
        stop_flag = [False]

        def poll():
            while not stop_flag[0]:
                if smi_info["smi_index"] >= 0:
                    s = sample_clock_power(smi_info["smi_index"])
                    if s:
                        clocks.append(s[0])
                        powers.append(s[1])
                        temps.append(s[2])
                time.sleep(0.15)

        th = threading.Thread(target=poll, daemon=True)
        th.start()

        times = []
        gemm_err = 0
        for i in range(warmup + iters):
            cudart.cudaDeviceSynchronize()
            t0 = time.perf_counter()
            rc = cublas.cublasGemmEx(
                handle, CUBLAS_OP_N, CUBLAS_OP_N,
                n, n, n,
                ctypes.byref(alpha),
                d_a, ab_type, n,
                d_b, ab_type, n,
                ctypes.byref(beta),
                d_c, c_type, n,
                comp_type, algo,
            )
            if rc != 0:
                gemm_err = rc
                break
            cudart.cudaDeviceSynchronize()
            t1 = time.perf_counter()
            if i >= warmup:
                times.append(t1 - t0)

        stop_flag[0] = True
        th.join(timeout=2)

        if gemm_err != 0:
            for ptr in (d_a, d_b, d_c):
                cudart.cudaFree(ptr)
            print(f"  {name:14s}: ERROR cublasGemmEx rc={gemm_err}")
            continue

        out_raw = ctypes.create_string_buffer(elem_bytes)
        cudart.cudaMemcpy(out_raw, d_c, elem_bytes, CUDA_MEMCPY_DEVICE_TO_HOST)
        if c_type == CUDA_R_32F:
            got_c = struct.unpack("<f", out_raw.raw)[0]
        elif c_type == CUDA_R_16F:
            got_c = struct.unpack("<e", out_raw.raw)[0]
        else:
            b16 = struct.unpack("<H", out_raw.raw)[0]
            got_c = struct.unpack("<f", struct.pack("<I", b16 << 16))[0]

        for ptr in (d_a, d_b, d_c):
            cudart.cudaFree(ptr)

        rel_err = abs(got_c - expected_c) / expected_c
        ok = rel_err < 0.02
        t_med = statistics.median(times)
        tflops = (2.0 * (n ** 3)) / t_med / 1e12
        clk_med = int(statistics.median(clocks)) if clocks else 0
        pwr_med = round(statistics.median(powers), 1) if powers else 0.0
        tmp_max = max(temps) if temps else 0

        print(
            f"  {name:14s}: {tflops:6.2f} TFLOPS | med={t_med*1000:6.2f} ms | "
            f"clk={clk_med:4d} MHz | pwr={pwr_med:5.1f} W | temp={tmp_max:2d}C | "
            f"C0={got_c:.4f} ok={ok}"
        )
        results.append({
            "precision": name,
            "tflops": round(tflops, 2),
            "median_ms": round(t_med * 1000.0, 2),
            "clock_med_mhz": clk_med,
            "power_med_w": pwr_med,
            "temp_max_c": tmp_max,
            "ok": ok,
        })

    cublas.cublasDestroy_v2(handle)
    return {
        "cuda_dev": cuda_dev,
        "name": smi_info["name"],
        "pci_id": smi_info["pci_id"],
        "bus_id": smi_info["bus_id"],
        "cc": f"{cc_maj}.{cc_min}",
        "driver": smi_info.get("driver", ""),
        "results": results,
    }


def compare_reports(before_path: str, after_path: str) -> bool:
    with open(before_path, encoding="utf-8") as fb:
        b = json.load(fb)
    with open(after_path, encoding="utf-8") as fa:
        a = json.load(fa)
    print(f"COMPARE: {b.get('tag', before_path)} -> {a.get('tag', after_path)} (N={a.get('n')}, iters={a.get('iters')})")
    b_by_bus = {g["bus_id"]: g for g in b.get("gpus", [])}
    all_ok = True
    for ag in a.get("gpus", []):
        bg = b_by_bus.get(ag["bus_id"])
        if not bg:
            continue
        b_res = {r["precision"]: r for r in bg.get("results", [])}
        id_str = f"{ag['pci_id']}, {ag['bus_id']}" if ag.get("pci_id") else ag["bus_id"]
        print(f"\nGPU: {ag['name']} ({id_str})")
        print(f"  {'Precision':14s} | {'Before':>11s} | {'After':>11s} | {'Gain':>14s}")
        print("  " + "-" * 59)
        for ar in ag.get("results", []):
            br = b_res.get(ar["precision"])
            if not br or not br.get("tflops"):
                continue
            b_ok = br.get("ok", True)
            a_ok = ar.get("ok", True)
            if not (b_ok and a_ok):
                all_ok = False
                print(
                    f"  {ar['precision']:14s} | {br['tflops']:7.2f} TF | {ar['tflops']:7.2f} TF | "
                    f"INVALID (ok: {b_ok}->{a_ok})"
                )
                continue
            ratio = ar["tflops"] / br["tflops"]
            pct = (ratio - 1.0) * 100.0
            print(
                f"  {ar['precision']:14s} | {br['tflops']:7.2f} TF | {ar['tflops']:7.2f} TF | "
                f"{ratio:5.2f}x ({pct:+5.1f}%)"
            )
    if not all_ok:
        print("\nWARNING: one or more compared entries failed the C[0] analytical sanity check (ok=False).")
    return all_ok


def main():
    ap = argparse.ArgumentParser(
        description="Zero-dependency cuBLAS GEMM benchmark for verifying NVIDIA Tensor Core rate unlocks."
    )
    ap.add_argument("--tag", default="unlabeled", help="Label stored in output JSON (e.g. stock, unlocked)")
    ap.add_argument("--n", type=int, default=4096, help="Square matrix dimension N for N^3 GEMM (default: 4096, >= 1)")
    ap.add_argument("--iters", type=int, default=80, help="Measured GEMM iterations per precision (default: 80, >= 1)")
    ap.add_argument("--warmup", type=int, default=15, help="Warmup iterations per precision (default: 15, >= 0)")
    ap.add_argument(
        "--gpu",
        default="all",
        help="GPU selector: 'all', exact CUDA index (e.g. 0), exact PCI ID (10de:2507), BDF (04:00.0 or 0000:04:00.0), or GPU name substring",
    )
    ap.add_argument("--cuda-dir", default="", help="Directory containing cudart64_12/13 + cublas64_12/13 (or .so on Linux)")
    ap.add_argument("--out", default="", help="Write JSON results to this file")
    ap.add_argument("--compare", nargs=2, metavar=("BEFORE_JSON", "AFTER_JSON"), help="Print A/B table comparing two JSON files and exit")
    ap.add_argument("--list-gpus", action="store_true", help="List detected CUDA GPUs and exit")
    args = ap.parse_args()

    if args.compare:
        if not compare_reports(args.compare[0], args.compare[1]):
            sys.exit(1)
        return

    try:
        validate_bench_params(args.n, args.iters, args.warmup)
    except ValueError as exc:
        ap.error(str(exc))

    cudart, cublas, lib_dir, cuda_ver = load_cuda_libs(args.cuda_dir)
    configure_signatures(cudart, cublas)

    count = ctypes.c_int(0)
    rc = cudart.cudaGetDeviceCount(ctypes.byref(count))
    if rc != 0 or count.value <= 0:
        raise RuntimeError(f"No CUDA GPUs available (cudaGetDeviceCount rc={rc}, count={count.value})")

    smi_gpus = query_nvsmi_gpus()
    smi_by_bus = {g["bus_id"]: g for g in smi_gpus}

    discovered = []
    for dev in range(count.value):
        bus_buf = ctypes.create_string_buffer(64)
        bus_rc = cudart.cudaDeviceGetPCIBusId(bus_buf, 64, dev)
        bus = bus_buf.value.decode("ascii", errors="ignore").strip().upper() if bus_rc == 0 else ""
        smi_match = match_smi_by_bus(bus, smi_by_bus) if bus else None
        if not smi_match:
            smi_match = {"smi_index": -1, "name": f"CUDA GPU {dev}", "bus_id": bus, "device_id": "?", "pci_id": "?", "driver": ""}
        discovered.append((dev, smi_match))

    if args.list_gpus:
        print(f"CUDA {cuda_ver} libs: {lib_dir}")
        for dev, info in discovered:
            cc_maj, cc_min = get_cc(cudart, dev)
            print(f"  cuda:{dev} | {info['name']} | {info['pci_id']} | {info['bus_id']} | CC {cc_maj}.{cc_min}")
        return

    targets = select_gpus(discovered, args.gpu)

    if not targets:
        raise RuntimeError(f"No GPU matched --gpu {args.gpu!r}. Run --list-gpus to see available cards.")

    print(f"TAG={args.tag} | time={time.strftime('%Y-%m-%d %H:%M:%S')} | cuda={cuda_ver} ({lib_dir})")
    out_obj = {
        "schema": "nvuu-bench-cublas/1",
        "tag": args.tag,
        "timestamp": time.strftime("%Y-%m-%d %H:%M:%S"),
        "cuda_version": cuda_ver,
        "n": args.n,
        "iters": args.iters,
        "warmup": args.warmup,
        "gpus": [],
    }

    for dev, info in targets:
        out_obj["gpus"].append(bench_gpu(cudart, cublas, dev, info, args.n, args.iters, args.warmup))

    if args.out:
        with open(args.out, "w", encoding="utf-8") as f:
            json.dump(out_obj, f, indent=2, ensure_ascii=False)
        print(f"\nSaved JSON -> {args.out}")


if __name__ == "__main__":
    main()
