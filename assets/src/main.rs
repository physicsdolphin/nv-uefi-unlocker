//! CLI: generate | extract <source.tar.xz> <outdir> | fw <package.tar.zst> <outdir>

use std::path::{Path, PathBuf};

use assets::manifest::ga102_610 as pins;

/// tty-gated ANSI colors, the make-usbroot semantic palette: green = a
/// verified success line, cyan = a stage step. NO_COLOR honored; piped
/// output stays plain so the log files never gain escape codes.
fn color_enabled() -> bool {
    std::io::IsTerminal::is_terminal(&std::io::stdout())
        && std::env::var_os("NO_COLOR").is_none()
}
fn c_ok(m: &str) -> String {
    if color_enabled() { format!("[32m[ok] {m}[0m") } else { format!("[ok] {m}") }
}
/// One verified-asset line: green [ok], cyan filename, plain size
/// (mirrors the make-usbroot asset table).
fn c_step(m: &str) -> String {
    if !color_enabled() {
        return m.to_string();
    }
    // Tag-only coloring (2026-11-20, user preference): "[generate] rest"
    // colors the tag, the content stays default.
    if let Some(close) = m.find(']') {
        if m.starts_with('[') {
            return format!("\x1b[36m{}\x1b[0m{}", &m[..=close], &m[close + 1..]);
        }
    }
    format!("\x1b[36m{m}\x1b[0m")
}
fn verified_line(prefix: &str, name: &str, len: usize, suffix: &str) {
    let tail = if suffix.is_empty() { String::new() } else { format!(" {suffix}") };
    if color_enabled() {
        println!("[32m[ok][0m [95m{prefix}{name}[0m: [93m{} bytes[0m,[32m SHA-256 verified[0m{tail}", len);
    } else {
        println!("[ok] {prefix}{name}: {} bytes, SHA-256 verified{tail}", len);
    }
}

