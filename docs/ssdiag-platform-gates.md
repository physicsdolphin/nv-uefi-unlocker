# ssdiag 平台门与 MAP 被拒排查（issue #118 / B 站双例 / #319 闭环）

> 2026-11-02。ssdiag 0.6.3+ 的平台门与 denied-map 前置分类清单经过三例实机闭环（#118 卡巴斯基/B650M、B 站 5060/Win10、#319 卡巴斯基/26H2），本文是该机制的权威说明。
> 2026-11-15 增补（#244 轮）：HVCI 措辞勘误（§2）+ tier-2「secure PCI」0x1EA 整机蓝屏分层（§2a）+ 平台门两新行（§3）+ **§3 Secure Boot 行勘误**（旧行"ON=无法加载+工具先行拒绝"两处皆错，见该行）。
> 2026-11-15 第二轮查证更正：tier-2 的**文档化触发 = SDEV ACPI 表 + VBS running**（§2a 重写）；此前"SystemGuard 键 = 使能旋钮"无公开文档支持，**降级为保守二级信号**；ssdiag 0.8.1 同步改判据。
> 2026-11-15 第三轮（#244 ASSESSMENT 在役闭环）：`DeviceGuard\VirtualizationBasedSecurityStatus` 注册表值在 VBS-running 机器上**可能缺席**（T14s 实测），0.8.0/0.8.1 的 `Some(2)` 正判据在该机上静默失效——0.8.2 改 **fail-closed**（SDEV 在场 + VBS 不可验证 → 拒）。
> 2026-12-30 增补（#418 误拒闭环）：同一注册表值在 VBS-off 机器（ASUS ROG Flow Z13 GZ302EA + RTX 4090 Laptop USB4 eGPU，Win11 26H2 build 26300.10251，SVM disabled / HVCI off / VBS off）上**也可能缺席**；0.8.2+ 的 fail-closed 在 SDEV 在场时因此误拒。修复：**仅当** registry VBS 为 `None` 且 SDEV 在场时回退查询 WMI `Win32_DeviceGuard.VirtualizationBasedSecurityStatus`——`0/1` → 视为未运行放行，`2` / 非预期值 / 查询失败或超时 → 继续 fail-closed；查询结果（含失败）进程内缓存、4 s 超时并 kill+reap 子进程，其他分支不调用 WMI。
> 2027-01-01 增补（#528 OS 侧场景闭环）：Win11 24H2/26H2 关闭 `EnableVirtualizationBasedSecurity=0`/HVCI/SystemGuard/Secure Boot 后，Windows Hello/ESS 的 `Scenarios\WindowsHello` + `Scenarios\SecureBiometrics` 仍可让 VBS 运行态保持 2（WMI）；SDEV 在场时门继续 armed 是正确拒绝（非 #418 误报）。§2a 补 OS 侧排查路径与 ASUS 默认共存观察，判据不变。
> 2027-01-01 增补（#388 ACE 内核拦截）：`StartService failed win32 31/1450` 不只有杀毒软件/EDR——腾讯 ACE 反作弊的 `ACE-BOOT` 内核驱动也在同一层拦截临时 `pmxdrv`；#388 多例与 `sc stop ACE-BOOT`/`sc start ACE-BOOT` A/B 闭环。新增 §2b：本质与 AV/EDR 内核钩子同类，只需暂停 `ACE-BOOT`、扫描完成后恢复服务，无需卸载 ACE/游戏。
> 2027-01-02 增补（#510）：ssdiag 在 `PLATFORM:` / inventory advisory 中只读检测已知 ACE 服务（`ACE-BOOT`/`ACE-BASE`/`ACE-GUARD`），`StartService` 31/1450 错误路径会实时复查并追加 ACE 提示；新增显式 opt-in `--pause-ace`，仅在临时驱动 `StartService` 前后暂停/恢复原本 RUNNING 的已知 ACE 服务并读回验证（不修改启动类型/文件，恢复失败由清理钩子重试）。默认仍不触碰第三方服务。

## 1. 三个实机案例（同签名、同根因、不同杀软形态）

