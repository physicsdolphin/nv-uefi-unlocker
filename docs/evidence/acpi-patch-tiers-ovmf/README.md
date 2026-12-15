# 三档 `\tx-acpi-patch.txt` 门控：OVMF 冒烟（v2.2.3-acpi.3，2026-12-15）

三档门控 + v2 定位描述符 + scan 档的首次端到端冒烟。loader 字节序列
（cargo efi-tx，banner `v2.2.3-acpi.3`）在 QEMU q35 + 钉版 OVMF 上验证
五个判据；研究依据见 [acpi-autoscan-study](../../acpi-autoscan-study.md)。

## 判据与结果

| # | 判据 | 日志 | 结果 |
|---|---|---|---|
| 1 | scan 档：报告落盘 `\acpi-scan.txt`、无 NVIDIA GPU 时无锚拒绝（fail-closed）、表 hash 进日志 | `serial-scan-tier.log` + `serial-scan-hash3.log` | ✅ `0 target(s) proposed, 1 note(s)` + 报告 321 B；`TABLE[0] DSDT BXPC sha256 5830e585…` |
| 2 | patch 档 v2 locator：`edit method DBUG pick 1` 解析到与旧偏移描述符**同一个体**（0x48..0x6e，38 B），读回验证 | `serial-patch-v2.log` | ✅ `PASS … verified by read-back` + `FINAL 1/1` + 链继续 |
| 3 | 负控：未知方法 locator | `serial-neg-nope.log` | ✅ `FAIL … Locator { idx: 0 }` 零写入 |
| 4 | 向后兼容：#331 round-2 legacy 描述符（无 mode 行、偏移 edits） | `serial-neg-legacy.log` | ✅ `2 descriptor(s) parsed, 3 edit(s)`（按 patch 档解析），错机 TableNotFound 拒收 |
| 5 | scan 档描述符放宽（`mode scan` 文件无 hash/edit 也接受——只读档不需要钉） | `serial-scan-tier.log` | ✅ |

## 冒烟中抓到的坑（记录）

- 旧 harness 描述符的 OVMF DSDT hash `6830e585…` 是**转录错误**（应为
  `5830e585…`，与证据目录 ovmf-dsdt.aml 一致）——scan 档的表 hash 日志行
  （`ACPI-SCAN: TABLE[i] …`）正是为此加的：log = evidence record。
- QEMU vvfat 对 guest 新建 `\acpi\` 目录会断言崩溃（已知坑）；本次报告写
  到卷根 `\acpi-scan.txt`，避开了子目录问题。
- vvfat 对 guest 写文件的回写不可靠——以 serial log 为准，报告文件内容
  在真机 FAT 上验证。

## 语义（三档）

- **无文件**：臂惰性（现状不变）。
- **`mode scan`**：只读档——对运行时活动表集做结构分类（GPU BDF 锚定），
  候选/拒绝/证据落盘 `\acpi-scan.txt`；零表写零 GPU 写；`--from-scan`
  机械转 v2 描述符。
- **`mode patch`**（或缺省 mode 行 = patch，向后兼容全部已发描述符）：
  写档——整表 SHA-256 钉 + 先验后写 + 读回回滚；edits 支持偏移形态与
  v2 定位形态（`edit method NAME [parent PR] [pick N]`）。

## 增补：acpi.4（2026-12-15 下午，tx.ini 键 + 报告持久化梯 + 字节修复轮）

四个 ini 路径冒烟（serial 日志在本目录；二进制
`5d5fce5b5c3378bd5caf3e465e8dfc6c3714738e79a5571005d09b4e5349dc05`，
banner `v2.2.3-acpi.4`）：

| # | 判据 | 日志 | 结果 |
|---|---|---|---|
| 6 | tx.ini `acpi_patch = scan`（盘上无 `\tx-acpi-patch.txt`）：只读档照跑、报告全文逐行进 loader.log（`ACPI-SCAN: REPORT`）、报告落盘 | `serial-ini-scan-final.log` | ✅ `report written, 321 B` + FINAL 零写 |
| 7 | 键档位 vs 文件 `mode` 行冲突（ini `patch` + 文件 `mode scan`）= 拒 | `serial-ini-conflict.log` | ✅ `INI-REFUSED: … disagree - arm skipped, no table touched` + FINAL 零写 |
| 8 | ini `acpi_patch = patch` + 无描述符文件 = 拒 | `serial-ini-patch-nofile.log` | ✅ `INI-REFUSED: … needs \tx-acpi-patch.txt` |
| 9 | ini `patch` + v2 定位描述符（agree 路径）：`edit method DBUG pick 1` 读回验证 | `serial-v2-patch-regress.log` | ✅ `PASS … verified by read-back` + `FINAL 1/1` |

**同轮修复（现场驱动，详见 [acpi-autoscan-study](../../acpi-autoscan-study.md) 陷阱表）**：
boot-1 TU106 真机扫描 0 靶的根因是 Rust `chain_for` 父链比较写反（保最外层
→ 强锚路径丢中间段 → 全表拒绝）；sim 金标测试此前因测试路径多一级而静默
跳过——修正后 12/12 绿（含 Y9000K 19 表混合集 parity）。连带发现并修复两个
Python 工具的方法体窗口一字节短（PkgLength 含自身 lead 字节，包体终 =
lead_off+length；TU106 PG00._OFF 真 body = 0x5df..0x5f9，If 包 0x19 恰止于
0x5f9 手工解码证实）。Rust 定位器本就正确，两侧现在逐字节一致。

**报告持久化梯**（2026-12-15）：报告全文逐行进 loader.log（`ACPI-SCAN:
REPORT` 前缀——log 才是权威证据）→ 根目录 `\acpi-scan.txt`（陈旧内容用
SetInfo(size=0) 截断而非 delete——guest 侧 delete host 可见文件会让 QEMU
vvfat 断言崩溃）→ 预建 `\acpi\` 目录里的 `\acpi\scan.txt` 副本。
**boot-1 勘误**：EFI 写入从未失败（报告在设备上活过了后续引导）；Windows
侧看不到是休眠恢复后卷元数据陈旧，log 梯按设计兜住
（[tu106-scan-redo-1215](../tu106-scan-redo-1215/README.md)）。

**vvfat 冒烟配方（坑）**：QEMU vvfat 对 guest 侧**新建**根目录文件也会
断言崩溃（`get_cluster_count_for_direntry`）——smoke 盘必须**预创建**
`acpi-scan.txt` 空文件（boot 时在 vvfat 快照里，guest 只截断/覆写），
且盘上不能有宿主侧建的子目录；真机 FAT 无此限制。
