# 消融矩阵 v3 — 执行步骤（2026-11-28）

> 目的：按维护者的 v3 矩阵跑 R1 → R1f → R3 → R4，把 HC-1（rc9 TX 路径）和 HC-2（零写臂）收口。
> 本文档是离线步骤，上下文丢了也能照着做。

---

## 0. 通用纪律（每轮都适用）

- **构建 sha 钉死**：
  - diag：`2d625f86…d024`（banner 自报 `2.1.12-rc9` + BUILD_TS 2026-11-28）
  - TX：`7befc544…1e78`
- **每轮只改一处**；U 盘端口 / 坞 / BIOS 不动；**完全断电冷启动**；挂死拍照、拔电。
- **每轮判据行（日志缺 = 轮作废）**：
  - R1 / R1f：`CHAIN: reconnect pass` 在；`exit-fw arm present` **不在**
  - R3：`exit-fw arm present` 在；`gBS wrapped` **不在**
  - R4：`TX BUILD banner` 在 + `SELECTOR RESULT: transaction complete` 在
- **每轮收尾**：`E:\loader.log` + `E:\ebs-watch.log`（如有）复制到 `C:\Users\zyfdx\Downloads\`，文件名带轮次。

---

## 1. R1 — 最小态 × 直链载（先跑这个）

**目的**：`disconnect_only` 的零写手术 + **loader 自己的直链载**（`reconnect pass` 跳过 NVIDIA display，与 FWBM 全量 connect 不同）——看直链载能不能真的躲开楔子。

**配置**：
- 加载器：rc9 diag（`2d625f86…d024`）
- `E:\tx.ini`（只一行）：
  ```
  agitate_stage = disconnect_only
  ```
- 标记：**只留** `i_know_what_i_am_doing.txt`（**不要** `tx-ebs-watch.txt` / `tx-exit-fw.txt`）
- 启动：`{bootmgr}` → rEFInd 第一

**操作**：
1. 重启 → rEFInd（3 秒菜单）→ 选 `Unlock GPU + Windows`；
2. 5 秒自动跑；
3. 观察：进系统（活）还是卡死（挂）。

**判据**：`CHAIN: reconnect pass` 在、`exit-fw arm present` 不在。

**预测（两可）**：
- **活** → 毒性随手术烈度（接 R1f）；
- **挂** → `disconnect` 调用本身或 `Pass 0.5` 等新只读段（R1 首次跑 Pass 0.5）。

**收尾**：复制 `E:\loader.log` → `loader-2026-11-28-R1-disconnect-only-chain.log`。

---

## 2. R1f — 复现 L11（reconnect pass 内部挂点）

**目的**：用当前 build 复现 L11（`reconnect pass` 内部挂点），作为复现锚；若活 → L11 需重看 patch 变量。

**配置**：
- `E:\tx.ini`（只一行）：
  ```
  agitate_stage = full
  ```
- 标记：只留 `i_know_what_i_am_doing.txt`

**判据**：同 R1。

**预测**：挂（复现锚）。

**收尾**：`loader-2026-11-28-R1f-full-chain.log`。

---

## 3. R3 — FWBM × 最小态（无 patch）

**目的**：`disconnect_only` + `exit_fw`（**无** ebs_watch）——FWBM 路径 × 最小态；与 L7（Esc 对照）的差收敛到 `disconnect` 调用本身。

**配置**：
- `E:\tx.ini`（两行）：
  ```
  agitate_stage = disconnect_only
  exit_fw = true
  ```
- 标记：只留 `i_know_what_i_am_doing.txt`（**不要** tx-ebs-watch）

**判据**：`exit-fw arm present` 在、`gBS wrapped` 不在。

**预测（两可）**：
- **挂** → `disconnect` 调用本身楔固件段（patch 出局后的干净版本）；
- **活** → L14–L18 的挂需 patch × 态交互或漂移解释。

**收尾**：`loader-2026-11-28-R3-disconnect-only-exitfw.log`。

---

## 4. R4 — rc9 TX 构建（决定轮，HC-1）

**目的**：验证 rc9 TX 的交棒机制是否和 v2.1.5 一样良性；**canary 头号嫌疑**（#198 第三机数据点）。

**配置**：
- 加载器：**`BOOTX64.EFI.2.1.12-rc9`**（TX 构建，sha `7befc544…1e78`）
- `E:\tx.ini`：**整份移走**（改名 `tx.ini.off`）
- 标记：只留 `i_know_what_i_am_doing.txt`
- RTD3 抑制：保持 `EnableRuntimePowerManagement=0`

**判据**：`TX BUILD banner` 在 + `SELECTOR RESULT: transaction complete` 在。

**预测（不预写“活”）**：
- **活** + `ssdiag 0.8.18` 显示 `UNLOCKED` → **rc9 TX 替代 v2.1.5** 成为此形态推荐构建；
- **挂** → 下一轮加 `\tx-no-canary.txt`（canary 判别）；再挂 → native-GOP（reconnect = off）逐个剥。

**收尾**：`loader-2026-11-28-R4-rc9-tx.log` + ssdiag 输出。

---

## 5. 收尾清单

- 把 4 轮日志 + ssdiag 输出发回，我判读后更新报告（§14 起）。
- 最终交付：
  1. **可用组合**（v2.1.5 + RTD3 抑制 = UNLOCKED，已实测）；
  2. **机理归因**（R1/R1f/R3/R4 的结果）；
  3. 兼容性登记（「USB4 隧道直挂 eGPU」+ 判别三元组 + RTD3 抑制必需）。

---

## 执行记录（2026-11-28）

### R1（disconnect_only + 直链载）— 已跑

- `tx.ini`：`agitate_stage = disconnect_only`；标记只有 `i_know`
- 判据：`CHAIN: reconnect pass` ✅ 在；`exit-fw arm present` ✅ 不在
- 日志：`loader-2026-11-28-R1-disconnect-only-chain.log`
- **结果：挂**——挂在 `CHAIN: reconnect pass` 内部（与 L11 一致）
- 判读：跳过 NVIDIA display 的 connect 没救回来 → 毒性不是“对 eGPU 显示栈的 connect”；收敛到 `disconnect` 调用本身或 `Pass 0.5`

### R1f（full + 直链载）— 已跑

- `tx.ini`：`agitate_stage = full`；标记只有 `i_know`
- 判据：`CHAIN: reconnect pass` ✅ 在；`exit-fw arm present` ✅ 不在
- 日志：`loader-2026-11-28-R1f-full-chain.log`
- **结果：挂**——同样挂在 `CHAIN: reconnect pass` 内部
- 判读：**L11 复现成功**（reconnect pass 内部挂点稳定复现）；“直链载 + 完整手术”与“直链载 + disconnect_only”同样挂 → 挂点不随手术烈度变化
---

## R3（disconnect_only + exit_fw，无 ebs-watch）— 已跑

- 判据：`exit-fw arm present` ✅ 在；`gBS wrapped` ✅ 不在
- 日志：`loader-2026-11-28-R3-disconnect-only-exitfw.log`
- **结果：挂**（固件段）
- 判读：与 L7（Esc，零手术，进系统）之间只剩 `disconnect` 调用本身 → 固件段楔子 = disconnect 调用

## R4（rc9 TX 构建）— 已跑

- 构建：`BOOTX64.EFI.2.1.12-rc9`（TX，sha `7BEFC544…D81E78`）
- 配置：`tx.ini` 移走；标记只有 `i_know`；RTD3 抑制保持
- 判据：`TX BUILD banner` ✅ 在；`SELECTOR RESULT: transaction complete` ✅ 在
- 日志：`loader-2026-11-28-R4-rc9-tx.log`
- **结果：挂**——事务全绿（FLR 恢复、POST-FLR 验证、CANARY-SET、POST-GOP 全对、HANDOFF-OUT feat_plm=0xffffffff canary=intact），但 **`CHAIN: reconnect pass` 内部挂死**
- 判读：rc9 TX（含 canary）与 rc7 同样挂；v2.1.5（无 canary）活 → **canary 头号嫌疑坐实方向**
- 下一轮：加 `\tx-no-canary.txt`（canary 判别）
---

## R4b（rc9 TX + tx-no-canary）— 已跑

- 构建：rc9 TX（`7BEFC544…D81E78`）
- 标记：`i_know` + `tx-no-canary.txt`；`tx.ini` 移走；RTD3 抑制保持
- 判据：`CANARY: \tx-no-canary.txt present - arm skipped` ✅ 在；`SELECTOR RESULT: SS0=0x88888888 SS1=0x8` ✅ 在
- 日志：`loader-2026-11-28-R4b-tx-no-canary.log`
- **结果：挂**——事务全绿（canary 跳过），但 `CHAIN: reconnect pass` 内部挂死
- 判读：**canary 不是楔子**（跳过 canary 仍挂）；v2.1.5 活而 rc9 TX 挂 → 差异在 canary 之外（native-GOP / reconnect / Pass 0.5 等）
- 下一轮：native-GOP（reconnect = off）逐个剥
---

## L3 补档（tx-preload 轮）— 已配置，待跑

- 目的：补 §五 悬案——唯一“手术前挂”的数据点
- 加载器：**rc7 TX**（`8C57DB7C…`）
- 标记：`i_know_what_i_am_doing.txt` + `tx-preload.txt`
- `chain-target.txt`：`\EFI\Microsoft\Boot\bootmgfw.efi`
- 判据：日志里出现 `CHAIN-PRE: LoadImage`（预载在 confirm 之后、事务之前）
- 预测：挂（`CHAIN-PRE: LoadImage` 卡死）
- 日志归档：`loader-2026-12-03-L3-tx-preload.log`

### 启动界面改造（GRUB 菜单：Windows / Unlock GPU）

目标：开机进 **Ubuntu 的 GRUB 菜单**，里面三个选项：
1. **Ubuntu**（正常）
2. **Windows**（`chainload` 到 `\EFI\Microsoft\Boot\bootmgfw.efi`）
3. **Unlock GPU**（`chainload` 到 `\EFI\refind\refind_x64.efi` → rEFInd → `Unlock GPU + Windows`）

可行性：**可以**——GRUB 的 `chainloader` 能加载任意 EFI 程序（rEFInd / bootmgfw 都行）。
实现：在 Ubuntu 里编辑 `/etc/grub.d/40_custom`，加两个 `menuentry`，然后 `sudo update-grub`。
前提：ESP 上的 `\EFI\refind\refind_x64.efi` 和 `\EFI\Microsoft\Boot\bootmgfw.efi` 都在（✓ 都在）。
风险：低（只加菜单项，不动现有 Ubuntu/Windows 引导）；改坏了可以用 Live USB 的 `grub-install` 恢复。
---

## rc10 判别轮（D1–D4，2026-12-03 起）

### rc10 构建（已下载核验）
- **diag**：`75b50129…47b4`（512000 字节，SHA256SUMS 已核）
- TX：`9bbb000c…3931`
- ssdiag **0.8.18**：已下载

### 维护者更正（记入账本）
- **R5 是无效轮**：`tx-reconnect-legacy.txt` 在 rc9 源码里零消费（该 marker 家族 2026-11-25 退役）；我引的两条“判据”是目录列表 + DMA 日志，与重连无关；
- **“重连差异出局”仍成立**，但证据换成：R4b/R1f 的 `native-GOP rebuild skipped - the target had no GOP child`、v2.1.5 的 `ConnectController failed: NOT_FOUND`（两条路径本机从未真正执行）；
- **剩余只读段不是挂点**：CHAIN-MEMMAP/CHAIN-BOOT 每轮都完整跑完才挂；挂点 = `reconnect pass` 之后的第一个非 NVIDIA 句柄 connect；
- **R1 加强**：PRE/POST 清单逐行相同且无 BY_DRIVER（0x10）项 → DisconnectController 是绑定层 no-op；R1 全部动作 = 纯读 + 一次 no-op 调用，然后下一次枚举楔死。

### 剩余变量收敛
v2.1.5（全事务过）vs rc9（no-op 臂都挂）之间，只剩两个 v2.1.5 从未执行的术前动作：
1. **EARLY 递归重连 pass**（v2.1.11 起默认无条件，8.5 秒，34 个非 NVIDIA 句柄全 connect，含 USB4/ASM 桥）；
2. **INPUT-SETTLE ConIn reset**（rc7 起，CONFIRM 前）。

### D1 — EARLY×臂 交互（先跑）
- `tx.ini`：`agitate_stage = disconnect_only`
- 标记：`i_know` + **`tx-no-early-reconnect.txt`**
- 直链载（无 ebs_watch / exit_fw）
- 判据：`EARLY: ... SKIPPED` 在；`CHAIN: reconnect pass` 在
- 预期：活 → EARLY×臂 交互坐实；挂 → 看 D4

### D2 — ConIn reset×臂
- `tx.ini`：`agitate_stage = disconnect_only`
- 标记：`i_know` + `tx-no-input-settle.txt`
- 注意：跳过 settle 后幽灵 Esc 抑制关闭，可能 ABORT（重跑，不是轮废）

### D3（钱轮，D1 活才跑）
- rc10 TX（`9bbb000c…`）+ `tx-no-early-reconnect` + RTD3 抑制
- 活 + ssdiag 0.8.18 UNLOCKED → rc10 TX + EARLY-off + RTD3 = 推荐组合

### D4（D1 挂才跑）
- `disconnect_only` + 两个开关全上 + 直链载
- D1 挂而 D4 活 → INPUT-SETTLE 是协同因子；都挂 → 剩余面只剩“臂×已完成只读段”的推迟引爆（rc11 做臂前状态快照）

### 纪律
构建钉 rc10；完全断电冷启动；每轮只改一处；判据行缺 = 轮作废。
### D1 — 已跑（2026-12-03）

- 判据：`EARLY: \tx-no-early-reconnect.txt present - reconnect pass SKIPPED this boot` ✅ 在
- 结果：**挂**——`CHAIN: reconnect pass over 36 PciIo handles` 之后无下一行
- 判读：**EARLY×臂 交互不成立**（跳过 EARLY 递归重连仍挂）→ 按维护者分支走 **D4**
- 日志：`loader-2026-12-03-D1-no-early-reconnect.log`

### D4 — 已配置（两开关全上）

- `tx.ini`：`agitate_stage = disconnect_only`
- 标记：`i_know` + `tx-no-early-reconnect.txt` + `tx-no-input-settle.txt`
- 直链载（无 ebs_watch / exit_fw）
- 判据：`EARLY: ... SKIPPED` + `INPUT-SETTLE: ... SKIPPED`
- 注意：跳过 settle 后幽灵 Esc 抑制关闭，可能被 Esc 中止（CONFIRM: ABORT）——重跑即可，不是轮废
- 分支：D1 挂而 D4 活 → INPUT-SETTLE 是协同因子；都挂 → 剩余面只剩“臂×已完成只读段”的推迟引爆（rc11 做臂前状态快照）
### D4 — 已跑（2026-12-03）— **活**

- 判据：`EARLY: ... SKIPPED` ✅ + `INPUT-SETTLE: ... SKIPPED` ✅
- 结果：**活**——`CHAIN: LoadImage (FromDevicePath)` → `CHAIN-BOUNDARY: LoadImage ok` → `StartImage enter`
- 判读：**两个开关必须同时跳过**；INPUT-SETTLE 是协同因子
- 日志：`loader-2026-12-03-D4-two-switches.log`

### D3 — 已跑（2026-12-03）— **挂**

- 判据：`EARLY: SKIPPED` ✅ + `INPUT-SETTLE: SKIPPED` ✅ + `TX BUILD banner` ✅ + `SELECTOR RESULT: transaction complete` ✅
- 事务：`HANDOFF-OUT: ss0=0x88888888 ss1=0x8 feat_plm=0xffffffff canary=intact`
- 结果：**挂**——`CHAIN: reconnect pass over 36 PciIo handles` 之后无下一行
- 判读：**TX 事务 + 跳过两开关仍挂** —— D4 活而 D3 挂，差异 = **事务写入本身**（全文消融轮 vs 完整事务）
- 日志：`loader-2026-12-03-D3-rc10-tx-two-switches.log`

### 收敛后的结论
| 轮 | 事务 | 两开关 | 结果 |
|---|---|---|---|
| D4 | 零写 | 跳过 | **活** |
| D3 | 完整事务 | 跳过 | **挂** |
| R1/R1f/R4/R4b/R5 | 各态 | 跑 | 挂 |
→ 楔子 = **事务写入 ×（EARLY 或 settle）的交互**；两开关都跳过时，零写能过、事务挂
→ 可用组合仍是 **v2.1.5 + RTD3 抑制**
### D2 — 已跑（2026-12-03）— **挂**

- 判据：`INPUT-SETTLE: ... SKIPPED` ✅；`EARLY` 为 `reconnect pass over 36 PciIo handles`（**未跳过**）✅
- 结果：**挂**——`CHAIN: reconnect pass` 之后无下一行
- 判读：**单独关 settle 不救**；结合 D1（单独关 EARLY 也挂）与 D4（两个都关 → 活）——**必须两个同时跳过**
### D3b（D3 重跑，严格单变量）— 已跑（2026-12-03）— **挂**

- 配置：rc10 TX + **仅** `tx-no-early-reconnect`（settle 未跳过）+ RTD3 抑制
- 判据：`EARLY: ... SKIPPED` ✅；`INPUT-SETTLE: settle done after 300 ms`（跑了）✅；`TX BUILD banner` ✅；`SELECTOR RESULT: transaction complete` ✅
- 事务：`HANDOFF-OUT: ss0=0x88888888 ss1=0x8 feat_plm=0xffffffff canary=intact`
- 结果：**挂**——`CHAIN: reconnect pass` 之后无下一行
- 判读：之前的 D3 偏差已消除；**TX 事务 × 仅跳过 EARLY = 挂** → 单开关救不了事务路径

### D1–D4 归一表
| 轮 | 事务 | EARLY | settle | 结果 |
|---|---|---|---|---|
| D1 | 零写 | **跳过** | 跑 | 挂 |
| D2 | 零写 | 跑 | **跳过** | 挂 |
| D4 | 零写 | **跳过** | **跳过** | **活** ✅ |
| D3 | TX | **跳过** | 跑 | 挂 |
| D3b | TX | **跳过** | 跑 | 挂（严格单变量复现） |
→ **零写路径：两个都跳过才能活**；**事务路径：即使两个都跳也挂**（D3 双开关版）