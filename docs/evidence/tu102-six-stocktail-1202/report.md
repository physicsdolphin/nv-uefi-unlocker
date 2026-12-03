# TU102 FF38 六写收尾：硅片 witness 定谳 + stock 尾块嫁接（2026-12-02）

> TU106 2070 `1f07` 台架。Round #6：载荷不变（FF38 六写探针 `8838aa8a…`），只换 loader（新增
> BOOTER-FAIL-WITNESS）。结论：**六写在硅片上全部按序落地**（round #6 witness 全中），
> 死亡点唯一 = 收尾级联 `0x6521` 永不 halt；修复 = frame-6 改接 pivot 的 stock 终端。
> Round #7/#8：halt 形状按预期出现，但 Turing 验证路径缺成功路径 WITNESS；Round #9 补
> `WITNESS-TU10X` 后 GREEN：`0x1488=0xc0de0003 0x148c=0xc0de0033` + mbox0=0 + HALT，
> **六写 + stock 尾块在硅片上全证**。

## Round #6（单变量：只换 loader）

载荷：`.tu-bench/v67-tu102-six-r3-ctrl.bin`，sha256 `8838aa8a52269ee52706be6daac86207bd0d6afcd772353007e53371fc9b19d8`，
writes = `0x1488/0x148c` 三对 marker（`c0de0001/0011`、`0002/0022`、`0003/0033`）。

关键日志（全文 `round6-witness.log`）：

| 行 | 读回 |
|---|---|
| BOOTER-DIRECT mbox live sample 0 | `mbox0=0x31 mbox1=0x1`（booter 起跑，非本链写） |
| mid-run sampler | `dma_landed=false sanitized_only=true` |
| 5s HALT 轮询 | `reg=0x840100 mask=0x10` **超时**（不 halt） |
| **BOOTER-FAIL-WITNESS** | **`0x1480=0` `0x1484=0` `0x1488=0xc0de0003` `0x148c=0xc0de0033`** |
| 收尾 | stock-sig 复原 → `ETimeout{false}` → 失败 FLR → BME 复原（干净回卷） |

### 判读

1. **六写按序落地，A/V 槽位图硅片确认**：终值对 `0x1488=0xc0de0003` / `0x148c=0xc0de0033`
   正是第 6 写的 V/A。链严格有序（每个 writer 尾声才 pop 下一帧），终值对命中 ⇒ 前五写
   也全部执行；0x1480/0x1484 = 0 是 ctrl 探针的预期形态（本链不写 canary 寄存器）。
2. **死亡点唯一 = 收尾**：`0x6521` 的 SE/CSB handshake 在 5s 内既无 mailbox publish 也无
   HALT；失败 FLR 会把 scratch 抹掉，WITNESS 抢在 FLR 前读到了写段证据。
3. `dma_landed=false sanitized_only=true` 不构成反证：sanitize 先于 late-DMA 是常态形状，
   witness 已证明写段实际执行。

## 修复：frame-6 → pivot stock 终端（interp 先行）

### 为什么不能整块搬 10w 的 end block

- frame-6 在 DMEM `0xFFC8`，其 `mpopaddret $r3 0x4` 之后 `sp = 0xFFE0`；
- DMEM 顶 = `0x10000`，尾块只剩 **8 字**（`0xFFE0..0xFFFC`）；
- `0x5FF`（pop7+pad+pc）与 `0xD27` 的 `mpopaddret $r5 8`（6 pops+8 pad+pc）都要在
  **`sp+0x20` = `0x10000`** 读 pc —— 恰好越顶 1 字；全图 `mov $sp` 只有 r9(`0x24/0x104`) 与
  r6(`0x64C6/64D4/64DE/64EC`) 两种，六写链退出时 r9=canary、r6=0（实测），都无法把栈搬走。

### 实际嫁接（能放下的最深 stock 链）

