//! Host-testable ACPI root-bridge `_CRS` evaluator.
//!
//! The old `reswin::crs` parser only finds a static `Name(_CRS,
//! ResourceTemplate())`. Real firmware (Z170-A) implements `PCI0._CRS`
//! as a Method that patches a template buffer from AML fields backed by
//! an ACPI NVS OperationRegion (`SANV.M64B/M64L`). This module evaluates
//! that limited AML subset at EFI stage:
//!
//! - reuses the neighbour ACPI scanner (`TableScan` containers/methods,
//!   full method scan, NameString/NamePath parsing);
//! - supports the data/operations needed by resource-setting methods:
//!   Name/Buffer/String/Integer/Package, OperationRegion Field reads
//!   (SystemMemory and PCI_Config via callbacks; non-literal offset/length
//!   TermArgs such as `SANB`/`SANL` Names are evaluated lazily),
//!   Create{Byte,Word,DWord,QWord,Bit}Field, Store, Increment/Decrement,
//!   arithmetic/bit/logic/comparison, Divide, Concatenate, string/integer/
//!   buffer conversions, SizeOf/Index/DerefOf/ObjectType/CondRefOf,
//!   If/Else/While/Break/Continue/Return, and zero-or-more-argument Method
//!   calls into the same namespace;
//! - never writes host memory or PCI config: callbacks are read-only;
//! - fails closed on unsupported opcodes, malformed packages, host read
//!   errors and evaluation caps.
//!
//! `OSYS` handling: firmware `_INI` normally runs under the OS and sets
//! GNVS.OSYS before `_CRS` is evaluated. At EFI stage OSYS still has its
//! firmware initial value, which can select the legacy `XBUF` branch
//! without the 64-bit QWordMemory window. The evaluator accepts an
//! explicit `osys_override` (the loader passes the Windows value
//! 0x07DF) that overlays reads of the GNVS/SANV SystemMemory 16-bit OSYS
//! field only, without modifying NVS memory.
//!
//! Resource/time caps: 256 tables, 16 MiB/table, 65536 methods, 65536
//! names/fields, 16384 regions, 1M evaluation steps, 1 MiB/package, depth
//! 48, call depth 16. Namespace lookups use a `BTreeMap` path index with
//! duplicate/ambiguity rejection; host byte reads are bounded by the
//! `CrsHost` implementation (the EFI host caps SystemMemory reads at
//! 64 KiB and validates the UEFI memory map). Root bridges are filtered by
//! optional `_SEG` and `_STA` (presence/enabled), and PCI config fields
//! resolve their BDF from the owning root bridge `_BBN`/`_ADR`.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::acpi_scan_core::acpi_call_core::{
    is_name_start, parse_name_parts, scan_all_methods, NameParts,
};
use crate::acpi_scan_core::{is_name_seg, pkg_length, TableScan};
use reswin::desc::{parse_template_checked, MemKind, Resource};

const MAX_TABLE: usize = 16 * 1024 * 1024;
const MAX_TABLES: usize = 256;
const MAX_PATH_SEGS: usize = 16;
const MAX_METHODS: usize = 65536;
const MAX_NAMES: usize = 65536;
const MAX_FIELDS: usize = 65536;
const MAX_REGIONS: usize = 16384;
const MAX_STEPS: usize = 1_000_000;
const MAX_DEPTH: usize = 48;
const MAX_CALL_DEPTH: usize = 16;
const MAX_BUFFER_BYTES: usize = 1024 * 1024;
const MAX_PACKAGE_ELEMS: usize = 65536;

const PNP0A03_EISA: u64 = 0x030A_D041;
const PNP0A08_EISA: u64 = 0x080A_D041;

