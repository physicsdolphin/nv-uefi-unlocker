# TU106 RTX 2070 `10de:1f07` 满血 die：两段式 FLR + Pass 2 负控（2026-12-30）

## 结论先行

- 本机（台式机 RTX 2070，TU106 满血 3 GPC × 6 TPC = 18 TPC / 36 SM，`10de:1f07` @ `0000:01:00.0`，VBIOS `90.06.18.00.ee`）用 `\tx-gpc-two-pass-nc.txt` 负控臂跑通了整条 **TPC-EDIT → PCIe FLR → post-FLR TU10x 拓扑复核 → Pass 2 FWSEC/Booter 再点火 → ReBAR 寄存器回写/Quadro 重放 → Windows 交棒** 链路。
- **零目标 shadow 写**：`requested_unlock/lock` 与 `resolved_unlock/lock` 全 0；GPC 级 `OPT/CP/DEF/CTRL`、PES、TPC status 前后均 0；`active_tpcs=18→18`、`active_sms=36→36`；`STAT_GPC=0x38→0x38`、`GR_TOPO=0x08040003→0x08040003`、`RING_ENUM_GPC=0x3→0x3`。仅执行标准 Row-0/1 re-sense + `EN_SW_OVERRIDE=1`（`FUSE_WDATA=0`，无 OTP 写）。
- **FLR 保留了软件覆盖态并触发 DevInit 重锁**：post-FLR `EN_SW=0x1`、`STAT_GPC=0x38`、全部 shadow 保持，`GR_TOPO=0x08040003`、`RING_ENUM_GPC=0x3`、最后一个 `GR_GPC_UNIT[2]@0x00512608=0xbadf1200`（预 OS IN_RESET，`present=true`）；复核 `active_gpcs=3` 通过。FLR 同时如预期清掉 `SS0/SS1`（`0x0/0x0`）与 `FEAT_PLM`（`WPR2=0x1ffffe00/0x0` 冷态）。
- **Pass 2 二次点火成功**：BME `0x0003→0x0007`，FWSEC 再次拉高 WPR2，Booter `mailbox0=0x0`，`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`；原厂签名在交棒前恢复；`ReBAR` 相关寄存器（CFG `0x80000007` / CTL `0xd01`）在 Pass 2 后回写并读回验证，Quadro（`0x409654=0x03900888` / READOUT_0 `0x3c0`）在 Pass 2 后重放并验证。需要区分：两段式 reset 后读取到的是 CFG `0x00000002`、CAP `0x00001c00`（回到 stock）与 CTL `0x00000d01`（保留），所以这一步是**恢复 ReBAR 相关寄存器**，不是重跑整个 ReBAR/Stage B 流程（Stage B 放置保持不变）。
- **最终交棒干净**：canary 完好，BME 清回 `0x0003`，`FINAL: transaction complete`，`HANDOFF-OUT ... tu10x:unlock=true`，`LoadImage`/`StartImage` 链入 `\EFI\Microsoft\Boot\bootmgfw.efi`。无 STOP、无回滚、无同会话重试。
- Windows 启动后复核：`nvidia-smi` 报 `NVIDIA GeForce RTX 2070 / 621.01 / 8192 MiB`；PnP 设备 Status `OK`、ProblemCode `0`。业主在 OS 内用 `ssdiag-0.8.39.exe` 读回确认解锁有效，并确认该流程对 Turing 本身是干净的（负控未改拓扑；二次点火后解锁态正常交棒）。

**判定**：负控通过。它验证了 TU106 上“FLR 保留 `EN_SW_OVERRIDE` 与 fuse-shadow、DevInit 重算拓扑、Pass 2 恢复 FEAT 选择器”的两段式机制本身，且不改动满血 die 的活动拓扑。它**不**验证整组 GPC 解锁（满血 die 没有 GPC 可回收）；TU102/TU106/TU116/TU117 的 `gpc_unlock` 真实解锁仍需有整 GPC 禁用位的卡验证（目前仅 #415 TU104 单卡 n=1）。

## 配置

| 项 | 值 |
|---|---|
| loader | `H:\EFI\BOOT\bootx64.efi`，1770496 B，SHA-256 `48ed591a918237ffbc4f4c8d8c3cbd404afe680875840777b04133d6291f8c83`（v2.3.0-rc6, built 2026-12-30 08:14:50 +08:00，TX build） |
| 旧 loader 备份 | `H:\EFI\BOOT\bootx64.efi.bak-20261230-two-pass-nc`，SHA-256 `ceca11d6687b5147ef281197b007c104fb7032f368c6f4551ee83e1bb79b0bad` |
| 载荷 | `v67-tu10x-four-plm.bin` all-gates 12 写，64000 B，FNV1a32 `0xa3e49685`，SHA-256 `91065d9543d3f35b41a9dfef78ed6afcf7599d2c0aa19bfd2feb9aedb388b123` |
| 负控 marker | `\tx-gpc-two-pass-nc.txt`（0 B） |
| `tx.ini` | 未改，`output=ultrafast`、`wpr=small`、`rebar=auto`、`rebar_route=cya_cfg`、`rebar_realloc=best-effort`、`preserve_log`，SHA-256 `b6a51952559ce07addc4a2de37e3ae04f4c4414c855f53b451e60ee9a40e6e24` |
| 备份 | `H:\tx.ini.bak-20261230-two-pass-nc` |
| 实验后状态 | 已从 H 盘移除 `\tx-gpc-two-pass-nc.txt`（避免每次引导重复跑负控）；loader 保留新 rc6 构建，旧 loader 备份保留 |

