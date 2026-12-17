# ACPI 断轨路径自动识别研究：boot 期扫描可行性评估（2026-12-15）

> 问题（业主提出，#331 闭环后）："ACPI 表的格式多样性强吗？我们能否实现同一次开机
> 自动读取解析并识别 ACPI 表是否含有可能的 D3/GC6 GPU 断轨路径，全部 nop patch 掉，
> 还是必须在系统里面离线分析一次？"
>
> 本文是 Stage A（离线分类器 + 语料精度验证）的结论，也是 loader 侧三档
> `\tx-acpi-patch.txt` 门控（无 / 只读 scan / patch）与 v2 定位描述符的设计依据。
> 工具：`tools/acpi_autoscan.py`（stdlib-only，`python -I` 可复现）。

## 1. 结论先行

1. **AML 格式层：多样性为零障碍。** ACPI 2.0+ 所有厂商（Insyde/AMI/Phoenix/OVMF）
   编译到同一套 opcode ISA；DefinitionBlock 顶层的具名对象语法是封闭集
   （Alias 06 / Name 08 / Scope 10 / Method 14 / External 15 / If-Else-While A0-A2 /
   ExtOp 5B80-5B88）。线性走读即可无损解析——不存在"格式解析不了"的问题。
2. **内容层：厂商书写多样，但断轨原语形态收敛。** 单 BIOS（K1CN48WW）内 15 张
   Adl* SKU 变体中 13 张携带的 `PXP_._OFF` 结构逐一同形（证据集 `DL23,GC6I,POFF,SCLK,
   VGC6` 完全一致）；3 张 Nvd* 表各自携带 `GC6I`； TU106 台式（Skylake，华硕板）
   的 `PG00._OFF` 是另一套命名但同样的结构角色（PowerResource._OFF + PGOF 助手）。
   结构规则 + 小词汇表即可跨 OEM 命中。
3. **boot 期自动识别：语料验证可行。** 4 组金标全部精确复现（见 §4），
   假阳性为零；关键结构性优势：loader 在 boot 期看到的就是**运行时已选定的活动
   表集**——模式选表（#331 实测 ssdt-0c 按显示模式二选一）与 SKU 合并（15 变体
   择一合并）这两个离线路线的根本难题在 boot 期自动消失；GPU BDF 从 PCI 枚举
   现成可得，是 scope 锚定的决定性锚点。
4. **"必须在系统里离线分析一次"：不再是必须。** 三档门控下，新机器的最短路径 =
   一次 U 盘引导（scan 档落盘候选报告）→ `--from-scan` 机械转 v2 描述符 → 再引导
   生效；描述符-free 全靶档（`all`，原 `auto`；语料精度达标 + 每 boot CONFIRM + 读回验证兜底）连描述符都不需要。
   离线人工分析退化为**建库/审计**，不再是每台机器的必经步骤。

## 2. 语料

| 集 | 机器/来源 | 表数 | 角色 |
|---|---|---|---|
| tu106-1f07-acpi-dump | TU106 台式（运行时 dump） | 9 | 金标 1（PG00._OFF @0x5df） |
| .y9000k-acpi | Y9000K 直连（运行时 dump） | 18 | 金标 3（PXP._OFF@0x7739 + POFF@0x7c02 + GC6I@0xdca） |
| .y9000k-acpi-hybrid/acpi | Y9000K 混合（运行时 dump） | 19 | 金标 3（同上但 GC6I@0xe00——按模式选表） |
| round3-success acpi | Y9000K 混合（成功轮 dump） | 19 | 一致性观察（与 hybrid 同 3 靶） |
| .fw-k1cn48ww/analysis/acpi | 同机 flash 提取（15 张 Adl* 变体 + Nvd*） | 61 | SKU 多样性判别 |
| d297-usb4-egpu-hang/acpi | #297 iTBT 本（运行时 dump） | 25 | 假阳性观察 |
| OVMF (BXPC) | QEMU 冒烟 | 1 | 阴性对照 |
| G614JV 真机 scan（boot 期现场） | AD107 混合 `10de:28e0` | 19 | 现场首验：2 靶（`RplSBTbt` `PXP_._OFF` pick 8 + `Opt2Tabl` `GC6I` pick 1），75 notes 全拒 → `--from-scan` 描述符 → patch `FINAL 2/2` → S4 resume 保留（[ad107-28e0-hibernate-acpi-1215](evidence/ad107-28e0-hibernate-acpi-1215/README.md)） |

## 3. 解析架构（踩过的坑即多样性清单）

严格线性走读（顶层封闭语法 + 容器体递归 + 未知字节降级）+ lenient 尾部重同步 +
raw 森林兜底。实现过程中暴露的真实多样性陷阱，每一条都是真表教会了：

