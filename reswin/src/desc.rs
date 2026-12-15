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
            // Information(1) + BaseMin(2) + BaseMax(2) + Alignment(2) + Len(2).
            let base = u16le(body, 1)? as u64;
            let max = u16le(body, 3)? as u64;
            let align = u16le(body, 5)? as u64;
            let len = u16le(body, 7)? as u64;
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
            // Translation(2), Len(2).
            let res_type = res_type_from_byte(*body.first()?);
            let specific = *body.get(2)?;
            let gran = u16le(body, 3)? as u64;
            let base = u16le(body, 5)? as u64;
            let max = u16le(body, 7)? as u64;
            let len = u16le(body, 11)? as u64;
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
            let res_type = res_type_from_byte(*body.first()?);
            let specific = *body.get(2)?;
            let gran = u32le(body, 3)? as u64;
            let base = u32le(body, 7)? as u64;
            let max = u32le(body, 11)? as u64;
            let len = u32le(body, 19)? as u64;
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
            let res_type = res_type_from_byte(*body.first()?);
            let specific = *body.get(2)?;
            let gran = u64le(body, 3)?;
            let base = u64le(body, 11)?;
            let max = u64le(body, 19)?;
            let len = u64le(body, 35)?;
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

/// Decode a whole ACPI resource template. Stops at the EndTag (`0x79`)
/// or on a truncated descriptor; small items (IRQ, DMA, IO ports, ...)
/// are skipped. Returns every decoded memory/IO/bus descriptor.
pub fn parse_template(data: &[u8]) -> Vec<Resource> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < data.len() {
        let tag = data[i];
        if tag == ACPI_END_TAG {
            break;
        }
        if tag & 0x80 == 0 {
            // Small item: header byte carries a 3-bit length.
            let len = (tag & 0x07) as usize;
            i = i.saturating_add(1 + len);
            continue;
        }
        if i + 3 > data.len() {
            break;
        }
        let len = u16::from_le_bytes([data[i + 1], data[i + 2]]) as usize;
        let total = 3 + len;
        let Some(end) = i.checked_add(total) else {
            break;
        };
        if end > data.len() {
            break;
        }
        if let Some(r) = parse_large(tag, &data[i + 3..end]) {
            out.push(r);
        }
        i = end;
    }
    out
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
        v.extend_from_slice(&[0x79, 0x00]);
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
    fn truncated_descriptor_is_refused() {
        let v = qword_mem(0x1000, 0x1000, false);
        assert!(parse_template(&v[..20]).is_empty());
    }
}