- frame-6 pc → `0x1CDD`（stock mailbox 发布器，`I[0x1000] ← r10`；writer body 退出实测 `r10=0`）；
- payload `0xF9E0`（DMEM `0xFFE0`）= `0x7C43` → stock 终端阶梯
  `0x7C43..0x7D34`（poll `0x9100/0x10100` → 清寄存器 → **`exit` @0x7D34 = CPUCTL HALT**）；
- 被跳过的只有 `0xD27` 的 PRI 清理（`0xD200/0xD100` 四笔），loader 的成功见证
  （mbox0=0 + HALT）完整保留。

### 产物

| 项 | 值 |
|---|---|
| 生成 | `falcgen synth --family tu102 --gate six-stocktail --writes …` |
| 文件 | `.tu-bench/v67-tu102-six-stocktail.bin`（+ manifest） |
| sha256 | `5f07c08f3cd7c56d60042078ccfd08f948465086f93608f143117c2b8449b01d` |
| 与 round #6 载荷差异 | **10 字节**，全部在 `0xF9D4..0xF9F1`（`r0` 槽 + pc 槽 + 两个种值）——写段/body/帧阵逐字节相同 |

### interp 证据

`tests/recipes6_probe.rs::synth_six_tu102_stocktail_replays_green`（绿）：

- `fold(io_writes)` = 六写、链序一致；
- 尾部 io 恰 `[(0x1000,0), (0x10100,0x101)]`（mbox0=0 + park marker）；
- 结束 pc 落在 `0x7C43..=0x7D34` 终端阶梯（interp 只 stub I/O 读，握手不完成 → 停在
  阶梯自旋；硅片上同一路径走到 `0x7D34 exit`）；
- `0x7BA6` canary-fail（mbox0=0x47）未触发。

全量：`recipes6_probe` 10/10、`chain_replay` 8/8、goldens/oracle 23+2+4 绿。

## Round #7 实跑（2026-12-02，stocktail 载荷）：halt 形状对了

日志摘录：`round7-stocktail.log`。形态与 round #6 相反：

| 行 | 读回 |
|---|---|
| mbox @sample 0 | `0x31`（booter 起跑，同 #6） |
| @sample 3 | `mbox0=0x0`，**core halted**（不再 5s 自旋） |
| halt 后 | `EXCI=0x00900100`，`EXPC=0x100 EXCAUSE=0x9 (INV_INS)`（日志自注：成功跑也有） |
| POST-BOOT | `FEAT_PLM=0xffffff8f SS0=0x5000 SS1=0x1` |
| POST-BOOT | `tu10x selectors not written ... PLM still locked` |

判读：

1. **halt + mbox0=0 与嫁接的预期形状一致**：stock 终端阶梯 `0x7C43..0x7D34` 正是
   "poll → 清寄存器 → `exit`=HALT"；`0x1CDD` 在 writer 退出态（r10=0）发布 mbox0=0。
2. `selectors not written / PLM still locked` 对**本探针是预期**：FF38 ctrl 载荷只写
   `0x1488/0x148c` marker，不写 PLM/SS；这条判词是为真解锁载荷写的，不能当六写失败的
   证据。
3. 当轮曾把"没有 POST-BOOT WITNESS 行"判为棒上 loader 是树外构建——**这个诊断是错的**
   （根因见 Round #8），round #7 因此既不能定谳也不能证伪。

## Round #8 实跑（2026-12-02，新构建 loader + 同载荷）：形状复现，缺读回是代码缺口

日志：`round8-stocktail.log`（boot 卷 `\loader.log` 全文，sha256 `cffa2dc9…`）。单变量：只换 loader。

