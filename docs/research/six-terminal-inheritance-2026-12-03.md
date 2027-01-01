# 六写文法的终端继承：为什么 GA102/AD102 能直搬、TU10x 要另修（2026-12-03）

> 问题（owner，2026-12-03）：六写文法源于 GA102，推广到 AD102 没有问题，为什么在
> TU10X 出现障碍？
>
> 一句话答案：**可移植的是"六写链"，不是"终端"。GA102/AD102 的六写链返回各自
> 家族的 stock 完成段（completion），终端是继承来的；TU10x 的 stock 完成段入口
> 撞 DMEM 顶，必须换一条进入路径——TU102 用 CMP50 二次栈嫁接（已 FIELD-GREEN），
> TU116 用 stock 完成块自带的 `lcall 0xD66` 下降（interp 绿；2026-12-09 TU117 1f83
> 硅片轮读出读型 service doorbell 饥饿、5 s 不 HALT → **FIELD-DEAD**，见 §8）。**

## 1. 四族终端对照

| 族 | frame 6 之后 | 完成段形状 | 六写状态 |
|---|---|---|---|
| GA102 | `0x576B` SE/CSB 握手 → `0x84C8`（r10←r0=3）→ `0xD52`（算 slot `((3+0x2383)<<2)=0x8E18` 并调 `0xD03`→`0xBAF` service helper）→ `0x81EE`（`0xF100/0x9100` 握手、DMEM `0..0x10000` 擦除、清寄存器、HALT） | **继承 stock 完成段**，单字返回阶梯 | 文法金标（recipes.c 谱系） |
| AD102 | `0x7A02`（r10←r0）→ `0x31B5`（`I[0x1000]` 发布 marker）→ `0x771E`（`0xF100/0x9100` 握手、DMEM 全擦、清寄存器） | **继承 stock marker 完成段** | FIELD-PROVEN（AD107，2026-11-30） |
| TU102 | 两条路：<br>① stocktail：frame 6 → `0x1CDD`（mbox 发布）→ `0x7C43` 阶梯（**跳过 `0xD27`**）<br>② stackpivot：写 5 尾链 `0x5FF`→`0x64EC` 把第六写搬到 CMP50 二次栈 `0xC100`，端块在二次栈上跑完整 `0xD27` → `0x1CDD` → `0x7C43` | ① 截断（FIELD-RED，GSP 拒收）<br>② **二次栈嫁接**（FIELD-GREEN，2026-12-03） | ① `3d64f892…` 拒收<br>② `d662cc05…` 接受 |
| TU116 | frame 6 → **`0x7E62` stock 完成块**：`r10=3; r11=sp+0xF; lcall 0xD66`（D66 是 stock PRI 释放：`0x8E04` 表头读 → `0x8E18` 写 → `0x8E14`/`0x8E08`）→ `0x14CE` → `0x7EE6` → `0xCCB` selector（成功路径**直落 `0xD27`**，同一对 `0x8E18`/`0x8E08` 释放）→ `0x7E9A` → `0x1BDC`（经 `0x10AA` 复原 `0x1180F8`）→ `0x1CDD`（mbox0）→ `0x7EC6 exit` | **继承 stock 完成段**，靠块内 `lcall` 下降 | interp 绿（本次）；**FIELD-DEAD**（2026-12-09 TU117 1f83 硅片轮：读型 service doorbell 饥饿、5 s 不 HALT，§8） |

共同点：四个 booter 的写段/帧几何高度同构（body TU `0x10B9` / GA `0x1110` /
AD `0x257E`；`0x8E08` + `0x2383` 的 slot 地址计算在四族都存在：TU102/TU116
文件偏移 `0xBF4/0xC39/0xCC7/0xD1B`、GA102 `0xC7B/0xCC0/0xD4E/0xDA2`、
AD102 `0x20E9/0x212E/0x21BC/0x2210`；TU116 的 `0xD27` 与 TU102 逐指令相同）。
**六写链本身是同一套文法；每族真正的差异在"写完之后必须回到哪里"。**

## 2. 为什么 GA102/AD102 能直接继承

两族的完成段都是**紧凑的单字返回阶梯**，并且入口就在 frame 6 的 pc 槽可达处：