## 关键日志摘录

| 阶段 | 关键读回 |
|---|---|
| 负控 armed | `TPC-EDIT: ARMED for 10de:1f07: NEGATIVE CONTROL \tx-gpc-two-pass-nc.txt ...` |
| die/计划 | `DIE TU106 (die_id=0x166) 3 GPC x 6 TPC = 18 TPC / 36 SM full-die`；`changed=false`；`GPC-UNLOCK requested=[false,...]` |
| 编辑前/后 | `STATUS before=[0x0,...] after=[0x0,...] active_tpcs=18->18 active_sms=36->36 STAT_GPC before=0x38 after=0x38`；`GR_TOPO before=0x8040003 after=0x8040003 RING_ENUM_GPC before=0x3 after=0x3` |
| re-sense / 覆盖 | `SHADOWS restored=8 failed=0 non_overridable_dropped=2 ... EN_SW 0x0 -> 0x1 ... wdata=0x0`；`RESULT OK - active TPC 18 -> 18, SM 36 -> 36` |
| FLR | `FLR: PCIe cap @0x78 DEVCAP=0x11908de1 advertises FLR`；`POST-FLR: WPR2=0x1ffffe00/0x0`；`POST-FLR selectors: ss0=0x0 ss1=0x0` |
| post-FLR 复核 | `EN_SW=0x1 STAT_GPC=0x38 ... GR_TOPO=0x8040003 RING_ENUM_GPC=0x3 expected_gpcs=3 STATUS_TPC=[0,...] PES_OPT=0x0 ...`；`GR_GPC_UNIT[2]@0x00512608=0xbadf1200 present=true`；`GPC-TPO VERIFIED active_gpcs=3` |
| Pass 2 | `GPU BME re-armed (cmd=0x0003 -> 0x0007)`；`FWSEC re-ignited, WPR2 up`；`Booter mailbox0=0x0`；`POST-PASS2 FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x00000008` |
| ReBAR 寄存器回写 | reset 后 pre-write：`CFG 0x88dcc=0x00000002`、`CAP 0x88bbc=0x00001c00`、`CTL 0x88bc0=0x00000d01`；随后 `CFG 0x88dcc wrote 0x80000007 -> readback 0x80000007 OK`；`CTL 0x88bc0 wrote 0x00000d01 -> readback 0x00000d01 OK`；`CYA ... left untouched` |
| Quadro 重放 | `SELECTOR RESULT: QUADRO 0x409654=0x03900888 ... READOUT_0 0x409660=0x000002f3->0x000003c0`；`ok=true` |
| 终态 | `GPC-FLR: two-pass whole-GPC commit complete ...`；`CANARY-SET ... readback ok`；`FINAL: transaction complete`；`HANDOFF-OUT ... tu10x:unlock=true`；`CHAIN: ... StartImage enter` |

> 备注：`HANDOFF-OUT` 行里另一组 `ss0/ss1/readout1/feat_plm=0xbadf5040` 是既有日志一直存在的直读形态（含 12-26/12-28 正常日志）；该行的 `tu10x:` 汇总读回为 `plm=0xffffffff ss0=0x88888888 ss1=0x8 readout=0`，且 `POST-PASS2` 已单独验证。

## 归档文件

| 文件 | 内容 | 尺寸/字节 | SHA-256 |
|---|---|---|---|
| [`loader.log`](loader.log) | 完整 UEFI loader 日志（251 行，`C:\Users\YLW-DORM\Documents\loader.log` 原件逐字节副本） | 35081 | `c29ca592dc2f2e9960c466dda0452ff9fde87a811e5983ef326d6640be142c8e` |

## 关联

- 负控臂说明：[`docs/cmp-fuse-shadow.md`](../../cmp-fuse-shadow.md)（`\tx-gpc-two-pass-nc.txt` 条目）
- #415 机制与主线集成：[`docs/evidence/issue415-tu104-gpc0-two-pass-flr/README.md`](../issue415-tu104-gpc0-two-pass-flr/README.md)
- 满血 die 事实参考：[`docs/evidence/tu102-t10-gpc0-topology-1225/README.md`](../tu102-t10-gpc0-topology-1225/README.md)