| 项 | 证据 |
|---|---|
| loader 构建 | 日志出现 `TX: V67 present ... fnv1a32=…` 行（该行本次构建才有；本轮烧录 loader sha256 = `ceb10487d574ad64129ad41a5012446d9ada158a516bcc5983c7d4c7dfae2adf`） |
| 载荷身份 | `TX: V67 present ... payload 64000 bytes fnv1a32=0x5b6e29bf`；`0x5b6e29bf` = `.tu-bench/v67-tu102-six-stocktail.bin` 的 FNV-1a32（host 逐字节复算一致）⇒ 棒上跑的就是嫁接载荷。实际从 `\v67-tu10x-four-plm.bin` 载入（override `\v67-direct-ss.bin` 未部署，族默认文件的内容被换成了 stocktail 字节） |
| 起跑 | `mbox live @sample 0: mbox0=0x31`（与 #6 同） |
| 终点 | `@sample 4: mbox0=0x0`，core halted；`EXCI=0x00900100 EXPC=0x100 INV_INS`（非判据） |
| POST-BOOT | `FEAT_PLM=0xffffff8f SS0=0x11000 SS1=0x1`（冷值同为 0x11000）；`SEC2 MAILBOX0=0x0 WPR2_HI=0x1ffee00` |

### 根因：WITNESS 只存在于 GA/Ada 路径

`POST-BOOT: WITNESS` 的读回块在 `tx_booter.rs:1031-1035`，属于 `verify_execution`
（GA/Ada 路径）；Turing 调的是 `verify_execution_tu10x`（`tx_booter.rs:1173` 起），
该函数**从未读 0x1480-0x148c**。halt 路径也不经过 tx.rs 的 `BOOTER-FAIL-WITNESS`
（那只在 fire 超时 unwind 上）。所以 #7/#8 没有 WITNESS 行是**代码缺口，不是部署
问题**；round #6 的 `mbox live sample` 措辞差异只能说明 #6 跑了更早的构建，不能外推
到 #7/#8。

教训：`grep 'POST-BOOT: WITNESS' <EFI>` 当时是个无效的部署自检——该字符串来自 GA
路径，Turing 路径根本没有调用点，字符串在而代码不执行。

结果：halt + mbox0=0 与"嫁接的 stock 终端跑了"和"stock booter 自己正常跑完"两种情形
都相容，**六写是否落地仍未读回，不能定谳**。

## Round #9 实跑（2026-12-02，loader 带 WITNESS-TU10X + 同载荷）：绿色定谳

日志：`round9-stocktail.log`（全文，sha256 `de32b1c3…`）。单变量：只换 loader
（sha256 `f6c60488…`），payload 与 #8 逐字节相同（fnv `0x5b6e29bf`）。

| 行 | 读回 |
|---|---|
| 载荷/构建 | `TX: V67 present ... payload 64000 bytes fnv1a32=0x5b6e29bf` |
| 起跑 | `mbox live @sample 0: mbox0=0x31` |
| 终点 | `@sample 1: mbox0=0x0`，core halted |
| **WITNESS-TU10X** | **`0x1480=0x00000000 0x1484=0x00000000 0x1488=0xc0de0003 0x148c=0xc0de0033`** |
| POST-BOOT | `FEAT_PLM=0xffffff8f SS0=0x11000 SS1=0x1`（探针不写 PLM/SS，预期） |

### 判读：收尾任务关闭

- `0x1488/0x148c` = 第 3 对（终值对）`c0de0003/c0de0033`：链按帧推进、六写全部完成
  （每帧只有尾部 pop 后才进下一帧，终值对命中即前五写已执行）。
- 同一轮的 `mbox0=0 + core halted`：frame-6 的 `0x1CDD` 发布器 + `0x7C43..0x7D34`
  stock 阶梯在硅片上走到了 `exit`（CPUCTL HALT）——嫁接的 stock 尾块执行成功。
- `0x1480/0x1484=0`：ctrl 载荷不写这两个 pivot-lane marker，符合"0 = 未触碰"。
- 挥发性交叉检查：每轮失败/成功路径都以 FLR 收尾，FLR 抹掉 0x1480-0x148c 的 scratch
  （GA 路径注释即以此为前提），#9 的读数只能是本引导内写入的。
