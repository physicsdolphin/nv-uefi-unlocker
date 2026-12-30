# Issue #391 — AD106 RTX 4060 Ti 16GB（`10de:2805`）CachyOS/Linux：initramfs `gpu_unlock` + 系统内 OVR race 34→36 SM；Qwen-Image +11%，量化 LLM 0%（2026-12-29）

来源：[Issue #391](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/391)（报告者 `mjb73`，2026-12-29T11:14:26Z 提交；归档日期 2026-12-30）

## 结论先行

- **AD106 RTX 4060 Ti 16GB（`10de:2805`，SUBSYS `51741462`，VBIOS `95.06.30.00.54`）** 在 **ASUS PRIME B850M-A WIFI（BIOS 1078，2026-07-14）+ Ryzen 7 7700 + 32 GB DDR5 + CachyOS（kernel `7.4.0-6-cachyos`）** 上，走 **Linux-only 路线**（无 UEFI loader、无 U 盘、无 VBIOS 刷写、全部易失）：
  - initramfs 加载 `GPU-Tensor-Unlock-Universal v1.3.4`（`gpu_unlock.ko`，MindAllik；`gpu_unlock.targets=0000:01:00.0 gpu_unlock.ada_experimental=1`），在 `nvidia` 绑定前运行；
  - 本地字节补丁 `v67-ad102-610.43.03-four-plm.bin` 偏移 `0xf984`：`0x009a0148`（FBPA，可选）→ `0x008200d8`（`RECONFIG_PLM`）；补丁后 SHA-256 `6495f73946de23f5a2c019aade15cf23c63759aaa5ea304c774f6cfd4f8257fd`（本地实验件，非发行产物）；
  - `tools/diag-unlock.py`（commit `a1dbb0e` + 本地 2 行 `_bound_driver_name()` 修补）执行 `--ovr-race --sync-wpr --gpc 0 --ovr-mask 0x1`，触发 `modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00`。
- **厂态**：AD106 `3 GPC × 6 TPC × 2 SM = 18 TPC / 36 SM`；`GR_UNIT_TPC sum=17`，**17/18 TPC = 34/36 SM**，唯一缺口是 `GPC0.TPC0` **plain `[REC]`（`OPT=0 / RECONF=1 / DEF=0 / CP=0 / OVR=0`）**，0 fuse/OFF、0 DEF。
- **OVR 后**（attempt 1）：`RECONFIG_PLM(0x008200d8)=0xffffffff`；Phase 1 `GPC0 OVR←1`（`STATUS=0`）；`T_gsp` +552.992 ms；Phase 2 drop `T_gsp+335.008 ms`（`OVR=0 / STATUS=1`）；WPR1 lock `+921.131 ms`，**drop→lock margin 33.139 ms**；Phase 3 restore `WPR1-lock+1.008 ms`（`OVR=1 / STATUS=0`）；`RESULT=RACE-OK`；`GR_UNIT_TPC sum=18`，**18/18 TPC = 36/36 SM（MATCH）**；`SS0=0x88888888 / SS1=0x8 / READOUT_1=0`；0 `NVRM: Xid`；`nvidia-smi` P0 2610 MHz；`torch.cuda.get_device_properties` 报 36 SM。
- **同 boot 性能 A/B（同一次引导内回写 stock SS0/SS1 再恢复；TPC 保持 36 SM，切换变量仅为 SS 张量速率覆盖）**：
  - PyTorch 2.13.0+cu130，8192³ GEMM，FP32 累加，20 次迭代：
    - Stock（34 SM，SS+TPC 均锁）：FP16 **45.8** / BF16 **44.8** / FP32 对照 **11.9 TFLOPS**；
    - 仅 SS 解锁（34 SM）：FP16 **63.8（+39%）** / BF16 **68.9（+54%）** / FP32 11.9 平；
    - SS + TPC（36 SM）：FP16 **73.1（+60%）** / BF16 **74.0（+65%）** / FP32 14.7（报告者注明因时钟 2610 vs ~2310 MHz 上升）；
    - FP16 512³ 对 CPU 参考 max abs error 0.0313。
  - Qwen-Image 2.1（`qwen_image_2.1_int8_convrot` + `qwen3vl_8b_int8_convrot`，1024×1024，20 步，cfg 1，euler/simple，seed 42，ComfyUI，模型常驻，单图墙钟）：解锁 **14.49 / 14.53 / 14.53 s，均值 14.52 s**；stock **16.13 / 16.13 / 16.14 s，均值 16.13 s**；**1.11×**（恢复 stock 后复测 14.51 / 14.53 s）。
  - Qwen4 35B-A3B（MoE，UD-Q4_K_M，Strata `--gpu --mtp 3 --ctx 65536 --kv q8 --threads 8 --pp 512,4096 --tg 128 --reps 3`）：解锁与 stock 的 `pp512/pp4096/decode@512/decode@4096` 全部落在噪声内（**无差异**）；报告者给出 expert traffic 617 MB/token ≈95 GB/s @147 tok/s、5576/10496 experts 在 GPU。
  - Muse Glimmer 1.5 30B dense（IQ3_S，128K ctx q8，8 线程）：同样 **无差异**。
  - 报告者结论与 FAQ 一致：收益只在 FP16/BF16/TF32·FP32 累加路径；量化 GGUF（Q4/IQ3）与 int8-convrot 主要走 `dp4a`/int8 MMA/带宽受限路径，不在被钳的半速路径上。
- **同时报告并已修复一个 Linux 工具 bug**：`tools/diag-unlock.py`（`a1dbb0e`）的 `_bound_driver_name()` 对未绑定的 GPU 因 `os.path.realpath()` 返回自身而得到字面量 `"driver"`，导致 `--ovr-race` 以 `target ... is bound to driver 'driver'` 连续拒绝 3 次（Run 1 日志）；报告者加 2 行修补后同命令 attempt 1 成功。该修复已由报告者以 **PR #392** 提交并合并（main `1a0b0310` / merge `3d6a1c37`，2026-12-29 11:53 UTC），并附离线单测。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `mjb73` |
| Issue | [#391](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/391)（open） |
| GPU | NVIDIA GeForce RTX 4060 Ti 16GB，AD106 `10de:2805`，SUBSYS `51741462`，BDF `0000:01:00.0`，VBIOS `95.06.30.00.54`，165 W，PCIe 4.0 ×8 |
| 平台 | ASUS PRIME B850M-A WIFI（BIOS 1078，2025-07-14）+ AMD Ryzen 7 7700 + 32 GB DDR5 |
| OS / 驱动 | CachyOS，kernel `7.4.0-6-cachyos`，NVIDIA 驱动 `620.85.02`（GSP），Limine 引导；`iomem=relaxed`、`NVreg_DynamicPowerManagement=0x00`（RTD3 禁用）、ReBAR 启用 |
| 显示 | 桌面在 AMD 780M iGPU；NVIDIA 卡为 headless compute dGPU（无显示输出连接） |
| 工具 | `GPU-Tensor-Unlock-Universal v1.3.4`（`gpu_unlock.ko`，initramfs，最早于 `nvidia`）；`tools/diag-unlock.py` @ `a1dbb0e` + 本地 2 行 `_bound_driver_name()` 修补（上游已由 PR #392 修复）；本地补丁 payload SHA-256 `6495f739…` |
| 入口 | 无 UEFI loader / 无 U 盘：nvidia 模块由 `/etc/modprobe.d/zz-nvidia-noload.conf` 屏蔽，`gpu-tpc-race.service` 在 `systemd-udev-settle.service` 后执行 `diag-unlock.py --ovr-race --sync-wpr --gpc 0 --ovr-mask 0x1 --trigger-cmd 'modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00'`，随后加载 `nvidia_uvm nvidia_modeset nvidia_drm` |

## 关键读回与日志

- `gpu-tpc-race.log`（[`gpu-tpc-race.log`](gpu-tpc-race.log)，79 行）：完整包含失败的 Run 1（2026-12-29T10:31:12Z，3 次 `REFUSED: ... bound to driver 'driver'`，exit 2）和成功的 Run 1（2026-12-29T10:31:41Z，attempt 1 exit 0）。
- 成功 run 关键行：
  - `ovr-race: 0000:01:00.0 PMC_BOOT_0=0x196000a1 family=ada mode=ada-reconf RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)`；
  - `GPC 0  OPT=0 RECONF=1 CTRL=0 OVR=0 STATUS=1`；其余 GPC `STATUS=0`；
  - `plan: GPC0 mask=0x1 ...`；`PHASE 1 arm: GPC0 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK`；
  - `[+448.478ms] WPR sync reg(0x1fa814) 0x08000000 -> 0x08000e00`；`[+552.992ms] T_gsp DETECTED`；
  - `[+888.000ms] PHASE 2 drop (T_gsp+335.008ms): GPC0 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK`；
  - `[+921.131ms] WPR sync reg(0x1fa814) 0x08000800 -> 0x08000880`，`WPR1_LO(0x1fa81c) 0x1ffffe00 -> 0x03f34000`，`WPR1 LOCK DETECTED`（**drop→lock margin 33.139 ms**）；
  - `[+922.139ms] PHASE 3 restore (WPR1-lock+1.008ms): GPC0 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK`；
  - `final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x196000a1 OK`；`final driver binding: nvidia`；`RESULT=RACE-OK`；
  - 只读 verify：`GR_UNIT_TPC sum=18 (readable 3/3 GPCs)`、`STATUS_OPT_TPC_GPC active=18/18 (MATCH)`、`[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000`、`VERDICT: UNLOCKED (override values live)`。
- 前态/后态摘录：[`ssdiag-pre-race-excerpt.txt`](ssdiag-pre-race-excerpt.txt)（`GR_UNIT_TPC sum=17`、17/18 TPC = 34/36 SM、`RECONF=[1,0,0]`、`GPC0.TPC0=[REC]`）、[`post-race-verify-excerpt.txt`](post-race-verify-excerpt.txt)（`GR_UNIT_TPC sum=18`、18/18 TPC = 36/36 SM、`VERDICT: UNLOCKED`）。

## 机制与判读

1. **Linux 路线复用 #237 的 AD104 方法**：`gpu_unlock.ko` 负责在 `nvidia` 绑定前跑 V67 链，把 `FEAT_PLM` 与 `RECONFIG_PLM` 留开；`diag-unlock.py --ovr-race` 在 nvidia 探测窗口做三阶段 OVR sandwich。与 #237 的 AD104 Linux 案例相比，本例是 **AD106 `2805` 的首个 Linux OVR 数据点**，并补上了应用负载 A/B。
2. **`RECONF` 重建证明 AD106 同样适用**：`GPC0.TPC0` 原态为 plain `[REC]`（`RECONF=1`、`OPT/CTRL/DEF/CP=0`），OVR 设 1 后 `STATUS=0`、`GR_UNIT_TPC` 17→18；全套读回（`FEAT_PLM`、`RECONFIG_PLM`、`OVR/STATUS`、`GR_UNIT_TPC`）自洽。
3. **应用收益边界**：同 boot A/B 只切换 SS0/SS1，TPC 贡献（34→36 SM）已折入；报告者如实注明。量化 GGUF/int8-convrot 的 0% 与 +11% 和 FAQ `#quant` 的路径判据一致：解码/量化 kernel 多走 int8/dp4a 或带宽路径，只有 FP16/BF16/TF32·FP32acc GEMM 在门内。**不能把指令速率 +60% 外推为端到端倍率**。
4. **本地补丁 payload**：把 `0xf984` 的可选 FBPA 目标改成 `RECONFIG_PLM` 是 #237 已用过的 Linux kmod 单字补丁；rc6 起默认 AD102 六写载荷已同时打开 `FEAT_PLM + XVE_PLM + RECONFIG_PLM`（SHA-256 `4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994`），后续 Linux 用户可以优先用 rc6 默认载荷，不必再手改字节。

## 边界与未决

- **单卡单次成功**：只报告了一次成功 OVR boot；`gpu-tpc-race.service` 的每次冷启自动重放尚未观察到第二次冷启。
- **A/B 变量**：TPC +2 SM 与 SS 覆盖同时存在；A/B 通过运行时只切换 SS0/SS1 完成，不能分离 2 SM 的独立贡献；FP32 对照的上升受时钟影响（~2310→2610 MHz）。
- **缺口与长度**：无单独 `diag-pre-102501.log` / `diag-post-race.log` 附件（正文称 "Attached"，但 issue 无附件 URL；本档只归档正文内联的完整 `gpu-tpc-race.log` 和两段摘录）；无多时长压测、无 S3/S4（S3 按设计清易失态）、无冷启复现统计、无其他精度/应用全量矩阵。
- **本地修改**：`gpu_unlock.ko` 非本仓资产；payload 是本地字节补丁，非发布金标；loader/UEFI 路径未参与，本档不构成 UEFI 载具验证。
- **报告 bug 的归属**：`_bound_driver_name()` 问题已由 PR #392 修复并合入 main，属于 Linux `diag-unlock.py` 的独立回归，不影响本档的解锁结论。

## 文件与哈希

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`gpu-tpc-race.log`](gpu-tpc-race.log) | 报告者贴出的完整 `gpu-tpc-race.log`（含失败 Run 1 与成功 Run 2） | 6044 | `650eae26695601deae927f8ede6406103685f59e24eb63d28eb2795982acfda7` |
| [`ssdiag-pre-race-excerpt.txt`](ssdiag-pre-race-excerpt.txt) | 正文 `diag-unlock.py` 前态摘录（34 SM，OVR 前） | 1053 | `c5ab550f97f450ee448b8b29c7bc106b565752dc563c69cae431de29695dda4b` |
| [`post-race-verify-excerpt.txt`](post-race-verify-excerpt.txt) | 正文 OVR 后只读校验摘录（36 SM） | 724 | `b9da027491873cccb9aee2fa279ee82eea53f99cb24cfeee302a449b425bed02` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上三文件 SHA-256 清单 | — | — |

原始 Issue 无附件；正文称 "Attached: gpu-tpc-race.log, diag-pre-102501.log, diag-post-race.log"，但 GitHub API 未列出附件，除内联日志与摘录外无法归档其余文件。报告者补传后应补入本档。

## 关联

- Linux AD104 OVR 先例：[issue237-2786-ad104-linux-ovr-1228](../issue237-2786-ad104-linux-ovr-1228/README.md)（#237 评论 8157925166）
- AD106 Windows/headless 对照：[issue401-2805-win11-sb-ovr](../issue401-2805-win11-sb-ovr/README.md)
- `_bound_driver_name()` 修复：PR #392（`1a0b0310`，merge `3d6a1c37`）
- FAQ 量化负载路径判据与收益边界：`docs/faq.md` `#gain` / `#quant`
