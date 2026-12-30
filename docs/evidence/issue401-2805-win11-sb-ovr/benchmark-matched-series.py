"""Repeatable local compute baseline. No kernel drivers, admin or boot edits."""
from pathlib import Path
import argparse, datetime, json, os, statistics, subprocess, time
parser = argparse.ArgumentParser()
parser.add_argument('label', choices=['baseline','check','s3','s4'], nargs='?', default='check')
args = parser.parse_args()
root = Path(__file__).resolve().parent / 'results'
root.mkdir(exist_ok=True)
now = datetime.datetime.now().astimezone()
smi = Path(os.environ['SystemRoot'])/'System32'/'nvidia-smi.exe'
def sample():
    fields = ['driver_version','pci.device_id','pci.sub_device_id','utilization.gpu','memory.free','temperature.gpu','clocks.sm','clocks.mem','power.draw']
    s = subprocess.check_output([str(smi),'--query-gpu='+','.join(fields),'--format=csv,noheader,nounits'], text=True,timeout=10).strip()
    if '\n' in s: raise SystemExit('Expected a single NVIDIA device.')
    return dict(zip(fields,map(str.strip,s.split(','))))
import torch
dev = torch.cuda.get_device_properties(0)
if dev.name != 'NVIDIA GeForce RTX 4060 Ti': raise SystemExit('Unexpected GPU.')
hw = []
for _ in range(3):
    time.sleep(0.5)
    hw.append(sample())
info = hw[-1]
if info['pci.device_id'].lower()!='0x280510de' or info['pci.sub_device_id'].lower()!='0x41231458': raise SystemExit('Unexpected board.')
print(dev.name, 'SM:',dev.multi_processor_count, 'PyTorch:',torch.__version__,flush=True)
if statistics.median(int(i['utilization.gpu'])*int(i['clocks.sm']) for i in hw)>50000 or int(info['memory.free'])<2048:
    raise SystemExit('GPU busy or less than 2 GiB free. Retry later.')
N = 8192
data = dict(date=now.isoformat(),label=args.label,gpu=dev.name,sm=dev.multi_processor_count,
            torch=str(torch.__version__),cuda=torch.version.cuda,n=N,initial=hw,metrics={})
torch.manual_seed(1729)
torch.backends.cuda.matmul.allow_tf32 = False
torch.backends.cuda.matmul.allow_fp16_reduced_precision_reduction = False
torch.backends.cuda.matmul.allow_bf16_reduced_precision_reduction = False
def measure(key, op, scale, reps, unit):
    for _ in range(4): op()
    torch.cuda.synchronize()
    runs=[]
    for _ in range(7):
        start,end=torch.cuda.Event(enable_timing=True),torch.cuda.Event(enable_timing=True)
        start.record()
        for _ in range(reps): op()
        end.record()
        end.synchronize()
        runs.append(round(scale*reps*1000/start.elapsed_time(end),3))
    med=statistics.median(runs)
    data['metrics'][key]=dict(median=med,unit=unit,runs=runs,after=sample())
    print(f'{key:15} {med:8.2f} {unit}   range {min(runs):.2f} - {max(runs):.2f}',flush=True)
def gemm(key,dtype):
    a=torch.randn((N,N),device='cuda',dtype=dtype)
    b=torch.randn_like(a)
    c=torch.empty((N,N),device='cuda',dtype=torch.float32)
    def op():
        if dtype==torch.float32: torch.mm(a,b,out=c)
        else: torch.mm(a,b,out_dtype=torch.float32,out=c)
    measure(key,op,2*N**3/1e12,3 if dtype!=torch.float32 else 1,'TFLOPS')
    ref=a[:8].cpu().double() @ b[:,:8].cpu().double()
    err=(ref-c[:8,:8].cpu().double()).abs().max().item()
    data['metrics'][key]['sample_max_abs_error']=err
    if not err<0.1: raise RuntimeError(f'Unexpected sample error: {err}')
def copy_test():
    a=torch.randn((N,N),device='cuda',dtype=torch.float32)
    b=torch.empty_like(a)
    measure('device_copy',lambda:b.copy_(a),2*a.numel()*a.element_size()/1e9,12,'GB/s')
    if not torch.equal(a,b):raise RuntimeError('Copy mismatch')
with torch.inference_mode():
    gemm('FP16_to_FP32',torch.float16)
    gemm('BF16_to_FP32',torch.bfloat16)
    gemm('FP32',torch.float32)
    copy_test()
baseline=next(iter(sorted(root.glob('baseline-*.json'),reverse=True)),None)
out=root/(args.label+'-'+now.strftime('%Y%m%d-%H%M%S-%f')+'.json')
out.write_text(json.dumps(data,indent=2,allow_nan=False),encoding='utf-8')
print(out)
if baseline:
    old=json.loads(baseline.read_text(encoding='utf-8'))
    print('Compared with',baseline.name,'SM',old['sm'],'->',data['sm'])
    if old['torch']!=data['torch'] or old['initial'][0]['driver_version']!=info['driver_version']:
        print('Warning: PyTorch or driver changed.')
    for key,m in data['metrics'].items():
        print('%-15s %+.2f%%'%(key,100*(m['median']/old['metrics'][key]['median']-1)))
