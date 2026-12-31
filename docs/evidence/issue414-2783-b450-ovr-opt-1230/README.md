# Issue #414 — RTX 4070 SUPER（AD104 `2783`）/ ASRock B450 / 5700X：Form B（0 DEF）+ TX 易失性冷循环 + OVR 56→58 SM + 正确性 PASS + OPT 层负结果；追评补原始附件

来源：[Issue #414](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/414)（报告者 `relaynoir`，2026-12-29T18:30:59Z 提交；2026-12-29T22:09:47Z 追评 OPT 负结果；2026-12-30T16:39:55Z 追评 comment `8227688695` 补 `issue414-evidence.zip`；归档日期 2026-12-30，附件追评归档 2026-12-31）

## 结论先行

- 报告者在 **ASUS RTX 4070 SUPER 12 GB（AD104 `10de:2783`，SUBSYS `899E1043`，BDF `0a:00.0`，VBIOS `95.04.69.80.4d`，AD104 A1，原厂 VBIOS 预先备份）** + ASRock B450 Gaming-ITX/ac（BIOS P5.20）/ Ryzen 7 5700X / 32 GB DDR4-3600 / Windows 11 26H2 `26300.10251` / 驱动 581.80 LEGACY 上，正文声称用官方 **v2.3.0-rc6** + `ssdiag 0.9.13`：
  - **Run 1（TX-only 验证 + 冷循环）**：30 s 确认闸门；`POST-GOP XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff`、`HANDOFF-OUT ss0=0x88888888 ss1=0x8 readout1=0 canary=intact`、`Quadro override disabled - no override write`、`FINAL transaction complete`；只做 SS 后矩阵仍 56 SM；**完整断电冷启后 `RECONFIG_PLM` 读回 `0xffffff8f`（closed stock）——易失性实证**；
  - **Run 2（同 boot OVR）**：`ssdiag 0.9.13 --ovr-race --sync-wpr --gpc 1 --select 2783` → `RESULT=RACE-OK`、PnP `problem=0`、`GPC1.TPC0` 回收后 **28/30→29/30 TPC = 56/60→58/60 SM / 7168→7424 CUDA / 224→232 TMU**；`VERDICT [ada]: UNLOCKED`、canary intact；CUDA `MultiProcessorCount=58`；GPU-Z 7424 shaders / 80 ROP / 232 TMU；
  - **同 boot 正确性/稳定性**：known-answer 2048³ FP32 GEMM vs CPU 参考 `max abs err=0.000164` PASS；9.66 GB 显存 chunked XOR 0 mismatches PASS；8192² GEMM 循环 3287 iters / 142 s 干净；FiveM ~40 min 无花屏/TDR，Event Viewer 无 Display/nvlddmkm/WHEA 事件（主观 FPS 提升，无受控基准）。
- **Form B 拓扑**：`GPC0.TPC0` OPT/fuse 关闭 + `GPC1.TPC0` plain RECONF，**0 DEF**；回收后 `GPC0.TPC0` 仍 OPT 关闭。
- **OPT 层 `GPC0.TPC0` 软件清除负结果**：
  - 四态捕获（cold-stock / post-TX / post-race / post-race2，45-offset allowlist）：`OPT_DIS[0]=1` 在所有状态不可变；仅 `RECONFIG_PLM`/`FEAT_PLM`（TX 打开）、`OVR[1]`、`STATUS[1]` 变化；CTRL bank 全 0；`FUSEOPT_PLM` 即使 stock 也 open；
  - 只读 gate 探针（58 SM 状态）：`DSOV 0x820084=1`、`SECURE_FUSE_RESENSE_DISABLE 0x821058=1`、`FUSE_EN_SW_OVERRIDE 0x820040=1`、`TPC_FLOORSWEEP_PLM 0x8200d0=0xffffff8f`、`NV_PJTAG 0xc800-0xc8fc` 全 `0xbadf1002`、`SBFE 0x820314=0xbadf5040`；
  - OVR[0] 探针（TX-boot 静止、PnP 禁用、单次有界写）：`OVR[0] 0→1` 读回 OK，`STATUS[0]` 保持 1，恢复 0 → 本地 `NO-STATUS-EFFECT`，验证 AD104 `STATUS = OPT | (RECONF & ~OVR) | CTRL`；
  - 结论（报告者）：58→60 SM 受 **DSOV / resense** 门控，不在 GSP 时序/OVR/FLR/PRI ring/PLMs；剩余路径 OTP 编程、VFI 超出范围。
- **2026-12-30 追评（comment `8227688695`）补齐原始附件 `issue414-evidence.zip`（15 文件）**：
  - 提供完整 `race-gpc1-2026-12-29.txt`（`T_gsp +1259.230 ms`、drop `+1349.233 ms`、WPR1 lock `+1374.730 ms`、margin **25.500 ms**、restore `+1375.733 ms`、`RESULT=RACE-OK`、PnP `problem=0`）、45-offset 四态捕获、DSOV/PJTAG/resense/OVR[0] 探针日志与两份 loader 日志（只读 + SS TX）。
  - **重要版本差异**：附件中 `loader-readonly-2026-12-29.log` 与 `loader-ss-tx-2026-12-29.log` 均为 **`v2.3.0-rc5`（built Fri 2026-12-25 22:54:30/53 +08:00）**，payload `fnv1a32=0xeee86a93` 匹配 rc5 钉值；与 issue 正文声称的 **`v2.3.0-rc6` / `4964b490…`** 不一致。附件不含 rc6 loader 日志，本档按原始字节归档并标注差异，待报告者澄清。
  - `gpc0-post-race.txt` 与 `gpc0-post-race2.txt` 逐字节相同（同一 SHA-256）；`OPT_DIS[0]` 等关键位在四份捕获中不变。
- **边界**：原始附件已补（15 文件）；附件 loader 日志版本为 rc5 而非正文的 rc6；无性能 A/B、无长稳/温度/功耗、S3/S4/SB-on 未测。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `relaynoir` |
| Issue | [#414](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/414)（2026-12-29，open；标签 `documentation`/`report`/`ada`/`desktop`） |
| GPU | ASUS RTX 4070 SUPER 12 GB，AD104 A1 `10de:2783`，SUBSYS `899E1043`，BDF `0a:00.0`，VBIOS `95.04.69.80.4d`，原厂 VBIOS |
| CPU / 主板 / BIOS | Ryzen 7 5700X / ASRock B450 Gaming-ITX/ac / BIOS P5.20 |
| RAM / OS / 驱动 | 32 GiB DDR4-3600；Windows 11 26H2 build `26300.10251`；NVIDIA 581.80 LEGACY |
| 显示 / 平台 | 单卡直连显示；PCIe x16 Gen3（主板限制）；HVCI/blocklist ON、Secure Boot OFF、ReBAR enabled；RTD3 absent（D3 allowed） |
| 进入方式 | SD 卡 `EFI/BOOT/BOOTX64.EFI`，F11 一次性菜单；`make-usbroot.ps1 -Family 40 -NoInstallPrompt`；`tx.ini`：`chain_target = Windows bootmgfw`、`quadro = false`（显式关闭）；保留 30 s 确认闸门（附件 TX 日志实际为 Enter 确认；`tx.ini` 文件内容未附，`loader-ss-tx` 记 `TX-ROOT-DIR: tx.ini size=152`） |
| 工具 / 哈希（正文） | 声称 v2.3.0-rc6（zip `d5791793…`，TX EFI `2fae1de2…`，payload golden `4964b490…`）；`ssdiag 0.9.13`（`12ba7dac…`）；无本地修改 |
| 工具（附件实测） | 附件两份 loader 日志均为 **v2.3.0-rc5**（`built Fri 2026-12-25 22:54:30 +08:00` TX / `22:54:53 +08:00` read-only）；TX payload `v67-ad102-four-plm.bin` 64,000 B `fnv1a32=0xeee86a93`，日志写 `matches the pinned image (ad102)`；与正文 rc6 声明矛盾 |

## 证据（issue 内联）

### Run 1 — TX-only + 冷循环

- 报告者内联：`POST-GOP XVE_PLM=0xffffffff RECONFIG_PLM=0xffffffff (gates intact after GOP reconnect)`；`HANDOFF-OUT ss0=0x88888888 ss1=0x8 readout1=0 canary=intact`；`Quadro override disabled - no override write`；`FINAL transaction complete`。
- 附件 TX 日志 `loader-ss-tx-2026-12-29.log`（71,315 B，ASCII CRLF，实际为 rc5）：
  - `PCI 0000:0a:00.0 10de:2783`；`TX: device 10de:2783 -> asset family 'ad102'`；`TX-ROOT-DIR: tx.ini size=152`；`TX: payload fnv1a32=0xeee86a93 matches the pinned image (ad102)`；`CONFIRM: Enter pressed`。
  - `POST-BOOT: FEAT_PLM=0xffffffff SS0=0x44711155 SS1=0x0`；`POST-BOOT: FACTORY FEAT_READOUT_1=0x00410080`；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8`；`TX: execution verified`；`TX: stock signature restored`；`PCIe FLR triggered`；`POST-FLR: verified (selectors survive AON)`；`CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok`；`POST-GOP: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8 READOUT_1=0x00000000 ... CANARY=intact`；`FINAL: transaction complete, all DMA released, bridge BME restored`；`HANDOFF-OUT ... ga/ada:ss0_unlock=true ss1_unlock=true plm_open=true`；`LoadImage ok` / `StartImage enter`。
  - 日志中无 Quadro override 写入行（与 `quadro=false` 一致）。
- 附件只读日志 `loader-readonly-2026-12-29.log`（14,311 B，ASCII CRLF，rc5 read-only build）：枚举到 `0000:0a:00.0 10de:2783`，读取 FEAT 等只读样本并链回 Windows。
- 四态捕获的 `gpc0-cold-stock.txt` 与 `gpc0-post-tx.txt` 直接显示 TX 前后：`0x8200d8`（RECONFIG_PLM）与 `0x823804`（FEAT_PLM）由 `0xffffff8f` 变为 `0xffffffff`；冷循环后 `RECONFIG_PLM` 回到 `0xffffff8f` 的完整断电序列为报告者叙述（捕获文件本身给出 closed-stock 与 post-TX 两个状态）。
- 同 boot：`ssdiag FEAT_PLM OPEN`、SS0/SS1 full speed、`XVE_PLM OPEN`、raw `0x8200d8=0xffffffff`、canary intact，220 W stock；矩阵仍 **56 SM**（TX-only 不开 TPC）。

### Run 2 — OVR race

- 命令：`ssdiag --ovr-race --sync-wpr --gpc 1 --select 2783`。
- 原始 race stdout（`race-gpc1-2026-12-29.txt`，UTF-16LE + BOM/CRLF）：`BAR0=fb000000 PMC_BOOT_0=0x194000a1 family=ada mode=ada-reconf RECONFIG_PLM(0x008200d8)=0xffffffff (OPEN)`；GPC scan `GPC0 OPT_DIS=1 / STATUS=1`、`GPC1 RECONF=1 / STATUS=1`、`GPC2–4` 全 0、`GPC5–11 STATUS=0x3f`；plan `GPC1 mask=0x1 ... experimental_opt=false`；PnP disable（`problem=22`）→ arm → enable 触发；Phase 1 `OVR=1/STATUS=0`；`T_gsp +1259.230 ms`；Phase 2 drop `+1349.233 ms`（`T_gsp+90.002 ms`）`OVR=0/STATUS=1`；WPR1 lock `+1374.730 ms`（`WPR1_LO 0x1ffffe00→0x02fc2800`，**margin 25.500 ms**）；Phase 3 restore `+1375.733 ms`（`lock+1.002 ms`）`OVR=1/STATUS=0`；final `OVR=0x1 STATUS=0 PMC_BOOT_0=0x194000a1 OK`；PnP after `status=0x0180200a problem=0`；**`RESULT=RACE-OK`**。
- 后验证：CUDA `MultiProcessorCount=58`；GPU-Z 7424 Unified shaders / 80 ROP / 232 TMU；`GPC0.TPC0` 仍 OPT 关闭（STATUS GPC0=1），未尝试 OPT 写。
- 观测：Explorer/taskbar 在 PnP 重枚举后短暂异常，重启 shell 恢复；驱动接受，无 Code 43。

### 同 boot 正确性 / 稳定性

- Known-answer GEMM 2048³ FP32 vs CPU reference：`max abs err 0.000164 PASS`。
- VRAM pattern 9.66 GB chunked XOR：`0 mismatches PASS`。
- Sustained 8192² GEMM loop：`3287 iters / 142 s`，clean。
- FiveM ~40 min：clean，无 artifacts/TDR；Event Viewer 0 Display/nvlddmkm/WHEA events；主观 FPS 提升，无受控 before/after 基准。

### OPT 层负结果（报告者 `relaynoir`，2026-12-29T22:09:47Z；原始捕获见 2026-12-30 追评）

- 卡片 stock form：`GPC0.TPC0` OPT-layer（`OPT_DIS=1, RECONF=0, CTRL=0, DEF=0`），`GPC1.TPC0` RECONF（已回收，58 SM）。
- 问题：能否软件清 `OPT_DIS[0]`/`STATUS[0]` 到 60 SM？答：本卡不能，附读数。
- 四态捕获（45-offset allowlist：OPT_DIS/RECONF/CTRL/OVR/STATUS/DEF/CP banks + PLMs）：
  - `gpc0-cold-stock.txt`：`0x8200d8=0xffffff8f`、`0x823804=0xffffff8f`、`0x820760(OPT_DIS0)=1`、`0x82078c(RECONF1)=1`、`0x820a44(OVR1)=0`、`0x820c38(STATUS0)=1`、`0x820c3c(STATUS1)=1`、`0x8200fc(FUSEOPT_PLM)=0xffffffff`。
  - `gpc0-post-tx.txt`：仅 `0x8200d8`、`0x823804` 变为 `0xffffffff`；`0x820760=1`、`0x82078c=1`、`0x820a44=0`、`0x820c3c=1` 不变。
  - `gpc0-post-race.txt` 与 `gpc0-post-race2.txt`：两者 SHA-256 相同（逐字节一致）；仅 `0x820a44(OVR1)=1`、`0x820c3c(STATUS1)=0` 变化；`0x820760=1`（`OPT_DIS0` 不变）、`0x82078c=1`、`0x820c38=1`、`0x8200fc=0xffffffff` 不变。
  - CTRL bank `0x820838–0x82084c` 全 0；结论：`OPT_DIS[0]=1` 在所有可观测状态不可变，仅 `RECONFIG_PLM`/`FEAT_PLM`（TX 打开）、`OVR[1]`、`STATUS[1]` 变化。
- 只读 gate 探针（原始文件）：
  - `gpc0-dsov-probe.txt`：`0x820000=0xe0040000`、`0x820040=1`（FUSE_EN_SW_OVERRIDE）、`0x820084=1`（DSOV）、`0x8200d0=0xffffff8f`（TPC_FLOORSWEEP_PLM）、`0x820314=0xbadf5040`（SBFE）、`0x8203f0=0`、`0x820410/0x820434/0x82048c=1`、`0x821058=1`（SECURE_FUSE_RESENSE_DISABLE）、`0x8200f8/0x8200fc=0xffffffff`。
  - `gpc0-pjtag.txt`：`0xc800–0xc8fc` 共 64 offsets 全为 `0xbadf1002`。
  - `gpc0-resense-probe.txt`：`0x820040=1`、`0x8200fc=0xffffffff`、`0x820760=1`、`0x820c38=1`、`0x821058=1`（与 58 SM 状态一致）。
- OVR[0] probe（`ovr0-probe-*.txt`）：pre `0x8200d8=0xffffffff`、`0x820760=1`、`0x820788=0`、`0x820838=0`、`0x820a40=0`、`0x820c38=1`；`poke 0x820a40 <- 0x1 -> readback OK`；read `0x820760=1`、`0x820a40=1`、`0x820c38=1`；`poke 0x820a40 <- 0x0 -> readback OK`；post `0x820a40=0`、`0x820c38=1` → 本地 `NO-STATUS-EFFECT`，确认 `STATUS = OPT | (RECONF & ~OVR) | CTRL` on AD104。
- 结论：58→60 SM 受 DSOV/resense 门控，不是 GSP 时序、OVR、FLR、PRI ring 或 PLMs；剩余 OTP 编程、VFI 超范围。58 SM + SS 保持稳定：正确性 PASS、race x3 可重复。
- 报告者注明分析由 SI（Vigil/Kimi/Luna review chain）协助；硬件工作与风险由报告者承担。

## 2026-12-30 追评：原始附件与版本核对

追评正文快照见 [`comment-8227688695.md`](comment-8227688695.md)，原始附件为 [`issue414-evidence.zip`](issue414-evidence.zip)（15 文件，解压 112,562 B）。

- 12 份 `.txt` 捕获/探针为 **UTF-16LE + BOM/CRLF**（PowerShell 重定向原样）；两份 `loader-*.log` 为 ASCII + CRLF；数据未重编码。
- **版本差异**：两份 loader 日志的 banner 均写 `nv-uefi-unlocker v2.3.0-rc5`，build 时间为 `Fri 2026-12-25 22:54:30 +08:00`（TX）与 `22:54:53 +08:00`（read-only），payload `fnv1a32=0xeee86a93`；正文声称 `v2.3.0-rc6`、`zip d5791793…`、`TX EFI 2fae1de2…`、payload golden `4964b490…`。两者不一致，附件没有任何 rc6/`0x4964b490` 证据；不能把这份 rc5 日志当作 rc6 运行证明，需报告者澄清（可能是更早一轮 rc5 运行的证据）。
- 附件还显示：`loader-ss-tx` 的 `POST-BOOT` 厂态 selector 为 `SS0=0x44711155 SS1=0x0`，写后 `0x88888888/0x8`；`quadro=false` 下日志无 Quadro override 写入行；`CONFIRM: Enter pressed`（非 30 s 超时）；`loader-readonly` 为只读 build 枚举 + 采样 + 链回。
- 四态捕获的 `gpc0-post-race.txt` 与 `gpc0-post-race2.txt` 字节相同；即“四态”实际是 3 个不同寄存器快照（cold-stock / post-TX / post-race=post-race2），但后者两次捕获一致支持状态稳定。

## 判读与限制

1. **Form B 0-DEF 拓扑的清晰样本**：`GPC0.TPC0` OPT + `GPC1.TPC0` plain RECONF，且 `GPC0` OPT 层不可软清；与 #406/#419 同卡型互为补充。
2. **TX-only 冷循环易失证明 + 同 boot 正确性套件（修正版本口径）**：正文称 rc6；附件 loader 日志实为 v2.3.0-rc5（payload `0xeee86a93`）。四态捕获与 `loader-ss-tx` 确认 TX 前后 `0x8200d8`/`0x823804` `0xffffff8f→0xffffffff`，closed-stock 捕获为 `0xffffff8f`；`RECONFIG_PLM` 冷断电回 `0xffffff8f` 的完整序列仍主要来自报告者正文叙述。known-answer GEMM、9.66 GB XOR、8192² 持续、FiveM 40 min 均通过（正文内联）。
3. **OPT 负结果已有原始寄存器捕获**：45-offset 四态 + DSOV/PJTAG/resense/OVR0 探针已归档；`SECURE_FUSE_RESENSE_DISABLE=1` 阻断 Row-0/1 re-sense（见 `docs/tx-ini.md` 与 `docs/cmp-fuse-shadow.md`、GA10x 对比）；`FUSE_EN_SW_OVERRIDE=1` 只影响 floorsweep，不足以清 `OPT_TPC_GPC0_DISABLE`；`OVR[0]` 写 1 不影响 STATUS 与公式一致。捕获只覆盖本卡/这些状态，不证明所有写路径。
4. **无性能 A/B**：只做正确性/稳定性；无基准增益倍数、无功耗/温度长稳、无 S3/S4/SB-on；`FPS improvement` 为主观。`RTD3 absent` 但桌面平台不作为回锁路径。
5. **与 #374**：同卡型 `tpc_unlock` 在 AD104 被拒（`die_id=0x000`、`ETpcEdit` + emergency FLR），本报告走 OVR 路线，不涉及该路径。
6. **附件边界**：本目录现有 README、追评快照、zip 与 `SHA256SUMS.txt`；原始附件 15 文件已随 zip 归档，无重复附件；`loader.log` 版本差异（rc5 vs 正文 rc6）是本档最重要的未决项。

## 附件与校验

| 文件 | 说明 | 字节 | SHA-256 |
|---|---|---:|---|
| [`comment-8227688695.md`](comment-8227688695.md) | 报告者 2026-12-30 追评正文快照（API 原文） | 386 | `94ad800a62876b6211f40901e490c05fc8aa01fe33701094e60734613293dd07` |
| [`issue414-evidence.zip`](issue414-evidence.zip) | 追评原始附件 zip（15 文件，解压 112,562 B） | 25,470 | `ae960b85cea158f3f54f9847c89e887eb81dd31aba22033c58882bf4d0460ca2` |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | 以上文件 SHA-256 清单（不含 README/SHA256SUMS） | — | — |

原始链接：<https://github.com/user-attachments/files/37019075/issue414-evidence.zip>。未发现重复附件，zip 只归档一份。

### `issue414-evidence.zip` 内容（15 文件，按路径）

| 路径 | 字节 | SHA-256 |
|---|---:|---|
| `gpc0-cold-stock.txt` | 2,886 | `08df93213defa2d6fe5ecc7fbc3effa0686e40f6c357e80c682dac321d64ef05` |
| `gpc0-dsov-probe.txt` | 1,710 | `806ef8cfe184d632b206102e2cf37a0cf082f6d2dfef38d9a56dcaf6afad11f8` |
| `gpc0-pjtag.txt` | 3,694 | `55dfd75541517518190681cf655cee5d1c5decc2d3f9e68809248a0688fda7d0` |
| `gpc0-post-race.txt` | 2,886 | `e990d3778fd4a73e2edcf1f87f5fd53d9642dfe599d589cc156996b3d20a1903` |
| `gpc0-post-race2.txt` | 2,886 | `e990d3778fd4a73e2edcf1f87f5fd53d9642dfe599d589cc156996b3d20a1903` |
| `gpc0-post-tx.txt` | 2,886 | `18364e56bdd8a889862ec5eb90bbf422c7e6c36ee78cb6a9a1a43453c5d743ed` |
| `gpc0-resense-probe.txt` | 644 | `84070fbaa52f510fb8c978ee8a8d24b89c91712ee208841634b91e2c62b148dd` |
| `loader-readonly-2026-12-29.log` | 14,311 | `6b57928cc5373183c8c0dc00529945398c41a3a6c5f03e2db9c35b206b9e4282` |
| `loader-ss-tx-2026-12-29.log` | 71,315 | `700b8ddd48d7c81b6abf65678417fa5f146bf78fae4e17cee9ebaba55499363f` |
| `ovr0-probe-post.txt` | 476 | `c332fd7b54a8a26887157954bcc54082d8328169609489007baf02e2bb47a631` |
| `ovr0-probe-pre.txt` | 700 | `b202f1cd2a90ad48d3478913f3052d05a04278411a80ae2016b676b16b1257db` |
| `ovr0-probe-read.txt` | 532 | `92bb2ece1826c70736a26554518629defb3904f4915e8b780d3e5a8f15839a89` |
| `ovr0-probe-restore.txt` | 664 | `e0d68a99fe45caef886e08bf244784a2bfdaaf45c900960002e2bab6d2ea5197` |
| `ovr0-probe-write.txt` | 664 | `dea4b278a003114540371c40163cccadfc6b74ff6f51a4008d9f83f5e2671c53` |
| `race-gpc1-2026-12-29.txt` | 6,308 | `f8d9e24e64b68831a60afb5386a8d6694ea1c4a286f45423c16e11803b22e212` |

## 关联

- 同卡型 `2783`：[issue406-2783-gigabyte-moe-gguf-1230](../issue406-2783-gigabyte-moe-gguf-1230/README.md)、[issue419-2783-gigabyte-b650p-ovr-1230](../issue419-2783-gigabyte-b650p-ovr-1230/README.md)、[d358-2783-relaynoir-ovr-1229](../d358-2783-relaynoir-ovr-1229/README.md)（D#358 评论 20888568）
- AD104 OVR/机制：[issue237-2786-ad104-linux-ovr-1228](../issue237-2786-ad104-linux-ovr-1228/README.md)、#374、#396
- 文档：`docs/compatibility.md` AD104 节、`docs/cmp-fuse-shadow.md` §13、`docs/tx-ini.md`（DSOV/resense）
