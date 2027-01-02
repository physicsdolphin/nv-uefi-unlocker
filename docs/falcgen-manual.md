# falcgen — 第一性原理 V67 payload 生成器：设计文档与操作手册

> 分支 `falcon-booter-payload-gen`（研究线）；主线资产仍以钉值表为准。
> 调研底稿：[first-principles-payload-generator.md](development/first-principles-payload-generator.md)。
> 本文 = 工具的完整设计说明 + 操作手册 + 验证状态 + 新 die 工作流。

---

## 1. 定位与能力边界

> **这是一台"写链进、payload 出"的全自动攻击面生成器。** 输入一行任意 `地址=值` 写链，输出可直接点火的 64000 字节 boot 载荷——帧文法、gadget 地址、canary 纪律、逐 die 帧预算全部由生成器自动解决，人只写政策。
> **对任何 PL0~3 任意层级可写的目标，理论上都能生成对应 payload**——无论 PLM 门把主机写挡在哪一层：落笔路径是签名固件自己在 heavy-secure 层内经熔丝窗写入，PLM 免疫、任意地址落点（3060 台架八类地址全落实证：0x1480/0x1fa824/28/0x8203f0/0x820040/0x8200fc）。
> **一次引导攻打大量目标**：20 系单包至 **328 写**、30 系 **59 写**、40 系 **6 写** + 门开后宿主侧补写无限量——一次点火 = 整条链，不用循环多次引导。
> 四系 × 三模式矩阵与逐格 FIELD 状态见 §4.5——宣传语背后每一格都有硅证据或如实标注的空格。

falcgen 是一个**离线研究工具**（Rust，脱离根 workspace 的独立 crate `tools/falcgen`，零外部依赖），
从解密 booter 明文出发完成三件事：

1. **读懂 booter**：位置无关 fuc5 反汇编（与 envydis 逐条对拍零分歧）+ gadget 扫描 + 窄解释器。
2. **推导 payload 几何**：gadget 地址、帧形状、链机制——全部从明文逆向，不抄钉值表。
3. **合成 payload**：写链（唯一政策输入）+ per-die 几何 → payload 字节。

**验证状态（2026-11-07）**：三家钉值 golden 全部**逐字节复现**——

| die | 命令 | SHA-256 | 对照物 |
|---|---|---|---|
| TU102（历史 `--gate ss`） | `synth --writes 0x409650=0xffffffff,0x1fa828=0` | `b0ec9029…` | 本地再生成（pinned 包 / `build_pinned_tu102_ss`；制盘 `ss` 选项） |
| TU102（20 系默认全门） | `preset_tu10x_default()`（12 写，见 §4.2） | `91065d95…` | `v67-tu10x-four-plm.bin`（loader 默认 pin / 制盘 `all-gates` 默认） |
| GA102（历史 1 写） | `synth --family ga102 --writes 0x823804=0xffffffff` | `2a0aa1f8…` | 历史回退（`--golden default` / 制盘 `-Ga102Payload default`） |
| GA102（默认 44 写 PLM-only AON） | `synth --family ga102 --gate aon-all` | `632b6828…` | 默认载荷（`--ga102-payload aon-all` / `assets generate-ga102`；#686 修复，历史 42 写 #660 已退役；历史 1 写仍可显式选择） |
| AD102（默认金标） | `synth --family ad102 --gate ss`（FEAT_PLM + XVE_PLM + RECONFIG_PLM + FEAT_PLM_0 + XVE_D4_PLM + XVE_D0_PLM，六写文法） | `703f922c…` | `assets/out/v67-ad102-four-plm.bin`（loader 默认） |
| AD102（历史四写链） | `synth --family ad102 --writes 0x1fa7cc=…,0x9a0148=…,0x1fa7c4=…,0x823804=…` | `44c36b2d…` | gpu-unlock-ada 对照物（`synth_ad102` 仍逐字节复现） |

**不是什么**：

- **不是 loader 的生产路径**。主线 loader 仍用 `assets/src/payload.rs` 的钉值表；
  synth 产物进入 loader 前必须走完 sim 验证 + 宪法第 1.8 条（先 mock 后真机）+ UNMEASURED→PIN 流程。
- **不做密钥、不碰加密产物**。输入 = 解密明文（TU=#6/GA=#37 族 key 已破的 die 才有输入）；
  明文与 golden 载荷**永不入库**（资产纪律）。
- **零 GPU 接触**。G0–G2 全程离线；G3 的真机验证是独立立项。

---

## 2. 架构

```
解密明文 (*.bin)                          envydis *.lst (oracle)
     │                                        │
     ▼                                        ▼
┌─────────┐  ┌─────────┐  ┌──────────┐  ┌────────────┐
│ isa.rs  │→ │ decode  │→ │  scan.rs │  │ lst-compare│   G0：读懂
│ falcon.c│  │ 引擎    │  │ gadget   │  │ (oracle)   │
│ 18 表   │  │core-dis │  │ 候选分类 │  └────────────┘
└─────────┘  └────┬────┘  └──────────┘
                  ▼
           ┌────────────┐
           │  interp.rs │   G1：栈几何（窄解释器）
           │ 窄解释器   │   服务邮箱/PRI读/fuse/XDMA 环境模型
           └─────┬──────┘   活帧链 trace 实证
                 ▼
           ┌────────────┐        ┌──────────────┐
           │  synth.rs  │←───────│ Geometry     │   G2：合成
           │ 帧文法引擎 │        │ (per-die)    │
           └─────┬──────┘        └──────────────┘
                 ▼
            payload 字节（SHA 对拍 golden）
```

### 模块清单（6982 行，全部零依赖）

| 模块 | 行数 | 内容 | 验证 |
|---|---|---|---|
| `isa.rs` | 717 | envydis/falcon.c 18 表逐条转写（~380 条目）+ 变体门控（FUC5 = fuc3op+fuc4op+fuc5p；CRYPT 显式开启）+ 条件码表 | 与 envydis 助记符逐条一致 |
| `decode.rs` | 628 | core-dis.c 引擎语义：`decode_one`（任意字节偏移可入——中项 gadget 天然支持）、`decode_linear`、`parse_lst` | 5 die 54,670 条零分歧 + 360 非规范偏移对拍 |
| `scan.rs` | 131 | 前向行走 gadget 分类（LCall/DmemStore/DmemLoad/DmemImm/ParkSelf/LBra），未知字节容忍 | 已知代码入口 17/17 |
| `interp.rs` | 1287 | 窄 fuc5 解释器：寄存器/栈/DMEM/IO/DMA/crypt 桩 + **环境模型**（服务邮箱 0xd000-0xd500、PRI 读服务 0xf27、fuse 行写、XDMA $xdbase+xdld/xdst/xdwait）+ **全量 trace**（r0–r15/flags/preds 逐步 + DMEM/IO delta + 共享 sink） | 13.8M 步真实流程；活帧链全实证 |
| `compo.rs` | 209 | 复合 gadget 走链（`composite`）：按 interp 调用 ABI 跟随 lcall/ret/mpopaddret，核算净帧成本，报寄存器间址 I/O 写 + 帧槽返回复合 | 五 die 变量操作数写复合 = 0；唯一 ret-frame 命中 AD102 门铃族 |
| `sim.rs` | 100 | `sim` 命令的族映射 + payload 语法自动识别（fill 众数字 + 派发字 → 入口契约，与钉死 harness 逐位一致） | 8 条无资产单测 + 2 条 env 门控 walk |
| `synth.rs` | 2265 | 帧文法引擎：TU102 帧循环语法（Geometry 参数化）+ GA102/AD102 put-list 模板 + six/four/pivot/dive 各道 | 三家 golden 逐字节 |
| `main.rs` | 1632 | CLI：7 个子命令（synth/dis/scan/composite/lst-compare/run/sim）+ help/着色 | — |
| `lib.rs` | 13 | 模块导出（`compo/decode/interp/isa/scan/sim/synth`） | — |

### 关键逆向结论（设计依据，细节见调研底稿）

- **帧形状**：`mpopaddret $r3 0x4` 尾声族（9 处，0x900/0x9a1/0x2b9b 类服务帧）=
  帧 [sp]=r3、[+4]=r2、[+8]=r1、[+C]=r0、[+0x10]=canary、[+0x14]=ret；展开恰 0x18。
- **golden 链帧**：guard@[+0]（=canary 地址作值，**不是** canary 伪造——canary 检查
  [帧+0x10] vs D[0x6140] 双双 = fill 天然通过）、value@[+8]、addr@[+C]、gadget@[+0x14]=pc。
- **fuc5 条件码 a/b = 无符号**（envytools branch.rst 明文）——sig_size cap（≤0x1000）
  恰卡在 stock 签名尺寸上（驱动 `.fwsignature` 节对齐 256 = 恰 0x1000）。
