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
3. **复位时序尚未钉死**：round 4 的 ssdiag 是开机约 15 min 后读回（`NOT_UNLOCKED`、`CANARY cleared + SS gone`），round 6 的 `NOT_UNLOCKED` 是单次结果且未保存到文件；报告缺少 10 s/70 s 级别的早期读回，不能区分“交棒/驱动 bind 立即复位”还是“进桌面后空闲/显示接管时复位”。
4. **“OUT of AML” 不等于确定 EC**：虽然已封住 `PXP_._OFF`/`POFF`/`GC6I` 三条已知 AML 断轨路径，仍可能是其他未覆盖的 ACPI 方法（如 `PIN.ON/OFF` 的直接调用者、`GC6O`、`_PS0/_PS3`、`_DSM`/`NVJT`、`WRST/MRST/DRST` 等 PowerResource）、平台 EC/SMI 断轨，或驱动 init 自身的 reset。
5. **证据缺口**：gist 包含 loader log、mode all 的 ssdiag、scan 输出、3-edit 描述符、调查报告和保活脚本；**未包含**原始 `\acpi\*.aml` dump（报告者称可按需提供），且本轮未提供原始 BIOS 镜像解析结果。

## 还可能漏什么（基于现有证据的排查清单）

1. **自动分类漏掉的单定义 helper 方法**（本轮已证实）：`PEG1.POFF` 只在 `ssdt-08` 定义一次，按规则不是 rule-a（非 `PowerResource._OFF`）、不是 rule-b（rule-b 要求同名多定义 + 恰好一个锚定；扫描日志里 rule-b 只拒绝 `CPRA/L23D/DL23/PRES/HPME/HPEV/PAHC/PNVM/ISGX/ISLN/ISDT/GRPT`，`POFF` 根本没进入候选）、不是 rule-c（仅 `GC6I`）。但它是 `PXP_._OFF` 的 callee，且 `PEGP._OFF` / DSDT `VDOF` 直接调用它。可由“rule-a 靶的锚定 callee + rail-cut 证据（`PWRG`/`RSTG`/`PIN_`/名字 `POFF`）”扩展规则自动纳入。
2. **`ssdt-0f` 的 `PEGP._OFF` 包装方法**仍未被 no-op：它调用 `PEG1.POFF()` 并 `Notify(PEG1, 0)`。封住 `POFF` 后它不再直接断轨，但 `Notify` 的设备事件是否会被固件/驱动利用来触发重新枚举或复位，需查其调用者；若存在 ambient 触发，也应纳入公开体门。
3. **`GC6O` 被设计明确排除**：Rust 分类器注释写 `GC6O wake direction is never a target`，但 Lenovo NvdPegTb 系 SSDT 中 `GC6O` 与 `GC6I` 常成对实现（`GC6O` 在类似表中也出现 `PIN_`/`RSTG`/`L23D` 等序列）。需拿到 83DF 原始 `ssdt-0b`（17371 B）确认 `GC6O` 的 body 是否触碰电源/复位；若只是退出 GC6 则无害，否则是下一个漏靶。
4. **`\.PowerRes:PIN_._OFF` 与 `PIN.ON(OFF)` 的直接调用者**：`POFF` body 的 `PIN.ON(RSTG)`→`PIN.OFF(PWRG)` 被 3-edit 补丁封住，但 `PIN_` 根 PowerResource 不在强锚链内，扫描器按 rule-a 直接拒绝 `PIN_._OFF`。若 GPU 的 `_PR0/_PR3` 或其它未 gating 方法（`GC6O`、`PON_`、`_PS0/_PS3`、`NVJT` `_DSM`）直接引用/调用 `PIN_.OFF` 或 `PIN_.ON`，仍可绕过 `POFF` 完成断电/复位。
5. **上电/复位方向方法**：`PEG1.PON_`、`PXP_._ON_`、`PEGP._PS0/_PS3`（扫描已见 `_PS3 -> PXP_._OFF`，但 `_PS0` 未检查）、`NVJT`/`GPS_`/`_DSM`、`PXP_._STA` 等未纳入补丁；需原始表确认它们是否拉 `RSTG`/清 `PWRG` 或触发整域 reset。
6. **`WRST`/`MRST`/`DRST` 等根端口 PowerResource**：扫描输出有 `RP01..RP28.PXSX` 和 `CNVW` 下的这些未锚定 PR；从名字和 ThinkBook 对照看更像 WiFi/WWAN/通用串口复位而非 GPU，但 83DF 原始表未到，不能完全排除与 PEG1 的复用。
7. **非 AML 复位源**：即使上述 ACPI 候选全封，仍可能是 EC/平台 SMI/WMI 直接控制电源轨，或 NVIDIA 驱动 init/显示接管时的 GPU 内部 reset。需要用无 `nvlddmkm` 宿主读回（Linux live 黑名单 nvidia/WinRE）或交棒后 10 s 内 ssdiag 区分；现有 round 4 读回在开机约 15 min 后，round 6 为单次未存文件结果，时序证据不足。

自动分类建议（待 83DF 原始表确认后）：在 rule-b 之外增加“锚定作用域内单定义 helper，若名为 `POFF` 或 body 含 `PWRG`/`RSTG`/`PIN_` 且被 rule-a 靶/`_OFF` 调用”的候选规则；同时把 `PEGP._OFF` 包装方法纳入 ambient gate 检查，并单独审计 `GC6O`/`PIN_`/`_PS0` 调用图。BIOS 镜像解析结果若补充到本目录，将据此更新本节。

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
| `SHA256SUMS.txt` | 上述文件的 SHA-256 清单 |
