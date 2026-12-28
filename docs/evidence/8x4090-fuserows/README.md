# 8× RTX 4090（AD102，`10de:2684`）fuserow 提取归档（业主采集，2026-12-28）

原始单机命令：`sudo python3 diag-unlock.py --fuserows > 8x4090.txt`。

环境：Ubuntu 26.04.1 LTS（kernel `7.0.0-56-generic` x86_64）/
2 × Intel Xeon Platinum 8336C（64C/128T）/ 1,031,682 MiB RAM /
G3DE-B PCBA（system AS4110G-D04R-G3，BIOS `G3DE0122` 10/10/2025）/
Secure Boot OFF / NVIDIA UNIX Open Kernel Module `620.85.02`（GSP active）。

8 张同型卡：`10de:2684`（RTX 4090 / AD102，`PMC_BOOT_0=0x192000a1`，
SUBSYS `16F310DE`），BDF 依次为
`9a:00.0`、`9b:00.0`、`9c:00.0`、`9e:00.0`、`cc:00.0`、`ce:00.0`、
`cf:00.0`、`d0:00.0`。

## 归档内容与来源

原始完整输出共 12,556 行，包含 8 卡逐卡只读扫描与 fuserows 段。按要求
**只抽取 fuserow 部分单独留档**：

- [fuserows-8x.txt](fuserows-8x.txt)（7,713 行，LF）
- 每张卡保留原始卡头行 `0000:xx:00.0:`，后接该卡
  `--- FUSE ROW DUMP (WRITE MODE)` 到 `FINGERPRINT` 的完整输出块
  （含 832 条 `FUSEROW`、RIR abort、FUSE DECODE、FINGERPRINT）；
- 全部行内容逐字保留（仅将源 CRLF 统一为 LF）；前面的大段只读扫描未
  收入本目录，下面的扫描上下文仅来自该次原始输出的摘要。

## 共同结果（8 卡全部通过）

- 写门：每卡 `FUSECTRL_PLM 0x008200f8 = 0xffffffff`（bit4=1，
  `PLM_PL0_WE` 开放）、`FUSEWDATA_PLM 0xffffff8f` closed；0.9.8
  `--fuserows` 完成写入路径。
- 行 dump：每卡 `domain: rows 0..831 (IFF_RECORD 0x033f02e3, saved
  FUSEADDR 831) - two passes`；`FUSEROWS OK: both passes complete,
  address restored`；`post-dump FUSECTRL = 0xe0040000 (idle), FUSEADDR
  restored`；`two passes match (832 rows)`。每卡 832 条 `FUSEROW` 完整。
- **RIR 宏读取 abort（8 卡相同，非致命）**：
  `RIR ABORT: FUSEADDR 831 outside the 512-row address cap - controller
  not in the expected state`。行 dump 已完整完成并复原；后续只做行 dump
  可加 `--no-rir`。
  说明：该次采集时 Linux `diag-unlock.py` 的 RIR 预检仍用 GA100 同时 512
  上限（Rust `ssdiag` 早已改为 per-die IFF 域）；2026-12-28 已补齐 Python
  同规则，AD102 的 832 行域（`0x033f02e3`）现在接受 FUSEADDR 831，RIR
  是否实际读到宏仍需实机复采。原始输出保留不改。
- 每卡 fuserow 只写 `FUSEADDR` 行号 + `FUSECTRL CMD_READ`（无编程命令）；
  保存的 `FUSEADDR` 原始值为 `831`（`0x33f`），不是 H100 捕获中的 0。

## 逐卡指纹与结构差异

