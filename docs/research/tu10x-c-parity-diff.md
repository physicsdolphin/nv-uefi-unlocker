# TU10x 成功实现 × main 差分清单（Phase B，2026-10-31）

> 方法：travis-mcdevitt fork `2654419e`（本仓 `reference/travis-mcdevitt-fork/`）的 `docs/evidence/msi-tu102-guarded/source-overlay/`（19 文件）逐文件 diff 其声明基线 `3bb069b`（CRLF 差异除外）；PR #49（`fix/tu102-1e07-c-compatible`，base `a99fe4b`）完整 diff；nlzy/turing-unlock（Linux TU104 成功链）源码通读。配套成败矩阵见 [tu10x-booter-0x91-matrix.md](../tu10x-booter-0x91-matrix.md)。

## B0. 决定性交集差分：FWSEC 完成判据与 staging 释放时机

| 实现 | FWSEC 完成判据 | FWSEC staging 释放时机 | 现场结果 |
|---|---|---|---|
| **main GA10x/Ada**（`fwsec_ignite`，tx_fwsec.rs:633） | WPR2 窗口校验 + **`poll_us(GSP+0x100, HALT, 5s)`，`r?` 失败即中止** + 读 scratch0e（`scratch>>16==0`，tx_fwsec.rs:842-845） | HALT 与结果校验之后 | 全绿（Ada/Ampere 场验证） |
| **main tu10x**（`fwsec_ignite_tu10x`，tx_fwsec.rs:909） | **v2.1.8 起默认（与 GA 同形+更高门控）**：精确 WPR2 lo/hi + GSP HALT 最长 10s + mailbox0/1 回读 + scratch0e `frts_err==0` 才继续（tx_fwsec.rs:1180-1239；scratch 读取 :1211-1222）；**旧行为（仅 WPR2 lo 匹配 + hi≠0，实测 0–3ms 即中，从不读 FWSEC 结果）仅由 `\tx-no-gsp-halt-gate.txt` 消融恢复（tx_fwsec.rs:1184-1191）** | 默认在 HALT/结果校验通过后释放（旧路径：WPR2 一中立即 `dma.release` 10 页）；硬核四例当年 0x91，v2.1.8 后 #62 已转绿 |
| nlzy/turing-unlock（Linux，TU104 1e84 成功） | `poll(GSP+0x100, HALT, 5s)` + scratch0e hi16=0 + FRTS lo 精确匹配（unlock.c:346-364） | **模块退出才 `dma_free_coherent`**（unlock.c:925-927） | 成功 |
| PR #49（#17 同卡成功） | 精确 WPR2(lo+hi) + **GSP HALT 5s**，文档明言"避免把 WPR2 刚出现当作固件完成或**提前复用缓冲区**" | 成功/双 HALT 后 | 成功（+51%） |
| travis guarded（MSI TU102 成功） | `wait_fwsec`：**GSP stopped + WPR2 精确 lo==frts>>8 且 hi==(frts+0xe0000)>>8**，双条件缺一不可（guard/src/lib.rs:471-495） | stopped 后 | 成功 |

**结论**：三个成功实现（含 main 自己已验证的 Ada 路径形态）全部要求 FWSEC 后 GSP 进入 HALT 再继续；main 的 tu10x 路径是唯一例外（2026-10-31 发现时；v2.1.8 起 main tu10x 已对齐，见 B0 表）。这是三方交集里唯一的强机制性差分，候选子机制：

- **(a) 页复用竞态（窗口已收窄）**：WPR2 一中即 free FWSEC staging（`fw.image_size`≈40KB/10 页，**非** radix 的 28MiB 块——早先记录有误，2026-10-31 更正）；后续 meta/stock/boot/booter 五次分配在确定性 EFI 分配器下可能复用这 10 页。窗口真实但窄。
- **(b) 提前点火 SEC2（主轴）**：GSP 侧 FWSEC 未收尾（WPR2/MMU 锁/安全世界状态仍在编程）且 **FWSEC 结果寄存器当时从未被读**（见 B0.1——内核在停机后必查 mailbox/scratch0e；现默认已读，tx_fwsec.rs:1211-1222）时 booter 已点火——NS 桩能跑（明文、无依赖），安全段/验证阶段对账失败 → 0x91；
- (a)+(b) 都以固件收尾时长 vs 主机准备时长为变量 → **同机确定性、跨机分裂**（与全部现场形态吻合，含 #14 的 v0.2.0→v2.1.1 翻转：分配区域改变→复用模式改变）。

### B0.1 内核端复核（open-gpu-kernel-modules 610.43.03，2026-10-31）

一手源码逐行核对，**内核中不存在任何"不等 GSP 停机就继续"的路径**：