- **0x7a38 mismatch handler** = mailbox0←0x47 自旋 park——实机"永不 halt"的来源；
  golden 不触发（canary 天然通过）。
- **token 族**（0x10B9/0xCBD/0xC95/0xE85/0x1F89）= 各 helper 的中项入口：
  body 消费 pop 交付的寄存器值（写执行器读 r1/r2），尾声同形串下一链帧。
- **per-family 文法**：GA-line/Ada booter 尾声形状 ≠ TU102——GA/AD 走显式 put-list 模板
  （写链槽位参数化）；"从明文推导 put-list" = 机械工作（对拍 fill 差分即得全部 put 位）。

---

## 3. 构建与前置

```bash
# falcgen：脱离 workspace 的独立 crate（与 ssdiag 同车道——独立版本/独立锁/
# 独立 tools/falcgen/target/，为独立 release 而设计）
cargo build --release
cargo test                # 单元 + 金标测试（无条件跑）
# 产物：tools/falcgen/target/release/falcgen.exe
```

**tools/ 车道规则**：`tools/` 下的 crate 一律脱离根 workspace（Cargo.toml 里空
`[workspace]` 表显式脱离 + 自带 `/target` gitignore）——ssdiag（随发诊断 exe，
`opt-level=z`+`panic=abort`、Cargo.lock 冻结）、falcgen（payload 生成器）与
pe-sbat（Secure Boot `.sbat` 补节器）都走交付件节奏，版本与锁独立；根 workspace
只收与事务耦合的成员（loader/assets/sim/romcore/txini/reswin），所以根 `cargo test` **不覆盖**
tools/ 下的 crate——全绿请显式跑各自的 `cargo test --manifest-path ...`。

```bash
# oracle 对拍（可选，env 门控；需要 RE 工作区与 WSL envydis）
export FALCGEN_SEC_DIR=D:/git-repo/nv-uefi-re          # 五 die 解密明文 + .lst
export FALCGEN_ENVYDIS="wsl -e /mnt/d/.../envydis"     # WSL 命令前缀
cargo test                # oracle 测试自动启用（金标/oracle 全在这条命令里）
```

**输入资产**（永不入库）：

| 资产 | 位置 | 用途 |
|---|---|---|
| 解密 booter 明文 | `D:/git-repo/nv-uefi-re/<DIE>_sec_plain.bin` | dis/scan/run 的输入 |
| envydis lst | 同目录 `<DIE>_sec.lst` | lst-compare 的 oracle |
| 钉值 golden 载荷 | `assets/out/v67-*.bin`（TU102 需自生成，见 §5.4） | synth --golden 对照 |

**TU102 golden 再生成**（cmpunlocker 参考实现 + pinned 包）：

```bash
# Windows 无 zstd，走 WSL；包 SHA 与生成器 PACKAGE_SHA256 一致才有效
wsl -e bash -c "cd /mnt/d/.../reference/cmpunlocker/linux/cpu-rm/firmware && \
  python3 generate_v67.py /mnt/d/.../assets/in/nvidia-utils-610.43.03-1-x86_64_v3.pkg.tar.zst <out-dir>"
# 产物 v67-tu102-610.43.03.bin 的 SHA = b0ec9029…（与 GSP_SHA256 一并自验）
```

---

## 4. 操作手册

### 4.1 `dis` — 反汇编

```bash
falcgen dis <file> [--base <va>] [--crypt] [--fuc4] [--all-offsets] \
            [--from <va>] [--count N]
```

| 参数 | 默认 | 说明 |
|---|---|---|
| `--base` | 0 | VA 基址（booter SEC 段 = 0x100） |
| `--crypt` | 关 | 开启 CRYPT 特性位（booter 必开——SEC 入口有 cxset/csigclr 族） |
| `--fuc4` | 关 | 切到 fuc4 变体（pre-fuc5；此时 `--crypt` 无意义） |
| `--all-offsets` | 关 | **每个字节偏移**各解一条（中项 gadget 搜索用；输出大） |
| `--from <va>` | — | 从指定 VA 起顺序解码（线性扫从 0 起在嵌入数据区会失步；trace pc 是权威锚点） |
| `--count N` | 64 | `--from` 的解码条数 |

```bash
# 规范流
falcgen dis TU102_sec_plain.bin --base 0x100 --crypt > tu102.lst
# 每字节偏移（找中项 gadget）
falcgen dis TU102_sec_plain.bin --base 0x100 --crypt --all-offsets > tu102-alloff.txt
```

输出行：规范流/`--from` 为 `<va> n=<oplen> <mnemonic operands>`，未指令字节 =
`??? … [unknown: hex]`；`--all-offsets` 的格式不同：`{off:06x} {oplen}: {render}`
（`off` 为**文件偏移**，不含 base；无 `n=` 与 `[unknown: ...]` 段）。

### 4.2 `scan` — gadget 扫描

```bash
falcgen scan <file> --base <va> [--crypt] [--fuc4] [--check <va>,<va>,...] [--dump <file>]
```

默认变体 `FUC5`（crypt 关；booter 明文须显式 `--crypt`，`--fuc4` 切 fuc4）。
前向行走分类（每偏移 ≤N 条，未知字节容忍），产出候选表；
`--check` 对指定 VA 报 HIT/miss 及其原语标签；`--dump` 全量落盘
（每候选一行：va、len、标签、**全路径**——普查形状分析的输入，
2026-11-30 穷举普查用，25–27k 候选/die × 五 die）。

```bash
falcgen scan TU102_sec_plain.bin --base 0x100 --crypt \
  --check 0x10b9,0x1f89,0xcbd,0xc95,0xe85,0x7ea4
# candidates: 25897
#   0x010b9: HIT [LCall]
#   0x07ea4: HIT [ParkSelf, LBra]
#   ...
```

标签语义：`LCall`（长调用=链汇聚点）、`DmemStore/DmemLoad/DmemImm`（DMEM 访问）、
`ParkSelf`（自旋=park 候选）、`LBra`。**新 die 的 gadget 族由此找回**（不抄钉值表）。

### 4.2b `composite` — 复合 gadget 走链（lcall 截断闭合）

```bash
falcgen composite <file> --base <va> [--crypt] [--fuc4] [--max-depth N] [--dump <file>] [--check <va>,...]
```

普查找在首个 lcall 处截断候选路径，"mpop → lcall(写叶子) → 叶子 ret 入
下一帧" 的复合 gadget 因此不可见。本命令按 interp 的精确调用 ABI（lcall
push 返回址 / ret pop / mpopaddret imm+帧槽直读）跟随调用（深度 ≤N），
对每个字节偏移核算**净帧成本**（入口帧槽到下一帧槽的 sp 推进），报告
「寄存器间址 I/O 写 + 帧槽返回」复合。`--check` 单 VA 调试（打印 end 类别
/成本/sp 操作数/全路径）。

**五 die 判决（2026-11-30，穷举普查配套）**：变量操作数写复合 = **0**；
唯一 ret-frame 命中 = AD102 服务邮箱门铃族（cost=8，固定立即数
0xd400/0x100000/0x80000，27 个为同一序列的 mid-entry 重叠解码）——
无法携带解锁写。真实写 gadget 全部 canary 守护（0x6140/0x5f50 比对），
静态路径在墙前终止——墙后只有 interp 动态执行可判（payload 均匀 canary
让比对通过，这正是 stock 链的用法）。

### 4.3 `lst-compare` — envydis 对拍（oracle）

```bash
falcgen lst-compare <plain.bin> <envydis.lst> [--base <va>] [--crypt] [--fuc4]
```

逐条对拍 `(offset, mnemonic)` 二元组（`parse_lst` 只返回这两个字段，**不比 oplen**；
`--base` 默认 0，lst 偏移按文件偏移与 `insn.pos - base` 比较），差异前 10 条打印，
零分歧退出码 0（有差异则退出码 1）。默认变体 `FUC5`（crypt 关）；`--crypt`/`--fuc4`
切换。**回归守护**：isa.rs/decode.rs 任何改动后必须重跑（五 die 全绿才算数）。

### 4.4 `run` — 窄解释器

```bash
falcgen run <file> --base <va> [--trace] [--steps N] [--sig-len N] \
            [--sig-hex XX..] [--sig-file <payload.bin>] [--break <pc>] [--no-stop-after-dma] \
            [--dmem-file <file>] [--dmem-at <hex>] [--start-pc <hex>] [--start-sp <hex>]
```