| | #118（GitHub） | B 站第二例 |
|---|---|---|
| 卡 / 平台 | 3080 Ti 2208 / B650M AM5 | 5060 28E0 / Lenovo，Win10 |
| ssdiag 版本 | 0.4.8（旧发现层） | 0.6.4 |
| 症状 | `MAP_PHYS win32 error 5`，"17 MiB 跨区间"假候选 | 发现层干净（0.6.x CfgMgr32 修复生效），MAP 仍全拒 |
| 杀软 | Kaspersky（用户态暂停无效） | Kaspersky（用户态退出无效） |
| 判决手段 | （当时无） | **0.6.3 前置分类清单**：HVCI clear → 排除①；无 CodeIntegrity 3077（驱动未被拒）+ 7045（驱动已载）→ 排除③；卡巴 14 个内核驱动 Running → **定位第 2 层：内核态杀软钩子** |
| 痊愈动作 | **卸载**卡巴斯基 | **卸载**卡巴斯基 |
| 痊愈后真读 | — | `PLM OPEN / SS0=0x88888888 / READOUT_1=0x00000000`（全速），VERDICT UNLOCKED |

**前两例共同教训（对用户最重要的一句）**：杀软的**暂停保护/退出用户态进程不卸载内核态过滤驱动**——AV 的内核钩子常驻，`MAP_PHYS` 照样被拒。判定内核层是否涉案，卸载（或临时移除其内核组件）是唯一充分测试。

