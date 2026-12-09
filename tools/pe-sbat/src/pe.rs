//! Raw PE32/PE32+ parsing for a host-side, minimal-diff `.sbat` append.
//!
//! This is deliberately not a general PE library: it exposes exactly the
//! headers, section table and certificate-table entry the tool needs, and
//! refuses fields that cannot be represented safely in `u32`.

use crate::error::Error;

pub const PE32_MAGIC: u16 = 0x10b;
pub const PE32_PLUS_MAGIC: u16 = 0x20b;
pub const MACHINE_AMD64: u16 = 0x8664;
pub const SECTION_HEADER_SIZE: usize = 40;
pub const MAX_SECTIONS: usize = 96;
pub const SBAT_NAME: &[u8; 5] = b".sbat";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section {
    pub name: [u8; 8],
    pub virtual_size: u32,
    pub virtual_address: u32,
    pub size_of_raw_data: u32,
    pub pointer_to_raw_data: u32,
    pub characteristics: u32,
}

impl Section {
    pub fn name_str(&self) -> String {
        let end = self.name.iter().position(|&b| b == 0).unwrap_or(8);
        String::from_utf8_lossy(&self.name[..end]).into_owned()
    }

    pub fn is_sbat(&self) -> bool {
        self.name[..5] == *SBAT_NAME && self.name[5..].iter().all(|&b| b == 0)
    }
}

#[derive(Debug, Clone)]
pub struct PeInfo {
    pub e_lfanew: u32,
    pub machine: u16,
    pub number_of_sections: u16,
    pub time_date_stamp: u32,
    pub size_of_optional_header: u16,
    pub characteristics: u16,
    pub magic: u16,
    pub image_base: u64,
    pub section_alignment: u32,
    pub file_alignment: u32,
    pub size_of_image: u32,
    pub size_of_headers: u32,
    pub size_of_initialized_data: u32,
    pub checksum: u32,
    pub number_of_rva_and_sizes: u32,
    pub certificate_offset: u32,
    pub certificate_size: u32,
    pub sections: Vec<Section>,
    pub optional_header_offset: usize,
    pub section_table_offset: usize,
    pub checksum_offset: usize,
    /// File offset of the Certificate Table data-directory entry (entry 4),
    /// not the certificate bytes. `None` when the optional header carries
    /// fewer than five data directories.
    pub certificate_dir_offset: Option<usize>,
}

impl PeInfo {
    pub fn is_pe32_plus(&self) -> bool {
        self.magic == PE32_PLUS_MAGIC
    }

    pub fn is_signed(&self) -> bool {
        self.certificate_size != 0
    }

    pub fn has_sbat(&self) -> bool {
        self.sections.iter().any(Section::is_sbat)
    }

    pub fn section_table_end(&self) -> Result<usize, Error> {
        let bytes = (self.number_of_sections as usize)
            .checked_mul(SECTION_HEADER_SIZE)
            .ok_or(Error::Overflow("section table size"))?;
        self.section_table_offset
            .checked_add(bytes)
            .ok_or(Error::Overflow("section table offset"))
    }

    pub fn first_raw_pointer(&self) -> Option<u32> {
        self.sections
            .iter()
            .filter(|s| s.size_of_raw_data != 0)
            .map(|s| s.pointer_to_raw_data)
            .min()
    }

    pub fn absolute_va(&self, rva: u32) -> u64 {
        self.image_base.saturating_add(rva as u64)
    }
}

fn u16_at(data: &[u8], off: usize, what: &'static str) -> Result<u16, Error> {
    let end = off.checked_add(2).ok_or(Error::Overflow(what))?;
    let bytes = data.get(off..end).ok_or(Error::Truncated(what))?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn u32_at(data: &[u8], off: usize, what: &'static str) -> Result<u32, Error> {
    let end = off.checked_add(4).ok_or(Error::Overflow(what))?;
    let bytes = data.get(off..end).ok_or(Error::Truncated(what))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn u64_at(data: &[u8], off: usize, what: &'static str) -> Result<u64, Error> {
    let end = off.checked_add(8).ok_or(Error::Overflow(what))?;
    let bytes = data.get(off..end).ok_or(Error::Truncated(what))?;
    Ok(u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]))
}

fn is_power_of_two(value: u32) -> bool {
    value != 0 && (value & (value - 1)) == 0
}

