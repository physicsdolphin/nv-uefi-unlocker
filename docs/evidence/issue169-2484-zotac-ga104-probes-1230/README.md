# Issue #169 — Zotac RTX 3070（GA104 `10de:2484`）23/24 TPC 基线 + `GA10X-OVR-PROBE` `PROBE-OK` + `CMD_SENSE_CTRL=3` no-op + `DEBUGCTRL` 写不锁存（2026-12-30）

来源：[Issue #169](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/169)（原始请求作者 `aston89`，2026-11-04 提交：希望 ssdiag 支持 Ampere consumer 只读 TPC floorsweep 诊断）
新评论：[评论 8216334856](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/169#issuecomment-8216334856)（`J0hnBloodborne`，2026-12-30T09:23:45Z 提交；归档日期 2026-12-30）
本档保存 issue 正文与评论全文快照；评论内联三段原始探针输出（`phase2b-probe.txt`、`phase2-fusectrl.txt`、`--fuserows` 指纹摘要），无独立附件。

## 结论先行

- **卡与基线**：Zotac GeForce RTX 3070 Twin Edge OC 8GB（GA104，`10de:2484`，SUBSYS `261719DA`，`PMC_BOOT_0=0xb74000a1`，die `0xb74`，VBIOS `94.04.3A.40.67` / PG142 SKU 10，原厂 PROM 未改）在 ASUS PRIME H610M-K D4（BIOS `2611`，2023-08-11）+ i5-12400F + 32 GB DDR4-3200 + Windows 11 26H2 `26300.10251` + NVIDIA `621.24`（`32.0.16.2124`，`EnableGpuFirmware=0` LEGACY；SB OFF，HVCI runtime clear，ReBAR 8192 MiB `live_idx=13`）上：
  - **GA104 6 GPC × 4 TPC × 2 SM = 24 TPC / 48 SM 满 die；当前 23/24 TPC = 46/48 SM**；
  - 唯一缺口 **`GPC0.TPC0 [OFF]`**：`OPT=0x1`、`RECONF=0`、`CTRL=0`、`DEFECTIVE=0`、`DISABLE_CP=0`（健康 harvest OPT cut，非 `[DEF]`）；
  - `STATUS=[0x31,0x30,0x30,0x30,0x30,0x30]`、`OPT=[0x01,0,0,0,0,0]`，`STAT_GPC=0x40`、`OPT_GPC_DISABLE=0`（无整 GPC 禁用）——与 #404 `CaldurG` EVGA 3070（同 `10de:2484` / die `0xb74` / `GPC0.TPC0` 单 OPT cut）一致，构成该 ID 的第二台独立车（本次为 stock main 只读诊断，不是 GA104-extended 实验 loader）。
- **三项此前开放的 GA10x 探针结果（`ssdiag 0.9.13`）**：
  1. **`GA10X-OVR-PROBE`（`--ovr-race --sync-wpr --gpc 0 --ovr-mask 0x1`）**：post-FLR `RECONFIG_PLM(0x8200d8)=0xffffffff` 打开；`GPC0 OVR 0x820a40` 写入读回锁存 `0x0 -> 0x1 -> 0x0`；`STATUS_OPT_TPC_GPC0 0x820c38` 全程保持 `0x31`，`RESULT=PROBE-OK`、`NO-STATUS-EFFECT`（OVR 不能覆盖 `RECONF=0` 的 OPT cut），未触发驱动绑定，清理恢复 OVR=0 与 PnP enable。
  2. **宿主 `FUSE_CTRL=3`（`CMD_SENSE_CTRL`）探针（补齐 `docs/cmp-fuse-shadow.md` §12.3 空白）**：在 stock-open `FUSECTRL_PLM(0x8200f8)=0xffffffff` 且 `OPT_SECURE_CTRL_WR_SECURE(0x8205b4)=0` 下，`CMD_READ` 成功读完 832 行（`0x000..0x33f`，两遍一致）；但 `0x820000 <- 0x3` 立即读回 `0xe0040000`（IDLE，`state=4, cmd=0`），即 **`CMD_SENSE_CTRL` 被完整忽略**；与 AD107 §12.2 在 `SECURE_FUSE_RESENSE_DISABLE(0x821058)=1` 时的行为一致。
  3. **宿主 `DEBUGCTRL(0x820060)` bit5 `SENSE_ZERO` 探针**：`DEBUGCTRL <- 0x20` 在 `0x8200e0=0xffffffff` 前后均读回 `0x0`（写被丢弃/不锁存）；`--fuserows` RIR 因 `DEBUGCTRL.RWL did not latch` 中止。与 `OPT_SECURE_DEBUGCTRL_WR_SECURE(0x820b7c)=1` 和/或 `0x8200d0` 跨 FLR 复位一致。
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
4. **`DEBUGCTRL` 写不锁存**：与 `0x820b7c=1` 和/或 `0x8200d0` 跨 FLR 复位一致；单凭本次结果不能区分这两个因素，但都意味着 host 端无法用它触达 SENSE_ZERO/RIR。
5. **`--fuserows` 仅哈希指纹**：原始行数据与 PDI 未公开；`rows_sha256` 与各项计数供后续同型卡对照。Payload 为 `v2.3.0-rc-ampere-diag` 6 写自定义载荷（`d2a536b0…`），不是 stock rc6 自带金标，用于 OVR/DEBUGCTRL 启动；完整日志为评论内联摘录而非独立附件。
6. **适用范围**：单卡 n=1；只覆盖 GA104 `2484` 的 OPT cut + 探针，不外推到 RECONF cut、Turing 两段式 FLR 或 Ada/Blackwell。

## 归档文件

| 文件 | 内容 | 字节 | SHA-256 |
|---|---|---:|---|
| [`issue-169-body.md`](issue-169-body.md) | issue 正文快照（2026-11-04 原始请求） | 1,947 | `d22ad5fb13f77c264797309cb6243f0f3c8d0ed0a482d5c4ed1ffca193c76c09` |
| [`comment-8216334856.md`](comment-8216334856.md) | 报告者 2026-12-30 评论快照（含三段原始输出与 `--fuserows` 指纹） | 8,394 | `133c22b217f02ea9b4fd93bd1be56819006efb26c2e06b18c5e96ca28e9e3fe9` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上 2 个文件 SHA-256 清单（不含 README/SHA256SUMS） | — | — |

评论无附件；本档仅保存 issue 正文与评论正文快照，未改动原文。

## 关联

- 同卡型/同 die 先例：[issue404-ga10x-resense-blocked-1229](../issue404-ga10x-resense-blocked-1229/README.md)（GA104 `2484` `CaldurG` 三轮 + GA102 `2206` 主报告 + `Altirix` 59 写 fallback）
- 同 issue 其他样本：[issue169-2216-zotac-gpc6](../issue169-2216-zotac-gpc6/README.md)（Zotac RTX 3080 `2216` 整 GPC6 disable + 8 TPC cuts）
- 机制文档：`docs/cmp-fuse-shadow.md` §12.2（AD107 实测）与 §12.3（30 系现状；本档已回填 GA104 `CMD_SENSE_CTRL`/`DEBUGCTRL` 探针结果）
- 相关 30 系边界：#395、#400、#415（Turing 两段式 FLR 仅限 Turing）
