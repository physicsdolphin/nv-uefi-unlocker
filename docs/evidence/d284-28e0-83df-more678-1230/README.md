# Discussion #284 追加样本 — Lenovo Legion Y9000P IRX9（83DF，BIOS N0CN24WW）：`mode all` 漏 `PEG1.POFF`，手写 3 处 no-op + 保活仍回锁（2026-12-30）

来源：[Discussion #284 评论 `discussioncomment-20920659`](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/284#discussioncomment-20920659)（报告者 `More678`，2026-12-30T18:46:53Z；与该讨论原帖作者 `22145555734`、issue #461 的 `Kiokuya` 均不是同一账号/同一台机器）。归档日期：2026-12-31。

## 结论先行

- **平台**：Lenovo Legion Y9000P IRX9 `83DF`，i9-14900HX，RTX 4060 Laptop `10de:28e0`（AD107），BIOS `N0CN24WW`（2024-06-06）；Windows 11 23H2 22631，驱动 596.21（LEGACY）；loader **v2.3.0-rc6**，ssdiag **0.9.14**（评论正文写 0.9.14；所附调查报告正文写 0.9.13，归档保留这一差异）。**全程混合模式**。
- **六轮实验**：EFI 事务每轮全绿（`SS0=0x88888888`、`SS1=0x8`、`POST-FLR: verified`、`CANARY-SET readback ok`、`StartImage enter`），但 Windows 内始终锁定：
  1. 混合默认：locked；
  2. `EnableRuntimePowerManagement=0`：locked；
  3. `mode scan`（只读）：18 表，2 个候选 `PEG1.PXP_._OFF`（rule-a）与 `PC00.GC6I`（rule-c）；`EXPLICIT RESULT: no conflict - explicit _EJ* path bypasses`；
  4. `mode all`（`full_nop`）：`FINAL 2/2 verified by read-back`，但 Windows 内 `NOT_UNLOCKED`、`CANARY: cleared + SS gone`，PLM `0xffffff8f`、SS0/SS1 `0x04403030`/`0x3`，卡和根口 `00:01.0` 都 D0；
  5. 手写描述符 3 edits（补上 **`PEG1.POFF`**）：`FINAL 2/2 verified by read-back`，仍 locked；
  6. 再加 D#229 式 CUDA 保活（SYSTEM 启动任务，每 5 s 真 kernel + sync，开机后约 37 s 启动）和 ASPM 关闭（AC/DC）：仍 `NOT_UNLOCKED`。
- **漏靶根因**：`mode all` 只将 `PowerResource._OFF`（rule-a）、多定义 per-port 助手（rule-b）与 `GC6I`（rule-c）纳入自动靶；本机 `PEG1.POFF` 是普通 `PEG1` 作用域方法，被 `PEGP._OFF` 与 DSDT `VDOF` 调用，独立于 `PXP_._OFF` 执行 `PIN.ON(RSTG)` → `PIN.OFF(PWRG)` 的完整断轨序列，自动扫描未把它列为 target。这与 #331/Y9000K 早期漏 `POFF` 的形态相同。
- **仍回锁的判读**：即使用 3 edits 把 `PEG1.PXP_._OFF`、`PEG1.POFF`、`PC00.GC6I` 全部 no-op，并保持 CUDA context 常驻，混合模式下仍丢锁且卡/根口 D0。该结果与 issue #461（ThinkBook 21LE `28a0`：手写 5 处 no-op 仍 cleared）同类，指向 **AML 断轨方法之外的复位源**（EC/SMI/平台直接断电）或 **交棒 → 驱动接管窗口** 内的复位；ACPI 补丁不足以单独解决本机混合模式回锁。
- **与同讨论原帖的关系**：原帖作者 `22145555734` 的同型号机器（BIOS `N0CN32WW`，v2.1.12-rc5）给出混合丢锁 vs 独显直连保留；本评论作者 `More678` 是**另一台 83DF、较老 BIOS `N0CN24WW`、v2.3.0-rc6** 的独立复现，不是同一人重复提交。

## 平台与配置

| 项 | 值 |
| --- | --- |
| 报告者 | `More678` |
| 讨论 | [D#284 评论 20920659](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/284#discussioncomment-20920659) |
| 笔记本 | Lenovo Legion Y9000P IRX9 `83DF`；i9-14900HX；BIOS `N0CN24WW`（2024-06-06） |
| GPU | RTX 4060 Laptop 8 GB，AD107 `10de:28e0` |
| OS / 驱动 | Windows 11 23H2 22631；NVIDIA 596.21（LEGACY） |
| 工具 | nv-uefi-unlocker v2.3.0-rc6；ssdiag 0.9.13/0.9.14（见上） |
| 显示拓扑 | 全程混合模式（hybrid） |
| 其他 | Secure Boot off；ACE-BOOT 导致 ssdiag 报 `StartService failed: win32 31`，`sc stop ACE-BOOT` 后可正常读回 |

## 手工补丁与发现的漏靶

调查报告用 iasl 反编译 18 张表后定位到：

- `ssdt-0f`（305 B，LENOVO CB-01）：`PEGP._OFF` → `\_SB.PC00.PEG1.POFF()`（并 `Notify(PEG1, 0)`）；
- DSDT `VDOF(Arg0, Arg1)` Case 2/1 → `PEG1.POFF()`，由各 PowerResource 通过 `VDOF(RSPT, RSPI)` 调用；
- `ssdt-08`（9792 B）中 `PEG1.POFF` @`0x2486`（方法体 160 B）：先 `PIN.ON(RSTG)` 拉复位脚，再 `PIN.OFF(PWRG)` 断开供电，是一条独立于 `PXP_._OFF` 的完整断电序列。

手写描述符 `04-tx-acpi-patch-3edit.txt`：

| 表 | sha256（前 12 位） | 编辑 |
| --- | --- | --- |
| `ssdt-08` | `35659ec878b2` | `PXP_._OFF` @`0x20b7`（366 B）、`PEG1.POFF` @`0x248e`（160 B）→ `Return(0)+NoOp` |
| `ssdt-0b` | `b82047f553d1` | `PC00.GC6I` @`0x11c6`（110 B）→ `Return(0)+NoOp` |

交叉核对：只打 `PXP_._OFF` 得到补丁后哈希 `6e3b19d921cb`，只打 `GC6I` 得到 `51186ed26a9c`，与 loader 自己 `mode all` 的哈希一致；3 edits 补丁后 `ssdt-08` 哈希为 `1b565c5b78c6`，与 loader 日志一致。生成器因 `CondRefOf` 的 `5B 12` 字节误触发嵌套定义检查而需要 `--force`（与 #331 的 `POFF` 相同）。

## 判读与边界

1. **自动分类覆盖缺口**：`PEG1.POFF` 被 `PEGP._OFF` 和 `VDOF` 调用，但不是 rule-a `PowerResource._OFF`，也不是 rule-b 的多定义 per-port 助手；`mode all`/`full_nop` 不覆盖它。`guard` 在该机扫描中报告显式 `_EJ*` 路径绕过所有 rail-cut 靶（`_EJ0 -> MEJ0/EC0.WEJF`），因此 guard 也只做公开体门，不会生成私有副本覆盖 `POFF`；实际效果仍等同已失败的 `full_nop`。
2. **不是因为没打上补丁**：loader 日志显示 2 张表均 `PASS ... verified by read-back`、`FINAL 2/2`；补丁后表哈希与离线预合成一致；`iasl` 反编译确认 `POFF` 变为 `Return (Zero) + Noop`。
3. **复位时序尚未钉死**：round 4 的 ssdiag 是开机约 15 min 后读回（`NOT_UNLOCKED`、`CANARY cleared + SS gone`），round 6 的 `NOT_UNLOCKED` 是单次结果且未保存到文件；报告缺少 10 s/70 s 级别的早期读回，不能区分“交棒/驱动 bind 立即复位”还是“进桌面后空闲/显示接管时复位”。（2026-12-31 补：官方 BIOS 静态表已解析，见下节；静态表核对后仍未发现第四条 AML 断轨路径。）
4. **“OUT of AML” 不等于确定 EC**：静态 BIOS 表核对显示，在 DSDT + `RplSBRvp` + `NvdTable` + `HgPeg` 四张 GPU 表中，能切断 GPU 电源或拉复位的 `PIN` 调用只有 `POFF`/`PXP_._OFF`/`GC6I` 三条，且都已被 3-edit 封住；剩余 `PON_`/`GC6O` 是上电/复位释放方向。因此若仍回锁，优先怀疑平台 EC/SMI/固件自主断电、Windows 原生 PCIe D3cold/D3hot 或驱动 init 复位，而不是又一条遗漏的 AML 断轨方法。
5. **证据缺口**：gist 包含 loader log、mode all 的 ssdiag、scan 输出、3-edit 描述符、调查报告和保活脚本；**未包含**报告者的原始 `\acpi\*.aml` dump（报告者称可按需提供）。官方 BIOS 镜像已下载解析（静态表，见下节），但 live 18 表与静态表哈希全部不同（OEM ID 均被运行时改写为 `CB-01`），仍需 live dump 做逐字节/命名空间复核。

## 官方 BIOS 镜像解析（N0CN24WW / N0CN32WW，2026-12-31）

已下载联想官方 BIOS 安装包并解包、用 UEFIExtract 导出 ACPI 表、用 iasl 20260408 反汇编（仅解析，未执行安装包；明细见 `bios-acpi-extract.txt`）：

| 项 | 值 |
| --- | --- |
| 官方下载 | `https://download.lenovo.com/consumer/mobiles/n0cn24ww.exe`（11,261,040 B，SHA-256 `059b2b8e...906e`）；`https://download.lenovo.com/consumer/mobiles/n0cn32ww.exe`（11,268,880 B，SHA-256 `d0610f11...e6b9`） |
| 解包镜像 | `WinN0CN24WW.fd` 27,217,352 B（`358232f7...c05f`）；`WinN0CN32WW.fd` 27,217,120 B（`a5aec98c...e6a7`） |
| ACPI 表 | 每个镜像 54 张；v24/v32 的 53 张非 DSDT 表逐字节相同，只有 DSDT 不同（v24 599,521 B `dcac7fbd...83c0`；v32 606,042 B `085b26d5...a345`） |
| GPU 相关静态表 | `RplSBRvp` 9,792 B `fd0bd594...95ad`；`NvdTable` 17,371 B `458d96f9...5f94`；`HgPeg` 305 B `44d7f660...768c` |
| live vs 静态 | 报告者 live scan 的 18 表长度全部能在静态 BIOS 中找到对应；`PXP_._OFF` @0x20af body `0x20b7..0x2225`（366 B）、`PEG1.POFF` @0x2486 body `0x248e..0x252e`（160 B）、`GC6I` @0x11be body `0x11c6..0x1234`（110 B）均与 live iasl 结果逐项一致。但 live 各表的 SHA-256 与静态表全部不同，live OEM ID 统一为 `CB-01`（静态表为 `Rtd3`/`Insyde`/`HgRef`/`INTEL` 等），因此**静态表用于确认方法与模板，不能替代报告者 live 表的 SHA 与字节复核**。 |

## 静态表逐方法审计：还有什么漏的

在 DSDT、`RplSBRvp`、`NvdTable`、`HgPeg` 四张 GPU 相关表中，对所有 `PIN`/`PWRG`/`RSTG` 引用和调用做穷举后：

1. **没有第四条 AML 断轨/复位路径**。`PIN` 的全部调用点只有：
   - `PEG1.POFF`：`PIN.ON(RSTG)`（拉复位）→ `PIN.OFF(PWRG)`（断供电）——**已被 3-edit 封住**；
   - `PEG1.PXP_._OFF`：调 `GC6I` + `POFF`（加 EC `GATY=0`/`HTPL`）——**已封住**；
   - `PC00.GC6I`：`PIN.ON(RSTG)` + `DL23`（拉复位/链路 L2/L3）——**已封住**；
   - `PEG1.PON_`：`PIN.ON(PWRG)`（上电）→ `PIN.OFF(RSTG)`（**释放**复位）；
   - `PC00.GC6O`：`PIN.OFF(RSTG)`（**释放**复位）→ `L23D` → `CMDR|=4` → `D0ST=0` → 等 `NVID` → `LREN`/`CEDR`；
   - `PEG1.PSTA`：只读 `PIN.STA(RSTG)`。
   极性可由 `PSTA` 反证：`PIN.STA(RSTG)==1` 时 `PXP._STA` 返回 0（off），而 `POFF`/`GC6I` 调 `PIN.ON(RSTG)`；`GC6O`/`PON_` 调 `PIN.OFF(RSTG)`。因此 `GC6O` 是退出 GC6/释放复位方向，不是断轨；Rust 分类器把 `GC6O` 排除为 wake 方向是正确的。
2. **`PEGP._OFF` 包装方法（HgPeg）**：`POFF()`（已 no-op）+ `Notify(PEG1,0)` Bus Check。不再断轨，但若 OS/固件求值 `_OFF`，`Notify` 仍可能触发总线重扫/驱动重枚；可作为第 4 个编辑候选（低风险，仅去掉通知），静态上不是断电/复位源。
3. **`PEGP._PS3`/`_PS0`（NvdTable）**：`_PS3` 只调 `PXP_._OFF`（已 no-op）并保存 VGAB、设置 `OMPR`/`DGPS`；`_PS0` 调 `PXP_._ON_`（上电方向）。两者自身不直接断轨；但 OS 的 D3hot/D3cold 状态机以及平台/EC 对 D3 的硬件反应不在 AML 补丁控制范围内。
4. **`PEG1.MEJ0` / `PEGP._EJ0`**：`MEJ0` 调 `DL23` + `POFF`（POFF 已 no-op）；`_EJ0` 另调 EC `WEJF(0x04,1)`。`_RMV` 返回 0，正常启动不会自动 eject；仅热拔出路径。
5. **`NVJT`（`_DSM` power control）**：`GPPC=1/2` 调 `GC6I`（已 no-op）；`GPPC=3/4` 调 `GC6O`（唤醒方向）。`_PS0`/`_PS3`/`GPS_`/`NVOP`/`NBCI` 未见对 `PWRG` 或 `PIN` 的调用；`GPS_` 只读写 EC 的 GPU 模式/温度元数据。
6. **其他 PowerResource / GPIO**：`SPR4/5/6`（RplSBRvp）走 `STMC/STMS` 与 `\SATM`/`\GPRV`，不是 PEG1 电源；`PSD0/PSD3`/`PRLD`/`PRUN` 是 VMD 端口槽电源，VMD 的 `PEG1.VPOF/VLON/VLOF` 最终仍落到 `PEG1.POFF`（已 no-op）；DSDT 其他 `SHPO` 调用点是 `T010/T011/GBTI/GBTK/GFPI/GFPS` 等非 GPU GPIO，只有 `PON_`/`POFF` 用 `WAKG`（且 `POFF` 的 `SHPO(WAKG,0)` 已随 body 一起封住）。
7. **静态命名空间注意点**：在 live 18 表对应的静态表中，`RplSBRvp`/`NvdTable` 把 `DL23`、`L23D`、`DHDW`、`EHDW` 声明为 External；这 4 个方法的定义只出现在 54 张静态表中的其他板型变体（如 `RplSBUp0/1/2`、`AdlP/S*`），不在 18 张 live 表内。`DHDW`/`EHDW` 有 `CondRefOf` 保护；`DL23`/`L23D` 在 `GC6I`/`GC6O`/`PXP_._OFF`/`MEJ0` 中无保护。需要用报告者 live `G:\acpi` dump 复核是否由运行时动态 SSDT 提供；若缺失，只会让相关方法提前报错/中止，不会新增断电路径。
8. **非 AML 复位源（当前最高嫌疑）**：在三条 break path 都封住后，仍导致 `CANARY cleared + SS gone` 的只可能是：
   - 平台 EC/SMI/BIOS 私有逻辑自主切轨（不经 ACPI 方法，或由 EC 对 D3/link 事件反应）；
   - Windows 原生 PCIe D3hot/D3cold/ASPM 或 NVIDIA 驱动 init 触发的整域复位；
   - round 4 读回在开机约 15 min 后、round 6 只有 21 min 后的 GEMM 结果，仍缺少交棒后 10 s/30 s/2 min 的早期读回，无法判断复位发生在驱动 bind 前还是之后。

## 建议的下一步判别实验

1. **先做时序**：保留当前 3-edit 描述符（`04-tx-acpi-patch-3edit.txt`），混合模式从 U 盘启动，一进桌面立即运行 ssdiag 0.9.14（先 `sc stop ACE-BOOT`，读完 `sc start ACE-BOOT`），分别在约 10 s、30 s、2 min 各读一次，不启保活脚本。若第一次就 `CANARY cleared + SS gone`，说明复位在驱动 bind/交棒窗口内；若第一次 `UNLOCKED`、之后才清，才考虑空闲断电/保活。
2. **无驱动对照**：Windows 安全模式（不加载 `nvlddmkm`）或禁用 NVIDIA 设备后读回；若安全模式保住、正常启动丢失，问题在驱动/PCIe 电源管理而非 ACPI 断轨；若安全模式也丢，优先查 EC/SMI/平台电源。
3. **取报告者 live ACPI dump**：`G:\acpi\*.aml`（18 表）发给维护者，用 iasl 对实际 live 表逐字节比对静态表，并确认 `DL23/L23D/DHDW/EHDW` 是否有运行时定义；这也是补齐“live 字节 vs 静态模板”证据缺口的唯一方式。
4. **低风险第 4 编辑候选**：`ssdt-0f`（HgPeg）`PEGP._OFF` 包装体 no-op（移除 `Notify(PEG1,0)` Bus Check）。仅在时序实验仍指向 ACPI/枚举重扫时再试；不要 no-op `PON_`/`GC6O`/`_PS0` 等上电方法，以免破坏唤醒/初始化。
5. **若以上均无解**：该机与 issue #461 同类，属于“ACPI 断轨全部封住仍复位”的类别；应转向 EC/SMI 抓取或平台电源时序分析，而不是继续扩大 AML 自动靶。

## 归档文件

| 文件 | 说明 |
| --- | --- |
| `comment-20920659.md` | Discussion #284 评论原文快照 |
| `01-loader-0241-3edit-patch.log` | v2.3.0-rc6 + 3-edit 描述符的 loader.log |
| `02-ssdiag-0.9.14-after-modeall.txt` | round 4 `mode all` 后 ssdiag 读回 |
| `03-acpi-scan.txt` | `mode scan` 报告（18 表，2 CAND） |
| `04-tx-acpi-patch-3edit.txt` | 手写 3-edit 描述符 |
| `05-investigation-report-zh.md` | 报告者调查报告（含 iasl 分析与步骤） |
| `06-dgpu_keepalive.py` | D#229 式 CUDA 保活脚本 |
| `bios-acpi-extract.txt` | 官方 N0CN24WW/N0CN32WW BIOS 下载哈希、解包哈希、54 表提取、静态/live 对照、静态方法偏移与 PIN 调用审计 |
| `SHA256SUMS.txt` | 上述文件的 SHA-256 清单 |
