//! Strict PCI config-space transport for ReBAR activation.
//!
//! Preferred transport is the firmware PciIo `Pci.Read/Write` view for
//! extended config (`>=0x100`). Some firmware rejects those offsets; only
//! then do we fall back to ECAM, after validating the ACPI RSDP/XSDT/MCFG
//! chain, the target ECAM page's identity mapping, and a set of common
//! config dwords against the PciIo view. No reset, BAR move or XVE MMIO
//! access lives here - this module only moves config dwords.

use core::ptr::{read_volatile, write_volatile};
use log::info;

use crate::config_access_core as cc;
use crate::pci::PciIo;

const COMMON_OFFSETS: [u32; 7] = cc::COMMON_CONFIG_OFFSETS;
const CR4_LA57: u64 = 1 << 12;

pub struct ConfigAccess<'a> {
    pci: &'a PciIo,
    /// `Some(dev_base)` selects raw ECAM; `None` selects PciIo config I/O.
    ecam: Option<u64>,
    kind: &'static str,
}

impl<'a> ConfigAccess<'a> {
    /// PciIo extended config first; strict ECAM fallback only when the
    /// firmware rejects/returns ALL-ONES for offset 0x100.
    pub fn open(pci: &'a PciIo) -> Result<Self, &'static str> {
        if let Some(v) = pci.config_try_read_u32(0x100) {
            if v != 0xffff_ffff {
                info!(
                    "REBAR-CONFIG: transport = PciIo extended config (0x100={v:#010x}, no ECAM needed)"
                );
                return Ok(Self {
                    pci,
                    ecam: None,
                    kind: "pciio",
                });
            }
        }
        info!("REBAR-CONFIG: PciIo extended config 0x100 unavailable - probing validated ECAM fallback");
        let dev_base = ecam_probe(pci)?;
        info!("REBAR-CONFIG: transport = validated ECAM at {dev_base:#x}");
        Ok(Self {
            pci,
            ecam: Some(dev_base),
            kind: "ecam",
        })
    }

    /// Force the ECAM transport (legacy `rebar_route = ecam` keeps its
    /// explicit ECAM-only semantics but reuses the strict validation here).
    pub fn open_ecam(pci: &'a PciIo) -> Result<Self, &'static str> {
        let dev_base = ecam_probe(pci)?;
        info!("REBAR-CONFIG: transport = validated ECAM at {dev_base:#x} (forced ECAM route)");
        Ok(Self {
            pci,
            ecam: Some(dev_base),
            kind: "ecam",
        })
    }

    pub fn kind(&self) -> &'static str {
        self.kind
    }

    pub fn read_u32(&self, offset: u32) -> Option<u32> {
        if offset >= 0x1000 || offset & 3 != 0 {
            return None;
        }
        if let Some(base) = self.ecam {
            let addr = base.checked_add(offset as u64)?;
            if !identity_mapped(addr, false) {
                return None;
            }
            // SAFETY: identity-mapped ECAM/config page validated above.
            return Some(unsafe { read_volatile(addr as *const u32) });
        }
        self.pci.config_try_read_u32(offset)
    }

    pub fn write_u32(&self, offset: u32, value: u32) -> bool {
        if offset >= 0x1000 || offset & 3 != 0 {
            return false;
        }
        if let Some(base) = self.ecam {
            let Some(addr) = base.checked_add(offset as u64) else {
                return false;
            };
            if !identity_mapped(addr, true) {
                return false;
            }
            // SAFETY: identity-mapped+writable ECAM page validated by probe.
            unsafe {
                write_volatile(addr as *mut u32, value);
                core::arch::asm!("mfence", options(nostack, preserves_flags));
            }
            return true;
        }
        self.pci.config_try_write_u32(offset, value)
    }
}

/// Locate and validate an ECAM config block for `pci`'s function.
pub(crate) fn ecam_probe(pci: &PciIo) -> Result<u64, &'static str> {
    let Some((seg, bus, dev, fun)) = pci.get_location() else {
        return Err("PciIo location unavailable");
    };
    if bus > 255 || dev > 31 || fun > 7 {
        return Err("invalid PCI location");
    }
    let Some(rsdp) = acpi2_rsdp() else {
        return Err("no ACPI2.0 RSDP config-table entry");
    };
    if rsdp < 0x1000 || rsdp & 0xf != 0 || !identity_mapped(rsdp, false) {
        return Err("implausible or unmapped RSDP");
    }
    // RSDP signature + revision/length/checksum.
    let sig = read_bytes(rsdp, 8)?;
    if &sig != b"RSD PTR " {
        return Err("RSDP signature mismatch");
    }
    let rev = read_bytes(rsdp + 15, 1)?[0];
    let rsdp_len = read_u32_raw(rsdp + 20)? as usize;
    if rev < 2 || !(36..=4096).contains(&rsdp_len) {
        return Err("RSDP is not ACPI 2.0+ / bad length");
    }
    if !acpi_checksum_volatile(rsdp, 20) || !acpi_checksum_volatile(rsdp, rsdp_len) {
        return Err("RSDP checksum mismatch");
    }
    let xsdt = read_u64_raw(rsdp + 24)?;
    if xsdt < 0x1000 || xsdt & 7 != 0 || !identity_mapped(xsdt, false) {
        return Err("implausible or unmapped XSDT");
    }
    let xhdr = read_bytes(xsdt, 36)?;
    if &xhdr[0..4] != b"XSDT" {
        return Err("XSDT signature mismatch");
    }
    let xsdt_len = u32::from_le_bytes([xhdr[4], xhdr[5], xhdr[6], xhdr[7]]) as usize;
    if !cc::xsdt_len_ok(xsdt_len) {
        return Err("XSDT length invalid");
    }
    if !acpi_checksum_volatile(xsdt, xsdt_len) {
        return Err("XSDT checksum mismatch");
    }
    let mut mcfg_addr: Option<u64> = None;
    for i in 0..(xsdt_len - 36) / 8 {
        let p = read_u64_raw(xsdt + 36 + i as u64 * 8)?;
        if p < 0x1000 || p & 3 != 0 || !identity_mapped(p, false) {
            continue;
        }
        if &read_bytes(p, 4)? == b"MCFG" {
            mcfg_addr = Some(p);
            break;
        }
    }
    let Some(mcfg) = mcfg_addr else {
        return Err("no MCFG in XSDT");
    };
    let mhdr = read_bytes(mcfg, 44)?;
    if &mhdr[0..4] != b"MCFG" {
        return Err("MCFG signature mismatch");
    }
    let mcfg_len = u32::from_le_bytes([mhdr[4], mhdr[5], mhdr[6], mhdr[7]]) as usize;
    if !cc::mcfg_len_ok(mcfg_len) {
        return Err("MCFG length invalid");
    }
    if !acpi_checksum_volatile(mcfg, mcfg_len) {
        return Err("MCFG checksum mismatch");
    }
    let mut entries = alloc::vec::Vec::new();
    for i in 0..(mcfg_len - 44) / 16 {
        let raw = read_bytes(mcfg + 44 + i as u64 * 16, 16)?;
        if let Some(e) = cc::parse_mcfg_entry(&raw) {
            entries.push(e);
        }
    }
    let Some(entry) = cc::select_mcfg_entry(&entries, seg as u16, bus as u8) else {
        return Err("no valid MCFG entry covers target segment/bus");
    };
    let Some(dev_base) = cc::ecam_device_base(&entry, bus as u8, dev as u8, fun as u8) else {
        return Err("ECAM device base calculation failed");
    };
    // The 4 KiB config block for this function must be identity-mapped and
    // writable before any config access (offset 0xfff covers the full block).
    if !identity_mapped(dev_base, true) || !identity_mapped(dev_base + 0xfff, true) {
        return Err("ECAM config block is not identity-mapped+writable");
    }
    let pci_id = pci.config_read_u32(0);
    if pci_id & 0xffff != 0x10de || pci_id & 0xffff == 0xffff {
        return Err("PciIo target is not a valid NVIDIA function");
    }
    let mut pci_dw = [0u32; 7];
    let mut ecam_dw = [0u32; 7];
    for (i, &off) in COMMON_OFFSETS.iter().enumerate() {
        pci_dw[i] = pci.config_read_u32(off);
        ecam_dw[i] = read_u32_raw(dev_base + off as u64)?;
    }
    if !cc::common_dwords_match(&pci_dw, &ecam_dw) {
        return Err("ECAM common config dwords disagree with PciIo");
    }
    let ext = read_u32_raw(dev_base + 0x100)?;
    if !cc::extended_config_present(ext) {
        return Err("ECAM 0x100 is all-zero/all-ones");
    }
    Ok(dev_base)
}

