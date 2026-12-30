# Issue #401 — Gigabyte RTX 4060 Ti 16GB（AD106 `10de:2805`）Win11 26H2 + Secure Boot ON：本地改版 rc6 + ssdiag 0.9.13 OVR 34→36 SM、Quadro 读回、匹配 A/B FP16 +41.7% / BF16 +43.1%（2026-12-29）

来源：[Issue #401](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/401)（报告者 `cccat6`，2026-12-29T14:18:50Z 提交；归档日期 2026-12-30）

## 结论先行

- **Gigabyte RTX 4060 Ti 16GB（AD106 `10de:2805`，SUBSYS `1458:4123`，VBIOS `95.06.30.00.51`）** 在 **Gigabyte B650M AORUS PRO AX（BIOS FC3，2026-05-21）+ Ryzen 9 9950X + 95.8 GB RAM + Windows 11 26H2 `26300.10253` + NVIDIA `621.47`**、**Secure Boot ON（自签 EFI 证书入 db）+ 无 CSM + 4K/144Hz 显示接在 NVIDIA 卡上** 上：
  - 使用**本地修改的 v2.3.0-rc6**（源包根 `physicsdolphin-nv-uefi-unlocker-1cb508d`，archive SHA-256 `c0e9dc9206511fdd09398e59e8a3bad884d09fb4b6622a62ff0a77c462cdfc91`；loader 改动限制 board/BDF、只把 `2805` 路由到 Ada 资产、把配置/资产/日志范围限定到 ESP 安装目录、调整 release-size 选项；共享事务逻辑保留；160 行本地 diff 见附件） + **本地 ssdiag 0.9.13**（增加基于 nvidia-smi 的精确 board/BDF 校验，保留默认 pmxdrv，不启用 ThrottleStop feature）。**这不是未修改的官方发布二进制验证。**
  - 载荷为 rc6 默认 FEAT/XVE/RECONFIG 64,000 B（SHA-256 `4964b4902b139bcf289a951a611a19227a05d8fe7140b7f9125495288fc9a994`）；固件从本机 621.47 DriverStore 经 documented local/badge route 本地生成（booter 用钉版 610.43.03 输入）；未附任何 NVIDIA 固件/签名材料。
  - 入口：内部 500 MiB FAT32 ESP + 独立原生 UEFI 启动项（保留原 Windows Boot Manager），loader 链回原 `\EFI\Microsoft\Boot\bootmgfw.efi`；最终 `tx.ini`：`i_know_what_i_am_doing = 2`、`chain_target = \EFI\Microsoft\Boot\bootmgfw.efi`、`quadro = true`、`console = off`；初始 SS+OVR A/B 用 `quadro=false`、可见日志、5 秒确认倒计时；无 VBIOS 刷写、无 ReBAR 重分配（既有 16 GiB BAR1）、165 W 默认/176 W 最大允许，未改功耗/频率。
  - EFI（Quadro boot 完整脱敏日志分两部分归档）：`POST-BOOT: Ada gates FEAT_PLM=0xffffffff XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`QUADRO 0x823808=0x03900888 (was 0x00100080) READOUT_0 0x823814=0x00000233->0x00000300`；FLR；`POST-FLR: QUADRO ovr=0x03900888 readout0=0x00000300`；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact(0x0164c0de/0x0165cafe)`；`POST-GOP: Ada gates XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff`；`HANDOFF-OUT: ss0=0x88888888 ss1=0x8 readout1=0x0 feat_plm=0xffffffff ... canary=intact dstate=D0`；`CHAIN-BOUNDARY: StartImage enter`。
  - **系统内 OVR**：开前 17/18 TPC = 34/36 SM，唯一 plain RECONF `GPC0.TPC0`，0 fuse/OFF、0 DEF；SS 已活；命令 `ssdiag --select 2805 --ovr-race --sync-wpr --gpc 0 --ovr-mask 0x1`（每 kernel boot 仅一次 attempt；工具在已验证的 OVR 阶段前后 disable/enable 目标 GPU）：默认 Windows WRITE anchor 时序 `T_gsp+90 ms` drop、`WPR1-lock+1 ms` restore；race 日志：`WPR sync(0x1fa818) 0x08000000→0x08000800` @ +758.261 ms、`T_gsp DETECTED`；Phase 2 drop `T_gsp+90.002 ms`（`OVR=0/STATUS=1`）；`WPR1 LOCK` @ +878.261 ms（**drop→lock margin 30.000 ms**；`WPR1_LO 0x1ffffe00→0x03fb4400`）；Phase 3 restore `WPR1-lock+1.002 ms`（`OVR=1/STATUS=0`）；final `OVR=0x1 STATUS=0 PMC_BOOT_0=0x196000a1 OK`；PnP `problem=0`；**`RESULT=RACE-OK`**。开后只读：**18/18 TPC = 36/36 SM**、`RECONF=[1,0,0] OVR=[1,0,0]`、`GR_UNIT_TPC sum=18`、`STATUS_OPT_TPC_GPC active=18/18 (MATCH)`、`[PASS] SS ...`、`VERDICT [ada]: UNLOCKED`、`CANARY: intact + SS live`。
  - **独立执行验证**：CUDA properties 报 **36 SM、16379 MiB VRAM、32 MiB L2**；native CUDA arithmetic kernel 在所有 **36 个物理 SM ID** 上执行，0 算术错误；驱动重启后 `QUADRO 0x03900888` 与 `READOUT_0=0x300` 仍在，解码 `smooth=QUADRO poly=QUADRO twosided=QUADRO tfq=ON ttu=ON`；4K/144Hz 显示可用；主动 disable/enable GPU 会导致短时显示中断。
  - **匹配本地 A/B**（PyTorch 2.16.0+cu132、驱动 621.47、同脚本/seed、8192 矩阵、CUDA-event、4 warmup + 7 timed groups、每值为两次 per-run median 的均值；baseline 为 stock 34 SM，after 为后续 boot 的 SS+OVR 36 SM；FP16/BF16 显式 FP32 输出且禁 reduced-precision reduction，FP32 禁 TF32）：

| Path | Stock 34 SM | SS+OVR 36 SM | Change |
| --- | ---: | ---: | ---: |
| FP16→FP32 | 43.722 TFLOPS | 61.968 TFLOPS | **+41.73%** |
| BF16→FP32 | 44.090 TFLOPS | 63.103 TFLOPS | **+43.12%** |
| FP32 | 12.425 TFLOPS | 15.752 TFLOPS | +26.78% |
| 显存复制 | 239.603 GB/s | 236.978 GB/s | −1.10% |

    - 报告者明确警告：无锁频/无功耗墙改动/有桌面与后台负载；只是点采样遥测，不是连续功耗/时钟包络；**FP32 的增长不能归因于多出的 2 SM**；SS 与 TPC 贡献未分离；这是 before/after 复现而非受控单变量基准。
    - 数值检查：初始成功 boot 有 60.06 s 数值检查；后续 Quadro-off boot 再次做 60.11 s、0 SM 算术错误、**1740 次完整 512×512 矩阵对 CPU double 比较**、峰值 70.31 °C；均为短检查。
  - **Quadro 开启后的独立 precision sweep**（后一次 boot，无 stock 基线；8192 矩阵，FP64 用 4096；7 组中位数；每个成功路径做 8×8 输出子集对 CPU double；FP8 输入在计时前量化、scale=1、FP32 输出、`use_fast_accum=False`）：

| Path | Throughput |
| --- | ---: |
| FP16 → FP32 | 61.757 TFLOPS |
| BF16 → FP32 | 62.731 TFLOPS |
| TF32 → FP32 | 38.911 TFLOPS |
| FP16 → FP16 | 74.430 TFLOPS |
| FP8 E4M3 × E4M3 → FP32 | 133.001 TFLOPS |
| FP8 E4M3 × E5M2 → FP32 | 137.599 TFLOPS |
| INT8 → INT32 | 170.358 TOPS |
| FP32 IEEE control | 15.321 TFLOPS |
| FP64 control | 0.336 TFLOPS |

    - E5M2×E5M2 被当前 PyTorch `_scaled_mm` 拒绝，未报数字；INT8 用 cuBLAS TN layout，观察到 `tensorop_i16832gemm_s8`；显式 cuBLAS computeType：64=FP16 acc、77=TF32、69=FP32 IEEE、71=FP64。仅微基准吞吐，无 Quadro on/off 或真实 OpenGL/CAD A/B。
- **新增数据点**：首个 **Gigabyte 1458:4123 / VBIOS .51 / AMD B650 / Windows / Secure Boot ON / 显示直连** AD106 `2805` OVR 复现（与 Linux/headless #391 互补），并给出匹配 A/B、精度 sweep、Quadro 读回与本地改版 diff。
- **边界**：本地修改版 ≠ 未修改发布验证；S3/S4/快速启动未测；无多小时测试、无游戏/应用/OpenGL/CAD A/B；Quadro 为仅读回证据；本地 wrapper 曾因 UTF-8 混合编码问题在成功 race 后退出（已本地修复；原始输出与独立读回确认成功，未重试 race）；早期本地设置错误（非法 `quadro=off`、非持久 BCD 复制项）在成功前已纠正，不构成上游 GPU 兼容问题。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `cccat6` |
| Issue | [#401](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/401)（open） |
| GPU | Gigabyte RTX 4060 Ti 16GB，AD106 `10de:2805`，SUBSYS `1458:4123`，VBIOS `95.06.30.00.51`，16 GB，165 W 默认/176 W max，PCIe Gen4 ×8 |
| 平台 | Gigabyte B650M AORUS PRO AX（BIOS FC3，2026-05-21）+ Ryzen 9 9950X + 95,858 MiB RAM（SMBIOS 槽位上报异常，OS 总量可信） |
| OS / 驱动 | Windows 11 26H2 `26300.10253` + NVIDIA `621.47`；4K/144Hz 输出在 NVIDIA，AMD iGPU 也枚举；无 eGPU；既有 16 GiB BAR1；`EnableRuntimePowerManagement` 未改（默认运行期 D3） |
| 启动/Secure Boot | 内部 500 MiB FAT32 ESP，独立原生 UEFI 启动项，保留原 Windows Boot Manager；Secure Boot **ON**（按机自签 EFI 证书加入 db）；loader 报无 CSM |
| 工具/载荷 | 本地修改版 v2.3.0-rc6（源包根 `physicsdolphin-nv-uefi-unlocker-1cb508d`，archive SHA-256 `c0e9dc9206511fdd09398e59e8a3bad884d09fb4b6622a62ff0a77c462cdfc91`）；本地 ssdiag 0.9.13（精确 board/BDF 校验）；rc6 默认 payload `4964b490…`（64,000 B）；固件由本机 621.47 DriverStore 本地生成（badge/local route；booter 来自钉版 610.43.03） |
| 自动化 | 初始 PowerShell wrapper；后续本地原生自动服务保留相同资格检查/ssdiag 事务，完成后退出；无唤醒/恢复触发器；每 kernel boot 仅一次 OVR attempt |

## 关键证据

- **EFI 日志**（[`loader-redacted-part1.log`](loader-redacted-part1.log)、[`loader-redacted-part2.log`](loader-redacted-part2.log)）：完整脱敏 Quadro boot loader.log（报告者按 part 1/2 贴出，总约 700 行）。关键行见上；`POST-BOOT ... SEC2 MAILBOX0=0x67b00001 WPR2_HI=0x3ffae00`、`FACTORY FEAT_READOUT_1=0x00410080`、`WPRCFG=0x4cb8f FBPA=0xffffff0f WPR=0x4cb8f`、`CANARY-SET a=0x0164c0de b=0x0165cafe`、`FINAL: transaction complete`、`CHAIN-BOUNDARY: StartImage ok`/`enter`。
- **OVR race 与 pre-race 摘录**（[`ovr-race-and-pre-race-excerpts.txt`](ovr-race-and-pre-race-excerpts.txt)）：含 `RECONFIG_PLM=0xffffffff`、GPC0 `RECONF=1/STATUS=1`、`plan: GPC0 mask=0x1`、PnP disable `problem=22`、三阶段读回、`drop→lock margin 30.000 ms`、`RESULT=RACE-OK`、pre-race `[PASS] SS ...`、`active=17/18 TPC = 34/36 SM`。
- **OVR 后完整 ssdiag**（[`ssdiag-post-ovr-redacted.txt`](ssdiag-post-ovr-redacted.txt)）：`VERDICT [ada]: UNLOCKED`、`CANARY: intact + SS live`、`QUADRO 0x03900888 ... READOUT_0=0x00000300`、`[PASS] SS ...`、`GR_UNIT_TPC sum=18`、`STATUS_OPT_TPC_GPC active=18/18 (MATCH)`、`TPC die: AD106 (PMC_BOOT_0=0x196000a1)`、`total: 18/18 TPC active = 36/36 SM`、`cuts: 0 fuse/OFF, 0 RECONF, 0 DEF`、`[PASS] ReBAR ... 16384 MiB`、`[PASS] TPC scan: active=18/18 TPC = 36/36 SM`。
- **本地源码 diff**（[`local-source-diff.diff`](local-source-diff.diff)，160 行）：`Cargo.toml` release profile（`lto`/`codegen-units=1`/`opt-level="s"`/`strip`）、`loader/src/main.rs` 的 `asset_family` 仅路由 `2805`、配置/资产/日志限定安装目录等；共享事务代码保留。**这是本地修改，不是官方 rc6 行为。**
- **匹配 A/B 脚本与原始 JSON**（[`benchmark-matched-series.py`](benchmark-matched-series.py)、[`matched-series-baseline.json`](matched-series-baseline.json)）：JSON 含 4 个依次拼接的 JSON 对象（baseline stock 34 SM；check stock 34 SM；check SS+OVR 36 SM ×2）；脚本硬编码校验 GPU 名/PCI ID/SUBSYS（`0x280510de` / `0x41231458`）。
- **精度 sweep 脚本**（[`benchmark-precision-sweep.py`](benchmark-precision-sweep.py)）：硬编码校验 `RTX 4060 Ti` + 36 SM；计时 7 组中位数；每路径 8×8 对 CPU double 检查。
- **脱敏说明**：报告者已删去用户/机器名、磁盘/分区 GUID 与布局、GPU PDI 与 PnP 实例后缀，保留功能寄存器；未包含密钥、证书、VBIOS、固件或私有路径。**注意**：`loader-redacted-part2.log` 的链载路径仍保留一个 ESP 分区 GUID（`hd(part1,sig69039812-8e87-489c-abc3-9497a44c75b3)`），是否进一步脱敏由用户决定；本档按公开原文保留。

## 判读与限制

1. **本地改版**：报告者明确声明这不是未修改发布二进制；loader 有本地面板/BDF 限制与 ESP 目录作用域改动、release-size 选项改动；ssdiag 有本地精确 board/BDF 校验。结论对“rc6 共享事务逻辑 + 本地包装”有效，不能直接当作官方 rc6 二进制验证。
2. **A/B 设计**：FP16/BF16 的 +41.7%/+43.1% 是 stock 34 SM vs SS+OVR 36 SM 的 before/after（非单变量分离）；FP32 的 +26.78% 被报告者明确提醒不能归因于 2 SM；显存复制 −1.10% 为噪声/带宽对照；未控温/控频/控背景负载。
3. **精度 sweep 无 stock 基线**：只给解锁后吞吐，不能计算倍率；FP8/INT8 数字是 cuBLAS 微基准，INT8 使用 TN layout；`use_fast_accum=False`、FP8 输入预量化、scale=1。
4. **Quadro**：只做读回（`0x03900888`/`READOUT_0=0x300`，驱动重启后仍在），无 OpenGL/CAD 或真实工作负载 A/B；不能把读回当性能证明。
5. **未测**：S3/S4/快速启动持久性、多小时压力、游戏/真实应用 benchmark、OpenGL/CAD A/B、多次冷启统计（虽报告称多次完整重启）；RTD3 默认运行期 D3 允许（未设 `EnableRuntimePowerManagement` 键），但本次 canary intact / SS live。
6. **本地错误不归上游**：原生 wrapper 的 UTF-8 混合编码问题（成功 race 后退出，已本地修）、早期非法 `quadro=off` 与非持久 BCD 复制项均属本地设置/工具错误，报告者已自行纠正。

## 文件与哈希

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`loader-redacted-part1.log`](loader-redacted-part1.log) | Quadro boot 脱敏 loader.log 第 1/2 部分（447 行） | 45421 | `87f5b3173f3ec53e316ce30309e561470cc9f30e9895cc04d1f06b89b2643764` |
| [`loader-redacted-part2.log`](loader-redacted-part2.log) | Quadro boot 脱敏 loader.log 第 2/2 部分（259 行） | 29636 | `0bc1a524d931c3955f1d11992994db9de0706c707b47e273240a79540f1e8e4a` |
| [`ssdiag-post-ovr-redacted.txt`](ssdiag-post-ovr-redacted.txt) | OVR 后同 boot 脱敏 ssdiag（668 行） | 47867 | `0f238359513ac556e4db712e2a3951603bfd360de53a1bc20e1849f572df404a` |
| [`ovr-race-and-pre-race-excerpts.txt`](ovr-race-and-pre-race-excerpts.txt) | OVR race 全文与前态摘录（54 行） | 3918 | `d353953ab6fb33b2ccc9b079afa358d3dac9c6eda105233143cbc1c0e27a3d04` |
| [`local-source-diff.diff`](local-source-diff.diff) | 相对 rc6 的本地源码 diff（160 行） | 6406 | `d6f4c4a7bfe1d4693bb9ce00101bdfa614475bbd3d1847297b940457ffc1f21b` |
| [`benchmark-matched-series.py`](benchmark-matched-series.py) | 匹配 A/B 基准脚本（82 行） | 4342 | `faab3a0d265707e8ff3460eb3e08478c45a11d7d4a62f9a976cea2c2cef1d04f` |
| [`matched-series-baseline.json`](matched-series-baseline.json) | 匹配 A/B 原始 JSON（4 个拼接对象，584 行） | 14436 | `9e79706841798cad1de221d46937a312356d92a983f157fa174954d8bb306b79` |
| [`benchmark-precision-sweep.py`](benchmark-precision-sweep.py) | 多精度 GEMM 脚本（140 行） | 8723 | `5abb6b71c16274cdd13ac84e673029d73a4c260271a4503faed0ade70578a483` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上八文件 SHA-256 清单 | — | — |

`SHA256SUMS.txt` 覆盖以上八个附件；本 README 不列入。原始评论线程见 issue #401 评论 1–5（同一报告者，2026-12-29T14:19:20–24Z）。

## 关联

- AD106 `2805` Linux/headless OVR：[issue391-ad106-2805-linux-ovr](../issue391-ad106-2805-linux-ovr/README.md)
- `2805` 既有证据：[ad106-2805-nuc13/report.md](../ad106-2805-nuc13/report.md)
- Secure Boot ON + 自签路线：FAQ `#secureboot`（D#337 等）
- Quadro 机制：#373/PR #372（`NV_FUSE_FEATURE_OVERRIDE_QUADRO` 0x823808）
- 收益边界：`docs/faq.md` `#gain` / `#quant`
