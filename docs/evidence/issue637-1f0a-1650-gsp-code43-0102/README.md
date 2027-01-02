# Issue #637 — ASUS TUF GTX 1650 OC（TU106 `10de:1f0a`）：rc7 `tpc_unlock=all-off` 14→24 SM；GSP off Code 43 / GSP on 正常（2027-01-02）

来源：[Issue #637](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/637)（报告者 `LucasLeal96`，2027-01-01T23:49:55Z 提交；原 labels `report`，归档时补 `documentation`, `TU10X`, `desktop`；0 条评论；正文英文）。附件 3 个已归档：`loader.log`（69,446 B，失败轮 GSP-off 的日志）、`gpu-z-before.png`、`gpu-z-after.png`。

## 结论先行

- **卡与平台**：ASUS TUF Gaming GeForce GTX 1650 OC，**TU106-A1**，4 GB GDDR6 Micron，`10de:1f0a` / `1043:879b`，VBIOS `90.06.5E.00.74`（未刷）；Gigabyte H310M H 2.0（BIOS `F12`）+ Intel Core i5-9400F（无核显）+ 32 GB DDR4；Windows 11 26H2 `26300.10251` + NVIDIA **621.47**（`32.0.16.2147`）；单卡，无硬件改卡、无 ReBAR 改动。
- **两次尝试（同 U 盘、同 `tx.ini`）**：官方 **v2.3.0-rc7**；`make-usbroot.ps1 -Family tu10x -Tu10xPayload all-gates -Out .\usbroot -NoInstallPrompt`；`tx.ini` 仅 `tpc_unlock = all-off`（未设 `gpc_unlock`）。
  - **Attempt 1（GSP off，Code 43）**：`nvidia-smi -q` 显示 `GSP Firmware Version: N/A`；EFI 事务完成；Windows 低分辨率、Code 43、`nvidia-smi` 无法通信；重装 621.47 无效；彻底断电断 AC ~60 s 后恢复出厂 896 shaders。
  - **开启 GSP**：运行 `enable-turing-unlock.ps1`（`EnableGpuFirmware=1`），不插 U 盘重启，确认 GSP `620.85.01`。
  - **Attempt 2（GSP on）**：同盘同 `tx.ini`，EFI 事务完成，Windows 正常启动，游戏可用。
- **EFI（`loader.log` 为 Attempt 1 失败轮摘录/全文）**：`TPC-EDIT: early validation ok - die TU106 (die_id=0x166 PMC_BOOT_0=0x166000a1)`；`FWSEC-TU10X` kernel result 全 0；`TPC-EDIT: PLAN auto=all-off ... resolved_unlock=[0x0,...,0x15,0x5,...] changed=true`；`STATUS before=[0x3f,0x15,0x5,...] after=[0x3f,0x0,0x0,...] active_tpcs=7->12 active_sms=14->24`；`SHADOWS restored=8 failed=0`；`TPC-EDIT: RESULT OK`；`SELECTOR RESULT: transaction complete`；`CHAIN-BOUNDARY: StartImage enter`。**GPC0 保持禁用（6 个 TPC 全部 DEF/受保护），GPC1/GPC2 的 5 个合格 TPC 启用**，故只有 24/36 SM 而非满 36 SM。
- **系统内验证（GSP on 成功后一次）**：GPU-Z 2.72.0：**896→1536 Shaders、56→96 TMU、Texture fillrate 100.0→171.4 GTexel/s**，ROP 32、Pixel fillrate、192 GB/s 不变；时钟 1440/1785/1500 MHz 前后一致（GPU-Z 默认 1410/1755，两侧均 +30 MHz）；PCIe 链路 stock `x16 3.0` vs 解锁 `x16 2.0`（未在负载下复核）。`ssdiag 0.9.14`（GSP on）：GPC0 `[DEF]`×6（0 TPC/0 SM）、GPC1 6 TPC/12 SM ON、GPC2 6 TPC/12 SM ON，**total 12/18 TPC = 24/36 SM**；`cuts: 0 fuse/OFF, 0 RECONF, 6 protected defect DEF`；`VERDICT [turing]: UNLOCKED (override values live)`；`CANARY: intact + SS live`；`[FAIL] ReBAR: BAR1 aperture=256 MiB (no rebar requested)` 为预期。
- **性能**：BeamNG.drive 2560×1080 High（非受控）：轻图（Gridmap v2、ETK Driver Experience Center 无车流）约 +20 FPS 以上，重图（West Coast USA、North Cascades）约 +8–10 FPS（无固定路线/frametime/1% low，4 GB VRAM 瓶颈未实测）。Geekbench 7.1.2 GPU（每 API/状态 1 次）：Vulkan **37330→53584（+43.5%）**、CUDA **37172→52546（+41.4%）**；shader 数 +71.4%，收益次线性，显存带宽/ROP 不变但未测试归因。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-637-body.md` | 6,284 | Issue 正文全文（英文） |
| `loader.log` | 69,446 | Attempt 1（GSP off，Code 43 轮）的完整 loader 日志 |
| `gpu-z-before.png` | 53,608 | 解锁前 GPU-Z 截图（896 shaders） |
| `gpu-z-after.png` | 53,031 | 解锁后 GPU-Z 截图（1536 shaders） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

原始附件：`loader.log` https://github.com/user-attachments/files/37090192/loader.log ，图片 `2efd902b-f749-4b4c-bf37-efbfc3b4a50e` / `1ecb0adf-5475-4122-93a1-cebd2adec239`。

## 限制条件

- GSP 结论来自一次失败 + 一次成功的对比，不是重复受控实验；`ssdiag` 仅在成功轮后跑过一次，`loader.log` 摘录来自失败轮（GSP off）。
- 无长稳、S3/S4、功耗/温度/显存占用/负载时钟记录；未做锁定态性能 A/B；完整断电恢复出厂状态符合易失设计。
- GPU-Z 截图显示解锁轮 PCIe 链路 x16 2.0（stock x16 3.0），负载下未复核；4 GB VRAM 限制可能解释重图收益较低，但未量化。
- 单卡单平台；GSP-off Code 43 与 #449 的 Legacy 行为一致（该 SKU 需 GSP 模式）。

## 关联

- 同 `1f0a`：#449（首个 `1f0a` 整 GPC 14→36 SM，GSP 要求）、#538（24 SM）、#642（rc8 满 36 SM + ssdiag + clpeak）、#647（B85/ReBAR + 满 36 SM）。
- 兼容性矩阵：`docs/compatibility{,.en}.md` TU106 节；社区报告：`docs/community-reports{,.en}.md`。
