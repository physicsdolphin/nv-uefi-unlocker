# Stage B 台架实锤：Z170-A + TU106 32G 高位放置（暗交棒 → 明交棒首次成功，2026-12-16）

Issue #335 的 Stage B 放置臂（`loader/src/rebar_place.rs` +
`reswin::plan::plan_placement`）在主力台架（Z170-A + RTX 2070 TU106
`10de:1f07`，父根口 00:01.0）的 6 轮现场迭代。终态：
**BAR1 32G @ `0x2000000000`，父口 PF 窗口扩为 `[0x2000000000, 0x28020fffff]`，
`rebar_gop` 明交棒成功**——本机有史以来第一个 32G 明交棒成功，且 Windows
直接采用 UEFI 配好的 BAR 基址。

## 配置与二进制

- `H:\tx.ini`（明交棒，`tx.ini.bright`，257 B）：
  `rebar = 15/9`、`rebar_place_at = 0x2000000000/0x1000000000`、
  `rebar_then_tx` + **`rebar_gop`** + `reconnect = on`、`preserve_log`、
  `flush_lines = 1`、`acpi_patch = scan`、
  `chain_target = \EFI\Microsoft\Boot\bootmgfw.efi`。
  暗交棒轮（`tx.ini.dark`，246 B）只少 `rebar_gop` 一行。
- 轮次二进制（sha256）：
  - place.1 `dd808d6676c2bf491e17c6c41d0127f6e79d87d3eeb5df29364ae9ea1a7644f0`
  - place.2 `88c3e9c50c64c008fec1873aa18388a6ca05b5ea825707bc058b6cde9c370c5b`
  - place.3 `d2205d78e6c705f5b362b8ae438e19cb1845f331e73f28b7e7b866f728022e71`
  - place.4 `9e67eb461e3886391f83e35d8605b906b336c335bd8b0e617cb2e633a05294cd`
  - place.5 `67ea5394266394150bd83f7449b57f5ec696fa431990960cec329a8a35ffc2f0`
    （暗/明两轮同一枚）
- 机器几何（现场）：GPU `01:00.0`（fn0）+ 同卡 USB fn `01:00.2`；
  EFI 冷态父口 PF 窗口 `[0xc0000000, 0xd201c000-1]`（288M 级），占用含
  GPU BAR3 32M@`0xd0000000`、USB fn BAR0 256K@`0xd2000000`、
  USB fn BAR3 64K@`0xd2040000`。目标 pool（`ssdiag --platform-window`
  实测）钉为 `0x2000000000/0x1000000000`。

## 六轮序列

| 轮 | 时间 | 二进制 | 结果 |
|---|---|---|---|
| 1 | 02:26 | place.1 | **REFUSED** — `no legal placement for 0x800000000`：规划器 v1 keep-in-place hull 把窗内 288M 占用与 32G 孔径求 hull 必越窗，且当时不重定位窗内兄弟 BAR（`behind-BARs` 未计） |
| 2 | 02:40 | place.2 | **REFUSED** — `reloc entry [0xd2000000,0xd203ffff] lives on 0x0:01:00.2 (not the target function); cross-function relocation is not implemented`：规划器 v2 要求重定位窗内占用，但执行层只认目标 fn |
| 3 | 02:58 | place.3 | **写入后回滚（零写终态）** — 扩窗 + 兄弟 BAR 0x10 写读 OK，`sibling BAR 0x18 ... (readback 0x00000000) MISMATCH` → 逆序回滚全部寄存器并逐项读回 OK；根因是 BAR 偏移解析（64-bit BAR 步进/逻辑索引 ≠ 配置偏移） |
| 4 | 16:23 | place.4 | **REFUSED** — `reloc entry [0xd2000000,0xd203ffff] has no endpoint BAR provenance`：SBR 重置同卡兄弟 fn 配置（只 revive 目标 fn），按活体基址匹配兄弟 BAR 全部落空；修复=按 EDK2 `PciParseBar` 语义做逻辑索引 walk（place.5） |
| 5 | 16:32 | place.5 | **暗交棒 32G 成功** — 扩窗 `[0x2000000000,0x28020fffff]`、BAR1→`0x2000000000`、3 个兄弟 BAR 重定位（`0xd0000000→0x2800000000`、`0xd2000000→0x2802000000`、`0xd2040000→0x2802040000`），逐项读回 OK，`placed base=0x2000000000 aperture=0x800000000 expanded=true contained=true`；pair + SS 解锁全绿，暗交棒。owner 确认设备管理器 BAR1 = `2000000000-27FFFFFFFF`（32G） |
| 6 | 16:32 | place.5 | **明交棒 32G 成功** — 同配置 + `rebar_gop`。rebar 臂先重建 native GOP（`Handle(0x36c768d8)`，3840x2160，`complete (display path verified)`）→ `rebar_then_tx` 落入解锁事务（tx detach 见 `on_target=true` GOP 子句柄）→ SS 解锁 → tx 尾二次 native-GOP 重建（`Handle(0x39b9aa18)`）→ `POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 CANARY=intact` → `HANDOFF-OUT ... tu10x:unlock=true` → 链载 bootmgfw。owner 确认 Windows 亮屏进入、32G 生效 |

