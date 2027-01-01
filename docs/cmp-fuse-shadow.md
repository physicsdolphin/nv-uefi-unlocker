# CMP 40HX 最小 PCIe Gen3 volatile fuse-shadow 阶段（TU106，2026-12-25）



> **状态：离线实现 + host/mock 测试全绿；未接触真机；实机验证待门控的 10de:1f0b / 1e09 硅片轮。**
>
> **2026-12-31 扩围（#488 后续）**：`cmp_gen3` 的身份门从 40HX-only 扩到
> CMP 40HX `1f0b` + CMP 50HX `1e09`（同 TU10x 六写载荷/宿主路径，`bar_ready`
> 接受 TU102 die `0x162`）；CMP 30HX `2189` 由标准 TU11x 四门 Gen3 流程承接
> （不需要 TU10x 载荷）。三者之外的设备仍零写拒绝。

> 上游 Cyridd/cmpunlocker 的 Gen3/fuse-shadow 路径有实机证据，但**本仓自产的

> falcgen 六写（six-write stackpivot）3-gate 载荷（SHA-256 `237cb5b0…`）与本

> loader 宿主阶段尚未在 1f0b 上点火**。本项目按安全宪法：默认关闭、仅 `10de:1f0b`、

> 写后读回、FEAT 与三扇 PLM 门全部保持打开（不关门）、失败不交棒、绝不在同会话重试。

>

> 本轮**严格收窄范围**：只做最小 PCIe Gen3 fuse-shadow 阶段。**明确 deferred

> （本 cut 不实现）**：FLOORSWEEP_PLM、+2 SM / TPC 开核、RT/TTU、SM_SPEED_SELECT

> 清零、PCI Device ID swap、Windows/Linux 驱动侧策略。上述 deferred 项在代码与

> 测试里都保持"只恢复快照、不挪用"。



## 0. 一句话



CMP 40HX（`10de:1f0b`，TU106）在 `DISABLE_SW_OVERRIDE` 锁存下把三条 Gen3 禁用

fuse-shadow 读作 `1`，主机直写无效；先用 falcgen 的六写 payload 在 heavy-secure

Booter 里打开 `FEAT_PLM`（供宿主写 selector）和 `DEBUGCTRL_PLM` / `XVE_B_PLM` /

`XP3G_PLM0`，并把 WPR2 放倒。Booter 完成后，loader 沿用既有 selector 阶段在

`FEAT_PLM` 下写 SS0/SS1 并读回，随后按本仓 2026-11-08 keep-open 默认保持

`FEAT_PLM` 打开交棒（不写关闭；旧重锁曾诱发 #99 驱动 init PF FLR）；随后在交棒之前运行 fuse-shadow 宿主阶段：重感应 Row 0/1 清锁存、设

`EN_SW_OVERRIDE=1`、恢复安全影子、把三条 Gen3 禁用影子清 0、写 XVE/XP/XP3G

Gen3 策略与 `LnkCtl2.TLS=3`，全部读回验证；所有 PLM 门（FEAT + 三扇 Gen3 门）保持打开交棒（不执行关门写）。

全程不写 `FUSE_WDATA`（`0x02100c`）、不发 `CMD_WRITE`（2），不烧 OTP。



## 1. 范围与 defer 清单



**本轮在范围内：**



- EFI loader 的宿主阶段（`loader/src/cmp_fuse_core.rs` 纯逻辑 +

  `loader/src/cmp_fuse_host.rs` UEFI 适配）与最小 Gen3 流程。

- falcgen `--gate cmp40hx`（别名 `40hx`/`cmp-gen3`）TU102 六写（six-write stackpivot）全解锁（SS+Gen3）载荷

  及其 pin（falcgen golden / assets 差分表 / release maker）。

- 配置臂 `cmp_gen3`（tx.ini / marker）、仅 `10de:1f0b` 的身份门、默认路径不动；armed 时默认 payload 固定为上述 TU10x 六写 `\v67-cmp40hx-gen3.bin`。

- 最小测试矩阵：happy path、预检拒写、sense 超时/坏 ctrl、影子恢复失败、

  shadow verify 失败、policy 不可读、capability 不持久、native 完成态不符、

  TLS 条件、宿主阶段与错误路径均不写任何 PLM 门（keep-open 交棒）、六写

  payload 链不改 FEAT/门、终端 cleanup 不重锁。



**明确 deferred（不在本 cut，禁止顺手带入）：**



- `FLOORSWEEP_PLM`（`0x0210dc`）不开、不读、不做 +2 SM / TPC 开核

  （`OPT_TPC_GPCx_DISABLE`、`DEFECTIVE`、`DISABLE_CP`、`CTRL_OPT` 影子保持原值）。

- RT/TTU：不写 `OPT_SM_TTU_EN`（`0x021168`），保持快照恢复后的原值。

- `OPT_SM_SPEED_SELECT_*`（`0x0217d4..0x0217ec`）：不清零，保持原值。

- PCI Device ID swap（`OPT_DEVID_SW_OVR_DIS` / `OPT_PCIE_DEVIDA/B`）：本阶段不写，
  由独立可选 `devid_swap` / `tx-devid-swap.txt` 阶段在 TPC/CMP 之后执行（覆盖
  TU10x 20 系/CMP 40/50HX 与 TU11x 16 系/CMP 30HX；默认 OFF；不引入
  `cmp_devid_swap` 键）。详见 `docs/tx-ini.md` 的 `devid_swap` 行。

- 驱动侧策略（RMPcieLinkSpeed / Linux modparam / GSP 策略等）：不做。

- Linux `linux/preboot/` 路径、共享 crate / 新 workspace 成员：不做。



## 2. 上游来源与许可



行为移植自 **Cyridd/cmpunlocker**（HEAD `5ab796e`，MIT）：

`windows/efi-rust/core/src/gen3.rs`、`core/src/state.rs`、

`core/src/transaction.rs`、`app/src/unlock.rs`、`app/src/gen3.rs`、

`core/tests/gen3.rs`，以及研究档 `docs/how-it-works.md`（§ PCIe Gen3 unlock）、

`docs/research/PCIE_GEN3_CMP40HX_RESEARCH.md`、`docs/rt-cores.md`。



本项目整体 GPL-2.0-only；本模块为独立 Rust 实现 + 行为等价移植，不复制上游

代码文件。上游最新 `gen3.rs` 把 Gen3 扩展成 4 门（含 `FLOORSWEEP_PLM`）并包含

RT/TTU、speed-select、+2 SM/TPC、DEVID swap；本仓按业主本轮指示**只取最小

Gen3 核心**，对应上游研究档中 Gen3 基础序列的 3 门集合

（`0x0210e0`/`0x088ab4`/`0x08e1b0`）。



## 3. 机制与门集合



主机在 `DISABLE_SW_OVERRIDE` 锁存下无法直接改写 Gen3 禁用影子。三条禁用影子：



| 影子 | 偏移 | stock CMP 40HX |

|---|---|---|

| `OPT_DISABLE_GEN3_SPEED` | `0x021250` | `1` |

| `OPT_PCIE_BOOT_GEN23_DISABLE` | `0x02157c` | `1` |

| `OPT_PCIE_BOOT_GEN3_DISABLE` | `0x021580` | `1` |



`DEBUGCTRL`（`0x021060`）bit 5 = `0x20` 触发 fuse Row 0/1 以零重感应（清

`DISABLE_SW_OVERRIDE` 锁存），随后 `EN_SW_OVERRIDE`（`0x021040`）= `1` 使软件

覆盖生效；重感应会清掉一些安全影子，所以宿主阶段必须先快照 960 个影子

（`0x021100..0x021ffc`），在 `EN_SW_OVERRIDE=1` 下按快照恢复，再只清三条

Gen3 禁用影子。



三扇 PLM 门（falcgen 载荷在 heavy-secure 里写 `0xffffffff`；host 不关门，

保持 open）：



| 门 | 偏移 | 作用 |

|---|---|---|

| `DEBUGCTRL_PLM` | `0x000210e0` | 保护 `FUSE_DEBUGCTRL` / sense 控制 |

| `XVE_B_PLM` | `0x00088ab4` | XVE/XP Gen3 策略与链路寄存器 |

| `XP3G_PLM0` | `0x0008e1b0` | XP3G 域 |



**本 cut 不开 `FLOORSWEEP_PLM`（`0x000210dc`）**，因此 floorsweep 影子

（TPC/TTU 等）不纳入覆盖写范围。`FEAT_PLM`（`0x00409650`）由同一六写载荷打开

（写 1），供宿主 selector 阶段写 SS0/SS1；随后保持 open 交棒（不写回）

且读回验证。



## 4. falcgen 全解锁（SS+Gen3）默认六写载荷



**默认 payload 类型选择**：CMP 40HX（`10de:1f0b`）使用 **TU10x 六写

（six-write stackpivot）** 作为 gen3/全解锁阶段的默认 payload 类型。生成

命令（离线、纯函数，可直接生成）：



```bash

cd tools/falcgen

cargo run -- synth --gate cmp40hx --out v67-cmp40hx-gen3.bin

```



`--gate cmp40hx`（别名 `40hx`、`cmp-gen3`；`--family` 默认即 tu102）复用

proven TU102 `--gate six` 文法（six-stackpivot 终端，TU106 台架 2026-12-03

FIELD-GREEN），恰好六写，使用

`synth_six_tu102(&CMP_GEN3_WRITES)`。产物固定为 `0xFA00`（64000）字节，

fill dword `0x4A7`：



- **SHA-256**：`237cb5b014412080036bcdddde85d81ee09855bd801a9f1e5840f41e887640fa`

- **FNV-1a32**（loader 日志用）：`0xab0614e5`

- 与 `assets generate-cmp-gen3` 产物逐字节一致；`tools/falcgen/tests/goldens.rs`

  钉 SHA + 6 写链，`tests/recipes6_probe.rs` 的 ignored

  `cmp_gen3_six_write_replays_and_leaves_feat_and_gates_open` 用解释器验证六写

  顺序、D27 PRI cleanup、终端不碰 FEAT/三扇门；`assets/src/payload.rs` 存 50 个

  差分字（fill `0x4A7`），`build_pinned_cmp40_gen3()` 自校验 SHA。



完整写链（**仅六写**；无 SS0/SS1、无 FEAT stock close、无 FLOORSWEEP）：



```text

0x00409650 <- 0xffffffff   # FEAT_PLM open（宿主随后写 SS0/SS1，保持 open 交棒）

0x000210e0 <- 0xffffffff   # DEBUGCTRL_PLM

0x00088ab4 <- 0xffffffff   # XVE_B_PLM

0x0008e1b0 <- 0xffffffff   # XP3G_PLM0

0x001fa828 <- 0x00000000   # WPR2_HI down

0x001fa824 <- 0x1ffffe00   # WPR2_LO down（8 GiB FRTS 窗）

```



说明：



- 写 1 打开 `FEAT_PLM`；写 2..4 打开三扇 Gen3 门；写 5..6 放倒 WPR2。

- **SS0/SS1 不占 payload 槽位**：`FEAT_PLM` 打开后宿主可写 selector；既有

  loader selector 阶段写 `SS0=0x88888888` / `SS1=8` 并读回验证，随后

  `FEAT_PLM` 保持打开（本仓默认门开交棒，三扇 Gen3 门也不关；见 §9.6），满足

  `check_native_full` / `probe_post_console` 的 open 期望。`verify_execution_tu10x`

  走既有 shape B（payload 只开 PLM 未写 selector → 宿主 selector 阶段写）。

- 六写使用 proven six-stackpivot 终端（`0x5FF -> 0xD27 -> 0x1CDD -> 0x7C43/0x7D34`）：

  只做 PRI cleanup（`0xD200=0`, `0xD100=0x8E18`, `0xD200=0xC2`, `0xD100=0x8E08`,

  `0x1000=0`, `0x10100=0x101`）+ mailbox 发布 + halt；**不触碰 `FEAT_PLM`，也不

  触碰三扇门**，四者均保持 `0xffffffff` 并原样交棒。ignored

  recipes6_probe replay 与 `sim/tests/cmp_fuse.rs` 都显式验证。

- **本 cut 不开 `FLOORSWEEP_PLM`（`0x000210dc`）**；`assets` 测试显式断言该地址

  及 SS0/SS1 不出现在 payload 中。



## 5. 配置与身份门



- tx.ini 布尔键 `cmp_gen3`（等价 marker `\tx-cmp-gen3.txt`），**默认 OFF**。

  键与 marker 同时出现 = `INI-REFUSED`（txini 冲突表）。

- **仅 `10de:1f0b`**：`cmp_gen3` armed 时若枚举到的 GPU 不是 `1f0b`

  （包括 consumer TU106 `1f06`/`1f07`、`2189` 等），日志打印

  `CMP-FUSE: REFUSED - ... not the CMP 40HX (10de:1f0b); zero writes`，该卡

  `NotAttempted`，零写跳过。未 armed 时 `plan` 返回 `Off`，不产生任何额外 I/O。

- 还需 `--features tx` 构建、asset family 为 `tu10x`；diag-only 构建 armed 时

  拒绝（`requires the tx build`），零写跳过。

- armed 时**只**从 U 盘根读取 `\v67-cmp40hx-gen3.bin`，要求长度恰为 `0xFA00`

  且 SHA-256 等于上面的 pin；缺失、不可读、长度/SHA 不符一律拒绝、零 GPU 写。

  默认（未 armed）路径完全不变：仍按既有规则选 `\tu10x-no-ss.txt` /

  `\tx-relock.txt` / `\v67-direct-ss.bin` / `v67-{family}-four-plm.bin`，不碰

  CMP 载荷。

- 本阶段**没有** `cmp_devid_swap` 键/marker（出现时 txini 按未知键 warning）；DEVID 交换由独立的 `devid_swap` / `tx-devid-swap.txt` 可选阶段承担。



## 6. 事务集成位置



`loader/src/tx.rs`：



1. claim/guards 之后、Booter 点火之前：不抓门快照（本实现不对门做任何关闭写）。

2. Booter 运行 + `verify_execution_tu10x`（六写 payload 只开 FEAT_PLM、未写

   selector → 走既有 shape B：PLM open、SS factory，返回 Ok，由后续宿主 selector

   阶段写 SS0/SS1）。

3. 既有 selector 阶段在打开的 `FEAT_PLM` 下写 `SS0=0x88888888` / `SS1=8`

   （`write_selector` 逐笔读回判定）；随后既有 Turing FEAT sweep 在 PLM 仍开时

   采样 0x4096xx 块。

4. **FEAT 与三扇 Gen3 门全部保持打开（不关门）**：按本仓 2026-11-08

   keep-open bench 的默认交棒形态，CMP armed 在 selector 阶段之后不写

   `FEAT_PLM`，也不对三扇 Gen3 门做任何关闭写；历史 #99 反证轮表明旧重锁写

   （`0x409650 <- 0xffffff8f`，硅上 sticky 读回 `0xffffffef`）会诱发驱动 init

   的 PF FLR。`check_native_full` 与 `probe_post_console` 统一期望 open

   `0xffffffff`（默认路径本来的判据）。

