### 工具版本 / Tool version

v2.3.0-rc6  使用官方 Release 版本，未修改解锁程序源码，仅在 tx.ini 中添加 tpc_unlock = all-off。

### GPU 与平台 / GPU and platform

**GPU 信息：**

- 显卡：Gigabyte NVIDIA GeForce GTX 1660 SUPER
- GPU：TU116 A1
- PCI Device ID：10DE 21C4
- Subsystem ID：1458 4012
- 显存：6 GB GDDR6（Micron）
- 显存位宽：192-bit
- 显存带宽：336 GB/s
- VBIOS：90.16.42.00.8A
- 默认核心频率：1530 MHz
- 默认 Boost 频率：1800 MHz
- 默认显存频率：1750 MHz
- 默认功耗上限：125 W
- 最大可调功耗上限：150 W
- 无 VBIOS 刷写及物理硬件修改。

**平台信息：**

- CPU：Intel Core i5-13600KF
- 主板：MSI MPG B760I EDGE WIFI DDR4
- 主板 BIOS 版本：未记录
- OS：Windows 10 x64
- NVIDIA Driver：621.47 DCH WHQL（32.0.16.2147）
- GSP Firmware：620.85.01
- GPU-Z：2.71.0
- PCIe：3.0 x16
- ReBAR：Disabled
- 启动方式：通过主板一次性启动菜单选择 UEFI USB 启动项。
- Secure Boot / CSM：未单独记录。
- 显示器接口及其他 GPU 配置：未单独记录。

### 操作过程 / Procedure

1. 下载 nv-uefi-unlocker v2.3.0-rc6 官方发行版。
2. 将 NVIDIA 驱动从 560.94 更新至 621.47 WHQL。
3. 在对应显卡的注册表项中设置 EnableGpuFirmware = 1，重启后确认 GSP Firmware 正常启用，版本为 620.85.01。
4. 使用管理员 PowerShell 执行：

```powershell
.\make-usbroot.ps1 -Family 16 -InstallTo D:\
```

5. 其余生成选项保持默认，成功生成 TU11x payload，GSP gate 检查通过。
6. 在启动盘的 tx.ini 中添加：

```ini
tpc_unlock = all-off
```

7. 重启计算机，通过主板一次性启动菜单选择 UEFI USB 启动项。
8. 进入解锁程序后按 Enter 执行事务。
9. 等待解锁程序完成相关操作并交接至 Windows。
10. 进入 Windows 后，使用 GPU-Z、CUDA SM 探针及稳定性测试工具验证解锁结果。

整个过程未刷写显卡 VBIOS，未修改解锁程序源码，也未对显卡进行物理硬件修改。

### EFI 执行结果 / EFI execution result

EFI 解锁事务成功完成。

解锁前的资源状态：

- GPU：TU116
- GPC：3
- TPC：11/12
- SM：22/24
- GPC0 存在一个被屏蔽的 TPC。
- GPC0 STATUS：0x31
- OPT：0x1
- CTRL：0x0
- DEFECTIVE：0x0
- DISABLE_CP：0x0

执行过程中观察到以下阶段验证通过：

- TPC-EDIT：verified
- POST-FLR：verified
- POST-GOP：intact
- Transaction：complete

事务完成后正常交接至 Windows，未在 EFI 阶段观察到明显异常。

预期恢复 1 个 TPC（2 SM），使 TU116 的全部 12 个 TPC、24 个 SM 可用。

EFI 阶段完成情况与 Windows 内实际资源验证分别记录，最终解锁结果以操作系统内的验证为准。

### 系统内验证 / In-OS verification

### Windows 与驱动状态

EFI 解锁完成后，Windows 正常启动，NVIDIA 驱动正常加载，
能够正常进行 CUDA 计算、3D 图形渲染及显存测试。

### GPU-Z 验证

使用 GPU-Z 2.71.0 对解锁前后的硬件资源进行比较：

| 参数 | 解锁前 | 解锁后 |
| --- | ---: | ---: |
| TPC | 11 | 12 |
| SM | 22 | 24 |
| CUDA Cores | 1408 | 1536 |
| TMU | 88 | 96 |
| ROP | 48 | 48 |
| Texture Fillrate | 158.4 GTexel/s | 172.8 GTexel/s |
| Pixel Fillrate | 86.4 GPixel/s | 86.4 GPixel/s |
| 显存带宽 | 336 GB/s | 336 GB/s |

