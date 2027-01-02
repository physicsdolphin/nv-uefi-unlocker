//! Static `_CRS` locator over raw DSDT/SSDT bytes.
//!
//! This is deliberately *not* an AML interpreter. It finds a `_CRS`
//! object, tells whether it is a static `Name(_CRS, ResourceTemplate)`
//! or a `Method(_CRS)`, and decodes the buffer when it is static. The
//! bench evidence matters here: the Z170-A DSDT implements `PCI0._CRS`
//! as a Method that mutates `BUF0`, so a raw-template parser can
//! under-report the above-4G aperture. The loader therefore treats this
//! module as a *hint*; config-space bridge windows are authoritative.
//!
//! `Confidence::Low` (Method / no resources / no root-bridge `_HID`)
//! must never authorize a write or an enforcement downgrade. The static
//! template parser is heuristic (no AML evaluation, no max/memory-map/OSYS
//! validation), so it caps every result at `Medium`; `High` is reserved
//! for the loader's validated `_CRS` evaluator.

use alloc::vec::Vec;

use crate::desc::{parse_template_checked, MemKind, Resource};
use crate::{Window, FOUR_GIB};

/// How much a `_CRS` result can be trusted.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Confidence {
    Low,
    Medium,
    High,
}

/// One decoded `_CRS` candidate.
#[derive(Clone, Debug)]
pub struct CrsFind {
    pub resources: Vec<Resource>,
    pub confidence: Confidence,
    pub method: bool,
    pub has_root_hid: bool,
    /// False when the static template was truncated, had no two-byte
    /// EndTag, or contained a malformed descriptor. The decoded prefix
    /// stays in `resources` for diagnostics only.
    pub template_clean: bool,
    pub offset: usize,
    pub score: i32,
}

/// Root-bridge EISAIDs in AML DWord encoding (little-endian u32).
const PNP0A03: u32 = 0x030A_D041;
const PNP0A08: u32 = 0x080A_D041;

fn find_all(hay: &[u8], needle: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    if needle.is_empty() || hay.len() < needle.len() {
        return out;
    }
    let mut i = 0usize;
    while i + needle.len() <= hay.len() {
        if &hay[i..i + needle.len()] == needle {
            out.push(i);
        }
        i += 1;
    }
    out
}

/// AML PkgLength: returns (package length, encoded bytes).
/// Per ACPI §20.2.4, multi-byte PkgLength reserves bits [5:4] as 0.
fn pkg_length(b: &[u8], at: usize) -> Option<(usize, usize)> {
    let b0 = *b.get(at)?;
    let n = (b0 >> 6) as usize;
    if n == 0 {
        return Some(((b0 & 0x3F) as usize, 1));
    }
    if (b0 & 0x30) != 0 {
        return None;
    }
    let mut v = (b0 & 0x0F) as usize;
    for i in 0..n {
        let x = *b.get(at + 1 + i)? as usize;
        v |= x << (4 + 8 * i);
    }
    Some((v, 1 + n))
}

/// AML integer constant per ACPI §20.2.3 (BufferSize is a TermArg, usually
/// a constant). Bytes `0x02..=0x3F` are NOT small integers in AML — treating
/// them as literals mis-parses `NameSeg` / path prefixes in dynamic buffers.
fn aml_integer(b: &[u8], at: usize) -> Option<(usize, usize)> {
    let b0 = *b.get(at)?;
    match b0 {
        0x00 => Some((0, 1)), // ZeroOp
        0x01 => Some((1, 1)), // OneOp
        0x0A => Some((*b.get(at + 1)? as usize, 2)), // BytePrefix
        0x0B => {
            let v = u16::from_le_bytes(b.get(at + 1..at + 3)?.try_into().ok()?);
            Some((v as usize, 3))
        }
        0x0C => {
            let v = u32::from_le_bytes(b.get(at + 1..at + 5)?.try_into().ok()?);
            Some((v as usize, 5))
        }
        0x0E => {
            let v = u64::from_le_bytes(b.get(at + 1..at + 9)?.try_into().ok()?);
            Some((usize::try_from(v).ok()?, 9))
        }
        _ => None,
    }
}

fn root_hid_near(table: &[u8], at: usize) -> bool {
    let lo = at.saturating_sub(4096);
    let hi = (at + 4096).min(table.len());
    let slice = &table[lo..hi];
    let mut found = false;
    for w in slice.windows(4) {
        let v = u32::from_le_bytes(w.try_into().unwrap());
        if v == PNP0A03 || v == PNP0A08 {
            found = true;
            break;
        }
    }
    found
}

