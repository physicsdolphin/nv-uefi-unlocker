# TU11x d27 / release 实验载荷清单（2026-12-10）

全部载荷 64000 B（loader 只校验尺寸，不校验哈希），sim 全部干净 halt @0x7EC6。
把选中的文件复制到 U 盘根目录并**改名为 `v67-tu11x-four-plm.bin`**。

- 写链 release（W*）：走 `--gate four` 的 0x1C000 service triplet，把 `0x8E18`/`0x8E14`/`0x8E08`
  当普通写目标；终端是 four 车道自带的 `0x1F89 -> 0x7E9A` park exit。
  这条路线若成立，说明 service 写能到达 SEC2 DMEM，且不需要 D27 gadget。
- D27 release（D*）：走 `0xD27` 的 `0xD100/0xD200` PRI 间接口（确定写 DMEM），
  第一笔固定写 0，第二笔的值 = 帧里的 r2（`0x8E08` 槽）。
- 所有载荷的入口都是场证 **$r3 布局**（r3@0xF938=0x6140、V1@0xF940、A1@0xF944）。

## 载荷表

| ID | 文件 | sha256 前缀 | 写集（除 PLM/WPR2_HI 外） | 终端 | sim | 目的 |
|---|---|---|---|---|---|---|
| C0 | `C0-c79208ac.bin` | `c79208ac` | —（PLM+WPR2_HI） | fill-sled park | halt 1056 | 历史基线：开火 + halt + 缺 release → 预期 Code 43 |
| C1 | `C1-four-park-2w.bin` | `e14f6b87` | —（PLM+WPR2_HI） | four park | halt 759 | **入口控制**：$r3 布局应同 C0 开火 |
| C2 | `C2-ss-stock-completion.bin` | `e33c2c23` | —（PLM+WPR2_HI） | `0x7E62` stock 完成段（D66 读 token → CCB → exit） | halt 6638 | **stock release 对照**：与 C1 同写集，终端换回 stock 完成段；token 由 `0x8E04` 读出，不猜 |
| W1 | `W1-four-release-tu102.bin` | `a1f8bca6` | `0x8E18=0`, `0x8E08=0xC2` | four park | halt 1139 | 写链 release，TU102 值 |
| W2 | `W2-four-release-stock.bin` | `6fb46146` | `0x8E18=1`, `0x8E08=1` | four park | halt 1139 | **写链首选**：TU116 stock 端点值 |
| W3 | `W3-four-release-14-0.bin` | `1ba24b86` | `0x8E14=0`, `0x8E08=1` | four park | halt 1139 | stock 终态 `0x8E14=0` |
| W4 | `W4-four-release-0-1.bin` | `ce30c914` | `0x8E18=0`, `0x8E08=1` | four park | halt 1139 | 折中：清 `0x8E18` + stock release 值 |
| W5 | `W5-four-release-14-1.bin` | `f48123fd` | `0x8E14=1`, `0x8E08=1` | four park | halt 1139 | stock 状态 `0x8E14=1` |
| D1 | `D1-two-d27-v1.bin` | `9c7c8c64` | D27：`0x8E18=0`, `0x8E08=1` | D27→0x1CDD→exit | halt 667 | **D27 首选**：stock release 值 |
| D2 | `D2-two-d27-vc2.bin` | `a09fd699` | D27：`0x8E18=0`, `0x8E08=0xC2` | D27→0x1CDD→exit | halt 667 | TU102 值对照（0.3.3 基线） |
| D3 | `D3-two-d27-14-v1.bin` | `2b417d1e` | D27：`0x8E14=0`, `0x8E08=1` | D27→0x1CDD→exit | halt 667 | `0x8E14` 槽 + stock 值 |
| D4 | `D4-two-d27-08-v1.bin` | `484ade97` | D27：`0x8E08=0` 然后 `=1` | D27→0x1CDD→exit | halt 667 | 同槽 0→1 |
| D5 | `D5-two-d27-v0.bin` | `0eabe5b9` | D27：`0x8E18=0`, `0x8E08=0` | D27→0x1CDD→exit | halt 667 | 双清空 |
| D6 | `D6-four-d27-v1.bin` | `9e75d66f` | 四写集（+SS0/SS1）+ D27 `0x8E08=1` | D27→0x1CDD→exit | halt 1047 | 四写解锁态 + release |
| D7 | `D7-two-d27-v1-nopub.bin` | `647e50e8` | D27：`0x8E18=0`, `0x8E08=1` | D27→exit（无 0x1CDD） | halt 630 | 排除 mbox0=0 发布的干扰 |
| I1 | `I1-plm-d27-v1.bin` | `9449acb5` | 仅 PLM + D27 `0x8E08=1` | D27→0x1CDD→exit | halt 477 | 隔离 PLM（无 WPR2_HI） |
| I2 | `I2-wpr2-d27-v1.bin` | `99445c68` | 仅 WPR2_HI + D27 `0x8E08=1` | D27→0x1CDD→exit | halt 477 | 隔离 WPR2_HI（无 PLM） |