5. **fuse-shadow 宿主阶段**：调用 `cmp_fuse_host::run` → `cmp_fuse_core::run`。

   `run` 的 preflight 要求三扇 Gen3 门仍 open、`FEAT_PLM` 为 open handoff

   （native 判据）；成功/失败都不写门；失败时恢复原厂签名后返回 `ECmpFuse`，

   不产生半写交棒、不在同会话重试。

6. **失败/异常路径**（Booter 发射失败、staging 回退、Booter 校验失败、

   `force_continue`、selector 写失败等）：不做任何关门或快照恢复写；PLM 门

   保持 payload 打开后的 open 形态（与成功路径同一 keep-open 语义）。

7. 默认（未 armed）时 `cmp_fuse` 为 `None`，既有 payload 选择、FEAT 期望、

   legacy relock 路径逐位不变；CMP armed 时既有 `\tx-relock.txt` 的 legacy

   FEAT relock 被跳过（CMP 路径统一 keep-open）。



日志前缀统一 `CMP-FUSE:`（英文）：`BEGIN`、`PAYLOAD`、`SHADOWS`、

`RESULT`、`GATE_KEEP_OPEN`、`CHECK FAILED`、`REFUSED`/`ARMED`。



## 7. 宿主阶段流程与读回判据



`cmp_fuse_core::run`（纯逻辑）在 loader 完成 selector 写回且 `FEAT_PLM` 保持

open（`0x409650` 读回 `0xffffffff`，keep-open 交棒）之后运行，按以下顺序执行；**每一步写后读回，

读回是唯一成功判据**。



1. **预检**（任一失败 = `Preflight`，零 fuse 窗口写）：

   - `RunOptions.device_id == 0x1f0b`；

   - `PMC_BOOT_0` 有效：`!bad(boot0)` 且 `(boot0 >> 20) & 0x1ff == 0x166`

     （`bad` = `0xffffffff` 或 `0xbadfxxxx`）；

   - 三扇门全部 `gate_open`（非 poison 且 `v & 0x10 != 0`）；

   - `FUSE_CTRL`（`0x021000`）非 poison、state = IDLE（`(c & 0x1f0000) == 4<<16`）、

     cmd = 0（`c & 3 == 0`）；

   - `FUSE_DEBUGCTRL` 非 poison；

   - `FUSE_WDATA`（`0x02100c`）必须为 0，否则 `WdataNonZero`。

2. **快照 960 个影子**：`0x021100..0x021ffc` 存入调用者提供的

   `shadows: &mut [u32; 960]`。

3. **Row 0/1 重感应**：`DEBUGCTRL |= 0x20`；`FUSE_CTRL = 3`

   （`CMD_SENSE_CTRL`）；轮询 `FUSE_CTRL` 直到 `i > 5` 且 state IDLE，每轮

   `delay_us(10)`，最多 5000 轮；读 `FUSE_CTRL` 为 bad 则 `SenseFailed`，超时

   `SenseTimeout`；成功后写 `FUSE_CTRL = 0` 并要求 `FUSE_WDATA == 0`（否则

   `WdataNonZero`）。**无论 sense 成败**都恢复原 `DEBUGCTRL`。

4. **`EN_SW_OVERRIDE = 1`**。

5. **恢复未屏蔽影子**：遍历 960 个偏移；跳过屏蔽集合（本 cut 仅

   `0x021250`/`0x02157c`/`0x021580`）；跳过 pre 为 `0xbadf*` 或 `0xffffffff`

   的快照；若当前读 != pre，则写 pre 并读回：相等计 `restored`，不等计

   `restore_failed`。`restore_failed != 0` 直接 `ShadowRestore`（严格于上游仅

   计数的簿记——本项目以读回为唯一裁决）。pre 为 0 是合法值：只有 current !=

   pre 时才写回，不因 pre 为 0 而跳过。

6. **清三条 Gen3 禁用影子**：`0x021250 <- 0`、`0x02157c <- 0`、`0x021580 <- 0`。

   **不写** TTU/TPC/speed-select/DEVID 影子；它们已在第 5 步按快照恢复。

7. **读回验证**（不满足 = `ShadowVerify`）：

   - `FUSE_WDATA == 0`；

   - `FUSE_EN_SW_OVERRIDE == 1`；

   - `0x021250 == 0`、`0x02157c == 0`、`0x021580 == 0`；

   - `PRIV_SEC_EN`（`0x021434`）== 1；

   - `GSP_DEBUG_DIS`（`0x02174c`）== 1；

   - `SEC2_SCP_CTL_STAT`（`0x0840408`）与 `GSP_SCP_CTL_STAT`（`0x0110408`）

     可读（非 bad）且 bit 20（`DEBUG_MODE`）== 0（SEC2/GSP 保持生产模式）。

8. **Gen3 策略写**：先读 `XVE_VSEC_HIERARCHY`（`0x088610`）、

   `XP_PL_CYA0`（`0x08c2c0`）、`XP_LINK_CFG0`（`0x08c040`）、

   `XP_PL_LINK_RATE`（`0x08c1c0`）；任一 bad = `PolicyUnreadable`。然后写：

   - `0x088610 = (hier & ~(1 << 12)) | 1`

   - `0x08841c = 0x60b4_ad00`

   - `0x08e120 = 0`

   - `0x08e110 = 1`

   - `0x08c2c0 = cya & ~((1 << 2) | (1 << 3))`

   - `0x08c040 = (cfg & ~0x000c0000) | 0x000c0000`

   - `0x08c1c0 = (pl & ~0x00060000) | 0x00060000`

   - `delay_us(200)`。

9. **LnkCtl2.TLS = 3**（配置空间，GPU 端点 + 上游端口）：

   - 用 legacy capability list 找 PCI Express cap（ID `0x10`、版本 >= 2、

     偏移 <= 0xcc、最大 48 步、循环检测）；读 `cap + 0x30` 的低 16 位。

   - GPU 端点：若 `old & 0x410 != 0` 则拒绝写、返回未设置；若低 4 位已为 3

     视为成功；否则 `write16(cap+0x30, (old & !0xf) | 3)` 并读回验证低 4 位

     == 3（写失败/读回不粘均返回 false）。

   - 上游端口：额外要求 `LnkCap`（`cap+0x0c`）低 4 位 >= 3 且 `LnkCap2`

     （`cap+0x2c`）bit 3（`0x8`）!= 0，否则跳过不写（`port_tls_set=false`）。

   - 与上游一致：GPU/端口 TLS 未设成**不失败整个阶段**（仅报告 bool）；上游

     端口 Gen2-only 时保持不动。本实现比上游多了写后读回验证。

10. **不关闭任何 PLM 门**：`run` 不对 `GATES` 或 `FEAT_PLM` 做写操作；宿主

    阶段结束时四扇门保持 `0xffffffff`（host 日志以 `GATE_KEEP_OPEN` 逐门读回

    记录）。

11. **最终能力/原生态验证**（四扇门保持 open）：

    - `XVE LCAP`（`0x088084`）可读且低 4 位 >= 3；`XVE LCAP2`（`0x0880a4`）

      可读且 `& 0x8 != 0`，否则 `CapabilityNotPersistent`；

    - `check_native_full`：BAR 仍 ready；`FEAT_SS0`（`0x409664`）==

      `0x88888888`；`FEAT_SS1`（`0x40966c`）== 8；`WPR2_HI`（`0x1fa828`）== 0；

      `WPR2_LO`（`0x1fa824`）== `0x1ffffe00`；`SEC2_CPU`（`0x840100`）bit 4

      halt 置位；`SEC2_MBOX0`（`0x840040`）== 0；`FEAT_PLM`（`0x409650`）==

      `0xffffffff`（open keep-open 交棒，非 poison）；`GSP_CPU`（`0x110100`）非

      bad 且 bit 4 halt 置位；任一不符 = `NativeState`。

12. **错误路径额外恢复**：`run` 在执行体出错时，只把 `EN_SW_OVERRIDE` 恢复到

    入口值（镜像 Linux `audit_recover_gates`；读回并记

    `en_sw_error_restored: Option<bool>`）；不写任何 PLM 门。成功时

    `EN_SW_OVERRIDE` 保持 1（供后续驱动使用），由 `ShadowVerify` 的读回确认。



**错误码一览**：`Preflight`、`WdataNonZero`、`SenseFailed`、`SenseTimeout`、

`ShadowRestore`、`ShadowVerify`、`PolicyUnreadable`、

`CapabilityNotPersistent`、`NativeState`。`Error::checkpoint()` 提供英文

loader 日志描述。



## 8. 测试与复现



- 纯逻辑 host 测试：`sim/tests/cmp_fuse.rs` 以 `#[path]` 直接 include

  `loader/src/cmp_fuse_core.rs`（无新 crate、无新 workspace 成员）。16 个测试

  覆盖：配置/身份门、载荷 SHA 门、happy path（sense/恢复/三写/策略/TLS/延迟）、

  deferred 影子只恢复不挪用、TLS 条件、预检拒写（门/设备/FUSE_CTRL）、

  WDATA 非零、sense 超时/坏 ctrl、影子恢复失败、ShadowVerify 失败、policy

  坏读、capability 不持久、native 态失败、native 态 FEAT_PLM 必须 open

  （closed/sticky 均拒绝）、宿主阶段与错误路径均不写任何 PLM 门（keep-open

  交棒）、bar_ready、falcgen 六写链 + 终端 cleanup 不重锁 FEAT/三扇门。

- 载荷 pin 自测：

  - `tools/falcgen`：`cargo test`（golden `cmp40hx` SHA + 六写链；ignored

    `recipes6_probe::cmp40hx_six_write_replays_and_leaves_feat_and_gates_open`

    需 `FALCGEN_SEC_DIR` 指向解密 booter 工作区）。

  - `assets`：`cargo test -p assets`（50 词差分表重建 pin SHA）；`assets

    generate-cmp-gen3 out.bin` 与 falcgen 产物逐字节同 SHA。

- 配置测试：`txini` 的 `cmp_fuse_key_default_off_and_fights_its_marker`；

  loader `cargo check -p loader --target x86_64-unknown-uefi --features

  {diag,tx}` 全绿（diag 拒绝 armed，tx 编译宿主阶段）。

- 本仓本轮**未运行任何真机/硬件写入/提权脚本/提交**。



## 9. 设计裁决与已知风险



**裁决（open-gpu-kernel-modules > 上游实现 > 文档 > 记忆）：**



1. **不采用上游 direct-SS 载荷派生**：按业主 2026-12-25 指示改用本仓 falcgen

   的 `--gate cmp40hx`（别名 `40hx`/`cmp-gen3`）全解锁六写 TU102 six-stackpivot 载荷（3 门），loader 只做

   宿主写入，不引入共享 crate/新 workspace 成员，也不在内存里改上游载荷。SS0/SS1

   移到宿主 selector 阶段；`FEAT_PLM` 保持 open 交棒（本仓 keep-open 默认，不采

   上游 stock close 形态）。

2. **3 门最小集合**：保留 `DEBUGCTRL_PLM` / `XVE_B_PLM` / `XP3G_PLM0`，不开

   `FLOORSWEEP_PLM`，不写 TPC/TTU/speed-select/DEVID 影子；deferred 项在测试里

   断言"只恢复不挪用"。

3. **读回严格性**：上游对非屏蔽影子恢复只计数不判失败；本实现要求每笔恢复

   读回相等，任一不符即 `ShadowRestore`。TLS 写入也加读回验证（上游仅看

   `write16` 返回值）。

4. **错误时 EN_SW_OVERRIDE 归位**：上游 Windows 失败路径主要靠门关闭；本实现

   在出错时先把 `EN_SW_OVERRIDE` 还原到入口值（镜像 Linux

   `audit_recover_gates`），不写任何 PLM 门，成功则保持 1。

5. **端口 TLS 非致命**：与上游 `seed_tls_gen3` 一致，GPU/端口未设成不使

   阶段失败（仅 `gpu_tls_set`/`port_tls_set` 报告）；上游端口 Gen2-only 且

   `LnkCap2` 不声明 Gen3 时跳过不写。

6. **所有 PLM 门保持 open（不关门）**：六写 payload 打开 FEAT_PLM 与三扇

   Gen3 门，不写 SS0/SS1；loader 在 selector 阶段之后不写 FEAT_PLM，宿主阶段

   也不对三扇 Gen3 门做关闭写，四扇门均保持 `0xffffffff` 交棒。理由：

   (a) 本仓三族主线已默认门开交棒并经 POST-GOP/系统内读回验证；(b) #99 反证轮

   证明旧 FEAT 重锁写会诱发驱动 init 的 PF FLR，且 Turing 上关 readback 会变成

   sticky `0xffffffef`；(c) 上游关门只是恢复 stock 权限面，不是 override 生效

   的必要条件。`probe_post_console` 与 native check 对 open `0xffffffff` 判定，

   closed/sticky/poison 均报 `NativeState`/NOT intact。风险：XVE_B/DEBUGCTRL/

   XP3G 门开交棒后宿主驱动可写受保护策略/fuse 控制面，首个 1f0b 硅片轮需以

   读回与驱动健康为准（本机 1f07 验证轮先测此形态）。

7. **默认路径保护**：未 armed 时 `plan=Off`，不读 CMP 载荷、不写任何门、不碰

   既有 payload 选择与 FEAT 期望。



**风险 / 未完成：**



- **无真机验证**：本 cut 全部为离线 + host fake 测试；`237cb5b0…` 六写载荷与

  宿主流程尚未在 10de:1f0b 上执行。上游 Gen3 实机证据（3 门基础序列 + 4 门扩展

  的 2026-12-19/24 测试）只支撑机制正确性，不构成对本仓新 payload/代码的已验证

  背书。

- **UEFI 适配层仅编译通过**：`PciIo` 配置空间 DWORD 读 / WORD 写

  （`config_try_read_u32`、`cfg_write_u16_checked`）和上游端口发现（leaf-bus

  检查、capability walk）只在 host fake 上测过；真机固件可能拒绝某些访问，

  届时 TLS 仅降级为 `false`、上游端口可能跳过（不失败阶段），需在日志核对

  `gpu_tls`/`port_tls`。

- **真机失败语义**：任何 `CHECK FAILED` 后门保持 open（不做关门写）、原厂签名

  已复原、事务按普通失败退出；遵守宪法 STOP/异常后完全断电，不在同会话重试。

