//! ACPI resource-template and EFI address-space descriptor decoding.
//!
//! Two layouts share the same idea but differ in field width:
//!
//! - ACPI resource templates (DSDT/SSDT `_CRS`):
//!   - `0x85` 32-bit Memory Range, `0x86` 32-bit Fixed Memory Range,
//!     `0x87` DWord Address Space, `0x88` Word Address Space,
//!     `0x8A` QWord Address Space, `0x81` 24-bit Memory Range, `0x79` EndTag.
//!   - Address-space fields: granularity/min/max/translation/length, at
//!     8/4/2 bytes depending on the tag.
//! - EFI `EFI_ACPI_ADDRESS_SPACE_DESCRIPTOR` (PciIo GetBarAttributes):
//!   always the 46-byte QWord-shaped layout, tag `0x8A` or `0x87`.
//!
//! The prefetchable bit lives in the memory type-specific flags [2:1]
//! (`CACHEABLE_PREFETCHABLE = 3 << 1`), not in the tag. `AddrRangeMax`
//! (the alignment field) is preserved - the old loader parser dropped it.

use alloc::vec::Vec;

/// Large-item tags we decode.
pub const ACPI_END_TAG: u8 = 0x79;
pub const ACPI_MEMORY24: u8 = 0x81;
pub const ACPI_MEMORY32: u8 = 0x85;
pub const ACPI_MEMORY32_FIXED: u8 = 0x86;
pub const ACPI_DWORD_ADDR: u8 = 0x87;
pub const ACPI_WORD_ADDR: u8 = 0x88;
pub const ACPI_QWORD_ADDR: u8 = 0x8A;

/// Resource type byte (address-space descriptors).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResType {
    Memory,
    Io,
    Bus,
    Other(u8),
}

/// Memory kind (only meaningful for `ResType::Memory`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MemKind {
    NonPrefetch,
    Prefetch,
}

/// One decoded memory/IO/bus descriptor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Resource {
    pub tag: u8,
    pub res_type: ResType,
    pub mem: MemKind,
    /// `AddrRangeMin` / fixed base.
    pub base: u64,
    /// `AddrLen` (0 for some bus descriptors; treat as-is).
    pub len: u64,
    /// `AddrRangeMax` / fixed end; 0 when the descriptor has no max.
    pub max: u64,
    /// Address-space granularity / fixed alignment field.
    pub gran: u64,
    /// Memory type-specific flags [2:1] == CACHEABLE_PREFETCHABLE.
    pub prefetch: bool,
    /// QWord address descriptor (64-bit decode).
    pub bits64: bool,
}

impl Resource {
    pub fn end(&self) -> u64 {
        self.base.saturating_add(self.len).saturating_sub(1)
    }

    pub fn is_memory(&self) -> bool {
        matches!(self.res_type, ResType::Memory)
    }

    pub fn is_bus(&self) -> bool {
        matches!(self.res_type, ResType::Bus)
    }
}

fn u16le(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}

fn u32le(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

fn u64le(b: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?))
}

fn prefetch_from_specific(specific: u8) -> bool {
    // ACPI 6.4.3.5.5: bits [2:1] = cacheability; 3 = cacheable+prefetchable.
    (specific >> 1) & 0x3 == 0x3
}

fn res_type_from_byte(v: u8) -> ResType {
    match v {
        0 => ResType::Memory,
        1 => ResType::Io,
        2 => ResType::Bus,
        other => ResType::Other(other),
    }
}

