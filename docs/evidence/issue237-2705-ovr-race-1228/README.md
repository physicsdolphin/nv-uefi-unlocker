# Issue #237 评论 8149908866 — AD103 RTX 4070 Ti SUPER（`2705`）：Windows Legacy OVR 三明治成功（66→68 SM / 33→34 TPC）

来源：[Issue #237 评论 8149908866](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237#issuecomment-8149908866)（报告者 `mediaizy`，2026-12-28T12:15:53Z）
归档日期：2026-12-28

## 结论先行

- **MSI RTX 4070 Ti SUPER 16 GB（AD103 `10de:2705`，SUBSYS `1462:513e`，VBIOS `95.03.45.80.07`；驱动 `621.47` Legacy，Windows）** 通过 **纯 SS + 留开 `RECONFIG_PLM (0x8200d8)` 的 UEFI 交棒**，在 Windows Legacy 下用 `ssdiag 0.9.4 --sync-wpr --select 2705 --ovr-race` 成功回收厂态切割位 **GPC2.TPC0**，**66→68 SM / 33→34 TPC**；设备绑定 `problem=0`，**无 Code 43**。
- 厂态切割：`GPC2.TPC0` 为 RECONF 切口（`OVR 0x820a48`，`RECONF 0x820790=1`），另有整 GPC 禁用 `GPC3`（`GPC_DISABLE=0x8`）以及 GPC0/GPC1 的 TPC0 OPT 切口；解锁后矩阵合计 **34/40 TPC = 68/80 SM**（GPC3 整行 4 TPC 仍关闭，2 个 OPT OFF，0 个 RECONF，0 个 DEF）。
- **loader 侧唯一变化**：报告者所称的 AD102 六写（six-write）载荷将 `FEAT_PLM=0xffffffff`（`SS0=0x88888888`、`SS1=0x8`）和 **`RECONFIG_PLM (0x8200d8)=0xffffffff` 留开**，交棒时 `OVR=0`；报告者称载荷 SHA-256 `b6a3ea8ea1be5517bdd9bdc251431f8b4568ae4318f2c6ece8c3a36fb6bc84d7`、64000 B，**不 close D8、不写 OVR**。loader witness 在 PRE-FLR / POST-FLR / FINAL-POST-GOP 均 PASS：`STATUS=1, OVR=0, RECONF=1, GPC_DISABLE=0x8, RECONFIG_PLM=0xffffffff, GR_TOPO=0x08040006`，canary intact，链回 Windows。
- **OVR 三明治复核**：`ssdiag 0.9.4` 在设备已禁用态（`problem=22`）执行三阶段：Phase 1 arm `GPC2 OVR=1` → `STATUS=0`；`T_gsp = sync(0x1fa818)=0x08000800`；Phase 2 drop `T_gsp+90.002 ms` → `OVR=0`, `STATUS=1`；随后检测 WPR1 lock（drop→lock margin **24.500 ms**）；Phase 3 restore `WPR1-lock+1.002 ms` → `OVR=1`, `STATUS=0`；触发完成后 PnP `status=0x0180200a problem=0`，**`RESULT=RACE-OK`**。
- Windows Legacy 默认时序在本卡原样成立：`WPR_ALLOW_WRITE (0x1fa818)` anchor → WPR1 lock **114.5 ms**（4080 参考 111.7 ms），90 ms drop / 1 ms restore。
- 结论：**OVR 三明治在第二个 Ada AD103 SKU/切割位（`2705` 的 `GPC2.TPC0`）与 Windows Legacy 上得到复现**；与 [ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md) 的 4080（`2704`, `GPC1.TPC0`）形成两卡/两切口对照。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `mediaizy` |
| GPU | MSI RTX 4070 Ti SUPER 16 GB，AD103 `10de:2705`（SUBSYS `1462:513e`） |
| VBIOS / 驱动 | VBIOS `95.03.45.80.07`；驱动 `621.47`（Legacy，Windows） |
| 工具 | `ssdiag 0.9.4`；`--sync-wpr --select 2705`（OVR race，默认触发 `pnputil /enable-device`） |
| 交棒载荷 | AD102 六写（reporter: six-write）载荷，SHA-256 `b6a3ea8ea1be5517bdd9bdc251431f8b4568ae4318f2c6ece8c3a36fb6bc84d7`，64000 B；报告者列出写集 `0x1fa7cc=0xfffff0ff`、`0x1fa7c4=0xffffffff`、`0x823804=0xffffffff`、`0x8200d8=0xffffffff` |
| 平台/主板/OS build | 未提供（仅称 Windows / Legacy） |

## 交棒状态（loader witness）

报告者给出 PRE-FLR / POST-FLR / FINAL-POST-GOP 均 PASS 的同一组摘要：

```text
STATUS=1, OVR=0, RECONF=1, GPC_DISABLE=0x8,
RECONFIG_PLM=0xffffffff, GR_TOPO=0x08040006, canary intact
```

- 报告者说明：`RECONFIG_PLM (0x8200d8)` 保持 OPEN；无 D8 close、无 OVR 写；链回 Windows。
- 厂态切割位：`GPC2.TPC0`（`OVR 0x820a48`，`RECONF 0x820790=1`），由 `ssdiag` 自动选择。
- 结合附件截图：整 GPC 禁用为 GPC3（4 TPC / 0 SM），GPC0/GPC1 的 TPC0 为 OPT OFF，GPC2.TPC0 在 race 后 ON。

## OVR race 日志（报告者原文）

```text
device PnP before trigger: disabled (problem=22) - default trigger is pnputil /enable-device
PHASE 1 arm: GPC2 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK
T_gsp DETECTED: sync(0x1fa818)=0x08000800
PHASE 2 drop (T_gsp+90.002ms): GPC2 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK
WPR1 LOCK DETECTED (drop->lock margin 24.500ms)
PHASE 3 restore (WPR1-lock+1.002ms): GPC2 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
device PnP after trigger: status=0x0180200a problem=0
RESULT=RACE-OK
```

- Windows Legacy 默认值（`WPR_ALLOW_WRITE 0x1fa818` anchor、90 ms drop、1 ms restore）**未改动**即通过；anchor → WPR1 lock 114.5 ms（4080 对照 111.7 ms），drop → lock margin 24.5 ms。
- 与 4080 的 setups 唯一差别是切割位置（4080 为 `GPC1.TPC0`，2705 为 `GPC2.TPC0`，由工具自动选择）以及本卡同样由 loader 留开 `RECONFIG_PLM`。

## race 后读回（报告者原文）

```text
0x820a48 (GPC2 OVR) = 0x00000001
0x820c40 (STATUS_OPT_TPC_GPC[2]) = 0x00000000
0x823804 (FEAT_PLM) = 0xffffffff
GR_GPC_WINDOW GPC2 0x00512608 = 0x00440006 (tpc=6), GR_UNIT_TPC sum = 34 (= STATUS sum 34)
GR_TOPO 0x409604 = 0x08040006 (unchanged)
STATUS_OPT_TPC_GPC = [1,1,0,0x3f,0,0,0], OPT = [1,1,0,0xf,0,0,0]
ssdiag: VERDICT [ada]: UNLOCKED, CANARY intact
```

- GPU-Z（报告者文字自述）：`96 ROPs / 272 TMUs / 8704 Shaders (CUDA cores)`；`8704 = 68 SM × 128`，stock `8448 = 66 SM × 128`；驱动成功绑定（`problem=0`），无 Code 43。
- 附件 [ssdiag-matrix-after.png](ssdiag-matrix-after.png)（[原 URL](https://github.com/user-attachments/assets/2e7e4541-175e-4b63-bec3-73df7d274f34)，979×305，SHA-256 `ccd9e6430af919699dd9b9c50068e0d846b10959826bdd6e086d88952e3abab0`）显示 race 后 TPC 矩阵：`total: 34/40 TPC active = 68/80 SM (AD103: 7 GPC (6/6/6/4/6/6/6 TPC/GPC) x 2 SM)`；GPC0/GPC1 的 TPC0 为 `[OFF]`，GPC2 全 `[ON]`，GPC3 整行关闭（4 TPC / 0 SM），GPC4–6 全 `[ON]`；`cuts: 2 fuse/OFF, 0 RECONF, 0 protected defect DEF, 4 TPC in GPC-disabled rows`。附件是 **ssdiag 矩阵截图**，不是 GPU-Z 截图；GPU-Z 数值仅有评论文字。

## 判读与限制

1. **第二个 Ada AD103 SKU / 切割位置的 Windows Legacy 复现**：先前 [ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md) 在 4080（`2704`）验证了 `GPC1.TPC0`；本条在 4070 Ti SUPER（`2705`）验证 `GPC2.TPC0`，且 loader 只需留开 `0x8200d8`（加一个 arm token），与「纯 SS + open D8」路线一致。
2. **时序裕量单次观测**：anchor→WPR1 lock 114.5 ms、drop→WPR1 lock 24.5 ms 均为一次报告值，没有分布/多轮采样；Windows 调度抖动风险仍在，不能据此外推所有平台的默认值。
3. **实际收益仅读回与 GPU-Z 文字**：没有 CUDA SM 数、计算正确性、性能基准、功耗/温度或长稳测试；没有锁定态同机基线、S3/S4 或 Linux 验证。
4. **无原始日志附件**：评论仅有内联 race 日志、race 后读回摘录与 1 张 ssdiag 矩阵截图；没有 `loader.log`、完整 `ssdiag` 输出或 payload 二进制。载荷按资产纪律不入库，SHA-256 与写集仅来自报告者；评论称其为 six-write 但只列出 4 个显式写，未给生成命令或完整写集。
5. **未提供信息**：主板、CPU、OS build、Secure Boot/ReBAR/BAR1 状态、`tx.ini`/marker 细节、是否其他卡测试；单卡 n=1。
6. **结论边界**：这是易失 BAR0 覆盖的每次引导流程；不是 EFI 阶段持久解锁，也不构成 Windows Legacy 驱动接受性的一般证明——仅证明本卡/本驱动 `621.47` 在 OVR 三明治下绑定成功。

## 原文（评论 8149908866）

> You guys moved fast from last night , i had to catch up , good work.
>
> AD103 RTX 4070 Ti SUPER (10de:2705): 68 SMs / 34 TPC via PURE-SS-OPEN-D8 handoff + ssdiag 0.9.4 --ovr-race (Windows, Legacy)
>
> Same sandwich path as @backaround's 4080, now on the 4070 Ti SUPER (MSI 1462:513e, AD103, VBIOS 95.03.45.80.07, driver 621.47 Legacy).
>
> Handoff: the UEFI loader left FEAT_PLM=0xffffffff (SS0=0x88888888, SS1=0x8) and RECONFIG_PLM (0x8200d8)=0xffffffff OPEN, OVR=0 — six-write AD102 payload 0x1fa7cc=0xfffff0ff, 0x1fa7c4=0xffffffff, 0x823804=0xffffffff, 0x8200d8=0xffffffff (sha256 b6a3ea8ea1be5517bdd9bdc251431f8b4568ae4318f2c6ece8c3a36fb6bc84d7, 64000 B), no D8 close, no OVR write. Loader witness PASS at PRE-FLR / POST-FLR / FINAL-POST-GOP: STATUS=1, OVR=0, RECONF=1, GPC_DISABLE=0x8, RECONFIG_PLM=0xffffffff, GR_TOPO=0x08040006, canary intact; chains to Windows.
>
> Race (ssdiag 0.9.4, --sync-wpr --select 2705):
> ```
> device PnP before trigger: disabled (problem=22) - default trigger is pnputil /enable-device
> PHASE 1 arm: GPC2 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK
> T_gsp DETECTED: sync(0x1fa818)=0x08000800
> PHASE 2 drop (T_gsp+90.002ms): GPC2 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK
> WPR1 LOCK DETECTED (drop->lock margin 24.500ms)
> PHASE 3 restore (WPR1-lock+1.002ms): GPC2 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
> device PnP after trigger: status=0x0180200a problem=0
> RESULT=RACE-OK
> ```
> Windows-Legacy defaults (WPR_ALLOW_WRITE 0x1fa818 anchor, 90 ms drop, 1 ms restore) worked unchanged on this board: anchor -> WPR1 lock 114.5 ms (4080: 111.7 ms), drop->lock margin 24.5 ms.
> Only difference from the 4080 setup: our stock cut is GPC2.TPC0 (OVR 0x820a48, RECONF 0x820790=1) — auto-selected by the tool; RECONFIG_PLM was left open by the loader (the same "pure-SS + open D8" handoff).
>
> Post-race readback:
> ```
> 0x820a48 (GPC2 OVR) = 0x00000001
> 0x820c40 (STATUS_OPT_TPC_GPC[2]) = 0x00000000
> 0x823804 (FEAT_PLM) = 0xffffffff
> GR_GPC_WINDOW GPC2 0x00512608 = 0x00440006 (tpc=6), GR_UNIT_TPC sum = 34 (= STATUS sum 34)
> GR_TOPO 0x409604 = 0x08040006 (unchanged)
> STATUS_OPT_TPC_GPC = [1,1,0,0x3f,0,0,0], OPT = [1,1,0,0xf,0,0,0]
> ssdiag: VERDICT [ada]: UNLOCKED, CANARY intact
> ```
> GPU-Z: 96 ROPs / 272 TMUs, 8704 Shaders (CUDA cores), GPC2.TPC0 on; driver binds (problem=0), no Code 43.
> (GPU-Z reads 8704 = 68 SM x 128; stock 8448 = 66 SM x 128.)
>
> So the OVR sandwich is confirmed on a second Ada AD103 SKU/cut position (GPC2.TPC0 on 2705), Windows Legacy, with the loader-side change only being a payload that leaves 0x8200d8 open (plus an arm token for it).

## 关联

- 4080（`2704`）同路线完整验证，含 `AHESASC` 隔离、Linux A/B 与 Windows Legacy：[ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md)
- OVR 机制、`RECONFIG_PLM` 留开与两平面讨论：[docs/cmp-fuse-shadow.md](../../cmp-fuse-shadow.md) §13
- 文档更新：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（AD103 节）、`docs/evidence/ad103-4080-ovr-race-1228/README.md`（交叉引用）
