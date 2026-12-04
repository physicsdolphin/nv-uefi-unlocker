# D#297 rc10 判别轮 D1–D4（2026-12-03）——归档与核验

来源：报告者 li1-im 在 D#297 comment 8 下的嵌套回复（2026-12-03T14:33:50Z），
附件 `d1-d4-logs-2026-12-03.zip`（本目录原样保存）。构建钉 rc10
（diag `75b50129…47b4` / TX `9bbb000c…3931`，banner 自报 built 2026-11-28 03:21:59 / 03:22:01）。

## 一、逐轮核验（判据行 + 末行，全部对日志原文）

| 轮 | 构建 | 事务 | EARLY | settle | 结果 | 核验 |
|---|---|---|---|---|---|---|
| D1 | rc10 diag | 零写 disconnect_only | **跳过** | 跑 | 挂 | `EARLY: … SKIPPED` 在（:18）；`INPUT-SETTLE: settle done` 在（:21）；末行 `CHAIN: reconnect pass over 36 PciIo handles`（:289 附近，EOF） |
| D2 | rc10 diag | 零写 disconnect_only | 跑（8.6s） | **跳过** | 挂 | `EARLY: reconnect pass done` 在（:21）；`INPUT-SETTLE: … SKIPPED` 在（:22）；末行同上 |
| **D3** | rc10 **TX** | **完整事务** | **跳过** | **跳过** | **挂** | 两行 SKIPPED 均在（:19/:20）；`TX BUILD` banner（:8）；`CANARY-SET`（:538）；`FINAL … bridge BME restored`（:567）；`HANDOFF-OUT … ss0=0x88888888 … canary=intact`（:569）；末行 `CHAIN: reconnect pass over 36`（EOF） |
| D3b | rc10 TX | 完整事务 | **跳过** | 跑 | 挂 | `EARLY: … SKIPPED`（:19）+ `INPUT-SETTLE: settle done`（:22）；其余同 D3 |
| D4 | rc10 diag | 零写 disconnect_only | 跳过 | 跳过 | 报告者称**活** | **zip 内无此日志**——唯一活轮缺证，待补 |

## 二、两处更正

1. **报告者归一表把 D3 记成"settle 跑"，与日志不符。** D3 日志第 19/20 行两条 SKIPPED 都在，
   即 **TX + 两个术前动作全关 = 仍挂**。这是本轮最有判别力的一格，按日志记账，不按表记账。
2. **D4 日志缺失。** "两个都跳过零写能过"目前是叙述、不是证据。补档后该格才成立。

## 三、R4b（canary 证伪）是无效轮——混淆变量

R4 / R4b / R5 三份日志第 19–25 行均为 **EARLY 跑完（8.7–9.2s）+ INPUT-SETTLE 跑完**。
D1/D2 证明这两个动作**任一单独**就足以楔死零写臂；R4b 带着两者跑，
挂死是注定的，与 canary 有无无关。**canary 从未被真正判别**，
"canary 出局"这条要从账本上撤回（另见 §四：它也不是原始病因）。

## 四、回归窗口定错：真正的边界是 v2.1.5 → v2.1.10

按 tag 扫特征引入点（`git grep` 逐 tag）：

| 特征 | 2.1.5 | 2.1.6 | 2.1.8 | 2.1.9 | **2.1.10** | 2.1.11 | rc7 | rc10 | 2.2.0 |
|---|---|---|---|---|---|---|---|---|---|
| EARLY 递归重连 | · | · | · | · | **·** | Y | Y | Y | Y |
| canary 武装 | · | · | · | · | **·** | Y | Y | Y | Y |
| INPUT-SETTLE | · | · | · | · | **·** | · | Y | Y | Y |
| native-GOP / restore_vga | · | · | · | · | **Y** | Y | Y | Y | Y |
| tx_prep（确认前预采样） | · | · | · | · | **Y** | Y | Y | Y | Y |
| CHAIN-BOOT / BootOrder 消费 | · | · | · | · | **Y** | Y | Y | Y | Y |
| 预载 | · | · | · | **Y（默认开）** | Y（默认开） | opt-in | opt-in | opt-in | opt-in |
| 资产缓存释放 / console mute / POST-GOP / CHAIN-MEMMAP | · | · | · | · | · | Y | Y | Y | Y |

