# Issue #538 — ASUS TUF GTX 1650 GDDR6（TU106 版 `10de:1f0a`）：14→24 SM / 1536 CUDA（2026-12-31）

来源：[Issue #538](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/538)（报告者 `feizerspeak-ux`，2026-12-31T23:21:16Z 提交；labels `documentation`/`report`/`TU10X`/`desktop`；归档 2027-01-01，1 条评论，1 个 `loader.log` 附件）

## 结论先行

- **成功报告（应用层 + EFI `loader.log` 读回）**：ASUS TUF GeForce GTX 1650 GDDR6（TU106 版）用官方 **v2.3.0-rc7**（`loader.log` 标头，built 2026-12-30 17:47:17 +08:00）USB、默认 Turing 路径，未改 `tx.ini`、未用 `all-off-def`；日志识别 `10de:1f0a`、BDF `01:00.0`、`PMC_BOOT_0=0x166000a1`（TU106，die `0x166`）、SUBSYS `1043:879b`。正文未列 PCI ID / VBIOS。
- **EFI 读回**：满 die 3 GPC × 6 TPC = 18 TPC / 36 SM；原厂 `STATUS=[0x15,0x3f,0x5]`（`OPT=[0x15,0x3f,0x5]`、`DEFECTIVE=DISABLE_CP=[0x0,0x3f,0x0]`），GPC1 整组 6/6 受保护 DEF（`0x3f`）被跳过；`auto=all-off` 回收 GPC0（3→6 TPC）与 GPC2（4→6 TPC）共 5 个健康 OFF，**active TPC 7→12、SM 14→24（1536 shaders）**；GPC1 保持 0/6。
- **门态/交接**：`EN_SW_OVERRIDE=1`、`FEAT_PLM=0xffffffff`、SS0=`0x88888888`、SS1=`0x8`、`READOUT_1=0`；默认 Quadro 写 `0x409654=0x03900888`、`READOUT_0 0xf3→0x3c0`；8 个 PLM 门保持 open；Turing FEAT PLM 不随 FLR，FLR skipped；canary intact；BME 恢复、DMA 释放、`FINAL: transaction complete`。
- **系统内**：Windows 11 `10.0.26300` 正常启动，GPU-Z 显示 **1536 Shaders / 24 SM**；~1905 MHz，15+ 分钟 ArmA Reforger 无花屏/驱动崩溃，FPS 约 20→39；显存 3.8/3.9 GB 为瓶颈；原厂 50% 风扇 77 °C / 93.4 °C hotspot，自定义曲线约 62% 风扇 65.7 °C / 85.3 °C hotspot。**未跑 `ssdiag` / in-OS 寄存器读回**。
- **评论中的 2304 shaders 疑问**：36 SM / 2304 shaders 需要 GPC1 也有可回收 TPC；本卡 GPC1 是 `DEF=CP=0x3f` 整组受保护缺陷，默认流程只回收健康 OFF，所以上限是 GPC0 6 + GPC2 6 = 12 TPC = **24 SM / 1536 shaders**。强开受保护 DEF 属 `all-off-def` 诊断路径，可能是真实缺陷，不作日常目标。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `feizerspeak-ux` |
| Issue | [#538](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/538)（2026-12-31T23:21:16Z；labels `documentation`/`report`/`TU10X`/`desktop`；1 评论；1 附件） |
| GPU | ASUS TUF GeForce GTX 1650 GDDR6（TU106 版）；`loader.log`：`10de:1f0a` @ `0000:01:00.0`，SUBSYS `1043:879b`，`PMC_BOOT_0=0x166000a1`，die `0x166`；4 GB；正文未列 VBIOS |
| 平台/系统 | Windows 11 `10.0.26300`；正文未列 CPU/主板/驱动/ReBAR/Secure Boot 状态 |
| 工具 | 官方 `nv-uefi-unlocker v2.3.0-rc7`（loader.log：built 2026-12-30 17:47:17 +08:00），USB，默认 Turing 流程，未改 `tx.ini`、未用 `all-off-def` |
| 结果 | EFI：GPC0 3→6、GPC2 4→6、GPC1（DEF 0x3f）跳过，TPC 7→12 / SM 14→24；Quadro/SS/PLM/canary 全绿；OS：GPU-Z 1536 shaders，ArmA Reforger ~20→39 FPS，15+ min 无异常 |

## 判读与限制

1. **有 EFI 读回，无 in-OS 寄存器读回**：`loader.log` 完整记录 TPC-EDIT 前后 `STATUS/OPT/DEFECTIVE/CP` 与门态读回；系统侧只有 GPU-Z 1536 shaders 与游戏表现，未跑 `ssdiag`，无系统内 FEAT/TPC 读回、CUDA `%smid` 或功耗/时钟采样。
2. **身份仅来自 loader.log**：PCI ID `1f0a`、SUBSYS、die、版本来自附件；正文未给 VBIOS，`IDENTITY: PROM not measured`（未提供 `tx-prom-sha256.txt`），因此无 ROM 哈希钉定，归档按报告者声明“ASUS TUF GTX 1650 GDDR6 TU106”。
3. **性能证据有限**：ArmA Reforger 单次场景、FPS `~20→39` 为报告者手记，无固定基准/画质/重复测量；4 GB 显存为主要瓶颈；温度数据为单次观测，hotspot 93.4 °C（原厂风扇）偏高，需注意散热。
4. **单卡单 boot**：无长稳（15+ min 游戏外）、无 S3/S4（报告者主动避免睡眠/休眠）、无跨启动复测、无其他游戏/计算基准。
5. **定位**：同族 `1f0a` 此前已有 #449（14→36 SM，整 GPC 复活 + 两段式 FLR，另一个平台/工具版本）记录；本报告是同一 SKU 的默认 `all-off` 结果，因 GPC1 全 DEF 只能 14→24 SM，补充了“同 SKU 逐卡缺口不同”的样本。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-538-body.md`](issue-538-body.md) | Issue #538 正文快照（UTF-8，LF） | 1,680 | `bbe150cf4a5be8419c461ccccff3bb409a300db525faaae218382c6d6a0bb6c2` |
| [`issue-538-comments.md`](issue-538-comments.md) | Issue #538 评论快照（1 条，UTF-8，LF） | 243 | `9f31319d3f8a527b1d4d6c34e17f4561cd97a9c28552874b0dc8bb939f38a31e` |
| [`loader.log`](loader.log) | 报告者附件 `loader.log` 原始字节（CRLF，670 行） | 76,573 | `982755668e7872564c2e0960590eabe60d436b6d70044437a7380124714a1d65` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/538>
附件：`loader.log`（原始字节，76,573 B，CRLF；报告者公开附件，归档时原样保存）。