| 参数 | 默认 | 说明 |
|---|---|---|
| `--steps` | 20,000,000 | 步预算 |
| `--sig-len` | 0x10 | 种子进 meta+0x50（stock=0x10；payload 模式=0xFA00） |
| `--sig-hex` | 0xaa 填充 | 签名缓冲内容（hex 字节流） |
| `--sig-file` | — | 签名缓冲从文件读（64000B payload 超命令行上限；synth --out 产物直接可喂） |
| `--trace` | 关 | 全指令 trace（stdout，量大——重定向后 grep） |
| `--break` | — | 执行到 PC 前停（帧链抓取点） |
| `--no-stop-after-dma` | 关 | 关闭"首个触栈签名 DMA 后快照"的默认停车（继续跑到 halt/断点） |
| `--dmem-file <file>` | — | 链式回放覆盖：把文件字节预载进 DMEM，跳过 seed/meta 流程（不装 host_buffers），直接 `run` 并打印 `chain replay:` 摘要 |
| `--dmem-at <hex>` | 0x600 | `--dmem-file` 的 DMEM 目标偏移（越界断言） |
| `--start-pc <hex>` | 0x100 | 覆盖起始 PC；**仅与 `--dmem-file` 同用时生效**（`Interp::new` 默认 `SEC_ENTRY=0x100`） |
| `--start-sp <hex>` | 0xfffc | 覆盖起始 SP；**仅与 `--dmem-file` 同用时生效**（默认 0xfffc） |

**输入形态注意**：interp 从 **SEC 入口 VA 0x100** 起步（`SEC_ENTRY=0x100`，
`Interp::new()` 的 pc=0x100、sp=0xfffc）；NS 桩**不被模拟**（其职责=加载 SEC 段，
输入已假定完成）。因此可直接喂 `sec_plain.bin --base 0x100`（`off = pc - base`）；
只有 base=0 的整镜像测试才需拼接 `image_dbg[..0x100] + sec_plain`（让 SEC 段落在
VA 0x100）。直接以 base 0 喂 sec_plain 会把 VA 0x100 对到段中段。

**内置环境模型**（全部从 booter 自身代码逆向，改动需 trace 实证）：

- WprMeta 种子于 DMEM 0x400（TU102 11-GiB 自洽布局；meta 校验链 0x89/0x8a/0x91… 依赖它）；
  种子快照进 `meta_page`——**TU102 流程的 meta 回读走 XDMA（xdld dst=0x400）**，
  非签名页 XDMA 装载默认传零曾把种子清成 0 → 0x89 magic 失败
  （2026-11-30 修复：dst=0x400 装载交付 meta_page）
- 服务邮箱（IO 0xd000-0xd500）：0xd000=就绪位 0x1c0000、0xd100=提交、0xd200=写载荷、
  0xd400=门铃/ack、0xd500=响应值（per-id 种子在 `seed_meta_sig_len`）
- PRI 读服务（0xf27）：IO 0x1c100=行选、0x1c000=触发（f1 读/f2 写）、0x1c200=行数据
- PTIMER（I[0xb00]/[0xc00]）：按步数单调时钟——冻结 0 曾让描述符遍历的超时环死锁
  （2026-11-30 修复）
- fuse 行表（0xa00 状态、0x21434/0x118128/0x118234/0x20800/4、0x1fa81c-28 WPR2/FRTS 活值…）
- XDMA：$xdbase 页基址 + xdld/xdst 0x100B 块 + xdwait 完成；快照 = sig-page（xdbase=6）
  且触及 0xff00+；**越出模型 DMEM 的目标窗（TU102 RM 装载的 xdbase 派生 0xdf8xx）
  按 `xdma_dropped` 计数并打印在 run 摘要**——静默丢弃改为可见

**TU102 深流程边界（2026-11-30 定谳）**：meta 校验全过（0x89 消失）→ RM 装载
13.8M 步 → **预期值阶段退出，状态 1**——0xd500 响应被 `0x7b6d` 比对器与
meta 派生期望值对账，常数种子过不去；推进需要按 meta 派生每 id 响应
（有界后续）。`tests/replay.rs`（env 门控 `FALCGEN_SEC_DIR`，`#[ignore]`，
release 下 `cargo test --release --test replay -- --ignored` 显式跑）把这条
包络钉成回归：>1M 步 + 出口状态 1 双断言。sig-DMA 触栈快照（认证几何包络）
在 TU102 上暂不触发——装载窗在模型 DMEM 外，见 `xdma_dropped`；GA 线流程
不受影响。

**输出**：`halted/reason/steps` + DMA 副本表 + 栈尾 dump（非零词，带 canary/imem-range 标注）
或 IO 写尾表。

```bash
# 全流程（13.8M 步级）
falcgen run TU102_sec_plain.bin --base 0x100 --steps 50000000
# 帧链抓取：停在签名 DMA 调用点，栈尾即活帧
falcgen run TU102_sec_plain.bin --base 0x100 --steps 50000000 --break 0x39bb
```

**判读**：`reason=exit` + SCRATCH0（IO 0x1000）状态码 = booter 自身判定；
常见码：0x1c 输入拒绝族、0x91 WPR2 1MiB 窗口、0x73 L2 熔丝 vs fbSize、
0x1d 描述符块头、0xb 使能位、0x47 canary-mismatch park。**trace 是唯一裁判**——
状态码只指认"哪个检查"，`--trace` 才给"为什么"。

### 4.4b `sim` — 全执行流程打印（四族，按架构选）

```bash
falcgen sim --family <16|20|30|40> --payload <file> [--sec-dir <dir>] [--full-flow] \
            [--steps N] [--out <file>] [--break <pc>] [--no-imem] [--no-dmem-dump] \
            [--start-pc <hex>] [--start-sp <hex>] [--r0/--r1/--r3/--r9 <hex>] \
            [--param <id>=<value> ...] [--stall <id> ...] [--stall-reads-after <n>]
```

`run` 的封装升级版：按**架构系列号**自动选族、加载资产、识别 payload 语法、
打印**整个 falcon 执行流程**——静态 IMEM 反汇编 + 初始 DMEM + 逐步
（汇编 + r0–r15 全 16 寄存器 + sp + flags + preds + 每条 DMEM 写 / IO 读写 delta）
+ 最终 DMEM + 解码后的 PRI 写链。`--family` 映射：16→tu11x、20→tu102、30→ga102、
40→ad102（也收族名/ die 名 tu106/ga106/ad107）。资产从 `--sec-dir` 或
`FALCGEN_SEC_DIR` 读（TU102_run.bin；其余族 image_dbg[..0x100]+sec_plain 拼接）。

| 参数 | 默认 | 说明 |
|---|---|---|
| `--payload` | 必填 | synth --out 产物（64000B）；语法自动识别 |
| `--full-flow` | 关 | 走 SEC 入口全流程道（见下）；默认走链式 replay 道 |
| `--steps` | replay 5M / full-flow 50M | 步预算 |
| `--out` | stdout | trace 落文件（量大：6 写链 ~5 万行，328 写/全流程 ~百万行） |
| `--no-imem` / `--no-dmem-dump` | 关 | 跳过静态 IMEM 反汇编 / 全量 DMEM hex dump（只留 trace+摘要） |
| `--start-pc/--start-sp/--r0/--r1/--r3/--r9` | 自动 | 覆盖检测到的入口契约（异形 probe 用） |
| `--param <id>=<value>` | 无 | 向 `ip.param_values` 种入 secure-service 响应（可重复）。链式 replay 道不跑 `seed_full_flow`，凡完成段会读服务表头的终端须显式 seed——**TU11x 六写 stock 完成段（0x7E62→`lcall 0xD66`）必须 `--param 0x8e04=1`**，否则 D66 读到 0 按表头校验拒绝（status `0x1A`，停在 `0x7E7C exit`） |
| `--stall <id>` | 无（可重复） | 让该 id 的读型 service 查询永不提交门铃（`0xd400`）：booter 响应轮询无限自旋，PTIMER 冻结使超时环无法救场。复现 #286（TU11x 0x7E62 终端在硅上 5 s 不 HALT 但 replay 绿）的 BOOT_DIRECT 无外部 ACK 形态。注：`0x8e04/0x8e14/0x8e18` 写型释放 id 也被 park 与完成终端同时查询，单个 `--stall` 复现自旋形状但不 completion-specific（完成终端的额外释放遍历 + `0x8e18` 写才是） |
| `--stall-reads-after <n>` | 无（u32::MAX=从不） | 第 N 次（1-based）读型 service 提交**之后**的读型提交永不提交门铃——模拟公共尾部级联读有应答、stock 完成释放路径的额外读饿死；`0` = 全读饿死 |

**两条道**：

