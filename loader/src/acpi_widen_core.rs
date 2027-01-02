//! Pure, host-testable core of the Stage C ACPI `_CRS` widening research
//! arm (docs/platform-window-preflight.md §9; ini key `acpi_widen`).
//!
//! Independent implementation from ACPI 6.x / PI specification semantics
//! (no code from the local read-only reference clone; our repo is
//! GPL-2.0-only). Three pieces live here, all free of UEFI types so
//! `sim/tests/acpi_widen.rs` can include this file verbatim via `#[path]`:
//!
//! 1. DSDT/SSDT scan + validation (`plan_bus_crs`): locate the unique
//!    `\_SB.<name>` PCI bus device (`_HID` PNP0A03/PNP0A08 as EISA integer
//!    or string), its unique `_CRS` Name/zero-arg Method in the DSDT, and
//!    reject multiple buses, duplicate/unknown `_CRS` shapes, private-name
//!    collisions and unknown/malformed AML (fail-closed, zero edits).
//!    Produces the 4-byte same-length rename offset (`_CRS` -> `WCRS`).
//! 2. SSDT AML generation (`build_ssdt`): a standard SSDT extending the
//!    bus scope with a 46-byte QWordMemory descriptor buffer (`WWIN`), a
//!    byte-OR helper (`NVUU`) and a zero-arg `_CRS` method that evaluates
//!    the renamed DSDT `_CRS` and either fills an existing empty QWordMemory
//!    descriptor or returns `ConcatenateResTemplate(old, WWIN)`.
//! 3. Pure window/route/MTRR planning (`plan_window`): shape/alignment/
//!    occupancy checks, Intel TOUUD / AMD TOP_MEM2+fabric routing (AMD only
//!    with positive verification, otherwise refuse), mobile refusal,
//!    physical-bit ceiling, page-table-mapped evidence and MTRR
//!    classification (UC/WC -> no action; all WB -> PI DXE Services
//!    AddMemorySpace + SetMemorySpaceAttributes(UC) + rollback; mixed ->
//!    refuse).
//!
//! Nothing in this module writes memory: the loader wrapper performs the
//! actual volatile writes and read-back verification, and rolls back.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

pub const MAX_TABLES: usize = 256;
pub const MAX_TABLE: usize = 16 * 1024 * 1024;
pub const ACPI_HDR: usize = 36;
pub const ACPI_CKSUM_OFF: usize = 9;
pub const FOUR_GIB: u64 = 1 << 32;
/// Minimum base/length alignment for the widened window (PCI MMIO windows
/// are 1 MiB-granular; Stage B placement also plans at 1 MiB granularity).
pub const WINDOW_ALIGN: u64 = 1 << 20;
pub const MAX_PATH_SEGS: usize = 16;
const MAX_SCAN_DEPTH: usize = 16;

pub const SB_SEG: [u8; 4] = *b"_SB_";
pub const CRS_SEG: [u8; 4] = *b"_CRS";
pub const HID_SEG: [u8; 4] = *b"_HID";

/// The DSDT `_CRS` is renamed to this private 4-char NameSeg.
pub const OLD_CRS_SEG: [u8; 4] = *b"WCRS";
/// Resource template with the new high QWordMemory descriptor.
pub const WINDOW_SEG: [u8; 4] = *b"WWIN";
/// Byte-OR helper method NameSeg. Renamed from the former `WCHK` (issue
/// #694: ASUS Notebook DSDTs already use WCHK) to our project prefix; a
/// collision on `NVUU` still refuses fail-closed like every private name.
pub const HELPER_SEG: [u8; 4] = *b"NVUU";
/// Dynamic field names created by the in-place replacement branch.
pub const FLD_GEN_FLAGS: [u8; 4] = *b"WGB4"; // byte +4
pub const FLD_SPEC_FLAGS: [u8; 4] = *b"WGB5"; // byte +5
pub const FLD_GRAN: [u8; 4] = *b"WQ06"; // qword +6
pub const FLD_MIN: [u8; 4] = *b"WQ14"; // qword +14
pub const FLD_MAX: [u8; 4] = *b"WQ22"; // qword +22
pub const FLD_TRANS: [u8; 4] = *b"WQ30"; // qword +30
pub const FLD_LEN: [u8; 4] = *b"WQ38"; // qword +38

/// Every 4-char name the generated SSDT declares or dynamically creates;
/// all are refused if any provided table already contains the bytes.
pub const PRIVATE_NAMES: [[u8; 4]; 10] = [
    OLD_CRS_SEG,
    WINDOW_SEG,
    HELPER_SEG,
    FLD_GEN_FLAGS,
    FLD_SPEC_FLAGS,
    FLD_GRAN,
    FLD_MIN,
    FLD_MAX,
    FLD_TRANS,
    FLD_LEN,
];

const PNP0A03_EISA: u32 = 0x030A_D041;
const PNP0A08_EISA: u32 = 0x080A_D041;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowReason {
    ZeroLength,
    NotAbove4G,
    NotAligned,
    Overflow,
    Mobile,
    UnsupportedCpu,
    NoIntelHostBridge,
    IntelTouudUnreadable,
    IntelTouudImplausible,
    AmdTopMem2Unreadable,
    AmdTopMem2Implausible,
    AmdFabricUnverified,
    AmdFabricNoAnchor,
    AmdFabricAnchorNotRouted,
    AmdFabricWindowNotRouted,
    BelowMemoryEnd { floor: u64 },
    AbovePhysicalLimit { ceiling: u64 },
    OverlapsOccupied { start: u64, end: u64 },
    ExistingHighWindow,
    PageTablesNotChecked,
    PageTablesNotMapped,
    MtrrNoSamples,
    MtrrUnsupported { ty: u8 },
    MtrrMixed,
    InvalidPhysicalBits,
    AutoNoWindow { floor: u64, ceiling: u64, len: u64 },
}

impl fmt::Display for WindowReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WindowReason::ZeroLength => write!(f, "window length is zero"),
            WindowReason::NotAbove4G => write!(f, "window is not above 4 GiB"),
            WindowReason::NotAligned => {
                write!(f, "window base/len not aligned to 1 MiB")
            }
            WindowReason::Overflow => write!(f, "window base+len overflows"),
            WindowReason::Mobile => {
                write!(f, "mobile platform (FADT preferred PM profile notebook/tablet)")
            }
            WindowReason::UnsupportedCpu => write!(f, "unsupported CPU vendor"),
            WindowReason::NoIntelHostBridge => {
                write!(f, "Intel host bridge 00:00.0 not present/readable")
            }
            WindowReason::IntelTouudUnreadable => {
                write!(f, "Intel TOUUD (00:00.0 0xA8/0xAC) unreadable")
            }
            WindowReason::IntelTouudImplausible => {
                write!(f, "Intel TOUUD value implausible")
            }
            WindowReason::AmdTopMem2Unreadable => {
                write!(f, "AMD TOP_MEM2 MSR unreadable")
            }
            WindowReason::AmdTopMem2Implausible => {
                write!(f, "AMD TOP_MEM2 value implausible")
            }
            WindowReason::AmdFabricUnverified => {
                write!(f, "AMD data-fabric routing not positively verified")
            }
            WindowReason::AmdFabricNoAnchor => {
                write!(f, "AMD routing has no readable GPU anchor window")
            }
            WindowReason::AmdFabricAnchorNotRouted => {
                write!(f, "AMD routing does not cover the GPU anchor window")
            }
            WindowReason::AmdFabricWindowNotRouted => {
                write!(f, "AMD routing has no enabled range covering the window")
            }
            WindowReason::BelowMemoryEnd { floor } => {
                write!(f, "window base below CPU forwarding floor {floor:#x}")
            }
            WindowReason::AbovePhysicalLimit { ceiling } => {
                write!(f, "window end above physical ceiling {ceiling:#x}")
            }
            WindowReason::OverlapsOccupied { start, end } => {
                write!(f, "window overlaps occupied range [{start:#x},{end:#x})")
            }
            WindowReason::ExistingHighWindow => {
                write!(f, "platform already exposes a >4 GiB window")
            }
            WindowReason::PageTablesNotChecked => {
                write!(f, "page-table mapping not checked")
            }
            WindowReason::PageTablesNotMapped => {
                write!(f, "page tables do not identity-map/writable the window")
            }
            WindowReason::MtrrNoSamples => write!(f, "no MTRR sample readings"),
            WindowReason::MtrrUnsupported { ty } => {
                write!(f, "MTRR type {ty:#x} unsupported for window")
            }
            WindowReason::MtrrMixed => {
                write!(f, "MTRR samples mixed between WB and UC/WC")
            }
            WindowReason::InvalidPhysicalBits => {
                write!(f, "CPUID physical address bits invalid")
            }
            WindowReason::AutoNoWindow { floor, ceiling, len } => write!(
                f,
                "auto found no free {len:#x}-byte window between floor {floor:#x} and physical ceiling {ceiling:#x} (use manual acpi_widen = <base>/<len>)"
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidenError {
    NoTables,
    TooManyTables,
    TableTooShort(usize),
    TableTooLarge(usize),
    TableLenMismatch(usize),
    BadSignature(usize),
    BadChecksum(usize),
    NoDsdt,
    MultipleDsdt,
    MalformedAml(&'static str),
    NoPciBus,
    MultiplePciBuses,
    NoCrs,
    DuplicateCrs,
    UnknownCrsShape,
    CrsNotInDsdt,
    PrivateNameConflict([u8; 4]),
    RenameInvalid(&'static str),
    Window(WindowReason),
    Ssdt(&'static str),
}

impl fmt::Display for WidenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WidenError::NoTables => write!(f, "no ACPI tables supplied"),
            WidenError::TooManyTables => write!(f, "too many ACPI tables"),
            WidenError::TableTooShort(i) => write!(f, "table {i} shorter than ACPI header"),
            WidenError::TableTooLarge(i) => write!(f, "table {i} over 16 MiB cap"),
            WidenError::TableLenMismatch(i) => {
                write!(f, "table {i} header length != buffer length")
            }
            WidenError::BadSignature(i) => write!(f, "table {i} is not DSDT/SSDT"),
            WidenError::BadChecksum(i) => write!(f, "table {i} checksum bad"),
            WidenError::NoDsdt => write!(f, "no DSDT among tables"),
            WidenError::MultipleDsdt => write!(f, "multiple DSDTs among tables"),
            WidenError::MalformedAml(w) => write!(f, "malformed/unknown AML: {w}"),
            WidenError::NoPciBus => write!(f, "no \\_SB PCI bus device (_HID PNP0A03/0A08)"),
            WidenError::MultiplePciBuses => write!(f, "multiple PCI bus devices under \\_SB"),
            WidenError::NoCrs => write!(f, "PCI bus device has no _CRS"),
            WidenError::DuplicateCrs => write!(f, "PCI bus device has duplicate _CRS"),
            WidenError::UnknownCrsShape => {
                write!(f, "_CRS is not a Name(Buffer) or zero-arg Method")
            }
            WidenError::CrsNotInDsdt => write!(f, "PCI bus _CRS is not declared in the DSDT"),
            WidenError::PrivateNameConflict(n) => {
                let s = core::str::from_utf8(n).unwrap_or("????");
                write!(f, "private name {s} already used in firmware tables")
            }
            WidenError::RenameInvalid(w) => write!(f, "DSDT rename refused: {w}"),
            WidenError::Window(w) => write!(f, "window refused: {w}"),
            WidenError::Ssdt(w) => write!(f, "SSDT generation refused: {w}"),
        }
    }
}

// ---------------------------------------------------------------------------
// ACPI checksum helpers
// ---------------------------------------------------------------------------

pub fn acpi_sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |a, &b| a.wrapping_add(b))
}

