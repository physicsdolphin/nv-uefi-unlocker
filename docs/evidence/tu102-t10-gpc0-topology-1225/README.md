# Tesla T10（TU102）：GPC0 可用性解锁与拓扑锁存负结果（2026-12-25）

> 结论先行：**T10 的 GPC0 无法在 EFI 预驱动阶段通过 fuse-shadow 或寄存器写加入 GR/PRI
> 拓扑。** `gpc_unlock` 可以把 GPC0 的 fuse-shadow 可用性锁存清掉、把 GPC0 的
> 健康 TPC 打开（28→33 TPC / 56→66 SM），但 `GR_TOPO 0x409604` 与
> `RING_ENUM_GPC 0x120078` 保持在原厂 `0x08040005` / `5`：
> host PL0 写、PRI ring 重枚举命令、以及 heavy-secure L3 payload 直写全部无效。
> 这不是权限问题，而是两个寄存器是复位/DevInit 时由 fuse/strap 计算并锁存的只读结果字；
> 它们没有 fuse shadow 入口。纯 GPC0（零活 TPC）进入 Windows 会硬挂死，因此 loader
> 新增 `GpcWithoutTpc` 守卫，在拓扑诊断后拒绝交棒并回滚。
>
> **2026-12-30 修正（issue #415）**：本档的“原地写/ring 命令/L3 直写无效”结论仍成立；
> 但“EFI 预驱动阶段无法刷新拓扑”需限定为**没有走两段式 FLR**。Turing FLR 会保留
> `EN_SW_OVERRIDE=1` 与 fuse-shadow 覆盖值，并让 VBIOS GFW/DevInit 重新执行，按新
> shadow 重新锁存 `RING_ENUM_GPC` / `GR_TOPO` / `PPRIV` / `THERM`——TU104 RTX 2060
> `10de:1e89` 已实证 30→44 SM / 6 GPC（[issue415-tu104-gpc0-two-pass-flr](../issue415-tu104-gpc0-two-pass-flr/README.md)）。
> 本档的 **T10 卡自身仍不适用**：其 `PCIe DEVCAP bit28=0`（不支持 FLR），且其失败
> 日志全部落在 `EMERGENCY-FLR: UNVERIFIED`。支持 FLR 的 TU102/TU106/TU116/TU117 卡
> 才是有 FLR 路径的候选。

## 目标卡与硬件状态

- 设备：**Tesla T10**，`10de:1e37` @ `0000:01:00.0`；die **TU102**
  （`PMC_BOOT_0=0x162000a1`，6 GPC × 6 TPC × 2 SM = 36 TPC / 72 SM 满 die）。
- 原厂状态：`STATUS_OPT_GPC=0x1`（GPC0 整行关闭）；活动 **28 TPC / 56 SM**
  （GPC0 无活 TPC；GPC1.TPC4、GPC5.TPC1 为 DEF；GPC0.TPC0 为 DEF）。
- 原厂拓扑字：`GR_TOPO 0x409604=0x08040005`，`RING_ENUM_GPC 0x120078=5`；
  `PTOP_FS_STATUS 0x022470=0x3f`。
- 卡不支持 FLR：`PCIe DEVCAP bit28=0`，每次失败后日志都落在
  `EMERGENCY-FLR: UNVERIFIED`，下一次尝试必须先完整断电。
- 卡身份与 DEF-TPC 风险臂另见
  [`../tu102-t10-def-tpc-1225/README.md`](../tu102-t10-def-tpc-1225/README.md)。

## 实验矩阵

