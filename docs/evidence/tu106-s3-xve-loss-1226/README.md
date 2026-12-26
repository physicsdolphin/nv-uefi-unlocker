# TU106 S3 恢复 0x116：S3 丢 XVE / ReBAR pair（2026-12-26）

> 台架：Z170-A + RTX 2070（TU106 `10de:1f07`，01:00.0）。
> 配置：`H:\tx.ini` 的 `rebar = auto`（8192 MiB 档 `13/7`）+
> `rebar_realloc = best-effort` + `acpi_patch = all` + TX 解锁（all-gates 12 写金标）。
> 现场：冷启动全绿、**进入 S3 成功**、**S3 恢复失败**（0x116）。
> 本档只做只读分析；原始 `.dmp` 不纳入 git。

## 结论先行

1. **S3 恢复失败发生在当前 H 盘配置下**：目录 `tx.ini` / loader build
   `2026-12-25 19:36:44` / payload `fnv1a32=0xa3e49685`（matches pinned
   all-gates 12-write）/ 无 TPC-PROBE。崩溃会话的 loader 日志是
   `loader-20261226-0231.log`（preserve-log 命名见 §1），当前 `loader.log`
   是崩溃后 02:31 重启的会话日志（同配置）。
2. **dump 签名与 2026-12-12 五份 TU106 S4 挂死 dump 完全一致**：
   `0x116 VIDEO_TDR_FAILURE`、`nvlddmkm+0x198be40`、`Arg3=0xC000009A`、
   `Arg4=4`、`TimeoutReason=9`；驱动 `nvlddmkm.sys` 32.0.16.2101
   （SHA-256 `3F8D3349…A8BA2AB4`）。终态都是“显示引擎超时 → TDR 复位
   重启路径失败”。
3. **业主判断：S3 丢 XVE 问题**。ReBAR pair 写在 GPU 的 XVE 页
   （`0x88610` advertise / `0x88bbc` mask / `0x88bc0` select），是易失
   状态且 **S3 恢复不经过 UEFI/loader，无法重放**。S3 后 XVE 选择回到
   stock 256 MiB，而 Windows 侧 PnP 仍是启动时保存的 8 GiB BAR1
   @ `0x2000000000`（父口窗 `[0x2000000000, 0x22020fffff]`、3 个兄弟
   BAR 在 `0x220...`）→ 硬件解码与 PnP 资源不一致 → 超时 0x116。
   这与 S4 同机制：S4 恢复 boot 会重跑 loader（12-16 Stage B 修复），
   S3 不会。
4. **PLM/SS 解锁位本身不是主因**：同一套 SS 解锁在冷启动和此前 S4
   恢复里都被该驱动正常接受；S3 掉电时解锁也会随 AON 回厂（本身无害）。
   真正的致命残留是 Windows PnP 的 8 GiB BAR1/扩窗几何。
5. **`acpi_patch = all` 在案但未阻止本次挂死**：`PG00._OFF` 被
   `full_nop`（该机 `_OFF` 是 PERST# + 插槽电源轨断电），S3 仍然挂；
   说明 S3 断轨/复位不在该 AML 补丁的可控范围内，或驱动 resume 自己
   做了 reset。此项与 ReBAR 的贡献仍待消融分离（§5）。
6. **后续实测（2026-12-26，业主）**：`rebar_route = cya_cfg` 路线（1f07 上
   实际生效 CFG `0x88dcc` + CTL `0x88bc0`）**S3 恢复同样挂死**，S4 恢复可用
   （BAR layout 一致时）。故结论升级为共性问题：**ReBAR 解锁（无论哪条激活
   路线）不兼容 S3 睡眠**，因为 S3 不跑 loader，XVE 页 ReBAR 状态无法重放。

## 1. preserve-log 命名（重要）

当前实现（`loader/src/logging.rs::preserve_previous`）：**下一次启动时把
上一份 `\loader.log` 重命名，文件名用本次启动的 RTC 时间**。所以文件名
时间戳 ≠ 内容所属启动的时间：

| 磁盘文件 | 内容所属启动 | 说明 |
|---|---|---|
| `loader-20261226-0229.log`（22329 B，现已不在 H 盘） | 12-25 14:40 的旧 boot | 旧 build `14:36:42` + `\tx-tpc-probe.txt`（36→24 SM）；被 02:29 boot 重命名为 0229，**不是本次崩溃现场** |
| `loader-20261226-0231.log`（19684 B，本档副本） | **12-26 02:29 的崩溃 boot** | 自身日志头写 `previous log renamed to \loader-20261226-0229.log`（因为它的 RTC 是 02:29）；随后被 02:31 重启 boot 重命名为 0231 |
| `loader.log`（19684 B，当前） | 12-26 02:31 崩溃后重启 boot | 自身日志头写 `previous log renamed to \loader-20261226-0231.log`；同 build、同配置，当前 OS 会话 |

