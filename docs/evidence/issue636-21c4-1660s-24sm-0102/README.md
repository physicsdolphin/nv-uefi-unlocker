# Issue #636 — Gigabyte GTX 1660 SUPER（TU116 `10de:21c4`）：rc7 `tpc_unlock=all-off` 22→24 SM / 1408→1536 CUDA（2027-01-02）

来源：[Issue #636](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/636)（报告者 `robikrobik386-lang`，2027-01-01T23:37:48Z 提交；原 labels `report`，归档时补 `documentation`, `TU11X`, `desktop`；0 条评论；正文英文）。附件 4 个已归档：`gpu-z-before.png`、`gpu-z-after.png`、`loader-redacted.txt`（71,462 B）、`ssdiag-before-excerpt.txt`。

## 结论先行

- **卡与平台**：Gigabyte GeForce GTX 1660 SUPER 6GB，**TU116 A1**，`10DE:21C4`，SUBSYS `1458:4013`，VBIOS `90.16.4F.00.5F`，6 GB Hynix GDDR6 192-bit；AMD Ryzen 5 5500（6C/12T）+ Gigabyte A520M K V2（BIOS `FA`，2023-08-08）+ 16 GB DDR4-3200；Windows 11 26H2 `26300.10251` + NVIDIA **621.47**（LEGACY，`EnableGpuFirmware` unset）；Secure Boot Disabled、CSM Present、ReBAR Disabled、PCIe 3.0 x16、单显无核显、150 W 功耗上限（默认 125 W）；FAT32 U 盘 UEFI 启动。
- **过程**：官方 **v2.3.0-rc7** 无源码修改；`make-usbroot.ps1` 自动识别 TU11x `10DE:21C4`；`tx.ini` 仅 `tpc_unlock = all-off`（无 `gpc_unlock`、无 marker、无 GSP 注册表改动、无 VBIOS 修改）；F12 一次性菜单启动 Partition 1，Space 确认一次成功并链回 Windows。未出现 maker 警告所需的 `EnableGpuFirmware` 改动。
- **EFI 结果（`loader-redacted.txt`）**：`10de:21c4` TU11x 标准流程（四门金标 + fuse-shadow/Gen3 + clean post-Gen3 FLR，无 FEAT/SS selector 写）；payload `v67-tu11x` 64,000 B `fnv1a32=0xe85c5bef` 匹配；`booter_load_tu11x.bin` 58,968 B；`FWSEC WPR2 verified`；booter fired/executed；`TPC-EDIT: RESULT OK - active TPC 11 -> 12, SM 22 -> 24`（解锁块 `GPC0.TPC0`，3 GPC × 4 TPC 物理拓扑）；`POST-FLR: verified (clean FLR + TU11X-GEN3 fuse shadows active, Gen3 capability present; four PLM gates kept open)`；`FINAL: transaction complete, all DMA released, bridge BME restored`；成功交棒 Windows Boot Manager。
- **系统内验证**：Windows 启动、驱动正常、无 Code 43、显示正常；GPU-Z 2.72.0 与 CUDA Driver API 确认 **1408→1536 CUDA、22→24 SM、11→12 TPC、88→96 TMU、Texture Fillrate 161.0→175.7 GTexel/s**，CUDA Driver API 独立确认 24 active SM；解锁后未跑 `ssdiag`；维护前 `ssdiag 0.8.24` 摘录仅有 `PMC_BOOT_0=0x168000a1`、DEF/CP 全 0 与 `TPC_GPC` 原始行（0x31/0x30/0x30…），非完整双态读回。
- **性能**：Far Cry 4 解锁后 GPU 利用率 100%、1890 MHz、显存 1750 MHz、板功耗 147.5 W（150 W 上限）；理论 shader 增量 +9.09%；**无受控前后 FPS 基准**，未测长稳/睡眠/温度/功耗对照；报告者注明解锁前已有偏高温度。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-636-body.md` | 4,010 | Issue 正文全文（英文） |
| `gpu-z-before.png` | 53,435 | 解锁前 GPU-Z 截图（1408 CUDA / 22 SM） |
| `gpu-z-after.png` | 50,421 | 解锁后 GPU-Z 截图（1536 CUDA / 24 SM） |
| `loader-redacted.txt` | 71,462 | 报告者脱敏后的 EFI loader 日志 |
| `ssdiag-before-excerpt.txt` | 673 | 解锁前 `ssdiag 0.8.24` 只读摘录 |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

原始附件链接：`loader-redacted.txt` https://github.com/user-attachments/files/37090242/loader-redacted.txt ，`ssdiag-before-excerpt.txt` https://github.com/user-attachments/files/37090243/ssdiag-before-excerpt.txt ，图片 `62fd6764-0364-4eb5-b6a3-0f796995b5e1` / `b0cd117e-5ddd-49e8-a057-006e0cfae215`。

## 限制条件

- 解锁后无 `ssdiag` 寄存器读回，EFI 侧只有脱敏 loader 日志 + GPU-Z/CUDA API 计数；单卡单次。
- 无受控游戏/计算 A/B、无长稳、S3/S4/睡眠、温度/功耗/时钟记录；温度基线偏高。
- 150 W 上限为用户设置（默认 125 W）；4 GB 显存/PCIe 3.0 未变，ReBAR 未启用（`[FAIL] ReBAR` 属预期），不代表 `21c4` 其他平台均可复现。

## 关联

- 同 `21c4`：#280（首个 `21c4` EFI 三证 + Windows Code 43）、#497（Gigabyte 1660 SUPER，Win10 + GSP，22→24 SM + 同 boot ssdiag UNLOCKED，Time Spy +6.98%）、#413（`2187` 1650 SUPER 标准 TU11x 首个实机）。
- 兼容性矩阵：`docs/compatibility{,.en}.md` TU116/TU117 节；社区报告：`docs/community-reports{,.en}.md`。