| 阶段 | 构建/配置 | 关键读回 | 结果 | 日志 |
|---|---|---|---|---|
| 旧耦合实现 | 20:45 build；`gpc_unlock = GPC0`（旧实现同时写 GPC0 非 DEF TPC）；`auto=None` | `STATUS before=[0x3f,0x10,0,0,0,2]` → `after=[0x1,0x10,0,0,0,2]`（28→33 TPC，56→66 SM）；`STAT_GPC 0x1→0x0`；`PTOP_FS 0x3f→0x3d`；`GR_TOPO before/after=0x08040005`；`RING_ENUM_GPC before/after=5` | loader 认为 `RESULT OK` 并交棒；Windows 报 Code 43。坐实故障变量是**拓扑锁存陈旧**，不是已打开 TPC 有缺陷 | [`loader-2045-coupled-gpc0-code43.log`](loader-2045-coupled-gpc0-code43.log) |
| 纯 GPC0（操作者观测） | 拆分后的 `gpc_unlock = GPC0`、无 `tpc_unlock` | `STATUS_OPT_GPC` 清 0，但 GPC0 6 个 TPC 全关（期望活动 TPC=0） | 进入 Windows **硬挂死**；其后 loader 加 `GpcWithoutTpc`，在拓扑/ring 诊断完成后拒绝交棒并按快照回滚 GPC 级锁存。该轮未保存独立 loader 日志 | 见 [`../../cmp-fuse-shadow.md`](../../cmp-fuse-shadow.md) §11.2 |
| PRI ring `gpc3` | 21:38 build；`gpc_unlock = GPC0` + `tpc_unlock = all-off`；`ring_enum = gpc3`（`0x43`） | host GPC/TPC 编辑前后：33 TPC / 66 SM；`GR_TOPO=0x08040005`、`RING_ENUM_GPC=5`；`RING-STEP 1 cmd=0x43 write_rb=0x40 accepted=true polls=1 timeout=false START=0x1 INTR0=0 INTR1=0 ENUM_GPC=0x5`；selector 恢复 `0x0` | 命令被接受并自清，但枚举计数仍 5；`RingCountStale`，回滚，交棒前失败 | [`loader-2138-ring-gpc3.log`](loader-2138-ring-gpc3.log) |
| PRI ring `start4` | 21:38 build；同配置；`ring_enum = start4`（`0x04`） | `RING-STEP 1 cmd=0x4 write_rb=0x0 accepted=true polls=1 timeout=false START=0x1 INTR0=0 INTR1=0 ENUM_GPC=0x5`；selector 恢复 `0x0` | 同样无拓扑变化；`RingCountStale`，回滚 | [`loader-2138-ring-start4.log`](loader-2138-ring-start4.log) |
| P2 payload L3 直写 | 21:51 build；all-gates 12 写 + `0x00409604=0x08040006`、`0x00120078=0x00000006`，共 14 写；payload `sha256=801f9128…`、`fnv1a32=0x8e545e65`（`PROVENANCE MISMATCH ... continuing for debug`） | payload 完成：8 门全开（`DEBUGCTRL_PLM=0xffffffff` … `PMGR_E2B4_PLM=0xffffffff`），`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=8`、`SEC2 MAILBOX0=0`、`WPR2_HI=0`；`GR_TOPO before/after=0x08040005`；`RING_ENUM_GPC before/after=0x5`；`RING-BEFORE` 中 `RING_PLM=0xffffff8f`、`RING_RESET_PLM=0xffffff8f`；host 编辑仍把 28→33 TPC / 56→66 SM | 同一条写链里 8 扇 PLM 门和 WPR2 都落地，证明 L3 写原语有效；但两个拓扑字读回不变，随后 `RingCountStale` 回滚。**P2 负结果：不是权限/PLM 问题，目标寄存器在复位/DevInit 后不可写** | [`loader-2151-p2-topo14w.log`](loader-2151-p2-topo14w.log) |

## 判读

1. **`GR_TOPO 0x00409604`（PGRAPH HUB CTXCTL `UNITS`）与 `RING_ENUM_GPC 0x00120078`
   （PRI ringmaster 枚举结果）不在 fuse row/shadow 层。** Turing fuse-shadow 窗口的
   GPC 层是 `OPT_GPC_DISABLE 0x021350` / `OPT_GPC_DISABLE_CP 0x02122c` /
   `OPT_GPC_DEFECTIVE 0x0215c4` / `CTRL_OPT_GPC 0x02181c` / `STATUS_OPT_GPC 0x021c1c`
   （`0x021100..0x021ffc` 窗口）；`GR_TOPO`/`RING_ENUM_GPC` 位于普通 GR/PRI MMIO 空间，
   是初始化的下游结果字，没有 `OPT_*` / `CTRL_OPT_*` / fuse alias，也没有可写 shadow。