- **后续扩展**：+2 SM/TPC、RT/TTU、SM_SPEED_SELECT 需在独立范围决定后重新加入
  （会涉及 `FLOORSWEEP_PLM` 门、对应 payload 槽位/新 SHA 与更多读回判据），本
  cut 刻意未预留任何启用写入；DEVID swap 已由独立可选 `devid_swap` 阶段实现
  （不在本阶段内）。


## 10. 本地 RTX 2070 反向 TPC 探针（opt-in，2026-12-25）

新增一个**默认关闭**的本地 `10de:1f07`（RTX 2070 TU106）反向 TPC fuse-shadow
探针，用于在系统内只读核验默认 one-shot pipeline check 的 36→34 SM 判据。开关为 U 盘
根目录 `\tx-tpc-probe.txt`；未 armed 时路径不变，非 `1f07` 在零写预检阶段直接
拒绝。它要求已由 8 门组合 payload（`FEAT_PLM` + 3 Gen3 + `FLOORSWEEP_PLM` +
3 PMGR，SHA-256 `91065d95…`；2026-12-25 起为 **20 系默认 payload**
`v67-tu10x-four-plm.bin`）打开全部 8 扇 PLM 门。

流程与上游 `PCIE_GEN3_CMP40HX_RESEARCH.md` 的 Row-0 分析对齐：

1. 预检：`BAR` ready、所需 PLM 门 open、`FUSE_CTRL` IDLE/CMD=0、`DEBUGCTRL`
   可读、`FUSE_WDATA=0`；要求基线的 `STATUS_OPT_TPC_GPC0..2` 给出 18 TPC /
   36 SM 且 GPC0.TPC0 未关。
2. 快照 `0x021100..0x021ffc` 共 960 个 32 位 fuse-shadow 寄存器。
3. `DEBUGCTRL |= 0x20` + `FUSE_CTRL=3`（`CMD_SENSE_CTRL`）重感应 Row 0/1 为
   零，随后恢复 `DEBUGCTRL`、置 `EN_SW_OVERRIDE=1` 并立即读回确认。
4. 恢复非屏蔽影子。**两个不可覆盖的 Row-0 影子** `PRIVKEY_ACC_DIS`
   （`0x021324`，stock 0x4）与 `SFK_ACC_DIS`（`0x0215a8`，stock 0x1）会被
   sense 清为 0，且在 `EN_SW_OVERRIDE=1` 下写回被硬件忽略；上游实测此状态为
   预期且驱动可正常初始化。探针只读回核对这两个地址的零值，不把它们写成
   恢复失败；其余非屏蔽影子仍严格读回，不一致即 `ShadowRestore` 并记录失败
   的 `offset/pre/after`。8 个 Row-0 安全影子（含 `PRIV_SEC_EN`、`GSP_DEBUG_DIS`）
   必须恢复为原值。
5. 目标反向写：`OPT_TPC_GPC0_DISABLE`（`0x021760`）与 `CTRL_OPT_TPC_GPC0`
   （`0x021838`）的 bit0 置 1；读回要求 `STATUS_OPT_TPC_GPC0` 低 6 位由 0
   变 1、GPC1/GPC2 不变、活动 TPC 18→17（SM 36→34）、`FUSE_WDATA=0`、
   `EN_SW_OVERRIDE=1`、`PRIV_SEC_EN=1`、`GSP_DEBUG_DIS=1`、SEC2/GSP
   `SCP_CTL_STAT.DEBUG_MODE=0`，8 扇 PLM 门保持 open。
6. 错误路径：回滚目标 OPT/CTRL 影子并读回；Row-0 sense 之后**保持
   `EN_SW_OVERRIDE=1`**（写回 0 会把已恢复的安全影子打回 sensed-zero 状态），
   sense 之前失败才恢复入口值；随后走 `ETpcProbe` 统一 unwind，同会话不重试。

**首轮真机（2026-12-25）**：8 门 payload 与 SS 解锁全绿后，探针在步骤 4 报
`ShadowRestore`（`restored=8 failed=2`），未执行目标 TPC 写。日志数字与上游
21 个变化偏移完全吻合：8 个安全影子恢复成功、7 个 `badf*` 与 4 个 `0xffffffff`
被跳过、2 个不可覆盖影子（`0x021324=0x4→0`、`0x0215a8=0x1→0`）被旧代码误判为
写回失败。修复后 host fake 覆盖 8 安全影子、2 个不可覆盖影子、失败偏移日志及
sense 后 `EN_SW_OVERRIDE` 保持；`sim` 全测试通过，loader tx EFI 重建部署
（SHA-256 `82c3af1b…`）。该轮失败后 FLR 读回未证实，按宪法需完全断电后再做
下一轮实机验证。

**第二真机（2026-12-25，修复后全重启）**：8 门 payload、SS 解锁、反向 TPC
探针与 Windows 接管全绿；GPC0.TPC0 关闭后活动 TPC 18→17 / SM 36→34，
`EN_SW_OVERRIDE=1`、8 安全影子恢复、2 不可覆盖影子为 0，8 门全部保持 open。
系统内 CUDA 驱动属性与 PTX `%smid` 执行覆盖均认证 `driver_sm_count=34` /
`distinct_smid_count=34`（`tools/bench/cuda_sm_probe.py`）；ssdiag 0.8.36 起
把 OS 侧 `0xbadf1100`（`XP3G_PLM0`）归为 `UNREADABLE`，不判 `CLOSED`，EFI 阶段
读回仍为 `0xffffffff`。

**可变目标（`sm=N`）**：`\tx-tpc-probe.txt` 支持在说明文字之外加入一行
`sm=<N>`（默认 34）。N 必须为 `18..=34` 的偶数；探针按
`disabled_tpcs=(36-N)/2` 将禁用 TPC 均匀分配到 GPC0..2，每 GPC 用低
`n` 个 TPC 的掩码 `(1<<n)-1` 写入对应的 `OPT_TPC_GPCx_DISABLE` 与
`CTRL_OPT_TPC_GPCx`。例如：
- `sm=34` → `masks=[1,0,0]`，1 个 TPC 禁用，17 TPC / 34 SM；
- `sm=18` → `masks=[7,7,7]`，9 个 TPC 禁用，9 TPC / 18 SM；
- `sm=20` → `masks=[7,7,3]`，8 个 TPC 禁用，10 TPC / 20 SM。

读回判据改为逐 GPC 核对：`STATUS_OPT_TPC_GPCx[5:0] ==
(OPT|CTRL)[5:0]`、各 GPC 的 `after + disabled == before`、总活动 TPC×2 等于
目标 SM；任一项不符即 `VerifyTarget` 并回滚三个 GPC 的掩码。无 `sm=` 键的旧
marker 文本保持默认 34 SM。默认 `ssdiag` one-shot pipeline check 接受任一一致的
反向目标；原 `--pipeline-check=18`（或 `34` 等偶数）的精确活动 SM 数断言已随
`--pipeline-check` 选项移除。

**TU10x die 布局与矩阵视图（ssdiag 0.8.38/0.8.39，2026-12-25）**：Turing 共五种
die，全部为 1 TPC = 2 SM，但分两种 GPC 宽度：TU102 `0x162` = 6 GPC×6 TPC
= 72 SM、TU104 `0x164` = 6×4 = 48 SM、TU106 `0x166` = 3×6 = 36 SM、TU116
`0x168` = 3×4 = 24 SM、TU117 `0x167` = 2×4 = 16 SM。默认 `ssdiag`
one-shot pipeline check 现按 `PMC_BOOT_0[31:20]` 识别 die，读取该 die 的全部
物理 GPC，并按 `STATUS_OPT_GPC`/`STATUS_OPT_TPC_GPC` 输出每个 GPC×TPC 的方块
矩阵（4-TPC/GPC 的 TU104/TU116/TU117 忽略恒置 1 的 STATUS[5:4]），同时保留
`OPT/CTRL` 原值与 `PTOP_FS_STATUS(0x022470)` 只读读回；原 `--pipeline-check=N`
选项及其目标断言已移除。

**OFF 与 DEF 分类（0.8.39，2026-12-25）**：分类规则照上游 CMP 40HX 的
`safe = opt_dis & (defective | disable_cp)`——上游解锁只清 `opt_dis` 中
`DEFECTIVE|DISABLE_CP` 为 0 的位。故 `STATUS_OPT_TPC_GPC` 置位（TPC 关）时：
命中 `OPT_TPC_GPCn_DEFECTIVE` 或 `OPT_TPC_GPCn_DISABLE_CP` 的位是受保护缺陷，
矩阵显红 `[DEF]`；否则为主动/SKU/OPT+CTRL 屏蔽，显黄 `[OFF]`。矩阵上方以
逐 GPC 对齐表打印 `STATUS`/`OPT`/`CTRL`/`DEFECTIVE`/`DISABLE_CP` 原值（每行
一个 GPC，其后为 `STAT_GPC` 与 `PTOP_FS_STATUS`）。TU106 当前 stock 36 SM 样本
三个 GPC 全 `[ ON]`；18 SM 反向样本 `STATUS/OPT/CTRL=[7,7,7]` 且
DEFECTIVE/DISABLE_CP 全 0，应显示 9 个黄 `[OFF]`、0 个 `[DEF]`。

**18 SM 实测观察（2026-12-25）**：EFI 阶段 `masks=[7,7,7]` 写入与读回均成功
（GPC0..2 的 `STATUS/OPT/CTRL=0x7`，9 TPC / 18 SM，8 门 open，Windows 链式
交棒完成），但进入 Windows 后显示驱动无法正常初始化（偶见部分锁屏/鼠标指针）。
矩阵视图直接显示该 mask 是每个 GPC 关闭连续低三位 `TPC0..2`、保留 `TPC3..5`；
需进一步核对 Turing 的 TPC→PES/PPC 映射/拓扑寄存器（如 `0x502608`/`0x500c30`）
及是否出现空 PES 路径，尚未定因。

**休眠/睡眠边界（2026-12-25 实测风险）**：反向 TPC fuse-shadow 与 8 门/SS
解锁一样是**易失状态**，不做休眠恢复契约。业主在 36→34 SM 状态下休眠恢复时
出现内核态卡死、GPU 多次 TDR 失败并蓝屏重启。因此实验轮必须：① 只在完整
关机/冷启动后重放；② 测试期间禁用睡眠/休眠（`powercfg /h off` 或至少不触发
S3/S4）；③ 写入完成进入 Windows 后直接完成读回与 CUDA 校验，随后完整重启恢复
原厂 36 SM，不在降 SM 状态下长期运行或休眠。该限制只影响易失实验状态，不改变
固件/NVRAM。

## 11. 20 系默认全门 payload 与 TPC 解锁/锁回配置（2026-12-25）

### 11.1 默认与可选金标（TU10x）

TU106 台架 24 SM 全流程验证通过（`STATUS/OPT/CTRL=[0x5,0x5,0x5]`，12 个活动 TPC
= 24 SM，6 个主动屏蔽位与 0 个缺陷位，SS/PLM/ReBAR 全 PASS）后，**12 写全门载荷**
（历史文件 `v67-tu10x-four-plm.bin`，SHA-256 `91065d95…`，FNV-1a32 `0xa3e49685`，
fill `0x00000cbd`）成为 20 系 `tu10x` 族（TU102/TU104/TU106）的默认 payload；
TU116/TU117 属独立 `tu11x` route，仍用自有的 `v67-tu11x-four-plm.bin`。

制盘仍允许选两套已钉金标之一（`release/make-usbroot.{ps1,sh}` 的
`-Tu10xPayload all-gates|ss` / `--tu10x-payload all-gates|ss`）：

- `all-gates`（默认）：12 写全门镜像 `91065d95…`，`tpc_unlock`/`tpc_lock` 与
  `tx-tpc-probe.txt` 必需（8 扇 PLM 门全开，其中 TPC 阶段强校验 `FEAT_PLM`/
  `DEBUGCTRL_PLM`/`FLOORSWEEP_PLM`）。
- `ss`（保守选项）：历史 `--gate ss` 2 写镜像 `b0ec9029…`，FNV-1a32
  `0xeaaacf5a`，只写 `FEAT_PLM=0xffffffff` + `WPR2_HI=0`；不打开额外 PLM 门，
  由 host 写 SS0/SS1（loader shape B）。

接线点：

- `falcgen`：`TU10X_DEFAULT_SECONDARY_WRITES` / `preset_tu10x_default()` /
  `synth_tu10x_default()`；`tests/goldens.rs` 钉死两套金标的 SHA 与写链顺序。
- `assets`：`V67_TU10X_PAYLOAD_SHA256` 指向 `91065d95…`，`build_pinned_tu102()`
  逐字节重建该镜像（159 个差异字）；旧 `--gate ss` 镜像 `b0ec9029…` 保留为
  `V67_TU10X_SS_PAYLOAD_SHA256` 历史金标与 `build_pinned_tu102_ss()`；
  `assets generate-tu10x [--golden all-gates|ss] [out.bin]` 输出所选镜像，
  文件名仍为 `v67-tu10x-four-plm.bin`。
- `release/make-usbroot.{sh,ps1}`：按所选金标生成并回读校验对应 pin，选择写入
  `nvuu-stick.json` 的 `tu10x_payload` 字段；显式指定变体但构建族不含 `tu10x`
  时报错。
- loader：`FNV_TU10X=0xa3e49685` 与 `FNV_TU10X_SS=0xeaaacf5a` 双 pin，日志标明
  匹配的是哪套金标；若 `tpc_unlock`/`tpc_lock`/`tx-tpc-probe.txt` 已武装而盘上
  是 `ss` 旧金标，loader 对 TPC-EDIT 仅**禁用可选 TPC 阶段**（零 TPC MMIO 写），
  用旧金标继续基础 SS 解锁；`tx-tpc-probe.txt` 等独立探针臂仍在任何 GPU 事务前
  直接 `REFUSED` 并跳过该卡。
- `cmp_gen3` 使用独立的 `v67-cmp40hx-gen3.bin`（`237cb5b0…`），不受该选项影响；
  40 系 `ad102` 路径没有金标选项，保持原四写 `v67-ad102-four-plm.bin`。

写链（执行顺序）：

1. 固定 pivot 前缀：`FEAT_PLM 0x00409650 = 0xffffffff`、`SS0 0x00409664 = 0x88888888`
2. 次级 10 写：`SS1 0x0040966c = 0x8`、`DEBUGCTRL_PLM 0x000210e0 = 0xffffffff`、
   `XVE_B_PLM 0x00088ab4 = 0xffffffff`、`XP3G_PLM0 0x0008e1b0 = 0xffffffff`、
   `FLOORSWEEP_PLM 0x000210dc = 0xffffffff`、`PMGR_E5C8_PLM 0x0000e5c4 = 0xffffffff`、
   `PMGR_E2B0_PLM 0x0000e2b0 = 0xffffffff`、`PMGR_E2B4_PLM 0x0000e2b4 = 0xffffffff`、
   `WPR2_HI 0x001fa828 = 0`、`WPR2_LO 0x001fa824 = 0x1ffffe00`

