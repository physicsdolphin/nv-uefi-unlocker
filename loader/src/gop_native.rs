//! Native-GOP display recovery (issue #107 CSM class).
//!
//! On CSM-enabled boards the recursive `ConnectController` reconnect hangs
//! re-binding the legacy BiosVideo driver to the target GPU. This path
//! never calls ConnectController on the PCI handle: it starts the card's
//! OWN NVIDIA GOP driver explicitly (or a compatibility module shipped on
//! the boot volume), binds it with Driver Binding Supported/Start, hands
//! the console to the fresh GOP child, and restores VGA forwarding.
//!
//! Behavior reference: the #107 reporter's working implementation and the
//! community GOP-Updater tooling (both read for behavior only - the GOP
//! sources carry no license header, so this is an independent Rust
//! implementation per constitution §1.10).
//!
//! Decompression is delegated to the firmware's EFI_DECOMPRESS_PROTOCOL:
//! NVIDIA ships the GOP inside the option ROM as a CompressionType=1 EFI
//! image, and PciBus itself uses this exact protocol for compressed
//! OPROMs - the reference implementation, present on every UEFI system,
//! keeps this module parse-only (romcore walk/efirom/pe).
//!
//! Failure policy: ANY error aborts the recovery loudly and leaves the
//! console to bootmgfw (the proven fallback). Falling back to the
//! hanging ConnectController would defeat the purpose; never done.

use alloc::vec;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::ffi::c_void;
use core::ptr::null_mut;
use log::info;
use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams, SearchType};
use uefi::proto::console::gop::GraphicsOutput;
use uefi::{guid, Handle, Identify};

use crate::pci::PciIo;
use crate::tx_detach::{device_path_bytes, path_belongs_to};
use romcore::{efirom, pe};

/// Step-detail trace for the normal/quiet file log; skipped in ultrafast.
/// Failure and verdict lines stay unconditional.
macro_rules! detail_log {
    ($($arg:tt)*) => {
        if !crate::ultrafast() {
            info!($($arg)*);
        }
    };
}

/// VGA forwarding bits (EDK2 PciIo.h): VGA_PALETTE_IO | VGA_MEMORY |
/// VGA_IO. The 16-bit-decode variants (0x60000) are excluded - no board
/// in the compatibility matrix reports them on the GPU function.
pub const VGA_ATTR_MASK: u64 = 0x001C;
/// IO | MEMORY decode bits (never BUS_MASTER - the handoff keeps BME=0).
pub const DECODE_MASK: u64 = 0x0300;

const DECOMPRESS_GUID: uefi::Guid = guid!("d8117cfe-94a6-11d4-9a3a-0090273fc14d");
const DRIVER_BINDING_GUID: uefi::Guid = guid!("18a031ab-b443-4d1a-a5c0-0c09261e9f71");
/// shim's SHIM_IMAGE_LOADER protocol (shim >= 16, lib/guid.c).
const SHIM_IMAGE_LOADER_GUID: uefi::Guid = guid!("1f492041-fadb-4e59-9e57-7cafe73a55ab");
const LOADED_IMAGE_GUID: uefi::Guid = guid!("5b1b31a1-9562-11d2-8e3f-00a0c969723b");
const LOADED_IMAGE_DEVICE_PATH_GUID: uefi::Guid = guid!("bc62157e-3e33-4fec-9920-2d3b36d750df");

/// SHIM_IMAGE_LOADER (shim 16 include/loader-proto.h): four function
/// pointers, compared by address only - never called from here.
#[repr(C)]
struct ShimImageLoader {
    load_image: *const c_void,
    start_image: *const c_void,
    exit: *const c_void,
    unload_image: *const c_void,
}
const _: () = assert!(core::mem::size_of::<ShimImageLoader>() == 32);

/// Is shim's own image loader hooked into gBS->LoadImage/StartImage?
///
/// shim >= 16 in Secure Boot mode (any shim with a vendor certificate, i.e.
/// every distribution shim) replaces both boot services for the lifetime of
/// its second stage - this loader, when it is installed as grubx64.efi.
/// Its StartImage supports EFI applications only: when the entry point
/// returns it uninstalls the image and FREES its pages (shim 16.1
/// loader-proto.c shim_start_image, "We only support EFI applications").
/// A boot-services driver started that way - the card's GOP driver here -
/// leaves its Driver Binding pointing into freed memory. shim 15.x passed
/// StartImage through to the firmware and is not affected.
pub fn shim_loader_hooked() -> bool {
    let Some(st) = uefi::table::system_table_raw() else {
        return false;
    };
    // Safety: read-only protocol lookup and pointer comparison during boot
    // services; the interface is never called.
    unsafe {
        let bt = st.as_ref().boot_services;
        if bt.is_null() {
            return false;
        }
        let mut out: *mut c_void = null_mut();
        let status = ((*bt).locate_protocol)(&SHIM_IMAGE_LOADER_GUID, core::ptr::null(), &mut out);
        if status != uefi::Status::SUCCESS || out.is_null() {
            return false;
        }
        let iface = &*(out as *const ShimImageLoader);
        let load = (*bt).load_image as *const c_void;
        let start = (*bt).start_image as *const c_void;
        (!iface.load_image.is_null() && load == iface.load_image)
            || (!iface.start_image.is_null() && start == iface.start_image)
    }
}

