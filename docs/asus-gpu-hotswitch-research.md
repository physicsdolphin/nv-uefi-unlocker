# GHelper 热切换的 ASUS 通道逆向：AsusWmiAcpi.sys → WMI DEVS（2026-12-15）

> 现场新发现（G614JV，AD107 `10de:28e0`，描述符-free 全靶 ACPI patch 解锁模式，现 `all` 档）：
> 与"BIOS 关闭 ACPI D3Cold 选项 / 驱动 `EnableRuntimePowerManagement=0`"
> 导致纯核显热切换失效不同，在 **`all` 档（原 `auto` 档）ACPI 表补丁**模式下，GHelper
> 热切换纯核显仍然有效——进入纯核显后设备管理器里独显正确消失（真实
> 断电）；切回混合模式后读回提示 `not_unlocked`（完整掉电已发生）。即
> **ASUS 的 WMI 热切换通道不经过被我们 no-op 的 `PXP_._OFF` / `GC6I`**，
> 是当前解锁模式下保留下来的一条独立供电路径。
>
> 本文分三层记录：① GHelper 用户态如何发起切换（源码定位）；
> ② ASUS System Control Interface v3 驱动如何把它转成 WMI/ACPI 调用
> （`AsusWmiAcpi.sys` 逆向，静态分析）；③ 2026-12-15 拿到 G614JV 完整
> 19 表 ACPI dump（`acpidump -b`）后，把 `DEVS(0x00090020)` 闭合到
> 具体 AML/GPIO/EC 路径（§2.4、§5；证据
> [ad107-28e0-hotswitch-acpi-1215](evidence/ad107-28e0-hotswitch-acpi-1215/README.md)）。

## 1. GHelper 用户态路径（seerge/g-helper `ddece35`，2026-12-07）

源码副本：`reference/g-helper`（未入库）；关键文件 `app/AsusACPI.cs`、
`app/Gpu/GPUModeControl.cs`。

### 1.1 设备与 IOCTL

| 项 | 值 | 位置 |
|---|---|---|
| 设备路径 | `\\.\ATKACPI` | `app/AsusACPI.cs:32` |
| IOCTL 码 | `0x0022240C`（`IOCTL_ATK_ACPI_WMIFUNCTION`） | `app/AsusACPI.cs:33` |
| 方法标签 `DSTS`（读） | `0x53545344`（内存字节 `D S T S`） | `app/AsusACPI.cs:35` |
| 方法标签 `DEVS`（写） | `0x53564544`（内存字节 `D E V S`） | `app/AsusACPI.cs:36` |
| GPU Eco 控制 ID（ROG） | `0x00090020`（Vivo 变体 `0x00090120`） | `app/AsusACPI.cs:75-76,217` |
| GPU Mux 控制 ID（ROG） | `0x00090016` | `app/AsusACPI.cs:82,218` |
| 调用封装 `CallMethod` | 输入缓冲：`u32 MethodId` + `u32 argLen` + args；经 `DeviceIoControl(0x22240C)` 发出 | `app/AsusACPI.cs:389-425` |
| `DeviceSet(DeviceID, Status)` | 8 字节 args = `{DeviceID, Status}` → `CallMethod(DEVS, args)` | `app/AsusACPI.cs:442-456` |
| `DeviceGet(DeviceID)` | 8 字节 args = `{DeviceID, 0}` → `CallMethod(DSTS, args)`；返回 `u32 - 65536` | `app/AsusACPI.cs:491-499` |
| `SetGPUEco(eco)` | 先用 `DSTS` 读当前值；当前 1→0 或 0→1 时用 `DEVS` 写目标值 | `app/AsusACPI.cs:544-558` |

### 1.2 模式切换逻辑

- `GPUModeControl.SetGPUMode`（`app/Gpu/GPUModeControl.cs:80-157`）：
  - `GPUModeEco`（0）→ `SetGPUEco(1)`（无重启）；
  - `GPUModeStandard`（1，混合）→ `SetGPUEco(0)`（无重启）；
  - `GPUModeUltimate`（2，独显直连/MUX）→ 先 `SetGPUEco(0)` 再写
    `GPUMux 0x00090016 = 0`，随后 `shutdown /r /t 1`（需要重启）。
