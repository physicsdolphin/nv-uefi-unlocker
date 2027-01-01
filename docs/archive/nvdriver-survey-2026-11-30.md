# nvdriver（QuixiAI）考察——AI 代理时代的“清洁室”Linux 驱动（2026-11-30）

> 对象：<https://github.com/QuixiAI/nvdriver>
> 本地克隆：`reference/nvdriver`（`/reference/` 已 gitignore，521 MB，不入库）
> 快照 HEAD：`ca94124`（2026-11-29 20:38 UTC），40 commits（2026-11-23 → 11-29）
> 关联：[peer-landscape-2026-11](peer-landscape-2026-11.md) · [credits](../credits.md) · [cold-values](../cold-values.md)

## 0. 一句话结论

**二线参考，不是权威。** 它是**驱动加载之后**的 Linux 替换驱动（`nvidia_rs.ko`），不做
pre-driver FWSEC/booter/PLM 事务，与我们的攻击面正交；可读的是它对闭源 580.178.04
**软件门**的 REA、ACR/SEC2 first-open 的逆向笔记和真实 V100 转录。**不可信的是它的
寄存器地址与“CMP/Ada 解锁”叙事**：Ada 三地址与我方 AD107M 实采及社区 AD104 实证不符，
CMP 条款在代码里只是 PCI ID 准入表。按资产纪律与许可现状，**零代码、零固件片段引入**。

| 维度 | 评级 | 依据 |
|---|---|---|
| 来源与工程形态 | C（AI 代理工程） | 首两提交作者 `nvidia-driver-rs <noreply@localhost>`，36 提交 `nvdriver <noreply@localhost>`，Eric Hartford 仅出现在 2 个提交（`0b57eef`/`e771358`）；`AGENTS.md`/`HANDOFF.md`/`.step` 齐全；40 提交跨 6 天、305,876 行 Rust；**无 LICENSE 文件** |
| 硬件证据 | B（仅 GV100） | `geodd03` 8×Tesla V100-SXM2-32GB（Supermicro X11DGO-T，kernel 5.15.0-203）+ 185,956 行 BAR0 mmiotrace + pstore 事故记录；Turing/Ampere/Ada/Blackwell 全是“offline verified” |
| 对我们 M3 事务链 | D（无重叠） | 全仓无 `0x409650`/`0x823804`/`0x1fa824` 等事务地址的写路径；GSP bringup 是正常驱动启动，不是 booter 攻击 |
| 对“驱动为何拒绝卡/功能”背景 | B− | 580.178.04 闭源 RM 的软件门 REA（P2P 表、arch cutoff、vGPU/CSP 白名单、NVENC 节流）地址级记录 |
| 寄存器事实可用性 | F（Ada/CMP 部分） | Ada SS0/SS1/PLM 地址与本项目 AD107M 实采、gpu-unlock-ada AD104 实证全不一致；CMP“全解锁”无实现 |
| 资产/许可可用性 | 禁止复制 | 无顶层 LICENSE；`analysis/` 共 477 个文件 3.0 MB，其中 `acr-580/` 376 个常规文件（378 条目，584 KB）为抽取的 NVIDIA ucode 片段，与其自身 NOTICE“不含固件二进制”矛盾 |

## 1. 仓库事实

| 项 | 值 |
|---|---|
| 定位 | `#![no_std]` Rust Linux 内核驱动，NVIDIA 专有驱动的 drop-in 替代；GSP-RM 620.70.06/580 兼容 |
| 规模 | 7,007 个跟踪文件，521 MB（`reports/` 422 MB）；544 个 `.rs`，305,876 行，1,024 个 `#[test]` |
| 提交 | 40 个，2026-11-23 23:48 → 2026-11-29 20:38 UTC；首提交 `4526e6a` 作者 `nvidia-driver-rs <noreply@localhost>`（前两提交同作者；36 提交 `nvdriver <noreply@localhost>`；Eric Hartford 仅 2 个提交 `0b57eef`/`e771358`） |
| 许可 | 根目录无 `LICENSE`；`NOTICE.txt` 称 kernel C shim 为 GPL，`licenses/` 仅 NVIDIA 产品元数据 |
| 实机 | `HANDOFF.md`：`geodd03`，8×V100-SXM2-32GB，VFIO 单卡隔离组，`/home/geodd` 分析目录 |
| 主要宣称 | 580.178.04 逐位 parity、GV100 HBM2 1107 MHz、CMP 全系解锁、Ada tensor unlock、43 芯片矩阵 |

