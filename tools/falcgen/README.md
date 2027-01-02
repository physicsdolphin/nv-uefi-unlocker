# falcgen — 第一性原理 V67 payload 生成器 · [English](README.en.md)

> **这是一台"写链进、payload 出"的全自动攻击面生成器。** 输入一行任意 `地址=值` 写链，输出可直接点火的 64000 字节 boot 载荷——帧文法、gadget 地址、canary 纪律、逐 die 帧预算全部由生成器自动解决，人只写政策。
> **对任何 PL0~3 任意层级可写的目标，理论上都能生成对应 payload**——无论 PLM 门把主机写挡在哪一层：落笔路径是签名固件自己在 heavy-secure 层内经熔丝窗写入，PLM 免疫、任意地址落点（3060 台架八类地址全落实证：0x1480/0x1fa824/28/0x8203f0/0x820040/0x8200fc）。
> **一次引导攻打大量目标**：20 系单包至 **328 写**、30 系 **59 写**、40 系 **6 写** + 门开后宿主侧补写无限量——一次点火 = 整条链，不用循环多次引导。
> 四系 × 三模式矩阵逐格实跑验证、FIELD 状态逐格如实标注：见[操作手册 §4.5](../../docs/falcgen-manual.md)。

位置无关 fuc5 解码器 + 窄解释器 + gadget 扫描器 + **payload 合成器**：只吃解密的
booter 明文，自动推导栈几何，合成逐字节可验证的 V67 载荷——**写链是 payload 唯一
的政策输入**（`writes = [(addr, value), ...]`）。可行性研究底稿见
[docs/development/first-principles-payload-generator.md](../../docs/development/first-principles-payload-generator.md)。

脱离根 workspace 的独立 crate（与 [tools/ssdiag](../ssdiag/) 同车道：独立版本
0.3.4 / 独立 Cargo.lock / 独立 target，为独立 release 设计）。**零依赖、全离线**：
`synth` 不需要任何 NVIDIA 资产或输入文件；产物/金标/明文永不入库。

## 快速开始

```bash
# 在 tools/falcgen/ 内（或任意位置加 --manifest-path tools/falcgen/Cargo.toml）
cargo build --release        # 产物 tools/falcgen/target/release/falcgen.exe
cargo test                   # 单元 + 金标钉 SHA 自测（无条件跑）

# 各族 SS 解锁链预设（产物被 tests/goldens.rs 钉死在 pinned SHA 上逐字节验收）
falcgen synth --family tu11x --gate ss                 # = 56e5addb…（pinned；标准四门金标：$r3 入口 + 写型 D27 终端 DEBUGCTRL/FLOORSWEEP/XVE_B/XP3G；loader 走 fuse-shadow + clean FLR）
# AD102 BAR1 64G（= cf3566d0… 八卡工件，PROVEN；其余 2^n 档产 manifest 标 UNPROVEN）
falcgen synth --family ad102 --gate ss                 # = 703f922c…（默认金标：FEAT_PLM + XVE_PLM + RECONFIG_PLM + FEAT_PLM_0 + XVE_D4_PLM + XVE_D0_PLM 六写文法；服务 SS/OVR/XVE/ECC/SR-IOV，旧 feat-only 标记退役）
falcgen synth --family ga102 --gate aon-all --out v67-ga102-aon.bin     # = 632b6828…（GA102 默认 44 写 PLM-only all-AON 金标；#686 修复，旧 42 写 #660 已退役）
falcgen synth --family ad102 --gate bar1 --bar1-size 64 --out payload.bin
# CMP 40HX (10de:1f0b) 全解锁（SS+Gen3）默认六写 payload（pinned；别名 40hx/cmp-gen3；需 loader 宿主阶段）
falcgen synth --family tu102 --gate cmp40hx --out v67-cmp40hx-gen3.bin
# 原始写链（过帧预算校验，超限硬拒并打印各 die 上限表）
falcgen synth --family tu102 --writes 0x409650=0xffffffff,0x1fa828=0

# Pascal/Maxwell BIP3 devinit payload：任意 offset、任意写数（无固定槽位上限）
falcgen bip3-gen --writes 0x21354=0,0x21414=0 --zero-sense --en-sw \
  --shadows 1,1,4,1,1,1,1,1 --rom gp104.rom --out pascal.bin
```

`--out` 会同时落 manifest 侧车 `<out>.manifest.txt`：写链、marker、预期读回、
前置条件（FEAT PLM 写使能 nibble [7:4]=8 检查、Turing relock 尾提示）、UNPROVEN
标记。产物放 U 盘属用户门控决策，实机执行是另一回事。