- `kgspExecuteHsFalcon_TU102`（`kernel_gsp_falcon_tu102.c:382-437`）：`prepare(WITH_LOADER/DIRECT)` → 写 mailbox → `kflcnStartCpu_HAL` → **`kflcnWaitForHalt_HAL(GPU_TIMEOUT_DEFAULT)`** → 回读 mailbox。注释原文顺序即"Start CPU now / Wait for completion"。
- `kgspExecuteFwsec_TU102`（`kernel_gsp_frts_tu102.c:463-533`）：在 HALT 之后依次校验 **`scratch0e[31:16] FRTS_ERR_CODE==0`**（`NV_VBIOS_FWSECLIC_SCRATCH_INDEX_0E`）、**WPR2_HI≠0**、**WPR2_LO==frtsOffset>>ALIGNMENT（精确）**——错误即 `NV_ERR_GENERIC` 拒绝。**（2026-10-31 快照：当时 main tu10x 从未读 scratch0e；现默认已在 tx_fwsec.rs:1211-1222 读取并门控 `frts_err==0`，见 B0 表）**。
- `kern_gpu_tu102.c:424-432` `gpuWaitForGfwBootComplete_TU102`：注释原文"**we want to check that FWSEC has lowered its PLM first. If not then obviously it has not completed**"——NVIDIA 自己把"PLM 未降=FWSEC 显然没完成"写成了显式判据；超时预算 50ms 启动+2s 完成。
- `kgspExecuteCoreResume_TU102`（同 falcon 文件 444-489 行）：SEC2 侧同样纪律——START → `gpuTimeoutCondWait(BSI_14 handoff DONE)` → **查 SEC2 mailbox0==0**。
- nlzy/turing-unlock `unlock.c:346-364`：`poll(GSP+0x100, HALT, 5s)` + scratch0e hi16==0 + WPR2 lo 精确——内核形状的逐行移植；全部 staging `dma_alloc_coherent` 挂在 `w->` 上直到模块退出（`unlock.c:912-929`）才释放。

→ 该形状自 v2.1.8 转正为 tu10x 默认：精确 WPR2 lo/hi + HALT（10s）+ **scratch0e FRTS 错误码门控** + mailbox0/1 回读（tx_fwsec.rs:1180-1239）；历史 marker `\tx-fwsec-gsp-halt.txt` 已退役（2026-11-25），旧行为仅由 `\tx-no-gsp-halt-gate.txt` 恢复（tx_fwsec.rs:1184-1191）。

## B1. travis overlay vs base `3bb069b`（guard 之外的全部行为差分）

tx.rs +78/-29、tx_fwsec.rs +32/-2、pci.rs +17、main.rs +29/-2、chainload.rs +21/-2、keywait.rs +4、Cargo.toml +4。`tx_booter.rs`/`tx_portal.rs` **不在 overlay 内**——booter 点火代码就是基线原版（当时由 marker `\tx-sec2-c-load.txt` 驱动；该 marker 与 `booter_fire_direct_c` 函数已于 2026-11-25 退役删除，默认 fire 是唯一路径）。

| # | 差分 | 内容 | 判定 |
|---|---|---|---|
| T1 | **FWSEC 完成判据**（tx_fwsec.rs） | `wait_fwsec`：GSP stopped + WPR2 精确 lo/hi；stopped 前不释放 DMA | **头号嫌疑（见 B0）** |
| T2 | **跳过 `pm_preflight`**（tx.rs） | guarded 下不执行：少一次 PMCSR 读+force-D0 写。冷启动 D0 时 force-D0 写多为 no-op | 弱嫌疑（一个配置写） |
| T3 | ~~跳过 `BridgeMaster::enable`~~（tx.rs/pci.rs） | 不写上游桥 BME | **无效轴，已撤销（2026-10-31 维护者裁定）**：PR #5/issue #1 早已闭环——上游桥 BME 未开=设备 DMA Master Abort=booter 0x89 族，该写是场验证的必要修复。travis 跳过它无害只因他的桥 BME 本就置位（enable 只在 bit 为 0 处写）→ 这个"差分"要么 no-op（不构成差分）要么删必要修复（只会引入 0x89），无论哪种都不能判别 0x91。当前实现无条件使能上游桥 BME（tx.rs:1383-1391） |
| T4 | **FWSEC 镜像改用宿主侧钉死副本**（tx_fwsec.rs） | 不在运行时经 BAR0 读 1MiB PROM；用 hash 钉死的 host blob + 预解析字段 | 中弱嫌疑（少 1MiB BAR0 PROM 读） |
| T5 | `post_flr=false` 进 claim_guards | 冷启动（WPR2=0）时与 tu10x 无条件接受等价 | 等价 |
| T6 | layout 身份断言（fb==22GiB && LMR==0x2c9） | 只读检查 | 无行为差 |
| T7 | 结尾 guard/释放校验、reconnect 跳过、no-ss 禁用、read32 改 try 读取 | 全部在成功点之后或纯读 | 无前置行为差 |
| T8 | `dma_alloc` 恒走 `dma_alloc_high`（无 PciIo 降级） | 与 main 的 tu10x 默认（高staging 开）等价 | 等价 |

