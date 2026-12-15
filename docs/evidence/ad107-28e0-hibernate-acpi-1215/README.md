# G614JV（AD107 10de:28e0）混合模式休眠恢复：ACPI patch + 解锁保留（v2.2.3-acpi.5，2026-12-15）

机器 = **ASUS ROG Strix G614JV**（i7-13650HX + UHD 770 + RTX 4060 Laptop @
`01:00.0`，`10de:28e0`，AD107，**混合模式**；身份钉死见
[ad107-28e0](../ad107-28e0/README.md)）。该机是已知"休眠恢复掉解锁"模态
（混合模式 D3/GC6 断轨，同 #331 机制面）。本轮 = 首次热 patch（初见即
scan→patch 两步引导）。

**业主判读（2026-12-15 14:32，原文）**：

> 重启后生效了：重启第一次成功解锁（这是ASUS混合模式固定行为，不构成证据）
> ——休眠——acpi patch+解锁系统内保留（构成成功证据，原来混合模式是不保留）。

即：

- **成功判据 = 休眠恢复后 ACPI patch 与解锁在系统内保留**（此前该机混合模式
  休眠恢复必掉解锁）；
- 单次引导的解锁成功本身不构成证据（ASUS 混合模式首次解锁固定行为）；
- 过程：`powercfg /h off` + `/h on` 清旧 hiberfile → 重启 → U 盘引导（解锁 +
  patch FINAL 2/2）→ 从 patched 会话休眠（S4）→ U 盘引导 resume（loader 重放
  解锁 + patch 新固件表，随后 winresume 恢复 patched 内存映像）→ 系统内
  patch + 解锁保留。

## 1. scan 档（`acpi-scan.txt`，10185 B，只读）

报告 19 张 DSDT/SSDT、GPU `0:01:00.0 10de:28e0`、2 候选 + 75 notes
（60 rule-a + 15 rule-b）：

```
CAND rule=a table 6 method _OFF parent PXP_ pick 8 body 0x74fe..0x7663 path \Scope:\_SB_.PC00.PEG1.PowerRes:PXP_ ev=GC6I,DL23,POFF
CAND rule=c table 17 method GC6I pick 1 body 0x5ce1..0x5d66 path \Scope:\_SB_.PC00.PEG1.PEGP ev=GC6I,DL23
```

- 靶点表 = `RplSBTbt`（42471 B，`sha256 576abcdef2…`）与 `Opt2Tabl`（31029 B，
  `sha256 5fa43c08…`）；方法体窗为半开区间（357 B / 133 B）。
- 报告字节数 10185 = 引导日志 `ACPI-SCAN: report written, \acpi-scan.txt
  (10185 bytes)` 逐字节一致（[acpi-scan.txt](acpi-scan.txt) 由业主消息中
  粘贴的完整报告文本重建，sha256 `c75620e29acf7beab1d02a03bea8f486ddbcbffc513b1e2783d4e0ed3d3e91a8`）。
- 关联规则：`CAND … table N` 字段（v2.2.3-acpi.5 起，boot-1 redo 修复后）。
- 其余 75 notes：其余 PEG/RP 端口 PXP_/PXP5 非 GPU 锚定拒收、VMD 下 NVPR
  （RP01..RP28 + PEG0..3 + PRT0..7）拒收、USBC/PXTC/PTPL/PAUD/PDPG/BTRT/WRST
  拒收，以及 rule-b 一簇（CPRA/L23D/DL23/PRES/HPME/HPEV/PAHC/PNVM/ISGX/
  RD3C/PPS0/PPS3/GPPR/GPRS/PINI）无断轨签名/多锚歧义拒收。

## 2. patch 轮（[tx-acpi-patch.txt](tx-acpi-patch.txt)，464 B）

`acpi_patch_gen.py --from-scan` 机械生成（v2 定位形态，无硬编码偏移）：

```
mode patch
table SSDT RplSBTbt
sha256 576abcdef2f8e9e532e3ea0ea5f6c8abceae09421e201bd755ab21568c1c58f0
edit method _OFF parent PXP_ pick 8
table SSDT Opt2Tabl
sha256 5fa43c08782975c25383d9f101ed33ce72a5e1e5f4734963e923e5a93ad7d85f
edit method GC6I pick 1
```

两次引导日志（145ms 与 207ms）均 **PASS 读回**：