- **链式 replay（默认）**：payload 预载 DMEM 0x600，从该语法的劫持入口直接跑
  ROP 链到 halt。入口契约由 `src/sim.rs::detect_lane` 从 payload 自身字节识别
  （fill 众数字 + 派发字），与钉死测试 harness 逐位一致：
  - tu102：fill 0xCBD→pivot（pc 0xCC8/sp 0xF950）；fill 0x4A7 且 [0xF938]=0x6140
    →six FF38-$r3（pc 0x10B9/sp 0xFF50，r0/r1 从入口帧 0xF944/0xF940 读）；
    否则 six FF40-$r2（r0/r1 从 0xF948/0xF944 读；r3 未种 fill → 硅上
    canary fail，仅作历史复现）。four 同 FF38。
  - tu11x：six/four/four-d27 均场证 **$r3 入口**（r3@0xF938、V1@0xF940、
    A1@0xF944、pc@0xF94C；pc 0x10B9/sp 0xFF50）。**six 的终端是 TU116
    stock 完成块 `0x7E62`（2026-12-03 起），须配 `--param 0x8e04=1`**（见上表；
    seeded 后跑满 7,337 步到 `0x7EC6 exit`，mbox0=5 仅记录）；four 走自带
    `0x1F89`/`0x7E9A` 终端；其 service 流量含 0x8E04 表头读
    `(0xD100,0x18E04)` 与门铃 `(0xD400,0x100000)`（`recipes6_probe.rs` 断言，
    不 seed 仍 clean exit）；只有 **four-d27** 跳过表头：走写型 `0xD27`
    终端（`0x8E18`/`0x8E08` 两笔 submit → `0xCBD` → `0x1CDD` → exit），
    `--stall-reads-after 0` 全读饿死仍 halt（667/1047 步）**。**2026-12-09
    盲区修复**：FF40-$r2 布局（0xF938 留 fill）在硅上 r3=fill → canary fail
    （mbox0=0x47，0x7B9E 自旋）；`detect_lane` 现按 `w(0xF938)` 取 r3，
    默认复现该失败，0.3.3 的载荷全部重锚 $r3 入口。
  - ga102：[0xF950]=0x1110→six（pc 0x1156/sp 0xFF3C）；否则 token/pivot（pc 0xD44/sp 0xFF3C）。
  - ad102：[0xF950]=0x257E→six/four（pc 0x25C4/sp 0xFF3C）；否则 token/pivot/dive（pc 0x33FC/sp 0xFF40）。
  四族六写链 + pivot/token 道**实测全绿**（见下验证）。
- **`--full-flow`**：从 SEC 入口 VA 0x100 起步，用 TU102 meta/fuse/邮箱种子，
  payload 经签名 DMA 交付，跑原厂 booter 流进劫持。**TU102 边界如实报告**：
  13.8M 步后 expected-values 阶段 `reason=exit`、mbox0=0x1（常数响应过不去
  meta 派生对账，见 §4.4 深流程边界）——payload 劫持在此模型下不 engage，
  trace 里的 triplet 是 booter 自身熔丝写而非载荷链。GA/AD/TU116 无全流程种子，
  同种子跑会在各自首个 meta/fuse 检查处停，trace 指认边界。推进过 expected-values
  需要 meta 派生响应建模（有界后续，非本命令范围）。

**IMEM 说明**：falcon 哈佛架构 IMEM 运行期只读、永不改——故开头 dump 一次
（全静态反汇编），不存在"逐步 IMEM 状态"。逐步变化的是 DMEM（写 delta）与寄存器。

**pivot 容量验证（2026-12-03，sim 实测）**：

| 模式 | 硅片 | interp sim | 判读 |
|---|---|---|---|
| GA102（30 系）59 写 pivot-cycle | 59/59（GA106 attempt B6，WITNESS 0xc0de2019，`--cycle-base 0xC0DE_2000`） | **59/59 全绿** + cleanup 尾部；`--cycle-base 0xC0DE_2000` 时末写 0xc0de2019（公式 `base+((count-2+phase)%period)` = 0xC0DE2000+25；默认 base 0xC0DE_1000 时为 0xC0DE1019） | interp 复现硅片容量 |
| TU102（20 系）328 写 pivot-cycle | 328/328（attempt10，CANARY-PRE 0xc0de101d） | **~29 写后终止**（一个 cycle 周期）；pivot-cycle 20→22/22 绿 | interp writer-body 模型缺口（~pitch 30 stall，文档既有）；均匀 0xCBD 值的 plain pivot 道钉死 150（chain_replay），cycle 值模式更早暴露缺口 |
| AD102（40 系）pivot | 无 | 无 pivot 道 | census 封闭：无 mov-sp 载体、五道墙（含硅片对齐墙）；**59 写容量属 GA10X 非 AD10X** |

**结论**：sim 是 interp 的忠实窗口——它如实暴露模型既有上限（TU102 writer 深度、
全流程 expected-values），不掩盖、不伪造绿。生成器几何上 admit 328、硅片已证；
interp 复现到其模型容量为止。`tests/sim_lane.rs` 把 lane 检测（无资产单测 8 条）
与检测道 walk（env 门控 2 条）钉成回归。

```bash
# 20 系六写链全执行流程（落文件）
falcgen synth --family tu102 --gate six --out p.bin
falcgen sim --family 20 --payload p.bin --out trace.txt
# 16 系六写 stock 完成继承：须 seed 0x8e04 服务表头（否则 D66 拒读 0x1A）
falcgen synth --family tu11x --gate six --writes 0x409650=0xffffffff,0x409664=0x88888888,0x40966c=0x8,0x1fa828=0x0,0x1fa824=0x1ffffe00,0x1488=0xc0de0001 --out p16.bin
falcgen sim --family 16 --payload p16.bin --param 0x8e04=1
# 30 系 59 写 pivot 验证（--cycle-base 0xC0DE_2000 下末写/见证 = 0xC0DE2019）
falcgen synth --family ga102 --gate pivot-cycle --cycle-count 59 --cycle-base 0xC0DE_2000 --out ga59.bin
falcgen sim --family 30 --payload ga59.bin --no-imem --no-dmem-dump --steps 3000000
# TU102 全流程（SEC 入口→expected-values 边界，~1.7 分钟）
falcgen sim --family 20 --payload p.bin --full-flow --no-imem --no-dmem-dump --out ff.txt
```

### 4.5 `synth` — payload 合成

```bash
falcgen synth [--family tu102|tu11x|ga102|ad102]
              (--writes <addr>=<val>[,...] | --gate ss |
               --gate pivot [--writes ...] |
               --gate pivot-cycle --cycle-count N [--cycle-period P] [--cycle-phase S] [--cycle-base HEX] [--cycle-target HEX] |
               --gate six [--writes <addr>=<val>,... (1..=6)] |
               --gate four --writes <addr>=<val>,... (1..=4) |
               --gate four-d27 --writes <addr>=<val>,... (1..=4) |
               --gate bar1 --bar1-size <GiB> |
               --gate cmp40hx | --gate cmp-gen3 | --gate 40hx)
              [--marker <hex>] [--golden <file>] [--out <file>]
```

- `--writes`：写链（十六进制，`addr=value` 逗号分隔；无 `=` 视为 value=0）。
  **写链 = 唯一政策输入**，顺序 = 执行顺序。与 `--gate` 互斥（pivot/six/four/
  four-d27 除外：它们的写链参数化各自的结构帧；`four`/`four-d27` 的 `--writes`
  更是必填——缺省 exit 2）。
- `--gate ss`：各族出厂解锁链预设（tu102：FEAT PLM 0x409650 + WPR2_HI=0；
  **tu11x：四门 64 KB 标准金标 `56e5addb…`**——DEBUGCTRL_PLM / FLOORSWEEP_PLM /
  XVE_B_PLM / XP3G_PLM0 四写，`$r3` 入口 + 写型 0xD27 终端；loader 随后走
  宿主易失 fuse-shadow Row-0/1 re-sense + clean post-Gen3 FLR，四门保持 OPEN；
  下游 cmp30hx-unlocker 实测路径；ga102：0x823804 单写；**ad102：默认金标
  `703f922c…`——FEAT_PLM 0x823804 + XVE_PLM 0x88ff4 + RECONFIG_PLM 0x8200d8 + FEAT_PLM_0 0x823800 + XVE_D4_PLM 0x88fec + XVE_D0_PLM 0x88fe8
  六写文法**（六笔唯一写 + marker 0x67b00001；
  同时服务 SS、40 系 OVR race、XVE/ReBAR、ECC 与 SR-IOV，不再需要独立 feat-only 标记）。
  四个预设的产物被 `tests/goldens.rs` 钉死在四张 pinned SHA 上逐字节验收
  （b0ec9029 / 56e5addb / 2a0aa1f8 / 703f922c；历史 AD102 四写链 44c36b2d
  仍由 `synth_ad102` + 字面四写复现并保留 golden 断言。历史值：tu11x 旧
  `a09fd699` 两写 SS 链 EFI-green 但 Windows RED；e33c2c23 stock 终端因读型
  doorbell 饥饿为 FIELD-DEAD）。另有 20 系默认 12 写全门载荷 `91065d95…`
  （`preset_tu10x_default()`，第五张 pinned SHA，见下方 TU10x 默认说明）。
