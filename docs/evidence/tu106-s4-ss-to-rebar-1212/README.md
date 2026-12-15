# TU106：单 SS 休眠 → 单 ReBAR 恢复挂死（2026-12-12 16:50）

## 结论

- 休眠前：**单 SS** 态（无 ReBAR 32G；hibernated PnP 是 stock 256M）。
- 恢复 boot：`rebar = 10/9`（pair-only，无 TX），`reconnect = off`，
  暗交棒；日志 `unlock=false`。
- 结果：`StartImage` 到达，Windows 登录界面挂死；挂死后自动重启
  （cold boot）用同一 pair-only 操作正常进 Windows。
- 矩阵格：**(单 SS → 单 ReBAR) = 死**。

## 本轮的终态：无 dump

这次 16:50 的挂死**没有**留下 minidump，也没有 0x116 BugCheck
事件；只有下一次启动的 Kernel-Power 41。和 16:43 的 rebar-5
（有 `121226-10640-01.dmp`，TDR 复位失败）相比，这是另一种终态：
更彻底的硬挂死/中断关闭，TDR 没有走完。两类终态要分开记录，见
[tu106-s4-tdr-dumps-1212](../tu106-s4-tdr-dumps-1212/README.md)。

## 文件与哈希

| 文件 | 说明 | SHA-256 |
|---|---|---|
| `loader-resume-hang-20261212-1650.log` | 16:50 恢复 boot；pair 10/9、`unlock=false`、`StartImage`；owner 现场：登录界面挂死 | `0c9334988fbfaa9ff92715aee4dccec2a6ed73e1aa00b4b7c8a181605d245d80` |
| `loader-cold-autorestart-rebar.log` | 挂死后自动重启 cold boot；同 pair-only 操作、`StartImage`、正常进 Windows | `059c417ae419de30a77dae3f2c6f797d550decb7b7be0198cff56d7c9414344c` |
| `tx.ini.rebar-only` | 本次使用的 `\tx.ini`（`rebar = 10/9`，无 `rebar_then_tx`） | `b66d11ae01d95929cacf968f53411df2d808c9b17a968914141ea9ddcfe25286` |

## 关键读回

两份日志都显示：

```text
BAR1 64-bit mem base 0x00000000c0000000
REBAR: BEGIN ... advertise field 9 ... select size_idx 10 = 1024 MiB aperture
REBAR: mmio 0x88610 wrote 0x00000c80 -> readback 0x00000c80 OK
REBAR: mmio 0x88bc0 wrote 0x00000a01 -> readback 0x00000a01 OK
HANDOFF-OUT: ... | tu10x: plm=0xffffff8f ss0=0x00001000
  ss1=0x00000001 readout=0x00400080 | tu10x:unlock=false
CHAIN-BOUNDARY: StartImage enter
```

- **没有 TX 事务**；`unlock=false`，SS 仍停在 stock/残余值。
- pair 写入前，`0x88610=0x1001`、`0x88bc0=0x801`（stock 256M）；
  pair 把它改成 1G select / 32G advertise。
- hibernated PnP 是单 SS 的 stock 256M；恢复 boot 把硬件改成 1G/32G，
  Windows 不重新枚举 → 登录显示初始化挂死。

## 判读

1. **这是 (单 ReBAR → 单 SS) 的对称格**：
   - 休眠态是 ReBAR 32G、恢复只跑 SS（pair 零写）→ 硬件回 256M，
     PnP 仍 32G → 死（16:43）；
   - 休眠态是 SS / stock 256M、恢复只写 pair → 硬件变 1G/32G，
     PnP 仍 256M → 死（16:50）。
2. **恢复 boot 的操作必须保持 hibernated BAR1 资源形状**：
   - 单 SS 休眠 → 单 SS 恢复：活；
   - 单 ReBAR 休眠 → 单 ReBAR 恢复：活；
   - 任一方向跨过去（ReBAR→SS、SS→ReBAR）都死。
3. 这与 (stock → 单 ReBAR) 死（16:30）完全一致：不需要 SS，pair
   单独把 non-ReBAR 休眠态改成 32G 就足以挂。**H7''（状态不一致）
   现在有两个方向的正反例。**
4. 注意 (SS+ReBAR → SS+ReBAR) 仍是死格：它是“形状匹配”的例外，
   候选解释是 TX+pair 同 boot 的交互，或 pair 写的 1G@3G 与
   hibernated 32G@128G 的 base/size 不一致。workaround
   (SS+ReBAR → 单 ReBAR) 是区分这两者的关键。

## 对 workaround 的预期

- `(SS+ReBAR → 单 ReBAR)`：休眠态是 32G，恢复写 pair（1G select）
  匹配 ReBAR 形状；若活，说明 pair 在 32G 冻结态上可恢复，单 SS/stock
  跨到 ReBAR 的死是状态不一致。
- `(SS+ReBAR → 单 SS)`：不带 pair，按本格与 16:43 的结果，预计救不了
  32G 冻结态；只作补充实测。
- `(SS+ReBAR → SS+ReBAR)`：形状匹配但历史死格；若 workaround 活而
  这格死，则 TX+pair 同 boot 是独立问题。

## 安全

- 挂死后完全断电，不在同会话重试；自动重启走 cold boot。
- 只归档 loader 文本日志与配置；没有改 ESP/NVRAM/GPU 固件。