/// EFI_DECOMPRESS_PROTOCOL (MdePkg/Include/Protocol/Decompress.h): two
/// function pointers and NOTHING else - there is no Revision field. A
/// phantom `_revision: u32` here shifted our `get_info` slot onto the
/// firmware's Decompress pointer, so the "GetInfo" call actually ran
/// Decompress with GetInfo's argument list - a full 164608-byte
/// decompression into the 4-byte `dst_size` stack slot, i.e. a stack
/// smash and the silent freeze #128 logged at its `GetInfo next` line
/// (caught by seti9585's #107 source review; the firmware service was
/// never at fault). Layout pinned by the asserts below.
#[repr(C)]
struct DecompressProto {
    get_info: unsafe extern "efiapi" fn(
        this: *mut DecompressProto,
        source: *const u8,
        source_size: u32,
        destination_size: *mut u32,
        scratch_size: *mut u32,
    ) -> uefi::Status,
    decompress: unsafe extern "efiapi" fn(
        this: *mut DecompressProto,
        source: *const u8,
        source_size: u32,
        destination: *mut u8,
        destination_size: u32,
        scratch: *mut u8,
        scratch_size: u32,
    ) -> uefi::Status,
}
const _: () = assert!(core::mem::offset_of!(DecompressProto, get_info) == 0);
const _: () = assert!(core::mem::offset_of!(DecompressProto, decompress) == 8);
const _: () = assert!(core::mem::size_of::<DecompressProto>() == 16);

/// EFI_DRIVER_BINDING_PROTOCOL (MdePkg/Include/Protocol/DriverBinding.h).
#[repr(C)]
struct DriverBindingProto {
    supported:
        unsafe extern "efiapi" fn(this: *mut DriverBindingProto, controller: Handle, remaining: *mut c_void) -> uefi::Status,
    start: unsafe extern "efiapi" fn(this: *mut DriverBindingProto, controller: Handle, remaining: *mut c_void) -> uefi::Status,
    stop: unsafe extern "efiapi" fn(
        this: *mut DriverBindingProto,
        controller: Handle,
        number_of_children: usize,
        child_handles: *mut Handle,
    ) -> uefi::Status,
    version: u32,
    image_handle: Handle,
    driver_binding_handle: Handle,
}

/// Entry point. `initial_attrs` = the PciIo attributes captured BEFORE the
/// transaction's claim cleared them (see detach_and_claim). Default since
/// the native-GOP merge - the marker `\tx-native-gop.txt` is no longer an
/// enable switch but an OPTIONAL pin naming a specific GOP module file on
/// the boot volume (empty/absent = the card's own shadowed ROM).
pub fn recover(pci_handle: Handle, gpu: &PciIo, initial_attrs: Option<u64>) -> Result<(), &'static str> {
    info!("NATIVE-GOP: recovery begin (default console rebuild)");

    // 1-6. A Driver Binding for the card, started explicitly on the target
    // only. Normally a fresh copy of the card's own GOP driver; under the
    // shim 16 image-loader hook a fresh copy cannot stay resident (see
    // shim_loader_hooked), so the firmware's POST-time copy of the same
    // option-ROM driver is re-bound instead.
    let binding = if shim_loader_hooked() {
        info!(
            "NATIVE-GOP: shim image loader owns LoadImage/StartImage (Secure Boot via shim >= 16) - it frees an image when its entry returns, so a fresh GOP driver cannot stay resident; re-binding the card's resident option-ROM GOP driver instead"
        );
        if crate::config::native_gop_name().is_some() {
            info!("NATIVE-GOP: \\tx-native-gop.txt module pin ignored under the shim loader hook (a pinned module cannot be loaded resident either)");
        }
        resident_rom_binding(pci_handle)?
    } else {
        unique_binding_of(load_fresh_driver(gpu)?)?
    };
    start_binding(binding, pci_handle)?;

    // 7. Readback: a GOP child owned by the target must exist now.
    let children = verify_gop_children(pci_handle)?;
    let child = children.console;

    // 8. Console: bind the console stack onto the fresh GOP child only.
    // A child-level connect never re-runs the PCI-level drivers, so
    // BiosVideo cannot be re-selected even under CSM. The two outcomes
    // stay distinguishable in the log (issue #107 review): a rebound
    // console is a verified display path; a failed rebind is a
    // structural success that leaves display recovery unproven.
    let console_rebound = match boot::connect_controller(child, &[], None, false) {
        Ok(()) => {
            info!("NATIVE-GOP: console rebound to the native GOP child");
            true
        }
        Err(e) => {
            info!("NATIVE-GOP: console rebind failed {:?} (bootmgfw will self-establish)", e.status());
            false
        }
    };
    if console_rebound {
        mirror_console(&children.mirrors);
    }

    // 9. VGA forwarding + decode, never BME.
    restore_vga(gpu, initial_attrs);

    if console_rebound {
        info!("NATIVE-GOP: complete (display path verified)");
        // Issue #228: the verified console child is the YOUNGEST GOP handle
        // (the rebuild replaced the POST-time child), so every first-pick
        // consumer (grub gfxterm, Linux efistub, bootmgr BGA) lands on an
        // older headless competitor. Dump is unconditional read-only; the
        // reorder/hide surgeries are marker-gated inside.
        crate::gop_order::after_console_rebound(child);
    } else {
        // Issue #239: this path used to produce no diagnostics at all - the
        // machine under it is the one where bootmgfw's self-establishment is
        // the only display recovery, so the handle order it will sink into
        // is exactly what the next report must carry. Read-only dump; no
        // surgery (the demote needs a PCI parent and the structural
        // machines' first-pick competitor - the devpath-less console
        // handle - has none).
        crate::gop_order::dump_after_failed_rebind(child);
        info!("NATIVE-GOP: complete (STRUCTURAL: console left to bootmgfw - display recovery NOT verified)");
    }
    Ok(())
}

