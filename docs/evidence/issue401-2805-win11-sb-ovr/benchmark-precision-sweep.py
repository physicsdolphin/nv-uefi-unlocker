"""Local precision GEMM benchmark. Does not modify GPU registers or settings."""
from pathlib import Path
import argparse, ctypes as ct, datetime, gc, json, os, statistics, subprocess, time
import torch
parser=argparse.ArgumentParser()
parser.add_argument('--only',nargs='+')
selected=parser.parse_args().only
ROOT=Path(__file__).resolve().parent/'results'
ROOT.mkdir(exist_ok=True)
STAMP=datetime.datetime.now().astimezone()
SMI=Path(os.environ['SystemRoot'])/'System32/nvidia-smi.exe'
def telemetry():
    fields='driver_version,utilization.gpu,memory.free,temperature.gpu,clocks.sm,power.draw'
    values=subprocess.check_output([str(SMI),'--query-gpu='+fields,'--format=csv,noheader,nounits'],text=True,timeout=10).strip().split(',')
    return dict(zip(fields.split(','),[v.strip() for v in values]))
prop=torch.cuda.get_device_properties(0)
if prop.name!='NVIDIA GeForce RTX 4060 Ti' or prop.multi_processor_count!=36:raise SystemExit('Unexpected GPU state')
torch.manual_seed(1729)
torch.backends.cuda.matmul.allow_tf32=False
torch.backends.cuda.matmul.allow_fp16_reduced_precision_reduction=False
torch.backends.cuda.matmul.allow_bf16_reduced_precision_reduction=False
dll_dir=Path(torch.__file__).parent.parent/'nvidia/cu13/bin/x86_64'
dll_cookie=os.add_dll_directory(str(dll_dir))
blas=ct.WinDLL(str(dll_dir/'cublas64_13.dll'))
blas.cublasCreate_v2.argtypes=[ct.POINTER(ct.c_void_p)]
blas.cublasSetStream_v2.argtypes=[ct.c_void_p,ct.c_void_p]
blas.cublasDestroy_v2.argtypes=[ct.c_void_p]
blas.cublasGemmEx.argtypes=[ct.c_void_p,ct.c_int,ct.c_int,ct.c_int,ct.c_int,ct.c_int,ct.c_void_p,ct.c_void_p,ct.c_int,ct.c_int,ct.c_void_p,ct.c_int,ct.c_int,ct.c_void_p,ct.c_void_p,ct.c_int,ct.c_int,ct.c_int,ct.c_int]
handle=ct.c_void_p()
def check(code):
    if code:raise RuntimeError('cuBLAS status '+str(code))
check(blas.cublasCreate_v2(ct.byref(handle)))
check(blas.cublasSetStream_v2(handle,ct.c_void_p(torch.cuda.current_stream().cuda_stream)))
report={'complete':False,'time':STAMP.isoformat(),'gpu':prop.name,'sm':36,'torch':str(torch.__version__),'cuda':torch.version.cuda,'initial':telemetry(),'measurements':[]}
def save():
    (ROOT/('all-precision-'+STAMP.strftime('%Y%m%d-%H%M%S')+'.json')).write_text(json.dumps(report,indent=2,allow_nan=False),encoding='utf-8')
def direct(a,b,out,data_type,out_type,compute,scalar):
    n=a.shape[0]
    alpha,beta=scalar(1),scalar(0)
    def call():
        # Row-major C=A*B is the column-major C'=B'*A'.
        check(blas.cublasGemmEx(handle,(1 if b.stride(0)==1 else 0),0,n,n,n,ct.byref(alpha),ct.c_void_p(b.data_ptr()),data_type,n,ct.c_void_p(a.data_ptr()),data_type,n,ct.byref(beta),ct.c_void_p(out.data_ptr()),out_type,n,compute,-1))
        return out
    return call
