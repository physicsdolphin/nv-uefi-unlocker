# Linux OVR 热重载：机理与 #555 现场证据

[English](linux-ovr-hot-reload.en.md) · [FAQ Linux OVR 操作流程](faq.md#ovr-linux)

本文是 [FAQ：Linux 上怎么做 OVR TPC 解锁](faq.md#ovr-linux) 的机理与实测补充，不是第二套操作
命令。现行的一键事务是 `tools/diag-unlock.py --ovr-race`（#556 起）：它把停服务、卸载模块、
secondary bus reset、修 PCI CMD、OVR race、按序重载与验证串成一条命令；操作步骤、前提和
边界以 FAQ 为准。

## Loader 侧前提（`tx.ini` 怎么写）

系统内 race 能成功的前提是 UEFI loader 在这个 boot 里已经把所需门打开并留在解锁值。当前主线（rc6+）的默认 Ada 6 写载荷 `v67-ad102-four-plm.bin`（SHA-256 `703f922c…`，`fnv1a32=0xbb7366d9`）打开 `FEAT_PLM`、`XVE_PLM`、`RECONFIG_PLM(0x8200d8)`、`FEAT_PLM_0(0x823800)`、`XVE_D4_PLM(0x88fec)` 和 `XVE_D0_PLM(0x88fe8)`；loader 写入 `SS0=0x88888888`、`SS1=0x8` 并保持门 open 交棒。具体配置边界：

- **`relock` 不要启用**：它会在 post-FLR 关闭 `FEAT_PLM`，Linux `--ovr-race` 的 preflight 会直接拒绝。
- **`tpc_unlock` / `tpc_lock` / `gpc_unlock` / `ring_enum` 留空**：这些是 Turing loader TPC-EDIT 路径，不是 OVR 配置；在 Ada 上 `tpc_unlock`/`gpc_unlock` 会被 `UnlockUnsupported` 隔离跳过，`tpc_lock` 写入的 `OPT/CTRL` 位也会被 OVR plan 拒绝。
- **`rebar` 省略或 `rebar = 0/0`**：Linux 完整事务会做 SBR，SBR 清除 reset 域里的 XVE ReBAR pair，loader 写的 ReBAR 不会保留；`quadro` 默认 ON 独立于 OVR（不需要时可 `quadro = false`）；`acpi_patch` 不是 OVR 前提。
- **Linux preflight 门槛**：`RECONFIG_PLM==0xffffffff`、`FEAT_PLM==0xffffffff`、`SS0==0x88888888`、`SS1==0x8`，且 12 个 `GPC_OVR` 槽无残留；Windows 单卡 `ssdiag --ovr-race` 的直接门槛主要是 family 与 `RECONFIG_PLM`/OVR 状态，不同时强制 FEAT/SS。

完整的 `tx.ini` 键说明、最小模板与现场 profile 见 [tx-ini OVR 配置指南](tx-ini.md#ovr-race)；操作步骤与边界见 [FAQ Linux OVR](faq.md#ovr-linux)。

## 为什么 loader 之后 CUDA 仍只认 20 SM

UEFI loader 在固件阶段打开的 `FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8` 和
`RECONFIG_PLM(0x8200d8)=0xffffffff` 位于常开岛（AON），FLR/SBR 后仍然存活（diag 仍报
`VERDICT: UNLOCKED`）。但 **TPC RECONF 的 `GPC_OVR` 覆盖必须发生在 nvidia 驱动（GSP）枚举
拓扑的窗口内**（三阶段 OVR sandwich，即 `--ovr-race` 实现的路径）。Linux 正常开机时驱动已经
按 stock 拓扑（10/12 TPC = 20 SM）完成枚举；之后再在寄存器层写 OVR，CUDA/NVML 不会重新数
SM。因此在同一 boot 内需要：停掉占用者与会拉回驱动的服务 → 卸载模块 → **secondary bus
reset** → 在驱动重新绑定的窗口跑 OVR race → 按 #237 顺序重载并验证。

## #555 现场对照

环境：AD107 RTX 4050 Laptop（`10de:28a1`，BDF `0000:01:00.0`），Ubuntu 26.04.1 /
kernel 7.0.0-56-generic，nvidia 620.85.02（open kernel module，GSP 激活），loader
v2.3.0-rc7。静态拓扑 10/12 TPC：`GPC0.TPC0` 为 plain `[REC]`（可经 OVR 恢复），
`GPC1.TPC0` 为 `[DEF]`（protected，不可恢复），因此上限是 **11/12 TPC = 22 SM / 2816
CUDA cores**。同一 boot 只改变卸载后的复位步骤：

| 步骤 | 寄存器层 | CUDA `multiProcessorCount` | 结果 |
|---|---|---|---|
| 无 reset（纯 `modprobe -r` + 重载） | 11 TPC | 20 | `TOPO WARN: GR unit GPC0 TPC_COUNT=3 != STATUS_OPT_TPC_GPC active=4`（GPC1 对称） |
| 仅 FLR（`reset_method=flr`） | 11 TPC 残留 | — | race 失败：`T_gsp marker 0x08000800 not detected before --sync-timeout-ms 20000`（WPR 停在 `0x08000800`）——FLR 没有触发完整 GSP reset |
| **secondary bus reset** | 11 TPC | **22（2816 cores）** | race OK，同 boot `Xid=0` |

结论：SBR 本身不是目的，它触发了一次完整的 GSP reset；只有 GSP 完整重走一遍，驱动在 GR
devinit 时才会接受 OVR 扩展后的拓扑。这也解释了只重载驱动时出现的 GR-unit 与 STATUS 计数
错位。

## 现场踩过且已纳入自动事务的坑

- `nvidia-cdi-refresh.service` 常因 `nvidia-ctk cdi generate` 失败处于 `Restart=on-failure`
  循环，每次重启都带 `--load-kernel-modules` 把 nvidia 拉回来，导致 race preflight 报
  `NVIDIA kernel module(s) already loaded ... bound to driver 'nvidia'`。必须连
  `nvidia-cdi-refresh.path` 一起停掉；同时把 `power/control` 设回 `on`，并用
  `NVreg_DynamicPowerManagement=0x00` 关闭驱动 RTD3。
- 驱动卸载可能把 PCI command 从 `0x0007` 清到 `0x0003`（#472），此时 BAR0 读全 F 并报
  `BAR0 reads all ones`；自动事务在 post-reset 读取前先修复并读回 MEM+BME。
- 上次 race 残留的 `GPC_OVR` 会让下一次 plan 以 `already overrides RECONF bits` 拒绝；
  必须检查全部 12 槽（`0x820a40 + 4*g`，`g=0..11`），不能只清 GPC0。
- `reset_method` 应恢复原值（例如 `flr bus`），不是一律写 `default`；上游桥有无关从设备时
  SBR 会连带重置它们，自动事务会拒绝并回退父桥 `reset_subordinate`（同样做拓扑门控）。
- 重载顺序按 #237：`nvidia` → `nvidia_modeset` → `nvidia_uvm` → `nvidia_drm modeset=1
  fbdev=1`；原模块集若含 `nvidia_peermem` 也一并恢复。
- 在 blacklist 或 `alias nvidia off` 的机器上，trigger 需走
  `modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00`；自动事务自己的重载会
  自动重试 `-C /dev/null`。

## 关联

- [#555 报告与完整日志](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/555)
- Linux OVR 操作与边界：[FAQ](faq.md#ovr-linux)
- Loader 侧前提与 `tx.ini` 配置：[tx-ini OVR 配置指南](tx-ini.md#ovr-race)
- Linux OVR 先例与机制：[issue391-ad106-2805-linux-ovr](evidence/issue391-ad106-2805-linux-ovr/README.md)（#391）
- AD104 Linux 先例：[issue237-2786-ad104-linux-ovr-1228](evidence/issue237-2786-ad104-linux-ovr-1228/README.md)
- `_bound_driver_name()` 修复：[PR #392](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/392)
- SBR 与 AON 存活：[RELEASE-NOTES-2.3.0-rc6](../release/RELEASE-NOTES-2.3.0-rc6.md)