/// Read-only host access used by `_CRS` evaluation.
pub trait CrsHost {
    fn read_system_memory(&mut self, addr: u64, out: &mut [u8]) -> Result<(), ()>;
    fn read_pci_config(
        &mut self,
        bus: u8,
        dev: u8,
        fun: u8,
        offset: u16,
        out: &mut [u8],
    ) -> Result<(), ()>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrsError {
    NoTables,
    Table(&'static str),
    NoRootBridge,
    NoCrs,
    Eval(&'static str),
    Opcode(u8, usize),
    Ctx(String),
    HostRead,
    Cap(&'static str),
}

#[derive(Debug, Clone)]
pub struct CrsEval {
    pub root_path: Vec<String>,
    pub method: bool,
    pub resources: Vec<Resource>,
    /// False when the returned Buffer was truncated or lacked a valid
    /// two-byte EndTag. The decoded prefix stays in `resources` for
    /// diagnostics, but it must be treated as Low confidence and never
    /// authorize Stage B. Non-zero bridge _TRA translation is applied by
    /// the descriptor decoder and does not make the template unclean.
    pub template_clean: bool,
    pub osys_override: Option<u64>,
    pub osys_override_used: bool,
    pub steps: usize,
}

impl core::fmt::Display for CrsError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            CrsError::NoTables => write!(f, "no ACPI tables"),
            CrsError::Table(e) => write!(f, "table parse: {e}"),
            CrsError::NoRootBridge => write!(f, "no root bridge _HID"),
            CrsError::NoCrs => write!(f, "no _CRS on root bridge"),
            CrsError::Eval(e) => write!(f, "eval: {e}"),
            CrsError::Opcode(x, at) => write!(f, "unsupported AML opcode {x:#04x} at {at:#x}"),
            CrsError::Ctx(s) => write!(f, "{s}"),
            CrsError::HostRead => write!(f, "host read failed"),
            CrsError::Cap(e) => write!(f, "cap: {e}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Value {
    Int(u64),
    Buf(Vec<u8>),
    Str(Vec<u8>),
    Package(Vec<Value>),
    /// Reference produced by `Index` and consumed by `DerefOf` (ASL
    /// `Buf[i]` / `Pkg[i]` expressions). The element snapshot is enough for
    /// read-only _CRS evaluation; writes through references are not used by
    /// resource-setting methods.
    Ref(Box<Value>),
}

impl Value {
    fn as_int(&self) -> Result<u64, CrsError> {
        match self {
            Value::Int(v) => Ok(*v),
            _ => Err(CrsError::Eval("expected integer")),
        }
    }
}

#[derive(Clone)]
struct MethodDef {
    path: Vec<String>,
    table: usize,
    body_start: usize,
    body_end: usize,
    args: u8,
}

#[derive(Clone)]
struct NameDef {
    path: Vec<String>,
    table: usize,
    val_start: usize,
}

#[derive(Clone)]
struct RegionDef {
    path: Vec<String>,
    space: u8,
    table: usize,
    base: Option<u64>,
    len: Option<u64>,
    base_pos: usize,
    len_pos: usize,
    scope_path: Vec<String>,
}

#[derive(Clone)]
struct FieldDef {
    path: Vec<String>,
    region_candidates: Vec<Vec<String>>,
    bit_offset: usize,
    bit_len: usize,
}

const KIND_METHOD: u8 = 1;
const KIND_NAME: u8 = 2;
const KIND_REGION: u8 = 4;
const KIND_FIELD: u8 = 8;

/// Namespace index entry: kind bitmask + index into the matching kind
/// vector. `idx` is only meaningful when exactly one kind bit is set.
#[derive(Clone, Copy)]
struct KindSlot {
    mask: u8,
    idx: usize,
}

struct Namespace {
    methods: Vec<MethodDef>,
    names: Vec<NameDef>,
    regions: Vec<RegionDef>,
    fields: Vec<FieldDef>,
    /// Namespace path -> object-kind bitmask + vector index. ACPI objects
    /// share one namespace; duplicate definitions or a path defined as two
    /// kinds are ambiguous and rejected instead of first-wins.
    kinds: BTreeMap<Vec<String>, KindSlot>,
    duplicates: BTreeSet<Vec<String>>,
}

impl Namespace {
    fn build_index(
        methods: &[MethodDef],
        names: &[NameDef],
        regions: &[RegionDef],
        fields: &[FieldDef],
    ) -> (BTreeMap<Vec<String>, KindSlot>, BTreeSet<Vec<String>>) {
        let mut kinds: BTreeMap<Vec<String>, KindSlot> = BTreeMap::new();
        let mut duplicates: BTreeSet<Vec<String>> = BTreeSet::new();
        let mut add = |path: &[String], bit: u8, idx: usize| {
            let e = kinds
                .entry(path.to_vec())
                .or_insert(KindSlot { mask: 0, idx });
            if e.mask & bit != 0 {
                duplicates.insert(path.to_vec());
            } else if e.mask == 0 {
                e.idx = idx;
            }
            e.mask |= bit;
        };
        for (i, m) in methods.iter().enumerate() {
            add(&m.path, KIND_METHOD, i);
        }
        for (i, n) in names.iter().enumerate() {
            add(&n.path, KIND_NAME, i);
        }
        for (i, r) in regions.iter().enumerate() {
            add(&r.path, KIND_REGION, i);
        }
        for (i, f) in fields.iter().enumerate() {
            add(&f.path, KIND_FIELD, i);
        }
        (kinds, duplicates)
    }

    fn unique_slot(&self, path: &[String]) -> Result<Option<KindSlot>, CrsError> {
        if self.duplicates.contains(path) {
            return Err(bad("duplicate namespace definition"));
        }
        let Some(slot) = self.kinds.get(path).copied() else {
            return Ok(None);
        };
        if slot.mask.count_ones() > 1 {
            return Err(bad("ambiguous namespace object kind"));
        }
        Ok(Some(slot))
    }

    fn unique_mask(&self, path: &[String]) -> Result<u8, CrsError> {
        Ok(self.unique_slot(path)?.map(|s| s.mask).unwrap_or(0))
    }

    fn find_method(&self, path: &[String]) -> Result<Option<MethodDef>, CrsError> {
        let slot = self.unique_slot(path)?;
        match slot {
            Some(s) if s.mask & KIND_METHOD != 0 => Ok(self.methods.get(s.idx).cloned()),
            _ => Ok(None),
        }
    }

    fn has_name(&self, path: &[String]) -> Result<bool, CrsError> {
        Ok(self.unique_mask(path)? & KIND_NAME != 0)
    }

    fn find_name(&self, path: &[String]) -> Result<Option<NameDef>, CrsError> {
        let slot = self.unique_slot(path)?;
        match slot {
            Some(s) if s.mask & KIND_NAME != 0 => Ok(self.names.get(s.idx).cloned()),
            _ => Ok(None),
        }
    }

    fn has_field(&self, path: &[String]) -> Result<bool, CrsError> {
        Ok(self.unique_mask(path)? & KIND_FIELD != 0)
    }

    fn find_field(&self, path: &[String]) -> Result<Option<FieldDef>, CrsError> {
        let slot = self.unique_slot(path)?;
        match slot {
            Some(s) if s.mask & KIND_FIELD != 0 => Ok(self.fields.get(s.idx).cloned()),
            _ => Ok(None),
        }
    }

    fn find_region(&self, candidates: &[Vec<String>]) -> Result<Option<RegionDef>, CrsError> {
        for c in candidates {
            let slot = self.unique_slot(c)?;
            if let Some(s) = slot {
                if s.mask & KIND_REGION != 0 {
                    return Ok(self.regions.get(s.idx).cloned());
                }
            }
        }
        Ok(None)
    }
}

fn combine_path(scope: &[String], nr: &NameParts) -> Option<Vec<String>> {
    if nr.is_null || nr.segs.is_empty() {
        return None;
    }
    let mut path = if nr.root {
        Vec::new()
    } else if nr.parents > 0 {
        if nr.parents > scope.len() {
            return None;
        }
        scope[..scope.len() - nr.parents].to_vec()
    } else {
        scope.to_vec()
    };
    if path.len() + nr.segs.len() > MAX_PATH_SEGS {
        return None;
    }
    path.extend(nr.segs.iter().cloned());
    Some(path)
}

fn candidate_paths(nr: &NameParts, scope: &[String]) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    if nr.is_null || nr.segs.is_empty() {
        return out;
    }
    if nr.root {
        if nr.segs.len() <= MAX_PATH_SEGS {
            out.push(nr.segs.clone());
        }
        return out;
    }
    if nr.parents > 0 {
        if nr.parents <= scope.len() {
            let mut p = scope[..scope.len() - nr.parents].to_vec();
            if p.len() + nr.segs.len() <= MAX_PATH_SEGS {
                p.extend(nr.segs.iter().cloned());
                out.push(p);
            }
        }
        return out;
    }
    for k in 0..=scope.len() {
        let mut p = scope[..scope.len() - k].to_vec();
        if p.len() + nr.segs.len() > MAX_PATH_SEGS {
            continue;
        }
        p.extend(nr.segs.iter().cloned());
        out.push(p);
    }
    out
}

fn seg_string(b: &[u8]) -> String {
    let mut s = String::new();
    for &c in b {
        s.push(c as char);
    }
    s
}

fn const_int_at(b: &[u8], pos: usize) -> Option<u64> {
    let x = *b.get(pos)?;
    match x {
        0x00 => Some(0),
        0x01 => Some(1),
        0xFF => Some(u64::MAX),
        0x0A => Some(*b.get(pos + 1)? as u64),
        0x0B => {
            let v = u16::from_le_bytes(b.get(pos + 1..pos + 3)?.try_into().ok()?);
            Some(v as u64)
        }
        0x0C => {
            let v = u32::from_le_bytes(b.get(pos + 1..pos + 5)?.try_into().ok()?);
            Some(v as u64)
        }
        0x0E => {
            let v = u64::from_le_bytes(b.get(pos + 1..pos + 9)?.try_into().ok()?);
            Some(v)
        }
        _ => None,
    }
}

fn skip_term_arg(b: &[u8], pos: usize) -> Option<usize> {
    let x = *b.get(pos)?;
    let end = match x {
        0x00 | 0x01 | 0xFF => pos + 1,
        0x0A => pos + 2,
        0x0B => pos + 3,
        0x0C => pos + 5,
        0x0E => pos + 9,
        0x0D => {
            let mut p = pos + 1;
            loop {
                if *b.get(p)? == 0 {
                    break p + 1;
                }
                p += 1;
            }
        }
        0x11 | 0x12 | 0x13 => {
            let (len, _) = pkg_length(b, pos + 1)?;
            if len == 0 {
                return None;
            }
            (pos + 1).checked_add(len)?
        }
        0x60..=0x6E => pos + 1,
        _ if is_name_start(x) => parse_name_parts(b, pos)?.end,
        0x5B => {
            let sub = *b.get(pos + 1)?;
            if sub == 0x30 || sub == 0x31 || sub == 0x33 {
                pos + 2
            } else {
                return None;
            }
        }
        _ => return None,
    };
    if end > b.len() {
        None
    } else {
        Some(end)
    }
}

fn merge_ranges(ranges: &mut Vec<(usize, usize)>) {
    ranges.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (s, e) in ranges.drain(..) {
        if s >= e {
            continue;
        }
        if let Some(last) = out.last_mut() {
            if s < last.1 {
                if e > last.1 {
                    last.1 = e;
                }
                continue;
            }
        }
        out.push((s, e));
    }
    *ranges = out;
}

fn in_ranges(ranges: &[(usize, usize)], off: usize) -> bool {
    let idx = ranges.partition_point(|&(s, _)| s <= off);
    idx > 0 && off < ranges[idx - 1].1
}

/// Scope path at an AML offset: strict/tail container chain first, falling
/// back to the scanner's raw-container path only when the strict chain is
/// absent/raw. `scope_path_at` already encodes this preference (validated
/// chain -> non-empty segs, else full raw chain).
fn scope_at(scan: &TableScan, off: usize) -> Vec<String> {
    scan.scope_path_at(off)
}

fn scan_namespace(scans: &[TableScan]) -> Result<Namespace, CrsError> {
    let mut methods: Vec<MethodDef> = Vec::new();
    let mut names: Vec<NameDef> = Vec::new();
    let mut regions: Vec<RegionDef> = Vec::new();
    let mut fields: Vec<FieldDef> = Vec::new();

    for (ti, scan) in scans.iter().enumerate() {
        let b = &scan.buf;

        // Methods + skip ranges (method headers/bodies are never scanned
        // for Name/Region/Field definitions).
        let mut method_ranges: Vec<(usize, usize)> = Vec::new();
        let ms = scan_all_methods(b).map_err(CrsError::Table)?;
        for m in ms {
            if methods.len() >= MAX_METHODS {
                return Err(CrsError::Cap("methods"));
            }
            // Re-parse the method NameString from the raw table:
            // `Method.name` came through `parse_name`, which drops `^`
            // parent prefixes. NameParts keeps root/parent/segments so
            // `Method(^FOO)` resolves in the enclosing scope.
            let Some((_, name_at)) = pkg_length(b, m.op_off + 1) else {
                continue;
            };
            let Some(nr) = parse_name_parts(b, name_at) else {
                continue;
            };
            if nr.is_null || nr.segs.is_empty() {
                continue;
            }
            let scope = scope_at(scan, m.op_off);
            let Some(path) = combine_path(&scope, &nr) else {
                continue;
            };
            let args = m.flags & 0x07;
            if args > 7 || m.body_start > m.body_end || m.body_end > b.len() {
                continue;
            }
            method_ranges.push((m.op_off, m.body_end));
            methods.push(MethodDef {
                path,
                table: ti,
                body_start: m.body_start,
                body_end: m.body_end,
                args,
            });
        }
        merge_ranges(&mut method_ranges);

        // External declarations are metadata, not definitions; skip
        // their operand bytes (which include ObjectType 0x08 / counts).
        let mut external_ranges: Vec<(usize, usize)> = Vec::new();
        let mut off = 36usize;
        while off + 2 < b.len() {
            if b[off] == 0x15 && !in_ranges(&method_ranges, off) {
                if let Some(nr) = parse_name_parts(b, off + 1) {
                    if !nr.is_null
                        && !nr.segs.is_empty()
                        && nr.end + 2 <= b.len()
                        && b[nr.end] <= 15
                        && b[nr.end + 1] <= 7
                    {
                        external_ranges.push((off, nr.end + 2));
                        off = nr.end + 2;
                        continue;
                    }
                }
            }
            off += 1;
        }
        merge_ranges(&mut external_ranges);
        let mut skip = method_ranges.clone();
        skip.extend(external_ranges.iter().copied());
        merge_ranges(&mut skip);

        // Fields (0x5B 0x81). Parse the field list into a temporary vec;
        // commit only if the whole package parses cleanly. Advance past
        // the whole package so inner field bytes are never rescanned.
        let mut field_ranges: Vec<(usize, usize)> = Vec::new();
        let mut off = 36usize;
        while off + 4 < b.len() {
            if b[off] != 0x5B || b[off + 1] != 0x81 || in_ranges(&skip, off) {
                off += 1;
                continue;
            }
            let pkg_at = off + 2;
            let Some((plen, mut pos)) = pkg_length(b, pkg_at) else {
                off += 1;
                continue;
            };
            if plen == 0 {
                off += 1;
                continue;
            }
            let Some(pkg_end) = pkg_at.checked_add(plen) else {
                off += 1;
                continue;
            };
            if pkg_end > b.len() || pos >= pkg_end {
                off += 1;
                continue;
            }
            let Some(region_nr) = parse_name_parts(b, pos) else {
                off += 1;
                continue;
            };
            if region_nr.is_null || region_nr.segs.is_empty() || region_nr.end >= pkg_end {
                off += 1;
                continue;
            }
            pos = region_nr.end;
            pos += 1; // FieldFlags
            if pos > pkg_end {
                off += 1;
                continue;
            }
            let scope = scope_at(scan, off);
            let Some(_) = combine_path(&scope, &region_nr) else {
                off += 1;
                continue;
            };
            let region_candidates = candidate_paths(&region_nr, &scope);
            let mut bit_off = 0usize;
            let mut pending: Vec<FieldDef> = Vec::new();
            let mut ok = true;
            while pos < pkg_end {
                let lead = b[pos];
                if lead == 0x00 {
                    pos += 1;
                    let Some((bits, next)) = pkg_length(b, pos) else {
                        ok = false;
                        break;
                    };
                    pos = next;
                    let Some(next_bit) = bit_off.checked_add(bits) else {
                        ok = false;
                        break;
                    };
                    bit_off = next_bit;
                } else if lead == 0x01 {
                    if pos + 3 > pkg_end {
                        ok = false;
                        break;
                    }
                    pos += 3;
                } else if lead == 0x02 {
                    pos += 1;
                    if pos >= pkg_end {
                        ok = false;
                        break;
                    }
                    if b[pos] == 0x11 {
                        let Some((clen, _)) = pkg_length(b, pos + 1) else {
                            ok = false;
                            break;
                        };
                        if clen == 0 {
                            ok = false;
                            break;
                        }
                        let Some(end) = (pos + 1).checked_add(clen) else {
                            ok = false;
                            break;
                        };
                        if end > pkg_end {
                            ok = false;
                            break;
                        }
                        pos = end;
                    } else if is_name_start(b[pos]) {
                        let Some(cn) = parse_name_parts(b, pos) else {
                            ok = false;
                            break;
                        };
                        if cn.end > pkg_end {
                            ok = false;
                            break;
                        }
                        pos = cn.end;
                    } else {
                        ok = false;
                        break;
                    }
                } else if lead == 0x03 {
                    if pos + 4 > pkg_end {
                        ok = false;
                        break;
                    }
                    pos += 4;
                } else if pos + 4 <= pkg_end && is_name_seg(&b[pos..pos + 4]) {
                    let fname = seg_string(&b[pos..pos + 4]);
                    pos += 4;
                    let Some((bits, next)) = pkg_length(b, pos) else {
                        ok = false;
                        break;
                    };
                    // Wide fields (>64 bits) are kept in the namespace so
                    // a reference fails with a clear width error, but they
                    // never reject the rest of the FieldList.
                    if bits == 0 || next > pkg_end {
                        ok = false;
                        break;
                    }
                    pos = next;
                    let mut path = scope.clone();
                    if path.len() + 1 > MAX_PATH_SEGS {
                        ok = false;
                        break;
                    }
                    path.push(fname);
                    pending.push(FieldDef {
                        path,
                        region_candidates: region_candidates.clone(),
                        bit_offset: bit_off,
                        bit_len: bits,
                    });
                    let Some(next_bit) = bit_off.checked_add(bits) else {
                        ok = false;
                        break;
                    };
                    bit_off = next_bit;
                } else {
                    ok = false;
                    break;
                }
            }
            if ok && pos == pkg_end {
                if fields.len() + pending.len() > MAX_FIELDS {
                    return Err(CrsError::Cap("fields"));
                }
                fields.extend(pending);
                field_ranges.push((off, pkg_end));
                off = pkg_end;
            } else {
                off += 1;
            }
        }
        merge_ranges(&mut field_ranges);

        // OperationRegions (0x5B 0x80).
        let mut region_ranges: Vec<(usize, usize)> = Vec::new();
        let mut off = 36usize;
        while off + 4 < b.len() {
            if b[off] != 0x5B
                || b[off + 1] != 0x80
                || in_ranges(&skip, off)
                || in_ranges(&field_ranges, off)
            {
                off += 1;
                continue;
            }
            let Some(nr) = parse_name_parts(b, off + 2) else {
                off += 1;
                continue;
            };
            if nr.is_null || nr.segs.is_empty() || nr.end + 2 >= b.len() {
                off += 1;
                continue;
            }
            let space = b[nr.end];
            let off_pos = nr.end + 1;
            let Some(off_end) = skip_term_arg(b, off_pos) else {
                off += 1;
                continue;
            };
            let len_pos = off_end;
            let Some(len_end) = skip_term_arg(b, len_pos) else {
                off += 1;
                continue;
            };
            let scope = scope_at(scan, off);
            if let Some(path) = combine_path(&scope, &nr) {
                if regions.len() >= MAX_REGIONS {
                    return Err(CrsError::Cap("regions"));
                }
                regions.push(RegionDef {
                    path,
                    space,
                    table: ti,
                    base: const_int_at(b, off_pos),
                    len: const_int_at(b, len_pos),
                    base_pos: off_pos,
                    len_pos,
                    scope_path: scope,
                });
                region_ranges.push((off, len_end));
                off = len_end;
                continue;
            }
            off += 1;
        }
        merge_ranges(&mut region_ranges);

        // Names: skip method bodies, externals, fields, regions and the
        // Name value expression itself (buffers/templates contain bytes
        // that look like NameOps).
        let mut name_skip = skip.clone();
        name_skip.extend(field_ranges.iter().copied());
        name_skip.extend(region_ranges.iter().copied());
        merge_ranges(&mut name_skip);
        let mut off = 36usize;
        while off + 5 < b.len() {
            if b[off] != 0x08 || in_ranges(&name_skip, off) {
                off += 1;
                continue;
            }
            let Some(nr) = parse_name_parts(b, off + 1) else {
                off += 1;
                continue;
            };
            if nr.is_null || nr.segs.is_empty() || nr.end >= b.len() {
                off += 1;
                continue;
            }
            let scope = scope_at(scan, off);
            if let Some(path) = combine_path(&scope, &nr) {
                if names.len() >= MAX_NAMES {
                    return Err(CrsError::Cap("names"));
                }
                names.push(NameDef {
                    path,
                    table: ti,
                    val_start: nr.end,
                });
            }
            let end = skip_term_arg(b, nr.end).unwrap_or(nr.end);
            off = end.max(nr.end).max(off + 1);
        }
    }

    let (kinds, duplicates) = Namespace::build_index(&methods, &names, &regions, &fields);
    Ok(Namespace {
        methods,
        names,
        regions,
        fields,
        kinds,
        duplicates,
    })
}

#[derive(Clone, Debug)]
enum RawTarget {
    Null,
    Local(usize),
    Arg(usize),
    Debug,
    Name(NameParts),
}

#[derive(Clone, Debug)]
enum BufTarget {
    Global(Vec<String>),
    Local(usize),
    FrameName(String),
}

#[derive(Clone, Debug)]
struct BufField {
    target: BufTarget,
    bit_offset: usize,
    bit_len: usize,
}

struct Frame {
    scope: Vec<String>,
    locals: [Value; 8],
    args: [Value; 7],
    created: BTreeMap<String, BufField>,
    /// Method-local `Name(...)` objects (NameOp appears inside some
    /// firmware control methods and lives until the invocation returns).
    local_names: BTreeMap<String, Value>,
}

impl Frame {
    fn new(scope: Vec<String>) -> Self {
        Self {
            scope,
            locals: core::array::from_fn(|_| Value::Int(0)),
            args: core::array::from_fn(|_| Value::Int(0)),
            created: BTreeMap::new(),
            local_names: BTreeMap::new(),
        }
    }
}

enum Flow {
    Normal,
    Return(Value),
    Break,
    Continue,
}

struct Eval<'a> {
    scans: Vec<TableScan>,
    ns: Namespace,
    globals: BTreeMap<Vec<String>, Value>,
    loading: Vec<Vec<String>>,
    /// Region paths currently resolving a non-literal base/length TermArg;
    /// prevents a cyclic `OperationRegion` field -> bound expression ->
    /// same-region field chain from recursing forever.
    region_loading: Vec<Vec<String>>,
    host: &'a mut dyn CrsHost,
    osys_override: Option<u64>,
    osys_override_used: bool,
    steps: usize,
    call_depth: usize,
}

fn bad(e: &'static str) -> CrsError {
    CrsError::Eval(e)
}

/// AML `Store(src, dst)` when `dst` is an existing Buffer: copy/convert
/// the source into the destination's fixed length (zero-padded/truncated).
/// Integer sources use little-endian byte order (48-bit `PAMS` -> 7-byte
/// PAMB in AMI/Insyde EROM helpers), matching ACPI buffer conversion.
fn store_into_buffer(mut dst: Vec<u8>, src: &Value) -> Result<Vec<u8>, CrsError> {
    let n = dst.len();
    let le;
    let bytes: &[u8] = match src {
        Value::Buf(b) => b,
        Value::Str(s) => s,
        Value::Int(v) => {
            le = v.to_le_bytes();
            &le
        }
        _ => return Err(bad("unsupported store to buffer")),
    };
    for (i, slot) in dst.iter_mut().enumerate() {
        *slot = bytes.get(i).copied().unwrap_or(0);
    }
    if dst.len() != n {
        return Err(bad("buffer length changed"));
    }
    Ok(dst)
}

fn string_to_int(s: &[u8]) -> u64 {
    let mut i = 0usize;
    while i < s.len() && matches!(s[i], b' ' | b'\t' | b'\r' | b'\n') {
        i += 1;
    }
    let mut hex = false;
    if i + 2 <= s.len() && s[i] == b'0' && matches!(s[i + 1], b'x' | b'X') {
        hex = true;
        i += 2;
    }
    let mut v = 0u64;
    while i < s.len() {
        let c = s[i];
        let d = match c {
            b'0'..=b'9' => Some((c - b'0') as u64),
            b'a'..=b'f' if hex => Some((c - b'a' + 10) as u64),
            b'A'..=b'F' if hex => Some((c - b'A' + 10) as u64),
            _ => None,
        };
        let Some(d) = d else { break };
        v = v.wrapping_mul(if hex { 16 } else { 10 }).wrapping_add(d);
        i += 1;
    }
    v
}

fn value_to_int(v: Value) -> Result<u64, CrsError> {
    match v {
        Value::Int(v) => Ok(v),
        Value::Str(s) => Ok(string_to_int(&s)),
        Value::Buf(b) => {
            let mut le = [0u8; 8];
            let n = b.len().min(8);
            le[..n].copy_from_slice(&b[..n]);
            Ok(u64::from_le_bytes(le))
        }
        Value::Ref(inner) => value_to_int(*inner),
        _ => Err(bad("tointeger operand unsupported")),
    }
}

fn value_to_hex_string(v: &Value) -> Result<Vec<u8>, CrsError> {
    match v {
        Value::Int(x) => Ok(format!("0x{:X}", x).into_bytes()),
        Value::Buf(b) => Ok(b.iter().map(|x| *x as char).collect::<String>().into_bytes()),
        Value::Str(s) => Ok(s.clone()),
        Value::Ref(inner) => value_to_hex_string(inner),
        _ => Err(bad("tohexstring operand unsupported")),
    }
}

fn value_to_buffer(v: Value) -> Result<Vec<u8>, CrsError> {
    match v {
        Value::Buf(b) => Ok(b),
        Value::Str(s) => Ok(s),
        Value::Int(x) => Ok(x.to_le_bytes().to_vec()),
        Value::Ref(inner) => value_to_buffer(*inner),
        _ => Err(bad("tobuffer operand unsupported")),
    }
}

/// Byte length of the descriptor prefix before the resource template
/// EndTag (0x79), or an error when the template is malformed/truncated.
fn resource_template_prefix_len(bytes: &[u8]) -> Result<usize, CrsError> {
    let mut i = 0usize;
    while i < bytes.len() {
        let tag = bytes[i];
        if tag == 0x79 {
            if i + 1 >= bytes.len() {
                return Err(bad("resource template EndTag truncated"));
            }
            return Ok(i);
        }
        if tag & 0x80 == 0 {
            let len = (tag & 0x07) as usize;
            i = i
                .checked_add(1 + len)
                .ok_or_else(|| bad("resource template length overflow"))?;
        } else {
            if i + 3 > bytes.len() {
                return Err(bad("resource template large item truncated"));
            }
            let len = u16::from_le_bytes([bytes[i + 1], bytes[i + 2]]) as usize;
            i = i
                .checked_add(3 + len)
                .ok_or_else(|| bad("resource template length overflow"))?;
        }
        if i > bytes.len() {
            return Err(bad("resource template item overruns buffer"));
        }
    }
    Err(bad("resource template missing EndTag"))
}

fn concat_resource_templates(a: &[u8], b: &[u8]) -> Result<Vec<u8>, CrsError> {
    let pa = resource_template_prefix_len(a)?;
    let pb = resource_template_prefix_len(b)?;
    let mut out = Vec::with_capacity(pa + pb + 2);
    out.extend_from_slice(&a[..pa]);
    out.extend_from_slice(&b[..pb]);
    out.push(0x79);
    let s = out.iter().fold(0u8, |acc, &x| acc.wrapping_add(x));
    out.push(s.wrapping_neg());
    Ok(out)
}

fn deref_value(v: Value) -> Result<Value, CrsError> {
    match v {
        Value::Ref(inner) => Ok(*inner),
        other => Ok(other),
    }
}

impl<'a> Eval<'a> {
    fn new(
        scans: Vec<TableScan>,
        ns: Namespace,
        host: &'a mut dyn CrsHost,
        osys_override: Option<u64>,
    ) -> Self {
        Self {
            scans,
            ns,
            globals: BTreeMap::new(),
            loading: Vec::new(),
            region_loading: Vec::new(),
            host,
            osys_override,
            osys_override_used: false,
            steps: 0,
            call_depth: 0,
        }
    }

    fn bump(&mut self) -> Result<(), CrsError> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            Err(CrsError::Cap("steps"))
        } else {
            Ok(())
        }
    }

