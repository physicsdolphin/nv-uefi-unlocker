# Issue #169 — GA10x TPC/融合控制器探针：Zotac RTX 3070（GA104 `2484`）基线 + GA102 `2208` 深度探针（`DEBUGCTRL` mask `0x0001f89d`、SW-IFF/AON reset、59 写）+ `CMD_SENSE_CTRL=3` no-op（2026-12-30，含 2026-12-29/30 补录）

来源：[Issue #169](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/169)（原始请求作者 `aston89`，2026-11-04 提交：希望 ssdiag 支持 Ampere consumer 只读 TPC floorsweep 诊断）
新评论：[评论 8216334856](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/169#issuecomment-8216334856)（`J0hnBloodborne`，2026-12-30T09:23:45Z）及 2026-12-29/30 的 7 条深度探针/复现评论（`hawtmale-oss`、`934755088`、`shieryou`、`Unbistrackted`）+ 5 个附件；归档日期 2026-12-30（2026-12-31 补录）。
本档保存 issue 正文、8 条评论快照与 5 个附件；`J0hnBloodborne` 的三段探针为评论内联（`phase2b-probe.txt`、`phase2-fusectrl.txt`、`--fuserows` 指纹摘要），无独立附件。

## 结论先行

- **卡与基线**：Zotac GeForce RTX 3070 Twin Edge OC 8GB（GA104，`10de:2484`，SUBSYS `261719DA`，`PMC_BOOT_0=0xb74000a1`，die `0xb74`，VBIOS `94.04.3A.40.67` / PG142 SKU 10，原厂 PROM 未改）在 ASUS PRIME H610M-K D4（BIOS `2611`，2023-08-11）+ i5-12400F + 32 GB DDR4-3200 + Windows 11 26H2 `26300.10251` + NVIDIA `621.24`（`32.0.16.2124`，`EnableGpuFirmware=0` LEGACY；SB OFF，HVCI runtime clear，ReBAR 8192 MiB `live_idx=13`）上：
  - **GA104 6 GPC × 4 TPC × 2 SM = 24 TPC / 48 SM 满 die；当前 23/24 TPC = 46/48 SM**；
  - 唯一缺口 **`GPC0.TPC0 [OFF]`**：`OPT=0x1`、`RECONF=0`、`CTRL=0`、`DEFECTIVE=0`、`DISABLE_CP=0`（健康 harvest OPT cut，非 `[DEF]`）；
  - `STATUS=[0x31,0x30,0x30,0x30,0x30,0x30]`、`OPT=[0x01,0,0,0,0,0]`，`STAT_GPC=0x40`、`OPT_GPC_DISABLE=0`（无整 GPC 禁用）——与 #404 `CaldurG` EVGA 3070（同 `10de:2484` / die `0xb74` / `GPC0.TPC0` 单 OPT cut）一致，构成该 ID 的第二台独立车（本次为 stock main 只读诊断，不是 GA104-extended 实验 loader）。
- **三项此前开放的 GA10x 探针结果（`ssdiag 0.9.13`）**：
  1. **`GA10X-OVR-PROBE`（`--ovr-race --sync-wpr --gpc 0 --ovr-mask 0x1`）**：post-FLR `RECONFIG_PLM(0x8200d8)=0xffffffff` 打开；`GPC0 OVR 0x820a40` 写入读回锁存 `0x0 -> 0x1 -> 0x0`；`STATUS_OPT_TPC_GPC0 0x820c38` 全程保持 `0x31`，`RESULT=PROBE-OK`、`NO-STATUS-EFFECT`（OVR 不能覆盖 `RECONF=0` 的 OPT cut），未触发驱动绑定，清理恢复 OVR=0 与 PnP enable。
  2. **宿主 `FUSE_CTRL=3`（`CMD_SENSE_CTRL`）探针（补齐 `docs/cmp-fuse-shadow.md` §12.3 空白）**：在 stock-open `FUSECTRL_PLM(0x8200f8)=0xffffffff` 且 `OPT_SECURE_CTRL_WR_SECURE(0x8205b4)=0` 下，`CMD_READ` 成功读完 832 行（`0x000..0x33f`，两遍一致）；但 `0x820000 <- 0x3` 立即读回 `0xe0040000`（IDLE，`state=4, cmd=0`），即 **`CMD_SENSE_CTRL` 被完整忽略**；与 AD107 §12.2 在 `SECURE_FUSE_RESENSE_DISABLE(0x821058)=1` 时的行为一致。
  3. **宿主 `DEBUGCTRL(0x820060)` bit5 `SENSE_ZERO` 探针**：`DEBUGCTRL <- 0x20` 在 `0x8200e0=0xffffffff` 前后均读回 `0x0`；`--fuserows` RIR 因 `DEBUGCTRL.RWL did not latch` 中止。**后续 32-bit 全量 walk 修正判读（见下方补录）**：bit5 在 GA102/GA104 硅片未布线（GA102 wired mask 为 `0x0001f89d`，bits `0,2,3,4,7,11–16`；bit1/5/22 未实现），不是 `0x820b7c=1` 或 FLR 复位单独造成；真正 resense 控制位是 bits 11–14。
- **`--fuserows` 结构指纹**：`rows_sha256=6935ee261b23fc30af8f78f16c8c54d8a0669dc16488b1cbaadd9e2abd1d6aa1`；832/832 行两遍一致；`FUSE_TAIL 0x240..0x2ff` 192/192 非零、`0x300..0x33f` 全零；71/71 `FF` 记录在 `0x0ef..0x135`；232 空闲行 `0x136..0x21d`；`row 0x05a/0x05b=0/0`。原始行与 PDI 未公开。
- **结论**：GA10x OPT cut 的三重闭合保持——OVR 锁存但无 STATUS 效果；`CMD_SENSE_CTRL` 在 `0x821058=1` 下 no-op；`DEBUGCTRL` 写不锁存。结合 #404（GA104 本地扩展 loader 三轮 `ResenseBlocked`、直接清 OPT shadow 也被丢弃、59 写全门开仍无效），**GA104 / 30 系 OPT cut 解锁在当前公开路径下不可用**；这是诊断基线与探针记录，不是解锁成功记录。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `J0hnBloodborne` |
| Issue | [#169](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/169)（`[Request] Read-only TPC floorsweep diagnostics for Ampere consumer GPUs`） |
| GPU | Zotac GeForce RTX 3070 Twin Edge OC 8GB，GA104 `10de:2484`，SUBSYS `261719DA`，REV A1，BDF `01:00.0`，`PMC_BOOT_0=0xb74000a1`，die `0xb74`；6 GPC × 4 TPC × 2 SM = 24 TPC / 48 SM；当前 23/24 TPC = 46/48 SM |
| VBIOS | `94.04.3A.40.67`（PG142 SKU 10；原厂 PROM 未改；Windows Vix Loader 仅把 max power 242 W → 260 W） |
| CPU / 主板 / BIOS | Intel Core i5-12400F / ASUS PRIME H610M-K D4 / `2611`（2023-08-11） |
| RAM / OS / 驱动 | 32 GB DDR4-3200 / Windows 11 26H2 build `26300.10251` / NVIDIA `621.24`（`32.0.16.2124`），`EnableGpuFirmware=0`（LEGACY）；SB OFF，HVCI runtime clear，ReBAR 8192 MiB（`live_idx=13`） |
| Loader / 工具 | stock `v2.3.0-rc6` `BOOTX64.EFI`；`ssdiag 0.9.13`（`pmxdrv`） |
| OVR/DEBUGCTRL 启动载荷 | `v2.3.0-rc-ampere-diag` 6 写 `v67-ga102-four-plm.bin`（SHA-256 `d2a536b090bb07e1be2e2825dd12e45ddc8df88e8e557d7d3e0384d6c249fab8`，`fnv1a32=0x03f94c46`）；无 `tx.ini`；clean FLR、native GOP、Tensor/Quadro/CANARY intact |

## 只读 floorsweep 矩阵

```text
TPC die: GA104 (6 GPC x 4 TPC x 2 SM = 24 TPC / 48 SM full die)
Active:  23/24 TPC = 46/48 SM (GR_UNIT_TPC sum=23, 6/6 GPCs readable, TOPO CHECK consistent)
Cut:     GPC0.TPC0 [OFF] (1 fuse/OFF, 0 RECONF, 0 DEF/CP)

STATUS     = [0x31, 0x30, 0x30, 0x30, 0x30, 0x30]
OPT        = [0x01, 0x00, 0x00, 0x00, 0x00, 0x00]
CTRL       = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
DEFECTIVE  = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
DISABLE_CP = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
RECONF     = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
OVR        = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
STAT_GPC   = 0x00000040   OPT_GPC_DISABLE = 0x0   OPT_GPC_DEFECTIVE = 0x0
```

Fuse/security 关键值：

```text
FUSECTRL                   0x00820000 = 0xe0040000
FUSEADDR                   0x00820004 = 0x0000023f
EN_SW_OVERRIDE             0x00820040 = 0x00000001
IFF_RECORD                 0x00820050 = 0x023f021e (rows 0x21e..0x23f: 11 WRITE_IMM + 4 RMW)
FUSEDEBUG                  0x00820060 = 0x00000000
CRC_STATUS                 0x00820070 = 0x00004555
DISABLE_SW_OVR_STAT        0x00820084 = 0x00000001
SECURE_FUSE_RESENSE_DIS    0x00821058 = 0x00000001
XV2CLK_RETIME_DIS          0x00821064 = 0x00000000
OPT_FEATURE_OVR_DIS        0x008203f0 = 0x00000000
DEBUG_FEAT_SW_OVR_EN       0x00820148 = 0x00000000
DEBUG_SW_OVR_EN            0x00820e20 = 0x00000000
SECURE_FUSE_WDATA_WR_SEC   0x0082048c = 0x00000001
OPT_SECURE_CTRL_WR_SECURE  0x008205b4 = 0x00000000
OPT_SECURE_DEBUGCTRL_WR_S  0x00820b7c = 0x00000001
```

Post-FLR PLM 状态（6 写 payload 后 Windows 内读回；与 #404 `ssdiag-pablo-2206.txt` 一致）：

- `0x823804`（`FEAT_PLM`）= `0xffffffff`
- `0x8200d8`（`RECONFIG_PLM`）= `0xffffffff`
- `0x8200e0`（`DEBUGCTRL_PLM`）= `0xffffffff`
- `0x8200d0`（`OPTB_D0_PLM`）= `0xffffff8f`（跨 FLR 复位）
- `0x8200dc` = `0xffffff8f`；`0x8200f8`（`FUSECTRL_PLM`）= `0xffffffff`；`0x8200fc`（`FUSEOPT_PLM`）= `0xffffffff`

## 三项探针的原始读数要点

### 1. `GA10X-OVR-PROBE`（`--ovr-race --sync-wpr --gpc 0 --ovr-mask 0x1`）

```text
ovr-race: ... family=ampere mode=ga10x-experimental-opt-probe RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)
  GPC 0  0x00000001 0x00000000 0x00000000 0x00000000 0x00000031
  GPC 1..5 0x00000000 ... 0x00000030 ; GPC 6 0x0000003f (absent)
plan: GPC0 mask=0x1 OVR 0x0 -> drop 0x0 / target 0x1 | STATUS 0x31 -> drop 0x1 / target 0x1 | experimental_opt=true
GA10X-OVR-PROBE: GPC0 OVR write latched 0x0 -> 0x1 (readback 0x00000001), drop -> 0 (readback 0x00000000);
  STATUS&0x1: stock=0x1 target(OVR=0x1)=0x1 drop(OVR=0x0)=0x1
cleanup: GPC0 OVR restored to 0x0 (readback 0x0); pnputil /enable-device succeeded
ovr-race: GA10X-OVR-PROBE NO-STATUS-EFFECT: OVR write/readback latched but masked STATUS bits are unchanged
  (OVR does not override the OPT cut on this die; expected with RECONF=0) - no driver trigger started
ovr-race: RESULT=PROBE-OK (OVR write/readback verified and restored; OPT cut unchanged)
```

### 2. 宿主 `FUSE_CTRL=3`（`CMD_SENSE_CTRL`）

```text
pre:  FUSECTRL_PLM 0x8200f8=0xffffffff, OPT_SECURE_CTRL_WR_SECURE 0x8205b4=0x00000000, 0x821058=0x1
test: 0x820000 <- 0x3 -> readback MISMATCH 0xe0040000 (IDLE state=4 cmd=0)
      0x820000 <- 0x0 -> readback MISMATCH 0xe0040000
post: FUSECTRL 0xe0040000, EN_SW_OVERRIDE 0x1, 0x820084=1, 0x820760=1, 0x820c38=0x31, 0x821058=1
```

同时 `CMD_READ` 在 832 行（`0x000..0x33f`）两遍一致成功——即读路径正常、命令路径 no-op，排除“寄存器不可写/传输失败”的解释。

### 3. `DEBUGCTRL(0x820060)` bit5 `SENSE_ZERO`

```text
poke 0x820060 <- 0x20 -> readback MISMATCH 0x0 (dropped or masked - PLM filter?)
poke 0x820060 <- 0x0  -> readback OK
... after 0x8200e0 = 0xffffffff: same result
--fuserows RIR aborted: DEBUGCTRL.RWL did not latch
```

## 判读与限制

1. **基线独立性与工具新鲜度**：本次基线由 stock main rc6 只读运行 + `ssdiag 0.9.13` 取得，与 #404 `CaldurG` 的本地 `GA104-extended` 实验 loader 分属不同构建；`10de:2484` 的 `GPC0.TPC0` 单 OPT cut 由此获得第二台机器的独立读回。
2. **OVR 探针有写但无 driver trigger**：`--ovr-race` 实验模式短暂写 `GPC0 OVR` 并读回，随后恢复 0；`RESULT=PROBE-OK` 只说明写能锁存，`NO-STATUS-EFFECT` 明确说明未改变 cut、未触发驱动绑定，**不是解锁**。
3. **`CMD_SENSE_CTRL` 探针只证明“该命令被忽略”**：`0x820000 <- 3` 读回 IDLE，且 `0x821058=1`；未测试清 `0x821058` 的 heavy-secure 路径（#404 已经在 GA102/GA104 上证明清 0 被拒）。
4. **`DEBUGCTRL` bit5 写不锁存**：后续 `hawtmale-oss` 的 GA102 全 32-bit walk 证明 bit5（Turing `SENSE_ZERO`）在 GA102 未布线，且 `0x8200e0=0xffffffff` 时 bits 11–14（`RESENSE_NORMAL/FPF/RECORD/KFUSE`）可锁存；`934755088` 的 GA104 本地扩展 loader 也复现 bit5 不锁存、bits 11–14 可锁存。`0x821058=1` 选择性门控 NORMAL/RECORD，FPF/KFUSE 仍执行但只改 CRC/KFUSE 状态，不动 OTP shadows。
5. **`--fuserows` 仅哈希指纹**：原始行数据与 PDI 未公开；`rows_sha256` 与各项计数供后续同型卡对照。Payload 为 `v2.3.0-rc-ampere-diag` 6 写自定义载荷（`d2a536b0…`），不是 stock rc6 自带金标，用于 OVR/DEBUGCTRL 启动；完整日志为评论内联摘录而非独立附件。
6. **适用范围**：单卡 n=1；只覆盖 GA104 `2484` 的 OPT cut + 探针，不外推到 RECONF cut、Turing 两段式 FLR 或 Ada/Blackwell。

## 后续深度探针评论（2026-12-29/30，7 条 + 5 附件）

以下为同 issue 下的独立 GA102 `2208`（RTX 3080 Ti FE）与 GA104 `2484` 样本；均声明零 `FUSE_WDATA`/`CMD_WRITE`/OTP 写、仅易失 MMIO/SEC2 L3，读回为准。

### 1. `hawtmale-oss`（GA102 `2208`，Rounds 1–9，2026-12-29）

- **卡**：RTX 3080 Ti FE（GA102，`10de:2208`，SUBSYS `153510DE`，`PMC_BOOT_0=0xb72000a1`，VBIOS `94.02.71.00.ca`）；40/42 TPC = 80/84 SM；`GPC0.TPC0` 与 `GPC1.TPC0` 为干净 OPT cut（`OPT_DISABLE=1`、`RECONF=0`、`DEF=0`、`CP=0`）；Gigabyte X570 AORUS ELITE WIFI + 5800X3D；Win11 26H2 / 621.47 LEGACY；SB ON。
- **Windows OVR probe**：`ssdiag 0.9.12 --ovr-race --gpc 0 --gpc 1 --ovr-mask 0x1 --sync-wpr --select 2208`：GPC0/1 `OVR 0x820a40+4g` 均 `0→1→0` 锁存，`STATUS` 保持 `0x1`，`RESULT=PROBE-OK`、`NO-STATUS-EFFECT`（OVR 只取消 `OPT_RECONFIG`，不取消 `OPT_DISABLE`）。
- **`DEBUGCTRL (0x820060)` 全 32-bit walk（PL0 开 `0x8200e0` 后 + SEC2 L3）**：精确 11-bit wired mask **`0x0001f89d`** = bits `0,2,3,4,7,11,12,13,14,15,16`。bit1（GA100 `RWL`）、bit5（Turing `SENSE_ZERO`）、bit22（`0x400000`）读回 0 = **GA102 硅片未实现**，不是 `0x820b7c=1` 挡 PL0 写。bit7 `SKIP_FUSE_SENSE` 锁存；bit11 `RESENSE_NORMAL`、bit12 `RESENSE_FPF`、bit13 `RESENSE_RECORD`、bit14 `RESENSE_KFUSE` 为 resense 控制位。
- **绕过 `ResenseBlocked` 直接驱动**：PL0 与 SEC2 L3 写 `DEBUGCTRL` + `FUSE_CTRL=3`：
  - `0x821058=1` 选择性门控 `RESENSE_NORMAL`/`RESENSE_RECORD` → 控制器保持 IDLE、`DSOV` 与 `OPT_*` 不动；
  - `RESENSE_FPF`/`RESENSE_KFUSE` 仍执行，仅清 `CRC_STATUS 0x820070=0x4555` 并把 `KFUSE_KEYSET_STATUS 0x825c14` 从 `0x064112ea` 改为 `0x02410000`；**0/960 OTP shadow 改变**。
- **开门与窗口 diff**：SEC2 L3 打开全部 22/22 `NV_FUSE` PLM（含 `0x8200d0`、`0x8200dc`、`0x823800/04`、`0x823b00..1c`）；24 KiB `0x820000..0x825fff` 窗口仅上述 2 寄存器变化，无未文档化寄存器；仅 11 个原本 `0xbadf510c/51aa` 的 binning/telemetry fuse 变为可读（`OPT_KAPPA_INFO 0x820178`、`OPT_IDDQ 0x8202d4`、`OPT_SPEEDO0..2 0x8204a8..b0`、`OPT_IDDQ_CP 0x820578`、`OPT_SRAM_VMIN_BIN 0x820e08`、`OPT_CPM0..2 0x821088..90`、`OPT_SPEEDO_ADJ 0x82137c`）。
- **原始 OTP / 下游**：Row 0/1 = `0x09aabd17`（`DSOV=1`）；floorsweep rows `0x124=0x020001c1`、`0x125=0x00200201`、`0x126=0x010002c1`、`0x127=0x00080301`、`0x128=0x040006c1`；`HOST2JTAG 0xc800/0xc85c=0xbadf1002`；PGRAPH GPC0 逻辑 TPC slot 5 读/写均 `0xbadf1300`（`FLOORSWEPT_NO_TARGET`，PRI ring 已被剪掉）。
- **附带发现 Quadro 活解锁**：`0x823808` 在 `FEAT_PLM=0xffffffff` 下从 `0x01000182` 写 `0x03900888`，`READOUT_0 0x233→0x300`；同 boot OpenGL smooth/twosided/cad 提升 27.95×/25.68×/30.50×（对照 `polymode_wire`/flat 0.79–0.80× 系时钟斜坡，归一化约 32.5–38.6×），无需 Quadro 驱动或 PCI ID 伪装；`FEAT_PLM` 保持打开时可在 Windows 用 `ssdiag --raw-io` 实时切换做 A/B。

### 2. `hawtmale-oss` Round 10：SW-IFF SRAM overlay（GA102 `2208`，2026-12-29）

- 用 13 写 GA102 SEC2 L3 payload 开 4 个 fuse PLM（`0x8200e0/f4/f8/fc` + `0x8200d0/d4/d8/dc` & `0x823804`），读出 34 行 factory IFF（`0x21e..0x23f`），扩展 `IFF_RECORD 0x820050` 到 `0x023f021c`，`IFF_SW_FUSING 0x820088` 可锁存 `0x1`。
- 三种 latch 顺序（`FUSEADDR=540` + `FUSEWDATA=0x1483d` + `IFF_SW_FUSING=1`、先 SW_FUSING 再地址/数据、`EN_SW_OVERRIDE=0` + `CMD_READ(540)`）均让 `FUSECTRL` 保持 IDLE，`CMD_READ(540)=0x00000000`。
- 结论：**`SW-IFF` SRAM merge buffer 在 `DSOV=1` 被硬件阻断**（`SRAM_BLOCKED_AT_DSOV1`；恢复后 stock row0 读回正确、SS/Quadro intact、正常交棒）。静态审计 `FWSEC`/`DEVINIT` 无 `FUSECTRL`/`DSOV`/`0x821058`/`OPT_TPC_DISABLE` 引用；22/22 `NV_FUSE` PLM（SEC2 bit2 也全开）；Windows 621.47 `nvlddmkm.sys` 无 fuse-write RM 控制键。完整报告见 `hawtmale-oss/ga102-3080ti-research` 的 `reports/round10-swiff-and-kernel-audit.md`。

### 3. `934755088`（ASUS GA104 `2484`，本地 GA104-extended loader，2026-12-29）

- **卡**：ASUS RTX 3070 `10de:2484`，SUBSYS `87B81043`，die `0xb74`，VBIOS `94.04.3a.00.e9`，驱动 621.47 LEGACY；23/24 TPC = 46/48 SM，唯一 OFF 为 `GPC0.TPC0` 健康 OPT cut（`0x820760=1`、`STATUS 0x820c38=0x31`、`CTRL 0x820838=0`、`0x821058=1`、`DSOV=1`、`FUSECTRL=0xe0040000`、`CRC 0x4555`）。
- 使用 `v2.3.0-rc-ampere-diag` + GA104 die entry（非 stock main），每轮 stock-signature restore/FLR verified/chain back；`ResenseBlocked` 被允许用于探针。
  - run1 bit5 + 六写：`armed_rb=0`（bit5 未布线）；六写仅 4/6 门落地；清 `0x821058`/`0x820760` 被拒；
  - run2 bit11 `RESENSE_NORMAL` (`0x800`)：`armed_rb=0x800`；`FUSE_CTRL=0xe0040000`、`nonidle=false`、polls=6、shadows=0 → `ResenseNoEffect`；
  - run3a bit12 `RESENSE_FPF` (`0x1000`)：`FUSE_CTRL=0xe0070000`、`nonidle=true`；仅 `CRC 0x4555→0`，shadows=0、DSOV=1 → `ResenseNoEffect`；
  - run3b bit14 `RESENSE_KFUSE` (`0x4000`)：锁存但控制器仍 IDLE；
  - run5 bit13 `RESENSE_RECORD` (`0x2000`)：`armed_rb=0x2000`→`after_rb=0`，控制器 IDLE、CRC 仍 0x4555；
  - run4a **CTRL 阳性对照**：`CTRL 0x820838 0→2→0` → `STATUS 0x31→0x33→0x31`，active 46→44→46 SM（证明门可写时写路径有效）；
  - run4b SW-IFF arm（`sw=1, rec=0x023f021c, addr=0x21c, FUSEWDATA=0x1483d`）：均锁存但 controller 从不执行（`poll=1`）→ `SRAM_BLOCKED_AT_DSOV1`；
  - OVR probe：GPC0 OVR 0→1 锁存、STATUS&1 不变 = `NO-STATUS-EFFECT`；
  - run2 的 doors59 payload 13 行 `ADA_GATE` 全 `0xffffffff`、`PLMSCAN FUSE readable=31/cand=12`、`RESENSE readable=37/cand=0`，但 `0x821058=0`、`0x820760=0`、`0x820084=0`、`0x820838=0` 全被拒；冷启后读回与 stock 一致（`0x820050=0x023f021e`、`0x820088=0`、`0x820584=1`、`0x820760=1`、`0x820838=0`、`0x820c38=0x31`、`0x821058=1`、`0x823804=0xffffffff`、`0x409650=0xbadf5040` 等）；跨核残留：`0x8200d4/d8/e4/e8/ec/f0/f4`、`0x823800` 在 payload+FLR 后为 `0xffffffff`，`0x8200d0/dc` 回落 `0xffffff8f`。全程 23/24 TPC 不变。

### 4. `shieryou`（GA102 `2208`，Win10 22H2，2026-12-29）

- ASRock Z690 Pro RS + i7-12700KF + Win10 22H2 `19045.6456` + 621.47；RTX 3080 Ti `10de:2208` SUBSYS `39673842`，`40/42 TPC=80/84 SM`，`GPC0.TPC0`/`GPC1.TPC0` 健康 OPT cut。
- rc6 默认：SS + Quadro PASS（`0x823808 0x00100383→0x03900888`，`READOUT_0 0x233→0x300`，CANARY intact，`VERDICT UNLOCKED`）。
- 六写 `fnv 0x03f94c46`：`ResenseBlocked`（`0x821058=1`、`DSOV=1`、40→40），RESENSE readable=34；post-FLR `0x8200d0` 回锁 `0xffffff8f`，`0x8200d8/e0/f8/fc` 仍 `0xffffffff`。
- 59 写 `fnv 0x16c1113d`：12/12 FUSE PLM + FEAT 全开，RESENSE readable=37，仍 `ResenseBlocked`；post-FLR 10/12 存活（`0x8200d0`、`0x8200dc` 回锁），`0x821058/DSOV/0x82048c/0x820760/764` 不变。
- 原始 6 份日志（loader-rc6、loader-diag6、loader-diag59 与三份 ssdiag）见 gist：<https://gist.github.com/shieryou/5bf2c6a0759ee0824499c83a48380f66>（本档仅存评论快照与链接）。

### 5. `Unbistrackted`（GA102 `2208`，Linux 7.4.0 + AMD iGPU，2026-12-29）

- **XVE 复位/冷态**：7/7 关闭的 XVE PLM 经 SEC2 L3 打开后跨 FLR、hot SBR、Linux boot 保持；`NV_XVE_RESET_CTRL 0x88700` 32-bit 可写 mask **`0x00030ffe`**（bit0 RO，bits11:1、bit16、bit17 RW）；`NV_XVE_SW_RESET 0x88718` bits1..31 mask **`0x8ffffff6`**。
- **`DEBUGCTRL.bit7 (SKIP_FUSE_SENSE)=0x80` 复位矩阵**：在 FLR、解耦 SBR（`bits[11:1]=0` 或 bit16=1）、D3hot→D0、Link Disable、`SW_RESET`（含 bit17=1）下 `0x80` 均存活且不触发 fuse-sense；只有 coupled fundamental SBR（`bit17=1` 且 `count>=1`）会清 `DEBUGCTRL` 并在 Row 0/1 OTP sense 前全清 AON（`E0/FEAT/XVE/QOVR/SS0` 回 stock，`X700=0xffe`）。
- **软件冷复位原语**：XVE PLM 打开后写 `0x88700=0x00020ffe` + `reset_subordinate` 可在不断电情况下执行完整冷态复位（回锁 PLM/FEAT/QOVR/SS0）；`bits[11:1]` 是统一 11-bit pulse counter，不是逐域 mask。
- **31 块 BAR0 SOURCE_ENABLE census + 110 个非 fuse PLM**：无隐藏 fuse/floorsweep bank；110 个关闭 `sec2_ok` PLM 打开后跨 FLR+Linux 仅 15 个存活（XVE 7/7、NV_PTRIM 8/25；PPRIV_MSTR 0/10、PPRIV_GPC3 0/10、PGC6 0/28、THERM 0/22、PBUS 0/7）；0 个新可读寄存器；`PPRIV_GPC0..3` 除 station ID/+0x004 外位相同。Linux 侧在 `nvidia.ko` 绑定时扫 live GSP/PMU/SEC2 falcon 会触发 GSP RPC `0x62`/`NV_ERR_RESET_REQUIRED`，可 `modprobe -r` + 单次 PCIe FLR 恢复。

### 6. `Unbistrackted` 附件补录（2026-12-30，5 附件）

- **XVE700 收尾**：`bit17=1` 不耦合 FLR（`PARTIAL_NON_AON_RESET`）；D3hot/Link Disable 观测不到复位；SBR `bit2 count=2` 触发 `FULL_AON_RESET`；`0x00020004` 软件冷复位后下一次正常重启进入 UEFI 冷锁态（`FEAT_PLM=0xffffff8f`），证明无 PSU 断电的冷态复位原语。
- **PGC6/PMC/PTOP 盲区**：59 写 SEC2 L3 payload `fnv 0x2fb041d3`（witness `0x1480=0xc0de3001`）在 pre-FLR 打开 46/46（39/39 PGC6 read-blocked + 4 restricted + PMC 0x80 + PTOP 0x22600/22700）；`PGC6_LO 0x118000..0x118ffc` 新可读 77/77（`BSI_RAMCTRL/DATA`、`BSI_SECURE_SCRATCH_0..11`、`AON_SECURE_SCRATCH_*`，值 0/`0x00100000`），但 **0 个隐藏 fuse/floorsweep**；post-FLR/GFW **0/46 存活**（全回锁），`0x118390` 两阶段收紧、`PPRIV_SYS 0x121914/122114` 在 Linux GSP-RM 后收紧。
- **其余 doors59 非 fuse PLM**：59 写 payload `fnv 0x5cef35ae`（witness `0x1480=0xc0de4001`）；pre-FLR 直接证明 `FBPA 0x9a0148` 拒绝 heavy-secure `0xffffffff`（保持 `0xffffff0f`）；post-FLR 15/46 完整 +1 部分存活（`XP3G_PHY 14/16`、`PMGR 0xe5c4` 完整、`0xd7d8` 部分，`FBPA_BC 0/8`、`PFB_FBHUB 0/9`）。
- **汇总 AON PLM 表**：223 个测试，50 完整 +1 部分存活，**0/57 read-blocked (`...88/cc`) 存活**；NV_FUSE 22→20（仅 `0x8200d0/dc` 回锁）、XP3G_PHY 16→14、XVE 7→7、NV_PTRIM 25→8、PGC6 71→0 等。
- **无 pre-scrubber 窗口**：GA102 最早 UEFI 样本已 `BSI_SCRATCH15 0x1180fc=0x201011bf`（`handoff=1`）、`GFW_SCRATCH=0x3ff`、`FUSE_VER 0x824140=3`；Row 0/1 sense 与 `DSOV=1`/`0x821058=1` 由硬件 `NV_FUSE` POR/fundamental-reset FSM 在 BROM 认证 FWSEC/DevInit 之前锁存。
- **直接 per-TPC 路径闭合**：`RED_SWITCH 0x502614+g*0x8000` 已使能；cut TPC slots（`lGPC0/1.TPC5`）读/易失写均 `0xbadf1300`；即使 SEC2 L3 开 RING PLM 并触发 PRI ring 重枚举，仍从被 `DSOV` 锁的 `STATUS_OPT_TPC_GPC3/5` 重建并再次剪枝。

### 附件与评论清单

| 文件 | 内容 | 字节 |
| --- | --- | ---: |
| `comment-8168575759.md` | hawkmale-oss Rounds 1–9（GA102 `2208`，DEBUGCTRL mask、Quadro 发现） | 11,844 |
| `comment-8173854297.md` | hawkmale-oss 对 32-bit walk/22 PLM/OVR 的总结 | 4,591 |
| `comment-8177155243.md` | hawkmale-oss Round 10 SW-IFF | 3,760 |
| `comment-8183484512.md` | 934755088 GA104 `2484` 本地扩展 loader 探针 | 3,549 |
| `comment-8184263852.md` | shieryou GA102 `2208` 三轮 + Post-FLR PLM 存活矩阵 | 4,907 |
| `comment-8199533223.md` | Unbistrackted XVE/DEBUGCTRL 复位矩阵 + 110 PLM census | 6,664 |
| `comment-8204458122.md` | Unbistrackted 附件说明 + PGC6/doors59 收尾 | 9,488 |
| `stage3-loader.log` / `stage4-loader.log` | 59 写探针完整 loader.log（fnv `0x2fb041d3` / `0x5cef35ae`，witness c0de3001/c0de4001） | 72,485 / 72,489 |
| `preflr-pgc6-loader.log` | PGC6 pre/post-FLR 探针完整 loader.log | 82,773 |
| `stage3-open.json` / `stage4-open.json` | 对应 post-open/FLR 存活与 diffs 摘要 JSON | 1,494 / 16,804 |

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
|---|---|---:|---|
| [`issue-169-body.md`](issue-169-body.md) | issue 正文快照（2026-11-04 原始请求） | 1,947 | `d22ad5fb13f77c264797309cb6243f0f3c8d0ed0a482d5c4ed1ffca193c76c09` |
| [`comment-8216334856.md`](comment-8216334856.md) | `J0hnBloodborne` 2026-12-30 评论快照（三段原始输出 + `--fuserows` 指纹） | 8,394 | `133c22b217f02ea9b4fd93bd1be56819006efb26c2e06b18c5e96ca28e9e3fe9` |
| 其余 7 条评论 + 5 个附件 | 见上节「附件与评论清单」；哈希全部列入 `SHA256SUMS.txt` | — | — |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 全部归档文件 SHA-256 清单（不含 README/SHA256SUMS） | — | — |

原始附件链接（`Unbistrackted`）：
[stage4-loader.log](https://github.com/user-attachments/files/36990056/stage4-loader.log)、
[preflr-pgc6-loader.log](https://github.com/user-attachments/files/36990058/preflr-pgc6-loader.log)、
[stage3-loader.log](https://github.com/user-attachments/files/36990059/stage3-loader.log)、
[stage3-open.json](https://github.com/user-attachments/files/36990060/stage3-open.json)、
[stage4-open.json](https://github.com/user-attachments/files/36990061/stage4-open.json)。

## 关联

- 同卡型/同 die 先例：[issue404-ga10x-resense-blocked-1229](../issue404-ga10x-resense-blocked-1229/README.md)（GA104 `2484` `CaldurG` 三轮 + GA102 `2206` 主报告 + `Altirix` 59 写 fallback）
- 同 issue 其他样本：[issue169-2216-zotac-gpc6](../issue169-2216-zotac-gpc6/README.md)（Zotac RTX 3080 `2216` 整 GPC6 disable + 8 TPC cuts）
- 机制文档：`docs/cmp-fuse-shadow.md` §12.2（AD107 实测）与 §12.3（30 系现状；本档已回填 GA104 `CMD_SENSE_CTRL`/`DEBUGCTRL` 探针结果）
- 相关 30 系边界：#395、#400、#415（Turing 两段式 FLR 仅限 Turing）
