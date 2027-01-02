# falcgen — first-principles V67 payload generator · [中文](README.md)

> **This is a fully-automatic attack-surface generator: write chain in, payload out.** Feed it one line of arbitrary `addr=value` pairs; it emits a bootable 64000-byte payload — frame grammar, gadget addresses, canary discipline and per-die frame budgets are all resolved by the generator; the human only writes policy.
> **Any target writable at ANY privilege level PL0–3 is theoretically generatable** — no matter which layer the PLM gate blocks host writes at: the write path is the signed firmware itself writing from inside heavy-secure through the fuse window — PLM-immune with arbitrary-address landing (eight address classes proven landed on the GA106 bench: 0x1480/0x1fa824/28/0x8203f0/0x820040/0x8200fc).
> **One boot attacks many targets**: up to **328 writes** per payload on the 20-series, **59** on the 30-series, **6** on the 40-series, plus unlimited host-side follow-up writes once the door is open — one shot = the whole chain, no loop-the-boot cycles.
> The four-family × three-mode matrix is executed cell by cell with per-cell FIELD labels: see [the manual §4.5](../../docs/falcgen-manual.md).

A position-independent fuc5 decoder + narrow interpreter + gadget scanner +
**payload synthesizer**: it consumes only a decrypted booter plaintext,
derives the stack geometry automatically, and synthesizes a byte-verifiable
V67 payload — **the write chain is the payload's only policy input**
(`writes = [(addr, value), ...]`). Feasibility study:
[docs/development/first-principles-payload-generator.md](../../docs/development/first-principles-payload-generator.md).

A crate detached from the repo-root workspace (same lane as
[tools/ssdiag](../ssdiag/): its own version 0.3.4 / Cargo.lock / target dir,
designed for a standalone release). **Zero dependencies, fully offline**:
`synth` needs no NVIDIA assets and no input files; payloads/goldens/plaintexts
never enter git.

## Quick start

```bash
# inside tools/falcgen/ (or add --manifest-path tools/falcgen/Cargo.toml)
cargo build --release        # artifact: tools/falcgen/target/release/falcgen.exe
cargo test                   # unit + pinned-SHA golden self-tests (always run)

# Per-family SS unlock-chain presets (outputs pinned byte-for-byte by
# tests/goldens.rs against the pinned SHAs)
falcgen synth --family tu11x --gate ss                 # = 56e5addb… (pinned; standard four-gate golden: $r3 entry + write-only D27 terminal DEBUGCTRL/FLOORSWEEP/XVE_B/XP3G; loader runs fuse-shadow + clean FLR)
# AD102 BAR1 64G (= cf3566d0…, the eight-card artifact, PROVEN; other 2^n
# sizes emit an UNPROVEN manifest flag)
falcgen synth --family ad102 --gate ss                 # = 703f922c… (default golden: FEAT_PLM + XVE_PLM + RECONFIG_PLM + FEAT_PLM_0 + XVE_D4_PLM + XVE_D0_PLM six-write grammar; serves SS/OVR/XVE/ECC/SR-IOV and retires the feat-only marker)
falcgen synth --family ga102 --gate aon-all --out v67-ga102-aon.bin     # = 82b365aa… (GA102 default 38-write PLM-only all-AON golden; #686 fix; supersedes the 42-write #660 image)
falcgen synth --family ad102 --gate bar1 --bar1-size 64 --out payload.bin
# CMP 40HX (10de:1f0b) full-unlock (SS+Gen3) default six-write payload
# (pinned; aliases 40hx/cmp-gen3; requires the loader host phase)
falcgen synth --family tu102 --gate cmp40hx --out v67-cmp40hx-gen3.bin
# Raw write chain (passes the frame-budget check; over-budget chains are
# refused with the per-die limit table)
falcgen synth --family tu102 --writes 0x409650=0xffffffff,0x1fa828=0

# Pascal/Maxwell BIP3 devinit payload: arbitrary offsets, arbitrary write count
falcgen bip3-gen --writes 0x21354=0,0x21414=0 --zero-sense --en-sw \
  --shadows 1,1,4,1,1,1,1,1 --rom gp104.rom --out pascal.bin
```

`--out` also writes a manifest sidecar `<out>.manifest.txt`: write chain,
marker, expected readbacks, preconditions (FEAT PLM write-enable nibble
[7:4]==8 check, Turing relock-tail note), UNPROVEN flags. Placing a payload
on a stick is a user-gated decision; executing it on hardware is another.