即 8 扇 PLM 门全开 + SS0/SS1 + WPR2 关闭；host 侧 SS 选择器阶段沿用原逻辑。

**参考出处**：TU102 V67 载荷几何承自 `nlzy/turing-unlock` 金标
`b0ec9029…`（`--gate ss`，保留于 `build_pinned_tu102_ss`）；12 写扩展链由本仓
`falcgen` 离线合成（`preset_tu10x_default`），并经 TU106 台架 2026-12-25
24 SM 全流程读回验证。上游 `Cyridd/cmpunlocker`（HEAD `5ab796e`，MIT）提供
CMP 40HX fuse-shadow 方法学与 TPC 分类依据（见 §2、§10、§11.2）。

### 11.2 TPC 解锁/锁回

新增 host 侧 TPC fuse-shadow 编辑阶段（`cmp_fuse_core::run_tpc_edit`），
支持 `tx.ini` 与 legacy marker：

- `tpc_unlock` / `\tx-tpc-unlock.txt`：
  - `all-off`（或空 marker）= 只解锁主动/SKU 屏蔽 `[OFF]`，保留缺陷 `[DEF]`；
  - `all-off-def` / `all-off+def` / `all` = 连同 `[DEF]` 一起解锁（显式风险臂）；
  - 显式位置如 `GPC1.TPC4,GPC2.TPC0` = 只解锁这些位置（清 OPT/CTRL/DEFECTIVE/
    DISABLE_CP 对应位，含 DEF 位置）；可与自动模式混写。
- `tpc_lock` / `\tx-tpc-lock.txt`：显式位置列表，只锁回（置 OPT/CTRL 禁止位），
  不接受自动模式或空值。显式 lock 优先于自动模式：`tpc_unlock = all-off` +
  `tpc_lock = GPCx.TPCy` = 自动解锁全部 OFF，但保留该位置关闭；只有显式
  unlock token 与 lock token 选中同一位置才是冲突（零写拒绝）。
  **整路 GPC 关空自动走两段式 FLR（2026-12-31）**：在 Turing 上若 `tpc_lock` 把某个
  活动 GPC 的全部 TPC 关空（至少还剩一个活动 GPC 有可用 TPC），核心记录
  `lock_emptied_gpcs` 并置 `topology_refresh_pending`，`ring_expected_active_gpcs`
  扣除被关空 GPC；loader 按正常两段式路径执行原厂签名复原→PCIe FLR→
  post-FLR 拓扑复核（并 TU10x Pass 2），失败走 fail-closed 回滚。非 Turing
  或会把所有活动 GPC 都关空仍 `WouldEmptyGpc` 零写拒绝。
- `gpc_unlock` / `\tx-gpc-unlock.txt`：**整 GPC 层解锁（正式两段式路径，2026-12-30）**，
  接受显式 `GPCx` 列表或 `all-off`（`+def`/`:def` 后缀已拒收，空值拒绝）；GPC 与 TPC
  两层正交：本臂只处理 GPC/PES 层，`tpc_unlock`/`tpc_lock` 在其后按解析出的 GPC mask
  处理 TPC 层。`GPCx` 目标必须在 `STATUS_OPT_GPC` 中为关闭态，否则 `InvalidSelection`
  零写；`all-off` 在运行时自动选中所有“`STATUS_OPT_GPC` 关闭且 TPC 行不是全 DEF
  （至少一个健康 `[OFF]` TPC 可恢复）”的整行屏蔽 GPC，全 DEF 整行保持关闭；
  `all-off` 与显式 `GPCx` 可同时写（取并集）。执行时：
  - 清 GPC 级 fuse-shadow（`OPT_GPC_DISABLE 0x021350`、
    `OPT_GPC_DISABLE_CP 0x02122c`、`OPT_GPC_DEFECTIVE 0x0215c4`、
    `CTRL_OPT_GPC 0x02181c`），保留其他 GPC 位；T10 2026-12-25 日志实测
    `OPT_GPC_DEFECTIVE` 本就读 0，只有 `OPT_GPC_DISABLE=0x1`。
  - 清目标 GPC 的 PES shadow（`OPT_PES_DISABLE 0x021690` /
    `OPT_PES_DISABLE_CP 0x021694` / `CTRL_OPT_PES_GPCx`），字段宽度由 TPC
    几何推导 `tpcs_per_gpc/2` clamp 1..3（TU104/TU116/TU117 = 2 PES/GPC，
    TU102/TU106 = 3 PES/GPC），保留 DEF/CP。**#536 修正（2026-12-31）**：
    只清“编辑后至少有一个活动 TPC”的 PES 位；全 DEF/零活动 TPC 的 PES
    （如 TU116 GPC1 的 PES0 = DEF TPC0/1）保留原 disable/CP shadow。
    此前清整 GPC PES 字段会让 FLR 后 DevInit 按空 PES 自行重新 disable
    （`PES_CTRL bit0=1`、`PES_STATUS=0x5`），post-FLR 精确快照比对误报
    `reason=pes-status`。
  - **TPC 层正交且在其后**：`gpc_unlock` 不写 TPC shadow；`tpc_unlock`
    （`all-off` / `all-off-def` / 显式位置）在解析出的 GPC target mask 之后
    执行，`all-off` 覆盖活动 GPC 与已选中整 GPC 的健康 `[OFF]` TPC（保留
    `[DEF]`/CP），`all-off-def` 才连 DEF/CP 一起清。显式 `GPC0.TPC1` 只开
    指定 TPC；`tpc_lock` 优先于自动模式。`gpc_unlock` 只打开 GPC/PES 层而
    不做 TPC 解锁时，`GpcWithoutTpc` 会拒绝零活 TPC 的目标并回滚。**全部
    OFF 真正解锁的标准配对**是 `gpc_unlock = all-off` + `tpc_unlock = all-off`
    （等价显式 `gpc_unlock = GPCx` + `tpc_unlock = all-off`）；`gpc_unlock`
    已选中某 GPC 时，显式 TPC 位置才允许选中该 GPC 的 TPC 位（未配
    `gpc_unlock` 时仍 `InvalidSelection` 零写）。
  - **两段式正式提交**：核心读回四组 GPC 级寄存器、`PTOP_FS_STATUS`、PES、
    `STATUS_OPT_TPC_GPCx` 与活动数，要求 `STATUS_OPT_GPC` 对应位清零；每个
    实际解析出非空 GPC target mask 的 Turing `gpc_unlock` 编辑，以及会把
    活动 GPC 的 TPC 全关空的 Turing `tpc_lock` 编辑（`lock_emptied_gpcs`），
    恒置 `topology_refresh_pending`（后者的期望活动 GPC 数扣除被关空 GPC；
    不再把原地 `GR_TOPO`/`RING_ENUM_GPC` 读回当最终判据；全 die 无 eligible
    整 GPC 时 mask 为空，不单独触发两段式）。TU10x loader 随后：原厂签名
    复原 → PCIe FLR（`EN_SW_OVERRIDE=1` 与 fuse-shadow 跨 FLR 保留，DevInit
    重跑并按新 shadow 锁存 `RING_ENUM_GPC`/`GR_TOPO`/`PPRIV`/`THERM`）→
    post-FLR 复核 `EN_SW/STAT_GPC/OPT/CP/DEF/CTRL/STATUS_TPC/PES/GR_TOPO/
    RING_ENUM_GPC`，全部通过后才读最后一个活动 GPC 的 `GR_GPC_UNIT`
    （接受 `0xbadf1200` 预 OS IN_RESET，拒绝 `0xbadf2025`；跨拓扑失配时不读
    以免 `0xbad00100` PRI ring 卡死）→ Pass 2（BME 重臂、FWSEC 再点火、
    Booter/V67、verify、SS0/SS1、原厂签名复原）→ ReBAR pair / Quadro 重放。
    TU11x 标准流自带 clean post-Gen3 FLR，只需 FLR 后复核拓扑，无需 Pass 2
    （16 系载具是 fuse-shadow/Gen3，不是 FEAT）。**#536 PES 复核与回滚修正
    （2026-12-31）**：post-FLR 的 PES 校验改为按活动 TPC 推导禁用一致性
    （空 PES 可被 DevInit 自行 disable，禁止 disable 含活动 TPC 的 PES），
    不再要求与 pre-FLR 快照逐位相等；4 TPC die 用连续 pair 映射，6 TPC die
    同时接受连续 pair 与 modulo-3 候选映射（后者待 TU102/TU106 真机确认）。
    TU11x post-FLR 复核失败时先检测四门，若 `FLOORSWEEP_PLM` 已被 FLR 关闭，
    走 Turing Pass 2（FWSEC + Booter/V67）重开四门后再恢复 pre-edit
    GPC/PES/TPC shadow → 纠正 FLR → 回读回原拓扑并返回失败；此前 TU11x 无
    Pass 2 路径直接回滚，FLR 后闭合的 `FLOORSWEEP_PLM` 会丢弃 shadow 写入
    （#536 run3/run4 writes=6/5 failures=5/4），跳过纠正 FLR 并留下半恢复
    状态交棒 Windows（Code 12 / ReBAR BAR1=0；CSM on 为已知放大器）。
    `GpcWithoutTpc` 守卫保留：目标 GPC 期望活动 TPC=0
    （例如全 DEF 目标）时拒绝交棒；失败按快照回滚。不需要新 payload：
    TU10x 仍用 8 门 `all-gates` 12 写金标，TU11x 用标准四门金标。
    **20 系是否潜在同类问题（#536 评估，2026-12-31）**：同一套
    `tpc_edit`/`turing_post_flr_check` 逻辑也服务 TU102/TU104/TU106，
    因此“全 DEF PES 被清除后 DevInit 重新 disable、post-FLR 快照误报”是
    Turing 共有的潜在 bug；#415 TU104 未触发只是因为它只有 GPC0.TPC0 一个
    `[DEF]`（PES0 仍有活动 TPC1，两个 PES 都不空）。TU10x 回滚默认已有
    Pass 2 先重开 PLM 门，所以“FLR 后 shadow 写入被 `FLOORSWEEP_PLM` 丢弃”
    在 TU10x 正常 Pass 2 成功时不暴露；若 Pass 2 自身失败，回滚仍可能遇到
    门闭合的残余风险。另 6 TPC die（TU102/TU106）的 TPC→PES 映射仍只有
    连续 pair / modulo-3 两种候选，规划按连续 pair、post-FLR 校验兼容两者，
    留待真机读回确认。
  - **历史负结果保留**：T10 上 `STATUS_OPT_GPC` 可清、TPC 可开，但
    `GR_TOPO`/`RING_ENUM_GPC` 在 host PL0、PRI ring 命令（`0x43`/`0x04`）和
    heavy-secure L3 payload 直写下都保持原厂 5；拓扑字是复位/DevInit 锁存值，
    EFI 原地无写入口（见 `docs/evidence/tu102-t10-gpc0-topology-1225/README.md`）。
    旧 `gpc_unlock` 曾与该 GPC 非 DEF TPC 解锁耦合（20:45 build）导致 Code 43；
    纯 GPC 零活 TPC 交棒会硬挂死（`GpcWithoutTpc` 来源）。**2026-12-29 #415
    修正**：TU104 `10de:1e89` RTX 2060（Palit，`GPC0` 整组禁用）用两段式 FLR
    实证 30→44 SM / 6 GPC（WMMA 2.62×，OCCT 0 errors）；**T10 自身仍不可行**
    （`PCIe DEVCAP bit28=0`，无 FLR）。TU102/TU106/TU116/TU117 的候选路径已
    接入主线，但尚无真机解锁样本。2026-12-30 本机 RTX 2070 TU106 满血 die
    负控验证了 FLR 保留 shadow/EN_SW 与 Pass 2 恢复 FEAT/SS 的机制，证据见
    `docs/evidence/tu106-1f07-two-pass-nc-20261230/`（原负控臂随正式化已移除，
    不再接受该 marker）。
- `ring_enum` / `\tx-ring-enum.txt`：**门控 PRI-ring 重枚举实验臂**（仅
  Turing，必须与 `gpc_unlock` 同用）。在 GPC 影子编辑后若 `GR_TOPO` 与
  `RING_ENUM_GPC` 已匹配预期活动 GPC 数则自动跳过；否则按配置的命名命令序列
  （`gpc3`=`0x43` 枚举 GPC 站、`gpc3_notag`=`0x243`、`all3`=`0x03`、
  `start4`=`0x04` 枚举并启动环、`gpc5`=`0x45`、`all5`=`0x05`，最多 4 步）
  逐笔写 `RING_COMMAND 0x12004c`，有界轮询 CMD bits[5:0] 自清，读回
  `RING_START_RESULTS 0x120050`、`RING_INTERRUPT_STATUS0/1 0x120058/5c`、
  `RING_ENUM_GPC/FBP/LTC/SYS`、`GR_TOPO`、`RING_DEBUG 0x120068` 与
  `GPC_RS_MAP 0x1200c0..`；每步完成后写 0 恢复 BC_GRP bits[9:6] 并读回确认。
  group-selector 读回不符 → `RingRejected`（host/PL0 写被拒的判据）；超时
  `RingTimeout`（不写 selector、不继续）；中断故障或 start connectivity fail →
  `RingFault`（不自动 ACK、不重试）；最终计数仍不符 → `RingCountStale`。
  所有失败走上层 `ETpcEdit` unwind（无同会话重试）。该臂不写 `RING_GLOBAL_CTL`
  复位门/`RING_PRIV_LEVEL_MASK`；`0x409604` 是 PGRAPH CTXCTL HUB `UNITS`
  （`GPC_COUNT` bits[4:0] / `ROP_COUNT` bits[20:16]，envytools
  `gf100_pgraph/ctxctl.xml`），host/PL0 写被拒有 TU106 实测
  （`docs/evidence/tu106-gen2-policy-probe/round3-clamp.txt`，当时
  `FEAT_PLM 0x409650=0xffffffff`）；**TU102 T10 P2 实测（2026-12-25）**：
  all-gates 12 写 + `0x409604=0x08040006`、`0x120078=6` 的 14 写 payload
  在 heavy-secure L3 执行完成（8 门全开、`WPR2_HI=0`），但 `GR_TOPO` /
  `RING_ENUM_GPC` before/after 仍为 `0x08040005` / `5`；同一轮 host GPC/TPC
  fuse-shadow 仍成功把活动数改到 33 TPC / 66 SM。说明不是权限/PLM 问题：
  这两个字是复位/DevInit 计算后锁存的只读结果字（普通 GR/PRI MMIO，无 fuse
  shadow 入口），不能把 host 写失败等同于“换个特权级就能写”。证据见
  `docs/evidence/tu102-t10-gpc0-topology-1225/`。
