# Issue #418 — ssdiag SDEV+VBS 误拒（registry 缺失 + WMI=0）与 ASUS ROG Flow Z13 / RTX 4090 Laptop（`2757`）USB4 eGPU v2.2.1 解锁 + GEMM 分享数据

来源：[Issue #418](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/418)（报告者 `ptxp2002-wq`，2026-12-29T19:39:38Z 提交；归档日期 2026-12-30）

## 结论先行

- **平台**：ASUS ROG Flow Z13 `GZ302EA`（AMD Ryzen AI Max+ 395 / Radeon 8060S，64 GiB，BIOS `GZ302EA.311` 2025-08-01）+ 外接 **RTX 4090 Laptop GPU（AD103M `10de:2757`，SUBSYS `213d:1043`，BDF `0000:63:00.0`，VBIOS `95.03.2b.00.31`）** 经 USB4 eGPU（`8086:5786` switch，位于 AMD `1022:158d` / `1022:158e` USB4 host router 后；`Usb4DeviceRouter Start=4`、`Usb4HostRouter Start=3`，RTD3 `EnableRuntimePowerManagement=0`）。
- **系统/工具**：Windows 11 26H2 `26300.10251` + NVIDIA 621.47（`32.0.16.2147`，LEGACY，`EnableGpuFirmware` unset）；Secure Boot off、HVCI off、SystemGuard off、`EnableVirtualizationBasedSecurity=0`、`hypervisorlaunchtype=off`、BIOS `SVM Mode=Disabled`；内部 507 MiB non-ESP FAT32 `U:`；`ssdiag 0.9.13`（rc6）与 `0.8.24`（v2.2.1）；官方 v2.2.1 loader 无本地修改。
- **Bug（主）**：`ssdiag` 在 `SDEV` ACPI 表存在且 registry `VirtualizationBasedSecurityStatus` 缺失（`None`）时 fail-closed 拒绝部署 `pmxdrv`；但同 boot elevated WMI `Win32_DeviceGuard.VirtualizationBasedSecurityStatus = 0`（Run 3：hypervisorlaunchtype=off + BIOS SVM disabled，`SecurityServicesRunning={0}`），属于误拒。Run 1（HVCI ON/SystemGuard ON）和 Run 2（HVCI OFF/SystemGuard OFF）WMI=2，拒绝符合预期。修复方向：仅 registry `None` + SDEV present 时查询 WMI；0/1 放行，2/查询失败/超时继续 fail-closed；见 `tools/ssdiag/main.rs` 与 #418 讨论。
- **分享数据（次）**：v2.2.1 loader 在 2757 USB4 eGPU 上解锁成功：`SS0=0x88888888`、`SS1=0x8`、`FEAT_PLM=0xffffffff`、`CANARY=intact`；进入 Windows 后保持（`Usb4DeviceRouter=4` + RTD3=0；`ssdiag` 拒绝不影响解锁，但阻断系统内寄存器读回）。同 boot GEMM 4096³（`cli-stressor-cuda-rs`）：FP16 **78.41 → 123.41 TFLOPS（1.57×；peak 144.60）**、BF16 **80.30 → 146.66（1.83×）**、TF32 **36.84 → 67.20（1.82×）**、FP32 对照 **22.78 → 22.14（0.97×）**，`val_fail=0`。

## 关键数据

### ssdiag 三态矩阵（报告者原表）

| Run | 设置 | WMI `VirtualizationBasedSecurityStatus` | `SecurityServicesRunning` | ssdiag 行为 |
|---|---|---|---|---|
| 1 | HVCI ON / SystemGuard ON | 2 | `{3,4}` | 拒绝（预期） |
| 2 | HVCI OFF / SystemGuard OFF / `EnableVirtualizationBasedSecurity=0` | 2 | `{0}` | 拒绝（预期） |
| 3 | `hypervisorlaunchtype=off` + BIOS SVM disabled | **0** | `{0}` | **误拒（应为 pass）** |

ssdiag 输出关键行（0.9.13，rc6）：

- `vulnerable-driver blocklist = ON`、`core isolation (HVCI) = OFF`、`HVCI runtime clear`、`Secure Boot = OFF`
- `VBS status (kernel readback) = unverified (registry value absent - WMI may still say 2; fail-closed below)`
- `Secure Launch (SystemGuard) = explicitly disabled`
- `SDEV table (ACPI) = PRESENT - the documented secure-PCI trigger half`
- `the "secure PCI" tier is armed (SDEV table + VBS RUNNING, per the docs).` / `The probe refuses before deploying anything`

### 分享数据（v2.2.1）

- Loader 结果：`SS0=0x88888888`、`SS1=0x8`、`FEAT_PLM=0xffffffff`、`CANARY=intact`；USB4 存活（`Usb4DeviceRouter=4`，RTD3=0）。
- GEMM 4096³（`cli-stressor-cuda-rs`，解锁前/后同 boot，`val_fail=0`）：

| 精度 | 解锁前 TFLOPS | 解锁后 TFLOPS | 倍数 |
|---|---:|---:|---:|
| FP16 | 78.41 | 123.41 | 1.57×（peak 144.60） |
| BF16 | 80.30 | 146.66 | 1.83× |
| TF32 | 36.84 | 67.20 | 1.82× |
| FP32（对照） | 22.78 | 22.14 | 0.97× |

## 限制与缺口

- Bug 为主项，报告时无附件（仅内联 ssdiag dump、WMI 表、loader 结果与 GEMM 数字）；完整 `ssdiag`/WMI 原始输出、`loader.log`、`tx.ini`、GEMM 原始输出未上传。
- 分享数据仅内联；无重复冷启、功耗/温度/长稳、S3/S4、其他模型/负载验证；eGPU USB4 拓扑的单点样本。
- `ssdiag` 误拒本身未写入/部署 pmxdrv，无硬件风险；v2.2.1 loader 解锁为易失覆盖、每次冷启动重放。
- #244 为反向案例（T14s：registry 缺失但 WMI=2），#265/#267 为原始矩阵测试；本 issue 是 registry 缺失且真实 VBS=off 的首个现场反例。

## 归档文件

| 文件 | 说明 | SHA-256 |
|---|---|---|
| [`issue-418-body.md`](issue-418-body.md) | 公开 issue 正文快照（报告者矩阵、ssdiag 输出、分享数据；无附件） | 见 `SHA256SUMS.txt` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — |

原始 issue：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/418>
