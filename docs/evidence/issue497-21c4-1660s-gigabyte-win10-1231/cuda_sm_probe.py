"""Driver-level SM count and per-SM execution coverage probe (Windows, no CUDA toolkit).

Queries nvcuda.dll `CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT`, then JITs a tiny
PTX kernel that records `%smid` from blocks scheduled across the device and
reports how many distinct SM IDs actually ran.

Usage:
    python tools/bench/cuda_sm_probe.py

Exit code 0 when the kernel observed every driver-reported SM; 1 otherwise
(e.g. not enough blocks scheduled to cover all SMs).
"""
import ctypes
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


def main() -> int:
    cu = ctypes.WinDLL("nvcuda.dll")

    def sig(name, args, restype=ctypes.c_int):
        fn = getattr(cu, name)
        fn.argtypes = args
        fn.restype = restype
        return fn

    def chk(rc, name):
        if rc != 0:
            raise RuntimeError(f"{name} failed rc={rc}")

    cuInit = sig("cuInit", [ctypes.c_uint])
    cuDeviceGet = sig("cuDeviceGet", [ctypes.POINTER(ctypes.c_int), ctypes.c_int])
    cuDeviceGetAttribute = sig(
        "cuDeviceGetAttribute",
        [ctypes.POINTER(ctypes.c_int), ctypes.c_int, ctypes.c_int],
    )
    cuDeviceGetName = sig(
        "cuDeviceGetName",
        [ctypes.c_char_p, ctypes.c_int, ctypes.c_int],
    )
    cuDevicePrimaryCtxRetain = sig(
        "cuDevicePrimaryCtxRetain", [ctypes.POINTER(ctypes.c_void_p), ctypes.c_int]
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
    cuMemAlloc = sig("cuMemAlloc_v2", [ctypes.POINTER(ctypes.c_uint64), ctypes.c_size_t])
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
    chk(cuDeviceGet(ctypes.byref(dev), 0), "cuDeviceGet")
    name = ctypes.create_string_buffer(128)
    chk(cuDeviceGetName(name, 128, dev), "cuDeviceGetName")
    sm_count = ctypes.c_int()
    chk(cuDeviceGetAttribute(ctypes.byref(sm_count), 16, dev), "sm_count")
    cc_major = ctypes.c_int()
    cc_minor = ctypes.c_int()
    chk(cuDeviceGetAttribute(ctypes.byref(cc_major), 75, dev), "cc_major")
    chk(cuDeviceGetAttribute(ctypes.byref(cc_minor), 76, dev), "cc_minor")

    ctx = ctypes.c_void_p()
    chk(cuDevicePrimaryCtxRetain(ctypes.byref(ctx), dev), "primary ctx")
    chk(cuCtxSetCurrent(ctx), "set ctx")

    ptx = PTX_TEMPLATE.replace("sm_75", f"sm_{cc_major.value}{cc_minor.value}")
    ptxbuf = ctypes.create_string_buffer(ptx.encode())
    mod = ctypes.c_void_p()
    chk(
        cuModuleLoadDataEx(
            ctypes.byref(mod), ctypes.cast(ptxbuf, ctypes.c_void_p), 0, None, None
        ),
        "module load",
    )
    func = ctypes.c_void_p()
    chk(cuModuleGetFunction(ctypes.byref(func), mod, b"smid_probe"), "get func")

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
        f"device={name.value.decode(errors='replace')} cc={cc_major.value}.{cc_minor.value}"
    )
    print(f"driver_sm_count={sm_count.value}")
    print(f"distinct_smid_count={len(smids)} range={min(smids)}..{max(smids)}")
    print("smids=" + " ".join(str(v) for v in smids))
    return 0 if len(smids) == sm_count.value else 1


if __name__ == "__main__":
    sys.exit(main())
