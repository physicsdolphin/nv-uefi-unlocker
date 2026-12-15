# TU106 台架：rebar rung-0 只读探针 + SS 解锁同 boot（2026-12-10）

## 配置

- 机器：Z170-A + RTX 2070（TU106 `10de:1f07`，BDF 01:00.0）。
- 二进制：v2.2.1 tx 构建，built 2026-12-10 00:53:49，SHA-256
  `ba78afa43c4c11a32eee8089fb9cb6094c262ba17785bab0b0fa7fe76fdb507d`。
- `H:\tx.ini`（其余键为生产 SS 解锁配置，未改）：
  ```ini
  i_know_what_i_am_doing = 2
  output = normal
  wpr = small
  rebar = read
  rebar_then_tx
  ```
- 本轮代码新增：`rebar = read` 探针完成后若 `rebar_then_tx` 武装，**不再交棒**，
  落入原样的解锁事务（探针零 rebar 写）。单独 `read` 仍是探针后直接交棒。

## 读数（loader.log）

探针（rung 0，固件驱动仍绑定、未 claim）：

| 面 | 读数 | 说明 |
|---|---|---|
| cfg `0x88` LnkCtl/Sta | `0x11010043` | 普通 config 区，可读 |
| cfg `0x610` / `0xBBC` / `0xBC0` | UNSUPPORTED（打印值 0） | 扩展 config 路由在本固件仍不可用（既有结论复现） |
| mmio `0x88088` | `0x11010043` | 与 SAMPLE 块一致 |
| mmio `0x88610` FB override | `0x00001001` | 厂值形状（field[10:7]=0，无覆盖） |
| mmio `0x88BBC` BAR1 cap | `0x00001c00` | 仅 64/128/256M 档（stock） |
| mmio `0x88BC0` BAR1 ctl | `0x00000801` | size_idx 8 = 256 MiB |

- 四个 MMIO 读全部存活，`REBAR-READ: complete - every access survived`；
  与同 boot 的 SAMPLE 逐位一致 → **固件绑定态下的 XVE 只读访问安全**（11-22 的
  soft-lock 类只在写/claim 路径）。
- 落穿：`REBAR-READ: probe complete with ZERO rebar writes; rebar_then_tx armed -
  falling through to the unchanged unlock transaction`。
- SS 解锁（未变）：`POST-BOOT`/`POST-GOP`/`HANDOFF-OUT` 全绿——
  `FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0`、
  canary intact、`FINAL: transaction complete`、`unlock=true`。

## 对下一轮 pair 的影响（重要）

本轮枚举到 BAR1 base = `0xc0000000`（3 GiB，最大 2 的幂因子 = 1 GiB）。
2026-12-06 的基址对齐守卫会按 **target select** 检查：

- `11/9`（2 GiB select）→ 被 `REBAR: REFUSED`（2 GiB 不整除 1 GiB 因子）；
- `10/9`（1 GiB select）→ 通过；历史轮十五实测 select 10 仍由 Windows 按广告
  重仲裁到 32G。

因此在当前代码下，本台架下一轮 pair 应使用 **`10/9`**，而不是旧的 `11/9`；
若坚持 `11/9`，需要重新评估守卫的前提（D#324 的"Windows 不搬低基址"与
Z170-A 上 Windows 按广告重放置的差异）。本轮为 read 臂，未跑 Stage A
`PLATFORM-*` 预检（该预检只在 pair 臂运行）。