/// One large-item body (tag already consumed, `body` is `len` bytes).
fn parse_large(tag: u8, body: &[u8]) -> Option<Resource> {
    match tag {
        ACPI_MEMORY32 => {
            // tag,len(3) + Information(1) + BaseMin(4) + BaseMax(4) +
            // Alignment(4) + Length(4) = 20 bytes total; body starts at +3.
            let base = u32le(body, 1)? as u64;
            let max = u32le(body, 5)? as u64;
            let align = u32le(body, 9)? as u64;
            let len = u32le(body, 13)? as u64;
            Some(Resource {
                tag,
                res_type: ResType::Memory,
                mem: MemKind::NonPrefetch,
                base,
                len,
                max,
                gran: align,
                prefetch: false,
                bits64: false,
            })
        }
        ACPI_MEMORY32_FIXED => {
            // Information(1) + Base(4) + Length(4).
            let base = u32le(body, 1)? as u64;
            let len = u32le(body, 5)? as u64;
            Some(Resource {
                tag,
                res_type: ResType::Memory,
                mem: MemKind::NonPrefetch,
                base,
                len,
                max: base.saturating_add(len).saturating_sub(1),
                gran: len,
                prefetch: false,
                bits64: false,
            })
        }
        ACPI_MEMORY24 => {
            // ACPI 6.5 §6.4.3.1 (24-Bit Memory Range Descriptor):
            // Information(1) + BaseMin[23:8](2) + BaseMax[23:8](2) +
            // Alignment(2, 0 means 64 KiB) + Length[23:8](2).
            let base = (u16le(body, 1)? as u64) << 8;
            let max = (u16le(body, 3)? as u64) << 8;
            let raw_align = u16le(body, 5)? as u64;
            let align = if raw_align == 0 { 0x1_0000 } else { raw_align };
            let len = (u16le(body, 7)? as u64) << 8;
            Some(Resource {
                tag,
                res_type: ResType::Memory,
                mem: MemKind::NonPrefetch,
                base,
                len,
                max,
                gran: align,
                prefetch: false,
                bits64: false,
            })
        }
        ACPI_WORD_ADDR => {
            // ResType, GenFlag, SpecificFlag, Gran(2), Min(2), Max(2),
            // Translation(2), Len(2). ACPI 6.4 6.4.3.5.1: for a producer
            // bridge, _TRA is added to _MIN/_MAX to obtain the primary-side
            // (CPU) address. Consumers (gen bit0 = 1) are non-bridges and
            // per spec list 0; ignore a non-zero value like Linux does
            // rather than rejecting the whole template.
            let gen = *body.get(1)?;
            let res_type = res_type_from_byte(*body.first()?);
            let specific = *body.get(2)?;
            let gran = u16le(body, 3)? as u64;
            let min = u16le(body, 5)? as u64;
            let max = u16le(body, 7)? as u64;
            let trans = u16le(body, 9)? as u64;
            let len = u16le(body, 11)? as u64;
            let off = if gen & 0x01 == 0 { trans } else { 0 };
            let base = min.checked_add(off)?;
            let max = max.checked_add(off)?;
            Some(Resource {
                tag,
                res_type,
                mem: mem_kind(specific),
                base,
                len,
                max,
                gran,
                prefetch: prefetch_from_specific(specific),
                bits64: false,
            })
        }
        ACPI_DWORD_ADDR => {
            let gen = *body.get(1)?;
            let res_type = res_type_from_byte(*body.first()?);
            let specific = *body.get(2)?;
            let gran = u32le(body, 3)? as u64;
            let min = u32le(body, 7)? as u64;
            let max = u32le(body, 11)? as u64;
            let trans = u32le(body, 15)? as u64;
            let len = u32le(body, 19)? as u64;
            let off = if gen & 0x01 == 0 { trans } else { 0 };
            let base = min.checked_add(off)?;
            let max = max.checked_add(off)?;
            Some(Resource {
                tag,
                res_type,
                mem: mem_kind(specific),
                base,
                len,
                max,
                gran,
                prefetch: prefetch_from_specific(specific),
                bits64: false,
            })
        }
        ACPI_QWORD_ADDR => {
            let gen = *body.get(1)?;
            let res_type = res_type_from_byte(*body.first()?);
            let specific = *body.get(2)?;
            let gran = u64le(body, 3)?;
            let min = u64le(body, 11)?;
            let max = u64le(body, 19)?;
            let trans = u64le(body, 27)?;
            let len = u64le(body, 35)?;
            let off = if gen & 0x01 == 0 { trans } else { 0 };
            let base = min.checked_add(off)?;
            let max = max.checked_add(off)?;
            Some(Resource {
                tag,
                res_type,
                mem: mem_kind(specific),
                base,
                len,
                max,
                gran,
                prefetch: prefetch_from_specific(specific),
                bits64: true,
            })
        }
        _ => None,
    }
}

