//! `pe-sbat` CLI: inspect, append and verify a `.sbat` PE section.
//! Runtime strings are English; the tool never signs, never touches keys,
//! and never writes anything except the explicit output path.

use pe_sbat::error::Error;
use pe_sbat::hash;
use pe_sbat::patch::{self, PatchPlan};
use pe_sbat::pe::{self, PeInfo};
use pe_sbat::sbat;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("pe-sbat: error: {}: {}", err.code(), err);
            if err.is_usage() {
                ExitCode::from(2)
            } else {
                ExitCode::from(1)
            }
        }
    }
}

fn help_text() -> String {
    format!(
        "pe-sbat {VERSION} - native PE32/PE32+ .sbat section tool\n\
         \n\
         Usage:\n\
           pe-sbat info <efi> [--json]\n\
           pe-sbat add-sbat --input <efi> --output <efi> --sbat <csv> [--force]\n\
           pe-sbat verify --input <unsigned> --output <patched> --sbat <csv> [--strict]\n\
           pe-sbat hash <efi> [--json]\n\
         \n\
         Commands:\n\
           info       Read-only dump of PE headers, sections and certificate table.\n\
           add-sbat   Append one .sbat section to an unsigned PE image.\n\
           verify     Check an appended image. Default comparison is semantic;\n\
                      --strict requires byte-identical output from this tool.\n\
           hash       Print the shim/MokManager PE image hash and the file SHA-256.\n\
         \n\
         Safety:\n\
           The tool refuses signed input, existing .sbat sections, and images\n\
           without 40 bytes of section-table headroom. It does not sign, does\n\
           not manage keys/MOK/shim, and does not touch GPU, firmware or NVRAM.\n\
         \n\
         Exit codes: 0 success, 1 refused/failed, 2 usage error.\n"
    )
}

fn usage(message: impl Into<String>) -> Error {
    eprintln!("{}", help_text());
    Error::Usage(message.into())
}

fn run() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first().map(String::as_str) else {
        return Err(usage("missing command"));
    };

    match command {
        "-h" | "--help" | "help" => {
            print!("{}", help_text());
            Ok(())
        }
        "-V" | "--version" | "version" => {
            println!("pe-sbat {VERSION}");
            Ok(())
        }
        "info" => cmd_info(&args[1..]),
        "add-sbat" => cmd_add_sbat(&args[1..]),
        "verify" => cmd_verify(&args[1..]),
        "hash" => cmd_hash(&args[1..]),
        other => Err(usage(format!("unknown command '{other}'"))),
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>, Error> {
    fs::read(path).map_err(|e| Error::Io(format!("cannot read '{}': {e}", path.display())))
}

fn cmd_info(args: &[String]) -> Result<(), Error> {
    let mut path: Option<PathBuf> = None;
    let mut json = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => json = true,
            "-h" | "--help" => {
                print!("{}", help_text());
                return Ok(());
            }
            flag if flag.starts_with('-') => {
                return Err(usage(format!("unknown info option '{flag}'")))
            }
            value => {
                if path.is_some() {
                    return Err(usage(format!("unexpected argument '{value}'")));
                }
                path = Some(PathBuf::from(value));
            }
        }
        i += 1;
    }
    let path = path.ok_or_else(|| usage("info needs a PE path"))?;
    let data = read_file(&path)?;
    let info = pe::parse(&data)?;
    if json {
        println!("{}", info_json(&path, &info));
    } else {
        print_info_text(&path, &info);
    }
    Ok(())
}