工程方法本身值得一提：`AGENTS.md` 规定了“REA-first 七步循环”（先逆向调用图/逐函数算法，
再实现，再用 Unicorn 二进制 oracle、QEMU guest、真机 A/B 逐级验证），`analysis/closed-driver-580/`
的笔记用 `[A]`（静态反汇编）/`[D]`（反编译）/`[T]`（真机转录）/`[E]`（原指令仿真）/`[S]`
（公开源码）标注证据等级。这套标签纪律与我们的 evidence-as-commits 同向，但**证据等级
只能由读者复核，不能由作者自封**。

## 2. 可读的部分（读什么、怎么用）

### 2.1 闭源驱动的“软件门”REA——本项目最有参考价值的一篇

`reports/nvidia-580-artificial-restrictions-rea.md`（252 行，目标 `nv-kernel.o_binary`
580.178.04，SHA-256 `5269a23f…6f4b`）给出地址级的软件限制清单：

- **P2P/BAR1 P2P 50 项表**：`.rodata 0x05d59820`，Entry 0–2 分别以 `flagMask 0x10/0x08/0x40`
  无条件屏蔽 Ampere+ GeForce、Ampere+ Titan、Blackwell+ fuse 门控卡的读写，且排在
  `bBehindBridge`（Entry 3）之前；Entry 48 对 Quadro 全放行，Entry 49 默认拒绝。
- **品牌分类块**：`OBJGPU + 0x5419..0x5420` 八个布尔（GeForce/Quadro/NVS/Titan/Tesla/vGPU…），
  由熔丝、VBIOS、vGPU 静态信息三条路径填充；`0x00800294` 在 GRID 未授权时剥掉 QUADRO|NVS 位。
- **代数 cutoff**：`_nv031458rm` 在裸机 GSP-RM 路径拒 `arch <= 0x15`（Maxwell 0x11/0x12、
  Pascal 0x13、Volta 0x14 全被排除），vGPU host 再拒到 `arch <= 0x17`；这解释了
  “闭源驱动主动放弃旧卡”，不是硅片限制。
- **vGPU/GRID**：CPUID hypervisor 扫描、guest PCI ID 白名单、逐 CSP PCI ID 白名单、
  20 分钟/24 小时未授权节流状态机；NVENC 会话/能力节流与 347 项 GeForce PCI ID 表。

**用途**：回答“这张卡/这个功能是硅片锁还是驱动软件锁”。对我们而言，它把“驱动侧门”
与我们的“固件/PLM 侧门”分轴讲清楚；对 CMP/旧卡“驱动是否肯绑”的问题，它是线索库。
**边界**：这是 580.178.04 x86_64 ELF 的 REA，我们未独立复验；且它是 Linux 闭源驱动，
Windows `nvlddmkm` 的同名逻辑不能直接外推。

### 2.2 ACR/SEC2/FIFO/GR 的 first-open 逆向笔记

`analysis/closed-driver-580/` 共约 9.9k 行 Markdown/JSON，目标 GV100（chip HAL 0x23，
RM HAL 2），最重要的是：

- `acr-load-implementation-notes.md`（613 行）：ACR 从 `InitLocked` → `Load` → `Bootstrap`
  → image write → HS runner → SEC2 launch → region check 的函数链；给出 HS image bundle
  `0x11430c8`、boot loader bundle `0x11401d8`（tag `0x12`、entry `0xfd`、size `0x200`）、
  84 字节 boot descriptor 写入 SEC2 DMEM、CPUCTL 约 5,900 次轮询后到 `0x10` 等可核对锚点。
- `first-open-spine.md`（765 行）、`fifo.md`、`graphics.md`、`memory.md`、`rmapi-*.md`：
  首次打开的调用链、对象/锁顺序、FIFO/GR 初始化与 RM control 实现笔记。
- `BRIEF.md`：证据标签与“共享 Ghidra 只读会话”的协作规约，方法学可借鉴。

**用途**：作为 SEC2/Falcon/ACR 语义的**第三方交叉参考**。注意 GV100 是 pre-GSP ACR 路径，
不是我们 Turing 的“签名 Booter 无界 DMA → ROP”攻击面；结论冲突时仍按任务书 §10：
open-gpu-kernel-modules 源码 > 参考仓实现 > 文档 > 记忆。

### 2.3 真实 V100 转录（数据，不是结论）

- `reports/original-mmiotrace-b3-first/b3-bar0.txt`：185,956 行 live BAR0 读写转录
  （`0000:b3:00.0`，驱动首次打开）。注意：ACR 笔记引用的 `b3-bar12-rle.txt` 并未随仓库
  分发，BAR2 侧的转录目前不可得。
- `reports/original-live-init-pt-3/`：`kcore` 54 MB、`kallsyms` 11 MB、ACR early FIFO 调用
  转录 5.3 MB；`reports/incident-2026-11-19-reboot-hang.md` 有 pstore/journal 时间线。
- 这些是 GV100 的冷值/初始化序列数据集。我们服务器是 P100（pre-Turing、无 GSP），
  实验室没有 V100，**当前无直接用途**；若未来接触 V100 可作对照。

