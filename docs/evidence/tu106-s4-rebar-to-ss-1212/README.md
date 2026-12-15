# TU106：单 ReBAR 休眠 → 单 SS 恢复挂死（2026-12-12 16:43）

## 结论

- 休眠前：**单 ReBAR**（32G，pair 10/9）态。
- 恢复 boot：`rebar = read`（只读探针，**零 pair 写**）+ `rebar_then_tx`
  （SS 事务）；`reconnect = off`，暗交棒。矩阵列记为 **单 SS**。
- 结果：`StartImage` 到达，Windows 登录界面显示初始化挂死；挂死后自动重启
  （cold boot）用同一 SS-only 操作正常进 Windows。
- 矩阵格：**(单 ReBAR → 单 SS) = 死**。

## 本轮 dump

这次挂死留下了 `C:\Windows\Minidump\121226-10640-01.dmp`：
`VIDEO_TDR_FAILURE (116)`，`nvlddmkm+0x198be40`，
`Arg3=0xC000009A`，`Arg4=4`；dump 写入 `16:43:54`，BugCheck 事件
`16:43:57`，debug session time `16:43:13`，uptime `0:12:43`（会话起点
`16:30:30`，即 16:30 冷启动那一轮）。**这是 rebar-5 的死亡轮，不是
16:50 的 rebar-6**。完整五份 dump 对照与 IDA 映射见
[tu106-s4-tdr-dumps-1212](../tu106-s4-tdr-dumps-1212/README.md)。

## 文件与哈希

| 文件 | 说明 | SHA-256 |
|---|---|---|
| `loader-resume-hang-20261212-1643.log` | 16:43 恢复 boot；`REBAR-READ` + `TX: BEGIN`、`unlock=true`、`StartImage`；owner 现场：登录界面挂死 | `5ff26c9e6463aa9fe90da1249cbaeb1f2c56e3f623070505c843eefc7d2039bf` |
| `loader-cold-autorestart-ss.log` | 挂死后自动重启 cold boot；同 SS-only 操作、`unlock=true`、`StartImage`、正常进 Windows | `07e827bd54854ba4126aad9bc32f8f41473d93a9cf52573af6b406c0c395db88` |
| `tx.ini.rebar-read-then-ss` | 本次使用的 `\tx.ini`（`rebar = read` + `rebar_then_tx`） | `e69f6d0d8e6aebe40a2f1b75a11a765396a268f9487ba295839815e0da6b923e` |

## 关键读回

两份日志都显示：

```text
REBAR-READ: cfg 0x610 = 0x00000000
REBAR-READ: cfg 0xbbc = 0x00000000
REBAR-READ: cfg 0xbc0 = 0x00000000
REBAR-READ: mmio 0x088610 = 0x00001001   (stock enable)
REBAR-READ: mmio 0x088bbc = 0x00001c00   (stock 3 sizes)
REBAR-READ: mmio 0x088bc0 = 0x00000801   (size_idx 8 = 256M)
REBAR-READ: probe complete with ZERO rebar writes;
  rebar_then_tx armed - falling through to the unchanged unlock transaction
TX: BEGIN (phases: detach claim pre-flr scrub gfw layout fwsec booter verify selectors restore flr)
HANDOFF-OUT: ... | tu10x: plm=0xffffffff ss0=0x88888888
  ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true
CHAIN-BOUNDARY: StartImage enter
```

- **没有 `REBAR: BEGIN` / pair 写入**；`0x88610` 仍是 stock `0x1001`，
  `0x88bc0` 仍是 stock `0x801`（256M）。
- SS 事务完整执行：`plm=0xffffffff`、`ss0=0x88888888`、`ss1=0x8`、
  `readout=0`、canary intact。
- 所以恢复 boot 的硬件 BAR1 仍是 **stock 256M @ `0xc0000000`**，
  而 hibernated PnP 是单 ReBAR 的 32G；SS 解锁不改变 BAR1 几何。

## 判读

1. **SS 不能替代 pair 恢复 ReBAR 冻结态的 32G。** 从单 ReBAR 休眠态恢复，
   只跑 SS 事务（pair 零写）→ 登录挂死；而 (单 ReBAR → 单 ReBAR) 活
   （06:04 / 06:07:24）。差别是 pair 有没有重放。
2. 这与 (单 ReBAR → 不解锁) 死一致：ReBAR 冻结态在 resume 时若硬件回到
   stock 256M，而 Windows 的资源仍是 32G，登录显示初始化就挂。
3. 挂死后 cold boot 用同一 SS-only 操作正常：cold boot 会重新枚举/分配，
   不带着 hibernated 的 32G 资源假设。**resume 与 cold 的分界再次确认。**
4. 本格不直接证明/否证 SS+ReBAR 组合；workaround 判据仍是
   **(SS+ReBAR → 单 ReBAR)**。如果那格活，说明 pair 在匹配的 32G 冻结态
   上可以恢复；如果死，则是 32G 冻结态 + 恢复 boot 只写 1G select 的
   组合问题。

## 配置说明

本次 `tx.ini` 是 `rebar = read` + `rebar_then_tx`，不是
`tx.ini.ss-only`（后者完全没有 rebar 臂）。两者的共同点是 **pair 零写**；
矩阵列都归入“单 SS”。日志里的 `REBAR-READ` 是只读探针，不写 pair。

## 安全

- 挂死后完全断电，不在同会话重试；自动重启走 cold boot。
- 只归档 loader 文本日志与配置；没有改 ESP/NVRAM/GPU 固件。
