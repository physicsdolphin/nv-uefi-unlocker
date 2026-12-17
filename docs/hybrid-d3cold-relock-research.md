# 混合模式 D3 回锁研究：Legion Y9000K 2022（#331）

> 2026-12-12。对象：issue #331（Luvric0574）。机器：拯救者 Y9000K 2022（82TD，
> 国际名 Legion 7 16IAX7，i9-12900HX）/ RTX 3080 Ti Laptop（GA104S，`10de:2460`）/
> BIOS K1CN48WW（2024-07-10）。现象：EFI 事务全绿，独显直连 Windows 内 UNLOCKED，
> 混合模式交棒后 <10s canary 清零；`ACPI D3Cold Support`（`Setup`/`EC87D643-…`
> 偏移 `0x6E0`）三条路写不进；Legion Zone 切独显模式能改 `A04A27F4-…` `Setup`
> 偏移 `0x1AA`（4→2）。
>
> 研究产物在 `.fw-k1cn48ww/`（不入库）：官方包、解包镜像、61 张反编译 ACPI 表、
> 13 个关键 DXE/SMM 模块。本文只录结论与偏移，不粘固件。

## 1. 固件档案

| 项 | 值 |
|---|---|
| 官方包 | `k1cn48ww.exe`（联想官网 ds557494，Legion 7 16IAX7），9,981,904 B |
| 钉 SHA-256 | `b9662247aefc41476750d8d7621d833056cbd3b911a79a720c7c054f98d07e51` |
| 签名 | Authenticode Valid，CN=Lenovo（DigiCert 时间戳）——官方原始文件 |
| 镜像 | `K1CN48WW.fd`，35,608,584 B，7z SFX + **H2OFFT** 刷写器 |
| 厂商裁决 | **Insyde H2O**（H2OFFT 全套 + 镜像内 6 处 Insyde 串、零 Aptio/AMI 模块名） |

**双 Setup GUID 现象**（报告者据此误判 AMI）：本机同时存在
`EC87D643-EBA4-4BB5-A1E5-3F3E36B20DA9`（AMI 民间经典；此处为主 Setup varstore，
IFR 36 处引用、21 个 DXE 模块内嵌）和 `A04A27F4-DF00-4D42-B552-39511302113D`
（Insyde 民间经典；Legion Zone 所写、HII varstore，16 处引用）。
**教训：varstore GUID 的"厂商归属"是民间统计，不能当固件厂商证据。**

## 2. NVRAM 写保护分层模型

报告者三条拒绝证据（Windows API err=19；setup_var 枚举不可见；dmpstore 静默拒绝）
的统一解释：

- **Windows 层**：`SetFirmwareEnvironmentVariableExW` + `SeSystemEnvironmentPrivilege`
  本来就能写 NVRAM（bcdedit 天天在用）。err=19（ERROR_WRITE_PROTECT）= 固件策略
  拒绝；"普通进程空写 err=5" = Windows 侧特权/ACL 拒绝。两层不同因。
- **固件层**：变量服务跑在 SMM（runtime 调用经 SW-SMI 进 SMRAM）。EndOfDxe 之后，
  DXE/OS 通道的 `Setup`/`SaSetup` 写请求被变量策略（EDK2 VarCheck/VariableLock +
  Insyde H2O 每变量 ACL）拒绝。`Setup` 被从 `GetNextVariableName` 枚举隐藏但按名
  可读，正是 ACL 行为特征。ru.efi/gsetupmod 在别机上拿到的 8
  （EFI_WRITE_PROTECTED）同类。
- **loader（UEFI 应用）暴力绕过 = 不可行**：loader 运行于 BDS 阶段（post-EndOfDxe，
  与 UEFI Shell 同权），SMRAM/TSEG 已锁。唯一活路是复用固件设计内的 SMI 入口
  （见 §3——但那是固定命令表，不是任意写原语）。
- SPI flash protect 位（FPT 直写会遇到的那层）与本案无关：拒绝发生在变量策略层，
  有明确状态码，不是静默/硬件级丢弃。

## 3. "特权通道"逆向结论

Legion Zone 写 `0x1AA` 的完整链路是**两段式**，均与"绕过变量保护"无关：

### 3a. WMI → AML → EC RAM（运行时状态）