pub fn checksum_ok(tbl: &[u8]) -> bool {
    tbl.len() >= ACPI_HDR && acpi_sum(tbl) == 0
}

/// Set the header checksum byte (+9) so the whole table sums to zero.
pub fn fix_checksum(tbl: &mut [u8]) {
    if tbl.len() > ACPI_CKSUM_OFF {
        tbl[ACPI_CKSUM_OFF] = 0;
        let s = acpi_sum(tbl);
        tbl[ACPI_CKSUM_OFF] = s.wrapping_neg();
    }
}

// ---------------------------------------------------------------------------
// AML structural walker (strict, fail-closed)
// ---------------------------------------------------------------------------

fn valid_name_seg(seg: &[u8]) -> bool {
    seg.len() == 4
        && (seg[0].is_ascii_uppercase() || seg[0] == b'_')
        && seg[1..]
            .iter()
            .all(|&c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
}

fn is_name_lead(b: u8) -> bool {
    b.is_ascii_uppercase() || b == b'_' || b == b'\\' || b == b'^' || b == 0x2E || b == 0x2F
}

/// Decode a PkgLength at `pos`: returns `(content_start, package_end)`.
/// The encoded length includes the PkgLength bytes themselves.
fn pkg_len_at(b: &[u8], pos: usize, limit: usize) -> Option<(usize, usize)> {
    if pos >= limit {
        return None;
    }
    let first = *b.get(pos)?;
    let extra = (first >> 6) as usize;
    let content = pos.checked_add(1 + extra)?;
    if content > limit {
        return None;
    }
    // ACPI 6.x 20.2.4.3: with ByteCount 0 the lead byte carries six
    // length bits; with extra bytes it carries the low nibble and the
    // extra bytes carry the higher bits.
    let mut val = if extra == 0 {
        (first & 0x3F) as usize
    } else {
        (first & 0x0F) as usize
    };
    for i in 0..extra {
        let byte = *b.get(pos + 1 + i)? as usize;
        val |= byte << (4 + 8 * i);
    }
    if val < 1 + extra {
        return None;
    }
    let end = pos.checked_add(val)?;
    if end > limit || end < content {
        return None;
    }
    Some((content, end))
}

struct NameParsed {
    segs: Vec<[u8; 4]>,
    root: bool,
    parents: usize,
    end: usize,
}

fn parse_name_string(b: &[u8], pos: usize, limit: usize) -> Option<NameParsed> {
    let mut p = pos;
    if p >= limit {
        return None;
    }
    let mut root = false;
    if b[p] == b'\\' {
        root = true;
        p += 1;
    }
    let mut parents = 0usize;
    while p < limit && b[p] == b'^' {
        parents += 1;
        p += 1;
        if parents > MAX_PATH_SEGS || (root && parents > 0) {
            return None;
        }
    }
    if p >= limit {
        return None;
    }
    let lead = b[p];
    let mut segs: Vec<[u8; 4]> = Vec::new();
    let mut push_seg = |s: &[u8]| -> Option<()> {
        if !valid_name_seg(s) || segs.len() >= MAX_PATH_SEGS {
            return None;
        }
        let mut a = [0u8; 4];
        a.copy_from_slice(s);
        segs.push(a);
        Some(())
    };
    match lead {
        0x00 => {
            p += 1;
            // NullName: no segments (caller decides whether that is valid).
            return Some(NameParsed {
                segs,
                root,
                parents,
                end: p,
            });
        }
        0x2E => {
            p += 1;
            if p + 8 > limit {
                return None;
            }
            push_seg(&b[p..p + 4])?;
            push_seg(&b[p + 4..p + 8])?;
            p += 8;
        }
        0x2F => {
            p += 1;
            let count = *b.get(p)? as usize;
            p += 1;
            if count == 0 || count > MAX_PATH_SEGS || p + 4 * count > limit {
                return None;
            }
            for _ in 0..count {
                push_seg(&b[p..p + 4])?;
                p += 4;
            }
        }
        _ => {
            if p + 4 > limit {
                return None;
            }
            push_seg(&b[p..p + 4])?;
            p += 4;
        }
    }
    Some(NameParsed {
        segs,
        root,
        parents,
        end: p,
    })
}

fn resolve_path(scope: &[[u8; 4]], nr: &NameParsed) -> Option<Vec<[u8; 4]>> {
    if nr.segs.is_empty() {
        return None;
    }
    let mut out: Vec<[u8; 4]> = Vec::new();
    if nr.root {
        if nr.parents > 0 {
            return None;
        }
    } else if nr.parents > 0 {
        if nr.parents > scope.len() {
            return None;
        }
        out.extend_from_slice(&scope[..scope.len() - nr.parents]);
    } else {
        out.extend_from_slice(scope);
    }
    if out.len() + nr.segs.len() > MAX_PATH_SEGS {
        return None;
    }
    out.extend_from_slice(&nr.segs);
    Some(out)
}

/// Skip one TermArg/data object and return the offset just past it.
fn skip_data(b: &[u8], pos: usize, limit: usize, depth: usize) -> Option<usize> {
    if depth > 32 || pos >= limit {
        return None;
    }
    let x = *b.get(pos)?;
    let one = |n: usize| {
        let e = pos.checked_add(n)?;
        (e <= limit).then_some(e)
    };
    let seq = |n: usize, depth: usize| -> Option<usize> {
        let mut p = pos + 1;
        for _ in 0..n {
            p = skip_data(b, p, limit, depth + 1)?;
        }
        Some(p)
    };
    match x {
        0x00 | 0x01 | 0xFF => one(1),
        0x0A => one(2),
        0x0B => one(3),
        0x0C => one(5),
        0x0E => one(9),
        0x0D => {
            let mut p = pos + 1;
            while p < limit {
                if b[p] == 0 {
                    return Some(p + 1);
                }
                p += 1;
            }
            None
        }
        0x11 | 0x12 | 0x13 => pkg_len_at(b, pos + 1, limit).map(|(_, e)| e),
        0x60..=0x6E => one(1),
        0x71 => seq(1, depth), // RefOf(SuperName)
        0x70 => seq(2, depth), // Store(src,dst)
        0x73 => seq(3, depth), // Concatenate(a,b,dst)
        0x72 | 0x74 | 0x77 | 0x79 | 0x7A | 0x7B | 0x7C | 0x7D | 0x7E | 0x7F | 0x84 | 0x85 => {
            seq(3, depth)
        }
        0x80 => seq(2, depth), // Not(src,dst)
        0x83 | 0x87 => seq(1, depth), // DerefOf / SizeOf
        0x88 => seq(3, depth), // Index(src,idx,dst)
        0x90 | 0x91 | 0x93 | 0x94 | 0x95 => seq(2, depth),
        0x92 => seq(1, depth),
        0x75 | 0x76 => seq(1, depth), // Increment/Decrement(SuperName)
        0x78 => seq(4, depth), // Divide(...,rem,quo)
        0x86 => seq(2, depth), // Notify
        0x8A..=0x8D | 0x8F => seq(3, depth), // Create*Field(buf,idx,Name)
        0x96..=0x99 => seq(2, depth), // conversions(src,dst)
        0x9C => seq(3, depth), // ToString(src,len,dst)
        0x9E => seq(4, depth), // Mid(src,idx,len,dst)
        0x5B => {
            let sub = *b.get(pos + 1)?;
            match sub {
                0x30 | 0x31 | 0x33 => one(2),
                0x12 => {
                    let mut p = pos + 2;
                    for _ in 0..2 {
                        p = skip_data(b, p, limit, depth + 1)?;
                    }
                    Some(p)
                } // CondRefOf(SuperName, Target)
                _ => None,
            }
        }
        _ if is_name_lead(x) => {
            let nr = parse_name_string(b, pos, limit)?;
            Some(nr.end)
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Bus / _CRS scan
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BusCrsPlan {
    /// 4-char name of the PCI bus device under `\_SB`.
    pub bus_name: [u8; 4],
    /// Index into the supplied table slice of the DSDT.
    pub dsdt_index: usize,
    /// Absolute offset (within the DSDT slice) of the `_CRS` 4-byte NameSeg.
    pub rename_off: usize,
    /// True when the old `_CRS` is a zero-arg Method; false for Name.
    pub old_is_method: bool,
}

impl BusCrsPlan {
    pub fn bus_path_string(&self) -> alloc::string::String {
        let name = core::str::from_utf8(&self.bus_name).unwrap_or("????");
        alloc::format!("\\_SB.{name}")
    }
}

#[derive(Clone, Copy)]
struct CrsSite {
    table: usize,
    name_off: usize,
    is_method: bool,
    shape_ok: bool,
}

struct BusAccum {
    hid_pci: usize,
    crs: Vec<CrsSite>,
}

impl BusAccum {
    fn new() -> Self {
        Self {
            hid_pci: 0,
            crs: Vec::new(),
        }
    }
}

struct ScanState {
    buses: BTreeMap<[u8; 4], BusAccum>,
}

fn hid_matches_pci(b: &[u8], val_pos: usize, end: usize) -> bool {
    if val_pos >= end {
        return false;
    }
    match b[val_pos] {
        0x0C if val_pos + 5 <= end => {
            let v = u32::from_le_bytes([
                b[val_pos + 1],
                b[val_pos + 2],
                b[val_pos + 3],
                b[val_pos + 4],
            ]);
            v == PNP0A03_EISA || v == PNP0A08_EISA
        }
        0x0D => {
            let mut p = val_pos + 1;
            while p < end && b[p] != 0 {
                p += 1;
            }
            if p >= end {
                return false;
            }
            let s = &b[val_pos + 1..p];
            s == b"PNP0A03" || s == b"PNP0A08"
        }
        _ => false,
    }
}

fn note_bus_term(
    st: &mut ScanState,
    table: usize,
    b: &[u8],
    bus_name: [u8; 4],
    full_path: &[[u8; 4]],
    name_off: usize,
    is_name: bool,
    flags: u8,
    value_pos: usize,
    value_end: usize,
) -> Result<(), WidenError> {
    if full_path.len() != 3 || full_path[0] != SB_SEG || full_path[1] != bus_name {
        return Ok(());
    }
    let last = full_path[2];
    if last == HID_SEG && is_name {
        if hid_matches_pci(b, value_pos, value_end) {
            st.buses.entry(bus_name).or_insert_with(BusAccum::new).hid_pci += 1;
        }
    } else if last == CRS_SEG {
        let shape_ok = if is_name {
            value_pos < value_end && b.get(value_pos) == Some(&0x11)
        } else {
            flags & 0x07 == 0
        };
        st.buses
            .entry(bus_name)
            .or_insert_with(BusAccum::new)
            .crs
            .push(CrsSite {
                table,
                name_off,
                is_method: !is_name,
                shape_ok,
            });
    }
    Ok(())
}

enum Mode {
    TopLevel,
    UnderSb,
    BusBody([u8; 4]),
}

fn walk_termlist(
    st: &mut ScanState,
    table: usize,
    b: &[u8],
    mut pos: usize,
    end: usize,
    scope: &[[u8; 4]],
    mode: &Mode,
    depth: usize,
) -> Result<(), WidenError> {
    if depth > MAX_SCAN_DEPTH {
        return Err(WidenError::MalformedAml("container depth"));
    }
    while pos < end {
        let start = pos;
        let x = b[pos];
        match x {
            0x00 | 0xA3 => pos += 1,
            0x08 => {
                // NameOp NameString DataRefObject
                let nr = parse_name_string(b, pos + 1, end)
                    .ok_or(WidenError::MalformedAml("Name name"))?;
                if nr.segs.is_empty() {
                    return Err(WidenError::MalformedAml("Name null name"));
                }
                let vstart = nr.end;
                let vend = skip_data(b, vstart, end, 0)
                    .ok_or(WidenError::MalformedAml("Name value"))?;
                let full = resolve_path(scope, &nr);
                if let (Mode::BusBody(bus), Some(full)) = (mode, full.as_ref()) {
                    let name_off = nr.end - 4;
                    note_bus_term(
                        st, table, b, *bus, full, name_off, true, 0, vstart, vend,
                    )?;
                }
                pos = vend;
            }
            0x06 => {
                // Alias SourceName AliasName
                let a = parse_name_string(b, pos + 1, end)
                    .ok_or(WidenError::MalformedAml("Alias source"))?;
                let c = parse_name_string(b, a.end, end)
                    .ok_or(WidenError::MalformedAml("Alias target"))?;
                pos = c.end;
            }
            0x15 => {
                // External NameString ObjectType ArgumentCount
                let nr = parse_name_string(b, pos + 1, end)
                    .ok_or(WidenError::MalformedAml("External name"))?;
                let e = nr
                    .end
                    .checked_add(2)
                    .filter(|&e| e <= end)
                    .ok_or(WidenError::MalformedAml("External operands"))?;
                pos = e;
            }
            0x10 => {
                // ScopeOp PkgLength NameString TermList. A NullName is
                // legal with a root or parent prefix (`Scope (\`) and
                // selects that scope.
                let (content, pend) = pkg_len_at(b, pos + 1, end)
                    .ok_or(WidenError::MalformedAml("Scope package"))?;
                let nr = parse_name_string(b, content, pend)
                    .ok_or(WidenError::MalformedAml("Scope name"))?;
                if nr.end > pend {
                    return Err(WidenError::MalformedAml("Scope name end"));
                }
                let target: Option<Vec<[u8; 4]>> = if nr.segs.is_empty() {
                    if nr.root && nr.parents == 0 {
                        Some(Vec::new())
                    } else if !nr.root && nr.parents > 0 && nr.parents <= scope.len() {
                        Some(scope[..scope.len() - nr.parents].to_vec())
                    } else {
                        None
                    }
                } else {
                    resolve_path(scope, &nr)
                };
                if let Some(p) = target {
                    if p.is_empty() {
                        walk_termlist(
                            st,
                            table,
                            b,
                            nr.end,
                            pend,
                            &[],
                            &Mode::TopLevel,
                            depth + 1,
                        )?;
                    } else if p.len() == 1 && p[0] == SB_SEG {
                        walk_termlist(
                            st,
                            table,
                            b,
                            nr.end,
                            pend,
                            &[SB_SEG],
                            &Mode::UnderSb,
                            depth + 1,
                        )?;
                    } else if p.len() == 2 && p[0] == SB_SEG {
                        let bus = p[1];
                        walk_termlist(
                            st,
                            table,
                            b,
                            nr.end,
                            pend,
                            &p,
                            &Mode::BusBody(bus),
                            depth + 1,
                        )?;
                    }
                }
                pos = pend;
            }
            0x14 => {
                // MethodOp PkgLength NameString MethodFlags TermList
                let (content, pend) = pkg_len_at(b, pos + 1, end)
                    .ok_or(WidenError::MalformedAml("Method package"))?;
                let nr = parse_name_string(b, content, pend)
                    .ok_or(WidenError::MalformedAml("Method name"))?;
                if nr.segs.is_empty() || nr.end >= pend {
                    return Err(WidenError::MalformedAml("Method flags"));
                }
                let flags = b[nr.end];
                let full = resolve_path(scope, &nr);
                if let (Mode::BusBody(bus), Some(full)) = (mode, full.as_ref()) {
                    let name_off = nr.end - 4;
                    note_bus_term(
                        st, table, b, *bus, full, name_off, false, flags, 0, 0,
                    )?;
                }
                pos = pend;
            }
            0x5B => {
                let sub = *b
                    .get(pos + 1)
                    .filter(|_| pos + 1 < end)
                    .ok_or(WidenError::MalformedAml("0x5B prefix truncated"))?;
                match sub {
                    0x82 => {
                        // DeviceOp PkgLength NameString TermList
                        let (content, pend) = pkg_len_at(b, pos + 2, end)
                            .ok_or(WidenError::MalformedAml("Device package"))?;
                        let nr = parse_name_string(b, content, pend)
                            .ok_or(WidenError::MalformedAml("Device name"))?;
                        if nr.segs.is_empty() || nr.end > pend {
                            return Err(WidenError::MalformedAml("Device null name"));
                        }
                        let full = resolve_path(scope, &nr);
                        match mode {
                            Mode::TopLevel => {
                                if let Some(p) = full.as_ref() {
                                    if p.len() == 2 && p[0] == SB_SEG {
                                        walk_termlist(
                                            st,
                                            table,
                                            b,
                                            nr.end,
                                            pend,
                                            p,
                                            &Mode::BusBody(p[1]),
                                            depth + 1,
                                        )?;
                                    } else if p.len() == 1 && p[0] == SB_SEG {
                                        walk_termlist(
                                            st,
                                            table,
                                            b,
                                            nr.end,
                                            pend,
                                            &[SB_SEG],
                                            &Mode::UnderSb,
                                            depth + 1,
                                        )?;
                                    }
                                }
                            }
                            Mode::UnderSb => {
                                if let Some(p) = full.as_ref() {
                                    if p.len() == 2 && p[0] == SB_SEG {
                                        walk_termlist(
                                            st,
                                            table,
                                            b,
                                            nr.end,
                                            pend,
                                            p,
                                            &Mode::BusBody(p[1]),
                                            depth + 1,
                                        )?;
                                    }
                                }
                            }
                            Mode::BusBody(_) => {}
                        }
                        pos = pend;
                    }
                    0x81 | 0x83 | 0x84 | 0x85 | 0x86 | 0x87 => {
                        // Field / Processor / PowerResource / ThermalZone /
                        // IndexField / BankField: all sized by PkgLength.
                        let (_, pend) = pkg_len_at(b, pos + 2, end)
                            .ok_or(WidenError::MalformedAml("named block package"))?;
                        pos = pend;
                    }
                    0x80 => {
                        // OperationRegion NameString Space TermArg TermArg
                        let nr = parse_name_string(b, pos + 2, end)
                            .ok_or(WidenError::MalformedAml("OperationRegion name"))?;
                        let space = nr.end;
                        if space >= end {
                            return Err(WidenError::MalformedAml("OperationRegion space"));
                        }
                        let a = skip_data(b, space + 1, end, 0)
                            .ok_or(WidenError::MalformedAml("OperationRegion base"))?;
                        let c = skip_data(b, a, end, 0)
                            .ok_or(WidenError::MalformedAml("OperationRegion len"))?;
                        pos = c;
                    }
                    0x88 => {
                        // DataTableRegion NameString TermArg TermArg TermArg
                        let nr = parse_name_string(b, pos + 2, end)
                            .ok_or(WidenError::MalformedAml("DataTableRegion name"))?;
                        let mut p = nr.end;
                        for _ in 0..3 {
                            p = skip_data(b, p, end, 0)
                                .ok_or(WidenError::MalformedAml("DataTableRegion arg"))?;
                        }
                        pos = p;
                    }
                    0x01 => {
                        // Mutex NameString SyncFlags
                        let nr = parse_name_string(b, pos + 2, end)
                            .ok_or(WidenError::MalformedAml("Mutex name"))?;
                        let e = nr
                            .end
                            .checked_add(1)
                            .filter(|&e| e <= end)
                            .ok_or(WidenError::MalformedAml("Mutex flags"))?;
                        pos = e;
                    }
                    0x02 => {
                        // Event NameString
                        let nr = parse_name_string(b, pos + 2, end)
                            .ok_or(WidenError::MalformedAml("Event name"))?;
                        pos = nr.end;
                    }
                    _ => return Err(WidenError::MalformedAml("unexpected 0x5B term")),
                }
            }
            0xA0 | 0xA1 | 0xA2 => {
                // If / Else / While: skipped whole (conditional bodies are
                // not inspected - consistent with the fail-closed rule
                // that a PCI bus/_CRS hidden inside a conditional is not a
                // shape we patch).
                let (_, pend) = pkg_len_at(b, pos + 1, end)
                    .ok_or(WidenError::MalformedAml("conditional package"))?;
                pos = pend;
            }
            0x70 => {
                // Store(TermArg, SuperName)
                let a = skip_data(b, pos + 1, end, 0)
                    .ok_or(WidenError::MalformedAml("Store source"))?;
                let c = skip_data(b, a, end, 0)
                    .ok_or(WidenError::MalformedAml("Store target"))?;
                pos = c;
            }
            0x8A..=0x8D | 0x8F => {
                // Create*Field(Buffer, Index, NameString)
                let a = skip_data(b, pos + 1, end, 0)
                    .ok_or(WidenError::MalformedAml("CreateField buffer"))?;
                let c = skip_data(b, a, end, 0)
                    .ok_or(WidenError::MalformedAml("CreateField index"))?;
                let d = skip_data(b, c, end, 0)
                    .ok_or(WidenError::MalformedAml("CreateField name"))?;
                pos = d;
            }
            _ => {
                return Err(WidenError::MalformedAml("unknown AML term opcode"));
            }
        }
        if pos <= start {
            return Err(WidenError::MalformedAml("no progress"));
        }
    }
    Ok(())
}

fn validate_tables(tables: &[&[u8]]) -> Result<(usize, usize), WidenError> {
    if tables.is_empty() {
        return Err(WidenError::NoTables);
    }
    if tables.len() > MAX_TABLES {
        return Err(WidenError::TooManyTables);
    }
    let mut dsdt_index: Option<usize> = None;
    for (i, t) in tables.iter().enumerate() {
        if t.len() < ACPI_HDR {
            return Err(WidenError::TableTooShort(i));
        }
        if t.len() > MAX_TABLE {
            return Err(WidenError::TableTooLarge(i));
        }
        let declared = u32::from_le_bytes([t[4], t[5], t[6], t[7]]) as usize;
        if declared != t.len() {
            return Err(WidenError::TableLenMismatch(i));
        }
        if &t[..4] != b"DSDT" && &t[..4] != b"SSDT" {
            return Err(WidenError::BadSignature(i));
        }
        if !checksum_ok(t) {
            return Err(WidenError::BadChecksum(i));
        }
        if &t[..4] == b"DSDT" {
            if dsdt_index.is_some() {
                return Err(WidenError::MultipleDsdt);
            }
            dsdt_index = Some(i);
        }
    }
    Ok((dsdt_index.ok_or(WidenError::NoDsdt)?, tables.len()))
}

fn check_private_names(tables: &[&[u8]]) -> Result<(), WidenError> {
    for &name in PRIVATE_NAMES.iter() {
        for t in tables.iter() {
            if t.len() >= 4 && t.windows(4).any(|w| w == name) {
                return Err(WidenError::PrivateNameConflict(name));
            }
        }
    }
    Ok(())
}

/// Scan every supplied table (DSDT + SSDTs) and produce the unique bus
/// `_CRS` rename plan. Pure; writes nothing.
pub fn plan_bus_crs(tables: &[&[u8]]) -> Result<BusCrsPlan, WidenError> {
    let (dsdt_index, _) = validate_tables(tables)?;
    check_private_names(tables)?;
    let mut st = ScanState {
        buses: BTreeMap::new(),
    };
    for (ti, t) in tables.iter().enumerate() {
        walk_termlist(
            &mut st,
            ti,
            t,
            ACPI_HDR,
            t.len(),
            &[],
            &Mode::TopLevel,
            0,
        )?;
    }
    let mut bus_with_hid: Option<[u8; 4]> = None;
    let mut total_hid = 0usize;
    for (name, acc) in st.buses.iter() {
        if acc.hid_pci > 0 {
            total_hid += acc.hid_pci;
            if bus_with_hid.is_none() {
                bus_with_hid = Some(*name);
            }
        }
    }
    if total_hid == 0 {
        return Err(WidenError::NoPciBus);
    }
    if total_hid > 1 {
        return Err(WidenError::MultiplePciBuses);
    }
    let bus_name = bus_with_hid.ok_or(WidenError::NoPciBus)?;
    let acc = st.buses.get(&bus_name).ok_or(WidenError::NoPciBus)?;
    if acc.crs.is_empty() {
        return Err(WidenError::NoCrs);
    }
    if acc.crs.len() > 1 {
        return Err(WidenError::DuplicateCrs);
    }
    let site = acc.crs[0];
    if !site.shape_ok {
        return Err(WidenError::UnknownCrsShape);
    }
    if site.table != dsdt_index {
        return Err(WidenError::CrsNotInDsdt);
    }
    let dsdt = tables[dsdt_index];
    let end = site
        .name_off
        .checked_add(4)
        .filter(|&e| site.name_off >= ACPI_HDR && e <= dsdt.len())
        .ok_or(WidenError::MalformedAml("_CRS rename offset"))?;
    if &dsdt[site.name_off..end] != b"_CRS" {
        return Err(WidenError::MalformedAml("_CRS rename bytes"));
    }
    Ok(BusCrsPlan {
        bus_name,
        dsdt_index,
        rename_off: site.name_off,
        old_is_method: site.is_method,
    })
}

// ---------------------------------------------------------------------------
// DSDT rename edit (same-length 4-byte NameSeg + checksum byte)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenameEdit {
    pub off: usize,
    pub old: [u8; 4],
    pub new: [u8; 4],
}

pub fn rename_edit(plan: &BusCrsPlan) -> RenameEdit {
    RenameEdit {
        off: plan.rename_off,
        old: CRS_SEG,
        new: OLD_CRS_SEG,
    }
}

fn validate_dsdt_header(dsdt: &[u8]) -> Result<(), WidenError> {
    if dsdt.len() < ACPI_HDR || dsdt.len() > MAX_TABLE {
        return Err(WidenError::RenameInvalid("DSDT length out of range"));
    }
    if &dsdt[..4] != b"DSDT" {
        return Err(WidenError::RenameInvalid("not a DSDT"));
    }
    let declared = u32::from_le_bytes([dsdt[4], dsdt[5], dsdt[6], dsdt[7]]) as usize;
    if declared != dsdt.len() {
        return Err(WidenError::RenameInvalid("DSDT header length mismatch"));
    }
    if !checksum_ok(dsdt) {
        return Err(WidenError::RenameInvalid("DSDT checksum bad"));
    }
    Ok(())
}

pub fn verify_dsdt_for_rename(dsdt: &[u8], edit: &RenameEdit) -> Result<(), WidenError> {
    validate_dsdt_header(dsdt)?;
    if edit.old != CRS_SEG || edit.new != OLD_CRS_SEG {
        return Err(WidenError::RenameInvalid("unexpected rename segments"));
    }
    let end = edit
        .off
        .checked_add(4)
        .ok_or(WidenError::RenameInvalid("rename offset overflow"))?;
    if edit.off < ACPI_HDR || edit.off == ACPI_CKSUM_OFF || end > dsdt.len() {
        return Err(WidenError::RenameInvalid("rename offset out of bounds"));
    }
    if &dsdt[edit.off..end] != b"_CRS" {
        return Err(WidenError::RenameInvalid("old bytes are not _CRS"));
    }
    Ok(())
}

/// Apply the rename and fix the DSDT checksum. Returns the original
/// checksum byte so rollback can restore the table bit-for-bit.
pub fn apply_rename(dsdt: &mut [u8], edit: &RenameEdit) -> Result<u8, WidenError> {
    verify_dsdt_for_rename(dsdt, edit)?;
    let old_sum = dsdt[ACPI_CKSUM_OFF];
    dsdt[edit.off..edit.off + 4].copy_from_slice(&edit.new);
    fix_checksum(dsdt);
    Ok(old_sum)
}

/// Read-back criterion for the rename: the new 4-byte name is in place,
/// the signature is intact and the whole-table checksum is zero.
pub fn verify_renamed(dsdt: &[u8], edit: &RenameEdit) -> bool {
    validate_dsdt_header(dsdt).is_ok()
        && edit
            .off
            .checked_add(4)
            .is_some_and(|e| e <= dsdt.len())
        && &dsdt[edit.off..edit.off + 4] == &edit.new
        && checksum_ok(dsdt)
}

/// Restore the old 4-byte name and the saved checksum byte; returns true
/// when the restored table reads back as valid and checksum-zero.
#[allow(dead_code)] // used by host tests and mirrored by the loader rollback path
pub fn rollback_rename(dsdt: &mut [u8], edit: &RenameEdit, orig_checksum: u8) -> bool {
    if edit.off < ACPI_HDR || edit.off + 4 > dsdt.len() || dsdt.len() <= ACPI_CKSUM_OFF {
        return false;
    }
    dsdt[edit.off..edit.off + 4].copy_from_slice(&edit.old);
    dsdt[ACPI_CKSUM_OFF] = orig_checksum;
    validate_dsdt_header(dsdt).is_ok()
        && &dsdt[edit.off..edit.off + 4] == &edit.old
        && checksum_ok(dsdt)
}

// ---------------------------------------------------------------------------
// SSDT AML generation
// ---------------------------------------------------------------------------

const QWORD_DESC_LEN: usize = 46;
const QWORD_RESOURCE_LEN: u8 = 0x2B; // 43 payload bytes
const QWORD_GEN_FLAGS: u8 = 0x0C; // ResourceProducer, PosDecode, MinFixed, MaxFixed
const QWORD_SPEC_FLAGS: u8 = 0x03; // Cacheable, ReadWrite (non-prefetchable)

fn encode_pkg_length(content_len: usize) -> Vec<u8> {
    // PkgLength includes its own bytes: choose k in 1..=4.
    for k in 1..=4usize {
        let total = content_len + k;
        let limit = match k {
            1 => 63usize,
            2 => (1usize << 12) - 1,
            3 => (1usize << 20) - 1,
            _ => (1usize << 28) - 1,
        };
        if total <= limit {
            let mut out = Vec::with_capacity(k);
            if k == 1 {
                out.push((total as u8) & 0x3F);
            } else {
                out.push((((k - 1) as u8) << 6) | ((total & 0x0F) as u8));
                for i in 1..k {
                    out.push(((total >> (4 + 8 * (i - 1))) & 0xFF) as u8);
                }
            }
            return out;
        }
    }
    // Caller content sizes are capped well below 2^28.
    Vec::new()
}

fn wrap_pkg(opcode: &[u8], content: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(opcode.len() + 4 + content.len());
    out.extend_from_slice(opcode);
    out.extend_from_slice(&encode_pkg_length(content.len()));
    out.extend_from_slice(content);
    out
}

fn enc_int(v: u64) -> Vec<u8> {
    if v == 0 {
        return vec![0x00];
    }
    if v == 1 {
        return vec![0x01];
    }
    if v == u64::MAX {
        return vec![0xFF];
    }
    if v <= 0xFF {
        vec![0x0A, v as u8]
    } else if v <= 0xFFFF {
        let mut o = vec![0x0B];
        o.extend_from_slice(&(v as u16).to_le_bytes());
        o
    } else if v <= 0xFFFF_FFFF {
        let mut o = vec![0x0C];
        o.extend_from_slice(&(v as u32).to_le_bytes());
        o
    } else {
        let mut o = vec![0x0E];
        o.extend_from_slice(&v.to_le_bytes());
        o
    }
}

fn enc_root_namestring(segs: &[[u8; 4]]) -> Vec<u8> {
    let mut out = Vec::new();
    out.push(b'\\');
    match segs.len() {
        1 => {}
        2 => out.push(0x2E),
        n if n >= 3 => {
            out.push(0x2F);
            out.push(n as u8);
        }
        _ => {}
    }
    for s in segs {
        out.extend_from_slice(s);
    }
    out
}

fn local(i: u8) -> Vec<u8> {
    vec![0x60 + i]
}
fn arg(i: u8) -> Vec<u8> {
    vec![0x68 + i]
}
fn null_tgt() -> Vec<u8> {
    vec![0x00]
}

fn binop(op: u8, a: Vec<u8>, b: Vec<u8>, target: Vec<u8>) -> Vec<u8> {
    let mut o = vec![op];
    o.extend_from_slice(&a);
    o.extend_from_slice(&b);
    o.extend_from_slice(&target);
    o
}
fn add(a: Vec<u8>, b: Vec<u8>, t: Vec<u8>) -> Vec<u8> {
    binop(0x72, a, b, t)
}
fn or(a: Vec<u8>, b: Vec<u8>, t: Vec<u8>) -> Vec<u8> {
    binop(0x7D, a, b, t)
}
fn and(a: Vec<u8>, b: Vec<u8>, t: Vec<u8>) -> Vec<u8> {
    binop(0x7B, a, b, t)
}
fn shl(a: Vec<u8>, b: Vec<u8>, t: Vec<u8>) -> Vec<u8> {
    binop(0x79, a, b, t)
}
fn equal(a: Vec<u8>, b: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x93];
    o.extend_from_slice(&a);
    o.extend_from_slice(&b);
    o
}
fn less(a: Vec<u8>, b: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x95];
    o.extend_from_slice(&a);
    o.extend_from_slice(&b);
    o
}
fn lor(a: Vec<u8>, b: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x91];
    o.extend_from_slice(&a);
    o.extend_from_slice(&b);
    o
}
fn lnot(a: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x92];
    o.extend_from_slice(&a);
    o
}
fn index(src: Vec<u8>, idx: Vec<u8>, t: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x88];
    o.extend_from_slice(&src);
    o.extend_from_slice(&idx);
    o.extend_from_slice(&t);
    o
}
fn deref(inner: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x83];
    o.extend_from_slice(&inner);
    o
}
fn size_of(src: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x87];
    o.extend_from_slice(&src);
    o
}
fn store(src: Vec<u8>, dst: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x70];
    o.extend_from_slice(&src);
    o.extend_from_slice(&dst);
    o
}
fn ret(v: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0xA4];
    o.extend_from_slice(&v);
    o
}
fn if_stmt(pred: Vec<u8>, body: Vec<u8>) -> Vec<u8> {
    let mut content = pred;
    content.extend_from_slice(&body);
    wrap_pkg(&[0xA0], &content)
}
fn while_stmt(pred: Vec<u8>, body: Vec<u8>) -> Vec<u8> {
    let mut content = pred;
    content.extend_from_slice(&body);
    wrap_pkg(&[0xA2], &content)
}
fn method_obj(name: &[u8; 4], flags: u8, body: Vec<u8>) -> Vec<u8> {
    let mut content = Vec::with_capacity(5 + body.len());
    content.extend_from_slice(name);
    content.push(flags);
    content.extend_from_slice(&body);
    wrap_pkg(&[0x14], &content)
}
fn name_obj(name: &[u8; 4], value: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x08];
    o.extend_from_slice(name);
    o.extend_from_slice(&value);
    o
}
fn buffer_obj(bytes: &[u8]) -> Vec<u8> {
    let mut content = enc_int(bytes.len() as u64);
    content.extend_from_slice(bytes);
    wrap_pkg(&[0x11], &content)
}
fn create_byte_field(buf: Vec<u8>, off: Vec<u8>, name: &[u8; 4]) -> Vec<u8> {
    let mut o = vec![0x8C];
    o.extend_from_slice(&buf);
    o.extend_from_slice(&off);
    o.extend_from_slice(name);
    o
}
fn create_qword_field(buf: Vec<u8>, off: Vec<u8>, name: &[u8; 4]) -> Vec<u8> {
    let mut o = vec![0x8F];
    o.extend_from_slice(&buf);
    o.extend_from_slice(&off);
    o.extend_from_slice(name);
    o
}
fn concat_res(a: Vec<u8>, b: Vec<u8>, t: Vec<u8>) -> Vec<u8> {
    let mut o = vec![0x84];
    o.extend_from_slice(&a);
    o.extend_from_slice(&b);
    o.extend_from_slice(&t);
    o
}
fn helper_call(buf: Vec<u8>, start: Vec<u8>, count: u64) -> Vec<u8> {
    let mut o = Vec::new();
    o.extend_from_slice(&HELPER_SEG);
    o.extend_from_slice(&buf);
    o.extend_from_slice(&start);
    o.extend_from_slice(&enc_int(count));
    o
}