fn acpi2_rsdp() -> Option<u64> {
    use uefi::table::cfg::ConfigTableEntry;
    let mut rsdp = None;
    uefi::system::with_config_table(|entries| {
        for entry in entries {
            if entry.guid == ConfigTableEntry::ACPI2_GUID {
                rsdp = Some(entry.address as u64);
            }
        }
    });
    rsdp
}

/// Read/write a raw physical address through the firmware identity map.
fn identity_mapped(at: u64, require_writable: bool) -> bool {
    if at >> 48 != 0 {
        return false;
    }
    let (cr3, cr4): (u64, u64);
    // SAFETY: control-register reads in ring 0.
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nostack, preserves_flags));
        core::arch::asm!("mov {}, cr4", out(reg) cr4, options(nostack, preserves_flags));
    }
    if cr4 & CR4_LA57 != 0 {
        return false;
    }
    reswin::witness::identity_mapped_with(cr3, at, require_writable, |entry| unsafe {
        read_volatile(entry as *const u64)
    })
}

fn read_u32_raw(addr: u64) -> Result<u32, &'static str> {
    if !identity_mapped(addr, false) {
        return Err("unmapped physical address");
    }
    Ok(unsafe { read_volatile(addr as *const u32) })
}

fn read_u64_raw(addr: u64) -> Result<u64, &'static str> {
    if !identity_mapped(addr, false) {
        return Err("unmapped physical address");
    }
    Ok(unsafe { read_volatile(addr as *const u64) })
}

fn read_bytes(addr: u64, len: usize) -> Result<alloc::vec::Vec<u8>, &'static str> {
    let mut out = alloc::vec::Vec::with_capacity(len);
    for i in 0..len {
        let a = addr.checked_add(i as u64).ok_or("address overflow")?;
        if !identity_mapped(a, false) {
            return Err("unmapped ACPI byte");
        }
        out.push(unsafe { read_volatile(a as *const u8) });
    }
    Ok(out)
}

fn acpi_checksum_volatile(addr: u64, len: usize) -> bool {
    if len == 0 || len > 1024 * 1024 {
        return false;
    }
    let mut sum = 0u8;
    for i in 0..len {
        let Some(a) = addr.checked_add(i as u64) else {
            return false;
        };
        let page = a & !0xfff;
        if i == 0 || page != ((addr + i as u64 - 1) & !0xfff) {
            if !identity_mapped(a, false) {
                return false;
            }
        }
        sum = sum.wrapping_add(unsafe { read_volatile(a as *const u8) });
    }
    sum == 0
}