def case(label,kind,n=8192):
    row={'label':label,'n':n,'operations':2*n**3}
    a=b=out=op=None
    try:
        if kind=='i8':
            a=torch.randint(-3,4,(n,n),device='cuda',dtype=torch.int8);b=torch.randint(-3,4,(n,n),device='cuda',dtype=torch.int8)
            out=torch.empty((n,n),device='cuda',dtype=torch.int32)
            b=b.t()
            op=direct(a,b,out,3,10,72,ct.c_int32)
            row.update(input='INT8',accumulator='INT32',output='INT32',api='cublasGemmEx computeType=72, transposed INT8 layout',unit='TOPS')
        elif kind in ('fp8e4','fp8mix','fp8e5'):
            dt1=torch.float8_e5m2 if kind=='fp8e5' else torch.float8_e4m3fn
            dt2=torch.float8_e4m3fn if kind=='fp8e4' else torch.float8_e5m2
            a=(torch.randn((n,n),device='cuda')*.1).to(dt1)
            b=(torch.randn((n,n),device='cuda')*.1).to(dt2).t()
            scale=torch.ones((),device='cuda',dtype=torch.float32)
            def op():return torch._scaled_mm(a,b,scale_a=scale,scale_b=scale,out_dtype=torch.float32,use_fast_accum=False)
            row.update(input=str(dt1)+' x '+str(dt2),accumulator='FP32; use_fast_accum=False',output='FP32',api='torch._scaled_mm',unit='TFLOPS')
        else:
            dt={'f16':torch.float16,'b16':torch.bfloat16,'f16acc':torch.float16,'tf32':torch.float32,'f32':torch.float32,'f64':torch.float64}[kind]
            if kind=='tf32':
                # Exactly representable in TF32; verify arithmetic without input-rounding ambiguity.
                a=torch.randn((n,n),device='cuda',dtype=torch.float16).float()
                b=torch.randn((n,n),device='cuda',dtype=torch.float16).float()
            else:
                a=torch.randn((n,n),device='cuda',dtype=dt);b=torch.randn_like(a)
            if kind=='f16acc':a.mul_(.02);b.mul_(.02)
            out_dt=torch.float16 if kind=='f16acc' else torch.float64 if kind=='f64' else torch.float32
            out=torch.empty((n,n),device='cuda',dtype=out_dt)
            if kind in ('f16','b16'):
                op=lambda:torch.mm(a,b,out_dtype=torch.float32,out=out)
                api='torch.mm with FP32 output and reduced-precision reduction disabled'
            else:
                data_type,ctype,compute,scalar={
                    'f16acc':(2,2,64,ct.c_uint16),
                    'tf32':(0,0,77,ct.c_float),
                    'f32':(0,0,69,ct.c_float),
                    'f64':(1,1,71,ct.c_double)}[kind]
                if kind=='f16acc':
                    # Half scalar 1.0 is 0x3c00, not integer bit-pattern 1.
                    scalar=lambda v:ct.c_uint16(0x3c00 if v else 0)
                op=direct(a,b,out,data_type,ctype,compute,scalar)
                api='cublasGemmEx computeType='+str(compute)
            row.update(input='TF32 (FP32 storage)' if kind=='tf32' else str(dt),accumulator='FP16' if kind=='f16acc' else 'FP64' if kind=='f64' else 'FP32',output=str(out_dt),api=api,unit='TFLOPS')
        actual=op();torch.cuda.synchronize()
        ref=a[:8].cpu().double() @ b[:,:8].cpu().double()
        difference=(actual[:8,:8].cpu().double()-ref).abs()
        absolute=difference.max().item()
        relative=difference.square().mean().sqrt().item()/max(ref.square().mean().sqrt().item(),1e-12)
        tolerance=.1 if kind!='f64' else 1e-8
        if not absolute<tolerance:raise RuntimeError(f'Numeric mismatch max={absolute}, rel={relative}')
        row.update(sample_max_abs_error=absolute,sample_relative_rms=relative)
        for _ in range(4):actual=op()
        torch.cuda.synchronize()
        start,end=torch.cuda.Event(enable_timing=True),torch.cuda.Event(enable_timing=True)
        start.record();actual=op();end.record();end.synchronize()
        ms=start.elapsed_time(end)
        reps=max(1,min(64,int(160/max(ms,.01)))) if kind!='f64' else 1
        vals=[];times=[]
        for _ in range(7):
            start.record()
            for __ in range(reps):actual=op()
            end.record();end.synchronize()
            elapsed=start.elapsed_time(end)/reps
            vals.append(2*n**3/(elapsed/1000)/1e12);times.append(elapsed)
        row.update(status='ok',reps=reps,median=statistics.median(vals),runs=vals,ms_per_gemm=times,after=telemetry())
        # Preserve the actual CUDA kernel name for precision-path auditing.
        try:
            with torch.profiler.profile(activities=[torch.profiler.ProfilerActivity.CPU,torch.profiler.ProfilerActivity.CUDA]) as prof:
                actual=op();torch.cuda.synchronize()
            row['cuda_kernel_names']=list(dict.fromkeys(e.name for e in prof.events() if 'CUDA' in str(e.device_type)))
        except Exception as err:row['profile_note']=str(err)[:300]
        print(f'{label:25s} {row["median"]:9.3f} {row["unit"]}  max_error={absolute:.3g}',flush=True)
    except (RuntimeError,NotImplementedError,TypeError,ValueError) as err:
        message=str(err)
        if 'Numeric mismatch' in message:raise
        row.update(status='unsupported_or_failed',error=message[:1800])
        print(label,'UNSUPPORTED/FAILED',message[:180],flush=True)
    report['measurements'].append(row);save()
    del a,b,out,op
    gc.collect();torch.cuda.empty_cache()
with torch.inference_mode():
    for label,kind,n in [
        ('FP16 -> FP32','f16',8192),('BF16 -> FP32','b16',8192),
        ('TF32 -> FP32','tf32',8192),('FP16 -> FP16','f16acc',8192),
        ('FP8 E4M3 x E4M3 -> FP32','fp8e4',8192),
        ('FP8 E4M3 x E5M2 -> FP32','fp8mix',8192),
        ('FP8 E5M2 x E5M2 -> FP32','fp8e5',8192),
        ('INT8 -> INT32','i8',8192),
        ('FP32 IEEE control','f32',8192),('FP64 control','f64',4096)]:
        if selected is None or kind in selected: case(label,kind,n)
check(blas.cublasDestroy_v2(handle))
report['complete']=True
save()
print('Saved',ROOT/('all-precision-'+STAMP.strftime('%Y%m%d-%H%M%S')+'.json'),flush=True)