fn mem_kind(specific: u8) -> MemKind {
    if prefetch_from_specific(specific) {
        MemKind::Prefetch
    } else {
        MemKind::NonPrefetch
    }
}

/// Result of walking an ACPI resource template. `resources` keeps every
/// complete prefix descriptor that decoded; `clean` is false when the
/// template was truncated, lacked a two-byte EndTag, or contained a
/// malformed/overflowing descriptor (the prefix is still returned for
/// diagnostics, but callers must drop confidence to Low and never
/// authorize Stage B). Bridge _TRA translation offsets are applied, not
/// treated as unclean.
pub struct TemplateParse {
    pub resources: Vec<Resource>,
    pub clean: bool,
}

fn decoded_large_tag(tag: u8) -> bool {
    matches!(
        tag,
        ACPI_MEMORY24
            | ACPI_MEMORY32
            | ACPI_MEMORY32_FIXED
            | ACPI_WORD_ADDR
            | ACPI_DWORD_ADDR
            | ACPI_QWORD_ADDR
    )
}

/// Checked form of [`parse_template`]: returns the complete/decoded prefix
/// plus whether the whole template was structurally clean.
pub fn parse_template_checked(data: &[u8]) -> TemplateParse {
    let mut out = Vec::new();
    let mut clean = true;
    let mut saw_end = false;
    let mut i = 0usize;
    while i < data.len() {
        let tag = data[i];
        if tag == ACPI_END_TAG {
            // EndTag is two bytes: tag 0x79 + checksum. Real firmware and
            // iasl commonly emit checksum 0x00 without making the template
            // sum zero (the Z170-A TU106 DSDT does exactly this), and
            // Windows/Linux do not validate it. Requiring a zero-sum
            // template here drops valid `_CRS` pools to Low and falsely
            // refuses Stage B placement; presence of the two-byte EndTag
            // plus the bounded descriptor walk is the structural check.
            if i + 1 >= data.len() {
                clean = false;
            }
            saw_end = true;
            break;
        }
        if tag & 0x80 == 0 {
            // Small item: header byte carries a 3-bit length.
            let len = (tag & 0x07) as usize;
            let Some(next) = i.checked_add(1 + len) else {
                clean = false;
                break;
            };
            if next > data.len() {
                clean = false;
                break;
            }
            i = next;
            continue;
        }
        if i + 3 > data.len() {
            clean = false;
            break;
        }
        let len = u16::from_le_bytes([data[i + 1], data[i + 2]]) as usize;
        let Some(end) = i.checked_add(3 + len) else {
            clean = false;
            break;
        };
        if end > data.len() {
            clean = false;
            break;
        }
        let body = &data[i + 3..end];
        if decoded_large_tag(tag) {
            match parse_large(tag, body) {
                Some(r) => out.push(r),
                None => clean = false,
            }
        }
        i = end;
    }
    if !saw_end {
        clean = false;
    }
    TemplateParse {
        resources: out,
        clean,
    }
}

/// Decode a whole ACPI resource template (compatibility wrapper that
/// returns the decoded prefix; use [`parse_template_checked`] when the
/// template's structural cleanliness matters).
pub fn parse_template(data: &[u8]) -> Vec<Resource> {
    parse_template_checked(data).resources
}

/// Decode one EFI_ACPI_ADDRESS_SPACE_DESCRIPTOR (46-byte QWord-shaped
/// layout used by `PciIo.GetBarAttributes`). `tag` is `0x8A` or `0x87`.
pub fn parse_efi_descriptor(buf: &[u8]) -> Option<Resource> {
    if buf.len() < 46 {
        return None;
    }
    let tag = buf[0];
    if tag != ACPI_QWORD_ADDR && tag != ACPI_DWORD_ADDR {
        return None;
    }
    let res_type = res_type_from_byte(buf[3]);
    let specific = buf[5];
    let gran = u64le(buf, 6)?;
    let base = u64le(buf, 14)?;
    let max = u64le(buf, 22)?;
    let len = u64le(buf, 38)?;
    Some(Resource {
        tag,
        res_type,
        mem: mem_kind(specific),
        base,
        len,
        max,
        gran,
        prefetch: prefetch_from_specific(specific),
        bits64: tag == ACPI_QWORD_ADDR,
    })
}

