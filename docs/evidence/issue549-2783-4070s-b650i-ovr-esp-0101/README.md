# Issue #549 — ASUS RTX 4070 SUPER（AD104 `10de:2783`）+ 精粤 B650I：rc7 + ssdiag 0.9.14，SS/Quadro + ESP 冷启 + OVR 56→58 SM（2027-01-01）

来源：[Issue #549](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/549)（报告者 `XiNian-dada`，2027-01-01T06:06:15Z 提交；labels `documentation`, `report`, `ada`, `desktop`；0 条评论；正文内联关键日志，完整原始日志与 JSON 托管于 [Gist `c7552d0d92d6d5d278b7aa0d4a2c6159`](https://gist.github.com/XiNian-dada/c7552d0d92d6d5d278b7aa0d4a2c6159)，归档时 gist 版本 `be5a85306e4b0e9661ad62b00be761bade1ef12f`、updated `2027-01-01T06:05:53Z`，12 个文件全部下载归档）

## 结论先行

- **卡与平台**：ASUS GeForce RTX 4070 SUPER 12 GB（AD104 A1，`10de:2783`，SUBSYS `89741043`，BDF `01:00.0`，VBIOS `95.04.69.80.55`，`PMC_BOOT_0=0x194000a1`，可用显存 12,282 MiB，未改卡）装在精粤（JGINYUE）B650I Night Devil（BIOS `AM5IB018`，2025-07-03）+ Ryzen 7 7700 + 64 GiB DDR5 + Windows 11 25H2 `26200.9974`；驱动 `32.0.16.1742`（617.42，LEGACY，`EnableGpuFirmware` unset）、Secure Boot OFF、HVCI ON、漏洞驱动 blocklist ON、`SDEV` absent、BitLocker OFF、原生 ReBAR 16,384 MiB（`live_idx=14`）；显示器 2560×1440 直连 4070 SUPER，核显 `1002:164e` 同时启用；RTD3 `EnableRuntimePowerManagement` 未设置（absent）。正文写 DDR5-4800 MT/s，原始 `ssdiag-stock-readonly.txt` inventory 写 5200 MT/s（保留两处原值）。
- **工具与资产**：官方 **v2.3.0-rc7**（无本地源码修改；zip SHA-256 `679641cc7588193a4f94a2cd80376ba98eb647175a001bbf61603a84e44ecc5f`，`BOOTX64.EFI` `c1530ce3368bf8eaeed102b04a52ae08f01097d2f79943904ad3bbeed1af3f47`，`v67-ad102-four-plm.bin` `4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994` / `fnv1a32=0x88990799`）；`ssdiag-x86_64-windows-0.9.14.exe` SHA-256 `28173cceedc35a68b2794d0096aad07b82b058e2dc90e999d8de49c0429a7c0c`。资产由固定版本 `NVIDIA-kernel-module-source-610.43.03.tar.xz`（SHA-256 `7e118923…`）与本地 DriverStore `617.42`（BADGE；`fwimage_ad102.bin` 26,992,640 B / `37390aee…`，`fwsignature_ad102.bin` 4,096 B / `2c134a01…`）生成，全部通过固定 SHA-256 校验。
- **厂态与解锁读回（ssdiag 0.9.14）**：原厂 **28/30 TPC = 56/60 SM = 7,168 CUDA**：GPC0.TPC0 为 fuse/OFF（`OPT=1`）、GPC1.TPC0 为 plain `[REC]`、0 DEF；锁态 `VERDICT [ada]: NOT_UNLOCKED`、`CANARY cleared`、`FEAT_PLM=0xffffff8f`、`SS0=0x11402026`、`SS1=0x3`、`READOUT_1=0x00410080`、`RECONFIG_PLM=0xffffff8f`、`QUADRO=0x01100181`、`READOUT_0=0x233`、ReBAR 16,384 MiB PASS。rc7 默认六写后（Run 4，U 盘直启）：`VERDICT [ada]: UNLOCKED (override values live)`、`CANARY intact`、`FEAT_PLM=0xffffffff`、`RECONFIG_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0`、`QUADRO 0x823808=0x03900888`、`READOUT_0=0x300`、仍 28/30 TPC（OVR 尚未执行）。
- **OVR-race 56→58 SM**：Run 4 同 boot 执行 `ssdiag 0.9.14 --ovr-race --sync-wpr --gpc 1 --select 2783`，首次即 `RESULT=RACE-OK`：`T_gsp` `+444.825 ms`（`0x1fa818: 0x08000000→0x08000800`）、drop `+534.827 ms`（`T_gsp+90.002 ms`，`OVR=0` / `STATUS=1`）、WPR1 lock `+560.825 ms`（`drop→lock margin 26.000 ms`）、restore `+561.827 ms`、`trigger exit Some(0)`、PnP `problem=0`。OVR 后 `GR_UNIT_TPC sum=29`、`STATUS_OPT_TPC_GPC active=29/30 (MATCH)`，`GPC0` 5 TPC / `GPC1` 6 TPC / `GPC2–4` 各 6 TPC → **29/30 TPC = 58/60 SM = 7,424 CUDA**（cuts: 1 fuse/OFF、0 RECONF、0 DEF）。
- **58 SM 执行校验**：`verify_58sm.py` 同 boot：CUDA `driver_SM=58`，`%smid` 观测 58 个 distinct ID `0..57`；已知答案 FP16 MMA + FP32 FMA（64 blocks/SM × 128 threads × 50,000 rounds）`covered_SM=58/58`、`total_mismatches=0`、`elapsed=0.02 s`、`PASS=True`；1024 MiB 显存 pattern 往返 `mismatches=0`、`PASS=True`；Windows 事件日志零 `nvlddmkm` / WHEA。
- **启动形态与排障记录**：Run 1（GRUB2 二次 chainload，`HiberbootEnabled=1`）EFI 全绿但 Windows BugCheck `0x1A` 重启回锁态；Run 2（U 盘直启，`HiberbootEnabled=1`）EFI 全绿但休眠恢复 `0xA0 (0x10e, 0xa)` 重启绕过 U 盘回锁态；Run 3（U 盘直启）挂起更新触发 WinRE 回退重启回锁态。Run 4（U 盘直启、干净重启、`HiberbootEnabled` 仍 1 但避开休眠恢复）解锁成功并完成 OVR/基准。Run 5（内部 ESP 常驻免 U 盘重启）与 Run 6（隔夜断电冷开机，`HiberbootEnabled=0`）均在 `i_know_what_i_am_doing=2` / `output=quiet` 下自动执行成功：Run 6 的 `loader-esp-coldboot.log`（707 行）显示 `[2567ms]` armed countdown 自动继续、`[4179ms]` POST-GOP 读回 `FEAT_PLM=0xffffffff`/`SS0=0x88888888`/`SS1=0x8`/`READOUT_1=0`/canary intact、`[4181ms]` Ada gates `XVE_PLM=0xffffffff`/`RECONFIG_PLM=0xffffffff`、`[4487ms]` `CHAIN-BOUNDARY: StartImage enter`（冷启约 4.49 s）；Run 5/6 均未执行 OVR-race，ssdiag 读回 56 SM 解锁态。
- **三态 PTX 基准（自定义 CUDA Driver API PTX 8.4 `sm_89` 微基准 `ptx_tensor_bench.py`，驱动 617.42，功耗均远低于 220 W TDP）**：`stock_locked_56sm` 采自 Run 4 前一次锁态启动；`unlocked_56sm` 与 `unlocked_58sm` 同采自 Run 4 同 boot 的 OVR 前后；频率匹配在 2760–2790 MHz。

  | 精度 / 内核 | 锁态 56 SM (TFLOPS) | 解锁 56 SM (TFLOPS) | 解锁+OVR 58 SM (TFLOPS) | 56U / 锁态 | 58U / 锁态 |
  | --- | ---: | ---: | ---: | ---: | ---: |
  | `fp32_simt`（对照） | 34.24 | 34.12 | 35.27 | 0.996× | 1.030× |
  | `fp16_fp16acc`（对照） | 153.40 | 153.88 | 158.51 | 1.003× | 1.033× |
  | `fp16_fp32acc` | 79.19 | 156.86 | 161.59 | 1.981× | 2.041× |
  | `bf16_fp32acc` | 79.17 | 156.79 | 161.56 | 1.980× | 2.041× |
  | `tf32_fp32acc` | 39.59 | 78.42 | 80.79 | 1.981× | 2.041× |
  | `fp8_fp32acc` | 158.26 | 308.00 | 317.31 | 1.946× | 2.005× |

  每 SM 每周期吞吐在 56→58 SM 前后持平（FP32 `219.6→220.3`、FP16-FP16 `984.9→984.8`、FP16-FP32 `1004.0→1004.0`、FP8-FP32 `1971.3→1971.5`）；扣除频率 `2790→2775 MHz` 波动后与 `58/56=1.0357×` 吻合，支持恢复的 `GPC1.TPC0`（+2 SM）全速参与计算。

## 判读与限制

1. **官方 rc7 + ssdiag 0.9.14 新样本**：报告者自述是首个官方 `v2.3.0-rc7` + `ssdiag 0.9.14` 桌面端 `2783` 实测（此前 #406/#414/#419/#426 为 rc6 + 0.9.13）；新 SUBSYS/VBIOS/驱动组合（`89741043` / `95.04.69.80.55` / `617.42`，区别于 #414 的 `899E1043` / `95.04.69.80.4d` / `581.80`）与精粤 B650I Night Devil 主板样本。loader 日志自述 `v2.3.0-rc7 (built Wed 2026-12-30 17:47:17 +08:00)`，payload `fnv1a32=0x88990799` 匹配钉版。
2. **三态性能的边界**：自定义 PTX 微基准而非上游 `bench_v2.py` / `blackwell_clamp_eval.py`；无同卡锁定态与解锁态的统计方差/重复组（每态单次 JSON，锁定态跨 boot），但频率匹配、FP32 SIMT / FP16-FP16acc 对照与每周期吞吐归一化互相印证。无长时高负载计算/3D/热稳定性烤机（58 SM 仅 0.02 s 精确算术 + 1024 MiB 显存校验）；无 Quadro 实际图形/OpenGL（SPECviewperf 等）验证（仅寄存器读回）；无 3D/游戏 A/B；无 S3/S4 睡眠/休眠存活验证（Run 2 的 `0xA0` 是快速启动恢复问题，之后关闭 `HiberbootEnabled=0`）。
3. **启动前置条件**：本机实测要求固件直接启动 `BOOTX64.EFI`（经 GRUB2 二次 chainload 的 Run 1 触发 `0x1A`）并关闭 Windows 快速启动（Run 2 的 `0xA0`）；Run 1–3 的失败发生在进入 Windows 阶段，不是 EFI 事务写路径失败（EFI 日志均全绿）。RTD3 保持 absent，独显直连显示器时 canary 保持 intact。
4. **内部 ESP 常驻形态**：Run 5/6 把 7 个 `.bin` 放内部 NVMe ESP 根目录、`BOOTX64.EFI` 放 `\EFI\NVUNLOCK\`，`bcdedit /copy {bootmgr}` 创建独立启动项放首位并保留原 `{bootmgr}`；未替换 `\EFI\Microsoft\Boot\bootmgfw.efi`。这是报告者自选常驻形态，按记录收录，不改变项目"无常驻引导项/不改 BootOrder"的推荐立场；ESP 账面 `133.6 / 196 MiB` 剩余。
5. **Gist 快照与缺失脚本**：Gist 12 个文件（4 份 ssdiag、2 份 loader 日志、`ovr-race.log`、3 份 bench JSON、2 份 compat JSON）已全部逐字节归档；正文提到的 `ptx_tensor_bench.py`、`verify_58sm.py`、`collect_compat.py` 未包含在 Gist 或 issue 附件中，本归档只保存其输出 JSON 与正文/日志摘录。gist 内容后续可能变化，本归档固定为 2027-01-01 归档时版本 `be5a85306e4b0e9661ad62b00be761bade1ef12f`。
6. **原件字段小差异**：正文列 RAM 4800 MT/s，原始 `ssdiag-stock-readonly.txt` inventory 列 5200 MT/s；`loader-usb-run4.log` 记 `QUADRO ... was 0x01100080`，`loader-esp-coldboot.log` 记 `was 0x01100181`（不同 boot 的厂态值/读取窗口差异）；两处原值均保留，不影响解锁结论。`ssdiag-stock-readonly.txt` 为 671 行，`ssdiag-unlocked-56sm.txt`/`ssdiag-post-ovr-58sm.txt` 为 675 行，`ssdiag-esp-coldboot.txt` 为 671 行；逐文件哈希见下表。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `XiNian-dada` |
| Issue | [#549](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/549)（2027-01-01T06:06:15Z；labels `documentation`, `report`, `ada`, `desktop`；0 评论；Gist 12 文件） |
| GPU | ASUS RTX 4070 SUPER 12 GB，AD104 A1 `10de:2783`（SUBSYS `89741043`，BDF `01:00.0`，VBIOS `95.04.69.80.55`，`PMC_BOOT_0=0x194000a1`，未改卡） |
| 平台 | AMD Ryzen 7 7700 / JGINYUE B650I Night Devil（BIOS `AM5IB018`, 2025-07-03）/ 64 GiB DDR5（正文 4800 MT/s；原始 inventory 5200 MT/s）；Windows 11 25H2 `26200.9974`；NVIDIA 617.42（`32.0.16.1742`，LEGACY）；Secure Boot OFF / HVCI ON / blocklist ON / SDEV absent / BitLocker OFF；ReBAR 16,384 MiB；显示器 2560×1440 直连，核显 `1002:164e` 启用 |
| 工具 | 官方 `v2.3.0-rc7`（无源码修改；zip `679641cc…`、EFI `c1530ce3…`、payload `4964b490…` / fnv `0x88990799`）+ `ssdiag 0.9.14`（`28173cce…`）；资产源 `610.43.03` 源码包 + 本地 `617.42` BADGE GSP |
| 结果 | 锁态 56 SM → rc7 六写解锁 SS/Quadro（56 SM）→ 同 boot OVR `GPC1.TPC0` 回收 `RACE-OK`（margin 26.000 ms）→ 58 SM / 7,424 CUDA；`%smid` 58/58、known-answer FP16 MMA/FP32 FMA 0 mismatch、1024 MiB VRAM 0 mismatch；PTX 三态：受限 Tensor 精度 1.95–1.98×（SS）→ 2.01–2.04×（+OVR），对照 +3.0–3.4%；Run 5/6 内部 ESP 重启/断电冷启 56 SM 解锁存活 |

## 归档文件

| 文件 | 内容 | 字节 | 行数 | SHA-256 |
| --- | --- | ---: | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | — | 见 `SHA256SUMS.txt` |
| [`issue-549-body.md`](issue-549-body.md) | Issue #549 正文原始快照（UTF-8，无结尾换行） | 28,339 | 322 | `55e30a27e17eb2d69b31c4c2417d95b6770ff890159c9535fa3a4b349b72f1cb` |
| [`loader-usb-run4.log`](loader-usb-run4.log) | Run 4 U 盘直启 EFI 事务完整日志（v2.3.0-rc7，714 行） | 75,124 | 714 | `1360c1113220ce24b182633418cf919bff0f4f3506fe73a3481910f06194054b` |
| [`loader-esp-coldboot.log`](loader-esp-coldboot.log) | Run 6 内部 ESP 断电冷启 EFI 事务完整日志（707 行） | 74,364 | 707 | `05da9c33d03d22477e6b31d5a4f2c060fb90cefa6320831e8132a78eb9e8d519` |
| [`ssdiag-stock-readonly.txt`](ssdiag-stock-readonly.txt) | Run 0 锁态冷基线 ssdiag 0.9.14 输出（671 行） | 50,080 | 671 | `f434e4b6d6651ef4b65513d3823b9e15e5569997e6ce94c27b3dea6b1afb4ed3` |
| [`ssdiag-unlocked-56sm.txt`](ssdiag-unlocked-56sm.txt) | Run 4 OVR 前 56 SM 解锁态 ssdiag 输出（675 行） | 50,451 | 675 | `20a7cfdf7fa2d44342e2821e048e97b066664df441568193b27ab5ed00450d9f` |
| [`ssdiag-post-ovr-58sm.txt`](ssdiag-post-ovr-58sm.txt) | Run 4 OVR 后 58 SM 解锁态 ssdiag 输出（675 行） | 50,451 | 675 | `f9d08e70a9eb889a82e757de0a3f151ce0d029927458cb6948b17155a6c59c8f` |
| [`ssdiag-esp-coldboot.txt`](ssdiag-esp-coldboot.txt) | Run 6 ESP 冷启 56 SM 解锁态 ssdiag 输出（671 行） | 50,080 | 671 | `15218742e186572e0345be4d13fa12388480cb1a4cecd1fb1f368a85cd3ac282` |
| [`ovr-race.log`](ovr-race.log) | Run 4 `ssdiag --ovr-race --sync-wpr --gpc 1 --select 2783` 完整输出（UTF-8，40 行） | 3,097 | 40 | `e99bad4a508ca48fd112fd5e703769d0489f11ff0db9178640d9991d62a060f2` |
| [`bench-stock.json`](bench-stock.json) | `ptx_tensor_bench.py` 锁态 56 SM 结果 | 1,295 | 57 | `e0b3fb0988be5026129a77d1d353497f895eff80352bc17c9423b62bd1ede7e5` |
| [`bench-unlocked-56sm.json`](bench-unlocked-56sm.json) | 解锁 56 SM（同 Run 4）基准结果 | 1,305 | 57 | `acb8660b92d06e75650b74a224a018eb9d18f098eda392c2412b37c11f467509` |
| [`bench-unlocked-58sm.json`](bench-unlocked-58sm.json) | 解锁+OVR 58 SM（同 Run 4）基准结果 | 1,307 | 57 | `321b9cb2cd74ebdf5918d1d04d001f1f462b6a3f4519599b1e0523342be3f92a` |
| [`compat-profile-run4-58sm.json`](compat-profile-run4-58sm.json) | `collect_compat.py` 分诊 JSON（Run 4, 58 SM） | 15,046 | 478 | `32de35efb5e1ac3b2863387db3c435f308b8a96dbc22c3fb6b43c7f4d2d9fb58` |
| [`compat-profile-run6-esp.json`](compat-profile-run6-esp.json) | `collect_compat.py` 分诊 JSON（Run 6, ESP 冷启） | 14,668 | 474 | `a00ca9f7efa0795427301881557341de42ccf371e83e34c5cdc6784d81040046` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/549>；完整 Gist：<https://gist.github.com/XiNian-dada/c7552d0d92d6d5d278b7aa0d4a2c6159>（归档时 revision `be5a85306e4b0e9661ad62b00be761bade1ef12f`）。Gist 12 个文件已按原始 raw 字节下载并保留文件名；正文声明的脚本未随 Gist/附件提供。

## 关联

- 同 SKU 早期桌面点：#406、#414、#419、#426（均为 rc6 + ssdiag 0.9.13，厂态 28/30 TPC = 56/60 SM，OVR 回收 `GPC1.TPC0` 到 58/60 SM）；本记录补官方 rc7 + ssdiag 0.9.14、新 SUBSYS/VBIOS/驱动、精粤 B650I 主板、ESP 冷启与三态 PTX 基准。
- 同卡/同报告者前作：[D#358 评论 20888568](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/358#discussioncomment-20888568)（ASUS `2783` `899E1043` / ASRock B450 / 581.80 / rc6；证据 [d358-2783-relaynoir-ovr-1229](../d358-2783-relaynoir-ovr-1229/README.md)）。
- Ada OVR 机制：#374（RECONF 路径走 `ovr-race`，非 `tx.ini` 的 `tpc_unlock`）；本记录中 `GPC0.TPC0` 仍为 1 fuse/OFF，不可由 OVR 回收。