<img width="387" height="540" alt="解锁前GPUZ" src="https://github.com/user-attachments/assets/62929701-6264-4667-a644-07355cc9eaf8" />
<img width="387" height="538" alt="解锁后GPUZ" src="https://github.com/user-attachments/assets/2f64a71a-8638-469f-aa1c-db5a8e188dae" />

### ssdiag 验证

解锁后在 Windows 内运行 ssdiag，确认：

- Canary A/B: intact
- GPC0: 4 TPCs
- GPC1: 4 TPCs
- GPC2: 4 TPCs
- Total: 12 TPCs / 24 SMs
- PCIe: Gen3 x16
- Secure Boot: ON

完整 ssdiag 输出见原始证据附件。

### CUDA 计算验证

| 测试项目 | 测试结果 |
| --- | --- |
| CUDA SM 执行覆盖率 | 24/24 SM |
| FP32 逐 SM 正确性测试 | 1000 轮，无错误 |
| 扩展 CUDA 计算测试 | 1800 秒，无错误 |

### OCCT 稳定性验证

| 测试项目 | 持续时间 | 错误数 |
| --- | ---: | ---: |
| 3D Adaptive - Steady (Extreme) | 30 min | 0 |
| 3D Adaptive - Variable | 30 min | 0 |
| 3D Adaptive - Switch | 30 min | 0 |
| VRAM | 60 min | 0 |
| 合计 | 150 min | 0 |

结合 30 分钟扩展 CUDA 计算测试，
主要稳定性测试累计 180 分钟，均未检测到错误。

### 验证结论

GPU-Z、ssdiag 寄存器读回、CUDA SM 执行覆盖率、
逐 SM 计算正确性测试及 OCCT 测试结果相互印证。

解锁后新增的 2 个 SM 能够实际参与 CUDA 计算，
而不仅是驱动报告或 GPU-Z 显示的资源数量发生变化。

在上述测试条件下，未发现稳定性或计算正确性问题。

### 原始证据 / Raw evidence

原始测试证据如下：

### EFI 与系统诊断

- loader.log：EFI 解锁事务原始日志（待附）。
- ssdiag.txt：Windows 内 GPU 诊断输出（待附）。

### GPU-Z 截图

- 解锁前：1408 CUDA Cores，48 ROPs / 88 TMUs。
- 解锁后：1536 CUDA Cores，48 ROPs / 96 TMUs。

### CUDA 验证

- 原版 cuda_sm_probe.py 执行结果。
- 逐 SM FP32 正确性测试 JSON 报告（8、100、1000 轮）。
- 扩展 CUDA 计算测试 JSON 报告（10 秒、60 秒、1800 秒）。
- 自行改写的 CUDA 测试脚本源码。

### OCCT 稳定性测试

- 3D Adaptive 极限稳定负载 30 分钟截图。
<img width="1920" height="1080" alt="image" src="https://github.com/user-attachments/assets/ecb4c09c-6c0b-4db3-85b3-ae78e5efbc44" />

- 3D Adaptive 变化负载 30 分钟截图。
<img width="1920" height="1041" alt="image" src="https://github.com/user-attachments/assets/e56d4627-8c69-44b5-8ce7-0177f151a5bc" />

- 3D Adaptive 切换负载 30 分钟截图。
<img width="1920" height="1040" alt="image" src="https://github.com/user-attachments/assets/540f26a3-cf6f-4f55-921c-d376a0ebf2e6" />

- VRAM 80% 容量测试 60 分钟截图。
<img width="1920" height="1042" alt="image" src="https://github.com/user-attachments/assets/d9ef8e32-720a-4ee6-afec-ef0e0085f30a" />

### 3DMark 性能测试

- 解锁前 Time Spy 成绩截图。
<img width="1385" height="874" alt="解锁前" src="https://github.com/user-attachments/assets/ed4ea6f5-5580-4733-a1be-7be303d5a475" />

- 解锁并提高功耗墙后 Time Spy 成绩截图。

<img width="1416" height="893" alt="解锁解功耗墙" src="https://github.com/user-attachments/assets/437f0a07-d088-4a76-a1a5-d5fe302e460a" />