`bip3-gen` 输出 BIT 'I' devinit 指令流（无尾部 DONE，由补丁器接 CALL/DONE seam）：
任意 `地址=值` 端写，相邻递增地址自动压成 `0x58` 序列（每条 ≤255 值，可用
`--seq-max` 降低；总长由 `--max-bytes` 约束，默认 65535）；`--no-compact` 强制
每写一条 9 B `0x7A`。
`--rom` 按 ssdiag 补丁器同规则测量 ROM 中可证空闲的 `0x71` 区并检查放置（每段
扣 4 B seam、只在指令边界切分）；例：100+31 B 空闲段 = 123 B 可用。
`bip3-gen --rom <vbios> --inspect` 只扫描并报告各段容量与可容纳写数（不生成
payload）。Windows 上可直接用内置最小 NVAPI 封装取实时完整 ROM：`--rom nvapi`
（别名 `auto`）加载 `nvapi64.dll` → `nvapi_QueryInterface` →
`NvAPI_GPU_GetVbiosImage`（V2 16 字节请求结构 + 容量阶梯），不调用任何外部工具、
不写临时文件，镜像只在内存中使用；`--gpu-bus <bus>` 按 PCI bus 精确选择
物理 GPU（推荐），`--gpu <index>` 为 0 起索引回退；NVAPI 报多卡且未给选择器时
会拒绝并列出每张卡的 index/bus/PCI ID，不猜卡。
Linux 上可用 `tools/diag-unlock.py --dump-vbios stock.rom` 尽力提取完整 ROM（先
pci-sysfs rom，失败回退 BAR0 NV_PROM；均失败时报告 `NvAPI_GPU_GetVbiosImage`
在 Linux 驱动中 NOT_IMPLEMENTED），再传 `--rom stock.rom`；也可以手动落盘
ROM 后传 `--rom <file>`。安全门：
FUSECTRL 仅 `{0x04000000,0x04000003,0}`，FUSEADDR/FUSEWDATA/FUSETIME_* 永不生成；
NV_FUSE 非 allowlist 地址允许研究用途但会被 ssdiag 补丁器 fuse gate 要求与 stock
baseline 一致。**产物边界**：`bip3-gen` 的 payload/manifest 只含第一性原理生成的
BIP3 操作码与调用者给定的数值——不含任何 NVIDIA VBIOS/固件字节；`--rom` 只做
只读容量测量，不复制 ROM 内容。把 payload 补进完整 ROM 得到的镜像仍含原厂
VBIOS 字节，属于不入库产物。

## 子命令

| 命令 | 用途 |
|---|---|
| `dis` | 位置无关 fuc5 反汇编（`--crypt` 启用 CRYPT 特性位，booter 必带；`--fuc4` 切 fuc4；`--from/--count` 从 VA 起解 N 条；`--all-offsets` 逐字节偏移解码，扫中项 gadget） |
| `scan` | gadget 分类扫描（forward-walk，未知容忍；已知入口 17/17 全中；`--crypt`/`--fuc4`） |
| `composite` | 复合 gadget 走链（按 interp 调用 ABI 跟随 lcall/ret，核算净帧成本；`--max-depth`/`--dump`/`--check`/`--crypt`/`--fuc4`） |
| `lst-compare` | envydis oracle 对拍（offset + 助记符二元组；不比 oplen，零分歧验收；`--crypt`/`--fuc4`） |
| `run` | 窄 fuc5 解释器（明文喂入、MMIO 打桩、DMA 即完成；`--break`/`--trace`/`--no-stop-after-dma`/`--dmem-file`/`--dmem-at`/`--start-pc`/`--start-sp`） |
| `sim` | 按架构自动选族的全执行流程回放（静态 IMEM/DMEM + 逐步 trace；`--full-flow`/`--param`/`--stall`/`--stall-reads-after`/`--start-pc`/`--start-sp`/`--r0/--r1/--r3/--r9`） |
| `synth` | payload 合成：原始写链或门控预设 + 帧预算校验 + 金标对拍 + manifest |
| `bip3-dis` | Pascal/Maxwell VBIOS devinit（BIT 'I' BIP3 字节码）反汇编（默认从 BIT 'I' 主脚本入口沿控制流；`--entry`/`--ram-groups`/`--count`；Volta 期操作码全量收录，逐操作码标注 provenance） |
| `bip3-walk` | BIP3 控制流 walk + 操作码直方图 + NV_FUSE 块写集 + PR #653 熔丝门裁决（FUSECTRL 白名单/allowlist，含 PR #674 `OPT_NVENC_DISABLE` 与 GP104/GP100 GPC/TPC/PES + `_CP` 镜像解锁寄存器；只读） |
| `bip3-gen` | 通用 BIP3 devinit payload 生成器：任意 offset/任意写数（`--writes` 可重复或 `--writes-file`）；可选 `--zero-sense`/`--en-sw`/`--shadows`/`--skip-shadow`；连续地址自动 `0x58` 压缩（`--no-compact` 关闭）；`--rom` 测空闲 `0x71` 容量并校验放置；`--out`/`--golden`/manifest；FUSECTRL 白名单与 OTP 门禁 |

## 里程碑（全部落地）