```
ACPI-PATCH: 2 descriptor(s) parsed, 2 edit(s) total
ACPI-PATCH: 19 candidate DSDT/SSDT table(s) walked
ACPI-PATCH:   locator edit 0: method _OFF in PR PXP_ pick 8 -> body 0x74fe..0x7663 (357 bytes)
ACPI-PATCH:   edit @0x74fe: a0 09 93 50 53 54 41 00.. -> a4 00 a3 a3 a3 a3 a3 a3.., read-back ok
ACPI-PATCH: PASS SSDT/RplSBTbt sha256 576abcdef2f8..->e850edbfb4bc.., 1 edit(s), verified by read-back
ACPI-PATCH:   locator edit 0: method GC6I pick 1 -> body 0x5ce1..0x5d66 (133 bytes)
ACPI-PATCH:   edit @0x5ce1: 70 0d 3c 3c 3c 20 47 43.. -> a4 00 a3 a3 a3 a3 a3 a3.., read-back ok
ACPI-PATCH: PASS SSDT/Opt2Tabl sha256 5fa43c087829..->6c74278d11ec.., 1 edit(s), verified by read-back
ACPI-PATCH: FINAL 2/2 table(s) patched and verified by read-back
```

同引导 AD107 解锁事务照常（`SELECTOR RESULT: SS0=0x88888888 SS1=0x8` →
FLR → `POST-FLR: verified (selectors survive AON)`），随后
`LoadImage`/`StartImage` 链入 bootmgfw。

## 3. 日志（两份均完整 boot 段，单次引导）

| 文件 | 来源 | 起始 | 关键读值 |
|---|---|---|---|
| [loader-boot-145ms.log](loader-boot-145ms.log) | 14:22 附件（业主提问消息同附的引导日志）提取（140ms→1494ms） | `SS0=0x15150071 SS1=0x4` → 写入 `0x88888888/0x8` | POST-BOOT `FEAT_PLM=0xffffffff`、`FINAL 2/2`、StartImage 1494ms |
| [loader-boot-207ms.log](loader-boot-207ms.log) | 14:32 成功消息附件（逐字节同 `raw/…143252…txt`） | `SS0=0x17352071 SS1=0x4` → 写入 `0x88888888/0x8` | POST-BOOT `FEAT_PLM=0xffffffff`、`FINAL 2/2`、StartImage 1840ms |

两次引导均 `ACPI-PATCH: 2 descriptor(s) parsed`、19 表走读、双靶 locator
解析到与 scan 报告完全相同的方法体窗、hash 钉命中、写后读回 PASS。

## 4. 原始文件（存档说明）

- `raw/pasted-text-20261215-142251-8d94099a.txt`（54327 B，sha256
  `9d9168b7979ed6baba51fc57ca1f9b48b472269f181d76a5fe4481178e361e5c`）：
  业主 14:22 粘贴原文**逐字节存档**——内含描述符全文、上一轮引导日志
  （140ms→1494ms，即 `loader-boot-145ms.log` 的来源；首行 `log file …` 前
  有上一段粘贴的拼接残片，提取时从日志首行切起）、scan 轮日志残段
  （1479ms–1515ms，含 `ACPI-SCAN: REPORT NOTE …`、`report written 10185
  bytes`、`CAND …`、CHAIN 段；即 `loader-scan-boot-fragment.log` 的来源）、
  以及被截断的扫描报告文本头（至 SocCmn 行）。
- `raw/pasted-text-20261215-143252-9df38897.txt`（36258 B，sha256
  `cdc80d91fb01099cb798ec56161b36b1715b394638d2df5f21380f2413c1b8f2`）：
  业主 14:32 成功消息附件**逐字节存档** = 完整引导日志（CRLF，末行 `t`
  为粘贴换行残字，不是日志内容）。
- `acpi-scan.txt`（10185 B）：由业主消息中粘贴的完整报告文本重建，与
  EFI 写盘字节数一致；完整 99 行（3 头 + 19 TABLE + 2 CAND + 75 NOTE）。
- `tx-acpi-patch.txt`（464 B）：上盘描述符（与 14:22 附件开头 10 行逐字
  一致）。
- `loader-scan-boot-fragment.log`：14:22 附件里 scan 轮日志残段提取
  （REPORT NOTE 69 行 + report written + CAND 摘要 + CHAIN 段）。

## 5. 机制与边界

- S4 恢复：固件 POST 重建未打补丁的新 ACPI 表 → U 盘 loader 重放解锁 + patch
  新表 → `winresume` 恢复休眠映像（`acpi.sys` 命名空间来自 hiberfile）。
  因此保留成立的前提是 **hiberfile 由 patched 会话建立**（本轮按
  `powercfg /h off/on` + 重启后冷启动会话休眠执行）。
- 补丁形态：方法体 `a4 00`（Return 0）+ `a3`（NoOp）等长填充——`PXP_._OFF`
  与 `GC6I` 断轨序列被 no-op，D3/GC6 断轨调用不再生效；易失、每引导重放。
- 边界：单台 G614JV、单轮、业主在场判读（"系统内保留"为业主观察；loader 侧
  证据为 logs + scan report + descriptor）；`RplSBTbt` 的 `_OFF` 原始体
  `a0 09 93 50 53 54 41 00…` 与 `Opt2Tabl` 的 `GC6I` 原始体
  `70 0d 3c 3c 3c 20 47 43…` 已被 no-op；表 hash 钉与读回为本仓纪律要求。
