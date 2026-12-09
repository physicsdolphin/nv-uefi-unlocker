//! Minimal-diff `.sbat` append, verification and atomic output.

use crate::error::Error;
use crate::pe::{self, PeInfo, Section, SECTION_HEADER_SIZE};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// `IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ`, the same value
/// objcopy emits for the appended `.sbat` section.
pub const SBAT_CHARACTERISTICS: u32 = 0x4000_0040;

#[derive(Debug, Clone)]
pub struct PatchPlan {
    pub old_sections: u16,
    pub new_sections: u16,
    pub old_size_of_image: u32,
    pub new_size_of_image: u32,
    pub old_size_of_initialized_data: u32,
    pub new_size_of_initialized_data: u32,
    pub new_va: u32,
    pub new_vma: u64,
    pub new_raw_ptr: u32,
    pub new_raw_size: u32,
    pub sbat_len: u32,
    pub section_entry_offset: usize,
    pub output_len: u32,
    pub old_file_len: u32,
}

pub fn align_up(value: u32, alignment: u32) -> Result<u32, Error> {
    if alignment == 0 || !alignment.is_power_of_two() {
        return Err(Error::BadAlign("alignment"));
    }
    let mask = alignment as u64 - 1;
    let aligned = (value as u64 + mask) & !mask;
    u32::try_from(aligned).map_err(|_| Error::Overflow("aligned value"))
}

fn plan(info: &PeInfo, sbat_len: usize, file_len: usize) -> Result<PatchPlan, Error> {
    if info.is_signed() {
        return Err(Error::Signed {
            offset: info.certificate_offset,
            size: info.certificate_size,
        });
    }
    if info.has_sbat() {
        return Err(Error::SbatExists);
    }
    if info.number_of_sections == 0 {
        return Err(Error::BadSectionCount(0));
    }
    if info.size_of_image == 0 {
        return Err(Error::BadLayout("SizeOfImage is zero"));
    }
    if info.size_of_image < info.size_of_headers {
        return Err(Error::BadLayout(
            "SizeOfImage is smaller than SizeOfHeaders",
        ));
    }
    if sbat_len == 0 || sbat_len > crate::sbat::MAX_SBAT_LEN {
        return Err(Error::BadSbat("empty or larger than 1 MiB"));
    }

    let section_table_end = info.section_table_end()?;
    let entry_end = section_table_end
        .checked_add(SECTION_HEADER_SIZE)
        .ok_or(Error::Overflow("section table entry"))?;
    let headers = info.size_of_headers as usize;
    let first_raw = info
        .first_raw_pointer()
        .map(|p| p as usize)
        .unwrap_or(headers);
    if headers > first_raw {
        return Err(Error::BadLayout(
            "SizeOfHeaders overlaps the first section's raw data",
        ));
    }
    if entry_end > headers || entry_end > first_raw {
        return Err(Error::NoHeaderRoom {
            need: entry_end,
            have: headers.min(first_raw),
        });
    }
    if entry_end > file_len {
        return Err(Error::Truncated("section table entry"));
    }

    let sbat_len_u32 = u32::try_from(sbat_len).map_err(|_| Error::Overflow("SBAT length"))?;
    let file_len_u32 = u32::try_from(file_len).map_err(|_| Error::Overflow("input file length"))?;
    let new_va = align_up(info.size_of_image, info.section_alignment)?;
    for section in &info.sections {
        let end = section
            .virtual_address
            .checked_add(section.virtual_size)
            .ok_or(Error::Overflow("section virtual range"))?;
        if end > new_va {
            return Err(Error::BadLayout(
                "SizeOfImage does not cover an existing section",
            ));
        }
    }
    let image_growth = align_up(sbat_len_u32, info.section_alignment)?;
    let new_size_of_image = new_va
        .checked_add(image_growth)
        .ok_or(Error::Overflow("SizeOfImage"))?;
    let new_raw_ptr = align_up(file_len_u32, info.file_alignment)?;
    let new_raw_size = align_up(sbat_len_u32, info.file_alignment)?;
    let output_len = new_raw_ptr
        .checked_add(new_raw_size)
        .ok_or(Error::Overflow("output file length"))?;
    let new_size_of_initialized_data = info
        .size_of_initialized_data
        .checked_add(new_raw_size)
        .ok_or(Error::Overflow("SizeOfInitializedData"))?;
    let new_sections = info
        .number_of_sections
        .checked_add(1)
        .ok_or(Error::Overflow("NumberOfSections"))?;
    if new_sections as usize > pe::MAX_SECTIONS {
        return Err(Error::BadSectionCount(new_sections));
    }
    let new_vma = info
        .image_base
        .checked_add(new_va as u64)
        .ok_or(Error::Overflow("absolute section VMA"))?;

    Ok(PatchPlan {
        old_sections: info.number_of_sections,
        new_sections,
        old_size_of_image: info.size_of_image,
        new_size_of_image,
        old_size_of_initialized_data: info.size_of_initialized_data,
        new_size_of_initialized_data,
        new_va,
        new_vma,
        new_raw_ptr,
        new_raw_size,
        sbat_len: sbat_len_u32,
        section_entry_offset: section_table_end,
        output_len,
        old_file_len: file_len_u32,
    })
}