#198 九格矩阵第 1 格 = **v2.1.10 → logo 硬挂死**；v2.1.5 → 活。
→ **EARLY / INPUT-SETTLE / canary 都不可能是这一族的原始病因**（v2.1.10 三者皆无）。
rc10 的 D1–D4 是在错误的窗口里做判别；它们证明的是
**rc 期新增的两个术前动作在 USB4 机型上是额外的独立毒源**，不是家族病因。

## 五、挂点定位更正：不是"第一个非 NVIDIA 句柄 connect"

CHAIN pass 循环里 skip 行只在 `is_nvidia_display` 返回 true 之后才打
（`loader/src/chainload.rs`，v2.1.5 与 v2.2.0 逻辑逐字相同）。
而 `handles[0]` 就是 NVIDIA 显卡：同一 boot 的 EARLY pass
header→第一个 skip 仅 41ms（R1f :18–19，≈一条日志开销），v2.1.5 活轮同样以两行 skip 开头。

所以 header 之后唯一执行的代码是 `is_nvidia_display(handles[0])`
= GetProtocol 开 PciIo + `config_read_u16(0x00)` + `config_read_u32(0x08)`。楔子只能是：

- **c-A**：对 GPU 自己的 config 读永不返回；或
- **c-B**：读回 0xffff → 判定 **fail-open** → 对 GPU 做 `connect_controller(recursive=TRUE)`，
  正好撞上这个 skip 本来要防的 AMI pathless GOP splitter 复位 hazard。

**现有日志无法区分 c-A/c-B**（header 与第一个分类结果之间零日志）。需要 instrumented build。

## 六、跨机型挂点（同族、不同 site）

| 机器 | 构建 | 挂点 |
|---|---|---|
| D#297 ThinkPad 21RU + USB4 eGPU | rc9/rc10 | CHAIN pass 内 GPU 分类读（LoadImage 之前） |
| #242 Legion Pro 7 16IRX9H | rc5 | `StartImage enter` 之后（TX 与零写 agitate 皆是） |
| #239 Thinkbook 16 Pro G5 | rc5 | `StartImage enter` 之后，EBS 扇出尾段（黄无绿） |
| #198 HP OMEN 16-wf0 | rc8 | `StartImage enter` 之后 |
| #198 Legion Y9000P IRX8H | 2.1.10 / 2.1.11-diag2 | 联想 logo（FWBM/bootmgr） |

→ 不是某个调用的 bug，是**被毒化的状态：谁先碰它谁死**。

两条跨族排除：

- **雷电非必要**：OMEN 无 TB/USB4（`USB4: no USB4 devnodes enumerated`，BIOS 无雷电开关）照样挂。
  #239 的"关雷电"与 ACPI `_PR0/TG0N` 模型是机型特异，不是家族病因。
- **restore_vga 全族 no-op**：#239/#242/#278 八份日志全是 `raw=0x300 / VGA subset 0x0`，
  D#297 是 `raw=0x0` → `chain-2 cannot engage`，直接 return。排除。

另：EXCLUSIVE claim、`disconnect_controller(pci_handle, None, None)`、BridgeMaster enable 逻辑
在 v2.1.5 / v2.1.10 / v2.2.0 上逐字相同；默认路径无新 event/timer/protocol 安装/TPL 变更
（只有 ebswatch，无 marker 时 early-return）。

## 七、下一步：用已发布旧 tag 二分（零新构建）