- **无 PCI ID / 型号 gate**：按 `PMC_BOOT_0[31:20]` 识别 die（TU102 6×6、
  TU104 6×4、TU106 3×6、TU116 3×4、TU117 2×4）并从活体 `STATUS_OPT_TPC_GPC`
  读取分类；不依赖 `10de:1f07`，任意 Turing die 均可使用。旧 `\tx-tpc-probe.txt`
  仍保留为 1f07 门控的本地反向探针；新路径与它及 `cmp_gen3` 互斥。
- **门控/依赖**：需要 `--features tx` 与 `all-gates` 金标 payload（8 门全开；
  `ss` 旧金标会被 loader 在 GPU 事务前拒绝）；预检要求
  `FEAT_PLM`/`DEBUGCTRL_PLM`/`FLOORSWEEP_PLM` 三门 open（其余 5 门由 all-gates
  金标保持 open 并在读回中记录）、`FUSE_CTRL` IDLE/CMD=0、`DEBUGCTRL`/`EN_SW`
  可读、`FUSE_WDATA=0`。
- **分类与目标**：
  - 读 `STATUS_OPT_TPC_GPCn`、`OPT_TPC_GPCn_DISABLE`、`CTRL_OPT_TPC_GPCn`；
  - `DEF` = `OPT_TPC_GPCn_DEFECTIVE | OPT_TPC_GPCn_DISABLE_CP` 置位位；
  - `OFF` = STATUS 置位但非 DEF；
  - 4-TPC/GPC die（TU104/TU116/TU117）保留 `STATUS[5:4]` 硬连线高两位。
  - 显式 `tpc_unlock`/`tpc_lock` 选择的目标若包含在 GPC 整体禁用位
    （`FUSE_STATUS_OPT_GPC`）下、且该 GPC 未同时被 `gpc_unlock` 选中，或越出
    die 几何、显式 unlock+lock 选同一位置 → 零写拒绝；Turing 上 `tpc_lock`
    把某个活动 GPC 的全部 TPC 关空但仍有其他活动 GPC → 允许并走两段式 FLR
    （见上）；非 Turing 或关空后没有任何活动 GPC → `WouldEmptyGpc` 零写拒绝。
- **执行与读回**：无变更计划直接返回零写；有变更时快照 `0x021100..0x021ffc`
  960 个 fuse-shadow、执行 Row-0 sense 并恢复非屏蔽影子（两个不可覆盖影子
  `PRIVKEY_ACC_DIS`/`SFK_ACC_DIS` 保持为 0、`EN_SW_OVERRIDE=1` 保持），只写目标
  OPT/CTRL/DEFECTIVE/DISABLE_CP 差异寄存器，逐寄存器读回严格比对；再验证
  `STATUS_OPT_TPC_GPCn` 低宽度位等于期望、活动 TPC×2 等于期望 SM（整 GPC 关闭时
  不计入活动数）、8 门保持 open、`FUSE_WDATA=0`。`gpc_unlock` 另外要求
  `STATUS_OPT_GPC` 目标位清零，否则 `GpcStillOff` 失败并回滚。失败路径按快照恢复目标四类寄存器并记录 `target_error_restored`，
  sense 后保持 `EN_SW_OVERRIDE=1`。**隔离失败降级（2027-01-01，#554）**：
  `tpc_edit_failure_is_isolated` 对“零写预检/模式拒绝”或“目标回滚经读回验证
  （`target_error_restored=Some(true)`）、`EN_SW_OVERRIDE` 安全、无未验证 sense
  影子改动、未发 PRI ring 命令”的失败返回 true；loader 只跳过 TPC 阶段并继续
  基础 SS/Quadro 事务、正常 FLR 与交棒，不再让整卡丢基础解锁。Sense/Probe 失败、
  未验证 shadow restore、不安全 EN_SW、resense 恢复失败、任何 `Ring*` 命令，以及
  post-FLR 整 GPC 拓扑复核/Pass 2 失败仍走 `ETpcEdit`/原错误统一 unwind（同会话
  不重试）。
- **绝不**写 `FUSE_WDATA` 或发 `CMD_WRITE`；只走 Row-0 sense 的软件影子窗。

配置语法允许大小写不敏感的位置 token：`GPC1.TPC4`、`GPC1/TPC4`、`GPC1:TPC4`、
`1.4`、`GPC1,TPC4`、`GPC1 TPC4`；legacy marker 里 `#` 开头为注释。示例：

```ini
# \tx.ini
tpc_unlock = all-off
# 或显式解锁两个位置 + 自动解锁所有 OFF
# tpc_unlock = all-off,GPC1.TPC4,GPC2.TPC0
# tpc_lock = GPC0.TPC5
# 风险臂：连 DEF 一起解锁
# tpc_unlock = all-off-def
# GPC/TPC 两层正交：gpc_unlock 选整 GPC（GPCx 或 all-off: 所有非全 DEF
# 的整行屏蔽 GPC），tpc_unlock 在其后控制 TPC 层。all-off 配对 =
# 全部健康 OFF 真正解锁（保留 DEF/CP）；只给 gpc_unlock 不写 TPC 会被
# GpcWithoutTpc 拒绝并回滚。显式 GPC0.TPC1 = 最小解锁。
# gpc_unlock = all-off
# tpc_unlock = all-off
# gpc_unlock = GPC0
# tpc_unlock = GPC0.TPC1
# tpc_unlock = all-off-def
# 门控 ring 重枚举（最多 4 步，一序列一次；原地实验臂，实测无效，
# 正式提交仍走 FLR + post-FLR 复核）
# ring_enum = gpc3
```

```text
\根目录\tx-tpc-unlock.txt
# 空文件等价 all-off；也可写显式位置
GPC1.TPC4
GPC2.TPC0
```

**回滚/休眠**：TPC fuse-shadow 修改与 SS/PLM 解锁同为易失状态，断电即失，
FLR 后仍在；不构成休眠恢复契约（降 SM 状态休眠曾导致 TDR/蓝屏）。实验后完整
断电或正常重启恢复原厂 TPC 状态。

**DEF 风险臂实测（2026-12-25）**：Tesla T10（TU102，SM7.5/16 GB，
`PMC_BOOT_0=0x162000a1`）原厂 28 TPC/56 SM（`GPC1.TPC4`、`GPC5.TPC1`
两个 DEF 位 + GPC0 整行 disabled）；启用 DEF 后矩阵升至 30 TPC/60 SM，
`cli-stressor-rs` 的 INT ALU / verify / GPU buffer 生成连续报
`CUDA_ERROR_ILLEGAL_ADDRESS`，压测 `iters=0`、1.9 s 终止；Windows 侧
`nvlddmkm` Event ID 153（`GPUID: 100`）。首个 kernel 即失败且 context 进入
sticky error，印证 `DEFECTIVE|DISABLE_CP` 是真实硅缺陷而非 SKU 屏蔽，
`all-off` 保护 DEF 的边界成立。原始输出、事件原文与 ssdiag 截图见
[evidence/tu102-t10-def-tpc-1225](evidence/tu102-t10-def-tpc-1225/README.md)。

**三卡 `all-off` 实测（2026-12-25）**：另取三张原厂 28/36 TPC 的 Tesla T10
（TU102），`tpc_unlock = all-off` 分别读回活动 **28→29、28→29、28→30 TPC**
（56→58、56→58、56→60 SM），新增 `[ON]` 正好对应原厂健康 `[OFF]`
（1/1/2 个），全部 `[DEF]` 保持保护、整 GPC 禁用行（GPC4/GPC5/GPC0）与
`STAT_GPC` 不变；操作者实测解锁后 CUDA 负载可运行。与旧 T10 的“2 个活动
DEF、0 个活动 OFF”对照，说明同 SKU 的可回收 TPC 数取决于熔丝缺口构成。
读回矩阵与说明见
[evidence/tu102-t10-tpc-unlock-samples-1225](evidence/tu102-t10-tpc-unlock-samples-1225/README.md)。

**参考出处**：Row-0 sense / fuse-shadow 窗口 / `OPT_TPC_GPCx_DISABLE` 与
`DEFECTIVE`/`DISABLE_CP` 分类方法学参考上游 `Cyridd/cmpunlocker`（HEAD
`5ab796e`，MIT，`docs/research/PCIE_GEN3_CMP40HX_RESEARCH.md` 等）以及本仓
`ssdiag 0.8.39` 的 OFF/DEF 判别；TPC 编辑状态机、解析器、无 PCI ID gate 的
die 几何分发与读回/回滚均为本仓独立 Rust 实现，并经 TU106 台架 2026-12-25
（36/34/24 SM 轮）实证。

## 12. Row-0/1 re-sense 闸门：Turing 可用，30/40 系被阻止（2026-12-28）

### 12.1 Turing 的 re-sense 链路

Turing 的 `tpc_unlock` 依赖 Row-0/1 重感应清掉 `DISABLE_SW_OVERRIDE`
（DSOV）锁存：

1. `DEBUGCTRL`（`0x021060`）置 bit5（`0x20`）；
2. `FUSE_CTRL = 3`（`CMD_SENSE_CTRL`）触发 fuse controller 重新感应 Row 0/1；
3. 重感应后 fuse shadow 解锁，随后写 `EN_SW_OVERRIDE = 1` 允许改写
   `OPT_TPC_GPCx_DISABLE` / `CTRL_OPT_TPC_GPCx` 等影子字段；
4. 宿主阶段先快照 `0x021100..0x021ffc` 共 960 个影子，重感应后只恢复/改写
   目标影子；不写 `FUSE_WDATA`、不发 `CMD_WRITE`，不碰 OTP。

机制细节见 §3、§7、§11.2。

### 12.2 40 系 AD107 实测：L0 与 heavy-secure 均被拒

2026-12-25 在 AD107（RTX 4060 Laptop，`10de:28e0`）上做了可逆只读探针与
heavy-secure payload 探针：

- stock `SECURE_FUSE_RESENSE_DISABLE`（`0x821058`）= `1`；
- 宿主写 `FUSE_CTRL=3` 后 `FUSE_CTRL` 仍读回 IDLE `0xe0040000`，
  `nonidle=false`、`shadows_changed=0`、`DSOV` 保持 `1`：`CMD_SENSE_CTRL`
  是完整 no-op；
- `DEBUGCTRL` bit5（`0x20`）置位只会让 `CMD_READ` 走 zero-read 返回 0，
  不是 fuse shadow 重感应，也不能清 `DSOV`；清 `DEBUGCTRL` bit22
  （`0x00400000`）不改变结果；
- 向 `0x821058` 写 0：宿主 L0 写被丢弃（读回仍为 1）；六写 heavy-secure
  payload 中 `0x821058=0` 也读回 1，而同一写链其余五个写全部落地——说明
  `OPT_SECURE` 平面连 heavy-secure 也拒写；
- `DSOV=1` 下 `OPT_TPC_GPCx_DISABLE` 等 OPT 影子写全部被丢弃；heavy-secure
  可以写 `CTRL_OPT_TPC_GPC`（用于 lock-back 实验），但不能打开 OPT 平面，
  无法完成 Turing 式 `all-off` TPC 解锁；
- 结论：AD107 上软件可及的 re-sense 路径已闭合；剩余只有完整复位（重新从
  OTP 载入，不会改写 OTP）或硬件 glitch，不在本仓软件路线内。注意这不等于
  AD107 无法回收 TPC：plain RECONF cut 仍可由 §13 的 OVR 路线回收
  （2026-12-28 `28e1` 现场成功，20→24 SM）。

### 12.3 30 系（GA10x）现状

本仓归档的 30 系只读样本（GA106 / GA102 / GA104 等）中
`SECURE_FUSE_RESENSE_DISABLE` 同样读 `1`；按同一 DSOV 门机制，30 系
也会阻止 Row-0/1 re-sense。

**2026-12-30 GA10x 实机探针补齐（issue #169 深评论 8168575759/8173854297/8177155243/8183484512/8184263852/8199533223/8204458122、#404 补录、#421 补录、#470）**：
- **DEBUGCTRL 全 32-bit walk（GA102 `2208`）**：PL0 开 `0x8200e0=0xffffffff` 后与 SEC2 L3 均得精确 11-bit wired mask `0x0001f89d`（bits `0,2,3,4,7,11,12,13,14,15,16`）；bit1（RWL）、**bit5（Turing SENSE_ZERO）**、bit22 未在 GA102 硅片实现，不是 `0x820b7c=1` 或 FLR 复位挡写。bits 11–14 为 `RESENSE_NORMAL/FPF/RECORD/KFUSE`。GA104 `2484` 本地扩展 loader 同样见 bit5 不锁存、bits 11–14 可锁存，CTRL 阳性对照 `0x820838 0→2→0` 使 STATUS `0x31→0x33→0x31` / active 46→44→46 SM（写路径本身有效）。
- **`0x821058=1` 的选择性门控**：绕过 `ResenseBlocked` 直接写 `DEBUGCTRL` + `FUSE_CTRL=3`，`RESENSE_NORMAL`/`RESENSE_RECORD` 被硬件门控（控制器保持 IDLE、DSOV/OPT 不动）；`RESENSE_FPF`/`KFUSE` 仍执行，但只清 `CRC_STATUS 0x4555` 并改 `KFUSE_KEYSET_STATUS`（`0x064112ea→0x02410000`），**0/960 OTP shadows 改变**。
- **旧判读更正**：早先 `DEBUGCTRL <- 0x20` 不锁存不能再归因于 `0x820b7c=1` 和/或 `0x8200d0` 跨 FLR 复位——bit5 本身未布线。
- **SW-IFF / XVE / 盲区**：`IFF_RECORD` 扩展与 `IFF_SW_FUSING=0x820088` 可锁存，但所有 latch 顺序下 `FUSECTRL` 保持 IDLE、`CMD_READ(540)=0`（`SRAM_BLOCKED_AT_DSOV1`）；`DEBUGCTRL.bit7=0x80` 跨 FLR/SBR/SW_RESET/D3hot/Link Disable 存活，但 coupled fundamental SBR（`XVE 0x88700 bit17=1, count>=1`）在 Row0/1 sense 前清 0 并完整冷复位 AON（可作不断电冷重置原语，但重置后仍 `DSOV=1`/`RESENSE=1`/`0x821058=1`）。GA102 最早 UEFI 样本已 `handoff=1`，无 pre-scrubber 窗口；Row0/1 sense 与 DSOV/RESENSE 由硬件 POR FSM 在 BROM/FWSEC/DevInit 之前锁存。开满 22/22 NV_FUSE PLM、59 写 doors59 13/13 gates 全开后仍无隐藏 fuse/floorsweep bank；`FBPA 0x9a0148` heavy-secure 写被拒（保持 `0xffffff0f`），`0/57` read-blocked PLM 跨 FLR 存活；`RED_SWITCH` 打开也没用，cut TPC slots 读写仍 `0xbadf1300`，PRI ring 重枚举按 DSOV 锁定的 STATUS 再次剪枝。
- **多卡复现**：GA102 `2206`/`2216`/`2208`、GA104 `2484` 的 6/27/59 写均 `ResenseBlocked`；#470 另一张 `2206` 六写与 59 写均 34→34 TPC（13/13 gates 全开）；#404 补录的 `W1nCwC` 同卡两次失败交棒后出现 Code 12（`0xC0000018`，断电 ~30 s 恢复，原因未定），#421 `AdaddaRx` 双健康 OPT cut 仍 34→34；`ssdiag 0.9.13` 干净冷启仍 `NOT_UNLOCKED`/34 TPC。

