# Issue #569 — Gigabyte GTX 1650 Windforce OC（TU106-A1 `1F0A`）声称 14→36 SM / 896→2304 CUDA：仅 GPU-Z 截图，缺 loader.log/ssdiag（2027-01-01）

来源：[Issue #569](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/569)（报告者 `Blazzin0`，2027-01-01T12:31:56Z 提交；labels `documentation`、`report`、`TU10X`、`desktop`；0 条评论；1 张截图）

## 结论先行

- **成功报告（证据较弱：仅 GPU-Z 截图 + 正文自述，无原始日志）**：**Gigabyte GTX 1650 Windforce OC 4G GDDR6，TU106-A1，`10DE:1F0A`，subvendor `1458:4126`，VBIOS `90.06.6F.00.6F`**；i5-12400F / ASUS 主板（型号未填）/ Windows 11 / NVIDIA 621.47（`EnableGpuFirmware=1`），单 dGPU；UEFI FAT32 U 盘自动启动，Secure Boot OFF、CSM off、ReBAR disabled。
- **配置**：官方 **v2.3.0-rc7**；`tx.ini` 含 `relock = true`、`chain_boot = 0005`、`chain_part_guid = 8a3ee353-c94f-b847-9dda-d4c12f6b0767`。报告者称 EFI 自动执行且无报错，随后自动链回 Windows 11；但 USB 盘符隐藏后未保存 EFI 寄存器读回日志，`ssdiag` 未运行。
- **声称结果**：GPU-Z 读回 **2304 Unified Shaders（约 896→2304）、144 TMUs（56→144）、288 Tensor、36 RT cores**（从 14 SM 声称到 36 SM 满 die）；TechPowerUp GPU-Z Validation ID `my9f`；报告稳定负载约 85.4 W / 1815 MHz / ~937–950 mV / +500 MHz 显存 / 53°C，无 Code 12/43。截图见 `gpu-z.png`。
- **判读**：TU106 GTX 1650 `1f0a` 14→36 SM 在既有 #449 路径上有先例，但本报告**没有 loader.log、没有 ssdiag、没有 TPC 矩阵/切口读回**，无法确认是全部健康 OPT/RECONF 回收还是显示/驱动误读；建议保留为“待补原始日志验证”的成功分享，`#569` 暂不关闭，等待报告者补 `loader.log` 与 `ssdiag --select 1f0a`（或解锁态 TPC 读回）。
- **限制**：无 EFI 原始读回、无系统内寄存器/TPC 读回、无 `ssdiag`、无锁定态基线、无性能 A/B、无长稳/S3/S4；GPU-Z validation 为外部链接，归档仅保存正文截图；主板型号缺失。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Blazzin0` |
| Issue | [#569](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/569)（2027-01-01T12:31:56Z；labels `documentation`/`report`/`TU10X`/`desktop`；0 评论；1 截图） |
| GPU | Gigabyte GTX 1650 Windforce OC 4G GDDR6，TU106-A1 `10de:1f0a`，subvendor `1458:4126`，VBIOS `90.06.6f.00.6f`，4 GB，满 die 36 SM |
| 平台/系统 | i5-12400F / ASUS 主板（型号缺失）/ Windows 11 / NVIDIA 621.47（`EnableGpuFirmware=1`）；UEFI，SB off，CSM off，ReBAR disabled |
| 工具 | 官方 `v2.3.0-rc7`；`tx.ini` `relock=true`、`chain_boot=0005`、`chain_part_guid=8a3ee353-c94f-b847-9dda-d4c12f6b0767` |
| 结果（声称） | 896→2304 shaders / 14→36 SM（GPU-Z 截图 + TPU validation `my9f`）；无 loader.log/ssdiag |

## 读回与判读

1. **证据链缺口**：本报告只有正文叙述和一张 GPU-Z 截图；`loader.log` 未保存，`ssdiag` 未运行，无法像 #449/#487/#557 那样核对 `STATUS/OPT/DEF/RECONF` 与 POST-FLR 读回。报告者说明 USB 盘符隐藏后无法取日志，但可重新挂载上传；因此本档按“弱证据成功报告”归档，保留待补数据。
2. **14→36 SM 的合理性**：GTX 1650 TU106 `1f0a` 满 die 为 3 GPC × 6 TPC × 2 SM = 36 SM；既有报告确曾用 TU106 TPC 路径回收全部健康 TPC，#449 为同型号 14→36 SM 先例。但本机是否 0 DEF、是否使用 `relock=true` 与 `tpc_unlock=all-off` 组合成功，必须以原始 TPC 矩阵与 POST-FLR 读回确认；不能仅凭 GPU-Z Shader 数推断。
3. **配置疑点**：`tx.ini` 中出现 `relock = true`、`chain_boot = 0005`、`chain_part_guid = ...`，与常见官方 rc7 模板字段不完全一致，需原始 `loader.log` 才能判断实际生效的解锁/锁定层及链载路径。GPU-Z 2304 shaders 属强指示但非寄存器级证据。
4. **后续**：已在 issue 评论中请求补发 `loader.log`、`ssdiag --select 1f0a` 输出（或完整 TPC 矩阵截图）；收到后可升级为完整归档并关闭。当前 issue 保持打开。

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/569>

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`gpu-z.png`](gpu-z.png) | 正文 GPU-Z 截图（PNG，380×530） | 48,683 | `0c595357be27989471035ac4544a0b816a9b2b7e414bab2256df5a09bace5257` |
| [`issue-569-body.md`](issue-569-body.md) | Issue #569 正文快照（UTF-8，LF） | 3,039 | `8c301a77de8d0b775b73a820132912261d92b2e59f183f5a6356750f23b56b2b` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |
