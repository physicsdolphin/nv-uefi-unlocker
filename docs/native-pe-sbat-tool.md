# 原生 PE 补节工具（`pe-sbat`）——立项书

> 状态：**立项，未实现**（2026-12-09）。本文只定义范围、算法、验收与里程碑，不含实现代码。
> 相关：FAQ [路线 B](faq.md#secureboot)、[OQ#18](open-questions.md)、[`tools/make-secureboot-cert.sh`](../tools/make-secureboot-cert.sh)、[`tools/make-secureboot-cert.ps1`](../tools/make-secureboot-cert.ps1)。

## 1. 为什么单独立项

路线 B（MOK + shim）要求第二阶段的 loader 带一个合法的 `.sbat` 节；shim ≥ 15.3 缺节时只回 `Verification failed: (0x1A)`，且不进 MokManager（#210 真机确认）。当前 Windows 侧的处理链是：

```
Windows: make-secureboot-cert.ps1
  -> 原生解析 PE（ImageBase/SizeOfImage/节表/证书表）
  -> WSL: objdump/objcopy 补 .sbat
  -> Windows: signtool 原生签名
```

也就是说，**Windows 用户只为“补一个 PE 节”就要装 WSL + binutils**。这与“Route A 完全原生、无需 WSL”的现状不对称，也是本项目唯一剩下的 WSL 硬依赖点。把 PE 补节做成纯 Rust/原生 CLI，可以：

1. 让 Windows 的 Route B 去 WSL（签名仍用 `signtool`）；
2. 在 Linux/Windows 上替代 `objcopy` 的 PE 支持，减少 binutils 版本差异；
3. 为发布管线提供可复现的“补节 + 校验”单一步骤（未来也可用于构建期 `.sbat`，见 OQ#18）；
4. 把 PE 头改写这种安全敏感操作集中到一个可审计、可测试、可拒绝坏输入的小工具里，而不是散落在脚本的 `objcopy` 参数中。

它是独立的 host 侧工具项目，不进入 loader/事务路径，不改变解锁机制。

## 2. 范围

### 2.1 做

- PE32 / PE32+（UEFI x86_64 以 PE32+ 为主）只读解析：DOS 头、COFF、Optional Header、节表、数据目录（至少 Certificate Table）。
- **只追加一个 `.sbat` 节**：输入一个未签名 PE 和一段 SBAT 文本，输出新的 PE。
- 头字段更新：`NumberOfSections`、`SizeOfImage`、节表新条目、文件尾 raw data；保持 `SectionAlignment` / `FileAlignment` / `SizeOfHeaders` 语义。
- 输出自校验：重新解析输出，逐项验证节数、节名、`VirtualAddress`、`VirtualSize`、`SizeOfRawData`、`PointerToRawData`、`SizeOfImage`、文件长度。
- CLI：
  - `pe-sbat info <efi>`：只读打印 PE 头/节表/证书表/是否已签名/是否已有 `.sbat`。
  - `pe-sbat add-sbat --input <efi> --output <efi> --sbat <csv> [--force]`。
  - `pe-sbat verify --input <unsigned> --output <patched> --sbat <csv>`：对拍声明值。
- 确定性输出：同样的输入字节 + SBAT 文本 → 同样的输出字节（不写时间戳、不写随机数）。
- 跨平台构建：Windows MSVC 与 Linux x86_64；独立 crate（建议 `tools/pe-sbat/`，脱离根 workspace，沿 `tools/falcgen`、`tools/ssdiag` 的独立版本/独立 `Cargo.lock` 惯例）。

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
   - `new_va = 旧 SizeOfImage`（RVA；已按 `SectionAlignment` 对齐；未对齐则向上对齐）；
   - `new_size_of_image = new_va + align_up(sbat_len, SectionAlignment)`；
   - `new_raw_ptr = align_up(旧文件长度, FileAlignment)`；
   - `new_raw_size = align_up(sbat_len, FileAlignment)`。
3. 写入：
   - COFF `NumberOfSections += 1`；
   - Optional Header `SizeOfImage = new_size_of_image`；
   - 新节表项（40 字节）：Name `.sbat`、`VirtualSize = sbat_len`、`VirtualAddress = new_va`、`SizeOfRawData = new_raw_size`、`PointerToRawData = new_raw_ptr`、`Characteristics = 0x40000040`（`CNT_INITIALIZED_DATA | MEM_READ`；与 objcopy 实测的 `CONTENTS, ALLOC, LOAD, READONLY, DATA` 一致）；
   - 文件尾补齐到 `new_raw_ptr`，写入 SBAT 字节，再补齐到 `new_raw_ptr + new_raw_size`；
   - `SizeOfHeaders` 不变（前提是第 1 步的空间检查通过）。
4. 输出校验：重新解析并按 §3.1/§3.2 逐项断言；任一不符即删除输出并以非零退出。
5. PE CheckSum：**V1 不求值**，保持原值或置 0，并在 `info`/`verify` 中打印。UEFI 固件不要求 PE CheckSum；`signtool`/`sbsign` 会按自己的规则处理签名后的文件。若后续发现某固件/工具链要求，再作为独立小项加“重算 CheckSum”。

### 3.1 关键不变量

| 字段 | 期望 |
| --- | --- |
| `NumberOfSections` | 旧值 + 1 |
| 新节 `Name` | `.sbat`（8 字节内） |
| 新节 `VirtualAddress` | 旧 `SizeOfImage`（RVA，对齐后） |
| 新节 `VirtualSize` | `sbat_len` |
| 新节 `SizeOfRawData` | `align_up(sbat_len, FileAlignment)` |
| 新节 `PointerToRawData` | `align_up(旧文件长度, FileAlignment)` |
| `SizeOfImage` | 旧值 + `align_up(sbat_len, SectionAlignment)` |
| Certificate Table | 保持 0（未签名） |
| 输出文件长度 | `new_raw_ptr + new_raw_size` |

### 3.2 拒绝矩阵

| 输入 | 行为 |
| --- | --- |
| 非 PE / 截断头 / 坏 `e_lfanew` | 拒绝（`E_NOT_PE`） |
| PE32/PE32+ 之外的 Magic | 拒绝（`E_BAD_MAGIC`） |
| Certificate Table `Size != 0`（已签名） | 拒绝（`E_SIGNED`）；先补节再签名，或从原始未签名件重来 |
| 已存在 `.sbat` | 拒绝（`E_EXISTS`）；上层可显式跳过 |
| 节表无 40 字节空间 | 拒绝（`E_NO_HEADER_ROOM`） |
| `SectionAlignment` / `FileAlignment` 为 0 或非 2 的幂 | 拒绝（`E_BAD_ALIGN`） |
| `SizeOfImage` / 文件长度溢出 `u32` | 拒绝（`E_OVERFLOW`） |
| SBAT 文本为空 / 超过合理上限（建议 1 MiB） | 拒绝（`E_BAD_SBAT`） |
| 输出路径已存在且无 `--force` | 拒绝（`E_OUTPUT_EXISTS`） |

## 4. 验收

### 4.1 对拍金标（发布件，只做 host 侧字节检查）

| 版本 | 输入 `SizeOfImage` | 新节 VMA（绝对） | 补后节数 | 补后 `SizeOfImage` | 备注 |
| --- | --- | --- | --- | --- | --- |
| v2.1.10 | `0x68000` | `0x68000` | 5 → 6 | `0x69000` | `.sbat` 177 B（#210 实测参数） |
| v2.1.11 | `0x72000` | `0x72000` | 5 → 6 | 增长一节 | #281 报告者实测 |
| v2.1.12-rc6 | `0x93000` | `0x140093000` | 5 → 6 | 增长一节 | ImageBase `0x140000000`；D#287 实做 |
| v2.2.1 | `0xa4000` | `0x1400a4000` | 5 → 6 | `0xa5000` | 本项目实测；`.sbat` 0xac B（当前 `sbat.csv`） |

验收命令（示意）：

```bash
pe-sbat add-sbat --input BOOTX64.EFI --output BOOTX64.sbat.efi --sbat sbat.csv
objdump -h BOOTX64.sbat.efi | grep -i sbat   # 必须列出 .sbat
objdump -p BOOTX64.sbat.efi | grep -E 'SizeOfImage|Entry 4'  # Entry 4 必须仍为 0
signtool sign /fd SHA256 /f MOK.pfx BOOTX64.sbat.efi           # 签名仍由外部工具
```

### 4.2 对拍 objcopy

对同一输入、同一 `sbat.csv`：

- 节数、`.sbat` `VirtualAddress`/`VirtualSize`/`SizeOfRawData`/`PointerToRawData`、`SizeOfImage`、文件长度逐项相等；
- 除 PE CheckSum 与可能的头区填充外，**输出逐字节相同**为目标；若不能逐字节相同，必须在 `verify` 中列出差异字段并给出语义等价证明；
- 产物可被 `signtool`/`sbsign` 签名，签名后 `.sbat` 仍在；shim 放行属后续真机验收，不在本工具的单测范围。

### 4.3 负控

至少覆盖 §3.2 的每一行；每个拒绝都不得产生半成品输出（先写临时文件，校验通过后原子重命名）。

## 5. 里程碑

| 阶段 | 内容 | 验收 |
| --- | --- | --- |
| N0 | crate 骨架 + `info` 只读解析器 | 对 v2.1.10 / v2.1.11 / rc6 / v2.2.1 四件输出头字段与 `objdump` 一致；零写 |
| N1 | `add-sbat` + 自校验 + 拒绝矩阵 | §4.1 四行金标全过；§4.2 对拍 objcopy；§4.3 全拒绝路径 |
| N2 | `verify` / `info --json` + Authenticode 镜像哈希（只读，供哈希登记核对） | 与 `sbverify`/`signtool` 的 PE 镜像哈希口径一致（抽样） |
| N3 | 接入 `make-secureboot-cert.ps1`（自动探测 `pe-sbat`，找不到再回退 WSL objcopy）+ Windows/Linux release | Windows Route B 在无 WSL 的机器上完成补节；Linux 脚本可用 `--pe-sbat` 替代 objcopy |

N3 完成前，现有脚本的 WSL 路径保持默认；N3 只增加可选路径，不删除回退。

## 6. 与现有脚本的关系

- `tools/make-secureboot-cert.sh`：Linux 侧继续用 `objcopy`；未来可加 `--pe-sbat PATH` 优先使用本工具。
- `tools/make-secureboot-cert.ps1`：当前 Route B 的补节段调用 `wsl.exe -e objcopy`；N3 后优先调用 `pe-sbat.exe`，WSL 仅作回退。签名始终是原生 `signtool`。
- `docs/faq.md` 路线 B 第 2/3 步：N3 后 Windows 用户不再需要 WSL；FAQ 的“Windows 需要 WSL 补节”注记随之更新。
- OQ#18 的“构建期 `.sbat`”仍是独立问题；本工具可作为 release 管线的 post-link 补节器，但不等于构建期产出。

## 7. 风险与安全约束

- **头区空间**：节表末尾到第一节 raw data 之间若不足 40 字节，V1 直接拒绝；不要为了“能补”去搬移整个文件——那会扩大攻击面。
- **对齐/溢出**：所有 `u32` 字段做 checked arithmetic；拒绝而非截断。
- **已签名输入**：补节会使 Authenticode 失效；工具拒绝签名输入，强制“先补节、后签名”的顺序。
- **CheckSum**：V1 不求值；若未来重算，必须单独测试 `signtool`/`sbsign` 与固件接受度。
- **供应链**：独立 crate、零网络、零第三方二进制；发布件带 SHA-256；输入/输出路径由用户显式给出。
- **不碰硬件**：本工具只读写用户指定的 PE 文件；不打开 BAR、不加载 EFI、不改固件/NVRAM。
- **审计**：所有拒绝路径带稳定错误码；`verify` 输出可粘贴进 issue。

## 8. 参考值来源

- v2.1.10 / v2.2.1：本项目对发布件的实测（FAQ 路线 B 第 3 步、OQ#18）。
- v2.1.11：issue #281 报告者按同一算法实测。
- v2.1.12-rc6：discussion #287 报告者实做，VMA `0x140093000`。
- 当前 Windows 脚本的 WSL 路径：`tools/make-secureboot-cert.ps1` 的 `Add-SbatSection`；Linux 路径：`tools/make-secureboot-cert.sh` 的 `objcopy --add-section`。