- `GPUModeControl.SetGPUEco`（`app/Gpu/GPUModeControl.cs:164-231`）：
  - eco=1 时先杀 GPU 应用、释放 NVAPI/GPU 控制、停止 NVIDIA 服务
    （`NvidiaGpuControl.StopNVService`）；
  - 调 `Program.acpi.SetGPUEco(eco)`（即上面的 `DEVS(0x00090020, 1)`）；
  - 等 `refresh_delay` 后刷新状态；eco=0 时重启 NV 服务、重建 GPU
    控制并重试；全程用 `LockGPUModes` 锁 UI。
- GHelper 另有一个未在主路径使用的直连 WMI 备选
  `DeviceSetWmi`（`root\wmi` → `AsusAtkWmi_WMNB` 的 `DEVS` 方法，
  `app/AsusACPI.cs:474-489`），与驱动走的是同一 WMI 方法语义。

因此 GHelper 的 Eco ↔ Standard 热切换 = 一次 `DEVS(0x00090020, 1/0)`
控制调用（配 NV 用户态服务停启），无重启、无 `GPUMux`。

## 2. 驱动逆向：ASUS System Control Interface v3 → `AsusWmiAcpi.sys`

### 2.1 包与文件指纹（Microsoft Update Catalog 官方源）

- 包名：**ASUS System Control Interface v3**（Catalog 详情页标题
  "ASUSTeK COMPUTER INC. System Driver Update (3.1.73.0)"，硬件分类
  `ASUS System Control Interface v3`）。
- 下载（2026-12-15）：
  `https://catalog.s.download.windowsupdate.com/c/msdownload/update/driver/drvs/2026/12/db367786-d8c0-4d0e-b089-f814fd3a583a_b7a26332c01cf87a05e46eb2fe0fff103003afb2.cab`
  - `drv.cab` 18056218 B，sha256
    `7de45680f9d5bc5e26f65c854b5d909be32412ee34dc406bdd1928fc338878c0`
- 解出 `asussci2.inf`（`DriverVer = 10/19/2026,3.1.73.0`，sha256
  `774b41bf7e8c63a75ba05e70e12b1d5081e27c9aab2845b305fd89b677272d24`）
  - `AddService = ATKWMIACPIIO, ...`；`DisplayName = "ATKWMIACPI Driver"`；
    `ServiceBinary = %13%\AsusOptimization\AsusWmiAcpi.sys`
- **驱动本体** `AsusOptimization/AsusWmiAcpi.sys`：51976 B，sha256
  `0f0a7bf9631751af691458831c9ee69845af19e8d49b57ad8f75f4250a060934`
  （PDB 路径字符串 `asuswmiacpi\x64\Release_MyASUS\AsusWmiAcpi.pdb`）。

### 2.2 设备与分发表（IDA 静态分析，imagebase `0x140000000`）

`DriverEntry`（`0x140008130`）→ `sub_140008000`：

- `IoCreateDevice(..., L"\\Device\\ATKACPI", ...)` +
  `IoCreateSymbolicLink(L"\\DosDevices\\ATKACPI", ...)`；
- `IRP_MJ_CREATE`/`IRP_MJ_CLOSE` = `sub_140007000`；
- `IRP_MJ_DEVICE_CONTROL` = `sub_1400070B0`。

`sub_1400070B0` 按 IOCTL 码分派：

| IOCTL | 含义（驱动日志串） | 处理函数 |
|---|---|---|
| `0x222400` | `IOCTL_ATK_ACPI_ASSIGN_EVENT` | `sub_140001C4C` |
| `0x222404` | `IOCTL_ATK_ACPI_FUNCTION`（旧 ATK 方法表，含 ID 重映射 `sub_1400021D4`） | `sub_140001A2C` |
| `0x222408` | `IOCTL_ATK_ACPI_GET_NOTIFY_CODE` | `sub_140001D88` |
| **`0x22240C`** | **`IOCTL_ATK_ACPI_WMIFUNCTION`（GHelper 用的）** | **`sub_140001E5C`** |

### 2.3 GHelper 的调用在驱动里变成什么

`sub_140001E5C`（0x22240C 处理）：

1. 读系统缓冲 `v4`：`v4[0]` = MethodId、`v4[1]` = argLen、args 从
   `v4+8` 开始；