    fn byte(&self, t: usize, pos: &mut usize, stop: usize) -> Result<u8, CrsError> {
        if *pos >= stop {
            return Err(bad("truncated"));
        }
        let b = *self.scans[t].buf.get(*pos).ok_or_else(|| bad("oob"))?;
        *pos += 1;
        Ok(b)
    }

    fn peek(&self, t: usize, pos: usize) -> Option<u8> {
        self.scans[t].buf.get(pos).copied()
    }

    fn u16_le(&self, t: usize, pos: &mut usize, stop: usize) -> Result<u16, CrsError> {
        if *pos + 2 > stop {
            return Err(bad("truncated u16"));
        }
        let b = &self.scans[t].buf;
        let v = u16::from_le_bytes(b[*pos..*pos + 2].try_into().map_err(|_| bad("u16"))?);
        *pos += 2;
        Ok(v)
    }

    fn u32_le(&self, t: usize, pos: &mut usize, stop: usize) -> Result<u32, CrsError> {
        if *pos + 4 > stop {
            return Err(bad("truncated u32"));
        }
        let b = &self.scans[t].buf;
        let v = u32::from_le_bytes(b[*pos..*pos + 4].try_into().map_err(|_| bad("u32"))?);
        *pos += 4;
        Ok(v)
    }

    fn u64_le(&self, t: usize, pos: &mut usize, stop: usize) -> Result<u64, CrsError> {
        if *pos + 8 > stop {
            return Err(bad("truncated u64"));
        }
        let b = &self.scans[t].buf;
        let v = u64::from_le_bytes(b[*pos..*pos + 8].try_into().map_err(|_| bad("u64"))?);
        *pos += 8;
        Ok(v)
    }

    /// Parse PkgLength at `at` (points at the lead length byte) and
    /// return (content_start, package_end). `end = at + length`.
    fn pkg(&self, t: usize, at: usize, parent_stop: usize) -> Result<(usize, usize), CrsError> {
        let b = &self.scans[t].buf;
        let (len, content) = pkg_length(b, at).ok_or_else(|| bad("bad pkglength"))?;
        if len == 0 {
            return Err(bad("empty pkglength"));
        }
        let end = at.checked_add(len).ok_or_else(|| bad("pkglength overflow"))?;
        if end > parent_stop || content > end {
            return Err(bad("pkglength overrun"));
        }
        Ok((content, end))
    }

    fn parse_name(&self, t: usize, pos: &mut usize, stop: usize) -> Result<NameParts, CrsError> {
        let nr = parse_name_parts(&self.scans[t].buf, *pos).ok_or_else(|| bad("bad namestring"))?;
        if nr.end > stop || nr.is_null || nr.segs.is_empty() {
            return Err(bad("bad namestring"));
        }
        *pos = nr.end;
        Ok(nr)
    }

    fn is_osys_field(&self, f: &FieldDef, reg: &RegionDef) -> bool {
        // Only the GNVS/SANV-style SystemMemory 16-bit OSYS field is
        // overlaid. An unrelated field named OSYS in another region (or
        // another address space/width) must read its real backing value.
        if f.path.last().map(|s| s.as_str()) != Some("OSYS") || f.bit_len != 16 {
            return false;
        }
        if reg.space != 0 {
            return false;
        }
        let Some(reg_name) = reg.path.last().map(String::as_str) else {
            return false;
        };
        if !matches!(reg_name, "GNVS" | "SANV") {
            return false;
        }
        !f.path.is_empty()
            && !reg.path.is_empty()
            && f.path[..f.path.len() - 1] == reg.path[..reg.path.len() - 1]
    }

    fn eval_region_term(
        &mut self,
        table: usize,
        scope: &[String],
        pos: usize,
    ) -> Result<u64, CrsError> {
        let stop = self.scans[table].buf.len();
        let mut frame = Frame::new(scope.to_vec());
        let mut p = pos;
        let v = self.eval_expr(table, &mut frame, &mut p, stop, 0)?;
        value_to_int(v)
    }