因此 30 系 OPT cut 的软件路径已由“理论推断”闭合为实机负证据（硬件门 + POR 锁存 + 洞写的 write-ignore）；#404/#421/#470 的多写 `ResenseBlocked` 与直写丢弃为同一堵墙。在验证前不把 30 系 TPC 解锁列为可用功能；plain RECONF cut 的 Ada OVR 路线不受影响（GA10x 消费卡缺口为 OPT，不是 RECONF）。

**2026-12-29 GA102 实验臂（issue #169/#404；实测结果见 #404 归档与上段）**：loader 为 GA102
开放显式 `tpc_unlock`/`tpc_lock`（自动模式与 `gpc_unlock` 仍拒绝），并新增六写
GA102 载荷（开 FEAT / RECONFIG / `0x8200d0` / `0x8200e0`，尝试 heavy-secure
`0x821058=0` 与直写 `0x820760=0`）。宿主流程在 `0x821058` 读回非 0 时返回
`ResenseBlocked`（零 sense、零目标写）；读回 0 才做 Row-0/1 sense，sense 后
`DSOV (0x820084)` 仍非 0 时返回 `ResenseNoEffect`（零目标写）；只有 DSOV=0 才写
`EN_SW_OVERRIDE=1` 并读回 STATUS。若载荷直写 `0x820760=0` 直接落地，loader 的
目标位已处于启用状态（`STATUS` 读回确认，无需 sense）。FLR 前打印全部 7 GPC 与
`OPTB_D0/D8/DC/E0`、`0x821058` 读回，POST-FLR 记录同一批寄存器的存活情况。
GA102 的 OVR 探索同步由 `ssdiag 0.9.12 --ovr-race --gpc 0 --ovr-mask 0x1` 在
Windows 侧做显式探针：写 target/drop OVR 并读回，若 masked STATUS 不随 OVR 变化
则恢复 OVR 并输出 `RESULT=PROBE-OK`（不触发驱动绑定），不把无效果伪装成解锁。

## 13. #237 双平面假设与 Turing 为何不受影响（2026-12-28）

### 13.1 背景：第二份 AD103 复现 + GSP-RM 软件拒绝

两例 AD103 OVR 实验：mediaizy 的 RTX 4070 Ti SUPER（`0x820a48=1`，33→34 TPC /
66→68 SM）与 backaround 的 RTX 4080（`0x820a44=1`，38→39 TPC / 76→78 SM）。
两次 OVR 写都持久（FLR/GOP 后读回一致，`STATUS_OPT_TPC_GPC` 与 GR UNITS
0x512608 5→6 都跟随），但 Linux `nvidia-open` 621.73.03 的 GSP-RM 都在
`GMCAPI_CMD_GSP_INIT` 里返回 `0xFFFF`（`RmInitAdapter failed (0x62:0x40:2208)`），
FECS 从未启动（`FECS_CPUCTL=0x10`、`PGRAPH_INTR=0`、`RING_START_RESULTS=1`），
无任何 PRI/PGRAPH 硬件故障码。

Windows 侧（mediaizy 621.47）：`Code 43`（`CM_PROB_FAILED_POST_START`）、
0 MB VRAM、Basic Display Adapter——**legacy 与 GSP 两种驱动模式各 4 次冷启合同果**
（"Reproduced on 4 cold boots today, both driver modes: LEGACY/RTD3-default, and
EnableGpuFirmware=1 + EnableGpuFirmwareLogs=1 + EnableRuntimePowerManagement=0"）；
`EnableGpuFirmwareLogs=1` 下 System 事件日志仍零 nvlddmkm/NVRM/GSP RPC 文本
（只有 Kernel-PnP 1011）。Windows 侧拒绝的细节形态就是"静默 Code 43"；可读的
细节只有 Linux nvidia-open 的 dmesg（`GMCAPI_CMD_GSP_INIT failed: 0xffff` @
`kernel_gsp_tu102.c:424`、`RmInitAdapter failed! (0x62:0x40:2205/2208)`、
`FECS_CPUCTL=0x10` 从未启动）。

**2026-12-28 后续更新（issue #237 评论 8149908866）**：上述 mediaizy 的 Windows Code 43 发生在早期直接以 `OVR=1` 交棒的形态；同一报告者改用「纯 SS + 留开 `RECONFIG_PLM (0x8200d8)`，交棒时 `OVR=0`」并在 Windows Legacy 用 `ssdiag 0.9.4 --sync-wpr --select 2705 --ovr-race` 在驱动启用窗口做三阶段 OVR 写入后，4070 Ti SUPER（`2705`，`GPC2.TPC0`）回收成功：**66→68 SM / 33→34 TPC**，PnP `status=0x0180200a problem=0`、无 Code 43。说明 Windows Legacy 并非对 OVR 本身一律拒绝——至少存在「OVR=0 交棒 + 驱动窗口 sandwich」这一可被 Legacy 接受的形态；早期 Code 43 的归因需按该变量重新审视。证据：[issue237-2705-ovr-race-1228](evidence/issue237-2705-ovr-race-1228/README.md)。

**2026-12-28 高 GPC 槽位实测更新（issue #237 评论 8155594357）**：rishi438 在 Gigabyte RTX 4070 Ti SUPER（AD102 `2689`，GPC8.TPC0 plain `[REC]`，`RECONF 0x82121C=1`、`OVR 0x820A60`、`DEF 0x8210A4=0`、`DISABLE_CP 0x821264=0`）上以 rc5 双门载荷 + `ssdiag 0.9.5 --ovr-race --sync-wpr --select 2689 --gpc 8`（Windows Legacy 621.47）成功回收，33→34 TPC / 66→68 SM、`RESULT=RACE-OK`、`problem=0`、drop→lock margin 22.000 ms；post-unlock 读回 `GR_UNIT_TPC sum=34`、`STATUS/OPT GPC8=0`、raw `RECONF[8]=OVR[8]=1`、`VERDICT [ada]: UNLOCKED`/canary intact，GPU-Z 8704 shaders。由此 `ssdiag 0.9.5` 的高位 GPC6..11 12 槽地址表至少对 **GPC8.TPC0** 完成首次写路径实机验证（rc5 发布说明此前标注高槽 OVR 写入无真机样本）；同卡另 2 个 OPT cut（GPC6/7.TPC0）与 6 个整 GPC 禁用行（GPC0–5）仍不可由 OVR 回收。证据：[issue237-2689-gpc8-ovr-race-1228](evidence/issue237-2689-gpc8-ovr-race-1228/README.md)。

**2026-12-28 双切口 OVR 现场更新（D#358 评论 20839364 / 20841222）**：grayexoc 的 ASUS RTX 4080（AD103 `2704`，`1043:88a1`，VBIOS `95.03.2B.40.48`，驱动 621.01 DCH）前态为 38/40 TPC = 76/80 SM，`GPC0.TPC0` 与 `GPC1.TPC0` 两处均为 plain `[REC]`（OPT=0/RECONF=1/CTRL=0/OVR=0/STATUS=1），无 fuse/OFF/DEF。按 0.9.5 多目标 OVR 建议（`ssdiag 0.9.5 --ovr-race --sync-wpr --select 2704`）后，报告者称随后的只读扫描读到 **40/40 TPC = 80/80 SM**、两处原 REC 均 active、7 GPC 全可读、PnP `problem=0`，GPU-Z 2.72.0 截图为 **10240 shaders / 320 TMUs / 112 ROPs**（stock 9728/304）；per-index warnings 由 3 降为 2（GR `4/6/6/6/6/6/6` vs STATUS `6/6/6/4/6/6/6`，计数一致）。这是首个双 plain RECONF 同时回收的 AD103 现场记录（+5.26% 拓扑上限）；但无原始 race 日志/post-unlock ssdiag 文本/loader.log，报告者明确未独立验证 80 SM 执行、性能与长稳。证据：[d358-2704-4080-ovr-2cut-1228](evidence/d358-2704-4080-ovr-2cut-1228/README.md)。

**2026-12-28 Linux AD104 OVR 现场更新（issue #237 评论 8157925166）**：Malik-Hibban 在 ASUS RTX 4070 12GB（AD104 A1 `2786`，`1043:88e0`，VBIOS `95.04.3E.80.75`，`PMC_BOOT_0=0x194000a1`）的 CachyOS/内核 `7.4.0-6-cachyos` 上，以 Linux `gpu-unlock 1.3.4` + 单字补丁 v67（隔离目录内仅改偏移 `0xf984` 的 `<I` 目标寄存器 `0x009a0148` 可选 FBPA_PLM → `0x008200d8` RECONFIG_PLM，值 `0xffffffff`）+ 未修改 `gpu_unlock`（`ad104_experimental=1`）先令 `RECONFIG_PLM` 经 PCIe FLR 存活并保留 FEAT/SS 解锁，再用 `diag-unlock.py --ovr-race --sync-wpr --gpc 0 --ovr-mask 0x1 --trigger-cmd 'modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00'` 在默认 AD103 时序（`T_gsp+335 ms` drop / `WPR1-lock+1 ms` restore）首轮命中：`GPC0.TPC0` plain `[REC]` → active，**46→48 SM（24/30 TPC = 48/60 SM）**，`RECONFIG_PLM=0xffffffff`、`GPC0_OVR=1`、`STATUS_OPT_TPC_GPC0=0`、`FEAT_PLM/SS0/SS1/READOUT_1` 仍为解锁态，drop→lock margin 11.259 ms、`RESULT=RACE-OK`、最终绑定 `nvidia`、0 Xid；CUDA 48 SM/`%smid` 全枚举与 11,059,200-block soak、cuBLAS IEEE FP32 24.04 / FP16 Tensor 93.00（FP32acc）/102.50（FP16acc）TFLOPS（比例 0.907）均通过。**Linux 备锁五坑**：`firmware_class.path` 0 字节写无效（须 newline 清除）；内核 `module_blacklist=nvidia` 致整 boot `EPERM`（应 `modprobe.blacklist=`）；plasmalogin/kwin_wayland 直接调 setuid `nvidia-modprobe`、openrgb dlopen `libnvidia-api.so.1`、CachyOS `/run/modprobe.d/30-amdgpu-load-reorder.conf` 的 `softdep amdgpu post: nvidia...` 均可隐蔽拉入模块；kmod 34.4 对 `depends:""` 且内嵌 `softdep: pre:` 的模块（`nvidia.ko.zst`）静默忽略 `install <mod> /bin/false`（`modprobe -D` 仍输出 `insmod`）；最终 `alias <mod> off` + `blacklist <mod>` 覆盖 `nvidia*`/`nouveau`/`char-major-195-*` 并配临时 Limine `iomem=relaxed modprobe.blacklist=...`，0 模块进桌面后首轮成功。据此 `diag-unlock.py` 已加 Linux 预检（已加载 nvidia 模块/目标仍绑定/cmdline `module_blacklist`/`firmware_class.path` 警告；首次 OVR 写前复查；最终绑定非 `nvidia` 警告）。证据：[issue237-2786-ad104-linux-ovr-1228](evidence/issue237-2786-ad104-linux-ovr-1228/README.md)。

**2026-12-28 RTX 4090（`2684`）首个 OVR 现场更新（issue #237 评论 8158901444）**：voidsolana 在 ASUS RTX 4090 24GB（AD102 `2684`，`1043:88f0`，VBIOS `95.02.3c.40.fd`，`PMC_BOOT_0=0x192000a1`，Ryzen 9 7950X3D / ROG STRIX X670E-A / Win11 26H2 / 驱动 621.47 Legacy）上以 v2.3.0-rc5 双门载荷（`v67-ad102-feat-reconf-open.bin` + `tx-ada-feat-only.txt`）+ `ssdiag 0.9.5 --ovr-race --sync-wpr --gpc 1 --select 2684` 回收 **GPC1.TPC0** plain `[REC]` 切口：**128→130 SM（64→65 TPC，16,640 cores）**。内联日志：`RECONFIG_PLM(0x008200d8)=0xffffffff`，Phase 1 arm/Phase 2 drop/Phase 3 restore 全部读回匹配（drop `T_gsp+90.002 ms`、restore `WPR1-lock+1.002 ms`、**drop→lock margin 22.500 ms**），最终 `OVR=1/STATUS=0/PMC_BOOT_0=0x192000a1`、`RESULT=RACE-OK`；报告者称两次引导均成功。厂态 **64/72 TPC = 128 SM**：GPC9 整 GPC 缺陷、GPC0.TPC0 OPT-disabled（均非 OVR 可回收目标），仅 GPC1.TPC0 为 plain `[REC]`——再次印证 OVR 只取消 plain RECONF cut，不复活 OPT/整 GPC 禁用。解锁后自写 per-SM compute checker **10 min @ 2700 MHz / 975 mV：130/130 SM 0 错误**；Tensor 解锁保留，8192 matmul **219 TFLOPS FP16 / 178 BF16**（报告者注明 130 SM、较早 `2610 MHz / 950 mV @ 450 W` 曲线，未在 2700/975 复测）。**副作用**：driver restart 后 Windows Start/Search 打开为空白框，重启 `SearchHost.exe` / `StartMenuExperienceHost.exe` 恢复。限制：评论无附件（无完整后态 `ssdiag` dump/前态矩阵/原始日志）、无 128 vs 130 SM 性能 A/B、无长时游戏/完整长稳；单卡单次两 boot。证据：[issue237-2684-4090-ovr-gpc1-1228](evidence/issue237-2684-4090-ovr-gpc1-1228/README.md)。

