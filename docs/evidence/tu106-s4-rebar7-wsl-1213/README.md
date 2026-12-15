# TU106 10/9：SS+ReBAR 连续恢复活，WSL/GPU-PV 后一次挂死（2026-12-13）

## 结论先行

- 本轮把旧矩阵里“`(SS+ReBAR → SS+ReBAR)` 必死”推翻了：
  **10/9 正常态下，SS+ReBAR 休眠 → SS+ReBAR 恢复连续两次活**
  （03:00、03:04 两份 `unlock=true`、`StartImage` 到达的日志）。
- 第三次在**打开 WSL（GPU-PV 存在）之后**休眠，SS+ReBAR 恢复
  登录挂死；这是 **n=1 的单例**，不能直接归因，但 WSL/GPU-PV 是
  前两次没有的新变量。
- 四份日志都是 `rebar = 10/9` + `rebar_then_tx` + `reconnect = off`
  （暗交棒），都 `unlock=true`、`plm=0xffffffff`、`ss0=0x88888888`、
  `ss1=0x8`、canary intact；所以不是“SS 没执行”或“pair 没写”。
- 旧结论“SS+ReBAR 同 boot 必死”作废；至少还有三个轴：
  1. **EFI 瞬态 vs Windows live 几何**：loader 的 `10/9` 只在 EFI 期把
     BAR1 写成 1G@`0xc0000000`；owner 报双解锁态在 Windows 里一直
     是 32G@`0x2000000000`（2026-12-13 复核输出：
     `PLATFORM-WINDOW ... live aperture 32768 MiB (size_idx 15)`）。
     所以不能用“成功=1G、失败=32G”解释；**待钉**：这份输出从会话看
     是 WSL 挂死后的 cold boot，成功 S4 resume 后、重启前还需立刻
     再取一次同一条读数，才能把“resume 后也是 32G”变成逐次证据；
  2. **休眠态来源**（冷启动建立的 SS+ReBAR 态 vs resume 建立的
     SS+ReBAR 态；前者旧轮死，后者本轮 03:04 活）；
  3. **GPU-PV/WSL**（本轮新增，n=1）。
- 之前的 11/9 观测（单 ReBAR 休眠 → 无解锁恢复活且 BAR 保留）
  进一步支持 select/休眠态形状相关：**10/9 与 11/9 不能混为一个矩阵**；
  但两者的 Windows live 最终都可能是 32G，差别在恢复路径/保存态，
  不在最终孔径大小。

## 日志链与现场

四份日志按 preserve-log 链排序：

| 日志 | 角色（按 owner 现场） | 关键读回 |
|---|---|---|
| `loader-20261213-0300.log` | 单 ReBAR 休眠 → SS+ReBAR 恢复 1，活 | pair 10/9、TX、`unlock=true`、`StartImage` |
| `loader-20261213-0304.log` | SS+ReBAR 休眠 → SS+ReBAR 恢复 2，活 | 同上 |
| `loader-20261213-0306.log` | WSL/GPU-PV 后休眠 → SS+ReBAR 恢复 3，登录挂死 | 同上；最后一行到 `StartImage` |
| `loader-wsl-hang.log` | 挂死后冷启动恢复（preserve 链最后一份） | 同上；冷启动可进 Windows |

> 事件侧：02:59:44 与 03:01:11 的 `Kernel-Boot 27 = 0x2`
> （休眠恢复）；03:06:41 `0x0`（挂死后的 cold boot），
> 03:06:44 `Kernel-Power 41`，**没有 1001/BugCheck，没有新 dump**。
> 所以最后这次是硬挂死，不是 rebar-5 那种 TDR 复位失败。
>
> 注意：Hyper-V VmSwitch 在 **03:02:45** 已经启动，而 03:04 的
> SS+ReBAR 恢复仍然活。所以“WSL 服务在跑”本身不是充分条件；
> 最后一次更可能对应 GPU-PV 真正 attach/使用、或 VM/partition
> 进入了不同状态。这正是 n=1 不能定案的原因。

## 共同读回

四份日志都有：

```text
BAR1 64-bit mem base 0x00000000c0000000
REBAR: BEGIN ... advertise field 9 ... select size_idx 10 = 1024 MiB aperture
REBAR: mmio 0x88610 wrote 0x00000c80 -> readback OK
REBAR: mmio 0x88bc0 wrote 0x00000a01 -> readback OK
TX: BEGIN
HANDOFF-OUT: ... | tu10x: plm=0xffffffff ss0=0x88888888
  ss1=0x00000008 readout=0x00000000 | tu10x:unlock=true
CHAIN-BOUNDARY: StartImage enter
```

- 不是 SS 未执行，也不是 pair 未写；三次恢复的 loader 操作完全同形。
- 差别只在 **休眠前的 Windows 会话状态**：前两次没有 WSL/GPU-PV，
  第三次有。

## 对旧矩阵的冲击

1. **`(SS+ReBAR → SS+ReBAR)` 不是必死格。**
   旧轮（2026-11-25 / 12-10）的死格是**冷启动建立的 SS+ReBAR
   冻结态**；本轮 03:04 是 **resume 建立的 SS+ReBAR 态**，所以活。
   两者 Windows live 都是 32G@`0x2000000000`；差别不在最终孔径，
   而在休眠态来源/保存的 ReBAR 状态与恢复路径。这个“来源”轴仍需
   直接读数（休眠前 `0x88610/0x88bbc/0x88bc0` 与 BAR1）来钉死。
2. **`(单 ReBAR → SS+ReBAR)` 也可以活**（03:00 第一次），
   旧矩阵该格是空白。