    fn resolve_region_bounds(&mut self, reg: &RegionDef) -> Result<(u64, u64), CrsError> {
        if let (Some(base), Some(len)) = (reg.base, reg.len) {
            return Ok((base, len));
        }
        if self.region_loading.iter().any(|p| p == &reg.path) {
            return Err(CrsError::Ctx(format!(
                "region bound cycle: {}",
                reg.path.join(".")
            )));
        }
        self.region_loading.push(reg.path.clone());
        let base = match reg.base {
            Some(v) => Ok(v),
            None => self
                .eval_region_term(reg.table, &reg.scope_path, reg.base_pos)
                .map_err(|e| {
                    CrsError::Ctx(format!(
                        "region base for {}: {:?}",
                        reg.path.join("."),
                        e
                    ))
                }),
        };
        let len = match reg.len {
            Some(v) => Ok(v),
            None => self
                .eval_region_term(reg.table, &reg.scope_path, reg.len_pos)
                .map_err(|e| {
                    CrsError::Ctx(format!(
                        "region length for {}: {:?}",
                        reg.path.join("."),
                        e
                    ))
                }),
        };
        self.region_loading.pop();
        Ok((base?, len?))
    }

    fn read_field(&mut self, f: &FieldDef) -> Result<Value, CrsError> {
        let reg = self
            .ns
            .find_region(&f.region_candidates)?
            .ok_or_else(|| bad("field region missing"))?;
        let (base, region_len) = self.resolve_region_bounds(&reg)?;
        if region_len == 0 {
            return Err(bad("region length zero"));
        }
        let region_end = base
            .checked_add(region_len)
            .ok_or_else(|| bad("region end overflow"))?;
        if f.bit_len == 0 {
            return Err(bad("field width zero"));
        }
        if f.bit_len > 64 {
            return Err(bad("field wider than 64 bits unsupported"));
        }
        let field_bit_end = f
            .bit_offset
            .checked_add(f.bit_len)
            .ok_or_else(|| bad("field bit offset overflow"))?;
        let region_bits = region_len
            .checked_mul(8)
            .ok_or_else(|| bad("region size overflow"))?;
        if (field_bit_end as u64) > region_bits {
            return Err(bad("field beyond declared region length"));
        }
        if self.is_osys_field(f, &reg) {
            if let Some(v) = self.osys_override {
                self.osys_override_used = true;
                return Ok(Value::Int(v));
            }
        }
        let byte_off = base
            .checked_add((f.bit_offset / 8) as u64)
            .ok_or_else(|| bad("field address overflow"))?;
        let shift = f.bit_offset % 8;
        let nbytes = (shift + f.bit_len + 7) / 8;
        if byte_off
            .checked_add(nbytes as u64)
            .map_or(true, |end| end > region_end)
        {
            return Err(bad("field beyond declared region length"));
        }
        let mut raw = vec![0u8; nbytes];
        match reg.space {
            0 => {
                self.host
                    .read_system_memory(byte_off, &mut raw)
                    .map_err(|_| CrsError::HostRead)?;
            }
            2 => {
                let (bus, dev, fun) = self.pci_bdf_for(&reg)?;
                if byte_off > u16::MAX as u64
                    || byte_off
                        .checked_add(nbytes as u64)
                        .map_or(true, |end| end > 0x100)
                {
                    return Err(bad("pci config offset out of range"));
                }
                self.host
                    .read_pci_config(bus, dev, fun, byte_off as u16, &mut raw)
                    .map_err(|_| CrsError::HostRead)?;
            }
            _ => return Err(bad("operation region space unsupported")),
        }
        let mut val = 0u64;
        for i in 0..f.bit_len {
            let idx = shift + i;
            if idx >= raw.len() * 8 {
                return Err(bad("field read out of range"));
            }
            let bit = (raw[idx / 8] >> (idx % 8)) & 1;
            val |= (bit as u64) << i;
        }
        Ok(Value::Int(val))
    }

    fn scope_is_root_bridge(&mut self, scope: &[String]) -> bool {
        let mut hid_path = scope.to_vec();
        hid_path.push("_HID".to_string());
        match self.eval_object_value(&hid_path) {
            Ok(Some(Value::Int(v))) => v == PNP0A03_EISA || v == PNP0A08_EISA,
            Ok(Some(Value::Str(s))) => s.as_slice() == b"PNP0A03" || s.as_slice() == b"PNP0A08",
            _ => false,
        }
    }

    fn root_bus_number(&mut self, root: &[String]) -> Result<u8, CrsError> {
        let mut bbn_path = root.to_vec();
        bbn_path.push("_BBN".to_string());
        let v = if self.ns.has_name(&bbn_path)? {
            self.get_name_value(&bbn_path)?
        } else if let Some(m) = self.ns.find_method(&bbn_path)? {
            if m.args != 0 {
                return Err(bad("_BBN method expects arguments"));
            }
            self.call_method(&m, Vec::new())?
        } else {
            return Ok(0);
        };
        match v {
            Value::Int(v) if v <= u8::MAX as u64 => Ok(v as u8),
            Value::Int(_) => Err(bad("_BBN out of range")),
            _ => Err(bad("_BBN is not an integer")),
        }
    }

    fn pci_bdf_for(&mut self, reg: &RegionDef) -> Result<(u8, u8, u8), CrsError> {
        // The ACPI PCI_Config OperationRegion is relative to its owning
        // device. Resolve _ADR (Name or zero-arg Method) in that scope;
        // only a legitimate root bridge without _ADR defaults to 00:00.0.
        // Descendants inherit the bus number from the nearest enclosing
        // root bridge's _BBN (absent = 0). Any evaluation error fails
        // closed instead of guessing bus/dev/fun.
        let owner_is_root = self.scope_is_root_bridge(&reg.scope_path);
        let mut adr_path = reg.scope_path.clone();
        adr_path.push("_ADR".to_string());
        let adr = if self.ns.has_name(&adr_path)? {
            match self.get_name_value(&adr_path)? {
                Value::Int(v) => v,
                _ => return Err(bad("_ADR name is not an integer")),
            }
        } else if let Some(m) = self.ns.find_method(&adr_path)? {
            if m.args != 0 {
                return Err(bad("_ADR method expects arguments"));
            }
            match self.call_method(&m, Vec::new())? {
                Value::Int(v) => v,
                _ => return Err(bad("_ADR method is not an integer")),
            }
        } else if owner_is_root {
            0
        } else {
            return Err(bad("PCI_Config region owner has no _ADR"));
        };
        if adr > u32::MAX as u64 {
            return Err(bad("_ADR out of range"));
        }
        let dev = (adr >> 16) & 0xFFFF;
        let fun = adr & 0xFFFF;
        if dev > 0xFF || fun > 0xFF {
            return Err(bad("_ADR device/function out of range"));
        }
        // A host bridge's own config space is 00:00.0; _BBN is the first
        // bus *behind* the bridge, so it must not shift the bridge itself.
        let bus = if owner_is_root {
            0
        } else {
            let mut root: Option<Vec<String>> = None;
            for len in (1..=reg.scope_path.len()).rev() {
                let prefix = &reg.scope_path[..len];
                if self.scope_is_root_bridge(prefix) {
                    root = Some(prefix.to_vec());
                    break;
                }
            }
            match root {
                Some(r) => self.root_bus_number(&r)?,
                None => return Err(bad("PCI_Config region has no root bridge ancestor")),
            }
        };
        Ok((bus, dev as u8, fun as u8))
    }

    fn resolve_existing_name_path(
        &self,
        nr: &NameParts,
        scope: &[String],
    ) -> Result<Vec<String>, CrsError> {
        for p in candidate_paths(nr, scope) {
            if self.ns.has_name(&p)? || self.ns.has_field(&p)? {
                return Ok(p);
            }
        }
        Err(bad("unresolved target name"))
    }

    fn content_byte_fallback(&self, t: usize, pos: usize, stop: usize) -> Result<u8, CrsError> {
        if pos >= stop {
            return Err(bad("truncated"));
        }
        self.scans[t].buf.get(pos).copied().ok_or_else(|| bad("oob"))
    }

    fn get_name_value(&mut self, path: &[String]) -> Result<Value, CrsError> {
        if let Some(v) = self.globals.get(path) {
            return Ok(v.clone());
        }
        if self.loading.iter().any(|p| p == path) {
            return Err(bad("name load cycle"));
        }
        let def = self
            .ns
            .find_name(path)?
            .ok_or_else(|| bad("name definition missing"))?;
        self.loading.push(path.to_vec());
        let scope: Vec<String> = path[..path.len().saturating_sub(1)].to_vec();
        let mut frame = Frame::new(scope);
        let mut pos = def.val_start;
        let stop = self.scans[def.table].buf.len();
        let res = self.eval_expr(def.table, &mut frame, &mut pos, stop, 0);
        self.loading.pop();
        let val = res.map_err(|e| CrsError::Ctx(format!("name {}: {:?}", path.join("."), e)))?;
        self.globals.insert(path.to_vec(), val.clone());
        Ok(val)
    }

    fn buf_field_read(&self, frame: &Frame, bf: &BufField) -> Result<Value, CrsError> {
        if bf.bit_len == 0 || bf.bit_len > 64 {
            return Err(bad("buffer field width"));
        }
        let buf = match &bf.target {
            BufTarget::Global(p) => match self.globals.get(p) {
                Some(Value::Buf(b)) => b,
                _ => return Err(bad("buffer field target is not a buffer")),
            },
            BufTarget::Local(i) => match &frame.locals[*i] {
                Value::Buf(b) => b,
                _ => return Err(bad("buffer field local is not a buffer")),
            },
            BufTarget::FrameName(n) => match frame.local_names.get(n) {
                Some(Value::Buf(b)) => b,
                _ => return Err(bad("buffer field local name is not a buffer")),
            },
        };
        let mut val = 0u64;
        for i in 0..bf.bit_len {
            let abs = bf.bit_offset.checked_add(i).ok_or_else(|| bad("bit overflow"))?;
            if abs >= buf.len() * 8 {
                return Err(bad("buffer field read out of range"));
            }
            let bit = (buf[abs / 8] >> (abs % 8)) & 1;
            val |= (bit as u64) << i;
        }
        Ok(Value::Int(val))
    }

    fn buf_field_write(
        &mut self,
        frame: &mut Frame,
        bf: &BufField,
        value: u64,
    ) -> Result<(), CrsError> {
        if bf.bit_len == 0 || bf.bit_len > 64 {
            return Err(bad("buffer field width"));
        }
        let target = bf.target.clone();
        let buf = match target {
            BufTarget::Global(p) => match self.globals.get_mut(&p) {
                Some(Value::Buf(b)) => b,
                _ => return Err(bad("buffer field target is not a buffer")),
            },
            BufTarget::Local(i) => match &mut frame.locals[i] {
                Value::Buf(b) => b,
                _ => return Err(bad("buffer field local is not a buffer")),
            },
            BufTarget::FrameName(n) => match frame.local_names.get_mut(&n) {
                Some(Value::Buf(b)) => b,
                _ => return Err(bad("buffer field local name is not a buffer")),
            },
        };
        for i in 0..bf.bit_len {
            let abs = bf.bit_offset.checked_add(i).ok_or_else(|| bad("bit overflow"))?;
            if abs >= buf.len() * 8 {
                return Err(bad("buffer field write out of range"));
            }
            let bit = ((value >> i) & 1) as u8;
            let byte = &mut buf[abs / 8];
            let mask = 1u8 << (abs % 8);
            if bit != 0 {
                *byte |= mask;
            } else {
                *byte &= !mask;
            }
        }
        Ok(())
    }

    fn assign(
        &mut self,
        frame: &mut Frame,
        target: RawTarget,
        value: Value,
    ) -> Result<(), CrsError> {
        match target {
            RawTarget::Null | RawTarget::Debug => Ok(()),
            RawTarget::Local(i) => {
                if i < 8 {
                    frame.locals[i] = value;
                    Ok(())
                } else {
                    Err(bad("local index"))
                }
            }
            RawTarget::Arg(i) => {
                if i < 7 {
                    frame.args[i] = value;
                    Ok(())
                } else {
                    Err(bad("arg index"))
                }
            }
            RawTarget::Name(nr) => {
                if !nr.root && nr.parents == 0 && nr.segs.len() == 1 {
                    let key = &nr.segs[0];
                    if let Some(bf) = frame.created.get(key).cloned() {
                        let v = value.as_int()?;
                        return self.buf_field_write(frame, &bf, v);
                    }
                    if frame.local_names.contains_key(key) {
                        frame.local_names.insert(key.clone(), value);
                        return Ok(());
                    }
                }
                let path = self.resolve_existing_name_path(&nr, &frame.scope)?;
                if self.ns.has_name(&path)? {
                    let existing = self.get_name_value(&path)?;
                    let updated = match existing {
                        Value::Buf(buf) => Value::Buf(store_into_buffer(buf, &value)?),
                        _ => value,
                    };
                    self.globals.insert(path, updated);
                    Ok(())
                } else {
                    // Host field writes are intentionally not supported
                    // (the evaluator is read-only); fail closed.
                    Err(bad("field write unsupported"))
                }
            }
        }
    }

