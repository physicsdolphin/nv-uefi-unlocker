# SPDX-License-Identifier: GPL-2.0-only
"""SM count and execution coverage on Windows without a CUDA toolkit.

Queries nvcuda.dll `CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT`, then JITs a tiny
PTX kernel that records `%smid` from blocks scheduled across the device and
reports how many distinct SM IDs actually ran.

Usage:
    python tools/bench/cuda_sm_probe.py
    python tools/bench/cuda_sm_probe.py --verify
    python tools/bench/cuda_sm_probe.py --verify --pci-id 10de:2489
    python tools/bench/cuda_sm_probe.py --verify --control

Exit code 0 when the kernel observed every driver-reported SM; 1 otherwise
(e.g. not enough blocks scheduled to cover all SMs).
Verify mode checks exact per-lane math and stable endpoints on any supported
CUDA GPU. Its PTX is capped at the PTX 6.4 target range (<= sm_75) so newer
architectures forward-JIT it instead of rejecting an unknown target. The
optional control compares an isolated smaller CUDA stream with the full SM
pool. --ga104 is retained as a legacy alias for --verify. The result is a
coverage check. It does not prove simultaneous residency.
"""

import argparse
import ctypes
from contextlib import ExitStack
import json
import math
import os
import re
import statistics
import subprocess
import sys

PTX_TEMPLATE = r"""
.version 6.4
.target sm_75
.address_size 64
.visible .entry smid_probe(.param .u64 out, .param .u32 spin) {
    .reg .u64 %rd<3>;
    .reg .u32 %r<8>;
    .reg .pred %p<3>;
    mov.u32 %r1, %tid.x;
    setp.ne.u32 %p1, %r1, 0;
    @%p1 bra DONE;
    mov.u32 %r2, %ctaid.x;
    mov.u32 %r3, 0;
    ld.param.u32 %r6, [spin];
LOOP:
    add.u32 %r3, %r3, 1;
    setp.lt.u32 %p2, %r3, %r6;
    @%p2 bra LOOP;
    mov.u32 %r4, %smid;
    ld.param.u64 %rd1, [out];
    mul.wide.u32 %rd2, %r2, 4;
    add.u64 %rd2, %rd1, %rd2;
    st.global.u32 [%rd2], %r4;
DONE:
    ret;
}
"""


def ptx_target(major, minor):
    # PTX 6.4 最高只声明到 sm_75；更高架构由驱动向前编译。
    return min(major * 10 + minor, 75)


def legacy_ptx(major, minor):
    return PTX_TEMPLATE.replace("sm_75", f"sm_{ptx_target(major, minor)}")


BLOCKS = 4096
LANES = 128
ROUNDS = 193
MISSING = 0xFFFFFFFF

# 前两个数组保存每块首尾的 SM ID，第三个数组保存所有线程的计算结果。
# 非负整数累加上界 193 * 255 * 256 < 2^24，单精度结果可精确验证。
VERIFY_PTX_TEMPLATE = r"""
.version 6.4
.target sm_75
.address_size 64
.visible .entry verify(.param .u64 output, .param .u32 seed) {
    .reg .u32 %r<16>;
    .reg .u64 %d<8>;
    .reg .f32 %f<4>;
    .reg .pred %p<3>;
    ld.param.u64 %d0, [output];
    ld.param.u32 %r0, [seed];
    mov.u32 %r1, %ctaid.x;
    mov.u32 %r2, %tid.x;
    mov.u32 %r3, %ntid.x;
    mov.u32 %r4, %nctaid.x;
    mad.lo.u32 %r5, %r1, %r3, %r2;
    mul.wide.u32 %d1, %r1, 4;
    add.u64 %d1, %d0, %d1;
    mul.wide.u32 %d2, %r4, 4;
    add.u64 %d3, %d1, %d2;
    add.u64 %d4, %d0, %d2;
    add.u64 %d4, %d4, %d2;
    mul.wide.u32 %d5, %r5, 4;
    add.u64 %d4, %d4, %d5;
    setp.eq.u32 %p0, %r2, 0;
    @%p0 mov.u32 %r6, %smid;
    @%p0 st.global.u32 [%d1], %r6;
    bar.sync 0;
    add.u32 %r7, %r5, %r0;
    shr.u32 %r8, %r5, 8;
    and.b32 %r8, %r8, 255;
    add.u32 %r8, %r8, 1;
    cvt.rn.f32.u32 %f0, %r8;
    mov.f32 %f2, 0f00000000;
    mov.u32 %r9, $ROUNDS;
NEXT:
    mad.lo.u32 %r7, %r7, 13, 17;
    and.b32 %r7, %r7, 255;
    cvt.rn.f32.u32 %f1, %r7;
    fma.rn.f32 %f2, %f1, %f0, %f2;
    sub.u32 %r9, %r9, 1;
    setp.ne.u32 %p1, %r9, 0;
    @%p1 bra NEXT;
    cvt.rzi.u32.f32 %r10, %f2;
    xor.b32 %r10, %r10, %r5;
    st.global.u32 [%d4], %r10;
    bar.sync 0;
    @%p0 mov.u32 %r11, %smid;
    @%p0 st.global.u32 [%d3], %r11;
    ret;
}
""".replace("$ROUNDS", str(ROUNDS))