fn safe_family_name(f: &str) -> bool {
    !f.is_empty()
        && f.len() <= 32
        && f.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn hash_line(prefix: &str, name: &str, len: usize, digest: &str, suffix: &str) {
    let tail = if suffix.is_empty() { String::new() } else { format!(" {suffix}") };
    println!("[ok] {prefix}{name}: {len} bytes, sha256 {digest}{tail}");
}

/// Raw extracted BINDATA sources (the `*_raw.c` dumps) are forensics
/// material - 100-440 KiB of dead weight on a USB root the loader never
/// reads. Emission is opt-in: set ASSETS_DEBUG_C=1 to keep them (they never
/// enter git either way); the make-usbroot makers never set it.
fn write_debug_c(outdir: &Path, name: &str, data: &[u8]) -> Result<(), String> {
    let on = std::env::var_os("ASSETS_DEBUG_C")
        .map(|v| v == "1")
        .unwrap_or(false);
    if on {
        std::fs::write(outdir.join(name), data).map_err(|e| e.to_string())?;
        println!("debug dump {name} (ASSETS_DEBUG_C=1): {} bytes", data.len());
    }
    Ok(())
}

fn extract(source: &Path, outdir: &Path) -> Result<(), String> {
    use assets::booter::{build_bundle, build_gsp_boot};
    use assets::manifest::sha256_hex;

    let booter_src = assets::archive::extract_member_xz(
        source,
        &format!("NVIDIA-kernel-module-source-{}/src/nvidia/generated/{}", "610.43.03", pins::BINDATA_BOOTER_LOAD),
    )
    .map_err(|e| e.to_string())?;
    if sha256_hex(&booter_src) != pins::BINDATA_BOOTER_LOAD_SHA256 {
        return Err("pinned generated source mismatch (booter)".into());
    }
    let boot_src = assets::archive::extract_member_xz(
        source,
        &format!("NVIDIA-kernel-module-source-{}/src/nvidia/generated/{}", "610.43.03", pins::BINDATA_GSP_RM_BOOT),
    )
    .map_err(|e| e.to_string())?;
    if sha256_hex(&boot_src) != pins::BINDATA_GSP_RM_BOOT_SHA256 {
        return Err("pinned generated source mismatch (gsp rm boot)".into());
    }

    let booter_text = String::from_utf8(booter_src).map_err(|_| "non-ascii generated source")?;
    let boot_text = String::from_utf8(boot_src).map_err(|_| "non-ascii generated source")?;

    let booter = build_bundle(&booter_text).map_err(|e| e.to_string())?;
    let (image, desc) = build_gsp_boot(&boot_text).map_err(|e| e.to_string())?;

    let blobs = [
        ("booter_load_ga102.bin", booter, pins::DERIVED_BOOTER_LOAD),
        ("gsp_boot_ga102.bin", image, pins::DERIVED_GSP_BOOT),
        ("gsp_boot_desc_ga102.bin", desc, pins::DERIVED_GSP_BOOT_DESC),
    ];
    std::fs::create_dir_all(outdir).map_err(|e| e.to_string())?;
    for (name, data, pinned) in blobs {
        let digest = sha256_hex(&data);
        if digest != pinned {
            return Err(format!("derived asset differs from pinned SHA-256: {name} ({digest})"));
        }
        std::fs::write(outdir.join(name), &data).map_err(|e| e.to_string())?;
        verified_line("derived ", name, data.len(), "");
    }
    Ok(())
}

fn fw(package: &Path, outdir: &Path) -> Result<(), String> {
    use assets::manifest::sha256_hex;

    std::fs::create_dir_all(outdir).map_err(|e| e.to_string())?;
    for (path, pin, out_name) in [
        (pins::GSP_GA10X_PATH, pins::GSP_GA10X_SHA256, "gsp_ga10x.bin"),
        (pins::GSP_TU10X_PATH, pins::GSP_TU10X_SHA256, "gsp_tu10x.bin"),
    ] {
        let gsp = assets::archive::extract_member_zst(package, path).map_err(|e| e.to_string())?;
        let digest = sha256_hex(&gsp);
        if digest != pin {
            return Err(format!("{out_name} SHA-256 mismatch ({digest})"));
        }
        std::fs::write(outdir.join(out_name), &gsp).map_err(|e| e.to_string())?;
        println!("{out_name}: {} bytes, SHA-256 verified", gsp.len());

        // Section inventory (identity record; sections themselves stay out of git).
        for s in assets::elf::sections(&gsp).map_err(|e| e.to_string())? {
            println!("  {out_name} section {} size {:#x}", s.name, s.size);
        }
    }
    Ok(())
}

/// First-party transport: extract the pinned GSP firmware from the NVIDIA
/// makeself .run installer (issue #212). Same inner hash gate as `fw` - the
/// container differs, the pinned bytes do not.
fn fw_run(installer: &Path, outdir: &Path) -> Result<(), String> {
    use assets::manifest::sha256_hex;

    std::fs::create_dir_all(outdir).map_err(|e| e.to_string())?;
    for (path, pin, out_name) in [
        (pins::GSP_GA10X_RUN_PATH, pins::GSP_GA10X_SHA256, "gsp_ga10x.bin"),
        (pins::GSP_TU10X_RUN_PATH, pins::GSP_TU10X_SHA256, "gsp_tu10x.bin"),
    ] {
        let gsp = assets::archive::extract_member_run(installer, path).map_err(|e| e.to_string())?;
        let digest = sha256_hex(&gsp);
        if digest != pin {
            return Err(format!("{out_name} SHA-256 mismatch ({digest})"));
        }
        std::fs::write(outdir.join(out_name), &gsp).map_err(|e| e.to_string())?;
        println!("{out_name}: {} bytes, SHA-256 verified (first-party .run)", gsp.len());

        for s in assets::elf::sections(&gsp).map_err(|e| e.to_string())? {
            println!("  {out_name} section {} size {:#x}", s.name, s.size);
        }
    }
    Ok(())
}

fn vbios(rom: &Path) -> Result<(), String> {
    use assets::vbios;

    let raw = std::fs::read(rom).map_err(|e| format!("read: {e}"))?;
    // Some dump tools wrap the image (e.g. NVGI/euda headers). Use the
    // shared romcore locator: 0xAA55 whose +0x18 PCIR pointer resolves to a
    // real PCI data structure (PCIR/NPDS/RGIS) - the old %4 heuristic here
    // accepted bogus wrappers and diverged from extract-gop.
    let start = locate_rom_start(&raw);
    if raw
        .get(start..)
        .and_then(|s| s.get(..2))
        != Some(b"\x55\xaa".as_slice())
    {
        return Err("not a VBIOS image (no 0xAA55 with valid PCIR data structure found)".into());
    }
    if start > 0 {
        println!("dump prefix: {start:#x} bytes stripped (tool wrapper)");
    }
    let img = &raw[start..];
    println!(
        "rom: {} bytes, first-64KiB crc32 {:#010x} (compare against M1 NV_PROM sample)",
        img.len(),
        crc32fast::hash(&img[..img.len().min(0x10000)])
    );
    let bit = vbios::find_bit_header(img).map_err(|e| e.to_string())?;
    let expansion = vbios::find_expansion_offset(img).map_err(|e| e.to_string())?;
    println!("BIT header @ {bit:#x}, expansion image @ {expansion:#x}");
    let (entries, _, table) = vbios::find_ucode_table(img).map_err(|e| e.to_string())?;
    println!("ucode table @ {table:#x}: {} entries", entries.len());
    for e in &entries {
        let name = match e.app_id {
            0x01 => "PRE_OS",
            0x05 => "FIRMWARE_SEC_LIC",
            0x08 => "LS_UDE",
            0x45 => "FWSEC_DBG",
            0x85 => "FWSEC_PROD",
            _ => "?",
        };
        let desc = vbios::parse_desc(img, expansion, e);
        let extra = match desc {
            Ok(vbios::Desc::V1(d)) => format!(
                "V1{} stored {:#x} imem {:#x} dmem {:#x}",
                if d.encrypted { " [ENCRYPTED]" } else { "" },
                d.stored_size, d.imem_load_size, d.dmem_load_size
            ),
            Ok(vbios::Desc::V2(d)) => format!(
                "V2 stored {:#x} imem {:#x} dmem {:#x} sec {:#x}+{:#x}",
                d.stored_size, d.imem_load_size, d.dmem_load_size, d.imem_sec_base, d.imem_sec_size
            ),
            Ok(vbios::Desc::V3(d)) => format!(
                "V3 stored {:#x} imem {:#x} dmem {:#x} sigs {} versions {:#x}",
                d.stored_size, d.imem_load_size, d.dmem_load_size, d.signature_count, d.signature_versions
            ),
            Err(err) => format!("desc error: {err}"),
        };
        println!("  app {:#04x} {} target {:#04x} {extra}", e.app_id, name, e.target_id);
    }
    Ok(())
}

/// Proven BOOT_DIRECT bootloader slice: verify the cmp50hx GspRmBoot debug
/// archive (pinned sha) and emit its first 0x6000 bytes as gsp_boot_tu10x.bin
/// — the exact image our TU106 unlock fired with, and the same input the
/// 50HX/40HX/chenxluo Windows runs fed the booter. The GspRmBoot archive is
/// Turing-shared (the driver generates only a TU102 one), so tu11x sticks
/// slice the same bytes under their own name.
fn slice_proven_rm_boot(blob: &Path, outdir: &Path, family: &str) -> Result<(), String> {
    use assets::manifest::{sha256_hex, tu10x_610 as pins};
    if !safe_family_name(family) {
        return Err(format!("refusing unsafe family name {family:?}"));
    }
    let data = std::fs::read(blob).map_err(|e| format!("read: {e}"))?;
    let src_digest = sha256_hex(&data);
    if src_digest != pins::PROVEN_RM_BOOT_SLICE_SRC_SHA256 {
        return Err(format!(
            "proven GspRmBoot blob mismatch: got {src_digest} want {} (pinned cmp50hx gsp_rm_boot_dbg.bin only)",
            pins::PROVEN_RM_BOOT_SLICE_SRC_SHA256
        ));
    }
    if data.len() < pins::PROVEN_RM_BOOT_SLICE_LEN {
        return Err(format!(
            "proven GspRmBoot blob too short: {} < {}",
            data.len(),
            pins::PROVEN_RM_BOOT_SLICE_LEN
        ));
    }
    let slice = &data[..pins::PROVEN_RM_BOOT_SLICE_LEN];
    let digest = sha256_hex(slice);
    if digest != pins::PROVEN_RM_BOOT_SLICE_SHA256 {
        return Err(format!("proven slice mismatch: {digest}"));
    }
    std::fs::create_dir_all(outdir).map_err(|e| e.to_string())?;
    std::fs::write(outdir.join(format!("gsp_boot_{family}.bin")), slice).map_err(|e| e.to_string())?;
    verified_line("", &format!("gsp_boot_{family}.bin"), slice.len(),
        "(proven BL slice, fired on TU106 2026-10-27; Turing-shared)");
    Ok(())
}

/// TU116/TU117 (GTX 16 / CMP 30HX) booter route — issue #151. The die-keyed
/// parts come from the pinned TU116 archive (image 58880B, patch slot
/// 0x8600, own 16B prod signature); the GspRmBoot desc and the generic
/// falcon BL are Turing-shared and rebuild from the same TU102 sources as
/// extract-tu10x (the driver ships no _TU116 archives for them).
fn extract_tu11x(source: &Path, outdir: &Path) -> Result<(), String> {
    use assets::booter::{build_bundle_direct, build_gsp_boot_v4};
    use assets::manifest::{sha256_hex, tu11x_610 as pins};
    let root = "NVIDIA-kernel-module-source-610.43.03/src/nvidia/generated/";
    let write_derived = |name: &str, data: &[u8], pinned: &str| -> Result<(), String> {
        let digest = sha256_hex(data);
        if pinned != "UNMEASURED" && digest != pinned {
            return Err(format!("TU116 derived asset mismatch: {name} ({digest})"));
        }
        std::fs::write(outdir.join(name), data).map_err(|e| e.to_string())?;
        if pinned == "UNMEASURED" {
            println!("{}", c_ok(&format!("PIN-ME {name}: {} bytes, sha256 {digest}", data.len())));
        } else {
            verified_line("TU116 derived ", name, data.len(), "");
        }
        Ok(())
    };
    std::fs::create_dir_all(outdir).map_err(|e| e.to_string())?;
    // Die-keyed booter: the TU116 archive.
    let booter_src = assets::archive::extract_member_xz(source, &format!("{root}{}", pins::BINDATA_BOOTER_LOAD))
        .map_err(|e| e.to_string())?;
    if sha256_hex(&booter_src) != pins::BINDATA_BOOTER_LOAD_SHA256 {
        return Err("pinned TU116 generated source mismatch (booter)".into());
    }
    // Turing-shared GspRmBoot: same TU102 source extract-tu10x pins.
    let boot_src = assets::archive::extract_member_xz(source, &format!("{root}{}", pins::BINDATA_GSP_RM_BOOT))
        .map_err(|e| e.to_string())?;
    if sha256_hex(&boot_src) != pins::BINDATA_GSP_RM_BOOT_SHA256 {
        return Err("pinned Turing generated source mismatch (gsp rm boot)".into());
    }
    let booter = build_bundle_direct(&String::from_utf8(booter_src.clone()).map_err(|_| "non-ascii")?)
        .map_err(|e| e.to_string())?;
    let (_image, desc) = build_gsp_boot_v4(&String::from_utf8(boot_src.clone()).map_err(|_| "non-ascii")?)
        .map_err(|e| e.to_string())?;
    // Turing-shared generic falcon BL for the FWSEC fire (TU102 source).
    let bl_src = assets::archive::extract_member_xz(source, &format!("{root}{}", pins::BINDATA_SEC2_BL))
        .map_err(|e| e.to_string())?;
    if pins::BINDATA_SEC2_BL_SHA256 != "UNMEASURED" && sha256_hex(&bl_src) != pins::BINDATA_SEC2_BL_SHA256 {
        return Err("pinned Turing generated source mismatch (sec2 bl)".into());
    }
    let bl = assets::bindata::array_bytes(
        &String::from_utf8(bl_src.clone()).map_err(|_| "non-ascii")?,
        "UCODE_IMAGE",
    )
    .map_err(|e| e.to_string())?
    .data;
    // Raw generated sources stay on disk for forensics (never enter git;
    // ASSETS_DEBUG_C=1 opts in - see write_debug_c).
    write_debug_c(outdir, "booter_load_tu11x_raw.c", &booter_src)?;
    write_debug_c(outdir, "gsp_boot_tu11x_raw.c", &boot_src)?;
    write_debug_c(outdir, "sec2_bl_tu11x_raw.c", &bl_src)?;
    write_derived("booter_load_tu11x.bin", &booter, pins::DERIVED_BOOTER_LOAD)?;
    write_derived("gsp_boot_desc_tu11x.bin", &desc, pins::DERIVED_GSP_BOOT_DESC)?;
    write_derived("sec2_bl_tu11x.bin", &bl, pins::DERIVED_SEC2_BL)?;
    Ok(())
}

fn extract_tu10x(source: &Path, outdir: &Path) -> Result<(), String> {
    use assets::booter::{build_bundle_direct, build_gsp_boot_v4};
    use assets::manifest::{sha256_hex, tu10x_610 as pins};
    let root = "NVIDIA-kernel-module-source-610.43.03/src/nvidia/generated/";
    let write_derived = |name: &str, data: &[u8], pinned: &str| -> Result<(), String> {        let digest = sha256_hex(data);
        if pinned != "UNMEASURED" && digest != pinned {
            return Err(format!("TU102 derived asset mismatch: {name} ({digest})"));
        }
        std::fs::write(outdir.join(name), data).map_err(|e| e.to_string())?;
        if pinned == "UNMEASURED" {
            println!("{}", c_ok(&format!("PIN-ME {name}: {} bytes, sha256 {digest}", data.len())));
        } else {
            verified_line("TU102 derived ", name, data.len(), "");
        }
        Ok(())
    };
    std::fs::create_dir_all(outdir).map_err(|e| e.to_string())?;
    let booter_src = assets::archive::extract_member_xz(source, &format!("{root}{}", pins::BINDATA_BOOTER_LOAD))
        .map_err(|e| e.to_string())?;
    if sha256_hex(&booter_src) != pins::BINDATA_BOOTER_LOAD_SHA256 {
        return Err("pinned TU102 generated source mismatch (booter)".into());
    }
    let boot_src = assets::archive::extract_member_xz(source, &format!("{root}{}", pins::BINDATA_GSP_RM_BOOT))
        .map_err(|e| e.to_string())?;
    if sha256_hex(&boot_src) != pins::BINDATA_GSP_RM_BOOT_SHA256 {
        return Err("pinned TU102 generated source mismatch (gsp rm boot)".into());
    }
    let booter = build_bundle_direct(&String::from_utf8(booter_src.clone()).map_err(|_| "non-ascii")?)
        .map_err(|e| e.to_string())?;
    let (image, desc) = build_gsp_boot_v4(&String::from_utf8(boot_src.clone()).map_err(|_| "non-ascii")?)
        .map_err(|e| e.to_string())?;
    // Generic falcon BL (WITH_LOADER loader for the Turing FWSEC fire).
    let bl_src = assets::archive::extract_member_xz(source, &format!("{root}{}", pins::BINDATA_SEC2_BL))
        .map_err(|e| e.to_string())?;
    if pins::BINDATA_SEC2_BL_SHA256 != "UNMEASURED" && sha256_hex(&bl_src) != pins::BINDATA_SEC2_BL_SHA256 {
        return Err("pinned TU102 generated source mismatch (sec2 bl)".into());
    }
    let bl = assets::bindata::array_bytes(
        &String::from_utf8(bl_src.clone()).map_err(|_| "non-ascii")?,
        "UCODE_IMAGE",
    )
    .map_err(|e| e.to_string())?
    .data;
    // Raw generated sources stay on disk for forensics (never enter git;
    // ASSETS_DEBUG_C=1 opts in - see write_debug_c).
    write_debug_c(outdir, "booter_load_tu10x_raw.c", &booter_src)?;
    write_debug_c(outdir, "gsp_boot_tu10x_raw.c", &boot_src)?;
    write_debug_c(outdir, "sec2_bl_tu10x_raw.c", &bl_src)?;
    write_derived("booter_load_tu10x.bin", &booter, pins::DERIVED_BOOTER_LOAD)?;
    write_derived("gsp_boot_tu10x.bin", &image, pins::DERIVED_GSP_BOOT)?;
    write_derived("gsp_boot_desc_tu10x.bin", &desc, pins::DERIVED_GSP_BOOT_DESC)?;
    write_derived("sec2_bl_tu10x.bin", &bl, pins::DERIVED_SEC2_BL)?;
    Ok(())
}

fn extract_scrub(source: &Path, outdir: &Path) -> Result<(), String> {
    use assets::booter::build_bundle;
    use assets::manifest::{ad102_610 as pins, sha256_hex};
    let root = "NVIDIA-kernel-module-source-610.43.03/src/nvidia/generated/";
    std::fs::create_dir_all(outdir).map_err(|e| e.to_string())?;
    let src = assets::archive::extract_member_xz(source, &format!("{root}{}", pins::SCRUB_BINDATA))
        .map_err(|e| e.to_string())?;
    if sha256_hex(&src) != pins::SCRUB_BINDATA_SHA256 {
        return Err("pinned SEC2 scrubber generated source mismatch".into());
    }
    let bundle = build_bundle(&String::from_utf8(src.clone()).map_err(|_| "non-ascii")?)
        .map_err(|e| e.to_string())?;
    write_debug_c(outdir, "scrubber_ad10x_raw.c", &src)?;
    let digest = sha256_hex(&bundle);
    if pins::SCRUB_DERIVED != "UNMEASURED" && digest != pins::SCRUB_DERIVED {
        return Err(format!("SEC2 scrubber derived mismatch: {digest}"));
    }
    std::fs::write(outdir.join("scrubber_ad10x.bin"), &bundle).map_err(|e| e.to_string())?;
    if pins::SCRUB_DERIVED == "UNMEASURED" {
        println!("{}", c_ok(&format!("PIN-ME scrubber_ad10x.bin: {} bytes, sha256 {digest}", bundle.len())));
    } else {
        verified_line("", "scrubber_ad10x.bin", bundle.len(), "");
    }
    Ok(())
}

/// Extract the GOP EFI expansion-ROM image (issue #107 native-GOP path).
///
/// Output = the complete code-type-0x03 image, compressed payload intact -
/// exactly the bytes the loader's gop_native path feeds through the
/// firmware's EFI_DECOMPRESS_PROTOCOL. NVIDIA firmware: the module stays
/// local (never committed, never distributed); the printed SHA-256 is the
/// pin the make-usbroot manifest records.
fn extract_gop(rom: &Path, outdir: Option<&Path>) -> Result<(), String> {
    let raw = std::fs::read(rom).map_err(|e| format!("read: {e}"))?;
    let start = locate_rom_start(&raw);
    let img = &raw[start..];

    let images = romcore::walk::efi_images(img).map_err(|e| format!("rom walk: {e}"))?;
    if images.is_empty() {
        return Err("no EFI (code-type-0x03) image on the PCIR chain".into());
    }
    if images.len() > 1 {
        println!("note: {} EFI images on the chain, using the first", images.len());
    }
    let efi = &images[0];
    let image = &img[efi.start..efi.start + efi.len];
    let header = romcore::efirom::EfiRomHeader::parse(image).map_err(|e| format!("efi header: {e}"))?;
    let payload = romcore::efirom::payload(image, &header).map_err(|e| format!("payload: {e}"))?;
    let digest = assets::manifest::sha256_hex(image);

    println!("EFI image: offset={:#x} len={:#x} (size512={})", efi.start, efi.len, header.size512);
    println!(
        "header: EfiSubsystem={} machine={:#06x} compression={} payload@{:#x}",
        header.efi_subsystem, header.efi_machine_type, header.compression_type, header.image_header_offset
    );
    println!(
        "payload: {} -> {} bytes",
        payload.compressed_size, payload.uncompressed_size
    );
    let pe_ok: String = if header.compression_type == romcore::efirom::COMPRESSION_EFI_STANDARD {
        "decompress at runtime via EFI_DECOMPRESS_PROTOCOL (loader)".to_string()
    } else if header.compression_type == 0 {
        match romcore::pe::parse(&image[payload.stream_offset..]) {
            Ok(p) => format!("PE ok: machine={:#06x} subsystem={} SizeOfImage={:#x}", p.machine, p.subsystem, p.size_of_image),
            Err(e) => format!("PE check failed: {e}"),
        }
    } else {
        "unknown compression type - loader will refuse".to_string()
    };
    println!("PE: {pe_ok}");
    println!("module SHA-256: {digest}");

    let outdir = outdir.unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(outdir).map_err(|e| format!("outdir: {e}"))?;
    let out = outdir.join("gop.efirom");
    std::fs::write(&out, image).map_err(|e| format!("write: {e}"))?;
    println!("wrote {} ({} bytes)", out.display(), image.len());
    Ok(())
}

/// Locate the real option-ROM start inside a dump (some tools wrap the
/// image, e.g. NVGI/euda). Single source: romcore::walk::locate_start
/// validates that the 0xAA55's PCIR pointer resolves to a real PCI data
/// structure (the %4 heuristic this used to have was fooled by Blackwell
/// euda wrappers). Shared with the vbios info command.
fn locate_rom_start(raw: &[u8]) -> usize {
    romcore::walk::locate_start(raw)
}

fn generate_ga102(args: &[String]) -> Result<(), String> {
    // Two pinned GA102 goldens: the default 44-write PLM-only all-AON
    // golden (`aon-all`, 632b6828...; #686 fix) and the historical 1-write
    // `default` (2a0aa1f8).
    let mut golden = "aon-all";
    let mut out: Option<PathBuf> = None;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--golden" => {
                i += 1;
                let v = args
                    .get(i)
                    .ok_or_else(|| "--golden requires a value (aon-all | default)".to_string())?;
                golden = v.as_str();
            }
            s if s.starts_with("--golden=") => {
                golden = &s["--golden=".len()..];
            }
            s if s.starts_with("--") => {
                return Err(format!("generate-ga102: unknown option '{s}'"));
            }
            s => {
                if out.is_some() {
                    return Err("generate-ga102: more than one output path".to_string());
                }
                out = Some(PathBuf::from(s));
            }
        }
        i += 1;
    }
    let out = out.unwrap_or_else(|| PathBuf::from("v67-ga102-four-plm.bin"));
    let (payload, label) = match golden {
        "aon-all" => (
            assets::payload::build_pinned_ga102_aon()?,
            "aon-all 44-write PLM-only default (2027-01-02; #686 fix)",
        ),
        "default" => (
            assets::payload::build_pinned_ga102()?,
            "legacy 1-write (2a0aa1f8...)",
        ),
        other => {
            return Err(format!(
                "generate-ga102: unknown --golden '{other}' (expected aon-all | default)"
            ))
        }
    };
    std::fs::write(&out, &payload).map_err(|e| e.to_string())?;
    println!(
        "{}",
        c_step(&format!(
            "[generate] wrote {} ({} bytes, SHA-256 verified; golden {label})",
            out.display(),
            payload.len()
        ))
    );
    Ok(())
}

