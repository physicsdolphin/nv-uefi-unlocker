# TU106 S4 恢复挂死：pci.sys early-restore 路径静态分析（2026-12-12）

> 范围：本机 Z170-A + RTX 2070（TU106 `10de:1f07`）的
> “SS + ReBAR 冷启动全绿、S4 休眠恢复黑屏内核态挂死”问题。
> 本文只做静态反编译与现场只读证据；没有 GPU 写、没有改引导项。
> Windows 二进制/PDB 不入 git，工作目录 `D:\tmp\s4-hang\`。
>
> **2026-12-16 后续（S4 已解决）**：Stage B 把 BAR1/父口窗口在 EFI 时放到
> 与 Windows/hiberfile PnP 态一致的 32G 高位几何后，明交棒 32G 态连续
> 两次 S4 休眠恢复 normal；证据
> [rebar-place-bench-1216](../rebar-place-bench-1216/README.md)。
>
> **S3 不在这条修复覆盖内（2026-12-26）**：S3 恢复不经过 UEFI/loader，
> 不会重放几何；当前 `rebar = auto` 8 GiB 配置进 S3 成功后恢复 0x116，
> 业主判断=S3 丢 XVE；见 [tu106-s3-xve-loss-1226](../tu106-s3-xve-loss-1226/README.md)。

## 0. 输入与版本

| 文件 | 版本 | SHA-256 |
|---|---|---|
| `pci.sys` | 10.0.26100.6899 | `9350c0dc…2fe43b` |
| `ntoskrnl.exe` | 10.0.26100.10068 | `1f645b1a…f4ada` |
| `dxgkrnl.sys` | 10.0.26100.10068 | `6b7a6ed7…bd0882` |
| `nvlddmkm.sys` | 32.0.16.2101（621.01） | `3f8d3349…ba2ab4` |

`pci.sys`/`ntoskrnl`/`dxgkrnl` 用微软公开 PDB；`nvlddmkm` 无公开 PDB，
只有 50,764 个函数、93 个命名符号，本文对它的结论只到字符串/候选函数级。

## 1. S4 恢复的调用链（已钉死）

`ntoskrnl!PopHiberCheckResume`（`0x140b72540`）在 hiberfile 恢复上下文时：

```
mov rax, cs:off_140E00A20      ; HalPrivateDispatchTable+0x230
mov ecx, 5
call _guard_dispatch_icall_no_overrides
```

`HalPrivateDispatchTable+0x230` 在 `pci.sys!DriverEntry`（`0x140089243`）
被填成 `PciEarlyRestoreResources`。所以 S4 恢复的入口是：

```
PciEarlyRestoreResources(5)                         pci!0x140023d30
  -> PciEarlyRestoreResourcesInternal(3, 1)         pci!0x140023d84
       -> PciEarlyRestoreSkipAllowed(3)             pci!0x1400194cc
       -> 若 false：遍历 segment/bus/device
            PciEarlyRestoreBus(bridge)              pci!0x1400237dc
            PciEarlyRestoreDevice(endpoint)         pci!0x1400239d0
```

`HalpAcpiPostSleep`（`0x140b7e600`）也引用同一个指针，但只在
`!HalpResumeFromHibernate` 时用 `((sleep_state>>8)&0xF)+1` 调用；它不是
S4 主路径，S4 主路径是 phase 5。

## 2. 关键开关：`PciEarlyRestoreSkipAllowed`

`PciEarlyRestoreResourcesInternal` 开头先调用 `PciEarlyRestoreSkipAllowed(3)`；
返回 true 就直接 `return 0`，**不遍历任何 bridge/device**。

`PciEarlyRestoreSkipAllowed` 只遍历 `PciEarlyRestoreList`：

- 列表项来自 `PciDevice_DeviceUsageNotification`（`pci!0x140074ad0`）：
  仅当 `InPath`（`*(BYTE*)(stack+8)`）为真、设备不是 bridge、usage type
  为 2（hibernation）或 3（dump）时才加入，mask 分别为 2/4。
- `PciGetDebugPorts`（`pci!0x14008a518`）额外加入 debug port，mask 1。
- 对每个匹配当前 phase 的列表项，以下任一条件成立就返回 false（必须恢复）：
  - `phase==4` 且设备不在 D0；
  - PMCSR 的 power state 为 D3；
  - bus master 没开；
  - `PciType0/1_GetResources` 当前资源与休眠保存值（`dev+240`）不同。

反过来：**列表里所有设备都健康时，整个 early restore 被跳过**。
这不是“只跳过列表设备”，是跳过所有 bridge 和 endpoint。

### 为什么 GPU 通常不在这个列表里

`IRP_MN_DEVICE_USAGE_NOTIFICATION` 的 `InPath` 只对“hiberfile/dump 文件
I/O 路径上的设备”为真。GPU 不是 hiberfile 的存储路径设备。`dxgkrnl` 的
`DpiFdoDispatchPnp`（`0x14025dc80`）case `0x14` 确实把该 IRP
`IoForwardIrpSynchronously` 下发给 PDO，但 `pci.sys` 只在 `InPath` 为真时
把设备加入列表；因此 display 栈收到 IRP ≠ GPU 进列表。

> 结论（静态）：S4 恢复时，只要 hiberfile 存储设备（以及 debug port）
> 状态正常，`PciEarlyRestoreSkipAllowed(3)` 很可能返回 true，GPU 的
> loader 改写完全不会被 pci.sys 修正。

## 3. 即使 early restore 执行，还有第二个洞

`PciEarlyRestoreDevice` 在 phase 5 的 `a3=1` 下会把每个“已使能”的设备送进
`PciEarlyRestoreExecuteRestore`（`pci!0x140023ba8`）。但该函数先做：

```
GetResources(dev, current)
if (PciIsSameResource(type, current, saved_at_dev+240)) {
    ... 最多补写 command bit 2 ...
    return 0;                     // 不调用 SetResources
}
Disconnect -> SetResources -> RestoreDeviceRegisters -> Connect
```

`PciType0_GetResources`（`pci!0x140012e30`）读 BAR 基址，但 BAR **长度**来自
设备对象里缓存的 descriptor（`PciResourceFromBar` 的 `a3+8`），不是每次从
硬件重新 sizing。于是存在：

- loader 只改 ReBAR size select、BAR1 **基址不变**（`0xc0000000` + 1G 是
  对齐的，不 floor）；
- 当前 descriptor 的 base 仍是 `0xc0000000`，长度仍是缓存的 32G；
- 与休眠保存的 descriptor 完全相等 → `ExecuteRestore` 直接返回，
  `PciType0_SetResources` / `PciResizableBarSetSize` 根本不执行。

`PciResizableBarSetSize`（`pci!0x14000fb40`）本身还有第三层：它用缓存的
capability mask 判断目标 size；mask 不含 32G 时静默返回 0，BAR 基址照写、
size 控制不写。这三层叠加的结果都是“PnP 认为 32G，硬件停在 loader 的
1G/2G”。

## 4. 本平台的窗口事实

现场（`docs/evidence/tu106-rebar-10-9-dual-1210/`）：

- Z170-A 固件静态父桥 prefetch 窗口：
  `[0xc0000000, 0xd1ffffff]`，288 MiB。
- loader `10/9`：BAR1 base `0xc0000000`，select 1G，advertise 32G。
  1G 已经超出 288M 的静态父桥窗口；loader 不写父桥窗口。
- Windows 冷启动重平衡后：BAR1 `0x2000000000`、32G，父桥
  `[0x2000000000, 0x28ffffffff]`（ssdiag live 读数）。
- hiberfile 里保存的 PnP 资源因此是 `0x2000000000/32G`。

S4 恢复 boot 如果 early restore 被跳过，硬件 BAR1 仍是 loader 的
`0xc0000000/1G`（或固件 stock），父桥仍是 288M；而 nvlddmkm 的恢复态
按 hiberfile 的 `0x2000000000/32G` 走。这不是“size 差一点”，是
**基址完全不在同一个 decode 窗口**。

nvlddmkm 621.01 里能看到与这条路径同名的字符串：
`SAVE_HIBERNATION_DATA`、`RESTORE_HIBERNATION_DATA`、
`SETUP_HIBERNATION_BUFFER`、`RMBar1RestoreSize`、`RMForceStaticBar1`、
`bar1: start 0x%llx size 0x%llx`。没有 PDB，暂不能把字符串钉到具体
D0/resume 函数；但它说明驱动确实有 BAR1 恢复/校验路径，和“按休眠态
基址访问”一致。

## 4.1 冷启动的 2–3 秒黑屏窗口（owner 现场，2026-12-12）

32G + SS 冷启动（暗交棒）时，owner 用硬盘灯和 Windows 欢迎音推断：

- Windows 已经到登录/欢迎阶段（声音已出），屏幕仍是黑的；
- 约 2–3 秒后屏幕才点亮到登录界面；
- 屏幕点亮后才接受键盘输入。

这条时间线的含义不是“显示晚一点”，而是：**登录阶段之后还有一段会阻塞
输入/会话的 GPU bring-up**，冷启动能在 2–3 秒内走完，S4 恢复走不完。
如果黑屏窗口里 Caps Lock 也无反应，那阻塞点在输入栈之前或持有全局锁，
不是单纯的显示管线；这与 S4 挂死时“Caps Lock 死、无鼠标”同构。

可能的解释：

- Windows 在冷启动枚举期把 BAR1 从 loader 的 `0xc0000000/1G` 重平衡到
  `0x2000000000/32G`，这段 rebalance + 驱动接管需要数秒；
- 或 nvlddmkm 在 D0 里做 32G BAR1 的映射/校验/页表建立，耗时数秒；
- 或两者叠加。S4 恢复不做 rebalance，驱动却按 hiberfile 的 32G 状态
  继续，于是同一段 bring-up 进入失败分支且没有超时。

这条观察把“纯 pci.sys 资源不匹配”升级为 **pci.sys 不修复 + nvlddmkm
bring-up 等待** 的组合：pci.sys 是触发器，nvlddmkm 的等待才是黑屏挂死
的直接形态。

判据（下次冷启动，零风险）：

- 在这 2–3 秒黑屏窗口里按 Caps Lock，看键盘 LED 是否切换。
  - LED 会切换 → 只是显示/登录 UI 延迟，输入栈没死；S4 的“Caps Lock
    死”是更早或更深的阻塞。
  - LED 不切换 → 冷启动这段窗口与 S4 挂死同构（输入栈/全局锁被
    GPU bring-up 挡住），只是冷启动最终等到了完成。
- 用 `8/7`（256M）和 `10/9`（1G）各冷启动一次，记录“欢迎音 → 屏幕亮”
  的秒数。延迟随 BAR1 size 增长 → BAR1 映射/重平衡；两者一样 →
  驱动初始化固定开销，和 size 关系不大。

## 4.2 明交棒 + ReBAR = 登录界面 100% 挂死（owner 现场，2026-12-12）

owner 补充：在这台机器上，**ReBAR + 明交棒 100% 在登录界面挂死**，
所以生产路径必须用暗交棒。这里的“明交棒”是
`loader/src/main.rs:761` 的 `FlagArm::RebarGop` 分支：

```
rebar pair 写完 -> config::FlagArm::RebarGop
  -> gop_native::recover(g.handle, gpu.pci, claim.initial_attrs)