fn put_u16(buf: &mut [u8], off: usize, value: u16) {
    buf[off..off + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(buf: &mut [u8], off: usize, value: u32) {
    buf[off..off + 4].copy_from_slice(&value.to_le_bytes());
}

fn build_from_info(
    input: &[u8],
    info: &PeInfo,
    plan: &PatchPlan,
    sbat: &[u8],
) -> Result<Vec<u8>, Error> {
    let mut out = input.to_vec();

    put_u16(&mut out, info.e_lfanew as usize + 6, plan.new_sections);
    put_u32(
        &mut out,
        info.optional_header_offset + 8,
        plan.new_size_of_initialized_data,
    );
    put_u32(
        &mut out,
        info.optional_header_offset + 56,
        plan.new_size_of_image,
    );

    let entry = plan.section_entry_offset;
    let mut name = [0u8; 8];
    name[..5].copy_from_slice(pe::SBAT_NAME);
    out[entry..entry + 8].copy_from_slice(&name);
    put_u32(&mut out, entry + 8, plan.sbat_len);
    put_u32(&mut out, entry + 12, plan.new_va);
    put_u32(&mut out, entry + 16, plan.new_raw_size);
    put_u32(&mut out, entry + 20, plan.new_raw_ptr);
    put_u32(&mut out, entry + 24, 0); // PointerToRelocations
    put_u32(&mut out, entry + 28, 0); // PointerToLinenumbers
    put_u16(&mut out, entry + 32, 0); // NumberOfRelocations
    put_u16(&mut out, entry + 34, 0); // NumberOfLinenumbers
    put_u32(&mut out, entry + 36, SBAT_CHARACTERISTICS);

    out.resize(plan.new_raw_ptr as usize, 0);
    out.extend_from_slice(sbat);
    out.resize(plan.output_len as usize, 0);
    Ok(out)
}

/// Build the patched image without writing anything. The caller can inspect
/// the plan or feed the bytes to `write_atomic`.
pub fn build(input: &[u8], sbat: &[u8]) -> Result<(Vec<u8>, PatchPlan), Error> {
    crate::sbat::validate(sbat)?;
    let info = pe::parse(input)?;
    let plan = plan(&info, sbat.len(), input.len())?;
    let out = build_from_info(input, &info, &plan, sbat)?;
    Ok((out, plan))
}

fn check_output_fields(input: &PeInfo, output: &PeInfo, plan: &PatchPlan) -> Result<(), Error> {
    if output.is_signed() {
        return Err(Error::Signed {
            offset: output.certificate_offset,
            size: output.certificate_size,
        });
    }
    if output.number_of_sections != plan.new_sections {
        return Err(Error::Verify(format!(
            "NumberOfSections expected {}, got {}",
            plan.new_sections, output.number_of_sections
        )));
    }
    if output.magic != input.magic
        || output.machine != input.machine
        || output.image_base != input.image_base
        || output.section_alignment != input.section_alignment
        || output.file_alignment != input.file_alignment
    {
        return Err(Error::Verify(
            "format/machine/image-base/alignment changed".into(),
        ));
    }
    if output.size_of_image != plan.new_size_of_image {
        return Err(Error::Verify(format!(
            "SizeOfImage expected 0x{:x}, got 0x{:x}",
            plan.new_size_of_image, output.size_of_image
        )));
    }
    if output.size_of_initialized_data != plan.new_size_of_initialized_data {
        return Err(Error::Verify(format!(
            "SizeOfInitializedData expected 0x{:x}, got 0x{:x}",
            plan.new_size_of_initialized_data, output.size_of_initialized_data
        )));
    }
    if output.size_of_headers != input.size_of_headers {
        return Err(Error::Verify("SizeOfHeaders changed".into()));
    }
    if output.sections.len() != input.sections.len() + 1 {
        return Err(Error::Verify(format!(
            "section count expected {}, got {}",
            input.sections.len() + 1,
            output.sections.len()
        )));
    }
    for (a, b) in input.sections.iter().zip(output.sections.iter()) {
        if a != b {
            return Err(Error::Verify(format!(
                "existing section '{}' changed",
                a.name_str()
            )));
        }
    }
    let new = output
        .sections
        .last()
        .ok_or_else(|| Error::Verify("no appended section".into()))?;
    let expected = Section {
        name: {
            let mut name = [0u8; 8];
            name[..5].copy_from_slice(pe::SBAT_NAME);
            name
        },
        virtual_size: plan.sbat_len,
        virtual_address: plan.new_va,
        size_of_raw_data: plan.new_raw_size,
        pointer_to_raw_data: plan.new_raw_ptr,
        characteristics: SBAT_CHARACTERISTICS,
    };
    if *new != expected {
        return Err(Error::Verify(format!(
            "appended section mismatch: got name='{}' VA=0x{:x} VSize=0x{:x} RawPtr=0x{:x} RawSize=0x{:x} Chars=0x{:x}",
            new.name_str(),
            new.virtual_address,
            new.virtual_size,
            new.pointer_to_raw_data,
            new.size_of_raw_data,
            new.characteristics
        )));
    }
    Ok(())
}

fn check_sbat_bytes(output: &[u8], plan: &PatchPlan, sbat: &[u8]) -> Result<(), Error> {
    let start = plan.new_raw_ptr as usize;
    let vlen = plan.sbat_len as usize;
    let rlen = plan.new_raw_size as usize;
    let end = start
        .checked_add(rlen)
        .ok_or(Error::Overflow("appended section range"))?;
    if end > output.len() {
        return Err(Error::Verify("appended section past end of output".into()));
    }
    if &output[start..start + vlen] != sbat {
        return Err(Error::Verify(
            "appended .sbat bytes differ from the input".into(),
        ));
    }
    if output[start + vlen..end].iter().any(|&b| b != 0) {
        return Err(Error::Verify("non-zero padding after .sbat".into()));
    }
    Ok(())
}

fn verify_semantic_inner(input: &[u8], output: &[u8], sbat: &[u8]) -> Result<PatchPlan, Error> {
    let in_info = pe::parse(input)?;
    let out_info = pe::parse(output)?;
    let plan = plan(&in_info, sbat.len(), input.len())?;
    check_output_fields(&in_info, &out_info, &plan)?;
    let output_len =
        u32::try_from(output.len()).map_err(|_| Error::Overflow("output file length"))?;
    if output_len != plan.output_len {
        return Err(Error::Verify(format!(
            "file length expected 0x{:x}, got 0x{:x}",
            plan.output_len, output_len
        )));
    }
    check_sbat_bytes(output, &plan, sbat)?;
    Ok(plan)
}

/// Semantic comparison: required PE fields and the appended bytes must
/// match. objcopy's DOS-header/timestamp/checksum rewrites are tolerated.
pub fn verify_semantic(input: &[u8], output: &[u8], sbat: &[u8]) -> Result<PatchPlan, Error> {
    crate::sbat::validate(sbat)?;
    verify_semantic_inner(input, output, sbat)
}

/// Strict comparison: the output must be byte-identical to this tool's
/// deterministic append.
pub fn verify_strict(input: &[u8], output: &[u8], sbat: &[u8]) -> Result<PatchPlan, Error> {
    crate::sbat::validate(sbat)?;
    let (expected, plan) = build(input, sbat)?;
    if expected != output {
        let mut at = 0usize;
        let max = expected.len().min(output.len());
        while at < max && expected[at] == output[at] {
            at += 1;
        }
        let got = output.get(at).copied();
        let want = expected.get(at).copied();
        return Err(Error::Verify(format!(
            "first difference at 0x{at:x}: expected {}, got {}",
            want.map(|b| format!("0x{b:02x}"))
                .unwrap_or_else(|| "EOF".into()),
            got.map(|b| format!("0x{b:02x}"))
                .unwrap_or_else(|| "EOF".into())
        )));
    }
    // Parse/field checks catch a malformed plan even if the byte compare
    // somehow passes (defence in depth).
    let in_info = pe::parse(input)?;
    let out_info = pe::parse(output)?;
    check_output_fields(&in_info, &out_info, &plan)?;
    check_sbat_bytes(output, &plan, sbat)?;
    Ok(plan)
}

/// Build and verify the output in memory. This is the function the CLI
/// feeds to `write_atomic`.
pub fn apply(input: &[u8], sbat: &[u8]) -> Result<(Vec<u8>, PatchPlan), Error> {
    let (output, plan) = build(input, sbat)?;
    verify_semantic_inner(input, &output, sbat)?;
    Ok((output, plan))
}

/// Write `bytes` through a same-directory temporary file. The temporary is
/// flushed, re-read and compared, then renamed; a failure removes it.
pub fn write_atomic(path: &Path, bytes: &[u8], force: bool) -> Result<(), Error> {
    if let Ok(md) = fs::symlink_metadata(path) {
        if md.file_type().is_symlink() {
            return Err(Error::Io(format!(
                "refusing to replace a symlink: '{}'",
                path.display()
            )));
        }
        if !md.is_file() {
            return Err(Error::Io(format!(
                "output is not a regular file: '{}'",
                path.display()
            )));
        }
        if !force {
            return Err(Error::OutputExists);
        }
    }

    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        return Err(Error::Io(format!(
            "output directory does not exist: '{}'",
            parent.display()
        )));
    }
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("pe-sbat-output");

    let mut tmp: Option<PathBuf> = None;
    for attempt in 0..1000u32 {
        let candidate = parent.join(format!(".{name}.tmp-{}-{attempt}", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                let result = file.write_all(bytes).and_then(|_| file.sync_all());
                drop(file);
                if let Err(e) = result {
                    let _ = fs::remove_file(&candidate);
                    return Err(Error::Io(format!(
                        "cannot write temporary output '{}': {e}",
                        candidate.display()
                    )));
                }
                tmp = Some(candidate);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(Error::Io(format!(
                    "cannot create temporary output in '{}': {e}",
                    parent.display()
                )))
            }
        }
    }
    let tmp = tmp.ok_or_else(|| {
        Error::Io(format!(
            "cannot create a unique temporary output in '{}'",
            parent.display()
        ))
    })?;

    let on_disk = match fs::read(&tmp) {
        Ok(v) => v,
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            return Err(Error::Io(format!(
                "cannot re-read temporary output '{}': {e}",
                tmp.display()
            )));
        }
    };
    if on_disk != bytes {
        let _ = fs::remove_file(&tmp);
        return Err(Error::Io(
            "temporary output does not match the bytes just written".into(),
        ));
    }

    if path.exists() {
        if !force {
            let _ = fs::remove_file(&tmp);
            return Err(Error::OutputExists);
        }
        if let Err(e) = fs::remove_file(path) {
            let _ = fs::remove_file(&tmp);
            return Err(Error::Io(format!(
                "cannot replace '{}': {e}",
                path.display()
            )));
        }
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(Error::Io(format!(
            "cannot rename temporary output to '{}': {e}",
            path.display()
        )));
    }
    Ok(())
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    fn normalized(p: &Path) -> String {
        let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
        let s = abs.to_string_lossy().replace('\\', "/");
        #[cfg(windows)]
        let s = s.to_ascii_lowercase();
        s
    }
    normalized(a) == normalized(b)
}