/// Build the 46-byte ACPI QWordMemory address-space descriptor for
/// `[base, base+len)`. Layout per ACPI 6.4 §6.4.3.5.2:
/// tag 0x8A, u16 len 0x2B, ResourceType 0 (memory), GeneralFlags 0x0C,
/// TypeSpecificFlags 0x03, Granularity 0, Min=base, Max=base+len-1,
/// Translation 0, Length=len.
pub fn qword_memory_descriptor(base: u64, len: u64) -> Result<[u8; QWORD_DESC_LEN], WidenError> {
    if len == 0 {
        return Err(WidenError::Window(WindowReason::ZeroLength));
    }
    let limit = base
        .checked_add(len - 1)
        .ok_or(WidenError::Window(WindowReason::Overflow))?;
    let mut d = [0u8; QWORD_DESC_LEN];
    d[0] = 0x8A;
    d[1] = QWORD_RESOURCE_LEN;
    d[2] = 0x00; // u16 length high byte
    d[3] = 0x00; // ResourceType: memory
    d[4] = QWORD_GEN_FLAGS;
    d[5] = QWORD_SPEC_FLAGS;
    d[14..22].copy_from_slice(&base.to_le_bytes());
    d[22..30].copy_from_slice(&limit.to_le_bytes());
    // d[6..14] granularity and d[30..38] translation stay zero.
    d[38..46].copy_from_slice(&len.to_le_bytes());
    Ok(d)
}