/// Steps 1-5 of the default rebuild: locate the card's GOP image, unpack
/// it, validate it and LoadImage + StartImage it. Returns the new image
/// handle (its Driver Binding is started explicitly by the caller).
fn load_fresh_driver(gpu: &PciIo) -> Result<Handle, &'static str> {
    // 1. Locate the GOP EFI image.
    let (rom, source_note) = locate_source(gpu)?;
    detail_log!("NATIVE-GOP: source = {source_note}");

    // 2. Parse the expansion-ROM chain and take the code-type-0x03 image.
    detail_log!("NATIVE-GOP: ROM chain walk begin ({} bytes)", rom.len());
    let efi_images = romcore::walk::efi_images(&rom).map_err(|e| {
        info!("NATIVE-GOP: ROM chain walk failed: {e}");
        "rom walk failed"
    })?;
    if efi_images.len() != 1 {
        info!("NATIVE-GOP: expected exactly one EFI image, found {}", efi_images.len());
        return Err("unexpected EFI image count");
    }
    let img = &rom[efi_images[0].start..efi_images[0].start + efi_images[0].len];
    let header = efirom::EfiRomHeader::parse(img).map_err(|e| {
        info!("NATIVE-GOP: EFI image header parse failed: {e}");
        "bad efi rom header"
    })?;
    if header.efi_subsystem != efirom::SUBSYSTEM_BOOT_SERVICE_DRIVER {
        info!("NATIVE-GOP: EfiSubsystem={:#x} is not a boot-services driver", header.efi_subsystem);
        return Err("unexpected efi subsystem");
    }
    if header.efi_machine_type != efirom::MACHINE_X64 {
        info!("NATIVE-GOP: EfiMachineType={:#x} is not x64", header.efi_machine_type);
        return Err("unexpected machine type");
    }
    let payload = efirom::payload(img, &header).map_err(|e| {
        info!("NATIVE-GOP: payload header parse failed: {e}");
        "bad payload header"
    })?;
    detail_log!(
        "NATIVE-GOP: EFI image at {:#x} len {:#x}, compression={} payload {} -> {} bytes",
        efi_images[0].start, efi_images[0].len, header.compression_type,
        payload.compressed_size, payload.uncompressed_size
    );

    // 3. Decompress through the firmware's own protocol.
    let pe_image = match header.compression_type {
        efirom::COMPRESSION_EFI_STANDARD => firmware_decompress(img, &payload)?,
        0 => img[payload.stream_offset..].to_vec(),
        other => {
            info!("NATIVE-GOP: unsupported CompressionType={other}");
            return Err("unsupported compression type");
        }
    };

    // 4. Sanity: the buffer must be the x64 boot-services driver we are
    // about to load. Readback-before-load (constitution §1.1: nothing is
    // "proven" by the decompress returning success).
    let pe_info = pe::parse(&pe_image).map_err(|e| {
        info!("NATIVE-GOP: decompressed image is not a valid PE32+: {e}");
        "pe validation failed"
    })?;
    detail_log!(
        "NATIVE-GOP: PE ok: machine={:#06x} subsystem={} SizeOfImage={:#x} entry={:#x}",
        pe_info.machine, pe_info.subsystem, pe_info.size_of_image, pe_info.entry_point
    );

    // 5. Load + start.
    detail_log!("NATIVE-GOP: LoadImage ({} bytes PE32+)", pe_image.len());
    let image_handle = boot::load_image(
        boot::image_handle(),
        boot::LoadImageSource::FromBuffer { buffer: &pe_image, file_path: None },
    )
    .map_err(|e| {
        info!("NATIVE-GOP: LoadImage failed: {:?}", e.status());
        "load_image failed"
    })?;
    detail_log!("NATIVE-GOP: LoadImage ok ({image_handle:?}) - StartImage next");
    if let Err(e) = boot::start_image(image_handle) {
        info!("NATIVE-GOP: StartImage failed: {:?}", e.status());
        return Err("start_image failed");
    }
    detail_log!("NATIVE-GOP: GOP driver started");
    Ok(image_handle)
}

/// Optional GOP module pin: `\tx-native-gop.txt`'s first line names a
/// volume file to use INSTEAD of the card's own shadowed ROM (compatibility
/// package form). Empty/absent content — or a named file that does not
/// resolve on the boot volume — falls through to the shadowed ROM (issue
/// #128 run 10: a zero-byte marker was refused by the content reader and a
/// mistyped name aborted the whole recovery; both now degrade to the ROM
/// path). A named file that EXISTS but fails parsing later is still a hard
/// error — the operator asked for that specific image.
fn locate_source(gpu: &PciIo) -> Result<(Vec<u8>, alloc::string::String), &'static str> {
    // Every step below is bracketed by its own flushed line (NATIVE-GOP
    // is a flush marker, issue #128 run 11): a hang must land BETWEEN two
    // lines instead of after the last one.
    if let Some(content) = crate::config::native_gop_name() {
        let name = String::from_utf8_lossy(&content)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if !name.is_empty() {
            let path = if name.starts_with('\\') { name.clone() } else { format!("\\{name}") };
            detail_log!("NATIVE-GOP: marker names '{path}' - probing the boot volume");
            if let Some(bytes) = crate::tx::read_boot_file(&path) {
                let n = bytes.len();
                detail_log!("NATIVE-GOP: volume file {path} loaded ({n} bytes)");
                return Ok((bytes, alloc::format!("volume file {path} ({n} bytes)")));
            }
            info!(
                "NATIVE-GOP: \\tx-native-gop.txt names {path} but it is not on the boot volume - falling back to the card's own shadowed ROM"
            );
        }
    } else {
        // Present (recover() only runs when the presence probe fired) but
        // the content reader refused it - on this path that means the
        // size-0 form, which is the documented marker shape, not a
        // failure. The reader's own TX-ASSET-DIAG refusal line reads like
        // one (issue #128 run 12 cosmetic note), so say so explicitly.
        detail_log!("NATIVE-GOP: marker present but empty/unreadable (size-0 is the documented form) - using the card's own shadowed ROM");
    }
    detail_log!("NATIVE-GOP: acquiring the card's own shadowed ROM (PciIo RomImage/RomSize)");
    let Some(rom) = gpu.rom_image() else {
        info!("NATIVE-GOP: PciIo RomImage is empty (no shadowed option ROM)");
        return Err("no rom image");
    };
    detail_log!("NATIVE-GOP: shadowed ROM acquired ({} bytes) - copying", rom.len());
    let n = rom.len();
    let rom = rom.to_vec();
    detail_log!("NATIVE-GOP: shadowed ROM copied ({} bytes)", rom.len());
    Ok((rom, alloc::format!("PciIo RomImage ({n} bytes)")))
}

