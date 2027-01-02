# `\tx.ini` — 可选聚合配置（issue #290）

**中文** | [English](tx-ini.en.md) | [Русский](tx-ini.ru.md) · [README](../README.md) · [FAQ](faq.md)

> 状态：**已入主线**（`txini/` 为 workspace 成员，issue #290）；`\tx.ini` 现为 maker
> 默认布局并推荐迁移，marker 文件仍完全受支持（同一臂两处同设 = 拒绝引导）。

## 一句话

把盘根十几个零字节/单行 marker 文件收进一个 `\tx.ini`。没这个文件 = 与从前
逐位相同；有这个文件 = 同名臂以 ini 为准；**两处同时设同一臂 = 拒绝引导**
（日志逐行列出冲突，删掉一边再跑）。

## 语法

- 编码：UTF-8（带不带 BOM 都行）。**UTF-16 会被拒绝**并提示重存（记事本
  "另存为"选 UTF-8 或 ANSI）。
- 行尾：CRLF / LF / CR 均可（CRLF 只算一个换行）；行号为物理行 1-based，解析错误
  （含重复键）报告真实行号；`#` 或 `;` 开头为注释。
- 布尔臂：`key` 单独一行 = 开；`key = true` / `key = false` 亦可。
- 值臂：`key = value`（等号两侧空格随意）。
- 列表臂（`ignore_key` / `input_reset` / `gop_hide`）：**同键多行**，每行一条，
  语义等同 marker 的"每行一条"。
- 错误处理：解析/取值错误（拼错键值、越界、重复键、UTF-16）= **拒绝引导**，
  GPU 零写入，`INI-REFUSED:` 行给出文件名+行号；未知键 = `INI-WARNING:`
  警告后继续（台架旋钮故意不进 ini，见下）。文件上限 64 KiB。

## 键表

### 归并族（多 marker → 一键）

| 键 | 取值 | 替代的 marker |
|---|---|---|
| `output` | `normal` / `quiet` / `ultrafast` | `tx-quiet.txt`、`tx-ultrafast.txt` |
| `log_commit` | `full` / `lines` / `off` | `tx-log-commit.txt`、`tx-log-commit-lines.txt` |
| `console` | `on` / `auto`（默认）/ `off` | `tx-no-console.txt`（旧 marker 仍是 `off` 的别名；旧布尔键 `no_console` 仍接受：`true` → `off`、`false` → `on`，与 `console` 同设 = `INI-REFUSED`）。`on` = 始终回显，慢速 GOP 自动检测关闭；`auto` = 开机回显，16 条实际回显日志行的中位数超过 `console_auto_ms`（默认 100 ms/行）后**本轮永久关闭 console 镜像**（等同 `off`），文件日志照常继续；`off` = 从开机起不回显（旧 `no_console = true` 行为，确认提示不可见，需配 armed）。触发时写入带 `CONSOLE-AUTO:` 的持久文件行（marker flush 列表，含完整中位/阈值与"文件日志继续写盘"说明）。交互确认提示始终保留：非 armed 启动的自动触发会先挂起，`Confirm::Proceed` 后才生效；armed 启动可从一开始静音。文件日志不可用/运行中丢失、或 rdtsc 校准不可用时，自动检测禁用（console 是唯一记录）；`quiet` 白名单仍决定哪些行真正回显/采样 |
| `reconnect` | `on` / `off` | `tx-no-reconnect.txt` | off=跳过 native-GOP 重建，暗交棒；**默认 on（所有 boot，含 rebar 臂）**：组合 `rebar_then_tx` 默认路径只保留 **TX 尾部**一次 native-GOP 重建（rebar 与 TX 之间的中间重建已去掉；rebar 臂的 target-GOP 观测会 seeded 进 TX claim，保证 #261 守卫不会跳过尾重建）；`rebar_gop` 只控制 rebar-only 臂的中间明交棒。组合路径要暗交棒显式写 `reconnect = off`；rebar-only 臂还可用 `rebar_gop = false` |

> **`log_commit` 已知限制（2026-12-23，#349）**：默认 `off`（level 0）为单句柄 + 周期/关键点 `Flush`；`lines`（level 1）在每个 marker 行后 `Close`+reopen，`full`（level 2）还额外做创建即 Close+reopen。该高频 close/reopen 路径在部分固件上会失败一次并让文件日志永久停止（console 仍继续，事务本身可成功）；#349 首帖 `lines` 日志停在 169 行，移除后默认 `off` 得到完整 753 行。分析见 [issue349 README](evidence/issue349-evga-1f08-z390-rebar/README.md)；日常使用保持默认 `off`，不要在受影响固件上使用 `lines`/`full`。

> **staging 不是键（2026-11-25 终态）**：自动重试梯（booter 侧 STAGING-FALLBACK、
> FWSEC 侧 FWSEC-FALLBACK）端到端拥有带选择权，无任何手动档。三个历史 marker
> （`tx-low-staging.txt`、`tx-fwsec-high-staging.txt`、`tx-fwsec-vram-staging.txt`）
> 全部退役（零探测，盘上惰性）——VRAM 预设的唯一收益（省一次失败尝试 + 一次
> 函数级 FLR）发生在 GOP 已断、屏幕已黑的窗口内，操作者无感知。

> **退役（2026-11-25）**：legacy 递归重连路径整体删除，`tx-reconnect-legacy.txt`、
> `tx-reconnect-nonrecursive.txt`、`no-reconnect.txt` 一并退役；同轮退役的还有
> `tx-stop-on-failure.txt`（失败路径无条件走 emergency FLR + 下一卡）、
> `tx-keep-assets.txt`（资产释放无条件执行）、staging 三 marker（见上）、
> `tx-meta-in-vram.txt`（#89 证伪轴）、`tx-sec2-c-load.txt`（#17/#62 C 参照火，
> 连函数删除）、`tx-sec-base.txt`/`tx-bootvec-sec.txt`（nsstub 摆位季）、
> `tx-no-bridge-master.txt`（BME 使能无条件）、`pre-flr-on.txt`（pre-FLR 实验
> 完结，kernel-matching 流终胜，函数删除）、`tx-accept-warm-wpr2.txt`（温 WPR2
> 逃逸口；宪法正确恢复=断电）、`tx-require-d0.txt`（warm 入口的响亮日志+强制
> D0 读回即是现场分辨）、`tx-sbr-gpu.txt`（SBR 内建进所有 rebar 臂——XVE 页
> reset-gated 是硬前提不是旋钮；纯解锁 boot 的事务内 SBR 实验臂同轮退役）。
> 全部零探测、盘上惰性。
> legacy 重连退役依据：早于 native-GOP 重建默认（v2.1.10），自带 #35/#61
> 递归死锁家族与 R7000 DDC-CI 链路未训练形态；#52/D#131 的 nonrec 实证全部
> 早于 native 默认。重建异常的逃生阀现在是 `reconnect = off`（暗交棒，
> bootmgfw 自建控制台，Z170-A 对照已证）；默认对所有 boot 为 on（组合
> rebar+tx 路径由 TX 尾部统一重建；显式 off 仍可随时退回暗交棒）。

### 布尔臂（`= true` 可省略）

`no_log`、`preserve_log`、`dry_run`、`agitate_only`、`agitate_stage`、`fwsec_only`、`exit_fw`、
`relock`、`force_continue`、`preload`、`ebs_watch`、`ebs_selftest`、
`host_probe`、`gop_no_reorder`、`gop_no_mirror`、`rebar_gop`、`msix`、
`rebar_then_tx`、`no_asset_cache`、`cmp_gen3`、`quadro`（默认 ON；显式关闭用 `quadro = false` 或 `\tx-no-quadro.txt`）

（旧布尔键 `no_console` 已由 `console = on|auto|off` 家族取代，但**仍向后兼容接受**：
`no_console = true`/裸键 → `console = off`，`no_console = false` → `console = on`；
`console` 与 `no_console` 同设 = `INI-REFUSED`（无静默优先级），旧 marker
`\tx-no-console.txt` 仍是 `console = off` 的别名，与任一 console 键同设同样拒绝。）

（`acpi_dump` 键与 `\tx-acpi-dump.txt` 控制臂已于 2026-12-16 移除；原始表
转储行为并入 `acpi_patch = scan` / `\tx-acpi-patch.txt mode scan`，仍只在
CONFIRM=Proceed 之后执行。旧键现在只得到 unknown-key 警告，旧 marker 无效果。）