/// Resource buffer bytes for `WWIN`: 46-byte descriptor + EndTag (0x79)
/// with the two's-complement checksum over descriptor + 0x79.
pub fn window_resource_buffer(base: u64, len: u64) -> Result<[u8; QWORD_DESC_LEN + 2], WidenError> {
    let desc = qword_memory_descriptor(base, len)?;
    let mut out = [0u8; QWORD_DESC_LEN + 2];
    out[..QWORD_DESC_LEN].copy_from_slice(&desc);
    out[QWORD_DESC_LEN] = 0x79;
    let s = acpi_sum(&out[..QWORD_DESC_LEN + 1]);
    out[QWORD_DESC_LEN + 1] = s.wrapping_neg();
    Ok(out)
}

/// Build the complete SSDT (header + Scope AML) for `\_SB.<bus_name>`.
pub fn build_ssdt(bus_name: [u8; 4], base: u64, len: u64) -> Result<Vec<u8>, WidenError> {
    if !valid_name_seg(&bus_name) || bus_name == SB_SEG {
        return Err(WidenError::Ssdt("invalid bus name segment"));
    }
    if len == 0 {
        return Err(WidenError::Window(WindowReason::ZeroLength));
    }
    if base < FOUR_GIB {
        return Err(WidenError::Window(WindowReason::NotAbove4G));
    }
    if base % WINDOW_ALIGN != 0 || len % WINDOW_ALIGN != 0 {
        return Err(WidenError::Window(WindowReason::NotAligned));
    }
    let limit = base
        .checked_add(len - 1)
        .ok_or(WidenError::Window(WindowReason::Overflow))?;

    let wwin = window_resource_buffer(base, len)?;
    let mut scope_body = Vec::new();

    // Name (WWIN, Buffer (48) { QWordMemory descriptor + EndTag })
    scope_body.extend_from_slice(&name_obj(&WINDOW_SEG, buffer_obj(&wwin)));

    // Helper method: <helper>(buf, start, count) -> OR of count bytes
    //   Local0 = 0; Local1 = Arg2;
    //   While (Local1) { Local1--; Local0 |= DerefOf (Arg0 [Arg1 + Local1]) }
    //   Return (Local0)
    {
        let mut hb = Vec::new();
        hb.extend_from_slice(&store(enc_int(0), local(0)));
        hb.extend_from_slice(&store(arg(2), local(1)));
        let mut wbody = Vec::new();
        wbody.extend_from_slice(&[0x76, 0x61]); // Decrement (Local1)
        let idx = add(arg(1), local(1), null_tgt());
        let byte = deref(index(arg(0), idx, null_tgt()));
        wbody.extend_from_slice(&or(local(0), byte, local(0)));
        hb.extend_from_slice(&while_stmt(local(1), wbody));
        hb.extend_from_slice(&ret(local(0)));
        scope_body.extend_from_slice(&method_obj(&HELPER_SEG, 0x0B, hb)); // 3 args, serialized
    }

    // _CRS method: Local0 = WCRS; Local1 = 0;
    // While (Local1 < SizeOf (Local0)) { Local2 = tag; ... }
    {
        let l0 = local(0);
        let l1 = local(1);
        let l2 = local(2);

        // Byte read: DerefOf (Index (Local0, Add (Local1, off), Null))
        let byte_at = |off: u64| -> Vec<u8> {
            let idx = if off == 0 {
                l1.clone()
            } else {
                add(l1.clone(), enc_int(off), null_tgt())
            };
            deref(index(l0.clone(), idx, null_tgt()))
        };
        let or_bytes = |off: u64, count: u64| -> Vec<u8> {
            let start = if off == 0 {
                l1.clone()
            } else {
                add(l1.clone(), enc_int(off), null_tgt())
            };
            helper_call(l0.clone(), start, count)
        };

        let mut cb = Vec::new();
        cb.extend_from_slice(&store(OLD_CRS_SEG.to_vec(), l0.clone()));
        cb.extend_from_slice(&store(enc_int(0), l1.clone()));

        let mut while_body = Vec::new();
        let idx_cur = index(l0.clone(), l1.clone(), null_tgt());
        while_body.extend_from_slice(&store(deref(idx_cur), l2.clone()));
        // If (Local2 == 0x79) { Break }
        while_body.extend_from_slice(&if_stmt(
            equal(l2.clone(), enc_int(0x79)),
            vec![0xA5],
        ));

        // Start of a 64-bit memory descriptor?
        let mut big_checks = Vec::new();
        big_checks.extend_from_slice(&if_stmt(
            equal(l2.clone(), enc_int(0x8A)),
            {
                let mut c8a = Vec::new();
                // Bounds guard: Local1 + 45 < SizeOf (Local0) ensures the
                // full 46-byte descriptor (and field creation below) is in range.
                let bounds = less(
                    add(l1.clone(), enc_int(45), null_tgt()),
                    size_of(l0.clone()),
                );
                let mut inner = Vec::new();
                inner.extend_from_slice(&if_stmt(
                    equal(byte_at(1), enc_int(QWORD_RESOURCE_LEN as u64)),
                    if_stmt(
                        equal(byte_at(2), enc_int(0)),
                        if_stmt(
                            equal(byte_at(3), enc_int(0)),
                            {
                                // Empty (length bytes all zero) OR Min >= 4 GiB
                                // (high dword of Min non-zero).
                                let empty = lnot(or_bytes(38, 8));
                                let high_min = or_bytes(18, 4);
                                let cond = lor(empty, high_min);
                                let mut fill = Vec::new();
                                fill.extend_from_slice(&create_byte_field(
                                    l0.clone(),
                                    add(l1.clone(), enc_int(4), null_tgt()),
                                    &FLD_GEN_FLAGS,
                                ));
                                fill.extend_from_slice(&create_byte_field(
                                    l0.clone(),
                                    add(l1.clone(), enc_int(5), null_tgt()),
                                    &FLD_SPEC_FLAGS,
                                ));
                                fill.extend_from_slice(&create_qword_field(
                                    l0.clone(),
                                    add(l1.clone(), enc_int(6), null_tgt()),
                                    &FLD_GRAN,
                                ));
                                fill.extend_from_slice(&create_qword_field(
                                    l0.clone(),
                                    add(l1.clone(), enc_int(14), null_tgt()),
                                    &FLD_MIN,
                                ));
                                fill.extend_from_slice(&create_qword_field(
                                    l0.clone(),
                                    add(l1.clone(), enc_int(22), null_tgt()),
                                    &FLD_MAX,
                                ));
                                fill.extend_from_slice(&create_qword_field(
                                    l0.clone(),
                                    add(l1.clone(), enc_int(30), null_tgt()),
                                    &FLD_TRANS,
                                ));
                                fill.extend_from_slice(&create_qword_field(
                                    l0.clone(),
                                    add(l1.clone(), enc_int(38), null_tgt()),
                                    &FLD_LEN,
                                ));
                                fill.extend_from_slice(&store(
                                    enc_int(QWORD_GEN_FLAGS as u64),
                                    FLD_GEN_FLAGS.to_vec(),
                                ));
                                fill.extend_from_slice(&store(
                                    enc_int(QWORD_SPEC_FLAGS as u64),
                                    FLD_SPEC_FLAGS.to_vec(),
                                ));
                                fill.extend_from_slice(&store(enc_int(0), FLD_GRAN.to_vec()));
                                fill.extend_from_slice(&store(enc_int(base), FLD_MIN.to_vec()));
                                fill.extend_from_slice(&store(
                                    enc_int(limit),
                                    FLD_MAX.to_vec(),
                                ));
                                fill.extend_from_slice(&store(enc_int(0), FLD_TRANS.to_vec()));
                                fill.extend_from_slice(&store(enc_int(len), FLD_LEN.to_vec()));
                                fill.extend_from_slice(&ret(l0.clone()));
                                if_stmt(cond, fill)
                            },
                        ),
                    ),
                ));
                c8a.extend_from_slice(&if_stmt(bounds, inner));
                c8a
            },
        ));
        while_body.extend_from_slice(&big_checks);

        // Advance Local1 by the descriptor length.
        // Large item: Local1 += u16(Local1+1) + 3
        let large_len = or(byte_at(1), shl(byte_at(2), enc_int(8), null_tgt()), null_tgt());
        let large_step = add(large_len, enc_int(3), null_tgt());
        let adv_large = add(l1.clone(), large_step, l1.clone());
        // Small item: Local1 += (Local2 & 7) + 1
        let small_step = add(and(l2.clone(), enc_int(7), null_tgt()), enc_int(1), null_tgt());
        let adv_small = add(l1.clone(), small_step, l1.clone());
        // If (Local2 & 0x80) { advance large } Else { advance small }
        let test_hi = and(l2.clone(), enc_int(0x80), null_tgt());
        let mut branch = if_stmt(test_hi, adv_large);
        branch.extend_from_slice(&wrap_pkg(&[0xA1], &adv_small));
        while_body.extend_from_slice(&branch);

        let loop_pred = less(l1.clone(), size_of(l0.clone()));
        cb.extend_from_slice(&while_stmt(loop_pred, while_body));
        cb.extend_from_slice(&ret(concat_res(l0.clone(), WINDOW_SEG.to_vec(), null_tgt())));
        scope_body.extend_from_slice(&method_obj(&CRS_SEG, 0x08, cb)); // 0 args, serialized
    }

    // Scope (\_SB.<bus>)
    let mut scope_content = enc_root_namestring(&[SB_SEG, bus_name]);
    scope_content.extend_from_slice(&scope_body);
    let aml = wrap_pkg(&[0x10], &scope_content);

    // SSDT header (36 bytes) + AML.
    let total = ACPI_HDR + aml.len();
    if total > MAX_TABLE {
        return Err(WidenError::Ssdt("SSDT too large"));
    }
    let mut tbl = Vec::with_capacity(total);
    tbl.extend_from_slice(b"SSDT");
    tbl.extend_from_slice(&(total as u32).to_le_bytes());
    tbl.push(2); // ACPI revision 2
    tbl.push(0); // checksum fixed below
    tbl.extend_from_slice(b"NVUEFI"); // OEM ID (6)
    tbl.extend_from_slice(b"WIDENCRS"); // OEM Table ID (8)
    tbl.extend_from_slice(&1u32.to_le_bytes()); // OEM revision
    tbl.extend_from_slice(b"NVUF"); // creator ID
    tbl.extend_from_slice(&1u32.to_le_bytes()); // creator revision
    debug_assert_eq!(tbl.len(), ACPI_HDR);
    tbl.extend_from_slice(&aml);
    fix_checksum(&mut tbl);
    if !checksum_ok(&tbl) {
        return Err(WidenError::Ssdt("checksum failed after build"));
    }
    Ok(tbl)
}