`bip3-gen` emits a BIT 'I' devinit instruction stream (no trailing DONE; the
patcher adds CALL/DONE seams): arbitrary `addr=value` writes, with adjacent
ascending addresses compacted into `0x58` sequences (<=255 values per
instruction, lower with `--seq-max`; total capped by `--max-bytes`, default
65535); `--no-compact` forces one 9-byte `0x7A` per write. `--rom` measures provably free `0x71`
padding with the ssdiag patcher's rules and checks placement (4-byte seam per
run, split only on instruction boundaries); e.g. 100+31 B runs = 123 B usable.
`bip3-gen --rom <vbios> --inspect` scans and reports per-run capacity and
write counts without generating a payload. On Windows, read the live full ROM
directly through the built-in minimal NVAPI wrapper: `--rom nvapi` (alias
`auto`) loads `nvapi64.dll` → `nvapi_QueryInterface` →
`NvAPI_GPU_GetVbiosImage` (V2 16-byte request struct + capacity ladder); no
external tool or temp file, image stays in memory. `--gpu-bus <bus>` selects
the physical GPU by PCI bus (preferred exact selector); `--gpu <index>` is
the 0-based fallback. With >1 NVAPI GPU and no selector it refuses and lists
every GPU's index/bus/PCI ID instead of guessing. On Linux use
`tools/diag-unlock.py --dump-vbios stock.rom` for best-effort full-ROM
extraction (pci-sysfs rom first, BAR0 NV_PROM fallback; if both fail it
reports that `NvAPI_GPU_GetVbiosImage` is NOT_IMPLEMENTED in the Linux
driver), then pass `--rom stock.rom`. A manually dumped ROM still works via
`--rom <file>`.
Safety gates: FUSECTRL only `{0x04000000,0x04000003,0}`, FUSEADDR/FUSEWDATA/
FUSETIME_* are never emitted; NV_FUSE addresses outside the known allowlist
are allowed for research but the ssdiag patcher's fuse gate requires them to
match the stock baseline. **Artifact boundary**: the `bip3-gen` payload and
manifest contain only first-principles BIP3 opcodes and caller-supplied
numeric values — zero NVIDIA VBIOS/firmware bytes; `--rom` is a read-only
capacity measurement and copies no ROM content. Patching the payload into a
full ROM still yields an image containing stock NVIDIA bytes; keep it out of
git.

## Subcommands

| Command | Purpose |
|---|---|
| `dis` | Position-independent fuc5 disassembly (`--crypt` enables the CRYPT feature bit, required for booter images; `--fuc4` switches to fuc4; `--from/--count` decode N instructions from a VA; `--all-offsets` decodes every byte offset for mid-entry gadget hunting) |
| `scan` | Gadget classification (forward-walk, unknown-tolerant; 17/17 known entry sites hit; `--crypt`/`--fuc4`) |
| `composite` | Composite gadget walk (follows lcall/ret with the interpreter's call ABI, reports net frame cost; `--max-depth`/`--dump`/`--check`/`--crypt`/`--fuc4`) |
| `lst-compare` | envydis oracle diff (offset + mnemonic pairs only; oplen is not compared; zero-divergence acceptance; `--crypt`/`--fuc4`) |
| `run` | Narrow fuc5 interpreter (plaintext-fed, MMIO-stubbed, DMA-as-copy; `--break`/`--trace`/`--no-stop-after-dma`/`--dmem-file`/`--dmem-at`/`--start-pc`/`--start-sp`) |
| `sim` | Full-flow replay with architecture-based family selection (static IMEM/DMEM + per-step trace; `--full-flow`/`--param`/`--stall`/`--stall-reads-after`/`--start-pc`/`--start-sp`/`--r0/--r1/--r3/--r9`) |
| `synth` | Payload synthesis: raw write chain or gate preset + frame-budget check + golden diff + manifest |
| `bip3-dis` | Pascal/Maxwell VBIOS devinit (BIT 'I' BIP3 bytecode) disassembly (control-flow walk from the BIT 'I' main script entry by default; `--entry`/`--ram-groups`/`--count`; full opcode table incl. Volta-era entries, per-opcode provenance) |
| `bip3-walk` | BIP3 control-flow walk + opcode histogram + NV_FUSE-block write set + PR #653 fuse-gate verdict (FUSECTRL whitelist/allowlist incl. PR #674 `OPT_NVENC_DISABLE` and the GP104/GP100 GPC/TPC/PES + `_CP` mirror unlock registers; read-only) |
| `bip3-gen` | Generic BIP3 devinit payload generator: arbitrary offsets and write counts (`--writes` repeatable or `--writes-file`); optional `--zero-sense`/`--en-sw`/`--shadows`/`--skip-shadow`; auto `0x58` compaction of adjacent addresses (`--no-compact` disables); `--rom` measures free `0x71` capacity and checks placement; `--out`/`--golden`/manifest; FUSECTRL whitelist + OTP gates |

## Milestones (all landed)

- **G0** Position-independent decoder (Rust transcription of envydis/falcon.c,
  18 tables, + core-dis semantics): 54,670 instructions across five decrypted
  booter segments, zero mismatches; 360 sampled non-canonical offsets agree
  per-offset (env-gated oracle). Erratum: the "unknown bytes" were
  **crypt-gated instructions, not a table gap** — with crypt on, all five
  segments decode with zero unknowns; the SEC entry opens with `csigclr` +
  a csecret/cxor key-zeroing sequence — the interpreter is fixed to
  `FUC5_CRYPT`, while dis/scan/composite/lst-compare default to `FUC5`
  (crypt off) and need an explicit `--crypt` for booter images
  (`--fuc4` selects the fuc4 variant).
- **G1** Stack-geometry derivation (interpreter trace): live frames
  0xFF38/40/44/4C, stride 0x18, copy base 0x600, main SP 0xFFF0 — all
  trace-proven.
- **G2** Golden tables reproduced byte-for-byte: TU102 `b0ec9029…` /
  GA102 `2a0aa1f8…` (historical 1-write; default 38-write PLM-only `82b365aa…`) / AD102 `703f922c…` (the 2027-01-02 default
  FEAT+XVE+RECONF+XVE_D4+XVE_D0 six-write golden; the legacy four-write chain
  `44c36b2d…` remains reproducible through `synth_ad102`).
- **G3** TU116, the first fully first-principles die (`--gate ss` now pins
  the standard golden `56e5addb…`: `$r3` entry + write-only 0xD27 terminal,
  four-gate chain DEBUGCTRL_PLM/FLOORSWEEP_PLM/XVE_B_PLM/XP3G_PLM0; the
  downstream cmp30hx-unlocker-proven path has the payload open those four
  gates, then the loader's volatile fuse-shadow Gen3 host stage (Row-0/1
  re-sense) + clean post-Gen3 FLR reaches Windows acceptance. History:
  `a09fd699…` (0.3.3 two-write SS chain, EFI-green but OS-side unresolved),
  `e33c2c23…` (0x7E62 stock terminal) FIELD-DEAD from pre-driver
  read-doorbell starvation, `c79208ac…` (0x7E9A park tail) skipped the D27
  release, and old `1db35f51…`).