轮 1–4 的序列日志里 `SELECTOR RESULT: rebar pair written ...` 是当时的
日志缺陷（`place_ok=false` 仍走了成功串），place.4 起改为
`rebar pair SKIPPED - rebar_place refused the geometry (zero rebar writes this boot; handoff unchanged)`；
轮 5/6 的 `written ... readback-verified` 属实。

## 明交棒轮（轮 6）关键链

```
[5839ms] REBAR-PLACE: expanding parent pf [...] -> [0x2000000000,0x28020fffff],
         moving BAR1 0xc0000000 -> 0x2000000000,
         relocating 3 sibling BAR(s) 0xd0000000->0x2800000000
         0xd2000000->0x2802000000 0xd2040000->0x2802040000
[5906ms] REBAR-PLACE: placed base=0x2000000000 aperture=0x800000000
         live window=Some(Window { start: 137438953472, end: 171833294847 })
         expanded=true contained=true
[5955ms] SELECTOR RESULT: rebar pair written and readback-verified -
         rebuilding the console GOP (rebar-gop ablation arm) before chaining
[6705ms] NATIVE-GOP: complete (display path verified)      [Handle 0x36c768d8]
[6726ms] REBAR: rebar_then_tx arm - claim released,
         FALLING THROUGH to the full unlock transaction
[6799ms] DIAG GOP-TOPOLOGY: Handle(0x36c768d8) ... on_target=true
[8100ms] SELECTOR RESULT: SS0=0x88888888 SS1=0x8
[9173ms] NATIVE-GOP: complete (display path verified)      [Handle 0x39b9aa18]
[9224ms] CONSOLE: mirror re-enabled after reconnect
[9232ms] POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8
         READOUT_1=0x00000000 WPR2_LO=0x1ffffe00 WPR2_HI=0x0
         CANARY=intact(0x0164c0de/0x0165cafe)
[9245ms] POST-GOP: unlock intact after the console rebuild
[9281ms] HANDOFF-OUT ... tu10x:unlock=true
[10554ms] CHAIN-BOUNDARY: StartImage enter - control passes to the OS loader
```

**显示时序（owner 现场核对，一次成功）**：亮屏（版本屏/确认）→ 第一次灭
（rebar 活动/首个 GOP 重建）→ 瞬间亮屏（rebar 后 console 重建完成）→
第二次灭（解锁事务/claim 断连）→ 亮屏转圈进系统。

### `reconnect = on` 单独不生效的原因

`rebar_then_tx` 流程里，rebar 臂的 detach 在事务前已经把固件 GOP 子句柄
断开；事务自己的 claim 再做一次 detach 时 `target_gop_seen=false`，tx 尾
的重建守卫走 `TX: native-GOP rebuild skipped - the target had no GOP child
at detach ...`，`reconnect = on` 因此是空转。加 `rebar_gop` 后 rebar 臂
先重建出 native GOP 子句柄（`on_target=true`），tx detach 看得见它 →
tx 尾重建真正执行。暗交棒轮保持 `reconnect = on` 也无害（tx 尾同样因
`target_gop_seen=false` 跳过）。

## S4 休眠恢复循环（owner 现场，2026-12-16）

明交棒 32G 态（`rebar + 双解锁`，终点几何 `0x2000000000` /
`[0x2000000000, 0x28020fffff]`）**连续两次 S4 休眠→恢复均正常**，
且显示时序一次成功（亮屏 → 第一次灭（rebar 活动）→ 瞬间亮屏 → 第二次灭
（解锁活动）→ 亮屏转圈进系统）。此前该机 `(SS+rebar)` 冷启动全绿但 S4
恢复硬挂死（[tu106-s4-hang-static](../tu106-s4-hang-static/README.md)
及 tu106-s4-* 系列）；Stage B 让 EFI 时硬件几何与 Windows / hiberfile
PnP 态一致（不再有 EFI 1G 低基址 vs 系统 32G 的几何差），S4 恢复路径
拿到真正健康的状态。业主判读：**可以升级为正确彻底解决了 rebar 问题**。
原话存档：[raw/owner-report-20261216.txt](raw/owner-report-20261216.txt)。

