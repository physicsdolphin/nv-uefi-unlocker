# Issue #482 — RTX 3060 12 GB（GA104 `10de:2487`）请求登记 GA104 TPC-EDIT die map：14/24 TPC、两个整 GPC 关闭 + 两个健康 OPT cut（2026-12-31）

来源：[Issue #482](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/482)（报告者 `lexira1n`，2026-12-31T04:55:30Z 提交；归档 2026-12-31，无评论）

## 结论先行

- **只读请求，不是解锁报告**：NVIDIA GeForce RTX 3060 12 GB，GA104 `10de:2487`（SUBSYS `397D1462`，BDF `01:00.0`，VBIOS `94.04.71.40.09`，`PMC_BOOT_0=0xb74000a1`，die `0xb74`，6 GPC × 4 TPC × 2 SM = 24 TPC / 48 SM）；i5-13400F / Gigabyte B660M GAMING X DDR4（BIOS F36，2026-09-29）/ 32 GB；Win11 26H2 `26300.10251` + 驱动 621.47 LEGACY；SB OFF，HVCI ON；RTD3 默认 absent；`ssdiag 0.9.14 --select 2487` stock 只读，无 loader 事务（`CANARY cleared`、`VERDICT [ampere]: NOT_UNLOCKED`）。
- **基线拓扑**：**14/24 TPC = 28/48 SM**（896 CUDA 等价于 28 SM）。`GPC0`/`GPC1` 两个整 GPC 关闭（`STATUS_OPT_GPC=0x00000043`，`OPT_GPC_DISABLE=0x00000003`，`OPT_GPC_DEFECTIVE=0`），`GPC2`/`GPC3` 各有一个健康 OPT cut `TPC0`，`GPC4`/`GPC5` 全开；所有 `DEFECTIVE/DISABLE_CP/RECONF/OVR=0`，`0` 保护缺陷位。`GR_UNIT_TPC sum=14`、`STATUS_OPT_TPC_GPC active=14/24` MATCH。
- **30 系当前基本情况（回复中已说明）**：
  1. **常规支持路径**：Ampere GA10x 全系走 `ga102` 资产家族，SS0/SS1 速率/Tensor 解锁、Quadro override、ReBAR（平台支持时）成熟可用；这些不增加 SM 数量。
  2. **TPC/GPC SM 解锁尚无法打穿**：GA10x 实验性 host TPC 阶段只接受显式 `tpc_unlock`/`tpc_lock`（`auto`/`gpc_unlock` 仍零写拒绝），且需要自建六写/多写 payload 尝试清 `SECURE_FUSE_RESENSE_DISABLE (0x821058)` 与目标 `OPT_TPC_GPCx_DISABLE`。本卡读回 `0x821058=1`、DSOV=1、`0x820760+4g = 0x0f/0x0f/0x01/0x01/0x00/0x00`，与此前 GA102/GA104 多轮完全同型（#169、#404、#470、#421）。
  3. **已归档的硅片结论**：6/27/59 写 payload（含 13/13 PLM 门全开）均未把 `0x821058` 清 0；`CMD_SENSE_CTRL`/OVR/DEBUGCTRL 在 `0x821058=1` 下为 no-op、直接写 OPT shadow 被丢弃，loader 在 `ResenseBlocked` 处零 host sense/零目标写退出，active TPC 不变，unwind 后 SS/Quadro 存活（#404 主报告与 GA104 `2484` 三轮；#169 GA102/GA104 探针；#470/#421 复现）。这是硬件/OTP 面拒绝 OPT re-sense，不是再补一个 PLM 门就能解决。
- **本轮代码调整（允许尝试，但不承诺打穿）**：
  - `GA10X_TPC_LAYOUTS` 已从 GA102-only 扩展到消费级 GA10x 五 die：GA102 `0xB72` 7×6、GA103 `0xB73` 6×5、**GA104 `0xB74` 6×4**、GA106 `0xB76` 3×5、GA107 `0xB77` 2×5（共用 GA10x GPC0..6 DEF/CP 表；GA100 `0xB70` 仍不在支持路径）。
  - 显式 `tpc_unlock`/`tpc_lock` 现在可以在 `2487` 上进入既有 fail-closed 探针路径并产生归档 `loader.log`；`tpc_unlock=all-off`/`gpc_unlock` 在 GA10x 仍会被零写拒绝，整 GPC 层实验尚未开放。
  - 本卡使用 GA104 映射后，在 stock `0x821058=1` 下的预期结局仍是 `ResenseBlocked`（零 host sense/零目标写、active 14→14 TPC、SS/Quadro 不受影响）；要真正回收 8 个整 GPC TPC + 2 个 OPT TPC，仍需先解决 `0x821058`/DSOV 硬件门，当前无已知软件路径。
  - 六写 GA102 payload 的偏移在 GA104 上均存在且初值同型（`0x823804/0x8200d8/0x8200d0/0x8200e0=0xffffff8f`、`0x821058=1`、`0x820760=0xf`），因此归入 `ga102` 资产家族的实验载荷可同路径尝试；但 `2487` 的 `GPC0/GPC1` 整 GPC 关闭需要 `gpc_unlock` 层，本轮只登记 die map / 允许显式 TPC probe，不开放 GA10x GPC 层。
- **边界**：单卡单次只读采样；`DEF/CP/RECONF=0` 不是无缺陷证明；`8` 个整 GPC 内 TPC 与 `2` 个 OPT cut 都不能据此视为可回收；无 EFI `loader.log`、无性能/稳定性/Windows 验收；GA104 映射后的真机尝试待报告者回传。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `lexira1n` |
| Issue | [#482](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/482)（open；labels: documentation, report, request, ampere, desktop） |
| GPU | GeForce RTX 3060 12 GB，GA104 `10de:2487`，SUBSYS `397D1462`，BDF `01:00.0`，VBIOS `94.04.71.40.09`，`PMC_BOOT_0=0xb74000a1`，die `0xb74` |
| 平台 | i5-13400F / Gigabyte B660M GAMING X DDR4（BIOS F36，2026-09-29）/ 32 GB |
| 系统/驱动 | Win11 26H2 `26300.10251`，NVIDIA 621.47（`32.0.16.2147` LEGACY，`EnableGpuFirmware` unset），SB OFF，HVCI ON，RTD3 absent |
| 工具 | `ssdiag v0.9.14`（`--select 2487`，只读；无 loader 事务） |
| 切位 | `GPC0`/`GPC1` 整组关闭；`GPC2.TPC0`、`GPC3.TPC0` 健康 OPT cut；`GPC4`/`GPC5` 全开；14/24 TPC = 28/48 SM |

## 关键寄存器读回（stock）

- `STATUS_OPT_GPC 0x820c1c = 0x00000043`（`disabled_mask=0x3`，`active_mask=0x3c`，active GPC 4/6）。
- `OPT_GPC_DISABLE 0x820350 = 0x00000003`；`OPT_GPC_DEFECTIVE 0x8205c4 = 0`；`GPC_DISABLE_CP 0x82022c = 0`。
- 每 GPC `STATUS = 0x3f 0x3f 0x31 0x31 0x30 0x30`；`OPT = 0x0f 0x0f 0x01 0x01 0x00 0x00`；`CTRL/DEFECTIVE/DISABLE_CP/RECONF/OVR = 0`。
- `TPC_DIS 0x820760+4g = 0x0f 0x0f 0x01 0x01 0x00 0x00`（GPC6 读 `badf`）；`PES_GPC 0x820dbc+4g = 0x07 0x07 0x04 0x04 0x04 0x04`；`GR_UNIT_TPC sum=14`。
- `SECURE_FUSE_RESENSE_DIS 0x821058 = 0x00000001`；DSOV bit0 (`0x820084`) = 1；`FUSECTRL 0x820000 = 0xe0040000`（IDLE/CMD=0）；`EN_SW_OVERRIDE 0x820040 = 1`；`OPT_FEATURE_FUSES_OVERRIDE_DISABLE 0x8203f0 = 0`。
- `FUSEWDATA_PLM 0x8200f4 = 0xffffff8f`；`FUSECTRL_PLM 0x8200f8 = 0xffffffff`；`FUSEOPT_PLM 0x8200fc = 0xffffffff`；`FEAT_PLM 0x823804 = 0xffffff8f`。
- `SS0 0x82381c = 0x27520141`；`SS1 0x823820 = 0x00000005`；`READOUT_1 0x823818 = 0x00400080`；FEAT sweep 其余读回 `0x823808=0x01100282`、`0x82380c=0x00888888`、`0x823810=0x002aaaaa`、`0x823814=0x00000233`。

## 代码与文档变更

- `loader/src/cmp_fuse_core.rs`：`GA10X_TPC_LAYOUTS` 扩展为 GA102/GA103/GA104/GA106/GA107 五 die；错误/拒绝提示与 `ResenseBlocked`/`ResenseNoEffect` checkpoint 改为 GA10x 通用措辞（不再写死 GA102）；增加 GA104 几何与地址映射测试。
- `loader/src/cmp_fuse_host.rs`：`GA10X-RESENSE` 日志条件改按 GA10x bank 判定，覆盖全部五 die；unknown-die 支持列表更新。
- `sim/tests/cmp_fuse.rs`：新增五 die 几何/寄存器地址断言、GA104 显式 TPC 请求 `ResenseBlocked` 零写测试；支持矩阵覆盖 GA102/103/104/106/107 显式模式。
- `docs/tx-ini.md`、`docs/compatibility{,.en}.md`、`docs/community-reports{,.en}.md`：记录 GA10x die map 扩围与预期失败边界。

## 文件与哈希

| 文件 | 内容 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| [`issue-482-body.md`](issue-482-body.md) | Issue 正文原始快照（9,367 B；含报告者自述 LLM 辅助披露） | 9,367 | `84aa54bcad56e4dca74b1453d526f3c09e4520c4712206a05c75fc526880a5c2` |
| [`GA104.txt`](GA104.txt) | 报告者附件：`ssdiag --select 2487` 完整只读 dump（708 行，CRLF 原始字节） | 57,733 | `ebf931bc600fd24354c305a82bbdff7d249ba1a30ec81f41690793cc6a310d15` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单 | — | — |

原始附件链接：[GA104.txt](https://github.com/user-attachments/files/37040030/GA104.txt)。

## 关联

- GA102/GA104 OPT-cut 硬件门闭证：[issue404-ga10x-resense-blocked-1229](../issue404-ga10x-resense-blocked-1229/README.md)
- GA104 die 未映射旧报告：[issue400-249d-tpc-die-unknown-1229](../issue400-249d-tpc-die-unknown-1229/README.md)
- GA102 2206/2216 多写复现：[issue470-2206-ga102-resense-blocked-1230](../issue470-2206-ga102-resense-blocked-1230/README.md)、[issue421-2216-ga102-quadro-resense-1230](../issue421-2216-ga102-quadro-resense-1230/README.md)
- GA107 只读 TPC 矩阵：[issue383-25a2-ga107-unlock-tpc-1229](../issue383-25a2-ga107-unlock-tpc-1229/README.md)