### 2.4 独立 Rust 实现（方法学参考）

- `src/nvidia/kernel/gsp_bringup.rs`（1,603 行）：GSP-RM 加载与握手——256 字节
  `GspFwWprMeta`、cmdq/msgq 页环、`GSP_RUN_CPU_SEQUENCER (0x1002)` +
  `GSP_INIT_DONE (0x1001)` RPC 循环。对应的是**驱动正常启动路径**，不是我们的
  pre-driver 点火路径，但可作为“交棒后原厂驱动会做什么”的独立实现对照。
- `src/nvidia/src/gpu/acr_load*.rs` + `tools/check_*_binary.py`（100+ 个 Unicorn 原指令
  oracle）：把闭源函数逐条在仿真器里跑、与 Rust 实现比对的方法，可作为我们 sim 的旁证。
- `abi/hardware/provenance.json`：钉住 580 二进制 SHA-256、产品表节偏移/步长/条数、
  fixture 哈希——provenance 记录方式值得借鉴。

## 3. 不可信 / 反例（不要照抄）

### 3.1 Ada tensor unlock 的寄存器地址与实证不符

`src/nvidia/src/gpu/ada_tensor_unlock.rs` 使用：

| 寄存器 | nvdriver | 我方/社区实证 |
|---|---|---|
| SS0 | `0x0041_9a00` | **`0x82381c`**（AD107M `28e0` 实采；gpu-unlock-ada `windows/ad104-msi/profile.c` 同） |
| SS1 | `0x0041_9a04` | **`0x823820`**（同上） |
| FEAT PLM | `0x0011_8040` | **`0x823804`**（AD107M 冷值 `0xffffff8f`；AD104 实证同） |
| Turing 真 FEAT 块 | 未出现 | **`0x409650/0x409664/0x40966c`** |

证据链：

- 本仓库 `docs/cold-values.md` 的 AD107M（RTX 4060 Laptop，`10de:28e0`）一手采样：
  `FEAT_OVR_PLM 0x823804 = 0xffffff8f`、`SS0 0x82381c`、`SS1 0x823820`，
  且 `FEAT 0x823818` READOUT 字段 2/5/7=2（钳制存在）——这是 Ada 硅上的直接读数。
- gpu-unlock-ada 的 AD104 Windows 事务（`reference/gpu-unlock-ada/windows/ad104-msi/port.c`）
  对同一三地址做 PLM 门控与 SS 写读回，社区实机报告一致。
- nvdriver 的 `0x419a00` 在它自己的 V100 mmiotrace 里是 GR 初始化大段写序列的一员
  （`b3-bar0.txt:170073`，`W 419a00 0x900f0`，前后为 `0x419000/0x419014/0x419a04…`），
  同仓 `clock_gating.rs` 也把 `0x419xxx` 当 clock-gating 块；`0x118040` 落在同一
  `0x118xxx` 页（我们记录的 GFW PLM=`0x118128`）内，不是 FEAT 块。两个地址都像是
  从别的寄存器域“移植”来的，PLM 的 bit4 检查因此没有意义。
- 该模块只有 mock `regs.map` 单元测试；`reports/` 中没有一张 Ada 卡的硬件报告。
  README 矩阵也自认 Ada 是“wired & verified offline”。

**结论**：这是“离线 oracle = 已验证”的典型反例。它可以在 mock 里自洽，在 Ada 硅上
要么读到无关寄存器、要么写进 GR 块。**不要使用、不要引用其地址。**

### 3.2 “CMP 全系解锁”在代码里只是 PCI ID 准入

- `src/nvidia/src/hardware.rs` 的 `CMP_UNLOCK_PRODUCTS` 列出 CMP 100-210（GV100 `1db8`）、
  170HX（GA100 `20b9`）、50HX（TU102 `1e09`）、90HX（GA102 `220d`）、70HX（GA104 `220a`）、
  40HX（TU106 `1f0b`）、30HX（TU116 `1f0c`），作用是让驱动 `pci_admitted()` 不拒绝
  这些 ID，并给产品名/路由。**但这张手写表至少有四处 PCI ID 错误**：100-210 写成
  `0x1db8`（真实 `0x1df4`/`0x1d84`）、170HX 写成 `0x20b9`（真实 `0x20c2`/`0x2082`）、
  70HX 写成 `0x220a`（真实 `0x248a`；原注 `0x220a` 是 RTX 3080）、30HX 写成
  `0x1f0c`（真实 `0x2189`）；
  单元测试 `cmp_mining_cards_admitted_and_named` 还把这些错误 ID 断言为“CMP 卡”。
  一张七行的准入表至少错四行，说明它远没有经过它宣称的硬件验证。