fn print_info_text(path: &Path, info: &PeInfo) {
    println!("file: {}", path.display());
    println!(
        "format: {} (0x{:04x})",
        if info.is_pe32_plus() { "PE32+" } else { "PE32" },
        info.magic
    );
    println!("machine: 0x{:04x}", info.machine);
    println!("sections: {}", info.number_of_sections);
    println!("image base: 0x{:x}", info.image_base);
    println!("section alignment: 0x{:x}", info.section_alignment);
    println!("file alignment: 0x{:x}", info.file_alignment);
    println!("size of image: 0x{:x}", info.size_of_image);
    println!("size of headers: 0x{:x}", info.size_of_headers);
    println!(
        "size of initialized data: 0x{:x}",
        info.size_of_initialized_data
    );
    println!("checksum: 0x{:x}", info.checksum);
    if info.is_signed() {
        println!(
            "certificate table: offset 0x{:x}, size 0x{:x}",
            info.certificate_offset, info.certificate_size
        );
    } else {
        println!("certificate table: none");
    }
    println!("signed: {}", if info.is_signed() { "yes" } else { "no" });
    println!("sbat: {}", if info.has_sbat() { "yes" } else { "no" });
    println!(
        "section table: 0x{:x}..0x{:x}",
        info.section_table_offset,
        info.section_table_end()
            .unwrap_or(info.section_table_offset)
    );
    println!();
    println!(
        "  #  {:<8} {:>10} {:>18} {:>10} {:>10} {:>10}  characteristics",
        "name", "RVA", "VMA", "VSize", "RawPtr", "RawSize"
    );
    for (i, section) in info.sections.iter().enumerate() {
        println!(
            "  {:<2} {:<8} 0x{:08x} 0x{:016x} 0x{:08x} 0x{:08x} 0x{:08x}  0x{:08x}",
            i,
            section.name_str(),
            section.virtual_address,
            info.absolute_va(section.virtual_address),
            section.virtual_size,
            section.pointer_to_raw_data,
            section.size_of_raw_data,
            section.characteristics
        );
    }
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for c in input.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn info_json(path: &Path, info: &PeInfo) -> String {
    let sections: Vec<String> = info
        .sections
        .iter()
        .enumerate()
        .map(|(i, s)| {
            format!(
                "{{\"index\":{i},\"name\":\"{}\",\"rva\":\"0x{:x}\",\"vma\":\"0x{:x}\",\"virtual_size\":{},\"raw_pointer\":\"0x{:x}\",\"raw_size\":{},\"characteristics\":\"0x{:x}\"}}",
                json_escape(&s.name_str()),
                s.virtual_address,
                info.absolute_va(s.virtual_address),
                s.virtual_size,
                s.pointer_to_raw_data,
                s.size_of_raw_data,
                s.characteristics
            )
        })
        .collect();
    let cert = match info.certificate_dir_offset {
        Some(off) => format!(
            "{{\"directory_entry\":\"0x{off:x}\",\"offset\":\"0x{:x}\",\"size\":\"0x{:x}\"}}",
            info.certificate_offset, info.certificate_size
        ),
        None => "null".to_string(),
    };
    format!(
        "{{\"schema\":\"pe-sbat-info/1\",\"path\":\"{}\",\"format\":\"{}\",\"magic\":\"0x{:x}\",\"machine\":\"0x{:x}\",\"number_of_sections\":{},\"image_base\":\"0x{:x}\",\"section_alignment\":\"0x{:x}\",\"file_alignment\":\"0x{:x}\",\"size_of_image\":{},\"size_of_headers\":{},\"size_of_initialized_data\":{},\"checksum\":\"0x{:x}\",\"signed\":{},\"has_sbat\":{},\"certificate_table\":{},\"sections\":[{}]}}",
        json_escape(&path.to_string_lossy()),
        if info.is_pe32_plus() { "PE32+" } else { "PE32" },
        info.magic,
        info.machine,
        info.number_of_sections,
        info.image_base,
        info.section_alignment,
        info.file_alignment,
        info.size_of_image,
        info.size_of_headers,
        info.size_of_initialized_data,
        info.checksum,
        info.is_signed(),
        info.has_sbat(),
        cert,
        sections.join(",")
    )
}

fn cmd_add_sbat(args: &[String]) -> Result<(), Error> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut sbat_path: Option<PathBuf> = None;
    let mut force = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--input" => input = Some(PathBuf::from(need_value(args, &mut i, "--input")?)),
            "--output" => output = Some(PathBuf::from(need_value(args, &mut i, "--output")?)),
            "--sbat" => sbat_path = Some(PathBuf::from(need_value(args, &mut i, "--sbat")?)),
            "--force" => force = true,
            "-h" | "--help" => {
                print!("{}", help_text());
                return Ok(());
            }
            flag => return Err(usage(format!("unknown add-sbat option '{flag}'"))),
        }
        i += 1;
    }
    let input = input.ok_or_else(|| usage("add-sbat needs --input"))?;
    let output = output.ok_or_else(|| usage("add-sbat needs --output"))?;
    let sbat_path = sbat_path.ok_or_else(|| usage("add-sbat needs --sbat"))?;
    if patch::same_path(&input, &output) {
        return Err(Error::SamePath);
    }
    let input_bytes = read_file(&input)?;
    let sbat_bytes = sbat::read(&sbat_path)?;
    if output.exists() && !force {
        return Err(Error::OutputExists);
    }
    let (patched, plan) = patch::apply(&input_bytes, &sbat_bytes)?;
    patch::write_atomic(&output, &patched, force)?;

    println!("patched: {} -> {}", input.display(), output.display());
    print_plan(&plan);
    println!("sha256: {}", hash::sha256_hex(&patched));
    Ok(())
}