**2026-12-28 AD107 首个 OVR 现场更新（issue #369）**：Jormuu 在 ASUS TUF Gaming A15 FA507NU（Ryzen 7 7735HS / Windows 10 21H2 `19044.7943` / 驱动 621.47 Legacy）的 RTX 4050 Laptop GPU（AD107 `10de:28e1`，SUBSYS `14C31043`，VBIOS `95.07.24.00.3f`，`PMC_BOOT_0=0x197000a1`）上先以 v2.3.0-rc5 纯 SS 载荷解锁算力（`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0`）；维护者随后给出 rc5 双门载荷（`v67-ad102-feat-reconf-open.bin` + 空 `\tx-ada-feat-only.txt`，留开 `RECONFIG_PLM`）+ `ssdiag 0.9.12 --ovr-race --sync-wpr --select 28e1` 路线，报告者确认 GPU-Z 2.72.0 显示 **3072 Unified Shaders（2560→3072 CUDA，+20%，满 AD107 24 SM / 12 TPC）**、ROPs/TMUs 48/96。厂态 `ssdiag 0.9.5`：10/12 TPC = 20/24 SM（2560 CUDA），两处 plain `[REC]` cut `GPC0.TPC0`/`GPC1.TPC0`（`RECONF=[1,1,0]`、`OVR=[0,0,0]`、`OPT/DEF/CP=0`，0 fuse/OFF、0 DEF）；初报 rc5 默认载荷 `tpc_unlock=all-off` 被拒 `UnlockUnsupported`（Ada AD107 only explicit tpc_lock），附件 `after_ssdiag` 仍 10/12 TPC 且 `RECONFIG_PLM 0x8200d8=0xffffff8f`（OVR 前基线）。**这是本仓首个 AD107 OVR 成功现场**，说明 AD107 与 AD103/AD104/AD102 一样可用 OVR 取消 plain RECONF（而 §12.2 的 re-sense 闭合只封死 OPT all-off，不影响 OVR 路线）。**“4050→4060”判读**：CUDA 阵列达到 RTX 4060 Laptop 同级的 24 SM / 3072 CUDA，但设备名称/ID 仍 `RTX 4050 Laptop GPU` / `10DE 28E1`，显存仍 6144 MB / 96-bit / 192.0 GB/s（4060 Laptop 为 8 GB 128-bit），不是整卡变 4060。限制：成功证据仅报告者文字 + GPU-Z 截图；无 OVR 后 `ssdiag`/race/loader 原始记录（附件三份均为 OVR 前基线）、无性能/正确性/长稳/S3/S4；单卡单次。证据：[issue369-4050l-28e1-ad107-ovr-1228](evidence/issue369-4050l-28e1-ad107-ovr-1228/README.md)。

怀疑的机制（待 dump 验证）：GSP-RM 的 GR-init 同时读 fuse 平面
（`STATUS_OPT_TPC_GPC` 0x820c38+4g、`PES_GPC` 0x820dbc+4g）与 PGRAPH 规划面
（0x500000 + 0x10000*slot 的一组 per-GPC 寄存器）并对账。621.01
`gsp_ga10x.bin` 的 Ampere/Ada floorsweep HAL 实例（capstone 反汇编 ~0x6126xx）
在一个 8 槽循环里把两类字逐槽一并读取。OVR 只改了 fuse 平面的读出值，若 PGRAPH
规划面仍有按 stock 布局锁存的旧值，两边就会不一致，随后 RM 在纯软件阶段
（pre-FECS）拒绝。

`gr_plan` 只读面（ssdiag 与 diag-unlock.py 同步新增）：把该捕获循环逐槽读取的
同一组 PGRAPH 规划面字（main 35 个偏移 + 门控条件簇 63 个偏移，均从反汇编
机械提取）在 stock 与 OVR 两次引导各 dump 一遍，逐字比对。注意 `0x6126xx`
变体的逐槽步长是 0x10000（8 槽）；既有 `GR_GPC_WINDOW` 是 0x8000 密集索引，
Turing/Ada 实测均为 0x8000 dense（下方 2026-12-28 更新）。

2026-12-28 RTX 2070（TU106，10de:1f07）首轮 Turing 读取纠正了 Turing 的步长：
Turing 的 GR per-GPC 窗口是 **0x8000 密集**（与 `GR_GPC_WINDOW` 同一索引），
不是 Ampere/Ada HAL 的 0x10000 物理槽。第一版按 0x10000 读出的形态是：
`0x502608=0x00040006`（GPC0，6 TPC）、`0x512608=0x00040006`（若 0x10000 应
标成 GPC1，但按 0x8000 它是第三槽即 GPC2，MYINDEX/GR_GPC_WINDOW 索引行为
一致）、`0x522608=0xbadf2024 [FLOORSWEPT]`（按 0x10000 会误标成 GPC2 本应
存在；按 0x8000 是第 5 槽越出 3 个活动 GPC → floorswept）、`0x532608` 起
`0xbadf1100 [UNDECODED]`。fuse 平面 `STATUS_OPT_TPC_GPC 0x21c38..54 =
[0,0,0,0x3f,0x3f,0x3f,0,0]` 与既有 stock 2070 日志
（`docs/evidence/tu106-1f07/ssdiag-083-stock-2070.log:502`）逐字一致：TU106 满
die 3 GPC × 6 TPC，GPC3..5 的 fuse 槽标 0x3f（整行关），GPC0..2 无 TPC 被切
（36 SM 满血）。规划面 gate `0x500420=0x80000000` 非零（RM 走 branch-taken
条件簇）；条件簇里 `0x500494/0x5004d0/0x5004d4` 在 host PL0 读回
`0xbadf5040 [PRIV_VIOLATION]`（PLM 门控，属合法读回分类）。两平面一致
（fuse 平面 0 TPC 被关，规划面每 GPC UNITS=6 TPC），无 #237 型不一致。
ssdiag/diag-unlock.py 的 Turing `gr_plan` 分支因此改为：0x8000 dense stride，
dense unit 经 `STATUS_OPT_GPC`（0x21c1c）active mask 映射到物理 GPC 后读
`STATUS_OPT_TPC_GPC` 0x21c38+4*g，列数=active GPC 数（TU106=3），PES 跳过。

**2026-12-28 晚更新（issue #237 评论 8139534532 + 静态复核）：**

1. **swap 实验排除了 TPC 总数上限**：backaround 在 AD103 RTX 4080 上用
   `falcgen --family ad102 --gate six` 的 6 写载荷（64,000 B，SHA-256
   `2a7993d5…`）写 `0x820a44=1`（OVR 开 GPC1.TPC0）+ `0x82083c=2`
   （CTRL 关同 GPC 的 TPC1），保持 38 TPC 与 PES 分布 (1,2,2)；UEFI 三阶段
   witness 全 PASS，但 Linux `nvidia-open 621.73.03` 仍
   `GMCAPI_CMD_GSP_INIT failed: 0xffff` / `RmInitAdapter failed! (0x62:0x40:2208)`。
2. **新根因：SEC2 AHESASC `SEC2_MBOX0=0x9f`**。reporter 用 kretprobe 抓
   LOGINIT/LOGRM 显示 ACR Stage 1（signed HS SEC2 binary ID 0x0f = AHESASC）
   干净停机（`SEC2_CPUCTL=0x10`、`SEC2_EXCI=0x00900100`、`SEC2_MBOX0=0x9f`），
   Stage 2（ASB id 0x10）未启动；`acrCheckForError` 将 0x9f 映射到 0xffff
   （`NV_ERR_GENERIC`），FECS/GPCCS 从未启动。`FLCN_ACR_DESC` 中没有
   GPC/TPC/fuse 字段，`OBJLSFM`/`OBJACR` 也不碰 fuse/GR/GPC 寄存器；0x9f
   的确切语义仍待 Ada `ACR_STATUS`/`ACR_ERROR_*` 枚举名。该路径位于 GSP-RM
   GR init 之前，且 Windows legacy/GSP/Linux 都走它，解释了三种模式同形失败。
3. **静态复核修正**：`0x6126xx` 的 8 槽循环是 GSP-RM 的寄存器捕获/trace HAL
   （slot 117；读值送 trace/serializer，不做任何算术比较，返回 trace 状态），
   不是 fuse 平面 vs PGRAPH 规划面的对账函数；因此"双平面不一致导致
   GMCAPI_CMD_GSP_INIT 拒绝"目前没有静态证据支持——实际拒绝点在 SEC2
   AHESASC 0x9f，早于 GSP-RM GR init。
4. **Ada 步长**：同一 621 gsp_ga10x 镜像还有 12 槽的 Ada 捕获变体（函数
   ~0x6104xx..0x6118xx），其 GPC 窗口基址按 **0x8000** 递增
   （`0x61181a c.lui a5,8`），读 `STATUS_OPT_TPC_GPC 0x820c38+4g` /
   `PES_GPC 0x820dbc+4g`（12 槽 = AD102 12 GPC 上限）。4060（AD107）按
   0x10000 读出的 `0x512608=0x00440004`、`0x522608=0xbadf2024 [FLOORSWEPT]`
   与 0x8000 密集索引完全吻合（0x512608=unit2/GPC2，0x522608=unit4 越出
   3 个活动 GPC）；fuse 平面 `STATUS=[0x30,0x30,0x30]` = 3 GPC × 4 TPC =
   12 TPC/24 SM，`PES=[4,4,4]` 一致。ssdiag/diag-unlock.py 的 Ada `gr_plan`
   已改为 0x8000 dense + active mask + PES 随物理 GPC；Ampere 暂留 0x10000
   8 槽旧布局，待 3060/GA10x 样本确认。
   修正后 4060 复跑确认三列全部有效：`slot0/1/2(GPC0/1/2)` 均
   `UNITS=0x00440004 tpc=4 STATUS_TPC=0x30 PES=4 gate=0x80000000`，活动列无
   floorswept；`0x500480 = a9c00000 / 50600000 / b5a00000` 三个不同值证明是
   三个真实 GPC 窗口。`STATUS_OPT_GPC(0x820c1c)=0x0ff8` 的高位（bits 3..11）
   是 12 槽 fuse 数组的缺席尾槽，按 die 几何（3 GPC）掩码后 `active_mask=0x7
   active=3/3`（与老 AD107 日志 `STAT_GPC=0x0ff8` 一致）。

### 13.2 Turing 解锁为什么不存在"双平面不一致"

Turing 的 TPC 解锁（all-off 28→29/30 TPC、TU106 24 SM 等）不经过这条缝，
是机制性的：

1. **Turing 改的是 fuse 影子本身**：Row-0/1 重感应清 `DISABLE_SW_OVERRIDE`
   锁存、置 `EN_SW_OVERRIDE=1` 后**直写** `OPT_TPC_GPCx_DISABLE` /
   `CTRL_OPT_TPC_GPCx` 等影子位。没有"读出覆盖"层：STATUS 由影子直接决定，
   所有消费者同一时刻看到同一个新值，单源真相。
2. **Turing 改完影子后没有"另一张表"要同意**：Turing 的验证路径是宿主
   CPU-RM（legacy，`EnableGpuFirmware` 未设；#362 2080 Ti 610.88 LEGACY
   实证），RM 在驱动加载时现读 fuse 影子（`fuse_read(0xc38+4*physical)` 给
   TPC mask；nvdriver 重建版 `_nv033254rm` "accepts every GPC with its TPC
   count"）与 GR UNITS 后才自己构造拓扑；没有独立期望拓扑表，编辑也发生在
   驱动加载之前（open-gpu-kernel-modules 宿主侧亦已核实无 TPC 数量上限检查）。
   **注意 "CPU-RM vs GSP-RM" 不是判别式**：Ada 上 mediaizy 的 Windows 621.47
   在早期 `OVR=1` 交棒形态下 legacy 与 GSP 两种模式都 Code 43（静默、无 nvlddmkm 事件）；
   GSP-RM 与 legacy RM 共享同一套 RM 逻辑（2026-12-28 改为 `OVR=0` 交棒 + race 后 Windows Legacy 已成功，见 §13.1 更新）。真正的差别在第 1 条：Turing 改的是影子本体。
3. **Ada 的 OVR 是读出覆盖，不是影子编辑**：0x820a40+4g 只把 RECONF 位从
   `STATUS = OPT | (RECONF & ~OVR)` 的公式里屏蔽掉，底层 OPT/RECONF 影子仍是
   stock。任何不走这个公式的读取（或按 stock 影子算好/锁存的 PGRAPH 规划面
   寄存器）仍会看到旧的 TPC 数——正是 `gr_plan` 面要查的东西。

### 13.3 整组 GPC 复活失败是另一机制

T10 的 GPC0 实验：GPC 级影子可改、TPC 数也动，但 `GR_TOPO` 0x409604 /
`RING_ENUM_GPC` 0x120078 是复位/DevInit 计算并锁存的拓扑结果字——PL0 写被拒、
PRI ring 重枚举被拒、heavy-secure L3 载荷直写执行完成后读回仍不变
（写 `0x08040006`/6 未落，仍 `0x08040005`/5）→ 交棒后 Code 43。那是"锁存字
不跟随"，与双平面不一致无关（证据
`evidence/tu102-t10-gpc0-topology-1225/`）。

## 14. `OPT_SECURE_FUSE_WDATA_WR_SECURE` 写 0 探测：TU106 接受（2026-12-28）

### 14.1 实验设置与不变式

业主指令："不碰真正的 fuse 烧写，做探测"。目标是回答 §12/§13 留下的最后一个
**主机可见授权位**问题：在 PLM 全开 + 影子窗口（Row-0/1 重感应 +
`EN_SW_OVERRIDE=1`）条件下，向 `OPT_SECURE_FUSE_WDATA_WR_SECURE`
（0x2148c）写 0 是否被 OPT_SECURE 平面接受并读回 0。

硬不变式（loader 代码强制，非约定）：

- `FUSE_WDATA`（0x2100c）**零写入**；`CMD_WRITE`（2）**零发出**；
- 目标 0x2148c 探测后**恢复 stock 1** 并逐位读回验证；
- 960 个影子行探测前快照、恢复后逐行验证（8 行与 sense 后值不同，写回
  pre 值，0 失败）；
- 任何一步失败走统一 unwind（恢复 0x2148c pre 值 + 按 sense_done 决定
  EN_SW 保持 1 或恢复入口值），同会话绝不重试。

部署：loader.efi SHA-256
`16294979fd154f2e3f7191b9be778ed34ba12f778d4119d4b7bd3de87e6ca56d`，
U 盘 marker `\tx-wdata-probe.txt`，载荷 = all-gates 12 写
`v67-tu10x-four-plm.bin`（FNV 0xa3e49685），卡 TU106 2070（10de:1f07），
2026-12-28 冷启动。旧 EFI 备份
`.usb-backup/H-EFI-BOOT-bootx64.efi.20261228-123614.bak`。

### 14.2 读回事实（loader.log 原样）

```
DIE id=0x166 | PRE CTRL=0xc0040000 DEBUGCTRL=0x00000000 EN_SW=0x00000000 WDATA=0x00000000
TARGET 0x2148c before=0x00000001 write0_rb=0x00000000 (accepted=true) restored=0x00000001 (restored_ok=true)
PLM FUSEWDATA_PLM(0x210f4) before=0xffffff8f after_write0=0xffffffff after_restore=0xffffff8f | FUSECTRL_PLM=0xffffffff FUSEOPT_PLM=0xffffffff
STATE CTRL_WR_SECURE=0x00000000 CRC=0xbadf5040 EFP=0xbadf5040 DFP=0xbadf5040 DSOV=0xbadf5040 | CTRL after=0xc0040000 DEBUGCTRL after=0x00000000 EN_SW after=0x00000001 WDATA after=0x00000000
SHADOWS restored=8 failed=0
RESULT OK (write0_accepted=true)
```

