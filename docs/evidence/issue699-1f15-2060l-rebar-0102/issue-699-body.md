### 工具版本 / Tool version

v2.3.0-rc7 (release build)

### GPU 与平台 / GPU and platform

- GPU: NVIDIA GeForce RTX 2060 6 GB Laptop, TU106, 10de:1f15, subsystem 1d05:1097, not modified, 90 W limit
- VBIOS: 90.06.5c.00.07
- System: Monster Tulpar T7 V20.2 (Tongfang GK7MR0R), i7-10750H, AMI BIOS N.1.14
- OS / driver: Windows 11 Pro build 26300, 621.47
- Display: built-in screen, MUX set to the NVIDIA card only
- Boot: USB card reader from the boot menu, Secure Boot off, CSM off, Fast Startup off, no Above 4G Decoding option in the BIOS menus I could see

### 操作过程 / Procedure

Run A, cores only (`tx.ini`):
```
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
tpc_unlock = all-off
i_know_what_i_am_doing = 10
```
Run B, cores plus ReBAR: the same file, but with
```
chain_target = \ARACLAR\rebar197\BOOTX64.EFI
```
That file is the unmodified Scorpion's Rebar 1.9.7. Its menu comes up after the unlock, Enter opens the window and starts Windows. The built-in `rebar` arm was not used.

My very first attempt, without `i_know_what_i_am_doing`, ended at the key prompt because no key was seen. I cannot say whether the keyboard was not read or I did not press in time. The armed countdown solved it.

### EFI 执行结果 / EFI execution result

Excerpts, shortened; the full log is attached.
```
TPC-EDIT: STATUS before=[0x1,0x2,0x1,0x0,0x0,0x0,0x0] after=[0x0,0x2,0x0,0x0,0x0,0x0,0x0] active_tpcs=15->17 active_sms=30->34
TPC-EDIT: DEFECTIVE before=[0x0,0x2,0x0,0x0,0x0,0x0,0x0] after=[0x0,0x2,0x0,0x0,0x0,0x0,0x0]
TPC-EDIT: RESULT OK - active TPC 15 -> 17, SM 30 -> 34
HANDOFF-OUT: canary=intact | tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008 | tu10x:unlock=true
```
Two TPCs (GPC0.TPC0, GPC2.TPC0) came back. GPC1.TPC1 is marked defective and was left off.

### 系统内验证 / In-OS verification

- NVML reports 2176 cores, CUDA reports 34 SMs (1920 / 30 before).
- Own CUDA integer test, 26 s at full load: all 34 SMs scheduled, every result matches the CPU reference. Passed in run A and in run B.
- Run B: `nvidia-smi` shows BAR1 Total 8192 MiB together with the 2176 cores.
- No nvlddmkm, TDR, WHEA or bugcheck events in either run.
- `ssdiag`: not run, so the tensor side is not verified.

### 原始证据 / Raw evidence

`loader.log` of run B is attached. One disk identifier is redacted, nothing else was changed.

[loader.log](https://github.com/user-attachments/files/37101913/loader.log)

### 性能对比 / Performance comparison

Days Gone, same save and spot, 60 s, measured with Scorpion's Rebar Games 1.9.7, driver ReBAR setting Off. One run each.

| | fps | slowest 1% | BAR1 |
|---|---|---|---|
| 1920 cores | 75.3 | 54.7 | 8 GiB |
| 2176 cores | 80.6 | 51.7 | 256 MiB |

About +7% average fps, no gain in the slowest 1%. The same CUDA integer test went from 5.32 to 5.96 (10^12 operations per second, +12%). In The Witcher 3, run B, turning the driver's ReBAR setting on did not help (69.2 fps off, 55.7 to 66.6 on).

### 限制条件与相关记录 / Limitations and related reports

- Not verified: sleep/resume, long sessions, tensor performance. Sleep is switched off on this machine.
- Not measured: Days Gone in run B (cores and ReBAR together), and The Witcher 3 with 1920 cores. So the fps gain from the cores is shown in one game only.
- Each run B session so far is short, about 26 minutes including four measured runs.
- #467 is the same device ID on a Lenovo Legion, where unlocking TPCs ended in 0x116. A later comment there reports success on the same laptop model. This report is another working 10de:1f15, on a different laptop.
- #558 showed the two-stage chain with Scorpion's Rebar on a desktop with Linux. What this report adds is the same chain on a laptop with Windows 11 and without Above 4G Decoding.

I ran the tests myself; this text was written with the help of an AI assistant.