- `selectors not written / EIO`：ctrl 探针的预期形态（只写 marker）；该判词对真解锁
  载荷有效，对 marker 探针以 WITNESS 为准。

结论：**FF38 六写 + pivot stock 尾块语义在硅片上全证**——interp 的预测（六写链序、
mbox0=0、halt 终端）逐项兑现。收尾任务完成。

## Round #7 布台（原计划，已被上面的实跑取代）

- loader：**不变**（带 BOOTER-FAIL-WITNESS 的现行 main）；
- 棒上 `\v67-direct-ss.bin` ← `.tu-bench/v67-tu102-six-stocktail.bin`（sha `5f07c08f…`）；
- 判据：
  - **GREEN**：HALT 轮询通过（`0x7D34 exit`）+ mbox0=0；PLM/SS 开门值照旧；
  - 若再超时：WITNESS 应仍为 `0x1488=0xc0de0003 / 0x148c=0xc0de0033`，此时看 HALT 轮询
    前 mbox0 是否已为 0——是 ⇒ 卡在 `0x1CDD` 之后、`0x7C43` 之前（链路问题），否 ⇒
    `0x1CDD` 都没进（pc 槽/尾帧问题）；
  - 若 `0x1470..` 类新值与 `0x1488/8c` 同现，说明 stock 阶梯的 poll 在真机上推进方式与
    interp 模型不同，需补 WITNESS 到 `0x1470/0x1474`（阶梯内部状态）。
- boot 后取回 loader.log 归档（本目录）。

## M3 真写集实跑（2026-12-02）：loader 全绿，Windows GSP 拒收

真 PLM/SS 写集载荷（`.tu-bench/v67-tu102-six-stocktail-plm.bin`，sha256
`3d64f892…`，fnv `0x8b10dc8e`）于同日进 M3 台架，**loader 侧复现 round #9 的
全绿形状**（六写读回 `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`、WITNESS
`0x1488=0xc0de0001`、mbox0=0 + HALT、POST-GOP 原样、`tu10x:unlock=true`），
但 **Windows（GSP 模式）拒收 → 级联 TDR → FEAT 洗回厂**。见
[tu106-six-plm-m3-1202](../tu106-six-plm-m3-1202/report.md)。

这直接触发了上面第一条预警的候选：真写集 + 跳过的 `0xD27` PRI 清理。该轮同时
有第二个未切变量（small-WPR×GSP 无系统内先例）；**同日 B 轮判别闭合**：同栈换
10 写 field-proven pivot 载荷（完整 `0xD27` 清理 + INV_INS）→ Windows 接受，
几何排除，拒收变量锁定为六写载荷终端（首要嫌疑=`0xD27` PRI 清理）。本报告的
FIELD-GREEN 范围仍限于 ctrl marker 写集；真写集待 pivot-6w 定谳
（[B 轮记录](../tu106-six-plm-m3-1202/report.md)）。**B' 轮（pivot-6w-nofill）
随后系统内绿，写集与 `0xD27` 终端均被接受；修复候选 six-stackpivot 见下节。
2026-12-03 更新：six-stackpivot 单变量轮已跑绿（Windows GSP 接受，H2 定谳；
[report](../tu106-six-stackpivot-1203/report.md)）。**

## 修复候选：`six-stackpivot`——FF38 派发保留 + 完整 pivot 终端（2026-12-02）

### 为什么 earlier "整块搬不动" 的结论可以绕过

