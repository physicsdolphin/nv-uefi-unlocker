#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub const SBAT_CSV: &[u8] = concat!(
    "sbat,1,SBAT Version,sbat,1,https://github.com/rhboot/shim/blob/main/SBAT.md\n",
    "nvuefi,1,nv-uefi-unlocker,nv-uefi-unlocker,1,https://github.com/physicsdolphin/nv-uefi-unlocker\n"
)
.as_bytes();

pub fn put16(buf: &mut [u8], off: usize, value: u16) {
    buf[off..off + 2].copy_from_slice(&value.to_le_bytes());
}

pub fn put32(buf: &mut [u8], off: usize, value: u32) {
    buf[off..off + 4].copy_from_slice(&value.to_le_bytes());
}

pub fn put64(buf: &mut [u8], off: usize, value: u64) {
    buf[off..off + 8].copy_from_slice(&value.to_le_bytes());
}

/// Minimal UEFI-shaped PE with five contiguous sections and 0x400 bytes of
/// headers. PE32+ uses ImageBase 0x140000000; PE32 uses 0x400000.
pub fn synthetic_pe(pe32plus: bool, sections: usize) -> Vec<u8> {
    assert!((1..=5).contains(&sections));
    let e_lfanew = 0x80usize;
    let opt_size = 0xf0usize;
    let opt = e_lfanew + 24;
    let sec_off = opt + opt_size;
    let headers = 0x400usize;
    let mut b = vec![0u8; headers + sections * 0x200];

    b[0] = b'M';
    b[1] = b'Z';
    put32(&mut b, 0x3c, e_lfanew as u32);
    b[e_lfanew..e_lfanew + 4].copy_from_slice(b"PE\0\0");

    let coff = e_lfanew + 4;
    put16(&mut b, coff, 0x8664); // AMD64 even for the PE32 fixture: only
    put16(&mut b, coff + 2, sections as u16); // the optional-header magic differs.
    put32(&mut b, coff + 4, 0x1234_5678);
    put16(&mut b, coff + 16, opt_size as u16);
    put16(&mut b, coff + 18, 0x22);

    put16(&mut b, opt, if pe32plus { 0x20b } else { 0x10b });
    put16(&mut b, opt + 2, 14);
    put32(&mut b, opt + 4, 0x200); // SizeOfCode
    put32(&mut b, opt + 8, 0x200 * (sections as u32 - 1)); // SizeOfInitializedData
    put32(&mut b, opt + 16, 0x1000); // AddressOfEntryPoint
    put32(&mut b, opt + 20, 0x1000); // BaseOfCode
    if pe32plus {
        put64(&mut b, opt + 24, 0x1_4000_0000);
        put32(&mut b, opt + 108, 16); // NumberOfRvaAndSizes
    } else {
        put32(&mut b, opt + 28, 0x0040_0000);
        put32(&mut b, opt + 92, 16);
    }
    put32(&mut b, opt + 32, 0x1000); // SectionAlignment
    put32(&mut b, opt + 36, 0x200); // FileAlignment
    put32(&mut b, opt + 56, 0x1000 + sections as u32 * 0x1000); // SizeOfImage
    put32(&mut b, opt + 60, headers as u32); // SizeOfHeaders
    put32(&mut b, opt + 64, 0); // CheckSum
    put16(&mut b, opt + 68, 10); // EFI application

    let names = [".text", ".rdata", ".data", ".pdata", ".reloc"];
    for (i, section_name) in names.iter().enumerate().take(sections) {
        let o = sec_off + i * 40;
        let name = section_name.as_bytes();
        b[o..o + name.len()].copy_from_slice(name);
        put32(&mut b, o + 8, 0x200); // VirtualSize
        put32(&mut b, o + 12, 0x1000 + i as u32 * 0x1000); // VirtualAddress
        put32(&mut b, o + 16, 0x200); // SizeOfRawData
        put32(&mut b, o + 20, (headers + i * 0x200) as u32); // PointerToRawData
        // Real PE .data is writable (MEM_WRITE = 0x8000_0000). GNU objcopy
        // normalizes a .data section without MEM_WRITE to 0xC000_0040 on
        // output, so the synthetic fixture must carry realistic flags or
        // objcopy_parity would see an "existing section changed" mismatch.
        let characteristics = match i {
            0 => 0x6000_0020, // .text: code | execute | read
            2 => 0xC000_0040, // .data: initialized data | read | write
            _ => 0x4000_0040, // .rdata/.pdata/.reloc: initialized data | read
        };
        put32(&mut b, o + 36, characteristics);
    }
    b
}

pub fn mark_signed(b: &mut [u8], pe32plus: bool) {
    let opt = 0x80 + 24;
    let dir_off = opt + if pe32plus { 112 } else { 96 };
    put32(b, dir_off + 32, 0x1000);
    put32(b, dir_off + 36, 0x10);
}

pub fn mark_existing_sbat(b: &mut [u8]) {
    let opt = 0x80 + 24;
    let sec_off = opt + 0xf0;
    let last = sec_off + 4 * 40;
    b[last..last + 8].copy_from_slice(b".sbat\0\0\0");
}

pub fn mark_no_header_room(b: &mut [u8]) {
    let opt = 0x80 + 24;
    put32(b, opt + 60, 0x250); // section table ends at 0x250; +40 = 0x278
}

pub fn mark_bad_alignment(b: &mut [u8]) {
    let opt = 0x80 + 24;
    put32(b, opt + 36, 0x300);
}

pub fn mark_overflow(b: &mut [u8]) {
    let opt = 0x80 + 24;
    put32(b, opt + 56, 0xffff_f000);
}

pub fn mark_bad_magic(b: &mut [u8]) {
    let opt = 0x80 + 24;
    put16(b, opt, 0x999);
}

pub fn mark_zero_sections(b: &mut [u8]) {
    let pe = 0x80usize;
    put16(b, pe + 6, 0);
}

pub fn mark_zero_image(b: &mut [u8]) {
    let opt = 0x80 + 24;
    put32(b, opt + 56, 0);
}

pub struct TestDir {
    path: PathBuf,
}

impl TestDir {
    pub fn new(tag: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "pe-sbat-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("create test dir");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn join(&self, name: impl AsRef<Path>) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
