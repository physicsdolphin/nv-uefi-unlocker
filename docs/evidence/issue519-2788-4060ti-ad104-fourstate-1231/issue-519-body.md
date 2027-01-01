# Issue #519: [Report] 4060Ti(AD104) on Windows 11 26H2, successfully unlocked Tensor, Quadro and SMs. / 4060Ti（AD104）在Windows 11 26H2上运行，成功解锁张量性能、Quadro以及流处理器。

- Author: @ChangTan123
- Created: 2026-12-31T15:25:08Z
- URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/519
- State: OPEN
- Labels: `documentation`, `report`, `ada`, `desktop`
- Archived: 2027-01-01

## Original body

### 工具版本 / Tool version

v2.3.0-rc7

### GPU 与平台 / GPU and platform

## GPU 与平台 / GPU and platform

- **GPU：** NVIDIA GeForce RTX 4060 Ti 8 GB，AD104 刷新版，`10de:2788`，SUBSYS `187610DE`，BDF `2f:00.0`；VBIOS `95.04.6c.00.00`；8188 MiB（驱动）/8192 MiB（GPU-Z），128-bit GDDR6；无改卡、无改 VBIOS。
- **CPU / 主板 / BIOS：** AMD Ryzen 9 5950X；MSI MEG X570 GODLIKE（MS-7C34）；BIOS `1.L0`（06/30/2023）；32 GiB RAM。
- **OS / 驱动：** Windows 11 26H2 Build 26300.10251；NVIDIA **617.14**（`32.0.16.1714` legacy，2026-09-17）；160 W 默认功耗墙。
- **显示 / 多卡：** 单张 4060 Ti 直连显示，主机无核显；无多卡/eGPU。GPU-Z：`PCIe x8 4.0 @ x8 4.0`。
- **启动 / 安全：** 从内部 NVMe 上的 16 GiB FAT32 **F: 数据分区**（非 ESP）通过 F11 一次性 UEFI 入口冷启动；不设默认启动项、不改 BootOrder/ESP。Secure Boot **OFF**；CSM **未知**；ReBAR **Enabled**，BAR1 8192 MiB；HVCI ON / runtime clear。



### 操作过程 / Procedure

本次试验分为三部分：仅解锁张量计算、仅解锁核心、同时解锁张量和核心。详细实验流程见后文回复。

### EFI 执行结果 / EFI execution result

本次试验分为三部分：仅解锁张量计算、仅解锁核心、同时解锁张量和核心。详细实验流程见后文回复。

### 系统内验证 / In-OS verification

本次试验分为三部分：仅解锁张量计算、仅解锁核心、同时解锁张量和核心。详细实验流程见后文回复。

### 原始证据 / Raw evidence

本次试验分为三部分：仅解锁张量计算、仅解锁核心、同时解锁张量和核心。详细实验流程见后文回复。

### 性能对比 / Performance comparison

无解锁基准、解锁张量、解锁核心、解锁张量和核心构成四象限对照。详见后续回复文章。

### 限制条件与相关记录 / Limitations and related reports

_No response_