**第三例（[#319](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/319)，2026-12-05，ssdiag 0.8.21）**：3050 Ti Laptop `25e0` / Legion Y7000P 2021（`H1CN58WW`）/ Windows 11 26H2 `26300.10075`。首报时引用配置态行 `core isolation (HVCI) = ON`，一度读作"首例 HVCI 运行态拒 map"；报告者随后补全平台门与事件日志——`HVCI runtime (CodeIntegrity) = clear`、`VBS status = unverified`（注册表值缺席）、`Secure Launch = not provisioned`、`SDEV = absent`、blocklist ON、SB off；CodeIntegrity 0 个 3077、无 pmxdrv 拒载；内核态 Kaspersky `AVP21.25`/`K4W-21-25` 过滤驱动（`klif`/`klhk`/`klflt`/`klgse`/`klids`、`cm_km`）在跑，另有 `QmProtector`。判定与上两例同层：**内核态 AV 过滤驱动 veto**——不是 HVCI（运行态 clear）、不是 blocklist、也不是 26H2 新例外。本例价值：首次在 `core isolation (HVCI) = ON` 配置态的机器上把同签名钉回第 2 层，给"HVCI 运行本身不拒 map"再加一条在役佐证；也再次证明"配置态 ON ≠ 运行态"。

## 2. MAP 被拒前置分类（0.6.3 起自动输出）

首个 `MAP_PHYS win32 error 5` 时输出一次，按可能性排序：

1. **内核态 AV/EDR 过滤驱动在 veto**——用户态杀软进程关闭**不**卸载它；验证 = 卸载杀软内核组件后重跑（#118/B 站双例均落在此层）；
2. **驱动实际未加载**——SCM 7045 只证明 SCM 层安装；查 System 日志 CodeIntegrity 3077/3089 是否拒载（Microsoft Vulnerable Driver Blocklist 名单核查：本 pinned pmxdrv 的 hash 经核对**不在** OS 内置与可下载名单中，2026-11）。

> **勘误（2026-11-15，#244 轮）**：原第 1 条「HVCI RUNNING 时 `MmMapIoSpace` 按设计拒绝」系 #118 时代的推断——当时两例 HVCI 均 clear，真凶是上层的杀软钩子，该说法从未被 RUNNING 态实证过。在役反证：**#188（VBS+HVCI on，SB off，26H2 26300.9818）/#204（HVCI ON，SB off）全量 probe（pmxdrv 载入 + ECAM 读）跑通**；#218（SB+HVCI+阻止列表全开）只跑过 `--inventory`（免驱动层，不构成 SB 下全量 probe 的证据——其解锁引导走路线 A 临时关 SB），勿当全量证据引用。HVCI 运行态保留在平台门里作背景位，不再当作拒因；真正的硬门在上一级 tier-2（§2a）。

## 2a. tier-2：VTL1 保护 MMIO（"secure PCI"）——0x1EA 整机蓝屏

形态：**不做 MAP（映射能成功），首次 ECAM 读直接整机蓝屏** `0x1EA SECURE_PCI_CONFIG_SPACE_ACCESS_VIOLATION`——[微软文档](https://learn.microsoft.com/en-us/windows-hardware/drivers/debugger/bug-check-0x1ea--secure-pci-config-space-access-violation)（2022-08 起）明文：secure PCI 启用时禁止 VTL0 直接映射 PCI MCFG 区间；强制点在 hypervisor/VTL1 层，比 error 5 严重一级（无恢复机会）。四参数：Arg1=故障指令 opcode（#244 实例 `0x8b`=MOV r32,r/m32）、Arg2=设备 RID、Arg3=config 偏移、Arg4=故障 RIP。首个在役样本 [#244](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/244)：ssdiag 0.6.8 POWER PMCSR 路径，pmxdrv 把 MCFG 映进用户态，用户态 `mov eax,[rax]` 触发（RID 0x5200=52:00.0、偏移 0）。

**文档化触发条件（2026-11-15 第二轮查证更正，此前 SystemGuard 键说作废）**：SDEV 本身是 **ACPI 规范 6.2（2017-05，UEFI Forum）引入的标准表**（§5.2.26 "Secure Devices (SDEV) Table"；微软为 VBS/secured-core/ESS 安全 I/O 路线推动入册，IBV 按 OEM 配置实现，非 BIOS 厂商私有）；[MS KB4568831 ThinkPad 排障页](https://learn.microsoft.com/en-us/troubleshoot/windows-client/performance/stop-error-lenovo-thinkpad-kb4568831-uefi)明文——**自 Windows 10 2004（19041.423，2020-07-31）起，SDEV 表存在且 VBS running 时**，非受支持的 config space 访问被封堵并产生 Stop error，**"parsing MCFG table and mapping configuration space to virtual memory"被点名**；[ESS 文档](https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/windows-hello-enhanced-sign-in-security)给出执行方：**SDEV 表由 Secure Kernel（VTL1）解析并强制**，不支持方式的读写"result in bug checks"；[CHIPSEC Windows 安装文档](https://chipsec.github.io/installation/InstallWindows.html)同一条件公式（并因此随附 PCI filter driver 走受支持路径）。两条文档合读还推出强制形态：**MCFG 映射路径被整体封**——SDEV 列的是安全设备（ESS 摄像头等），而 #244 读的是 GPU config，照样炸。SystemGuard/Secure Launch 与此**无公开文档关联**（[System Guard 文档](https://learn.microsoft.com/en-us/windows/security/hardware-security/system-guard-secure-launch-and-smm-protection)只讲 Secure Launch 配置/验证，不提 PCI config space）；#244 的 [2,3,4,5] 更像 secured 风格机器四件套**共现**（推断，非文档结论），[3]/[4] 降为背景判别位。

分层判据（**HVCI ≠ tier-2**）：

- HVCI/VBS 运行**本身不触发** 0x1EA——在役反证 #188/#204（全量 probe，均 SB off；#218 只跑过 `--inventory` 免驱动层，不作全量证据，见 §2 勘误）；
- 触发对 = **SDEV 表在场 + VBS running**；公开案例都是普通装机、非 OEM 镜像专属：Framework+Speccy、LG Gram+Speccy（cpuz149_x64.sys，CCleaner 论坛）、AMD Ryzen Master driver、Vanguard vgk——0x1EA 发生 ⇒ 按排障页条件反推，这些机器固件必带 SDEV；
- 我方自有观察：**2024+ 部分华硕 OEM 镜像（天选6 实测）上 Intel FPTW64 读 SPI-flash MMIO 同样直接蓝屏**——SDEV 限制是否覆盖 MCFG 之外的 MMIO（SPI 区），公开文档未写明（该例 bugcheck 码未验证）。

ssdiag 0.8.2 起的行为（0.8.1 的注册表正判据被 #244 在役闭环推翻后的 fail-closed 重写）：按 VBS 读取结果分支——`==2`（RUNNING）时 **SDEV 表在场或 SystemGuard 键在场 → 拒绝**；**注册表值缺席（unverified）时仅 SDEV 表在场 → 拒绝（fail-closed）**：#244 的 T14s 实测 WMI 报 2 而该注册表值**根本不存在**，0.8.0/0.8.1 都要求 `Some(2)` 正判据，在那台机器上闸门静默失效——"值缺席"不能当"VBS 关"读；`==0`（off）/`==1`（configured-not-running）→ 放行（无 hypervisor 即无强制面）。拒绝含借用路径、无覆盖旗标；`--inventory` 与 `--dry-run` 不受影响。SDEV 探测是只读固件表查询，本身不会触发蓝屏。

**#418 修正后（0.9.13 之后的下一版）**：注册表值缺席在 VBS-off 机器上同样存在（#418 报告：Win11 26H2 `26300.10251`，SVM disabled，同 boot WMI `VirtualizationBasedSecurityStatus=0`、`SecurityServicesConfigured={0}`、`SecurityServicesRunning={0}`，SDEV 表存在），旧的"缺席 + SDEV 在场 → 拒绝"因此误拒。现在的判定精确限定：**仅当 registry VBS 为 `None` 且 SDEV 表在场时**，回退查询 WMI `root\Microsoft\Windows\DeviceGuard:Win32_DeviceGuard.VirtualizationBasedSecurityStatus`——`0`（off）/`1`（configured-not-running）→ 视为未运行，放行；`2`（running）/非 0/1/2 非预期值/查询失败/超时/输出不可解析（含 spawn 失败）→ 继续 fail-closed 拒绝。其余分支（registry `Some(0/1/2)`、SDEV absent/unknown）保持原行为且**不调用 WMI**。WMI 结果（含失败）进程内 `OnceLock` 缓存，preflight/ensure_driver/ensure_pmx 多次调用最多查询一次；超时 4 s 并 kill+reap 子进程；`preflight` 打印独立的 `WMI VBS status (fallback)` 行，与 `VBS status (kernel readback)` 注册表行可区分。拒绝文案同步说明 WMI 0/1 可清 gate、WMI 2 或查询失败/超时仍 fail-closed（#244/#418）。

**OS 侧场景补充（#528，2026-12-31）**：Win11 24H2/26H2 上关闭常规开关（`EnableVirtualizationBasedSecurity=0`、HVCI=0、SystemGuard=0、Secure Boot OFF）**不等于 VBS 运行态停止**。报告机（ASUS TX Air FA401KM，RTX 5060 Laptop GB206，Win11 26H2 `26300.10253`）初始 SDEV 在场、WMI VBS=2；关闭常规开关并重启后 WMI 仍为 `2 (RUNNING)`、`HypervisorPresent=True`、CodeIntegrity 3099 仍激活 VBS 策略，`SecurityServicesConfigured/Running={0}`，`DeviceGuard\Scenarios\WindowsHello\Enabled` 与 `Scenarios\SecureBiometrics\Enabled` 仍为 1；`ssdiag --dry-run` 输出 `WMI VBS status (fallback) = RUNNING (2) - gate stays armed` 并拒绝。将两个场景置 0 并设 `DeviceGuard\HyperVVirtualizationBasedSecurityOptout=1` 后重启，WMI=0、门清除，完整只读 dump 正常完成。机理：配置态≠运行态；Windows Hello/ESS 的 DeviceGuard 场景可保持 VBS 运行（ESS 官方文档要求 VBS 并用其隔离生物识别数据）；`{0}` 仅表示未列出常规 VBS 服务，不代表 hypervisor/VBS 未运行。判定：SDEV + VBS running 正是微软文档化的 0x1EA 触发对（与 HVCI/SystemGuard 无关），因此这是**正确拒绝，不是 #418 误报**；#418 是 SDEV 在场 + 注册表 VBS 缺席 + WMI=0，已由 0.9.14 的 WMI fallback 修复。门判据与 fail-closed 分支不变，不因本 issue 放宽。OS 侧排查与注意事项见 FAQ 蓝屏节：以 WMI 运行态为准；`WindowsHello`/`SecureBiometrics` 场景键主要在 #528 现场、社区与微软 Q&A 中出现（ESS/`SecureBiometrics` 有微软 Secured-core 文档，`Scenarios\WindowsHello` 无独立 Learn 条目）；#528 未逐项消融，不能断言单改一键即可；改动可能影响 Windows Hello/ESS 生物识别，测后恢复；固件 ESS 类选项仍是正式 off-switch。另：按我方对 ASUS 机器的观察，近年 ASUS 新笔记本几乎全系默认 SDEV+VBS 同开，故该状态很常见。

**在役发现三条（#244 ASSESSMENT，2026-11-15）**：① 该注册表值在 26300 VBS-running 机器上缺席（见上）；② `GetSystemFirmwareTable` sizing 调用（buffer=NULL）返回所需大小的同时 LastError 可能残留 122——是 sizing 语义不是读取失败；③ 该机 `SystemCodeIntegrityInformation` 报 HVCI clear 而 WMI `SecurityServicesRunning` 含 2（HVCI running）——两接口结论相反，机理待查（fail-closed 门不依赖 HVCI 位，不阻塞）。

**为什么"重装后消失"（更正：SDEV 在固件里，重装不动它）**：消失必然出自 VBS 侧或固件选项侧，按可查性排序：① 重装后 VBS 实际没跑（**WMI `VirtualizationBasedSecurityStatus==2` 或 msinfo32 为准——注册表值在部分 VBS-running 机器上缺席，不能当反证**）；② BIOS ESS 类选项被重置/刷 BIOS 改动（关闭该选项即撤 SDEV 限制，排障页明示 workaround）；③ OS 侧未公开前置（ESS provisioning/生物识别 trustlet 等——纯假设）；④ OEM 镜像与重装 build 不同。待天选6 双态采样判别（配方见 FAQ 蓝屏节）。

## 2b. StartService win32 31 / 1450：ACE 反作弊内核驱动拦截（#388，与 AV/EDR 同层）

形态：ssdiag 在 `deploy_driver` 的 SCM `StartService` 阶段失败，常见 `win32 31`（`ERROR_GEN_FAILURE`）或 `1450`（`ERROR_NO_SYSTEM_RESOURCES`），此时还没访问 GPU/BAR0；`--inventory` 正常；System 日志可见服务安装 7045，但没有 CodeIntegrity 3077/3089/577/1275，也未必有 Defender/CodeIntegrity 拦截事件。这不是 `MAP_PHYS win32 error 5`（§2，驱动已进内核、MMIO 映射被拒），而是更早一层的“临时内核驱动服务起不来”；与 §1/§2 的 AV/EDR 内核过滤驱动同属**内核态安全软件拦截**家族。

**#388 在役闭环（腾讯 ACE / Anti-Cheat Expert）**：ACE 的内核驱动在跑时，ssdiag 部署临时 `SSDIAG_PMXDRV` 会稳定撞 `win32 31`（有的先 1450 后 31）；停止 `ACE-BOOT` 后立即恢复，`sc start ACE-BOOT` 后复现：

- **直接 A/B 闭环**：cyh200008（RTX 4090 `2684`，Win11 26H2 `26300.10253`，驱动 621.47 LEGACY，SB/HVCI off，仅 Defender）用 ssdiag 0.9.14 连续两次 `StartService failed: win32 31`，无残留 `SSDIAG_PMXDRV`，确认 `ACE-BOOT` RUNNING；`sc stop ACE-BOOT` 后完整只读扫描立即成功（随后完成 USB unlock + OVR flow，见 #459），`sc start ACE-BOOT` 后问题重现。
- KaMuMom（RTX 2070 SUPER，Win11 26H2）：0.9.5 与 0.9.13 均 `win32 31`，Defender 实时保护已关、无 Defender/CodeIntegrity 事件；发现 `ACE-BOOT` 在跑，停止并改 manual 后 0.9.13 完整扫描成功（20/24 TPC = 40 SM）。初报未在 ACE 恢复后复测，后续 cyh200008 补上恢复复现。
- Player3307 / xiaodao84：关闭 ACE 后成功；xiaodao84 报告只关实时扫描+停 ACE 仍报 `win32 31`，彻底卸载 ACE 后才通过——提示部分 ACE 客户端有自保护/守护，单纯 `sc stop` 可能被拒绝或自动拉起，需先彻底退出游戏/ACE 客户端（极端情况下才需要临时卸载后重装）。
- 首报 123zzt213312（COLORFUL B850M，Win11 25H2，0.9.12；RTX 3060 Ti `2489`）：前两次 `win32 1450`、之后 `win32 31`，同 boot 的 0.9.5 可完整扫描；说明该路径还要同时排除残留服务/设备/临时文件等，但 #388 评论区的多例 ACE 证据已把反作弊驱动钉为常见根因。部分环境同时看到 `ACE-BASE`；直接实证的核心拦截服务是 `ACE-BOOT`。

**判读与处理（不影响 ACE 安装，暂停服务→扫描→恢复服务）**：

1. 先看服务状态：`ssdiag --inventory` 的 `PLATFORM:` 行现会打印 `ACE anti-cheat services = ACE-BOOT=RUNNING, ...`（也兼容 `sc query ACE-BOOT` / `ACE-BASE` / `ACE-GUARD`）；注意检查服务名是 `SSDIAG_PMXDRV`，不是旧名 `sc query pmxdrv`。`--inventory` 不需要驱动，仍可正常运行。
2. **无需卸载 ACE 或游戏，也不改 ACE 文件**：管理员退出游戏/ACE 客户端后执行 `sc stop ACE-BOOT`（必要时停相关 ACE 服务；若改过启动类型，测完改回），运行 `ssdiag`；扫描完成后立即 `sc start ACE-BOOT` 恢复服务（或重启让 ACE 启动项恢复）。也可使用显式 opt-in `ssdiag --pause-ace`：工具只在临时驱动 `StartService` 调用前后暂停/恢复原本 RUNNING 的已知 ACE 服务，逐项打印并读回验证，不改启动类型/文件；暂停窗口更短，但仍是 best-effort（服务 ACL/自保护/客户端自动拉起都可能拒绝）。暂停期间反作弊保护暂时停止，测完马上恢复，ACE 安装及后续使用不受影响。
3. 若 `sc stop` 被自保护/服务守护拒绝或服务自动拉起，先彻底退出游戏/ACE 客户端再试；#388 有一例仅在临时卸载 ACE 客户端后通过，测后应重装恢复。
4. 区分其他原因：无 CodeIntegrity 3077/3089/577/1275 与 Defender 拦截记录；`--inventory` 异常或 `MAP_PHYS error 5` 属其他层（§1/§2/§2a）。ssdiag 0.9.14 已包含 #388 的失败部署 temp 文件清理与 `StartService` 可读错误提示；31/1450 提示现会动态列出运行中的 ACE 服务并给出 `--pause-ace`/手动 `sc stop` 路径（默认仍不触碰第三方服务，不做绕过反作弊驱动的代码规避）。

## 3. 平台门行语义

| 行 | 来源 | 含义 |
|---|---|---|
| `vulnerable-driver blocklist` | registry `CI\Config\VulnerableDriverBlocklistEnable` | 配置态；本工具 hash 不在名单（已核对） |
| `core isolation (HVCI)` | registry `HVCI\Scenario\Enabled` | **配置态**——Win11 默认启用的机器常缺省（打印 unknown） |
| `HVCI runtime (CodeIntegrity)` | `NtQuerySystemInformation(103)` 0x10 位 | **运行态权威**；RUNNING=代码完整性门已升——HVCI 本身不拒 probe（在役反证见 §2 勘误），硬门看下两行 / CLEAR=无此层 / unknown=查询被拒（非判决） |
| `VBS status (kernel readback)` | registry `DeviceGuard\VirtualizationBasedSecurityStatus` | 2=RUNNING / 1=configured-not-running / 0=off；**缺席≠off**（#244 T14s 实测 WMI 报 2 而值不存在；#418 实测 VBS-off 机器也缺席）——缺席 + SDEV 在场时回退 WMI（0/1 放行；2/非预期/失败/超时 fail-closed 拒绝） |
| `WMI VBS status (fallback)` | WMI `root\Microsoft\Windows\DeviceGuard:Win32_DeviceGuard.VirtualizationBasedSecurityStatus` | 仅在 registry VBS 缺席 + SDEV 在场时出现：OFF(0) / configured-not-running(1) → 放行；RUNNING(2) / 非预期值 / unverified（查询失败/超时/不可解析）→ fail-closed；进程内缓存 + 4 s 超时（#418） |
| `Secure Launch (SystemGuard)` | registry `Scenarios\SystemGuard`（±`SecureLaunch` 别名）`Enabled` | **配置态二级信号（保守保留）**——与 secure PCI 无公开文档关联，同栈机器常齐；仅 VBS==2 正读时参与 armed（SDEV 缺席+VBS 未知不拒，否则误伤普通机器） |
| `SDEV table (ACPI)` | `GetSystemFirmwareTable('ACPI','SDEV')` | **文档化触发的固件半**（secure kernel 解析强制，0x1EA）；在场 + VBS==2 = tier-2 armed；注册表缺席时在场 + WMI 2/非预期/失败/超时也 armed（fail-closed，#244/#418）；probe 部署前拒绝；关闭 = BIOS ESS 类选项 |
| `ACE anti-cheat services` | SCM `OpenService/QueryServiceStatus` on `ACE-BOOT`/`ACE-BASE`/`ACE-GUARD` | 只读检测（仅安装/可查询时出现）：RUNNING 仅作 advisory（可在 `StartService` 报 31/1450）；`--pause-ace` 显式 opt-in 仅在驱动启动窗口暂停/恢复 (#388/#510) |
| `Secure Boot` | registry `SecureBoot\State` | **配置态软门**（0.7.1 起措辞，2026-11-08 依在役数据软化）——ON 时 pinned pmxdrv **可能**拒载（#40 分析背景：Intel/COMODO 交叉签名、无 Microsoft 根、叶证书晚于 2015-07-29 切线，不符 DSE 豁免），但 SB-ON 全量 probe 载入运行已有在役实证（bailu974 记录：`28a0`/MEOW R15，警告照打、驱动实载、完整 MMIO 读数 + `VERDICT UNLOCKED`；机理未知，拒载仍是默认预期）——工具**只打黄字 "may not load, just try"，从不先行拒绝**；真拒载时查 CodeIntegrity 3077/3089，免驱动路径 = EFI 只读采样；0.8.0 起唯一的部署前硬拒是 tier-2（上行） |

## 4. 解锁判读的旁证增量（B 站例首证）

`READOUT_1` 在未解锁时 `0x00401080`（有 compute throttle 位段）、解锁后归零 `[full speed]`——这是"选择器覆盖实际生效到全速"的**直接读出**，与 VERDICT 的 SS 值比对互为独立证据。两行同时出现 = 判定完备。

## 5. 遗留边界

- `nvapi.dll not loadable` 在 0.6.4 前是 x64 加载名 bug（裸名只在 SysWOW64），GC6 wake 从不生效——0.6.4 起 `nvapi64.dll` 优先，parked 态卡才能真正拉出 D3 诊断；
- 非 0.6.4 用户遇到 MAP error 5 时，升级本身可能就是修复（0.4.8 发现层的 17 MiB 合并候选是另一类假阳性，#118）。
- tier-2 判据现状（#418 后）：**SDEV 表**（文档化触发的固件半，`GetSystemFirmwareTable` 只读探测）按 VBS 读取结果分支——`==2` 且（SDEV 表在场或 SystemGuard 键在场）→ 拒；注册表值缺席（unverified）且 SDEV 在场 → 回退 WMI `Win32_DeviceGuard.VirtualizationBasedSecurityStatus`，`0/1` → 放行，`2`/非预期值/查询失败/超时 → 拒（fail-closed，覆盖 #244 的 VBS-running 与 #418 的 VBS-off 两种缺席）；`==0/==1` → 放行；其余分支不调用 WMI。WMI `SecurityServicesRunning` [3]/[4] 是背景判别位；[2]（HVCI running）与 `SystemCodeIntegrityInformation` 0x10 位在该机结论相反，两接口差异待查。残余漏检形态 = 「tier 在跑 + SDEV 探测阴性」——SDEV 探测签名校验失败会报 unknown 而非阴性，只有 `need==0` 才判 absent；待样本（拒绝文案带确认命令）。
- **在役反例（[#326](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/326) 249d，2026-12-06，0.8.21）**：`VBS status = unverified`（注册表值缺席）+ `SDEV = absent` → 0.8.21 正常产出 full dump（33,891 B / 489 行），确认 fail-closed 只由 SDEV 在场触发；单是 VBS 不可验证（注册表值缺席）不阻断。同机 blocklist/HVCI/Secure Boot 全 OFF、HVCI runtime clear，是 full-green 对照。另一例 [#323](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/323)（Z690/`2216`，0.8.24）是 **blocklist ON + HVCI 配置 ON、runtime clear**，同样正常出 full dump——再次说明配置态 ON 不等于运行态拒绝。
- **tier-2 判据已有单元覆盖**：`secure_pci_armed_with` 注入闭包的 `secure_pci_gate_matrix` 四输入矩阵测试（registry VBS None/0/1/2/7 × SDEV 在场/缺席/未知 × SystemGuard true/false/未知 × WMI 0/1/2/9/None，并断言 WMI 闭包仅在 registry None + SDEV 在场时调用一次）+ `parse_wmi_vbs_status_output` 输出解析（CRLF/空白/垃圾/空串/多余输出）+ `sdev_table_present` 解析分支 + 拒绝文案断言均已落地；剩余缺口 = OS registry/固件表/真实 WMI 调用注入（把真实 `vbs_status`/`sdev_present`/`wmi_vbs_status` 路径本身纳入故障注入），[#265](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/265) 跟踪。
