# GHelper 热切换的 ASUS 通道逆向：AsusWmiAcpi.sys → WMI DEVS（2026-12-15）

> 现场新发现（G614JV，AD107 `10de:28e0`，auto ACPI patch 解锁模式）：
> 与"BIOS 关闭 ACPI D3Cold 选项 / 驱动 `EnableRuntimePowerManagement=0`"
> 导致纯核显热切换失效不同，在 **auto 档 ACPI 表补丁**模式下，GHelper
> 热切换纯核显仍然有效——进入纯核显后设备管理器里独显正确消失（真实
> 断电）；切回混合模式后读回提示 `not_unlocked`（完整掉电已发生）。即
> **ASUS 的 WMI 热切换通道不经过被我们 no-op 的 `PXP_._OFF` / `GC6I`**，
> 是当前解锁模式下保留下来的一条独立供电路径。
>
> 本文分两层记录：① GHelper 用户态如何发起切换（源码定位）；
> ② ASUS System Control Interface v3 驱动如何把它转成 WMI/ACPI 调用
> （`AsusWmiAcpi.sys` 逆向，静态分析）。G614JV 的 DSDT/SSDT 本体尚未
> 在本地留档，WMI `DEVS(0x00090020)` 到具体 EC/GPIO/rail 的固件手
> 后续需要该机 ACPI dump 再补（见 §5）。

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

## 3. 为什么这条路径对解锁无害（与已失效的两条路径对比）

当前 auto patch 只改两张 SSDT 的 AML 方法体（等长 `a4 00`+`a3`）：

- SSDT `RplSBTbt`：`\Scope:\_SB_.PC00.PEG1.PowerRes:PXP_._OFF`
  （`0x74fe..0x7663`，357 B）——OS/NVIDIA 驱动走 ACPI D3/RTD3 断轨的
  PowerResource 轨道切断方法；
- SSDT `Opt2Tabl`：`\Scope:\_SB_.PC00.PEG1.PEGP.GC6I`
  （`0x5ce1..0x5d66`，133 B）——NVIDIA GC6I 径。

GHelper 的 `DEVS(0x00090020, 1/0)` 走的是 **ASUS WMI（pnp0c14）固件
厂商通道**，调用目标是 ASUS ACPI WMI handler，不是上述两个 AML 方法。
两条路径正交，因此：

- **BIOS 关闭 `ACPI D3 support`**（2026-11-18 实测）：删掉平台 D3/`_PR3`
  资源本身，导致 GHelper 热切换纯核显失效；
- **驱动级 `EnableRuntimePowerManagement=0`**（2026-11-20 实测）：拦住
  NVIDIA 驱动发起运行时 D3，GHelper 热切换同样失效；
- **ACPI 表 auto patch**（2026-12-15 实测）：只 no-op 两个 AML 断轨
  方法，**保留平台 ACPI D3 机制与 ASUS WMI 通道** → GHelper Eco 仍能
  真正断电（设备管理器独显消失）；切回混合后因发生过完整掉电，
  AON/解锁态丢失（读回 `not_unlocked`）——这是预期，也是该模式适合
  G614JV 的原因：混合模式下防回锁，纯核显模式仍可供电管理，重引导
  auto 档再解锁。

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

## 5. 尚未钉死的下一跳（需要 G614JV ACPI 表）

驱动逆向只钉到 WMI `DEVS` 入口；`DEVS(0x00090020, 1/0)` 在固件里具体
如何断电（哪个 EC 命令 / GPIO / rail / 是否走 ASUS ACPI WMI handler 内
部独立方法）还没有一手 AML 证据，因为本地尚无 G614JV 的 19 表 dump
（只有 `docs/evidence/ad107-28e0-hibernate-acpi-1215/acpi-scan.txt`
的 19 个表 hash 列表）。下一步：

1. 在 G614JV 上导出运行时表集（loader `\tx-acpi-dump` 或 ACPI dump）：
   预期 ASUS WMI `DEVS`/`ATK_0` handler 位于 DSDT `Notebook`（636548 B）
   或某张 OEM 表；
2. 在 DSDT 中定位 `\_SB.PNP0C14` / `ATK_0` WMI 方法（`DEVS` 方法标签
   `0x53564544`）对 DeviceID `0x00090020` 的分支，看它是否写 EC RAM /
   调 `EC0` 方法 / 触发 SMI / 只走 ASUS 专用 power gate；
3. 对比 `PXP_._OFF`/`GC6I`（已被 no-op）确认两条路径在 AML 层的分离
   边界，并把 `DEVS` 控制 ID 表（`0x00090020` 等）纳入 `docs`。

## 6. 复现与产物

- GHelper 源码：`reference/g-helper` @ `ddece35`（`app/AsusACPI.cs`、
  `app/Gpu/GPUModeControl.cs`）；
- 驱动包与解包产物：`.asus-sci/`（scratch，不入库）：
  `drv.cab`、`extract/asussci2.inf`、`extract/AsusOptimization/AsusWmiAcpi.sys`；
- IDA 数据库：`.asus-sci/extract/AsusOptimization/AsusWmiAcpi.sys.i64`
  （会话 `asus_wmi_acpi`）。关键地址见 §2.2–2.3。