```

`gop_native::recover` 不是简单 `ConnectController`：它从显卡自己的
option ROM 里取出厂商 GOP，`LoadImage` + `StartImage` 一个**新的 UEFI
显示驱动**，再绑定 console。也就是说，在 BAR1 还是 loader 的
`0xc0000000/1G`（父桥仍是 288M 静态窗口）时，这个 GOP 驱动已经
绑定并初始化了 GPU。暗交棒不启动这个驱动，所以显示管线保持固件
GOP 的旧状态，直到 Windows 的 nvlddmkm 接管。

这条现场事实说明：

- “ReBAR 后让任何显示驱动重新接管 GPU”本身就是高风险动作；明交棒
  把它提前到 Windows 之前，100% 挂；
- 暗交棒只是把同一次接管推迟到 Windows 登录阶段（2–3 秒窗口），
  冷启动因为 Windows 先做了 BAR1 重平衡而能过；
- S4 恢复不做重平衡，于是同一次接管在登录阶段永远过不去。

### H6：显示接管 + 未完成的 BAR1 分配 = 挂死

把 H1/H5 再推进一步：

> 只要在 BAR1 已 ReBAR 化、但父桥窗口/基址还不是 Windows 最终分配
> （`0x2000000000/32G`）时，让一个显示驱动接管 GPU（UEFI GOP 或
> nvlddmkm），就可能挂死。冷启动暗交棒能过，是因为 Windows 在
> nvlddmkm 接管前完成了重平衡；明交棒在 Windows 之前就让 GOP 接管，
> 所以 100% 挂；S4 恢复没有重平衡，所以登录阶段挂。

这条假设的直接判据：

- **明交棒 + `8/7`（256M select）**：如果不再挂，说明触发点是
  BAR1 aperture 超出 288M 静态父桥窗口；如果仍挂，说明是“GOP 在
  ReBAR 态下绑定”本身，与 size 无关。
- **明交棒 + ReBAR-only（不带 SS）**：如果也挂，SS 与显示接管无关；
  如果不挂，SS 事务与 GOP 接管有交互。
- **暗交棒冷启动 `8/7` vs `10/9` 计时**：2–3 秒延迟是否随 size 缩小
  而消失。消失 → 延迟主要是 Windows 重平衡；不消失 → 驱动初始化
  固定开销。
- **明交棒挂死时的 kernel dump**：这是 100% 复现，比 S4 恢复更容易
  抓栈；如果栈和 S4 一样落在 nvlddmkm/dxgkrnl 的显示接管，H6 成立。

## 4.3 Issue #335 的 8/7 vs 9/7+ 交叉验证（2026-12-12）

issue #335 的 reporter（另一块 TU106 2070，Z390 级平台，BAR1 base
`0x4050000000`）刚给出四组结果：

| 配置 | loader 写入 | 结果 |
|---|---|---|
| `8/7` | select 256M（无 floor），advertise 8G | 进 Windows，但无显示、Device Manager Code 43；ssdiag 显示 BAR1 仍为 `0x4050000000-0x405fffffff`（256M），config-space ReBAR mask 仍是 stock `[256M/128M/64M]` |
| `9/7` | select 512M，floor 到 `0x4040000000` | Caps Lock/Num Lock 死，硬挂 |
| `10/8` | select 1G，floor 到 `0x4040000000` | Caps Lock/Num Lock 死，硬挂 |
| `11/9` | select 2G，floor 到 `0x4000000000` | Caps Lock/Num Lock 死，硬挂 |

关键不是尺寸：`9/7` 只有 512M，比 `10/8` 的 1G 小，但它已经硬挂。
关键也不是“ReBAR 是否写成功”：`8/7` 的 ssdiag 显示 ReBAR 根本没留在
Windows 里（mask 回到 stock），却至少没有硬挂。

四组数据的共同变量是**BAR1 窗口与当前父桥窗口的包含关系**：

- `8/7`：256M @ `0x4050000000`，落在父桥窗口
  `[0x4050000000, 0x4061ffffff]` 内 → 不硬挂（但 GPU Code 43，
  不是可用的 ReBAR 结果）；
- `9/7`：512M @ floor `0x4040000000`，窗口
  `[0x4040000000, 0x405fffffff]` 的**前 16M 落在父桥窗口起点之下**，
  且 BAR3 `0x4060000000` 在窗口外 → 硬挂；
- `10/8`/`11/9`：同样 floor 到父桥窗口之下/之外 → 硬挂。

也就是说，**“BAR1 aperture 是否被当前父桥窗口包含”比“BAR1 多大”更
决定硬挂**。这正好解释本机：

- Z170-A 冷启动 `10/9`：1G @ `0xc0000000`，起点在 288M 静态父桥窗口
  内，但终点 `0x100000000` 超出 `0xd1ffffff`；loader 用暗交棒且跳过
  NVIDIA display 的 CHAIN reconnect，Windows 冷启动重平衡把父桥扩到
  32G，所以能过；
- 本机 S4 恢复：没有重平衡，BAR1/父桥仍是 loader 的中间态，Windows
  的显示接管在“不包含”的窗口上发生 → 黑屏挂死；
- reporter 的 `9/7+`：loader/handoff 阶段就碰到不包含的窗口 → 更早
  的 Caps Lock 死。

这把 H6 从“未完成 Windows 最终分配”收窄为更可操作的判据：

> **在任何 PCI/显示 reconnect、枚举或接管发生前，BAR1 窗口必须被
> 当前父桥窗口完整包含；否则可能硬挂。** Windows 冷启动的重平衡
> 是把这个条件修好；S4 恢复的 early-restore skip 是不修；loader 的
> CHAIN reconnect 则是在修好之前就碰它。

`8/7` 的 Code 43 也提醒：**“不硬挂”不等于“可用”**。256M 虽然被
父桥包含，但 Windows 没有把 ReBAR 留在设备上，驱动仍然失败；不能
把 8/7 当成 32G 的替代修法。

> **Boot-type correction（owner 2026-12-12）**：除挂死后的自动重启外，本档
> 所有实验启动都是 **休眠恢复（S4 resume）**，不是 cold boot。
> `REBAR: entry PMCSR=... state=D0 - cold-POST shape` **不是冷启动证据**：
> 这台机器 S4 恢复时固件会把 GPU 重新 POST 到 D0，PMCSR 门无法区分
> cold/resume。文件名里的“冷启动”是当时的标签，不是 boot type。唯一的
> cold boot 是挂死后的自动重启（挂死后 hiberfile 不可继续）。

## 4.4 第一轮组合（2026-12-12 05:44–05:47，owner 现场）

三份日志：冷启动双解锁、S4 恢复（rebar read）、挂死后自动重启。

### 休眠恢复（05:44，10/9 + rebar_then_tx，暗交棒；不是 cold boot）

```
REBAR: BAR1 base 0xc0000000 (cfg 0x14=0xc000000c 0x18=0)
REBAR: mmio 0x88610 wrote 0x00000c80 -> readback OK
REBAR: mmio 0x88bbc mask 0x000ffc00
REBAR: mmio 0x88bc0 wrote 0x00000a01 (size_idx 10) -> readback OK
...
CHAIN-BOUNDARY: StartImage enter
```

已知的双解锁路径（本 boot 是 resume；loader 重放 pair+TX），成功交棒。

### S4 恢复（05:47，rebar = read + rebar_then_tx + reconnect = on）

恢复 boot 的 `REBAR-READ` 是决定性的：

```
REBAR-READ: cfg 0x610 = 0x00000000
REBAR-READ: cfg 0xbbc = 0x00000000
REBAR-READ: cfg 0xbc0 = 0x00000000
REBAR-READ: mmio 0x088610 = 0x00001001   (stock enable)
REBAR-READ: mmio 0x088bbc = 0x00001c00   (stock 3 sizes)
REBAR-READ: mmio 0x088bc0 = 0x00000801   (size_idx 8 = 256M)
REBAR-READ: probe complete with ZERO rebar writes; rebar_then_tx armed
...
HANDOFF-PCI gpu cfg00-1f: ... de000000 c000000c 00000000 d000000c
```

也就是说，S4 恢复的 EFI 侧 GPU 是 **stock 256M @ `0xc0000000`**；冷启动时
Windows 分配的 `0x2000000000/32G` 没有在 EFI 侧保留。随后 loader 仍跑了
TX（SS 解锁）和 `NATIVE-GOP: recovery`（因为 `reconnect = on`），
`CHAIN-BOUNDARY: StartImage enter` 正常到达；挂死发生在 **Windows 登录界面
显示初始化**（owner 文件名与现场），不是 loader 内部。

### 关键含义（这组测试的变量是 read + TX + bright，不是配置错误）

- loader 的 ReBAR pair **不是唯一原因**：这次 pair 零写，仍然在登录显示
  初始化挂死；但 TX（SS + claim/SBR）和 native-GOP recovery 都执行了，
  所以这组结果只能排除 pair，不能单独归因于“冻结态”，也不能单独归因于
  bright。下一组必须把 bright 关掉，才能把 TX/冻结态分离出来。
- 即使写 pair，10/9 只会把 BAR1 设成 1G @ `0xc0000000`；它**无法重建**
  hiberfile 里的 `0x2000000000/32G`。loader 当前只写 size select，不写
  BAR1 base，也不写父桥窗口；Windows 冷启动的 rebalance 结果不是 loader
  能复现的。
- 因此“resume 跳过 pair”不是充分修法：跳过 pair 时硬件是 stock 256M，
  hibernated PnP 仍是 32G；写 pair 时是 1G/2G @ 3G，仍不是 32G @ 128G。
  两条路都和 hibernated 资源不一致。
- 这组日志还给出一个干净的事实：恢复 boot 的 `REBAR-READ` 在 **任何写
  之前** 就是 stock `0x1001 / 0x1c00 / 0x801`，说明 S4 断电后 32G/SS 的
  易失状态没有在 EFI 侧保留。挂死发生在 `StartImage` 之后的 Windows
  登录显示初始化，不是 loader 内部。

### 挂死后自动重启（loader.log，05:47:42）

`rebar = read + rebar_then_tx + reconnect = on`，但 `GOP-PROBE: locate
failed: NOT_FOUND`，所以没有 native-GOP；SS 事务跑完，`StartImage` 到达。
这至少说明“read + SS + 暗交棒”的冷启动交棒本身可以完成；它不是 S4 恢复
的对照。

### 下一组隔离（按 owner 的实际组合，不是配置错误）

05:47 的恢复 = `read + TX + bright`；pair 已排除，剩下 TX 和 bright。
下一组用同一恢复路径，只把 bright 关掉：

1. 冷启动 `H:\tx.ini.cold-10-9`（10/9 + TX + dark）重建 32G+SS 态；
2. Windows 内把 `H:\tx.ini.resume-read-dark` 覆盖为 `H:\tx.ini`
   （read + TX + `reconnect = off`）；
3. S4 休眠 → H 盘恢复。

判据：

- 活 → bright handoff 是杀手；下一步再拆 TX（`resume-readonly-dark`）。
- 登录显示初始化仍死 → TX/32G 冻结态；下一步用
  `H:\tx.ini.resume-readonly-dark`（read only，无 TX，dark）做纯零写。

### 设计层结论

恢复 boot 的 `REBAR-READ` 在任何写之前就是 stock
`0x1001 / 0x1c00 / 0x801`，BAR1 base `0xc0000000`；hiberfile 里的
`0x2000000000/32G` 没有在 EFI 侧保留。loader 的 pair 只写 size select，
不写 BAR1 base，也不写父桥窗口，所以它**无法重建** Windows 冷启动
rebalance 出来的 32G 分配。即使某组配置不挂，也不等于恢复了 32G。
~~S4 + 32G 在当前 loader 设计下可能本质上不可行~~ **2026-12-13
修正：过强**。rebar-7 在 10/9 正常态连续两次 SS+ReBAR S4 恢复活，
且恢复后 Windows live 是 32G@`0x2000000000`（owner 复核）。所以
Windows/nvlddmkm 确实会完成 32G 恢复，loader 不需要在 EFI 侧重建
32G；S4+32G 不是本质上不可行。真正要解释的是恢复过程中哪一步
会失败（休眠态来源、saved ReBAR 状态、GPU-PV），而不是“EFI 侧
只有 1G 所以必然不行”。

## 4.5 第二轮：纯零写空白①（决定性，2026-12-12 05:59）

- 05:59 休眠恢复：`10/9 + rebar_then_tx + dark`，loader 重放 pair+TX 重建
  SS+32G 态（不是 cold boot）。
- 05:59:45 S4 恢复：`rebar = read`，**无 `rebar_then_tx`**，`reconnect = off`
  （纯零写、无 SS、无 bright）。日志：

```
REBAR-READ: cfg 0x610 = 0
REBAR-READ: cfg 0xbbc = 0
REBAR-READ: cfg 0xbc0 = 0
REBAR-READ: mmio 0x088610 = 0x00001001   (stock)
REBAR-READ: mmio 0x088bbc = 0x00001c00   (stock 3 sizes)
REBAR-READ: mmio 0x088bc0 = 0x00000801   (size_idx 8 = 256M)
HANDOFF-OUT: ... tu10x: plm=0xffffff8f ss0=0x00005000 ss1=0x00000001
             readout=0x00400080 | tu10x:unlock=false
             canary=cleared(0x00000000/0x00000000)