[ssdiag.txt](https://github.com/user-attachments/files/37048387/ssdiag.txt)
[loader.log](https://github.com/user-attachments/files/37048388/loader.log)

[cuda_sm_probe.py](https://github.com/user-attachments/files/37048402/cuda_sm_probe.py)
[cuda_sm_stress_v2.py](https://github.com/user-attachments/files/37048400/cuda_sm_stress_v2.py)
[cuda_sm_check.py](https://github.com/user-attachments/files/37048401/cuda_sm_check.py)

### 性能对比 / Performance comparison

使用 3DMark Time Spy v1.2 进行性能对比。

两组测试均使用 NVIDIA 621.47 WHQL 驱动，
未设置额外的核心或显存频率偏移。

### 测试配置

| 参数 | 原始状态 | 解锁＋提高功耗墙 |
| --- | ---: | ---: |
| TPC | 11 | 12 |
| SM | 22 | 24 |
| CUDA Cores | 1408 | 1536 |
| TMU | 88 | 96 |
| ROP | 48 | 48 |
| 显存带宽 | 336 GB/s | 336 GB/s |
| Power Limit | 125 W (100%) | 150 W (120%) |
| Core Clock Offset | 0 MHz | 0 MHz |
| Memory Clock Offset | 0 MHz | 0 MHz |

### 测试结果

| 项目 | 原始状态 | 解锁＋提高功耗墙 | 变化 |
| --- | ---: | ---: | ---: |
| Time Spy 总分 | 6640 | 7069 | +6.46% |
| Graphics Score | 6004 | 6423 | +6.98% |
| CPU Score | 16651 | 16441 | -1.26% |

### 性能分析

- TPC 数量增加 9.09%。
- SM 数量增加 9.09%。
- CUDA Cores 数量增加 9.09%。
- TMU 数量增加 9.09%。
- Time Spy 显卡分数提升 6.98%。
- Time Spy 总分提升 6.46%。

实际性能提升低于 CUDA 计算资源增幅，
可能与 GPU Boost 频率、显存带宽及其他未同步增加的硬件资源有关。

### 测试说明

- 两组测试均未进行额外的核心及显存超频。
- 本组对比同时包含 SM 解锁与功耗上限提高，
  因此不能将全部 6.98% 的性能提升单独归因于 SM 解锁。
- 两组成绩均为各自配置下的单次测试结果，
  未进行多次重复测试取平均值。
- 解锁前后为不同启动状态。
- 性能测试与底层寄存器 read-back 是否来自同一次启动，
  未单独记录。

### 原始状态 Time Spy 成绩截图
<img width="1385" height="874" alt="解锁前" src="https://github.com/user-attachments/assets/fb2e8fe9-cd98-419b-8783-2d31c22c86e3" />

### 解锁＋提高功耗墙后 Time Spy 成绩截图
<img width="1416" height="893" alt="解锁解功耗墙" src="https://github.com/user-attachments/assets/13d7e395-f6b1-4feb-b00e-e15d5bd59c66" />

### 限制条件与相关记录 / Limitations and related reports

### 相关报告

参考 Issue #490：

https://github.com/physicsdolphin/nv-uefi-unlocker/issues/490

本报告提供了另一张 Gigabyte GTX 1660 SUPER（TU116）在 Windows 10、NVIDIA 621.47 驱动及 GSP Firmware 620.85.01 环境下成功解锁 1 TPC（2 SM）的实测案例。

除 GPU-Z 资源识别和 3DMark 性能验证外，本报告进一步提供了逐 SM CUDA 执行覆盖率、FP32/INT32 计算正确性、共享内存测试以及 OCCT 图形和显存稳定性测试结果。

### 局限性

- 本次测试仅针对单张 GTX 1660 SUPER，不能保证其他 TU116 芯片具有相同的解锁能力。
- 未验证所有 CUDA 指令及硬件功能。
- 扩展 CUDA 测试未独立记录整个测试期间的 GPU 利用率，因此不能确认 GPU 全程满载。
- VRAM 测试使用 80% 显存容量，不能保证覆盖全部物理显存地址。
- 尚未进行长期日常使用及多款实际游戏的稳定性验证。
- 性能对比同时包含解锁和功耗上限提高的影响。
- 解锁属于易失性修改，不涉及永久修改 VBIOS 或物理熔丝。
- 未系统验证不同驱动版本、Secure Boot、ReBAR、睡眠唤醒及不同复位方式对解锁状态的影响。

目前的测试结果表明，该显卡成功恢复了 1 个 TPC（2 SM），全部 24 个 SM 均可实际执行 CUDA Kernel，并通过了本次计算正确性、图形及显存稳定性测试。

感谢项目作者及社区提供的工具与技术支持。