    fn read_target_value(
        &mut self,
        frame: &Frame,
        target: &RawTarget,
    ) -> Result<Value, CrsError> {
        match target {
            RawTarget::Null | RawTarget::Debug => Ok(Value::Int(0)),
            RawTarget::Local(i) => {
                if *i < 8 {
                    Ok(frame.locals[*i].clone())
                } else {
                    Err(bad("local index"))
                }
            }
            RawTarget::Arg(i) => {
                if *i < 7 {
                    Ok(frame.args[*i].clone())
                } else {
                    Err(bad("arg index"))
                }
            }
            RawTarget::Name(nr) => {
                if !nr.root && nr.parents == 0 && nr.segs.len() == 1 {
                    if let Some(bf) = frame.created.get(&nr.segs[0]).cloned() {
                        return self.buf_field_read(frame, &bf);
                    }
                    if let Some(v) = frame.local_names.get(&nr.segs[0]) {
                        return Ok(v.clone());
                    }
                }
                let path = self.resolve_existing_name_path(nr, &frame.scope)?;
                if self.ns.has_name(&path)? {
                    self.get_name_value(&path)
                } else if self.ns.has_field(&path)? {
                    let f = self
                        .ns
                        .find_field(&path)?
                        .ok_or_else(|| bad("field missing"))?;
                    self.read_field(&f)
                } else {
                    Err(bad("unresolved target name"))
                }
            }
        }
    }

    fn eval_incdec(
        &mut self,
        t: usize,
        frame: &mut Frame,
        pos: &mut usize,
        stop: usize,
        delta: i64,
    ) -> Result<Value, CrsError> {
        let tgt = self.parse_target(t, pos, stop)?;
        let cur = self.read_target_value(frame, &tgt)?.as_int()?;
        let new = if delta < 0 {
            cur.wrapping_sub(1)
        } else {
            cur.wrapping_add(1)
        };
        self.assign(frame, tgt, Value::Int(new))?;
        Ok(Value::Int(new))
    }

    fn parse_target(
        &mut self,
        t: usize,
        pos: &mut usize,
        stop: usize,
    ) -> Result<RawTarget, CrsError> {
        let x = self.content_byte_fallback(t, *pos, stop)?;
        match x {
            0x00 => {
                *pos += 1;
                Ok(RawTarget::Null)
            }
            0x60..=0x67 => {
                *pos += 1;
                Ok(RawTarget::Local((x - 0x60) as usize))
            }
            0x68..=0x6E => {
                *pos += 1;
                Ok(RawTarget::Arg((x - 0x68) as usize))
            }
            0x5B if self.peek(t, *pos + 1) == Some(0x31) => {
                *pos += 2;
                Ok(RawTarget::Debug)
            }
            _ if is_name_start(x) => {
                let nr = self.parse_name(t, pos, stop)?;
                Ok(RawTarget::Name(nr))
            }
            _ => Err(bad("unsupported target")),
        }
    }

    fn call_method(&mut self, m: &MethodDef, args: Vec<Value>) -> Result<Value, CrsError> {
        if self.call_depth >= MAX_CALL_DEPTH {
            return Err(CrsError::Cap("call depth"));
        }
        if args.len() as u8 != m.args {
            return Err(bad("method arg count mismatch"));
        }
        self.call_depth += 1;
        // ACPI NamePath resolution inside a method body uses the method
        // node itself as the current scope: `^` pops one namespace level
        // from the method object (e.g. `\_SB.PC00._CRS` -> `^D180` resolves
        // to `\_SB.PC00.D180`, and `^^SIO1` inside UAR1._STA resolves to
        // `\_SB.PCI0.SBRG.SIO1` - verified against iasl output).
        let scope = m.path.clone();
        let mut frame = Frame::new(scope);
        for (i, v) in args.into_iter().enumerate() {
            if i < 7 {
                frame.args[i] = v;
            }
        }
        let mut pos = m.body_start;
        let res = self.exec_termlist(m.table, &mut frame, &mut pos, m.body_end, 0);
        self.call_depth -= 1;
        match res? {
            Flow::Return(v) => Ok(v),
            // Methods used as standalone statements (e.g. AMI/Insyde
            // `EROM ()` in `_CRS`) may end without Return; callers that
            // need a typed value still reject Int(0) at the use site.
            Flow::Normal => Ok(Value::Int(0)),
            Flow::Break | Flow::Continue => Err(bad("loop control outside while")),
        }
    }

    fn eval_name_ref(
        &mut self,
        t: usize,
        frame: &mut Frame,
        nr: &NameParts,
        pos: &mut usize,
        stop: usize,
        depth: usize,
    ) -> Result<Value, CrsError> {
        if depth > MAX_DEPTH {
            return Err(CrsError::Cap("depth"));
        }
        if !nr.root && nr.parents == 0 && nr.segs.len() == 1 {
            if let Some(bf) = frame.created.get(&nr.segs[0]).cloned() {
                return self.buf_field_read(frame, &bf);
            }
            if let Some(v) = frame.local_names.get(&nr.segs[0]) {
                return Ok(v.clone());
            }
        }
        for path in candidate_paths(nr, &frame.scope) {
            if let Some(m) = self.ns.find_method(&path)? {
                let argc = m.args as usize;
                let mut args = Vec::with_capacity(argc);
                for _ in 0..argc {
                    args.push(self.eval_expr(t, frame, pos, stop, depth + 1)?);
                }
                return self.call_method(&m, args);
            }
            if self.ns.has_name(&path)? {
                return self.get_name_value(&path);
            }
            if self.ns.has_field(&path)? {
                let f = self
                    .ns
                    .find_field(&path)?
                    .ok_or_else(|| bad("field missing"))?;
                return self.read_field(&f);
            }
        }
        Err(bad("unresolved name"))
    }

    fn parse_buffer_target(
        &mut self,
        t: usize,
        frame: &mut Frame,
        pos: &mut usize,
        stop: usize,
        depth: usize,
    ) -> Result<BufTarget, CrsError> {
        let x = self.content_byte_fallback(t, *pos, stop)?;
        if (0x60..=0x67).contains(&x) {
            let idx = (x - 0x60) as usize;
            *pos += 1;
            match &frame.locals[idx] {
                Value::Buf(_) => Ok(BufTarget::Local(idx)),
                _ => Err(bad("buffer source local is not a buffer")),
            }
        } else if is_name_start(x) {
            let nr = self.parse_name(t, pos, stop)?;
            if !nr.root && nr.parents == 0 && nr.segs.len() == 1 {
                let key = &nr.segs[0];
                if let Some(v) = frame.local_names.get(key) {
                    return match v {
                        Value::Buf(_) => Ok(BufTarget::FrameName(key.clone())),
                        _ => Err(bad("buffer source local name is not a buffer")),
                    };
                }
            }
            let mut path = None;
            for p in candidate_paths(&nr, &frame.scope) {
                if self.ns.has_name(&p)? {
                    path = Some(p);
                    break;
                }
            }
            let path = path.ok_or_else(|| bad("buffer source name missing"))?;
            match self.get_name_value(&path)? {
                Value::Buf(_) => Ok(BufTarget::Global(path)),
                _ => Err(bad("buffer source name is not a buffer")),
            }
        } else {
            // Temporary buffers (e.g. a function result) cannot be
            // mutated persistently; fail closed.
            let _ = self.eval_expr(t, frame, pos, stop, depth + 1)?;
            Err(bad("temporary buffer field unsupported"))
        }
    }

    fn eval_create_field(
        &mut self,
        t: usize,
        frame: &mut Frame,
        pos: &mut usize,
        stop: usize,
        depth: usize,
        kind: u8,
    ) -> Result<Value, CrsError> {
        let target = self.parse_buffer_target(t, frame, pos, stop, depth)?;
        let off_v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
        let off = off_v.as_int()? as usize;
        let nr = self.parse_name(t, pos, stop)?;
        if nr.segs.len() != 1 {
            return Err(bad("create field result name not simple"));
        }
        let (bit_offset, bit_len) = match kind {
            0x8D => (off, 1usize),        // CreateBitField: bit index
            0x8C => (off.saturating_mul(8), 8usize),
            0x8B => (off.saturating_mul(8), 16usize),
            0x8A => (off.saturating_mul(8), 32usize),
            0x8F => (off.saturating_mul(8), 64usize),
            _ => return Err(bad("bad create field kind")),
        };
        // Bounds check against the current buffer value.
        let buf_len = match &target {
            BufTarget::Global(p) => match self.globals.get(p) {
                Some(Value::Buf(b)) => b.len(),
                _ => return Err(bad("buffer target missing")),
            },
            BufTarget::Local(i) => match &frame.locals[*i] {
                Value::Buf(b) => b.len(),
                _ => return Err(bad("buffer local missing")),
            },
            BufTarget::FrameName(n) => match frame.local_names.get(n) {
                Some(Value::Buf(b)) => b.len(),
                _ => return Err(bad("buffer local name missing")),
            },
        };
        if bit_offset.checked_add(bit_len).map_or(true, |end| end > buf_len * 8) {
            return Err(bad("create field out of buffer bounds"));
        }
        frame.created.insert(
            nr.segs[0].clone(),
            BufField {
                target,
                bit_offset,
                bit_len,
            },
        );
        Ok(Value::Int(0))
    }

