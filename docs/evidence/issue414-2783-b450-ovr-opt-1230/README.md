# Issue #414 — RTX 4070 SUPER（AD104 `2783`）/ ASRock B450 / 5700X：Form B（0 DEF）+ rc6 易失性冷循环 + OVR 56→58 SM + 正确性 PASS + OPT 层负结果

来源：[Issue #414](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/414)（报告者 `relaynoir`，2026-12-29T18:30:59Z 提交；追评 2026-12-29T22:09:47Z；归档日期 2026-12-30）

## 结论先行

- 报告者在 **ASUS RTX 4070 SUPER 12 GB（AD104 `10de:2783`，SUBSYS `899E1043`，BDF `0a:00.0`，VBIOS `95.04.69.80.4d`，AD104 A1，原厂 VBIOS 预先备份）** + ASRock B450 Gaming-ITX/ac（BIOS P5.20）/ Ryzen 7 5700X / 32 GB DDR4-3600 / Windows 11 26H2 `26300.10251` / 驱动 581.80 LEGACY 上，用官方 **v2.3.0-rc6** + `ssdiag 0.9.13`：
  - **Run 1（TX-only 验证 + 冷循环）**：30 s 确认闸门；`POST-GOP XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff`、`HANDOFF-OUT ss0=0x88888888 ss1=0x8 readout1=0 canary=intact`、`Quadro override disabled - no override write`、`FINAL transaction complete`；只做 SS 后矩阵仍 56 SM；**完整断电冷启后 `RECONFIG_PLM` 读回 `0xffffff8f`（closed stock）——易失性实证**；
  - **Run 2（同 boot OVR）**：`ssdiag 0.9.13 --ovr-race --sync-wpr --gpc 1 --select 2783` → `RESULT=RACE-OK`、PnP `problem=0`、`GPC1.TPC0` 回收后 **28/30→29/30 TPC = 56/60→58/60 SM / 7168→7424 CUDA / 224→232 TMU**；`VERDICT [ada]: UNLOCKED`、canary intact；CUDA `MultiProcessorCount=58`；GPU-Z 7424 shaders / 80 ROP / 232 TMU；
  - **同 boot 正确性/稳定性**：known-answer 2048³ FP32 GEMM vs CPU 参考 `max abs err=0.000164` PASS；9.66 GB 显存 chunked XOR 0 mismatches PASS；8192² GEMM 循环 3287 iters / 142 s 干净；FiveM ~40 min 无花屏/TDR，Event Viewer 无 Display/nvlddmkm/WHEA 事件（主观 FPS 提升，无受控基准）。
- **Form B 拓扑**：`GPC0.TPC0` OPT/fuse 关闭 + `GPC1.TPC0` plain RECONF，**0 DEF**；回收后 `GPC0.TPC0` 仍 OPT 关闭。
- **追评：AD104 OPT 层 `GPC0.TPC0` 的软件清除负结果**：
  - 四态捕获（cold-stock / post-TX / post-race / post-race2，45-offset allowlist）：`OPT_DIS[0]=1` 在所有状态不可变；仅 `RECONFIG_PLM`/`FEAT_PLM`（TX 打开）、`OVR[1]`、`STATUS[1]` 变化；CTRL bank 全 0；`FUSEOPT_PLM` 即使 stock 也 open；
  - 只读 gate 探针（58 SM 状态）：`DSOV 0x820084=1`、`SECURE_FUSE_RESENSE_DISABLE 0x821058=1`、`FUSE_EN_SW_OVERRIDE 0x820040=1`、`TPC_FLOORSWEEP_PLM 0x8200d0=0xffffff8f`、`NV_PJTAG 0xc800-0xc8fc` 全 `0xbadf1002`、`SBFE 0x820314=0xbadf5040`；
  - OVR[0] 探针（TX-boot 静止、PnP 禁用、单次有界写）：`OVR[0] 0→1` 读回 OK，`STATUS[0]` 保持 1，恢复 0 → 本地 `NO-STATUS-EFFECT`，验证 AD104 `STATUS = OPT | (RECONF & ~OVR) | CTRL`；
  - 结论（报告者）：58→60 SM 受 **DSOV / resense** 门控，不在 GSP 时序/OVR/FLR/PRI ring/PLMs；剩余路径 OTP 编程、VFI 超出范围。
- **边界**：无原始附件；完整 `loader.log`/race 输出/45-offset 捕获称可按需提供，本档只归档 issue 正文与追评内联文本；无性能 A/B、无长稳/温度/功耗、S3/S4/SB-on 未测。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `relaynoir` |
| Issue | [#414](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/414)（2026-12-29，open；标签 `report`） |
| GPU | ASUS RTX 4070 SUPER 12 GB，AD104 A1 `10de:2783`，SUBSYS `899E1043`，BDF `0a:00.0`，VBIOS `95.04.69.80.4d`，原厂 VBIOS |
| CPU / 主板 / BIOS | Ryzen 7 5700X / ASRock B450 Gaming-ITX/ac / BIOS P5.20 |
| RAM / OS / 驱动 | 32 GiB DDR4-3600；Windows 11 26H2 build `26300.10251`；NVIDIA 581.80 LEGACY |
| 显示 / 平台 | 单卡直连显示；PCIe x16 Gen3（主板限制）；HVCI/blocklist ON、Secure Boot OFF、ReBAR enabled；RTD3 absent（D3 allowed） |
| 进入方式 | SD 卡 `EFI/BOOT/BOOTX64.EFI`，F11 一次性菜单；`make-usbroot.ps1 -Family 40 -NoInstallPrompt`；`tx.ini`：`chain_target = Windows bootmgfw`、`quadro = false`（显式关闭）；保留 30 s 确认闸门 |
| 工具 / 哈希 | v2.3.0-rc6（zip `d5791793…`，TX EFI `2fae1de2…`，payload golden `4964b490…`）；`ssdiag 0.9.13`（`12ba7dac…`）；无本地修改 |

## 证据（issue 内联）

### Run 1 — TX-only + 冷循环

- 报告者内联：`POST-GOP XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff (gates intact after GOP reconnect)`；`HANDOFF-OUT ss0=0x88888888 ss1=0x8 readout1=0 canary=intact`；`Quadro override disabled - no override write`；`FINAL transaction complete`。
- 同 boot：`ssdiag FEAT_PLM OPEN`、SS0/SS1 full speed、`XVE_PLM OPEN`、raw `0x8200d8=0xffffffff`、canary intact，220 W stock；矩阵仍 **56 SM**（TX-only 不开 TPC）。
- 完整断电 + 正常 stock 引导：`RECONFIG_PLM` 读回 `0xffffff8f`（closed stock），证明易失。

### Run 2 — OVR race

- 命令：`ssdiag --ovr-race --sync-wpr --gpc 1 --select 2783`。
- 报告者摘要（issue 正文；未附完整 race stdout）：arm OVR=1 STATUS `1→0`；drop at `T_gsp+90.002 ms`；WPR1 lock `+25.5 ms`；restore `lock+1.002 ms`；final GPC1 `STATUS=0`、`experimental_opt=false`；`RESULT=RACE-OK`；`device PnP after trigger: status=0x0180200a problem=0`。
- 后验证：CUDA `MultiProcessorCount=58`；GPU-Z 7424 Unified shaders / 80 ROP / 232 TMU；`GPC0.TPC0` 仍 OPT 关闭（STATUS GPC0=1），未尝试 OPT 写。
- 观测：Explorer/taskbar 在 PnP 重枚举后短暂异常，重启 shell 恢复；驱动接受，无 Code 43。

### 同 boot 正确性 / 稳定性

- Known-answer GEMM 2048³ FP32 vs CPU reference：`max abs err 0.000164 PASS`。
- VRAM pattern 9.66 GB chunked XOR：`0 mismatches PASS`。
- Sustained 8192² GEMM loop：`3287 iters / 142 s`，clean。
- FiveM ~40 min：clean，无 artifacts/TDR；Event Viewer 0 Display/nvlddmkm/WHEA events；主观 FPS 提升，无受控 before/after 基准。

### 追评 — OPT 层负结果（报告者 `relaynoir`，2026-12-29T22:09:47Z）

- 卡片 stock form：`GPC0.TPC0` OPT-layer（`OPT_DIS=1, RECONF=0, CTRL=0, DEF=0`），`GPC1.TPC0` RECONF（已回收，58 SM）。
- 问题：能否软件清 `OPT_DIS[0]`/`STATUS[0]` 到 60 SM？答：本卡不能，附读数。
- 四态捕获（45-offset allowlist：OPT_DIS/RECONF/CTRL/OVR/STATUS/DEF/CP banks + PLMs）：`OPT_DIS[0]=1` 所有状态不可变；仅 movers：`RECONFIG_PLM`/`FEAT_PLM`（TX 打开）、`OVR[1]`、`STATUS[1]`；CTRL bank 全 0；`FUSEOPT_PLM` even stock open。
- Gate probes（只读，58 SM）：`DSOV 0x820084=1`；`SECURE_FUSE_RESENSE_DISABLE 0x821058=1`；`FUSE_EN_SW_OVERRIDE 0x820040=1`；`TPC_FLOORSWEEP_PLM 0x8200d0=0xffffff8f`；`NV_PJTAG 0xc800-0xc8fc` 全 `0xbadf1002`；`SBFE 0x820314=0xbadf5040`。
- OVR[0] probe（TX-boot quiescent、PnP-disabled、单次有界写）：`OVR[0] 0→1` 读回 OK，`STATUS[0]` 仍 1，恢复 0；`NO-STATUS-EFFECT`，确认 `STATUS = OPT | (RECONF & ~OVR) | CTRL` on AD104。
- 结论：58→60 SM 受 DSOV/resense 门控，不是 GSP 时序、OVR、FLR、PRI ring 或 PLMs；剩余 OTP 编程、VFI 超范围。58 SM + SS 保持稳定：正确性 PASS、race x3 可重复。
- 报告者注明分析由 SI（Vigil/Kimi/Luna review chain）协助；硬件工作与风险由报告者承担。

## 判读与限制

1. **Form B 0-DEF 拓扑的清晰样本**：`GPC0.TPC0` OPT + `GPC1.TPC0` plain RECONF，且 `GPC0` OPT 层不可软清；与 #406/#419 同卡型互为补充。
2. **首次给 rc6 TX-only 冷循环易失证明 + 同 boot 正确性套件**：`RECONFIG_PLM` 冷断电回 `0xffffff8f`；known-answer GEMM、9.66 GB XOR、8192² 持续、FiveM 40 min 均通过（报告者内联，无原始日志附件）。
3. **OPT 负结果与已知机制一致但未见原始寄存器 dump**：`SECURE_FUSE_RESENSE_DISABLE=1` 阻断 Row-0/1 re-sense（见 `docs/tx-ini.md` 与 `docs/cmp-fuse-shadow.md`、GA10x 对比）；`FUSE_EN_SW_OVERRIDE=1` 只影响 floorsweep，不足以清 `OPT_TPC_GPC0_DISABLE`；`OVR[0]` 写 1 不影响 STATUS 与公式一致。完整 45-offset 捕获未上传。
4. **无性能 A/B**：只做正确性/稳定性；无基准增益倍数、无功耗/温度长稳、无 S3/S4/SB-on；`FPS improvement` 为主观。`RTD3 absent` 但桌面平台不作为回锁路径。
5. **与 #374**：同卡型 `tpc_unlock` 在 AD104 被拒（`die_id=0x000`、`ETpcEdit` + emergency FLR），本报告走 OVR 路线，不涉及该路径。
6. **附件说明**：本目录只有 `README.md`；无原始附件（报告者称完整 `loader.log`、race 输出与寄存器捕获可按需提供，未在本 issue 上传）。

## 关联

- 同卡型 `2783`：[issue406-2783-gigabyte-moe-gguf-1230](../issue406-2783-gigabyte-moe-gguf-1230/README.md)、[issue419-2783-gigabyte-b650p-ovr-1230](../issue419-2783-gigabyte-b650p-ovr-1230/README.md)、[d358-2783-relaynoir-ovr-1229](../d358-2783-relaynoir-ovr-1229/README.md)（D#358 评论 20888568）
- AD104 OVR/机制：[issue237-2786-ad104-linux-ovr-1228](../issue237-2786-ad104-linux-ovr-1228/README.md)、#374、#396
- 文档：`docs/compatibility.md` AD104 节、`docs/cmp-fuse-shadow.md` §13、`docs/tx-ini.md`（DSOV/resense）