- `--gate four` / `--gate four-d27`：N-stop 4 写范式（2026-12-09 恢复 CLI）。
  `four` 覆盖 tu102/tu11x/ad102，用各族自带 stock 终端；`four-d27` 仅 tu11x
  （二者 `--writes` 必填，1..=4；缺省 exit 2），
  在 4 写头寸里跑**写型** `0xD27` release（两笔 `0xB9C` fire-and-forget submit：
  `0x8E18←0`、`0x8E08←0xC2`）→ `0xCBD` → `0x1CDD` → `exit`，不读 `0x8E04`
  表头、不等 `0xCCB` ACK——全读饿死仍干净 halt。**2026-12-09 现场回卷**：
  0.3.2 的 FF40-$r2 入口（`0xF938` 留 fill）在 TU117 上 r3=fill → canary
  fail（`mbox0=0x47`、`plm=0xffffff8f`、不 halt）；0.3.3 起重锚到场证
  **$r3 入口**（r3@`0xF938`、V1@`0xF940`、A1@`0xF944`，与 V67 fill-sled
  同布局）。**TU11x 当前标准金标 = 四门 `--gate four-d27` 固定写链
  `56e5addb…`**（DEBUGCTRL_PLM / FLOORSWEEP_PLM / XVE_B_PLM / XP3G_PLM0，
  2026-12-29 起；下游 cmp30hx-unlocker 实测路径，loader 走宿主 fuse-shadow +
  clean post-Gen3 FLR）。历史：two-d27（PLM+WPR2_HI）`a09fd699` 为 2026-12-09/10
  EFI-green 金标（TU116 21c4 入口 4/4 + 干净 halt + PLM/SS/WPR2/canary 全绿，
  TU117 同样开火+释放；但 Windows 驱动拒绝——旧路线开题）；four-d27
  （PLM+SS0+SS1+WPR2_HI）`65688370` 仅 sim 绿、未上硅。
  `detect_lane` 的 FF40 分支已改为如实取 `r3=w(0xF938)`，sim 默认复现 canary-fail。
- `--gate cmp40hx`（别名 `40hx`、`cmp-gen3`）：仅 tu102；CMP 40HX
  （`10de:1f0b`）**全解锁（SS+Gen3）默认六写 payload**——TU10x six-stackpivot
  文法（FEAT_PLM open 供宿主 selector 阶段写 SS0/SS1；`DEBUGCTRL_PLM`/
  `XVE_B_PLM`/`XP3G_PLM0` open；WPR2 HI/LO down；无 SS0/SS1、无 FEAT close、
  不开 `FLOORSWEEP_PLM`，不含 TPC/RT-TTU/speed-select/DEVID）。产物 SHA-256
  `237cb5b0…`，被 golden 与 loader pin；宿主阶段与范围见
  [cmp-fuse-shadow.md](cmp-fuse-shadow.md)。
- **20 系默认全门（2026-12-25）**：`synth_tu10x_default()` /
  `preset_tu10x_default()` 产出 12 写（`FEAT_PLM` + `SS0` + `SS1` +
  `DEBUGCTRL_PLM`/`XVE_B_PLM`/`XP3G_PLM0`/`FLOORSWEEP_PLM` + 3 个 PMGR PLM 门 +
  WPR2 HI/LO），SHA-256 `91065d95…`，作为 loader 的 20 系默认
  `v67-tu10x-four-plm.bin`（制盘 `-Tu10xPayload all-gates` 默认）。旧
  `--gate ss`（`b0ec9029…`，FNV-1a32 `0xeaaacf5a`）保留为历史金标、
  `build_pinned_tu102_ss` 对照与制盘 `ss` 保守选项；`assets generate-tu10x
  --golden all-gates|ss` 可输出任一金标，但 `tpc_unlock`/`tpc_lock` 需要
  `all-gates`。
- `--gate aon-all`（仅 ga102，2026-12-31；2027-01-02 实机验证 #660 的 42 写版本已按 #686 修复）：GA102 默认 44 写 PLM-only all-AON 金标，SHA-256 `632b6828…`、FNV-1a32 `0x96010201`。全部 44 写都是 PLM 门 `<- 0xffffffff`：10 核心 = `FEAT_OVR_PLM 0x823804`、`FEAT_PLM_0 0x823800`、XVE C/D4/ED0/D0 (`0x88ff8/8fec/8ed0/8fe8`)、XVE_B/fe4/D8/ff4 (`0x88ab4/8fe4/8ff0/8ff4`)；34 扩展 = FEAT tail `0x823b00..1c`（`0x823b00` row-remap、`0x823b04` GFX_SPEED_SELECT、`0x823b08` KFUSE、`0x823b0c`/`0x823b10` GPC reshift、`0x823b18` MEMQUAL、`0x823b1c` SECURITY_MONITOR；`0x823b14` 原厂 open 故省略）、XP3G_PHY `0x8e1b0..ec` (16)、PTRIM_SYS 8、NV_P2P `0x13affc`、PTRIM_GPC `0x136ff0`、PMGR `0x00e5c4`。不含任何非 PLM 值：SS0/SS1 与 Quadro 由 loader 在 FEAT 门打开后按配置写（`quadro = false` 生效），witness `0x1480=0xc0de7778` 已移除；也不写 SRIOV/ReBAR/ECC/row-remap 值。末尾 writer 保留 PR #479 的 SE mutex 3 动态释放 + `0x81EE` 干净退出。现为 GA102 默认载荷（制盘 `-Ga102Payload aon-all` / `--ga102-payload aon-all` 默认）；历史 #660 42 写实机验证（`136f4a1d…`，42 写执行、witness 命中、40/42 精确读回）作为参考保留；新 44 写链以每次读回为准；历史 1 写 `2a0aa1f8…` 仍可显式选择。
- `--gate bar1 --bar1-size <GiB>`：AD102 BAR1 构造（仅 ad102）。尺寸走
  **2^n 尺寸表**（64MiB<<i：TU106 0x02=256MiB、AD102 0x9=32GiB、0xa=64GiB 三点
  交叉验证；CYA=(index-4)<<3 两点拟合）。**只有 64G 有实证**（marker 0x67b00004
  产物 = cf3566d0，八卡工件）；其余档产 manifest 标 UNPROVEN。
- `--marker`：仅 ad102 四写/bar1 路径（唯一带邮箱 marker 的载荷）；bar1 门默认
  0x67b00004；`--gate six` 拒收（它的完成 marker 是结构常量）。
- `--golden`：对照物（不入库！）；逐字节比对，差异报前 8 处（带 DMEM 偏移）。
- `--out`：写出产物（同样不入库），并落 manifest 侧车 `<out>.manifest.txt`
  （写链、marker、预期读回、前置条件、UNPROVEN 标记）。

**写数预算（机械边界）**：链帧必须落在 chain_base 与 tail_base 之间（Turing
文法 (0xff80-0xff50)/0x18=2），GA/Ada put-list 模板容量即上限——
tu102=2、tu11x=4（四门标准金标 `56e5addb…`，`$r3` 入口 + 写型 0xD27 终端）、ga102=1、
ad102=4（传统 `--writes` 四写链）/ 6（`--gate ss` 六写文法，默认金标 `703f922c…`）。
超预算硬拒并打印全表（含各族 gate 车道）。

**payload 模式矩阵（2026-11-30 定稿；每格命令均已实跑验证，replay/硅证据见注记）**：