2. 分配并清零 1024 B 缓冲，把 args 拷入；
3. 调 `sub_140002AF4`，传入 `MethodId = v4[0]`（**原样透传，不走旧
   ATK 映射**）、1024 B 输入/输出、args 缓冲；
4. 把返回缓冲拷回系统缓冲（`v4[0..outLen]`）。

`sub_140002AF4` 是 WMI 调用核心：

```
IoWMIOpenBlock(GUID 97845ED0-4E6D-11DE-8A39-0800200C9A66, 0x10, &block)
IoWMIExecuteMethod(block, L"ACPI\\pnp0c14\\ATK_0",
                   MethodId, 1024, &outLen, buffer)
```

即：GHelper 的 `DEVS`（`0x53564544`）/ `DSTS`（`0x53545344`） + 8 字节
`{DeviceID=0x00090020, Status=1|0}` 被驱动原样送到 **ACPI WMI 数据块
`AsusAtkWmi_WMNB`（GUID `97845ED0-4E6D-11DE-8A39-0800200C9A66`，实例
`ACPI\pnp0c14\ATK_0`）的方法 `DEVS`/`DSTS`**，由固件 ACPI WMI 实现执行。

（同驱动还会用 `IoWMIOpenBlock` 打开通知块 GUID
`0B3CBB35-E3C2-45ED-91C2-4C5A6D195D1C` 注册 ACPI 事件回调
`sub_1400076A8`，与 GPU 切换无关。）

### 2.4 固件 AML 侧：ATKD.WMNB → DEVS(0x00090020)

数据源：G614JV 2026-12-15 的 `acpidump -b` 完整 19 表 dump（DSDT
`Notebook` 636548 B sha256 `982109dd…`；SSDT `RplSBTbt` 与 `Opt2Tabl`
取自 auto-patch 引导，哈希与 auto 轮补丁后一致；证据见
[ad107-28e0-hotswitch-acpi-1215](evidence/ad107-28e0-hotswitch-acpi-1215/README.md)，
ASL 行号指 `G614JV.zip` 内 iasl 20260408 反编译结果 / 本目录
`key-asl-excerpts.txt`）：

1. **WMI 入口**：DSDT `\_SB.ATKD`（`_HID PNP0C14`，`_UID "ATK"`，
   `dsdt.dsl:121763-121860`）的 `_WDG[0]` GUID 即
   `97845ED0-4E6D-11DE-8A39-0800200C9A66`，对象 ID `NB` 对应方法
   `WMNB(3, Serialized)`（`dsdt.dsl:121982`）。Windows 实例
   `ACPI\pnp0c14\ATK_0` 因此落到 `WMNB`。
2. **参数布局**：`WMNB(Arg0, Arg1, Arg2)` 中
   `Local0 = Arg1 & 0xFFFFFFFF` 是方法标签（`DSTS=0x53545344`、
   `DEVS=0x53564544`）；`Arg2` 缓冲用 `CreateDWordField` 解出
   `IIA0=DeviceID`（+0）、`IIA1=值`（+4）、`IIA2..4`（+8/+12/+16）。
3. **DSTS `0x00090020`**（`dsdt.dsl:123053-123057`）：返回
   `UMAM | ^^PC00.LPCB.IVGA`（`UMAM` 在 DSDT `EXBU` 共享内存区
   `0x43425018`；`IVGA` 是 LPCB `MB00` 区 0xFE700B00+0xFA bit0）。
