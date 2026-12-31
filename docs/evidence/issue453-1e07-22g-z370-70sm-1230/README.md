# Issue #453 — RTX 2080 Ti 22GB 魔改（TU102 `10de:1e07`）/ MSI Z370 魔改 BIOS：rc6 一次全链，SS + TPC 34→35 / 68→70 SM + Quadro（2026-12-30）

来源：[Issue #453](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/453)（报告者 `shaobo76`，2026-12-30T13:11:31Z 提交；归档日期 2026-12-31）

## 结论先行

- **平台组合**：RTX 2080 Ti **22GB 魔改**（TU102 `10de:1e07`，SUBSYS `24873842`，BDF `01:00.0`，VBIOS `90.02.17.00.aa`，`PMC_BOOT_0=0x162000a1`，22528 MiB 可用 FB）；MSI Z370 KRAIT GAMING（MS-7B46），**dsanke 魔改 BIOS `1.B0`（2020-08-01）**，i7-8700K，32 GB DDR4-3200；Windows 11 26H2 `26300.10251` + 驱动 `32.0.16.2140`（621.40）**LEGACY 模式（无 GSP-RM）**；Secure Boot OFF，CSM present（`EFI_LEGACY_BIOS_PROTOCOL`），BAR1 原厂 256 MiB。
- **工具**：官方 `v2.3.0-rc6`（zip SHA-256 `d5791793…`，`BOOTX64.EFI` 1,947,648 B）+ `ssdiag 0.9.13`；`tx.ini` 仅 `tpc_unlock = all-off`；12 写 all-gates payload `fnv1a32=0xa3e49685`。
- **EFI 全链一次通过**：small-WPR 960 KiB / WPR2 `0x57fee00/0x57ffc00` verified；`POST-BOOT FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`；Quadro `0x409654=0x03900888`（was `0x00000080`），`READOUT_0 0x2f3→0x3c0`；TPC-EDIT `resolved_unlock=[0x1,0,0,0,0,0,0]`，**`STATUS before=[0x1,0,0,0x20,0,0,0] after=[0,0,0,0x20,0,0,0]`，active 34→35 TPC / 68→70 SM**；`SHADOWS restored=8 failed=0`，`EN_SW 0→1`；native-GOP 自卡 ROM 2560×1440 重建；`POST-GOP` / `HANDOFF-OUT` canary intact、`dstate=D0`。
- **缺口判读**：基线 34/36 TPC = 68/72 SM；`GPC0.TPC0 [OFF]`（`DEF=0/CP=0`）被回收；`GPC3.TPC5 [DEF]`（`DEF=0x20/CP=0x20`）自动保留。
- **系统内双验证**：同 boot `ssdiag 0.9.13` 读到 `GR_UNIT_TPC sum=35`、`TOPO CHECK` 一致、`[PASS] SS`、`[PASS] TPC reverse shadow active_tpcs=35 active_sms=70`、`VERDICT [turing]: UNLOCKED (override values live)`、`CANARY: intact + SS live`；CUDA 复核 `multiProcessorCount=70`（4352→4480 CUDA），`%smid` 覆盖 **70/70**（`0..69`），512×512 FP16→FP32acc GEMM 对 CPU FP64 参考最大绝对误差 `0.000000`、无 NaN/Inf。
- **性能（仅解锁态单边，无锁定态 A/B）**：cuBLAS 11.8 8192³ FP16→FP32acc 中位 **113.66 TFLOPS**，FP16→FP16acc 中位 **113.79 TFLOPS**（比值 **0.999**）；10 s 持续压测 112.99 TFLOPS、0 错误、1800 MHz、52.2→55.4 °C；4096³ FP32acc 104.31；FP32 15.75；INT8 188.84 TOPS。解锁态 `%smid` 与数值校验补齐了拓扑与正确性证据。

## 限制

- 仅内联，无原始日志附件（loader 与 ssdiag 全文未作为文件归档）；无锁定态同机 A/B；无 Quadro OpenGL 应用基准；无 S3/S4；无 ReBAR（Z370 桥预取窗仅 32-bit）；未测 GSP-RM（LEGACY 已一次通过）；慢速 USB SD 卡下默认详细日志每行刷盘约 763 ms，后续改用 `output=ultrafast`。
- 该样本为 22GB 魔改卡 + 魔改 BIOS（CSM 在场），不能外推到所有 1e07 或刷写/魔改 BIOS 场景。

## 文件

| 文件 | 说明 |
| --- | --- |
| `issue-453-body.md` | Issue 正文快照（Excel 证据链接等均保留在正文内） |
| `SHA256SUMS.txt` | 归档文件 SHA-256 清单 |