- **G0** 位置无关解码器（envydis/falcon.c 18 表转录 + core-dis 语义）：五 die 解密
  段 54,670 条指令零分歧，360 个非规范偏移逐点一致（env 门控 oracle）。勘误：所谓
  "未知字节"是 **CRYPT 门控指令**而非表缺口——开 crypt 后五 die 零未知；SEC 入口以
  `csigclr` + csecret/cxor 清钥序列开场——interp 固定跑 `FUC5_CRYPT`，而
  dis/scan/composite/lst-compare 默认 `FUC5`（crypt 关），booter 分析须显式加
  `--crypt`（`--fuc4` 切 fuc4 变体）。
- **G1** 栈几何推导（窄解释器 trace）：活帧 0xFF38/40/44/4C、步长 0x18、拷贝基
  0x600、主 SP 0xFFF0 全部 trace 证明。
- **G2** 金标逐字节复现：TU102 `b0ec9029…` / GA102 `2a0aa1f8…`（历史 1 写；默认 44 写 PLM-only `632b6828…`） / AD102 `703f922c…`（2027-01-02 默认 FEAT+XVE+RECONF+FEAT_PLM_0+XVE_D4+XVE_D0 六写金标；历史四写链 `44c36b2d…` 仍由 `synth_ad102` 逐字节复现）。
- **G3** TU116 第一性原理首例（`--gate ss` 标准金标现钉 `56e5addb…`：`$r3` 入口 +
  写型 0xD27 终端，四门写链 DEBUGCTRL_PLM/FLOORSWEEP_PLM/XVE_B_PLM/XP3G_PLM0；
  下游 cmp30hx-unlocker 实测路径：本 payload 开四门 → loader 宿主 volatile
  fuse-shadow Gen3 阶段（Row-0/1 re-sense）+ clean post-Gen3 FLR 后 Windows 接受。
  历史：`a09fd699…`（0.3.3 两写 SS 链，EFI-green 但 OS 侧未解）、`e33c2c23…`
  （0x7E62 stock 终端）读型 doorbell 饥饿 FIELD-DEAD、`c79208ac…`（0x7E9A park 尾）
  跳过 D27 释放、`1db35f51…` 同属历史）。
- **金标自测不需要金标文件**：synth 是纯函数，预设产物被 `tests/goldens.rs` 钉死在
  pinned SHA 上——digest 即证明。

## 它增加什么（与"手改常量"的差别）

1. **零接触跨 die 移植**——几何（gadget 位点/活帧槽/步长/栈布局）只从解密 booter 段
   推导，每个新 die 的边际成本 = 一把 debug key + 一条命令；TU116（GTX 16 系）是
   第一个没有上游表、完全第一性原理产出的 die。
2. **超文法结构的自动验证**——多写链、尾块重排、不同 teardown：金标复现 + `sim/`
   行为级（`sim::run_payload_chain` 走 PLM 特权模型），不是 try-and-read-back。
3. **可达面本身的扩展**——新原语（位宽/DMA 携带写/读改写）需要新 gadget 推导，
   G0/G1 是前置。

硬边界：没有破出 debug 明文的 die 没有生成器输入（TU=#6 族、GA=#37 族已破；
AD/GA100 明文在库）。逐 die 写数预算（tu102=2、tu11x=4、ga102=1、ad102 传统 4 写 /
`--gate ss` 六写文法）是机械边界，更大写链走 `--gate pivot`（tu102 2..=328、
ga102 2..=59，PIVOT_MAX_WRITES / GA102_PIVOT_MAX_WRITES）——见
[门清单与砸烂边界总账](../../docs/gate-inventory.md)。

## 纪律

- 宪法 #8：全离线、零 GPU 接触；实机执行是独立门控决策（里程碑门 + 显式确认）。
- Turing 交棒：PLM-open 交棒被 Linux 580.x GSP-RM 拒（issue #246），relock 尾写
  出厂值 `0xffffff8f` + SS intact 是唯一已证形（`0xffffffef` 读回是硅 sticky、
  逐板可变；manifest 按 family 提示）。
- 载荷引用的 DMEM 常量在 prod 上的正确性由"上游表实机有效"背书；钉版换版时把
  可利用性当一级属性复查。

## 文档与目录

- 操作手册与设计依据：[docs/falcgen-manual.md](../../docs/falcgen-manual.md)
- 门清单与砸烂边界（横向扩展总账）：[docs/gate-inventory.md](../../docs/gate-inventory.md)
- `src/`：isa/decode/scan/interp/compo/sim/synth + CLI（`main.rs`、`lib.rs`）；
  `tests/oracle.rs`：envydis 真值对拍
  （env 门控：`FALCGEN_SEC_DIR` 指向 RE 工作区明文，`FALCGEN_ENVYDIS` 为 WSL 内
  envydis 前缀——wsl.exe stdin 自 Windows 管道非二进制安全，故经 WSL 内脚本跑）；
  未设置则静默跳过。
- `gadget_scan.py`：历史 Python 原型（已被 `src/scan.rs` 取代），留作可行性证据。

许可：GPL-2.0-only（随仓库根 LICENSE）。
