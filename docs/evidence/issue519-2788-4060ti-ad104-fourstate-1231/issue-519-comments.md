# Issue #519 comments

## Comment 1 — @ChangTan123 — 2026-12-31T15:30:08Z

# [Report] RTX 4060 Ti 8 GB AD104 (10de:2788) + MSI MEG X570 GODLIKE — tensor (+default Quadro) only, core stays 34 SM (rc7)

## 摘要 / Summary

官方 **v2.3.0-rc7** 的 `ad102` 默认 TX 流程在这块 RTX 4060 Ti 8 GB AD104（`10de:2788`）上成功：手动确认冷启动后，EFI 写入张量 SS（`0x88888888/0x8`）并执行默认 Quadro override；Windows 正常启动，`ssdiag` 为 `UNLOCKED`、canary intact。**核心没有增加，仍是 34 SM（GPC1.TPC0 仍为 `[REC]`、OVR 全 0）**；本次也没有执行系统内 OVR。

性能结果符合“只开张量、核心不动”：4096³ FP16/BF16/TF32 从 stock 的 44.91/45.04/22.24 提高到 **72.91/74.31/37.24 TFLOPS**，FP8 从 90.20 提高到 **131.97 TFLOPS**；FurMark 11964→**11970**（+0.05%），3DMark 显卡分 13349→**13346**（-0.02%），图形基本不变。

> 说明：这是 rc7 默认的 **张量解锁 + Quadro ON**，不是“张量开、Quadro 关”的纯张量隔离实验。Quadro 的独立贡献无法由这组数据分离。核心为 34 SM、OVR 未执行，因此本报告只描述仅张量/默认 Quadro 的路线。

## 工具版本 / Tool version

- **官方发布版：v2.3.0-rc7**；release ZIP SHA-256 `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f`。
- EFI loader：`c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`，1,816,576 B；本次日志 banner 为 `v2.3.0-rc7 (built Wed 2026-12-30 17:47:17 +08:00)`。**无本地代码修改。**
- `ad102` 默认载荷：`v67-ad102-four-plm.bin`，64,000 B，SHA-256 `4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994`，`fnv1a32=0x88990799`。
- 系统内只读工具：`ssdiag-x86_64-windows-0.9.14.exe`。

## GPU 与平台 / GPU and platform

- **GPU：** NVIDIA GeForce RTX 4060 Ti 8 GB，AD104 刷新版，`10de:2788`，SUBSYS `187610DE`，BDF `2f:00.0`；VBIOS `95.04.6c.00.00`；8188 MiB（驱动）/8192 MiB（GPU-Z），128-bit GDDR6；**无改卡、无改 VBIOS、无硬件修改**。
- **CPU / 主板 / BIOS：** AMD Ryzen 9 5950X；MSI MEG X570 GODLIKE（MS-7C34）；BIOS `1.L0`（06/30/2023）；32 GiB RAM。
- **OS / 驱动：**Windows 11 26H2 Build 26300.10251；NVIDIA **617.14**（`32.0.16.1714` legacy，2026-09-17）；160 W 默认功耗墙。
- **显示 / 多卡：** 单张 4060 Ti 直连显示，主机无核显；无多卡/eGPU。GPU-Z：`PCIe x8 4.0 @ x8 4.0`。
- **启动 / 安全：** 从内部 NVMe 上的 16 GiB FAT32 **F: 数据分区**（非 ESP）通过 F11 一次性 UEFI 入口冷启动；不设默认启动项、不改 BootOrder/ESP。Secure Boot **OFF**；CSM **未知**；ReBAR **Enabled**，BAR1 8192 MiB；HVCI ON / runtime clear。
- stock 拓扑：17/30 TPC = **34/60 SM**；`RECONF=[0,1,0,0,0]`、`OVR=[0,0,0,0,0]`，GPC1.TPC0 plain `[REC]`。完整 `ssdiag --inventory` 见附件 `inventory.txt`。

## 操作过程 / Procedure

1. 使用官方 v2.3.0-rc7 的 maker 生成并安装 `ad102` 布局到 F:；固定输入为 NVIDIA 610.43.03 源包，GSP 采用本机 617.14 DriverStore 的 badge 路径：

   ```powershell
   make-usbroot.ps1 -Family ad102 -Out <staging-ad102> -Work <inputs> `
     -InstallTo F:\ -NoMarkerPrompt -AutoRun off
   ```

2. F: 上保留 rc7 的 40 系默认行为：**手动确认**、native-GOP reconnect、默认张量/FEAT 流程、**Quadro override 默认 ON**。无自动运行/诊断 marker，无 `rebar`、`tpc_unlock` 或 `gpc_unlock` 臂。`tx.ini` 只有注释，active key 数为 0。
3. 完全关机后重新上电；POST 时 F11 打开一次性启动菜单，选择 F: 的 UEFI 入口，不选 Windows Boot Manager。出现 `nv-uefi-unlocker v2.3.0-rc7` 版本屏后按 **Enter**；本次为手动确认，无 armed marker。
4. 事务完成后正常进入 Windows，未运行任何 OVR race。**本次状态只包含张量解锁 + 默认 Quadro override，不含新增 SM。**
5. 同一 boot 内（Windows 启动时间 `2026-12-31 16:26:52 +08:00`）完成只读复核和性能测试；未重启。

## EFI 执行结果 / EFI execution result

本次完整日志为附件 `loader.log`（713 行，75,385 B，SHA-256 `de688e9c8e79d0f861b120e211509cb26dd14dd1b87b26b27e0f29330c996dca`）。关键行：

```text
CONFIRM: no armed marker - Space/Enter/30s confirm semantics
CONFIRM: Enter pressed, proceeding
TX: payload fnv1a32=0x88990799 matches the pinned image (ad102)
TX: fwsec ok (WPR2 verified)
TX: execution verified
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01000083)
                READOUT_0 0x823814=0x00000233->0x00000300
TX: stock signature restored
POST-FLR: verified (selectors survive AON)
POST-GOP: unlock intact after the console rebuild (FEAT_PLM=0xffffffff = gate handed off open ...)
FINAL: transaction complete, all DMA released, bridge BME restored
HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff
             canary=intact ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