fn generate_tu10x(args: &[String]) -> Result<(), String> {
    // Two pinned TU10x goldens: all-gates (default, 12-write SS +
    // Gen3/TPC/PMGR gates) and the historical `ss` two-write SS-only
    // image. The filename stays the historical four-plm name; the
    // selected bytes are SHA-pinned in payload.rs.
    let mut golden = "all-gates";
    let mut out: Option<PathBuf> = None;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--golden" => {
                i += 1;
                let v = args
                    .get(i)
                    .ok_or_else(|| "--golden requires a value (all-gates | ss)".to_string())?;
                golden = v.as_str();
            }
            s if s.starts_with("--golden=") => {
                golden = &s["--golden=".len()..];
            }
            s if s.starts_with("--") => {
                return Err(format!("generate-tu10x: unknown option '{s}'"));
            }
            s => {
                if out.is_some() {
                    return Err("generate-tu10x: more than one output path".to_string());
                }
                out = Some(PathBuf::from(s));
            }
        }
        i += 1;
    }
    let out = out.unwrap_or_else(|| PathBuf::from("v67-tu10x-four-plm.bin"));
    let (payload, label) = match golden {
        "all-gates" => (
            assets::payload::build_pinned_tu102()?,
            "all-gates 12-write",
        ),
        "ss" => (
            assets::payload::build_pinned_tu102_ss()?,
            "ss 2-write historical",
        ),
        other => {
            return Err(format!(
                "generate-tu10x: unknown --golden '{other}' (expected all-gates | ss)"
            ))
        }
    };
    std::fs::write(&out, &payload).map_err(|e| e.to_string())?;
    println!(
        "{}",
        c_step(&format!(
            "[generate] wrote {} ({} bytes, SHA-256 verified; golden {label})",
            out.display(),
            payload.len()
        ))
    );
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let usage = "usage: assets <generate [out.bin] | generate-ga102 [--golden aon-all|default] [out.bin] | generate-ad102 [out.bin] | generate-tu10x [--golden all-gates|ss] [out.bin] | generate-tu11x [out.bin] | generate-cmp-gen3|generate-cmp40hx [out.bin] | extract <src.tar.xz> <outdir> | extract-ad102 <src.tar.xz> <outdir> | extract-tu10x <src.tar.xz> <outdir> | extract-tu11x <src.tar.xz> <outdir> | extract-scrub <src.tar.xz> <outdir> | slice-proven-rm-boot <gsp_rm_boot_dbg.bin> <outdir> [tu10x|tu11x] | fw <pkg.tar.zst> <outdir> | fw-run <NVIDIA-*.run> <outdir> | gsp-sections <gsp.bin> <outdir> [all | family...] | vbios <rom>>";
    let result = match args.get(1).map(String::as_str) {
        Some("generate") => {
            let out: PathBuf = args
                .get(2)
                .cloned()
                .unwrap_or_else(|| "v67-ga102-610.43.03.bin".into())
                .into();
            assets::payload::build_pinned_ga102_aon().and_then(|payload| {
                std::fs::write(&out, &payload).map_err(|e| e.to_string())?;
                println!("{}", c_step(&format!("[generate] wrote {} ({} bytes, SHA-256 verified; GA102 default 44-write PLM-only all-AON golden)", out.display(), payload.len())));
                Ok(())
            })
        }
        Some("generate-ad102") => {
            let out: PathBuf = args
                .get(2)
                .cloned()
                .unwrap_or_else(|| "v67-ad102-610.43.03-four-plm.bin".into())
                .into();
            assets::payload::build_pinned_ad102().and_then(|payload| {
                std::fs::write(&out, &payload).map_err(|e| e.to_string())?;
                println!("{}", c_step(&format!("[generate] wrote {} ({} bytes, SHA-256 verified)", out.display(), payload.len())));
                Ok(())
            })
        }
        Some("generate-ga102") => generate_ga102(&args),
        Some("generate-tu10x") => generate_tu10x(&args),
        Some("generate-tu11x") => {
            let out: PathBuf = args
                .get(2)
                .cloned()
                .unwrap_or_else(|| "v67-tu11x-four-plm.bin".into())
                .into();
            assets::payload::build_pinned_tu116().and_then(|payload| {
                std::fs::write(&out, &payload).map_err(|e| e.to_string())?;
                println!("{}", c_step(&format!("[generate] wrote {} ({} bytes, SHA-256 verified; standard TU11x four-gate golden)", out.display(), payload.len())));
                Ok(())
            })
        }
        Some("generate-cmp-gen3") | Some("generate-cmp40hx") => {
            let out: PathBuf = args
                .get(2)
                .cloned()
                .unwrap_or_else(|| "v67-cmp40hx-gen3.bin".into())
                .into();
            assets::payload::build_pinned_cmp40_gen3().and_then(|payload| {
                std::fs::write(&out, &payload).map_err(|e| e.to_string())?;
                println!("{}", c_step(&format!("[generate] wrote {} ({} bytes, SHA-256 verified; falcgen cmp40hx full-unlock SS+gen3 six-write payload)", out.display(), payload.len())));
                Ok(())
            })
        }
        Some("extract") => match (args.get(2), args.get(3)) {
            (Some(s), Some(o)) => extract(Path::new(s), Path::new(o)),
            _ => Err(usage.to_string()),
        },
        Some("fw") => match (args.get(2), args.get(3)) {
            (Some(s), Some(o)) => fw(Path::new(s), Path::new(o)),
            _ => Err(usage.to_string()),
        },
        Some("fw-run") => match (args.get(2), args.get(3)) {
            (Some(s), Some(o)) => fw_run(Path::new(s), Path::new(o)),
            _ => Err(usage.to_string()),
        },
        Some("extract-tu10x") => match (args.get(2), args.get(3)) {
            (Some(s), Some(o)) => extract_tu10x(Path::new(s), Path::new(o)),
            _ => Err(usage.to_string()),
        },
        Some("extract-tu11x") => match (args.get(2), args.get(3)) {
            (Some(s), Some(o)) => extract_tu11x(Path::new(s), Path::new(o)),
            _ => Err(usage.to_string()),
        },
        // slice-proven-rm-boot <gsp_rm_boot_dbg.bin> <outdir> [tu10x|tu11x]
        // Verifies the pinned cmp50hx GspRmBoot debug archive and writes the
        // proven 24KiB bootloader slice as gsp_boot_<family>.bin (the
        // archive is Turing-shared; default family tu10x).
        Some("slice-proven-rm-boot") => match (args.get(2), args.get(3)) {
            (Some(s), Some(o)) => slice_proven_rm_boot(
                Path::new(s),
                Path::new(o),
                args.get(4).map(|s| s.as_str()).unwrap_or("tu10x"),
            ),
            _ => Err(usage.to_string()),
        },
        Some("extract-scrub") => match (args.get(2), args.get(3)) {
            (Some(src), Some(out)) => extract_scrub(Path::new(src), Path::new(out)),
            _ => Err(usage.to_string()),
        },
        Some("extract-ad102") => match (args.get(2), args.get(3)) {
            (Some(src), Some(out)) => extract_ad102(Path::new(src), Path::new(out)),
            _ => Err(usage.to_string()),
        },
        // gsp-sections <gsp.bin> <outdir> [all | family...]
        // Default export set = IN_SCOPE_SECTION_FAMILIES (RTX 20-40 only);
        // `all` or an explicit family list overrides for forensics.
        Some("gsp-sections") => match (args.get(2), args.get(3)) {
            (Some(s), Some(o)) => {
                let rest = &args[4..];
                let (families, explicit): (Vec<String>, bool) =
                    if rest.iter().any(|a| a == "all") {
                        (Vec::new(), false) // empty = every .fwsignature_ section
                    } else if rest.is_empty() {
                        (
                            IN_SCOPE_SECTION_FAMILIES.iter().map(|f| f.to_string()).collect(),
                            false,
                        )
                    } else {
                        (rest.to_vec(), true)
                    };
                gsp_sections(Path::new(s), Path::new(o), &families, explicit)
            }
            _ => Err(usage.to_string()),
        },
        Some("vbios") => match args.get(2) {
            Some(s) => vbios(Path::new(s)),
            _ => Err(usage.to_string()),
        },
        Some("extract-gop") => match args.get(2) {
            Some(s) => extract_gop(Path::new(s), args.get(3).map(PathBuf::from).as_deref()),
            _ => Err(usage.to_string()),
        },
        _ => Err(usage.to_string()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }

fn extract_ad102(source: &Path, outdir: &Path) -> Result<(), String> {
    use assets::booter::{build_bundle, build_gsp_boot};
    use assets::manifest::{ad102_610 as pins, sha256_hex};
    let root = "NVIDIA-kernel-module-source-610.43.03/src/nvidia/generated/";
    let booter_src = assets::archive::extract_member_xz(source, &format!("{root}{}", pins::BINDATA_BOOTER_LOAD))
        .map_err(|e| e.to_string())?;
    if sha256_hex(&booter_src) != pins::BINDATA_BOOTER_LOAD_SHA256 {
        return Err("pinned AD102 generated source mismatch (booter)".into());
    }
    let boot_src = assets::archive::extract_member_xz(source, &format!("{root}{}", pins::BINDATA_GSP_RM_BOOT))
        .map_err(|e| e.to_string())?;
    if sha256_hex(&boot_src) != pins::BINDATA_GSP_RM_BOOT_SHA256 {
        return Err("pinned AD102 generated source mismatch (gsp rm boot)".into());
    }
    let booter = build_bundle(&String::from_utf8(booter_src).map_err(|_| "non-ascii")?)
        .map_err(|e| e.to_string())?;
    let (image, desc) = build_gsp_boot(&String::from_utf8(boot_src).map_err(|_| "non-ascii")?)
        .map_err(|e| e.to_string())?;
    let blobs = [
        ("booter_load_ad102.bin", booter, pins::DERIVED_BOOTER_LOAD),
        ("gsp_boot_ad102.bin", image, pins::DERIVED_GSP_BOOT),
        ("gsp_boot_desc_ad102.bin", desc, pins::DERIVED_GSP_BOOT_DESC),
    ];
    std::fs::create_dir_all(outdir).map_err(|e| e.to_string())?;
    for (name, data, pinned) in blobs {
        let digest = sha256_hex(&data);
        if digest != pinned {
            return Err(format!("AD102 derived asset mismatch: {name} ({digest})"));
        }
        std::fs::write(outdir.join(name), &data).map_err(|e| e.to_string())?;
        verified_line("AD102 derived ", name, data.len(), "");
    }
    Ok(())
}

// The pinned 610 GSP ELF carries .fwsignature_ sections for every silicon
// family that driver supports - including Blackwell (gb10x/gb20x/gb10y/
// gb20y), Hopper (gh100), Grace (gr10x) and their cc_ confidential-compute
// variants. This project drives RTX 20-40 only, and make-usbroot points
// gsp-sections straight at the USB root, so the default export set is
// scoped to the in-scope families; `all` (or an explicit family list)
// restores the full export for forensics.
const IN_SCOPE_SECTION_FAMILIES: [&str; 5] = ["tu10x", "tu11x", "ga100", "ga10x", "ad10x"];

fn gsp_sections(
    gsp_bin: &Path,
    outdir: &Path,
    families: &[String],
    explicit: bool,
) -> Result<(), String> {
    use assets::manifest::sha256_hex;
    let img = std::fs::read(gsp_bin).map_err(|e| format!("read: {e}"))?;
    std::fs::create_dir_all(outdir).map_err(|e| e.to_string())?;
    for fam in families {
        if !safe_family_name(fam) {
            return Err(format!("refusing unsafe ELF family name {fam:?}"));
        }
    }
    // Export the requested family signature sections plus the image, named
    // for the loader's per-family lookup (fwimage_<fam>.bin /
    // fwsignature_<fam>.bin). An empty list = every section in the ELF.
    let all_sections = assets::elf::sections(&img).map_err(|e| e.to_string())?;
    let wanted = |fam: &str| families.is_empty() || families.iter().any(|f| f == fam);
    let mut exported: Vec<String> = Vec::new();
    for s in &all_sections {
        if let Some(fam) = s.name.strip_prefix(".fwsignature_") {
            if !safe_family_name(fam) {
                return Err(format!("refusing unsafe ELF section family name {fam:?}"));
            }
            if !wanted(fam) {
                println!("skipped fwsignature_{fam}: outside the RTX 20-40 export scope");
                continue;
            }
            let data = assets::elf::section_bytes(&img, &s.name).map_err(|e| e.to_string())?;
            std::fs::write(outdir.join(format!("fwsignature_{fam}.bin")), data)
                .map_err(|e| e.to_string())?;
            let digest = sha256_hex(data);
            hash_line("", &format!("fwsignature_{fam}.bin"), data.len(), &digest, "");
            exported.push(fam.to_string());
        }
    }
    if explicit {
        let missing: Vec<&str> = families
            .iter()
            .filter(|f| !exported.iter().any(|e| e == f.as_str()))
            .map(String::as_str)
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "requested signature family/families not present in ELF: {}",
                missing.join(", ")
            ));
        }
    }
    if exported.is_empty() {
        return Err("no .fwsignature_ sections exported from the ELF".into());
    }
    let fwimage = assets::elf::section_bytes(&img, ".fwimage").map_err(|e| e.to_string())?;
    let fwimage_digest = sha256_hex(fwimage);
    // The image itself is family-neutral; export one per signature family
    // present so each family dir is self-contained.
    for s in &all_sections {
        if let Some(fam) = s.name.strip_prefix(".fwsignature_") {
            if !safe_family_name(fam) {
                return Err(format!("refusing unsafe ELF section family name {fam:?}"));
            }
            if !wanted(fam) {
                continue;
            }
            std::fs::write(outdir.join(format!("fwimage_{fam}.bin")), fwimage)
                .map_err(|e| e.to_string())?;
            hash_line("", &format!("fwimage_{fam}.bin"), fwimage.len(), &fwimage_digest, "(same image)");
        }
    }
    Ok(())
}
}