## 2. 现场时间线

- 02:28:56 用户从开始菜单重启（User32 1074）。
- 02:29:32 loader 完成并链载 `bootmgfw.efi`（0231 日志 mtime；日志内
  `StartImage enter` 在 4641 ms）。
- 02:29:39 Windows 启动（Kernel-General 12；Kernel-Boot 27 = 0x0）。
- 进入 S3：业主确认成功（进入过程正常）。
- 02:30:53.862 bugcheck（dump debug session time；uptime `0:01:15.705`，
  会话起点 02:29:38.157）。
- 02:31:20 崩溃后重启；02:31:30 WER 1001 报 0x116；当前会话即此次启动。
- 事件侧：崩溃前后没有落盘的 Kernel-Power 42/107（S3 进入/恢复事件在
  崩溃前未刷盘，符合“恢复后很快触发 TDR”）；`powercfg /a` 仅
  `待机(S3)`（无 S0ix）；`powercfg -lastwake` 历史计数 0。

## 3. minidump 签名

文件：`C:\WINDOWS\Minidump\122626-9968-01.dmp`（6,981,012 B，
SHA-256 `e45663cad89275bd3fb6e21a5780c510eca6fa0aa4b9a5de9feaf1fd5b8178e6`；
只读分析副本在 `D:\git-repo\nv-uefi-unlocker\.crash-1226\`，未入库）。

```text
VIDEO_TDR_FAILURE (116)
Arg1: ffffa80ba53df010  (TDR_RECOVERY_CONTEXT; +0x10 TimeoutReason = 9
                          = TdrEngineTimeoutPromotedToAdapterReset)
Arg2: fffff8076cbebe40  (nvlddmkm+0x198be40; CFG dispatch thunk -> TDR restart)
Arg3: ffffffffc000009a  (STATUS_INSUFFICIENT_RESOURCES)
Arg4: 0000000000000004
nvlddmkm.sys: 32.0.16.2101 (621.01), timestamp Mon Oct 19 18:07:26 2026,
              installed SHA-256 3F8D3349…A8BA2AB4
```

栈（minidump 不含原始挂死线程，只有 TDR 复位 worker）：

```text
nt!KeBugCheckEx
dxgkrnl!TdrBugcheckOnTimeout+0x101
dxgkrnl!ADAPTER_RENDER::Reset+0x12d
dxgkrnl!DXGADAPTER::Reset+0x58a
dxgkrnl!TdrResetFromTimeout+0x15
dxgkrnl!TdrResetFromTimeoutWorkItem+0x22
nt!ExpWorkerThread+0x29f
nt!PspSystemThreadStartup+0x5a
nt!KiStartSystemThread+0x34
```

与 [tu106-s4-tdr-dumps-1212](../tu106-s4-tdr-dumps-1212/README.md) 的
五份 dump 逐项同签名（同驱动 hash、同 Arg2 RVA、同 Arg3/Arg4、同
TimeoutReason 9）。

## 4. 崩溃 boot 的 loader 读回（`loader-20261226-0231.log`）

```text
PRESERVE-LOG: previous log renamed to \loader-20261226-0229.log (22329 bytes)
nv-uefi-unlocker v2.3.0-rc4 (built Fri 2026-12-25 19:36:44 +08:00)
REBAR-AUTO: usable FB 8192 MiB (LOCAL_MEMORY_RANGE) -> select size_idx 13,
  advertise field 7 (aperture 8192 MiB, advertised top 8192 MiB;
  demand = max(select, advertise-top))
REBAR-PLACE: expanding parent pf [Some(Window { start: 3221225472,
  end: 3524263935 })] -> [0x2000000000,0x22020fffff],
  moving BAR1 0xc0000000 -> 0x2000000000 for demand 0x200000000,
  relocating 3 sibling BAR(s) 0xd0000000->0x2200000000
  0xd2000000->0x2202000000 0xd2040000->0x2202040000
REBAR-PLACE: placed base=0x2000000000 aperture=0x200000000
  live window=Some(Window { start: 137438953472, end: 146063491071 })
  expanded=true contained=true