/// Run the firmware's EFI_DECOMPRESS_PROTOCOL over the payload (the
/// {compressed, uncompressed} header pair included, as the protocol
/// expects).
fn firmware_decompress(img: &[u8], payload: &efirom::EfiPayload) -> Result<Vec<u8>, &'static str> {
    let Some(st) = uefi::table::system_table_raw() else {
        return Err("no system table");
    };
    // Safety: boot services are live; LocateProtocol is read-only for us.
    unsafe {
        let bt = st.as_ref().boot_services;
        if bt.is_null() {
            return Err("no boot services");
        }
        let mut proto: *mut DecompressProto = null_mut();
        let status = ((*bt).locate_protocol)(
            &DECOMPRESS_GUID,
            null_mut(),
            (&mut proto as *mut *mut DecompressProto).cast(),
        );
        if status != uefi::Status::SUCCESS || proto.is_null() {
            info!("NATIVE-GOP: EFI_DECOMPRESS_PROTOCOL unavailable ({status:?})");
            return Err("no decompress protocol");
        }
        detail_log!("NATIVE-GOP: EFI_DECOMPRESS_PROTOCOL located - GetInfo next");
        let src = &img[payload.stream_offset - 8..];
        let src_len = (payload.compressed_size + 8) as u32;
        if src.len() < src_len as usize {
            info!("NATIVE-GOP: payload shorter than its declared compressed size");
            return Err("payload truncated");
        }
        let mut dst_size: u32 = 0;
        let mut scratch_size: u32 = 0;
        let status = ((*proto).get_info)(proto, src.as_ptr(), src_len, &mut dst_size, &mut scratch_size);
        if status != uefi::Status::SUCCESS {
            info!("NATIVE-GOP: Decompress.GetInfo failed ({status:?})");
            return Err("get_info failed");
        }
        if dst_size as u64 != payload.uncompressed_size as u64 {
            info!(
                "NATIVE-GOP: GetInfo size {} disagrees with the payload header {}",
                dst_size, payload.uncompressed_size
            );
            return Err("size disagreement");
        }
        // Both allocations are firmware-supplied sizes: gate them before
        // the vec![0u8; n] calls - a garbage size is an unbounded
        // allocation and a silent freeze (the run-11 shape), not an error
        // we could report afterwards. Real GOP drivers decompress to well
        // under 1 MiB; these ceilings only catch garbage.
        if dst_size as usize > 16 * 1024 * 1024 || scratch_size as usize > 64 * 1024 * 1024 {
            info!(
                "NATIVE-GOP: decompression sizes implausible (dst={dst_size} scratch={scratch_size}) - refusing",
            );
            return Err("implausible decompression sizes");
        }
        detail_log!(
            "NATIVE-GOP: GetInfo ok (dst={dst_size} scratch={scratch_size}) - decompressing"
        );
        let mut dst = vec![0u8; dst_size as usize];
        let mut scratch = vec![0u8; scratch_size as usize];
        let status = ((*proto).decompress)(
            proto,
            src.as_ptr(),
            src_len,
            dst.as_mut_ptr(),
            dst_size,
            scratch.as_mut_ptr(),
            scratch_size,
        );
        if status != uefi::Status::SUCCESS {
            info!("NATIVE-GOP: Decompress failed ({status:?})");
            return Err("decompress failed");
        }
        detail_log!("NATIVE-GOP: firmware decompress ok ({} bytes)", dst.len());
        Ok(dst)
    }
}

type Binding = (*mut DriverBindingProto, Handle);

/// Find the Driver Binding installed by `image_handle` (exactly one).
/// Uniqueness is established BEFORE any callback runs (issue #107 review:
/// invoking Supported/Start while still counting means a second match
/// would have already executed its callbacks by the time the count check
/// fires).
fn unique_binding_of(image_handle: Handle) -> Result<Binding, &'static str> {
    let handles = boot::locate_handle_buffer(SearchType::ByProtocol(&DRIVER_BINDING_GUID))
        .map_err(|_| "no driver bindings")?;
    let mut matches = 0usize;
    let mut unique: Option<Binding> = None;
    for i in 0..handles.len() {
        let Some(binding) = handle_protocol_raw(handles[i], &DRIVER_BINDING_GUID) else {
            continue;
        };
        let binding = binding as *mut DriverBindingProto;
        // Safety: read-only field access inside the unsafe block below.
        unsafe {
            if (*binding).image_handle != image_handle {
                continue;
            }
            matches += 1;
            unique = Some((binding, handles[i]));
        }
    }
    if matches != 1 {
        info!("NATIVE-GOP: expected exactly one Driver Binding from the loaded image, found {matches}");
        return Err("binding identity mismatch");
    }
    Ok(unique.unwrap())
}

