# TU106：stock 休眠 → ReBAR-only 恢复挂死（2026-12-12 16:30 负控回读）

## 结论先行

- 现场意图：休眠前**零解锁（stock）**，恢复 boot 用 **SS+ReBAR 暗交棒**；
  结果 Windows 登录界面挂死，随后自动重启。
- **两份日志的 readback 显示 SS 事务没有执行**：`\tx.ini` 第 9 行
  `rebar_than_tx` 拼写错误（有效键是 `rebar_then_tx`），loader 打印
  `INI-WARNING: ... unknown key 'rebar_than_tx' ignored`；日志里没有
  `TX: BEGIN`，`HANDOFF-OUT ... tu10x:unlock=false`、`plm=0xffffff8f`。
- 因此这次实际执行的是 **ReBAR-only（pair 10/9）**，不是 SS+ReBAR。
  本次有效读数是 **(stock → 单 ReBAR) = 死（S4 resume）**；
  **(stock → SS+ReBAR) 仍未被测试**，需要修正拼写后重跑。
- 同一配置在挂死后的自动重启（cold boot）可进 Windows：冷启动日志同样
  pair-only、`unlock=false`、`StartImage` 到达。说明不是配置/交棒本身坏，
  而是 **S4 resume + ReBAR pair** 这一组合（或 stock PnP 256M 与 resume
  后 1G/32G 的状态不一致）。

## 文件与哈希

| 文件 | 说明 | SHA-256 |
|---|---|---|
| `loader-resume-hang-20261212-1630.log` | 16:30 恢复 boot；pair 10/9、`unlock=false`、`StartImage`；owner 现场：登录界面挂死 | `e1b130d29378318bc712d1c7e63b65e264f39bdb27636a351dd4b64be33eb5a1` |
| `loader-cold-autorestart.log` | 挂死后自动重启的 cold boot；同一 pair-only 配置、`StartImage`、正常进 Windows | `bfcceee4ec84266348636db17075079c870f60f226b78ab5efd56d86b11c33a3` |
| `tx.ini.negative-control` | 本次使用的 `\tx.ini`（含第 9 行拼写错误） | `eeaa613756d324ace5cfc1ff486e30bb22c9e073d91a139a0a4e954886b8a28d` |

两份日志都是 loader 文本日志，`docs/evidence/** -text` 已保证跨平台逐字节一致；
不含固件、密钥或 dump。

## 关键日志

两份日志都出现：

```text
INI-WARNING: \tx.ini line 9: unknown key 'rebar_than_tx' ignored
REBAR: entry PMCSR=0x0008 state=D0 - cold-POST shape, pair may be written
REBAR: BEGIN (MMIO-mirror pair via XVE ... select size_idx 10 = 1024 MiB aperture)
SELECTOR RESULT: rebar pair written and readback-verified - dark handoff before chaining
HANDOFF-OUT: ... wpr2_lo=0x1ffffe00 wpr2_hi=0x0 canary=cleared(0x0/0x0)
  pmcsr=0x0008 dstate=D0 | tu10x: plm=0xffffff8f ss0=0x00011000
  ss1=0x00000001 readout=0x00400080 | tu10x:unlock=false
  ga/ada:ss0_unlock=false ss1_unlock=false plm_open=false
CHAIN-BOUNDARY: StartImage enter
```

**没有** `TX: BEGIN` / `TX: ...` 事务段；`unlock=false` 与
`plm=0xffffff8f` 是 SS 未执行的直接读回。pair 本身写入并读回成功：
`0x88610=0xc80`、mask `0xffc00`、`0x88bc0=0xa01`。

## 配置

`tx.ini.negative-control`：

```ini
# tx.ini - TU106 S4 debug profile (2026-12-12)
# Test 1 (blank cell): rebar READ-ONLY probe, no pair write, no SS transaction.
# ...
i_know_what_i_am_doing = 0
output = normal
wpr = small
rebar = 10/9
rebar_than_tx          # <-- typo; valid key: rebar_then_tx
reconnect = off
preserve_log
flush_lines = 1
chain_target = \EFI\Microsoft\Boot\bootmgfw.efi
```

两处配置问题，测试前必须知道：

1. **`rebar_than_tx` 拼写错误**，`rebar_then_tx` 未生效 → SS 事务零执行。
2. 注释说“rebar READ-ONLY probe, no pair write”，但 `rebar = 10/9` 实际
   写 pair；注释与配置不一致（本次日志证明 pair 写了）。

## 对矩阵的影响

- **(stock → 单 ReBAR) = 死**：这是本次两份日志的有效读数。休眠前 stock
  PnP 是 256M；恢复 boot 只写 pair（1G select / 32G advertise），
  `StartImage` 后登录显示挂死。冷启动同配置可进系统。
- **(stock → SS+ReBAR) = 未测**：原“负控”因拼写错误没有执行 SS，不能
  记成 SS+ReBAR 死格。
- 这条新数据支持“**resume 时把 stock 256M 改成 1G/32G 的状态不一致**”
  分支（H7''），而不是“SS+ReBAR 组合特异”。真正的组合判据仍是
  `(SS+ReBAR → 单 ReBAR)` workaround 格：如果休眠态本身是 32G+SS，
  恢复只重放 pair 能活，则 stock 单 ReBAR 的死更可能是状态不一致，
  而不是 pair 本身不可恢复。

## 待重跑

1. 修正 `rebar_then_tx` 后重跑 **(stock → SS+ReBAR)**，确认该负控是否真死。
2. 做 **(SS+ReBAR → 单 ReBAR)** workaround：冷启动用
   `H:\tx.ini.ss-rebar`（该 profile 拼写正确），先确认 loader 日志
   `unlock=true` / `HANDOFF-OUT` 的 SS 读回，再休眠；恢复用
   `H:\tx.ini.rebar-only`。
3. 若 workaround 活，再补 `(SS+ReBAR → 单 SS)` 作为保 SS、丢 32G 的备选。

## 安全

- 挂死后按既有纪律完全断电，不在同会话重试；本次自动重启是 cold boot。
- 本文只归档 loader 文本日志与配置；没有改 ESP/NVRAM/GPU 固件。
- 下一次实机前，确认 H 盘根目录的 `tx.ini` 是目标 profile，且没有
  `rebar_than_tx` 这类拼写错误。
