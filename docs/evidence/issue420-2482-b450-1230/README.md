# Issue #420 — RTX 3070 Ti（GA104 `2482`）Gigabyte B450 AORUS ELITE / Ryzen 5 3600：v2.2.1 TX 重复冷启成功 + 同卡 cuBLAS 四精度 A/B（2026-12-30 补录）

来源：[Issue #420](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/420)（报告者 `Mewt0`，2026-12-29T20:01:21Z 提交；归档日期 2026-12-31，补录评论 `8220678638`、`8220858315`）

## 结论先行

- **补充录入的两条新回复**：
  - `8220678638`（2026-12-30T12:21:10Z）：B450 上重复 v2.2.1 TX 冷启**再次成功**，Windows 正常启动、native 1920×1080 显示；补齐**同卡（同一张 2482）normal / TX 四精度 dense cuBLAS A/B**、原始 `cli-stressor-cuda-rs` 方法学更正、Ollama/应用对照与第二轮 TX 的 `loader.log` 节选。S4 仍未测试。
  - `8220858315`（2026-12-30T12:28:26Z）：找回缺失的 `make-usbroot.ps1` 构建命令，并给出 v2.2.1 zip / `gsp_ga10x.bin` / NVIDIA 610.43.03 源码包 / `BOOTX64.EFI` 的 SHA-256、`nvuu-stick.json`、USB 根目录 8 个文件、rEFInd 多启动布局与第二次 TX boot 的确认文件说明。
- **同卡 A/B（4096³ dense cuBLAS，driver 621.47，290 W limit，动态频率，FP32 累加/输出，每精度 20 次 warm-up 后 3×300 次迭代，CUDA events，2MNK FLOPs；两 boot 的 8×8 输出块均与 CPU reference 一致）**：

  | 精度 | Normal / TX 中位 TFLOPS | 变化 | 中位 SM MHz normal / TX | 总循环秒 normal / TX |
  |---|---:|---:|---:|---:|
  | FP16 | 42.075 / 75.772 | **+80.09%** | 1950 / 1950 | 2.995 / 1.593 |
  | BF16 | 40.540 / 80.384 | **+98.28%** | 1950 / 1920 | 3.025 / 1.544 |
  | TF32 | 21.460 / 41.670 | **+94.18%** | 1950 / 1920 | 5.820 / 3.006 |
  | FP32 pedantic | 13.612 / 13.695 | **+0.61%**（对照平） | 1830 / 1845 | 9.088 / 9.053 |

- **重复冷启**：v2.2.1 TX 在这张 B450 上第二轮 cold boot 依然全链通过、Windows 启动成功并保留 native 1920×1080 显示（`POST-FLR: verified`、`NATIVE-GOP: complete (display path verified)`、`FINAL: transaction complete`、`CHAIN-BOUNDARY: LoadImage ok`）；S4 未测试。随后普通重启**没有新增 TX 日志条目**，报告者按 presumed stock 处理。
- **关键缺口仍在**：同一 boot 内运行 `ssdiag` 在 `OpenSCManager` 处失败（`Win32 error 5`），因此**仍无解锁后寄存器读回/VERDICT**；normal 与 TX 两个状态均未做寄存器确认。无完整 `loader.log` 上传（仅节选）、无原始 benchmark 输出文件、无 S4/S3 与长稳。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Mewt0` |
| Issue | [#420](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/420)（2026-12-29，open；标签 `documentation/report/ampere/desktop`） |
| GPU | GeForce RTX 3070 Ti 8 GiB，GA104 `10de:2482`，SUBSYS `1569:2482`，VBIOS `94.04.65.00.b8`，改卡历史未知 |
| CPU / 主板 / BIOS / RAM | AMD Ryzen 5 3600 / Gigabyte B450 AORUS ELITE（BIOS `F68a`）/ 32 GiB |
| OS / 驱动 | Windows 11 24H2 build `26100.10251`；NVIDIA 621.47（DriverStore `32.0.16.2147`，2026-11-28） |
| 固件设置 | UEFI/GPT，Secure Boot OFF；只读 boot 时检测到 CSM，关 CSM 后执行纯 UEFI TX |
| 工具 | nv-uefi-unlocker **v2.2.1**（只读 + TX 构建）；USB 由 `make-usbroot.ps1` 制备，family `ga102`；第二次 TX boot 通过 `\i_know_what_i_am_doing.txt` = `2` 走 2 s 自动确认 |

## 第二轮 TX 的 loader.log 节选（报告者脱敏）

~~~text
[    664ms] INFO : loader::preflight: PREFLIGHT: CSM not detected (pure UEFI boot)
[  11382ms] INFO : loader::tx: POST-FLR: verified (selectors survive AON)
[  12264ms] INFO : loader::gop_native: NATIVE-GOP: console rebound to the native GOP child
[  12270ms] INFO : loader::gop_native: NATIVE-GOP: complete (display path verified)
[  12657ms] INFO : loader::tx: FINAL: transaction complete, all DMA released, bridge BME restored
[  14655ms] INFO : loader::chainload: CHAIN-BOUNDARY: LoadImage ok - OS loader image resident
~~~

## 原始 cli-stressor-cuda-rs 数据更正（评论 `8220678638`）

初报的 81.80 / 84.74 / 40.20 / 14.44 TFLOPS 来自 `cli-stressor-cuda-rs`，方法学当时未记录完整；本次报告者更正：主 size 4096 混入较小尺寸（权重 0.15），single stream，3 warm-up，bursts of 20；FP16 1160 iterations / 6.0 s、BF16 1460 / 6.0 s、TF32 1180 / 6.1 s、FP32 520 / 6.1 s；**累加器类型未知**。因此初报绝对值不应当作与上表 cuBLAS 同条件的数字，应以上述受控 cuBLAS A/B 为主。

## 其他应用层观察（评论 `8220678638`）

- **Ollama**：两侧均为 hot second run，各生成 96 tokens；报告 prompt evaluation count 为 gpt-oss:20b 153、Gemma 110；Flash Attention enabled、q8_0 KV；Gemma 的精确缓存复用未知；**两侧 prefill 都不应当作 cold**，故不作为 A/B 定量结论。
- **Bonsai 2.5 27B PTQ1_0（PrismML llama.cpp，llama-bench 3 reps）**：pp512 normal/TX `945.18 / 962.46 tok/s`，tg128 `66.04 / 68.38 tok/s`。
- **3 条短俄文 prompt（warm-up 后，8K context，temperature 0，各 192 generated tokens）**：输出完全相同，平均 decode `66.23 / 66.95 tok/s`（normal / earlier TX boot）。
- **排除项**：Qwen4 35B IQ4_XS 不纳入 A/B 结论；Wizza 记录 mean decode `59.37 / 12.23 tok/s`，但 normal boot 包含 Allbits calibration，3 条输出均不同且 1 条提前结束（159 vs 192 server tokens），报告者自行排除。

## USB 构建命令与哈希（评论 `8220858315`）

命令（构建 agent 在解压 kit 目录中用 Windows PowerShell 5.1 记录；报告者无独立 shell transcript，已用 SHA-256 逐一核对 USB 文件）：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\make-usbroot.ps1 -Family 30 -NoMarkerPrompt -NoInstallPrompt
```

| 文件 | SHA-256 |
|---|---|
| `nv-uefi-unlocker-v2.2.1.zip` | `581fb4106a884c38f5a3b5049dab4aef88f32c3c396c35744068806eac19584e` |
| `gsp_ga10x.bin` | `7dc47aec38445dbb1d2986d86d0e210d0a3cdc855490f08bea85a03314dc0c28` |
| `NVIDIA-kernel-module-source-610.43.03.tar.xz` | `7e118923c7a23edc36114d63273a46e3e04e9af98695a42203e7ac2dfe9fc1dc` |
| `BOOTX64.EFI.2.2.1` | `3aa2b2c36b2bcc51af8053718df68d5c696b4e7dcad472bd661d72e83deba976` |

- `nvuu-stick.json`：maker `make-usbroot.ps1`，family `ga102`，build time `2026-12-29T20:46:05+01:00`，markers 数组为空；firmware route = `badge`，使用 local DriverStore 的 driver `32.0.16.2147`（11/28/2026）。
- `usbroot` 的 8 个顶层文件全部平铺到 FAT32 USB 根目录，且逐个 SHA-256 与构建目录匹配：`booter_load_ga102.bin`、`fwimage_ga102.bin`、`fwsignature_ga102.bin`、`gsp_boot_ga102.bin`、`gsp_boot_desc_ga102.bin`、`scrubber_ad10x.bin`、`v67-ga102-four-plm.bin`、`nvuu-stick.json`。
- **多启动盘布局**：rEFInd 占 `\EFI\BOOT\bootx64.efi`；生成的 `usbroot\EFI\BOOT\BOOTX64.EFI` 复制为 `\EFI\Kingston\NVUnlock.efi`，从 rEFInd 菜单链加载；Windows Setup 是另一个独立菜单项。
- 第一次 TX boot 用人工 Enter 确认、无 marker；第二次 boot 前在 USB 根增加 `\i_know_what_i_am_doing.txt`（内容 `2`），后续 loader 日志确认 2 秒倒计时生效——解释了当前 U 盘与原始 `nvuu-stick.json` 空 markers 的差异。

## 判读与限制

- 本报告的 TX 链证据比初报强：**两次 EFI TX 冷启（初报 + 重复 boot）均进入 Windows 并保留 native 1920×1080**，第二轮日志显示 POST-FLR、native GOP、DMA/BME 清理与 LoadImage 链回全部完成，且同卡 cuBLAS A/B 呈现典型的 FP16/BF16/TF32 近 1.8–2×、FP32 对照持平模式（与 GA104 `2482` #194/第二样本的解锁态性能指纹一致）。
- 但**所有状态均无寄存器读回**：同 boot `ssdiag` 在 `OpenSCManager` 返回 `Win32 error 5`（访问被拒绝；该工具的服务探测/安装路径需要管理员权限与可用的 Service Control Manager 访问），所以既无 `UNLOCKED` VERDICT，也无 normal state 的 stock 寄存器证明；A/B 的 "normal" 仅来自“普通重启后无新增 TX 日志”的推断。按本仓证据纪律，应标注为 **benchmark-only / 非寄存器确认**。
- `ssdiag` 的 `OpenSCManager` 失败是部署/权限层面的缺口，不是解锁失败；报告者可在管理员终端重跑，或使用免安装的只读 inventory/ssdiag 路径（见 FAQ）。若后续补上同一 boot 的 ssdiag，应能同时关闭 normal/TX 两态确认。
- 未测：S3/S4 睡眠恢复、长时间 soak、其他驱动版本；不宣称“每次 TX 必成”的统计置信度（目前 2 次成功）。

## 归档文件

| 文件 | 说明 | SHA-256 |
|---|---|---|
| [`issue-420-body.md`](issue-420-body.md) | 公开 issue 正文快照（初报方法、EFI 节选、初版 cli-stressor/Ollama 表与限制） | 见 `SHA256SUMS.txt` |
| [`comment-8220678638.md`](comment-8220678638.md) | 报告者 2026-12-30T12:21:10Z 补录：重复 TX boot、同卡 cuBLAS A/B、stressor 更正、Ollama/应用对照、loader.log 节选 | 见 `SHA256SUMS.txt` |
| [`comment-8220858315.md`](comment-8220858315.md) | 报告者 2026-12-30T12:28:26Z 补录：构建命令、输入 SHA-256、manifest/USB 布局、rEFInd 与 marker 说明 | 见 `SHA256SUMS.txt` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — |

评论链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/420#issuecomment-8220678638> 与 <https://github.com/physicsdolphin/nv-uefi-unlocker/issues/420#issuecomment-8220858315>。初报文内已有维护者回复 <https://github.com/physicsdolphin/nv-uefi-unlocker/issues/420#issuecomment-8211402874>（已收录于 community ledger，不重复归档）。