CHAIN-BOUNDARY: StartImage enter
```

- 结果：Windows 登录显示初始化挂死（owner 现场/文件名）。
- 挂死后自动重启：同样是纯 read、无 TX、dark，`StartImage` 到达；
  这是唯一 cold boot（挂死后 hiberfile 不可继续），可以完成交棒。

### 结论（后被 §4.6 修正）

**loader 零写，S4 恢复仍然挂死。** 这证明 pair 是恢复 32G 状态的必要
步骤，但不能说明 SS 是触发因子。§4.6 的 ReBAR-only 对照显示：

- pair 10/9 + stock SS（`unlock=false`）的 S4 恢复 **成功**；
- SS+ReBAR + pair + TX 的 S4 恢复挂死。

所以根因不是“32G 无法恢复”，而是 **SS+ReBAR 组合与 S4 恢复不兼容**
（当时写作“SS 解锁重放”，后被 §4.7 的单 SS 基线与负控进一步修正为
“同一 resume boot 上的组合/状态切换”）。纯零写挂死是因为 pair 没写、
32G 状态没恢复；写 pair 后 ReBAR-only 可以恢复。之前“loader 无法重建
32G，所以 S4+32G 不可行”的结论过强，应以 §4.6/§4.7 为准。

## 4.6 第三轮：ReBAR-only 的多次休眠恢复，触发因子收窄到 SS+ReBAR 组合（2026-12-12 06:04–06:07）

**前三份日志是休眠恢复（hibernate resume）；06:07:56 挂死后自动重启是
唯一 cold boot。** 这是本轮最重要的前提；06:04 的 `rebar单解锁` 不是
冷启动。

- 06:04 休眠恢复 1（ReBAR-only）：pair 10/9 写入
  （`0x88610=0xC80`、mask `0xFFC00`、`ctl=0xA01`），**没有 SS 事务**；
  `HANDOFF-OUT: plm=0xffffff8f ss0=0x00005000 ss1=0x00000001 unlock=false`；
  `StartImage` 到达。owner 随后再次休眠，说明这次恢复成功。
- 06:07:24 休眠恢复 2（ReBAR-only 不变）：同样 pair 10/9，
  `HANDOFF-OUT: plm=0xffffff8f ss0=0x00001000 ss1=0x00000001
  unlock=false`，`StartImage` 到达；**owner 确认休眠恢复成功**。
- 06:07:53 休眠恢复 3（纯 read，不写 pair）：pair 没写，pre-write stock
  `0x1001/0x1c00/0x801`，`unlock=false`，`StartImage` 到达；登录显示
  初始化挂死。**这次 hibernated 状态是 ReBAR-only，不含 SS。**
- 06:07:56 挂死后自动重启（唯一 cold boot；挂死后 hiberfile 不可继续）：
  同样纯 read、零写，`StartImage` 到达；owner 观察“理论应该暗交棒但
  屏幕似乎实际亮了，原因不明”。这是本轮唯一的 cold boot，不能当成
  resume 对照。

### 结论

1. **ReBAR-only 32G + pair 重放可以过 S4。** pair 10/9 在 `0xc0000000`
   上的 1G select 足以让 Windows 恢复（不需要精确重建
   `0x2000000000/32G`；Windows 的 resume 路径自己完成了剩余部分）。
2. **SS 解锁单独不是充分触发因子。** `ReBAR-only + pair`（无 SS）恢复
   成功，`SS+ReBAR + pair + TX` 挂死；但 2026-12-12 业主修正的
   **(单 SS → 单 SS) dark = 活**（ReBAR 之前的常用基线）说明 SS 重放
   本身可以过 S4。差别不是“有没有 SS”，而是**同一 resume boot 上是否
   同时有 SS 事务与 ReBAR pair**，或 **stock 256M 休眠态在 resume 时
   被单独改成 1G/32G**（16:30 的 pair-only 日志）。
3. 06:07:53 的纯 read 是从 **ReBAR-only 休眠态**恢复的，pair 没写、
   32G 没恢复，于是挂死；这不是 SS 单独导致。06:07:56 的纯 read 是
   挂死后 cold boot，正常交棒，说明零写本身不是问题，pair 是 ReBAR
   休眠恢复的必要条件。
4. **16:30 “负控”实际是 (stock → 单 ReBAR) = 死**：owner 原记为
   stock → SS+ReBAR，但两份日志回读显示 `rebar_than_tx` typo，
   `unlock=false`、无 `TX: BEGIN`，实际只跑了 pair。有效读数是
   **stock 256M 休眠态 + resume 只写 1G/32G pair = 登录挂死**；
   同配置 cold boot 可进系统。真正的 (stock → SS+ReBAR) 仍未测。
   这条把“resume 时 BAR 状态切换”单独暴露出来，不需要 SS。

### H7：BAR1 恢复路径/休眠态来源或 GPU-PV/会话状态与 S4 恢复不兼容

候选机制：

- **H7''（BAR1 状态形状不一致）**：S4 resume 不重新枚举 BAR
  资源；恢复 boot 的操作必须让硬件在 nvlddmkm 接管前回到
  hibernated PnP 的 BAR1 形状。
  - stock/单SS 休眠（PnP 256M）+ 只写 pair（硬件 1G/32G）→ 死
    （16:30 / 16:50）；
  - 单 ReBAR 休眠（PnP 32G）+ 只跑 SS / 不写 pair（硬件 256M）→ 死
    （06:07:53 / 16:43）；
  - 匹配形状的重放（SS→SS、ReBAR→ReBAR）→ 活。
  此分支不需要“SS 毒性”假设；死因是恢复过程中 BAR1 形状不一致。

> **2026-12-13 owner 复核**：双解锁态（10/9）在 Windows 里的
> live 读数报告为 **32G@`0x2000000000`（size_idx 15）**；loader 的
> `1G@0xc0000000` 只是 EFI 瞬态。**注意读数时点**：当前这份输出是
> WSL 挂死后的 cold boot；成功 S4 resume 后、重启前的即时读数仍缺。
> 若 resume 后也是 32G，则成功路径确实完成了 32G 恢复，旧“冷启动
> 32G vs resume 1G”的最终几何二分不成立。若成功 resume 后仍是 1G，
> 则“1G→1G 的下一次 resume 才活、32G→1G 首次 resume 死”这条
> 一致性模型仍成立，必须保留。H7'' 要解释的是**恢复过程**（谁在
> 何时把 1G 改成 32G、哪一步失败），不是单看最终孔径。

- SS 解锁把 FEAT_PLM 打开、SS0/SS1 设为全速/覆盖；ReBAR pair 同时改变
  BAR1 的 size/广告。S4 恢复时 loader 在 nvlddmkm 之前把两套状态一起
  重放，驱动按 hibernated 状态恢复显示/时钟时遇到与休眠时不同的
  PLM/SS + BAR1 组合，登录显示初始化挂死；
- 或 TX 的 claim/SBR/WPR/booter 路径与 pair 写在同一 boot：pair 先写，
  TX 随后 claim/SBR/WPR/booter，留下的 GPU 状态与 hibernated 驱动状态
  不一致（ReBAR-only 只做 pair/claim/SBR，没有 TX 的 WPR/booter/SS；
  SS-only 只有 TX，没有 pair）。

> **2026-12-13 约束**：rebar-7 里 `SS+ReBAR → SS+ReBAR` 在 10/9
> 正常态连续两次活，所以“SS+ReBAR 组合本身是毒”不成立；旧死格
> 必须用 BAR1 实际几何/休眠态来源/GPU-PV 解释。WSL/GPU-PV 后同形
> 操作死（n=1），说明组合之外还有会话/分区状态变量。

判据：

- **(单SS → 单SS) dark**：已测**活**（2026-12-12 业主基线）。SS 重放
  单独兼容 S4，旧 TDR 是 +reconnect 亚轴。
- **(stock → 单ReBAR)**：已测**死**（16:30 pair-only 日志）；仅 ReBAR
  状态切换就够挂，不需要 SS。同配置 cold boot 活。
- **(stock → 单SS)**：owner 报告**活**；TX/SS 单独从 stock 切换安全。
- **(单SS → 单ReBAR)**：已测**死**（16:50 pair-only）；从 non-ReBAR
  休眠态跨到 ReBAR 形状就挂。
- **(单ReBAR → 单SS)**：已测**死**（16:43，10/9）；从 ReBAR 休眠态
  回到 non-ReBAR 形状就挂。11/9 未测。
- **(单ReBAR → SS+ReBAR)**：已测**活**（rebar-7 03:00，10/9）。
- **(SS+ReBAR → SS+ReBAR)**：**条件格**——10/9 正常态连续两次活
  （rebar-7 03:00/03:04）；WSL/GPU-PV 后一次死（n=1）；旧冷启动
  32G 态 ±重连死。旧“必死”作废。
- **(stock → SS+ReBAR)**：待重跑（16:30 负控 typo，SS 未执行）。
- **(SS+ReBAR → 单ReBAR)**：workaround 直接判据。活 = S4 恢复只重放
  ReBAR、不重放 SS；恢复后 32G 在、SS 性能丢失，需要 SS 时再冷启动。
- **S3 sleep（2026-12-26 已测 = 死，不再是 workaround）**：`rebar = auto`
  8 GiB + `rebar_realloc = best-effort` + `acpi_patch = all` + SS 冷启动
  全绿，进 S3 成功，恢复 0x116（与 12-12 S4 dump 同 TDR 签名）；业主判断
  **S3 丢 XVE**（S3 不跑 loader，XVE 页 ReBAR pair 回厂而 PnP 仍 8 GiB）。
  见 [tu106-s3-xve-loss-1226](../tu106-s3-xve-loss-1226/README.md)。

## 4.7 3×4 矩阵回填：哪些槽位已填，下一格在哪

按 `tu106-pstraps-inos-probe/README.md` 的 3×4 矩阵（行=休眠前 locked-in
态，列=恢复 boot 的 loader 操作），本轮数据回填如下。**所有格都是 S4
resume；唯一 cold boot 是挂死后的自动重启，不在矩阵内。**

| 休眠前 \ 恢复 boot | 不解锁 | 单 SS | 单 ReBAR | SS+ReBAR |
|---|---|---|---|---|
| **零解锁（stock，矩阵外）** | **活**（基线） | **活**（基线） | **死**（16:30 日志，实际 pair-only） | **待重跑**（原负控 typo，SS 未执行） |
| **单 SS** | **活**（旧基线） | **活**（dark；旧 TDR 是 +reconnect 亚轴） | **死**（16:50 pair-only） | 空白 |
| **单 ReBAR** | **10/9 死**（06:07:53 纯 read）；**11/9 活且保 BAR**（owner 旧观测） | **死**（16:43 REBAR-READ+SS） | **活**（06:04 / 06:07:24） | **活**（rebar-7 03:00，10/9） |
| **SS+ReBAR** | **死**（05:59:45 纯 read） | 空白 | **下一格（关键）** | **10/9 正常态活×2（rebar-7 03:00/03:04）；WSL/GPU-PV 后死×1；旧冷启动 32G 态死** |

已填槽位的含义（2026-12-13 修正）：

- **(单 SS → 单 SS) = 活**：这是 ReBAR 之前的常用基线。纯 SS 重放与
  S4 恢复兼容；旧矩阵里的 TDR 是 +reconnect/bright 亚轴，dark 下不复现。
  **SS 重放本身不是毒**。
- **(单 ReBAR → 不解锁)**：**10/9 = 死**（06:07:53 纯 read）；
  **11/9 = 活且保 BAR**（owner 旧观测，n=1）。该格依赖 select/几何，
  不能把 10/9 的死外推到 11/9。
- **(单 ReBAR → SS+ReBAR) = 活**（rebar-7 03:00，10/9）：单 ReBAR
  休眠后恢复 boot 同时写 pair+SS，`unlock=true`、登录成功。
- **(单 ReBAR → 单 SS) = 死**（16:43）：单 ReBAR 冻结态恢复只跑 SS
  （`rebar = read` + `rebar_then_tx`，pair 零写，pre-write stock
  `0x1001/0x801`），登录挂死；同一 SS-only 操作 cold boot 活。与
  (单 ReBAR → 单 ReBAR) 活对照，**pair 是恢复 32G 的必要步骤，SS 不能
  替代**。详见
  [tu106-s4-rebar-to-ss-1212](../tu106-s4-rebar-to-ss-1212/README.md)。
- **(单 SS → 单 ReBAR) = 死**（16:50）：SS 休眠态 PnP 是 stock
  256M，恢复只写 pair 改成 1G/32G，登录挂死；同 pair-only 操作
  cold boot 活。与 (stock → 单 ReBAR) 同构，和 (单 ReBAR → 单 SS)
  对称：**从 non-ReBAR 休眠态跨到 ReBAR 形状就死**。详见
  [tu106-s4-ss-to-rebar-1212](../tu106-s4-ss-to-rebar-1212/README.md)。
- **(SS+ReBAR → 不解锁) = 死**：没有 pair，32G 没恢复；与 SS 是否
  存在无关（此格不能证明 SS 单独致死）。
- **(SS+ReBAR → SS+ReBAR) = 条件格，不是必死格**：
  - 2026-12-13 rebar-7（10/9，正常态）连续两次 **活**
    （03:00 / 03:04，`unlock=true`）；
  - 同轮打开 WSL/GPU-PV 后一次 **死**（n=1，硬挂死，无 dump）；
  - 2026-11-25 / 12-10 旧轮（冷启动 32G 冻结态）±重连硬挂死。
  旧“必死”结论作废；至少还有 BAR1 几何、休眠态来源、GPU-PV 三个轴。
- **stock 行（2026-12-12 16:30）= 活（不解锁）/ 活（单 SS）/
  死（单 ReBAR）/ 待重跑（SS+ReBAR）**：owner 现场把 16:30 的负控
  记为“stock → SS+ReBAR 死”，但两份日志的 readback 显示实际是
  **pair-only**：`\tx.ini` 第 9 行 `rebar_than_tx` 拼写错误，
  `INI-WARNING ... ignored`，无 `TX: BEGIN`，`HANDOFF-OUT ...
  tu10x:unlock=false`、`plm=0xffffff8f`。所以有效读数应记
  **(stock → 单 ReBAR) = 死**；真正的 (stock → SS+ReBAR) 仍需修正
  拼写后重跑。详见
  [tu106-s4-stock-rebar-1212](../tu106-s4-stock-rebar-1212/README.md)。

综合（2026-12-13，owner 复核 live 几何后修正）：**跨形状改 BAR1
仍死**（单 ReBAR→单 SS、单 SS→单 ReBAR、stock→单 ReBAR）；但
“匹配形状就活”不够。`SS+ReBAR → SS+ReBAR` 在 10/9 正常态连续
两次活，旧冷启动建立的 SS+ReBAR 态死，WSL/GPU-PV 后死（n=1）；
`(单 ReBAR → 不解锁)` 10/9 死、11/9 活且保 BAR。关键修正：

> **Windows 双解锁态的 live BAR1 报告为 32G@`0x2000000000`
> （size_idx 15），不是 loader 的 1G@`0xc0000000`。**
> loader 的 `10/9` 只是 EFI 瞬态；Windows 冷启动重平衡、S4 恢复
> 也最终落到 32G。所以“成功=1G、失败=32G”的几何差假设不成立，
> 旧死格不能再用最终孔径大小解释。

“形状”至少包含：

1. **休眠前 saved ReBAR 状态**（`0x88610/0x88bbc/0x88bc0` 的
   10/11/15 与 BAR1 base/size；Windows live 预期 32G）；
2. **休眠态来源**（resume 建立 vs 冷启动建立；旧死格是后者）；
3. **GPU-PV/WSL 状态**（本轮新轴，n=1）；
4. **select 档位**（10/9 与 11/9 不混矩阵；差在 EFI 瞬态/保存态，
   不一定在最终孔径）。

旧“SS+ReBAR 同 boot 必死”作废；workaround 仍是
`(SS+ReBAR → 单 ReBAR)`，但成功后也必须记录休眠前/恢复后的
BAR1 live 值与 `0x88610/0x88bbc/0x88bc0`，不能只看“活/死”。

### 下一格：workaround + 几何记录

- 16:30：“负控”因 `rebar_than_tx` typo 实际是 **stock → 单 ReBAR**，
  结果**死**；
- 16:43：**单 ReBAR → 单 SS = 死**（pair 零写，硬件回 256M）；
- 16:50：**单 SS → 单 ReBAR = 死**（pair 改成 1G/32G，PnP 仍 256M）；
- 12-13 rebar-7：**单 ReBAR → SS+ReBAR = 活**、
  **SS+ReBAR → SS+ReBAR 正常态活×2**，WSL/GPU-PV 后死×1。

所以“跨形状改 BAR1 就死”仍成立，但“匹配形状就活”不够；必须把
**实际 BAR1 base/size** 和 **GPU-PV 状态**一起记录。下一步直接做
workaround，并且每轮记录几何：

**(SS+ReBAR → 单 ReBAR)**：workaround 直接判据。

- 休眠前：SS+ReBAR 双解锁态。**必须用 `H:\tx.ini.ss-rebar`**
  （该 profile 的 `rebar_then_tx` 拼写正确），冷启动后先确认
  loader 日志 `unlock=true` / `HANDOFF-OUT` 的 SS0/SS1/PLM 读回，
  再休眠；不要用当前根目录那份带 `rebar_than_tx` 的 `tx.ini`。
- 恢复 boot：`H:\tx.ini.rebar-only`（pair 10/9，无 TX，dark）。
- **每轮记录几何**：休眠前和恢复后各取一次 `ssdiag --platform-window`
  或设备管理器资源页，记 BAR1 base/size 与 `0x88610/0x88bbc/0x88bc0`。
  **owner 报告：双解锁态（10/9）在 Windows 里是
  32G@`0x2000000000`（size_idx 15）**；loader 的 1G@`0xc0000000`
  只是 EFI 瞬态。需在成功 resume 后即时复核；若也是 32G，则旧死格
  与本轮活格的差别不是最终孔径，而是休眠态来源/保存的 ReBAR 状态。
  不记录就无法把“活/死”归因。
- 如果 **活**：SS+ReBAR 冻结态可以靠“只重放 ReBAR、不重放 SS”恢复；
  恢复后 32G 在、SS 性能丢失；需要 SS 时再冷启动/重放。这同时说明
  stock → 单 ReBAR 的死更像“stock 256M 与 loader EFI 瞬态 1G /
  Windows 恢复 32G 的过渡不一致”，而不是 pair 本身不可恢复。
- 如果 **死**：SS+ReBAR 冻结态或 pair 重写本身不容忍 S4；下一步补
  (SS+ReBAR → 单 SS)，并考虑休眠前 relock/回 stock 或 S3。

判读规则：workaround 活且休眠前/恢复后 live BAR1 都是
32G@`0x2000000000` = 恢复成功分支（loader EFI 瞬态 1G 被 Windows
正常覆盖）；workaround 死、而 (单 ReBAR → 单 ReBAR) 活 = 看
休眠前 saved `0x88610/0x88bbc/0x88bc0`、休眠态来源，以及
WSL/GPU-PV 是否在场，不要只归因到“有没有 SS”或“最终孔径”。
真正的 (stock → SS+ReBAR) 负控之后再补，用来区分“组合特异”与
“单 ReBAR 状态切换”。

### 之后按优先级

1. **WSL/GPU-PV 单例复现**（最高优先）：同 SS+ReBAR 态，分别在
   WSL 未启动 / `wsl --shutdown` / GPU-PV 已 attach 三种状态休眠恢复；
   记录 `nvidia-smi`、`Get-VmHostPartitionableGpu`、`vpci`/`vpcivsp`
   事件。n=1 不能定案。
2. **来源对照**：resume 建立的 SS+ReBAR 态与冷启动建立的
   SS+ReBAR 态各做一次 SS+ReBAR → SS+ReBAR，记录休眠前/恢复后的
   BAR1 live 值（预期都是 32G@`0x2000000000`）及 `0x88610/0x88bbc/
   0x88bc0`，验证“休眠态来源/保存的 ReBAR 状态”假说，而不是
   “最终孔径大小”假说。
3. **11/9 对照**：同序列换 `rebar = 11/9`，特别是
   (单 ReBAR → 不解锁) 的活/死分界；10/9 与 11/9 不混矩阵。
4. **(SS+ReBAR → 单 SS)**：按几何模型预计也死（不带 pair，32G 冻结态
   回 256M）；实测确认。
5. **kernel dump**：如果 workaround 格仍死，抓登录显示初始化的栈；
   `CrashDumpEnabled=2`/`CrashOnCtrlScroll` 已配置但未重启激活。
   **(stock → 单 ReBAR)** 从 stock 可复现（pair-only，无 SS），是最便宜
   的 dump 场景；先修 `rebar_then_tx` 再考虑补真正的 SS+ReBAR 负控。
6. **S3 sleep**：已测**死**（2026-12-26，`rebar = auto` 8 GiB，恢复
   0x116，业主判断 S3 丢 XVE）；不要再当作保留 SS 性能的 workaround，
   见 [tu106-s3-xve-loss-1226](../tu106-s3-xve-loss-1226/README.md)。

## 4.8 五份 minidump：同一 TDR 复位失败签名（2026-12-12）

本机最近五次 ReBAR 型挂死留下了五份 minidump：

```text
VIDEO_TDR_FAILURE (116)
Arg2 = nvlddmkm+0x198be40
Arg3 = 0xC000009A (STATUS_INSUFFICIENT_RESOURCES)
Arg4 = 4
TimeoutReason = 9 (TdrEngineTimeoutPromotedToAdapterReset)
```

五份的栈全部是 dxgkrnl TDR worker：
`TdrBugcheckOnTimeout` ← `ADAPTER_RENDER::Reset` ← `DXGADAPTER::Reset`
← `TdrResetFromTimeout`；**没有原始挂死线程的栈**。

IDA 621.01 映射：`0x198be40` 是 CFG thunk → `qword_1413BBDD0` →
`sub_141887B90` → `sub_1418A3890` → `sub_14196EC80`（TDR
restart/reinit 主体，内部有 `TDRTestTimingRecordRestart`），失败分支
返回 `0xC000009A`。所以 dump 的“faulting symbol”是**复位/重启回调**，
不是原始挂死点；`0xC000009A` 是 restart 路径的重建失败码，不等于
系统内存不足。

时间对账：`121226-10640-01.dmp` 写入 `16:43:54`，BugCheck 事件
`16:43:57`，debug session time `16:43:13`，uptime `0:12:43` →
会话起点 `16:30:30`，对应 **rebar-5**（单 ReBAR 休眠 → 单 SS 恢复）。
16:50 的 rebar-6 与 2026-12-13 rebar-7（WSL/GPU-PV 后）
**都没有 dump**：更彻底的硬挂死，TDR 未走完。
事件里的 `Windows 无法从休眠状态恢复 0xC0000001` 出现在
`16:43:46`，是 crash 后下一次启动的冷启动失败，不是 rebar-5 的
恢复 boot 本身。

完整五份 dump 对照、哈希和反编译地址：
[tu106-s4-tdr-dumps-1212](../tu106-s4-tdr-dumps-1212/README.md)。

**含义**：这些 dump 证明“超时后驱动复位也失败”，不证明“为什么超时”。
要抓原始挂死线程，需要 live kernel dump / 完整 dump / NMI 转储；
minidump 只有 bugcheck 路径。

## 5. 假设表（每条都有判据；第三轮后 H7 为主）

> 2026-12-12 修正：H7 原表述“SS 解锁重放与 S4 恢复不兼容”过宽。
> (单 SS → 单 SS) dark 活（ReBAR 前基线），(单 ReBAR → 单 ReBAR) 活；
> 但 (SS+ReBAR → SS+ReBAR) 死。16:30 的“stock → SS+ReBAR 负控”日志
> 实际是 **pair-only**（`rebar_than_tx` typo，`unlock=false`），所以
> 它填的是 **(stock → 单 ReBAR) = 死**，不是组合负控。**H7 修正为：
> 恢复 boot 上同时建立 SS 与 ReBAR（组合）或只把 stock 256M 改成
> 1G/32G（单 ReBAR 状态切换）都可能与 S4 恢复不兼容；单轴重放本身
> 兼容（SS→SS、ReBAR→ReBAR 活）。** H4/H5（易失状态丢失/Windows
> 不恢复）解释“纯 read 为什么挂”，但不是 SS+ReBAR 挂死的充分条件；
> H1（GPU 不在 early-restore 名单）是“Windows 为什么不修”的机制；
> H2/H3 是 pair 写入后的次要路径；H6（窗口包含性）解释冷启动/明交棒
> 的挂死时点。H7''（stock→单 ReBAR）现在独立成立；真正的
> (stock → SS+ReBAR) 负控待重跑，组合特异与否看
> (SS+ReBAR → 单 ReBAR) workaround。


| # | 假设 | 判据 | 如果成立 |
|---|---|---|---|
| H1 | GPU 不在 `PciEarlyRestoreList`，S4 恢复整体跳过 pci.sys early restore；BAR1 的 32G 恢复由 nvlddmkm 自己完成 | 恢复 boot 的 loader pre-write BAR1 是 stock `0xc0000000/256M`（不是 hiberfile 的 32G）；成功恢复后 Windows live 又是 `0x2000000000/32G`；内核 dump 栈里没有 `PciEarlyRestore*` | pci.sys 不是恢复者；死因在 nvlddmkm 的 `RESTORE_HIBERNATION_DATA`/`RMBar1RestoreSize` 路径或 loader 瞬态与它的交互，修法要针对驱动恢复路径 |
| H2 | GPU 在列表且 early restore 执行，但 `PciType0_GetResources` 用缓存长度，`ExecuteRestore` 认为资源相同而跳过 `SetResources` | dump 栈在 `PciEarlyRestoreExecuteRestore` 的 same-resource 早退；loader pre-write base 不变 | 需要让 pci.sys 真正重写 size，或 loader 不制造“base 同、size 变”的隐形差异 |
| H3 | early restore 执行且 `SetResources` 跑了，但 `PciResizableBarSetSize` 因 cached mask 不含 32G 静默跳过 | dump 栈到 `PciResizableBarSetSize`；或 WINDBG 读设备对象的 ReBAR cap 表 | 需要让 mask 在 resume 前已展开，或避免依赖 pci.sys 的 size restore |
| H4 | 固件 S4 恢复本来就没保留 hibernated BAR1，loader 只是把一个已经坏的分配再改写 | 恢复 boot loader pre-write BAR1 是 stock `0xc0000000/256M` 而非 `0x2000000000/32G` | 即使不跑 rebar，no-rebar 恢复也会死；问题在固件/Windows resume，不在 loader pair 本身 |
| H5 | 冷启动的 2–3 秒黑屏是同一条 GPU bring-up 的成功路径；S4 恢复在同一段等待/校验里永不返回 | 冷启动计时随 BAR1 size 变化；S4 dump 栈在 nvlddmkm/dxgkrnl 的 BAR1 映射/校验/等待，而不是 pci.sys | pci.sys 的资源不匹配是触发器，nvlddmkm 的无限等待是直接死因；修法要同时消除不匹配并给出超时/回退 |
| H6 | 任何 PCI/显示 reconnect、枚举或接管（UEFI GOP 或 nvlddmkm）在 BAR1 窗口**未被当前父桥窗口完整包含**时都会挂；明交棒 100% 挂、暗交棒冷启动 2–3 秒后过、S4 不过，是同一条件的三种时点 | 明交棒 + `8/7`（256M，包含）是否还挂；明交棒 + `9/7`（512M，floor 出窗）是否挂；明交棒挂死 dump 栈是否与 S4 同栈；#335 的 8/7 活 vs 9/7 死 | 触发点是“窗口包含性”，不是 S4 独有，也不只是 BAR1 大小；修法必须让接管发生在窗口包含之后，或让 loader 不制造不包含的中间态 |

H1/H4 的分界线就是**恢复 boot 的 `REBAR: BAR1 base` 与 `cfg 0x14/0x18`
pre-write 值**。`preserve_log` 已经部署，下一次恢复 boot 会留下
`loader-YYYYMMDD-HHMM.log`，这是最便宜的决定性读数。

**H5 的 2026-12-12 更新**：五份 minidump 的栈落在 dxgkrnl TDR worker
和 nvlddmkm 的 restart/reinit 回调（`nvlddmkm+0x198be40` →
`sub_141887B90` → `sub_14196EC80`），`Arg3=0xC000009A`。这符合
“pci.sys 资源不匹配是触发器、nvlddmkm 恢复失败是直接死因”的方向，
但 minidump 没有原始挂死线程，不能据此把 H5 定案；需要 live/full
dump 抓 nvlddmkm 正在等待的栈。

## 6. 下一步（2026-12-13 修正，未执行）

1. **(单 ReBAR → 不解锁) 依赖 select**：10/9 = 死（06:07:53 纯 read）；
   11/9 = 活且保 BAR（owner 旧观测，n=1）。单 ReBAR → 单 ReBAR = 活
   （06:04 / 06:07:24）。不能把 10/9 的结论外推到 11/9。
2. **stock / 跨形状控制格（已填）**：
   - stock 休眠 → `rebar-only` 恢复：16:30 日志实际就是这一格（pair
     10/9、无 TX、`unlock=false`）→ **死**；同配置 cold boot 活。
   - stock 休眠 → `ss-only` 恢复：owner 报告 **活**。
   - 单 SS 休眠 → `rebar-only` 恢复：16:50 → **死**；cold boot 活。
   - 单 ReBAR 休眠 → `ss-only` 恢复：16:43 → **死**；cold boot 活。
   - stock 休眠 → `SS+ReBAR` 恢复：**待重跑**（16:30 的
     `rebar_than_tx` typo 使 SS 未执行，不能记成这一格）。
3. **workaround 格（下一格）**：SS+ReBAR 休眠 → `rebar-only` 恢复。
   冷启动必须用 `H:\tx.ini.ss-rebar`（拼写正确），先确认
   `unlock=true` / SS0/SS1/PLM 读回，再休眠。每轮记录休眠前/恢复后
   的 BAR1 base/size；活 = 实用 workaround（恢复后 32G 在、SS 丢，
   需要时冷启动重放）；死 = 看实际几何，不要只归因 SS。注意
   (单ReBAR→单SS) 已死（16:43），SS-only 不带 pair 预计救不了 32G
   冻结态；优先 S3 或休眠前回 stock，`(SS+ReBAR → 单 SS)` 只作补充实测。
4. **WSL/GPU-PV 复现**：rebar-7 最后一次在 WSL/GPU-PV 后挂死（n=1）。
   同 SS+ReBAR 态，在 WSL 未启动 / `wsl --shutdown` / GPU-PV 已 attach
   三种状态各休眠一次；记录 `nvidia-smi`、`Get-VmHostPartitionableGpu`、
   `vpci`/`vpcivsp` 事件。n=1 不能定案。
   **2026-12-13 追加**：cold-boot 双解锁 32G 态打开 WSL/GPU-PV 后，
   `ssdiag --platform-window` 仍是 32G@`0x2000000000`（size_idx 15），
   BAR1 不变。所以 WSL 不是“一开就把孔径改成 32G”；但这次起点
   已是 32G，仍未回答成功 resume 留下 1G 时 WSL 是否改几何。
5. **窗口 A/B**：在 (单 ReBAR → 单 ReBAR) 活格上试 `8/7`（256M select，
   落在 288M 静态窗口内）vs `9/7`（512M）vs `10/9`（1G）。注意
   hibernated PnP 仍是 32G，这一步区分“窗口溢出”与“缓存基址不一致”。
6. **内核 dump**：`CrashDumpEnabled=2`、`AlwaysKeepMemoryDump=1`、
   `CrashOnCtrlScroll=1` 已写入但**未重启激活**；**(stock → 单 ReBAR)**
   从 stock 可复现（16:30 两份日志），是最便宜的 dump 场景。挂死后
   按右 Ctrl + Scroll Lock 两次，拿 `C:\Windows\MEMORY.DMP` 后
   `!analyze -hang`、`!stacks`、`!devstack`、`!pci`。键盘完全死时说明
   IRQL/中断已关，本身就是证据。
7. **修法候选（只记录，不改代码）**：
   - resume boot 检测到 pre-write BAR1 已是 Windows 的 32G 分配
     （base ≥ 4G 且 control size_idx 15）时**跳过 pair**；
   - 或 resume boot 完全不跑 rebar（独立 U 盘/菜单项）；
   - 若不跑 rebar 恢复死，则考虑休眠前在 Windows 侧回 stock/relock；
   - **父桥窗口臂（2026-12-13 方向变更）**：默认仍不动父桥窗口
     （那是 OS arbiter 的工作，且会把“不改固件分配”的安全边界打破）；
     但 #335 的 base/window 组合（floor 出当前父桥窗口）没有别的
     ReBAR 路径，将引入 **opt-in、readback-gated 的 ReBARUEFI 类
     父桥窗口写**作为实验臂，只在显式配置且拓扑匹配时执行，不进入
     默认路径。

## 7. 安全与回滚

- 本文所有 pci/ntoskrnl/dxgkrnl/nvlddmkm 操作都是只读反编译；
  没有 PciIo 写、没有 GPU MMIO 写、没有改 NVRAM/ESP。
- 挂死后按既有纪律：完全断电，不在同会话重试；下一次走正常 Windows
  引导恢复。
- Windows 二进制、PDB、dump 均不入 git；证据只保留地址、函数名、
  读数和结论。