| 系 | 家族（文法） | 传统模式 | recipes 六写 `--gate six` | pivot `--gate pivot` |
|---|---|---|---|---|
| 20 系 | tu102（TU10x） | **2 写**；b0ec9029 金标（attempt3 时代 FIELD-PROVEN；attempt12-15 时代窗口文法对本机派发栈深漂移敏感，台架现役推荐 pivot） | **6 写：FF38-$r3 + stockflow 终端（历史预设 six-stocktail，CLI 已退役）FIELD-GREEN 2026-12-02**（round #9 硅片：WITNESS 终值对 `0x1488=0xc0de0003` + mbox0=0 + HALT）；**真 PLM/SS 写集 2026-12-02 loader-GREEN（六写读回 + HALT）但 Windows GSP 拒收**（级联 TDR 洗回厂）；同日 B 轮同栈换 10 写 pivot 载荷被接受 → **small×GSP 几何排除，六写终端是变量**；B' 轮（pivot-6w-nofill `f7cd0778`，完整 `0xD27` 收尾）**系统内绿** → 写集与 `0xD27` 终端均被接受。**`six-stackpivot` FIELD-GREEN 2026-12-03**：FF38 派发逐字节保留（与失败轮 47876 字节同前缀、68 字节差异全在终端区），第六写搬 CMP50 二次栈（DMEM 0xC100），端块补全 `0xD27` 四笔 PRI 清理 + `0x1CDD`/`0x7C43` 阶梯 → loader 全绿 + **Windows GSP 接受**（**H2 定谳：stocktail 缺 `0xD27` 是唯一根因**）；interp 绿（`recipes6_probe::synth_six_tu102_stackpivot_replays_green`）；[evidence](evidence/tu106-six-stackpivot-1203/report.md)；**`--gate six`（tu102）= 该六写 + pivot 终端嫁接版（2026-12-03 起默认，无其他 flag）**；旧 0x6521 级联退役（FIELD-FAILED，勿用）；**4 写范式 `--gate four`（2026-12-02；CLI 2026-12-09 恢复）**：N-stop 六写法停在第 4 写 + b0ec9029 金标自带终端（0x802F plain ret → 0x7EA4 = 0xCCB PRI 清理 → 0x1CDD → 0x7C43；无 pivot/无倒跳/无二次栈），**FIELD-RED 2026-12-02**（四写全落，但 0xCCB selector-3 读回对 held service slot 不符 → mbox0=0x35、0xD27 release 未跑 → Windows GSP 拒收；interp 已修：held 0x8E0C..=0x8E18 读非零、write-type release 清零，回放=0x35） | **2..=328 写，FIELD-PROVEN**（CMP50 stockflow attempt5/9/10/14；固定窗口前缀 FEAT+SS0，用户写链填次级槽/pitch 栅格） |
| 16 系 | tu11x（TU116/117） | **4 写标准金标 `56e5addb…`（2026-12-29 起）**：四门 DEBUGCTRL_PLM / FLOORSWEEP_PLM / XVE_B_PLM / XP3G_PLM0，场证 `$r3` 入口 + 写型 0xD27 终端；下游 cmp30hx-unlocker 实测路径（loader 宿主 fuse-shadow Row-0/1 re-sense + clean post-Gen3 FLR；四门保持 OPEN，Windows 接受）。历史：**a09fd699 两写 SS 链（2026-12-10，EFI-green）**：FEAT_PLM + WPR2_HI，TU116 21c4 入口 4/4 + 干净 halt + PLM/SS/WPR2/canary 全绿（[evidence](evidence/tu116-21c4-d27-1210/README.md)），但 Windows 旧路线拒绝（legacy 死锁 / GSP Code 43）；e33c2c23（0x7E62 stock 终端，2026-12-03）读型 doorbell 饥饿 FIELD-DEAD；c79208ac（0x7E9A park）跳过 D27 释放、OS 全拒 | **6 写，replay 全绿 / FIELD-UNPROVEN**（0.3.3 起重锚 **$r3 入口**；原 TU102 v3 FF40-$r2 契约被 #286 证伪；终端仍 **FIELD-DEAD**——stock 完成段读型 doorbell 饥饿）+ **TU116 stock 完成块继承（2026-12-03 起）**：frame 6 pc 落 `0x7E62`，块首 `lcall 0xD66` 自降 sp → D66 的 `0x24` 帧（canary `0xFFD8`/return pc `0xFFDC`）在 DMEM 顶内闭合 → 原生 PRI 释放 `0x8E04`/`0x8E18`/`0x8E08` → `0x14CE`/`0x7EE6` → `0xCCB` 成功直落 `0xD27` → `0x1BDC` → `0x1CDD`（mbox0=5，loader 判据不看它）→ `0x7EC6 exit`；interp 绿：7,337 步 / 78 IO（`recipes6_probe::synth_six_tu11x_replays_green`）；复现 `falcgen sim --family 16 --param 0x8e04=1`（chain-replay 不跑 `seed_full_flow`，表头不 seed 则 D66 拒读 status `0x1A`）；旧 Cascade（frame 6→`0x7E9A` 尾巴）退役——它跳过 `0xD66`/`0xCCB`/`0xD27` 整段释放，是 TU116 版 stocktail；**six-stackpivot 在 TU116 仍不可移植**（无 sp-load gadget：除 0x104 入口 `mov $sp $r9` 外，TU102 的 0x64C6/0x64D4/0x64DE/0x64EC `mov sp,r6` 无对应）；**16 系台架卡已就位待首秀**；[分析](research/six-terminal-inheritance-2026-12-03.md)；**4 写范式 `--gate four`（2026-12-09 恢复 CLI）**：N-stop 六写法 1..=4 + TU116 自带 park 终端（0x1F89 shuffle → 0x7E9A 清理 → exit），无 pivot/无倒跳，interp 绿，FIELD-UNPROVEN；**`--gate four-d27`（2026-12-09 新增，tu11x 专属；0.3.3 入口重锚）**：**场证 $r3 入口**（0.3.2 的 FF40-$r2 被 #286 硅轮证伪：r3=fill → canary fail、mbox0=0x47、plm 未落地、不 halt）+ **写型 `0xD27`** 释放终端（两笔 `0xB9C` fire-and-forget submit：`0x8E18←0`、`0x8E08←0xC2` → `0xCBD` → `0x1CDD` → exit），跳过 D66 表头读与 CCB ACK——全读饿死仍干净 halt（667/1047 步）；two-d27（`a09fd699`）与 e33c2c23 写集逐字相同，用于切开 #286 的 Q1/Q2（e33c2c23 的 0x7E62 stock 完成段在 TU117 硅上 5 s 不 HALT、loader ETimeout 原厂态交棒）；0.3.3 起 `detect_lane` 的 FF40 分支如实取 `r3=w(0xF938)`，sim 默认复现 canary-fail；**2026-12-29 起 `--gate ss` 即输出四门标准金标 `56e5addb…`**（下游 cmp30hx-unlocker 实测路径：payload 四门开 → loader 宿主 fuse-shadow Row-0/1 re-sense + clean post-Gen3 FLR，四门保持 OPEN） | **0：census 四路关闭**——无 `mov $sp` 载具（stockflow 不可行）、无大 \|imm\| 单跳、负 imm 全奇净步距（-0x27/-1/+15，对齐墙类）、对齐正步距最大 +0xAC 跨不过 0x000-0x600 非控区（wrap 语义未证亦无需证） |
| 30 系 | ga102（GA 线） | **默认 44 写 PLM-only all-AON 金标 632b6828**（#686 修复；历史 42 写 136f4a1d #660 已退役；历史 1 写 2a0aa1f8 任意 A/V） | **6 写，FIELD-PROVEN**（GA106 B5：canary-pre 6/6） | **2..=59 写，FIELD-PROVEN**（GA106 B6：depth59 59/59 满走精确命中；writes[0] 结构性固定 = PLM flip，writes[1..] 自由） |
| 40 系 | ad102（Ada） | **传统恰 4 写**；44c36b2d 为 gpu-unlock-ada 历史金标（AD106 三台硅 + family 粒度；bar1 预设同容量）；**默认 `--gate ss` = 6 写 FEAT_PLM+XVE_PLM+RECONFIG_PLM+FEAT_PLM_0+XVE_D4_PLM+XVE_D0_PLM 金标 `703f922c…`**（六笔唯一写 + 0x67b00001 marker；旧 feat-only 标记退役） | **6 写，FIELD-PROVEN**（AD107 G614JV 首发三证全中；0x256F 系直入文法逐构建重推导——recipes 原版移植按发布即坏，probe 钉死）；**4 写范式 `--gate four`（2026-12-02；CLI 2026-12-09 恢复）**：N-stop 六写法 1..=4 + Ada 自带 stock 终端（0x7A02 marker gadget → 0x31B5 发布 0x67b00001 → 0x771E exit；终端帧 DMEM 0xFF9C），无 pivot（40 系本来也没有），interp 绿（4 写 + marker + reason=exit），FIELD-UNPROVEN | **0：五墙终局**（设计四墙 + 硅对齐墙 EXCI=0x00acd59c，docs/pivot-research.md §6） |

矩阵命令（写链一律自由 A/V；六写 1..=6 条不足重复末项 = kmod 批量语义）：

