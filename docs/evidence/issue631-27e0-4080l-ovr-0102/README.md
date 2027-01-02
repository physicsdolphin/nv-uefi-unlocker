# Issue #631 — ASUS ROG Strix SCAR 18 G834JZ + RTX 4080 Laptop（AD104 `10de:27e0`）：rc8 解锁 + OVR 58→60 SM / 7680 shaders（2027-01-02）

来源：[Issue #631](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/631)（报告者 `uyujkk`，2027-01-01T22:41:42Z 提交，2027-01-01T23:13:35Z 追评同机 A/B；原 labels `report`，归档时补 `documentation`, `ada`, `mobile`；1 条评论；正文英文）。**没有附件**：报告者明确说明完整 loader.log/Windows 日志/GPU-Z 截图含个人路径等未上传，正文含关键摘录与转录数值。评论已另存 `comments.md`。

## 结论先行

- **卡与平台**：ASUS ROG Strix SCAR 18 G834JZ（board `G834JZ`，BIOS `G834JZ.334`），Intel Core i9-13980HX，32 GiB DDR5-4800；NVIDIA GeForce RTX 4080 Laptop GPU，**AD104 A1**，`10DE:27E0`，SUBSYS `1043:21ED`，BDF `01:00.0`，VBIOS `95.04.3C.00.72`，12 GiB Samsung GDDR6 192-bit，ReBAR enabled；Windows 11 26H2 `26300.10251` + NVIDIA **621.40**（`32.0.16.2140`，**LEGACY**，`EnableGpuFirmware` unset）；dGPU-direct（Ultimate），内屏在独显；RTD3 保持驱动默认允许；Secure Boot OFF，CSM 未核实；未刷 VBIOS/BIOS。
- **厂态拓扑**：5 GPC，**29/30 TPC = 58/60 SM（7424/7680 CUDA）**；`GPC0` 恰有 1 个 plain RECONF TPC（`RECONF=1 STATUS=1 OVR=0`），GPC1–4 无切口，0 DEF/0 fuse-OFF；`ssdiag` 判为可 OVR 的 RECONF，而非 fuse/受保护缺陷。
- **EFI（官方 v2.3.0-rc8，无源码修改）**：`ssdiag 0.9.16` 首次启用临时探针驱动报 Win32 1018，稍后重试成功（原因未定位）。`make-usbroot.ps1 -Family ad102 -UtilsSource local -NoInstallPrompt -NoMarkerPrompt` 用本地 621.40 固件制备（zip SHA-256 `8DB401AF803B3CB2959B07609F132F9182CB1316F2FDF25B0FCD1A74F23AAF40`，10 文件逐 SHA 对比一致）；`tx.ini` 仅 `quadro = false`、`rebar = 0/0`；一次性 UEFI USB 启动并手工确认，无 marker/自动重放。POST-GOP：`FEAT_PLM=0xffffffff`、`SS0=0x88888888 SS1=0x8 READOUT_1=0`、`XVE_PLM=0xffffffff`、`RECONFIG_PLM=0xffffffff`、`FINAL` DMA 释放/BME 恢复、chainload 到 `StartImage`。
- **Windows 二次确认 + OVR**：进系统后 `ssdiag` 读回 `VERDICT [ada]: UNLOCKED`、`CANARY: intact + SS live`（交棒后无复位/改写）、`RECONFIG_PLM OPEN`；初始 `ssdiag 0.9.16 --ovr-race --sync-wpr --gpc 0 --select 27e0` 三阶段读回一致，`final OVR=0x1 STATUS=0x0 PMC_BOOT_0=0x194000a1`、PnP `status=0x0180600a problem=0`、`RESULT=RACE-OK`，临时服务已移除。GPU-Z 2.60.0：**7680 Unified shaders / 80 ROP / 240 TMU / 12 GiB / 192-bit / 432.0 GB/s**，CUDA/OpenCL/DirectCompute 勾选。
- **追评同机 A/B（跨 boot，先解锁会话后 stock 普通 boot）**：PyTorch 2.9.1+cu128 / CUDA 12.8 / Python 3.13.5，8192³ GEMM，seed 1234，5 次预热 + 5 轮 ×20 GEMM 中位；SM 计数 58→60（PyTorch、GPU-Z、CUDA Driver API 三源一致）。结果：FP32 **20.36→21.47 TFLOPS（+5.45%）**、TF32 **33.29→54.02（+62.27%）**、FP16→FP32 **66.56→103.87（+56.05%）**、BF16→FP32 **67.95→109.20（+60.71%）**。实际 kernel 名未 profile；仅有限值检查，无独立数值参考；Time Spy 解锁 Graphics 19,171（旧 stock 同为 19,171 但版本/警告不同），不构成受控图形 A/B。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-631-body.md` | 8,977 | Issue 正文全文（英文/中文） |
| `comments.md` | 4,173 | 报告者 2027-01-01T23:13:35Z 同机 A/B 追评全文 |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

## 限制条件

- **无原始日志/截图附件**（隐私原因）；EFI 事务完成本身不当作 CUDA 核心增加的证明，但同 boot ssdiag、GPU-Z 与 CUDA Driver API SM 计数、跨 boot GEMM 相互印证。
- 跨 boot A/B 未匹配频率/功耗：GPU-Z 显示 boost 解锁 2280 MHz / 显存 2250 MHz vs stock 2330 / 2275 MHz；实际平均负载时钟、功耗、温度、利用率未记录；每状态仅 1 批（5 轮中位）；无 FP16 累加/raw MMA 对照、无长稳/数值正确性/全 SM 物理覆盖观测。
- OVR 为运行时状态；关机/重启后、睡眠/RTD3/MUX 切换、驱动重载/自动重放均未测试；仅单机单卡。
- 首次 `ssdiag` 探针驱动 Win32 1018 原因未定位。

## 关联

- 同 `27e0`：#242（Lenovo Legion Pro 7 16IRX9H 交棒挂起，仍开放）、#252（MSI Vector 16 HX 27a0）、[D#307](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/307)（ASUS ROG Strix G733PZ 首个 `27e0` 成功点）；AD104 OVR：#396（桌面 `2786`）、#414/#419/#549（`2783`）。
- 兼容性矩阵：`docs/compatibility{,.en}.md` AD104 节；社区报告：`docs/community-reports{,.en}.md`。
