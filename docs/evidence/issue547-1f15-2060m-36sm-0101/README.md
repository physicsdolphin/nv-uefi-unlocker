# Issue #547 — RTX 2060 Mobile（TU106 `10de:1f15`）+ rc7 `all-off`：30→36 SM / 2304 CUDA（2027-01-01）

来源：[Issue #547](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/547)（报告者 `ingenieurit92`，2027-01-01T04:27:48Z 提交；labels `report`；归档 2027-01-01，0 条评论，1 个 `loader.log` 附件 + 4 张图片）

## 结论先行

- **成功报告（EFI `loader.log` 读回 + 系统内 GPU-Z）**：NVIDIA GeForce RTX 2060（TU106 `10de:1f15`，移动版；正文平台列 ASUS FA506IV、Ryzen 7 4800H、Win11 Pro 26H2、驱动 617.14 / GSP 615.78.02、Secure Boot Disabled、GSP firmware enabled）用官方 **v2.3.0-rc7**（loader.log built 2026-12-30 17:47:17 +08:00）USB，`tx.ini`：`i_know_what_i_am_doing=5`、`gpc_unlock=all-off`、`tpc_unlock=all-off`、`chain_target=\EFI\Microsoft\Boot\bootmgfw.efi`。
- **EFI 读回**：loader 识别 `10de:1f15` @ `0000:01:00.0`，early validation 判为 TU106（`PMC_BOOT_0=0x166000a1`，die `0x166`；注：初始 sample 窗口读到 `0xffffffff [NO_DECODE]`，后续窗口读回正常）；满 die 3 GPC × 6 TPC = 18 TPC / 36 SM。`TPC-EDIT` 读回原厂 `STATUS=[0x1,0x1,0x1]`、`OPT=[0x1,0x1,0x1]`、`DEFECTIVE=DISABLE_CP=[0x0,0x0,0x0]`（每个 GPC 的 TPC0 各 1 个健康 OFF，0 DEF）；GPC 层 `DISABLE/CP/DEF/CTRL` 全 0（`gpc_unlock` 无整 GPC 可解），`resolved_unlock=[0x1,0x1,0x1]`，**active TPC 15→18、SM 30→36**（`STATUS` 后全 0）。
- **门态/交接**：SS0=`0x88888888`、SS1=`0x8`、默认 Quadro `0x409654=0x03900888`（`READOUT_0 0x2f3→0x3c0`）；`EN_SW_OVERRIDE=1`；8 个 PLM 门（FEAT/DEBUGCTRL/XVE_B/XP3G0/FLOORSWEEP/PMGR）保持 open；Turing FEAT PLM 不随 FLR，FLR skipped；canary intact；BME 恢复、DMA 释放、`FINAL: transaction complete`。
- **系统内**：Windows 正常启动；GPU-Z 截图前后对比 **1920→2304 CUDA cores / 30→36 SM / 240→288 Tensor cores / 120→144 TMUs**（ROPs 48 不变）；无性能对比、无 `ssdiag` / in-OS 寄存器读回。
- **限制**：无 PCI SUBSYS/VBIOS 记录、无 PROM hash（`IDENTITY: PROM not measured`）；正文 `PMC_BOOT_0` 初次读取为 all-ones 但后续 early validation 读回 `0x166000a1`，以读回为准；无 `ssdiag`、无 `%smid`/计算校验、无长稳/S3/S4/游戏/性能；4 张图片未镜像；`gpc_unlock=all-off` 在本卡无整 GPC 禁用对象，实际由 `tpc_unlock=all-off` 回收 3 个健康 OFF。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `ingenieurit92` |
| Issue | [#547](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/547)（2027-01-01T04:27:48Z；labels `report`；0 评论；1 `loader.log` + 4 图） |
| GPU | NVIDIA GeForce RTX 2060 Mobile，TU106 `10de:1f15`（BDF `01:00.0`，`PMC_BOOT_0=0x166000a1` early validation；SUBSYS/VBIOS 未记录） |
| 平台/系统 | 正文列 ASUS FA506IV（实为笔记本型号）、AMD Ryzen 7 4800H with Radeon Graphics；Windows 11 Pro 26H2；NVIDIA 617.14，GSP 615.78.02，GSP firmware enabled；Secure Boot Disabled |
| 工具 | 官方 `nv-uefi-unlocker v2.3.0-rc7`（loader.log built 2026-12-30 17:47:17 +08:00），USB；`tx.ini`：`i_know_what_i_am_doing=5`、`gpc_unlock=all-off`、`tpc_unlock=all-off`、`chain_target=\EFI\Microsoft\Boot\bootmgfw.efi` |
| 结果 | EFI：3 个健康 OFF（GPC0/1/2.TPC0）回收，15→18 TPC / 30→36 SM；SS/Quadro/PLM/canary/BME 全绿；OS：GPU-Z 2304 CUDA / 36 SM / 288 Tensor / 144 TMU；无 ssdiag/性能 |

## 判读与限制

1. **身份字段不全**：正文只有 `10de:1f15` 与平台列表，未给 SUBSYS、VBIOS、机器序列；`loader.log` 早期 `SAMPLE PMC_BOOT_0` 读到 `0xffffffff [NO_DECODE]`，随后 TX early validation 读到 `0x166000a1` 并识别 TU106，且 `NV_PROM` 前 64 KiB 为全 1（`IDENTITY: PROM not measured`），无 ROM/PROM hash 钉定；因此按“RTX 2060 Mobile TU106 `10de:1f15`，ASUS FA506IV / 4800H”归档，具体 SKU/子系统待补。
2. **切口分类来自 loader.log**：原厂 `STATUS=OPT=[0x1,0x1,0x1]`、`DEFECTIVE=DISABLE_CP=[0x0,0x0,0x0]`，即 3 个健康 OFF（三个 GPC 各 TPC0），无整 GPC 禁用、无 DEF/RECONF；`gpc_unlock=all-off` 无对象，实际由 `tpc_unlock=all-off` 完成 15→18 TPC / 30→36 SM。`GR-TOPO=0x6030003` / `RING_ENUM_GPC=3` 保持 3 GPC。
3. **系统内证据仅 GPU-Z 截图**：正文四张图片（前后 GPU-Z 与另两张）未镜像归档；无 `ssdiag`、无 in-OS 寄存器读回、无 CUDA `%smid`/计算校验，无法独立复核寄存器态；也没有性能、长稳、S3/S4 或游戏数据。
4. **已知同 SKU 背景**：#467 记录 `10de:1f15`（Legion R7000P2020H，621.47 LEGACY）TPC-EDIT EFI 全绿但全开/逐个单开 TPC 触发 `0x116 VIDEO_TDR_FAILURE`；本机（ASUS FA506IV，617.14/GSP 615.78.02）在同一默认流程下 30→36 SM 且 Windows 正常，补充了同 ID 的另一平台成功样本，但单卡单 boot、无长稳，不能替代 #467 的失败背景。
5. **初次 sample 全 1 的噪声**：loader.log 初始 sample 窗口读到全 `0xffffffff` 属读取窗口/时序现象，不是身份结论；后续早期验证与 flash 操作正常完成，归档保留原样并标注。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-547-body.md`](issue-547-body.md) | Issue #547 正文快照（UTF-8，LF） | 2,075 | `35cb5724766d77038bbca99bba0b2e6127a17940c416d4c9088340e334b92815` |
| [`loader.log`](loader.log) | 报告者附件 `loader.log` 原始字节（CRLF，630 行） | 71,895 | `6d889d44805111226e4da073aa3aca4feba8a899826dcf98eb8fde83976c3215` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/547>
附件：`loader.log`（原始字节，71,895 B，CRLF，630 行；报告者公开附件）。4 张图片为 GitHub 附件，未镜像。
