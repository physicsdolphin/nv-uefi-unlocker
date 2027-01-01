### 工具版本 / Tool version

v2.3.0-rc7

### GPU 与平台 / GPU and platform

GPU: NVIDIA GeForce RTX 2060
PCI Device ID: 10DE:1F15
GPU architecture: Turing (TU106)
Operating system: Windows 11 Pro 26H2
NVIDIA driver: 617.14
GSP firmware: 615.78.02
Motherboard: ASUS FA506IV
CPU: AMD Ryzen 7 4800H with Radeon Graphics   
Secure Boot: Disabled
GSP firmware mode: Enabled

### 操作过程 / Procedure

Used the v2.3.0-rc7 release and prepared a USB boot device using the Windows PowerShell scripts.

Configured tx.ini in the USB root:

i_know_what_i_am_doing = 5
gpc_unlock = all-off
tpc_unlock = all-off
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi

### EFI 执行结果 / EFI execution result

[loader.log](https://github.com/user-attachments/files/37069972/loader.log)

The unlock transaction completed successfully.

The GPU configuration reported before the TPC unlock was:
1920 CUDA cores
30 SM
240 Tensor cores

48 ROPs
120 TMUs

After the unlock, the reported configuration changed to:
2304 CUDA cores
36 SM
288 Tensor cores

48 ROPs
144 TMUs

This represents a 20% increase in the reported SM, CUDA core and Tensor core counts.

### 系统内验证 / In-OS verification

Windows boots successfully after the EFI transaction.

GPU configuration after unlock:

CUDA cores: 2304

SM: 36

Tensor cores: 288

ROPs: 48

TMUs: 144

<img width="1138" height="519" alt="infoAFTERovercklocking" src="https://github.com/user-attachments/assets/d81f6e66-e653-40f6-986e-3c2a55da8c27" />
<img width="1141" height="521" alt="infoVORovercklocking" src="https://github.com/user-attachments/assets/8257371b-07a1-4ce3-a4db-6c4ce57d4740" />

### 原始证据 / Raw evidence

<img width="388" height="539" alt="nv1" src="https://github.com/user-attachments/assets/de14738e-d377-4f84-8b1d-c50a371290eb" />
<img width="388" height="539" alt="nv1after" src="https://github.com/user-attachments/assets/568a63e4-422e-45bd-ac31-4cf0d3a37c68" />

### 性能对比 / Performance comparison

_No response_

### 限制条件与相关记录 / Limitations and related reports

_No response_
