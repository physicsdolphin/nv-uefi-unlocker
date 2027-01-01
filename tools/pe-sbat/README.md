# pe-sbat — 原生 PE `.sbat` 补节工具 · [English](README.en.md)

一个零依赖的宿主侧小工具：给未签名 PE 追加 shim ≥ 15.3 要求的 `.sbat`
节、校验结果，并打印 MokManager 哈希登记所用的 PE image hash。它是
Secure Boot 路线 B 中 `objcopy` 补节步骤的原生替代；签名仍由 `signtool`
或 `sbsign` 完成。

独立 crate（与 `tools/ssdiag`、`tools/falcgen` 同车道）：独立版本、
`Cargo.lock`、`target/` 与发布节奏。

## 构建与测试

```bash
cd tools/pe-sbat
cargo build --release
cargo test
# 或在仓库根目录：
cargo build --release --manifest-path tools/pe-sbat/Cargo.toml
cargo test --manifest-path tools/pe-sbat/Cargo.toml
```

产物：Windows `tools/pe-sbat/target/release/pe-sbat.exe`；Linux
`tools/pe-sbat/target/release/pe-sbat`。

## 用法

```text
pe-sbat info <efi> [--json]
pe-sbat add-sbat --input <efi> --output <efi> --sbat <csv> [--force]
pe-sbat verify --input <unsigned> --output <patched> --sbat <csv> [--strict]
pe-sbat hash <efi> [--json]
```

示例：

```bash
# 只读检查 loader
pe-sbat info BOOTX64.EFI

# 追加 sbat.csv；已签名输入、已有 .sbat、头区无空位都会拒绝
pe-sbat add-sbat --input BOOTX64.EFI --output BOOTX64.sbat.efi --sbat sbat.csv

# 对本工具的自产输出做逐字节自检
pe-sbat verify --input BOOTX64.EFI --output BOOTX64.sbat.efi --sbat sbat.csv --strict

# shim/MokManager 的 PE image hash + 整文件 SHA-256
pe-sbat hash BOOTX64.sbat.efi
```

退出码：`0` 成功、`1` 拒绝/失败、`2` 用法错误；拒绝时 stderr 带稳定
`E_*` 码（`E_NOT_PE`、`E_SIGNED`、`E_EXISTS`、`E_NO_HEADER_ROOM`、
`E_BAD_ALIGN`、`E_OVERFLOW`、`E_OUTPUT_EXISTS`、`E_VERIFY` 等）。

## 行为

- **最小差分**：只改 `NumberOfSections`、`SizeOfImage`、
  `SizeOfInitializedData` 与 40 字节节项；DOS 头、`e_lfanew`、
  `TimeDateStamp`、COFF characteristics、CheckSum 保持原值。`objcopy`
  会重写其中几项，因此不追求逐字节等同；`verify`（不带 `--strict`）允许
  objcopy 的头区重写，但逐项检查所有影响加载的字段。
- **确定性**：相同输入字节 + 相同 SBAT 文本 → 相同输出字节；不写时间戳、
  不写随机填充。
- **原子写**：先写同目录临时文件，回读比对通过后再重命名；失败不留半成品。
- **拒绝已签名输入**：必须先补节、后签名。
- **不搬移头区**：节表后没有 40 字节空位时直接拒绝，不移动既有数据。

## 可选 fixture 测试

合成 PE32/PE32+ 测试无条件运行；真实 EFI 与签名对由环境变量门控：

```bash
# 金标文件名：v2.1.10.efi、v2.1.11.efi、v2.1.12-rc6.efi、v2.2.1.efi
# 缺失的文件会跳过
export PE_SBAT_GOLDEN_DIR=/path/to/fixtures

# 同一镜像签名前/后：image hash 必须相等
export PE_SBAT_UNSIGNED=/path/to/unsigned.efi
export PE_SBAT_SIGNED=/path/to/signed.efi

# objcopy 在 PATH 中，或显式指定路径
export PE_SBAT_OBJCOPY=/path/to/objcopy
cargo test
```

## 边界

仅宿主侧：不签名、不管理密钥/MOK/shim、不改 U 盘/NVRAM、不接触
GPU/固件/MMIO、不联网；只读输入并写显式指定的输出路径。构建期直接产出
`.sbat`（OQ#18）是另一个项目；本工具是链接后/post-link 工具。

设计与立项书：[docs/development/native-pe-sbat-tool.md](../../docs/development/native-pe-sbat-tool.md)。
