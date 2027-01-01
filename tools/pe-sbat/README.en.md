# pe-sbat — native PE `.sbat` section tool · [中文](README.md)

A small, zero-dependency host-side tool that appends the `.sbat` PE section
required by shim ≥ 15.3, verifies the result, and prints the PE image hash
used by MokManager hash enrollment. It is the native replacement for the
`objcopy` step in Secure Boot Route B; signing stays with `signtool` or
`sbsign`.

It is a detached crate (same lane as `tools/ssdiag` and `tools/falcgen`):
own version, `Cargo.lock`, `target/` directory and release cadence.

## Build and test

```bash
cd tools/pe-sbat
cargo build --release
cargo test
# or from the repo root:
cargo build --release --manifest-path tools/pe-sbat/Cargo.toml
cargo test --manifest-path tools/pe-sbat/Cargo.toml
```

Artifact: `tools/pe-sbat/target/release/pe-sbat.exe` (Windows) or
`tools/pe-sbat/target/release/pe-sbat` (Linux).

## Usage

```text
pe-sbat info <efi> [--json]
pe-sbat add-sbat --input <efi> --output <efi> --sbat <csv> [--force]
pe-sbat verify --input <unsigned> --output <patched> --sbat <csv> [--strict]
pe-sbat hash <efi> [--json]
```

Examples:

```bash
# inspect the loader before touching it
pe-sbat info BOOTX64.EFI

# append sbat.csv; refuses signed input, existing .sbat and no header room
pe-sbat add-sbat --input BOOTX64.EFI --output BOOTX64.sbat.efi --sbat sbat.csv

# byte-exact self-check (our deterministic output)
pe-sbat verify --input BOOTX64.EFI --output BOOTX64.sbat.efi --sbat sbat.csv --strict

# shim/MokManager PE image hash + whole-file SHA-256
pe-sbat hash BOOTX64.sbat.efi
```

Exit codes: `0` success, `1` refused/failed, `2` usage error. Refusals print a
stable `E_*` code (`E_NOT_PE`, `E_SIGNED`, `E_EXISTS`, `E_NO_HEADER_ROOM`,
`E_BAD_ALIGN`, `E_OVERFLOW`, `E_OUTPUT_EXISTS`, `E_VERIFY`, ...).

## Behavior

- **Minimal diff.** Only `NumberOfSections`, `SizeOfImage`,
  `SizeOfInitializedData` and the 40-byte section entry change; the DOS
  header, `e_lfanew`, `TimeDateStamp`, COFF characteristics and CheckSum are
  preserved. `objcopy` rewrites several of those, so byte-identical parity is
  not a goal. `verify` (without `--strict`) tolerates objcopy's header
  rewrites while checking every field that affects loading.
- **Deterministic.** Same input bytes + same SBAT text produce the same
  output bytes; no timestamps or random padding.
- **Atomic.** The output is written to a same-directory temporary file,
  re-read and compared, then renamed. A failure leaves no partial output.
- **Refuses signed input.** Patch first, sign afterwards.
- **No header relocation.** If the section table has no 40 bytes of slack
  before the first raw section, the tool refuses instead of moving data.

## Optional fixture tests

The test suite runs synthetic PE32/PE32+ fixtures unconditionally. Real EFI
files and signing pairs are environment-gated:

```bash
# golden release fixtures named v2.1.10.efi, v2.1.11.efi,
# v2.1.12-rc6.efi, v2.2.1.efi (missing files are skipped)
export PE_SBAT_GOLDEN_DIR=/path/to/fixtures

# same image before/after Authenticode signing; image hashes must match
export PE_SBAT_UNSIGNED=/path/to/unsigned.efi
export PE_SBAT_SIGNED=/path/to/signed.efi

# objcopy on PATH, or an explicit executable path
export PE_SBAT_OBJCOPY=/path/to/objcopy
cargo test
```

## Boundaries

Host-side only: no signing, no keys/MOK/shim management, no USB/NVRAM
changes, no GPU/firmware/MMIO access, no network. It only reads the input and
writes the explicit output path. Build-time `.sbat` production (OQ#18) is a
separate project; this is a post-link tool.

Design/charter: [docs/development/native-pe-sbat-tool.md](../../docs/development/native-pe-sbat-tool.md).