完整 sha256 见 `SHA256SUMS.txt`；逐载荷 sim 明细见 `work/sim-summary.tsv`。

## 关键预期

- **C1**：`mbox0` 应为 0（不是 0x47），定位到 `BOOTER-FAIL-WITNESS(ss)` 时
  `plm=0xffffffff`、`wpr2_hi=0x0`；驱动预期 Code 43（没有 release）。这证明 $r3 入口
  在你的卡上开火。
- **W2/W5/W3/W1/W4**：如果写链 release 成立，驱动应接受（无 Code 43）；
  如果全部 Code 43，且 C1 的 PLM 写落地，说明 service 写没有到达 DMEM 或值/序列不对，
  转 D* 路线。
- **D1/D2**：D27 的 `0xD100/0xD200` 口确定写 DMEM；若两者都 Code 43，说明
  release 不是两笔 submit 能完成的（需要 `0x8E14=1`/`0x8E18=1` 或 servicer），
  转 D3/D5/D6/D7。
- **D7**：若 D1 被拒但 D7 被接受，说明 `0x1CDD` 的 mbox0=0 发布干扰了驱动/交棒。
- **I1/I2**：只在前面都 Code 43 时用来判断解锁态本身是否与 release 交互。

## 2026-12-10 回卷（C1/W2/D1/D2 之后）

- **C1/W2**（legacy）：halt、PLM=`0xffffffff`、驱动 Code 43（转圈→黑屏 ~1 min）。
  写链 service 写与 C1 无可观察差异 → 0x1C000 triplet 没有把 release 送到驱动可见状态。
- **D1/D2**（legacy）：halt、PLM=`0xffffffff`、mbox0=0，但驱动 init **内核死锁**
  （Caps Lock 无响应）。D2 的“GSP”轮因驱动过旧未真正启用 GSP，不算 GSP 数据点。
- **假手术对照**：正常进系统 → 死锁不是 EFI 手术/交棒本身。
- **反汇编结论**（TU116_sec_plain，`work/tu116-sec.lst`）：`0xD27` 是 `0xCCB` CCB 的
  后半段；stock 路径先用 D66 读 `0x8E04` 得 token T、写进 slot `0x8E18` 并读回校验，
  CCB 再读 slot 核对后写 0 到 `0x8E18`、写 **T** 到 `0x8E08`。D* 从 `0xD27` 进入，
  跳过读/校验，`0x8E08` 的值是猜的（D1=1 来自 interp seed，D2=0xC2 来自 TU102）。
  → **D* 不是常量扫描**；错 token / 对未 acquire 的 slot 直接 release 可解释内核死锁。
  **在拿到真实 T 之前停跑 D3–D7。**
- **下一步顺序**：驱动更新 → 确认 GSP 真启用 → 冷启动 **C1**（补 open×GSP 格）→
  仍 Code 43 再跑 **C2**（stock 完成段；TU117 上失败形态是 5 s 不 halt → loader
  ETimeout 原厂交棒，安全）。零风险取数：正常启动后 `ssdiag --read-offset
  0x8e00-0x8e20`，看 `0x8E04`/`0x8E08`/`0x8E18` 是否 host 可读（候选 T；
  若 PRI id 与 BAR0 不同窗口则读数为旁证而非定论）。**实测：`0x8E00-0x8E20` 全
  `0xBADF1002`（未解码，PRI/ACR 不在 host BAR0）→ host 读不到 T；`0x8E100` 块
  正常（STATUS0=1、0x8E10C=0x16480000、0x8E130=0x00606060、PLM0 仍 `0xffffff8f`）。
  T 只能由 D66 自己读（C2）。**

## 不放入本包的变体（下一轮再评估）

- **双 D27 序列**（`0x8E18=0/0x8E08=1` 然后 `0x8E14=0/0x8E08=1`）：需要重排终端帧，
  先用 W3/D3 看 `0x8E14` 是否必要。
- **`0x8E04` 表头预种 + stock 完成块 `0x7E62`**：完成块的 `0x800000f1` 读型 service
  在 pre-driver 窗口饥饿，单载荷无法绕过；如果 W2 证明 service 写能到 DMEM，
  下一轮可做“先种表头再进完成块”的两阶段实验。
