# 原生 PE 补节工具（`pe-sbat`）——立项书与实现记录

> 状态：**已实现 v0.1.0（N0–N3 代码与脚本接入，2026-12-09）**。代码在 [`tools/pe-sbat`](../../tools/pe-sbat/)；Windows 发布件已构建，Linux 发布件视构建机工具链。本文件保留范围、算法、验收与实现偏差记录。
> 相关：FAQ [路线 B](../faq.md#secureboot)、[OQ#18](../open-questions.md)、[`tools/make-secureboot-cert.sh`](../../tools/make-secureboot-cert.sh)、[`tools/make-secureboot-cert.ps1`](../../tools/make-secureboot-cert.ps1)。

## 1. 为什么单独立项

路线 B（MOK + shim）要求第二阶段的 loader 带一个合法的 `.sbat` 节；shim ≥ 15.3 缺节时只回 `Verification failed: (0x1A)`，且不进 MokManager（#210 真机确认）。实现前的 Windows 侧处理链是：

```
Windows: make-secureboot-cert.ps1
  -> 原生解析 PE（ImageBase/SizeOfImage/节表/证书表）
  -> WSL: objdump/objcopy 补 .sbat
  -> Windows: signtool 原生签名
```

也就是说，**Windows 用户只为“补一个 PE 节”就要装 WSL + binutils**。这与“Route A 完全原生、无需 WSL”的现状不对称，也是本项目唯一剩下的 WSL 硬依赖点。现在的链是：

```
Windows: make-secureboot-cert.ps1
  -> Find-PeSbat（显式 / 脚本目录 / OutDir / PATH）
  -> 原生 pe-sbat add-sbat（找不到才回退 WSL objcopy）
  -> Windows: signtool 原生签名
```

纯 Rust/原生 CLI 的价值：

1. 让 Windows 的 Route B 去 WSL（签名仍用 `signtool`）；
2. 在 Linux/Windows 上替代 `objcopy` 的 PE 支持，减少 binutils 版本差异；
3. 为发布管线提供可复现的“补节 + 校验”单一步骤（未来也可用于构建期 `.sbat`，见 OQ#18）；
4. 把 PE 头改写这种安全敏感操作集中到一个可审计、可测试、可拒绝坏输入的小工具里，而不是散落在脚本的 `objcopy` 参数中。

它是独立的 host 侧工具项目，不进入 loader/事务路径，不改变解锁机制。

## 2. 范围

### 2.1 做

- PE32 / PE32+（UEFI x86_64 以 PE32+ 为主）只读解析：DOS 头、COFF、Optional Header、节表、数据目录（至少 Certificate Table）。
- **只追加一个 `.sbat` 节**：输入一个未签名 PE 和一段 SBAT 文本，输出新的 PE。
- 头字段更新：`NumberOfSections`、`SizeOfImage`、`SizeOfInitializedData`、节表新条目、文件尾 raw data；保持 `SectionAlignment` / `FileAlignment` / `SizeOfHeaders` 语义。
- 输出自校验：重新解析输出，逐项验证节数、节名、`VirtualAddress`、`VirtualSize`、`SizeOfRawData`、`PointerToRawData`、`SizeOfImage`、`SizeOfInitializedData`、文件长度。
- CLI：
  - `pe-sbat info <efi> [--json]`：只读打印 PE 头/节表/证书表/是否已签名/是否已有 `.sbat`。
  - `pe-sbat add-sbat --input <efi> --output <efi> --sbat <csv> [--force]`。
  - `pe-sbat verify --input <unsigned> --output <patched> --sbat <csv> [--strict]`：默认语义对拍（容忍 objcopy 头区重写），`--strict` 对本工具输出逐字节对拍。
  - `pe-sbat hash <efi> [--json]`：打印 shim/MokManager PE image hash 与整文件 SHA-256。
- 确定性输出：同样的输入字节 + SBAT 文本 → 同样的输出字节（不写时间戳、不写随机数）。
- 跨平台构建：Windows MSVC 与 Linux x86_64；独立 crate（已落地 `tools/pe-sbat/`，脱离根 workspace，沿 `tools/falcgen`、`tools/ssdiag` 的独立版本/独立 `Cargo.lock` 惯例）。

### 2.2 不做

- **不签名**：Authenticode/PKCS#7 仍由 `sbsign`（Linux）或 `signtool`（Windows）完成；本工具不碰私钥。
- 不生成/管理 MOK、不下载/校验 shim、不制 U 盘、不改 bootmgfw、不写 NVRAM。
- 不做任意节名、任意节内容、任意头字段编辑；只接受 `.sbat`。
- 不做构建期 `.sbat` 的 loader 链接改造（OQ#18 的另一条路；本工具只是可被发布管线调用的 post-link 手段）。
- 不接触 GPU/固件/MMIO；不联网。
- 不支持已签名输入（见拒绝矩阵）。

## 3. PE 追加算法（验收级描述）

以下以 `objcopy --add-section .sbat=... --change-section-vma .sbat=...` 的实测行为为参照（v2.1.10 / v2.1.11 / v2.1.12-rc6 / v2.2.1 发布件）：

1. 解析并校验输入：
   - `MZ`、`e_lfanew`、`PE\0\0`、`OptionalHeader.Magic`（0x10b/0x20b）；
   - `SectionAlignment != 0`、`FileAlignment != 0`；
   - Certificate Table（数据目录 4）`Size == 0`；否则拒绝；
   - 节表中无 `.sbat`；否则拒绝（或由上层选择“已存在，跳过”）；
   - 节表末尾 + 40 字节仍在 `SizeOfHeaders` 内，且不越过第一节的 `PointerToRawData`；否则拒绝（V1 不做头区搬迁）。
2. 计算：
   - `sbat_len = len(sbat_bytes)`；
   - `new_va = align_up(旧 SizeOfImage, SectionAlignment)`（RVA；正常 PE 已对齐）；
   - `new_size_of_image = new_va + align_up(sbat_len, SectionAlignment)`；
   - `new_raw_ptr = align_up(旧文件长度, FileAlignment)`；
   - `new_raw_size = align_up(sbat_len, FileAlignment)`；
   - `new_size_of_initialized_data = 旧 SizeOfInitializedData + new_raw_size`（objcopy 同样更新）。
3. 写入：
   - COFF `NumberOfSections += 1`；
   - Optional Header `SizeOfImage = new_size_of_image`、`SizeOfInitializedData = new_size_of_initialized_data`；
   - 新节表项（40 字节）：Name `.sbat`、`VirtualSize = sbat_len`、`VirtualAddress = new_va`、`SizeOfRawData = new_raw_size`、`PointerToRawData = new_raw_ptr`、`Characteristics = 0x40000040`（`CNT_INITIALIZED_DATA | MEM_READ`；与 objcopy 实测的 `CONTENTS, ALLOC, LOAD, READONLY, DATA` 一致）；
   - 文件尾补齐到 `new_raw_ptr`，写入 SBAT 字节，再补齐到 `new_raw_ptr + new_raw_size`；
   - `SizeOfHeaders` 不变（前提是第 1 步的空间检查通过）；DOS 头、`e_lfanew`、`TimeDateStamp`、COFF `Characteristics` 保持原值（最小差分）。
4. 输出校验：重新解析并按 §3.1/§3.2 逐项断言；任一不符即删除输出并以非零退出。
5. PE CheckSum：**V1 不求值**，保持原值（通常为 0），并在 `info` 中打印（`verify` 不打印 checksum）。UEFI 固件不要求 PE CheckSum；`signtool`/`sbsign` 会按自己的规则处理签名后的文件。`objcopy` 会重算 CheckSum，这是它与本工具的已知差异；若后续发现某固件/工具链要求重算，再作为独立小项。

### 3.1 关键不变量

| 字段 | 期望 |
| --- | --- |
| `NumberOfSections` | 旧值 + 1 |
| 新节 `Name` | `.sbat`（8 字节内） |
| 新节 `VirtualAddress` | 旧 `SizeOfImage`（RVA，对齐后） |
| 新节 `VirtualSize` | `sbat_len` |
| 新节 `SizeOfRawData` | `align_up(sbat_len, FileAlignment)` |
| 新节 `PointerToRawData` | `align_up(旧文件长度, FileAlignment)` |
| `SizeOfImage` | `align_up(旧值, SectionAlignment) + align_up(sbat_len, SectionAlignment)` |
| `SizeOfInitializedData` | 旧值 + `align_up(sbat_len, FileAlignment)` |
| `SizeOfHeaders` / `TimeDateStamp` / `CheckSum` | 不变（最小差分；CheckSum 不重算） |
| Certificate Table | 保持 0（未签名） |
| 输出文件长度 | `new_raw_ptr + new_raw_size` |

### 3.2 拒绝矩阵

| 输入 | 行为 |
| --- | --- |
| 非 PE（无 `MZ`）/ 坏 `e_lfanew` | 拒绝（`E_NOT_PE`） |
| `MZ` 但 DOS/PE/可选头/节表被截断 | 拒绝（`E_TRUNCATED`） |
| PE32/PE32+ 之外的 Magic | 拒绝（`E_BAD_MAGIC`） |
| Certificate Table `Size != 0`（已签名） | 拒绝（`E_SIGNED`）；先补节再签名，或从原始未签名件重来 |
| 已存在 `.sbat` | 拒绝（`E_EXISTS`）；上层可显式跳过 |
| 节表无 40 字节空间 | 拒绝（`E_NO_HEADER_ROOM`） |
| `SectionAlignment` / `FileAlignment` 为 0 或非 2 的幂 | 拒绝（`E_BAD_ALIGN`） |
| 节数 0 或 >96、`SizeOfImage`/文件长度溢出 `u32` | 拒绝（`E_BAD_SECTION_COUNT` / `E_OVERFLOW`） |
| SBAT 文本为空 / 含 NUL / 非 UTF-8 / 超过 1 MiB | 拒绝（`E_BAD_SBAT`） |
| 输出路径已存在且无 `--force` | 拒绝（`E_OUTPUT_EXISTS`） |
| 输入与输出同路径 | 拒绝（`E_SAME_PATH`） |
| 节 raw 区越过文件、`SizeOfHeaders` 与第一节重叠等布局错误 | 拒绝（`E_BAD_LAYOUT` / `E_TRUNCATED`） |
| 自校验字段不符 | 拒绝并删除临时输出（`E_VERIFY`） |

实现还拒绝输出路径是符号链接/非普通文件；`--force` 只允许替换普通文件，且输入输出同路径始终拒绝。

## 4. 验收

### 4.1 对拍金标（发布件，只做 host 侧字节检查）

| 版本 | 输入 `SizeOfImage`（RVA） | 新节 RVA | 新节绝对 VMA | 补后节数 | 补后 `SizeOfImage` | 备注 |
| --- | --- | --- | --- | --- | --- | --- |
| v2.1.10 | `0x68000` | `0x68000` | `0x140068000` | 5 → 6 | `0x69000` | ImageBase `0x140000000`；`.sbat` 177 B（#210 实测参数） |
| v2.1.11 | `0x72000` | `0x72000` | `0x140072000` | 5 → 6 | `0x73000`（当前 0xac B SBAT） | ImageBase `0x140000000`；#281 报告者实测 |
| v2.1.12-rc6 | `0x93000` | `0x93000` | `0x140093000` | 5 → 6 | `0x94000` | ImageBase `0x140000000`；D#287 实做 |
| v2.2.1 | `0xa4000` | `0xa4000` | `0x1400a4000` | 5 → 6 | `0xa5000` | ImageBase `0x140000000`；`.sbat` 0xac B（当前 `sbat.csv`），未签名输出 `0xa0600` B |

> 旧稿把 v2.1.10/v2.1.11 的 `0x68000`/`0x72000` 标成“绝对 VMA”；实测这两件 ImageBase 均为 `0x140000000`，`0x68000`/`0x72000` 是 RVA，绝对 VMA 要加 ImageBase。

验收命令（示意）：

```bash
pe-sbat add-sbat --input BOOTX64.EFI --output BOOTX64.sbat.efi --sbat sbat.csv
pe-sbat info BOOTX64.sbat.efi | grep -i sbat       # .sbat / VMA / VSize
pe-sbat verify --input BOOTX64.EFI --output BOOTX64.sbat.efi --sbat sbat.csv --strict
signtool sign /fd SHA256 /f MOK.pfx BOOTX64.sbat.efi  # 签名仍由外部工具
```

### 4.2 对拍 objcopy（语义等价，不追求逐字节）

对同一输入、同一 `sbat.csv`，以下字段必须相等：节数、`.sbat` `VirtualAddress`/`VirtualSize`/`SizeOfRawData`/`PointerToRawData`/`Characteristics`、`SizeOfImage`、`SizeOfInitializedData`、文件长度。

**实测差异（v2.2.1 fixture，现有 Route B 产物）**：objcopy 会把 `e_lfanew` 从 `0x78` 改为 `0x80`、改写 `TimeDateStamp`、重算 CheckSum（`0` → `0xab0e9`/`0xab0ed`，两次运行因时间戳不同而不同）、把 COFF `Characteristics` 从 `0x0022` 改为 `0x022e`；本工具保留这些字段，只更新上表列出的必需字段。因此 `verify` 默认做语义校验（允许这些 objcopy 重写），`--strict` 只用于本工具的自产输出逐字节校验。

- 产物可被 `signtool`/`sbsign` 签名，签名后 `.sbat` 仍在；`pe-sbat hash` 的 image hash 在签名前后保持不变（实测 `9f122b4a…`）。
- shim 放行属后续真机验收，不在本工具的单测范围。

### 4.3 负控

覆盖 §3.2 的主要可构造行（非 PE/截断/坏 Magic/已签名/已有 `.sbat`/无头区/坏对齐/溢出/坏 SBAT/输出已存在/同路径/节数与布局/非普通输出）；每个拒绝都不得产生半成品输出（先写临时文件，校验通过后原子重命名）。符号链接与权限类错误走 writer 的 `E_IO` 防御分支，由平台权限模型兜底。

## 5. 里程碑

| 阶段 | 内容 | 验收 |
| --- | --- | --- |
| N0 ✅ | crate 骨架 + `info` 只读解析器 | 四版 fixture 头字段/节表解析与 `objdump` 一致；`info` 零写（已跑 v2.1.10/v2.1.11/rc6/v2.2.1） |
| N1 ✅ | `add-sbat` + 自校验 + 拒绝矩阵 | §4.1 四行金标全过；§4.2 语义对拍 objcopy 通过；§4.3 拒绝路径与原子性测试全绿 |
| N2 ✅ | `verify` / `info --json` + shim `generate_hash` 口径的 PE image hash | `hash` 输出 image-sha256/file-sha256；签名前后 image hash 不变（实测 `9f122b4a…`）；`sbverify` 不导出 digest，未做外部 digest 对拍 |
| N3 ✅ | 接入 `make-secureboot-cert.ps1`（自动探测 `pe-sbat.exe`，回退 WSL objcopy）+ `make-secureboot-cert.sh --pe-sbat` + Windows/Linux release | PS 原生补节/原生 signtool 已跑通；bash `--pe-sbat` 与 objcopy 回退均跑通；Windows 发布件已构建，Linux 发布件视构建机工具链 |

N3 保留 WSL objcopy 回退，不删除既有路径；`pe-sbat` 只是首选工具。

## 6. 与现有脚本的关系

- `tools/make-secureboot-cert.sh`：默认仍用 `objcopy`；`--pe-sbat PATH` 优先调用本工具（`objdump` 仍用于字段校验）。
- `tools/make-secureboot-cert.ps1`：`Find-PeSbat` 按“显式 `-PeSbatPath` → 脚本目录 → `OutDir` → PATH”探测；找到则原生补节，找不到才回退 `wsl.exe -e objcopy`。签名始终是原生 `signtool`。
- `docs/faq.md` / `docs/faq.en.md` 路线 B：Windows 有 `pe-sbat.exe` 时不再需要 WSL；WSL 仅作回退与 shim 自动探测。
- OQ#18 的“构建期 `.sbat`”仍是独立问题；本工具是 post-link 补节器，不等于构建期产出。

## 7. 风险与安全约束

- **头区空间**：节表末尾到第一节 raw data 之间若不足 40 字节，V1 直接拒绝；不要为了“能补”去搬移整个文件——那会扩大攻击面。
- **对齐/溢出**：所有 `u32` 字段做 checked arithmetic；拒绝而非截断。
- **已签名输入**：补节会使 Authenticode 失效；工具拒绝签名输入，强制“先补节、后签名”的顺序。
- **CheckSum**：V1 不求值，保留输入值（通常为 0）；`objcopy` 会重算，属于已知语义外差异。若未来固件/工具链要求重算，必须单独测试 `signtool`/`sbsign` 与固件接受度。
- **objcopy 差异**：不复制 objcopy 的 DOS 头重排、`e_lfanew` 归一化、`TimeDateStamp` 改写、COFF `Characteristics` 改写与 CheckSum 重算；验收按 §4.2 的语义字段。
- **供应链**：独立 crate、零网络、零第三方二进制；发布件带 SHA-256；输入/输出路径由用户显式给出。
- **不碰硬件**：本工具只读写用户指定的 PE 文件；不打开 BAR、不加载 EFI、不改固件/NVRAM。
- **审计**：所有拒绝路径带稳定错误码；`verify` 输出可粘贴进 issue。

## 8. 参考值来源

- v2.1.10 / v2.2.1：本项目对发布件的实测（FAQ 路线 B 第 3 步、OQ#18）。
- v2.1.11：issue #281 报告者按同一算法实测；本机 `release/BOOTX64.EFI.2.1.11-ref` 实测 ImageBase `0x140000000`、`SizeOfImage 0x72000`。
- v2.1.12-rc6：discussion #287 报告者实做，绝对 VMA `0x140093000`。
- PE image hash 口径：`rhboot/shim` `pe.c:generate_hash`（跳过 CheckSum 与 Certificate Table 目录项，按 `PointerToRawData` 排序哈希节数据，排除证书表；无证书表时末尾按 8 字节补零，有证书表时不补——与 shim 源码一致）。
- 当前 Windows 脚本的原生路径：`Add-SbatSection -PeSbat`；Linux 路径：`add_sbat_section` 的 `--pe-sbat` 分支；回退仍是 `objcopy --add-section`。
