"""Short CUDA SM sampling probe for RTX 2070 SUPER, Windows x64, PyTorch."""
import ctypes as c
from pathlib import Path
from datetime import datetime
import json, sys, traceback
import numpy as np

BLOCKS, THREADS, ROUNDS = 1024, 32, 8
N = BLOCKS * THREADS
PTX = b"""
.version 7.0
.target sm_75
.address_size 64
.visible .entry sample_sm(.param .u64 outptr, .param .u32 seed)
{
 .reg .b32 %r<10>;
 .reg .b64 %d<3>;
 .reg .f32 %f<3>;
 ld.param.u64 %d0, [outptr];
 ld.param.u32 %r0, [seed];
 mov.u32 %r1, %ctaid.x;
 mov.u32 %r2, %tid.x;
 mad.lo.u32 %r3, %r1, 32, %r2;
 mul.wide.u32 %d1, %r3, 16;
 add.u64 %d2, %d0, %d1;
 mov.u32 %r4, %smid;
 add.u32 %r5, %r3, %r4;
 cvt.rn.f32.u32 %f0, %r5;
 cvt.rn.f32.u32 %f1, %r0;
 fma.rn.f32 %f2, %f0, 0f40400000, %f1;
 mov.b32 %r6, %f2;
 mov.u32 %r7, %smid;
 st.global.v4.u32 [%d2], {%r4,%r7,%r6,%r3};
 ret;
}
"""

def analyze(a, seed, rows):
    first, last, bits, idx = a.T
    x = np.arange(len(a), dtype=np.int64)
    if (first < 0).any() or (last < 0).any() or (x != idx).any():
        raise RuntimeError("Invalid or incomplete kernel output")
    bad = bits.view(np.float32) != ((x + first) * 3 + seed).astype(np.float32)
    for sm in np.unique(first):
        stable = (first == sm) & (first == last)
        row = rows.setdefault(int(sm), dict(samples=0, errors=0))
        row['samples'] += int(stable.sum())
        row['errors'] += int((stable & bad).sum())
    return int((first != last).sum()), int(bad.sum())

def probe(report):
    import torch
    if not torch.cuda.is_available():
        raise RuntimeError("CUDA unavailable")
    torch.cuda.set_device(0)
    prop = torch.cuda.get_device_properties(0)
    count = prop.multi_processor_count
    report.update(gpu=prop.name, cuda_sm=count, torch=str(torch.__version__), cuda=torch.version.cuda)
    print(prop.name, "CUDA SM:", count)
    if '2070 SUPER' not in prop.name.upper() or (prop.major,prop.minor)!=(7,5):
        raise RuntimeError("Expected RTX 2070 SUPER on cuda:0")
    buf = torch.full((N,4), -1, device="cuda:0", dtype=torch.int32)
    torch.cuda.synchronize()
    lib = c.WinDLL('nvcuda.dll', winmode=0x800)
    P,U = c.c_void_p,c.c_uint
    def call(name, types, *args):
        fn = getattr(lib,name)
        fn.argtypes, fn.restype = types, c.c_int
        err = fn(*args)
        if err:
            msg = c.c_char_p()
            lib.cuGetErrorString(err,c.byref(msg))
            raise RuntimeError(f"{name}: CUDA {err} {msg.value!r}")
    call('cuInit',[U],0)
    module, kernel = P(), P()
    call('cuModuleLoadData',[c.POINTER(P),c.c_char_p],c.byref(module),PTX)
    try:
        call('cuModuleGetFunction',[c.POINTER(P),P,c.c_char_p],c.byref(kernel),module,b'sample_sm')
        ptr, seed = c.c_uint64(buf.data_ptr()), U()
        args = (P*2)(c.addressof(ptr),c.addressof(seed))
        rows = {}
        report.update(per_sm=rows, changed_id=0, errors=0)
        for i in range(ROUNDS):
            seed.value = 17 + 113*i
            buf.fill_(-1)
            call('cuLaunchKernel',[P]+[U]*7+[P,c.POINTER(P),P],
                 kernel,BLOCKS,1,1,THREADS,1,1,0,torch.cuda.current_stream().cuda_stream,args,None)
            torch.cuda.synchronize()
            changed, errors = analyze(buf.cpu().numpy(), seed.value, rows)
            report['changed_id'] += changed
            report['errors'] += errors
            ids = sorted(k for k,v in rows.items() if v['samples'])
            report.update(rounds=i+1,observed_ids=ids,observed_count=len(ids))
            print(f"Round {i+1}: {len(ids)}/{count} cumulative IDs, errors: {errors}")
            if errors: break
        report['result'] = ('MISMATCH' if report['errors'] else
            'FULL COVERAGE' if len(ids)==count else 'CHECK COVERAGE')
        print("SM IDs:",ids)
        print("Changed ID samples:",report['changed_id'])
        print("FP32 mismatches:",report['errors'])
        print("Result:",report['result'])
    finally:
        call('cuModuleUnload',[P],module)

if __name__ == '__main__':
    log = Path(__file__).with_name('SMID-'+datetime.now().strftime('%Y%m%d-%H%M%S-%f')+'.json')
    report = dict(result='ERROR',threads_per_round=N)
    try:
        probe(report)
    except Exception as exc:
        report.update(result='ERROR',error=str(exc))
        traceback.print_exc()
    finally:
        log.write_text(json.dumps(report,indent=2),encoding='utf-8')
        print("Report:",log)
    sys.exit(0 if report['result']=='FULL COVERAGE' else 1)