def verify_ptx(major, minor):
    return VERIFY_PTX_TEMPLATE.replace(
        "sm_75", f"sm_{ptx_target(major, minor)}"
    )


def system_smi():
    # 由系统提供目录，不依赖调用进程的 PATH 或 SystemRoot。
    kernel = ctypes.WinDLL("kernel32.dll", winmode=0x800, use_last_error=True)
    get_dir = kernel.GetSystemDirectoryW
    get_dir.argtypes = [ctypes.c_wchar_p, ctypes.c_uint]
    get_dir.restype = ctypes.c_uint
    buf = ctypes.create_unicode_buffer(32768)
    size = get_dir(buf, len(buf))
    if not size:
        raise ctypes.WinError(ctypes.get_last_error())
    if size >= len(buf):
        raise RuntimeError("System directory path too long")
    return os.path.join(buf.value, "nvidia-smi.exe")


def optional_watts(value):
    if value in ("N/A", "[N/A]", "[Not Supported]"):
        return None
    watts = float(value)
    if not math.isfinite(watts) or watts < 0:
        raise ValueError("Invalid power telemetry")
    return watts


def normalize_pci_id(value):
    raw = value.strip().lower()
    match = re.fullmatch(
        r"(?:0x)?([0-9a-f]{4}):(?:0x)?([0-9a-f]{4})", raw
    )
    if match:
        return "0x" + match.group(2) + match.group(1)
    if re.fullmatch(r"0x[0-9a-f]{8}", raw):
        return raw
    raise ValueError("PCI ID must look like 10de:2489 or 0x248910de")


def normalize_bus(value):
    match = re.fullmatch(
        r"([0-9a-f]{4,8}):([0-9a-f]{2}):([0-9a-f]{2})\.([0-7])",
        value.strip().lower(),
    )
    if not match:
        raise ValueError("PCI bus must look like 0000:01:00.0")
    domain = int(match.group(1), 16)
    return (
        f"{domain:04x}:{match.group(2).upper()}:"
        f"{match.group(3).upper()}.{match.group(4)}"
    )