    fn eval_expr(
        &mut self,
        t: usize,
        frame: &mut Frame,
        pos: &mut usize,
        stop: usize,
        depth: usize,
    ) -> Result<Value, CrsError> {
        if depth > MAX_DEPTH {
            return Err(CrsError::Cap("depth"));
        }
        self.bump()?;
        let x = self.content_byte_fallback(t, *pos, stop)?;
        if is_name_start(x) {
            let nr = self.parse_name(t, pos, stop)?;
            return self.eval_name_ref(t, frame, &nr, pos, stop, depth + 1);
        }
        *pos += 1;
        match x {
            0x00 => Ok(Value::Int(0)),
            0x01 => Ok(Value::Int(1)),
            0xFF => {
                // Ones width follows the table's ACPI revision: 32-bit
                // integers for ACPI 1.0 tables, 64-bit for revision >= 2.
                let rev = self.scans[t].buf.get(8).copied().unwrap_or(2);
                Ok(Value::Int(if rev < 2 { 0xFFFF_FFFF } else { u64::MAX }))
            }
            0x0A => {
                let v = self.byte(t, pos, stop)? as u64;
                Ok(Value::Int(v))
            }
            0x0B => {
                let v = self.u16_le(t, pos, stop)? as u64;
                Ok(Value::Int(v))
            }
            0x0C => {
                let v = self.u32_le(t, pos, stop)? as u64;
                Ok(Value::Int(v))
            }
            0x0E => {
                let v = self.u64_le(t, pos, stop)?;
                Ok(Value::Int(v))
            }
            0x0D => {
                let mut s = Vec::new();
                loop {
                    let c = self.byte(t, pos, stop)?;
                    if c == 0 {
                        break;
                    }
                    s.push(c);
                }
                Ok(Value::Str(s))
            }
            0x60..=0x67 => Ok(frame.locals[(x - 0x60) as usize].clone()),
            0x68..=0x6E => Ok(frame.args[(x - 0x68) as usize].clone()),
            0x11 => {
                // BufferOp: 0x11 PkgLength BufferSize ByteList. The writer
                // may emit fewer ByteList bytes than BufferSize (`Buffer(7){}`
                // in AMI/Insyde EROM helpers): AML zero-fills the rest.
                let (content, end) = self.pkg(t, *pos, stop)?;
                *pos = content;
                let size_v = self.eval_expr(t, frame, pos, end, depth + 1)?;
                let size_u = size_v.as_int()?;
                if size_u > MAX_BUFFER_BYTES as u64 {
                    return Err(CrsError::Cap("buffer"));
                }
                let size = size_u as usize;
                let data_start = *pos;
                if data_start > end {
                    return Err(bad("buffer size overrun"));
                }
                let copy = (end - data_start).min(size);
                let mut bytes = vec![0u8; size];
                bytes[..copy]
                    .copy_from_slice(&self.scans[t].buf[data_start..data_start + copy]);
                *pos = end;
                Ok(Value::Buf(bytes))
            }
            0x12 => {
                // PackageOp: PkgLength NumElements PackageElementList
                let (content, end) = self.pkg(t, *pos, stop)?;
                *pos = content;
                let _num = self.byte(t, pos, end)?;
                let mut elems = Vec::new();
                while *pos < end {
                    if elems.len() >= MAX_PACKAGE_ELEMS {
                        return Err(CrsError::Cap("package"));
                    }
                    let before = *pos;
                    let v = self.eval_expr(t, frame, pos, end, depth + 1)?;
                    if *pos <= before {
                        return Err(bad("package element no progress"));
                    }
                    elems.push(v);
                }
                Ok(Value::Package(elems))
            }
            0x13 => {
                // VarPackageOp: PkgLength NumElements(expr) PackageElementList
                let (content, end) = self.pkg(t, *pos, stop)?;
                *pos = content;
                let count_v = self.eval_expr(t, frame, pos, end, depth + 1)?;
                if count_v.as_int()? > MAX_PACKAGE_ELEMS as u64 {
                    return Err(CrsError::Cap("package"));
                }
                let mut elems = Vec::new();
                while *pos < end {
                    if elems.len() >= MAX_PACKAGE_ELEMS {
                        return Err(CrsError::Cap("package"));
                    }
                    let before = *pos;
                    let v = self.eval_expr(t, frame, pos, end, depth + 1)?;
                    if *pos <= before {
                        return Err(bad("package element no progress"));
                    }
                    elems.push(v);
                }
                Ok(Value::Package(elems))
            }
            0x70 => {
                let src = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let tgt = self.parse_target(t, pos, stop)?;
                self.assign(frame, tgt, src.clone())?;
                Ok(src)
            }
            0x73 => {
                // Concatenate(Data1, Data2, Target); strings concatenate
                // as strings, buffers (or mixed) as buffers.
                let a = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let b = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let r = match (a, b) {
                    (Value::Str(mut x), Value::Str(y)) => {
                        x.extend_from_slice(&y);
                        Value::Str(x)
                    }
                    (Value::Buf(mut x), Value::Buf(y)) => {
                        x.extend_from_slice(&y);
                        Value::Buf(x)
                    }
                    (Value::Buf(mut x), Value::Str(y)) => {
                        x.extend_from_slice(&y);
                        Value::Buf(x)
                    }
                    (Value::Str(mut x), Value::Buf(y)) => {
                        x.extend_from_slice(&y);
                        Value::Buf(x)
                    }
                    (Value::Buf(mut x), Value::Int(v)) => {
                        x.extend_from_slice(&v.to_le_bytes());
                        Value::Buf(x)
                    }
                    (Value::Int(v), Value::Buf(y)) => {
                        let mut x = v.to_le_bytes().to_vec();
                        x.extend_from_slice(&y);
                        Value::Buf(x)
                    }
                    (Value::Str(mut x), Value::Int(v)) => {
                        if x.is_empty() {
                            Value::Str(v.to_string().into_bytes())
                        } else {
                            x.extend_from_slice(v.to_string().as_bytes());
                            Value::Str(x)
                        }
                    }
                    (Value::Int(v), Value::Str(y)) => {
                        let mut x = v.to_string().into_bytes();
                        x.extend_from_slice(&y);
                        Value::Str(x)
                    }
                    (Value::Int(a), Value::Int(b)) => {
                        let mut x = a.to_le_bytes().to_vec();
                        x.extend_from_slice(&b.to_le_bytes());
                        Value::Buf(x)
                    }
                    _ => return Err(bad("concatenate operand unsupported")),
                };
                let tgt = self.parse_target(t, pos, stop)?;
                self.assign(frame, tgt, r.clone())?;
                Ok(r)
            }
            0x84 => {
                // ConcatenateResTemplate(Source1, Source2, Target): strip
                // each template's EndTag, concatenate descriptors, append a
                // fresh EndTag with the two's-complement checksum (ACPI
                // 6.4 §6.4.2.9 / §19.6.14).
                let a = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let b = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let ab = value_to_buffer(a)?;
                let bb = value_to_buffer(b)?;
                let r = concat_resource_templates(&ab, &bb)?;
                let tgt = self.parse_target(t, pos, stop)?;
                self.assign(frame, tgt, Value::Buf(r.clone()))?;
                Ok(Value::Buf(r))
            }
            0x72 | 0x74 | 0x77 | 0x79 | 0x7A | 0x7B | 0x7C | 0x7D | 0x7E | 0x7F | 0x85 => {
                let a = self.eval_expr(t, frame, pos, stop, depth + 1)?.as_int()?;
                let b = self.eval_expr(t, frame, pos, stop, depth + 1)?.as_int()?;
                let r = match x {
                    0x72 => a.wrapping_add(b),
                    0x74 => a.wrapping_sub(b),
                    0x77 => a.wrapping_mul(b),
                    0x79 => {
                        if b >= 64 {
                            0
                        } else {
                            a.wrapping_shl(b as u32)
                        }
                    }
                    0x7A => {
                        if b >= 64 {
                            0
                        } else {
                            a.wrapping_shr(b as u32)
                        }
                    }
                    0x7B => a & b,
                    0x7C => !(a & b),
                    0x7D => a | b,
                    0x7E => !(a | b),
                    0x7F => a ^ b,
                    0x85 => {
                        if b == 0 {
                            0
                        } else {
                            a % b
                        }
                    }
                    _ => unreachable!(),
                };
                let tgt = self.parse_target(t, pos, stop)?;
                self.assign(frame, tgt, Value::Int(r))?;
                Ok(Value::Int(r))
            }
            0x80 => {
                let a = self.eval_expr(t, frame, pos, stop, depth + 1)?.as_int()?;
                let r = !a;
                let tgt = self.parse_target(t, pos, stop)?;
                self.assign(frame, tgt, Value::Int(r))?;
                Ok(Value::Int(r))
            }
            0x90 | 0x91 | 0x93 | 0x94 | 0x95 => {
                let a = self.eval_expr(t, frame, pos, stop, depth + 1)?.as_int()?;
                let b = self.eval_expr(t, frame, pos, stop, depth + 1)?.as_int()?;
                let r = match x {
                    0x90 => (a != 0 && b != 0) as u64,
                    0x91 => (a != 0 || b != 0) as u64,
                    0x93 => (a == b) as u64,
                    0x94 => (a > b) as u64,
                    0x95 => (a < b) as u64,
                    _ => unreachable!(),
                };
                Ok(Value::Int(r))
            }
            0x92 => {
                let a = self.eval_expr(t, frame, pos, stop, depth + 1)?.as_int()?;
                Ok(Value::Int((a == 0) as u64))
            }
            0x75 => self.eval_incdec(t, frame, pos, stop, 1),
            0x76 => self.eval_incdec(t, frame, pos, stop, -1),
            0x78 => {
                // Divide(Dividend, Divisor, Remainder, Quotient)
                let a = self.eval_expr(t, frame, pos, stop, depth + 1)?.as_int()?;
                let b = self.eval_expr(t, frame, pos, stop, depth + 1)?.as_int()?;
                if b == 0 {
                    return Err(bad("divide by zero"));
                }
                let rem_tgt = self.parse_target(t, pos, stop)?;
                let quo_tgt = self.parse_target(t, pos, stop)?;
                let rem = a % b;
                let quo = a / b;
                self.assign(frame, rem_tgt, Value::Int(rem))?;
                self.assign(frame, quo_tgt, Value::Int(quo))?;
                Ok(Value::Int(quo))
            }
            0x83 => {
                // DerefOf(Reference) / DerefOf(Value)
                let v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                deref_value(v)
            }
            0x86 => {
                // Notify(Target, Value): side-effect-only statement; parse
                // and ignore in read-only _CRS evaluation.
                let _tgt = self.parse_target(t, pos, stop)?;
                let _v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                Ok(Value::Int(0))
            }
            0x87 => {
                // SizeOf(Buffer|Package|String)
                let v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let n = match deref_value(v)? {
                    Value::Buf(b) => b.len(),
                    Value::Str(s) => s.len(),
                    Value::Package(p) => p.len(),
                    Value::Int(_) => 0,
                    Value::Ref(_) => return Err(bad("sizeof unresolved reference")),
                };
                Ok(Value::Int(n as u64))
            }
            0x88 => {
                // Index(BuffPkgStr, Index, Target) -> Reference for DerefOf
                let src = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let idx_v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let idx = usize::try_from(idx_v.as_int()?).map_err(|_| bad("index overflow"))?;
                let src = deref_value(src)?;
                let elem = match src {
                    Value::Buf(b) => {
                        let byte = *b.get(idx).ok_or_else(|| bad("index out of range"))?;
                        Value::Int(byte as u64)
                    }
                    Value::Str(s) => {
                        let byte = *s.get(idx).ok_or_else(|| bad("index out of range"))?;
                        Value::Int(byte as u64)
                    }
                    Value::Package(p) => p
                        .get(idx)
                        .cloned()
                        .ok_or_else(|| bad("index out of range"))?,
                    _ => return Err(bad("index source unsupported")),
                };
                let tgt = self.parse_target(t, pos, stop)?;
                let r = Value::Ref(Box::new(elem));
                self.assign(frame, tgt, r.clone())?;
                Ok(r)
            }
            0x8E => {
                // ObjectType: report the ACPI type code the methods test.
                let v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let ty = match deref_value(v)? {
                    Value::Int(_) => 1u64,
                    Value::Str(_) => 2,
                    Value::Buf(_) => 3,
                    Value::Package(_) => 4,
                    Value::Ref(_) => 14,
                };
                Ok(Value::Int(ty))
            }
            0x96 => {
                // ToBuffer(Source, Target)
                let v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let b = value_to_buffer(v)?;
                let tgt = self.parse_target(t, pos, stop)?;
                self.assign(frame, tgt, Value::Buf(b.clone()))?;
                Ok(Value::Buf(b))
            }
            0x97 => {
                // ToDecimalString(Source, Target)
                let v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let i = value_to_int(v)?;
                let s = i.to_string().into_bytes();
                let tgt = self.parse_target(t, pos, stop)?;
                self.assign(frame, tgt, Value::Str(s.clone()))?;
                Ok(Value::Str(s))
            }
            0x98 => {
                // ToHexString(Source, Target)
                let v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let s = value_to_hex_string(&v)?;
                let tgt = self.parse_target(t, pos, stop)?;
                self.assign(frame, tgt, Value::Str(s.clone()))?;
                Ok(Value::Str(s))
            }
            0x99 => {
                // ToInteger(Source, Target)
                let v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let i = value_to_int(v)?;
                let tgt = self.parse_target(t, pos, stop)?;
                self.assign(frame, tgt, Value::Int(i))?;
                Ok(Value::Int(i))
            }
            0x9C => {
                // ToString(Source, Length, Target)
                let v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let len_v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let len = usize::try_from(len_v.as_int()?).unwrap_or(usize::MAX);
                let mut bytes = match deref_value(v)? {
                    Value::Buf(b) => b,
                    Value::Str(s) => s,
                    Value::Int(i) => i.to_string().into_bytes(),
                    _ => return Err(bad("tostring operand unsupported")),
                };
                if len != usize::MAX {
                    bytes.truncate(len);
                }
                let tgt = self.parse_target(t, pos, stop)?;
                self.assign(frame, tgt, Value::Str(bytes.clone()))?;
                Ok(Value::Str(bytes))
            }
            0x9E => {
                // Mid(Source, Index, Length, Target)
                let v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let idx_v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let len_v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                let idx = usize::try_from(idx_v.as_int()?).unwrap_or(usize::MAX);
                let len = usize::try_from(len_v.as_int()?).unwrap_or(usize::MAX);
                let slice = |bytes: &[u8]| -> Vec<u8> {
                    if idx >= bytes.len() || len == 0 {
                        Vec::new()
                    } else {
                        let end = idx.saturating_add(len).min(bytes.len());
                        bytes[idx..end].to_vec()
                    }
                };
                let out = match deref_value(v)? {
                    Value::Buf(b) => Value::Buf(slice(&b)),
                    Value::Str(s) => Value::Str(slice(&s)),
                    _ => return Err(bad("mid operand unsupported")),
                };
                let tgt = self.parse_target(t, pos, stop)?;
                self.assign(frame, tgt, out.clone())?;
                Ok(out)
            }
            0x8A | 0x8B | 0x8C | 0x8D | 0x8F => {
                self.eval_create_field(t, frame, pos, stop, depth, x)
            }
            0x5B => {
                let sub = self.byte(t, pos, stop)?;
                match sub {
                    0x12 => {
                        // CondRefOf(SuperName, Target): returns Ones when
                        // the object exists (optional NetBSD/AMI _OSC
                        // probes use it before calling _SEG/_BBN helpers).
                        let tgt = self.parse_target(t, pos, stop)?;
                        let exists = match &tgt {
                            RawTarget::Null => false,
                            RawTarget::Debug | RawTarget::Local(_) | RawTarget::Arg(_) => true,
                            RawTarget::Name(nr) => {
                                let mut found = false;
                                for p in candidate_paths(nr, &frame.scope) {
                                    if self.ns.has_name(&p)?
                                        || self.ns.find_method(&p)?.is_some()
                                        || self.ns.has_field(&p)?
                                    {
                                        found = true;
                                        break;
                                    }
                                }
                                found
                            }
                        };
                        let dst = self.parse_target(t, pos, stop)?;
                        let rev = self.scans[t].buf.get(8).copied().unwrap_or(2);
                        let r = if exists {
                            if rev < 2 { 0xFFFF_FFFF } else { u64::MAX }
                        } else {
                            0
                        };
                        if !matches!(dst, RawTarget::Null | RawTarget::Debug) {
                            self.assign(frame, dst, Value::Int(r))?;
                        }
                        Ok(Value::Int(r))
                    }
                    0x21 | 0x22 => {
                        // Stall/Sleep: read-only evaluation treats them as
                        // parse-and-ignore statements.
                        let _ = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                        Ok(Value::Int(0))
                    }
                    0x23 => {
                        // Acquire(Mutex, Timeout)
                        let _ = self.parse_target(t, pos, stop)?;
                        let _ = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                        Ok(Value::Int(0))
                    }
                    0x27 => {
                        // Release(Mutex)
                        let _ = self.parse_target(t, pos, stop)?;
                        Ok(Value::Int(0))
                    }
                    0x30 => Ok(Value::Int(2)), // Revision
                    0x31 => Ok(Value::Int(0)), // Debug object value
                    0x33 => Ok(Value::Int(0)), // Timer (not used for geometry)
                    _ => Err(CrsError::Opcode(sub, *pos - 1)),
                }
            }
            _ => Err(CrsError::Opcode(x, *pos - 1)),
        }
    }

