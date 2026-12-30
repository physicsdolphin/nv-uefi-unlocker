### 工具版本 / Tool version

nv-uefi-unlocker-v2.3.0-rc7 + ssdiag-0.9.14

### GPU 与平台 / GPU and platform

===== ssdiag inventory v0.9.14 (read-only; no admin, no driver) =====
OS:      Windows 11 26H2 build 26300.10253
CPU:     AMD FX(tm)-8320 Eight-Core Processor            (family 21 model 0x02 stepping 0, 4 cores / 8 threads)
BOARD:    ASUSTeK COMPUTER INC. SABERTOOTH 990FX R2.0)
BIOS:    2901 (05/04/2016)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
RAM: 32662 MiB physical, 4 SMBIOS slots
RAM : 4x (8192 MiB @ 933 MT/s) 
GPU 1: NVIDIA GeForce RTX 2060
GPU 1 PCI: 10de:1f08 SUBSYS 152719DA BDF 01:00.0
GPU 1 family: tu10x (Turing) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 90.06.3c.00.0c (nvapi)
GPU 1 driver: 32.0.16.3505 (635.05), dated 12-1-2026; EnableGpuFirmware = 1 (GSP firmware mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1
GPU 1 power mapping: S0->D0 S1->unspecified S2->unspecified S3->D3 S4->D3 S5->D3; caps=0x00000019
===== end inventory =====

### 操作过程 / Procedure

i_know_what_i_am_doing = 5
tpc_unlock = GPC0.TPC0,GPC1.TPC0

### EFI 执行结果 / EFI execution result

  TPC die: TU106 (PMC_BOOT_0=0x166000a1 die=0x166; 3 GPC x 6 TPC x 2 SM = 18 TPC / 36 SM full die)
  [PASS] TPC reverse shadow: active_tpcs=17 active_sms=34 (EN_SW_OVERRIDE=0x00000001; TU106 full-die baseline 36 SM)
      GPC    STATUS      OPT         CTRL        DEFECTIVE   DISABLE_CP
      GPC0   0x00000000  0x00000000  0x00000000  0x00000000  0x00000000
      GPC1   0x00000000  0x00000000  0x00000000  0x00000000  0x00000000
      GPC2   0x00000002  0x00000002  0x00000000  0x00000002  0x00000002
      STAT_GPC=0x00000038
      PTOP_FS_STATUS(0x022470)=0x0000001d
        TPC0  TPC1  TPC2  TPC3  TPC4  TPC5   active
  GPC0  **[ ON]** [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC1  **[ ON]** [ ON] [ ON] [ ON] [ ON] [ ON]   6 TPC / 12 SM
  GPC2  [ ON] [DEF] [ ON] [ ON] [ ON] [ ON]   5 TPC / 10 SM
  total: 17/18 TPC active = 34/36 SM (TU106: 3 GPC x 6 TPC x 2 SM; 1 TPC = 2 SM)
  cuts: 0 fuse/OFF (yellow), 0 RECONF (orange), 1 protected defect DEF
  cells: [ ON]=active TPC, [OFF]=fuse/OPT/CTRL disable (yellow), [REC]=RECONF cut (orange), [DEF]=OPT_TPC_DEFECTIVE|DISABLE_CP protected defect (red; orange brackets if RECONF also active), [?? ]=unreadable badf status (red)
  [FAIL] ReBAR: BAR1 base=0xc0000000 aperture=256 MiB live_idx=8 (0xbc0=0x00000801 cap_idx=0/0)
VERDICT [turing]: UNLOCKED (override values live)

### 系统内验证 / In-OS verification

[ssdiag v0.9.14 (post-unlock).txt](https://github.com/user-attachments/files/37016766/ssdiag.v0.9.14.post-unlock.txt)
[ssdiag v0.9.14 (pre-unlock).txt](https://github.com/user-attachments/files/37016767/ssdiag.v0.9.14.pre-unlock.txt)

### 原始证据 / Raw evidence

[loader (rebar-fail).log](https://github.com/user-attachments/files/37016772/loader.rebar-fail.log)
[loader.log](https://github.com/user-attachments/files/37016773/loader.log)

### 性能对比 / Performance comparison


Benchmarks:
torch=2.14.1+cu130 cuda=13.0
dev=NVIDIA GeForce RTX 2060 cc=7.5 vram=5GB
N=4096 iters=400 warmup=3

[loader (rebar-fail).log](https://github.com/user-attachments/files/37016662/loader.rebar-fail.log)
[loader.log](https://github.com/user-attachments/files/37016660/loader.log)
[ssdiag v0.9.14 (post-unlock).txt](https://github.com/user-attachments/files/37016661/ssdiag.v0.9.14.post-unlock.txt)
[ssdiag v0.9.14 (pre-unlock).txt](https://github.com/user-attachments/files/37016663/ssdiag.v0.9.14.pre-unlock.txt)

====LOCKED====

fp16: median=5.26ms FP=26.14 TFLOPS clock_med=1882/1980MHz power_med=157/161W relerr=0.0005 ok=True
bf16: median=37.35ms FP=3.68 TFLOPS clock_med=1830/1995MHz power_med=158/162W relerr=0.0037 ok=True
tf32: median=21.91ms FP=6.27 TFLOPS clock_med=1740/1965MHz power_med=154/158W relerr=0.0000 ok=True
fp32: median=21.93ms FP=6.27 TFLOPS clock_med=1740/1965MHz power_med=156/161W relerr=0.0000 ok=True

--------

====UNLOCKED====

fp16: median=3.48ms FP=39.49 TFLOPS clock_med=1650/1710MHz power_med=139/157W relerr=0.0005 ok=True
bf16: median=37.46ms FP=3.67 TFLOPS clock_med=1830/1995MHz power_med=158/162W relerr=0.0037 ok=True
tf32: median=21.78ms FP=6.31 TFLOPS clock_med=1740/1965MHz power_med=157/162W relerr=0.0000 ok=True
fp32: median=21.95ms FP=6.26 TFLOPS clock_med=1740/1965MHz power_med=156/160W relerr=0.0000 ok=True

--------

====UNLOCKED+GCP.TCP====

fp16: median=3.18ms FP=43.21 TFLOPS clock_med=1597/1965MHz power_med=141/156W relerr=0.0005 ok=True
bf16: median=33.90ms FP=4.05 TFLOPS clock_med=1785/1995MHz power_med=154/158W relerr=0.0038 ok=True
tf32: median=20.00ms FP=6.87 TFLOPS clock_med=1710/1980MHz power_med=156/170W relerr=0.0000 ok=True
fp32: median=20.15ms FP=6.82 TFLOPS clock_med=1687/1755MHz power_med=156/158W relerr=0.0000 ok=True

====UNLOCKED+GCP.TCP; 60% PWR====

fp16: median=3.80ms FP=36.15 TFLOPS clock_med=1260/1365MHz power_med=123/125W relerr=0.0005 ok=True
bf16: median=38.40ms FP=3.58 TFLOPS clock_med=1590/1950MHz power_med=122/124W relerr=0.0038 ok=True
tf32: median=23.13ms FP=5.94 TFLOPS clock_med=1470/1920MHz power_med=121/124W relerr=0.0000 ok=True
fp32: median=23.34ms FP=5.89 TFLOPS clock_med=1455/1905MHz power_med=121/123W relerr=0.0000 ok=True

### 限制条件与相关记录 / Limitations and related reports

My BIOS doesn't show A4G or ReBar options. After dumping some sections and reviewing `DSDT.dsl`, Gemini says that AML already has the 64-bit descriptor set up (`QWordAS(Mem)`, tag `0x8A`), but in the binary it's set to zero and depends on the firmware patching the placeholders at boot.
Probably it’s possible to enable it, but that’s beyond the scope of this project and would require a more in-depth analysis and patches on my part. If I ever do that, I’ll open a new issue to report if ReBar works on an Asus Sabertooth 990FX.