/// Shim-hooked boots only: the Driver Binding of the card's own
/// option-ROM GOP driver that PciBus loaded at POST. It is still resident -
/// DisconnectController stops a driver, it never unloads it - and it is the
/// same signed image the default path would load again. Identified by its
/// image's LoadedImageDevicePath: PciBus loads every option-ROM image with
/// the GPU's PCI device path followed by a RelativeOffsetRange node (media
/// type 0x04 / subtype 0x08). Fallback when that protocol is absent: the
/// image's LoadedImage DeviceHandle is the GPU and its FilePath starts with
/// that node. Exactly one match or refuse (the failure policy then leaves
/// the console to bootmgfw); nothing is called before uniqueness is known.
fn resident_rom_binding(pci_handle: Handle) -> Result<Binding, &'static str> {
    let Some(pci_path) = device_path_bytes(pci_handle) else {
        info!("NATIVE-GOP: target has no device path - resident option-ROM driver cannot be identified");
        return Err("no target device path");
    };
    let handles = boot::locate_handle_buffer(SearchType::ByProtocol(&DRIVER_BINDING_GUID))
        .map_err(|_| "no driver bindings")?;
    let mut matches = 0usize;
    let mut unique: Option<Binding> = None;
    for i in 0..handles.len() {
        let Some(binding) = handle_protocol_raw(handles[i], &DRIVER_BINDING_GUID) else {
            continue;
        };
        let binding = binding as *mut DriverBindingProto;
        // Safety: read-only field access; the binding lives for boot services.
        let image = unsafe { (*binding).image_handle };
        if !image_is_rom_of(image, pci_handle, &pci_path) {
            continue;
        }
        matches += 1;
        unique = Some((binding, handles[i]));
        detail_log!("NATIVE-GOP: resident option-ROM driver binding {:?} (image {image:?})", handles[i]);
    }
    if matches != 1 {
        info!("NATIVE-GOP: expected exactly one resident option-ROM Driver Binding for the target, found {matches}");
        return Err("resident rom binding not unique");
    }
    Ok(unique.unwrap())
}

/// Was `image` loaded from the option ROM of the PCI device at `pci_path`?
fn image_is_rom_of(image: Handle, pci_handle: Handle, pci_path: &[u8]) -> bool {
    if let Some(p) = handle_protocol_raw(image, &LOADED_IMAGE_DEVICE_PATH_GUID) {
        // Safety: a device path protocol instance, walked with bounds.
        if let Some(lidp) = unsafe { device_path_from_ptr(p as *const u8) } {
            if rom_node_follows(pci_path, &lidp) {
                return true;
            }
        }
    }
    let Some(li) = handle_protocol_raw(image, &LOADED_IMAGE_GUID) else {
        return false;
    };
    // Safety: EFI_LOADED_IMAGE_PROTOCOL layout from uefi-raw; read-only.
    unsafe {
        let li = &*(li as *const uefi_raw::protocol::loaded_image::LoadedImageProtocol);
        if li.device_handle != pci_handle.as_ptr() || li.file_path.is_null() {
            return false;
        }
        let Some(fp) = device_path_from_ptr(li.file_path as *const u8) else {
            return false;
        };
        fp.len() >= 4 && fp[0] == 0x04 && fp[1] == 0x08
    }
}

/// `full` = the PCI device path's nodes (END excluded) followed directly by
/// a RelativeOffsetRange node.
fn rom_node_follows(pci_path: &[u8], full: &[u8]) -> bool {
    let body = dp_body_len(pci_path);
    body > 0
        && path_belongs_to(pci_path, full)
        && full.len() >= body + 4
        && full[body] == 0x04
        && full[body + 1] == 0x08
}

/// Byte length of a device path's nodes before its END node (0 on a
/// malformed path) - the same walk `path_belongs_to` uses.
fn dp_body_len(path: &[u8]) -> usize {
    let mut i = 0usize;
    while i + 4 <= path.len() {
        let len = u16::from_le_bytes([path[i + 2], path[i + 3]]) as usize;
        if len < 4 || i + len > path.len() || path[i] == 0x7f {
            break;
        }
        i += len;
    }
    i
}

/// Copy a raw device path (END node included) into a Vec, bounded at 4 KiB
/// and 128 nodes. None on a malformed path.
unsafe fn device_path_from_ptr(p: *const u8) -> Option<Vec<u8>> {
    if p.is_null() {
        return None;
    }
    let mut off = 0usize;
    for _ in 0..128 {
        if off + 4 > 4096 {
            return None;
        }
        // Safety: each node header is read only after the previous node's
        // length kept the walk inside the 4 KiB bound.
        let ty = unsafe { *p.add(off) };
        let len = unsafe { u16::from_le_bytes([*p.add(off + 2), *p.add(off + 3)]) } as usize;
        if len < 4 || off + len > 4096 {
            return None;
        }
        off += len;
        if ty == 0x7f {
            // Safety: `off` bytes were just walked node by node.
            return Some(unsafe { core::slice::from_raw_parts(p, off) }.to_vec());
        }
    }
    None
}