| BDF | PDI (`0x820344/48`) | `rows_sha256` | `OPT_GPC_DISABLE` | FF records / used run | PRI/RED equal |
|---|---|---|---|---|---|
| `0000:9a:00.0` | `0x111c151fe5402fd9` | `1970c9d468090963f9c4b326500ddd556a763bf981297ebd27cacc36bb2aed5f` | `0x00000010` | 158 / `0x142..0x1df` | 84/119 (35 mismatch) |
| `0000:9b:00.0` | `0xfbd2731b66f75e9f` | `b3f3bddd804a49f5d6c20e9cc5da4f0d046840e5cf90b3c9e5abd908f44c7b67` | `0x00000002` | 171 / `0x142..0x1ec` | 85/119 (34 mismatch) |
| `0000:9c:00.0` | `0x5ede6d5e1420c975` | `36ea478cf5acefb7c1682dba49220a9b7dbc01f68dad1a1416bf2d0de6e4489e` | `0x00000020` | 163 / `0x142..0x1e4` | 84/119 (35 mismatch) |
| `0000:9e:00.0` | `0x41aeaf2c9a6ec986` | `1bead7d71544aed6931729a23ea1752d9379f799ff0aac41dceadcbf04690af0` | `0x00000100` | 159 / `0x142..0x1e0` | 85/119 (34 mismatch) |
| `0000:cc:00.0` | `0x79d8e68a36454812` | `00446065826e8548e70d25d6c828c504c7a2643e8f48dc808e64f6241db7d636` | `0x00000001` | 157 / `0x142..0x1de` | 85/119 (34 mismatch) |
| `0000:ce:00.0` | `0x305ad84f01f1779a` | `421a07818c08e2652f7a4f335e84257a242f607db70583a3e7d26f8bb5a90102` | `0x00000020` | 162 / `0x142..0x1e3` | 85/119 (34 mismatch) |
| `0000:cf:00.0` | `0x2b820dc644af9782` | `784503217fd663b71f7d7c24409b0641451a8eb68a3ec0989bb13d0743720072` | `0x00000001` | 161 / `0x142..0x1e2` | 85/119 (34 mismatch) |
| `0000:d0:00.0` | `0x5a209a1f5bc2d343` | `ca09b641a0f1477e828032dfb1a75b10af911ee5a427f6bfae5d3f612f2c9aad` | `0x00000004` | 164 / `0x142..0x1e5` | 84/119 (35 mismatch) |

- 每卡 `rows_sha256` 覆盖 `scope=full rows=768`（行 0..0x2ff），每卡与
  PDI 一一对应；PDI 与原始扫描的 `PDI (0x820344/48)` 行一致。
- **8 卡行对比**：832 行中 542 行 8 卡完全相同，290 行存在逐卡差异；
  两两差异 238–280 行/832。差异分布：
  - regular `0x000..0x05f`：96 行，36 相同 / 60 变化；
  - FPF `0x060..0x0ee`：143 行，82 相同 / 61 变化；
  - FF `0x0ef..0x2e2`：500 行，331 相同 / 169 变化（变化全部落在
    `0x144..0x1ec`，对应每卡 FF record 数 157..171 与 used run 终点
    `0x1de..0x1ec`；`0x142..0x143` 等其余段 8 卡一致）；
  - IFF `0x2e3..0x33f`：**93 行全部 8 卡逐字一致**（79 nonzero；decode
    均为 42 `WRITE_IMM` + 3 `RMW` + 0 padding + 0 unknown）。
- control row0/1 全部为 `0x24d55e87/0x24d55e87`（PRI/RED copies equal）；
  `row0=1`（fuse0 primary/OPT_ENABLE_FUSE_PROGRAM）、`row1=1`（redundant）。
  `family differential (PKC candidate) 0x05a/0x05b` 全部为 `0/0`。
- decode 的 `PRI/RED` 配对为 84/119 或 85/119 相等（34–35 对不等），
  仍是通用配对假设；raw 832 行均保留。

## 同次扫描的上下文（不在本抽取文件内）

- 8 卡全部为 AD102，`64/72 TPC active = 128/144 SM`；`OPT_GPC_DISABLE`
  因卡而异（见上表，分别为禁用 GPC 槽位掩码）。
- 8 卡全部报告 `[PASS] SS: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008
  READOUT_1=0x00000000`、`VERDICT: UNLOCKED (override values live)`；
  `CANARY` 为 `rewritten to third values - a devinit/BIOS pass ran over the
  pair`（`CANARY_A/B` 每卡不同，`0x00000000/0x0228....`）。
- 扫描时 `FUSE PLM` 均为 `FUSEWDATA=0xffffff8f closed`、
  `FUSECTRL=0xffffffff OPEN`、`FUSEOPT/FUSE_SS=0xffffffff OPEN`。
