# Issue #572 — RTX 3070 Ti 8G（`10de:2482`）Windows 10 22H2 + v2.2.1：解锁成功，FP16 ≈ 80.95 TFLOPS（2027-01-01）

来源：[Issue #572](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/572)（报告者 `xmac1701`，2027-01-01T12:57:07Z 提交；labels `documentation`、`report`、`ampere`、`desktop`；0 条评论；0 个附件）

## 结论先行

- **成功报告（v2.2.1 旧版 + 部分 EFI 日志摘录 + 基准数字）**：**RTX 3070 Ti 8G（GA103/GA104 族，`10de:2482`，SUBSYS `15817377`，BDF `0b:00.0`，VBIOS `94.04.5a.40.3f`）**；AMD Ryzen 9 5950X / ASUS Pro WS X570-ACE（BIOS 4201）/ Windows 10 22H2 `19045.7943` / NVIDIA 621.01（`32.0.16.2101`，**LEGACY 模式**，`EnableGpuFirmware` 未设，RTD3 `EnableRuntimePowerManagement` absent）。
- **流程**：官方 **v2.2.1**（非 rc7）；U 盘启动；第一次漏按 30s 空格确认导致失败，第二次按空格成功；`POST-FLR: verified`、native GOP 重建完成、`FINAL: transaction complete, all DMA released, bridge BME restored`、`CHAIN-BOUNDARY: LoadImage ok`；自动链回 Windows，正常进系统无卡顿。
- **性能（正文表格）**：FP16 GEMM N=4096 **80.95 TFLOPS**、N=8192 **79.17 TFLOPS**；TF32 GEMM N=4096 **41.08 TFLOPS**；FP32 GEMM N=4096 **11.39 TFLOPS（纯 SIMT 对照，不受解锁影响）**。与同族 SS 解锁预期一致（受限 Tensor 路径约翻倍），但无锁定态 A/B。
- **限制**：仅部分日志摘录，无完整 `loader.log`/`ssdiag`；未报告 SM/PLM/SS 读回、GPU-Z 核心数、功耗/温度/时钟；无锁定态基线、无长稳/S3/S4；使用旧版 v2.2.1；未说明 `tpc_unlock`/`rebar` 配置。作为成功分享归档并关闭。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `xmac1701` |
| Issue | [#572](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/572)（2027-01-01T12:57:07Z；labels `documentation`/`report`/`ampere`/`desktop`；0 评论；0 附件） |
| GPU | RTX 3070 Ti 8G，`10de:2482`，SUBSYS `15817377`，BDF `0b:00.0`，VBIOS `94.04.5a.40.3f` |
| 平台/系统 | ASUS Pro WS X570-ACE（BIOS 4201）/ Ryzen 9 5950X / Windows 10 22H2 `19045.7943` / 621.01 LEGACY；RTD3 absent |
| 工具 | 官方 `v2.2.1`（非 rc7）；U 盘 boot；30s 空格确认；自动链回 bootmgfw |
| 结果 | 解锁成功；FP16 80.95/79.17 TFLOPS，TF32 41.08，FP32 对照 11.39；部分 EFI 日志证实 POST-FLR/native GOP/FINAL/chainload |

## 读回与判读

1. **EFI**：部分日志确认 `POST-FLR: verified`、`NATIVE-GOP: complete (display path verified)`、`FINAL: transaction complete`、`CHAIN-BOUNDARY: LoadImage ok`；完整日志与 `tx.ini` 未附，无法核对 SS0/SS1/PLM 与 FLR 细节，但流程结果与 SS 解锁一致。
2. **性能**：N=4096/8192 FP16 一致性约 79–81 TFLOPS，TF32 41.08 与 3070 Ti 解锁后受限路径约 2× 预期相符；FP32 SIMT 11.39 作为对照不随 SS 解锁变化，说明收益来自 Tensor 速率路径。无锁定态同机 baseline，绝对值仍受时钟/功耗影响。
3. **限制**：旧版 v2.2.1（非当前 rc7）；无完整日志/系统读回/核心数截图；无 `ssdiag`、无 PROM hash、无锁定态对照、无长稳/S3/S4；已关闭，属纯成功分享。

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/572>

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-572-body.md`](issue-572-body.md) | Issue #572 正文快照（UTF-8，LF） | 2,261 | `1acd8642a6ef85f4c13500bbfbc4c8b1a391204cbb0337a7c200a3343674dba0` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |
