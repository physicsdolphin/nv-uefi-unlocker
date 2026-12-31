# 联想 83DF（Y9000P IRX9）RTX 4060 Laptop 混合模式掉锁调查报告

日期：2026-12-31
机器：Lenovo 83DF，BIOS N0CN24WW（2024-06-06），i9-14900HX，RTX 4060 Laptop `10de:28e0`（AD107），驱动 596.21，Win11 23H2
工具：nv-uefi-unlocker v2.3.0-rc6，ssdiag 0.9.13

## 1. 本机已做过的事与结果

| 轮次 | 配置 | EFI 事务 | 进 Windows 后 GEMM（每时钟 / 锁定上限） | 结论 |
|---|---|---|---|---|
| 1（01:21） | 混合，默认 | 全绿 | FP16 0.98× | 掉锁 |
| 2（01:34） | 混合 + `EnableRuntimePowerManagement=0` | 全绿 | FP16 0.98× | 掉锁 |
| 3（01:43） | 混合 + RTD3=0 + `mode scan` | 全绿；扫描 18 表 2 靶（`PEG1.PXP_._OFF`、`PC00.GC6I`） | 未测 | 只读 |
| 4（01:48） | 混合 + RTD3=0 + `mode all`（full_nop） | 全绿；`ACPI-AUTO: FINAL 2/2 verified by read-back` | FP16 0.98× | 掉锁 |

ssdiag 每次都是 `StartService failed: win32 31`，没能读到 canary / SS 的系统内读回值。

## 2. 新版本

| 版本 | 日期 | 与本机相关的内容 |
|---|---|---|
| v2.3.0-rc7（pre-release，最新） | 2026-12-30 | 主线新增 Turing 整组 GPC 解锁（与 Ada 无关）；#409 ACPI `_OFF` 根端口锚定加严（只会让补丁更保守，不会多封路径）；ssdiag 0.9.14（#388 清理残留服务，StartService 失败时给提示） |
| v2.2.1 | — | 仍是最新稳定版 |

结论：rc7 对 AD107 混合掉锁**没有新的修复**。值得换的只有 ssdiag 0.9.14（失败时的提示更好）。loader 留在 rc6 即可。

## 3. 最直接的先例：同型号机器 D#284

讨论区 [D#284](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/284)：**Lenovo Legion Y9000P IRX9（83DF）、i9-14900HX、RTX 4060 Laptop `10de:28e0`**，与本机型号完全相同（对方 BIOS N0CN32WW，比本机 N0CN24WW 新）。

- 混合模式 + `EnableRuntimePowerManagement=0`：EFI 交棒时 `canary=intact`、SS 全对；进 Windows 后 ssdiag 读到 `CANARY: cleared + SS gone`，PLM 回到 `0xffffff8f`，即**整域复位或断电**。采样时显卡和根端口都处于 D0，说明复位发生在更早的时刻。
- 独显直连：同一个 U 盘、同一条启动路径，只改了显示模式，结果 `UNLOCKED` + canary intact。FP16 25.56 → 42.08（1.65 倍），持续负载下是 2.07 倍。
- 维护者判读：RTD3 键只能挡住驱动发起的运行时 D3，挡不住平台复位或 EC 断电时序。在这台机器上，**MUX 状态是决定性变量**。
- 维护者 12-17 建议这台机器试 ACPI `all`，但明确说"表集不同，只是候选，不是已知结果"。对方没有回报。**本机第 4 轮就是这个实验，结果是阴性。**

## 4. 同类机器汇总

| 机器 | 芯片 | 混合模式结果 | 来源 |
|---|---|---|---|
| ASUS G614JV | 28e0 | ACPI `all`（2 靶）→ 保住；S4 也保住 | FAQ / evidence |
| Lenovo Y9000K 2022 82TD | 2460 | `full_nop` 无效 → rc4 `guard`（3 靶，含 `POFF`）→ 保住；S4 也保住 | [#331](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/331) |
| Lenovo 83DF（D#284） | 28e0 | 只用 RTD3=0 无效；独显直连保住 | [D#284](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/284) |
| ASUS FA507UV | 28e0 | 混合掉锁；独显直连保住 | [#292](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/292) |
| ThinkBook 16+ 21LE | 28a0 | RTD3=0 + 手写 5 处 ACPI 补丁 `FINAL 2/2`，仍 canary cleared | [#461](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/461)（未解） |
| Legion Y7000P 82RC | 25e2 | USB4 抑制 / RTD3 键 / ASPM 三种都无效；独显直连保住 | [#314](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/314) |
| 机械革命 G16 | 28a0 | 运行期空闲掉锁 → CUDA 常驻保活 + ASPM 关，12 分钟内 6/6 保住 | [D#229](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/229) |

规律：联想混合本是这个项目里最难处理的一类，多台在补丁之后仍然掉锁。#331 是唯一一台靠 ACPI 补丁转绿的联想机，用的是 rc4 起才有的 `guard` 方法，而且那台机器多一个 `POFF` 靶。

## 5. ssdiag `win32 31` 的原因：腾讯 ACE 反作弊

[#388](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/388) 里有 3 位用户独立证实：`ACE-BOOT`（Anti-Cheat Expert）驱动运行时，ssdiag 自带的 pmxdrv 驱动就起不来，报 31。执行 `sc stop ACE-BOOT` 后 ssdiag 立即正常，再 `sc start ACE-BOOT` 恢复。其中一例是 4090 + 0.9.14。

本机：`ACE-BOOT` 启动方式为 `SYSTEM_START`，当前 `RUNNING`，与上述情况一致。另有火绒，但没有证据表明它会拦截。

已准备：
- `E:\Study_Resource\nvuu-rc7\ssdiag-x86_64-windows-0.9.14.exe`：SHA-256 `28173cce…7c0c`，与 rc7 发布页一致。
- `E:\nvuu-ssdiag-check.cmd`：申请管理员权限 → `sc stop ACE-BOOT` → 运行 ssdiag 0.9.14，输出存到 `nvuu-docs\ssdiag-时间.txt` → `sc start ACE-BOOT`。不修改 ACE 的启动类型，最坏情况是重启一次就恢复。

## 6. 下一步怎么设置（按顺序）

### 6.1 先弄清楚解锁是什么时候丢的（必须先做）

我前几次测算力都是在开机约 2 分钟后，有两种可能分不开：

- (a) **交棒或驱动加载时就复位了**（D#284 同型号的情况，canary 被清掉）；
- (b) **空闲约 2 分钟后才被断电清掉**（D#229 的情况，未保活时空闲约 2 分钟就掉）。

做法：U 盘里保持 `mode all`，混合模式 → 从 U 盘启动 → **一进桌面马上**双击 `E:\nvuu-ssdiag-check.cmd` → 等 3 分钟、不碰独显，再双击一次。

| 两次读数 | 含义 | 对应办法 |
|---|---|---|
| 第一次 `UNLOCKED`，第二次 `cleared` | (b) 空闲断电 | 6.2 CUDA 保活 |
| 第一次就 `cleared + SS gone` | (a) 交棒后整域复位，与 D#284 相同 | 6.3 |
| 两次都 `UNLOCKED` | 已经保住了，之前是测试方法的问题 | 直接用 |

### 6.2 如果是 (b)：开机自启 CUDA 保活

参照 D#229：开机时用计划任务（SYSTEM 账户、开机触发）常驻一个 CUDA 小程序，每 5 秒提交一次 kernel；再把 PCIe ASPM 关掉。独显仍是 P8 / 约 1.5 W，不会明显增加功耗。
已知副作用：D#229 有用户反馈，保活进程在关机时让 nvlddmkm 蓝屏（0x7E），表现为"点关机后又自己开机"。用之前要知道这一点。

### 6.3 如果是 (a)：混合模式目前没有已验证的办法

- **独显直连**：同型号 D#284 已证实能保住，是唯一已验证的路线。
- **HDMI 诱骗器**（低成本、可逆）：插在独显直出的视频口上，Windows 里选"复制"或"扩展"。#224 在神舟机型上证实有效，联想 83DF 还没有记录，可以试。
- **ACPI `guard`**：本机扫描结果是 `EXPLICIT RESULT: no conflict - explicit _EJ* path bypasses`，按 tx-ini.md 的说明，这种情况下 guard 只做公开门、不复制表，**效果等同于已经试过的 full_nop**，不建议再试。
- **报 issue**：把这份报告、`G:\loader.log`、`G:\acpi\` 和 ssdiag 输出发到 D#284 或新开 issue。83DF 的 ACPI 表转储加上补丁后仍复位的数据，正是维护者 12-17 提到的"缺失数据"。

### 6.4 网上其他注册表办法（判断：对本机作用不大）

`RMDisableRtd3=1`、设备实例 `Device Parameters` 下的 `D3ColdSupported=0` / `D3ColdEnabled=0`、`PnPCapabilities=24`、ASPM 关。依据：[#126](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/126) 和 [#314](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/314) 中这几项单独用都无效；D#284 同型号采样时显卡和根端口都处于 D0，丢锁不是 D3cold 策略造成的。ASPM 关只在 6.2 的组合里有意义。

## 7. 来源

- Release 列表 / rc7 说明：`gh release list/view -R physicsdolphin/nv-uefi-unlocker`（本地副本 `nvuu-docs/gh/rc7.md`）
- [D#284](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/284)（同型号 83DF），[D#229](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/229)（保活）
- [#388](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/388)（ACE 与 win32 31），[#331](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/331)，[#292](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/292)，[#461](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/461)，[#314](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/314)，[#126](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/126)，[#441](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/441)
- 项目 `docs/faq.md`、`docs/tx-ini.md`（本地副本在 `nvuu-docs/`）
- [Lenovo Legion Toolkit](https://github.com/BartoszCichecki/LenovoLegionToolkit)，[NVIDIA open-gpu-kernel-modules #730](https://github.com/NVIDIA/open-gpu-kernel-modules/issues/730)（Legion D3cold 行为），[NVIDIA RTD3 文档](https://download.nvidia.com/XFree86/Linux-x86_64/610.43.03/README/dynamicpowermanagement.html)

## 8. 重配 ACPI 补丁（02:10）

### 8.1 补丁后的读回（ssdiag 0.9.14，停掉 ACE 后正常运行）
01:48 开机（`mode all`，`FINAL 2/2`），02:03 和 02:04 两次读回都是 `VERDICT [ada]: NOT_UNLOCKED`、`CANARY: cleared + SS gone`；PLM 为 `0xffffff8f`，SS0/SS1 为 `0x04403030`/`0x3`；显卡和根端口 00:01.0 都处于 D0。这是整卡复位的特征，与 D#284 相同。两次读回离开机已约 15 分钟，所以分不出是交棒时丢的还是空闲时丢的。

### 8.2 漏封的路径：`PEG1.POFF`
用 iasl 20260408 反编译转储下来的 18 张表：
- `ssdt-0f`（305 B，LENOVO CB-01）：`PEGP._OFF` → `\_SB.PC00.PEG1.POFF()`
- DSDT `VDOF(Arg0, Arg1)`：Case 2 / 1 → `PEG1.POFF()`，被各 PowerResource 以 `VDOF (RSPT, RSPI)` 调用
- `ssdt-08` 的 `PEG1.POFF`（@0x2486，方法体 160 B）：先 `PIN.ON(RSTG)` 拉低复位脚，再 `PIN.OFF(PWRG)` 断开供电。这是一条**独立于 `PXP_._OFF` 的完整断电序列**，loader 的 `mode all` 分类器没有识别出来。
- 与 #331（Y9000K）v2 漏封的路径一模一样：305 B 包装表 + DSDT `VDOF` 两条活路径，那台机器 v2 加封 `POFF` 后转绿。

### 8.3 新描述符（三处编辑，偏移形态）
文件：`G:\tx-acpi-patch.txt`（副本 `E:\Study_Resource\nvuu-acpi\tx-acpi-patch-83df-v2.txt`；上一版 `mode all` 备份在 `tx-acpi-patch.mode-all.bak`）

| 表 | sha256（前 12 位） | 编辑 |
|---|---|---|
| ssdt-08 | `35659ec878b2` | `PXP_._OFF` @0x20b7（366 B）、`POFF` @0x248e（160 B）→ `Return(0)+NoOp` |
| ssdt-0b | `b82047f553d1` | `GC6I` @0x11c6（110 B）→ `Return(0)+NoOp` |

校验：
- 两张表的 sha256 与 01:48 loader 日志里 `PASS SSDT/CB-01 sha256 …` 的原表哈希一致，说明转储的就是实际在用的表。
- 只打 PXP 一处时，补丁后哈希为 `6e3b19d921cb`；只打 GC6I 时为 `51186ed26a9c`，都与 loader 上次 `mode all` 的结果逐位一致。所以生成器产出的编辑，和 loader 自己打过并读回校验通过的编辑完全相同。
- 合并 PXP + POFF 之后的 ssdt-08 经 iasl 反编译解析正常，`POFF` 变成 `Return (Zero)` + `Noop`。
- 生成器的嵌套定义检查报了 `PackageOp` 误报（实为 `CondRefOf` 操作码 `5B 12` 的第二个字节），#331 的 POFF 也是同样的字节，所以用了 `--force`。
- 格式照 #331 的 `tx-acpi-patch-v2.txt`：两个 `table SSDT CB-01` 块靠 sha256 区分，不写 `mode` 行（缺省就是 patch）。

### 8.4 风险与回退
- 封住 `POFF` 后，独显在混合模式下不会再断电，Legion Zone 的纯核显模式或热切换可能失效（#331 同样如此），耗电会增加。
- 只在**混合模式**下生效：独显直连时 BIOS 加载的表不一样，哈希对不上，loader 会拒绝打补丁、零写入，这在预期之内。
- 如果表的哈希或旧字节对不上，loader 会拒绝并且一个字节都不写；写入后读回校验失败会自动回滚。
- 撤销方法：删掉 `G:\tx-acpi-patch.txt`，或者正常开机不走 U 盘。补丁只在内存里，每次开机都要重新打。

### 8.5 结果（02:13 开机，三处编辑）
- loader：`ACPI-PATCH: PASS SSDT/CB-01 35659ec878b2..->1b565c5b78c6.., 2 edit(s)`、`PASS ... b82047f553d1..->51186ed26a9c.., 1 edit(s)`、`FINAL 2/2 verified by read-back`。补丁后的哈希与离线预合成的结果一致，说明三处补丁都按预期打上了。
- 02:34（开机后约 21 分钟）测 GEMM：FP16 31.51 TFLOPS，每时钟是锁定上限的 0.98 倍，结论 **LOCKED**。显卡 `Status OK`，没有掉出设备列表。
- 本次开机后没有跑 ssdiag，所以分不出解锁是交棒时丢的还是之后空闲时丢的。
- 结论：把 `PXP_._OFF`、`POFF`、`GC6I` 三条 AML 断电路径全部封住，混合模式下仍然掉锁。与 #461（ThinkBook，5 处补丁仍 cleared）的情况相同。复位源很可能不在 ACPI 表里，比如 EC/SMI 直接断电，或者 Windows 接管显示路径时触发的复位，**这已经超出 ACPI 补丁的能力范围**。