主 DSDT 内 GameZone WMI 设备（`_HID PNP0C14`，`_WDG` 首项即
`887B54E3-DDDC-4B2C-8B88-68A26A8835D0` = `LENOVO_GAMEZONE_DATA`，方法入口
`WMAA`，共 27 个 GUID 项）。Linux 内核
[lenovo-wmi-gamezone](https://docs.kernel.org/wmi/devices/lenovo-wmi-gamezone.html)
与开源 LenovoLegionToolkit 是该接口的协议参考。

`WMAA` case `0x41`（SetIGPUModeStatus，即"切独显模式"）：

```asl
IGPM = (ToInteger (Arg2) & 0x03)       // 2 位显示模式
^^PC00.LPCB.EC0.HIND = 0x53            // EC RAM 窗口选体 0x53
Local0 = ^^PC00.LPCB.EC0.HDAT & 0xF0
^^PC00.LPCB.EC0.HDAT = IGPM | Local0   // 模式位写入 EC RAM 0x53
```

`0x40` 读回、`0x42` = NotifyDGPUStatus，与内核文档方法 64/66 一一对应。
EC RAM 由 EC 自管，无 ACL 之说——这段天然"能写"。重启后固件从 EC 读值物化
启动配置（"重启生效"的原因）。

### 3b. SW SMI → LegionZoneSmm → SMM 内 HII 回写（真正的变量写）

镜像里存在名为 **`LegionZoneSmm`** 的模块（FFS `a0568e19-0b26-aacf-513d-58f6eb6570a9`）。
反编译（idalib）核心逻辑：

```c
// SMI handler（触发口 0xB2，数据口 0xB3）
v0 = inb(0xB3);
switch (v0) {
    case 1..4: sub_15A4(v0); break;          // 某 368B 配置的两个布尔位（+0x70/+0x71）
    case 0xB:  sub_16A4(0); break;           // 426B "Setup" 配置偏移 0x1AA = 4
    case 0xC:  sub_16A4(1); break;           // 同偏移 = 2
}
outb(0xB3, 0);
```

`sub_16A4`：`SmmLocateProtocol(EFI_HII_CONFIG_ROUTING)` → `ExportConfig("Setup")`
→ 改 `0x1AA` 字节（**4=动态/混合，2=独显**，与报告者实测逐字吻合）→
`RouteConfig` 落盘。**SMM 上下文里的 HII/变量服务是受信路径**，DXE/OS 通道会被
ACL 拒绝——这就是"系统里存在能写保护变量的特权通道"的全部机制。

AML 侧无任何 0xB3 操作（全表检索零命中；0xB2 的 AML 使用仅见他处，如 MXDM 写
0x7C），SMI 命令 0xB/0xC 的触发者是 **OS 侧直接端口写**（Lenovo 软件栈的内核
驱动，具体 .sys 待报告者 driverquery 确认）。

### 3c. 对我们的意义

- 该通道是**固定命令表**（1–4、0xB、0xC），不是任意变量写原语。
  目标 `EC87D643` `0x6E0`（D3Cold）不在命令表上，**无法借道**。
- loader 复刻 SMI 触发（写 0xB2/0xB3）技术上可行（boot services 下端口 IO 无
  人拦），但只能重放上述固定命令，对 0x6E0 无用。
- 若未来确需持久写 EC87D643：候选是 IhisiSmm（Insyde IHISI SMI，H2OUVE 背后
  的协议）与 LenovoVariableSmm 的深挖——单列后续课题。持久写本身与本项目
  "易失覆盖、每引导重放"的哲学相悖，不作为主线。

## 4. 混合模式断电链全图（AML 证据）

61 张表里与本机 dGPU 相关的关键件：

| 表 | 内容 |
|---|---|
| DSDT（478,663 B，OEM "INTEL SKL"） | PEG0–3 端口骨架 + GameZone WMI + `SGOV/GGOV` GPIO 助手 + RD3C 常量 |
| SSDT-HgPeg（305 B） | `PC00.PEG1.PEGP._ON/_OFF` 薄包装 → `PEG1.PON()/POFF()` |
| SSDT-NvdPegTb（Insyde Nvd 表） | `PEGP._PS0/_PS3`（OMPR 门）、NVOP DSM、`GC6I/GC6O`、MUX WMI（13963E60）、SMIP(0xB2) |
| SSDT-Adl\*（15 张 SKU 变体，固件择一加载） | `PowerResource(PXP)` + `PON/POFF` + 端口 `_PR0/_PR3` |

**断轨共有三条路径**，全部经 AML（GPIO/EC），无 SMM 断电：

1. **PXP._OFF → POFF**（RTD3/D3cold 主径）：
   `Sleep(LNRD) → \PIN.ON(RSTG)`（PERST# 置位）→ `SPCX(SCLK,0)`（参考时钟关）
   → `\PIN.OFF(PWRG)`（**电源使能 GPIO 断电**）→ WAKG/EHDW/CEMP 收尾；
   随后 `EC0.VGC6=1`、`GZFD.HTPL()`。
2. **PEGP._PS3**（D3 迁移径，`OMPR==3` 门）：VGA shadow 保存 → 转 ①。
3. **GC6I**（NVIDIA GC6 径，`TDGC==1` 门）：`EC0.VGC6=1` → 链路关 → PERST#，
   轨由 EC 协同切断（GC6O 为逆过程）。

关键门变量：`RD3C`（编译期常量 `Name (RD3C, 0x02)`，每端口一份——D3cold 能力
广告，`_S0W` 据此返回 4）、`NVGE==0x14` 门、`TDGC`（GC6 使能，运行时由驱动侧
_DSM 设置）。

**推论：dGPU 断轨 100% 走 AML/GPIO，DSDT/SSDT 内存补丁可以完全封死**——
Windows acpi.sys 消费 EFI 配置表 RSDP 指向的内存表，不回读 flash
（先例：[ReBarUEFI DSDT Patching](https://github.com/xCuri0/ReBarUEFI/wiki/DSDT-Patching)、
X58Above4G；本项目 reading-notes 已录）。

## 5. ACPI patch 设计（立项要件）

写操作分级：这是**新的写类**（固件 ACPI 表内存），依宪法 §1.7 需单独立项 +
模拟器/负控 + 用户显式确认。设计要点：

**Patch 形态**（全部同长、字节级，规避 AML 长度前缀问题）：

| # | 目标 | 改法 | 效果 |
|---|---|---|---|
| P1 | `RD3C`（PEG1 那份拷贝） | `0x02`→`0x00` 单字节 | 停 D3cold 广告，`_S0W` 变浅 |
| P2 | `PXP._OFF` 方法体 | `A4 00`（Return 0）+ `A3`（NoOp）填充至原长 | 断轨主力封死 |
| P3 | `GC6I` 方法体 | 同上（或钉 `TDGC` 恒 0） | GC6 径封死 |
| P4（可选） | `_PS3` 的 OMPR 门 | 钉 0 | D3 迁移不再触发断轨 |

组合建议 P1+P2（+P3 若 Start=4 证据显示 GC6 径活跃）。`_ON` 保持原样
（幂等上电无害）。表头校验和（+9）重算；表长不变故 XSDT/FACP 指针零改动。

**工程依托**（本仓已有）：
- 表定位链（`acpi_dump.rs:363` `find_rsdp`、`acpi_dump.rs:326,442-522` FACP→DSDT
  陷阱与跟随、`platform.rs:337` 表收集；`tx.rs:2530` 现在不再做 find_rsdp）；
- 活体固件表手术 + 校验和重算先例（`ebswatch.rs:750` `fix_gbs_crc` 对 gBS 的
  指针置换）；
- `\tx-acpi-dump` 已于 2026-12-16 移除；原始运行时表转储并入 `acpi_patch = scan`，
  仍在 CONFIRM 通过后执行（`tx-ini.md:67-68`、`acpi_patch.rs:282-285`），用于钉
  偏移与事后核验。

**钉死纪律**：按目标机**运行时** dump 的 DSDT/SSDT SHA-256 钉偏移（镜内表与
运行时表可能不同——固件按 SKU 选 Adl\* 变体并可能动态改表）；BIOS 版本或表
hash 不符即拒绝执行（宪法 §1.5 精神）。

**残余风险与判别**：
- PXP._STA 读 GPIO 实态；_OFF no-op 后 OS 认为已断电而 _STA 仍报 on 的状态机
  错位——靠 P1（不进 D3cold）为主、P2 为兜底的组合降低暴露面；
- EC 侧自主断轨（GC6 的 EC 深层行为）理论上可绕过 AML——由 Start=4 对照 +
  patch 实测裁决；
- 驱动侧行为不变量：D3cold 退出路径 nvlddmkm 会重初始化；AON 岛（FEAT PLM/
  选择器）活过 FLR（本项目多处实证），解锁仍保——但需 POST-D3cold 读回验证。

**负控**：OVMF/QEMU 冒烟（patch 后表 checksum 与启动完整性）+ TU106 台式机
（其 PEG _PR3 DSDT 已归档 `docs/evidence/tu106-1f07-acpi-dump/`）先行。

**落地状态（2026-12-15 更新：三档门控 + v2 定位）**：臂升级为三档——无文件
（惰性）/ `mode scan`（只读分类：GPU BDF 全路径锚定的结构规则 a/b/c，报告落盘
`\acpi-scan.txt`（副本 `\acpi\scan.txt`；`acpi_patch.rs:635,652`），零写入）/
`mode patch`（或缺省 = patch，兼容全部已发描述符；
v2 定位形态 `edit method NAME [parent PR] [pick N]` 免偏移——定位逻辑进 loader，
与扫描同规则，歧义即拒）。可行性研究（AML 格式/内容多样性、语料 3/3 金标
PASS 假阳性 0、boot 期扫描的结构性优势）见
[acpi-autoscan-study.md](acpi-autoscan-study.md)；Rust 规范实现
`loader/src/acpi_scan_core.rs`（sim 55 例含 TU106 真表与 Y9000K parity）；
OVMF 三档冒烟全绿（[acpi-patch-tiers-ovmf](evidence/acpi-patch-tiers-ovmf/README.md)：
scan 报告落盘 + v2 locator 解析同体 0x48..0x6e 读回 PASS + 未知方法拒收 +
legacy 兼容）。TU106 真机阶梯 2026-12-15 闭环（scan 轮 1 靶金标命中 →
patch 轮 locator 读回 FINAL 1/1，[tu106-scan-redo-1215](evidence/tu106-scan-redo-1215/README.md)）。
历史：引擎 2026-12-12 并入主线——`loader/src/acpi_patch_core.rs`
（纯核心：描述符解析/整表 SHA-256 钉死/先验后写/读回验证/回滚，主机端测试
`sim/tests/acpi_patch.rs` 2026-12-12 并入时 9 例全绿、现 25 例）+ `loader/src/acpi_patch.rs`（UEFI 包装：
RSDP→XSDT/FACP→DSDT 候选收集、TOTORONG 式阶段日志）；臂 =
`\tx-acpi-patch.txt`（内容型 marker，描述符格式见 [tx-ini.md](tx-ini.md)），
仅 CONFIRM 通过后执行，无文件即惰性；`cargo efi`/`efi-tx` 双构建绿。

**验证阶梯进度（同日）**：①主机侧生成器 `tools/acpi_patch_gen.py`
（--list/--noop-method/--set-const，嵌套保守闸 + iasl 往返复核，selftest 双表
绿）；②OVMF/QEMU 冒烟四项全过（确定性双跑、DBUG no-op PASS 读回、错 hash
REFUSED 零写入、启动链无恙——[acpi-patch-ovmf-smoke](evidence/acpi-patch-ovmf-smoke/)）；
③TU106 首测**已跑通**（2026-12-13：`PASS SSDT/PegSsdt 0ee15c26→56ae776d
verified by read-back` + `FINAL 1/1`，解锁事务同 boot 共存绿、Windows 正常
引导——[acpi-patch-tu106-first](evidence/acpi-patch-tu106-first/)；附带修正
OEM-id 填充（NUL vs 空格）交叉核对误报）；
④Y9000K 描述符**已生成并投递前验证**（2026-12-13：报告者运行时 dump 到货，
运行时表 `LENOVO/CB-01` 与镜像内 `Adl*` 变体不是同一张表——钉运行时表
`ssdt-0a` pick-6 `PXP._OFF` 466B + `ssdt-0c` `GC6I` 137B 双 no-op；引擎
`MAX_EDIT_BYTES` 64→1024 适配方法体尺度；OVMF 真二进制负控 `2×REFUSED
FINAL 0/2` 长解析+零写入双证——[acpi-patch-y9000k-331](evidence/acpi-patch-y9000k-331/)；
dump 取自独显直连轮，混合模式表集若异则钉拒收（安全侧）→ 重钉流程已备）；
⑤实机闭环（2026-12-15）：首轮 1/2（ssdt-0c 按模式选表拒收；19 表逐 hash
对比 17 张逐位一致；第 19 张 = 305B `PEGP._OFF` 包装表）→ 断轨复盘补出
**`PEG1.POFF` 独立断轨序列**（305B 包装 + DSDT `VDOF` 两路活调用，首轮漏封）
→ v2 三 edit（0a：PXP._OFF@0x7739 + POFF@0x7c02；0c 混合变体：GC6I@0xe00）
→ 报告者实跑 `FINAL 2/2 verified by read-back`、补丁后 hash 与本地预合成
逐位一致、混合模式 10s/70s/190s + 合盖睡眠/唤醒 ≥3 次 UNLOCKED+canary
intact、干净回滚无残留——**混合模式 D3 回锁关闭，EC 自主断轨假设否证**。
附带的工程教训：v2 描述符 4136B 超 `MARKER_READ_CAP=4096` 静默截断
（fail-closed 拒收救场），OVMF 发布前冒烟抓住 → cap 65536 + acpi.2。
证据：[acpi-patch-y9000k-331](evidence/acpi-patch-y9000k-331/)。

## 6. 开放问题

1. SMI 0xB/0xC 的 OS 侧触发者（Lenovo 哪个 .sys）——待报告者 driverquery/安装
   目录清单。
2. IhisiSmm / LenovoVariableSmm 是否存在任意 Setup 写原语——仅当确需持久写
   EC87D643 时立项。
3. 报告者取证清单（运行时 ACPI dump、Start=4 对照、ebs-watch 等）——见 #331
   评论。

## 7. 延伸实证：G614JV（AD107 混合）休眠恢复 + ACPI patch（2026-12-15）

#331 的混合模式断轨机制在第二台机器上获得同类字段闭环：ASUS ROG Strix
G614JV（RTX 4060 Laptop `10de:28e0`，AD107，混合模式）此前"混合模式休眠
恢复掉解锁"，本轮首次热 patch 轮（v2.2.3-acpi.5，scan→patch 两步）：

- scan 档（19 表，2 靶 + 75 notes）：`RplSBTbt` 的 `PXP_._OFF`（`parent
  PXP_` pick 8，body `0x74fe..0x7663`，357 B，path
  `\Scope:\_SB_.PC00.PEG1.PowerRes:PXP_`，ev=GC6I,DL23,POFF）与
  `Opt2Tabl` 的 `GC6I`（pick 1，body `0x5ce1..0x5d66`，133 B，path
  `\Scope:\_SB_.PC00.PEG1.PEGP`，ev=GC6I,DL23）；
- `--from-scan` 机械生成 v2 描述符（整表 sha256 钉死），两次引导 locator
  解析同体窗 + 写后读回 PASS（`PASS SSDT/RplSBTbt
  576abcdef2f8..->e850edbfb4bc..`、`PASS SSDT/Opt2Tabl
  5fa43c087829..->6c74278d11ec..`、`FINAL 2/2`）；
- 按 patched 会话休眠（`powercfg /h off/on` 清旧 hiberfile → 重启经 U 盘
  引导建立 patched 会话 → S4）→ U 盘引导 resume（loader 重放解锁 + patch
  新固件表）→ **ACPI patch + 解锁系统内保留**（此前该机混合模式休眠恢复
  不保留）——业主判读构成成功证据；单 boot 解锁成功不计（ASUS 混合模式
  首次解锁固定行为）。
- 证据：[ad107-28e0-hibernate-acpi-1215](evidence/ad107-28e0-hibernate-acpi-1215/README.md)。
- 后续（v2.2.3-acpi.6）：**描述符-free 全靶档**已落地为实验档——同引导
  scan→classify→no-op patch，无描述符、强 `_ADR` 锚 only、先验后写 + 读回 +
  回滚全 boot 改动（该档在 v2.2.3-acpi.6 名为 `auto`，v2.2.3-acpi.9 起改名
  `all` 并移除旧名；现用 `tx.ini acpi_patch = all` 或仅含 `mode all` 的
  `\tx-acpi-patch.txt`）；OVMF 接线冒烟
  [acpi-auto-ovmf](evidence/acpi-auto-ovmf/README.md)。**G614JV 单引导真机
  首测一次成功**（19 表 2 靶 → 双 PASS 读回 → `FINAL 2/2`，结果表哈希与
  描述符轮逐位一致；
  [ad107-28e0-auto-first-1215](evidence/ad107-28e0-auto-first-1215/README.md)）。
- **热切换通道保留（2026-12-15，G614JV 现场 + 19 表 dump 闭合）**：
  auto patch 模式下 GHelper 经 ASUS SystemControlInterfaceV3
  （`AsusWmiAcpi.sys` → WMI `DEVS(0x00090020)`）热切换纯核显仍可用——
  独显从设备管理器正确消失（真实断电），切回混合模式读回 `not_unlocked`
  （完整掉电）。完整 19 表 ACPI dump（`acpidump -b`）已定位 AML 链：
  DSDT `ATKD.WMNB` 的 `DEVS 0x00090020` → `RGPU()` 发 Eject Request →
  `Opt2Tabl` `_EJ0` **直接调 `PEG1.POFF()`**（RplSBTbt，复位/时钟/电源
  GPIO）并置 `CUMA=1`（`_STA` 隐藏）→ `SECC(0x40,1)`；它不经过被 no-op
  的 `PXP_._OFF`，也不经过 `GC6I`（仅 `NVJT` DSM 调用）。逆向与证据见
  [asus-gpu-hotswitch-research.md](asus-gpu-hotswitch-research.md)、
  [ad107-28e0-hotswitch-acpi-1215](evidence/ad107-28e0-hotswitch-acpi-1215/README.md)。
- **TDR 记录更正与 v2.2.3-acpi.7 回退（2026-12-15）**：现场曾出现
  `\Device\Video3 UCodeReset TDR occurred on GPUID:100 / Resetting TDR`；
  业主随后更正该 TDR 爆炸来自隔壁 NVOC 项目做 DirectMeasure 读取频率的
  V3 结构体实验崩溃，**与 GCOFF 及本仓 ACPI patch 无关**。v2.2.3-acpi.7
  曾基于该误判改为根口能力门控（`_PR3`→`XPR3` + `_S0W`→`Return(0)`），
  已按业主要求完全回退。**v2.2.3-acpi.8** 的 `auto`（v2.2.3-acpi.9 起改名
  `all` 并移除旧名）恢复为 v2.2.3-acpi.6 的强 `_ADR` 锚 → classify 全靶 no-op；
  仅新增两档单路径消融：
  `tx.ini acpi_patch = D3` 只打 rule-a/b D3/断轨靶，`acpi_patch = GC6`
  只打 rule-c `GC6I`（两者的靶集合互斥），用于单路径对照解锁保留。
  **D3-only 消融首例（2026-12-15，业主判读）：`acpi_patch = D3` 现场为
  positive——解锁成功**（G614JV 上只 no-op `PXP_._OFF`，`GC6I` 保持原厂；
  [ad107-28e0-d3-only-1215](evidence/ad107-28e0-d3-only-1215/README.md)）。
  现场日志与更正留档：
  [ad107-28e0-gcoff-tdr-1215](evidence/ad107-28e0-gcoff-tdr-1215/README.md)。
- **#331 纯核显热切换约束与 D3 档分析（2026-12-16）**：报告者在 v2 三路
  补丁解锁后报告 `SetIGPUModeStatus(mode=1)` 切纯核显失败。核查 LLT 源码
  （`ab16eb1b…`）确认其默认纯核显模式就是同一个 GameZone WMI，无独立
  EC/AML 路径；Y9000K 的 `PEGP._EJ0` 调 `PXP._OFF`（ASUS G614JV 的 `_EJ0`
  直接调 `PEG1.POFF`），所以 v2/D3 封 `PXP._OFF` 后热切换直接失效，且
  `M239` 不再清零令 `HTPL` 返回 0。进系统回锁与热切换不是同一条完整链：
  前者有绕过 `PXP._OFF` 的 `_SB._OSC` → 305B `PEGP._OFF` 包装 →
  `PEG1.POFF`（及 `VDOF`/驱动 `GC6I`），后者必经 `_EJ0 → PXP._OFF`；
  两者共用末端 `PEG1.POFF`。自动扫描与 v2 三靶逐偏移一致，`D3` 档
  （`PXP._OFF`+`PEG1.POFF`，留 `GC6I`）静态覆盖已知回锁路，是否足够需
  现场 `acpi_patch = D3` 消融裁决；`D3` 不恢复纯核显热切换，当前自动档下
  Y9000K 二选一仍成立。详见
  [y9000k-331-hotswitch-d3-analysis.md](y9000k-331-hotswitch-d3-analysis.md)
  与 [evidence/y9000k-331-llt-hotswitch-1216](evidence/y9000k-331-llt-hotswitch-1216/README.md)。