pub fn parse(data: &[u8]) -> Result<PeInfo, Error> {
    if data.get(0..2) != Some(b"MZ".as_slice()) {
        return Err(Error::NotPe("missing MZ signature"));
    }
    if data.len() < 0x40 {
        return Err(Error::Truncated("DOS header"));
    }

    let e_lfanew = u32_at(data, 0x3c, "e_lfanew")?;
    let pe = e_lfanew as usize;
    let pe_end = pe.checked_add(24).ok_or(Error::Overflow("e_lfanew"))?;
    if pe_end > data.len() {
        return Err(Error::NotPe("e_lfanew points past the end of the file"));
    }
    if data.get(pe..pe + 4) != Some(b"PE\0\0".as_slice()) {
        return Err(Error::NotPe("missing PE signature at e_lfanew"));
    }

    let coff = pe + 4;
    let machine = u16_at(data, coff, "COFF machine")?;
    let number_of_sections = u16_at(data, coff + 2, "NumberOfSections")?;
    let time_date_stamp = u32_at(data, coff + 4, "TimeDateStamp")?;
    let size_of_optional_header = u16_at(data, coff + 16, "SizeOfOptionalHeader")?;
    let characteristics = u16_at(data, coff + 18, "COFF Characteristics")?;

    if number_of_sections as usize > MAX_SECTIONS {
        return Err(Error::BadSectionCount(number_of_sections));
    }

    let opt = pe + 24;
    let opt_size = size_of_optional_header as usize;
    let opt_end = opt
        .checked_add(opt_size)
        .ok_or(Error::Overflow("optional header"))?;
    if opt_end > data.len() {
        return Err(Error::Truncated("optional header"));
    }
    let magic = u16_at(data, opt, "optional-header magic")?;
    if magic != PE32_MAGIC && magic != PE32_PLUS_MAGIC {
        return Err(Error::BadMagic(magic));
    }
    if opt_size < 68 {
        return Err(Error::Truncated("optional header"));
    }

    let section_alignment = u32_at(data, opt + 32, "SectionAlignment")?;
    let file_alignment = u32_at(data, opt + 36, "FileAlignment")?;
    let size_of_initialized_data = u32_at(data, opt + 8, "SizeOfInitializedData")?;
    let size_of_image = u32_at(data, opt + 56, "SizeOfImage")?;
    let size_of_headers = u32_at(data, opt + 60, "SizeOfHeaders")?;
    let checksum = u32_at(data, opt + 64, "CheckSum")?;

    if !is_power_of_two(section_alignment) {
        return Err(Error::BadAlign("SectionAlignment"));
    }
    if !is_power_of_two(file_alignment) {
        return Err(Error::BadAlign("FileAlignment"));
    }
    if size_of_headers == 0 {
        return Err(Error::BadLayout("SizeOfHeaders is zero"));
    }
    if size_of_headers as usize > data.len() {
        return Err(Error::Truncated("SizeOfHeaders past end of file"));
    }

    let (image_base, num_dirs, dir_off) = if magic == PE32_PLUS_MAGIC {
        if opt_size < 112 {
            return Err(Error::Truncated("PE32+ optional header"));
        }
        (
            u64_at(data, opt + 24, "ImageBase")?,
            u32_at(data, opt + 108, "NumberOfRvaAndSizes")?,
            opt + 112,
        )
    } else {
        if opt_size < 96 {
            return Err(Error::Truncated("PE32 optional header"));
        }
        (
            u32_at(data, opt + 28, "ImageBase")? as u64,
            u32_at(data, opt + 92, "NumberOfRvaAndSizes")?,
            opt + 96,
        )
    };

    let mut certificate_offset = 0u32;
    let mut certificate_size = 0u32;
    let mut certificate_dir_offset = None;
    if num_dirs >= 5 {
        let dir_end = dir_off
            .checked_add(40)
            .ok_or(Error::Overflow("data directories"))?;
        if dir_end > opt_end {
            return Err(Error::Truncated(
                "data directories exceed SizeOfOptionalHeader",
            ));
        }
        certificate_offset = u32_at(data, dir_off + 32, "Certificate Table offset")?;
        certificate_size = u32_at(data, dir_off + 36, "Certificate Table size")?;
        certificate_dir_offset = Some(dir_off + 32);
    }

    let section_table_offset = opt_end;
    let section_bytes = (number_of_sections as usize)
        .checked_mul(SECTION_HEADER_SIZE)
        .ok_or(Error::Overflow("section table size"))?;
    let section_table_end = section_table_offset
        .checked_add(section_bytes)
        .ok_or(Error::Overflow("section table offset"))?;
    if section_table_end > data.len() {
        return Err(Error::Truncated("section table"));
    }

    let mut sections = Vec::with_capacity(number_of_sections as usize);
    for i in 0..number_of_sections as usize {
        let off = section_table_offset + i * SECTION_HEADER_SIZE;
        let mut name = [0u8; 8];
        name.copy_from_slice(&data[off..off + 8]);
        let virtual_size = u32_at(data, off + 8, "VirtualSize")?;
        let virtual_address = u32_at(data, off + 12, "VirtualAddress")?;
        let size_of_raw_data = u32_at(data, off + 16, "SizeOfRawData")?;
        let pointer_to_raw_data = u32_at(data, off + 20, "PointerToRawData")?;
        let characteristics = u32_at(data, off + 36, "Section Characteristics")?;

        if size_of_raw_data != 0 {
            let ptr = pointer_to_raw_data as usize;
            let end = ptr
                .checked_add(size_of_raw_data as usize)
                .ok_or(Error::Overflow("section raw range"))?;
            if ptr < size_of_headers as usize || end > data.len() {
                return Err(Error::Truncated("section raw data"));
            }
        }

        sections.push(Section {
            name,
            virtual_size,
            virtual_address,
            size_of_raw_data,
            pointer_to_raw_data,
            characteristics,
        });
    }

    Ok(PeInfo {
        e_lfanew,
        machine,
        number_of_sections,
        time_date_stamp,
        size_of_optional_header,
        characteristics,
        magic,
        image_base,
        section_alignment,
        file_alignment,
        size_of_image,
        size_of_headers,
        size_of_initialized_data,
        checksum,
        number_of_rva_and_sizes: num_dirs,
        certificate_offset,
        certificate_size,
        sections,
        optional_header_offset: opt,
        section_table_offset,
        checksum_offset: opt + 64,
        certificate_dir_offset,
    })
}