- GA102：frame 6 的 ret 直接指向 `0x576B`，之后每一步都是"本函数内的短链"，
  自己的帧在当前 sp 内闭合，不要求把 sp 搬到别处；
- AD102：frame 6 的 ret 指向 `0x7A02`，`0x31B5`/`0x771E` 同样在当前 sp 内闭合。

所以 GA102/AD102 的六写载荷**不是"移植了 GA102 的终端"**，而是各自返回**自己
家族的 stock 完成段**。终端继承成立的两个条件在这两族都满足：
①完成段入口可由 frame 6 的 pc 槽直接到达；②完成段的帧在 frame 6 之后的
剩余栈空间内闭合。AD102 的原生四写链文法虽然与 GA102 不同，但它的完成段是
自己的 stock exit——这正是它能被社区/现场接受的原因。

## 3. 为什么 TU102 不行：几何 + 原语双重封锁

TU102 的 FF38 六写派发把 frame 6 放在 DMEM `0xFFC8`，写体尾
`mpopaddret $r3 0x4`（0x10FF）弹出后 **sp = 0xFFE0**；DMEM 顶 = `0x10000`，
尾部只剩 **8 字**（`0xFFE0..0xFFFC`）。

- stocktail 的 `0x1CDD` 发布器恰好把返回 pc 放在入口 sp（`0xFFE0`），能塞下，
  但它**跳过了 `0xD27` 的 PRI 释放**——TU106 台架 B'' 单变量轮证明这正是
  Windows GSP 拒收的唯一变量（[report](../evidence/tu106-six-stackpivot-1203/report.md)）。
- 要跑 `0xD27`，它的尾声 `mpopaddret $r5 0x8` 在入口 sp+0x20 读 pc、
  sp+0x24 落地：任何 `sp = 0xFFE0` 的入口都会把 pc 读到 `0x10000`——**越顶一字**。
  Turing 的 `0x5FF` pop7 同样在 sp+0x20 读 pc，也一样越顶。
- 能救场的只有"把 sp 搬走"：全 TU102 镜像的 `mov $sp` 只有 r9（`0x24/0x104`）
  与 r6（`0x64C6/0x64D4/0x64DE/0x64EC`）两种；六写链退出态 `r9=canary`、
  `r6=0`，都不可控。`0x64EC` 的 `mov $sp $r6` 正是为此存在：把第六写搬到
  CMP50 二次栈 `0xC100`，腾出 frame 5 的 pc 槽 `0xFFC4` 放 `0x5FF`→`0xD27`。
  二次栈上 D27 的帧（`0xC180` 起）不再和 DMEM 顶打架——这就是已 FIELD-GREEN
  的 stackpivot 嫁接。

## 4. TU116 的解法：继承 `0x7E62`，让 stock 代码自己下降

TU116 同样没有可用的平栈原语：全镜像 `mov $sp` 只有 `0x104` 的
`mov $sp $r9`（SEC 入口跳板，后面不是可接续的 gadget），`add $sp,-N` 的
普查点全是函数序言（`add sp` 后接 `mov/mpush/ld`，不是 `ret`），没有
`add sp,-N; ret` 的裸 gadget。**但 TU116 的 stock 完成块形状不同**：

```text
0x7E62: r9 = sp
0x7E65: r15 = 0
0x7E67: r9 += 0xF
0x7E6A: r10 = 3
0x7E6C: r11 = r9
0x7E6E: st b8 [r9] = r15          ; ack 字节清零
0x7E70: lcall 0xD66               ; <<< 下降发生在这里
```

`lcall` 把返回地址压到 `sp-4`，于是 D66 的入口 sp = `0xFFDC`（frame 6 弹出后
的 `0xFFE0` 减 4）。D66 的序言是 `add sp,-0xC; mpush $r5`（6 个寄存器 =
`0x18`），总帧 `0x24`：canary 存 `E-4 = 0xFFD8`，返回 pc 在 `[E] = 0xFFDC`，
**全部落在 DMEM 顶以内**。D66 尾部 `mpopaddret $r5 0xC` 弹 6 个寄存器 + `0xC`，
回到 `[E]`，sp 回 `0xFFE0`。之后 `0x14CE`、`0x7EE6`、`0xCCB` 都以
`0xFFE0` 为栈顶，`0xCCB` 自己的 `add sp,-8; mpush $r5` 帧同样闭合；它的成功
路径**直落 `0xD27`**，D27 的 pc 槽 `E+0x20 = 0xFFDC`（正是 `lcall` 写返回地址
的位置），所以 D27 的尾声能把控制交回 `0x7E96`。最后一串 `0x1BDC`/`0x1CDD`
到 `0x7EC6 exit`。