- **Golden self-tests need no golden files**: synth is a pure function, so
  `tests/goldens.rs` pins the preset outputs to the pinned SHAs — the digest
  is the proof.

## What this adds (vs. hand-editing constants)

1. **Zero-touch cross-die porting** — geometry (gadget sites, live-frame
   slots, stride, stack layout) derived from the decrypted booter segment
   alone; the marginal cost of a new die = one debug key + one command.
   TU116 (GTX 16 series) is the first die produced with no upstream table.
2. **Automated validation for beyond-grammar structures** — many-write
   chains, tail re-layout, alternate teardowns: golden reproduction plus the
   `sim/` behavioral harness (`sim::run_payload_chain` through the PLM
   privilege model), not try-and-read-back.
3. **Extending the reachable surface itself** — new primitives (widths,
   DMA-carried writes, read-modify-write) require new gadget derivation;
   G0/G1 are the prerequisites.

Hard boundary: a die without a broken debug key has no generator input
(TU = key family #6, GA = #37 are broken; AD/GA100 plaintexts on file). The
per-die write budget (tu102=2, tu11x=4, ga102=1, ad102 legacy 4 / `--gate ss`
six-write grammar) is a mechanical boundary — larger chains go through
`--gate pivot` (tu102 2..=328, ga102 2..=59, PIVOT_MAX_WRITES /
GA102_PIVOT_MAX_WRITES); see the
[gate inventory and smashing-boundary ledger](../../docs/gate-inventory.md).

## Discipline

- Constitution §1.8: fully offline, zero GPU contact; hardware execution is a
  separately gated decision (milestone gate + explicit confirmation).
- Turing handoff: PLM-open handoff is refused by Linux 580.x GSP-RM
  (issue #246); the relock tail writes the factory value `0xffffff8f` with
  SS intact and is the only proven shape (the `0xffffffef` readback is
  silicon stickiness, board-variable; the manifest notes this per family).
- The payload's DMEM constants are backed on prod by "the upstream tables are
  field-proven"; when a pinned version changes, re-review exploitability as a
  first-class property.

## Docs and layout

- Manual and design rationale: [docs/falcgen-manual.md](../../docs/falcgen-manual.md)
- Gate inventory and smashing boundary (horizontal-expansion ledger):
  [docs/gate-inventory.md](../../docs/gate-inventory.md)
- `src/`: isa/decode/scan/interp/compo/sim/synth + CLI (`main.rs`, `lib.rs`);
  `tests/oracle.rs`: envydis
  ground-truth tests (env-gated: `FALCGEN_SEC_DIR` points at the RE
  workspace plaintexts, `FALCGEN_ENVYDIS` is a WSL envydis prefix — wsl.exe
  stdin piping from Windows is not binary-safe, so the test runs a script
  inside WSL). Silent skip when unset.
- `gadget_scan.py`: historical Python prototype (superseded by
  `src/scan.rs`), kept as feasibility evidence.

License: GPL-2.0-only (repo-root LICENSE).
