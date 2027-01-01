//! Pure, host-testable AML structure scanner for the three-tier
//! `\tx-acpi-patch.txt` arm: read-only classification of GPU rail-cut
//! paths (scan tier) and method-body location for v2 locator edits
//! (patch tier). Design + corpus validation: docs/acpi-autoscan-study.md;
//! this is the Rust twin of `tools/acpi_autoscan.py` - same rules, same
//! pick semantics, same fail-closed refusals.
//!
//! Parsing: linear term-list walk (top-level named-object grammar is a
//! closed set) with lenient resync for conditional bodies and the
//! unexplored tail, plus a bad-marked raw-scan forest as the final
//! fallback - raw containers are heavily used on real tables (the strict
//! walk degrades early on big DSDTs), so all three grades carry real
//! weight; preference is Strict > Tail > Raw.
//!
//! Targeting rules (corpus: 3/3 ground-truth sets PASS, 0 false
//! positives):
//! - rule-a: PowerResource._OFF whose fully-qualified scope path is the
//!   strong anchor or a segment-boundary descendant of it;
//! - rule-b: zero-arg method, multiple per-scope definitions, exactly one
//!   anchored, AND a rail-cut signature (name POFF or PWRG in body);
//! - rule-c: GC6I (vocabulary; GC6O wake direction is never a target),
//!   zero-arg, invoked from an anchored scope (definition may live
//!   outside - Y9000K: \_SB.PC00.GC6I called from PEGP.NVJT).
//! Everything else refuses. Weak anchors (no _ADR match anywhere; PEGx
//! name fallback) refuse ALL ambiguous same-name sites.
//!
//! Constitution mapping: scan tier is read-only (writes only its report
//! to the boot volume); patch tier write discipline lives in
//! acpi_patch(_core).rs unchanged - this module only LOCATES. Identity is
//! the GPU BDF anchor for classification and the whole-table SHA-256 pin
//! for patching; a missing anchor refuses (§1.5 spirit, fail-closed).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::ToString;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

#[path = "acpi_call_core.rs"]
pub(crate) mod acpi_call_core;
pub use acpi_call_core::MethodCallSite;

// ---------------------------------------------------------------------------
// Caps - every unbounded shape gets one; exceeding is a refusal, not a
// heuristic.
// ---------------------------------------------------------------------------
pub const MAX_CONTAINERS: usize = 8192;
pub const MAX_RAW_CONTAINERS: usize = 65536; // 32x headroom for large multi-GPU servers
pub const MAX_METHODS: usize = 65536;
pub const MAX_ADR_ENTRIES: usize = 256;
/// Raw NameOp constant scan cap (Q60): a malformed 1 MiB table can pack
/// thousands of NameSeg+Dword shapes; refuse instead of unbounded alloc.
pub const MAX_NAMED_NAMES: usize = 16384;
/// Strong-anchor path cap (Q68): raised from MAX_TARGETS to 256;
/// reaching it is an advisory warning, never a refusal. At 8 GPUs this
/// still allows 32 anchor paths per GPU.
pub const MAX_ANCHORS: usize = 256;
/// Classification target cap: 8 GPUs x up to 8 targets per GPU.
pub const MAX_TARGETS: usize = 64;
pub const MAX_BODY_REFS: usize = 64;
pub const MAX_PATH_SEGS: usize = 16;
pub const MAX_CHAIN: usize = 24;
pub const WALK_DEPTH: usize = 16;
// 表达式 TermArg 递归跳过深度上限，防止恶意嵌套 AML 耗尽 UEFI 栈。
const TERM_ARG_DEPTH: usize = 32;
pub const MAX_TABLE: usize = 16 * 1024 * 1024; // 16x headroom for large server DSDTs

const METHOD_OP: u8 = 0x14;
const NAME_OP: u8 = 0x08;
const SCOPE_OP: u8 = 0x10;
const ALIAS_OP: u8 = 0x06;
const EXTERNAL_OP: u8 = 0x15;
const IF_OP: u8 = 0xA0;
const ELSE_OP: u8 = 0xA1;
const WHILE_OP: u8 = 0xA2;
const BYTE_OP: u8 = 0x0A;
const WORD_OP: u8 = 0x0B;
const DWORD_OP: u8 = 0x0C;
const STRING_OP: u8 = 0x0D;
const QWORD_OP: u8 = 0x0E;
const BUFFER_OP: u8 = 0x11;
const PACKAGE_OP: u8 = 0x12;
const EXT_OP: u8 = 0x5B;
const EXT_OPREGION: u8 = 0x80;
const EXT_FIELD: u8 = 0x81;
const EXT_DEVICE: u8 = 0x82;
const EXT_PROCESSOR: u8 = 0x83;
const EXT_POWERRES: u8 = 0x84;
const EXT_THERMALZONE: u8 = 0x85;
const EXT_INDEXFIELD: u8 = 0x86;
const EXT_BANKFIELD: u8 = 0x87;
const EXT_DATAREGION: u8 = 0x88;

/// Extra fixed bytes between a container's NameSeg and its TermList body.
fn container_tail(sub: u8) -> usize {
    match sub {
        EXT_PROCESSOR => 6,
        EXT_POWERRES => 3,
        _ => 0,
    }
}