**这就是 TU116 能继承、TU102 不能继承的结构原因**：TU102 的等价完成段入口
（`0xCCB` 的成功落地）在入口处没有"自带下降"的调用；TU116 的 `0x7E62` 把
`lcall 0xD66` 放在第一位。TU116 不是"把 TU102 的终端搬过来"，而是**回到
自己的 stock 完成段**——和 GA102/AD102 是同一个模式，只是入口要提前一格
（`0x7E62`，而不是 Cascade 原来的 `0x7E9A` 尾巴）。

## 5. 证据（interp，2026-12-03；0.3.3 入口重锚后更新）

载荷：`--family tu11x --gate six --writes
0x409650=0xffffffff,0x409664=0x88888888,0x40966c=0x8,0x1fa828=0x0,0x1fa824=0x1ffffe00,0x1488=0xc0de0001`
（六写参考集；生成物不入库）。

| 项 | 值 |
|---|---|
| sha256（0.3.3 当前） | `9893aac50fa3b821bac298d924f01974b8faf41a8ef54734b3ec2179b8fcd2de` |
| 与 pre-0.3.3（FF40-$r2 入口）的差异 | **4 字**：`0xF938`（fill→`0x6140`）、`0xF940`（fill→`0xffffffff`）、`0xF944`（`0xffffffff`→`0x409650`）、`0xF948`（`0x409650`→fill）——$r3 入口重锚；写段/body/帧 1–5 及终端 `0x7E62` 逐字节不变 |
| 历史（pre-0.3.3，2026-12-03 记录） | sha256 `21d173f76c0c2dd65a74dc51dae9c598ba3406f67743434c221d1fa3c4c182cc`；与旧 Cascade 载荷差异 **4 字**：`0xF9D4`（1→fill）、`0xF9DC`（`0x1F89`→`0x7E62`）、`0xF9F0`（`0x7E9A`→fill）、`0xF9F8`（3→fill）——写段/body/帧 1–5 逐字节不变；0.3.3 重锚 $r3 后该 sha 不再对应当前生成物 |
| interp（`recipes6_probe::synth_six_tu11x_replays_green`） | 7,337 步，78 条 raw IO；前 18 条 = 六写三连（链序一致）；服务序列含 `D100=0x18E04`（表头读）、`D100=0x8E18`（slot 释放）、`D100=0x8E08`（释放值写）；终点 `exit` @ `0x7EC6` |
| 复现 | `falcgen sim --family 16 --payload <bin> --sec-dir <assets> --param 0x8e04=1` |

**关键模型边界**：chain-replay lane 不跑 `seed_full_flow`，`0x8E04` 的服务响应
必须显式 seed（值 1 = 一个表项，与 full-flow lane 同值）；不 seed 时 D66 读到
0，按 `0x8E04` 表头校验拒绝（status `0x1A`），interp 停在 `0x7E7C exit`。
`falcgen sim --param <id>=<value>` 就是为此加的。seed 后 mbox0 = 5：这是完成段
自己的状态字，**loader 的 TU10x 判据不看 mbox0**（`verify_execution_tu10x`
读它只为记录；判据是 SS0/SS1 或 PLM-开 shape B，见
`loader/src/tx_booter.rs` 的 verdict 段）。

## 6. 结论与不变式

1. **六写链可移植，完成段不可移植**。跨族移植的不变式：终端必须
   ①继承该族 stock 完成段，或 ②在该族自己的几何里重新证明完成段的
   service 写（TU102 的二次栈嫁接就是 ②）。"截断到 mbox 发布/停机"不满足
   ①也不满足 ②——TU102 的 stocktail 因此 FIELD-RED。