/// Explicit bind: exactly one Driver Binding, Supported then Start, on the
/// target GPU only ("ConnectController priority is not an exclusion
/// filter" - and it is the call that hangs under CSM, so it is never made
/// here).
fn start_binding(binding: Binding, pci_handle: Handle) -> Result<(), &'static str> {
    let (binding, binding_handle) = binding;
    // Safety: protocol pointers live for the boot services lifetime;
    // uniqueness was validated by the caller.
    unsafe {
        detail_log!(
            "NATIVE-GOP: unique binding {binding_handle:?} version={:#x} - Supported next",
            (*binding).version
        );
        let supported = ((*binding).supported)(binding, pci_handle, null_mut());
        detail_log!("NATIVE-GOP: binding Supported={supported:?}");
        if supported != uefi::Status::SUCCESS {
            return Err("driver binding supported refused");
        }
        let start = ((*binding).start)(binding, pci_handle, null_mut());
        detail_log!("NATIVE-GOP: binding Start={start:?}");
        if start != uefi::Status::SUCCESS {
            return Err("driver binding start failed");
        }
    }
    Ok(())
}

/// HandleProtocol via raw boot services (the Driver Binding, LoadedImage
/// device path and SHIM structs are not modeled in uefi-rs).
fn handle_protocol_raw(handle: Handle, guid: &uefi::Guid) -> Option<*mut c_void> {
    let st = uefi::table::system_table_raw()?;
    unsafe {
        let bt = st.as_ref().boot_services;
        if bt.is_null() {
            return None;
        }
        let mut out: *mut c_void = null_mut();
        let status = ((*bt).handle_protocol)(handle.as_ptr(), guid, &mut out);
        if status == uefi::Status::SUCCESS && !out.is_null() {
            Some(out)
        } else {
            None
        }
    }
}

/// What the post-Start readback found on the target card.
struct TargetChildren {
    /// The child the console is bound to.
    console: Handle,
    /// Every OTHER lit child of the target (or, when no child reports a live
    /// framebuffer yet, every other EDID-bearing child): further monitors on
    /// the same card. The console is mirrored onto them (see `mirror_console`).
    mirrors: Vec<Handle>,
}

/// One GOP child of the target, as the readback saw it.
struct ChildInfo {
    handle: Handle,
    /// Live display state: a non-zero mode, and a framebuffer behind it
    /// unless the mode is BltOnly (which has none by definition). A port
    /// the driver enumerated but never lit carries no such state (some
    /// drivers also leave FrameBufferBase/Size zero until ConnectController).
    lit: bool,
    /// EDID on the child (sink proof, see gop_order::edid_size).
    edid: bool,
    width: usize,
    height: usize,
}

struct GopLiveState {
    lit: bool,
    width: usize,
    height: usize,
    fb_base: u64,
    fb_size: usize,
    blt_only: bool,
}

/// Bounded post-Start GOP-child settlement (issue #425). On a no-iGPU
/// single-GPU host the rebuild has detached the POST-time child, so the
/// system legitimately has ZERO GraphicsOutput handles until the fresh
/// child is published; `LocateHandleBuffer` returns EFI_NOT_FOUND for
/// that state (not only "no match" but "no handle buffer"). Attempt 0 with
/// an immediate hit adds no delay; only the wait/failure path paid the
/// 7 x 250 ms = ~1750 ms ceiling before handing the console to bootmgfw.
/// Bounded on purpose: a missing child is not recoverable from here, and
/// the handoff must not stall indefinitely.
const GOP_PROBE_ATTEMPTS: u32 = 8;
const GOP_PROBE_SETTLE_MS: u64 = 250;