> **`quadro` (default-on Quadro hardware graphics override — Ampere/Ada + Turing, rc6 reverse gate)**:
> **Default ON since v2.3.0-rc6** (the previous opt-in grading is inverted):
> on 20-series Turing and 30/40-series Ampere/Ada the host applies the Quadro
> override automatically without any ini key or marker. Opt out with
> `quadro = false` or the `\tx-no-quadro.txt` marker; the legacy
> `\tx-quadro.txt` marker remains an explicit-on alias. Setting the `quadro`
> key together with either marker, or both markers together, triggers
> `INI-REFUSED` (no silent precedence). Reuses the already-opened FEAT gate —
> **no V67 payload changes required**. After `SS0`/`SS1` selector readback
> succeeds, the host writes the family's override register to `0x03900888`
> (setting `SETUP_SMOOTHLINE`, `SETUP_POLYMODE`, and `SETUP_TWOSIDED_LIGHT` to
> `QUADRO` plus enabling `TFQ` and `SM_TTU`):
> - **Ampere/Ada**: `NV_FUSE_FEATURE_OVERRIDE_QUADRO` `0x823808` behind
>   `FEAT_OVR_PLM` `0x823804`; verifies `0x823808` and masked `FEAT_READOUT_0`
>   (`0x823814 & 0x33f == 0x300`, preserving high ECC bits), and re-verifies AON
>   survival after FLR. Master-disable guard: `0x8203f0`.
> - **Turing 20-series**: `FEAT_OVR_QUADRO` `0x409654` behind `FEAT_PLM`
>   `0x409650` (already opened/kept open by the existing Turing SS stage);
>   verifies `0x409654` and masked `FECS_FEATURE_READOUT`
>   (`0x409660 & 0x33f == 0x300`, preserving bits 6/7 and high ECC bits).
>   Turing FEAT does not survive FLR and the loader's default path is no-FLR
>   handoff, so the override is read back again immediately before handoff
>   instead of post-FLR. Master-disable guard: `0x213f0` (the live shifted fuse
>   bank; `0x8203f0` is PLM-blocked on TU10x).
>
> On readback mismatch the host restores the prior override value and follows the
> standard failure unwind. Skipped with zero writes when the family's master
> disable fuse (`0x8203f0` Ampere/Ada, `0x213f0` Turing) is non-zero.
> **16-series (GTX 16 / CMP 30HX)**: the standard TU11x flow skips the Quadro
> override even with the default-on arm — the four-gate golden payload does not
> open `FEAT_PLM` (`0x409650`), and `FEAT_OVR_QUADRO` (`0x409654`) is a FEAT
> block register with no mapped `0x21xxx` fuse-shadow-row equivalent (the
> shifted `SECURE_FEAT_OVR_QUADRO_WR` at `0x2138c` is a write-security alias,
> not override data). Turing FEAT also does not survive the clean post-Gen3
> FLR required by the TU11x acceptance path, so this override is not available
> on 16-series in the current architecture.
> Hardware-verified on GA102 RTX 3080 Ti FE (`10de:2208`, Windows 11 26H2,
> consumer driver `621.47`, same-boot OpenGL 4.6 A/B: `GL_LINE_SMOOTH` `27.95x`,
> `GL_LIGHT_MODEL_TWO_SIDE` `25.68x`, combined wireframe `30.50x`, no Quadro
> driver and no PCI ID spoof; [#169](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/169))
> and on RTX 2070 TU106 (`10de:1f07`, driver `621.01`, `0x409660: 0x2f3 -> 0x3c0`,
> OpenGL `GL_LINE_SMOOTH` ~26–27× / `GL_LIGHT_MODEL_TWO_SIDE` ~32–36× / CAD
> combined ~32–36×, controls flat; Turing evidence:
> [evidence](evidence/tu106-1f07/quadro-409654-20261229/README.md)); other
> Ampere/Ada/Turing SKUs are not yet hardware-verified.

> **`msix`（POST-FLR MSI-X 能力显露，Ampere/Ada/Turing 同构，默认 OFF）**：`msix = true`
> 无 marker（ini-only）。POST-FLR 清 `NV_XVE_PRIV_MISC_1 0x08841c` bit29
> (`CYA_HIDE_MSIX_CAP`) → `CAP_VNDR 0x0880b4` next 指针 `0x00→0xc8`，露出
> `CAP_MSIX 0x0880c8`（Cap ID `0x11`）；先校验 CAP ID 与读回，不匹配恢复原值。
> 不需要改载荷（host 写，stock PL0 可及）；GA102 实测 6 向量、零空闲功耗代价，
> Turing/Ada 同构但待硅上读回确认（Turing `0x8841c` b29=1 实测 `0x20b40500`）。
> 其余新功能（ECC / XVE 冷复位 / ReBAR cap / SR-IOV）Turing 不同构，见下方值臂。

> **30 系 GA102 默认 44 写 PLM-only all-AON 金标（2026-12-31；2027-01-02 实机验证 #660 的 42 写版本已按 #686 修复）**：制盘默认 `-Ga102Payload aon-all` / `--ga102-payload aon-all`（或 `assets generate-ga102`、`falcgen synth --family ga102 --gate aon-all`），产物 SHA-256 `632b6828…`、FNV-1a32 `0x96010201`、44 写（10 核心 PLM 门：FEAT_PLM/FEAT_PLM_0、XVE C/D4/ED0/D0、XVE_B/fe4/D8/ff4；34 AON 完整/研究 PLM 门：FEAT tail `0x823b00..1c`（新增 `0x823b04` GFX_SPEED_SELECT、`0x823b08` KFUSE、`0x823b0c`/`0x823b10` GPC reshift、`0x823b18` MEMQUAL、`0x823b1c` SECURITY_MONITOR；`0x823b14` 原厂 open 省略）、XP3G_PHY `0x8e1b0..ec`、PTRIM_SYS 8、NV_P2P、PTRIM_GPC、PMGR）。全部是 PLM 门 `<- 0xffffffff`：不写 SS0/SS1/Quadro/witness（这些非 PLM 值已按 #686 移出；SS0/SS1 与 Quadro 由 loader 在 FEAT 门打开后按配置写，`quadro = false` 生效），也不写 SR-IOV/ReBAR/ECC/row-remap 的值；所有能力仍须下方 `tx.ini` 臂显式开启并在写前校验 PLM 读回。历史 #660 的 42 写金标（`136f4a1d…`，含 witness `0x1480=0xc0de7778`）已在 ASUS RTX 3070 Ti GA102 `10de:2207` 实机验证（42 写全部执行、40/42 精确读回；`0x823b00=0x00004bff` 保留 upper mask，`0x8e1dc` 在 Windows 驱动 init 后关闭）；新 44 写链每次启动仍以读回为准。历史场证 1 写 `2a0aa1f8…` 仍可显式选择。写尾保留 PR #479 的 SE mutex 3 动态释放 + `0x81EE` 干净退出。在 host selector 阶段，只有 CMP 90HX（`10de:220d`）会在已打开的 `GFX_SPEED_SELECT_PLM (0x823b04)` 后写 `FEAT_OVR_GFX_SPEED_SELECT (0x823830)=0x4` 并读回验证 `FEAT_READOUT_3 (0x823834)[1:0]==0`（最多 5 次尝试；失配恢复原值并记录失败、不中止主解锁）；其它设备 ID 只开门、不写值。制盘记录在 `nvuu-stick.json` 的 `ga102_payload`。

> **`cmp_gen3`（2026-12-25，可选 CMP 矿卡 Gen3 阶段；2026-12-31 扩围）**：默认 OFF；
> 等价 marker `\tx-cmp-gen3.txt`（两处同设 = `INI-REFUSED`）。对
> `10de:1f0b`（CMP 40HX/TU106）与 `10de:1e09`（CMP 50HX/TU102）走同一 TU10x
> 六写 `v67-cmp40hx-gen3.bin` + 宿主 fuse-shadow 路径（同一 Turing fuse bank；
> 50HX 的 `bar_ready` 接受 die `0x162`）；`10de:2189`（CMP 30HX/TU116）由标准
> TU11x 四门 Gen3 流程承接（40HX 模式的泛化实现，不需要 TU10x 载荷），armed
> 不再零写拒绝；其他设备（含 `1f06`/`1f07`/`1e04` 等）零写拒绝；
需要 `--features tx` 构建与 U 盘根 `\v67-cmp40hx-gen3.bin`
> （falcgen `--gate cmp40hx` 全解锁（SS+Gen3）六写 TU102 载荷，别名 `40hx`/`cmp-gen3`，3 门，SHA-256 `237cb5b0…`，
> 缺失/不符零写拒绝）。行为=最小 volatile PCIe Gen3 fuse-shadow：载荷六写
> （FEAT_PLM 开 + DEBUGCTRL_PLM/XVE_B_PLM/XP3G_PLM0 开 + WPR2 HI/LO），宿主
> selector 阶段写 SS0/SS1、FEAT_PLM 保持 open（keep-open 交棒，不写回），然后重感应
> Row0/1、清三条 Gen3 禁用影子、写 Gen3 策略与 LnkCtl2.TLS、读回验证；四扇 PLM 门
> 全部保持 open（不关门写）；不写 FUSE_WDATA、不烧 OTP。本 cut 明确 deferred：FLOORSWEEP_PLM/+2 SM/TPC、
> RT/TTU、SM speed-select（DEVID 交换由独立可选臂 `devid_swap` / `\tx-devid-swap.txt` 在该阶段之后执行，不属 `cmp_gen3` 自身；无 `cmp_devid_swap` 键）。该阶段使用
> 独立的 `v67-cmp40hx-gen3.bin`，与 20 系制盘的 `-Tu10xPayload all-gates|ss`
> 选择无关。详见 [cmp-fuse-shadow.md](cmp-fuse-shadow.md)。

（`rebar_place` / `rebar_expand` 键已于 2026-12-16 移除并改名为
`rebar_realloc = shift-only|best-effort`：旧键出现即 `INI-REFUSED`（零 GPU 写，
绝不静默退回裸 Stage A pair）；旧 marker `\tx-rebar-place.txt` 零探测无效果。
`rebar_place_at` 保留为手工 ceiling fallback。）

（逐条语义见 FAQ 的 marker 表对应行；键名**通常**是 marker 名去掉 `tx-` 前缀和
`.txt`、再把 `-` 换成 `_`（如 `tx-flush-lines.txt` → `flush_lines`），但存在逐行
例外，以本表"替代的 marker"列为准（`txini/src/lib.rs` 的 `markers_for`）：
`i_know_what_i_am_doing.txt` → `i_know_what_i_am_doing`、`chain-target.txt` →
`chain_target`、`tu10x-fb-gb.txt` → `fb_gb`、`input-reset.txt` → `input_reset`；
归并键（`output`/`log_commit`/`reconnect`/`wpr` 等）不遵循逐 marker 命名。）

> 注意：`dry_run` / `agitate_only` / `fwsec_only` / `exit_fw` 是**四个独立布尔**，
> 不是单选 `mode`——marker 世界的合法组合（如 dry-run + exit-fw）必须原样
> 可表达。
>
> **`preserve_log`（2026-12-10，调试臂）**：有这个臂时，每次开机在创建新
> `\loader.log` **之前**，把上一 boot 的 `\loader.log` 重命名为
> `\loader-YYYYMMDD-HHMM.log`（同一分钟重名则退到 `HHMMSS`；没有上一份则
> 记一行"nothing to preserve"）。选**开机时点**而不是事务末尾：事务挂死
> 永远到不了末尾钩子（而挂死正是这个臂要留证据的场景）；开机时 FAT 卷刚
> 挂载，没有任何打开/脏的句柄，重命名只是 `SetInfo(FileName)` 一次目录项
> 更新，关句柄提交后即完成，不搬文件数据。EDK2 FAT 的 rename 实现是"删旧
> dirent + 建新 dirent"，唯一风险是根目录写满导致旧日志丢失（本盘远未满时
> 不发生）；重命名失败则退回原来的"删除旧日志"行为，不会让本次开机无日志。
> marker `\tx-preserve-log.txt` 与 ini 键等价。
>
> **`rebar_gop`（明交棒）与组合路径中间重建（2026-12-16 修订）**：活动
> ReBAR pair/auto 臂现在默认 `rebar_then_tx = on`；组合路径下 **rebar 与 TX
> 之间不再做中间 native-GOP 重建**——rebar 臂 detach 得到的
> `target_gop_seen` 会 seeded 进随后 TX 事务的 claim，TX 尾部在
> `reconnect` 默认 on 时执行唯一一次 native-GOP 重建并恢复 console。
> 这样既去掉一次冗余重建，又保证 #261 守卫不会因为第二次 detach 看不到 GOP
> 子句柄而误跳过尾重建。`rebar_gop` 现在只控制 **rebar-only 臂**的 pair 后
> 明交棒（显式 `rebar_then_tx = false` / `\tx-rebar-only.txt` 时默认 on；
> `rebar_gop = false` 令其暗交棒）；组合路径要暗交棒用 `reconnect = off`
> （显式 `rebar_gop = false` 不会关闭 TX 尾重建）。`read`/`scan` 探针仍默认
> 不落入 TX。`\tx-rebar-then-tx.txt` 与 `\tx-rebar-only.txt` 同时存在 =
> 配置拒绝（`INI-REFUSED`）。畸形 ReBAR 仍在 UEFI 阶段 pair/明交棒流程里
> 更早暴露；旧明交棒配方（`rebar_place_at` + `rebar_then_tx` + `rebar_gop`
> + `reconnect = on`）仍有效，现在只需 `rebar` + `rebar_realloc = best-effort`
> 即等价启用。Z170-A + TU106 32G 高位明交棒首次成功证据
> [rebar-place-bench-1216](evidence/rebar-place-bench-1216/README.md)。

### `agitate_stage`（D#297 手术元素消融阶梯，诊断 profile 专用）

`full` / `no_bridge_bme`（-桥 BME，rc7 已证伪臂，复现锚）/ `no_endpoint_command`
（-GPU COMMAND 写，IO|MEM|BME 不动卡，BAR 读预期 garbage）/ `no_dma`（-DMA
churn）/ `disconnect_only`（只做断连：GOP 目标句柄+PCI 句柄，无 claim/COMMAND/
DMA/BME/重建；**rc10 起每次断连前后打全量协议引用计数清单**——逐驱动 open
信息 + 所属镜像 base+size，即 Stop() 伤亡名单，H-CM vs H-Stop 判别读数）/
`no_disconnect`（rc10 新增，**claim-first**：-全部 DisconnectController 调用，
EXCLUSIVE claim 直接打在未动驱动栈上；claim 被 BLOCK 时打阻塞者清单并中止——
不回退到断连，回退等于重新引入被测调用路径；native-GOP 重建随断连一起 held
OUT；活 = "断连是 claim 前置"在该机上被证伪）。每级都是完整手术的
leave-one-out（disconnect_only 除外=最小臂）；全部零 GPU 写。与 `agitate_only`
同设=INI-REFUSED（二义性拒跑）；本键为 ini-only（无 marker 双胞胎，诊断
profile 专用）。

### 值臂

| 键 | 值 | 替代的 marker | 严格性 |
|---|---|---|---|
| `i_know_what_i_am_doing` | 秒数 0..=30（裸键 = 默认 5） | `i_know_what_i_am_doing.txt` | ini 严格（marker 宽松钳制） |
| `chain_target` | EFI 路径 | `chain-target.txt` | 站点解析不变 |
| `chain_target_disk` | GPT 分区 GUID（`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`，可带 `{}`）或 `hd(partN,sigGUID)`（loader 日志 `volume_tag` 格式；大小写不敏感） | `chain-target-disk.txt` | ini 严格解析（格式错误 = `INI-REFUSED`，零 GPU 写）。把链载候选卷限定到匹配的 **GPT 分区**：裸 GUID 忽略分区号，`hd(partN,sigGUID)` 同时要求分区号匹配；比较 HD 节点的分区 GUID 且要求 GPT format/type 均为 `0x02`，start/size 不参与。匹配卷同时作用于 `chain_target` 路径、BootOrder 解析、候选扫描与预载扫描；不匹配任何卷时记录日志并回退全卷扫描。**注意 UEFI HD 节点签名是分区 GUID（如 ESP 分区 GUID），不是整盘 GUID**；GUID/分区号可从 `ssdiag --inventory` 的 `PART:` 行（0.8.32+，`partN GUID=...`）、Windows `Get-Partition` 或制盘脚本安装目标列表取得（FAT32 的 GPT 分区 GUID 不会变短；MBR 无分区 GUID）。marker 文件首条可用行语义相同（无效值记录日志并忽略） |
| `prom_sha256` | 64 位十六进制 | `tx-prom-sha256.txt` | 站点解析（不符 = 拒） |
| `select_bdf` | BDF | `tx-select-bdf.txt` | 站点解析 |
| `fb_gb` | GiB 1..=64 | `tu10x-fb-gb.txt` | ini 严格 |
| `native_gop` | 卷上 GOP 模块路径 | `tx-native-gop.txt` | 站点探测 |
| `flush_lines` | 0..=4096 | `tx-flush-lines.txt` | ini 严格 |
| `console_auto_ms` | 20..=5000（毫秒/行，默认 100） | 无 marker（ini-only） | 慢速 GOP 自动静音阈值（[#360](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/360)）：仅 `console = auto` 生效；16 条实际回显日志行的滑动窗口满后取中位数，`> 阈值` 才触发（严格大于；单个慢尖峰不影响中位数）。正常 console ~1-10 ms/行；#360 的 3072×1920 iGPU GOP 约 422 ms/行（面板填满后）。超出范围/非十进制 = `INI-REFUSED` |
| `rebar` | `read` / `scan` / `auto`（仅 ini）/ `<target>/<advertise>`（如 `11/9` 或人类可读 `2GB/32GB`；两侧可写 `size_idx` 或 `MB`/`GB` 尺寸：左=选定孔径、右=广告顶档；**恒斜杠形，0=该侧不写，`0/0`=整臂跳过**；裸 `11`/半斜杠拒跑） | `tx-rebar.txt`、`tx-rebar-read.txt`、`tx-rebar-scan.txt` | ini 严格（target 0..=19，advertise 0..=15）；**`auto`（2026-12-16）**：按每卡只读 usable FB 选择覆盖整块显存的**最小 2 的幂档**，select 与 advertise 顶档同档（8G→`13/7`=8GB/8GB、12G→`14/8`=16GB/16GB、20G→`15/9`=32GB/32GB；公式 `ceil(log2(usable_fb_mib))`，最小 advertise field 1）；这样 OS demand 等于该档而不是固定 32G（#315 的 12G 卡 16G 需求不再虚高到 32G）。探测源与事务 layout 同源但**严格无 SKU 默认猜测**：GA/Ada 读 `FB_SIZE_MIB 0x1183a4`，Turing 读 `LOCAL_MEMORY_RANGE 0x100ce0`；都不可读时仅接受显式 `fb_gb` 覆盖，仍无来源则 claim/SBR 前打印 `REBAR-AUTO: REFUSED`、零 rebar 写跳过（`rebar_then_tx` 时解锁事务仍继续）。**不静默降级**：目标档不在 supported mask 或被 Stage B 拒绝时按既有护栏恢复/回滚，不自动改小档、不在同会话重试；扩窗仍须显式 `rebar_realloc = best-effort`（`auto` 只选 pair，不接管桥窗口写权限）。`rebar = auto` 仅 ini 写法，legacy marker 不支持。**多 GPU 手动参数（2026-12-17）**：`rebar` 键与 legacy `\tx-rebar.txt` 都接受按 BDF 映射：`<bdf>=<select>/<advertise>`（BDF 语法同 `select_bdf`：`bb:dd.f` 或 `dddd:bb:dd.f`，十六进制）。同一条 key 内可用逗号分隔多个项，tx.ini 也可重复多行 `rebar = ...`；另可给一个不带 BDF 的 `<select>/<advertise>` 作为未列 GPU 的默认值，`<bdf>=0/0` 显式跳过该卡（可覆盖默认）；未列且无默认的 GPU 不跑 ReBAR 臂。匹配只按 PciIo 枚举的 BDF 进行，**不受 TX 解锁代际表限制**；但 ReBAR 引擎自身仅支持 **Turing / Ampere / Ada** 资产家族（`tu10x`/`tu11x`/`ga102`/`ad102`），Pascal / Volta / Maxwell 及未知家族在 claim/SBR 或任何 read/scan/pair/auto ReBAR 访问之前零写拒绝（Pascal 无 PCIe ReBAR capability 与 NVIDIA ReBAR 寄存器面，不能用 `rebar` 试探；`rebar_force` 也不绕过此门）。BDF 重复、多个默认项、把 `auto`/`read`/`scan` 放进映射项、畸形 BDF 或参数均拒绝（ini = 启动拒绝零写；legacy = `REBAR-MARKER: REFUSED` 零写）。legacy 值仍保持十进制契约（不接受 MB/GB 写法）。**legacy `\tx-rebar.txt` 也严格解析**：仅接受十进制 `<select>/<advertise>`（含 0 侧；`0/0` 整臂跳过；select 0..=19、advertise 0..=15；人类可读尺寸写法仅属 ini），格式错误/越界/不可读时打印 `REBAR-MARKER: REFUSED ...` 且零 rebar 写跳过，不再静默回退任何默认档（有效 `11/9` 保持）。**SBR 内建**：除不写 BAR0 XVE 页、也不做 SBR 的 `rebar_route = config`（Turing PCIe config 路线，见 `rebar_route` 行）外，其余 rebar 臂自动跑纪律窗 SBR（XVE 页 reset-gated，无 SBR=硬死锁；16~30 系在解锁事务前，40 系在解锁事务内 post-FLR 之后），`sbr_gpu` 臂已随内建化退役。**`read` + `rebar_then_tx`（2026-12-10）**：rung-0 只读探针跑完后不再交棒，而是落入**原样的解锁事务**（探针零 rebar 写）——同 boot 既测 rebar 只读面又保留 SS 解锁；单独 `read` 仍是"探针后直接交棒"。TU106 实测绿：四个 XVE MMIO 读全存活且与 SAMPLE 逐位一致，SS0/SS1 与终态不变（[证据](evidence/tu106-rebar-read-tx-1210/README.md)）。**基址对齐（2026-12-10 修订）**：可用尺寸受 BAR1 基址的最大 2 的幂因子约束，但规则不是"必须整除"——两条 rebar 路由（`xve_pair`/`ecam`；`cya_cfg` 同）在**任何写之前**读 BAR1 base（cfg `0x14`/`0x18`），计算硬件 floor `base & !(size-1)`，**只拒绝 floor==0**（D#324 `0x50000000`+2G：BAR 变未分配、交棒挂死；广告与控制器均零写）。floor 非零一律放行：Z170-A 现场 `0xc0000000`+11/9 floor 到 `0x80000000`，Windows 仍交付 32G 且同 boot SS 事务全绿（整除反例；旧规则会误杀已证配方）。floor 窗口包住本卡 BAR0/BAR3 时只打印 note 不拒绝，被遮挡的 BAR0 由事务第一次 READBACK 抓住。**平台窗口预检（2026-12-10，Stage A）**：claim/SBR 之前新增只读预检——父桥 64-bit prefetch 窗口（config `0x24`/`0x26`/`0x28`/`0x2c`，权威；**低 4 位是 64-bit 标志，按 `0xfff0` 掩码解码**，否则窗口整体上移 4 GiB）、ACPI `_CRS` 提示、PCI 占用与 BAR1 基址因子一起进 `reswin` 计划器，打印 `PLATFORM-WINDOW`/`PLATFORM-BRIDGE`/`PLATFORM-ROOTBRIDGE`/`PLATFORM-ACPI`/`PLATFORM-FIT`/`PLATFORM-FIT-OS`/`PLATFORM-LIMIT`。需求按**广告最大档的对齐窗**计算（不是 select）；static（已分配窗口）与 OS（host aperture，`PciRootBridgeIo` 描述符，允许重放置）两个计划分开。**注意 EFI 时这些描述符仍是当前分配，不是容量**（Z170-A 实测 OS 计划把 `10/9` 压到 256M/`WindowTooSmall`，同一 boot 的 Windows 仍交付 32G）——预检固定只读。拒绝码与算法见 [platform-window-preflight.md](platform-window-preflight.md)。（旧 `rebar_fit` 键与 `\tx-rebar-fit-enforce.txt` 已于 2026-12-16 移除；预检固定只读，旧键/旧 marker 无效果。）**非 D0 入口不拒绝 ReBAR（2026-12-17 移除旧门）**：S4 休眠恢复/快速启动交接入口上 pair/Stage B 必须照常重放同一 BAR 配置——Z170-A 实测休眠前后 BAR 配置必须一致才能开机，旧 2026-12-10 的 PMCSR 非 D0 `REBAR: REFUSED ... state=Dx` 零写门已移除（`rebar = scan` 同理不再提前拒绝）。若同时启用 `rebar_then_tx`，解锁事务自己的 `pm_preflight` 仍按原逻辑请求并读回 D0。**D#324 2026-12-07 现场**：低基址（`0x50000000`）下 `8/9`/`8/6` 安全不挂但设备管理器 Code 43（4G 以下空间不足，Windows 不搬）；BIOS 隐藏项 `Above 4GB MMIO BIOS assignment`（独立于 `Above 4G Decoding`）开启后 BAR1 到 `0x6000000000`，`11/9` 正常工作并由 Windows arbiter 扩到 32G（size_idx 15）；`15/9` 仍交棒失败——**EFI 侧 target 别直接设 15**，用 2G target + 广告 9（9+6=idx15）让 OS 接球 |
| `rebar_force` | 布尔（裸键/`true`） | `tx-rebar-force.txt` | **总强制诊断臂（2026-12-16 语义澄清）**：无视所有 rebar 风险判据，强制走 Stage A 的**纯 XVE pair 写**（`0x88610` advertise + `0x88bc0` select，ECAM 路由同理）——跳过 Stage B 放置/扩窗（不搬 BAR/不写桥窗口，直接在当前 BAR1 配置上写 pair）、跳过 `floor==0` 与 supported-mask 护栏（pair 字段本身的 5-bit `size_idx <= 31` 合法性检查仍生效，超域零写拒绝）；日志打印 `REBAR: FORCE`。**仅用于隔离判据/抢救诊断**：可能挂死，挂了完全断电、不在同会话重试。无 `rebar` 臂时无效。**注意**：`rebar_fit` 已移除（2026-12-16）——fit 检测（`PLATFORM-*` 预检）固定常开只读，不是控制项；`rebar_force` 不改预检输出，只负责无视风险强制写 |
| `rebar_route` | `xve_pair`（默认）/ `cya_cfg` / `config` / `sec2_cfg` / `auto`；兼容别名 `mmio`→`xve_pair`、`ecam`→旧 ECAM-direct pair | `tx-rebar-ecam.txt` | **激活寄存器路线选择（2026-12-26）**：`xve_pair` = 现有 XVE 页 pair（`0x88610` advertise + `0x88bc0` select）；`cya_cfg` = Cyridd/cmpunlocker 激活路线（保留旧名；实测 CYA 在 1f07 上是主机写无效的 key 寄存器，故**不写 CYA**；**本质写的是 CFG**）：读 `CYA 0x88724` 仅记录；**CFG selector 从右侧 advertise 字段推导**：top size_idx = advertise + 6，CFG `0x88dcc=(stock&~0xf)|0x80000000|((advertise+6)-6)`（即 selector = advertise，4-bit 域 1..=15；`advertise=0` 表示不写 CFG，镜像 `0=该侧不写`）→ 写后读回 → 读 CAP 掩码 guard → 写 `CTL 0x88bc0` 左侧 select `size_idx` 并读回（`select=0` 表示不写 CTL；两侧皆 0 零写拒绝）。**不做 SKU 门控**（仅 40 系/AD10x 例外：默认载荷不写 CYA/CFG 且 Ada 主机 CYA/CFG 写被忽略，loader 对 40 系 `cya_cfg` 在零写阶段直接拒绝、要求 `xve_pair`）：其余卡都尝试，靠写后读回判定；**硬判据是 CFG enable/selector 读回、CAP 掩码包含目标档、CTL size_idx 读回**（1f07 实测：CYA 写 0x30 读回仍 0x08，但 CFG 写 0x80000007 读回 OK、CAP 0x1c00→0x3fc00、CTL 0x801→0xd01，整链成功；`rebar = 14/8` 实测同样解锁到 16 GiB BAR1：CFG `0x80000008`、CAP `0x7fc00`、CTL `0xe01`，右侧 advertise=8 → top size_idx 14 = 16 GiB 吻合；非对称如 `11/9`：selector=9（广告到 32 GiB）、CTL select=11（当前 2 GiB））；这些失败时按逆序恢复（CTL→CFG）并验证，恢复验证失败停机不链载。`cya_cfg` 只用 XVE MMIO 页（不能与 `ecam` 组合；`0x88610` advertise 字段不写，CFG selector 4-bit 域 1..=15，select size_idx 6..=21）。`\tx-rebar-ecam.txt` 仍等价旧 ECAM-direct pair。 **2027-01-01 增补**：`config` = Turing 专用 PCIe config-space 路线（PciIo 扩展配置优先、严格校验 ECAM 回退；写 config `0x610/0xbbc/0xbc0`，不碰 BAR0 XVE 页、不 SBR；写后读回 + 基地 marker 复验，失败恢复 config；oversized BAR1 远端仅做页表 identity+writable 检查，不写超出 VRAM 的远端）；`sec2_cfg` = Ada SEC2 CYA/CFG 显式后端占位（本构建零写拒绝，需钉 SHA-256 的 falcgen `--gate bar1` payload 与硬件门控）；`xve_pair`/`cya_cfg`/legacy `ecam` 仍要求 SBR；Ampere `rebar_cap` + active pair 自动延后到 POST-FLR cap 扩档后再写 pair（要求 `xve_pair` + `rebar_then_tx`）。 **2027-01-02 `auto` 已实现**：家族过滤候选 — Turing `config→xve_pair→cya_cfg`、Ampere `xve_pair→cya_cfg`（`rebar_cap` 存在时仅 `xve_pair`）、Ada 默认载荷仅 `xve_pair`、未知家族仅 `xve_pair`；legacy `ecam`/`sec2_cfg` 永不自动选择。`config` 候选在 claim/SBR 前做只读探测（`ConfigAccess::open` + 读 `0x14/0x18/0x610/0xbbc/0xbc0` 且非全 1/空 mask），失败=零写跳过下一候选；探测通过选定 `config` 后复位策略固定为不 SBR，运行时拒绝按既有恢复/回滚/交棒路径结束，不再切 SBR 路线。`xve_pair→cya_cfg` 仅在同一次 claim/SBR、同一 Stage B 已保存事务的 pair 回调内，且上一路线失败并已读回验证恢复 baseline 后回退（不重复 SBR/Stage B，最多各一次；恢复验证失败停机）；Stage B 几何拒绝不换路线；`rebar_force` 只强制选中路线、不回退。 |
| `rebar_realloc` | `shift-only` / `best-effort` / `best-effort-with-reclaim` / `auto` | **无 marker（刻意 ini-only）** | **Stage B 重分配策略（2026-12-16 取代旧 `rebar_place` / `rebar_expand` 键；旧键=INI-REFUSED）**：`shift-only` = 只在 live 父窗口内 InPlace/Move 找对齐洞（仅写 BAR1 配置，零桥写；ceiling 禁用，放不下/无洞零写拒绝；与 `rebar_place_at` 冲突）；`best-effort` = 单一自动梯：一次只读规划按最小侵入选 **InPlace**（仅写 pair）→ **Move**（只写 BAR1 配置，零桥写）→ **Expand**（允许**改写父根口 prefetch 窗口寄存器** `0x24`/`0x26`/`0x28`/`0x2c`，disable-first 写序，把窗口扩到容纳目标孔径）。**需求口径**：规划/见证/InPlace/Move/Expand 均按 **OS demand = max(select, advertise-top)**（`advertise field n -> top size_idx n+6`；`11/9` demand=32 GiB、`11/5`=2 GiB、`13/7`=8 GiB、`15/9`=32 GiB），不是只按 select；#335 的 2.75 GiB 窗口对 `11/9` 无足够 ceiling 即零写拒绝。ceiling 优先采用 **DXE GCD 空闲 MMIO descriptor**（只读 `EFI_DXE_SERVICES.GetMemorySpaceDescriptor()`，与 evaluated `_CRS` 池或 pin 基址求交，日志 `REBAR-PLACE: GCD free MMIO ... (confidence High, source ...)`；放不下时回退下列已校验来源），并采信 **prefetchable** EFI root-bridge 描述符 / **只读 AML 求值**得到并通过 shape/RAM/OSYS 校验的 `_CRS` 池（2026-12-16 起 `acpi_crs_core` 可求值根桥 `_CRS` Method，支持 NVS `M64B/M64L` 字段与 Windows `OSYS=0x07DF` 覆盖，失败才回退静态模板，静态回退上限 Medium/log-only 且不入 Stage B；evaluated 池 prefetchable=High，non-prefetchable=Medium，两者都作为自动 ceiling 候选）；这些来源都是上界而非容量承诺（EFI 描述符是已分配值；GCD 是优先 High 判据而非硬边界，放不下时回退 validated `_CRS`/legacy ceiling 重新规划，两者都放不下才零写拒绝；InPlace 不要求 GCD free，仍可能保守欠扩；GCD 只到 191.5 GiB 而 `_CRS` 上界 192 GiB 的 Z170-A 差别即为例），都读不到即 fail-closed 拒绝（退回 move 档/按 demand 拒绝）。舞步（暂存 GPU/BAR1/桥 cmd+PF/每个被迁 sibling 的 cmd+BAR→GPU 与额外 sibling 函数清 MEM|BME→关桥 MSE→disable-first 写窗→写 BAR1 先高后低→逐项读回→复 decode；任一失败全量回滚并验证，回滚验证失败**停机不进 Windows**）在 **SBR 后、XVE pair 前**执行——pair 读到的已是新基址，尺寸选择写永远不会制造越窗解码（#335 `9/7+` 硬死锁形状就此消除）。**舞步前守卫**：32 位 sibling BAR 目标基址 >4G、跨链拓扑/根口校验失败（含单级链）、BAR bookkeeping walk 与活体配置类型位交叉校验失败、活体窗口与规划快照不一致，均零写拒绝。**pair 在 placement 保存的同一事务作用域内执行**：witness/pair/mask 失败回滚同一保存事务并逐项读回验证（验证失败停机），`Outcome::RolledBack`；写入前拒绝才是零写 `Refused`。多级桥链（PCIe 交换机）现支持 InPlace/Move/逐级 Expand：Expand 逐级扩窗并保留各层 peer 桥窗口/占用，内层 sibling BAR 随迁；事务保存/写/读回/回滚覆盖整条链（拓扑不合法或链顶非根口零写拒绝）。多级链仅经 host/sim 测试（`sim/tests/rebar_chain.rs`），真机待测。拒绝 = 整臂零 XVE 写。无 `rebar` 臂时无效。算法与现场数据见 [platform-window-preflight.md](platform-window-preflight.md) §8；**`best-effort-with-reclaim`（2027-01-01 实验档）**：在 `best-effort` 的全部梯子（含 GCD 回退）仍无合法放置时，对**非目标链的 sibling root port**（bridge/root port，PF window）做最小缩窗回收——只按该桥 subtree 内 EFI 可见的 endpoint memory BAR 与子桥 PF window 计算 1 MiB 粒度最小覆盖窗（无下游资源则禁用该 PF window），不碰 iGPU 或其他 endpoint BAR（#446 的 128 GiB iGPU BAR2 是 endpoint BAR，不在回收范围）；任何下游资源跨出旧窗/异常拓扑直接拒绝该候选。缩窗写入与目标链扩窗、兄弟 BAR 迁移在同一个 Stage B 事务：保存 cmd/PF→关桥 MSE→disable-first 写新窗→读回→恢复 cmd；witness/pair 失败时整单回滚并读回验证（回滚验证失败停机）。与 `rebar_place_at` 兼容，仍与 `shift-only` 互斥。 **2027-01-02 `auto` 已实现**：先执行完整 `best-effort` 只读规划（InPlace→Move→Expand，含 GCD→validated ceiling 回退）；仅当规划无合法放置（尚未写任何寄存器）时在同一只读规划阶段升级到 `best-effort-with-reclaim`（sibling root port PF 窗缩窗后重规划）；一旦进入 Stage B 写舞步，失败仍走整单读回验证回滚/停机，不在同一次引导重试另一档。`auto` 不包含 `shift-only`（其仅作 legacy/manual 保留）；无 `rebar_realloc` 键仍不启用 Stage B。 |
| `rebar_place_at` | `<base>/<len>` 或 `<bdf>=<base>/<len>` 映射（**每侧为字节数**：`0x<hex>` 或人类可读 `<十进制>GB` / `<十进制>MB`，二进单位 1GB=2^30、1MB=2^20；非零不溢出）。例：`128GB/64GB` = `0x2000000000/0x1000000000` = base 128 GiB / len 64 GiB → ceiling `[0x2000000000, 0x2fffffffff]`；不是目标 BAR1 基址也不是孔径大小。多卡映射语法同 `rebar`：`rebar_place_at = 01:00.0=128GB/64GB, 02:00.0=0x3000000000/0x1000000000`（可逗号或多行；可另加一个不带 BDF 的默认 ceiling；`bdf=0/0` 表示该卡不钉 ceiling；按 PciIo 枚举 BDF 匹配，不受 TX 解锁代际限制，不能跑 TX 的 GPU 仍可作为 ReBAR 目标）。**不要求 2^n**：任意合法 base/len 范围均可，planner 在其中找 size 对齐洞并按 1MiB 粒度外舍窗口；放不下则零写拒绝 | **无 marker（刻意 ini-only）** | 操作者**钉死的 host 解码池**（扩窗 ceiling）：EFI 读不到容量而现场已证时的手工通道——只钉该机系统内实测过的 64-bit MMIO 池（见下方“别照抄”说明；Z170-A 实测 64G @ `0x2000000000`，故可写 `128GB/64GB` 或 `0x2000000000/0x1000000000`）。每卡可独立钉 ceiling（`01:00.0=...`），未列出的卡用默认 ceiling（若有）或自动 ceiling；`bdf=0/0` 显式覆盖为无 pin。有任意 pin 时隐含单一 Stage B 档（与 `rebar_realloc = shift-only` 冲突）；实际只把窗口扩到覆盖目标孔径 + 被迁兄弟 BAR 所需（本例 32G 孔径 → 窗口 `[0x2000000000, 0x28020fffff]`）。**钉硬件不解码的窗口 = BAR1 进黑洞**（配置读回仍会全绿——读写走 BAR0——失败只在 Windows 枚举时表现为 Code 12/43/A5/黑屏，CSMWrap 先例）。**实测反例（2026-12-16）**：Z170-A 上 `96GB/64GB` 通过全部解析/规划/配置读回，但 base 96 GiB 落在主机高 MMIO 解码池起点 128 GiB 之下（未解码空洞）；`rebar_gop` 在 `connect_controller` 绑 console 到 GOP 子句柄时首次访问 BAR1/framebuffer 即硬挂死（背光亮、CAD 无效）——[证据](evidence/rebar-place-96g-hang-1216/README.md)。**“不要求 2^n”只表示地址格式/对齐允许，不表示任意地址可放**：ceiling 的 base/len 必须完整落在该机实测解码池内，pin 从解码池起点开始（planner 取 ceiling 内最低对齐空洞；把池外低地址包进 ceiling 会选中黑洞）。**`_CRS` 交叉校验（2026-12-16 修复）**：若只读求值的 `_CRS` 产出 shape-valid 64-bit memory 声明窗口（prefetchable 或 non-prefetchable 均算，如 Z170-A 求值出 `64G@128G`），pin 必须完整落在其中之一，否则舞步前零写拒绝（`96GB/64GB` 形状被挡住）；求值成功但完全没有 declared 64-bit 窗口时仅打印 UNVERIFIED WARNING；自动 ceiling 现同时接受经 shape/RAM/OSYS 校验的 Medium non-prefetchable `_CRS` 池，declared 窗口始终用于 pin 反证。拒绝/回滚纪律同 `rebar_realloc = best-effort` |
| `acpi_patch` | `scan` / `patch` / `all` / `ALL` / `D3` / `d3` / `GC6` / `gc6`（仅接受这些精确拼写，其他混合大小写拒绝；旧 `auto` 已移除并拒收） | `tx-acpi-patch.txt`（**门控不替代**——文件仍是描述符载体，键只钉档位；`all`/`D3`/`GC6` 档可用仅含对应 `mode` 行的空描述符文件开启） | 键与文件在臂点语义合并：**无 `acpi_patch` 键且无 `\tx-acpi-patch.txt` 文件 = 整臂惰性直接返回，不扫描、不做 ACPI dump、不创建 `\acpi\` 目录或任何 dump 文件**；`scan`+无文件=只读档照跑（扫描不需要内容；扫描同时把原始 DSDT/SSDT + 关键词索引转储到 `\acpi\`，仍在 CONFIRM 通过后执行）；`patch`+无文件=拒（写档需要描述符）；`all`+无文件=描述符-free 全靶写档（强 `_ADR` 锚 → classify 规则 a/b/c 全靶）；`D3`+无文件=消融档，只打 D3/断轨靶（rule-a `PowerResource._OFF` + rule-b 断轨助手，跳过 rule-c `GC6I`）；`GC6`+无文件=消融档，只打 GC6 靶（rule-c `GC6I`，跳过 rule-a/b）；三档默认**整方法 `Return(0)+NoOp`**（`acpi_patch_method = full_nop`），可选 `arm_seg` 分支调用边手术或 `guard`（L2 公开靶门 + 显式路径私有 helper 重定向；旧值 `arm_seg+pr3` 兼容映射到 `guard`）；均强 `_ADR` 锚 only、全表先验后写、读回/回滚；键档位与文件 `mode` 行不一致=拒（零表写零 GPU 写，`ACPI-PATCH: INI-REFUSED` 日志行）。刻意**不进** marker 冲突表——与归并族不同，键和文件合法共存（`acpi_patch = patch` + 描述符文件；`acpi_patch = all` + `mode all` 空描述符文件）。`acpi_patch_method`/`arm_seg` 与 `scan`/`patch` 同设时解析告警并忽略（它们只作用于描述符-free 档） |
| `acpi_patch_method` | `full_nop`（默认）/ `arm_seg` / `arm_seg:<SEG>[,<SEG>...]` / `guard`（旧值 `arm_seg+pr3` 为兼容别名） | 无 marker（ini-only） | 仅作用于描述符-free 的 `all` / `D3` / `GC6` 写档（`scan`/`patch` 同设时告警并忽略）。`full_nop` = 既有整方法 `Return(0)+NoOp` 基线。`arm_seg` = L1 调用边手术：保留断轨原语方法体，只把目标方法的独立零参调用语句等长换成 NoOp；裸 `arm_seg` 自动从强 `_ADR` 锚下 `_EJ0`..`_EJ9` 显式闭包推导并保留 explicit 边，其余调用边作 ambient 裁掉；`arm_seg:<list>` 或独立 `arm_seg = <list>` 固定调用者 NameSeg 列表（每个条目必须命中至少一个靶调用点）。`guard` = L2 公开体门 + 静态 explicit 允许路径：所有分类靶公开方法体等长改为 `Return(0)+NoOp`，`_PR0.._PR3`/`_ON` 保持原厂不动（不再清 `_PRx`，避免 rc4 的 GPU 掉总线）；GPU 强锚 `_EJ*` 显式闭包内到达选中靶路径上的非根方法（靶及共享中间方法）会在 XSDT 最后一张 SSDT 的 ACPI reclaim 副本中生成同 scope 私有 helper（原方法体逐字节复制，内部调用改指其它 helper）；**非根原方法体不改**，只把显式根的调用点末段 NameSeg 改名（支持独立零参、表达式、带参调用），ambient 调用者与共享中间方法的 ambient 路径仍落到公开 no-op。需要 helper 时复制 host SSDT、更新长度/校验和并同长改 XSDT 条目后读回，失败按逆序回滚原位表和 XSDT；无 `_EJ*` 根退化为 full_nop 等价并告警；无 XSDT/SSDT、目标本身为 `_EJ*` 根、解析/名称碰撞/超 cap 等 fail-closed 零写。旧值 `arm_seg+pr3` 兼容映射到 `guard`（L1.5 `_PRx` 清空路线已因 rc3 回锁、rc4 GPU 消失撤销）；`arm_seg+pr3:<list>`、`guard:<list>` 与 `guard`+独立 `arm_seg` 均拒收。`arm_seg`/`guard` 仍只覆盖可规划路径，不解决共享状态副作用；`arm_seg` 对 rule-a/rule-c 隐式入口保留 `IMPLICIT ENTRY` WARNING，`guard` 以公开体门覆盖隐式入口。仍遵守强锚、先验后写、读回/回滚、仅 CONFIRM 后执行 |
| `arm_seg` | 逗号分隔 4 字符 NameSeg 列表（如 `_PS3,VDOF,NVJT`；每项首字符 `A-Z`/`_`，其余 `A-Z`/`0-9`/`_`） | 无 marker（ini-only） | `acpi_patch_method` 的独立列表键（等价于内联 `arm_seg:<列表>`；仅适用于 `arm_seg`，与 `full_nop`/`guard`/旧 `arm_seg+pr3` 同设 = 拒）。未写 `acpi_patch_method` 时隐含 `arm_seg` 档；空项/重复/非法 NameSeg = 拒；裸 `arm_seg` 或缺值 = 拒；`acpi_patch_method`/`arm_seg` 重复行由 parser 以 `DuplicateKey`（真实行号）拒绝 |
| `wpr` | `small` / `big` | `tx-small-wpr.txt`、`tx-big-wpr.txt` | ini 严格（枚举两值；与本表两 marker 任一同设 = 拒）。**语义（2026-11-30 起）**：small-WPR（960 KiB heap，Cyridd 40HX 配方）是 **Turing 默认**——attempt8 legacy 系统内接受（`GSP Firmware=N/A`，TU106 台架）；attempt7 的 GSP-ON 仅 loader 交棒级证据（无系统内 ssdiag，2026-12-02 勘误）。**2026-12-02：small-WPR×GSP 首次系统内测试（六写 stocktail 载荷）拒收；同日 B 轮同栈换 field-proven 10 写 pivot 载荷 → 接受，几何排除，拒收变量=六写载荷终端（首要嫌疑=跳过 `0xD27` PRI 清理）；B' 轮（pivot-6w-nofill `f7cd0778`）系统内绿，写集/`0xD27` 终端均被接受；B''-stackpivot 单变量轮 2026-12-03 系统内绿（`six-stackpivot`，FF38 派发不变 + 完整 `0xD27` 清理）——H2 定谳；small-WPR 可用于 GSP，六写用 `--gate six`（=stackpivot），stocktail 终端勿用**；`wpr = big` / `\tx-big-wpr.txt` 恢复 driver-exact 大堆（TU11x 判别或回归对照用）；`wpr = small` / `\tx-small-wpr.txt` 在 GA/AD 上强制小堆（无实证，实验臂）。两 marker 同时在盘 = 拒跑（loader init 二义检查，ini 机制之外） |
| `tpc_unlock` | `all-off`（裸键/空值等价）/ `all-off-def`（别名 `all-off+def`、`all`）/ 显式位置列表（如 `GPC1.TPC4,GPC2.TPC0`，可与自动模式逗号混写） | `\tx-tpc-unlock.txt`（空文件 = `all-off`） | **20 系全系 TPC fuse-shadow 解锁（2026-12-25）**：`all-off` 只解锁 `STATUS_OPT_TPC_GPC` 置位且 `DEFECTIVE`/`DISABLE_CP` 为 0 的主动屏蔽位（黄 `[OFF]`），保护缺陷位（红 `[DEF]`）；`all-off-def`/`all-off+def`/`all` **连同 DEF 一起解锁（明确有风险，显式允许）**。显式 `GPCx.TPCy` 解锁该位置（清 `OPT_TPC_GPCx_DISABLE`/`CTRL_OPT_TPC_GPCx`/`OPT_TPC_GPCx_DEFECTIVE`/`OPT_TPC_GPCx_DISABLE_CP` 对应位，含 DEF 位置）。**无 PCI ID / 型号 gate**：按 `PMC_BOOT_0` 芯片 ID 选 TU102/TU104/TU106/TU116/TU117 几何，直接读活体寄存器；要求 `--features tx`；**TU10x（RTX 20）** 使用 20 系 8 门 `all-gates` 金标 payload（`v67-tu10x-four-plm.bin`，SHA-256 `91065d95…`，12 写、8 扇 PLM 门全开；制盘默认即 `all-gates`，`-Tu10xPayload ss`/`--tu10x-payload ss` 的历史 2 写金标不带门，若与 TPC 阶段同用，loader 会仅禁用可选的 TPC 阶段（零 TPC MMIO 写）并用旧金标继续基础 SS 解锁）；**TU11x（GTX 16 / CMP 30HX）** 使用标准四门金标（`v67-tu11x-four-plm.bin`，只消耗 `DEBUGCTRL_PLM`/`FLOORSWEEP_PLM` 两门做 TPC，另两门供 Gen3），由 clean post-Gen3 FLR 复核，不是 TU10x `all-gates` 流程。位置语法大小写不敏感：`GPC1.TPC4`、`GPC1/TPC4`、`GPC1:TPC4`、`1.4`、`GPC1,TPC4`、`GPC1 TPC4`；marker 内容支持 `#` 注释。非法 token、模式冲突、越出 die 几何、与 `tpc_lock` 同位冲突、或在非 Turing / 无剩余活动 GPC 时把活 GPC 的 TPC 全关空 = 零写拒绝；Turing 上 `tpc_lock` 造成单/多路活 GPC 全空会自动转两段式 FLR（见 `tpc_lock`）。与旧 `\tx-tpc-probe.txt` 及 `cmp_gen3` 互斥；无变更计划零写返回。Row-0 sense/恢复、读回验证与错误回滚同 `cmp-fuse-shadow.md` §11；绝不写 `FUSE_WDATA`/`CMD_WRITE` |
| `tpc_lock` | 显式位置列表（`GPC1.TPC4,...`；不接受模式，空值/裸键拒绝） | `\tx-tpc-lock.txt` | **TPC 锁回（2026-12-25）**：对选定位置置 `OPT_TPC_GPCx_DISABLE` 与 `CTRL_OPT_TPC_GPCx` 对应位（读回要求 `STATUS` 对应位变 1、活动 TPC 数按预期下降）。与 `tpc_unlock` 同一事务内合并执行：**显式 `tpc_lock` 优先于自动模式**（`tpc_unlock = all-off` + `tpc_lock = GPC1.TPC4` = 自动解锁所有 OFF，但保留 GPC1.TPC4 关闭）；同一位置的显式 unlock token 与 lock token 冲突 = 零写拒绝；Turing 上若计划用 `tpc_lock` 把某活 GPC 的全部 TPC 关空，核心置 `lock_emptied_gpcs` 与 `topology_refresh_pending`，把该 GPC 从期望活动拓扑扣除后走两段式 FLR（TU10x 原厂签名复原→PCIe FLR→post-FLR 拓扑复核→Pass 2；TU11x clean post-Gen3 FLR 后复核；失败 fail-closed 回滚）；非 Turing 或会把所有活动 GPC 都关空仍 `WouldEmptyGpc` 零写拒绝。接受与 `tpc_unlock` 相同的位置语法、同样无 PCI ID gate、payload 要求同 `tpc_unlock`（TU10x 8 门 `all-gates` 12 写、`ss` 旧金标会禁用 TPC 阶段；TU11x 标准四门金标）；legacy marker 空文件拒绝 |
| `gpc_unlock` | 显式整 GPC 列表 `GPCx`，或 `all-off`；`+def`/`:def` 等后缀拒收；空值/裸键拒绝；显式 `GPCx` 与 `all-off` 可混写取并集 | `\tx-gpc-unlock.txt` | **整 GPC 层解锁（正式两段式路径，2026-12-30；GPC/TPC 两层正交）**：`GPCx` 目标必须在 `STATUS_OPT_GPC` 中为关闭态，否则 `InvalidSelection` 零写；`all-off` 在运行时自动选中所有 `STATUS_OPT_GPC` 关闭且 TPC 行不是全 DEF（至少一个健康 `[OFF]` TPC 可恢复）的整行屏蔽 GPC，全 DEF 整行保持关闭。GPC 层只清选中 GPC 的 `OPT_GPC_DISABLE 0x021350`/`OPT_GPC_DISABLE_CP 0x02122c`/`OPT_GPC_DEFECTIVE 0x0215c4`/`CTRL_OPT_GPC 0x02181c` 目标位及该 GPC 的 PES shadow（`OPT_PES_DISABLE 0x021690`/`OPT_PES_DISABLE_CP 0x021694`/`CTRL_OPT_PES_GPCx`，字段宽度按 TPC 几何推导：4 TPC/GPC=2 PES，6 TPC/GPC=3 PES；保留 DEF/CP）；**不写任何 TPC shadow**。TPC 层在其后独立解析：`tpc_unlock`/`tpc_lock` 只对活动 GPC 和本层解析出的 GPC target mask 生效，显式 TPC 位置只能在已选中整 GPC 内选择（否则 `InvalidSelection` 零写）。**全部 OFF 真正解锁的标准配对**：`gpc_unlock = all-off` + `tpc_unlock = all-off`（等价显式 `gpc_unlock = GPCx` + `tpc_unlock = all-off`）；只给 `gpc_unlock` 不给 TPC 层时目标 GPC 零活 TPC → `GpcWithoutTpc` 回滚。每个实际解析出非空 GPC target mask 的 Turing `gpc_unlock` 恒置 `topology_refresh_pending`：TU10x 走原厂签名复原 → PCIe FLR → post-FLR 复核 `EN_SW/STAT_GPC/OPT/CP/DEF/CTRL/STATUS_TPC/PES/GR_TOPO/RING_ENUM_GPC` + 最后活动 GPC `GR_GPC_UNIT`（接受 `0xbadf1200`，拒绝 `0xbadf2025`；跨失配不读）→ Pass 2（BME、FWSEC、Booter/V67、verify、SS0/SS1、原厂签名复原）→ ReBAR 寄存器回写（CFG/CTL 或 XVE advertise/select，不重跑 ReBAR 流程）/ Quadro 重放；TU11x 标准 clean post-Gen3 FLR 后复核，无需 Pass 2。复核/Pass 2 失败恢复全部 pre-edit GPC/PES/TPC shadow + 纠正 FLR 并返回失败。无需新 payload：TU10x 8 门 `all-gates` 12 写金标，TU11x 四门金标；绝不写 `FUSE_WDATA`/`CMD_WRITE` |
| `ring_enum` | 命名 token 序列（最多 4 步）：`gpc3`/`gpc`（CMD3 `ENUMERATE_STATIONS` + BC_GRP_GPC，值 `0x43`）、`gpc3_notag`（`0x243`）、`all3`/`all`（`0x03`）、`start4`/`all4`/`start`（CMD4 `ENUMERATE_AND_START_RING`，`0x04`）、`gpc5`/`gpc_notag_start`（CMD5 + GPC，`0x45`）、`all5`（`0x05`）；空值/裸键/未知 token/重复 token 拒绝 | `\tx-ring-enum.txt` | **门控 PRI-ring 重枚举实验臂（2026-12-25）**：仅 Turing 且必须同时配置 `gpc_unlock`，否则 `RingUnsupported` 零写拒绝。在 GPC 影子编辑与 STATUS/活动数验证完成后执行：先轮询 `GR_TOPO 0x409604` / `RING_ENUM_GPC 0x120078` 是否已自动达到预期活动 GPC 数，达到则跳过所有命令（`ring_skipped_already`）；未达到则逐步写 `RING_COMMAND 0x12004c`，每步有界轮询 CMD bits[5:0] 自清（300×100µs），读回 START_RESULTS/INTR0/INTR1/枚举计数，并在命令完成后写 0 恢复 BC_GRP bits[9:6]；group-selector 读回不符即 `RingRejected`（host/PL0 写被 PLM/权限阻挡的判据），超时 `RingTimeout` 且不写 selector，中断/连通性故障 `RingFault` 且停止后续步骤、不自动 ACK、不重试；最终计数仍不符 `RingCountStale`。每一次命令/结果/PLM/`GPC_RS_MAP` 都进 loader 日志；不写 `FUSE_WDATA`/`CMD_WRITE`，不改 `RING_GLOBAL_CTL` 复位门（需另开 `RING_RESET_PLM 0x1200a0`）。`0x409604` 是 PGRAPH CTXCTL HUB `UNITS`（GPC_COUNT bits[4:0]/ROP_COUNT bits[20:16]），host 写被拒实测见 `docs/evidence/tu106-gen2-policy-probe/round3-clamp.txt`；payload/L3 直写已实测（2026-12-25 T10：14 写 payload 完成、8 门全开，但 `GR_TOPO`/`RING_ENUM_GPC` 读回仍 `0x08040005`/`5`，非权限问题，见 `docs/evidence/tu102-t10-gpc0-topology-1225/`） |
| `devid_swap` | `auto`（仅 CMP 矿卡，按 (设备 ID, die) + 活跃 SM 数 + 可用显存映射：40HX `1f0b` 8 GiB：≥36 活跃 SM → `1f07/1f47`，否则 `1f06/1f46`；30HX `2189` 6 GiB：24 SM → `2182/21c2`（GTX 1660 Ti），22 SM → `21c4/2204`（GTX 1660 SUPER）；50HX `1e09` 10 GiB：≥68 SM（如 70/72 SM 两段式解锁）→ `1e07/1e47`（RTX 2080 Ti Rev. A），stock 56 SM 拒绝）/ 显式 `0xXXXX`（`DEVIDB = A + 0x40`）或 `0xXXXX/0xYYYY`（逐字双 ID，研究用）；裸键/空值 = `auto` | `\tx-devid-swap.txt`（空文件 = `auto`） | **可选易失 PCI Device ID 交换（2026-01-01）**：仅限 Turing（TU10x 20 系/CMP 40HX `1f0b`/CMP 50HX `1e09`；TU11x 16 系/CMP 30HX `2189`），默认 OFF；非 Turing 卡（GA10x/Ada）零写拒绝；`auto` 仅对 CMP 40HX/30HX/50HX 的精确 (device ID, die) 组合开放，并按 `STATUS_OPT_TPC_GPC` 活跃 SM 数 + 可用显存（`FB_SIZE_MIB` 可读时优先，Turing 上通常 PLM 锁定则回退 `LOCAL_MEMORY_RANGE` 解码）选择目标：30HX 要求 6 GiB 且 22/24 SM，50HX 要求 10 GiB 且 ≥68 SM（stock 56 SM 拒绝，不冒充 2080 Ti；10 GiB 选最接近的消费级 TU102 11 GiB 2080 Ti，不选 24 GiB Titan RTX），其他卡（含零售 16/20 系）必须显式目标，否则事务前零写拒绝；30HX/50HX 若显存或开核数不符，在 Row-0/1 sense 后恢复非 DEVID 影子与 `EN_SW` 并失败退出，不写 DEVID 影子。30HX 22 SM 目标 `21c4` 的 `DEVIDB=A+0x40=2204` 与 RTX 3090 同数值，但硬件 `STRAP_DEVID_SEL` 保持原选择（`DEVIDA`），对外 `NV_XVE_ID`/config 0x00 只读回 `21c4` 并由 core 强校验。40HX 映射有上游实机验证；30HX/50HX 映射为按 SM/显存匹配的候选，仍需首次实机读回与驱动验证。原理：`OPT_PCIE_DEVIDA 0x0214d8` / `OPT_PCIE_DEVIDB 0x02156c` / `OPT_DEVID_SW_OVR_DIS 0x021584` 属 fuse-shadow 窗口，必须 Row-0/1 re-sense 清 `DISABLE_SW_OVERRIDE` 后置 `EN_SW_OVERRIDE=1` 才能写；写 `OVR_DIS=0` → DEVIDA → DEVIDB（+50µs），读回三影子 + `NV_XVE_ID 0x088000` + PCI config `0x00` 验证，要求 `OVR_DIS=0`（若保持 1 改 ID，NVIDIA RM 会 `0x31:0x40:3071` 失败）。不改 `NV_XVE_REV_ID`/class（CMP 仍 3D controller），不写 `FUSE_WDATA`/不发 `CMD_WRITE`/不写 PLM 门/不烧 OTP；易失，断电恢复原 ID。失败时自动恢复三影子（先写 0 再写回 A/B 与原 `OVR_DIS`）并读回；TU11x 还要求其 clean post-Gen3 FLR 后影子/`EN_SW`/ID/config 读回一致，失配则尝试恢复原影子并失败退出；TU10x 默认无 FLR 交棒，`\tx-force-flr.txt` 控制臂也会做 post-FLR 读回。需要带 `DEBUGCTRL_PLM` 的 payload（TU10x 用 all-gates 12 写金标，历史 `ss` 2 写金标会在事务前零写拒绝；TU11x 四门金标；`cmp_gen3` 六写 payload 也可）；与 `tpc_unlock`/`tpc_lock`/`gpc_unlock`/`cmp_gen3` 阶段兼容（在已有 fuse-shadow 阶段之后运行；`tpc_edit` 与 `cmp_gen3` 的既有互斥关系不变，按同卡 payload 门控选择）。换 ID 后原 `1f0b`/`2189`/`1e09` 驱动不再匹配，需 DDU 后安装目标 ID 的官方驱动 |
| `ecc` | `sram` / `full` / `off` / `stock` | 无 marker（ini-only） | **Ampere GA10x / Ada AD10x 可选 ECC 覆写（2026-12-30 实验，默认 OFF；2027-01-02 起 40 系可用）**：要求 payload 已开 `FEAT_PLM_0 0x823800=0xffffffff`——GA10x 用默认 44 写 PLM-only all-AON 金标（SHA `632b6828…`；历史 1 写金标不含）；AD10x（RTX 40）由默认 6 写 `v67-ad102-four-plm.bin`（SHA `703f922c…`）直接打开；PLM 未开时自动零写跳过；主开关 `OPT_FEATURE_FUSES_OVERRIDE_DISABLE 0x8203f0` 非 0 时零写跳过。`sram` 写 `0x82380c=0x00989999` / `0x823810=0x00fffeff` / `0x82382c=0x0000000f`（17 个 SRAM ECC 位；排除 GA102/GA104M 实测 P0 锁频位 pair4 `R0[b25]`，无显存/带宽损失）；`full` 写 `0x82380c=0x00999999`（DRAM ECC 位）→ 1/16 带内 GDDR6/GDDR6X ECC（12 GiB→11.25 GiB、8 GiB→7.5 GiB），只在 POST-FLR、GFW DevInit 前 `LMR==0` 窗口武装（`GFW_BOOT=0x101`），错过窗口会因 `LMR/FBHUB/FBPA_CS` 不一致触发驱动 `kbusVerifyBar2_GM107: L2 evict failed`；`off`/`stock` 等价不设。写后逐位读回，不匹配恢复原值；仅易失（FLR/断电回 stock）。Turing 无 0x8238xx 簇直接忽略；GA102/GA104M 已实测，其它 GA10x die 未逐卡验证（`0x823810` pair 映射可能不同，先跑 `tools/bisect_ecc1_p0.py`）；**Ada 40 系已放开 `sram`/`full`（默认 6 写金标已含 FEAT_PLM_0；掩码与 GA10x 相同，Ada stock 为 `0x00aaaaaa`/`0x0a`；尚未硅上验证，若 P0 锁频同样用 pair 二分；`full` 的 pre-DevInit 窗口与 1/16 显存损失仍需逐卡确认）** |
| `rebar_cap` | `off` / `false` / `0`；`1..=15` selector；或 2^n 尺寸 `128MB..=2048GB`（如 `32GB`、`256GB`） | 无 marker（ini-only） | **Ampere GA10x POST-FLR ReBAR 能力顶档扩容（2026-12-30 实验，默认 OFF）**：需 GA10x 默认 44 写 PLM-only all-AON 金标（SHA `632b6828…`）开 `XVE_ED0_PLM 0x088ed0=0xffffffff`（历史 1 写金标不含，自动零写跳过）；写 `XVE_CFG_DCC 0x088dcc`（bit31 EN + `[3:0]` selector），读回校验 `REBAR_CAP 0x088bbc` 覆盖目标档，不匹配恢复原值。GA102 实测 16 GiB (`0x0007fc00`)→256 GiB (`0x007ffc00`)，32 GiB boot 未测；Ada 6 写默认载荷无法开 `0x88ed0`，**Ada 暂缓**；Turing 无此 PLM **2027-01-01 增补**：失配恢复改为读回验证，恢复验证失败停机不链载；Ampere 上同时配置 active ReBAR pair 时，pair 自动延后到交易尾（FLR → POST-FLR REBAR_CAP 扩档 → Stage B → XVE pair；要求 `xve_pair` + `rebar_then_tx`）。 |
| `acpi_widen` | `auto`（缺省）/ `<base>/<len>` / `0/0` | 无 marker（ini-only） | **Stage C 运行时 `_CRS` 扩窗（tx-only，确认门；缺省 auto，仅 active ReBAR/探针条件成立时动作）**：详见 [platform-window-preflight.md](platform-window-preflight.md) §9；Z170-A + TU106 手动/auto 已读回验证；多 GPU、AMD、页表 direct 映射未实机验证 |
| `acpi_widen_map` | `off`（默认）/ `direct` | 无 marker（ini-only） | **Stage C #495 页表映射臂（tx-only，显式 opt-in）**：`off` 保持既有 fail-closed（采样窗非 identity+writable 即零写拒绝）；`direct` 在 route/占用/MTRR/SSDT staging 全部预检通过后，先尝试 `EFI_CPU_ARCH_PROTOCOL.SetMemoryAttributes` 并全窗重 walk，仍缺失则直接安装 4 级 identity+writable PTE（2 MiB 内叶 + 4 KiB 边叶，拆分 1 GiB/2 MiB 大页保留 U/S/NX/PAT，boot-services 页分配，BSP CR3 reload + EFI_MP_SERVICES 全 AP TLB shootdown，全窗逐叶校验），失败完整回滚并验证；CR0.PG/PAE、CR4.LA57、SME/SEV/TDX fail-closed；映射页交棒前保留；未实机验证 |
| `acpi_wake` | `off`（默认）/ `auto` | 无 marker（ini-only） | **实验性 ACPI S3 唤醒恢复表（tx-only，显式 opt-in）**：`auto` 仅对本 boot 已写入并读回验证的 Turing 桌面 ReBAR pair，在 TX/ACPI-PATCH 后、chain-load 前经 `EFI_ACPI_TABLE_PROTOCOL` 安装内存内 SSDT；`_PS0` 经 ECAM SystemMemory OperationRegion 重放 `0x610`/`0xbc0`（`RSIZ` capability 位校验后才选尺寸）。fail-closed：Turing 桌面 FACP profile、精确 slot `_ADR`/现有 GPU 节点无电源冲突或新增 `Device(SRBR)`、ECAM `<4 GiB`、live pair 复核、表安装读回/失败回滚；不恢复 V67/PLM/TPC/SS 解锁状态，不适用于 S4/冷启动（仍走加载器重放）；**未实机验证**，详见 [acpi-wake.md](acpi-wake.md) |
| `sriov` | 裸键/`true`/`on`=仅显露；`false`/`off`=关；`1..=16`=同时设 VF 数 | 无 marker（ini-only） | **Ampere GA10x / Ada AD10x POST-FLR SR-IOV/ARI 能力显露 + TotalVFs（2026-12-30 实验，默认 OFF；2027-01-02 起 40 系可用）**：需默认金标开 `XVE_D4_PLM 0x088fec`（清 `XVE_71C 0x08871c` bit0，`REBAR_HDR 0x088bb0`→`0xbcc`）与（设 VF 数时）`XVE_D0_PLM 0x088fe8`（写 `XVE_CE4 0x088ce4=N`）（GA10x 用默认 44 写 PLM-only all-AON 金标 SHA `632b6828…`；AD10x 用默认 6 写 `v67-ad102-four-plm.bin` SHA `703f922c…`）；校验 `SRIOV_HDR 0x088bcc` ID `0x0010` 与 `SRIOV_VFS 0x088bd8=(N<<16)\|N`，不匹配恢复原值。GA102 实测活 VF `0000:01:00.4`；stock Open-RM 620.85.02 `RMSetSriovMode=1` 在 GA102 有 NULL-deref（vGPU 需社区/闭源栈）。Turing 无 XVE D0/D4 PLM（`0xbadf5040`）；**Ada 40 系已放开（尚未硅上验证）** |

> **ReBAR 三种激活路线对比与 auto 回退设计（2027-01-02）**：`config` / `xve_pair` /
> `cya_cfg` 的访问面、寄存器、SBR/PLM 门控与本质对比表，以及 `rebar_route = auto`
> 与 `rebar_realloc = auto` 的回退语义（含 4090 48G 上 `config` 的适用性判断）见
> [rebar-routes.md](rebar-routes.md)。其中 auto 值已实现（家族解析/只读 `config`
> 探测/同复位域回退/Stage B reclaim 升级）；`config` 路线已实机验证，auto 跨家族
> 回退路径经单测与双构建检查、尚未逐项实机触发。
>
> **TPC-EDIT 失败降级策略（2027-01-01，#554）**：TPC-EDIT 是叠加在基础 SS/Quadro 解锁之上的可选阶段。以下“隔离失败”只禁用 TPC 阶段、不丢基础解锁：配置解析失败/标记不可读/旧 `ss` 金标导致 TPC 不武装；预检参数/几何/模式拒绝（未知 die、`UnlockUnsupported`、`InvalidSelection`、零写 `WdataNonZero` 等）；以及运行期失败但核心回滚已读回验证（`tpc_edit_failure_is_isolated`：目标 shadow 恢复 `target_error_restored=Some(true)`、`EN_SW_OVERRIDE` 安全、无未验证 sense 影子改动、无 PRI ring 命令，如 `VerifyTarget`/`WriteFailed`/`GpcWithoutTpc`/`ResenseBlocked`/零写 `ResenseNoEffect`/Ada payload 未生效等）。loader 跳过 TPC 阶段后继续基础 SS/Quadro 事务、正常 FLR 与交棒。相反，未验证的 shadow restore、`SenseFailed`/`SenseTimeout`/`ProbeRestore`、`EN_SW_OVERRIDE` 不安全、resense 恢复失败、任何 ring 命令（`Ring*`），以及 post-FLR 整 GPC 拓扑复核/Pass 2 失败，仍按致命错误 fail-closed 回滚（`ETpcEdit`/原错误）并中止事务，同会话绝不重试。
>
> **GA10x 实验臂（30 系，2026-12-29 issue #169；2026-12-31 #482 扩 die map）**：loader 在消费级 GA10x 五 die 上开放显式 `tpc_unlock` / `tpc_lock` 的 Row-0/1 re-sense 路线——GA102 `0xB72`（7×6）、GA103 `0xB73`（6×5）、**GA104 `0xB74`（6×4）**、GA106 `0xB76`（3×5）、GA107 `0xB77`（2×5），共用 GA10x GPC0..6 DEF/CP 影子表（GA100 `0xB70` 仍不在路径）；仍**不支持自动模式与 `gpc_unlock`**（`all-off`/`all-off-def`/`GPCx` 会被零写拒绝，仅禁用 TPC 阶段、基础 SS/Quadro 继续）。stock `0x821058=1`/DSOV=1 下显式请求会停在 `ResenseBlocked`（零 host sense / 零目标写），TPC 阶段按隔离失败跳过，SS/Quadro 不受影响；这是允许采样尝试的 fail-closed 探针，不是已打穿 SM 解锁。
> 需要一份 GA102 六写自定义载荷：
>
> `falcgen synth --family ga102 --gate six --writes 0x00823804=0xffffffff,0x008200d8=0xffffffff,0x008200d0=0xffffffff,0x008200e0=0xffffffff,0x00821058=0x0,0x00820760=0x0 --out v67-ga102-four-plm.bin`
>
> 六写依次开 `FEAT_OVR_PLM`、`RECONFIG_PLM`（OVR 门）、TPC floorsweep 门 `0x8200d0`、
> `DEBUGCTRL` 门 `0x8200e0`，并尝试 heavy-secure 清 `SECURE_FUSE_RESENSE_DISABLE`
> (`0x821058=0`) 与直写目标 `OPT_TPC_GPC0_DISABLE` (`0x820760=0`)。loader 的读回顺序：
> ①若 payload 直写 `0x820760` 已落地（目标在 `STATUS` 中已显示启用），loader 无需 host
> sense，读回确认即成功（40→41 TPC / 80→82 SM）；②否则若 `0x821058` 仍为 1，返回
> `ResenseBlocked`，**零 host sense / 零目标写**；③若 `0x821058` 读 0，执行
> `DEBUGCTRL` bit5 + `FUSE_CTRL=3` Row-0/1 sense、恢复 960 个影子，随后读
> `DISABLE_SW_OVERRIDE` (`0x820084`, DSOV)；DSOV 仍非 0 返回 `ResenseNoEffect` 且不写目标；
> 只有 DSOV=0 才写 `EN_SW_OVERRIDE=1` 与目标 `OPT_TPC_GPC0_DISABLE` 并读回 STATUS 验证。
> FLR 前后会打印该 die 全部 GPC（GA102 7 个，其余 2–6 个）的 STATUS/CTRL/OPT 与 `OPTB_D0/D8/DC/E0`、`0x821058` 存活读回。
> `TPC-EDIT` 阶段另有**只读** resense 区域 PLM 扫描：`PLMSCAN FUSE range=0x00820000..0x008200fc`
> 与 `PLMSCAN RESENSE range=0x00821000..0x008210fc`（各 64 字，逐字读回；命中
> `plm_candidate` 时打印 `PLMSCAN <label> off=... value=...`，并汇总
> readable/plm_candidates/badf5040/badf1100），随后打印 `RESENSE-REGS
> SECURE_FUSE_RESENSE_DISABLE(0x821058)=... XV2CLK_RETIME_DISABLE(0x821064)=...`；
> 用于定位拒绝 resense 锁存写的尚未识别门。
> 若六写载荷失败（`ResenseBlocked` / `ResenseNoEffect` / 目标未变），可选 **59 写全门 fallback**
> （`falcgen synth --family ga102 --gate pivot --writes ...`，64,000 B：44 个已知
> PLM/OPT_SECURE/电源/FB 几何门写、`0x82048c/5b4/b7c=0`、`0x821058=0`、
> `EN_SW_OVERRIDE=1`/`OPT_FEATURE_FUSES_OVERRIDE_DISABLE=0`/`DSOV=0`/`0x821064=0`、
> GPC0/GPC1 两个目标 OPT/CTRL 影子清 0、`SS0=0x88888888`/`SS1=0x8`，末尾重申
> `RECONFIG_PLM 0x8200d8=0xffffffff`；以 stick 根目录固定文件名 `v67-ga102-four-plm.bin`
> 替换六写载荷）。语法 lane（six / pivot）有 GA106 现场证据，具体操作数链仍是 `UNPROVEN`
> （manifest 标注）；仅易失写，不写 `FUSE_WDATA`/`CMD_WRITE`/OTP；STOP/异常后必须完全断电，
> 不在同会话重试。仍绝不写 `FUSE_WDATA` / `CMD_WRITE` / OTP；冷断电即恢复出厂状态。
>
> **40 系（AD10x）ReBAR 反序与路由限制（2026-12-29，rc6）**：默认 Ada 载荷只在 V67
> 事务内打开 `FEAT_PLM + XVE_PLM + RECONFIG_PLM + FEAT_PLM_0 + XVE_D4_PLM + XVE_D0_PLM`，XVE 页在解锁前被 `XVE_PLM` 锁住，
> 因此 40 系活动 `rebar` 臂不能走 16~30 系的“先 ReBAR 后解锁”顺序。loader 自动将
> 40 系 active pair/auto 臂**延后到解锁事务内**：TX payload/selectors/Quadro + post-FLR
> → 原 exclusive claim/GOP-off 窗口内 SBR → 读回 `FEAT_PLM/SS0/SS1/FEAT_QUADRO/XVE_PLM/
> RECONFIG_PLM`（任一不符打印 `POST-REBAR: CRITICAL`、跳过全部 ReBAR 写并返回错误走规范失败 unwind）
> → Stage B 放置（搬 BAR1/扩父桥窗/迁 sibling）→ XVE pair `0x88610/0x88bc0` 写读回
> → 解锁复查 → TX 尾部 native-GOP 重连 → `POST-GOP` 复查解锁与 XVE/RECONFIG 门 →
> 清 BME/交棒。Stage B 内部保持“先放置后 pair”，避免 #335 越窗硬死。SBR 清 reset-domain
> （scratch/canary、XVE pair 数）但保持 AON/PLM 岛；pair 必须在 SBR 后写。40 系上
> `rebar_route = cya_cfg` 在零写阶段拒绝（默认载荷不写 CYA/CFG，Ada 主机 CYA/CFG 写
> 被硬件忽略），必须用 `xve_pair`；`rebar_then_tx = false` / rebar-only 在 40 系也
> 零写拒绝（解锁前无法写 XVE pair）。**4090 48G 64G BAR1**：`rebar = auto` 从
> 46068 MiB 选 `16/10`（64 GiB/64 GiB），需配 `rebar_realloc = best-effort`（或实测
> `rebar_place_at = <base>/64GB`）；平台窗不足 64 GiB 时 Stage B 零写拒绝保持 32 GiB。
> Linux 路线：UEFI 只开 `XVE_PLM` 解锁交棒（省略 `rebar` 或 `rebar = 0/0`），系统内
> unbind 后写 pair 并重排大 BAR 资源。
>
> **ReBAR 与 S3（2026-12-26 现场，Z170-A + RTX 2070 TU106 `10de:1f07`）**：ReBAR pair 写在
> GPU 的 XVE 页（`0x88610` advertise / `0x88bbc` mask / `0x88bc0` select，另有 Cyridd 路线
> 的 CYA `0x88724` / CFG `0x88dcc`），是易失状态；**S3 恢复不经过 UEFI/loader，无法重放**。
> 当前配方（`rebar = auto` 8 GiB + `rebar_realloc = best-effort` + `acpi_patch = all`）冷启动
> 全绿、进入 S3 成功，S3 恢复时 0x116（与 12-12 TU106 S4 ReBAR 挂死同 TDR 签名）。
> 业主判断 = **S3 丢 XVE**：XVE 页 ReBAR 选择回 stock 256 MiB，而 Windows PnP 仍按 8 GiB
> BAR1 @ `0x2000000000`（父窗/兄弟 BAR 已迁）访问 → 显示引擎超时、TDR 复位失败。S4 恢复
> boot 会重跑 loader 并重放几何（12-16 Stage B 修复只覆盖 S4）；**S3 稳定需 `rebar = 0/0`
> （跳过 ReBAR 臂）或禁用 S3、改用 S4**。**2026-12-26 补充**：`rebar_route = cya_cfg`
> （实际生效 CFG `0x88dcc` + CTL `0x88bc0`；CYA 写读回不变）模式下 S4 休眠→恢复
> 实测正常（前提是恢复 boot 重放出的解锁 BAR layout 与休眠时一致），但 **S3 恢复
> 同样挂死**——这是断电后 BAR 布局失配的共性问题，**ReBAR 解锁（任一激活路线）
> 不兼容 S3 睡眠**。证据：
> [tu106-s3-xve-loss-1226](evidence/tu106-s3-xve-loss-1226/README.md)。
>
> **尺寸写法（2026-12-16）**：`rebar` 两侧与 `rebar_place_at` 两侧都接受人类可读
> 二进制尺寸 `MB`/`GB`（大小写不敏感；1MB=2^20、1GB=2^30 字节）。`rebar` 左 =
> 选定孔径（select idx 的尺寸 = `2^idx MiB`；`32GB`→select idx 15、`2GB`→11、
> `512MB`→9），右 = 广告顶档（`32GB`→field 9、`2GB`→5；即 `2GB/32GB` ≡ `11/9`，
> `32GB/32GB` ≡ `15/9`）；`rebar_place_at` 两侧是字节（`128GB/64GB` ≡
> `0x2000000000/0x1000000000`）。
>
> **广告顶档已做 `2^(n+6)` 换算：`32GB/32GB` 的第二个数值不要填成 `512MB`**：
> advertise field `n` 对应的顶档尺寸是 `2^(n+6) MiB`（top size_idx = `n+6`）。
> 裸值 `15/9` 的第二个数 `9` 是 field，换算成尺寸是
> `2^(9+6) MiB = 2^15 MiB = 32 GiB`；人类可读写法的右侧填的是**已经换算后的
> 顶档尺寸**，所以 `15/9` ≡ `32GB/32GB`。**不要**把 field 9 按 select 侧
> `2^idx MiB` 公式误算成 `512MB`（`2^9 MiB = 512 MiB` 是 select idx 9 的
> 孔径，不是广告顶档）；若写成 `32GB/512MB`，右侧会解析成 advertise field 3
> （顶档仅 512 MiB），不是 32G 配方。
>
> 纯十进制无单位仍拒收（防误读）。**2^n 要求只属于 ReBAR 本体**：`rebar` 的
> 尺寸形式必须是 2^n MB/GB（PCIe BAR/ReBAR 孔径本身只能 2^n，且基址按孔径
> 对齐）；`rebar_place_at` 的 base/len **不要求 2^n**——它是 host 解码**范围**
> （如 `128GB/48GB` 也可），只要其中能放下 size 对齐的孔径与搬迁空间；父桥
> 窗口寄存器是 1MiB 粒度编码（非 2^n 尺寸合法，planner 外舍取整）。
>
> **`rebar_place_at` 不是通用常数（2026-12-16 分发说明）**：
> `128GB/64GB`（`0x2000000000/0x1000000000`）只是 Z170-A + TU106 台架实测的 64 GiB host 池
> （base = 128 GiB，len = 64 GiB，范围 `[0x2000000000, 0x2fffffffff]`），
> **不要照抄到别的机器**——不同 CPU/主板/BIOS 的 above-4G MMIO 池位置和
> 大小各不相同，钉错地址会把 BAR1 放进硬件不解码的黑洞。其他平台的配置阶梯：
>
> 1. **父口窗口已有对齐空洞（#335 形状）或想要最小侵入自动放置** → 用
>    `rebar_realloc = best-effort`（自动 InPlace→Move→Expand；有洞时走
>    Move 零桥写，**不需要任何地址**；只想限制在不扩窗的找洞档用
>    `rebar_realloc = shift-only`）；
> 2. **想按固件/ACPI 自动扩窗** → 也用 `rebar_realloc = best-effort`（ceiling
>    优先取 DXE GCD 空闲 MMIO descriptor：只读 `EFI_DXE_SERVICES.GetMemorySpaceDescriptor()`
>    查询基址所在 free descriptor，与 evaluated `_CRS` 池 / pin 基址求交；放不下时
>    回退到 EFI root-bridge 描述符 / 只读求值并经 shape/RAM/OSYS 校验的 `_CRS` 池
>    等 validated 来源。Z170-A 实测 `_CRS` 64 GiB 而 GCD free descriptor 为 63.5 GiB，
>    不能据 GCD 末 512 MiB 否定 `_CRS` 已放下的历史配置；`_CRS` 能求值出
>    64G@128G non-prefetchable 池且经校验（如 SANV NVS `M64B/M64L`），Medium 同样采信；
>    `_CRS` 求值失败或无校验通过的 64-bit 内存窗时回退静态模板但静态模板不入 Stage B，
>    仍读不到就 fail-closed 拒绝，不会乱选地址）；
> 3. **自动源仍看不到该机池（例如 `_CRS` 形状不被受限求值器支持）** 才用
>    `rebar_place_at`，且必须
>    **逐机测量**：在该机 Windows 里读 PCIe 根复合体/根口的 64-bit
>    “大内存范围”池（设备管理器/系统信息或系统资源树；Z170-A 为
>    `0x2000000000-0x2fffffffff`），并用默认 `ssdiag` 输出的 PLATFORM-* 块核对
>    父桥当前窗口、占用与 ceiling；把**该机自己池的 base/len** 写进该机
>    `tx.ini`。每台机器一份配置，不要随通用包分发这个值。**反例**：Z170-A
>    写 `96GB/64GB`（base 低于解码池起点 128 GiB）配置读回全绿，但
>    `rebar_gop` 绑 console 时硬挂死；ceiling 不得包含解码池外的地址。

### 列表臂

| 键 | 每行格式 | 替代的 marker |
|---|---|---|
| `ignore_key` | 键码（同 marker 每行一键） | `tx-ignore-key.txt` |
| `input_reset` | `usb VVVV:DDDD`（十六进制） | `input-reset.txt` |
| `gop_hide` | `bb:dd.f` / `dddd:bb:dd.f` / `vvvv:dddd` | `tx-gop-hide.txt` |

## 故意不进 ini 的（台架/消融旋钮，marker-only）

`tx-no-canary.txt`、`tx-ptimer-seed.txt`、`tx-no-gsp-halt-gate.txt`、
`tx-no-pm-preflight.txt`、`tx-no-flr.txt`、`tx-force-flr.txt`、`tx-gpc-sbr-test.txt`、`tu10x-no-ss.txt`、
`tx-revive-dead-slot.txt`、`tx-revive-force-sbr.txt`、
`tx-no-chain-dumps.txt`、`tx-no-early-reconnect.txt`、`tx-no-input-settle.txt`、
`tx-tolerate-spin.txt`、
`gop-disconnect-all.txt`（2026-11-25 自 tx-gop-disconnect 改名——原名没说 ALL）、
`tx-acpi-patch.txt`（内容型——文件本体是补丁描述符或 mode scan/all 标记，不是零字节旗标，见下）

**`tx-acpi-patch.txt`（2026-12-12，#331 混合模式回锁研究；2026-12-15 三档门控 + v2 定位 + 描述符-free 档 all/D3/GC6）**：
交棒前对固件 ACPI 表（DSDT/SSDT）做**内存内同长字节补丁 / 只读分类**的门控臂——
背景、逆向依据与可行性验证见
[hybrid-d3cold-relock-research.md](hybrid-d3cold-relock-research.md) 与
[acpi-autoscan-study.md](acpi-autoscan-study.md)。**档位**（文件可选首行 `mode`；
无文件 / `scan` / `patch` / 描述符-free `all` / `D3` / `GC6`；`auto` 旧档名已在
v2.2.3-acpi.9 移除，遇到即 fail-closed 拒收）：

- **无文件** = 臂惰性（现状不变）。
- **`mode scan`**（只读档）：对运行时活动表集做结构分类（GPU BDF 全路径锚定，
  规则 a/b/c——PowerResource._OFF 锚链 / 每端口多副本恰一份锚定且带 PWRG 证据 /
  GC6I 锚定调用），候选 + 拒绝 + 证据写 `\acpi-scan.txt`（同时进 loader.log）；
  同时把原始 DSDT/所有 SSDT 与关键词索引转储到 `\acpi\`（`dsdt.aml`、
  `ssdt-NN.aml`、`index.txt`——原 `\tx-acpi-dump.txt` / `acpi_dump` 控制臂
  已于 2026-12-16 整体移除并合并到本档；与 scan 一样只在 CONFIRM=Proceed
  之后执行，不再有确认前转储）。**零表写零 GPU 写**；无需 hash 钉（只读）。
  主机侧 `tools/acpi_patch_gen.py --from-scan \acpi-scan.txt` 机械转 v2 描述符。
  GPU 不在/无锚 = 全拒（fail-closed）。**等价 ini 键**：`\tx.ini` 里
  `acpi_patch = scan`——不需要文件也能跑只读档；`acpi_patch = patch` 则必须有
  描述符文件（见上方键表）。报告持久化三级梯（2026-12-15）：报告全文逐行进
  loader.log（`ACPI-SCAN: REPORT` 前缀，log 才是权威证据）→ 根目录
  `\acpi-scan.txt` → `\acpi\scan.txt` 副本（scan 的转储步骤会创建 `\acpi\`）。
  **注意（boot-1 勘误）**：EFI 写入从未失败——boot-1 的报告和 log 在设备上
  活过了后续引导（preserve_log 重命名成功、截断重写成功）；Windows 侧看不到
  是**休眠恢复后卷元数据陈旧**（宿主写的文件可见、EFI 写的不可见；重启或
  DiskGenius 读原始卷即恢复）。log 梯就是为这类文件级不可见兜底的。
  CAND 行自 v2.2.3-acpi.5 起带 `table N` 字段（报告 TABLE 全在前、CAND 在后，
  没有索引则 `--from-scan` 无法归属——首版转换器曾把 CAND 全挂到最后一张表，
  2026-12-15 修复）。**S0 只读预警臂（2026-12-16）**：scan 同时报告强 `_ADR`
  锚下 `_EJ0`..`_EJ9` 的 explicit call-graph：`CALLER target ... class=explicit|ambient`
  逐靶标注 caller、`EXPLICIT EDGE` 列出根边/触靶边、`EXPLICIT CHECK target ...
  crossed=true|false` 说明 explicit 路径是否穿靶、`EXPLICIT RESULT: no conflict
  ... bypasses ...` 报告绕过（Y9000K 三靶 `crossed=true` 并输出
  `WARN HOTSWITCH: ... hot-switch to iGPU may FAIL under full_nop baseline`
  及 `ACPI-SCAN: WARNING:`；G614JV `_EJ0 -> PEG1.POFF` 绕过 `PXP_._OFF`/`GC6I`，
  `crossed=false` 且无 WARN）。描述符-free 写档在 `full_nop` 命中 explicit
  靶时也会打印 `ACPI-AUTO: WARNING: HOTSWITCH ...`（不阻止写入）。
  表达式/带参调用另列为 `EXPR CALL target ... caller ... explicit=... @..`，非
  explicit 时加 `WARN EXPRESSION CALL`（`arm_seg` 无法裁此类边）；rule-a/rule-c
  靶带 `IMPLICIT ENTRY: ... arm_seg covers AML call sites only` NOTE + WARNING。
  无 GPU 枚举时明确跳过锚定并记录 `no bus-0 _ADR fallback`（不把 bus 0 当锚）；
  显式图构建失败输出 `WARN ...` + `EXPLICIT RESULT: BLOCKED - explicit
  call-graph unavailable`（区别于无 `_EJ*` 根的正常结果）。两份报告文件
  （`\acpi-scan.txt` 与 `\acpi\scan.txt`）写入前都用 `FileInfo SetInfo(size=0)`
  截断旧尾并检查 status，不删除文件（vvfat 下 guest delete 会崩），写/flush
  错误逐条记录。`MAX_METHODS` 与调用 walker 统一为 8192；分类触顶
  （方法/`MAX_TARGETS`）报告 WARNING 且写档在档位过滤前拒绝。
- **`mode patch`**（或缺省 mode 行 = patch，向后兼容全部已发描述符）：写档——
  整表 SHA-256 钉死身份（不符 = 拒，零写入）；edits 两种形态：

  ```text
  mode patch
  table SSDT AdlP_2MR
  sha256 <64 位十六进制：目标表全表 SHA-256>
  edit <表内偏移，0x.. 或十进制> <旧字节 hex> <新字节 hex>     # 偏移形态（原始）
  edit method _OFF parent PXP_ pick 6                          # v2 定位形态（无偏移）
  edit call POFF in VDOF via PEG1                              # L1 调用边形态（只见下）
  ```

规则（写档）：所有 edit 先验后写（偏移形态验旧字节；定位形态按结构规则
解析方法体——歧义/缺失即拒，无 `parent` 的 `pick` 只数无 parent 候选，与
`locate_method(None)` 一致；调用边形态解析 `CALLER` 方法 TermList 中独立
零参 `CALLEE()` 调用语句并把 NameString 等长填 `0xA3`，支持 `via SEG` /
`caller-parent SEG` / `caller-pick N` / `pick N` 过滤，表达式调用/带参调用/
未解析独立调用/歧义均拒），旧/新同长（AML 长度前缀纪律），表头与校验和
字节（偏移 9）不可编辑（校验和由 loader 重算）；`verify_edits` 用 checked_add
拒绝溢出并拒收 `len == 0`；定位形态的新字节 =
`Return(0)` + NoOp 同长填充（调用边形态 = 全 `0xA3` NoOp）。**多表两遍全有或全无
事务**：pass 1 对所有匹配表先 `verify_edits`（任一失败零写拒绝）；pass 2 逐表
`apply` + 读回验证（新字节在位、签名未动、全表校验和为零）是唯一成功判据，
任一表失败则回滚该表并按逆序回滚此前所有已写表，逐表验证旧字节/校验和；
`TxFailure` 记录失败表号、`mutated` 表数与 `rollback_ok`，失败即响亮记 FAIL。
描述符解析 fail-closed：`table`/`sha256` 尾随 token 拒、同一 descriptor 重复
`sha256` 拒、`pick` 重复拒、`mode scan`/`all`/`d3`/`gc6` 携带任何
`table`/`sha256`/`edit` 行拒。只在 CONFIRM 通过后
执行（TX 相、EBS-WATCH 之前）；效果易失（表每次引导从 flash 重建，每引导
重放），与 gsetupmod 的持久 setup 写方向相反。TU106 真机验证阶梯（
2026-12-15 全绿闭环，[tu106-scan-redo-1215](evidence/tu106-scan-redo-1215/README.md)）：
OVMF 三档冒烟（[acpi-patch-tiers-ovmf](evidence/acpi-patch-tiers-ovmf/README.md)）
→ TU106 scan 轮（报告点名 PG00._OFF，1 靶 23 notes，与 sim 金标一致）
→ TU106 patch 轮（locator 真机首秀：`edit method _OFF parent PG00 pick 1`
自解析到同一体窗 0x5df..0x5f9，读回验证 FINAL 1/1）。
- **`mode all` / tx.ini `acpi_patch = all`（描述符-free 全靶档；`v2.2.3-acpi.6` 的旧 `auto` 档在 v2.2.3-acpi.9 改名 `all`，旧 `auto` 已移除）**：
  描述符-free
  写档——同引导内 loader 自己扫表 → 强 `_ADR` 锚门（弱锚/无锚永不写，只读
  scan 档仍可看）→ 复用规则 a/b/c 分类 → 默认每靶合成同长 `Return(0)+NoOp`
  edit（`acpi_patch_method = arm_seg` 时改为 L1 调用边 NoOp 手术；`guard` 时公开体门 + helper 注入，见下）→
  **全部目标表先 `verify_edits`（旧字节+越界）通过后才开始写** → 逐表
  `apply` + 读回（新字节+签名+校验和）→ 任一失败把本 boot 已改表全部回滚并
  验证；靶数超 `MAX_EDITS`/触顶 `MAX_TARGETS`、同表字节重复候选、体窗非法
  （<2 B 或 >1024 B）或表内体窗重叠 = 全拒零写入。日志前缀沿用 `ACPI-AUTO:`
  （`tier armed` / `TABLE[i]` / `CAND` / `NOTE` / `REFUSED` / `PASS` / `FINAL`），
  不写 `\acpi-scan.txt`（日志即证据）；`mode all` 文件不允许任何 `table`/
  `sha256`/`edit` 行（fail-closed）。仍在 CONFIRM 通过分支内执行、易失每引导
  重放。OVMF 冒烟（接线/拒绝路径）见
  [acpi-auto-ovmf](evidence/acpi-auto-ovmf/README.md)；正向写路径宿主测试
  （TU106 9 表金标 + 合成表幂等回读）见 `sim/tests/acpi_scan.rs`。G614JV
  真机单引导首测**一次成功**（2026-12-15：19 表 2 靶 → 双 PASS 读回 →
  `FINAL 2/2`，结果表哈希与描述符轮逐位一致；
  [ad107-28e0-auto-first-1215](evidence/ad107-28e0-auto-first-1215/README.md)）。
- **`mode d3` / `mode gc6` / tx.ini `acpi_patch = D3|GC6`（消融档，v2.2.3-acpi.8）**：
  两档都是描述符-free 写档（同 `all`：强 `_ADR` 锚、先验后写、读回/回滚、
  日志前缀 `ACPI-AUTO:`，不写 `acpi-scan.txt`，仅 CONFIRM 通过后执行、易失重放）：
  - `d3` = 只应用 rule-a/b D3/断轨靶（`PowerResource._OFF` 与 rule-b 断轨助手），
    不产生 rule-c `GC6I` 编辑；无该靶时零写入并记 NOTE。**现场结果
    （2026-12-15，G614JV，业主判读）：D3-only 档为 positive——解锁成功**
    （[ad107-28e0-d3-only-1215](evidence/ad107-28e0-d3-only-1215/README.md)）。
  - `gc6` = 只应用 rule-c `GC6I` no-op 靶；不生成 rule-a/b（`_OFF`/断轨助手）
    编辑，故 D3cold/断轨方法保持原厂实现。
  - 实机使用时若盘上仍有旧 `\tx-acpi-patch.txt`（含 `mode patch` 或已移除的旧 `mode auto`），
    先删除或改成与 ini 一致的 `mode all` / `mode d3` / `mode gc6`，否则 `INI-REFUSED` 或解析拒收。
  - 用途：在 `all` 全靶基线上做“纯 D3/断轨”“纯 GC6”单变量现场
    消融；`all` 为全靶描述符-free 档（全 classify 靶 no-op，与 v2.2.3-acpi.6 逐位一致），
    默认（无 ini 键/无文件）仍为惰性。
- **`acpi_patch_method = arm_seg`（L1 调用边手术，2026-12-16；`all`/`d3`/`gc6` 共用）**：
  默认 `full_nop`（上述整方法 no-op）。改为 `arm_seg` 后，目标方法体保留原厂
  实现，只对分类靶的**独立零参调用语句**做等长 `0xA3` NoOp（`edit call` 同一
  合成/验证/回滚引擎，区别只是自动生成 edit 而非描述符）：
  - 裸 `acpi_patch_method = arm_seg`：加载器自动构建调用图，把位于强 `_ADR`
    锚下的 `_EJ0`..`_EJ9` 显式 eject 方法及其调用闭包标为 explicit；这些方法
    对靶的调用边全部保留（Y9000K 实测：`_EJ0 → PXP._OFF → POFF` 与
    `PXP._OFF → GC6I` 保留），其余调用边（`_OSC`/`VDOF`/`_PS3`/驱动 DSM 等）
    作为 ambient 裁掉。实现只跟随独立零参调用语句（含表达式 inv 边用于显式
    闭包），并过滤与 `External(..., 非 MethodObj)` 同名冲突的伪 MethodOp。
  - 开发者显式列表：`acpi_patch_method = arm_seg:_PS3,VDOF,NVJT`（内联）或
    独立 `arm_seg = _PS3,VDOF,NVJT` 键；只裁列表内调用者方法（按最终
    4 字符 NameSeg 匹配，调用者消歧/报告用完整 `\path`）对靶的调用边，其余
    全部跳过。每个列表条目必须命中至少一个靶调用点（未命中 = typo/越界，拒）；
    一条目命中多个不同完整 caller 路径时告警列出 `\path`（`verify the intended
    scope before writing`）。
  - fail-closed：任一靶过滤后没有可裁调用边（例如全部调用都在 explicit 路径、
    或列表未命中该靶）、非 explicit 调用者存在不可裁的表达式/带参调用、自动
    模式在计划裁剪后的图上从靶反向 BFS 发现残余 ambient 可达路径（如 ambient
    调用者与 explicit 闭包共享 wrapper）、调用图方法解析失败/歧义、超 cap、或
    总 edit 超 `MAX_EDITS` → 整个 plan 拒绝、零表写；仍走强锚门、全表先验后写、
    逐表读回、失败全 boot 回滚，且仅 CONFIRM 通过后执行。易失、每引导重放。
  - 边界（显式运行时告警）：`arm_seg` 只删 **AML 调用点**，**无法**删 ACPI
    核心隐式触发的 `PowerResource._OFF`（`_PR3`/`_PS3` 资源回调没有调用语句）
    或 OS 直接求值的 `GC6I`；rule-a/rule-c 靶在 scan 与 plan 都会输出
    `IMPLICIT ENTRY: rule-{a,c} ... arm_seg covers AML call sites only; target
    body remains live for ACPI-core/OS implicit triggers`（NOTE + runtime
    `WARNING`）。它也不处理 `M239`/`HTPL` 等共享状态副作用；降低整方法 no-op
    的误伤面，但不保证单靠它解决混合本热切换，仍需逐机消融。
- **`acpi_patch_method = guard`（L2 公开体门 + 静态 explicit 允许路径，2026-12-25；`all`/`d3`/`gc6` 共用）**：
  旧值 `acpi_patch_method = arm_seg+pr3` 现在仅作为 `guard` 的兼容别名；旧 L1.5
  `_PR0.._PR3` 清空路线已撤销（rc3 只清 `_PR3` 仍回锁，rc4 全清使 PowerResource
  引用计数归零、GPU 掉总线 `CM_PROB_PHANTOM`），不再编辑任何 `_PRx`/`_ON`。
  - 公开门：所有分类靶（rule-a `_OFF`、rule-b `POFF`、rule-c `GC6I`）的公开
    方法体等长改为 `Return(0)+NoOp`；ambient、ACPI 核心隐式入口全部被拦，
    `_PR0.._PR3` 与 `_ON` 原厂保留，OS 仍持有 PowerResource 引用。
  - 静态 explicit allowlist：按强 `_ADR` 锚构建 `_EJ0`..`_EJ9` 调用闭包，
    并对显式边从选中靶反向可达，收集所有到达靶的非根方法（靶本身 + 共享
    中间方法）。只为这些方法分配唯一 `G000`.. helper 名（扫描全部表字节避免
    碰撞），把原方法体按字节复制到**同 scope** 的 helper Method（保留原
    MethodFlags），并把 helper 内对其它私有副本的调用末段 NameSeg 改写。
    **非根原方法体一律不改**；只把显式根对私有副本的调用改成末段 4 字节改名
    （独立零参调用、表达式调用、带参调用均支持，前缀 `\`/`^`/多段保持不变）。
    这样 ambient 调用者与共享中间方法的 ambient 路径仍走原体→公开 no-op，
    不会被私有 helper 误放行。不使用运行时 allow-token（AML 无 try/finally，
    提前 `Return` 会残留许可）。
  - 表写入：需要 helper 时选 XSDT 中最后一张有效 SSDT 复制到
    `EfiACPIReclaimMemory`（`AllocatePages(MaxAddress <4G)` 优先，AnyPages
    回退），在副本应用该表同长 edit、追加 `Scope(...).Method(...)` helper AML、
    更新长度/校验和，读回整表；其它表原位 apply/读回；最后用同长 edit 把
    XSDT 条目改为副本地址并重算 XSDT 校验和、读回；失败按逆序恢复原位表与
    XSDT 并释放副本，回滚验证失败则停机不链载。原 host 表不覆写；仅支持
    XSDT（RSDT-only 拒绝 helper 注入）。
  - fail-closed/边界：显式路径绕过靶（G614JV 型）只做公开门、不复制表；无
    `_EJ*` 根时退化为 full_nop 等价并告警；目标本身是 `_EJ*` 根、调用图/AML
    解析失败、helper 名耗尽或超 256 KiB、plan 超 `MAX_EDITS`、无 SSDT/XSDT
    等 = 整 plan 拒绝零写。非标准显式入口（不经 `_EJ*` 的 WMI/SMI/EC 直断）
    不自动放行；`M239`/`HTPL` 等模式状态不自动推断。易失、每引导重放。
  - 代码/测试：`acpi_auto_core::plan_guard`、`acpi_patch_core::{synth_seg_rename_edit,build_appended_table,tree_entry_edit}`、`acpi_patch::run_auto` guard 分支；`sim/tests/acpi_scan.rs` 覆盖 Y9000K 19 表金标（`real_y9000k_guard`）、合成 helper/重定向/表达式调用、共享中间方法 Gc6 模式 ambient 安全、G614JV 型绕过、无根退化与 XSDT 往返。真机/OVMF 正向注入待现场验证。

这些只在 evidence 指引里点名出现；写成 ini 键会得到 unknown-key 警告。
零字节文件本身就是"你得知道它存在才能设"的使用门槛，保留。

`tx-no-flr.txt` 三系语义（2026-12-01 定谳）：20 系**默认/自动跳过 FLR**（Turing
FEAT PLM 不活过 FLR；除 `\tx-force-flr.txt` 控制臂——该臂强制 FLR 且不断言
解锁存活——外，Turing 默认/自动路径均跳过；`tx-no-flr.txt` 在 20 系盘无效果
也无需放）；30 系**必须 FLR**（B7：no-FLR 架构性不可达——已发射的
heavy-secure SEC2 只能被 FLR 或断电停止，ga10x 上仅取证/消融用，交棒会失败）；
40 系**均可**（不 FLR 时 Windows 驱动 init 自行 FLR 该 function 救回，#99：
AON 解锁活过驱动发起的 FLR）。

<a id="ovr-race"></a>

## OVR TPC RECONF 配置指南（Ada / GA10x 实验）

> 适用范围：Ada AD10x 的 plain `[REC]` TPC 切口，以及 GA10x（30 系）的显式实验 OPT probe。
> 本节回答“为了系统内 `--ovr-race` 成功，`tx.ini` 应该怎么写/不该写什么”；完整操作步骤和边界见
> [FAQ 的 Linux OVR 章节](faq.md#ovr-linux) 与 [Linux OVR 热重载机理](linux-ovr-hot-reload.md)。

### 它不是 `tx.ini` 的键

OVR（TPC RECONF override）是**系统内驱动枚举窗口**的定时 race，由 Windows `ssdiag --ovr-race` 或 Linux
`tools/diag-unlock.py --ovr-race` 完成；loader 只负责在交棒前打开所需 PLM 门、写 `SS0/SS1` 并保持门 open。
**loader 没有写 `GPC_OVR` 的路径**，`tx.ini` 也没有 `ovr` / `ovr_race` / `reconfig_plm` / `sbr` /
`strict_devmem` 之类的键；写未知键只会得到 `INI-WARNING` 并被忽略。SBR、服务/容器停启、模块卸载、
PCI CMD 修复、strict-DEVMEM 的 BAR0 保留等全部是主机侧工具行为，不是 `tx.ini` 配置项。

### 已验证的 loader 前置条件

- **Ada 默认载荷**：rc6+ 的默认 6 写 `v67-ad102-four-plm.bin`（2027-01-02 起 SHA-256 `703f922c…`，`fnv1a32=0xbb7366d9`）
  打开 `FEAT_PLM`、`XVE_PLM`、`RECONFIG_PLM(0x8200d8)`、`FEAT_PLM_0(0x823800)`、`XVE_D4_PLM(0x88fec)` 与 `XVE_D0_PLM(0x88fe8)`；loader 写 `SS0=0x88888888`、`SS1=0x8`，
  并在交棒时保持这些门 open。不要退回已退役的旧 feat-only/4 写配方。
- **Linux preflight 的完整门槛**：`RECONFIG_PLM==0xffffffff`、`FEAT_PLM==0xffffffff`、
  `SS0==0x88888888`、`SS1==0x8`，且全部 12 个 `GPC_OVR` 槽（`0x820a40 + 4*g`，`g=0..11`）都无残留；
  任一不符都会在写入前拒绝。Windows 单卡 `ssdiag --ovr-race` 的直接门槛主要是 family 与
  `RECONFIG_PLM`/OVR 状态，不同时强制 FEAT/SS；正常 loader 完成后它们仍应处于解锁值。
- **`relock` 必须不写（或 `false`）**：GA/Ada 上它会在 post-FLR 关闭 `FEAT_PLM`，Linux OVR preflight
  随即拒绝。默认（未设）是 gate-open handoff。
- **`tpc_unlock` / `tpc_lock` / `gpc_unlock` / `ring_enum` 保持不写**：这些是 Turing loader TPC-EDIT
  路径，不是 OVR 配置。Ada 上 `tpc_unlock`/`gpc_unlock` 会被 `UnlockUnsupported` 隔离跳过（#554 后
  基础 SS/Quadro 仍继续，但没有 OVR 收益）；AD107 允许 `tpc_lock`，可它写的是 `OPT/CTRL` 位，
  会被 OVR plan 的“不得与 `CTRL`/OPT 重叠”规则拒绝，不要锁住想用 OVR 恢复的 TPC。
- **`quadro`**：默认 ON，写的是独立于 `GPC_OVR` 的 `0x823808` FEAT 硬件图形覆盖，**不是 OVR 前提**，
  通常保持默认即可；`quadro = false` 只是可选（例如不需要 CAD/OpenGL 覆盖时，#567 现场使用）。
- **`rebar`**：与 OVR 非必需。**Linux OVR 路线建议省略 `rebar` 或显式 `rebar = 0/0`**：Linux 完整事务
  会执行 SBR，而 SBR 清除 reset-domain 中的 XVE ReBAR pair 状态，loader 写的 ReBAR 在 SBR 后不保留。
  Windows 上活动 ReBAR 可与 OVR 共存，但同样不是 OVR 前提；`rebar_route`/`rebar_then_tx`/`rebar_cap`
  不是 OVR 开关。
- **`acpi_patch`**：独立于 OVR，不打开 `RECONFIG_PLM`，不是通用 OVR 配方。它只用于混合输出/D3 断轨
  导致解锁回锁的按机诊断（先 `scan`）；`full_nop` 有现场正向验证，`guard` 仍缺完整硬件正向验证，且
  都不能解决 S3/S4 的易失状态丢失。#555 的 Linux 现场确实带了 `acpi_patch = all`，但这是该机
  hypervisor/ACPI 回锁环境的选择，不应当作 OVR 必需项。
- **无关键**：`wpr`（Turing 默认 small、GA/AD 默认 big）、`msix`、`ecc`、`rebar_cap`、`sriov`、
  `cmp_gen3`、`prom_sha256`、`select_bdf` 均不参与 OVR gate；`output`/`console`/`log_commit`/
  `preserve_log` 只影响日志与证据。`log_commit` 保持默认 `off`（#349 不要在受影响固件上用
  `lines`/`full`）；复测 OVR 时用 `preserve_log` 保留上一轮 `loader.log`，首轮建议 `output = normal`
  或 `quiet` 保留读回行。
- **启动与链载键**：`i_know_what_i_am_doing` 控制免按键武装（0..=30 秒，裸键=5）；`chain_target`
  指向 Linux 引导器路径，`chain_target_disk` 在多个 ESP 含相同路径时限定 **GPT 分区 GUID**
  （不是整盘 GUID）；`select_bdf` 只用于多卡隔离。它们不改变 OVR gate。

### 最小 Ada `tx.ini` 模板

Linux（先由 loader 交棒给 Linux 引导器，再在系统内跑 `--ovr-race`）：

```ini
i_know_what_i_am_doing = 5
chain_target = \EFI\<distro>\<loader>.efi
# 多个 ESP 含同名 loader 时取消下一行注释，填 ESP 的 GPT 分区 GUID（或 hd(partN,sigGUID)）：
# chain_target_disk = <GPT-partition-GUID>
rebar = 0/0
# 不要添加：relock / tpc_unlock / tpc_lock / gpc_unlock / ring_enum
# 可选：quadro = false（不需要 Quadro 图形覆盖时）
# 可选（仅混合本确有 ACPI D3 回锁）：acpi_patch = scan 先诊断，再按证据决定
```

Windows（loader 只需正常完成 SS/gate 事务，OVR race 由 `ssdiag` 在系统内执行）：

```ini
i_know_what_i_am_doing = 5
# 默认 Ada 6 写载荷已打开 FEAT_PLM/XVE_PLM/RECONFIG_PLM；relock/tpc_* 保持不写
```

`chain_target` 必须换成实际发行版/引导器路径（例如 `\EFI\ubuntu\grubx64.efi` 或
`\EFI\limine\limine_x64.efi`），不要照抄示例路径。

### 真实现场 profile（仅作参考）

- **#555（AD107 RTX 4050 Laptop，Ubuntu 26.04）**：`i_know_what_i_am_doing = 0`、
  `chain_target = \EFI\ubuntu\grubx64.efi`、`output = ultrafast`、`acpi_patch = all`（该机特定选择）；
  未配置 `rebar`/`tpc_*`，loader 读回 `FEAT_PLM/XVE_PLM/RECONFIG_PLM=0xffffffff`、`SS0=0x88888888`、
  `SS1=0x8`；系统内 `--ovr-race` 成功从 20→22 SM。
- **#567（AD107M RTX 4050 Laptop，CachyOS/Limine）**：`i_know_what_i_am_doing = 5`、
  `chain_target = \EFI\limine\limine_x64.efi`、`chain_target_disk = <ESP-part5-GUID>`、
  `quadro = false`；`quadro = false` 与 OVR 无关，只是不需要 Quadro 图形覆盖。

### GA10x（30 系）实验 OVR OPT probe

GA10x 的 OVR 仅是显式 `--gpc N --ovr-mask M` 的实验 OPT 平面 probe，不是普通解锁路线：

- 需要一份自定义 6 写 GA102 载荷打开 `FEAT_OVR_PLM` 与 `RECONFIG_PLM`（及 floorsweep/DEBUGCTRL 门），
  例如 `falcgen synth --family ga102 --gate six --writes ... --out v67-ga102-four-plm.bin`；
  默认载荷不提供 OVR 所需门，不能靠 `tx.ini` 开关打开。
- `--all-rec`/自动选择在 GA10x 上拒绝，必须显式给 `--gpc` 与 `--ovr-mask`；`--all-cards` 也拒绝实验
  probe。GA10x 的消费级切口在 `OPT` 平面（归档样本 `RECONF=0`），而 OVR 公式只取消
  `RECONF & ~OVR`，因此预期结果是 `PROBE-OK` / `NO-STATUS-EFFECT`，当前没有 Linux 现场成功解锁。
- **不要和 loader 的 GA10x TPC-EDIT/resense 六写探针混用**：上面的 GA102 六写命令包含
  `0x820760=0` 的直写，若落地会改变目标 `STATUS`，破坏 OVR probe 的“目标仍为 disabled”前置；
  TPC-EDIT 探针与 OVR probe 是两条不同的实验路径。

### 读回 checklist 与恢复

- **Loader 日志应出现**：`POST-BOOT: Ada gates FEAT_PLM=0xffffffff XVE_PLM(...)=0xffffffff
  RECONFIG_PLM(0x8200d8)=0xffffffff`、`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`、
  `POST-FLR`/`POST-GOP` 复核与 `HANDOFF-OUT`。若 `relock` 开着或载荷不符，gate 会变回闭合值。
- **Host 侧**：`--ovr-race` 先打印 `RECONFIG_PLM`/`FEAT_PLM`/SS 与 stale OVR 检查，成功后必须
  `RESULT=RACE-OK`，并验证 `VERDICT: UNLOCKED`、CUDA SM/NVML cores、`DynamicPowerManagement=0` 与
  目标 BDF 无 Xid；仅退出码 0 不是成功证明。
- **残留 OVR**：loader 不清 `GPC_OVR`。若上次 race 留下非 0 槽位，plan 会拒绝；在 nvidia 停/卸载
  窗口用 `--read-offset 0x820a40-0x820a6c` 查全部 12 槽并逐槽 `--target-offset` 清零。
- **strict-DEVMEM / SBR**：主机侧自动处理（Linux 保留绑定前 BAR0 映射；`--dry-run` 需要内核
  `iomem=relaxed`）；`tx.ini` 无需也不能配置。OVR 与所有易失覆盖一样，S3/休眠/驱动重新初始化后
  需要重新走对应加载/race 流程；不要用设备管理器普通禁用/启用。
- 详细边界和故障处理见 [FAQ](faq.md#ovr-linux) 与 [Linux OVR 热重载](linux-ovr-hot-reload.md)。

## 示例

最小武装盘：

```ini
i_know_what_i_am_doing = 5
```

多 GPU 手动参数（按 BDF 映射；未列的 GPU 不跑 ReBAR，或再加一个不带 BDF 的默认 pair）：

```ini
# 每卡独立：01:00.0 = 13/7，02:00.0 = 15/9；其余 GPU 不跑 ReBAR 臂
rebar = 01:00.0=13/7, 02:00.0=15/9
# 默认 13/7 + 02:00.0 覆盖为 15/9 + 03:00.0 显式跳过
# rebar = 13/7, 02:00.0=15/9, 03:00.0=0/0
# 也可多行；legacy \tx-rebar.txt 同样支持上述映射（值只能是十进制 sel/adv）
# rebar = 0000:01:00.0=13/7
# rebar = 0000:02:00.0=15/9

# rebar_place_at 同样支持按 BDF 映射（各自钉 ceiling；0/0 = 该卡不钉 ceiling）
rebar_place_at = 01:00.0=128GB/64GB, 02:00.0=0x3000000000/0x1000000000
# 默认 128GB/64GB + 02:00.0 不钉 ceiling + 03:00.0 用 96GB/32GB
# rebar_place_at = 128GB/64GB, 02:00.0=0/0, 03:00.0=96GB/32GB
# 也可多行：
# rebar_place_at = 0000:01:00.0=128GB/64GB
# rebar_place_at = 0000:02:00.0=0/0
```

TU106 合并交付形态（SS 解锁 + BAR1 32G 同 boot，对应 marker 组合
`tx-rebar.txt`=11/9；`rebar_then_tx` / `reconnect = on` 现为活动 pair/auto
臂的默认值，无需显式写；组合路径只在 TX 尾部重建一次 console，中间的
native-GOP 重建已去掉。SBR 无需单独 marker——2026-11-25 起 SBR 内建进所有
rebar 臂，旧 `sbr_gpu` 键与 `tx-sbr-gpu.txt` 已随上方退役节删除，残留文件/
键零效果）：

```ini
i_know_what_i_am_doing = 5
rebar = 11/9
```

本机已验证的自动选档 + 明交棒形态：

```ini
i_know_what_i_am_doing = 5
rebar = auto
rebar_realloc = best-effort
```

4090 48G 64 GiB BAR1（Windows 一次完成；40 系自动采用解锁优先反序，路由必须是默认
`xve_pair`）：

```ini
i_know_what_i_am_doing = 5
rebar = auto
rebar_realloc = best-effort
# 若 EFI/_CRS 自动 ceiling 看不到本机 64G 池，用 ssdiag PLATFORM-* 实测值钉:
# rebar_place_at = <base>/64GB
```

40 系 Linux 省写路线（UEFI 只解锁并交棒，系统内 unbind 后写 XVE pair 并重排资源）：

```ini
i_know_what_i_am_doing = 5
rebar = 0/0
chain_target = \EFI\debian\shimx64.efi
```

**rebar-only 控制臂（TX 对照）**：要保留 ReBAR 的 pair/Stage B/明交棒但跳过
解锁事务，写 `rebar_then_tx = false`，或在盘根放零字节 `\tx-rebar-only.txt`
（纯 marker 盘用；两者语义相同，且与 `\tx-rebar-then-tx.txt` 互斥）。旧盘
若没有任何 `rebar_then_tx` 配置，活动 ReBAR 臂现在默认落入 TX；需要旧
rebar-only 行为必须显式设上述控制臂。单独的 TX-only 对照就是“不加 `rebar`
臂”的普通 TX；零写手术负控是 `agitate_only`（见 FAQ）。

> **日志档位适配（2026-12-16）**：
> - `quiet`：控制台白名单保留 ReBAR/ACPI 的识别、阶段边界、裁决、拒绝与
>   回滚/FAIL 行（`REBAR-AUTO`、`REBAR: BEGIN/FINAL/claimed/SBR complete`、
>   `REBAR-PLACE: REFUSED/FAILED/CRITICAL/rollback verified/placed`、
>   `ACPI-AUTO: tier armed/PASS/FINAL/REFUSED/FAIL/WARNING`、
>   `ACPI-PATCH: WRITE arm/PASS/FINAL/REFUSED/INI-REFUSED/FAIL`、
>   `ACPI-SCAN: READ-ONLY tier armed/report written`、`ACPI-DUMP: done` 等）；
>   逐写/逐表/逐候选细节仍在 `\loader.log` 文件中。
> - `ultrafast`：在 quiet 基础上直接**跳过** ReBAR/ACPI 的逐步骤细节日志
>   （BAR 扫描、桥/兄弟 BAR 逐项读写、ceiling/规划细节、ACPI TABLE/CAND/
>   edit/report 行），同时跳过事务的纯诊断明细（DETACH PRE/POST-DISCONNECT
>   协议盘点、GPU-SBR bookkeeping 逐 BAR 清单、NATIVE-GOP 常规成功行、
>   DMA-PATH/MEMMAP 转储、DMA 分配/Portal/FWSEC 布局与引导前导细节、
>   booter 采样器逐次邮箱/DMEM 词、CHAIN-BOOT 逐项列表等），只保留阶段
>   摘要、读回/裁决、拒绝/回滚/FAIL 与锚点 flush；读回成功判据本身一条不少
>   （selector、WPR2/POST-BOOT、BOOTER-AUDIT、金丝雀、HANDOFF-OUT 均保留）。
>   无 `acpi_patch` 臂时既不转储也不生成 `\acpi\` / `acpi-dump` 文件（只有
>   `acpi_patch = scan` / `\tx-acpi-patch.txt mode scan` 会在 CONFIRM 后做
>   原始表转储）。

总强制诊断臂：`rebar = 11/9` + `rebar_force`（或 `\tx-rebar-force.txt`）
无视所有 rebar 风险判据（Stage B 放置/扩窗、floor==0、
supported-mask），强制走 Stage A 的纯 XVE pair 写；用于隔离“判据 vs 平台”。
它会把 D#324 的 `floor==0` 挂死形状也放行，日志出现 `REBAR: FORCE`。
挂了完全断电，不在同会话重试。fit 预检（`PLATFORM-*`）固定常开只读，
不是控制项，`rebar_fit` 键已移除。

已验证机器的快速诊断盘：

```ini
i_know_what_i_am_doing
output = ultrafast
```

## 实现说明

- 解析器/模式表在 workspace 成员 `txini/`（no_std + alloc，romcore 模式），
  host 测试直接跑真码（51 用例：BOM/编码/行尾/CRLF 行号/重复键含
  `acpi_patch_method`/冲突/档位告警/越界/rebar 形状/console 家族与
  `console_auto_ms` 边界/旧 `no_console` 折叠与冲突）。
- loader 侧 `loader/src/config.rs`：boot 最先 `config::init()`（logger 之前，
  静默采集），logger 起来后回放 `INI-WARNING:` / `INI-REFUSED:`；拒绝 =
  GPU 零写入、交回固件 boot manager。
- 内容臂的 ini 值重组为 `\n` 连接的字节流喂给**原有站点解析器**——两套
  配置方式共享同一套语义判定，不存在第二套解析。
- 冲突检测在 `txini::resolve` 内以 marker 探测闭包注入，与固件 I/O 解耦。