2. **能否继承，取决于完成段入口有没有自带的栈下降**，而不是取决于族。
   GA102/AD102 的完成段入口是单字阶梯（自然闭合）；TU116 的 `0x7E62`
   带 `lcall`；TU102 的等价入口没有，且 FF38 尾部只剩 8 字，所以 TU102
   必须走二次栈。
3. **TU11x `--gate six` 的实现**（2026-12-03 起）：FF38 六写（与 TU102 逐
   字节相同的派发/帧阵）+ frame 6 pc = `0x7E62` 的 stock 完成继承。
   **FIELD-DEAD（2026-12-09 硅片轮，§8）**：TU117 1f83 上该 stock 完成段
   读型 service doorbell 饥饿、5 s 不 HALT——"继承完成段"要求 servicer 在位；
   0.3.3 已把入口重锚到 `$r3`，但 stock-completion 终端仍 FIELD-DEAD，six 仅作
   研究载荷。
4. 旧 Cascade（frame 6 → `0x7E9A` 尾巴）退役：它跳过 `0xD66`/`0xCCB`/`0xD27`
   的整段 PRI/service 释放，是 TU116 版的 stocktail，不再作为默认。

## 7. 开放问题

- TU116 `0xD66` 的 `0x8E08` 值来自服务响应（interp seed 后为 1），不是 TU102
  D27 的硬编码 `0xC2`。硅片上这个值由真实 service 表决定；如果 GSP 仍拒收，
  第一变量应是它（而不是栈几何）。
- `0x8E04` 表头在真实卡上的值（interp 用 1）未采样；full-flow lane 目前
  也只能到 expected-values 比较处。补一个 `0x8E04` 的硅片读回会把这条路径
  的证据级别从 interp 抬到实测。
- 本分析只覆盖 TU102/TU116；GA102/AD102 的完成段行号来自 `synth.rs` 的
  金标注释与 2026-11-30/12-02 的推导记录，未在本文重新反汇编。

## 8. 2026-12-09 现场回卷：读型完成段在 TU11x 硅上饥饿 → 写型终端

**现场结果（#286，TU117 1f83）**：e33c2c23 上盘、hash 核对通过，但 booter
5 s 不 HALT（`0x840100` mask `0x10` 轮询超时）→ loader `ETimeout`、
`booter-wait unwind` 复原原厂签名、原厂态交棒。对比同一张卡上的 c79208ac
（0x7E9A park 尾）：它能干净 halt、解锁存活、驱动 Code 43——**单字 0x7E62
修正在 TU11x 硅上把"能停"换成了"不停"**。

**机制**：0x7E62 → `lcall 0xD66` → `0xCCB` → `0xD27` 这条 stock 完成段
含**读型** service 查询（`0xD100←0x18E04` 表头读、`0xCCB` 的 selector 读、
D27 的 read-verify）。pre-driver 窗口里 TU11x 没有 servicer 应答这些
doorbell（报告人实测：读型 doorbell 饥饿，`0x840100` HALTED 永不置起）；
interp 用 `--param 0x8e04=1` 显式 seed 表头，恰好绕过了硅片上最关键的
未知量——payload 的签名 DMA 填充覆盖 DMEM `0x800..0x10000`，`0x8E04`
在硅上读到的是 fill `0x4A7` 而非 1。**stock 完成段的可继承性依赖
servicer 在位，这条在 TU11x pre-driver 窗口不成立。**

**写型终端（`--gate four-d27`）**：把 release 缩到 0xD27 的两笔
**write-type** submit（`0xB9C`，fire-and-forget）：
`D200=0 → D100=0x8E18`、`D200=0xC2 → D100=0x8E08`，随后
`0xCBD` token → `0x1CDD` 发布器 → `0x7EC6 exit`。不读表头、不等 ACK。
TU102 stackpivot 的 FIELD-GREEN 先例（写型 0xD27 被 GSP 接受）是它的
证据基础：驱动要的是那几笔写本身，不是 drain 完成。