/// Readback (constitution §1.1): the target GPU must now own a GOP handle
/// whose device path extends the GPU's device path.
///
/// The child may be installed a beat AFTER Start returns (notification-
/// event paths inside the GOP driver), so this probes up to
/// [`GOP_PROBE_ATTEMPTS`] times with a settle delay - Z170 run 2 saw
/// Start=SUCCESS and then "no GOP child" 26 ms later with zero visibility
/// into what the enumeration DID contain. Issue #425: a zero-handle
/// system-wide enumeration (EFI_NOT_FOUND, the normal transient state on
/// no-iGPU single-GPU hosts) used to `?`-return on attempt 0 and bypass
/// the retry loop entirely; it is now recorded as a failed probe with its
/// status and retried like any other probe. Every probe logs each GOP
/// handle it saw (path length + belongs verdict); on the first probe
/// non-belonging handles also dump a capped path hex, which separates
/// "child exists but the path check rejects it" (a path-belongs_to bug,
/// PR13-shaped) from "the driver really did not create a child"
/// (timing/driver behavior) in one boot.
///
/// Several monitors on the card: the GOP driver may create one child per
/// output, and an output it enumerated but did not light can sort FIRST.
/// The console therefore goes to the first lit child carrying EDID, else
/// the first lit child, else (no child lit at the last probe - some GOP
/// drivers leave FrameBufferBase/Size zero until ConnectController) the
/// first child carrying EDID, else the first child - the single-display
/// behavior. A probe that sees children but none lit waits for the next
/// probe before settling.
fn verify_gop_children(pci_handle: Handle) -> Result<TargetChildren, &'static str> {
    let parent = device_path_bytes(pci_handle).unwrap_or_default();
    let mut saw_any_handle = false;
    let mut probes_run = 0u32;
    let mut found: Vec<ChildInfo> = Vec::new();
    let mut open_failed = 0usize;
    for attempt in 0..GOP_PROBE_ATTEMPTS {
        if attempt > 0 {
            boot::stall(core::time::Duration::from_millis(GOP_PROBE_SETTLE_MS));
        }
        probes_run = attempt + 1;
        let handles = match boot::locate_handle_buffer(SearchType::ByProtocol(&GraphicsOutput::GUID)) {
            Ok(h) => h,
            Err(e) => {
                // #425: EFI_NOT_FOUND is the expected transient state on a
                // no-iGPU host after detach, not a terminal error. Treat any
                // locate failure as an empty probe, keep the status in the
                // unconditional failure trail, and let the bounded settle
                // loop continue. (The final "no GOP child" line is a
                // hard-stop flush marker, so this trail commits with it in
                // ultrafast too.)
                info!(
                    "NATIVE-GOP: probe {attempt}: no GOP handles on the system ({:?})",
                    e.status()
                );
                continue;
            }
        };
        if !handles.is_empty() {
            saw_any_handle = true;
        }
        let mut found = Vec::new();
        let mut open_failed = 0usize;
        for i in 0..handles.len() {
            let gop = handles[i];
            let child_path = device_path_bytes(gop).unwrap_or_default();
            let belongs = path_belongs_to(&parent, &child_path);
            let edid = crate::gop_order::edid_size(gop);
            if belongs || attempt == 0 {
                // Issue #228: LocateHandleBuffer order is creation order and
                // every boot-graphics consumer picks the first handle, so the
                // position + EDID presence (sink proof) of every child are
                // first-class evidence. First card's probe logs the stock
                // order; the console card's post-rebuild probe logs the
                // flipped order - before/after in one unlock run.
                let edid_note = match edid {
                    Some(n) => alloc::format!(" yes({n}B)"),
                    None => " no".to_string(),
                };
                if !crate::ultrafast() || !belongs {
                    info!(
                        "NATIVE-GOP: probe {attempt}: GOP handle {:?} idx {i}/{} path {} bytes belongs_to_target={belongs} edid={}",
                        gop,
                        handles.len(),
                        child_path.len(),
                        edid_note
                    );
                }
                if !belongs && child_path.len() >= 4 {
                    let n = child_path.len().min(40);
                    let hex: alloc::string::String = child_path[..n]
                        .iter()
                        .map(|b| alloc::format!("{b:02x}"))
                        .collect();
                    detail_log!("NATIVE-GOP: probe {attempt}: non-matching GOP path hex: {hex}");
                }
            }
            if !belongs {
                continue;
            }
            // Opening the GOP is part of the check, not a bonus (issue
            // #107 review): a child whose GOP cannot be opened is not a
            // verified display path, so it must not count as success.
            // Safety: GetProtocol, read-only mode info.
            match unsafe {
                boot::open_protocol::<GraphicsOutput>(
                    OpenProtocolParams {
                        handle: gop,
                        agent: boot::image_handle(),
                        controller: None,
                    },
                    OpenProtocolAttributes::GetProtocol,
                )
            } {
                Ok(_g) => {
                    let live = gop_live_state(gop);
                    if !crate::ultrafast() {
                        info!(
                            "NATIVE-GOP: probe {attempt}: target child {gop:?} mode={}x{} lit={} fb={:#x}+{:#x} blt_only={} edid={}",
                            live.width,
                            live.height,
                            live.lit,
                            live.fb_base,
                            live.fb_size,
                            live.blt_only,
                            edid.is_some()
                        );
                    }
                    found.push(ChildInfo {
                        handle: gop,
                        lit: live.lit,
                        edid: edid.is_some(),
                        width: live.width,
                        height: live.height,
                    });
                }
                Err(e) => {
                    info!(
                        "NATIVE-GOP: child {gop:?} extends the target path but GOP open failed {:?} - not verified",
                        e.status()
                    );
                    open_failed += 1;
                }
            }
        }
        if found.is_empty() {
            if open_failed > 0 {
                return Err("gop open on child failed");
            }
            info!(
                "NATIVE-GOP: probe {attempt}: no GOP child on the target ({} GOP handle(s) on the system)",
                handles.len()
            );
            continue;
        }
        let lit = found.iter().filter(|c| c.lit).count();
        if lit == 0 && attempt < GOP_PROBE_ATTEMPTS.saturating_sub(1) {
            info!(
                "NATIVE-GOP: probe {attempt}: {} target GOP child(ren), none lit yet - settling before the next probe",
                found.len()
            );
            continue;
        }
        let summary: Vec<(bool, bool)> = found.iter().map(|c| (c.lit, c.edid)).collect();
        let (pick_idx, mirror_idxs, pick_reason) = crate::gop_order::select_console_and_mirrors(&summary);
        let console = &found[pick_idx];
        if found.len() > 1 {
            info!(
                "NATIVE-GOP: target owns {} GOP children ({lit} lit, {} with EDID) - console on {:?} ({pick_reason})",
                found.len(),
                found.iter().filter(|c| c.edid).count(),
                console.handle
            );
        }
        info!(
            "NATIVE-GOP: verified GOP child {:?} ({}x{}) after {attempt} probe(s)",
            console.handle, console.width, console.height
        );
        let mirrors = mirror_idxs.into_iter().map(|i| found[i].handle).collect();
        return Ok(TargetChildren { console: console.handle, mirrors });
    }
    let settle_ms = (probes_run.saturating_sub(1)) as u64 * GOP_PROBE_SETTLE_MS;
    if saw_any_handle {
        info!(
            "NATIVE-GOP: no GOP child on the target after Start ({probes_run} probes, ~{settle_ms} ms settle)"
        );
        Err("no gop child on target")
    } else {
        info!(
            "NATIVE-GOP: no GOP child: 0 GOP handles on the system throughout after Start ({probes_run} probes, ~{settle_ms} ms settle)"
        );
        Err("no gop handles after start")
    }
}

