# Issue #582 — Tesla T10 16GB（TU102GL `10de:1e37`）Ubuntu 只读体检：出厂全速 Tensor、16 GiB ReBAR、56/72 SM（1 健康 OFF + GPC1 整组 DEF + GPC2.TPC2 DEF）（2027-01-01）

来源：[Issue #582](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/582)（报告者 `LyceumHewun`，2027-01-01T14:40:53Z 提交；labels `documentation`、`report`、`TU10X`、`desktop`；0 条评论；0 个附件）

## 结论先行

- **纯只读样本（非解锁成功报告）**：**NVIDIA Tesla T10 16GB（TU102GL，`10de:1e37` rev a1，SUBSYS `137010DE`，BDF `07:00.0`，3D controller `DISPLAY_DISABLE=1`，VBIOS `90.02.41.00.01`）**；Ryzen 5 2600 / Gigabyte B450M DS3H-CF（BIOS F4）/ 16 GB；Ubuntu 22.04.5 LTS（kernel `5.15.0-217-generic`）/ NVIDIA Open 580.178.04 GSP；UEFI、Secure Boot OFF、ReBAR 已开（BAR1 16384 MiB，`size_idx=14/14`），LnkCap Gen3 x16（空闲 LnkSta Gen1 x16）。
- **工具**：仅运行官方 `v2.3.0-rc7` 发布页独立附件 `diag-unlock.py`（SHA-256 `812145cb…cf5d83`，未修改）；无 EFI loader/TX、无任何写入、无 VBIOS 修改。命令：`diag-unlock.py --inventory`、`sudo diag-unlock.py --bdf 07:00.0`。
- **只读结果**：**Tensor 出厂即全速**：`READOUT 0x00409668=0x00000000 [full speed]`，`SM_SPEED_SELECT_*` 全部 `0x00000000`，`GEN3_SPEED_DISABLE=0`；`FEAT`：`PLM 0x409650=0xffffff8f`（closed stock）、`SS0 0x409664=0x00011000`、`SS1 0x40966c=0x00000001`。
- **拓扑**：满 die 6 GPC × 6 TPC × 2 SM = 36 TPC / 72 SM；活跃 **28/36 TPC = 56/72 SM（5/6 GPC，`STAT_GPC=0x2`）**：
  - `GPC0.TPC0`：健康 `[OFF]`（`OPT=0x01`，`DEF=0`，`CP=0`；唯一 fuse/OFF）。
  - `GPC2.TPC2`：`[DEF]`（`DEF=0x4`，`CP=0x4`）。
  - `GPC1` 整组禁用：`STATUS=OPT=0x3f`、`OPT_GPC_DISABLE=0x2`、`OPT_GPC_DEFECTIVE=0x2`、`TPC_GPC1_DEFECTIVE=0x3f`，但探针副本 **`TPC_GPC1_DISABLE_CP=0x22`**（仅 TPC1 与 TPC5 置位，TPC0/2/3/4 为 0）——报告者明确标注此不一致，未解释。
  - `cuts: 1 fuse/OFF, 0 RECONF, 7 protected defect DEF`；`VERDICT: not unlocked`、`CANARY: cleared + SS gone`（匿名/出厂未解锁状态的预期）。
- **ReBAR/PCIe**：`[PASS] ReBAR: BAR1 base=0x1800000000 aperture=16384 MiB live_idx=14 (0xbc0=0x00000e01 cap_idx=14/14)`；`LnkCap max Gen3 x16`；目标卡无显示输出（3D controller）。
- **限制**：纯只读、无写入/无 EFI 解锁测试；单卡单样本；16 GB 显存由 BAR1/型号推断，改卡状态未知；GPC1 `DISABLE_CP=0x22` 与整组 `DEFECTIVE=0x3f` 不一致未验证；无性能/长稳；`[FAIL] TPC reverse shadow` 与 `VERDICT not unlocked` 是未解锁态预期的只读判定。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `LyceumHewun` |
| Issue | [#582](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/582)（2027-01-01T14:40:53Z；labels `documentation`/`report`/`TU10X`/`desktop`；0 评论；0 附件） |
| GPU | Tesla T10 16GB，TU102GL `10de:1e37` rev a1，SUBSYS `137010DE`，BDF `07:00.0`，VBIOS `90.02.41.00.01`，3D controller，无显示输出 |
| 平台/系统 | AMD Ryzen 5 2600 / Gigabyte B450M DS3H-CF（BIOS F4）/ 16 GB；Ubuntu 22.04.5 LTS，kernel 5.15.0-217，NVIDIA Open 580.178.04 GSP；UEFI，SB off，ReBAR on 16 GiB |
| 工具 | 官方 `v2.3.0-rc7` `diag-unlock.py`（SHA-256 `812145cb…cf5d83`），仅只读命令，无 EFI/TX |
| 结果 | 出厂 Tensor 全速；28/36 TPC = 56/72 SM；GPC0.TPC0 健康 OFF、GPC2.TPC2 DEF、GPC1 整组 DEF（但 DISABLE_CP=0x22）；ReBAR 16 GiB Gen3 x16 |

## 读回与判读

1. **身份与工具**：`diag-unlock.py` SHA-256 与官方 rc7 一致，命令仅 `--inventory`/`--bdf`；正文声明未运行 EFI/TX、未写寄存器/VBIOS。适合作为 `1e37` 平台的首份个体只读寄存器归档（兼容表原只有族级 🟢）。
2. **Tensor 出厂全速**：`READOUT_1=0` 且 `SM_SPEED_SELECT_*` 全 0，说明 Tesla T10 工作站在本样本无 Tensor 半速钳制；`VERDICT not unlocked` 与 `CANARY cleared` 是未解锁匿名启动的预期，不代表故障。
3. **TPC/GPC 切口**：28/36 TPC；GPC0.TPC0 是唯一健康 fuse/OFF（`OPT=1`，`DEF=CP=0`），GPC2.TPC2 与 GPC1 整组为保护缺陷 DEF。GPC1 整组 `DEFECTIVE=0x3f` 但副本 `DISABLE_CP=0x22` 的矛盾需后续用写路径/官方文档核对；本只读样本不能判断是否能或应否回收整组 GPC，也不能把 `1 fuse/OFF` 当作可安全解锁候选。
4. **ReBAR/PCIe**：16 GiB BAR1、Gen3 x16 与工作站卡预期一致；`GEN3_SPEED_DISABLE=0` 无 Gen3 限制。无 EFI/写入测试，故仅归档为只读体检，无活跃后续问题。

原始链接：<https://github.com/physicsdolphin/nv-uefi-unlocker/issues/582>

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`README.md`](README.md) | 本归档说明 | — | 见 `SHA256SUMS.txt` |
| [`issue-582-body.md`](issue-582-body.md) | Issue #582 正文快照（UTF-8，LF，含完整脱敏只读 diag 输出） | 61,880 | `1d035b5c33b37197d0a75d5bf64f6af06a2353df97b07e1658f4f230c2566ddd` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件（含 README）SHA-256 清单 | — | — |