    fn exec_termlist(
        &mut self,
        t: usize,
        frame: &mut Frame,
        pos: &mut usize,
        stop: usize,
        depth: usize,
    ) -> Result<Flow, CrsError> {
        if depth > MAX_DEPTH {
            return Err(CrsError::Cap("depth"));
        }
        while *pos < stop {
            let before = *pos;
            self.bump()?;
            let x = self.content_byte_fallback(t, *pos, stop)?;
            match x {
                0xA0 => {
                    // If(Predicate, TermList) [Else(TermList)]
                    *pos += 1;
                    let (content, pstop) = self.pkg(t, *pos, stop)?;
                    *pos = content;
                    let cond_v = self.eval_expr(t, frame, pos, pstop, depth + 1)?;
                    let cond = cond_v.as_int()? != 0;
                    let term_start = *pos;
                    if cond {
                        let mut bp = term_start;
                        match self.exec_termlist(t, frame, &mut bp, pstop, depth + 1)? {
                            Flow::Normal => {
                                if bp != pstop {
                                    return Err(bad("if body leftover"));
                                }
                            }
                            other => return Ok(other),
                        }
                    }
                    *pos = pstop;
                    if *pos < stop && self.peek(t, *pos) == Some(0xA1) {
                        *pos += 1;
                        let (ec, estop) = self.pkg(t, *pos, stop)?;
                        let mut ep = ec;
                        if !cond {
                            match self.exec_termlist(t, frame, &mut ep, estop, depth + 1)? {
                                Flow::Normal => {
                                    if ep != estop {
                                        return Err(bad("else body leftover"));
                                    }
                                }
                                other => return Ok(other),
                            }
                        }
                        *pos = estop;
                    }
                }
                0xA1 => return Err(bad("unexpected else")),
                0xA2 => {
                    // While(Predicate, TermList): re-evaluate the predicate
                    // each iteration; step/loop caps bound firmware loops.
                    *pos += 1;
                    let (content, pstop) = self.pkg(t, *pos, stop)?;
                    let mut pp = content;
                    let cond_v = self.eval_expr(t, frame, &mut pp, pstop, depth + 1)?;
                    let term_start = pp;
                    let mut cond = cond_v.as_int()? != 0;
                    while cond {
                        self.bump()?;
                        let mut bp = term_start;
                        match self.exec_termlist(t, frame, &mut bp, pstop, depth + 1)? {
                            Flow::Return(v) => return Ok(Flow::Return(v)),
                            Flow::Break => break,
                            Flow::Continue => {}
                            Flow::Normal => {
                                if bp != pstop {
                                    return Err(bad("while body leftover"));
                                }
                            }
                        }
                        let mut np = content;
                        let cv = self.eval_expr(t, frame, &mut np, pstop, depth + 1)?;
                        if np != term_start {
                            return Err(bad("while predicate shape"));
                        }
                        cond = cv.as_int()? != 0;
                    }
                    *pos = pstop;
                }
                0xA4 => {
                    *pos += 1;
                    let v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                    return Ok(Flow::Return(v));
                }
                0xA5 => {
                    *pos += 1;
                    return Ok(Flow::Break);
                }
                0x9F => {
                    *pos += 1;
                    return Ok(Flow::Continue);
                }
                0xA3 => {
                    *pos += 1;
                }
                0x86 => {
                    *pos += 1;
                    let _tgt = self.parse_target(t, pos, stop)?;
                    let _v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                }
                0x08 => {
                    // Method-local Name(SimpleName, TermArg)
                    *pos += 1;
                    let nr = self.parse_name(t, pos, stop)?;
                    if nr.root || nr.parents > 0 || nr.segs.len() != 1 {
                        return Err(bad("local Name not simple"));
                    }
                    let v = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                    frame.local_names.insert(nr.segs[0].clone(), v);
                }
                _ => {
                    let _ = self.eval_expr(t, frame, pos, stop, depth + 1)?;
                }
            }
            if *pos <= before {
                return Err(bad("term no progress"));
            }
        }
        Ok(Flow::Normal)
    }

    fn hid_value_is_root(&self, def: &NameDef) -> bool {
        let b = &self.scans[def.table].buf;
        let pos = def.val_start;
        match b.get(pos) {
            Some(0x0C) => {
                let Some(v) = b
                    .get(pos + 1..pos + 5)
                    .and_then(|s| s.try_into().ok())
                    .map(u32::from_le_bytes)
                else {
                    return false;
                };
                (v as u64) == PNP0A03_EISA || (v as u64) == PNP0A08_EISA
            }
            Some(0x0B) => {
                let Some(v) = b
                    .get(pos + 1..pos + 3)
                    .and_then(|s| s.try_into().ok())
                    .map(u16::from_le_bytes)
                else {
                    return false;
                };
                (v as u64) == PNP0A03_EISA || (v as u64) == PNP0A08_EISA
            }
            Some(0x0D) => {
                let start = pos + 1;
                let mut end = start;
                loop {
                    match b.get(end) {
                        Some(0) => break,
                        Some(_) => end += 1,
                        None => return false,
                    }
                }
                match b.get(start..end) {
                    Some(s) => s == b"PNP0A03" || s == b"PNP0A08",
                    None => false,
                }
            }
            _ => false,
        }
    }

    fn eval_object_value(&mut self, path: &[String]) -> Result<Option<Value>, CrsError> {
        if let Some(m) = self.ns.find_method(path)? {
            if m.args != 0 {
                return Err(bad("object method expects arguments"));
            }
            return Ok(Some(self.call_method(&m, Vec::new())?));
        }
        if self.ns.has_name(path)? {
            return Ok(Some(self.get_name_value(path)?));
        }
        Ok(None)
    }

    fn hid_name_matches(&self, def: &NameDef) -> Option<Vec<String>> {
        if def.path.last().map(|s| s.as_str()) != Some("_HID") || def.path.len() < 2 {
            return None;
        }
        if !self.hid_value_is_root(def) {
            return None;
        }
        Some(def.path[..def.path.len() - 1].to_vec())
    }

    fn reset_for_root(&mut self) {
        self.globals.clear();
        self.loading.clear();
        self.osys_override_used = false;
    }

    /// Evaluate the optional `_SEG` object under a root bridge (ACPI 6.4
    /// 6.5.6: Name or Method returning an integer; absent = segment 0).
    fn root_segment(&mut self, root: &[String]) -> Result<Option<u64>, CrsError> {
        let mut path = root.to_vec();
        path.push("_SEG".to_string());
        if let Some(m) = self.ns.find_method(&path)? {
            if m.args != 0 {
                return Err(bad("_SEG method expects arguments"));
            }
            return match self.call_method(&m, Vec::new())? {
                Value::Int(v) => Ok(Some(v)),
                _ => Err(bad("_SEG method is not an integer")),
            };
        }
        if self.ns.has_name(&path)? {
            return match self.get_name_value(&path)? {
                Value::Int(v) => Ok(Some(v)),
                _ => Err(bad("_SEG name is not an integer")),
            };
        }
        Ok(None)
    }

    /// `_STA` presence/enable filter for root-bridge candidates. Large
    /// server DSDTs enumerate hundreds of PNP0A08 aliases that are disabled
    /// at runtime; skipping absent/disabled ones avoids false ambiguity.
    /// Missing _STA or an unsupported evaluation fails open (the _CRS bus
    /// range/segment check still filters roots deterministically).
    fn root_present(&mut self, root: &[String]) -> bool {
        let mut path = root.to_vec();
        path.push("_STA".to_string());
        match self.eval_object_value(&path) {
            Ok(Some(Value::Int(v))) => (v & 0x03) == 0x03,
            Ok(Some(_)) => true,
            Ok(None) => true,
            Err(_) => true,
        }
    }

    fn evaluate_for_root(&mut self, root: &[String], bus: u8) -> Result<CrsEval, CrsError> {
        let mut crs_path = root.to_vec();
        crs_path.push("_CRS".to_string());
        let mut method = false;
        let raw_bytes: Vec<u8>;
        if let Some(m) = self.ns.find_method(&crs_path)? {
            method = true;
            let args = Vec::new();
            let v = self.call_method(&m, args)?;
            match v {
                Value::Buf(b) => raw_bytes = b,
                _ => return Err(bad("_CRS method did not return a buffer")),
            }
        } else if self.ns.has_name(&crs_path)? {
            match self.get_name_value(&crs_path)? {
                Value::Buf(b) => raw_bytes = b,
                _ => return Err(bad("_CRS name is not a buffer")),
            }
        } else {
            return Err(CrsError::NoCrs);
        }
        let parsed = parse_template_checked(&raw_bytes);
        let resources = parsed.resources;
        if resources.is_empty() {
            return Err(bad("_CRS template empty"));
        }
        // A root bridge whose bus range descriptor exists must cover the
        // target bus, otherwise this root is not ours. Overflowing
        // base+len is rejected (checked, not wrapped/saturated).
        let has_bus = resources.iter().any(|r| r.is_bus());
        if has_bus {
            let bus64 = bus as u64;
            let covers = resources.iter().any(|r| {
                r.is_bus()
                    && r.len > 0
                    && r.base
                        .checked_add(r.len - 1)
                        .is_some_and(|end| r.base <= bus64 && bus64 <= end)
            });
            if !covers {
                return Err(bad("root bridge bus range does not cover target"));
            }
        }
        Ok(CrsEval {
            root_path: root.to_vec(),
            method,
            resources,
            template_clean: parsed.clean,
            osys_override: self.osys_override,
            osys_override_used: self.osys_override_used,
            steps: self.steps,
        })
    }
}

/// Q70: whole-table ACPI checksum validity for a DSDT/SSDT set. Kept
/// tables with a bad checksum are still evaluated, but platform.rs logs the
/// status and forces Confidence::Low (never an automatic Stage B ceiling).
#[cfg(test)]
pub fn tables_checksum_ok(tables: &[&[u8]]) -> bool {
    tables.iter().all(|t| {
        t.len() >= 36 && t.iter().fold(0u8, |a, &b| a.wrapping_add(b)) == 0
    })
}

/// Evaluate the ACPI root-bridge `_CRS` across a supplied table list
/// (DSDT + SSDTs). Read-only: host callbacks are read only.
#[cfg(test)]
pub fn evaluate_root_crs(
    tables: &[&[u8]],
    bus: u8,
    host: &mut dyn CrsHost,
    osys_override: Option<u64>,
) -> Result<CrsEval, CrsError> {
    evaluate_root_crs_seg(tables, 0, bus, host, osys_override)
}