| 陷阱 | 事实 | 修复 |
|---|---|---|
| DualName/MultiName 前缀互换 | 规范 0x2E=Dual(2 段无计数)、0x2F=Multi(计数+段)；`acpi_patch_gen.py` 原实现写反（历史描述符只用裸段名故未触发） | 两个工具同步修正 |
| bare NameSeg 消耗数 | 带前缀的路径 parse 后 consumed 硬编码 4，`\RTD3` 型（RootChar+段）错位 1 字节，后续全部失配 | consumed = 前缀已耗 + 4 |
| ExternalOp 形态 | 是单字节 `0x15`（后接 NamePath+Type+ParamCount），SSDT 头部成排出现 | 线性走读识别跳过 |
| **Method(_ADR)** | Insyde 平台 PEG 端口 `_ADR` 是方法不是常量：`Local0=0x00010000; If(CondRefOf(CPRA)){...}; Return(Local0)`——常量扫描永远看不到 | 方法体恰含一个 Dword 常量时取其默认值 |
| 条件体谓词 | 顶层 `If (LNotEqual(...))` 包裹整个 PEG SKU 块；谓词是计算型表达式无法保守 skip | If/Else/While 体恒 lenient 递归（逐对象形状验证不变） |
| **VMD 端口撞名** | `\_SB.PC00.VMD0.PEG1`（VMD 重映射端口）与 `\_SB.PC00.PEG1`（真根口）同名——裸段名锚定必然假阳性（NVPR._OFF 是 VMD NVMe 电源资源） | 锚定升级为全路径后代匹配（段边界前缀） |
| 端口助手多副本 | 每端口一份 DL23/SDPV/HPME/CPRA/POFF——"恰一份锚定"的结构判据对所有助手成立 | rule-b 加语义证据门槛（PWRG = 电源使能 GPIO，断轨签名） |
| 扁平总线约定 | GPU `bb:00.f` 的根口 `_ADR = bb<<16`（Y9000K PEG1=0x10000 ✓，TU106 PEG0=0x10000 ✓）；Insyde 的 CPRA 覆盖仅运行时 | `_ADR` 强锚匹配 `bus<<16` |
| **父链比较方向（2026-12-15 现场捉到）** | Rust 移植的 `chain_for` 父点选择把比较写反（保留最小 start = 最外层），链丢中间跳点（`\_SB.PC00.PEG1` 丢 PC00）→ 强锚 key 变 `(_SB_,PEG1)`，全表拒绝 → **boot-1 场上 0 靶** | 比较反转（保最大 start = 最内层）；sim 金标测试此前因测试路径 `../../` 多一级而**静默跳过**，修正路径后该 bug 首次可见——测试必须响 fail，不许静默 return |
| **方法体窗口一字节短（2026-12-15）** | PkgLength 值**含自身 lead 字节**（ACPI 20.2.4.3），包体终 = lead_off+length；两个 Python 工具都写成 `off+length` 少一字节（方法 end 少 1、PowerRes end 少 2）——TU106 PG00._OFF 真 body = 0x5df..0x5f9（If 包恰止于 0x5f9 手工解码证实） | 两个工具同步修正；已发 #331 描述符窗口少最后一字节但补丁后留的是 `Return(0)` 后一个游离原字节，实机验证无害；后续描述符按全窗生成 |

## 4. 精度结果（金标）

| 集 | 期望 | 分类器输出 | 判定 |
|---|---|---|---|
| TU106 | `PG00._OFF` @0x5df..0x5f9 | 同 | **PASS** |
| Y9000K 直连 | `PXP._OFF(PEG1)` @0x7739..0x790c + `POFF` @0x7c02..0x7d12 + `GC6I` @0xdca..0xe54 | 同 | **PASS** |
| Y9000K 混合 | 同直连但 `GC6I` @0xe00..0xe8a | 同 | **PASS** |

- pick 编号与 `acpi_patch_gen.py` 人工语义一致（`PXP._OFF` = pick 6、`POFF` = pick 6、
  `GC6I` = pick 1；`PXP._OFF` 与 #331 round-2 实投描述符相同）。
- 直连集的 POFF 是 v2 级语义的正确目标（v1 当年少打；直连不回锁所以 v1 也能过）。
  金标校准为"正确断轨集"而非"当年恰好发的"。
- 假阳性计数（金标集）：**0**。假阴性计数：**0**。
- flash 集（无金标）：16 靶 = 13×Adl* 变体 `PXP_._OFF`（各表自洽，每变体一个）+
  3×Nvd* `GC6I`——证明结构/词汇双收敛，同时证明 **flash 不是合法的补丁域**
  （15 变体全在，loader 只能补运行时实际加载的那一个）。