fn parse_buffer_at(table: &[u8], bufpos: usize) -> Option<(Vec<Resource>, bool)> {
    let (pkg, plen) = pkg_length(table, bufpos + 1)?;
    let pkg_end = bufpos
        .checked_add(1)?
        .checked_add(pkg)?
        .min(table.len());
    let data = bufpos.checked_add(1)?.checked_add(plen)?;
    if data >= pkg_end {
        return None;
    }
    // Preferred shape: BufferSize term, then exactly that many bytes.
    if let Some((size, ilen)) = aml_integer(table, data) {
        let start = data.checked_add(ilen)?;
        let end = start.checked_add(size)?.min(pkg_end);
        if end > start {
            let parsed = parse_template_checked(&table[start..end]);
            if !parsed.resources.is_empty() {
                return Some((parsed.resources, parsed.clean));
            }
        }
    }
    // Fallback: the whole package body (some firmware/tools omit the
    // size term or encode it unusually).
    let parsed = parse_template_checked(&table[data..pkg_end]);
    if parsed.resources.is_empty() {
        None
    } else {
        Some((parsed.resources, parsed.clean))
    }
}

fn candidate_at(table: &[u8], pos: usize) -> Option<CrsFind> {
    // `Method(_CRS, ...)` has the MethodOp at q and the NameString at
    // `q + 1 + pkg_length_bytes`; `Name(_CRS, ...)` has the NameOp
    // immediately before the NameString (simple 4-byte name) or earlier
    // when the name is a prefixed path (`\_SB.PCI0._CRS`).
    let mut method = false;
    for back in 1..=10usize {
        if pos < back {
            break;
        }
        let q = pos - back;
        if table[q] == 0x14 {
            if let Some((_, plen)) = pkg_length(table, q + 1) {
                if q + 1 + plen == pos {
                    method = true;
                    break;
                }
            }
        }
    }
    let is_name = !method
        && ((pos >= 1 && table[pos - 1] == 0x08)
            || (1..=40usize).any(|back| pos >= back && table[pos - back] == 0x08));

    // Find the first BufferOp within a short window after the name.
    let mut resources = Vec::new();
    let mut found_buf = false;
    let mut template_clean = true;
    let hi = (pos + 4 + 96).min(table.len());
    for p in pos + 4..hi {
        if table[p] == 0x11 {
            if let Some((r, clean)) = parse_buffer_at(table, p) {
                resources = r;
                template_clean = clean;
                found_buf = true;
                break;
            }
        }
    }

    let has_root_hid = root_hid_near(table, pos);
    let has_64bit_prefetch = resources
        .iter()
        .any(|r| r.bits64 && r.prefetch && r.res_type == crate::desc::ResType::Memory);
    let has_bus = resources.iter().any(|r| r.is_bus());
    let confidence = if method || !is_name || !found_buf || !template_clean {
        Confidence::Low
    } else if has_root_hid || !resources.is_empty() {
        // Static template parsing can never prove the other validation
        // inputs (prefetchable flag, max consistency, memory-map safety),
        // so it is capped at Medium and cannot authorize Stage B writes.
        Confidence::Medium
    } else {
        Confidence::Low
    };
    let score = (if method { -10 } else { 0 })
        + (if is_name { 2 } else { 0 })
        + (if has_root_hid { 4 } else { 0 })
        + (if has_64bit_prefetch { 2 } else { 0 })
        + (if has_bus { 1 } else { 0 })
        + if resources.is_empty() { -2 } else { 1 };

    Some(CrsFind {
        resources,
        confidence,
        method,
        has_root_hid,
        template_clean,
        offset: pos,
        score,
    })
}

/// Find the best static `_CRS` candidate in one ACPI table. `want_bus`
/// prefers a candidate whose bus-number descriptor covers that bus.
pub fn best_static_crs(table: &[u8], want_bus: Option<u8>) -> Option<CrsFind> {
    let positions = find_all(table, b"_CRS");
    let mut best: Option<CrsFind> = None;
    for pos in positions {
        let Some(mut c) = candidate_at(table, pos) else {
            continue;
        };
        if let Some(bus) = want_bus {
            let covered = c.resources.iter().any(|r| {
                r.is_bus()
                    && r.len > 0
                    && (r.base..=r.base.saturating_add(r.len - 1)).contains(&(bus as u64))
            });
            if covered {
                c.score += 8;
            } else if c.resources.iter().any(|r| r.is_bus()) {
                c.score -= 4;
            }
        }
        let better = match &best {
            None => true,
            Some(b) => (c.confidence, c.score) > (b.confidence, b.score),
        };
        if better {
            best = Some(c);
        }
    }
    best
}

