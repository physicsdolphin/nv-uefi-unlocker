# Issue #478 — GTX 1650 Mobile TU117M（`10de:1f9d`）/ Lenovo 82K1 / Fedora 45：v2.3.0-rc7 `tpc_unlock=all-off` 7→8 TPC（14→16 SM），RTD3=0 必需（2026-12-31）

来源：[Issue #478](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/478)（报告者 `mdphd97`，2026-12-31T03:17:57Z 提交；归档日期 2026-12-31；无评论、无附件/gist；原始证据仅正文内联）

## 结论先行

- **首个 `10de:1f9d`（TU117M）Linux 现场报告**：NVIDIA GeForce GTX 1650 Mobile / Max-Q（TU117M，`10de:1f9d`，SUBSYS `17aa:3a5b`，`PMC_BOOT_0=0x167000a1`），4 GB GDDR6，原厂未改硬件；VBIOS `90.17.7C.00.09`。
- **平台**：Lenovo `82K1`（`LNVNB161216`），Intel Core i5-11300H（4c/8t），24 GB DDR4（8 GB + 16 GB @ 3200 MT/s），BIOS `H4CN37WW(V2.06)`（2024-06-18）；笔记本 hybrid/MUXless，Intel Iris Xe `8086:9a49` 主显示 + GTX 1650 Mobile `10de:1f9d` headless 3D controller；单 dGPU、无 eGPU/Thunderbolt。
- **系统/驱动**：Fedora Linux 45 Workstation，内核 `7.3.11-300.fc45.x86_64`，NVIDIA Open Kernel Module `620.85.02`（GSP firmware active）；与 Windows 双系统（独立 NVMe）；`BootOrder[0]` 为 Fedora `\EFI\fedora\shimx64.efi`；Secure Boot OFF、kernel lockdown `[none]`、ReBAR OFF（BAR1 256 MiB，cap `[256M/128M/64M]`）；功耗墙强制 `70.00 W`（50 W 默认 / 85 W max）。
- **工具/配置**：官方 `v2.3.0-rc7` zip（SHA-256 `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f`，无本地改动）；`bash make-usbroot.sh --family 16 --no-install-prompt --no-marker-prompt`（`fwimage_tu11x.bin`/`fwsignature_tu11x.bin` 从本机 `620.85.02` badge 提取；`v67-tu11x-four-plm.bin` 64,000 B SHA-256 verified）；`tx.ini`：
  ```ini
  tpc_unlock = all-off
  preserve_log = true
  select_bdf = 0000:01:00.0
  ```
- **解锁前基线（`diag-unlock.py` + `iomem=relaxed`）**：`7/8 TPC = 14/16 SM`（896 CUDA）；唯一健康缺口 `GPC0.TPC0`（`OPT=0x01`、`CTRL=0`、`DEFECTIVE=0`、`DISABLE_CP=0`）；`GPC1` 4/4 TPC 全开；0 RECONF、0 DEF；L2 `LTC[0..3]` 全 4/4 切片；`SM_SPEED_SELECT_*` 全 0、`READOUT 0x409668=0x0`、`GEN3_SPEED_DISABLE=0`。
- **EFI 结果（Run #1/#2 均全绿，手动 Space 确认）**：
  - `TPC-EDIT: DIE TU117 (die_id=0x167 PMC_BOOT_0=0x167000a1) 2 GPC x 4 TPC = 8 TPC / 16 SM full-die`
  - `PLAN auto=all-off ... resolved_unlock=[0x1,0,0,0,0,0,0] changed=true`
  - `STATUS before=[0x31,0x30] after=[0x30,0x30] active_tpcs=7->8 active_sms=14->16 STAT_GPC before=0x3c after=0x3c PTOP_FS before=0x1 after=0x0`
  - `RESULT OK - active TPC 7 -> 8, SM 14 -> 16; EN_SW_OVERRIDE=1 and required PLM gates stay open for OS handoff`
  - `POST-FLR: verified (clean FLR + TU11X-GEN3 fuse shadows active, Gen3 capability present; four PLM gates kept open)`
  - `POST-GOP: TU11X-GEN3 gates=[0xffffffff,0xffffff8f,0xffffffff,0xffffffff] open=false (informational) en_sw=0x1 g3=0x0 g23=0x0 bg3=0x0 sm_speed_or=0x0 LCAP=0x00454d04 LCAP2=0x0180001e WPR2=0x1ffffe00/0x0 CANARY=intact(0x0164c0de/0x0165cafe)`
  - `FINAL: transaction complete, all DMA released, bridge BME restored`；链回 `Boot0003 -> \EFI\fedora\shimx64.efi`。
- **RTD3 的关键影响（两次运行）**：
  - **Run #1（RTD3 默认 ON，`NVreg_DynamicPowerManagement=3`，`power/control=auto`）**：Fedora 正常启动，但 `libcuda.so.1` 报 `SM_COUNT=14, TPC_COUNT=7, CUDA_CORES=896`（dGPU 被 RTD3/D3cold park 后易失状态被擦除；Run #1 未单独 dump 启动后 BAR0 canary）。
  - **Run #2（RTD3 OFF，`/etc/modprobe.d/99-nvidia-runtimepm.conf` 设 `options nvidia NVreg_DynamicPowerManagement=0x00` + `sudo dracut -f`）**：Fedora 正常启动，`libcuda.so.1` 报 **`SM_COUNT=16, TPC_COUNT=8, CUDA_CORES=1024`**；PTX `%smid` + 确定性计算验证（2,048 blocks × 32 threads，100,000 次整数 LCG/block，`cuModuleLoadData`）：`UNIQUE_SMIDS (16): [0..15]`、`BLOCKS_PER_SM: 128 each`（均匀调度）、`MATH_MISMATCHES: 0`（每 SM 1 个 block 对 CPU 逐位一致）。
- **性能（仅 Run #2 解锁 16 SM，无 Tensor Core，无锁定态基线）**：
  - 持续 FP32 FMA soak（1024 blocks × 256 threads × 200,000 iters × 8 FMAs × 40 rounds，约 9.5 s，PTX `fma.rn.f32`）：**3.67–3.68 TFLOPS** 稳态（含首轮 ramp 平均 3.54 TF/s），`1785 MHz` SM / `6000 MHz` mem，约 33 W，峰值 45.1 °C，`total_mismatches=0`；同频理论上限：14 SM = 3.20 TFLOPS、16 SM = 3.66 TFLOPS（实测高于 14 SM 理论上限约 15%）。
  - 30 s CPU（8 threads i5-11300H）+ GPU（16 SM FP32）热测：CPU 稳定 4000 MHz（峰值 89.0 °C），GPU 稳定 1785/6000 MHz（峰值 56.0 °C，34.85 W，`clocks_event_reasons.active=0x0`）。
  - 解锁后 VRAM D2D 带宽：stock 16 SM 170.84 GB/s（6000 MHz，0 errors）；LACT `mem_clock_offsets {0: 1200}`（6600 MHz）测得 189.54 GB/s（+10.9%，0 errors）——报告者注明为解锁验证之外的单独 OC 注记。
- **观察**：POST-FLR 后 `XVE_B_PLM` 回到 `0xffffff8f`，其余三个门保持 `0xffffffff`；loader 仍通过 `POST-FLR`/`POST-GOP`，且 Fedora Open Kernel Module `620.85.02` 初始化后 16 SM 全部可用。
- **限制/未验证**：无 Windows 启动/`ssdiag` 验证；无解锁后 `diag-unlock.py` BAR0 读回；ReBAR 保持 256 MiB 未测；未测 S3 睡眠/唤醒；无游戏/VRAM 长时间压力测试（仅 compute + D2D copy integrity）；无锁定态同 session 基线。**完整 `loader.log` 未附**（仅正文内联摘要；报告者表示如需要可后续补评论附件）。
- **关联**：报告者称补足桌面 `10de:1f82`（#382，v2.3.0-rc6）的移动端 `1f9d` Linux 现场样本；本项目此前 `1f9d` 属 TU117 标准路径，本轮首次在 Linux + GSP 620.85.02 + RTD3=0 下完成 7→8 TPC / 14→16 SM 与 `%smid`/计算闭环。

## 文件

| 文件 | 说明 | 字节 |
| --- | --- | ---: |
| [`issue-478-body.md`](issue-478-body.md) | Issue 正文逐字节快照（含内联 loader 摘要、基线矩阵与性能数据） | 9,479 |
| `SHA256SUMS.txt` | 归档清单 | — |

> 原始 issue 无评论、无附件/外链文件；除正文内联摘要外无独立 `loader.log` 或 `diag-unlock.py` 原始 dump。
