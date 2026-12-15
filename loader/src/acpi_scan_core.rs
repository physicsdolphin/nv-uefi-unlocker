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

use alloc::format;
use alloc::string::ToString;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

// ---------------------------------------------------------------------------
// Caps - every unbounded shape gets one; exceeding is a refusal, not a
// heuristic.
// ---------------------------------------------------------------------------
pub const MAX_CONTAINERS: usize = 2048;
pub const MAX_RAW_CONTAINERS: usize = 2048;
pub const MAX_METHODS: usize = 1024;
pub const MAX_ADR_ENTRIES: usize = 256;
pub const MAX_TARGETS: usize = 32;
pub const MAX_BODY_REFS: usize = 64;
pub const MAX_PATH_SEGS: usize = 16;
pub const MAX_CHAIN: usize = 24;
pub const WALK_DEPTH: usize = 16;
pub const MAX_TABLE: usize = 1024 * 1024;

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
}

// ---------------------------------------------------------------------------
// AML primitives
// ---------------------------------------------------------------------------

/// (length including marker, offset of first content byte). ACPI 6.x
/// 20.2.4.3.
fn pkg_length(b: &[u8], at: usize) -> Option<(usize, usize)> {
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

fn is_name_seg(s: &[u8]) -> bool {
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

/// Skip one TermArg (NameOp values etc.). Conservative: only shapes that
/// occur in real NameOp values; unknown returns None (caller degrades).
fn skip_term_arg(b: &[u8], off: usize) -> Option<usize> {
    let x = *b.get(off)?;
    let end = match x {
        BYTE_OP => off + 2,
        WORD_OP => off + 3,
        DWORD_OP => off + 5,
        QWORD_OP => off + 9,
        STRING_OP => {
            let mut e = off + 1;
            loop {
                match b.get(e) {
                    None | Some(0x00) => break e + 1,
                    Some(_) => e += 1,
                }
            }
        }
        BUFFER_OP | PACKAGE_OP => {
            let pl = pkg_length(b, off + 1)?;
            off + 1 + pl.0
        }
        0x00..=0x06 => off + 1,
        0x60..=0x6E => off + 1,
        EXT_OP if *b.get(off + 1)? == 0x30 || *b.get(off + 1)? == 0x31 => off + 2,
        _ => {
            let (name, nlen) = parse_name(b, off)?;
            let _ = name;
            off + nlen
        }
    };
    if end > b.len() {
        None
    } else {
        Some(end)
    }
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
                    let Some(e) = skip_term_arg(b, off + 2 + nlen + 1) else {
                        degraded = true;
                        if lenient { off += 1; continue; }
                        break;
                    };
                    let Some(e2) = skip_term_arg(b, e) else {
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
                    off = off + 2 + length;
                }
            } else if sub == EXT_DATAREGION {
                let Some((_, nlen)) = parse_name(b, off + 2) else {
                    degraded = true;
                    if lenient { off += 1; continue; }
                    break;
                };
                off = off + 2 + nlen;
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
            let Some(e) = skip_term_arg(b, off + 1 + nlen) else {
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
            off = off + 1 + l1 + l2;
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
            let Some(pred) = skip_term_arg(b, p) else {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            };
            if pred > stop {
                degraded = true;
                if lenient { off += 1; continue; }
                break;
            }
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
    /// offset of the final 4-byte NameSeg (for same-length name hiding,
    /// e.g. `_PR3` -> `XPR3`)
    pub name_off: usize,
    pub body_start: usize,
    pub body_end: usize,
    pub flags: u8,
}

fn scan_methods(b: &[u8]) -> Vec<Method> {
    let mut out = Vec::new();
    for off in 36..b.len().saturating_sub(6) {
        if b[off] != METHOD_OP {
            continue;
        }
        let Some((length, p)) = pkg_length(b, off + 1) else { continue };
        if length == 0 || off + 1 + length > b.len() {
            continue;
        }
        let stop = off + 1 + length;
        let Some((name, nlen)) = parse_name(b, p) else { continue };
        if name.is_empty() || p + nlen >= stop {
            continue;
        }
        if out.len() < MAX_METHODS {
            out.push(Method {
                name,
                op_off: off,
                name_off: p + nlen - 4,
                body_start: p + nlen + 1,
                body_end: stop,
                flags: b[p + nlen],
            });
        }
    }
    out
}

/// NameOp sites: (name, values, op_off) in the shapes an _ADR takes.
fn scan_named_names(b: &[u8]) -> Vec<(String, Vec<u64>, usize)> {
    let mut out = Vec::new();
    let mut off = 36usize;
    while off + 8 <= b.len() {
        if b[off] != NAME_OP {
            off += 1;
            continue;
        }
        let Some(seg) = b.get(off + 1..off + 5) else { break };
        if !is_name_seg(seg) {
            off += 1;
            continue;
        }
        let nm = seg_str(seg);
        let lead = b[off + 5];
        if lead == DWORD_OP && off + 10 <= b.len() {
            let v = u32::from_le_bytes(b[off + 6..off + 10].try_into().unwrap()) as u64;
            out.push((nm, vec![v], off));
            off += 10;
        } else if lead == WORD_OP && off + 8 <= b.len() {
            let v = u16::from_le_bytes(b[off + 6..off + 8].try_into().unwrap()) as u64;
            out.push((nm, vec![v], off));
            off += 8;
        } else if lead == PACKAGE_OP {
            if let Some((length, p)) = pkg_length(b, off + 5) {
                let end = (off + 5 + length).min(b.len());
                let mut vals = Vec::new();
                let mut i = p;
                while i + 5 <= end {
                    if b[i] == DWORD_OP {
                        vals.push(u32::from_le_bytes(b[i + 1..i + 5].try_into().unwrap()) as u64);
                        i += 5;
                    } else {
                        i += 1;
                    }
                }
                if !vals.is_empty() {
                    out.push((nm, vals, off));
                }
                off += 5 + length;
            } else {
                off += 1;
            }
        } else {
            off += 1;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// TableScan
// ---------------------------------------------------------------------------

pub struct TableScan {
    pub buf: Vec<u8>,
    /// strict + tail containers (walk order = file order)
    pub containers: Vec<Container>,
    raw_objs: Vec<Container>,
    raw_bad: Vec<bool>,
    pub methods: Vec<Method>,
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
        let mut containers = Vec::new();
        let degraded = walk_containers(&buf, 36, buf.len(), 0, false, &mut containers);
        if degraded {
            let tail_start = containers.last().map(|c| c.end).unwrap_or(36);
            if tail_start < buf.len() {
                // tail containers merge straight into `containers` - no
                // separate field (the old one was never read).
                let mut tail = Vec::new();
                walk_containers(&buf, tail_start, buf.len(), 0, true, &mut tail);
                containers.extend(tail.iter().cloned());
            }
        }
        let raw_objs = raw_containers(&buf);
        let raw_bad = mark_bad(&raw_objs);
        let methods = scan_methods(&buf);
        let adr_names = scan_named_names(&buf);
        Ok(TableScan {
            buf,
            containers,
            raw_objs,
            raw_bad,
            methods,
            adr_names,
            degraded,
        })
    }

    /// Innermost container containing `off`; preference Strict > Tail >
    /// Raw. Returns None when nothing covers it.
    pub fn container_of(&self, off: usize) -> Option<&Container> {
        let mut best: Option<&Container> = None;
        for c in &self.containers {
            if c.start <= off && off < c.end {
                if best.map(|b| c.start > b.start).unwrap_or(true) {
                    best = Some(c);
                }
            }
        }
        if best.is_some() {
            return best;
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

    /// Container chain innermost -> root, by repeated containment.
    pub fn chain_for(&self, off: usize) -> Vec<Container> {
        let mut chain = Vec::new();
        let mut cur = match self.container_of(off) {
            Some(c) => c,
            None => return chain,
        };
        for _ in 0..MAX_CHAIN {
            chain.push(Container {
                kind: cur.kind,
                name: cur.name.clone(),
                op_off: cur.op_off,
                start: cur.start,
                end: cur.end,
                grade: cur.grade,
            });
            let mut nxt: Option<&Container> = None;
            for c in &self.containers {
                if c.op_off == cur.op_off {
                    continue;
                }
                if c.start <= cur.op_off && cur.op_off < c.end && c.op_off < cur.op_off {
                    // innermost parent wins (largest start), matching the
                    // Python classifier's `nxt.start < o.start -> replace`
                    if nxt.map(|n| c.start > n.start).unwrap_or(true) {
                        nxt = Some(c);
                    }
                }
            }
            match nxt {
                Some(n) => cur = n,
                None => break,
            }
        }
        chain
    }

    /// Fully-qualified path of a chain, root-first, as bare NameSegs.
    /// A name starting with RootChar resets the accumulation (absolute).
    pub fn chain_segs(chain: &[Container]) -> Vec<String> {
        let mut parts: Vec<String> = Vec::new();
        for c in chain.iter().rev() {
            let absolute = c.name.starts_with('\\');
            let segs: Vec<&str> = c
                .name
                .trim_start_matches(['\\', '^'])
                .split('.')
                .filter(|s| !s.is_empty())
                .collect();
            if absolute {
                parts.clear();
            }
            for s in segs {
                parts.push(String::from(s));
            }
        }
        parts.truncate(MAX_PATH_SEGS);
        parts
    }

    /// scope-path -> _ADR values, from Name(_ADR, const) AND Method(_ADR)
    /// bodies holding exactly one Dword const (the Insyde default-port
    /// form). Attached to the innermost container's full path only.
    pub fn adr_map(&self) -> Vec<(Vec<String>, Vec<u64>)> {
        let mut m: Vec<(Vec<String>, Vec<u64>)> = Vec::new();
        let attach = |m: &mut Vec<(Vec<String>, Vec<u64>)>, off: usize, vals: &[u64]| {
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
            }
        };
        for (nm, vals, off) in &self.adr_names {
            if nm == "_ADR" {
                attach(&mut m, *off, vals);
            }
        }
        for meth in &self.methods {
            if meth.name != "_ADR" {
                continue;
            }
            let mut consts: Vec<u64> = Vec::new();
            let mut i = meth.body_start;
            while i + 5 <= meth.body_end {
                if self.buf[i] == DWORD_OP {
                    let v = u32::from_le_bytes(self.buf[i + 1..i + 5].try_into().unwrap()) as u64;
                    if !consts.contains(&v) {
                        consts.push(v);
                    }
                    i += 5;
                } else {
                    i += 1;
                }
            }
            if consts.len() == 1 {
                attach(&mut m, meth.op_off, &consts);
            }
        }
        m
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

    /// NameOp sites whose final NameSeg equals `want` (values skipped
    /// conservatively). Returns (op_off, name_off, value_end). Used by
    /// the auto capability gate to locate `Name(_PR3, Package(...))`
    /// as well as `Method(_PR3)`.
    pub fn find_name_op_sites(&self, want: &str) -> Vec<(usize, usize, usize)> {
        let mut out = Vec::new();
        let b = &self.buf;
        let mut off = 36usize;
        while off + 6 <= b.len() {
            if b[off] != NAME_OP {
                off += 1;
                continue;
            }
            let Some((name, nlen)) = parse_name(b, off + 1) else {
                off += 1;
                continue;
            };
            let last = name.trim_start_matches(['\\', '^']).rsplit('.').next().unwrap_or("");
            if last == want {
                let name_end = off + 1 + nlen;
                if let Some(end) = skip_term_arg(b, name_end) {
                    if end <= b.len() && name_end >= 4 {
                        out.push((off, name_end - 4, end));
                    }
                }
            }
            off += 1;
        }
        out
    }

    /// Is `op_off` inside a method body? Used to reject raw NameOp hits
    /// that are method-body data bytes rather than namespace objects.
    pub fn inside_method_body(&self, off: usize) -> bool {
        self.methods
            .iter()
            .any(|m| m.op_off < off && off < m.body_end)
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

    /// Generator-compatible locator: 1-based `pick` over same-named
    /// methods with the same containing-PowerResource name, file order.
    /// Returns the method's body window.
    pub fn locate_method(
        &self,
        name: &str,
        parent: Option<&str>,
        pick: usize,
    ) -> Result<(usize, usize), ScanError> {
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
        let Some(m) = matches.get(pick.checked_sub(1).ok_or(ScanError::Ambiguous)?) else {
            return Err(ScanError::Ambiguous);
        };
        Ok((m.body_start, m.body_end))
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
}

/// Strong anchor: scope path whose _ADR == (gpu_bus << 16) (flat-bus
/// convention: GPU at bb:00.f hangs off the root port at device bb, so
/// the port _ADR = bb<<16). Weak fallback: PEGx-named scopes, used ONLY
/// when no strong anchor exists anywhere.
pub fn find_anchors(tables: &[TableScan], gpu_bus: u16) -> Anchors {
    let want = (gpu_bus as u64) << 16;
    let mut strong_paths: Vec<Vec<String>> = Vec::new();
    for t in tables {
        for (path, vals) in t.adr_map() {
            if vals.contains(&want) && !strong_paths.contains(&path) {
                if strong_paths.len() < MAX_TARGETS {
                    strong_paths.push(path);
                }
            }
        }
    }
    if !strong_paths.is_empty() {
        return Anchors {
            strong_paths,
            weak_names: Vec::new(),
            strong: true,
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
    }
}

/// Exact strong-anchor scope match (the root-port Device itself, not a
/// descendant PowerResource/Device). Used by the auto capability gate
/// for `_PR3` / `_S0W` direct children of that root port.
pub fn chain_exact_anchor(a: &Anchors, chain: &[Container]) -> bool {
    if !a.strong {
        return false;
    }
    let cand = TableScan::chain_segs(chain);
    a.strong_paths.iter().any(|p| *p == cand)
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
    pub rule: u8, // 'a' | 'b' | 'c' (scan) | 'd' _PR3 hide | 'e' _S0W gate (auto)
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

pub fn path_str(chain: &[Container]) -> String {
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

/// Classify one table set. `gpu_bus` is the PCI bus of the enumerated
/// NVIDIA device (flat-bus root-port convention). Returns the live
/// (non-neutralized, unambiguous) targets; refusals are returned as notes.
pub fn classify(tables: &mut [TableScan], gpu_bus: u16) -> (Vec<Target>, Vec<String>) {
    let mut notes: Vec<String> = Vec::new();
    let anchors = find_anchors(tables, gpu_bus);
    if !anchors.strong && anchors.weak_names.is_empty() {
        notes.push(String::from(
            "no GPU anchor found (no _ADR match, no PEGx name) - targeting refused",
        ));
        return (Vec::new(), notes);
    }
    if !anchors.strong {
        notes.push(format!(
            "weak name-only anchors {:?} - no scope _ADR matched the given BDF(s)",
            anchors.weak_names
        ));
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
                if targets.len() < MAX_TARGETS {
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
            if targets.len() < MAX_TARGETS {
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

    // Rule (c): GC6I, zero-arg, invoked from an anchored scope.
    for (i, t) in tables.iter().enumerate() {
        for m in &t.methods {
            if m.name != "GC6I" {
                continue;
            }
            if m.flags & 0x07 != 0 {
                notes.push(format!("rule-c REFUSE GC6I@{:#x}: has arguments", m.op_off));
                continue;
            }
            let mut anchored_call = false;
            for t2 in tables.iter() {
                for m2 in &t2.methods {
                    if t2.body_has_name(m2.body_start, m2.body_end, b"GC6I")
                        && chain_anchored(&anchors, &t2.chain_for(m2.op_off))
                    {
                        anchored_call = true;
                    }
                }
            }
            if anchored_call {
                let chain = t.chain_for(m.op_off);
                if targets.len() < MAX_TARGETS {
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
            name_off: 0,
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
            if dup[k] && r.rule == b'a' {
                notes.push(format!(
                    "weak-anchor REFUSE {}@{}: ambiguous without _ADR anchor",
                    r.name,
                    r.parent.clone().unwrap_or_default()
                ));
            }
        }
        let mut kept = Vec::new();
        for (i, r) in live.drain(..).enumerate() {
            if !(dup[i] && r.rule == b'a') {
                kept.push(r);
            }
        }
        live = kept;
    }

    // pick numbering, generator-compatible: 1-based index of this method
    // among same-named methods with the same containing-PR name, file order.
    for r in &mut live {
        let t = &tables[r.table];
        let mut idx = 0usize;
        for m2 in &t.methods {
            if m2.name != r.name {
                continue;
            }
            let Some(c2) = t.container_of(m2.op_off) else { continue };
            if c2.kind != "PowerRes" {
                continue;
            }
            let pr2 = c2.name.trim_start_matches(['\\', '^']);
            let r_parent = r.parent.as_deref().unwrap_or("");
            if !r_parent.is_empty() && pr2 != r_parent {
                continue;
            }
            if r_parent.is_empty() && !pr2.is_empty() {
                continue;
            }
            if m2.op_off < r.op_off {
                idx += 1;
            }
        }
        r.pick = idx + 1;
    }
    (live, notes)
}