4. **DEVS `0x00090020`**（`dsdt.dsl:123708-123767`）：
   - 先 `PC00.LPCB.IVGA = IIA1`（LPCB `MB00` 共享位，`dsdt.dsl:119907,
     120021`）。
   - **`IIA1 == 1`（Eco / 纯核显）**：
     - `LPCB.CUMB = 0`（XCMS 索引 EC 空间 0x72/0x73，偏移 0x56，
       `dsdt.dsl:120209-120221`）；`LPCB.IECO = 0xEC`（同索引偏移
       0x57）；
     - `RGPU()`（SSDT `Opt2Tabl` `_SB.RGPU`，`ssdt17.dsl:121-141`）：
       `WOSR=1` → `Notify(\_SB.PC00.PEG1.PEGP, 0x03)`（**Eject
       Request**）→ `WGPD()` 等 `WOSR==0`（最多 200×100ms=20s）。
       Windows ACPI 处理 Eject Request 时执行 `PEGP._EJ0`
       （`Opt2Tabl`，`ssdt17.dsl:224-229`）：
       `\_SB.PC00.PEG1.POFF(); \CUMA = One; \_SB.WOSR = Zero`。
       `PEGP._STA`（`ssdt17.dsl:214-221`）在 `CUMA==1` 时返回 0，
       于是设备从 OS 视图消失（设备管理器独显消失）。
     - `PEG1.POFF`（`RplSBTbt` `Scope(\_SB.PC00.PEG1)`，
       `ssdt6.dsl:5101-5154`）：等 `LNRD` 后 `\PIN.ON(RSTG)`（复位
       GPIO 包 `P1RE/P1RP`，拉 PERST#）→ `Sleep(DLHR)` → 若
       `PRTP==2` `PSD3` → `SPCX(SCLK, Zero)`（关参考时钟）→
       `GPPR()==1` 时 `\PIN.OFF(PWRG)`（电源使能 GPIO 包
       `P1PE/P1PP`）→ 记录 `WOFF` → 可选 `SHPO(WAKG,0)` →
       `EHDW()`/`CEMP(0)` 收尾。
     - 回到 `WMNB`：若 `LPCB.HDRP != 0x33` 则 `SECC(0x40, 1)`
       （EC 命令口 `0x68/0x6C` 的 `SECC`，`dsdt.dsl:120175-120182`），
       `ODV3=0`；`HDRP==0x33` 时只写 `ODV3=0`。
     - `Notify(IETM, 0x88)`；`Sleep(0x1F4)`（500ms）后轮询
       `PC00.PEG1.D0ST == 0`（`RPCX` 的 PCIe 根口字段，最多
       500×50ms=25s），返回 1。
   - **`IIA1 == 0`（Standard / 混合恢复）**：
     `CUMA = 0`（`PEGP._STA` 恢复 0x0F 可见）→
     `Notify(PEGP, 0)`（Bus Check）→ `WAT2()`
     （`ssdt17.dsl:179-191`）等 `PEGP.VEID == 0x10DE`（`Opt2Tabl`
     `MSID` 区 `EBAS` 处的 16-bit Vendor ID，最多 25s）→
     `Sleep(0x0A)` → `Notify(PC00, 0)` → `IECO = 0` →
     `SECC(0x40, 0)` / `ODV3=1` → `Notify(IETM, 0x88)`，返回 1。

## 3. 为什么这条路径对解锁无害（与已失效的两条路径对比）

当前 `all` 档 patch（原 `auto` 档）只改两张 SSDT 的 AML 方法体（等长 `a4 00`+`a3`）：

- SSDT `RplSBTbt`：`\Scope:\_SB_.PC00.PEG1.PowerRes:PXP_._OFF`
  （`0x74fe..0x7663`，357 B）——OS/NVIDIA 驱动走 ACPI D3/RTD3 断轨的
  PowerResource 轨道切断方法；
- SSDT `Opt2Tabl`：`\Scope:\_SB_.PC00.PEG1.PEGP.GC6I`
  （`0x5ce1..0x5d66`，133 B）——NVIDIA GC6I 径。

2026-12-15 的 19 表 dump 确认了两张表里这两个方法已经是 `Return (0)` +
Noop 填充（补丁确实落在 Windows 消费的内存表上）。GHelper 的
`DEVS(0x00090020, 1/0)` 走的是 **ASUS WMI（pnp0c14）固件厂商通道**，
且其 AML 路径（§2.4）与被补丁的两个方法正交：

- `DEVS(…,1)` 的掉电执行者是 **`PEG1.POFF()`**：`RGPU()` 发 `Notify
  (PEGP, 0x03)` Eject Request，OS 执行 `PEGP._EJ0`，`_EJ0` **直接调用**
  `\_SB.PC00.PEG1.POFF()`，不经过 `PXP._OFF`（`_EJ0` 也不调用 `GC6I`）；
  `POFF` 自己完成 `PIN.ON(RSTG)`/`SCLK` 关/`PIN.OFF(PWRG)` 的完整断轨；
  `_EJ0` 还置 `CUMA=1`，使 `PEGP._STA` 返回 0，这就是设备管理器里独显
  消失的 AML 来源；
