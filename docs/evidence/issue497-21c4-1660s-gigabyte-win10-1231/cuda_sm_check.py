"""Windows CUDA SM correctness probe, adapted from nv-uefi-unlocker probes.
Standard library only. Short FMA correctness sampling, not a stress test.
"""
import argparse
import ctypes as c
import json
import struct
import time
from datetime import datetime
from pathlib import Path

PTX = r'''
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
'''
BLOCKS, THREADS = 1024, 32
N = BLOCKS * THREADS
P,U,I,Q,S = c.c_void_p,c.c_uint,c.c_int,c.c_uint64,c.c_size_t

def probe(args, report):
    lib = c.WinDLL('nvcuda.dll')
    def call(name, types, *values):
        f = getattr(lib,name); f.argtypes=types; f.restype=I
        rc=f(*values)
        if rc: raise RuntimeError(f'{name}: CUDA error {rc}')
    call('cuInit',[U],0)
    dev=I(); call('cuDeviceGet',[c.POINTER(I),I],c.byref(dev),args.device)
    name=c.create_string_buffer(128)
    call('cuDeviceGetName',[P,I,I],name,128,dev)
    def attr(k):
        v=I(); call('cuDeviceGetAttribute',[c.POINTER(I),I,I],c.byref(v),k,dev); return v.value
    count,major,minor=attr(16),attr(75),attr(76)
    if (major,minor)<(7,5): raise RuntimeError('Requires compute capability >= 7.5')
    report.update(gpu=name.value.decode(errors='replace'),cc=f'{major}.{minor}',driver_sm_count=count)
    print(report['gpu'], 'CC',report['cc'],'SM count:',count,flush=True)
    ctx,mod,func,ptr=P(),P(),P(),Q()
    retained=False
    try:
        call('cuDevicePrimaryCtxRetain',[c.POINTER(P),I],c.byref(ctx),dev); retained=True
        call('cuCtxSetCurrent',[P],ctx)
        # Keep original sm_75 PTX; newer drivers JIT it for compatible newer GPUs.
        ptx=c.create_string_buffer(PTX.encode())
        call('cuModuleLoadDataEx',[c.POINTER(P),P,U,P,P],c.byref(mod),ptx,0,None,None)
        call('cuModuleGetFunction',[c.POINTER(P),P,c.c_char_p],c.byref(func),mod,b'sample_sm')
        nbytes=N*16; buf=c.create_string_buffer(nbytes)
        call('cuMemAlloc_v2',[c.POINTER(Q),S],c.byref(ptr),nbytes)
        seed=U(); params=(P*2)(c.addressof(ptr),c.addressof(seed))
        rows=report['per_sm']
        for i in range(args.rounds):
            seed.value=17+113*(i%1000) # exact small integer FP32 reference
            call('cuMemsetD32_v2',[Q,U,S],ptr,0xffffffff,N*4)
            call('cuLaunchKernel',[P]+[U]*7+[P,c.POINTER(P),P],func,BLOCKS,1,1,THREADS,1,1,0,None,params,None)
            call('cuCtxSynchronize',[])
            call('cuMemcpyDtoH_v2',[P,Q,S],buf,ptr,nbytes)
            errors=changed=invalid=0
            for j,(first,last,bits,idx) in enumerate(struct.iter_unpack('<4I',buf)):
                if idx!=j or first==0xffffffff or last==0xffffffff:
                    invalid+=1; continue
                expected=struct.unpack('<I',struct.pack('<f',3*(j+first)+seed.value))[0]
                bad=bits!=expected; errors+=bad
                if first!=last: changed+=1; continue
                row=rows.setdefault(first,{'samples':0,'errors':0})
                row['samples']+=1; row['errors']+=bad
            report['rounds_completed']=i+1
            report['errors']+=errors; report['invalid_samples']+=invalid; report['changed_id']+=changed
            report['observed_ids']=sorted(rows); report['observed_count']=len(rows)
            if i==0 or (i+1)%args.progress==0 or i+1==args.rounds or errors or invalid:
                print(f'Round {i+1}/{args.rounds}: {len(rows)}/{count} SMs, errors={errors}, invalid={invalid}, changed={changed}',flush=True)
            if errors or invalid: break
        report['result']='MISMATCH' if report['errors'] or report['invalid_samples'] else 'FULL COVERAGE' if len(rows)==count else 'CHECK COVERAGE'
        for sm,row in sorted(rows.items()): print(f"SM {sm:3}: samples={row['samples']:9}, errors={row['errors']}")
    finally:
        for name,types,values,enabled in [('cuMemFree_v2',[Q],[ptr],bool(ptr.value)),('cuModuleUnload',[P],[mod],bool(mod.value)),('cuCtxSetCurrent',[P],[None],retained),('cuDevicePrimaryCtxRelease_v2',[I],[dev],retained)]:
            if enabled:
                try: call(name,types,*values)
                except Exception as e: print('Cleanup warning:',e)

def main():
    p=argparse.ArgumentParser(description=__doc__); p.add_argument('--rounds',type=int,default=8); p.add_argument('--device',type=int,default=0); p.add_argument('--progress',type=int,default=10); args=p.parse_args()
    if args.rounds<1 or args.progress<1 or args.device<0: p.error('Invalid arguments')
    report=dict(result='ERROR',rounds_requested=args.rounds,rounds_completed=0,threads_per_round=N,per_sm={},errors=0,invalid_samples=0,changed_id=0)
    start=time.perf_counter()
    try: probe(args,report)
    except KeyboardInterrupt: report.update(result='INTERRUPTED')
    except Exception as e: report.update(result='ERROR',error=str(e)); print(e)
    finally:
        report['elapsed_seconds']=round(time.perf_counter()-start,3)
        log=Path(__file__).with_name('SM-check-'+datetime.now().strftime('%Y%m%d-%H%M%S-%f')+'.json')
        log.write_text(json.dumps(report,indent=2),encoding='utf-8')
        print('Result:',report['result'],'Errors:',report['errors'],'Invalid:',report['invalid_samples'],'Changed IDs:',report['changed_id']); print('Report:',log)
    return 0 if report['result']=='FULL COVERAGE' else 1

if __name__=='__main__': raise SystemExit(main())
