//! Pure helpers for PCI config-space access validation (`config_access.rs`).
//!
//! Kept UEFI-free so `sim/tests` can exercise the same table/pose checks.

/// Dwords that must agree between the firmware PciIo view and an ECAM
/// candidate before ECAM may be used: vendor/device, class/revision,
/// BAR0/BAR1/BAR2 and subsystem IDs. Offsets are all below 0x100 so both
/// transports are expected to serve them.
pub const COMMON_CONFIG_OFFSETS: [u32; 7] = [0x00, 0x08, 0x10, 0x14, 0x18, 0x24, 0x2c];

/// One ACPI MCFG allocation entry (16 bytes on disk).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct McfgEntry {
    pub base: u64,
    pub segment: u16,
    pub start_bus: u8,
    pub end_bus: u8,
}

/// ACPI checksum over a table image: the byte sum must be zero.
#[allow(dead_code)]
pub fn acpi_checksum_ok(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let mut sum = 0u8;
    for &b in bytes {
        sum = sum.wrapping_add(b);
    }
    sum == 0
}

/// MCFG header (44 bytes) + whole 16-byte allocation entries.
pub fn mcfg_len_ok(len: usize) -> bool {
    (44..=1024 * 1024).contains(&len) && (len - 44) % 16 == 0
}

/// XSDT header (36 bytes) + whole 8-byte table pointers.
pub fn xsdt_len_ok(len: usize) -> bool {
    (36..=1024 * 1024).contains(&len) && (len - 36) % 8 == 0
}

/// Decode one MCFG allocation entry from its 16-byte little-endian image.
pub fn parse_mcfg_entry(raw: &[u8]) -> Option<McfgEntry> {
    if raw.len() < 16 {
        return None;
    }
    let base = u64::from_le_bytes(raw[0..8].try_into().ok()?);
    let segment = u16::from_le_bytes(raw[8..10].try_into().ok()?);
    let start_bus = raw[10];
    let end_bus = raw[11];
    if base < 0x1000 || base & 0xf_ffff != 0 || start_bus > end_bus {
        return None;
    }
    Some(McfgEntry {
        base,
        segment,
        start_bus,
        end_bus,
    })
}

/// Select the first valid MCFG entry covering `(segment, bus)`.
pub fn select_mcfg_entry(entries: &[McfgEntry], segment: u16, bus: u8) -> Option<McfgEntry> {
    entries.iter().copied().find(|e| {
        e.segment == segment
            && e.base >= 0x1000
            && e.base & 0xf_ffff == 0
            && e.start_bus <= e.end_bus
            && bus >= e.start_bus
            && bus <= e.end_bus
    })
}

/// ECAM device-config base address for one PCI function.
pub fn ecam_device_base(entry: &McfgEntry, bus: u8, dev: u8, fun: u8) -> Option<u64> {
    if dev > 31 || fun > 7 || bus < entry.start_bus || bus > entry.end_bus {
        return None;
    }
    let offset = ((bus - entry.start_bus) as u64) << 20
        | (dev as u64) << 15
        | (fun as u64) << 12;
    entry.base.checked_add(offset)
}

/// True iff all common config dwords match between the two views.
pub fn common_dwords_match(pci: &[u32], ecam: &[u32]) -> bool {
    pci.len() == COMMON_CONFIG_OFFSETS.len()
        && ecam.len() == COMMON_CONFIG_OFFSETS.len()
        && pci.iter().zip(ecam.iter()).all(|(a, b)| a == b)
}

/// Extended-config offset 0x100 sanity: the extended capability area must
/// not look like an unbacked/absent device (all-zero or all-ones).
pub fn extended_config_present(dword_100: u32) -> bool {
    dword_100 != 0 && dword_100 != 0xffff_ffff
}