2. **写路径的三个层级都关闭了**：host PL0 写拒（TU106 既有实测）；host PRI
   `RING_COMMAND 0x43`/`0x04` 被接受但不改枚举；本次 heavy-secure L3 payload 直写
   也不改读回。三者共同指向硬件只读/锁存，而非权限。
3. **与 GA100/CMP 170HX 既有负证据同形**：CMP 170HX 的高安全写正对照（FBPA CFG1、
   `CTRL_OPT`）有效，但 `OPT_GPC_DISABLE`、`STATUS_OPT_GPC`、`RING_ENUM_GPC` 全部弹回，
   结论是 GPC-disable/拓扑锁存，权限级从来不是障碍
   （`reference/cmp170hx/docs/history/dead-ends.md` “Recovering extra SMs”）。
4. **GA100 VFI 的路径不是运行期写拓扑**：VFI 在 `PEX_RST` 释放/fuse 采样窗口拉低 NVVDD
   使 `DSOV=0`、fuse PLM 打开；随后 re-sense、打开软件 override、往空白 OTP 行追加 FF
   （fuseless-fuse）记录覆盖 floorsweep，最后**重新上电**让 fuse 控制器回放并由
   DevInit 重算拓扑。普通掉电/重启会清掉本轮的易失 fuse shadow；T10 要在复位前改变
   拓扑输入，必须走类似的持久 Fuse/OTP 或 VBIOS/GSP 初始化路径，而不是 EFI 阶段写
   `GR_TOPO`/`RING_ENUM_GPC` 或手动 SBR/devinit。
5. **交接保护**：`GpcWithoutTpc` 拒绝零活 TPC 的 GPC 交棒；`RingCountStale` 拒绝
   `STATUS_OPT_GPC` 已清但拓扑字仍为 5 的 Code-43 形态；失败统一按快照回滚 GPC 级
   fuse-shadow，不在同会话重试。T10 无 FLR，失败后需完整断电。

## 复现命令（离线 payload 生成）

```bash
# 12 写 all-gates 基线（sha256 91065d95…，loader 默认 pin）
falcgen synth --family tu102 --gate pivot \
  --writes 0x40966c=0x8,0x210e0=0xffffffff,0x88ab4=0xffffffff,0x8e1b0=0xffffffff,0x210dc=0xffffffff,0xe5c4=0xffffffff,0xe2b0=0xffffffff,0xe2b4=0xffffffff,0x1fa828=0x0,0x1fa824=0x1ffffe00

# P2 14 写探针（在上述 10 个 secondary 写之后插入两个拓扑直写，WPR2 收尾保持在最后）
falcgen synth --family tu102 --gate pivot \
  --writes 0x40966c=0x8,0x210e0=0xffffffff,0x88ab4=0xffffffff,0x8e1b0=0xffffffff,0x210dc=0xffffffff,0xe5c4=0xffffffff,0xe2b0=0xffffffff,0xe2b4=0xffffffff,0x409604=0x08040006,0x120078=0x6,0x1fa828=0x0,0x1fa824=0x1ffffe00
```

P2 payload 在 TU102 booter 回放中译出完整 14 条写 + 6 条 cleanup；生成物与
U 盘 payload **不入库**（资产纪律），此处仅记录命令与 SHA-256：

- 12 写 all-gates：`91065d9543d3f35b41a9dfef78ed6afcf7599d2c0aa19bfd2feb9aedb388b123`
- P2 14 写：`801f912811e15855e09f82052102f0dad6876932c6feefb88d65040d1ba94119`（64000 B）