/// Decode a list of EFI_ACPI address-space descriptors terminated by the
/// `0x79` end tag. Used for the GetBarAttributes resource list; a single
/// descriptor + end tag is the common shape.
pub fn parse_efi_descriptor_list(buf: &[u8]) -> Vec<Resource> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 2 <= buf.len() {
        let tag = buf[i];
        if tag == ACPI_END_TAG {
            break;
        }
        if tag != ACPI_QWORD_ADDR && tag != ACPI_DWORD_ADDR {
            break;
        }
        if i + 46 > buf.len() {
            break;
        }
        if let Some(r) = parse_efi_descriptor(&buf[i..i + 46]) {
            out.push(r);
        }
        i += 46;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_end_tag(v: &mut Vec<u8>) {
        v.push(ACPI_END_TAG);
        let sum = v.iter().fold(0u8, |a, &b| a.wrapping_add(b));
        v.push(0u8.wrapping_sub(sum));
    }

    fn qword_mem(base: u64, len: u64, prefetch: bool) -> Vec<u8> {
        // QWord Address Space: header, ResType=Mem, GenFlag=0,
        // SpecificFlag = 3<<1 (cacheable prefetchable) or 1<<1,
        // gran=0, min=base, max=base+len-1, trans=0, len.
        let mut v = alloc::vec![0u8; 46];
        v[0] = ACPI_QWORD_ADDR;
        v[1..3].copy_from_slice(&43u16.to_le_bytes());
        v[3] = 0; // memory
        v[4] = 0;
        v[5] = if prefetch { 0x06 } else { 0x02 };
        v[6..14].copy_from_slice(&0u64.to_le_bytes());
        v[14..22].copy_from_slice(&base.to_le_bytes());
        v[22..30].copy_from_slice(&(base + len - 1).to_le_bytes());
        v[30..38].copy_from_slice(&0u64.to_le_bytes());
        v[38..46].copy_from_slice(&len.to_le_bytes());
        v
    }

    #[test]
    fn qword_template_keeps_addr_range_max_and_prefetch() {
        let r = parse_template(&qword_mem(0x6000_0000, 0x8000_0000, true));
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].base, 0x6000_0000);
        assert_eq!(r[0].len, 0x8000_0000);
        assert_eq!(r[0].max, 0xDFFF_FFFF);
        assert!(r[0].prefetch);
        assert!(r[0].bits64);
        assert!(r[0].is_memory());
    }

    #[test]
    fn end_tag_stops_the_walk() {
        let mut v = qword_mem(0x1000_0000, 0x1000, false);
        push_end_tag(&mut v);
        let r = parse_template(&v);
        assert_eq!(r.len(), 1);
    }

    #[test]
    fn efi_descriptor_is_the_46_byte_shape() {
        let v = qword_mem(0x2000_0000_0, 0x800_0000_0, true);
        let r = parse_efi_descriptor(&v).unwrap();
        assert_eq!(r.base, 0x2000_0000_0);
        assert_eq!(r.len, 0x800_0000_0);
        assert_eq!(r.max, 0x27FF_FFFFF);
        assert!(r.prefetch);
    }

    #[test]
    fn fixed_32bit_memory_decodes() {
        let mut v = alloc::vec![0u8; 12];
        v[0] = ACPI_MEMORY32_FIXED;
        v[1..3].copy_from_slice(&9u16.to_le_bytes());
        v[3] = 0;
        v[4..8].copy_from_slice(&0xE000_0000u32.to_le_bytes());
        v[8..12].copy_from_slice(&0x0010_0000u32.to_le_bytes());
        let r = parse_template(&v);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].base, 0xE000_0000);
        assert_eq!(r[0].len, 0x0010_0000);
        assert_eq!(r[0].max, 0xE00F_FFFF);
        assert!(!r[0].bits64);
    }

    #[test]
    fn memory24_scales_base_max_len_by_256_and_zero_align_to_64k() {
        // Legacy option ROM window 0xC0000..0xDFFFF (length 0x20000):
        // bits [23:8] encoded as 0x0C00, 0x0DF0, align=0 (64 KiB), len=0x0200.
        let mut v = alloc::vec![0u8; 12];
        v[0] = ACPI_MEMORY24;
        v[1..3].copy_from_slice(&9u16.to_le_bytes());
        v[3] = 0;
        v[4..6].copy_from_slice(&0x0C00u16.to_le_bytes());
        v[6..8].copy_from_slice(&0x0DF0u16.to_le_bytes());
        v[8..10].copy_from_slice(&0u16.to_le_bytes());
        v[10..12].copy_from_slice(&0x0200u16.to_le_bytes());
        let r = parse_template(&v);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].base, 0x000C_0000);
        assert_eq!(r[0].max, 0x000D_F000);
        assert_eq!(r[0].gran, 0x0001_0000);
        assert_eq!(r[0].len, 0x0002_0000);
        assert!(!r[0].bits64);
    }

    #[test]
    fn truncated_descriptor_is_refused() {
        let v = qword_mem(0x1000, 0x1000, false);
        assert!(parse_template(&v[..20]).is_empty());
    }

    #[test]
    fn checked_template_keeps_prefix_but_marks_unclean_tail() {
        let mut v = qword_mem(0x1000_0000, 0x1000, false);
        push_end_tag(&mut v);
        let clean = parse_template_checked(&v);
        assert!(clean.clean);
        assert_eq!(clean.resources.len(), 1);
        // Truncated tail after a complete descriptor: prefix retained,
        // template marked unclean.
        let mut tail = qword_mem(0x1000_0000, 0x1000, false);
        tail.extend_from_slice(&[0x8A, 0x05]);
        let bad = parse_template_checked(&tail);
        assert!(!bad.clean);
        assert_eq!(bad.resources.len(), 1);
        // Missing EndTag alone is unclean.
        let no_end = qword_mem(0x1000_0000, 0x1000, false);
        assert!(!parse_template_checked(&no_end).clean);
        // A producer bridge's nonzero Translation adds to _MIN/_MAX
        // (ACPI 6.4 6.4.3.5.1) and stays clean.
        let mut trans = qword_mem(0x1000_0000, 0x1000, false);
        trans[30..38].copy_from_slice(&0x2000_0000u64.to_le_bytes());
        push_end_tag(&mut trans);
        let t = parse_template_checked(&trans);
        assert!(t.clean);
        assert_eq!(t.resources.len(), 1);
        assert_eq!(t.resources[0].base, 0x3000_0000);
        assert_eq!(t.resources[0].max, 0x3000_0fff);
        // A consumer (general flag bit0 = 1) with nonzero Translation is
        // nonstandard per spec, but the field is ignored like Linux does.
        let mut cons = qword_mem(0x1000_0000, 0x1000, false);
        cons[4] = 0x01;
        cons[30..38].copy_from_slice(&0x2000_0000u64.to_le_bytes());
        push_end_tag(&mut cons);
        let c = parse_template_checked(&cons);
        assert!(c.clean);
        assert_eq!(c.resources[0].base, 0x1000_0000);
        // Real-firmware EndTag shape: checksum byte 0x00 with a non-zero
        // template sum must stay clean (the Z170-A TU106 DSDT does this).
        let mut zero_ck = qword_mem(0x1000_0000, 0x1000, false);
        zero_ck.push(ACPI_END_TAG);
        zero_ck.push(0x00);
        let b = parse_template_checked(&zero_ck);
        assert!(b.clean);
        assert_eq!(b.resources.len(), 1);
        // EndTag missing its checksum byte is still truncated/unclean.
        let mut short_end = qword_mem(0x1000_0000, 0x1000, false);
        short_end.push(ACPI_END_TAG);
        assert!(!parse_template_checked(&short_end).clean);
    }
}