- d297：无锚 → 全拒（fail-closed 路径实战验证）。
- OVMF：0 靶（阴性对照）。
- 现场 boot 期首验（2026-12-15 G614JV AD107 混合）：19 表 → 2 靶
  （`RplSBTbt` `PXP_._OFF` pick 8 + `Opt2Tabl` `GC6I` pick 1），75 notes；
  `--from-scan` 机械描述符 → patch 轮读回 `FINAL 2/2`，休眠恢复后 patch+解锁
  系统内保留——gold 之外的第一个现场 scan→patch 闭环。

## 5. 分类规则（loader 侧 Rust 移植的规范）

锚定（全局于表集）：强锚 = scope 全路径的 `_ADR`（Name 常量或 Method 单常量形态）
匹配 `bus<<16`；弱锚 = PEGx 名（仅当全表集无强锚时启用，且 rule-a 拒绝任何
"同名多锚定"歧义）。

- **rule-a**：PowerResource._OFF 且容器链路径是锚的后代（含相等）。
- **rule-b**：零参方法、多份定义、恰一份锚定，且（名为 POFF 或体含 PWRG）。
- **rule-c**：GC6I（词汇表；GC6O 唤醒方向永不进表），零参，被锚定 scope 调用
  （定义可在锚外——Y9000K 的 `\_SB.PC00.GC6I` 被内嵌 `\_SB.PC00.PEG1.PEGP.NVJT` 调用）。
- 已中和体（`A4 00` + `A3`*）跳过并记录——幂等重放安全。
- 调用者/引用只做证据链，不做靶点判定。

## 6. 对三档门控与 L2 的设计约束（本轮研究固化）

1. scan 档报告必须携带：表 sha256（全量）、方法身份（name/parent/pick）、体界、
   规则号、证据链、锚路径——足以 `--from-scan` 机械转 v2 描述符。
2. v2 描述符定位行 `edit method NAME [parent PR] [pick N]`——定位逻辑进 loader
   （与本研究同一套结构规则），hash 钉 + 先验后写 + 读回回滚纪律不变。
3. 描述符-free 全靶档（`all`；v2.2.3-acpi.6 落地时名为 `auto`，v2.2.3-acpi.9
   起改名 `all` 并移除旧名）实现于 v2.2.3-acpi.6：
   **实验档**（默认 off；显式 `tx.ini acpi_patch = all` 或仅含 `mode all` 的
   `\tx-acpi-patch.txt`；旧 `auto` 档名已拒收）：强制强 `_ADR` 锚（弱锚/无锚永不写），复用规则 a/b/c，
   同引导合成同长 `Return(0)+NoOp` edit，全部目标先验后写、逐表读回、失败回滚
   本 boot 全部改动；靶数/重复表/非法体窗/重叠体窗均全拒。无外部整表 hash 钉
   （新机器首次见面），以强锚 + caps + 读回回滚 + CONFIRM 通过分支兜底。OVMF
   接线冒烟见 [acpi-auto-ovmf](evidence/acpi-auto-ovmf/README.md)；正向写路径由
   宿主 sim 金标（TU106 全 9 表 `plan_auto` → PG00._OFF 0x5df..0x5f9 → 应用
   读回 → 重扫 SKIP neutralized）覆盖。**G614JV 单引导真机首测一次成功**
   （2026-12-15：19 表 2 靶 → `PASS` ×2 读回 → `FINAL 2/2`，结果表哈希与前一轮
   描述符 patch 逐位一致；
   [ad107-28e0-auto-first-1215](evidence/ad107-28e0-auto-first-1215/README.md)）；
   语料 precision 仍是 3 机 4 模态、假阳性 0（G614JV 现场 scan 见下）。
   **scan 档真机首验已完成**（2026-12-15 TU106：1 靶金标命中，
   [tu106-scan-redo-1215](evidence/tu106-scan-redo-1215/README.md)）；
   随后的 patch 轮 locator 真机读回 FINAL 1/1——scan→patch 阶梯闭环。
   第二台现场（G614JV AD107 混合）：19 表 2 靶 → 机械描述符 → patch
   `FINAL 2/2` → S4 resume 保留（[ad107-28e0-hibernate-acpi-1215](evidence/ad107-28e0-hibernate-acpi-1215/README.md)）。
4. 弱锚模式（无 `_ADR` 匹配）永远拒绝写——fail-closed。

## 7. 复现

```
python -I tools/acpi_autoscan.py --selftest
python -I tools/acpi_autoscan.py --corpus docs/evidence/tu106-1f07-acpi-dump \
    .y9000k-acpi .y9000k-acpi-hybrid/acpi --gpu 01:00.0
python -I tools/acpi_autoscan.py --corpus .fw-k1cn48ww/analysis/acpi --gpu 01:00.0   # flash 16 靶观察
python -I tools/acpi_autoscan.py --aml <table.aml> --gpu 01:00.0 --emit-descriptor out.txt
```

语料目录不入库（`.fw-k1cn48ww/`、`.y9000k-acpi*`）；跟踪在库的
`docs/evidence/**` 可复跑金标。