**第二轮（0.3.2）的失败：FF40-$r2 派发未开火。** 0.3.2 的 two-d27
（`ed6e294a`）沿用了 six-direct 的 FF40-$r2 入口布局（`0xF938` 留 fill、
V1@`0xF944`、A1@`0xF948`）。TU117 实机：`mbox0=0x47`、`plm=0xffffff8f`、
不 halt。0x47 是 `__stack_chk_fail` 路径（0x7BA6 写 0x47 后 0x7B9E 自旋）：
派发确实跳进了写体，但 r3 是 fill 而非 0x6140，第一次 canary 检查失败，
write 1 不落地——FF40 在 2026-12-01 就已被 TU106 round #4 证伪，0.3.2
复用了它。

**sim 盲区**：`detect_lane` 对 FF40 分支硬编码 `r3=0x6140`，而硅上该槽位
是 fill；interp 因此从未跑过 canary-fail。修复：FF40 分支改为
`r3 = w(0xF938)`，sim 现在默认复现 `mbox0=0x47` + `0x7B9E` 自旋（与场测
逐字同形）。这条与 `0x8E04` seed 是同一类错误：**sim 把"载荷没种下的
寄存器"补成了理想值**。

**修复（0.3.3）**：two-d27 / four-d27 与 tu11x six 统一重锚到**场证 $r3
入口**（与 V67 fill-sled 同布局：r3@`0xF938`、V1@`0xF940`、A1@`0xF944`、
pc@`0xF94C`）。新 sha：

| 载荷 | 写集 | sha256 | 全读饿死 sim |
|---|---|---|---|
| two-d27 | PLM + WPR2_HI（= e33c2c23 写集） | `a09fd699…` | halt @0x7EC6，667 步，mbox0=0 |
| four-d27 | PLM + SS0 + SS1 + WPR2_HI | `65688370…` | halt @0x7EC6，1047 步，mbox0=0 |

two-d27 仍是对 e33c2c23 最干净的对照：写集逐字相同；变化是终端（自旋
completion → 写型 release）**和**入口契约（FF40 → $r3）。后者不是新变量：
它就是把 four 车道接到 fill-sled 已经开火的那条派发上。four 车道的
低位栈（sp=`0xFF50`，终端 sp=`0xFFC0`）与 fill-sled 的 live frame 是同一个
pop（DMEM `0xFF38` 帧），重锚后不存在"几何越顶"问题；D27 帧在 `0xFFC0`
以下闭合。six gate 的入口也重锚了，但它的 stock-completion 终端仍
FIELD-DEAD（读型 doorbell），所以 six 仍是研究载荷。

**判据与分流**：若 two-d27（0.3.3）被驱动接受 → "四笔写本身足够"成立，
修复定谳；若仍 Code 43 → 说明 TU11x 的 release 需要 servicer 真正 consume
（GSP-RM 在位），pre-driver 窗口结构性不可完成，需换路线（驱动 init 后补
release 或在 GSP-RM 起来后重放）。回归：`tests/sim_lane.rs`
（`tu11x_four_d27_pins_write_only_terminal` +
`detected_tu11x_d27_walks_green_under_read_starvation` +
`detected_tu11x_ff40_entry_reproduces_the_canary_fail`）。

**2026-12-10 实机结果与金标切换**：TU116 21c4 四轮（C1/W2/D1/D2）确认 0.3.3
`$r3` 入口 4/4 开火；D1 `9c7c8c64`（`0x8E08=1`）与 D2 `a09fd699`（`0x8E08=0xC2`）
均 clean halt `mbox0=0x0`、PLM=`0xffffffff`、WPR2_HI=0，loader selectors/
canary/POST-GOP/HANDOFF 全绿（`unlock=true`）→ **`a09fd699` 定为 TU11x EFI-green
金标**（`V67_TU11X_PAYLOAD_SHA256`、loader `FNV_TU11X=0xde6410ef`、falcgen
`--gate ss` 同步切换；`e33c2c23` 降级为 FIELD-DEAD/回卷基线）。Windows 仍拒绝
（D1/D2 legacy 内核死锁，D1×GSP Code 43，失败点在驱动 FWSEC 之后/驱动 booter
之前），TU117 #286 comment-14 同样 EFI 开火+干净 halt+release 提交而驱动 Code 43。
证据：[tu116-21c4-d27-1210](../evidence/tu116-21c4-d27-1210/README.md)。