/// Rail-cut signature vocabulary (evidence only - never a target list).
const EVIDENCE_VOCAB: [&str; 16] = [
    "PWRG", "RSTG", "SCLK", "SPCX", "SPCO", "PIN_", "SGOV", "GGOV", "VGC6",
    "DL23", "POFF", "PON_", "GC6I", "GC6O", "LNRD", "PGOF",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // Degrade/NotFound are report-side labels; Ambiguous/Locator gate the patch tier
pub enum ScanError {
    /// Table malformed beyond conservative recovery; classification is
    /// refused for that table (the report notes it, nothing is written).
    Degrade(&'static str),
    /// Locator (edit method ... line) did not resolve: unknown method,
    /// parent mismatch, or ambiguous without pick.
    Ambiguous,
    NotFound,
    Caps,
    /// Call locator (edit call ...) failure with the exact walker or
    /// selection reason, preserved instead of flattened to Ambiguous.
    Call(&'static str),
}

// ---------------------------------------------------------------------------
// AML primitives
// ---------------------------------------------------------------------------

/// (length including marker, offset of first content byte). ACPI 6.x
/// 20.2.4.3.
pub(crate) fn pkg_length(b: &[u8], at: usize) -> Option<(usize, usize)> {
    let lead = *b.get(at)?;
    let n = (lead >> 6) as usize;
    if at + n >= b.len() {
        return None;
    }
    if n == 0 {
        return Some(((lead & 0x3F) as usize, at + 1));
    }
    let mut v = (lead & 0x0F) as usize;
    for i in 0..n {
        v |= (*b.get(at + 1 + i)? as usize) << (4 + 8 * i);
    }
    Some((v, at + n + 1))
}

pub(crate) fn is_name_seg(s: &[u8]) -> bool {
    s.len() == 4
        && s.iter()
            .all(|&c| (0x41..=0x5A).contains(&c) || (0x30..=0x39).contains(&c) || c == 0x5F)
}

fn seg_str(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

/// NameSeg or rooted/prefixed NamePath at `off` -> (name, consumed).
/// ACPI 20.2.5: 0x2E = DualNamePrefix (2 segs, no count), 0x2F =
/// MultiNamePrefix (count first). Consumed INCLUDES prefix bytes.
pub fn parse_name(b: &[u8], off: usize) -> Option<(String, usize)> {
    let start = off;
    let mut o = off;
    let mut prefix = String::new();
    if *b.get(o)? == 0x5C {
        prefix.push('\\');
        o += 1;
    }
    while *b.get(o)? == 0x5E {
        prefix.push('^');
        o += 1;
    }
    match *b.get(o)? {
        0x00 => Some((String::new(), o + 1 - start)),
        0x2E => {
            o += 1;
            let mut name = prefix;
            for i in 0..2 {
                let s = b.get(o + 4 * i..o + 4 * i + 4)?;
                if !is_name_seg(s) {
                    return None;
                }
                if i > 0 {
                    name.push('.');
                }
                name.push_str(&seg_str(s));
            }
            Some((name, o + 8 - start))
        }
        0x2F => {
            o += 1;
            let n = *b.get(o)? as usize;
            if n == 0 || n > MAX_PATH_SEGS {
                return None;
            }
            o += 1;
            let mut name = prefix;
            for i in 0..n {
                let s = b.get(o + 4 * i..o + 4 * i + 4)?;
                if !is_name_seg(s) {
                    return None;
                }
                if i > 0 {
                    name.push('.');
                }
                name.push_str(&seg_str(s));
            }
            Some((name, o + 4 * n - start))
        }
        _ => {
            let s = b.get(o..o + 4)?;
            if !is_name_seg(s) {
                return None;
            }
            Some((prefix + &seg_str(s), o - start + 4))
        }
    }
}

/// 跳过一个 Target（NullName 0x00 或 SuperName），受 limit 与深度上限约束。
fn skip_target_inner(
    b: &[u8],
    off: usize,
    limit: usize,
    depth: usize,
    marks: &mut Option<&mut Vec<(usize, usize)>>,
) -> Option<usize> {
    if depth >= TERM_ARG_DEPTH || off >= limit || limit > b.len() {
        return None;
    }
    if b[off] == 0x00 {
        Some(off + 1)
    } else {
        skip_super_name_inner(b, off, limit, depth, marks)
    }
}

/// 跳过一个 SuperName（Local/Arg/Debug/RefOf/DerefOf/Index 或非空 NameString）。
fn skip_super_name_inner(
    b: &[u8],
    off: usize,
    limit: usize,
    depth: usize,
    marks: &mut Option<&mut Vec<(usize, usize)>>,
) -> Option<usize> {
    if depth >= TERM_ARG_DEPTH || off >= limit || limit > b.len() {
        return None;
    }
    let end = match b[off] {
        0x60..=0x6E => off + 1,
        EXT_OP => {
            if off + 2 <= limit && b[off + 1] == 0x31 {
                off + 2
            } else {
                return None;
            }
        }
        0x71 => skip_super_name_inner(b, off + 1, limit, depth + 1, marks)?,
        0x83 => skip_super_name_inner(b, off + 1, limit, depth + 1, marks)?,
        0x88 => {
            let e1 = skip_term_arg_inner(b, off + 1, limit, depth + 1, marks)?;
            let e2 = skip_term_arg_inner(b, e1, limit, depth + 1, marks)?;
            skip_target_inner(b, e2, limit, depth + 1, marks)?
        }
        _ => {
            let (name, nlen) = parse_name(b, off)?;
            if name.is_empty() {
                return None;
            }
            off.checked_add(nlen)?
        }
    };
    if end > limit || end > b.len() || end <= off {
        None
    } else {
        Some(end)
    }
}

/// 在 [off, limit) 内递归跳过一个 TermArg（含常量、包、引用与常见 Type-2
/// 算术/位运算/逻辑表达式），可选记录嵌套字符串/Buffer/Package 的不透明区间。
fn skip_term_arg_inner(
    b: &[u8],
    off: usize,
    limit: usize,
    depth: usize,
    marks: &mut Option<&mut Vec<(usize, usize)>>,
) -> Option<usize> {
    if depth >= TERM_ARG_DEPTH || off >= limit || limit > b.len() {
        return None;
    }
    let x = b[off];
    let end = match x {
        BYTE_OP => off + 2,
        WORD_OP => off + 3,
        DWORD_OP => off + 5,
        QWORD_OP => off + 9,
        STRING_OP => {
            let mut e = off + 1;
            loop {
                if e >= limit {
                    return None;
                }
                match b.get(e) {
                    None => return None,
                    Some(0x00) => break e + 1,
                    Some(_) => e += 1,
                }
            }
        }
        // BufferOp(0x11) / PackageOp(0x12) / VarPackageOp(0x13) 均为 PkgLength 封界。
        BUFFER_OP | PACKAGE_OP | 0x13 => {
            let pl = pkg_length(b, off + 1)?;
            if pl.0 == 0 {
                return None;
            }
            off.checked_add(1 + pl.0)?
        }
        0x00..=0x06 | 0xFF => off + 1,
        0x60..=0x6E => off + 1,
        EXT_OP => {
            let sub = *b.get(off + 1)?;
            match sub {
                // RevisionOp / DebugOp / TimerOp
                0x30 | 0x31 | 0x33 => off + 2,
                // CondRefOf(SuperName, Target)
                0x12 => {
                    let e1 = skip_super_name_inner(b, off + 2, limit, depth + 1, marks)?;
                    skip_target_inner(b, e1, limit, depth + 1, marks)?
                }
                _ => return None,
            }
        }
        // 二元运算 + Target（Add/Concat/Subtract/Multiply/Shift/Bitwise/Mod/Index/ToString）。
        0x72 | 0x73 | 0x74 | 0x77 | 0x79 | 0x7A | 0x7B | 0x7C | 0x7D | 0x7E
        | 0x7F | 0x84 | 0x85 | 0x88 | 0x9C => {
            let e1 = skip_term_arg_inner(b, off + 1, limit, depth + 1, marks)?;
            let e2 = skip_term_arg_inner(b, e1, limit, depth + 1, marks)?;
            skip_target_inner(b, e2, limit, depth + 1, marks)?
        }
        // Divide(Dividend, Divisor, RemainderTarget, QuotientTarget)
        0x78 => {
            let e1 = skip_term_arg_inner(b, off + 1, limit, depth + 1, marks)?;
            let e2 = skip_term_arg_inner(b, e1, limit, depth + 1, marks)?;
            let t1 = skip_target_inner(b, e2, limit, depth + 1, marks)?;
            skip_target_inner(b, t1, limit, depth + 1, marks)?
        }
        // 一元运算/类型转换 + Target（Not/FindSet*Bit/ToBuffer/To*String/ToInteger）。
        0x80 | 0x81 | 0x82 | 0x96 | 0x97 | 0x98 | 0x99 => {
            let e1 = skip_term_arg_inner(b, off + 1, limit, depth + 1, marks)?;
            skip_target_inner(b, e1, limit, depth + 1, marks)?
        }
        // Store(TermArg, SuperName)
        0x70 => {
            let e1 = skip_term_arg_inner(b, off + 1, limit, depth + 1, marks)?;
            skip_super_name_inner(b, e1, limit, depth + 1, marks)?
        }
        // 一元 SuperName 运算（RefOf/Increment/Decrement/SizeOf/ObjectType）。
        0x71 | 0x75 | 0x76 | 0x87 | 0x8E => {
            skip_super_name_inner(b, off + 1, limit, depth + 1, marks)?
        }
        // DerefOf(SuperName)
        0x83 => skip_super_name_inner(b, off + 1, limit, depth + 1, marks)?,
        // 二元逻辑/比较（无 Target：LAnd/LOr/LEqual/LGreater/LLess）。
        0x90 | 0x91 | 0x93 | 0x94 | 0x95 => {
            let e1 = skip_term_arg_inner(b, off + 1, limit, depth + 1, marks)?;
            skip_term_arg_inner(b, e1, limit, depth + 1, marks)?
        }
        // LNot(TermArg)
        0x92 => skip_term_arg_inner(b, off + 1, limit, depth + 1, marks)?,
        // Mid(Source, Index, Length, Target)
        0x9E => {
            let e1 = skip_term_arg_inner(b, off + 1, limit, depth + 1, marks)?;
            let e2 = skip_term_arg_inner(b, e1, limit, depth + 1, marks)?;
            let e3 = skip_term_arg_inner(b, e2, limit, depth + 1, marks)?;
            skip_target_inner(b, e3, limit, depth + 1, marks)?
        }
        _ => {
            let (name, nlen) = parse_name(b, off)?;
            if name.is_empty() {
                return None;
            }
            off.checked_add(nlen)?
        }
    };
    if end > limit || end > b.len() || end <= off {
        return None;
    }
    if matches!(x, STRING_OP | BUFFER_OP | PACKAGE_OP | 0x13) {
        if let Some(m) = marks.as_mut() {
            m.push((off, end));
        }
    }
    Some(end)
}

/// Skip one TermArg (NameOp values, OpRegion offset/len, etc.) within `limit`.
fn skip_term_arg(b: &[u8], off: usize, limit: usize) -> Option<usize> {
    skip_term_arg_inner(b, off, limit, 0, &mut None)
}

// ---------------------------------------------------------------------------
// Container discovery
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    Strict,
    Tail,
    Raw,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Container {
    /// "Scope" | "Device" | "Processor" | "PowerRes" | "ThermalZone"
    pub kind: &'static str,
    pub name: String,
    pub op_off: usize,
    /// TermList body window [start, end)
    pub start: usize,
    pub end: usize,
    pub grade: Grade,
}

/// Linear term-list walk collecting containers. `lenient` advances on
/// unknown bytes (resync) instead of stopping; conditional bodies and the
/// post-degradation tail always run leniently. Only containers are
/// recorded - methods and _ADR names use dedicated validated scans.
fn walk_containers(b: &[u8], start: usize, end: usize, depth: usize, lenient: bool,
                   out: &mut Vec<Container>) -> bool {
    let mut off = start;
    let mut degraded = false;
    while off < end {
        let x = b[off];
        if x == EXT_OP && off + 1 < end {
            let sub = b[off + 1];
            if matches!(sub, EXT_DEVICE | EXT_THERMALZONE | EXT_PROCESSOR | EXT_POWERRES) {
                let Some((length, p)) = pkg_length(b, off + 2) else {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                };
                let stop = off + 2 + length;
                if stop > end {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                }
                let Some((name, nlen)) = parse_name(b, p) else {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                };
                let bare = name.trim_start_matches(['\\', '^']);
                if bare.len() != 4 || !is_name_seg(bare.as_bytes()) {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                }
                let cs = p + nlen + container_tail(sub);
                if cs > stop {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                }
                if out.len() < MAX_CONTAINERS {
                    out.push(Container {
                        kind: match sub {
                            EXT_DEVICE => "Device",
                            EXT_THERMALZONE => "ThermalZone",
                            EXT_PROCESSOR => "Processor",
                            _ => "PowerRes",
                        },
                        name,
                        op_off: off,
                        start: cs,
                        end: stop,
                        grade: if lenient { Grade::Tail } else { Grade::Strict },
                    });
                    if depth < WALK_DEPTH {
                        degraded |= walk_containers(b, cs, stop, depth + 1, lenient, out);
                    }
                }
                off = stop;
            } else if matches!(sub, EXT_OPREGION | EXT_FIELD | EXT_INDEXFIELD | EXT_BANKFIELD) {
                if sub == EXT_OPREGION {
                    let Some((_, nlen)) = parse_name(b, off + 2) else {
                        degraded = true;
                        if lenient { off += 1; continue; }
                        break;
                    };
                    let space_end = off + 2 + nlen + 1;
                    if space_end > end {
                        degraded = true;
                        if lenient { off += 1; continue; }
                        break;
                    }
                    let Some(e) = skip_term_arg(b, space_end, end) else {
                        degraded = true;
                        if lenient { off += 1; continue; }
                        break;
                    };
                    let Some(e2) = skip_term_arg(b, e, end) else {
                        degraded = true;
                        if lenient { off += 1; continue; }
                        break;
                    };
                    off = e2;
                } else {
                    let Some((length, _)) = pkg_length(b, off + 2) else {
                        degraded = true;
                        if lenient { off += 1; continue; }
                        break;
                    };
                    let stop = off + 2 + length;
                    if length == 0 || stop > end {
                        degraded = true;
                        if lenient { off += 1; continue; }
                        break;
                    }
                    off = stop;
                }
            } else if sub == EXT_DATAREGION {
                // DataRegion(NameString, TermArg, TermArg, TermArg)（ACPI §20.2.5.2）。
                let Some((_, nlen)) = parse_name(b, off + 2) else {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                };
                let mut e = off + 2 + nlen;
                let mut ok = true;
                for _ in 0..3 {
                    match skip_term_arg(b, e, end) {
                        Some(n) if n <= end => e = n,
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if !ok {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                }
                off = e;
            } else if sub == 0x01 || sub == 0x02 {
                // Mutex(NameString, SyncFlags) / Event(NameString)
                let Some((_, nlen)) = parse_name(b, off + 2) else {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                };
                let extra = if sub == 0x01 { 1 } else { 0 };
                let stop = off + 2 + nlen + extra;
                if stop > end {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                }
                off = stop;
            } else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
        } else if x == SCOPE_OP {
            let Some((length, p)) = pkg_length(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            let stop = off + 1 + length;
            if stop > end {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            let Some((name, nlen)) = parse_name(b, p) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            // Scope (\) carries RootChar + NullName; parse_name returns an
            // empty string for the NullName. Keep the root marker so
            // chain_segs resets the namespace path instead of losing it.
            let root_scope = name.is_empty() && b.get(p) == Some(&0x5C);
            let name = if root_scope { String::from("\\") } else { name };
            let cs = p + nlen;
            if cs > stop {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            if out.len() < MAX_CONTAINERS {
                out.push(Container {
                    kind: "Scope",
                    name,
                    op_off: off,
                    start: cs,
                    end: stop,
                    grade: if lenient { Grade::Tail } else { Grade::Strict },
                });
                if depth < WALK_DEPTH {
                    degraded |= walk_containers(b, cs, stop, depth + 1, lenient, out);
                }
            }
            off = stop;
        } else if x == NAME_OP {
            let Some((_, nlen)) = parse_name(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            let Some(e) = skip_term_arg(b, off + 1 + nlen, end) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            off = e;
        } else if x == METHOD_OP {
            let Some((length, p)) = pkg_length(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            let stop = off + 1 + length;
            if stop > end {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            let Some((_, nlen)) = parse_name(b, p) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            if p + nlen >= stop {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            off = stop;
        } else if x == ALIAS_OP {
            let Some((_, l1)) = parse_name(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            let Some((_, l2)) = parse_name(b, off + 1 + l1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            let stop = off + 1 + l1 + l2;
            if stop > end {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            off = stop;
        } else if x == EXTERNAL_OP {
            let Some((_, nlen)) = parse_name(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            if off + 1 + nlen + 2 > end {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            off = off + 1 + nlen + 2;
        } else if x == IF_OP || x == WHILE_OP {
            let Some((length, p)) = pkg_length(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            let stop = off + 1 + length;
            if stop > end {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            let Some(pred) = skip_term_arg(b, p, stop) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            if depth < WALK_DEPTH {
                // Conditional bodies walk leniently: computational
                // predicates (If (LNotEqual(..))) are everywhere and not
                // conservatively skippable; per-object shape validation
                // still applies.
                degraded |= walk_containers(b, pred, stop, depth + 1, true, out);
            }
            off = stop;
        } else if x == ELSE_OP {
            let Some((length, p)) = pkg_length(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            let stop = off + 1 + length;
            if stop > end {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            if depth < WALK_DEPTH {
                degraded |= walk_containers(b, p, stop, depth + 1, true, out);
            }
            off = stop;
        } else {
            degraded = true;
            if lenient { off += 1; continue; }
            break;
        }
    }
    degraded
}

/// Raw-scan fallback containers (data bytes can mimic opcodes).
fn raw_containers(b: &[u8]) -> Vec<Container> {
    let mut out = Vec::new();
    for off in 36..b.len().saturating_sub(8) {
        let x = b[off];
        if x == SCOPE_OP {
            let Some((length, p)) = pkg_length(b, off + 1) else { continue };
            if length == 0 || off + 1 + length > b.len() {
                continue;
            }
            let Some((name, nlen)) = parse_name(b, p) else { continue };
            let root_scope = name.is_empty() && b.get(p) == Some(&0x5C);
            let name = if root_scope { String::from("\\") } else { name };
            if name.is_empty() || p + nlen > off + 1 + length {
                continue;
            }
            if out.len() < MAX_RAW_CONTAINERS {
                out.push(Container {
                    kind: "Scope", name, op_off: off,
                    start: p + nlen, end: off + 1 + length, grade: Grade::Raw,
                });
            }
        } else if x == EXT_OP && off + 1 < b.len() {
            let kind = match b[off + 1] {
                EXT_DEVICE => "Device",
                EXT_THERMALZONE => "ThermalZone",
                EXT_PROCESSOR => "Processor",
                EXT_POWERRES => "PowerRes",
                _ => continue,
            };
            let Some((length, p)) = pkg_length(b, off + 2) else { continue };
            if length == 0 || off + 2 + length > b.len() {
                continue;
            }
            let Some((name, nlen)) = parse_name(b, p) else { continue };
            let bare = name.trim_start_matches(['\\', '^']);
            if bare.len() != 4 || !is_name_seg(bare.as_bytes()) || p + nlen > off + 2 + length {
                continue;
            }
            let cs = p + nlen + container_tail(b[off + 1]);
            if cs > off + 2 + length {
                continue;
            }
            if out.len() < MAX_RAW_CONTAINERS {
                out.push(Container {
                    kind, name, op_off: off, start: cs, end: off + 2 + length, grade: Grade::Raw,
                });
            }
        }
    }
    out
}

/// Raw containers marked bad on improper partial overlap (one of the pair
/// is certainly data noise).
fn mark_bad(objs: &[Container]) -> Vec<bool> {
    let n = objs.len();
    let mut bad = vec![false; n];
    for i in 0..n {
        for j in 0..n {
            if i == j {
                continue;
            }
            let a = &objs[i];
            let c = &objs[j];
            let partial = (a.start < c.start && c.start < a.end && a.end < c.end)
                || (c.start < a.start && a.start < c.end && c.end < a.end);
            if partial {
                bad[i] = true;
                bad[j] = true;
            }
        }
    }
    bad
}

// ---------------------------------------------------------------------------
// Methods and _ADR names (validated raw scans)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Method {
    pub name: String,
    pub op_off: usize,
    pub body_start: usize,
    pub body_end: usize,
    pub flags: u8,
}

struct MethodScanState {
    out: Vec<Method>,
    truncated: bool,
    /// Opaque-span cap hit: structural filtering is incomplete and the
    /// raw fallback could accept fake definitions inside unrecorded data.
    opaque_truncated: bool,
    /// Byte spans that are structural non-opcode-stream data (method
    /// package spans, container/definition headers, Buffer/Package/String
    /// payloads, Field/IndexField/BankField payloads, skipped conditional
    /// predicates) - the raw fallback scan must never accept a fake 0x14
    /// inside any of them. Stored as sorted, merged disjoint intervals so
    /// large server DSDTs do not hit a linear-scan/count cap.
    opaque: OpaqueRanges,
    /// Conservative final-NameSeg -> argc map for expression skipping
    /// (External MethodObj declarations + Method definitions seen so far).
    arities: Vec<(String, u8)>,
    /// Known non-method object final NameSegs (Name/Alias/OpRegion/Field
    /// elements/External non-method/containers) collected structurally;
    /// the call walker uses this to prove an unresolved expression
    /// NameString is data, never guessing zero args for an unknown call.
    data_segs: Vec<String>,
    /// Structural NameOp constant values (Q65): collected only from the
    /// term-list walk (never from opaque Method/Buffer/String/predicate
    /// payloads), so fake Name(_ADR,...) bytes cannot anchor a GPU.
    named: Vec<(String, Vec<u64>, usize)>,
    named_truncated: bool,
}

fn data_note(st: &mut MethodScanState, name: &str) {
    let last = name
        .rsplit('.')
        .next()
        .unwrap_or(name)
        .trim_start_matches(['\\', '^']);
    if last.len() == 4
        && is_name_seg(last.as_bytes())
        && !st.data_segs.iter().any(|s| s == last)
        && st.data_segs.len() < MAX_METHODS
    {
        st.data_segs.push(String::from(last));
    }
}

/// Parse a Field/IndexField/BankField field list starting at `p` up to
/// `stop`, recording named field units. Returns false on a malformed list
/// (the caller still treats the whole package opaque).
fn collect_field_names(b: &[u8], mut p: usize, stop: usize, st: &mut MethodScanState) -> bool {
    while p < stop {
        let x = b[p];
        match x {
            0x00 => {
                // ReservedField: 0x00 PkgLength (value = bit count; skip
                // only the encoded PkgLength bytes)
                let Some((_bits, next)) = pkg_length(b, p + 1) else { return false };
                p = next;
            }
            0x01 => p = p.saturating_add(3), // AccessField
            0x02 => {
                p += 1;
                if p >= stop {
                    return false;
                }
                if b[p] == BUFFER_OP {
                    let Some((len, _c)) = pkg_length(b, p + 1) else { return false };
                    p = p.checked_add(1 + len).unwrap_or(usize::MAX);
                } else {
                    let Some((name, nlen)) = parse_name(b, p) else { return false };
                    if !name.is_empty() {
                        data_note(st, &name);
                    }
                    p = p.checked_add(nlen).unwrap_or(usize::MAX);
                }
            }
            0x03 => p = p.saturating_add(4), // ExtendedAccessField
            _ => {
                if p + 4 > stop || !is_name_seg(&b[p..p + 4]) {
                    return false;
                }
                let name = seg_str(&b[p..p + 4]);
                data_note(st, &name);
                p += 4;
                let Some((_bits, next)) = pkg_length(b, p) else { return false };
                p = next;
            }
        }
        if p > stop {
            return false;
        }
    }
    p == stop
}

fn arity_note(st: &mut MethodScanState, name: &str, argc: u8) {
    let last = name
        .rsplit('.')
        .next()
        .unwrap_or(name)
        .trim_start_matches(['\\', '^']);
    if last.len() != 4 || !is_name_seg(last.as_bytes()) {
        return;
    }
    if !st.arities.iter().any(|(n, _)| n == last) && st.arities.len() < MAX_METHODS {
        st.arities.push((String::from(last), argc));
    }
}

fn seed_external_arities(b: &[u8], st: &mut MethodScanState) {
    let mut off = 36usize;
    while off + 6 <= b.len() {
        if b[off] == EXTERNAL_OP {
            if let Some((name, nlen)) = parse_name(b, off + 1) {
                if off + 1 + nlen + 2 <= b.len() {
                    let typ = b[off + 1 + nlen];
                    let argc = b[off + 1 + nlen + 1];
                    if typ == 8 && argc <= 7 {
                        arity_note(st, &name, argc);
                    }
                    off += 1 + nlen + 2;
                    continue;
                }
            }
        }
        off += 1;
    }
}

const MAX_OPAQUE_RANGES: usize = 262_144;

type OpaqueRanges = BTreeMap<usize, usize>;

/// Insert [start, end) into the sorted, merged opaque-interval set.
/// Adjacent/overlapping intervals are coalesced so the cap tracks disjoint
/// data spans rather than raw pushes. `BTreeMap` keeps lookups O(log n)
/// instead of the old linear scan over every recorded span.
fn opaque_insert(
    ranges: &mut OpaqueRanges,
    truncated: &mut bool,
    start: usize,
    end: usize,
) {
    if start >= end {
        return;
    }
    let mut s = start;
    let mut e = end;
    if let Some((&ps, &pe)) = ranges.range(..=s).next_back() {
        if pe >= s {
            s = ps;
            if pe > e {
                e = pe;
            }
            ranges.remove(&ps);
        }
    }
    loop {
        let next = ranges.range(s..).next().map(|(&k, &v)| (k, v));
        match next {
            Some((k, v)) if k <= e => {
                ranges.remove(&k);
                if v > e {
                    e = v;
                }
            }
            _ => break,
        }
    }
    if ranges.len() >= MAX_OPAQUE_RANGES {
        *truncated = true;
        return;
    }
    ranges.insert(s, e);
}

fn push_opaque(st: &mut MethodScanState, start: usize, end: usize) {
    opaque_insert(&mut st.opaque, &mut st.opaque_truncated, start, end);
}

fn is_opaque(off: usize, opaque: &OpaqueRanges) -> bool {
    opaque
        .range(..=off)
        .next_back()
        .is_some_and(|(_, &e)| off < e)
}

fn overlaps_opaque(start: usize, end: usize, opaque: &OpaqueRanges) -> bool {
    if start >= end {
        return false;
    }
    if let Some((_, &e)) = opaque.range(..=start).next_back() {
        if e > start {
            return true;
        }
    }
    opaque
        .range(start..)
        .next()
        .is_some_and(|(&s, _)| s < end)
}

/// `skip_term_arg` twin that records Buffer/Package/String payload spans as
/// opaque for the method scan. The returned end must stay within the
/// enclosing term-list/package `limit`: a malformed Name/term must not
/// cross a container boundary and manufacture a fake definition.
fn skip_term_arg_marked(
    b: &[u8],
    off: usize,
    limit: usize,
    st: &mut MethodScanState,
) -> Option<usize> {
    // 仅在顶层表达式完整解析成功后才提交不透明区间，避免失败的半截表达式污染 opaque。
    let mut local_marks: Vec<(usize, usize)> = Vec::new();
    let end = skip_term_arg_inner(b, off, limit, 0, &mut Some(&mut local_marks))?;
    for (s, e) in local_marks {
        push_opaque(st, s, e);
    }
    Some(end)
}

/// Capture a NameOp's integer constant shape structurally (Q65): direct
/// Word/Dword constants, or top-level Dword elements of a Package. Package
/// elements are walked structurally (nested Buffer/String/Package payloads
/// are skipped, never raw-scanned), so fake Dword bytes inside a Buffer or
/// String cannot supply an _ADR value. Returns None for other data shapes.
fn capture_name_const_values(
    b: &[u8],
    voff: usize,
    limit: usize,
    st: &mut MethodScanState,
) -> Option<Vec<u64>> {
    if voff >= limit {
        return None;
    }
    match b[voff] {
        WORD_OP if voff + 3 <= limit => {
            let v = u16::from_le_bytes(b[voff + 1..voff + 3].try_into().unwrap()) as u64;
            Some(vec![v])
        }
        DWORD_OP if voff + 5 <= limit => {
            let v = u32::from_le_bytes(b[voff + 1..voff + 5].try_into().unwrap()) as u64;
            Some(vec![v])
        }
        PACKAGE_OP => {
            let (length, p) = pkg_length(b, voff + 1)?;
            if length == 0 {
                return None;
            }
            let end = voff.checked_add(1 + length)?;
            if end > limit || end > b.len() || p >= end {
                return None;
            }
            // p = NumElements byte; package elements start at p + 1.
            let mut vals: Vec<u64> = Vec::new();
            let mut i = p + 1;
            while i < end {
                if b[i] == DWORD_OP && i + 5 <= end {
                    let v = u32::from_le_bytes(b[i + 1..i + 5].try_into().unwrap()) as u64;
                    vals.push(v);
                    i += 5;
                } else {
                    let n = skip_term_arg_marked(b, i, end, st)?;
                    if n <= i || n > end {
                        return None;
                    }
                    i = n;
                }
            }
            if vals.is_empty() { None } else { Some(vals) }
        }
        _ => None,
    }
}

fn opaque_range_push(
    opaque: &mut OpaqueRanges,
    truncated: &mut bool,
    start: usize,
    end: usize,
) {
    opaque_insert(opaque, truncated, start, end);
}

/// TermArg/expression skipper used to find the predicate boundary of
/// top-level If/While packages without raw-scanning predicate bytes.
/// Method arity comes from a conservative final-NameSeg map seeded with
/// External MethodObj declarations + already-seen Method definitions; an
/// unknown NameString is treated as zero-arg data. Any parse failure makes
/// the caller mark the whole conditional package opaque (fail closed).
struct ExprSkip<'a, 'b> {
    b: &'a [u8],
    arities: &'b [(String, u8)],
    opaque: &'b mut OpaqueRanges,
    opaque_truncated: &'b mut bool,
    pos: usize,
}

const EXPR_SKIP_DEPTH: usize = 48;

impl<'a, 'b> ExprSkip<'a, 'b> {
    fn byte(&self, limit: usize) -> Option<u8> {
        if self.pos >= limit {
            None
        } else {
            self.b.get(self.pos).copied()
        }
    }

    fn skip(&mut self, n: usize, limit: usize) -> Option<()> {
        let end = self.pos.checked_add(n)?;
        if end > limit {
            return None;
        }
        self.pos = end;
        Some(())
    }

    fn pkg(&self, at: usize, limit: usize) -> Option<(usize, usize)> {
        let (len, p) = pkg_length(self.b, at)?;
        if len == 0 {
            return None;
        }
        let end = at.checked_add(len)?;
        if end > limit || p > end {
            return None;
        }
        Some((p, end))
    }

    fn skip_pkg(&mut self, at: usize, limit: usize) -> Option<()> {
        let (_p, end) = self.pkg(at, limit)?;
        self.pos = end;
        Some(())
    }

    fn skip_string(&mut self, limit: usize) -> Option<()> {
        let start = self.pos;
        self.skip(1, limit)?;
        while self.pos < limit {
            let c = self.b[self.pos];
            self.pos += 1;
            if c == 0 {
                opaque_range_push(self.opaque, self.opaque_truncated, start, self.pos);
                return Some(());
            }
        }
        None
    }

    fn skip_name_advance(&mut self, limit: usize) -> Option<String> {
        let (name, nlen) = parse_name(self.b, self.pos)?;
        if name.is_empty() {
            return None;
        }
        if self.pos.checked_add(nlen)? > limit {
            return None;
        }
        self.pos += nlen;
        Some(name)
    }

    fn skip_name_invocation(&mut self, limit: usize, depth: usize) -> Option<()> {
        if depth >= EXPR_SKIP_DEPTH {
            return None;
        }
        let name = self.skip_name_advance(limit)?;
        let last = name.rsplit('.').next().unwrap_or(&name);
        let argc = self
            .arities
            .iter()
            .find(|(n, _)| n == last)
            .map(|&(_, a)| a.min(7) as usize)
            .unwrap_or(0);
        for _ in 0..argc {
            self.skip_expr(limit, depth + 1)?;
        }
        Some(())
    }

    fn skip_super_name(&mut self, limit: usize, depth: usize) -> Option<()> {
        if depth >= EXPR_SKIP_DEPTH {
            return None;
        }
        let x = self.byte(limit)?;
        match x {
            0x00 | 0x60..=0x6E => {
                self.pos += 1;
                Some(())
            }
            0x5B => {
                if self.b.get(self.pos + 1) != Some(&0x31) {
                    return None;
                }
                self.skip(2, limit)
            }
            0x71 | 0x83 => {
                self.pos += 1;
                self.skip_super_name(limit, depth + 1)
            }
            0x88 => {
                self.pos += 1;
                self.skip_expr(limit, depth + 1)?;
                self.skip_expr(limit, depth + 1)?;
                self.skip_target(limit, depth + 1)
            }
            _ if acpi_call_core::is_name_start(x) => {
                self.skip_name_advance(limit).map(|_| ())
            }
            _ => None,
        }
    }

    fn skip_target(&mut self, limit: usize, depth: usize) -> Option<()> {
        if self.byte(limit)? == 0x00 {
            self.pos += 1;
            Some(())
        } else {
            self.skip_super_name(limit, depth)
        }
    }

    fn skip_simple_name(&mut self, limit: usize, depth: usize) -> Option<()> {
        let x = self.byte(limit)?;
        if (0x60..=0x6E).contains(&x) {
            self.pos += 1;
            Some(())
        } else if x == 0x5B && self.b.get(self.pos + 1) == Some(&0x31) {
            self.skip(2, limit)
        } else if acpi_call_core::is_name_start(x) {
            let _ = depth;
            self.skip_name_advance(limit).map(|_| ())
        } else {
            None
        }
    }

    fn skip_package(&mut self, limit: usize, depth: usize) -> Option<()> {
        let at = self.pos + 1;
        let (p, pstop) = self.pkg(at, limit)?;
        self.pos = p;
        self.skip(1, pstop)?; // NumElements
        while self.pos < pstop {
            let before = self.pos;
            self.skip_data_object(pstop, depth + 1)?;
            if self.pos <= before {
                return None;
            }
        }
        if self.pos != pstop {
            return None;
        }
        Some(())
    }

    fn skip_var_package(&mut self, limit: usize, depth: usize) -> Option<()> {
        let at = self.pos + 1;
        let (p, pstop) = self.pkg(at, limit)?;
        self.pos = p;
        self.skip_expr(pstop, depth + 1)?;
        while self.pos < pstop {
            let before = self.pos;
            self.skip_data_object(pstop, depth + 1)?;
            if self.pos <= before {
                return None;
            }
        }
        if self.pos != pstop {
            return None;
        }
        Some(())
    }

    fn skip_data_object(&mut self, limit: usize, depth: usize) -> Option<()> {
        if depth >= EXPR_SKIP_DEPTH {
            return None;
        }
        let x = self.byte(limit)?;
        match x {
            0x00 | 0x01 | 0xFF => {
                self.pos += 1;
                Some(())
            }
            0x0A => self.skip(2, limit),
            0x0B => self.skip(3, limit),
            0x0C => self.skip(5, limit),
            0x0E => self.skip(9, limit),
            0x0D => self.skip_string(limit),
            0x11 => {
                let at = self.pos + 1;
                let (p, pstop) = self.pkg(at, limit)?;
                self.pos = p;
                self.skip_expr(pstop, depth + 1)?;
                self.pos = pstop;
                Some(())
            }
            0x12 => self.skip_package(limit, depth),
            0x13 => self.skip_var_package(limit, depth),
            0x5B if matches!(self.b.get(self.pos + 1), Some(0x30) | Some(0x31) | Some(0x33)) => {
                self.skip(2, limit)
            }
            _ if acpi_call_core::is_name_start(x) => {
                self.skip_name_advance(limit).map(|_| ())
            }
            _ => None,
        }
    }

    fn skip_expr(&mut self, limit: usize, depth: usize) -> Option<()> {
        if depth >= EXPR_SKIP_DEPTH {
            return None;
        }
        let x = self.byte(limit)?;
        if acpi_call_core::is_name_start(x) {
            return self.skip_name_invocation(limit, depth);
        }
        match x {
            0x00 | 0x01 | 0xFF | 0x60..=0x6E => {
                self.pos += 1;
                Some(())
            }
            0x0A => self.skip(2, limit),
            0x0B => self.skip(3, limit),
            0x0C => self.skip(5, limit),
            0x0E => self.skip(9, limit),
            0x0D => self.skip_string(limit),
            0x11 => {
                let at = self.pos + 1;
                let (p, pstop) = self.pkg(at, limit)?;
                self.pos = p;
                self.skip_expr(pstop, depth + 1)?;
                self.pos = pstop;
                Some(())
            }
            0x12 => self.skip_package(limit, depth),
            0x13 => self.skip_var_package(limit, depth),
            0x70 => {
                self.pos += 1;
                self.skip_expr(limit, depth + 1)?;
                self.skip_super_name(limit, depth + 1)
            }
            0x71 => {
                self.pos += 1;
                self.skip_super_name(limit, depth + 1)
            }
            0x72 | 0x73 | 0x74 | 0x77 | 0x79 | 0x7A | 0x7B | 0x7C | 0x7D | 0x7E
            | 0x7F | 0x84 | 0x85 => {
                self.pos += 1;
                self.skip_expr(limit, depth + 1)?;
                self.skip_expr(limit, depth + 1)?;
                self.skip_target(limit, depth + 1)
            }
            0x75 | 0x76 => {
                self.pos += 1;
                self.skip_super_name(limit, depth + 1)
            }
            0x78 => {
                self.pos += 1;
                self.skip_expr(limit, depth + 1)?;
                self.skip_expr(limit, depth + 1)?;
                self.skip_target(limit, depth + 1)?;
                self.skip_target(limit, depth + 1)
            }
            0x80 | 0x81 | 0x82 | 0x96 | 0x97 | 0x98 | 0x99 => {
                self.pos += 1;
                self.skip_expr(limit, depth + 1)?;
                self.skip_target(limit, depth + 1)
            }
            0x83 | 0x87 | 0x8E => {
                self.pos += 1;
                self.skip_super_name(limit, depth + 1)
            }
            0x88 => {
                self.pos += 1;
                self.skip_expr(limit, depth + 1)?;
                self.skip_expr(limit, depth + 1)?;
                self.skip_target(limit, depth + 1)
            }
            0x89 => {
                self.pos += 1;
                self.skip_expr(limit, depth + 1)?;
                self.skip(1, limit)?;
                self.skip_expr(limit, depth + 1)?;
                self.skip(1, limit)?;
                self.skip_expr(limit, depth + 1)?;
                self.skip_expr(limit, depth + 1)
            }
            0x8A | 0x8B | 0x8C | 0x8D | 0x8F => {
                self.pos += 1;
                self.skip_expr(limit, depth + 1)?;
                self.skip_expr(limit, depth + 1)?;
                self.skip_name_advance(limit).map(|_| ())
            }
            0x90 | 0x91 | 0x93 | 0x94 | 0x95 => {
                self.pos += 1;
                self.skip_expr(limit, depth + 1)?;
                self.skip_expr(limit, depth + 1)
            }
            0x92 => {
                self.pos += 1;
                self.skip_expr(limit, depth + 1)
            }
            0x9C => {
                self.pos += 1;
                self.skip_expr(limit, depth + 1)?;
                self.skip_expr(limit, depth + 1)?;
                self.skip_target(limit, depth + 1)
            }
            0x9D => {
                self.pos += 1;
                self.skip_expr(limit, depth + 1)?;
                self.skip_simple_name(limit, depth + 1)
            }
            0x9E => {
                self.pos += 1;
                self.skip_expr(limit, depth + 1)?;
                self.skip_expr(limit, depth + 1)?;
                self.skip_expr(limit, depth + 1)?;
                self.skip_target(limit, depth + 1)
            }
            0x5B => {
                let sub = *self.b.get(self.pos + 1)?;
                match sub {
                    0x30 | 0x31 | 0x33 => self.skip(2, limit),
                    0x12 => {
                        self.skip(2, limit)?;
                        self.skip_super_name(limit, depth + 1)?;
                        self.skip_target(limit, depth + 1)
                    }
                    0x13 => {
                        self.skip(2, limit)?;
                        self.skip_expr(limit, depth + 1)?;
                        self.skip_expr(limit, depth + 1)?;
                        self.skip_expr(limit, depth + 1)?;
                        self.skip_name_advance(limit).map(|_| ())
                    }
                    0x1F => {
                        self.skip(2, limit)?;
                        for _ in 0..6 {
                            self.skip_expr(limit, depth + 1)?;
                        }
                        Some(())
                    }
                    0x20 => {
                        self.skip(2, limit)?;
                        self.skip_name_advance(limit)?;
                        self.skip_target(limit, depth + 1)
                    }
                    0x21 | 0x22 => {
                        self.skip(2, limit)?;
                        self.skip_expr(limit, depth + 1)
                    }
                    0x23 => {
                        self.skip(2, limit)?;
                        self.skip_super_name(limit, depth + 1)?;
                        self.skip(2, limit)
                    }
                    0x24 => {
                        self.skip(2, limit)?;
                        self.skip_super_name(limit, depth + 1)
                    }
                    0x25 => {
                        self.skip(2, limit)?;
                        self.skip_super_name(limit, depth + 1)?;
                        self.skip_expr(limit, depth + 1)
                    }
                    0x26 | 0x27 | 0x2A => {
                        self.skip(2, limit)?;
                        self.skip_super_name(limit, depth + 1)
                    }
                    0x28 | 0x29 => {
                        self.skip(2, limit)?;
                        self.skip_expr(limit, depth + 1)?;
                        self.skip_target(limit, depth + 1)
                    }
                    0x32 => {
                        self.skip(2, limit)?;
                        self.skip(5, limit)?;
                        self.skip_expr(limit, depth + 1)
                    }
                    0x01 => {
                        self.skip(2, limit)?;
                        self.skip_name_advance(limit)?;
                        self.skip(1, limit)
                    }
                    0x02 => {
                        self.skip(2, limit)?;
                        self.skip_name_advance(limit).map(|_| ())
                    }
                    0x80 => {
                        self.skip(2, limit)?;
                        self.skip_name_advance(limit)?;
                        self.skip(1, limit)?;
                        self.skip_expr(limit, depth + 1)?;
                        self.skip_expr(limit, depth + 1)
                    }
                    0x81 | 0x86 | 0x87 => {
                        let at = self.pos + 2;
                        self.skip_pkg(at, limit)
                    }
                    0x82 | 0x83 | 0x84 | 0x85 => {
                        let at = self.pos + 2;
                        let (_p, end) = self.pkg(at, limit)?;
                        opaque_range_push(self.opaque, self.opaque_truncated, self.pos, end);
                        self.pos = end;
                        Some(())
                    }
                    0x88 => {
                        self.skip(2, limit)?;
                        self.skip_name_advance(limit)?;
                        self.skip_expr(limit, depth + 1)?;
                        self.skip_expr(limit, depth + 1)?;
                        self.skip_expr(limit, depth + 1)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

/// Skip one expression starting at `off` inside [off, limit), marking
/// string/buffer payload spans opaque. Returns the position after the
/// expression.
fn skip_expr_marked(
    b: &[u8],
    off: usize,
    limit: usize,
    arities: &[(String, u8)],
    opaque: &mut OpaqueRanges,
    opaque_truncated: &mut bool,
) -> Option<usize> {
    if off >= limit {
        return None;
    }
    let mut s = ExprSkip {
        b,
        arities,
        opaque,
        opaque_truncated,
        pos: off,
    };
    s.skip_expr(limit, 0)?;
    if s.pos <= limit { Some(s.pos) } else { None }
}

/// Structural term-list walk for MethodOp definitions. Mirrors
/// walk_containers's opcode knowledge, but records methods and opaque spans
/// instead of containers. Method packages are skipped whole (nested 0x14
/// bytes inside a method body are data, e.g. Y9000K `RD3C` inside `_S0W`).
fn walk_method_defs(
    b: &[u8],
    start: usize,
    end: usize,
    depth: usize,
    lenient: bool,
    st: &mut MethodScanState,
) -> bool {
    let mut off = start;
    let mut degraded = false;
    while off < end {
        let x = b[off];
        if x == EXT_OP && off + 1 < end {
            let sub = b[off + 1];
            if matches!(sub, EXT_DEVICE | EXT_THERMALZONE | EXT_PROCESSOR | EXT_POWERRES) {
                let Some((length, p)) = pkg_length(b, off + 2) else {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                };
                let stop = off + 2 + length;
                if stop > end {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                }
                let Some((name, nlen)) = parse_name(b, p) else {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                };
                let bare = name.trim_start_matches(['\\', '^']);
                if bare.len() != 4 || !is_name_seg(bare.as_bytes()) {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                }
                let cs = p + nlen + container_tail(sub);
                if cs > stop {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                }
                data_note(st, &name);
                push_opaque(st, off, cs);
                if depth < WALK_DEPTH {
                    degraded |= walk_method_defs(b, cs, stop, depth + 1, lenient, st);
                }
                off = stop;
            } else if matches!(sub, EXT_OPREGION | EXT_FIELD | EXT_INDEXFIELD | EXT_BANKFIELD) {
                if sub == EXT_OPREGION {
                    let Some((name, nlen)) = parse_name(b, off + 2) else {
                        degraded = true;
                        if lenient { off += 1; continue; }
                        break;
                    };
                    data_note(st, &name);
                    let Some(e) = skip_term_arg_marked(b, off + 2 + nlen + 1, end, st) else {
                        degraded = true;
                        if lenient { off += 1; continue; }
                        break;
                    };
                    let Some(e2) = skip_term_arg_marked(b, e, end, st) else {
                        degraded = true;
                        if lenient { off += 1; continue; }
                        break;
                    };
                    if e2 > end {
                        degraded = true;
                        if lenient { off += 1; continue; }
                        break;
                    }
                    push_opaque(st, off, e2);
                    off = e2;
                } else {
                    let Some((length, p)) = pkg_length(b, off + 2) else {
                        degraded = true;
                        if lenient { off += 1; continue; }
                        break;
                    };
                    let stop = off + 2 + length;
                    if stop > end {
                        degraded = true;
                        if lenient { off += 1; continue; }
                        break;
                    }
                    // Parse the field list to collect named field units for
                    // the known-data whitelist; malformed lists fall back
                    // to a conservative NameSeg token scrape.
                    let parsed = (|| -> Option<()> {
                        let mut q = p;
                        match sub {
                            EXT_FIELD => {
                                let (name, nlen) = parse_name(b, q)?;
                                data_note(st, &name);
                                q += nlen;
                            }
                            EXT_INDEXFIELD => {
                                let (n1, l1) = parse_name(b, q)?;
                                data_note(st, &n1);
                                q += l1;
                                let (n2, l2) = parse_name(b, q)?;
                                data_note(st, &n2);
                                q += l2;
                            }
                            _ => {
                                let (n1, l1) = parse_name(b, q)?;
                                data_note(st, &n1);
                                q += l1;
                                let (n2, l2) = parse_name(b, q)?;
                                data_note(st, &n2);
                                q += l2;
                                let end_bank = skip_expr_marked(
                                    b,
                                    q,
                                    stop,
                                    &st.arities,
                                    &mut st.opaque,
                                    &mut st.opaque_truncated,
                                )?;
                                q = end_bank;
                            }
                        }
                        // FieldFlags ByteData
                        if q >= stop {
                            return None;
                        }
                        q += 1;
                        if !collect_field_names(b, q, stop, st) {
                            return None;
                        }
                        Some(())
                    })();
                    if parsed.is_none() {
                        let mut q = p;
                        while q + 4 <= stop {
                            if is_name_seg(&b[q..q + 4]) {
                                data_note(st, &seg_str(&b[q..q + 4]));
                            }
                            q += 1;
                        }
                    }
                    push_opaque(st, off, stop);
                    off = stop;
                }
            } else if sub == EXT_DATAREGION {
                let Some((name, nlen)) = parse_name(b, off + 2) else {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                };
                data_note(st, &name);
                let mut e = off + 2 + nlen;
                let mut ok = true;
                for _ in 0..3 {
                    match skip_term_arg_marked(b, e, end, st) {
                        Some(n) if n <= end => e = n,
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if !ok {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                }
                push_opaque(st, off, e);
                off = e;
            } else if sub == 0x01 || sub == 0x02 {
                // Mutex(NameString, SyncFlags) / Event(NameString)
                let Some((name, nlen)) = parse_name(b, off + 2) else {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                };
                let extra = if sub == 0x01 { 1 } else { 0 };
                let e = off + 2 + nlen + extra;
                if e > end {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                }
                data_note(st, &name);
                push_opaque(st, off, e);
                off = e;
            } else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
        } else if x == SCOPE_OP {
            let Some((length, p)) = pkg_length(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            let stop = off + 1 + length;
            if stop > end {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            let Some((name, nlen)) = parse_name(b, p) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            let cs = p + nlen;
            if cs > stop {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            data_note(st, &name);
            push_opaque(st, off, cs);
            if depth < WALK_DEPTH {
                degraded |= walk_method_defs(b, cs, stop, depth + 1, lenient, st);
            }
            off = stop;
        } else if x == METHOD_OP {
            let Some((length, p)) = pkg_length(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            let stop = off + 1 + length;
            if stop > end {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            let Some((name, nlen)) = parse_name(b, p) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            if name.is_empty() || p + nlen >= stop {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            let already = is_opaque(off, &st.opaque) || st.out.iter().any(|m| m.op_off == off);
            if !already {
                if st.out.len() >= MAX_METHODS {
                    st.truncated = true;
                } else {
                    let flags = b[p + nlen];
                    arity_note(st, &name, flags & 0x07);
                    st.out.push(Method {
                        name,
                        op_off: off,
                        body_start: p + nlen + 1,
                        body_end: stop,
                        flags,
                    });
                }
            }
            push_opaque(st, off, stop);
            off = stop;
        } else if x == NAME_OP {
            let Some((name, nlen)) = parse_name(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            data_note(st, &name);
            let voff = off + 1 + nlen;
            let Some(e) = skip_term_arg_marked(b, voff, end, st) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            if let Some(vals) = capture_name_const_values(b, voff, e, st) {
                let last = name
                    .rsplit('.')
                    .next()
                    .unwrap_or(&name)
                    .trim_start_matches(['\\', '^']);
                if last.len() == 4
                    && is_name_seg(last.as_bytes())
                    && !st.named.iter().any(|(_, _, o)| *o == off)
                {
                    if st.named.len() >= MAX_NAMED_NAMES {
                        st.named_truncated = true;
                    } else {
                        st.named.push((String::from(last), vals, off));
                    }
                }
            }
            push_opaque(st, off, e);
            off = e;
        } else if x == ALIAS_OP {
            let Some((n1, l1)) = parse_name(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            let Some((n2, l2)) = parse_name(b, off + 1 + l1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            data_note(st, &n2);
            let e = off + 1 + l1 + l2;
            if e > end {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            let _ = n1;
            push_opaque(st, off, e);
            off = e;
        } else if x == EXTERNAL_OP {
            let Some((name, nlen)) = parse_name(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            if off + 1 + nlen + 2 > end {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            let typ = b[off + 1 + nlen];
            let argc = b[off + 1 + nlen + 1];
            if typ == 8 && argc <= 7 {
                arity_note(st, &name, argc);
            } else {
                data_note(st, &name);
            }
            let e = off + 1 + nlen + 2;
            push_opaque(st, off, e);
            off = e;
        } else if x == IF_OP || x == WHILE_OP {
            let Some((length, p)) = pkg_length(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            let stop = off + 1 + length;
            if stop > end {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            let pred = skip_expr_marked(
                b,
                p,
                stop,
                &st.arities,
                &mut st.opaque,
                &mut st.opaque_truncated,
            );
            match pred {
                Some(pred) if pred <= stop => {
                    push_opaque(st, off, pred);
                    if depth < WALK_DEPTH {
                        degraded |= walk_method_defs(b, pred, stop, depth + 1, true, st);
                    }
                }
                _ => {
                    // Predicate not structurally skippable: treat the whole
                    // conditional package as opaque (no method discovery
                    // inside it) instead of raw-scanning its predicate bytes.
                    // Any partial ranges recorded by the failed skip are
                    // inside [off, stop) and coalesce into this full span.
                    push_opaque(st, off, stop);
                    degraded = true;
                }
            }
            off = stop;
        } else if x == ELSE_OP {
            let Some((length, p)) = pkg_length(b, off + 1) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            let stop = off + 1 + length;
            if stop > end {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
            push_opaque(st, off, p);
            if depth < WALK_DEPTH {
                degraded |= walk_method_defs(b, p, stop, depth + 1, true, st);
            }
            off = stop;
        } else if x == STRING_OP {
            let mut e = off + 1;
            loop {
                match b.get(e) {
                    None => {
                        degraded = true;
                        if lenient { e = off + 1; break; }
                        e = end;
                        break;
                    }
                    Some(0x00) => {
                        e += 1;
                        break;
                    }
                    Some(_) => e += 1,
                }
            }
            if e <= end {
                push_opaque(st, off, e);
                off = e.max(off + 1);
            } else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
        } else {
            degraded = true;
            if lenient { off += 1; continue; }
            break;
        }
    }
    degraded
}

/// Structural MethodOp + NameOp scan with an opaque-range filter over the
/// fallback byte scan. Returns (methods in file order, method cap-hit flag,
/// known data NameSegs, structural named constants, named scan cap-hit
/// flag). `TableScan` and the call walker share this one hardener and one
/// `MAX_METHODS` cap (`MAX_METHODS == MAX_ALL_METHODS == 8192`); callers must
/// refuse/flag when `truncated` is true instead of silently losing targets.
pub(super) fn scan_methods_checked(
    b: &[u8],
) -> (
    Vec<Method>,
    bool,
    bool,
    Vec<String>,
    Vec<(String, Vec<u64>, usize)>,
    bool,
) {
    let mut st = MethodScanState {
        out: Vec::new(),
        truncated: false,
        opaque_truncated: false,
        opaque: OpaqueRanges::new(),
        arities: Vec::new(),
        data_segs: Vec::new(),
        named: Vec::new(),
        named_truncated: false,
    };
    if b.len() >= 36 {
        seed_external_arities(b, &mut st);
        let degraded = walk_method_defs(b, 36, b.len(), 0, false, &mut st);
        if degraded {
            // Lenient resync pass over the whole table: recovers methods
            // and named data definitions in the tail after the strict
            // walk degraded (conditional predicates, vendor ops).
            walk_method_defs(b, 36, b.len(), 0, true, &mut st);
        }
    }
    if !st.truncated && b.len() >= 6 {
        for off in 36..b.len().saturating_sub(6) {
            if b[off] != METHOD_OP || is_opaque(off, &st.opaque) {
                continue;
            }
            let Some((length, p)) = pkg_length(b, off + 1) else { continue };
            if length == 0 {
                continue;
            }
            let stop = off + 1 + length;
            if stop > b.len() {
                continue;
            }
            let Some((name, nlen)) = parse_name(b, p) else { continue };
            if name.is_empty() || p + nlen >= stop {
                continue;
            }
            // A raw fallback candidate may not overlap any recorded opaque
            // span (fake 0x14 inside a Buffer/String/method/header) and may
            // not be a duplicate of a structural method.
            if overlaps_opaque(off, stop, &st.opaque)
                || st.out.iter().any(|m| m.op_off == off)
            {
                continue;
            }
            if st.out.len() >= MAX_METHODS {
                st.truncated = true;
                break;
            }
            st.out.push(Method {
                name,
                op_off: off,
                body_start: p + nlen + 1,
                body_end: stop,
                flags: b[p + nlen],
            });
        }
    }
    st.out.sort_by_key(|m| m.op_off);
    (
        st.out,
        st.truncated,
        st.opaque_truncated,
        st.data_segs,
        st.named,
        st.named_truncated,
    )
}

// ---------------------------------------------------------------------------
// TableScan
// ---------------------------------------------------------------------------

pub struct TableScan {
    pub buf: Vec<u8>,
    /// strict + tail containers, sorted by start offset for binary search
    pub containers: Vec<Container>,
    /// Parent index parallel to `containers` (proper nesting), enabling
    /// O(depth) chain reconstruction instead of scanning every container
    /// per query on multi-megabyte server DSDTs.
    container_parents: Vec<Option<usize>>,
    raw_objs: Vec<Container>,
    raw_bad: Vec<bool>,
    pub methods: Vec<Method>,
    /// Method scan hit MAX_METHODS: classification output is incomplete
    /// and must be refused (never silently lose targets on a large DSDT).
    pub methods_truncated: bool,
    /// Structural opaque-span filter hit MAX_OPAQUE_RANGES: raw fallback is
    /// no longer protected from data-byte false definitions -> refuse.
    pub opaque_truncated: bool,
    /// Container-chain depth or scope-path segment cap truncated a path:
    /// names could alias across distinct ACPI scopes -> refuse classification.
    pub path_truncated: bool,
    /// Structural NameOp constant scan hit MAX_NAMED_NAMES (Q60/Q65):
    /// anchor inputs are incomplete -> classification must refuse.
    pub adr_truncated: bool,
    /// Precomputed _ADR map (Q76) and whether a new scope path past
    /// MAX_ADR_ENTRIES was dropped (Q63): classification must refuse
    /// (mirrors Python `adr_map_truncated`).
    adr_entries: Vec<(Vec<String>, Vec<u64>)>,
    adr_map_truncated: bool,
    /// Q84B: advisory Method(_ADR) parse-failure summary (count + first).
    adr_method_failure_count: usize,
    adr_method_failure_first: Option<(usize, &'static str)>,
    /// Structural non-method object final NameSegs (Name/Alias/OpRegion/
    /// Field units/External non-method/Mutex/Event) used by the call
    /// walker to prove unresolved expression NameStrings are data.
    pub data_segs: Vec<String>,
    adr_names: Vec<(String, Vec<u64>, usize)>,
    /// strict walk hit an unresolvable region and the lenient tail resync
    /// covered the rest (read by the scan tier's evidence log line).
    pub degraded: bool,
}

impl TableScan {
    /// `buf` must be the full table bytes (header included); sizes beyond
    /// MAX_TABLE are refused.
    pub fn new(buf: Vec<u8>) -> Result<Self, ScanError> {
        if buf.len() < 36 || buf.len() > MAX_TABLE {
            return Err(ScanError::Caps);
        }
        let hdr_len = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]) as usize;
        if hdr_len != buf.len() {
            return Err(ScanError::Degrade("table header length != buffer length"));
        }
        let mut strict_containers = Vec::new();
        let degraded = walk_containers(&buf, 36, buf.len(), 0, false, &mut strict_containers);
        let mut containers = if degraded {
            // The old tail-only resync started after the last recorded
            // container, losing nested Devices inside the container whose
            // walk degraded (e.g. R7515 PC00 -> D180 after a Mutex). Run a
            // full lenient pass and merge by opcode offset, preferring the
            // strict entries.
            let mut by_off: BTreeMap<usize, Container> = BTreeMap::new();
            for c in strict_containers {
                by_off.entry(c.op_off).or_insert(c);
            }
            let mut tail = Vec::new();
            walk_containers(&buf, 36, buf.len(), 0, true, &mut tail);
            for c in tail {
                by_off.entry(c.op_off).or_insert(c);
            }
            by_off.into_values().collect()
        } else {
            strict_containers
        };
        containers.sort_by(|a, b| {
            a.start
                .cmp(&b.start)
                .then_with(|| b.end.cmp(&a.end))
                .then_with(|| a.op_off.cmp(&b.op_off))
        });
        let mut container_parents: Vec<Option<usize>> = vec![None; containers.len()];
        let mut stack: Vec<usize> = Vec::new();
        for i in 0..containers.len() {
            while let Some(&top) = stack.last() {
                let p = &containers[top];
                if p.start <= containers[i].start && containers[i].end <= p.end {
                    break;
                }
                stack.pop();
            }
            container_parents[i] = stack.last().copied();
            stack.push(i);
        }
        let raw_objs = raw_containers(&buf);
        let raw_bad = mark_bad(&raw_objs);
        let (methods, methods_truncated, opaque_truncated, data_segs, adr_names, adr_truncated) =
            scan_methods_checked(&buf);
        let mut scan = TableScan {
            buf,
            containers,
            container_parents,
            raw_objs,
            raw_bad,
            methods,
            methods_truncated,
            opaque_truncated,
            path_truncated: false,
            adr_truncated,
            adr_entries: Vec::new(),
            adr_map_truncated: false,
            adr_method_failure_count: 0,
            adr_method_failure_first: None,
            data_segs,
            adr_names,
            degraded,
        };
        let (entries, map_truncated, method_failures, method_first) =
            scan.compute_adr_map();
        scan.adr_entries = entries;
        scan.adr_map_truncated = map_truncated;
        scan.adr_method_failure_count = method_failures;
        scan.adr_method_failure_first = method_first;
        scan.path_truncated = scan.compute_path_truncated();
        Ok(scan)
    }

    /// Index into `containers` for the innermost container covering `off`.
    /// Containers are sorted by start offset; parent links resolve the
    /// nested/gap cases in O(log n + depth).
    fn container_index_of(&self, off: usize) -> Option<usize> {
        let i = self.containers.partition_point(|c| c.start <= off);
        if i == 0 {
            return None;
        }
        let mut idx = i - 1;
        loop {
            let c = &self.containers[idx];
            if off < c.end {
                return Some(idx);
            }
            match self.container_parents[idx] {
                Some(p) => idx = p,
                None => return None,
            }
        }
    }

    /// Innermost container containing `off`; preference Strict > Tail >
    /// Raw. Returns None when nothing covers it.
    pub fn container_of(&self, off: usize) -> Option<&Container> {
        if let Some(i) = self.container_index_of(off) {
            return Some(&self.containers[i]);
        }
        let mut ri: Option<usize> = None;
        for (i, c) in self.raw_objs.iter().enumerate() {
            if self.raw_bad[i] {
                continue;
            }
            if c.start <= off && off < c.end {
                if ri.map(|k| c.start > self.raw_objs[k].start).unwrap_or(true) {
                    ri = Some(i);
                }
            }
        }
        ri.map(|i| &self.raw_objs[i])
    }

    /// Container chain innermost -> root, by repeated containment, plus a
    /// truncation flag if the MAX_CHAIN depth cap stopped an actual parent
    /// walk (silent truncation would alias distinct scopes).
    fn chain_for_detail(&self, off: usize) -> (Vec<Container>, bool) {
        let mut chain = Vec::new();
        let mut truncated = false;
        if let Some(mut i) = self.container_index_of(off) {
            loop {
                if chain.len() >= MAX_CHAIN {
                    truncated = true;
                    break;
                }
                chain.push(self.containers[i].clone());
                match self.container_parents[i] {
                    Some(p) => i = p,
                    None => break,
                }
            }
            return (chain, truncated);
        }
        // Raw-container fallback: preserve the old single-chain behaviour
        // (raw forest has its own overlap filtering elsewhere).
        let mut ri: Option<usize> = None;
        for (i, c) in self.raw_objs.iter().enumerate() {
            if self.raw_bad[i] {
                continue;
            }
            if c.start <= off && off < c.end {
                if ri.map(|k| c.start > self.raw_objs[k].start).unwrap_or(true) {
                    ri = Some(i);
                }
            }
        }
        if let Some(i) = ri {
            chain.push(self.raw_objs[i].clone());
        }
        (chain, false)
    }

    /// Container chain innermost -> root, by repeated containment.
    pub fn chain_for(&self, off: usize) -> Vec<Container> {
        self.chain_for_detail(off).0
    }

    /// Fully-qualified path of a chain, root-first, as bare NameSegs, plus
    /// whether MAX_PATH_SEGS truncated any segment.
    /// Leading `\` resets the accumulation (absolute); each `^` pops one
    /// level from the accumulated parent path before appending the name's
    /// own segments (`Scope(^FOO)`/`Method(^^BAR)`).
    pub fn chain_segs_checked(chain: &[Container]) -> (Vec<String>, bool) {
        let mut parts: Vec<String> = Vec::new();
        for c in chain.iter().rev() {
            let mut rest = c.name.as_str();
            let mut absolute = false;
            if let Some(r) = rest.strip_prefix('\\') {
                absolute = true;
                rest = r;
            }
            let mut parents = 0usize;
            while let Some(r) = rest.strip_prefix('^') {
                parents += 1;
                rest = r;
            }
            if absolute {
                parts.clear();
            }
            for _ in 0..parents {
                parts.pop();
            }
            for s in rest.split('.').filter(|s| !s.is_empty()) {
                parts.push(String::from(s));
            }
        }
        let truncated = parts.len() > MAX_PATH_SEGS;
        parts.truncate(MAX_PATH_SEGS);
        (parts, truncated)
    }

    /// Fully-qualified path of a chain, root-first, as bare NameSegs.
    pub fn chain_segs(chain: &[Container]) -> Vec<String> {
        Self::chain_segs_checked(chain).0
    }

    /// True when any method or _ADR attachment path reaches a chain/path cap
    /// (strict chain or raw fallback); classification must refuse instead
    /// of comparing aliased paths.
    fn compute_path_truncated(&self) -> bool {
        let offsets = self
            .methods
            .iter()
            .map(|m| m.op_off)
            .chain(self.adr_names.iter().map(|(_, _, off)| *off));
        for off in offsets {
            let (chain, mut truncated) = self.chain_for_detail(off);
            let strict_validated = chain
                .first()
                .map(|c| c.grade != Grade::Raw)
                .unwrap_or(false);
            if strict_validated {
                let (_, seg_trunc) = Self::chain_segs_checked(&chain);
                truncated |= seg_trunc;
            } else {
                let (raw, raw_trunc) = acpi_call_core::raw_scope_chain_for_checked(self, off);
                let (_, seg_trunc) = Self::chain_segs_checked(&raw);
                truncated |= raw_trunc | seg_trunc;
            }
            if truncated {
                return true;
            }
        }
        false
    }

    /// Scope path at an arbitrary AML offset (root-first, bare NameSegs).
    /// Prefer the validated strict/tail container chain; only when that
    /// yields no path fall back to the raw container forest (which skips
    /// bad/overlapping raw entries).
    pub fn scope_path_at(&self, off: usize) -> Vec<String> {
        let strict = self.chain_for(off);
        let strict_validated =
            strict.first().map(|c| c.grade != Grade::Raw).unwrap_or(false);
        if strict_validated {
            let segs = Self::chain_segs(&strict);
            if !segs.is_empty() {
                return segs;
            }
        }
        let raw = acpi_call_core::raw_scope_chain_for(self, off);
        Self::chain_segs(&raw)
    }

    /// scope-path -> _ADR values, from Name(_ADR, const) AND Method(_ADR)
    /// bodies holding exactly one Dword const (the Insyde default-port
    /// form). Attached to the innermost container's full path only.
    pub fn adr_map(&self) -> Vec<(Vec<String>, Vec<u64>)> {
        self.adr_entries.clone()
    }

    /// Compute the immutable _ADR map once at scan time (Q76): _ADR map
    /// truncation is a table property, not a side effect of the last
    /// caller. Method(_ADR) bodies are parsed structurally with the call
    /// walker (Q74) instead of raw DwordOp byte scanning, so DwordOp bytes
    /// inside Buffer/String/Package payloads cannot create false anchors.
    fn compute_adr_map(
        &self,
    ) -> (
        Vec<(Vec<String>, Vec<u64>)>,
        bool,
        usize,
        Option<(usize, &'static str)>,
    ) {
        let mut m: Vec<(Vec<String>, Vec<u64>)> = Vec::new();
        let mut truncated = false;
        let mut failure_count = 0usize;
        let mut failure_first: Option<(usize, &'static str)> = None;
        let attach = |m: &mut Vec<(Vec<String>, Vec<u64>)>,
                      truncated: &mut bool,
                      off: usize,
                      vals: &[u64]| {
            let Some(c) = self.container_of(off) else { return };
            let chain = self.chain_for(off);
            let key = if chain.is_empty() {
                vec![c.name.trim_start_matches(['\\', '^']).to_string()]
            } else {
                Self::chain_segs(&chain)
            };
            for (k, v) in m.iter_mut() {
                if *k == key {
                    for x in vals {
                        if !v.contains(x) {
                            v.push(*x);
                        }
                    }
                    return;
                }
            }
            if m.len() < MAX_ADR_ENTRIES {
                m.push((key, vals.to_vec()));
            } else {
                *truncated = true;
            }
        };
        for (nm, vals, off) in &self.adr_names {
            if nm == "_ADR" {
                attach(&mut m, &mut truncated, *off, vals);
            }
        }
        match acpi_call_core::adr_method_consts(self) {
            Ok(items) => {
                for (op_off, res) in items {
                    match res {
                        Ok(raw_consts) => {
                            let mut consts: Vec<u64> = Vec::new();
                            for v in raw_consts {
                                if !consts.contains(&v) {
                                    consts.push(v);
                                }
                            }
                            if consts.len() == 1 {
                                attach(&mut m, &mut truncated, op_off, &consts);
                            }
                        }
                        Err(reason) => {
                            failure_count += 1;
                            if failure_first.is_none() {
                                failure_first = Some((op_off, reason));
                            }
                        }
                    }
                }
            }
            Err(reason) => {
                let mut first_off: Option<usize> = None;
                for meth in &self.methods {
                    if meth.name != "_ADR" {
                        continue;
                    }
                    failure_count += 1;
                    if first_off.is_none() {
                        first_off = Some(meth.op_off);
                    }
                }
                if let Some(op_off) = first_off {
                    failure_first = Some((op_off, reason));
                }
            }
        }
        (m, truncated, failure_count, failure_first)
    }

    /// True when the precomputed `adr_map` dropped a new scope path past
    /// MAX_ADR_ENTRIES (Q63/Q76).
    pub fn adr_map_truncated(&self) -> bool {
        self.adr_map_truncated
    }

    /// Q84B: number of Method(_ADR) bodies that failed structural parse
    /// (method anchor omitted; advisory warning only, never a refusal).
    #[cfg(test)]
    pub fn adr_method_failure_count(&self) -> usize {
        self.adr_method_failure_count
    }

    /// Q84B: first Method(_ADR) parse failure as (op_off, reason).
    #[cfg(test)]
    pub fn adr_method_failure_first(&self) -> Option<(usize, &'static str)> {
        self.adr_method_failure_first
    }

    /// Evidence vocabulary names present in a body window (4-byte
    /// NameSeg-shaped scrape, capped).
    pub fn body_evidence(&self, start: usize, end: usize) -> Vec<&'static str> {
        let mut hits: Vec<&'static str> = Vec::new();
        let end = end.min(self.buf.len());
        let mut off = start;
        while off + 4 <= end && hits.len() < MAX_BODY_REFS {
            let w = &self.buf[off..off + 4];
            if is_name_seg(w) {
                let s = seg_str(w);
                for v in EVIDENCE_VOCAB {
                    if v == s && !hits.contains(&v) {
                        hits.push(v);
                    }
                }
            }
            off += 1;
        }
        hits
    }

    /// Does `name` appear as a NameSeg-shaped token anywhere in [start,
    /// end)? (caller search for rule-c)
    pub fn body_has_name(&self, start: usize, end: usize, name: &[u8; 4]) -> bool {
        let end = end.min(self.buf.len());
        let mut off = start;
        while off + 4 <= end {
            if &self.buf[off..off + 4] == name {
                return true;
            }
            off += 1;
        }
        false
    }

    /// Neutralized body check: Return(0) + NoOp fill from a prior round.
    pub fn body_neutralized(&self, m: &Method) -> bool {
        let b = &self.buf[m.body_start..m.body_end.min(self.buf.len())];
        b.starts_with(&[0xA4, 0x00]) && b[2..].iter().all(|&x| x == 0xA3)
    }

    fn method_matches<'a>(&'a self, name: &str, parent: Option<&str>) -> Vec<&'a Method> {
        let mut matches: Vec<&Method> = Vec::new();
        for m in &self.methods {
            if m.name != name {
                continue;
            }
            let pr = self.container_of(m.op_off);
            let pr_name = pr
                .map(|c| c.name.trim_start_matches(['\\', '^']).to_string())
                .unwrap_or_default();
            let is_pr = pr.map(|c| c.kind == "PowerRes").unwrap_or(false);
            match parent {
                Some(p) => {
                    if is_pr && pr_name == p {
                        matches.push(m);
                    }
                }
                None => {
                    // No parent filter: same-named methods at root level
                    // (not inside a PowerRes).
                    if !is_pr {
                        matches.push(m);
                    }
                }
            }
        }
        matches
    }

    /// Generator-compatible locator: 1-based `pick` over same-named
    /// methods with the same containing-PowerResource name, file order.
    /// Returns the method's body window.
    #[cfg(test)]
    pub fn locate_method(
        &self,
        name: &str,
        parent: Option<&str>,
        pick: usize,
    ) -> Result<(usize, usize), ScanError> {
        self.locate_method_pick(name, parent, Some(pick))
    }

    /// Locator with explicit/optional pick. `Some(n)` is the historical
    /// 1-based selection. `None` requires exactly one matching method:
    /// zero matches -> NotFound, two or more -> Ambiguous (never silently
    /// defaults to the first match).
    pub fn locate_method_pick(
        &self,
        name: &str,
        parent: Option<&str>,
        pick: Option<usize>,
    ) -> Result<(usize, usize), ScanError> {
        let matches = self.method_matches(name, parent);
        let chosen = match pick {
            Some(pick) => matches
                .get(pick.checked_sub(1).ok_or(ScanError::Ambiguous)?)
                .copied()
                .ok_or(ScanError::Ambiguous)?,
            None => match matches.as_slice() {
                [] => return Err(ScanError::NotFound),
                [only] => *only,
                _ => return Err(ScanError::Ambiguous),
            },
        };
        Ok((chosen.body_start, chosen.body_end))
    }
}

// ---------------------------------------------------------------------------
// Anchoring and classification
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Anchors {
    pub strong_paths: Vec<Vec<String>>,
    pub weak_names: Vec<String>,
    pub strong: bool,
    /// Advisory cap warning (Q68): strong anchor paths past MAX_ANCHORS
    /// were omitted; classification continues (never a refusal).
    pub warning: Option<String>,
}

fn join_path_dot(p: &[String]) -> String {
    let mut s = String::new();
    for (i, seg) in p.iter().enumerate() {
        if i > 0 {
            s.push('.');
        }
        s.push_str(seg);
    }
    s
}

/// Deterministic, bounded path list for anchor warnings (Python twin).
fn fmt_anchor_paths(paths: &[Vec<String>]) -> String {
    let mut ps: Vec<String> = paths.iter().map(|p| join_path_dot(p)).collect();
    ps.sort();
    ps.dedup();
    let mut out = String::new();
    for (i, p) in ps.iter().take(8).enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(p);
    }
    if ps.len() > 8 {
        out.push_str(&format!(", +{} more", ps.len() - 8));
    }
    out
}

/// Fully-qualified paths carrying a GPU/display marker: a Device/Scope
/// named PEGP (NVIDIA/AMD PCIe graphics endpoint convention), or a Method
/// named _DOD/NVJT in the subtree. Used ONLY to disambiguate root-port
/// device-number matches, never as a standalone anchor.
fn gpu_marker_paths(tables: &[TableScan]) -> Vec<Vec<String>> {
    let mut marks: Vec<Vec<String>> = Vec::new();
    for t in tables {
        for c in t.containers.iter() {
            if matches!(c.kind, "Scope" | "Device") {
                let segs = TableScan::chain_segs(&t.chain_for(c.start));
                if segs.len() > 1 && segs.last().map(|s| s.as_str()) == Some("PEGP")
                    && !marks.contains(&segs)
                {
                    marks.push(segs);
                }
            }
        }
        for (i, c) in t.raw_objs.iter().enumerate() {
            if t.raw_bad[i] || !matches!(c.kind, "Scope" | "Device") {
                continue;
            }
            let segs = TableScan::chain_segs(&t.chain_for(c.start));
            if segs.len() > 1 && segs.last().map(|s| s.as_str()) == Some("PEGP")
                && !marks.contains(&segs)
            {
                marks.push(segs);
            }
        }
        for m in &t.methods {
            if m.name == "_DOD" || m.name == "NVJT" {
                let segs = TableScan::chain_segs(&t.chain_for(m.op_off));
                if !segs.is_empty() && !marks.contains(&segs) {
                    marks.push(segs);
                }
            }
        }
    }
    marks
}

/// Fully-qualified paths across all tables carrying any PowerResource,
/// Method, or GPU marker (PEGP Device/Scope). Used only to tell whether
/// an exact function-0 _ADR match is a bare firmware placeholder stub
/// (e.g. issue #507 ssdt-07 P010 with only _ADR + _STA).
fn scope_content_paths(tables: &[TableScan]) -> Vec<Vec<String>> {
    let mut paths = gpu_marker_paths(tables);
    for t in tables {
        for c in t.containers.iter() {
            if c.kind == "PowerRes" {
                let segs = TableScan::chain_segs(&t.chain_for(c.start));
                if !segs.is_empty() && !paths.contains(&segs) {
                    paths.push(segs);
                }
            }
        }
        for (i, c) in t.raw_objs.iter().enumerate() {
            if t.raw_bad[i] || c.kind != "PowerRes" {
                continue;
            }
            let segs = TableScan::chain_segs(&t.chain_for(c.start));
            if !segs.is_empty() && !paths.contains(&segs) {
                paths.push(segs);
            }
        }
        for m in &t.methods {
            let segs = TableScan::chain_segs(&t.chain_for(m.op_off));
            if !segs.is_empty() && !paths.contains(&segs) {
                paths.push(segs);
            }
        }
    }
    paths
}

fn has_gpu_marker(path: &[String], marks: &[Vec<String>]) -> bool {
    marks.iter().any(|m| m.len() >= path.len() && m.starts_with(path))
}

/// Strong anchor: scope path whose _ADR == (gpu_bus << 16) (flat-bus
/// function-0 convention: GPU at bb:00.f hangs off the root port at
/// device bb, so the port _ADR = bb<<16), matched per bus and exclusive
/// for that bus. When a bus has no exact function-0 match — or every
/// exact match for that bus is a bare placeholder stub (no PowerResource,
/// Method, or GPU marker in its subtree across all tables; issue #507) —
/// fall back to root-port _ADR device-number matching (v>>16 == bus, any
/// function, e.g. 0x00010001 on GPP0): only single-_ADR scopes whose
/// subtree carries a GPU marker (PEGP Device or _DOD/NVJT Method), and
/// only when exactly one such scope matches for the bus. A unique
/// GPU-marked fallback supersedes a bare placeholder; otherwise a bare
/// exact match is kept unchanged. Ambiguous / markerless / multi-_ADR
/// composite matches refuse fail-closed with a warning instead of
/// anchoring a guessed subtree (Python twin parity).
/// Weak fallback: PEGx-named scopes, used ONLY when no strong anchor
/// exists anywhere.
///
/// Q62: multi-GPU variant takes every enumerated GPU bus and returns the
/// union of all strong anchor paths. Rules a/b/c then classify any method
/// in the anchored subtree of any GPU (one target per method/table; a
/// shared path anchored by two buses still yields one target). If no bus
/// has a strong anchor, the weak PEGx fallback is unchanged.
pub fn find_anchors_buses(tables: &[TableScan], gpu_buses: &[u16]) -> Anchors {
    let mut wants: Vec<u64> = Vec::new();
    let mut buses: Vec<u16> = Vec::new();
    for &bus in gpu_buses {
        let want = (bus as u64) << 16;
        if !wants.contains(&want) {
            wants.push(want);
        }
        if !buses.contains(&bus) {
            buses.push(bus);
        }
    }
    // Q88A: empty `gpu_buses` still performs the weak PEGx observation
    // scan (strong_paths stays empty); callers that truly have no GPU
    // must still refuse writes.
    let mut strong_paths: Vec<Vec<String>> = Vec::new();
    let mut warning: Option<String> = None;
    let mut exact_buses: Vec<u16> = Vec::new();
    let mut exact_by_bus: Vec<(u16, Vec<Vec<String>>)> = Vec::new();
    for t in tables {
        for (path, vals) in t.adr_map() {
            if vals.iter().any(|v| wants.contains(v)) {
                for &bus in &buses {
                    let exact = (bus as u64) << 16;
                    if vals.contains(&exact) {
                        if !exact_buses.contains(&bus) {
                            exact_buses.push(bus);
                        }
                        if let Some((_, list)) = exact_by_bus.iter_mut().find(|(b, _)| *b == bus) {
                            if !list.contains(&path) {
                                list.push(path.clone());
                            }
                        } else {
                            exact_by_bus.push((bus, vec![path.clone()]));
                        }
                    }
                }
                if !strong_paths.contains(&path) {
                    if strong_paths.len() < MAX_ANCHORS {
                        strong_paths.push(path);
                    } else if warning.is_none() {
                        warning = Some(format!(
                            "GPU anchor path cap MAX_ANCHORS ({MAX_ANCHORS}) reached - extra strong anchor paths omitted; classification continues (may be incomplete)"
                        ));
                    }
                }
            }
        }
    }
    // Issue #507: if every exact function-0 match for a bus is a bare
    // placeholder stub (no PowerResource, Method, or PEGP marker in any
    // table), allow the strict device-number fallback to check for a
    // unique GPU-marked root port on the same device number.
    let mut placeholder_buses: Vec<u16> = Vec::new();
    if !exact_buses.is_empty() {
        let content_paths = scope_content_paths(tables);
        for &(bus, ref paths) in &exact_by_bus {
            if !paths.iter().any(|p| has_gpu_marker(p, &content_paths)) {
                placeholder_buses.push(bus);
            }
        }
    }
    // Device-number fallback for buses with no exact function-0 match, or
    // only bare placeholder exact matches.
    let mut fb_buses: Vec<u16> = buses
        .iter()
        .copied()
        .filter(|b| !exact_buses.contains(b) || placeholder_buses.contains(b))
        .collect();
    fb_buses.sort();
    fb_buses.dedup();
    if !fb_buses.is_empty() {
        let mut cand: Vec<(u16, Vec<Vec<String>>)> =
            fb_buses.iter().map(|&b| (b, Vec::new())).collect();
        let mut multi: Vec<(u16, Vec<Vec<String>>)> =
            fb_buses.iter().map(|&b| (b, Vec::new())).collect();
        for t in tables {
            for (path, vals) in t.adr_map() {
                if vals.len() != 1 {
                    for &bus in &fb_buses {
                        if vals.iter().any(|v| (v >> 16) == bus as u64) {
                            let entry = multi.iter_mut().find(|(b, _)| *b == bus).unwrap();
                            if !entry.1.contains(&path) {
                                entry.1.push(path.clone());
                            }
                        }
                    }
                    continue;
                }
                let devno = vals[0] >> 16;
                if let Some(&bus) = fb_buses.iter().find(|&&b| b as u64 == devno) {
                    let entry = cand.iter_mut().find(|(b, _)| *b == bus).unwrap();
                    if !entry.1.contains(&path) {
                        entry.1.push(path.clone());
                    }
                }
            }
        }
        let marks = if cand.iter().any(|(_, v)| !v.is_empty()) {
            gpu_marker_paths(tables)
        } else {
            Vec::new()
        };
        let mut warnings: Vec<String> = Vec::new();
        for &(bus, ref paths) in cand.iter() {
            let is_placeholder = placeholder_buses.contains(&bus);
            if !paths.is_empty() {
                let marked: Vec<Vec<String>> = paths
                    .iter()
                    .filter(|p| has_gpu_marker(p, &marks))
                    .cloned()
                    .collect();
                if marked.len() == 1 {
                    let p = marked[0].clone();
                    if is_placeholder {
                        if let Some((_, stale_paths)) =
                            exact_by_bus.iter().find(|(b, _)| *b == bus)
                        {
                            strong_paths.retain(|sp| {
                                !stale_paths.contains(sp)
                                    || exact_by_bus
                                        .iter()
                                        .any(|(ob, op)| *ob != bus && op.contains(sp))
                            });
                        }
                    }
                    if !strong_paths.contains(&p) {
                        if strong_paths.len() < MAX_ANCHORS {
                            strong_paths.push(p);
                        } else if warning.is_none() {
                            warning = Some(format!(
                                "GPU anchor path cap MAX_ANCHORS ({MAX_ANCHORS}) reached - extra strong anchor paths omitted; classification continues (may be incomplete)"
                            ));
                        }
                    }
                } else if marked.len() > 1 {
                    if !is_placeholder {
                        warnings.push(format!(
                            "GPU device-number anchor match for bus {bus} is ambiguous: candidates [{}] - refusing fallback anchoring (fail-closed)",
                            fmt_anchor_paths(&marked)
                        ));
                    }
                } else if !is_placeholder {
                    warnings.push(format!(
                        "GPU device-number anchor match for bus {bus} found candidate scope(s) [{}] but none carries a GPU marker (PEGP/_DOD/NVJT) - refusing fallback anchoring (fail-closed)",
                        fmt_anchor_paths(paths)
                    ));
                }
            } else if !is_placeholder {
                if let Some((_, mp)) = multi.iter().find(|(b, _)| *b == bus) {
                    if !mp.is_empty() {
                        warnings.push(format!(
                            "GPU device-number anchor match for bus {bus}: skipped scope(s) with multiple _ADR values [{}] - refusing fallback anchoring (fail-closed)",
                            fmt_anchor_paths(mp)
                        ));
                    }
                }
            }
        }
        if !warnings.is_empty() {
            let mut extra = String::new();
            for (i, w) in warnings.iter().enumerate() {
                if i > 0 {
                    extra.push_str("; ");
                }
                extra.push_str(w);
            }
            warning = Some(match warning {
                Some(w) if !w.is_empty() => format!("{w}; {extra}"),
                _ => extra,
            });
        }
    }
    if !strong_paths.is_empty() {
        return Anchors {
            strong_paths,
            weak_names: Vec::new(),
            strong: true,
            warning,
        };
    }
    let mut weak_names: Vec<String> = Vec::new();
    for t in tables {
        for c in t.containers.iter() {
            if matches!(c.kind, "Scope" | "Device") {
                let bare = c.name.trim_start_matches(['\\', '^']);
                let last = bare.rsplit('.').next().unwrap_or(bare);
                if last.len() == 4
                    && last.as_bytes()[0] == b'P'
                    && last.as_bytes()[1] == b'E'
                    && last.as_bytes()[2] == b'G'
                    && last.as_bytes()[3].is_ascii_digit()
                    && !weak_names.iter().any(|w| w == last)
                {
                    weak_names.push(String::from(last));
                }
            }
        }
    }
    Anchors {
        strong_paths: Vec::new(),
        weak_names,
        strong: false,
        warning,
    }
}

/// Single-GPU compatibility wrapper around [`find_anchors_buses`].
#[cfg(test)]
pub fn find_anchors(tables: &[TableScan], gpu_bus: u16) -> Anchors {
    find_anchors_buses(tables, &[gpu_bus])
}

fn chain_anchored(a: &Anchors, chain: &[Container]) -> bool {
    if a.strong {
        let cand = TableScan::chain_segs(chain);
        a.strong_paths
            .iter()
            .any(|p| cand.starts_with(p.as_slice()))
    } else {
        let names = TableScan::chain_segs(chain);
        names.iter().any(|n| a.weak_names.iter().any(|w| w == n))
    }
}

#[derive(Debug, Clone)]
pub struct Target {
    pub rule: u8, // 'a' | 'b' | 'c'
    /// index into the scanned table set
    pub table: usize,
    /// method identity for the v2 locator: name + parent PR + pick
    pub name: String,
    pub parent: Option<String>,
    pub pick: usize,
    /// the MethodOp offset (pick numbering compares op offsets)
    pub op_off: usize,
    pub body: (usize, usize),
    pub chain_path: String,
    pub evidence: Vec<&'static str>,
}

fn path_str(chain: &[Container]) -> String {
    if chain.is_empty() {
        return String::from("\\<root>");
    }
    let mut s = String::from("\\");
    let mut first = true;
    for c in chain.iter().rev() {
        if !first {
            s.push('.');
        }
        s.push_str(c.kind);
        s.push(':');
        s.push_str(&c.name);
        first = false;
    }
    s
}

/// Classification result including the truncation flag: callers that
/// WRITE must refuse the whole plan when `truncated` is set (classification
/// was incomplete because a method or target cap was hit).
#[derive(Debug, Clone)]
pub struct Classification {
    pub targets: Vec<Target>,
    pub notes: Vec<String>,
    pub truncated: bool,
}

/// Classify one table set. `gpu_bus` is the PCI bus of the enumerated
/// NVIDIA device (flat-bus root-port convention). Returns the live
/// (non-neutralized, unambiguous) targets; refusals are returned as notes.
/// Kept as the tuple wrapper around [`classify_checked`].
#[cfg(test)]
pub fn classify(tables: &mut [TableScan], gpu_bus: u16) -> (Vec<Target>, Vec<String>) {
    let c = classify_checked(tables, gpu_bus);
    (c.targets, c.notes)
}

/// Same as [`classify`] but also reports truncation (MAX_METHODS /
/// MAX_TARGETS cap hit). Fail-closed callers (descriptor-free write tiers)
/// must refuse when `truncated` is true.
#[cfg(test)]
pub fn classify_checked(tables: &mut [TableScan], gpu_bus: u16) -> Classification {
    classify_checked_buses(tables, &[gpu_bus])
}

/// Multi-GPU classification: union of strong anchors across every given
/// GPU bus (Q62). Rules a/b/c run once over the table set against that
/// union, so each GPU's anchored methods are emitted as targets without
/// duplicating shared methods.
pub fn classify_checked_buses(tables: &mut [TableScan], gpu_buses: &[u16]) -> Classification {
    let mut notes: Vec<String> = Vec::new();
    let mut truncated = false;
    let anchors = find_anchors_buses(tables, gpu_buses);
    if let Some(w) = &anchors.warning {
        notes.push(format!("WARNING: {w}"));
    }
    // A table whose structural method scan hit MAX_METHODS, whose named
    // scan hit MAX_NAMED_NAMES, or whose _ADR map hit MAX_ADR_ENTRIES
    // cannot be classified safely: refuse the whole classification
    // instead of silently losing targets on a large DSDT.
    for (i, t) in tables.iter().enumerate() {
        if t.adr_method_failure_count > 0 {
            let detail = match t.adr_method_failure_first {
                Some((off, why)) => format!(" (first @{off:#x}: {why})"),
                None => String::new(),
            };
            notes.push(format!(
                "WARNING: table {i}: {} Method(_ADR) body parse failure(s) - method anchor(s) omitted{detail}",
                t.adr_method_failure_count
            ));
        }
        if t.methods_truncated {
            notes.push(format!(
                "table {i}: method scan cap MAX_METHODS ({MAX_METHODS}) reached - classification incomplete, targeting refused"
            ));
            truncated = true;
        }
        if t.opaque_truncated {
            notes.push(format!(
                "table {i}: opaque-range cap MAX_OPAQUE_RANGES ({MAX_OPAQUE_RANGES}) reached - classification incomplete, targeting refused"
            ));
            truncated = true;
        }
        if t.path_truncated {
            notes.push(format!(
                "table {i}: container chain/path cap (MAX_CHAIN {MAX_CHAIN}/MAX_PATH_SEGS {MAX_PATH_SEGS}) truncated - classification incomplete, targeting refused"
            ));
            truncated = true;
        }
        if t.adr_truncated {
            notes.push(format!(
                "table {i}: named-constant scan cap MAX_NAMED_NAMES ({MAX_NAMED_NAMES}) reached - classification incomplete, targeting refused"
            ));
            truncated = true;
        }
        if t.adr_map_truncated() {
            notes.push(format!(
                "table {i}: _ADR map cap MAX_ADR_ENTRIES ({MAX_ADR_ENTRIES}) reached - classification incomplete, targeting refused"
            ));
            truncated = true;
        }
    }
    if truncated {
        return Classification {
            targets: Vec::new(),
            notes,
            truncated: true,
        };
    }
    let no_gpu_bdf = gpu_buses.is_empty();
    if !anchors.strong && anchors.weak_names.is_empty() {
        if no_gpu_bdf {
            notes.push(String::from(
                "no GPU BDF supplied - no GPU anchor found (no _ADR match, no PEGx name) - targeting refused",
            ));
        } else {
            notes.push(String::from(
                "no GPU anchor found (no _ADR match, no PEGx name) - targeting refused",
            ));
        }
        return Classification {
            targets: Vec::new(),
            notes,
            truncated: false,
        };
    }
    if !anchors.strong {
        if no_gpu_bdf {
            notes.push(format!(
                "no GPU BDF supplied - weak name-only anchors {:?} (observation only)",
                anchors.weak_names
            ));
        } else {
            notes.push(format!(
                "weak name-only anchors {:?} - no scope _ADR matched the given BDF(s)",
                anchors.weak_names
            ));
        }
    }

    let mut targets: Vec<Target> = Vec::new();

    // Rule (a): PowerResource._OFF in an anchored chain.
    for (i, t) in tables.iter().enumerate() {
        for m in &t.methods {
            if m.name != "_OFF" {
                continue;
            }
            let Some(c) = t.container_of(m.op_off) else { continue };
            if c.kind != "PowerRes" {
                continue;
            }
            let pr = c.name.trim_start_matches(['\\', '^']).to_string();
            let chain = t.chain_for(m.op_off);
            if chain_anchored(&anchors, &chain) {
                if targets.len() >= MAX_TARGETS {
                    truncated = true;
                } else {
                    targets.push(Target {
                        rule: b'a',
                        table: i,
                        name: m.name.clone(),
                        parent: Some(pr),
                        pick: 0, // numbered below
                        op_off: m.op_off,
                        body: (m.body_start, m.body_end),
                        chain_path: path_str(&chain),
                        evidence: t.body_evidence(m.body_start, m.body_end),
                    });
                }
            } else {
                notes.push(format!(
                    "rule-a REFUSE {}/PR {}._OFF ({}): scope chain not GPU-anchored",
                    i, pr, path_str(&chain)
                ));
            }
        }
    }

    // Rule (b): zero-arg, multiple per-scope definitions, exactly one
    // anchored, AND a rail-cut signature (POFF name or PWRG in body).
    let mut names: Vec<&str> = Vec::new();
    for t in tables.iter() {
        for m in &t.methods {
            if !names.contains(&m.name.as_str()) {
                names.push(&m.name);
            }
        }
    }
    for nm in names {
        if nm.starts_with('_') || nm == "GC6I" || nm == "GC6O" || nm == "PON_" {
            continue;
        }
        if nm.len() != 4 || !is_name_seg(nm.as_bytes()) {
            continue;
        }
        let mut sites: Vec<(usize, usize, usize, usize, u8)> = Vec::new(); // (ti, op, bs, be, flags)
        for (ti, t) in tables.iter().enumerate() {
            for m in &t.methods {
                if m.name == nm {
                    sites.push((ti, m.op_off, m.body_start, m.body_end, m.flags));
                }
            }
        }
        if sites.len() < 2 || sites.iter().any(|s| s.4 & 0x07 != 0) {
            continue;
        }
        let mut anchored: Vec<(usize, usize, usize, usize)> = Vec::new();
        for &(ti, op, bs, be, _) in &sites {
            let chain = tables[ti].chain_for(op);
            if chain_anchored(&anchors, &chain) {
                anchored.push((ti, op, bs, be));
            }
        }
        if anchored.len() == 1 {
            let (ti, op, bs, be) = anchored[0];
            let ev = tables[ti].body_evidence(bs, be);
            if nm != "POFF" && !ev.contains(&"PWRG") {
                notes.push(format!(
                    "rule-b REFUSE {}: anchored per-port copy but no rail-cut signature",
                    nm
                ));
                continue;
            }
            if targets.len() >= MAX_TARGETS {
                truncated = true;
            } else {
                targets.push(Target {
                    rule: b'b',
                    table: ti,
                    name: String::from(nm),
                    parent: None,
                    pick: 0,
                    op_off: op,
                    body: (bs, be),
                    chain_path: path_str(&tables[ti].chain_for(bs)),
                    evidence: ev,
                });
            }
        } else if anchored.len() > 1 {
            notes.push(format!(
                "rule-b REFUSE {}: {} anchored definitions (ambiguous multi-GPU?)",
                nm, anchored.len()
            ));
        }
    }

    // Rule (c): GC6I, zero-arg, invoked from an anchored scope. Caller
    // evidence comes from the structural call graph (resolved invocation
    // edges), never raw byte occurrence: a "GC6I" string/buffer byte inside
    // an anchored method must not anchor the target.
    let mut gc6_callers: Vec<(usize, usize)> = Vec::new();
    let mut gc6_call_failures: Vec<String> = Vec::new();
    let has_gc6 = tables
        .iter()
        .any(|t| t.methods.iter().any(|m| m.name == "GC6I"));
    if has_gc6 {
        // Intentional fail-closed corpus-wide isolation (#507): if any table
        // fails during merged namespace construction (scan cap, bad path, or
        // namespace cap), abort the whole rule-c call-graph scan and refuse
        // GC6I rather than resolving against a partial namespace (mirrors
        // Python `classify_checked`).
        match acpi_call_core::build_corpus_namespace(tables) {
            Ok(corpus_ns) => {
                for (j, t2) in tables.iter().enumerate() {
                    match acpi_call_core::TableCallIndex::new_with_corpus_ns(t2, &corpus_ns) {
                        Ok(index) => match index.calls_to_final_seg("GC6I") {
                            Ok((calls, failures)) => {
                                for e in failures {
                                    gc6_call_failures.push(format!("table {j}: {e}"));
                                }
                                for (caller_op, _callee_path) in calls {
                                    if chain_anchored(&anchors, &t2.chain_for(caller_op)) {
                                        gc6_callers.push((j, caller_op));
                                    }
                                }
                            }
                            Err(e) => gc6_call_failures.push(format!("table {j}: {e}")),
                        },
                        Err(e) => gc6_call_failures.push(format!("table {j}: call index: {e}")),
                    }
                }
            }
            Err(e) => gc6_call_failures.push(format!("corpus call index: {e}")),
        }
    }
    if !gc6_callers.is_empty() && !gc6_call_failures.is_empty() {
        notes.push(format!(
            "rule-c WARNING: {} GC6I caller parse failure(s) tolerated; {} anchored caller(s) resolved ({})",
            gc6_call_failures.len(),
            gc6_callers.len(),
            gc6_call_failures[0]
        ));
    }
    for (i, t) in tables.iter().enumerate() {
        for m in &t.methods {
            if m.name != "GC6I" {
                continue;
            }
            if m.flags & 0x07 != 0 {
                notes.push(format!("rule-c REFUSE GC6I@{:#x}: has arguments", m.op_off));
                continue;
            }
            if gc6_callers.is_empty() && !gc6_call_failures.is_empty() {
                notes.push(format!(
                    "rule-c REFUSE GC6I@{:#x}: structural call graph unavailable ({})",
                    m.op_off, gc6_call_failures[0]
                ));
                continue;
            }
            let anchored_call = !gc6_callers.is_empty();
            if anchored_call {
                let chain = t.chain_for(m.op_off);
                if targets.len() >= MAX_TARGETS {
                    truncated = true;
                } else {
                    targets.push(Target {
                        rule: b'c',
                        table: i,
                        name: String::from("GC6I"),
                        parent: None,
                        pick: 0,
                        op_off: m.op_off,
                        body: (m.body_start, m.body_end),
                        chain_path: path_str(&chain),
                        evidence: t.body_evidence(m.body_start, m.body_end),
                    });
                }
            } else {
                notes.push(format!(
                    "rule-c REFUSE GC6I@{:#x}: no anchored caller found",
                    m.op_off
                ));
            }
        }
    }

    // Neutralized bodies: drop with a note (idempotent replay).
    let mut live: Vec<Target> = Vec::new();
    for r in targets {
        let t = &tables[r.table];
        let m = Method {
            name: r.name.clone(),
            op_off: 0,
            body_start: r.body.0,
            body_end: r.body.1,
            flags: 0,
        };
        if t.body_neutralized(&m) {
            notes.push(format!(
                "SKIP neutralized: {} {} body@{:#x} already Return(0)+NoOp",
                r.table, r.name, r.body.0
            ));
            continue;
        }
        live.push(r);
    }

    // Weak-anchor ambiguity gate: refuse ALL same-(rule, name, parent)
    // anchored sites when the anchor is name-only (VMD-remapped ports
    // reuse port names; without an _ADR they cannot be told apart).
    if !anchors.strong {
        let mut dup = vec![false; live.len()];
        for i in 0..live.len() {
            for j in 0..live.len() {
                if i != j
                    && live[i].rule == live[j].rule
                    && live[i].name == live[j].name
                    && live[i].parent == live[j].parent
                {
                    dup[i] = true;
                }
            }
        }
        for (k, r) in live.iter().enumerate() {
            if dup[k] {
                notes.push(format!(
                    "weak-anchor REFUSE {}@{}: ambiguous without _ADR anchor",
                    r.name,
                    r.parent.clone().unwrap_or_default()
                ));
            }
        }
        let mut kept = Vec::new();
        for (i, r) in live.drain(..).enumerate() {
            if !dup[i] {
                kept.push(r);
            }
        }
        live = kept;
    }

    // pick numbering must match `locate_method(name, parent, pick)` exactly:
    // - parent Some(P): 1-based index among same-named methods whose
    //   containing container is a PowerRes named P, file order;
    // - parent None (rule-b/rule-c targets): 1-based index among ALL
    //   same-named methods that are NOT inside a PowerRes, file order -
    //   counting only PowerRes methods here made every parentless target
    //   pick 1 while locate_method resolved the Nth non-PR method (Y9000K
    //   ssdt-0a: wrong POFF 0x47d4 instead of the anchored 0x7bfa).
    for r in &mut live {
        let t = &tables[r.table];
        let mut idx = 0usize;
        for m2 in &t.methods {
            if m2.name != r.name {
                continue;
            }
            let c2 = t.container_of(m2.op_off);
            let is_pr = c2.map(|c| c.kind == "PowerRes").unwrap_or(false);
            match r.parent.as_deref() {
                Some(want) => {
                    if !is_pr {
                        continue;
                    }
                    let pr2 = c2
                        .map(|c| c.name.trim_start_matches(['\\', '^']).to_string())
                        .unwrap_or_default();
                    if pr2 != want {
                        continue;
                    }
                }
                None => {
                    if is_pr {
                        continue;
                    }
                }
            }
            if m2.op_off < r.op_off {
                idx += 1;
            }
        }
        r.pick = idx + 1;
    }
    if truncated {
        notes.push(format!(
            "MAX_TARGETS cap ({MAX_TARGETS}) reached - additional classification targets omitted (truncated)"
        ));
    }
    Classification {
        targets: live,
        notes,
        truncated,
    }
}