```bash
# 传统模式（预算内任意写链；超预算硬拒并打印全表）
falcgen synth --family tu102 --writes 0x409650=0xffffffff,0x1fa828=0x0
falcgen synth --family tu11x --writes 0x409650=0xffffffff,0x1fa828=0x0
falcgen synth --family ga102 --writes 0x823804=0xffffffff
falcgen synth --family ad102 --writes 0x1fa7cc=0xfffff0ff,0x9a0148=0xffffffff,0x1fa7c4=0xffffffff,0x823804=0xffffffff  # 历史四写链（44c36b2d）
falcgen synth --family ad102 --gate ss   # 2027-01-02 默认金标 703f922c（FEAT+XVE+RECONF+FEAT_PLM_0+XVE_D4+XVE_D0 六写文法）

# recipes 六写
falcgen synth --family tu11x --gate six --writes 0x409650=0xffffffff,0x409664=0x88888888,0x40966c=0x8,0x1fa828=0x0,0x1fa824=0x1ffffe00,0x1488=0xc0de0001  # 16 系：六写 + stock 完成块 0x7E62（lcall 0xD66 自降）；interp 绿，待台架首秀
falcgen synth --family ga102 --gate six --writes ...   # 30 系：B5 实证
falcgen synth --family ad102 --gate six --writes ...   # 40 系：G614JV 实证（stock marker 0x67b00001 结构性）
falcgen synth --family tu102 --gate six --writes 0x409650=0xffffffff,0x409664=0x88888888,0x40966c=0x8,0x1fa828=0x0,0x1fa824=0x1ffffe00,0x1488=0xc0de0001  # 20 系六写默认 = 六写 + pivot 终端嫁接版：FF38 派发不变 + 二次栈第六写 + 完整 0xD27 清理；FIELD-GREEN 2026-12-03（loader 绿 + GSP 接受）

# pivot 任意写
falcgen synth --family tu102 --gate pivot --writes A=V,...                  # 2..=328
falcgen synth --family ga102 --gate pivot --writes 0x823804=0xffffffff,...  # 2..=59
falcgen synth --family ga102 --gate aon-all --out v67-ga102-aon.bin         # 默认 44 写 PLM-only AON 金标（#686 修复；SHA 632b6828…）

# 辅助仪器
falcgen synth --family tu102 --gate pivot-cycle --cycle-count N   # 深度仪 11..=328
falcgen synth --family ga102 --gate pivot-cycle --cycle-count N   # 深度仪 3..=59（B6 满走精确命中）
falcgen synth --family ad102 --gate bar1 --bar1-size 64           # BAR1 2^n（64G = 八卡实证）
```

**六写车道注记**：**见证寄存器 = 0x1480/0x1484**（与 loader 的 canary 寄存器
同址——`CANARY-PRE` 行与新 EFI 的 `POST-BOOT: WITNESS (pre-FLR)` 行都读
它）；必须在 **FLR 前读**（scratch 在 walk 后数秒被 booter 自身清理擦除，
B2/B4 的零 = 读晚 2.4s 的擦除竞态伪影，非未投递）。判别式首秀惯例
（AD107 先例）：第一发用递增见证写（零门写），走链健康三证全中后再上
真门链。

**GA10x 车道注记**：3060（10de:2504）上 PLM 过 FLR 存活（AON），宿主侧
SS0/SS1 补写（loader 内建）即完成解锁；no-FLR 模式 = **legacy 与 GSP
两模式均被驱动拒绝**（B7 定谳：已发射的 heavy-secure SEC2 只能被 FLR 或
断电停止；GSP 腿为 2026-12-10 台架补测），仅取证用。

**TU102 pivot 注记**：CMP50 stockflow 逐字生成器（fill=0xCBD + 159 词显式
表，金标钉 0c65b775）——链内容 FEAT 开 → SS0 → pivot（pop-r0-r6 载
r6=0xC100 → 0x64EC mov $sp $r6）→ 次级栈（SS1/relock/XP3G×4/WPR2/SEC2
解保护）→ INV_INS 自毁停机。relock 尾 = 驱动看到 stock PLM（交棒接受度
解）；终态 PLM=0x8f + SS 锁存 = 合法解锁形。十写不关门链 = 原 `--gate pivot-10w`
预设（CLI 已退役），内容：SS1 / WPR2 HI 清 + LO 恢复冷值 / SEC2 解保护×2 / 五枚 SW_SCRATCH
标记，无 relock 尾；2036fd08 = attempt7/8 的 H 载荷——**attempt8 legacy 系统内接受；
attempt7 GSP 仅交棒级证据（无系统内 ssdiag），2026-12-02 勘误**）。
参数化：≤10 写与金标逐字节一致；**>10 走 pitch 栅格拼接**（续接点
V10+0x30=0xBCFC，非 0xBD00，差 4 字节相位即死；12 词模板每 0x30 续写，
尾块整体上移；几何容量 328 = 0xF910 窗口下界；回放实证 150 写，150-328
= interp 读回粗糙区，manifest 按写数打印 proven 级别）。WPR2 HI 清 + LO
恢复冷值为槽位原生对——TU11x 交棒方向（#246/#280）可直接组合。

**TU11x 交棒 caveat**：580.x GSP-RM 在 TU11x 上两种形态都拒 PLM-open 交棒
（#246）；relock 尾写的是出厂值 `0xffffff8f`（`0xffffffef` 是写后读回的硅
sticky、逐板可变，见 main.rs manifest 提示），relock 形仅 TU102 实证
（#103/#240）——16 系 SS 解锁
的驱动接受度 = 台架头号观察点；six-witness 判别式（零门写）不受影响。
"`--gate ss`" 是与金标对拍的验收面；"`--writes`" 是通用逃生口（产物标 unproven）。

```bash
falcgen synth --writes 0x409650=0xffffffff,0x1fa828=0 \
  --golden v67-tu102-610.43.03.bin
# payload: 64000 bytes, sha256 b0ec9029…
# BYTE-IDENTICAL ✓
```

**TU102 走帧循环语法**（Geometry 参数化：fill/guard/main_sp/活帧/链基/步长/gadget 族/尾块）；
**GA102/AD102 走 put-list 模板**（GA-line/Ada booter 尾声形状不同——GA102 单写 +
0x81ee 终止符；AD102 四写链 + marker + 0x31b5/0x771e 收尾）。

---

### 4.6 `bip3-gen` — Pascal/Maxwell BIP3 devinit payload 合成

V67 生成器只管 Falcon/SEC2 booter；Pascal/Maxwell 的开核载荷是 VBIOS BIT 'I'
里的 BIP3 devinit 字节码，由 PMU DEVINIT app 执行。`bip3-gen` 是这条车道的通用
生成器：输入任意 `地址=值` 写集（无固定写数/槽位上限），输出可直接交给 ROM
补丁器（ssdiag `patch_image_with_payload` / CLI `--pascal-payload-file PATH`）的指令流。

```bash
# 等价于 GP104/GP102 全解锁 / GPC surface / P4000 two-pass 固定 builder 的字节
falcgen bip3-gen --writes 0x21354=0,0x21414=0 --zero-sense --en-sw \
  --shadows 1,1,4,1,1,1,1,1 --out payload.bin

# 大列表 / 任意研究 offset / 检查某个 VBIOS 的空闲 padding 是否放得下
falcgen bip3-gen --writes-file writes.txt --zero-sense --en-sw \
  --shadows 1,1,4,1,1,1,1,1 --rom gp104.rom --out payload.bin
falcgen bip3-gen --writes 0x21350=0,0x21354=0,0x2122c=0,0x21230=0 \
  --zero-sense --en-sw --golden known-gpc-release.bin
```

选项与语义：

- `--writes <a>=<v>,...` 可重复；`--writes-file <file>` 每行一组（`#` 注释），
  地址/值均为十六进制（可带 `0x`），只有地址表示值 0。重复地址按调用顺序
  依次写入（后写覆盖先写，可用于先写后恢复）。
- `--zero-sense`：FUSECTRL `0x04000000 → 0x04000003 → delay 5 ms → 0 →
  delay 5 ms`；`--en-sw`：`EN_SW_OVERRIDE(0x21040)=1`。
- `--shadows <8 个十六进制值>`：按 `UNLOCK_SHADOWS` 顺序在调用者写集之后恢复
  八只 Row 0/1 影子；`--skip-shadow <addr>` 跳过其中一只（如 GP100 只读
  `0x211f8`）。若调用者 `--writes` 也写了某只影子且未 `--skip-shadow`，硬拒并
  要求显式选择——不静默让恢复写覆盖调用者意图。
- 输出是原始 BIP3 指令流，**不追加尾部 `0x71 DONE`**（由补丁器接 CALL/DONE
  seam 并负责跨 chunk 跳转）。每条写默认 9 B `0x7A ZM_REG`；相邻递增地址
  （`next == prev+4`）自动压成 `0x58 ZM_REG_SEQUENCE`（10+4N B，N≤255，超长
  自动拆段）。`--seq-max <N>`（2..=255）降低每条序列上限——空闲槽小于一条长序列
  时用它把序列切小（单条指令不能跨 CALL/DONE seam）；`--no-compact` 关闭压缩。