// ---------------------------------------------------------------------------
// Window / route / MTRR planning
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuRouteVendor {
    Intel,
    Amd,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AmdFabricRoute {
    /// Registered offset 0 of the data-fabric function 00:18.0 matched the
    /// memory-mapped config-space read (positive proof the config base and
    /// BDF decode are right).
    pub id_matched: bool,
    /// Enabled (control bits 0 and 1 set) routing ranges, half-open
    /// `[start, end)` formed from base `b << 16` and limit `l << 16 | 0xffff`.
    pub rw_ranges: Vec<(u64, u64)>,
}

/// Facts gathered read-only by the loader before planning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteFacts {
    pub vendor: CpuRouteVendor,
    pub physical_bits: u32,
    /// FADT Preferred PM Profile is notebook (2) or tablet (8).
    pub mobile: bool,
    /// Exclusive end of usable system memory (memory map), at least 4 GiB
    /// is applied inside the planner.
    pub memory_end: u64,
    /// Half-open occupied ranges that the window must not overlap.
    pub occupied: Vec<(u64, u64)>,
    /// Intel root complex 00:00.0 (vendor 0x8086) present and readable.
    pub intel_host_bridge: bool,
    /// Raw TOUUD value from 00:00.0 config 0xA8/0xAC.
    pub intel_touud: Option<u64>,
    /// Raw AMD TOP_MEM2 MSR 0xC001001D.
    pub amd_top_mem2: Option<u64>,
    /// GPU current window anchor, half-open `(base, end)`; used to prove
    /// the AMD routing read matches real hardware.
    pub amd_anchor: Option<(u64, u64)>,
    /// AMD data-fabric routing evidence (positive verification required).
    pub amd_fabric: Option<AmdFabricRoute>,
    /// Set when the platform already exposes a validated >4 GiB window
    /// (evaluated `_CRS` high window or a high host-bridge aperture).
    pub existing_high_window: Option<(u64, u64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MtrrPlan {
    /// All sampled MTRR types are UC (0) or WC (1): no MTRR change needed.
    UncachedOrWc,
    /// All sampled types are WB (6): PI DXE Services must mark the window
    /// UC (AddMemorySpace + SetMemorySpaceAttributes) with WB rollback.
    DxeSetUncached,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteKind {
    IntelTouud,
    AmdFabric,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowPlan {
    pub base: u64,
    pub len: u64,
    /// CPU forwarding floor the base was checked against.
    pub floor: u64,
    /// Physical-address ceiling (inclusive) the end was checked against.
    pub ceiling: u64,
    pub route: RouteKind,
    pub mtrr: MtrrPlan,
}

const TOUUD_MASK: u64 = 0x0000_007f_fff0_0000;
const TOP_MEM2_MASK: u64 = 0x0000_ffff_ff80_0000;
const INTEL_TOUUD_PLAUSIBLE_SPAN: u64 = 64 << 30;

/// Classify sampled MTRR types: all UC/WC, all WB, or refuse.
pub fn classify_mtrr(samples: &[u8]) -> Result<MtrrPlan, WindowReason> {
    if samples.is_empty() {
        return Err(WindowReason::MtrrNoSamples);
    }
    let mut all_plain = true;
    let mut all_wb = true;
    for &t in samples {
        if t > 6 {
            return Err(WindowReason::MtrrUnsupported { ty: t });
        }
        if t > 1 {
            all_plain = false;
        }
        if t != 6 {
            all_wb = false;
        }
    }
    if all_plain {
        Ok(MtrrPlan::UncachedOrWc)
    } else if all_wb {
        Ok(MtrrPlan::DxeSetUncached)
    } else {
        Err(WindowReason::MtrrMixed)
    }
}

fn covered(outer: (u64, u64), inner: (u64, u64)) -> bool {
    outer.0 <= inner.0 && inner.1 <= outer.1
}

/// Pure window decision matrix. `page_tables` is the loader's CR3/CR4
/// identity+writable walk result for `sample_addresses(base, len)`:
/// `None` = not checked (refuse), `Some(false)` = not mapped (refuse).
pub fn plan_window(
    base: u64,
    len: u64,
    facts: &RouteFacts,
    mtrr_samples: &[u8],
    page_tables: Option<bool>,
) -> Result<WindowPlan, WidenError> {
    let win_err = |r: WindowReason| WidenError::Window(r);
    if len == 0 {
        return Err(win_err(WindowReason::ZeroLength));
    }
    let end_excl = base
        .checked_add(len)
        .ok_or_else(|| win_err(WindowReason::Overflow))?;
    let end_incl = end_excl - 1;
    if base < FOUR_GIB {
        return Err(win_err(WindowReason::NotAbove4G));
    }
    if base % WINDOW_ALIGN != 0 || len % WINDOW_ALIGN != 0 {
        return Err(win_err(WindowReason::NotAligned));
    }
    if facts.mobile {
        return Err(win_err(WindowReason::Mobile));
    }
    if !(36..=52).contains(&facts.physical_bits) {
        return Err(win_err(WindowReason::InvalidPhysicalBits));
    }
    let bits = facts.physical_bits.clamp(36, 47);
    let ceiling = (1u64 << bits) - 1;
    if end_incl > ceiling {
        return Err(win_err(WindowReason::AbovePhysicalLimit { ceiling }));
    }
    if let Some(existing) = facts.existing_high_window {
        // A validated high window already exists: Stage C is not the
        // A4G-less case this research arm targets.
        let _ = existing;
        return Err(win_err(WindowReason::ExistingHighWindow));
    }
    let occupied = facts
        .occupied
        .iter()
        .copied()
        .find(|&(s, e)| s < e && base < e && s < end_excl);
    if let Some((s, e)) = occupied {
        return Err(win_err(WindowReason::OverlapsOccupied { start: s, end: e }));
    }
    match page_tables {
        None => return Err(win_err(WindowReason::PageTablesNotChecked)),
        Some(false) => return Err(win_err(WindowReason::PageTablesNotMapped)),
        Some(true) => {}
    }

    let (floor, route) = match facts.vendor {
        CpuRouteVendor::Other => return Err(win_err(WindowReason::UnsupportedCpu)),
        CpuRouteVendor::Intel => {
            if !facts.intel_host_bridge {
                return Err(win_err(WindowReason::NoIntelHostBridge));
            }
            let raw = facts
                .intel_touud
                .ok_or_else(|| win_err(WindowReason::IntelTouudUnreadable))?;
            let touud = raw & TOUUD_MASK;
            if touud != 0 && touud < FOUR_GIB {
                // A non-zero upper-DRAM top below 4 GiB cannot be a real
                // TOUUD value; refuse rather than trusting a misread register.
                return Err(win_err(WindowReason::IntelTouudImplausible));
            }
            let mut floor = facts.memory_end.max(FOUR_GIB);
            if touud == 0 {
                // Unprogrammed TOUUD is only consistent when no memory
                // above 4 GiB is reported by the memory map.
                if facts.memory_end > FOUR_GIB {
                    return Err(win_err(WindowReason::IntelTouudImplausible));
                }
            } else if touud > floor && touud < floor + INTEL_TOUUD_PLAUSIBLE_SPAN {
                floor = touud;
            } else if touud > floor && touud >= floor + INTEL_TOUUD_PLAUSIBLE_SPAN {
                return Err(win_err(WindowReason::IntelTouudImplausible));
            } else {
                // TOUUD at or below the memory-map end: keep the more
                // conservative memory-map floor.
            }
            if base < floor {
                return Err(win_err(WindowReason::BelowMemoryEnd { floor }));
            }
            (floor, RouteKind::IntelTouud)
        }
        CpuRouteVendor::Amd => {
            let raw = facts
                .amd_top_mem2
                .ok_or_else(|| win_err(WindowReason::AmdTopMem2Unreadable))?;
            let top2 = raw & TOP_MEM2_MASK;
            if top2 > ceiling + 1 {
                return Err(win_err(WindowReason::AmdTopMem2Implausible));
            }
            if top2 != 0 && top2 < FOUR_GIB {
                return Err(win_err(WindowReason::AmdTopMem2Implausible));
            }
            if top2 == 0 && facts.memory_end > FOUR_GIB {
                return Err(win_err(WindowReason::AmdTopMem2Implausible));
            }
            let floor = facts.memory_end.max(FOUR_GIB).max(top2);
            let fabric = facts
                .amd_fabric
                .as_ref()
                .ok_or_else(|| win_err(WindowReason::AmdFabricUnverified))?;
            if !fabric.id_matched || fabric.rw_ranges.is_empty() {
                return Err(win_err(WindowReason::AmdFabricUnverified));
            }
            let anchor = facts
                .amd_anchor
                .ok_or_else(|| win_err(WindowReason::AmdFabricNoAnchor))?;
            if anchor.0 >= anchor.1
                || !fabric.rw_ranges.iter().any(|&r| covered(r, anchor))
            {
                return Err(win_err(WindowReason::AmdFabricAnchorNotRouted));
            }
            let win = (base, end_excl);
            if !fabric.rw_ranges.iter().any(|&r| covered(r, win)) {
                return Err(win_err(WindowReason::AmdFabricWindowNotRouted));
            }
            if base < floor {
                return Err(win_err(WindowReason::BelowMemoryEnd { floor }));
            }
            (floor, RouteKind::AmdFabric)
        }
    };

    let mtrr = classify_mtrr(mtrr_samples).map_err(WidenError::Window)?;
    Ok(WindowPlan {
        base,
        len,
        floor,
        ceiling,
        route,
        mtrr,
    })
}

/// Legacy fixed helper length for [`auto_window`] (64 GiB). Production
/// Stage C auto sizing no longer scales by GPU count: [`auto_layout`]
/// packs the actual per-target ReBAR demands plus sibling-relocation
/// headroom and [`auto_window_with_len_align`] searches with the largest
/// aperture as base alignment.
pub const AUTO_WINDOW_LEN: u64 = 64 << 30;

/// Layout computed for `acpi_widen = auto` from active ReBAR targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoWindowLayout {
    /// Total packed window length (1 MiB aligned), covering every target's
    /// ReBAR demand plus its sibling-relocation headroom and alignment gaps.
    pub len: u64,
    /// Required base alignment (1 MiB aligned; production passes the
    /// largest target aperture so every target can find its aligned slot
    /// relative to the window base without rounding the window length up).
    pub base_align: u64,
}

fn align_up(value: u64, align: u64) -> Option<u64> {
    if align == 0 {
        return None;
    }
    let rem = value % align;
    if rem == 0 {
        Some(value)
    } else {
        value.checked_add(align - rem)
    }
}

/// Explicit `<select>/<advertise>` ReBAR aperture demand in bytes,
/// matching the Stage B planner: the larger of `1 MiB << select` (the
/// loader's "0 = side not written" still carries the same 1 MiB floor as
/// Stage B's select_size) and the advertised top `1 MiB << (advertise + 6)`
/// when `advertise > 0`. Returns None outside the stage-B index domain or
/// for a non-power-of-two/unaligned result.
pub fn pair_demand_bytes(select: u32, advertise: u32) -> Option<u64> {
    if (select == 0 && advertise == 0) || select > 43 || advertise > 15 {
        return None;
    }
    let select_size = 1u64.checked_shl(20 + select)?;
    let adv_size = if advertise > 0 {
        let top_idx = advertise + 6;
        if top_idx > 43 {
            return None;
        }
        1u64.checked_shl(20 + top_idx)?
    } else {
        0
    };
    let demand = select_size.max(adv_size);
    (demand != 0 && demand % WINDOW_ALIGN == 0 && demand.is_power_of_two()).then_some(demand)
}

/// Compute the auto window geometry from active ReBAR targets, each
/// `(demand_bytes, sibling_headroom_bytes)`:
///
/// - each demand must be a non-zero power-of-two multiple of 1 MiB (the
///   ReBAR aperture rung actually advertised/selected);
/// - targets are packed in descending-demand order; a target reserves
///   `demand + headroom`, and the next target starts at its own
///   demand-aligned offset (so two 8 GiB cards need ~24 GiB with one
///   alignment gap, not a 128 GiB aligned slot);
/// - the window base is aligned to the largest demand only, never to the
///   whole window length, so a cramped 64 GiB high region can still host
///   multiple smaller cards.
pub fn auto_layout(targets: &[(u64, u64)]) -> Result<AutoWindowLayout, WidenError> {
    let win_err = |r: WindowReason| WidenError::Window(r);
    if targets.is_empty() {
        return Err(win_err(WindowReason::ZeroLength));
    }
    let mut slots: Vec<(u64, u64)> = Vec::with_capacity(targets.len());
    for &(demand, headroom) in targets {
        if demand == 0 || demand % WINDOW_ALIGN != 0 || !demand.is_power_of_two() {
            return Err(win_err(WindowReason::NotAligned));
        }
        let headroom = align_up(headroom, WINDOW_ALIGN)
            .ok_or_else(|| win_err(WindowReason::Overflow))?;
        slots.push((demand, headroom));
    }
    slots.sort_by(|a, b| b.0.cmp(&a.0));
    let mut cursor: u64 = 0;
    let mut base_align: u64 = WINDOW_ALIGN;
    for (demand, headroom) in slots {
        base_align = base_align.max(demand);
        let start = align_up(cursor, demand).ok_or_else(|| win_err(WindowReason::Overflow))?;
        let span = demand
            .checked_add(headroom)
            .ok_or_else(|| win_err(WindowReason::Overflow))?;
        cursor = start
            .checked_add(span)
            .ok_or_else(|| win_err(WindowReason::Overflow))?;
    }
    let len = align_up(cursor, WINDOW_ALIGN).ok_or_else(|| win_err(WindowReason::Overflow))?;
    if len == 0 {
        return Err(win_err(WindowReason::ZeroLength));
    }
    Ok(AutoWindowLayout { len, base_align })
}

/// Legacy fixed 64 GiB helper for [`auto_window`] (host tests / manual
/// style callers). Production Stage C uses [`auto_layout`] +
/// [`auto_window_with_len_align`].
#[allow(dead_code)] // host tests use it; production path passes explicit layout
pub fn auto_window(facts: &RouteFacts) -> Result<(u64, u64), WidenError> {
    auto_window_with_len(facts, AUTO_WINDOW_LEN)
}

/// Length-parameterized helper for `auto_window` with `len`-aligned base
/// (legacy single-window behavior; host tests / fixed-length callers).
pub fn auto_window_with_len(facts: &RouteFacts, len: u64) -> Result<(u64, u64), WidenError> {
    auto_window_with_len_align(facts, len, len)
}

/// Auto-window search for `len` bytes with an independent `base_align`
/// (non-zero multiple of 1 MiB). Uses the same route/floor/ceiling/
/// occupancy rules as [`plan_window`]. The returned window is sampled and
/// validated again by the caller with the real page-table and MTRR
/// evidence before any write. Placement starts at the first
/// `base_align`-aligned address at or above the memory-map end; a higher
/// TOUUD/TOP_MEM2 floor is learned from the planner error and the search
/// jumps there. Occupied ranges and uncovered AMD data-fabric ranges
/// advance to the next `base_align`-aligned boundary at/after the end of
/// the rejected candidate.
pub fn auto_window_with_len_align(
    facts: &RouteFacts,
    len: u64,
    base_align: u64,
) -> Result<(u64, u64), WidenError> {
    let win_err = |r: WindowReason| WidenError::Window(r);
    if len == 0 {
        return Err(win_err(WindowReason::ZeroLength));
    }
    if len % WINDOW_ALIGN != 0 {
        return Err(win_err(WindowReason::NotAligned));
    }
    if base_align == 0 || base_align % WINDOW_ALIGN != 0 {
        return Err(win_err(WindowReason::NotAligned));
    }
    if !(36..=52).contains(&facts.physical_bits) {
        return Err(win_err(WindowReason::InvalidPhysicalBits));
    }
    let bits = facts.physical_bits.clamp(36, 47);
    let ceiling = (1u64 << bits) - 1;
    let mut floor = facts.memory_end.max(FOUR_GIB);
    let mut base =
        align_up(floor, base_align).ok_or_else(|| win_err(WindowReason::Overflow))?;
    loop {
        let end_incl = match base.checked_add(len - 1) {
            Some(v) => v,
            None => return Err(win_err(WindowReason::Overflow)),
        };
        if end_incl > ceiling {
            return Err(win_err(WindowReason::AutoNoWindow { floor, ceiling, len }));
        }
        // Synthetic MTRR/page-table evidence: auto search only picks the
        // geometric/route candidate; the real checks run on the chosen
        // window in run_if_armed before any write.
        match plan_window(base, len, facts, &[0], Some(true)) {
            Ok(_) => return Ok((base, len)),
            Err(WidenError::Window(WindowReason::BelowMemoryEnd { floor: f })) => {
                if f > floor {
                    floor = f;
                }
                let next =
                    align_up(f, base_align).ok_or_else(|| win_err(WindowReason::Overflow))?;
                base = if next > base {
                    next
                } else {
                    let after = base
                        .checked_add(len)
                        .ok_or_else(|| win_err(WindowReason::Overflow))?;
                    align_up(after, base_align)
                        .ok_or_else(|| win_err(WindowReason::Overflow))?
                };
            }
            Err(WidenError::Window(WindowReason::OverlapsOccupied { .. }))
            | Err(WidenError::Window(WindowReason::AmdFabricWindowNotRouted)) => {
                let after = base
                    .checked_add(len)
                    .ok_or_else(|| win_err(WindowReason::Overflow))?;
                base = align_up(after, base_align)
                    .ok_or_else(|| win_err(WindowReason::Overflow))?;
            }
            Err(e) => return Err(e),
        }
    }
}

/// Uniform sample addresses covering `[base, base+len)`, used for the
/// page-table walk and MTRR checks (max 66 points; step at least 64 MiB).
pub fn sample_addresses(base: u64, len: u64) -> Vec<u64> {
    if len == 0 {
        return Vec::new();
    }
    let Some(end) = base.checked_add(len - 1) else {
        return Vec::new();
    };
    let dense = 64u64 << 20;
    let per_slot = len / 64;
    let step = if per_slot > dense { per_slot } else { dense };
    let step = step.max(1);
    let mut out = Vec::new();
    let mut off = 0u64;
    while out.len() < 65 {
        let Some(at) = base.checked_add(off) else {
            break;
        };
        if at > end {
            break;
        }
        out.push(at);
        let Some(next) = off.checked_add(step) else {
            break;
        };
        if next >= len {
            break;
        }
        off = next;
    }
    if out.last() != Some(&end) {
        out.push(end);
    }
    out
}