fn print_plan(plan: &PatchPlan) {
    println!("sections: {} -> {}", plan.old_sections, plan.new_sections);
    println!(
        ".sbat: VA 0x{:x} (VMA 0x{:x}) VSize 0x{:x} RawPtr 0x{:x} RawSize 0x{:x}",
        plan.new_va, plan.new_vma, plan.sbat_len, plan.new_raw_ptr, plan.new_raw_size
    );
    println!(
        "size of image: 0x{:x} -> 0x{:x}",
        plan.old_size_of_image, plan.new_size_of_image
    );
    println!(
        "size of initialized data: 0x{:x} -> 0x{:x}",
        plan.old_size_of_initialized_data, plan.new_size_of_initialized_data
    );
    println!(
        "file length: 0x{:x} -> 0x{:x}",
        plan.old_file_len, plan.output_len
    );
}

fn cmd_verify(args: &[String]) -> Result<(), Error> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut sbat_path: Option<PathBuf> = None;
    let mut strict = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--input" => input = Some(PathBuf::from(need_value(args, &mut i, "--input")?)),
            "--output" => output = Some(PathBuf::from(need_value(args, &mut i, "--output")?)),
            "--sbat" => sbat_path = Some(PathBuf::from(need_value(args, &mut i, "--sbat")?)),
            "--strict" => strict = true,
            "-h" | "--help" => {
                print!("{}", help_text());
                return Ok(());
            }
            flag => return Err(usage(format!("unknown verify option '{flag}'"))),
        }
        i += 1;
    }
    let input = input.ok_or_else(|| usage("verify needs --input"))?;
    let output = output.ok_or_else(|| usage("verify needs --output"))?;
    let sbat_path = sbat_path.ok_or_else(|| usage("verify needs --sbat"))?;
    let input_bytes = read_file(&input)?;
    let output_bytes = read_file(&output)?;
    let sbat_bytes = sbat::read(&sbat_path)?;
    let plan = if strict {
        patch::verify_strict(&input_bytes, &output_bytes, &sbat_bytes)?
    } else {
        patch::verify_semantic(&input_bytes, &output_bytes, &sbat_bytes)?
    };
    println!(
        "OK: {}",
        if strict {
            "strict byte match"
        } else {
            "semantic match"
        }
    );
    print_plan(&plan);
    Ok(())
}

fn cmd_hash(args: &[String]) -> Result<(), Error> {
    let mut path: Option<PathBuf> = None;
    let mut json = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => json = true,
            "-h" | "--help" => {
                print!("{}", help_text());
                return Ok(());
            }
            flag if flag.starts_with('-') => {
                return Err(usage(format!("unknown hash option '{flag}'")))
            }
            value => {
                if path.is_some() {
                    return Err(usage(format!("unexpected argument '{value}'")));
                }
                path = Some(PathBuf::from(value));
            }
        }
        i += 1;
    }
    let path = path.ok_or_else(|| usage("hash needs a PE path"))?;
    let data = read_file(&path)?;
    let info = pe::parse(&data)?;
    let image = hash::image_hash(&data, &info)?;
    let file = hash::sha256_hex(&data);
    if json {
        println!(
            "{{\"schema\":\"pe-sbat-hash/1\",\"path\":\"{}\",\"image_sha256\":\"{}\",\"file_sha256\":\"{}\"}}",
            json_escape(&path.to_string_lossy()),
            image,
            file
        );
    } else {
        println!("file: {}", path.display());
        println!("image-sha256: {image}");
        println!("file-sha256: {file}");
    }
    Ok(())
}

fn need_value(args: &[String], i: &mut usize, flag: &str) -> Result<String, Error> {
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| usage(format!("{flag} needs a value")))
}