def select_board(pci_filter=None, bus_filter=None):
    pci_filter = normalize_pci_id(pci_filter) if pci_filter else None
    bus_filter = normalize_bus(bus_filter).lower() if bus_filter else None
    smi = system_smi()
    fields = (
        "pci.bus_id,pci.device_id,pci.sub_device_id,vbios_version,"
        "driver_version,power.limit,enforced.power.limit,temperature.gpu"
    )
    rows = subprocess.check_output(
        [smi, "--query-gpu=" + fields, "--format=csv,noheader,nounits"],
        text=True,
        timeout=5,
    ).splitlines()
    matches = []
    for row in rows:
        if not row.strip():
            continue
        bus, pci, sub, vbios, driver, limit, enforced, temp = map(
            str.strip, row.split(",")
        )
        bus_id = normalize_bus(bus)
        if pci_filter and pci.lower() != pci_filter:
            continue
        if bus_filter and bus_id.lower() != bus_filter:
            continue
        matches.append((bus_id, pci, sub, vbios, driver, limit, enforced, temp))
    if len(matches) != 1:
        if matches:
            listed = ", ".join(f"{item[0]} ({item[1]})" for item in matches)
            raise RuntimeError(
                "Multiple NVIDIA GPUs match; use --pci-id or --bus: " + listed
            )
        raise RuntimeError("No visible NVIDIA GPU matches the selection")
    bus, pci, sub, vbios, driver, limit, enforced, temp = matches[0]
    try:
        temp_c = float(temp)
    except ValueError:
        raise RuntimeError("Invalid GPU temperature reading") from None
    if not 0 <= temp_c < 75:
        raise RuntimeError("Check temperature before running the benchmark")
    return bus, dict(
        pci=pci,
        subsystem=sub,
        vbios=vbios,
        driver=driver,
        limit_W=optional_watts(limit),
        enforced_W=optional_watts(enforced),
        initial_C=temp_c,
    )


def reference(seed):
    sums = []
    for x in range(256):
        x += seed
        total = 0
        for _ in range(ROUNDS):
            x = (13 * x + 17) % 256
            total += x
        sums.append(total)
    return sums