**→ travis 成功相对 main marker-A 轮的最小必要差集 = {T1, T2, T4}（T3 已撤销），其中 T1 独占机制性重量。**

## B2. PR #49（TU102-C-FIX1）相对 main 的差分

在 T1 之外另有（多变量打包、未消融，作者明示不声称唯一根因）：

| # | 差分 | 内容 |
|---|---|---|
| P1 | Reserved-memtype 高位分槽 staging | `dma_alloc_tu102_compat`：`AllocateAddress`+`MemoryType::RESERVED`，`0x110000000` 起 +16MiB×12 槽，不降级 |
| P2 | 全零 dummy RM | fwimage 用全零 `0x1bfadc8` 镜像替代真实 GSP-RM |
| P3 | bootBin/gspFw 指向 VRAM | meta `gspFw=0x57e1f0000`、`bootBin=0x57fdfa000` |
| P4 | PTIMER seed + host-probe | fix1 配置含（travis 证明非必要） |
| P5 | 身份/PROM/资产钉死 + 一次性授权 | preflight |
| P6 | DMA 全程持有，双 HALT 后才释放 | 与 T1 同族 |

**travis（T1/T2/T4，T3 已撤销，无 P1-P5）与 PR #49（P1-P6+T1）都能成功 → 公共子集 {T1, T2, T4}；其中 T1 是唯一带明确机制的成员。**

## B3. nlzy/turing-unlock（Linux TU104 成功）对照

- FWSEC：`flcn_reset` → FBIF CTL bit7 + DMACTL=0 + TRANSCFG idx4=phys → BL 装载 → START → **poll HALT 5s** → scratch/FRTS 校验（与 main Ada 路径同构，与 main tu10x 路径不同）。
- staging：全部 `dma_alloc_coherent` 存入 `w->`，**模块退出才统一释放**——不存在"FWSEC 后早释放"。
- 另证：其 meta=`0x34c11000`（sub-4GB sysmem）成功——sub-4GB 读锁并非全机器成立（对照 #16）。

## B4. 消融 marker 优先级（2026-10-31 清单；2026-12-17 退役/落地复核）

1. **~~`\tx-fwsec-gsp-halt.txt`~~ — 已转正并退役（2026-11-25）**。tu10x FWSEC 完成判据现默认即：WPR2 精确 lo/hi（hi==frts+0xe0000）+ GSP CPUCTL HALT（10s 预算）+ mailbox0/1 + scratch0e `frts_err==0`；HALT/结果校验前不释放 staging、不进入 booter 阶段（tx_fwsec.rs:1180-1239）。#62 已转绿，根因闭环；旧行为仅由 `\tx-no-gsp-halt-gate.txt` 消融恢复（tx_fwsec.rs:1184-1191）。
2. **~~`\tx-fwsec-hold-dma.txt`~~ — 已退役（2026-11-25）**。页复用轴已由 #14-vs-ProxVZ 相同布局一成一败排除，marker 与探测一并移除；无可用的页复用分解旋钮。
3. **`\tx-no-pm-preflight.txt`** —— 仍在（tx.rs:1099）：跳过 pm_preflight（T2）。
4. ~~`\tx-no-bridge-master.txt`~~ —— **已撤销（2026-10-31 维护者裁定）**：BridgeMaster 写是 PR #5/issue #1 场验证的必要修复（上游桥 BME 未开=booter 0x89 族）；跳过要么 no-op（桥本就置位）要么重新引入 0x89，不构成 0x91 判别轴。诊断件二进制保持不变（SHA `ae14421d…` 本轮内稳定），marker 不再被协议推荐。当前实现无条件使能上游桥 BME（tx.rs:1383-1391）。
5. **~~`\tx-fwsec-preparsed.txt`~~ — 无探测/未落地**（不存在于当前二进制，盘上无效果）：原拟跳过运行时 PROM 读（T4；仅诊断）。
6. （#1 已转绿后的收敛验证）PR #49 独有项 P1/P2/P3 单独复刻的必要性检验——预期全部"非必要"。

## 对 #14 历史翻转的覆盖

v0.2.0（PciIo 任意页）→ v2.1.1（伪高位=cap 下最高空闲段）改变了 FWSEC staging 与后续 radix 分配的**页布局关系**；在页复用竞态假设 (a) 下，同 meta 地址 `0x42b66000` 一次碰撞一次不碰撞完全成立。#14 复跑 v0.2.0 复现 0x91 = 确定性页布局的体现。（不作为独立证据，仅记录假设覆盖面。）