- **容量判断**：生成器本身没有固定写数上限；上限来自 ROM 的空闲 `0x71` 区。
  `--rom <vbios>` 按 ssdiag 补丁器同一规则走完 BIT 'I' 全部脚本、扫描可证空闲
  的 `0x71` 段（≥8 B、非覆盖、非跳转目标），每用一段扣 4 B CALL+DONE seam，
  且只在指令边界切分；例如 100 B + 31 B 两段 = 123 B 可用（约 13 条独立
  9 B 写；连续 `0x58` 写按段打包为 96 B 段 22 条 + 27 B 段 5 条 = 27 条）。
  输出会列出每段原始/可用字节和每个 chunk
  的落点；放不下直接拒绝。`--inspect` 仅扫描 ROM padding 并打印每段容量与
  可容纳写数（不生成 payload）。Windows 上完整 ROM 可由内置最小 NVAPI 封装
  直接读取（不依赖 nvoc-cli / 外部进程 / 临时文件）：
  ```bash
  falcgen bip3-gen --rom nvapi --inspect              # 单卡时自动选中；多卡会拒绝并列卡
  falcgen bip3-gen --rom nvapi --gpu-bus 0x03 --inspect   # 按 PCI bus 精确选择（推荐）
  falcgen bip3-gen --rom nvapi --gpu 1 --inspect      # 0 起索引回退（多卡不推荐）
  falcgen bip3-gen --rom stock.rom --inspect          # 手动落盘 ROM 同样支持
  ```
  内置封装加载 `nvapi64.dll`（旧驱动回退 `nvapi.dll`）→
  `nvapi_QueryInterface` 解析 `NvAPI_Initialize` /
  `NvAPI_EnumPhysicalGPUs` / `NvAPI_GPU_GetVbiosImage`（`0xFC13EE11`）/
  `NvAPI_GPU_GetBusId` / `NvAPI_Unload`，用 V2 请求结构（stamp `0x20010`，
  16 B）和容量阶梯（1,024,000 优先，之后 4 MiB 递减档）读取；镜像只在内存中
  用于只读容量分析，不落盘、不打印字节。Linux 上可用
  `python tools/diag-unlock.py --dump-vbios stock.rom` 尽力提取完整 ROM
  （nvoc-cli 同款 pci-sysfs rom 车道，失败回退 BAR0 `NV_PROM`；两者都失败会
  明确报告 `NvAPI_GPU_GetVbiosImage` 在 Linux 驱动中 NOT_IMPLEMENTED），
  再传 `--rom stock.rom`。手动落盘得到的完整 ROM 仍含 NVIDIA 固件字节，属本地
  不入库工件。`--max-bytes` 默认/硬上限 65535（16 位 BIP3 CALL/JUMP 目标空间）。
- `--out` 落 payload 与 `<out>.manifest.txt`（写集、影子、指令直方图、sha256、
  ROM fit、前置条件）；`--golden` 逐字节对拍；退出码 0/1/2 同其它子命令。
- 安全门（构建期硬拒）：FUSECTRL 只允许白名单三值 `0x04000000/0x04000003/0`；
  `FUSEADDR(0x21004)/FUSEWDATA(0x2100c)/FUSETIME_RD1/RD2/PGM1/PGM2(0x21010..1c)`
  永不生成；会解析进 NV_FUSE 的高位 flag 变形地址拒绝。其它任意 offset（含
  NV_FUSE 内非 allowlist 的 OPT 影子）允许生成并标研究用途提示；注意 ssdiag
  补丁器的重校验 fuse gate 仍要求这类写在 stock baseline 中原样存在，否则需
  另行走独立校验路径。读回是唯一成功判据，产物只是离线工件。
- **产物边界（资产纪律）**：`bip3-gen` 的 payload 与 manifest 只含第一性原理
  生成的 BIP3 操作码和调用者给定的数值（包括 `--shadows` 的数值），不含任何
  NVIDIA VBIOS/固件字节；`--rom` 只读测量容量/列出地址区间，不把 ROM 字节写入
  产物或 manifest。把 payload 补进完整 ROM 得到的 patched 镜像仍包含原厂 VBIOS
  字节，属于本地不入库工件。

---

## 5. 新 die 工作流（G3 recipe）

以 TU116 为例（TU11x，debug key #6 族已破；无 golden，对拍对象 =
`assets/src/payload.rs` 的 `PATCHED_WORDS_TU11X` 手工单字重锚）：

1. **明文就位**：TU116_sec_plain.bin（不入库）。
2. **`dis`**：规范流 + all-offsets 两份。
3. **`lst-compare`**：与 envydis 零分歧（解码器回归）。
4. **`scan`**：找回 gadget 族——写中项、teardown、token、park（对照 TU102 的
   17/17 标签形状；`ParkSelf` = park 候选）。
5. **`run`**：驱动到签名 DMA 调用点（`--break`），栈尾 = 活帧链；
   逐帧记 prologue/epilogue 形状 → Geometry（fill/guard/main_sp/帧位/步长）。
6. **`synth`**：新 Geometry + 写链 → payload；**逐词对拍 PATCHED_WORDS_TU11X**——
   差异即发现（单字重锚只改了写值槽，其余应逐位吻合）。
7. **资产化**：对拍全绿后按 UNMEASURED→PIN 流程入 manifest（宪法）；
   真机验证 = 独立立项。

**判定纪律**：推导值与手工锚不一致时，**先怀疑推导**（trace 复核），
再怀疑手工锚（当初是单字人工修正）——以 booter 代码为准，两轮对不上就开 issue。

---

## 6. 约束与诚实边界

1. **尾块级联常量部分逆向**：GA102/AD102 的 put-list 常量（0x8E18/0xC95/0x1F89/
   0xE85/0x7EA4/0xCBD/0xFFFF token 等）语义 = mutex 释放级联（部分理解），
   当前以 per-die 常量进模板。**G3 的 TU116 推导若在这些常量上失败，
   即为逆向深度的诚实边界。**
2. **三家 golden ≠ 三家独立验证**：GA/AD 的 put-list 模板结构参考了
   generate_v67.py 的同族实现；逐字节复现证明的是"文法+常量无误"，
   不是"文法从零推导"。**TU116（无参考实现）才是真测试。**
3. **sig_size 分支矛盾未闭**：payload 模式（0xFA00）在 TU102 build 的 meta
   校验（0x13b4）即拒，但 TU106 实机跑通——golden 流程走的 ORCH 分支
   尚未在解释器里锁定（见调研底稿"sig_size 之谜"节）。
4. **解释器环境模型 = 非完备**：服务响应值/fuse 行是按当前流程种的
   **最小充分集**；新分支可能需要新种子（判据：trace 停在哪就补哪，
   每个种子必须能指认"booter 哪段代码在读它"）。
5. **载荷不入库**：golden、synth 产物、解密明文一律留在本地/临时目录；
   入库的只有代码、文档、哈希钉值。

---

## 7. 踩坑记录（改代码前先读）

1. **fuc5 a/b = 无符号比较**（envytools branch.rst 明文）——任何"signed"直觉
   都要对照 branch.rst。
2. **ld/st 宽度**：b8/b16/b32 修饰必须生效——曾经 st b8 写 4 字节砸邻居
   （幻影 0x8d）。
3. **sethi 保低位**：`sethi r9,0` 保留 bits 15:0——块搬运器的
   `ld b16 + sethi` 组合靠它。
4. **adc/sbb 吃进位**：64 位 meta 运算链全靠它。
5. **mpopaddret 全恢复**：r0/r1 是 caller 契约；返回值走 $r10 在 pop 前移入。
6. **wsl.exe stdin 管道非二进制安全**：字节流走 WSL 内重定向。
7. **十六进制字面量的十进制误读**：`0x19c` 的十进制 = 412——写分析脚本时
   candidate id 与 count 分开打印并带 `#x` 格式。
8. **`--crypt` 别忘**：默认变体解不了 booter（SEC 入口即 crypt 指令）。
9. **状态码只指认检查点**：`mov $rN <err>` 是无条件默认值，
   成功路径的 clear 才是真信号——追"为什么失败"必须上 trace。

---

## 8. 相关文档

- 调研与里程碑底稿：[first-principles-payload-generator.md](development/first-principles-payload-generator.md)
- booter RE 工具链（key 族/解密脚本）：memory `fuc-disasm-toolchain`
- 主线资产（钉值表权威）：`assets/src/payload.rs`、`assets/src/manifest.rs`
- 宪法与门控：根目录 `AGENTS.md` §1、§6、§7