REBAR: FINAL mask 0x0003fc00 -> 0x0003fc00, ctl 0x00000d01
  - live override+selection handed to Windows boot enumeration
TX: payload fnv1a32=0xa3e49685 matches the pinned image (tu10x all-gates 12-write)
POST-BOOT: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8
SELECTOR RESULT: SS0=0x88888888 SS1=0x8
HANDOFF-OUT: ... | tu10x: plm=0xffffffff ss0=0x88888888 ss1=0x00000008
  readout=0x00000000 | tu10x:unlock=true
ACPI-AUTO: FINAL 1/1 table(s) patched and verified by read-back
CHAIN-BOUNDARY: StartImage enter
```

- `tx.ini`（本目录副本，SHA-256 `ab4a1c13…0a981f45`）：
  `i_know_what_i_am_doing=0` / `output=ultrafast` / `wpr=small` /
  `rebar=auto` / `rebar_realloc=best-effort` / `acpi_patch=all` /
  `preserve_log` / `chain_target=\EFI\Microsoft\Boot\bootmgfw.efi`。
- 崩溃日志文件 SHA-256：`c297bbbb4d4c5da71624bb81d7efef88871f3e5769316b5b2d6a044c59e5fddb`。
  当前 `loader.log` SHA-256：`57254b8ea5720a60ba3cabc8ba6f57ca95886c2da476728d656b82c846c7045b`。

## 5. 机理（业主判断）与待验证

- XVE 页寄存器：`0x88610` advertise（本配置 field 7 → 写入 `0x00000b80`，
  同配方 #350 日志可对；`0x88bbc` mask `0x0003fc00`）、`0x88bc0` select
  （`0x00000d01` = size_idx 13 + enable）。pair 是 reset-gated/易失状态
  （SBR 即可洗掉：同配方台架日志 `0x88610` pre-write 读回 0x0，见
  `rebar-place-bench-1216/serial-place5-bright-32g.log:398`）。
- **S3 恢复不经过固件/loader**，无法像 S4 恢复 boot 那样重放 Stage B
  放置 + XVE pair；Windows 从内存恢复后仍按启动时 8 GiB BAR1 访问显卡，
  而 XVE 选择已回 stock 256 MiB → 访问越界/解码不一致 → 显示引擎超时 →
  TDR restart 失败 → 0x116。
- 待验证（消融）：
  1. `rebar = 0/0`（跳过 ReBAR 臂，TX-only）+ 保留 `acpi_patch = all`
     → 冷启动 → S3；若活，坐实 ReBAR/XVE 是挂死触发点。
  2. 若 1 仍挂：去掉 `acpi_patch = all` 复测 S3，分离 ACPI `_OFF` no-op
     与解锁位；必要时做 stock S3 负控。
  3. S3 恢复后若能读到 `0x88610/0x88bbc/0x88bc0`（系统内 `ssdiag` /
     BAR0 探针），直接证明 XVE 值回厂；目前直接读回尚缺。
- 现阶段建议：该配置下**不要用 S3**；用 S4 休眠（loader 重放）或
  `rebar = 0/0`。S4 的 32 GiB/Stage B 修复见
  [rebar-place-bench-1216](../rebar-place-bench-1216/README.md)。
- **后续实测（2026-12-26，业主）**：`rebar_route = cya_cfg` 模式（1f07 上实际
  生效的是 CFG `0x88dcc` + CTL `0x88bc0`，CYA 写读回仍为 stock `0x08`）下，
  **S4 休眠→恢复成功**，只要恢复 boot 重放出的解锁 BAR layout 与休眠时一致
  （同一 `rebar = 13/7` + `rebar_realloc = best-effort` 的 Stage B 放置结果）；
  但 **S3 恢复同样挂死**。因此结论不是某一条激活寄存器路线的缺陷，而是
  **断电后 BAR 失配共性问题：ReBAR 解锁（`xve_pair` 或 `cya_cfg` 任一激活路线）
  不兼容 S3 睡眠**。S4 恢复会重跑 loader 重放 CFG/CTL 与窗口几何，S3 不走
  UEFI/loader，XVE 页状态无法重放。

## 6. 安全与边界

- 只读分析；未写 GPU/固件/ESP/NVRAM；未在同一挂死会话重试。
- minidump 没有原始挂死线程栈（只有 TDR 复位 worker）；
  `0xC000009A` 是 restart 路径失败码，不等同于系统内存不足。
- 原始 `.dmp` 按纪律不入 git；本目录只归档文本日志、配置与元数据。
