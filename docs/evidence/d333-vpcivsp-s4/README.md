# D#333：解锁 + Hyper-V 的 S4 休眠卡死——`vpcivsp` assigned-device veto（机制笔记）

来源：[discussion #333](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/333)，
2026-12-11，作者 akfheaven。环境：RTX 3060 12 GB（GA104 `10de:2487`，
VBIOS `94.04.71.00.cc`）、MSI PRO H610M-G DDR4（BIOS 1.F0）、i5-12400F
（**无核显**）、Windows 11 Pro 23H2 22631、驱动 610.88、Secure Boot 关、
rEFInd 解锁菜单。现象：解锁生效后点休眠，屏幕立即熄灭，但风扇/键盘灯/
主板与显卡灯全亮，整机既不断电也不唤醒，只能长按电源；下次开机
Kernel-Power 41/6008，`\Driver\vpcivsp` 反复报 "stopped the power transition"，
有一次 Away Mode，`Kernel-Boot 27` 的 boot type 为 0x0（没有走到 hiberfile
恢复）。同机同日对照：①解锁 + Hyper-V 开 → 卡死；②rEFInd 直进 Windows
（不加解锁）+ Hyper-V 开 → 正常；③解锁 + 关 Hyper-V/VBS → 正常。

本笔记记录 2026-12-12 的机制核查。**它不是最终定案**：报告者没有附
`loader.log`、`powercfg /requests`、VM/VPCI 清单或 hiberfile 时间戳；
下面的直接机制来自 Windows 驱动反汇编，触发链是候选排序，需报告者
按 §5 的判别步骤确认。

## 1. 直接机制：`vpcivsp!DevicesCanSleep` 的 assigned-device 计数

`vpcivsp.sys` 是 Hyper-V 的 Virtual PCI VSP（`ROOT\VPCIVSP\0000`，
`wvpcivsp.inf`，按需启动）。在本机 Windows 11 25H2 `10.0.26100.9818`
的驱动上反汇编电源路径（22621 的公开 strings 里也有
`m_AssignedDevicesCount > 0`、`SharedProxyMux::DevicesCanSleep`、
`VspEvtPreProcessPower`，所以 23H2 大概率同构；未逐指令核对 23H2 二进制）：

- `VspEvtPreProcessPower` 处理 `IRP_MN_QUERY_POWER`（MinorFunction=3）。
  当 `Parameters.Power.Type == SystemPowerState`、目标 `State` 为
  **S1–S4**（2..5）且 `MuxContext`（`[ctx+0x38]`）非空时，调用
  `SharedProxyMux::DevicesCanSleep`。
- `DevicesCanSleep` 只做一件事：`cmp dword ptr [mux+0x40], 0`。
  **大于 0 返回 `0xC0000184`（`STATUS_INVALID_DEVICE_STATE`）**；
  等于 0 返回成功。`[mux+0x40]` 就是断言字符串里的
  `m_AssignedDevicesCount`。
- 失败后 `VspEvtPreProcessPower` 把 IRP 的 `IoStatus.Status` 设为
  `0xC0000184`，调用 `IofCompleteRequest` 完成 IRP；内核电源管理器记
  `Kernel-Power 40: The driver \Driver\vpcivsp for device
  ROOT\VPCIVSP\0000 stopped the power transition`。
- `SharedProxyMux::Attach` 在 `CommonProxy::AttachMuxClient` 成功后，
  只有 mux client 的 assigned 标志（`[client+0x1BF]`）非零时才
  `inc [mux+0x40]`；`Detach` 负责减回去。**如果 detach/save 失败，
  计数泄漏，后续 S1–S4 都会被 veto，直到重启。**

因此，事件 40 的直接含义是：**VSP 认为至少还有一个 PCI 设备
assigned 给某个 partition（VM/VTL），所以不允许系统进入 S1–S4。**
它不是直接读 PLM/SS 选择器，也不是 GPU 固件错误。`Kernel-Power 41/6008`
是强制关机后的结果，`Kernel-Boot 27 boot type 0x0` 是失败后冷启动，
都不能单独用来定位原始卡点。

注意：event 40 是**设备级** veto，不等于系统级挂死。电源管理器可以
abort 转换并回到 S0；报告者的系统是否真的挂死，还是停在
"显示已关、系统仍活着"的半转换/ Away Mode，需要按 §4 区分。

## 2. 开发机反例（本机，2026-12-12 读取）

| 项 | 值 |
|---|---|
| 主板 / CPU | ASUS Z170-A / Intel 8C/16T ES（family 6 model 0x9e） |
| 内存 | 64 GB DDR4 |
| GPU | RTX 2070 `10de:1f07`（SUBSYS `86711043`，BDF `01:00.0`，VBIOS `90.06.18.00.ee`）+ Intel UHD 630 |
| OS / 驱动 | Windows 11 25H2 `26200.10075`；NVIDIA `621.01`（GSP，`EnableGpuFirmware=1`） |
| 安全栈 | VBS status **2**（VBS running），HVCI runtime **clear**；Secure Boot off；SDEV absent |
| 虚拟化 | `vmcompute` / `hvservice` / `vpcivsp` 均 Running；WSL2 `archwsl` 安装 |
| 电源 | S3 + 休眠可用；Fast Startup 被策略禁用 |
| 解锁 | 内部 `NV-UNLOCK` 分区 `loader.log`：`tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x8 readout=0x0 canary=intact D0`，`tu10x:unlock=true` |

这台机器同时开着 VBS、Hyper-V、WSL2，2070 处于解锁态，**S4 休眠正常**
（业主实测）。但本机事件日志里同样有 `vpcivsp` 40，形状是 S3：

```text
12-11 04:48:16  Kernel-Power 40  \Driver\vpcivsp stopped the power transition
12-11 04:48:16  Kernel-Power 42  系统正在进入睡眠状态，原因 Button or Lid
12-11 04:48:19  Kernel-Power 107 系统已从睡眠状态恢复
```

12-02 到 12-11 每天多次，都是同一形状：veto 后约 3 秒回到 S0，并没有
挂死；S4 没有这个 veto。这说明：

- `vpcivsp` 40 **可以是非致命的**，系统能 abort/return；
- 2070 解锁 + VBS on + Hyper-V + WSL + S4 正常是已存在的组合，
  "解锁 + Hyper-V 不能休眠"不是普遍结论；
- D#333 的关键是它机器上的 **S4 路径 + VPCI 分配状态**，而不是
  Hyper-V/WSL 本身。

另外，本机启动 `archwsl` 后检查 `pnputil`，没有新增 `VPCI\` 子设备
（只有 `ROOT\VPCIVSP\0000`）；WSL2 的 GPU-PV 走 VMBus/`dxgkrnl`，不建
VPCI 分配。WSL 本身不太可能是那个 assigned device。

## 3. 可能触发链（按可能性排序）

### A. Hyper-V VM 的 GPU-PV 分区 / VPCI 分配（最可能）

如果一个 Hyper-V VM 配了 `Add-VMGpuPartitionAdapter`，宿主 GPU 被分区
给 VM；`vpcivsp` 可能把这个 partition/VF 记为 assigned client。休眠时
VM 的 GPU 分区要 save/detach；解锁后的 GPU 状态可能让
`VirtualDevicePrepareForHsr`/save 失败，`m_AssignedDevicesCount` 不归零，
S4 被 veto。这条链同时解释"解锁 + Hyper-V 才出现"和"关 Hyper-V 就好"。

### B. VBS / VTL1 设备

`CreateDevice` 的日志串里有 `TargetVtl`，说明 VPCI 也能给 VTL1（VBS）
建设备；VTL1 设备 detach 失败同样会 veto。报告者把 Hyper-V 和 VBS
一起关掉，没有单独测 "Hyper-V on + VBS/HVCI off"。开发机 VBS status 2
+ S4 正常，说明 VBS 本身不是充分条件，但仍需分离。

### C. loader 手术留下的 stale VPCI client

如果报告者没有任何 VM/GPU-PV，可能是 loader 的 FLR/桥 BME/decode/GOP
手术（或多次重放）留下 stale VPCI client。判别：read-only（无手术）→
agitate-only（全手术、零 BAR0 写）→ TX 三阶。

### D. Windows 23H2 / `vpcivsp` refcount 泄漏

23H2 Pro 的常规 servicing 已在 2025-11-12 结束（Microsoft Lifecycle）。
`vpcivsp` 在 WSL #10005/#41119、25H2 的 Reddit 线程里都有"无 VM 也
veto"的独立报告。先更新到受支持 build/最新累积更新，再判断；驱动
610.88 也可换 621.47 对比。

### E. Away Mode / 服务电源请求

报告者见过一次 Away Mode。`powercfg /requests` 会列出持有
`AWAYMODE`/`DISPLAY`/`SYSTEM` request 的进程/驱动；它不是 veto 本身，
但会改变 S4 路径，导致"屏幕灭、系统仍跑"。

## 4. S4 时序与卡点判别

Windows 休眠大致分四段：

1. **query-power**：电源管理器发 `IRP_MN_QUERY_POWER`；`vpcivsp` 在这里
   按 `m_AssignedDevicesCount` veto → event 40。正常路径 abort 并回 S0
   （本机 S3 就是这样）。
2. **set-power / 保存设备状态**：驱动进 D3、保存状态；`vpcivsp` 走 KSR
   通知、`VirtualDevicePrepareForHsr`、`VirtualDeviceBeginSave`；GPU-PV/VM
   partition 也在这里 save。
3. **写 hiberfile**：内存镜像写入 `C:\hiberfil.sys`，硬盘灯持续亮数秒。
4. **ACPI S4**：固件断电。

报告者的 `Kernel-Boot 27 boot type 0x0`（冷启动，没有 hiberfile 恢复）
说明 **hiberfile 没有成功写完**，卡点在第 1–2 段，而不是第 4 段。
可能的形态：

- veto 后 abort 不干净：显示驱动已进 D3，屏幕黑；系统仍在 S0（风扇/
  灯亮），但显示回不来，用户以为挂死；
- GPU-PV/VM save 卡住，计数不归零，转换停在半路；
- 系统进入 Away Mode（屏幕/音频关、系统继续跑），长按电源后留下
  41/6008。

判别手段：

- **硬盘灯 + `hiberfil.sys` 时间戳**：灯不亮/时间戳不变 → 卡在
  query/save/显示关闭；灯亮几秒后停/时间戳更新 → 写盘已发生，卡在
  后面。
- **短按电源键**（不是长按）或动鼠标：屏幕回来 = 系统活着
  （Away Mode/显示 D3 恢复失败）；完全无反应 = 真挂。
- **`verbosestatus=1`**：`HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\
  Policies\System` 下 DWORD `verbosestatus=1`（确认
  `DisableStatusMessages` 不存在或不为 1）。它主要显示关机/注销阶段；
  休眠路径未必逐驱动显示，但能看出是否走到"准备休眠/保存设置"。
- **`powercfg /requests` / `/a`**（管理员）：看 `AWAYMODE`/`DISPLAY`/
  `SYSTEM` 的 requester 和系统支持的睡眠状态。
- **事件日志**：`Kernel-Power` 40/41/42/107/187/188，`Microsoft-Windows-
  Hyper-V-*`；导出 `wevtutil epl System C:\System.evtx`。
- **更深**：`wpr -start Power -filemode` → 复现 → `wpr -stop`；或用
  `CrashOnCtrlScroll` 在卡住时 Ctrl+ScrollLock 两次抓 kernel dump，
  看 `vpcivsp`/GPU 的 IRP 栈。

## 5. 报告者下一步（按顺序）

1. 记录失败轮前的：`powercfg /requests`、`powercfg /a`、`Get-VM`、
   `Get-VMHostPartitionableGpu`、`Get-VMGpuPartitionAdapter -VMName *`、
   `Get-VMAssignableDevice -VMName *`、`Get-PnpDevice` 里的 `VPCI\` 设备、
   `wsl -l -v`、`docker ps`、VBS/HVCI 状态、`nvidia-smi` P-state。
2. `wsl --shutdown` + 退出 Docker + 关闭所有 VM → 休眠。
3. read-only → agitate-only → TX（均 Hyper-V on）三阶。
4. Hyper-V on + 只关 VBS/HVCI（保留 `hypervisorlaunchtype auto`）→ 休眠。
5. 更新 Windows（23H2 Pro 已 EOL）/ NVIDIA 驱动 → 复测。
6. 仍挂：附 `loader.log`、`powercfg /requests`、System 事件日志、
   VPCI/VM 清单；WPR/kdump 抓栈。

## 6. 外部参照

- [WSL #10005](https://github.com/microsoft/WSL/issues/10005)：WSL 下
  `vpcivsp` "stopped the power transition"，hibernate 被阻止；已关闭，
  但事件形状相同。
- [WSL #41119](https://github.com/microsoft/WSL/issues/41119)：Hyper-V
  开启时 standby 恢复失败，日志同样报 `vpcivsp` stopped the power
  transition；无需运行 VM。
- [Microsoft：启用详细启动/关机/登录/注销状态消息](https://learn.microsoft.com/en-us/troubleshoot/windows-server/performance/enable-verbose-startup-shutdown-logon-logoff-status-messages)
  （`verbosestatus` 的出处）。
- 本仓 [#323](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/323)：
  S4 休眠 + loader 重放的正常路径。

## 7. 边界

- 报告者未附 `loader.log`、`powercfg /requests`、VM/VPCI 清单、
  `hiberfil.sys` 时间戳或 WPR/dump；触发链未定案。
- 驱动反汇编基于本机 26100；23H2 22631 只核对了公开 strings 的符号/
  断言，未逐指令核对 23H2 二进制。
- "GPU-PV 分区/VF 被 VSP 记为 assigned client"是候选机制，不是已证实
  的因果；§5 的测试用于确认。
- 开发机的 S4 正常是业主实测；事件日志证明其 `vpcivsp` 40 只出现在
  S3 路径，不证明所有 S4 配置都安全。
- 不要把本笔记写成"Hyper-V/VBS 与 S3/S4 普遍冲突"；正确口径是
  "机器特定的 VPCI 分配/保存状态 + S4 路径"。