/// Live display state of a GOP handle, read through the raw protocol with
/// every pointer checked: uefi-rs dereferences Mode->Info unconditionally
/// and panics on a BltOnly framebuffer request, and an output the driver
/// never lit may carry neither. Lit = a non-zero mode resolution plus a
/// framebuffer behind it (BltOnly modes have none by definition).
fn gop_live_state(gop: Handle) -> GopLiveState {
    let empty = GopLiveState { lit: false, width: 0, height: 0, fb_base: 0, fb_size: 0, blt_only: false };
    let Some(p) = handle_protocol_raw(gop, &GraphicsOutput::GUID) else {
        return empty;
    };
    // Safety: GOP protocol instance; Mode and Info are null-checked before
    // any field read, nothing is written.
    unsafe {
        let proto = &*(p as *const uefi_raw::protocol::console::GraphicsOutputProtocol);
        let mode = proto.mode;
        if mode.is_null() {
            return empty;
        }
        let mode = &*mode;
        let fb_base = mode.frame_buffer_base as u64;
        let fb_size = mode.frame_buffer_size;
        if mode.info.is_null() || mode.size_of_info < core::mem::size_of::<uefi_raw::protocol::console::GraphicsOutputModeInformation>() {
            return GopLiveState { fb_base, fb_size, ..empty };
        }
        let info = &*mode.info;
        let (width, height) = (info.horizontal_resolution as usize, info.vertical_resolution as usize);
        let blt_only = info.pixel_format == uefi_raw::protocol::console::GraphicsPixelFormat::PIXEL_BLT_ONLY;
        let fb_live = fb_base != 0 && fb_size != 0;
        GopLiveState { lit: width > 0 && height > 0 && (blt_only || fb_live), width, height, fb_base, fb_size, blt_only }
    }
}

/// Bind the console onto every further selected output of the target card,
/// so a second or third monitor shows the console again as it did at POST
/// (ConSplitter mirrors text to every bound output). Child-level connects
/// only - the same call as the primary console rebind, never a PCI-level
/// connect. A failure here is logged and costs only the mirror: the
/// primary console is already verified. `gop_no_mirror` /
/// `\tx-gop-no-mirror.txt` opts out.
fn mirror_console(mirrors: &[Handle]) {
    if mirrors.is_empty() {
        return;
    }
    if crate::config::flag(crate::config::FlagArm::GopNoMirror) {
        info!(
            "NATIVE-GOP: gop-no-mirror arm present - console left on the primary output only ({} further output(s))",
            mirrors.len()
        );
        return;
    }
    for (i, h) in mirrors.iter().enumerate() {
        // Pre-call line (issue #128 discipline): a hang inside the connect
        // must land BETWEEN two flushed lines.
        info!("NATIVE-GOP: mirror [{i}] console onto further target output {h:?} next (hang lands here)");
        match boot::connect_controller(*h, &[], None, false) {
            Ok(()) => info!("NATIVE-GOP: mirror [{i}] console bound to {h:?}"),
            Err(e) => info!("NATIVE-GOP: mirror [{i}] connect {h:?} failed {:?} - that output stays dark until the OS driver", e.status()),
        }
    }
}

/// Restore the VGA forwarding subset + IO|MEM decode captured before the
/// claim, then verify COMMAND ends MEM-on / BME-off (the handoff shape).
fn restore_vga(gpu: &PciIo, initial_attrs: Option<u64>) {
    match initial_attrs {
        None => info!(
            "NATIVE-GOP: WARNING pre-claim attribute capture unavailable (None) - VGA legacy subset cannot be restored"
        ),
        Some(raw) => {
            let vga = raw & VGA_ATTR_MASK;
            if vga != 0 {
                let st = gpu.attributes_enable_op(vga);
                info!("NATIVE-GOP: VGA attributes {vga:#x} Enable={st:?}");
                if st != uefi::Status::SUCCESS {
                    info!("NATIVE-GOP: WARNING VGA attributes {vga:#x} restore failed ({st:?})");
                }
            } else {
                // Same distinction as the tx_detach twin: empty capture = the
                // firmware granted no VGA bit, chain-2 structurally dead here.
                info!(
                    "NATIVE-GOP: pre-claim VGA subset empty (raw={raw:#x}) - chain-2 cannot engage on this board; IO|MEMORY-only (0x300) is the usual shape, not proof of no legacy-VGA conflict"
                );
            }
        }
    }
    let st = gpu.attributes_enable_op(DECODE_MASK);
    info!("NATIVE-GOP: IO|MEM decode Enable={st:?}");
    if st != uefi::Status::SUCCESS {
        info!("NATIVE-GOP: WARNING IO|MEM decode enable failed ({st:?})");
    }
    let cmd = gpu.config_read_u16(0x04);
    if cmd & 0x2 == 0 {
        info!("NATIVE-GOP: WARNING command={cmd:#06x} - MEMORY decode off");
    }
    if cmd & 0x4 != 0 {
        gpu.cfg_write_u16(0x04, cmd & !0x4);
        let after = gpu.config_read_u16(0x04);
        let cleared = after != 0xffff && after & 0x4 == 0;
        info!(
            "NATIVE-GOP: BME clear for handoff ({cmd:#06x} -> {after:#06x}) readback={}",
            if cleared { "ok" } else { "MISMATCH (BME still set)" }
        );
        if cleared && after & 0x2 == 0 {
            info!("NATIVE-GOP: WARNING command={after:#06x} - MEMORY decode off after BME clear");
        }
    }
}
