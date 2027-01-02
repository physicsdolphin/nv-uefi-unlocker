# Issue #657 — Alienware m15 R4 · RTX 3080 Laptop 8 GB（GA104M `10de:24dc`）：v2.2.1 解锁 + 双读回，8192² FP16 +62.6% / BF16 +56.8%（2027-01-02）

来源：[Issue #657](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/657)（报告者 `richardt59-lab`，2027-01-02T04:24:26Z 提交；0 条评论；原 labels `documentation`, `report`, `ampere`, `mobile`；正文英文；归档 2027-01-02）。

## 结论先行

- **卡与平台**：Alienware m15 R4，BIOS `1.36.0`，Core i7-10870H，Intel UHD Graphics + NVIDIA GeForce RTX 3080 Laptop GPU 8 GB（`10de:24dc`，SUBSYS `0a9a:1028`，PCI `01:00.0`）；Windows 11 25H2 `26200.9974`，NVIDIA 621.47，UEFI、Secure Boot off。
- **工具与进入方式**：官方 **v2.2.1** 未修改 release + `ssdiag 0.8.24`（默认诊断模式）。复用桌面报告 #346 的 GA102 文件，以 `make-usbroot.ps1 -Family localhost -Out ... -Work ... -NoInstallPrompt` 生成 9 个文件，复制到笔记本内置 NVMe 的独立 FAT32 数据分区并校验 SHA-256；F12 未列出该分区，改在 Dell setup 增加 EFI file entry；loader 走 V67 unlock 模式，无 optional markers（非默认 U 盘形态，属内置数据分区 + 固件文件项）。
- **EFI 结果（`Alienware-m15-R4-24dc-loader-redacted.log`，585 行）**：单目标 `24dc`、1 attempted / 0 skipped；控制台在另一 GPU 上，loader 跳过 native GOP rebuild；`HANDOFF-OUT`：`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、canary intact、D0，链回 Windows Boot Manager。归档核对日志：payload `fnv1a32=0x0fe485ba`（默认 GA102 1 写）、PLM 翻转、`POST-FLR: verified`、`POST-GOP` canary intact、`FINAL: transaction complete`、`CHAIN-BOUNDARY: StartImage enter`。
- **系统内验证**：两次启动均在 benchmark 前后各跑一次 ssdiag：普通启动基线两次 `NOT_UNLOCKED` + canary cleared；loader 启动两次 `UNLOCKED` + canary intact（Windows 启动约 6 分钟后仍保持），四次检查卡均在 D0；未用 `--reapply`。
- **性能（PyTorch 2.6.0+cu126，8192×8192 `torch.mm(a,a,out=b)`，12 次 warmup + 12 次 CUDA event 计时，FP16 reduced-precision reduction 关闭）**：

  | 精度 | 锁定态 TFLOPS | 解锁态 TFLOPS | 变化 |
  | --- | ---: | ---: | ---: |
  | FP16 | 42.01 | 68.30 | +62.6% |
  | BF16 | 41.21 | 64.63 | +56.8% |

  nvidia-smi 100 ms 采样（100% util 样本）：锁定态 9 个样本 1695–1740 MHz / 126.52–132.41 W / 52.41–55.50 °C；解锁态 5 个样本 1350–1425 MHz / 131.84–140.22 W / 55.34–56.28 °C。

## 文件清单

| 文件 | 说明 |
| --- | --- |
| `issue-657-body.md` | Issue 正文快照 |
| `Alienware-m15-R4-24dc-loader-redacted.log` | 报告者脱敏的 EFI loader.log（585 行；仅标准 UEFI 协议 GUID，无磁盘/分区唯一标识） |
| `SHA256SUMS.txt` | 本目录文件 SHA-256 清单 |

## 限制条件

- 单机单次；每种状态只做一轮短测（跨 boot 对比），锁/解锁态时钟与功耗不同，nvidia-smi 样本稀疏。
- 仅覆盖 8192² GEMM 微基准；未测应用级性能、长稳、睡眠/休眠、游戏或其他负载。
- 非默认 U 盘一次性形态：内置 NVMe FAT32 数据分区 + Dell 固件 EFI file entry，存在常驻引导项风险，按社区自担形态记录。
- 控制台在另一 GPU 上，native-GOP 路径被跳过；无 PROM hash、无完整 ssdiag 文本附件（正文仅摘录关键行）。
- 与 #346 桌面数据是两张不同机器，不能合并为同机受控 A/B。

## 关联

- 同型参考：issue #346（报告者此前的桌面记录，独立样本）；`docs/compatibility{,.en}.md` GA104M 节；`docs/community-reports{,.en}.md`。