- `GC6I` 只被 `Opt2Tabl` 的 `NVJT` DSM（`JT_FUNC_POWERCONTROL`，
  `GPPC==1/2`）调用（`ssdt17.dsl:3915/3921`），不在 `DEVS` 路径上；
- `PXP._ON` 未被补丁，切回混合时 `CUMA=0` + `Notify(PEGP Bus Check)` +
  `WAT2()` 等 `VEID==0x10DE`，可正常重新上电/枚举。

因此：

- **BIOS 关闭 `ACPI D3 support`**（2026-11-18 实测）：删掉平台 D3/`_PR3`
  资源本身，导致 GHelper 热切换纯核显失效；
- **驱动级 `EnableRuntimePowerManagement=0`**（2026-11-20 实测）：拦住
  NVIDIA 驱动发起运行时 D3，GHelper 热切换同样失效；
- **ACPI 表 `all` 档 patch**（原 `auto` 档，2026-12-15 实测）：只 no-op 两个 AML 断轨
  方法，**保留平台 ACPI D3 机制与 ASUS WMI 通道** → GHelper Eco 仍能
  真正断电（设备管理器独显消失）；切回混合后因发生过完整掉电，
  AON/解锁态丢失（读回 `not_unlocked`）——这是预期，也是该模式适合
  G614JV 的原因：混合模式下防回锁，纯核显模式仍可供电管理，重引导
  `all` 档再解锁。
- **附带边界**：`PEG1.POFF` 是 `PXP._OFF` 的兄弟方法，当前 `all` 档 patch
  不动它（也不动 `_EJ0`），所以任何直接调用 `PEG1.POFF` 的路径（本机
  为 `_EJ0`，以及 DSDT `VDOF` 的 `RPxx` 槽位断电辅助）仍能物理断电。
  若未来需要连 GHelper Eco 一起封死，目标应是 `_EJ0`/`POFF` 而不是
  再加 `PXP._OFF` 补丁；当前模式有意保留热切换，不做此扩展。

## 4. 对判读的影响

- “GHelper 热切换纯核显失效”只属于 **BIOS 关 ACPI D3 / 驱动关 RTD3**
  两个旋钮；不能泛化为“任何锁轨手段都会破坏热切换”。ACPI 表补丁模式
  下热切换可用，且切回混合 `not_unlocked` 正是**完整断电**的直接证据
  （若只是驱动卸载/半状态，AON 解锁应仍存）。
- 该通道是纯用户态 `\\.\ATKACPI` + 内核驱动 WMI 转发，无 SMM 触发；
  可由用户态进程（GHelper 或自写工具）在一次调用完成 eco 切换。
- 若后续想让纯核显切换与解锁态两者兼得，现有证据是：每次回到混合
  模式需经 loader 重放（或接受 `not_unlocked` 直到下次引导）；不要
  用 BIOS ACPI D3 开关或 RTD3 键代替 ACPI 表补丁。

## 5. 固件 AML 侧（2026-12-15 已闭合：G614JV 19 表 dump）

原先缺的最后一跳已由 G614JV 的完整 19 表 dump（Windows `acpidump -b`，
ACPICA 20260408；`G614JV.zip` sha256
`257753c15854bab4c2f29e76974b532ee54fe37ed72f026824ee52c434770a79`）
闭合：

- WMI 设备：DSDT `\_SB.ATKD`（`_HID PNP0C14`，`_UID "ATK"`，
  `_WDG[0]` GUID `97845ED0-4E6D-11DE-8A39-0800200C9A66`，对象 ID `NB`）
  → `WMNB` 方法；`DSTS=0x53545344` 查询、`DEVS=0x53564544` 设置，
  参数缓冲 `{IIA0=DeviceID, IIA1=value}`。