/// Segment-aware variant: selects the PCI root bridge(s) whose `_SEG`
/// (default 0 when absent, ACPI 6.4 6.5.6) matches `seg`. Multiple PCI
/// segments may legally reuse the same bus numbers; without this filter
/// independent segments' roots look like an ambiguous duplicate root.
pub fn evaluate_root_crs_seg(
    tables: &[&[u8]],
    seg: u16,
    bus: u8,
    host: &mut dyn CrsHost,
    osys_override: Option<u64>,
) -> Result<CrsEval, CrsError> {
    if tables.is_empty() || tables.len() > MAX_TABLES {
        return Err(if tables.is_empty() {
            CrsError::NoTables
        } else {
            CrsError::Cap("tables")
        });
    }
    let mut scans = Vec::new();
    for t in tables {
        if t.len() < 36 || t.len() > MAX_TABLE {
            return Err(CrsError::Table("table length out of range"));
        }
        let scan = TableScan::new(t.to_vec()).map_err(|_| CrsError::Table("TableScan failed"))?;
        scans.push(scan);
    }
    let ns = scan_namespace(&scans)?;
    if ns.methods.len() >= MAX_METHODS {
        return Err(CrsError::Cap("methods"));
    }
    let mut eval = Eval::new(scans, ns, host, osys_override);
    let mut roots: Vec<Vec<String>> = {
        let mut out = Vec::new();
        for def in eval.ns.names.iter() {
            if let Some(p) = eval.hid_name_matches(def) {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        out
    };
    // ACPI 6.4 6.1.5 allows _HID to be an object that evaluates to the
    // EISA/ACPI ID (Method or Name). Name(_HID,...) candidates were
    // collected above directly from table bytes; evaluate zero-arg
    // Method(_HID) candidates too so a root bridge using Method(_HID)
    // is not rejected as "no root bridge".
    let hid_method_roots: Vec<Vec<String>> = {
        let mut out = Vec::new();
        for m in eval.ns.methods.iter() {
            if m.path.last().map(|s| s.as_str()) != Some("_HID")
                || m.path.len() < 2
                || m.args != 0
            {
                continue;
            }
            let root = m.path[..m.path.len() - 1].to_vec();
            if roots.contains(&root) || out.contains(&root) {
                continue;
            }
            out.push(root);
        }
        out
    };
    for root in hid_method_roots {
        eval.reset_for_root();
        let mut path = root.clone();
        path.push("_HID".to_string());
        let is_root = match eval.eval_object_value(&path) {
            Ok(Some(Value::Int(v))) => v == PNP0A03_EISA || v == PNP0A08_EISA,
            Ok(Some(Value::Str(s))) => s.as_slice() == b"PNP0A03" || s.as_slice() == b"PNP0A08",
            _ => false,
        };
        if is_root && !roots.contains(&root) {
            roots.push(root);
        }
    }
    if roots.is_empty() {
        return Err(CrsError::NoRootBridge);
    }
    let mut first_non_bus_err: Option<CrsError> = None;
    let mut last_bus_err: Option<CrsError> = None;
    let mut last_err: Option<CrsError> = None;
    let mut successes: Vec<CrsEval> = Vec::new();
    for root in roots {
        // Each root candidate starts with an empty evaluation cache so a
        // failed candidate cannot leak globals/OSYS state into the next.
        eval.reset_for_root();
        if !eval.root_present(&root) {
            continue;
        }
        eval.reset_for_root();
        let root_seg = match eval.root_segment(&root) {
            Ok(v) => v.unwrap_or(0) & 0xFFFF,
            Err(e) => {
                let wrapped = CrsError::Ctx(format!("root {}: {}", root.join("."), e));
                if first_non_bus_err.is_none() {
                    first_non_bus_err = Some(wrapped.clone());
                }
                last_err = Some(wrapped);
                continue;
            }
        };
        if root_seg != u64::from(seg) {
            continue;
        }
        eval.reset_for_root();
        match eval.evaluate_for_root(&root, bus) {
            Ok(res) => successes.push(res),
            Err(e) => {
                let bus_miss = matches!(
                    &e,
                    CrsError::Eval(m) if *m == "root bridge bus range does not cover target"
                );
                let wrapped = CrsError::Ctx(format!("root {}: {}", root.join("."), e));
                if bus_miss {
                    last_bus_err = Some(wrapped.clone());
                } else if first_non_bus_err.is_none() {
                    first_non_bus_err = Some(wrapped.clone());
                }
                last_err = Some(wrapped);
            }
        }
    }
    match successes.len() {
        0 => Err(first_non_bus_err
            .or(last_bus_err)
            .or(last_err)
            .unwrap_or(CrsError::NoCrs)),
        1 => Ok(successes.remove(0)),
        _ => Err(bad("ambiguous multiple covering root bridge _CRS")),
    }
}

const HIGH_MEM_ALIGN: u64 = 0x1000;
const FOUR_GIB: u64 = 1 << 32;

fn validate_high_memory_resource(
    r: &Resource,
    require_prefetch: bool,
) -> Result<reswin::Window, &'static str> {
    if !r.is_memory() || !r.bits64 {
        return Err("not a 64-bit memory descriptor");
    }
    if require_prefetch && (r.mem != MemKind::Prefetch || !r.prefetch) {
        return Err("not prefetchable");
    }
    if r.len == 0 {
        return Err("zero length");
    }
    if r.base == 0 {
        return Err("zero base");
    }
    let end = r
        .base
        .checked_add(r.len - 1)
        .ok_or("address range overflow")?;
    // ACPI 6.4 Table 6.44 only requires _MAX == _MIN+_LEN-1 for a fixed
    // size/fixed location resource; variable descriptors (and some BIOS
    // quirks) may report a larger _MAX. Reject only an _MAX that is
    // smaller than the declared length window; the pool uses _MIN/_LEN.
    if r.max < end {
        return Err("AddrRangeMax below base+len-1");
    }
    if r.base % HIGH_MEM_ALIGN != 0 || r.len % HIGH_MEM_ALIGN != 0 {
        return Err("base/len not 4KiB aligned");
    }
    if r.base < FOUR_GIB || end < FOUR_GIB {
        return Err("window is not above 4GiB");
    }
    reswin::Window::new(r.base, end).ok_or("invalid window")
}

/// Shape-validated 64-bit memory descriptors from an evaluated `_CRS`,
/// **regardless of the prefetchable bit**. Used both for the automatic
/// Stage B ceiling candidate (a non-prefetchable high window is a
/// Medium-confidence candidate) and to reject an operator
/// `rebar_place_at` pin that contradicts the evaluated root-bridge
/// window (e.g. the 96GB/64GB pin below the declared 128GiB pool start).
pub fn declared_qword_memory_windows(
    resources: &[Resource],
) -> Result<Vec<reswin::Window>, &'static str> {
    let mut out: Vec<reswin::Window> = Vec::new();
    for r in resources {
        if !(r.is_memory() && r.bits64 && r.len > 0) {
            continue;
        }
        if r.base < FOUR_GIB {
            continue;
        }
        let w = validate_high_memory_resource(r, false)?;
        if !out.contains(&w) {
            out.push(w);
        }
    }
    Ok(out)
}

/// One validated high-memory `_CRS` window plus whether the descriptor
/// declared it prefetchable. Prefetchable candidates are High confidence;
/// shape-valid non-prefetchable high windows are Medium-confidence
/// automatic ceiling candidates (host-bridge `_CRS` commonly reports its
/// high MMIO aperture as non-prefetchable even though it carries
/// prefetchable BARs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidatedHighWindow {
    pub window: reswin::Window,
    pub prefetchable: bool,
}

/// Validate evaluated 64-bit memory windows above 4 GiB. Prefetchable
/// candidates are preferred when both classes exist; otherwise the largest
/// shape-valid non-prefetchable high window is returned with
/// `prefetchable = false` (Medium confidence). Returns `Ok(None)` when
/// there is no high 64-bit memory descriptor, and `Err(reason)` when any
/// high descriptor fails shape/alignment/max checks (fail-closed; never
/// picks a malformed window).
pub fn validated_high_memory_window(
    resources: &[Resource],
) -> Result<Option<ValidatedHighWindow>, &'static str> {
    let mut best_pref: Option<reswin::Window> = None;
    let mut best_nonpref: Option<reswin::Window> = None;
    for r in resources {
        if !(r.is_memory() && r.bits64) {
            continue;
        }
        let pref = r.mem == MemKind::Prefetch || r.prefetch;
        // Only windows that extend above 4 GiB are high-window
        // candidates. A valid entirely-below-4G QWord descriptor
        // (prefetchable or not) is irrelevant here and must not poison
        // the high-window result; malformed high descriptors still fail
        // closed.
        if r.len == 0 {
            continue;
        }
        if let Some(end) = r.base.checked_add(r.len - 1) {
            if end < FOUR_GIB {
                continue;
            }
        }
        let w = validate_high_memory_resource(r, false)?;
        if pref {
            if best_pref.map_or(true, |b| w.len() > b.len()) {
                best_pref = Some(w);
            }
        } else if best_nonpref.map_or(true, |b| w.len() > b.len()) {
            best_nonpref = Some(w);
        }
    }
    if let Some(window) = best_pref {
        Ok(Some(ValidatedHighWindow {
            window,
            prefetchable: true,
        }))
    } else {
        Ok(best_nonpref.map(|window| ValidatedHighWindow {
            window,
            prefetchable: false,
        }))
    }
}

/// Convenience helper used by tests/diagnostics: the validated 64-bit
/// high-memory window in the evaluated descriptors (prefetchable preferred;
/// a shape-valid non-prefetchable high window is accepted as Medium
/// confidence). Zero/overflowing/misaligned or inconsistent-max
/// descriptors are rejected (see `validated_high_memory_window`).
#[cfg(test)]
pub fn high_memory_window(resources: &[Resource]) -> Option<reswin::Window> {
    validated_high_memory_window(resources)
        .ok()
        .flatten()
        .map(|v| v.window)
}

/// Whether a half-open memory range `[start, end)` lies fully inside the
/// sorted allowed ranges (e.g. UEFI memory-map RAM/NVS ranges). Adjacent
/// ranges are treated as contiguous.
pub fn range_is_covered(ranges: &[(u64, u64)], start: u64, end: u64) -> bool {
    if start >= end {
        return true;
    }
    let idx = ranges.partition_point(|&(s, _)| s <= start);
    if idx == 0 {
        return false;
    }
    let mut covered = ranges[idx - 1].1;
    if covered >= end {
        return true;
    }
    for &(s, e) in &ranges[idx..] {
        if s > covered {
            break;
        }
        if e > covered {
            covered = e;
        }
        if covered >= end {
            return true;
        }
    }
    false
}

/// Whether an inclusive [`reswin::Window`] overlaps any half-open
/// `[start, end)` occupied range (RAM / reserved / firmware memory).
pub fn window_overlaps_ranges(w: reswin::Window, occupied: &[(u64, u64)]) -> bool {
    occupied.iter().any(|&(s, e)| s < e && w.start < e && s <= w.end)
}

/// Validate a candidate host pool for High-confidence trust: alignment
/// (typically 1 MiB for PCI MMIO windows) and no overlap with RAM or other
/// occupied memory-map ranges. Returns the rejection reason on failure.
pub fn validate_trusted_pool(
    w: reswin::Window,
    occupied: &[(u64, u64)],
    align: u64,
) -> Result<(), &'static str> {
    if align == 0 || !align.is_power_of_two() {
        return Err("invalid alignment");
    }
    if w.start % align != 0 || w.len() % align != 0 {
        return Err("base/len not aligned to trust granularity");
    }
    if window_overlaps_ranges(w, occupied) {
        return Err("window overlaps RAM/occupied memory-map range");
    }
    Ok(())
}

/// Human-readable summary for the loader log.
pub fn describe(e: &CrsEval) -> String {
    let mem_total = e
        .resources
        .iter()
        .filter(|r| r.is_memory())
        .count();
    let qword = e
        .resources
        .iter()
        .filter(|r| r.is_memory() && r.bits64 && r.len > 0)
        .count();
    format!(
        "{} evaluated (root \\{}, {mem_total} mem / {qword} qword, template_clean={}, osys_override={:?} used={}, steps={})",
        if e.method { "method" } else { "name" },
        e.root_path.join("."),
        e.template_clean,
        e.osys_override,
        e.osys_override_used,
        e.steps
    )
}