上一节的几何论证只对"尾块必须塞进 frame-6 之后 8 字"成立。修复做法是**不把
第六写留在 in-window 帧阵**：写 1–4 照旧走 FF38，写 5 的尾链把 pc 槽
`[0xFFC4]` 指向 `0x5FF`（`sp=0xFFC8`，与 field-proven pivot 的链接口逐字相同），
`0x5FF` pop7 帧带 `r6=0xC100`、pc=`0x64EC`；`0x64EC` 把 sp 搬到 CMP50 二次栈
（canary `[0xC100]` vs `[0x6140]`，ret 经 `[0xC104]=0x5FF`），**第六写改由二次栈
的 stock 槽文法交付**（`0x5FF`→`0xCBD` token→`0x1F89` form→`0x10AA` writer）。
六写交付完后，端块在二次栈上运行 pivot 终端逐字序列：stock tail→`0x5FF`→
**`0xD27` PRI 清理**（`D200=0`/`D100=0x8E18`/`D200=0xC2`/`D100=0x8E08`）→
`0xCBD` token→`0x1CDD` 发布（mbox0=0）→`0x7C43..0x7D34` 阶梯→`exit`=HALT。
写序严格 1→6。

### 产物与证据

| 项 | 值 |
|---|---|
| 生成 | `falcgen synth --family tu102 --gate six --writes …`（2026-12-03 起该嫁接版即 `--gate six`，无单独 flag） |
| 载荷（M3 真写集） | `.tu-bench/v67-tu102-six-stackpivot-plm.bin`（仓外） |
| sha256 | `d662cc05926ae3133152a63bdd462053655361525894b6c0396dfb9fa9bd47e4` |
| fnv1a32 | `0x9138a29d` |
| 与 M3 stocktail 载荷差异 | **68 字节**，全部在 `0xF9B8..0xF9E9`（frame-5 尾链/旧阶梯槽）与 `0xBB04..0xBBBC`（二次栈端块）；写段/body/帧 1–4 逐字节相同 |
| interp 证据 | `recipes6_probe::synth_six_tu102_stackpivot_replays_green`：六写链序一致；`0xD27` 清理恰为上述四笔；尾部 io = `[(0x1000,0),(0x10100,0x101)]`（mbox0=0 + park）；结束 pc=`0x7C8B` 落在 `0x7C43..=0x7D34` 阶梯；无 `0x7BA6` canary-fail（mbox0=0x47） |

### 硅片判据（下一轮，门控：需 owner 显式确认）

- **GREEN**：WITNESS `0x1488=0xc0de0001`（第六写落地）+ mbox0=0 + HALT + POST-BOOT
  `FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`，且 **Windows GSP 接受**（对比
  M3 失败轮的级联 TDR/洗回厂）。
- 若 loader 绿但 Windows 仍拒收：六写 stocktail 终端的 `0xD27` 假设被证伪，下一
  变量回到 FF38 派发/第六写二次栈交付本身。
- 回卷语义不变：失败 FLR + stock-sig 复原；TDR 后断电再试。

## 未决 / 边界

- `0xD27` PRI 清理未执行（8 字预算）；下一步若把六写的 marker 目标换成真 PLM/SS 写，
  原厂驱动接管异常时优先怀疑这条，补法是换更小的进入点或把清理挪到低地址二次 pivot
  （需新 gadget，当前不存在）。**2026-12-02：M3 真写集正是此形态并在 Windows GSP
  下拒收——该候选已升级为首要嫌疑（B 轮 10 写 pivot 载荷被接受，small×GSP 几何
  排除；见上一节）。** **同日晚：`six-stackpivot` 用"第六写搬二次栈"腾出 frame-5
  pc 槽，`0xD27` 清理已补全（interp 绿）；待硅片单变量轮定谳。**
- 本轮只证几何/尾块（ctrl marker 探针），未证解锁效果：真写 PLM/SS 的载荷属于 M3
  门控里程碑，需用户显式确认后才布台。
- 棒上 `\v67-tu10x-four-plm.bin` 当前装的是 ctrl 探针（fnv `0x5b6e29bf`）；做真解锁前
  换回原厂 four-plm 载荷或用 `\v67-direct-ss.bin` override 名。