- `DEVS 0x00090020 = 1`：置 `IVGA=1/CUMB=0/IECO=0xEC` →
  `RGPU()` 发 Eject Request → `_EJ0` 调 `PEG1.POFF()`（复位 GPIO
  `RSTG=P1RE/P1RP`、关 `SCLK`、按 `GPPR()` 关电源 GPIO `PWRG=P1PE/P1PP`）
  并置 `CUMA=1`（`PEGP._STA=0` 隐藏）→ `SECC(0x40,1)`（EC 端口
  0x68/0x6C）→ 轮询 `PEG1.D0ST==0`。
- `DEVS 0x00090020 = 0`：置 `CUMA=0`（`_STA=0x0F`）→ `Notify(PEGP Bus
  Check)` → `WAT2()` 等 `PEGP.VEID==0x10DE` → `Notify(PC00 Bus Check)`
  → `IECO=0` → `SECC(0x40,0)`。
- 分离边界：被 `all` 档 patch 的 `PXP_._OFF` 不在此链上（`_EJ0` 直接调
  `PEG1.POFF`），`GC6I` 只被 `NVJT` DSM 调用；因此热切换和切回上电在
  `all` 档模式下均保留。dump 中 `ssdt6`/`ssdt17` 为 `all`-patch 后
  版本（哈希与原 `auto` 轮一致），DSDT 为原版 `982109dd…`。

仍仅属厂商语义细节、不影响上述结论：`SANV` 运行期 NVS 中 `P1PE`/
`P1RE`/`P1WP` 的实际 GPIO 编号与极性（AML 只引用包，固件在运行期填值）；
`HDRP==0x33` 分支差异；`SECC(0x40, x)` 的 EC 侧详细含义；`UMAM` 高位
在 `DSTS` 返回值中的语义。

### 5.1 混合模式恢复（启动 GPU）路径

`DEVS(0x00090020, 0)` 本身只做状态复位和触发重枚举，真正上电在后续
ACPI 方法里（以下行号均为 19 表 dump 反编译结果，摘录见
`key-asl-excerpts.txt`）：

1. **WMNB / DEVS 值 0 分支**（`dsdt.dsl:123718-123726`）：
   - `IVGA = 0`（LPCB `MB00` 共享位，开头 `dsdt.dsl:123710` 统一写入）；
   - `CUMA = 0` → `Opt2Tabl` 的 `PEGP._STA`（`ssdt17.dsl:214-221`）从 0
     恢复为 `0x0F`，设备重新可见；
   - `Notify(PEGP, 0)` Bus Check → OS 重新枚举 GPU；
   - `WAT2()`（`ssdt17.dsl:179-191`）：每 50 ms 读 `PEGP.VEID`，最多
     500 次（25s）等 `0x10DE`；**超时静默 break，返回值不检查**；
   - `Sleep(10)` → `Notify(PC00, 0)` Bus Check → `IECO = 0`；
   - `HDRP != 0x33` 时 `SECC(0x40, 0)`（EC 端口 0x68/0x6C）；`ODV3=1`；
   - `Notify(IETM, 0x88)`，随后**无条件 `Return (One)`**。
2. **OS 重新枚举触发的上电入口**：
   - `PEGP._PS0`（`ssdt17.dsl:387-394`）：`_PSC=0`；仅当 `DGPS != 0` 时
     调 `_ON()` 并清 `DGPS`。`DGPS` 只在 `PEGP._PS3`
     （`ssdt17.dsl:402-416`）看到 `OPCE == 3` 时置 1（同时调 `_OFF()`、
     `OPCE=2`）；`OPCE` 默认 `0x02`，只有 `_DSM` function 0x1A 带
     `FLCH=1` 时才会由 `OMPR` 改写（`ssdt17.dsl:3322-3330`）。
   - 另一条是根端口 `PEG1` 的 `_PR0/_PR3` 返回 `PXP`
     （`ssdt6.dsl:5156-5172`），ACPI 核心在根口 D0 迁移时直接调
     `PXP._ON`。
   - `PEGP._ON`（`ssdt17.dsl:3397-3412`）：调 `\_SB.PC00.PEG1.PXP._ON()`；
     若 `GPRF != 1`，恢复 VGA 配置空间快照（`VGAR=VGAB`，`CMDR` 保存/
     恢复）。