3. **WSL/GPU-PV 是新的第三轴**：第三次在同形 SS+ReBAR 操作下挂死，
   说明“SS+ReBAR 一致”不是充分条件；GPU-PV/VM 状态可能改变
   hibernated PnP/GPU 分区状态，或改变 resume 时 BAR1 的恢复路径。
4. **11/9 的旧观测**（单 ReBAR 休眠 → 无解锁恢复活、BAR 保留）
   说明 `(单 ReBAR → 不解锁)` 也依赖 select/几何：10/9 死、
   11/9 曾活。**10/9 的矩阵不能外推到 11/9，反之亦然。**

## 现在最需要的读数

在下一次实验前，Windows 内记录**休眠前**和**恢复后**的：

```text
BAR1 base / size (live aperture)
BAR1 0x88610 / 0x88bbc / 0x88bc0 当前值
Device Manager 资源页的 BAR1 范围
ssdiag --platform-window
```

owner 报双解锁态（10/9）在 Windows 里的 live 读数一直是
32G@`0x2000000000`（size_idx 15），不是 loader 的 1G@`0xc0000000`。
当前这份输出是 WSL 挂死后的 cold boot；**成功 S4 resume 后、重启前
的即时读数仍缺**，它决定“resume 后也是 32G”是否逐次成立。
下一步要确认：

- 休眠前 saved ReBAR 状态（尤其 `0x88bc0` 是 10/11/15）与恢复后是否一致；
- 旧死格与本轮活格的 **休眠态来源**（冷启动建立 vs resume 建立）
  在 `0x88610/0x88bbc/0x88bc0` 上有什么可观测差异；
- WSL/GPU-PV 那次是否改变了分区/保存态，而不是最终 BAR1 孔径。

## 2026-12-13 追加：cold-boot 32G + WSL/GPU-PV，live BAR1 不变

owner 在**本次 cold-boot 双解锁态（10/9）**里打开 WSL/GPU-PV 后再取
`ssdiag --platform-window`，读数与打开前相同：

```text
PLATFORM-BRIDGE: 00:01.0 ... PF 0x2000000000-0x28ffffffff
PLATFORM-WINDOW: GPU 01:00.0 BAR1 base 0x2000000000
  live aperture 32768 MiB (size_idx 15)
PLATFORM-FIT: fits=true manageable=true limit=None
BAR0: 0xde000000
```

判读：

- **WSL/GPU-PV 没有改变当前 32G 孔径**。所以“WSL 一开就把 BAR1
  重新平衡成 32G”这个简单机制不成立（至少在已经是 32G 的 cold-boot
  态下不成立）。
- 这份读数的起点是 **cold-boot 32G**，不是 rebar-7 最后一次死亡前的
  **resume-established 态**。从这里休眠 → SS+ReBAR 恢复是一个新格
  （cold-32G + WSL → SS+ReBAR），不能直接当成 rebar-7 最后一格的
  重复。
- 仍缺的关键读数：**成功 S4 resume 后、开 WSL 前**的 live BAR1。
  只有先知道 resume 留下的是 1G 还是 32G，才能判断 WSL 是否在
  1G 态下改几何，以及 WSL 死亡是否与孔径变化有关。
- 如果现在直接休眠，结果仍有信息：活 = WSL 单独不足以致死，前一次
  死亡需要 resume-established 态；死 = cold-32G + WSL 也致命，但会
  和旧 cold-32G → SS+ReBAR 死格混在一起，不能单独归因 WSL。

## 下一步实验（按优先级）

1. **复现 WSL/GPU-PV 单例**：同一 SS+ReBAR 态，打开 WSL 并让 GPU-PV
   真正 attach（`wsl --shutdown` 前后各一次），休眠 → 恢复；
   记录 WSL 内 `nvidia-smi`、宿主 `Get-VmHostPartitionableGpu`、
   `vpci`/`vpcivsp` 事件。n=1 不能定案。
2. **WSL 关闭对照**：同一会话 `wsl --shutdown`，确认 GPU-PV 分区释放后
   再休眠 → SS+ReBAR 恢复；若活，GPU-PV 是变量。
3. **来源对照**：resume 建立的 SS+ReBAR 态与冷启动建立的
   SS+ReBAR 态各做一次 SS+ReBAR → SS+ReBAR；记录休眠前/恢复后的
   BAR1 live 值（预期都是 32G@`0x2000000000`）及 `0x88610/0x88bbc/
   0x88bc0`，验证“休眠态来源/保存的 ReBAR 状态”假说，而不是
   “最终孔径大小”假说。
4. **11/9 对照**：同序列换 `rebar = 11/9`，验证“10/9 与 11/9
   不能混矩阵”，特别是 `(单 ReBAR → 不解锁)` 的活/死分界。
5. **保持暗交棒、不改 WSL 安装**；每次挂死完全断电，不同会话重试。

## 文件与哈希

| 文件 | SHA-256 |
|---|---|
| `loader-20261213-0300.log` | `98d91a66…3e8606a` |
| `loader-20261213-0304.log` | `19168c4e…a03a19b6` |
| `loader-20261213-0306.log` | `0b78de1e…325b4cc28` |
| `loader-wsl-hang.log` | `23c1925b…83a158ba2` |
| `tx.ini.ss-rebar` | `490d82d6…30786cd2` |

## 安全

- 挂死后完全断电，不在同会话重试；cold boot 恢复。
- 只归档 loader 文本日志与配置；没有改 ESP/NVRAM/GPU 固件。