v2.1.9 与 v2.1.10 **都带默认开的预载**，所以这一对能把预载作为混淆变量消掉，
干净隔离 v2.1.9→v2.1.10 的差集（7 文件 / +1710 −58 行：新增 gop_native.rs +520、
chainload.rs +865、tx_detach.rs +97、pci.rs +100、main.rs +54、tx.rs +67、logging.rs +7）。

| tag | BOOTX64.EFI SHA-256 |
|---|---|
| v2.1.5 | `9c615a3f5f16dfbe4800a5c46251cdb20f2886bbb4bec70fecab3400a3c2f7c9` |
| v2.1.6 | `aa0c11485c152a6dc7b76a0f300e51e19e2942d22e5716ae6a79d0fe0a3612d7` |
| v2.1.8 | `f9f3665ca868c59fae9b54c55b399beed96feb38c0eb6e55e777278064ca9838` |
| v2.1.9 | `fc1f70ac72f239a2088f90e5793a4dfc100a1a9e191fc4f9c9226f3652e702bd` |
| v2.1.10 | `fd8cc71648e45337c57ebaa652ac14fc92efb8335c283aef67736796b77ce755` |
| v2.1.11 | `70e48db88d20e9027a44b311336385701ca59d50f55fd84585e7fd751d360646` |

协议：2.2.0 maker + 资产不变，只换 BOOTX64.EFI（#242 已实证该跨版本组合可用）；
整份 tx.ini 移走（旧 tag 不认），只留 `i_know_what_i_am_doing.txt`；
RTD3 抑制保持、雷电保持开、eGPU 在位、U 盘端口/坞/BIOS 不动；
每轮完全断电冷启动、只改一处、挂死拍照拔电。

判据行：banner 版本串必须等于该 tag；`CHAIN: reconnect pass over N` 在；
**并记录其后两行 `reconnect skipped on NVIDIA display` 是否出现**——这是切开 c-A/c-B 的新判别位。

## 八、旧 tag 的两个读数陷阱（给社区轮次的协议注记）

1. **v2.1.5–v2.1.11 没有 `CHAIN-BOUNDARY` 行**（rc5 才引入）。这些 tag 上
   `CHAIN: LoadImage (FromDevicePath)` 是**活轮与挂轮共同的末行**——
   判决只能来自"系统是否真的起来"，不能来自日志尾部。
2. **v2.1.10 上裸 `\no-reconnect.txt` 是死 marker（ad102 路径）。**
   `tx.rs:1362-1369` 的 reconnect 决策只消费 `\tu10x-no-reconnect.txt`（Turing 专用）
   与 `\tx-reconnect-legacy.txt`；`\no-reconnect.txt` 只在 `tx_detach.rs:382`
   的 `reconnect_all` 内部被读，而 ad102 默认走 `gop_native::recover`，根本到不了那里。
   要"零重连"必须**两个 marker 同时给**：`\tx-reconnect-legacy.txt` + `\no-reconnect.txt`
   （判据：`legacy reconnect path` + `RECONNECT: skipped`，且全程无 `NATIVE-GOP:` 段）。
   与 #198 第 5 格同款组合。这是 R5 死 marker 教训的同型复发，已在 #242 回复里写明。

## 九、#242 机型与 D#297 的挂点差异（同族不同 site）

#242（Legion Pro 7 16IRX9H / 27e0 / N2CN27WW，Nvidia-only）rc5 归档日志显示：

- native-GOP 重建**真的执行**（`LoadImage ok` → `GOP driver started` → `binding Start=SUCCESS`
  → `verified GOP child (2560x1600)` → `console rebind failed NOT_FOUND`），
  与 D#297 的 `rebuild skipped - no GOP child` 相反；
- CHAIN reconnect pass **完整跑完**（`over 35` → 一行 NVIDIA skip → `pass done`）；
- 末行 `CHAIN-BOUNDARY: StartImage enter` → 挂。楔子落在** OS loader 内部**，控制权已交出去。

→ 该机型上"重建"是真实 actor，可作单变量 cuts；D#297 上不是。