3. **`PXP._ON` 主体**（`RplSBTbt`，`ssdt6.dsl:4439-4571`，`all` 档 patch 未改）：
   - 早退门：`CUMA==1`、`PSTA()==1`（`PIN.STA(RSTG)` 为真，即 reset
     已释放）、`IVGA==1 && CUMB!=0`、`PXP._STA()!=0` 任一成立即
     `Return(0)`；
   - `If (TDGC == One)` → 走 `GC6O()` 路径（`ssdt17.dsl:3797-3825`）；
   - 否则：
     1. `PON()`（`ssdt6.dsl:5033-5098`）：
        - `CEMP(1)`（CondRefOf）；`WAKG`: `SHPO(WAKG,1)` + `CAGS`；
          `DHDW()`（CondRefOf）；
        - `PRTP==2` 时 `PSD0(SLOT)`；
        - `PWRG`：若距 `WOFF` 不足 200ms（`0xC8` ms 冷却）先补 Sleep，
          然后 `PIN.ON(PWRG)`（`P1PE/P1PP` 电源使能），
          `Sleep(DLPW)`（NVIDIA/AMD）或 `Sleep(PEP0)`；
        - `SCLK`: `SPCX(SCLK, One, TMCS)`（`SCLK=0`、
          `TMCS=0x0BB8`；IPCS ClkReq override，`dsdt.dsl:29288`）；
        - `Sleep(2)` → `PIN.OFF(RSTG)`（`P1RE/P1RP` 释放 PERST#）→
          `Sleep(DLHR)`；
     2. `Sleep(0x1F4)`（500ms）；
     3. `L23D()`（`PEG1` 根口 `PXCS`，`ssdt4.dsl:701-730`）：仅
        `SCB0==1` 时执行；`L23R=1` 等最多 `0x20×16ms≈512ms`，清
        `SCB0`，再等 `LASX==1` 最多 `8×16ms≈128ms`；
     4. 等 `CULS >= 4`（PCIe link speed）最多 `0x40×16ms≈1.05s`，
        **超时直接 `Break` 继续**；
     5. `CMDR |= 0x07; D0ST = 0`；
     6. `While (PEGP.VEID != 0x10DE) { Sleep(1) }`（`ssdt6.dsl:4501-4504`）
        ——**无超时**；
     7. `LREN=LTRE; CEDR=1; NVID=HYSS; LREN=LTRE; CEDR=1`（LTR 配置）。

### 5.2 偶发“恢复后独显回不来、只能重启”的 AML 风险点

1. **`PXP._ON` 无超时死等（最强嫌疑）**：第 6 步
   `While (PEGP.VEID != 0x10DE) Sleep(1)` 在供电/链路/枚举未成功时永不
   返回；第 4 步 `CULS` 的 1s 超时只是 break 后继续进入该死等。`GC6O`
   路径同样有无限 `While (VEID != 0x10DE)`（`ssdt17.dsl:3818-3821`）。
   一旦命中，调用它的 ACPI 工作线程被卡住，后续重试/重新扫描也无法
   推进，只能重启。这是 ASUS 原生 AML 行为（`all` 档 patch（原 `auto` 档）
   只改 `PXP._OFF`/`GC6I`，没动 `_ON`/`PON`/`L23D`）。
2. **`DEVS` 静默超时 + 假成功**：`WAT2()` 25s 超时后仍返回；`WMNB`
   在 `0x00090020` 分支末尾无条件 `Return (One)`，所以 GHelper log 仍打印
   `GPUEco = 0 : OK`。若切换调用耗时约 25s 才返回，就是 `WAT2` 超时
   指纹（GPU 没回来）；若很快返回但设备仍缺失，重点查 `_ON` 是否根本
   没被触发或早退。
3. **上电入口门控与早退**：`_PS0` 只在 `DGPS!=0` 时调 `_ON`，而 `DGPS`
   只在 `_PS3` 且 `OPCE==3` 时置 1（默认 `OPCE=2`），否则只能依赖根口
   `PXP` 的 `_PR0/_PR3` 资源路径；`PXP._ON` 自身还有 `CUMA/PSTA/IVGA&
   CUMB/PXP._STA` 四个早退门。尤其 `PSTA()` 比较的是 `PIN.STA(RSTG)`
   与 `P1RP`；若 `POFF` 的 `PIN.ON(RSTG)` 未生效或 GPIO 读回不符，
   `PSTA()==1` 会让恢复路径直接跳过 `PON()`，GPU 保持断电。
