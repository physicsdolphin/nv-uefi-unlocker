### 工具版本 / Tool version

v2.2.1

### GPU 与平台 / GPU and platform

OS:      Windows 10 22H2 build 19045.7943
CPU:     AMD Ryzen 9 5950X 16-Core Processor             (family 25 model 0x21 stepping 0, 16 cores / 32 threads)
BOARD:   ASUS System Product Name (board: ASUSTeK COMPUTER INC. Pro WS X570-ACE)
BIOS:    4201 (04/26/2022)
CHASSIS: desktop/tower (SMBIOS chassis type 3)
GPU 1: NVIDIA GeForce RTX 3070 Ti
GPU 1 PCI: 10de:2482 SUBSYS 15817377 BDF 0b:00.0
GPU 1 family: ga10x (Ampere GA103/104/106/107) - IN-SCOPE (unlock transaction family)
GPU 1 VBIOS: 94.04.5a.40.3f (nvapi)
GPU 1 driver: 32.0.16.2101 (621.01), dated 10-19-2026; EnableGpuFirmware unset (LEGACY mode)
GPU 1 RTD3: EnableRuntimePowerManagement = absent (driver default: runtime D3 allowed) - a cleared canary pairs with this line; fix = FAQ #relock-winrtd3 / tools/disable-rtd3.ps1


### 操作过程 / Procedure

跑了两次，第一次和另一个兄弟一样忘了30s内按空格（过于沉迷阅读屏幕内容）……第二次成功。

### EFI 执行结果 / EFI execution result

成功。

### 系统内验证 / In-OS verification

正常进系统，无卡顿。

### 原始证据 / Raw evidence

部分日志：

preflight: PREFLIGHT: CSM not detected (pure UEFI boot)
tx: POST-FLR: verified (selectors survive AON)
gop_native: NATIVE-GOP: console rebound to the native GOP child
gop_native: NATIVE-GOP: pre-claim VGA subset empty (raw=0x300) - chain-2 cannot engage on this board; IO|MEMORY-only (0x300) is the usual shape, not proof of no legacy-VGA conflict
gop_native: NATIVE-GOP: IO|MEM decode Enable=SUCCESS
gop_native: NATIVE-GOP: complete (display path verified)
FINAL: transaction complete, all DMA released, bridge BME restored
CHAIN-BOUNDARY: LoadImage ok - OS loader image resident


### 性能对比 / Performance comparison

测试 | 精度路径 | 实测吞吐 | 说明
-- | -- | -- | --
FP16 GEMM N=4096 | Tensor Core | 80.95 TFLOPS | ✅ 解锁生效
FP16 GEMM N=8192 | Tensor Core | 79.17 TFLOPS | ✅ 一致
TF32 GEMM N=4096 | Tensor Core | 41.08 TFLOPS | ✅ 同步受益
FP32 GEMM N=4096 | 纯 SIMT（对照） | 11.39 TFLOPS | 对照组，不受解锁影响


### 限制条件与相关记录 / Limitations and related reports

_No response_
