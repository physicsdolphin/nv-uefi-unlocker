# Issue #413 — Dell OEM GTX 1650 SUPER（TU116 `2187`）+ ASRock B560M-ITX/ac：rc6 报告 10→12 TPC / 1536 CUDA + 4 GB ReBAR（附件待补）

来源：[Issue #413](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/413)（报告者 `hobert03`，2026-12-29T18:20:26Z 提交；归档日期 2026-12-30）

## 结论先行

- 报告者**自称**在 **Dell OEM GeForce GTX 1650 SUPER 4 GB（TU116 `10DE:2187`，Subvendor Dell `1028`，Micron GDDR6，100 W TGP 限制，无硬件改动）** + Intel Core i5-11400 / ASRock B560M-ITX/ac / Windows 11 26H2 上，用官方 **v2.3.0-rc6** 完成：
  - `tx.ini` 配置 full TPC unlock（报告称 **10 TPC → 12 TPC / 24 SM / 1536 CUDA**，原 1280 CUDA）+ `rebar = auto`（**4 GB BAR1**）；
  - EFI 阶段无错误完成并链回 Windows；系统内 **GPU-Z 自述 1536 Shaders、Resizable BAR enabled（4 GB BAR1）**；双显示器 `2560×1440` + `1920×1080` 正常，无 Code 12/43 或花屏。
- **关键证据缺失（报告者当时不在测试 PC 旁，已明确说明稍后补）**：`loader.log`、`ssdiag` 输出、`tx.ini` 原文、GPU-Z 截图、精确 VBIOS 版本/子系统 ID/BIOS 版本、`compat-profile.json` 全部**未提供**；`ssdiag --inventory` / `ssdiag` 均未跑。解锁前 1280 CUDA 基线未测。
- 已附的两张 3DMark Time Spy v1.2 原始照片只证明：测试时 Windows 识别为 `NVIDIA GeForce GTX 1650 SUPER`，显卡分数与总分（Run 1 **5,033** / 图形 4,981 / CPU 5,350，Excellent；Run 2 UV/OC 后 **5,216** / 图形 5,191 / CPU 5,363，Legendary）；**不能直接证明 1536 shader / 4 GB BAR1 / 12 TPC**。
- 这是本仓记录中 **`2187` 的首个成功声称**，但当前只能按“报告级、待补”收录；不应在兼容性矩阵标 ✅ 为已验证，建议待附件补齐后升级。

## 平台与身份（报告者提供；多项待补）

| 项 | 值 |
| --- | --- |
| 报告者 | `hobert03` |
| Issue | [#413](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/413)（2026-12-29，open；标签 `report`） |
| GPU | Dell OEM GeForce GTX 1650 SUPER 4GB，TU116 `10DE:2187`，Subvendor Dell `1028`，SUBSYS 未提供，VBIOS 未提供（称将用 `ssdiag --inventory` 补），Micron GDDR6，100 W TGP 限制，无硬件改动 |
| CPU / 主板 / BIOS | Intel Core i5-11400 / ASRock B560M-ITX/ac / BIOS 版本未提供 |
| OS / 驱动 | Windows 11 26H2 / 驱动版本未提供 |
| 工具 / 配置 | 官方 v2.3.0-rc6；`tx.ini` full TPC unlock（10→12 TPC / 24 SM / 1536 CUDA）+ `rebar = auto`（4 GB BAR1）；精确准备命令/transaction mode/marker/完整 tx.ini 未提供 |
| 进入方式 | UEFI 引导 `nv-uefi-unlocker` 链载 Windows 11 26H2 |
| 显示 | 双显示器 `2560×1440` + `1920×1080`，正常启动，无 Code 12/43/花屏（报告者自述） |

## 附件：两张 3DMark Time Spy v1.2 屏摄

报告者正文附两张照片（原始附件名为 `IMG_2569`/`IMG_2568`，实际字节为 JPEG；已按原字节归档为 `.jpg`）：

| 文件 | 原始字节 | 大小/尺寸 | EXIF | SHA-256 |
|---|---|---|---|---|
| [`IMG_2569.jpg`](IMG_2569.jpg) | JPEG（报告者附件名 `.png`） | 1204×909 | DateTime `2026:12:30 02:11:23`，144 dpi；无 GPS/序列号 | `dc714b1879493bd40ab77f54432fb970ac5af45fb190ac6f17d8d20a4f58c44a` |
| [`IMG_2568.jpg`](IMG_2568.jpg) | JPEG（报告者附件名 `.png`） | 1017×399 | DateTime `2026:12:30 02:11:06`，144 dpi；无 GPS/序列号 | `54f25530ec9d1d26eddaa3301c3f4083e2917b3fa55045dbfe5e2c9d327ec957` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | SHA-256 清单 | — | — | — |

照片内容与报告表格一致：

| Run | 条件（两轮均为解锁态 1536 CUDA + 4 GB ReBAR） | Overall | Graphics | CPU | Rating | 时间 |
|---|---|---:|---:|---:|---|---|
| Run 1 | 默认 V/F（无 UV/OC），100 W OEM TDP 限制 | **5,033** | **4,981** | 5,350 | Excellent | 2026-12-29 21:27 +08:00 |
| Run 2 | MSI Afterburner UV/OC：900 mV @ 1900 MHz，VRAM +500 MHz | **5,216** | **5,191** | 5,363 | Legendary | 2026-12-29 21:51 +08:00 |

- 3DMark 系统信息显示：GPU `NVIDIA GeForce GTX 1650 SUPER`，显示器 #1 `2560×1440`、#2 `1920×1080`，版本 v5.93.1517；同硬件 3DMark 平均 4,883 / 最佳 5,390（报告者正文）。
- 报告者观察：Run 1 额外 256 CUDA 核很快撞 100 W OEM TDP 墙；Run 2 降压到 ~900 mV 绕过 100 W 墙，让 1536 核维持更高时钟，达到 Legendary 并超过 stock GTX 1660。以上为报告者解释，未附功耗/频率/温度原始日志。

## 判读与限制

1. **未验证的声称**：`10→12 TPC / 24 SM / 1536 CUDA / 4 GB BAR1` 没有任何 `loader.log`、`ssdiag` 寄存器读回、GPU-Z 截图或 `tx.ini` 支撑；`ssdiag` 未跑；Time Spy 照片只显示 GPU 名称和分数，不能证明拓扑或 BAR1。GPU-Z 截图称“已确认”但未附。
2. **无锁定态基线**：报告者明确写 pre-unlock（1280 CUDA）基线未测，only same-hardware 3DMark average 4,883 / best 5,390 作参照；Run 1/2 均为解锁态，UV/OC 是变量之一，不能当作解锁增益。
3. **身份缺失**：VBIOS 版本、SUBSYS、BIOS、Windows build、驱动版本、`tx.ini`、loader marker/transaction mode 均未提供；“Dell OEM GTX 1650 Super 4GB 100W”为自述。
4. **`2187` 的历史状态**：本仓此前没有 `2187` 成功记录（兼容性矩阵 TU116 行只列 ID；`#151/#246/#280/#286` 是 TU117/TU116 早期判别记录；2026-12-29 起标准 TU11x 路径并入主线，下游 `cmp30hx-unlocker` 在 TU116/CMP 30HX 打通 Windows 接受）。本报告是标准路径后的首个 `2187` 声称，但证据不足以升级矩阵 ✅；建议标 🟡/待补。
5. **无长稳/性能矩阵**：只有 Time Spy 两次；无 CUDA 数值校验、无 `%smid`、无长稳、无 S3/S4、无 macOS（报告者列为 pending）、单机 n=1。

## 关联

- TU116 / GTX 16 标准路径：`docs/compatibility.md` TU116/TU117 行（2026-12-29 更新）、`docs/credits.md` §3c（cmp30hx-unlocker）
- 同 TU116 早期历史记录：#151（1f82）、#246、#280（21c4）、#286（1f83）
- #415（TU104 整 GPC 两段式 FLR，另线）
- 待报告者补充：`loader.log`、`ssdiag --inventory`、完整 `ssdiag > ssdiag.txt`、`tx.ini`、GPU-Z 截图、锁定态 Time Spy/ssdiag、驱动/VBIOS/BIOS 版本、`compat-profile.json`

## 归档说明

两个 JPEG 与 SHA256SUMS 为报告者公开 issue 附件原文（未重编码、未修改字节；仅改扩展名以匹配实际格式）。**报告者未附的其他原始文件不在本档**；附件中无可见 PII，EXIF 仅日期/分辨率。
