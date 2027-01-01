# Issue #516 — RTX 2060 6GB（TU106 `10de:1f08`）+ Gigabyte H510M H：rc6 `all-off` 15→18 TPC / 30→36 SM，5 分钟 411 次逐位比对 0 错（2026-12-31）

来源：[Issue #516](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/516)（报告者 `NSadykov`，2026-12-31T14:43:19Z 提交；labels `documentation`/`report`/`TU10X`/`desktop`；归档 2027-01-01，0 条评论）

## 结论先行

- **rc6 三组对照（A 仅 SS / B all-off / C all-off 无人值守）**：RTX 2060 6 GB（`10de:1f08` rev A1，SUBSYS `12FD10DE`，`PMC_BOOT_0=0x166000a1`，VBIOS `90.06.30.00.75`）在 i3-10100F / Gigabyte H510M H（BIOS F18）/ Win11 26H2 `26300.10253` / NVIDIA 621.47 GSP 620.85.01（RTD3=0、单卡、pure UEFI、SB off、ReBAR 不可用 BAR1 256 MiB）上，用官方 **v2.3.0-rc6** + `ssdiag 0.9.14` 完成：Run A 无 `tx.ini` 仅 SS 解锁仍 30/36 SM；Run B/C 加 `tpc_unlock = all-off` 后 15 → **18 TPC**、30 → **36 SM**（GPC0/1/2.TPC0 三个健康 `[OFF]`，无 DEF）。
- **EFI 读回**：`RESULT OK - active TPC 15 -> 18, SM 30 -> 36`、`STATUS [0x1,0x1,0x1]→[0x0,0x0,0x0]`、`DEFECTIVE`/`DISABLE_CP` 前后全 0、8 个 PLM gate `0xffffffff`、`FEAT_PLM=0xffffffff`、SS0/SS1 `0x88888888`/`0x8`、canary intact、`tu10x:unlock=true`、FINAL complete；Run C 的 `loader.log`/`ssdiag.txt` 作为附件。
- **系统内**：三组均正常进 Windows；A 为 `UNLOCKED` + canary intact + 30/36 SM；B/C 为 `UNLOCKED` + canary intact + **18/18 TPC = 36/36 SM（0 cuts）**，PyTorch `multi_processor_count=36`。
- **稳定性**：Run B 后 5 分钟 FP16 GEMM 负载，同时循环 2048² FP32 GEMM 与首次结果逐位比较：**411 checks / 0 mismatches**；前约 105 s 约 147–156 W、1350–1440 MHz、74.2°C（仍缓慢上升，未记录峰值温度）。
- **性能**：正文只给各状态一次跨 boot 的 4096³ FP16 图上数据，时钟未匹配；无完整数值表/其他精度/游戏/长稳/S3/S4。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `NSadykov` |
| Issue | [#516](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/516)（2026-12-31T14:43:19Z；labels `documentation`/`report`/`TU10X`/`desktop`；0 评论） |
| GPU | GeForce RTX 2060 6 GB，TU106 `10de:1f08` rev A1（SUBSYS `12FD10DE`，`PMC_BOOT_0=0x166000a1`，VBIOS `90.06.30.00.75`） |
| 平台/系统 | Intel i3-10100F / Gigabyte H510M H（BIOS F18，2023-06-07）/ 2×8GB DDR4-2666；Win11 26H2 `26300.10253`；NVIDIA 621.47 GSP 620.85.01；RTD3 禁用、单 GPU、pure UEFI、CSM off、SB off；ReBAR 未用（无 0x15 cap，BAR1 256 MiB）；无改卡 |
| 工具 | 官方 `v2.3.0-rc6` + `ssdiag 0.9.14`；Run A 无 tx.ini；Run B/C `tpc_unlock=all-off`（C 加 `i_know_what_i_am_doing=5` 自动倒计时）；U 盘一次性启动；附件 `loader.log` + 脱敏 `ssdiag.txt` |
| 结果 | 30→36 SM / 15→18 TPC（3 个健康 OFF 回收，0 DEF）；`UNLOCKED` + canary intact + 0 cuts；5 min PE/F32 逐位 411 checks 0 mismatch；前 105 s 147–156 W / 1350–1440 MHz / 74.2°C |

## 判读与限制

1. **无寄存器之外的独立性能 A/B**：各状态一次基准、跨 boot、时钟未匹配；前态是在 SB 开启时采集且当时驱动模式（legacy/GSP）未记录；没有峰值温度/全程遥测。
2. **稳定性范围有限**：5 分钟、单一 FP16 GEMM + 2048² FP32 逐位校验不能替代长稳/显存/VRM/游戏/CUDA 全数据路径测试；没有 S3/S4。
3. **重复性**：Burn-in 仅 Run B 后一次；没有多轮冷启重复或不同驱动版本对照；不能据此宣称所有 `1f08` 都能稳定 36 SM（同型 #460 有 1 DEF 只到 34）。
4. **附件与数据**：`loader.log`、`ssdiag.txt` 链接在 issue 中，未镜像；正文性能图未给出精确数值表。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-516-body.md`](issue-516-body.md) | Issue #516 正文快照（UTF-8，LF） | 3,425 | `48559358fae255d51adf1703b4e3304b354c1c420acec57c452d206d42b4e005` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/516>