- 全仓 `src/` 搜索不到 `0x409650`、`0x823804`、`0x1fa824`、`WPR2`、`FEAT` 的写路径；
  `ada_tensor_unlock.rs` 之外没有任何 PLM/selector 写。也就是说，对 Turing/Ampere CMP
  的算力钳制（PLM 门 + FEAT selector）它**没有任何解锁手段**——GSP 启动后主机写
  只会被静默丢弃。
- 按其代码与 README，唯一有真实硬件机制的 CMP 是 **100-210（GV100，pre-GSP）**：直接
  MMIO 写 HBM PLL（`0x98BC98` 多播）把 877.5 MHz 提到 1107 MHz，配 16 分区锁 + 读回
  + 回滚（其自述，未独立复验）。这是 pre-GSP 的时钟编程，不是 PLM/FWSEC 事务，和
  我们的 40HX/50HX/30HX 路线无关。

**结论**：README 的 “CMP Mining Card Full Compute Unlock” 应读作“驱动肯绑 + 通用功能
可用”，不是硅片算力解锁；不能作为我们 CMP 工作的先例或反证。

### 3.3 许可与资产纪律

- 根目录**没有 LICENSE**；`NOTICE.txt` 只声明 kernel C shim 为 GPL，`licenses/` 只有
  NVIDIA 产品元数据许可。仓库整体默认“保留所有权利”，与我们的 GPL-2.0-only 不兼容
  到不能复制任何代码。
- `analysis/acr-580/`（376 个常规文件 / 378 条目，584 KB；`analysis/` 全目录 477 文件 3.0 MB）、
  `analysis/sec2-580/`、`analysis/firmware-candidates/` 是从 580 二进制里抽出的 ucode
  候选 `.packed/.decoded`；
  其 NOTICE 却写“does not contain NVIDIA's proprietary … firmware binaries”。
  无论法律状态如何，按我方宪法 §1.6（NVIDIA 固件不分发、不入 git）**一律不复制**。
- `reports/checkpoints/*/target/vm/vmlinuz`、`runtime-code/kcore` 是未受控二进制；
  本考察只读文本，不 build、不运行仓库脚本（也符合下载内容不可信的处置规则）。

### 3.4 证据等级膨胀

- “2,096/2,096 RM controls”“43-chip matrix”“0-diff”主要是 Unicorn/ABI oracle、
  mock 或离线编译核对；**唯一有真机证据的族是 GV100**（README 矩阵对 Turing–Rubin
  也写的是“awaiting physical silicon test”）。
- 没有在 `reports/` 找到 Ada/CMP 卡的硬件报告；`reports/perf-optimization-log.md` 的
  实验台账全部围绕 `0000:b3/b2` 两块 V100。
- 结论：把非 GV100 部分当作“设计意图 + 待验证线索”，不要当实测。

## 4. 对我们的定位与使用规则

1. **不引入代码/固件**：许可不明 + 含 NVIDIA ucode 片段 + AI 代理生成，三条都足够。
2. **只作二线线索**：软件门 REA、ACR/SEC2 笔记、V100 转录放在“docs/leads”层级；
   引用时标注“AI-assisted REA, independently unverified; GV100-only hardware evidence”。
3. **与我们的叙事关系**：它证明“很多产品分层是驱动软件门”，但我们的 SS/BAR1 门是
   PLM/固件域的另一根轴；不要把两者混成“同一个锁”。
4. **CMP 问题**：若将来要判断“解锁后的 CMP 卡 Windows 驱动是否肯绑”，它的 580
   准入表/arch cutoff 只是 Linux 侧线索；Windows `nvlddmkm` 仍需自己的实证。
5. **权威顺序不变**（任务书 §10）：open-gpu-kernel-modules 源码 > 参考仓实现 > 文档 >
   记忆；本仓归入“文档/线索”最低层。

## 5. 本次归档动作

- 克隆：`git clone https://github.com/QuixiAI/nvdriver reference/nvdriver`
  （40 commits，HEAD `ca94124`，521 MB；`/reference/` 已 gitignore，不入库）。
- 新增本文档；在 [peer-landscape-2026-11](peer-landscape-2026-11.md) §8 挂索引。
- 未复制任何代码/固件/二进制；未构建、未运行仓库内脚本。

## 6. 可选后续

- 若实验室出现 V100：用 `b3-bar0.txt` 与我们的冷值表做一次序列对照，验证其转录质量。
- 若未来重访 Ada/CMP 解锁：以 AD107M 实采与 gpu-unlock-ada 为准；本仓的
  `ada_tensor_unlock.rs` 作为“错误地址 + mock 自洽”的反例保留在参考目录即可。
- 若需要引用其软件门表：先在自己的 580/610 源码或二进制上复核对应函数/表偏移，
  再写入 docs（不在本仓地址上直接建结论）。
