# TU106 boot-1 重做：scan 档首次真机验收 + boot 2 配置（v2.2.3-acpi.4，2026-12-15）

父链 bug 修复（acpi.4，`5d5fce5b…`）后的 scan→patch 阶梯第一轮重做。
**scan 臂真机验收通过**：修复后的分类器在同一 9 表集上提出
**恰一个靶**，与 sim 金标、Python 语料、2026-12-13 人工 pin 三方一致。

## 结果（loader.log 第 546–596 行）

```
ACPI-SCAN: 9 candidate DSDT/SSDT table(s) walked
ACPI-SCAN: 1 target(s) proposed, 23 note(s)
ACPI-SCAN: REPORT CAND rule=a method _OFF parent PG00 pick 1
           body 0x5df..0x5f9 path \Scope:\_SB_.PCI0.PEG0.PowerRes:PG00 ev=PGOF
ACPI-SCAN: REPORT NOTE rule-a REFUSE 2/PR PG01._OFF (...PEG1...): not GPU-anchored
ACPI-SCAN: REPORT NOTE rule-a REFUSE 2/PR PG02._OFF (...PEG2...): not GPU-anchored
ACPI-SCAN: report written, \acpi-scan.txt (3546 bytes)
ACPI-SCAN: report copy written, \acpi\scan.txt
```

PG01/PG02 全拒（强锚 `\_SB_.PCI0.PEG0` 来自 DSDT 的 `_ADR == 1<<16`），
23 notes = 20×WRST（DSDT 根口族）+ PG01/PG02 + 1×HPME（rule-b 证据门槛）。
同一引导 SS 解锁事务照常成功（`POST-BOOT FEAT_PLM=0xffffffff
SS0=0x88888888 SS1=0x8`，读回验证），scan 在 TX 相之后、交棒之前运行。

## 文件可见性插曲（重要勘误）

boot-1（12:35）与本次（13:13）的 EFI 写入在**设备上一直都在**：本次引导
preserve_log 把 boot-1 的 log 重命名为 `loader-20261215-1313.log`（62374 B）、
读到了 boot-1 的旧 `\acpi-scan.txt`（3464 B）并 SetInfo 截断重写。Windows
侧（含 diskpart 删号重挂）看不到这些文件的原因是**休眠恢复后卷元数据
陈旧**——宿主自己写的文件（tx.ini）可见，EFI 写的不可见；业主判读：
重启即恢复，或用 DiskGenius 读原始卷。**不是 loader 写入失败**——
文档里此前"报告未活盘"的表述据此更正。

报告本体从 loader.log 的 `ACPI-SCAN: REPORT` 行逐行重建
（[acpi-scan.txt](acpi-scan.txt)，3546 B 与 EFI 写盘字节数一致）——
持久化梯第一级（log）按设计兜住了文件级的不可见。

## boot 2 描述符

[tx-acpi-patch-v2.txt](tx-acpi-patch-v2.txt)：`mode patch` +
`table SSDT PegSsdt` + 全表 sha256（与存档 ssdt-02 逐字节吻合）+
`edit method _OFF parent PG00 pick 1`。表归属推导：拒绝 notes 把
PG01/PG02 记在 `2/PR`（同表），PegSsdt = 报告索引 2。

同轮工具修复（真 bug，今天这场当试金石抓到）：
- `--from-scan` TABLE 行按空格 split，AMI 带空格表 ID（`A M I`）全错位
  → 改按 `sha256` 关键字定位；
- 报告格式 TABLE 全在前 CAND 在后，`cur` 恒指最后一张表 → 今天的 CAND
  被挂到 DSDT。loader 的 REPORT CAND 行**加 `table N` 字段**
  （v2.2.3-acpi.5 起），生成器优先按该字段关联；旧格式报告 >1 表时
  fail-closed 拒绝（宁可拒不给错钉）。

## U 盘 boot 2 现状（等待重启验证）

- `BOOTX64.EFI` = `5d5fce5b…`（acpi.4，本场已验；boot 2 不跑 scan，
  报告行改动随下次扫描轮再上盘）
- `\tx-acpi-patch.txt` = v2 描述符（旧 mode-scan 标记备份为
  `tx-acpi-patch.mode-scan.bak`）
- `\tx.ini`：`acpi_patch = patch`（其余臂原样）

## boot 2 结果（13:38，[loader-boot2.log](loader-boot2.log)）——**PASS，阶梯闭环**

```
ACPI-PATCH: WRITE arm: pinned in-memory ACPI table patches before the OS chain
ACPI-PATCH: 1 descriptor(s) parsed, 1 edit(s) total
ACPI-PATCH:   locator edit 0: method _OFF in PR PG00 pick 1 -> body 0x5df..0x5f9 (26 bytes)
ACPI-PATCH:   edit @0x5df: a0 19 90 94 4f 53 59 53.. -> a4 00 a3 a3 a3 a3 a3 a3.., read-back ok
ACPI-PATCH: PASS SSDT/PegSsdt  sha256 0ee15c262788..->4da2df9e70eb.., 1 edit(s), verified by read-back
ACPI-PATCH: FINAL 1/1 table(s) patched and verified by read-back
```

- **定位形态真机首秀**：`edit method _OFF parent PG00 pick 1` 在 boot 时
  自行解析到与 scan 报告完全相同的体窗（0x5df..0x5f9，26 B = 修正后窗口）；
  hash 钉 0ee15c26… 匹配，写后读回验证，补丁表新 hash 4da2df9e70eb…。
- 语义确认：旧体 `a0 19 90 94…`（`If (…OSYS…)` 包裹的 `Store(Zero, _STA)`）
  → `a4 00` + NoOp 填充——PG00._OFF 的断轨写死，D3Cold 关轨路径失效，
  效果易失、每引导重放。
- ini 驱动的 `acpi_patch = patch` 键 + 描述符文件 agree 路径真机验证。
- 同引导 SS 解锁照常（`SELECTOR RESULT: transaction complete`，
  POST-GOP unlock intact），交棒 bootmgfw 正常（LoadImage/StartImage）。
- scan→patch 两轮引导阶梯完成：scan 报告 → 主机描述符 → boot 时定位 →
  读回验证，全链路无偏移硬编码。
- 载荷 PROVENANCE MISMATCH（fnv 0x9138a29d ≠ 钉版 0xeaaacf5a）：业主判读
  **正常**——盘上是有意装载的 V67/6写/pivot 解锁链研究负载（debug 开发
  目的，能解锁即可），无需任何修改。
- Windows 侧无行为变化预期（本机机制轮）；RTD3/D3Cold 效果观察属后续
  混合模式研究轮。