def check_launch(words, blocks, seed):
    if len(words) != blocks * (LANES + 2) or blocks <= 0:
        raise ValueError("Incomplete CUDA buffer")
    sums = reference(seed)
    stable = {}
    missing = migrated = errors = 0
    for block in range(blocks):
        start, end = words[block], words[blocks + block]
        before = errors
        for i in range(block * LANES, (block + 1) * LANES):
            expected = (sums[i % 256] * (1 + (i // 256) % 256)) ^ i
            errors += words[2 * blocks + i] != expected
        if MISSING in (start, end):
            missing += 1
        elif start != end:
            migrated += 1
        elif before == errors:
            stable[start] = stable.get(start, 0) + 1
    return dict(
        seed=seed,
        verified_blocks_by_smid=stable,
        distinct=len(stable),
        missing=missing,
        migrated=migrated,
        lane_errors=errors,
    )


def assess(count, launches, capacity=None, baseline=None):
    # 逐次核对，不能把不同轮次出现的 ID 并集当成物理核心数。
    valid = (
        isinstance(count, int)
        and 0 < count <= BLOCKS
        and capacity in (None, count)
        and len(launches) == 5
        and all(
            row["distinct"] == count
            and not row["lane_errors"]
            and not row["missing"]
            and not row["migrated"]
            for row in launches
        )
    )
    result = dict(verified=valid)
    if baseline is not None:
        result["exceeds_baseline"] = valid and count > baseline
    return result


class Resource(ctypes.Structure):
    # CUDA 13.4 cuda.h CUdevResource_v1，平台限定 Win64。
    _fields_ = [
        ("kind", ctypes.c_uint),
        ("padding", ctypes.c_ubyte * 92),
        ("count", ctypes.c_uint),
        ("tail", ctypes.c_ubyte * 36),
        ("next", ctypes.c_void_p),
    ]


def capacity_query(sig, dev, version):
    if not 13000 <= version < 14000 or ctypes.sizeof(Resource) != 144:
        return {"status": "unsupported ABI"}
    uint, ptr = ctypes.c_uint, ctypes.POINTER(Resource)
    try:
        query = sig("cuDeviceGetDevResource", [ctypes.c_int, ptr, uint])
        split = sig(
            "cuDevSmResourceSplitByCount",
            [ptr, ctypes.POINTER(uint), ptr, ptr, uint, uint],
        )
    except AttributeError:
        return {"status": "missing API"}
    resource = Resource()
    rc = query(dev, ctypes.byref(resource), 1)
    if rc:
        return {"status": "query unavailable", "rc": rc}
    if resource.kind != 1 or not 0 < resource.count <= BLOCKS:
        raise RuntimeError("Unexpected SM resource response")
    groups = uint()
    # 输出为空只查询可拆分组数，不分配分区。
    rc = split(None, ctypes.byref(groups), ctypes.byref(resource), None, 0, 0)
    return dict(
        status="ok" if not rc else "split unavailable",
        split_rc=rc,
        count=resource.count,
        dry_run_groups=None if rc else groups.value,
    )


def control_stream(sig, chk, cleanup, dev, count, capacity):
    if capacity["status"] != "ok":
        raise RuntimeError(f"Control unavailable ({capacity['status']})")
    if capacity["count"] != count:
        raise RuntimeError(
            "Control SM resource count disagrees with driver SM count"
        )
    ptr, uint = ctypes.c_void_p, ctypes.c_uint
    res, ref = ctypes.POINTER(Resource), ctypes.byref
    try:
        read = sig("cuStreamGetDevResource", [ptr, res, uint])
    except AttributeError:
        raise RuntimeError(
            "Control needs cuStreamGetDevResource. Re-run without --control."
        ) from None
    query = sig("cuDeviceGetDevResource", [ctypes.c_int, res, uint])
    split = sig(
        "cuDevSmResourceSplitByCount",
        [res, ctypes.POINTER(uint), res, res, uint, uint],
    )
    describe = sig(
        "cuDevResourceGenerateDesc", [ctypes.POINTER(ptr), res, uint]
    )
    create = sig(
        "cuGreenCtxCreate", [ctypes.POINTER(ptr), ptr, ctypes.c_int, uint]
    )
    destroy = sig("cuGreenCtxDestroy", [ptr])
    make = sig(
        "cuGreenCtxStreamCreate",
        [ctypes.POINTER(ptr), ptr, uint, ctypes.c_int],
    )
    free = sig("cuStreamDestroy_v2", [ptr])
    pool, part, actual = Resource(), Resource(), Resource()
    desc, ctx, stream = ptr(), ptr(), ptr()
    groups = uint(1)
    chk(query(dev, ref(pool), 1), "query control pool")
    if pool.kind != 1 or pool.count != count:
        raise RuntimeError("Inconsistent control pool")
    min_count = 16 if count > 16 else max(1, count // 2)
    chk(split(ref(part), ref(groups), ref(pool), None, 0, min_count), "split")
    if groups.value != 1 or part.kind != 1 or not 0 < part.count < count:
        raise RuntimeError("No usable smaller partition")
    chk(describe(ref(desc), ref(part), 1), "descriptor")
    chk(create(ref(ctx), desc, dev, 1), "green context")
    cleanup.callback(lambda: chk(destroy(ctx), "destroy green context"))
    chk(make(ref(stream), ctx, 1, 0), "control stream")
    cleanup.callback(lambda: chk(free(stream), "destroy control stream"))
    chk(read(stream, ref(actual), 1), "stream resource")
    if actual.kind != 1 or actual.count != part.count:
        raise RuntimeError("Stream resource disagreement")
    return stream, actual.count


def verify_execution(
    cu,
    sig,
    chk,
    cleanup,
    dev,
    count,
    board,
    cc_major,
    cc_minor,
    device_name,
    baseline=None,
    control=False,
):
    ptr, uint = ctypes.c_void_p, ctypes.c_uint
    ref = ctypes.byref
    version = ctypes.c_int()
    get_version = sig("cuDriverGetVersion", [ctypes.POINTER(ctypes.c_int)])
    chk(get_version(ref(version)), "driver version")
    capacity = capacity_query(sig, dev, version.value)
    release = sig("cuDevicePrimaryCtxRelease_v2", [ctypes.c_int])
    unload = sig("cuModuleUnload", [ptr])
    clear = sig(
        "cuMemsetD32Async", [ctypes.c_uint64, uint, ctypes.c_size_t, ptr]
    )
    create = sig("cuEventCreate", [ctypes.POINTER(ptr), uint])
    destroy = sig("cuEventDestroy_v2", [ptr])
    record = sig("cuEventRecord", [ptr, ptr])
    elapsed = sig(
        "cuEventElapsedTime", [ctypes.POINTER(ctypes.c_float), ptr, ptr]
    )
    ctx, module, function = ptr(), ptr(), ptr()
    chk(cu.cuDevicePrimaryCtxRetain(ref(ctx), dev), "retain")
    cleanup.callback(lambda: chk(release(dev), "release"))
    chk(cu.cuCtxSetCurrent(ctx), "context")
    cleanup.callback(lambda: chk(cu.cuCtxSetCurrent(None), "detach"))
    target = ptx_target(cc_major, cc_minor)
    code = ctypes.create_string_buffer(verify_ptx(cc_major, cc_minor).encode())
    chk(
        cu.cuModuleLoadDataEx(ref(module), code, 0, None, None),
        "verify PTX JIT",
    )
    cleanup.callback(lambda: chk(unload(module), "unload"))
    chk(cu.cuModuleGetFunction(ref(function), module, b"verify"), "get kernel")
    words = (uint * (BLOCKS * (LANES + 2)))()
    output, seed = ctypes.c_uint64(), uint()
    chk(cu.cuMemAlloc_v2(ref(output), ctypes.sizeof(words)), "alloc")
    cleanup.callback(lambda: chk(cu.cuMemFree_v2(output), "free"))
    begin, end = ptr(), ptr()
    for event in (begin, end):
        chk(create(ref(event), 0), "event")
        cleanup.callback(lambda e=event: chk(destroy(e), "destroy event"))
    params = (ptr * 2)(ctypes.addressof(output), ctypes.addressof(seed))

    def launch(stream, key):
        seed.value = key
        chk(clear(output, MISSING, len(words), stream), "clear")
        chk(record(begin, stream), "start")
        chk(
            cu.cuLaunchKernel(
                function, BLOCKS, 1, 1, LANES, 1, 1, 0, stream, params, None
            ),
            "launch",
        )
        chk(record(end, stream), "end")
        chk(cu.cuCtxSynchronize(), "synchronize")
        ms = ctypes.c_float()
        chk(elapsed(ref(ms), begin, end), "duration")
        if not math.isfinite(ms.value) or ms.value <= 0:
            raise ValueError("Invalid event interval")
        chk(
            cu.cuMemcpyDtoH_v2(words, output, ctypes.sizeof(words)), "readback"
        )
        return dict(ms=ms.value, **check_launch(words, BLOCKS, key))

    streams = {"full": None}
    if control:
        limited, subset = control_stream(
            sig, chk, cleanup, dev, count, capacity
        )
        ordinary = ptr()
        create_stream = sig("cuStreamCreate", [ctypes.POINTER(ptr), uint])
        free_stream = sig("cuStreamDestroy_v2", [ptr])
        chk(create_stream(ref(ordinary), 1), "ordinary stream")
        cleanup.callback(
            lambda: chk(free_stream(ordinary), "destroy ordinary stream")
        )
        streams = {"limited": limited, "full": ordinary}
    rows = {name: [] for name in streams}
    warmup = {name: launch(stream, 7) for name, stream in streams.items()}
    for n in range(5):
        for name in reversed(streams) if n % 2 else streams:
            rows[name].append(launch(streams[name], 43 + 31 * n))
    launches = rows["full"]
    report = dict(
        schema=2,
        board=board,
        device=device_name,
        compute_capability=f"{cc_major}.{cc_minor}",
        ptx_target=f"sm_{target}",
        driver_api=version.value,
        driver_sms=count,
        resource=capacity,
        blocks=BLOCKS,
        threads=LANES,
        steps=ROUNDS,
        warmup=warmup,
        launches=launches,
        median_ms=statistics.median(r["ms"] for r in launches),
        **assess(count, launches, capacity.get("count"), baseline),
    )
    if baseline is not None:
        report["baseline_sms"] = baseline
    if control:
        samples = rows["limited"]
        passed = assess(subset, samples)["verified"]
        ratios = [a["ms"] / b["ms"] for a, b in zip(samples, launches)]
        report["control"] = dict(
            stream_sms=subset,
            launches=samples,
            verified=passed,
            median_ms=statistics.median(r["ms"] for r in samples),
            full_over_limited_throughput=ratios,
            median_ratio=statistics.median(ratios),
        )
    return finalize_report(report)


def finalize_report(report):
    if "control" in report:
        report["verified"] &= report["control"]["verified"]
    if any(
        r["lane_errors"] or r["missing"] or r["migrated"]
        for r in report["warmup"].values()
    ):
        report["verified"] = False
    # 基线比较须以包含受限流和预热检查的最终判定为准。
    if not report["verified"] and "exceeds_baseline" in report:
        report["exceeds_baseline"] = False
    return report


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--verify",
        "--ga104",
        dest="verify",
        action="store_true",
        help=(
            "verify per-launch coverage and exact per-lane math (JSON); "
            "--ga104 is a legacy alias"
        ),
    )
    parser.add_argument(
        "--pci-id",
        help="select the verify target by PCI ID (e.g. 10de:2489)",
    )
    parser.add_argument(
        "--bus",
        help="select the verify target by PCI bus ID (e.g. 0000:01:00.0)",
    )
    parser.add_argument(
        "--baseline-sms",
        type=int,
        help="optional stock SM count; reports exceeds_baseline",
    )
    parser.add_argument(
        "--control",
        action="store_true",
        help=(
            "compare a smaller stream with the full SM pool "
            "(64-bit Windows, CUDA 13.x driver with stream resource readback)"
        ),
    )
    args = parser.parse_args()
    if args.control and not args.verify:
        parser.error("--control requires --verify")
    if (args.pci_id or args.bus) and not args.verify:
        parser.error("--pci-id/--bus require --verify")
    if args.baseline_sms is not None and not args.verify:
        parser.error("--baseline-sms requires --verify")
    if args.baseline_sms is not None and args.baseline_sms <= 0:
        parser.error("--baseline-sms must be positive")
    cu = ctypes.WinDLL("nvcuda.dll", winmode=0x800)

    def sig(name, args, restype=ctypes.c_int):
        fn = getattr(cu, name)
        fn.argtypes = args
        fn.restype = restype
        return fn

    def chk(rc, name):
        if rc != 0:
            raise RuntimeError(f"{name} failed rc={rc}")

    cuInit = sig("cuInit", [ctypes.c_uint])
    cuDeviceGet = sig(
        "cuDeviceGet", [ctypes.POINTER(ctypes.c_int), ctypes.c_int]
    )
    cuDeviceGetAttribute = sig(
        "cuDeviceGetAttribute",
        [ctypes.POINTER(ctypes.c_int), ctypes.c_int, ctypes.c_int],
    )
    cuDeviceGetName = sig(
        "cuDeviceGetName",
        [ctypes.c_char_p, ctypes.c_int, ctypes.c_int],
    )
    cuDevicePrimaryCtxRetain = sig(
        "cuDevicePrimaryCtxRetain",
        [ctypes.POINTER(ctypes.c_void_p), ctypes.c_int],
    )
    cuCtxSetCurrent = sig("cuCtxSetCurrent", [ctypes.c_void_p])
    cuModuleLoadDataEx = sig(
        "cuModuleLoadDataEx",
        [
            ctypes.POINTER(ctypes.c_void_p),
            ctypes.c_void_p,
            ctypes.c_uint,
            ctypes.c_void_p,
            ctypes.c_void_p,
        ],
    )
    cuModuleGetFunction = sig(
        "cuModuleGetFunction",
        [ctypes.POINTER(ctypes.c_void_p), ctypes.c_void_p, ctypes.c_char_p],
    )
    cuMemAlloc = sig(
        "cuMemAlloc_v2", [ctypes.POINTER(ctypes.c_uint64), ctypes.c_size_t]
    )
    cuMemcpyDtoH = sig(
        "cuMemcpyDtoH_v2", [ctypes.c_void_p, ctypes.c_uint64, ctypes.c_size_t]
    )
    cuMemFree = sig("cuMemFree_v2", [ctypes.c_uint64])
    cuLaunchKernel = sig(
        "cuLaunchKernel",
        [
            ctypes.c_void_p,
            ctypes.c_uint,
            ctypes.c_uint,
            ctypes.c_uint,
            ctypes.c_uint,
            ctypes.c_uint,
            ctypes.c_uint,
            ctypes.c_uint,
            ctypes.c_void_p,
            ctypes.POINTER(ctypes.c_void_p),
            ctypes.c_void_p,
        ],
    )
    cuCtxSynchronize = sig("cuCtxSynchronize", [])

    chk(cuInit(0), "cuInit")
    dev = ctypes.c_int()
    if args.verify:
        try:
            bus, board = select_board(args.pci_id, args.bus)
            get_pci = sig(
                "cuDeviceGetByPCIBusId",
                [ctypes.POINTER(ctypes.c_int), ctypes.c_char_p],
            )
            chk(
                get_pci(ctypes.byref(dev), bus.encode("ascii")),
                "cuDeviceGetByPCIBusId",
            )
        except (RuntimeError, ValueError, OSError) as error:
            parser.exit(1, f"{error}\n")
    else:
        chk(cuDeviceGet(ctypes.byref(dev), 0), "cuDeviceGet")
    name = ctypes.create_string_buffer(128)
    chk(cuDeviceGetName(name, 128, dev), "cuDeviceGetName")
    sm_count = ctypes.c_int()
    chk(cuDeviceGetAttribute(ctypes.byref(sm_count), 16, dev), "sm_count")
    cc_major = ctypes.c_int()
    cc_minor = ctypes.c_int()
    chk(cuDeviceGetAttribute(ctypes.byref(cc_major), 75, dev), "cc_major")
    chk(cuDeviceGetAttribute(ctypes.byref(cc_minor), 76, dev), "cc_minor")

    if args.verify:
        try:
            with ExitStack() as cleanup:
                report = verify_execution(
                    cu,
                    sig,
                    chk,
                    cleanup,
                    dev,
                    sm_count.value,
                    board,
                    cc_major.value,
                    cc_minor.value,
                    name.value.decode(errors="replace"),
                    args.baseline_sms,
                    args.control,
                )
        except (RuntimeError, ValueError, OSError) as error:
            parser.exit(1, f"{error}\n")
        print(json.dumps(report, indent=2, allow_nan=False))
        return 0 if report["verified"] else 1

    ctx = ctypes.c_void_p()
    chk(cuDevicePrimaryCtxRetain(ctypes.byref(ctx), dev), "primary ctx")
    chk(cuCtxSetCurrent(ctx), "set ctx")

    ptx = legacy_ptx(cc_major.value, cc_minor.value)
    ptxbuf = ctypes.create_string_buffer(ptx.encode())
    mod = ctypes.c_void_p()
    chk(
        cuModuleLoadDataEx(
            ctypes.byref(mod),
            ctypes.cast(ptxbuf, ctypes.c_void_p),
            0,
            None,
            None,
        ),
        "module load",
    )
    func = ctypes.c_void_p()
    chk(
        cuModuleGetFunction(ctypes.byref(func), mod, b"smid_probe"), "get func"
    )

    grid = sm_count.value * 16
    nbytes = grid * 4
    devp = ctypes.c_uint64()
    chk(cuMemAlloc(ctypes.byref(devp), nbytes), "alloc")
    out_arg = ctypes.c_uint64(devp.value)
    spin_arg = ctypes.c_uint32(400_000)
    params = (ctypes.c_void_p * 2)(
        ctypes.addressof(out_arg), ctypes.addressof(spin_arg)
    )
    chk(
        cuLaunchKernel(func, grid, 1, 1, 128, 1, 1, 0, None, params, None),
        "launch",
    )
    chk(cuCtxSynchronize(), "sync")
    buf = (ctypes.c_uint32 * grid)()
    chk(cuMemcpyDtoH(ctypes.cast(buf, ctypes.c_void_p), devp, nbytes), "copy")
    smids = sorted({int(x) for x in buf})
    chk(cuMemFree(devp), "free")

    print(
        f"device={name.value.decode(errors='replace')} "
        f"cc={cc_major.value}.{cc_minor.value}"
    )
    print(f"driver_sm_count={sm_count.value}")
    print(f"distinct_smid_count={len(smids)} range={min(smids)}..{max(smids)}")
    print("smids=" + " ".join(str(v) for v in smids))
    return 0 if len(smids) == sm_count.value else 1


if __name__ == "__main__":
    sys.exit(main())