/// Convenience: the 64-bit prefetchable memory windows of a candidate.
pub fn prefetch64_windows(r: &CrsFind) -> Vec<Window> {
    r.resources
        .iter()
        .filter(|x| {
            x.res_type == crate::desc::ResType::Memory
                && x.mem == MemKind::Prefetch
                && x.bits64
                && x.len > 0
        })
        .filter_map(|x| Window::from_start_len(x.base, x.len))
        .collect()
}

/// Whether a candidate exposes any window at or above 4 GiB.
pub fn has_above_4g(r: &CrsFind) -> bool {
    r.resources
        .iter()
        .any(|x| x.is_memory() && x.len > 0 && x.base.saturating_add(x.len) > FOUR_GIB)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_end_tag(v: &mut Vec<u8>) {
        v.push(0x79);
        let sum = v.iter().fold(0u8, |a, &b| a.wrapping_add(b));
        v.push(0u8.wrapping_sub(sum));
    }

    fn qword_mem(base: u64, len: u64) -> Vec<u8> {
        let mut v = alloc::vec![0u8; 46];
        v[0] = 0x8A;
        v[1..3].copy_from_slice(&43u16.to_le_bytes());
        v[3] = 0;
        v[4] = 0;
        v[5] = 0x06; // cacheable prefetchable
        v[14..22].copy_from_slice(&base.to_le_bytes());
        v[22..30].copy_from_slice(&(base + len - 1).to_le_bytes());
        v[38..46].copy_from_slice(&len.to_le_bytes());
        v
    }

    /// AML PkgLength bytes for a package whose body is `body_len` bytes.
    fn pkg_bytes(body_len: usize) -> Vec<u8> {
        // The package length counts the PkgLength bytes themselves plus
        // the body. Two-byte form covers up to 0xFFF.
        let total = body_len + 1;
        if total < 64 {
            return alloc::vec![total as u8];
        }
        let total = body_len + 2;
        assert!(total < 0x1000);
        alloc::vec![0x40 | ((total & 0x0F) as u8), ((total >> 4) & 0xFF) as u8]
    }

    fn name_crs(template: &[u8]) -> Vec<u8> {
        // 08 "_CRS" 11 <pkg> <size> <template> using spec-valid AML integer
        // encoding (ZeroOp/OneOp/BytePrefix).
        let mut body = Vec::new();
        if template.len() <= 1 {
            body.push(template.len() as u8);
        } else {
            assert!(template.len() <= 0xFF);
            body.extend_from_slice(&[0x0A, template.len() as u8]);
        }
        body.extend_from_slice(template);
        let mut v = alloc::vec![0x08, 0x5F, 0x43, 0x52, 0x53, 0x11];
        v.extend_from_slice(&pkg_bytes(body.len()));
        v.extend_from_slice(&body);
        v
    }

    fn with_root_hid(mut body: Vec<u8>) -> Vec<u8> {
        // Name(_HID, EisaId("PNP0A08")): 08 "_HID" 0C 41 D0 0A 08
        let mut v = alloc::vec![0x08, 0x5F, 0x48, 0x49, 0x44, 0x0C, 0x41, 0xD0, 0x0A, 0x08];
        v.append(&mut body);
        v
    }

    #[test]
    fn static_name_with_root_hid_is_capped_at_medium() {
        let mut template = qword_mem(0x6000_0000_0, 0x8000_0000);
        push_end_tag(&mut template);
        let table = with_root_hid(name_crs(&template));
        let f = best_static_crs(&table, None).unwrap();
        assert_eq!(f.confidence, Confidence::Medium);
        assert!(!f.method);
        assert_eq!(prefetch64_windows(&f).len(), 1);
        assert!(has_above_4g(&f));
    }

    #[test]
    fn static_malformed_template_keeps_prefix_but_drops_to_low() {
        // Complete descriptor with a truncated tail and no EndTag: the
        // prefix stays for diagnostics, confidence closes to Low.
        let mut template = qword_mem(0x6000_0000_0, 0x8000_0000);
        template.extend_from_slice(&[0x8A, 0x05]);
        let table = with_root_hid(name_crs(&template));
        let f = best_static_crs(&table, None).unwrap();
        assert_eq!(f.confidence, Confidence::Low);
        assert_eq!(prefetch64_windows(&f).len(), 1);
        // A producer bridge's nonzero Translation is valid (ACPI 6.4
        // 6.4.3.5.1): it shifts _MIN/_MAX to primary-side addresses and
        // keeps the template clean.
        let mut trans = qword_mem(0x6000_0000_0, 0x8000_0000);
        trans[30..38].copy_from_slice(&0x1000_0000u64.to_le_bytes());
        push_end_tag(&mut trans);
        let table = with_root_hid(name_crs(&trans));
        let f = best_static_crs(&table, None).unwrap();
        assert!(f.template_clean);
        assert_eq!(f.confidence, Confidence::Medium);
        assert_eq!(prefetch64_windows(&f)[0].start, 0x6100_0000_0);
    }

    #[test]
    fn method_crs_is_low_confidence_and_not_evaluated() {
        let template = qword_mem(0x6000_0000_0, 0x8000_0000);
        // BufferOp body = BytePrefix size + template bytes.
        let mut buf_body = alloc::vec![0x0A, template.len() as u8];
        buf_body.extend_from_slice(&template);
        let mut buf_obj = alloc::vec![0x11];
        buf_obj.extend_from_slice(&pkg_bytes(buf_body.len()));
        buf_obj.extend_from_slice(&buf_body);
        // Method body = NameString "_CRS" + MethodFlags + TermList.
        let mut method_body = alloc::vec![0x5F, 0x43, 0x52, 0x53, 0x00];
        method_body.extend_from_slice(&buf_obj);
        let mut table = with_root_hid(alloc::vec![0x14]);
        table.extend_from_slice(&pkg_bytes(method_body.len()));
        table.extend_from_slice(&method_body);
        let f = best_static_crs(&table, None).unwrap();
        assert!(f.method);
        assert_eq!(f.confidence, Confidence::Low);
    }

    #[test]
    fn aml_integer_rejects_non_integer_opcodes_and_accepts_qword_prefix() {
        assert_eq!(aml_integer(&[0x00], 0), Some((0, 1)));
        assert_eq!(aml_integer(&[0x01], 0), Some((1, 1)));
        assert_eq!(aml_integer(&[0x0A, 0x2E], 0), Some((0x2E, 2)));
        assert_eq!(aml_integer(&[0x0B, 0x34, 0x12], 0), Some((0x1234, 3)));
        assert_eq!(aml_integer(&[0x0C, 0x78, 0x56, 0x34, 0x12], 0), Some((0x1234_5678, 5)));
        let mut qw = alloc::vec![0x0Eu8];
        qw.extend_from_slice(&0x0000_0000_0001_0000u64.to_le_bytes());
        assert_eq!(aml_integer(&qw, 0), Some((0x1_0000, 9)));

        // Non-integer AML bytes (e.g. DualNamePrefix 0x2E, digits 0x30..0x39, 0x3F)
        // must never be mis-parsed as literal buffer sizes.
        for bad in [0x02u8, 0x2E, 0x2F, 0x30, 0x39, 0x3F] {
            assert_eq!(aml_integer(&[bad, 0x00], 0), None, "byte={bad:#04x}");
        }

        // Multi-byte PkgLength with reserved bits [5:4] set must be rejected.
        assert_eq!(pkg_length(&[0x40 | 0x10, 0x02], 0), None);
        assert_eq!(pkg_length(&[0x40 | 0x20, 0x02], 0), None);
        assert_eq!(pkg_length(&[0x40 | 0x02, 0x01], 0), Some((0x12, 2)));
    }

    #[test]
    fn bus_match_prefers_the_right_root() {
        let mut t0 = qword_mem(0x1000_0000, 0x1000_0000);
        push_end_tag(&mut t0);
        let a = with_root_hid(name_crs(&t0));
        let mut t1 = qword_mem(0x6000_0000_0, 0x8000_0000);
        // WordBusNumber descriptor: 0x88, len 13, type=2, ..., min 0, len 0x100.
        let mut bus = alloc::vec![0u8; 16];
        bus[0] = 0x88;
        bus[1..3].copy_from_slice(&13u16.to_le_bytes());
        bus[3] = 2;
        bus[5] = 0;
        bus[6..8].copy_from_slice(&0u16.to_le_bytes());
        bus[8..10].copy_from_slice(&0u16.to_le_bytes());
        bus[14..16].copy_from_slice(&0x100u16.to_le_bytes());
        t1.extend_from_slice(&bus);
        push_end_tag(&mut t1);
        let b = with_root_hid(name_crs(&t1));
        let mut table = a;
        table.extend_from_slice(&b);
        let f = best_static_crs(&table, Some(0)).unwrap();
        assert!(f.resources.iter().any(|r| r.is_bus()));
        assert_eq!(f.confidence, Confidence::Medium);
    }
}
