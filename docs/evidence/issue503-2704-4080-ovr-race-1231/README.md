# Issue #503 — Colorful RTX 4080 16GB（AD103 `10de:2704`）：rc7 + ssdiag OVR race 76→80 SM；trigger 子进程 enable 被拒，外部手工 Enable-PnpDevice 绕过（2026-12-31）

来源：[Issue #503](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/503)（报告者 `MedicineKing`，2026-12-31T11:53:11Z 提交；归档 2027-01-01，0 条评论）

## 结论先行

- **成功：官方 v2.3.0-rc7 + ssdiag 0.9.14 OVR race，76→80 SM**：Colorful RTX 4080 16 GB（AD103 `10de:2704`，SUBSYS `1500:7377`，BDF `01:00.0`，VBIOS `95.03.1e.00.84`，`PMC_BOOT_0=0x193000a1`）出厂 38/40 TPC = 76/80 SM，两个 plain RECONF（`GPC0.TPC0`、`GPC1.TPC0`），0 DEF；rc7 默认 ad102 六写 payload（`fnv1a32=0x88990799`）全链绿。
- **工具侧障碍与绕过**：`ssdiag --ovr-race` 的 auto-disable 用 `pnputil /disable-device` 被本机拒绝（Access denied）；`--trigger-cmd` 子进程内 PowerShell `Enable-PnpDevice` 在 OVR=1 窗口也报 Access denied / CimException `0x80041001`，WPR 时间线不动。可行做法是 `--trigger-cmd sleep15.cmd`，ssdiag 起跑约 3 s 后由**另一个提升权限的 PowerShell 手工** `Enable-PnpDevice` → `RESULT=RACE-OK`。
- **读回与正确性**：`OVR=[0x1,0x1,…]`、`STATUS=0×…`、`active=40/40 TPC = 80/80 SM`、`VERDICT [ada]: UNLOCKED`、canary intact、PnP problem=0；CUDA 80 SM / 10240 CUDA；自写 `%smid` kernel 80 个不同 SM ID（0–79），checksum 0/1280 mismatch；40 s GEMM 6554 iters 0 diff；FP16 8192³ 171.7 vs 160.9 TFLOPS，BF16 190.2 vs 173.4 TFLOPS（FurMark 单值 53.3°C / 280 W / 2790 MHz 为前态/过程观测，正文未给完整对照计时方法）。
- **结论**：不是时序问题；是 ssdiag 拉起的 trigger 子进程在 OVR=1 窗口内 enable 被权限/上下文拒绝。外部提升 shell 的 Enable 在窗口内完全正常，`sleep15.cmd + 外部手工 Enable` 是可复现 workaround。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `MedicineKing` |
| Issue | [#503](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/503)（2026-12-31T11:53:11Z；0 评论） |
| GPU | Colorful RTX 4080 16GB，AD103 `10de:2704`（SUBSYS `1500:7377`，BDF `01:00.0`，VBIOS `95.03.1e.00.84`，`PMC_BOOT_0=0x193000a1`）；出厂 38/40 TPC=76/80 SM，2× plain RECONF，0 DEF |
| 平台/系统 | i9-14900K / ASUS ROG STRIX B760-G GAMING WIFI D4（BIOS 1825）/ 64GB DDR4-3200；Win10 22H2 `19045.7807`；NVIDIA 621.47 LEGACY（`EnableGpuFirmware` unset）；SB OFF、HVCI clear、VBS running（未查影响）；ReBAR 16384 MiB `live_idx=14`；单 GPU 直连显示 |
| 工具 | 官方 `v2.3.0-rc7`（zip `679641cc…`，ad102 `v67-ad102-four-plm.bin` fnv `0x88990799`）；`ssdiag 0.9.14`（0.9.5 同症状）；self-built internal `V:` NVBOOT 分区 + `bcdedit /copy` 启动项；ACE-BOOT 曾拦截 ssdiag 驱动（`sc stop ACE-BOOT` 后可用，与本问题无关） |
| 结果 | OVR race `76→80 SM`（`GPC0.TPC0`/`GPC1.TPC0` 回收），`RESULT=RACE-OK`，`%smid` 80 distinct 0–79、0/1280 mismatch，`VERDICT UNLOCKED`；trigger 子进程 enable 被拒，需外部手工 `Enable-PnpDevice` |

## 判读与限制

1. **工具侧 bug 仍在**：`pnputil /disable-device` 在本机被拒、`--trigger-cmd` 子进程内 `Enable-PnpDevice` 在 OVR=1 窗口被拒；`sleep15.cmd + 外部手工 Enable` 只作为 workaround 记录，不等于 ssdiag 触发链已修复。建议后续增强 trigger 输出/退出时间/exit code 判定（报告者同时指向 #484/#472）。
2. **单卡/单次**：正文为关键行节选与报告者摘要，完整 race log / smcheck 输出未随文附上；GPU-Z 截图与主要读回已给出，但没有独立外部日志归档。
3. **无长稳/无多轮**：40 s GEMM 与 6554 iters 是短/中测，未做长时间 soak、S3/S4、游戏/真实应用；`%smid` 连跑 5 回一致只说明短时稳定。
4. **VBS/权限环境**：VBS running 未排查是否影响 trigger；本机 `pnputil` 的行为可能是机器策略/驱动上下文相关，不能外推到全部 Windows 主机。
5. **性能数字**：FP16/BF16 只给前后单值（171.7 vs 160.9、190.2 vs 173.4），未给多轮统计与时钟/功耗配对；不能当作严格 A/B 倍数。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-503-body.md`](issue-503-body.md) | Issue #503 正文快照（UTF-8，LF） | 7,696 | `b5cbaaa61125077020086b5c154b486a25129d2310bd15453013a812561d88be` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/503>
