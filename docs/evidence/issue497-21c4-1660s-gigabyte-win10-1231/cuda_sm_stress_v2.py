"""Experimental CUDA stress test; standard library only. Adapted from cuda_sm_check.py.
GPU checks every thread; CPU independently checks one lane per launch.
"""
import argparse, ctypes as c, json, struct, time, traceback, sys
from datetime import datetime
from pathlib import Path
PTX = r'''

.version 7.0
.target sm_75
.address_size 64
.visible .entry stress(.param .u64 outptr,.param .u32 seed,.param .u32 loops) {
.reg .u32 %r<64>;
.reg .u64 %d<8>;
.reg .f32 %f<16>;
.reg .pred %p<12>;
.shared .align 4 .b8 scratch[512];
.shared .align 4 .b8 counters[12];
ld.param.u64 %d0,[outptr];
ld.param.u32 %r0,[seed];
ld.param.u32 %r1,[loops];
mov.u32 %r2,%tid.x;
mov.u32 %r3,%ctaid.x;
mov.u32 %r4,%smid;
mad.lo.u32 %r5,%r3,128,%r2;
add.u32 %r6,%r5,%r0;
and.b32 %r7,%r6,255;
sub.u32 %r7,%r7,128;
cvt.rn.f32.s32 %f0,%r7;
mul.f32 %f0,%f0,0f3c800000;
mov.f32 %f1,0f00000000;
mov.f32 %f2,0f3f800000;
mov.f32 %f3,0fbf800000;
mov.f32 %f4,0f40000000;
mov.u32 %r8,%r6;
mov.u32 %r9,0;
LOOP:
and.b32 %r10,%r9,1;
setp.eq.u32 %p0,%r10,0;
selp.f32 %f5,0f3f000000,0fbe800000,%p0;
fma.rn.f32 %f1,%f0,%f5,%f1;
fma.rn.f32 %f2,%f0,%f5,%f2;
fma.rn.f32 %f3,%f0,%f5,%f3;
fma.rn.f32 %f4,%f0,%f5,%f4;
mad.lo.u32 %r8,%r8,1664525,1013904223;
xor.b32 %r8,%r8,0xa5a5a5a5;
shl.b32 %r11,%r8,7;
shr.u32 %r12,%r8,25;
or.b32 %r8,%r11,%r12;
add.u32 %r9,%r9,1;
setp.lt.u32 %p1,%r9,%r1;
@%p1 bra LOOP;
// Exact reference: each pair adds r7/256. All intermediates exactly representable.
shr.u32 %r13,%r1,1;
mul.lo.s32 %r14,%r7,%r13;
cvt.rn.f32.s32 %f6,%r14;
mul.f32 %f6,%f6,0f3b800000;
add.f32 %f7,%f6,0f3f800000;
add.f32 %f8,%f6,0fbf800000;
add.f32 %f9,%f6,0f40000000;
setp.neu.f32 %p2,%f1,%f6;
setp.neu.f32 %p3,%f2,%f7;
setp.neu.f32 %p4,%f3,%f8;
setp.neu.f32 %p5,%f4,%f9;
or.pred %p2,%p2,%p3;
or.pred %p2,%p2,%p4;
or.pred %p2,%p2,%p5;
// Reverse integer recurrence using modular inverse of multiplier.
mov.u32 %r15,%r8;
mov.u32 %r9,0;
REV:
shr.u32 %r11,%r15,7;
shl.b32 %r12,%r15,25;
or.b32 %r15,%r11,%r12;
xor.b32 %r15,%r15,0xa5a5a5a5;
sub.u32 %r15,%r15,1013904223;
mul.lo.u32 %r15,%r15,4276115653;
add.u32 %r9,%r9,1;
setp.lt.u32 %p1,%r9,%r1;
@%p1 bra REV;
setp.ne.u32 %p6,%r15,%r6;
// Shared memory neighbor exchange with independently computed reference.
mov.u64 %d1,scratch;
mul.wide.u32 %d2,%r2,4;
add.u64 %d3,%d1,%d2;
xor.b32 %r16,%r6,0x5aa55aa5;
st.shared.u32 [%d3],%r16;
mov.u64 %d4,counters;
setp.lt.u32 %p7,%r2,3;
@%p7 add.u64 %d5,%d4,%d2;
@%p7 st.shared.u32 [%d5],0;
bar.sync 0;
add.u32 %r17,%r2,1;
and.b32 %r17,%r17,127;
mul.wide.u32 %d2,%r17,4;
add.u64 %d3,%d1,%d2;
ld.shared.u32 %r18,[%d3];
mad.lo.u32 %r19,%r3,128,%r17;
add.u32 %r19,%r19,%r0;
xor.b32 %r19,%r19,0x5aa55aa5;
setp.ne.u32 %p8,%r18,%r19;
@%p2 atom.shared.add.u32 %r20,[%d4],1;
@%p6 atom.shared.add.u32 %r20,[%d4+4],1;
@%p8 atom.shared.add.u32 %r20,[%d4+8],1;
bar.sync 0;
setp.ne.u32 %p9,%r2,0;
@%p9 bra DONE;
ld.shared.u32 %r21,[%d4];
ld.shared.u32 %r22,[%d4+4];
ld.shared.u32 %r23,[%d4+8];
mov.u32 %r24,%smid;
mov.b32 %r25,%f1;
mul.wide.u32 %d6,%r3,32;
add.u64 %d7,%d0,%d6;
st.global.v4.u32 [%d7],{%r4,%r24,%r3,%r21};
st.global.v4.u32 [%d7+16],{%r22,%r23,%r25,%r8};
DONE:
ret;
}
'''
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
        call('cuModuleGetFunction',[c.POINTER(P),P,c.c_char_p],c.byref(func),mod,b'stress')

        blocks=count*args.blocks_per_sm
        nbytes=blocks*32; buf=c.create_string_buffer(nbytes)
        call('cuMemAlloc_v2',[c.POINTER(Q),S],c.byref(ptr),nbytes)
        seed=U(); loops=U(args.loops)
        params=(P*3)(c.addressof(ptr),c.addressof(seed),c.addressof(loops))
        rows=report['per_sm']; start=time.monotonic(); next_print=start
        # CPU independently checks lane zero in one rotating block each launch.
        mask=0xffffffff
        while time.monotonic()-start < args.seconds:
            i=report['launches']; seed.value=(17+113*i)&mask
            call('cuMemsetD32_v2',[Q,U,S],ptr,mask,blocks*8)
            call('cuLaunchKernel',[P]+[U]*7+[P,c.POINTER(P),P],func,blocks,1,1,128,1,1,0,None,params,None)
            call('cuCtxSynchronize',[])
            call('cuMemcpyDtoH_v2',[P,Q,S],buf,ptr,nbytes)
            for j,(first,last,idx,fp,integer,shared,bits,raw) in enumerate(struct.iter_unpack('<8I',buf)):
                if idx!=j or first==mask or last==mask or max(fp,integer,shared)>128:
                    report['invalid_blocks']+=1; continue
                if first!=last: report['changed_blocks']+=1
                else:
                    row=rows.setdefault(first,dict(blocks=0,fp32=0,int32=0,shared=0))
                    row['blocks']+=1; row['fp32']+=fp; row['int32']+=integer; row['shared']+=shared
                for k,v in zip(('fp32','int32','shared'),(fp,integer,shared)): report['errors'][k]+=v
                if j==i%blocks:
                    x=(j*128+seed.value)&mask
                    expected=struct.unpack('<I',struct.pack('<f',((x&255)-128)*(args.loops//2)/256))[0]
                    y=x
                    for _ in range(args.loops):
                        y=((y*1664525+1013904223)&mask)^0xa5a5a5a5
                        y=((y<<7)|(y>>25))&mask
                    report['cpu_checks']+=1
                    # +0 and -0 are numerically equivalent.
                    if (bits!=expected and not ((bits&0x7fffffff)==0 and expected==0)) or raw!=y:
                        report['errors']['cpu']+=1
            report['launches']+=1
            report['elapsed_seconds']=round(time.monotonic()-start,3)
            report['observed_count']=len(rows)
            report['threads_checked']=report['launches']*blocks*128
            report['fma_executed_nominal']=report['threads_checked']*args.loops*4
            bad=any(report['errors'].values()) or report['invalid_blocks']
            if time.monotonic()>=next_print or bad:
                print(f"{report['elapsed_seconds']:.1f}s | launches={report['launches']} | SM={len(rows)}/{count} | errors={report['errors']} | invalid={report['invalid_blocks']}",flush=True)
                next_print=time.monotonic()+args.progress
            if bad: break
        report['result']='MISMATCH' if any(report['errors'].values()) or report['invalid_blocks'] else 'FULL COVERAGE' if len(rows)==count else 'CHECK COVERAGE'
    finally:
        for name,types,values,enabled in [('cuMemFree_v2',[Q],[ptr],bool(ptr.value)),('cuModuleUnload',[P],[mod],bool(mod.value)),('cuCtxSetCurrent',[P],[None],retained),('cuDevicePrimaryCtxRelease_v2',[I],[dev],retained)]:
            if enabled:
                try: call(name,types,*values)
                except Exception as e: print('Cleanup warning:',e)

if __name__=='__main__':
    ap=argparse.ArgumentParser(description='Per-SM CUDA stress and correctness test')
    ap.add_argument('--seconds',type=float,default=1800)
    ap.add_argument('--loops',type=int,default=1024)
    ap.add_argument('--blocks-per-sm',type=int,default=16)
    ap.add_argument('--progress',type=float,default=10)
    ap.add_argument('--device',type=int,default=0)
    args=ap.parse_args()
    if not (0<args.seconds<=86400 and 2<=args.loops<=4096 and args.loops%2==0 and 1<=args.blocks_per_sm<=64 and args.progress>0): ap.error('Invalid duration, loops (even 2..4096), blocks-per-sm (1..64), or progress')
    report=dict(result='ERROR',parameters=vars(args),per_sm={},errors=dict(fp32=0,int32=0,shared=0,cpu=0),invalid_blocks=0,changed_blocks=0,launches=0,cpu_checks=0)
    path=Path(__file__).with_name('SM-stress-'+datetime.now().strftime('%Y%m%d-%H%M%S-%f')+'.json')
    try: probe(args,report)
    except KeyboardInterrupt: report['result']='INTERRUPTED'
    except Exception as e:
        report['error']=str(e); traceback.print_exc()
    finally:
        path.write_text(json.dumps(report,indent=2),encoding='utf-8')
        print('Result:',report['result'],'Errors:',report['errors'],'Report:',path,flush=True)
    sys.exit(0 if report['result']=='FULL COVERAGE' else 1)
