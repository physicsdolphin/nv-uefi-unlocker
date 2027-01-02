# Issue #618 — Lenovo Legion R9000P 2021H + RTX 3070 Laptop 16GB VRAM mod（GA104M `10de:24dd`）：rc7 Tensor + Quadro 解锁，S4 清除（2027-01-02）

来源：[Issue #618](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/618)（报告者 `CFK-Nem0`，2027-01-01T20:50:33Z 提交；原 labels `documentation`, `report`, `ampere`, `mobile`，归档时补 `modded`；0 条评论；正文英文）。**没有附件**：仅正文内的日志摘录与数值，无完整 `loader.log`、`ssdiag` 或截图。

## 结论先行

- **卡与平台**：Lenovo Legion R9000P 2021H（`82JQ` / `LNVNB161216`，BIOS `GKCN65WW`），AMD Ryzen 7 5800H，64 GB RAM；NVIDIA GeForce RTX 3070 Laptop GPU **16 GB GDDR6 硬件改显存**，GA104M，`10de:24dd`，SUBSYS `17aa:3a4f`；自定义 16 GB VBIOS `94.04.77.00.8d` + `nvidia-windows-vbios-vix-loader`（`runtime_power_limit_unlock=1`，NVPCF disabled → 运行时 150.00 W）；**MUX 独显直连**，内屏 2560×1600；Windows 11 + NVIDIA **621.24**（CUDA 13.5）。
- **进入形态**：官方 **v2.3.0-rc7**（`ga102` 家族资产），从内部 NVMe 上专用 512 MiB FAT32 分区引导（免 U 盘），自动链回 Windows Boot Manager，约 **13.8 s**。
- **EFI 读回（正文摘录）**：`layout inputs: fb_mib=0x00004000 vga=0x00000001 mmu_plm=0x0045cb8f mmu_lo=0x00100000 mmu_hi=0x03cffff0`（16 GB 改显存被 FWSEC 识别）；`BOOTER wait_plm: PLM flip 0xffffff8f -> 0xffffffff after ~25950us`；`POST-BOOT: FEAT_PLM=0xffffffff SS0=0x74417113 SS1=0x7`、`FACTORY FEAT_READOUT_1=0x00400080`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`、`QUADRO 0x823808=0x03900888 (was 0x00000282) READOUT_0 0x823814=0x00000233->0x00000300`；`POST-FLR: verified (selectors survive AON)`；native-GOP 重建 `2560x1600` 并 `display path verified`；`HANDOFF-OUT` 三布尔真、`canary=intact(0x0164c0de/0x0165cafe)`、`pmcsr=0x0008 dstate=D0`。
- **性能（同机 150 W、驱动 621.24）**：`N=4096` FP16 GEMM（FP32 累加）锁定 **32.82 TFLOPS** → 解锁 **52.24 TFLOPS**（1830 MHz，**+59.2%**）；FP16 累加参考 61.82 → 55.12 TFLOPS；FP32-accum / FP16-accum 比 **~53% → 94.8%**（约 1:1 满速，钳制消除）。锁定态 `N=8192` 参考：FP32 SIMT 11.62、TF32 14.84、FP16 FP32-accum 29.55 TFLOPS。
- **与 `nvidia-windows-vbios-vix-loader` 共存**：进入 Windows 后 150 W 运行时功耗墙覆盖与 16 GB 显存均保持，与 UEFI Tensor/Quadro 解锁同时生效，无 TDR/不稳定报告。
- **S4 休眠清除（预期，实测确认）**：`winresume.efi` 恢复触发 PCIe reset 后回锁——`ssdiag 0.9.14` 报 `VERDICT [ampere]: NOT_UNLOCKED`、`CANARY: cleared + SS gone`、`reapply REFUSED: FEAT PLM gate is closed`，FP16 FP32-accum 回到 32.82 TFLOPS；经 EFI loader 分区冷重启可恢复满速（与 #581 的 S4 警告一致）。
- **只读 `ssdiag 0.9.14` GA104M 数据点**：`active=20/24 TPC = 40/48 SM`（GA104 6 GPC × 4 TPC × 2 SM），`cuts: 4 fuse/OFF (yellow), 0 RECONF, 0 DEF`；`ReBAR: BAR1 aperture=8192 MiB live_idx=13 (0xbc0=0x00000d01 cap_idx=13/13)`，即 16 GB 改显存下 BIOS 仍给 8192 MiB BAR1。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-618-body.md` | 4,323 | Issue 正文全文（英文，含日志摘录） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

## 限制条件

- 单机单卡、无原始附件（无完整 `loader.log`/`ssdiag`/GPU-Z 截图），数值均为报告者正文自述；未提供 PROM 哈希。
- 无长稳、S3、游戏/应用测试；S4 已确认清除，冷重启重放可恢复。
- 16 GB 显存为硬件改卡 + 自定义 VBIOS；结果不外推为所有 `24dd` 或 3070 Laptop 形态。
- 性能 A/B 为锁定态（S4 恢复后）vs 冷启动解锁态，非严格受控热/功耗匹配实验。

## 关联

- 同 `24dd` 只读样本：#505（标题 `249d`/正文 `24dd` 冲突）、#514（`249d` GA104 探针）；GA104M 其它形态：#581（`249d` NUC X15）、#506（`249d` S0ix）、#326（`249d` ESP 驻留）。
- 兼容性矩阵：`docs/compatibility{,.en}.md` GA104M 节；社区报告：`docs/community-reports{,.en}.md`。