4. **快速往返/异步竞态**：Eco 路径的 `RGPU()` 等 `_EJ0` 置 `WOSR=0` 最多
   20s，但返回值被忽略；如果 Windows Eject Request 处理延迟，`_EJ0`
   的 `POFF()+CUMA=1+WOSR=0` 可能晚到并与随后的 Standard 恢复交错。
   GHelper 侧 `refresh_delay=500ms`、`nv_delay=5000ms` 也不等待固件
   `DEVS` 超时；且 `IsStandardForceFix` 只对 GU605/H7606 生效，G614JV
   没有自动的 standard half-state 重试。
5. **复现时最值得留的证据**：
   - GHelper `log.txt`（exe 目录下 `appPath+"\\log.txt"`）：看
     `GPUEco = 0 : OK` 前是否卡约 25s、是否有 `Standard half-state`/
     `Error ...`；
   - 设备管理器或 PowerShell `Get-PnpDevice -Class Display`：10DE 设备是
     完全消失、带 problem code（10/43 等），还是残留隐藏；
   - 若 `PXP._ON` 已陷死等，重复热切换/重扫通常会一起卡住，重启是最稳妥
     恢复；若只是 `_ON` 未被触发/早退，单次补发 `DEVS(0,0)` 理论上可能
     拉起，但先抓证据再操作。
6. **2026-12-15 现场补充（G614JV 业主实测）**：失败时独显在设备管理器里
   **完全消失**（与纯核显模式同形），从未出现 code 43/10；恢复失败时
   事件日志出现过 `\Device\UVMLiteController0x1`：
   `CMDre 00000022 00003ffc ffffffff 00000007 ffffffff`。这与
   [faq.md](faq.md) 的 2026-11-22 离电启动 RTD3 边界记录同签名
   （`0xffffffff` BAR 读数 = 卡不在供电/链路态，NVIDIA 内核栈在访问
   未上电 GPU）。结合“设备完全消失”可排除“设备已枚举但驱动绑定失败”：
   失败点在 **Windows 没有重新建立 10DE devnode**——即 `PEGP._STA` 仍
   返回 0（`CUMA` 仍为 1 / `_EJ0` 晚到）、`Notify(PEGP,0)`/`Notify
   (PC00,0)` 未被 PnP 消费、或上电/链路未完成（`PXP._ON` 早退或死等）
   三者之一。下次复现可先比较事件时间戳与 GHelper `log.txt` 的
   `Running eco command 1/0`：若 `CMDre ... ffffffff` 发生在 eco 点击
   附近，可能是断电瞬间驱动拆除噪声；若发生在 Standard 点击之后，则
   是恢复失败指纹。另可先试不改代码的 `pnputil /scan-devices`
   （设备管理器“扫描检测硬件改动”）：若独显回来，说明是 Bus Check/
   重枚举未消费而非 `PXP._ON` 死锁；若不回来且 GHelper log 卡 ~25s，
   优先怀疑 `PXP._ON` 的无超时 `VEID` 等待或 `_ON` 未成功执行。

## 6. 复现与产物

- GHelper 源码：`reference/g-helper` @ `ddece35`（`app/AsusACPI.cs`、
  `app/Gpu/GPUModeControl.cs`）；
- 驱动包与解包产物：`.asus-sci/`（scratch，不入库）：
  `drv.cab`、`extract/asussci2.inf`、`extract/AsusOptimization/AsusWmiAcpi.sys`；
- IDA 数据库：`.asus-sci/extract/AsusOptimization/AsusWmiAcpi.sys.i64`
  （会话 `asus_wmi_acpi`）。关键地址见 §2.2–2.3；
- G614JV ACPI dump：`C:\Users\YLW-DORM\Downloads\G614JV.zip`（业主本机，
  不入库）；19 表原始 AML、`acpi-summary.txt` 与关键 ASL 摘录归档在
  [evidence/ad107-28e0-hotswitch-acpi-1215](evidence/ad107-28e0-hotswitch-acpi-1215/README.md)，
  解包/反编译 scratch 在 `.g614jv-acpi/extract/`（不入库；含
  `msdm.dat` 故不整体入库）。