探测全程 ~5 ms；探测后 8 个 GATE_KEEP_OPEN（FEAT/DEBUGCTRL/XVE_B/XP3G/
FLOORSWEEP/PMGR×3）读回仍全 0xffffffff，交棒链不受影响。

### 14.3 新硅事实

1. **0x2148c 写 0 被接受**：`write0_rb=0`。TU106 的 OPT_SECURE 平面在
   PLM 开 + 影子窗口下**不**像 AD107 的 `SECURE_FUSE_RESENSE_DISABLE`
   那样拒绝（§12 round-6：L0 与 heavy-secure 双层都丢弃）。主机可清
   WDATA 写安全位——GA100 文档链的最后一位主机可见授权门在 Turing 上
   同样可开。
2. **FUSEWDATA_PLM 联动自动开**：`0xffffff8f → 0xffffffff →（恢复 1）
   → 0xffffff8f`。写 0 联动把 0x210f4 写半字节（bits[6:4]）置 1，恢复
   1 后回落——GA100 侧文档记载的配对行为首次在 Turing 硅上实测。模拟器
   Fake2070 已按此事实建模（写 0x2148c 联动 0x210f4 | 0x70 / & !0x70）。
3. **`CTRL_WR_SECURE`（0x215b4）stock=0**：本卡 FUSE_CTRL 路径没有置位
   的 secure 影子门（只有 PLM，已被 all-gates 砸开）。
4. **状态块仍不可读**：CRC（0x21070）/EFP（0x21078）/DFP（0x2107c）/
   DSOV 状态（0x21084）全部 `0xbadf5040`——0x21070..0x210d0 状态块有
   自己的 PLM，不在 12 写载荷的 8 个门里。PLM 寄存器带位置在
   0x210c0..0x210ff 带（FLOORSWEEP 0x210dc、DEBUGCTRL 0x210e0、
   FUSEWDATA 0x210f4、FUSECTRL 0x210f8、FUSEOPT 0x210fc），状态块 PLM
   大概率也在此带内，尚未定位。

### 14.4 结论与"完全可烧写状态"的边界

**已证**（读回判据）：TU106 的全部主机可见**授权栈**——PLM 层
（FUSECTRL/FUSEOPT 平面被载荷砸开；FUSEWDATA 平面由 WR_SECURE=0 自动
开）、影子写入窗（重感应 + EN_SW_OVERRIDE=1）、安全写使能位（0x2148c
可清可复原）——三层全部确认可开。这就是数字侧"临门一脚"：若继续，
下一步动作就是写 `FUSE_WDATA` + `CMD_WRITE=2`。

**未证**（读不到就是不知道）：烧写前置**状态**位一个都看不见。GA100
链要求 CRC=0x55、EFP=1、SBFE=0、DSOV=0 四个前置全满足，而 Turing 上
这四个寄存器全部 badf5040。特别地 **EFP（ENABLE_PROGRAM_STATUS）正是
1.8V 编程电压在寄存器层的见证位**——"物理层面有没有 1.8V 进 fuse 阵
列"这个问题，烧写与否都先别谈，把状态块 PLM 找出来砸开就能直接读 EFP
回答：EFP=1 供电在位，EFP=0 供电不在位（2070 参考设计 U518 6-pin 载荷
开关受 GPIO26_FP_FUSE 门控；ASUS CMP 40HX 该路 DNP）。因此本探测**不
构成**"完全可烧写"的证明——它证明的是权限面清零，状态面仍黑盒。

### 14.5 后续（均需另行门控）

- **状态块 PLM 定位（已实现，待下次冷启动采样）**：probe v2（loader.efi
  SHA-256 `0c9fda579047def3320e86e7a91a09b37c55080189391665454dd1603703e256`，
  v1 备份
  `.usb-backup/H-EFI-BOOT-bootx64.efi.20261228-132546.bak`）在 write0 前
  与后各做一次 0x210c0..0x210ff 带的 16 字**只读扫描**（log 新增
  `PLMSCAN before` / `PLMSCAN after_write0` 两行 + `plm_like_mask` /
  `changed_after_write0_mask` 位掩码，bit i = 0x210c0+4*i；带内零写入，
  有测试证明）。after−before 差分直接给出：哪些字是 PLM（`[3:0]=0xf`
  启发式）、除 FUSEWDATA_PLM 外还有哪些 PLM 随 0x2148c=0 联动自开。
  识别出状态块 PLM 后，falcgen 载荷加门砸开即可读 CRC/EFP/DFP/DSOV
  ——328 写预算完全覆盖。
- 读 EFP 直接回答 1.8V 编程供电在位性；读 CRC 可顺带验证影子完整性。
- 真正的 `FUSE_WDATA` + `CMD_WRITE` 烧写**不在主线范围**：不可逆、需
  板级供电、且只属于独立立项的垃圾卡实验（宪法 §1.7 写操作分级）。

### 14.6 PLM 带扫描首采与扩展门探测载荷（2026-12-28，probe v2/v3）

probe v2（loader.efi `0c9fda57…`）冷启动读回 `PLMSCAN before`
（0x210c0..0x210ff，16 字，十六进制化后）：

| 偏移 | 读回 | 判定 |
|---|---|---|
| 0x210c0..0x210d0（5 字） | `0xbadf5040` | PL0 读被挡（与状态块同桶） |
| 0x210d4 | `0xfffffffc` | PLM 编码（L2/L3 可读类），未开 |
| 0x210d8 | `0xffffff8f` | PLM，未开（名字未定） |
| 0x210dc | `0xffffffff` | FLOORSWEEP_PLM，载荷已开 |
| 0x210e0 | `0xffffffff` | DEBUGCTRL_PLM，载荷已开 |
| 0x210e4 | `0xffffff8f` | FUSETIME_PLM（cmpunlocker 命名），未开 |
| 0x210e8 / 0x210ec / 0x210f0 | `0xfffffffc` | PLM 编码（L2/L3 可读类），未开 |
| 0x210f4 | `0xffffff8f` → `0xffffffff` | FUSEWDATA_PLM，write0 联动自开 |
| 0x210f8 | `0xffffffff` | FUSECTRL_PLM，载荷已开 |
| 0x210fc | `0xffffffff` | FUSEOPT_PLM，载荷已开 |

- `plm_like_mask=0xe3c0`（bits 6/7/8/9/13/14/15）只命中 `[3:0]=0xf` 类；
  4 个 `0xfffffffc` 也是 PLM（与 Cyridd/cmpunlocker 的 11-PLM 清单逐字
  吻合）。启发式已改为同时识别 `0xfc` 低字节类，日志改十六进制。
- `changed_after_write0_mask=0x2000` = 仅 bit13（0x210f4）：0x2148c=0 的
  联动自开只作用于 FUSEWDATA_PLM，没有第二个配对 PLM。
- 仍未开 PLM：`0x210d4/e8/ec/f0`（`0xfffffffc`，低半字节 c = PL0/L1 读
  禁止——正好解释状态块 0x21070..0x21084 与带首 0x210c0..0x210d0 的
  `badf5040` 读挡；`0xffffff8f` 门会允许 PL0 读，不像）与 `0x210d8/
  0x210e4`（`0xffffff8f`，L0 写关）。
- STATE 行 CRC/EFP/DFP/DSOV 仍全 `0xbadf5040`；本次未读 EFP。

**probe v3 部署**：当前 H 盘载荷换成 falcgen pivot 自定义 18 写链——原
all-gates 12 写 + 6 个剩余 PLM 门（0x210d4/d8/e4/e8/ec/f0 ← 0xffffffff，
追加在 WPR2 之前）：

- payload `d5dd2363438e1425ba1ced32c7928f983e0e8693726001b100381df152609105`
  （FNV-1a32 `0xa231ef61`）；原 all-gates 金标备份
  `.usb-backup/H-v67-tu10x-four-plm.bin.20261228-133649.bak`
- loader.efi `8737e452d9d799b50ac39685ef892a422668b0857712f43882d6c33487c7c9a1`
  （PLMSCAN 十六进制输出 + plm_like 含 0xfc 类；备份
  `.usb-backup/H-EFI-BOOT-bootx64.efi.20261228-133649.bak`）
- 自定义载荷 FNV 不在 loader 钉值内，loader 按既有设计打印
  `PROVENANCE MISMATCH ... continuing for debug` 后继续；wdata probe 仍
  在 preflight 校验 DEBUGCTRL_PLM 开、FUSE_CTRL IDLE、WDATA=0、
  WDATA_WR_SECURE=1。
- 判定：下次冷启动若 STATE 的 CRC/EFP/DFP/DSOV 出现非 badf 真值，则状态
  块 PLM 在这 6 个门之内（后续可二分缩到最小门集）；若仍 `badf5040`，则
  PLM 在 0x210c0..0x210ff 带之外。

### 14.7 扩展 18 写载荷实测：全部 11 个可见 PLM 都开了，状态块仍 badf5040（2026-12-28）

probe v3（loader.efi `8737e452…` + 自定义 18 写载荷
`d5dd2363…`，FNV `0xa231ef61`）冷启动读回：

```
PLMSCAN before = 0xbadf5040 ×5 (0x210c0..0x210d0) | 0xffffffff ×8 (0x210d4..0x210f0) | 0xffffff8f (0x210f4) | 0xffffffff 0xffffffff
PLMSCAN after_write0 = ... same except 0x210f4 = 0xffffffff
plm_like_mask=0xffe0 changed_after_write0_mask=0x2000
STATE CTRL_WR_SECURE=0x00000000 CRC=0xbadf5040 EFP=0xbadf5040 DFP=0xbadf5040 DSOV=0xbadf5040
```

- 6 个新门全部落地：`0x210d4/d8/e4/e8/ec/f0` 均读回 `0xffffffff`；
  `plm_like_mask=0xffe0` = 带内 11 个 PLM 全部命中（bit5..15）。
- `changed_after_write0_mask=0x2000` 仍只有 bit13：写 0x2148c=0 的联动
  自开仍只命中 FUSEWDATA_PLM，没有第二个。
- **状态块 0x21070..0x21084 与带首 0x210c0..0x210d0 在全部 11 个可见
  fuse PLM 都是 0xffffffff 之后，仍全部 `0xbadf5040`。**
- 结论：状态块不是 0x210c0..0x210ff 带内任何 PLM 保护的。与
  Cyridd/cmpunlocker L3 audit 的 TU106 结论一致（"the GA10x status
  registers do not decode as L0-readable words on TU106"）；在 Turing 上
  0x21058/0x21064 等是 `badf1100`（未解码），而 0x21070..0x210d0 是
  `badf5040`（有解码项但 PL0 不可读）——该块在 Turing 要么由带外机制
  保护（非可见 PLM / secure 级），要么硬件不向主机暴露。DSOV=0 已由
  re-sense 后影子可写**功能证明**；CRC/EFP（1.8V 供电见证位）在本路径
  上读不到，需另寻寄存器或板级测量（VBIOS GPIO26_FP_FUSE / U518 回路）。
- H 盘载荷已恢复为钉死金标 all-gates（`91065d95…`）；loader.efi 保持
  `8737e452…`（十六进制 PLMSCAN + 0xfc 类启发式）。注意 H 盘 EFI 文件
  尾部 slack 27 字节出现 `LOADER  LOG` 记录（引导后文件 SHA 变为
  `5dfb351d…`，与构建产物仅差该尾块，非替换；写入方未查明）。

### 14.8 第 19 写 `0x210d0` + 宽范围候选 PLM 扫描（2026-12-28 部署）

针对 §14.7 的否定结果，一次引导同时做两件事：

1. **falcgen 19 写自定义载荷**：在 18 写基础上追加 `0x210d0 = 0xffffffff`
   （GA102 布局映射 `0x8200d0 = TPC_FLOORSWEEP_PRIV_LEVEL_MASK`，Turing
   侧同相对槽，是唯一读回 `badf5040` 而非 PLM 值的槽位候选）。
   SHA-256 `c1fe980d439c37d8cd78baca388bdb14e1b7a97dbdebca3ae845e92ebd7ef5e5`
   （FNV `0x62335b18`）；原金标备份
   `.usb-backup/H-v67-tu10x-four-plm.bin.20261228-135012.bak`。
2. **loader 宽范围只读候选扫描**（`log_plm_candidates`）：扫
   `0x21000..0x210bf`（低 bank）与 `0x820000..0x8200ff`（高 bank），
   只读、零写；命中 `plm_candidate`（顶字节 `0xff` 且 `plm_like`）逐条打
   `WDATA-PROBE: PLMCAND <range> off=… value=…`，并打
   `PLMCAND_SUMMARY`（readable/plm_candidates/badf5040/badf1100 计数）与
   `PLMCAND_TARGET 0x210d0_after_payload=…`。
   loader.efi SHA-256
   `ceca11d6687b5147ef281197b007c104fb7032f368c6f4551ee83e1bb79b0bad`
   （备份 `.usb-backup/H-EFI-BOOT-bootx64.efi.20261228-135012.bak`）。

判定：若 `PLMCAND_TARGET` 为 `0xffffffff` 且 STATE CRC/EFP/DFP/DSOV 变真值，
则 0x210d0 就是状态块的门；若仍 `badf5040`，则带内 12 槽全否，剩带外
PLM / secure-only / 寄存器不存在三种解释。

**实测结果（2026-12-30，H 盘 19 写载荷 + loader `ceca11d6…`）：写入 0x210d0 触发 booter abort，登录界面硬挂死。** 07:39/07:40/07:41 三次 boot 全部：`BOOTER-DIRECT: halted, mailbox0=0x15 mailbox1=0x1`、`POST-BOOT: SEC2 MAILBOX0=0x00000015 WPR2_HI=0x1ffee00`、`HANDOFF-OUT ... wpr2_lo=0x01fec000 wpr2_hi=0x1ffee00`；07:38 上一版 18 写（FNV `0xa231ef61`，无 0x210d0）为干净 `mailbox0=0x0 / WPR2_HI=0x0 / wpr2_lo=0x1ffffe00`。`PLMCAND_TARGET 0x210d0_after_payload=0xbadf5040` 仍不可读；`release/RELEASE-NOTES-2.3.0-rc-ampere-diag.md` 的 deliberately-excluded 明确列出 `0x210c0..0x210d0` 有已知 abort 风险（booter mailbox error 0x15）。结论：0x210d0 不是可用 PLM 门，停止写它；H 盘已恢复金标 all-gates 载荷并移除 probe marker。证据：[tu106-wdata-19write-mailbox15-1230](evidence/tu106-wdata-19write-mailbox15-1230/README.md)。