> **S3 不在本修复覆盖内（2026-12-26）**：S3 恢复不经过 UEFI/loader，不会
> 重放本页的 Stage B 放置 + XVE pair。当前 `rebar = auto`（8 GiB）+
> `rebar_realloc = best-effort` 在同一台架上进入 S3 成功后恢复 0x116
> （与 12-12 S4 dump 同 TDR 签名）；业主判断为 **S3 丢 XVE**（XVE 页
> ReBAR pair 回厂，Windows PnP 仍按 8 GiB BAR1 访问）。S3 稳定需
> `rebar = 0/0` 或改用 S4；证据
> [tu106-s3-xve-loss-1226](../tu106-s3-xve-loss-1226/README.md)。
>
> **S4 休眠恢复补充（2026-12-26，业主实测）**：`rebar_route = cya_cfg`
> （实测有效寄存器是 CFG `0x88dcc` + CTL `0x88bc0`；CYA 写读回不变）模式下，
> **S4 休眠→恢复同样正常**，前提是恢复 boot 重放出的 BAR1/BAR 窗口布局与休眠
> 时一致（本机 `13/7` 8 GiB + Stage B `best-effort` 固定重放同一 base/窗口）。
> **S3 仍不兼容**：该路线在 S3 恢复同样挂死（CFG/CTL 等 XVE 页易失状态无法
> 重放；同一断电后 BAR 布局失配问题），即 **ReBAR 解锁（xve_pair 或 cya_cfg
> 任一激活路线）不兼容 S3 睡眠**。

三份连续 boot 日志均归档（`PRESERVE-LOG` 链互证）：

| boot | 日志 | 说明 |
|---|---|---|
| 冷启动明交棒 | `serial-place5-bright-32g.log`（= `loader-20261216-1636.log`，94626 B） | 见上节 |
| S4 恢复 #1 | `serial-place5-s4-resume1.log`（= `loader-20261216-1638.log`，94200 B） | 全量重放成功 |
| S4 恢复 #2 | `serial-place5-s4-resume2.log`（= 当前 `loader.log`，94281 B） | 全量重放成功 |

每次 S4 恢复上电后续 boot 都走 U 盘 loader 全量重放（设计使然，非 OS 侧
状态残留）：

- 固件 POST 重置配置空间之后，SAMPLE 仍读到 `BAR1 base 0xc0000000`
  / 父口 `[0xc0000000, 0xd201bfff]`、`PMCSR=D0`（与冷启动同形）。
- Stage B 每轮重做扩窗/放置：`placed base=0x2000000000 aperture=0x800000000
  live window=[0x2000000000,0x28020fffff] expanded=true contained=true`；
  3 个兄弟 BAR 同迁；逐项读回 OK。
- 随后 pair（`size_idx 15` 读回 `0x00000f01`）、`rebar_gop` 重建 console、
  解锁事务（`SS0=0x88888888 SS1=0x8`）、`POST-GOP` 读回完好、
  `HANDOFF-OUT ... tu10x:unlock=true`、链载 `bootmgfw`，均与冷启动轮
  一致。
- 观察（未判读）：S4 恢复 #2 的 SAMPLE 行 `TU10x FEAT_SS0 0x409664 =
  0x00015000`（冷启动与恢复 #1 均为 `0x00000000`），但事务后读回仍是
  `SS0=0x88888888`，不影响终态。

## 结论

- **在 UEFI 里把 BAR1 基址/父口窗口直接放对，Windows 就会直接采用**
  （不再触发重仲裁搬家）——本机首个 32G 明交棒实锤。
- 明交棒配方：`rebar_place_at` + `rebar_then_tx` + `rebar_gop`
  （`reconnect = on` 保留）；终点几何在 EFI 时即 `0x2000000000` /
  `[0x2000000000, 0x28020fffff]`。
- 连续两次 S4 休眠恢复 normal → 本机 ReBAR 问题（#335 形状 + 明交棒 +
  S4 死格）按业主判读彻底解决。

## 文件

- `serial-place1-refused.log` — 轮 1（place.1，planner v1 拒绝）
- `serial-place2-refused.log` — 轮 2（place.2，跨 fn 拒绝）
- `serial-place3-rollback.log` — 轮 3（place.3，写后回滚，零写终态）
- `serial-place4-refused.log` — 轮 4（place.4，兄弟 BAR provenance 拒绝）
- `serial-place5-dark-32g.log` — 轮 5（place.5，暗交棒 32G 成功）
- `serial-place5-bright-32g.log` — 轮 6（place.5 + `rebar_gop`，明交棒 32G 成功）
- `serial-place5-s4-resume1.log` / `serial-place5-s4-resume2.log` — 两次 S4
  恢复 boot 的 loader 全量重放日志（均绿）
- `tx.ini.dark` / `tx.ini.bright` — 两轮配置快照
- `raw/owner-report-20261216.txt` — owner 现场报告原话（显示时序 + S4 两循环）