```

- 完成阶段：WPR2 verified → Booter fired → SEC2 mailbox `0x67b00001` → `TX: execution verified` → SS/Quadro 写入读回 → stock signature 恢复 → POST-FLR → POST-GOP → FINAL → Windows 启动。原厂签名恢复，未写系统 ESP。
- **EFI 没有回收 SM。** 此版本不写 per-GPC `GPC_OVR`；交棒时 OVR 全 0，GPC1 仍为 5/6 TPC。

## 系统内验证 / In-OS verification

Windows 正常启动，驱动 617.14 正常，显示恢复，PnP `Status=OK`、`CM_PROB_NONE`；无 Code 43、TDR 或 GPU 错误事件。

`ssdiag 0.9.14`（`ssdiag.txt`，测试前/后状态相同）：

```text
[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000
QUADRO 0x00823808=0x03900888  READOUT_0 0x00823814=0x00000300 (QUADRO)
AD1X_XVE_PLM 0x00088ff4=0xffffffff (OPEN)
0x008200d8=0xffffffff (RECONFIG_PLM OPEN)
RECONF=[0x00000000, 0x00000001, 0x00000000, 0x00000000, 0x00000000]
OVR=[0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000]
total: 17/30 TPC active = 34/60 SM
VERDICT [ada]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset, nothing rewrote the state after handoff
```

- CUDA：`driver_sm_count=34`、distinct SMID 34（0–33）；GPU-Z 仍为 **4352 shader / 136 TMU / 48 ROP**。
- 系统内只读复核与 3DMark 后复核一致：`ssdiag-post-3dmark.txt` 仍为 `UNLOCKED`、canary intact、34 SM，3DMark 未改写状态。
- 结论：张量速率解锁与默认 Quadro override 在 Windows 内均存活；**SM 数量没有变化，仍为 34**。

## 原始证据 / Raw evidence

附件清单（本报告同目录 `attachments/tensor-only/`）：

| 文件 | 大小 | 说明 |
|---|---:|---|
| `loader.log` | 75,385 B | 16:26 从 F: 冷启动的完整 loader 日志；SHA-256 `de688e9c…96dca` |
| `ssdiag.txt` | 49,048 B | EFI 后系统内完整只读读回；SHA-256 `7d22f704…f165` |
| `ssdiag-post-3dmark.txt` | 49,048 B | 3DMark 后完整读回；SHA-256 `b6166fed…e6b1` |
| `gpuz.txt` | 1,988 B | GPU-Z 报告（4352/136/48、ReBAR、驱动） |
| `inventory.txt` | 9,316 B | 完整 `ssdiag --inventory` 平台块 |
| `tx.ini` | 501 B | rc7 默认布局的纯注释配置，无活动覆盖项 |

除这些附件外，无其他原始证据；测试中没有写入或修改 F: 布局。GPU-Z / PCIe 链路与 `ssdiag` 均支持同一 34 SM 状态。

## 性能对比 / Performance comparison

条件：同一 Windows session（16:26:52 启动）和同一 34 SM / 张量解锁状态；默认 **160 W**，驱动 617.14；无超频/定频。对照为同卡、同驱动、同功耗墙的 16:03–16:13 解锁前基线。3DMark 为 Time Spy v1.2 / Performance / 全屏 / VSync Off。

| 指标 | stock 34 SM | 本次 tensor(+Quadro) 34 SM | 变化 |
|---|---:|---:|---:|
| 4096³ FP16 | 44.91 TFLOPS | **72.91 TFLOPS** | **+62.35%** |
| 4096³ BF16 | 45.04 TFLOPS | **74.31 TFLOPS** | **+64.99%** |
| 4096³ TF32 | 22.24 TFLOPS | **37.24 TFLOPS** | **+67.45%** |
| 4096³ FP8 E4M3 | 90.20 TFLOPS | **131.97 TFLOPS** | **+46.31%** |
| FurMark（两轮均值） | 11,964 | **11,970** | **+0.05%** |
| 3DMark 显卡分 | 13,349 | **13,346** | **-0.02%** |
| 3DMark 总分 | 12,960 | **12,948** | -0.09% |

- 4096³ 中位法：400 次迭代、3 次预热；FP16/BF16/TF32/FP32 误差检查全部通过。FP8 仅检查有限值，未做归一化精度校验。
- 8192³（100 次）：FP16/BF16/TF32 为 68.56/70.97/33.23 TFLOPS，stock 为 44.82/45.31/22.10，仍显示张量解锁收益；核心未增加，不按 SM 数解释。
- **图形不变、张量算力大幅提升、核心 34 SM 未变**是本状态的三项核心结果。FurMark 两轮 11937/12003；3DMark 单次。
- 限制：单卡、单 boot、非随机重复实验；3DMark 每状态仅一次；Quadro 与张量同时解锁，无法分离 Quadro；未测试 Linux、多卡、eGPU、休眠/S3/S4 或长时间稳定性。正常 Windows 重启后回到 34 SM stock 基线。

## 限制条件与相关记录 / Limitations and related reports

- 本报告新增的是一条 **AD104 4060 Ti 8 GB `2788`** 的完整 rc7 `ad102` 日志/系统读回与性能数据；它不是纯张量、Quadro OFF 的隔离测试，也不声称核心已解锁。
- 兼容性表把 `2788` 列为 AD104 刷新型号；该记录补全了从 F: 一次性冷启动到 Windows、GPU-Z、3DMark 与 GEMM 的完整链条。
- 相关记录：[#237](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237)（AD102/Ada OVR 与读回讨论）、[#391](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/391)（RTX 4060 Ti 16 GB / AD106，Linux OVR 34→36 SM）。本报告的差异化证据是 **AD104 2788、34 SM、官方 rc7、Quadro 默认 ON**。
- 未验证：tensor 开 + Quadro OFF（`quadro=false` 且不做 OVR）、长期稳定性、其他驱动版本、Linux。

## 附录 / Attachments
[gpuz.txt](https://github.com/user-attachments/files/37057306/gpuz.txt)
[inventory.txt](https://github.com/user-attachments/files/37057307/inventory.txt)
[loader.log](https://github.com/user-attachments/files/37057310/loader.log)
[ssdiag.txt](https://github.com/user-attachments/files/37057309/ssdiag.txt)
[ssdiag-post-3dmark.txt](https://github.com/user-attachments/files/37057308/ssdiag-post-3dmark.txt)

## Comment 2 — @ChangTan123 — 2026-12-31T15:31:38Z

# [Report] RTX 4060 Ti 8 GB AD104 (10de:2788) + MSI MEG X570 GODLIKE — tensor + core 36 SM (rc7 + GPC1 OVR)

## 摘要 / Summary

官方 **v2.3.0-rc7** 在这块 RTX 4060 Ti 8 GB AD104（`10de:2788`）上先完成默认 TX 事务：张量 SS/READOUT、默认 Quadro override 和原生 GOP 交棒全部成功；随后在 Windows 内对唯一候选 **GPC1.TPC0 plain `[REC]`** 执行 `ssdiag --ovr-race --sync-wpr`。最终状态为：

- **36 SM / 18 of 30 TPC**（从 34 SM / 17 TPC 增加 2 SM），CUDA SMID 0–35；GPC1 从 `[REC]+5 ON` 变为 6/6 TPC ON。
- 张量仍为解锁态：`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0`。
- Quadro override 生效：`0x03900888`、`READOUT_0=0x300`。
- `OVR=[0,1,0,0,0]`、`RECONF=[0,1,0,0,0]`；OVR raw 为 **`RESULT=RACE-OK`**；PnP `OK / CM_PROB_NONE`，160 W，canary intact，GPU 错误 0。

这块卡在 Windows 上需要**高完整性的 enable helper**：前两次尝试因单显示 GPU 的 PnP/权限/时序问题失败并回滚；第三次在 `18:03` 通过高权限 helper 一次成功。最终性能：4096³ FP16/BF16/TF32 **78.30/80.18/39.97 TFLOPS**，FP8 **133.55 TFLOPS**；3DMark 显卡分 **13754**（相对于 stock 13349 +3.03%），FurMark 四次均值 **11400.75**（相对于 stock 11964 -4.71%）。

> 说明：本报告的“张量”使用 rc7 默认的 **Quadro override ON** 路径；Quadro 与张量同时存在，无法分离 Quadro 的独立贡献。“核心解锁”是 Windows 内 OVR，不是 EFI 写入。

## 工具版本 / Tool version

- **官方发布版：v2.3.0-rc7**；release ZIP SHA-256 `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f`；EFI loader `1,816,576 B`，SHA-256 `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`，banner `v2.3.0-rc7 (built Wed 2026-12-30 17:47:17 +08:00)`。
- `ad102` 默认载荷：`v67-ad102-four-plm.bin`，64,000 B，SHA-256 `4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994`，`fnv1a32=0x88990799`。
- 系统内 OVR：`ssdiag-x86_64-windows-0.9.14.exe`。
- OVR 包装器/helper 为**本地辅助脚本**（附件 `ovr-wrapper.ps1`、`ovr-high-enable-helper.ps1`）；EFI loader 与资产为官方 rc7，无本地 EFI 代码修改。

## GPU 与平台 / GPU and platform

- **GPU：** NVIDIA GeForce RTX 4060 Ti 8 GB，AD104 刷新版，`10de:2788`，SUBSYS `187610DE`，BDF `2f:00.0`；VBIOS `95.04.6c.00.00`；8188 MiB（驱动）/8192 MiB（GPU-Z），128-bit GDDR6；无改卡、无改 VBIOS、无硬件修改。
- **CPU / 主板 / BIOS：** AMD Ryzen 9 5950X；MSI MEG X570 GODLIKE（MS-7C34）；BIOS `1.L0`（06/30/2023）；32 GiB RAM。
- **OS / 驱动：** Windows 11 26H2 Build 26300.10251；NVIDIA **617.14**（`32.0.16.1714` legacy，2026-09-17）；160 W 默认功耗墙。
- **显示 / 多卡：** 单张 4060 Ti 直连显示，主机无核显；无多卡/eGPU；GPU-Z `PCIe x8 4.0 @ x8 4.0`。
- **启动 / 安全：** 内部 NVMe 的 16 GiB FAT32 **F: 数据分区**（非 ESP），F11 一次性 UEFI 启动，不设默认项、不改 BootOrder/ESP。Secure Boot **OFF**；CSM **未知**；ReBAR **Enabled**（BAR1 8192 MiB）；HVCI ON / runtime clear。
- stock 拓扑：17/30 TPC = 34 SM；唯一候选 `GPC1.TPC0` 为 plain `[REC]`（`GPC0/GPC2` 是整 GPC 禁用，`GPC2.TPC1` 为 `[DEF]`，不参与本次 OVR）。完整清单见附件 `inventory.txt`。

## 操作过程 / Procedure

1. F: 用官方 v2.3.0-rc7 maker 生成 `ad102` 布局：固定 NVIDIA 610.43.03 输入 + 本机 617.14 DriverStore badge；无自动运行和诊断 marker，`tx.ini` 为纯注释（40 系默认张量/FEAT、Quadro override ON）。命令：

   ```powershell
   make-usbroot.ps1 -Family ad102 -Out <staging-ad102> -Work <inputs> `
     -InstallTo F:\ -NoMarkerPrompt -AutoRun off
   ```

2. 完全关机后 F11 一次性启动 F: UEFI 入口；版本屏出现 `nv-uefi-unlocker v2.3.0-rc7`，按 Enter。正常进入 Windows；本次 boot 为 **2026-12-31 18:00:33 +08:00**。
3. 进入 Windows 后先读回：SS/READOUT 为解锁态、Quadro override 生效、`RECONFIG_PLM=0xffffffff`、`OVR=0`、34 SM。确认 EFI 成功后才进行 OVR。
4. 在管理员 PowerShell 中运行本地包装器（它会预装固定哈希的临时 `pmxdrv.sys`，用 `/force` 预禁用显示 GPU，再启动高完整性 helper）：

   ```powershell
   powershell.exe -NoProfile -ExecutionPolicy Bypass -File <path>\ovr-wrapper.ps1 `
     -OutputBase <new-dir>\ovr-race-force `
     -SyncTimeoutMs 60000 -SettleSeconds 5 -UseHighEnableHelper
   ```

   包装器内部调用：

   ```text
   ssdiag-x86_64-windows-0.9.14.exe --select 2788 --ovr-race --sync-wpr \
     --gpc 1 --ovr-mask 0x1 --sync-timeout-ms 60000 --trigger-cmd <signal-file>
   ```

5. 成功日志（`18:03:21–18:03:35`）：高完整性 helper 在 **High Mandatory Level** 运行；其 `pnputil /enable-device` **第 1 次**成功（`attempt=1 pnputil_exit=0 pnp_status=OK problem=CM_PROB_NONE`）；ssdiag 完成三阶段（原始输出节选）：

   ```text
   plan: GPC1 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x1 -> drop 0x1 / target 0x0 | experimental_opt=false
   PHASE 1 arm: GPC1 OVR <- 0x1 readback=0x1 STATUS=0x0 -> OK
   [+829.592ms] T_gsp DETECTED: sync(0x1fa818)=0x08000800
   [+919.595ms] PHASE 2 drop (T_gsp+90.002ms): GPC1 OVR <- 0x0 readback=0x0 STATUS=0x1 OK
   [+946.592ms] WPR1 LOCK DETECTED: sync(0x1fa818)=0x08000880 (drop->lock margin 27.000ms)
   [+947.595ms] PHASE 3 restore (WPR1-lock+1.002ms): GPC1 OVR <- 0x1 readback=0x1 STATUS=0x0 OK
   final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x194000a1 OK
   ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check Device Manager / nvidia-smi for driver acceptance)
   ```

6. **更早的两次尝试（不属于最终性能数据）**：`17:43` 在 16:26 boot 上，包装器预禁用后 Phase 1 成功，但 15 s 内未观察到 `T_gsp`，工具回滚 OVR 并返回 `RESULT=FAIL`（`ovr-attempt1-fail.txt` / `ovr-attempt1-timeline.txt`）。`17:54` 在新 17:49 boot 上，ssdiag 的触发子进程连续 23 次 `pnputil /enable-device` 都输出 `Access is denied`，60 s 后回滚并 `RESULT=FAIL`；随后包装器自己执行的同一 enable 一次成功（`ovr-attempt2-fail.txt` / `ovr-attempt2-trigger.log`）。第三次改用高完整性 helper，成功。**每次失败后都未在同一 boot 重试；后续尝试使用新的冷启动。**
7. 没有设置常驻启动项、没有修改系统 ESP、F: 布局未改动。OVR 以及 EFI 解锁都是本 boot 的易失状态。

## EFI 执行结果 / EFI execution result

本次完整日志附件 `loader.log`（75,088 B，SHA-256 `f062d737462b0a1f5f2e790cd2d7c0338066931dd2539b3318eb20c16b20a02f`）。关键行：

```text
CONFIRM: no armed marker - Space/Enter/30s confirm semantics
CONFIRM: Enter pressed, proceeding
TX: payload fnv1a32=0x88990799 matches the pinned image (ad102)
TX: execution verified
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
SELECTOR RESULT: QUADRO 0x823808=0x03900888 (was 0x01000083)
                READOUT_0 0x823814=0x00000233->0x00000300
TX: stock signature restored
POST-FLR: verified (selectors survive AON)
POST-GOP: unlock intact after the console rebuild (FEAT_PLM=0xffffffff = gate handed off open ...)
FINAL: transaction complete, all DMA released, bridge BME restored
HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x00000000 feat_plm=0xffffffff
             canary=intact ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true
```

- 完成阶段：WPR2 verified → Booter fired → SEC2 mailbox `0x67b00001` → `TX: execution verified` → 选择器读回 → stock signature 恢复 → POST-FLR → POST-GOP → FINAL → Windows 启动。
- **EFI 之后、OVR 之前仍为 34 SM**（17/30 TPC，OVR 全 0）；EFI 只解锁张量/Quadro 并打开后续 OVR 所需门，不写 per-GPC `GPC_OVR`。

## 系统内验证 / In-OS verification

OVR 后及全部负载后：

```text
SS0=0x88888888 SS1=0x00000008 READOUT_1=0x00000000  (SS live)
QUADRO 0x00823808=0x03900888  READOUT_0 0x00823814=0x00000300
RECONF=[0x00000000, 0x00000001, 0x00000000, 0x00000000, 0x00000000]
OVR=[0x00000000, 0x00000001, 0x00000000, 0x00000000, 0x00000000]
GPC1 [ON][ON][ON][ON][ON][ON]  6 TPC / 12 SM
total: 18/30 TPC active = 36/60 SM
CUDA: driver_sm_count=36, distinct=36, SMID 0..35
GPU-Z: 4608 shader / 144 TMU / 48 ROP, PCIe x8 4.0, ReBAR Enabled
VERDICT [ada]: UNLOCKED (override values live)
CANARY: intact + SS live - no reset
```

- 设备 PnP `Status=OK / CM_PROB_NONE`，驱动 617.14（legacy），160 W；无 Code 43、TDR/Xid 或 GPU 错误事件；临时服务/驱动已清理，显示恢复。
- `ssdiag` 的 `UNLOCKED` 只描述张量 SS；**核心证据是 `RESULT=RACE-OK`、`OVR[GPC1]=1`、TPC 18/30、CUDA 36 SM 和 GPU-Z 4608 shader**。
- 无新增 SM 以外的隐藏变化：Quadro 与张量仍 live；负载后读回相同。

## 原始证据 / Raw evidence

附件清单（`attachments/both/`）：

| 文件 | 大小 | 说明 |
|---|---:|---|
| `loader.log` | 75,088 B | 18:00 冷启动完整 loader 日志；SHA-256 `f062d737…20a02f` |
| `ssdiag-pre-ovr.txt` | 49,048 B | OVR 前 34 SM / SS live 读回 |
| `ovr-race.txt` | 3,160 B | 最终成功 OVR 原始输出（`RESULT=RACE-OK`） |
| `ovr-helper.log` | 858 B | High Mandatory Level helper，第 1 次 enable 成功 |
| `ovr-timeline.txt` | 1,364 B | 包装器时间线 |
| `ssdiag-post-ovr.txt` | 48,756 B | OVR 后读回：36 SM / OVR GPC1=1 / SS live |
| `ssdiag.txt` | 48,756 B | 全部基准后的最终只读读回 |
| `gpuz.txt` | 1,988 B | 4608/144/48、ReBAR、驱动 |
| `cuda-sm.txt` | 408 B | CUDA 36 SM / SMID 0–35 |
| `inventory.txt` | 4,928 B | 完整 `ssdiag --inventory` 平台块 |
| `tx.ini` | 501 B | rc7 默认纯注释配置 |
| `ovr-wrapper.ps1` / `ovr-high-enable-helper.ps1` | 9,732 / 2,280 B | 本地 OVR 包装器与高完整性 enable helper |
| `ovr-attempt1-fail.txt` / `ovr-attempt1-timeline.txt` | 3,076 / 932 B | 17:43 失败尝试（T_gsp 超时，OVR 回滚） |
| `ovr-attempt2-fail.txt` / `ovr-attempt2-trigger.log` | 3,109 / 9,204 B | 17:54 失败尝试（子进程 `pnputil` Access denied） |

以上文件均来自本次 18:00 cold boot 或明确标注的前置失败 boot；未编辑内容。首次失败的 `ovr-attempt1` 与第二次失败是不同冷启动，不可并入最终性能数据。

## 性能对比 / Performance comparison

条件：最终 36 SM / 张量解锁 / Quadro ON 的同一 boot（18:00:33 启动，18:03 OVR 后直到 18:23），默认 **160 W**、驱动 617.14、无超频/定频；对照为同卡、同驱动、同功耗的 34 SM stock 基线。3DMark Time Spy v1.2 / Performance / 全屏 / VSync Off。

| 指标 | stock 34 SM | tensor+core 36 SM | 变化 |
|---|---:|---:|---:|
| 4096³ FP16 | 44.91 TFLOPS | **78.30 TFLOPS** | **+74.35%** |
| 4096³ BF16 | 45.04 TFLOPS | **80.18 TFLOPS** | **+78.02%** |
| 4096³ TF32 | 22.24 TFLOPS | **39.97 TFLOPS** | **+79.72%** |
| 4096³ FP8 E4M3 | 90.20 TFLOPS | **133.55 TFLOPS** | **+48.06%** |
| FurMark（四次均值） | 11,964 | **11,400.75** | **-4.71%** |
| 3DMark 显卡分 | 13,349 | **13,754** | **+3.03%** |
| 3DMark 总分 | 12,960 | **13,181** | +1.71% |

- 4096³ 为 400 次迭代中位；FP16/BF16/TF32/FP32 误差检查通过。FP8 为 `torch._scaled_mm`，只检查有限值。8192³ 100 次迭代：FP16/BF16/TF32 = 66.15/67.38/35.26 TFLOPS（stock 44.82/45.31/22.10），受 160 W/带宽影响不按 SM 数线性缩放。
- FurMark 原始四轮 11406/11387/11430/11380；11964→11400.75 为 **-4.71%**。相对 34 SM 张量-only 的 11970 为 -4.76%；3DMark 显卡相对其 13346 为 +3.06%。这组 34→36 SM 的边际变化说明：多出的 2 SM 主要提升 3DMark 显卡；FurMark 下降约 4.7%；张量解锁本身另计。
- 3DMark 之后在 19:24–19:32 又做过一次同状态一致性复测：总分 13251、显卡 13765（相对主值 +0.08%）、CPU 10938；保持 36 SM/SS live。复测结果与主值一致。
- 限制：单卡、跨 boot、非随机顺序；FurMark 四次但 3DMark 主值单次（另有上述复测）；Quadro 与张量同开，无法分离 Quadro；没有长期稳定性、Linux、多卡、eGPU、S3/S4/休眠数据。

## 限制条件与相关记录 / Limitations and related reports

- 本报告为 **AD104 RTX 4060 Ti 8 GB `2788`、34→36 SM、rc7 + Windows OVR** 的完整数据点；与 #237、#391（4060 Ti 16 GB/AD106，Linux OVR 34→36 SM）以及 AD104 的 #414/#440 相邻，但设备 ID、VBIOS、驱动和平台不同。
- 关键 Windows 观察：此机单 dGPU 驱动显示、无核显；普通路径两次 OVR 失败（一次 T_gsp 时限、一次触发子进程 Access denied），需高完整性 helper 才能在 18:03 一次成功。该 helper 只做 `pnputil /enable-device`，不包含隐藏的固件写入。
- 未验证：Linux、多 GPU/eGPU、S3/S4/休眠、长期/热稳定、其他驱动、不同 4060 Ti 个体、核心 OVR 在没有默认 Quadro/tensor 组合下的独立状态。
- 相关：[#237](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237)（AD102/Ada OVR 与读回）、[#391](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/391)（4060 Ti 16 GB/AD106 Linux OVR）、[#414](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/414)（AD104 2783 OVR 56→58 SM）、[#440](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/440)（AD104 2786 OVR 46→48 SM）。

## 附录 / Attachments

[cuda-sm.txt](https://github.com/user-attachments/files/37057345/cuda-sm.txt)
[gpuz.txt](https://github.com/user-attachments/files/37057354/gpuz.txt)
[inventory.txt](https://github.com/user-attachments/files/37057353/inventory.txt)
[loader.log](https://github.com/user-attachments/files/37057346/loader.log)
[ovr-attempt1-fail.txt](https://github.com/user-attachments/files/37057344/ovr-attempt1-fail.txt)
[ovr-attempt1-timeline.txt](https://github.com/user-attachments/files/37057348/ovr-attempt1-timeline.txt)
[ovr-attempt2-fail.txt](https://github.com/user-attachments/files/37057355/ovr-attempt2-fail.txt)
[ovr-attempt2-trigger.log](https://github.com/user-attachments/files/37057350/ovr-attempt2-trigger.log)
[ovr-helper.log](https://github.com/user-attachments/files/37057352/ovr-helper.log)
[ovr-race.txt](https://github.com/user-attachments/files/37057343/ovr-race.txt)
[ovr-timeline.txt](https://github.com/user-attachments/files/37057349/ovr-timeline.txt)
[ssdiag.txt](https://github.com/user-attachments/files/37057351/ssdiag.txt)
[ssdiag-post-ovr.txt](https://github.com/user-attachments/files/37057356/ssdiag-post-ovr.txt)
[ssdiag-pre-ovr.txt](https://github.com/user-attachments/files/37057347/ssdiag-pre-ovr.txt)

## Comment 3 — @ChangTan123 — 2026-12-31T15:34:54Z

# [Report] RTX 4060 Ti 8 GB AD104 (10de:2788) + MSI MEG X570 GODLIKE — core-only 36 SM with local AD102 loader patch + Windows OVR

## 摘要 / Summary

本报告记录一种**仅解锁核心、张量与 Quadro 保持 stock** 的路线：在官方 **v2.3.0-rc7** 的 `ad102` 布局上，只替换一个本地自编译的 **AD102 core-only TX loader**，并加 `\tx-ada-core-only.txt` marker。loader 在执行 Ada payload、原厂签名恢复、FLR 和 native-GOP 恢复的同时，**跳过 host 的 SS0/SS1 写入并强制关闭 Quadro override**，仅保留 `FEAT_PLM/XVE_PLM/RECONFIG_PLM` 开放供 Windows 内使用。

完全关机冷启动后，Windows 读到 stock 张量与 stock Quadro、34 SM；随后只对 `GPC1.TPC0` 执行一次系统内 **OVR race**，得到：

- **36 SM（18/30 TPC）**、CUDA SMID 0–35、GPU-Z 4608 shader / 144 TMU / 48 ROP；
- `OVR[GPC1]=1`、`RESULT=RACE-OK`，但 `SS0=0x71701012`、`SS1=0x5`、`READOUT_1=0x00410080` 仍为 stock；
- Quadro 仍为 stock（`0x01100080 / 0x00000233`，不是解锁值 `0x03900888 / 0x300`）；
- PnP `OK / CM_PROB_NONE`、160 W、canary intact、GPU 错误 0。

这证明“核心 36 SM、张量 stock、Quadro stock”可以同时成立，但也说明它需要**本地 EFI 修改 + 编译 + Windows 高权限 OVR** 两阶段操作；上游 v2.3.0-rc7 没有仅核心模式。代码与构建方式在下方完整给出。

## 工具版本 / Tool version

- **基线：** nv-uefi-unlocker **v2.3.0-rc7** 源码快照；快照不含 `.git` 元数据，因此 upstream commit **未知**。
- **本地修改：** 仅修改 `loader/src/config.rs`、`loader/src/tx.rs`、`loader/src/tx_booter.rs`、`loader/src/main.rs` 四个文件；完整补丁 `core-only.patch`（20,480 B）见附件和文末。
- **自编译 EFI：** `loader.efi` 1,809,408 B，SHA-256 `198813c03cb9a1e6eeada6d7138e8ef57b133a453566f24dd86b1ffca87ec34d`；banner `v2.3.0-rc7 (built Thu 2026-12-31 18:44:38 +08:00)`。运行时资产未改；只替换 loader、写入 `tx.ini` 并新增 marker。
- **系统内：** `ssdiag-x86_64-windows-0.9.14.exe`；本地 OVR 包装器 `ovr-wrapper.ps1` 与高完整性 helper `ovr-high-enable-helper.ps1`（附件）。
- **原始官方 rc7：** release ZIP SHA-256 `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f`；原 loader `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`（1,816,576 B）；自定义 loader 从其源码快照修改后构建。

## GPU 与平台 / GPU and platform

- **GPU：** NVIDIA GeForce RTX 4060 Ti 8 GB，AD104 刷新版，`10de:2788`，SUBSYS `187610DE`，BDF `2f:00.0`；VBIOS `95.04.6c.00.00`；8188 MiB（驱动）/8192 MiB（GPU-Z），128-bit GDDR6；**无改卡、无改 VBIOS、无硬件修改**。
- **CPU / 主板 / BIOS：** AMD Ryzen 9 5950X；MSI MEG X570 GODLIKE（MS-7C34）；BIOS `1.L0`（06/30/2023）；32 GiB RAM。
- **OS / 驱动：** Windows 11 26H2 Build 26300.10251；NVIDIA **617.14**（`32.0.16.1714` legacy，2026-09-17）；160 W 默认功耗墙。
- **显示 / 多卡：** 单张 4060 Ti 直连显示，主机无核显；无多卡/eGPU。GPU-Z：`PCIe x8 4.0 @ x8 4.0`。
- **启动 / 安全：** 内部 NVMe 的 16 GiB FAT32 **F: 数据分区**（非 ESP），F11 一次性 UEFI 启动；不设默认启动项、不改系统 ESP/BootOrder。Secure Boot **OFF**；CSM **未知**；ReBAR **Enabled**，BAR1 8192 MiB；HVCI ON / runtime clear。
- stock 拓扑：17/30 TPC = **34/60 SM**；`RECONF=[0,1,0,0,0]`、`OVR=[0,0,0,0,0]`，唯一可回收候选是 `GPC1.TPC0` plain `[REC]`（GPC0/GPC2 为整 GPC 禁用，GPC2.TPC1 为 `[DEF]`）。完整清单见附件 `inventory.txt`。

## 操作过程 / Procedure

1. 准备官方 v2.3.0-rc7 的 `ad102` 资产（NVIDIA 610.43.03 固定输入 + 本机 617.14 DriverStore badge）；保持原有 payload/booter/fwimage 等运行时资产不变。
2. 用下方补丁构建自定义 loader，替换 `F:\EFI\BOOT\BOOTX64.EFI`；将 `F:\tx.ini` 设为只有 `quadro = false` 的有效配置；新增 `F:\tx-ada-core-only.txt` marker（418 B，存在即可，文本仅说明用途）。**不要在保留该 marker 时使用 `tx-no-flr.txt`、`force_continue` 或无 payload 布局**，`main.rs` 会在接触 GPU 前拒绝。
3. 保存工作后**完全关机并重新上电**（不用 Restart/休眠/快速启动）；POST 时按 F11，选择 F: 的 UEFI 入口。出现 `nv-uefi-unlocker v2.3.0-rc7` 版本屏后按 **Space/Enter** 手动确认；不要设 F: 为默认启动项。
4. EFI 正常交棒 Windows 后，先只读验证：张量 stock、Quadro stock、34 SM、`RECONFIG_PLM=0xffffffff`。确认标志后，以管理员 PowerShell 运行高权限 OVR 包装器（本机唯一显示 GPU，OVR 期间屏幕会短暂黑屏/掉线）：

   ```powershell
   powershell.exe -NoProfile -ExecutionPolicy Bypass -File <path>\ovr-wrapper.ps1 `
     -OutputBase <new-dir>\ovr-race-force `
     -SyncTimeoutMs 60000 -SettleSeconds 5 -UseHighEnableHelper
   ```

   包装器预装固定哈希的临时 `pmxdrv.sys`，`pnputil /disable-device ... /force` 预禁用单显示 GPU，再运行：

   ```text
   ssdiag-x86_64-windows-0.9.14.exe --select 2788 --ovr-race --sync-wpr \
     --gpc 1 --ovr-mask 0x1 --sync-timeout-ms 60000 --trigger-cmd <signal-file>
   ```

5. 本次仅执行一次 OVR，**成功**（19:41:24–19:41:37）：高权限 helper 为 `High Mandatory Level`，第 1 次 `pnputil /enable-device` 成功（`attempt=1 pnputil_exit=0`，PnP `OK / CM_PROB_NONE`）；三阶段时序为 `T_gsp +893.229 ms`、drop `T_gsp+90.003 ms`、WPR1-lock 于 `+1010.729 ms`（margin **27.500 ms**）、restore `lock+1.002 ms`；返回 `RESULT=RACE-OK`。之后没有重试、没有重启，直到性能测试结束。
6. 回滚：恢复官方 rc7 的 `BOOTX64.EFI` 和 `tx.ini`，删除 `tx-ada-core-only.txt`；状态本身是易失的，正常 Windows 重启即可清除 OVR/EFI 效果。未修改系统 ESP 或 NVRAM。

## 仅核心源码改动 / Core-only source changes {#code}

设计目标：**只让 EFI 完成原厂 payload 需要的前置工作，不写入张量/Quadro，不改变固件的 stock 选择器；核心仍由 Windows OVR 单独回收。**

1. **`loader/src/config.rs`**：新增 `ADA_CORE_ONLY_MARKER = "\\tx-ada-core-only.txt"` 与 `ada_core_only()` 探针；只在 `#[cfg(feature = "tx")]` 下存在，作为本地实验开关，不进入 consolidated ini schema。
2. **`loader/src/tx.rs`**：
   - marker 仅在 `assets.family == "ad102"` 时生效；
   - 强制 `tx_quadro = false`，并令 host 的 SS0/SS1 写入跳过（`no_ss`）；payload 仍完整执行、原厂签名仍恢复、FLR 仍执行、Gate 仍保持开放；
   - **pre-FLR** 读取当前 SS pair；若 SS0 **或** SS1 等于解锁目标值，或带 payload/FLR 不成立，直接拒绝；
   - **post-FLR** 要求 SS0/SS1 与 pre-FLR 逐字相同，且两者都不等于解锁目标；否则拒绝交棒；
   - `force_continue` 路径在 core-only 模式下也跳过 selector 写入；
   - `HANDOFF-OUT` 的 `ss0_unlock=false/ss1_unlock=false` 是预期形状，打印专门说明；**本补丁不写 GPC_OVR**，仍需 Windows OVR。
3. **`loader/src/tx_booter.rs`**：POST-GOP 校验从“SS 必须为解锁值”改为“SS 必须仍等于 pre-FLR stock pair，且 `XVE_PLM`、`RECONFIG_PLM` 保持开放”；避免把核心回收前置状态误判为失败。
4. **`loader/src/main.rs`**：在 detach/任何 GPU 事务前拒绝 `core-only + force_continue`、`core-only + tx-no-flr`、`core-only + 无 payload` 的组合，避免调试臂绕过 pre-FLR 守卫或移除 OVR 所需的 payload；该检查和核心 marker 一样只在 family 为 `ad102` 时生效。

**关键代码（摘要，完整 diff 附后）：**

```rust
// config.rs
#[cfg(feature = "tx")]
pub const ADA_CORE_ONLY_MARKER: &str = "\\tx-ada-core-only.txt";

#[cfg(feature = "tx")]
pub fn ada_core_only() -> bool {
    probe(ADA_CORE_ONLY_MARKER)
}
```

```rust
// tx.rs（示意：实际上下文见完整 patch）
let core_only_marker = crate::config::ada_core_only();
let ada_core_only = assets.family == "ad102" && core_only_marker;
if ada_core_only {
    info!("TX-ADA-CORE-ONLY: ... host SS0/SS1 and Quadro override writes are disabled ...");
}
let mut tx_quadro = crate::config::quadro();
if ada_core_only {
    tx_quadro = false;
}
let no_ss = ada_core_only
    || (family_is_turing(assets.family)
        && crate::tx::probe_file("\\tu10x-no-ss.txt"));
```

<details>
<summary>完整补丁：core-only.patch（4 个文件，418 行；同时作为附件 core-only.patch）</summary>

```diff
--- a/loader/src/config.rs
+++ b/loader/src/config.rs
@@ -28,10 +28,17 @@
 use alloc::format;
 use alloc::string::{String, ToString};
 use alloc::vec::Vec;
 
 const INI: &CStr16 = cstr16!(r"\tx.ini");
+
+/// Experimental AD102 core-only marker: skip the host SS0/SS1 and Quadro
+/// writes while still allowing the Ada payload to open RECONFIG_PLM for the
+/// later in-OS OVR core recovery. Marker-only by design: this is a local
+/// research build, not part of the consolidated ini schema.
+#[cfg(feature = "tx")]
+pub const ADA_CORE_ONLY_MARKER: &str = "\\tx-ada-core-only.txt";
 
 struct State {
     resolved: Option<Resolved>,
     refusals: Vec<String>,
     warnings: Vec<String>,
@@ -480,10 +487,19 @@
 pub fn quadro() -> bool {
     if let Some(v) = ini().and_then(|r| r.quadro) {
         return v;
     }
     !probe("\\tx-no-quadro.txt")
+}
+
+/// Experimental AD102 core-only marker. Present means "do not write the
+/// tensor selectors or the Quadro override; keep the core-recovery gate open
+/// for an in-OS OVR". The call sites restrict its effect to the `ad102`
+/// family so an accidentally copied marker cannot alter another family.
+#[cfg(feature = "tx")]
+pub fn ada_core_only() -> bool {
+    probe(ADA_CORE_ONLY_MARKER)
 }
 
 /// Stage B reallocation policy (`rebar_realloc = shift-only|best-effort`,
 /// ini-only by design): `shift-only` allows only InPlace/Move inside the
 /// live parent window (zero bridge writes); `best-effort` is the full
--- a/loader/src/main.rs
+++ b/loader/src/main.rs
@@ -1596,10 +1596,29 @@
     if let Err(e) = tx::validate_asset_sizes(&assets) {
         info!("TX: asset validation failed ({e:?}) - nothing was touched, chain-loading Windows");
         return CardOutcome::NotAttempted;
     }
 
+    // Local AD102 core-only experiment: the pre-FLR stock-SS guard and the
+    // post-GOP verification depend on the normal FLR success path. Refuse
+    // force-continue / no-FLR combinations before any GPU interaction rather
+    // than retaining a selector-write or verdict-bypass path under the
+    // core-only marker. A marker without a payload cannot open RECONFIG_PLM
+    // for the in-OS OVR core stage either, so refuse that shape too.
+    #[cfg(feature = "tx")]
+    if family == "ad102" && config::ada_core_only() {
+        let force_continue = config::flag(config::FlagArm::ForceContinue);
+        let no_flr = config::probe("\\tx-no-flr.txt");
+        if force_continue || no_flr || assets.v67.is_none() {
+            info!(
+                "TX-ADA-CORE-ONLY: REFUSED - marker requires the normal FLR path and an Ada payload (force_continue={force_continue}, tx-no-flr={no_flr}, payload_present={}); remove the incompatible arm or marker - zero GPU transaction, card skipped",
+                assets.v67.is_some()
+            );
+            return CardOutcome::NotAttempted;
+        }
+    }
+
     // Opt-in pre-transaction identity gate (see identity.rs). Absent
     // \tx-prom-sha256.txt = not configured, proceed exactly as before
     // (field-proven default). Present-but-refused = refuse here, before any
     // GPU interaction - this is NOT skip-class, the operator asked for a
     // check and it failed, so it is reported as not-attempted rather than
--- a/loader/src/tx.rs
+++ b/loader/src/tx.rs
@@ -1113,10 +1113,11 @@
     post: PostUnlockRebar<'_>,
     claim: &crate::tx_detach::Claim,
     quadro_applied: bool,
     payload_mode: bool,
     tx_relock: bool,
+    core_only_ss: Option<(u32, u32)>,
 ) -> bool {
     if !payload_mode {
         info!(
             "POST-REBAR: skipped - chain-replay mode has no default unlock payload to open \
              XVE_PLM/RECONFIG_PLM on 40-series; zero ReBAR writes"
@@ -1173,13 +1174,21 @@
          XVE_PLM(0x88ff4)={xve_plm:#010x} RECONFIG_PLM(0x8200d8)={reconf_plm:#010x}"
     );
     let quadro_ok = !quadro_applied
         || (feat_quadro == tb::QUADRO_UNLOCK
             && (readout0 & tb::QUADRO_READOUT_MASK) == tb::QUADRO_READOUT_UNLOCK);
+    let ss_ok = match core_only_ss {
+        Some((want0, want1)) => {
+            ss0 == want0
+                && ss1 == want1
+                && want0 != tb::SS0_UNLOCK
+                && want1 != tb::SS1_UNLOCK
+        }
+        None => ss0 == tb::SS0_UNLOCK && ss1 == tb::SS1_UNLOCK,
+    };
     let aon_ok = feat_plm == 0xffff_ffff
-        && ss0 == tb::SS0_UNLOCK
-        && ss1 == tb::SS1_UNLOCK
+        && ss_ok
         && quadro_ok;
     let gates_ok = xve_plm == 0xffff_ffff && reconf_plm == 0xffff_ffff;
     if !aon_ok || !gates_ok {
         info!(
             "POST-REBAR: CRITICAL - 40-series unlock state did not survive the post-unlock SBR \
@@ -1189,12 +1198,13 @@
              this session"
         );
         return false;
     }
     info!(
-        "POST-REBAR: unlock survived SBR intact (AON FEAT/SS/Quadro + XVE_PLM/RECONFIG_PLM \
-         readback verified) - proceeding to Stage B placement and XVE pair"
+        "POST-REBAR: unlock survived SBR intact (AON FEAT/{} + XVE_PLM/RECONFIG_PLM \
+         readback verified) - proceeding to Stage B placement and XVE pair",
+        if core_only_ss.is_some() { "stock-SS" } else { "SS/Quadro" }
     );
     let rebar_force = crate::config::flag(crate::config::FlagArm::RebarForce);
     let mut pair_result: Result<(), TxError> = Ok(());
     let mut pair_skipped = false;
     let mut refused_before_write = false;
@@ -1336,13 +1346,21 @@
         rd(regs::RECONFIG_PLM),
     );
     let fb_rb = rd(0x0008_8610);
     let cap_rb = rd(0x0008_8bbc);
     let ctl_rb = rd(0x0008_8bc0);
+    let ss2_ok = match core_only_ss {
+        Some((want0, want1)) => {
+            ss0_2 == want0
+                && ss1_2 == want1
+                && want0 != tb::SS0_UNLOCK
+                && want1 != tb::SS1_UNLOCK
+        }
+        None => ss0_2 == tb::SS0_UNLOCK && ss1_2 == tb::SS1_UNLOCK,
+    };
     let intact2 = plm2 == 0xffff_ffff
-        && ss0_2 == tb::SS0_UNLOCK
-        && ss1_2 == tb::SS1_UNLOCK
+        && ss2_ok
         && xve2 == 0xffff_ffff
         && reconf2 == 0xffff_ffff;
     info!(
         "POST-REBAR: unlock recheck after pair attempt: FEAT_PLM={plm2:#010x} \
          SS0={ss0_2:#010x} SS1={ss1_2:#010x} XVE_PLM={xve2:#010x} \
@@ -1961,10 +1979,25 @@
     if tu11x_standard {
         info!(
             "TX-TU11X: standard unlock flow (same policy level as 20-series): four-gate golden payload -> volatile fuse-shadow Gen3 host stage (four PLM gates kept OPEN) -> stock signature restore -> clean post-Gen3 FLR (acceptance mechanism, 30-series-isomorphic) -> post-FLR read-back; NO FEAT/SS selector writes, NO gate-close writes, NO FEAT relock"
         );
     }
+    let core_only_marker = crate::config::ada_core_only();
+    let ada_core_only = assets.family == "ad102" && core_only_marker;
+    if core_only_marker && !ada_core_only {
+        info!(
+            "TX-ADA-CORE-ONLY: {} present but ignored on family '{}' - only ad102 may use the core-only marker",
+            crate::config::ADA_CORE_ONLY_MARKER,
+            assets.family
+        );
+    }
+    if ada_core_only {
+        info!(
+            "TX-ADA-CORE-ONLY: {} active - host SS0/SS1 and Quadro override writes are disabled; stock selectors are retained and the payload-opened RECONFIG_PLM remains available for the in-OS OVR core recovery",
+            crate::config::ADA_CORE_ONLY_MARKER
+        );
+    }
 
     // FEAT gate at handoff. DEFAULT (all families): the gate stays OPEN -
     // the SS override values are the payload and they are AON, so the open
     // gate buys the in-OS write surface (ssdiag --reapply) at no cost to
     // the unlock. The 2026-11-08 TU106 bench closed the old Run A/B
@@ -1981,11 +2014,17 @@
     if tx_relock {
         info!("TX: relock arm present - the FEAT gate gets RELOCKED at handoff (legacy shape)");
     } else if family_is_turing(assets.family) && !crate::ultrafast() {
         info!("TX: FEAT gate stays OPEN at handoff (default since 2026-11-08; the relock arm restores the legacy relock)");
     }
-    let tx_quadro = crate::config::quadro();
+    let mut tx_quadro = crate::config::quadro();
+    if ada_core_only {
+        if tx_quadro {
+            info!("TX-ADA-CORE-ONLY: Quadro override forced OFF even though the default/ini says enabled - zero Quadro writes");
+        }
+        tx_quadro = false;
+    }
     if !tu11x_standard {
         if tx_quadro {
             if family_is_turing(assets.family) {
                 info!(
                     "TX: Quadro override enabled (default ON; opt out with quadro = false or \\tx-no-quadro.txt) - will write Turing FEAT_OVR_QUADRO (0x409654={:#010x}) behind FEAT_PLM (0x409650) and verify FECS_FEATURE_READOUT (0x409660)",
@@ -2666,10 +2705,11 @@
         // values), then the same FLR + handoff unwind as a plain failure.
         info!("TX: FORCE-CONTINUE: booter failed but the marker file demands the unwind - selector probe under locked PLM follows (expected readback: fuse values unchanged; the payload ROP never ran)");
     }
 
     let mut quadro_applied = false;
+    let mut core_only_ss_before: Option<(u32, u32)> = None;
     let mut turing_gpc_flr_done = false;
     let mut tpc_edit_report: Option<crate::cmp_fuse_core::TpcEditReport> = None;
     if payload_mode {
         if booter_ok {
             if tu11x_standard {
@@ -2720,19 +2760,27 @@
             } else {
             // Isolation experiment (\tu10x-no-ss.txt): PLM open ONLY, no SS
             // writes - separates "PLM open" from "the 0x88888888/0x8 values"
             // as the Code-43 variable. Turing SS0/SS1 live at 0x409664/6c,
             // NOT the GA10x/Ada 0x82381c/820 (cmp50hx lines 294-296).
-            let no_ss = family_is_turing(assets.family)
-                && crate::tx::probe_file("\\tu10x-no-ss.txt");
+            let no_ss = ada_core_only
+                || (family_is_turing(assets.family)
+                    && crate::tx::probe_file("\\tu10x-no-ss.txt"));
             let (ss0_at, ss1_at) = if family_is_turing(assets.family) {
                 (tb::TU10X_FEAT_SS0, tb::TU10X_FEAT_SS1)
             } else {
                 (0x0082_381c, 0x0082_3820)
             };
             if no_ss {
-                info!("SELECTOR RESULT: SS writes SKIPPED (tu10x-no-ss isolation marker) - PLM open only");
+                if ada_core_only {
+                    info!(
+                        "SELECTOR RESULT: host SS0/SS1 and Quadro writes SKIPPED ({} core-only marker) - selectors left at stock; no tensor override, payload-opened RECONFIG_PLM retained for in-OS core OVR",
+                        crate::config::ADA_CORE_ONLY_MARKER
+                    );
+                } else {
+                    info!("SELECTOR RESULT: SS writes SKIPPED (tu10x-no-ss isolation marker) - PLM open only");
+                }
             }
             if !no_ss {
                 let selectors = tb::write_selector(gpu, "SS0", ss0_at, tb::SS0_UNLOCK)
                     .and_then(|_| tb::write_selector(gpu, "SS1", ss1_at, tb::SS1_UNLOCK));
                 if let Err(e) = selectors {
@@ -2952,13 +3000,17 @@
             let (ss0_at, ss1_at) = if family_is_turing(assets.family) {
                 (tb::TU10X_FEAT_SS0, tb::TU10X_FEAT_SS1)
             } else {
                 (0x0082_381c, 0x0082_3820)
             };
-            let _ = tb::write_selector(gpu, "SS0", ss0_at, tb::SS0_UNLOCK);
-            let _ = tb::write_selector(gpu, "SS1", ss1_at, tb::SS1_UNLOCK);
-            info!("FORCE-SELECTOR probe done (the selector read lines above carry the verdict)");
+            if ada_core_only {
+                info!("CORE-ONLY: FORCE-CONTINUE selector probe skipped - zero SS writes (force-continue is incompatible with the core-only marker)");
+            } else {
+                let _ = tb::write_selector(gpu, "SS0", ss0_at, tb::SS0_UNLOCK);
+                let _ = tb::write_selector(gpu, "SS1", ss1_at, tb::SS1_UNLOCK);
+                info!("FORCE-SELECTOR probe done (the selector read lines above carry the verdict)");
+            }
         }
     }
 
     if family_is_turing(assets.family) && !tu11x_standard && turing_gpc_flr_done {
         // The two-pass whole-GPC path already ran the post-edit FLR and
@@ -3155,12 +3207,50 @@
             info!("TU11X-GEN3: re-applying the combined ReBAR pair after the clean FLR (select={select}, advertise={advertise})");
             crate::tx::run_rebar_with_route(gpu, gpu.pci, select, advertise, route)?;
             info!("TU11X-GEN3: ReBAR pair re-applied and readback-verified after FLR");
         }
     } else {
-        let flr_expect_unlock = payload_mode && booter_ok;
+        let mut flr_expect_unlock = payload_mode && booter_ok;
+        if payload_mode && booter_ok && ada_core_only {
+            let pre0 = gpu.read32(regs::FEAT_SS0)?;
+            let pre1 = gpu.read32(regs::FEAT_SS1)?;
+            if pre0 == tb::SS0_UNLOCK || pre1 == tb::SS1_UNLOCK {
+                info!(
+                    "CORE-ONLY: REFUSED - SS0={pre0:#010x} SS1={pre1:#010x} already contains an unlock-target selector before FLR (want neither SS0={:#010x} nor SS1={:#x}); the stock-selector invariant is not met, aborting without accepting this run",
+                    tb::SS0_UNLOCK,
+                    tb::SS1_UNLOCK
+                );
+                return Err(TxError::EIO);
+            }
+            info!(
+                "CORE-ONLY pre-FLR: stock selectors SS0={pre0:#010x} SS1={pre1:#x} (neither is an unlock-target selector); this exact pair must survive the FLR"
+            );
+            core_only_ss_before = Some((pre0, pre1));
+            flr_expect_unlock = false;
+        }
         tb::flr_phase(gpu, assets.family, flr_expect_unlock)?;
+        if let Some((pre0, pre1)) = core_only_ss_before {
+            let ss0 = gpu.read32(regs::FEAT_SS0)?;
+            let ss1 = gpu.read32(regs::FEAT_SS1)?;
+            if ss0 != pre0 || ss1 != pre1 {
+                info!(
+                    "CORE-ONLY POST-FLR FAILED: stock selectors changed across the FLR (SS0 {pre0:#010x} -> {ss0:#010x}, SS1 {pre1:#x} -> {ss1:#x}); refusing the handoff"
+                );
+                return Err(TxError::EIO);
+            }
+            if ss0 == tb::SS0_UNLOCK || ss1 == tb::SS1_UNLOCK {
+                info!(
+                    "CORE-ONLY POST-FLR FAILED: SS0={ss0:#010x} SS1={ss1:#x} contains an unlock-target selector despite the skipped writes (want neither SS0={:#010x} nor SS1={:#x}); refusing the handoff",
+                    tb::SS0_UNLOCK,
+                    tb::SS1_UNLOCK
+                );
+                return Err(TxError::EIO);
+            }
+            info!(
+                "POST-FLR: ADA core-only selectors unchanged across FLR (SS0={ss0:#010x} SS1={ss1:#x}, stock retained; no tensor override); payload gates remain open for in-OS OVR"
+            );
+        }
         if quadro_applied {
             let q_ovr = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_QUADRO as u64);
             let q_ro0 = gpu.pci.bar_read_u32(gpu.bar, regs::FEAT_READOUT_0 as u64);
             info!("POST-FLR: QUADRO ovr={q_ovr:#010x} readout0={q_ro0:#010x}");
             if q_ovr != tb::QUADRO_UNLOCK
@@ -3226,10 +3316,11 @@
                 post,
                 &claim,
                 quadro_applied,
                 payload_mode,
                 tx_relock,
+                core_only_ss_before,
             ) {
                 return Err(TxError::EIO);
             }
         } else {
             info!(
@@ -3309,11 +3400,17 @@
     // legacy path reconnects the vendor stack instead), so the
     // last state readback before this point predates a driver load. Cheap,
     // read-only, and the only way to tell "the console rebuild re-derived
     // the FEAT block" apart from "the Windows driver pass did".
     if !crate::ultrafast() {
-        tb::probe_post_console(gpu, &assets.family, payload_mode, tx_relock);
+        tb::probe_post_console(
+            gpu,
+            &assets.family,
+            payload_mode,
+            tx_relock,
+            core_only_ss_before,
+        );
     }
 
     // Unwind: release every DMA buffer.
     let _ = booter_dma.release(gpu.pci);
     let _ = sig_dma.release(gpu.pci);
@@ -4895,10 +4992,14 @@
         tss0 == crate::tx_booter::SS0_UNLOCK && tss1 == crate::tx_booter::SS1_UNLOCK,
         ss0 == crate::tx_booter::SS0_UNLOCK,
         ss1 == crate::tx_booter::SS1_UNLOCK,
         plm == 0xffff_ffff,
     );
+    #[cfg(feature = "tx")]
+    if crate::config::ada_core_only() {
+        info!("HANDOFF-OUT: \\tx-ada-core-only.txt is present on this boot - stock SS0/SS1 and stock Quadro are the requested shape; ss0_unlock/ss1_unlock=false above is expected for a successful core-only boot. Use the POST-GOP core-only verdict and the in-OS readback, not the SS-unlock booleans.");
+    }
 }
 
 /// Emergency FLR on any transaction failure: wipes every half-state we may
 /// have left (engine resets, BCR switches, full DMA queues, SEC bit state)
 /// so the Windows driver receives a cold-boot-equivalent card. TOTORONG's
--- a/loader/src/tx_booter.rs
+++ b/loader/src/tx_booter.rs
@@ -1143,10 +1143,11 @@
 pub fn probe_post_console(
     gpu: &TxGpu,
     family: &str,
     payload_mode: bool,
     tx_relock: bool,
+    core_only_ss: Option<(u32, u32)>,
 ) {
     if family == "tu11x" {
         // TU11x standard flow: the FEAT block is not the unlock carrier (the
         // payload opens the four fuse-shadow PLM gates, the host stage keeps
         // them OPEN and applies volatile shadow overrides + a clean FLR).
@@ -1227,16 +1228,18 @@
         gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::CANARY_A as u64),
         gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::CANARY_B as u64),
     );
     let can = crate::tx::canary_verdict(can_a, can_b);
     info!("POST-GOP: FEAT_PLM={plm:#x} SS0={ss0:#x} SS1={ss1:#x} READOUT_1={readout:#010x} WPR2_LO={wpr_lo:#010x} WPR2_HI={wpr_hi:#x} CANARY={can}({can_a:#010x}/{can_b:#010x}) (read-only, after the console rebuild)");
+    let mut ada_gates_ok = true;
     if family == "ad102" {
         let xve_plm = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::XVE_PLM as u64);
         let reconf_plm = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::RECONFIG_PLM as u64);
+        ada_gates_ok = xve_plm == 0xffff_ffff && reconf_plm == 0xffff_ffff;
         info!(
             "POST-GOP: Ada gates XVE_PLM={xve_plm:#010x} RECONFIG_PLM={reconf_plm:#010x} ({})",
-            if xve_plm == 0xffff_ffff && reconf_plm == 0xffff_ffff {
+            if ada_gates_ok {
                 "gates intact after GOP reconnect"
             } else {
                 "gates NOT intact - XVE_PLM/RECONFIG_PLM changed during GOP reconnect or driver init"
             }
         );
@@ -1266,11 +1269,25 @@
             )
         }
     } else {
         (0xffff_ffff, "gate handed off open (default since the 2026-11-08 bench)")
     };
-    if plm == want_plm && ss0 == SS0_UNLOCK && ss1 == SS1_UNLOCK {
+    if let Some((want_ss0, want_ss1)) = core_only_ss {
+        let stock_ok = ss0 == want_ss0
+            && ss1 == want_ss1
+            && want_ss0 != SS0_UNLOCK
+            && want_ss1 != SS1_UNLOCK;
+        if plm == want_plm && stock_ok && ada_gates_ok {
+            info!(
+                "POST-GOP: ADA core-only state intact after the console rebuild (FEAT_PLM={plm:#x} = {want_note}; SS0={ss0:#010x} SS1={ss1:#x} still the exact stock pair; RECONFIG_PLM/XVE_PLM remain open for in-OS OVR)"
+            );
+        } else {
+            info!(
+                "POST-GOP: ADA core-only state NOT intact after the console rebuild (want plm={want_plm:#x}, stock ss0={want_ss0:#010x} ss1={want_ss1:#x}, gates_ok={ada_gates_ok}; got plm={plm:#x} ss0={ss0:#010x} ss1={ss1:#x}) - suspect the card's own GOP StartImage/devinit (or the firmware), not the Windows driver"
+            );
+        }
+    } else if plm == want_plm && ss0 == SS0_UNLOCK && ss1 == SS1_UNLOCK {
         info!("POST-GOP: unlock intact after the console rebuild (FEAT_PLM={plm:#x} = {want_note})");
     } else {
         info!(
             "POST-GOP: unlock NOT intact after the console rebuild (want plm={want_plm:#x} ss0={SS0_UNLOCK:#x} ss1={SS1_UNLOCK:#x}, got plm={plm:#x} ss0={ss0:#x} ss1={ss1:#x}) - suspect the card's own GOP StartImage/devinit (or the firmware), not the Windows driver"
         );
```

</details>

## 编译方式 / Build instructions

### 实际使用环境

| 项目 | 值 |
|---|---|
| 主机工具链 | Rust **1.101.0**（`cargo 1.101.0 (6b5fa4792 2026-12-16)`、`rustc 1.101.0 (4fe83d837 2026-12-22)`） |
| host triple | `x86_64-pc-windows-gnu`；便携安装在 `.toolchains`，未改系统 PATH |
| UEFI target | `x86_64-unknown-uefi`（`rustup target list --installed` 同时列出 host 和 UEFI） |
| 编译命令 | `cargo efi-tx`（退出码 0） |
| 产物 | `target\x86_64-unknown-uefi\release\loader.efi`，1,809,408 B，SHA-256 `198813c03cb9a1e6eeada6d7138e8ef57b133a453566f24dd86b1ffca87ec34d` |

### 从干净 v2.3.0-rc7 源码复现

```powershell
# 1) 应用补丁（在任何未修改的 v2.3.0-rc7 源码根目录）
git apply --check core-only.patch
git apply core-only.patch

# 2) 如尚未安装 UEFI target
rustup target add x86_64-unknown-uefi

# 3) 构建：实际成功路径只编译 loader；资产沿用官方 rc7 的 ad102 布局
cargo efi-tx

# 4) 产物检查
python check_efi.py target\x86_64-unknown-uefi\release\loader.efi
```

- 成功日志：`Finished release profile [optimized] target(s) in 25.06s`；`check_efi.py` 输出 `PE32+ x64 EFI application`、`TX banner: YES`、恰好一个 TX banner、`VERDICT: TX build (gated artifact)`。
- `cargo efi`（非 TX 只读构建）也编译成功（10.75s），确认 shared config 改动未破坏只读构建。
- 目标主机分别跑了 `txini` 44、`reswin` 82、`romcore` 10、`sim` 208（1 ignored）共 **344 通过、0 失败**；完整 `cargo xt` 在这台最小 GNU 工具链上因缺 `as.exe` 卡在既有 `getrandom/raw-dylib` 依赖，**不是 loader 编译失败**；UEFI 构建和上述 host test 子集不经过该路径。
- 本机成功路径**没有重新生成 NVIDIA 资产**：沿用官方 rc7 的 `ad102` payload/booter/FWSEC 等，只把自编译 `loader.efi` 放到 `EFI/BOOT/BOOTX64.EFI`。若要完全从源码重建 host 资产，使用上游 README 的 MSVC 工具链步骤（本报告未验证 MSVC 重编该补丁）。
- **安装步骤：**将 `target\x86_64-unknown-uefi\release\loader.efi` 复制为 `F:\EFI\BOOT\BOOTX64.EFI`；`tx.ini` 至少包含 `quadro = false`（实际完整文件见附件）；新增 `F:\tx-ada-core-only.txt`。不要用 `tx-no-quadro.txt`（与 `tx.ini` 同时使用会形成配置冲突）；不要在无 payload 时启用该 marker。Secure Boot 需要关闭或自行签名；本次为 Secure Boot OFF。

## EFI 执行结果 / EFI execution result

本次完整日志为附件 `loader.log`（76,022 B，712 行，SHA-256 `c3b555b6b7bf68972508ea4e67c5c1eefc627158c523452d0fa9e63d9c80d1b1`），来自 19:36:08 冷启动：

```text
CONFIRM: no armed marker - Space/Enter/30s confirm semantics
CONFIRM: Space pressed, proceeding
TX-ADA-CORE-ONLY: \tx-ada-core-only.txt active - host SS0/SS1 and Quadro override writes are disabled;
                  stock selectors are retained and the payload-opened RECONFIG_PLM remains available
                  for the in-OS OVR core recovery
TX: payload fnv1a32=0x88990799 matches the pinned image (ad102)
TX: execution verified
SELECTOR RESULT: host SS0/SS1 and Quadro writes SKIPPED (\tx-ada-core-only.txt core-only marker)
TX: stock signature restored
CORE-ONLY pre-FLR: stock selectors SS0=0x71701012 SS1=0x5
POST-FLR: ADA core-only selectors unchanged across FLR (SS0=0x71701012 SS1=0x5, stock retained;
          no tensor override); payload gates remain open for in-OS OVR
POST-GOP: ADA core-only state intact after the console rebuild (... SS0=0x71701012 SS1=0x5 still
          the exact stock pair; RECONFIG_PLM/XVE_PLM remain open for in-OS OVR)
FINAL: transaction complete, all DMA released, bridge BME restored
CHAIN-BOUNDARY: StartImage enter
```

- 完成阶段：payload fnv1a32 匹配 → WPR2 verified → Booter fired → `TX: execution verified` → host SS/Quadro 跳过 → stock signature 恢复 → pre-FLR stock pair 保存 → FLR → post-FLR/post-GOP 精确相等 → FINAL → Windows 启动。
- `HANDOFF-OUT` 中 `ss0_unlock=false / ss1_unlock=false` 是仅核心模式的预期结果，**不是失败**；`ga/ada:plm_open=true`，payload 仍已打开 OVR 所需门。日志和 Windows 读回共同确认 host 没有写 SS0/SS1 或 Quadro override。
- **EFI 完成后没有新增 SM**：Windows 先读到 17/30 TPC = 34 SM、OVR 全 0；核心增加只发生在后续 OVR。该 loader 自身写的是 0 次 SS/Quadro，但仍写入 payload 的 FEAT/XVE/RECONFIG 门。

## 系统内验证 / In-OS verification

1. **OVR 前（EFI 后）**：`ssdiag-pre-ovr.txt` 显示张量 stock、Quadro stock、FEAT/XVE/RECONFIG 门开放、TPC 17/30 = 34 SM、CUDA 34 SM、OVR 全 0、GPU-Z 4352 shader。`VERDICT [ada]: NOT_UNLOCKED` 是预期，只说明 SS 不在解锁值。
2. **OVR 后**（19:41，同一 boot；原始输出节选）：

```text
plan: GPC1 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x1 -> drop 0x1 / target 0x0 | experimental_opt=false
PHASE 1 arm: GPC1 OVR <- 0x1 readback=0x1 STATUS=0x0 -> OK
[+893.229ms] T_gsp DETECTED: sync(0x1fa818)=0x08000800
[+983.232ms] PHASE 2 drop (T_gsp+90.003ms): GPC1 OVR <- 0x0 readback=0x0 STATUS=0x1 OK
[+1010.729ms] WPR1 LOCK DETECTED: sync(0x1fa818)=0x08000880 (drop->lock margin 27.500ms)
[+1011.732ms] PHASE 3 restore (WPR1-lock+1.002ms): GPC1 OVR <- 0x1 readback=0x1 STATUS=0x0 OK
final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x194000a1 OK
ovr-race: RESULT=RACE-OK (timing/write read-backs verified; check Device Manager / nvidia-smi for driver acceptance)
```

3. 最终只读读回（`ssdiag.txt`；OVR 后和全部基准后状态相同）：

```text
QUADRO 0x00823808=0x01100080  READOUT_0 0x00823814=0x00000233
FEAT_PLM=0xffffffff  SS0=0x71701012  SS1=0x00000005  READOUT_1=0x00410080
XVE_PLM=0xffffffff  RECONFIG_PLM=0xffffffff
RECONF=[0x00000000, 0x00000001, 0x00000000, 0x00000000, 0x00000000]
OVR=[0x00000000, 0x00000001, 0x00000000, 0x00000000, 0x00000000]
GPC1 [ON][ON][ON][ON][ON][ON]  6 TPC / 12 SM
total: 18/30 TPC active = 36/60 SM
VERDICT [ada]: NOT_UNLOCKED
CANARY: intact + SS gone - no reset
```

- CUDA `driver_sm_count=36`、distinct SMID 36（0–35）；GPU-Z **4608 shader / 144 TMU / 48 ROP**。PnP `OK / CM_PROB_NONE`，驱动 617.14，160 W，GPU 错误事件 0，临时 `pmxdrv` 服务/驱动已清理。
- **`VERDICT NOT_UNLOCKED` 与 36 SM 并存正是本路线的特征**：张量仍 stock（`READOUT_1=0x00410080`），但 OVR 已把 GPC1 OVR 置 1；核心成功不能靠 `VERDICT`，要看 OVR/TPC/CUDA/GPU-Z。`canary` 行中的 `SS gone` 是“SS 不在解锁档”的通用提示，canary 本身完整。
- 全部负载后状态不变；没有 Code 43、TDR 或 GPU 错误事件。OVR 只执行了一次，没有同 session 重试。

## 原始证据 / Raw evidence

附件（`attachments/core-only/`）：

| 文件 | 大小 | 说明 |
|---|---:|---|
| `loader.log` | 76,022 B | 19:36 自定义 core-only loader 的完整日志；SHA-256 `c3b555b6…80d1b1` |
| `ssdiag-pre-ovr.txt` | 49,043 B | EFI 后、OVR 前：张量/Quadro stock、34 SM、OVR 0 |
| `ovr-race.txt` | 3,165 B | OVR 原始输出：`RESULT=RACE-OK`；SHA-256 见反馈包 manifest |
| `ovr-helper.log` / `ovr-timeline.txt` | 858 / 1,364 B | High Mandatory Level helper 1 次 enable 成功与包装器时间线 |
| `ssdiag.txt` | 48,751 B | 全部负载后的完整最终读回；36 SM、张量/Quadro stock |
| `gpuz.txt` | 1,988 B | 4608/144/48、ReBAR Enabled、驱动 617.14 |
| `inventory.txt` | 9,316 B | 完整平台/hardware inventory |
| `cuda-sm.txt` | 408 B | CUDA 36 SM / SMID 0–35 |
| `tx.ini` / `tx-ada-core-only.txt` | 1,040 / 418 B | 实际 F: 配置与 marker |
| `core-only.patch` | 20,480 B | 四文件完整源码补丁 |
| `build-info.txt` / `build-efi-tx.log` / `check-efi.txt` | 1,275 / 1,032 / 267 B | 工具链、构建输出、PE/TX banner 检查 |
| `ovr-wrapper.ps1` / `ovr-high-enable-helper.ps1` | 9,732 / 2,280 B | 可复现本次高权限 OVR 的本地脚本 |
| `installed-F-manifest.json` | 3,794 B | 安装后的 F: 文件哈希清单 |

核心原始证据的 SHA-256：`loader.log` = `c3b555b6b7bf68972508ea4e67c5c1eefc627158c523452d0fa9e63d9c80d1b1`；`ovr-race.txt` = `55b557daaea32a68bd815f917ca6ecfb8622e7d0b5fc8f482d269fc3ae247dcd`。完整补丁见上；没有缺失的 loader 输出或系统读回。

## 性能对比 / Performance comparison

条件：OVR 之后同一 boot（19:36:08 启动、19:41 OVR、19:46–19:56 测试），默认 **160 W**、驱动 617.14、无超频/定频；stock 基线为同日 16:03–16:13、同驱动/同功耗墙的 34 SM 默认态。FurMark 两轮 60 s；3DMark Time Spy v1.2 / Performance / 全屏 / VSync Off，**每状态单次**。

| 指标 | stock 34 SM | **core-only 36 SM** | 变化 |
|---|---:|---:|---:|
| 4096³ FP16 | 44.91 TFLOPS | **47.87 TFLOPS** | **+6.59%** |
| 4096³ BF16 | 45.04 TFLOPS | **48.07 TFLOPS** | **+6.73%** |
| 4096³ TF32 | 22.24 TFLOPS | **23.57 TFLOPS** | **+5.98%** |
| 4096³ FP8 E4M3 | 90.20 TFLOPS | **96.42 TFLOPS** | **+6.90%** |
| FurMark（两轮均值） | 11,964 | **11,517** | **-3.74%** |
| 3DMark 显卡分 | 13,349 | **13,751** | **+3.01%** |
| 3DMark 总分 | 12,960 | **13,300** | +2.62% |

- FurMark 原始两轮 11556/11478；SM 时钟/功率仍接近默认上限（约 2.37 GHz、158 W）。4096³ 误差检查全部通过，FP8 只检查有限值。核心增加 +2 SM（+5.88%）与 4096³ 张量提升 +6%～7% 同量级；张量远低于解锁档（例如 4096³ FP16 78.30），与 READOUT stock 一致。
- 8192³（两轮均值）FP16/BF16/TF32 = 42.265/42.87/21.70 TFLOPS，**低于 stock 34 SM 的 44.82/45.31/22.10**；该规模在 160 W 下不按 SM 数线性缩放，不能据此否定 OVR/作为核心收益的唯一指标。
- 图形方向依赖负载：3DMark 显卡分 +3.01%，FurMark -3.74%。FurMark 下降是否由 SM 拓扑、调度或其他因素导致，本报告未定位；不能把它简述为“所有图形都提升”。
- 与同卡 tensor-only 34 SM / Quadro ON 状态（另篇报告）相比，本路线没有张量解锁的巨大增益，只有上述核心带来的小增益；不能把本路线误读为“张量已开”。

## 限制条件与相关记录 / Limitations and related reports

- **这是本地实验补丁，不是上游 v2.3.0-rc7 的支持功能。** marker 仅在 `assets.family == "ad102"` 生效；本报告只验证了这一张 RTX 4060 Ti 8 GB `2788`、这一套 F: 布局与 VBIOS/驱动。未验证其他 40 系 family、其他 VBIOS/驱动、多卡、Linux、eGPU、S3/S4、长时间/热稳定性。
- OVR 是 Windows 内定时写入、每 boot 易失；F: 布局和 OVR 都不修改 VBIOS。正常 Windows Boot Manager 重启后回到 34 SM stock 基线。不要在 OVR 失败后的同一 boot 重试；应在完全断电后重新开始。
- 该卡只有 **GPC1.TPC0** 是 plain `[REC]`；GPC0/GPC2 整 GPC 禁用、GPC2.TPC1 为 `[DEF]`，不属于可回收对象。本报告不代表可以回收其他 SM 或整 GPC。
- 本机单 dGPU、无核显，普通 enable 触发曾在此平台出现过权限问题；本次高完整性 helper 第 1 次成功。此脚本不等同于通用上游方案，其他平台需按本机权限模型调整。
- 完整 `cargo xt` 未在本机最小 GNU 工具链跑通（缺 `as.exe` 导致既有 `getrandom` host 依赖失败）；`cargo efi-tx`、`cargo efi` 和 344 项 host test 子集通过。此环境限制不应解读为 loader 代码失败。
- 相关：[#237](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237)（AD102/Ada OVR 讨论）、[#391](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/391)（4060 Ti 16 GB/AD106，Linux OVR 34→36 SM）。本报告的差异点是 **same-boot 仅核心 OVR + 张量/Quadro 从 EFI 起保持 stock**，并附带可复现的本地接口/安全守卫实现。

## 附录 / Attachments

[build-efi-tx.log](https://github.com/user-attachments/files/37057417/build-efi-tx.log)
[build-info.txt](https://github.com/user-attachments/files/37057420/build-info.txt)
[check-efi.txt](https://github.com/user-attachments/files/37057419/check-efi.txt)
[core-only.patch](https://github.com/user-attachments/files/37057411/core-only.patch)
[cuda-sm.txt](https://github.com/user-attachments/files/37057412/cuda-sm.txt)
[gpuz.txt](https://github.com/user-attachments/files/37057406/gpuz.txt)
[installed-F-manifest.json](https://github.com/user-attachments/files/37057413/installed-F-manifest.json)
[inventory.txt](https://github.com/user-attachments/files/37057409/inventory.txt)
[loader.log](https://github.com/user-attachments/files/37057416/loader.log)
[ovr-helper.log](https://github.com/user-attachments/files/37057407/ovr-helper.log)
[ovr-race.txt](https://github.com/user-attachments/files/37057410/ovr-race.txt)
[ovr-timeline.txt](https://github.com/user-attachments/files/37057414/ovr-timeline.txt)
[ssdiag.txt](https://github.com/user-attachments/files/37057408/ssdiag.txt)
[ssdiag-pre-ovr.txt](https://github.com/user-attachments/files/37057415/ssdiag-pre-ovr.txt)
[tx-ada-core-only.txt](https://github.com/user-attachments/files/37057418/tx-ada-core-only.txt)

## Comment 4 — @ChangTan123 — 2026-12-31T15:39:42Z

# RTX 4060 Ti 四状态性能对比报告

日期：2026-12-31（数据窗口 16:03–20:04，+08:00）  
平台：NVIDIA GeForce RTX 4060 Ti 8 GB（AD104，`10de:2788`）· 驱动 617.14 · 160 W · Ryzen 9 5950X · Windows 11 26H2  
范围：汇总四种既有状态的实测结果；未新增解锁或硬件负载。

> **结论先行：** 张量解锁（同时 Quadro ON）使 4096³ FP16/BF16/TF32 提高约 **62%～70%**，FP8 提高约 **38%～46%**；在 34 SM 时，FurMark 与 3DMark 显卡分基本不变。核心解锁（34→36 SM）是 DirectX 图形增益的主要来源：3DMark 显卡分约 **+3%**，但 FurMark 下降约 **3.7%～4.8%**，4096³ 张量精度仅再增约 **6%～8%**（FP8 在张量解锁后仅 +1.2%）。四状态没有全面支配者。

## 1. 四种状态与象限定义

| 标记 | 状态 | 核心 | 张量 | Quadro | 试验时段（12-31） |
|---|---|---|---|---|---|
| **A** | 默认态 | 34 SM（stock） | stock | stock | 16:03–16:13 |
| **B** | 仅核心解锁 | 36 SM（`OVR[GPC1]=1`） | stock | stock | 19:46–19:56 |
| **C** | 仅张量 + Quadro | 34 SM（stock） | 解锁 | ON | 16:54–17:06 |
| **D** | 核心 + 张量解锁（+Quadro） | 36 SM（`OVR[GPC1]=1`） | 解锁 | ON | 18:08–18:23 |

纵轴是核心状态（34/36 SM），横轴是**张量 + Quadro 组合**：张量解锁在本次数据中总与 Quadro ON 同时出现。因此 C/D 的水平效应严格来说是该组合的效应，**不能单独分离 Quadro 的贡献**。所有试验保持默认 **160 W**；核心状态由 OVR、TPC 18/30=36 SM 和 CUDA 36 SM 读回确认。

## 2. 四象限图

<img width="1920" height="1400" alt="four-state-quadrant" src="https://github.com/user-attachments/assets/9613dbd6-5240-4018-8c07-11453447e177" />

*图 1｜每个卡片对应一个象限；条形按该指标四状态最大值归一化，百分比相对默认态 A。精确数值见下文表格。*

## 3. 因素效应

下表把四象限拆成边际对照，均为后态相对前态的变化；单位：%。

| 对照 | FurMark | 3DMark 显卡 | 4096³ FP16 | 4096³ BF16 | 4096³ TF32 | 4096³ FP8 |
|---|---:|---:|---:|---:|---:|---:|
| **A→B** 核心 34→36 SM（张量 stock、Quadro stock） | **-3.74** | **+3.01** | **+6.59** | +6.73 | +5.98 | +6.90 |
| **C→D** 核心 34→36 SM（张量解锁、Quadro ON） | **-4.76** | **+3.06** | **+7.39** | +7.90 | +7.33 | +1.20 |
| **A→C** 张量 + Quadro 解锁（核心 34 SM） | +0.05 | -0.02 | **+62.35** | **+64.99** | **+67.45** | **+46.31** |
| **B→D** 张量 + Quadro 解锁（核心 36 SM） | -1.01 | +0.02 | **+63.57** | **+66.80** | **+69.58** | **+38.51** |
| **A→D** 两项同时改变（整体） | -4.71 | +3.03 | +74.35 | +78.02 | +79.72 | +48.06 |

- **核心是 DirectX 增益来源。** 无论张量 stock 还是解锁，34→36 SM 的 3DMark 显卡分都增加约 **3%**，GT1/GT2 同步上升；FurMark 则下降约 **3.7%～4.8%**。两方向均与张量状态无关，是较稳定的核心效应。
- **核心多出的 2 SM 对张量算力约 +6%～8%。** 4096³ FP16/BF16/TF32 的核心效应为 +5.98%～+7.90%，与 SM 数量 +5.88% 同量级；FP8 在张量 stock 时 +6.90%，但在张量解锁后只 +1.20%，显示明显的收益递减/交互，不能简单相加。
- **张量 + Quadro 组合主导计算增益。** 4096³ 三种张量精度提高约 **62%～70%**，FP8 提高约 **38%～46%**。同一组合对 3DMark 显卡分仅 -0.02%/+0.02%，对 FurMark 为 +0.05%/-1.01%；两个核心档位方向并不一致，**没有稳定证据表明它提高图形性能**。
- **整体看 D：** 张量算力最高，3DMark 显卡分与 B 相同，但 FurMark 最低。B 则是“只取 DirectX 增益”的较小改动；A/C 保留最高 FurMark 水平。

## 4. 图形实测

| 指标 | A 默认 | B 仅核心 | C 仅张量+Quadro | D 核心+张量 | D 相对 A |
|---|---:|---:|---:|---:|---:|
| FurMark 均值（分） | 11,964 | 11,517 | 11,970 | 11,400.75 | **-4.71%** |
| 3DMark Time Spy 总分 | 12,960 | 13,300 | 12,948 | 13,181 | +1.71% |
| **3DMark 显卡分** | 13,349 | **13,751** | 13,346 | **13,754** | **+3.03%** |
| 3DMark CPU 分 | 11,124 | 11,217 | 11,080 | 10,665 | -4.13% |
| Graphics Test 1（FPS） | 86.90 | 89.37 | 86.85 | 89.37 | +2.84% |
| Graphics Test 2（FPS） | 76.61 | 79.03 | 76.63 | 79.07 | +3.21% |
| CPU 测试（FPS） | 37.38 | 37.69 | 37.23 | 35.83 | -4.15% |

- FurMark 原始轮次：A `11989/11939`、B `11556/11478`、C `11937/12003`、D `11406/11387/11430/11380`。A/C 各 2 轮，B 2 轮，D 4 轮；A/C 基本并列最高，B/D 明显较低。
- 3DMark 主表每状态取一次；B 另有 20:04 复测显卡 **13745**（总分 13201、CPU 10783），D 另有 19:28 一致性复测显卡 **13765**（总分 13251、CPU 10938）。核心已解锁的显卡分集中在 **13745～13765**，A/C 则为 13346/13349；差异不在张量或 Quadro 状态，而在核心为 36 SM。
- D 的总分 13181 低于 B 的 13300，但 GPU 分 13754 与 13751 实质相同；差别来自 CPU 分 10665 vs 11217（-4.92%）。比较 GPU 图形应使用**显卡分**而非总分。
- FurMark 与 Time Spy 方向相反：OpenGL FurMark 对核心解锁呈稳定下降，DirectX Time Spy 呈约 +3% 上升。不能把二者合并为单一“图形性能提升/下降”。

## 5. 计算实测

4096³ 使用 400 次迭代，8192³ 使用 100 次迭代；数值为中位 TFLOPS。

| 测试 | A 默认 | B 仅核心 | C 仅张量+Quadro | D 核心+张量 | D 相对 A |
|---|---:|---:|---:|---:|---:|
| 4096³ FP16 | 44.91 | 47.87 | 72.91 | **78.30** | **+74.35%** |
| 4096³ BF16 | 45.04 | 48.07 | 74.31 | **80.18** | **+78.02%** |
| 4096³ TF32 | 22.24 | 23.57 | 37.24 | **39.97** | **+79.72%** |
| 4096³ FP32 strict | 12.06 | 11.90 | 12.04 | 11.93 | -1.08% |
| 8192³ FP16 | 44.82 | 42.265 | 68.56 | 66.15 | +47.59% |
| 8192³ BF16 | 45.31 | 42.87 | 70.97 | 67.38 | +48.71% |
| 8192³ TF32 | 22.10 | 21.70 | 33.23 | 35.26 | +59.55% |
| 8192³ FP32 strict | 12.49 | 14.675 | 12.43 | 14.76 | +18.17% |

| 其他测试 | A 默认 | B 仅核心 | C 仅张量+Quadro | D 核心+张量 | D 相对 A |
|---|---:|---:|---:|---:|---:|
| FP8 E4M3，4096³（TFLOPS） | 90.20 | 96.42 | 131.97 | **133.55** | +48.06% |
| INT8，4096³（TOPS） | 44.45 | 47.48 | 44.24 | 47.74 | +7.40% |
| D2D 256 MiB（GB/s） | 242.45 | 243.63 | 240.39 | 243.46 | +0.42% |

- 4096³ 张量算力：C/D 的 FP16/BF16/TF32 比 A/B 高约 62%～70%，FP8 高约 38%～46%。核心解锁在张量解锁基础上再给 FP16/BF16/TF32 约 **+7%**，但 FP8 只 +1.20%。
- 8192³ **不按 SM 数线性缩放**。B（36 SM、张量 stock）的 FP16/BF16/TF32 反而比 A（34 SM）低 5.70%/5.39%/1.81%；张量解锁后 D 相对 C 也是 -3.52%/-5.06%/+6.11%。160 W 功耗墙、显存带宽、拓扑/调度与测试时长都可能参与，不能由 8192³ 单独推断核心或张量效应。
- FP32 strict 在四状态中为 11.90～12.06 TFLOPS（历史复测可到约 13.7），没有张量解锁收益且波动大，**不作为张量锁判据**；8192³ FP32 波动更大。INT8 主要随核心 SM 数增加（D 相对 A +7.40%），张量解锁没有稳定的额外收益；D2D 基本稳定，仅作辅证。
- FP16/BF16/TF32/FP32 的误差检查均通过；FP8 只检查有限值，未做归一化精度校验。张量解锁的 4096³ 结果与 8192³ 方向一致，但幅度不同，不能把 4096³ 的百分比直接外推到其他规模/精度。

## 6. 结论与选择建议

- **最大张量算力：选 D。** 4096³ FP16/BF16/TF32 为 78.30/80.18/39.97 TFLOPS，FP8 133.55 TFLOPS，均为四状态最高；同时保留 3DMark 显卡 +3.03%，代价是 FurMark -4.71%。
- **只要 DirectX/3DMark 提升、尽量少改其他能力：选 B（仅核心）。** 显卡分 13751（+3.01%），张量与 Quadro 保持 stock；FurMark 仍比默认低 3.74%。
- **FurMark/OpenGL 优先：选 A 或 C。** 两者 11964/11970 基本并列；C 在保持 FurMark 与 3DMark 显卡基本不变的同时获得大幅张量算力，但核心仍为 34 SM、且 Quadro 与张量同时 ON。
- **需要高张量算力又要避免核心解锁的 FurMark 代价：选 C。** 需要 DirectX +3% 与最大张量算力时再选 D。**不存在“算力最高、FurMark 最高、3DMark 显卡最高”同时成立的状态。**

## 7. 边界

- 四个状态跨不同启动会话和时段，不是随机顺序；主表 3DMark 每状态一次，FurMark 轮数为 2/2/2/4，另有 B/D 的补充 3DMark 复测。百分比是描述性对照，未做误差棒或显著性检验。
- 关键混杂：C/D 同时存在张量解锁与 Quadro ON。本报告横向效应只能表述为“张量 + Quadro 组合”的效应；不能把 C/D 的 FurMark 差异单独归因于 Quadro。
- FurMark 下降在 B/D 均出现，但机制未在本次汇总中定位；现有遥测未见简单降频解释，也不能把 -3.7%～-4.8% 视为由 SM 数直接推导的必然比例。

## Comment 5 — @ChangTan123 — 2026-12-31T15:40:38Z

我期待后续能够解锁整行的流处理器。如果项目有进展，这些实验会重做一遍。
